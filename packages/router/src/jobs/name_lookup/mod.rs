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
//! systemd-resolved. Also: per-domain servers (dnsmasq `server=/domain/addr`,
//! "split DNS"), DNSSEC validation (RFC 4033 to 4035; dnsmasq `dnssec` with
//! the root's trust anchors, or resolved's `DNSSEC=yes`), and forced DNS
//! (home devices' port 53 turned around to the router, port 853 optionally
//! refused) in this job's own firewall table ([`forced`]).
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
//! The two ways hand the job to each other ([`wick_core::Way::HANDOVER`]):
//! choosing the other under Way makes one plan that takes the old way's
//! work off and puts the new one's on (architecture O6). On the board, where
//! the plain way runs, that is how DNS over TLS is turned on.
//!
//! What both ways write (see "What both ways tell dnsmasq" below):
//!
//! - local names: one file in wick's shared hosts folder,
//!   `/etc/wick/dnsmasq/hosts.d/name-lookup`, which dnsmasq re-reads by
//!   itself (nobody drops, but rated high: a name pointed elsewhere sends
//!   everyone at home there, so an agent's change waits for the owner); a
//!   name the owner uses for the router's own pages (wickd's published
//!   `hostnames`, [`crate::net::ADMIN_NAMES_FILE`]) is refused;
//! - everything else (servers, per-domain servers, rebinding protection,
//!   cache size, the local domain, the plain way's DNSSEC):
//!   `/etc/NetworkManager/dnsmasq-shared.d/wick-name-lookup.conf`, read only
//!   when dnsmasq starts, so changing it restarts the home network (high
//!   impact). The file is checked with `dnsmasq --test` first;
//! - forced DNS: `table inet wick_names` ([`forced`]);
//! - while answers are checked (DNSSEC) or questions leave encrypted, time
//!   servers by address for the clock, which needs no name lookup (round-2
//!   judging NW-14; [`dnsmasq_common::clock_steps`]).
//!
//! What is never written: an `interface=`, `listen-address=` or `port=`
//! line. Where dnsmasq answers stays NetworkManager's choice (the home
//! bridge only), so the router never answers name questions from the
//! internet (docs/standard.md A-08).

pub mod dnsmasq_common;
pub mod forced;
pub mod records;
pub mod resolved_dot;
pub mod upstream;

use std::net::IpAddr;

use serde::{Deserialize, Serialize};
use wick_core::{Action, Changes, ColumnName, Field, FieldKind, Job, Metric, Node, Parameter, Problem, Reading, Status, Tuning};

use crate::net::{DomainName, HostName};
use crate::programs::dnsmasq;

pub const ABOUT: wick_core::About = wick_core::About {
    id: "name-lookup",
    title: "Name lookup",
    expert: "DNS forwarder and cache (dnsmasq): upstream servers, per-domain servers, local names (home.arpa, RFC 8375), rebinding protection, DNSSEC, forced DNS, DNS over TLS (RFC 7858)",
    summary: "Turns names like example.com into addresses, and remembers answers.",
    parameters: &[NAMES_REMEMBERED, MOST_SERVERS, MOST_LOCAL_NAMES, MOST_EXCEPTIONS, MOST_DOMAIN_SERVERS, MOST_RECORDS],
    guide: if cfg!(feature = "guides") { include_str!("../../../../../docs/manual/name-lookup.md") } else { "" },
    source: file!(),
    // Forced DNS is a firewall table, which the kernel forgets at a restart:
    // wickd loads it again from its kept file before the network comes up.
    wickd: wick_core::FromWickd {
        at_restart: wick_core::AtRestart::FirewallTable { table_file: forced::TABLE.file },
        ..wick_core::FromWickd::NOTHING
    },
};

