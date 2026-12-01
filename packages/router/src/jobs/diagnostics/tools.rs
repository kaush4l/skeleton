//! The one way to run diagnostics: the Linux tools, as declared looks.
//!
//! The network doctor asks, every time the page is opened:
//!
//! 1. `iw dev`: is an access point up, and with which network name?
//! 2. `ip -j -4 route show table all` and `ip -j addr`: is there a road to
//!    the internet (the default route), and is the uplink's own address a
//!    private one (another router in front: doors from outside cannot work)?
//! 3. `resolvectl status` and `resolvectl query --legend=no -- `
//!    [`super::DOCTOR_NAME`]: does the router know a name server, and does a
//!    name answer?
//! 4. `nmcli -t networking connectivity`: what NetworkManager's own check
//!    last found: the internet, a sign-in page in the way (a hotel or café
//!    portal), only a local network, or nothing. Without `check` this asks
//!    NetworkManager what it knows; it sends nothing.
//!
//! Then the chosen tool, with the target as one argument after `--`:
//! `ping -n -c <pings> -w <seconds>`, `tracepath -n -m <hops>`, or
//! `resolvectl query --legend=no` (a name, or an address for a reverse
//! lookup).
//!
//! This way changes nothing: it declares no change, and its plan is always
//! empty. Its needs are only `ip`: a tool that is not installed shows as a
//! finding the doctor could not make, not as a broken page.

use std::net::IpAddr;

use wick_core::{Answer, Answers, Look, Need, Plan, Problem, Status, Thing, Way, WayAbout};

use super::{Diagnostics, Finding, Ran, Seen, Settings, Tool, DOCTOR_NAME, HOPS, MOST_OUTPUT_LINES, PINGS, PING_SECONDS};
use crate::programs::{ip, iputils, iw, nmcli, resolvectl};

pub const WAY: WayAbout = WayAbout {
    job: "diagnostics",
    id: "tools",
    title: "ping, tracepath, resolvectl and the doctor's looks",
    trade_off: "Uses the tools Ubuntu already has and changes nothing; it tests from the router, which may see the internet differently from a phone behind it.",
    reads: &[
        ip::READ_ADDRESSES,
        ip::READ_ROUTES_V4,
        iw::READ_DEVICES,
        resolvectl::READ_STATUS,
        resolvectl::READ_QUERY,
        nmcli::READ_CONNECTIVITY,
        iputils::READ_PING,
        iputils::READ_TRACEPATH,
    ],
    changes: &[],
    needs: &[Need { thing: Thing::Program("ip"), why: "reads the roads and addresses the doctor looks at", install: "apt install iproute2" }],
    source: file!(),
};

pub struct Tools;

impl Way<Diagnostics> for Tools {
    type Own = ();
    type Facts = ();

    fn about(&self) -> WayAbout {
        WAY
    }

    fn looks(&self, settings: &Settings, _own: &(), _seen: &Seen, _facts: &()) -> Vec<Look> {
        let mut looks = doctor_looks();
        looks.extend(tool_look(settings));
        looks
    }

    fn see(&self, settings: &Settings, _own: &(), answers: &Answers) -> (Seen, ()) {
        let mut seen = Seen { source: "iw, ip, resolvectl and NetworkManager, asked just now".into(), ..Seen::default() };
        seen.findings.push(wifi(answers));
        seen.findings.extend(road(answers));
        seen.findings.push(names(answers));
        seen.findings.push(internet(answers));
        if let Some(look) = tool_look(settings) {
            seen.ran = Some(ran(settings, &look, answers.get(&look)));
        }
        (seen, ())
    }

    fn in_use(&self, _seen: &Seen, _facts: &()) -> bool {
        true
    }

    fn check(&self, _old: &Settings, _new: &Settings, _own: &(), _seen: &Seen, _facts: &()) -> Vec<Problem> {
        // Reading only: there is nothing this way cannot do.
        Vec::new()
    }

