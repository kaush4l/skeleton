//! Restored settings: what a backup would change, job by job, and the
//! proposals a restore leaves for each job's own plan.
//!
//! In plain words: putting a backup back never changes a setting by
//! itself. First this page shows, for every job, what the backup holds next
//! to what is kept now ("Channel: 149 in use, 36 in the backup"), with every
//! secret shown as "(hidden)". Restoring then leaves the backup's settings
//! of each job that differs in a waiting room, one file per job. From there
//! each job goes the usual road: you check its plan, apply it, and keep it,
//! one job at a time, exactly as if you had typed the values yourself.
//! Nothing in the waiting room is ever used by itself: not by the job, and
//! not when the router starts again.
//!
//! Expert terms: a staged configuration import. The waiting room is
//! `/etc/wick/restored/<job id>.json` ([`super::RESTORED_FOLDER`]); `wickd
//! apply-kept` puts back at boot only `/etc/wick/<job id>.json`, the
//! settings an owner kept (docs/architecture.md A29), so a restore nobody
//! reviewed can never be applied at the next boot (judging round 2,
//! WB2-03). The comparison is a structural difference of the two JSON
//! documents, path by path (`settings.peers.0.name`); a path is secret by
//! the same rule that leaves secrets out of plain copies
//! ([`super::is_secret`]), and a secret's value is never put in a
//! [`Difference`].
//!
//! What is read: nothing of its own. The job's look reads the kept files
//! and the waiting room; this file compares them, and loads each one into
//! a fresh copy of its job ([`Known::fresh`]) to check it is settings that
//! job can use and to fill that job's form with the restored values.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

use serde_json::Value;
use wick_core::plan::HIDDEN;
use wick_core::{Choice, Field};

use super::archive::is_secret;
use super::{clean, Known};

/// The most characters of one value the page shows.
const VALUE_SHOWN_MOST: usize = 80;

/// The parts of a settings file that hold choices (`way` is the way's id).
const PARTS: [&str; 3] = ["way", "settings", "way_settings"];

/// The key of the "Way" field every job with two ways has on its form.
const WAY_FIELD: &str = "way";

/// One place where the backup and the kept settings differ.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Difference {
    /// Where it is in the settings file: `settings.channel`.
    pub at: String,
    /// The value kept now, as a person reads it; "(hidden)" for a secret,
    /// "(not set)" when there is none.
    pub kept: String,
    /// The value in the backup, shown the same way.
    pub restored: String,
    /// A secret: both values are shown as "(hidden)".
    pub secret: bool,
}

/// One job's settings in a backup, compared with what is kept now.
#[derive(Debug, Default)]
pub struct Comparison {
    pub differences: Vec<Difference>,
    /// The job's own form fields that differ, holding the restored values:
    /// the form the page offers, which goes through that job's own plan.
    /// A secret field is empty (forms never show a secret): typing it
    /// restores it, leaving it empty keeps the one in use.
    pub form: Vec<Field>,
    /// Why these settings cannot be planned on this router (another way
    /// that does not hand over). Empty: they can.
    pub problems: Vec<String>,
}

impl Comparison {
    /// The backup holds the same settings as are kept now.
    pub fn same(&self) -> bool {
        self.differences.is_empty()
    }

    /// There is something a plan on the job's page can change.
    pub fn plannable(&self) -> bool {
        self.problems.is_empty() && !self.same()
    }
}

/// Compare one job's settings in a backup with the settings kept now.
/// `Err` when the backup's settings are not settings this job can use
/// (they would be refused by the job itself).
pub(crate) fn compare(id: &str, kept: Option<&Value>, restored: &Value, known: &Known) -> Result<Comparison, String> {
    let restored_job = known.loaded(id, restored)?;
    let kept_job = kept.and_then(|kept| known.loaded(id, kept).ok());
    let secret_keys = known.secret_keys(id);
    let differences = differences(kept, restored, secret_keys);
    let mut comparison = Comparison { differences, ..Comparison::default() };
    let way = |file: Option<&Value>| file.and_then(|f| f.get("way")).and_then(Value::as_str).map(clean);
    let mut handover = None;
    if let (Some(now), Some(then)) = (way(kept), way(Some(restored))) {
        if now != then {
            match known.handover(id, &now, &then) {
                // The job's own form gets the way choice: its plan is the
                // handover the job's page would plan (A67), or the job's
                // refusal if this router cannot run that way.
                Some([from, to]) => handover = Some((from, to)),
                None => comparison.problems.push(format!(
                    "The backup's settings are for the way \"{then}\", and this router does this job the \"{now}\" way. These two ways do not hand the job to each other, so they cannot be planned here."
                )),
            }
        }
    }
    if !comparison.plannable() {
        return Ok(comparison);
    }
    let kept_values: BTreeMap<String, String> =
        kept_job.map(|job| job.fields().into_iter().map(|f| (f.key, f.value)).collect()).unwrap_or_default();
    let fields = restored_job.fields();
    let secret_differs = |key: &str| comparison.differences.iter().any(|d| d.secret && last_key(&d.at) == Some(key));
    comparison.form = fields
        .iter()
        .filter(|f| f.key != WAY_FIELD)
        .filter(|f| if f.is_secret() { secret_differs(&f.key) } else { kept_values.get(&f.key) != Some(&f.value) })
        .cloned()
        .collect();
    if let Some((from, to)) = handover {
        let options = [from, to].into_iter().map(|(id, title)| Choice::new(id, title)).collect();
        comparison.form.insert(0, crate::concept::way_choice_field(options, to.0));
    }
    Ok(comparison)
}

