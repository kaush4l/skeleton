# UX: the critic's issues (round 4, the look and the motion)

Build under test: `2ee50c7` on `dev/firmware`, the debug `wickd` named in `UNDER-TEST.txt`
(SHA-256 `936b93d9…762efd`, checked), `--machine simulated`, on `127.0.0.1:8335`. Layout: Simple
(wick's own look), plus the pages with no frame. Judge: the UX critic. Date: 2026-12-01.

## Verdict

**5.5 out of 10. Not there.** Under the pages is a real design system: tokens in one place, every
state drawn, text that passes AA on the glass by day and by night (7,107 runs of text measured, no
real miss), calm answers to reduced transparency, more contrast and forced colours, page
transitions that run, two skins the glass did not leak into. On top of it the pages are not
composed, and five things break in plain use. A job page is one column of 14 equal boxes, 16 to 70
phone screens long, with the form ten screens down and a whole guide chapter (35,288 px) poured
into a glass card; the only menu sits at the very end of that. The Devices table sets "-46 dBm"
one character to a line at 1280 px. Closing a help note on a phone sets the field's label one
letter to a line for 400 ms. The top bar cuts "How a change happens" at every width from 1440 px.
And the glass is on the wrong layer: 16 to 22 blurred layers a page sit on cards with nothing
behind them (switching the blur off changes no pixel by more than 6 levels of 255), while the
layers that do float on a phone (the bar, the sheet) are solid. It is a tidy frosted-card look of
2021, not Liquid Glass, and not yet a page a hand or a desk can use without scrolling for a
minute. Better than round 1 (5/10) by half a point; "better than before" is not the bar.

**One thing every earlier picture got wrong.** The headless browser's default compositor is a
software one; it draws a 28 px backdrop blur with a sparse kernel, so sharp ghost text shows
through every bar (a lab page with nothing but one blurred bar shows it too:
`shots/blurlab/gpu-default.png` beside `shots/blurlab/gpu-metal.png`). The builder's and the first
critic's pictures were all drawn that way. Mine are drawn by the GPU compositor
(`--use-angle=metal --enable-gpu`, in `lib.js`); the software ones are kept in
`shots/pages-software/`, `shots/cu-software/` and `shots/blur/` only to compare.

Where things are: scripts and pictures are in the critic's scratch folder, `board/ux/` beside this
file's `board/issues/` (the scratch root is
`scratch/board/ux`;
scrub that one line when this file is copied into the repo). Every picture below is
`shots/<folder>/<name>.png` under it; every command is `node <script>.js …` run there with the
server up.

## What was covered

| What | Number |
|---|---|
| Pages opened (Simple layout and frameless) | 17: status, wireless network, gatekeeper, blocklist, devices, usage, health checks, live graphs, concepts, a plan, This board, backup job, backup upload, DD-WRT import, guide, lifecycle, login (with and without a password set) |
| Sizes and themes | 390×844, 768×1024, 1280×900, 1728×1117; light and dark; the bar also at 17 widths from 320 to 1920 |
| Pictures taken | 824 (about 530 on the GPU compositor; 292 software ones kept aside) |
| States captured | rest, hover (6 kinds), keyboard focus (14 Tab stops through a form and 9 named controls), pressed (6), disabled (set by hand: no page writes one), open help (3 field kinds), open select (short and 36 options), the sheet (desk and phone), the phone menu, a field with an error (2 fields, 4 views), a wrong login |
| Computed styles read | 102 selectors a page; every text run of 11 pages tallied for size, weight, leading, tracking (6,327 runs at a desk); radii, gaps, paddings, shadows, blurs and transitions tallied |
| Motion sampled every frame | fold, help note (3 kinds × 2 sizes × open and close), switch knob, menu section, sheet (desk and phone), select list; page change and the graphs' reload filmed (screencast frames); the same under reduced motion |
| Text contrast on the drawn glass | 7,107 runs (7 pages, up to 6 screens each, 4 views); below AA: 0 by day; by night 25, every one a line cut by a floating bar's edge or by the window's top |
| Glass probes | 8 layers with blur on and off (pixel difference), 9 lab variants |
| Skins checked for leaks | Tabs and Side menu × 3 pages × 3 views: 0 blurs, 0 squircles, 0 springs, 0 capsules, 0 rims; page change there has no animation (done in 35 ms) |
| Preferences checked | reduced motion, reduced transparency, more contrast, forced colours |
| Files read | `server/src/style.css` (all 1,501 lines), `core/src/theme.rs` (tokens), `docs/judging/swarm-ux.md`, parts of `html.rs`, `monitor.rs`, `pictures.rs`, `graphs.rs` |

## The builder's ten round-2 claims

| # | Claim | Result | Evidence |
|---|---|---|---|
| 1 | The page comes first; the menu follows it; only the page's section is open | **Holds** (and causes UX-2) | h1 at y 126 at 1280; `shots/states/menu-p-light.png`; the menu starts at y 47,690 of 48,453 on a phone |
| 2 | Phone sheet: fixed, 12 px from each side, above the tab bar, opaque | **Holds** | left 12, right 12, bottom 76, width 366 (`shots/states/states.json`); `shots/states/sheet-p-light.png` |
| 3 | Glass blurs (names only on leaves) | **Holds on a GPU compositor** | `shots/blur-gpu/tabbar-phone-1-built.png` against `-2-blur-off.png`: 35 % of pixels change, no letter readable. The builder's own proof picture came from the software compositor, which cannot show it either way |
| 4 | One edge at the corners | **Holds** | `shots/sheets/corners-light.png`, `corners-dark.png` (card, bar, menu card, 4× magnified) |
| 5 | All four tools show (tablet) | **Partly** | none cut from 720 to 1439; **"How a change happens" is cut at 1440, 1536, 1728 and 1920** (`shots/bar/bar-1728.png`): UX-5 |
| 6 | Numbers stay with their units; moments stay whole | **Partly** | moments hold; a number that shares its cell with a badge does not: "-46 dBm" is 6 lines at 1280 and 2 at 1728 (`shots/cu/devices-table-d1280-light.png`, `devices-table-d1728-dark.png`): UX-3 |
| 7 | Row actions are buttons on one line | **Holds** (too heavy: UX-19) | same pictures |
| 8 | Menu rows: quiet hover, straight separators, 44 px on touch | **Holds** | `shots/states/menu-hover-d-light.png`; rows 44, headings 44 on touch |
| 9 | Frameless pages follow the chosen theme | **Holds** | `data-theme` on graphs, backup upload, import, login (`shots/pages/graphs-d1280-dark-top.png`, `shots/login/login-d1280-dark.png`) |
| 10 | Forms from 720: one control edge, a near "?", a "?" that stays put | **Partly** | one edge at x 383: holds; the "?" does not move: holds (0, 0); **the "?" is still 202 px from a text field and 695 px from a switch**; and opening jumps 8 px, closing breaks on a phone: UX-4, UX-11 |

## Scores (1 to 10)

| Page | Phone 390 | Desk 1280 / 1728 | The one-line reason |
|---|---|---|---|
| Status | 5 | 5.5 | a clear top; then 16 screens of equal boxes; the devices table breaks; four grey drop badges |
| Wireless network (19 fields) | 4 | 5 | 57 phone screens; the form is fine once found, 10 screens down |
| Gatekeeper | 3.5 | 4.5 | 70 phone screens; 17 chips before any content |
| Blocklist | 4 | 5 | 39 phone screens; a tile 279 px tall for one sentence |
| Devices | 4 | 3.5 | the main table sets a value one character to a line at 1280 |
| Usage | 5 | 5 | names drawn as text fields; a button 1,034 px wide |
| Health checks (histories) | 5 | 5 | plots with no scale, no time, no legend, 60 px tall |
| Live graphs | 4 | 5 | no bar, the title inside a card, the pace control folds into a blob at 390 |
| Concepts | 4 | 5 | boxes in boxes in boxes; 93 of 162 tiles hold a sentence |
| A plan | 6.5 | 6.5 | the one page that is about one thing |
| Login | 7.5 | 7.5 | composed; the air earns its keep here |
| This board | 4 | 5 | "phy0" split inside a field-like box; tiles 105 to 274 px |
| Backup upload | 6 | 5.5 | clear; a card glued to the top with a 1,034 px button |
| **Overall** | **4.5** | **5.5** | **5.5 for the system, held down by the pages** |

