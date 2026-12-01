# The structure builder's record, second round (SEC-16, K-84)

Lane: `dev/b5-structure`, from `dev/firmware` at `58a95d8`, with `dev/firmware` at `cb82f2d`
merged in. The first round's record is `docs/judging/b2-structure.md`; the decisions are A161
to A163. K-61 is not done here: it waits for the architect.

| id | state | the test's name | commit | what changed, in one line |
|---|---|---|---|---|
| K-84 | fixed | `registry::tests::an_import_below_a_test_module_is_seen` (failed before: it found nothing); `no_job_imports_another_job_in_its_production_code` | 6b37f71 | the scan leaves out each item behind `#[cfg(test)]` on its own (a `mod x;` line, an inline module to its closing brace) and reads on to the end of the file |
| SEC-16 | fixed | `structure::tests::a_program_started_outside_the_list_fails` (failed on the old rule: a planted `std::process::Command::new` was not seen); `every_file_listed_for_rule_nine_needs_its_place` | 032a30b, 8c770cc | rule 9 reads the server and the router package and counts lines that start a program, by any path to `process::Command`, outside a list of files named with why |

## What rule 9 measures now

Per file, in the non-test code of `server/src/` and `packages/router/src/`, two counts:

- **Hands a command to the machine** (`machine.run(`, `machine().run(`, `board.run(`), named
  "runs a command itself". May: `MAY_RUN_COMMANDS`.
- **Starts a program** (`process::Command` by any path, std's or tokio's; `Command::new(` after a
  `use`; `process::*`; a `use std::process::{…}` group naming `Command`, read to its closing
  brace, which is how `linux.rs` imports it as `Process`), named "starts a program itself".
  May: `MAY_START_PROGRAMS`.

A file on either list that no longer does what it is listed for fails
(`every_file_listed_for_rule_nine_needs_its_place`), so a row cannot be dead, as install.rs's
was. The rule's two verbs check (`DrivesTheLifecycle`) stays on server files, as before.

| list | file | why |
|---|---|---|
| runs commands | `packages/router/src/applier.rs` | the applier: it runs a plan's steps on the machine, in order, and undoes them |
| runs commands | `server/src/lifecycle.rs` | hands an approved plan to the applier and runs the looks it ordered (was a path exemption in the function; now a row) |
| runs commands | `server/src/helper.rs` | the root helper runs what the applier hands it: the machine's other half |
| runs commands | `server/src/helper_files.rs` | the root helper's machine, writing only inside wick's own folder |
| starts programs | `packages/router/src/linux.rs` | the Linux machine: every step and look that is a program starts here |
| starts programs | `server/src/install.rs` | `wickd install`, run as root by hand, before the helper or any plan exists (F-55) |
| starts programs | `server/src/secrets.rs` | `stty` turns off the echo of the owner's own terminal while a password is typed; it changes nothing on the router, and `unsafe_code = "forbid"` rules out doing it with `termios` |

**Not listed, and why.** `server/src/load.rs` (`ps`, ticket's suggestion): `main.rs` declares it
`#[cfg(test)] mod load;`, so the rule reads it as test code already and a row would be dead.
It is a test tool, also built into `examples/load.rs`; neither is in the binary.
`install.rs` moved from the first list to the second: it hands no command to the machine.

## What the wider rules found

Nothing that nobody knew. No program is started outside the three files above, in either
crate; no job imports another in the code K-84's fix now reads (address pool, uplink and
tunnel below their `mod …_tests;` lines). No `KNOWN` row was added.

## The nine numbers

Unchanged by this lane and by the merge (`WICK_PRINT_STRUCTURE=1`, before at `58a95d8`, after at
the merge of `cb82f2d`): functions over 100 lines 10 (longest 205); files over 1,500 lines 3
(largest 2,000); nesting over 6: 7 (deepest 8); modules in a circle 0, 0, 5 (core, router,
server); two steps 1; lines written twice 356, no copy over 20; ways out of order 8 (9 methods);
layer crossings 28 lines in 17 rows; rule 9: 1 file runs a command (`boot.rs`, 1 line, ARCH-3),
0 start a program, 3 functions drive 2+ verbs.

## Decisions to propose

- **P-1.** Rule 9 is two lists, each row with its reason, and a listed file must still do what
  it is listed for. A new row needs the lead's word, as a `KNOWN` row does (A163).

## Glossary rows added

None.

## Needs from others

- **Whoever holds `packages/router/tests/every_concept_is_explained.rs`** (the documents lane):
  lines 456 and 1212 cut a file at its first `#[cfg(test)]`, K-84's fault: a quoted Rust block
  or a named number below a one-line `mod x;` is not seen. The scan in `registry.rs`'s
  `production_code` (tests module) is the shape to copy.

## Seen for the architect

- `packages/router/src/networks.rs`, test `production_lines`, skips a one-line `mod x;` but
  stops at an inline test module, so code below an inline `mod tests { … }` is not read for
  the networks' names. No job has one today. Same family as K-84 and K-52: three readers of
  "the code outside tests" in three test files; `structure.rs`'s `Source::is_test` is the one
  that blanks strings and counts braces properly. One reader for all would close the family.
- `packages/router/build.rs` starts `git` (the commit's id for the binary). It runs on the
  builder's computer at compile time, never on the router, and is outside `src/`: rule 9 does
  not read it, on purpose.
- What rule 9 still cannot see: a program started through a macro whose body hides the words,
  or through a crate other than std and tokio (none is a dependency today).

## Tickets to file

None.

## The gate

`scripts/check.sh` exit 0 at `8c770cc` (with `dev/firmware` `cb82f2d` merged): fmt, clippy
`-D warnings`, 2,211 tests passed, 0 failed, the one-minute soak; supply chain not checked
(cargo-deny and cargo-audit are not installed). Board binary 8,555,008 bytes against a budget of
12,000,000; this lane adds nothing to it (both changes are test code).
