//! The diagnostics job: find out where a connection breaks.
//!
//! In plain words: when "the internet is broken", the trouble is in one
//! place: the Wi-Fi, the router's road out, the phone book (names), a
//! sign-in page in the way, or the far end. The **network doctor** on this
//! page looks at each of those by itself, every time the page is opened,
//! and says in plain words what it found. For a closer look you can ping a
//! place (does it answer?), trace the road to it hop by hop, or look up a
//! name.
//!
//! Expert terms: ICMP echo (RFC 792; ICMPv6, RFC 4443) with `ping`, path
//! discovery with `tracepath` (TTL and path MTU), a DNS lookup through the
//! router's resolver (`resolvectl query`), the default route, and
//! NetworkManager's connectivity check (which tells a captive portal apart,
//! RFC 8952's architecture).
//!
//! **Diagnostics change nothing on the machine.** The way's plan is always
//! empty; applying only saves which tool and target the page runs. Every
//! tool is a declared look with fixed options and the target as its one
//! last argument after `--`; the target is an address or a strict
//! [`DomainName`] (it can never start with `-`), never a group or broadcast
//! address. Counts, waits and hops are parameters with hard upper bounds,
//! and wickd stops any program after its own time limit, so a run always
//! ends (docs/standard.md L-04, D-11, P-02).
//!
//! What leaves the router when this page is open: the doctor's one name
//! lookup ([`DOCTOR_NAME`]), and the chosen tool's packets to the chosen
//! target. Nothing else.

pub mod tools;

use std::net::IpAddr;

use serde::{Deserialize, Serialize};
use wick_core::{Action, Changes, Choice, ColumnName, Field, FieldKind, Job, Metric, Node, Parameter, Problem, Reading, Status, Tuning};

use crate::net::DomainName;

pub const ABOUT: wick_core::About = wick_core::About {
    id: "diagnostics",
    title: "Diagnostics",
    expert: "ping (ICMP echo), tracepath (TTL, path MTU), DNS lookup, network doctor (default route, resolver, connectivity check, access point)",
    summary: "Tools to find out where a connection breaks.",
    parameters: &[PINGS, PING_SECONDS, HOPS],
    guide: if cfg!(feature = "guides") { include_str!("../../../../../docs/manual/diagnostics.md") } else { "" },
    source: file!(),
    wickd: wick_core::FromWickd::NOTHING,
};

pub const PINGS: Parameter = Parameter {
    key: "pings",
    label: "Pings sent",
    help: "How many pings one run sends, one a second.",
    unit: "pings",
    default: 3,
    min: 1,
    max: 10,
};

pub const PING_SECONDS: Parameter = Parameter {
    key: "ping_seconds",
    label: "Longest a ping run may take",
    help: "ping stops after this long, answered or not. wickd's own command time limit (20 s unless changed) also applies.",
    unit: "seconds",
    default: 5,
    min: 1,
    max: 15,
};

pub const HOPS: Parameter = Parameter {
    key: "most_hops",
    label: "Most hops traced",
    help: "How far down the road a trace goes. Each silent hop costs time; wickd stops a trace after its command time limit.",
    unit: "hops",
    default: 15,
    min: 1,
    max: 30,
};

/// The name the doctor looks up to see whether names answer: the host
/// NetworkManager's connectivity check asks on Ubuntu
/// (`network-manager-config-connectivity-ubuntu`), so the router talks to
/// nobody new.
pub const DOCTOR_NAME: &str = "connectivity-check.ubuntu.com";

/// The most lines of a tool's output the page shows.
pub const MOST_OUTPUT_LINES: usize = 40;

pub struct Diagnostics;

/// What the owner asked the page to run. Stored as `diagnostics.json`.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Settings {
    pub tool: Tool,
    pub target: Option<Target>,
    #[serde(default)]
    pub tuning: Tuning,
}

/// Which tool the page runs, besides the doctor.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Tool {
    /// Only the network doctor.
    #[default]
    None,
    Ping,
    Trace,
    Lookup,
}

impl Tool {
    const ALL: [Tool; 4] = [Tool::None, Tool::Ping, Tool::Trace, Tool::Lookup];

    pub fn word(self) -> &'static str {
        match self {
            Tool::None => "none",
            Tool::Ping => "ping",
            Tool::Trace => "trace",
            Tool::Lookup => "lookup",
        }
    }

    fn label(self) -> &'static str {
        match self {
            Tool::None => "Only the network doctor",
            Tool::Ping => "Ping: does it answer?",
            Tool::Trace => "Trace the road to it",
            Tool::Lookup => "Look up a name",
        }
    }
}

/// A place to test: an address, or a name. Read strictly, and refused when
/// it is no single machine (any-address, broadcast, a group).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub enum Target {
    Address(IpAddr),
    Name(DomainName),
}

