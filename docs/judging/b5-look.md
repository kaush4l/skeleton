# The look, second round, part 1 (b5-look)

Lane `look`, branch `dev/b5-look`, from `dev/firmware` at `e86d931`; `dev/firmware` merged at
`454ab73` (ARCH-13) and at `af9db91`. Files: `server/src/style.css`, `base.css`, `html.rs`,
`concepts.rs`; `core/src/screen.rs`. Nothing in another lane's file.

Every number below was measured with the critic's own scripts from `scratchpad/board/ux/r5/`,
copied unchanged into `scratchpad/board/look2/` with the port set to 8275 (`r5-title.js`,
`r5-overlap.js`, `r5-bar.js`, `tables.js`, `r5-last.js`, `r5-apply4.js`, `wk-motion.js`,
`helpjump.js`, `r5-motion.js`, `picker.js`, `r5-seg.js`, `r5-blur.js`, `r5-nogpu.js`,
`r5-touch.js`, `r5-ux1.js`, `r5-static2.js`), plus small probes of mine in the same folder
(`probe.js`, `pickbox.js`, `selcut.js`, `wkprobe.js`, `wkexp.js`, `helpsample.js`). "Before" is
the build of `e86d931` (kept as `look2/wickd-before`) or the commit before the mend; "after" the
build of the mend. Chromium is the headless shell on the GPU (Metal); WebKit is the headless
WebKit 26.0 the critic used (`lib-wk.js`). Every test was seen failing first: the old stylesheet
or old code put back in the working tree, the test run, then the new file restored.

| id | state | the test's name | commit | what changed, in one line |
|---|---|---|---|---|
| UX-29 | fixed in part | `html::tests::the_bars_title_is_whole_and_nothing_sticks_under_the_bar` | 199752f | the bar's title is as wide as its words (24 characters) from 720 px; the hand-over follows the large title (a view timeline). The rail's row on a plain `/c/gatekeeper` is `Layout::place_of`: need 1 |
| UX-30 | fixed | (the same) | 199752f | one row (62 px) from 1024; two rows 720 to 1023 with `--sticky-top` 118; sticky things stop 16 px under the bar everywhere |
| UX-27 | fixed | `html::tests::a_wide_table_fits_its_card_or_shows_that_it_goes_on` | 1e28bf0, a559378 | a table of records (6+ columns, mostly words) is a list of records in a card under 1,100 px; numbers' heads wrap in balance; the skins keep addresses and moments whole; a phone's sentence cell takes its own line |
| K-15 | fixed | (the same) | a559378 | a table that must scroll fades 24 px on the side where it goes on, driven by the scroll |
| K-16 | not done (part 2) | | | a sticky head needs a wrap that does not scroll; see "Not done" |
| UX-26 | fixed | `html::tests::a_change_waiting_for_keep_stays_in_sight` | ec2b38b | the Keep banner is its own aside, first in `main`: fixed 8 px over the tab bar on a phone, stuck 8 px under the bar from 720 |
| UX-39 | fixed in part | (the same) | ec2b38b | one line of the bar's glass, 54 px at a desk, figures of one width, Undo 16 px from Keep, the float shadow only once scrolled; no draining bar (see "Not done") |
| UX-28 | fixed | `html::tests::a_fold_moves_in_every_engine` | 622c0bc | every fold has one child and folds a grid row 0fr to 1fr; in WebKit the slot stays drawn and the help note folds by a height cap |
| UX-32 | fixed | `html::tests::a_select_and_its_list_read_whole` | c0460bf | the list has a sheet's fill, stops 12 px short of the screen (opens above a low button), rows 44 px on touch |
| UX-33 | fixed | (the same) | c0460bf | the select carries `<button><selectedcontent>`: an ellipsis, and the chevron keeps 7 px |
| UX-34 | fixed | `html::tests::the_sheets_segments_are_the_forms` | f271524, 0dc7292 | the sheet's segments are the form's: chosen theme at night 5.80 / 5.89:1 |
| UX-36 | fixed in part | `html::tests::only_a_layer_with_something_under_it_blurs` | f0b103b | no blur on the rail and the two 86 % sheets; "Glass: off" is need 3 |
| UX-37 | fixed | `html::tests::a_finger_reaches_a_links_whole_height` | 3103747 | a link that stands alone sits above its own row on touch; the pace and the file field 44 px |
| UX-38 | not done | | | a decision, not a rule: P-4 |
| UX-35 | fixed in part | `concepts::tests::each_job_is_a_shut_row_named_by_its_title`, `screen::tests::a_long_plan_folds_its_long_code_and_points_to_its_button` | 6052f1e, 9488942 | Concepts: each job a shut row; a plan: code over 12 lines a fold that says its length, a line under the title links to the button. Status is steady's tree: need 4 |

