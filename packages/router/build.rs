//! Writes down which commit this program was built from, so `wickd
//! --version`, the System page and MCP's `serverInfo` can say it (round 2
//! board finding BD-07).
//!
//! In plain words: the version number alone (0.1.0) does not tell two
//! builds apart; the commit does. Cargo runs this small program before it
//! compiles the router package. It asks git for the commit's short name
//! and hands it to the compiler as `WICK_COMMIT`; `programs::wickd::version`
//! reads it with `option_env!`. When git or the repository is not there
//! (a build from a source archive), nothing is set and the version says
//! "commit not recorded": a build never fails for want of git.
//!
//! It asks git again only when the checked-out commit moves (`HEAD`, the
//! branch's ref, `packed-refs`), never on every build.
//!
//! Sources: The Cargo Book, "Build Scripts" (`cargo::rustc-env`,
//! `cargo::rerun-if-changed`); git-rev-parse(1) (`--short`, `--git-path`).

use std::path::Path;
use std::process::Command;

fn main() {
    if let Some(commit) = git(&["rev-parse", "--short=12", "HEAD"]) {
        println!("cargo::rustc-env=WICK_COMMIT={commit}");
    }
    // What moves when the commit moves. A path that does not exist is left
    // out: Cargo would otherwise run this script on every build.
    let mut watched = vec![git(&["rev-parse", "--git-path", "HEAD"]), git(&["rev-parse", "--git-path", "packed-refs"])];
    if let Some(branch) = git(&["rev-parse", "--symbolic-full-name", "HEAD"]).filter(|b| b.starts_with("refs/")) {
        watched.push(git(&["rev-parse", "--git-path", &branch]));
    }
    for path in watched.into_iter().flatten() {
        if Path::new(&path).exists() {
            println!("cargo::rerun-if-changed={path}");
        }
    }
    println!("cargo::rerun-if-changed=build.rs");
}

/// One line git printed, or `None` when git is missing or says no.
fn git(args: &[&str]) -> Option<String> {
    let output = Command::new("git").args(args).output().ok()?;
    let line = String::from_utf8(output.stdout).ok()?.trim().to_string();
    let plain = !line.is_empty() && line.chars().all(|c| c.is_ascii_graphic());
    (output.status.success() && plain).then_some(line)
}
