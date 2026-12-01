//! The name lookup job: turns names like example.com into addresses.
//!
//! In plain words: people remember names, computers need numbers. When a
//! phone at home wants example.com, it asks the router "what is the number
//! for this name?". The router asks the internet's phone book once,
//! remembers the answer for a while (so the next device gets it at once),
//! and answers for home names itself (`printer.home.arpa`). It also refuses
//! a trick: a stranger's name that suddenly points at a device inside the
//! home (DNS rebinding), which a web page could use to talk to the router or
//! the printer.
//!
//! Expert terms: a caching DNS forwarder (RFC 1034/1035; terms from RFC
//! 9499) for the home network, with local names under the special-use
//! domain `home.arpa` (RFC 8375) that are never sent upstream, reverse
//! lookups of private ranges answered locally (RFC 6303), DNS rebinding
//! protection (dnsmasq `stop-dns-rebind`), and either plain DNS to chosen
//! servers or DNS over TLS (RFC 7858, usage profiles RFC 8310) through
//! systemd-resolved.
//!
//! This file is the **job**: settings, form, checks and page. Two ways do
//! it, both through NetworkManager's dnsmasq, which answers the home network
//! on the board (10.77.0.1:53, `br-wick` only, never the uplink):
//!
//! - [`upstream`]: dnsmasq passes questions to the servers you choose (plain
//!   DNS), or, with none chosen, to the router's own resolver (the uplink's
//!   servers).
//! - [`resolved_dot`]: dnsmasq passes questions to systemd-resolved, which
//!   asks the servers you choose over TLS, so nobody on the way (the hotel,
//!   the provider) can read or change them.
//!
//! What both ways write (see "What both ways tell dnsmasq" below):
//!
//! - local names: one file in wick's shared hosts folder,
//!   `/etc/wick/dnsmasq/hosts.d/name-lookup`, which dnsmasq re-reads by
//!   itself (nobody drops, but rated high: a name pointed elsewhere sends
//!   everyone at home there, so an agent's change waits for the owner); a
//!   name the owner uses for the router's own pages (wickd's published
//!   `hostnames`, [`crate::net::ADMIN_NAMES_FILE`]) is refused;
//! - everything else (servers, rebinding protection, cache size, the local
//!   domain): `/etc/NetworkManager/dnsmasq-shared.d/wick-name-lookup.conf`,
//!   read only when dnsmasq starts, so changing it restarts the home network
//!   (high impact). The file is checked with `dnsmasq --test` first.
//!
//! What is never written: an `interface=`, `listen-address=` or `port=`
//! line. Where dnsmasq answers stays NetworkManager's choice (the home
//! bridge only), so the router never answers name questions from the
//! internet (docs/standard.md A-08).

pub mod dnsmasq_common;
pub mod resolved_dot;
pub mod upstream;

use std::net::IpAddr;

use serde::{Deserialize, Serialize};
use wick_core::{Action, Changes, ColumnName, Field, FieldKind, Job, Node, Parameter, Problem, Status, Tuning};

use crate::net::{DomainName, HostName};
use crate::programs::dnsmasq;

pub const ABOUT: wick_core::About = wick_core::About {
    id: "name-lookup",
    title: "Name lookup",
    expert: "DNS forwarder and cache (dnsmasq): upstream servers, local names (home.arpa, RFC 8375), rebinding protection, DNS over TLS (RFC 7858)",
    summary: "Turns names like example.com into addresses, and remembers answers.",
    parameters: &[NAMES_REMEMBERED, MOST_SERVERS, MOST_LOCAL_NAMES, MOST_EXCEPTIONS],
    guide: include_str!("../../../../../docs/manual/name-lookup.md"),
    source: file!(),
    wickd: wick_core::FromWickd::NOTHING,
};

pub const NAMES_REMEMBERED: Parameter = Parameter {
    key: "names_remembered",
    label: "Names remembered",
    help: "How many answers the router keeps, so the next device asking gets them at once. 0 remembers nothing. dnsmasq's own default is 150 and its hard limit 10000.",
    unit: "names",
    default: 150,
    min: 0,
    max: 10_000,
};

