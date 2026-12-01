# Board wave 1, second part: the rest builder's record

Lane: what the eight wave-1 builders left in files they did not own, all in the server.
Branch `dev/b2-rest`, from `dev/firmware` `2150066`, with `dev/firmware` `c81df48` merged in.
Port 8363, scratch folder `scratchpad/board/rest/`.

| id | state | the test's name | commit | what changed, in one line |
|---|---|---|---|---|
| RUN-1 (the proposal line) | fixed | `lifecycle::many_proposals_leave_every_change_line_in_the_journal` | `5128389` | A proposal is journaled as talk: 400 proposals into a full journal leave every apply and keep line in place (before: none was left) |
| K-1 (the pages' half) | fixed in part | `handler_tests::a_tokens_row_says_whether_it_may_see_who_is_at_home`; `main::a_token_made_on_the_command_line_sees_who_is_at_home_only_when_asked` | `79ded0c` | A token's row on Admin access says "read; sees who is at home (devices, usage)"; `make_token` takes `people`. **Not done:** the form's checkbox (the admin-access job draws the form: machine lane) and `--people` (`cli.rs`): needs 1 and 2 |
| RUN-7 | fixed | `lifecycle::a_home_jobs_first_card_is_drawn_once_per_look` | `4b4a0ee` | Looks outside the lock, each home job's first card kept with its look, the layout check before the lock, the journal tail and drawing after it. ab on `/`: 194 and 215 a second at 1 and 8 clients before; 937 and 4,370 after (4.7 times) |
| BB-L4 | fixed (the server's part) | `handler_tests::an_address_that_names_nothing_is_a_page_for_a_person_and_json_for_an_agent`; `…a_form_with_another_logins_security_token_is_told_so_on_a_page` | `91f066a`, `8daf337` | Two shapes: a page for a person, `{"error"}` under `/api/`, JSON-RPC at `/mcp`; 404 for an address that names nothing (was an empty body or the framework's "can not parse"); the DD-WRT import's refusals are pages. The guard's plain 403 and `backups.rs`'s plain 404: needs 4 |
| UI-10 (rest) | fixed | `lifecycle::keep_says_the_jobs_next_step_when_one_is_left` | `cabed76` | Keep looks again with the kept settings and names what the job's first card newly warns about: "Kept: one more step … Its page says now: chosen, not in use yet: …". Warnings already there before the apply (forced DNS off) are not repeated |
| K-27 (rest) | fixed in part | `handler_tests::a_large_dd_wrt_settings_file_is_read_by_the_import` | `675f833` | `/import/dd-wrt` has `PayloadConfig::new(guard::IMPORT_MOST)`; the form says "Up to 1 MiB of settings is read." Live: 200 KB sent in chunks is read (200); with a Content-Length it is still 413 from `steady.rs`'s head check: need 3 |
| BB-L7 (rest) | fixed | `lifecycle::every_plan_says_how_it_ended_and_a_second_apply_says_which`; `handler_tests::a_form_with_another_logins_security_token_is_told_so_on_a_page` | `cabed76`, `8daf337` | A gone plan says which: replaced, forgotten past `most_plans`, too old, overtaken, kept, undone (why), failed, turned down, or not known since a restart. A wrong CSRF token: "missing, or is not this login's" (`pages::FORGED`, also in `account.rs` and `dropin.rs`) |
| BB-L5 (import impact) | fixed | `handler_tests::an_agents_import_says_each_plans_impact_as_low_or_high` | `8daf337` | The import tool's JSON says `"impact": "low"`/`"high"`, like the MCP tools |
| RUN-6 (Microseconds) | not done | (in the patch) | | Adding `Reading::Microseconds` breaks an exhaustive match in `jobs/health_checks/drops.rs` (machine lane). A tested patch (metric.rs, 3 added lines in drops.rs, steady.rs) is `scratchpad/board/rest/microseconds.patch`: need 5 |
| RQ-M5 (a typed ending) | fixed | `lifecycle::every_plan_says_how_it_ended_and_a_second_apply_says_which` | `cabed76`, `cbb7e18` | `Lifecycle::ended` (`Ended`, `How`, `Dropped`) and `kept_after`, in two lists of 64 (so a flood of replaced plans cannot push out a kept one); the change's page, the double-press check and the undo notice read these. `ending_of`, `kept_since` and the journal's word constants are gone from `pages.rs` |
| docs | done | | `341490e` | `ownership.md`: looks (`Arc`, first card, the tick), plans per asker, a row for endings, the two smaller costs fixed. `working.md`: the proposal line is talk; 4.5's last arrow is the 303 to the change's page, a settled plan only shows it, a refusal is 409; Keep's next step |

Checked on the running simulated program (release, `--dev --mode apply`, port 8363): the ad
block walk as a person (plan, Apply, Keep: "Kept: one more step"); a replaced plan's Apply
(409, "A newer plan for the same job…"); a wrong CSRF token (403 page, the new sentence);
`/nothing`, `/old/tabs/abc` (404 pages), `/api/nothing` (404 JSON), `PUT /mcp` (404 JSON-RPC);
an agent's `import_dd_wrt` (impact `low`); 200 KB of nvram (chunked 200, with a length 413);
`ab` on `/`. Not checkable live in `--dev` (no password): making a token; its handler test does it.

## Decisions to propose

- **P-1 (how a plan ended lives in memory).** `Ended` is not read back from the journal: after a
  restart a change's page says wickd does not know the plan and points at the journal. The
  journal stays the record; the pages stop reading its sentences.
- **P-2 (a job's own next step, typed).** UI-10 is met without job words in the server, by
  comparing the job's first-card warnings before and after. A `Job::next_step(&Settings, &Seen)
  -> Option<String>` in core (empty by default; the blocklist answers it) would make it a
  declaration instead of a reading of the page's badges.

## Glossary rows added

None.

## Needs from others (exact changes)

1. **machine lane, `packages/router/src/jobs/admin_access/mod.rs` `account_page`, the make-token
   form** (K-1): after the `scope` field add
   `Field::new("people", "May see who is at home", "people_tokens (A99, D-10)", "The device list and each device's usage: names, addresses and how much each used. Off: the agent never sees Devices or Usage.", FieldKind::Toggle, "off")`.
   The server already reads `people=on` (`account.rs`) and shows it on the row.
2. **shield lane, `server/src/cli.rs`** (K-1): in `Command::Token` add `people: bool`; in `parse`
   `let mut people = false;` and the arm `"--people" if sub.as_deref() == Some("token") => people = true,`;
   `Some("token") => Command::Token { settings: serve.settings, scope, name, people }`; HELP
   line `wickd token --name <name> --scope <scope> [--people]`. Then in `main.rs` (I agree to
   this edit) the `Command::Token` arm passes `people` in place of `false`.
3. **`server/src/steady.rs` `head_problem`** (K-27): the Content-Length check uses
   `let most = if req.method() == Method::POST && req.path() == crate::dropin::PATH { self.body_most.max(crate::guard::IMPORT_MOST) } else { self.body_most };`
   (the guard still cuts a non-owner's body at `request_limit_kib`).
4. **door lane, `server/src/guard.rs` `Refusal::response_to`** (BB-L4): a `Plain` refusal of a
   person's page (not `/api/`, not `/mcp`) as a page, like `pages::nothing_here`; and
   **`server/src/backups.rs`, `new_end.rs`, `monitor.rs`** (BB-L4, BB-L7): their refusals as
   pages, with `crate::pages::FORGED` for a missing or wrong token.
5. **machine lane, `packages/router/src/jobs/health_checks/drops.rs`** (RUN-6): with
   `Reading::Microseconds` in core, `Unit` gains `Microseconds`, `Unit::of` gains
   `R::Microseconds(n) => (Some(Unit::Microseconds), Some(*n)),` and `Unit::reading` gains
   `Unit::Microseconds => R::Microseconds(value),`. The whole change, tested (every workspace
   test passes with it), is `scratchpad/board/rest/microseconds.patch`; the lead may apply it
   as one commit.

## Seen for other lanes or the architect

- name-lookup and health-checks plan a step with no change at all ("Check and write the name
  server's settings…", "Arm 0 health check(s)…") on the simulated board: a plan for unchanged
  settings should be empty.
- The Status page still re-runs every home job's look under the lock once per
  `look_cache_seconds` (`take_look` replays the answers there); a look's parse could also run
  in the copy.

## Structure test

After merging `dev/firmware`: `lifecycle.rs` was NEW over 1,500 lines (the endings record):
the ending types and their methods moved to `server/src/lifecycle/endings.rs` (the same
module, no circle). `pages::draw` fell to 100 lines: its KNOWN row is deleted (DONE). No row
added or raised.

## The gate

`scripts/check.sh` exit 0 at `cbb7e18`: fmt, clippy `-D warnings`, 1,918 tests passed, 0
failed (supply chain not checked: cargo-deny and cargo-audit are not installed). Board binary:
8,102,376 bytes before (`dev/firmware` at `eb716bf`, the structure lane's record), 8,123,808
after; budget 12,000,000.
