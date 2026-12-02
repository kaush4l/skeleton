//! Building the blocklist outside wickd's memory (round-4 S-1).
//!
//! In plain words: a list of ads can hold 150,000 names, three megabytes
//! of text. wickd itself (the program that draws the pages and keeps the
//! plans) never reads that text. Two small commands of the same program do
//! the reading, each in a process of its own that ends when it is done, so
//! whatever they read is given back at once:
//!
//! - `wickd blocklist-summary` ([`summary`]) is a look: for each list's
//!   download, its size, how many names it holds, how many lines were
//!   refused and a fingerprint; for each file dnsmasq reads, the recipe it
//!   was built from and how many names it holds; and the names the lists
//!   hold that the router needs. A few hundred bytes, whatever the lists
//!   hold.
//! - `wickd blocklist-build exact` and `wickd blocklist-build wildcard`
//!   ([`build`]) are plan steps: they read the recipe the plan wrote
//!   ([`RECIPE_FILE`]: which downloads, with the fingerprint the plan saw,
//!   the allowed and blocked names, the router's needs), read each download
//!   line by line with the same strict rules as before ([`read_list`]), and
//!   write the files dnsmasq reads. A download that changed after the plan
//!   was shown is refused: what runs is what the owner saw. Each build keeps
//!   the files it replaces, and `restore-exact` or `restore-wildcard` puts
//!   them back (the step's undo).
//!
//! What these commands may touch is fixed here, never taken from the
//! recipe: the downloads are named by catalogue id, the files written are
//! [`HOSTS_FILES`] and [`WILDCARD_FILE`]. Every name written came through
//! [`crate::net::DomainName`], so a line can hold nothing else.
//!
//! Expert terms: dnsmasq hosts files (`--hostsdir`) and `local=/<name>/`
//! lines; FNV-1a fingerprints (not a security check: the downloads are
//! root's files).

use std::collections::BTreeSet;
use std::path::Path;

use serde::{Deserialize, Serialize};

use super::{needed_names, read_list, within, ListText, Matches, CATALOGUE, KEPT_SHOWN};
use crate::net::DomainName;

/// The file of names blocked exactly, answered `0.0.0.0`.
pub const HOSTS_FILE: &str = "/etc/wick/dnsmasq/hosts.d/blocklist";

/// The same names answered `::`, in a file of their own.
pub const HOSTS6_FILE: &str = "/etc/wick/dnsmasq/hosts.d/blocklist-ipv6";

/// Both hosts files with the address each answers.
pub const HOSTS_FILES: [(&str, &str); 2] = [(HOSTS_FILE, "0.0.0.0"), (HOSTS6_FILE, "::")];

/// The drop-in of names blocked with everything under them.
pub const WILDCARD_FILE: &str = "/etc/NetworkManager/dnsmasq-shared.d/wick-blocklist.conf";

/// Name lookup's DNS-over-TLS file (another job's; read only, A23): the
/// names of its servers are never blocked.
pub const RESOLVED_FILE: &str = "/etc/systemd/resolved.conf.d/wick.conf";

/// The folder of the downloads, the recipe and the files a build replaced.
pub const DOWNLOADS: &str = "/var/lib/wick-blocklist";

/// What a plan asks the build for.
pub const RECIPE_FILE: &str = "/var/lib/wick-blocklist/recipe.json";

/// Where a build keeps the files it replaced, for its undo.
const PREVIOUS: &str = "/var/lib/wick-blocklist/previous";

/// How many names follow one address on a hosts line, or one `local=/`.
/// hosts(5) allows several; eight keeps the files small and lines short.
pub const NAMES_PER_LINE: usize = 8;

/// The most a download may be when the build reads it: the largest
/// download the page allows (`largest_download_kib`'s range).
const MOST_READ: usize = 64 * 1024 * 1024;

/// What a header says before the recipe's fingerprint.
const FROM_RECIPE: &str = "from recipe ";

/// One download a build reads: its list's id and its fingerprint as the
/// plan saw it.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Source {
    pub id: String,
    /// `None`: the same plan downloads it just before the build, so its
    /// fingerprint is not known when the plan is shown. The build then
    /// reads whatever the download left, and skips the list when there is
    /// none (the download failed).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hash: Option<u64>,
}

/// One kind of file a build writes: the exact names, or the names with
/// everything under them.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Part {
    pub lists: Vec<Source>,
    /// Never blocked, with everything under them.
    pub allow: Vec<String>,
    /// The owner's own names, blocked exactly (the exact part only).
    pub block: Vec<String>,
    /// The router's needs, never blocked.
    pub needed: Vec<String>,
    /// The most names the files may hold.
    pub most_names: u64,
    /// dnsmasq's diary switch (the wildcard part only).
    pub counting: bool,
}

/// What a plan writes for the build to read.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Recipe {
    pub exact: Part,
    pub wildcard: Part,
}

