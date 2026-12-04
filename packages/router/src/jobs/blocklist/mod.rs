//! The blocklist job: names of ad and tracker servers get "nothing here".
//!
//! In plain words: many ads and trackers come from a few thousand known
//! names. Kind people keep lists of them, and of the names that steal
//! passwords, sell fake goods, show adult pictures or run gambling. If the
//! router answers "nothing here" when a device asks for one of those names,
//! the page never loads, on every device at home at once, guests included.
//! Sometimes a list blocks something you need: then you put that name on
//! your own "allow" list, and it always wins. A device that must see
//! everything (a work laptop) can skip the blocklist altogether.
//!
//! Expert terms: a DNS sinkhole. Listed names are answered with the
//! unspecified addresses `0.0.0.0` and `::` (both, or IPv6 would leak past
//! the block; StevenBlack's README explains why `0.0.0.0` rather than
//! `127.0.0.1`: it fails at once and reaches no local web server). The
//! lists are hosts-format (`0.0.0.0 ads.example.com`) or plain domains (one
//! name per line). Expert criteria: docs/standard.md H-06; CIS Controls v8
//! safeguard 9.2 ("Use DNS filtering services").
//!
//! The rules this job keeps (docs/research/networking-sources.md, section
//! 7):
//!
//! - **None is on by default**, and none is in the program: the lists are
//!   fetched at run time, by the owner's choice, from the catalogue
//!   ([`catalogue`]) that shows each list's keeper, size and licence. Their
//!   terms differ (StevenBlack merges sources, some for non-commercial use
//!   only; OISD and Hagezi are GPL-3.0), which is why they are never
//!   bundled.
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
//! - **Every home network** is covered: NetworkManager gives every shared
//!   network's dnsmasq the same folder, so the guest network and every
//!   other network wick made read the same lists.
//! - **Exempt devices** (by hardware address) skip it: the way sends their
//!   questions to the router on to a server the owner names, in a firewall
//!   table of this job's own ([`dnsmasq_hosts`], `table inet
//!   wick_blocklist`).
//! - **Counting** what was turned away needs dnsmasq's diary of every
//!   question (`log-queries`), which says who asked for what: it is off
//!   until the owner turns it on, and the page says so
//!   ([`crate::programs::dnsmasq_log`]).
//!
//! The **Shield** card at the top of the page puts it in one place: what is
//! on, what it blocks, what it costs, when the lists were last fetched,
//! whether forced DNS keeps devices from skipping it, and the gatekeeper's
//! known-bad address lists and hardening presets beside it. Its numbers are
//! this job's metrics ([`Job::metrics`]), so the page, the concepts list
//! and MCP say the same.

pub mod build;
pub mod catalogue;
pub mod dnsmasq_hosts;

use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};

use serde::{Deserialize, Serialize};
use wick_core::{Action, Changes, Choice, ColumnName, Field, FieldKind, Job, Metric, Node, Parameter, Problem, Reading, Status, Tuning};

pub use catalogue::{
    Kind, List, Matches, CATALOGUE, HAGEZI_DOH_URL, HAGEZI_FAKE_URL, HAGEZI_GAMBLING_MINI_URL, HAGEZI_LIGHT_URL, OISD_NSFW_SMALL_URL,
    OISD_SMALL_URL, PHISHING_ARMY_URL, STEVENBLACK_URL,
};

use crate::net::{DomainName, Mac};
use crate::programs::dnsmasq_log::TurnedAway;
use crate::programs::fetch_pin;
use crate::programs::stat::age_words;

pub const ABOUT: wick_core::About = wick_core::About {
    id: "blocklist",
    title: "Blocklist",
    expert: "DNS sinkhole (dnsmasq hosts files answering 0.0.0.0 and ::), fetched lists, allowlist, per-device exemptions",
    summary: "Names on a list get \"no such place\", so ads, trackers and dangerous sites don't load.",
    parameters: &[LARGEST_DOWNLOAD, MOST_LIST_TEXT, FETCH_TIME, MOST_NAMES, MOST_OWN_NAMES, MOST_OWN_LISTS, QUERY_LINES],
    guide: if cfg!(feature = "guides") { include_str!("../../../../../docs/manual/blocklist.md") } else { "" },
    source: file!(),
    // The exemptions are a firewall table, which the kernel forgets at a
    // restart: wickd loads it again from its kept file before the network
    // comes up (round-4 S-2). Only the table file is loaded; the requests
    // (fetch_now, use_downloaded) are never stored, so boot repeats none.
    wickd: wick_core::FromWickd {
        at_restart: wick_core::AtRestart::FirewallTable { table_file: dnsmasq_hosts::EXEMPT_TABLE.file },
        ..wick_core::FromWickd::NOTHING
    },
};

pub const LARGEST_DOWNLOAD: Parameter = Parameter {
    key: "largest_download_kib",
    label: "Largest list download",
    help: "A list bigger than this is not downloaded (curl stops at this size).",
    unit: "KiB",
    default: 4096,
    min: 64,
    max: 65_536,
};

pub const MOST_LIST_TEXT: Parameter = Parameter {
    key: "most_list_text_kib",
    label: "Most list text held",
    help: "The most the chosen lists may come to together, as downloaded (before a download, as the catalogue says they usually are). The default fits every list this page offers chosen together (about 9,800 KiB; the biggest, Phishing Army, is about 3,100 KiB). wickd itself never holds the lists: a short summary and the build read them, each in a process of its own that ends when it is done, and this limit bounds what those read at once. A list you turn off has its download removed.",
    unit: "KiB",
    default: 12_288,
    min: 256,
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
    help: "The most names the blocklist may hold, counted after the chosen lists are joined: a name on two lists counts once, and a name a wildcard list already covers with its parent is left out. dnsmasq keeps every name in its own memory, about 24 bytes in each of the two files it reads (one for IPv4 answers, one for IPv6): 500,000 names take about 24 MB of dnsmasq's memory, 2,000,000 about 96 MB. The default fits every list this page offers chosen together (about 457,000 names before joining).",
    unit: "names",
    default: 500_000,
    min: 1_000,
    max: 2_000_000,
};

pub const MOST_OWN_NAMES: Parameter = Parameter {
    key: "most_own_names",
    label: "Most names in your own lists",
    help:
        "How many names your allow list and your block list may each hold. The whole form is at most request_limit_kib (64 KiB unless changed), about three thousand names.",
    unit: "names",
    default: 500,
    min: 1,
    max: 2_000,
};

pub const MOST_OWN_LISTS: Parameter = Parameter {
    key: "most_own_lists",
    label: "Most lists of your own",
    help: "How many lists you may add by their address. Each is fetched from its site like the others, and adds its names to the blocked list.",
    unit: "lists",
    default: 4,
    min: 1,
    max: 16,
};

/// The longest address of a list of your own, in bytes.
pub const OWN_ADDRESS_MOST: usize = 300;

/// Name endings that stand for the home network or this machine: a list
/// is never fetched from inside the home (the router would be asked to
/// reach its own network for whoever typed the address).
const INSIDE_NAMES: &[&str] = &["home.arpa", "local", "localhost", "internal", "lan", "ts.net"];

pub const QUERY_LINES: Parameter = Parameter {
    key: "query_lines_read",
    label: "Diary lines read for the count",
    help: "With counting on, how many of today's newest dnsmasq lines the page reads (each question writes two or three). More lines count further back into the day; the page says when the count stops short of midnight.",
    unit: "lines",
    default: 20_000,
    min: 1_000,
    max: 50_000,
};

/// How many of the names turned away most the page shows.
pub const TOP_NAMES: usize = 10;

