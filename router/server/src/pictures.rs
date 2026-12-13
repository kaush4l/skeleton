//! Pictures wickd draws itself: a history of one number with its p50, p95
//! and p99 written beside it, and a timeline of drops. Both are SVG drawn
//! by the server, with no JavaScript, in the style of the live graphs
//! (`graphs.rs`): coloured only by classes from `/style.css` (the theme's
//! tokens), never by inline style, so the content security policy holds.
//! They carry their own classes (`history`, `timeline`), not the live
//! graphs' `graph`, whose page lays cards out in columns.
//!
//! In plain words: a history is a line through the readings, oldest on the
//! left, newest on the right, with two flat lines from the first reading
//! on, each named at its right end: the usual value ("usual", the p50,
//! dashed) and the bad moments ("1 in 100", dotted): the p99 of a number
//! where lower is better (an answer time), the p1 of one where higher is
//! better (a signal, a link rate, a speed), whose bad moments are its low
//! readings ([`Better`]). The highest and the lowest reading are written
//! at the left, with room above and below so no reading lies on the edge,
//! and the time under it, as the timeline has it. A reading that could
//! not be taken is a small mark on the floor. Beside the picture the same
//! numbers are written out, so the words say everything the picture shows
//! and a screen reader reads them.
//!
//! A timeline has one lane per kind of drop (outage, slow or lossy, signal
//! drop, link rate drop), each lane named at its left in the words the
//! list of drops uses, and one bar per drop from its start to its end, in
//! a hue of its own: an outage red, a slowdown amber, a signal or rate drop
//! blue. Colour is never the only sign: the lane says what a bar is, and
//! the page lists every drop in words beside it (the picture itself is
//! hidden from screen readers, which read the list).
//!
//! Anyone with a [`History`] can draw it: [`history_svg`] takes the window
//! to draw and a function that writes one value with its unit. The web
//! member's record of wickd's own answer times uses it too.
//!
//! Expert terms: inline SVG, sparkline, percentile reference lines,
//! swimlane (Gantt) timeline, `aria-hidden` with an equivalent text list
//! (WCAG 1.1.1, 1.4.1).

use std::fmt::Write as _;

use wick_core::history::{Better, History, Summary};
use wick_core::metric::Reading;
use wick_router::monitoring::{drops, Event, Kind};

use crate::auto_check::unix_now;
use crate::html::escape;
use crate::steady::Steady;
use crate::wick::Wick;

/// A history picture's size, in SVG units: 120 px tall at a desk (96 on a
/// phone, by the stylesheet).
const WIDTH: f64 = 600.0;
const HEIGHT: f64 = 120.0;

/// Room above the highest reading and below the lowest, as a share of the
/// height, so no reading lies on the picture's edge.
const HEADROOM: f64 = 0.08;

/// The room between a line and the word that names it, in pixels.
const WORD_GAP: f64 = 4.0;

/// The height of one lane of the timeline, in SVG units (pixels).
const LANE: f64 = 18.0;

/// The narrowest bar drawn, so a drop of a few seconds is still seen.
const THINNEST: f64 = 2.0;