pub const MOST_SERVERS: Parameter = Parameter {
    key: "most_servers",
    label: "Most servers",
    help: "How many name servers the server list may hold.",
    unit: "servers",
    default: 4,
    min: 1,
    max: 16,
};

pub const MOST_LOCAL_NAMES: Parameter = Parameter {
    key: "most_local_names",
    label: "Most local names",
    help: "How many local names the list may hold.",
    unit: "names",
    default: 256,
    min: 1,
    max: 4_096,
};

pub const MOST_EXCEPTIONS: Parameter = Parameter {
    key: "most_rebinding_exceptions",
    label: "Most rebinding exceptions",
    help: "How many domains may be let through the rebinding protection.",
    unit: "domains",
    default: 32,
    min: 1,
    max: 1_024,
};

/// The local domain when the settings name none: `home.arpa`, the
/// special-use domain for home networks (RFC 8375). Named once, beside
/// dnsmasq, because hosting reads it too (`programs::dnsmasq`).
pub const HOME_ARPA: &str = dnsmasq::HOME_ARPA;

/// Domains a local domain may be, or sit under: `home.arpa` (RFC 8375) and
/// `internal` (ICANN reserved it for private use in 2024). Any other name
/// could belong to someone on the internet, and answering for it at home
/// would hide their real one.
const PRIVATE_DOMAINS: &[&str] = &[HOME_ARPA, "internal"];

/// The file in wick's shared hosts folder that holds this job's local
/// names; hosting reads it too, so it is named beside dnsmasq.
pub const HOSTS_FILE: &str = dnsmasq::NAME_LOOKUP_HOSTS;
/// This job's dnsmasq drop-in, read when the home network starts.
pub const DROP_IN: &str = dnsmasq::NAME_LOOKUP_DROP_IN;
/// Where the drop-in is checked (`dnsmasq --test`) before it goes live.
pub const CHECK_COPY: &str = "/var/lib/wick-name-lookup/check.conf";

/// The longest line of the servers list: an IPv6 address and a name.
const SERVER_LINE_MOST: usize = 45 + 1 + crate::net::NAME_MOST;

pub struct NameLookup;

/// What the owner wants. Stored as `name-lookup.json`. Every value that
/// reaches a file is a checked type.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Settings {
    /// The servers to ask. Empty: the uplink's own (through the router's
    /// resolver).
    pub servers: Vec<Server>,
    /// `None`: `home.arpa`.
    pub local_domain: Option<DomainName>,
    pub local_names: Vec<LocalName>,
    /// Drop answers that point public names at private addresses.
    pub rebinding_protection: bool,
    /// Domains whose answers may point at private addresses (a company VPN,
    /// Tailscale's `ts.net`).
    pub rebinding_exceptions: Vec<DomainName>,
    #[serde(default)]
    pub tuning: Tuning,
}

/// One name server: its address and, for DNS over TLS, the name its
/// certificate carries (`9.9.9.9 dns.quad9.net`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Server {
    pub address: IpAddr,
    pub name: Option<DomainName>,
}

impl Server {
    pub fn line(&self) -> String {
        match &self.name {
            Some(name) => format!("{} {name}", self.address),
            None => self.address.to_string(),
        }
    }
}

/// A name the router answers for itself: `printer` at `10.77.0.50`, also as
/// `printer.home.arpa`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LocalName {
    pub name: HostName,
    pub address: IpAddr,
}

impl Settings {
    /// The local domain in use.
    pub fn domain(&self) -> DomainName {
        self.local_domain.clone().unwrap_or_else(home_arpa)
    }
}

fn home_arpa() -> DomainName {
    DomainName::parse(HOME_ARPA).unwrap_or_else(|_| unreachable!("home.arpa is a domain name"))
}

