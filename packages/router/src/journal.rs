//! The journal: one line for every apply, step, keep and undo, never edited.
//!
//! When something on the router changed, the journal says when, which plan
//! did it, and what happened:
//!
//! ```text
//! 2026-12-01T00:35:12Z p-3 apply wireless-network: 1 step
//! 2026-12-01T00:35:12Z p-3 step 1 of 1: Write the new Wi-Fi settings and restart the access point
//! 2026-12-01T00:35:12Z p-3 ran: write /etc/hostapd/wlp3s0.conf (39 lines)
//! 2026-12-01T00:36:20Z p-3 kept
//! ```
//!
//! Every line is made of step sentences and short command forms, which hide
//! secrets and never include a file's content. A line can never become two:
//! line breaks and other control characters are replaced, and long lines are
//! cut. The time comes from a clock that is handed in, so tests use a fixed
//! one.
//!
//! The journal is a file on the board (`/var/lib/wick/journal.log`), or a
//! list in memory for tests and the simulated machine. The file never grows
//! past its size limit (the `journal_most_kib` parameter): when a line would
//! take it past, it becomes `journal.log.1` (the one before that
//! `journal.log.2`, and so on), and the oldest beyond `journal_files_kept`
//! is removed. So a flood of lines (wrong passwords from a stranger, say)
//! can fill neither the disk nor the undo record's folder, and the newest
//! history is always kept.
//!
//! **Tamper evidence** (docs/standard.md E-10, architecture O7). When a
//! [`Chain`] is handed in ([`Journal::with_chain`]), every line ends with
//! ` #` and a 64-hex-digit hash of the line before it and this line's own
//! text: `h(n) = chain(h(n-1), text(n))`. Editing, removing or reordering a
//! line breaks every hash after it, and [`verify`] finds the first broken
//! line. The chain runs on across put-aside files, and a restart picks it up
//! from the newest line. What a chain cannot show: lines cut off the end
//! (the newest), or a whole file rewritten by someone who also rewrites
//! every hash after it; so the page shows the newest hash (the chain's
//! head), which the owner can write down. The hash itself is computed by the
//! caller: the server hands in BLAKE2b-256 *keyed* with a secret of its own
//! (`journal.key` in the state folder, owner-only), so a person who can
//! edit a copy of the file but never saw the key cannot make new hashes
//! that fit. This package takes the function, not a hashing crate.
//!
//! **A flood cannot push out what changed** (docs/standard.md E-10). A
//! put-aside file is removed only once it is at least `journal_keep_days`
//! old. While the oldest file is younger than that, the journal is "full":
//! lines that record a change (they carry a plan id) are still written,
//! and lines that record no change (logins, wrong passwords, agent calls)
//! are counted and dropped, with one line saying so. A stranger sending
//! wrong passwords can then fill nothing and erase nothing.
//!
//! **One journal, many writers.** A [`Journal`] is a handle: cloning it
//! gives another handle to the same file, and each line is written under
//! the journal's own short lock. So a page can write a line while a change
//! is being applied, without waiting for the change to finish.

use std::fs::{self, OpenOptions};
use std::io::{BufRead, BufReader, Read, Seek, SeekFrom, Write};
use std::os::unix::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use wick_core::Parameter;

/// This file, for the lifecycle view.
pub const SOURCE: &str = file!();

/// The longest a journal line may be.
const LONGEST_LINE: usize = 600;

/// How much of the end of the file [`Journal::recent`] reads.
const TAIL_BYTES: u64 = 64 * 1024;

/// The largest one journal file may grow before it is rotated.
pub const JOURNAL_MOST: Parameter = Parameter {
    key: "journal_most_kib",
    label: "Largest journal file",
    help: "When the journal reaches this size it is put aside as journal.log.1 and a new one starts, so a flood of lines can never fill the disk.",
    unit: "KiB",
    default: 1024,
    min: 64,
    max: 65_536,
};

/// How many put-aside journal files are kept.
pub const JOURNAL_KEPT: Parameter = Parameter {
    key: "journal_files_kept",
    label: "Old journal files kept",
    help: "How many put-aside journal files (journal.log.1, .2, ...) are kept; the oldest beyond this is removed.",
    unit: "files",
    default: 4,
    min: 1,
    max: 32,
};

