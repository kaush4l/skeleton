# Swarm: look (DD-WRT and LuCI look parity skins)

Member `look`, branch `dev/swarm-look`, worktree `wick-router-s7`, from `aaf6faf`.
Brief: A145 ("With UI being loosely coupled and flexible, we can achieve 100% look parity
as closely as we can get"): the Tabs layout looks like DD-WRT's classic pages, the Side
menu layout like LuCI's default theme, the Simple layout keeps wick's own look. CSS only,
written from scratch, nothing copied, no logos, no product names in the chrome, every page
works without JavaScript.

## 1. What was built

A layout is now an order plus a skin. The skin is named in the layout's JSON and drawn by
the server; two exist.

| Piece | What | Where |
|---|---|---|
| `skin` in a layout | `"skin": "blue-tabs"` (tabs.json), `"skin": "dark-bar"` (sidebar.json); simple.json names none. `layout::SKINS` lists the names; `check` refuses any other. | `packages/router/src/layout.rs` (`SKINS`, `Layout::skin`, `check`); one added line in each of `tabs.json`, `sidebar.json` |
| Skins | `Skin::of(layout)`, its class (`skin-blue-tabs`), its stylesheet served at `/skins/<name>.css` after `/style.css`, and what each skin needs drawn. | `server/src/look.rs` (new) |
| `blue-tabs.css` | Black page around a 1000px column; header band with wick's name left and the info box right (wick's own tools on a quiet line above); grey tabs on black, the open one blue (#30519c); a blue band of lighter sub-tabs (#496fc7), the open one sunk; a grey title bar (#cecece) for the page title; each card a box with a thin grey edge and its opening heading on the edge as a blue legend; labels left (210px), controls right, square thin-edged controls; a grey button bar edge to edge under each form with a blue button; grey table heads, dotted row lines; the help column (blue head, entries split by dotted lines). Dark variant (dark content, light blue legends). Phone: one column, help under the page. | `server/src/skins/blue-tabs.css` (new) |
| `dark-bar.css` | A sticky dark bar (gradient #333 to #222) with the router's name as the brand (20px, weight 200), the menu in the bar (each section a name with a caret that opens its list below the bar: click, and hover where `::details-content` is supported), the state badges as small capital labels at the right, wick's tools on a slim second line; a centred 1180px white page; 24px/18px bold headings; label right-aligned in a 180px column, 20px gap, 30px-high 210px controls with a blue focus glow; a page's own section links as a row of tabs; tables with a light title row and a line over each row; buttons light and neutral, coloured by what they do (apply and approve blue, keep green, undo and decline red); a light button bar (#f5f5f5) with the button at the right; yellow note banners. The dark variant uses the dark palette measured from the theme's source. Phone: the bar wraps, lists open in place, labels over controls. | `server/src/skins/dark-bar.css` (new) |
| Glance (info box) | Router name, time (UTC), how long switched on, uplink address, read fresh for each skinned page: `/etc/hostname`, `/proc/uptime`, `ip -j -4 route`, `ip -j addr`, each read as the first active way that declared it (the machine refuses any other), the uplink being the default route's interface (the A7 rule). The server names no job (the CD3-11 test). `blue-tabs` shows all four lines; `dark-bar` shows only the name, as the brand. | `server/src/look.rs` (`glance`, `uplink_address`, `draw_glance`) |
| Help column | `blue-tabs` only: every basic setting on the page, its label and its help, beside the form, with the way to the guide; the "?" of those settings is hidden (advanced settings keep theirs). | `server/src/look.rs` (`help_column`) |
| Renderer hooks (additive) | `<html class="skin-…">` and the skin's `<link>`; the glance after the brand; for `dark-bar` the menu drawn inside the header and no section open by itself; the help column after the page; every form's button wrapped in `<div class="actions">` (the bar both skins draw). `Frame` gained `glance`. | `server/src/html.rs` (`page`, `header`, `menu`, `form`), `server/src/pages.rs` (`draw`, route) |
| Docs | README (what `skin` picks); GLOSSARY rows **skin**, **glance**, **help column**. | `README.md`, `GLOSSARY.md` |

Words in the chrome are wick's own ("Help", "Guide", "Router name", "Time", "Switched on
for", "Uplink address"); the menu labels were already the layouts' (docs/parity.md). No
help text, paragraph or description of either product is copied. Neither stylesheet has a
`url(` (no image, no font file) or another product's name; a test reads both.

## 2. Tests

| Test | Says |
|---|---|
| `look::tests::each_layout_picks_its_skin_and_simple_keeps_wicks_look` | tabs → blue-tabs, sidebar → dark-bar, simple → none |
| `look::tests::every_skin_a_layout_may_name_is_drawn_here_and_no_other` | the server's skins and `layout::SKINS` are the same list |
| `look::tests::no_skin_file_contains_another_products_name` | no "dd-wrt", "ddwrt", "openwrt", "luci", "brainslayer", "bootstrap", "linksys", and no `url(` |
| `look::tests::every_rule_of_a_skin_is_kept_to_its_own_pages` | every selector of both files starts with the skin's class, braces match |
| `look::tests::the_help_column_lists_the_basic_settings_in_order_escaped`, `a_page_without_settings_still_gets_a_help_column_that_says_so` | order, escaping, advanced left out, the guide link |
| `look::tests::the_uplink_address_is_the_one_on_the_default_routes_interface`, `the_glance_escapes_what_it_shows_and_says_unknown_for_what_it_could_not_read`, `uptime_reads_as_days_hours_and_minutes` | the glance |
| `handler_tests::each_layout_draws_its_skin_and_the_frame_pieces_it_needs` | the three layouts' pages over HTTP: class, link, glance (every line read on the simulated board), help column, button bar, menu in the bar with no section open, one menu each, simple untouched; `/skins/dark-bar.css` is `text/css`, an unknown skin is 404 |
| `layout::tests::the_tabs_and_side_menu_layouts_name_their_skins_and_simple_keeps_wicks_look`, `a_layout_asking_for_a_skin_nobody_drew_is_refused` | the layout field and its check |

## 3. References (public pages; images kept in the scratch folder only)

| Reference | What it shows | Used for |
|---|---|---|
| Wikimedia Commons `Ddwrtv24rc7.png`, https://upload.wikimedia.org/wikipedia/commons/f/fa/Ddwrtv24rc7.png | DD-WRT v24-sp2, Status › Router, the classic blue look, whole page | the palette (sampled pixel by pixel: #111 page, #333 tabs with #999 text, #30519c band and open tab, #496fc7 sub-tabs edged #6b8ad1, #cecece title bar edged #acacac, #d8d8d8 box edges, #d2d2d2 dotted help lines), sizes, the help column, the bottom bar |
| XDA Developers, "DD-WRT vs OpenWrt", https://static0.xdaimages.com/wordpress/wp-content/uploads/2023/05/dd-wrt-demo-screenshot.jpg | DD-WRT v3.0 r50176, Setup › Basic Setup, a later dark purple style, whole page | structure of a settings page (sections, legends, rows, help column, three-button bar) |
| dfarq.homeip.net, "Recommended DD-WRT settings": `.../2015/12/security-tab.png`, `network.png`, `wireless-security-1.png`, `schedule-reboot.png` under https://i0.wp.com/dfarq.homeip.net/wp-content/uploads/ | Security › Firewall fieldsets, Network Setup › Router IP, Wireless Security with its Save/Apply bar, Administration › Keep Alive | legends, row spacing, square controls, the grey bar with blue buttons |
| XDA Developers, same article, https://static0.xdaimages.com/wordpress/wp-content/uploads/2023/05/openwrt-settings-page-screenshot.jpg | LuCI 14.07 bootstrap, Status › Overview, whole page | the bar, brand, dropdown names, the indicator label, centred column, headings, line tables |
| OpenWrt forum, "How to configure firewall page in Luci", https://forum.openwrt.org/uploads/default/original/3X/3/3/33ee11050099fcdb2900893f4955b8a6980a3934.png | a current bootstrap Zones table | table title row, row lines, select size |
| LuCI source (Apache-2.0), read for measurements only: `themes/luci-theme-bootstrap/htdocs/luci-static/bootstrap/cascade.css` and `ucode/template/themes/bootstrap/header.ut` on github.com/openwrt/luci | the theme's numbers | 13px/18px type, 1180px column, bar gradient, brand size, menu and dropdown paddings, indicator labels, 180px titles with 20px gap, 30px/210px controls, button colours, the page-actions bar, table padding, the dark palette. Values were written into new CSS; no rule, selector or comment was copied |

Not reachable, and not bypassed: wiki.dd-wrt.com, the DD-WRT demo (forum.dd-wrt.com/demo),
deviwiki.com and the openwrt.org documentation all answer automated clients with a
bot-check wall. So for LuCI only the Status page has a whole-page reference; the other four
LuCI pairs are judged against the parts each reference shows and the theme's measurements.
No firmware was downloaded.

## 4. Judging: side-by-side pairs at 1280x900

Each pair: reference (left) and wick (right), composites in the scratch folder
(`swarm-look/pairs/*.png`). Scores 0–10. Wick pages: tabs `/old/tabs/54`, `/old/tabs/11`,
`/old/tabs/0`, `/c/gatekeeper?at=33`, `/old/tabs/46`; side menu `/old/sidebar/0`,
`/old/sidebar/106`, `/old/sidebar/109`, `/c/gatekeeper?at=113`, `/c/admin-access?at=30`.

| Layout | Page | Reference | Structure | Colour | Type | Spacing | Controls | Mean |
|---|---|---|---|---|---|---|---|---|
| Tabs | Status › Router | v24 Status › Router | 8 | 9 | 8 | 8 | 8 | **8.2** |
| Tabs | Wireless › Basic Settings | v24 chrome + Wireless Security | 8.5 | 9 | 8 | 8 | 7 | **8.1** |
| Tabs | Setup › Basic Setup (LAN/DHCP) | v3.0 Basic Setup + Network Setup | 9 | 9 | 8 | 8 | 7 | **8.2** |
| Tabs | Security › Firewall | Security › Firewall fieldsets | 7 | 9 | 8 | 8 | 7 | **7.8** |
| Tabs | Administration › Management | v24 chrome + Keep Alive | 8.5 | 9 | 8 | 8 | 8 | **8.3** |
| Side menu | Status › Overview | 14.07 Overview | 8 | 9 | 8.5 | 8.5 | 8 | **8.4** |
| Side menu | Network › Wireless | Overview + theme measurements | 7.5 | 9 | 8.5 | 8.5 | 8.5 | **8.4** |
| Side menu | Network › DHCP and DNS | Overview + theme measurements | 8.5 | 9 | 8.5 | 8.5 | 8 | **8.5** |
| Side menu | Network › Firewall | Zones table | 7.5 | 9 | 8.5 | 8.5 | 8 | **8.3** |
| Side menu | System › Administration | Overview + theme measurements | 7.5 | 9 | 8.5 | 8.5 | 8.5 | **8.4** |

Colour for Basic Setup is judged against the classic blue palette the owner asked for; against
the later purple dark style in that screenshot it would be 6.

Nine of ten pairs reach 8. What stops the rest, exactly:

- **Tabs › Security › Firewall (7.8), structure.** The old page is one form of fieldsets;
  wick's Firewall item opens the Gatekeeper job page, which draws the state cards (is it
  on, what listens) before the settings and is many times longer. That is the page's
  content and the layout's choice of page (tabs.json item 33 opens the job page, not a
  place page showing only the settings); I may only add lines to tabs.json, not change an
  item. A place page with `"shows"` set to the settings would close most of the gap
  (Needs, below).
