# Round 3: UI and support for old UIs

Judge: `ui`, independent; has used DD-WRT and OpenWrt LuCI admin pages for years. Did not write
this project. Read-only on the repo; this file is the only file written there. The round-2 UI
report was read only after the sections above "Round-2 re-check" were judged.

## Verdict

| Department | Verdict |
|---|---|
| **UI** | **strong** |
| **Support for old UI** | **strong** (low end) |

**UI.** Every round-2 High and Medium is fixed or mostly fixed. The first page is now a real
status page (uplink, Wi-Fi, devices, home network, checks, gatekeeper), with per-device actions
(Wake, Pause, Fixed address) that fill the right form. Lists are rows, with the line box kept for
experts. After a problem the form comes back as typed, each problem under its field and tied to it
(`aria-describedby`, `aria-invalid`). Plans say what changes, old to new, with file diffs and
secrets hidden. A timed undo is told once, with the reason and a "Try again" link. The safety path
(impact per step, "you will notice", keep window, re-authentication, agent approval, gatekeeper-off
banner) is the best I know on a home router. Every page answers 200 (516 fetches, 240 old menu
items), has one h1, no heading skip, one `main`, every label and `aria-describedby` target exists,
and text contrast passes AA in both themes. It is not exemplary because of two dead ends behind
real controls: the Tunnel's way switch saves a state in which nothing else can be planned, so a
WireGuard phone and its QR cannot be made on the board (UI3-01); and PPPoE cannot be chosen
anywhere (UI3-02). Rules saved while the gatekeeper is off are "nothing to run" with no word that
they do nothing yet (UI3-03), and place pages repeat element ids, so labels point at the wrong
field (UI3-04).

**Support for old UI.** The old pages that held several jobs are now drawn as one page each, in the
old order, with the old section names (DD-WRT Basic Setup, Networking, Services, Management; LuCI
Interfaces, DHCP and DNS, Status Overview, Traffic Rules). Old field names sit next to the plain
label ("DD-WRT: WAN Connection Type", "OpenWrt: Lease time"), 59 in the tabs layout and 73 in the
sidebar. Items wick does not do are off the menu and on one list with reasons. Of 49 tasks, a
DD-WRT user looks in the right place first for 38 and a LuCI user for 37. It stays at the low end
of strong because the most common DD-WRT and LuCI setup step, a PPPoE login on "WAN Connection
Type" / "Protocol", is labelled with the old name and does not offer PPPoE (UI3-02), and the
WireGuard peer that DD-WRT's Setup › Tunnels and LuCI's Interfaces hold cannot be reached on the
board (UI3-01, UI3-07).

## Build and environment

| Field | Value |
|---|---|
| Repo, branch, commit | `wick-router`, `dev/firmware`, `1f297f88aab81b241d826a6aa357a69f20ca8d97` (`git log -1`) |
| Binary | prebuilt `judge-r3/bin/wickd`, SHA-256 `eeca9798fbc72bbee8336584453b5fbf2af25137745d296063866ebc9f024482` (checked with `shasum -a 256`) |
| Judge role | `ui` (UI, Support for old UI) |
| Dates (UTC) | 2026-12-01 09:55 to 10:14 (servers), report after |
| Port 8279 | `--machine simulated --dev --listen 127.0.0.1:8279`, observe mode, settings and state in my scratch folder. Restarted once with a copy of the settings folder holding six owner layout files (`<settings>/layouts/*.json`), then again with the plain folder. |
| Port 8280 | `--machine simulated --listen 127.0.0.1:8280`, `mode: apply`, `keep_window_seconds: 60`, password set with `wickd password` (stdin), logged in with a Python client keeping cookies and CSRF. Restarted twice to add MCP tokens made with `wickd token --scope apply`. |
| What was run | a crawler over every linked GET page in each layout (155 tabs, 185 sidebar, 176 simple fetches, HTML saved); every `/old/<layout>/<n>` (68 + 144 + 28, all 200 or 303); heading, landmark, label, `aria-describedby`, duplicate-id and fragment checks; ~45 form posts (plans and problems) for the findability tasks; apply, timed undo, re-authentication (after the 5-minute window), wrong password, agent (MCP) propose and apply of a high-impact plan, owner approval page; layout picker; six owner layout files; contrast ratios from `/style.css` and the graph strokes |
| Not run | no browser rendering (rules: curl and HTML/CSS only); no web fetches (DD-WRT and LuCI menus from my own use of DD-WRT v3 builds and LuCI 23.05/24.10, and the layouts' own sources) |
| Stopped | every server I started was stopped by PID; `lsof` shows 8279 and 8280 free at 10:14Z |

Scratch: `judge-r3/ui/` (HTML in `html/`, `html2/`, `html3/`, plan pages in `a2/`, `d1/` to
`d5/`, scripts `crawl.py`, `analyze.py`, `txt.py`, `client.py`). The test password and tokens stay
there and are not in this report.

## Findings, ranked

Counts: **High 2, Medium 6, Low 5.**

### UI3-01 (High): the Tunnel's way switch is a dead end; no WireGuard phone, no QR on the board

**What happened.** The board runs Tailscale. Its Tunnel form shows only Tailscale's fields; the
WireGuard fields (address, other ends, "phone new 10.8.0.2/32", public endpoint) appear only after
the way is WireGuard. Choosing "WireGuard through NetworkManager" under Advanced details › Way gives
a plan "Way: Tailscale → WireGuard ... nothing to run. Nothing on the machine needs to change.
Applying only saves these settings." After "Save these settings", the page says the settings name
WireGuard but Tailscale does the job, and "Nothing else is planned until they agree". Posting the
WireGuard fields then gives only that problem.

**Evidence.** `POST /c/tunnel way=wireguard-nm` → `/plans/p-b6c84527...` ("nothing to run", "Done
the WireGuard through NetworkManager way", "Changes advanced settings"); Save → "Saved. Nothing on
the machine needed to change." `GET /c/tunnel`: badge "in use" on WireGuard next to "not running",
and the sentence from `packages/router/src/concept.rs:537`. `POST /c/tunnel wg_on=on
wg_address=10.8.0.1/24 wg_peers="phone new 10.8.0.2/32" wg_reached_at=...` → "Problems: nothing was
planned" with the same sentence. The "A new end's config" card meanwhile tells the user to write
the end "under Other ends", a field the Tailscale form does not have. Undone by choosing Tailscale
again (another "nothing to run" save).

**Why it matters.** "Add a WireGuard phone and show its QR" is a headline feature (one-time
config, re-authentication, QR). On the recorded board no page can reach it, and the plan that
causes the stuck state says nothing will change. Standard E-01 asks that a check be complete: a
handover with nothing to hand over should be refused.

**Smallest fix.** When Way changes, draw the new way's fields in the same form (or refuse a
handover whose new way has no settings: "Fill in the WireGuard tunnel first"). On the plan, say in
one sentence what happens to the old way ("Tailscale keeps running; wick no longer manages it").

### UI3-02 (High): PPPoE cannot be chosen; "WAN Connection Type" offers only DHCP and fixed

**What happened.** The uplink lists three ways: cable, "Login on the cable (PPPoE)" marked
**available**, and Wi-Fi client (in use). The form has no way to choose another way (only three
jobs have handovers). The field that carries DD-WRT's label "WAN Connection Type" (and LuCI's
"Protocol") offers "Automatic (DHCP)" and "Fixed (typed in)". The guide says the PPPoE way "is
adopted only where a PPPoE profile already runs".

