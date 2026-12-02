# The look toward 10 (b6-look2)

Lane `look`, branch `dev/b6-look2`, from `dev/firmware` at `f7fddf5`. Port 8292. Files:
`server/src/style.css`, `html.rs`, `graphs.rs` (given for UX-43), `pictures.rs` (the history's
caption; this lane's in round 1), `core/src/screen.rs`; for UX-42 the channel map's drawing,
`packages/router/src/jobs/wireless_network/channel_map.rs` (no lane's this round: its sizes,
its labels' spacing, one split and one test). Not touched: `jobs/devices/`, `pages.rs`.

Numbers come from the critic's scripts (rounds 5 and 6, `scratchpad/board/ux/`), copied into
`scratchpad/board/look4/` with the port set to 8292; "before" is the critic's round-6b reading
on `f7fddf5` or my run of the same script on the build before the change.

| id | state | the test's name | commit | what changed, in one line |
|---|---|---|---|---|
| UX-43 | fixed | `graphs::tests::a_live_graph_has_time_marks_and_its_figures_are_tiles`, `pictures::tests::a_historys_figures_are_tiles_under_a_short_caption` | f7cf834 | the live graph has time marks and its figures are tiles; a history's caption is its name, its figures tiles |
| K-17 (its rest) | fixed | (the first) | f7cf834 | the live graph's time axis |
| UX-42 | fixed in part | `channel_map::tests::every_word_is_12_px_and_no_two_channel_numbers_meet`, `html::tests::one_type_scale_is_used` | 701b180 | every word in the channel map is 12, its channel numbers never meet, the map is never shrunk; code in a cell is 12 at least. The grey first paragraph is the jobs' words (need 1) |
| UX-45 | fixed | `html::tests::a_sentence_is_said_under_the_tiles_not_in_one` | 68b52ce | a tile holds a figure; a sentence is said under the tiles |
| UX-50 (its rest) | fixed in part | `html::tests::a_sheet_flows_out_of_its_button_and_the_glass_catches_light` | efddb14 | a sheet's outline flows out of its button; the glass catches light at its edge. No true refraction (see below) |
| switch, select hover | fixed | `html::tests::a_switch_and_a_select_answer_the_pointer` | 27e3b58 | both answer hover by day and by night |
| K-21 | fixed | `screen::tests::the_lifecycle_is_a_timeline_of_six_steps_with_their_code_folded` | cfa7230 | the Lifecycle page is a timeline of six steps, each one's code one shut line |

## Numbers, before and after

- **UX-43, K-17**: the live graph (`r6b-graphs.js`: the critic's `r5-graphs.js` pasting the new
  markup, as its own pastes round 5's, since the simulated counters never move): `timeMarks`
  false → true at 390, 1280, 1728, day and night; its figures a 154-character-class sentence →
  three tiles (received now, sent now, highest). A history's caption (`pictures.rs`): its figures'
  sentence (154 to 200 characters) → its name (under 60), the figures as five compact tiles; the
  sentence stays the picture's spoken label.
- **UX-42** (`type.js` with every fold open, wireless network, status, gatekeeper, This board, at
  390 and 1280): sizes under 12 px 9, 10 (the channel map) and 11.96 (code in a cell) → none. On a
  phone the map was drawn at 0.46 of its size (its 9 px about 4 px on the glass); it keeps its 720
  and its card scrolls.
- **UX-45** (`r5-static.js` "UX-23", 8 pages at 390, 1280, 1728): grid heights 104 to 168 → 104 on
  every page; sentences in tiles 2 → 0.
- **UX-50's rest** (`morph.js`): a sheet's clip from the button's capsule (`inset(0 0 calc(100% -
  40px) calc(100% - 176px) round 999px)`) to the whole sheet in about 400 ms, scale .6 → 1; the menu
  and the phone's sheet the same from a tab. **No-GPU frame rates** (`r5-nogpu.js`, SwiftShader):
  62 fps at 1280 and 115 at 390 as built (the critic read 65 and 118; with a glint that slid with
  the scroll they fell to 27-29 and 66-81, so it does not slide).
- **Switch, select** (`r5-states.js` HOVER, day and night): "NOTHING CHANGES" ×4 → a background
  change ×4.
- **K-21** (`r6-overflow.js /lifecycle`): 35.5 → 5.0 screens at 390, 23.2 → 3.2 at 768, 21.6 → 3.2 at
  1280; nothing past the screen.

## Not done, and why

- **True refraction** (UX-50, the iOS lens: the page bent under the glass's edge). The web draws
  it only as a backdrop filter through an SVG displacement filter, which Chromium alone renders;
  a map that bends only the edge needs an image, which the CSP allows only from this server (a new
  served asset). Safari and a phone with no GPU would see the frosted glass they see now, and a
  displaced backdrop repaints each frame (the sliding glint alone halved the no-GPU frame rate). I
  propose it waits for P-15's answer.
- **UX-42's grey first paragraph**: the jobs' words (`Node::muted` first lines), need 1.
- **K-22** (the keep countdown and an agent's banner seen live by a test): not in this brief.
- **Not seen**: Safari itself, a real phone, glass in WebKit.

## Decisions to propose

- **P-15.** Refraction at a glass edge: either (a) served `/lens.svg` displacement map and a
  Chromium-only backdrop filter, accepting its frame cost there and plain frost elsewhere; or (b)
  the still glint and the button-to-sheet morph are the glass this product draws. The owner's
  call: it is the word "liquid".
- **P-16.** A tile holds a figure: a value longer than a short value (16 characters) is said under
  the tiles, in the card's words; its tile says "said below".
- **P-17.** A picture's words are 12 px or more on the glass: a picture keeps its size and its
  card scrolls rather than shrink it.
- **P-18.** A history's caption is its name; its figures are the same tiles as everywhere.

## Glossary rows added

None.

## Needs from others

1. **The jobs** (UX-42's rest): a card's first paragraph as `Node::body`, `Node::muted` only for
   "Read from…" notes (`b1-ux.md` need 7, still open).

## Lines in other lanes' files

`packages/router/src/jobs/wireless_network/channel_map.rs`: `TYPE_PX`, `LETTER_PX` 6 → 7,
`LINE_PX` 12 → 14, every `font-size` from those, `fn ticks` (the label loop, moved out of `svg`),
one test, and K-54's test reading the constants.

## After merging `dev/firmware` 53cd1ae (the live dashboard)

The merge put the stylesheet at 101,189 bytes (its test asks under 98,304) and a sixth tool, Live,
in the bar: the brand wrapped at 1280 and the page's title was cut at 1024 (107 px of 134) and
1280 (89). Mended in `a later commit` of this branch:

- **P-19.** Wick's own look is scoped by `.wick` plainly (`.wick x`, not `:where(.wick) x`): every
  rule of the look gains the same one class, so their order is as written, and nothing outside the
  look competes with them; the skins keep `:where()`. 95,277 bytes.
- The brand stays on one line; Layout and theme is its sign alone up to 1439 px; from 1024 to
  1279 the bar's gaps and the tools' padding are 10 px. `r5-title.js`: the title whole at all 12
  widths; `r5-bar.js`: nothing cut, one row of 62 px from 1024.

## The gate

`scripts/check.sh` exits 0 on `766d376` (`dev/firmware` `44f628e` merged): the compiler, no local
paths, no merge leftovers, formatting, clippy, **2,315 tests passed, none failed** (the structure
test among them), the soak (1,103 answers a second, 0 broken), the board binary. cargo-deny and
cargo-audit: NOT CHECKED (not installed here).

Board binary (`aarch64-unknown-linux-musl`, release): **8,835,352 bytes** of 12,000,000 (8,763,280
on this branch before the two merges of `dev/firmware`; most of the rest is theirs).