/// A history drawn from `from` to `until` (seconds since 1970), with its
/// usual value and its bad end (over the readings in the window) written
/// beside it: p50, p95, p99 and the highest when lower is `better`; p50,
/// p5, p1 and the lowest when higher is. `title` names it ("internet,
/// answer times"); `show` writes one value with its unit
/// ([`Reading::Milliseconds`] for answer times).
pub fn history_svg(history: &History, from: u64, until: u64, title: &str, better: Better, show: &dyn Fn(u64) -> Reading) -> String {
    let until = until.max(from + 1);
    let shown: Vec<_> = history.samples().filter(|s| s.at >= from && s.at <= until).collect();
    let summary = Summary::of(shown.iter().map(|s| s.value));
    let words = numbers_in_words(&summary, better, show);
    let read: Vec<u64> = shown.iter().filter_map(|s| s.value).collect();
    let (lowest, highest) = (read.iter().copied().min(), read.iter().copied().max());
    // The scale runs from the lowest reading to the highest, with room
    // above and below; one flat value sits in the middle.
    let (low, high) = match (lowest, highest) {
        (Some(low), Some(high)) if high > low => (low as f64, high as f64),
        (Some(value), _) => (value as f64 - 1.0, value as f64 + 1.0),
        _ => (0.0, 1.0),
    };
    let pad = HEIGHT * HEADROOM;
    let x = |at: u64| (at - from) as f64 / (until - from) as f64 * WIDTH;
    let y = |v: u64| HEIGHT - pad - (v as f64 - low) / (high - low) * (HEIGHT - 2.0 * pad);
    // The usual and the bad lines run from the first reading, not from the
    // window's start: before it nothing was measured.
    let first = shown.iter().find(|s| s.value.is_some()).map_or(WIDTH, |s| x(s.at));
    let mut plot = format!(
        "<svg viewBox=\"0 0 {WIDTH} {HEIGHT}\" width=\"100%\" height=\"100%\" preserveAspectRatio=\"none\"><rect class=\"frame-line\" x=\"0\" y=\"0\" width=\"{WIDTH}\" height=\"{HEIGHT}\" fill=\"none\"/>"
    );
    for at in [pad, HEIGHT / 2.0, HEIGHT - pad] {
        let _ = write!(plot, "<line class=\"grid\" x1=\"0\" x2=\"{WIDTH}\" y1=\"{at:.1}\" y2=\"{at:.1}\"/>");
    }
    // The lines' names sit at their right ends, outside the stretched
    // drawing so their letters keep their shape: above the line, or under
    // it for the lower of two lines too close for both to sit above.
    let lines: Vec<(&str, &str, f64)> = [("p50", "usual", summary.p50), ("tail", "1 in 100", summary.tail(better).one_in_100)]
        .into_iter()
        .filter_map(|(class, word, value)| value.map(|v| (class, word, y(v))))
        .collect();
    let mut names = String::new();
    for (class, word, at) in &lines {
        let _ = write!(plot, "<line class=\"{class}\" x1=\"{first:.1}\" x2=\"{WIDTH}\" y1=\"{at:.1}\" y2=\"{at:.1}\"/>");
        let close_below = lines.iter().any(|(_, _, other)| other < at && at - other < 14.0);
        let (shift, baseline) = if close_below { (WORD_GAP, "hanging") } else { (-WORD_GAP, "auto") };
        let _ = write!(
            names,
            "<text class=\"{class}-name\" x=\"100%\" y=\"{:.2}%\" dy=\"{shift}\" text-anchor=\"end\" dominant-baseline=\"{baseline}\">{word}</text>",
            at / HEIGHT * 100.0
        );
    }
    // One line per run of readings; a missed reading breaks the line and
    // leaves a mark on the floor.
    let mut run: Vec<String> = Vec::new();
    let mut runs = Vec::new();
    for s in &shown {
        match s.value {
            Some(v) => run.push(format!("{:.1},{:.1}", x(s.at), y(v))),
            None => {
                runs.push(std::mem::take(&mut run));
                let _ = write!(
                    plot,
                    "<rect class=\"missed\" x=\"{:.1}\" y=\"{:.1}\" width=\"{THINNEST}\" height=\"4\"/>",
                    x(s.at),
                    HEIGHT - 4.0
                );
            }
        }
    }
    runs.push(run);
    for points in runs.into_iter().filter(|p| !p.is_empty()) {
        let _ = write!(plot, "<polyline class=\"reading\" fill=\"none\" stroke-width=\"1.5\" points=\"{}\"/>", points.join(" "));
    }
    plot.push_str("</svg>");
    let svg = format!(
        "<svg class=\"history\" role=\"img\" aria-label=\"{}: {}\" width=\"100%\" height=\"{HEIGHT}\">{plot}{names}</svg>",
        escape(title),
        escape(&words)
    );
    // The highest and the lowest value at the left, the time under the
    // picture, as the timeline has it: words the eye reads, which a screen
    // reader has from the picture's own label.
    let scale = match (highest, lowest) {
        (Some(high), Some(low)) => {
            format!(
                "<p class=\"scale\" aria-hidden=\"true\"><span>{}</span><span>{}</span></p>",
                escape(&show(high).text()),
                escape(&show(low).text())
            )
        }
        _ => String::new(),
    };
    // Its figures as the number tiles every page draws, under its name
    // (UX-43); the sentence stays the picture's spoken label, and is the
    // caption itself while nothing was read.
    let caption = match figures(&summary, better, show) {
        Some(tiles) => format!("<figcaption><strong>{}</strong></figcaption>{tiles}", escape(title)),
        None => format!("<figcaption><strong>{}</strong>: {}</figcaption>", escape(title), escape(&words)),
    };
    format!("<figure class=\"history\">{svg}{scale}{}{caption}</figure>", axis(until - from))
}

