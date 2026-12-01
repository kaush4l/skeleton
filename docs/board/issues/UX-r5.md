# UX, round 5: the critic's second look (the look and the motion)

Build under test: `16ff8a0` on `dev/firmware`, the release `wickd` named in `UNDER-TEST-3.txt`
(SHA-256 `1c01770c…8c02b`, checked), `--machine simulated --dev`, on `127.0.0.1:8417`; observe
mode, and apply mode on the simulated machine for the Keep pages. Judge: the UX critic.
Date: 2026-12-01. Scripts, numbers and pictures: `scratchpad/board/ux/r5/` (every picture below is
`shots/<folder>/<name>.png` under it; every command is `node <script>.js …` run there with the
server up).

## Verdict

**7.0 out of 10. A real step, and not there.** The builder took 25 tickets seriously: 15 are
fixed by my own measurements and 12 are fixed in part; none was left alone and none of the
builder's numbers was false. A job page is now its state, its form and its numbers (3 to 9 phone
screens where there were 16 to 70); a phone always shows where you are and how to leave; the help
note folds in place with no jump at all (0.0 px on every frame); content is no longer glass (2
blurred layers a page, where there were 16 to 22); both sheets dim the page, leave by the way they
came, close on Escape; one type scale, six corners, one left edge; 31,628 runs of text with no
real miss in three layouts (the one miss found is inside the night sheet: UX-34). It reads as one system now, and by day and by night it is calm.

What still stands between this and 9.5 is that a person meets a cut word, a hidden control or a
missing motion on most screens. The bar cuts the page's own title to "Wireless …" at every desk
width; the phone's tab bar says "How a c…" on every screen; the Devices table hides its actions
off the side of its card at 1280 and 1728; a change waiting for Keep, the one thing with a clock
on it, scrolls out of sight on a phone and on every job page; and in Safari's engine, the browser
of the phone this look is modelled on, nothing folds: folds, help notes and menu sections snap in
one frame. The glass is frosted and tidy; it is not yet liquid.

**Score: 7.0.** One line: no page is broken any more, but three Highs and ten Mediums are open,
and each of them is a thing a person sees in plain use.

| Page | Phone 390 | Desk 1280 / 1728 | The one-line reason |
|---|---|---|---|
| Status | 6 | 6.5 | a clear first screen; then 15 phone screens; the check table is set flush right on a phone; the devices table is cut |
| Wireless network (19 fields) | 7.5 | 7.5 | composed; the form starts on the second screen at a desk; a select is cut mid-letter on a phone |
| Gatekeeper | 6.5 | 6.5 | 9 and 6.8 screens; a card stands above "On this page" |
| Blocklist, Usage, This board | 7.5 | 7.5 | state, form, numbers, folds |
| Devices | 6 | 6 | the table: 1,063 px in a 762 px card, the actions out of sight |
| Health checks | 7.5 | 8 | the plots can be read now |
| Live graphs | 5.5 | 6 | no bar, no menu, no way round; eight cards that say "no traffic yet" |
| Concepts | 5.5 | 6.5 | 46 and 22 screens, every job open |
| A small plan | 8 | 8 | still the best page |
| A long plan | 5.5 | 5.5 | the same 88-line file twice; Apply 5,018 px down |
| Waiting for Keep | 5.5 | 6.5 | right at rest; gone once you scroll |
| Backup upload, import | 6 | 6 | no frame; the title in a card glued to the top |
| The menu (sheet, rail) | 8.5 | 7.5 | the sheet is right; the rail tucks 14 px under the bar |
| Layout and theme | 8 | 8.5 | right; at night the chosen theme's name is 3.2:1 |
| Tabs and Side menu skins | 7 | 7 | no glass leaked in; contrast right; Tabs still breaks an address in two |
| **Overall** | **7.0** | **7.0** | **one system, with a flaw in sight on most screens** |

## What was covered

