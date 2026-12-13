# The look, round 6 (b6-look)

Lane `look`, branch `dev/b6-look`, from `dev/firmware` at `3c74d92` (html.rs split into
`html.rs`, `html/frame.rs`, `html/markdown.rs`, `escape.rs`). Port 8287. Files: `server/src/style.css`,
`server/src/html.rs` (the table renderer and its tests); for UX-55, given to this lane by the
coordinator, `server/src/state/page.rs` (its list's drawing and one test).

Numbers come from the critic's round-6 scripts (`scratchpad/board/ux/r6/`), copied unchanged
into `scratchpad/board/look3/` with the port set to 8287. "Before" is the critic's own reading on
`3c74d92` (re-run here for UX-51: the same figures), "after" the build of `b1b6228`. Each new
test was seen failing against `dev/firmware`'s stylesheet (UX-51, UX-53, UX-54) or did not
build without the new function (UX-55).

| id | state | the test's name | commit | what changed, in one line |
|---|---|---|---|---|
| UX-51 | fixed | `html::tests::an_open_fold_never_widens_the_page` | b1b6228 | the fold's slot has one `minmax(0, 1fr)` column and its child `min-width: 0`: wide content scrolls in its own wrap |
| UX-53 | fixed | `html::tests::a_records_facts_line_up_from_record_to_record` | b1b6228 | a records column holding a sentence in any row is `wide` in every row, so each fact has one place |
| UX-54 | fixed | `html::tests::the_keep_line_has_even_insets_and_concentric_corners` | b1b6228 | one inset (9 px) all round; the corner is the buttons' radius plus the inset (`--keep-radius`) |
| UX-55 | fixed | `state::page::tests::each_table_of_the_list_is_a_shut_row` | b1b6228 | each table of `/state` is a shut row "Name: N rows, size"; an unread age says "none yet" |
| UX-52 | not this lane's | | | the Status tiles are the shared lane's (`status.rs`) |

## Numbers, before and after

- **UX-51** (`r6-foldwide.js`, Chromium, 390, every fold clicked open): the page widened on 59
  folds, `docW` 392 to 4,164 px (Status "Recent changes" 4,164, wifi "Best channel" 1,224,
  Gatekeeper 3,506, Blocklist 2,953, Backup 3,538, all 29 Concepts rows 396 to 539) → `docW` 390
  on every fold of all ten pages. `r6-wkfold.js` (WebKit 26): 750 → 390. The script also counts a
  box whose edge passes the screen inside a wrap that scrolls (a long command in a table cell, a
  journal line): that is the ticket's own "expected" (the content scrolls in its wrap, not the
  page). Counting only boxes no scrolling wrap clips (`r6-foldwide-unclipped.js`, the critic's
  script with that one condition): 0 on all ten pages.
- **UX-53** (`r6-records.js`): "hardware address" at x 395, 395, 979 and "signal" at 979, 979, 784
  in the three records at 1280 → each label at one x in every record at 768, 1280 and 1728
  (1280: address 395, how 589, signal 979, hardware address 395 on the second line, lent until
  589, actions 395).
- **UX-54** (`r6-keeppad.js`, apply mode): words 23 px in and "Undo now" 7 px from the right, top
  and bottom at 1280; 19 against 9 on a phone → 10, 10, 10 and 10 at 390, 768, 1280 and 1728. The
  line is 60 px at a desk (was 54), its corner 30 = the buttons' 20 + 10. The draining bar starts
  at the corner's radius, inside the straight part.
- **UX-55** (`r6-overflow.js`): `/state` 15.6 → 4.0 screens at 390, 10.1 → 3.2 at 768, 9.6 → 3.2 at
  1280; nothing past the screen at any width.

## Not done, and why

- **UX-52** belongs to the shared lane (`status.rs`), as the brief says.
- **The `r6-foldwide.js` count of 0** as the critic wrote it: a long command or journal line in a
  table cell is wider than a phone by nature; it now scrolls in its wrap with K-15's fade. The
  page is never wider than the screen. P-12 asks the critic to count boxes outside a scrolling
  wrap.
- **Not seen**: Safari itself, a real phone; WebKit only for UX-51.

## Decisions to propose

- **P-12.** A fold's slot is one column no wider than its card (`minmax(0, 1fr)`): what is wider
  scrolls inside its own wrap. A probe of "too wide" counts boxes no scrolling wrap clips.
- **P-13.** In a list of records the wide columns are decided per column, not per cell, so every
  record has the same shape.
- **P-14.** The Keep line's inset is one number (`--keep-inset`) and its corner is derived
  (`--keep-radius`), like `--field-radius`.

## Glossary rows added

None.

## Needs from others

None. The state list's builder (`wick_core::state::list`, core, ST-1's owner) still writes "-" for
an unread age; `page.rs` says "none yet" in its place. Writing it there once would let the API's
JSON say it too.

## Lines in other lanes' files

`server/src/state/page.rs`: `rows_as_folds` and `table_row_as_fold`, the one call in
`list_screen`, one import, and one test, by the coordinator's assignment of UX-55.

## The gate

`scripts/check.sh` exits 0 on `8705b36` (the code is `b1b6228`; `dev/firmware` `3c74d92` is its
base, unmoved): the compiler, no local paths, no merge leftovers, formatting, clippy, **2,280
tests passed, none failed** (the structure test among them), the soak (1,082 answers a second,
0 broken), the board binary. cargo-deny and cargo-audit: NOT CHECKED (not installed here).

Board binary (`aarch64-unknown-linux-musl`, release): **8,742,264 bytes**, of 12,000,000. Before:
not built here (this lane's change is a stylesheet's lines, one renderer helper and one page's
drawing).
