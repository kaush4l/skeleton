# Builder record: b1-flow (what happens after a button is pressed)

Branch `dev/b1-flow`, from `dev/firmware` `8437f28`, `dev/firmware` merged in four times (last at
the gate). Port 8359, simulated machine only, settings under `scratchpad/board/flow/`; every
server stopped by PID.

## Tickets

| id | state | the test | commit | what changed |
|---|---|---|---|---|
| UI-2 (High), BB-10, BB-L10 (last part) | fixed | `handler_tests::apply_keep_and_undo_answer_with_the_changes_own_page_and_a_refusal_is_409`, `pages::tests::a_changes_own_page_reads_how_it_ended_from_the_journal` | `aba14df` | Apply, Approve, Turn it down, Keep and Undo answer 303 to `GET /plans/{plan}`, which reads the change now ("Applied: waiting for Keep", "Kept", "Undone" and why, "Saved", "Turned down", "Not applied"); a second Apply of a plan already applied shows its change (checked again under the lock, so two presses at once cannot race); a refusal is 409; the countdown runs only on a page asked for with GET |
| BB-M4 | fixed | `pages::tests::the_undone_banner_goes_once_a_later_change_was_kept_or_saved` | `b4d3e4f`, then `6250821` | the "change undone" banner goes once a later change was kept or saved |
| UI-11 | fixed (pages' half) | `handler_tests::a_login_goes_back_to_the_page_asked_for_once_and_logging_out_says_so` | `b05a970` | the login form carries `next`; a good login goes there only when it is one of wickd's own paths (one `/`, no scheme, no host, plain characters, never `/login`), else `/`; logout goes to `/login?out=1`, which says "You are logged out." |
| BB-8 | fixed | the same test | `b05a970` | a login form's token is spent when it logs someone in (the newest 256 remembered); a replayed copy gets "The login form had expired" |
| UI-5 | fixed | `handler_tests::a_file_that_is_not_a_backup_is_answered_on_the_upload_form` | `a671d69` | a wrong file is answered 422 on the upload form, a sentence about the file (no parser words) under the file field, the name kept; the job's problems are drawn under their fields too |
| BB-11 | fixed | the same test | `a671d69` | `boundary_of` takes the form's own address, so the importer's refusal names `/import/dd-wrt` |
| UI-6 | fixed | `handler_tests::every_control_the_backup_page_names_is_on_it` | `9acc15e` | the Backup page names "Backup files", "Point to this backup", "Bring back a backup from a file on this computer" and "Paste a backup", all on the page |
| UI-9 (page's part) | fixed | `handler_tests::a_changed_password_is_a_row_of_what_changes_hidden_on_both_sides` | `6250821` | "What changes" is `Lifecycle::setting_changes`: a changed password is a row, hidden on both sides |
| RQ-M5 (page's half) | fixed | the M4 test; the lifecycle's own `the_last_undo_is_kept_as_a_value_with_its_cause` | `6250821` | the banner reads `Lifecycle::last_undo` and its `UndoCause`; the three dead-code expectations in `lifecycle.rs` removed |
| SEC-4 | fixed | `dropin::tests::a_note_from_the_file_is_text_never_a_link` | `ae345b9` | the import's notes are plain text, never Markdown |
| UI-12 | fixed in part | `dropin::tests::the_summary_counts_ready_plans_and_problems_apart_and_a_problem_offers_its_page` | `362fd6e` | "1 plan ready …; 5 jobs need a change first; 1 already matches"; only a ready plan offers "Open this plan". **Back losing the pasted text is not done**: every page is `no-store` from the guard's headers (needs below) |
| NET-12 | fixed | `dropin::dd_wrt::tests::a_dhcp_range_that_runs_past_the_home_network_is_left_out_with_why` | `5061349` | a range past the last host of DD-WRT's own LAN is left out, naming that address |
| NET-13 | fixed | `dropin::dd_wrt::tests::an_unknown_security_word_with_a_pass_phrase_keeps_the_name_and_its_password_together` | `63228fd` | an unknown security word with a valid pass phrase comes across as WPA2 with it, and says so |
| P-L1, K-9 | fixed | `handler_tests::the_guide_links_the_course_and_moving_from_dd_wrt_with_no_link_to_an_unserved_file` | `6add5e0` | `/guide/course` and `/guide/moving-from-dd-wrt` built in (12,955 bytes of text) and linked; the 18 lessons (288 KB) stay files, named by their path on the course map, and the page says why |
| UI-19 | not done | - | - | the sentence is made in `lifecycle.rs` `apply`, which does not know a plan was turned down; needs below |
| UI-4 (backup part) | not done | - | - | the simulated machine answers `/etc/wick/*.json` from its own memory, not from `--settings`; not one line in `jobs/backup/`; needs below |

Every test above was seen failing on the code before its fix (for UI-2, UI-11, UI-5, UI-9, P-L1 by
putting the old file back for one run; the others written first).

### Checked in the running program (simulated, port 8359, curl with the page's `csrf`)

`scratchpad/board/flow/walk.sh`, `walk2.sh`, `walk3.sh`:

- UI-2 (b): two Apply posts at once: both 303 to the same `/plans/p-…`. (c): that page's title is
  "Applied: waiting for Keep"; reloading it reads the same. (a): after the 30 s keep window, the
  page reads only "Undone … because nobody pressed Keep within 30 seconds" (no "Not done", no
  second banner). Keep: 303, "Kept"; Keep again 409; Undo with nothing 409; Apply after Keep 303
  to the kept change; an unknown plan 409. A fresh browser saw "change undone" before the later
  keep, and not after it (M4).
- UI-2 (d): Gatekeeper on, Apply, Keep, then the change's page: "Kept", **and still "no firewall
  of wick's"**. The banners are now drawn after the action; the banner stays because the simulated
  machine does not remember the loaded table (UI-4 (a), not this lane).
- UI-11, BB-8 (without `--dev`, a test password in the scratch folder): login with
  `next=/c/wireless-network` lands there; `next=//evil.example` lands on `/`; a replayed login form
  gets the form again (200, "expired"); logout lands on `/login?out=1`, "You are logged out."
  The guard still sends a logged-out visitor to plain `/login` (its half is the door builder's).
- UI-5: a made-up `old.json` answers 422 with the file sentence, `aria-invalid`, the name kept.
  BB-11: "Send it with the form on /import/dd-wrt". UI-12, NET-12, NET-13: the summary counts
  apart; the range is left out naming 192.168.50.254; AthNet comes across as WPA2 with its pass
  phrase, which is on no page.

## Decisions to propose

- **P-1** Every form that changes the machine answers with 303 to a page that reads the state
  (post, redirect, get), and a refusal with 409 and the reason. The change's own page is
  `GET /plans/{plan}`, for the life of the change and after it.
- **P-2** A page's keep countdown (and anything that reloads by itself) runs only on a page asked
  for with GET.

## Glossary rows added

None (no new word: "Applied: waiting for Keep" uses keep and apply).

## Needs from others

- **lifecycle builder, `server/src/lifecycle.rs`** (UI-19): remember the ids of plans turned down
  (bounded, like the plans list), and in `apply` answer such an id with "The owner turned this
  plan down; nothing ran. Propose it again only if the owner asks." Also, for RQ-M5's last
  English matches in `pages.rs` (`kept_since`, `ending_of`): a typed `last_kept() -> Option<(plan,
  when)>` and an ending per recent plan (kept, undone with its `UndoCause`, saved, turned down,
  failed), so the change's page and the banner read values, not the journal's words.
- **door builder, `server/src/guard.rs` `Refusal::ToLogin`** (UI-11): for a GET, `Location:
  /login?next=<the asked path and query, percent-encoded>`; `pages::after_login` already checks
  it. **`guard.rs` hardening headers** (UI-12, Back): the GET of `/import/dd-wrt` (a form with
  nothing secret in it) answered `Cache-Control: private, no-cache` instead of `no-store`, so a
  browser's Back keeps the pasted text. **`server/src/mcp.rs` `what_changes`**: read
  `life.setting_changes(plan_id)` (the lifecycle builder's line); then delete `pages::fields_after`.
- **whoever owns `packages/router/src/simulated.rs` and `server/src/main.rs`** (UI-4, backup
  part): the simulated machine answers a look at `/etc/wick/<id>.json` (and `restored/`) from the
  `--settings` folder wickd was started with (a `Simulated::with_settings(dir)` set in `main.rs`
  where the simulated machine is made); then Backup copies that folder on a laptop.
- **docs lane, `docs/engineering/working.md` 4.5**: the last arrow of the Apply diagram becomes
  `LC-->>B: 303 to /plans/{id}: "Applied: waiting for Keep"`, and step 1 adds "a plan already
  applied only shows its change; a refusal is 409".

## Seen for other lanes or the architect

- UI-4 (a) is what keeps "no firewall of wick's" after the gatekeeper is kept on a laptop; with
  UI-2 fixed it is the only reason left for that part of UI-2 (d).
- The pages read journal lines for the change's ending in one function (`pages::ending_of`); the
  journal is the only record that survives a restart, so a typed ending should be journaled as
  data, not only kept in memory as `last_undo` is (it is lost on restart unless wickd itself undid
  the change at start).
- The backup job's paste path still gives two problems for one bad paste (the parser's, then
  "Paste the whole text of the backup to add."); the file path no longer shows either.
- `html.rs`'s `KEEP_SCRIPT` needed no change: every page it runs on is now a GET.

## The gate

`scripts/check.sh` exits 0 with `dev/firmware` (`2c50695`) merged: formatting, `clippy -D
warnings`, tests core 116, router package 1,405 (1 ignored), concepts and docs 11, wickd 321 (299
at the branch point: +22 with the merged lanes; this lane added 9 tests to wickd and 2 to the
router package); supply chain NOT CHECKED (OW-4).

Board binary: **7,821,352 bytes** at the branch point (`8437f28`, built from a clean copy in the
scratch folder); **7,996,296 bytes** on this branch with `dev/firmware` merged, against
**7,957,800** for `dev/firmware` alone: this lane adds **38,496 bytes** (the course map and the
DD-WRT chapter are 12,955 of them). Budget 12,000,000, aim 10,000,000.
