//! Turns a report into the text the command prints.

use bench_core::check::{Evidence, Finding, Report, Severity};

pub fn render(report: &Report) -> String {
  let mut out = String::new();
  for finding in &report.findings {
    out.push_str(&render_finding(finding));
  }
  out.push_str(&summary(report));
  out
}

fn render_finding(finding: &Finding) -> String {
  let severity = finding.severity.name().to_uppercase();
  let mut block = format!("{} {}/{}: {}\n", severity, finding.family.name(), finding.check, finding.message);
  for evidence in &finding.evidence {
    block.push_str(&render_evidence(evidence));
    block.push('\n');
  }
  block
}

fn render_evidence(evidence: &Evidence) -> String {
  let mut line = format!("    {} — {}, {}", evidence.what, evidence.fidelity.name(), evidence.source);
  // `if let`: run the body only when the Option holds a value (Java: `if (x != null)`).
  if let Some(url) = &evidence.url {
    line.push(' ');
    line.push_str(url);
  }
  if let Some(note) = &evidence.note {
    line.push_str(" — ");
    line.push_str(note);
  }
  line
}

fn summary(report: &Report) -> String {
  let problems = report.count(Severity::Problem);
  let warnings = report.count(Severity::Warning);
  let notes = report.count(Severity::Note);
  format!("{}, {}, {}\n", counted(problems, "problem"), counted(warnings, "warning"), counted(notes, "note"))
}

fn counted(n: usize, word: &str) -> String {
  if n == 1 { format!("{n} {word}") } else { format!("{n} {word}s") }
}

#[cfg(test)]
mod tests {
  use super::*;
  use bench_core::check::Family;

  #[test]
  fn render_singular_plural() {
    let finding = Finding {
      severity: Severity::Problem,
      family: Family::Power,
      check: "pd-contract".to_string(),
      message: "no contract".to_string(),
      evidence: Vec::new(),
    };
    let text = render(&Report { findings: vec![finding] });
    assert_eq!(text, "PROBLEM power/pd-contract: no contract\n1 problem, 0 warnings, 0 notes\n");
  }
}
