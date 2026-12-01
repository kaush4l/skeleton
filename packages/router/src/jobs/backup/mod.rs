//! The backup job: keeps a copy of the router's settings, and puts one back.
//!
//! In plain words: getting the router just right takes time. A backup is a
//! copy of every choice you made (the Wi-Fi name, the fixed addresses, the
//! roads), kept on the router in a folder of its own. If a change goes
//! wrong, or you move to a new router, you open the copy and put it back.
//! Secrets (like the Wi-Fi password) are either locked inside the copy with
//! a passphrase only you know, or left out of it altogether.
//!
//! This file is the **job**: settings, form, checks and page, and what both
//! ways share (the copy's format, which files are in it, restoring). Two
//! ways do it, each in its own file:
//!
//! - [`gpg`]: seals every copy with a passphrase (OpenPGP symmetric
//!   encryption, AES-256, made by the `gpg` program). Secrets stay inside.
//! - [`plain`]: no passphrase. Every secret is left out of the copy, and the
//!   copy says which; restoring keeps the router's current secrets.
//!
//! Expert terms: configuration backup and restore; OpenPGP symmetric
//! encryption with an integrity check (GnuPG, `--symmetric --cipher-algo
//! AES256`; RFC 9580 describes the current OpenPGP format); restore as a
//! high-impact change under apply-keep-undo (docs/standard.md F-08, E-05).
//!
//! What a copy holds: each job's settings file, `/etc/wick/<job id>.json`,
//! for every job id the registry knows. The paths are built only from those
//! ids, so `/etc/wick/wickd.json` (the admin password's hash, the agents'
//! tokens and how much each may do) is never in a copy and never written by
//! a restore: restoring it could give an agent more power than the owner
//! gave it (docs/standard.md F-08, D-08). The backup job's own settings are
//! copied but not restored (Keep saves them at the same moment).
//!
//! What is read: every job's settings file (as files: this job never reads
//! another job's settings through that job), the list of copies in
//! `/var/lib/wick/backups` (`ls -1`), the clock (`date -u`), and an opened
//! copy waiting in the private staging folder
//! (`/var/lib/wick/backup-staging/restore.json`).
//!
//! What Apply does, one action at a time (the action, the copy's name and
//! the passphrase are never stored):
//!
//! - **Make a backup** (low impact): write a new copy. Undo removes it.
//! - **Open a backup** (low impact): unseal or copy it into the private
//!   staging folder, where the page checks it. Undo removes it.
//! - **Restore** (high impact): write each job's settings file from the
//!   opened copy, then remove the opened copy. Undo puts every old settings
//!   file back. After Keep, wickd loads the restored settings, and each
//!   job's page shows the plan that would make the machine match; nothing
//!   on the machine changes until the owner applies and keeps that plan too.
//! - **Close** (low impact): remove the opened copy without restoring it.

pub mod gpg;
pub mod plain;

use std::collections::BTreeMap;
use std::fmt;

use serde::{Deserialize, Serialize};
use serde_json::Value;
use wick_core::{
    Action, Allow, Answer, Answers, Change, Changes, Choice, ColumnName, Command, Field, FieldKind, Job, Look, Node, Parameter, Problem,
    Status, Step, Tuning,
};

