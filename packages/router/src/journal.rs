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
//! **When the journal is full** (docs/standard.md E-10; the board's RUN-1,
//! BB-M5, RQ-L4). A put-aside file is removed only once it is at least
//! `journal_keep_days` old. While the oldest file is younger than that, the
//! journal is "full", and each line is weighed by its [`Kind`]:
//!
//! - a line about **talk** (an agent looked, a plan was proposed, a check
//!   ran, the monitor saw a drop) goes to a share of its own (RUN-13): the
//!   file `<journal>.talk`, put aside as `<journal>.talk.1` at half of
//!   `journal_most_kib`, the older one removed at once. So a flood of
//!   proposals pushes out only older talk, never silences the monitor for
//!   the days its files are young, and takes no room from the lines below.
//!   These lines are not chained (talk changes nothing to prove), and
//!   [`Journal::recent`] shows them among the others by their time;
//! - a line about **the door** (wrong passwords, pauses, logins, tokens) is
//!   still written into a reserve: the newest file may grow by half its size
//!   for these lines;
//! - a line about **a change** (apply, step, keep, undo) is written into the
//!   whole reserve: the newest file may grow to twice its size
//!   ([`RESERVE_FACTOR`]). Past that, the oldest file goes early to make
//!   room, and a line says so. A change is never left out of the journal.
//!
//! A door line that is not written is counted, and the count is written
//! with the next line that is. So the journal never grows past
//! `(journal_files_kept + 1) x 2 x journal_most_kib`, and its talk share past
//! one `journal_most_kib` more; an agent's talk cannot stop wrong passwords
//! or changes from being written; and a stranger's wrong
//! passwords (written once a minute per address) can push out nothing: they
//! stop at half the reserve, and only changes fill the rest.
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
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use wick_core::state::{At, Cap, Column, Counted, Held, Row, Shown, Table, Touch};
use wick_core::Parameter;
use wick_core::Stage;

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
    help: "An old journal file is removed only once it is at least this old. Until then, when the journal is full, lines about looking and asking (agent calls, proposals, checks, the monitor's drops) go to a share of their own, where the newest push out the oldest; lines about logins and tokens may use half a file more, and changes a whole file more. So a flood can never push out what changed, and the journal never grows past twice its files and one file of talk.",
    unit: "days",
    default: 30,
    min: 0,
    max: 3_650,
};

/// The plan id of a line that records no change.
pub const NO_PLAN: &str = "-";

/// While every put-aside file is too young to remove, the newest file may
/// grow to this many times `journal_most_kib` with change lines, and door
/// lines may use half of that extra part (see the file header).
pub const RESERVE_FACTOR: u64 = 2;

/// What a journal line records, which decides what is written when the
/// journal is full (see the file header).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// Something on the router changed, or was decided: apply, a step, a
    /// command run, keep, undo, an approval.
    Change,
    /// Who tried to get in, and with what: logins, wrong passwords and
    /// tokens, pauses, a password or token made or revoked, a refused scope.
    Door,
    /// Everything else: an agent looked, a plan was proposed, a check ran.
    Talk,
}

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
    /// Where the last check of the chain ended, so the next one goes on
    /// from there (RUN-2). Its own lock: a check never makes a writer wait.
    checked: Arc<Mutex<Checked>>,
}

/// How often a check walks every file again, whatever the files look like:
/// an edit to an old line that keeps its file's size is found within this
/// (architecture A159 promises a minute at worst).
pub const FULL_CHECK_EVERY: Duration = Duration::from_secs(60);

/// The last check of the chain, kept to go on from.
struct Checked {
    full_every: Duration,
    resume: Option<Resume>,
}

/// Where a check ended: what the put-aside files looked like, how far into
/// the current file it walked (whole lines only), and the walk's state there.
struct Resume {
    older: Vec<FileLooks>,
    current: PathBuf,
    walked_to: u64,
    walk: WalkState,
    files_read: usize,
    full_at: Instant,
}

/// A file's size and last change, or nothing when it is not there.
type FileLooks = Option<(u64, Option<SystemTime>)>;

