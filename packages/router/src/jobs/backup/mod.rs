//! The backup job: keeps a copy of the router's settings, and puts one back.
//!
//! In plain words: getting the router just right takes time. A backup is a
//! copy of every choice you made (the Wi-Fi name, the fixed addresses, the
//! roads), kept on the router in a folder of its own, and shown as text so
//! you can keep it on your own computer too. If a change goes wrong, or you
//! move to a new router, you open the copy, read what it would change, and
//! put it back one job at a time, each through that job's own plan. Secrets
//! (like the Wi-Fi password) are either locked inside the copy with a
//! passphrase only you know, or left out of it altogether.
//!
//! This file is the **job**: settings, form, checks, looks and page, and the
//! steps both ways share (add a pasted copy, restore, close, forget). Three
//! helper files serve both ways: [`archive`] is the copy's format (what it
//! holds, leaving secrets out, checking an opened one), [`restored`]
//! compares a copy with what is kept now and fills each job's form from it,
//! and [`carry`] takes a pasted copy in. Two ways do the job, each in its
//! own file:
//!
//! - [`gpg`]: seals every copy with a passphrase (OpenPGP symmetric
//!   encryption, AES-256, made by the `gpg` program). Secrets stay inside.
//! - [`plain`]: no passphrase. Every secret is left out of the copy, and the
//!   copy says which; restoring keeps the router's current secrets.
//!
//! Expert terms: configuration backup and restore; OpenPGP symmetric
//! encryption with an integrity check (GnuPG, `--symmetric --cipher-algo
//! AES256 --armor`; RFC 9580 describes the current OpenPGP format); a
//! staged import: restored settings are proposals, applied job by job under
//! apply-keep-undo (docs/standard.md F-08, E-02, E-05).
//!
//! What a copy holds: each job's settings file, `/etc/wick/<job id>.json`,
//! for every job the registry knows. Each of those files is named one by
//! one in [`READS`], so `/etc/wick/wickd.json` (the admin password's hash,
//! the agents' tokens and how much each may do) is outside what this job
//! may read, and nothing in this job ever writes a settings file the owner
//! kept (docs/standard.md F-08, D-08). The backup job's own settings are
//! copied but never restored.
//!
//! What is read: every job's settings file (as files: this job never reads
//! another job's settings through that job), the list of copies in
//! `/var/lib/wick/backups` (`ls -1`), the clock (`date -u`), an opened copy
//! waiting in the private staging folder
//! (`/var/lib/wick/backup-staging/restore.json`), the restored settings
//! waiting in `/etc/wick/restored/`, and the copy the owner asked to see.
//!
//! What Apply does, one action at a time (the action, the copy's name, a
//! pasted copy and the passphrase are never stored):
//!
//! - **Make a backup**: write a new copy. Undo removes it. Sealed (the gpg
//!   way) it is high impact: it holds every secret, readable by whoever
//!   knows the passphrase given, so an agent's waits for the owner (round-3
//!   judging WB3-04). Plain (no secrets), low impact.
//! - **Add a pasted backup** (low impact): write the pasted copy into the
//!   backups folder. Undo removes it.
//! - **Open a backup** (low impact): unseal or copy it into the private
//!   staging folder, where the page checks it. Undo removes it.
//! - **Restore** (low impact): write the opened copy's settings of each job
//!   that differs into `/etc/wick/restored/<job id>.json`, then remove the
//!   opened copy. Nothing reads that folder but this page: not the jobs, and
//!   not `wickd apply-kept` at boot. Each job's settings then go through
//!   that job's own plan, apply and keep, from the form this page offers.
//!   Undo removes what was written.
//! - **Close** (low impact): remove the opened copy without restoring it.
//! - **Forget** (low impact): remove the restored settings waiting here.
//! - **Factory reset** (low impact, row 98): leave every other job's
//!   defaults in the waiting room, as a restore would, for each job whose
//!   kept settings differ from them. Each default names the way that job
//!   runs now (switching ways is not offered), and goes through that job's
//!   own plan, apply and keep, from this page, like restored settings:
//!   never a blind wipe. What stays is said on the page: wickd.json (the
//!   admin password, the agents' tokens, where the pages answer), the
//!   journal, the kept backups, the usage history, the TLS certificate,
//!   this job's own settings, and Ubuntu itself.

pub mod archive;
pub mod carry;
pub mod gpg;
pub mod plain;
pub mod restored;

use std::fmt;

use serde::{Deserialize, Serialize};
use serde_json::Value;
use wick_core::{
    Action, Allow, Answer, Answers, Change, Changes, Choice, ColumnName, Command, Field, FieldKind, Job, Look, Metric, Node, Parameter,
    Problem, Reading, Status, Step, Tuning,
};

use crate::concept::Concept;
use crate::programs::date;
use archive::{check_opened, leaves_out, secrets_in_copy, Opened, Restoring};
use carry::{Pasted, PASTED_LINES_MOST};
use restored::{Comparison, Difference};

pub const ABOUT: wick_core::About = wick_core::About {
    id: "backup",
    title: "Backup",
    expert: "configuration backup and restore (sealed with OpenPGP, or plain without secrets)",
    summary: "Keep a copy of the settings, and put it back.",
    parameters: &[MOST_BACKUPS, LARGEST_BACKUP, SHORTEST_PASSPHRASE],
    guide: include_str!("../../../../../docs/manual/backup.md"),
    source: file!(),
    wickd: wick_core::FromWickd { card: Some(wick_core::WickdCard::BackupFiles), ..wick_core::FromWickd::NOTHING },
};

pub const MOST_BACKUPS: Parameter = Parameter {
    key: "most_backups",
    label: "Most backups kept",
    help: "How many copies may be kept on the router. A new one is refused when there are this many; remove an old one first.",
    unit: "backups",
    default: 10,
    min: 1,
    max: 100,
};

pub const LARGEST_BACKUP: Parameter = Parameter {
    key: "largest_backup_kib",
    label: "Largest backup",
    help:
        "The biggest copy this page makes, takes in or opens. A bigger one is refused, so a broken or hostile file cannot fill the router's memory.",
    unit: "KiB",
    default: 2048,
    min: 64,
    max: 10_240,
};

pub const SHORTEST_PASSPHRASE: Parameter = Parameter {
    key: "shortest_passphrase",
    label: "Shortest passphrase",
    help:
        "The fewest characters a passphrase that seals a backup may have. A few unrelated words make a long one that is easy to remember.",
    unit: "characters",
    default: 15,
    min: 8,
    max: 128,
};

/// The folder every job's settings file is in, on the board.
pub const SETTINGS_FOLDER: &str = crate::machine::SETTINGS_FOLDER;

/// Where copies are kept. Made owner-only (mode 700) before each new copy.
pub const BACKUPS_FOLDER: &str = "/var/lib/wick/backups";

/// The private folder (mode 700) where a passphrase, a copy being sealed or
/// an opened copy wait for one step.
pub const STAGING_FOLDER: &str = "/var/lib/wick/backup-staging";

/// An opened copy, checked by the page before it can be restored.
pub const OPENED: &str = "/var/lib/wick/backup-staging/restore.json";

/// The waiting room of a restore (mode 700): one proposal per job, which
/// only this page reads. Never read at boot: `wickd apply-kept` reads only
/// the settings the owner kept, `/etc/wick/<job id>.json`.
pub const RESTORED_FOLDER: &str = "/etc/wick/restored";

/// The longest name a copy may have (before its `.json` or `.json.asc`).
const NAME_MOST: usize = 48;

/// The most characters of a job's own reason for refusing settings that the
/// page repeats.
const REASON_SHOWN_MOST: usize = 200;

/// How many differences of one job the page lists; the rest are counted.
const DIFFERENCES_SHOWN: usize = 40;

// What both ways read and may change. Each way lists them in its own
// declaration; they are named once here so both say the same thing.

/// The list of copies kept on the router.
pub const READ_BACKUPS: Allow = Allow::Program { program: "ls", args: &["-1", "--", "/var/lib/wick/backups"] };

/// What both ways read: each job's settings file, by its name, then the list
/// of copies and the clock. A settings file is never allowed as
/// `/etc/wick/*.json`, because that `*` would also cover
/// `/etc/wick/wickd.json`; the declaration is the second lock, so a mistake
/// in this job's code still could not read it (judging round 2, WB2-17).
/// A test checks the list against the registry, so a new job cannot be
/// left out of backups.
pub const READS: &[Allow] = &[
    Allow::File { path: "/etc/wick/access-rules.json" },
    Allow::File { path: "/etc/wick/address-pool.json" },
    Allow::File { path: "/etc/wick/address-sharing.json" },
    Allow::File { path: "/etc/wick/admin-access.json" },
    Allow::File { path: "/etc/wick/backup.json" },
    Allow::File { path: "/etc/wick/blocklist.json" },
    Allow::File { path: "/etc/wick/board.json" },
    Allow::File { path: "/etc/wick/devices.json" },
    Allow::File { path: "/etc/wick/diagnostics.json" },
    Allow::File { path: "/etc/wick/door-forwarding.json" },
    Allow::File { path: "/etc/wick/gatekeeper.json" },
    Allow::File { path: "/etc/wick/guest-network.json" },
    Allow::File { path: "/etc/wick/health-checks.json" },
    Allow::File { path: "/etc/wick/home-network.json" },
    Allow::File { path: "/etc/wick/hosting.json" },
    Allow::File { path: "/etc/wick/ipv6.json" },
    Allow::File { path: "/etc/wick/load-balancing.json" },
    Allow::File { path: "/etc/wick/name-lookup.json" },
    Allow::File { path: "/etc/wick/road-map.json" },
    Allow::File { path: "/etc/wick/road-rules.json" },
    Allow::File { path: "/etc/wick/schedules.json" },
    Allow::File { path: "/etc/wick/software.json" },
    Allow::File { path: "/etc/wick/system.json" },
    Allow::File { path: "/etc/wick/time-server.json" },
    Allow::File { path: "/etc/wick/traffic-shaping.json" },
    Allow::File { path: "/etc/wick/tunnel.json" },
    Allow::File { path: "/etc/wick/uplink.json" },
    Allow::File { path: "/etc/wick/usage.json" },
    Allow::File { path: "/etc/wick/wireless-network.json" },
    READ_BACKUPS,
    date::READ_UTC_NOW,
];