| What | Number |
|---|---|
| Tickets checked again | 27: UX-1 to UX-25, UI-7, UI-8 |
| Kinds of page opened | 23: status, wireless network, gatekeeper, blocklist, devices, usage, health checks, This board, backup, time server, door forwarding and schedules (empty), concepts, guide, lifecycle, a small plan, a long plan, applied and waiting for Keep, after Keep, live graphs, backup upload, DD-WRT import, not found (two addresses) |
| Layouts | Simple on all; Tabs and Side menu on 8 pages each for contrast, 3 for leaks, forms and tables pictured, bars hit-tested at 390 |
| Sizes and themes | 390×844, 768×1024, 1280×900, 1728×1117, day and night; the bar at 21 widths from 320 to 2560; the bar's title at 12; the rail under the bar at 7 |
| Engines | Chromium 143 on the GPU (everything); on SwiftShader and on the headless software compositor (frame cost, blur); WebKit 26.0, Safari 26's engine (what it supports, motion frame by frame, layout, 14 pictures); Firefox 148.0.2 would not start (see "Could not test") |
| Modes | observe; apply on the simulated machine: 4 changes applied, 1 kept, 3 left to run out |
| Pictures | 521 |
| States | rest, hover and pressed for 11 components by day and by night; keyboard focus for 13 (9 Tab stops walked, three views); disabled (set by hand: 5 controls); a form sent back with two problems (4 views); both sheets open; a select open at five scroll places; reduced motion, reduced transparency, more contrast, forced colours |
| Motion sampled every frame | 22 motions in Chromium, each again under reduced motion; 14 in WebKit; the help note on 4 fields × 2 sizes × open and close with the label's width on each of 97 frames; the page change (3 views) |
| Text contrast on the drawn page | 31,628 runs: Simple 6,794, Tabs 13,642, Side menu 11,192; below 4.5:1 after setting aside lines cut by a window or scroller edge: 0; plus 20 reads of the segmented control in the form and in the sheet (2 misses: UX-34) |
| Hit tests (the area a finger reaches) | 587 controls on 14 pages in Simple at 390; Tabs on 4 pages, Side menu on 1 |
| Frame cost | 60 scrolls of 2.5 s (three runs each of 20 variants); this Mac was busy (load 40 to 67), so each figure is the middle of three and rough |
| Files read | `server/src/style.css` (about 900 of its 1,804 lines), `server/src/graphs.rs` (the page and the picture), `docs/judging/b1-ux.md`, the served `/keep.js`, UI-7 and UI-8 in `UI.md` |
| Hours of load | none (not this department's) |

## The check-again table

| id | verdict | evidence, in one line |
|---|---|---|
| UX-1 | fixed in part | `r5-ux1.js`: 390: 7 of 8 job pages ≤ 7 screens (gatekeeper 9.0), form top ≤ 1,700 on 6 of 8 (1,796; 1,717); 1280: ≤ 4 screens on 6 of 8 (4.2; 6.8), form top ≤ 900 on 1 of 8 (762; the rest 916 to 1,318); no second column. Rest: UX-38 |
| UX-2 | fixed in part | 1280: rail top 120 (sticky); 390: a menu control and the title found at 25 scroll offsets on 4 of 5 pages (one offset mid cross-fade on the fifth); but the bar's title is a 90 px box ("Wireless …") from 800 px and 0 px wide from 720 to 799. Rest: UX-29 |
| UX-3 | fixed in part | "-46 dBm" is one line and no value is set a letter to a line; but Devices' rows are 73 to 89 px, the table is 1,063 px in a 762 px card, Tabs sets "10.77.0.150" on two lines, a phone breaks "thro / ugh". Rest: UX-27 |
| UX-4 | fixed | `helpjump.js`: first-frame jump 0.0 px for 3 fields × 2 sizes × open and close; `r5-helplabel.js`: label width 240.0 (desk), 288.0 and 225.0 (phone) on all 97 frames; no overshoot |
| UX-5 | fixed | `r5-bar.js`: nothing cut at 21 widths; bar x 10 and right gap 10 at 768 and 1024; mark 100 = rail 100 and last button 1180 = card 1180 at 1280 (244 and 1484 at 1728). The second row it kept: UX-30 |
| UX-6 | fixed in part | `r5-blur.js`: 2 blurred layers at rest, 3 with a sheet (≤ 4 holds); the bars do work (mean change 3.1 to 6.5); the rail (1.3) and the sheets (0.6 to 1.3) are under the check's 2. Rest: UX-36 |
| UX-7 | fixed | `pixels.js`: at scroll 0 the pixels at (30,2), (30,26), (30,40) are the same with the rule and without it at 768, 1280 and 1728, day and night. What it paints once scrolled: UX-40 |
| UX-8 | fixed in part | `type.js` on 11 pages: 7 sizes (34, 22, 17, 15, 13.8 mono, 13, 12), 4 weights, tracking set per step, a card's name 22 over a 17 heading; 30,525 characters are still 13 px against 24,738 at 15. Rest: UX-42 |
| UX-9 | fixed | plot 120 px (96 on a phone); highest and lowest value, "usual", "1 in 100" and three time marks are text in the figure (4 figures read). The sentence under it: UX-43 |
| UX-10 | fixed | chip row 48 px at 390 on 9 pages (40 at 1280); 17 chips one line each (`nowrap`, 44 px), a 24 px fade at the right. Its length now: UX-41 |
| UX-11 | fixed | "?" 12 px after every text field and select (11 of 11), one column of "?" at x 1129; an error starts at the control's left (647 = 647; 31 = 31), 13 px, a 6 px dot, a 3 px ring; Tab goes field, its own "?", next field |
| UX-12 | fixed | reduced motion: "Advanced details" 49 → 2,324 px in the first frame (settled 0 ms); `::details-content` and `::picker(select)` report `transition: none` |
| UX-13 | fixed | rail section settles in 380 ms; a sheet's close has 17 to 18 frames between (150 ms); the phone sheets start at +24 px and go back down the same way; the list opens below at three scroll places, origin its centre |
| UX-14 | fixed | the sheet covers the tab bar (bottom gap 8 px); pixel (20,200) 243 → 165 by day, 20 → 10 at night; a tap at (20,200) closes it; Escape closes it and focus returns to its button; handle 36 × 5 px |
| UX-15 | fixed in part | bar 64 px, tabs 56 px, one line, 24 px signs, exactly one current tab (Menu on a job page); "How a change happens" is cut at 320, 360, 390 and 430 (137 px in 49 to 71). Rest: UX-31 |
| UX-16 | fixed in part | names-and-values: 268 px from name to value at 1280 and 1728 (288 on This board); a plan's `table.diff` still 579 px. Rest: UX-47 |
| UX-17 | fixed | banner pixel rgb(254,242,221): R − B = 33; its shadow is the card's, no filter. The Keep banner's shadow: UX-39 |
| UX-18 | fixed | `tbody th pre`: transparent, padding 0, no shadow, on This board (10) and Usage (10), three sizes |
| UX-19 | fixed | no button wider than its words plus 36 px at 1280 or 1728 on 8 pages; row actions 28 px, 13 px / 500, accent, no fill; the primary flat (no glow); "Turn Gatekeeper on" is a button |
| UX-20 | fixed in part | timeline: red, amber-brown, blue, blue; the list under it: no swatch, four grey badges, "slowdown" beside the lane's "slow or lossy". Rest: UX-44 |
| UX-21 | fixed in part | disabled segment opacity .45 and `not-allowed`; disabled primary no shadow, no filter; the ring on "Advanced details" 155 × 48 at 10 px; the phone select is 44 px and one line, but cut mid-letter with no chevron. Rest: UX-33 |
| UX-22 | fixed | radii in use: 6, 10, 18, 30, 34 and the capsule; title, loose lines and card text all at x 395 (31 on a phone) on 10 pages |
| UX-23 | fixed in part | every grid one height (29 of 29 on Concepts); 104 to 168 px by page; two tiles still hold a sentence. Rest: UX-45 |
| UX-24 | fixed in part | pace 40 px, one track of five; button 213 px at 1280; live graphs' title on the air; backup upload and import keep the title in a card, and none of the three has a bar. Rest: UX-46 |
| UX-25 | fixed in part | `r5-touch.js` (hit test at 390): nothing under 44 px on 9 of 14 pages; 18 row actions reach 32 px, the pace's segments 34, the file field 36, card names 37. Rest: UX-37 |
| UI-7 | fixed | `contrast.js` in both skins, 8 pages, 4 views: Tabs 13,642 runs, Side menu 11,192; 0 below 4.5 once lines cut by an edge are set aside; lowest 4.6 (tab names), badges 4.87 |
| UI-8 | fixed | hit test at 390: the bars' controls in both skins are 44 px tall ("Use" in Tabs 36 × 44); the brand link in Tabs reaches 29 px; nothing under the ticket's 24 px |

Counts: 15 fixed, 12 fixed in part, 0 not fixed, 0 could not check. The builder called UX-2, 3,
6, 16, 21 and 25 fixed; each holds to the letter of its main line and leaves the rest named above.

## New tickets

| id | severity | kind | title |
|---|---|---|---|
| UX-26 | High | bug | A change waiting for Keep goes out of sight: on a phone and on every job page the banner with the clock scrolls away, and nothing else says a change waits |
| UX-27 | High | bug | Tables: Devices is 1,063 px in a 762 px card with its actions out of sight; Tabs breaks an address in two; a phone breaks "through" and sets sentences flush right (rest of UX-3) |
| UX-28 | High | gap | In Safari's engine nothing folds: folds, help notes and menu sections open in one frame |
| UX-29 | Medium | bug | The bar cuts the page's title to the brand's width: "Wireless …" from 800 px, nothing from 720 to 799; the rail lights the wrong row on Gatekeeper (rest of UX-2) |
| UX-30 | Medium | bug | From 720 to 1439 px the bar is two rows (92 px) and the sticky rail sits 14 px under it |
| UX-31 | Medium | bug | The phone's tab bar cuts its fourth word on every screen: "How a c…" (rest of UX-15) |
| UX-32 | Medium | bug | An open select list is see-through with sharp words behind it, runs 10 px off the bottom of a phone, and has 38 px rows on touch |
| UX-33 | Medium | bug | On a phone a select with long words is cut mid-letter and loses its chevron (rest of UX-21) |
| UX-34 | Medium | bug | In the night sheet the chosen theme's name is 3.2:1, and the sheet draws the segmented control another way than the form does |
| UX-35 | Medium | gap | Pages UX-1 did not name: Status is 15 phone screens, Concepts 46, and a long plan prints one file twice with Apply at the very end |
| UX-36 | Medium | gap | Blur where it does no work: the rail and the sheets; with no GPU the page scrolls at 2 to 5 frames a second (rest of UX-6) |
| UX-37 | Medium | gap | On touch 18 row actions reach 32 px, the pace's segments 34, the file field 36 (rest of UX-25) |
| UX-38 | Medium | gap | Job pages at a desk: the form starts 916 to 1,318 px down on 7 of 8 pages; two pages are over 4 screens (rest of UX-1) |
| UX-39 | Low | gap | The Keep banner looks like a note: same amber, the seconds as body text, two banners stuck together, the float shadow at rest |
| UX-40 | Low | gap | Once scrolled, the top 22 px of the window is a band of flat colour that cuts the glow (after UX-7) |
| UX-41 | Low | gap | A chip and a fold's row give the pointer no answer; 17 chips make a strip 2,502 px long |
| UX-42 | Low | gap | Type: a card's first paragraph is still the grey footnote; 9 and 10 px words in a picture; "Wi-" / "Fi" (rest of UX-8) |
| UX-43 | Low | gap | A history's figures are still one sentence of 154 to 200 characters; the live graph has no time marks (rest of UX-9) |
| UX-44 | Low | gap | The list of drops has no swatch and says "slowdown" where its lane says "slow or lossy" (rest of UX-20) |
| UX-45 | Low | gap | Tiles are 104 to 168 px by page; two hold a sentence (rest of UX-23) |
| UX-46 | Low | gap | Three pages have no frame at all; two keep the title in a card; a quiet connection takes a full row among half-width graphs (rest of UX-24) |
| UX-47 | Low | gap | A plan's "What changes" puts the new value 579 px from the name; code wells cut long lines with no sign (rest of UX-16) |
| UX-48 | Low | gap | The calm preferences on the new layers: sheets cut in one frame; a sheet stays 86 % under reduced transparency; bars stay 58 % under forced colours |
| UX-49 | Low | gap | The phone's top bar: "Log out" is its largest thing on every screen |
| UX-50 | Low | gap | Frosted, not liquid: nothing in the glass changes shape |

Counts: 3 High, 10 Medium, 12 Low.

---

### UX-26 · High · A change waiting for Keep goes out of sight: on a phone and on every job page the banner with the clock scrolls away, and nothing else says a change waits
- **Kind:** bug
- **Where:** `aside.banners:has(form)` (`server/src/style.css`, the 960 px block: `position: sticky; top: var(--sticky-top)`); where `html.rs` puts the aside (inside the page's short head column on a job page, in the page's own column on Status); the served `/keep.js`.
- **Picture:** `shots/apply/after-apply-d1280-light-full.png`, `shots/apply/keep-status-p390-dark-top.png`, `shots/apply/keep-wifi-p390-light-scrolled900.png`, `shots/apply/keep-status-d1280-light-scrolled900.png`
- **Seen:** apply mode on the simulated machine, Gatekeeper turned on, 90 s to press Keep. Status at 1280: the banner stays (top 189 at scroll 300, 900 and 2,000). Wireless network and Gatekeeper at 1280 and 1728: in sight at scroll 300 (top 129), gone at 900 (top −471 and −520) and at 2,000: the aside is sticky only inside the head column, which scrolls away. At 390 and 768, on every page: `position: static`, top −592 at scroll 900. With the banner gone nothing on screen says a change waits: the bar's badges say "apply mode" and "simulated machine", the tab bar says nothing. The page itself tells the reader to "Check that everything still works, then press Keep within 89 s"; checking means scrolling and opening other pages; when the time runs out every step is undone. (The seconds do count down: `/keep.js` rewrites them each second.)
- **Expected:** what waits for you stays in sight on every page, at every width, for the whole window; Apple keeps a running thing in a floating capsule. Exact: one line that floats (the bar material; 44 px at a desk, 52 on a phone): the question, the seconds in tabular figures, Keep, Undo. At a desk it stops 8 px under the bar; on a phone it sits 8 px above the tab bar. Only this line sticks, never the other banners with it.
- **To see it:** start `wickd --machine simulated --dev --mode apply`; `node r5-apply3.js`; `node r5-apply4.js` (prints the banner's top and "IN VIEW" or "out of sight" for 7 pages and widths at 4 scroll offsets).
- **Smallest fix:** make `aside.banners` a child of `main`'s own column on every page (as on Status), and from 0 px give the card that holds the Keep form `position: sticky; top: calc(var(--bar-h) + 18px)`; below 720 px `position: fixed; inset: auto 10px calc(84px + env(safe-area-inset-bottom))`.
- **Checks when fixed:** `r5-apply4.js`: "IN VIEW" at scroll 0, 300, 900 and 2,000 on `/`, `/c/wireless-network` and `/c/gatekeeper` at 390, 768, 1280 and 1728.

### UX-27 · High · Tables: Devices is 1,063 px in a 762 px card with its actions out of sight; Tabs breaks an address in two; a phone breaks "through" and sets sentences flush right (rest of UX-3)
- **Kind:** bug (the break of UX-3 is gone in Simple; the menu's rail took 272 px from the card and the table did not follow)
- **Where:** `.table-wrap` and the Devices table (Devices, and its copy on Status); "How fast wickd answers" on Status; `server/src/skins/blue-tabs.css` (cells still `overflow-wrap: anywhere`); the phone's rows-as-a-list rule for three-column tables (`style.css`, below 560 px).
- **Picture:** `shots/cu/devices-table-d1280-light.png`, `shots/cu/devices-table-d1728-dark.png`, `shots/skins/tabs-devices-table-d1280-dark.png`, `shots/screens/status-p390-light-s00-y2158.png`
- **Seen:** Simple, Devices at 1280: the table is 1,063 px wide in a 762 px box, 301 px hidden; at 1728: 1,063 in 922. The last column (Wake, Pause, Fixed address) is out of sight at 1280 and cut at 1728 ("on oth", then "Wake" alone); "address lent until" is cut mid-word ("lease exp", "2026-12"). No fade, `mask: none`, and no scrollbar shows at rest. "How fast wickd answers" at 1280: 780 px in 762, its last head cut ("Fail"). Rows are 73 to 89 px for one-line values (the check asked 60): "not seen now (address still lent)" is three lines in a 124 px column while 301 px of the table are already off the card. Tabs skin, 1280, night: "10.77.0.150" is two lines ("10.77.0.1" / "50") in a 66 px cell, the lease time two lines. Phone, Status, "The auto check" (9 rows): the sentences of the third column are set flush right in a 176 px column, up to 11 lines deep; "wlx020000000a90 through" breaks as "thro" / "ugh"; a row's badge sits up to 140 px under its name.
- **Expected:** a table fits its card, or shows that it goes on; a word, an address or a moment never breaks inside itself, in any layout. Exact: Devices `scrollWidth` = `clientWidth` at 1280 and 1728 (the hardware address as a 12 px caption under the name, the lease as "01:03" with the date in its `title`, the three actions as one 44 px "more" button under 1,100 px of card); where a table must scroll, a 24 px fade on the cut side (the chip row has one) and a sticky first column; a row of one-line values at most 56 px; on a phone a cell that holds a sentence starts on its own line under the name, flush left, the full width.
- **To see it:** `node tables.js devices d1280`; `node tables.js status d1280`; `node r5-last.js` (lines "TABS devices" and "STATUS tables"); `node screens.js screens status p390 light 'section.card:has(form[action="/admin/auto-check"]) table'`.
- **Smallest fix:** let the Devices table take the list form whenever its card is under 1,100 px (a container query on `.card`; the names-and-values tables already do this at every width); in both skins `:is(td, th) :is(p, code)` with an address, a hardware address or a moment gets `white-space: nowrap`; in the phone list rule, `td:last-child:has(p:not(.nowrap)) { grid-column: 1 / -1; text-align: start }`.
- **Checks when fixed:** `tables.js`: `scrolls: false` for Devices at 1280 and 1728 (or a mask on the wrap), `rowH` at most 60; `r5-last.js`: `addressLines: 1` in Tabs; on a phone no right-aligned cell deeper than 2 lines, and "through" on one line.

### UX-28 · High · In Safari's engine nothing folds: folds, help notes and menu sections open in one frame
- **Kind:** gap (round 4 could not test another browser; this Mac has a headless WebKit 26.0)
- **Where:** `html { interpolate-size: allow-keywords }` (`style.css:126`) and the `block-size` transition on `details::details-content`. Every fold (12 on a job page), every help note (19 on wireless network), every section of the menu.
- **Picture:** none (timing): `wk-motion.txt` beside `r5-motion.txt`; `shots/other/webkit-wifi-p390-form.png` for the layout there
- **Seen:** WebKit 26.0 (Safari 26's engine): `CSS.supports('interpolate-size: allow-keywords')` is false. "Advanced details" goes 49 → 2,306 px with 0 sampled frames between its ends (Chromium: 48 frames, settled in 409 ms). A help note 69.5 → 175.5 px: 0 frames between (Chromium 366 ms). A rail section 406 → 562 px: 0 frames (Chromium 380 ms). What does move there: the switch's knob (388 ms), both sheets (they rise 24 px in about 375 ms and leave in about 130), the page change. So on an iPhone the page's most frequent motion, the one UX-4 and UX-13 were about, does not exist. The other Chromium-only parts fall back cleanly: corners are round at 22 and 26 px, a select opens the system's own list and ends its words with an ellipsis, no page is wider than the screen (5 pages checked).
- **Expected:** the brief names the newest iOS; the fold must move in its browser. Exact: in WebKit 26 a fold, a help note and a rail section each have at least 8 sampled frames between their ends (at 30 frames a second) and settle in 300 to 450 ms, by the same spring.
- **To see it:** `node wk-support.js`; `node wk-motion.js` (lines "WK desk fold-open", "help-open", "rail-section-open": `framesBetween`).
- **Smallest fix:** fold with a grid row, which every engine animates: one wrapper around a fold's content; `details::details-content { display: grid; grid-template-rows: 0fr; transition: grid-template-rows var(--spring-ms) var(--spring), content-visibility var(--spring-ms) allow-discrete } details[open]::details-content { grid-template-rows: 1fr }`, the wrapper `min-height: 0; overflow: clip`.
- **Checks when fixed:** `wk-motion.js`: `framesBetween` ≥ 8 and `settledAfterMs` 300 to 450 for the three; `helpjump.js` in Chromium still 0.0 px.

### UX-29 · Medium · The bar cuts the page's title to the brand's width: "Wireless …" from 800 px, nothing from 720 to 799; the rail lights the wrong row on Gatekeeper (rest of UX-2)
- **Kind:** bug
- **Where:** `header.top .page-title` (`style.css:475`–`490`: `grid-area: brand; contain: inline-size`); `.brand { font-size: 0 }` under 800 px; the fixed range `animation-range: 80px 140px` (`:495`); the rail's current row (`html.rs`).
- **Picture:** `shots/bar/scrolled-1000.png`, `shots/bar/scrolled-768.png`, `shots/bar/rail-under-bar-1280.png`
- **Seen:** once the page has scrolled, the bar's title lives in a box as wide as the words "wick-router": 90 px. "Wireless network" needs 134: it is drawn "Wireless …" at 800, 834, 1000, 1024, 1280 and 1440 (and in WebKit 26), with 121 px of empty bar between it and the tools at 1280. "Plan: Time server" and "How a change happens" are cut the same way. From 720 to 799 px the box is 0 px wide: no title at all, and no rail at that width; scrolled, a page says only "Menu" (at 768, 21 to 24 of 25 scroll offsets show no title on each of 5 pages). At a desk the large title is fully under the bar from scroll 64 and the bar's title reaches 60 % at about 116: for 50 px neither can be read. Opened by its plain address, Gatekeeper lights "Safety rules (hardening presets)" in the rail, not "Gatekeeper (firewall)".
- **Expected:** the title is whole wherever it shows. Exact: the title's box is as wide as its words up to 24 characters, then an ellipsis, at every width from 720; the hand-over follows the title itself (a `view-timeline` on `main h1`) so that at no offset both are under 60 %; opened plainly, a page lights the rail's row whose address has no part after `#`.
- **To see it:** `node r5-title.js` (12 widths: box, `cut`); `node r5-static2.js` (lines "UX-2 t768").
- **Smallest fix:** remove `contain: inline-size`; place the title by itself (`position: absolute; left: 62px; max-width: 24ch`) and give the brand's cell `min-width: 24ch` from 800 px.
- **Checks when fixed:** `r5-title.js`: `cut` empty at all 12 widths and width above 0 from 720 to 799; `r5-static2.js`: `fails: []` at 768; `railCurrent` on `/c/gatekeeper` is "Gatekeeper (firewall)".

### UX-30 · Medium · From 720 to 1439 px the bar is two rows (92 px) and the sticky rail sits 14 px under it
- **Kind:** bug
- **Where:** `header.top` from 720 px (`grid-template-areas: "brand tools account" "modes modes modes"`); the one-row rule only from 1440 px; `--bar-h: 76px; --sticky-top: 88px` (the 720 px block).
- **Picture:** `shots/bar/bar-1280.png`, `shots/bar/rail-under-bar-1280.png`, `shots/apply/keep-status-d1280-light-scrolled900.png`
- **Seen:** from 720 to 1439 px the bar is 92 px tall; its second row holds two badges, one a 328 px sentence ("observe mode: nothing on the machine is changed"). From 1440: one row, 62 px, the badges "Observe" and "Simulated". With those one-word badges the same single row fits from a 1,100 px window: put in by hand at 1100, 1180, 1280 and 1366 it is 62 px with 8 to 30 px between tools and buttons (at 1024 it does not: 71 px short). Sticky things stop at 88 px while the two-row bar ends at 102: once scrolled, the rail's top 14 px (its edge, its corners, half its padding) are under the bar at 1024, 1100, 1280, 1366 and 1439; the top of a sticky banner too. From 1440 there are 16 px between them. Glass under glass, on every scrolled page of a laptop.
- **Expected:** one row wherever it fits; nothing sticky under the bar. Exact: bar 62 px from 1100; rail top − bar bottom = 16 px at every width from 1024.
- **To see it:** `node r5-bar.js` (`rows`, `bar`); `node r5-overlap.js` (`overlapPx`); `node r5-last.js` (lines "ONE-ROW").
- **Smallest fix:** move the 1440 px rules to 1100 px; from 1024 to 1099 show "Layout and theme" as its sign alone, as a phone does (133 px back); where two rows stay, set `--bar-h: 92px` so `--sticky-top` follows.
- **Checks when fixed:** `r5-bar.js`: `rows: 1` and height 62 from 1100; `r5-overlap.js`: `overlapPx` at most −8 at all 7 widths.

### UX-31 · Medium · The phone's tab bar cuts its fourth word on every screen: "How a c…" (rest of UX-15)
- **Kind:** bug
- **Where:** `nav.tools` below 720 px; the tool's name in `html.rs` (`TOOLS`).
- **Picture:** `shots/screens/wifi-p390-light-s00-y0.png`, `shots/bar/tabbar-320.png`
- **Seen:** at 320, 360, 390 and 430 px "How a change happens" needs 137 px and has 49 to 71: "How a c…". At 320 "Concepts" is cut too (56 px in 49). It is on every screen of a phone, in the one bar that never leaves. (Known as the builder's P-1: the ui lane owes a short name.)
- **Expected:** no cut word in the tab bar from 320 to 430 px. A name of 7 letters fits 49 px at 12 px / 500.
- **To see it:** `node r5-static2.js` (lines "UX-15": `CUT`).
- **Smallest fix:** a tab name for that tool ("Steps" or "Changes"; the page keeps its title); at 340 px and under, labels at 11 px.
- **Checks when fixed:** no `CUT` in the "UX-15" lines at 320, 360, 390 and 430.

### UX-32 · Medium · An open select list is see-through with sharp words behind it, runs 10 px off the bottom of a phone, and has 38 px rows on touch
- **Kind:** bug
- **Where:** `::picker(select)` and `select option` (`style.css`, the `@supports (appearance: base-select)` block). Chromium, where the list is drawn by the page.
- **Picture:** `shots/states/select-open-p-channel.png`, `shots/states/select-open-p-channel-bottom.png`, `shots/states/ghost2-compare.png`, `shots/states/ghost3-compare.png`
- **Seen:** phone 390, Channel (38 options): the list may be 440 px tall under a button that ends at y 408: it ends at 854 of 844, 10 px off the screen, with no bottom edge. It lies over the tab bar, and the tab bar's signs and words ("Status", "Guide", "Concepts", "How a c…", "Menu") show through it, sharp, across "165 (5 GHz)" and "1 (2.4 GHz)". With the tab bar hidden, the form behind shows the same way ("Balanced (speed and stability)"). The fill is 58 % and the computed filter is `blur(28px) saturate(1.8)`, yet this Chromium (143, GPU compositor) draws no blur for the list: ten variants tried (the card's isolation off, no transition, no scale, the tab bar not fixed, its own blur off, and five more): no change. A popover sheet at the same 58 % over the same tab bar leaves no letter. Rows are 38 px on a touch screen.
- **Expected:** a list reads over anything and stays on the screen. Exact: its fill is the sheet's (86 %), so it does not lean on a blur; its bottom edge is at least 12 px from the screen's; a row is 44 px on `pointer: coarse`.
- **To see it:** `node r5-pickerghost.js`; `node r5-pickerghost2.js`; `node r5-pickerghost3.js`; `node picker.js` (`optionH`).
- **Smallest fix:** `::picker(select) { background: var(--bar-sheen), var(--sheet-fill); margin-bottom: 12px; position-try-fallbacks: flip-block }` and `select option { min-height: 44px }` in the coarse block.
- **Checks when fixed:** in strip A of `ghost3-compare.png` no tab word can be read; the list's bottom ≤ 832 at 390 × 844 for Channel; `picker.js`: `optionH: 44` at 390.

### UX-33 · Medium · On a phone a select with long words is cut mid-letter and loses its chevron (rest of UX-21)
- **Kind:** bug
- **Where:** `select` under `appearance: base-select` (`display: flex`, `overflow: visible`); Security on wireless network; Chromium.
- **Picture:** `shots/states/select-long-p-light.png` (beside `shots/other/webkit-wifi-p390-form.png`, where WebKit draws it right)
- **Seen:** at 390 px the chosen option needs 454 px and the field has 326: "WPA2 + WPA3 (old and new devices; WP" ends mid-letter at the padding, with no ellipsis, and the chevron is gone (`::picker-icon` is 0 px wide). It reads as a text field holding too many words; Channel under it keeps its chevron. `text-overflow: ellipsis` is set, on a box that does not clip. WebKit 26 draws "WPA2 + WPA3 (old and new device…" and a mark. The Side menu skin cuts the same option in a select of about 210 px at 1280.
- **Expected:** one line, an ellipsis, the chevron always. Exact: `::picker-icon` 7 px wide at every width; the words' box clips.
- **To see it:** `node clip.js states/select-long-p-light.png wifi p390 light --dpr 3 --sel '.field:has(#f-security)'`.
- **Smallest fix:** `select::picker-icon { flex: none } select selectedcontent, select > button { min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap }`.
- **Checks when fixed:** the icon's computed width is 7px at 390; the picture shows "…" and the chevron.

### UX-34 · Medium · In the night sheet the chosen theme's name is 3.2:1, and the sheet draws the segmented control another way than the form does
- **Kind:** bug
- **Where:** `form.prefs .segmented` (the muted colour, 13 px) over the night lens `rgba(255,255,255,.22)`.
- **Picture:** `shots/states/prefs-sheet-p-dark.png`, `shots/states/prefs-sheet-p-dark-seg.png`
- **Seen:** night, Layout and theme: the chosen "dark" is rgb(176,183,197) on rgb(93,95,101): 3.17:1 on a phone (13.5 px / 600) and 3.22:1 at a desk (13 px / 600); "auto" and "light", not chosen, are 6.4:1. The chosen one is the hardest to read. By day: 7.59 chosen, 5.5 the others. In a form the same control ("Band") is 15 to 16 px in the text colour: 5.8:1 chosen at night, 18.6 by day. One control, two drawings. (The 31,628-run pass does not open the sheet, which is why it did not show there.)
- **Expected:** at least 4.5:1 for every segment in both themes (WCAG 1.4.3); the sheet's segments are the form's.
- **To see it:** `node r5-seg.js`.
- **Smallest fix:** drop the muted colour and the small size from the sheet's segments.
- **Checks when fixed:** `r5-seg.js`: every ratio ≥ 4.5; "form" and "sheet" rows report one size and one text colour.

### UX-35 · Medium · Pages UX-1 did not name: Status is 15 phone screens, Concepts 46, and a long plan prints one file twice with Apply at the very end
- **Kind:** gap
- **Where:** the Status page's view tree; `server/src/concepts.rs`; a plan's steps (`pre` wells).
- **Picture:** `shots/pages/status-p390-light-full.png`, `shots/pages/status-d1280-light-full.png`, `shots/screens/concepts-d1280-light-s00-y620.png`, `shots/apply/gk-plan-d1280-light-full.png`
- **Seen:** Status: 12,924 px at 390 (15.3 screens), 8,545 at 1280 (9.5): 13 cards of one weight, the tallest 2,896 px on a phone: the monitor's list, a nine-row check table, an eight-column timing table with two plots, then one card a job (Uplink, Wireless network, Devices, Home network, Health checks, Gatekeeper) that repeats that job's first card. Concepts: 38,878 px at 390 (46.1 screens), 19,533 at 1280 (21.7): all 29 jobs open, each 491 to 896 px, the numbers four boxes deep (area, job, grid, tile). A plan: Gatekeeper's is 5,020 px at 1280 (5.6 screens) and 5,570 at 390 (6.6): one 88-line file is printed whole in step 1 (check it) and again in step 2 (load it), 1,740 px each; its lines run 1,818 px past the well at a desk and 2,350 on a phone, with no sign; in apply mode the Apply button is at y 5,018.
- **Expected:** Status says the state in a screen and links to the rest: at most 4 screens at 390 and 2.5 at 1280 (four tiles first: internet, Wi-Fi, devices, waiting; "The auto check" and "How fast wickd answers" as shut folds or pages of their own). Concepts: each job a shut row (its name, one line, three numbers): at most 12 screens at 390. A plan: a well over 12 lines shows 12 and "Show all 88 lines"; step 2 says "the file checked in step 1"; at most 2.5 screens at 1280 with wells shut, and Apply, or a line that says where it is, in the first screen.
- **To see it:** `node r5-ux1.js` (status, concepts); `node r5-last.js` (lines "PLAN").
- **Smallest fix:** `details.fold` for the two engineer's cards on Status and for each job on Concepts; a `pre` over 12 lines inside `details.lines` (both components exist).
- **Checks when fixed:** `r5-ux1.js`: status ≤ 4 screens at 390 and ≤ 2.5 at 1280, concepts ≤ 12 at 390; `r5-last.js`: the plan's total ≤ 2,250 px at 1280.

### UX-36 · Medium · Blur where it does no work: the rail and the sheets; with no GPU the page scrolls at 2 to 5 frames a second (rest of UX-6)
- **Kind:** gap (the rail's glass was this critic's own ask in UX-2; measured, it shows nothing)
- **Where:** `.frame.simple > nav.menu.simple` from 1024 px (the two `backdrop-filter` lines); `--sheet-fill` (86 %) with `--bar-filter` on `form.prefs` and the menu sheet.
- **Picture:** `shots/blur-gpu/rail-desk-1-built.png` beside `-2-blur-off.png` (one picture twice); `shots/nogpu/swiftshader-desk1280-scrolled.png`
- **Seen:** the bar (mean change with its blur off 6.5 of 255, 59 % of pixels), the tab bar (5.5, 72 %) and the phone's bar (3.1, 24 %) do work. The rail does not: 248 × 796 px blurred over bare air: mean 1.3, largest 4, 6 % of pixels by day (1.2, 6, 17 % at night); no content ever passes under it. The sheets are 86 % solid: mean 0.6 to 1.3, 3 to 5 % of pixels: glass in name. The cost where no GPU composites (this Mac was busy, so each figure is the middle of three runs and rough): Chromium on SwiftShader, Status at 1280, scrolling: 2.4 frames a second as built (0.8 to 5.2 over the runs), 12 with the rail's blur off, 7 with the bar's off, about 100 with both off; on the headless browser's own software compositor: 57, 93, 81, 120. A phone-sized window on SwiftShader: 11 as built, 113 with both off. On the GPU: 120 either way. The blur is drawn right on SwiftShader (no sharp words through the bar): it is only slow.
- **Expected:** glass only where something passes behind it; every blurred layer changes the picture by a mean of 2 or more over text. Exact: the rail has no filter (the picture does not change: largest difference 4 levels); a sheet is either thin enough to show its blur (tint .72 over the scrim, its words checked the way the tokens check the bar's) or has none; and a reader whose machine crawls can switch the glass off.
- **To see it:** `node r5-blur.js`; `node r5-nogpu.js`; `node r5-nogpu2.js`; `node r5-nogpu3.js`.
- **Smallest fix:** delete the rail's two filter lines; add "Glass: off" to Layout and theme (the look reduced transparency already gets).
- **Checks when fixed:** `r5-blur.js`: no blurred layer under a mean of 2; `r5-nogpu3.js`: 90 frames a second or more as built at 1280 (93 measured with the rail's blur off).

### UX-37 · Medium · On touch 18 row actions reach 32 px, the pace's segments 34, the file field 36 (rest of UX-25)
- **Kind:** gap
- **Where:** `td .button` (the quiet row action of UX-19), `.pace a` (`min-height: 34px`), `input[type=file]`, a card's name link, in the `pointer: coarse` block.
- **Picture:** `shots/cu/devices-table-d1728-dark.png` (the three quiet words; the same on a phone), `shots/pages/graphs-p390-light-top.png`
- **Seen:** by hit test at 390 (the area where the page hands a tap to the control): nothing under 44 px on wireless network, blocklist, usage, health checks, This board, concepts, a plan, guide and lifecycle. Left: Devices and Status, 9 row actions each: the box is 28 px, the reach 32 px tall, "Wake" 39 px wide, the three boxes overlapping by 4 px ("Pause" stops a device's internet, beside "Wake"); Status: 6 card names reach 37 px and 29 job names 42 (their padded areas overlap); live graphs: five segments 61 × 34; backup upload: the file field 36; Gatekeeper: "Doors" 40 wide. All pass WCAG 2.5.8 (24 px); none meets the 44 the tokens name.
- **Expected:** 44 × 44 for each on `pointer: coarse`, and no two reaches overlapping. Row actions on touch: 44 px tall and 16 px apart, or one "more" button 44 × 44.
- **To see it:** `node r5-touch.js simple`.
- **Smallest fix:** in the coarse block: `td .button { min-height: 44px; padding-inline: 12px }`, `.pace a { min-height: 44px }`, `input[type=file] { min-height: 44px }`; card names `padding-block: 10px; margin-block: -6px`.
- **Checks when fixed:** `r5-touch.js simple`: "none under 44" on all 14 pages.

### UX-38 · Medium · Job pages at a desk: the form starts 916 to 1,318 px down on 7 of 8 pages; two pages are over 4 screens (rest of UX-1)
- **Kind:** gap
- **Where:** the job page's view tree (`core/src/screen.rs`); `.frame.simple` from 1024 px.
- **Picture:** `shots/pages/wifi-d1280-light-full.png`, `shots/pages/gatekeeper-d1280-light-full.png`
- **Seen:** at 390 only gatekeeper is over 7 screens (9.0: its form is 4,203 px) and the form's top is over 1,700 on two pages (1,796; 1,717). At 1280: wireless network 4.2 screens and gatekeeper 6.8; the form's top is within 900 px on health checks alone (762); This board 916, backup 936, blocklist 1,037, devices 1,158, gatekeeper 1,189, wireless network 1,208, usage 1,318: the reason to come is on the second screen. No second column: at 1728 the content is 968 px with 244 px of air on each side. On a phone the first card starts at y 586 to 714 (288 px of that are the two test banners a real router does not show). Gatekeeper alone puts a card above "On this page" (chips at y 623, elsewhere 437).
- **Expected:** as UX-1 asked: at 1280 the form's top within 900 px and the page within 4 screens on all 8. Exact: from 1,440 px "Numbers now" stands beside the state card (760 + 456, gap 24); the state card's three grey "Read from…" lines fold; gatekeeper's 54 table fields are shut folds inside its form.
- **To see it:** `node r5-ux1.js`.
- **Smallest fix:** fold the state card's notes (one `details.lines`); the two-column rule from 1,440 px.
- **Checks when fixed:** `r5-ux1.js`: `formTop` ≤ 900 and `screens` ≤ 4 at 1280 on all 8 pages; chips above the first card on gatekeeper.

### UX-39 · Low · The Keep banner looks like a note: same amber, the seconds as body text, two banners stuck together, the float shadow at rest
- **Kind:** gap
- **Where:** `aside.banners > .card`; `aside.banners:has(form) > .card { --card-shadow: var(--float-shadow) }`.
- **Picture:** `shots/apply/after-apply-d1280-light-full.png`, `shots/apply/keep-status-d1280-light-scrolled900.png`
- **Seen:** the Keep card has the fill, size and weight of the "development mode" note above it; "89 s left" is 15 px body text (no bar, no ring). At a desk both banners stick together (91 + 10 + 175 px): with the bar they cover the window down to y 364 of 900, and in the 10 px between them a line of the page shows. The card casts the float shadow at rest (`0 18px 44px -16px` at .26) and has no blur when it does float. The page under it says the same again in a card ("careful: The change … is applied …"). "Undo now" is 8 px from "Keep".
- **Expected:** one compact line (UX-26); the seconds in tabular figures over a 2 px bar that empties with the window (a CSS animation whose duration is the seconds left); the float shadow only while it floats; Undo 16 px from Keep; the second card gone.
- **To see it:** `node r5-apply3.js` (the banners' boxes and shadows).
- **Smallest fix:** `--card-shadow` only under a scroll-driven "stuck" state; `gap: 16px` in the banner's row of buttons.
- **Checks when fixed:** the banner is at most 56 px tall at 1280; its shadow at scroll 0 equals a card's.

### UX-40 · Low · Once scrolled, the top 22 px of the window is a band of flat colour that cuts the glow (after UX-7)
- **Kind:** gap
- **Where:** `header.top ~ .frame::before` (`linear-gradient(var(--air-color) 40%, transparent)`, now faded in by the scroll).
- **Picture:** `shots/cu/topedge-d1280-dark-scrolled.png`, `shots/cu/topedge-d1280-light-scrolled.png`
- **Seen:** at rest it is gone (UX-7 fixed). Scrolled 400 px at night: (30,2) rgb(6,8,13), (30,12) rgb(8,16,31), (30,21) rgb(16,39,78): black over the blue glow, and the rings stop at a straight edge above the bar. By day rgb(238,241,246) over rgb(204,229,253).
- **Expected:** the newest iOS softens what scrolls under a bar; it does not paint the wall over. Exact: (30,2) scrolled is within 6 levels of (30,2) at rest.
- **To see it:** `node pixels.js status d1280 dark 400 30,2 30,12 30,21`.
- **Smallest fix:** the strip repaints the air itself (`background: var(--air), var(--air-color); background-attachment: fixed`) under the same mask.
- **Checks when fixed:** the two reads agree within 6, day and night, at 1280.

### UX-41 · Low · A chip and a fold's row give the pointer no answer; 17 chips make a strip 2,502 px long
- **Kind:** gap
- **Where:** `.row:has(> a ~ a ~ a) > a` (no `:hover`); `details.fold > summary` (no `:hover`, no `:active`).
- **Picture:** `shots/sheets/states-light.png`, `shots/sheets/states-dark.png` (rows "chip" and "fold": three pictures alike)
- **Seen:** hover changes nothing on a chip (pressed: scale .97); a reference fold's row (808 × 48 px, 12 a page) has no hover and no pressed state. Rail rows, tabs and "?" all answer. On wireless network the 17 chips are one strip of 2,502 px in 362 on a phone: the last is 6.9 screens to the side; 4 end in an ellipsis; none marks the section in view. (Known: UI-13; on Devices two chips now both read "Devices (1 connected no…".)
- **Expected:** `:hover` at `rgb(var(--text-rgb) / .05)` and `:active` at `.08` on both; at most 6 chips (the page's cards), the folds behind one "More on this page" chip.
- **To see it:** `node r5-states.js` (lines "HOVER" and "PRESS").
- **Smallest fix:** the two rules; `core/src/screen.rs` lists only the cards in "On this page".
- **Checks when fixed:** no "NOTHING CHANGES" for chip or fold; the strip's `scrollWidth` at most twice its width at 390.

### UX-42 · Low · Type: a card's first paragraph is still the grey footnote; 9 and 10 px words in a picture; "Wi-" / "Fi" (rest of UX-8)
- **Kind:** gap
- **Where:** the jobs' `Node::muted` first lines; `svg.graph.channel-map text`; `dl.metrics dt`.
- **Picture:** `shots/pages/status-d1280-light-full.png`, `shots/screens/wifi-p390-light-s05-y3300.png`
- **Seen:** 30,525 characters at 13 px (20,053 of them grey paragraphs) against 24,738 at 15 px on 11 pages at rest. With every fold open three more sizes show: 11.96 px mono in tables, and 10 px and 9 px words in the channel picture. Buttons track −0.005em beside −0.006em for all other 15 px text. On a phone a tile's name breaks "Devices on the Wi-" / "Fi".
- **Expected:** the first paragraph of a card at body size in the text colour (only "Read from…" lines are footnotes); nothing under 12 px; "Wi‑Fi" with a hyphen that does not break.
- **To see it:** `node type.js d1280 light status wifi gatekeeper blocklist devices usage health concepts plan board graphs`, and the same with `OPEN=1`.
- **Smallest fix:** `Node::body` for a card's first line in the jobs; `svg.graph.channel-map text { font-size: 12px }` at the size drawn.
- **Checks when fixed:** more characters at 15 px than at 13; no size under 12 with `OPEN=1`.

### UX-43 · Low · A history's figures are still one sentence of 154 to 200 characters; the live graph has no time marks (rest of UX-9)
- **Kind:** gap
- **Where:** `figure.history figcaption` (`server/src/monitor.rs`); `svg.graph` (`server/src/graphs.rs`).
- **Picture:** `shots/pages/status-d1280-light-full.png`, `shots/graphs/graphs-drawn-d1280-dark.png`
- **Seen:** the plot can be read now. Under it: "usually 3 ms · 1 in 20 is 27 ms or more · 1 in 100 is 45 ms or more · highest 45 ms · 0 missed of 36 (p50, p95, p99, max)". The live graph, the same family of picture, writes its peak and nothing else: no time marks, no values at its three grid lines (known: 12).
- **Expected:** the figures in the number tiles the system has; the live graph takes the history's axis row.
- **To see it:** `node r5-static2.js` (lines "UX-9": `caption`); `node r5-graphs.js`.
- **Smallest fix:** `Node::Metrics` in place of the sentence; the `p.axis` row under `svg.graph`.
- **Checks when fixed:** `caption` at most 60 characters; `timeMarks: true` in `r5-graphs.js`.

### UX-44 · Low · The list of drops has no swatch and says "slowdown" where its lane says "slow or lossy" (rest of UX-20)
- **Kind:** gap
- **Where:** `server/src/monitor.rs` (the rows), `packages/router/src/jobs/health_checks/drops.rs` (`word()`).
- **Picture:** `shots/pages/status-d1280-light-top.png`
- **Seen:** four rows, four grey badges, no swatch; the lane "slow or lossy" has the row "slowdown".
- **Expected, fix, checks:** as UX-20: an 8 px square in the lane's colour at the start of each row; one word for one thing. `r5-static2.js` (line "UX-20"): each row's `swatch` equals its lane's fill.
- **To see it:** `node r5-static2.js`.

### UX-45 · Low · Tiles are 104 to 168 px by page; two hold a sentence (rest of UX-23)
- **Kind:** gap
- **Where:** `dl.metrics .metric`; the jobs' values.
- **Picture:** `shots/screens/wifi-p390-light-s05-y3300.png`
- **Seen:** every grid is one height. By page at 1280: 104 (devices, blocklist, health checks, This board), 113 (wireless network), 136 (gatekeeper; 153 at 1728), 168 (usage); on a phone 104 to 159. "stay on channel 149 at 80 MHz" is a tile's value in 22 px green, three lines on a phone; "not counting: the per-device table is no…" another. A tile's name may run to three lines.
- **Expected:** 104 px at a desk and 120 on a phone everywhere; a name two lines at most; a sentence is said in the card's words, not in a tile.
- **To see it:** `node r5-static.js` (lines "UX-23").
- **Smallest fix:** `block-size` on the tile; the builder's own need 4 (a wrapper to clamp the name) and need 7 in `b1-ux.md`.
- **Checks when fixed:** one height on all 8 pages; `sentences: 0`.

### UX-46 · Low · Three pages have no frame at all; two keep the title in a card; a quiet connection takes a full row among half-width graphs (rest of UX-24)
- **Kind:** gap
- **Where:** `html::bare_page_start` (live graphs, backup upload, DD-WRT import); `server/src/backups.rs`, `server/src/dropin.rs`; `main:has(> .card svg.graph) > :not(:has(svg.graph)) { grid-column: 1 / -1 }`.
- **Picture:** `shots/pages/graphs-d1280-light-top.png`, `shots/pages/backups-d1728-dark-top.png`, `shots/graphs/graphs-drawn-d1280-dark.png`
- **Seen:** none of the three has the bar, the tab bar or the menu (0 blurred layers; the way out is a text link at the end). Backup upload and import keep the h1 inside the card, 18 px from the top of the window, with about 700 px of air under it at 1728; the file field is the browser's own "Choose File / No file chosen". Read from the rule, and drawn with made-up readings because the simulated machine's counters never move: graph cards go two to a row (533 px at 1280), but a connection with no traffic takes a whole row for a 132 px "no traffic yet": one busy connection of eight makes a ragged page.
- **Expected:** the frame on all three; the title on the air; one grid for every connection's card.
- **To see it:** `node r5-static2.js` (lines "UX-24"); `node r5-graphs.js`.
- **Smallest fix:** the builder's own need 5 in `b1-ux.md`; `page_start` in place of `bare_page_start`; drop the full-row rule for cards that hold `.chart`.
- **Checks when fixed:** `topBar: true`, `h1InCard: false` on the three; every `.card:has(.chart)` one width.

### UX-47 · Low · A plan's "What changes" puts the new value 579 px from the name; code wells cut long lines with no sign (rest of UX-16)
- **Kind:** gap
- **Where:** `table.diff`; `pre` in a plan's step.
- **Picture:** `shots/pages/plan-d1280-light-full.png`
- **Seen:** names-and-values tables: 268 px, as asked. `table.diff` at 1280 and 1728: the name at 395, the old value at 825, the new at 974: 579 px. A well's long line ends at its edge mid-word, and nothing says it scrolls.
- **Expected:** "off" and "on" within 280 px of the name; a well that scrolls fades its cut side (24 px, as the chip row does).
- **To see it:** `node r5-static.js` (lines "UX-16", `plan`).
- **Smallest fix:** `table.diff { grid-template-columns: minmax(0, 22rem) 8rem 8rem }`; the chip row's mask on `pre`.
- **Checks when fixed:** `dist` at most 280 for the plan.

### UX-48 · Low · The calm preferences on the new layers: sheets cut in one frame; a sheet stays 86 % under reduced transparency; bars stay 58 % under forced colours
- **Kind:** gap
- **Where:** the reduced-motion block (every duration `1e-05s`); `--sheet-alpha`; the forced-colours block (borders only).
- **Picture:** `shots/rest/reduced-transparency-p390-sheet.png`, `shots/rest/forced-colors-d1280-scrolled.png`
- **Seen:** reduced motion: the sheets and their scrim appear and go in one frame (opacity 0 → 100 between two frames), though the page change keeps a 120 ms cross-fade. Reduced transparency: bar, rail and tab bar are solid; both sheets stay `rgba(255,255,255,.86)` with no blur, so 14 % of the page shows through them sharp. Forced colours: the bar and the rail keep `blur(28px)` and a 58 % fill.
- **Expected:** under reduced motion a sheet fades in 120 ms (nothing travels); under reduced transparency and forced colours every floating layer is solid (`--sheet-alpha: 1`, no filter, `Canvas`).
- **To see it:** `node r5-motion.js` (lines "REDUCED prefs…"); `node r5-rest.js` (lines "PREF").
- **Smallest fix:** three declarations in the three blocks.
- **Checks when fixed:** "REDUCED prefs-desk OPEN": 3 or more frames between; "PREF reduced-transparency": the sheet's fill without alpha.

### UX-49 · Low · The phone's top bar: "Log out" is its largest thing on every screen
- **Kind:** gap (taste)
- **Where:** `header.top .account` below 720 px.
- **Picture:** `shots/screens/wifi-p390-light-s02-y700.png`
- **Seen:** at rest the phone's bar is 85 px in two rows (a 32 px row of badges that scrolls away, then 53 px). In it "Log out" is a white capsule of about 88 × 44 px, the largest and brightest thing, beside a 44 px sliders button; the page's title has 178 px.
- **Expected:** the newest iOS keeps one or two glass buttons in a bar and puts the rest behind them: "Log out" is the last row of the Layout and theme sheet, in the destructive tint; the title gets 260 px or more at 390.
- **To see it:** `node r5-title.js` (the title's box at 390).
- **Smallest fix:** move the log-out form into `form.prefs` below 720 px.
- **Checks when fixed:** one button in the phone's bar; the title's box at least 260 px wide at 390.

### UX-50 · Low · Frosted, not liquid: nothing in the glass changes shape
- **Kind:** gap (the owner's word was "liquid")
- **Where:** `--bar-filter: blur(var(--bar-blur)) saturate(var(--bar-saturate))` (`style.css:62`); `nav.tools`; the sheets' `@starting-style`.
- **Picture:** `shots/screens/wifi-p390-light-s02-y700.png`, `shots/states/menu-sheet-p-light.png`
- **Seen:** what is here is frosted glass done cleanly: a tint, a 28 px blur, more colour, a 1 px rim, a sheen. What makes Apple's newest glass read as liquid is that it moves like a drop: the tab bar thins as content scrolls and comes back at the top; a sheet grows out of the button that opened it; the lens stretches as it slides. Here the tab bar is 64 px at every scroll offset; a sheet fades in over 115 ms while it rises 24 px; the lens slides at one width for 405 ms.
- **Expected** (CSS alone, as the bar's title already does it): the tab bar goes from 64 px to 48 px with signs only between scroll 80 and 160 (`animation-timeline: scroll(root)`) and back at the top; a sheet starts at `scale: .6` from its button's corner with the bouncy spring (Chromium and WebKit both run it); the lens is 8 % wider at the middle of its slide. Bending light at the rim needs a filter only Chromium draws: leave it.
- **To see it:** `node r5-static2.js` (lines "UX-15": the bar's box); `node r5-motion.js` (lines "prefs-phone OPEN", "menu-phone OPEN").
- **Smallest fix:** one scroll-driven keyframe on `nav.tools`; `scale` in the two `@starting-style` rules.
- **Checks when fixed:** the tab bar is 48 px tall at scroll 400 and 64 at 0; a sheet's first frame has scale .7 or less.

---

## The list to 9.5

The shortest list: **the three Highs and the ten Mediums, UX-26 to UX-38**, and with UX-27 the
known item 11 (wide tables on a phone: Devices is 1,033 px in 360) and with UX-31 the builder's
P-1 (a short name for the fourth tool). In order of what a person meets first: UX-31 and UX-29
(a cut word in a bar on every screen), UX-30 (the rail under the bar), UX-27 (the table), UX-26
(Keep), UX-28 (motion on the phone itself), then UX-32 to UX-38. With those closed only the
twelve Lows are left, which is what 9.5 means; UX-50 is the one of them that decides whether the
owner's word "liquid" is met.

## What no ticket covers and still keeps the look under 9.5

- **Words that other lanes own.** Grey first paragraphs, sentences in tiles, column heads that
  say a thing twice ("what / check", "found / status"), chips with one name twice: the ux lane
  cannot change them (the builder's needs 2 to 7 in `b1-ux.md`). Until the jobs' lanes take
  them, UX-42 to UX-46 stay open however good the stylesheet is.
- **The first screen of a real router.** Here every page starts with a test banner and a
  seven-line note about the simulated machine (288 px on a phone). What a real first screen
  holds was not seen.
- **Glass in Safari.** Not seen (below).

## Could not test

- **Glass in Safari's engine.** The headless WebKit 26.0 on this Mac draws no backdrop blur in
  its pictures (a lab page with one blurred bar shows sharp text: `shots/other/webkit-blurlab.png`),
  so blur, tint over real content and their contrast in Safari were not seen. What it supports,
  how it lays the pages out and what moves were.
- **Firefox.** A headless Firefox 148.0.2 and a driver that matches it are on this Mac; it does
  not start inside the sandbox the departments run in (`sandbox_extension_issue_file_to_process …
  Operation not permitted`). Not forced.
- **A real phone.** Touch, the keyboard over a sheet, safe-area insets, the system's own select
  list, the frame rate of two blurred bars on a phone's GPU.
- **Live graphs with real traffic.** The simulated machine's counters never move, so the server
  never draws a line. `shots/graphs/` holds the server's own markup filled by hand in the browser
  with made-up readings, for the look only.
- **Machines with no GPU.** SwiftShader and the headless software compositor stand in for them;
  this Mac was under load (40 to 67), so the frame figures are rough.
- **The login page and the one-time pages** (they need a server without `--dev`; one port, and
  the time went to the Keep pages). **An agent's waiting plan** (no agent was driven). **The keep
  window running out while a page is open** (`/keep.js` reloads at 0: read, not watched).

## Only the board can show

- Real traffic in the live graphs, and a table of two real radios.
- A Keep window when the change cuts the reader's own Wi-Fi: does the page come back in time to
  press Keep, and does the banner then still say how long is left.
- The first run without the two test banners: how high the first card really starts.
- The frame rate of these pages on the phone that opens them from the board.

## Known (not filed again)

- known: 11 (`swarm-ux.md`), wide tables on a phone. New: Devices is 1,033 px in 360 and "How
  fast wickd answers" 883 px; the desk half of it is now UX-27.
- known: 12, live graphs have no top bar and no time axis. New: nor a tab bar or a menu; see
  UX-43 and UX-46.
- known: P-1 (`b1-ux.md`), a short name for "How a change happens". UX-31 waits for it.
- known: UI-13, chips with one name twice. New: after the 22-character cut, Devices shows two
  chips that both read "Devices (1 connected no…".
- known: round-1 note 16, column heads that say a thing twice: still so ("what / check", "found /
  status", "says / finding" on Status).
- known: sticky column names (queued): every `thead th` is still `position: static`.
- known: the builder's needs 2 to 7 in `b1-ux.md` (swatches, tiles for the history's figures, the
  tile name's wrapper, the two frameless titles, the jobs' first lines). UX-42 to UX-46 are the
  same things seen from the page.
