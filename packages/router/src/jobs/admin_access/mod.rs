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
//! default roads (`ip -j addr`, `ip -j -4/-6 route`), wickd's own
//! settings file for `listen`, `home_interfaces` and `tls` only (its
//! password and token hashes are never shown or kept), and SSH's files
//! (`sshd_config` to see it is installed, wick's drop-in and key file,
//! `/etc/passwd` for the account names). **What Apply does**: only SSH's
//! login rules, when the owner lets wick keep them (parity.md 3.3 row 100): it writes the
//! owner's public keys to `/etc/ssh/wick-keys/<account>` and a drop-in,
//! `/etc/ssh/sshd_config.d/01-wick.conf`, that may switch password logins
//! off; checks them with `sshd -t`; and makes SSH read them again. Undo puts
//! both files back and makes SSH read them again. It is high impact, and a
//! plan that turns passwords off with no key in the list is refused (the
//! lock-out check). Blocking SSH from the uplink is the gatekeeper job's
//! work (the firewall); this page shows it.

pub mod wickd;

use std::net::IpAddr;

use serde::{Deserialize, Serialize};
use wick_core::{Action, Changes, Choice, ColumnName, Field, FieldKind, Job, Metric, Node, Parameter, Problem, Reading, Status, Tuning};

use crate::address_plan;
use crate::net::Cidr;
use crate::programs::ss::SSH_PORT;
use crate::programs::ss::{self, Socket};
use crate::programs::sshd::{SshKey, UserName};

pub const ABOUT: wick_core::About = wick_core::About {
    id: "admin-access",
    title: "Admin access",
    expert: "admin login, listen addresses, HTTPS, re-authentication, SSH server and keys, MCP tokens",
    summary: "Only the owner may change the router: a strong password, and a page that answers only at home.",
    parameters: &[MOST_LISTENERS],
    guide: if cfg!(feature = "guides") { include_str!("../../../../../docs/manual/admin-access.md") } else { "" },
    source: file!(),
    wickd: wick_core::FromWickd { card: Some(wick_core::WickdCard::Logins), ..wick_core::FromWickd::NOTHING },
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

/// The home network's interface when `wickd.json` names none.
pub const DEFAULT_HOME: &str = crate::networks::MAIN.bridge;

/// How many characters of a token name the forms take.
pub const TOKEN_NAME_MOST: usize = 32;

pub struct AdminAccess;

/// SSH's login rules and a parameter. The password, the tokens and the
/// logins are wickd's own (see the file header), not settings of this job.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Settings {
    #[serde(default)]
    pub ssh: Ssh,
    #[serde(default)]
    pub tuning: Tuning,
}

/// SSH's login rules, when wick keeps them (parity.md 3.3 row 100).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Ssh {
    /// wick keeps SSH's drop-in and key file. Off: wick writes nothing for
    /// SSH, and removes its two files if they are there.
    pub kept: bool,
    /// The account the keys log in as.
    pub user: Option<UserName>,
    /// Passwords may log in (Ubuntu's own default).
    pub passwords: bool,
    /// The public keys that may log in as `user`.
    pub keys: Vec<SshKey>,
}

impl Default for Ssh {
    /// Nothing kept, and passwords on, as Ubuntu ships SSH.
    fn default() -> Ssh {
        Ssh { kept: false, user: None, passwords: true, keys: Vec::new() }
    }
}