pub const MAKE_BACKUPS_FOLDER: Change = Change::low(
    Allow::Program { program: "install", args: &["-d", "-m", "700", "/var/lib/wick/backups"] },
    "makes the backups folder, readable by wickd's user only; nothing the router uses reads it",
);
pub const MAKE_STAGING_FOLDER: Change = Change::low(
    Allow::Program { program: "install", args: &["-d", "-m", "700", "/var/lib/wick/backup-staging"] },
    "makes the private staging folder, readable by wickd's user only",
);
pub const HOLD_OPENED: Change = Change::low(
    Allow::File { path: "/var/lib/wick/backup-staging/restore.json" },
    "holds an opened copy in the private staging folder until it is restored or closed; nothing the router uses reads it",
);
pub const OPEN_PLAIN: Change = Change::low(
    Allow::Program { program: "cp", args: &["--", "/var/lib/wick/backups/*.json", "/var/lib/wick/backup-staging/restore.json"] },
    "copies a plain backup into the private staging folder so the page can check it; nothing the router uses reads it",
);
pub const WRITE_PLAIN: Change = Change::low(
    Allow::File { path: "/var/lib/wick/backups/*.json" },
    "writes a plain backup (made here with every secret left out, or pasted in); nothing the router uses reads it",
);
pub const WRITE_SEALED_TEXT: Change = Change::low(
    Allow::File { path: "/var/lib/wick/backups/*.json.asc" },
    "writes a sealed backup pasted in (or removes one a plan just made, when it is undone); nothing the router uses reads it",
);
pub const MAKE_RESTORED_FOLDER: Change = Change::low(
    Allow::Program { program: "install", args: &["-d", "-m", "700", "/etc/wick/restored"] },
    "makes the waiting room for restored settings, readable by wickd's user only",
);
pub const WRITE_RESTORED: Change = Change::low(
    Allow::File { path: "/etc/wick/restored/*.json" },
    "leaves a job's restored settings in the waiting room, for that job's own plan; no job uses them, and the next start never reads them",
);

pub struct Backup;

/// What the owner wants. Stored as `backup.json`: the parameters, and
/// which copy the page shows. The action, the copy's name and a pasted copy
/// are for one plan and are never stored (the passphrase is the gpg way's,
/// and never stored either).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Settings {
    #[serde(skip)]
    pub task: Task,
    #[serde(skip)]
    pub name: Option<BackupName>,
    #[serde(skip)]
    pub pasted: Option<Pasted>,
    /// Text was pasted but is not a backup: reading it already said why,
    /// so the check does not add "paste the whole text" (K-46).
    #[serde(skip)]
    pub pasted_unreadable: bool,
    /// The copy whose text the page shows, to save it off the router.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shown: Option<BackupName>,
    #[serde(default)]
    pub tuning: Tuning,
}

/// The one thing a plan does.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Task {
    /// Only save the settings below (the parameters, the copy shown).
    #[default]
    Nothing,
    /// Make a new copy.
    Save,
    /// Keep a pasted copy with the others.
    BringIn,
    /// Unseal (or copy) a kept copy into the staging folder, to check it.
    Open,
    /// Leave the opened copy's settings in the waiting room, job by job.
    Restore,
    /// Remove the opened copy without restoring it.
    Close,
    /// Remove the restored settings waiting in the waiting room.
    Forget,
    /// Leave every other job's defaults in the waiting room (parity.md 3.3 row 98).
    Reset,
}

impl Task {
    const ALL: [(Task, &'static str, &'static str); 8] = [
        (Task::Nothing, "nothing", "Nothing (only save the settings below)"),
        (Task::Save, "save", "Make a backup now"),
        (Task::BringIn, "add-pasted", "Add the backup pasted below to the kept ones"),
        (Task::Open, "open", "Open a backup to check it before restoring"),
        (Task::Restore, "restore", "Restore the opened backup: each job then plans its own change"),
        (Task::Close, "close", "Close the opened backup without restoring"),
        (Task::Forget, "forget", "Forget the restored settings waiting on this page"),
        (Task::Reset, "reset", "Factory reset: offer every job's defaults here, each for its own plan"),
    ];

    fn value(self) -> &'static str {
        Task::ALL.iter().find(|(task, _, _)| *task == self).map_or("nothing", |(_, value, _)| value)
    }

    fn from_value(value: &str) -> Option<Task> {
        Task::ALL.iter().find(|(_, v, _)| *v == value).map(|(task, _, _)| *task)
    }
}

/// A copy's name: lower-case letters, digits and `-`, 1 to 48, starting
/// with a letter or a digit. It becomes part of a file name and a command
/// argument, so nothing else may be in it (no `/`, no `.`, never a leading
/// `-`).
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct BackupName(String);

impl BackupName {
    pub fn parse(text: &str) -> Result<BackupName, String> {
        let shaped = (1..=NAME_MOST).contains(&text.len())
            && text.starts_with(|c: char| c.is_ascii_lowercase() || c.is_ascii_digit())
            && text.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-');
        if shaped {
            Ok(BackupName(text.to_string()))
        } else {
            Err(format!(
                "\"{}\" is not a backup name: use lower-case letters, digits and -, up to {NAME_MOST}, starting with a letter or a digit (like 2026-12-01 or before-new-wifi).",
                clean(text)
            ))
        }
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for BackupName {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl TryFrom<String> for BackupName {
    type Error = String;
    fn try_from(text: String) -> Result<BackupName, String> {
        BackupName::parse(&text)
    }
}

impl From<BackupName> for String {
    fn from(name: BackupName) -> String {
        name.0
    }
}

/// How a copy was made, which its file name says.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// Sealed with a passphrase, as letters and digits (ASCII armour):
    /// `<name>.json.asc`. Every sealed copy made now is one.
    SealedText,
    /// Sealed with a passphrase, as raw bytes: `<name>.json.gpg`. Made
    /// before copies were armoured; it can be opened, not shown.
    Sealed,
    /// Plain, secrets left out: `<name>.json`.
    Plain,
}

impl Kind {
    /// The end of its file name.
    fn suffix(self) -> &'static str {
        match self {
            Kind::SealedText => ".json.asc",
            Kind::Sealed => ".json.gpg",
            Kind::Plain => ".json",
        }
    }

    pub fn sealed(self) -> bool {
        self != Kind::Plain
    }
}

/// One copy kept on the router.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Kept {
    pub name: BackupName,
    pub kind: Kind,
}

impl Kept {
    /// Its file name: `nightly.json.asc`, `nightly.json.gpg` or `nightly.json`.
    pub fn file(&self) -> String {
        format!("{}{}", self.name, self.kind.suffix())
    }

    pub fn path(&self) -> String {
        format!("{BACKUPS_FOLDER}/{}", self.file())
    }
}

/// A settings file's content. It may hold a secret (the Wi-Fi password), so
/// `{:?}` never shows it.
#[derive(Clone, PartialEq)]
pub struct Private(pub Value);

impl fmt::Debug for Private {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Private((hidden))")
    }
}

/// What the machine holds, as this job sees it. Every way fills these.
#[derive(Debug, Default)]
pub struct Seen {
    /// Each job's settings file found now, by job id.
    pub files: Vec<(String, Private)>,
    /// Job ids whose settings file is there but is not a JSON object.
    pub unreadable: Vec<String>,
    /// The copies kept on the router; `None` when the folder could not be
    /// listed.
    pub kept: Option<Vec<Kept>>,
    /// Files in the backups folder that are not copies this page made.
    pub others: usize,
    /// The time now, from the router's clock (UTC), if it could be read.
    pub now: Option<String>,
    /// An opened copy waiting in the staging folder, checked.
    pub opened: Option<Opened>,
    /// Restored settings waiting for their job's plan, by job.
    pub waiting: Vec<Waiting>,
    /// The copy the page shows as text, to save it off the router.
    pub shown: Option<Shown>,
    /// This way seals copies with a passphrase.
    pub seals: bool,
    /// What this way leaves out of a copy, by job id (`settings.password`).
    pub leaves_out: Vec<(String, Vec<String>)>,
    pub source: String,
    pub notes: Vec<String>,
}

