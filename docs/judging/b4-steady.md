# Board wave 4: steady builder, second round, part 1

Builder: steady, worktree `wick-router-s10`, branch `dev/b4-steady`, from `dev/firmware` `5b75f6d`,
with `dev/firmware` merged in four times (`2a67115`, round 5's black-box file; `a241d6c`, the
security, shield and documents lanes; `ee02c86`, the lifecycle lane's part 1; `17f8292`, ST-1). Port 8265, scratch folder `scratchpad/board/steady2/`. The
server was not started by hand: every item is proved by a unit, handler or real-server test
(`web_tests.rs` starts the real server on a port of its own on 127.0.0.1).

Order: the planner's section 4, with round 5's BB-13 (High) put first among what was not yet
started, as the lead asked; BB-14 and BB-15 after it.

## Tickets

| id | state | the test's name | commit | what changed, in one line |
|---|---|---|---|---|
| K-41 | fixed | `monitor::the_monitors_lock_is_free_while_a_picture_asks_the_machine` | `f429ad7` | a job's picture (the channel map runs `iw`) is drawn after the monitor's lock is let go; the monitor's own pictures stay under it (numbers only); its `KNOWN` nesting row deleted |
| BB-L4 (rest) | fixed | `web_tests::the_web_layers_own_refusals_are_a_page_for_a_person`, `…_are_json_under_api`, `…_are_json_rpc_at_mcp`; `steady::the_refusals_made_after_a_page_began_are_json_rpc_for_an_agent` | `4c58060` | 413, 414, 431, 503, 500 in the asker's shape (A174); `guard::Asker` and `guard::plain_for` are the one place that tells askers apart; the two late refusals carry the asker (`RefusedTo`) |
| BB-13 | fixed | `web_tests::a_request_whose_chunked_body_never_ends_has_its_connection_closed_after_its_answer` | `2bf6be3` | a request that sent a body the guard did not read whole (`guard::BodyRead` missing) is answered with `Connection: close`, and its socket is shut `disconnect_timeout_seconds` after the answer was handed over |
| K-38 | fixed | `auto_check::after_one_auto_check_panics_the_next_one_still_runs` | `0aa34cd`, `0f94986` | the auto check's turn is a guard (`Turn`) that gives it back on drop, also when a panic unwinds |
| BB-14 | fixed | `guard::the_last_places_are_kept_for_an_address_that_holds_none` | `f85221c` | new `connections_kept_free` (4, 1 to 64): once all but that many of `most_connections` are open, an address that already holds one gets no more |
| BB-15 | fixed, two parts not here | `web_tests::the_last_plain_refusals_have_the_askers_shape`, `web_tests::an_import_over_its_limit_is_told_the_imports_limit` | `6b6ecd2` | five of six now in shape (four were already, through BB-L4 and the joins lane); an import one byte too large is 413 (was 200), unreadable 422; an import over its limit is told 1 MiB, not `request_limit_kib` |
| UX-20 (rest) | fixed in my files; its CSS is asked | `monitor::a_drops_row_starts_with_its_lanes_colour_and_says_its_lanes_word` | `f429ad7` | each drop's row starts with a swatch mark replaced by `<span class="swatch <lane>">`, and its badge says `pictures::lane`'s word ("slow or lossy"); `drops.rs` unchanged, so the journal keeps "slowdown" |
| K-74 (monitor part) | fixed | `monitor::a_checks_answer_times_are_tiles` | `f429ad7` | each check's answer times are `Node::Metrics` tiles: Usual, 1 in 20 takes, 1 in 100 takes, Slowest, No answer |
| UX-24 (rest) | fixed | `web_tests::the_backup_upload_and_the_dd_wrt_import_put_their_title_above_the_card` | `288aaec` | `/backups` and `/import/dd-wrt` put the `h1` in a column above the card, as the live graphs do; the bare refusal page too |
| K-47 (two parts) | fixed; no behaviour to fail | the Status and System page tests, unchanged | `b3aaafc` | the Status page finds its layout on the blocking thread instead of cloning it; the System page's own 60 s chain cache (`ChainChecked`) is gone: the journal's check already resumes and walks whole once a minute |
| K-37 (layout part) | fixed | `web_tests::an_unknown_layout_or_theme_is_refused_with_a_word` | `dca6fbe` | `POST /prefs` with a layout or theme it does not know is 400 with a page naming those there are; empty keeps the choice |
| K-75 | fixed | `steady::the_answer_time_picture_keeps_times_under_a_millisecond` | `8843638` | the answer-time picture uses `Reading::Microseconds` |
| UI-25 | my sentence fixed; three others asked | `config::the_tokens_full_advice_can_be_followed_and_wickd_starts` | `8964eee` | `config::tuning_advice` writes `"tuning": {"key": value}`; the tokens-full sentence uses it, and the test writes the page's own advice into `wickd.json` and loads it |
| UI-26 | fixed in part | `handler_tests::the_password_again_page_names_the_change_and_leads_back_to_the_plan` | `57b7f7e` | title "Confirm: <job>", heading "Confirm the change to <job>", the plan's "What changes" card, "Back to the plan" |
| lifecycle need 1 | done | `config::const` assert (built), the said tests unchanged | `b6c928d`, `da46091` | `answers_kept_most_kib` (2048, 64 to 65536) and `survey_kept_minutes` (5, 0 to 30); `Rules` carries them; `Lifecycle::begin` passes them to `Said` (`Said::keeping_surveys`); said.rs's constants stay as the defaults, held to the parameters by a build-time assert in config.rs |
| BB-7 | not done | | | the owner's decision (P-2 of the first round); BB-13 was mended without refusing chunked bodies |

Each test was seen failing first: by its assertion (K-41, BB-L4, BB-13, BB-15, UX-24, K-37, K-75,
UI-25, UI-26), by putting the old behaviour back (K-38: the turn given back only on success), or
by not compiling (UX-20, K-74, BB-14: the function did not exist; BB-14's rule with no places kept
gives 8 of 8 to one address). K-47 is a cost, not a behaviour: the layout copy (every section and
item of the chosen layout) on each Status view, and a second cache over a check that already
resumes. One behaviour did differ: stacked on the journal's own window, the page's copy could show
an edit up to two minutes late, where A159 promises a minute; it could not be shown in a test
shorter than a minute.

## Not done, and why

- **BB-7**: waits for the owner (411 for a chunked body).
- **BB-15 (1)**: `GET /style.css?v=<65,536 a>` is 400 with an empty body. actix's own request reader
  refuses a head that large before any layer of wickd runs; no middleware sees it. Answering 414
  there needs a reader of our own in front of actix's: for the architect.
- **BB-15 (4), the skin**: `/skins/nope.css` is in `look.rs`, the lifecycle lane's (need 6).
- **UI-25's other sentences**: in other lanes' files (needs 2 to 5).
- **UI-26's rest**: the field's autofocus is a flag `core/src/field.rs` does not have (need 7); the
  empty-password POST answered 303 to a GET of the plan page that draws the form is a change to
  `act`'s flow and the plan page, beyond the smallest fix: a reload of that page sends the empty
  form again, which only shows the same page.
- **K-47's third part** (`registry::find_way` builds all 29 jobs): a changed function in a shared
  file, the lead's word.
- **K-37's cookie part**: a browser whose `wick_layout` cookie names a layout that has gone still
  gets the default without a word. The cookie is only set through `/prefs`, which now refuses an
  unknown name, so only a removed owner's layout file leads there.

## Decisions to propose

- **P-1 (UI-25, the brief's question).** wickd should **start** when a known tuning key sits at the
  top of `wickd.json`: take it as if it were under `"tuning"` (unless `"tuning"` sets it too, when
  `"tuning"` wins), write one journal line, and say on every page to the owner, as the layout
  warnings do, "reauth_window_minutes is a tuning key: move it under \"tuning\"", until it is moved.
  An unknown key still stops the start. Why: a refused start on the board leaves the owner with no
  admin page (standard: nothing may lock the owner out without keep-or-undo), and the key's meaning
  is not in doubt. Not built.
- **P-2 (BB-13).** A request that sent a body which the guard did not read to its end (refused
  before reading, too slow, too big, broken) ends its connection: `Connection: close` on the answer,
  and the socket shut `disconnect_timeout_seconds` after the answer was handed over (time for it to
  leave; actix would otherwise wait for the rest of the body for good). RFC 9112 9.6.
- **P-3 (BB-14).** `connections_kept_free` (default 4, 1 to 64): the last places under
  `most_connections` are for an address that holds no connection yet. It counts against one
  worker's `most_connections`, so with more workers the rule holds earlier than the server is
  full, never later. Chosen over pausing an address whose answers were not taken: no memory of
  addresses and no clock, and it covers any way of filling the server.
- **P-4 (A174, its last place).** `guard::Asker::of(path)` is the one rule for who asks; both the
  guard's and the web layer's refusals go through `guard::plain_for`.

## Glossary rows added

None (no new word a reader meets; `connections_kept_free` is in the README's table and the concept
index).

## Lines changed in other lanes' files

- `server/src/handler_tests.rs` (shared): the line `chain_checked: Mutex::new(Default::default()),`
  removed from the test `Wick` (rule 3: the field is gone); one test added at the end (UI-26).
- `server/src/structure.rs`: the `KNOWN` row `Nesting, "server/src/monitor.rs", "with_pictures"`
  deleted (mended).
- `README.md` (the tuning table): one row added, `connections_kept_free`.
- `docs/engineering/working.md` (step 1, "The connection opens"): one clause added for the new rule.
- `docs/engineering/concepts.md`: made again from the code.
- `docs/engineering/ownership.md` (documents lane): the `Wick::chain_checked` row and its name in
  the tree removed (K-47 took the field away).
- For the lifecycle builder's need 1 (rule 3): `server/src/lifecycle.rs`: two `Rules` fields
  (`answers_kept_most`, `survey_kept`; no comment line, the file stands at 1,500), the call
  `Said::new(rules.answers_kept_most).keeping_surveys(rules.survey_kept)` in `begin`, and
  `ANSWERS_KEPT_MOST, SURVEY_KEPT` added to the `pub use said::{…}` line; `lifecycle/said.rs`: the
  field `survey_kept`, the builder `keeping_surveys`, its two uses in place of `SURVEY_KEPT`; the
  two `Rules` lines in each test literal of `boot.rs` (2), `mcp.rs`, `pages.rs`, `lifecycle.rs`,
  `handler_tests.rs` (2). README: two rows.

## Needs from others

1. **`server/src/style.css` and `base.css`** (pages lane), UX-20: the swatch the monitor now draws.
   In `style.css`, beside the timeline's colours:
   `.swatch { display: inline-block; width: 8px; height: 8px; border-radius: 2px; flex: none; align-self: center }`
   `.swatch.outage { background: var(--problem) }` `.swatch.slowdown { background: var(--warning) }`
   `.swatch.signal-drop, .swatch.rate-drop { background: var(--received) }`; the same in `base.css`
   with its own variable for the last (`--sent`). Until then the span is empty and draws nothing.
2. **`packages/router/src/jobs/admin_access/mod.rs:685`** (ARCH-1 lane), UI-25: `"... unless you
   logged in within {} minutes (reauth_window_minutes in wickd.json)."` becomes `"... unless you
   logged in within {} minute(s) (set it with \"tuning\": {{\"reauth_window_minutes\": {}}} in
   wickd.json)."`, the second `{}` the same value.
3. **`server/src/lifecycle.rs:1002`** (lifecycle lane), UI-25: `(agent_apply_pause_seconds in
   wickd.json)` becomes `(set with \"tuning\": {{\"agent_apply_pause_seconds\": {pause}}} in
   wickd.json)`, or calls `crate::config::tuning_advice(&crate::config::AGENT_PAUSE, pause)`.
4. **`packages/router/src/jobs/backup/mod.rs:503`** (free), UI-25: `(64 KiB unless raised in
   wickd.json)` becomes `(64 KiB unless raised with "tuning": {"request_limit_kib": …} in
   wickd.json)`.
5. **`docs/learn/`, lesson 16** (documents lane), UI-25: the key is named bare; say it goes under
   `"tuning"`.
6. **`server/src/look.rs:108`** (lifecycle lane), BB-15 (4): `None => HttpResponse::NotFound()
   .content_type("text/plain; charset=utf-8").body("There is no such skin.")` becomes
   `None => crate::pages::bare_message(StatusCode::NOT_FOUND, "Not found", "There is no such skin.")`.
7. **`core/src/field.rs`** (pages lane), UI-26: an `autofocus()` flag on `Field`, drawn as
   `autofocus` by `html.rs`; the password-again page then sets it.

## For the departments to check again

- **Black box**: BB-13 (eight chunked one-line requests with `most_connections` 8, then another
  address), BB-14 (the reopening never-reader from 127.0.0.1, probing from [::1]), BB-15 (the six
  requests; (1) and the skin are left, above), BB-L4 (all five of the web layer's refusals at a
  page, under `/api/` and at `/mcp`), K-37 (`/prefs` with a bogus layout or theme).
- **Security**: K-38 (on its list to 9.5); BB-13's close also covers a refused body (401, 403, 413,
  408), so a body sent before a refusal can never be read as the next request.
- **Use**: UI-25 (the tokens-full sentence; the admin access one waits for need 2), UI-26.
- **Critic**: UX-20 once need 1 is merged, UX-24, K-74's tiles on the Status page.
- **Stability**: K-41 (the health tick while the Wi-Fi page draws its channel map), K-47, K-75.

## Seen for the architect

- actix's own reader answers some refusals before any layer of wickd (a head over its 64 KiB:
  400, empty; BB-15 (1)); a chunk's size is read inside it too (BB-7). Both are the same seam.
