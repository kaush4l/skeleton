//! The blocklist job: names of ad and tracker servers get "nothing here".
//!
//! In plain words: many ads and trackers come from a few thousand known
//! names. Kind people keep lists of them. If the router answers "nothing
//! here" when a device asks for one of those names, the ad never loads, on
//! every device at home at once. Sometimes a list blocks something you need:
//! then you put that name on your own "allow" list, and it always wins.
//!
//! Expert terms: a DNS sinkhole. Listed names are answered with the
//! unspecified addresses `0.0.0.0` and `::` (both, or IPv6 would leak past
//! the block; StevenBlack's README explains why `0.0.0.0` rather than
//! `127.0.0.1`: it fails at once and reaches no local web server). The
//! lists are hosts-format (`0.0.0.0 ads.example.com`) or plain domains (one
//! name per line). Expert criterion: docs/standard.md H-06.
//!
//! The rules this job keeps (docs/research/networking-sources.md, section
//! 7):
//!
//! - **None is on by default**, and none is in the program: the lists are
//!   fetched at run time, by the owner's choice, from a small built-in
//!   catalogue ([`CATALOGUE`]) that shows each list's licence. Their terms
//!   differ (StevenBlack merges sources, some for non-commercial use only;
//!   OISD and Hagezi are GPL-3.0), which is why they are never bundled.
//! - **Fetching** is a plan step with the list's fixed HTTPS address, a size
//!   cap and a time limit (parameters). Nothing else can be fetched: each
//!   list's whole `curl` command is written out in the way's declaration.
//! - **The IP column of a hosts list is ignored.** A list could map
//!   `bank.example` to a stranger's address; this job only ever answers
//!   `0.0.0.0` and `::`.
//! - **Strict reading** ([`read_list`]): hosts lines and plain names, `#`
//!   and `!` comments ignored, every name a checked [`DomainName`] with at
//!   least two labels; anything else is refused and counted, never guessed.
//! - **A name means what its list says** ([`Matches`]): on StevenBlack's
//!   hosts list a name is that name only; on OISD's and Hagezi's wildcard
//!   lists it is that name and every name under it (`tracker.example`
//!   blocks `x.tracker.example` too). The way writes each kind where dnsmasq
//!   can honour it; a wildcard name that would cover something the router
//!   needs, or a name you allowed, is left out.
//! - **The allow list wins** (a name and everything under it), and so do the
//!   router's own needs ([`ROUTER_NEEDS`], the list sources and the DNS over
//!   TLS servers name lookup configured): they are never blocked, so a wrong
//!   list cannot cut the router off its time, updates or admin path.
//! - **Last known good**: a fetch writes only a download file nothing reads;
//!   the list dnsmasq reads changes only when a later plan has read and
//!   checked the download.
//! - **Refreshing on a timer** is two one-shot requests a schedule can
//!   drive: "Fetch the chosen lists again now" (`fetch_now`), then "Use the
//!   downloaded lists now" (`use_downloaded`). Each plan has the same shape
//!   every time, so the owner approves the timetable once.

pub mod dnsmasq_hosts;

use serde::{Deserialize, Serialize};
use wick_core::{Action, Changes, ColumnName, Field, FieldKind, Job, Node, Parameter, Problem, Status, Tuning};

use crate::net::DomainName;

pub const ABOUT: wick_core::About = wick_core::About {
    id: "blocklist",
    title: "Blocklist",
    expert: "DNS sinkhole (dnsmasq hosts files answering 0.0.0.0 and ::), fetched lists, allowlist",
    summary: "Names on a list get \"no such place\", so ads and trackers don't load.",
    parameters: &[LARGEST_DOWNLOAD, FETCH_TIME, MOST_NAMES, MOST_OWN_NAMES],
    guide: include_str!("../../../../../docs/manual/blocklist.md"),
    source: file!(),
    wickd: wick_core::FromWickd::NOTHING,
};

pub const LARGEST_DOWNLOAD: Parameter = Parameter {
    key: "largest_download_kib",
    label: "Largest list download",
    help: "A list bigger than this is not downloaded (curl stops at this size). wickd also reads at most answer_limit_kib (4096 KiB unless changed) of a download back.",
    unit: "KiB",
    default: 4096,
    min: 64,
    max: 65_536,
};