impl Target {
    pub fn parse(text: &str) -> Result<Target, String> {
        let text = text.trim();
        if let Ok(address) = text.parse::<IpAddr>() {
            let broadcast = matches!(address, IpAddr::V4(a) if a.is_broadcast());
            if address.is_unspecified() || address.is_multicast() || broadcast {
                return Err(format!(
                    "{address} is not one machine (a group, broadcast or \"any\" address); the tools only test one place."
                ));
            }
            return Ok(Target::Address(address));
        }
        DomainName::parse(text).map(Target::Name)
    }
}

impl std::fmt::Display for Target {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Target::Address(address) => write!(f, "{address}"),
            Target::Name(name) => write!(f, "{name}"),
        }
    }
}

impl TryFrom<String> for Target {
    type Error = String;
    fn try_from(text: String) -> Result<Target, String> {
        Target::parse(&text)
    }
}

impl From<Target> for String {
    fn from(target: Target) -> String {
        target.to_string()
    }
}

/// One finding of the network doctor, in plain words.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Finding {
    /// What was looked at: "The Wi-Fi".
    pub what: &'static str,
    pub status: Status,
    /// What it means, and what to do.
    pub says: String,
}

/// The chosen tool's result.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Ran {
    /// The command, as it ran.
    pub command: String,
    /// One sentence: "3 of 3 answered, in about 21.6 ms".
    pub summary: String,
    pub ok: bool,
    /// The output, at most [`MOST_OUTPUT_LINES`] lines.
    pub output: Vec<String>,
}

/// What the machine said, as this job shows it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Seen {
    pub findings: Vec<Finding>,
    pub ran: Option<Ran>,
    pub source: String,
    pub notes: Vec<String>,
}

impl Job for Diagnostics {
    type Settings = Settings;
    type Seen = Seen;

    fn about(&self) -> wick_core::About {
        ABOUT
    }

    fn page(&self, settings: &Settings, seen: &Seen) -> Node<Action> {
        draw_page(settings, seen)
    }

    fn fields(&self, s: &Settings) -> Vec<Field> {
        let mut fields = vec![
            Field::new(
                "tool",
                "Tool",
                "ping, tracepath, or resolvectl query",
                "What to run besides the network doctor. It runs each time this page is opened.",
                FieldKind::Choice { options: Tool::ALL.iter().map(|t| Choice::new(t.word(), t.label())).collect() },
                s.tool.word(),
            ),
            Field::new(
                "target",
                "Place to test",
                "target host name or address",
                "A name like example.com or an address like 9.9.9.9.",
                FieldKind::Text { max_len: crate::net::NAME_MOST },
                s.target.as_ref().map(Target::to_string).unwrap_or_default(),
            ),
        ];
        fields.extend(s.tuning.fields(ABOUT.parameters));
        fields
    }

    fn take(&self, s: &mut Settings, changes: &Changes) -> Vec<Problem> {
        let mut problems = Vec::new();
        if let Some(tool) = changes.get("tool").and_then(|w| Tool::ALL.into_iter().find(|t| t.word() == w)) {
            s.tool = tool;
        }
        match changes.get("target").map(str::trim) {
            None => {}
            Some("") => s.target = None,
            Some(text) => match Target::parse(text) {
                Ok(target) => s.target = Some(target),
                Err(why) => problems.push(Problem::about("target", why)),
            },
        }
        s.tuning.apply(changes, ABOUT.parameters);
        problems
    }

    fn check(&self, settings: &Settings, _seen: &Seen) -> Vec<Problem> {
        if settings.tool != Tool::None && settings.target.is_none() {
            return vec![Problem::about("target", "Say which place to test: a name like example.com or an address like 9.9.9.9.")];
        }
        Vec::new()
    }

    fn check_file(&self, settings: &Settings) -> Vec<Problem> {
        settings.tuning.check(ABOUT.parameters)
    }

    fn metrics(&self, _settings: &Settings, seen: &Seen) -> Vec<Metric> {
        metrics(seen)
    }
}

/// The numbers the network doctor measures now: how many of its checks
/// pass, warn or fail, and how the last tool run went.
fn metrics(seen: &Seen) -> Vec<Metric> {
    let count =
        |status: Status| Reading::Count(u64::try_from(seen.findings.iter().filter(|f| f.status == status).count()).unwrap_or(u64::MAX));
    let ran = match &seen.ran {
        Some(ran) => Reading::State { words: ran.summary.clone(), good: Some(ran.ok) },
        None => Reading::State { words: "no tool run yet".into(), good: None },
    };
    vec![
        Metric::new("checks_fine", "Checks that pass", "doctor findings: ok", count(Status::Ok)),
        Metric::new("checks_to_watch", "Checks to watch", "doctor findings: warning", count(Status::Warning)),
        Metric::new("checks_failing", "Checks that fail", "doctor findings: problem", count(Status::Problem)),
        Metric::new("last_tool_run", "Last tool run", "ping, tracepath or a name lookup", ran),
    ]
}

