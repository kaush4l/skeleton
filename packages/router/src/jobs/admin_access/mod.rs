//! The admin-access job: who may change the router, and from where.
//!
//! In plain words: the router's settings pages are like the key to the
//! house. Only the owner should have it, so there is a long password, the
//! pages answer only at home (or through the owner's private tunnel), never
//! from the internet, and every login and every wrong password is written
//! down. Helpers (AI agents) get their own keys, called tokens: each has a
//! name and says what it may do, and the owner can take one back at any
//! time. Before anything risky runs from a page, the router asks for the
//! password again if the last login was not just now.
//!
//! This file is the **job**: the listen rule (where the pages may answer),
//! the page that shows it with what is listening on the machine (SSH
//! included), and the owner's cards (password, tokens, logins) drawn from
//! facts the server hands in ([`Account`], [`account_page`]). One way,
//! [`wickd`], reads the machine. The changes themselves (a new password, a
//! token made or revoked, signing out everywhere) are wickd's own and are
//! done by the server (`server/src/account.rs`), never by a plan: they change
//! wickd's settings file and its memory, not the machine, and an agent can
//! never ask for them.
//!
//! Expert terms: admin authentication (Argon2id password hash, session
//! cookie, CSRF token), re-authentication before high-impact changes
//! (docs/standard.md C-12), MCP bearer tokens with a scope, listed and
//! revocable (D-03), listen-address policy (architecture A7: loopback, a
//! private address on a home interface, Tailscale's CGNAT range on
//! `tailscale0`, never the uplink), SSH exposure (A-01, A-03).
//!
//! **What is read**: the listening sockets (`ss -H -t -u -a -n -p`), the addresses and
//! default roads (`ip -j addr`, `ip -j -4/-6 route`), and wickd's own
//! settings file for `listen` and `home_interfaces` only (its password and
//! token hashes are never shown or kept). **What Apply does**: nothing on the
//! machine; this job has only parameters. Blocking SSH from the uplink is
//! the gatekeeper job's work (the firewall); this page shows it.

pub mod wickd;

use std::net::IpAddr;

use serde::{Deserialize, Serialize};
use wick_core::{Action, Changes, Choice, ColumnName, Field, FieldKind, Job, Node, Parameter, Problem, Status, Tuning};

use crate::firewall::SSH_PORT;
use crate::net::Cidr;
use crate::programs::ss::{self, Socket};

pub const ABOUT: wick_core::About = wick_core::About {
    id: "admin-access",
    title: "Admin access",
    expert: "admin login, listen addresses, re-authentication, SSH exposure, MCP tokens",
    summary: "Only the owner may change the router: a strong password, and a page that answers only at home.",
    parameters: &[MOST_LISTENERS],
    guide: include_str!("../../../../../docs/manual/admin-access.md"),
    source: file!(),
};

/// How many listening sockets the page lists.
pub const MOST_LISTENERS: Parameter = Parameter {
    key: "most_listeners_shown",
    label: "Most listening programs listed",
    help: "The page lists at most this many listening sockets, so a machine running many services still shows a short page.",
    unit: "sockets",
    default: 64,
    min: 8,
    max: 1_024,
};

/// Tailscale's interface on Linux (its default name).
pub const TAILSCALE_INTERFACE: &str = "tailscale0";

/// This machine only (RFC 1122, RFC 4291).
const LOOPBACK: &[&str] = &["127.0.0.0/8", "::1/128"];

/// Private home-network addresses (RFC 1918).
const HOME_RANGES: &[&str] = &["10.0.0.0/8", "172.16.0.0/12", "192.168.0.0/16"];

/// Carrier-grade NAT space (RFC 6598), which Tailscale uses for its own.
const TAILSCALE_RANGE: &str = "100.64.0.0/10";

/// The home network's interface when `wickd.json` names none.
pub const DEFAULT_HOME: &str = "br-wick";

/// How many characters of a token name the forms take.
pub const TOKEN_NAME_MOST: usize = 32;

pub struct AdminAccess;

/// Only a parameter: the changes this page offers are wickd's own (see the
/// file header), not settings of this job.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Settings {
    #[serde(default)]
    pub tuning: Tuning,
}

