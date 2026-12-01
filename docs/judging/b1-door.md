# Board wave 1: the door builder's record

Lane: who gets in and what they may do (logging in, tokens, the agents' door, the API, the
journal). Branch `dev/b1-door`, from `dev/firmware` `8437f28`, with `dev/firmware` merged in
twice (`daa6919`, then the documents merge). Port 8358, scratch folder `scratchpad/board/door/`.

| id | state | the test's name | commit | what changed, in one line |
|---|---|---|---|---|
| RUN-1 | fixed (journal side) | `journal::a_flood_of_plan_lines_into_a_full_journal_stays_bounded`; `a_flood_of_lines_that_change_nothing_cannot_push_out_what_changed` | `446e0e0` | A full journal weighs each line by its `Kind`: talk is counted, door lines may grow the newest file by half its size, changes by a whole size (past that the oldest file goes early, said in a line); never past `(kept + 1) x 2 x most`. Proposals become talk with one line in `lifecycle.rs` (needs, 1) |
| BB-M5 | fixed | `journal::with_the_journal_full_of_talk_wrong_passwords_are_still_written` | `446e0e0` | Agent calls (`mcp.rs`) and auto check reports are talk; wrong passwords (no plan = door) are still written |
| RQ-L4 | fixed (with RUN-1) | as RUN-1 | `446e0e0` | Same rule: 10,000 talk lines into a full journal leave it under `(kept + 1) x most` plus one line |
| RUN-2 | fixed | `journal::a_check_goes_on_from_where_the_last_one_ended` | `a879f01` | `Journal::check` goes on from the last whole line it checked: 30,000 lines checked, one added, **1 hash** (was 30,000); every file again on a changed put-aside file, a shrunk file, a break, or `FULL_CHECK_EVERY` (60 s, A159). No change in `pages.rs` or `lifecycle.rs` was needed |
| BB-H1 | fixed | `guard::a_token_is_hashed_once_then_known_by_its_proof_until_revoked` | `2ed53ce` | A right token is hashed once; later calls compare a BLAKE2b keyed proof (random key, never written), one per accepted token, gone on revoke: 5 calls, **1 Argon2 run** (was 5) |
| BB-2 | fixed | `guard::a_stranger_spending_the_shared_bucket_cannot_keep_the_owner_out` | `4acc4c2` | Two buckets (addresses that guessed wrong; clean addresses) and none for an address the right password came from |
| BB-3, SEC-8 | fixed | `auto_check::a_check_asked_for_within_the_spacing_answers_with_the_last_report` | `1058f5e` | `run_in_server` holds the rule for every caller: one at a time, and within `auto_check_spacing_seconds` (new, 60 s) the last report answers: 200 asks, **1 run** |
| K-1 | fixed | `mcp::who_is_at_home_is_shown_only_to_a_token_the_owner_let_see_it`; `api::a_token_reads_the_device_list_only_with_the_owners_word` | `68a39fa` | Devices and Usage (`registry::SHOWS_PEOPLE`) need the token in `people_tokens`, set when the owner makes it, cleared on revoke; each read is a door line; MCP and `/api/jobs` both |
| BB-8 | moved | | | The login handler is in `pages.rs`: the lead gave it to the flow builder |
| BB-9 | fixed | `guard::with_no_origin_a_foreign_referer_on_a_post_is_refused` | `6163334` | No Origin on a non-GET: a Referer must be this router's own page |
| UI-11 | fixed (guard part) | `guard::the_login_redirect_carries_only_wickds_own_page` | `91a7b13` | `/login?next=<path>` for wickd's own paths only (`guard::own_page`); the login handler's part is the flow builder's |
| UI-12 (rest) | fixed | `guard::only_the_import_form_is_kept_for_back` | `c5e7522` | The import form's GET page is `private, no-cache` (Back keeps the pasted text). Safe: it holds nothing secret until posted (its form token is tied to the session this browser already holds), only this browser keeps it, and it is asked for again each time; the POST's answer stays `no-store` |
| UI-19 | fixed | `lifecycle::the_owner_can_turn_down_an_agents_waiting_plan_and_the_journal_names_the_agent` | `cb6bd4a` | The lifecycle keeps turned-down plans for their lifetime (at most 64); an agent's apply hears "The owner turned this plan down; nothing ran." |
| BB-M3 | fixed | `text::a_long_text_is_cut_at_a_whole_word_and_says_so_and_wicks_own_sentences_are_not` | `ed2f89a` | A cut ends at a word with "…"; problems and refusals use `clean_sentence` (2,000) |
| BB-L2 | fixed | `mcp::an_agents_call_is_held_to_its_schema_and_every_refusal_says_why` | `ed2f89a` | true/false and fractions refused with what to send; schema `["string", "integer"]` |
| BB-L3 | fixed, one part not done | same test | `ed2f89a` | Patterns, lengths, `maxProperties` checked from the constants the schema prints. **Not done:** `outputSchema` (seven schemas to write and keep true; see below) |
| BB-L4 | not done | | | Of the five shapes only the MCP 429 was in my files (fixed by the web lane). The rest are `main.rs` (default 404, the framework's path error) and `pages.rs` (a forged form's full page beside the guard's plain 403): needs, 5 |
| BB-L5 | fixed | `mcp::an_agents_call_is_held_to_its_schema_and_every_refusal_says_why` | `ed2f89a` | `what_changes.settings[].label`; impact `low`/`high`. Field `kind`/`level` stay core's enum names (core) |
| BB-L7 | fixed (my two of four) | `mcp::a_body_that_is_not_one_object_is_told_what_it_is` | `ed2f89a` | A string, number or null body is told it must be one object; a too-large id that it must fit 64 bits. The plan reason (`lifecycle.rs`) and the CSRF wording (`pages.rs`): needs, 6 |
| BB-L9 | fixed | `mcp::an_agents_call_is_held_to_its_schema_and_every_refusal_says_why` | `ed2f89a` | A refused call's line carries its reason or the plan's problems |
| BB-12 | fixed | `tls::the_certificate_wickd_makes_lives_ten_years_and_serves_web_pages_only` | `d3d5814` | Ten years from the day made, CA:FALSE, digitalSignature, serverAuth |
| K-27 | fixed (guard part) | `guard::only_the_owners_import_may_be_larger_than_the_request_limit` | `a83fc12`, `263a4a7` | The importer's limit should be its own: `IMPORT_MOST` = `nvram::LARGEST_INPUT` (1 MiB) + 64 KiB of form, for a logged-in owner's POST to `/import/dd-wrt` only. Its route's extractor: needs, 2 |

Also done, asked by the lead: `pages::fields_after` deleted (no caller left); `mcp.rs` uses `life.setting_changes` (UI-9, the lifecycle's
need) and the `expect(dead_code)` above it in `lifecycle.rs` is gone; `MOST_PLANS.help` and
README say plans are per asker (SEC-7) (`1cb0f3c`); `mcp.rs`'s header names seven tools (DOC-4).

How each was seen failing: RUN-1 test 1,630,000 bytes against a bound of 26,976; BB-M5 the
wrong password absent after 1,200 look lines; RUN-2 30,000 hashes for one new line; BB-H1 5
Argon2 runs for 5 calls; BB-2 `Busy { seconds: 57 }` for the owner's right password; K-1 the
device table in a read token's answer; BB-9 200 for a foreign Referer; BB-12 no serverAuth
OID. BB-3, BB-M3, BB-L2/3/5/7/9, UI-11 and K-27 changed an interface, so the old code could not
run the new test; the tickets' own evidence stands for the failure.

## Decisions to propose

- **P-1 (journal kinds).** Every journal line is talk, door or change (`journal::Kind`); when
  full, talk is counted, door lines get half a file of reserve, changes a whole file and then
  the oldest file goes early with a line saying so. `note(plan, …)` keeps its meaning (no plan =
  door, a plan = change). Extends A65/O7.
- **P-2 (the chain check goes on).** A159 holds by a whole walk at least every 60 s; between
  them a check reads only lines written since.
- **P-3 (token proof).** A token is Argon2-checked once per process; then a keyed BLAKE2b proof.
- **P-4 (who is at home).** An agent sees Devices and Usage only with `people_tokens` (A99, D-10).
- **P-5 (auto check spacing).** `auto_check_spacing_seconds` spaces every check, however started.
- **P-6 (login buckets).** Clean addresses have their own bucket; a known-good address none.
  Brute force from failing addresses keeps its 20 a minute; fresh addresses add at most as many
  again, and each address is clean only once until forgotten.

## Glossary rows added

who is at home; talk, door, change (a journal line's kind); token proof; auto check spacing.

## Needs from others (exact changes)

1. **lifecycle** (`server/src/lifecycle.rs`, `propose`, the line `let _ = self.journal.note(&plan_id, &note);`):
   `let _ = self.journal.note_as(wick_router::journal::Kind::Talk, &plan_id, &note);`
   Without it a proposal is a change line: the journal stays bounded (`(kept + 1) x 2 x most`),
   but a soak of proposals makes the oldest file go early. This is the line that grew the soak.
2. **flow** (`server/src/dropin.rs` `routes`): give the upload route its own extractor limit,
   `config.service(web::resource(PATH).app_data(web::PayloadConfig::new(crate::guard::IMPORT_MOST)).route(web::post().to(upload)))`
   (keep the GET), and the form's sentence becomes "Up to 1 MiB of settings is read."
3. (UI-11) done by the flow builder: `pages::after_login` honours `next`; the guard sends
   only wickd's own path (no query), and `guard::own_page` is the stricter check.
4. **machine** (`packages/router/src/jobs/admin_access`, the make-token form): a checkbox
   `people` ("May see who is at home: the device list and each device's usage"), default off;
   and its token rows may show it from `people_tokens`. `wickd token --people` (`cli.rs`,
   `main.rs::make_token`) for the command line. Until then no token can see those pages.
5. **steady/flow** (BB-L4): one answer shape for 404 (`main.rs` default service: the framework's
   `can not parse "abc" to a u64`) and for a forged form (`pages.rs::forged`: a page, where the
   guard answers plain 403).
6. **lifecycle / flow** (BB-L7): the dropped-plan reason ("applied, replaced by a newer change,
   or too old": say which; turned down is now said, UI-19) and the wrong-CSRF wording
   ("missing its security token" for a wrong one).
7. **owner of `server/src/health.rs`**: a turned health check is talk:
   `wick.journal.note_as(Kind::Talk, NO_PLAN, …)` at line 97.
8. **owner of `server/src/dropin.rs`** (BB-L5): `"impact": m.impact` prints `"High"`; the MCP
   tools now say `low`/`high` (`mcp::impact_word` could be shared).
9. **shield** (`server/src/helper.rs:122`): the comment says "-" lines are dropped when the
   journal is full; they are now door lines, written into the reserve.

One assertion in `server/src/handler_tests.rs` (no lane's file) follows the new login
redirect: `Some("/login?next=/c/system")`.

## Seen for other lanes or the architect

- The list of jobs that show who is at home is `registry::SHOWS_PEOPLE`; it belongs in the
  job's own declaration (`About::wickd`, a `shows_people` fact), which needs every job's
  `FromWickd` literal to change (17 files).
- BB-L3's `outputSchema`: seven tools return `structuredContent`; writing their output schemas
  means a contract test per tool, a design of its own.
- `pages.rs::chain_facts_for` keeps its own 60 s cache on top of the journal's resume point;
  with the resume it could hold its lock only for the bookkeeping.

## The gate

`scripts/check.sh` exit 0 at `cb6bd4a` (with `dev/firmware` `cb51a6b` merged): fmt, clippy
`-D warnings`, **1,869 tests** (core 116, router 1,408 with 1 ignored, concepts 11, server 334),
no local paths. Board binary (aarch64 musl): **8,029,792 bytes** of 12,000,000 (aim 10,000,000);
before, 7,821,304 at the code this branch started from (`7db7acf`'s, the last figure measured);
the difference includes the other lanes merged in through `dev/firmware`. Supply chain: NOT
CHECKED (cargo-deny and cargo-audit are not installed; OW-4).
