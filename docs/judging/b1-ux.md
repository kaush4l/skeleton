# Wave 1: ux builder

Lane: ux (the look). Worktree `wick-router-s6`, branch `dev/b1-ux`, from `dev/firmware` `c16fc7f`
(the same code as `044ec8c`: only documents differ); `dev/firmware` merged four times, last at
`2aed58c`, before the gate. Files: `server/src/style.css`, `server/src/html.rs`,
`server/src/graphs.rs`, `server/src/pictures.rs` (history and timeline), `core/src/screen.rs`,
`core/src/node.rs`, `core/src/theme.rs`; in `server/src/skins/` only UI-7 and UI-8;
`server/src/structure.rs` one row deleted, as its DONE asked.

Every test below was seen failing first (a rule or markup missing, a word or number different),
then passed with every other test. Numbers come from the critic's scripts (GPU compositor),
copied unchanged into `scratchpad/swarm-ux/b1/` with the port set to this lane's; where the sheet
moved to a popover, copies with the new selector are `motion2.js`, `states2.js`, `bar2.js`.

## Tickets

| id | state | test | commit | what changed |
|---|---|---|---|---|
| UX-1 | fixed, in part | `screen::tests::a_job_page_leads_with_its_state_and_form_and_folds_the_reference` | `8af2fb9`, `4b117ed` | A job page is its state, then "Change settings", then its numbers; every reference part (other cards, ways, every option, what it reads, what was read, the guide) is a shut fold. |
| UX-2 | fixed | `html::tests::every_screen_says_where_you_are_and_opens_the_menu` | `37d14a9` | Simple's menu is a sticky rail from 1024 px and a popover sheet under that, opened by a Menu tab; the page's title takes the bar's name once scrolled. |
| UX-3 | fixed | `html::tests::a_table_never_breaks_a_word_a_number_or_a_name` | `17409ea` | No word, number with its unit, or identifier is broken in a cell; a row's name has 9rem. |
| UX-4 | fixed | `html::tests::a_help_note_folds_in_place` | `819ce05` | A help note folds from its own height in place; nothing jumps on open or close. |
| UX-5 | fixed | `html::tests::the_bar_floats_and_never_cuts_a_tool` | `1c50dd2` | The bar floats 10 px from the window with its ends on the cards' edges; a mode badge is one word where room is short. |
| UX-6 | fixed | `html::tests::content_is_not_glass`, `theme::tests::only_what_floats_is_glass` | `039e59d` | Only what floats (bar, sheets, sticky banners) blurs; cards are a see-through tint. |
| UX-7 | fixed | `html::tests::the_scroll_edge_waits_for_scrolling` | `12b5cd8` | The edge under the bar fades in over the first 40 px of scroll. |
| UX-8 | fixed | `html::tests::one_type_scale_is_used`, `theme::tests::one_type_scale_with_four_weights_and_tracking_falling_as_size_grows` | `640928f` | Six steps and four weights; a card's name 22 / 20 over a 17 heading; tracking set per step. |
| UX-9 | fixed | `pictures::tests::a_history_can_be_read_off_its_picture`, `pictures::tests::a_time_mark_says_hours_minutes_or_seconds` | `42637f0` | A history is 120 px (96 on a phone) with its highest and lowest values, time marks, and "usual" / "1 in 100" named at the lines' ends, drawn from the first reading. |
| UX-10 | fixed | `html::tests::on_this_page_is_one_quiet_line` | `672e531` | "On this page" is one sideways-scrolling row of quiet chips, never two lines. |
| UX-11 | fixed | `html::tests::the_tab_key_goes_name_control_help_and_notes_sit_under_the_control` | `280a06a` | From 720 px: name, control, "?" 12 px after it; notes and errors under the control; an error is a dot and small red words with a red ring; Tab goes name, control, help. |
| UX-12 | fixed | `html::tests::reduced_motion_stills_folds_and_lists` | `6182c81` | Under reduced motion a fold and a select's list change in place. |
| UX-13 | fixed | `html::tests::sheets_come_and_go_by_the_same_path` | `ebaebd9` | Both sheets leave in 150 ms by the way they came; on a phone they rise from 24 px below with the bouncy spring; a select's list drops below when it fits. |
| UX-14 | fixed | `html::tests::the_layout_and_theme_sheet_is_a_popover_that_dims_the_page`, `theme::tests::a_sheet_dims_the_page_and_its_words_read_over_anything` | `d307b43` | Layout and theme is a popover: a scrim, over the tab bar on a phone with a handle, under its button at a desk. |
| UX-15 | fixed | `html::tests::every_tab_has_a_sign_and_one_tab_is_current` | `b111486` | A phone tab is a 24 px sign over its word, 56 px; the bar 64; a job page lights Menu (aria-current). |
| UX-16 | fixed | `html::tests::a_name_and_its_value_sit_together` | `efd22a0` | Names-and-values tables read as a list at every width, at most 44rem, value beside its name. |
| UX-17 | fixed | `theme::tests::a_warning_banner_is_amber_and_its_words_read`, `html::tests::a_warning_banner_keeps_its_hue` | `7c9dba1` | A warning banner is a clear amber over the surface with a card's shadow. |
| UX-18 | fixed | `html::tests::a_name_in_a_table_is_not_drawn_as_a_field` | `17f4e37` | A name in a row's first cell is plain mono text, never a field's box. |
| UX-19 | fixed | `html::tests::a_button_is_as_wide_as_its_words_and_a_rows_actions_are_quiet`, `screen::tests::turning_a_switch_on_is_a_button` | `a9055b6` | Row actions are quiet 28 px words; from 720 px a button is as wide as its words; the primary is flat; "Turn ... on" is a button. |
| UX-20 | fixed, in part | `html::tests::each_kind_of_drop_has_a_hue_of_its_own`, `pictures::tests::a_timeline_has_a_named_lane_per_kind_and_a_bar_per_drop` | `1cc7eff` | Signal and rate drops are blue, a slowdown amber, an outage red; lanes take the list's words, the slowdown's "slow or lossy" (the health builder's need). |
| UX-21 | fixed | `html::tests::every_state_of_a_control_is_finished` | `7c0f319` | Disabled segments and primary look and act disabled; a disclosure's ring hugs its words at 10 px; a select stays one line. |
| UX-22 | fixed | `html::tests::one_set_of_corners_and_one_left_edge` | `ebcc924` | Six corners, the inner one concentric with its card; title, loose lines and card text on one left edge. |
| UX-23 | fixed, in part | `html::tests::a_tile_holds_one_figure_and_says_why_under_the_tiles` | `983f2d1` | Tiles in a grid are one height (at least 104); an unread number is a dash, why is said once under the tiles. |
| UX-24 | fixed, in part | `graphs::tests::the_title_stands_on_the_air_and_the_pace_is_one_track`, `html::tests::the_pace_stays_one_line` | `e18fea7` | Live speed: title on the air, the pace one track of five segments, an empty plot says "no traffic yet"; the Simple frame keeps the menu's column only where there is a menu. |
| UX-25 | fixed | `html::tests::a_finger_reaches_everything_that_stands_alone` | `be13a41` | With a finger every link, switch, brand and segment that stands alone answers within 44 px; nothing moves. |
| UI-7 | fixed | `html::tests::a_skins_words_read` | `ab072d6` | Side menu: badges on their low shade, greys #6a6a6a / #9e9e9e, buttons a darker pair at night; tabs: names #a6a6a6. |
| UI-8 | fixed | `html::tests::a_skins_bar_controls_fit_a_finger_on_a_phone` | `1601068`, `6ee4f75` | In both skins at 720 px and below every control in the bar is 44 px tall; the desk look stays. |
| UI-14 | not done | | | Words in files of other lanes (see Needs from others, 6). |
| UI-15 | fixed | (with UX-14) | `d307b43` | The sheet is a popover: Escape closes it and focus goes back to its button. |
| UI-20 | fixed | `html::tests::the_bar_floats_and_never_cuts_a_tool` | `1c50dd2` | The overflow was the phone bar's long mode badges; UX-5 made them one word. `ui20.js`: scrollX 0 on `/lifecycle` at 320, 390 and 200 % in all three layouts. |

Three asks done beside the tickets: the health builder's "slow or lossy" lane (in UX-20); the
machine builder's line on the simulated machine (`92c90b0`,
`html::tests::the_simulated_machine_says_what_it_remembers`: `WHAT_IT_PRETENDS` as a muted line
under the banners on every page of the simulated machine, never on a real one); and the pages
builder's words for a number's range and a list's line limit (`7e847f8`, b3-pages needs 1 and 2:
`wick_core::field::number_words` and `LONGEST_LIST_LINE` in an option's "may be" and a field's
note; `packages/router/tests/every_range_reads_plainly.rs` passes).

