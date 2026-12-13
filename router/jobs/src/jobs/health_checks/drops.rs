//! Drops: when the network got worse, since when, and for how long.
//!
//! In plain words: the monitor (the health checks' running tally,
//! [`super::Monitor`]) remembers every answer time for the last hour and,
//! for the last day, one number per minute: that minute's p99 (the answer
//! time 99 in 100 answers beat). From those it notices three kinds of
//! trouble, each with a start and an end:
//!
//! - an **outage**: a check turned down (the up/down rule of
//!   [`wick_core::health`] decides; the outage starts at the first failed
//!   test of the run and ends at the first passed test of the run that
//!   brought it back up);
//! - a **slowdown**, slow or lossy: for most of the last few minutes
//!   ([`DROP_MINUTES`]), each minute's p99 of the answers that came was
//!   several times its usual value ([`SLOWER_PERCENT`]) and longer by a
//!   real amount ([`SLOWER_BY_MS`]), so a 1 ms answer that becomes 3 ms on
//!   the home network is not called slow; or, over those minutes, a share
//!   of the tests got no answer at all ([`LOSSY_PERCENT`], [`Loss`]), while
//!   the check was not down. A link that loses one test in four is as bad
//!   as a slow one, and its answers are judged apart from its losses, so
//!   the one cannot hide the other (NET-3);
//! - a **speed drop**: a number in [`WATCHED`] fell well below its usual
//!   value for most of the last few minutes: today the uplink's Wi-Fi
//!   signal and its link rate (the speed the two radios agreed). They are
//!   the uplink job's own numbers ([`wick_core::Metric`]), read by the same
//!   look its page uses, every [`SAMPLE_EVERY`]; watching another number is
//!   one more row in [`WATCHED`], no new code. Traffic is never used: a
//!   quiet evening is not a drop.
//!
//! "Usual" is the middle (p50) of what was read before those last few
//! minutes, over the day the monitor keeps; nothing is judged until it has
//! learnt for [`LEARN_MINUTES`]. Every number here is a [`Parameter`] the
//! owner can change on the Health checks page; they travel to wickd's health
//! tick in the armed list, like the checks themselves.
//!
//! Everything here is pure: the tick hands in the time and the readings.
//! Nothing here acts on what it notices (architecture O19): a drop is
//! written to the journal and the pages, and it may start the auto check,
//! which only reads.
//!
//! Memory: every history is a [`History`] (24 bytes a reading) made with a
//! fixed size, and the drops list keeps at most [`EVENTS_KEPT`]. Their size
//! at their fullest is [`bytes_at_fullest`]; the job refuses settings that
//! would let it grow past [`HISTORY_MEMORY_MOST`].
//!
//! Expert terms: percentile by nearest rank (`core::history`), per-interval
//! p99 rollup, rolling median over a window, baseline (p50 of the history
//! before the window), hysteresis by window, round-trip packet loss ratio
//! (RFC 2681 round trips, RFC 7680 loss), IP packet delay variation between
//! neighbouring answers (jitter; RFC 3393, RFC 5481), RSSI in dBm, PHY link
//! rate (`rx bitrate`).

use std::collections::VecDeque;

use serde::Serialize;
use wick_core::history::{percentile, Better, History, Sample as Reading, Summary};
use wick_core::{Parameter, Tuning};

/// How long every answer time is kept, at the full pace of the checks.
pub const DETAIL_MINUTES: Parameter = Parameter {
    key: "detail_minutes",
    label: "Full detail kept for",
    help: "How far back every single answer time is kept (in memory). The page's p50, p95 and p99 for the last hour are read from these.",
    unit: "minutes",
    default: 60,
    min: 10,
    max: 120,
};

/// How far back the day history reaches.
pub const DAY_HOURS: Parameter = Parameter {
    key: "day_history_hours",
    label: "Day history covers",
    help: "How far back the coarser history reaches: one number per step (below) for each check, and the uplink's signal and link rate.",
    unit: "hours",
    default: 24,
    min: 1,
    max: 48,
};

/// One reading per this many seconds in the day history.
pub const DAY_PACE: Parameter = Parameter {
    key: "day_pace_seconds",
    label: "Day history step",
    help: "The day history keeps one number per step: the p99 of the step's answers (the answer time 99 in 100 answers beat), or a miss when no test in it got a good answer. Tests lost in a step are judged on their own (\"Lossy when tests lost\").",
    unit: "seconds",
    default: 60,
    min: 60,
    max: 900,
};

/// The window a slowdown or a speed drop is judged over.
pub const DROP_MINUTES: Parameter = Parameter {
    key: "drop_minutes",
    label: "A drop lasts at least",
    help: "A slowdown or a speed drop is only called one when it holds for most of this many minutes, so one slow answer or one weak reading is not.",
    unit: "minutes",
    default: 5,
    min: 2,
    max: 60,
};