fn draw_page(s: &Settings, seen: &Seen) -> Node<Action> {
    let rows = seen
        .findings
        .iter()
        .map(|f| {
            let badge = match f.status {
                Status::Ok => Node::badge("fine", Status::Ok),
                Status::Warning => Node::badge("look", Status::Warning),
                Status::Problem => Node::badge("broken", Status::Problem),
                Status::Neutral => Node::badge("unknown", Status::Neutral),
            };
            vec![Node::body(f.what), badge, Node::body(f.says.clone())]
        })
        .collect();
    let columns = vec![ColumnName::new("what", "check"), ColumnName::new("found", "status"), ColumnName::new("what it means", "finding")];
    let mut doctor = vec![
        Node::anchor("doctor"),
        Node::heading("Network doctor"),
        Node::Table { columns, rows },
        Node::muted(format!("Read from: {}.", seen.source)),
    ];
    for note in &seen.notes {
        doctor.push(Node::row(vec![Node::badge("could not read", Status::Warning), Node::body(note.clone())]));
    }
    let mut tool = vec![Node::anchor("ping"), Node::heading("Tool")];
    match (&seen.ran, s.tool) {
        (_, Tool::None) => tool.push(Node::muted("No tool chosen: only the doctor runs. Choose one below, with a place to test.")),
        (Some(ran), _) => {
            tool.push(Node::code(ran.command.clone()));
            tool.push(Node::row(vec![
                if ran.ok { Node::badge("answered", Status::Ok) } else { Node::badge("no answer", Status::Warning) },
                Node::body(ran.summary.clone()),
            ]));
            if !ran.output.is_empty() {
                tool.push(Node::code(ran.output.join("\n")));
            }
        }
        (None, _) => tool.push(Node::muted("The tool has not run yet.")),
    }
    tool.push(Node::link("Name lookup settings", Action::open("name-lookup")));
    let not_here = Node::not_here(&[(
        "speed",
        "A speed test: not built. It would send tens of megabytes to a stranger's server, on a metered or hotel line too; the traffic shaping page asks for the line's speed instead.",
    )]);
    Node::column(vec![Node::card(doctor), Node::card(tool), not_here])
}

/// The concept: this job with its way.
pub fn concept() -> crate::concept::Concept {
    crate::concept::Concept::new(Diagnostics).way(tools::Tools).build()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn its_numbers_come_from_the_recorded_board() {
        let on_board = crate::simulated::test_board::on_the_board(concept());
        assert!(matches!(on_board("checks_fine"), Some(Reading::Count(n)) if n >= 1), "{:?}", on_board("checks_fine"));
        assert_eq!(on_board("last_tool_run"), Some(Reading::State { words: "no tool run yet".into(), good: None }));
    }

    #[test]
    fn a_target_is_an_address_or_a_strict_name_and_never_an_option() {
        assert_eq!(Target::parse("9.9.9.9").map(|t| t.to_string()), Ok("9.9.9.9".to_string()));
        assert_eq!(Target::parse(" Example.COM ").map(|t| t.to_string()), Ok("example.com".to_string()));
        assert!(Target::parse("2001:db8::1").is_ok());
        for bad in ["-f", "--flood", "-c 1000 example.com", "example.com;reboot", "a b", "example.com\n-f", "fe80::1%eth0", "", "../x"] {
            assert!(Target::parse(bad).is_err(), "{bad:?}");
        }
    }

    #[test]
    fn group_broadcast_and_any_addresses_are_refused() {
        for bad in ["255.255.255.255", "224.0.0.1", "ff02::1", "0.0.0.0", "::"] {
            assert!(Target::parse(bad).is_err_and(|e| e.contains("not one machine")), "{bad}");
        }
    }

    #[test]
    fn a_tool_without_a_place_is_a_problem() {
        let s = Settings { tool: Tool::Ping, ..Settings::default() };
        assert!(Diagnostics.check(&s, &Seen::default()).iter().any(|p| p.says.contains("Say which place to test")));
        assert!(Diagnostics.check(&Settings::default(), &Seen::default()).is_empty());
    }

    #[test]
    fn a_hand_edited_file_with_a_dash_target_does_not_load() {
        assert!(serde_json::from_str::<Settings>("{\"tool\":\"ping\",\"target\":\"-f\"}").is_err());
        assert!(serde_json::from_str::<Settings>("{\"tool\":\"ping\",\"target\":\"9.9.9.9\"}").is_ok());
    }
}