pub const FETCH_TIME: Parameter = Parameter {
    key: "fetch_seconds",
    label: "Longest a download may take",
    help: "A download still running after this long is stopped and the old list stays in use. wickd's own command time limit (20 s unless changed) also applies.",
    unit: "seconds",
    default: 15,
    min: 5,
    max: 300,
};

pub const MOST_NAMES: Parameter = Parameter {
    key: "most_blocked_names",
    label: "Most blocked names",
    help: "The most names the blocked list may hold. Each name costs about 47 bytes in the file dnsmasq reads (an IPv4 and an IPv6 answer), and wickd writes at most answer_limit_kib (4096 KiB unless changed) per file, so about 85,000 names fit; raise both together.",
    unit: "names",
    default: 85_000,
    min: 1_000,
    max: 2_000_000,
};

pub const MOST_OWN_NAMES: Parameter = Parameter {
    key: "most_own_names",
    label: "Most names in your own lists",
    help:
        "How many names your allow list and your block list may each hold. A form field also takes at most 16 KiB, about a thousand names.",
    unit: "names",
    default: 500,
    min: 1,
    max: 2_000,
};

/// One list the owner may choose. Each one's whole download command is in
/// the way's declaration ([`dnsmasq_hosts::WAY`]), so these addresses are
/// the only ones a plan can fetch.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct List {
    /// The settings name: `stevenblack`.
    pub id: &'static str,
    /// The form key of its toggle.
    pub key: &'static str,
    pub title: &'static str,
    /// Its licence and terms, as its authors state them (checked
    /// 2026-11-30; see the guide).
    pub licence: &'static str,
    pub url: &'static str,
    /// Its host, which is never blocked (the list must stay fetchable).
    pub host: &'static str,
    /// Where the download goes (nothing reads it until it is checked).
    pub download: &'static str,
    /// What its lines look like.
    pub format: &'static str,
    /// What one of its names blocks.
    pub matches: Matches,
}

/// What one name on a list blocks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Matches {
    /// That name only (hosts lists: `0.0.0.0 ads.example.com`).
    Exactly,
    /// That name and every name under it (wildcard lists, OISD's
    /// "domainswild2" and Hagezi's "wildcard" formats).
    AndBelow,
}

pub const STEVENBLACK_URL: &str = "https://raw.githubusercontent.com/StevenBlack/hosts/master/hosts";
pub const OISD_SMALL_URL: &str = "https://small.oisd.nl/domainswild2";
pub const HAGEZI_LIGHT_URL: &str = "https://cdn.jsdelivr.net/gh/hagezi/dns-blocklists@latest/wildcard/light-onlydomains.txt";

/// The lists this page offers. None is on by default.
pub const CATALOGUE: &[List] = &[
    List {
        id: "stevenblack",
        key: "list_stevenblack",
        title: "StevenBlack unified hosts (ads and malware)",
        licence: "MIT for the repository; it merges lists that keep their own terms, some of them for non-commercial use only",
        url: STEVENBLACK_URL,
        host: "raw.githubusercontent.com",
        download: "/var/lib/wick-blocklist/stevenblack.download",
        format: "hosts (0.0.0.0 name)",
        matches: Matches::Exactly,
    },
    List {
        id: "oisd-small",
        key: "list_oisd_small",
        title: "OISD small",
        licence: "GPL-3.0 (linked from the list's own header; the web site states no other terms)",
        url: OISD_SMALL_URL,
        host: "small.oisd.nl",
        download: "/var/lib/wick-blocklist/oisd-small.download",
        format: "wildcard domains (a name and everything under it)",
        matches: Matches::AndBelow,
    },
    List {
        id: "hagezi-light",
        key: "list_hagezi_light",
        title: "Hagezi Light",
        licence: "GPL-3.0",
        url: HAGEZI_LIGHT_URL,
        host: "cdn.jsdelivr.net",
        download: "/var/lib/wick-blocklist/hagezi-light.download",
        format: "wildcard domains (a name and everything under it)",
        matches: Matches::AndBelow,
    },
];

/// Names the router itself needs, never blocked, with everything under
/// them: its time servers and update servers (Ubuntu's), the connectivity
/// check NetworkManager uses on Ubuntu, and Tailscale (the board's admin
/// path, docs/architecture.md A25). The list sources are added from
/// [`CATALOGUE`], and the DNS over TLS servers from the machine.
pub const ROUTER_NEEDS: &[&str] = &[
    "ntp.ubuntu.com",
    "archive.ubuntu.com",
    "security.ubuntu.com",
    "ports.ubuntu.com",
    "changelogs.ubuntu.com",
    "connectivity-check.ubuntu.com",
    "api.snapcraft.io",
    "tailscale.com",
    "tailscale.io",
];

