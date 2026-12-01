# Round 2 fixes: UI and support for old UIs

Fixer: `ui`, branch `dev/fix-4`, worktree `wick-router-f4`, started from `7d10f4e`.
Findings: `docs/judging/round2-ui.md` (UI-01 to UI-17, less UI-09 and UI-15),
`round2-docs-process.md` DP-02 and DP-06, `round2-blackbox.md` BB2-04.
Function-and-structure pass only; the visual design pass comes later.

Counts: **12 fixed, 6 partly fixed, 0 not fixed.**

## 1. Findings

| ID | Status | Where | Tests |
|---|---|---|---|
| UI-01 (High) jobs in no menu | **Fixed.** A layout item's `also` entries are now parts; an item with parts is a *place*, drawn as one page with every part in order (`/old/<layout>/<n>`), each part linking to its job's whole page. The status page lists every job (parts included) whatever the layout. `layout::check` now requires every job to be reachable through a drawn item (`Layout::reachable`), and the judge's 4th layout (20 jobs in one item's `also`) now draws all 20. | `packages/router/src/layout.rs:242` (`reachable`), `:284` (`check`); `server/src/pages.rs:910` (`place_page`), `:357` (`every_page`); `server/src/html.rs:769` (`menu`) | `pages::tests::every_job_is_reachable_from_the_drawn_menus_of_every_layout` (walks the drawn menus and place pages of every layout), `layout::tests::every_built_in_layout_reaches_every_job`, `a_job_held_by_an_old_page_is_reached_through_that_page` |
| UI-02 (High) old places land on the wrong job | **Fixed.** DD-WRT Setup › Basic Setup = WAN Connection Type (uplink), Router Name, Router IP (home network), DHCP Server (address pool), Static DNS (name lookup), Block ads using DNS, Time Settings, in DD-WRT's order, each with only the fields DD-WRT showed. LuCI Network › Interfaces = lan, wan (uplink), wan6, lan DHCP server, zones; Network › DHCP and DNS = name lookup first, then static leases and the DHCP range; Status › Overview = system, uplink, leases and stations, wireless, as state. Tunnels, Networking, Wireless Basic Settings, Services, WAN Access, Management, Keep Alive, Status › WAN/LAN/Wireless and the LuCI Routing, Firewall, MultiWAN and Watchcat items list their parts. DD-WRT Administration › Commands opens the ping tools; LuCI Realtime Graphs › Connections (conntrack) is honestly not planned instead of the Usage clash. | `packages/router/layouts/tabs.json`, `sidebar.json` | `pages::tests::dd_wrts_basic_setup_holds_the_uplink_router_address_dhcp_dns_and_time`, `luci_status_overview_shows_each_jobs_state_not_a_form`, `layout::tests::every_section_a_layout_links_to_is_an_anchor_its_job_page_draws` (now over every part) |
| UI-03 (Medium) guide lists break | **Fixed** (with DP-02). | `server/src/html.rs:381` (`markdown`), `:485` (`Lists`) | `html::tests::no_list_item_in_any_chapter_is_cut` (every chapter the app shows, over 500 items), `a_list_item_written_over_two_lines_stays_one_item`, `numbered_steps_keep_counting_in_one_list`, `a_numbered_list_that_starts_later_says_where`, `a_list_inside_an_item_stays_inside_it`, `a_paragraph_after_a_blank_line_ends_the_list` |
| UI-04 (Medium) silent undo | **Fixed.** The next page the owner opens says once "Your change to Wireless network was undone at 05:12:48Z. Why: nobody pressed Keep within 45 seconds" with "Try again on Wireless network". Found from the journal (newest `undo, because` the owner did not ask for, its plan's `apply <job>` line); a cookie remembers this browser was told; older than 24 h is not shown. Seen live on 8234. | `server/src/pages.rs:254` (`last_undo_by_itself`), `:141` (`draw`); `core/src/screen.rs:141` (`undone_banner`) | `pages::tests::an_undo_by_the_timer_is_found_in_the_journal_and_the_owners_own_undo_is_not`, `screen::tests::an_undo_nobody_asked_for_is_told_with_which_change_when_and_why` |
| UI-05 (Medium) no old → new | **Fixed.** A ready plan page starts with **What changes**: each setting with its value now and after Apply (choices in words, lists as lines taken out and added), then each written file's lines taken out (`-`) and added (`+`), at most 60 shown. Secrets: the command's secrets are hidden on both sides, and an old line whose setting (`wpa_passphrase=`) is hidden in the new file is hidden too, with "(new)" when it changed. Channel 149 → 36 shows `- channel=149`, `+ channel=36`. | `core/src/screen.rs:237` (`changed_fields`), `:288` (`file_changes`), `:366` (`changes_card`); `server/src/pages.rs:639` (`plan_page`), `:682` (`fields_after`) | `pages::tests::a_plan_says_what_changes_from_what`, `screen::tests::a_changed_setting_shows_its_old_and_new_value_and_a_choice_its_words`, `a_file_change_lists_lines_taken_out_and_added`, `an_old_password_never_shows_in_a_file_change`, `the_changes_card_cuts_a_long_list_and_counts_the_rest` |
| UI-06 (Medium) typed input lost | **Fixed.** A form with problems comes back as the job's page with what was typed (never a secret), each problem under its field (`aria-describedby`, `aria-invalid`), a summary card on top with the field's label (not its key) and an "Open Address pool" link for any page a problem names. | `server/src/pages.rs:598` (`as_typed`), `:634` (`named_pages`); `server/src/html.rs:226` (`field`) | `pages::tests::after_a_problem_the_form_keeps_what_was_typed_with_the_problem_under_its_field`, `a_problem_that_names_another_page_links_to_it` |
| UI-07 (Medium) line languages, no device actions | **Partly fixed.** Devices: each row has **Pause** (Access rules, `<name> <MAC> always` written in) and **Fixed address** (Address pool, `<MAC> <address> <name>`); nothing changes until the owner checks the plan there. Lists: a job can call `Field::rows(&[...])` and its list is drawn as rows, one input per word, a remove box per row, three blank rows to add, plain lines one click away; the server joins rows into lines, so jobs and agents still use lines. **Not yet visible on doors, fixed addresses, access rules or the timetable:** those fields are in other jobs (exact calls in §4). | `packages/router/src/jobs/devices/mod.rs:255` (`actions`), `:269` (`suggested_name`); `core/src/action.rs:42` (`Suggest`); `server/src/pages.rs:429` (`suggested`), `:553` (`rows_to_lines`); `server/src/html.rs:335` (`rows_editor`); `core/src/field.rs:135` (`rows`) | `devices::tests::each_device_offers_pause_and_a_fixed_address_with_its_line_written_in`, `a_device_with_no_usable_name_is_named_after_its_hardware_address`, `pages::tests::a_device_line_suggested_by_another_page_is_added_to_the_form`, `rows_are_joined_back_into_lines_and_a_removed_row_is_left_out`, `lines_typed_in_the_plain_box_win_over_unchanged_rows`, `html::tests::a_list_with_named_words_is_drawn_as_rows_with_blank_rows_to_add` |
| UI-08 (Medium) first page not a status page | **Fixed.** `/` is **Status**: what waits for the owner; the "now" card of each of the layout's `home` jobs (default uplink, wireless network, devices, home network, health checks, gatekeeper); every page by section (no "built" badge); the journal newest first without hashes. | `server/src/pages.rs:312` (`overview`); `core/src/screen.rs:182` (`overview_screen`); `core/src/node.rs:249` (`first_card`) | `screen::tests::the_first_page_shows_state_what_waits_and_every_page`, `node::tests::the_first_card_is_the_jobs_now_card` |
| UI-10 (Medium) LuCI menu long, not-here by colour | **Fixed.** Menus draw only items that lead to a job; every not-planned item is on one list per layout, "Not in wick-router (n)", last in the menu, with reasons and links to pages a reason names. A LuCI sub-page ("Adblock › Overview") is folded under its parent until the parent or a sibling is open. The status shows no item by colour alone (the items are not drawn). Skip link added (UI-13). Sidebar on a phone: closed sections, the open one only. | `server/src/html.rs:769` (`menu`), `:839` (`folded`), `:868` (`not_here_link`); `server/src/pages.rs:809` (`old_list`) | `pages::tests::every_job_is_reachable_from_the_drawn_menus_of_every_layout` |
| UI-11 (Medium) layouts are menu data only | **Partly fixed.** Decided how far layouts go (§2, D-UI-1) and built it: parts with the old page's words, the section and which fields it showed (`fields`), settings or state per place (`shows`), the first page's jobs (`home`), old names for fields (`words`). A 4th layout still loads from `<settings>/layouts/` without Rust (checked live with a 20-part "kids" layout). `layout::with_extra` skips a bad file with a warning instead of stopping. **Open:** `server/src/main.rs` must call `with_extra` (§4); frames stay a closed list and themes stay Rust tokens (decided, D-UI-1). | `packages/router/src/layout.rs:329` (`with_extra`), `:145` (`Part`), `:187` (`Shows`) | `layout::tests::a_bad_layout_file_is_skipped_with_a_warning_and_a_good_one_is_added`, `a_word_or_a_home_job_for_an_unknown_job_is_refused`, `a_not_planned_item_cannot_hold_jobs`, `every_word_and_field_a_built_in_layout_names_is_a_real_field` |
| UI-12 (Low) keep banner | **Fixed.** "Keep the change to Wireless network? 84 s left" with "Open Wireless network", no heading (so nothing comes before the h1); banners sit in `<aside aria-label="Waiting for you">` with no live region, so the per-second countdown is not read out. `keep.js` follows the new text. | `core/src/screen.rs:126` (`keep_banner`); `server/src/html.rs:676` (`page`), `:971` (`KEEP_SCRIPT`) | `screen::tests::the_keep_banner_names_the_change_and_comes_without_a_heading` |
| UI-13 (Low) accessibility | **Partly fixed.** Control outlines from a new `control` token (light 4.3–4.8:1, dark 3.6–4.1:1, tested ≥3:1); skip link; header nav `aria-label="Tools"`; examples, units, defaults and problems tied with `aria-describedby`; login and re-authentication problems tied to the password field, login's with `role="alert"`; `aria-current="page"` on exactly one item (menu links carry `?at=`); `<title>` is the page's h1 (job title, "Plan: Wireless network"); first table cell `<th scope="row">`; no "More in the guide" on a page without a guide; re-authentication asks `current-password` with no placeholder. **Open:** Admin access's "Current password" field is in another job (§4). | `core/src/theme.rs:34`, `:65`; `server/src/html.rs:226`, `:676`, `:715`, `:769`; `server/src/pages.rs:770` (`confirm_page`), `:1018` (`login_form`) | `theme::tests::every_control_outline_stands_out_from_the_page_and_the_card`, `every_text_colour_reads_on_the_page_and_on_a_card`, `layout::tests::a_page_belongs_to_the_menu_item_the_visitor_came_from` |
| UI-14 (Low) detours | **Partly fixed.** Done, Not done and plan results link back to the job's page; "Use" returns to the page it was on (an old item's page goes to Status) and the choice lasts a year (`Max-Age`); not-planned pages link the page their reason names and no longer cite a repository file; a not-planned item's page keeps its section open and marks "Not in wick-router" current; DD-WRT Commands opens Diagnostics. **Open (other jobs):** the time zone is free text, restart is a checkbox in a settings form, a ping is a saved setting that runs on every view (§4). | `server/src/pages.rs:742` (`act`'s back link), `:1116` (`back_to`), `:852` (`old_item`) | `pages::tests::the_layout_picker_goes_back_only_to_a_plain_path_here` |
| UI-16 (Low) words | **Partly fixed.** Simple menu labels are the job titles with the plain hint ("Uplink (the internet connection)"); Devices says "Devices (1 connected now, 2 more with an address still lent)"; the status page's journal is newest first without hashes; observe mode says "nothing on the machine is changed". **Open:** glossary one-liners (software, backup) and the System page's journal lists are others' (§3, §4). | `packages/router/layouts/simple.json`; `packages/router/src/jobs/devices/mod.rs:183`; `server/src/html.rs:715` | `devices::tests::the_heading_counts_only_devices_connected_now` |
| UI-17 (Low) old field names hidden | **Fixed.** In the tabs and sidebar layouts each field shows, beside its plain label, the old product's name ("DD-WRT: WAN Connection Type", "OpenWrt: DNS forwardings", "DD-WRT: SPI Firewall"; 42 DD-WRT and 56 LuCI names in the layouts' `words`) or, when there is none, its expert term. Parameters show only an old name (their expert line is already under the input). | `server/src/pages.rs:227` (`with_old_words`); `packages/router/layouts/*.json` (`words`) | `layout::tests::every_word_and_field_a_built_in_layout_names_is_a_real_field` |
| DP-02 (Medium) guide cuts items | **Fixed** (same change as UI-03). | `server/src/html.rs:381` | as UI-03 |
| DP-06 (Low) intro, glossary, parity not in app | **Fixed.** `/guide` (how to read, and where everything is) and `/guide/glossary` are built in and linked from the header ("Guide"); the old-UI parity list in the app is each layout's "Not in wick-router" list (`/old/<layout>`), linked from the guide (D-UI-9). | `server/src/pages.rs:60` (`GUIDE_PAGES`), `:974` (`guide`) | `pages::tests::the_guide_pages_are_built_in`, `html::tests::no_list_item_in_any_chapter_is_cut` |
| BB2-04 (evidence) empty plans on the simulated machine | **Partly fixed.** `Simulated::showcase()` = the recorded board plus synthetic state, each piece saying so: ping, tracepath and `resolvectl query` answer for any place (TEST-NET-1 answer), and a fixed address for the printer. Diagnostics then shows the command and its result from outside; a door to the printer gets past "not a fixed address" to the honest refusal (the home network is in NetworkManager's shared mode, whose own table turns new connections away, on the real board too; the DNAT rule itself is drawn in door forwarding's own tests on a board out of shared mode). `Simulated::new()` stays exact for tests. **Open:** `main.rs` must use `showcase()` for `--machine simulated` (§4). | `packages/router/src/simulated.rs:196` (`showcase`), `:243` (`tool_answer`) | `simulated::tests::the_showcase_answers_a_ping_to_any_place_and_says_it_is_synthetic`, `on_the_showcase_diagnostics_shows_the_tools_answer`, `on_the_showcase_a_door_to_the_printer_reaches_the_shared_mode_check` |