## All tickets

| id | severity | kind | title |
|---|---|---|---|
| UX-1 | High | gap | A job page is one column of 14 equal boxes, 16 to 70 phone screens long; the form sits ten screens down |
| UX-2 | High | gap | Nowhere to go from where you are: the only menu is at the end of the page, a phone has no bar once it scrolls, no title stays in sight |
| UX-3 | High | bug | Tables break words: "-46 dBm" one character to a line at 1280, "phy0" and "ignore_broadcast_ssid" split, rows 111 to 134 px |
| UX-4 | High | bug | Closing a help note on a phone sets the label one letter to a line and the row jumps 190 px; every open jumps 8 px |
| UX-5 | High | bug | The top bar cuts "How a change happens" from 1440 px up, touches both window edges from 720 to 1108, and misses the card edges by 1 and 5 px |
| UX-6 | High | gap | Glass is on the layer that does not float and missing from the ones that do |
| UX-7 | Medium | bug | A band of plain air is painted over the top 22 px of every page at rest (a black strip at night) |
| UX-8 | Medium | gap | Type: 14 sizes, 6 weights and 9 leadings on a 6-step scale; a card's name is smaller than its sub-heading |
| UX-9 | Medium | gap | History pictures have no scale, no time marks and no legend, and are 60 px tall by 1,034 wide |
| UX-10 | Medium | gap | "On this page" is up to 17 blue pills that take a third to half of a phone's first screen |
| UX-11 | Medium | bug | Forms at a desk: the "?" is 202 to 695 px from its control; notes and errors start at the label's edge |
| UX-12 | Medium | bug | Reduced motion is not honoured where the most moves: a 2,205 px fold still takes 405 ms |
| UX-13 | Medium | gap | Motion that does not say where things went: menu sections snap, the sheet has no exit and comes down onto a bottom anchor, the select list opens upward from a top origin |
| UX-14 | Medium | gap | The phone sheet is a solid card 2.9 px above the tab bar: no scrim, no handle, opened from the far corner |
| UX-15 | Medium | gap | The phone tab bar is four words: no pictures, 12.5 px, nothing current on a job page |
| UX-16 | Medium | gap | At a desk a name and its value are 662 to 776 px apart, and 41 % of every card is empty |
| UX-17 | Medium | bug | Warning banners are grey mud with the deepest shadow in the system |
| UX-18 | Medium | bug | A name in a table's first column is drawn as a text field |
| UX-19 | Medium | gap | Buttons: nine 40 px capsules in a three-row table, three buttons 1,034 px wide, actions as underlined links, a blue glow |
| UX-20 | Low | gap | Colour means two things in one card: the kind of drop on the timeline, "still going" in the list under it |
| UX-21 | Low | bug | Components not finished in every state: a disabled segment looks enabled; a square focus box 1,034 px wide; a select two lines tall |
| UX-22 | Low | gap | Shape: 10 radii, corners concentric only on a phone, three left edges on every page |
| UX-23 | Low | gap | Number tiles: 105 to 274 px tall in one grid; a sentence where a number goes |
| UX-24 | Low | gap | Pages with no frame put the title inside a card and stretch their button; the pace control breaks at 390 |
| UX-25 | Low | gap | On touch: card titles and job links 24 to 26 px tall, chips 32, switches 31 |

Counts: 6 High, 13 Medium, 6 Low.

---

### UX-1 · High · A job page is one column of 14 equal boxes, 16 to 70 phone screens long; the form sits ten screens down
- **Kind:** gap
- **Where:** every job page in Simple (`main > .column`), drawn from the view tree; `server/src/style.css:637` (`.card`), `:452` (`main`). Seen on wireless network, gatekeeper, blocklist, devices, usage, health checks, This board, backup.
- **Picture:** `shots/pages/wifi-p390-light-full.png`, `shots/sheets/desk-full-light-1.png`, `-2.png`, `-3.png`
- **Seen:** page heights (px, phone / desk 1280): gatekeeper 58,940 / 32,998 (70 / 37 screens); wireless network 48,355 / 28,455 (57 / 32); blocklist 32,928 / 20,454; health checks 22,148 / 12,182; This board 20,535 / 11,784; usage 17,309 / 10,296; devices 13,146 / 7,874. On wireless network: 14 cards of the same width, fill, radius and shadow; "Change settings" (the reason to come) starts at y 8,368 on a phone and 6,806 at a desk; "Learn: the guide for this page" is one card 35,288 px tall on a phone (42 screens; its text alone is 18,122 px at a desk); "What this page may read…" and "What was read just now…" weigh the same as the state and the form. On a phone the first card starts at y 769 to 897 on six of the eight job pages: the first screen (844) holds the bar, the title, a banner and chips, and no content.
- **Expected:** a page is about one thing and says it in the first screen. In exact terms: with folds shut, a job page is at most 6,000 px on a phone (7 screens) and 3,600 at a desk (4); the form's top is at y ≤ 1,700 on a phone and ≤ 900 at 1280; order is state now (facts, numbers), then "Change settings", then reference. "Every option" is already a shut fold (`details.fold`, 48 px): "Learn: the guide", "What this page may read and change", "What was read just now" and "Ways not offered here" become the same shut folds (or links: `/guide/<job>` already serves the chapter alone). From 1100 px: two columns, content 680 to 720 px and a rail 320 to 360 px (numbers, ways), gap 24. Not every group is a card: state and form are cards; reference folds are rows on the air with a hairline.
- **To see it:** `node outline3.js wifi p390`; `node outline3.js gatekeeper d1280`; `node shoot.js pages wifi --views p390 --themes light`.
- **Smallest fix:** in the job page's view tree, wrap the three reference sections and the guide in `details.fold` (shut), and move "Change settings" to directly after "Numbers now". No new component.
- **Checks when fixed:** `outline3.js`: total ≤ 7 screens at 390 and ≤ 4 at 1280 on all 8 pages; `form.settings` top ≤ 1,700 / ≤ 900; a test on the view tree that the guide is inside a fold.

### UX-2 · High · Nowhere to go from where you are: the only menu is at the end of the page, a phone has no bar once it scrolls, no title stays in sight
- **Kind:** gap
- **Where:** `nav.menu.simple` (`style.css:554`–`597`), `header.top` (`:256`, sticky only from 720 at `:1285`), `nav.tools` (`:386`); `html.rs:1073`.
- **Picture:** `shots/states/menu-p-light.png` (the menu, 56 screens down), `shots/screens/wifi-p390-light-s04-y8360.png` (mid-page: nothing says which page this is)
- **Seen:** on wireless network the menu to the other 28 jobs starts at y 47,690 of 48,453 on a phone and 28,192 of 28,455 at a desk. Below 720 px `header.top` is `position: relative` with no blur: 124 px tall at 390 (135 at 360), gone after one swipe; the page title goes with it. The tab bar holds four tools (Status, Guide, Concepts, How a change happens) and none is current on a job page, so nothing on screen says where you are. At a desk the sticky bar stays but shows no title either.
- **Expected:** Apple's four questions on every screen: where am I, where can I go, what is here, how do I get out. Exact: from 1024 px the menu is a sticky glass rail at the left, width 248 px (`--sidebar` exists), top 88 px (`--sticky-top`), `max-height: calc(100vh - 104px)`, bar material (blur 28 px, saturate 180 %), the page to its right. Below 720 px: a sticky glass bar 52 px tall (bar material) that shows the page title at 17 px / 600 once the large title has scrolled under it, and a fifth tab "Menu" that opens the sections as a sheet; the tab that owns the page is current.
- **To see it:** open `/c/wireless-network` at 390×844, scroll to the middle: no title, no menu, no current tab. `node states.js states light` writes `menu-p-light.png` and its y in `states.json`.
- **Smallest fix:** from 1024 px lay `.frame.simple` out as `grid-template-columns: 248px minmax(0, 1fr)` with `nav.menu.simple` first, single column, sticky (the Side menu rules at `:1334`–`1342` are the pattern); below 720 make `header.top` sticky with the bar filter and put `main h1`'s words in it.
- **Checks when fixed:** at 1280 `nav.menu.simple` top ≤ 200; at 390, at any scroll offset, `document.elementFromPoint` finds a control that opens the menu and an element whose text is the page's title.