### UX-1: page heights and the form's top, before and after (`ux1.js`, folds shut)

| page | 390: height (screens) | 390: form top | 1280: height (screens) | 1280: form top |
|---|---|---|---|---|
| wireless network | 48,453 (57.4) → 4,838 (5.7) | 8,478 → 1,396 | 28,455 (31.6) → 3,778 (4.2) | 6,806 → 1,208 |
| gatekeeper | 59,072 (70.0) → 7,579 (9.0) | 13,628 → 1,796 | 32,998 (36.7) → 6,095 (6.8) | 7,986 → 1,189 |
| blocklist | 33,010 (39.1) → 4,143 (4.9) | 4,813 → 1,521 | 20,454 (22.7) → 3,311 (3.7) | 3,167 → 1,037 |
| devices | 13,218 (15.7) → 2,746 (3.3) | 2,598 → 1,430 | 7,874 (8.7) → 2,110 (2.3) | 1,880 → 1,158 |
| usage | 17,411 (20.6) → 3,261 (3.9) | 4,148 → 1,717 | 10,296 (11.4) → 2,605 (2.9) | 2,805 → 1,318 |
| health checks | 22,212 (26.3) → 2,483 (2.9) | 3,289 → 980 | 12,182 (13.5) → 1,879 (2.1) | 2,090 → 762 |
| This board | 20,623 (24.4) → 3,300 (3.9) | 5,548 → 1,293 | 11,784 (13.1) → 2,273 (2.5) | 3,578 → 916 |
| backup | 32,742 (38.8) → 3,444 (4.1) | 4,116 → 1,351 | 18,700 (20.8) → 2,579 (2.9) | 2,763 → 936 |