Also: `1e28bf0` is the work-in-progress commit of UX-27 made before the first merge (the lead's
ask); `a559378` finishes it. `6468d06` is a clippy mend (`tables: a test hands a String`).

## Numbers, before and after

- **UX-29** (`r5-title.js`, Wireless network scrolled 600): the title's box 0 px at 720 to 799
  and 90 px ("Wireless …", cut 134>90) at 800 to 1440 → 134 px, no cut, at all 12 widths.
  `r5-static2.js` "UX-2 t768": fails `[]` on all five pages (the ticket's check). WebKit: not
  measured for the title (its `timeline-scope` support not checked; the scroll fallback stays).
- **UX-30** (`r5-bar.js`, `r5-overlap.js`): bar 92 px, two rows, from 720 to 1439 → 62 px, one
  row, from 1024 (92 px from 720 to 1023); `overlapPx` +14 at 1024, 1100, 1280, 1366, 1439 →
  −16 at all seven widths. Nothing cut at 21 widths.
- **UX-27** (`tables.js`, `r5-last.js`): Devices at 1280 1,063 px in 762 (scrolls) → 762 in 762
  (`scrolls: false`); 1728 1,063 in 922 → 922; 390 1,033 in 360 → 328 in 360. Its rows are now
  records: 148 to 184 px on Status at 1280 (three facts a line, actions beside the name), not 60:
  the ticket's `rowH` is a table's; a record that shows seven facts is taller and hides none.
  "How fast wickd answers" at 1280: 780 in 762 → 762 (fits). Tabs skin: "10.77.0.150" 2 lines →
  1, the lease 2 → 1 (its rows 57 → 85 px: the skin's three buttons now stack, the old look).
  Phone, "The auto check": right-aligned cells deeper than 2 lines 9 → 0; "through" whole.
- **UX-26** (`r5-apply4.js`, apply mode): out of sight at scroll 900 and 2,000 on Wireless
  network and Gatekeeper at 1280 and 1728, and at 900 on every page at 390 and 768 → "IN VIEW" at
  0, 300, 900 and 2,000 on `/`, `/c/wireless-network`, `/c/gatekeeper` at 390, 768, 1280, 1728.
  Its top: 80 at a desk (bar's end 72 + 8), 110 at 768; on a phone 8 px over the tab bar.
- **UX-39** (`probe.js`): the Keep card 175 px with a 10 px slit between two stuck banners →
  54 px at 720 to 1728, 59 at 390 (two lines of words), 79 at 360; Undo 8 → 16 px from Keep;
  shadow at scroll 0 the card's, the float shadow from 40 px of scroll.
- **UX-28** (`wk-motion.js`, WebKit 26, this Mac loaded): frames between the ends, 0 → fold open
  9 to 12 (settled 394 to 448 ms), fold close 6 to 12 (393 to 430), rail section 11 (388 to 397),
  help close 10 to 11 (373), help open 7 to 9 (268 to 318). Chromium unchanged: `helpjump.js`
  0.0 px jump, help settles 360 to 389 ms; `r5-motion.js` folds 404 to 415 ms.
- **UX-32** (`pickbox.js`, `picker.js` at 390): Channel's list ends at 842 (box 854) of 844 →
  830; a low button's list opens above (140 to 576); Security stays below at every place on desk
  and phone; rows 38 → 44 on touch; the fill 58 % → 86 % (tab words no longer read through).
- **UX-33** (`selcut.js` at 390): chevron 0 → 7 px; the words end "devices;…".
- **UX-34** (`r5-seg.js`): night, chosen "dark" 3.17 (phone) and 3.22 (desk) → 5.80 and 5.89;
  sheet and form one size and one colour.
- **UX-36** (`r5-blur.js`): rail 1.33 / 1.26 and sheets 0.82 to 1.26 → no blur; the blurs left
  do work (top bar 7.06 to 7.53, phone bar 2.78 to 3.10, tab bar 2.18 to 2.65). `r5-nogpu.js`
  (load 13, rough): SwiftShader at 1280 60 frames a second as built, 120 with every blur off.
- **UX-37** (`r5-touch.js simple`, 390): under 44 px 38 → 1 ("Doors" on Gatekeeper, measured
  where the chip strip cuts it; scrolled into view it answers across all 62 px).
- **UX-35** (`r5-ux1.js`, `r5-last.js`): Concepts 46.2 → 4.2 screens at 390, 21.6 → 3.5 at 1280,
  14.0 → 2.8 at 1728. Gatekeeper's plan 5,020 → 1,554 px at 1280 (1.7 screens), 5,570 → 2,000 at
  390 (2.4).
- **UX-38** (`r5-ux1.js`, 1280, unchanged by this lane): form top wireless network 1,178,
  gatekeeper 1,159, blocklist 1,007, devices 1,307, usage 1,288, health checks 732, This board
  886, backup 906. About 190 px of each is the two test banners a real router does not show.

## Not done, and why

- **UX-38.** The state card comes first by UX-1's order, and on Devices the state is the device
  list itself (730 px): no rule puts every form within 900 px at 1280 without moving the form
  above what the page is for. Proposed as P-4.
- **UX-29's rail row.** `/c/gatekeeper` opened plainly lights "Hardening presets": the first item
  that opens the job wins in `Layout::place_of` (need 1).
- **UX-39's draining bar.** A 2 px bar that empties with the window needs the window's length on
  the page: the stylesheet cannot read the seconds (no inline style under the CSP). Need 2.
- **UX-36's "Glass: off".** A choice in Layout and theme is a cookie the preferences handler
  keeps (need 3); reduced transparency already gives that look.
- **UX-35's Status.** Steady's tree (need 4). A Concepts row says the title only: three numbers
  in its line need a fold whose line holds more than words (a `Node` change, part 2 if wanted).
- **K-16.** A table's head can stick only inside a wrap that does not scroll; every wrap scrolls
  sideways when it must. Records (UX-27) have no head to stick. Part 2 with the Lows.
- **UX-27's sticky first column.** Not built: a card is a see-through tint, so a stuck cell needs
  a fill of its own over the others (glass on glass). The fade says the table goes on.
- **UX-28 in Safari itself**, glass in WebKit (its headless build draws no backdrop blur), a real
  phone and a machine with no GPU: not seen. WebKit frame counts vary with this Mac's load.

## Decisions to propose

- **P-1.** A table of six columns or more whose columns are mostly words is a table of records
  (`html::RECORD_COLUMNS`): a list of records in a card under 1,100 px, each cell naming its column
  (`data-label`). A table of numbers keeps its columns and fades where it scrolls.
- **P-2.** A change waiting for Keep is the one thing that floats over every page; it is drawn
  first in `main`. No other banner sticks.
- **P-3.** Wick's own look is scoped by the class `wick` on `<html>` (`:root.wick`, the weight of
  the old `:root:not([data-skin])`), 12 bytes less on each of about 650 selectors: the stylesheet
  is under its 96 KB test with this round's rules.
- **P-4 (UX-38).** Either (a) at a desk a job page's form stands beside its state from the width
  where both fit (a narrower rail, or the rail folded to signs from 1280), or (b) the critic's
  check is read as "the form one tap away": the "Change settings" chip under the title already
  goes there. The owner's or the critic's call.
- **P-5.** In Safari's engine a fold's slot stays drawn and the shut child is hidden by
  `visibility` after the motion (`@supports not (interpolate-size: allow-keywords)`): costlier
  layout on long pages there, in exchange for the motion.

## Glossary rows added

None: no new word reaches a person ("Go to the button" and "N lines" are plain words).

## Needs from others

1. **`packages/router/src/layout.rs:279`** (UX-29): an item that opens the job with no section
   first, then any that opens it:
   ```rust
   let opens = self
       .items()
       .find(|(_, _, p)| p.job.as_deref() == Some(job) && p.section.is_none())
       .or_else(|| self.items().find(|(_, _, p)| p.job.as_deref() == Some(job)));
   ```
2. **`core/src/screen.rs` + `server/src/keep.js`** (UX-39's bar; mine and the pages lane's): the
   Keep banner needs the window's length (a `data-of` on its paragraph) and `keep.js` to set a
   custom property each second; the stylesheet then draws the bar. Small; part 2 if the lead
   gives `keep.js` to this lane.
3. **steady, `server/src/pages.rs`, the `/prefs` handler** (UX-36): a `glass` choice (on, off)
   kept in a cookie like the theme; `html::page` then writes `data-glass="off"` and this lane adds
   the rule (the reduced-transparency look).
4. **steady, the Status page's tree** (UX-35): four tiles first (internet, Wi-Fi, devices,
   waiting); "The auto check" and "How fast wickd answers" as shut folds (`Node::Fold`, which a
   job page's reference parts use); the per-job cards after them folded the same way. Target from
   the critic: 4 screens at 390, 2.5 at 1280.
5. **steady, `server/src/pages.rs:1001`** (UX-39): the applied page's card that says the change
   is applied repeats the Keep line; it can go, or say only what to check.

## Seen for other lanes or the architect

- The "settings file" banner from `454ab73` is a plain warning banner: it stays under the title
  and does not stick (UX-26's rule holds for it).
- `scripts/check.sh` ends `exit 0` only through its own status; my first run printed a clippy
  error I made, and the background wrapper's echo hid the code. Nothing to change in the script.

## Lines in other lanes' files

None.

## The gate

`scripts/check.sh` exits 0 on `6468d06` (the last code commit), with `dev/firmware` `af9db91`
merged: the compiler, no local paths, no merge leftovers, formatting, clippy, **2,204 tests
passed, none failed** (the structure test among them), the board binary. cargo-deny and
cargo-audit: NOT CHECKED (not installed here). `html.rs` stays under its 1,500 lines outside its
tests (the Keep split went into a small `banners` function); `field` did not grow (the select's
button is in its one format string). No `KNOWN` row touched.

Board binary (`aarch64-unknown-linux-musl`, release): **8,406,824 bytes before** (the pages
lane's measure for `e86d931`'s code; not rebuilt here), **8,549,864 after**, of 12,000,000. Most
of the difference is the two `dev/firmware` merges; this lane's part is a stylesheet and markup.

---

# Part 2

`dev/firmware` merged at `d13cf98` (part 1 and the health lane), `21f0ca8` (state, bits, the
pages lane's step A; one conflict: both sides appended a test to `handler_tests.rs`, both kept)
and `41704ef` (state, part 2). Files as in part 1, plus `server/src/keep.js` and the `/prefs`
handler in `pages.rs`; the new `server/src/html/stylesheet.rs`. Scripts as in part 1, plus mine
in `scratchpad/board/look2/`: `devcheck.js` (Devices' actions), `keepbar.js`, `glassoff.js`,
`chip.js` (the Change settings chip), `statecheck.js` (every state table), `twice.py` (column
heads). From part 2 on, every commit was made only after `green.sh` (both crates' tests built and
passed); part 1's UX-34 and part 2's UX-39 each left one failing test in a commit, mended in the
next (`0dc7292`, `2172979`).

| id | state | the test's name | commit | what changed, in one line |
|---|---|---|---|---|
| UX-27 (five actions) | fixed | `html::tests::every_action_of_a_record_is_in_sight` | 0858f3b | a record's actions are a row of their own that wraps; the skins list a narrow table of records; `@container` blocks are scoped |
| UX-39 (its rest) | fixed | `html::tests::the_keep_window_drains_as_a_bar` | 8444ecd, 2172979 | `data-of` on the Keep line, keep.js sets `--keep-left` through the CSSOM, a 2 px bar that empties; none under reduced motion or without JavaScript |
| UX-36 (its rest) | fixed | `handler_tests::glass_is_chosen_on_or_off_and_an_unknown_value_is_refused` | c091f53 | "Glass: on / off" in Layout and theme, kept in `wick_glass`; `data-glass="off"` draws the solid look |
| UX-36 (mended) | fixed | `html::tests::only_a_layer_with_something_under_it_blurs` | 26b57fb | the sheets are 94 % and blurred again: at 86 % with no blur the page's words read through them (see P-7) |
| UX-38 (P-4 b) | fixed | `screen::tests::change_settings_in_the_row_lands_on_the_forms_first_control`, `html::tests::a_link_to_the_form_lands_on_its_first_control` | f3b785b | the chip aims at the form's first control, which takes focus, clear of the bar; an all-advanced form opens; a card under the title goes after the chips |
| State tool | done | `html::tests::the_state_is_a_tool_and_a_phone_finds_it_in_the_menu` | 7e980a6 | `/state` is a tool: in the bar from 1024 px, in Simple's menu below |
| State tables | done | `html::tests::a_wide_table_fits_its_card_or_shows_that_it_goes_on` | baf39fc | four or five word columns: a list under a 720 px card (`records few`); the list's rules written once |
| state needs 2, 3 | done | `screen::tests::a_jobs_state_is_a_reference_fold_after_its_options`, `html::tests::spoken_words_are_read_and_not_shown` | 8a05712 | `job_screen` takes the state's rows (a fold); `TextRole::Spoken` |
| K-16 | not done | | | a head can stick only inside a wrap that never scrolls sideways, and a records list has no head: there is no table it would serve |
| UX-40 | fixed | `html::tests::the_lows_of_the_look_hold` | bf0f514 | the strip above the bar repaints the air |
| UX-41 | fixed | (the same), `screen::tests::a_job_page_links_to_each_of_its_parts_and_its_guide_has_an_anchor` | bf0f514 | hover and press on chips and fold rows; the folds behind one "More on this page" chip |
| UX-47 | fixed | (the same) | bf0f514, 26b57fb | a scrolling well fades; a plan's "What changes" hugs its words |
| UX-48 | fixed | (the same) | bf0f514 | reduced motion: sheets fade 120 ms; reduced transparency and more contrast: sheets solid; forced colours: no blur, Canvas |
| UX-49 | fixed | `html::tests::a_phone_logs_out_from_the_sheet` | 26b57fb | on a phone Log out is the sheet's last row |
| UX-50 | fixed in part | (`the_lows_of_the_look_hold`) | bf0f514 | a sheet grows from its button (scale .6); the phone's tab bar thins on scroll (to 50 px, not 48: see P-8) |
| UX-46 (its rest) | fixed | `html::tests::a_frameless_owners_page_has_the_bar` | 2279327 | the frameless owner's pages have the bar's brand and tools; a quiet connection keeps its half |
| K-17 | fixed in part | (the same) | 2279327 | the live graphs page has the bar; its time axis is `graphs.rs` (need 1) |
| K-36 | fixed | `html::tests::a_column_head_says_a_thing_once` | cd4e7d8 | a column's expert word is left out when the plain name says it |
| K-24 | fixed (by P-1) | (`a_wide_table_fits…`) | baf39fc | the board's radio tables are records on a phone; nothing scrolls |
| K-14 | fixed earlier | | (UI-7) | the Side menu's greys were raised by UI-7; the critic's round 5 read 0 runs under 4.5:1 there |
| K-19 | not real any more | | | Concepts has no panels side by side since UX-35 (each job a shut row) |
| K-18 | fixed earlier | | (K-73) | every tab word on one line from 320 px (`r5-bar.js`: lines all 1) |

## Numbers, before and after (part 2)

- **Devices, five actions** (`devcheck.js`, actions out of sight at 390 / 768 / 800 / 1280 / 1728):
  Simple 0 / 0 / 0 / 2 at the card's edge ("Open a d", the coordinator saw it at 800) → 0 at all
  five, nothing scrolls, actions 28 → 44 px on touch; Tabs 15 / 15 / 15 / 0 / 0 → 0 everywhere;
  Side menu 15 / 0 / 0 / 0 / 0 → 0 everywhere (at 768 it scrolls a few px). Rows in Simple 180
  to 218 px at a desk, 301 to 335 on a phone (every fact and five actions; nothing hidden).
- **The draining bar** (`keepbar.js`, 1280, apply mode): `data-of` 90; `--keep-left` 0.789 →
  0.767 in 2 s, the bar following; reduced motion: no bar, "69 → 67 s left" still counts; no
  JavaScript: no bar, the line 54 px.
- **Glass off** (`glassoff.js`, Status): blurred layers 1 → 0; the bar at night rgba(21,23,30,.7)
  → rgb(23,25,32); the air's glows none. An unknown value: 400, "Glass is on or off, not frosted."
- **Change settings** (`chip.js`, 8 job pages at 390 and 1280): chip in the first screen 15 → 16
  of 16 (Gatekeeper at 390: 939 → 686 px); Tab presses to it 11 to 24; the first control focused
  after Enter 0 → 16 of 16, its top 69 px on a phone (bar ends at 57) and 88 at a desk (72);
  WebKit the same. **The form's top at 1280, with the two test banners → without them** (the
  development note and the simulated machine's paragraph, which a real router does not show):
  wireless network 1,216 → 999; gatekeeper 1,197 → 980; blocklist 1,045 → 828; devices 1,445 →
  1,228; usage 1,326 → 1,109; health checks 770 → 553; This board 923 → 706; backup 944 → 727.
- **State tool** (`r5-bar.js`, `r5-title.js`): five tools and Menu on a phone cut "Concepts" and
  "Lifecycle" at 360 and 390 (every word at 320) and made a 99 px bar at 720 → nothing cut or
  ended in an ellipsis at 320 to 2560; the bar 62 px from 1024; the title whole from 720.
- **State tables** (`statecheck.js`, tables scrolling sideways of 55 to 57, 32 pages): Simple 390
  43 → 2, 800 1 → 0; Tabs 390 10 → 4, 800 1 → 0; Side menu 390 15 → 5, 800 3 → 3. **What stays a
  table, and why:** `stations` and `answers` (mostly numbers, read down their columns: they
  scroll with the fade); `journal-key` (one long key that must not break); in the skins,
  `journal` and `settings-files` (three columns: only Simple lists a three-column table on a
  phone); in the Side menu at 800 the three widest records tables scroll 40 to 80 px (its card is
  780 px, above the skins' 720 threshold, which Tabs' 738 px desk card needs to stay a table).
  WebKit lists them as Chromium does (`@container style()`); a browser without style queries
  scrolls them with the fade.
- **UX-40** (`pixels.js` Status 1280, (30,2) scrolled 400 vs at rest): night rgb(6,8,13) vs
  rgb(17,41,81) → rgb(17,41,81) both; day rgb(238,241,246) vs rgb(202,228,253) → equal.
- **UX-41** (`r5-states.js`): "NOTHING CHANGES" for chip and fold, hover and press, by day and
  night: 6 → 0. Wireless network's chip row 17 chips, 2,502 px at 390 → 4 chips, 639 px.
- **UX-47** (`r5-static.js` plan): name to new value 579 → 276 px at 1280 and 1728.
- **UX-48** (`r5-motion.js`, `r5-rest.js`): reduced motion, a sheet in one frame → 14 frames over
  about 120 ms, translate 0; reduced transparency: sheet rgba(255,255,255,.86) → rgb(255,255,255);
  forced colours: bar `blur(28px)` and 58 % → none and Canvas.
- **UX-49** (390): buttons in the phone's bar 2 → 1; Log out in the sheet, destructive, sending
  `/logout`.
- **UX-50** (`r5-motion.js`, `probe.js`): desk sheet's first frame scale 0.96 → 0.60 (settles in
  386 ms); phone tab bar at scroll 0 / 120 / 400: 64 / 64 / 64 → 64 / 61 / 50 px.
- **UX-46** (`r5-static2.js` "UX-24"): topBar and tabBar false → true on live speed, backup
  upload and import at 390 and 1280; h1InCard false (the pages lane's step).
- **K-36** (`twice.py`, 33 pages): heads that say a thing twice 27 → 0 of 808.
- **The stylesheet**: 100,273 bytes would have been over its 96 KB test with part 1's rules; P-3
  and part 2's `.wick` scope and `table.three` keep it at 94,640.

## Not done, and why (part 2)

- **K-16**: see the table. A sticky head would serve only a table that never scrolls; such a
  table on a phone is now a list.
- **UX-50**: the tab bar stops at 50 px, not 48: its tabs stay 40 px so their reach is 44.
  Bending light at the rim (Chromium's filter only) is left, as the critic said.
- **K-17's time axis** and **UX-46's file field** ("Choose File" is the browser's own) are
  `graphs.rs` and `backups.rs`.
- **Not seen**: Safari itself, glass in WebKit, a real phone, a machine with no GPU; the drain
  bar in WebKit (its timing was read in Chromium only); Firefox (style queries: there the
  four-column lists stay scrolling tables).

## Decisions to propose (part 2)

- **P-6.** A table of four or five mostly-word columns is a list where its card is under 720 px
  (`html::FEWEST_RECORD_COLUMNS`, class `records few`); the list's rules are written once under
  `@container style(--list: 1)`, set by the two size queries.
- **P-7.** A sheet is 94 % solid and blurred (`SHEET_ALPHA`). Part 1 took its blur away by the
  critic's mean-change measure (UX-36); a sheet over a page of words showed them through, sharp.
  A sheet is open only a moment, so its blur costs nothing while the page scrolls; the rail keeps
  none.
- **P-8.** A phone's tab bar holds five: the tools after four (`TABS_ON_A_PHONE`) are in Simple's
  menu below 1024 px and in the bar from 1024. A new tool takes the same road.
- **P-9.** A link to a field's control is `#f-<key>` (`screen::FIELD_ID_START`); a browser
  focuses it. "Change settings" uses it.
- **P-10.** `html::bare_page_start(…, bar)`: an owner's page without the frame has the brand and
  the tools; the login and the refusals do not.
- **P-11.** Wick's own look is scoped by `.wick` (P-3 refined): 94,640 bytes, under the test.

## Glossary rows added (part 2)

None: "Glass" is a word in the sheet ("on", "off"), not a term; "More on this page" is plain.

## Needs from others (part 2)

1. **`server/src/graphs.rs`** (K-17, UX-43): the live graph's time marks, as `figure.history
   p.axis` draws them under `svg.history` (`pictures.rs`).
2. **`server/src/state/page.rs`** (the state lane): the function that makes a job's state rows
   for `job_screen`'s new last argument; `lifecycle.rs:791` then passes them (it passes
   `Vec::new()` now).
3. **`core/src/action.rs`** (state need 4, not this lane's): an `Action` for a server path, so the
   state list's links need not be Markdown.

## Lines in other lanes' files (part 2)

- Rule 3, the call only: `bare_page_start(…, true)` in `graphs.rs:113`, `backups.rs:160`,
  `dropin.rs:217`, `new_end.rs:87`; `(…, false)` in `refused.rs:45`, `refused.rs:97`,
  `pages.rs:1659`. `keep_banner(*seconds, life.keep_seconds(), …)` in `pages.rs:294` and its test
  at `pages.rs:2127`. `job_screen(…, Vec::new())` in `lifecycle.rs:791`.
- Glass, beside the `/prefs` handler: `Asked { glass }` and its line in `Asked::of`, and
  `glass: asked.glass.as_deref() != Some("off")` in `draw`'s one `Frame` (`pages.rs`); `glass:
  true` in each test `Frame` (`pages.rs` twice, `concepts.rs`, `html.rs`). A new test at the end
  of `handler_tests.rs`.

## The gate (part 2)

`scripts/check.sh` exits 0 on `ec7e3f9` (with `dev/firmware` `41704ef` merged): the compiler, no
local paths, no merge leftovers, formatting, clippy, **2,267 tests passed, none failed** (the
structure test among them: `html.rs` under its 1,500 lines once the stylesheet's assembly left
for `html/stylesheet.rs`), the soak (step 3b: 1,100 to 1,137 answers a second, 0 broken), the
board binary. cargo-deny and cargo-audit: NOT CHECKED (not installed here).

Board binary (`aarch64-unknown-linux-musl`, release): **8,549,864 bytes** at the end of part 1,
**8,722,848** now, of 12,000,000. Most of the difference is the merges (state, bits, health,
the pages lane's step A); this lane's part is markup, a stylesheet and two small checks.