pub struct Blocklist;

/// What the owner wants. Stored as `blocklist.json`.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Settings {
    /// The chosen lists, by catalogue id.
    pub lists: Vec<ListChoice>,
    /// Names never blocked, with everything under them.
    pub allow: Vec<DomainName>,
    /// Names blocked whatever the lists say (each exactly).
    pub block: Vec<DomainName>,
    /// A request, not a setting: fetch the chosen lists again in this plan.
    /// Never stored, so it is off again after Keep.
    #[serde(skip)]
    pub fetch_now: bool,
    /// A request, not a setting: write the blocked names from the lists
    /// downloaded last, even when the file looks the same. With
    /// `fetch_now`, it makes a refresh that schedules can drive: one line
    /// fetches, a later one uses what was fetched (each plan is the same
    /// shape every time, so the owner approves it once).
    #[serde(skip)]
    pub use_downloaded: bool,
    #[serde(default)]
    pub tuning: Tuning,
}

/// A catalogue id. Only ids in [`CATALOGUE`] read, so a hand-edited file
/// cannot name a list (or an address) the page does not offer.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct ListChoice(String);

impl ListChoice {
    pub fn list(&self) -> Option<&'static List> {
        CATALOGUE.iter().find(|l| l.id == self.0)
    }
}

impl TryFrom<String> for ListChoice {
    type Error = String;
    fn try_from(id: String) -> Result<ListChoice, String> {
        if CATALOGUE.iter().any(|l| l.id == id) {
            Ok(ListChoice(id))
        } else {
            Err(format!("\"{}\" is not a list this page offers.", wick_core::plan::shown(&id, wick_core::plan::ECHO_MOST)))
        }
    }
}

impl From<ListChoice> for String {
    fn from(choice: ListChoice) -> String {
        choice.0
    }
}

impl Settings {
    pub fn chose(&self, list: &List) -> bool {
        self.lists.iter().any(|c| c.0 == list.id)
    }
}

/// One list's download, as read and checked.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Fetched {
    /// The names it blocks, sorted, each once, one per line (kept as one
    /// text rather than many small strings: a list of 80,000 names then
    /// costs about 2 MB, not 5).
    pub names: String,
    pub count: usize,
    /// Lines that were neither a comment nor a name, and were refused.
    pub refused: usize,
    pub bytes: usize,
}

/// What the machine is doing, as this job sees it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Seen {
    /// How many names dnsmasq answers with nothing now (`None`: no list
    /// file).
    pub blocking: Option<usize>,
    /// Each catalogue list's download, by id (`None`: not fetched).
    pub fetched: Vec<(&'static str, Option<Fetched>)>,
    /// Names the lists hold that are kept reachable because the router
    /// needs them.
    pub kept: Vec<String>,
    /// The blocklist's own files could be read: only then does "no list is
    /// in use" mean anything (round-2 board, BD-05).
    pub files_read: bool,
    /// The catalogue lists whose download is there but could not be read.
    pub unreadable: Vec<&'static str>,
    pub source: String,
    pub notes: Vec<String>,
}

impl Seen {
    pub fn fetched(&self, id: &str) -> Option<&Fetched> {
        self.fetched.iter().find(|(list, _)| *list == id).and_then(|(_, f)| f.as_ref())
    }
}

impl Job for Blocklist {
    type Settings = Settings;
    type Seen = Seen;

    fn about(&self) -> wick_core::About {
        ABOUT
    }

    fn page(&self, settings: &Settings, seen: &Seen) -> Node<Action> {
        draw_page(settings, seen)
    }