What is not met: on a phone gatekeeper is 9 screens (its own form is long) and usage's form is
17 px under 1,700; at 1280 wireless network (4.2) and gatekeeper (6.8) are over 4 screens, and
only health checks has its form within 900 px: the state cards come first, as the order asks. The
two columns from 1100 px are not built: the menu took the rail (UX-2).

### Numbers for the others, before → after

- UX-2: menu top at 1280 28,192 → 120 (sticky at 88); at 390 the Menu tab and the title on
  screen at every scroll; Escape closes the sheet.
- UX-3: Devices rows 111 to 153 → 73 to 89 px; no page wider than 375 or 390 in any layout.
- UX-4 (`helpjump.js`): first-frame jump 8 px on open, +190 px on a phone's close → 0.0 px.
- UX-5 (`bar.js`): tools cut from 1440 px → none at 17 widths; the bar's ends on the cards' edges
  (100 / 1180 at 1280, 244 / 1484 at 1728).
- UX-6: blurred layers a page 16 to 22 → 2.
- UX-7: the edge drawn at rest → the same pixels at scroll 2 and 40 as with no edge (2 to 4
  levels, the air's own gradient).
- UX-8 (`type.js`, 11 pages): 13 sizes and 6 weights → 7 sizes (34, 22, 17, 15, 13.8 mono, 13,
  12) and 4 weights.
- UX-9: 60 px → 120 (96 on a phone), with scale, three time marks and the two lines' names.
- UX-10 (`misc.js`): the chip row 272 to 424 px on a phone → 48 (the script's `twoLine` counts
  chips over 40 px: on touch every chip is 44 by the ticket, one line).
- UX-11: "?" 20 px from a text field (202 before the menu moved) → 12; the error's left edge
  the label's → the control's; Tab from a field → its own "?".
- UX-12: a fold under reduced motion settled in 397 ms → 0.
- UX-13: frames of the sheet's close 0 → 18; the phone sheet from −6 px (above) → +24 (below);
  the list at 1280 above its button → below.
- UX-14: the pixel at (20, 200) unchanged → dimmed; sheet 3 px above the tab bar → over it;
  its labels read 7.0 by day, 8.2 by night.
- UX-15: tabs 46 to 51 px, 12.5 px words, three lines → 56 px, one line; a current tab on a
  job page 0 → 1.
- UX-16: a value 500 px (602 at 1728) from its name → 268.
- UX-17: the banner rgb(225,224,221) → rgb(254,242,221); the float shadow → a card's.
- UX-18: a name's box filled, padding 12 / 14 → no fill, 0.
- UX-19: buttons wider than their words at 1280 3 → 0; row actions 40 px → 28.
- UX-20: signal and rate drops orange → blue (rgb(10,88,194)).
- UX-21: the ring on "Advanced details" 762 × 48 at 0 px → 155 × 48 at 10; a phone's select 66
  px → 44.
- UX-22: nine radius rows → six; left edges 374 / 372 / 395 → 395 (16 / 14 / 31 → 31 on a phone).
- UX-23: tiles 106 to 279 px in one grid → one height a grid (104 on four pages).
- UX-24: the pace 76 px at 390 → 40; the cards of a frameless page 272 px in at 1280 → at the
  edge.
- UX-25: targets under 44 px with a finger, 1 to 36 a page → 0 but links in sentences.
- UI-7 (`contrast.js`, both skins, 8 pages, day and night, desk and phone): runs under 4.5, 8 to
  97 a page → 0; the lowest 2.98 → 4.6.
- UI-8 (`ui8.js`): bar controls under 24 px at 390, 8 a skin → 0.

### Not done, and why

- UX-1: see above.
- UX-8: a card's first paragraph in body size and the text colour is the jobs' words
  (`Node::muted`), not the style.
- UX-9: the figures as number tiles are the monitor's page (`monitor.rs`).
- UX-15: "How a change happens" ends in an ellipsis on a phone until it has a short name.
- UX-16: two lists side by side from 1100 px: beside the menu a card is 762 to 1,034 px wide.
- UX-20: a swatch at the start of each row of the list, and the list's badge saying "slow or
  lossy", are `monitor.rs` and `drops.rs`.
- UX-23: a tile's name in two lines needs a wrapper that the Concepts test reads without; a few
  tiles hold sentences, which make their grid taller (113 to 168 px).
- UX-24: the backup upload and the DD-WRT import still put their title in a card.
- UI-14: every word is in another lane's file.

## Decisions to propose

- **P-1.** The fourth tool needs a name of nine letters or fewer for the phone's tab bar ("How a
  change happens" stays the page's title). The ui lane's call; the ux lane writes it in `TOOLS`.
- **P-2.** A sheet is a popover over a scrim, glass at `SHEET_ALPHA` (.86, so its words read over
  anything), its look behind `@supports selector(:popover-open)` so a browser without popovers
  draws it in place. Any new sheet takes the same shape.
- **P-3.** A names-and-values table is known by its middle column's expert word ("term"), as every
  job builds it. A `ColumnName` flag or a node of its own would say it outright.
- **P-4.** The markdown renderer (about 290 lines) could leave `html.rs` as `html/markdown.rs`, with
  `escape`, re-exported: the file is a few lines under its 1,500 outside its tests (ARCH-10).

## Glossary rows added

None: no new word reaches a person (the lanes' words come from the list of drops; "slow or lossy"
is the health builder's row).

## Needs from others (file and exact change)

1. **ui lane** (P-1): a short name for "How a change happens" in the tab bar.
2. **`server/src/monitor.rs`** ("How the network has been"), UX-20: each drop's row starts with an
   8 px swatch in its lane's colour (`<span class="swatch slowdown">`, the classes of
   `pictures::lane`), and its badge says the lane's word. **`packages/router/src/jobs/health_checks/drops.rs`**:
   `Kind::Slowdown => "slow or lossy"` in `word()` would make the badge say it without the first.
3. **`server/src/monitor.rs`**, UX-9: the history's figures (usual, 1 in 20, 1 in 100, lowest or
   highest, missed) as `Node::Metrics` tiles beside the picture instead of the sentence.