/// Which files a build writes, or puts back.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    Exact,
    Wildcard,
}

impl Mode {
    /// The word after `blocklist-build`, and after `restore-`.
    pub fn word(self) -> &'static str {
        match self {
            Mode::Exact => "exact",
            Mode::Wildcard => "wildcard",
        }
    }

    fn outputs(self) -> &'static [&'static str] {
        match self {
            Mode::Exact => &[HOSTS_FILE, HOSTS6_FILE],
            Mode::Wildcard => &[WILDCARD_FILE],
        }
    }
}

/// The recipe's fingerprint for one part: what the files written from it
/// carry in their first line, so a summary can tell whether they are
/// what this recipe would write.
pub fn stamp(part: &Part) -> u64 {
    fingerprint(&serde_json::to_string(part).unwrap_or_default()).1
}

/// The size and a 64-bit FNV-1a hash of a text: enough to tell whether a
/// file changed, without keeping it. Not a security check.
pub fn fingerprint(text: &str) -> (usize, u64) {
    const OFFSET: u64 = 0xcbf2_9ce4_8422_2325;
    const PRIME: u64 = 0x0000_0100_0000_01b3;
    let hash = text.bytes().fold(OFFSET, |hash, byte| (hash ^ u64::from(byte)).wrapping_mul(PRIME));
    (text.len(), hash)
}

/// The download of a list, by its id: the catalogue's, or a list of the
/// owner's own by its id (`own-` and 16 hexadecimal digits, round-4 F-31).
pub fn download_path(id: &str) -> Option<String> {
    if let Some(list) = CATALOGUE.iter().find(|l| l.id == id) {
        return Some(list.download.to_string());
    }
    is_own_id(id).then(|| format!("{DOWNLOADS}/{id}.download"))
}

/// Is this the id of a list of the owner's own: `own-` and 16 lower-case
/// hexadecimal digits, and nothing else (so it names one file, here)?
pub fn is_own_id(id: &str) -> bool {
    id.strip_prefix("own-").is_some_and(|hex| hex.len() == 16 && hex.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b)))
}

/// Does a list's name stand for everything under it too?
fn below(id: &str) -> bool {
    CATALOGUE.iter().any(|l| l.id == id && l.matches == Matches::AndBelow)
}

/// The files the summary and the build read and write: the disk, or a
/// test's own map.
pub trait Files {
    /// `Ok(None)`: no such file.
    fn read(&self, path: &str) -> Result<Option<String>, String>;
    fn write(&self, path: &str, text: &str) -> Result<(), String>;
    fn remove(&self, path: &str) -> Result<(), String>;
}

/// The disk, never through a link someone else could have made.
pub struct Disk;

impl Files for Disk {
    fn read(&self, path: &str) -> Result<Option<String>, String> {
        match crate::no_links::read_without_links(Path::new(path), MOST_READ) {
            crate::no_links::Read::Answer(wick_core::Answer::Text(text)) => Ok(Some(text)),
            crate::no_links::Read::Answer(wick_core::Answer::NoSuchFile) => Ok(None),
            crate::no_links::Read::Answer(wick_core::Answer::Failed(why)) | crate::no_links::Read::NotAllowed(why) => Err(why),
        }
    }

    fn write(&self, path: &str, text: &str) -> Result<(), String> {
        crate::no_links::write_without_links(Path::new(path), text.as_bytes(), 0o644)
    }

    fn remove(&self, path: &str) -> Result<(), String> {
        crate::no_links::remove_without_links(Path::new(path))
    }
}

// ---- Joining lists ---------------------------------------------------------

/// What joining lists came to (owner, 12-02: "when 2 lists have the same
/// host, it can save space"): every name the lists hold, those on more
/// than one list (written once), those a wildcard parent already covers
/// (dropped: dnsmasq's `local=/parent/` answers for them), and the unique
/// names left to write.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Counts {
    pub from_lists: usize,
    pub shared: usize,
    pub covered: usize,
    /// Left out because you allowed them or the router needs them (the
    /// build only: the summary does not know your allowed names).
    pub allowed: usize,
    pub unique: usize,
}

impl Counts {
    /// The counts in words, for a plan step or the page.
    pub fn words(&self) -> String {
        let allowed = if self.allowed > 0 { format!(", {} allowed or needed by the router", self.allowed) } else { String::new() };
        format!(
            "{} names from the lists, {} on more than one list (kept once), {} covered by a wildcard parent{allowed}, {} unique",
            self.from_lists, self.shared, self.covered, self.unique
        )
    }
}

/// Names joined from several lists, held compactly: one text holding every
/// name and, per name, where it is in that text (8 bytes), sorted once and
/// each kept once. Measured against a `Vec<String>` per name (about 24
/// bytes of string, a heap block of its own, and the allocator's rounding)
/// and a hashed set of names (a table of 16-byte slices kept at most 7/8
/// full, then sorted again for a deterministic file), this is the smallest
/// and no slower: the names are sorted anyway for the file.
#[derive(Debug, Default)]
pub struct Joined {
    text: String,
    spans: Vec<(u32, u32)>,
    counts: Counts,
}