pub const ABOUT: wick_core::About = wick_core::About {
    id: "backup",
    title: "Backup",
    expert: "configuration backup and restore (sealed with OpenPGP, or plain without secrets)",
    summary: "Keep a copy of the settings, and put it back.",
    parameters: &[MOST_BACKUPS, LARGEST_BACKUP, SHORTEST_PASSPHRASE],
    guide: include_str!("../../../../../docs/manual/backup.md"),
    source: file!(),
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
        "The biggest copy this page makes or opens. A bigger one is refused, so a broken or hostile file cannot fill the router's memory.",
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
pub const SETTINGS_FOLDER: &str = "/etc/wick";

/// Where copies are kept. Made owner-only (mode 700) before each new copy.
pub const BACKUPS_FOLDER: &str = "/var/lib/wick/backups";

/// The private folder (mode 700) where a passphrase, a copy being sealed or
/// an opened copy wait for one step.
pub const STAGING_FOLDER: &str = "/var/lib/wick/backup-staging";

/// An opened copy, checked by the page before it can be restored.
pub const OPENED: &str = "/var/lib/wick/backup-staging/restore.json";

/// The first word of every copy, and its version.
const FORMAT: &str = "wick-backup";
const VERSION: u32 = 1;

/// The longest name a copy may have (before its `.json` or `.json.gpg`).
const NAME_MOST: usize = 48;

/// Key names that hold a secret in any job, whatever the job calls its
/// fields: a second net under the keys of each job's secret fields. Only
/// text values are left out by this rule (a number such as a parameter
/// named `most_tokens` is not a secret).
const SECRET_WORDS: &[&str] = &["password", "passphrase", "secret", "psk", "private_key", "token"];

// What both ways read and may change. Each way lists them in its own
// declaration; they are named once here so both say the same thing.

/// Every job's settings file (only ids from the registry are ever asked).
pub const READ_SETTINGS: Allow = Allow::File { path: "/etc/wick/*.json" };
/// The list of copies kept on the router.
pub const READ_BACKUPS: Allow = Allow::Program { program: "ls", args: &["-1", "--", "/var/lib/wick/backups"] };
/// The time, in UTC, written into each new copy.
pub const READ_CLOCK: Allow = Allow::Program { program: "date", args: &["-u", "+%Y-%m-%dT%H:%M:%SZ"] };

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
    "writes a plain backup with every secret left out; nothing the router uses reads it",
);
pub const RESTORE_SETTINGS: Change = Change::high(
    Allow::File { path: "/etc/wick/*.json" },
    "replaces a job's settings file: after Keep, wickd loads it and that job's page shows the plan that makes the machine match",
);

pub struct Backup;

/// What the owner wants. Stored as `backup.json`: only the parameters. The
/// action and the copy's name are for one plan and are never stored (the
/// passphrase is the gpg way's, and never stored either).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Settings {
    #[serde(skip)]
    pub task: Task,
    #[serde(skip)]
    pub name: Option<BackupName>,
    #[serde(default)]
    pub tuning: Tuning,
}

/// The one thing a plan does.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Task {
    /// Only save the parameters.
    #[default]
    Nothing,
    /// Make a new copy.
    Save,
    /// Unseal (or copy) a kept copy into the staging folder, to check it.
    Open,
    /// Put the opened copy's settings back.
    Restore,
    /// Remove the opened copy without restoring it.
    Close,
}

impl Task {
    const ALL: [(Task, &'static str, &'static str); 5] = [
        (Task::Nothing, "nothing", "Nothing (only save the settings below)"),
        (Task::Save, "save", "Make a backup now"),
        (Task::Open, "open", "Open a backup to check it before restoring"),
        (Task::Restore, "restore", "Restore the opened backup"),
        (Task::Close, "close", "Close the opened backup without restoring"),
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
                text.chars().filter(|c| !c.is_control()).take(NAME_MOST).collect::<String>()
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

/// How a copy was made.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// Sealed with a passphrase: `<name>.json.gpg`.
    Sealed,
    /// Plain, secrets left out: `<name>.json`.
    Plain,
}

/// One copy kept on the router.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Kept {
    pub name: BackupName,
    pub kind: Kind,
}