fn looks_of(file: &Path) -> FileLooks {
    fs::symlink_metadata(file).ok().map(|m| (m.len(), m.modified().ok()))
}

/// The journal itself, behind the handle's lock.
struct Inner {
    target: Target,
    clock: fn() -> SystemTime,
    /// The hash function, when lines are chained.
    chain: Option<Chain>,
    /// The newest line's hash.
    head: String,
    /// Door lines not written because the reserve was spent, since the
    /// last line saying so.
    dropped_door: u64,
    /// Whether talk is going to its share now, and the journal said so.
    talk_aside: bool,
}

/// Whether a line is written after putting the current file aside.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Rotation {
    /// When the file is at its size and the oldest file is old enough.
    IfOldestMayGo,
    /// Never: the line goes into the reserve.
    No,
    /// Now, whatever the oldest file's age.
    Now,
}

/// What [`Journal::note_as`] does with one line.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Room {
    /// Write it, putting the file aside first if it is at its size and the
    /// oldest file may go.
    Write,
    /// Write it into the reserve: the file grows past its size.
    Reserve,
    /// Put the file aside first even though the oldest file is young: the
    /// reserve is spent and this line records a change.
    RemoveOldestEarly,
    /// Count it; do not write it.
    Drop,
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
        let inner = Inner { target, clock: SystemTime::now, chain: None, head: GENESIS.to_string(), dropped_door: 0, talk_aside: false };
        let checked = Checked { full_every: FULL_CHECK_EVERY, resume: None };
        Journal { shared: Arc::new(Mutex::new(inner)), checked: Arc::new(Mutex::new(checked)) }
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
        let newest = self.recent_written(TalkShare::Left).last().and_then(|line| split_hash(line).1.map(str::to_string));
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
    /// chained, the hash). A line with no plan ([`NO_PLAN`]) is a door line,
    /// any other a change line; [`Journal::note_as`] names the kind.
    pub fn note(&self, plan: &str, what: &str) -> Result<(), String> {
        let kind = if plan == NO_PLAN { Kind::Door } else { Kind::Change };
        self.note_as(kind, plan, what)
    }

    /// Write one line of this kind. While the journal is full some kinds
    /// are counted instead of written (see the file header); a line that
    /// is counted is `Ok`.
    pub fn note_as(&self, kind: Kind, plan: &str, what: &str) -> Result<(), String> {
        let mut inner = self.inner();
        let room = match &inner.target {
            Target::File { path, most, kept, keep_for } => room_for(kind, path, *most, *kept, *keep_for),
            Target::Memory(_) => Room::Write,
        };
        if room == Room::Drop && kind == Kind::Talk {
            if !std::mem::replace(&mut inner.talk_aside, true) {
                // Said once, past the limit by this one line.
                inner.write(Rotation::No, NO_PLAN, "the journal is full of recent lines; lines about looking and asking go to a share of their own (journal.log.talk) until its oldest file may be removed (journal_keep_days)")?;
            }
            return inner.write_talk(plan, what);
        }
        if kind == Kind::Talk {
            inner.talk_aside = false;
        }
        if room == Room::Drop {
            inner.dropped_door = inner.dropped_door.saturating_add(1);
            if inner.dropped_door == 1 {
                // Said once, past the limit by this one line.
                return inner.write(Rotation::No, NO_PLAN, "the journal is full of recent lines and its reserve for logins is spent; lines about logins and tokens are only counted until its oldest file may be removed (journal_keep_days)");
            }
            return Ok(());
        }
        if inner.dropped_door > 0 {
            let door = std::mem::take(&mut inner.dropped_door);
            inner.write(
                Rotation::No,
                NO_PLAN,
                &format!("{door} line(s) about logins and tokens were not written while the journal was full"),
            )?;
        }
        if room == Room::RemoveOldestEarly {
            inner.write(
                Rotation::Now,
                NO_PLAN,
                "the journal's reserve is spent: its oldest file is removed before journal_keep_days, so this change can be written",
            )?;
        }
        let rotation = if room == Room::Reserve { Rotation::No } else { Rotation::IfOldestMayGo };
        inner.write(rotation, plan, what)
    }

    /// The newest `count` lines, oldest first, the talk share's among them
    /// by their time (in one second, the journal's own come first). A
    /// file's tail is read after the journal's lock is let go, so a reader
    /// never makes a writer wait for its 64 KiB (research RQ-M4); a line
    /// being written at that moment (no newline yet) is left out.
    pub fn recent(&self, count: usize) -> Vec<String> {
        let lines = self.recent_written(TalkShare::Among);
        let skip = lines.len().saturating_sub(count);
        lines.into_iter().skip(skip).collect()
    }

    /// The tail of the journal, with or without its talk share.
    fn recent_written(&self, talk: TalkShare) -> Vec<String> {
        let path = match &self.inner().target {
            Target::Memory(lines) => return lines.clone(),
            Target::File { path, .. } => path.clone(),
        };
        let own = whole_lines(&read_tail(&path));
        match talk {
            TalkShare::Left => own,
            TalkShare::Among => by_time(own, whole_lines(&read_tail(&talk_path(&path)))),
        }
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
    ///
    /// A check goes on from where the last one ended (the stability
    /// department's RUN-2): only lines written since are read and hashed.
    /// Every file is walked again when a put-aside file changed or the
    /// current one shrank (a rotation, an edit), when the last walk found a
    /// break, and at least once every [`FULL_CHECK_EVERY`], so an edit that
    /// keeps a file's size still shows within a minute (A159).
    pub fn check(&self) -> Option<(Verified, usize)> {
        let chain = self.inner().chain.clone()?;
        let files = self.files();
        let (current, older) = files.split_last()?;
        let older_looks: Vec<FileLooks> = older.iter().map(|f| looks_of(f)).collect();
        let current_size = looks_of(current).map_or(0, |(size, _)| size);
        let resume = {
            let mut checked = lock(&self.checked);
            let every = checked.full_every;
            checked
                .resume
                .take()
                .filter(|r| r.full_at.elapsed() < every && r.older == older_looks && r.current == *current && current_size >= r.walked_to)
        };
        let (mut walk, mut read, from, full_at) = match resume {
            Some(r) => (ChainWalk::resumed(chain.as_ref(), r.walk), r.files_read, r.walked_to, r.full_at),
            None => {
                let mut walk = ChainWalk::new(chain.as_ref());
                let mut read = 0;
                for file in older {
                    walk_one(file, 0, &mut walk, &mut read);
                    if walk.found.broken.is_some() {
                        return Some((walk.found, read));
                    }
                }
                (walk, read, 0, Instant::now())
            }
        };
        let (was_there, walked) = walk_one(current, from, &mut walk, &mut read);
        if from > 0 && !was_there {
            // The file went between two checks: count it as read.
            read += 1;
        }
        if walk.found.broken.is_none() {
            if let Some((walked_to, state)) = walked {
                lock(&self.checked).resume =
                    Some(Resume { older: older_looks, current: current.clone(), walked_to, walk: state, files_read: read, full_at });
            }
        }
        Some((walk.found, read))
    }
}