- `steady::ms` and `Reading::Microseconds` both write a time in microseconds as people read it;
  the card could use the one.

## The gate

`scripts/check.sh` exits 0 on `cc84f74` (the last code commit, with `dev/firmware` `17f8292`
merged): formatting, clippy `-D warnings`, **2,085 tests** passed and none failed (wickd 459, of
them 20 new: three per asker for BB-L4 and one late-refusal unit, BB-13, BB-14, BB-15 two, K-38,
K-41, UX-20, K-74, UX-24, K-37, K-75, UI-25, UI-26), the structure gate (one `KNOWN` row deleted,
none added or grown; lines written twice still 500), the concept index made again. Supply chain:
NOT CHECKED (cargo-deny and cargo-audit are not installed).

Board binary (`aarch64-unknown-linux-musl`, release): **8,356,664 bytes** after. Before: not built
here at the branch point; the nearest measured is the lifecycle lane's gate after its merge,
8,324,128 bytes, so this lane, ST-1 and the security lane's last commits together add about 32 KB.
Budget 12,000,000, aim 10,000,000.

# Part 2, first stop: P-1, then ARCH-13 with ARCH-9

`dev/firmware` merged in at `5a93cf5` (part 1), then again with the lifecycle lane's part 2
(`a31cf96`, ARCH-12 among it), roads and the install lane's second round.