/// What the machine is doing, as this job sees it. Both ways fill it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Seen {
    /// Where the home network's name server answers: `10.77.0.1 on br-wick`.
    pub answers_on: Option<String>,
    /// Where it passes questions on, in words.
    pub forwards_to: Option<String>,
    /// Questions leave the router encrypted (DNS over TLS).
    pub encrypted: bool,
    /// The settings wick's files hold now (`None`: wick has written none).
    pub written: Option<Settings>,
    /// Domains the router's resolver sends to their own servers (`ts.net`
    /// to Tailscale), which may answer with private addresses on purpose.
    pub routed_domains: Vec<String>,
    /// The router's own names (`/etc/hostname`).
    pub router_names: Vec<String>,
    /// The names browsers use for wickd's pages, as wickd published them
    /// ([`crate::net::ADMIN_NAMES_FILE`]); none when it wrote no file.
    pub admin_names: Vec<String>,
    pub source: String,
    pub notes: Vec<String>,
}

impl Job for NameLookup {
    type Settings = Settings;
    type Seen = Seen;

    fn about(&self) -> wick_core::About {
        ABOUT
    }

    fn page(&self, settings: &Settings, seen: &Seen) -> Node<Action> {
        draw_page(settings, seen)
    }

    fn fields(&self, s: &Settings) -> Vec<Field> {
        let lines = |most: &Parameter| usize::try_from(s.tuning.get(most)).unwrap_or(0);
        let mut fields = vec![
            Field::new(
                "servers",
                "Name servers to ask",
                "upstream resolvers (dnsmasq server=, or resolved DNS= for DNS over TLS)",
                "One per line: the server's address, and its name if you like (DNS over TLS needs the name). Leave empty to use the servers of your internet connection.",
                FieldKind::Lines { example: "9.9.9.9 dns.quad9.net".into(), max_lines: lines(&MOST_SERVERS) },
                s.servers.iter().map(Server::line).collect::<Vec<_>>().join("\n"),
            ),
            Field::new(
                "local_names",
                "Local names",
                "local A/AAAA records (hosts file)",
                "One per line: a name and the address it stands for. Each also answers as name.home.arpa.",
                FieldKind::Lines { example: "printer 10.77.0.50".into(), max_lines: lines(&MOST_LOCAL_NAMES) },
                s.local_names.iter().map(|l| format!("{} {}", l.name, l.address)).collect::<Vec<_>>().join("\n"),
            ),
            Field::new(
                "rebinding_protection",
                "Refuse names that point inside the home",
                "DNS rebinding protection (dnsmasq stop-dns-rebind)",
                "Drops answers from the internet that point at a private address, so a web page cannot use a name to reach the router or your devices.",
                FieldKind::Toggle,
                if s.rebinding_protection { "on" } else { "off" },
            ),
            Field::new(
                "rebinding_exceptions",
                "Domains allowed to point inside",
                "rebind-domain-ok",
                "One domain per line whose answers may point at private addresses on purpose (a company VPN, Tailscale's ts.net).",
                FieldKind::Lines { example: "ts.net".into(), max_lines: lines(&MOST_EXCEPTIONS) },
                s.rebinding_exceptions.iter().map(DomainName::to_string).collect::<Vec<_>>().join("\n"),
            )
            .advanced(),
            Field::new(
                "local_domain",
                "Local domain",
                "local zone (dnsmasq domain= and local=/…/)",
                "The domain your local names live under. home.arpa is made for this (RFC 8375).",
                FieldKind::Text { max_len: crate::net::NAME_MOST },
                s.domain().to_string(),
            )
            .advanced(),
        ];
        fields.extend(s.tuning.fields(ABOUT.parameters));
        fields
    }