/// Walk one file from `from`, counting it in `read` when it was read (or
/// could not be): whether it was there, and where its whole lines ended
/// with the walk's state there.
fn walk_one(file: &Path, from: u64, walk: &mut ChainWalk<'_>, read: &mut usize) -> (bool, Option<(u64, WalkState)>) {
    match walk_file(file, from, walk) {
        Ok(Some(ended)) => {
            *read += 1;
            (true, Some(ended))
        }
        Ok(None) => (false, Some((0, walk.state()))),
        Err(why) => {
            walk.stop(format!("{} could not be checked, so the lines after it cannot be shown to follow: {why}", file.display()));
            *read += 1;
            (true, None)
        }
    }
}

/// Whether [`Journal::recent_written`] reads the talk share too.
#[derive(Clone, Copy)]
enum TalkShare {
    Among,
    Left,
}

/// The whole lines of a tail (a line still being written has no newline).
fn whole_lines(tail: &str) -> Vec<String> {
    tail.rfind('\n').map_or("", |end| &tail[..end]).lines().map(str::to_string).collect()
}

/// Two runs of lines, each oldest first, as one run by the time each line
/// starts with; `first`'s line goes first when the two are of one second.
fn by_time(first: Vec<String>, second: Vec<String>) -> Vec<String> {
    let time = |line: &String| line.split(' ').next().unwrap_or_default().to_string();
    let mut merged = Vec::with_capacity(first.len() + second.len());
    let (mut first, mut second) = (first.into_iter().peekable(), second.into_iter().peekable());
    while let (Some(a), Some(b)) = (first.peek(), second.peek()) {
        let next = if time(b) < time(a) { second.next() } else { first.next() };
        merged.extend(next);
    }
    merged.extend(first);
    merged.extend(second);
    merged
}