/// The machine's addresses by interface, and the interfaces that hold a
/// default road in the main table (the uplinks): what the listen rule needs.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Connections {
    pub addresses: Vec<(IpAddr, String)>,
    pub uplinks: Vec<String>,
}

/// What the machine is doing, as this job sees it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Seen {
    /// `None` when the addresses could not be read.
    pub connections: Option<Connections>,
    /// The listening sockets (`ss`), conversations left out.
    pub listeners: Vec<Socket>,
    /// `home_interfaces` from wickd.json (or the default).
    pub home: Vec<String>,
    /// `listen` from wickd.json, as written there.
    pub listen: Vec<String>,
    pub source: String,
    pub notes: Vec<String>,
}

impl Job for AdminAccess {
    type Settings = Settings;
    type Seen = Seen;

    fn about(&self) -> wick_core::About {
        ABOUT
    }

    fn page(&self, settings: &Settings, seen: &Seen) -> Node<Action> {
        draw_page(settings, seen)
    }

    fn fields(&self, s: &Settings) -> Vec<Field> {
        s.tuning.fields(ABOUT.parameters)
    }

    fn take(&self, s: &mut Settings, changes: &Changes) -> Vec<Problem> {
        s.tuning.apply(changes, ABOUT.parameters);
        Vec::new()
    }

    fn check(&self, _s: &Settings, _seen: &Seen) -> Vec<Problem> {
        // A parameter in range is all this job has; its range is checked
        // with its shape.
        Vec::new()
    }

    fn check_file(&self, s: &Settings) -> Vec<Problem> {
        s.tuning.check(ABOUT.parameters)
    }
}

fn in_any(ranges: &[&str], ip: IpAddr) -> bool {
    ranges.iter().filter_map(|range| Cidr::parse(range)).any(|range| range.contains(ip))
}

/// May the admin pages and MCP answer on `ip` (docs/architecture.md A7)?
/// `Ok` says why it may, `Err` why not. The server's start-up (`--listen`,
/// `server/src/listen.rs`) and this page use this one rule.
pub fn listen_rule(ip: IpAddr, home: &[String], connections: Option<&Connections>) -> Result<String, String> {
    let ip = match ip {
        IpAddr::V6(v6) => v6.to_ipv4_mapped().map(IpAddr::V4).unwrap_or(IpAddr::V6(v6)),
        v4 => v4,
    };
    if in_any(LOOPBACK, ip) {
        return Ok("this machine only (loopback)".into());
    }
    let home_kind = in_any(HOME_RANGES, ip);
    let tailscale_kind = in_any(&[TAILSCALE_RANGE], ip);
    if !home_kind && !tailscale_kind {
        return Err(format!(
            "only this machine (127.0.0.1, ::1), private home-network addresses (10.x, 172.16-31.x, 192.168.x) on the home network's interfaces, and Tailscale (100.64.0.0/10 on {TAILSCALE_INTERFACE}) are allowed"
        ));
    }
    let Some(connections) = connections else {
        return Err(format!(
            "wickd could not read this machine's addresses (ip -j addr), so it cannot tell which connection {ip} is on; only loopback is allowed until it can"
        ));
    };
    let Some((_, interface)) = connections.addresses.iter().find(|(held, _)| *held == ip) else {
        return Err(format!("{ip} is not an address of this machine"));
    };
    if connections.uplinks.contains(interface) {
        return Err(format!(
            "{ip} is on {interface}, which holds the road to the internet (the uplink); a private address there belongs to the network upstream, not to the home network"
        ));
    }
    if tailscale_kind {
        if interface == TAILSCALE_INTERFACE {
            return Ok(format!("Tailscale's private tunnel ({TAILSCALE_INTERFACE})"));
        }
        return Err(format!(
            "{ip} is in 100.64.0.0/10 but on {interface}, not {TAILSCALE_INTERFACE}; internet providers use that range too (carrier-grade NAT), so there it is the internet side"
        ));
    }
    if home.iter().any(|h| h == interface) {
        return Ok(format!("the home network ({interface})"));
    }
    Err(format!(
        "{ip} is on {interface}, which is not one of the home network's interfaces ({}; home_interfaces in wickd.json)",
        if home.is_empty() { "none set".to_string() } else { home.join(", ") }
    ))
}