4. **`server/src/concepts.rs`** (lines 364 and 365), UX-23: when a tile's name is wrapped to clamp it
   to two lines, the assertion reads
   `<dt title=\"link state\"><span class=\"name\">Up &lt;now&gt;</span> <small>link state</small></dt>`;
   the ux lane then adds the wrapper and `dl.metrics .name { -webkit-line-clamp: 2 }`.
5. **`server/src/backups.rs`** (155) and **`server/src/dropin.rs`** (195), UX-24: the title out of the
   card, as `graphs.rs` now writes it:
   `<main id="main"><div class="column"><h1>…</h1></div><section class="card">…`.
6. **UI-14**: `packages/router/src/jobs/gatekeeper/mod.rs` 1349 `Node::heading("Shields")` →
   `Node::heading("Spoofing guards")`, and 1340 "See Shields." → "See Spoofing guards." (a GLOSSARY
   row for it); `packages/router/layouts/simple.json` 79 `"Safety rules (hardening presets)"` →
   `"Hardening presets"`; `server/src/lifecycle.rs` 1051 `planned.job` → the job's title, its test
   at 1871 then reads "to change Wireless network".
7. **Jobs**, UX-8 and UX-23: a card's first paragraph as `Node::body`, `Node::muted` only for "Read
   from…" notes; a tile's value a figure, a sentence in the card's words ("stay on channel 149 at
   80 MHz", "not counting: …").