### UX-3 · High · Tables break words: "-46 dBm" one character to a line at 1280, "phy0" and "ignore_broadcast_ssid" split, rows 111 to 134 px
- **Kind:** bug
- **Where:** `style.css:181` (`h1,…,p,li,code,label,summary,.field-name{overflow-wrap:anywhere}`), `:628` (`.row{min-width:0}`), `:1093`, `:1116`; `html::keep_together` (cells that are only a number). Devices (and the same table on Status), This board, wireless network.
- **Picture:** `shots/cu/devices-table-d1280-light.png`, `shots/cu/devices-table-d1728-dark.png`, `shots/sheets/desk-full-light-3.png` (This board), `shots/pages/wifi-p390-light-full.png` ("ignore_broadcast_ssi / d")
- **Seen:** Devices at 1280: the signal cell (badge "strong" + "-46 dBm") sets the value as six lines: "-", "4", "6", "d", "B", "m". At 1728 it is two lines ("-46" / "dBm"): the round-1 fault, still here. The "name" column is 63 px wide, its heading four lines, "(no name given)" three lines, "not seen now (address still lent)" four; rows are 111 to 134 px while the actions column takes 312 px. This board: the "radio" column is 71 px and "phy0" wraps inside its box (box 58.8 px wide, 64.3 px tall, two lines). Phone, wireless network settings: "ignore_broadcast_ssi" / "d".
- **Expected:** a word, a number with its unit, or an identifier never breaks inside itself. `anywhere` lets the browser shrink a column to one character; `break-word` does not. Exact: `overflow-wrap: break-word` for `p, li, label, summary, .field-name, h1…h5`; `:is(td, th) pre, :is(td, th) code { white-space: nowrap }`; `td .row > p { white-space: nowrap }` when the text is 16 characters or fewer; `keep_together` also joins a number and its unit after a badge; Devices: `name` ≥ 9rem, `how` ≥ 11rem. A one-line row is at most 56 px at 1280.
- **To see it:** `node tables.js devices d1280` (cols `name:63`, `rowH [111,134]`); `node clip.js cu/devices.png devices d1280 light --dpr 2 --sel 'section.card:has(table):not(:has(.guide))'`.
- **Smallest fix:** change `anywhere` to `break-word` at `style.css:181` and add the two `nowrap` rules above.
- **Checks when fixed:** `tables.js` on devices, board, wifi at 1280 and 1728: no row above 60 px that holds one-line values; a test that a cell with a badge and "-46 dBm" renders `-46&nbsp;dBm`.