/// A history's figures as number tiles: the usual value, 1 in 20, 1 in
/// 100, the worst, and how many were missed; none while nothing was read.
fn figures(summary: &Summary, better: Better, show: &dyn Fn(u64) -> Reading) -> Option<String> {
    if summary.read == 0 {
        return None;
    }
    let tail = summary.tail(better);
    let (worst, terms) = match better {
        Better::Lower => ("Highest", ["p50", "p95", "p99", "max"]),
        Better::Higher => ("Lowest", ["p50", "p5", "p1", "min"]),
    };
    let tile = |id: &str, plain: &str, term: &str, value: Option<u64>| {
        let reading = value.map_or_else(|| Reading::Unknown("not read".into()), show);
        wick_core::Metric::new(id, plain, term, reading)
    };
    let items = vec![
        tile("usual", "Usually", terms[0], summary.p50),
        tile("one-in-20", "1 in 20", terms[1], tail.one_in_20),
        tile("one-in-100", "1 in 100", terms[2], tail.one_in_100),
        tile("worst", worst, terms[3], tail.worst),
        wick_core::Metric::new("missed", "Missed", "of all", Reading::Count(summary.missed as u64)),
    ];
    let mut out = String::new();
    crate::html::draw(&wick_core::Node::Metrics { items }, &mut crate::html::Pen::new(""), &mut out);
    Some(out)
}

/// The time marks under a picture of the last `seconds`: when it starts,
/// its middle, and now.
fn axis(seconds: u64) -> String {
    format!("<p class=\"axis\" aria-hidden=\"true\"><span>{}</span><span>{}</span><span>now</span></p>", ago(seconds), ago(seconds / 2))
}

/// A moment `seconds` before now, in a time mark's words: "24 h ago",
/// "30 min ago", "45 s ago".
fn ago(seconds: u64) -> String {
    if seconds >= 7_200 || (seconds >= 3_600 && seconds.is_multiple_of(3_600)) {
        format!("{} h ago", (seconds + 1_800) / 3_600)
    } else if seconds >= 120 {
        format!("{} min ago", (seconds + 30) / 60)
    } else {
        format!("{seconds} s ago")
    }
}

/// The numbers beside a history, plain words first, the bad end by
/// `better`: "usually 12 ms · 1 in 20 is 30 ms or more · 1 in 100 is 380
/// ms or more · highest 900 ms · 2 missed of 360 (p50, p95, p99, max)", or
/// "usually -63 dBm · 1 in 20 is -70 dBm or less · 1 in 100 is -80 dBm or
/// less · lowest -82 dBm · 0 missed of 1440 (p50, p5, p1, min)".
pub fn numbers_in_words(summary: &Summary, better: Better, show: &dyn Fn(u64) -> Reading) -> String {
    let text = |v: Option<u64>| v.map_or_else(|| "-".to_string(), |v| show(v).text());
    let all = summary.read + summary.missed;
    if summary.read == 0 {
        return match summary.missed {
            0 => "nothing read yet".into(),
            n => format!("{n} missed of {n}: nothing could be read"),
        };
    }
    let tail = summary.tail(better);
    let (beyond, worst, terms) = match better {
        Better::Lower => ("or more", "highest", "p50, p95, p99, max"),
        Better::Higher => ("or less", "lowest", "p50, p5, p1, min"),
    };
    format!(
        "usually {} · 1 in 20 is {} {beyond} · 1 in 100 is {} {beyond} · {worst} {} · {} missed of {all} ({terms})",
        text(summary.p50),
        text(tail.one_in_20),
        text(tail.one_in_100),
        text(tail.worst),
        summary.missed
    )
}

/// The lane's word and the bar's class for each kind of drop. A lane says
/// what the list of drops beside it calls the same thing; a slowdown is
/// slow answers or many tests lost (the health checks judge both, and the
/// drop's own words say which).
pub fn lane(kind: Kind) -> (&'static str, &'static str) {
    match kind {
        Kind::Outage => ("outage", "outage"),
        Kind::Slowdown => ("slow or lossy", "slowdown"),
        Kind::SignalDrop => ("signal drop", "signal-drop"),
        Kind::RateDrop => ("link rate drop", "rate-drop"),
    }
}