    fn take(&self, s: &mut Settings, changes: &Changes) -> Vec<Problem> {
        let mut problems = Vec::new();
        if let Some(lines) = changes.get("servers") {
            s.servers = read_lines(lines, "servers", parse_server, &mut problems);
        }
        if let Some(lines) = changes.get("local_names") {
            s.local_names = read_lines(lines, "local_names", parse_local_name, &mut problems);
        }
        if let Some(lines) = changes.get("rebinding_exceptions") {
            s.rebinding_exceptions = read_lines(lines, "rebinding_exceptions", |l| DomainName::parse(l.trim()), &mut problems);
        }
        if let Some(value) = changes.get("rebinding_protection") {
            s.rebinding_protection = value == "on";
        }
        match changes.get("local_domain").map(str::trim) {
            None => {}
            Some("") => s.local_domain = None,
            Some(text) => match DomainName::parse(text) {
                Ok(domain) if domain.as_str() == HOME_ARPA => s.local_domain = None,
                Ok(domain) => s.local_domain = Some(domain),
                Err(why) => problems.push(Problem::about("local_domain", why)),
            },
        }
        s.tuning.apply(changes, ABOUT.parameters);
        problems
    }

    fn check(&self, settings: &Settings, seen: &Seen) -> Vec<Problem> {
        check_settings(settings, seen)
    }

    fn check_file(&self, settings: &Settings) -> Vec<Problem> {
        settings.tuning.check(ABOUT.parameters)
    }
}

/// Read a list field line by line; a line that does not read is a problem
/// naming its line.
fn read_lines<T>(text: &str, key: &str, read: impl Fn(&str) -> Result<T, String>, problems: &mut Vec<Problem>) -> Vec<T> {
    let mut items = Vec::new();
    for (number, line) in text.lines().enumerate().filter(|(_, l)| !l.trim().is_empty()) {
        match read(line) {
            Ok(item) => items.push(item),
            Err(why) => problems.push(Problem::about(key, format!("Line {}: {why}", number + 1))),
        }
    }
    items
}

/// `9.9.9.9` or `9.9.9.9 dns.quad9.net`.
fn parse_server(line: &str) -> Result<Server, String> {
    if line.chars().any(char::is_control) {
        return Err("a line may not hold control characters.".into());
    }
    let words: Vec<&str> = line.split_whitespace().collect();
    let (address, name) = match words.as_slice() {
        [address] => (address, None),
        [address, name] => (address, Some(DomainName::parse(name)?)),
        _ => return Err("write an address, and (if you like) the server's name, separated by a space.".into()),
    };
    if line.len() > SERVER_LINE_MOST {
        return Err("this line is too long.".into());
    }
    let address = address.parse::<IpAddr>().map_err(|_| format!("\"{address}\" is not an address like 9.9.9.9 or 2620:fe::fe."))?;
    Ok(Server { address, name })
}

/// `printer 10.77.0.50`.
fn parse_local_name(line: &str) -> Result<LocalName, String> {
    let words: Vec<&str> = line.split_whitespace().collect();
    let [name, address] = words.as_slice() else {
        return Err("write a name and an address, separated by a space.".into());
    };
    let name = HostName::parse(name)?;
    let address = address.parse::<IpAddr>().map_err(|_| format!("\"{address}\" is not an address like 10.77.0.50."))?;
    Ok(LocalName { name, address })
}

/// May this address stand for a name, or be asked as a server? One
/// machine's own address: not "any", not a group, not loopback.
fn is_one_machine(address: IpAddr) -> bool {
    let broadcast = matches!(address, IpAddr::V4(a) if a.is_broadcast());
    !address.is_unspecified() && !address.is_multicast() && !address.is_loopback() && !broadcast
}