| id | state | the test's name | commit | what changed, in one line |
|---|---|---|---|---|
| P-1 (UI-25) | built | `tests::a_known_setting_at_the_top_of_wickd_json_is_taken_journaled_and_shown`, `…_both_at_the_top_and_under_tuning_takes_tunings`, `an_unknown_key_at_the_top_still_stops_the_start` | `6031bd5` | `config::move_misplaced_tuning`: a known tuning key at the top is moved under "tuning" (tuning wins when it sets it too), journaled, and shown on every page ("settings file" badge); an unknown key still stops the start. `Wick::layout_warnings` became `warnings` (badge, words) |
| ARCH-13 with ARCH-9 | fixed, but for two circles in other lanes' files | the structure test (`known(Circle, "server/src", …, 5)`) and every test before | `46500f5`, `fb4615f`, `6e03ac7` | the server's circle of 26 modules is 5 now: `boot`, `lifecycle` (the lifecycle lane's `lifecycle.rs:966` asks `boot::guard_on_machine`) and `html`, `look`, `refused` (the pages lane's ARCH-10 ends `html.rs:53` with `look.rs:46`) |

## What ARCH-13 moved

- `Wick` (and its look turns, `note_off`, `look_before_job_pages`) into `server/src/wick.rs`;
  `main.rs` holds no type another module names. Each part that keeps memory has it in a type
  below `Wick`: the two whose module is a door are in `wick/logins.rs` (the wrong passwords) and
  `wick/speeds.rs` (the live graphs' readings); the auto check runs as `Wick::run_auto_check`.
- **ARCH-9's seam**: `Wick::cards` (`wick::Cards`), listed once in `main.rs`'s `cards()`: the
  Status page's cards, and the card a part draws for a job's page (logins, backup files, a new
  tunnel end). `pages.rs` names no part; a new part adds its card to that one list.
- `gate.rs`: the guard's middleware, reaching the guard as `web::Data<Guard>` (`Wick::guard` is
  an `Arc`), the body read in time, `IMPORT_PATH`, `IMPORT_MOST`, `BodyRead`. `refused.rs`: the
  refusals' shapes (`Asker`, `plain_for`, `answer`, the bare pages). The web layer reaches its
  numbers and the journal as the app's own data.