/// The start of a swatch's picture mark: `swatch-slowdown`, made unique on
/// a page as `swatch-slowdown-2` and so on.
pub const SWATCH: &str = "swatch-";

/// The mark a drop's row leaves for its swatch (a picture anchor).
pub fn swatch_mark(kind: Kind) -> String {
    format!("picture-{SWATCH}{}", lane(kind).1)
}

/// A small square in a lane's colour, for the mark `swatch-<class>` (with
/// a number after it when the page has several): it starts a drop's row
/// in the list, so the row and its bar on the timeline share a colour
/// (UX-20). Hidden from screen readers: the badge beside it says the lane.
pub fn swatch(name: &str) -> Option<String> {
    let class = name.strip_prefix(SWATCH)?;
    let class = match class.rsplit_once('-') {
        Some((before, number)) if number.bytes().all(|b| b.is_ascii_digit()) => before,
        _ => class,
    };
    let known = Kind::ALL.iter().map(|kind| lane(*kind).1).find(|known| *known == class)?;
    Some(format!("<span class=\"swatch {known}\" aria-hidden=\"true\"></span>"))
}

/// The drops from `from` to `until` (seconds since 1970) as a timeline,
/// one lane per kind. A drop still going on runs to `until`. The lanes'
/// names and the time marks are HTML beside the picture, so they keep
/// their size on a phone while the bars stretch; all of it is hidden from
/// screen readers, which read the list of drops the page writes beside it.
pub fn timeline_svg(events: &[&Event], from: u64, until: u64) -> String {
    let until = until.max(from + 1);
    let height = Kind::ALL.len() as f64 * LANE;
    let x = |at: u64| (at.clamp(from, until) - from) as f64 / (until - from) as f64 * WIDTH;
    let mut names = String::from("<ul class=\"lanes\">");
    let mut svg = format!(
        "<svg class=\"timeline\" focusable=\"false\" viewBox=\"0 0 {WIDTH} {height}\" width=\"100%\" height=\"{height}\" preserveAspectRatio=\"none\">"
    );
    for (row, kind) in Kind::ALL.iter().enumerate() {
        let (word, _) = lane(*kind);
        let _ = write!(names, "<li>{word}</li>");
        let _ = write!(svg, "<rect class=\"lane\" x=\"0\" y=\"{:.1}\" width=\"{WIDTH}\" height=\"{LANE}\"/>", row as f64 * LANE);
    }
    names.push_str("</ul>");
    for event in events.iter().filter(|e| e.ended.unwrap_or(until) >= from && e.started <= until) {
        let row = Kind::ALL.iter().position(|k| *k == event.kind).unwrap_or(0) as f64;
        let (_, class) = lane(event.kind);
        let start = x(event.started);
        let width = (x(event.ended.unwrap_or(until)) - start).max(THINNEST);
        let _ = write!(
            svg,
            "<rect class=\"{class}\" x=\"{start:.1}\" y=\"{:.1}\" width=\"{width:.1}\" height=\"{:.1}\"><title>{}</title></rect>",
            row * LANE + 3.0,
            LANE - 6.0,
            escape(&format!("{} of {}: {}", event.kind.word(), event.what, event.says))
        );
    }
    svg.push_str("</svg>");
    format!("<div class=\"timeline\" aria-hidden=\"true\">{names}{svg}{}</div>", axis(until - from))
}

/// A drop in one plain sentence: "internet: outage from 10:02:10 to
/// 10:05:40 UTC (3 min): no answer".
pub fn event_words(event: &Event, now: u64) -> String {
    let time = |at: u64| {
        let stamp = wick_router::journal::utc_timestamp(std::time::UNIX_EPOCH + std::time::Duration::from_secs(at));
        stamp.get(11..19).map_or(stamp.clone(), str::to_string)
    };
    let until = match event.ended {
        Some(end) => format!("to {} UTC ({})", time(end), drops::duration_words(event.lasted(now))),
        None => format!("UTC, still going ({} so far)", drops::duration_words(event.lasted(now))),
    };
    format!("{}: {} from {} {until}: {}", event.what, event.kind.word(), time(event.started), event.says)
}

