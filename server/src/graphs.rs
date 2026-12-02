//! Realtime graphs: each connection's speed over the last few minutes,
//! drawn by the server as a picture (SVG) on a page that reloads itself,
//! with no JavaScript (parity.md 3.3 row 96; LuCI's Status › Realtime Graphs, DD-WRT's
//! Status › Bandwidth).
//!
//! In plain words: every few seconds the page asks again ([`RELOAD`], 10 s
//! unless the owner picks another pace on the page, or pauses it). Each time, wickd
//! reads every connection's byte counters once, remembers the reading, and
//! draws a line through the speeds between readings: how fast each
//! connection received and sent, a point every few seconds. wickd keeps only
//! the last [`READINGS_KEPT`] readings, in memory, and only while someone
//! watches: nothing is read when nobody looks, and nothing is written down.
//!
//! | Route | What it does |
//! |---|---|
//! | `GET /graphs` | read the counters once, draw the page, reload it in [`RELOAD`] seconds |
//! | `GET /graphs?every=<seconds>` | the same, reloading at that pace (within [`RELOAD`]'s range) |
//! | `GET /graphs?every=pause` | the same, without reloading: a screen reader is not restarted (WCAG 2.2.2) |
//!
//! Who may: the logged-in owner only (the guard sends anyone else to the
//! login page). What it changes: nothing. It reads `ip -j -s link` through
//! the machine, under the usage job's link-counters declaration, so only a
//! question that way may ask, and the root helper never sees a new one.
//!
//! Expert terms: interface counters (`stats64`), rate = difference of bytes
//! x 8 / seconds between readings; `<meta http-equiv="refresh">` (WHATWG
//! HTML, "Refresh" pragma); inline SVG coloured by classes from `/style.css`
//! (the theme's `received` and `sent` tokens, each at least 3:1 against the
//! card, WCAG 1.4.11), so the page keeps its content security policy (no
//! inline style or script).

use std::fmt::Write as _;

use actix_web::{web, HttpMessage, HttpRequest, HttpResponse};
use wick_core::metric::Reading as Figure;
use wick_core::{Answer, Metric, Node};
use wick_router::jobs::usage::{self, link_counters};
use wick_router::programs::ip;

use crate::config::RELOAD;
use crate::guard::Visitor;
use crate::html::escape;
use crate::wick::speeds::{peak, Reading, READINGS_KEPT};
use crate::wick::Wick;

/// The paces the page offers beside its default, in seconds.
const PACES: [i64; 4] = [3, 5, 10, 20];

/// The picture's size, in SVG units.
const WIDTH: f64 = 600.0;
const HEIGHT: f64 = 120.0;

pub fn routes(config: &mut web::ServiceConfig) {
    config.route("/graphs", web::get().to(show));
}

async fn show(req: HttpRequest, wick: web::Data<Wick>) -> HttpResponse {
    let owner = req.extensions().get::<Visitor>().is_some_and(|v| matches!(v, Visitor::Owner { .. }));
    if !owner {
        return HttpResponse::Forbidden().content_type("text/plain; charset=utf-8").body("Only the logged-in owner may see the graphs.");
    }
    let shared = wick.clone();
    let read = web::block(move || read_counters(&shared)).await.unwrap_or_else(|_| Err("wickd could not finish the reading.".into()));
    let note = match read {
        Ok(reading) => {
            let mut readings = wick.graphs.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
            readings.add(reading);
            None
        }
        Err(why) => Some(why),
    };
    let speeds = wick.graphs.lock().unwrap_or_else(|poisoned| poisoned.into_inner()).speeds();
    let pace = pace_asked(req.query_string(), wick.parameter(&RELOAD));
    let theme = crate::html::theme_of(&req);
    HttpResponse::Ok().content_type("text/html; charset=utf-8").insert_header(("cache-control", "no-store")).body(page(
        &speeds,
        note.as_deref(),
        pace,
        theme.as_deref(),
        crate::guard::role(&req),
    ))
}

/// How often the page reloads: `?every=pause` never; `?every=<seconds>`
/// within [`RELOAD`]'s range; anything else, the parameter in use.
fn pace_asked(query: &str, in_use: i64) -> Option<i64> {
    let asked = query.split('&').find_map(|pair| pair.strip_prefix("every="));
    match asked {
        Some("pause") => None,
        Some(seconds) => Some(seconds.parse().ok().filter(|s| RELOAD.allows(*s)).unwrap_or(in_use)),
        None => Some(in_use),
    }
}

