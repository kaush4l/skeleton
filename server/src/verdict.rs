//! The Dashboard's one line: is the internet OK, are ads blocked, who is
//! online, and what went wrong lately.
//!
//! In plain words: the Status page lists every outage, slowdown and drop
//! the health monitor saw (`monitor.rs`). The Dashboard reads the same
//! list ([`incidents`]), so it can never say "all clear" while the Status
//! page shows a problem. [`verdict`] turns one update into the line at the
//! top of the Dashboard; it is pure, so the same update gives the same
//! line (the tests below read it).
//!
//! Expert terms: a status rollup (worst-of), incident list.

use serde::Serialize;
use wick_router::monitoring::{Event, Kind};

/// A state, shown by colour and always also in words: on (fine), off
/// (off or not known), warn (needs a look), fault (a problem).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Lit {
    On,
    Off,
    Warn,
    Fault,
}

/// What one update knows that the line is made from (`live.rs` fills it).
pub struct Facts<'a> {
    /// The uplink's own check: up, down, or not run.
    pub internet_good: Option<bool>,
    /// A health check answers (its answer time is known).
    pub answers: bool,
    /// Names the blocklist answers with nothing ("80,612").
    pub blocked: Option<&'a str>,
    pub devices: usize,
    pub incidents: &'a [Incident],
}

/// The most incidents the Dashboard lists (the Status page has them all).
pub const INCIDENTS_SHOWN: usize = 5;

/// One problem the monitor saw, as the Dashboard shows it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Incident {
    /// "outage", "slowdown", "signal drop", "link rate drop".
    pub kind: &'static str,
    /// What it happened to: a check's name, or the uplink.
    pub what: String,
    /// Seconds since 1970 (UTC); the page shows them in local time.
    pub started: u64,
    pub ended: Option<u64>,
    /// What was read when it started, in a few plain words.
    pub says: String,
}

impl Incident {
    pub fn ongoing(&self) -> bool {
        self.ended.is_none()
    }
}

/// The monitor's drops that touch the last `since` seconds before `now`,
/// newest first: the same ones the Status page lists.
pub fn incidents<'a>(events: impl Iterator<Item = &'a Event>, now: u64, since: u64) -> Vec<Incident> {
    let from = now.saturating_sub(since);
    let mut out: Vec<Incident> = events
        .filter(|e| e.ended.unwrap_or(now) >= from)
        .map(|e| Incident { kind: e.kind.word(), what: e.what.clone(), started: e.started, ended: e.ended, says: e.says.clone() })
        .collect();
    out.sort_by(|a, b| b.ongoing().cmp(&a.ongoing()).then(b.started.cmp(&a.started)));
    out
}

/// One part of the line: its state (the colour, and the word that says
/// it), its words, and where it leads.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Part {
    pub lit: Lit,
    pub words: String,
    pub href: &'static str,
}

/// The line at the top of the Dashboard. `lit` is the internet's state,
/// the worst that is going on now; `line` is every part's words joined,
/// what a screen reader is told when it changes.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Verdict {
    pub lit: Lit,
    pub line: String,
    pub parts: Vec<Part>,
}

impl Default for Verdict {
    fn default() -> Self {
        Verdict { lit: Lit::Off, line: String::new(), parts: Vec::new() }
    }
}

/// Is a drop of `kind` going on now?
fn going_on(facts: &Facts, kinds: &[Kind]) -> bool {
    facts.incidents.iter().any(|i| i.ongoing() && kinds.iter().any(|k| k.word() == i.kind))
}

/// The internet in one word: down beats slow beats OK. A health check
/// that answers counts as "OK" when the uplink's own check has not run.
fn internet_part(facts: &Facts) -> Part {
    let href = "/#section-monitor";
    let (lit, words) = if facts.internet_good == Some(false) || going_on(facts, &[Kind::Outage]) {
        (Lit::Fault, "Internet down")
    } else if going_on(facts, &[Kind::Slowdown, Kind::SignalDrop, Kind::RateDrop]) {
        (Lit::Warn, "Internet slow")
    } else if facts.internet_good == Some(true) || facts.answers {
        (Lit::On, "Internet OK")
    } else {
        (Lit::Off, "Internet not checked yet")
    };
    Part { lit, words: words.to_string(), href }
}

