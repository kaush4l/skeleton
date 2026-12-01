//! What both of name lookup's ways tell NetworkManager's dnsmasq, and read
//! back from it: the drop-in (`dnsmasq-shared.d/wick-name-lookup.conf`),
//! the local names file (`hosts.d/name-lookup`), the looks both ways ask,
//! and the plan steps that write them.
//!
//! Why a file of its own (docs/judging CD-04): the two ways differ only in
//! where dnsmasq sends what it cannot answer. Each way hands in those lines
//! itself (`upstream`): the plain-DNS way its `no-resolv` and `server=`
//! lines, the DNS-over-TLS way none. A third way brings its own lines and
//! adds no case here.
//!
//! Expert terms: dnsmasq drop-in configuration (`conf-dir`), `addn-hosts`
//! style hosts files, `dnsmasq --test` before a restart.

use std::net::IpAddr;

use wick_core::{Answer, Answers, Command, Look, Step};

use super::{LocalName, Seen, Server, Settings, CHECK_COPY, DROP_IN, HOME_ARPA, HOSTS_FILE, NAMES_REMEMBERED};
use crate::net::{DomainName, HostName};
use crate::programs::dnsmasq::{self, SharedHome};
use crate::programs::{hostname, resolvectl};

/// This job's dnsmasq drop-in. Every value is a checked type or a number.
///
/// - `domain-needed`: never forward a name without a dot;
/// - `bogus-priv`: answer reverse lookups of private ranges locally (RFC 6303);
/// - `local=/<domain>/` and `domain=<domain>`: the local domain is answered
///   here and never forwarded (RFC 8375), and devices that ask for an
///   address get it handed out;
/// - `cache-size=`: how many names are remembered;
/// - `stop-dns-rebind` and `rebind-domain-ok=/a/b/`: rebinding protection
///   and its exceptions;
/// - then the lines the way in use hands in for where unanswered questions
///   go (`upstream`): the plain-DNS way's `no-resolv` and `server=` lines,
///   or none, so dnsmasq asks the router's own resolver as
///   `/etc/resolv.conf` says (the DNS-over-TLS way). A new way hands in its
///   own lines and needs no change here.
pub fn drop_in_text(s: &Settings, upstream: &[String]) -> String {
    let domain = s.domain();
    let mut lines = vec![
        "# Written by wick-router (name lookup). wickd rewrites it; change it on the Name lookup page.".to_string(),
        "domain-needed".into(),
        "bogus-priv".into(),
        format!("local=/{domain}/"),
        format!("domain={domain}"),
        format!("cache-size={}", s.tuning.get(&NAMES_REMEMBERED)),
    ];
    if s.rebinding_protection {
        lines.push("stop-dns-rebind".into());
        if !s.rebinding_exceptions.is_empty() {
            let domains: Vec<&str> = s.rebinding_exceptions.iter().map(DomainName::as_str).collect();
            lines.push(format!("rebind-domain-ok=/{}/", domains.join("/")));
        }
    }
    lines.extend(upstream.iter().cloned());
    lines.join("\n") + "\n"
}

/// Read a drop-in this job wrote back into settings (the local names come
/// from the hosts file; parameters other than the cache are not in it).
pub fn read_drop_in(text: &str, hosts: Option<&str>) -> Settings {
    let mut s = Settings::default();
    for line in text.lines().map(str::trim) {
        if let Some(domain) = line.strip_prefix("domain=") {
            s.local_domain = DomainName::parse(domain).ok().filter(|d| d.as_str() != HOME_ARPA);
        } else if let Some(size) = line.strip_prefix("cache-size=").and_then(|v| v.parse::<i64>().ok()) {
            s.tuning.set(&NAMES_REMEMBERED, size);
        } else if line == "stop-dns-rebind" {
            s.rebinding_protection = true;
        } else if let Some(domains) = line.strip_prefix("rebind-domain-ok=") {
            s.rebinding_exceptions = domains.split('/').filter(|d| !d.is_empty()).filter_map(|d| DomainName::parse(d).ok()).collect();
        } else if let Some(Ok(address)) = line.strip_prefix("server=").map(str::parse::<IpAddr>) {
            s.servers.push(Server { address, name: None });
        }
    }
    s.local_names = hosts.map(read_hosts).unwrap_or_default();
    s
}

/// The local names file: `<address> <name>.<domain> <name>` per name.
pub fn hosts_text(s: &Settings) -> String {
    let domain = s.domain();
    let entries: Vec<(IpAddr, Vec<DomainName>)> = s
        .local_names
        .iter()
        .filter_map(|l| {
            let full = DomainName::parse(&format!("{}.{domain}", l.name)).ok()?;
            let bare = DomainName::parse(l.name.as_str()).ok()?;
            Some((l.address, vec![full, bare]))
        })
        .collect();
    dnsmasq::hosts_text("Written by wick-router (name lookup). Local names; change them on the Name lookup page.", &entries)
}

/// Read the local names file back: the last name of each line is the bare
/// name this job wrote.
pub(super) fn read_hosts(text: &str) -> Vec<LocalName> {
    dnsmasq::parse_hosts(text)
        .into_iter()
        .filter_map(|(address, names)| {
            let name = HostName::parse(names.last()?.as_str()).ok()?;
            Some(LocalName { name, address })
        })
        .collect()
}