impl Joined {
    /// Add one list's names (sorted, one a line, as [`read_list`] gives).
    pub fn add_list(&mut self, list: &ListText) {
        self.text.reserve(list.names.len());
        for name in list.names.lines() {
            self.add(name);
        }
    }

    /// Add one name.
    pub fn add(&mut self, name: &str) {
        // A download is at most MOST_READ (64 MiB), so 4 GiB of names is
        // never reached; a name past it is left out rather than wrapped.
        let (Ok(start), Ok(len)) = (u32::try_from(self.text.len()), u32::try_from(name.len())) else { return };
        if start.checked_add(len).is_none() {
            return;
        }
        self.text.push_str(name);
        self.spans.push((start, len));
        self.counts.from_lists += 1;
    }

    fn name(text: &str, span: (u32, u32)) -> &str {
        &text[span.0 as usize..(span.0 + span.1) as usize]
    }

    /// Sort once and keep each name once.
    pub fn join(&mut self) {
        let text = &self.text;
        self.spans.sort_unstable_by(|a, b| Joined::name(text, *a).cmp(Joined::name(text, *b)));
        self.spans.dedup_by(|a, b| Joined::name(text, *a) == Joined::name(text, *b));
        self.spans.shrink_to_fit();
        self.counts.shared = self.counts.from_lists - self.spans.len();
        self.counts.unique = self.spans.len();
    }

    /// Keep only the names `keep` says to (after [`Joined::join`]).
    pub fn retain(&mut self, mut keep: impl FnMut(&str) -> bool) {
        let text = &self.text;
        self.spans.retain(|span| keep(Joined::name(text, *span)));
        self.counts.allowed += self.counts.unique - self.spans.len();
        self.counts.unique = self.spans.len();
    }

    /// Wildcard names: drop a name whose parent is also here, since the
    /// parent's `local=/parent/` already answers for it (after
    /// [`Joined::join`]: it looks parents up in the sorted names).
    pub fn drop_covered(&mut self) {
        let text = &self.text;
        let spans = &self.spans;
        let here = |parent: &str| spans.binary_search_by(|s| Joined::name(text, *s).cmp(parent)).is_ok();
        let keep: Vec<bool> = spans
            .iter()
            .map(|span| {
                let name = Joined::name(text, *span);
                !name.match_indices('.').map(|(at, _)| &name[at + 1..]).filter(|parent| parent.contains('.')).any(here)
            })
            .collect();
        let mut flags = keep.into_iter();
        self.spans.retain(|_| flags.next().unwrap_or(true));
        self.counts.covered = self.counts.unique - self.spans.len();
        self.counts.unique = self.spans.len();
    }

    pub fn counts(&self) -> Counts {
        self.counts
    }

    pub fn len(&self) -> usize {
        self.spans.len()
    }

    pub fn is_empty(&self) -> bool {
        self.spans.is_empty()
    }

    /// The names, sorted.
    pub fn names(&self) -> impl Iterator<Item = &str> + '_ {
        self.spans.iter().map(|span| Joined::name(&self.text, *span))
    }
}

/// What the summary says of one kind of file's lists joined: the counts
/// and which downloads they are of.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct JoinedLists {
    pub counts: Counts,
    pub ids: Vec<String>,
}

// ---- The summary ----------------------------------------------------------

/// What the summary says of one download.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Download {
    pub id: String,
    pub bytes: usize,
    pub count: usize,
    pub refused: usize,
    pub hash: u64,
}

/// What the summary says of one file dnsmasq reads.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum Built {
    /// Not there.
    #[default]
    Absent,
    /// There, but it could not be read (why).
    Unreadable(String),
    /// There: the recipe it was written from (`None`: written before
    /// recipes, or by hand), how many names, its size, and (the drop-in)
    /// whether it holds the diary switch.
    Present { stamp: Option<u64>, names: usize, bytes: usize, counting: bool },
}

impl Built {
    pub fn stamp(&self) -> Option<u64> {
        match self {
            Built::Present { stamp, .. } => *stamp,
            _ => None,
        }
    }

    pub fn names(&self) -> usize {
        match self {
            Built::Present { names, .. } => *names,
            _ => 0,
        }
    }

    pub fn bytes(&self) -> usize {
        match self {
            Built::Present { bytes, .. } => *bytes,
            _ => 0,
        }
    }

    pub fn is_present(&self) -> bool {
        !matches!(self, Built::Absent)
    }
}

