# Board wave 5: the state builder (lane `state`), first stop (ST-2, ST-5, ST-6)

Builder: state, worktree `wick-router-s16`, branch `dev/b5-state`, cut from `dev/firmware` at
`f6cc787`, merged with `dev/firmware` `d13cf98` before the gate. Design:
`docs/judging/swarm-architect-2.md` section 1 (1.2 to 1.7); A181; the ST-1 record
(`b4-st1.md`) and the ST-4 part of `b4-steady.md`. Server only with `--machine simulated` on
`127.0.0.1:8280`, settings under `scratchpad/board/state2/`.

## Stories

| id | state | the test's name | commit | what changed, in one line |
|---|---|---|---|---|
| ST-2 | fixed | `programs::tables::every_program_a_way_reads_is_a_table_or_says_why_not`, `each_table_reads_the_boards_answer_into_declared_columns`, `the_rows_say_what_the_board_holds` | `5fd2714` | fourteen machine tables (the twelve most asked, with `roads-v6` and `road-rules-v6` so a table asks one question), each a declaration and a rows function beside its reader; `programs::TABLES`; `NOT_A_TABLE` with reasons |
| ST-5 | fixed | `state::tests::no_files_text_is_in_any_disk_table`, `state::tests::every_file_a_way_declares_is_a_row_and_the_list_reads_no_line` | `f25736d` | nine disk tables: `journal`, `journal-key` (journal.rs), `undo-record` (applier.rs), `server-settings` (config.rs), `tls` (tls.rs), `approvals-file` (schedule.rs), `settings-files`, `written-files` (`server/src/state/disk.rs`, the one list) |
| ST-6 | fixed | `state::page::tests::the_list_asks_nothing_and_a_machine_table_at_most_its_question`, `state::page::tests::a_secret_is_in_no_page_and_a_personal_value_only_on_the_owners` | `209839f` | `/state` and `/state/{table}` (`server/src/state/page.rs`, `state/machine.rs`); parameter `state_rows_shown` (200); a row in `places.rs`; routes configured from `api::routes` |
| ST-7, ST-9 | not done: after this stop, as the brief says | | | |

Each test was seen failing first: the ST-2 list test with `TABLES` empty (it listed every
read); ST-5's with a certificate's text copied into a row, and with only each job's first way
walked; ST-6's count test with the list reading one machine table (and, first, by the
skinned frame's glance: see "Seen"), the marker test with the key's text copied into a row.

## What the page holds

- **31 tables**: 9 in memory (ST-4's), 8 on disk, 14 on the machine.
- **Questions asked of the machine** (counted by a machine that counts, in the test):
  the list **0**; a memory or disk table **0**; a machine table **at most 1**, and none when an
  answer younger than `look_cache_seconds` is kept; `stations` at most 1 per access point plus
  the radios' (`iw dev`) when not kept: **2** on the recorded board.
- **Cost.** Idle: nothing; `Wick` gains no field (ST-4's field test holds it), every
  declaration is a `static`. A request: the list copies no row, about 31 counts, a 24 KB page;
  a table copies at most `state_rows_shown` rows. Measured on the running simulated server
  (debug build): RSS 28,176 KB before, 28,272 KB after 90 state pages, not growing. Program
  bytes: in "The gate" below.
- **Phone and keyboard** (`scratchpad/board/state2/measure.js`, the headless shell through
  playwright-core): 390 px wide, Simple, Tabs and Side menu layouts, `/state` and seven
  tables: sideways scroll 0 on every one; Tab reaches the first table link and Enter opens it.
- Secret: no value of a Secret column is ever copied out (the key, the undo record's contents,
  the hashes, the certificate key), so the renderer only ever says "kept secret". Personal
  (owner only): `neighbours`, `stations` (hardware addresses), `firewall` (a rule's text),
  `journal` (a line's text), and ST-4's `sessions`, `wrong-passwords`.

## Decisions to propose

- **P-S1**: a machine table asks one question; where a family has two (`ip -4`/`-6` for roads
  and road rules) each is a table of its own. `stations` asks one question per access point,
  with the radios' answer it stands on.
- **P-S2**: a machine table's readers and writers are derived: readers hold its read in
  `reads`; writers run its program in `changes`.
- **P-S3**: in the list, a disk or machine table whose rows are not known without reading
  shows 0 rows (the page says so); see Needs 1.

## Glossary rows added

**machine table**, **written files** (a section "Words added by the state view's page").

## Needs from others

1. ST-1's owner, `core/src/state.rs`: `Counted.rows` as `Option<usize>` (or a `rows_known`
   flag), drawn "-" when unknown: the journal's lines and the machine tables' rows are not
   counted by the list, and "0" there reads as empty.
2. look, `server/src/html.rs` `TOOLS`: `("/state", "State", "state")` after Lifecycle (the
   array becomes `[_; 5]`), and a `sign-state` sign in `style.css` for the phone's tab bar.
   The layouts' JSON cannot hold a path (a page names a job), so the brief's menu entry
   cannot be made there. Until then `/state` is reached by its address.
3. look: on a phone, a wide table scrolls inside its `.table-wrap` (no page scroll); the
   design (1.5, item 4) wants each row as a short block (UX-3).
4. core, `core/src/action.rs` and `html.rs` `target`: an `Action` for a server path (or
   `OpenState { table }`), so the list's links need not be drawn as Markdown
   (`page::links_as_markdown`).
5. lifecycle, `server/src/lifecycle/said.rs`: `Said::kept(look)` (the kept text, never asking),
   so the list could count a machine table's rows from a kept answer.
6. steady, `server/src/pages.rs` header table: rows for `GET /state` and `GET /state/{table}`.

## Seen for the security and use departments

- Security: the state routes sit behind the gate like every page (no login: 303 to the login
  page, tested); the page names no table and draws only declared columns; failure sentences
  from the machine (`Answer::Failed`) are shown in a table's "How it was read".
- Use: the skinned frames' glance asks up to 4 questions on every page, `/state` too; the count
  test uses the Simple layout to measure the state view alone.

## The gate

`scripts/check.sh` exits 0 on the merge of `dev/firmware` `d13cf98` into `209839f`: **2,231
tests** passed, none failed; the structure gate holds (lines written twice 356, no new known
row); the concept index and `docs/lifecycle.md` were made again after the merge; supply chain
NOT CHECKED (cargo-audit is not installed). Board binary: **8,576,016 bytes before**
(`dev/firmware` `d13cf98`, built the gate's way in `scratchpad/board/state2/before-target`)
and **8,673,512 after**: **+97,496 bytes** for the three stories (31 declarations, the rows
functions, the page). Budget 12,000,000.
