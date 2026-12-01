//! A history: the last readings of one number, kept so a page can say how it
//! has been, not only how it is now.
//!
//! A number on its own says little: "the name lookup took 12 ms" is good news
//! until you learn that one lookup in a hundred takes two seconds. The monitor
//! reads each number every so often and keeps the readings in a [`History`].
//! From it a page shows the usual value (p50), the bad moments, the worst
//! one, and how many times nothing could be read at all, which is its own
//! kind of bad news. Which end is bad depends on the number ([`Better`]):
//! for an answer time the bad moments are the high readings (p95, p99, the
//! highest); for a signal, a link rate or a speed they are the low ones
//! (p5, p1, the lowest). [`Summary::of`] does the same for readings kept
//! elsewhere (the health checks keep their own, with what each check said).
//!
//! A history holds at most the number of readings it was made with; when it is
//! full, the oldest reading is dropped. Each reading costs [`Sample`]'s size
//! (24 bytes), so whoever makes a history chooses how far back it reaches and
//! how much memory that costs.
//!
//! Core never looks at a clock: whoever adds a reading passes its time in.
//!
//! Expert terms: ring buffer (a fixed-size queue that drops its oldest item),
//! percentile by nearest rank (p99 is the smallest reading that at least 99 %
//! of the readings are at or below), gauge sampling.

use std::collections::VecDeque;

use serde::{Deserialize, Serialize};

/// One reading: when it was taken, and the value, or `None` when the number
/// could not be read (the probe failed, the program was missing).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Sample {
    /// Seconds since 1970-01-01 UTC, as the caller's clock said.
    pub at: u64,
    /// The value, in the unit of the metric it belongs to.
    pub value: Option<u64>,
}

/// The last readings of one number, oldest first.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct History {
    most: usize,
    samples: VecDeque<Sample>,
}

/// How a stretch of readings went, in the metric's own unit. Every value is
/// `None` when no reading in the stretch had a value.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Summary {
    /// Readings that had a value.
    pub read: usize,
    /// Readings that could not be taken.
    pub missed: usize,
    /// The usual value: half the readings are at or below it.
    pub p50: Option<u64>,
    /// 95 in 100 readings are at or below it.
    pub p95: Option<u64>,
    /// 99 in 100 readings are at or below it: the bad moments of a number
    /// where lower is better.
    pub p99: Option<u64>,
    /// The highest reading.
    pub highest: Option<u64>,
    /// 5 in 100 readings are at or below it.
    #[serde(default)]
    pub p5: Option<u64>,
    /// 1 in 100 readings are at or below it: the bad moments of a number
    /// where higher is better.
    #[serde(default)]
    pub p1: Option<u64>,
    /// The lowest reading.
    #[serde(default)]
    pub lowest: Option<u64>,
}

/// Which way a number is good: it says which end of its readings holds the
/// bad moments.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Better {
    /// Lower is better: an answer time, a count of errors. The bad moments
    /// are the high readings.
    Lower,
    /// Higher is better: a signal, a link rate, a speed. The bad moments
    /// are the low readings.
    Higher,
}

/// The bad end of a summary, for one direction: 1 in 20 and 1 in 100
/// readings are this bad or worse, and the worst reading.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Tail {
    pub one_in_20: Option<u64>,
    pub one_in_100: Option<u64>,
    pub worst: Option<u64>,
}

impl Summary {
    /// How these readings went; `None` is a reading that could not be taken.
    pub fn of(readings: impl IntoIterator<Item = Option<u64>>) -> Summary {
        let mut values: Vec<u64> = Vec::new();
        let mut missed = 0;
        for reading in readings {
            match reading {
                Some(v) => values.push(v),
                None => missed += 1,
            }
        }
        values.sort_unstable();
        Summary {
            read: values.len(),
            missed,
            p50: percentile(&values, 50),
            p95: percentile(&values, 95),
            p99: percentile(&values, 99),
            highest: values.last().copied(),
            p5: percentile(&values, 5),
            p1: percentile(&values, 1),
            lowest: values.first().copied(),
        }
    }

    /// The bad end for a number that is better `better`: p95, p99 and the
    /// highest when lower is better; p5, p1 and the lowest when higher is.
    pub fn tail(&self, better: Better) -> Tail {
        match better {
            Better::Lower => Tail { one_in_20: self.p95, one_in_100: self.p99, worst: self.highest },
            Better::Higher => Tail { one_in_20: self.p5, one_in_100: self.p1, worst: self.lowest },
        }
    }
}

impl History {
    /// An empty history that keeps at most `most` readings (at least one).
    pub fn new(most: usize) -> History {
        let most = most.max(1);
        History { most, samples: VecDeque::with_capacity(most) }
    }

    /// Adds a reading; when the history is full, the oldest one is dropped.
    pub fn push(&mut self, at: u64, value: Option<u64>) {
        if self.samples.len() == self.most {
            self.samples.pop_front();
        }
        self.samples.push_back(Sample { at, value });
    }

