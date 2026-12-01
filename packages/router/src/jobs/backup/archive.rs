//! The archive: what one backup file holds, how a plain copy leaves its
//! secrets out, and how an opened copy is checked before any of it is used.
//!
//! In plain words: a backup is one file with every job's settings in it,
//! and a label saying what it is and when it was made. A plain copy takes
//! every secret out and writes down where each one was, so that putting it
//! back can fill the secrets in again from the router as it is then. An
//! opened copy is read with suspicion: anything this router does not know,
//! anything too big, anything a job would not accept, and the whole copy is
//! refused with the reason.
//!
//! Expert terms: a versioned JSON document (`format`, `version`, `made`,
//! `files`, `left_out`); secret redaction by field and by key name; strict
//! deserialisation (`deny_unknown_fields`) and validation against each
//! job's own settings type before use (docs/standard.md F-08).
//!
//! What is read and what Apply does: nothing here. The job's look reads
//! the files; its steps write them (see `mod.rs`).

use std::collections::BTreeMap;
use std::fmt;

use serde::Deserialize;
use serde_json::Value;

use super::restored::{self, Comparison, Hidden};
use super::{clean, clean_long, Known, Private, Seen, ABOUT};
use crate::programs::date;

/// The first word of every copy, and its version.
pub(super) const FORMAT: &str = "wick-backup";
pub(super) const VERSION: u32 = 1;

/// The largest settings file of one job a restore takes: wickd itself
/// reads no settings file larger (`LONGEST_SETTINGS` in
/// `server/src/lifecycle.rs`).
pub(super) const LONGEST_SETTINGS_FILE: usize = 256 * 1024;

/// Key names that hold a secret in any job, whatever the job calls its
/// fields: a second net under the keys of each job's secret fields. Only
/// text values are left out by this rule (a number such as a parameter
/// named `most_tokens` is not a secret).
const SECRET_WORDS: &[&str] = &["password", "passphrase", "secret", "psk", "private_key", "token"];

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