/// Every place where two settings files differ, in path order. Secrets
/// are compared but never shown.
pub fn differences(kept: Option<&Value>, restored: &Value, secret_keys: &[String]) -> Vec<Difference> {
    let before = leaves(kept, secret_keys);
    let after = leaves(Some(restored), secret_keys);
    let places: BTreeSet<&String> = before.keys().chain(after.keys()).collect();
    places
        .into_iter()
        .filter_map(|at| {
            let (old, new) = (before.get(at), after.get(at));
            if old.map(|l| &l.json) == new.map(|l| &l.json) {
                return None;
            }
            let secret = old.is_some_and(|l| l.secret) || new.is_some_and(|l| l.secret);
            Some(Difference { at: at.clone(), kept: shown(old, secret), restored: shown(new, secret), secret })
        })
        .collect()
}

/// The texts to hide when a settings file is shown in a plan: every secret
/// value, as it reads and as JSON writes it (a `"` inside a password is
/// written `\"`), so neither form can appear on the plan page.
pub fn secret_texts(file: &Value, secret_keys: &[String]) -> Hidden {
    let mut texts: Vec<String> = Vec::new();
    for leaf in leaves(Some(file), secret_keys).into_values().filter(|l| l.secret) {
        for text in [leaf.text, leaf.json] {
            if !text.is_empty() && !texts.contains(&text) {
                texts.push(text);
            }
        }
    }
    Hidden(texts)
}

/// Secret texts, which `{:?}` never shows.
#[derive(Clone, Default, PartialEq, Eq)]
pub struct Hidden(pub Vec<String>);

impl fmt::Debug for Hidden {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Hidden({} texts)", self.0.len())
    }
}

/// One value of a settings file, at the end of a path.
struct Leaf {
    /// As a person reads it: a text without its quotes, anything else as
    /// JSON writes it.
    text: String,
    /// As JSON writes it (a text with its escapes, without its quotes).
    json: String,
    secret: bool,
}

/// Every value of a settings file by its path (`settings.peers.0.name`).
/// An empty list or object is one value, so a list emptied in the backup is
/// a difference too.
fn leaves(file: Option<&Value>, secret_keys: &[String]) -> BTreeMap<String, Leaf> {
    let mut found = BTreeMap::new();
    if let Some(Value::Object(parts)) = file {
        for part in PARTS {
            if let Some(value) = parts.get(part) {
                walk(value, part.to_string(), false, secret_keys, &mut found);
            }
        }
    }
    found
}

fn walk(value: &Value, at: String, secret: bool, secret_keys: &[String], found: &mut BTreeMap<String, Leaf>) {
    match value {
        Value::Object(map) if !map.is_empty() => {
            for (key, inner) in map {
                let inside_secret = secret || is_secret(key, inner, secret_keys);
                walk(inner, format!("{at}.{key}"), inside_secret, secret_keys, found);
            }
        }
        Value::Array(list) if !list.is_empty() => {
            for (index, inner) in list.iter().enumerate() {
                walk(inner, format!("{at}.{index}"), secret, secret_keys, found);
            }
        }
        Value::String(text) => {
            let quoted = serde_json::to_string(text).unwrap_or_default();
            let json = quoted.get(1..quoted.len().saturating_sub(1)).unwrap_or_default().to_string();
            found.insert(at, Leaf { text: text.clone(), json, secret });
        }
        other => {
            let json = other.to_string();
            found.insert(at, Leaf { text: json.clone(), json, secret });
        }
    }
}

/// A value as the page shows it.
fn shown(leaf: Option<&Leaf>, secret: bool) -> String {
    match leaf {
        None => "(not set)".to_string(),
        Some(_) if secret => HIDDEN.to_string(),
        Some(leaf) if leaf.text.is_empty() => "(empty)".to_string(),
        Some(leaf) => {
            let text: String = leaf.text.chars().filter(|c| !c.is_control()).take(VALUE_SHOWN_MOST).collect();
            if leaf.text.chars().count() > VALUE_SHOWN_MOST {
                format!("{text}…")
            } else {
                text
            }
        }
    }
}