/// SSH on the machine, as wick's files show it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SshSeen {
    /// openssh-server is installed (`/etc/ssh/sshd_config` is there).
    /// `None`: could not tell.
    pub installed: Option<bool>,
    /// wick's drop-in, as it is now (`None`: not there).
    pub drop_in: Option<String>,
    /// wick's key file for the drop-in's account, as it is now.
    pub keys_file: Option<String>,
    /// The accounts on the machine (`None`: could not read).
    pub accounts: Option<Vec<String>>,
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
    /// The socket list was read: only then is "nothing listens" a fact.
    pub listeners_read: bool,
    /// `home_interfaces` from wickd.json (or the default).
    pub home: Vec<String>,
    /// `listen` from wickd.json, as written there.
    pub listen: Vec<String>,
    /// `tls` from wickd.json: `auto` (or not written), `off`, `on`.
    pub tls: Option<String>,
    pub ssh: SshSeen,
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
        let on_off = |on: bool| if on { "on" } else { "off" };
        let mut fields = vec![
            Field::new(
                "ssh_kept",
                "Let wick keep SSH's login rules",
                "sshd_config.d drop-in and AuthorizedKeysFile (sshd_config(5))",
                "On: wick writes the key list below for SSH and may switch password logins off. Off: wick leaves SSH as Ubuntu set it up (and removes its two files if they are there).",
                FieldKind::Toggle,
                on_off(s.ssh.kept),
            ),
            Field::new(
                "ssh_user",
                "SSH account",
                "the login name the keys are for (%u)",
                "The account you log in to the router's shell with, like ubuntu. Not root: log in as yourself and use sudo.",
                FieldKind::Text { max_len: crate::programs::sshd::USER_NAME_MOST },
                s.ssh.user.as_ref().map(UserName::to_string).unwrap_or_default(),
            ),
            Field::new(
                "ssh_keys",
                "SSH keys",
                "authorized_keys lines, without options (sshd(8))",
                "One public key a line: the whole line of a .pub file from your computer, like ssh-ed25519 AAAA... you@laptop. Never the private key.",
                FieldKind::Lines { example: "ssh-ed25519 AAAAC3NzaC1lZDI1NTE5AAAA... you@laptop".into(), max_lines: MOST_KEYS },
                s.ssh.keys.iter().map(SshKey::to_string).collect::<Vec<_>>().join("\n"),
            )
            // A login credential: a change waits for the owner even while
            // wick keeps no SSH rules yet and plans no step (round-4 SEC-3).
            .advanced(),
            Field::new(
                "ssh_passwords",
                "SSH password login",
                "PasswordAuthentication, KbdInteractiveAuthentication",
                "Off: only the keys above may log in, so guessing a password is useless. It can only be turned off while a key is in the list.",
                FieldKind::Toggle,
                on_off(s.ssh.passwords),
            )
            .advanced(),
        ];
        fields.extend(s.tuning.fields(ABOUT.parameters));
        fields
    }

    fn take(&self, s: &mut Settings, changes: &Changes) -> Vec<Problem> {
        let mut problems = Vec::new();
        if let Some(on) = changes.get("ssh_kept") {
            s.ssh.kept = on == "on";
        }
        if let Some(on) = changes.get("ssh_passwords") {
            s.ssh.passwords = on == "on";
        }
        match changes.get("ssh_user").map(str::trim) {
            None => {}
            Some("") => s.ssh.user = None,
            Some(text) => match UserName::parse(text) {
                Ok(user) => s.ssh.user = Some(user),
                Err(why) => problems.push(Problem::about("ssh_user", why)),
            },
        }
        match changes.lines("ssh_keys", SshKey::parse) {
            None => {}
            Some(Ok(keys)) => s.ssh.keys = keys,
            Some(Err(mut bad)) => problems.append(&mut bad),
        }
        s.tuning.apply(changes, ABOUT.parameters);
        problems
    }

    fn check(&self, s: &Settings, seen: &Seen) -> Vec<Problem> {
        check_ssh(&s.ssh, &seen.ssh)
    }

    fn check_file(&self, s: &Settings) -> Vec<Problem> {
        s.tuning.check(ABOUT.parameters)
    }

    fn metrics(&self, _settings: &Settings, seen: &Seen) -> Vec<Metric> {
        metrics(seen)
    }
}

/// The numbers admin access measures now: the doors the router listens on,
/// how many of them the uplink side can reach, whether the remote shell is
/// installed, and how the pages are served. A list that could not be read
/// is not known.
fn metrics(seen: &Seen) -> Vec<Metric> {
    let count = |n: usize| Reading::Count(u64::try_from(n).unwrap_or(u64::MAX));
    let no_sockets = || Reading::Unknown("the socket list could not be read".into());
    let listening = if seen.listeners_read { count(seen.listeners.len()) } else { no_sockets() };
    let on_uplink = match (&seen.connections, seen.listeners_read) {
        (_, false) => no_sockets(),
        (None, true) => Reading::Unknown("the router's addresses could not be read".into()),
        (Some(connections), true) => {
            let uplink_addresses: Vec<IpAddr> =
                connections.addresses.iter().filter(|(_, i)| connections.uplinks.contains(i)).map(|(a, _)| *a).collect();
            let reachable = |s: &&Socket| {
                let tied_elsewhere = s.interface.as_ref().is_some_and(|i| !connections.uplinks.contains(i));
                !tied_elsewhere && (s.local.is_unspecified() || uplink_addresses.contains(&s.local))
            };
            count(seen.listeners.iter().filter(reachable).count())
        }
    };
    let ssh = match seen.ssh.installed {
        Some(true) if seen.ssh.drop_in.is_some() => Reading::State { words: "installed, wick's rules in place".into(), good: Some(true) },
        Some(true) => Reading::State { words: "installed".into(), good: None },
        Some(false) => Reading::State { words: "not installed".into(), good: None },
        None => Reading::Unknown("whether openssh-server is installed could not be told".into()),
    };
    let tls = Reading::State { words: seen.tls.clone().unwrap_or_else(|| "auto".into()), good: None };
    vec![
        Metric::new("doors_listening", "Doors the router listens on", "listening sockets", listening),
        Metric::new(
            "doors_on_uplink_side",
            "Of them, reachable from the uplink side",
            "sockets on any address or a WAN address",
            on_uplink,
        ),
        Metric::new("remote_shell", "Remote shell", "openssh-server", ssh),
        Metric::new("pages_over_https", "Pages over HTTPS", "wickd.json tls (auto, on, off)", tls),
    ]
}