/// A put-aside journal file younger than this is never removed.
pub const JOURNAL_KEEP_DAYS: Parameter = Parameter {
    key: "journal_keep_days",
    label: "Keep journal files at least",
    help: "An old journal file is removed only once it is at least this old. Until then, lines that record no change (logins, wrong passwords, agent calls) are not written when the journal is full, so a flood can never push out what changed.",
    unit: "days",
    default: 30,
    min: 0,
    max: 3_650,
};

/// The plan id of a line that records no change.
pub const NO_PLAN: &str = "-";

/// Seconds in a day, for [`JOURNAL_KEEP_DAYS`].
const DAY: Duration = Duration::from_secs(86_400);

/// Hashes the chain's previous head and one line's text into the next
/// head: 64 lower-case hex digits. A shared function, so the server can
/// hand in one that carries a key.
pub type Chain = Arc<dyn Fn(&str, &str) -> String + Send + Sync>;

/// A plain function as a [`Chain`].
pub fn chain_of(function: fn(&str, &str) -> String) -> Chain {
    Arc::new(function)
}

/// The head the very first chained line starts from.
pub const GENESIS: &str = "0000000000000000000000000000000000000000000000000000000000000000";

/// The length of a chain hash in hex digits.
const HASH_HEX: usize = 64;

/// Where journal lines go: a handle to one journal. Clones share it.
#[derive(Clone)]
pub struct Journal {
    shared: Arc<Mutex<Inner>>,
}

/// The journal itself, behind the handle's lock.
struct Inner {
    target: Target,
    clock: fn() -> SystemTime,
    /// The hash function, when lines are chained.
    chain: Option<Chain>,
    /// The newest line's hash.
    head: String,
    /// Lines that recorded no change and were not written because the
    /// journal was full, since the last line saying so.
    dropped: u64,
}

enum Target {
    /// The file, its size limit in bytes, how many old files to keep, and
    /// how old the oldest must be before it may be removed.
    File {
        path: PathBuf,
        most: u64,
        kept: u32,
        keep_for: Duration,
    },
    Memory(Vec<String>),
}

impl Journal {
    /// A journal kept in a file, appended to, readable by its owner only,
    /// rotated at `most` bytes with `kept` old files kept (each at least
    /// `keep_for` old before it is removed).
    pub fn in_file(path: PathBuf, most: u64, kept: u32) -> Journal {
        Journal::new(Target::File { path, most, kept, keep_for: Duration::ZERO })
    }

    /// A journal kept in memory.
    pub fn in_memory() -> Journal {
        Journal::new(Target::Memory(Vec::new()))
    }

    fn new(target: Target) -> Journal {
        let inner = Inner { target, clock: SystemTime::now, chain: None, head: GENESIS.to_string(), dropped: 0 };
        Journal { shared: Arc::new(Mutex::new(inner)) }
    }

    fn inner(&self) -> MutexGuard<'_, Inner> {
        self.shared.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    /// Keep put-aside files at least this long ([`JOURNAL_KEEP_DAYS`]).
    pub fn keeping_files_for(self, days: u64) -> Journal {
        if let Target::File { keep_for, .. } = &mut self.inner().target {
            *keep_for = DAY.saturating_mul(u32::try_from(days).unwrap_or(u32::MAX));
        }
        self
    }

    /// Chain every line from now on with `chain`, carrying on from the
    /// newest chained line already written (or from [`GENESIS`]).
    pub fn with_chain(self, chain: Chain) -> Journal {
        let newest = self.recent(1).first().and_then(|line| split_hash(line).1.map(str::to_string));
        {
            let mut inner = self.inner();
            inner.chain = Some(chain);
            inner.head = newest.unwrap_or_else(|| GENESIS.to_string());
        }
        self
    }

    /// The newest line's hash (the chain's head), when lines are chained.
    pub fn head(&self) -> Option<String> {
        let inner = self.inner();
        inner.chain.as_ref().map(|_| inner.head.clone())
    }

    /// The journal's files, oldest first (the put-aside ones, then the
    /// current one); empty for a journal in memory.
    pub fn files(&self) -> Vec<PathBuf> {
        match &self.inner().target {
            Target::File { path, kept, .. } => (1..=*kept).rev().map(|n| numbered(path, n)).chain([path.clone()]).collect(),
            Target::Memory(_) => Vec::new(),
        }
    }