/// Draw every picture a page left a mark for, once the page is drawn and
/// the lifecycle let go: the monitor's and the jobs' ([`PICTURE_MARK`]),
/// and wickd's own answer times (`steady::PICTURES`). A page with neither
/// comes back as it was.
pub fn on_the_page(wick: &Wick, html: String) -> String {
    wickds_answers(&wick.steady, monitors_and_jobs(wick, html))
}

/// What a picture's anchor looks like once drawn (`html.rs` draws an
/// anchor `x` as `<span id="section-x"></span>`).
const PICTURE_MARK: &str = "<span id=\"section-picture-";

/// Draw wickd's pictures after the anchors a page left for them. A page
/// without such an anchor comes back as it was, untouched and without
/// taking any lock.
fn monitors_and_jobs(wick: &Wick, mut html: String) -> String {
    if !html.contains(PICTURE_MARK) {
        return html;
    }
    let names: Vec<String> = html
        .match_indices(PICTURE_MARK)
        .filter_map(|(at, _)| html[at + PICTURE_MARK.len()..].split('"').next().map(str::to_string))
        .collect();
    let (swatches, names): (Vec<String>, Vec<String>) = names.into_iter().partition(|name| name.starts_with(SWATCH));
    let (ours, jobs): (Vec<String>, Vec<String>) = names.into_iter().partition(|name| drawn_from_the_monitor(name));
    let mut drawn = monitors_pictures(wick, ours);
    // A job's picture may ask the machine (the channel map runs `iw`), so it
    // is drawn after the monitor's lock is let go: a slow answer must not
    // hold up the health tick or another page (K-41).
    drawn.extend(jobs.into_iter().filter_map(|job| {
        let svg = crate::lifecycle::draw_picture(&wick.life, &job, wick.now(), wick.machine.as_ref())?;
        Some((job, svg))
    }));
    for (name, svg) in drawn {
        let mark = format!("{PICTURE_MARK}{name}\"></span>");
        if let Some(at) = html.find(&mark) {
            html.insert_str(at + mark.len(), &svg);
        }
    }
    // A drop's swatch stands in place of its mark, so the row has no empty
    // first item (UX-20).
    for name in swatches {
        if let Some(swatch) = swatch(&name) {
            html = html.replacen(&format!("{PICTURE_MARK}{name}\"></span>"), &swatch, 1);
        }
    }
    html
}

/// Is this picture drawn from the monitor's own numbers (its histories and
/// drops), not by a job?
fn drawn_from_the_monitor(name: &str) -> bool {
    matches!(name, "timeline" | "numbers") || name.starts_with("check-")
}

/// The monitor's own pictures, drawn under its lock from numbers only: no
/// machine is asked here.
fn monitors_pictures(wick: &Wick, names: Vec<String>) -> Vec<(String, String)> {
    if names.is_empty() {
        return Vec::new();
    }
    let now = unix_now();
    let monitor = wick.health.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    let rules = monitor.rules();
    let day = now.saturating_sub(rules.get(&drops::DAY_HOURS) * 3_600);
    let detail = now.saturating_sub(rules.get(&drops::DETAIL_MINUTES) * 60);
    let lower = wick_core::history::Better::Lower;
    let ms = |v: u64| Reading::Milliseconds(v);
    let number = |n: &wick_router::monitoring::Number| {
        let unit = n.unit;
        history_svg(&n.history, day, now, &format!("{}, the last day", n.plain), n.better, &|v| unit.reading(v))
    };
    let check = |check: &str| {
        let (_, times) = monitor.answer_times().into_iter().find(|(n, _)| *n == check)?;
        let hour: &History = &times.detail;
        Some(
            history_svg(hour, detail, now, &format!("{check}, every answer time"), lower, &ms)
                + &history_svg(&times.day, day, now, &format!("{check}, each step's p99, the last day"), lower, &ms),
        )
    };
    names
        .into_iter()
        .filter_map(|name| {
            let svg = match name.as_str() {
                "timeline" => timeline_svg(&monitor.events().collect::<Vec<_>>(), day, now),
                "numbers" => monitor.numbers().iter().map(number).collect(),
                other => check(other.strip_prefix("check-")?)?,
            };
            Some((name, svg))
        })
        .collect()
}