**Evidence.** `/c/uplink` form fields: addressing, address, gateway, name_servers, check_internet,
wifi_* and three parameters; no PPPoE user or password. `packages/router/layouts/tabs.json:7`
(`"uplink.addressing": "WAN Connection Type"`), `sidebar.json:7`; `docs/manual/uplink.md:153`;
`core/src/screen.rs:504` ("other ways are not offered"). DD-WRT Setup › MAC Address Clone and
Basic Setup › MTU land on "This way has no port settings" on this board, for the same reason.

**Why it matters.** Choosing PPPoE in "WAN Connection Type" is the first thing a DSL or fibre
customer does in DD-WRT, and in LuCI's wan Protocol. The old label promises it; the page lists the
way as "available"; nothing lets the owner set it up from scratch.

**Smallest fix.** Until a cable/PPPoE/Wi-Fi handover exists, mark such ways "not offered from this
page yet" (not "available"), say on the uplink form how to get PPPoE today, and do not put the
"WAN Connection Type" label on a field that cannot hold DD-WRT's main values. Then write the
uplink handover (it is the most valuable one).

### UI3-03 (Medium): rules saved while the gatekeeper is off do nothing, and the plan does not say so

**What happened.** With the gatekeeper off, a country block (downloaded list + "Lists to turn
away"), a VPN kill switch (`only wg0`), a forward rule, or "Log what is turned away" each gives
"nothing to run. Nothing on the machine needs to change. Applying only saves these settings."
Nothing says the rule has no effect until the gatekeeper is on.

**Evidence.** `POST /c/gatekeeper feeds="cn https://example.org/zones/cn.zone" blocked_lists=cn` →
plan with "What changes" and the sentence above, button "Save these settings"; same for
`mark_rules="vpn home any - road 3 only wg0"` and `forward_rules=...`
(`core/src/screen.rs:96-101`). In apply mode the red banner on every page says the gatekeeper is
not running; in observe mode only the Gatekeeper page says so.

**Why it matters.** An owner who blocked a country or set a kill switch believes it is on. A kill
switch that silently is not there is the leak standard J-05 is about.

**Smallest fix.** When a saved setting has no effect while a switch is off, add one line to the
plan: "The gatekeeper is off, so these rules do nothing until you turn it on [Gatekeeper on]."

### UI3-04 (Medium): place pages repeat element ids, so labels name the wrong field

**What happened.** A place page draws several jobs' forms; field ids are `f-<key>`
(`server/src/html.rs:227`), so two parts with the same key share an id.

**Evidence.** 9 distinct place pages (27 saved copies over the three crawls) have duplicate ids: DD-WRT Basic Setup and Networking
(`f-address`: the uplink's fixed address and the router address), Networking and Services
(`f-networks`), Wireless Basic Settings (`f-on`), LuCI Interfaces (`f-address`), LuCI Wireless
(`f-on`), LuCI DHCP and DNS (`f-way`, `f-fixed`, `f-fixed-note`), Status › Overview / Status ›
Wireless (`section-status`, `section-radio`). `<label for="f-address">Router address and network
size</label>` resolves to the first `#f-address`, the uplink's field.

**Why it matters.** A screen reader announces the second "Router address" field with no name, and
clicking its label focuses the uplink's field (WCAG 1.3.1, 4.1.2). These are the pages old-UI users
land on first.

**Smallest fix.** Prefix ids with the part number on place pages (`p2-f-address`), and anchors the
same way; add the duplicate-id check to the layout tests.

### UI3-05 (Medium): some problems sit inside closed sections or away from the inputs typed in

**What happened.** A problem in a field under "Advanced details" is drawn inside the closed
`<details class="advanced">`. A problem in a rows list is tied to the hidden "Type the lines
instead" textarea, not to the row inputs the owner typed in.

**Evidence.** `POST /c/address-pool most_fixed_addresses=0` and `options="br-wick bogus 1"`: the
problem paragraph is inside `<details class="advanced">` (no `open`). `fixed.1.0=zz:00:...`: the row
input keeps `aria-describedby="f-fixed-note"` only; `aria-invalid` and `f-fixed-problem` go to
`<textarea id="f-fixed">` inside a closed `<details class="lines">`. The summary card at the top
does list each problem, as "at <field>" in plain text, not a link.

**Why it matters.** WCAG 3.3.1 and 1.3.1: the error must be findable at the field. A sighted user
sees "problem" at the top and a form with nothing red; a screen reader user on row 2 hears nothing.

**Smallest fix.** Draw `<details open>` when a field inside has a problem; tie the problem to the
inputs of the row it names ("Line 2"); make "at <field>" a link to the field.

### UI3-06 (Medium): the owner cannot turn down an agent's plan; the banner does not say which agent

**What happened.** An agent's high-impact plan waits behind a clear banner and an "Approve and
apply" button. There is no "Turn it down" button; the plan and the banner stay until the plan
lifetime (15 minutes) ends. The banner says "An agent asks to change Gatekeeper", not the token's
name, and its heading is an h2 before the page's h1.

**Evidence.** MCP `propose` + `apply` with token `judge-agent2` → "waits for the owner". `GET /`:
`<h2>An agent asks to change Gatekeeper</h2>` before `<h1>Status</h1>`; plan page has only
`/plans/<id>/approve`. Routes: `server/src/pages.rs:99-100` (apply, approve; no decline).
`core/src/screen.rs:151-153` (the banner draws a heading; the keep banner was changed in round 2 to
have none for this reason).

**Why it matters.** Saying no is part of approving. With several tokens the owner must know which
agent asked.

**Smallest fix.** A "Turn it down" button that drops the plan and journals it; "<token name> asks
to change ..."; draw the banner title as text, not a heading.

### UI3-07 (Medium): the VPN kill switch, and "games over line 2", are hard to find

**What happened.** A kill switch is a mark rule with `only wg0` in Gatekeeper › "Roads by port or
protocol", together with a road rule and a road. The Tunnel page and DD-WRT's Setup › Tunnels place
(which already holds PBR, split DNS, watchdog and failover parts) do not mention it.

**Evidence.** `grep -il "kill switch"` over the saved pages: Gatekeeper and Road rules only.
DD-WRT's own WireGuard tunnel page has a kill-switch option next to source routing; LuCI users
find it in pbr (sidebar: Services › Policy Routing › Rules by port or protocol, 3 clicks).

**Why it matters.** The owner asked for an organised panel; a DD-WRT user looks on the tunnel page,
finds nothing, and may conclude it is not built.

**Smallest fix.** A "Kill switch" part on the Tunnels place (gatekeeper `marks`), and one line on
the Tunnel page: "Keep a device off the internet when the tunnel is down: Gatekeeper › Roads by
port or protocol, `only wg0`".

### UI3-08 (Medium): an owner's layout cannot hide jobs, and some of its mistakes pass silently

**What happened.** I put six files in a copy of a settings folder's `layouts/`. A layout that
shows five jobs was refused as a whole. Words in a layout without `follows` are ignored. A wrong
section anchor, a wrong field key and a wrong word key were accepted.

**Evidence.** Server log: "The layout file b-kiosk.json was skipped: The layout kiosk reaches no page
for "uplink"; every layout reaches every job." (it names only the first of 23 missing jobs;
`packages/router/src/layout.rs:315`). `a-family.json` (sidebar frame, a place page, `home`, words)
loaded and drew; its words `access-rules.rules: Parental controls` appear nowhere
(`server/src/pages.rs:296-297`: words are drawn only when `follows` is set). `c-badref.json` loaded
with `section: no-such-anchor` (link `/c/access-rules#section-no-such-anchor` lands nowhere),
`fields: [no_such_field]` (falls back to every field) and word key `uplink.no_such_key`: the
anchor and field checks exist only as tests on the built-in files (`layout.rs` tests). A file with
id `tabs` replaced the DD-WRT layout without a notice. `f-grid.json` ("frame": "grid") was skipped
with a warning on every page (good). The README does not say how owner layouts load (only
`docs/architecture.md`, "A new layout is a new JSON file (built in, or in `<settings>/layouts/`)").

**Why it matters.** "Every UI is just a layout ... hyper-customizable": a kids or kiosk layout is
the first one an owner writes. Direct URLs still reach every job, so the rule protects little.

**Smallest fix.** Allow `"hidden": [jobs]` (reachable from the status page's "Every page" list
only); list all missing jobs in one message; run the anchor, field and word checks on owner files
at load (warning, not refusal); draw words with the layout's title when `follows` is absent; say
"replaces the built-in tabs layout" in the warnings; one README paragraph.

### UI3-09 (Low): `/graphs` reloads itself every 3 s; the orange line is faint

**Evidence.** `<meta http-equiv="refresh" content="3">` (`server/src/graphs.rs:161`), no way to
pause. The sent line `#d9822b` is 2.93:1 on the white card (WCAG 1.4.11 asks 3:1); received
`#2b7bd6` is 4.28:1. Each SVG has `role="img"` and an `aria-label`, and the numbers are also text.
**Why it matters.** WCAG 2.2.1/2.2.2 (technique F41): a screen reader restarts every 3 s.
**Fix.** A "Pause" link (the same page without the meta tag), and `#c0661a` (4.07:1).

### UI3-10 (Low): long unbreakable words force a sideways scroll on a phone

**Evidence.** `/style.css` sets `word-break` only on `pre`. Longest words outside `pre`: a 120-char
inline `code` on Home network (`connection.id,connection.uuid,...`), 94-char URLs in Sources lists,
an 87-char list URL in a Blocklist label. At 375 px the card is about 310 px wide.
**Why it matters.** WCAG 1.4.10 Reflow at 320 px. **Fix.** `overflow-wrap:anywhere` on `p, li,
code, label`.

### UI3-11 (Low): plan wording that confuses

**Evidence.** Every plan has "Done the <way> way." (`core/src/screen.rs:104`). Each file the look
did not read adds "...: this page did not read the file as it is now; the plan below shows it
whole." (7 lines on the DoT handover). A way switch is announced as "Changes advanced settings ...
Parameters and safety switches hold the limits everything else is checked against"
(`screen.rs:108`), which describes parameters, not a handover. The address pool handover, by
contrast, explains itself well in its step ("Hand the pool on br-wick from NetworkManager to
dnsmasq of its own ... devices keep their addresses").
**Fix.** "Done by <way>."; one line listing the unread files; a "Moving this job to <way>" card
with what stops, what starts and what you will notice.

### UI3-12 (Low): the guide has no table of contents

**Evidence.** `/guide` links the glossary, the lifecycle page and the two "not in wick" lists; the
28 chapters are reachable only at the bottom of each job page ("Learn"). Job pages are long (the
Gatekeeper page is about 600 lines of text) with no in-page contents.
**Fix.** List the 28 chapters on `/guide` (links to `/c/<job>#learn`), and a short "On this page"
row of anchors under each job's h1.

### UI3-13 (Low): small things

- The one-time config page's password problem is a `<p class="problem">` before the form, not tied
  to the field (`server/src/new_end.rs` `form_html`); the QR `<svg>` has no `role`/name (the text
  of the config follows it, so the content is there).
- Place part names do not match what they show: DD-WRT Management › "Router Password" opens with
  the SSH fields; "Language and Styles" shows the whole System form, Restart included. LuCI DHCP and
  DNS shows "Fixed addresses" twice (two forms for one setting).
- `/old/simple` says "Simple has these menu items; wick-router does not plan a job for them" over
  an empty list.
- `/backups` upload: the name field has `pattern="[a-z0-9][a-z0-9-]*"` and no words saying so.
- Diagnostics: a ping is still a saved setting that "runs each time this page is opened"; Restart
  is still a checkbox in the System form.
- The re-authentication help cites "docs/standard.md C-12", a file the owner cannot open.
- Admin access says "SSH's server is not installed" and "SSH listens on: tcp port 22 (every
  address); tcp port 22 (every address)" (the recording may be the cause).
- The uplink problem for a lease time is attached to "First address to lend", not to the lease.

## Page inventory

All fetched with the simulated machine; status codes from the crawler and a loop over every old
menu item.

| Page | Per layout | Status | h1 | Notes |
|---|---|---|---|---|
| Status `/` | 3 | 200 | Status | Waiting for you; state cards of uplink, Wi-Fi, devices (with Wake / Pause / Fixed address per row), home network, health checks, gatekeeper; every page by section; journal newest first |
| Job pages `/c/<job>` | 28 × 3, plus `?at=` and `?add=` variants | 200 | the job's plain name, expert subtitle under it | ways card, "now" cards, "Not here" cards (12 jobs), form, declaration, what was read, the guide chapter |
| Place pages `/old/<layout>/<n>` | tabs 15, sidebar 12, simple 0 | 200 | "Setup › Basic Setup" | each part under the old words, own form, "All of <job>" link |
| Old items that are a job's part | tabs 26 + 7 "Not here", sidebar 81 + 8 | 303 to `/c/<job>?at=n#section-x` | | all anchors exist (0 broken fragments in built-ins) |
| Not-planned items `/old/<layout>/<n>` | tabs 20, sidebar 43 | 200 | "Wireless › SuperChannel" | reason; frame keeps the tab and sub-tabs |
| "Not in wick-router" `/old/<layout>` | 3 | 200 | | reasons by section; simple's list is empty with a sentence that reads as if it were not (UI3-13) |
| `/guide`, `/guide/glossary` | 3 | 200 | Guide, Glossary | no chapter list (UI3-12) |
| `/lifecycle` | 3 | 200 | How a change happens | six stages, function and file for each, server parameters |
| `/graphs` | 1 (no frame) | 200 | Live speed of each connection | meta refresh 3 s (UI3-09); linked only from Usage |
| `/backups` | 1 (no frame) | 200 | Bring back a backup from a file | upload form |
| Plan `/plans/<id>` | | 200 | Plan: <job> | What changes, steps, offer |
| Login, re-authentication, one-time config | | 200 | | errors tied to the field (login, re-auth) |
| Unknown job or item | | 404 | Not found | framed 404 |

Empty states read well: "No checks yet. Write some in the form below; the guide has examples.",
"No history yet: it needs two snapshots of the counters, a day apart" with a link that fills a
nightly Schedules line, "None: only the home network has a pool". Broken links: 6 in-page
"More in the guide" links on DD-WRT Management (`#guide-current-password` and five more for the
admin account cards, which have no guide section on that page).

## Findability table

Start: the status page. Clicks = navigation to the part that holds the control (tab, sub-tab,
opening a sidebar section, a folded sub-item, "Advanced details"). First? = would a DD-WRT
(tabs) or LuCI (sidebar) user look there first: Y yes, P partly, N no. The simple layout reaches
every job in 1 click; the status page's "Every page" list does too in every layout. "Here?" =
can it be completed on the simulated board.

| # | Task | Job › part | Tabs (DD-WRT): path, clicks, first? | Sidebar (LuCI): path, clicks, first? | Simple | Here? |
|---|---|---|---|---|---|---|
| 1 | Change the Wi-Fi password | Wireless network › Password | Wireless › Wireless Security, 2, Y | Network › Wireless (place), 2, Y | 1 | yes (plan, secret hidden) |
| 2 | Channel / width | Wireless network | Wireless (Basic Settings place), 1, Y | Network › Wireless, 2, Y | 1 | yes |
| 3 | See connected devices | Devices | status page 0; Status › LAN, 2, Y | Status › Overview (place), 2, Y | 0 | yes |
| 4 | Fixed address for a device | Address pool › Fixed addresses | Services (place, "DHCP Server: Static Leases"), 1, Y; or row "Fixed address" on status, 1 | Network › DHCP and DNS, 2, Y | 1 | yes |
| 5 | Forward a port | Door forwarding › Doors | NAT / QoS, 1, Y | Network › Firewall › Port Forwards, 3, Y | 1 | yes |
| 6 | Block a site for a child at night | Access rules › Sites; Schedules | Access Restrictions › Website Blocking, 2, Y | Network › Firewall › Traffic Rules, 3, P | 1 | partly: sites are always-on; "at night" needs a timetable line |
| 7 | Pause a device | Access rules | row "Pause" on status, 1; Access Restrictions, 1, Y | Traffic Rules, 3, P | 1 | yes |
| 8 | Add a WireGuard peer | Tunnel › Other ends | Setup › Tunnels, 2, Y | Status › WireGuard, 2, N (LuCI keeps peers in Interfaces) | 1 | **no** (UI3-01) |
| 9 | DNS servers | Name lookup › Name servers | Setup (Basic Setup, "Static DNS"), 1, Y | Network › DHCP and DNS, 2, Y | 1 | yes |
| 10 | Turn on IPv6 | Next-generation addresses | Setup › IPv6, 2, Y | Network › Interfaces, 2, Y | 1 | yes |
| 11 | Prioritise video calls | Traffic shaping › Priority rules | NAT / QoS › QoS, 2, Y | Network › QoS, 2, Y | 1 | no (recording lacks `modinfo`) |
| 12 | Second uplink for failover | Load balancing | Setup › Tunnels ("Failover Member"), 2, N | Network › MultiWAN Manager, 2, Y | 1 | plans |
| 13 | Which uplink is in use | Uplink state | status page 0; Status › WAN, 2, Y | Status › Overview, 2, Y | 0 | yes |
| 14 | Check service health | Health checks | status page 0; Setup › Tunnels ("Watchdog") 2, N; Administration › Keep Alive, 2, P | MultiWAN Manager › Interface, 3, P | 0 | yes |
| 15 | Traffic per device | Usage › Each device | Status › Bandwidth, 2, Y | Services › Bandwidth Monitor, 2, Y | 1 | after "Count each device" |
| 16 | Change the admin password | Admin access › Admin password | Administration (Management), 1, Y | System › Administration › Router Password, 2, Y | 1 | yes |
| 17 | Read-only agent token | Admin access › Agent tokens | Administration, 1, P | System › Administration, 2, P | 1 | yes |
| 18 | Back up settings | Backup | Administration › Backup, 2, Y | System › Backup / Flash Firmware, 2, Y | 1 | yes |
| 19 | Restore settings | Backup; `/backups` | Administration › Backup, 2, Y | same, 2, Y | 1 | not tried (no kept backup) |
| 20 | Update software | Software | Administration › Firmware Upgrade, 2, P (apt, not firmware) | System › Software, 2, Y | 1 | plans |
| 21 | Set the time zone | System › Time zone | Setup ("Time Settings"), 1, Y | System › System, 2, Y | 1 | yes (free text) |
| 22 | Wi-Fi off at night | Schedules › Wi-Fi at night | Wireless (Basic Settings place), 1, Y | Services › wifischedule, 2, P | 1 | yes |
| 23 | Run a ping | Diagnostics › Tool | Administration › Commands, 2, P | Network › Diagnostics, 2, Y | 1 | yes (saved setting) |
| 24 | Read the logs | System › System log | Status › Syslog, 2, Y | Status › System Log, 2, Y | 1 | yes |
| 25 | Undo the last change | keep banner | banner "Undo now", 0 | same | 0 | only inside the keep window |
| 26 | Make a guest Wi-Fi | Guest network (checklist), Home network, Wireless › Guest Wi-Fi | Wireless › Virtual Interfaces, 2, Y (+ Setup › Networking) | Network › Wireless, 2, Y (+ Interfaces) | 1 + links | yes, as 3 plans; the guest page's checklist links each |
| 27 | Add a VLAN for cameras | Home network › Other networks, VLAN ports; Gatekeeper › Other zones | Setup › Switch Config, 2, Y | Network › Switch, 2, Y | 1 + Gatekeeper | yes (plan) |
| 28 | Set the DHCP lease time | Address pool | Setup (Basic Setup, "Client Lease Time"), 1, Y | Network › DHCP and DNS, 2, Y | 1 | refused on NM 1.46 with a clear sentence; via the dnsmasq handover (+1 Advanced) |
| 29 | Add a DHCP option | Address pool › DHCP options | Services ("Additional DHCPd Options"), 1+1, Y | DHCP and DNS, 2+1, Y | 2 | yes |
| 30 | Set PPPoE | Uplink | Setup ("WAN Connection Type"), 1, Y | Network › Interfaces ("Protocol"), 2, Y | 1 | **no** (UI3-02) |
| 31 | Clone the MAC | Uplink › port | Setup › MAC Address Clone, 2, Y | Interfaces › wan › Advanced, 3, Y | 1 | no (Wi-Fi uplink; said plainly) |
| 32 | IPv6 prefix delegation | Next-generation addresses › Public prefix | Setup › IPv6, 2, Y | Network › Interfaces, 2, Y | 1 | refused until the gatekeeper runs (good) |
| 33 | Open an IPv6 pinhole | Door forwarding › IPv6 doors | NAT / QoS, 1, P | Network › Firewall › Traffic Rules (IPv6 pinholes), 3, Y | 1 | refused: no home IPv6 (clear, with link) |
| 34 | Add a forward rule | Gatekeeper › Rules for traffic passing through | Security, 1, P | Network › Firewall › Traffic Rules, 3, Y | 1 | saved; no effect while off (UI3-03) |
| 35 | See dropped packets | Gatekeeper › Turned away lately | Security › Firewall: Log Management, 2, Y | Network › Firewall › Logged drops, 3, P (LuCI: System/Kernel Log) | 1 | yes |
| 36 | Block a country list | Gatekeeper › Downloaded address lists + Lists to turn away | Security, 1, P | Services › banIP, 2, Y | 1 | saved; no effect while off (UI3-03) |
| 37 | Send games over line 2 | Gatekeeper › Roads by port or protocol + Road rules + Road map | Setup › Advanced Routing + Security, 4, N | Services › Policy Routing › Rules by port or protocol, 3, Y | 3 pages | saved (gatekeeper off) |
| 38 | Add a VPN kill switch | Gatekeeper › Roads ... `only wg0` | Setup › Tunnels, 2, N (not there) | Policy Routing › marks, 3, P | 1 (but under Gatekeeper) | saved; no effect while off (UI3-03, UI3-07) |
| 39 | Block a site for one device | Access rules › Sites | Access Restrictions › Website Blocking, 2, Y | Network › Firewall › Traffic Rules, 3, P | 1 | yes (plan) |
| 40 | Turn on DNSSEC | Name lookup › Check signatures | Services ("Validate DNS Replies"), 1, Y | Network › DHCP and DNS, 2, Y | 1 | needs servers listed (clear sentence) |
| 41 | Force DNS | Name lookup › Send every name question | Setup › Networking ("Forced DNS Redirection"), 2, Y | DHCP and DNS, 2, P (LuCI: a redirect rule) | 1 | yes |
| 42 | WireGuard phone + QR | Tunnel › new end; `/tunnel/new-end` | Setup › Tunnels, 2, Y | Status › WireGuard, 2, N | 1 | **no** (UI3-01) |
| 43 | Limit one device's speed | Traffic shaping › Device speed limits | NAT / QoS › QoS, 2, Y | Services › QoS over Nftables, 2, Y | 1 | no (recording) |
| 44 | Wake a PC | Devices › Wake | row "Wake" on status, 1; Administration › WOL, 2, Y | Services › Wake on LAN, 2, Y | 1 | yes (low impact) |
| 45 | This month's traffic | Usage › Traffic by month | Services ("WAN Traffic Counter"), 1, Y | Status › Traffic Monitor, 2, Y | 1 | after a nightly snapshot (link fills it) |
| 46 | Send logs to a syslog server | System › Send the system log to | Services ("System Log"), 1, Y | System › System › Logging, 3, Y | 1 | yes |
| 47 | Add an SSH key | Admin access › SSH keys | Services ("Secure Shell"), 1, Y | System › Administration › SSH-Keys, 2, Y | 1 | no (no SSH server in the recording) |
| 48 | Factory reset | Backup › What to do: Factory reset | Administration › Factory Defaults, 2, Y | System › Backup / Flash Firmware, 2, Y | 1 | not tried (see Could not test) |
| 49 | Switch DNS to DNS over TLS | Name lookup › Way | Services (Dnsmasq part) + Advanced, 2, P | DHCP and DNS + Advanced, 3, P; HTTPS DNS Proxy lands on "Not here" that points to DoT | 2 | yes (handover plan) |

Summary. Tabs: Y 38, P 8, N 3 (12 failover, 37 games over line 2, 38 kill switch). Sidebar: Y 37,
P 10, N 2 (8 and 42, WireGuard). Three tasks cannot be done from any layout because of the UI (8,
30, 42); three more (34, 36, 38) only save rules that do nothing while the gatekeeper is off
(UI3-03); five are blocked by the recordings or the board (11, 31, 43, 47, and 33's missing IPv6).
Every task that a page does offer is at most 3 navigation clicks away in the old layouts (task 37 in tabs: 4) and 1 or
2 in the simple one.

## Safety UX

| Check | Result | Evidence |
|---|---|---|
| Impact before Apply | yes | each step: "low impact: cannot cut anyone off..." / "high impact: could cut someone off..." and "you will notice" |
| What changes, old → new | yes | "Gatekeeper on: off → on"; list fields "lines taken out / lines added"; file diffs with `(hidden)` for secrets (`wpa_passphrase=(hidden)`) |
| Apply refused with a reason | yes | observe mode: "Apply is switched off: wickd runs in observe mode..."; apply mode, gatekeeper off: "apply is off ... turn it on first on the Gatekeeper page" |
| Keep countdown | yes | banner on every page "Keep the change to Gatekeeper? 59 s left", Keep and Undo now, link to the job; `keep.js` counts down, reloads at 0; without JS the number is static |
| Timed undo notice | yes | once per browser: "Your change to Gatekeeper was undone at 10:02:02Z. Why: nobody pressed Keep within 60 seconds ... [Try again on Gatekeeper]" |
| Re-authentication | yes | after 5 minutes, Apply of a high-impact plan opens "Confirm with your password"; a wrong password: "Not applied: That password is not right." tied to the field |
| Agent's high-impact plan | yes, with gaps | banner and status-page line; "Approve and apply"; no decline, agent unnamed (UI3-06) |
| Handover plans explained | mixed | address pool: plain and complete; name lookup: steps labelled "New way (...)"; tunnel: "nothing to run" then stuck (UI3-01); all three under "Changes advanced settings" (UI3-11) |
| One-time secrets | by code only | `/tunnel/new-end`: password again unless fresh, `Cache-Control: no-store`, file removed after showing, journaled without the config; unreachable here (UI3-01) |
| Lock-out warnings | yes | gatekeeper step 2: "If this shuts you out, do nothing: without Keep, the old rules come back"; SSH: "It can only be turned off while a key is in the list" (not testable: no SSH server) |
| Factory reset | clear words | "offers every job's defaults in the waiting room ... Nothing is wiped blindly", and what stays (wickd.json, journal, backups) |
| Gatekeeper-off banner | yes (apply mode) | every page: "no firewall of wick's ... every other high-impact change waits" with a link; but rules saved meanwhile say nothing (UI3-03) |
| Lease/PD/pinhole guards | yes | prefix delegation refused until the gatekeeper runs, with RFC 7084/6092 reason; pinhole refused with a link to IPv6 |

## Customizability

Owner layouts load from `<settings>/layouts/*.json` at start (`server/src/main.rs:757-781`). What
I tried, in a copy of the settings folder:

| File | What it did | Result |
|---|---|---|
| `a-family.json` | sidebar frame, "Kids › Bedtime and blocks" place (access rules, bedtime part of Schedules, blocklist), 27 other items, `home` = devices, access rules, usage, two words | loaded, in the picker, place drawn, home cards right; words not shown (no `follows`) |
| `b-kiosk.json` | 5 jobs only (hides 23) | skipped, warning on every page naming only "uplink" |
| `c-badref.json` | bad section, bad field, bad word key | loaded; broken anchor link; field list ignored silently |
| `d-tabs-override.json` | id `tabs`, one section with all 28 jobs | replaced the DD-WRT layout, no notice; the "Not in wick-router" link disappeared with it |
| `e-onepage.json` | one place holding all 28 jobs | loaded; 28 forms on one page, each its own plan |
| `f-grid.json` | frame `grid` | skipped with a warning; the admin pages kept working (round 2: wickd refused to start) |

So the layout check does catch unreachable jobs, by refusing the file. Layouts now choose the
menu, the old page's parts and their fields, state or settings per place, the home cards and old
words. They cannot hide a job, add a frame, re-theme (theme tokens are compiled in; light, dark,
auto picker), or reorder a job page's cards. See UI3-08.

## Accessibility (WCAG 2.2 AA basics)

From the HTML and CSS; no assistive technology was run.

| Check | Result |
|---|---|
| Landmarks | `header` (banner), `nav aria-label="Tools"`, `nav aria-label="Menu"`, `main id="main"`, `aside aria-label="Waiting for you"` for banners; skip link "Skip to the page" |
| One h1, heading order | one h1 on all 516 fetched pages, no skipped level; exception: the agent-approval banner puts an h2 before the h1 (UI3-06) |
| Titles | per page, from the job's title ("Next-generation addresses · wick-router") |
| Labels | every input has a label, a wrapping label or an `aria-label`; every `label for` and `aria-describedby` target exists; duplicate ids on 9 place pages (UI3-04) |
| Help | `<details class="help">` with `aria-label="Help for <field>"`; notes and units tied by `aria-describedby` |
| Errors | top summary + per-field `aria-invalid` and `aria-describedby` (login, re-auth, forms); gaps in Advanced details and rows (UI3-05) |
| Without JavaScript | everything works: forms, rows editor (3 blank rows a round, line box as fallback), help, menus (`<details>`), layout picker; JS only counts the keep window down |
| Rows editor | `<table aria-label="Fixed addresses">`, `th scope="col"`, each input "hardware address (MAC), row 2", "Remove row 1" checkbox; the field label points to the hidden textarea |
| Current page | `aria-current="page"`, one per menu |
| Tables | `th scope="row"` for state rows (11 on Uplink) |
| QR SVG | no role or name; the config text follows as `<pre>` |
| Graphs | `role="img"`, `aria-label` per SVG; meta refresh (UI3-09) |
| Target size | help "?" 24 × 24 px (the 2.5.8 minimum); tab and menu links about 22.5 px high with 4 px row gaps (pass by the spacing exception); row "Remove" checkboxes default size inside 6 px / 8 px cell padding |
| Phone width | `@media (max-width:720px)`: sidebar becomes one column, padding 12 px; tables in `overflow-x:auto` wrappers; `pre` wraps; long words outside `pre` do not (UI3-10); the sidebar menu folds into `<details>` (only the current section open) |
| Focus | browser default outlines kept (no `outline:none` in the CSS) |
| Theme | light/dark tokens, `prefers-color-scheme` honoured, picker remembers for 365 days |

Contrast (computed from the tokens in `/style.css`):

| Pair | Light | Dark | AA |
|---|---|---|---|
| text on surface / background | 17.72 / 16.12 | 16.12 / 18.10 | pass |
| muted (help, `small`) on surface / background | 6.32 / 5.75 | 6.91 / 7.76 | pass |
| accent (links) on surface / background | 5.17 / 4.70 | 6.97 / 7.83 | pass |
| on-accent on accent (primary button) | 5.17 | 7.83 | pass |
| ok badge on surface | 5.02 | 10.17 | pass |
| warning badge on surface | 6.00 | 10.61 | pass |
| problem text/badge on surface | 6.47 | 6.40 | pass |
| control border on surface / background (1.4.11) | 4.50 / 4.09 | 3.88 / 4.36 | pass (round 2: 1.48) |
| card border on surface | 1.48 | 1.70 | decorative only |
| graph: received `#2b7bd6` / sent `#d9822b` on surface | 4.28 / 2.93 | 4.14 / 6.06 | sent line fails 3:1 in light (UI3-09) |

Visual notes (for the later design pass): pages are long and dense (state cards, form,
declaration, "what was read", whole guide chapter on every page); the "now" tables repeat
"what / setting / expert term / now / value" headers; badges are outline pills only.

## Old-UI mapping: DD-WRT (tabs layout)

8 tabs, 68 items, DD-WRT's order and names. Legend: **M** match (lands on the part that does it),
**P** place (one page with every job's part, old order), **Mv** moved (lands on a related job),
**NH** lands on a "Not here" card with a reason, **X** not planned (on the "Not in wick-router"
list). Totals: P 15, M 26, NH 7, X 20.

| Tab | Sub-tabs and where they land |
|---|---|
| Setup | Basic Setup P (WAN Setup = uplink, Router Name = system, Router IP = home network, DHCP Server = pool, Static DNS = name lookup, ad blocking = blocklist, Time Settings = clock); IPv6 M; IPv6 › 6in4 NH; DDNS M (Hosting › Public name); MAC Address Clone M (on this board: "no port settings"); Optional Settings: MTU M (added sub-tab); VLAN Tagging (WAN port) M (added sub-tab); Advanced Routing P (operating mode = address sharing, static routes = road map, road rules); Switch Config M; Networking P (bridges, VLANs, WAN port, NAT, net isolation, forced DNS, multiple DHCP); Tunnels P (WireGuard, PBR, split DNS, watchdog, failover; no kill switch, WireGuard fields absent here: UI3-01, UI3-07) |
| Wireless | Basic Settings P (radio, client Wi-Fi, guest, Wi-Fi schedule); Virtual Interfaces P (guest Wi-Fi + guest wall); SuperChannel X; WiMAX X; RADIUS M; Wireless Security M; Roaming M; MAC Filter NH (why it keeps nobody out); Advanced Settings P; WDS X; WPS NH |
| Services | Services P (static leases, DHCP client, Dnsmasq with DNSSEC and forced DNS, Dnsmasq IPv6, SSH, WAN traffic counter, system log, NTP server); FreeRADIUS, PPPoE Server, USB, NAS, Hotspot, Nintendo, Milkfish, Ad Blocking X (reasons name the Blocklist and Guest network pages); VPN NH (OpenVPN not planned); SpeedChecker NH |
| Security | Firewall M; Firewall: Log Management M (added sub-tab); VPN Passthrough NH (explains that IPsec and WireGuard pass) |
| Access Restrictions | WAN Access P (devices off the internet, bedtime, blocklist); Website Blocking by URL (one device) M (added sub-tab) |
| NAT / QoS | Port Forwarding M; Port Range Forwarding M; IP Forwarding M (one-to-one); Port Triggering X; UPnP NH; DMZ M; QoS M; P2P X |
| Administration | Management P (admin password, tokens, logins, cron, system); Keep Alive P (scheduled reboot; health-check recovery not built); Sysctl X; Commands Mv (ping, trace, lookup: no shell, said); WOL M; Factory Defaults M; Firmware Upgrade Mv (OS packages, not firmware); Backup M |
| Status | Router P (state); WAN P (state); LAN P (devices, home network); Wireless P (clients, radio, survey); Sputnik X; OpenVPN Mv (tunnel status: Tailscale here); Bandwidth M; Syslog M; Crashlog Mv (system log); Sys Info, Activate, My Page, GPIO I/O, CWMP X |

Old field names next to plain ones: yes, 59 fields ("DD-WRT: WAN Connection Type", "Static DNS
1-3", "Client Lease Time", "Validate DNS Replies (DNSSEC)", "AP Isolation", "Wireless SSID
Broadcast (off)"...). Fields without a DD-WRT word show the expert term instead. Missing where
DD-WRT keeps it: PPPoE in WAN Connection Type (UI3-02), the WireGuard kill switch (UI3-07).

## Old-UI mapping: OpenWrt LuCI (sidebar layout)

6 sections, 144 items, LuCI's order with the common add-on apps. Totals: P 12, M 81, NH 8, X 43.
Sub-items fold under their parent until opened, like LuCI's tabs inside a page.

| Section | Where items land |
|---|---|
| Status | Overview P (system, uplink, devices, radio: state); Routing P (road tables, devices) (LuCI's label is "Routes"); Firewall M (live rules); System Log, Kernel Log M (LuCI lists Kernel Log at the top level); Processes M; Channel Analysis M; Realtime Graphs Load/Bandwidth/Wireless/Connections/Rate M (the live SVG graphs are on `/graphs`, linked from Usage, not from these items); Traffic Monitor ×3 M; WireGuard Mv (tunnel status; Tailscale here); MultiWAN Manager ×5 M; DAWN Mv (roaming); Babeld, xDSL, VRRP, strongSwan, SoftEther X |
| System | System M; Logging M; Administration › Router Password / SSH Access / SSH-Keys / HTTP(S) Access M; Repo Public Keys M; ACL Settings Mv (admin users card); Software Mv (OS packages); Scheduled Tasks M; Attended Sysupgrade ×3 Mv; Backup / Flash Firmware M; Reboot M; Startup, Mount Points, LED, Custom Commands, File Browser/Manager, Advanced Reboot X |
| Services | Chrony P; ACME NH; Dynamic DNS M; Adblock ×7 M; banIP M (gatekeeper address lists); NextDNS Mv; QoS over Nftables M; Travelmate ×4 M; Bandwidth Monitor ×4 M; HTTPS DNS Proxy NH (points to DoT); Policy Routing ×2 M; Watchcat P; Wake on LAN M; AdBlock Fast M; uHTTPd M; UPnP IGD & PCP NH; wifischedule M; Reverse proxy NH; 27 more add-ons X with reasons |
| Network | Interfaces P (lan, wan protocol, wan6 + lan IPv6, DHCP server, firewall zones; no WireGuard interface, no PPPoE protocol: UI3-01, UI3-02); Wireless P; Switch M; Routing P; DHCP and DNS P; Diagnostics M; SQM QoS M; Firewall M with 12 sub-items (General Settings P, Port Forwards M, Traffic Rules P, IPv6 pinholes M, NAT Rules M, IP Sets M, BCP38 M, NAT66 NH, Logged drops M (an added item), Custom Rules X); ModemManager NH; 6in4/6rd NH; Usteer M; MultiWAN Manager ×7 M; QoS M; DAWN, EoIP X |
| VPN | OpenVPN NH; Cloudflare Tunnel, Libreswan, strongSwan X (LuCI puts WireGuard under Network › Interfaces; this layout has it only as Status › WireGuard) |
| Statistics | Graphs P (usage history, system status); Setup X |

Old field names next to plain ones: yes, 73 fields ("OpenWrt: Protocol (DHCP client / Static
address)", "Static Leases", "Lease time", "DNS forwardings", "Rebind protection", "Enable STP").
Missing where LuCI keeps it: PPPoE as a wan protocol (UI3-02), WireGuard peers under Interfaces
(UI3-01).

## Round-2 re-check

| ID | Round 2 | Now | Evidence |
|---|---|---|---|
| UI-01 | jobs in no menu; guest network unreachable | **Fixed** | `also` parts are drawn as place pages with "All of <job>" links; the crawler reached all 28 job pages from each layout's menu; the status page lists all 28 by section |
| UI-02 | old multi-job pages open the first job only | **Fixed** | DD-WRT Basic Setup has WAN, router name, router IP, DHCP, Static DNS, ad blocking, time; LuCI Interfaces has the wan protocol; DHCP and DNS has name lookup; Status Overview has system, uplink, devices, radio; Realtime Graphs › Connections lands on conntrack |
| UI-03 | guide lists break | **Fixed** | continuation lines join the open `<li>` ("Addressing. Automatic means a DHCPv4 client ... the router broadcasts a DISCOVER..."); `<ol start="3">` keeps numbering; one doubtful break left of 39 list ends |
| UI-04 | timed undo silent | **Fixed** | one-time "change undone" banner with time, reason and "Try again" |
| UI-05 | plan shows whole file only | **Fixed** | "What changes" with old → new and per-file diffs, secrets `(hidden)` |
| UI-06 | typed input lost; problem far from field | **Fixed** (new gaps in UI3-05) | form redrawn as typed, problem under each field with `aria-describedby`/`aria-invalid`, links to named pages |
| UI-07 | line languages; devices without actions | **Fixed** | rows editor on every list; Devices rows have Wake, Pause, Fixed address links that fill the right form |
| UI-08 | first page a table of contents | **Fixed** | status page with six state cards, waiting card, journal newest first |
| UI-09 | Way offered on 10 pages, always refused | **Partly fixed** | Way select only on the three jobs with handovers; the tunnel handover leaves the job stuck (UI3-01); other jobs list ways as "available" that cannot be chosen (UI3-02) |
| UI-10 | LuCI layout long, not-planned items in the menu | **Fixed** | not-planned items off the menu, one list with reasons; sections fold; skip link |
| UI-11 | layouts are menu-only; a bad file stops wickd | **Partly fixed** | places, fields, state/settings, home, words; a bad file is skipped with a warning; still no hidden jobs, no new frames, compiled theme (UI3-08) |
| UI-12 | keep banner unnamed, above the h1 | **Fixed** | "Keep the change to Gatekeeper? 59 s left [Open Gatekeeper]", no heading |
| UI-13 | accessibility details | **Fixed** | control borders 4.50:1; skip link; named navs; notes tied; login and re-auth errors tied; one `aria-current`; title from the job title; `th scope="row"`; `autocomplete="current-password"`; the re-auth page no longer links a missing guide anchor (6 such links remain on DD-WRT Management) |
| UI-14 | small detours | **Partly fixed** | result pages link back to the job; "Use" keeps the page and the cookie lasts 365 days; not-planned pages keep the frame; still: ping is a saved setting, restart a checkbox, time zone free text |
| UI-15 | backup stays on the router | **Fixed** (download not exercised) | `/backups` upload form; `GET /backups/{name}` route; glossary says the page downloads a sealed copy |
| UI-16 | words | **Fixed** | simple menu "Wireless network (Wi-Fi)", "Uplink (the internet connection)"; "Devices (1 connected now, 2 more with an address still lent)"; journal newest first without hashes; header "nothing on the machine is changed" |
| UI-17 | old field names one click away | **Fixed** | old names beside labels (59 DD-WRT, 73 OpenWrt), expert terms beside the rest; "SPI" appears on the Gatekeeper page |

## Could not test, and why

- A real browser, screen reader, keyboard focus order and phone rendering: the rules allow curl and
  HTML/CSS only; phone width is judged from the CSS.
- The one-time WireGuard config and its QR page: unreachable on this board (UI3-01); read
  `server/src/new_end.rs` and `qr_svg` instead.
- SSH keys and the SSH lock-out guard: the recording has no SSH server ("not installed").
- Traffic shaping plans (per-device limits, priorities): the recording lacks `modinfo` answers.
- IPv6 pinholes and prefix delegation end to end: no IPv6 on the recorded uplink; only the
  refusals were seen.
- Factory reset: on the simulated machine the Backup job compares recorded files, so it reported
  "defaults already" even after I saved a gatekeeper rule.
- The gatekeeper banner going away after the gatekeeper is on: the simulated machine never reports
  the table as loaded, so the banner stayed after Apply.
- Downloading a backup file: no backup was kept in this run.

## What is genuinely good (verified)

- The plan page: old → new, file diffs with secrets hidden, impact and "you will notice" per step,
  the keep window named before Apply, and a reason whenever Apply is off.
- The keep banner, the one-time undo notice with "Try again", re-authentication on stale logins,
  and the agent's plan waiting behind a banner.
- Place pages that rebuild DD-WRT's and LuCI's multi-job pages part by part, each part with its
  own plan, and old field names beside plain labels.
- The status page answers "is it working" first, with per-device actions that fill other pages'
  forms (Wake, Pause, Fixed address) and a link that fills a nightly Schedules line.
- Refusals that teach: the lease time on NetworkManager 1.46, DNSSEC without servers, prefix
  delegation before the gatekeeper, a pinhole without home IPv6, each with the next step.
- No JavaScript needed anywhere; all text contrast passes AA in both themes; every label and
  description target exists; one h1 per page.
- A bad owner layout no longer stops the admin pages; it is skipped with a sentence on every page.