/// Read every connection's counters once, through the machine, as the
/// usage job's link-counters way (its declaration allows exactly this).
fn read_counters(wick: &Wick) -> Result<Reading, String> {
    // The machine is kept in Wick itself: no wait for the lifecycle (RQ-H2).
    let machine = std::sync::Arc::clone(&wick.machine);
    let at = wick.now();
    match machine.look(&link_counters::WAY, &ip::link_stats()) {
        Answer::Text(text) => {
            let links = usage::links_from(&ip::parse_link_stats(&text)?);
            Ok(Reading { at, links: links.into_iter().map(|l| (l.name, l.received, l.sent)).collect() })
        }
        Answer::Failed(why) => Err(format!("The counters could not be read: {why}")),
        Answer::NoSuchFile => Err("The counters could not be read.".into()),
    }
}

/// The whole page: one picture per connection, busiest first. `pace` is
/// how often it reloads itself, in seconds; `None` when paused.
pub fn page(
    speeds: &[(String, Vec<(f64, f64)>)],
    note: Option<&str>,
    pace: Option<i64>,
    theme: Option<&str>,
    role: Option<crate::roles::Role>,
) -> String {
    let refresh = pace.map(|s| format!("<meta http-equiv=\"refresh\" content=\"{s}\">")).unwrap_or_default();
    let mut out = crate::html::bare_page_start("Live speed", theme, &refresh, role);
    // The title on the air, as on every other page; the cards under it.
    out.push_str("<div class=\"frame simple\"><main id=\"main\"><div class=\"column\"><h1>Live speed of each connection</h1></div><section class=\"card\">");
    match pace {
        Some(seconds) => {
            let _ = write!(out, "<p>This page reloads itself every {seconds} s. Each reload reads every connection's counters once; wickd keeps the last {READINGS_KEPT} readings in its memory, only while you watch.</p>");
        }
        None => out.push_str("<p>Paused: this page does not reload itself. Each time you open it, it reads every connection's counters once; wickd keeps the last readings in its memory, only while you watch.</p>"),
    }
    out.push_str("<p>Blue (solid): received. Orange (dashed): sent.</p>");
    paces(pace, &mut out);
    if let Some(note) = note {
        let _ = write!(out, "<p><strong>Could not read:</strong> {}</p>", escape(note));
    }
    if speeds.iter().all(|(_, points)| points.is_empty()) {
        out.push_str("<p>The first points appear after the next reload.</p>");
    }
    out.push_str("</section>");
    // One card per connection, busiest first; one with nothing to draw yet
    // says so where its picture goes, with no scale over nothing.
    for (name, points) in speeds {
        let (rx, tx) = points.last().copied().unwrap_or_default();
        let chart = if peak(points) > 0.0 {
            format!("<span class=\"scale\" aria-hidden=\"true\">{}</span>{}{}", rate(peak(points)), svg(name, points), axis(pace))
        } else {
            "<p class=\"empty\">no traffic yet</p>".to_string()
        };
        let _ = write!(
            out,
            "<section class=\"card\"><h2>{}</h2>{}<div class=\"chart\">{chart}</div></section>",
            escape(name),
            figures(rx, tx, peak(points))
        );
    }
    out.push_str("<p><a href=\"/c/usage\">Back to Usage</a></p></main></div></body></html>");
    out
}

/// A connection's figures as the number tiles every page draws, not a
/// sentence (UX-43): received now, sent now, the window's highest.
fn figures(received: f64, sent: f64, highest: f64) -> String {
    let tile = |id: &str, plain: &str, term: &str, bits: f64| Metric::new(id, plain, term, Figure::BitsPerSecond(bits.max(0.0) as u64));
    let items = vec![
        tile("received", "Received now", "download", received),
        tile("sent", "Sent now", "upload", sent),
        tile("highest", "Highest", "peak in the window", highest),
    ];
    let mut out = String::new();
    crate::html::draw(&Node::Metrics { items }, &mut crate::html::Pen::new(""), &mut out);
    out
}

/// The time marks under a picture (UX-43, K-17): how long ago its left
/// edge is (the readings kept, at the page's pace), its middle, and now.
/// Paused, the page cannot say how far apart its readings are.
fn axis(pace: Option<i64>) -> String {
    let span = pace.map_or(0, |seconds| seconds.unsigned_abs() * (READINGS_KEPT.saturating_sub(1)) as u64);
    let (first, middle) = if span > 0 { (ago(span), ago(span / 2)) } else { ("first reading".to_string(), String::new()) };
    format!("<p class=\"axis\" aria-hidden=\"true\"><span>{first}</span><span>{middle}</span><span>now</span></p>")
}