/// The summary, read back by the way.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Summary {
    pub downloads: Vec<Download>,
    /// Downloads that are there but could not be read: id and why.
    pub unreadable: Vec<(String, String)>,
    /// [`HOSTS_FILE`], [`HOSTS6_FILE`] and [`WILDCARD_FILE`].
    pub exact: Built,
    pub exact6: Built,
    pub wildcard: Built,
    /// How many listed names the router keeps reachable, and the first
    /// [`KEPT_SHOWN`] of them.
    pub kept_count: usize,
    pub kept: Vec<String>,
    /// The exact lists (the catalogue's and your own) and the wildcard
    /// lists downloaded now, each kind joined.
    pub joined_exact: Option<JoinedLists>,
    pub joined_wildcard: Option<JoinedLists>,
}

impl Summary {
    pub fn download(&self, id: &str) -> Option<&Download> {
        self.downloads.iter().find(|d| d.id == id)
    }
}

/// `wickd blocklist-summary`: one line per download, per file written and
/// for the kept names. Lines, so the answer stays a few hundred bytes:
///
/// ```text
/// download stevenblack 2460123 80616 5 9f3c2a7e11b04d55
/// unreadable phishing-army Permission denied
/// built exact 1c0ffee000000000 80616 1960000 0
/// built exact6 1c0ffee000000000 80616 1650000 0
/// built wildcard - 0 0 0
/// kept 2 ntp.ubuntu.com tailscale.com
/// joined exact 80616 0 0 80616 stevenblack
/// joined wildcard 0 0 0 0
/// ```
pub fn summary(files: &dyn Files, own: &[String]) -> String {
    let mut out = String::new();
    let dot_names: Vec<DomainName> = files.read(RESOLVED_FILE).ok().flatten().map(|t| dot_names(&t)).unwrap_or_default();
    let needed = needed_names(&dot_names);
    let mut kept: BTreeSet<KeptName> = BTreeSet::new();
    let (mut exact, mut wildcard) = ((Joined::default(), Vec::new()), (Joined::default(), Vec::new()));
    let ids = CATALOGUE.iter().map(|l| l.id.to_string()).chain(own.iter().filter(|id| is_own_id(id)).cloned());
    for id in ids {
        let Some(path) = download_path(&id) else { continue };
        match files.read(&path) {
            Ok(Some(text)) => {
                let read = read_list(&text);
                let (bytes, hash) = fingerprint(&text);
                out.push_str(&format!("download {id} {bytes} {} {} {hash:016x}\n", read.count, read.refused));
                let wide = below(&id);
                for name in read.names.lines() {
                    if needed.iter().any(|n| within(name, n) || (wide && within(n, name))) {
                        kept.insert(KeptName(name.to_string()));
                    }
                }
                let (joined, ids) = if wide { &mut wildcard } else { &mut exact };
                joined.add_list(&read);
                ids.push(id);
            }
            Ok(None) => {}
            Err(why) => out.push_str(&format!("unreadable {id} {}\n", one_line(&why))),
        }
    }
    for (word, path) in [("exact", HOSTS_FILE), ("exact6", HOSTS6_FILE), ("wildcard", WILDCARD_FILE)] {
        match files.read(path) {
            Ok(Some(text)) => {
                let stamp = text.lines().next().and_then(stamp_in).map_or("-".to_string(), |s| format!("{s:016x}"));
                let names = if path == WILDCARD_FILE { wildcard_names(&text) } else { hosts_names(&text) };
                let counting = text.lines().any(|l| l.trim() == crate::programs::dnsmasq_log::LOG_QUERIES);
                out.push_str(&format!("built {word} {stamp} {names} {} {}\n", text.len(), u8::from(counting)));
            }
            Ok(None) => out.push_str(&format!("built {word} none\n")),
            Err(why) => out.push_str(&format!("built {word} unreadable {}\n", one_line(&why))),
        }
    }
    out.push_str(&format!("kept {}", kept.len()));
    for name in kept.iter().take(KEPT_SHOWN) {
        out.push(' ');
        out.push_str(&name.0);
    }
    out.push('\n');
    exact.0.join();
    wildcard.0.join();
    wildcard.0.drop_covered();
    for (word, (joined, ids)) in [("exact", &exact), ("wildcard", &wildcard)] {
        let c = joined.counts();
        out.push_str(&format!("joined {word} {} {} {} {}", c.from_lists, c.shared, c.covered, c.unique));
        for id in ids {
            out.push(' ');
            out.push_str(id);
        }
        out.push('\n');
    }
    out
}

/// One name a list holds that the router needs, kept in order. Its order
/// and equality are the name's; under test each comparison is counted
/// ([`COMPARISONS`]), so a test shows the summary's work grows with a
/// list's length, not its square (round-4 SEC-2), without a clock.
#[derive(Clone, Debug)]
struct KeptName(String);

impl PartialEq for KeptName {
    fn eq(&self, other: &KeptName) -> bool {
        self.cmp(other) == std::cmp::Ordering::Equal
    }
}

impl Eq for KeptName {}