    fn plan(&self, _old: &Settings, _new: &Settings, _own: &(), _seen: &Seen, _facts: &()) -> Plan {
        // Diagnostics change nothing on the machine; new settings are saved.
        Plan::empty()
    }
}

/// The network doctor's questions, asked with this way's declaration. The
/// server's auto check asks the same ones and reads the answers with
/// [`wifi`], [`road`], [`names`] and [`internet`] (architecture A148).
pub fn doctor_looks() -> Vec<Look> {
    vec![iw::devices(), ip::routes_v4(), ip::addresses(), resolvectl::status(), resolvectl::query(DOCTOR_NAME), nmcli::connectivity()]
}

/// The chosen tool's look, with its bounds from the parameters.
fn tool_look(s: &Settings) -> Option<Look> {
    let target = s.target.as_ref()?.to_string();
    match s.tool {
        Tool::None => None,
        Tool::Ping => Some(iputils::ping(s.tuning.get(&PINGS), s.tuning.get(&PING_SECONDS), &target)),
        Tool::Trace => Some(iputils::tracepath(s.tuning.get(&HOPS), &target)),
        Tool::Lookup => Some(resolvectl::query(&target)),
    }
}

/// The chosen tool's answer, in one sentence and a few lines.
fn ran(s: &Settings, look: &Look, answer: Option<&Answer>) -> Ran {
    let command = look.shown();
    let text = match answer {
        Some(Answer::Text(text)) => text.clone(),
        Some(Answer::Failed(why)) => {
            let summary = match s.tool {
                Tool::Ping => iputils::ping_failed(why),
                Tool::Lookup => format!("The name did not resolve: {why}"),
                _ => format!("It could not finish: {why}"),
            };
            return Ran { command, summary, ok: false, output: Vec::new() };
        }
        _ => return Ran { command, summary: "No answer was read.".into(), ok: false, output: Vec::new() },
    };
    let output: Vec<String> = text.lines().take(MOST_OUTPUT_LINES).map(str::to_string).collect();
    let (summary, ok) = match s.tool {
        Tool::Ping => match iputils::parse_ping(&text) {
            Some(p) => {
                let time = p.average_ms.map(|ms| format!(", in about {ms:.1} ms")).unwrap_or_default();
                (format!("{} of {} answered{time}.", p.answered, p.sent), p.answered > 0)
            }
            None => ("ping printed nothing this page can read.".into(), false),
        },
        Tool::Trace => {
            let (hops, pmtu) = iputils::parse_tracepath(&text);
            let silent = hops.iter().filter(|h| h.address.is_none()).count();
            let last = hops.iter().rev().find_map(|h| h.address.clone()).unwrap_or_else(|| "nobody".into());
            let mtu = pmtu.map(|m| format!("; the largest packet that passes is {m} bytes")).unwrap_or_default();
            (format!("{} hops, {silent} silent; the last that answered was {last}{mtu}.", hops.len()), !hops.is_empty())
        }
        Tool::Lookup => {
            let found = resolvectl::parse_query(&text);
            let list: Vec<String> = found.iter().map(IpAddr::to_string).collect();
            (format!("{} answers: {}.", list.len(), list.join(", ")), !found.is_empty())
        }
        Tool::None => (String::new(), true),
    };
    Ran { command, summary, ok, output }
}

fn finding(what: &'static str, status: Status, says: impl Into<String>) -> Finding {
    Finding { what, status, says: says.into() }
}

/// Is an access point up?
/// The most of a network name shown: an SSID is at most 32 bytes.
const SSID_SHOWN_MOST: usize = 32;

