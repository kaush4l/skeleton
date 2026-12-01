# Wave 4, lifecycle lane (second round): one answer per question

Branch `dev/b4-lifecycle`, from `dev/firmware` `5b75f6d`, merged up to `5f07eb1`. Files owned:
`server/src/lifecycle.rs` and `server/src/lifecycle/`, `boot.rs`, `schedule.rs`, `look.rs`;
`packages/router/src/concept.rs`, `applier.rs`; `core/src/keep.rs`, `job.rs`, `plan.rs`. Every fix
has a test that failed before it, except where the row says why it could not.

## Part 1

| id | state | the test | commit | what changed |
|---|---|---|---|---|
| UI-14 (the lifecycle's line) | fixed | `the_owner_can_turn_down_an_agents_waiting_plan_and_the_journal_names_the_agent` (failed before: "to change wireless-network") | `6a7d7c8` | Turning down an agent's plan names the job by its title |
| K-11 | fixed | `a_plan_that_hides_a_line_says_why_once` | `4f4c5d4` | When a file line of a plan shows "(hidden)", "What changes" has one row saying what is hidden and that it is never shown; a plan that hides nothing has none |
| ARCH-17 | fixed | `a_full_refresh_runs_each_program_once_and_keeps_each_answer_once` (failed before: 192 runs, 619,910 bytes); six in `lifecycle::said::tests`; `the_glance_asks_nothing_a_look_read_lately` | `de2ba94`, `fcd31ad` | `lifecycle/said.rs`: one answer per question, its age and its askers, counted under `ANSWERS_KEPT_MOST`; a job's look holds pointers to those answers (core's `Answers` by `Arc`, `Concept::look_shared`); the glance reads through it |
| K-56 | fixed | `a_plan_is_made_from_a_fresh_look` (failed before: the timetable's target job was not read again) | `de2ba94` | A plan reads in a round of its own; the jobs a timetable line names are looked at in that round |
| W-3 | fixed, but the age is not on the page | `the_last_survey_stays_on_a_page_after_the_kernel_forgets_it` | `e6e9e6f` | A page asking while `iw dev <radio> scan dump` is empty gets the last survey that named networks, up to `SURVEY_KEPT` (5 min); a plan never does; a change does not forget it |
| take_look's copy; the Status page's second look (`b2-rest.md`, seen) | fixed with ARCH-17 | none can fail: the replay ran no program, so only time shows it; the take_look tests hold the behaviour | `de2ba94` | The copy that looked outside the lock takes the job's place; nothing is replayed or parsed again under the lock |

### The numbers ARCH-17 asked for

On the recorded board (`Simulated::showcase`), `look_cache_seconds` 2, every job looked at once
(a full refresh), counted by a machine that writes down each question:

| | before (`5b75f6d`) | after |
|---|---|---|
| program runs for a full refresh | 192 | 83 |
| different programs among them | 83 | 83 |
| bytes of answers kept | 619,910 | 137,761 |
| bytes of different answers | 134,974 | 137,761 (the refused questions' sentences now count) |
| a job's look whose questions other looks asked within `look_cache_seconds` (the Wi-Fi) | 11 programs | 0 |
| machine reads of the glance drawn after its page's looks | 4 (2 programs, 2 files) | 0 |

The architect's harness counted 174 and 67 at `c16fc7f` from each way's own look; the
lifecycle's look also asks the ways beside (a handover's) and, on a first look, the others, which
the 192 includes.

## Decisions to propose

- **P-24** (the architect's, built here): one answer per question, as written in
  `swarm-architect-2.md` section 5. Built: the store, its cap, its askers, its age; a page's terms
  and a plan's round. Not built: "parsed at most once" (below).
- **P-1.** An answer about the air (a radio's last survey) is kept for pages `SURVEY_KEPT` after the
  kernel forgets it, is not forgotten by a change, and never reaches a plan.

## Glossary rows added

None: no new word reaches a page. ("What the machine said" is the module's own name; the state
view will name its table.)

## Not done, and why

- **Parsed once** (RQ-M1, RQ-H3; the last clause of P-24). Each job still parses the shared answer
  in its own `Way::see`. A parsed form hanging off the answer needs every way that reads the
  ruleset or the addresses to ask for it: twenty-odd way files in the job lanes (the sweep).
- **W-3's age on the page.** The answer comes back with when it was read, but a job sees only
  `Answers`; the Wi-Fi page saying "heard 4 min ago" needs the age carried to the job (core) and a
  line in `jobs/wireless_network/` (not this lane's).
- **The cap as a parameter.** `ANSWERS_KEPT_MOST` (2 MiB) and `SURVEY_KEPT` (5 min) are named
  constants: a parameter lives in `config.rs` (steady's). Needs 1.

## Lines changed in other lanes' files (the planner's rule 3)

- `server/src/pages.rs:325`: `crate::look::glance_ways(&life)` became
  `crate::look::glance_ways(&life, wick.now())` (the glance's signature took the time), in the
  last commit after merging `dev/firmware`.
- `docs/engineering/concepts.md`, section 4: the lifecycle row no longer names `LookOrder`,
  `Looked`; a row for `server/src/lifecycle/said.rs` (the documents test asks one per module).

## Needs from others

1. **steady, `server/src/config.rs`**: two parameters for P-25's table, then `Rules` carries them
   and `Lifecycle::begin` passes the first to `Said::new`:
   `answers_kept_most_kib` ("Keep what the machine said up to", KiB, default 2048, 64 to 65536;
   help: "What wickd keeps of the machine's answers, one per question, for the pages to reuse.
   Past it the oldest are let go first.") and `survey_kept_minutes` ("Show the last survey for",
   minutes, default 5, 0 to 30). Until then the two constants in `lifecycle/said.rs` hold.
2. **steady, ST-4**: the state view reads `Lifecycle::said()` (an `Arc`, under its own lock, never
   the lifecycle's) and `Said::questions(now)` (question, bytes, age, askers; never the answer)
   and `Said::bytes()` beside `ANSWERS_KEPT_MOST`. When it calls them it removes the two
   `#[cfg_attr(not(test), expect(dead_code, …))]` lines above them (I agree to that edit).
3. **documents, `docs/engineering/ownership.md`**: line 74 "one look per job: Arc<Answers> and its
   first card" → "one look per job: Arc<Answers> pointing at the answers kept once per question
   (`Said`), and its first card"; the row at line 99 gains "the answers themselves: `Said`,
   once per question, let go by the tick, forgotten after any change, under
   `ANSWERS_KEPT_MOST`"; line 359: `take_look` no longer passes recorded answers, it puts the copy
   in the job's place; line 402: "one copy per job looked at" is now one per question (137,761
   bytes on the recorded board). `docs/engineering/working.md` line 230: `LookOrder::run` asks
   through `Said` (an answer another look read within `look_cache_seconds` is not asked again).

## Seen for other lanes and the architect

- `lifecycle.rs` stands at about 1,490 lines outside its tests (the limit 1,500). ARCH-3 moves
  the change in flight out and makes room; until then any line added here must be paid for.
- The store makes the state view's machine tables cheap: a table's "how old" is `Question::age`.

## The code rule's nine numbers (`WICK_PRINT_STRUCTURE=1`)

Rows over a limit, before (`5b75f6d`) and after part 1 (the same): functions over 100 lines 11,
files over 1,500 lines 3, nesting over 6 levels 9, circles 1 (26 modules), two steps in one function
1, lines written twice 500 (no copy over 20 lines), ways out of order 11, lines across a layer 20,
commands run outside the applier 5, functions driving the lifecycle from outside 6. No row added;
`lifecycle/said.rs`'s `ask` was kept under the "two lifecycle verbs" rule by naming its private
step `remember`, and `lifecycle.rs` under 1,500 lines by moving the look order into `said.rs`.

## The gate, part 1

`scripts/check.sh` exits 0 on `fcd31ad` (dev/firmware `5f07eb1` merged); supply chain NOT CHECKED
(cargo-deny and cargo-audit not installed). Tests: 2,043 passed in all (wickd 435, wick-router
1,463, core 125, the concept index 17, the rest). Board binary: 8,307,416 bytes before (built at
`5f07eb1`), 8,324,128 after (+16,712; budget 12,000,000, aim 10,000,000).

## Part 2

Merged `dev/firmware` at `ee02c86`, `5a93cf5` and `ac55108`.

| id | state | the test | commit | what changed |
|---|---|---|---|---|
| ARCH-3, RQ-M3's rest (P-1) | fixed | `keep::tests::the_keeper_holds_the_change_while_it_waits_and_hands_it_back_once`; `a_panic_during_undo_leaves_the_keeper_and_the_change_in_flight_agreeing` (now: the keeper is not left undoing) | `64d2de9` | `Keeper<T>` holds the change in flight in its Waiting state; Keep and Undo hand it back in the order; `Lifecycle::in_flight` and `undo_now`'s "nothing to undo" branch are gone |
| ARCH-3, one road for wickd's own changes | fixed | the boot and schedule tests, unchanged, pass through it | `4d6f766` | `Lifecycle::apply_and_keep` (plan, the actor's own check, apply, keep) answers `ByItself`; boot's `put_back` and the clock's `run` use it; `differs_from_kept` for the watched jobs |
| RQ-M5's last place | fixed | `a_settings_file_that_cannot_be_used_leaves_only_that_job_out_at_boot`, `one_table_that_will_not_load_does_not_stop_the_others` (values added) | `4d6f766` | `boot::apply_kept` returns `KeptBack` (a `JobBack { job, came, says }` per job; `Came`: back, nothing kept, left out, failed); `apply_kept_once` counts from it |
| ARCH-3, one door outside a plan (P-2) | fixed, four of five places | the structure test's rule 9 (four KNOWN rows deleted) | `410a885` | `lifecycle::outside_a_plan(machine, OutsideAPlan, way, command)`: health results, admin names, a shown tunnel end, a due note; each may only write or only remove. The fifth (`boot.rs` `run`, line 282) is under `put_back_guard`, the install lane's now: its row stays |
| ARCH-3, room | done | | `54ed0ae` | the secret-hiding helpers moved to `lifecycle/hidden.rs` as they are |
| ARCH-12 | fixed | `standing::tests::the_lifecycle_knows_no_timetable` | `8298938` | `lifecycle/standing.rs` holds the standing approvals (`Standing`, `Approval`, `Shape`, `fits`); the runner hands in how its settings say the orders (`schedule::lines`); lifecycle.rs no longer uses schedule.rs, which ends that circle |
| BB-16 | fixed | `a_way_not_in_use_checks_its_own_shapes` (failed before: `cable_mac = "zz"` taken) | `f8e9a45` | each way beside the active one runs its own take and check on the values typed for it; only problems about those values count |
| K-52 | fixed | `the_server_keeps_no_list_of_job_ids_of_its_own` (mended; it failed on structure.rs, a test-only file, once it read past the first `#[cfg(test)]`) | `876559d` | reads each file up to its tests module, so main.rs is read; skips test-only files; its job-module half goes (the structure test's rule 8 holds it) |
| W-4 | fixed in the runner and the schedules page; the Wi-Fi's word and the banner are needs | `schedule::tests::a_checks_news_reads_as_news_not_as_a_failure` | `b88b1ee` | core `Problem::news`; `ByItself::Told`; "checked, and its job tells you: …", kept as news (`Standing::tell_news`), badged "news" |
| K-71, UI-28 | fixed | `a_new_warning_that_is_no_step_is_not_called_one` (failed before: "Gatekeeper says now: could not read…"); `keep_says_the_jobs_next_step_when_one_is_left` | `6de283f` | core `Job::next_step` (None by default), answered by the blocklist from its one shield state; Keep says "has one more step" only for it; a new warning is "Its page now says: …" with `How::Kept { next: None }` |
| UI-25 (steady's need 3), BB-15's skin (need 6) | fixed | `an_agent_must_pause_between_its_changes` (the advice), `look::tests::an_unknown_skin_is_a_page_not_plain_text` | `ececf97` | the pause refusal names `"tuning": {"agent_apply_pause_seconds": 300}`; `/skins/<unknown>.css` is the bare refusal page |
| K-72 | not done | | | left out: see "K-72, for the security department" |

What ARCH-3 does not do: the keep and undo tests still run through `Lifecycle` (the keeper's own
tests hold the held change; the glue around it, saving settings and the undo record, is still
`Lifecycle`'s). A module that holds the keeper, the applied record and the pending file with four
verbs needs `save` and the endings moved with it; that is the next cut.

### K-72, for the security department (not built)

Today an approval binds each file a standing order writes by its path and a hash of its whole
content (`standing::shape_of`: `write <path> (content <blake2b-128>)`); a run whose file differs by
one byte is not run. K-72 asks for a file bound by its shape: some values in it named as places that
may differ (an address dynamic DNS writes into its request). The clean form: the way marks each
such value on the command (`Command::WriteFile` gains `places`, as it has `secrets`), and the
approval hashes the content with each marked value replaced by its place's name. What an approval
would bind after: the path, the content outside the marked places, and how many places and which
names; not the values in them. What that loosens: whoever controls the value written there (the
machine's own address, read at run time) chooses it, unchecked by the owner's approval. It changes
`Command` (core), every match on `WriteFile` in the router and server, the hosting job (security's
folder) and the approval's hash; it was not clean beside the rest, so it is left for a lane after
security's view.

## Lines changed in other lanes' files in part 2 (rule 3)

- `server/src/main.rs` `apply_kept_once`: the two lines that print the said lines and count
  failures now read `said.lines()` and `said.not_back()`; `keep_approvals_in(…,
  crate::schedule::lines)`.
- `server/src/health.rs:105`, `listen.rs:79`, `new_end.rs:159`: the one call each became
  `crate::lifecycle::outside_a_plan(…, OutsideAPlan::…, …)` (rustfmt wraps each over a few lines).
- `server/src/pages.rs`: `life.standing().note()` (the banner), `schedule::status(life.standing(),
  &recent)` and `life.standing_mut().clear_note()` (the schedules page).
- `server/src/places.rs` 244 and 273: `schedule::lines` and `schedule::run` in place of
  `schedule::approvals` and `schedule::fits`; `docs/lifecycle.md` made again.
- `server/src/structure.rs`: KNOWN rows deleted, none added: RunsACommand for health, listen,
  new_end, schedule; DrivesTheLifecycle for boot `put_back`, boot `put_back_watched`, schedule
  `run`; FunctionLength for the blocklist's `shield_card`.
- `docs/engineering/concepts.md`, section 4: rows for `lifecycle/hidden.rs` and
  `lifecycle/standing.rs`; the runner's row names `schedule::lines`.
- `packages/router/src/jobs/blocklist/mod.rs` (free now): `shield_state` and `next_step`.

## boot.rs, for the install lane's merge

Changed: the `use crate::lifecycle` line (88); new `Came`, `JobBack`, `KeptBack` (158 to 200);
`apply_kept` (202 to 256) and the new `guard_came` (259); `put_back_table` (293); `put_back_watched`'s
loop (406 to 420); `put_back` (425); the tests' import line and two tests' value lines; K-52's test
(1065 on). Not touched: `put_back_guard`, `run`, `table_way`, `load`, `take_the_first_guard_down`,
`guard_on_machine`.

## Needs from others (part 2)

1. **ARCH-1 lane, `packages/router/src/jobs/wireless_network/mod.rs`** `check_for_better_channel`:
   `vec![Problem::about("channel_check", says)]` becomes `vec![Problem::news("channel_check", says)]`
   for the "better channel" sentence only (the iw phy failure stays `about`), so a schedule's check
   reads as news (W-4).
2. **steady, `server/src/pages.rs:313`** (the banner): `Node::badge("a schedule did not run",
   Status::Warning)` becomes, when `life.standing().note_is_news()`, `Node::badge("news from a
   schedule", Status::Neutral)` (W-4).
3. **ARCH-1 lane, the Wi-Fi job** (W-3's age): when the survey shown is older than the look, a row
   "Heard N min ago (the kernel forgot it; wickd keeps the last survey 5 minutes)". It needs the
   answer's age at the job: core `Answers` would carry `when` beside each answer (this lane's
   `job.rs`, a follow-up), and the job's page row reads it.
4. **steady, ST-4**: lifecycle.rs stands at its limit (1,500 counted lines). The function ST-4 adds
   needs room: the next cut of ARCH-3 (the keep glue into its module) gives it; until then ST-4's
   function can live in `lifecycle/said.rs` beside `Said` (it reads only the store).
- `server/src/install.rs` (the helper lane's test, 1379): `apply_kept(…).lines()`.

## The code rule's nine numbers after part 2

Rows over a limit (after the merges of `dev/firmware`, which moved some by themselves): functions
over 100 lines 10, files over 1,500 lines 3, nesting 8, circles 1 (still 26 modules: the
lifecycle-schedule pair is gone, the circle through `main.rs` stays), two steps 1, lines written
twice 356, ways out of order 8, lines across a layer 20, commands run outside the applier 1 (the
boot row under the install lane's function), functions driving the lifecycle from outside 3
(`pages::act`, `mcp::propose`, `mcp::keep_or_undo`: other lanes' files). This part deleted eight
rows and added none.

## The gate, part 2

`scripts/check.sh` exits 0 on `a88dc46` (dev/firmware `ac55108` merged); supply chain NOT CHECKED.
Tests: 2,106 passed. Board binary: 8,324,128 bytes at the end of part 1, 8,418,704 now (+94,576,
with three merges of `dev/firmware` in between; budget 12,000,000, aim 10,000,000).