/// Restored settings of one job, waiting in the waiting room.
#[derive(Debug)]
pub struct Waiting {
    pub id: String,
    /// The job's plain name ("Wireless network").
    pub title: &'static str,
    /// What differs from the settings kept now; `Err` when they cannot be
    /// used by that job any more.
    pub comparison: Result<Comparison, String>,
}

/// A kept copy the page points to. Its text is never on the page: the
/// page is also what an agent's look reads, and a copy sealed with a
/// passphrase the agent chose would hand it every secret (round-3 judging
/// WB3-04). The logged-in owner takes it off the router as a file from
/// wickd's own download link (`/backups/<name>`), which no token reaches.
#[derive(Debug)]
pub struct Shown {
    pub copy: Kept,
    /// Why it cannot be downloaded as text, if it cannot.
    pub problem: Option<String>,
}

impl Job for Backup {
    type Settings = Settings;
    type Seen = Seen;

    fn about(&self) -> wick_core::About {
        ABOUT
    }

    fn page(&self, settings: &Settings, seen: &Seen) -> Node<Action> {
        draw_page(settings, seen)
    }

    fn fields(&self, s: &Settings) -> Vec<Field> {
        let options = Task::ALL.iter().map(|(_, value, label)| Choice::new(value, label)).collect();
        let name_text = |name: Option<&BackupName>| name.map(BackupName::to_string).unwrap_or_default();
        let mut fields = vec![
            Field::new(
                "task",
                "What to do",
                "backup action (not stored)",
                "Make a copy of the settings, add one you pasted, open one to check it, restore the opened one, close it, or forget restored settings. Nothing runs until you see the plan.",
                FieldKind::Choice { options },
                s.task.value(),
            ),
            Field::new(
                "name",
                "Backup name",
                "archive name (not stored)",
                "The name of a new or pasted copy, or of the copy to open, as listed on this page: lower-case letters, digits and -, like 2026-12-01.",
                FieldKind::Text { max_len: NAME_MOST },
                name_text(s.name.as_ref()),
            ),
            Field::new(
                "pasted",
                "Paste a backup",
                "backup text: ASCII-armoured OpenPGP or plain JSON (not stored)",
                "To bring back a copy you kept off the router: paste its whole text here, give it a name above, and choose \"Add the backup pasted below\". It is then kept with the others, ready to open. The whole form must fit in the server's request_limit_kib first (64 KiB unless raised with \"tuning\": {\"request_limit_kib\": …} in wickd.json); that cuts before the line count or Largest backup does.",
                FieldKind::Lines { example: "-----BEGIN PGP MESSAGE-----".into(), max_lines: PASTED_LINES_MOST },
                "",
            ),
            Field::new(
                "shown",
                "Point to this backup",
                "export (stored)",
                "The name of a kept copy to point to at the bottom of this page, with the link that downloads it as a file to your own computer (only you, logged in, can follow it). Leave it empty to point to none.",
                FieldKind::Text { max_len: NAME_MOST },
                name_text(s.shown.as_ref()),
            ),
        ];
        fields.extend(s.tuning.fields(ABOUT.parameters));
        fields
    }

    fn take(&self, s: &mut Settings, changes: &Changes) -> Vec<Problem> {
        let mut problems = Vec::new();
        if let Some(value) = changes.get("task") {
            // The form already checked it is one of the offered values.
            s.task = Task::from_value(value).unwrap_or_default();
        }
        for (key, slot) in [("name", &mut s.name), ("shown", &mut s.shown)] {
            match changes.get(key).map(str::trim) {
                None => {}
                Some("") => *slot = None,
                Some(text) => match BackupName::parse(text) {
                    Ok(name) => *slot = Some(name),
                    Err(why) => problems.push(Problem::about(key, why)),
                },
            }
        }
        match changes.get("pasted") {
            None | Some("") => s.pasted = None,
            Some(text) => match Pasted::parse(text) {
                Ok(pasted) => s.pasted = Some(pasted),
                Err(why) => {
                    s.pasted_unreadable = true;
                    problems.push(Problem::about("pasted", why));
                }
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

    fn metrics(&self, _settings: &Settings, seen: &Seen) -> Vec<Metric> {
        metrics(seen)
    }
}

/// The numbers backup measures now: the copies kept on the router, the
/// settings files a copy would hold (and those that cannot be read), and
/// the restored settings waiting for their job's plan. A folder that could
/// not be listed is not known.
fn metrics(seen: &Seen) -> Vec<Metric> {
    let count = |n: usize| Reading::Count(u64::try_from(n).unwrap_or(u64::MAX));
    let kept = seen.kept.as_ref().map_or_else(|| Reading::Unknown("the backups folder could not be listed".into()), |k| count(k.len()));
    let unreadable = Reading::State { words: seen.unreadable.len().to_string(), good: Some(seen.unreadable.is_empty()) };
    vec![
        Metric::new("copies_kept", "Copies kept on the router", "backup archives in the backups folder", kept),
        Metric::new("settings_files", "Settings files a copy holds", "job settings files found", count(seen.files.len())),
        Metric::new("settings_unreadable", "Settings files that cannot be read", "settings files that are not a JSON object", unreadable),
        Metric::new("restores_waiting", "Restored settings waiting", "restored job settings awaiting a plan", count(seen.waiting.len())),
        Metric::new(
            "copies_sealed",
            "Copies are sealed",
            "encrypted with a passphrase (gpg)",
            Reading::State { words: if seen.seals { "yes" } else { "no: secrets are left out" }.into(), good: None },
        ),
    ]
}

fn check_settings(s: &Settings, seen: &Seen) -> Vec<Problem> {
    let mut problems = check_shown(s, seen);
    match s.task {
        Task::Nothing => {}
        Task::Save => {
            problems.extend(check_new_name(s, seen));
            if seen.files.is_empty() {
                problems.push(Problem::general(format!(
                    "No job settings files were found in {SETTINGS_FOLDER}, so there is nothing to copy (is wickd using another settings folder?)."
                )));
            }
            let size = archive::make_copy(seen, None).len();
            if size > largest(s) {
                problems.push(Problem::general(format!(
                    "This backup would be {} KiB, more than \"Largest backup\" allows ({} KiB).",
                    size / 1024,
                    largest(s) / 1024
                )));
            }
        }
        Task::BringIn => {
            problems.extend(check_new_name(s, seen));
            match &s.pasted {
                None if s.pasted_unreadable => {}
                None => problems.push(Problem::about("pasted", "Paste the whole text of the backup to add.")),
                Some(pasted) if pasted.text.len() > largest(s) => problems.push(Problem::about(
                    "pasted",
                    format!(
                        "The backup is {} KiB, more than \"Largest backup\" allows ({} KiB).",
                        pasted.text.len() / 1024,
                        largest(s) / 1024
                    ),
                )),
                Some(_) => {}
            }
        }
        Task::Open => {
            match s.name.as_ref() {
                None => problems.push(Problem::about("name", "Give the name of the backup to open, as listed on this page.")),
                Some(name) if find_kept(seen, name).is_none() => {
                    problems.push(Problem::about("name", format!("There is no backup called {name} on this router.")))
                }
                Some(_) => {}
            }
            if seen.opened.is_some() {
                problems.push(Problem::general("A backup is already open. Restore it or close it first."));
            }
        }
        Task::Restore => match &seen.opened {
            None => problems.push(Problem::general("No backup is open. Open one first, check what it holds, then restore it.")),
            Some(opened) => {
                problems.extend(opened.problems.iter().map(|p| Problem::general(format!("The opened backup cannot be restored: {p}"))))
            }
        },
        Task::Close => {
            if seen.opened.is_none() {
                problems.push(Problem::general("No backup is open, so there is nothing to close."));
            }
        }
        Task::Reset => {
            if seen.opened.is_some() || !seen.waiting.is_empty() {
                problems.push(Problem::general(
                    "Close the opened backup and finish or forget the restored settings waiting here first: a reset uses the same waiting room.",
                ));
            } else if defaults_differing(seen).is_empty() {
                problems.push(Problem::general("Every job's kept settings are its defaults already: there is nothing to reset."));
            }
        }
        Task::Forget => {
            if seen.waiting.is_empty() {
                problems.push(Problem::general("No restored settings are waiting, so there is nothing to forget."));
            }
        }
    }
    problems
}

/// A new copy (made or pasted) needs a free name and room.
fn check_new_name(s: &Settings, seen: &Seen) -> Vec<Problem> {
    let mut problems = Vec::new();
    match (s.name.as_ref(), &seen.kept) {
        (None, _) => problems.push(Problem::about("name", "Give the new backup a name, like 2026-12-01.")),
        (Some(_), None) => problems.push(Problem::general(
            "The backups folder could not be listed, so this page cannot tell whether that name is free. Nothing can be saved until it can.",
        )),
        (Some(name), Some(kept)) => {
            if find_kept(seen, name).is_some() {
                problems.push(Problem::about("name", format!("A backup called {name} is already kept; choose another name.")));
            }
            let most = usize::try_from(s.tuning.get(&MOST_BACKUPS)).unwrap_or(0);
            if kept.len() >= most {
                problems.push(Problem::general(format!(
                    "{} backups are kept already, the most allowed (\"Most backups kept\"). Remove an old one from {BACKUPS_FOLDER} first.",
                    kept.len()
                )));
            }
        }
    }
    problems
}

/// The copy to show must be kept, and written as text.
fn check_shown(s: &Settings, seen: &Seen) -> Vec<Problem> {
    let Some(name) = &s.shown else { return Vec::new() };
    match find_kept(seen, name) {
        None if seen.kept.is_some() => vec![Problem::about("shown", format!("There is no backup called {name} on this router."))],
        Some(kept) if kept.kind == Kind::Sealed => vec![Problem::about(
            "shown",
            format!("{name} was sealed as raw bytes (.json.gpg), before copies were written as text, so it cannot be shown. Open it, then make a new backup: new ones can be shown."),
        )],
        _ => Vec::new(),
    }
}

fn find_kept<'a>(seen: &'a Seen, name: &BackupName) -> Option<&'a Kept> {
    seen.kept.iter().flatten().find(|k| &k.name == name)
}

/// The largest copy allowed, in bytes.
fn largest(s: &Settings) -> usize {
    usize::try_from(s.tuning.get(&LARGEST_BACKUP)).unwrap_or(0).saturating_mul(1024)
}

/// What this router knows about its jobs, asked of the registry whenever
/// the job looks (never when the concept is built): each job's id, title,
/// ways and the keys of its secret fields.
pub(crate) struct Known {
    jobs: Vec<KnownJob>,
}

struct KnownJob {
    id: &'static str,
    title: &'static str,
    ways: Vec<&'static str>,
    /// The ways that take part in handovers, with their titles.
    handing: Vec<(&'static str, &'static str)>,
    secret_keys: Vec<String>,
}

impl Known {
    fn now() -> Known {
        let jobs = crate::registry::built()
            .iter()
            .map(|concept| KnownJob {
                id: concept.about().id,
                title: concept.about().title,
                ways: concept.ways().iter().map(|w| w.about.id).collect(),
                handing: concept.ways().iter().filter(|w| w.hands_over).map(|w| (w.about.id, w.about.title)).collect(),
                secret_keys: concept.fields().into_iter().filter(Field::is_secret).map(|f| f.key).collect(),
            })
            .collect();
        Known { jobs }
    }

