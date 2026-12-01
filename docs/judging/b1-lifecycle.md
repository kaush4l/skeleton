# Wave 1, lifecycle lane: the life of a change (look, plan, apply, keep, undo)

Branch `dev/b1-lifecycle`, from `dev/firmware` `044ec8c` (merged up to `8437f28`, documents only).
Files owned: `server/src/lifecycle.rs`; `packages/router/src/concept.rs`, `applier.rs`; one added
function in `registry.rs` (`registry::one`). Every fix has a test that failed before it (seen
failing at 13:05, before any fix), except where the row says why it could not.

| id | state | the test | commit | what changed |
|---|---|---|---|---|
| RQ-H4 | fixed | `the_tick_lets_go_of_old_looks_and_plans_past_their_lifetime`, `a_newer_plan_for_the_same_job_by_the_same_asker_replaces_the_older` (both failed before); `pages_share_the_cached_look_instead_of_copying_it` (new API) | `256f3f0` | The tick lets go of looks past `look_cache_seconds` (a handed-in look waits 30 s at most) and plans past `plan_lifetime_minutes`; one plan per job and asker; `Arc<Answers>` in the cache and `Arc<Proposal>` in `Planned`, so pages and MCP share them; the look beside the active way and the pending record no longer copy what they read |
| RQ-M2 | fixed | `a_look_ordered_before_an_apply_is_not_used_after_it` | `939a0f7` | A counter of forgettings travels with each look order; `take_look` drops a look ordered before the last change |
| RQ-M3 | fixed, in part | `a_panic_during_undo_leaves_the_keeper_and_the_change_in_flight_agreeing` (failed before: the keeper stayed in Undoing with nothing in flight); `only_a_plan_changes_the_machine_except_the_places_named_here` (the rule) | `c788d48` | Keep and undo run under `catch_unwind`, undone from the record on a panic (applying off if that panics too); a refused `Applied` undoes at once; `panic = "abort"` is a compile error; the rule and its test. Not here: the keeper holding the change by type (P-1), the five places outside a plan (Needs) |
| RQ-M5 | fixed, the lifecycle's half | `the_last_undo_is_kept_as_a_value_with_its_cause` (new API) | `a39c539` | `Lifecycle::last_undo() -> Option<&LastUndo>`, set wherever a change is undone, the start's recovery included |
| BB-M1 | fixed | `a_badly_shaped_value_for_a_way_not_in_use_is_refused_not_dropped` (failed before: `uplink: cable_mac = "a\0b" was taken`) | `70ad98d` | A value for a way-beside field that is not the drawn one is checked for shape; a wrong one is a problem, a right one still unused |
| SEC-7 | fixed | `many_proposals_of_an_agent_leave_the_owners_plan_in_place` | `4d2421a` | `most_plans` is per asker: a new plan forgets that asker's own oldest, never another's |
| UI-9 | fixed in the lifecycle; the page waits for the door lane | `a_password_only_change_has_one_row_in_what_changes_with_the_value_hidden` (failed before: no row) | `9d84d4b` | `Lifecycle::setting_changes(plan)`: the form's rows plus one per changed secret, "(hidden)" to "changed (hidden)"; the secret walk checks these rows too. The table is made in `pages.rs` and `mcp.rs` (Needs) |
| RQ-L2 | fixed | `every_built_job_can_be_built_alone_by_its_id` (new API, so it could not fail before) | `712b2e7` | `registry::one(id)`; `order_look` and the plan's form use it; `Concept::way()` asks the active way directly |

### The last undo, for the door lane (RQ-M5)

`Lifecycle::last_undo(&self) -> Option<&LastUndo>`, in `server/src/lifecycle.rs`:

```rust
pub struct LastUndo { pub plan: String, pub job: String, pub when: String, pub cause: UndoCause, pub complete: bool }
pub enum UndoCause { Asked(Actor), NoKeepInTime { window_seconds: u64 }, StepFailed, KeepFailed, Panicked, StoppedBeforeKeep }
// UndoCause::by_itself(self) -> bool: false only for Asked(Actor::Owner)
// UndoCause::says(self) -> String: the journal's words after "undo, because "
```

`when` is the journal's UTC time (`journal::utc_timestamp`), so the cookie comparison in
`pages.rs` stays as it is. It lives in memory: after a restart the first value is the recovery's
(`StoppedBeforeKeep`), and an older undo is gone (P-3).

## Decisions to propose

