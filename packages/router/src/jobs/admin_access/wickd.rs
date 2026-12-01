//! The wickd way of admin access: wickd's own login, read from the machine.
//!
//! wickd itself is the admin surface (its pages, its JSON API, its MCP
//! endpoint), so this way has nothing to install and nothing to plan. It
//! reads:
//!
//! - `ss -H -t -u -a -n -p`: every listening socket (SSH on port 22 included);
//! - `ip -j addr` and `ip -j -4/-6 route show table all`: which interface
//!   holds which address, and which holds the road to the internet;
//! - `/etc/wick/wickd.json`: only its `listen` and `home_interfaces` keys.
//!   It also holds the admin password's hash and the token hashes; this way
//!   reads the file as a whole (a look cannot read half a file) and keeps
//!   nothing else: no hash is put in what it saw, shown, or sent to an
//!   agent. On a machine started with another settings folder the file is
//!   not there and the defaults are shown.
//!
//! What Apply does: nothing (an empty plan). The password, the tokens and
//! the logins are changed by the server's own forms (`server/src/account.rs`).

use serde::Deserialize;
use wick_core::{Allow, Answer, Answers, Look, Need, Plan, Problem, Thing, Way, WayAbout};

use super::{AdminAccess, Connections, Seen, Settings, DEFAULT_HOME};
use crate::programs::{ip, ss};

/// wickd's own settings file on the board.
pub const WICKD_JSON: &str = "/etc/wick/wickd.json";

pub const WAY: WayAbout = WayAbout {
    job: "admin-access",
    id: "wickd",
    title: "wickd's own login",
    trade_off: "One place for the pages, the API and MCP: one password, named agent tokens, logins in the journal; HTTPS and more than one user are not built yet.",
    reads: &[ss::READ_SOCKETS, ip::READ_ADDRESSES, ip::READ_ROUTES_V4, ip::READ_ROUTES_V6, Allow::File { path: WICKD_JSON }],
    changes: &[],
    needs: &[
        Need { thing: Thing::Program("ss"), why: "lists what listens on the machine", install: "apt install iproute2" },
        Need { thing: Thing::Program("ip"), why: "reads the addresses and the road to the internet", install: "apt install iproute2" },
    ],
    source: file!(),
};

pub struct Wickd;

/// The two keys of wickd.json this way reads; every other key (hashes
/// included) is skipped by serde and never kept.
#[derive(Deserialize, Default)]
struct WickdJson {
    #[serde(default)]
    listen: Vec<String>,
    #[serde(default)]
    home_interfaces: Option<Vec<String>>,
}

/// The longest listen entry shown (an address and port).
const LISTEN_MOST: usize = 64;

impl Way<AdminAccess> for Wickd {
    type Own = ();
    type Facts = ();

    fn about(&self) -> WayAbout {
        WAY
    }

    fn looks(&self, _settings: &Settings, _own: &(), _seen: &Seen, _facts: &()) -> Vec<Look> {
        vec![ss::sockets(), ip::addresses(), ip::routes_v4(), ip::routes_v6(), Look::file(WICKD_JSON)]
    }

    fn see(&self, _settings: &Settings, _own: &(), answers: &Answers) -> (Seen, ()) {
        let mut seen = Seen {
            source: "ss -H -t -u -a -n -p, the addresses and roads (ip -j), and listen and home_interfaces from wickd.json".into(),
            home: vec![DEFAULT_HOME.to_string()],
            ..Seen::default()
        };
        match answers.get(&ss::sockets()) {
            Some(Answer::Text(text)) => seen.listeners = ss::parse_sockets(text).into_iter().filter(ss::Socket::is_listening).collect(),
            Some(Answer::Failed(why)) => seen.notes.push(format!("What listens could not be read: {why}")),
            _ => {}
        }
        seen.connections = answers.text(&ip::addresses()).and_then(|text| connections(text, answers));
        if seen.connections.is_none() {
            seen.notes.push("The machine's addresses could not be read (ip -j addr).".into());
        }
        match answers.get(&Look::file(WICKD_JSON)) {
            Some(Answer::Text(text)) => match serde_json::from_str::<WickdJson>(text) {
                Ok(config) => {
                    seen.listen =
                        config.listen.iter().map(|l| crate::jobs::devices::safe_name(l).chars().take(LISTEN_MOST).collect()).collect();
                    if let Some(home) = config.home_interfaces {
                        seen.home = home.into_iter().filter(|h| crate::net::is_interface_name(h)).collect();
                    }
                }
                Err(_) => seen.notes.push(format!("{WICKD_JSON} could not be read as JSON.")),
            },
            Some(Answer::Failed(why)) => seen.notes.push(format!("{WICKD_JSON} could not be read: {why}")),
            _ => {}
        }
        (seen, ())
    }