- **Controls, DD-WRT pairs (7).** DD-WRT draws an on/off setting as an Enable/Disable pair
  of radio buttons and an IPv4 address as four boxes; wick draws a checkbox and one text
  box. A skin cannot change a control with CSS; drawing a toggle as an On/Off pair is a
  renderer change in the design system's field code (Needs, below).
- **Structure, all pairs (about 1 point).** Wick's own tools (Status, Guide, How a change
  happens, the layout and theme picker, Log out) have no place in either old header, so
  each skin gives them a quiet line (above the band in blue-tabs, under the bar in
  dark-bar); and wick's tables carry a title row ("what / expert term / now") where the old
  status tables have none.
- **Side menu Wireless and Administration (7.5 structure).** LuCI's Wireless page is a list
  of radios and networks with an Edit dialog, and its Administration page one password
  form; wick shows the settings inline and its own login cards first. Content, not look.

Also checked: 390x844 (phone) for both skins on Basic Setup, DHCP and DNS, Firewall and
Admin access: no sideways scroll, tabs and menu wrap, labels over controls, the help
column under the page. Dark mode (the theme picker and the system setting, seen in the
browser pane at 1280x900): blue-tabs turns the content dark with light-blue legends;
dark-bar uses the measured dark palette; both stay readable. The dark-bar menu opens by
click without JavaScript (and by hover in Chrome 131+), no section starts open, and the
open section's name is marked in the bar. A plan page, the status page, the guide and the
"Not in wick-router" list were also drawn in both skins; one heading-as-legend bug (a
heading after a description) and a stretched badge were found that way and fixed.

