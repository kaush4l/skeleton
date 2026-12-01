# Round 3 fixes: UI and support for old UIs

Fixer: `ui`, branch `dev/fix3-4`, worktree `wick-router-r4`, started from `c9f4f3d`.
Findings: `docs/judging/round3-ui.md` UI3-03 to UI3-13, `round3-code-docs.md` CD3-04.
Function, structure, findability, safety and accessibility only; the visual design pass
comes later. Everything still works without JavaScript.

Counts: **10 fixed, 2 partly fixed, 0 not fixed.**

## 1. Findings

| ID | Status | Where | Tests |
|---|---|---|---|
| UI3-03 (Medium) rules saved while the gatekeeper is off | **Fixed** for every case the judge found (country block, kill switch, forward rule, logging: all the gatekeeper's own settings). From the machine fact (`boot::guard_on_machine`: is the gatekeeper's table loaded), a "does nothing yet" card says "Gatekeeper is not running on the machine, so the rules saved here do nothing until it runs", with "Turn Gatekeeper on": under the title of every plan for the guard that runs nothing, and at the top of the Gatekeeper page and its problems page (the link goes to its settings form). Rules of *other* jobs that need the table need a flag on their description (§4). | `core/src/screen.rs:205` (`does_nothing_yet`); `server/src/pages.rs:620` (`guard_not_running`), `:594` (job page), `:725` (problems page), `:877` (plan page) | `screen::tests::rules_saved_while_their_switch_is_off_say_they_do_nothing_yet`, `pages::tests::rules_saved_while_the_gatekeeper_is_not_running_say_they_do_nothing_yet`; seen live on 8294 (`POST /c/gatekeeper mark_rules="vpn home any - road 3 only wg0"`) |
| UI3-04 (Medium) place pages repeat ids | **Fixed.** The renderer keeps a `Pen` per page that remembers every id written; a repeated one is numbered (`f-address-2`, `section-status-2`), and the ids made from a field's id (`-note`, `-problem`, `-name`, `-lines`) are kept free with it, so each label, note and problem names its own field whatever a layout puts on one page (owner layouts too). One pen covers the banners and the body. | `server/src/html.rs:118` (`Pen`), `:131` (`unique`), `:327` (`field`) | `pages::tests::no_place_page_or_job_page_repeats_an_id_and_every_label_names_its_own_field` (every place page of every layout drawn in its frame with a banner and an own card, and all 28 job pages: no id twice, every `<label for>` names an input, select or textarea), `html::tests::two_forms_with_the_same_field_key_get_different_ids_and_each_label_names_its_own`, `a_repeated_anchor_is_numbered_too`; live crawl: 565 pages, 0 duplicate ids, 0 labels without their field |
| UI3-05 (Medium) problems in closed sections, away from the rows | **Fixed.** "Advanced details" opens (`<details open>`) when a field inside has a problem. A list drawn as rows has no single input to label: its name is a `<span id="f-x-name">` that labels the rows table (which holds the field's id) and the folded plain-lines box (`aria-labelledby`); the problem is tied to every row's inputs (`aria-describedby`), and the rows it names ("Line 2: ...") get `aria-invalid`. The summary card's "at <setting>" is a link to the field on the same page (`#f-<key>`, no request, so what was typed stays). | `server/src/html.rs:270` (open), `:405` (`rows_editor`), `:442` (`lines_named`); `core/src/action.rs:25` (`ToField`); `server/src/pages.rs:836` | `html::tests::advanced_details_open_when_a_field_inside_has_a_problem`, `a_problem_in_a_list_drawn_as_rows_is_tied_to_the_rows_and_marks_the_line_it_names`, `links_within_the_page_go_to_a_section_or_a_field`, `a_list_with_named_words_is_drawn_as_rows_with_blank_rows_to_add`; live: `POST /c/address-pool fixed.1.0=zz` marks row 2 only |
| UI3-06 (Medium) agent's plan: no turn-down, agent unnamed, banner heading | **Partly fixed.** The banner names the token ("The agent "home-bot" asks to change Gatekeeper."), and so does the status page's "Waiting for you" line; the banner has no heading; and every banner now comes after the page's h1 (the renderer puts the `<aside>` right after the first `</h1>`), so the heading order starts with the page's name. **Not done: "Turn it down".** Dropping a waiting plan and journaling it needs a lifecycle method; `server/src/lifecycle.rs` is not mine (§4, with the exact calls). | `core/src/screen.rs:190` (`approval_banner`); `server/src/pages.rs:302` (`asker`); `server/src/html.rs:793` (`page`) | `screen::tests::an_agents_banner_names_the_agent_and_comes_without_a_heading`, `pages::tests::an_agents_waiting_plan_names_its_token`, `html::tests::the_pages_title_comes_before_the_banners`; live crawl: 0 banners before an h1 |
| UI3-07 (Medium) kill switch and "games over line 2" hard to find | **Fixed** in all three layouts. DD-WRT: Setup › Tunnels has a "Kill Switch" part (the gatekeeper's mark rules, `only wg0`), and Setup › Advanced Routing has "Policy Routing by port or protocol" beside the routing table and routing policies, so line 2 is one page. LuCI: Network › Interfaces has "Interface wg0: WireGuard (peers)" (where LuCI keeps WireGuard), and VPN has an added "WireGuard" place with peers, the kill switch and policy routing. Simple: "Send traffic another way (games over line 2, VPN kill switch)" holds road rules, the mark rules and the road map. The sentence on the Tunnel page itself is the tunnel job's (§4). | `packages/router/layouts/tabs.json` (Advanced Routing, Tunnels), `sidebar.json` (Interfaces, VPN), `simple.json` (More) | `layout::tests::the_built_in_layouts_have_no_mistakes` (every new part's section and fields exist), `pages::tests::every_job_is_reachable_from_the_drawn_menus_of_every_layout`; re-walk in §6 |
| UI3-08 (Medium) owner layouts cannot hide jobs; mistakes pass silently | **Fixed.** `"hidden": [jobs]` leaves jobs out of a layout's menu on purpose; they stay on the status page under "Not in this layout's menu (left out on purpose)" and open by address. A layout that misses jobs is refused naming every one, with a pointer to `hidden`. A file whose id is a built-in one (or an earlier file's) loads with "replaces the built-in layout "tabs"". What only the loaded jobs can tell (a section that is not an anchor, a field list naming no field, a word for a missing field, a hidden job the menu still reaches) is checked by `layout::mistakes` and listed on the status page, one sentence each; the built-in layouts are tested with the same function. Words show after the layout's title when it follows no product. README paragraph added. | `packages/router/src/layout.rs:96` (`hidden`), `:340` (`check`), `:381` (`mistakes`), `:419` (`with_extra`); `server/src/pages.rs:507` (`layout_mistakes`), `:317` (`with_old_words`), `:567`; `README.md` | `layout::tests::a_layout_may_hide_jobs_on_purpose_and_a_missing_job_is_named_with_every_other`, `a_hidden_job_the_menu_still_reaches_is_reported`, `a_wrong_section_field_or_word_in_an_owners_layout_is_reported`, `an_owners_file_that_replaces_a_built_in_layout_says_so`, `the_built_in_layouts_have_no_mistakes`, `pages::tests::words_in_a_layout_that_follows_no_product_are_shown_with_its_title`; live with four owner files (§6) |
| UI3-09 (Low) `/graphs` reloads every 3 s; faint line | **Fixed.** The pace is the parameter `graphs_reload_seconds` (2 to 20 s, default 10); the page offers 3, 5, 10, 20 s and **Pause** (`?every=pause`: no refresh, a "read once more" link), as links, no script. The lines are coloured by classes from `/style.css`, from two new theme tokens: received `#2563eb` / `#60a5fa`, sent `#c2410c` / `#fb923c` (light 5.18:1 on the card, tested ≥3:1 on page and card in both themes). | `server/src/graphs.rs:48` (`RELOAD`), `:167` (`pace_asked`), `:231` (`paces`), `:258` (`svg`); `core/src/theme.rs:73`; `server/src/html.rs:1059` | `graphs::tests::the_pace_is_asked_in_the_address_within_the_parameters_range`, `a_paused_page_does_not_reload_and_offers_to_read_once_more`, `the_page_reloads_itself_and_draws_without_script_or_inline_style`, `theme::tests::both_graph_lines_stand_out_from_the_page_and_the_card` |
| UI3-10 (Low) long words scroll sideways | **Fixed.** `overflow-wrap:anywhere` on headings, `p`, `li`, `code`, `label`, `summary` and the rows' field name (not on table cells: tables keep their own scroll box). | `server/src/html.rs:1022` | `html::tests::long_words_wrap_instead_of_pushing_the_page_sideways` |
| UI3-11 (Low) plan wording | **Fixed.** "Done by <way>."; files the page did not read are named on one line ("Not read by this page, so the steps below show each whole: a, b."); a plan that changes the way gets a card "Moving this job from <old> to <new>" with what stops (or, for a plan that runs nothing, that the old way keeps running and only the settings change), what starts (the new way's trade-off) and what you will notice (the steps' own words); the advanced-settings card now says a way decides how the job is done. | `core/src/screen.rs:140`, `:146`, `:222` (`handover_card`), `:462`; `server/src/pages.rs:875` | `screen::tests::a_plan_says_which_way_does_it_in_plain_words`, `files_the_page_did_not_read_are_named_on_one_line`, `a_handover_says_what_stops_what_starts_and_what_you_will_notice`, `pages::tests::a_plan_that_moves_a_job_to_another_way_says_what_stops_and_starts` (every job offering Way on the simulated board) |
| UI3-12 (Low) guide has no contents | **Fixed.** `/guide` lists every chapter (one per job, by title, each a link to `/c/<job>#section-learn` with its summary). Every job page has an "On this page" row under its title: one in-page link per named section (anchor + heading: the shared cards and the job's own, 13 on Gatekeeper). Each shared card has an anchor (`page-ways`, `page-settings`, `page-reach`, `page-read`, `learn`). | `server/src/pages.rs:1226` (`guide`), `:1264` (`chapters`); `core/src/screen.rs:49` (`job_screen`), `:102` (`on_this_page`); `core/src/node.rs:263` (`sections`); `core/src/action.rs:21` (`ToSection`) | `pages::tests::the_guide_lists_every_chapter_and_counts_from_the_program`, `screen::tests::a_job_page_links_to_each_of_its_parts_and_its_guide_has_an_anchor`, `node::tests::sections_are_anchors_with_the_heading_that_follows_them`; live crawl: 0 in-page links landing nowhere |
| UI3-13 (Low) small things | **Partly fixed.** Mine, done: DD-WRT Management › "Router Password (and Remote Access: SSH)" now starts with the admin password card, then the SSH fields; "Language and Styles" shows only System's "How these pages look" card (a part may now show one section: `"shows": "section"`), so no System form and no Restart box there; LuCI DHCP and DNS shows "Fixed addresses" once (the DHCP range part lists its fields); `/old/simple` says "Every item of this layout's menu leads to a page here; none is left out."; the re-authentication page no longer cites docs/standard.md C-12; the six "More in the guide" links on DD-WRT Management that led nowhere are gone (an own card on a place page links to no guide). Others' (§4): the one-time config page's password problem and QR name, the `/backups` name rule in words, ping as a saved setting and Restart as a checkbox, the account card's "C-12, F-02", the doubled SSH listen line, the lease-time problem's field. | `packages/router/layouts/tabs.json` (Management), `sidebar.json` (DHCP and DNS); `packages/router/src/layout.rs:212` (`Shows::Section`); `core/src/node.rs:311` (`card_with_anchor`); `server/src/pages.rs:1154` (`place_page`), `:1080`, `:1019` | `pages::tests::dd_wrts_language_and_styles_shows_only_how_the_pages_look`, `layout::tests::a_part_may_show_only_its_section_and_must_then_name_one`, `node::tests::the_card_with_an_anchor_is_the_innermost_one_holding_it` |
| CD3-04 (Medium) guide intro says built features are not built | **Fixed.** The intro chapter types no count and no list of unbuilt parts: it says the guide's front page counts the jobs and lists every part not built, read from the program each time. That front page draws "wick-router has 28 jobs" from the registry, the planned ones from `registry::PLANNED`, and every "Not here" card's sentence from the job pages as drawn (22 today), each with its page. The stale "switching from one way to another is not offered yet" paragraph and the `?` sentence are corrected too. | `docs/manual/00-how-to-read.md`; `server/src/pages.rs:1272` (`built_now`); `core/src/node.rs:294` (`not_here_parts`) | `pages::tests::the_guide_intro_types_no_count_and_lists_no_part_as_not_built` (fails on the old text: checked), `the_guide_lists_every_chapter_and_counts_from_the_program`, `node::tests::the_not_here_parts_are_found_anywhere_in_a_page` |

Not mine: UI3-01 (the tunnel's handover dead end) and UI3-02 (PPPoE). The handover card
(UI3-11) already says, on the stuck tunnel plan, that it runs nothing and Tailscale keeps
running.

**A file outside my list.** `server/src/graphs.rs` holds all of UI3-09 (the `/graphs` page),
and no other fixer's findings touch it; I changed only that page's pace, pause and line
colours there.

## 2. Decisions to record

- **Every id once per page (UI3-04).** The HTML renderer draws a whole page with one `Pen`
  that remembers every id; a repeated id gets a number, and the ids derived from a field's
  id stay free with it. Why: a layout decides what goes on one page (place pages, owner
  layouts), so uniqueness cannot be left to the jobs or the layout files. Code:
  `server/src/html.rs` `Pen`.
- **The page's title comes before the banners (UI3-06, UI3-12).** The banners' `<aside>` is
  placed right after the body's first `</h1>`. Why: heading order and a screen reader's
  first words are the page's name; the banners still come before the page's content. Code:
  `server/src/html.rs` `page`.
- **A layout may hide jobs (UI3-08).** `"hidden": [jobs]` replaces "every layout reaches
  every job" with "every layout reaches every job or names it in `hidden`"; hidden jobs stay
  on the status page and open by address (the address is not a security boundary: login is).
  Code: `packages/router/src/layout.rs` `check`.
- **Layout references are checked against the loaded jobs (UI3-08).** `layout::mistakes`
  checks sections against the anchors a job's page draws (plus the ones every job page has,
  `screen::SHARED_ANCHORS`), field lists and words against the job's fields. Owner files:
  shown on the status page, never a refusal. Built-in files: a test, same function. Why: what
  a job offers depends on its way and its facts, known only once the jobs are loaded. Code:
  `layout.rs` `mistakes`, `server/src/pages.rs` `layout_mistakes`.
- **A place part may show one section (UI3-13).** `"shows": "section"` on a part draws only
  the card of the job's page that holds the part's `section` anchor, with no form. Code:
  `layout.rs` `Shows::Section`, `node.rs` `card_with_anchor`.
- **The guide's counts and "not built" list are drawn, not typed (CD3-04).** The `/guide`
  front page counts jobs from the registry and lists every "Not here" card's sentence from
  the job pages; the intro chapter states neither (a test keeps it so). Code:
  `server/src/pages.rs` `built_now`.
- **A setting that needs a switch says so on the plan (UI3-03).** When a saved setting has
  no effect because something it depends on is not running (today: the gatekeeper's table),
  the plan and the page say "does nothing yet", from the machine's fact, not the setting's.
  Code: `core/src/screen.rs` `does_nothing_yet`, `server/src/pages.rs` `guard_not_running`.
- **The live graphs' pace is a parameter (UI3-09).** `graphs_reload_seconds`, 2 to 20 s,
  default 10, choosable per visit (`?every=`) and pausable; the lines' colours are theme
  tokens tested for 3:1. Code: `server/src/graphs.rs` `RELOAD`, `core/src/theme.rs`.

## 3. Glossary rows

| Plain word | Expert term | Meaning |
|---|---|---|
| **hidden (in a layout)** | menu exclusion | A job a layout leaves out of its menu on purpose (`"hidden"`); its page still opens, and the status page still lists it. |
| **On this page** | in-page table of contents | The row of links under a job's title, one per part of the page. |
| **does nothing yet** | inactive rule (dependency not running) | A saved setting that has no effect until something it needs runs (the gatekeeper's rules while its table is not loaded). |
| **layout mistake** | dangling reference | A section, field or word in a layout file that names nothing the job has; listed on the status page. |
| **pace** | refresh interval | How often the live graphs page reads again (`graphs_reload_seconds`), or paused. |

## 4. Needs from others

| File | What | Why |
|---|---|---|
| `server/src/lifecycle.rs` | `pub fn decline(&mut self, plan_id: &str) -> Result<String, String>`: remove the plan if it is `waiting_for_owner` (error otherwise), journal "the owner turned down <token>'s plan to change <job>", return that sentence. Then (my files, three small edits the integrator can make): `Action::Decline { plan }` in `core/src/action.rs` → `("POST", "/plans/<id>/decline")` in `html::target`; a `POST /plans/{plan}/decline` route in `pages.rs` calling it through `act` (CSRF, no password needed to say no); a secondary "Turn it down" button beside "Approve and apply" in `screen::offer_card` (`Offer::Approve`) and a "Turn it down" button in `approval_banner`. | UI3-06: saying no is part of approving. |
| `core/src/job.rs` (ways fixer) | A flag on a job's description for "my rules need the gatekeeper's table" (for example `WickdDeclares::needs_guard: bool`), set by jobs whose settings do nothing while it is off (road rules by mark, if so). Then `pages::guard_not_running` checks `about.wickd.needs_guard || life.is_the_guard(job)` (one line). | UI3-03 for jobs other than the gatekeeper. |
| `server/src/config.rs` | Add `crate::graphs::RELOAD` to `PARAMETERS`, and a README row (`graphs_reload_seconds`, 10, 2 to 20). | UI3-09: so the owner can change the default in `wickd.json`; today the page's `?every=` and the default work, the tuning key is refused. |
| `packages/router/src/jobs/tunnel/mod.rs` | One line on the Tunnel page: "Keep a device off the internet when the tunnel is down: Gatekeeper › Roads by port or protocol, a rule ending in `only wg0`", linking `Action::OpenSection { job: "gatekeeper", section: "marks" }`. | UI3-07 on the job page itself. |
| `server/src/new_end.rs` | The password problem as a field problem (a `Node::Form` with the field's `problem`, so it is tied with `aria-describedby`); `role="img" aria-label="QR code of the new end's config"` on the QR `<svg>`. | UI3-13. |
| `server/src/backups.rs` | Say the upload name's rule in words beside the field ("small letters, digits and -"). | UI3-13. |
| `packages/router/src/jobs/admin_access/mod.rs` | The account card's expert terms "re-authentication (C-12, F-02)" and "(C-12)" in plain words (as `pages::confirm_page` now does); the SSH listen line printed twice. | UI3-13. |
| `packages/router/src/jobs/diagnostics`, `system` | Ping as a run-now action, not a saved setting; Restart as a button with its own plan, not a checkbox in the System form. | UI3-13 (round-2 UI-14). |
| `packages/router/src/jobs/address_pool` | The lease-time problem's `setting` should be `lease_seconds`, not `first`. | UI3-13. |
| `server/src/main.rs` (optional) | After the lifecycle starts, print `layout::mistakes` for each owner layout with the other layout warnings, so they are in the log too (the status page already lists them). | UI3-08. |

## 5. Gates

| Gate | Result |
|---|---|
| `cargo fmt --all --check` | pass |
| `cargo clippy --workspace --all-targets -- -D warnings` | pass |
| `cargo test --workspace` | pass: core 93, router 1,056, wickd 219 (1,368; 0 ignored) |
| `cargo build --release -p wickd --target aarch64-unknown-linux-musl` | pass: 6,691,712 bytes (before 6,647,752, so +43,960; budget 8,000,000) |

No new crate. Idle RSS not measured (no board, and a macOS debug build says nothing about it);
the new work at rest is one `BTreeSet` of ids per page drawn, and the owner-layout check runs
only when an owner's layout file exists.

## 6. Re-walk on 8294 (simulated machine, `--dev`, observe mode)

Crawl of every linked page in each layout (565 fetches, every `/old/<layout>/<n>`): all 200
or 303; 0 duplicate ids; 0 labels without their field; 0 `aria-describedby`/`labelledby`
targets missing; 0 in-page links landing nowhere (round 3 had 6); one h1 per page; no banner
before an h1. With a copy of the settings folder holding four owner layouts: a kiosk with
five jobs and `hidden` loads, and its status page lists the 23 others under "Not in this
layout's menu"; the same file without `hidden` is skipped naming all 23 jobs; a file with
`"id": "tabs"` loads with "replaces the built-in layout "tabs""; a file with a wrong
section, field and word gets three sentences on the status page; the kiosk's word shows as
"Kiosk (kids): Parental controls". Servers stopped by PID; 8294 free.

Clicks from the status page, as the judge counted (tab, sub-tab, opening a sidebar section,
the item). Only the tasks that were N, P, 3+ clicks or blocked by the UI.

| # | Task | Tabs (DD-WRT) round 3 → now | Sidebar (LuCI) round 3 → now | Simple round 3 → now | Notes |
|---|---|---|---|---|---|
| 8 | Add a WireGuard peer | Setup › Tunnels, 2, Y → same | Status › WireGuard, 2, N → Network › Interfaces ("Interface wg0: WireGuard (peers)") or VPN › WireGuard, 2, **Y** | 1 → 1 | still blocked on this board by UI3-01 (not mine) |
| 12 | Second uplink for failover | Setup › Tunnels ("Failover Member"), 2, N → same | 2, Y → same | 1 → 1 | DD-WRT has no multi-WAN page of its own to follow; unchanged |
| 34 | Add a forward rule | Security, 1, P → same | Traffic Rules, 3, Y → same | 1 → 1 | the plan now says "does nothing yet" while the gatekeeper is off |
| 36 | Block a country list | Security, 1, P → same | banIP, 2, Y → same | 1 → 1 | the plan now says "does nothing yet" |
| 37 | Send games over line 2 | Advanced Routing + Security, 4, N → Setup › Advanced Routing, **2, Y** (mark rules, routing policies and routing table on one page) | Policy Routing › Rules by port or protocol, 3, Y → same, or VPN › WireGuard (policy routing part), 2 | 3 pages → **1** ("Send traffic another way") | |
| 38 | Add a VPN kill switch | Setup › Tunnels, 2, N (not there) → Setup › Tunnels "Kill Switch", **2, Y** | Policy Routing › marks, 3, P → VPN › WireGuard "Kill switch", **2, Y** | 1 (under Gatekeeper) → **1** ("Send traffic another way") | the plan now says "does nothing yet" while the gatekeeper is off |
| 42 | WireGuard phone + QR | Setup › Tunnels, 2, Y → same | Status › WireGuard, 2, N → Network › Interfaces or VPN › WireGuard, **2, Y** | 1 → 1 | still blocked by UI3-01 |
| 49 | Switch DNS to DNS over TLS | 2, P → same | 3, P → same | 2 → 2 | the handover plan now has "Moving this job from ... to ..." |
| — | Read any chapter of the guide | not listed (only under each page's Learn) → Guide › the chapter, **2** | same → **2** | same → **2** | `/guide` lists every chapter |
| — | Find a part of a long job page | scroll (Gatekeeper about 600 lines) → "On this page" link, **1** | same | same | |

Summary: tabs N 3 → 1 (12 stays: DD-WRT has no page for it); sidebar N 2 → 0; every task the
pages offer is at most 3 navigation clicks in the old layouts and 1 or 2 in the simple one.