/// How much history is needed before anything is called unusual.
pub const LEARN_MINUTES: Parameter = Parameter {
    key: "learn_minutes",
    label: "Learn what is usual for",
    help: "Nothing is called slow or dropped until the monitor has read this long: it first learns what is usual. A restart of wickd starts learning again.",
    unit: "minutes",
    default: 30,
    min: 10,
    max: 1_440,
};

/// A slowdown: the recent p99 is this share of its usual value or more.
pub const SLOWER_PERCENT: Parameter = Parameter {
    key: "slower_percent",
    label: "Slow when answers take",
    help: "A check is slow when its recent p99 is this share of its usual p99 or more: 300 % means three times as long as usual.",
    unit: "% of usual",
    default: 300,
    min: 150,
    max: 2_000,
};

/// A slowdown must also be longer by at least this much.
pub const SLOWER_BY_MS: Parameter = Parameter {
    key: "slower_by_ms",
    label: "Slow only if longer by",
    help:
        "And it must be longer than usual by at least this much, so a 1 ms answer that becomes 3 ms on the home network is not called slow.",
    unit: "ms",
    default: 50,
    min: 5,
    max: 5_000,
};

/// A lossy link: this share of the tests or more got no answer.
pub const LOSSY_PERCENT: Parameter = Parameter {
    key: "lossy_percent",
    label: "Lossy when tests lost",
    help: "A check that is up counts as slow too when, over the last \"A drop lasts at least\" minutes, this share of its tests or more got no good answer. 10 % is 3 tests in 30 (a test every 10 s for 5 minutes): a healthy link almost never loses that many by chance, a bad one does.",
    unit: "% of tests",
    default: 10,
    min: 1,
    max: 90,
};

/// One lost test is chance, not a pattern: a lossy link has lost at least
/// this many tests in the window, whatever their share.
pub const LOSSY_FEWEST_LOST: usize = 2;

/// A signal drop: this many decibels below the usual signal.
pub const SIGNAL_DROP_DB: Parameter = Parameter {
    key: "signal_drop_db",
    label: "Signal drop",
    help: "The uplink's Wi-Fi signal has dropped when it is this many decibels below its usual strength. Every 3 dB is half the power; 10 dB is a tenth.",
    unit: "dB",
    default: 10,
    min: 3,
    max: 40,
};

/// A link-rate drop: the rate fell to this share of its usual value.
pub const RATE_DROP_PERCENT: Parameter = Parameter {
    key: "rate_drop_percent",
    label: "Link rate drop",
    help: "The uplink's link rate (the speed the two radios agreed, not the traffic) has dropped when it falls to this share of its usual value or below. Little traffic is never a drop.",
    unit: "% of usual",
    default: 50,
    min: 10,
    max: 90,
};

/// How often the watched numbers ([`WATCHED`]) are read.
pub const SAMPLE_EVERY: Parameter = Parameter {
    key: "sample_every_seconds",
    label: "Read the watched numbers every",
    help: "How often wickd reads the numbers a speed drop is judged on (the uplink's Wi-Fi signal and link rate) by looking at the job that measures them, the same look its page uses. It runs even when no check is armed.",
    unit: "seconds",
    default: 60,
    min: 10,
    max: 900,
};

/// The auto check calls a signal weak below this.
pub const WEAK_SIGNAL: Parameter = Parameter {
    key: "weak_signal_dbm",
    label: "Weak signal below",
    help: "The auto check calls the uplink's signal weak below this. -50 dBm is very strong, -67 good, -75 weak, -85 barely usable.",
    unit: "dBm",
    default: -75,
    min: -95,
    max: -40,
};

/// The monitor starts the auto check at most this often.
pub const AUTO_CHECK_GAP: Parameter = Parameter {
    key: "auto_check_gap_minutes",
    label: "Auto check at most once per",
    help: "When the monitor sees a drop start, it runs the auto check (read-only tests of the whole router), but not again within this many minutes. The button and wickd check are not limited by it.",
    unit: "minutes",
    default: 15,
    min: 1,
    max: 1_440,
};

/// The auto check calls wickd's own memory high above this.
pub const WICKD_MEMORY_MOST: Parameter = Parameter {
    key: "wickd_memory_most_mb",
    label: "wickd's memory is high above",
    help: "The auto check warns when wickd itself uses more memory than this (its resident set). wickd is built to stay under 20 MB when idle.",
    unit: "MB",
    default: 20,
    min: 8,
    max: 512,
};

/// The most memory the histories may take at their fullest.
pub const HISTORY_MEMORY_MOST: Parameter = Parameter {
    key: "history_memory_most_kib",
    label: "History memory at most",
    help: "The most memory the monitor's histories may take when they are full. Settings that would need more are refused: keep fewer checks, less detail or a shorter day.",
    unit: "KiB",
    default: 2_048,
    min: 256,
    max: 8_192,
};