## 5. Decisions to propose (for docs/architecture.md; not edited)

- **A146 (proposed): a layout names its skin.** `"skin"` in a layout file picks one of
  `layout::SKINS`; the server draws it; `check` refuses others; none means wick's look.
  Skins live in `server/src/skins/`, every rule starts with the skin's class.
- **A147 (proposed): the glance reads by declaration, not by job.** The frame's readings
  are made as whichever active way declared each read, so the server keeps no job ids.
  Cost: two small file reads and two `ip -j` answers per skinned page (through the helper
  on the board), never a job's look.

## 6. Needs from others

- **UX builder (design system).** (1) Keep `div.actions` around a form's button (added
  here) and `class="glance"` / `help-column` free of design-system rules, or tell me the
  names you prefer; both skins key on them. (2) Optional: a way for a skin to ask the
  field renderer for an on/off toggle as two radios ("On" / "Off"), which would lift the
  DD-WRT controls scores; I did not change field drawing. (3) If you change `header.top`'s
  children order, the skins place them by grid area and need a look.
- **Layouts (lead).** Tabs › Security › Firewall as a place page showing only the
  Gatekeeper's settings sections, the way DD-WRT's page does.
- **Lead.** A146 and A147 above; the brand "wick-router" stays in the blue-tabs header as
  wick's own name (no other product's name or logo is drawn); dark-bar shows the router's
  name in its place.

## 7. Gates and size

`scripts/check.sh` passes (rustc 1.100.0; fmt; clippy `-D warnings`; every test; board
build). Supply chain not checked here: cargo-deny and cargo-audit are not installed (no
installs in the swarm). Board binary (aarch64 musl, release): before **6,949,808** bytes,
after **7,000,824** bytes (+51,016: the two stylesheets, about 38 KB, `look.rs` and the glossary rows), budget
8,000,000.
