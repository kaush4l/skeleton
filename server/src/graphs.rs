//! Realtime graphs: each connection's speed over the last few minutes,
//! drawn by the server as a picture (SVG) on a page that reloads itself,
//! with no JavaScript (row 96; LuCI's Status › Realtime Graphs, DD-WRT's
//! Status › Bandwidth).
//!
//! In plain words: every few seconds the page asks again. Each time, wickd
//! reads every connection's byte counters once, remembers the reading, and
//! draws a line through the speeds between readings: how fast each
//! connection received and sent, a point every few seconds. wickd keeps only
//! the last [`READINGS_KEPT`] readings, in memory, and only while someone
//! watches: nothing is read when nobody looks, and nothing is written down.
//!
//! | Route | What it does |
//! |---|---|
//! | `GET /graphs` | read the counters once, draw the page, reload it in [`RELOAD_SECONDS`] |
//!
//! Who may: the logged-in owner only (the guard sends anyone else to the
//! login page). What it changes: nothing. It reads `ip -j -s link` through
//! the machine, under the usage job's link-counters declaration, so only a
//! question that way may ask, and the root helper never sees a new one.
//!
//! Expert terms: interface counters (`stats64`), rate = difference of bytes
//! x 8 / seconds between readings; `<meta http-equiv="refresh">` (WHATWG
//! HTML, "Refresh" pragma); inline SVG with presentation attributes only, so
//! the page keeps its content security policy (no inline style or script).

use std::collections::VecDeque;
use std::fmt::Write as _;
use std::time::Duration;

use actix_web::{web, HttpMessage, HttpRequest, HttpResponse};
use wick_core::Answer;
use wick_router::jobs::usage::{self, link_counters};
use wick_router::programs::ip;

use crate::guard::Visitor;
use crate::html::escape;
use crate::Wick;

/// How often the page reloads itself, and so how far apart the points are.
pub const RELOAD_SECONDS: u64 = 3;

/// How many readings wickd keeps: 60 x 3 s = three minutes of graph.
pub const READINGS_KEPT: usize = 60;

/// A reading older than this is not joined to the next one: nobody was
/// watching in between, so the graph starts again.
const GAP_SECONDS: u64 = 30;

/// The most connections drawn (the busiest ones: the fastest in the
/// window, then the most bytes since they came up).
const MOST_GRAPHS: usize = 8;

/// The picture's size, in SVG units.
const WIDTH: f64 = 600.0;
const HEIGHT: f64 = 120.0;

/// One reading: when (since wickd started) and every connection's counters.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Reading {
    pub at: Duration,
    /// (connection, bytes received, bytes sent)
    pub links: Vec<(String, u64, u64)>,
}

/// The readings wickd remembers between two reloads of the page.
#[derive(Debug, Default)]
pub struct Readings {
    kept: VecDeque<Reading>,
}

impl Readings {
    /// Keep a new reading; forget the oldest beyond [`READINGS_KEPT`], and
    /// every older one after a gap (nobody watched).
    pub fn add(&mut self, reading: Reading) {
        if self.kept.back().is_some_and(|last| reading.at.saturating_sub(last.at) > Duration::from_secs(GAP_SECONDS)) {
            self.kept.clear();
        }
        self.kept.push_back(reading);
        while self.kept.len() > READINGS_KEPT {
            self.kept.pop_front();
        }
    }

    /// Each connection's speeds between readings, in bit/s, oldest first:
    /// (connection, [(received, sent)]). A counter that went down (the
    /// connection restarted) gives no point.
    pub fn speeds(&self) -> Vec<(String, Vec<(f64, f64)>)> {
        let mut names: Vec<String> = self.kept.back().map(|r| r.links.iter().map(|(n, _, _)| n.clone()).collect()).unwrap_or_default();
        names.sort();
        let mut graphs = Vec::new();
        for name in names {
            let mut points = Vec::new();
            for pair in self.kept.iter().collect::<Vec<_>>().windows(2) {
                let seconds = pair[1].at.saturating_sub(pair[0].at).as_secs_f64();
                let find = |r: &Reading| r.links.iter().find(|(n, _, _)| n == &name).map(|(_, rx, tx)| (*rx, *tx));
                if let (Some((rx0, tx0)), Some((rx1, tx1))) = (find(pair[0]), find(pair[1])) {
                    if seconds > 0.0 && rx1 >= rx0 && tx1 >= tx0 {
                        points.push(((rx1 - rx0) as f64 * 8.0 / seconds, (tx1 - tx0) as f64 * 8.0 / seconds));
                    }
                }
            }
            graphs.push((name, points));
        }
        // Busiest first: the highest speed seen, then the most bytes so far.
        let total = |name: &str| self.kept.back().and_then(|r| r.links.iter().find(|(n, _, _)| n == name)).map_or(0, |(_, rx, tx)| rx + tx);
        graphs.sort_by(|a, b| peak(&b.1).total_cmp(&peak(&a.1)).then(total(&b.0).cmp(&total(&a.0))));
        graphs.truncate(MOST_GRAPHS);
        graphs
    }
}

fn peak(points: &[(f64, f64)]) -> f64 {
    points.iter().map(|(rx, tx)| rx.max(*tx)).fold(0.0, f64::max)
}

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
    HttpResponse::Ok()
        .content_type("text/html; charset=utf-8")
        .insert_header(("cache-control", "no-store"))
        .body(page(&speeds, note.as_deref()))
}