/// Every parameter of the monitor, in the order the form shows them.
pub const MONITOR_PARAMETERS: [Parameter; 15] = [
    DETAIL_MINUTES,
    DAY_HOURS,
    DAY_PACE,
    DROP_MINUTES,
    LEARN_MINUTES,
    SLOWER_PERCENT,
    SLOWER_BY_MS,
    LOSSY_PERCENT,
    SIGNAL_DROP_DB,
    RATE_DROP_PERCENT,
    SAMPLE_EVERY,
    WEAK_SIGNAL,
    AUTO_CHECK_GAP,
    WICKD_MEMORY_MOST,
    HISTORY_MEMORY_MOST,
];

/// The most drops remembered (the journal keeps every one).
pub const EVENTS_KEPT: usize = 100;

/// The most a drop's words may be.
pub const EVENT_WORDS_MOST: usize = 160;

/// The quietest signal a Wi-Fi radio can still hear, about: the day
/// history keeps a signal as how far above this it is, so a stronger signal
/// is a higher number.
pub const SIGNAL_FLOOR_DBM: i32 = -100;

/// The monitor's numbers in use: the armed list's, or the defaults.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Rules {
    tuning: Tuning,
}

impl Rules {
    /// The rules from the values chosen (only the changed ones are kept).
    pub fn from_tuning(tuning: &Tuning) -> Rules {
        let mut chosen = Tuning::default();
        for p in &MONITOR_PARAMETERS {
            chosen.set(p, tuning.get(p));
        }
        Rules { tuning: chosen }
    }

    /// The values chosen, for the armed list.
    pub fn tuning(&self) -> &Tuning {
        &self.tuning
    }

    /// One parameter's value in use, as a whole positive number.
    pub fn get(&self, parameter: &Parameter) -> u64 {
        u64::try_from(self.tuning.get(parameter)).unwrap_or(0)
    }

    /// The weak-signal line, in dBm.
    pub fn weak_signal_dbm(&self) -> i32 {
        i32::try_from(self.tuning.get(&WEAK_SIGNAL)).unwrap_or(-75)
    }

    /// How many readings a check keeps at full detail, at one every `every` seconds.
    pub fn detail_kept(&self, every: u64) -> usize {
        to_count(self.get(&DETAIL_MINUTES) * 60 / every.max(1) + 1)
    }

    /// How many steps the day history of a check keeps.
    pub fn day_kept(&self) -> usize {
        to_count(self.get(&DAY_HOURS) * 3_600 / self.get(&DAY_PACE).max(1))
    }

    /// How many readings each watched number's history keeps.
    pub fn numbers_kept(&self) -> usize {
        to_count(self.get(&DAY_HOURS) * 3_600 / self.get(&SAMPLE_EVERY).max(1))
    }

    /// How many of the newest readings, `pace` seconds apart, make the
    /// "last few minutes" a drop is judged over (at least one).
    pub fn window(&self, pace: u64) -> usize {
        to_count(self.get(&DROP_MINUTES) * 60 / pace.max(1)).max(1)
    }

    /// How many readings, `pace` seconds apart, must be known before the
    /// window before anything is called unusual.
    pub fn learnt(&self, pace: u64) -> usize {
        to_count(self.get(&LEARN_MINUTES) * 60 / pace.max(1)).max(1)
    }
}

fn to_count(n: u64) -> usize {
    usize::try_from(n).unwrap_or(usize::MAX)
}

/// What kind of trouble.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    /// A check was down.
    Outage,
    /// A check answered much more slowly than usual, or lost many tests
    /// while it was up (its words say which).
    Slowdown,
    /// The uplink's Wi-Fi signal was much weaker than usual.
    SignalDrop,
    /// The uplink's link rate was much lower than usual.
    RateDrop,
}

impl Kind {
    /// The plain word for it.
    pub fn word(self) -> &'static str {
        match self {
            Kind::Outage => "outage",
            Kind::Slowdown => "slowdown",
            Kind::SignalDrop => "signal drop",
            Kind::RateDrop => "link rate drop",
        }
    }

    /// The word with "a" or "an" before it: "an outage".
    pub fn with_article(self) -> String {
        let word = self.word();
        let article = if word.starts_with(['a', 'e', 'i', 'o', 'u']) { "an" } else { "a" };
        format!("{article} {word}")
    }

    /// Every kind, in the order a timeline draws its lanes.
    pub const ALL: [Kind; 4] = [Kind::Outage, Kind::Slowdown, Kind::SignalDrop, Kind::RateDrop];
}

/// One drop: what, from when, until when (`None`: still going), and what
/// was read when it started. Times are seconds since 1970 (UTC).
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Event {
    pub kind: Kind,
    /// The check's name, or the uplink's interface.
    pub what: String,
    pub started: u64,
    pub ended: Option<u64>,
    /// In a few plain words (cleaned and cut).
    pub says: String,
}

impl Event {
    /// How long it lasted, or has lasted until `now`.
    pub fn lasted(&self, now: u64) -> u64 {
        self.ended.unwrap_or(now).saturating_sub(self.started)
    }
}

/// One number the drop rules watch: which job measures it, its key
/// ([`wick_core::Metric::id`]), the kind of drop it can show, and which way
/// it is good (so its pictures and words show the bad end: a signal's or a
/// rate's bad moments are its low readings).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Watched {
    pub job: &'static str,
    pub metric: &'static str,
    pub kind: Kind,
    pub better: Better,
}