fn draw_page(s: &Settings, seen: &Seen) -> Node<Action> {
    Node::column(vec![listen_card(seen), ssh_card(seen), listeners_card(s, seen), https_card(seen)])
}

fn listen_card(seen: &Seen) -> Node<Action> {
    let mut card = vec![Node::anchor("listen"), Node::heading("Where the admin pages may answer")];
    card.push(Node::body(
        "wickd refuses at start to listen anywhere the internet could reach: only this machine, a private address on a home interface, and Tailscale's tunnel. The uplink never, even when its address looks private.",
    ));
    match &seen.connections {
        None => card.push(Node::row(vec![
            Node::badge("could not read", Status::Warning),
            Node::body("The machine's addresses could not be read, so wickd allows only loopback."),
        ])),
        Some(connections) => {
            let columns = vec![
                ColumnName::new("address", "IP address"),
                ColumnName::new("on", "interface"),
                ColumnName::new("may the admin pages answer here?", "listen rule (A7)"),
            ];
            let rows = connections
                .addresses
                .iter()
                .map(|(ip, interface)| {
                    let (badge, why) = match listen_rule(*ip, &seen.home, Some(connections)) {
                        Ok(why) => (Node::badge("yes", Status::Ok), why),
                        Err(why) => (Node::badge("no", Status::Neutral), why),
                    };
                    let uplink = if connections.uplinks.contains(interface) { " (uplink)" } else { "" };
                    vec![Node::code(ip.to_string()), Node::body(format!("{interface}{uplink}")), Node::row(vec![badge, Node::muted(why)])]
                })
                .collect();
            card.push(Node::Table { columns, rows });
        }
    }
    card.push(Node::muted(format!(
        "Home interfaces: {} (home_interfaces in wickd.json). Listen addresses in wickd.json: {}.",
        seen.home.join(", "),
        if seen.listen.is_empty() { "none (127.0.0.1:8088, or --listen)".to_string() } else { seen.listen.join(", ") }
    )));
    card.push(Node::anchor("remote"));
    let tailscale = seen.connections.as_ref().is_some_and(|c| c.addresses.iter().any(|(_, i)| i == TAILSCALE_INTERFACE));
    card.push(Node::body(if tailscale {
        "From outside the home: through Tailscale (tailscale0 is up here). Its tunnel is encrypted and knows each peer, so the admin pages need no listener on the uplink."
    } else {
        "From outside the home: through a private tunnel (Tailscale or WireGuard, the tunnel job), never a listener on the uplink."
    }));
    card.push(Node::muted(format!("Read from: {}.", seen.source)));
    for note in &seen.notes {
        card.push(Node::row(vec![Node::badge("could not read", Status::Warning), Node::body(note.clone())]));
    }
    Node::card(card)
}

fn ssh_card(seen: &Seen) -> Node<Action> {
    let mut card = vec![Node::anchor("ssh"), Node::heading("SSH (the owner's shell)")];
    let ssh: Vec<&Socket> = seen.listeners.iter().filter(|l| l.protocol == "tcp" && l.local_port == SSH_PORT).collect();
    if ssh.is_empty() {
        card.push(Node::body("Nothing listens on port 22: SSH is off, or on another port."));
        return Node::card(card);
    }
    let places: Vec<String> = ssh.iter().map(|l| l.shown()).collect();
    card.push(Node::body(format!("SSH listens on: {}.", places.join("; "))));
    let uplinks = seen.connections.as_ref().map(|c| c.uplinks.clone()).unwrap_or_default();
    if ssh.iter().any(|l| ss::everywhere(l)) && !uplinks.is_empty() {
        card.push(Node::row(vec![
            Node::badge("reachable from the uplink", Status::Warning),
            Node::body(format!(
                "It answers on every address, so also on the uplink ({}). Anyone on that network can try passwords on it.",
                uplinks.join(", ")
            )),
        ]));
    }
    card.push(Node::body(
        "Keeping SSH off the uplink is the gatekeeper's work: its table drops new connections to the admin doors that arrive from the uplink. This page only shows where SSH answers; it changes nothing.",
    ));
    card.push(Node::link("Open the gatekeeper", Action::open("gatekeeper")));
    Node::card(card)
}