/// Each kind's kept answer times drawn after the card's picture anchor,
/// with the monitor's drawing of a history (`pictures::history_svg`: the
/// times, and p50/p95/p99 written beside them). Called once the page is
/// drawn and the lifecycle let go; a page without the card is unchanged.
fn wickds_answers(steady: &Steady, mut html: String) -> String {
    let mark = format!("<span id=\"section-{}\"></span>", crate::steady::PICTURES);
    let Some(at) = html.find(&mark) else { return html };
    let now = crate::steady::unix_seconds();
    let svg: String = crate::steady::KINDS
        .iter()
        .filter_map(|kind| {
            let history = steady.history(*kind);
            let from = history.samples().next()?.at;
            let title = format!("{}, the newest answer times", kind.plain());
            // Kept in microseconds and drawn as they were: an answer under
            // 1 ms is not rounded up to 1 ms (K-75).
            let ms = |micros: u64| Reading::Microseconds(micros);
            // An answer time is better lower: its bad end is the high tail.
            Some(history_svg(&history, from, now, &title, wick_core::history::Better::Lower, &ms))
        })
        .collect();
    html.insert_str(at + mark.len(), &svg);
    html
}

#[cfg(test)]
mod tests {
    use super::*;

    fn history(values: &[Option<u64>]) -> History {
        let mut h = History::new(values.len().max(1));
        for (i, v) in values.iter().enumerate() {
            h.push(1_000 + i as u64 * 10, *v);
        }
        h
    }

    #[test]
    fn a_history_is_drawn_with_its_p50_p95_and_p99_written_beside_it() {
        let mut values = vec![Some(12); 98];
        values.extend([Some(380), Some(900), None]);
        let html = history_svg(&history(&values), 1_000, 2_000, "internet, answer times", Better::Lower, &Reading::Milliseconds);
        assert!(html.contains("usually 12 ms · 1 in 20 is 12 ms or more · 1 in 100 is 380 ms or more · highest 900 ms · 1 missed of 101"));
        assert!(html.contains("<line class=\"p50\"") && html.contains("<line class=\"tail\""));
        assert_eq!(html.matches("<polyline").count(), 1, "the miss is the last reading: one line");
        assert!(html.contains("<rect class=\"missed\""));
        assert!(!html.contains("style=\"") && !html.contains("<script") && !html.contains("stroke=\"#"), "theme classes only");
    }

    #[test]
    fn a_miss_in_the_middle_breaks_the_line_and_names_are_escaped() {
        let html = history_svg(&history(&[Some(1), None, Some(2)]), 0, 2_000, "<b>x</b>", Better::Lower, &Reading::Count);
        assert_eq!(html.matches("<polyline").count(), 2);
        assert!(!html.contains("<b>") && html.contains("&lt;b&gt;"));
        assert!(history_svg(&History::new(3), 0, 10, "empty", Better::Lower, &Reading::Count).contains("nothing read yet"));
    }

    #[test]
    fn a_higher_is_better_history_shows_its_low_tail() {
        // A signal kept as decibels above -100 dBm: 37 is -63 dBm, 20 is -80.
        let mut values = vec![Some(37); 99];
        values.push(Some(20));
        let dbm = |v: u64| Reading::Dbm(i32::try_from(v).unwrap_or(0) - 100);
        let html = history_svg(&history(&values), 1_000, 2_000, "signal", Better::Higher, &dbm);
        assert!(
            html.contains("usually -63 dBm · 1 in 20 is -63 dBm or less · 1 in 100 is -80 dBm or less · lowest -80 dBm · 0 missed of 100 (p50, p5, p1, min)"),
            "{html}"
        );
        assert!(!html.contains("or more") && !html.contains("highest"));
        let tail_at =
            |svg: &str| svg.split("<line class=\"tail\"").nth(1).and_then(|l| l.split("y1=\"").nth(1)).map(|y| y[..4].to_string());
        assert_eq!(
            tail_at(&html),
            Some("110.".into()),
            "the tail line sits at the low reading (-80 dBm: the scale's floor, 8 % above the edge), not the top"
        );
    }