/// Ad block on is good news; off is a warning, the most important privacy
/// fact on the page.
fn ads_part(facts: &Facts) -> Part {
    let on = facts.blocked.and_then(|n| n.split_whitespace().next()).and_then(|n| n.replace(',', "").parse::<f64>().ok());
    match on {
        Some(n) if n > 0.0 => Part { lit: Lit::On, words: "Ads blocked".into(), href: "/c/blocklist" },
        _ => Part { lit: Lit::Warn, words: "Ad block off".into(), href: "/c/blocklist" },
    }
}

/// The line for one update.
pub fn verdict(facts: &Facts) -> Verdict {
    let internet = internet_part(facts);
    let lit = internet.lit;
    let devices = match facts.devices {
        0 => "No device online".to_string(),
        1 => "1 device online".to_string(),
        n => format!("{n} devices online"),
    };
    let mut parts = vec![internet, ads_part(facts), Part { lit: Lit::On, words: devices, href: "/control#section-devices" }];
    let past = facts.incidents.iter().filter(|i| !i.ongoing()).count();
    if past > 0 {
        let words = if past == 1 { "1 problem in the last day".to_string() } else { format!("{past} problems in the last day") };
        parts.push(Part { lit: Lit::Warn, words, href: "/#section-monitor" });
    }
    let line = parts.iter().map(|p| p.words.as_str()).collect::<Vec<_>>().join(" · ");
    Verdict { lit, line, parts }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn event(kind: Kind, started: u64, ended: Option<u64>) -> Event {
        Event { kind, what: "simulated-router".into(), started, ended, says: "simulated".into() }
    }

    fn facts(incidents: &[Incident]) -> Facts<'_> {
        Facts { internet_good: None, answers: false, blocked: None, devices: 0, incidents }
    }

    /// The report's S1: the Status page listed an outage and a slowdown
    /// while the Dashboard said nothing. The same list now reaches both.
    #[test]
    fn a_problem_the_status_page_lists_is_never_an_all_clear() {
        let events = [event(Kind::Outage, 1_000, Some(1_030)), event(Kind::Slowdown, 2_000, None)];
        let listed = incidents(events.iter(), 3_000, 86_400);
        let v = verdict(&Facts { answers: true, ..facts(&listed) });
        assert_eq!(v.lit, Lit::Warn, "a slowdown going on is a warning, whatever the ping says");
        assert!(v.line.starts_with("Internet slow"), "{}", v.line);
        assert!(v.line.contains("1 problem in the last day"), "{}", v.line);
        assert_eq!(listed[0].kind, "slowdown", "the one going on comes first");
    }

    #[test]
    fn an_outage_going_on_is_down_and_old_ones_fall_out_of_the_day() {
        let events = [event(Kind::Outage, 90_000, None), event(Kind::RateDrop, 10, Some(20))];
        let listed = incidents(events.iter(), 100_000, 86_400);
        assert_eq!(listed.len(), 1, "a drop that ended over a day ago is not listed");
        let v = verdict(&facts(&listed));
        assert_eq!(v.lit, Lit::Fault);
        assert!(v.line.starts_with("Internet down"));
    }

    #[test]
    fn a_calm_internet_with_ad_block_off_says_both() {
        let calm = Facts { internet_good: Some(true), devices: 3, ..facts(&[]) };
        let v = verdict(&calm);
        assert_eq!(v.line, "Internet OK · Ad block off · 3 devices online");
        assert_eq!(v.parts[1].lit, Lit::Warn, "ad block off is a warning, not calm grey");
        assert!(verdict(&Facts { blocked: Some("80,612"), ..calm }).line.contains("Ads blocked"));
    }

    #[test]
    fn nothing_known_says_so_rather_than_ok() {
        let v = verdict(&facts(&[]));
        assert_eq!(v.lit, Lit::Off);
        assert!(v.line.starts_with("Internet not checked yet"), "{}", v.line);
    }
}