fn listeners_card(s: &Settings, seen: &Seen) -> Node<Action> {
    let most = usize::try_from(s.tuning.get(&MOST_LISTENERS)).unwrap_or(0);
    let mut card = vec![Node::heading(format!("What listens on this machine now ({})", seen.listeners.len()))];
    let columns = vec![
        ColumnName::new("kind", "protocol"),
        ColumnName::new("where", "local address"),
        ColumnName::new("program", "process"),
        ColumnName::new("from every network?", "wildcard bind"),
    ];
    let rows = seen
        .listeners
        .iter()
        .take(most)
        .map(|l| {
            let everywhere = if ss::everywhere(l) { Node::badge("yes", Status::Warning) } else { Node::muted("no") };
            vec![
                Node::body(l.protocol.clone()),
                Node::code(l.shown()),
                Node::body(l.programs.first().cloned().unwrap_or_else(|| "(another user's)".into())),
                everywhere,
            ]
        })
        .collect();
    card.push(Node::Table { columns, rows });
    if seen.listeners.len() > most {
        card.push(Node::muted(format!("{} more are not listed (\"Most listening programs listed\").", seen.listeners.len() - most)));
    }
    card.push(Node::muted("A program listening on every address answers on the uplink too, unless the firewall stops it."));
    Node::card(card)
}

fn https_card(_seen: &Seen) -> Node<Action> {
    Node::card(vec![
        Node::anchor("https"),
        Node::heading("HTTPS"),
        Node::body(
            "Not built yet (architecture O8). The admin pages are plain HTTP on private addresses only; over Tailscale the path is already encrypted (A25). On the home Wi-Fi, its WPA2/WPA3 encryption protects the radio part.",
        ),
    ])
}

/// What the server knows about wickd's own login, for the owner's cards.
/// No hash, no token and no session id is ever in here.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Account {
    pub password_set: bool,
    pub tokens: Vec<TokenRow>,
    pub sessions: Vec<SessionRow>,
    /// The newest login lines from the journal.
    pub logins: Vec<String>,
    /// Where wickd listens now, and why the rule allowed it.
    pub listening: Vec<(String, String)>,
    /// How long a login counts as "just now" before a high-impact Apply.
    pub fresh_minutes: u64,
    /// Development mode: no login at all.
    pub dev: bool,
}

/// One MCP token, as the page lists it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TokenRow {
    pub name: String,
    /// The token's first characters (not secret), to tell tokens apart.
    pub id: String,
    pub scope: String,
    pub created: String,
}

/// One login, as the page lists it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SessionRow {
    pub from: String,
    pub started_minutes_ago: u64,
    pub idle_minutes: u64,
    /// The browser looking at the page.
    pub this_one: bool,
    /// Logged in (or confirmed the password) within the fresh window.
    pub fresh: bool,
}