- **P-1.** core's `Keeper` holds the change in flight inside its `Waiting` state (`Keeper<T>`), so the
  keeper and the in-flight change cannot disagree by type (the rest of RQ-M3; `core/src/keep.rs`).
- **P-2.** One door for the machine outside a plan: `Lifecycle::outside_a_plan(why: OutsideAPlan, way,
  command)`, a typed reason per place, checked against the way's declaration and journaled where the
  place says. Then `Lifecycle::machine()` can give a read-only handle (look, has, name), and the
  rule's list shrinks to the root helper.
- **P-3.** Keep `LastUndo` in the state folder (owner-only), so the "undone by itself" notice survives
  a restart as the journal-read one does today.

## Glossary rows added

None: no new word reaches a page.

## Needs from others

- **door lane, `server/src/pages.rs` `plan_page`** (UI-9, RQ-L2): replace the two lines
  `let before = life.concept(&job)…; let after = fields_after(&job, proposal.settings())…;` and
  `changes_card(&changed_fields(&before, &after), &files)` with
  `changes_card(&life.setting_changes(&id), &files)`; then remove `pages::fields_after` (its test at
  the old line 1809 can call `setting_changes`).
- **door lane, `server/src/mcp.rs` `what_changes`**: `(life.setting_changes(plan_id), files)` in
  place of the `before`/`after`/`changed_fields` lines.
- **door lane, `server/src/pages.rs`** (RQ-M5): `last_undo_by_itself(&wick.journal.recent(…))` becomes
  `life.last_undo().filter(|u| u.cause.by_itself())`, with `why: u.cause.says()`.
  **`server/src/main.rs:564`**: count what `apply-kept` could not put back from its typed results
  and `life.last_undo()`, not from lines holding "undone" or "could not".
- **Whoever lands the three changes above** removes the `#[cfg_attr(not(test), expect(dead_code, …))]`
  lines above `setting_changes`, `last_undo` and `UndoCause::by_itself` in `lifecycle.rs` (the build
  says so: an unused expectation fails `-D warnings`). I agree to that edit in my file.
- **door lane, `server/src/config.rs` `MOST_PLANS.help`** (SEC-7, RQ-H4): "How many shown plans each
  asker (the owner, each agent token) keeps for Apply. A newer plan for the same job replaces that
  asker's older one; past this number the asker's own oldest is forgotten first." Then
  `WICK_WRITE_DOCS=1 cargo test -p wick-router --test every_concept_is_explained`, and `README.md`'s
  `most_plans` row: "Shown plans kept for Apply, per asker."
- **shield lane, `server/src/boot.rs:225`** and **the owner of `server/src/health.rs:103`** (RQ-M3):
  both write on the machine outside a plan (`nft -f` of a kept table; the health results file).
  With P-2 each line becomes `life.outside_a_plan(OutsideAPlan::PutBackKeptTable, way, command)` and
  `…HealthResults…`; until then they stay named "to move" in the rule's test.
- **docs lane, `docs/engineering/ownership.md`**: rows for `looked` and `plans` (now `Arc` shared, let
  go by the tick, `most_plans` per asker, one per job and asker); the two "smaller costs" bullets
  (both fixed: `Arc<Answers>`, `registry::one`); `working.md` line 286 ("at most `most_plans` per
  asker; a newer plan for the same job replaces the asker's older one").

## Seen for other lanes and the architect

- Three more places change the machine outside a plan: `listen.rs:79` (the admin names file),
  `new_end.rs:148` (a shown tunnel end's file), `schedule.rs:321` (a removed line's timer). All are
  named in the rule's test.
- `pages.rs:460`: the status page still clones the whole layout (the rest of RQ-L2).
- `registry::find_way` still builds all 29 jobs (only on recovery); `registry.rs` takes added lines
  only, so it was left; it could call `one`.
- `take_look` copies each recorded answer once into the job's look (core's `Answers` has no
  `remove`); the copy is dropped at once, so it raises the peak, not what is kept.
- RUN-1 (journal growth while plans are made): every `propose` still writes one journal line.

## The gate

`scripts/check.sh` exits 0 on `9bbbb63` (dev/firmware merged) and on this record's commit; supply
chain NOT CHECKED (cargo-deny and cargo-audit not installed, OW-4). Tests: wickd
309 (was 299 at the branch point: +10), wick-router 1,369 (+1), core 116, the concept index 5.
Board binary: 7,821,304 bytes before (at `044ec8c`), 7,848,248 after (+26,944; budget 12,000,000, aim 10,000,000).
