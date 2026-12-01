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
//! - SSH's files: `/etc/ssh/sshd_config` (is the server installed?),
//!   `/etc/passwd` (the account names), and wick's own drop-in and key file
//!   (`programs/sshd.rs`).
//!
//! What Apply does: only SSH's login rules, when the owner lets wick keep
//! them: write the key file and the drop-in, check the whole configuration
//! with `sshd -t`, then `systemctl try-reload-or-restart ssh.service` (one
//! step; undo puts both files back and reloads again). Turning keeping off
//! removes both files the same way. The password, the tokens and the logins
//! are changed by the server's own forms (`server/src/account.rs`).

use serde::Deserialize;
use wick_core::{Allow, Answer, Answers, Command, Look, Need, Plan, Problem, Step, Thing, Way, WayAbout};

use super::{AdminAccess, Connections, Seen, Settings, Ssh, SshSeen, DEFAULT_HOME};
use crate::programs::sshd::{self, Rules};
use crate::programs::{ip, ss};

/// wickd's own settings file on the board.
pub const WICKD_JSON: &str = "/etc/wick/wickd.json";

pub const WAY: WayAbout = WayAbout {
    job: "admin-access",
    id: "wickd",
    title: "wickd's own login",
    trade_off: "One place for the pages, the API and MCP: one password, named agent tokens, logins in the journal, HTTPS on every listener but loopback; SSH's login rules when you let it keep them. One owner: more admins with roles are not built.",
    reads: &[
        ss::READ_SOCKETS,
        ip::READ_ADDRESSES,
        ip::READ_ROUTES_V4,
        ip::READ_ROUTES_V6,
        Allow::File { path: WICKD_JSON },
        sshd::READ_MAIN,
        sshd::READ_PASSWD,
    ],
    changes: &[sshd::WRITE_KEYS, sshd::WRITE_DROP_IN, sshd::TEST, sshd::RELOAD],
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
    #[serde(default)]
    tls: Option<String>,
}

/// The longest listen entry shown (an address and port).
const LISTEN_MOST: usize = 64;

impl Way<AdminAccess> for Wickd {
    type Own = ();
    type Facts = ();

    fn about(&self) -> WayAbout {
        WAY
    }

    fn looks(&self, settings: &Settings, _own: &(), seen: &Seen, _facts: &()) -> Vec<Look> {
        let mut looks = vec![
            ss::sockets(),
            ip::addresses(),
            ip::routes_v4(),
            ip::routes_v6(),
            Look::file(WICKD_JSON),
            sshd::main_config(),
            sshd::passwd(),
            sshd::drop_in(),
        ];
        // Second round: the key files of the account the drop-in names and
        // of the one the settings name.
        let in_drop_in = seen.ssh.drop_in.as_deref().and_then(sshd::parse_drop_in).map(|r| r.user);
        for user in in_drop_in.iter().chain(settings.ssh.user.iter()) {
            looks.push(Look::file(&sshd::keys_file(user)));
        }
        looks
    }

    fn see(&self, _settings: &Settings, _own: &(), answers: &Answers) -> (Seen, ()) {
        let mut seen = Seen {
            source:
                "ss -H -t -u -a -n -p, the addresses and roads (ip -j), listen, home_interfaces and tls from wickd.json, and SSH's files"
                    .into(),
            home: vec![DEFAULT_HOME.to_string()],
            ..Seen::default()
        };
        match answers.get(&ss::sockets()) {
            Some(Answer::Text(text)) => {
                seen.listeners = ss::parse_sockets(text).into_iter().filter(ss::Socket::is_listening).collect();
                seen.listeners_read = true;
            }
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
                    seen.listen = config.listen.iter().map(|l| crate::net::safe_name(l).chars().take(LISTEN_MOST).collect()).collect();
                    if let Some(home) = config.home_interfaces {
                        seen.home = home.into_iter().filter(|h| crate::net::is_interface_name(h)).collect();
                    }
                    seen.tls = config.tls.filter(|t| ["auto", "on", "off"].contains(&t.as_str()));
                }
                Err(_) => seen.notes.push(format!("{WICKD_JSON} could not be read as JSON.")),
            },
            Some(Answer::Failed(why)) => seen.notes.push(format!("{WICKD_JSON} could not be read: {why}")),
            _ => {}
        }
        seen.ssh = see_ssh(answers, &mut seen.notes);
        (seen, ())
    }

    fn adopt(&self, seen: &Seen, _facts: &()) -> (Settings, ()) {
        let mut settings = Settings::default();
        if let Some(rules) = seen.ssh.drop_in.as_deref().and_then(sshd::parse_drop_in) {
            let keys = seen.ssh.keys_file.as_deref().map(sshd::parse_keys).unwrap_or_default();
            settings.ssh = Ssh { kept: true, user: Some(rules.user), passwords: rules.passwords, keys };
        }
        (settings, ())
    }

    fn in_use(&self, _seen: &Seen, _facts: &()) -> bool {
        // wickd is always the admin surface it describes.
        true
    }

    fn check(&self, _old: &Settings, _new: &Settings, _own: &(), _seen: &Seen, _facts: &()) -> Vec<Problem> {
        // The job's checks cover SSH (the lock-out check included); there is
        // nothing more this way cannot do.
        Vec::new()
    }

    fn plan(&self, _old: &Settings, new: &Settings, _own: &(), seen: &Seen, _facts: &()) -> Plan {
        Plan::new(ssh_steps(&new.ssh, &seen.ssh).into_iter().collect())
    }
}