- `assets.rs`: the static files' version, kept at start from `steady::files_version`, so the
  page drawing no longer names the web layer.
- `pictures::on_the_page`: every picture after a page is drawn (the monitor's, the jobs',
  wickd's answer times).
- `config.rs` defines `graphs_reload_seconds` and `answer_send_seconds` instead of naming
  `graphs` and `steady`; the said defaults' build-time check moved to `main.rs`.
- `/lifecycle` is served by `places.rs`, beside `PLACES`.

Two `KNOWN` rows mended and deleted: `guard.rs` `gate` nesting (the token check is
`gate::admitted` now), `main.rs`'s layer crossing. The circle row falls from 26 to 5.

## Lines changed in other lanes' files (part 2, rule 3)

- `server/src/html.rs`: four `crate::steady::asset_url` became `crate::assets::asset_url`
  (`:993`, `:996`, `:999`, `:1064` at the branch point).
- `server/src/concepts.rs`, `new_end.rs`, `api.rs`, `mcp.rs`: the path of `Wick`; `mcp.rs`'s
  auto check call became `shared.run_auto_check(&why)`.
- `server/src/look.rs:113` (the lifecycle lane made my need 6 with `crate::pages::bare_message`):
  the path became `crate::refused::bare_message`. This puts `refused` in the `html`/`look` circle
  until ARCH-10 takes `look` off `html`; then it is a chain.
- `server/src/handler_tests.rs`: the path of `Wick`, `guard: Arc::new(guard)`,
  `crate::gate::IMPORT_MOST`, `warnings: Vec::new()`, and `cards: crate::cards()`.
- `server/src/structure.rs`: two rows deleted, the circle row 26 to 5.
- Documents (names that moved): `docs/lifecycle.md` (made again; `gate::gate`),
  `docs/engineering/working.md`, `README.md` (the engineering diagram), `concepts.md`'s server
  table (rows for `wick`, `wick/`, `gate`, `refused`, `assets`); `docs/architecture.md` still
  says `Wick::look_first` is in `main.rs` (A45, line 177 and the A45 row): the lead's file.

## Needs from others (part 2 so far)

- **The lifecycle lane**: `lifecycle.rs:966` calls `crate::boot::guard_on_machine(self)`; handed
  the guard's fact instead (the planner's section 3), the last server circle but one ends.