/// The numbers a speed drop is judged on. Only a Wi-Fi uplink measures
/// them; with a cable they are not there and nothing is judged. A drop is
/// named by its job and its kind, so a job has at most one watched number
/// per kind (a test checks it).
pub const WATCHED: [Watched; 2] = [
    Watched { job: "uplink", metric: "uplink_signal", kind: Kind::SignalDrop, better: Better::Higher },
    Watched { job: "uplink", metric: "uplink_rate", kind: Kind::RateDrop, better: Better::Higher },
];

/// The jobs to look at for [`WATCHED`], each once.
pub fn watched_jobs() -> Vec<&'static str> {
    let mut jobs: Vec<&'static str> = Vec::new();
    for w in &WATCHED {
        if !jobs.contains(&w.job) {
            jobs.push(w.job);
        }
    }
    jobs
}

/// Has a watched number of this kind dropped, `recent` against `usual`?
pub fn dropped(kind: Kind, recent: u64, usual: u64, rules: &Rules) -> bool {
    match kind {
        Kind::SignalDrop => signal_dropped(recent, usual, rules),
        Kind::RateDrop => rate_dropped(recent, usual, rules),
        Kind::Outage | Kind::Slowdown => false,
    }
}

/// The unit a kept number is in, so a page can write it again.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Unit {
    Count,
    Bytes,
    BitsPerSecond,
    PerMille,
    /// Kept as [`signal_value`]: decibels above [`SIGNAL_FLOOR_DBM`].
    Dbm,
    Microseconds,
    Milliseconds,
    Seconds,
    Megahertz,
    /// A temperature, kept as [`temperature_value`]: thousandths of a
    /// degree above absolute zero, so it is never negative.
    MilliCelsius,
}

impl Unit {
    /// A reading's unit and the value kept for it (`None`: not known now).
    /// A state in words is not a number: `None`. An unknown reading has no
    /// unit of its own: it is `(None, None)` and counts as a miss for a
    /// number already kept.
    pub fn of(reading: &wick_core::metric::Reading) -> Option<(Option<Unit>, Option<u64>)> {
        use wick_core::metric::Reading as R;
        Some(match reading {
            R::Count(n) => (Some(Unit::Count), Some(*n)),
            R::Bytes(n) => (Some(Unit::Bytes), Some(*n)),
            R::BitsPerSecond(n) => (Some(Unit::BitsPerSecond), Some(*n)),
            R::PerMille(n) => (Some(Unit::PerMille), Some(u64::from(*n))),
            R::Dbm(n) => (Some(Unit::Dbm), Some(signal_value(*n))),
            R::Microseconds(n) => (Some(Unit::Microseconds), Some(*n)),
            R::Milliseconds(n) => (Some(Unit::Milliseconds), Some(*n)),
            R::Seconds(n) => (Some(Unit::Seconds), Some(*n)),
            R::Megahertz(n) => (Some(Unit::Megahertz), Some(u64::from(*n))),
            R::MilliCelsius(n) => (Some(Unit::MilliCelsius), Some(temperature_value(*n))),
            R::Unknown(_) => (None, None),
            R::State { .. } => return None,
        })
    }

    /// A kept value as a reading again, with its unit.
    pub fn reading(self, value: u64) -> wick_core::metric::Reading {
        use wick_core::metric::Reading as R;
        match self {
            Unit::Count => R::Count(value),
            Unit::Bytes => R::Bytes(value),
            Unit::BitsPerSecond => R::BitsPerSecond(value),
            Unit::PerMille => R::PerMille(u16::try_from(value).unwrap_or(u16::MAX)),
            Unit::Dbm => R::Dbm(signal_dbm(value)),
            Unit::Microseconds => R::Microseconds(value),
            Unit::Milliseconds => R::Milliseconds(value),
            Unit::Seconds => R::Seconds(value),
            Unit::Megahertz => R::Megahertz(u32::try_from(value).unwrap_or(u32::MAX)),
            Unit::MilliCelsius => R::MilliCelsius(temperature_milli_celsius(value)),
        }
    }
}

/// A drop that started or ended, for the journal (and the auto check).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum News {
    Started(Event),
    Ended(Event),
}

/// The newest drops, oldest first, at most [`EVENTS_KEPT`]; a full list
/// forgets its oldest ended drop first.
#[derive(Debug, Default)]
pub struct Events {
    list: VecDeque<Event>,
    news: Vec<News>,
}

impl Events {
    /// Start a drop of `kind` for `what` at `at`, unless one is going on.
    pub fn start(&mut self, kind: Kind, what: &str, at: u64, says: &str) {
        if self.open(kind, what).is_some() {
            return;
        }
        if self.list.len() >= EVENTS_KEPT {
            let oldest_ended = self.list.iter().position(|e| e.ended.is_some()).unwrap_or(0);
            self.list.remove(oldest_ended);
        }
        let says: String = says.chars().filter(|c| !c.is_control()).take(EVENT_WORDS_MOST).collect();
        let event = Event { kind, what: what.to_string(), started: at, ended: None, says };
        self.news.push(News::Started(event.clone()));
        self.list.push_back(event);
    }

