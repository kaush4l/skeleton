//! The time server job: home devices set their clocks from the router.
//!
//! In plain words: every device needs the right time (to check web
//! certificates, to run its own timers, to stamp its photos). Most ask a
//! time server on the internet. The router can be that time server for the
//! home: devices ask it instead, nobody's question leaves the house, and a
//! camera or a switch with no internet access still gets the time.
//!
//! Expert terms: an NTP server (Network Time Protocol version 4, RFC 5905)
//! for the home networks, run by chrony (`chronyd`), which then also sets
//! the router's own clock in place of systemd-timesyncd (an SNTP client
//! that cannot serve). chrony's `allow <subnet>` lets clients on that
//! subnet ask (RFC 5905 section 9 calls the server's half "server mode");
//! NTP is UDP port 123. DHCP option 42 tells devices the server's address
//! (RFC 2132 section 8.3); the address pool hands it out (its own page says
//! so, read from the machine, architecture A73).
//!
//! What is read: the home networks' addresses (`ip -j addr`), wick's chrony
//! file, and `chronyc -n -c tracking` (whether chrony has the right time).
//! What Apply does: writes `/etc/chrony/conf.d/wick-serve.conf` with one
//! `allow` line per home subnet and restarts chrony (or removes the file
//! and restarts it); undo puts the file back and restarts again.
//!
//! The board has no chrony (recorded 2026-12-01): the way's need says what
//! to install, and the page shows it instead of planning. And the board has
//! no battery clock: until chrony has the time from the internet after a
//! start, it says "not synchronised" and serves nothing (chrony answers
//! clients only with a synchronised clock unless told otherwise, and wick
//! never tells it to: a router that served 1970 would break every
//! certificate check at home).

pub mod chrony;

use serde::{Deserialize, Serialize};
use wick_core::{Action, Changes, Field, FieldKind, Job, Metric, Node, Problem, Reading, Status};

use crate::firewall::{names_text, parse_names};
use crate::net::IfName;

pub const ABOUT: wick_core::About = wick_core::About {
    id: "time-server",
    title: "Time server",
    expert: "NTP server for the home network (chrony; RFC 5905)",
    summary: "Home devices set their clocks from the router, and nobody's question leaves the house.",
    parameters: &[],
    guide: if cfg!(feature = "guides") { include_str!("../../../../../docs/manual/time-server.md") } else { "" },
    source: file!(),
    wickd: wick_core::FromWickd::NOTHING,
};

pub struct TimeServer;

/// What the owner wants. Stored as `time-server.json`.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Settings {
    /// Answer home devices' time questions.
    pub serve: bool,
    /// The home networks whose devices may ask.
    pub networks: Vec<IfName>,
}

/// What the machine is doing, as this job sees it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Seen {
    /// Each named network's subnets, as chrony's `allow` takes them
    /// (`10.77.0.0/24`), by interface.
    pub subnets: Vec<(String, String)>,
    /// The router's own address on each home network (for DHCP option 42).
    pub addresses: Vec<String>,
    /// The connections that hold a road to the internet.
    pub uplinks: Vec<String>,
    /// wick's chrony file is there: the router serves the time.
    pub serving: bool,
    /// chrony has the right time (`None`: could not tell).
    pub synced: Option<bool>,
    pub source: String,
    pub notes: Vec<String>,
}

impl Job for TimeServer {
    type Settings = Settings;
    type Seen = Seen;

    fn about(&self) -> wick_core::About {
        ABOUT
    }

    fn page(&self, settings: &Settings, seen: &Seen) -> Node<Action> {
        page(settings, seen)
    }

    fn fields(&self, s: &Settings) -> Vec<Field> {
        vec![
            Field::new(
                "serve",
                "Serve the time to home devices",
                "NTP server (chrony allow)",
                "On: devices at home may ask the router for the time (UDP port 123) instead of a server on the internet.",
                FieldKind::Toggle,
                if s.serve { "on" } else { "off" },
            ),
            Field::new(
                "networks",
                "Networks that may ask",
                "interfaces whose subnets chrony allows",
                "The home networks whose devices may ask, by connection name, separated by spaces (br-wick). Never the uplink.",
                FieldKind::Text { max_len: 256 },
                names_text(&s.networks),
            ),
        ]
    }

