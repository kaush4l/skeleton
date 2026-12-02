//! A small checker for the dnsmasq files wick writes: would each network's
//! dnsmasq start with them, and can wick read them back?
//!
//! In plain words: NetworkManager starts one dnsmasq for each network it
//! shares, and every one of them reads every file in the same folder
//! (`/etc/NetworkManager/dnsmasq-shared.d`). A line that is fine for the
//! home network can stop the guest network's dnsmasq (round-3 judging
//! NW3-03: `listen-address` of the home network's IPv6 address). dnsmasq is
//! not on the machine that builds wick, and `dnsmasq --test` does not catch
//! everything (NW3-07: DNSSEC with a small cache passes it, then stops
//! dnsmasq). So the tests build every file wick's jobs write into that
//! folder, from their plans on the recorded board, and check them here, one
//! network at a time, against the rules below.
//!
//! The rules, for the options wick writes (dnsmasq(8), 2.90):
//!
//! - every line is a comment (`#` first) or `option` or `option=value`,
//!   the option one dnsmasq knows and wick writes, with a value exactly when
//!   it takes one, and nothing after the value that looks like a comment
//!   (wick reads values back whole);
//! - an option that dnsmasq takes once (`cache-size`, `domain`, a switch)
//!   appears once across all the files one dnsmasq reads;
//! - a line that changes where dnsmasq listens is never written, except
//!   `listen-address`, which must be an address on that network: another
//!   network's address is taken by that network's dnsmasq, and this one
//!   would stop; and `interface`/`no-dhcp-interface` of Tailscale's
//!   interface only (the blocklist on the tailnet), which only one network's
//!   dnsmasq may read, so the blocklist writes it only while the home
//!   network is the only one;
//! - a DHCP option or range names the network it is for (`tag:<bridge>`,
//!   `constructor:<bridge>`), and an announcement setting its bridge
//!   (`ra-param=<bridge>,...`), so it does nothing elsewhere;
//! - with `dnssec`, `cache-size` is at least 150 (dnsmasq stops otherwise).
//!
//! What it does not do: run dnsmasq. Whether dnsmasq 2.90 takes each file
//! is to be confirmed on the board (round-3 fixes record).

use std::net::IpAddr;

use crate::net::is_interface_name;

/// How often one dnsmasq may be given an option, and whether it takes a
/// value.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    /// A switch: no value, once.
    Switch,
    /// A value, once (`cache-size=150`).
    Once,
    /// A value, as many lines as needed (`server=9.9.9.9`).
    Many,
}

/// The options wick's files hold, and how dnsmasq takes each.
const KNOWN: &[(&str, Kind)] = &[
    // wick.conf: the shared folders (A24) and the wpad guard.
    ("hostsdir", Kind::Many),
    ("dhcp-hostsdir", Kind::Many),
    ("dhcp-name-match", Kind::Many),
    ("dhcp-ignore-names", Kind::Many),
    // Name lookup.
    ("domain-needed", Kind::Switch),
    ("bogus-priv", Kind::Switch),
    ("local", Kind::Many),
    ("domain", Kind::Once),
    ("cache-size", Kind::Once),
    ("stop-dns-rebind", Kind::Switch),
    ("rebind-domain-ok", Kind::Many),
    ("server", Kind::Many),
    ("no-resolv", Kind::Switch),
    ("dnssec", Kind::Switch),
    ("trust-anchor", Kind::Many),
    // Name lookup's other records (F-18): one line a record, names in the
    // local domain only (`jobs/name_lookup/records.rs` checks that).
    ("cname", Kind::Many),
    ("mx-host", Kind::Many),
    ("srv-host", Kind::Many),
    ("txt-record", Kind::Many),
    // IPv6 at home.
    ("enable-ra", Kind::Switch),
    ("dhcp-range", Kind::Many),
    ("ra-param", Kind::Many),
    ("listen-address", Kind::Many),
    // The address pool's options and no-pool drop-ins (read, not written,
    // by the jobs this checker serves).
    ("dhcp-option", Kind::Many),
    ("dhcp-ignore", Kind::Many),
    ("dhcp-boot", Kind::Many),
    // Access rules.
    ("nftset", Kind::Many),
    // The blocklist, while the owner counts what is turned away.
    ("log-queries", Kind::Switch),
    // The blocklist on the tailnet: names answered on Tailscale's interface.
    ("interface", Kind::Many),
    ("no-dhcp-interface", Kind::Many),
];