    fn job(&self, id: &str) -> Option<&KnownJob> {
        self.jobs.iter().find(|job| job.id == id)
    }

    fn ids(&self) -> impl Iterator<Item = &'static str> + '_ {
        self.jobs.iter().map(|job| job.id)
    }

    fn title(&self, id: &str) -> &'static str {
        self.job(id).map_or("a job", |job| job.title)
    }

    /// The two ways of job `id` that hand the job to each other, with
    /// their titles: `None` when either takes no part in handovers.
    fn handover(&self, id: &str, from: &str, to: &str) -> Option<[(&'static str, &'static str); 2]> {
        let handing = &self.job(id)?.handing;
        let find = |way: &str| handing.iter().find(|(w, _)| *w == way).copied();
        Some([find(from)?, find(to)?])
    }

    fn secret_keys(&self, id: &str) -> &[String] {
        self.job(id).map(|job| job.secret_keys.as_slice()).unwrap_or_default()
    }

    /// A fresh copy of one job holding these settings, checked by the job
    /// itself (its types, its limits, its ways), as wickd would load them.
    fn loaded(&self, id: &str, file: &Value) -> Result<Concept, String> {
        let mut fresh = crate::registry::built().into_iter().find(|c| c.about().id == id).ok_or("that job is not built here")?;
        fresh.load(&file.to_string())?;
        Ok(fresh)
    }
}

/// The settings file of one job: `/etc/wick/<id>.json`.
pub fn settings_path(id: &str) -> String {
    format!("{SETTINGS_FOLDER}/{id}.json")
}

/// One job's restored settings in the waiting room:
/// `/etc/wick/restored/<id>.json`.
pub fn restored_path(id: &str) -> String {
    format!("{RESTORED_FOLDER}/{id}.json")
}

/// Where both ways read from, for the page's "Read from:" line.
fn read_from() -> String {
    format!(
        "the settings files in {SETTINGS_FOLDER}, the backups folder {BACKUPS_FOLDER}, the staging folder {STAGING_FOLDER} and the restored settings in {RESTORED_FOLDER}"
    )
}

/// The list of copies kept.
pub fn list_backups() -> Look {
    Look::command("ls", &["-1", "--", BACKUPS_FOLDER])
}

/// What both ways read: every known job's settings file and restored
/// settings, the list of copies, the clock and an opened copy. Never a
/// kept copy's text (WB3-04).
fn looks() -> Vec<Look> {
    let known = Known::now();
    let mut looks: Vec<Look> = known.ids().flat_map(|id| [Look::file(&settings_path(id)), Look::file(&restored_path(id))]).collect();
    looks.extend([list_backups(), date::utc_now(), Look::file(OPENED)]);
    looks
}

/// Turn the answers into the job's facts (both ways read the same things).
/// The way then says whether it seals copies and what it leaves out.
fn see_files(settings: &Settings, answers: &Answers) -> Seen {
    let known = Known::now();
    let mut seen = Seen::default();
    for id in known.ids() {
        match answers.get(&Look::file(&settings_path(id))) {
            Some(Answer::Text(text)) => match serde_json::from_str::<Value>(text) {
                Ok(value @ Value::Object(_)) => seen.files.push((id.to_string(), Private(value))),
                _ => seen.unreadable.push(id.to_string()),
            },
            Some(Answer::Failed(why)) => seen.notes.push(format!("The settings file of {id} could not be read: {why}")),
            _ => {}
        }
    }
    for id in &seen.unreadable {
        seen.notes
            .push(format!("{} is not a settings file wickd wrote (not a JSON object); it is left out of backups.", settings_path(id)));
    }
    match answers.get(&list_backups()) {
        Some(Answer::Text(text)) => {
            let (kept, others) = parse_list(text);
            seen.kept = Some(kept);
            seen.others = others;
        }
        // A folder that does not exist yet holds no copies.
        Some(Answer::Failed(why)) if why.contains("No such file") => seen.kept = Some(Vec::new()),
        Some(Answer::Failed(why)) => seen.notes.push(format!("The backups folder could not be listed: {why}")),
        _ => {}
    }
    seen.now = answers.text(&date::utc_now()).and_then(date::parse_utc_now);
    match answers.get(&Look::file(OPENED)) {
        Some(Answer::Text(text)) => seen.opened = Some(check_opened(text, &seen.files, &known, largest(settings))),
        Some(Answer::Failed(why)) => seen.notes.push(format!("The opened backup could not be read: {why}")),
        _ => {}
    }
    seen.waiting = see_waiting(answers, &seen.files, &known, &mut seen.notes);
    seen.shown = see_shown(settings, &seen);
    seen
}

/// The restored settings in the waiting room, each compared with the
/// settings kept now.
fn see_waiting(answers: &Answers, kept: &[(String, Private)], known: &Known, notes: &mut Vec<String>) -> Vec<Waiting> {
    let mut waiting = Vec::new();
    for id in known.ids() {
        let text = match answers.get(&Look::file(&restored_path(id))) {
            Some(Answer::Text(text)) => text,
            Some(Answer::Failed(why)) => {
                notes.push(format!("The restored settings of {id} could not be read: {why}"));
                continue;
            }
            _ => continue,
        };
        let now = kept.iter().find(|(k, _)| k == id).map(|(_, file)| &file.0);
        let comparison = serde_json::from_str::<Value>(text)
            .map_err(|e| format!("they are not JSON ({e})"))
            .and_then(|restored| restored::compare(id, now, &restored, known));
        waiting.push(Waiting { id: id.to_string(), title: known.title(id), comparison });
    }
    waiting
}

/// The copy the page points to. Its text is never read here.
fn see_shown(settings: &Settings, seen: &Seen) -> Option<Shown> {
    let copy = find_kept(seen, settings.shown.as_ref()?)?.clone();
    let problem = (copy.kind == Kind::Sealed).then(|| "it was sealed as raw bytes, before copies were written as text".to_string());
    Some(Shown { copy, problem })
}

/// `ls -1` of the backups folder: copies this page made, and how many
/// other files are there. Strict: a name that is not a backup name is not a
/// copy.
/// The copies a listing of the backups folder names (`ls -1`), for wickd's
/// download links.
pub fn kept_in(listing: &str) -> Vec<Kept> {
    parse_list(listing).0
}

fn parse_list(text: &str) -> (Vec<Kept>, usize) {
    let mut kept = Vec::new();
    let mut others = 0;
    for line in text.lines().filter(|l| !l.is_empty()) {
        let found = [Kind::SealedText, Kind::Sealed, Kind::Plain].into_iter().find_map(|kind| {
            let base = line.strip_suffix(kind.suffix())?;
            BackupName::parse(base).ok().map(|name| Kept { name, kind })
        });
        match found {
            Some(copy) => kept.push(copy),
            None => others += 1,
        }
    }
    (kept, others)
}

/// Text from a file, made safe to repeat in a sentence.
fn clean(text: &str) -> String {
    text.chars().filter(|c| !c.is_control()).take(NAME_MOST).collect()
}

/// A longer reason (a job's own refusal), made safe to repeat.
fn clean_long(text: &str) -> String {
    text.chars().filter(|c| !c.is_control()).take(REASON_SHOWN_MOST).collect()
}

