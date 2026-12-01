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