/// The least cache dnsmasq takes with DNSSEC on (its `CACHESIZ`).
const DNSSEC_LEAST_CACHE: u32 = 150;

/// The most names dnsmasq remembers (its hard limit).
const MOST_CACHE: u32 = 10_000;

/// One option line as dnsmasq would read it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OptionLine {
    pub key: String,
    pub value: Option<String>,
}

/// One network's dnsmasq: its bridge and the router's addresses on it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Network {
    pub bridge: String,
    pub addresses: Vec<IpAddr>,
}

/// Read one file's option lines. `Err` with a sentence for each line
/// dnsmasq would refuse or wick could not read back.
pub fn read(text: &str) -> Result<Vec<OptionLine>, Vec<String>> {
    let mut lines = Vec::new();
    let mut problems = Vec::new();
    for (number, line) in text.lines().enumerate() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        match read_line(line) {
            Ok(option) => lines.push(option),
            Err(why) => problems.push(format!("line {}: \"{line}\": {why}", number + 1)),
        }
    }
    if problems.is_empty() {
        Ok(lines)
    } else {
        Err(problems)
    }
}

/// One option line: a known option, a value exactly when it takes one.
fn read_line(line: &str) -> Result<OptionLine, String> {
    if line != line.trim() {
        return Err("spaces around the line".into());
    }
    let (key, value) = match line.split_once('=') {
        Some((key, value)) => (key, Some(value)),
        None => (line, None),
    };
    let Some((_, kind)) = KNOWN.iter().find(|(known, _)| *known == key) else {
        return Err(format!("\"{key}\" is not an option wick writes"));
    };
    match (kind, value) {
        (Kind::Switch, Some(_)) => return Err(format!("{key} takes no value")),
        (Kind::Once | Kind::Many, None | Some("")) => return Err(format!("{key} needs a value")),
        _ => {}
    }
    if value.is_some_and(|v| v.contains(" #") || v.contains('\t') || v != v.trim()) {
        return Err("a comment or spaces after the value: a comment goes on a line of its own".into());
    }
    Ok(OptionLine { key: key.to_string(), value: value.map(str::to_string) })
}

/// Everything one network's dnsmasq would refuse, or that would stop it,
/// in the files it reads (each a path and its text).
pub fn network_problems(network: &Network, files: &[(&str, &str)]) -> Vec<String> {
    let mut problems = Vec::new();
    let mut options: Vec<(String, OptionLine)> = Vec::new();
    for (path, text) in files {
        match read(text) {
            Ok(lines) => options.extend(lines.into_iter().map(|line| (path.to_string(), line))),
            Err(found) => problems.extend(found.into_iter().map(|why| format!("{path}, {why}"))),
        }
    }
    for (key, kind) in KNOWN.iter().filter(|(_, kind)| *kind != Kind::Many) {
        let count = options.iter().filter(|(_, o)| o.key == *key).count();
        if count > 1 {
            problems.push(format!("{key} is given {count} times (kind {kind:?}); dnsmasq takes it once"));
        }
    }
    for (path, option) in &options {
        if let Some(why) = option_problem(network, option) {
            problems.push(format!("{path}: {}={}: {why}", option.key, option.value.as_deref().unwrap_or_default()));
        }
    }
    let cache = options.iter().find(|(_, o)| o.key == "cache-size").and_then(|(_, o)| o.value.as_deref()?.parse::<u32>().ok());
    if options.iter().any(|(_, o)| o.key == "dnssec") && cache.unwrap_or(DNSSEC_LEAST_CACHE) < DNSSEC_LEAST_CACHE {
        problems.push(format!("dnssec with cache-size below {DNSSEC_LEAST_CACHE}: dnsmasq stops at start"));
    }
    problems
}