/// The step both ways run to restore: leave the opened copy's settings of
/// every job that differs (and can be planned here) in the waiting room,
/// replacing what an earlier restore left there, then remove the opened
/// copy. Every secret is hidden on the plan page value by value; the rest
/// of each file is shown. Undo: the applier removes what was written and
/// puts back what was replaced; the opened copy (put back too) is removed
/// again, because it may hold secrets.
fn restore_step(seen: &Seen) -> Option<Step> {
    let opened = seen.opened.as_ref()?;
    let leaving: Vec<&Restoring> = opened.jobs.iter().filter(|job| job.comparison.plannable()).collect();
    let stale: Vec<&Waiting> = seen.waiting.iter().filter(|w| !leaving.iter().any(|job| job.id == w.id)).collect();
    if leaving.is_empty() && stale.is_empty() {
        let step = Step::new("Close the opened backup: nothing in it differs from the settings kept now").run(Command::remove_file(OPENED));
        return Some(step.undo(Command::remove_file(OPENED)));
    }
    let names: Vec<&str> = leaving.iter().map(|job| job.id.as_str()).collect();
    let says = if names.is_empty() {
        "Clear the restored settings an earlier restore left, and close the opened backup".to_string()
    } else {
        format!("Leave the opened backup's settings of {} waiting on the Backup page, each for its own plan", names.join(", "))
    };
    let mut step = Step::new(says).run(Command::program("install", &["-d", "-m", "700", RESTORED_FOLDER]));
    for job in &leaving {
        let mut write = Command::write_file(&restored_path(&job.id), job.text.0.clone() + "\n");
        for secret in &job.hidden.0 {
            write = write.hiding(secret);
        }
        step = step.run(write);
    }
    for old in stale {
        step = step.run(Command::remove_file(&restored_path(&old.id)));
    }
    Some(step.run(Command::remove_file(OPENED)).undo(Command::remove_file(OPENED)).notice(
        "No setting in use changes, now or at the next start. Each job's restored settings wait on the Backup page: check that job's plan there, apply it and keep it, one job at a time.",
    ))
}

/// The step both ways run to close an opened copy without restoring it.
fn close_step() -> Step {
    Step::new("Close the opened backup without restoring it").run(Command::remove_file(OPENED))
}

/// Every other job's defaults, as a settings file naming the way its kept
/// file names, for each job whose kept settings differ from them. The
/// backup job's own settings stay (they are never restored either).
fn defaults_differing(seen: &Seen) -> Vec<(String, Value)> {
    let mut found = Vec::new();
    for concept in crate::registry::built().into_iter().filter(|c| c.about().id != ABOUT.id) {
        let id = concept.about().id;
        let Some((_, kept)) = seen.files.iter().find(|(file, _)| file == id) else { continue };
        let Ok(Value::Object(mut defaults)) = serde_json::from_str::<Value>(&concept.settings()) else { continue };
        defaults.remove("way_settings");
        if let Some(way) = kept.0.get("way") {
            defaults.insert("way".into(), way.clone());
        }
        let defaults = Value::Object(defaults);
        if job_part(&defaults) != job_part(&kept.0) {
            found.push((id.to_string(), defaults));
        }
    }
    found
}

/// A settings file without its way's own settings, to compare the job's
/// part only.
fn job_part(file: &Value) -> Value {
    let mut file = file.clone();
    if let Value::Object(map) = &mut file {
        map.remove("way_settings");
    }
    file
}

/// The step both ways run for a factory reset: leave each differing job's
/// defaults in the waiting room. Undo removes what was written.
fn reset_step(seen: &Seen) -> Option<Step> {
    let defaults = defaults_differing(seen);
    if defaults.is_empty() {
        return None;
    }
    let names: Vec<&str> = defaults.iter().map(|(id, _)| id.as_str()).collect();
    let mut step = Step::new(format!("Leave the defaults of {} waiting on the Backup page, each for its own plan", names.join(", ")))
        .run(Command::program("install", &["-d", "-m", "700", RESTORED_FOLDER]));
    for (id, file) in &defaults {
        step = step.run(Command::write_file(&restored_path(id), format!("{file:#}\n")));
    }
    Some(step.notice(
        "No setting in use changes yet. Each job's defaults wait on the Backup page: check that job's plan, apply it and keep it, one job at a time. wickd.json, the journal, the kept backups and the usage history stay.",
    ))
}

/// The step both ways run to forget every restored setting waiting here.
fn forget_step(seen: &Seen) -> Option<Step> {
    if seen.waiting.is_empty() {
        return None;
    }
    let names: Vec<&str> = seen.waiting.iter().map(|w| w.id.as_str()).collect();
    let mut step = Step::new(format!("Forget the restored settings of {} waiting on this page", names.join(", ")));
    for waiting in &seen.waiting {
        step = step.run(Command::remove_file(&restored_path(&waiting.id)));
    }
    Some(step.notice("No setting in use changes; the kept settings stay as they are."))
}

/// The step both ways run to keep a pasted copy with the others. A plain
/// copy is shown on the plan page with every secret hidden (a pasted copy
/// may hold anything); a sealed one is unreadable without its passphrase.
fn bring_in_step(name: &BackupName, pasted: &Pasted) -> Step {
    let copy = Kept { name: name.clone(), kind: pasted.kind };
    let mut write = Command::write_file(&copy.path(), pasted.text.clone());
    if pasted.kind == Kind::Plain {
        for secret in secrets_in_copy(&pasted.text) {
            write = write.hiding(&secret);
        }
    }
    Step::new(format!("Keep the pasted backup as {}", copy.file()))
        .run(Command::program("install", &["-d", "-m", "700", BACKUPS_FOLDER]))
        .run(write)
        .notice("Nothing anyone uses changes. Open it next to check what it holds.")
}

fn draw_page(s: &Settings, seen: &Seen) -> Node<Action> {
    Node::column(vec![save_card(seen), kept_card(s, seen), restore_card(seen), waiting_card(seen), shown_card(seen), reset_card(seen)])
}

fn save_card(seen: &Seen) -> Node<Action> {
    let mut card = vec![Node::anchor("save"), Node::heading("Make a backup")];
    if seen.seals {
        card.push(Node::body(
            "Each backup is sealed with a passphrase you choose. Every secret is inside; without the passphrase nobody can open it, not even you.",
        ));
    } else {
        card.push(Node::body("Backups are plain text, and every secret is left out of them:"));
        if seen.leaves_out.is_empty() {
            card.push(Node::muted("No secret was found in the settings now."));
        } else {
            let rows = seen.leaves_out.iter().map(|(id, keys)| vec![Node::body(id.clone()), Node::code(keys.join("\n"))]).collect();
            card.push(Node::Table { columns: vec![ColumnName::new("job", "settings file"), ColumnName::new("left out", "key")], rows });
        }
        card.push(Node::muted("Restoring a plain backup keeps these from the router's settings at that time."));
    }
    let ids: Vec<&str> = seen.files.iter().map(|(id, _)| id.as_str()).collect();
    card.push(Node::body(if ids.is_empty() {
        format!("No job settings files were found in {SETTINGS_FOLDER}.")
    } else {
        format!("A backup now would hold the settings of {} jobs: {}.", ids.len(), ids.join(", "))
    }));
    card.push(Node::muted(
        "Never in a backup and never restored: wickd.json (the admin password, the agents' tokens, where the pages answer). Restoring it could give an agent more power than you gave it.",
    ));
    card.push(Node::muted(format!("Read from: {}.", seen.source)));
    for note in &seen.notes {
        card.push(Node::row(vec![Node::badge("could not read", Status::Warning), Node::body(note.clone())]));
    }
    Node::card(card)
}

fn kept_card(s: &Settings, seen: &Seen) -> Node<Action> {
    let most = s.tuning.get(&MOST_BACKUPS);
    let mut card = vec![Node::anchor("snapshots")];
    match &seen.kept {
        None => card.push(Node::heading("Backups kept on this router")),
        Some(kept) => {
            card.push(Node::heading(format!("Backups kept on this router ({} of at most {most})", kept.len())));
            if kept.is_empty() {
                card.push(Node::muted("None yet."));
            } else {
                let rows = kept
                    .iter()
                    .map(|k| {
                        let kind = match k.kind {
                            Kind::SealedText | Kind::Sealed => Node::badge("sealed with a passphrase", Status::Ok),
                            Kind::Plain => Node::badge("plain, secrets left out", Status::Neutral),
                        };
                        vec![Node::body(k.name.to_string()), kind, Node::code(k.path())]
                    })
                    .collect();
                let columns =
                    vec![ColumnName::new("name", "archive"), ColumnName::new("kind", "encryption"), ColumnName::new("file", "path")];
                card.push(Node::Table { columns, rows });
            }
        }
    }
    if seen.others > 0 {
        card.push(Node::muted(format!("{} other files in {BACKUPS_FOLDER} are not backups this page made.", seen.others)));
    }
    card.push(Node::muted(format!(
        "They live in {BACKUPS_FOLDER} (readable by wickd's user only). To keep one safe from a broken router, download it from \"Backup files\" below (or put its name in \"Point to this backup\") and keep the file on your own computer. To bring one back, choose its file with \"Bring back a backup from a file on this computer\" under \"Backup files\", or paste its text into \"Paste a backup\"."
    )));
    Node::card(card)
}