    fn fields(&self, s: &Settings) -> Vec<Field> {
        let most = usize::try_from(s.tuning.get(&MOST_OWN_NAMES)).unwrap_or(0);
        let mut fields: Vec<Field> = CATALOGUE
            .iter()
            .map(|list| {
                Field::new(
                    list.key,
                    &format!("Use {}", list.title),
                    &format!("{} list, {}", list.format, list.url),
                    &format!("Licence: {}. Fetched from {} when you apply.", list.licence, list.host),
                    FieldKind::Toggle,
                    if s.chose(list) { "on" } else { "off" },
                )
            })
            .collect();
        fields.extend([
            Field::new(
                "allow",
                "Names to allow",
                "allowlist (wins over every list)",
                "One name per line. It, and every name under it, is never blocked.",
                FieldKind::Lines { example: "example.com".into(), max_lines: most },
                s.allow.iter().map(DomainName::to_string).collect::<Vec<_>>().join("\n"),
            ),
            Field::new(
                "block",
                "Names to block",
                "own blocklist (exact names)",
                "One name per line, blocked whatever the lists say (unless it is also allowed).",
                FieldKind::Lines { example: "ads.example.com".into(), max_lines: most },
                s.block.iter().map(DomainName::to_string).collect::<Vec<_>>().join("\n"),
            ),
            Field::new(
                "fetch_now",
                "Fetch the chosen lists again now",
                "refresh: download again (staging copies, last-known-good kept)",
                "Downloads every chosen list again in this plan. Use the new copies with the next Apply, or with \"Use the downloaded lists now\".",
                FieldKind::Toggle,
                "off",
            ),
            Field::new(
                "use_downloaded",
                "Use the downloaded lists now",
                "rebuild the blocklist from the last download",
                "Writes the blocked names from the lists downloaded last, even if nothing seems to have changed. A schedule can fetch with one line and use what it fetched with a later one.",
                FieldKind::Toggle,
                "off",
            ),
        ]);
        fields.extend(s.tuning.fields(ABOUT.parameters));
        fields
    }

    fn take(&self, s: &mut Settings, changes: &Changes) -> Vec<Problem> {
        let mut problems = Vec::new();
        for list in CATALOGUE {
            match changes.get(list.key) {
                Some("on") if !s.chose(list) => s.lists.push(ListChoice(list.id.to_string())),
                Some("off") => s.lists.retain(|c| c.0 != list.id),
                _ => {}
            }
        }
        for (key, slot) in [("allow", &mut s.allow), ("block", &mut s.block)] {
            match changes.lines(key, |line| DomainName::parse(line.trim())) {
                Some(Ok(names)) => *slot = names,
                Some(Err(bad)) => problems.extend(bad),
                None => {}
            }
        }
        s.fetch_now = changes.get("fetch_now") == Some("on");
        s.use_downloaded = changes.get("use_downloaded") == Some("on");
        s.tuning.apply(changes, ABOUT.parameters);
        problems
    }

    fn check(&self, settings: &Settings, _seen: &Seen) -> Vec<Problem> {
        check_settings(settings)
    }

    fn check_file(&self, settings: &Settings) -> Vec<Problem> {
        settings.tuning.check(ABOUT.parameters)
    }
}

fn check_settings(s: &Settings) -> Vec<Problem> {
    let mut problems = Vec::new();
    let most = s.tuning.get(&MOST_OWN_NAMES);
    for (key, list) in [("allow", &s.allow), ("block", &s.block)] {
        if list.len() as i64 > most {
            problems.push(Problem::about(key, format!("At most {most} names (Most names in your own lists).")));
        }
    }
    for name in s.block.iter().filter(|n| n.labels() < 2) {
        problems.push(Problem::about(
            "block",
            format!("{name} is a whole top-level domain or a single name; block one name, like ads.example.com."),
        ));
    }
    for name in s.block.iter().filter(|n| router_needs(n, &[])) {
        problems.push(Problem::about(
            "block",
            format!("The router itself needs {name} (its time, updates, lists or admin path); it cannot be blocked."),
        ));
    }
    if s.fetch_now && s.use_downloaded {
        problems.push(Problem::about("use_downloaded", "Fetch first, then use what was fetched in a later plan: one at a time."));
    }
    if s.fetch_now && s.lists.is_empty() {
        problems.push(Problem::about("fetch_now", "No list is chosen, so there is nothing to fetch."));
    }
    problems
}

/// Is this name one the router itself needs? `also` holds names read from
/// the machine (the DNS over TLS servers).
pub fn router_needs(name: &DomainName, also: &[DomainName]) -> bool {
    needs(also).any(|needed| name.is_within(&needed))
}