    /// Use another clock (tests use a fixed one).
    pub fn with_clock(self, clock: fn() -> SystemTime) -> Journal {
        self.inner().clock = clock;
        self
    }

    /// Where the journal is, in words.
    pub fn place(&self) -> String {
        match &self.inner().target {
            Target::File { path, .. } => path.display().to_string(),
            Target::Memory(_) => "memory (it is lost when wickd stops)".to_string(),
        }
    }

    /// Write one line: the time, the plan, what happened (and, when
    /// chained, the hash). A line with no plan ([`NO_PLAN`]) is dropped,
    /// and counted, while the journal is full (see the file header).
    pub fn note(&self, plan: &str, what: &str) -> Result<(), String> {
        let mut inner = self.inner();
        let full = match &inner.target {
            Target::File { path, most, kept, keep_for } => !room_for_one_more(path, *most, *kept, *keep_for, LONGEST_LINE),
            Target::Memory(_) => false,
        };
        if full && plan == NO_PLAN {
            inner.dropped = inner.dropped.saturating_add(1);
            if inner.dropped == 1 {
                return inner.write(NO_PLAN, "the journal is full of recent lines; lines that record no change are not written until its oldest file may be removed (journal_keep_days)");
            }
            return Ok(());
        }
        if inner.dropped > 1 {
            let dropped = inner.dropped - 1;
            inner.dropped = 0;
            inner.write(NO_PLAN, &format!("{dropped} line(s) that recorded no change were not written while the journal was full"))?;
        }
        inner.dropped = 0;
        inner.write(plan, what)
    }

    /// The newest `count` lines, oldest first. A file's tail is read after
    /// the journal's lock is let go, so a reader never makes a writer wait
    /// for its 64 KiB (research RQ-M4); a line being written at that moment
    /// (no newline yet) is left out.
    pub fn recent(&self, count: usize) -> Vec<String> {
        let place = match &self.inner().target {
            Target::Memory(lines) => Err(lines.clone()),
            Target::File { path, .. } => Ok(path.clone()),
        };
        let lines: Vec<String> = match place {
            Err(lines) => lines,
            Ok(path) => {
                let tail = read_tail(&path);
                let whole = tail.rfind('\n').map_or("", |end| &tail[..end]);
                whole.lines().map(str::to_string).collect()
            }
        };
        let skip = lines.len().saturating_sub(count);
        lines.into_iter().skip(skip).collect()
    }

    /// Check the chain over every file kept, oldest first, with the
    /// journal's own chain function (docs/standard.md E-10): what was found
    /// and how many files were read. `None` for a journal in memory or with
    /// no chain.
    ///
    /// Each file is read a line at a time, so a file of any size is checked
    /// whole with little memory. A file that is there but cannot be read is a
    /// break, never skipped: the lines after it cannot be shown to follow
    /// (docs/judging/research-quality.md RQ-H1, where a file grown past its
    /// size was skipped and the journal still said every line followed). A
    /// file that is not there (put aside and removed meanwhile) is not read.
    pub fn check(&self) -> Option<(Verified, usize)> {
        let chain = self.inner().chain.clone()?;
        let files = self.files();
        if files.is_empty() {
            return None;
        }
        let mut walk = ChainWalk::new(chain.as_ref());
        let mut read = 0;
        for file in &files {
            match walk_file(file, &mut walk) {
                Ok(true) => read += 1,
                Ok(false) => {}
                Err(why) => {
                    walk.stop(format!("{} could not be checked, so the lines after it cannot be shown to follow: {why}", file.display()));
                    read += 1;
                }
            }
            if walk.found.broken.is_some() {
                break;
            }
        }
        Some((walk.found, read))
    }
}

impl Inner {
    /// Write one line now (rotating first if the file is full).
    fn write(&mut self, plan: &str, what: &str) -> Result<(), String> {
        let text = format!("{} {} {}", utc_timestamp((self.clock)()), one_line(plan), one_line(what));
        let room = if self.chain.is_some() { LONGEST_LINE - HASH_HEX - 2 } else { LONGEST_LINE };
        let text: String = text.chars().take(room).collect();
        let line = match &self.chain {
            Some(chain) => {
                let hash = chain(&self.head, &text);
                let line = format!("{text} #{hash}");
                self.head = hash;
                line
            }
            None => text,
        };
        match &mut self.target {
            Target::Memory(lines) => {
                lines.push(line);
                Ok(())
            }
            Target::File { path, most, kept, keep_for } => {
                rotate_if_full(path, *most, *kept, *keep_for, line.len())?;
                append(path, &line)
            }
        }
    }
}