/// SSH's files, from the answers. The key file read is the one of the
/// account the drop-in names.
fn see_ssh(answers: &Answers, notes: &mut Vec<String>) -> SshSeen {
    let installed = match answers.get(&sshd::main_config()) {
        Some(Answer::Text(_)) => Some(true),
        Some(Answer::NoSuchFile) => Some(false),
        _ => None,
    };
    let mut ssh = SshSeen { installed, accounts: answers.text(&sshd::passwd()).map(sshd::accounts), ..SshSeen::default() };
    match answers.get(&sshd::drop_in()) {
        Some(Answer::Text(text)) => ssh.drop_in = Some(text.clone()),
        Some(Answer::Failed(why)) => notes.push(format!("wick's SSH rules could not be read: {why}")),
        _ => {}
    }
    if let Some(rules) = ssh.drop_in.as_deref().and_then(sshd::parse_drop_in) {
        ssh.keys_file = answers.text(&Look::file(&sshd::keys_file(&rules.user))).map(str::to_string);
    }
    ssh
}

/// The step that makes SSH's files what the settings say, or none when
/// they already are. Files are written whole; `sshd -t` checks them before
/// SSH reads them; undo puts both back (the applier) and reloads again.
fn ssh_steps(want: &Ssh, seen: &SshSeen) -> Option<Step> {
    let now_rules = seen.drop_in.as_deref().and_then(sshd::parse_drop_in);
    let mut commands = Vec::new();
    let says = match (&want.user, want.kept) {
        (Some(user), true) => {
            let drop_in = sshd::drop_in_text(&Rules { user: user.clone(), passwords: want.passwords });
            let keys = sshd::keys_text(&want.keys);
            let keys_now = if now_rules.as_ref().is_some_and(|r| &r.user == user) { seen.keys_file.as_deref() } else { None };
            if keys_now != Some(keys.as_str()) {
                commands.push(Command::write_file(&sshd::keys_file(user), keys));
            }
            if seen.drop_in.as_deref() != Some(drop_in.as_str()) {
                commands.push(Command::write_file(sshd::DROP_IN, drop_in));
            }
            if let Some(old) = now_rules.as_ref().filter(|r| &r.user != user) {
                commands.push(Command::remove_file(&sshd::keys_file(&old.user)));
            }
            let how = if want.passwords { "keys or a password" } else { "keys only, no passwords" };
            format!("Keep SSH's login rules: {} key(s) for {user}, {how}", want.keys.len())
        }
        _ => {
            let old = now_rules.as_ref().filter(|_| seen.drop_in.is_some())?;
            commands.push(Command::remove_file(sshd::DROP_IN));
            commands.push(Command::remove_file(&sshd::keys_file(&old.user)));
            "Stop keeping SSH's login rules: SSH goes back to Ubuntu's own".to_string()
        }
    };
    if commands.is_empty() {
        return None;
    }
    let mut step = Step::new(says);
    for command in commands {
        step = step.run(command);
    }
    Some(step.run(sshd::test()).run(sshd::reload()).undo(sshd::reload()).notice(
        "Open SSH sessions stay. Before you press Keep, log in again over SSH in a new window to be sure the new rules let you in; without Keep, the old rules come back.",
    ))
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
            for uplink in ip::uplinks(&routes) {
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

    fn propose(concept: &Concept, pairs: &[(&str, &str)]) -> wick_core::Proposal {
        concept.propose(&pairs.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect::<Vec<_>>())
    }

    const KEY: &str = "ssh-ed25519 AAAAC3NzaC1lZDI1NTE5AAAAIAbCdEfGhIjKlMnOpQrStUvWxYz0123456789AbCdEfGhIj owner@laptop";

    /// Synthetic: the recorded board has no SSH files in the simulated
    /// machine; these say openssh-server is installed and an account
    /// `ubuntu` exists.
    fn with_ssh() -> Concept {
        let board = Simulated::new();
        let answer = |way: &WayAbout, look: &Look| match look {
            Look::File { path } if path == sshd::MAIN_CONFIG => Answer::Text("Include /etc/ssh/sshd_config.d/*.conf\n".into()),
            Look::File { path } if path == sshd::PASSWD => {
                Answer::Text("root:x:0:0::/root:/bin/bash\nubuntu:x:1000:1000::/home/ubuntu:/bin/bash\n".into())
            }
            _ => board.look(way, look),
        };
        let mut concept = super::super::concept();
        concept.probe(&|thing| board.has(thing));
        let mut answer = answer;
        concept.adopt(&mut answer);
        concept.look(&mut answer);
        concept
    }

    #[test]
    fn keeping_ssh_rules_writes_the_keys_and_the_drop_in_checks_them_and_reloads() {
        let proposal = propose(&with_ssh(), &[("ssh_kept", "on"), ("ssh_user", "ubuntu"), ("ssh_keys", KEY), ("ssh_passwords", "off")]);
        assert!(proposal.is_ready(), "{:?}", proposal.problems());
        let step = &proposal.plan().steps[0];
        let shown: Vec<String> = step.commands.iter().map(|c| c.short()).collect();
        assert_eq!(
            shown,
            [
                "write /etc/ssh/wick-keys/ubuntu (2 lines)",
                "write /etc/ssh/sshd_config.d/01-wick.conf (5 lines)",
                "sshd -t",
                "systemctl try-reload-or-restart ssh.service"
            ]
        );
        assert_eq!(step.undo.iter().map(|c| c.shown()).collect::<Vec<_>>(), ["systemctl try-reload-or-restart ssh.service"]);
        assert_eq!(proposal.impact(), wick_core::Impact::High);
    }

    /// SEC-3: SSH keys are a login credential. A change to them waits for
    /// the owner even while wick keeps no SSH rules yet (no step), or an
    /// agent's key would ride along with the owner's later plan.
    #[test]
    fn a_change_to_the_ssh_keys_is_high_impact_even_with_no_step() {
        let proposal = propose(&with_ssh(), &[("ssh_keys", KEY)]);
        assert!(proposal.is_ready() && proposal.plan().is_empty(), "{:?}", proposal.problems());
        assert_eq!(proposal.impact(), wick_core::Impact::High);
        assert_eq!(proposal.advanced_changes(), ["SSH keys"]);
    }

    #[test]
    fn passwords_off_with_no_key_is_refused_so_the_owner_keeps_a_way_in() {
        let proposal = propose(&with_ssh(), &[("ssh_kept", "on"), ("ssh_user", "ubuntu"), ("ssh_passwords", "off")]);
        let says: Vec<&str> = proposal.problems().iter().map(|p| p.says.as_str()).collect();
        assert!(says.iter().any(|s| s.contains("at least one key")), "{says:?}");
    }

    #[test]
    fn an_account_the_router_does_not_have_is_refused() {
        let proposal = propose(&with_ssh(), &[("ssh_kept", "on"), ("ssh_user", "nobody-here"), ("ssh_keys", KEY)]);
        assert!(proposal.problems().iter().any(|p| p.says.contains("no account called nobody-here")));
    }

    #[test]
    fn ssh_rules_kept_as_they_are_plan_nothing() {
        let rules = Rules { user: sshd::UserName::parse("ubuntu").unwrap_or_else(|e| panic!("{e}")), passwords: false };
        let seen = SshSeen {
            installed: Some(true),
            drop_in: Some(sshd::drop_in_text(&rules)),
            keys_file: Some(sshd::keys_text(&[sshd::SshKey::parse(KEY).unwrap_or_else(|e| panic!("{e}"))])),
            accounts: Some(vec!["ubuntu".into()]),
        };
        let want = Ssh { kept: true, user: Some(rules.user.clone()), passwords: false, keys: sshd::parse_keys(KEY) };
        assert!(ssh_steps(&want, &seen).is_none());
        let off = ssh_steps(&Ssh::default(), &seen).map(|s| s.commands.iter().map(|c| c.shown()).collect::<Vec<_>>());
        assert_eq!(
            off.unwrap_or_default()[..2],
            ["remove /etc/ssh/sshd_config.d/01-wick.conf".to_string(), "remove /etc/ssh/wick-keys/ubuntu".to_string()]
        );
    }

    #[test]
    fn the_https_card_says_https_is_on() {
        let text = adopted().page().labels().join("\n");
        assert!(text.contains("Every listener that is not loopback speaks HTTPS only"), "{text}");
        assert!(!text.contains("Not built yet (architecture O8)"));
    }

    #[test]
    fn changing_the_parameter_runs_nothing() {
        let proposal = adopted().propose(&[("most_listeners_shown".to_string(), "16".to_string())]);
        assert!(proposal.is_ready() && proposal.plan().is_empty());
    }
}