Not mine: UI-09 (the jobs fixer; the renderer draws whatever the Way field becomes), UI-15 (unassigned).

## 2. Decisions to record

- **D-UI-1. How far a layout goes (UI-11).** A layout chooses: the menu (sections, items, order, labels in the old product's words); which jobs an old page held and in what order (`also` parts, each with the old words, the section, and the fields it showed first); whether a place shows the parts' settings or their state (`shows`); the first page's jobs (`home`); the old product's names for fields (`words`). A layout does not change what a job's page draws, how a change is checked or planned, the frame shapes (`tabs`, `sidebar`, `simple`: a renderer must know how to draw each), or the theme tokens. Why: the job owns its page, its checks and its guide headings (A23); a layout that could reorder or hide a job's own cards would make the guide and the page disagree. A bad owner file is skipped with a warning, never stops the admin pages. Code: `packages/router/src/layout.rs`.
- **D-UI-2. Places.** An old menu item that held several jobs is drawn as one page (`/old/<layout>/<n>`): each part under the old page's words, with its job's form (only the fields the layout lists, when it lists them) or its "now" card, and a link to the job's whole page. Each part's form makes its own plan; there is no plan across jobs. Why: old-UI users find things where they were; one plan per job keeps impact, keep and undo per job. Code: `server/src/pages.rs` `place_page`.
- **D-UI-3. Menus show what exists.** Items with no job are not drawn; each layout has one list, "Not in wick-router (n)", with every such item and its reason (`/old/<layout>`). A sub-page item ("A › B") folds under its parent item "A" until A or a sibling is open. Why: UI-10; DD-WRT hides items by build flag; LuCI shows sub-pages as tabs of the parent. Code: `server/src/html.rs` `menu`, `folded`.
- **D-UI-4. A job's page starts with its "now" card.** The status page and state places show each job's first card. Writing-a-job should say so (§4). Code: `core/src/node.rs` `first_card`.
- **D-UI-5. Suggestions across jobs.** A job's page may link to another job's page with one line suggested for one of its list settings (`Action::Suggest`, `GET /c/<job>?add=<key>&line=<line>`). The line is only written into the form; nothing is checked or planned until the owner sends it. Why: per-device actions (UI-07) without one job changing another job's settings (A23). Code: `core/src/action.rs`, `server/src/pages.rs` `suggested`.
- **D-UI-6. "What changes" on every ready plan page.** Settings old → new from the form before and after (a fresh copy of the job loaded with the plan's settings), and each written file's lines taken out and added against the file the page read, secrets hidden on both sides (by the command's secrets, and by setting name for old values). Why: UI-05, standard E-02. Code: `core/src/screen.rs` `changed_fields`, `file_changes`.
- **D-UI-7. Lists drawn as rows stay lines underneath.** A job opts in with `Field::rows(&[...])`; the server joins rows back into lines before the job sees them; the plain-lines box wins when changed. Why: jobs, settings files and agents keep one format; no JavaScript. Code: `server/src/pages.rs` `rows_to_lines`.
- **D-UI-8. The undo notice comes from the journal.** The lifecycle keeps no new state for it: the newest `undo, because …` line the owner did not ask for, with its plan's `apply <job>` line, shown once per browser (cookie) within 24 hours. Why: survives a restart (a crash undo at start is told too) and needs nothing new in the lifecycle. Code: `server/src/pages.rs` `last_undo_by_itself`.
- **D-UI-9. The parity list in the app is the layouts' lists.** `docs/parity.md` (146 KB) is not built in; each layout's "Not in wick-router" list is the in-app answer to "what does this product have that wick does not", with reasons. Why: binary size on the board (the glossary and the intro chapter, 28 KB, are built in).

## 3. Glossary rows

| Plain word | Expert term | Meaning |
|---|---|---|
| **place** | old page; DD-WRT/LuCI page that held several jobs | One old menu item drawn as one page with each job's part in the old page's order (`/old/<layout>/<n>`). |
| **part** | section of an old page | One job on a place, under the old page's words for it, with its form or its state. |
| **status page** | dashboard, overview | The first page: what waits for the owner, the "now" card of the layout's home jobs, every page, the journal. |
| **now card** | status card | The first card of a job's page: what the job is doing right now. |
| **what changes** | diff | The top of a plan page: each setting old → new, each written file's lines taken out and added, secrets hidden. |
| **suggested line** | prefill | A line another page writes into a job's form (Pause, Fixed address); nothing changes until the owner applies the plan. |
| **old name** | legacy label | The old product's name for a setting, shown beside the plain label in the DD-WRT and OpenWrt layouts. |
| **showcase board** | simulated machine with synthetic extras | The recorded board plus a fixed address and answers to the diagnostics tools, for showing every page's paths from outside. |

Also for the integrator (UI-16): the glossary's one-liners for **software** and **backup** differ from the pages' summaries; backup's mentions wiping, which is not built.

## 4. Needs from others

1. **`server/src/main.rs` `load_layouts` (UI-11):** read each `<settings>/layouts/*.json` into `(file name, text)` pairs and call `wick_router::layout::with_extra(layout::built_in(&known)?, &files, &known)`; keep the returned warnings, print each at start (`eprintln!`) and pass them to the System page or a frame banner, instead of `parse(...)?` stopping wickd on one bad file.
2. **`server/src/main.rs:209` (BB2-04):** `MachineKind::Simulated => Box::new(Simulated::showcase())`.
3. **Door forwarding, `packages/router/src/jobs/door_forwarding/nftables.rs` `see_fixed` / `looks`:** also read the address pool's current fixed-address file `/etc/wick/dnsmasq/dhcp-hosts.d/address-pool` (`address_pool/nm_shared.rs` `FIXED_FILE`). Today it reads only the old NetworkManager file and the dnsmasq way's per-home file, so a fixed address made on the Address pool page now is never seen and every door to it says "not a fixed address yet" (found while doing BB2-04).
4. **Rows for the most used lists (UI-07):** add after each `Field::new(...)`:
   - `door_forwarding/mod.rs:177` doors: `.rows(&["name", "tcp, udp or both", "outside door (or range)", "device address (:its door)"])`
   - `address_pool/mod.rs:201` fixed: `.rows(&["hardware address (MAC)", "address", "name (if you like)"])`
   - `access_rules/mod.rs:173` rules: `.rows(&["name", "hardware address (MAC)", "always, or days", "time span (21:00-07:00)"])`
   - `schedules/mod.rs:466` entries: `.rows(&["name", "days", "time (HH:MM or HH:MM-HH:MM)", "page (job)", "change (key=value/end value)"])`
   (The last word takes the rest of a line, so a timetable line with several changes still fits.)
5. **Admin access `admin_access/mod.rs:377` "current" (UI-13):** `.current_password()` so the browser offers the password in use and no "(unchanged)" placeholder.
6. **System `system/mod.rs:227` time_zone (UI-14):** a choice built from `timedatectl list-timezones` (recorded fixture exists) instead of free text; restart as its own button and plan, not a checkbox inside the settings form.
7. **Diagnostics (UI-14):** running a ping is saving a setting and it runs again on every view; a "Run now" that does not change saved settings would end the detour.
8. **System page journal (UI-16):** newest first, without the hash, like the status page (`system/mod.rs` `change_line` / `changes_card`).
9. **`server/src/mcp.rs` (UI-05 for agents):** an agent's propose reply could carry the same "What changes" (`wick_core::screen::changed_fields`, `file_changes`).
10. **`docs/parity.md` §2 and §3.1:** name the parts as `tabs.json` and `sidebar.json` now do; DD-WRT Administration › Commands → diagnostics › ping; LuCI Realtime Graphs › Connections → not planned (conntrack list); LuCI has 135 items (the duplicate "Network Shares" removed): 91 lead to a job (11 of them places), 44 not planned; DD-WRT 61: 40 lead to a job (13 places), 21 not planned.
11. **`docs/writing-a-job.md`:** a job's page starts with its "now" card (D-UI-4); a list setting may call `.rows(...)` (D-UI-7); a problem that names another page says "the <Title> page" (it becomes a link).
12. **`packages/router/src/applier.rs` journal phrasing:** `pages::last_undo_by_itself` reads `undo, because …` and `apply <job> (…)`; a test pins the shape. Whoever changes those phrases updates it.

## 5. Findability, walked again

On 8234 (`--machine simulated --dev`, apply mode), every layout, by script
(`scratchpad/fix-ui/findability.py`): clicks from the status page through the drawn menus only
(a tab, a sub-tab, opening a closed side-menu section, a menu item; scrolling within a page is
free, as the judge counted). Old-UI columns name the place an old-UI user looks first; the
script fetched that page and checked the control is on it. In every layout the status page's
"Every page" list also reaches any job in 1 click.

| # | Task | Tabs (DD-WRT) | First? | Sidebar (LuCI) | First? | Simple |
|---|---|---|---|---|---|---|
| 1 | Wi-Fi password | Wireless › Wireless Security (2) | yes | Network › Wireless (2) | yes | 1 |
| 2 | Channel / width | Wireless › Basic Settings (1) | yes | Network › Wireless (2) | yes | 1 |
| 3 | Connected devices | on the status page (0); Status › LAN (2) | yes | on the status page (0); Status › Overview (2), leases and stations | yes (was no) | 0 |
| 4 | Fixed address | Services › Services (1); or Pause / Fixed address on Devices | yes | Network › DHCP and DNS › Static Leases (2) | yes | 1 |
| 5 | Forward a port | NAT / QoS › Port Forwarding (1) | yes | Network › Firewall › Port Forwards (3: the sub-page folds under Firewall, as in LuCI) | yes | 1 |
| 6 | Block a site for a child at night | Access Restrictions › WAN Access (1): one device's sites not built; names for everyone and days/times are parts there | yes (place) | Network › Firewall › Traffic Rules (3), Time Restrictions part (was: in no menu) | yes | 1 |
| 7 | Pause a device | Access Restrictions › WAN Access (1); Pause on the status page's Devices card (1) | yes | Network › Firewall › Traffic Rules (3) (was: in no menu) | yes (was no) | 1 |
| 8 | WireGuard peer | Setup › Tunnels (2): blocked by the way switch (UI-09, not mine) | yes | Status › WireGuard (2): blocked | partly | 1 |
| 9 | DNS servers | Setup › Basic Setup (1), Static DNS part (was: in no menu, 3) | yes (was no) | Network › DHCP and DNS (2), first part (was: only add-ons) | yes (was no) | 1 |
| 10 | Turn on IPv6 | Setup › IPv6 (2) | yes | Network › Interfaces (2), wan6 part (was: in no menu) | yes (was partly) | 1 |
| 11 | Prioritise calls | NAT / QoS › QoS (2) | yes | Network › SQM QoS (2) | yes | 1 |
| 12 | Second uplink | Setup › Tunnels › Failover Member part (2) (was: in no menu) | n/a | Network › MultiWAN Manager (2) | yes | 1 |
| 13 | Uplink in use | on the status page (0); Status › WAN (2) | yes | on the status page (0); Status › Overview (2) | yes | 0 |
| 14 | Service health | on the status page (0); Administration › Keep Alive, Connection Watchdog part (2) (was: in no menu) | yes (was no) | on the status page (0); Services › Watchcat (2) | yes | 0 |
| 15 | Traffic per device | Status › Bandwidth (2) | yes | Status › Realtime Graphs › Rate (2) | yes | 1 |
| 16 | Admin password | Administration › Management (1) | yes | System › Administration › Router Password (2) | yes | 1 |
| 17 | Agent token | Administration › Management (1) | n/a | System › Administration › Router Password (2) | n/a | 1 |
| 18 | Back up | Administration › Backup (2): no download (UI-15, not mine) | yes | System › Backup / Flash Firmware (2) | yes | 1 |
| 19 | Restore | Administration › Backup (2): no upload | yes (place) | same (2) | yes (place) | 1 |
| 20 | Update software | Administration › Firmware Upgrade (2) | yes (place) | System › Attended Sysupgrade (2) | partly | 1 |
| 21 | Time zone | Setup › Basic Setup, Time Settings part (1) | yes (was no) | System › System (2) | yes | 1 |
| 22 | Wi-Fi off at night | Wireless › Basic Settings, Radio Time Restrictions part (1) | yes (was no) | Services › wifischedule (2) | yes (add-on) | 1 |
| 23 | Run a ping | Administration › Commands (2) (was: "not planned", no link) | yes (was no) | Network › Diagnostics (2) | yes | 1 |
| 24 | Read the logs | Status › Syslog (2) | yes | Status › System Log (2) | yes | 1 |
| 25 | Undo the last change | "Undo now" in the banner on every page (0); after a timer undo, the next page says which change and why | n/a | same | n/a | same |

Summary: every task is in the menu in every layout, and every task starts where a DD-WRT or LuCI
user looks first except the ones the old product itself does not have (8 partly, 12 and 17 n/a).
Shortest paths: tabs 0 to 2 clicks, sidebar 0 to 3 (3 only where LuCI itself nests a tab under a
page), simple 0 or 1. Still not completable whatever the layout: one device's sites (6, not
built), WireGuard and DNS over TLS (way switch, UI-09), backup download and file restore (UI-15).

Also checked live: a 4th layout `kids.json` in `<settings>/layouts/` (three items, 24 jobs in one
item's `also`, a not-planned "Fax machine") loaded without Rust; its place page drew 25 parts and
linked all 27 jobs; its status page linked all 27. Every page answered 200; unknown plan, menu
item and guide page answer 404.

## 6. Gates and sizes

| Gate | Result |
|---|---|
| `cargo fmt --all --check` | pass |
| `cargo clippy --workspace --all-targets -- -D warnings` | pass |
| `cargo test --workspace` | pass: core 82, router 722, server 127 (931; was 908 at `7d10f4e`) |
| `cargo build --release -p wickd --target aarch64-unknown-linux-musl` | pass |

- musl binary: **4,572,368 → 4,760,584 bytes** (+188,216: the glossary and the intro chapter
  built in, about 28 KB, plus the new renderer and pages code).
- Idle RSS: about 8.5 MB (host release build, `--machine simulated`, after five pages).
- New crates: none.
- The server on 8234 was stopped; only processes this fixer started were stopped, by PID.