## Seen for other lanes or the architect

- `guard::tests::a_token_that_is_not_shaped_like_one_is_refused_without_hashing` fails now and then
  in a full, loaded test run (its 5 ms bound) and passes alone.
- The wifi lane's need of `core/src/screen.rs` (`on_this_page` lists each heading once) is in this
  lane's file but not its tickets; it is a few lines if the lead wants it.
- `web_tests` reads `<figure class="history"><svg`: the history's svg stays the figure's first child.
- The critic's scripts that press `details.display > summary` (states, motion, bar, measure,
  contrast) need `.display-tab` and `form.prefs` now.
- The firewall lane's UI-16 asks `html.rs` `rows_editor` (`aria-invalid` on the named cell only), of
  the door or ui lane.

## Structure test

`html.rs` was its known row (ARCH-10, 1,558 lines outside its tests); this lane had grown it to
1,619. The CSS token writers moved to `core/src/theme.rs` (`Theme::css`, `Sizes::css`, `f64f1a6`),
which took it under 1,500, so its row is deleted (DONE). The one-line `is_home` helper went where it
is used (`92c90b0`), and `field` (known at 128 lines) stayed within it through the pages builder's
change by building its notes and attributes in fewer lines (`7e847f8`, 124 now). No row was set.
`cargo test -p wickd structure` passes.

## The gate

`scripts/check.sh` exits 0 on `29f2aaa` (the last commit with code; the record's commit after it
changes only this file), with `dev/firmware` `2aed58c` merged: the compiler, no local paths, no
merge leftovers, formatting, clippy, **2,017 tests passed, none failed** (the structure test among
them), and the board binary. `cargo deny` and `cargo audit`: NOT CHECKED (not installed here).

Board binary (`aarch64-unknown-linux-musl`, release): **7,821,352 bytes before** (at `044ec8c`,
the same code as this branch's start `c16fc7f`, as the firewall, docs and flow builders measured
it), **8,301,344 after**, of 12,000,000 (under the 10,000,000 aim). Most of the difference is the
other lanes' work merged from `dev/firmware` (the links builder measured 8,266,520 on its branch
with it merged); this lane's own part is a stylesheet and markup.