impl PartialOrd for KeptName {
    fn partial_cmp(&self, other: &KeptName) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for KeptName {
    fn cmp(&self, other: &KeptName) -> std::cmp::Ordering {
        #[cfg(test)]
        COMPARISONS.with(|count| count.set(count.get() + 1));
        self.0.cmp(&other.0)
    }
}

#[cfg(test)]
thread_local! {
    /// Comparisons between kept names on this thread since it was last set.
    pub static COMPARISONS: std::cell::Cell<u64> = const { std::cell::Cell::new(0) };
}

/// Read [`summary`]'s lines back. A line it does not know is left out.
pub fn parse_summary(text: &str) -> Summary {
    let mut summary = Summary::default();
    for line in text.lines() {
        let words: Vec<&str> = line.split_whitespace().collect();
        match words.as_slice() {
            ["download", id, bytes, count, refused, hash] => summary.downloads.push(Download {
                id: id.to_string(),
                bytes: bytes.parse().unwrap_or(0),
                count: count.parse().unwrap_or(0),
                refused: refused.parse().unwrap_or(0),
                hash: u64::from_str_radix(hash, 16).unwrap_or(0),
            }),
            ["unreadable", id, why @ ..] => summary.unreadable.push((id.to_string(), why.join(" "))),
            ["built", which, rest @ ..] => {
                let built = match rest {
                    ["none"] => Built::Absent,
                    ["unreadable", why @ ..] => Built::Unreadable(why.join(" ")),
                    [stamp, names, bytes, counting] => Built::Present {
                        stamp: u64::from_str_radix(stamp, 16).ok(),
                        names: names.parse().unwrap_or(0),
                        bytes: bytes.parse().unwrap_or(0),
                        counting: *counting == "1",
                    },
                    _ => continue,
                };
                match *which {
                    "exact" => summary.exact = built,
                    "exact6" => summary.exact6 = built,
                    "wildcard" => summary.wildcard = built,
                    _ => {}
                }
            }
            ["joined", which, from_lists, shared, covered, unique, ids @ ..] => {
                let joined = Some(JoinedLists {
                    counts: Counts {
                        from_lists: from_lists.parse().unwrap_or(0),
                        shared: shared.parse().unwrap_or(0),
                        covered: covered.parse().unwrap_or(0),
                        unique: unique.parse().unwrap_or(0),
                        allowed: 0,
                    },
                    ids: ids.iter().map(|id| id.to_string()).collect(),
                });
                match *which {
                    "exact" => summary.joined_exact = joined,
                    "wildcard" => summary.joined_wildcard = joined,
                    _ => {}
                }
            }
            ["kept", count, names @ ..] => {
                summary.kept_count = count.parse().unwrap_or(0);
                summary.kept = names.iter().map(|n| n.to_string()).collect();
            }
            _ => {}
        }
    }
    summary
}

/// The DNS-over-TLS server names in name lookup's file (`DNS=9.9.9.9#dns.quad9.net`).
pub fn dot_names(text: &str) -> Vec<DomainName> {
    text.lines()
        .filter_map(|l| l.trim().strip_prefix("DNS="))
        .flat_map(str::split_whitespace)
        .filter_map(|word| word.split_once('#').and_then(|(_, name)| DomainName::parse(name).ok()))
        .collect()
}

/// The recipe fingerprint in a written file's first line.
fn stamp_in(first: &str) -> Option<u64> {
    let after = first.split(FROM_RECIPE).nth(1)?;
    u64::from_str_radix(after.get(..16)?, 16).ok()
}

/// How many names a hosts file answers (the words after each address).
fn hosts_names(text: &str) -> usize {
    text.lines().filter(|l| !l.starts_with('#')).map(|l| l.split_whitespace().count().saturating_sub(1)).sum()
}

/// How many names a drop-in's `local=/a/b/` lines hold.
fn wildcard_names(text: &str) -> usize {
    crate::programs::dnsmasq_log::local_names(text).len()
}

fn one_line(why: &str) -> String {
    why.lines().next().unwrap_or_default().to_string()
}

// ---- The two commands ------------------------------------------------------

/// `wickd blocklist-summary [OWN-ID]...`, on the disk: the catalogue's
/// downloads, and those of the owner's own lists named.
pub fn summary_command(words: &[String]) -> Result<String, String> {
    match words.iter().find(|w| !is_own_id(w)) {
        None => Ok(summary(&Disk, words)),
        Some(word) => Err(format!("wickd blocklist-summary takes the ids of your own lists only, not \"{}\".", one_line(word))),
    }
}

/// The exact build asked for when a list in use is left out (round-5
/// SEC-10): it builds the same files as `exact`, but the way declares it
/// high impact, so an agent's request to take a protection away waits for
/// the owner (core rates a step by the commands it runs).
pub const EXACT_FEWER: &str = "exact-fewer";

/// `wickd blocklist-build exact|exact-fewer|wildcard|restore-exact|restore-wildcard`,
/// on the disk.
pub fn build_command(words: &[String]) -> Result<String, String> {
    let said = match words.iter().map(String::as_str).collect::<Vec<_>>().as_slice() {
        ["exact"] | [EXACT_FEWER] => build(Mode::Exact, &Disk),
        ["wildcard"] => build(Mode::Wildcard, &Disk),
        ["restore-exact"] => restore(Mode::Exact, &Disk),
        ["restore-wildcard"] => restore(Mode::Wildcard, &Disk),
        _ => return Err("wickd blocklist-build takes one word: exact, exact-fewer, wildcard, restore-exact or restore-wildcard.".into()),
    }?;
    Ok(format!("{said}\n"))
}

// ---- The build ------------------------------------------------------------

/// `wickd blocklist-build <exact|wildcard>`: write one kind of file from
/// the recipe, keeping the files it replaces. What it did, in a sentence.
pub fn build(mode: Mode, files: &dyn Files) -> Result<String, String> {
    // First, before anything that can fail: so the step's undo
    // (`restore-*`) puts back exactly what is there now, whether this
    // build wrote or not.
    keep_previous(mode, files)?;
    let text = files.read(RECIPE_FILE)?.ok_or_else(|| format!("{RECIPE_FILE} is not there: plan again."))?;
    let recipe: Recipe = serde_json::from_str(&text).map_err(|e| format!("{RECIPE_FILE} could not be read: {e}"))?;
    let part = match mode {
        Mode::Exact => &recipe.exact,
        Mode::Wildcard => &recipe.wildcard,
    };
    let wide = mode == Mode::Wildcard;
    let checked = |names: &[String]| -> Result<Vec<String>, String> {
        names.iter().map(|n| DomainName::parse(n).map(String::from).map_err(|e| format!("{RECIPE_FILE}: {e}"))).collect()
    };
    let (allow, block, needed) = (checked(&part.allow)?, checked(&part.block)?, checked(&part.needed)?);
    // Every list's names go into one joined set, so a name on two lists
    // is held and written once.
    let mut names = Joined::default();
    if !wide {
        for name in &block {
            names.add(name);
        }
    }
    every_list_failed(&recipe, files)?;
    // The part as it was read: each list's fingerprint as found, the lists
    // whose download failed left out. Its stamp is the header, so the next
    // look's recipe (which knows the fingerprints) matches it.
    let mut read_part = Part { lists: Vec::new(), ..part.clone() };
    let mut skipped: Vec<&str> = Vec::new();
    for source in &part.lists {
        if below(&source.id) != wide {
            return Err(format!("{RECIPE_FILE}: {} is not a list of this kind.", source.id));
        }
        let path = download_path(&source.id).ok_or_else(|| format!("{RECIPE_FILE}: {} is not a list this page offers.", source.id))?;
        let Some(download) = files.read(&path)? else {
            match source.hash {
                // Downloaded by this plan, and the download failed: skip it.
                None => {
                    skipped.push(&source.id);
                    continue;
                }
                Some(_) => return Err(format!("The download of {} is gone: plan again.", source.id)),
            }
        };
        let hash = fingerprint(&download).1;
        if source.hash.is_some_and(|seen| seen != hash) {
            return Err(format!("The download of {} changed after the plan was shown: plan again.", source.id));
        }
        read_part.lists.push(Source { id: source.id.clone(), hash: Some(hash) });
        let read = read_list(&download);
        drop(download);
        names.add_list(&read);
    }
    names.join();
    names.retain(|name| {
        let near = |other: &str| within(name, other) || (wide && within(other, name));
        !allow.iter().any(|a| near(a)) && !needed.iter().any(|n| near(n))
    });
    // After the allowed names are taken out: a child whose parent was
    // allowed away stays blocked on its own.
    if wide {
        names.drop_covered();
    }
    if names.len() as u64 > part.most_names {
        return Err(format!(
            "The lists come to {} unique names ({}), more than {} (Most blocked names).",
            names.len(),
            names.counts().words(),
            part.most_names
        ));
    }
    let header = format!("{FROM_RECIPE}{:016x}", stamp(&read_part));
    // One file's text at a time, so only one is held at once.
    match mode {
        Mode::Exact => {
            for (path, address) in HOSTS_FILES {
                files.write(path, &hosts_text(names.names(), address, &header))?;
            }
        }
        Mode::Wildcard => files.write(WILDCARD_FILE, &wildcard_text(names.names(), part.counting, &header))?,
    }
    let skipped = if skipped.is_empty() { String::new() } else { format!(" Skipped, as their download failed: {}.", skipped.join(", ")) };
    Ok(format!("{} names written ({}; {}).{skipped}", names.len(), mode.word(), names.counts().words()))
}

/// When the plan downloaded lists just before the build and not one list
/// of the recipe (of either kind) is there, nothing is written: the step
/// fails, and the plan is undone, so nothing is changed.
fn every_list_failed(recipe: &Recipe, files: &dyn Files) -> Result<(), String> {
    let lists = || recipe.exact.lists.iter().chain(&recipe.wildcard.lists);
    if !lists().any(|l| l.hash.is_none()) {
        return Ok(());
    }
    for source in lists() {
        if let Some(path) = download_path(&source.id) {
            if files.read(&path)?.is_some() {
                return Ok(());
            }
        }
    }
    let ids: Vec<&str> = lists().map(|l| l.id.as_str()).collect();
    Err(format!("No chosen list could be downloaded ({}), so nothing was changed.", ids.join(", ")))
}

/// Keep each file a build is about to replace; forget the copy of one that
/// is not there, so putting back removes it.
fn keep_previous(mode: Mode, files: &dyn Files) -> Result<(), String> {
    for path in mode.outputs() {
        let copy = previous_of(path);
        match files.read(path)? {
            Some(text) => files.write(&copy, &text)?,
            None => files.remove(&copy)?,
        }
    }
    Ok(())
}

/// `wickd blocklist-build restore-<exact|wildcard>`: put back what the last
/// build of that kind replaced (the step's undo).
pub fn restore(mode: Mode, files: &dyn Files) -> Result<String, String> {
    for path in mode.outputs() {
        match files.read(&previous_of(path))? {
            Some(text) => files.write(path, &text)?,
            None => files.remove(path)?,
        }
    }
    Ok(format!("The {} files are as they were before the last build.", mode.word()))
}

fn previous_of(path: &str) -> String {
    format!("{PREVIOUS}/{}", path.rsplit('/').next().unwrap_or(path))
}

/// One hosts file: a header, then lines of `address` (`0.0.0.0` or `::`)
/// with [`NAMES_PER_LINE`] names each.
pub fn hosts_text<'a>(names: impl IntoIterator<Item = &'a str>, address: &str, header: &str) -> String {
    let mut text = format!(
        "# Written by wick-router (blocklist) {header}. Each name is answered with nothing; change the lists on the Blocklist page.\n"
    );
    for (index, name) in names.into_iter().enumerate() {
        if index > 0 && index % NAMES_PER_LINE == 0 {
            text.push('\n');
        }
        if index % NAMES_PER_LINE == 0 {
            text.push_str(address);
        }
        text.push(' ');
        text.push_str(name);
    }
    if !text.ends_with('\n') {
        text.push('\n');
    }
    text
}