fn check_settings(s: &Settings, seen: &Seen) -> Vec<Problem> {
    let mut problems = Vec::new();
    let count = |list: usize, most: &Parameter| list as i64 > s.tuning.get(most);
    if count(s.servers.len(), &MOST_SERVERS) {
        problems.push(Problem::about("servers", format!("At most {} servers (Most servers).", s.tuning.get(&MOST_SERVERS))));
    }
    for (index, server) in s.servers.iter().enumerate() {
        if !is_one_machine(server.address) {
            problems.push(Problem::about(
                "servers",
                format!(
                    "{} is not one server's address. To use the router's own resolver (the uplink's servers), leave the list empty.",
                    server.address
                ),
            ));
        }
        if s.servers[..index].iter().any(|other| other.address == server.address) {
            problems.push(Problem::about("servers", format!("{} is listed twice.", server.address)));
        }
    }
    let domain = s.domain();
    if !PRIVATE_DOMAINS.iter().any(|private| DomainName::parse(private).is_ok_and(|p| domain.is_within(&p))) {
        problems.push(Problem::about(
            "local_domain",
            format!(
                "{domain} could belong to someone on the internet; answering for it at home would hide theirs. Use home.arpa, or a name under home.arpa or internal."
            ),
        ));
    }
    if count(s.local_names.len(), &MOST_LOCAL_NAMES) {
        problems
            .push(Problem::about("local_names", format!("At most {} local names (Most local names).", s.tuning.get(&MOST_LOCAL_NAMES))));
    }
    for (index, local) in s.local_names.iter().enumerate() {
        if !is_one_machine(local.address) {
            problems.push(Problem::about("local_names", format!("{} is not one device's address.", local.address)));
        }
        if s.local_names[..index].iter().any(|other| other.name == local.name) {
            problems.push(Problem::about("local_names", format!("The name {} is listed twice.", local.name)));
        }
        if seen.router_names.iter().any(|own| own.eq_ignore_ascii_case(local.name.as_str())) {
            problems.push(Problem::about("local_names", format!("{} is the router's own name.", local.name)));
        }
        let with_domain = format!("{}.{domain}", local.name).to_ascii_lowercase();
        if seen.admin_names.iter().any(|admin| admin.eq_ignore_ascii_case(local.name.as_str()) || *admin == with_domain) {
            problems.push(Problem::about(
                "local_names",
                format!(
                    "{} is a name you use for the router's own pages (hostnames in wickd.json); pointing it anywhere else could send your password to a look-alike page.",
                    local.name
                ),
            ));
        }
    }
    if count(s.rebinding_exceptions.len(), &MOST_EXCEPTIONS) {
        problems.push(Problem::about(
            "rebinding_exceptions",
            format!("At most {} domains (Most rebinding exceptions).", s.tuning.get(&MOST_EXCEPTIONS)),
        ));
    }
    for exception in s.rebinding_exceptions.iter().filter(|e| e.labels() < 2) {
        problems.push(Problem::about(
            "rebinding_exceptions",
            format!("{exception} is a whole top-level domain; letting it through would switch the protection off for all of it. Name one domain, like corp.example."),
        ));
    }
    problems
}

// ---- The page --------------------------------------------------------------