/// What is wrong with one option for this network, if anything.
fn option_problem(network: &Network, option: &OptionLine) -> Option<String> {
    let value = option.value.as_deref().unwrap_or_default();
    match option.key.as_str() {
        "listen-address" => match value.parse::<IpAddr>() {
            Ok(address) if network.addresses.contains(&address) => None,
            Ok(address) => Some(format!(
                "{address} is not {}'s address: that network's dnsmasq holds it, so this one could not listen there and would stop",
                network.bridge
            )),
            Err(_) => Some("not one address".into()),
        },
        "interface" | "no-dhcp-interface" => (value != crate::programs::dnsmasq::TAILSCALE_INTERFACE)
            .then(|| format!("only {} may be named: another interface could be the uplink", crate::programs::dnsmasq::TAILSCALE_INTERFACE)),
        "cache-size" => match value.parse::<u32>() {
            Ok(size) if size <= MOST_CACHE => None,
            _ => Some(format!("not a number from 0 to {MOST_CACHE}")),
        },
        "dhcp-option" | "dhcp-ignore" => names_a_network(value, "tag:"),
        "dhcp-range" => names_a_network(value, "constructor:").and_then(|_| names_a_network(value, "tag:")),
        "ra-param" => {
            let bridge = value.split(',').next().unwrap_or_default();
            (!is_interface_name(bridge)).then(|| "does not start with the bridge it is for".to_string())
        }
        "server" => server_problem(value),
        "local" | "rebind-domain-ok" => (!(value.starts_with('/') && value.ends_with('/'))).then(|| "not /domain/.../".to_string()),
        "domain" => (value.contains(',') || value.contains('/')).then(|| "more than one domain".to_string()),
        "nftset" => (!value.starts_with('/') || !value.contains("#inet#")).then(|| "not /domains/4#inet#table#set...".to_string()),
        _ => None,
    }
}

/// `None` when the value names one network with `marker` (`tag:br-wick,`
/// or `constructor:br-wick,`); otherwise why not.
fn names_a_network(value: &str, marker: &str) -> Option<String> {
    let named = value.split(',').filter_map(|part| part.strip_prefix(marker)).any(is_interface_name);
    (!named).then(|| format!("names no network ({marker}<bridge>), so every network's dnsmasq would use it"))
}