    #[test]
    fn a_historys_figures_are_tiles_under_a_short_caption() {
        // UX-43: the caption is the history's name; its figures are number
        // tiles; the sentence stays the picture's spoken label.
        let mut values = vec![Some(12); 98];
        values.extend([Some(380), Some(900)]);
        let html = history_svg(&history(&values), 0, 2_000, "internet, answer times", Better::Lower, &Reading::Milliseconds);
        let caption = html.split("<figcaption>").nth(1).and_then(|c| c.split("</figcaption>").next()).unwrap_or_default();
        assert!(caption.chars().count() <= 60, "{caption}");
        assert!(html.contains("</figcaption><dl class=\"metrics\">"), "{html}");
        assert!(html.contains("1 in 100") && html.contains("Missed"), "{html}");
        assert!(html.contains("aria-label=\"internet, answer times: usually 12 ms"), "{html}");
        let empty = history_svg(&history(&[None, None]), 0, 2_000, "internet, answer times", Better::Lower, &Reading::Milliseconds);
        assert!(
            empty.contains("<figcaption><strong>internet, answer times</strong>: 2 missed of 2: nothing could be read</figcaption>"),
            "{empty}"
        );
    }

    #[test]
    fn a_history_can_be_read_off_its_picture() {
        // UX-9: the highest and lowest values on a scale at the left, the
        // time marks under it, the usual and the bad lines named at their
        // right ends and drawn only where there are readings, and room
        // above and below so no reading lies on the edge.
        let mut values = vec![Some(12); 98];
        values.extend([Some(380), Some(900)]);
        let html = history_svg(&history(&values), 0, 2_000, "internet, answer times", Better::Lower, &Reading::Milliseconds);
        assert!(html.contains("<p class=\"scale\" aria-hidden=\"true\"><span>900 ms</span><span>12 ms</span></p>"), "{html}");
        assert!(
            html.contains("<p class=\"axis\" aria-hidden=\"true\"><span>33 min ago</span><span>17 min ago</span><span>now</span></p>"),
            "{html}"
        );
        assert!(html.contains("height=\"120\""));
        assert!(html.contains(">usual</text>") && html.contains(">1 in 100</text>"));
        assert_eq!(html.matches("<line class=\"grid\"").count(), 3);
        // The first reading is at 1000 s of 2000: the lines start half way.
        assert!(html.contains("<line class=\"p50\" x1=\"300.0\""), "{html}");
        let ys: Vec<f64> = html
            .split("<polyline")
            .nth(1)
            .and_then(|p| p.split("points=\"").nth(1))
            .and_then(|p| p.split('"').next())
            .map(|p| p.split(' ').filter_map(|xy| xy.split(',').nth(1)?.parse().ok()).collect())
            .unwrap_or_default();
        assert!(ys.iter().all(|y| (9.0..=111.0).contains(y)), "8 % of room above and below: {ys:?}");
    }

    #[test]
    fn a_time_mark_says_hours_minutes_or_seconds() {
        assert_eq!([ago(86_400), ago(3_600), ago(1_800), ago(90), ago(5)], ["24 h ago", "1 h ago", "30 min ago", "90 s ago", "5 s ago"]);
    }

    #[test]
    fn a_timeline_has_a_named_lane_per_kind_and_a_bar_per_drop() {
        let outage = Event { kind: Kind::Outage, what: "internet".into(), started: 1_000, ended: Some(1_005), says: "no answer".into() };
        let slow = Event { kind: Kind::Slowdown, what: "dns".into(), started: 50_000, ended: None, says: "<slow>".into() };
        let svg = timeline_svg(&[&outage, &slow], 0, 86_400);
        // The lanes say what the list under them says (UX-20); a slowdown
        // covers a lossy link too (the health checks judge both).
        for word in [
            "<li>outage</li>",
            "<li>slow or lossy</li>",
            "<li>signal drop</li>",
            "<li>link rate drop</li>",
            ">24 h ago<",
            ">12 h ago<",
            ">now<",
        ] {
            assert!(svg.contains(word), "{word}");
        }
        assert!(svg.contains("<rect class=\"outage\"") && svg.contains("width=\"2.0\""), "a 5 s outage is still seen");
        assert!(svg.contains("<rect class=\"slowdown\"") && svg.contains("&lt;slow&gt;"));
        assert!(svg.contains("aria-hidden=\"true\""), "screen readers read the list beside it");
        assert_eq!(event_words(&outage, 2_000), "internet: outage from 00:16:40 to 00:16:45 UTC (5 s): no answer");
        assert!(event_words(&slow, 50_120).ends_with("UTC, still going (2 min so far): <slow>"));
    }

