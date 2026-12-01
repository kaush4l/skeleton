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
