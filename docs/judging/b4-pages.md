# The pages builder's record, second half, part 1

Lane: `dev/b4-pages`, from `dev/firmware` at `a241d6c`; `dev/firmware` merged at `5a93cf5`
(with ARCH-1 at `7c66ae7` and ST-1 at `17f8292`) and again at `ac55108`. Files: `server/src/html.rs`,
the new `server/src/html/rows.rs` and `server/src/keep.js`, `style.css`, `base.css`, `text.rs`,
`concepts.rs`, `server/src/skins/`; `core/src/field.rs`, `screen.rs`, `theme.rs`;
`packages/router/src/jobs/door_forwarding/` (UI-16); one label of `packages/router/layouts/simple.json`
(UI-14); `README.md`, one sentence (K-73).

Every number was measured with the headless browser of `SWARM-RULES.md` (Playwright driving
chrome-headless-shell), on `--machine simulated --dev --mode apply`, `127.0.0.1:8270`, settings
and scripts under `scratchpad/board/pages2/`, the use department's scripts copied there with the
port changed (`railtab.js`, `skipfield.js`, `banners.js` from `contrast.js`, `t258.js`, `warn.js`,
`tabcut.js`, `k42.sh`, `tiles.js`, `door16.js`, `swatch.js`). "Before" is the build of `a241d6c`
(or the commit before the mend), "after" the build of the mend. Each test below was seen failing
first.