/// A moment `seconds` before now: "3 min ago", "45 s ago".
fn ago(seconds: u64) -> String {
    if seconds >= 120 {
        format!("{} min ago", (seconds + 30) / 60)
    } else {
        format!("{seconds} s ago")
    }
}

/// The links that change the pace: a track of equal segments, each offered
/// pace and Pause, its label outside it; the pace in use is the current
/// one. Paused, a button beside it reads once more.
fn paces(pace: Option<i64>, out: &mut String) {
    out.push_str("<div class=\"row gap-sm\"><span class=\"muted\">Reload every</span><nav aria-label=\"Reload pace\" class=\"pace\">");
    for seconds in PACES.iter().filter(|s| RELOAD.allows(**s)) {
        let current = if pace == Some(*seconds) { " aria-current=\"true\"" } else { "" };
        let _ = write!(out, "<a href=\"/graphs?every={seconds}\"{current}>{seconds} s</a>");
    }
    let (current, again) = match pace {
        Some(_) => ("", ""),
        None => (" aria-current=\"true\"", "<a class=\"button secondary\" href=\"/graphs?every=pause\">Read once more</a>"),
    };
    let _ = write!(out, "<a href=\"/graphs?every=pause\"{current}>Pause</a></nav>{again}</div>");
}

/// One connection's picture: two lines, scaled to the window's peak (its
/// value is written at the top left, beside the picture), over faint lines
/// at a quarter, half and three quarters of it and a base line; the received
/// line has a soft fill under it. Every
/// colour comes from `/style.css`, by class. The lines keep their width
/// however wide the picture is drawn (`non-scaling-stroke`).
fn svg(name: &str, points: &[(f64, f64)]) -> String {
    let top = peak(points).max(1.0);
    let step = WIDTH / (READINGS_KEPT.saturating_sub(1).max(1)) as f64;
    let start = WIDTH - step * (points.len().saturating_sub(1)) as f64;
    let xy = |i: usize, value: f64| (start + step * i as f64, HEIGHT - value / top * (HEIGHT - 4.0));
    let line = |pick: fn(&(f64, f64)) -> f64| -> String {
        points
            .iter()
            .enumerate()
            .map(|(i, p)| {
                let (x, y) = xy(i, pick(p));
                format!("{x:.1},{y:.1}")
            })
            .collect::<Vec<_>>()
            .join(" ")
    };
    let received = line(|p| p.0);
    let area = format!("{start:.1},{HEIGHT:.1} {received} {WIDTH:.1},{HEIGHT:.1}");
    let grid: String = [0.25, 0.5, 0.75]
        .iter()
        .map(|part| {
            let y = HEIGHT * part;
            format!("<line class=\"grid\" x1=\"0\" y1=\"{y:.1}\" x2=\"{WIDTH}\" y2=\"{y:.1}\" vector-effect=\"non-scaling-stroke\"/>")
        })
        .collect();
    let id = format!("area-{}", name.chars().filter(char::is_ascii_alphanumeric).take(32).collect::<String>());
    format!(
        "<svg class=\"graph\" role=\"img\" aria-label=\"{} speed over the last minutes\" viewBox=\"0 0 {WIDTH} {HEIGHT}\" width=\"100%\" height=\"{HEIGHT}\" preserveAspectRatio=\"none\"><defs><linearGradient id=\"{id}\" x1=\"0\" y1=\"0\" x2=\"0\" y2=\"1\"><stop offset=\"0\" class=\"area-top\"/><stop offset=\"1\" class=\"area-bottom\"/></linearGradient></defs><line class=\"base\" x1=\"0\" y1=\"{HEIGHT}\" x2=\"{WIDTH}\" y2=\"{HEIGHT}\" vector-effect=\"non-scaling-stroke\"/>{grid}<polygon fill=\"url(#{id})\" points=\"{area}\"/><polyline class=\"received\" fill=\"none\" stroke-width=\"2\" vector-effect=\"non-scaling-stroke\" points=\"{received}\"/><polyline class=\"sent\" fill=\"none\" stroke-width=\"2\" stroke-dasharray=\"6 3\" vector-effect=\"non-scaling-stroke\" points=\"{}\"/></svg>",
        escape(name),
        line(|p| p.1)
    )
}

