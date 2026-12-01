//! "What changes" without a secret: the form a plan leads to, one row per
//! secret setting it changes (the value hidden), every secret value of a
//! job's settings files, and the row that says why a line shows
//! "(hidden)" (UI-9, K-11; round-3 judging WB3-03). Nothing here is shown
//! as it is: the lifecycle uses it to hide.

use wick_core::screen::Changed;
use wick_core::{Field, Proposal};
use wick_router::{registry, Concept};

/// The row of "What changes" that says why a file's line shows "(hidden)"
/// (K-11): what is hidden, and that it is never shown.
pub(super) const HIDDEN_WHY: (&str, &str, &str) = (
    "Why a line says (hidden)",
    "a secret, or an old value in a file that holds a secret (a dropped line might have been one)",
    "never shown: not here, not in the steps, not in the journal",
);

/// The form a job would show once these settings (a plan's settings file)
/// were kept: a fresh copy of the job, loaded with them. Only for showing
/// what changes; nothing is saved.
pub(super) fn fields_after(job: &str, settings: &str) -> Option<Vec<Field>> {
    let mut fresh = registry::one(job)?;
    fresh.load(settings).ok()?;
    Some(fresh.fields())
}

/// One row per secret field whose value differs between two settings
/// files, the value hidden: "(hidden)" to "changed (hidden)", or "(none)"
/// on the side where it is empty.
pub(super) fn secrets_changed(before: &str, after: &str, fields: &[Field]) -> Vec<Changed> {
    let parse = |text: &str| serde_json::from_str::<serde_json::Value>(text).unwrap_or_default();
    let (before, after) = (parse(before), parse(after));
    let shown = |values: &[String], set: &str| if values.iter().all(String::is_empty) { "(none)".to_string() } else { set.to_string() };
    let mut rows = Vec::new();
    for field in fields.iter().filter(|f| f.is_secret()) {
        let (mut old, mut new) = (Vec::new(), Vec::new());
        values_under(&before, &field.key, false, &mut old);
        values_under(&after, &field.key, false, &mut new);
        if old != new {
            rows.push(Changed { label: field.label.clone(), before: shown(&old, "(hidden)"), after: shown(&new, "changed (hidden)") });
        }
    }
    rows
}

/// Every text under `key`, at any depth of a settings file's JSON.
fn values_under(json: &serde_json::Value, key: &str, under: bool, found: &mut Vec<String>) {
    match json {
        serde_json::Value::String(text) if under => found.push(text.clone()),
        serde_json::Value::Array(items) => items.iter().for_each(|i| values_under(i, key, under, found)),
        serde_json::Value::Object(map) => map.iter().for_each(|(k, v)| values_under(v, key, under || k == key, found)),
        _ => {}
    }
}

/// The job's secret values in its settings file before this plan (the
/// concept's) and after it (the proposal's): every text value under a key
/// that is one of the job's secret fields (`FieldKind::Secret`) or is named
/// like a secret (`wpa_passphrase`, `psk`, `token`, `radius_secret`). Read
/// from the settings files' JSON, never shown.
pub(super) fn secret_values(concept: &Concept, proposal: &Proposal) -> Vec<String> {
    let secret_fields: Vec<String> = concept.fields().into_iter().filter(Field::is_secret).map(|f| f.key).collect();
    let mut found = Vec::new();
    for text in [concept.settings(), proposal.settings().to_string()] {
        if let Ok(json) = serde_json::from_str::<serde_json::Value>(&text) {
            collect_secrets(&json, false, &secret_fields, &mut found);
        }
    }
    found.retain(|s| !s.is_empty());
    found.sort();
    found.dedup();
    found
}

/// Walk a settings file's JSON: every text under a secret key (at any
/// depth) is a secret.
fn collect_secrets(json: &serde_json::Value, under_a_secret: bool, secret_fields: &[String], found: &mut Vec<String>) {
    match json {
        serde_json::Value::String(text) if under_a_secret => found.push(text.clone()),
        serde_json::Value::Array(items) => items.iter().for_each(|i| collect_secrets(i, under_a_secret, secret_fields, found)),
        serde_json::Value::Object(map) => {
            for (key, value) in map {
                let secret = under_a_secret || secret_fields.contains(key) || wick_core::plan::is_secret_setting(key);
                collect_secrets(value, secret, secret_fields, found);
            }
        }
        _ => {}
    }
}
