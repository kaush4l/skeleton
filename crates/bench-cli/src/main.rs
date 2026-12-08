//! The `wick-bench` command line: `wick-bench check <build-dir> [--dump]`.

mod load;
mod print;

use std::io::Write;
use std::path::Path;
use std::process::ExitCode;

use bench_core::check::{Severity, check};

const USAGE: &str = "usage: wick-bench check <build-dir> [--dump]";

// Java: `ExitCode` is the value main returns instead of calling System.exit.
fn main() -> ExitCode {
  // `args_os` does not panic on non-UTF-8 text; `to_str` gives None for such an argument.
  let args: Vec<Option<String>> = std::env::args_os().skip(1).map(|a| a.to_str().map(String::from)).collect();
  // `let ... else`: take the value or run the else block, which must return.
  let Some((dir, dump)) = parse_args(&args) else {
    eprintln!("{USAGE}");
    return ExitCode::from(2);
  };
  match run_check(Path::new(dir), dump) {
    Ok(code) => ExitCode::from(code),
    Err(message) => {
      eprintln!("{message}");
      ExitCode::from(2)
    }
  }
}

/// `check <dir>` or `check <dir> --dump`; anything else is None.
fn parse_args(args: &[Option<String>]) -> Option<(&str, bool)> {
  // Every argument must be valid text; `collect` into Option gives None if any is not.
  let words: Option<Vec<&str>> = args.iter().map(|a| a.as_deref()).collect();
  // A slice pattern: `[a, b]` matches a list of exactly two items (Java has no equivalent).
  match words?.as_slice() {
    ["check", dir] => Some((*dir, false)),
    ["check", dir, "--dump"] => Some((*dir, true)),
    _ => None,
  }
}

/// Prints the report and returns the exit code: 0 clean, 1 problems.
fn run_check(dir: &Path, dump: bool) -> Result<u8, String> {
  // `map_err(|e| e.to_string())`: a closure (Java lambda) turning any error into plain text.
  let bench = load::load_bench(dir).map_err(|e| e.to_string())?;
  let report = check(&bench);
  let code = if report.count(Severity::Problem) > 0 { 1 } else { 0 };
  let mut text = print::render(&report);
  if dump {
    // `json!` builds a JSON value from literal-looking syntax (Java: a Map built inline).
    let both = serde_json::json!({ "bench": bench, "report": report });
    let json = serde_json::to_string_pretty(&both).map_err(|e| e.to_string())?;
    text.push_str(&format!("\n{json}\n"));
  }
  // A closed stdout (`| head`) is not an error: the reader has what it wanted, so keep our exit code.
  let _ = std::io::stdout().lock().write_all(text.as_bytes());
  Ok(code)
}