/// A chained line's text and its hash: `("<text>", Some("<64 hex>"))`, or
/// the whole line and `None` when it carries no hash.
pub fn split_hash(line: &str) -> (&str, Option<&str>) {
    match line.rsplit_once(" #") {
        Some((text, hash)) if hash.len() == HASH_HEX && hash.chars().all(|c| c.is_ascii_hexdigit() && !c.is_ascii_uppercase()) => {
            (text, Some(hash))
        }
        _ => (line, None),
    }
}

/// What [`verify`] found.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Verified {
    /// Chained lines whose hash matched.
    pub checked: usize,
    /// Lines with no hash (written before the chain started).
    pub unchained: usize,
    /// The first line that does not follow from the one before it: its
    /// number (1 = the oldest line given) and why.
    pub broken: Option<(usize, String)>,
    /// The newest good hash.
    pub head: String,
}

/// Walk lines oldest first and check every hash. The first chained line is
/// taken as it is (the lines before it were put aside and dropped); every
/// later one must follow from the one before it. An unchained line after a
/// chained one is a break too: someone wrote it without the hash.
pub fn verify(lines: &[&str], chain: &dyn Fn(&str, &str) -> String) -> Verified {
    let mut walk = ChainWalk::new(chain);
    for line in lines {
        if !walk.line(line) {
            break;
        }
    }
    walk.found
}

/// A walk along chained lines, oldest first, one line at a time: [`verify`]
/// gives it lines in hand, [`Journal::check`] lines read from the files.
struct ChainWalk<'a> {
    chain: &'a dyn Fn(&str, &str) -> String,
    found: Verified,
    started: bool,
    /// Lines walked so far (the next line's number is one more).
    seen: usize,
}

