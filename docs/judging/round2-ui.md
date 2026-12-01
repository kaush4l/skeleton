# Round 2: UI and support for old UIs

Judge: `ui`, independent; has used DD-WRT and OpenWrt LuCI admin pages for years. Did not write
this project. Read-only on the repo; this file is the only file written there.

## Verdict

| Department | Verdict |
|---|---|
| **UI** | **acceptable** |
| **Support for old UI** | **acceptable** (low end) |

**UI.** The safety path is the best I have seen on a home router UI. Every plan says its impact
and what people will notice before Apply, the keep window counts down on every page with Keep and
Undo now, observe mode says "nothing is changed" in the header of every page, a high-impact Apply
asks for the password again once the login is old, and an agent's high-impact plan waits behind a
clear banner. Every field has plain words, a "?" with the expert term, and a link into a full guide
chapter on the same page. Everything works without JavaScript; text contrast passes WCAG AA in both
palettes; every page has one h1 and no heading skips. It is not yet strong: in the DD-WRT layout 7
of 27 jobs are in no menu and not on the overview (load balancing and health checks among them),
and the guest network page is reachable by no link at all in both old-UI layouts; the guide's
lists break on every page (575 list items in 28 chapters); a change undone by the timer is undone
silently; the plan never says what changes from what; typed input is lost after a problem; and
lists (doors, fixed addresses, rules, timetable) are typed in small line languages with no rows or
per-device actions.

