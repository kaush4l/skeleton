//! The live graphs' readings, kept between two reloads of the page
//! (`graphs.rs` draws them): every connection's counters, the newest
//! [`READINGS_KEPT`], and only while someone watches. `Wick` holds them.

use std::collections::VecDeque;
use std::time::Duration;

use wick_core::state::{At, Cap, Column, Counted, Held, Row, Shown, Table, Touch};

/// How many readings wickd keeps: 60 x 10 s = ten minutes of graph at the
/// default pace.
pub const READINGS_KEPT: usize = 60;

/// A reading older than this is not joined to the next one: nobody was
/// watching in between, so the graph starts again. Longer than the slowest
/// pace (`graphs_reload_seconds`' most).
pub const GAP_SECONDS: u64 = 30;

/// The most connections drawn (the busiest ones: the fastest in the
/// window, then the most bytes since they came up).
const MOST_GRAPHS: usize = 8;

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

pub fn peak(points: &[(f64, f64)]) -> f64 {
    points.iter().map(|(rx, tx)| rx.max(*tx)).fold(0.0, f64::max)
}

/// The live graphs' readings: the state view's table.
pub static READINGS: Table = Table {
    id: "graph-readings",
    plain: "The live graphs' readings",
    expert: "link counters, sampled",
    row: "one reading of every connection's counters",
    columns: &[
        Column { key: "at", plain: "Read", expert: "since start", shown: Shown::Open },
        Column { key: "links", plain: "Connections", expert: "links", shown: Shown::Open },
    ],
    held: Held::Memory,
    cap: Cap::Constant("READINGS_KEPT", READINGS_KEPT as u64),
    steps: &[Touch { at: At::Request, writes: true, function: "Readings::add" }],
    source: file!(),
};

impl Readings {
    /// The readings table, with at most `rows` rows, oldest first.
    pub fn state(&self, rows: usize) -> (Counted, Vec<Row>) {
        let link = std::mem::size_of::<(String, u64, u64)>() + 16;
        let bytes: usize = self.kept.iter().map(|r| std::mem::size_of::<Reading>() + r.links.len() * link).sum();
        let counted = Counted::new(&READINGS, self.kept.len(), bytes);
        let shown = self
            .kept
            .iter()
            .take(rows)
            .map(|r| Row::new().cell("at", format!("{} s", r.at.as_secs())).cell("links", r.links.len().to_string()));
        (counted, shown.collect())
    }
}

#[cfg(test)]
pub mod tests {
    use super::*;

    pub fn reading(at: u64, rx: u64, tx: u64) -> Reading {
        Reading { at: Duration::from_secs(at), links: vec![("wlx020000000a90".into(), rx, tx)] }
    }

    #[test]
    fn speeds_are_the_differences_between_readings_in_bits_per_second() {
        let mut readings = Readings::default();
        readings.add(reading(0, 0, 0));
        readings.add(reading(3, 3_000_000, 300_000));
        let speeds = readings.speeds();
        assert_eq!(speeds[0].1, vec![(8_000_000.0, 800_000.0)]);
        assert_eq!(crate::graphs::rate(8_000_000.0), "8.0 Mbit/s");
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
}