/// Would blocking this name and everything under it block something the
/// router needs (`ubuntu.com` covers `ntp.ubuntu.com`)? Only for names on
/// a wildcard list ([`Matches::AndBelow`]).
pub fn covers_router_needs(name: &DomainName, also: &[DomainName]) -> bool {
    needs(also).any(|needed| needed.is_within(name) || name.is_within(&needed))
}

/// Every name the router needs: [`ROUTER_NEEDS`], the list sources, and
/// `also` (the DNS over TLS servers seen on the machine).
fn needs(also: &[DomainName]) -> impl Iterator<Item = DomainName> + '_ {
    let fixed = ROUTER_NEEDS.iter().chain(CATALOGUE.iter().map(|l| &l.host)).filter_map(|n| DomainName::parse(n).ok());
    fixed.chain(also.iter().cloned())
}

/// Read a downloaded list strictly. A line is a comment (`#` or `!`), a
/// hosts line (an address, then names; the address is ignored), or one
/// plain name. A name counts only if it is a [`DomainName`] with at least
/// two labels; `localhost`, `*.example.com`, `example.com/path` and every
/// other shape are refused and counted.
pub fn read_list(text: &str) -> Fetched {
    let mut names: Vec<String> = Vec::new();
    let mut refused = 0;
    for line in text.lines() {
        let line = line.split('#').next().unwrap_or_default().trim();
        if line.is_empty() || line.starts_with('!') {
            continue;
        }
        let words: Vec<&str> = line.split_whitespace().collect();
        let candidates: &[&str] = match words.as_slice() {
            [first, rest @ ..] if first.parse::<std::net::IpAddr>().is_ok() && !rest.is_empty() => rest,
            [one] => std::slice::from_ref(one),
            _ => {
                refused += 1;
                continue;
            }
        };
        for word in candidates {
            match DomainName::parse(word) {
                Ok(name) if name.labels() >= 2 => names.push(name.into()),
                _ => refused += 1,
            }
        }
    }
    names.sort_unstable();
    names.dedup();
    Fetched { count: names.len(), names: names.join("\n"), refused, bytes: text.len() }
}

fn draw_page(s: &Settings, seen: &Seen) -> Node<Action> {
    let blocking = match (seen.files_read, seen.blocking) {
        (false, _) => Node::badge("not known: the blocklist's files could not be read", Status::Neutral),
        (true, Some(count)) => Node::badge(format!("{count} names answered with nothing"), Status::Ok),
        (true, None) => Node::badge("off: no list is in use", Status::Neutral),
    };
    let mut now = vec![
        Node::anchor("report"),
        Node::heading("Blocking now"),
        Node::row(vec![Node::body("The home network's name server"), blocking]),
        Node::muted(format!("Read from: {}.", seen.source)),
    ];
    for note in &seen.notes {
        now.push(Node::row(vec![Node::badge("could not read", Status::Warning), Node::body(note.clone())]));
    }
    let rows = CATALOGUE
        .iter()
        .map(|list| {
            let fetched = match seen.fetched(list.id) {
                None if seen.unreadable.contains(&list.id) => "not known: the download could not be read".into(),
                Some(f) => format!("{} names, {} lines refused, {} KiB", f.count, f.refused, f.bytes / 1024),
                None if s.chose(list) => "not fetched yet: Apply fetches it".into(),
                None => "not fetched".into(),
            };
            vec![
                Node::body(list.title),
                if s.chose(list) { Node::badge("chosen", Status::Ok) } else { Node::muted("not chosen") },
                Node::body(fetched),
                Node::muted(list.licence),
            ]
        })
        .collect();
    let columns = vec![
        ColumnName::new("list", "source"),
        ColumnName::new("chosen", "enabled"),
        ColumnName::new("downloaded", "entries"),
        ColumnName::new("licence", "terms"),
    ];
    let mut lists = vec![Node::anchor("lists"), Node::heading("Lists"), Node::Table { columns, rows }];
    lists.push(Node::body(
        "To fetch the lists again on a timer, give the Schedules page two lines: \"lists-fetch sun 04:00 blocklist fetch_now=on\", then \"lists-use sun 04:15 blocklist use_downloaded=on\". A failed download leaves the last good copy in use.",
    ));
    lists.push(Node::link("Schedules", Action::open("schedules")));
    if !seen.kept.is_empty() {
        lists.push(Node::muted(format!("Kept reachable because the router needs them: {}.", seen.kept.join(", "))));
    }
    lists.push(Node::anchor("allow"));
    lists.push(Node::anchor("block"));
    lists.push(Node::muted(format!("Your own lists: {} allowed, {} blocked (the settings below).", s.allow.len(), s.block.len())));
    let not_here = Node::not_here(&[(
        "ip-sets",
        "Blocking whole addresses instead of names (banIP's IP lists) is the gatekeeper's work: its address lists, typed or downloaded, and its lists to turn away (Gatekeeper, Address lists). This page blocks names only; a device that uses an address directly is not stopped here.",
    )]);
    Node::column(vec![Node::card(now), Node::card(lists), not_here])
}