pub fn wifi(answers: &Answers) -> Finding {
    let Some(text) = answers.text(&iw::devices()) else {
        return finding("The Wi-Fi", Status::Neutral, "iw could not be asked, so the Wi-Fi could not be checked.");
    };
    let radios = iw::parse_devices(text);
    match radios.iter().find(|r| r.is_access_point()) {
        Some(ap) => {
            let name = wick_core::plan::shown(ap.ssid.as_deref().unwrap_or_default(), SSID_SHOWN_MOST);
            finding("The Wi-Fi", Status::Ok, format!("The access point is on ({}), with the network name \"{name}\".", ap.interface))
        }
        None => finding("The Wi-Fi", Status::Warning, "No access point is running, so phones and laptops cannot join by Wi-Fi."),
    }
}

/// Is there a road out, and is the uplink's address a private one?
pub fn road(answers: &Answers) -> Vec<Finding> {
    let routes = answers.text(&ip::routes_v4()).and_then(|t| ip::parse_routes(t, false).ok()).unwrap_or_default();
    let Some(default) = ip::default_route(&routes) else {
        return vec![finding(
            "The road out",
            Status::Problem,
            "There is no default route: the router does not know where the internet is. Check the uplink: its cable, or the Wi-Fi it joins.",
        )];
    };
    let dev = default.dev.clone().unwrap_or_default();
    let via = default.gateway.clone().map(|g| format!(" through {g}")).unwrap_or_default();
    let mut found = vec![finding("The road out", Status::Ok, format!("The router reaches the internet over {dev}{via}."))];
    let interfaces = answers.text(&ip::addresses()).and_then(|t| ip::parse_interfaces(t).ok()).unwrap_or_default();
    let own =
        interfaces.iter().find(|i| i.ifname == dev).and_then(|i| i.addr_info.iter().find(|a| a.family == "inet")).map(|a| a.local.clone());
    if let Some(address) = own.and_then(|a| a.parse::<IpAddr>().ok()) {
        if crate::address_plan::is_behind_another_nat(address) {
            found.push(finding(
                "Another router in front",
                Status::Neutral,
                format!("The uplink's own address {address} is a private one: another router (the hotel's, the provider's) shares one internet address. The internet works, but doors from outside cannot reach your home (double NAT)."),
            ));
        }
    }
    found
}

/// Does the router know a name server, and do names answer?
pub fn names(answers: &Answers) -> Finding {
    let servers = answers
        .text(&resolvectl::status())
        .and_then(|t| resolvectl::parse_status(t).ok())
        .map(|s| s.global.servers.len() + s.default_links().map(|l| l.servers.len()).sum::<usize>())
        .unwrap_or(0);
    match answers.get(&resolvectl::query(DOCTOR_NAME)) {
        Some(Answer::Text(text)) if !resolvectl::parse_query(text).is_empty() => {
            finding("Names", Status::Ok, format!("Names answer: {DOCTOR_NAME} was found."))
        }
        _ if servers == 0 => finding(
            "Names",
            Status::Problem,
            "The router knows no name server, so names cannot become addresses. The uplink usually brings one; check it, or choose servers on the Name lookup page.",
        ),
        Some(Answer::Failed(why)) => {
            finding("Names", Status::Problem, format!("The router knows a name server, but {DOCTOR_NAME} did not resolve ({why}). If a sign-in page is in the way, sign in first."))
        }
        _ => finding("Names", Status::Neutral, "The name lookup could not be tried."),
    }
}