    /// End the drop of `kind` for `what` that is going on, at `at`.
    pub fn end(&mut self, kind: Kind, what: &str, at: u64) {
        if let Some(index) = self.open(kind, what) {
            let event = &mut self.list[index];
            event.ended = Some(at.max(event.started));
            self.news.push(News::Ended(event.clone()));
        }
    }

    /// End every drop going on for `what` (a check taken off the list, an
    /// uplink that changed), at `at`.
    pub fn end_all(&mut self, what: &str, at: u64) {
        for kind in Kind::ALL {
            self.end(kind, what, at);
        }
    }

    fn open(&self, kind: Kind, what: &str) -> Option<usize> {
        self.list.iter().position(|e| e.kind == kind && e.what == what && e.ended.is_none())
    }

    /// When the newest drop of `kind` for `what` that is over ended.
    pub fn last_ended(&self, kind: Kind, what: &str) -> Option<u64> {
        self.list.iter().rev().filter(|e| e.kind == kind && e.what == what).find_map(|e| e.ended)
    }

    /// Is a drop of `kind` for `what` going on?
    pub fn is_open(&self, kind: Kind, what: &str) -> bool {
        self.open(kind, what).is_some()
    }

    /// Every drop kept, oldest first.
    pub fn all(&self) -> impl Iterator<Item = &Event> {
        self.list.iter()
    }

    /// The drops that started or ended since the last call.
    pub fn take_news(&mut self) -> Vec<News> {
        std::mem::take(&mut self.news)
    }
}

/// The middle of the newest readings: what "most of the last few minutes"
/// says. `None` when fewer than half of them have a value.
pub fn most_of(readings: &[Option<u64>]) -> Option<u64> {
    let summary = Summary::of(readings.iter().copied());
    (summary.read * 2 >= readings.len() && summary.read > 0).then_some(summary.p50).flatten()
}

/// The newest `window` readings' middle and the usual value (the middle of
/// the readings before them), or `None` while fewer than `learnt` readings
/// before the window have a value.
pub fn recent_and_usual(history: &History, window: usize, learnt: usize) -> Option<(u64, u64)> {
    let values: Vec<Option<u64>> = history.samples().map(|s| s.value).collect();
    let split = values.len().checked_sub(window)?;
    let (before, recent) = values.split_at(split);
    let usual = Summary::of(before.iter().copied());
    if usual.read < learnt {
        return None;
    }
    Some((most_of(recent)?, usual.p50?))
}

/// Is `recent` (a p99) slow against `usual`? Both the share and the margin
/// must be reached.
pub fn is_slow(recent: u64, usual: u64, rules: &Rules) -> bool {
    let share = u128::from(recent) * 100 >= u128::from(usual) * u128::from(rules.get(&SLOWER_PERCENT));
    share && recent >= usual.saturating_add(rules.get(&SLOWER_BY_MS))
}

/// How many tests a stretch of a check's history had, and how many of
/// them got no good answer: the round-trip loss of RFC 2681 and RFC 7680,
/// counted on the tests the check sends anyway.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Loss {
    pub tests: usize,
    pub lost: usize,
}

impl Loss {
    /// The tests in `history` taken after `from` (seconds since 1970).
    pub fn after(history: &History, from: u64) -> Loss {
        let mut loss = Loss::default();
        for sample in history.samples().filter(|s| s.at > from) {
            loss.tests += 1;
            loss.lost += usize::from(sample.value.is_none());
        }
        loss
    }

    /// The share lost, per mille; `None` when there were no tests.
    pub fn per_mille(self) -> Option<u16> {
        let share = self.lost.saturating_mul(1000).checked_div(self.tests)?;
        Some(u16::try_from(share).unwrap_or(1000))
    }

    /// Is this loss over the limit? Both the share and [`LOSSY_FEWEST_LOST`]
    /// must be reached.
    pub fn is_lossy(self, rules: &Rules) -> bool {
        let limit = usize::try_from(rules.get(&LOSSY_PERCENT)).unwrap_or(usize::MAX);
        self.lost >= LOSSY_FEWEST_LOST && self.lost.saturating_mul(100) >= self.tests.saturating_mul(limit)
    }

    /// In plain words: "25 % of the tests got no answer (8 of 30, limit 10 %)".
    pub fn words(self, rules: &Rules) -> String {
        let percent = self.per_mille().unwrap_or(0) / 10;
        format!("{percent} % of the tests got no answer ({} of {}, limit {} %)", self.lost, self.tests, rules.get(&LOSSY_PERCENT))
    }
}

