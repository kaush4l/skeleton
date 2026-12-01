# The structure builder's record (CR-1, CR-5, CR-2; F-85)

Lane: `dev/b2-structure`, from `dev/firmware` at `2150066`, with `dev/firmware` at `eb716bf`
merged in. The design: `docs/judging/swarm-architect-2.md`, section 3; tickets ARCH-13 to
ARCH-19 in `docs/board/issues/ARCH.md`.

| id | state | the test's name | commit | what changed, in one line |
|---|---|---|---|---|
| CR-1 | fixed | `structure::tests::the_code_keeps_its_structure`; tests of the test `a_new_function_of_101_lines_fails`, `a_removed_row_whose_function_is_still_long_fails`, `a_known_function_that_grew_fails`, `a_kept_row_whose_function_is_now_short_fails`, `the_structure_test_keeps_its_own_limits` (+14 more) | 2746dd4, 1ea515f, 7f88b07 | `server/src/structure.rs`: the nine numbers as named `LIMITS`, the list `KNOWN` (71 rows, each with its ticket), three ways to fail (NEW, GREW, DONE) |
| CR-5 (ARCH-14), router | fixed | the structure test's DONE for the router's row | 831addb | `SSH_PORT` lives in `programs/ss.rs` beside the admin doors; `firewall` hands it on |
| CR-5 (ARCH-14), core | fixed | the structure test's DONE for core's row | 540d078 | new leaf `core/src/declare.rs` (what a way declares and asks); `Changes` to `field.rs`; core has no circle |
| CR-2 | fixed | `places::tests::the_job_steps_table_matches_the_code` | 1592656 | the rule in `writing-a-job.md` 3.1; the layers and the job-by-step table in `lifecycle.md` |

## Why the test lives in `server/src/`

wickd is the one crate that sees all three, and `places.rs`'s tests already read the three
crates' sources from `CARGO_MANIFEST_DIR/..`; the job-by-step table (CR-2) is made in
`places.rs` with this file's reader. The file is declared `#[cfg(test)] mod structure;` in
`main.rs` (two added lines), so the binary does not change and the gate does not measure it;
`the_structure_test_keeps_its_own_limits` holds it, tests included, to the same limits.

## The nine numbers, as measured

At `1592656` (the lane's code, before the merge) and at `7f88b07` (after `dev/firmware`
`eb716bf`). The architect's are at `c16fc7f`.

| # | Number | Limit | Architect (`c16fc7f`) | Here, before the merge | After the merge |
|---|---|---|---|---|---|
| 1 | functions over 100 lines | 100 | 11 (longest 205) | 15 (longest 205) | 14 |
| 2 | files over 1,500 lines outside tests | 1,500 | 4 (largest 1,728) | 4 (largest 2,055) | 4 |
| 3 | functions nested deeper than 6 | 6 | 9 (deepest 8) | 9 (deepest 8) | 9 |
| 4 | modules in a circle: core, router, server | 0 | 6, 3, 26 | 0, 0, 26 (CR-5) | 0, 0, 26 |
| 5 | functions in a job with two steps | 1 step | 1 | 1 | 1 |
| 6 | lines in blocks of 8 written twice; the longest | 500; 20 | 478; 17 | 478; 17 | **500**; 17 |
| 7 | ways out of the trait's order (methods to move) | 0 | 11 ways | 11 ways, 13 methods | 11, 13 |
| 8 | lines across a layer (rows of `KNOWN`) | 0 | 29 lines | 32 lines; 31 in 20 rows after CR-5 | 31 in 20 |
| 9 | commands run outside the applier; functions driving 2+ verbs | 0; 1 verb | 5; 6 | 5; 6 | 5; 6 |

Where the numbers differ from 3.4, and why:

- **Code merged since `c16fc7f`.** Functions: `fields` in wireless-network 136 to 147, in the
  blocklist 100 to 128 (140 after the merge), the blocklist's `see` 91 to 104 (under 100
  after the merge), `shield_card` 104 and `pages::draw` 101 are new. Files grew (wireless
  1,728 to 2,055; pages 1,581 to 1,864; gatekeeper 1,717 to 1,763). A new crossing:
  `jobs/wireless_network/pictures.rs` reads a file (`std::fs`, line 62) and names the machine
  (line 35), from `b5681ee` (W-1, F-12). Lines written twice reached exactly 500 with the
  merge: one more copy of 8 lines fails the gate.