pub const NAMES_REMEMBERED: Parameter = Parameter {
    key: "names_remembered",
    label: "Names remembered",
    help: "How many answers the router keeps, so the next device asking gets them at once. 0 remembers nothing. dnsmasq's own default is 150 and its hard limit 10000; with its own signature checks (DNSSEC) on, at least 150.",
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

pub const MOST_DOMAIN_SERVERS: Parameter = Parameter {
    key: "most_domain_servers",
    label: "Most servers for one domain",
    help: "How many lines the list of servers for one domain may hold.",
    unit: "lines",
    default: 16,
    min: 1,
    max: 256,
};

pub const MOST_RECORDS: Parameter = Parameter {
    key: "most_records",
    label: "Most other records",
    help: "How many lines the list of other records (CNAME, MX, SRV, TXT) may hold.",
    unit: "records",
    default: 64,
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

/// The numbers name lookup measures, for its page, the concepts list and
/// MCP: whether forced DNS keeps devices from skipping the router (the
/// shield's other half), whether questions leave encrypted and answers are
/// checked, and how many networks, servers and local names it serves. A
/// value it could not read is not known, with why, never a zero.
pub fn metrics(s: &Settings, seen: &Seen) -> Vec<Metric> {
    let state = |words: &str, good: Option<bool>| Reading::State { words: words.to_string(), good };
    let wanted = seen.written.as_ref().is_some_and(|w| w.forced_dns);
    let forced = match (wanted, seen.forced_running, seen.rules_read) {
        (_, _, false) => Reading::Unknown("the running firewall rules could not be read (they need root)".into()),
        (true, true, true) => state("on: devices that ask another server are answered by the router", Some(true)),
        (true, false, true) => state("written but not loaded", Some(false)),
        (false, true, true) => state("loaded, though the settings say off", Some(false)),
        (false, false, true) => state("off: a device may ask any name server and skip the blocklist", None),
    };
    let networks = match &seen.answers_on {
        Some(_) => Reading::Count(1 + seen.other_networks.len() as u64),
        None => Reading::Unknown("where the home network's name server answers could not be read".into()),
    };
    vec![
        Metric::new("forced_dns", "Devices kept from skipping the router", "forced DNS (dstnat redirect of port 53)", forced),
        Metric::new(
            "encrypted_upstream",
            "Questions leave the router encrypted",
            "DNS over TLS to the upstream resolvers",
            if seen.encrypted { state("yes", Some(true)) } else { state("no: readable on the way", None) },
        ),
        Metric::new(
            "dnssec",
            "Answers checked for forgery",
            "DNSSEC validation",
            match seen.written.as_ref().map(|w| w.dnssec) {
                Some(true) => state("on", Some(true)),
                Some(false) => state("off", None),
                None => Reading::Unknown("wick has written no name lookup file yet".into()),
            },
        ),
        Metric::new("networks_answered", "Networks it answers", "shared networks whose dnsmasq reads wick's files", networks),
        Metric::new(
            "servers_asked",
            "Name servers chosen",
            "upstream resolvers set (0: the uplink's own)",
            Reading::Count(s.servers.len() as u64),
        ),
        Metric::new("local_names", "Local names", "local A/AAAA records", Reading::Count(s.local_names.len() as u64)),
    ]
}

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
    /// Domains asked of their own server (a company's, over a tunnel), in
    /// plain DNS (dnsmasq `server=/domain/address`).
    #[serde(default)]
    pub domain_servers: Vec<DomainServer>,
    /// Other records for names in the local domain: CNAME, MX, SRV, TXT
    /// (round-4 F-18).
    #[serde(default)]
    pub records: Vec<records::Record>,
    /// Check the signatures on answers (DNSSEC) and refuse forged ones.
    #[serde(default)]
    pub dnssec: bool,
    /// Turn home devices' name questions to other servers around to the
    /// router (forced DNS).
    #[serde(default)]
    pub forced_dns: bool,
    /// Refuse home devices' encrypted DNS on its own port, 853.
    #[serde(default)]
    pub refuse_dns_over_tls: bool,
    #[serde(default)]
    pub tuning: Tuning,
}

/// One domain asked of its own server: `corp.example 10.8.0.53`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DomainServer {
    pub domain: DomainName,
    pub address: IpAddr,
}

impl DomainServer {
    pub fn line(&self) -> String {
        format!("{} {}", self.domain, self.address)
    }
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