/// What both ways need from the machine about dnsmasq.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct DnsmasqFacts {
    pub home: SharedHome,
    /// This job's drop-in and hosts file as they are now.
    pub drop_in: Option<String>,
    pub hosts: Option<String>,
}

/// The questions both ways ask: the shared home network, this job's two
/// files, the router's resolver and its own names.
pub fn dnsmasq_looks(profile: &str) -> Vec<Look> {
    let mut looks = dnsmasq::shared_home_looks(profile);
    looks.extend([
        Look::file(DROP_IN),
        Look::file(HOSTS_FILE),
        resolvectl::status(),
        hostname::look(),
        Look::file(crate::net::ADMIN_NAMES_FILE),
    ]);
    looks
}

/// Read what both ways ask into the job's facts and the dnsmasq facts.
pub fn see_dnsmasq(answers: &Answers, profile: &str) -> (Seen, DnsmasqFacts) {
    let home = dnsmasq::see_shared_home(answers, profile);
    let mut seen = Seen { notes: home.notes.clone(), ..Seen::default() };
    if let (Some(bridge), Some(cidr)) = (&home.bridge, home.home) {
        let v6: Vec<String> = home.home_v6.iter().map(ToString::to_string).collect();
        let also = if v6.is_empty() {
            " (no IPv6 address there: the Next-generation addresses page gives one)".to_string()
        } else {
            format!(" and {} (IPv6, announced to devices by the Next-generation addresses page)", v6.join(", "))
        };
        seen.answers_on = Some(format!("{} on {bridge}{also}; the home network only", cidr.address));
    }
    let mut file = |path: &str| match answers.get(&Look::file(path)) {
        Some(Answer::Text(text)) => Some(text.clone()),
        Some(Answer::Failed(why)) => {
            seen.notes.push(format!("{path} could not be read: {why}"));
            None
        }
        _ => None,
    };
    let facts = DnsmasqFacts { drop_in: file(DROP_IN), hosts: file(HOSTS_FILE), home };
    seen.written = facts.drop_in.as_deref().map(|text| read_drop_in(text, facts.hosts.as_deref()));
    match answers.get(&resolvectl::status()) {
        Some(Answer::Text(text)) => match resolvectl::parse_status(text) {
            Ok(status) => {
                seen.encrypted = status.global.dns_over_tls();
                seen.routed_domains = status.links.iter().flat_map(resolvectl::Block::routing_domains).collect();
                let servers: Vec<String> = status
                    .global
                    .servers
                    .iter()
                    .cloned()
                    .chain(status.default_links().map(|l| format!("{} ({})", l.servers.join(" "), l.name)))
                    .collect();
                seen.forwards_to = Some(if servers.is_empty() {
                    "the router's own resolver (127.0.0.53), which knows no server yet".to_string()
                } else {
                    format!("the router's own resolver (127.0.0.53), which asks {}", servers.join(", "))
                });
            }
            Err(why) => seen.notes.push(why),
        },
        Some(Answer::Failed(why)) => seen.notes.push(format!("The router's resolver could not be asked: {why}")),
        _ => {}
    }
    seen.router_names = hostname::router_names(answers.text(&hostname::look()));
    seen.admin_names = crate::net::admin_names(answers.text(&Look::file(crate::net::ADMIN_NAMES_FILE)));
    (seen, facts)
}

/// The dnsmasq part of a plan, for either way: the local names file
/// (dnsmasq re-reads it by itself; rated high in the declaration, WB2-13),
/// then, when the drop-in changes or
/// the shared folders are not on yet, one high-impact step that checks the
/// new drop-in, writes it, and restarts the home network once.
pub fn dnsmasq_steps(new: &Settings, upstream: &[String], facts: &DnsmasqFacts) -> Vec<Step> {
    let mut steps = Vec::new();
    let hosts = hosts_text(new);
    let hosts_changes = facts.hosts.as_deref() != Some(hosts.as_str()) && !(facts.hosts.is_none() && new.local_names.is_empty());
    if hosts_changes {
        steps.push(Step::new("Write the local names into wick's dnsmasq folder").run(Command::write_file(HOSTS_FILE, hosts)));
    }
    let drop_in = drop_in_text(new, upstream);
    let drop_in_changes = facts.drop_in.as_deref() != Some(drop_in.as_str());
    // Local names need the shared folders on; without them dnsmasq never
    // reads the file.
    let folders_needed = !facts.home.ready() && (hosts_changes || !new.local_names.is_empty());
    if drop_in_changes || folders_needed {
        let mut step =
            Step::new(format!("Check and write the name server's settings, then restart the home network ({})", facts.home.profile))
                .run(Command::write_file(CHECK_COPY, drop_in.clone()))
                .run(Command::program("dnsmasq", &["--test", &format!("--conf-file={CHECK_COPY}")]));
        if !facts.home.ready() {
            for command in dnsmasq::folder_commands() {
                step = step.run(command);
            }
        }
        step = step.run(Command::write_file(DROP_IN, drop_in));
        for command in facts.home.restart_commands() {
            step = step.run(command);
        }
        for command in facts.home.restart_commands() {
            step = step.undo(command);
        }
        steps.push(step.notice(
            "The home network restarts so its name server reads the new settings: every device drops for a few seconds, and Wi-Fi devices too, because the access point is restarted to rejoin the bridge. Names are not answered for those seconds.",
        ));
    }
    steps
}