impl Kept {
    /// Its file name: `nightly.json.gpg` or `nightly.json`.
    pub fn file(&self) -> String {
        match self.kind {
            Kind::Sealed => format!("{}.json.gpg", self.name),
            Kind::Plain => format!("{}.json", self.name),
        }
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
    /// This way seals copies with a passphrase.
    pub seals: bool,
    /// What this way leaves out of a copy, by job id (`settings.password`).
    pub leaves_out: Vec<(String, Vec<String>)>,
    pub source: String,
    pub notes: Vec<String>,
}

/// An opened copy, checked against what the router has now.
#[derive(Debug, Default)]
pub struct Opened {
    /// When it was made (UTC), as written in it.
    pub made: String,
    /// Each job in it, and what restoring would do.
    pub jobs: Vec<Restoring>,
    /// Why it cannot be restored. Empty: it can.
    pub problems: Vec<String>,
}

/// One job's settings file as a restore would write it.
#[derive(Debug)]
pub struct Restoring {
    pub id: String,
    /// The file to write (pretty JSON, as wickd writes settings files).
    pub text: PrivateText,
    /// It differs from the file there now.
    pub changes: bool,
    /// Secrets left out of a plain copy, kept from the file there now.
    pub kept_secrets: usize,
}

/// A settings file's text, which may hold a secret: `{:?}` never shows it.
#[derive(Clone, PartialEq)]
pub struct PrivateText(pub String);

impl fmt::Debug for PrivateText {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("PrivateText((hidden))")
    }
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
        let mut fields = vec![
            Field::new(
                "task",
                "What to do",
                "backup action (not stored)",
                "Make a copy of the settings, open one to check it, restore the opened one, or close it. Nothing runs until you see the plan.",
                FieldKind::Choice { options },
                s.task.value(),
            ),
            Field::new(
                "name",
                "Backup name",
                "archive name (not stored)",
                "The name of a new copy, or of the copy to open, as listed on this page: lower-case letters, digits and -, like 2026-12-01.",
                FieldKind::Text { max_len: NAME_MOST },
                s.name.as_ref().map(|n| n.to_string()).unwrap_or_default(),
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
        match changes.get("name").map(str::trim) {
            None => {}
            Some("") => s.name = None,
            Some(text) => match BackupName::parse(text) {
                Ok(name) => s.name = Some(name),
                Err(why) => problems.push(Problem::about("name", why)),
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

fn check_settings(s: &Settings, seen: &Seen) -> Vec<Problem> {
    let mut problems = Vec::new();
    let named = s.name.as_ref();
    let found = |name: &BackupName| seen.kept.iter().flatten().find(|k| &k.name == name);
    match s.task {
        Task::Nothing => {}
        Task::Save => {
            match (named, &seen.kept) {
                (None, _) => problems.push(Problem::about("name", "Give the new backup a name, like 2026-12-01.")),
                (Some(_), None) => problems.push(Problem::general(
                    "The backups folder could not be listed, so this page cannot tell whether that name is free. Nothing can be saved until it can.",
                )),
                (Some(name), Some(kept)) => {
                    if found(name).is_some() {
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
            if seen.files.is_empty() {
                problems.push(Problem::general(format!(
                    "No job settings files were found in {SETTINGS_FOLDER}, so there is nothing to copy (is wickd using another settings folder?)."
                )));
            }
            let size = archive(seen, None).len();
            if size > largest(s) {
                problems.push(Problem::general(format!(
                    "This backup would be {} KiB, more than \"Largest backup\" allows ({} KiB).",
                    size / 1024,
                    largest(s) / 1024
                )));
            }
        }
        Task::Open => {
            match named {
                None => problems.push(Problem::about("name", "Give the name of the backup to open, as listed on this page.")),
                Some(name) if found(name).is_none() => {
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
    }
    problems
}

/// The largest copy allowed, in bytes.
fn largest(s: &Settings) -> usize {
    usize::try_from(s.tuning.get(&LARGEST_BACKUP)).unwrap_or(0).saturating_mul(1024)
}

/// Every job id this router knows, the ways each built job has, and the
/// keys of each built job's secret fields. Asked of the registry whenever
/// the job looks (never when the concept is built).
struct Known {
    ids: Vec<&'static str>,
    ways: BTreeMap<&'static str, Vec<&'static str>>,
    secrets: BTreeMap<&'static str, Vec<String>>,
}

fn known() -> Known {
    let built = crate::registry::built();
    let mut known = Known { ids: Vec::new(), ways: BTreeMap::new(), secrets: BTreeMap::new() };
    for concept in &built {
        let id = concept.about().id;
        known.ids.push(id);
        known.ways.insert(id, concept.ways().iter().map(|w| w.about.id).collect());
        known.secrets.insert(id, concept.fields().into_iter().filter(Field::is_secret).map(|f| f.key).collect());
    }
    known.ids.extend(crate::registry::PLANNED.iter().map(|a| a.id));
    known
}

/// The settings file of one job: `/etc/wick/<id>.json`.
pub fn settings_path(id: &str) -> String {
    format!("{SETTINGS_FOLDER}/{id}.json")
}

/// The list of copies kept.
pub fn list_backups() -> Look {
    Look::command("ls", &["-1", "--", BACKUPS_FOLDER])
}

/// The clock, in UTC.
pub fn clock() -> Look {
    Look::command("date", &["-u", "+%Y-%m-%dT%H:%M:%SZ"])
}

/// What both ways read: every known job's settings file, the list of
/// copies, the clock and an opened copy.
fn looks() -> Vec<Look> {
    let mut looks: Vec<Look> = known().ids.iter().map(|id| Look::file(&settings_path(id))).collect();
    looks.extend([list_backups(), clock(), Look::file(OPENED)]);
    looks
}

/// Turn the answers into the job's facts (both ways read the same things).
/// The way then says whether it seals copies and what it leaves out.
fn see_files(settings: &Settings, answers: &Answers) -> Seen {
    let known = known();
    let mut seen = Seen::default();
    for id in &known.ids {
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
    seen.now = answers.text(&clock()).map(str::trim).filter(|t| is_utc_time(t)).map(String::from);
    match answers.get(&Look::file(OPENED)) {
        Some(Answer::Text(text)) => seen.opened = Some(check_opened(text, &seen.files, &known, largest(settings))),
        Some(Answer::Failed(why)) => seen.notes.push(format!("The opened backup could not be read: {why}")),
        _ => {}
    }
    seen
}

/// `ls -1` of the backups folder: copies this page made, and how many
/// other files are there. Strict: a name that is not a backup name is not a
/// copy.
fn parse_list(text: &str) -> (Vec<Kept>, usize) {
    let mut kept = Vec::new();
    let mut others = 0;
    for line in text.lines().filter(|l| !l.is_empty()) {
        let found = match line.strip_suffix(".json.gpg") {
            Some(base) => BackupName::parse(base).ok().map(|name| Kept { name, kind: Kind::Sealed }),
            None => line.strip_suffix(".json").and_then(|base| BackupName::parse(base).ok()).map(|name| Kept { name, kind: Kind::Plain }),
        };
        match found {
            Some(copy) => kept.push(copy),
            None => others += 1,
        }
    }
    (kept, others)
}

/// `2026-12-01T00:35:58Z`, and nothing else.
fn is_utc_time(text: &str) -> bool {
    let bytes = text.as_bytes();
    let digit = |i: usize| bytes.get(i).is_some_and(u8::is_ascii_digit);
    bytes.len() == 20
        && [0, 1, 2, 3, 5, 6, 8, 9, 11, 12, 14, 15, 17, 18].iter().all(|&i| digit(i))
        && bytes[4] == b'-'
        && bytes[7] == b'-'
        && bytes[10] == b'T'
        && bytes[13] == b':'
        && bytes[16] == b':'
        && bytes[19] == b'Z'
}

/// One step in a JSON path: a key of an object, or a place in a list.
type Path = Vec<Value>;

/// Does this key hold a secret? A key of one of the job's secret fields
/// always; a key named like a secret when its value is text.
fn is_secret(key: &str, value: &Value, secret_keys: &[String]) -> bool {
    let lower = key.to_ascii_lowercase();
    secret_keys.iter().any(|k| k == key) || (value.is_string() && SECRET_WORDS.iter().any(|word| lower.contains(word)))
}

/// Take every secret out of a settings file (under `settings` and
/// `way_settings`, at any depth). Returns where each one was.
fn strip(file: &mut Value, secret_keys: &[String]) -> Vec<Path> {
    let mut left_out = Vec::new();
    for part in ["settings", "way_settings"] {
        if let Some(inner) = file.get_mut(part) {
            strip_inside(inner, &mut vec![Value::from(part)], secret_keys, &mut left_out);
        }
    }
    left_out
}

fn strip_inside(value: &mut Value, at: &mut Path, secret_keys: &[String], left_out: &mut Vec<Path>) {
    match value {
        Value::Object(map) => {
            let secret: Vec<String> = map.iter().filter(|(k, v)| is_secret(k, v, secret_keys)).map(|(k, _)| k.clone()).collect();
            for key in secret {
                map.remove(&key);
                let mut path = at.clone();
                path.push(Value::from(key));
                left_out.push(path);
            }
            for (key, inner) in map.iter_mut() {
                at.push(Value::from(key.as_str()));
                strip_inside(inner, at, secret_keys, left_out);
                at.pop();
            }
        }
        Value::Array(list) => {
            for (index, inner) in list.iter_mut().enumerate() {
                at.push(Value::from(index));
                strip_inside(inner, at, secret_keys, left_out);
                at.pop();
            }
        }
        _ => {}
    }
}

/// A path as a person reads it: `settings.password`, `settings.peers.0.key`.
fn path_text(path: &[Value]) -> String {
    path.iter()
        .map(|step| match step {
            Value::String(key) => key.clone(),
            other => other.to_string(),
        })
        .collect::<Vec<_>>()
        .join(".")
}

/// The value at a path, if it is there.
fn at_path<'a>(value: &'a Value, path: &[Value]) -> Option<&'a Value> {
    path.iter().try_fold(value, |inner, step| match (inner, step) {
        (Value::Object(map), Value::String(key)) => map.get(key),
        (Value::Array(list), Value::Number(n)) => list.get(usize::try_from(n.as_u64()?).ok()?),
        _ => None,
    })
}

/// Put a value back at a path whose last step is an object key.
fn put_at(value: &mut Value, path: &[Value], new: Value) -> bool {
    let Some((Value::String(key), parent)) = path.split_last() else { return false };
    let mut inner = value;
    for step in parent {
        inner = match (inner, step) {
            (Value::Object(map), Value::String(k)) => match map.get_mut(k) {
                Some(next) => next,
                None => return false,
            },
            (Value::Array(list), Value::Number(n)) => {
                match n.as_u64().and_then(|n| usize::try_from(n).ok()).and_then(|i| list.get_mut(i)) {
                    Some(next) => next,
                    None => return false,
                }
            }
            _ => return false,
        };
    }
    match inner {
        Value::Object(map) => {
            map.insert(key.clone(), new);
            true
        }
        _ => false,
    }
}

/// What a plain copy would leave out, by job id, as people read it.
fn leaves_out(seen: &Seen) -> Vec<(String, Vec<String>)> {
    let known = known();
    let none = Vec::new();
    seen.files
        .iter()
        .filter_map(|(id, file)| {
            let mut copy = file.0.clone();
            let left = strip(&mut copy, known.secrets.get(id.as_str()).unwrap_or(&none));
            (!left.is_empty()).then(|| (id.clone(), left.iter().map(|p| path_text(p)).collect()))
        })
        .collect()
}

/// A new copy's text: every settings file found, as one JSON document.
/// With `strip` set (the plain way), every secret is taken out and listed
/// under `left_out`.
fn archive(seen: &Seen, strip_with: Option<&Known>) -> String {
    let mut files = serde_json::Map::new();
    let mut left = serde_json::Map::new();
    let none = Vec::new();
    for (id, file) in &seen.files {
        let mut file = file.0.clone();
        if let Some(known) = strip_with {
            let paths = strip(&mut file, known.secrets.get(id.as_str()).unwrap_or(&none));
            if !paths.is_empty() {
                left.insert(id.clone(), Value::Array(paths.into_iter().map(Value::Array).collect()));
            }
        }
        files.insert(id.clone(), file);
    }
    let mut document = serde_json::Map::new();
    document.insert("format".into(), Value::from(FORMAT));
    document.insert("version".into(), Value::from(VERSION));
    document.insert("made".into(), Value::from(seen.now.clone().unwrap_or_else(|| "unknown".into())));
    document.insert("files".into(), Value::Object(files));
    if strip_with.is_some() {
        document.insert("left_out".into(), Value::Object(left));
    }
    serde_json::to_string_pretty(&Value::Object(document)).unwrap_or_default() + "\n"
}

/// A copy as it is read back. Strict: an unknown key refuses it.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Copy {
    format: String,
    version: u32,
    made: String,
    files: BTreeMap<String, Value>,
    #[serde(default)]
    left_out: BTreeMap<String, Vec<Path>>,
}

/// Check an opened copy, and work out what restoring it would write. Each
/// file must belong to a job this router knows, name one of that job's
/// ways and hold its settings; a plain copy's left-out secrets are kept from
/// the files there now, and a file whose secret this router does not have
/// is refused (it would come back empty).
fn check_opened(text: &str, current: &[(String, Private)], known: &Known, largest: usize) -> Opened {
    let refuse = |says: String| Opened { made: "unknown".into(), jobs: Vec::new(), problems: vec![says] };
    if text.len() > largest {
        return refuse(format!("it is {} KiB, more than \"Largest backup\" allows ({} KiB).", text.len() / 1024, largest / 1024));
    }
    let copy: Copy = match serde_json::from_str(text) {
        Ok(copy) => copy,
        Err(e) => return refuse(format!("it is not a backup this page made ({e}).")),
    };
    if copy.format != FORMAT || copy.version != VERSION {
        return refuse(format!("it is not a backup this page can read (format {FORMAT}, version {VERSION})."));
    }
    let made = if is_utc_time(&copy.made) || copy.made == "unknown" { copy.made.clone() } else { "unknown".into() };
    let mut opened = Opened { made, ..Opened::default() };
    for id in copy.left_out.keys() {
        if !copy.files.contains_key(id) {
            opened.problems.push(format!("it lists left-out secrets for {}, which it does not hold.", clean(id)));
        }
    }
    for (id, file) in &copy.files {
        let Some(known_id) = known.ids.iter().find(|k| **k == id) else {
            opened.problems.push(format!("it holds settings for \"{}\", which is not a job on this router.", clean(id)));
            continue;
        };
        if let Some(problem) = check_file_shape(known_id, file, known) {
            opened.problems.push(problem);
            continue;
        }
        if *known_id == ABOUT.id {
            // Keep saves this job's own settings at the same moment.
            continue;
        }
        let now = current.iter().find(|(c, _)| c == id).map(|(_, v)| &v.0);
        let mut file = file.clone();
        let left = copy.left_out.get(id).map(Vec::as_slice).unwrap_or_default();
        let mut kept_secrets = 0;
        for path in left {
            match now.and_then(|now| at_path(now, path)) {
                Some(value) if put_at(&mut file, path, value.clone()) => kept_secrets += 1,
                Some(_) => opened.problems.push(format!("{id}: the left-out {} does not fit the backup.", path_text(path))),
                None => opened.problems.push(format!(
                    "{id}: this plain backup left out {}, and this router has none to keep, so it would come back empty. Use a sealed backup, or set it on that job's page first.",
                    path_text(path)
                )),
            }
        }
        let changes = now != Some(&file);
        let text = serde_json::to_string_pretty(&file).unwrap_or_default();
        opened.jobs.push(Restoring { id: id.clone(), text: PrivateText(text), changes, kept_secrets });
    }
    opened
}

/// A settings file must be `{"way": "<one of the job's ways>", "settings":
/// {...}}`, with `way_settings` beside them if the way has its own.
fn check_file_shape(id: &str, file: &Value, known: &Known) -> Option<String> {
    let Value::Object(map) = file else { return Some(format!("{id}: its settings are not a JSON object.")) };
    if let Some(extra) = map.keys().find(|k| !["way", "settings", "way_settings"].contains(&k.as_str())) {
        return Some(format!("{id}: it holds \"{}\", which no settings file has.", clean(extra)));
    }
    if !map.get("settings").is_some_and(Value::is_object) {
        return Some(format!("{id}: it has no settings."));
    }
    let Some(way) = map.get("way").and_then(Value::as_str) else { return Some(format!("{id}: it names no way.")) };
    match known.ways.get(id) {
        Some(ways) if ways.contains(&way) => None,
        Some(_) => Some(format!("{id}: this router has no way called \"{}\" for it.", clean(way))),
        None => Some(format!("{id}: that job is not built on this router, so it has no settings to restore.")),
    }
}

/// Text from a file, made safe to repeat in a sentence.
fn clean(text: &str) -> String {
    text.chars().filter(|c| !c.is_control()).take(NAME_MOST).collect()
}

/// The step both ways run to restore: write every settings file that
/// differs from the opened copy, then remove the opened copy. Undo: the
/// applier puts every old settings file back; the opened copy (put back
/// too) is removed again, because it may hold secrets.
fn restore_step(seen: &Seen) -> Option<Step> {
    let opened = seen.opened.as_ref()?;
    let changing: Vec<&Restoring> = opened.jobs.iter().filter(|j| j.changes).collect();
    if changing.is_empty() {
        let step = Step::new("Close the opened backup: every job's settings are already the same").run(Command::remove_file(OPENED));
        return Some(step.undo(Command::remove_file(OPENED)));
    }
    let names: Vec<&str> = changing.iter().map(|j| j.id.as_str()).collect();
    let mut step = Step::new(format!("Put back the settings of {} from the opened backup", names.join(", ")));
    for job in &changing {
        step = step.run(Command::write_file(&settings_path(&job.id), job.text.0.clone()).hiding(&job.text.0));
    }
    Some(
        step.run(Command::remove_file(OPENED)).undo(Command::remove_file(OPENED)).notice(
            "Nothing on the machine changes yet. After Keep, wickd loads the restored settings, and each job's page shows the plan that makes the machine match; nothing runs until you apply and keep it there.",
        ),
    )
}

/// The step both ways run to close an opened copy without restoring it.
fn close_step() -> Step {
    Step::new("Close the opened backup without restoring it").run(Command::remove_file(OPENED))
}

fn draw_page(s: &Settings, seen: &Seen) -> Node<Action> {
    Node::column(vec![save_card(seen), kept_card(s, seen), restore_card(seen), reset_card()])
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
        "Never in a backup: wickd.json (the admin password, the agents' tokens and what each may do). Restoring it could give an agent more power than you gave it.",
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
                            Kind::Sealed => Node::badge("sealed with a passphrase", Status::Ok),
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
        "They live in {BACKUPS_FOLDER} (readable by wickd's user only). Copy one off the router (scp) to keep it safe from a broken board; downloading it from this page is not built yet."
    )));
    Node::card(card)
}

fn restore_card(seen: &Seen) -> Node<Action> {
    let mut card = vec![Node::anchor("restore"), Node::heading("Restore")];
    let Some(opened) = &seen.opened else {
        card.push(Node::body(
            "No backup is open. To restore one: choose \"Open a backup to check it before restoring\" with its name, apply and keep; this page then shows exactly what it would put back.",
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
    let rows = opened
        .jobs
        .iter()
        .map(|job| {
            let what = if job.changes { Node::badge("replaced", Status::Warning) } else { Node::badge("already the same", Status::Ok) };
            let kept = if job.kept_secrets > 0 { format!("{} secrets kept from now", job.kept_secrets) } else { String::new() };
            vec![Node::body(job.id.clone()), what, Node::muted(kept)]
        })
        .collect();
    card.push(Node::Table {
        columns: vec![
            ColumnName::new("job", "settings file"),
            ColumnName::new("restoring", "change"),
            ColumnName::new("secrets", "left out"),
        ],
        rows,
    });
    card.push(Node::muted(
        "Restoring replaces these settings files, under the keep timer. After Keep, each job's page shows the plan that makes the machine match; nothing runs until you apply and keep it there. This page's own settings are kept as they are.",
    ));
    Node::card(card)
}

fn reset_card() -> Node<Action> {
    Node::card(vec![
        Node::anchor("factory-reset"),
        Node::row(vec![Node::heading("Factory reset"), Node::badge("not built yet", Status::Neutral)]),
        Node::body(
            "Wiping every setting, secret, the journal and the usage history, back to the first start, is not built yet: it must also remove the admin password and the agents' tokens in wickd.json, which no job may touch. Today: stop wickd, remove /etc/wick and /var/lib/wick, and run wickd password again.",
        ),
    ])
}

/// The concept: this job with its ways, best first.
pub fn concept() -> crate::concept::Concept {
    crate::concept::Concept::new(Backup).way(gpg::Gpg).way(plain::Plain).build()
}

#[cfg(test)]
mod tests {
    use super::*;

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
        let (kept, others) = parse_list("2026-12-01.json.gpg\nnightly.json\nnotes.txt\n-rf.json\nOLD.json\n");
        assert_eq!(kept.iter().map(Kept::file).collect::<Vec<_>>(), ["2026-12-01.json.gpg", "nightly.json"]);
        assert_eq!(others, 3);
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
        let known = known();
        assert!(!known.ids.contains(&"wickd"), "no job is called wickd, so its file is never a path this job builds");
        let text = archive(&seen_with(vec![("wireless-network", wifi_file())]), Some(&known));
        assert!(!text.contains("example-passphrase"));
        assert!(text.contains("\"left_out\"") && text.contains("\"password\""));
        assert!(text.contains("\"made\": \"2026-12-01T00:35:58Z\""));
    }

    fn opened(copy: Value, current: Vec<(&str, Value)>) -> Opened {
        let current: Vec<(String, Private)> = current.into_iter().map(|(id, v)| (id.to_string(), Private(v))).collect();
        check_opened(&copy.to_string(), &current, &known(), 1024 * 1024)
    }

    fn copy_of(files: Value, left_out: Value) -> Value {
        serde_json::json!({ "format": "wick-backup", "version": 1, "made": "2026-12-01T00:35:58Z", "files": files, "left_out": left_out })
    }

    #[test]
    fn restoring_a_plain_backup_keeps_the_current_password() {
        let mut stripped = wifi_file();
        let _ = strip(&mut stripped, &["password".to_string()]);
        let mut now = wifi_file();
        now["settings"]["channel"] = Value::from(36);
        let result = opened(
            copy_of(
                serde_json::json!({ "wireless-network": stripped }),
                serde_json::json!({ "wireless-network": [["settings", "password"]] }),
            ),
            vec![("wireless-network", now)],
        );
        assert!(result.problems.is_empty(), "{:?}", result.problems);
        let job = &result.jobs[0];
        assert!(job.changes && job.kept_secrets == 1);
        assert!(job.text.0.contains("\"password\": \"example-passphrase\"") && job.text.0.contains("\"channel\": 149"));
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
    fn an_opened_backup_with_a_strange_job_way_or_key_is_refused() {
        let strange_job = opened(copy_of(serde_json::json!({ "wickd": { "way": "x", "settings": {} } }), serde_json::json!({})), vec![]);
        assert!(strange_job.problems.iter().any(|p| p.contains("not a job on this router")));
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
    fn an_opened_backup_larger_than_allowed_is_refused_before_it_is_read() {
        let current: Vec<(String, Private)> = Vec::new();
        let result = check_opened(&"x".repeat(2048), &current, &known(), 1024);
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
        assert!(!result.jobs[0].changes);
        let seen = Seen { opened: Some(result), ..Seen::default() };
        let step = restore_step(&seen).unwrap_or_else(|| Step::new("none"));
        assert_eq!(step.commands.iter().map(Command::short).collect::<Vec<_>>(), ["remove /var/lib/wick/backup-staging/restore.json"]);
    }

    #[test]
    fn saving_needs_a_new_name_and_room() {
        let seen = Seen {
            kept: Some(vec![Kept { name: BackupName("nightly".into()), kind: Kind::Sealed }]),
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
    fn restoring_or_closing_needs_an_opened_backup() {
        assert!(says(&check_settings(&named(Task::Restore, "a"), &Seen::default())).contains("No backup is open"));
        assert!(says(&check_settings(&named(Task::Close, "a"), &Seen::default())).contains("nothing to close"));
        let broken = Seen {
            opened: Some(Opened { problems: vec!["it is not a backup this page made.".into()], ..Opened::default() }),
            ..Seen::default()
        };
        assert!(says(&check_settings(&named(Task::Restore, "a"), &broken)).contains("cannot be restored"));
    }

    #[test]
    fn a_settings_file_never_shows_in_debug_output() {
        let seen = seen_with(vec![("wireless-network", wifi_file())]);
        assert!(!format!("{seen:?}").contains("example-passphrase"));
    }

    #[test]
    fn the_clock_is_read_strictly() {
        assert!(is_utc_time("2026-12-01T00:35:58Z"));
        assert!(!is_utc_time("2026-12-01 00:35:58") && !is_utc_time("2026-12-01T00:35:58Z\n") && !is_utc_time(""));
    }
}