/// What NetworkManager's connectivity check last found.
pub fn internet(answers: &Answers) -> Finding {
    let state = answers.text(&nmcli::connectivity()).map(str::trim).unwrap_or_default();
    match state {
        "full" => finding("The internet", Status::Ok, "NetworkManager reached the internet."),
        "portal" => finding(
            "The internet",
            Status::Warning,
            "A sign-in page is in the way (a hotel or café portal). Open any web page on a phone at home and sign in; everyone behind the router then shares that sign-in.",
        ),
        "limited" => finding("The internet", Status::Warning, "The uplink is connected to a network, but that network does not reach the internet."),
        "none" => finding("The internet", Status::Problem, "NetworkManager has no connection to any network."),
        _ => finding("The internet", Status::Neutral, "NetworkManager cannot tell: its connectivity check is off or has not run yet."),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::concept::Concept;
    use crate::machine::Machine;
    use crate::simulated::Simulated;
    use wick_core::WayAbout;

    // Synthetic answers: the board was not asked to ping or look anything up.
    const PING: &str = "PING 9.9.9.9 (9.9.9.9) 56(84) bytes of data.\n\n--- 9.9.9.9 ping statistics ---\n3 packets transmitted, 2 received, 33.3333% packet loss, time 2003ms\nrtt min/avg/max/mdev = 20.9/21.6/22.6/0.700 ms\n";
    const FOUND: &str = "connectivity-check.ubuntu.com: 192.0.2.80 -- link: wlx020000000a90\n";

    /// The board's recordings, plus synthetic answers for what it was not
    /// asked; `connectivity` is what NetworkManager says.
    fn looked(typed: &[(&str, &str)], connectivity: &'static str) -> Concept {
        let sim = Simulated::new();
        let answer = |way: &WayAbout, look: &Look| match look {
            _ if look == &nmcli::connectivity() => Answer::Text(format!("{connectivity}\n")),
            _ if look == &resolvectl::query(DOCTOR_NAME) => Answer::Text(FOUND.into()),
            Look::Command { program, .. } if program == "ping" => Answer::Text(PING.into()),
            _ => sim.look(way, look),
        };
        let mut concept = super::super::concept();
        concept.probe(&|thing| sim.has(thing));
        concept.adopt(&mut { answer });
        if !typed.is_empty() {
            let typed: Vec<(String, String)> = typed.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect();
            let proposal = concept.propose(&typed);
            assert!(proposal.is_ready() && proposal.plan().is_empty(), "{:?}", proposal.problems());
            assert!(concept.load(proposal.settings()).is_ok());
        }
        concept.look(&mut { answer });
        concept
    }

    #[test]
    fn the_doctor_explains_the_board_in_plain_words() {
        let text = looked(&[], "portal").page().labels().join("\n");
        assert!(text.contains("The access point is on (wlp3s0), with the network name \"Wick\"."));
        assert!(text.contains("The router reaches the internet over wlx020000000a90 through 192.168.8.1."));
        assert!(text.contains("192.168.10.212 is a private one") && text.contains("double NAT"));
        assert!(text.contains("Names answer"));
        assert!(text.contains("A sign-in page is in the way"));
    }

    #[test]
    fn a_ping_runs_as_a_bounded_look_with_the_target_after_a_double_dash() {
        let concept = looked(&[("tool", "ping"), ("target", "9.9.9.9")], "full");
        let text = concept.page().labels().join("\n");
        assert!(text.contains("ping -n -c 3 -w 5 -- 9.9.9.9"));
        assert!(text.contains("2 of 3 answered, in about 21.6 ms."));
    }

    #[test]
    fn diagnostics_never_plan_anything_and_declare_no_change() {
        let concept = looked(&[], "full");
        let proposal = concept.propose(&[("tool".into(), "trace".into()), ("target".into(), "example.com".into())]);
        assert!(proposal.is_ready() && proposal.plan().is_empty());
        assert!(WAY.changes.is_empty());
    }

    #[test]
    fn a_target_that_looks_like_an_option_never_reaches_a_look() {
        let concept = looked(&[], "full");
        for bad in ["-f", "--help", "-w 999 9.9.9.9", "224.0.0.1"] {
            let proposal = concept.propose(&[("tool".into(), "ping".into()), ("target".into(), bad.into())]);
            assert!(!proposal.is_ready(), "{bad}");
        }
    }

    #[test]
    fn no_road_out_is_the_first_thing_said() {
        let mut answers = Answers::new();
        answers.insert(ip::routes_v4(), Answer::Text("[]".into()));
        let found = road(&answers);
        assert_eq!(found[0].status, Status::Problem);
        assert!(found[0].says.contains("no default route"));
    }
}