/// Read every connection's counters once, through the machine, as the
/// usage job's link-counters way (its declaration allows exactly this).
fn read_counters(wick: &Wick) -> Result<Reading, String> {
    let machine = wick.life().machine();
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

/// The whole page: one picture per connection, busiest first.
pub fn page(speeds: &[(String, Vec<(f64, f64)>)], note: Option<&str>) -> String {
    let mut out = format!(
        "<!doctype html><html lang=\"en\"><head><meta charset=\"utf-8\"><meta name=\"viewport\" content=\"width=device-width, initial-scale=1\"><meta http-equiv=\"refresh\" content=\"{RELOAD_SECONDS}\"><title>Live speed · wick-router</title><link rel=\"stylesheet\" href=\"/style.css\"></head><body><div class=\"frame simple\"><main id=\"main\"><section class=\"card\"><h1>Live speed of each connection</h1><p>This page reloads itself every {RELOAD_SECONDS} s. Each reload reads every connection's counters once; wickd keeps the last {READINGS_KEPT} readings in its memory, only while you watch. Blue (solid): received. Orange (dashed): sent.</p>"
    );
    if let Some(note) = note {
        let _ = write!(out, "<p><strong>Could not read:</strong> {}</p>", escape(note));
    }
    let drawn: Vec<&(String, Vec<(f64, f64)>)> = speeds.iter().filter(|(_, points)| !points.is_empty()).collect();
    if drawn.is_empty() {
        out.push_str("<p>The first points appear after the next reload.</p>");
    }
    for (name, points) in drawn {
        let (rx, tx) = points.last().copied().unwrap_or_default();
        let _ = write!(
            out,
            "<h2>{}</h2><p>now {} received, {} sent; peak {}</p>{}",
            escape(name),
            rate(rx),
            rate(tx),
            rate(peak(points)),
            svg(name, points)
        );
    }
    out.push_str("<p><a href=\"/c/usage\">Back to Usage</a></p></section></main></div></body></html>");
    out
}

/// One connection's picture: two lines, scaled to the window's peak.
fn svg(name: &str, points: &[(f64, f64)]) -> String {
    let top = peak(points).max(1.0);
    let step = WIDTH / (READINGS_KEPT.saturating_sub(1).max(1)) as f64;
    let line = |pick: fn(&(f64, f64)) -> f64| -> String {
        let start = WIDTH - step * (points.len().saturating_sub(1)) as f64;
        points
            .iter()
            .enumerate()
            .map(|(i, p)| format!("{:.1},{:.1}", start + step * i as f64, HEIGHT - pick(p) / top * (HEIGHT - 4.0)))
            .collect::<Vec<_>>()
            .join(" ")
    };
    format!(
        "<svg role=\"img\" aria-label=\"{} speed over the last minutes\" viewBox=\"0 0 {WIDTH} {HEIGHT}\" width=\"100%\" height=\"{HEIGHT}\" preserveAspectRatio=\"none\"><rect x=\"0\" y=\"0\" width=\"{WIDTH}\" height=\"{HEIGHT}\" fill=\"none\" stroke=\"#8888\"/><polyline fill=\"none\" stroke=\"#2b7bd6\" stroke-width=\"2\" points=\"{}\"/><polyline fill=\"none\" stroke=\"#d9822b\" stroke-width=\"2\" stroke-dasharray=\"6 3\" points=\"{}\"/></svg>",
        escape(name),
        line(|p| p.0),
        line(|p| p.1)
    )
}

/// A speed in bit/s, in the unit people read: kbit/s, Mbit/s, Gbit/s.
fn rate(bits: f64) -> String {
    match bits {
        b if b >= 1e9 => format!("{:.2} Gbit/s", b / 1e9),
        b if b >= 1e6 => format!("{:.1} Mbit/s", b / 1e6),
        b => format!("{:.0} kbit/s", b / 1e3),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn reading(at: u64, rx: u64, tx: u64) -> Reading {
        Reading { at: Duration::from_secs(at), links: vec![("wlx020000000a90".into(), rx, tx)] }
    }

    #[test]
    fn speeds_are_the_differences_between_readings_in_bits_per_second() {
        let mut readings = Readings::default();
        readings.add(reading(0, 0, 0));
        readings.add(reading(3, 3_000_000, 300_000));
        let speeds = readings.speeds();
        assert_eq!(speeds[0].1, vec![(8_000_000.0, 800_000.0)]);
        assert_eq!(rate(8_000_000.0), "8.0 Mbit/s");
    }

    #[test]
    fn a_restart_gives_no_point_and_a_long_gap_starts_again() {
        let mut readings = Readings::default();
        readings.add(reading(0, 5_000, 5_000));
        readings.add(reading(3, 1_000, 1_000));
        assert!(readings.speeds()[0].1.is_empty(), "a counter that went down");
        readings.add(reading(100, 2_000, 2_000));
        assert_eq!(readings.kept.len(), 1, "nobody watched for 97 s");
    }

    #[test]
    fn only_the_last_readings_are_kept() {
        let mut readings = Readings::default();
        for i in 0..(READINGS_KEPT as u64 + 10) {
            readings.add(reading(i * 3, i * 1_000, 0));
        }
        assert_eq!(readings.kept.len(), READINGS_KEPT);
    }

    #[test]
    fn the_page_reloads_itself_and_draws_without_script_or_inline_style() {
        let mut readings = Readings::default();
        readings.add(reading(0, 0, 0));
        readings.add(reading(3, 3_000_000, 300_000));
        let html = page(&readings.speeds(), None);
        assert!(html.contains("<meta http-equiv=\"refresh\" content=\"3\">"));
        assert!(html.contains("<svg") && html.contains("<polyline"));
        assert!(!html.contains("<script") && !html.contains("style=\""), "the content security policy allows neither");
    }
}
