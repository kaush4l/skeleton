//! Every number's range reads the way a person would say it (black-box L6).
//!
//! A whole-number field has a range and a unit. Some units are said after
//! the number ("from 1 to 60 seconds", "-70 dBm", "50 % of usual"); others
//! are the name of what the number is ("priority", "UDP port", "table
//! number"), and glued after the number they read wrong: "from 1 to 32765
//! priority". This test goes over every declared field of every job, with
//! every one of its ways in use, and reads the two sentences a range is
//! said in: the problem when a value is out of range, and a parameter's
//! expert note. A name must come before its range ("a priority from 1 to
//! 32765"), never after it.

use serde_json::Value;
use wick_core::{Field, FieldKind};
use wick_router::registry;

/// Words that end the part of a unit that names what is counted: in
/// "lines per minute" the count is of "lines".
const COUNTED_ENDS_AT: &[&str] = &[" per ", " of ", " in ", " to ", " outside ", " written ", " ("];

/// Is `unit` said after a number? It is when the word that names what is
/// counted is a word for many ("seconds", "lines", "ms") or a symbol
/// ("dBm", "KiB", "%", "°C"). A single thing ("priority", "port", "id")
/// names the number itself.
fn said_after_a_number(unit: &str) -> bool {
    let counted = COUNTED_ENDS_AT.iter().filter_map(|end| unit.find(end)).min().map_or(unit, |at| &unit[..at]);
    let word = counted.rsplit(' ').next().unwrap_or(counted);
    let many = word.ends_with('s') && !word.ends_with("ss");
    let symbol = word.chars().any(|c| !c.is_ascii_lowercase());
    many || symbol
}

/// Every field of every job, as each of its ways draws the form.
fn every_field() -> Vec<(String, Field)> {
    let mut found = Vec::new();
    for concept in registry::built() {
        let job = concept.about().id;
        for way in concept.ways() {
            let Some(mut copy) = registry::built().into_iter().find(|c| c.about().id == job) else { continue };
            let Ok(mut file) = serde_json::from_str::<Value>(&copy.settings()) else { continue };
            if let Some(object) = file.as_object_mut() {
                object.insert("way".into(), Value::String(way.about.id.to_string()));
                object.remove("way_settings");
            }
            if copy.load(&file.to_string()).is_err() {
                continue;
            }
            found.extend(copy.fields().into_iter().map(|f| (format!("{job} ({})", way.about.id), f)));
        }
        found.extend(concept.fields().into_iter().map(|f| (job.to_string(), f)));
    }
    found
}

#[test]
fn every_range_names_its_unit_where_a_person_would_say_it() {
    let mut glued = Vec::new();
    let mut ranges = 0;
    for (place, field) in every_field() {
        let FieldKind::Number { min, max, unit } = &field.kind else { continue };
        if unit.is_empty() {
            continue;
        }
        ranges += 1;
        let out_of_range = if *max < i64::MAX { (max + 1).to_string() } else { "x".to_string() };
        let problem = field.accept(&out_of_range).err().map(|p| p.says).unwrap_or_default();
        for said in [problem, field.expert.clone()] {
            let after = said.contains(&format!("{max} {unit}"));
            let before = said.contains(&format!("{unit} from {min} to {max}"));
            if (after && !said_after_a_number(unit)) || (before && said_after_a_number(unit)) {
                glued.push(format!("{place}, {}: \"{said}\"", field.key));
            }
        }
    }
    assert!(ranges > 100, "every job's numbers were read; found only {ranges}");
    glued.dedup();
    assert!(glued.is_empty(), "these ranges put their unit where a person would not say it:\n{}", glued.join("\n"));
}

#[test]
fn the_rule_reads_the_units_in_use_rightly() {
    for unit in ["seconds", "dBm", "KiB", "% of usual", "°C", "kbit/s", "lines per minute", "time units (1.024 ms)", "VLAN ports"] {
        assert!(said_after_a_number(unit), "{unit} is said after a number");
    }
    for unit in ["priority", "UDP port", "table number", "VLAN id", "metric", "prefix length", "address"] {
        assert!(!said_after_a_number(unit), "{unit} names the number");
    }
}