/// The talk share's file beside the journal at `path` (RUN-13).
fn talk_path(path: &Path) -> PathBuf {
    let mut name = path.as_os_str().to_owned();
    name.push(".talk");
    PathBuf::from(name)
}

impl Inner {
    /// One line's text: the time, the plan, what happened, cut to leave
    /// `room` characters.
    fn text(&self, plan: &str, what: &str, room: usize) -> String {
        let text = format!("{} {} {}", utc_timestamp((self.clock)()), one_line(plan), one_line(what));
        text.chars().take(room).collect()
    }

    /// Write one talk line into the talk share: its file is put aside at
    /// half of `journal_most_kib`, the older one removed whatever its age.
    fn write_talk(&mut self, plan: &str, what: &str) -> Result<(), String> {
        let line = self.text(plan, what, LONGEST_LINE);
        let Target::File { path, most, .. } = &self.target else { return Ok(()) };
        let talk = talk_path(path);
        if needs_rotating(&talk, *most / 2, line.len()) {
            put_aside(&talk, 1)?;
        }
        append(&talk, &line)
    }

    /// Write one line now, putting the file aside first as `rotation` says.
    fn write(&mut self, rotation: Rotation, plan: &str, what: &str) -> Result<(), String> {
        let room = if self.chain.is_some() { LONGEST_LINE - HASH_HEX - 2 } else { LONGEST_LINE };
        let text = self.text(plan, what, room);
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
                match rotation {
                    Rotation::IfOldestMayGo => rotate_if_full(path, *most, *kept, *keep_for, line.len())?,
                    Rotation::Now => put_aside(path, *kept)?,
                    Rotation::No => {}
                }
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

/// A walk's state between two checks.
#[derive(Clone)]
struct WalkState {
    found: Verified,
    started: bool,
    seen: usize,
}

impl<'a> ChainWalk<'a> {
    fn new(chain: &'a dyn Fn(&str, &str) -> String) -> ChainWalk<'a> {
        ChainWalk { chain, found: Verified { head: GENESIS.to_string(), ..Verified::default() }, started: false, seen: 0 }
    }

    /// Go on from a state kept by an earlier check.
    fn resumed(chain: &'a dyn Fn(&str, &str) -> String, state: WalkState) -> ChainWalk<'a> {
        ChainWalk { chain, found: state.found, started: state.started, seen: state.seen }
    }

    fn state(&self) -> WalkState {
        WalkState { found: self.found.clone(), started: self.started, seen: self.seen }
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

/// Give every line of one file from byte `from` on to the walk, a line at
/// a time, without following a link someone else made. `Ok(None)`: the
/// file is not there. Otherwise where its whole lines end (a line still
/// being written has no newline yet), and the walk's state there, so a
/// later check can go on from it.
fn walk_file(file: &Path, from: u64, walk: &mut ChainWalk<'_>) -> Result<Option<(u64, WalkState)>, String> {
    let mut opened = match crate::no_links::open_without_links(file) {
        Ok(opened) => opened,
        Err(crate::no_links::Read::Answer(wick_core::Answer::NoSuchFile)) => return Ok(None),
        Err(crate::no_links::Read::Answer(wick_core::Answer::Failed(why)) | crate::no_links::Read::NotAllowed(why)) => return Err(why),
        Err(crate::no_links::Read::Answer(wick_core::Answer::Text(_))) => return Err("it could not be opened".into()),
    };
    opened.seek(SeekFrom::Start(from)).map_err(|e| format!("reading it failed: {e}"))?;
    let mut reader = BufReader::new(opened);
    let mut line = Vec::new();
    let mut whole = (from, walk.state());
    loop {
        line.clear();
        let got = (&mut reader).take(MOST_LINE_BYTES + 1).read_until(b'\n', &mut line).map_err(|e| format!("reading it failed: {e}"))?;
        if got == 0 {
            return Ok(Some(whole));
        }
        let ended = line.last() == Some(&b'\n');
        if ended {
            line.pop();
        } else if u64::try_from(got).unwrap_or(u64::MAX) > MOST_LINE_BYTES {
            return Err("it has a line longer than any line the journal writes".into());
        }
        if !walk.line(&String::from_utf8_lossy(&line)) {
            return Ok(Some(whole));
        }
        if ended {
            whole = (whole.0.saturating_add(u64::try_from(got).unwrap_or(u64::MAX)), walk.state());
        }
    }
}

/// `journal.log.<n>`.
fn numbered(path: &Path, n: u32) -> PathBuf {
    let mut name = path.as_os_str().to_owned();
    name.push(format!(".{n}"));
    PathBuf::from(name)
}

/// What to do with one more line of this kind (see the file header).
fn room_for(kind: Kind, path: &Path, most: u64, kept: u32, keep_for: Duration) -> Room {
    let adding = LONGEST_LINE;
    if !needs_rotating(path, most, adding) || old_enough_to_remove(&numbered(path, kept), keep_for) {
        return Room::Write;
    }
    let reserve = most.saturating_mul(RESERVE_FACTOR.saturating_sub(1));
    let ceiling = match kind {
        Kind::Change => most.saturating_add(reserve),
        Kind::Door => most.saturating_add(reserve / 2),
        Kind::Talk => most,
    };
    match (kind, needs_rotating(path, ceiling, adding)) {
        (_, false) => Room::Reserve,
        (Kind::Change, true) => Room::RemoveOldestEarly,
        (Kind::Door | Kind::Talk, true) => Room::Drop,
    }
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
/// ([`put_aside`]), but only when the oldest is old enough to go;
/// otherwise the file grows past `most` by this line (only door and change
/// lines are written then, see [`Journal::note_as`]).
fn rotate_if_full(path: &Path, most: u64, kept: u32, keep_for: Duration, adding: usize) -> Result<(), String> {
    if !needs_rotating(path, most, adding) || !old_enough_to_remove(&numbered(path, kept), keep_for) {
        return Ok(());
    }
    put_aside(path, kept)
}

/// Put the file aside as `<name>.1`, moving `.1` to `.2` and so on, and
/// dropping the oldest beyond `kept`.
fn put_aside(path: &Path, kept: u32) -> Result<(), String> {
    let old = |n: u32| numbered(path, n);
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

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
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

// ------------------------------------------------ the state view (ST-5)

/// The journal's lines: a table wick keeps on disk, in the state folder.
pub static LINES: Table = Table {
    id: "journal",
    plain: "The journal",
    expert: "journal.log and its put-aside files, each line chained to the one before (A159)",
    row: "one line: when, which plan, and what happened (the newest lines, as the System page reads them)",
    columns: &[
        Column { key: "when", plain: "When", expert: "UTC", shown: Shown::Open },
        Column { key: "plan", plain: "Plan", expert: "plan id, or - for a door line", shown: Shown::Open },
        Column { key: "what", plain: "What happened", expert: "the line's text; a login names its address", shown: Shown::Personal },
    ],
    held: Held::Disk,
    cap: Cap::Parameter(&JOURNAL_MOST),
    steps: &[
        Touch { at: At::Stage(Stage::Apply), writes: true, function: "Journal::note_as" },
        Touch { at: At::Request, writes: false, function: "Journal::recent" },
    ],
    source: file!(),
};

/// The key that makes the journal's chain: never shown, to anyone.
pub static KEY: Table = Table {
    id: "journal-key",
    plain: "The journal's key",
    expert: "journal.key: the HMAC key of the chain (owner-only file)",
    row: "the one key every line's chain value is made with",
    columns: &[
        Column { key: "file", plain: "File", expert: "path", shown: Shown::Open },
        Column { key: "key", plain: "Key", expert: "32 random bytes", shown: Shown::Secret },
    ],
    held: Held::Disk,
    cap: Cap::Constant("one key", 1),
    steps: &[
        Touch { at: At::Start, writes: false, function: "Journal::with_chain" },
        Touch { at: At::Stage(Stage::Apply), writes: false, function: "Inner::write" },
    ],
    source: file!(),
};

impl Journal {
    /// The journal's two tables, counted from its files' sizes, with at
    /// most `rows` of the newest lines copied out (0 for the list: no line
    /// is read). The key is counted and never read.
    pub fn state(&self, rows: usize) -> Vec<(Counted, Vec<Row>)> {
        let most = match &self.inner().target {
            Target::File { most, kept, .. } => Some((*most, *kept)),
            Target::Memory(_) => None,
        };
        let files = self.files();
        let bytes: u64 = files.iter().filter_map(|f| fs::metadata(f).ok()).map(|m| m.len()).sum();
        let lines = if rows == 0 { Vec::new() } else { self.recent(rows) };
        let line_rows: Vec<Row> = lines.iter().map(|line| line_row(line)).collect();
        // The lines are counted only by reading every file, which a count
        // never does: the total is not known, and the tail is what is read.
        let mut counted = Counted::rows_not_known(&LINES, to_size(bytes));
        counted.fullest = most.map(|(most, kept)| to_size(most.saturating_mul(u64::from(kept) + 1)));
        counted.cap_in_use = most.and_then(|(most, _)| i64::try_from(most / 1024).ok());
        let key = files.last().and_then(|f| f.parent()).map(|folder| folder.join("journal.key"));
        let key_bytes = key.as_ref().and_then(|k| fs::metadata(k).ok()).map(|m| m.len());
        let key_count = Counted::new(&KEY, usize::from(key_bytes.is_some()), to_size(key_bytes.unwrap_or(0)));
        let key_rows = key.filter(|_| rows > 0 && key_bytes.is_some()).map(|k| Row::new().cell("file", k.display().to_string()));
        vec![(counted, line_rows), (key_count, key_rows.into_iter().collect())]
    }
}

/// One journal line as a row: its time, its plan and what it says (the
/// chain value is left out).
fn line_row(line: &str) -> Row {
    let (text, _) = split_hash(line);
    let mut words = text.splitn(3, ' ');
    let mut next = || words.next().unwrap_or_default().to_string();
    Row::new().cell("when", next()).cell("plan", next()).cell("what", next())
}

fn to_size(bytes: u64) -> usize {
    usize::try_from(bytes).unwrap_or(usize::MAX)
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
        assert!(everything.contains("about logins and tokens were not written while the journal was full"), "and counted");
        assert!(journal.recent(1)[0].ends_with("p-2 kept by the owner"), "a change is always written");
        let total = folder_bytes(&folder);
        assert!(total < 3 * 4096 + 4096 / 2 + MOST_LINE_BYTES, "the flood stopped at half the reserve: {total} bytes");
        let _ = fs::remove_dir_all(&folder);
    }

    /// Black-box M5 and research RQ-L4: a reading agent's calls filled the
    /// journal, and then wrong passwords were no longer written at all.
    #[test]
    fn with_the_journal_full_of_talk_wrong_passwords_are_still_written() {
        let folder = std::env::temp_dir().join(format!("wick-journal-talk-{}", std::process::id()));
        let _ = fs::remove_dir_all(&folder);
        let path = folder.join("journal.log");
        let (most, kept) = (4096, 1);
        let journal = Journal::in_file(path.clone(), most, kept).keeping_files_for(30).with_clock(board_time);
        for _ in 0..10_000 {
            assert!(journal.note_as(Kind::Talk, NO_PLAN, "the agent \"desk\" called look (system): fine").is_ok());
        }
        for n in 0..10_000 {
            assert!(journal.note_as(Kind::Talk, &format!("p-{n:08x}"), "the agent \"desk\" proposed a change to time-server").is_ok());
        }
        let after_talk = folder_bytes(&folder);
        assert!(after_talk <= (u64::from(kept) + 2) * most + 2 * MOST_LINE_BYTES, "the files and the talk share: {after_talk} bytes");
        assert!(journal.note(NO_PLAN, "wrong password from 10.77.0.66").is_ok());
        let everything: String = journal.files().iter().filter_map(|f| fs::read_to_string(f).ok()).collect();
        assert!(everything.contains("wrong password from 10.77.0.66"), "the door line is written");
        assert!(everything.contains("go to a share of their own"), "the talk went aside, and the journal says so");
        let _ = fs::remove_dir_all(&folder);
    }

    /// The stability department's RUN-13: four minutes of an agent's
    /// proposals filled every file, and for the 30 days after the monitor's
    /// outage and drop lines were only counted. Talk now has a share of its
    /// own, so the newest talk is always written, and nothing else is moved.
    #[test]
    fn with_the_journal_full_of_an_agents_proposals_an_outage_line_is_still_written() {
        let folder = std::env::temp_dir().join(format!("wick-journal-share-{}", std::process::id()));
        let _ = fs::remove_dir_all(&folder);
        let path = folder.join("journal.log");
        let (most, kept) = (4096, 2);
        let journal =
            Journal::in_file(path.clone(), most, kept).keeping_files_for(30).with_clock(board_time).with_chain(chain_of(toy_chain));
        assert!(journal.note(NO_PLAN, "the owner logged in from 10.77.0.2").is_ok());
        let proposal = "the agent \"desk\" proposed a change to time-server: 1 step(s), low impact";
        for n in 0..30_000 {
            assert!(journal.note_as(Kind::Talk, &format!("p-{n:08x}"), proposal).is_ok());
        }
        assert!(journal.note_as(Kind::Talk, NO_PLAN, "health check internet: down (no answer)").is_ok());
        assert!(journal.recent(5).iter().any(|l| l.contains("health check internet: down")), "{:?}", journal.recent(5));
        for n in 30_000..31_000 {
            assert!(journal.note_as(Kind::Talk, &format!("p-{n:08x}"), proposal).is_ok());
        }
        assert!(journal.note(NO_PLAN, "wrong password from 10.77.0.66").is_ok());
        let everything: String = journal.files().iter().filter_map(|f| fs::read_to_string(f).ok()).collect();
        assert!(everything.contains("wrong password from 10.77.0.66"), "a door line still goes into the chained journal");
        assert!(everything.contains("the owner logged in from 10.77.0.2"), "the flood pushed out no door line");
        assert_eq!(journal.check().map(|(found, _)| found.broken), Some(None), "the chain is whole");
        let total = folder_bytes(&folder);
        assert!(total <= (u64::from(kept) + 1) * 2 * most + most + 2 * MOST_LINE_BYTES, "bounded: {total} bytes");
        let _ = fs::remove_dir_all(&folder);
    }

    #[test]
    fn the_talk_share_is_shown_among_the_journals_lines_by_their_time() {
        let lines = |list: &[&str]| list.iter().map(|l| l.to_string()).collect::<Vec<_>>();
        let own = lines(&["2026-12-01T00:00:01Z - a", "2026-12-01T00:00:03Z p-1 c", "2026-12-01T00:00:04Z - d"]);
        let talk = lines(&["2026-12-01T00:00:02Z - b", "2026-12-01T00:00:03Z - c2", "2026-12-01T00:00:05Z - e"]);
        let merged: Vec<String> = by_time(own, talk).iter().map(|l| l.rsplit(' ').next().unwrap_or_default().to_string()).collect();
        assert_eq!(merged, ["a", "b", "c", "c2", "d", "e"]);
    }

    /// The bytes of every file in `folder`.
    fn folder_bytes(folder: &Path) -> u64 {
        fs::read_dir(folder).map(|d| d.flatten().filter_map(|e| e.metadata().ok()).map(|m| m.len()).sum()).unwrap_or(0)
    }

    /// The stability department's RUN-1: with every put-aside file young, a
    /// line that carries a plan id was always written, so a soak that made
    /// plans grew the journal to 6.67 MB against a 1 MB limit.
    #[test]
    fn a_flood_of_plan_lines_into_a_full_journal_stays_bounded() {
        let folder = std::env::temp_dir().join(format!("wick-journal-plans-{}", std::process::id()));
        let _ = fs::remove_dir_all(&folder);
        let path = folder.join("journal.log");
        let (most, kept) = (4096, 2);
        let journal =
            Journal::in_file(path.clone(), most, kept).keeping_files_for(30).with_clock(board_time).with_chain(chain_of(toy_chain));
        for n in 0..10_000 {
            assert!(journal.note(&format!("p-{n:08x}"), "the owner applied a change to time-server: 1 step(s), low impact").is_ok());
        }
        let total = folder_bytes(&folder);
        assert!(total <= (u64::from(kept) + 1) * 2 * most + MOST_LINE_BYTES, "{total} bytes");
        assert!(journal.recent(1)[0].contains("p-0000270f"), "the newest change is written");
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
        for n in 0..36 {
            assert!(journal.note(&format!("p-{n}"), "applied a change to the wireless network").is_ok());
        }
        let size = fs::metadata(&path).map(|m| m.len()).unwrap_or(0);
        assert!(size > 2048, "the current file grew past its size into its reserve: {size} bytes");
        let Some((found, files)) = journal.check() else { panic!("a chained file journal is checked") };
        assert_eq!((found.checked, found.broken.clone(), files), (36, None, 2));
        assert_eq!(Some(found.head), journal.head(), "the head is the newest line's");
        let text = fs::read_to_string(&path).unwrap_or_default();
        assert!(fs::write(&path, text.replacen("p-25 applied", "p-25 APPLIED", 1)).is_ok());
        // The next whole walk (at most FULL_CHECK_EVERY away) finds it.
        lock(&journal.checked).full_every = Duration::ZERO;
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

    /// The stability department's RUN-2: any new line made the next check
    /// walk every file again, so the System page slowed down with every
    /// minute of a busy router. A check now goes on from where the last
    /// one ended, and walks everything again only once [`FULL_CHECK_EVERY`]
    /// has passed (A159), or when a file shrank or an older one changed.
    #[test]
    fn a_check_goes_on_from_where_the_last_one_ended() {
        use std::sync::atomic::{AtomicUsize, Ordering};
        let folder = std::env::temp_dir().join(format!("wick-journal-resume-{}", std::process::id()));
        let _ = fs::remove_dir_all(&folder);
        let path = folder.join("journal.log");
        let hashed = Arc::new(AtomicUsize::new(0));
        let counting = Arc::clone(&hashed);
        let chain: Chain = Arc::new(move |previous: &str, text: &str| {
            counting.fetch_add(1, Ordering::SeqCst);
            toy_chain(previous, text)
        });
        let journal = Journal::in_file(path.clone(), 4 << 20, 2).with_clock(board_time).with_chain(chain);
        for n in 0..30_000 {
            assert!(journal.note(&format!("p-{n}"), "applied a change to the wireless network").is_ok());
        }
        assert!(fs::metadata(&path).map(|m| m.len()).unwrap_or(0) > 3 << 20, "a journal of a few MB");
        let Some((first, _)) = journal.check() else { panic!("checked") };
        assert_eq!((first.checked, first.broken.clone()), (30_000, None));
        assert!(journal.note(NO_PLAN, "the owner logged in from 10.77.0.2").is_ok());
        hashed.store(0, Ordering::SeqCst);
        let Some((second, _)) = journal.check() else { panic!("checked again") };
        assert_eq!((second.checked, second.broken.clone(), Some(second.head.clone())), (30_001, None, journal.head()));
        assert!(hashed.load(Ordering::SeqCst) <= 2, "only the new line was hashed: {}", hashed.load(Ordering::SeqCst));

        // An edit to an old line of the same length is found by the next
        // whole walk, which A159 promises within a minute.
        let text = fs::read_to_string(&path).unwrap_or_default();
        assert!(fs::write(&path, text.replacen("p-150 applied", "p-150 APPLIED", 1)).is_ok());
        lock(&journal.checked).full_every = Duration::ZERO;
        let Some((third, _)) = journal.check() else { panic!("checked a third time") };
        assert!(third.broken.is_some(), "the edit is found by the whole walk");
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