    fn take(&self, s: &mut Settings, changes: &Changes) -> Vec<Problem> {
        if let Some(on) = changes.get("serve") {
            s.serve = on == "on";
        }
        match changes.get("networks").map(parse_names) {
            Some(Ok(names)) => s.networks = names,
            Some(Err(why)) => return vec![Problem::about("networks", why)],
            None => {}
        }
        Vec::new()
    }

    fn check(&self, s: &Settings, seen: &Seen) -> Vec<Problem> {
        let mut problems = Vec::new();
        if s.serve && s.networks.is_empty() {
            problems.push(Problem::about("networks", "Name at least one home network whose devices may ask."));
        }
        for name in s.networks.iter().filter(|_| s.serve) {
            if seen.uplinks.iter().any(|u| u == name.as_str()) || name.as_str() == "lo" {
                problems.push(Problem::about("networks", format!("{name} is not a home network: only devices at home may ask.")));
            } else if !seen.subnets.iter().any(|(on, _)| on == name.as_str()) {
                problems.push(Problem::about(
                    "networks",
                    format!("{name} has no address of its own here, so it is not a home network the router serves."),
                ));
            }
        }
        problems
    }

    fn metrics(&self, settings: &Settings, seen: &Seen) -> Vec<Metric> {
        metrics(settings, seen)
    }
}

/// The numbers the time server measures now: does it serve the time as
/// asked, does chrony have the right time, and how many home networks may
/// ask it.
fn metrics(s: &Settings, seen: &Seen) -> Vec<Metric> {
    let serving = Reading::State {
        words: match (seen.serving, s.serve) {
            (true, _) => "yes",
            (false, true) => "no, but asked to",
            (false, false) => "no",
        }
        .into(),
        good: Some(seen.serving == s.serve),
    };
    let synced = match seen.synced {
        Some(true) => Reading::State { words: "right".into(), good: Some(true) },
        Some(false) => Reading::State { words: "not set yet".into(), good: Some(false) },
        None => Reading::Unknown("chrony could not tell".into()),
    };
    vec![
        Metric::new("serving_time", "Serves the time", "NTP server (chrony allow)", serving),
        Metric::new("clock_right", "Its own clock", "chrony synchronised", synced),
        Metric::new(
            "networks_served",
            "Home networks that may ask",
            "subnets in chrony's allow lines",
            Reading::Count(u64::try_from(if seen.serving { seen.subnets.len() } else { 0 }).unwrap_or(u64::MAX)),
        ),
    ]
}

fn page(s: &Settings, seen: &Seen) -> Node<Action> {
    let (badge, says) = match (seen.serving, seen.synced) {
        (false, _) => (Node::badge("off", Status::Neutral), "Home devices ask time servers on the internet themselves.".to_string()),
        (true, Some(false)) => (
            Node::badge("not synchronised", Status::Warning),
            "chrony serves the time once it has it from the internet; until then it answers nobody (the router has no battery clock)."
                .into(),
        ),
        (true, _) => {
            (Node::badge("serving", Status::Ok), format!("Devices on {} may ask the router for the time.", names_text(&s.networks)))
        }
    };
    let mut now = vec![Node::anchor("server"), Node::heading("Time for the home"), Node::row(vec![badge, Node::body(says)])];
    for (on, subnet) in &seen.subnets {
        now.push(Node::muted(format!("{on}: {subnet}")));
    }
    now.push(Node::body(format!(
        "Tell devices about it: the Address pool hands out the time server's address (DHCP option 42{}). Until it does, set it on a device by hand.",
        if seen.addresses.is_empty() { String::new() } else { format!(": {}", seen.addresses.join(", ")) }
    )));
    now.push(Node::muted(format!("Read from: {}.", seen.source)));
    for note in &seen.notes {
        now.push(Node::row(vec![Node::badge("could not read", Status::Warning), Node::body(note.clone())]));
    }
    Node::column(vec![Node::card(now)])
}

/// The concept: this job with its way.
pub fn concept() -> crate::concept::Concept {
    crate::concept::Concept::new(TimeServer).way(chrony::Chrony).build()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn its_numbers_come_from_the_recorded_board() {
        let on_board = crate::simulated::test_board::on_the_board(concept());
        assert!(matches!(on_board("serving_time"), Some(Reading::State { good: Some(true), .. })), "{:?}", on_board("serving_time"));
    }

    #[test]
    fn a_clock_chrony_could_not_tell_is_not_known() {
        assert!(matches!(metrics(&Settings::default(), &Seen::default())[1].reading, Reading::Unknown(_)));
    }
}