/// The owner's cards: password, tokens, logins. Drawn here, from facts the
/// server hands in, so the whole page reads like every other job's.
pub fn account_page(account: &Account) -> Node<Action> {
    let mut password = vec![Node::anchor("password"), Node::heading("Admin password")];
    if account.dev {
        password.push(Node::row(vec![
            Node::badge("development mode", Status::Warning),
            Node::body("There is no login in development mode, so these forms change nothing."),
        ]));
    }
    password.push(Node::body(if account.password_set {
        "A password is set. Changing it needs the current one; every other login ends."
    } else {
        "No password is set, so nobody can log in. Set one on the router with: wickd password"
    }));
    password.push(Node::Form {
        on_submit: Action::Admin { act: "password".into() },
        fields: vec![
            Field::new(
                "current",
                "Current password",
                "re-authentication (C-12, F-02)",
                "The password you log in with now.",
                FieldKind::Secret { max_len: 256 },
                "",
            ),
            Field::new(
                "new",
                "New password",
                "admin password (NIST SP 800-63B)",
                "At least 15 characters; a few unrelated words make a good one.",
                FieldKind::Secret { max_len: 256 },
                "",
            ),
            Field::new(
                "again",
                "New password again",
                "confirmation",
                "The same new password, to catch a typo.",
                FieldKind::Secret { max_len: 256 },
                "",
            ),
        ],
        submit: "Change the password".into(),
    });
    password.push(Node::anchor("sessions"));
    password.push(Node::muted(format!(
        "Before a high-impact change runs from a page, wickd asks for the password again unless you logged in within {} minutes (reauth_window_minutes in wickd.json).",
        account.fresh_minutes
    )));
    let listening = account.listening.iter().map(|(at, why)| vec![Node::code(at.clone()), Node::muted(why.clone())]).collect();
    password.push(Node::Table {
        columns: vec![ColumnName::new("wickd listens on", "bound address"), ColumnName::new("allowed as", "listen rule")],
        rows: listening,
    });

    let mut tokens = vec![Node::anchor("tokens"), Node::heading(format!("Agent tokens (MCP) ({})", account.tokens.len()))];
    if account.tokens.is_empty() {
        tokens.push(Node::muted("No tokens: no agent can use this router."));
    } else {
        let rows = account
            .tokens
            .iter()
            .map(|t| {
                vec![Node::body(t.name.clone()), Node::code(t.id.clone()), Node::body(t.scope.clone()), Node::muted(t.created.clone())]
            })
            .collect();
        let columns = vec![
            ColumnName::new("name", "token name"),
            ColumnName::new("starts with", "token id"),
            ColumnName::new("may", "scope"),
            ColumnName::new("made", "created (UTC)"),
        ];
        tokens.push(Node::Table { columns, rows });
        let names = account.tokens.iter().map(|t| Choice::new(&t.name, &t.name)).collect();
        tokens.push(Node::Form {
            on_submit: Action::Admin { act: "revoke".into() },
            fields: vec![Field::new(
                "token",
                "Token to revoke",
                "revocation (D-03)",
                "That agent can do nothing more from the next request on.",
                FieldKind::Choice { options: names },
                "",
            )],
            submit: "Revoke".into(),
        });
    }
    let scopes = vec![
        Choice::new("read", "read: look only"),
        Choice::new("plan", "plan: look and propose"),
        Choice::new("apply", "apply: also apply low-impact plans, keep and undo its own"),
    ];
    tokens.push(Node::Form {
        on_submit: Action::Admin { act: "token".into() },
        fields: vec![
            Field::new(
                "name",
                "Token name",
                "token label",
                "A name to know it by, like the agent's: small letters, digits and -.",
                FieldKind::Text { max_len: TOKEN_NAME_MOST },
                "",
            ),
            Field::new(
                "scope",
                "What it may do",
                "scope",
                "Least power first: read looks only. High-impact plans always wait for you, whatever the scope.",
                FieldKind::Choice { options: scopes },
                "read",
            ),
            Field::new(
                "password",
                "Your password",
                "re-authentication (C-12)",
                "Making a token is a high-impact change, so the password is asked again.",
                FieldKind::Secret { max_len: 256 },
                "",
            ),
        ],
        submit: "Make a token (shown once)".into(),
    });

    let mut logins = vec![Node::heading(format!("Logins now ({})", account.sessions.len()))];
    let rows = account
        .sessions
        .iter()
        .map(|s| {
            let who = if s.this_one { format!("{} (this browser)", s.from) } else { s.from.clone() };
            let fresh = if s.fresh { Node::badge("just now", Status::Ok) } else { Node::muted("asks again before high impact") };
            vec![
                Node::body(who),
                Node::muted(format!("{} min ago", s.started_minutes_ago)),
                Node::muted(format!("{} min", s.idle_minutes)),
                fresh,
            ]
        })
        .collect();
    let columns = vec![
        ColumnName::new("from", "source address"),
        ColumnName::new("logged in", "session start"),
        ColumnName::new("idle for", "last request"),
        ColumnName::new("password", "re-authentication"),
    ];
    logins.push(Node::Table { columns, rows });
    logins.push(Node::button("Sign out everywhere (this browser too)", Action::Admin { act: "sign-out-everywhere".into() }, false));
    logins.push(Node::heading("Recent logins and wrong passwords"));
    if account.logins.is_empty() {
        logins.push(Node::muted("None in the journal's newest lines."));
    } else {
        logins.push(Node::code(account.logins.join("\n")));
    }
    logins.push(Node::anchor("users"));
    logins.push(Node::muted("One owner account; read-only users and roles are later."));
    Node::column(vec![Node::card(password), Node::card(tokens), Node::card(logins)])
}