/// How much one answer time differs from the one before, on average, in
/// ms: the mean of |answer - answer before| over neighbouring tests that
/// both got an answer (IP packet delay variation, RFC 3393; RFC 5481 says
/// why the difference between neighbours suits a round trip). A call or a
/// game feels this more than a slow but steady answer. `None` with fewer
/// than two neighbouring answers. It is read from the answer times already
/// kept, so it costs no test and no memory.
pub fn jitter(history: &History) -> Option<u64> {
    let (mut sum, mut pairs) = (0_u64, 0_u64);
    let mut before: Option<u64> = None;
    for sample in history.samples() {
        if let (Some(a), Some(b)) = (before, sample.value) {
            sum = sum.saturating_add(a.abs_diff(b));
            pairs += 1;
        }
        before = sample.value;
    }
    sum.checked_div(pairs)
}

/// Has the signal dropped? Values are kept as [`signal_value`].
pub fn signal_dropped(recent: u64, usual: u64, rules: &Rules) -> bool {
    recent.saturating_add(rules.get(&SIGNAL_DROP_DB)) <= usual
}

/// Has the link rate dropped?
pub fn rate_dropped(recent: u64, usual: u64, rules: &Rules) -> bool {
    u128::from(recent) * 100 <= u128::from(usual) * u128::from(rules.get(&RATE_DROP_PERCENT))
}

/// A signal as the history keeps it: decibels above [`SIGNAL_FLOOR_DBM`].
pub fn signal_value(dbm: i32) -> u64 {
    u64::try_from(dbm.saturating_sub(SIGNAL_FLOOR_DBM)).unwrap_or(0)
}

/// A kept signal back in dBm.
pub fn signal_dbm(value: u64) -> i32 {
    i32::try_from(value).unwrap_or(i32::MAX).saturating_add(SIGNAL_FLOOR_DBM)
}

/// Absolute zero, in thousandths of a degree below 0 °C.
const ABSOLUTE_ZERO_MILLI_CELSIUS: i64 = 273_150;

/// A temperature as the history keeps it: thousandths of a degree above
/// absolute zero (millikelvin), never negative.
pub fn temperature_value(milli_celsius: i32) -> u64 {
    u64::try_from(i64::from(milli_celsius) + ABSOLUTE_ZERO_MILLI_CELSIUS).unwrap_or(0)
}

/// A kept temperature back in thousandths of a degree Celsius.
pub fn temperature_milli_celsius(value: u64) -> i32 {
    let milli = i64::try_from(value).unwrap_or(i64::MAX).saturating_sub(ABSOLUTE_ZERO_MILLI_CELSIUS);
    i32::try_from(milli).unwrap_or(i32::MAX)
}

/// The answer times of one day-history step that is not over yet. A test
/// with no good answer adds no time: lost tests are counted in the full
/// detail and judged as loss ([`Loss`]), so they cannot hide how long the
/// answers that came took (NET-3).
#[derive(Debug, Default)]
pub struct Step {
    /// When the step started (seconds since 1970), if it has a reading.
    pub started: Option<u64>,
    /// The good answers' times.
    pub times: Vec<u64>,
}

impl Step {
    /// The step's one number: the p99 of its answers, or a miss when no
    /// test in it got one.
    pub fn value(&self) -> Option<u64> {
        let mut sorted = self.times.clone();
        sorted.sort_unstable();
        percentile(&sorted, 99)
    }
}

/// The day steps a check's history is cut into start on whole multiples of
/// the step (on the minute, by default).
pub fn step_start(at: u64, pace: u64) -> u64 {
    at - at % pace.max(1)
}

/// The bytes the monitor's histories take at their fullest: each check with
/// answer times keeps its full detail, its day history and one step's
/// times; each watched number a day history; and the drops list.
pub fn bytes_at_fullest(checks_with_times: usize, every_seconds: u64, rules: &Rules) -> usize {
    let reading = std::mem::size_of::<Reading>();
    let step_times = to_count(rules.get(&DAY_PACE) / every_seconds.max(1) + 1);
    let per_check = (rules.detail_kept(every_seconds) + rules.day_kept()) * reading + step_times * std::mem::size_of::<u64>();
    let watched = WATCHED.len() * rules.numbers_kept() * reading;
    let events = EVENTS_KEPT * (std::mem::size_of::<Event>() + EVENT_WORDS_MOST + super::NAME_MOST);
    checks_with_times * per_check + watched + events
}

/// Answer times in plain words, then the expert terms: "usually 12 ms; 1 in
/// 100 takes 380 ms or more; 2 missed (p50 12 ms, p95 40 ms, p99 380 ms)".
/// For answer times lower is better, so the bad moments are the high tail
/// ([`Better::Lower`]); `pictures::numbers_in_words` in the server writes
/// any number either way. `show` writes one value with its unit.
pub fn in_words(summary: &Summary, show: fn(u64) -> wick_core::metric::Reading) -> String {
    let text = |v: Option<u64>| v.map_or_else(|| "-".to_string(), |v| show(v).text());
    let missed = match summary.missed {
        0 => String::new(),
        1 => "; 1 missed".into(),
        n => format!("; {n} missed"),
    };
    if summary.read == 0 {
        return match summary.missed {
            0 => "nothing read yet".into(),
            n => format!("no good answer in {n} tests"),
        };
    }
    format!(
        "usually {}; 1 in 100 takes {} or more{missed} (p50 {}, p95 {}, p99 {})",
        text(summary.p50),
        text(summary.p99),
        text(summary.p50),
        text(summary.p95),
        text(summary.p99)
    )
}