fn restore_card(seen: &Seen) -> Node<Action> {
    let mut card = vec![Node::anchor("restore"), Node::heading("Restore")];
    let Some(opened) = &seen.opened else {
        card.push(Node::body(
            "No backup is open. To restore one: choose \"Open a backup to check it before restoring\" with its name, apply and keep; this page then shows, job by job, what it would change.",
        ));
        return Node::card(card);
    };
    card.push(Node::body(format!("An opened backup is waiting, made {} (UTC).", opened.made)));
    if !opened.problems.is_empty() {
        card.push(Node::badge("cannot be restored", Status::Problem));
        for problem in &opened.problems {
            card.push(Node::body(problem.clone()));
        }
        card.push(Node::muted("Close it to remove the opened copy."));
        return Node::card(card);
    }
    for job in &opened.jobs {
        card.extend(comparison_nodes(job.title, &job.comparison));
        if job.kept_secrets > 0 {
            card.push(Node::muted(format!("{} secrets left out of this plain backup are kept from the settings now.", job.kept_secrets)));
        }
    }
    card.push(Node::muted(
        "Restoring changes no setting in use, now or at the next start: it leaves each job's settings that differ waiting below, and each job then goes through its own plan, apply and keep. This page's own settings stay as they are.",
    ));
    Node::card(card)
}

fn waiting_card(seen: &Seen) -> Node<Action> {
    let mut card = vec![Node::anchor("restored"), Node::heading("Restored settings waiting for their plans")];
    if seen.waiting.is_empty() {
        card.push(Node::muted("None. A restore leaves them here, one job at a time."));
        return Node::card(card);
    }
    card.push(Node::body(
        "Each job's settings from the restored backup. None of them is used until you check that job's plan below, apply it and keep it; the next start does not use them either.",
    ));
    for waiting in &seen.waiting {
        match &waiting.comparison {
            Err(why) => {
                card.push(Node::row(vec![Node::heading(waiting.title), Node::badge("cannot be used", Status::Problem)]));
                card.push(Node::body(format!("These restored settings cannot be used: {}", clean_long(why))));
            }
            Ok(comparison) => {
                card.extend(comparison_nodes(waiting.title, comparison));
                if comparison.plannable() && !comparison.form.is_empty() {
                    card.push(plan_form(waiting.title, &waiting.id, comparison));
                }
            }
        }
    }
    card.push(Node::muted(
        "When a job's plan is kept, its differences leave this list. One that stays has no field on any page (the radio's interface, say) and changes only by editing that job's settings file by hand. When you are done, choose \"Forget the restored settings waiting on this page\" to clear them.",
    ));
    Node::card(card)
}

/// One job's comparison: a heading with a badge, then each difference.
fn comparison_nodes(title: &str, comparison: &Comparison) -> Vec<Node<Action>> {
    let badge = if !comparison.problems.is_empty() {
        Node::badge("cannot be planned here", Status::Problem)
    } else if comparison.same() {
        Node::badge("the same as kept", Status::Ok)
    } else {
        Node::badge(format!("{} differences", comparison.differences.len()), Status::Warning)
    };
    let mut nodes = vec![Node::row(vec![Node::heading(title), badge])];
    nodes.extend(comparison.problems.iter().map(|p| Node::body(p.clone())));
    if !comparison.same() {
        nodes.push(differences_table(&comparison.differences));
    }
    nodes
}

fn differences_table(differences: &[Difference]) -> Node<Action> {
    let columns =
        vec![ColumnName::new("setting", "JSON path"), ColumnName::new("kept now", "in use"), ColumnName::new("in the backup", "restored")];
    let mut rows: Vec<Vec<Node<Action>>> = differences
        .iter()
        .take(DIFFERENCES_SHOWN)
        .map(|d| vec![Node::code(d.at.clone()), Node::body(d.kept.clone()), Node::body(d.restored.clone())])
        .collect();
    if differences.len() > DIFFERENCES_SHOWN {
        let more = format!("and {} more", differences.len() - DIFFERENCES_SHOWN);
        rows.push(vec![Node::muted(more), Node::muted(""), Node::muted("")]);
    }
    Node::Table { columns, rows }
}

/// The job's own form, filled with the restored values that differ. It is
/// sent to that job: its checks, its plan, apply and keep, as if typed.
fn plan_form(title: &str, id: &str, comparison: &Comparison) -> Node<Action> {
    let mut nodes = Vec::new();
    if comparison.form.iter().any(Field::is_secret) {
        nodes.push(Node::muted(
            "A secret differs. Forms never show secrets: type it to restore it, or leave it empty to keep the one in use.",
        ));
    }
    if let Some(way) = comparison.form.iter().find(|f| f.key == "way") {
        nodes.push(Node::muted(format!(
            "The backup names the way \"{}\": its plan is a handover from the way in use (the old way's work off, the new way's on, one plan).",
            way.value
        )));
    }
    if comparison.form.iter().any(|f| f.level == wick_core::Level::Advanced) {
        nodes.push(Node::muted("This changes a limit or a safety switch (under Advanced details), so its plan is high impact."));
    }
    nodes.push(Node::Form {
        on_submit: Action::Propose { job: id.to_string() },
        fields: comparison.form.clone(),
        submit: format!("Check the plan for {title}"),
    });
    Node::column(nodes)
}

fn shown_card(seen: &Seen) -> Node<Action> {
    let mut card = vec![Node::anchor("export"), Node::heading("A backup to keep off the router")];
    match &seen.shown {
        None => card.push(Node::muted("None chosen. Put a kept backup's name in \"Point to this backup\" to get its link here.")),
        Some(Shown { copy, problem: None }) => {
            let what = if copy.kind.sealed() {
                "It is sealed: nobody can read it without its passphrase."
            } else {
                "It is plain: every secret was left out of it."
            };
            card.push(Node::body(format!("{} downloads as a file to your own computer. {what}", copy.file())));
            card.push(Node::Markdown { text: format!("[Download {}](/backups/{})", copy.file(), copy.name) });
            card.push(Node::muted("The copy's text is never shown on this page, which is also what an agent's look reads; the link works only for you, logged in."));
        }
        Some(Shown { copy, problem: Some(why) }) => card.push(Node::body(format!("{} cannot be downloaded as text: {why}.", copy.file()))),
    }
    Node::card(card)
}

fn reset_card(seen: &Seen) -> Node<Action> {
    let differing: Vec<String> = defaults_differing(seen).into_iter().map(|(id, _)| id).collect();
    Node::card(vec![
        Node::anchor("factory-reset"),
        Node::heading("Factory reset"),
        Node::body(
            "\"Factory reset\" in \"What to do\" offers every job's defaults in the waiting room above, like a restore: each job then plans its own change, which you check, apply and keep one at a time. Nothing is wiped blindly.",
        ),
        Node::body(if differing.is_empty() {
            "Every job's kept settings are its defaults now.".to_string()
        } else {
            format!("Jobs whose settings differ from their defaults: {}.", differing.join(", "))
        }),
        Node::muted(
            "What stays: wickd.json (the admin password, the agents' tokens, where the pages answer), the journal, the backups kept here, the usage history, the TLS certificate, this page's own settings, and Ubuntu with its programs. To erase those too (to give the router away), stop wickd and run sudo wickd reset on the router: it asks you to type \"erase\", removes all of them, and the next start is a first start.",
        ),
    ])
}

/// The concept: this job with its ways, best first.
pub fn concept() -> crate::concept::Concept {
    crate::concept::Concept::new(Backup).way(gpg::Gpg).way(plain::Plain).build()
}

#[cfg(test)]
mod tests {
    use super::archive::{make_copy, path_text, strip, LONGEST_SETTINGS_FILE};
    use super::*;

    #[test]
    fn its_numbers_come_from_the_recorded_board() {
        let on_board = crate::simulated::test_board::on_the_board(concept());
        assert!(matches!(on_board("copies_kept"), Some(Reading::Count(_))), "{:?}", on_board("copies_kept"));
        assert_eq!(on_board("restores_waiting"), Some(Reading::Count(0)));
    }

    /// The pages lane's question (b3-pages, need 8): a sealed copy as big as
    /// "Largest backup" allows is armoured at 64 characters a line, so a
    /// line limit near the request limit (15,000) would refuse copies this
    /// job makes. The line count stays wide; the field says what cuts first.
    #[test]
    fn the_pasted_field_says_the_request_limit_comes_before_its_line_count() {
        let largest = usize::try_from(LARGEST_BACKUP.default * 1024).unwrap_or(0);
        let armoured_lines = largest.div_ceil(3) * 4 / 64;
        assert!(armoured_lines > 15_000 && PASTED_LINES_MOST > armoured_lines, "{armoured_lines} lines at the default");
        let fields = Backup.fields(&Settings::default());
        let pasted = fields.iter().find(|f| f.key == "pasted").map(|f| f.help.clone()).unwrap_or_default();
        assert!(pasted.contains("request_limit_kib"), "{pasted}");
    }

    #[test]
    fn a_folder_nobody_could_list_is_not_known() {
        assert!(matches!(metrics(&Seen::default())[0].reading, Reading::Unknown(_)));
    }
    use crate::machine::Machine;
    use crate::simulated::Simulated;
    use wick_core::{Proposal, WayAbout};