/// How many of the listed names the router keeps reachable the page names;
/// the rest are counted (a list can hold thousands, round-4 SEC-2).
pub const KEPT_SHOWN: usize = 20;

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
    /// Lists the owner added by their address (round-4 F-31).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub own_lists: Vec<OwnList>,
    /// Names never blocked, with everything under them.
    pub allow: Vec<DomainName>,
    /// Names blocked whatever the lists say (each exactly).
    pub block: Vec<DomainName>,
    /// Devices whose name questions skip the blocklist, by hardware address.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub exempt: Vec<Mac>,
    /// The name server an exempt device's questions to the router go to.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub exempt_server: Option<Ipv4Addr>,
    /// The name server an exempt device's IPv6 questions to the router go
    /// to; without one, its IPv6 questions still get the lists.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub exempt_server_ipv6: Option<Ipv6Addr>,
    /// Count the questions turned away: dnsmasq then writes every question
    /// into the system journal (privacy: the owner's choice, off at first).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub count_turned_away: bool,
    /// Ad block everywhere through Tailscale: the home network's dnsmasq
    /// also answers names on the board's Tailscale address, so the tailnet
    /// can name the board as its name server.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub answer_on_tailscale: bool,
    /// Also show the names turned away most (never which device asked).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub top_names: bool,
    /// A request, not a setting: fetch the chosen lists again in this plan.
    /// Never stored, so it is off again after Keep.
    #[serde(skip)]
    pub fetch_now: bool,
    /// A request, not a setting: pause blocking for a few minutes, or end
    /// a pause now. Never stored: the pause's end lives in the rules.
    #[serde(skip)]
    pub pause: Option<Pause>,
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

/// A pause the owner asks for: blocking stops for so many minutes, or
/// starts again now.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pause {
    For(u32),
    Resume,
}

/// How long a pause may be, in minutes: the choices the page offers.
pub const PAUSE_MINUTES: [u32; 3] = [5, 30, 60];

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

/// A list the owner added by its address (round-4 F-31): an HTTPS
/// address whose host is a name (never a bare address, never a name inside
/// the home), with a plain path. Its names are blocked exactly, read with
/// the same strict rules as the catalogue's hosts and plain lists.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct OwnList(String);

impl OwnList {
    /// Read one address, or say why it is not one this page fetches.
    pub fn parse(text: &str) -> Result<OwnList, String> {
        let shown = wick_core::plan::shown(text, wick_core::plan::ECHO_MOST);
        if text.len() > OWN_ADDRESS_MOST {
            return Err(format!("\"{shown}\" is longer than {OWN_ADDRESS_MOST} characters."));
        }
        let rest = text
            .strip_prefix("https://")
            .ok_or_else(|| format!("\"{shown}\" does not start with https:// (lists come over HTTPS only)."))?;
        let (host, path) = rest.split_once('/').map_or((rest, ""), |(h, p)| (h, p));
        let named = DomainName::parse(host).is_ok_and(|n| n.labels() >= 2 && n.as_str() == host);
        if !named {
            return Err(format!(
                "\"{shown}\": the site must be a name in small letters, like lists.example.org (no address, port or user)."
            ));
        }
        if INSIDE_NAMES.iter().any(|inside| within(host, inside)) {
            return Err(format!("\"{shown}\" is a name inside the home; lists are fetched from the internet only."));
        }
        if !path.chars().all(|c| c.is_ascii_alphanumeric() || "-._~/%?=&+:,".contains(c)) {
            return Err(format!("\"{shown}\" holds characters an address of a list does not need."));
        }
        Ok(OwnList(text.to_string()))
    }

    pub fn url(&self) -> &str {
        &self.0
    }

    /// The site it comes from, which is never blocked (it must stay
    /// fetchable).
    pub fn host(&self) -> &str {
        let rest = self.0.strip_prefix("https://").unwrap_or(&self.0);
        rest.split('/').next().unwrap_or(rest)
    }

    /// Where to fetch it from (round-5 SEC-15): the first address its name
    /// had when the router looked, as curl's `--resolve` pins it, so the
    /// check and the fetch see the same address. Refused (and why) when any
    /// answer is near the router ([`fetch_pin::Near`]): a site's name can
    /// point anywhere (127.0.0.1.nip.io).
    pub fn pinned(&self, addresses: &[IpAddr], near: &fetch_pin::Near) -> Result<String, String> {
        near.pin(self.host(), fetch_pin::HTTPS_PORT, addresses, |_| true).map_err(|refused| match refused {
            fetch_pin::Refused::NoAnswer => format!("{} has no address the router could find.", self.host()),
            fetch_pin::Refused::Near { address, why } => format!(
                "{} points at {address} ({why}): lists are fetched from the internet only, never from the router or a device at home.",
                self.host()
            ),
        })
    }

    /// Its id: `own-` and the address's fingerprint, so the download's
    /// name never comes from the address itself.
    pub fn id(&self) -> String {
        format!("own-{:016x}", build::fingerprint(&self.0).1)
    }

    pub fn download(&self) -> String {
        format!("{}/{}.download", build::DOWNLOADS, self.id())
    }
}

impl TryFrom<String> for OwnList {
    type Error = String;
    fn try_from(text: String) -> Result<OwnList, String> {
        OwnList::parse(&text)
    }
}

impl From<OwnList> for String {
    fn from(list: OwnList) -> String {
        list.0
    }
}

impl Settings {
    pub fn chose(&self, list: &List) -> bool {
        self.lists.iter().any(|c| c.0 == list.id)
    }

    /// The chosen lists, in catalogue order.
    pub fn chosen(&self) -> impl Iterator<Item = &'static List> + '_ {
        CATALOGUE.iter().filter(|l| self.chose(l))
    }
}

/// One list's download, as the summary describes it (never its text:
/// round-4 S-1).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Fetched {
    pub count: usize,
    /// Lines that were neither a comment nor a name, and were refused.
    pub refused: usize,
    pub bytes: usize,
    /// Its fingerprint, which the plan's recipe carries so the build uses
    /// exactly what was shown ([`build::fingerprint`]).
    pub hash: u64,
}

/// One list's text as read, in the build or the summary's own process
/// ([`build`]): never in wickd.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ListText {
    /// The names it blocks, sorted, each once, one per line.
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
    /// needs them: the first [`KEPT_SHOWN`] in order, and how many in all.
    pub kept: Vec<String>,
    pub kept_count: usize,
    /// The blocklist's own files could be read: only then does "no list is
    /// in use" mean anything (round-2 board, BD-05).
    pub files_read: bool,
    /// The catalogue lists whose download is there but could not be read.
    pub unreadable: Vec<&'static str>,
    /// When each download last changed (seconds since 1970), by list id,
    /// where `stat` could read it.
    pub downloaded_at: Vec<(&'static str, u64)>,
    /// The router's clock now (seconds since 1970), if it could be read.
    pub now: Option<u64>,
    /// The bytes of the files dnsmasq reads for the blocklist now (the
    /// hosts file and the wildcard drop-in), when both could be read.
    pub file_bytes: Option<usize>,
    /// The downloads of your own lists, by id (`None`: not fetched).
    pub own_fetched: Vec<(String, Option<Fetched>)>,
    /// The questions turned away today, or why that is not known; `None`
    /// while counting is off.
    pub turned_away: Option<Result<TurnedAway, String>>,
    /// Is name lookup's forced DNS running, from the running firewall rules
    /// (`None`: they could not be read)?
    pub forced_dns: Option<bool>,
    /// The gatekeeper's hardening presets and known address lists running
    /// now, from its running rules (plain titles; empty when none or not
    /// readable).
    pub gatekeeper_shields: Vec<String>,
    /// The exemption table is loaded.
    pub exemptions_running: bool,
    /// The home network's dnsmasq answers on Tailscale (its drop-in is
    /// there); `None`: it could not be read.
    pub on_tailscale: Option<bool>,
    /// The board's own tailnet address on `tailscale0` (100.64.0.0/10).
    pub tailscale_address: Option<Ipv4Addr>,
    /// When the pause in the exemption table's file ends (seconds since
    /// 1970), if it holds one.
    pub paused_until: Option<u64>,
    /// The downloaded lists of each kind joined, as the summary counted
    /// them: exact names, and names with everything under them.
    pub joined_exact: Option<build::JoinedLists>,
    pub joined_wildcard: Option<build::JoinedLists>,
    pub source: String,
    pub notes: Vec<String>,
}