fn draw_page(s: &Settings, seen: &Seen) -> Node<Action> {
    let unknown = || "unknown".to_string();
    let rebinding = match seen.written.as_ref().map(|w| w.rebinding_protection) {
        Some(true) => Node::badge("on", Status::Ok),
        Some(false) => Node::badge("off: a web page could use a name to reach your devices", Status::Warning),
        None => Node::badge("off (wick has written no settings yet)", Status::Warning),
    };
    let rows = vec![
        vec![Node::body("Answers on"), Node::muted("listen address"), Node::body(seen.answers_on.clone().unwrap_or_else(unknown))],
        vec![
            Node::body("Asks"),
            Node::muted("upstream"),
            Node::body(match seen.written.as_ref().filter(|w| !w.servers.is_empty()) {
                Some(w) => w.servers.iter().map(|s| s.address.to_string()).collect::<Vec<_>>().join(", "),
                None => seen.forwards_to.clone().unwrap_or_else(unknown),
            }),
        ],
        vec![
            Node::body("Questions leave the router"),
            Node::muted("DNS over TLS"),
            if seen.encrypted { Node::badge("encrypted", Status::Ok) } else { Node::badge("readable on the way", Status::Neutral) },
        ],
        vec![Node::body("Refuses names that point inside"), Node::muted("rebinding protection"), rebinding],
        vec![
            Node::body("Names remembered"),
            Node::muted("cache size"),
            Node::body(seen.written.as_ref().map_or(NAMES_REMEMBERED.default, |w| w.tuning.get(&NAMES_REMEMBERED)).to_string()),
        ],
        vec![Node::body("Local domain"), Node::muted("local zone"), Node::body(s.domain().to_string())],
    ];
    let columns = vec![ColumnName::new("what", "setting"), ColumnName::new("expert term", "term"), ColumnName::new("now", "value")];
    let mut now = vec![
        Node::anchor("upstream"),
        Node::heading("Name lookup now"),
        Node::Table { columns, rows },
        Node::muted(format!("Read from: {}.", seen.source)),
    ];
    for note in &seen.notes {
        now.push(Node::row(vec![Node::badge("could not read", Status::Warning), Node::body(note.clone())]));
    }
    let missing: Vec<&String> = seen
        .routed_domains
        .iter()
        .filter(|d| !s.rebinding_exceptions.iter().any(|e| DomainName::parse(d).is_ok_and(|d| d.is_within(e))))
        .collect();
    if s.rebinding_protection && !missing.is_empty() {
        let list = missing.iter().map(|d| d.as_str()).collect::<Vec<_>>().join(", ");
        now.push(Node::row(vec![
            Node::badge("note", Status::Neutral),
            Node::body(format!(
                "The router sends {list} to its own servers, which may answer with private addresses on purpose (Tailscale does). With the protection on, add them under \"Domains allowed to point inside\"."
            )),
        ]));
    }
    let mut local = vec![Node::heading("Local names")];
    if s.local_names.is_empty() {
        local.push(Node::muted("None yet. Devices that ask for an address are found by the name they give, too."));
    } else {
        let domain = s.domain();
        let rows =
            s.local_names.iter().map(|l| vec![Node::code(format!("{}.{domain}", l.name)), Node::body(l.address.to_string())]).collect();
        local.push(Node::Table { columns: vec![ColumnName::new("name", "host name"), ColumnName::new("address", "A or AAAA")], rows });
    }
    local.push(Node::link("Give a service at home a name and a door", Action::open("hosting")));
    Node::column(vec![Node::card(now), Node::card(local)])
}

/// The concept: this job with its ways, best first.
pub fn concept() -> crate::concept::Concept {
    crate::concept::Concept::new(NameLookup).way(upstream::Upstream).way(resolved_dot::ResolvedDot).build()
}

#[cfg(test)]
mod tests {
    use super::dnsmasq_common::{drop_in_text, hosts_text, read_drop_in, read_hosts};
    use super::*;

    fn seen() -> Seen {
        Seen { router_names: vec!["wick-board".into()], ..Seen::default() }
    }

    fn says(problems: &[Problem]) -> String {
        problems.iter().map(|p| p.says.as_str()).collect::<Vec<_>>().join(" | ")
    }

    fn settings(servers: &str, names: &str) -> Settings {
        let mut problems = Vec::new();
        Settings {
            servers: read_lines(servers, "servers", parse_server, &mut problems),
            local_names: read_lines(names, "local_names", parse_local_name, &mut problems),
            ..Settings::default()
        }
    }

    #[test]
    fn a_server_line_is_an_address_and_maybe_a_name() {
        assert_eq!(parse_server("9.9.9.9 dns.quad9.net").map(|s| s.line()), Ok("9.9.9.9 dns.quad9.net".to_string()));
        assert_eq!(parse_server("2620:fe::fe").map(|s| s.line()), Ok("2620:fe::fe".to_string()));
        for bad in ["-x", "9.9.9.9 -dns", "dns.quad9.net", "9.9.9.9 a b", "9.9.9.9#dns.quad9.net", "9.9.9.9\nno-resolv"] {
            assert!(parse_server(bad).is_err(), "{bad:?}");
        }
    }

    #[test]
    fn loopback_group_and_repeated_servers_are_problems() {
        let all = says(&check_settings(&settings("127.0.0.1\n224.0.0.1\n9.9.9.9\n9.9.9.9", ""), &seen()));
        assert!(all.contains("127.0.0.1 is not one server's address") && all.contains("leave the list empty"));
        assert!(all.contains("224.0.0.1 is not one server's address") && all.contains("9.9.9.9 is listed twice"));
    }