/// The most keys the list takes.
pub const MOST_KEYS: usize = 32;

/// Why SSH's rules cannot be kept as asked. The lock-out check: password
/// logins may be switched off only while the list holds a key, so the owner
/// keeps a way into the shell (and the keep window puts the old rules back
/// if that key does not work).
pub fn check_ssh(ssh: &Ssh, seen: &SshSeen) -> Vec<Problem> {
    let mut problems = Vec::new();
    if !ssh.kept {
        return problems;
    }
    if seen.installed == Some(false) {
        problems.push(Problem::about(
            "ssh_kept",
            "SSH's server is not installed here (apt install openssh-server), so there are no login rules to keep.",
        ));
    }
    match (&ssh.user, &seen.accounts) {
        (None, _) => problems.push(Problem::about("ssh_user", "Name the account the keys log in as.")),
        (Some(user), Some(accounts)) if !accounts.iter().any(|a| a == &user.to_string()) => {
            problems.push(Problem::about("ssh_user", format!("There is no account called {user} on the router.")))
        }
        _ => {}
    }
    if !ssh.passwords && ssh.keys.is_empty() {
        problems.push(Problem::about(
            "ssh_passwords",
            "Password login can be switched off only while at least one key is in the list; otherwise nobody could log in over SSH. Add your key first (the line from ~/.ssh/id_ed25519.pub on your computer).",
        ));
    }
    problems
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
    let home_kind = address_plan::is_private_v4(ip);
    let tailscale_kind = address_plan::is_shared_v4(ip);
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
    Node::column(vec![listen_card(seen), https_card(seen), ssh_card(s, seen), listeners_card(s, seen)])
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

fn ssh_card(s: &Settings, seen: &Seen) -> Node<Action> {
    let mut card = vec![Node::anchor("ssh"), Node::heading("SSH (the owner's shell)")];
    card.push(ssh_rules(&s.ssh, &seen.ssh));
    let ssh: Vec<&Socket> = seen.listeners.iter().filter(|l| l.protocol == "tcp" && l.local_port == SSH_PORT).collect();
    if ssh.is_empty() {
        card.push(Node::body("Nothing listens on port 22: SSH is off, or on another port."));
        return Node::card(card);
    }
    // IPv4 and IPv6 sockets on "every address" read the same: say each
    // place once (round-3 UI3-13).
    let mut places: Vec<String> = ssh.iter().map(|l| l.shown()).collect();
    places.sort();
    places.dedup();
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

/// SSH's login rules now: who may log in, and how.
fn ssh_rules(want: &Ssh, seen: &SshSeen) -> Node<Action> {
    let now = seen.drop_in.as_deref().and_then(crate::programs::sshd::parse_drop_in);
    let (badge, says) = match (&now, seen.installed) {
        (_, Some(false)) => (Node::badge("not installed", Status::Neutral), "SSH's server is not installed.".to_string()),
        (None, _) => (
            Node::badge("Ubuntu's rules", Status::Neutral),
            "wick keeps no SSH rules: SSH logs in as Ubuntu set it up (usually passwords and the keys in each home folder).".to_string(),
        ),
        (Some(rules), _) => {
            let keys = seen.keys_file.as_deref().map(crate::programs::sshd::parse_keys).unwrap_or_default();
            let how = if rules.passwords { "keys or a password" } else { "keys only, no passwords" };
            let status = if rules.passwords { Status::Neutral } else { Status::Ok };
            (Node::badge(how, status), format!("wick keeps SSH's rules: {} key(s) may log in as {}.", keys.len(), rules.user))
        }
    };
    let mut rows = vec![Node::row(vec![badge, Node::body(says)])];
    if want.kept {
        for key in &want.keys {
            rows.push(Node::code(key.short()));
        }
    }
    Node::column(rows)
}

fn https_card(seen: &Seen) -> Node<Action> {
    let off = seen.tls.as_deref() == Some("off");
    let state = if off {
        Node::row(vec![
            Node::badge("off", Status::Warning),
            Node::body("\"tls\": \"off\" in wickd.json: the owner's choice. The password crosses the home network in clear on any listener that is not loopback."),
        ])
    } else {
        Node::row(vec![
            Node::badge("on", Status::Ok),
            Node::body("Every listener that is not loopback speaks HTTPS only (Tailscale's too, A25), with HTTPS-only (HSTS) and a Secure session cookie."),
        ])
    };
    Node::card(vec![
        Node::anchor("https"),
        Node::heading("HTTPS"),
        state,
        Node::body(
            "The certificate is yours when wickd.json names tls_certificate and tls_key (for example from tailscale cert); otherwise wickd made a P-256 one for itself at its first start, kept in /var/lib/wick/tls/. The browser warns once about a certificate it does not know: compare the SHA-256 fingerprint it shows with the one wickd printed at start and wrote in its journal (the System page lists the journal).",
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

/// The fields that make an agent's token: its name, its scope, whether it
/// may see who is at home (A99, D-10), and the owner's password again.
fn make_token_fields() -> Vec<Field> {
    let scopes = vec![
        Choice::new("read", "read: look only"),
        Choice::new("plan", "plan: look and propose"),
        Choice::new("apply", "apply: also apply low-impact plans, keep and undo its own"),
    ];
    vec![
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
            "people",
            "May see who is at home",
            "people_tokens (A99, D-10)",
            "The device list and each device's usage: names, addresses and how much each used. Off: the agent never sees Devices or Usage.",
            FieldKind::Toggle,
            "off",
        ),
        Field::new(
            "password",
            "Your password",
            "re-authentication: the password again before a high-impact change",
            "Making a token is a high-impact change, so the password is asked again.",
            FieldKind::Secret { max_len: 256 },
            "",
        )
        .current_password(),
    ]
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
                "re-authentication: the current password before it is changed",
                "The password you log in with now.",
                FieldKind::Secret { max_len: 256 },
                "",
            )
            .current_password(),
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
        "Before a high-impact change runs from a page, wickd asks for the password again unless you logged in within {0} minutes (to change it, set \"tuning\": {{\"reauth_window_minutes\": {0}}} in wickd.json).",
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
    tokens.push(Node::Form {
        on_submit: Action::Admin { act: "token".into() },
        fields: make_token_fields(),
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
    logins.push(Node::muted(
        "One owner. Agents get their own named tokens, each with a scope (read, plan, apply). More people with their own login and role (a read-only viewer, say) are designed, not built: see \"More than one admin\" in the guide.",
    ));
    Node::column(vec![Node::card(password), Node::card(tokens), Node::card(logins)])
}

/// The concept: this job with its way.
pub fn concept() -> crate::concept::Concept {
    crate::concept::Concept::new(AdminAccess).way(wickd::Wickd).build()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn its_numbers_come_from_the_recorded_board() {
        let on_board = crate::simulated::test_board::on_the_board(concept());
        assert!(matches!(on_board("doors_listening"), Some(Reading::Count(n)) if n >= 1), "{:?}", on_board("doors_listening"));
        assert!(matches!(on_board("doors_on_uplink_side"), Some(Reading::Count(_))), "{:?}", on_board("doors_on_uplink_side"));
    }

    /// LN-5: sshd listens on the recorded board (`ss`), so the lab does
    /// not say its server is not installed.
    #[test]
    fn on_the_recorded_board_the_ssh_server_is_installed() {
        let on_board = crate::simulated::test_board::on_the_board(concept());
        assert!(
            matches!(on_board("remote_shell"), Some(Reading::State { words, .. }) if words == "installed"),
            "{:?}",
            on_board("remote_shell")
        );
    }

    #[test]
    fn sockets_nobody_could_read_are_not_known() {
        let metrics = metrics(&Seen::default());
        assert!(metrics[..2].iter().all(|m| matches!(m.reading, Reading::Unknown(_))));
    }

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