impl Seen {
    pub fn fetched(&self, id: &str) -> Option<&Fetched> {
        let own = self.own_fetched.iter().map(|(list, f)| (list.as_str(), f));
        self.fetched.iter().map(|(list, f)| (*list, f)).chain(own).find(|(list, _)| *list == id).and_then(|(_, f)| f.as_ref())
    }

    /// How long ago this list was downloaded, in seconds, when both its
    /// file's time and the clock could be read.
    pub fn age(&self, id: &str) -> Option<u64> {
        let at = self.downloaded_at.iter().find(|(list, _)| *list == id).map(|(_, at)| *at)?;
        Some(self.now?.saturating_sub(at))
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
        let most_names = s.tuning.get(&MOST_NAMES);
        let mut fields: Vec<Field> = CATALOGUE
            .iter()
            .map(|list| {
                let too_big = if i64::from(list.typical_names) > most_names {
                    format!(" That is more than Most blocked names allows now ({most_names}): raise it first.")
                } else {
                    String::new()
                };
                Field::new(
                    list.key,
                    &format!("Use {}", list.title),
                    &format!("{} list, {}", list.format, list.url),
                    &format!(
                        "Blocks {}. Kept by {}. Usually about {} names ({} KiB).{too_big} Licence: {}. Fetched from {} when you apply.",
                        list.kind.words(),
                        list.maintainer,
                        list.typical_names,
                        list.typical_kib,
                        list.licence,
                        list.host
                    ),
                    FieldKind::Toggle,
                    if s.chose(list) { "on" } else { "off" },
                )
            })
            .collect();
        fields.extend([
            Field::new(
                "own_lists",
                "Lists of your own (by address)",
                "custom adlists: HTTPS addresses of hosts-format or plain-domain lists, names blocked exactly",
                "One address per line, like https://lists.example.org/ads.txt: a list in hosts format (0.0.0.0 name) or one name per line, fetched over HTTPS when you apply, its names blocked exactly. Only addresses on the internet, by name: the name is looked up first, and the list is fetched only from an address on the internet (never the router or a device at home), so a list added now is fetched at the next Apply. Changing it is high impact, so an agent's change waits for your approval: the router fetches from the site you name, which learns its address.",
                FieldKind::Lines {
                    example: "https://lists.example.org/ads.txt".into(),
                    max_lines: usize::try_from(s.tuning.get(&MOST_OWN_LISTS)).unwrap_or(0),
                },
                s.own_lists.iter().map(OwnList::url).collect::<Vec<_>>().join("\n"),
            )
            // An agent adding an address would have the router fetch from a
            // site of its choosing: the owner's word (round-4 F-31).
            .advanced(),
            Field::new(
                "allow",
                "Names to allow",
                "allowlist (wins over every list)",
                "One name per line. It, and every name under it, is never blocked. Changing it is high impact, so an agent's change waits for your approval.",
                FieldKind::Lines { example: "example.com".into(), max_lines: most },
                s.allow.iter().map(DomainName::to_string).collect::<Vec<_>>().join("\n"),
            )
            // An advanced field, so a change is high impact: an agent cannot
            // let a phishing name through by itself (round-4 SEC-1).
            .advanced(),
            Field::new(
                "block",
                "Names to block",
                "own blocklist (exact names)",
                "One name per line, blocked whatever the lists say (unless it is also allowed). Changing it is high impact, so an agent's change waits for your approval.",
                FieldKind::Lines { example: "ads.example.com".into(), max_lines: most },
                s.block.iter().map(DomainName::to_string).collect::<Vec<_>>().join("\n"),
            )
            // Blocking a name (a bank's, a login's) cuts everyone at home off
            // it: an agent's change waits for the owner (round-4 SEC-1).
            .advanced(),
            Field::new(
                "exempt",
                "Devices that skip the blocklist",
                "per-device exemption: their DNS to the router (UDP and TCP 53) is sent on to the servers below (dnat, table inet wick_blocklist)",
                "One device per line, by its hardware address (02:00:00:00:00:0d). Its name questions to the router go to the servers below instead, so nothing is blocked for it. Its IPv6 questions skip the lists only when an IPv6 server is named too; its local names (printer.home.arpa) then do not answer.",
                FieldKind::Lines { example: "02:00:00:00:00:0d".into(), max_lines: most },
                s.exempt.iter().map(Mac::to_string).collect::<Vec<_>>().join("\n"),
            ),
            Field::new(
                "exempt_server",
                "Name server for those devices",
                "IPv4 address their DNS questions are sent to",
                "Where a device that skips the blocklist gets its answers (9.9.9.9 is Quad9). Needed when a device is listed above.",
                FieldKind::Text { max_len: 15 },
                s.exempt_server.map(|a| a.to_string()).unwrap_or_default(),
            )
            .needed_with("exempt"),
            Field::new(
                "exempt_server_ipv6",
                "IPv6 name server for those devices",
                "IPv6 address their DNS questions over IPv6 are sent to (dnat ip6)",
                "When the router hands out IPv6, devices ask it for names over IPv6 too. Name an IPv6 server (2620:fe::fe is Quad9) and those questions skip the lists as well; leave it empty and they still get the lists. Only when the home has IPv6 addresses from your internet provider: from private ones (fd00::/8) the server could not answer.",
                FieldKind::Text { max_len: 39 },
                s.exempt_server_ipv6.map(|a| a.to_string()).unwrap_or_default(),
            ),
            count_field(s),
            tailscale_field(s),
            top_names_field(s),
            Field::new(
                "pause",
                "Pause blocking",
                "disable blocking for a while (every device's DNS to the router sent on to the server below until a time: nft meta time)",
                "Lets every name through for a while, for a site the lists break. Every device's name questions go to the name server below instead of the router, so it must be set; local names (printer.home.arpa) do not answer meanwhile. Blocking comes back by itself. Changing it is high impact.",
                FieldKind::Choice {
                    options: std::iter::once(Choice::new("keep", "As it is"))
                        .chain(PAUSE_MINUTES.iter().map(|m| Choice::new(&m.to_string(), &format!("Pause for {m} minutes"))))
                        .chain([Choice::new("resume", "Block again now")])
                        .collect(),
                },
                "keep",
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
        match changes.lines("own_lists", |line| OwnList::parse(line.trim())) {
            Some(Ok(lists)) => s.own_lists = lists,
            Some(Err(bad)) => problems.extend(bad),
            None => {}
        }
        match changes.lines("exempt", |line| Mac::parse(line.trim())) {
            Some(Ok(devices)) => s.exempt = devices,
            Some(Err(bad)) => problems.extend(bad),
            None => {}
        }
        match changes.get("exempt_server").map(str::trim) {
            Some("") => s.exempt_server = None,
            Some(text) => match text.parse::<Ipv4Addr>() {
                Ok(address) => s.exempt_server = Some(address),
                Err(_) => problems.push(Problem::about(
                    "exempt_server",
                    format!("\"{}\" is not an IPv4 address like 9.9.9.9.", wick_core::plan::shown(text, wick_core::plan::ECHO_MOST)),
                )),
            },
            None => {}
        }
        match changes.get("exempt_server_ipv6").map(str::trim) {
            Some("") => s.exempt_server_ipv6 = None,
            Some(text) => match text.parse::<Ipv6Addr>() {
                Ok(address) => s.exempt_server_ipv6 = Some(address),
                Err(_) => problems.push(Problem::about(
                    "exempt_server_ipv6",
                    format!("\"{}\" is not an IPv6 address like 2620:fe::fe.", wick_core::plan::shown(text, wick_core::plan::ECHO_MOST)),
                )),
            },
            None => {}
        }
        for (key, slot) in [
            ("count_turned_away", &mut s.count_turned_away),
            ("top_names", &mut s.top_names),
            ("answer_on_tailscale", &mut s.answer_on_tailscale),
        ] {
            if let Some(value) = changes.get(key) {
                *slot = value == "on";
            }
        }
        s.pause = match changes.get("pause") {
            Some("resume") => Some(Pause::Resume),
            Some(minutes) => PAUSE_MINUTES.iter().find(|m| m.to_string() == minutes).map(|m| Pause::For(*m)),
            None => None,
        };
        s.fetch_now = changes.get("fetch_now") == Some("on");
        s.use_downloaded = changes.get("use_downloaded") == Some("on");
        s.tuning.apply(changes, ABOUT.parameters);
        problems
    }

    fn check(&self, settings: &Settings, seen: &Seen) -> Vec<Problem> {
        let mut problems = check_settings(settings);
        problems.extend(check_text_held(settings, seen));
        problems
    }

    fn check_file(&self, settings: &Settings) -> Vec<Problem> {
        settings.tuning.check(ABOUT.parameters)
    }

    fn next_step(&self, settings: &Settings, seen: &Seen) -> Option<String> {
        match shield_state(settings, seen) {
            (badge @ ("chosen, not in use yet" | "fetched, not in use yet"), _, says) => Some(format!("{badge}: {says}")),
            _ => None,
        }
    }

    fn metrics(&self, settings: &Settings, seen: &Seen) -> Vec<Metric> {
        metrics(settings, seen)
    }
}

fn check_settings(s: &Settings) -> Vec<Problem> {
    let mut problems = Vec::new();
    let most = s.tuning.get(&MOST_OWN_NAMES);
    for (key, count) in [("allow", s.allow.len()), ("block", s.block.len()), ("exempt", s.exempt.len())] {
        if count as i64 > most {
            problems.push(Problem::about(key, format!("At most {most} lines (Most names in your own lists).")));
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
    let most_lists = s.tuning.get(&MOST_OWN_LISTS);
    if s.own_lists.len() as i64 > most_lists {
        problems.push(Problem::about("own_lists", format!("At most {most_lists} lists of your own (Most lists of your own).")));
    }
    for (index, list) in s.own_lists.iter().enumerate() {
        if s.own_lists[..index].contains(list) {
            problems.push(Problem::about("own_lists", format!("{} is listed twice.", list.url())));
        }
    }
    for (index, device) in s.exempt.iter().enumerate() {
        if s.exempt[..index].contains(device) {
            problems.push(Problem::about("exempt", format!("{device} is listed twice.")));
        }
    }
    match s.exempt_server {
        None if !s.exempt.is_empty() => problems.push(Problem::about(
            "exempt_server",
            "Name a server for the devices that skip the blocklist (9.9.9.9, say): their questions must go somewhere.",
        )),
        Some(server) if !usable_server(server) => problems.push(Problem::about(
            "exempt_server",
            format!("{server} cannot answer name questions (it is no one, the router itself, a group or a link's own address)."),
        )),
        _ => {}
    }
    if let Some(server) = s.exempt_server_ipv6.filter(|a| !usable_server_ipv6(*a)) {
        problems.push(Problem::about(
            "exempt_server_ipv6",
            format!("{server} cannot answer name questions (it is no one, the router itself, a group or a link's own address)."),
        ));
    }
    if matches!(s.pause, Some(Pause::For(_))) && s.exempt_server.is_none() {
        problems.push(Problem::about(
            "pause",
            "Name a server under \"Name server for those devices\" first (9.9.9.9, say): while paused, every device's questions go there.",
        ));
    }
    if s.top_names && !s.count_turned_away {
        problems.push(Problem::about("top_names", "Turn on \"Count what is turned away\" first: the top names come from the same diary."));
    }
    if s.fetch_now && s.use_downloaded {
        problems.push(Problem::about("use_downloaded", "Fetch first, then use what was fetched in a later plan: one at a time."));
    }
    if s.fetch_now && s.lists.is_empty() {
        problems.push(Problem::about("fetch_now", "No list is chosen, so there is nothing to fetch."));
    }
    problems
}

/// The chosen lists' text, as downloaded (or as the catalogue says it
/// usually is, before a download), must fit [`MOST_LIST_TEXT`]: wickd
/// reads all of it to build the blocklist (round-4 research RQ-H4: look
/// answers are kept whole and copied for every page).
fn check_text_held(s: &Settings, seen: &Seen) -> Vec<Problem> {
    let kib: u64 =
        s.chosen().map(|list| seen.fetched(list.id).map_or(u64::from(list.typical_kib), |f| (f.bytes as u64).div_ceil(1024))).sum();
    let most = s.tuning.get(&MOST_LIST_TEXT);
    if kib as i64 > most {
        // Said at the limit's own field, which opens Advanced details
        // (round-4 UI-1).
        return vec![Problem::about(MOST_LIST_TEXT.key, format!(
            "The chosen lists come to about {kib} KiB of text, more than the summary and the build may read at once ({most} KiB, Most list text held). Choose fewer or smaller lists, or raise that limit."
        ))];
    }
    Vec::new()
}

/// Can a device be sent to this address for its names? Not the unspecified
/// address, loopback, a group (multicast, broadcast) or a link-local one.
fn usable_server(server: Ipv4Addr) -> bool {
    !(server.is_unspecified() || server.is_loopback() || server.is_multicast() || server.is_broadcast() || server.is_link_local())
}

/// The same for IPv6: not `::`, `::1`, a group address or a link-local
/// one (`fe80::/10`).
fn usable_server_ipv6(server: Ipv6Addr) -> bool {
    let link_local = (server.segments()[0] & 0xffc0) == 0xfe80;
    !(server.is_unspecified() || server.is_loopback() || server.is_multicast() || link_local)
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

/// The names the router needs, read once, as text: for checking tens of
/// thousands of list names without parsing anything again
/// ([`within`]).
pub fn needed_names(also: &[DomainName]) -> Vec<String> {
    needs(also).map(String::from).collect()
}

/// Is `name` the name `parent`, or under it? Both are names already read
/// through [`DomainName`] (lower case, no final dot), so this is a plain
/// text check: `ads.example.com` is within `example.com`, `badexample.com`
/// is not. It allocates nothing, which matters for lists of 80,000 names.
pub fn within(name: &str, parent: &str) -> bool {
    name == parent || name.strip_suffix(parent).is_some_and(|rest| rest.ends_with('.'))
}

/// Read a downloaded list strictly. A line is a comment (`#` or `!`), a
/// hosts line (an address, then names; the address is ignored), or one
/// plain name. A name counts only if it is a [`DomainName`] with at least
/// two labels; `localhost`, `*.example.com`, `example.com/path` and every
/// other shape are refused and counted.
pub fn read_list(text: &str) -> ListText {
    // Each name is checked through DomainName, but kept as a slice of the
    // download when it is already written the way DomainName writes it (the
    // usual case): no small string is kept per name (round-4 research
    // RQ-H4: a list of 80,000 names is read at every look).
    let mut names: Vec<std::borrow::Cow<'_, str>> = Vec::new();
    let mut refused = 0;
    for line in text.lines() {
        let line = line.split('#').next().unwrap_or_default().trim();
        if line.is_empty() || line.starts_with('!') {
            continue;
        }
        // One plain name, or an address and then names (no list is made per
        // line: there are tens of thousands).
        let mut words = line.split_whitespace();
        let (Some(first), second) = (words.next(), words.next()) else { continue };
        let address = second.is_some() && first.parse::<std::net::IpAddr>().is_ok();
        if second.is_some() && !address {
            refused += 1;
            continue;
        }
        // A broadcast or group address is never a sink: such a line is the
        // header's (`255.255.255.255 broadcasthost`), whatever names it holds.
        if address && first.parse::<std::net::IpAddr>().is_ok_and(group_address) {
            refused += std::iter::once(second).flatten().chain(words).count();
            continue;
        }
        // A hosts line's names follow its address; a plain line is its name.
        let candidates = std::iter::once(if address { second } else { Some(first) }).flatten().chain(words);
        for word in candidates {
            // Loopback is a common sink (round-5 NET-19), so it is the
            // header's own names that are refused, never the address
            // (round-4 NET-9: `127.0.0.1 localhost.localdomain`).
            if header_name(word) {
                refused += 1;
                continue;
            }
            if already_plain(word) {
                names.push(std::borrow::Cow::Borrowed(word));
                continue;
            }
            match DomainName::parse(word) {
                Ok(name) if name.labels() >= 2 && name.as_str() == word => names.push(std::borrow::Cow::Borrowed(word)),
                Ok(name) if name.labels() >= 2 => names.push(std::borrow::Cow::Owned(name.into())),
                _ => refused += 1,
            }
        }
    }
    names.sort_unstable();
    names.dedup();
    let mut joined = String::with_capacity(names.iter().map(|n| n.len() + 1).sum());
    for (index, name) in names.iter().enumerate() {
        if index > 0 {
            joined.push('\n');
        }
        joined.push_str(name);
    }
    ListText { count: names.len(), names: joined, refused, bytes: text.len() }
}

/// Is this a broadcast or group address? A hosts file's header puts its
/// own names there; a list sends its names to `0.0.0.0`, loopback or any
/// other address (which this job ignores), never to those.
fn group_address(address: std::net::IpAddr) -> bool {
    match address {
        std::net::IpAddr::V4(v4) => v4.is_broadcast() || v4.is_multicast(),
        std::net::IpAddr::V6(v6) => v6.is_multicast(),
    }
}

/// The names a hosts file's header gives the machine itself, with a dot
/// (those without one are refused anyway): no list means to block them.
const HEADER_NAMES: &[&str] = &["localhost.localdomain", "localhost6.localdomain6"];

/// Is `word` one of the machine's own names: a header name, or
/// `localhost` and every name under it (RFC 6761 section 6.3)?
fn header_name(word: &str) -> bool {
    let name = word.trim_end_matches('.');
    let under_localhost = name.len().checked_sub(".localhost".len()).and_then(|start| name.get(start..));
    HEADER_NAMES.iter().any(|header| name.eq_ignore_ascii_case(header))
        || name.eq_ignore_ascii_case("localhost")
        || under_localhost.is_some_and(|end| end.eq_ignore_ascii_case(".localhost"))
}

/// Is this word a name exactly as [`DomainName`] would write it, with at
/// least two labels, checked without making anything? A fast path for
/// list lines (80,000 of them at every look): stricter than DomainName
/// (lower case only, no final dot), so whatever it takes DomainName takes
/// unchanged; anything else goes through DomainName itself. A test holds
/// the two together.
fn already_plain(word: &str) -> bool {
    let bytes = word.as_bytes();
    if bytes.len() > crate::net::NAME_MOST
        || !bytes.iter().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || *b == b'-' || *b == b'.')
    {
        return false;
    }
    let mut labels = 0;
    let mut last_all_digits = false;
    for label in word.split('.') {
        let ok = (1..=63).contains(&label.len()) && !label.starts_with('-') && !label.ends_with('-');
        if !ok {
            return false;
        }
        labels += 1;
        last_all_digits = label.bytes().all(|b| b.is_ascii_digit());
    }
    labels >= 2 && !last_all_digits
}

/// The numbers this job measures: what the Shield card shows, the
/// concepts list and MCP read. A number that could not be read is not
/// known, with why, never zero.
pub fn metrics(s: &Settings, seen: &Seen) -> Vec<Metric> {
    let blocking = match (seen.files_read, seen.blocking) {
        (false, _) => Reading::Unknown("the blocklist's files could not be read".into()),
        (true, count) => Reading::Count(count.unwrap_or(0) as u64),
    };
    let mut out = vec![
        Metric::new("names_blocked", "Names answered with nothing", "sinkholed domains (hosts entries and local= domains)", blocking),
        Metric::new("lists_in_use", "Lists chosen", "enabled blocklist feeds", Reading::Count((s.lists.len() + s.own_lists.len()) as u64)),
        Metric::new(
            "turned_away_today",
            "Questions turned away today",
            "answers from the blocklist since local midnight (dnsmasq log-queries)",
            match &seen.turned_away {
                None => Reading::Unknown(
                    "counting is off: it needs dnsmasq's diary of every question, which says who asked for what (turn on \"Count what is turned away\")"
                        .into(),
                ),
                Some(Err(why)) => Reading::Unknown(why.clone()),
                Some(Ok(counted)) => Reading::Count(counted.questions),
            },
        ),
        Metric::new(
            "blocklist_bytes",
            "Space the blocked names take",
            "bytes of the hosts file and the local= drop-in dnsmasq reads",
            match seen.file_bytes {
                Some(bytes) => Reading::Bytes(bytes as u64),
                None => Reading::Unknown("the blocklist's files could not be read".into()),
            },
        ),
        Metric::new("allowed_names", "Names you allowed", "allowlist entries", Reading::Count(s.allow.len() as u64)),
        Metric::new("exempt_devices", "Devices that skip the blocklist", "exempt clients (by MAC)", Reading::Count(s.exempt.len() as u64)),
    ];
    for list in s.chosen() {
        let age = match (seen.fetched(list.id), seen.age(list.id)) {
            (_, Some(age)) => Reading::Seconds(age),
            (None, None) => Reading::Unknown("not downloaded yet".into()),
            (Some(_), None) if seen.now.is_none() => Reading::Unknown("the router's clock could not be read".into()),
            (Some(_), None) => Reading::Unknown("when the download was made could not be read".into()),
        };
        out.push(Metric::new(
            &format!("list_age_{}", list.id.replace('-', "_")),
            &format!("Age of {}", list.title),
            "seconds since the download (file mtime)",
            age,
        ));
    }
    out
}

fn count_field(s: &Settings) -> Field {
    Field::new(
        "count_turned_away",
        "Count what is turned away",
        "dnsmasq log-queries, read back with journalctl -t dnsmasq --since today",
        "On: dnsmasq writes every name question every device asks into the router's system journal, and this page counts the ones the blocklist turned away today. That diary says who asked for what: anyone who can read the journal (root, the adm group) can see it until the journal rotates. Turning it on or off restarts the home network.",
        FieldKind::Toggle,
        if s.count_turned_away { "on" } else { "off" },
    )
}

fn tailscale_field(s: &Settings) -> Field {
    Field::new(
        "answer_on_tailscale",
        "Ad block everywhere through Tailscale",
        "dnsmasq also answers on tailscale0 (interface=tailscale0, tailnet addresses 100.64.0.0/10 only); set the board as the tailnet's DNS server",
        "On: the router's name server also answers on its Tailscale address, never on the uplink. Then, in the Tailscale admin console (DNS), add that address as a name server and turn on Override local DNS: every phone and laptop on your tailnet gets the blocklist on any network. Only name questions reach the router; their other traffic does not. Turning it on or off restarts the home network. Only while the home network is the only one.",
        FieldKind::Toggle,
        if s.answer_on_tailscale { "on" } else { "off" },
    )
}

fn top_names_field(s: &Settings) -> Field {
    Field::new(
        "top_names",
        "Show the names turned away most",
        "top sinkholed names today (from the same diary; no client addresses kept)",
        "On (with counting on): the page lists the ten names turned away most today. Never which device asked.",
        FieldKind::Toggle,
        if s.top_names { "on" } else { "off" },
    )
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
    for (kind, joined) in [("Exact lists", &seen.joined_exact), ("Wildcard lists", &seen.joined_wildcard)] {
        if let Some(joined) = joined.as_ref().filter(|j| j.counts.from_lists > 0) {
            now.push(Node::row(vec![Node::body(format!("{kind} joined")), Node::body(format!("{}.", joined.counts.words()))]));
        }
    }
    if let Some(Ok(counted)) = &seen.turned_away {
        now.push(Node::body(format!("Questions turned away today: {}.", counted.questions)));
    }
    let rows = CATALOGUE
        .iter()
        .map(|list| {
            let fetched = match seen.fetched(list.id) {
                None if seen.unreadable.contains(&list.id) => "not known: the download could not be read".into(),
                Some(f) => {
                    let age = seen.age(list.id).map(|a| format!(", fetched {} ago", age_words(a))).unwrap_or_default();
                    format!("{} names, {} lines refused, {} KiB{age}", f.count, f.refused, f.bytes / 1024)
                }
                None if s.chose(list) => "not fetched yet: Apply fetches it".into(),
                None => "not fetched".into(),
            };
            vec![
                Node::body(list.title),
                Node::body(list.kind.words()),
                if s.chose(list) { Node::badge("chosen", Status::Ok) } else { Node::muted("not chosen") },
                Node::body(fetched),
                Node::muted(format!("about {} names, {} KiB", list.typical_names, list.typical_kib)),
                Node::muted(format!("{}. Kept by {}.", list.licence, list.maintainer)),
            ]
        })
        .collect();
    let own_rows: Vec<Vec<Node<Action>>> = s
        .own_lists
        .iter()
        .map(|list| {
            let fetched = match seen.fetched(&list.id()) {
                Some(f) => format!("{} names, {} lines refused, {} KiB", f.count, f.refused, f.bytes / 1024),
                None => "not fetched yet: Apply fetches it".into(),
            };
            vec![
                Node::code(list.url().to_string()),
                Node::body("your own list (exact names)"),
                Node::badge("chosen", Status::Ok),
                Node::body(fetched),
                Node::muted("not known before it is fetched"),
                Node::muted(format!("Its terms are its site's ({}).", list.host())),
            ]
        })
        .collect();
    let rows: Vec<Vec<Node<Action>>> = rows;
    let rows: Vec<Vec<Node<Action>>> = rows.into_iter().chain(own_rows).collect();
    let columns = vec![
        ColumnName::new("list", "source"),
        ColumnName::new("blocks", "category"),
        ColumnName::new("chosen", "enabled"),
        ColumnName::new("downloaded", "entries"),
        ColumnName::new("usual size", "typical entries (2026-12-01)"),
        ColumnName::new("licence", "terms, maintainer"),
    ];
    let mut lists = vec![Node::anchor("lists"), Node::heading("Lists"), Node::Table { columns, rows }];
    lists.push(Node::body(
        "To fetch the lists again on a timer, give the Schedules page two lines: \"lists-fetch sun 04:00 blocklist fetch_now=on\", then \"lists-use sun 04:15 blocklist use_downloaded=on\". A failed download leaves the last good copy in use.",
    ));
    lists.push(Node::link("Schedules", Action::open("schedules")));
    if !seen.kept.is_empty() {
        let more = seen.kept_count.saturating_sub(seen.kept.len());
        let more = if more > 0 { format!(", and {more} more") } else { String::new() };
        lists.push(Node::muted(format!("Kept reachable because the router needs them: {}{more}.", seen.kept.join(", "))));
    }
    lists.push(Node::anchor("allow"));
    lists.push(Node::anchor("block"));
    lists.push(Node::muted(format!("Your own lists: {} allowed, {} blocked (the settings below).", s.allow.len(), s.block.len())));
    let not_here = Node::not_here(&[(
        "ip-sets",
        "Blocking whole addresses instead of names (banIP's IP lists, Spamhaus DROP) is the gatekeeper's work: its known address lists, its own address lists and its lists to turn away (Gatekeeper, Address lists). This page blocks names only; a device that uses an address directly is not stopped here.",
    )]);
    Node::column(vec![shield_card(s, seen), Node::card(now), tailscale_card(s, seen), Node::card(lists), exempt_card(s, seen), not_here])
}

/// Ad block everywhere through Tailscale: whether the name server answers
/// there, at which address, and the owner's one step in Tailscale's admin.
fn tailscale_card(s: &Settings, seen: &Seen) -> Node<Action> {
    let mut card = vec![Node::anchor("tailscale"), Node::heading("Ad block everywhere through Tailscale")];
    let (badge, status) = match (seen.on_tailscale, s.answer_on_tailscale) {
        (Some(true), _) => ("answers on Tailscale", Status::Ok),
        (Some(false), true) => ("on after Apply", Status::Warning),
        (Some(false), false) => ("off", Status::Neutral),
        (None, _) => ("not known", Status::Neutral),
    };
    let address = seen.tailscale_address.map_or("not seen: Tailscale is not up on the router".to_string(), |a| a.to_string());
    card.push(Node::row(vec![Node::badge(badge, status), Node::body(format!("The router's Tailscale address: {address}."))]));
    card.push(Node::body(
        "Phones and laptops on your tailnet can ask the router for names from anywhere, so ads are blocked on any network. Only name questions come to the router; the rest of their traffic goes its own way. Hotspot and Wi-Fi at home are not needed for this.",
    ));
    if let Some(address) = seen.tailscale_address {
        card.push(Node::muted(format!(
            "Your step, once it answers: Tailscale admin console, DNS, Nameservers, Add nameserver, Custom: {address}; then turn on Override local DNS."
        )));
    }
    Node::card(card)
}

/// Whether names are blocked now, as a badge, its colour and a sentence.
/// After the fetch was kept, the next step is the owner's: it is said where
/// the page opens (round-4 UI-10), and it is the job's next step (K-71).
fn shield_state(s: &Settings, seen: &Seen) -> (&'static str, Status, &'static str) {
    let chosen = !s.lists.is_empty() || !s.block.is_empty();
    let all_fetched = !s.lists.is_empty() && s.chosen().all(|l| seen.fetched(l.id).is_some());
    match (seen.files_read, seen.blocking.unwrap_or(0), chosen) {
        (false, _, _) => ("not known", Status::Neutral, "Whether names are blocked now is not known: the blocklist's files could not be read."),
        (true, 0, false) => ("off", Status::Neutral, "No list is chosen, so nothing is blocked. Choose lists below: ads first, then whatever else the home wants kept out."),
        (true, 0, true) if all_fetched => ("fetched, not in use yet", Status::Warning, "The chosen lists are downloaded, but nothing is blocked yet. Next: \"Check and show the plan\" once more, then Apply: that plan reads each download, checks every line and starts blocking."),
        (true, 0, true) => ("chosen, not in use yet", Status::Warning, "Lists are chosen but no name is blocked yet. Apply fetches them first; nothing is blocked until a second \"Check and show the plan\" and Apply use what was fetched."),
        (true, _, _) => ("on", Status::Ok, "Names on the chosen lists get \"no such place\", for every device on every home network wick made, guests included (each network's name server reads the same lists)."),
    }
}

/// The Shield: what is on, what it blocks, what it costs, when the lists
/// were fetched, what keeps devices from skipping it, and the gatekeeper's
/// shields beside it. Its numbers are [`metrics`].
fn shield_card(s: &Settings, seen: &Seen) -> Node<Action> {
    let mut card = vec![Node::anchor("shield"), Node::heading("Shield")];
    if let (Some(until), true) = (seen.paused_until, seen.paused_until.zip(seen.now).is_none_or(|(until, now)| until > now)) {
        let day = until % 86_400;
        card.push(Node::row(vec![
            Node::badge("paused", Status::Warning),
            Node::body(format!(
                "Blocking is paused: every device's name questions go to {} until {:02}:{:02} UTC, unblocked. It comes back by itself; \"Pause blocking\", \"Block again now\" ends it sooner.",
                s.exempt_server.map_or("the server named below".to_string(), |a| a.to_string()),
                day / 3600,
                day % 3600 / 60
            )),
        ]));
    }
    let (badge, status, says) = shield_state(s, seen);
    card.push(Node::row(vec![Node::badge(badge, status), Node::body(says)]));
    let groups: Vec<String> = catalogue::Kind::ALL
        .iter()
        .filter_map(|kind| {
            let titles: Vec<&str> = s.chosen().filter(|l| l.kind == *kind).map(|l| short_title(l)).collect();
            (!titles.is_empty()).then(|| format!("{} ({})", kind.words(), titles.join(", ")))
        })
        .collect();
    if !groups.is_empty() {
        card.push(Node::body(format!("What is on: {}.", groups.join("; "))));
    }
    let ages: Vec<String> = s
        .chosen()
        .map(|list| match (seen.fetched(list.id), seen.age(list.id)) {
            (_, Some(age)) => format!("{} {} ago", short_title(list), age_words(age)),
            (None, _) => format!("{} not fetched yet", short_title(list)),
            (Some(_), None) => format!("{} at a time not known", short_title(list)),
        })
        .collect();
    if !ages.is_empty() {
        card.push(Node::body(format!("Last fetched: {}.", ages.join("; "))));
    }
    let downloads: usize = s.chosen().filter_map(|l| seen.fetched(l.id)).map(|f| f.bytes).sum();
    let mut cost = vec![format!(
        "{} in the files the name server reads (about 47 bytes a name), {} of downloads kept",
        seen.file_bytes.map_or("an unknown size".to_string(), |b| Reading::Bytes(b as u64).text()),
        Reading::Bytes(downloads as u64).text()
    )];
    cost.push("each download tells the list's site the router's internet address".into());
    if s.chosen().any(|l| l.matches == Matches::AndBelow) {
        cost.push("a change to a wildcard list restarts the home network (every device drops for a few seconds)".into());
    }
    if s.count_turned_away {
        cost.push("counting keeps every device's every question in the system journal".into());
    }
    card.push(Node::body(format!("What it costs: {}.", cost.join("; "))));
    // Its numbers are the job's metrics, which the page draws as a grid
    // beside this card (the concept does, for every job).
    if let (true, Some(Ok(counted))) = (s.top_names, &seen.turned_away) {
        if !counted.top.is_empty() {
            let rows = counted.top.iter().map(|(name, count)| vec![Node::code(name.clone()), Node::body(count.to_string())]).collect();
            card.push(Node::muted("Turned away most today (which device asked is never kept):"));
            card.push(Node::Table { columns: vec![ColumnName::new("name", "qname"), ColumnName::new("times", "answers")], rows });
        }
    }
    if let Some(Ok(counted)) = &seen.turned_away {
        let most = s.tuning.get(&QUERY_LINES);
        if counted.lines as i64 >= most {
            card.push(Node::muted(format!(
                "The count read the newest {most} lines only, so it stops short of midnight (Diary lines read)."
            )));
        }
    }
    card.push(Node::row(vec![
        Node::badge(
            match seen.forced_dns {
                Some(true) => "forced DNS on",
                Some(false) => "forced DNS off",
                None => "forced DNS not known",
            },
            match seen.forced_dns {
                Some(true) => Status::Ok,
                Some(false) => Status::Warning,
                None => Status::Neutral,
            },
        ),
        Node::body(match seen.forced_dns {
            Some(true) => "A device that asks its own name server over plain DNS gets the router's answer anyway, so it cannot skip the lists.",
            Some(false) => "A device that asks its own name server (a television asking 8.8.8.8) skips the lists. Turn on \"Send every name question to the router\" on Name lookup.",
            None => "Whether forced DNS runs could not be read (the running firewall rules need root).",
        }),
    ]));
    card.push(Node::link("Name lookup: forced DNS", Action::open("name-lookup")));
    card.push(Node::muted("What no router rule can catch: DNS over HTTPS travels on door 443 like every web page. The \"Encrypted DNS servers\" list blocks the names devices use to find those servers, and forced DNS tells Firefox to leave its own off; a device with a server's address built in still skips the lists."));
    let shields = if seen.gatekeeper_shields.is_empty() { "none running".to_string() } else { seen.gatekeeper_shields.join("; ") };
    card.push(Node::body(format!("Beside it, the gatekeeper turns away known-bad addresses and keeps the hardening presets: {shields}.")));
    card.push(Node::link("Gatekeeper: known address lists and hardening presets", Action::open("gatekeeper")));
    Node::card(card)
}

/// A list's title without what it blocks in brackets ("Hagezi Fake"), for
/// sentences that already say what it blocks.
fn short_title(list: &List) -> &'static str {
    list.title.split(" (").next().unwrap_or(list.title)
}

/// The devices that skip the blocklist, and where their questions go.
fn exempt_card(s: &Settings, seen: &Seen) -> Node<Action> {
    let mut card = vec![Node::anchor("exempt"), Node::heading("Devices that skip the blocklist")];
    if s.exempt.is_empty() {
        card.push(Node::muted("None: every device at home gets the lists."));
    } else {
        let server = s.exempt_server.map_or("no server yet".to_string(), |a| a.to_string());
        let devices: Vec<String> = s.exempt.iter().map(Mac::to_string).collect();
        card.push(Node::body(format!("{}: their name questions to the router go to {server}.", devices.join(", "))));
        card.push(Node::muted(if seen.exemptions_running {
            "The rules that send them on are loaded (table inet wick_blocklist)."
        } else {
            "The rules that send them on are not loaded: Apply loads them, and wickd loads them again after a restart. Until then these devices get the lists like everyone else."
        }));
    }
    card.push(Node::muted(match s.exempt_server_ipv6 {
        Some(server) => format!("Their IPv6 questions to the router go to {server}."),
        None => "Only their IPv4 questions are sent on: with no IPv6 server named, a question they ask over IPv6 still gets the lists."
            .to_string(),
    }));
    card.push(Node::muted("Their local names (printer.home.arpa) do not answer while they skip it. With the gatekeeper's preset \"Devices ask only the router for names\" on, these questions still pass: they were asked of the router."));
    Node::card(card)
}

/// The concept: this job with its way.
pub fn concept() -> crate::concept::Concept {
    crate::concept::Concept::new(Blocklist).way(dnsmasq_hosts::DnsmasqHosts).build()
}

#[cfg(test)]
mod tests {
    /// A form is cut only by the request limit now, not 16 KiB a field
    /// (the pages lane's LONGEST_LIST_LINE is per line).
    #[test]
    fn the_own_names_help_names_the_request_limit_not_a_field_limit() {
        let help = super::MOST_OWN_NAMES.help;
        assert!(!help.contains("16 KiB") && help.contains("request_limit_kib"), "{help}");
    }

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

    /// Round-4 NET-9: StevenBlack's usual header (synthetic, in its shape)
    /// gives no name to block: `localhost.localdomain` keeps answering.
    #[test]
    fn a_hosts_lists_own_header_blocks_nothing() {
        let header = "127.0.0.1 localhost\n127.0.0.1 localhost.localdomain\n127.0.0.1 local\n255.255.255.255 broadcasthost\n::1 localhost\n::1 ip6-localhost\n::1 ip6-loopback\nfe80::1%lo0 localhost\nff00::0 ip6-localnet\nff00::0 ip6-mcastprefix\nff02::1 ip6-allnodes\nff02::2 ip6-allrouters\nff02::3 ip6-allhosts\n0.0.0.0 0.0.0.0\n";
        let fetched = read_list(header);
        assert_eq!((fetched.count, fetched.names.as_str()), (0, ""), "refused: {}", fetched.refused);
        let header_names = "0.0.0.0 localhost.localdomain\n0.0.0.0 localhost6.localdomain6 a.localhost\n";
        assert_eq!(read_list(header_names).count, 0, "a header's names are refused whatever their address");
    }

    /// Round-5 NET-19: a hosts list may sink its names to loopback
    /// (Peter Lowe's list in hosts form, Dan Pollock's hosts file); it is
    /// the header's names that are not entries, not its address.
    #[test]
    fn a_list_that_sinks_to_loopback_is_read_whole() {
        let sunk = "127.0.0.1 ads.doubleclick.net\n127.0.0.1 ad.example.com tracker.example.com\n";
        assert_eq!(read_list(sunk).count, 3);
        assert_eq!(read_list("::1 ads.example.org\n").names, "ads.example.org");
        let mixed = "127.0.0.1 localhost\n127.0.0.1 localhost.localdomain\n::1 localhost ip6-localhost\n255.255.255.255 broadcasthost\n127.0.0.1 ads.example.com\n0.0.0.0 ads.example.net\nads.plain.example\n255.255.255.255 broadcast.example.com\nff02::1 group.example.com\n";
        let fetched = read_list(mixed);
        assert_eq!(fetched.names, "ads.example.com\nads.example.net\nads.plain.example");
        assert_eq!(fetched.refused, 7, "the header's five names and the two on a broadcast or group line: {}", fetched.refused);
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
    fn the_fast_name_check_never_takes_what_domain_name_would_write_otherwise() {
        let words = [
            "ads.example.com",
            "0-02.net",
            "a.b",
            "x--y.example",
            "ADS.example.com",
            "ads.example.com.",
            "-ads.example.com",
            "ads-.example.com",
            "ads..example.com",
            "example",
            "10.77.0.1",
            "a.123",
            "a_b.example",
            "*.example.com",
            "xn--bcher-kva.example",
            ".example.com",
            "example.com.",
            "",
            "a.b.c.d.e.f.g",
        ];
        for word in words {
            if already_plain(word) {
                assert_eq!(DomainName::parse(word).map(String::from).as_deref(), Ok(word), "{word}");
            }
        }
        let long = format!("{}.example", "a".repeat(64));
        assert!(!already_plain(&long), "a label of 64 is too long");
        assert!(already_plain("ads.example.com") && !already_plain("ADS.example.com") && !already_plain("example"));
    }

    #[test]
    fn the_new_lists_heads_read_as_their_authors_wrote_them() {
        // Synthetic, in the shapes of their headers (checked 2026-12-01).
        let army = read_list("#\n# Title: Phishing Army | Community phishing domain blocklist\n# Entries: 146966\n0-lxk284pre.c3kqmp.cfd\n0002985647.weebly.com\n");
        assert_eq!((army.count, army.refused), (2, 0));
        let doh = read_list("# Title: HaGeZi's Encrypted DNS Bypass\n# Syntax: Domains (without subdomains)\n# Number of entries: 3609\nss.0001.xyz\nns.00dani.me\n");
        assert_eq!((doh.count, doh.refused), (2, 0));
    }

    #[test]
    fn the_routers_own_needs_and_the_list_sources_are_never_blocked() {
        assert!(router_needs(&name("ntp.ubuntu.com"), &[]));
        assert!(router_needs(&name("controlplane.tailscale.com"), &[]));
        assert!(router_needs(&name("raw.githubusercontent.com"), &[]));
        assert!(router_needs(&name("phishing.army"), &[]), "every list's source stays reachable");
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
        assert!(serde_json::from_str::<ListChoice>("\"hagezi-doh\"").is_ok());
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
    fn an_exempt_device_needs_a_server_that_can_answer() {
        let device = Mac::parse("02:00:00:00:00:0d").unwrap_or_else(|e| panic!("{e}"));
        let none = Settings { exempt: vec![device], ..Settings::default() };
        assert!(check_settings(&none).iter().any(|p| p.setting.as_deref() == Some("exempt_server")));
        for bad in ["0.0.0.0", "127.0.0.1", "224.0.0.251", "255.255.255.255", "169.254.1.1"] {
            let s = Settings { exempt: vec![device], exempt_server: bad.parse().ok(), ..Settings::default() };
            assert!(check_settings(&s).iter().any(|p| p.says.contains("cannot answer")), "{bad}");
        }
        let fine = Settings { exempt: vec![device], exempt_server: "9.9.9.9".parse().ok(), ..Settings::default() };
        assert!(check_settings(&fine).is_empty());
        let twice = Settings { exempt: vec![device, device], ..fine };
        assert!(check_settings(&twice).iter().any(|p| p.says.contains("listed twice")));
    }

    #[test]
    fn the_chosen_lists_text_must_fit_what_wickd_may_hold() {
        let choose = |ids: &[&str]| Settings { lists: ids.iter().map(|id| ListChoice(id.to_string())).collect(), ..Settings::default() };
        let seen = Seen::default();
        let every: Vec<&str> = CATALOGUE.iter().map(|l| l.id).collect();
        assert!(check_text_held(&choose(&every), &seen).is_empty(), "every list together (about 9,774 KiB) fits the default");
        let mut small = choose(&["stevenblack", "phishing-army"]);
        small.tuning.apply(&changes(&[("most_list_text_kib", "4096")]), ABOUT.parameters);
        let big = check_text_held(&small, &seen);
        assert!(big.iter().any(|p| p.says.contains("about 5526 KiB") && p.setting.as_deref() == Some("most_list_text_kib")), "{big:?}");
        let mut raised = choose(&["stevenblack", "phishing-army"]);
        raised.tuning.apply(&changes(&[("most_list_text_kib", "8192")]), ABOUT.parameters);
        assert!(check_text_held(&raised, &seen).is_empty(), "the owner may raise it, knowing the cost");
        let fetched = Seen { fetched: vec![("stevenblack", Some(Fetched { bytes: 10 * 1024, ..Fetched::default() }))], ..Seen::default() };
        assert!(check_text_held(&choose(&["stevenblack", "phishing-army"]), &fetched).is_empty(), "a download counts at its real size");
    }

    fn changes(typed: &[(&str, &str)]) -> Changes {
        let typed: Vec<(String, String)> = typed.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect();
        Changes::check(&typed, &Blocklist.fields(&Settings::default())).unwrap_or_else(|p| panic!("{p:?}"))
    }

    #[test]
    fn top_names_need_counting_on() {
        let s = Settings { top_names: true, ..Settings::default() };
        assert!(check_settings(&s).iter().any(|p| p.says.contains("Count what is turned away")));
        assert!(check_settings(&Settings { count_turned_away: true, ..s }).is_empty());
    }

    #[test]
    fn with_counting_off_the_count_is_not_known_and_says_why_never_zero() {
        let s = Settings::default();
        let seen = Seen { files_read: true, ..Seen::default() };
        let all = metrics(&s, &seen);
        let today = all.iter().find(|m| m.id == "turned_away_today").map(|m| m.reading.clone());
        assert!(matches!(&today, Some(Reading::Unknown(why)) if why.contains("who asked for what")), "{today:?}");
        let unread = metrics(&s, &Seen::default());
        assert!(unread.iter().any(|m| m.id == "names_blocked" && matches!(m.reading, Reading::Unknown(_))));
    }

    #[test]
    fn a_chosen_lists_age_comes_from_its_file_and_the_clock() {
        let s = Settings { lists: vec![ListChoice("stevenblack".into())], ..Settings::default() };
        let seen = Seen {
            files_read: true,
            fetched: vec![("stevenblack", Some(Fetched::default()))],
            downloaded_at: vec![("stevenblack", 1_796_067_358)],
            now: Some(1_796_085_358),
            ..Seen::default()
        };
        let age = metrics(&s, &seen).into_iter().find(|m| m.id == "list_age_stevenblack").map(|m| m.reading);
        assert_eq!(age, Some(Reading::Seconds(18_000)));
        let no_clock = Seen { now: None, ..seen };
        let age = metrics(&s, &no_clock).into_iter().find(|m| m.id == "list_age_stevenblack").map(|m| m.reading);
        assert!(matches!(age, Some(Reading::Unknown(why)) if why.contains("clock")));
    }

    #[test]
    fn the_shield_says_on_only_when_names_are_blocked_and_never_guesses() {
        let chosen = Settings { lists: vec![ListChoice("hagezi-fake".into())], ..Settings::default() };
        let text = |s: &Settings, seen: &Seen| draw_page(s, seen).labels().join("\n");
        let unread = text(&chosen, &Seen::default());
        assert!(unread.contains("Whether names are blocked now is not known"), "{unread}");
        let waiting = text(&chosen, &Seen { files_read: true, ..Seen::default() });
        assert!(
            waiting.contains("chosen, not in use yet") && waiting.contains("What is on: scams and fake shops (Hagezi Fake)."),
            "{waiting}"
        );
        let fetched = Seen { files_read: true, fetched: vec![("hagezi-fake", Some(Fetched::default()))], ..Seen::default() };
        let next = text(&chosen, &fetched);
        assert!(next.contains("fetched, not in use yet") && next.contains("once more, then Apply"), "round-4 UI-10: {next}");
        let on = text(&chosen, &Seen { files_read: true, blocking: Some(10_717), ..Seen::default() });
        assert!(on.contains("for every device on every home network wick made, guests included"), "{on}");
    }
}