| id | state | the test's name | commit | what changed, in one line |
|---|---|---|---|---|
| UI-22 | fixed | `html::tests::the_menu_comes_before_the_page_it_sits_beside` | cde4120 | the menu is written before `main` in every layout, right after the bar; the skip link stays the first stop |
| UI-23 | fixed | `theme::tests::a_warning_banner_is_amber_and_its_words_read`, `html::tests::a_skins_words_read` | b549756 | Side menu: four tokens of its own for a banner's link, Undo now and Keep's greens; Simple: the night problem colour `#ffa8a0` |
| UI-24 | fixed | `html::tests::a_skins_content_controls_fit_a_finger_on_a_phone` | e7bbd0e | in both skins' narrow block: chips, folds, parts, sub-tabs and a card's links 44 px tall, a "?" 24 by 24 |
| UI-30 | fixed | `html::tests::the_keep_countdown_warns_once_before_it_ends` | 9c463fd, 2132f91 | one polite live region, filled once at `KEEP_WARNING_SECONDS` (20) left; at zero the page comes back at `#main`; the script is `keep.js` |
| K-73 (UX-31) | fixed | `html::tests::every_tab_has_a_sign_and_one_tab_is_current` | fc16a11 | the fourth tool is "Lifecycle"; a tool's word is nine letters at most; under 360 px a tab is as wide as its word |
| K-42 | fixed | `screen::tests::on_this_page_names_a_heading_once_however_many_anchors_lead_to_it` | b4d6c19 | "On this page" names each heading once, at its first anchor |
| UX-23 (its rest) | fixed | `html::tests::a_tile_holds_one_figure_and_says_why_under_the_tiles`, `concepts::tests::metrics_and_folds_draw_as_plain_html` | d16899a | a tile's name is a `span.name` clamped to two lines; the whole name is in the term's title |
| UI-14 (its label) | fixed | `html::tests::simples_menu_calls_the_presets_what_their_page_does` | aae77f2 | Simple's menu says "Hardening presets" |
| K-37 (core, part 1) | fixed | `screen::tests::an_emptied_field_that_keeps_what_is_there_is_no_change` | 1deebbc | `Field::empty_keeps()`: emptied, such a field is not a row of "What changes" (the job's line is a need) |
| K-37 (core, part 2) | fixed | `field::tests::one_problem_on_many_lines_is_said_once` | e34c86f | `Changes::lines` says each reason once with its lines: "Lines 1, 3 and 4: ..." |
| BB-L1 | fixed | `field::tests::an_invisible_character_is_refused_by_name`, `html::tests::an_invisible_character_is_shown_not_obeyed` | 45ddba3 | a value with a hiding or reordering format character is refused by its code point; `escape` draws one as U+FFFD; the list moved to core |
| BB-L8 | fixed in part | `field::tests::a_list_given_two_ways_is_refused` | 2e6489a | `Changes::check` refuses a list given twice with two values; the server must pass both (a need, steady) |
| UI-16 | fixed | `field::tests::a_row_problem_names_its_row_and_column`, `door_forwarding::tests::a_bad_door_names_its_row_and_column_and_the_protocol_is_a_choice`, `html::tests::a_problem_in_a_list_drawn_as_rows_is_tied_to_the_rows_and_marks_the_line_it_names` | 51b897e | `Changes::rows` names the row and column; only that cell is marked; tcp, udp or both is a choice |
| UX-20 (steady's need 1) | fixed | `html::tests::each_kind_of_drop_has_a_hue_of_its_own` | e2524a4, 76a463c | `.swatch` 8 px square in its lane's colour, in `style.css` and `base.css` |
| UI-26 (steady's need 7) | fixed in part | `html::tests::a_field_asked_for_first_takes_the_focus` | 0bb10c9 | `Field::autofocus()`, drawn as `autofocus`; the password page's line is a need |

## Numbers, before and after

- **UI-22** (Simple, 1280 px, Tab presses from the top): to the rail on Status, Wireless network,
  Gatekeeper, Devices **58, 79, 154, 38 → 9, 9, 9, 9**. To the first field of the job's form by
  Tab alone: 27, 28, 29 → 37, 41, 39 (the rail, about 10 stops, now comes first, as on screen); by
  the skip link (Tab, Enter, then Tab): **22, 22, 23**. At 390 px the menu is a popover sheet: the
  first field stays at 28 to 30. `menu before main` on every page.
- **UI-23** (text in the banners while a keep waits, 3 layouts x Status, Wireless network,
  Gatekeeper x desk and phone x day and night = 72 views, plus the "no firewall" banner's 36):
  **54 runs under 4.5, lowest 3.39 → 0, lowest 4.77** (Tabs' "development mode" badge, untouched).
  Side menu lowest 3.39 → 5.67; Simple by night 4.15 → 5.24.
- **UI-24** (`t258.js`, folds open, help shut, 6 pages): failing targets **Tabs 32 at 390 and 47 at
  320, Side menu 43 and 39 → 0, 0, 0, 0**; Simple 0 → 0. Desk look unchanged (rules only under 720 px).
- **UI-30** (`warn.js`, the page's clock run forward): the region `#keep-warning`
  (`aria-live="polite"`) is empty at 21 s left, says "20 seconds left to keep the change. Press
  Keep, or it is undone." at 19 s, and is filled **once**. Before: no live region.
- **K-73 / UX-31** (`tabcut.js`, a word cut in the phone's tab bar): **1 at 390, 2 at 320 ("Concepts"
  too), 1 at 200 % → 0, 0, 0**.
- **K-42** (`k42.sh`, all 29 job pages): repeated chips **7 on 5 pages → 0**.
- **UX-23** (`tiles.js`, 159 tiles on 29 pages): names over two lines **11 at 390, 6 at 1280 → 0, 0**.
  The tallest tile (201 and 213 px) is a value that is a sentence: K-74, the jobs' words.
- **UI-16** (`door16.js`, `game tcp 25565 10.77.0.999` in row 1): cells marked **5 → 1**; "Line 1:"
  → "Row 1, device address (:its door): ..."; protocol a text box → a select.
- **BB-L1**: `hostname=abc` + U+202E by the form: 200 with "The router's name holds an invisible
  character (U+202E) that hides or reorders text. Type it again without it."; the agent's propose
  goes through the same `Changes::check`.
- **UX-20**: the four swatches on Status, 0 px (no rule) → 8 px, each equal to its timeline lane's
  fill in all three layouts by day and by night (6 views).

## Decisions to propose

- **P-1.** The menu comes before `main` in every layout (UI-22). A layout whose menu is drawn
  elsewhere on screen must say so in the page order too.
- **P-2.** One list of invisible format characters, `wick_core::field::FORMAT_CHARACTERS`: a field
  refuses them, the page draws them as U+FFFD, the agent's text drops them (BB-L1).
- **P-3.** A list drawn as rows reads with `Changes::rows`, its reader naming the column it could
  not read; problems say "Row N, <column>" in the inputs' own words (UI-16). The jobs that still
  write their own "Line {}" loop (gatekeeper, load balancing, schedules, software, tailscale) would
  get K-37's grouping by calling `Changes::lines`.
- **P-4.** A tool's word in the bar is nine letters at most (K-73); a page keeps its own title.

## Glossary rows added

None: "Lifecycle" names the page `lifecycle` already had; no new word.

## Needs from others

1. **steady, `server/src/pages.rs:1283`** (UI-26): `.without_guide();` becomes
   `.without_guide().autofocus();` (the password asked again takes the focus).
2. **steady, `server/src/pages.rs:911-914`** (BB-L8), in `rows_to_lines`, so both ways reach
   `Changes::check`, which refuses them:
   ```rust
   let rows_text = lines.join("\n");
   match plain_box {
       // Both changed, two ways: Changes::check refuses them (BB-L8).
       Some(text) if text != current && rows_text != current => out.push((list, rows_text)),
       Some(text) if text != current => {}
       _ => {
           out.retain(|(k, _)| *k != list);
           out.push((list, rows_text));
       }
   }
   ```
3. **`packages/router/src/jobs/system/mod.rs:244`** (free folder; K-37): the hostname field's
   closing `),` becomes `)` + `.empty_keeps(),`. The same for the five fields whose help says "Leave
   empty to keep the current one" (`grep -rn "Leave empty to keep" packages/router/src/jobs`).
4. **docs lane**: nothing quoted changed; `docs/learn/18` names the page "How a change happens",
   which is still its title.

## For the departments to check again

- **Use**: UI-22 (the rail in 9 presses), UI-23, UI-24, UI-30, UI-16, UI-14's label.
- **Critic**: UX-31 (with K-73), UX-23's two lines, the skins' phone targets (UI-24), the swatches.
- **Black box**: BB-L1 (U+202E, U+200B, BOM by form and by MCP), K-37's two parts.

## Seen for the architect

- `html.rs` stands at the 1,500-line limit; two parts left it here (`keep.js`, `html/rows.rs`).
  ARCH-10 (part 2) moves the rest.

## Lines in other lanes' files

`docs/engineering/concepts.md` section 4: one added row for `server/src/html/rows.rs` (the concept
test asks a row of every server module). `README.md`: one sentence names the tool "Lifecycle".
Nothing else outside this lane's files.

## The gate

`scripts/check.sh` exits 0 on `7cf3275` (the last code commit, "html: a field's
attributes in one line"), with `dev/firmware` `ac55108` merged: the compiler, no local paths, no
merge leftovers, formatting, clippy, **2,114 tests passed, none failed** (the structure test among
them: `html.rs` under 1,500 lines, `field` 127 of its known 128), the board binary. cargo-deny and
cargo-audit: NOT CHECKED (not installed here).

Board binary (`aarch64-unknown-linux-musl`, release): **8,406,824 bytes** after, of 12,000,000.
Before: not built by this lane; the steady lane measured 8,356,664 on its part 1, which is in
`dev/firmware` `5a93cf5`. The difference also carries the roads, install and docs merges of
`ac55108`; this lane's own part is markup, a stylesheet, a script file and core checks.