    /// What wickd itself writes on the board, for tests only: the settings
    /// files it keeps, and copies a person put in the backups folder. Both
    /// ways of this job may write neither of them (a kept settings file
    /// least of all), so tests put them there through this declaration.
    pub(super) const WICKD: WayAbout = WayAbout {
        job: "backup",
        id: "wickd-in-tests",
        title: "wickd, in tests",
        trade_off: "",
        reads: &[],
        changes: &[
            Change::low(Allow::File { path: "/etc/wick/*.json" }, "keeps a job's settings, as wickd does at Keep (tests only)"),
            Change::low(Allow::File { path: "/var/lib/wick/backups/*" }, "puts a copy in the backups folder by hand (tests only)"),
        ],
        needs: &[],
        source: file!(),
    };

    /// The simulated board with the settings files a first start writes for
    /// the Wi-Fi and the devices jobs (made by the real jobs from the
    /// board's recordings).
    pub(super) fn board_with_settings(board: Simulated) -> Simulated {
        for mut concept in [crate::jobs::wireless_network::concept(), crate::jobs::devices::concept()] {
            concept.probe(&|thing| board.has(thing));
            concept.adopt(&mut |way, look| board.look(way, look));
            let _ = board.run(&WICKD, &Command::write_file(&settings_path(concept.about().id), concept.settings()));
        }
        board
    }

    /// This job on that board, adopted and looked at.
    pub(super) fn looked(board: &Simulated) -> Concept {
        let mut concept = concept();
        concept.probe(&|thing| board.has(thing));
        concept.adopt(&mut |way, look| board.look(way, look));
        concept.look(&mut |way, look| board.look(way, look));
        concept
    }

    pub(super) fn propose(concept: &Concept, typed: &[(&str, &str)]) -> Proposal {
        let typed: Vec<(String, String)> = typed.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect();
        concept.propose(&typed)
    }

    /// The kept Wi-Fi settings on the board, as JSON.
    pub(super) fn kept_wifi(board: &Simulated) -> Value {
        serde_json::from_str(&board.file("/etc/wick/wireless-network.json").unwrap_or_default()).unwrap_or_default()
    }

    /// Every form on a page, by the job it is sent to.
    pub(super) fn forms(page: &Node<Action>) -> Vec<(String, Vec<Field>)> {
        match page {
            Node::Column { children, .. } | Node::Row { children, .. } | Node::Card { children } => {
                children.iter().flat_map(forms).collect()
            }
            Node::Form { on_submit: Action::Propose { job }, fields, .. } => vec![(job.clone(), fields.clone())],
            _ => Vec::new(),
        }
    }

    #[test]
    fn a_factory_reset_offers_each_changed_jobs_defaults_in_the_waiting_room_and_wipes_nothing() {
        let board = board_with_settings(Simulated::new());
        let proposal = propose(&looked(&board), &[("task", "reset")]);
        assert!(proposal.is_ready(), "{:?}", proposal.problems());
        let step = &proposal.plan().steps[0];
        let shown: Vec<String> = step.commands.iter().map(|c| c.shown()).collect();
        assert_eq!(shown[0], "install -d -m 700 /etc/wick/restored");
        assert_eq!(shown.len(), 2, "the Wi-Fi's kept settings differ from its defaults; the devices' do not: {shown:?}");
        assert!(shown[1].starts_with("write /etc/wick/restored/wireless-network.json:"));
        assert!(shown[1].contains("\"way\": \"hostapd\""), "the default names the way that runs: {}", shown[1]);
        assert!(!shown[1].contains("example-passphrase") && !shown.iter().any(|c| c.contains("remove")), "nothing is wiped");
        assert_eq!(proposal.impact(), wick_core::Impact::Low, "each job's own plan carries its impact");
        assert!(looked(&board).page().labels().join("\n").contains("What stays: wickd.json"));
    }

    fn says(problems: &[Problem]) -> String {
        problems.iter().map(|p| p.says.as_str()).collect::<Vec<_>>().join(" | ")
    }

    fn wifi_file() -> Value {
        serde_json::json!({
            "way": "hostapd",
            "settings": { "name": "Wick", "password": "example-passphrase", "channel": 149, "tuning": { "most_tokens": 4 } },
            "way_settings": { "bridge": "br-wick" }
        })
    }

    fn seen_with(files: Vec<(&str, Value)>) -> Seen {
        Seen {
            files: files.into_iter().map(|(id, v)| (id.to_string(), Private(v))).collect(),
            kept: Some(Vec::new()),
            now: Some("2026-12-01T00:35:58Z".into()),
            ..Seen::default()
        }
    }

    fn named(task: Task, name: &str) -> Settings {
        Settings { task, name: BackupName::parse(name).ok(), ..Settings::default() }
    }

    fn opened(copy: Value, current: Vec<(&str, Value)>) -> Opened {
        let current: Vec<(String, Private)> = current.into_iter().map(|(id, v)| (id.to_string(), Private(v))).collect();
        check_opened(&copy.to_string(), &current, &Known::now(), 1024 * 1024)
    }

    fn copy_of(files: Value, left_out: Value) -> Value {
        serde_json::json!({ "format": "wick-backup", "version": 1, "made": "2026-12-01T00:35:58Z", "files": files, "left_out": left_out })
    }

    #[test]
    fn a_backup_name_is_a_plain_word_and_never_a_path_or_an_option() {
        for good in ["2026-12-01", "before-new-wifi", "a"] {
            assert!(BackupName::parse(good).is_ok(), "{good}");
        }
        for bad in ["", "-rf", "../etc", "a/b", "Night", "a.json", "a b", "x\ny", &"a".repeat(49)] {
            assert!(BackupName::parse(bad).is_err(), "{bad:?}");
        }
    }

    #[test]
    fn the_list_of_backups_reads_only_names_this_page_made() {
        let (kept, others) = parse_list("2026-12-01.json.gpg\nnew.json.asc\nnightly.json\nnotes.txt\n-rf.json\nOLD.json\n");
        assert_eq!(kept.iter().map(Kept::file).collect::<Vec<_>>(), ["2026-12-01.json.gpg", "new.json.asc", "nightly.json"]);
        assert_eq!(kept.iter().map(|k| k.kind).collect::<Vec<_>>(), [Kind::Sealed, Kind::SealedText, Kind::Plain]);
        assert_eq!(others, 3);
    }

    #[test]
    fn the_declaration_names_every_jobs_settings_file_and_never_wickd_json() {
        let declared: Vec<&str> = READS
            .iter()
            .filter_map(|allow| match allow {
                Allow::File { path } => Some(*path),
                _ => None,
            })
            .collect();
        let mut wanted: Vec<String> = Known::now().ids().map(settings_path).collect();
        wanted.sort();
        assert_eq!(declared, wanted, "add the new job's settings file to READS, in alphabetical order");
        for way in [gpg::WAY, plain::WAY] {
            assert!(wick_core::reach::check_look(&way, &Look::file("/etc/wick/wickd.json")).is_err(), "{} may not read wickd.json", way.id);
            for path in ["/etc/wick/wickd.json", "/etc/wick/restored/../wickd.json", "/etc/wick/wireless-network.json"] {
                let write = Command::write_file(path, "{}");
                assert!(wick_core::reach::check_command(&way, &write).is_err(), "{} may not write {path}", way.id);
            }
        }
    }

    #[test]
    fn a_plain_backup_leaves_out_the_wifi_password_and_says_where() {
        let mut file = wifi_file();
        let left = strip(&mut file, &["password".to_string()]);
        assert_eq!(left.iter().map(|p| path_text(p)).collect::<Vec<_>>(), ["settings.password"]);
        assert!(file["settings"].get("password").is_none());
        assert_eq!(file["settings"]["tuning"]["most_tokens"], 4, "a number named like a secret is not one");
    }

    #[test]
    fn secrets_named_like_secrets_are_left_out_even_when_no_field_says_so() {
        let mut file = serde_json::json!({ "way": "w", "settings": { "peers": [{ "name": "a", "private_key": "k1" }] } });
        let left = strip(&mut file, &[]);
        assert_eq!(left.iter().map(|p| path_text(p)).collect::<Vec<_>>(), ["settings.peers.0.private_key"]);
    }

    #[test]
    fn the_archive_never_holds_wickd_json_and_lists_what_it_left_out() {
        let known = Known::now();
        assert!(!known.ids().any(|id| id == "wickd"), "no job is called wickd, so its file is never a path this job builds");
        let text = make_copy(&seen_with(vec![("wireless-network", wifi_file())]), Some(&known));
        assert!(!text.contains("example-passphrase"));
        assert!(text.contains("\"left_out\"") && text.contains("\"password\""));
        assert!(text.contains("\"made\": \"2026-12-01T00:35:58Z\""));
    }

    #[test]
    fn restoring_a_plain_backup_without_a_current_password_is_refused() {
        let mut stripped = wifi_file();
        let _ = strip(&mut stripped, &["password".to_string()]);
        let result = opened(
            copy_of(
                serde_json::json!({ "wireless-network": stripped }),
                serde_json::json!({ "wireless-network": [["settings", "password"]] }),
            ),
            vec![],
        );
        assert!(result.problems.iter().any(|p| p.contains("would come back empty")));
    }