- **The pages lane (ARCH-10)**: when `escape` and the drawing no longer need `look`, the second
  circle ends; nothing else is needed from this lane.
- **The door lane (`guard.rs`, shared this round)**: `gate`, `whole_body_in_time`,
  `body_most_for`, `kept_for_back`, `plain_for`, `Asker` and `Refusal::response_to` left
  `guard.rs` for `gate.rs` and `refused.rs`; if a change of yours touched them, it belongs there.

## Not yet (part 2's rest, after this stop)

ST-4 (its function in `lifecycle/said.rs`, as the lifecycle builder asks), MS-7, K-40, RUN-12,
UI-27, K-86 (the held first guard's banner), W-4's badge.

## The gate, part 2's first stop

`scripts/check.sh` exits 0 on `74531d2` (`dev/firmware` `e86d931`, the pages lane's part 1, merged
in): formatting, clippy `-D warnings`, **2,124 tests** passed and none failed (wickd 482), the
structure gate (lines written twice: 400; the server's circle row 5), the concept index and
`docs/lifecycle.md` made again. Supply chain: NOT CHECKED (cargo-deny and cargo-audit are not
installed). Board binary: **8,460,848 bytes** (8,430,056 at the ARCH-13 commit before the pages
lane merged; 8,356,664 at part 1's gate). Budget 12,000,000.

Also done at this stop, from the pages lane's needs 1 and 2: UI-26's rest (the password asked
again takes the focus; the handler test asserts it) and BB-L8 in `rows_to_lines` (a list changed
in both its box and its rows goes on as both; `pages::both_the_plain_box_and_the_rows_changed_go_on_together`,
seen failing first), commit `74531d2`.

# Part 2, second stop: ST-4

| id | state | the test's name | commit | what changed, in one line |
|---|---|---|---|---|
| ST-4 | fixed | `state::every_field_of_wick_and_the_lifecycle_is_a_table_or_says_why_not`, `state::every_memory_tables_steps_are_in_its_file_and_its_id_is_its_own`, `state::the_bytes_at_the_cap_move_with_its_parameter`, `state::a_table_copies_at_most_the_rows_asked_for` | `2915a33` | nine memory tables, each declared and counted by its own part under its own lock; `state::memory` is the one list |

The nine tables, by owner: `answers`, `plans`, `endings` (`lifecycle/said.rs`, `said::tables`;
the plans' and endings' sources name `lifecycle.rs` and `lifecycle/endings.rs`, where their steps
are), `sessions` (`Guard::sessions_state`, the one function at the end of `guard.rs`; a session's
id and form token are never copied, its address is Personal), `answer-times`
(`Steady::answer_times_state`), `monitor-histories` (`health::histories_state`),
`auto-check-reports` (`Reports::state`), `graph-readings` and `wrong-passwords` (`wick/speeds.rs`,
`wick/logins.rs`; the address is Personal).

Each count is taken under that part's lock alone, one after another: `memory` never holds two.
The list (`rows` 0) copies no row and asks the machine nothing. Bytes are counted from the
types' sizes and the strings' lengths, so they are close, not exact; `fullest` is given where a
cap bounds the bytes (answers, sessions, answer times, the monitor, endings) and moves with its
parameter (the test moves `answer_times_kept`).

Two fields are a table only for the parts below them: `Wick::life` (the lifecycle's own fields are
listed) and the guard's other lists (tokens, wrong guesses, rates), which the test does not reach
yet: the ticket names `Wick` and `Lifecycle`. **Proposed for ST-5 or a later story**: the
guard's tokens and limiter maps as tables, from the same function's file.

Lines in other lanes' files (rule 3): `server/src/lifecycle.rs` `mod said;` became `pub mod said;`;
`lifecycle/said.rs` lost the two `#[cfg_attr(not(test), expect(dead_code, …))]` lines above
`Said::bytes` and `Said::questions` (the lifecycle builder agreed) and gained the three tables and
`tables` at its end; `guard.rs` gained `SESSIONS` and `Guard::sessions_state` at the end of its code
(the door lane's session code untouched). `docs/engineering/concepts.md`: a row for `state.rs`.

What the state page (ST-6) needs from here: `state::memory(wick, 0)` for the list,
`state::memory(wick, state_rows_shown)` for a table, then `wick_core::state::list` and `table`. The
`expect(dead_code)` on `memory` goes when ST-6 calls it.

## The gate, part 2's second stop

`scripts/check.sh` exits 0 on the merge of `dev/firmware` `1222865` (the door, documents and
firewall lanes) into `2915a33`: **2,142 tests** passed and none failed; the structure gate
unchanged (the circle row 5, lines written twice 400); supply chain NOT CHECKED. Board binary:
**8,484,800 bytes** (8,460,848 at the first stop). Budget 12,000,000.