    /// Every reading kept, oldest first.
    pub fn samples(&self) -> impl Iterator<Item = &Sample> {
        self.samples.iter()
    }

    /// The newest reading, if there is one.
    pub fn latest(&self) -> Option<Sample> {
        self.samples.back().copied()
    }

    /// How the readings taken at or after `from` went.
    pub fn summary(&self, from: u64) -> Summary {
        Summary::of(self.samples.iter().filter(|s| s.at >= from).map(|s| s.value))
    }
}

/// The `p`th percentile of readings already sorted from low to high, by
/// nearest rank: the reading at position ceil(p / 100 × count), counting from
/// one. `None` when there are no readings or `p` is 0 or above 100.
pub fn percentile(sorted: &[u64], p: u8) -> Option<u64> {
    if sorted.is_empty() || p == 0 || p > 100 {
        return None;
    }
    let rank = (usize::from(p) * sorted.len()).div_ceil(100);
    sorted.get(rank.saturating_sub(1)).copied()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn p99_is_the_bad_moment_one_reading_in_a_hundred_has() {
        let mut lookups = History::new(1000);
        for second in 0..99 {
            lookups.push(second, Some(12));
        }
        lookups.push(99, Some(2000));
        let s = lookups.summary(0);
        assert_eq!((s.read, s.missed), (100, 0));
        assert_eq!((s.p50, s.p95, s.p99, s.highest), (Some(12), Some(12), Some(12), Some(2000)));
        lookups.push(100, Some(2000));
        assert_eq!(lookups.summary(0).p99, Some(2000), "two bad readings in 101 reach p99");
    }

    #[test]
    fn the_low_tail_is_where_a_higher_is_better_number_goes_wrong() {
        let mut rate = History::new(100);
        for second in 0..99 {
            rate.push(second, Some(270));
        }
        rate.push(99, Some(54));
        let s = rate.summary(0);
        assert_eq!((s.p1, s.p5, s.lowest), (Some(54), Some(270), Some(54)));
        assert_eq!(s.tail(Better::Higher), Tail { one_in_20: Some(270), one_in_100: Some(54), worst: Some(54) });
        assert_eq!(s.tail(Better::Lower), Tail { one_in_20: Some(270), one_in_100: Some(270), worst: Some(270) });
        let v: Vec<Option<u64>> = (1..=100).map(Some).collect();
        let s = Summary::of(v);
        assert_eq!((s.p1, s.p5, s.p95, s.p99, s.lowest, s.highest), (Some(1), Some(5), Some(95), Some(99), Some(1), Some(100)));
        assert_eq!(Summary::of([None]).tail(Better::Higher), Tail::default());
    }

    #[test]
    fn a_full_history_drops_its_oldest_reading() {
        let mut h = History::new(3);
        for (at, v) in [(1, 10), (2, 20), (3, 30), (4, 40)] {
            h.push(at, Some(v));
        }
        let kept: Vec<u64> = h.samples().map(|s| s.at).collect();
        assert_eq!(kept, vec![2, 3, 4]);
        assert_eq!(h.latest(), Some(Sample { at: 4, value: Some(40) }));
    }

    #[test]
    fn readings_that_could_not_be_taken_are_counted_not_zeroed() {
        let mut h = History::new(10);
        h.push(1, Some(5));
        h.push(2, None);
        h.push(3, None);
        let s = h.summary(0);
        assert_eq!((s.read, s.missed, s.p50, s.highest), (1, 2, Some(5), Some(5)));
        let none = History::new(10).summary(0);
        assert_eq!((none.read, none.p99), (0, None));
    }

    #[test]
    fn a_summary_covers_only_readings_from_its_start() {
        let mut h = History::new(10);
        h.push(10, Some(900));
        h.push(20, Some(1));
        h.push(30, Some(2));
        assert_eq!(h.summary(20).highest, Some(2));
        assert_eq!(h.summary(0).highest, Some(900));
    }

    #[test]
    fn readings_kept_elsewhere_summarise_the_same_way() {
        let s = Summary::of([Some(30), None, Some(10), Some(20)]);
        assert_eq!((s.read, s.missed, s.p50, s.highest), (3, 1, Some(20), Some(30)));
        assert_eq!(Summary::of([]), Summary::default());
    }

    #[test]
    fn percentile_by_nearest_rank() {
        let v = [1, 2, 3, 4, 5, 6, 7, 8, 9, 10];
        assert_eq!(percentile(&v, 50), Some(5));
        assert_eq!(percentile(&v, 95), Some(10));
        assert_eq!(percentile(&v, 100), Some(10));
        assert_eq!(percentile(&v, 1), Some(1));
        assert_eq!(percentile(&v, 0), None);
        assert_eq!(percentile(&[], 50), None);
        assert_eq!(History::new(0).summary(0).read, 0, "a history keeps at least one reading");
    }
}