/// A duration in plain words: "45 s", "3 min", "2 h 5 min".
pub fn duration_words(seconds: u64) -> String {
    match seconds {
        s if s < 60 => format!("{s} s"),
        s if s < 3_600 => format!("{} min", s / 60),
        s => match (s / 3_600, s % 3_600 / 60) {
            (h, 0) => format!("{h} h"),
            (h, m) => format!("{h} h {m} min"),
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn history(values: &[Option<u64>]) -> History {
        let mut h = History::new(values.len().max(1));
        for (at, value) in values.iter().enumerate() {
            h.push(at as u64 * 60, *value);
        }
        h
    }

    #[test]
    fn slow_needs_both_the_share_and_the_margin() {
        let rules = Rules::default();
        assert!(is_slow(120, 40, &rules), "three times as long, and 80 ms longer");
        assert!(!is_slow(110, 40, &rules), "not three times as long");
        assert!(!is_slow(3, 1, &rules), "three times as long, but only 2 ms longer: the home network is fine");
        assert!(is_slow(u64::MAX, u64::MAX / 4, &rules), "no overflow");
    }

    #[test]
    fn jitter_is_the_mean_change_between_neighbouring_answers() {
        assert_eq!(jitter(&history(&[Some(10), Some(30), Some(10), Some(30)])), Some(20));
        assert_eq!(jitter(&history(&[Some(10), None, Some(90), Some(90)])), Some(0), "a lost test breaks the pair");
        assert_eq!(jitter(&history(&[Some(40), Some(40), Some(40)])), Some(0), "slow but steady");
        assert_eq!(jitter(&history(&[Some(10)])), None);
    }

    #[test]
    fn a_signal_drop_is_counted_in_decibels_and_a_rate_drop_in_a_share() {
        let rules = Rules::default();
        assert!(signal_dropped(signal_value(-75), signal_value(-63), &rules), "12 dB weaker");
        assert!(!signal_dropped(signal_value(-70), signal_value(-63), &rules), "7 dB weaker");
        assert!(rate_dropped(135_000_000, 270_000_000, &rules), "half the usual rate");
        assert!(!rate_dropped(200_000_000, 270_000_000, &rules));
        assert_eq!(signal_dbm(signal_value(-63)), -63);
        assert_eq!(signal_value(-120), 0, "below the floor is the floor");
    }

    #[test]
    fn most_of_the_last_minutes_ignores_one_odd_reading_but_needs_half_of_them() {
        assert_eq!(most_of(&[Some(10), Some(900), Some(11), Some(12), Some(10)]), Some(11));
        assert_eq!(most_of(&[None, None, Some(5), None]), None, "three of four missed");
        assert_eq!(most_of(&[]), None);
    }

    #[test]
    fn nothing_is_unusual_before_the_monitor_has_learnt() {
        let mut values = vec![Some(40); 29];
        values.extend([Some(400); 5]);
        let rules = Rules::default();
        assert_eq!(recent_and_usual(&history(&values), rules.window(60), rules.learnt(60)), None, "29 minutes learnt, 30 needed");
        values.insert(0, Some(40));
        assert_eq!(recent_and_usual(&history(&values), rules.window(60), rules.learnt(60)), Some((400, 40)));
    }

    #[test]
    fn a_step_is_the_p99_of_its_answers_or_a_miss() {
        let step = Step { started: Some(0), times: vec![12, 9, 300, 11, 10, 13] };
        assert_eq!(step.value(), Some(300), "six answers: the p99 is the slowest");
        assert_eq!(Step { times: Vec::new(), ..step }.value(), None, "no answer in the step");
        assert_eq!(step_start(125, 60), 120);
    }

    #[test]
    fn loss_is_a_share_of_the_tests_with_a_floor_of_two_lost() {
        let rules = Rules::default();
        let lossy = history(&[Some(20), None, Some(20), Some(20), None, Some(20), Some(20), Some(20), None, Some(20)]);
        let loss = Loss::after(&lossy, 0);
        assert_eq!((loss.tests, loss.lost, loss.per_mille()), (9, 3, Some(333)), "the reading at 0 s is not after 0");
        assert!(loss.is_lossy(&rules));
        assert_eq!(loss.words(&rules), "33 % of the tests got no answer (3 of 9, limit 10 %)");
        assert!(!Loss { tests: 3, lost: 1 }.is_lossy(&rules), "one lost test is chance");
        assert!(!Loss { tests: 30, lost: 2 }.is_lossy(&rules), "2 in 30 is under 10 %");
        assert!(Loss { tests: 30, lost: 3 }.is_lossy(&rules), "3 in 30 is 10 %");
        assert_eq!(Loss::default().per_mille(), None);
    }

    #[test]
    fn a_drop_starts_once_ends_once_and_says_so() {
        let mut events = Events::default();
        events.start(Kind::Outage, "internet", 100, "no answer");
        events.start(Kind::Outage, "internet", 110, "no answer");
        assert_eq!(events.all().count(), 1, "one outage at a time per check");
        events.end(Kind::Outage, "internet", 160);
        events.end(Kind::Outage, "internet", 170);
        let news = events.take_news();
        assert_eq!(news.len(), 2);
        assert!(matches!(&news[1], News::Ended(e) if e.lasted(999) == 60));
        assert!(events.take_news().is_empty());
    }

    #[test]
    fn the_drops_list_is_bounded_and_forgets_ended_drops_first() {
        let mut events = Events::default();
        events.start(Kind::SignalDrop, "wlan", 0, "still going");
        for n in 0..(EVENTS_KEPT as u64 + 20) {
            events.start(Kind::Outage, &format!("c{n}"), n, "x");
            events.end(Kind::Outage, &format!("c{n}"), n + 1);
        }
        assert_eq!(events.all().count(), EVENTS_KEPT);
        assert!(events.is_open(Kind::SignalDrop, "wlan"), "the drop still going is kept");
    }

    #[test]
    fn a_drops_words_cannot_forge_a_journal_line() {
        let mut events = Events::default();
        events.start(Kind::Outage, "x", 0, &format!("bad\nline{}", "y".repeat(400)));
        let said = events.all().next().map(|e| e.says.clone()).unwrap_or_default();
        assert!(!said.contains('\n') && said.chars().count() == EVENT_WORDS_MOST);
    }

    #[test]
    fn readings_read_in_plain_words_first() {
        let s = Summary::of([Some(12), Some(12), Some(380), None]);
        let ms = wick_core::metric::Reading::Milliseconds;
        assert_eq!(in_words(&s, ms), "usually 12 ms; 1 in 100 takes 380 ms or more; 1 missed (p50 12 ms, p95 380 ms, p99 380 ms)");
        assert_eq!(in_words(&Summary::of([None, None]), ms), "no good answer in 2 tests");
        assert_eq!(duration_words(125), "2 min");
        assert_eq!(duration_words(7_500), "2 h 5 min");
    }

    #[test]
    fn the_default_histories_cost_well_under_the_budget() {
        let rules = Rules::default();
        let one = bytes_at_fullest(1, 10, &rules) - bytes_at_fullest(0, 10, &rules);
        assert_eq!(one, (361 + 1_440) * 24 + 7 * 8, "a check: an hour every 10 s, a day by the minute, one minute's times");
        let most = usize::try_from(HISTORY_MEMORY_MOST.default * 1024).unwrap_or(0);
        assert!(bytes_at_fullest(16, 10, &rules) < most, "sixteen checks fit the default budget");
    }

    #[test]
    fn a_numbers_unit_comes_back_the_way_it_was_read() {
        use wick_core::metric::Reading as R;
        for reading in
            [R::Dbm(-63), R::BitsPerSecond(270_000_000), R::PerMille(425), R::Count(3), R::MilliCelsius(-5_500), R::MilliCelsius(48_312)]
        {
            let Some((Some(unit), Some(value))) = Unit::of(&reading) else { panic!("{reading:?}") };
            assert_eq!(unit.reading(value), reading);
        }
        assert_eq!(Unit::of(&R::Unknown("not read".into())), Some((None, None)));
        assert_eq!(Unit::of(&R::State { words: "on".into(), good: None }), None);
        assert_eq!(watched_jobs(), ["uplink"]);
        for (i, w) in WATCHED.iter().enumerate() {
            assert!(!WATCHED[..i].iter().any(|o| o.job == w.job && o.kind == w.kind), "one watched number per kind per job");
        }
        assert_eq!((Kind::Outage.with_article(), Kind::Slowdown.with_article()), ("an outage".to_string(), "a slowdown".to_string()));
        assert!(dropped(Kind::RateDrop, 10, 100, &Rules::default()) && !dropped(Kind::Outage, 0, 100, &Rules::default()));
    }

    #[test]
    fn a_results_file_written_before_the_low_tail_still_reads() {
        let old = r#"{"read":2,"missed":0,"p50":5,"p95":9,"p99":9,"highest":9}"#;
        let s: Summary = serde_json::from_str(old).unwrap_or_default();
        assert_eq!((s.read, s.p99, s.p1, s.lowest), (2, Some(9), None, None));
        assert!(WATCHED.iter().all(|w| w.better == Better::Higher), "a signal and a rate: higher is better");
    }

    #[test]
    fn the_rules_keep_only_the_monitors_own_values() {
        let mut tuning = Tuning::default();
        tuning.set(&SLOWER_PERCENT, 500);
        tuning.set(&super::super::TEST_EVERY, 30);
        let rules = Rules::from_tuning(&tuning);
        assert_eq!(rules.get(&SLOWER_PERCENT), 500);
        assert_eq!(rules.tuning().keys(), ["slower_percent"]);
    }
}