/// One job's settings file as a restore would leave it in the waiting room.
#[derive(Debug)]
pub struct Restoring {
    pub id: String,
    /// The job's plain name ("Wireless network").
    pub title: &'static str,
    /// The file to write (pretty JSON, as wickd writes settings files).
    pub text: PrivateText,
    /// Every secret in it, to hide on the plan page, value by value.
    pub hidden: Hidden,
    /// What differs from the settings kept now, secrets hidden.
    pub comparison: Comparison,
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

/// A plain copy's text with every secret shown as "(hidden)": a copy made
/// here has none, but a pasted one may hold anything, and a page never
/// shows a secret.
pub(super) fn without_secrets(text: &str) -> String {
    secrets_in_copy(text).iter().fold(text.to_string(), |shown, secret| shown.replace(secret.as_str(), wick_core::plan::HIDDEN))
}

/// Every secret value in a plain copy's settings files, by the same rule
/// that leaves secrets out of plain copies.
pub(super) fn secrets_in_copy(text: &str) -> Vec<String> {
    let known = Known::now();
    let copy: Option<BackupFile> = serde_json::from_str(text).ok();
    copy.iter().flat_map(|c| &c.files).flat_map(|(id, file)| restored::secret_texts(file, known.secret_keys(id)).0).collect()
}

/// One step in a JSON path: a key of an object, or a place in a list.
type Path = Vec<Value>;

/// Does this key hold a secret? A key of one of the job's secret fields
/// always; a key named like a secret when its value is text.
pub(super) fn is_secret(key: &str, value: &Value, secret_keys: &[String]) -> bool {
    let lower = key.to_ascii_lowercase();
    secret_keys.iter().any(|k| k == key) || (value.is_string() && SECRET_WORDS.iter().any(|word| lower.contains(word)))
}

/// Take every secret out of a settings file (under `settings` and
/// `way_settings`, at any depth). Returns where each one was.
pub(super) fn strip(file: &mut Value, secret_keys: &[String]) -> Vec<Path> {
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
pub(super) fn path_text(path: &[Value]) -> String {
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
pub(super) fn leaves_out(seen: &Seen) -> Vec<(String, Vec<String>)> {
    let known = Known::now();
    seen.files
        .iter()
        .filter_map(|(id, file)| {
            let mut copy = file.0.clone();
            let left = strip(&mut copy, known.secret_keys(id));
            (!left.is_empty()).then(|| (id.clone(), left.iter().map(|p| path_text(p)).collect()))
        })
        .collect()
}

/// A new copy's text: every settings file found, as one JSON document.
/// With `strip_with` set (the plain way), every secret is taken out and
/// listed under `left_out`.
pub(super) fn make_copy(seen: &Seen, strip_with: Option<&Known>) -> String {
    let mut files = serde_json::Map::new();
    let mut left = serde_json::Map::new();
    for (id, file) in &seen.files {
        let mut file = file.0.clone();
        if let Some(known) = strip_with {
            let paths = strip(&mut file, known.secret_keys(id));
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

/// A backup file as it is read back. Strict: an unknown key refuses it.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct BackupFile {
    pub format: String,
    pub version: u32,
    pub made: String,
    pub files: BTreeMap<String, Value>,
    #[serde(default)]
    pub left_out: BTreeMap<String, Vec<Path>>,
}

/// Check an opened copy, and work out what restoring it would leave in the
/// waiting room. The whole copy is refused when it is too large, not in
/// this job's format, or when any file in it is refused ([`open_one`]).
pub(super) fn check_opened(text: &str, current: &[(String, Private)], known: &Known, largest: usize) -> Opened {
    let refuse = |says: String| Opened { made: "unknown".into(), jobs: Vec::new(), problems: vec![says] };
    if text.len() > largest {
        return refuse(format!("it is {} KiB, more than \"Largest backup\" allows ({} KiB).", text.len() / 1024, largest / 1024));
    }
    let copy: BackupFile = match serde_json::from_str(text) {
        Ok(copy) => copy,
        Err(e) => return refuse(format!("it is not a backup this page made ({e}).")),
    };
    if copy.format != FORMAT || copy.version != VERSION {
        return refuse(format!("it is not a backup this page can read (format {FORMAT}, version {VERSION})."));
    }
    let made = if date::is_utc_time(&copy.made) || copy.made == "unknown" { copy.made.clone() } else { "unknown".into() };
    let mut opened = Opened { made, ..Opened::default() };
    for id in copy.left_out.keys().filter(|id| !copy.files.contains_key(*id)) {
        opened.problems.push(format!("it lists left-out secrets for {}, which it does not hold.", clean(id)));
    }
    for (id, file) in &copy.files {
        if id == ABOUT.id {
            // The backup job's own settings stay as they are; its shape is
            // still checked, like every other file's.
            opened.problems.extend(check_file_shape(id, file, known));
            continue;
        }
        let now = current.iter().find(|(kept, _)| kept == id).map(|(_, file)| &file.0);
        let left_out = copy.left_out.get(id).map(Vec::as_slice).unwrap_or_default();
        match open_one(id, file, left_out, now, known) {
            Ok(job) => opened.jobs.push(job),
            Err(problems) => opened.problems.extend(problems),
        }
    }
    opened
}

/// One job's file in an opened copy, checked, with a plain copy's left-out
/// secrets filled in from the settings kept now. Refused when the job is
/// not one this router knows (so a name can never be a path), when the
/// file is not shaped like a settings file or names a way the job does not
/// have, when a left-out secret has nothing to be filled in from (it would
/// come back empty), when it is larger than wickd reads, or when the job
/// itself would not load it.
fn open_one(id: &str, file: &Value, left_out: &[Path], now: Option<&Value>, known: &Known) -> Result<Restoring, Vec<String>> {
    let Some(job) = known.ids().find(|known_id| *known_id == id) else { return Err(vec![not_a_job(id)]) };
    if let Some(problem) = check_file_shape(job, file, known) {
        return Err(vec![problem]);
    }
    let mut file = file.clone();
    let mut problems = Vec::new();
    for path in left_out {
        match now.and_then(|now| at_path(now, path)) {
            Some(value) if put_at(&mut file, path, value.clone()) => {}
            Some(_) => problems.push(format!("{job}: the left-out {} does not fit the backup.", path_text(path))),
            None => problems.push(format!(
                "{job}: this plain backup left out {}, and this router has none to keep, so it would come back empty. Use a sealed backup, or set it on that job's page first.",
                path_text(path)
            )),
        }
    }
    let text = serde_json::to_string_pretty(&file).unwrap_or_default();
    if text.len() > LONGEST_SETTINGS_FILE {
        problems.push(format!("{job}: its settings are larger than wickd reads ({} KiB).", LONGEST_SETTINGS_FILE / 1024));
    }
    if !problems.is_empty() {
        return Err(problems);
    }
    let comparison = restored::compare(job, now, &file, known)
        .map_err(|why| vec![format!("{job}: its settings cannot be used here: {}", clean_long(&why))])?;
    Ok(Restoring {
        id: job.to_string(),
        title: known.title(job),
        text: PrivateText(text),
        hidden: restored::secret_texts(&file, known.secret_keys(job)),
        comparison,
        kept_secrets: left_out.len(),
    })
}

/// Why a file in a copy that names no job here is refused. wickd's own
/// settings get a plain word of their own.
fn not_a_job(id: &str) -> String {
    if id == "wickd" {
        return "it holds wickd's own settings (the admin password, the agents' tokens, where the pages answer). A restore never writes them, so a copy holding them is refused.".to_string();
    }
    format!("it holds settings for \"{}\", which is not a job on this router.", clean(id))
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
    match known.job(id) {
        Some(job) if job.ways.contains(&way) => None,
        Some(_) => Some(format!("{id}: this router has no way called \"{}\" for it.", clean(way))),
        None => Some(format!("{id}: that job is not built on this router, so it has no settings to restore.")),
    }
}