/// The concept: this job with its way.
pub fn concept() -> crate::concept::Concept {
    crate::concept::Concept::new(AdminAccess).way(wickd::Wickd).build()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ip(text: &str) -> IpAddr {
        text.parse().unwrap_or(IpAddr::from([0, 0, 0, 0]))
    }

    fn board() -> Connections {
        Connections {
            addresses: vec![
                (ip("127.0.0.1"), "lo".into()),
                (ip("10.77.0.1"), "br-wick".into()),
                (ip("192.168.10.212"), "wlx020000000a90".into()),
                (ip("100.64.0.10"), "tailscale0".into()),
                (ip("172.17.0.1"), "docker0".into()),
            ],
            uplinks: vec!["wlx020000000a90".into()],
        }
    }

    fn home() -> Vec<String> {
        vec![DEFAULT_HOME.to_string()]
    }

    #[test]
    fn the_home_bridge_tailscale_and_loopback_may_answer() {
        for ok in ["127.0.0.1", "10.77.0.1", "100.64.0.10", "::1"] {
            assert!(listen_rule(ip(ok), &home(), Some(&board())).is_ok(), "{ok}");
        }
    }

    #[test]
    fn the_uplink_never_answers_even_with_a_private_address() {
        let why = listen_rule(ip("192.168.10.212"), &home(), Some(&board())).err().unwrap_or_default();
        assert!(why.contains("uplink") && why.contains("wlx020000000a90"));
    }

    #[test]
    fn a_container_bridge_and_unknown_addresses_are_refused() {
        assert!(listen_rule(ip("172.17.0.1"), &home(), Some(&board())).is_err_and(|e| e.contains("docker0")));
        assert!(listen_rule(ip("10.99.0.1"), &home(), Some(&board())).is_err_and(|e| e.contains("not an address of this machine")));
        assert!(listen_rule(ip("8.8.8.8"), &home(), Some(&board())).is_err());
    }

    #[test]
    fn without_the_address_list_only_loopback_may_answer() {
        assert!(listen_rule(ip("127.0.0.1"), &home(), None).is_ok());
        assert!(listen_rule(ip("10.77.0.1"), &home(), None).is_err_and(|e| e.contains("cannot tell")));
    }

    #[test]
    fn the_owners_cards_show_names_and_never_a_secret() {
        let account = Account {
            password_set: true,
            tokens: vec![TokenRow {
                name: "desk-agent".into(),
                id: "3fa9c2d1".into(),
                scope: "plan".into(),
                created: "2026-12-01T00:35:58Z".into(),
            }],
            sessions: vec![SessionRow { from: "10.77.0.2".into(), started_minutes_ago: 3, idle_minutes: 0, this_one: true, fresh: true }],
            logins: vec!["2026-12-01T00:30:00Z - the owner logged in from 10.77.0.2".into()],
            listening: vec![("10.77.0.1:8088".into(), "the home network (br-wick)".into())],
            fresh_minutes: 5,
            dev: false,
        };
        let page = account_page(&account);
        let text = page.labels().join("\n");
        assert!(text.contains("desk-agent") && text.contains("3fa9c2d1") && text.contains("10.77.0.2 (this browser)"));
        assert!(text.contains("Current password") && text.contains("Token to revoke"));
        let Node::Column { children, .. } = &page else { panic!("a column") };
        let secret_values: Vec<&Field> = children
            .iter()
            .flat_map(|card| match card {
                Node::Card { children } => children.iter().collect::<Vec<_>>(),
                _ => Vec::new(),
            })
            .flat_map(|n| match n {
                Node::Form { fields, .. } => fields.iter().filter(|f| f.is_secret()).collect::<Vec<_>>(),
                _ => Vec::new(),
            })
            .collect();
        assert_eq!(secret_values.len(), 4);
        assert!(secret_values.iter().all(|f| f.value.is_empty()), "a password field is never filled in");
    }

    #[test]
    fn with_no_tokens_there_is_nothing_to_revoke() {
        let text = account_page(&Account::default()).labels().join("\n");
        assert!(text.contains("no agent can use this router") && !text.contains("Token to revoke"));
        assert!(text.contains("wickd password"));
    }
}
