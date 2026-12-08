//! The checks: each one reads the bench and returns findings; `check` runs them all.

pub mod connections;
pub mod power;

use serde::Serialize;

use crate::bench::{Bench, PinAt};
use crate::source::{Fidelity, Picked};

// `rename_all = "kebab-case"`: `Problem` is written "problem" in the JSON report.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Severity {
  Problem,
  Warning,
  Note,
}

impl Severity {
  pub fn name(self) -> &'static str {
    match self {
      Severity::Problem => "problem",
      Severity::Warning => "warning",
      Severity::Note => "note",
    }
  }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Family {
  Connections,
  Power,
  Wire,
  Circuits,
}

impl Family {
  pub fn name(self) -> &'static str {
    match self {
      Family::Connections => "connections",
      Family::Power => "power",
      Family::Wire => "wire",
      Family::Circuits => "circuits",
    }
  }
}

/// One number a finding rests on: what it is, how well it is known, and where it came from.
#[derive(Debug, Clone, Serialize)]
pub struct Evidence {
  pub what: String,
  pub fidelity: Fidelity,
  pub source: String,
  pub url: Option<String>,
  pub note: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Finding {
  pub severity: Severity,
  pub family: Family,
  pub check: String,
  pub message: String,
  pub evidence: Vec<Evidence>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Report {
  pub findings: Vec<Finding>,
}

impl Report {
  pub fn count(&self, s: Severity) -> usize {
    // `filter(|f| ...)` is a closure (Java lambda) keeping the findings of this severity; `count` ends the stream.
    self.findings.iter().filter(|f| f.severity == s).count()
  }
}

/// Runs every check in the order of the design drawing and gathers the findings.
pub fn check(bench: &Bench) -> Report {
  let mut findings = Vec::new();
  findings.extend(connections::pin_kind_fit(bench));
  findings.extend(connections::plug_fit(bench));
  findings.extend(connections::socket_taken(bench));
  findings.extend(connections::usb_c_roles(bench));
  findings.extend(connections::level_mismatch(bench));
  findings.extend(power::pd_contract(bench));
  Report { findings }
}

/// The evidence line for one picked claim on the pin at `at`.
pub fn evidence_for<T>(bench: &Bench, at: PinAt, what: String, picked: &Picked<T>) -> Evidence {
  // `and_then`: run the closure only when the Option holds a value, and flatten the result.
  let url = bench.part_at(at).source(picked.source).and_then(|source| source.url.clone());
  Evidence { what, fidelity: picked.fidelity, source: picked.source.to_string(), url, note: note_with_disagreement(picked) }
}

// The claim's own note, with "other sources disagree: ..." appended when other sources differ.
fn note_with_disagreement<T>(picked: &Picked<T>) -> Option<String> {
  // `map(str::to_string)` passes a method as the function (Java: `String::valueOf`).
  let own = picked.note.map(str::to_string);
  if picked.disagree.is_empty() {
    return own;
  }
  let disagree = format!("other sources disagree: {}", picked.disagree.join(", "));
  match own {
    Some(note) => Some(format!("{note}; {disagree}")),
    None => Some(disagree),
  }
}

impl Finding {
  pub(crate) fn new(severity: Severity, family: Family, check: &str, message: String, evidence: Vec<Evidence>) -> Finding {
    Finding { severity, family, check: check.to_string(), message, evidence }
  }
}