### UX-4 · High · Closing a help note on a phone sets the label one letter to a line and the row jumps 190 px; every open jumps 8 px
- **Kind:** bug
- **Where:** `details.help` (`style.css:1020`–`1052`, `:1329`–`1330`), with `details::details-content` (`:616`–`622`). Every field with a "?" (19 on wireless network).
- **Picture:** `shots/sheets/motion-help-close-phone.png` (frames: "H / i / d / e / t / h / e …" down the left edge), `shots/motion/help-phone-1-closing.png`
- **Seen:** sampled every frame (`helpjump.js`). Open: the field is 8.0 px taller in the first frame (the grid's row gap arrives at once), on every field, both sizes. Close at 390 px: "Hide the network name" goes from 227.6 to 417.7 px in the first frame (+190 px), "Network name" +90 px, and for the 400 ms of the close the label column is 0 wide, so the label is set one letter to a line with the switch pushed aside. Close at 1280: −14.5, +12.5, +8.5 px in the first frame. Cause: an open note is `display: contents` (its words take the row under the field); the moment `[open]` goes, the still-visible words fall back into the narrow "?" column.
- **Expected:** nothing jumps: the first frame of an open or a close differs from the frame before by at most 1 px, and the label's width never changes. The note folds from its own height to 0 in place.
- **To see it:** `node helpjump.js` (prints the first-frame jump per field); `node helpframes.js` then look at `shots/motion/help-phone-1-closing.png`.
- **Smallest fix:** make `details.help` `display: contents` in both states, place `::details-content` in `grid-column: 1 / -1; grid-row: 2` always, and move the 8 px from the grid's `row-gap` to `.help-body { margin-top: 8px }` inside the folding part.
- **Checks when fixed:** `helpjump.js`: every "jump" between −1 and 1 px at 1280 and 390, open and close; the label's `getBoundingClientRect().width` constant over the 800 ms.

### UX-5 · High · The top bar cuts "How a change happens" from 1440 px up, touches both window edges from 720 to 1108, and misses the card edges by 1 and 5 px
- **Kind:** bug
- **Where:** `header.top` and `nav.tools`: `style.css:1285`–`1317`, `:1347`–`1351`; `html.rs:1073`.
- **Picture:** `shots/bar/bar-1728.png`, `shots/bar/bar-1440.png`, `shots/pages/wifi-d1728-dark-top.png` ("How a ch"), `shots/pages/wifi-t768-light-top.png` (edge to edge)
- **Seen:** at 1440, 1536, 1728 and 1920 the bar is one row (brand, two mode badges, tools, account) and `nav.tools` is 326 px wide for 439 px of tools (`overflow-x: auto`): the fourth tool is cut mid-letter. The badges alone take 479 px ("observe mode: nothing on the machine is changed" is a 331 px sentence in a pill). From 720 to 1108 px the bar's box is x 0 to the window's width (measured at 720, 768, 800, 834 and 1024): its 34 px corners touch the screen edges while the cards sit 24 px in. At 1280 the mark's left is x 101 against the cards' 100, and "Log out" ends at 1185 against 1180 (padding 14 left, 8 right).
- **Expected:** a floating bar floats (the same gap all round) and never cuts a word. Exact: side margin = top margin = 10 px at every width from 720; the tools never scroll (`overflow: visible; flex: none`) and the badges give way first: below the width that fits everything a badge is its dot and one word ("Observe", "Simulated", 12 px / 550) with the sentence in its `title`; left and right padding 13 px so the mark's left and the last button's right land on the card edges exactly (100 and 1180 at 1280).
- **To see it:** `node bar.js` (prints `cut` and the boxes at 17 widths; pictures in `shots/bar/`).
- **Smallest fix:** `.modes { min-width: 0; flex-shrink: 1 } .modes .badge { max-width: 12ch; overflow: hidden; text-overflow: ellipsis }` from 1440; `nav.tools { overflow: visible }`; `header.top { width: min(calc(100% - 20px), calc(var(--content) + 28px)); max-width: none; margin: 10px auto 0; padding-inline: 13px }`.
- **Checks when fixed:** `bar.js`: `cut: []` at all 17 widths, with two badges; bar x ≥ 10 at 768 and 1024; |mark left − card left| ≤ 0.5 and |last button right − card right| ≤ 0.5 at 1280 and 1728.

### UX-6 · High · Glass is on the layer that does not float and missing from the ones that do
- **Kind:** gap
- **Where:** `--card-filter` (`style.css:50`), `.card` (`:645`–`647`), `nav.simple details` (`:564`–`566`), `aside.banners > .card` (`:1131`–`1132`); `header.top` below 720 (`:256`, no filter); `--sheet-fill: var(--surface)` (`:69`); `core/src/theme.rs:435`, `:437`.
- **Picture:** `shots/blur-gpu/card-over-air-1-built.png` beside `-2-blur-off.png` (the same picture twice); `shots/blur-gpu/tabbar-phone-1-built.png` beside `-2-blur-off.png` (glass doing its work); `shots/states/sheet-p-light.png` (the solid sheet)
- **Seen:** elements with `backdrop-filter`: 19 on Status, 22 on wireless network, 16 on Devices (198 over 11 pages; 178 of them cards and menu cards over a smooth gradient); one is 35,288 px tall. With a card's blur switched off: mean difference 0.8 of 255, largest 3 (menu card 0.68, largest 6), 0.0 % of pixels change by more than 2. The cards read as flat white at 62 %: nothing is behind them to bend. Where glass has something behind it, it works: the tab bar and the top bar change 25 to 70 % of their pixels (largest 58 to 68). But on a phone the top bar is not glass and does not stay; the sheet is `rgb(255, 255, 255)` with no filter; the help note and the banners do not float at all, yet the banner carries blur 28 and the deepest shadow.
- **Expected:** Apple's rule: glass is the layer of controls and ways that floats over content; content is not glass, and glass never sits on glass. Exact: cards, menu cards and banners `backdrop-filter: none`, their fills as they are (measured: the picture does not change); at most 4 blurred layers on a page (top bar, tab bar, an open sheet or list, a sticky banner while it sticks); the phone bar, the sheet and the select list use the bar material (tint .70, blur 28 px, saturate 180 %, the rim). Then give the glass something to show: thin the bar by day to tint .58 and check the text on it with `Material::over` as the tokens already do.
- **To see it:** `node blurprobe.js blur-gpu` (prints the differences); `node skins.js | grep simple` (the `blur` count).
- **Smallest fix:** `--card-filter: none` in the hooks (`style.css:50`) and no filter on `aside.banners > .card` unless it is sticky; 15 to 20 composited blur layers a page go away.
- **Checks when fixed:** on `/c/wireless-network` the count of elements whose computed `backdrop-filter` is not `none` is ≤ 4; `blurprobe.js`: every layer still blurred shows a mean difference ≥ 2 over text.

### UX-7 · Medium · A band of plain air is painted over the top 22 px of every page at rest (a black strip at night)
- **Kind:** bug (it came with round 2's "scroll edge")
- **Where:** `header.top ~ .frame::before`, `style.css:1303` (fixed, `inset: 0 0 auto`, 22 px, `linear-gradient(var(--air-color) 40%, transparent)`). Every framed page from 720 px.
- **Picture:** `shots/cu/topbar-d1280-light.png`, `shots/cu/topbar-d1280-dark.png`
- **Seen:** at scroll 0, pixel (30, 2) is `rgb(238,241,246)` and (30, 26) is `rgb(203,228,253)`; with the rule off (30, 2) is `rgb(202,228,253)`. At night (30, 2) is `rgb(6,8,13)` and (30, 26) is `rgb(16,41,79)`: a black strip across the window, behind the bar's top corners. The glow and the rings of signal are cut off at the top of every page before anything has scrolled.
- **Expected:** a scroll edge shows only while content is under the bar, and softens it instead of painting a colour. Exact: at scroll 0 the pixels at (30, 2) and (30, 40) differ by at most 3 a channel; once scrolled 40 px a 22 px strip fades the content with `mask-image: linear-gradient(#000, transparent)` on a `backdrop-filter: blur(8px)` layer, or the present gradient at `opacity: 0 → 1` driven by `animation-timeline: scroll(root); animation-range: 0 40px` (no script; browsers without it keep opacity 0).
- **To see it:** `node pixels.js status d1280 dark 0 30,2 30,26`, then the same with `--css 'header.top ~ .frame::before{display:none !important}'`.
- **Smallest fix:** add `opacity: 0; animation: edge-in linear both; animation-timeline: scroll(root); animation-range: 0 40px` and `@keyframes edge-in { to { opacity: 1 } }`.
- **Checks when fixed:** the two pixel reads above agree within 3 at scroll 0, light and dark, at 768, 1280 and 1728.

### UX-8 · Medium · Type: 14 sizes, 6 weights and 9 leadings on a 6-step scale; a card's name is smaller than its sub-heading
- **Kind:** gap
- **Where:** `style.css:170` (`calc(var(--heading) * 1.18)`), `:282` (1.06em), `:434` (12.5px), `:663`, `:702`, `:733` (×1.25), `:1029` (14px), `:1155` (.92em), `:1165` (×1.03), `:194`, `:1093`; the scale at `core/src/theme.rs:297`–`303`.
- **Picture:** `shots/pages/status-d1280-light-full.png` ("Uplink ›" at 17 px over "The road to the internet now" at 20.06 px)
- **Seen** (`type.js`, 11 pages at 1280): sizes 34, 21.25, 20.06, 17, 15.91, 15.45, 15, 14, 13.91, 13.8, 13.5, 13, 12, 11.7 px (15 sizes at 390); weights 400, 500, 550, 600, 650, 700; leadings 1.12, 1.15, 1.25, 1.3, 1.35, 1.45, 1.5, 1.55, 1.62. The scale's 22 px "title" step is used nowhere (`.card h3` is forced to 17). A card's own name, the link "Uplink ›", is 17 px / 600 and the heading inside it is 20.06 px / 600: the part is louder than the whole. Tracking does not follow size: 34 px −0.010em, 21.25 −0.020, 20.06 −0.012, 17 (h3) −0.016, 15.9 (brand) −0.018; 13 px table heads, tile names and guide tables inherit the body's −0.09 px while `small` at the same size has 0. In the cards, 26,747 characters are set at 13 px grey against 24,406 at 15 px: the explanation is in footnote size.
- **Expected:** one scale, used. Sizes (desk / phone): 34 / 28 (700), 22 / 20 (600), 17 / 17 (600), 15 / 16 (400), 13 / 13.5 (400), 12 / 12 (500); mono at 0.92 of its line's size; weights 400, 500, 600, 700 only; leadings 1.12, 1.25, 1.3, 1.5, 1.45, 1.3. A card's name is the 22 / 20 step; a heading inside a card is 17; a tile's number 22; chips, tab labels and the "?" take 13, 12 and 13. Tracking falls as size grows: 34: −0.022em; 22: −0.016em; 17: −0.012em; 15 to 16: −0.006em; 13: 0; 12: +0.012em, set on each step so nothing inherits the body's. The first paragraph of a card is body size in the text colour; only "Read from…" notes are footnote grey.
- **To see it:** `node type.js d1280 light status wifi gatekeeper blocklist devices usage health concepts plan board graphs`.
- **Smallest fix:** replace the six computed sizes with tokens (`--heading-lg` for the card name, `--heading` for h2, `--small` for chips, `--caption` for tab labels); change 550 to 500 and 650 to 600; add `letter-spacing: var(--small-tracking)` to `th, dt, .guide table`.
- **Checks when fixed:** `type.js` lists at most 7 sizes (6 and mono) and 4 weights; the card-name link's size ≥ the h2's under it.

### UX-9 · Medium · History pictures have no scale, no time marks and no legend, and are 60 px tall by 1,034 wide
- **Kind:** gap
- **Where:** `svg.history`, `figure.history` (`style.css:1209`–`1219`; `server/src/pictures.rs:66`). Health checks "How it has been"; Status's sentences beside the timeline.
- **Picture:** `shots/cu/health-history-d1280-light.png`, `shots/cu/status-history-d1280-light.png`
- **Seen:** each plot is a grey field 60 px tall and 1,034 px wide (17 to 1) with three lines and no numbers: no highest or lowest value, no unit, no "24 h ago … now", no word saying dashed is "usual" and dotted is "1 in 100". The reading sits exactly on the top edge and on the dashed line, so two lines draw as one; the dashed and dotted lines run the full width though only the last tenth has readings. What the lines mean is a 170-character sentence under the plot ("usually -63 dBm · 1 in 20 is -80 dBm or less · … (p50, p5, p1, min)"); on Status the figures are three more sentences. The timeline beside them does have lane names and three time marks: the two pictures in one card are not drawn to one standard.
- **Expected:** a reader can take a value off the picture. Exact: plot 120 px tall at a desk, 96 on a phone; a 44 px gutter at the left with the highest and lowest value and the unit (12 px, tabular, muted); three hairline gridlines (dash 2 5, as `svg.graph .grid`); 8 % of headroom so a reading never lies on the edge; the same "24 h ago · 12 h ago · now" row as the timeline; "usual" and "1 in 100" written at the right end of their lines in 12 px, and drawn only across the time that was measured; the figures in the number tiles the system already has (usual, 1 in 20, 1 in 100, lowest, missed).
- **To see it:** `node clip.js cu/h.png health d1280 light --dpr 2 --sel 'section.card:has(figure.history)'`.
- **Smallest fix:** in `pictures::history_svg`, raise `HEIGHT`, add the two value labels and the axis row (HTML beside the SVG, as `div.timeline p.axis` does), and stop the p50 and tail lines at the first reading.
- **Checks when fixed:** the picture; `svg.history` height ≥ 96; the figure contains the max, the min and three time marks as text.

### UX-10 · Medium · "On this page" is up to 17 blue pills that take a third to half of a phone's first screen
- **Kind:** gap
- **Where:** `.row:has(> a ~ a ~ a) > a:not(.button)` (`style.css:1144`–`1161`). Every job page; Concepts' "Areas".
- **Picture:** `shots/pages/wifi-p390-light-top.png`, `shots/sheets/phone-top-light-1.png` (Devices: three two-line pills with the same words)
- **Seen:** chips a page: gatekeeper 17, wireless network 15, usage 13, health checks and This board 12, blocklist 11, devices 10. On a phone the row is 272 to 424 px tall (wireless network 348, gatekeeper 424); every chip is accent blue, 550 weight; a chip whose words wrap becomes a two-line shape with a 999 px radius (1 to 4 a page: "What this page may read and change on the machine"); chips are 32 px tall with 6 px between on touch.
- **Expected:** a table of contents is quiet and one line. Exact: one row that scrolls sideways (`flex-wrap: nowrap; overflow-x: auto; scroll-snap-type: x proximity`, a 24 px fade at the right as the sign that it scrolls), 44 px tall on touch and 36 with a pointer, chips 13 px / 500 in the text colour on the chip fill, never two lines (`white-space: nowrap; max-width: 22ch; text-overflow: ellipsis`); accent only for the section in view. The row is then 44 px on a phone, not 348.
- **To see it:** `node misc.js` (`chips`, `chipRowH`, `twoLine` per page).
- **Smallest fix:** the four declarations above on the row and `white-space: nowrap; color: var(--text)` on the chip.
- **Checks when fixed:** `misc.js`: `chipRowH` ≤ 48 at 390 on every page; `twoLine` 0.

### UX-11 · Medium · Forms at a desk: the "?" is 202 to 695 px from its control; notes and errors start at the label's edge
- **Kind:** bug
- **Where:** `.field` from 720 px (`style.css:1324`–`1330`) against `:840`; the field renderer in `html.rs` (the order of the "?" and the control).
- **Picture:** `shots/states/form-rest-d-light.png`, `shots/sheets/states-error.png`
- **Seen:** the third grid column is `auto` and takes all the room left (210 px), and the "?" is pushed to its far end: x 1129, while a text field ends at 927 (202 px away) and a switch at 434 (695 px away). `.field > p, .field .problem { grid-column: 2 / -1 }` loses to `.field > :is(input:not(.switch), …, p) { grid-column: 1 / -1 }` at `:840` (specificity 0,2,1 against 0,1,1), so a field's note and its error start at x 123 under the label, not at 383 under the control, and run 1,034 px. The error is body size (15 px; 16 on a phone) in red with a "problem" badge in front; the field's border only changes colour (1 px). Keyboard order is "?" first, then the control, though the "?" is drawn after it.
- **Expected:** the eye and the Tab key go name, control, help. Exact: `grid-template-columns: minmax(9rem, 15rem) minmax(0, 34rem) 28px; justify-content: start; column-gap: 12px` between control and "?" (the "?" at x 939 for every row, one column of them); notes and errors in column 2 only (x 383 to 927), 13 px / 1.45; an error has a 6 px dot, the words in `--problem`, the field border 1.5 px `--problem` with `box-shadow: 0 0 0 3px rgb(var(--problem-rgb) / .14)`; in the markup the "?" comes after the control.
- **To see it:** `node measure.js wifi d1280 light 'details.help > summary' 'input[type=text]' 'input.switch'`; `node error.js` (sends a 3-character test password; observe mode, nothing is applied).
- **Smallest fix:** write the 720 px rule as `.field > :is(p, .problem, details.lines) { grid-column: 2 / 3 }` and set the three columns as above.
- **Checks when fixed:** "?" left − control right ≤ 12 px for a text field; the error's left = the control's left ± 1; Tab from a field lands on its own "?".

### UX-12 · Medium · Reduced motion is not honoured where the most moves: a 2,205 px fold still takes 405 ms
- **Kind:** bug
- **Where:** `style.css:1434`–`1441` (`*, *::before, *::after` does not match `::details-content` or `::picker(select)`); `:616`–`622`, `:1389`.
- **Picture:** none (timing): `shots/motion/motion.json`, keys `reduced-motion` and `reduced fold-open`
- **Seen:** with `prefers-reduced-motion: reduce`, buttons, the knob and the sheet report 0.01 ms, but `details::details-content` still reports `0.405s, 0.405s`; "Advanced details" on wireless network goes from 49 to 2,252 px over 397 ms, 140 px a frame: the largest movement in the whole look is the one left on.
- **Expected:** under reduced motion a fold and a list change in place (0 ms) or with a fade of at most 120 ms; nothing travels.
- **To see it:** `node motion.js motion` and read the last two keys.
- **Smallest fix:** inside the reduce block add `details::details-content, ::picker(select) { transition: none !important }`.
- **Checks when fixed:** `reduced fold-open`: `settledAfterMs` ≤ 16; a test that the stylesheet's reduced-motion block names `::details-content`.

### UX-13 · Medium · Motion that does not say where things went: menu sections snap, the sheet has no exit and comes down onto a bottom anchor, the select list opens upward from a top origin
- **Kind:** gap
- **Where:** `style.css:558` (`nav.simple details::details-content { transition: none }`), `:359`–`363`, `:365`–`375`, `:623`, `:1375`–`1392`.
- **Picture:** `shots/states/select-open-d-light.png` (the list above its button); timings in `shots/motion/motion.json`
- **Seen:** a menu section opens in 0 ms while its chevron turns for 405 ms. The layout-and-theme sheet fades in over 116 ms and is gone in the first frame of closing (no exit). On a phone the sheet is pinned to the bottom but arrives from above (`translate` −6 px → 0 over 337 ms). The select list opens above its button when the button is at or below the middle of the window (button 432 to 472, list 273 to 425, with 428 px free below) and still scales from `transform-origin: 272px 0px`, the edge away from the button. What does work: a fold (settled in 414 ms, no overshoot), the knob (383 ms, 0.6 px past and back), the page change (old out in 150 ms, new in over 240, the tab's lens slides over 405 ms).
- **Expected:** in and out by the same path, from the thing that was pressed. Exact: menu sections fold with the same spring as any fold (405 ms), the columns held still by `display: grid; grid-template-columns: repeat(auto-fill, minmax(230px, 1fr)); align-items: start` in place of CSS columns; the sheet leaves in 150 ms (`opacity`, `scale` .96, with `display` and `overlay` `allow-discrete`); the phone sheet rises: `@starting-style { translate: 0 24px; opacity: 0 }` with the sheet spring Apple ships (damping 0.8, response 0.3: `--spring-bounce` is 0.75 / 0.32); the select list `position-try-order: normal` so it drops below whenever it fits, and its motion is direction-free (`transform-origin: center; scale: .98`).
- **To see it:** `node motion.js motion`; `node picker.js` (prints `side` and `origin`).
- **Smallest fix:** remove `:558` after the grid change; add the exit transition to `details.display > form`; one `@starting-style` for the phone; `position-try-order: normal` on `::picker(select)`.
- **Checks when fixed:** `motion.js`: menu-section-open settles between 300 and 450 ms; the sheet's close has at least 6 frames with opacity between 0 and 100; phone `translate` starts positive; `picker.js`: `side: below` when 164 px are free below.

### UX-14 · Medium · The phone sheet is a solid card 2.9 px above the tab bar: no scrim, no handle, opened from the far corner
- **Kind:** gap
- **Where:** `details.display > form` (`style.css:344`–`376`), `--sheet-fill` (`:69`).
- **Picture:** `shots/states/sheet-p-light.png`, `shots/states/sheet-p-dark.png`
- **Seen:** box x 12, y 519.5, 366 × 248.5; the tab bar starts at y 770.9: 2.9 px between two rounded floating shapes, with a chip's words showing in the slit. Fill `rgb(255, 255, 255)`, no filter, `::backdrop` transparent: the page behind stays at full strength and the sheet is the one opaque thing above glass. No handle, no close; it is opened by the button at the top right and appears at the bottom, about 480 px from the finger; tapping outside does nothing (known: UI-15 for Escape).
- **Expected:** a sheet is the top layer: it dims what it covers and leaves by the way it came. Exact: the HTML `popover` attribute on the form and `popovertarget` on the button (no script; light dismiss and Escape come with it; the top layer can blur the page, so it need not be solid); `::backdrop { background: rgb(0 0 0 / .32) }` by day, `.5` at night; the sheet at `inset: auto 8px 8px`, over the tab bar, radius 30 px, bar material; a handle 36 × 5 px, radius 3, `rgb(var(--text-rgb) / .2)`, 8 px from the top.
- **To see it:** open any page at 390×844 and press the sliders button; or `node states.js states light` (`sheet-p-light.png`, the boxes in `states.json`).
- **Smallest fix:** `bottom: calc(76px + 12px)` and a scrim (`details.display[open]::before { content: ""; position: fixed; inset: 0; background: rgb(0 0 0 / .32) }`) until the popover change.
- **Checks when fixed:** sheet bottom to tab bar top ≥ 12 px or the sheet covers the bar; the pixel at (20, 200) is darker than with the sheet shut; a tap at (20, 200) closes it.

### UX-15 · Medium · The phone tab bar is four words: no pictures, 12.5 px, nothing current on a job page
- **Kind:** gap
- **Where:** `nav.tools` below 720 (`style.css:386`–`438`).
- **Picture:** `shots/corners/tabbar-left-light.png`, `shots/corners/tabbar-right-light.png`, `shots/pages/wifi-p390-light-top.png`
- **Seen:** labels only, 12.5 px / 1.15, tabs 46 px tall at 430 and 51 at 390 and below (the bar 56 and 61); the fourth label is three lines (known: 20). On the 29 job pages no tab is current: the lens, the bar's one strong sign, is absent on most of the app. The glass itself is right: it blurs (35 % of its pixels change), and its labels measure 5.4 or more against what is behind.
- **Expected:** the bar Apple draws: a picture and a word. Exact: bar 64 px, tabs at least 56 × 56; a 24 px sign drawn the way the mark is drawn (gradients and masks, no file) over an 11 px / 500 label, +0.01em, one line (a name of 9 characters or fewer is the ui member's call); the current tab has the lens and the accent; a job page lights the tab it is reached from ("Menu", UX-2).
- **To see it:** `node bar.js` (`toolH`, `toolFont` at 320 to 719).
- **Smallest fix:** `aria-current` on the owning tab for job pages; a `::before` sign per tab; `font-size: var(--caption)`.
- **Checks when fixed:** at 390 every tab is one line and ≥ 56 px; exactly one `nav.tools a[aria-current]` on `/c/wireless-network`.

### UX-16 · Medium · At a desk a name and its value are 662 to 776 px apart, and 41 % of every card is empty
- **Kind:** gap
- **Where:** `style.css:1108`–`1112` (three-column tables 34 % / 30 % / 36 % of 1,034 px), `:653` (`max-width: 75ch`), `table.diff` (`:1119`). Status, every job page, a plan.
- **Picture:** `shots/pages/wifi-d1728-dark-top.png`, `shots/pages/status-d1280-light-full.png`, `shots/cu/plan-diff-d1280-light.png`
- **Seen:** "what / expert term / now" tables stretch across the card: the name at x 123, its value at 785 (662 px away) at 1280; at 1728 name 267, value 1043 (776 px). A plan's "What changes" puts "off" about 630 px and "on" about 830 px from the setting's name. Beside them every paragraph stops at 75ch (about 600 px), so the right 41 % of each 1,034 px card holds nothing. Result: 32 screens of half-empty boxes.
- **Expected:** related things sit together. Exact: key-and-value tables and `table.diff` at most 44rem (704 px) wide, columns 40 % / 60 %, the expert term as a 12 px caption under the name (the phone layout at `:1252`–`1272` already does this): name to value ≤ 280 px; from 1100 px two such tables, or a table and its numbers, side by side.
- **To see it:** `node tables.js wifi d1280` (column widths).
- **Smallest fix:** raise the phone list rule's `max-width: 559px` to cover cards up to 44rem by a container query on `.card`, and cap the table at 44rem.
- **Checks when fixed:** value left − name left ≤ 280 px at 1280 and 1728.

### UX-17 · Medium · Warning banners are grey mud with the deepest shadow in the system
- **Kind:** bug
- **Where:** `aside.banners > .card` (`style.css:1129`–`1141`); the tint is the warning text colour `#8a4300` (`theme.rs` `warning`).
- **Picture:** `shots/cu/topbar-d1280-light.png`, `shots/cu/topbar-d1280-dark.png`
- **Seen:** by day the banner's top left is `rgb(225,224,221)` and its right `rgb(240,237,243)`: 13 % of a dark brown over 70 % white is warm grey (4 levels of colour), the muddy grey the brief warns of; by night it is khaki. It is an in-flow box, yet it has the float shadow (`0 18px 44px -16px` at .26, the deepest there is) and blur 28 over the bare air.
- **Expected:** a tint keeps its hue; a thing in the flow does not cast a floating shadow. Exact: day fill `rgb(254,241,221)` (14 % of amber `rgb(245,158,11)` on the surface), edge `rgb(245 158 11 / .45)`; night fill `rgb(59,52,33)`, edge `rgb(251 191 36 / .4)`; text stays `--text`, the badge keeps `--warning`; shadow `--shadow-card`; no filter. The float shadow and the bar filter only while a banner is sticky (`:1344`).
- **To see it:** `node misc.js` (last line of each view: the banner's pixels).
- **Smallest fix:** a `--warning-tint-rgb` token (245 158 11 by day, 251 191 36 at night) for the banner's fill and edge; `--card-shadow: var(--shadow-card)` unless sticky.
- **Checks when fixed:** the banner's pixel has R − B ≥ 25 by day; its computed `box-shadow` equals the card's.

### UX-18 · Medium · A name in a table's first column is drawn as a text field
- **Kind:** bug
- **Where:** `style.css:1093` resets `td pre` only; a row's name cell is a `th`. This board (10), Usage (10).
- **Picture:** `shots/cu/board-radios-d1280-light.png` ("end0", "enx020000000e70" in white rounded boxes)
- **Seen:** `tbody th pre`: fill `rgba(255,255,255,.7)`, a 1 px inset edge, radius 15 px, padding 12 / 14 px, 44 to 64 px tall: the same fill, radius and side padding as `input[type=text]` (8 / 14, radius 15). Ten things on This board look as if they could be typed in and cannot.
- **Expected:** a value never looks like a control. Exact: `:is(td, th) pre { padding: 0; background: none; box-shadow: none }`; the name at 13 px mono, 600.
- **To see it:** `node measure.js board d1280 light 'tbody th pre' 'input[type=text]'` (on a page with a text field).
- **Smallest fix:** `td pre` → `:is(td, th) pre` at `:1093` and `:1094`.
- **Checks when fixed:** `tbody th pre` computed `background-color` is transparent and `padding-top` 0.

### UX-19 · Medium · Buttons: nine 40 px capsules in a three-row table, three buttons 1,034 px wide, actions as underlined links, a blue glow
- **Kind:** gap
- **Where:** `button, .button` (`style.css:779`–`814`); `--btn-primary-glow` (`:100`); Devices and Status (row actions), Usage ("Take a snapshot every night (Schedules)"), backup upload, DD-WRT import, gatekeeper ("Turn Gatekeeper on").
- **Picture:** `shots/cu/devices-table-d1280-light.png`, `shots/sheets/frameless-desk.png`, `shots/sheets/desk-full-light-2.png`
- **Seen:** "Wake", "Pause", "Fixed address" on every row: nine 40 px, 600-weight, edged capsules taking 312 px of a three-row table; the eye lands on the least used things. "Take a snapshot every night (Schedules)" is a secondary button 1,034 px wide (measured); the primary buttons on backup upload and import are as wide as their card. "Turn Gatekeeper on", the one action on that page's first card, is an underlined link. The primary button is a gradient, an inner highlight, an inner shade and a blue glow (`0 8px 18px -8px` at .7).
- **Expected:** weight follows use; a button is as wide as its words. Exact: row actions 28 px tall, 13 px / 500, no fill, text in the accent, 12 px apart (or one "more" button); `form > button, .card > .button { align-self: flex-start }` so none is wider than its words plus 36 px, full width only below 720; anything that changes the router is a button; primary `background: var(--primary)` with `box-shadow: inset 0 1px 0 rgb(255 255 255 / .28), 0 1px 2px rgb(var(--shadow) / .18)`, no glow.
- **To see it:** `node misc.js` (`wide`, `inTables`, `actionLinks`).
- **Smallest fix:** a `td .button` rule with the quiet values; the `align-self` line; drop `var(--btn-primary-glow)`.
- **Checks when fixed:** `misc.js`: `wide: []` on every page at 1280; row buttons ≤ 28 px tall.

### UX-20 · Low · Colour means two things in one card: the kind of drop on the timeline, "still going" in the list under it
- **Kind:** gap
- **Where:** `server/src/monitor.rs:124`–`128` (a drop that is over is `Status::Neutral`), `server/src/pictures.rs:131`–`138`; `style.css:1225`–`1227`. Status, "How the network has been".
- **Picture:** `shots/cu/status-history-d1280-light.png`
- **Seen:** on the timeline an outage is red, a slowdown amber-brown (`#8a4300`), a signal or rate drop orange (`#b83c0a`): two warm colours a shade apart. In the list under it all four rows wear the same grey badge, and the words differ from the lanes' ("outage" for the lane "down", "slowdown" for "slow"). Nothing ties a row to its mark.
- **Expected:** one meaning for a colour inside a card, and the same word for the same thing. Exact: each row starts with an 8 px square in its lane's colour; the badge stays grey when the drop is over; lanes and badges share words; slowdown `--warning`, signal and rate drops the received blue (`--received`), so the three differ in hue.
- **To see it:** open `/` and compare the four marks with the four badges.
- **Smallest fix:** a `data-kind` on the row and one `::before` swatch rule; rename the lanes.
- **Checks when fixed:** the row's swatch colour equals its lane bar's `fill`.

### UX-21 · Low · Components not finished in every state: a disabled segment looks enabled; a square focus box 1,034 px wide; a select two lines tall
- **Kind:** bug
- **Where:** `style.css:818`, `:1004`–`1015`, `:1055`–`1063`, `:273`, `:1361`–`1362`.
- **Picture:** `shots/sheets/states-disabled.png` ("Band" beside two greyed fields), `shots/sheets/states-focus3-light.png` ("Advanced details"), `shots/screens/wifi-p390-light-s04-y8360.png` (Security, two lines)
- **Seen:** with its radios disabled, `.segmented label` keeps opacity 1 and `cursor: pointer` and still sinks when pressed (no page writes `disabled` today; the rule at `:818` exists and misses this control). A disabled primary button keeps its glow and brightens on hover. The focus ring on "Advanced details" is a square-cornered box (radius 0), 1,034 × 48 px; "Show all 43 options" has the same rule, and the brand's ring is square too. On a phone a select with long words wraps to two lines (65 px against 44).
- **Expected:** `.segmented:has(input:disabled) { opacity: .45 } .segmented:has(input:disabled) label { cursor: not-allowed; pointer-events: none }`; `.primary:disabled { box-shadow: none; filter: none }`; disclosure rows `width: fit-content; border-radius: 10px; padding-inline: 8px; margin-inline: -8px`, the brand radius 10 px; the select's button `white-space: nowrap; overflow: hidden; text-overflow: ellipsis`, 44 px.
- **To see it:** `node states.js states light` (`disabled-*`, `focus-advanced-*`).
- **Smallest fix:** the five rules above.
- **Checks when fixed:** a disabled segment's computed opacity is .45; the focused summary's width is under 240 px and its radius 10 px.

### UX-22 · Low · Shape: 10 radii, corners concentric only on a phone, three left edges on every page
- **Kind:** gap
- **Where:** `style.css:82`, `:195`, `:532`, `:579`, `:724`, `:1048`, `:1356`, `:1380`; `:167` (h1 margin 2 px); `core/src/theme.rs:286`.
- **Picture:** `shots/pages/wifi-d1280-light-top.png` (title, loose lines, card text), `shots/sheets/corners-light.png`
- **Seen:** radii in use: 6, 9, 11, 12, 14, 15, 16, 18, 30, 34 px and the capsule. Text fields are 15 px round beside `pre` wells at 15 px squircle (the 15 was chosen to make up for a squircle, `:1356`, and fields never get the squircle). The tokens promise shared centres ("the inner corner plus the padding"): on a phone 30 − 16 = 14 against 15 and 16 drawn; at a desk 30 − 22 = 8 against 15, 16 and 18 drawn. Left edges at 1280: the title 102, the loose lines and the cards 100, the text in cards 123; on a phone 16, 14 and 31.
- **Expected:** five radii: 6 (code), 10 (rows, disclosures, the brand), 14 (fields, wells, tiles, notes, lists), 30 (cards; 22 round), 34 (bars; 26 round), and the capsule; fields take `corner-shape` with the rest; inside a card `border-radius: max(10px, calc(var(--card-radius) - var(--card-pad)))`. One left edge for words: the title and the loose lines sit at the card text's x (123 at 1280, 31 on a phone).
- **To see it:** `node type.js d1280 light wifi` (section RADII); `node misc.js` (`edges`).
- **Smallest fix:** `main > .column > :is(h1, p, .row) { padding-inline: calc(var(--card-pad) + 1px) }`; `h1 { margin-inline: 0 }`; map 11, 12 → 10 and 15, 16, 18 → 14.
- **Checks when fixed:** `type.js` lists at most 6 radii; `misc.js`: `h1`, `loose` and `cardText` equal within 1 px.

### UX-23 · Low · Number tiles: 105 to 274 px tall in one grid; a sentence where a number goes
- **Kind:** gap (round-1 note 17 asked; the stripe went, the paragraph stayed)
- **Where:** `dl.metrics` (`style.css:711`–`747`). Concepts, This board, blocklist, health checks.
- **Picture:** `shots/cu/board-tiles-d1280-light.png`, `shots/sheets/desk-full-light-2.png` (Concepts)
- **Seen:** on Concepts 93 of 162 tiles hold "not known: not read since wickd started; open this job's page to read it" in 13 px where a 21 px number goes; tiles in one grid run from 105 to 274 px (This board 186 to 239, blocklist 255). A tile with a number has about 90 px of nothing between its name and the figure.
- **Expected:** a tile is one size and holds one figure. Exact: 104 px tall; name 13 px / 600, two lines at most; the expert term 12 px, one line, ellipsis; the value 22 px / 600 at the bottom left; an unread value is "—" in the muted colour, with the reason once under the grid (or in the tile's `title`).
- **To see it:** `node misc.js` (`tiles`: lowest, highest, count, unknown).
- **Smallest fix:** `dl.metrics .metric { block-size: 104px } dl.metrics .warning dd { font-size: inherit }` and write "—" for an unknown reading, the reason under the list.
- **Checks when fixed:** `misc.js`: lowest = highest tile height on every page.

### UX-24 · Low · Pages with no frame put the title inside a card and stretch their button; the pace control breaks at 390
- **Kind:** gap (beyond known 12)
- **Where:** `html::bare_page_start` pages: live graphs, backup upload, DD-WRT import; `.pace` (`style.css:1198`–`1200`); `.chart .scale` (`:1191`).
- **Picture:** `shots/sheets/frameless-desk.png`, `shots/sheets/phone-top-light-2.png` (graphs)
- **Seen:** on these three the `h1` is inside a glass card (everywhere else it stands on the air), the card is glued to the top left of a wide window, the only way back is a text link under it, and the primary button is as wide as the card (1,034 px at 1280). At 390 the pace control wraps: "Reload every: 3 s 5 s 10 s 20 s" on one row and the chosen "Paused: read once more" on a second, inside one capsule that becomes a blob. An empty plot shows the scale "0 kbit/s" over nothing; before the first reading the page is one card and a sentence.
- **Expected:** the same page shape everywhere: the title on the air at the cards' text edge, the bar above (known: 12 for graphs; the same holds for the other two), the button as wide as its words from 720 px. The pace control stays one line: the label outside the track, five equal segments ("3 s", "5 s", "10 s", "20 s", "Pause"), `overflow-x: auto`. An empty plot hides the scale and writes "no traffic yet" in the middle, 13 px muted; before the first reading each connection's card is drawn empty.
- **To see it:** open `/graphs?every=pause` at 390×844; `/backups` at 1280.
- **Smallest fix:** `.pace { flex-wrap: nowrap; overflow-x: auto }` with the label moved before it; `form.settings > button { align-self: flex-start }` from 720.
- **Checks when fixed:** `.pace` is 40 px tall at 390; the button's width < 320 px at 1280.

### UX-25 · Low · On touch: card titles and job links 24 to 26 px tall, chips 32, switches 31
- **Kind:** gap
- **Where:** `style.css:659`–`668` (a card's title link), `:1148` (chips), `:943` (switch); the coarse-pointer block at `:1276`–`1280` raises buttons, fields and menu rows only.
- **Picture:** `shots/pages/status-p390-light-top.png`, `shots/pages/wifi-p390-light-top.png`
- **Seen** (390 px, touch): Status has 35 links 24 to 26 px tall: the 6 card titles ("Uplink ›", "Wireless network ›"…, 26 px) and a row of 29 job names (24 px); with the menu at the end of the page these are the way into every job. 6 to 16 chips a page are 32 px with 6 px between; a switch is 51 × 31. All pass WCAG 2.5.8 (24 px); none meets the 44 the tokens name (`--touch`).
- **Expected:** on `pointer: coarse` every one of these answers within 44 × 44: the title link `min-height: 44px` (its row grows; or `padding-block: 9px; margin-block: -9px`), chips 44 (UX-10), the switch an `::after` hit area `inset: -7px 0` as the "?" already has (`:1036`).
- **To see it:** `node misc.js` (`small` per page at p390).
- **Smallest fix:** the three rules inside the coarse block.
- **Checks when fixed:** `misc.js` at p390: `small` empty but for links inside sentences.

---

## Could not test

- **Other browsers.** Only Chromium 143 (the headless shell) is on this Mac. Continuous corners (`corner-shape`), the drawn select list (`appearance: base-select`), page-to-page view transitions, `::details-content` and `interpolate-size` are Chrome's; what Safari and Firefox draw in their place was not seen.
- **A real phone.** Touch, the keyboard over the login card and the sheet, safe-area insets, and the frame rate of scrolling 16 to 22 blurred layers (one 35,288 px tall) on a board-class or phone-class GPU.
- **Glass on a machine with no GPU compositor.** The software compositor lets sharp text through every bar (see the verdict); if an owner's browser falls back to it, the bars are not legible. Not fixable in the stylesheet; the `prefers-reduced-transparency` path is the answer for those readers.
- **Live graphs with traffic.** Every line is 0 on the simulated machine. The reload itself was filmed: a whole-document reload every 3 s, no white frame in Chromium (6 frames in 7.2 s), no view transition (navigation type "reload").
- **Apply-mode banners** (the keep countdown, an agent's waiting plan) and **a destructive button**: observe mode draws neither.
- **The page change at a desk, frame by frame.** The transition runs (`pagereveal` has a view transition; it finishes in 423 ms) but the screencast returned 4 frames in 22 ms; the phone's 40 frames show a clean cross-fade (`shots/sheets/motion-nav-phone.png`).

## Known (not filed again)

- known: 11 (`swarm-ux.md`, open after round 2), wide tables on a phone. New: widths 644 to 1,274 px in a 360 px box; rows 117 to 428 px tall because `.table-wrap > table :is(th, td) { min-width: 6.5em }` (`style.css:1254`) lets a prose column be 104 px wide and 17 lines deep (`node tables.js wifi p390`). A prose column needs `min-width: 16em`, or rows stacked as the three-column list already is.
- known: 12, live graphs have no top bar and no time axis. New: see UX-24 for what else that page needs; the reload does not flash in Chromium.
- known: 20, the tab bar's three-line label. New: tabs are 51 px at 390 and below, 46 at 430; UX-15 holds the rest.
- known: sticky column names (queued in `INTEGRATION-LIST.md`). Every `thead th` is `position: static` (`tables.js`).
- known: the concepts page's two-column holes; `new_end.rs` without the chosen theme; lifecycle as a timeline, the 404 page, the guide's chapter list (not judged).
- known: static files sent `no-store` (the web lane): the 79 KB stylesheet is fetched again on every page change, before the transition can start.
- known: UI-13, three chips named "Settings". New: the same on Devices (one name three times), Usage (two pairs), Health checks (two pairs).
- known: UI-15, the sheet does not close with Escape. UX-14 gives the one change that fixes both.
- known: round-1 note 16, column heads that say the thing twice ("expert term / term", "driver / driver"): still so.
- known: `swarm-board.md`, the radios table's tall rows at 390 px.