    fn in_use(&self, _seen: &Seen, _facts: &()) -> bool {
        // wickd is always the admin surface it describes.
        true
    }

    fn check(&self, _old: &Settings, _new: &Settings, _own: &(), _seen: &Seen, _facts: &()) -> Vec<Problem> {
        // Only a parameter changes; there is nothing this way cannot do.
        Vec::new()
    }

    fn plan(&self, _old: &Settings, _new: &Settings, _own: &(), _seen: &Seen, _facts: &()) -> Plan {
        // Nothing on the machine changes; the parameter is saved.
        Plan::empty()
    }
}

/// The addresses by interface and the uplinks, from `ip -j addr` and the
/// main table's default roads (both families).
pub fn connections(addresses: &str, answers: &Answers) -> Option<Connections> {
    let mut found = Connections::default();
    for interface in ip::parse_interfaces(addresses).ok()? {
        for address in &interface.addr_info {
            if let Ok(ip) = address.local.parse() {
                found.addresses.push((ip, interface.ifname.clone()));
            }
        }
    }
    for (look, ipv6) in [(ip::routes_v4(), false), (ip::routes_v6(), true)] {
        if let Some(text) = answers.text(&look) {
            let routes = ip::parse_routes(text, ipv6).unwrap_or_default();
            let defaults = routes.iter().filter(|r| r.dst == "default" && r.table() == "main").filter_map(|r| r.dev.clone());
            for uplink in defaults {
                if !found.uplinks.contains(&uplink) {
                    found.uplinks.push(uplink);
                }
            }
        }
    }
    Some(found)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::concept::Concept;
    use crate::machine::Machine;
    use crate::simulated::Simulated;

    fn adopted() -> Concept {
        let board = Simulated::new();
        let mut concept = super::super::concept();
        concept.probe(&|thing| board.has(thing));
        concept.adopt(&mut |way, look| board.look(way, look));
        concept.look(&mut |way, look| board.look(way, look));
        concept
    }

    #[test]
    fn the_board_shows_ssh_answering_on_the_uplink_and_who_blocks_it() {
        let text = adopted().page().labels().join("\n");
        assert!(text.contains("reachable from the uplink"));
        assert!(text.contains("wlx020000000a90"));
        assert!(text.contains("the gatekeeper's work"));
    }

    #[test]
    fn the_board_shows_where_the_admin_pages_may_answer() {
        let text = adopted().page().labels().join("\n");
        assert!(text.contains("the home network (br-wick)"));
        assert!(text.contains("Tailscale's private tunnel (tailscale0)"));
        assert!(text.contains("holds the road to the internet (the uplink)"));
    }

    #[test]
    fn only_listen_and_home_interfaces_are_kept_from_wickd_json() {
        // Synthetic: a wickd.json with hashes in it, put on the simulated
        // board for this test.
        let board = Simulated::new();
        let json = r#"{"listen":["10.77.0.1:8088"],"home_interfaces":["br-wick","br-guest"],"admin_password_hash":"$argon2id$v=19$m=19456,t=2,p=1$c2FsdA$aGFzaA"}"#;
        let answer = |way: &WayAbout, look: &Look| match look {
            Look::File { path } if path == WICKD_JSON => Answer::Text(json.into()),
            _ => board.look(way, look),
        };
        let mut concept = super::super::concept();
        concept.probe(&|thing| board.has(thing));
        let mut answer = answer;
        concept.look(&mut answer);
        let text = concept.page().labels().join("\n");
        assert!(text.contains("br-wick, br-guest") && text.contains("10.77.0.1:8088"));
        assert!(!text.contains("argon2"), "a hash is never shown");
    }

    #[test]
    fn changing_the_parameter_runs_nothing() {
        let proposal = adopted().propose(&[("most_listeners_shown".to_string(), "16".to_string())]);
        assert!(proposal.is_ready() && proposal.plan().is_empty());
    }
}