/// The last key of a path that names a key (`settings.peers.0.psk` gives
/// `psk`).
fn last_key(at: &str) -> Option<&str> {
    at.rsplit('.').find(|step| step.parse::<usize>().is_err())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn wifi(channel: i64, password: &str) -> Value {
        json!({ "way": "hostapd", "settings": { "name": "Wick", "password": password, "channel": channel } })
    }

    fn keys() -> Vec<String> {
        vec!["password".to_string()]
    }

    #[test]
    fn a_changed_value_shows_what_is_kept_and_what_the_backup_holds() {
        let found = differences(Some(&wifi(149, "example-passphrase")), &wifi(36, "example-passphrase"), &keys());
        assert_eq!(found, [Difference { at: "settings.channel".into(), kept: "149".into(), restored: "36".into(), secret: false }]);
    }

    #[test]
    fn a_changed_secret_is_a_difference_but_its_values_are_hidden() {
        let found = differences(Some(&wifi(149, "old-passphrase")), &wifi(149, "new-passphrase"), &keys());
        assert_eq!(found.len(), 1);
        assert!(found[0].secret && found[0].kept == HIDDEN && found[0].restored == HIDDEN);
        let debug = format!("{found:?}");
        assert!(!debug.contains("old-passphrase") && !debug.contains("new-passphrase"), "no secret value is in the difference");
    }

    #[test]
    fn a_secret_named_like_a_secret_is_hidden_at_any_depth() {
        let kept = json!({ "way": "w", "settings": { "peers": [{ "name": "a", "private_key": "k1" }] } });
        let restored = json!({ "way": "w", "settings": { "peers": [{ "name": "b", "private_key": "k2" }] } });
        let found = differences(Some(&kept), &restored, &[]);
        let shown: Vec<(&str, &str)> = found.iter().map(|d| (d.at.as_str(), d.restored.as_str())).collect();
        assert_eq!(shown, [("settings.peers.0.name", "b"), ("settings.peers.0.private_key", HIDDEN)]);
    }

    #[test]
    fn settings_a_job_did_not_have_read_as_not_set() {
        let found = differences(None, &json!({ "way": "w", "settings": { "on": true } }), &[]);
        assert_eq!(found[0].kept, "(not set)");
        assert_eq!(found.iter().map(|d| d.at.as_str()).collect::<Vec<_>>(), ["settings.on", "way"]);
    }

    #[test]
    fn the_texts_to_hide_include_a_secret_as_json_writes_it() {
        let file = json!({ "way": "w", "settings": { "password": "a\"b\\c", "name": "Wick" } });
        let hidden = secret_texts(&file, &keys());
        assert_eq!(hidden.0, ["a\"b\\c", "a\\\"b\\\\c"]);
        assert_eq!(format!("{hidden:?}"), "Hidden(2 texts)");
    }

    /// A job's default settings file, as a fresh copy of it writes it.
    fn fresh(concept: crate::concept::Concept) -> Value {
        serde_json::from_str(&concept.settings()).unwrap_or_default()
    }

    #[test]
    fn restored_settings_for_a_way_the_job_hands_over_to_offer_the_handover_on_the_jobs_form() {
        let known = super::super::Known::now();
        let kept = fresh(crate::jobs::address_pool::concept());
        assert_eq!(kept["way"], "nm-shared");
        let mut restored = kept.clone();
        restored["way"] = json!("dnsmasq");
        restored["settings"]["first"] = json!("10.77.0.100");
        restored["settings"]["last"] = json!("10.77.0.200");
        let comparison = compare("address-pool", Some(&kept), &restored, &known).unwrap_or_else(|e| panic!("{e}"));
        assert!(comparison.plannable(), "{:?}", comparison.problems);
        let way = comparison.form.first().map(|f| (f.key.as_str(), f.value.as_str(), f.level));
        assert_eq!(way, Some(("way", "dnsmasq", wick_core::Level::Advanced)), "the way choice comes first, set to the backup's way");
        assert!(comparison.form.iter().any(|f| f.key == "first" && f.value == "10.77.0.100"));
    }

    #[test]
    fn restored_settings_for_a_way_that_does_not_hand_over_still_say_why_they_cannot_be_planned() {
        let known = super::super::Known::now();
        let kept = fresh(crate::jobs::wireless_network::concept());
        let mut restored = kept.clone();
        restored["way"] = json!("nm-hotspot");
        let comparison = compare("wireless-network", Some(&kept), &restored, &known).unwrap_or_else(|e| panic!("{e}"));
        assert!(!comparison.plannable() && comparison.form.is_empty());
        assert!(comparison.problems.iter().any(|p| p.contains("do not hand the job to each other")), "{:?}", comparison.problems);
    }

    #[test]
    fn the_last_key_of_a_path_skips_list_places() {
        assert_eq!(last_key("settings.peers.0"), Some("peers"));
        assert_eq!(last_key("settings.password"), Some("password"));
    }
}
