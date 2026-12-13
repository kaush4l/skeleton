//! Parameters: every number that tunes behaviour, named and explained.
//!
//! Logic in this project has no magic numbers. "Wait for Keep this long",
//! "call a signal weak below -70 dBm", "lend an address for an hour": each of
//! these is a [`Parameter`] with a name, a plain explanation, a unit, a
//! default and the range it may take. The code reads the parameter; the page
//! shows it (under "Advanced details"); the owner changes it through the same
//! check -> plan -> apply flow as any other setting.
//!
//! A job declares its parameters in its [`crate::About`] and keeps the
//! chosen values in its settings as a [`Tuning`]: only the values the owner
//! changed are stored, everything else is the default.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::field::Changes;
use crate::field::{range_words, Field, FieldKind, Level};
use crate::plan::Problem;

/// A number that tunes behaviour.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub struct Parameter {
    /// The name in settings files and forms: `weak_signal_dbm`.
    pub key: &'static str,
    /// The plain name: "Weak signal below".
    pub label: &'static str,
    /// What it changes, in a sentence.
    pub help: &'static str,
    /// "seconds", "dBm", "devices".
    pub unit: &'static str,
    pub default: i64,
    pub min: i64,
    pub max: i64,
}

impl Parameter {
    pub fn allows(&self, value: i64) -> bool {
        value >= self.min && value <= self.max
    }

    /// The form field for this parameter, showing its unit and default.
    pub fn field(&self, current: i64, level: Level) -> Field {
        let kind = FieldKind::Number { min: self.min, max: self.max, unit: self.unit.to_string() };
        let expert = format!("parameter {} ({}, default {})", self.key, range_words(self.min, self.max, self.unit), self.default);
        let mut field = Field::new(self.key, self.label, &expert, self.help, kind, current.to_string());
        field.level = level;
        field.default = Some(self.default.to_string());
        field
    }
}

/// The values chosen for a job's parameters. Only values that differ
/// from the default need to be stored; a missing one means "the default".
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Tuning {
    values: BTreeMap<String, i64>,
}

impl Tuning {
    /// The value in use: the chosen one, or the default.
    pub fn get(&self, parameter: &Parameter) -> i64 {
        self.values.get(parameter.key).copied().unwrap_or(parameter.default)
    }

    /// Nothing was chosen: every parameter is at its default.
    pub fn is_empty(&self) -> bool {
        self.values.is_empty()
    }

    /// The keys of the values chosen, in order (for a message that says
    /// which values a file keeps where they no longer belong).
    pub fn keys(&self) -> Vec<&str> {
        self.values.keys().map(String::as_str).collect()
    }

    /// One advanced field per parameter, showing the value in use.
    pub fn fields(&self, parameters: &[Parameter]) -> Vec<Field> {
        parameters.iter().map(|p| p.field(self.get(p), Level::Advanced)).collect()
    }

    /// Choose a value. Returns false (and changes nothing) when the value is
    /// outside the parameter's range. Choosing the default stores nothing.
    pub fn set(&mut self, parameter: &Parameter, value: i64) -> bool {
        if !parameter.allows(value) {
            return false;
        }
        if value == parameter.default {
            self.values.remove(parameter.key);
        } else {
            self.values.insert(parameter.key.to_string(), value);
        }
        true
    }

    /// Take any parameter values out of the changes.
    pub fn apply(&mut self, changes: &Changes, parameters: &[Parameter]) {
        for parameter in parameters {
            if let Some(value) = changes.get(parameter.key).and_then(|v| v.parse::<i64>().ok()) {
                self.set(parameter, value);
            }
        }
    }

    /// Every stored value must belong to a declared parameter and be in its
    /// range. Used when settings are loaded from a file someone may have
    /// edited by hand: a bad value is refused, never quietly replaced.
    pub fn check(&self, parameters: &[Parameter]) -> Vec<Problem> {
        let mut problems = Vec::new();
        for (key, value) in &self.values {
            match parameters.iter().find(|p| p.key == key) {
                None => problems.push(Problem::general(format!("There is no parameter called \"{key}\" here."))),
                Some(p) if !p.allows(*value) => {
                    problems.push(Problem::about(key, format!("{} must be {}; it is {value}.", p.label, range_words(p.min, p.max, p.unit))))
                }
                Some(_) => {}
            }
        }
        problems
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const WEAK: Parameter = Parameter {
        key: "weak_signal_dbm",
        label: "Weak signal below",
        help: "Signals below this are called weak.",
        unit: "dBm",
        default: -70,
        min: -100,
        max: 0,
    };

    #[test]
    fn a_parameter_nobody_changed_is_its_default() {
        assert_eq!(Tuning::default().get(&WEAK), -70);
    }

    #[test]
    fn its_field_shows_unit_range_and_default() {
        let field = WEAK.field(-70, Level::Advanced);
        assert_eq!(field.default.as_deref(), Some("-70"));
        assert_eq!(field.level, Level::Advanced);
        assert!(matches!(field.kind, FieldKind::Number { min: -100, max: 0, ref unit } if unit == "dBm"));
    }

    #[test]
    fn a_value_outside_its_range_is_a_problem_not_a_silent_default() {
        let tuning = Tuning { values: BTreeMap::from([("weak_signal_dbm".to_string(), 20)]) };
        let problems = tuning.check(&[WEAK]);
        assert_eq!(problems.len(), 1);
        assert!(problems[0].says.contains("must be from -100 to 0 dBm; it is 20"), "{}", problems[0].says);
    }

    #[test]
    fn a_unit_that_names_the_number_comes_before_its_range() {
        let port = Parameter { key: "tunnel_port", label: "Tunnel port", help: "", unit: "UDP port", default: 41641, min: 0, max: 65535 };
        assert_eq!(port.field(41641, Level::Advanced).expert, "parameter tunnel_port (a UDP port from 0 to 65535, default 41641)");
    }

    #[test]
    fn setting_a_parameter_back_to_its_default_stores_nothing() {
        let fields = vec![WEAK.field(-70, Level::Advanced)];
        let typed = |v: &str| vec![("weak_signal_dbm".to_string(), v.to_string())];
        let mut tuning = Tuning::default();
        tuning.apply(&Changes::check(&typed("-75"), &fields).unwrap_or_default(), &[WEAK]);
        assert_eq!(tuning.get(&WEAK), -75);
        tuning.apply(&Changes::check(&typed("-70"), &fields).unwrap_or_default(), &[WEAK]);
        assert_eq!(tuning, Tuning::default());
    }
}