**Support for old UI.** The skeleton is faithful and honest: the tabs layout has DD-WRT's 8 tabs
and 61 sub-tabs in DD-WRT's order with DD-WRT's names; the sidebar has LuCI's sections in LuCI's
order; every one of the 125 job links lands on an anchor the page draws (0 broken, all 153 pages
answer 200); every item wick does not do keeps its place with a one-sentence reason. But the old
pages that held several jobs (DD-WRT Basic Setup; LuCI Interfaces, DHCP and DNS, Status Overview)
open only the first job, because the layouts' `also` lists are never drawn. So a DD-WRT user cannot
reach DNS servers from the menu, and a LuCI user finds the WAN settings only under
Services › Travelmate and DNS servers only under Services › NextDNS. Old field names ("WAN Connection
Type", "SPI firewall") appear nowhere, and expert terms for form fields sit behind the "?" rather
than next to the label.

## Build and environment

| Field | Value |
|---|---|
| Repo, branch, commit | `wick-router`, `dev/firmware`, `7738fa9401ab758c5532351d4664366c83bfdcd9` (checked with `git rev-parse`) |
| Binary | prebuilt `judge-r2/bin/wickd`, SHA-256 `a29091a77b8ba67f6afe247872e56966fb8e0b7de3c28f7bcc320edbb0fe7bcd` (checked) |
| Judge role | `ui` (UI, Support for old UI) |
| Dates (UTC) | 2026-12-01 05:06 to 05:22 (servers), report 05:30 |
| Port 8216 | `--machine simulated --listen 127.0.0.1:8216`, settings in my scratch folder, `mode: apply`, `layout: tabs`, password set with `wickd password` (stdin); later restarted with `tuning: {keep_window_seconds: 45, reauth_window_minutes: 1}`. Logged in with curl, cookies and CSRF kept. |
| Port 8217 | `--machine simulated --dev --listen 127.0.0.1:8217` (observe mode, no login); later restarted with a 4th layout `kids.json` in `<settings>/layouts/` |
| What was run | a crawler over every page in every layout (153 GETs, HTML saved), link and anchor check, reachability check, field and heading extraction, findability paths from the layout JSON, plan/apply/keep/undo/expiry runs, re-authentication, an agent (MCP) high-impact plan and owner approval, token creation through the page, layout and theme switch, a broken and an incomplete layout file, contrast ratios from `core/src/theme.rs` |
| Not run | no browser rendering (rules: curl and HTML/CSS only), no web fetches of DD-WRT or LuCI pages (the comparison uses `docs/parity.md` part 2, which cites the menu sources, plus my own experience) |
| Stopped | both servers stopped at 05:21Z; ports 8216 and 8217 free (`lsof`) |

Saved HTML and scripts: `judge-r2/ui/html/{tabs,sidebar,simple,kids}/`, `judge-r2/ui/*.py` in the
scratch folder. Test password and tokens stayed in `judge-r2/ui/secret/` (mode 700) and are not in
this report.

## Findings, ranked

Counts: **High 2, Medium 9, Low 7.**

### UI-01 (High): jobs that are in no menu, and one page no link reaches

**What happened.** A layout file says, per old menu item, which job it opens (`job`) and which other
jobs that old page also held (`also`). The check that "every layout lists every job" counts `also`
(`packages/router/src/layout.rs:132-139`), but the frame draws only `job` (`server/src/html.rs:499-549`)
and the overview lists only `job` (`server/src/pages.rs:150-171`). Jobs that appear only in `also`
are in no menu and not on the overview.

**Evidence.** Reachability computed from the saved HTML (`reach.py`):

| Layout | Jobs in a menu | Jobs on the overview | Not in any menu | Reachable by no link at all |
|---|---|---|---|---|
| tabs (DD-WRT) | 20 of 27 | 20 | blocklist, guest-network, health-checks, load-balancing, name-lookup, road-map, road-rules | guest-network |
| sidebar (LuCI) | 24 of 27 | 24 | access-rules, guest-network, ipv6 | guest-network |
| simple | 27 of 27 | 27 | none | none |

In the tabs layout, load balancing is reached only by a link on the Uplink page, health checks only
from the Load balancing page, name lookup only from the Diagnostics page. In the sidebar, access
rules are reached only from the Schedules page and IPv6 only from the Home network page. No page
links to the guest network in either old layout.

A 4th layout I wrote (`kids.json`: three menu items, 20 jobs in `also` of one item) loaded without
Rust and passed the check, and those 20 jobs were then in no menu. `docs/parity.md:834-836` says
"the layout draws those sections together on one page"; nothing draws them.

**Why it matters.** The owner asks for "everything in an organised control panel", load balancing
and service monitoring named. In the DD-WRT layout both are invisible. Guest Wi-Fi is one of the
first things people look for.

**Smallest fix.** Draw `also`: on a job page opened from an item, a short "This old page also held:"
row of links (or extra sub-tabs); list every job on the overview whatever the layout. Make
`layout::check` require each job to be a `job` of some item, or have the renderer prove it draws
every `also`. Add a test that walks the drawn menus, not the JSON.

### UI-02 (High): the most common old-UI places land on the wrong job

**What happened.** In both old layouts the multi-job pages open their first job only (UI-01's root
cause), and some jobs were parked under add-on apps.

**Evidence** (`packages/router/layouts/*.json`, landing cards from the saved HTML):

- DD-WRT **Setup › Basic Setup** → Uplink only (`tabs.json:10-21`). DD-WRT keeps Router IP, DHCP
  range, Static DNS and the time zone on that page. Here Router IP is under "Switch Config" and
  "Networking" (which open a "Not here" card about VLANs), the time zone under Status › Router, and
  DNS servers in no menu. The Uplink's own "Name servers" field works only for a fixed address.
- LuCI **Network › Interfaces** → Home network (`sidebar.json`, item "Interfaces", also
  `[uplink, ipv6, address-pool, gatekeeper]`). In LuCI the WAN protocol and WAN DNS live there.
  Here the uplink is reached only by **Services › Travelmate** (an add-on app).
- LuCI **Network › DHCP and DNS** → Address pool, fixed addresses. DNS forwarders are not there;
  name lookup is reached only by **Services › NextDNS** and **Services › HTTPS DNS Proxy** (add-ons).
- LuCI **Status › Overview** → System status only. `docs/parity.md:957` maps it to system, devices,
  uplink and wireless; only the first is drawn, so leases and wireless clients are not on it.
- LuCI **Status › Realtime Graphs › Connections** → Usage "Each connection, since it came up", which
  lists network interfaces. In LuCI "connections" are tracked TCP/UDP flows.

**Why it matters.** "Support for old UI" exists so that a DD-WRT or LuCI user finds things where
they expect them. Changing the WAN and the DNS servers are the two most common router tasks after
Wi-Fi, and both fail the "look there first" test.

**Smallest fix.** Fix UI-01 (draw `also`), then point LuCI Interfaces' WAN at `uplink` and DHCP and
DNS at `name-lookup` as visible sub-items ("Interfaces › WAN", "DHCP and DNS › DNS"); give DD-WRT
Basic Setup sub-links for router IP, DHCP, DNS and time.

### UI-03 (Medium): the guide's lists break on every page

**What happened.** The in-app Markdown renderer treats an indented continuation line of a list
item as a new paragraph (`server/src/html.rs:268-276`). Each wrapped bullet becomes a one-line
bullet plus a stray paragraph, and numbered lists restart at 1 after each break.

**Evidence.** Uplink page, "How it really works": `<li><strong>Addressing.</strong> Automatic means
a DHCPv4 client (RFC 2131): the router</li></ul><p>broadcasts a DISCOVER...`. "Exactly what Apply
does on the board" renders as three items each numbered "1." (`<ol><li>write ...</li></ol><p>...
<ol><li>nmcli connection reload</li>`). Count: 575 list items with continuation lines in all 28
chapters of `docs/manual/`; 539 `</li></ul><p>` breaks and 23 restarted `<ol>` in the 27 job pages.
The unit test only checks one-line items (`html.rs:695-702`).

**Why it matters.** The guide baked into the GUI is one of the project's main promises; on every
page the expert sections read as broken sentences.

**Smallest fix.** In `markdown`, append a line that starts with spaces to the open `<li>`; add a test
with a wrapped bullet and a wrapped numbered item.

### UI-04 (Medium): an undo by the timer is silent

**What happened.** After Apply, nobody pressed Keep. The change was undone on time, but no page
told the owner.

**Evidence.** Applied at 05:11:18Z (keep window 90 s). Journal: `05:12:48Z ... undo, because nobody
pressed Keep within 90 seconds`. The overview fetched at 05:13:02Z and the Wireless page show no
banner or note; the only trace is the journal list at the bottom of the overview. `keep.js` reloads
the page at zero "to show the undo" (`server/src/html.rs:633-635`), but nothing shows it.

**Why it matters.** The owner who looked away comes back to the old settings and no word why; they
may think the change failed or was applied.

**Smallest fix.** After an undo by the timer (or at start after a crash undo), show a one-time card
on the next page: "Your change to Wireless network was undone at 05:12 because nobody pressed Keep.
[See the plan] [Try again]".

### UI-05 (Medium): the plan shows the whole new file, not what changes

**What happened.** Changing the Wi-Fi channel from 149 to 36 gives a plan with 40 lines of
`hostapd.conf` including `channel=36`. The old value never appears; there is no "Channel: 149 → 36"
line and no file diff.

**Evidence.** `/plans/p-b455a133...` page text (saved `apply-plan-wifi.html`); a search for `149`
or `→` finds nothing. Standard E-02 (High) asks for "every file written (with a diff)".

**Why it matters.** The impact sentence is excellent, but the owner must find one changed line in
40 to know the plan does what they asked. For firewall or dnsmasq files that is harder still.

**Smallest fix.** Above the steps, a "What changes" list from the settings (field label: old → new),
and for each written file a unified diff, the whole file behind a "show all" `<details>`.

### UI-06 (Medium): after a problem, what you typed is gone and the problem is far from the field

**What happened.** Problems are shown on a separate plan page. Its link "Back to Door forwarding"
opens a fresh page with an empty form.

**Evidence.** Posted three door lines (one malformed, one with port 70000). The plan page listed four
plain, helpful problems, each tagged `setting: doors` (the field key, not its label "Doors"). Then
`GET /c/door-forwarding` showed `<textarea id="f-doors" name="doors" ...></textarea>` (empty). One
problem says "Give that device a fixed address on the Address pool page first" without a link.

**Why it matters.** Retyping a list after every mistake is the fastest way to lose a user. Screen
reader users also get no programmatic tie between the problem and the field (WCAG 3.3.1, 1.3.1).

**Smallest fix.** When a proposal has problems, draw the job's form again with the typed values and
each problem under its field (`aria-describedby`), and link named pages.

### UI-07 (Medium): lists are typed in line languages; devices have no actions

**What happened.** Every list is a textarea with its own small syntax, and the Devices page is a
read-only table.

**Evidence.** Doors `<name> <tcp|udp|both> <outside port or range> <address>[:<inside port>]`;
fixed addresses `02:00:00:00:00:0d 10.77.0.50 printer`; access rules
`<name> <MAC> always | <name> <MAC> <days> <HH:MM>-<HH:MM>`; timetable
`<name> <days> <HH:MM>[-<HH:MM>] <job> <key>=<value>[/<end value>]` (for example
`wifi-off daily 23:00-07:00 wireless-network on=off/on`); also health checks, routes, road rules,
uplinks, gatekeeper doors (`fields.py` output). 14 of the 27 pages have such a textarea. The
Devices page lists name, address, MAC and lease, with no "pause", "give a fixed address" or "open a
door" per row, so the owner copies MAC addresses by hand into another page.

**Why it matters.** DD-WRT and LuCI both give rows with an Add button and a device picker. A child
or a parent cannot be expected to learn five syntaxes; "pause a device" and "Wi-Fi off at night"
are the two tasks parents do most.

**Smallest fix.** Keep the line format as the expert view, and add a row editor (one row per line,
fields per word, Add and Remove buttons, no JS needed with "Add row" as a submit). On Devices, add
per-row links that open Access rules / Address pool / Door forwarding with the MAC and address
filled in.

### UI-08 (Medium): the first page is a table of contents, not a status page

**What happened.** The overview lists the jobs, each with a "built" badge, then the journal.

**Evidence.** `GET /` (all layouts): every entry carries `<span class="badge ok">built</span>` (all 27
are built, so the badge says nothing). No uplink state, device count, Wi-Fi state, health or
problems. `docs/parity.md:955` maps LuCI's Dashboard to "the simple layout's home: system › status,
devices › list, uplink › status, wireless-network"; the simple layout's home is the same list.

**Why it matters.** DD-WRT opens on Status › Router and LuCI on Status › Overview; owners check
"is it working" first. The owner's bar asks for service monitoring in an organised control panel.

**Smallest fix.** One line of state per job on the overview (already computed by each look: "Uplink:
connected over Wi-Fi", "3 devices", "Health checks: none armed"), problems first; drop the "built"
badge until a job is not built.

### UI-09 (Medium): the "Way" choice is offered on 10 pages and always refused

**What happened.** Address sharing, address pool, backup, name lookup, schedules, tunnel, traffic
shaping, uplink, wireless network and usage show a "Way" select. Any value other than the current
one is refused.

**Evidence.** `POST /c/tunnel way=wireguard-nm` → "Switching to another way needs a handover plan
..., which is not written yet." So "add a WireGuard peer" (Tailscale is the way in use) and "use DNS
over TLS" (a separate way of name lookup) cannot be done from any page. Round 1 CD-05 was answered
with help text only.

**Smallest fix.** Until handover plans exist, draw the way as text ("Done by: Tailscale. Switching
ways: later") and keep the ways card; remove the select.

### UI-10 (Medium): the LuCI layout is long and mostly add-ons and "not here"

**What happened.** The sidebar has 136 items. 44 open a "not planned" page and 23 more land on a
"Not here", "Not yet" or "not built" card. Services alone lists about 55 add-on apps (Aria2, Tor,
Squid, NUT...).

**Evidence.** `landing-sidebar.txt` (counts by `landing.py`). A real LuCI shows an add-on only when
it is installed. "Not planned" items differ from live ones only by grey text
(`nav.menu li.not-planned>a{color:var(--muted)}`, `html.rs:625`): colour alone (WCAG 1.4.1). On a
phone the open section's links come before the page (sidebar first in the DOM, `html.rs:441-442`);
on a Services page that is about 55 links to scroll past.

**Smallest fix.** Hide not-planned items by default (a "show old items wick does not do" toggle, as
DD-WRT hides items by build flag, which parity.md already allows), add a text marker ("not here")
to the ones shown, and put the menu after `<main>` on narrow screens or add a skip link.

### UI-11 (Medium): layouts are data for the menu only

**What happened.** Menus are JSON loaded at run time (built-ins via `include_str!` in
`packages/router/src/layout.rs:31-35`, extra files from `<settings>/layouts/*.json` in
`server/src/main.rs:387-402`). I added a "kids" layout without Rust and it appeared in the picker.
Everything else is compiled in.

**Evidence.** Frame shapes are a closed enum `tabs | sidebar | simple` (`layout.rs:58-66`); a file
with `"frame":"grid"` stopped wickd from starting ("unknown variant `grid`"). Page content order,
which cards and fields a page shows, and the overview are fixed per job in Rust. Theme tokens are
two Rust constants (`core/src/theme.rs:73-101`) and the theme names are hard-coded in the header
(`html.rs:476`). A layout cannot hide a field, choose the landing page, or set labels for fields.
One bad layout file stops the whole admin UI from starting.

**Why it matters.** The owner's bar: "every UI is now just a layout ... hyper-customizable". Today
a layout can rename and reorder the menu, nothing more; a "Ubiquiti-like" dashboard frame or a kids
layout that hides advanced fields needs Rust.

**Smallest fix.** Next steps in order: draw `also` (UI-01); let a layout name its home page and
group cards ("sections" per job); read theme tokens from a JSON file with the same names; skip a
bad layout file with a warning on the System page instead of refusing to start.

### UI-12 (Low): the keep banner does not say which change, and sits above the h1

**Evidence.** Banner on every page while in flight: badge "changes applied", `<h2>Keep them? 84 s
left</h2>`, the sentence, Keep and Undo now. No job name, no link to the plan. The h2 comes before
the page's h1 (heading order). It is otherwise clear and works without JS (the number is static).
**Fix.** "Keep the change to Wireless network? 84 s left [See the plan]", as an `<aside>` with
`role="status"` once (not every second).

### UI-13 (Low): accessibility details

**Evidence and fix, one line each:**

- Input, select, secondary-button and "?" borders: 1.48:1 on cards (light), 1.70:1 (dark); WCAG
  1.4.11 wants 3:1 for component boundaries. Darken `border` for controls only.
- No skip link; two `<nav>`, the header one unnamed. Add "Skip to the page" and `aria-label="Tools"`.
- Format examples ("One per line... For example: ...") and units ("seconds") are not tied to their
  fields. Add `aria-describedby`.
- Login and re-authentication errors are plain text, not tied to the password field, no
  `role="alert"`.
- No `aria-current`; on the Uplink page two tabs are marked current (Basic Setup and MAC Address
  Clone), in the sidebar three (Travelmate items).
- `<title>` is the job id (`ipv6 · wick-router`) while the h1 is "Next-generation addresses"; use the
  title.
- Status tables put the row name in `<td>`; use `<th scope="row">`.
- The re-authentication page's "More in the guide" links to `#guide-your-password`, which that page
  does not have (the only broken in-page link I found).
- "Current password" and "Your password" fields use `autocomplete="new-password"` and the placeholder
  "(unchanged)"; use `current-password` and no placeholder.

### UI-14 (Low): small detours

- Running a ping is saving a setting: Tool + place → "Check and show the plan" → "Save these
  settings" → the result page links to the overview, not back to Diagnostics → open Diagnostics again;
  the ping then runs on every view of the page until changed.
- After Apply, Keep or Undo, the result page offers "Back to the overview", not the job page.
- "Use" (layout and theme) redirects to `/`, losing the page; its cookies have no `Max-Age`, so the
  choice ends with the browser session.
- The time zone is a free-text IANA name with no list; restart is a checkbox inside a settings form.
- Not-planned pages name the page to use ("point-and-click tools are on the Diagnostics page")
  without a link, and point to `docs/parity.md`, a repo file the owner cannot open from the router.
- On not-planned pages, the overview and `/lifecycle`, the tabs frame shows no sub-tabs and no
  current tab, and the sidebar closes every section: the user loses their place.

### UI-15 (Low): backup and restore stay on the router

**Evidence.** Backup page: "downloading it from this page is not built yet"; restore is "Open a
backup to check it" + apply + keep, then "Restore the opened backup" + apply + keep; no upload. The
page says so honestly. DD-WRT and LuCI users expect "download a file" and "restore from a file" on
Administration › Backup and System › Backup / Flash Firmware. **Fix.** A download link for a kept
sealed backup and an upload form feeding the "open" step.

### UI-16 (Low): words

- The simple layout's menu says "Wi-Fi", "Internet connection", "New addresses (IPv6)"; its own
  overview says "Wireless network", "Uplink", "Next-generation addresses" (the glossary's word).
- "Connected devices (3)" counts two devices "not seen now (address still lent)".
- The overview's journal is oldest first; the System page's lists say "newest first". Each journal
  line ends in a 64-hex hash, which is noise for a child (the System page already checks the chain).
- Glossary one-liners differ from the pages': software ("Take the fixes safely ... and have a way
  back" vs "Which programs have fixes waiting..."), backup (glossary mentions wiping, which is not
  built).
- In observe mode the header says "nothing is changed", yet "Save these settings" works for plans
  with nothing to run, and the Admin access forms change `wickd.json`. Say "nothing on the machine is
  changed".

### UI-17 (Low): old field names are only one click away

**Evidence.** Expert terms for form fields are inside each "?" `<details>`; the label shows only the
plain words. Table headings do show both (`<th>what<small>setting</small></th>`). "WAN Connection
Type" and "SPI firewall" appear on no page. **Fix.** Show the expert term in small text after the
label (it is already in the HTML), at least in the tabs and sidebar layouts.

## Page inventory

Every GET page under every layout answered 200: 153 pages (tabs 51 = overview, lifecycle, 27 jobs, 22
not-planned; sidebar 73 = 2 + 27 + 44; simple 29). Unknown job, plan and menu item answer 404.
Every page has exactly one h1 and no heading-level skips (`crawl.json`). All 125 layout links land
on an anchor the page draws. Other page kinds seen: login, plan (steps / problems / nothing to run /
agent approval / "apply is off"), password confirmation, message pages (Done, Not done, Refused,
Not found).

Job pages (simple layout; every page also has "How this job is done", the settings form, "What
this page may read and change" with the exact command patterns, "What was read just now", and the
guide chapter):

| h1 | Path | Cards | Fields basic + advanced | Line-syntax lists | "Not here" items | Guide words |
|---|---|---|---|---|---|---|
| Access rules | `/c/access-rules` | 9 | 1 + 1 | 1 | 2 (in card) | 1230 |
| Address pool | `/c/address-pool` | 8 | 5 + 3 | 1 | 0 | 2392 |
| Address sharing | `/c/address-sharing` | 9 | 4 + 0 | 0 | 4 | 1088 |
| Admin access | `/c/admin-access` | 13 | 3 forms (password, token, settings) | 0 | 0 | 1680 |
| Backup | `/c/backup` | 10 | 5 + 3 | 0 | factory reset "not built yet" | 2367 |
| Blocklist | `/c/blocklist` | 9 | 7 + 4 | 2 | 1 | 1674 |
| Devices | `/c/devices` | 8 | 0 + 3 | 0 | 1 | 884 |
| Diagnostics | `/c/diagnostics` | 9 | 2 + 3 | 0 | 1 | 1047 |
| Door forwarding | `/c/door-forwarding` | 10 | 2 + 2 | 1 | 3 | 1403 |
| Gatekeeper | `/c/gatekeeper` | 12 | 10 + 5 | 1 | 2 | 2272 |
| Guest network | `/c/guest-network` | 9 | 3 + 0 | 0 | 2 | 1157 |
| Health checks | `/c/health-checks` | 8 | 1 + 6 | 1 | recovery, notify: later | 1590 |
| Home network | `/c/home-network` | 11 | 2 + 1 | 0 | 1 | 1246 |
| Hosting | `/c/hosting` | 11 | 5 + 2 | 1 | 2 | 1438 |
| Next-generation addresses | `/c/ipv6` | 10 | 2 + 2 | 0 | 0 | 1398 |
| Load balancing | `/c/load-balancing` | 9 | 2 + 6 | 1 | 0 | 1447 |
| Name lookup | `/c/name-lookup` | 8 | 4 + 6 | 3 | 0 | 1965 |
| Road map | `/c/road-map` | 10 | 1 + 3 | 1 | 0 | 1395 |
| Road rules | `/c/road-rules` | 8 | 1 + 3 | 1 | 0 | 1118 |
| Schedules | `/c/schedules` | 12 | 2 + 2 | 1 | 0 | 2209 |
| Software and updates | `/c/software` | 11 | 3 + 2 | 1 | wickd self-update: later | 1754 |
| System | `/c/system` | 14 | 4 + 2 | 0 | processes: later | 1952 |
| Traffic shaping | `/c/traffic-shaping` | 9 | 3 + 3 | 0 | 2 | 1509 |
| Tunnel | `/c/tunnel` | 11 | 4 + 2 | 1 | 1 | 1664 |
| Uplink | `/c/uplink` | 11 | 9 + 3 | 0 | 1 | 2172 |
| Usage | `/c/usage` | 9 | 3 + 1 | 0 | 2 | 933 |
| Wireless network | `/c/wireless-network` | 9 | 10 + 3 | 0 | 3 | 1944 |

Empty states are honest and plain: "No doors: nobody outside can reach a home device. That is the
safe default.", "No checks yet. Write some in the form below; the guide has examples.", "None: every
device may use the internet at any time." Read failures say what could not be read and why.

## Findability table

Start: the overview after login. Clicks = navigation clicks to the page part that holds the
control (a tab, a sub-tab, opening a sidebar section, an in-page link). Filling the form, "Check and
show the plan", Apply and Keep come after and are the same everywhere (4 clicks). "First?" = would
an old-UI user of that product look there first.

| # | Task | Tabs (DD-WRT) | First? | Sidebar (LuCI) | First? | Simple |
|---|---|---|---|---|---|---|
| 1 | Change the Wi-Fi password | Wireless › Wireless Security (2) | yes | Network › Wireless (2) | yes | Wi-Fi (1) |
| 2 | Channel / width | Wireless (1, Basic Settings) | yes | Network › Wireless (2) | yes | Wi-Fi (1) |
| 3 | See connected devices | Status › LAN or Wireless (2) | yes | Status › Realtime Graphs › Wireless (2) | no: LuCI shows leases on Status › Overview, which here is System only | Who is connected (1) |
| 4 | Fixed address for a device | Services (1, Services › Services) | yes | Network › DHCP and DNS (2) | yes | Addresses (1) |
| 5 | Forward a port to a console | NAT / QoS (1) | yes | Network › Firewall › Port Forwards (2) | yes | Open a door (1) |
| 6 | Block a site for a child at night | Access Restrictions (1): not built (one device's sites) | yes (place) | not in a menu; Schedules › link (3) | no | Who may go online (1): not built |
| 7 | Pause a device's internet | Access Restrictions (1) | yes | not in a menu: System › Scheduled Tasks › "Access rules" link (3) | no (Firewall › Traffic Rules opens the gatekeeper) | Who may go online (1) |
| 8 | Add a WireGuard peer | Setup › Tunnels (2): blocked, way switch refused | yes | Status › WireGuard (2): blocked | partly (LuCI: Network › Interfaces) | Private tunnel (1): blocked |
| 9 | DNS servers / DNS over TLS | not in a menu: Services › SpeedChecker › "Name lookup settings" (3); DoT blocked (way switch) | no (Basic Setup) | Services › NextDNS (2); DoT blocked | no (DHCP and DNS, or Interfaces) | Names (1) |
| 10 | Turn on IPv6 | Setup › IPv6 (2) | yes | not in a menu: Network › Interfaces › "IPv6 at home" (3) | partly | New addresses (IPv6) (1) |
| 11 | Prioritise video calls | NAT / QoS › QoS (2): CAKE line speeds; classes not built | yes | Network › SQM QoS (2) | yes | Smooth calls (1) |
| 12 | Second uplink for failover | not in a menu: Setup › "See load balancing" (2) | n/a (DD-WRT has none) | Network › MultiWAN Manager › Interface (2) | yes | Two connections (1) |
| 13 | Which uplink is in use | Status › WAN (2) | yes | Status › MultiWAN Manager (2) | yes | Internet connection (1) |
| 14 | Check service health | not in a menu: Setup › "See load balancing" › "Health checks" (3) | no (Keep Alive opens Schedules) | Status › MultiWAN Manager › Status (2) or Services › Watchcat (2) | partly | Is it working? (1) |
| 15 | Traffic per device | Status › Bandwidth (2), then turn on "Count each device" | yes | Status › Realtime Graphs › Rate (2) | yes | Usage (1) |
| 16 | Change the admin password | Administration (1) | yes | System › Administration › Router Password (2) | yes | Who may change it (1) |
| 17 | Read-only agent token | Administration (1), scroll to Agent tokens | n/a | System › Router Password (2), scroll | n/a | Who may change it (1) |
| 18 | Back up settings | Administration › Backup (2): kept on the router, no download | yes | System › Backup / Flash Firmware (2) | yes | Backup (1) |
| 19 | Restore settings | Administration › Backup (2): two plans, no upload | yes (place) | same (2) | yes (place) | Backup (1) |
| 20 | Update software | Administration › Firmware Upgrade (2): apt packages | yes (place) | System › Attended Sysupgrade (2) | partly (System › Software opens "What each way needs") | Updates (1) |
| 21 | Set the time zone | Status (1, Router), form below; free text | no (Basic Setup) | System › System (2) | yes | The router (1) |
| 22 | Wi-Fi off at night | Administration › Keep Alive (2), then "Wi-Fi at night"; typed timetable line | no (Wireless › Advanced, which has no link to Schedules) | Services › wifischedule (2) | yes (add-on) | Bedtime (1) |
| 23 | Run a ping | Services › SpeedChecker (2) lands on "Not here"; Tool form below; 2 submits | no (Administration › Commands is "not planned", no link) | Network › Diagnostics (2) | yes | Find a problem (1) |
| 24 | Read the logs | Status › Syslog (2) | yes | Status › System Log (2) | yes | The router (1), scroll |
| 25 | Undo the last change | banner "Undo now" on every page during the keep window (0); after Keep: no undo, only new settings | n/a | same | n/a | same |

Summary: the simple layout reaches every task in 1 click. In the tabs layout 6 tasks are not in the
menu or start somewhere a DD-WRT user would not look (6, 9, 12, 14, 21-23 partly); in the sidebar 5
(3, 6, 7, 9, 10). Four tasks cannot be completed on this board whatever the layout: 6 (sites for one
device: not built), 8 (WireGuard: way switch), 9 DoT part (way switch), and backup download / file
restore (not built).

## Safety UX

Tested on 8216 (apply mode, logged in) and 8217 (observe mode).

| Question | Answer | Evidence |
|---|---|---|
| Impact shown before Apply? | **Yes, very well.** Each step: a sentence, a "high impact" badge with "could cut someone off or open the router up", a "you will notice" line ("Wi-Fi devices drop for about 5 s while the access point restarts"), the exact commands, and the undo commands. A home network move says "If you reach this page at 10.77.0.1, you are cut off ... add 10.88.0.1 there first or come back through Tailscale". | plan pages `apply-plan-wifi.html`, `obs-home-plan.html` |
| What changes, old → new? | **No.** Whole new file only (UI-05). | |
| Keep window before Apply? | Yes: "After Apply you have 90 seconds (the keep window) to press Keep. If you don't, every step is undone." With `keep_window_seconds: 45` the page and the journal said 45. | plan pages; journal `undo, because nobody pressed Keep within 45 seconds` |
| Countdown visible and understandable? | Yes. Banner on every page: "changes applied · Keep them? 84 s left · If nobody presses Keep before the time runs out, every step is undone and the machine goes back to how it was. [Keep] [Undo now]". `keep.js` counts down; without JS the number is the value when drawn. Does not name the change (UI-12). | `apply-devices-inflight.html` |
| Automatic undo works? | Yes, on time: applied 05:11:18Z, undone 05:12:48Z (90 s). But silent (UI-04). | journal |
| Undo easy to find? | Yes during the window ("Undo now" on every page). After Keep there is no undo or revert; the journal has no action. | button list across pages |
| Observe mode obvious? | Yes. Header badge "observe mode: nothing is changed" on every page; the plan page replaces Apply with "apply is off: wickd runs in observe mode, so it looks and plans but changes nothing", and how to turn it on. Small wording gap (UI-16). | `obs-plan.html`, `obs-apply.html` |
| Password again for high impact? | Yes. With `reauth_window_minutes: 1`, Apply at 05:17:36Z showed "Confirm with your password · Is it you? This plan is high impact..."; a wrong password said "That password is not right." and did not apply; the right one applied. | `apply-reauth*.html` |
| Agent's high-impact plan | Waits: MCP `apply` answered "is high impact, so it did not run. It waits for the owner to approve it". Every page then showed "waiting for you · An agent asks to change Wireless network · Read the plan"; the plan page offers "Approve and apply". | `apply-approval-banner.html`, `apply-agent-plan.html` |
| Token creation | Asks the password; the token is shown once with how agents send it; listed with name, first characters, scope and date; a Revoke form is there. | `token-made.html` (value not kept here) |

## Customizability

- **Layouts are data**, loaded at run time: built-ins compiled from `packages/router/layouts/*.json`,
  plus any `<settings>/layouts/*.json` (a file with the same id replaces a built-in). Verified: my
  `kids.json` (sidebar frame, 3 sections, a not-planned "Fax machine" item) appeared in the picker,
  its menu drew, and `/old/kids/7` showed its reason. No Rust needed.
- **Checks on a layout file**: lower-case id; each item names a job or a reason, not both; unknown
  keys refused; every job listed (but `also` counts, UI-01). A bad file stops wickd at start with a
  clear sentence (`broken.json: The layout kids2 does not list "backup"; every layout lists every
  job.`).
- **What a layout cannot do**: new frame shapes (enum of 3), page content, field order or hiding,
  the home page, field labels, theme. See UI-11.
- **Style tokens are centralised**: 10 colours per palette and 10 sizes in `core/src/theme.rs`, turned
  into CSS variables by `html::stylesheet` (`html.rs:553-591`); the rules read only `var(...)` for
  colour. Some sizes are still literal in the rules (`240px` sidebar, `8px` radius on inputs and
  buttons, `24px` help circle, `720px` breakpoint). Tokens are Rust constants, two palettes; a third
  theme needs Rust in two files.
- **Switching** layout and theme: a plain form (no JS), stored in browser session cookies; the
  default layout is `layout` in `wickd.json`.

## Accessibility (WCAG 2.2 AA basics, from the HTML and CSS)

| Check | Result | Evidence |
|---|---|---|
| `lang`, viewport meta | Pass | `<html lang="en">`, `width=device-width, initial-scale=1` |
| Landmarks | Pass, minor | `header`, `nav aria-label="Menu"`, unnamed header `nav`, `main`; no skip link |
| One h1, heading order | Pass on all 153 pages; the keep banner's h2 precedes the h1 while a change is in flight | `crawl.json` |
| Labels tied to inputs | Pass | every field `<label for="f-...">`; layout/theme selects wrapped in `<label>` |
| Help per field | Pass | `<details class="help"><summary aria-label="Help for X">?</summary>` |
| Instructions and errors tied to fields | Fail (minor) | examples, units and problems not referenced by `aria-describedby`; problems on another page (UI-06) |
| Works without JavaScript | Pass | CSP `script-src 'self'`; only `/keep.js` (countdown); every action is a form POST; menus are `<details>` |
| Focus visible | Pass (browser default; no `outline:none` in the CSS) | `html.rs:593-631` |
| Focus order | Pass, long | header tools, then the menu (up to ~55 links in an open sidebar section), then main |
| Status not by colour alone | Pass for badges (text: "in use", "problem"); Fail for not-planned menu items (grey only) | UI-10 |
| Target size (2.5.8) | Likely pass: links ~22.5 px tall with ≥4 px gaps (spacing rule), buttons ~35 px, help circle exactly 24 px; checkboxes are browser default with a `for` label | CSS; not rendered |
| Phone width | Likely pass: no fixed page widths; sidebar collapses under 720 px; tables in `overflow-x:auto` wrappers; `pre` wraps | CSS; not rendered |
| Text contrast | Pass (table) | computed from `core/src/theme.rs` |
| Component boundaries (1.4.11) | Fail | border 1.34–1.91:1 |

Contrast ratios (WCAG relative luminance):

| Token | Light on background `#f4f4f5` | Light on card `#ffffff` | Dark on background `#09090b` | Dark on card `#18181b` |
|---|---|---|---|---|
| text | 16.12 | 17.72 | 18.10 | 16.12 |
| muted (help, expert terms, not-planned items) | 5.75 | 6.32 | 7.76 | 6.91 |
| accent (links, current item) | 4.70 | 5.17 | 7.83 | 6.97 |
| ok badge | 4.56 | 5.02 | 11.42 | 10.17 |
| warning badge | 5.46 | 6.00 | 11.92 | 10.61 |
| problem badge | 5.89 | 6.47 | 7.19 | 6.40 |
| border (inputs, buttons, cards) | 1.34 | 1.48 | 1.91 | 1.70 |
| on-accent on accent (primary button) | 5.17 | | 7.83 | |

All text passes 4.5:1 (the light "ok" badge only just, 4.56 on the page background). Borders fail 3:1.

## Language

- **Plain words with the expert term beside them** is done well and consistently: each page's h1 is
  plain ("Door forwarding") with a muted expert line ("Port forwarding (DNAT), DMZ host, NAT
  loopback"); every table heading carries both (`what` / `setting`); every field's "?" holds the
  expert term ("Fixed addresses" → "static leases (dhcp-host)", "Everything else to one device" →
  "DMZ host"). The guide opens each chapter with a story a child can follow ("The home network is a
  quiet street ... The uplink is the road from that street to the rest of the world").
- **Glossary consistency**: page titles match `GLOSSARY.md` (uplink, gatekeeper, door, road map, road
  rules, next-generation addresses, fixed address, health checks). Drift: UI-16.
- **For a child** the plain words are mostly good but the pages are long and the expert cards ("What
  this page may read and change on the machine", raw command patterns, "What was read just now")
  sit above the guide on every page. Visual design is out of scope now; for the design pass, those
  cards could fold into `<details>`.
- **For an old-UI user**: see UI-17 (old names hidden behind "?").

## Old-UI mapping: DD-WRT (tabs layout)

Source of the real menu: `docs/parity.md` 2.1 (DD-WRT `menu.c` at `4590aab`). "Match" = lands on a
working section for the same thing; "partial" = right place, part of the old page; "moved" = a
different job than the old page; "not here" = an honest "Not here"/"not built" card; "not planned"
= its own reason page.

| DD-WRT item | Lands on | Result |
|---|---|---|
| Setup › Basic Setup | Uplink › "The road to the internet now" | partial: router IP, DHCP, DNS, time not drawn (UI-02) |
| Setup › IPv6 | Next-generation addresses › IPv6 from the uplink | match |
| Setup › DDNS | Hosting › Public name | match |
| Setup › MAC Address Clone | Uplink › Not here | not here |
| Setup › Advanced Routing | Address sharing › Sharing now | partial: routes and policies (road map, road rules) not in the menu |
| Setup › Switch Config | Home network › Not here (VLANs) | not here |
| Setup › Networking | Home network › Not here (VLANs) | not here; bridging, ports not drawn |
| Setup › Tunnels | Tunnel › The other ends | match (WireGuard blocked on this board: way switch) |
| Wireless › Basic Settings | Wireless › On the air now | match |
| Wireless › SuperChannel, WiMAX, RADIUS, WDS | reason pages | not planned |
| Wireless › Wireless Security | Wireless › Settings | match |
| Wireless › Roaming | Wireless › Not here | not here |
| Wireless › MAC Filter | Wireless › Not here (not offered, with why) | not here |
| Wireless › Advanced Settings | Wireless › Settings (advanced fields) | match; radio time restrictions not linked |
| Services › Services | Address pool › Fixed addresses | partial: static leases only |
| Services › FreeRADIUS, PPPoE Server, USB, NAS, Hotspot, Nintendo, Milkfish | reason pages | not planned |
| Services › Ad Blocking | reason page ("blocking ads by name is the Blocklist page") | not planned; the Blocklist page is in no tabs menu |
| Services › VPN | Tunnel › Not here (OpenVPN) | not here |
| Services › SpeedChecker | Diagnostics › Not here (speed test) | not here |
| Security › Firewall | Gatekeeper › Is the gatekeeper on? | match ("SPI" not named) |
| Security › VPN Passthrough | Address sharing › Not here (helpers) | not here |
| Access Restrictions › WAN Access | Access rules › Devices off the internet | match; URL blocking not built |
| NAT / QoS › Port Forwarding | Door forwarding › Doors | match |
| NAT / QoS › Port Range Forwarding | Door forwarding › Doors | match |
| NAT / QoS › IP Forwarding | Address sharing › Not here (1:1 NAT later) | not here |
| NAT / QoS › Port Triggering, P2P | reason pages | not planned |
| NAT / QoS › UPnP | Door forwarding › Not here (not planned, with why) | not here |
| NAT / QoS › DMZ | Door forwarding › Doors (DMZ field) | match |
| NAT / QoS › QoS | Traffic shaping › The line now | match (priority classes not built) |
| Administration › Management | Admin access › Admin password | match |
| Administration › Keep Alive | Schedules › Restart on a timetable | match (watchdog → health checks not linked) |
| Administration › Sysctl, Commands | reason pages | not planned (Commands names Diagnostics without a link) |
| Administration › WOL | Devices › Not here | not here |
| Administration › Factory Defaults | Backup › Factory reset "not built yet" | not here |
| Administration › Firmware Upgrade | Software › Updates waiting | moved: package updates, not a firmware image |
| Administration › Backup | Backup › Make a backup | partial: no download, no upload |
| Status › Router | System › How the router is doing | match |
| Status › WAN | Uplink › The road to the internet now | match |
| Status › LAN | Devices › Connected devices | match |
| Status › Wireless | Devices › Connected devices | match |
| Status › OpenVPN | Tunnel › The tunnel now (Tailscale) | moved |
| Status › Bandwidth | Usage › Each connection | match (no graphs, no history) |
| Status › Syslog | System › System log | match |
| Status › Crashlog | System › System log | partial (no previous boot) |
| Status › Sputnik, Sys Info, Activate, My Page, GPIO I/O, CWMP | reason pages | not planned |
| (DD-WRT Basic Setup's DNS, Advanced Routing's tables, Tunnels' failover and watchdog) | name lookup, road map, road rules, load balancing, health checks | **missing from the menu** (UI-01) |

Totals over 61 sub-tabs: 22 not planned, 12 not here or not built, 27 lead to working content (of
which about 8 partial or moved).

## Old-UI mapping: OpenWrt LuCI (sidebar layout)

Source: `docs/parity.md` 2.2 (LuCI 24.10 `menu.d`). Core LuCI items first, then the add-ons people
use most.

| LuCI item | Lands on | Result |
|---|---|---|
| Status › Overview | System › How the router is doing | partial: no leases, uplink, wireless (UI-02) |
| Status › Routing | Road map › tables | match |
| Status › Firewall | Gatekeeper › its rules as they run | match |
| Status › System Log / Kernel Log | System › System log | match / partial (one list) |
| Status › Processes | System: "planned for later" | not here |
| Status › Channel Analysis | Wireless › Not here | not here |
| Status › Realtime Graphs › Load / Bandwidth / Wireless | System status / Usage / Devices (numbers, no graphs) | partial |
| Status › Realtime Graphs › Connections | Usage › Each connection (interfaces) | moved: word clash (UI-02) |
| System › System | System › Its name (time zone in the same form) | match |
| System › Administration › Router Password | Admin access › Admin password | match |
| System › Administration › SSH Access, SSH-Keys | Admin access › SSH (shows, changes nothing) | partial |
| System › Administration › HTTP(S) Access | Admin access › HTTPS "Not built yet" | not here |
| System › Administration › Repo Public Keys | Software › Where programs come from | match |
| System › Software | Software › What each way needs | moved (updates are another anchor) |
| System › Startup, Mount Points, LED Configuration | reason pages | not planned |
| System › Scheduled Tasks | Schedules › Timetable | match (not cron syntax) |
| System › Backup / Flash Firmware | Backup › Make a backup | partial (no download, upload or flash) |
| System › Reboot | System › Restart (checkbox + plan) | match |
| Network › Interfaces | Home network (top) | partial: WAN, IPv6, DHCP, zone not drawn (UI-02) |
| Network › Wireless | Wireless network (top) | match; guest Wi-Fi not reachable |
| Network › Switch | Home network › Not here | not here |
| Network › Routing | Road map › roads you added | match |
| Network › DHCP and DNS | Address pool › Fixed addresses | partial: DNS not there (UI-02) |
| Network › Diagnostics | Diagnostics › Tool | match |
| Network › Firewall › General Settings | Gatekeeper › Zones | match |
| Network › Firewall › Port Forwards | Door forwarding › Doors | match |
| Network › Firewall › Traffic Rules | Gatekeeper › Doors | partial: per-device and timed rules (access rules) not linked |
| Network › Firewall › NAT Rules, IP Sets | Not here cards | not here |
| Network › Firewall › Custom Rules | reason page | not planned |
| Log out | header button "Log out" | moved |
| (WAN protocol, WAN DNS, LAN DNS forwarders) | uplink, name lookup | **missing from core places**; only via Services › Travelmate and Services › NextDNS / HTTPS DNS Proxy |
| Network › SQM QoS (add-on) | Traffic shaping › The line now | match |
| Network › MultiWAN Manager and sub-items (add-on) | Load balancing / Health checks | match |
| Status › WireGuard (add-on) | Tunnel › The tunnel now | match (LuCI's peers live under Interfaces) |
| Services › Adblock and sub-items | Blocklist | match |
| Services › Dynamic DNS | Hosting › Public name | match |
| Services › wifischedule | Schedules › Wi-Fi at night | match |
| Services › Watchcat | Health checks › How up and down are decided | partial (recovery not built) |
| Services › Bandwidth Monitor | Usage | partial (no history) |
| Services › Wake on LAN, UPnP IGD & PCP, ACME, Reverse proxy | Not here cards | not here |
| VPN › OpenVPN | Tunnel › Not here | not here |
| Statistics › Graphs | Usage › Not yet | not here |

Totals over 136 items: 44 not planned, 23 not here or not built, 69 lead to working content. One
item is listed twice in `sidebar.json` ("Network Shares", lines 433 and 461).

**Field names an old-UI user knows:**

| Old name (product) | Here: label | Expert term shown (in "?") | Result |
|---|---|---|---|
| WAN Connection Type (DD-WRT) / Protocol (LuCI) | How the uplink gets its address | IPv4 method: DHCP client (auto) or static (manual) | old name absent |
| Static DNS (DD-WRT) / DNS forwardings (LuCI) | Name servers to ask | upstream resolvers (dnsmasq server=, ...) | old name absent; page hard to reach |
| Local IP Address (DD-WRT) | Router address and network size | LAN IPv4 address with prefix length | match |
| Start IP / Maximum DHCP Users / Lease Time | First / Last address to lend; How long an address is lent | dynamic range start/end; lease time | match (count → last address) |
| Static Leases | Fixed addresses | static leases (dhcp-host) | match |
| Wireless Network Name (SSID) | Network name | SSID | match |
| WPA Shared Key / Key | Password | WPA passphrase | match |
| Channel Width | Channel width | 20/40/80 MHz (HT40, VHT80/HE80) | match |
| Port (Range) Forwarding / Port Forwards | Doors | port forwards: <name> <tcp\|udp\|both> ... | match (the word "door") |
| DMZ | Everything else to one device | DMZ host | match |
| SPI Firewall | Gatekeeper on | load table inet wick_gatekeeper | old name absent |
| Block WAN requests (ping) | Answer pings from the internet | accept ICMP echo-request on the uplink | match |
| Firewall Zones (LuCI) | Zones card; Home/Uplink/Tunnel/Guest connections | zone home: input accept; ... | match |
| Masquerading (LuCI) | Share the uplink's address | masquerade (source NAT) | match |
| Time Zone | Time zone (free text) | IANA time zone | match (no list) |
| Cron / Scheduled Tasks | Timetable | timed changes: <name> <days> ... | match (own syntax) |

## Round-1 re-check

Round 1 had no UI judge. These are the round-1 findings that touch pages, layouts, anchors or the
lifecycle page (`docs/judging/round1-blackbox.md`, `docs/judging/round1-code.md`).

| Round-1 ID | What it was | Status | Evidence |
|---|---|---|---|
| CD-02 | Lifecycle view function/file rows typed by hand, drifted | **Fixed** | `/lifecycle` shows `Field::accept` under `core/src/field.rs` (was wrongly `concept.rs`); six stages drawn from one list |
| CD-03 | Plan page and journal said "90 seconds" whatever the keep window | **Fixed** | with `keep_window_seconds: 45`: plan page "you have 45 seconds", journal "nobody pressed Keep within 45 seconds" |
| CD-05 | Form offers a "Way" choice that is always refused | **Partly fixed** | help text now says switching is not written; the select is still on 10 pages and refused (UI-09) |
| CD-12 | "Stage" meant two things | **Fixed** (page side) | `/lifecycle` headings: 1. Look ... 6. Keep or undo |
| CD-17 | A second, position-inserted approval UI | **Fixed** (as seen) | one approval path: banner "waiting for you" on every page, plan page "Approve and apply" |
| BB-18-1 | Unknown job/plan answered 200 "Not found"; HEAD 405 | **Partly fixed** | `/c/nope`, `/plans/x`, `/old/tabs/999` → 404; `HEAD /` → 405 still |
| BB-16-1 | No re-authentication before high-impact actions; no TLS | **Partly fixed** | re-authentication works (password page, wrong password refused); HTTPS card "Not built yet" |
| BB-03-1 | One token, no list or revocation | **Partly fixed** (UI part fixed) | Admin access lists named tokens with scope and date, makes them (password asked, shown once) and has a Revoke form; no expiry |
| BB-15-1 (UI part) | "No filterable journal view yet" | **Not fixed** | overview and System show the newest lines only; no filter |
| BB "could not test": no password-change page | page missing in round 1 | **Fixed** | Admin access › "Change the password" (current, new, again) |
| BB "features not built" (gatekeeper, doors, DMZ, diagnostics, backup, admin access, software) | pages said "not built" | **Fixed** (built) | all 27 job pages built and drawn |

## Could not test, and why

- **Rendering in a browser** (layout at phone width, focus ring, real target sizes, dark mode look):
  the rules say curl and HTML/CSS only. Judgements marked "likely" come from the CSS.
- **Screen reader behaviour**: no assistive technology run; checks are from the markup.
- **What a real board does** after Apply (Wi-Fi dropping, being cut off by an address change):
  simulated machine only.
- **A 100 000-line blocklist on the plan page** (round 1 dry-run gap 4): the simulated board has no
  downloaded list, and "Use the downloaded lists now" with a fetch in the same plan is refused.
- **The live DD-WRT and LuCI menus**: I compared with `docs/parity.md` part 2 and my own experience,
  without fetching the wiki pages.

## What is genuinely good (verified)

- The change path: impact badge, a "you will notice" sentence, exact commands and undo shown before
  Apply; the keep window on every page with Keep and Undo now; undo on time; observe mode stated in
  the header of every page and on the plan.
- Re-authentication for a high-impact Apply and an agent's plan waiting behind an owner banner.
- A guide chapter on every job page and a "?" on every field that links to its heading.
- Honest gaps: every not-built part has a sentence on the page where an old menu would send you,
  and the guest network page lists the five things a guest network takes and which are missing.
- Problems are plain and specific ("Line 3: "70000" is not a door number from 1 to 65535.").
- Works fully without JavaScript; strict CSP; one h1 per page; labels on every field; text contrast
  passes AA in both palettes.
- Layouts are real data: a fourth layout loads from the settings folder with no Rust.
- 153 pages, 0 errors, 0 broken layout anchors.
