//! Pictures wickd draws itself: a history of one number with its p50, p95
//! and p99 written beside it, and a timeline of drops. Both are SVG drawn
//! by the server, with no JavaScript, in the style of the live graphs
//! (`graphs.rs`): coloured only by classes from `/style.css` (the theme's
//! tokens), never by inline style, so the content security policy holds.
//! They carry their own classes (`history`, `timeline`), not the live
//! graphs' `graph`, whose page lays cards out in columns.
//!
//! In plain words: a history is a line through the readings, oldest on the
//! left, newest on the right, with two flat lines across: the usual value
//! (p50, dashed) and the bad moments (dotted): the p99 of a number where
//! lower is better (an answer time), the p1 of one where higher is better
//! (a signal, a link rate, a speed), whose bad moments are its low
//! readings ([`Better`]). A reading that could not be taken is a small
//! mark on the floor. Beside the picture the same
//! numbers are written out, so the words say everything the picture shows
//! and a screen reader reads them.
//!
//! A timeline has one lane per kind of drop (outage, slowdown, signal drop,
//! link rate drop), each lane named in words at its left, and one bar per
//! drop from its start to its end. Colour is never the only sign: the lane
//! says what a bar is, and the page lists every drop in words beside it
//! (the picture itself is hidden from screen readers, which read the list).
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

use crate::html::escape;

/// A history picture's size, in SVG units.
const WIDTH: f64 = 600.0;
const HEIGHT: f64 = 60.0;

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
    let top = summary.highest.unwrap_or(1).max(1) as f64;
    let x = |at: u64| (at - from) as f64 / (until - from) as f64 * WIDTH;
    let y = |v: u64| HEIGHT - v as f64 / top * (HEIGHT - 4.0);
    let mut svg = format!(
        "<svg class=\"history\" role=\"img\" aria-label=\"{}: {}\" viewBox=\"0 0 {WIDTH} {HEIGHT}\" width=\"100%\" height=\"{HEIGHT}\" preserveAspectRatio=\"none\"><rect class=\"frame-line\" x=\"0\" y=\"0\" width=\"{WIDTH}\" height=\"{HEIGHT}\" fill=\"none\"/>",
        escape(title),
        escape(&words)
    );
    for (class, value) in [("p50", summary.p50), ("tail", summary.tail(better).one_in_100)] {
        if let Some(v) = value {
            let _ = write!(svg, "<line class=\"{class}\" x1=\"0\" x2=\"{WIDTH}\" y1=\"{0:.1}\" y2=\"{0:.1}\"/>", y(v));
        }
    }
    // One line per run of readings; a missed reading breaks the line and
    // leaves a mark on the floor.
    let mut run: Vec<String> = Vec::new();
    let mut lines = Vec::new();
    for s in &shown {
        match s.value {
            Some(v) => run.push(format!("{:.1},{:.1}", x(s.at), y(v))),
            None => {
                lines.push(std::mem::take(&mut run));
                let _ = write!(
                    svg,
                    "<rect class=\"missed\" x=\"{:.1}\" y=\"{:.1}\" width=\"{THINNEST}\" height=\"4\"/>",
                    x(s.at),
                    HEIGHT - 4.0
                );
            }
        }
    }
    lines.push(run);
    for points in lines.into_iter().filter(|p| !p.is_empty()) {
        let _ = write!(svg, "<polyline class=\"reading\" fill=\"none\" stroke-width=\"1.5\" points=\"{}\"/>", points.join(" "));
    }
    svg.push_str("</svg>");
    format!("<figure class=\"history\">{svg}<figcaption><strong>{}</strong>: {}</figcaption></figure>", escape(title), escape(&words))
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

/// The lane's word and the bar's class for each kind of drop.
fn lane(kind: Kind) -> (&'static str, &'static str) {
    match kind {
        Kind::Outage => ("down", "outage"),
        Kind::Slowdown => ("slow", "slowdown"),
        Kind::SignalDrop => ("signal", "signal-drop"),
        Kind::RateDrop => ("link rate", "rate-drop"),
    }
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
    let hours = (until - from) / 3_600;
    format!(
        "<div class=\"timeline\" aria-hidden=\"true\">{names}{svg}<p class=\"axis\"><span>{hours} h ago</span><span>{} h ago</span><span>now</span></p></div>",
        hours / 2
    )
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
        assert_eq!(tail_at(&html), Some("29.7".into()), "the tail line sits at the low reading (-80 dBm: 60 - 20 / 37 x 56), not the top");
    }

    #[test]
    fn a_timeline_has_a_named_lane_per_kind_and_a_bar_per_drop() {
        let outage = Event { kind: Kind::Outage, what: "internet".into(), started: 1_000, ended: Some(1_005), says: "no answer".into() };
        let slow = Event { kind: Kind::Slowdown, what: "dns".into(), started: 50_000, ended: None, says: "<slow>".into() };
        let svg = timeline_svg(&[&outage, &slow], 0, 86_400);
        for word in ["<li>down</li>", "<li>slow</li>", "<li>signal</li>", "<li>link rate</li>", ">24 h ago<", ">12 h ago<", ">now<"] {
            assert!(svg.contains(word), "{word}");
        }
        assert!(svg.contains("<rect class=\"outage\"") && svg.contains("width=\"2.0\""), "a 5 s outage is still seen");
        assert!(svg.contains("<rect class=\"slowdown\"") && svg.contains("&lt;slow&gt;"));
        assert!(svg.contains("aria-hidden=\"true\""), "screen readers read the list beside it");
        assert_eq!(event_words(&outage, 2_000), "internet: outage from 00:16:40 to 00:16:45 UTC (5 s): no answer");
        assert!(event_words(&slow, 50_120).ends_with("UTC, still going (2 min so far): <slow>"));
    }
}