/// The concept: this job with its way.
pub fn concept() -> crate::concept::Concept {
    crate::concept::Concept::new(Blocklist).way(dnsmasq_hosts::DnsmasqHosts).build()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn name(text: &str) -> DomainName {
        DomainName::parse(text).unwrap_or_else(|e| panic!("{e}"))
    }

    #[test]
    fn the_hosts_list_head_keeps_only_blockable_names_and_ignores_the_address() {
        // Synthetic, in the shape of StevenBlack's header (recorded
        // 2026-11-30): localhost entries first, then 0.0.0.0 lines.
        let text = "# Title: StevenBlack/hosts\n127.0.0.1 localhost\n255.255.255.255 broadcasthost\n::1 localhost\nfe80::1%lo0 localhost\n0.0.0.0 0.0.0.0\n# Start StevenBlack\n0.0.0.0 ad-assets.futurecdn.net\n0.0.0.0 ads.example.com # tracker\n1.2.3.4 bank.example.com\n";
        let fetched = read_list(text);
        assert_eq!(fetched.names, "ad-assets.futurecdn.net\nads.example.com\nbank.example.com");
        assert_eq!(fetched.refused, 5, "localhost twice, broadcasthost, the scoped address line and 0.0.0.0 as a name");
    }

    #[test]
    fn plain_domain_lists_read_and_everything_else_is_refused_and_counted() {
        let text = "# Syntax: Domains (wildcards) without *\n! adblock comment\n0-02.net\n*.wild.example\nexample.com/path\n||adblock.example^\n-flag.example\nnot a name\nADS.Example.COM.\n0-02.net\n";
        let fetched = read_list(text);
        assert_eq!(fetched.names, "0-02.net\nads.example.com");
        assert_eq!(fetched.count, 2, "repeated names count once");
        assert_eq!(fetched.refused, 5);
    }

    #[test]
    fn the_routers_own_needs_and_the_list_sources_are_never_blocked() {
        assert!(router_needs(&name("ntp.ubuntu.com"), &[]));
        assert!(router_needs(&name("controlplane.tailscale.com"), &[]));
        assert!(router_needs(&name("raw.githubusercontent.com"), &[]));
        assert!(router_needs(&name("dns.quad9.net"), &[name("dns.quad9.net")]));
        assert!(!router_needs(&name("ads.example.com"), &[]));
        let s = Settings { block: vec![name("ntp.ubuntu.com"), name("com")], ..Settings::default() };
        let says: Vec<String> = check_settings(&s).into_iter().map(|p| p.says).collect();
        assert!(
            says.iter().any(|p| p.contains("router itself needs ntp.ubuntu.com")) && says.iter().any(|p| p.contains("whole top-level"))
        );
    }

    #[test]
    fn a_hand_edited_file_cannot_name_a_list_the_page_does_not_offer() {
        assert!(serde_json::from_str::<ListChoice>("\"stevenblack\"").is_ok());
        assert!(serde_json::from_str::<ListChoice>("\"https://evil.example/list\"").is_err());
    }

    #[test]
    fn fetch_now_is_never_stored() {
        let s = Settings { fetch_now: true, ..Settings::default() };
        let text = serde_json::to_string(&s).unwrap_or_default();
        assert!(!text.contains("fetch_now"));
        assert!(serde_json::from_str::<Settings>(&text).is_ok_and(|back| !back.fetch_now));
    }

    #[test]
    fn every_catalogue_list_downloads_over_https_into_its_own_file() {
        for list in CATALOGUE {
            assert!(list.url.starts_with(&format!("https://{}/", list.host)), "{}", list.id);
            assert_eq!(list.download, format!("/var/lib/wick-blocklist/{}.download", list.id));
            assert_eq!(list.key, format!("list_{}", list.id.replace('-', "_")));
        }
    }
}
