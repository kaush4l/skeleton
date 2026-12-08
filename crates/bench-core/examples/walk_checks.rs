//! Worked example: the `one-port` build run through each check, then the report counts.
//! Run: cargo run --offline -p bench-core --example walk_checks

use bench_core::bench::{Bench, resolve};
use bench_core::build::parse_build;
use bench_core::check::{Finding, Severity, check, connections, power};
use bench_core::library::Library;
use bench_core::part::parse_part;

// `include_str!` is a macro that pastes a file's text into the program when it is compiled (Java: a resource baked in);
// the core still does no I/O at run time, and these are the real files, not copies.

const VENTUNO: &str = include_str!("../../../parts/ventuno-q/part.toml");

const ANKER: &str = include_str!("../../../parts/anker-a1340/part.toml");

const SCREEN: &str = include_str!("../../../parts/espresso-touch-15/part.toml");

const HUB: &str = include_str!("../../../parts/usb-hub-c/part.toml");

const CABLE: &str = include_str!("../../../parts/usb-c-cable-3a/part.toml");

const BUILD: &str = include_str!("../../../examples/one-port/build.toml");

fn show(name: &str, findings: &[Finding]) {
  println!("\n== {name} ==");
  if findings.is_empty() {
    println!("(none)");
  }
  for finding in findings {
    println!("[{}] {}", finding.severity.name(), finding.message);
    for e in &finding.evidence {
      println!("    {} — {}, source {}", e.what, e.fidelity.name(), e.source);
      if let Some(note) = &e.note {
        println!("      note: {note}");
      }
    }
  }
}

fn main() {
  // `map(|t| ...)` is a closure (Java lambda); `expect` panics with this message on Err.
  let texts = [VENTUNO, ANKER, SCREEN, HUB, CABLE];
  let parts = texts.iter().map(|t| parse_part(t).expect("part file")).collect();
  let library = Library::new(parts).expect("library");
  let bench: Bench = resolve(&parse_build(BUILD).expect("build file"), &library).expect("resolve");

  println!("== joins ==");
  for (i, join) in bench.joins.iter().enumerate() {
    println!("join {i}: {} — {} via {}", bench.label(join.a), bench.label(join.b), join.link.id);
  }

  // Keep this list in step with `check()` in check/mod.rs: same checks, same order.
  show("pin-kind", &connections::pin_kind_fit(&bench));
  show("plug-fit", &connections::plug_fit(&bench));
  show("socket-taken", &connections::socket_taken(&bench));
  show("usb-c-shared-roles", &connections::usb_c_roles(&bench));
  show("level-mismatch", &connections::level_mismatch(&bench));
  show("pd-contract", &power::pd_contract(&bench));

  let report = check(&bench);
  println!(
    "\n== report ==\n{}, {}, {}",
    counted(report.count(Severity::Problem), "problem"),
    counted(report.count(Severity::Warning), "warning"),
    counted(report.count(Severity::Note), "note")
  );
}

// `1 problem`, `2 problems`: the word is plural unless the count is exactly 1.
fn counted(n: usize, word: &str) -> String {
  if n == 1 { format!("{n} {word}") } else { format!("{n} {word}s") }
}