- **How a thing is counted.** A file's lines are its text split at each newline, as the
  architect's script counts (one more than `wc -l`). A file is test code as a whole when its
  name ends in `tests.rs` or its parent declares it `#[cfg(test)] mod x;` (the script knew
  only names; no number moved). Rule 7 counts the methods that must move (all but the
  longest run already in the trait's order), not the ways: `tuning` written first is one
  method, not four. Rule 8 has one category the script did not have: "a program's file names a
  module above programs" (it may name core, `net` and `clock`): it finds `ss.rs:34`, which
  the architect named by hand, and `programs/wickd.rs:239` (`crate::files`, under A91). Rule 9
  leaves out the root helper (`helper.rs`, `helper_files.rs`), as the architect did: the
  script's raw count is 7.

## Decisions to propose

- **P-1.** The code rule and its gate as the architect's P-29, with the limits above as named
  constants the owner may move one at a time.
- **P-2.** Layer 2 (programs) may name the checked value types `net` and `clock` as well as
  core (about 20 lines name `net` today; the architect's table said "core" only).
- **P-3.** `KNOWN` moves up only at a merge of code written before the gate, with the reason in
  that lane's record (done once here: the blocklist's `fields` at 140). After that, GREW is a
  failure to mend, not a number to raise.

## Glossary rows added

**the code rule**, **structure test**, **known exception** (`GLOSSARY.md`, "How the program
works").

## Needs from others

- **The lead**, `docs/architecture.md`: A16's and A17's "Where" name `core/src/reach.rs`
  `Allow`, `Change`; the types are now declared in `core/src/declare.rs` (the checks
  `check_look`, `check_command`, `impact_of` stay in `reach.rs`, which hands the names on).
  Line 59's sketch ("declarations, allowances and rated changes (reach)") likewise.
- **Whoever holds `jobs/admin_access/mod.rs`**: line 52 `use crate::firewall::SSH_PORT;` may
  become `use crate::programs::ss::SSH_PORT;`; then the `pub use` in `firewall.rs` can go.
- **Every lane, after it merges `dev/firmware`**: run `cargo test -p wickd structure`. NEW
  and GREW name the file, the line, the rule and what to do; DONE asks you to delete a row.

## Seen for the architect

- **The server's circle has changed shape.** With `main.rs` left out it is now one circle of
  22 modules, not one of 10 and one of 7 (the script at `2150066`): new uses since
  `c16fc7f` join them, among them `guard -> dropin` (`guard.rs:1143`), `config -> steady`
  (`config.rs:384`), `dropin -> backups` (`dropin.rs:207`), `health -> auto_check`
  (`health.rs:42`). ARCH-13's deletion test ("26 falls to 10 and 7") no longer holds; the
  structure test prints every use inside the circle on failure.
- **Two crossings have no ticket**: `jobs/wireless_network/pictures.rs` (input and output in a
  job, and the machine named: it draws the channel map from a file it reads itself) and
  `jobs/health_checks/mod.rs:1099` (`utc_now` reads the clock). Their `KNOWN` rows say "none
  yet".
- **Lines written twice stand at 500, the limit**, after the merge. ARCH-18's four pairs would
  take it to about 380.
- **CR-3**: the last column of `lifecycle.md`'s job table is its list (12 pages `draw_page`,
  9 checks with a name of their own, 11 ways, 13 methods). When it is done the column says
  "nothing" 29 times and rule 7's rows go.
- **CR-6**: 14 functions, 4 files and 9 nestings are rows of `KNOWN` with ARCH-15 (one,
  `html.rs`, with ARCH-10).
- **A row that fell is not pinned down.** The test fails three ways, as asked; a known number
  that fell may grow back to its old value without failing. A fourth way ("FELL: write the new
  number") would ratchet it; it costs a row edit each time a long function shrinks.
- **Two tests now say "only the applier runs a command"**: rule 9 here and
  `lifecycle.rs`'s `only_a_plan_changes_the_machine_except_the_places_named_here` (a text
  search, which matched this file's word list until it was split in two). One could go.
- **CR-5 in core touched more than `job.rs`**: `WayAbout` holds `reach`'s `Allow`, `Change`
  and `Need`, `Change` holds `plan`'s `Impact`, and `reach`'s checks read plans, so no home
  above `plan.rs` or `reach.rs` breaks the circle. The leaf holds all of them; `job.rs`,
  `reach.rs` and `plan.rs` hand them on with `pub use`. `programs/sshd.rs` would be as good a
  home for `SSH_PORT` as `ss.rs`; it is outside this lane's files.

## The gate

`scripts/check.sh` exit 0 at `7f88b07`: fmt, clippy `-D warnings`, 1,910 tests passed, 0
failed (the supply chain was not checked: cargo-deny and cargo-audit are not installed). Board
binary (`aarch64-unknown-linux-musl`, release): 8,052,728 bytes before (`2150066`, the health
lane's record), 8,102,376 after with `dev/firmware` `eb716bf` merged, against a budget of
12,000,000. This lane adds no code to the binary: the structure test is `#[cfg(test)]`, and
the core and router changes move items without changing them; the difference is the merged
lanes' work.
