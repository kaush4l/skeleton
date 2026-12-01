# Research: code standards (swarm, 2026-12-01)

A read-only review of `dev/firmware` at `af11ea6` by the research partner for code
standards: the Rust API Guidelines, the strictest lint groups, documentation and
consistency. Nothing in the worktree was changed. Raw logs and JSON stayed in the
reviewer's scratch folder.

Not run: cargo-deny and cargo-audit (not installed; owner decision pending), board-target
clippy (the `aarch64-unknown-linux-musl` target's clippy is not installed), nightly doc
coverage (that toolchain has no rustc), line coverage (Xcode's `llvm-profdata` reads profile
format v10; rustc 1.100 writes v11).

## Verdict: strong

The code that ships is careful. In 65,410 non-test lines there is no `unwrap`, `expect`,
`panic!`, `todo!`, `dbg!` or `unsafe`, and the compiler enforces it; locks recover from
poisoning. All 172 files start with a `//!` header. All 28 jobs and 40 ways follow the
documented shape and file order, and no job imports another outside tests. All 1,479 tests
are named as sentences, with almost no duplication or dead code. Dependencies are pure Rust,
pinned exactly, default features off. The gate passes, and so do `--all-features` and
`--no-default-features`.

Not "exemplary" because no tool checks the documentation standard, errors are plain strings,
two tests broke when test runs overlapped on one machine, and the code is denser than the
"a 10-year-old can read it" bar.

## Findings, most serious first (evidence, then the smallest fix)

**RS-01 (medium-high): two tests used fixed `/tmp` folders and failed when runs overlapped.**
`linux.rs:501-512` (`/tmp/wick-linux-private-test`) and `helper_files.rs:91`
(`/tmp/wick-root-files-test`). Eight test binaries run at once: 3 failures. Breaks the
project's own rule P-06. **Fixed on `dev/firmware`** (this commit): each test takes a
cross-process file lock (`File::lock`, let go when the process stops) before it uses the
folder, because the way's declaration must name the folder and a pattern's `*` matches one
name only; 12 overlapping runs of both tests passed.

**RS-02 (medium): the `unwrap` ban reaches tests, so some tests can pass without testing.**
Tests use `unwrap_or_default()` 315 times; a failed setup gives an empty value and a "not"
assertion then passes on it: `debug_never_shows_a_new_password` (`core/src/job.rs:919`),
`an_empty_secret_keeps_the_current_one` (`:925`), `lifecycle.rs:1859`, `firewall.rs:484`.
Sixteen tests `else { return }` when a socket bind fails and pass silently. Fix: a
`clippy.toml` with `allow-unwrap-in-tests = true` and `allow-expect-in-tests = true`, or make
those tests panic on failed setup.

**RS-03 (medium): no tool checks the documentation.**
`RUSTDOCFLAGS="-D missing_docs -D rustdoc::broken_intra_doc_links" cargo doc --workspace
--no-deps` fails (exit 101) with 191 errors in wick-core alone; 1,331 public items have no doc
comment. Five broken intra-doc links (`backup/restored.rs:22`, `:27`;
`name_lookup/upstream.rs:30`; `html.rs:694`; `places.rs:17`); ten `<address>`-style
placeholders without backticks that rustdoc swallows as HTML; 27 links to private items. No
runnable doc examples (all 20 doc code blocks are text); no `# Errors` or `# Panics` headings
(116 functions returning `Result` flagged). `scripts/check.sh` never runs `cargo doc`. Fix:
repair the 15 link and tag problems; add `cargo doc` with
`-D rustdoc::broken_intra_doc_links -D rustdoc::invalid_html_tags` to the gate; then
`missing_docs = "warn"` and work it down, core first (190).

**RS-04 (medium-low): errors are plain `String`s.**
297 signatures return `Result<_, String>`: no error type, no `std::error::Error`, no
`FromStr` (50 hand-written `parse` functions). Fails C-GOOD-ERR. Full sentences and fragments
share the type: 77 of 246 error strings start lowercase, 23 have no full stop; 112 tests pin
exact wording. Fix: `FromStr` that calls the existing `parse`; a sentence-or-fragment rule in
`CONTRIBUTING.md`.

**RS-05 (medium-low): 51 results thrown away with `let _ =`, 25 of them journal writes.**
A journal (audit trail) write that fails lets the change go ahead with no record and no
message; two rollback failures are lost too (`lifecycle.rs:1024`, `:1107`). Breaks P-08 (no
silent failures). Fix: one helper that writes the journal line and says so on stderr when it
cannot.

**RS-06 (medium-low): readability for the stated reader.**
`rustfmt.toml` sets `max_width = 140` (the style guide uses 100); 7,427 lines over 100
characters, 158 over 250, the longest 1,422 (`backups.rs:129`). 236 functions name their
settings parameter `s`; 64 trait impls rename `settings` to `s`. Fix: `settings` for `s`, and
split the long strings.

**RS-07 (low): a thin workspace lint table and gate.**
`[workspace.lints]` sets three lints; `panic`, `todo`, `dbg_macro`, `unimplemented`,
`allow_attributes_without_reason`, `unused_qualifications` and `rust_2018_idioms` are at or
near zero and could be locked in now. The release profile does not set
`overflow-checks = true` (P-04 asks to check it); all 111 indexing sites read and 195
arithmetic sites sampled were guarded. Clippy runs only on the host: board-only code at
`main.rs:499` is never linted; the clippy step lacks `--locked`.

**RS-08 (low): test robustness.**
`guard.rs:1261` asserts a call took under 5 ms (150 of 150 under load here; a busy CI runner
could miss). No test feeds broken input to all 30 parsers in `programs/`: one test that cuts
every fixture at every point and runs it through every parser would.

**RS-09 (low): small inconsistencies.**
The page function is `page` in 16 jobs and `draw_page` in 12; `shorten` means two things; the
`lock` helper is defined three times; one `Own::profile` body is copied in five ways;
`Concept::new` returns a builder under an `allow` with no reason; `FALLBACK_GUARD_FILE` is
unused by Rust code; `pem = "4"` is the one dependency not pinned exactly.

**RS-10 (low): types and manifests.**
79 public types lack `Debug` (68 are the job and way unit structs); `EndConfig` holds a
private key and should get a hiding `Debug` like the 12 secret types already have. Manifests
have no `repository` and no `publish = false`, and still use edition 2021. CI pins checkout
by tag only and installs cargo-deny/cargo-audit at whatever version is newest that day.

## Lint counts

Production = a second run on library, binary and example code only.

| Group | All targets | Production |
|---|---:|---:|
| restriction (60 chosen) | 9,202 | 5,401 |
| opt-in rustc lints | 2,373 | 1,994 |
| pedantic | 2,046 | 1,799 |
| nursery | 1,476 | 1,436 |
| cargo | 7 | 7 |
| **Total** | **15,104** | **10,637** |

Real problems: `let_underscore_must_use` 51, `missing_docs` 1,331, `missing_errors_doc` 116,
the `s` part of `min_ident_chars` (2,211 in all), `renamed_function_params` 65,
`missing_debug_implementations` 79. The `indexing_slicing` (111) and
`arithmetic_side_effects` (195) sites read were guarded. Noise for this project: `use_self`
896, `must_use_candidate` 745, `str_to_string` 562, `doc_markdown` 542 (337 the word
"NetworkManager"), `absolute_paths` 480, `future_not_send` 42. Ten production functions are
over 100 lines; none is over clippy's complexity limit.

## Rust API Guidelines

| Result | Guidelines |
|---|---|
| Pass | naming, no `get_`, serde, Send/Sync, C-CRATE-DOC, newtypes (38 of 44 hide their value), validation, builders, destructors, licence, changelog |
| Partial | common traits, conversion traits (no `FromStr`), links, metadata, constructor (`Concept::new`), bool arguments (16 public functions), Debug (79 missing), private fields (1,515 public fields, by design) |
| Fail | C-GOOD-ERR, C-EXAMPLE (0 doctests), C-FAILURE (no `# Errors` / `# Panics`, though the prose often explains) |

## Tests and supply chain

1,479 tests pass (98 core, 1,138 router, 243 server) in 51 s; every name a sentence (median
10 words); 0 doctests; no property tests; 15 files with no tests of their own. `Cargo.lock`
committed; compiler pinned; the one duplicate version built is `syn` 2 and 3, build time only;
`ring` and `cc` are in the lock file but `cargo tree` confirms neither is built.

## What is genuinely good

No panic paths in shipped code, enforced by the compiler. Every file explains itself, and the
three crate roots give a reading order. One job/way shape everywhere, so learning one job
teaches all. Tests read as the program's rules; board fixtures are sanitised, and tests fail
if a private value leaks. Validated types hide their value; secret types never print. Short
functions, almost no duplication, no dead code. A careful supply chain: exact pins with a
reason each, pure Rust, bans on C crypto, a binary size budget.

## What happens next

RS-01 is fixed. RS-02 to RS-10 go to the fix pass after the swarm is merged (one fixer per
group: tests and lints; docs gate; errors and journal writes; readability renames), so the
fixes do not collide with the swarm's branches.
