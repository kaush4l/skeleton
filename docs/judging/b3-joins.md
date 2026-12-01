# Board wave 3: the joins builder's record

Lane: the small changes finished lanes asked of files they did not own, each written out in a
record. Branch `dev/b3-joins`, from `dev/firmware` `c74dc8f`, with `dev/firmware` merged in three
times (the last after the ux lane's round 3). Port 8254, scratch folder `scratchpad/board/joins/`.
The server was not run: every item is proved by a handler or unit test.

| id | state | the test's name | commit | what changed, in one line |
|---|---|---|---|---|
| K-1 (the rest) | fixed | `cli::a_token_sees_who_is_at_home_only_with_people`; `handler_tests::a_token_made_with_the_people_box_reads_devices_and_one_without_is_refused` | `57b922e` | The make-token form has "May see who is at home" (off); `wickd token --people`; `main.rs` passes it. The form's fields moved to `make_token_fields` (keeps `account_page` under its row, one step each) |
| K-27 (the rest) | fixed | `handler_tests::a_dd_wrt_file_that_says_its_length_is_taken_by_the_import_only` | `50e7110` | `steady.rs` `head_problem` uses `guard::IMPORT_MOST` for a POST to `dropin::PATH`, nothing else |
| BB-L4, BB-L7 (the rest) | fixed | `handler_tests::a_refusal_is_a_page_for_a_person_and_json_for_the_api_and_an_agent`; `…a_form_with_another_logins_security_token_is_told_so_on_a_page` (now with `/backups` and `/admin/auto-check`) | `77a217b` | `Refusal::response_to`: JSON-RPC at `/mcp`, `{"error"}` under `/api/` (was plain text), a page for a person (`pages::bare_refusal`); `backups.rs`'s refusals and 404s are pages (`pages::message_with`, now `pub(crate)`), FORGED for a bad token there and on the auto check's button. `new_end.rs` is the pages lane's (done there, `1a4f27a`) |
| RUN-6 | fixed | `metric::tests` (Microseconds lines); `steady::tests::the_numbers_are_metrics_with_both_names_and_times_to_the_microsecond` | `a02c2db` | The rest lane's patch, applied whole: it still fitted after the machine and rest merges. `Reading::Microseconds`, `drops::Unit::Microseconds`, steady's percentiles |
| UI-4 (server test) | fixed | `handler_tests::on_the_showcase_board_the_gatekeeper_then_wi_fi_and_a_backup_can_be_planned` | `cc8a775` | Showcase in apply mode: keep the gatekeeper, a Wi-Fi plan offers Apply (no `NO_GUARD`), Backup "Make a backup now" plans. Seen to fail without `with_settings` |
| b2-health need 2 | fixed | `handler_tests::how_the_network_has_been_says_a_slowdown_may_be_lost_tests` | `4e59484` | "slowdowns (answers took much longer than usual, or many tests got no answer)" |
| RQ-M5 (look only) | one place left, not mine | | | See below |
| pages need 3 | done | `helper::tests` (`set` now asserts the exact message) | `04da952` | The helper's `--set` refusal uses `range_words`. Could not be made to fail: every helper unit is a plural or a symbol, so the words are the same today; the test pins them |
| pages need 4 | fixed | `the_concepts_index_matches_the_code` | `e8d8479` | The index's number kind uses `range_words`; index made again |
| pages need 5 | fixed | `blocklist::tests::the_own_names_help_names_the_request_limit_not_a_field_limit` | `2b33436` | `most_own_names` help, chapter, index: the request limit, not 16 KiB a field |
| pages need 6, 7 | done (documents) | | `01f3d26`, `736d02e` | `LONGEST_LIST_LINE` in `concepts.md`, `ownership.md`; 9.1's `Lines` row |
| pages need 8 | fixed (field says it) | `backup::tests::the_pasted_field_says_the_request_limit_comes_before_its_line_count` | `0c58431` | A sealed copy at the default "Largest backup" (2 MiB) is about 43,700 armoured lines, so 15,000 would refuse copies the job makes: `PASTED_LINES_MOST` stays 50,000; the field and chapter say `request_limit_kib` cuts first |
| links need 1 | fixed | `net::tests::an_admin_name_is_known_alone_or_under_the_local_domain` | `46c1b9d` | `net::is_an_admin_name`; name lookup and hosting call it; hosting's copy is gone |
| guard flaky test | fixed | `guard::tests::a_token_that_is_not_shaped_like_one_is_refused_without_hashing` | `58f5b49` | Asserts the guard's own `token_hashes` count is 0; no clock |

Also `89a6a5d` (rustfmt) and the K-1 row test fix (folded into `57b922e`): the old row test read
past its row's `</tr>` and found the new form's words.

## How the three body limits relate now (K-27)

1. **The web layer's head check** (`steady.rs`, before anyone is known): a Content-Length over
   `request_limit_kib` is 413 at once, except a POST to `/import/dd-wrt`, which may say up to
   `guard::IMPORT_MOST` (1 MiB of settings plus 64 KiB for the form).
2. **The guard** (`whole_body_in_time`, once it knows who asks): reads at most
   `request_limit_kib`; only the logged-in owner's POST to the import gets `IMPORT_MOST`. A
   stranger or an agent sending to the import is 401 before a byte of the body is read.
3. **The import's route** (`PayloadConfig::new(IMPORT_MOST)`) and the importer
   (`LARGEST_INPUT`, 1 MiB of settings) bound what is parsed.

So the largest body anyone can make wickd read is `IMPORT_MOST`, and only as the owner, on one path.

## RQ-M5: what still reads how something ended from words

- `server/src/main.rs:617` (`apply_kept_once`): `said.iter().filter(|line| line.contains("not
  put back") || line.contains("could not"))` counts the jobs `boot::apply_kept` did not put back
  by reading its own sentences (not the journal). The undo half already reads
  `Lifecycle::last_undo` (RQ-M5). Not fixed: `boot.rs` is not mine and the fix is a typed
  answer from `boot::apply_kept` (each job: put back, left out, failed), not a small change.
- `server/src/pages.rs:777` (the timetable card) keeps journal lines containing "schedule" to
  show them: shown, not read for a decision. Not RQ-M5.
- Nothing else in `server/src/` outside tests reads the journal's words: the Status page's
  recent lines and the logins card only show them.

## Decisions to propose

- **P-1 (one shape per asker).** Every refusal wickd makes has the asker's shape: JSON-RPC at
  `/mcp`, `{"error"}` under `/api/`, a page for a person. Left: `steady.rs`'s own refusals
  (`Refused::error_response`: 413, 414, 431, 503, 500) are still plain text for everyone.

## Glossary rows added

None.

## Needs from others

1. **boot.rs owner** (RQ-M5, above): `boot::apply_kept` returns a typed result per job, and
   `main.rs` `apply_kept_once` counts the failed ones from it instead of `contains("not put back")`.
2. **steady.rs owner** (P-1): `Refused::error_response` answers in the asker's shape, as
   `guard::Refusal::response_to` now does (it has the request's path in `head_problem`'s caller).

## Seen for the architect

- `steady.rs`'s answer-time history graph (`steady.rs:1003`) still rounds each time up to whole
  milliseconds (`Reading::Milliseconds(micros.div_ceil(1000))`); with `Reading::Microseconds`
  it could draw times under 1 ms as they were.
- The guard's hash count (`token_hashes`) was already there; the flaky test only needed to read it.

## For security to check again

Items K-1 (a token may now be given Devices and Usage from the form and the command line),
K-27 (the head check lets 1 MiB through on one path before the guard), BB-L4 (the guard's
refusal page escapes the refusal's words; the words are wickd's own constants).

## The gate

`scripts/check.sh` exit 0 at `d7c182f` (the last code commit, `dev/firmware` with the ux lane's
round 3 merged in): formatting, clippy `-D warnings`, 2,026 tests passed and none failed (the
structure gate among them: no new or grown row), the concept index equal to the code.
cargo-deny and cargo-audit are not installed here, so not checked. This record is the only later
commit (documents only).

Board binary (`aarch64-unknown-linux-musl`, release): 8,155,648 bytes before (the install
lane's gate, `c74dc8f`); 8,305,496 after, which also carries the pages, links and ux lanes merged
since (8,301,344 at the ux lane's gate, so this lane's own share is about 4 KB). Budget 12,000,000.