    /// UX-20: a drop's swatch stands in place of its mark.
    #[test]
    fn a_swatch_stands_in_place_of_its_mark() {
        let html = format!("<div>{PICTURE_MARK}swatch-slowdown-2\"></span> slow</div>");
        let (wick, folder) = crate::handler_tests::wick("pictures-swatch");
        assert_eq!(on_the_page(&wick, html), "<div><span class=\"swatch slowdown\" aria-hidden=\"true\"></span> slow</div>");
        let _ = std::fs::remove_dir_all(folder);
    }

    /// The simulated machine, whose first look waits until the test lets it
    /// go, saying when it has begun: a slow `iw`, held still.
    struct HeldLook {
        inner: wick_router::simulated::Simulated,
        began: std::sync::Mutex<Option<std::sync::mpsc::Sender<()>>>,
        go: std::sync::Mutex<std::sync::mpsc::Receiver<()>>,
    }

    impl wick_router::machine::Machine for HeldLook {
        fn name(&self) -> &'static str {
            self.inner.name()
        }
        fn look(&self, asking: &wick_core::WayAbout, look: &wick_core::Look) -> wick_core::Answer {
            if let Some(began) = self.began.lock().unwrap_or_else(|p| p.into_inner()).take() {
                let _ = began.send(());
                let _ = self.go.lock().unwrap_or_else(|p| p.into_inner()).recv_timeout(std::time::Duration::from_secs(10));
            }
            self.inner.look(asking, look)
        }
        fn run(&self, asking: &wick_core::WayAbout, command: &wick_core::Command) -> Result<String, String> {
            self.inner.run(asking, command)
        }
        fn has(&self, thing: &wick_core::Thing) -> bool {
            self.inner.has(thing)
        }
    }

    /// K-41: the channel map asks the machine (`iw`); while it waits for the
    /// answer, the health tick and every other page may take the monitor's
    /// lock.
    #[test]
    fn the_monitors_lock_is_free_while_a_picture_asks_the_machine() {
        let (wick, folder) = crate::handler_tests::wick("monitor-held-look");
        let (began, has_begun) = std::sync::mpsc::channel();
        let (go, gone) = std::sync::mpsc::channel();
        let mut wick = wick.into_inner();
        let held = HeldLook {
            inner: wick_router::simulated::Simulated::new(),
            began: std::sync::Mutex::new(Some(began)),
            go: std::sync::Mutex::new(gone),
        };
        if let Some(own) = std::sync::Arc::get_mut(&mut wick) {
            own.machine = std::sync::Arc::new(held);
        }
        let shared = std::sync::Arc::clone(&wick);
        let page = format!("<p>{PICTURE_MARK}wifi-channel-map\"></span></p>");
        let drawing = std::thread::spawn(move || on_the_page(&shared, page));
        let asked = has_begun.recv_timeout(std::time::Duration::from_secs(10)).is_ok();
        let free = wick.health.try_lock().is_ok();
        let _ = go.send(());
        let drawn = drawing.join().unwrap_or_default();
        assert!(asked, "the channel map asks the machine");
        assert!(free, "the monitor's lock is not held while the machine answers");
        assert!(drawn.contains("<svg"), "and the map is still drawn: {drawn}");
        let _ = std::fs::remove_dir_all(folder);
    }

    /// K-75: the answer-time picture draws a time under 1 ms as it was, not
    /// rounded up to a whole millisecond.
    #[test]
    fn the_answer_time_picture_keeps_times_under_a_millisecond() {
        let layer = Steady::new(&wick_core::Tuning::default());
        let (api, ok) = (crate::steady::Kind::Api, actix_web::http::StatusCode::OK);
        layer.record(api, std::time::Duration::from_micros(120), ok, crate::steady::unix_seconds());
        let html = wickds_answers(&layer, format!("<span id=\"section-{}\"></span>", crate::steady::PICTURES));
        assert!(html.contains("0.12 ms"), "{html}");
        assert!(!html.contains(">1 ms") && !html.contains(" 1 ms"), "{html}");
    }
}
