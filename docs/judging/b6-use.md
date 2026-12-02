# The use builder's record (round 6's Lows: UI-33, UI-34, UI-36 to UI-42)

Lane: `dev/b6-use`, from `dev/firmware` at `f7fddf5`; `dev/firmware` merged at `5bfb801` (the
devices lane) before the gate. Lab server: `--machine simulated --dev --mode apply` on
`127.0.0.1:8290`, settings and scripts under `scratchpad/board/use6/` (the use department's
`door16.js`, `land.js`, `hc.js`, `t258.js` copied with the port changed; `banners.js` from the
pages lane). Each test was seen failing first. The devices lane's files (`jobs/devices/`,
`docs/manual/devices.md`) were not touched.

| id | state | the test's name | commit | what changed, in one line |
|---|---|---|---|---|
| UI-34 | fixed | `pages::tests::a_device_line_suggested_by_another_page_is_added_to_the_form`, `html::tests::an_unfilled_cell_is_empty_with_its_mark_and_a_suggested_row_takes_the_focus`, `html::tests::a_select_and_its_list_read_whole` | 67746ee | a suggested line's page opens on the one thing left to type: a field the list needs (`Field::needed_with`), else the cell marked "?" (`field::UNFILLED`, drawn empty); a select's own button is no longer the form's submit button |
| UI-33 | fixed | `pages::tests::an_empty_cell_inside_a_row_is_sent_as_unfilled`, `html::tests::a_problem_in_a_list_drawn_as_rows_is_tied_to_the_rows_and_marks_the_line_it_names` | 67746ee | a cell left empty inside a row is sent as "?", so the job names that column; the folded box is not marked beside the cells |
| UI-40 | fixed | `health_checks::tests::a_web_check_takes_the_schemes_port_and_says_how_to_find_an_address` | 6c24c9e | port 443 (https) or 80 (http) when left out; a site's name gets "find the address ... with the name lookup on the Diagnostics page"; "an HTTPS check" |
| UI-42 | fixed | `blocklist::dnsmasq_hosts::tests::the_way_is_named_for_whichever_dnsmasq_answers_the_home` | e07db07 | the way is "the home network's dnsmasq, a hosts file of blocked names"; the manual says which dnsmasq that is |
| UI-37 | fixed | `programs::ss::tests::the_routers_own_listening_is_not_called_doors` | 0fac961, b22cfb4 | `/state/listening`, "Listening on the router: its own services"; its row points to Door forwarding |
| UI-39 | fixed | `backup::gpg::tests::a_sealed_backup_says_why_it_is_high_impact_beside_saying_nothing_in_use_changes` | 13db28a | a step keeps its high change's reason (`Step::reason`, `Step::impact_words`); the sealing step reads "high impact: it seals every secret ..." |
| UI-38 (with A199) | fixed | `handler_tests::the_password_again_page_names_the_change_and_leads_back_to_the_plan` | fabc82c | the POST answers 303 to `GET /plans/<id>/confirm?as=apply`; a wrong password 303 with `said=wrong`; the card names the steps' own reasons |
| UI-36 | fixed | `html::tests::a_skins_words_read` | 0115ad0 | the Side menu banner's quiet line is in ink |
| UI-41 | fixed | `html::tests::the_side_menus_targets_are_24_px_at_every_width` | e77ee98 | Side menu bar tools, a card's or banner's links, the parts and the "?" are 24 px at every width |

## Numbers, before and after

- **UI-34** (`land.js`, 1280 and 390 px): "Open a door" opened with focus on `body`, the outside
  door 29 Tabs away (1280) and a literal `?` in it → focus on `doors.0.2`, empty, marked "?".
  "Skip ad block": focus on `body`, 43 Tabs, first Check refused for an empty server → focus on
  `exempt_server`; typing `9.9.9.9` and Enter makes the plan ("Plan: Blocklist"). That Enter
  needed the select mend: the `<button><selectedcontent>` inside every select was the form's first
  submit button, so Enter in any field of a form with a select before its Check pressed nothing.
- **UI-33** (`door16.js`, `cam`, no protocol, `9000`, `10.77.0.999`): 5 cells and the box marked,
  the whole grammar → `doors.0.3` alone, "Row 1, device address (:its door): \"10.77.0.999\" is not
  an IPv4 address like 10.77.0.50."
- **UI-40**: `site https 93.184.215.14 example.com` refused → plans with port 443; `site https
  example.com` and `site https https://example.com/` now say where to find the address.
- **UI-36** (keep banner text, 3 pages x desk and phone x day and night): Side menu 24 runs under
  4.5, lowest 4.05 → 0, lowest 5.58. (Simple draws that line for screen readers only: its 1 px
  box is not text a person reads.)
- **UI-41** (`t258.js`, Side menu, 1280 px, 7 pages): 37 failing targets → 0.
- **UI-37, UI-39, UI-42, UI-38**: words and a redirect; each test above reads them.

## Decisions to propose

- **P-1.** A word still to be filled in a list's line is `?` (`field::UNFILLED`): a suggestion
  leaves it, a row sends it for an empty cell inside the row, a page draws it as an empty box
  marked "?". A page opened with a suggestion focuses the one thing left to type.
- **P-2.** A step keeps the reason it is high impact, from its way's declaration (`Step::reason`);
  every sentence that says why a plan is high (the step, the password page) uses it, and the
  general sentence only when no step gives one (A199, built here for the step and the password
  page; `screen.rs`' `approval_banner` and the waiting card still say the general one).
- **P-3.** A form's only submit buttons are its own: a control's inner button is `type="button"`.

## Glossary rows added

None. ("Listening on the router" names a table, not a new word.)

## Needs from others

1. **devices lane, `jobs/devices/`**: nothing required; its "Open a door" line keeps `?` for the
   outside door, which is now the unfilled mark. If it suggests other lines with a word to fill,
   it writes `wick_core::field::UNFILLED`.
2. **look, `core/src/screen.rs` `approval_banner` (497) and the waiting card (1019)**: name the
   plan's own reasons as the password page does (`Step::reason`, A199's rest).
3. **architect, A166**: a web check's port defaults to the scheme's (443, 80); the address is
   still the one the line names.

## Lines in other lanes' files

- `server/src/places.rs`: `confirm::confirm_page` and its file, by rule 3 (the function moved to
  `server/src/pages/confirm.rs`); `docs/lifecycle.md` made again.
- `server/src/handler_tests.rs`: the UI-26 test changed to post, redirect, get (UI-38).
- `packages/router/src/programs/mod.rs`: two lines read the table by its new id (UI-37).
- `docs/engineering/concepts.md`: the confirm route and module; the concept index made again
  (UI-42). `docs/state.md` made again (UI-37). `docs/manual/health-checks.md`, `blocklist.md`.

## For the department to check again

UI-33, UI-34 (also Pause and Fixed address from Devices), UI-36, UI-37, UI-38 (with a stale
login: the URL after Apply is `/plans/<id>/confirm?as=apply`), UI-39, UI-40, UI-41, UI-42.
Seen, not filed: the Tabs skin at 1280 still has 3 to 5 failing targets a page in `t258.js`
(16 px "?", 17 px folds, 13 px sub-tab links); UI-41 named the Side menu only.

## The gate

`scripts/check.sh` exits 0 on `7da15b1` with `dev/firmware` `5bfb801` merged: **2,297 tests
passed, none failed**, the soak (8 clients, 0 broken, p99 43.4 ms), the board binary
**8,779,992 bytes** of 12,000,000. cargo-deny and cargo-audit: NOT CHECKED (not installed). The
lab server is stopped by its PID.