/// `server=9.9.9.9` or `server=/corp.example/10.8.0.53`.
fn server_problem(value: &str) -> Option<String> {
    let address = match value.strip_prefix('/') {
        Some(rest) => rest.rsplit_once('/').map_or("", |(_, address)| address),
        None => value,
    };
    address.parse::<IpAddr>().is_err().then(|| "not an address, or /domain/address".to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::concept::Concept;
    use crate::jobs::blocklist::build::{self, tests::Memory, Files, Mode};
    use crate::machine::Machine;
    use crate::programs::dnsmasq;
    use crate::simulated::test_board::Board;
    use wick_core::{Answer, Command, Look, Proposal, WayAbout};

    fn home() -> Network {
        let addresses = ["10.77.0.1", "fd4a:7f13:c290::1"].iter().filter_map(|a| a.parse().ok()).collect();
        Network { bridge: "br-wick".into(), addresses }
    }

    fn guest() -> Network {
        Network { bridge: "br-guest".into(), addresses: ["10.78.0.1"].iter().filter_map(|a| a.parse().ok()).collect() }
    }

    #[test]
    fn a_line_must_be_a_known_option_with_a_value_exactly_when_it_takes_one() {
        assert!(read("# a comment\ndomain-needed\ncache-size=150\nserver=9.9.9.9\n").is_ok());
        for bad in ["domain-needed=yes", "cache-size", "cache-size=", "conf-dir=/tmp", "cache-size=150 # remember", " server=9.9.9.9"] {
            assert!(read(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn the_other_records_of_name_lookup_are_known_options() {
        // What `jobs/name_lookup/records.rs` writes (F-18): one line a record.
        let file = concat!(
            "cname=nas.home.arpa,printer.home.arpa\n",
            "mx-host=home.arpa,mail.home.arpa,10\n",
            "srv-host=_ipp._tcp.home.arpa,printer.home.arpa,631,0,0\n",
            "txt-record=home.arpa,\"v=spf1 -all\"\n",
        );
        assert!(read(file).is_ok(), "{:?}", read(file).err());
        // Each may appear many times: a home has more than one other name.
        assert!(read("cname=a.home.arpa,b.home.arpa\ncname=c.home.arpa,b.home.arpa\n").is_ok());
        // A record line still cannot carry another option in with it.
        assert!(read("cname=a.home.arpa,b.home.arpa\nconf-dir=/tmp\n").is_err());
    }

    #[test]
    fn one_network_cannot_listen_on_another_networks_address() {
        let file = "listen-address=fd4a:7f13:c290::1\n";
        assert!(network_problems(&home(), &[("wick-ipv6.conf", file)]).is_empty());
        let guest_says = network_problems(&guest(), &[("wick-ipv6.conf", file)]).join(" | ");
        assert!(guest_says.contains("is not br-guest's address") && guest_says.contains("would stop"), "{guest_says}");
    }

    #[test]
    fn a_dhcp_option_or_range_must_name_its_network_and_once_options_appear_once() {
        let untagged = network_problems(&home(), &[("x", "dhcp-option=option6:dns-server,[fd4a:7f13:c290::1]\n")]);
        assert!(untagged.join("").contains("names no network"), "{untagged:?}");
        assert!(network_problems(&home(), &[("x", "dhcp-option=tag:br-wick,option6:dns-server,[fd4a:7f13:c290::1]\n")]).is_empty());
        assert!(network_problems(&home(), &[("x", "dhcp-range=::,constructor:br-wick,ra-only,64,2700\n")]).is_empty());
        let twice = network_problems(&home(), &[("a", "cache-size=150\n"), ("b", "cache-size=300\n")]);
        assert!(twice.join("").contains("cache-size is given 2 times"), "{twice:?}");
        let small = network_problems(&home(), &[("a", "dnssec\ncache-size=0\n")]);
        assert!(small.join("").contains("dnssec with cache-size below 150"), "{small:?}");
    }

    // ---- Every file wick's jobs write into the shared folder ------------

    /// The text of every file a proposal's plan writes under `folder`.
    fn written(proposal: &Proposal, folder: &str) -> Vec<(String, String)> {
        let commands = proposal.plan().steps.iter().flat_map(|step| step.commands.iter());
        commands
            .filter_map(|command| match command {
                Command::WriteFile { path, content, .. } if path.starts_with(folder) => Some((path.clone(), content.clone())),
                _ => None,
            })
            .collect()
    }

    /// The job on this board, whose blocklist summary is what `wickd
    /// blocklist-summary` says of [`downloads`] (the blocklist reads its
    /// downloads only through the summary, round-4 S-1).
    fn concept_on(mut concept: Concept, board: &Board) -> Concept {
        let mut answer = |way: &WayAbout, look: &Look| match look {
            _ if crate::jobs::blocklist::dnsmasq_hosts::summary_asks(look).is_some() => Answer::Text(build::summary(&downloads(), &[])),
            _ => board.look(way, look),
        };
        concept.probe(&|thing| board.has(thing));
        concept.adopt(&mut answer);
        concept.look(&mut answer);
        concept
    }

    fn propose(concept: &Concept, typed: &[(&str, &str)]) -> Proposal {
        let typed: Vec<(String, String)> = typed.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect();
        let proposal = concept.propose(&typed);
        assert!(proposal.is_ready(), "{:?}", proposal.problems());
        proposal
    }

    const SHARED: &str = "/etc/NetworkManager/dnsmasq-shared.d/";

    /// The board as recorded, or with a guest network beside the home one.
    fn board(with_guest: bool) -> Board {
        if with_guest {
            Board::recorded().with_guest_network()
        } else {
            Board::recorded()
        }
    }

    /// Two lists downloaded for the blocklist (synthetic): OISD's wildcard
    /// list and StevenBlack's hosts list.
    fn downloads() -> Memory {
        Memory::with(&[
            ("/var/lib/wick-blocklist/oisd-small.download", "# Title: oisd small\ntracker.example\nads.example.org\n"),
            (
                "/var/lib/wick-blocklist/stevenblack.download",
                "# Title: StevenBlack\n0.0.0.0 ads.example.com\n0.0.0.0 tracker.example.net\n",
            ),
        ])
    }

    /// The files the blocklist's plan leaves under `folder`, its build run
    /// on the downloads as the root helper would run it.
    fn built(proposal: &Proposal, folder: &str) -> Vec<(String, String)> {
        let files = downloads();
        for command in proposal.plan().steps.iter().flat_map(|s| &s.commands) {
            let _ = match command {
                Command::WriteFile { path, content, .. } => files.write(path, content),
                Command::Run { args, .. } if args.first().is_some_and(|a| a == "blocklist-build") => {
                    let mode = if args.get(1).is_some_and(|a| a == "wildcard") { Mode::Wildcard } else { Mode::Exact };
                    build::build(mode, &files).map(|_| ())
                }
                _ => Ok(()),
            };
        }
        let all = files.0.borrow().clone();
        all.into_iter().filter(|(path, _)| path.starts_with(folder)).collect()
    }

    /// Every file name lookup, the blocklist and access rules write into
    /// the shared folder, with their switches on, and wick's own drop-in.
    fn files_of_every_job(with_guest: bool) -> Vec<(String, String)> {
        let board = board(with_guest);
        let names = concept_on(crate::jobs::name_lookup::concept(), &board);
        let names = propose(
            &names,
            &[("servers", "9.9.9.9 dns.quad9.net"), ("dnssec", "on"), ("forced_dns", "on"), ("domain_servers", "corp.example 10.8.0.53")],
        );
        let blocklist = propose(&concept_on(crate::jobs::blocklist::concept(), &board), &[("list_oisd_small", "on")]);
        let access = concept_on(crate::jobs::access_rules::concept(), &board);
        let access = propose(&access, &[("sites", "homework 02:00:00:00:00:0d video.example")]);
        let mut files = vec![(dnsmasq::DROP_IN.to_string(), dnsmasq::drop_in())];
        for proposal in [&names, &access] {
            files.extend(written(proposal, SHARED).into_iter().filter(|(path, _)| path != dnsmasq::DROP_IN));
        }
        files.extend(built(&blocklist, SHARED));
        files
    }

    fn as_refs(files: &[(String, String)]) -> Vec<(&str, &str)> {
        files.iter().map(|(path, text)| (path.as_str(), text.as_str())).collect()
    }

    /// The file IPv6 at home writes on the recorded board, turned on.
    fn ipv6_file() -> (String, String) {
        let board = board(false);
        let ipv6 = propose(&concept_on(crate::jobs::ipv6::concept(), &board), &[("enabled", "on"), ("dhcpv6", "stateless")]);
        written(&ipv6, SHARED).pop().unwrap_or_else(|| panic!("IPv6 writes its drop-in"))
    }

    /// NW3-03 and the rule behind it: with only the home network, every
    /// file every job writes, IPv6's included, is one its dnsmasq takes.
    #[test]
    fn with_only_the_home_network_every_file_in_the_shared_folder_is_one_its_dnsmasq_takes() {
        let mut files = files_of_every_job(false);
        files.push(ipv6_file());
        assert!(files.len() >= 5, "wick.conf, name lookup, blocklist, access rules, IPv6: {files:?}");
        assert_eq!(network_problems(&home(), &as_refs(&files)), Vec::<String>::new());
    }

    /// With a guest network, each network's dnsmasq reads every file; each
    /// set is valid on its own for both, and IPv6's file (which the IPv6
    /// job refuses to write while a guest network exists) would not be.
    #[test]
    fn with_a_guest_network_each_networks_dnsmasq_takes_every_file_and_ipv6_is_why_it_is_refused() {
        let files = files_of_every_job(true);
        let home_without_ipv6 = Network { addresses: vec!["10.77.0.1".parse().unwrap_or(IpAddr::from([0, 0, 0, 0]))], ..home() };
        assert_eq!(network_problems(&home_without_ipv6, &as_refs(&files)), Vec::<String>::new());
        assert_eq!(network_problems(&guest(), &as_refs(&files)), Vec::<String>::new());
        let mut with_ipv6 = files.clone();
        with_ipv6.push(ipv6_file());
        let says = network_problems(&guest(), &as_refs(&with_ipv6)).join(" | ");
        assert!(says.contains("listen-address=fd4a:7f13:c290::1") && says.contains("would stop"), "{says}");
    }

    /// Round-4 K-2: the blocklist's drop-in with counting on (its
    /// `log-queries` switch) is one dnsmasq takes.
    #[test]
    fn the_blocklists_counting_drop_in_is_one_dnsmasq_takes() {
        let board = board(false);
        let blocklist = concept_on(crate::jobs::blocklist::concept(), &board);
        let counting = propose(&blocklist, &[("list_oisd_small", "on"), ("count_turned_away", "on")]);
        let files = built(&counting, SHARED);
        assert!(files.iter().any(|(_, text)| text.lines().any(|l| l == "log-queries")), "{files:?}");
        assert_eq!(network_problems(&home(), &as_refs(&files)), Vec::<String>::new());
    }

    /// The blocklist's Tailscale drop-in is one the home network's dnsmasq
    /// takes, and it never names the uplink.
    #[test]
    fn the_blocklists_tailscale_drop_in_is_one_dnsmasq_takes_and_names_only_tailscale() {
        let file = (dnsmasq::TAILSCALE_DROP_IN.to_string(), dnsmasq::tailscale_drop_in());
        assert_eq!(network_problems(&home(), &as_refs(&[file])), Vec::<String>::new());
        let uplink = (dnsmasq::TAILSCALE_DROP_IN.to_string(), "interface=wlx020000000a90\n".to_string());
        let says = network_problems(&home(), &as_refs(&[uplink])).join(" | ");
        assert!(says.contains("only tailscale0"), "{says}");
    }

    /// Every hosts file the jobs write reads back into the same entries.
    #[test]
    fn every_hosts_file_reads_back_line_for_line() {
        let board = board(false);
        let names = propose(&concept_on(crate::jobs::name_lookup::concept(), &board), &[("local_names", "printer 10.77.0.50")]);
        let blocklist = concept_on(crate::jobs::blocklist::concept(), &board);
        let blocklist = propose(&blocklist, &[("list_stevenblack", "on")]);
        for (path, text) in written(&names, dnsmasq::HOSTS_DIR).into_iter().chain(built(&blocklist, dnsmasq::HOSTS_DIR)) {
            let lines = text.lines().filter(|l| !l.trim().is_empty() && !l.starts_with('#')).count();
            assert_eq!(dnsmasq::parse_hosts(&text).len(), lines, "{path}: every line reads back");
        }
    }
}