    /// Where a router whose name lookup wick has never written starts
    /// (round-3 judging WB3-11, standard H-02): rebinding protection on,
    /// with the domains the router's own resolver sends to servers of their
    /// own (Tailscale's `ts.net`) let through, because those answer with
    /// private addresses on purpose. Nothing changes on the machine until
    /// the owner applies a plan; the first plan then carries it.
    pub fn first(seen: &Seen) -> Settings {
        let mut exceptions: Vec<DomainName> = Vec::new();
        for domain in seen.routed_domains.iter().filter_map(|d| DomainName::parse(d).ok()).filter(|d| d.labels() >= 2) {
            if !exceptions.contains(&domain) {
                exceptions.push(domain);
            }
        }
        Settings { rebinding_protection: true, rebinding_exceptions: exceptions, ..Settings::default() }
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
    /// Every address the router holds on any interface (`ip -j addr`):
    /// none of them may be a server to ask, or dnsmasq would ask itself.
    pub router_addresses: Vec<IpAddr>,
    /// The names browsers use for wickd's pages, as wickd published them
    /// ([`crate::net::ADMIN_NAMES_FILE`]); none when it wrote no file.
    pub admin_names: Vec<String>,
    /// The forced-DNS table is loaded now.
    pub forced_running: bool,
    /// The running firewall rules could be read (they need root): only then
    /// does "not loaded" mean anything (round-2 board, BD-05).
    pub rules_read: bool,
    /// The forced-DNS table runs differently from its file, in a sentence.
    pub forced_drift: Option<String>,
    /// The bridges of the other networks NetworkManager shares (the
    /// guest's, each VLAN network's): their dnsmasq reads this job's files
    /// too, and forced DNS covers them.
    pub other_networks: Vec<String>,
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
                "domain_servers",
                "Servers for one domain",
                "per-domain servers, split DNS (dnsmasq server=/domain/address)",
                "One per line: a domain and the server that answers for it, like a company's over a tunnel. Questions for it go to that server in plain DNS, never to the servers above.",
                FieldKind::Lines { example: "corp.example 10.8.0.53".into(), max_lines: lines(&MOST_DOMAIN_SERVERS) },
                s.domain_servers.iter().map(DomainServer::line).collect::<Vec<_>>().join("\n"),
            ),
            Field::new(
                "records",
                "Other records",
                "CNAME, MX, SRV and TXT records (dnsmasq cname=, mx-host=, srv-host=, txt-record=)",
                "One per line, for names in the local domain: cname, another name for a local name; mx, where mail for a domain goes; srv, which computer and door offer a service; txt, a note on a name.",
                FieldKind::Lines { example: "cname nas.home.arpa printer.home.arpa".into(), max_lines: lines(&MOST_RECORDS) },
                s.records.iter().map(records::Record::line).collect::<Vec<_>>().join("\n"),
            ),
            Field::new(
                "dnssec",
                "Check signatures (DNSSEC)",
                "DNSSEC validation (RFC 4033 to 4035) with the root zone's trust anchors",
                "Answers from signed domains must carry a valid signature, or they are refused, so nobody on the way can forge them. It needs the right time and servers that pass signatures on; if they do not, every name fails.",
                FieldKind::Toggle,
                if s.dnssec { "on" } else { "off" },
            ),
            Field::new(
                "forced_dns",
                "Send every name question to the router",
                "forced DNS: home devices' port 53 redirected to the router (nftables dstnat)",
                "A device on any home network (the guest network too) that asks its own name server (a television asking 8.8.8.8) gets the router's answer instead, so local names, the blocklist and encrypted DNS apply to it too. Over IPv6 such a question is refused, so the device asks again over IPv4.",
                FieldKind::Toggle,
                if s.forced_dns { "on" } else { "off" },
            ),
            Field::new(
                "refuse_dns_over_tls",
                "Refuse encrypted DNS on port 853",
                "reject DNS over TLS (TCP 853) and DNS over QUIC (UDP 853) from home devices",
                "Devices that try encrypted DNS of their own on port 853 are refused and fall back to the router. Encrypted DNS over HTTPS uses port 443 like every web page and cannot be refused this way.",
                FieldKind::Toggle,
                if s.refuse_dns_over_tls { "on" } else { "off" },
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
        if let Some(lines) = changes.get("domain_servers") {
            s.domain_servers = read_lines(lines, "domain_servers", parse_domain_server, &mut problems);
        }
        if let Some(lines) = changes.get("records") {
            s.records = read_lines(lines, "records", records::parse, &mut problems);
        }
        for (key, switch) in [
            ("rebinding_protection", &mut s.rebinding_protection),
            ("dnssec", &mut s.dnssec),
            ("forced_dns", &mut s.forced_dns),
            ("refuse_dns_over_tls", &mut s.refuse_dns_over_tls),
        ] {
            if let Some(value) = changes.get(key) {
                *switch = value == "on";
            }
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

    fn metrics(&self, settings: &Settings, seen: &Seen) -> Vec<Metric> {
        metrics(settings, seen)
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

/// `corp.example 10.8.0.53`.
fn parse_domain_server(line: &str) -> Result<DomainServer, String> {
    let words: Vec<&str> = line.split_whitespace().collect();
    let [domain, address] = words.as_slice() else {
        return Err("write a domain and its server's address, separated by a space.".into());
    };
    let domain = DomainName::parse(domain)?;
    let address = address.parse::<IpAddr>().map_err(|_| format!("\"{address}\" is not an address like 10.8.0.53."))?;
    Ok(DomainServer { domain, address })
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
        if seen.router_addresses.contains(&server.address) {
            problems.push(Problem::about("servers", own_address(server.address)));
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
        if crate::net::is_an_admin_name(&seen.admin_names, local.name.as_str(), &domain.to_string()) {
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
    problems.extend(check_domain_servers(s, &domain, seen));
    if count(s.records.len(), &MOST_RECORDS) {
        problems.push(Problem::about("records", format!("At most {} records (Most other records).", s.tuning.get(&MOST_RECORDS))));
    }
    let names: Vec<String> = s.local_names.iter().map(|l| format!("{}.{domain}", l.name).to_ascii_lowercase()).collect();
    problems.extend(records::problems(&s.records, &domain, &names).into_iter().map(|says| Problem::about("records", says)));
    problems
}

/// NET-5: a server the router holds is the router itself. dnsmasq skips
/// it ("ignoring nameserver ... local interface") or asks itself in a loop,
/// and either way no internet name resolves for anyone at home.
fn own_address(address: IpAddr) -> String {
    format!(
        "{address} is the router's own address: name lookup would ask itself and no name would resolve at home. To use the router's own resolver, leave the list empty."
    )
}

/// Servers for one domain: within the limit, each one machine's address
/// and not the router's own, never a whole top-level domain (that would send all of `com` to one
/// server), never the local domain (answered here), each domain once.
fn check_domain_servers(s: &Settings, local: &DomainName, seen: &Seen) -> Vec<Problem> {
    let mut problems = Vec::new();
    let problem = |says: String| Problem::about("domain_servers", says);
    if s.domain_servers.len() as i64 > s.tuning.get(&MOST_DOMAIN_SERVERS) {
        problems.push(problem(format!("At most {} lines (Most servers for one domain).", s.tuning.get(&MOST_DOMAIN_SERVERS))));
    }
    let internal = DomainName::parse("internal").ok();
    for (index, entry) in s.domain_servers.iter().enumerate() {
        let private = internal.as_ref().is_some_and(|i| entry.domain.is_within(i));
        if entry.domain.labels() < 2 && !private {
            problems.push(problem(format!(
                "{} is a whole top-level domain; every name in it would go to one server. Name one domain, like corp.example.",
                entry.domain
            )));
        }
        if entry.domain.is_within(local) || local.is_within(&entry.domain) {
            problems.push(problem(format!("{} holds the local domain {local}, which the router answers itself.", entry.domain)));
        }
        if !is_one_machine(entry.address) {
            problems.push(problem(format!("{} is not one server's address.", entry.address)));
        }
        if seen.router_addresses.contains(&entry.address) {
            problems.push(problem(own_address(entry.address)));
        }
        if s.domain_servers[..index].iter().any(|other| other.domain == entry.domain) {
            problems.push(problem(format!("{} is listed twice.", entry.domain)));
        }
    }
    problems
}

// ---- The page --------------------------------------------------------------

fn draw_page(s: &Settings, seen: &Seen) -> Node<Action> {
    let unknown = || "unknown".to_string();
    let rebinding = rebinding_now(s, seen);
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
        vec![
            Node::body("Checks signatures"),
            Node::muted("DNSSEC"),
            match seen.written.as_ref().map(|w| w.dnssec) {
                Some(true) => Node::badge("on: forged answers from signed domains are refused", Status::Ok),
                _ => Node::badge("off", Status::Neutral),
            },
        ],
        vec![
            Node::body("Devices that ask their own name server"),
            Node::muted("forced DNS"),
            match (seen.written.as_ref().is_some_and(|w| w.forced_dns), seen.forced_running) {
                (true, true) => Node::badge("answered by the router", Status::Ok),
                (true, false) => Node::badge("the rules are written but not loaded", Status::Warning),
                (false, _) => Node::badge("may ask any server", Status::Neutral),
            },
        ],
    ];
    let columns = vec![ColumnName::new("what", "setting"), ColumnName::term(), ColumnName::new("now", "value")];
    let mut now = vec![
        Node::anchor("upstream"),
        Node::heading("Name lookup now"),
        Node::Table { columns, rows },
        Node::muted(format!("Read from: {}.", seen.source)),
    ];
    for note in &seen.notes {
        now.push(Node::row(vec![Node::badge("could not read", Status::Warning), Node::body(note.clone())]));
    }
    now.extend(routed_domains_note(s, seen));
    if let Some(drift) = &seen.forced_drift {
        now.push(Node::row(vec![Node::badge("drift", Status::Warning), Node::body(drift.clone())]));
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
    if !seen.other_networks.is_empty() {
        local.push(Node::row(vec![
            Node::badge("guests see them too", Status::Neutral),
            Node::body(format!(
                "{} {} read these names too: NetworkManager gives every shared network's name server one folder, and nothing there limits a name to one network. A guest can learn a home name's address, never reach it (the guest wall drops it). Keeping the names from guests needs a name server of the guest network's own (not built).",
                seen.other_networks.join(", "),
                if seen.other_networks.len() == 1 { "can" } else { "can each" }
            )),
        ]));
    }
    local.push(Node::link("Give a service at home a name and a door", Action::open("hosting")));
    Node::column(vec![
        Node::card(now),
        Node::card(local),
        domain_servers_card(s),
        records_card(s),
        checks_card(s),
        Node::not_here(&[
            (
                "doh",
                "DNS over HTTPS: not built. Neither dnsmasq nor systemd-resolved speaks it, so it would be a third way that runs a proxy on the router (dnscrypt-proxy, apt install dnscrypt-proxy) and points dnsmasq at it; the guide has the design. DNS over TLS, a way of this page, hides the questions on the way just as well with what the board already has.",
            ),
            ("log", "A log of the questions asked: not built; it would be personal data about everyone at home."),
        ]),
    ])
}

/// Whether rebinding protection runs now, as the now card says it.
fn rebinding_now(s: &Settings, seen: &Seen) -> Node<Action> {
    match seen.written.as_ref().map(|w| w.rebinding_protection) {
        Some(true) => Node::badge("on", Status::Ok),
        Some(false) => Node::badge("off: a web page could use a name to reach your devices", Status::Warning),
        // Nothing written yet: off on the machine now, and on with the first
        // plan when the settings say so (round-4 LN-4).
        None if s.rebinding_protection => {
            Node::badge("not yet: on with the first plan (wick has written no settings yet)", Status::Warning)
        }
        None => Node::badge("off (wick has written no settings yet)", Status::Warning),
    }
}

/// A note when the protection is on and the router sends some domains to
/// their own servers on purpose, which the exceptions do not let through.
fn routed_domains_note(s: &Settings, seen: &Seen) -> Option<Node<Action>> {
    let missing: Vec<&String> = seen
        .routed_domains
        .iter()
        .filter(|d| !s.rebinding_exceptions.iter().any(|e| DomainName::parse(d).is_ok_and(|d| d.is_within(e))))
        .collect();
    if s.rebinding_protection && !missing.is_empty() {
        let list = missing.iter().map(|d| d.as_str()).collect::<Vec<_>>().join(", ");
        return Some(Node::row(vec![
            Node::badge("note", Status::Neutral),
            Node::body(format!(
                "The router sends {list} to its own servers, which may answer with private addresses on purpose (Tailscale does). With the protection on, add them under \"Domains allowed to point inside\"."
            )),
        ]));
    }
    None
}

/// Other records (CNAME, MX, SRV, TXT), as the settings hold them.
fn records_card(s: &Settings) -> Node<Action> {
    let mut card = vec![Node::anchor("records"), Node::heading("Other records")];
    if s.records.is_empty() {
        card.push(Node::muted("None: local names give each name its address (A and AAAA records)."));
        return Node::card(card);
    }
    let rows = s
        .records
        .iter()
        .map(|r| {
            let says = r.line();
            let rest = says.split_once(' ').and_then(|(_, rest)| rest.split_once(' ')).map_or(String::new(), |(_, rest)| rest.to_string());
            vec![Node::code(r.owner()), Node::muted(r.kind()), Node::body(rest)]
        })
        .collect();
    card.push(Node::Table {
        columns: vec![ColumnName::new("name", "owner"), ColumnName::new("kind", "type"), ColumnName::new("answer", "data")],
        rows,
    });
    Node::card(card)
}

/// Servers for one domain, and what rebinding protection does to them.
fn domain_servers_card(s: &Settings) -> Node<Action> {
    let mut card = vec![Node::anchor("forwards"), Node::heading("Servers for one domain")];
    if s.domain_servers.is_empty() {
        card.push(Node::muted("None: every name goes to the servers above."));
        return Node::card(card);
    }
    let rows = s.domain_servers.iter().map(|d| vec![Node::code(d.domain.to_string()), Node::body(d.address.to_string())]).collect();
    card.push(Node::Table { columns: vec![ColumnName::new("domain", "zone"), ColumnName::new("asked of", "server")], rows });
    card.push(Node::muted("Asked in plain DNS, and never checked for signatures (dnsmasq leaves a domain with its own server unchecked)."));
    let open: Vec<&str> = s
        .domain_servers
        .iter()
        .filter(|d| !s.rebinding_exceptions.iter().any(|e| d.domain.is_within(e)))
        .map(|d| d.domain.as_str())
        .collect();
    if s.rebinding_protection && !open.is_empty() {
        card.push(Node::row(vec![
            Node::badge("note", Status::Neutral),
            Node::body(format!(
                "With the protection on, private addresses in answers for {} are dropped. If that server answers with home or company addresses, add the domain under \"Domains allowed to point inside\".",
                open.join(", ")
            )),
        ]));
    }
    Node::card(card)
}

/// What rebinding protection does, in words, for the page (WB3-11).
fn rebinding_words(s: &Settings) -> String {
    let what = "an answer from the internet that points a name at an address inside a home (10.x, 172.16 to 172.31, 192.168.x, 100.64/10, 127.x, link-local, or unique-local IPv6) is dropped, so a web page cannot use a name of its own to reach the router, the printer or a camera";
    let local = format!(
        "Local names and the local domain {} are answered here and are let through; so are the domains under \"Domains allowed to point inside\".",
        s.domain()
    );
    if s.rebinding_protection {
        format!("On (on by default): {what}. {local}")
    } else {
        format!("Off: nothing is dropped. When on (on by default), {what}.")
    }
}

/// What rebinding protection, DNSSEC and forced DNS do, and what they
/// cannot.
fn checks_card(s: &Settings) -> Node<Action> {
    let dnssec = if s.dnssec {
        "On: answers from signed domains must carry valid signatures (the root zone's keys 20326 and 38696, as IANA publishes them). Until the clock is set from the network, signatures cannot be checked, so the clock is given time servers by address, which need no name lookup."
    } else {
        "Off: answers are passed on as they come."
    };
    let forced = if s.forced_dns {
        "On: on every home network (the guest network and each other network too), a device's name question on port 53 to any other server is answered by the router over IPv4, and refused over IPv6, so the device asks again over IPv4. What a port cannot catch: encrypted DNS over HTTPS travels on port 443 like every web page (Firefox is told to leave its own off: use-application-dns.net does not exist here); encrypted DNS over TLS or QUIC on port 853 is refused only with the switch below; a VPN on the device hides everything."
    } else {
        "Off: devices may ask any name server they like."
    };
    Node::card(vec![
        Node::anchor("rebinding"),
        Node::heading("Names that point inside the home (rebinding protection)"),
        Node::body(rebinding_words(s)),
        Node::anchor("dnssec"),
        Node::heading("Signatures (DNSSEC)"),
        Node::body(dnssec),
        Node::anchor("forced-dns"),
        Node::heading("Every question to the router (forced DNS)"),
        Node::body(forced),
        Node::muted("Forced DNS is half of the shield: it keeps devices from skipping the blocklist. The Blocklist page's Shield card shows both halves, and the gatekeeper's preset \"Devices ask only the router for names\" refuses what forced DNS cannot turn around."),
        Node::link("Blocklist: the Shield", Action::open("blocklist")),
    ])
}

/// The concept: this job with its ways, best first.
pub fn concept() -> crate::concept::Concept {
    crate::concept::Concept::new(NameLookup).way(upstream::Upstream).way(resolved_dot::ResolvedDot).build()
}

#[cfg(test)]
mod tests {
    use super::dnsmasq_common::{drop_in_text, hosts_text, read_drop_in, read_hosts};
    use super::*;
    use std::net::IpAddr;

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

    /// NET-5: dnsmasq ignores a server on one of the router's own
    /// interfaces (or loops through itself), which with `no-resolv` leaves
    /// the whole home without names.
    #[test]
    fn an_address_the_router_holds_is_refused_as_a_server() {
        let held = |a: [u8; 4]| std::net::IpAddr::from(a);
        let seen = Seen { router_addresses: vec![held([10, 77, 0, 1]), held([10, 78, 0, 1])], ..seen() };
        for own in ["10.77.0.1", "10.78.0.1"] {
            let all = says(&check_settings(&settings(own, ""), &seen));
            assert!(all.contains(&format!("{own} is the router's own address")), "{own}: {all}");
            let mut s = settings("", "");
            s.domain_servers = read_lines(&format!("corp.example {own}"), "domain_servers", parse_domain_server, &mut Vec::new());
            assert!(says(&check_settings(&s, &seen)).contains("the router's own address"), "{own} for one domain");
        }
        assert!(check_settings(&settings("9.9.9.9", ""), &seen).is_empty());
    }

    /// LN-4: before wick writes its file the protection is off on the
    /// machine, but on in the settings; the now card says when it starts,
    /// so it does not read as the opposite of the "On (on by default)" below.
    /// K-66: on a router where wick has written nothing for name lookup,
    /// the form sent back unchanged plans nothing (it would write the name
    /// server's settings and restart the home network, high impact).
    #[test]
    fn a_form_sent_back_unchanged_before_wick_wrote_anything_plans_nothing() {
        let concept = crate::simulated::test_board::adopted(concept());
        let typed: Vec<(String, String)> = concept.fields().into_iter().map(|f| (f.key, f.value)).collect();
        let proposal = concept.propose(&typed);
        assert!(proposal.problems().is_empty(), "{:?}", proposal.problems());
        assert!(proposal.plan().is_empty(), "{:?}", proposal.plan().steps.iter().map(|s| s.says.clone()).collect::<Vec<_>>());
    }

    #[test]
    fn before_the_first_plan_the_now_card_says_the_protection_starts_with_it() {
        let words = crate::simulated::test_board::adopted(concept()).page().labels().join(" | ");
        assert!(words.contains("not yet: on with the first plan"), "{words}");
        assert!(!words.contains("off (wick has written no settings yet)"), "{words}");
    }

    /// F-18: other records go into the drop-in, and a record for a name
    /// outside the local domain is refused.
    #[test]
    fn other_records_are_planned_into_the_drop_in_and_kept_at_home() {
        let lookup = crate::simulated::test_board::adopted(concept());
        let typed = |records: &str| {
            let pairs = [("local_names", "printer 10.77.0.50"), ("records", records)];
            lookup.propose(&pairs.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect::<Vec<_>>())
        };
        let proposal = typed("cname nas.home.arpa printer.home.arpa\ntxt home.arpa the family network");
        assert!(proposal.is_ready(), "{:?}", proposal.problems());
        let written: Vec<String> = proposal.plan().steps.iter().flat_map(|s| s.commands.iter().map(|c| c.shown())).collect();
        let drop_in = written.iter().find(|c| c.starts_with(&format!("write {DROP_IN}"))).cloned().unwrap_or_default();
        assert!(drop_in.contains("cname=nas.home.arpa,printer.home.arpa"), "{drop_in}");
        assert!(drop_in.contains("txt-record=home.arpa,\"the family network\""), "{drop_in}");
        assert!(says(typed("cname www.example.com printer.home.arpa").problems()).contains("not in the local domain"));
        assert!(lookup.page().labels().contains(&"Other records"), "the page draws the records card");
    }

    #[test]
    fn on_the_recorded_board_the_home_address_is_refused_as_a_server() {
        let lookup = crate::simulated::test_board::adopted(concept());
        let proposal = lookup.propose(&[("servers".to_string(), "10.77.0.1".to_string())]);
        assert!(says(proposal.problems()).contains("10.77.0.1 is the router's own address"), "{:?}", proposal.problems());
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
        assert!(text.contains("\nlocal=/home.arpa/\ndomain=home.arpa\ncache-size=1000\nstop-dns-rebind\nrebind-domain-ok=/home.arpa/ts.net/\nno-resolv\nserver=9.9.9.9\nserver=2620:fe::fe\n"));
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
    fn a_server_for_one_domain_reads_back_and_never_takes_a_whole_top_level_domain_or_the_local_one() {
        assert_eq!(parse_domain_server("corp.example 10.8.0.53").map(|d| d.line()), Ok("corp.example 10.8.0.53".to_string()));
        for bad in ["corp.example", "corp.example 10.8.0.53 x", "-corp.example 10.8.0.53", "corp.example nowhere"] {
            assert!(parse_domain_server(bad).is_err(), "{bad:?}");
        }
        let mut problems = Vec::new();
        let s = Settings {
            domain_servers: read_lines(
                "com 10.8.0.53\nlab.home.arpa 10.8.0.53\nvpn.internal 10.8.0.53\ncorp.example 0.0.0.0\ncorp.example 10.8.0.54",
                "domain_servers",
                parse_domain_server,
                &mut problems,
            ),
            ..Settings::default()
        };
        let all = says(&check_settings(&s, &seen()));
        assert!(all.contains("com is a whole top-level domain"), "{all}");
        assert!(all.contains("lab.home.arpa holds the local domain"), "{all}");
        assert!(!all.contains("vpn.internal"), "a name under internal is private: {all}");
        assert!(all.contains("0.0.0.0 is not one server's address") && all.contains("corp.example is listed twice"), "{all}");
    }

    #[test]
    fn servers_for_one_domain_and_the_firefox_signal_are_written_for_both_ways_and_read_back() {
        let mut s = settings("9.9.9.9", "");
        s.domain_servers = vec![DomainServer {
            domain: DomainName::parse("corp.example").unwrap_or_else(|e| panic!("{e}")),
            address: "10.8.0.53".parse().unwrap_or(IpAddr::from([0, 0, 0, 0])),
        }];
        s.forced_dns = true;
        let text = drop_in_text(&s, &upstream::plain_servers(&s));
        assert!(text.contains("\nlocal=/use-application-dns.net/\nserver=/corp.example/10.8.0.53\nno-resolv\nserver=9.9.9.9\n"), "{text}");
        let back = read_drop_in(&text, None);
        assert_eq!((back.domain_servers, back.servers.len()), (s.domain_servers.clone(), 1));
        let dot = drop_in_text(&s, &[]);
        assert!(!super::dnsmasq_common::names_plain_servers(&dot), "a per-domain server is not the plain way's upstream");
    }

    #[test]
    fn local_names_answer_with_and_without_the_domain() {
        let text = hosts_text(&settings("", "printer 10.77.0.50\nnas fd00::5"));
        assert!(text.ends_with("10.77.0.50 printer.home.arpa printer\nfd00::5 nas.home.arpa nas\n"), "{text}");
        assert_eq!(read_hosts(&text).len(), 2);
    }

    #[test]
    fn the_metrics_say_forced_dns_is_not_known_without_the_rules_and_never_off_by_guess() {
        let unread = metrics(&Settings::default(), &Seen::default());
        let forced = unread.iter().find(|m| m.id == "forced_dns").map(|m| m.reading.clone());
        assert!(matches!(&forced, Some(Reading::Unknown(why)) if why.contains("root")), "{forced:?}");
        let off = Seen {
            rules_read: true,
            answers_on: Some("10.77.0.1 on br-wick".into()),
            other_networks: vec!["br-guest".into()],
            ..Seen::default()
        };
        let all = metrics(&Settings::default(), &off);
        let forced = all.iter().find(|m| m.id == "forced_dns").map(|m| m.reading.text()).unwrap_or_default();
        assert!(forced.starts_with("off"), "{forced}");
        assert_eq!(all.iter().find(|m| m.id == "networks_answered").map(|m| m.reading.clone()), Some(Reading::Count(2)));
        let on = Seen { forced_running: true, written: Some(Settings { forced_dns: true, ..Settings::default() }), ..off };
        let forced = metrics(&Settings::default(), &on).into_iter().find(|m| m.id == "forced_dns").map(|m| m.reading);
        assert!(matches!(forced, Some(Reading::State { good: Some(true), .. })));
    }
}
