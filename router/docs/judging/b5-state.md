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

# Part 2: rows not known, the kept answer, ST-7, ST-9 (2026-12-02)

On `dev/firmware` `8a4b4ab`, merged again at `2ee4982` before the gate. P-S1 and P-S2 were
accepted; P-S3 was not, so a row count that is not known is now said as such.

| id | state | the test's name | commit | what changed, in one line |
|---|---|---|---|---|
| need 1 (P-S3's mend) | fixed | `state::tests::a_row_count_not_known_is_said_so_and_never_drawn_as_zero` (core) | `c14870d` | `Counted.rows: Option<usize>`, `Counted::rows_not_known`; drawn as `- (not counted)` on the list and on every viewer's table page, never 0; the journal's lines are not counted |
| need 5 | fixed | `said::tests::a_kept_answer_is_handed_back_without_asking`, `state::machine::tests::the_list_counts_rows_from_a_fresh_kept_answer_and_asks_nothing` | `c14870d` | `Said::kept` (the one function added in the lifecycle's folder); the list counts a machine table's rows from a fresh kept answer, else "not counted" |
| ST-7 | fixed | `api::tests::the_state_api_asks_what_the_page_asks_and_nothing_without_a_login`, `api::tests::the_state_api_gives_a_token_less_than_the_owner_and_nobody_a_secret`, core `what_the_api_is_given_follows_the_pages_rules` | `3d7e2a1` | `GET /api/state`, `GET /api/state/{table}`; core's `state::given` decides what each viewer is given |
| ST-9 | in part | `state::doc_tests::the_state_doc_matches_the_code`, `state::page::tests::the_lifecycle_page_names_each_stages_tables` | `ed9f58e` | `docs/state.md` made from the declarations; each stage's tables on `/lifecycle` (`page::by_stage`); `docs/manual/the-state.md` |
| ST-9, the job page's section | not done: `core/src/screen.rs` is the look's until its part 2 merges | | | see Needs 2 |

Each was seen failing first: core's not-known test with `None` drawn as "0"; the kept-count
test with every count made known; the API tests with a token given the owner's view and with
the list reading a machine table; the doc test on the empty document; the lifecycle test
before its card was on the page.

**Questions asked of the machine**, counted, page and API alike: the list 0 (it now reads rows
from answers already kept, still asking nothing); a memory or disk table 0; a machine table at
most 1 (0 when a fresh answer is kept); `stations` at most 1 per access point plus the radios':
2 on the recorded board; `/lifecycle`'s stage card 0; a request with no session and no token:
401, and 0.

## What a token sees through the API (OW-23's option (a), until the owner chooses)

The rule is core's (`Viewer::Agent` in `state::given`), the same for every table: a Secret
column is not named and never given; a table with a Personal column gives its count only (no
`cells`); every other table is given whole, at most `state_rows_shown` rows. Table by table:

| Group | Given whole (columns as listed) | Count only (personal) | Columns left out (secret) |
|---|---|---|---|
| memory | `answers` (question, size, age, asked by), `plans` (id, job, made by, waits), `endings`, `answer-times`, `monitor-histories`, `auto-check-reports`, `graph-readings` | `sessions`, `wrong-passwords` | none |
| disk | `undo-record` (file, size), `server-settings` (each named number, its value and source), `tls` (file, size), `approvals-file`, `settings-files` (job, file, size), `written-files`, `journal-key` (the file) | `journal` | `undo-record` contents, `server-settings` hash, `tls` contents, `journal-key` key |
| machine | `addresses`, `roads`, `roads-v6`, `road-rules`, `road-rules-v6`, `profiles`, `nm-devices`, `radios`, `doors`, `name-servers`, `queues` | `neighbours`, `firewall` (a rule's text may name a device), `stations` | none |

A token's call to a machine table asks the machine as the page does (at most its question)
and counts against the agent's calls a minute like any API call. An owner's session is given
exactly what `/state` draws.

## Cost

No field added to `Wick`; the list copies no row (it now parses a kept answer to count rows,
freed at the end of the request). Program bytes: **8,682,088 before** (`dev/firmware`
`2ee4982`, built the gate's way in `scratchpad/board/state2/before-target`) and **8,710,152
after**: **+28,064 bytes** for part 2.

## The gate, part 2

`scripts/check.sh` exits 0 on the merge of `dev/firmware` `2ee4982` (with its one-minute soak):
**2,253 tests** passed, none failed; the structure gate holds; the concept index made again
after the merge; supply chain NOT CHECKED (cargo-deny and cargo-audit are not installed).
Board binary 8,710,152 bytes, budget 12,000,000.

## Decisions to propose

- **P-S4**: what the API gives is decided in core (`state::given`), from the column's `shown`
  and the viewer, beside the drawn page; the server only serialises it.
- **P-S5**: a session on `/api/state` is the owner (`Viewer::Api`, as the page); any token is an
  agent (`Viewer::Agent`) whatever its scope or `people_tokens`, until OW-23 is chosen.

## Needs from others (part 2)

1. pages builder, `server/src/pages.rs` `GUIDE_PAGES`: `("the-state", include_str!("../../docs/manual/the-state.md")),`
   and its line in the guide's index (`- [The state](/guide/the-state): every table wick keeps or reads, and what it means.`).
2. look, `core/src/screen.rs` `job_screen`: one more argument `state: Vec<Node<Action>>`, drawn
   under "Advanced details" as a fold "Its state: what it reads and changes"; the server makes
   it from the declarations (the machine tables whose read the active way holds, the files it
   declares it writes, its settings file, its plans waiting), each row a link to
   `/state/<table>`. The function that makes it goes in `server/src/state/page.rs` once the
   argument exists.
3. look, the screen-reader word: `- (not counted)` is drawn as plain muted text, read aloud as
   is; a visually hidden text role would let the dash stand alone.
4. (from part 1, still open) the menu entry and its sign; rows as blocks on a phone; an
   `Action` for a server path; the two routes in `pages.rs`'s header table, now four with
   `/api/state` and `/api/state/{table}`.