/// The wildcard drop-in: a header, `log-queries` while the owner counts,
/// then `local=/<name>/<name>.../` lines with [`NAMES_PER_LINE`] names each
/// (dnsmasq(8): `--local` takes several domains, each covering every name
/// under it).
pub fn wildcard_text<'a>(names: impl IntoIterator<Item = &'a str>, counting: bool, header: &str) -> String {
    let mut text = format!(
        "# Written by wick-router (blocklist) {header}. Each name and every name under it gets no answer; change the lists on the Blocklist page.\n"
    );
    if counting {
        text.push_str("# The owner counts what is turned away: dnsmasq writes every question to the system journal.\n");
        text.push_str(crate::programs::dnsmasq_log::LOG_QUERIES);
        text.push('\n');
    }
    for (index, name) in names.into_iter().enumerate() {
        if index > 0 && index % NAMES_PER_LINE == 0 {
            text.push('\n');
        }
        if index % NAMES_PER_LINE == 0 {
            text.push_str("local=/");
        }
        text.push_str(name);
        text.push('/');
    }
    if !text.ends_with('\n') {
        text.push('\n');
    }
    text
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use std::cell::RefCell;
    use std::collections::BTreeMap;

    /// Files in memory, for tests.
    #[derive(Default)]
    pub struct Memory(pub RefCell<BTreeMap<String, String>>);

    impl Memory {
        pub fn with(files: &[(&str, &str)]) -> Memory {
            Memory(RefCell::new(files.iter().map(|(p, t)| (p.to_string(), t.to_string())).collect()))
        }

        pub fn get(&self, path: &str) -> Option<String> {
            self.0.borrow().get(path).cloned()
        }
    }

    impl Files for Memory {
        fn read(&self, path: &str) -> Result<Option<String>, String> {
            Ok(self.0.borrow().get(path).cloned())
        }
        fn write(&self, path: &str, text: &str) -> Result<(), String> {
            self.0.borrow_mut().insert(path.to_string(), text.to_string());
            Ok(())
        }
        fn remove(&self, path: &str) -> Result<(), String> {
            self.0.borrow_mut().remove(path);
            Ok(())
        }
    }

    const SB: &str = "/var/lib/wick-blocklist/stevenblack.download";
    const LIST: &str = "# x\n0.0.0.0 ads.example.com\n0.0.0.0 ntp.ubuntu.com\n0.0.0.0 tracker.example.net\n";

    fn recipe(files: &Memory, block: &[&str], allow: &[&str]) {
        let hash = fingerprint(&files.get(SB).unwrap_or_default()).1;
        let exact = Part {
            lists: vec![Source { id: "stevenblack".into(), hash: Some(hash) }],
            allow: allow.iter().map(|s| s.to_string()).collect(),
            block: block.iter().map(|s| s.to_string()).collect(),
            needed: needed_names(&[]),
            most_names: 1000,
            counting: false,
        };
        let text = serde_json::to_string(&Recipe { exact, wildcard: Part::default() }).unwrap_or_default();
        files.0.borrow_mut().insert(RECIPE_FILE.into(), text);
    }

    #[test]
    fn the_build_writes_both_files_from_the_recipe_and_its_undo_puts_back_what_was_there() {
        let files = Memory::with(&[(SB, LIST), (HOSTS_FILE, "# old\n0.0.0.0 old.example\n")]);
        recipe(&files, &["mine.example.com"], &["tracker.example.net"]);
        assert_eq!(build(Mode::Exact, &files), Ok("2 names written (exact; 4 names from the lists, 0 on more than one list (kept once), 0 covered by a wildcard parent, 2 allowed or needed by the router, 2 unique).".into()));
        let four = files.get(HOSTS_FILE).unwrap_or_default();
        assert!(four.ends_with("\n0.0.0.0 ads.example.com mine.example.com\n"), "{four}");
        assert!(files.get(HOSTS6_FILE).is_some_and(|t| t.ends_with("\n:: ads.example.com mine.example.com\n")));
        let said = parse_summary(&summary(&files, &[]));
        let wanted = serde_json::from_str::<Recipe>(&files.get(RECIPE_FILE).unwrap_or_default()).map(|r| stamp(&r.exact)).ok();
        assert_eq!(said.exact.stamp(), wanted, "the summary reads back which recipe wrote the file");
        assert_eq!((said.exact.names(), said.kept_count, said.kept.as_slice()), (2, 1, ["ntp.ubuntu.com".to_string()].as_slice()));
        assert!(restore(Mode::Exact, &files).is_ok());
        assert_eq!(files.get(HOSTS_FILE).as_deref(), Some("# old\n0.0.0.0 old.example\n"));
        assert_eq!(files.get(HOSTS6_FILE), None, "it was not there before");
    }

    #[test]
    fn a_download_changed_after_the_plan_or_a_bad_name_in_the_recipe_is_refused() {
        let files = Memory::with(&[(SB, LIST)]);
        recipe(&files, &[], &[]);
        files.0.borrow_mut().insert(SB.into(), format!("{LIST}0.0.0.0 new.example.com\n"));
        assert!(build(Mode::Exact, &files).is_err_and(|e| e.contains("changed after the plan")));
        assert_eq!(files.get(HOSTS_FILE), None, "nothing written");
        recipe(&files, &["bad name\n0.0.0.0 x"], &[]);
        assert!(build(Mode::Exact, &files).is_err());
        let wrong = r#"{"exact":{"lists":[{"id":"../../etc/shadow","hash":0}],"allow":[],"block":[],"needed":[],"most_names":9,"counting":false},"wildcard":{"lists":[],"allow":[],"block":[],"needed":[],"most_names":9,"counting":false}}"#;
        files.0.borrow_mut().insert(RECIPE_FILE.into(), wrong.into());
        assert!(build(Mode::Exact, &files).is_err_and(|e| e.contains("not a list this page offers")));
    }

    /// Round-4 F-31: a list of the owner's own is named by an id that can
    /// only be one file in the downloads folder.
    #[test]
    fn an_own_lists_id_names_one_download_and_nothing_else() {
        assert_eq!(download_path("own-0123456789abcdef").as_deref(), Some("/var/lib/wick-blocklist/own-0123456789abcdef.download"));
        for bad in ["own-0123", "own-0123456789ABCDEF", "own-0123456789abcdef/../x", "own-../../etc/shadow", "stevenblack2"] {
            assert_eq!(download_path(bad), None, "{bad}");
        }
        let files = Memory::with(&[("/var/lib/wick-blocklist/own-0123456789abcdef.download", "a.example.com\nb.example.com\n")]);
        let said = parse_summary(&summary(&files, &["own-0123456789abcdef".into(), "own-x".into()]));
        assert_eq!(said.download("own-0123456789abcdef").map(|d| d.count), Some(2));
        assert!(summary_command(&["/etc/shadow".into()]).is_err());
    }

    #[test]
    fn the_summary_stays_small_whatever_the_lists_hold() {
        let big: String = (0..100_000).map(|i| format!("0.0.0.0 n{i}.example.com\n")).collect();
        let files = Memory::with(&[(SB, &big)]);
        let said = summary(&files, &[]);
        assert!(said.len() < 1024, "{} bytes", said.len());
        assert_eq!(parse_summary(&said).download("stevenblack").map(|d| d.count), Some(100_000));
    }
}