    #[test]
    fn a_local_name_may_not_be_reserved_repeated_or_the_routers_own() {
        assert!(parse_local_name("wpad 10.77.0.9").is_err_and(|e| e.contains("reserved")));
        assert!(parse_local_name("printer.home 10.77.0.9").is_err());
        let all =
            says(&check_settings(&settings("", "printer 10.77.0.50\nprinter 10.77.0.51\nWick-Board 10.77.0.52\ntv 0.0.0.0"), &seen()));
        assert!(all.contains("printer is listed twice") && all.contains("router's own name") && all.contains("0.0.0.0 is not one device"));
    }

    #[test]
    fn a_local_name_may_not_take_a_name_the_owner_uses_for_the_routers_pages() {
        let seen = Seen { admin_names: vec!["router.home.arpa".into(), "wick".into()], ..seen() };
        for line in ["router 10.77.0.66", "Wick 10.77.0.66"] {
            let all = says(&check_settings(&settings("", line), &seen));
            assert!(all.contains("a name you use for the router's own pages"), "{line}: {all}");
        }
        assert!(check_settings(&settings("", "printer 10.77.0.50"), &seen).is_empty());
    }

    #[test]
    fn a_public_local_domain_is_refused_and_home_arpa_is_the_default() {
        let mut s = Settings::default();
        assert_eq!(s.domain().as_str(), "home.arpa");
        s.local_domain = DomainName::parse("google.com").ok();
        assert!(says(&check_settings(&s, &seen())).contains("could belong to someone on the internet"));
        s.local_domain = DomainName::parse("lab.home.arpa").ok();
        assert!(check_settings(&s, &seen()).is_empty());
        s.local_domain = DomainName::parse("internal").ok();
        assert!(check_settings(&s, &seen()).is_empty());
    }

    #[test]
    fn a_top_level_rebinding_exception_is_refused() {
        let s = Settings { rebinding_exceptions: vec![DomainName::parse("com").unwrap_or_else(|e| panic!("{e}"))], ..Settings::default() };
        assert!(says(&check_settings(&s, &seen())).contains("whole top-level domain"));
    }

    #[test]
    fn the_drop_in_reads_back_into_the_same_settings() {
        let mut s = settings("9.9.9.9\n2620:fe::fe", "printer 10.77.0.50");
        s.rebinding_protection = true;
        s.rebinding_exceptions = vec![DomainName::parse("ts.net").unwrap_or_else(|e| panic!("{e}"))];
        s.tuning.set(&NAMES_REMEMBERED, 1000);
        let text = drop_in_text(&s, &upstream::plain_servers(&s));
        assert!(text.contains("\nlocal=/home.arpa/\ndomain=home.arpa\ncache-size=1000\nstop-dns-rebind\nrebind-domain-ok=/ts.net/\nno-resolv\nserver=9.9.9.9\nserver=2620:fe::fe\n"));
        assert_eq!(read_drop_in(&text, Some(&hosts_text(&s))), s);
        let to_resolver = drop_in_text(&s, &[]);
        assert!(!to_resolver.contains("no-resolv") && !to_resolver.contains("server="), "DNS over TLS leaves the servers to resolved");
    }

    #[test]
    fn nothing_written_ever_changes_where_dnsmasq_answers() {
        let mut s = settings("9.9.9.9", "printer 10.77.0.50");
        s.rebinding_protection = true;
        for text in [drop_in_text(&s, &upstream::plain_servers(&s)), drop_in_text(&s, &[]), hosts_text(&s)] {
            for never in ["interface=", "listen-address=", "port=", "except-interface="] {
                assert!(!text.contains(never), "{never}");
            }
        }
    }

    #[test]
    fn local_names_answer_with_and_without_the_domain() {
        let text = hosts_text(&settings("", "printer 10.77.0.50\nnas fd00::5"));
        assert!(text.ends_with("10.77.0.50 printer.home.arpa printer\nfd00::5 nas.home.arpa nas\n"), "{text}");
        assert_eq!(read_hosts(&text).len(), 2);
    }
}