impl<'a> ChainWalk<'a> {
    fn new(chain: &'a dyn Fn(&str, &str) -> String) -> ChainWalk<'a> {
        ChainWalk { chain, found: Verified { head: GENESIS.to_string(), ..Verified::default() }, started: false, seen: 0 }
    }

    /// Check one more line; `false` once the chain is broken.
    fn line(&mut self, line: &str) -> bool {
        self.seen += 1;
        let (text, hash) = split_hash(line);
        match (hash, self.started) {
            (None, false) => self.found.unchained += 1,
            (None, true) => {
                self.found.broken = Some((self.seen, "this line has no hash, but the lines before it do".into()));
                return false;
            }
            (Some(hash), false) => {
                self.started = true;
                self.found.checked += 1;
                self.found.head = hash.to_string();
            }
            (Some(hash), true) => {
                if (self.chain)(&self.found.head, text) != hash {
                    self.found.broken = Some((self.seen, "its hash does not follow from the line before it".into()));
                    return false;
                }
                self.found.checked += 1;
                self.found.head = hash.to_string();
            }
        }
        true
    }

    /// The chain cannot be followed past this point, and why.
    fn stop(&mut self, why: String) {
        self.found.broken = Some((self.seen + 1, why));
    }
}

/// The most bytes one journal line can take: [`LONGEST_LINE`] characters of
/// up to four bytes each. A longer line was not written by the journal.
const MOST_LINE_BYTES: u64 = 4 * LONGEST_LINE as u64;

/// Give every line of one file to the walk, a line at a time, without
/// following a link someone else made. `Ok(false)`: the file is not there.
fn walk_file(file: &Path, walk: &mut ChainWalk<'_>) -> Result<bool, String> {
    let opened = match crate::no_links::open_without_links(file) {
        Ok(opened) => opened,
        Err(crate::no_links::Read::Answer(wick_core::Answer::NoSuchFile)) => return Ok(false),
        Err(crate::no_links::Read::Answer(wick_core::Answer::Failed(why)) | crate::no_links::Read::NotAllowed(why)) => return Err(why),
        Err(crate::no_links::Read::Answer(wick_core::Answer::Text(_))) => return Err("it could not be opened".into()),
    };
    let mut reader = BufReader::new(opened);
    let mut line = Vec::new();
    loop {
        line.clear();
        let got = (&mut reader).take(MOST_LINE_BYTES + 1).read_until(b'\n', &mut line).map_err(|e| format!("reading it failed: {e}"))?;
        if got == 0 {
            return Ok(true);
        }
        if line.last() == Some(&b'\n') {
            line.pop();
        } else if u64::try_from(got).unwrap_or(u64::MAX) > MOST_LINE_BYTES {
            return Err("it has a line longer than any line the journal writes".into());
        }
        if !walk.line(&String::from_utf8_lossy(&line)) {
            return Ok(true);
        }
    }
}

/// `journal.log.<n>`.
fn numbered(path: &Path, n: u32) -> PathBuf {
    let mut name = path.as_os_str().to_owned();
    name.push(format!(".{n}"));
    PathBuf::from(name)
}

/// Is there room for one more line of `adding` bytes: either the file has
/// room, or it may be put aside (the oldest put-aside file, which rotating
/// would remove, is old enough to go)?
fn room_for_one_more(path: &Path, most: u64, kept: u32, keep_for: Duration, adding: usize) -> bool {
    !needs_rotating(path, most, adding) || old_enough_to_remove(&numbered(path, kept), keep_for)
}

fn needs_rotating(path: &Path, most: u64, adding: usize) -> bool {
    let size = fs::metadata(path).map(|m| m.len()).unwrap_or(0);
    size > 0 && size.saturating_add(u64::try_from(adding).unwrap_or(u64::MAX)) >= most
}

/// A put-aside file may be removed when it does not exist or was last
/// written at least `keep_for` ago.
fn old_enough_to_remove(file: &Path, keep_for: Duration) -> bool {
    match fs::metadata(file).and_then(|m| m.modified()) {
        Ok(written) => written.elapsed().unwrap_or(Duration::ZERO) >= keep_for,
        Err(_) => true,
    }
}

/// When one more line would take the file past `most` bytes, put it aside
/// as `<name>.1` (moving `.1` to `.2` and so on, dropping the oldest), but
/// only when the oldest is old enough to go; otherwise the file grows past
/// `most` by this line (only change lines are written then, see
/// [`Journal::note`]).
fn rotate_if_full(path: &Path, most: u64, kept: u32, keep_for: Duration, adding: usize) -> Result<(), String> {
    if !needs_rotating(path, most, adding) {
        return Ok(());
    }
    let old = |n: u32| numbered(path, n);
    if !old_enough_to_remove(&old(kept), keep_for) {
        return Ok(());
    }
    let _ = fs::remove_file(old(kept));
    for n in (1..kept).rev() {
        let _ = fs::rename(old(n), old(n + 1));
    }
    fs::rename(path, old(1)).map_err(|e| format!("Could not put the full journal {} aside: {e}.", path.display()))
}

fn append(path: &Path, line: &str) -> Result<(), String> {
    if let Some(folder) = path.parent() {
        fs::create_dir_all(folder).map_err(|e| format!("Could not make the journal folder {}: {e}.", folder.display()))?;
    }
    let mut file = OpenOptions::new()
        .create(true)
        .append(true)
        .mode(0o600)
        .open(path)
        .map_err(|e| format!("Could not open the journal {}: {e}.", path.display()))?;
    // One write of the line and its newline together, so a reader of the
    // tail sees a line whole or not at all.
    file.write_all(format!("{line}\n").as_bytes()).map_err(|e| format!("Could not write to the journal {}: {e}.", path.display()))
}

/// The last few kilobytes of the file, starting at a whole line.
fn read_tail(path: &Path) -> String {
    let Ok(mut file) = fs::File::open(path) else { return String::new() };
    let length = file.metadata().map(|m| m.len()).unwrap_or(0);
    let start = length.saturating_sub(TAIL_BYTES);
    let mut text = String::new();
    if file.seek(SeekFrom::Start(start)).is_err() || file.take(TAIL_BYTES).read_to_string(&mut text).is_err() {
        return String::new();
    }
    if start > 0 {
        if let Some(first_break) = text.find('\n') {
            text.drain(..=first_break);
        }
    }
    text
}

/// Replace line breaks and other control characters with spaces.
fn one_line(text: &str) -> String {
    text.chars().map(|c| if c.is_control() { ' ' } else { c }).collect()
}

/// `2026-12-01T00:35:12Z`. Days are turned into a calendar date with the
/// well-known "days from civil" arithmetic (Howard Hinnant's), so no time
/// crate is needed.
pub fn utc_timestamp(at: SystemTime) -> String {
    let seconds = at.duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
    let (days, rest) = (seconds / 86_400, seconds % 86_400);
    let (year, month, day) = civil_from_days(days as i64);
    format!("{year:04}-{month:02}-{day:02}T{:02}:{:02}:{:02}Z", rest / 3600, rest % 3600 / 60, rest % 60)
}

fn civil_from_days(days: i64) -> (i64, u32, u32) {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let day_of_era = z.rem_euclid(146_097);
    let year_of_era = (day_of_era - day_of_era / 1460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let month_index = (5 * day_of_year + 2) / 153;
    let day = (day_of_year - (153 * month_index + 2) / 5 + 1) as u32;
    let month = if month_index < 10 { month_index + 3 } else { month_index - 9 } as u32;
    let year = year_of_era + era * 400 + i64::from(month <= 2);
    (year, month, day)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    fn board_time() -> SystemTime {
        // 1796085357 s: the "current time" in the board's station dump.
        UNIX_EPOCH + Duration::from_secs(1_796_085_357)
    }

    #[test]
    fn timestamps_are_utc_calendar_dates() {
        assert_eq!(utc_timestamp(UNIX_EPOCH), "1970-01-01T00:00:00Z");
        assert_eq!(utc_timestamp(board_time()), "2026-12-01T00:35:57Z");
        assert_eq!(utc_timestamp(UNIX_EPOCH + Duration::from_secs(951_782_400)), "2000-02-29T00:00:00Z");
    }

    #[test]
    fn a_line_says_when_which_plan_and_what() {
        let journal = Journal::in_memory().with_clock(board_time);
        assert!(journal.note("p-3", "kept").is_ok());
        assert_eq!(journal.recent(10), ["2026-12-01T00:35:57Z p-3 kept"]);
    }

    /// A stand-in hash for tests (not cryptographic): the server hands in
    /// BLAKE2b-256. 64 hex digits, so lines look like the real thing.
    fn toy_chain(previous: &str, text: &str) -> String {
        let mut sum: u64 = 1469598103934665603;
        for byte in previous.bytes().chain(text.bytes()) {
            sum = (sum ^ u64::from(byte)).wrapping_mul(1099511628211);
        }
        format!("{sum:016x}").repeat(4)
    }

    #[test]
    fn chained_lines_end_with_a_hash_that_follows_from_the_line_before() {
        let journal = Journal::in_memory().with_clock(board_time).with_chain(chain_of(toy_chain));
        for what in ["apply", "kept", "wickd started"] {
            assert!(journal.note("p-1", what).is_ok());
        }
        let lines = journal.recent(10);
        assert!(lines.iter().all(|l| split_hash(l).1.is_some()));
        let refs: Vec<&str> = lines.iter().map(String::as_str).collect();
        let found = verify(&refs, &toy_chain);
        assert_eq!((found.checked, found.broken.clone()), (3, None));
        assert_eq!(journal.head(), Some(found.head.clone()));
    }

    #[test]
    fn an_edited_or_removed_line_breaks_the_chain_where_it_happened() {
        let journal = Journal::in_memory().with_clock(board_time).with_chain(chain_of(toy_chain));
        for n in 0..5 {
            assert!(journal.note("p-1", &format!("line {n}")).is_ok());
        }
        let mut lines = journal.recent(10);
        lines[2] = lines[2].replace("line 2", "line 9");
        let refs: Vec<&str> = lines.iter().map(String::as_str).collect();
        assert_eq!(verify(&refs, &toy_chain).broken.map(|(n, _)| n), Some(3));
        let mut lines = journal.recent(10);
        lines.remove(1);
        let refs: Vec<&str> = lines.iter().map(String::as_str).collect();
        assert_eq!(verify(&refs, &toy_chain).broken.map(|(n, _)| n), Some(2));
    }

    #[test]
    fn a_restarted_journal_carries_the_chain_on_from_its_newest_line() {
        let path = std::env::temp_dir().join(format!("wick-journal-chain-{}.log", std::process::id()));
        let _ = fs::remove_file(&path);
        let first = Journal::in_file(path.clone(), 1024 * 1024, 2).with_clock(board_time).with_chain(chain_of(toy_chain));
        assert!(first.note("-", "before").is_ok());
        let again = Journal::in_file(path.clone(), 1024 * 1024, 2).with_clock(board_time).with_chain(chain_of(toy_chain));
        assert_eq!(again.head(), first.head());
        assert!(again.note("-", "after").is_ok());
        let lines = again.recent(10);
        let refs: Vec<&str> = lines.iter().map(String::as_str).collect();
        assert_eq!(verify(&refs, &toy_chain), Verified { checked: 2, unchained: 0, broken: None, head: again.head().unwrap_or_default() });
        let _ = fs::remove_file(&path);
    }

    #[test]
    fn a_forged_hash_inside_a_note_is_not_taken_for_the_lines_own() {
        let journal = Journal::in_memory().with_clock(board_time).with_chain(chain_of(toy_chain));
        let forged = format!("wrong password from x #{}", "a".repeat(64));
        assert!(journal.note("-", &forged).is_ok());
        assert!(journal.note("-", "next").is_ok());
        let lines = journal.recent(10);
        let refs: Vec<&str> = lines.iter().map(String::as_str).collect();
        assert_eq!(verify(&refs, &toy_chain).broken, None);
    }

    #[test]
    fn a_line_break_in_a_note_cannot_make_a_second_line() {
        let journal = Journal::in_memory().with_clock(board_time);
        assert!(journal.note("p-1", "ran: x\n2026-01-01T00:00:00Z p-9 kept").is_ok());
        assert_eq!(journal.recent(10).len(), 1);
    }

    #[test]
    fn a_file_journal_appends_and_reads_back_the_newest_lines() {
        let path = std::env::temp_dir().join(format!("wick-journal-test-{}.log", std::process::id()));
        let _ = fs::remove_file(&path);
        let journal = Journal::in_file(path.clone(), 1024 * 1024, 2).with_clock(board_time);
        for n in 0..5 {
            assert!(journal.note("p-1", &format!("line {n}")).is_ok());
        }
        assert_eq!(journal.recent(2), ["2026-12-01T00:35:57Z p-1 line 3", "2026-12-01T00:35:57Z p-1 line 4"]);
        let _ = fs::remove_file(&path);
    }

    #[test]
    fn a_flood_of_lines_never_grows_the_journal_past_its_limit() {
        let folder = std::env::temp_dir().join(format!("wick-journal-flood-{}", std::process::id()));
        let _ = fs::remove_dir_all(&folder);
        let path = folder.join("journal.log");
        let journal = Journal::in_file(path.clone(), 4096, 2).with_clock(board_time);
        for n in 0..2000 {
            assert!(journal.note("-", &format!("wrong password from 10.77.0.{}", n % 250)).is_ok());
        }
        let size = |p: &Path| fs::metadata(p).map(|m| m.len()).unwrap_or(0);
        let total: u64 = fs::read_dir(&folder).map(|d| d.flatten().map(|e| size(&e.path())).sum()).unwrap_or(0);
        assert!(size(&path) < 4096 && total < 3 * 4096, "three files of 4 KiB at most, whatever the flood");
        assert!(!folder.join("journal.log.3").exists());
        assert!(journal.recent(1)[0].ends_with("10.77.0.249"), "the newest line is kept");
        let _ = fs::remove_dir_all(&folder);
    }

    #[test]
    fn a_flood_of_lines_that_change_nothing_cannot_push_out_what_changed() {
        let folder = std::env::temp_dir().join(format!("wick-journal-keep-{}", std::process::id()));
        let _ = fs::remove_dir_all(&folder);
        let path = folder.join("journal.log");
        let journal = Journal::in_file(path.clone(), 4096, 2).keeping_files_for(30).with_clock(board_time);
        assert!(journal.note("p-1", "apply wireless-network (hostapd way): 1 step").is_ok());
        for n in 0..2000 {
            assert!(journal.note(NO_PLAN, &format!("wrong password from 10.77.0.{}", n % 250)).is_ok());
        }
        assert!(journal.note("p-2", "kept by the owner").is_ok());
        let everything: String = journal.files().iter().filter_map(|f| fs::read_to_string(f).ok()).collect();
        assert!(everything.contains("p-1 apply wireless-network"), "the first change is still there");
        assert!(everything.contains("the journal is full of recent lines"), "the drop is said once");
        assert!(everything.contains("line(s) that recorded no change were not written"), "and counted");
        assert!(journal.recent(1)[0].ends_with("p-2 kept by the owner"), "a change is always written");
        let size = |p: &Path| fs::metadata(p).map(|m| m.len()).unwrap_or(0);
        let total: u64 = fs::read_dir(&folder).map(|d| d.flatten().map(|e| size(&e.path())).sum()).unwrap_or(0);
        assert!(total < 4 * 4096, "the flood itself filled nothing: {total} bytes");
        let _ = fs::remove_dir_all(&folder);
    }

    #[test]
    fn a_file_grown_past_its_size_is_still_checked_whole() {
        // RQ-H1: rotation is refused while the oldest kept file is young, so
        // change lines grow the current file past `most`. The check must read
        // all of it, and find an edit anywhere in it.
        let folder = std::env::temp_dir().join(format!("wick-journal-grown-{}", std::process::id()));
        let _ = fs::remove_dir_all(&folder);
        let path = folder.join("journal.log");
        let journal = Journal::in_file(path.clone(), 2048, 1).keeping_files_for(30).with_clock(board_time).with_chain(chain_of(toy_chain));
        for n in 0..200 {
            assert!(journal.note(&format!("p-{n}"), "proposed a change to the wireless network").is_ok());
        }
        let size = fs::metadata(&path).map(|m| m.len()).unwrap_or(0);
        assert!(size > 4 * 2048, "the current file grew past its size: {size} bytes");
        let Some((found, files)) = journal.check() else { panic!("a chained file journal is checked") };
        assert_eq!((found.checked, found.broken.clone(), files), (200, None, 2));
        assert_eq!(Some(found.head), journal.head(), "the head is the newest line's");
        let text = fs::read_to_string(&path).unwrap_or_default();
        assert!(fs::write(&path, text.replacen("p-150 proposed", "p-150 PROPOSED", 1)).is_ok());
        let Some((found, _)) = journal.check() else { panic!("checked again") };
        assert!(found.broken.is_some(), "an edit deep in a grown file is found");
        let _ = fs::remove_dir_all(&folder);
    }

    #[test]
    fn a_file_that_cannot_be_read_is_a_break_not_a_skip() {
        let folder = std::env::temp_dir().join(format!("wick-journal-unread-{}", std::process::id()));
        let _ = fs::remove_dir_all(&folder);
        let path = folder.join("journal.log");
        let journal = Journal::in_file(path.clone(), 1 << 20, 1).with_clock(board_time).with_chain(chain_of(toy_chain));
        assert!(journal.note("p-1", "apply").is_ok());
        let long = format!("{}\n", "x".repeat(usize::try_from(MOST_LINE_BYTES).unwrap_or(0) + 10));
        let old = numbered(&path, 1);
        assert!(fs::write(&old, long).is_ok());
        let Some((found, files)) = journal.check() else { panic!("checked") };
        let why = found.broken.map(|(_, why)| why).unwrap_or_default();
        assert!(why.contains("could not be checked") && why.contains("longer than any line"), "{why}");
        assert_eq!(files, 1, "it stops at the file it could not check");
        let _ = fs::remove_dir_all(&folder);
    }

    #[test]
    fn two_handles_write_to_one_journal_and_one_chain() {
        let journal = Journal::in_memory().with_clock(board_time).with_chain(chain_of(toy_chain));
        let other = journal.clone();
        assert!(journal.note("p-1", "apply").is_ok());
        assert!(other.note(NO_PLAN, "the owner logged in").is_ok());
        let lines = journal.recent(10);
        let refs: Vec<&str> = lines.iter().map(String::as_str).collect();
        assert_eq!((verify(&refs, &toy_chain).checked, lines.len()), (2, 2));
        assert_eq!(journal.head(), other.head());
    }
}