    #[test]
    fn an_opened_backup_with_a_strange_job_way_key_or_path_is_refused() {
        let strange_job = opened(copy_of(serde_json::json!({ "printer": { "way": "x", "settings": {} } }), serde_json::json!({})), vec![]);
        assert!(strange_job.problems.iter().any(|p| p.contains("not a job on this router")));
        for path in ["../wickd", "restored/devices", "/etc/wick/devices"] {
            let refused =
                opened(copy_of(serde_json::json!({ path: { "way": "neighbours", "settings": {} } }), serde_json::json!({})), vec![]);
            assert!(refused.problems.iter().any(|p| p.contains("not a job on this router")), "{path}");
            assert!(refused.jobs.is_empty());
        }
        let strange_way =
            opened(copy_of(serde_json::json!({ "wireless-network": { "way": "telnet", "settings": {} } }), serde_json::json!({})), vec![]);
        assert!(strange_way.problems.iter().any(|p| p.contains("no way called \"telnet\"")));
        let extra = opened(
            copy_of(serde_json::json!({ "devices": { "way": "neighbours", "settings": {}, "shell": "x" } }), serde_json::json!({})),
            vec![],
        );
        assert!(extra.problems.iter().any(|p| p.contains("which no settings file has")));
        let wrong_format = opened(serde_json::json!({ "format": "tar", "version": 1, "made": "x", "files": {} }), vec![]);
        assert!(wrong_format.problems[0].contains("not a backup this page can read"));
        let unknown_key =
            opened(serde_json::json!({ "format": "wick-backup", "version": 1, "made": "x", "files": {}, "mode": "apply" }), vec![]);
        assert!(unknown_key.problems[0].contains("not a backup this page made"));
    }

    #[test]
    fn a_backup_holding_wickds_own_settings_is_refused_in_plain_words() {
        let refused = opened(copy_of(serde_json::json!({ "wickd": { "listen": ["0.0.0.0:80"] } }), serde_json::json!({})), vec![]);
        assert!(refused.problems.iter().any(|p| p.contains("the admin password, the agents' tokens, where the pages answer")));
    }

    #[test]
    fn settings_their_own_job_would_refuse_are_refused_when_opened() {
        let out_of_range = serde_json::json!({ "way": "neighbours", "settings": { "tuning": { "strong_signal_dbm": 50 } } });
        let refused = opened(copy_of(serde_json::json!({ "devices": out_of_range }), serde_json::json!({})), vec![]);
        assert!(refused.problems.iter().any(|p| p.starts_with("devices: its settings cannot be used here")), "{:?}", refused.problems);
    }

    #[test]
    fn a_settings_file_larger_than_wickd_reads_is_refused() {
        let huge = serde_json::json!({ "way": "neighbours", "settings": { "tuning": {} }, "way_settings": { "x": "a".repeat(LONGEST_SETTINGS_FILE) } });
        let refused = check_opened(
            &copy_of(serde_json::json!({ "devices": huge }), serde_json::json!({})).to_string(),
            &[],
            &Known::now(),
            4 * LONGEST_SETTINGS_FILE,
        );
        assert!(refused.problems.iter().any(|p| p.contains("larger than wickd reads")), "{:?}", refused.problems);
    }

    #[test]
    fn an_opened_backup_larger_than_allowed_is_refused_before_it_is_read() {
        let result = check_opened(&"x".repeat(2048), &[], &Known::now(), 1024);
        assert!(result.problems[0].contains("Largest backup"));
    }

    #[test]
    fn a_backup_with_the_same_settings_changes_nothing_and_this_jobs_own_file_is_kept() {
        let devices = serde_json::json!({ "way": "neighbours", "settings": {} });
        let own = serde_json::json!({ "way": "gpg", "settings": { "tuning": { "most_backups": 3 } } });
        let result = opened(
            copy_of(serde_json::json!({ "devices": devices, "backup": own }), serde_json::json!({})),
            vec![("devices", devices.clone())],
        );
        assert!(result.problems.is_empty(), "{:?}", result.problems);
        assert_eq!(result.jobs.len(), 1, "the backup job's own file is not restored");
        assert!(result.jobs[0].comparison.same());
        let seen = Seen { opened: Some(result), ..Seen::default() };
        let step = restore_step(&seen).unwrap_or_else(|| Step::new("none"));
        assert_eq!(step.commands.iter().map(Command::short).collect::<Vec<_>>(), ["remove /var/lib/wick/backup-staging/restore.json"]);
    }

    #[test]
    fn saving_needs_a_new_name_and_room() {
        let seen = Seen {
            kept: Some(vec![Kept { name: BackupName("nightly".into()), kind: Kind::SealedText }]),
            ..seen_with(vec![("devices", serde_json::json!({ "way": "neighbours", "settings": {} }))])
        };
        assert!(says(&check_settings(&Settings { task: Task::Save, ..Settings::default() }, &seen)).contains("Give the new backup a name"));
        assert!(says(&check_settings(&named(Task::Save, "nightly"), &seen)).contains("already kept"));
        let mut full = named(Task::Save, "another");
        full.tuning.set(&MOST_BACKUPS, 1);
        assert!(says(&check_settings(&full, &seen)).contains("the most allowed"));
        assert!(check_settings(&named(Task::Save, "another"), &seen).is_empty());
    }

    #[test]
    fn saving_with_no_settings_files_is_a_problem() {
        assert!(says(&check_settings(&named(Task::Save, "x"), &seen_with(vec![]))).contains("nothing to copy"));
    }

    /// K-46: a paste that is not a backup is one problem, what is wrong
    /// with it, not that plus "paste the whole text".
    #[test]
    fn a_bad_paste_is_answered_with_one_problem() {
        let concept = looked(&board_with_settings(Simulated::new()));
        let proposal = propose(&concept, &[("task", "add-pasted"), ("name", "from-laptop"), ("pasted", "not a backup at all")]);
        let about_paste: Vec<&str> =
            proposal.problems().iter().filter(|p| p.setting.as_deref() == Some("pasted")).map(|p| p.says.as_str()).collect();
        assert_eq!(about_paste.len(), 1, "{about_paste:?}");
        assert!(about_paste[0].starts_with("This is not a backup"), "{about_paste:?}");
        let empty = propose(&concept, &[("task", "add-pasted"), ("name", "from-laptop")]);
        assert!(empty.problems().iter().any(|p| p.says.contains("Paste the whole text")), "nothing pasted is still said");
    }

    #[test]
    fn adding_a_pasted_backup_needs_the_text_a_new_name_and_room() {
        let seen = seen_with(vec![]);
        assert!(says(&check_settings(&named(Task::BringIn, "x"), &seen)).contains("Paste the whole text"));
        let pasted = Pasted::parse("-----BEGIN PGP MESSAGE-----\njA0E\n-----END PGP MESSAGE-----").ok();
        let mut small = Settings { pasted, ..named(Task::BringIn, "x") };
        assert!(check_settings(&small, &seen).is_empty());
        small.tuning.set(&LARGEST_BACKUP, 64);
        small.pasted = Some(Pasted { kind: Kind::SealedText, text: "a".repeat(65 * 1024) });
        assert!(says(&check_settings(&small, &seen)).contains("more than \"Largest backup\""));
    }

    #[test]
    fn opening_needs_a_kept_backup_and_nothing_open() {
        let seen = seen_with(vec![]);
        assert!(says(&check_settings(&named(Task::Open, "missing"), &seen)).contains("no backup called missing"));
        let busy = Seen {
            opened: Some(Opened::default()),
            kept: Some(vec![Kept { name: BackupName("a".into()), kind: Kind::Plain }]),
            ..Seen::default()
        };
        assert!(says(&check_settings(&named(Task::Open, "a"), &busy)).contains("already open"));
    }

    #[test]
    fn restoring_closing_or_forgetting_needs_something_to_act_on() {
        assert!(says(&check_settings(&named(Task::Restore, "a"), &Seen::default())).contains("No backup is open"));
        assert!(says(&check_settings(&named(Task::Close, "a"), &Seen::default())).contains("nothing to close"));
        assert!(says(&check_settings(&named(Task::Forget, "a"), &Seen::default())).contains("nothing to forget"));
        let broken = Seen {
            opened: Some(Opened { problems: vec!["it is not a backup this page made.".into()], ..Opened::default() }),
            ..Seen::default()
        };
        assert!(says(&check_settings(&named(Task::Restore, "a"), &broken)).contains("cannot be restored"));
    }

    #[test]
    fn only_a_backup_written_as_text_can_be_shown() {
        let seen = Seen {
            kept: Some(vec![
                Kept { name: BackupName("old".into()), kind: Kind::Sealed },
                Kept { name: BackupName("new".into()), kind: Kind::SealedText },
            ]),
            ..Seen::default()
        };
        let show = |name: &str| Settings { shown: BackupName::parse(name).ok(), ..Settings::default() };
        assert!(says(&check_settings(&show("old"), &seen)).contains("cannot be shown"));
        assert!(says(&check_settings(&show("gone"), &seen)).contains("no backup called gone"));
        assert!(check_settings(&show("new"), &seen).is_empty());
    }

    #[test]
    fn a_settings_file_never_shows_in_debug_output() {
        let seen = seen_with(vec![("wireless-network", wifi_file())]);
        assert!(!format!("{seen:?}").contains("example-passphrase"));
    }
}