/// A speed in bit/s, in the unit people read: kbit/s, Mbit/s, Gbit/s.
pub fn rate(bits: f64) -> String {
    match bits {
        b if b >= 1e9 => format!("{:.2} Gbit/s", b / 1e9),
        b if b >= 1e6 => format!("{:.1} Mbit/s", b / 1e6),
        b => format!("{:.0} kbit/s", b / 1e3),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    use crate::wick::speeds::tests::reading;

    #[test]
    fn the_page_reloads_itself_and_draws_without_script_or_inline_style() {
        let mut readings = crate::wick::speeds::Readings::default();
        readings.add(reading(0, 0, 0));
        readings.add(reading(3, 3_000_000, 300_000));
        let html = page(&readings.speeds(), None, Some(10), None, None);
        assert!(html.contains("<meta http-equiv=\"refresh\" content=\"10\">"));
        assert!(html.contains("<svg") && html.contains("<polyline class=\"received\""));
        assert!(!html.contains("<script") && !html.contains("style=\""), "the content security policy allows neither");
        assert!(!html.contains("stroke=\"#"), "the line colours come from the theme tokens in /style.css");
    }

    #[test]
    fn a_paused_page_does_not_reload_and_offers_to_read_once_more() {
        let html = page(&[], None, None, None, None);
        assert!(!html.contains("http-equiv=\"refresh\""));
        assert!(html.contains(">Read once more</a>") && html.contains("href=\"/graphs?every=5\""));
    }

    #[test]
    fn a_live_graph_has_time_marks_and_its_figures_are_tiles() {
        // UX-43, K-17: under the picture, how long ago its left edge is, its
        // middle and now; the figures as number tiles, not a sentence.
        let busy = page(&[("eth0".into(), vec![(1_000_000.0, 200_000.0), (3_000_000.0, 500_000.0)])], None, Some(3), None, None);
        assert!(
            busy.contains("<p class=\"axis\" aria-hidden=\"true\"><span>3 min ago</span><span>88 s ago</span><span>now</span></p>"),
            "{busy}"
        );
        assert!(busy.contains("<dl class=\"metrics\">") && busy.contains("Received now") && busy.contains("Highest"), "{busy}");
        assert!(!busy.contains("class=\"readings\""), "no sentence of figures");
        let paused = page(&[("eth0".into(), vec![(1_000_000.0, 0.0)])], None, None, None, None);
        assert!(paused.contains("<span>first reading</span><span></span><span>now</span>"), "{paused}");
    }

    #[test]
    fn the_title_stands_on_the_air_and_the_pace_is_one_track() {
        // UX-24: the page has the shape of every other page: its title
        // before any card; the pace a track of five equal segments with
        // its label outside; a picture with nothing to draw says so.
        let html = page(&[], None, None, None, None);
        let title = html.find("<h1>").unwrap_or(usize::MAX);
        assert!(title < html.find("<section class=\"card\">").unwrap_or(0), "{html}");
        assert!(html.contains("<span class=\"muted\">Reload every</span><nav aria-label=\"Reload pace\" class=\"pace\">"), "{html}");
        assert!(html.contains("aria-current=\"true\">Pause</a></nav>"), "{html}");
        let quiet = page(&[("eth0".into(), vec![(0.0, 0.0), (0.0, 0.0)])], None, Some(10), None, None);
        assert!(quiet.contains("<p class=\"empty\">no traffic yet</p>") && !quiet.contains("class=\"scale\""), "{quiet}");
        let first = page(&[("eth0".into(), Vec::new())], None, Some(10), None, None);
        assert!(
            first.contains("<h2>eth0</h2>") && first.contains("no traffic yet"),
            "a connection's card is drawn before its first reading: {first}"
        );
    }

    #[test]
    fn the_pace_is_asked_in_the_address_within_the_parameters_range() {
        assert_eq!(RELOAD.default, 10, "slower than the 3 s the judge measured");
        assert_eq!(pace_asked("", RELOAD.default), Some(10));
        assert_eq!(pace_asked("every=pause", 10), None);
        assert_eq!(pace_asked("every=5", 10), Some(5));
        assert_eq!(pace_asked("every=1", 10), Some(10), "faster than the range allows");
        assert_eq!(pace_asked("every=x", 7), Some(7));
        assert!(RELOAD.max < crate::wick::speeds::GAP_SECONDS as i64, "the slowest pace still joins its points");
    }
}
