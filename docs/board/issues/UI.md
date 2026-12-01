# UI: the use department, round 4 (2ee50c7)

**Verdict.** A person can do most single-page tasks well: every page has one `h1`, a working skip
link, labelled fields, visible focus, help tied to its field, reflow at 200 % with no sideways page
scroll, reduced motion respected, and problems that say what to do and link the page that fixes
them. Wi-Fi name and password, the best channel ("Plan the move to channel 157 at 20 MHz": two
clicks to a plan), switching layout and theme, `/concepts`, "This board" and turning down an
agent's plan (UI3-06 is fixed) all work. What fails people is the **task that spans pages**: the
first ad-block list a person picks is refused with default limits; opening one port on the
out-of-box router takes six plans; ad block says "Kept" before anything is blocked; and the Apply
result page is a POST answer, so reload, a double click and the keep timer's own reload all show
"Not done: there is no plan with that id". On the laptop showcase the README invites people to use,
the gatekeeper, port forwarding and backup tasks cannot be finished at all. The Simple layout meets
AA contrast and touch sizes; the Tabs and Side menu skins do not on a phone.

## What was covered

| What | Count |
|---|---|
| Server runs (simulated, 127.0.0.1:8334): without `--dev` (login, pause, logout), `--dev --mode apply` | 4 starts, all stopped by PID |
| Pages opened in the headless browser (3 layouts x 1280 px, 390 px, 200 % zoom x 16 pages, plus task walks) | about 290 |
| DOM audits (h1, heading order, landmarks, labels, `th` scope, picture names, live regions, sideways scroll, target sizes) | 144 page views |
| Contrast runs (rendered pixels, 6 pages x 3 layouts x light/dark x desk/phone) | 72 views, 15,900 text runs |
| Keyboard walks (tab order, focus ring, skip link, sheet, focus under fixed bars) | 8 |
| Plans made and read; applied; kept; undone; left to run out | 22; 11; 9; 2; 1 |
| Form posts (curl and browser), MCP calls | about 60; 6 |
| Tasks walked | 13 of 13 (9 to the end; 2, 4, 10 blocked on the showcase, see UI-4) |
| Code and docs read | README, GLOSSARY, `round3-ui.md`, 9 `swarm-*.md`, `INTEGRATION-LIST.md`, `core/src/screen.rs`, `server/src/pages.rs`, `keep.js`, `style.css`, 2 skins, 3 layouts, backup and channel-plan code |
| Screenshots | 180 (in `board/ui/shots/`) |

## Tickets

| id | severity | kind | title |
|---|---|---|---|
| UI-1 | High | bug | Turning on ad block with the first list (StevenBlack) is refused with the default limits |
| UI-2 | High | bug | The Apply result is a POST page: reload, a double click and the keep timer's reload say "Not done" |
| UI-3 | High | gap | Opening one port takes six plans on the out-of-box router; a guest network four pages; no guided path |
| UI-4 | Medium | bug | On the laptop showcase the gatekeeper, port forwarding and backup tasks cannot be finished |
| UI-5 | Medium | bug | Bringing back a backup from a file answers about "the backup pasted", with a parser message, on a plan page |
| UI-6 | Medium | bug | The Backup page sends people to a control that does not exist ("Show this backup as text") |
| UI-7 | Medium | bug | Contrast below AA in the skins: Side menu green badges 2.98:1, Tabs tab names 4.43:1 (WCAG 1.4.3) |
| UI-8 | Medium | bug | Tabs and Side menu header controls are 16-22 px tall on a phone (WCAG 2.5.8) |
| UI-9 | Medium | bug | A Wi-Fi password change is missing from the plan's "What changes" table |
| UI-10 | Medium | bug | Ad block says "Kept. The new settings are saved." while nothing is blocked; a second Apply is needed |
| UI-11 | Low | bug | After logging in, the page asked for is lost; logging out says nothing |
| UI-12 | Low | bug | DD-WRT import: "6 job(s) have a plan" when 5 have only problems; Back loses the pasted text |
| UI-13 | Low | bug | "On this page" on Wireless network has three links all named "Settings" (WCAG 2.4.6) |
| UI-14 | Low | bug | One word for two things and two words for one: Shield/Shields, Safety rules/Hardening presets |
| UI-15 | Low | bug | The "Layout and theme" sheet does not close with Escape |
| UI-16 | Low | bug | Door forwarding: a bad address marks all four cells, calls the row a "Line", and protocol is free text |
| UI-17 | Low | gap | A device row has no "skip ad block" or "open a door"; people type hardware addresses by hand |
| UI-18 | Low | bug | Moving the address pool to its own dnsmasq starts with an empty range, then refuses it |
| UI-19 | Low | bug | After the owner turns a plan down, the agent is told the plan was "applied, replaced or too old" |
| UI-20 | Low | bug | "How a change happens" is 27 px wider than a 390 px phone (WCAG 1.4.10) |

### UI-1 · High · Turning on ad block with the first list (StevenBlack) is refused with the default limits
- **Kind:** bug
- **Where:** Blocklist (`/c/blocklist`), task 5; the default of `most_list_text_kib`
- **Seen:** switch on "Use StevenBlack unified hosts (ads and malware)" (the first list, the one a
  person looking for ad block picks), nothing else, "Check and show the plan". Answer: "Problems:
  nothing was planned ... The chosen lists come to about 2403 KiB of text, more than wickd may hold
  while it builds the blocklist (2048 KiB, Most list text held) ... Choose fewer or smaller lists,
  or raise that limit knowing the cost." No field is marked `aria-invalid` (count 0) and the problem
  has no "at ..." line; the limit it names sits closed under Advanced details.
- **Expected:** the shipped defaults let every list the page offers be chosen on its own (the
  page's own help says "Usually about 80616 names (2403 KiB)"); a problem is shown at the field it
  is about (round 3 UI3-05; WCAG 3.3.1).
- **To see it:** 1. `wickd --machine simulated --dev`. 2. Blocklist, switch on StevenBlack only.
  3. Check and show the plan.
- **Smallest fix:** raise the default of "Most list text held" above the largest offered list (or
  mark lists that need a higher limit in their label), and tie the problem to that field, opening
  Advanced details.
- **Checks when fixed:** a test that, with defaults, proposing each offered list alone gives a plan.

### UI-2 · High · The Apply result is a POST page: reload, a double click and the keep timer's reload say "Not done"
- **Kind:** bug
- **Where:** `POST /plans/{id}/apply` answers 200 with the page (no redirect); `/keep.js` calls
  `location.reload()` when the count reaches 0; also `/keep`, `/undo`, `/plans/{id}/decline`
- **Seen:** (a) Keep timer: applied a Time server plan and waited 95 s. Navigation log:
  `POST .../apply`, then a second `POST .../apply` from the timer's reload. The page then reads
  h1 "Not done", "change undone ... nobody pressed Keep" **and** "not done: There is no plan with
  that id: it was applied, replaced by a newer change, or is too old." In a desktop browser the
  reload first raises "Confirm form resubmission". (b) Double click: two Apply posts at once; the
  first answered "Applied", the second "Not done ... no plan with that id" while the change was in
  fact applied and waiting for Keep. (c) The page that asks "Keep the change? 89 s left" has the h1
  "Done". (d) Right after the gatekeeper was kept, the Keep result still shows "no firewall of
  wick's ... every other high-impact change waits" (banners drawn before the action).
- **Expected:** post/redirect/get, so reload and Back are safe and the page shows the state of the
  change (WCAG 3.3.4 asks that a submission's result be checkable; RFC 9110 9.2.2: POST is not safe
  to repeat). A second Apply of the plan in flight says "already applied, waiting for Keep".
- **To see it:** 1. `--dev --mode apply` with `"without_wicks_firewall": true`. 2. Time server,
  Serve on, plan, Apply. 3. Wait 95 s on that page (or press Apply twice quickly; or reload).
- **Smallest fix:** answer Apply/Keep/Undo/Decline with 303 to a GET page for the plan (or the job)
  that reads the keep state; let `keep.js` reload that GET page; title it "Applied: waiting for
  Keep".
- **Checks when fixed:** a handler test that POST apply answers 303; a browser walk where the timer
  runs out and the page says only "undone because nobody pressed Keep".

### UI-3 · High · Opening one port takes six plans on the out-of-box router; a guest network four pages; no guided path
- **Kind:** gap
- **Where:** Door forwarding, Address pool, Address sharing, Home network, Guest network, Wireless
  network, Gatekeeper (tasks 3 and 4)
- **Seen:** door `game tcp 25565 10.77.0.203` is refused twice: "10.77.0.203 is not a fixed address
  yet" and "table ip nm-shared-br-wick turns away every new connection ... take that network out of
  shared mode first: the Home network page leads through the three plans". Counted path: Devices ›
  Fixed address (plan, Apply, Keep); Address pool › Way "dnsmasq of its own" plus a range typed by
  hand (UI-18); Address sharing › Way; Home network › Way (Advanced details); "4. Afterwards, plan
  the address pool once more"; then the door. Six plans, 18 presses of Check/Apply/Keep, five pages,
  three of them choices under Advanced details. The guest network page lists five parts on four
  other pages (a second network on Home network, its address pool, the guest Wi-Fi, a gatekeeper
  zone), each its own plan. Every message is clear and linked; the count is the problem. DD-WRT does
  each in one form (Port Forwarding; Wireless › Virtual Interfaces).
- **Expected:** the two most common home tasks after Wi-Fi reach their goal from one starting page
  with the steps shown as one checklist that advances itself (the import page already shows "one
  plan per job, in the order to apply them").
- **To see it:** 1. `--dev --mode apply`. 2. Door forwarding, one door to a device's address,
  Check. 3. Follow each link the problems give.
- **Smallest fix:** a "what this takes" checklist card on Door forwarding and Guest network that
  reads each prerequisite's state and links its prefilled plan (the `?add=` suggested line already
  exists); later, one plan per task where the lifecycle allows.
- **Checks when fixed:** the walk above counts the pages and presses; a test that the checklist
  lists each unmet part with a link.

### UI-4 · Medium · On the laptop showcase the gatekeeper, port forwarding and backup tasks cannot be finished
- **Kind:** bug
- **Where:** simulated machine (README "Try it on a laptop"); Gatekeeper, Home network, Backup
- **Seen:** (a) Gatekeeper on, Apply, Keep: "Kept. The new settings are saved." The page then says
  "on in the settings, but its rules are not loaded" and a badge "changed by hand: the file ... is
  there, but its table is not loaded: after a restart nothing loaded it" (no restart, no hand
  change), and every high-impact plan (Wi-Fi password) still has "apply is off: wick's gatekeeper is
  not running". (b) Address pool and Address sharing moved to their own ways and kept: Address pool
  says "dnsmasq of its own: in use", Home network still lists both as "to do" and refuses "Step 1
  first ... Step 2 first". (c) Backup › Make a backup now: "No job settings files were found in
  /etc/wick, so there is nothing to copy" although 29 job files are in the `--settings` folder
  (`backup/mod.rs:140` uses the fixed `machine::SETTINGS_FOLDER`).
- **Expected:** what the README offers on the laptop can be walked to the end, and no page says a
  person changed something by hand when they did not. A `--settings` folder other than `/etc/wick`
  is allowed by `wickd --help`, so Backup should copy that folder.
- **To see it:** 1. `wickd --machine simulated --dev --mode apply --settings <dir>`. 2. Gatekeeper on,
  Apply, Keep; open Gatekeeper and Wireless network's plan. 3. Backup, What to do "Make a backup
  now", a name and passphrase, Check.
- **Smallest fix:** let the simulated machine remember what a kept plan loaded (tables, ways) for
  the run; give Backup the settings folder wickd was started with.
- **Checks when fixed:** a server test on the simulated machine: gatekeeper kept, then a Wi-Fi plan
  offers Apply; Backup with `--settings` in a temp folder makes a plan.

### UI-5 · Medium · Bringing back a backup from a file answers about "the backup pasted", with a parser message, on a plan page
- **Kind:** bug
- **Where:** `/backups` (Bring back a backup from a file), task 10
- **Seen:** chose a made-up `old.json` file (`{"made":"up"}`), name `old-one`: 303 to
  `/plans/p-8b1a...`, which reads "problem: The plain backup pasted is not a backup this page made,
  or not all of it (missing field `format` at line 1 column 13). setting: pasted" and "Paste the
  whole text of the backup to add. setting: pasted". "Back to Backup" goes to `/c/backup`, not the
  upload form; the chosen file and name are gone.
- **Expected:** the problem names what the person did ("This file is not a wick-router backup"),
  with no parser words, next to the file field on the upload form (WCAG 3.3.1, 3.3.3).
- **To see it:** `curl` or the page: POST `/backups` with any small JSON file.
- **Smallest fix:** redraw `/backups` with the problem tied to `#backup` and the name kept; word the
  file case apart from the paste case.
- **Checks when fixed:** a handler test that a wrong file answers the upload form with
  `aria-invalid` on the file field and no "line 1 column".

### UI-6 · Medium · The Backup page sends people to a control that does not exist ("Show this backup as text")
- **Kind:** bug
- **Where:** Backup page, "Backups kept on this router"
- **Seen:** "To keep one safe from a broken router, put its name in "Show this backup as text" and
  copy the text into a file". No field or choice of that name exists (What to do offers save,
  add-pasted, open, restore, close, forget, reset; the fields are Backup name, Paste a backup, Point
  to this backup, Passphrase). A later card says the other way: "Put a kept backup's name in "Point
  to this backup" to get its link here." "To bring one back, paste its text" ignores the
  file upload at `/backups`.
- **Expected:** one way to take a copy off the router, named as on the form; the file upload named
  beside the paste.
- **To see it:** open `/c/backup`; search for "Show this backup as text".
- **Smallest fix:** replace the sentence with the "Point to this backup" path and add a link to
  `/backups`.
- **Checks when fixed:** a test that every quoted control name on the Backup page is a label on it.

### UI-7 · Medium · Contrast below AA in the skins: Side menu green badges 2.98:1, Tabs tab names 4.43:1 (WCAG 1.4.3)
- **Kind:** bug
- **Where:** `server/src/skins/dark-bar.css` (Side menu), `server/src/skins/blue-tabs.css` (Tabs)
- **Seen:** measured on rendered pixels (text against the commonest colour behind it): Side menu,
  every green badge ("in use", "nothing", "on the air") white `255,255,255` on `0,172,89`: 2.98:1,
  on every page in light and dark, desk and phone (113 failing runs on Status at 390 px). Tabs, the
  unselected top tabs (Setup, Services, Security ...) `153,153,153` on `51,51,51`: 4.43:1, 8-9 runs a
  page. Simple: no run below 4.5 (lowest 4.93).
- **Expected:** 4.5:1 for text under 24 px (WCAG 2.2 SC 1.4.3).
- **To see it:** `node board/ui/contrast.js out.json` (a copy of swarm-ux's `measure.js` on port
  8334, mode colour instead of extremes).
- **Smallest fix:** badge green `#007a3d` or darker under white text; tab text `#a6a6a6` or lighter
  on `#333`.
- **Checks when fixed:** the same script shows no run under 4.5 in the two skins.
- Known beside it: the Side menu's grey notes 3.75-3.95:1 (INTEGRATION-LIST, "dark-bar skin grey
  notes", lead fix); measured again here: `p.muted` 3.95, `small` 3.75.

### UI-8 · Medium · Tabs and Side menu header controls are 16-22 px tall on a phone (WCAG 2.5.8)
- **Kind:** bug
- **Where:** the header of the `blue-tabs` and `dark-bar` skins at 390 px
- **Seen:** at 390 x 844: Tabs: Status 30x16, Guide 28x16, Concepts 44x16, How a change happens
  114x16, Layout select 150x20, Theme select 48x20, Use 36x20, Log out 55x20, sitting 4-8 px apart.
  Side menu: the same at 18-22 px tall. Simple's header controls are 36-44 px.
- **Expected:** at least 24 x 24 CSS px or enough spacing (WCAG 2.2 SC 2.5.8, AA); 44 px is the
  phone guideline this round tests to.
- **To see it:** open any page with layout Tabs or Side menu at 390 px wide; measure the header.
- **Smallest fix:** under a narrow-screen media query, give the skins' header links and controls a
  `min-block-size: 44px` (the skins' desktop look stays).
- **Checks when fixed:** `board/ui/audit-all.js` reports no header control under 24 px at 390.

### UI-9 · Medium · A Wi-Fi password change is missing from the plan's "What changes" table
- **Kind:** bug
- **Where:** plan page, "What changes", Wireless network (task 2)
- **Seen:** name `Wick` to `Wick Home` and a new password. The table has one row: "Network name |
  Wick | Wick Home". The password appears only inside the file diff as `+ wpa_passphrase=(hidden)
  (new)`, among 40 hostapd lines.
- **Expected:** every setting the owner changed has a row; a secret reads "changed (hidden)", the
  way the DD-WRT import already shows "Password | (hidden)".
- **To see it:** Wireless network, change name and password, Check and show the plan.
- **Smallest fix:** add a row for a changed secret with the value hidden.
- **Checks when fixed:** a test that a password-only change gives one "What changes" row.

### UI-10 · Medium · Ad block says "Kept. The new settings are saved." while nothing is blocked; a second Apply is needed
- **Kind:** bug
- **Where:** Blocklist, Keep result page (task 5)
- **Seen:** OISD small on, a device exempted with 9.9.9.9; plan, Apply, Keep: "Kept. The new
  settings are saved." The Blocklist page then says "chosen, not in use yet ... Apply fetches them,
  and the next Apply uses what was fetched" and "The home network's name server: off: no list is in
  use". Step 1 of the plan said so ("it is used with the next Apply"), but the confirmation, the
  last thing the person reads, does not.
- **Expected:** success is confirmed only for what happened, with the next step at the same place
  ("Lists fetched. Plan again to start blocking", with the link).
- **To see it:** Blocklist, switch on one list, plan, Apply, Keep, open Blocklist.
- **Smallest fix:** the Keep page lists a job's "next step" sentence when its look says one is
  waiting; or a fetch-then-use plan in one go.
- **Checks when fixed:** the walk above ends with a page that says what to press next.

### UI-11 · Low · After logging in, the page asked for is lost; logging out says nothing
- **Kind:** bug
- **Where:** `/login`, `/logout` (task 1, without `--dev`)
- **Seen:** open `/c/wireless-network` logged out, 303 to `/login`; after the right password, 303 to
  `/` (Status). Log out: the login form with no "You are logged out". The login page's only heading
  is "wick-router". Good: the first start without a password says how to set one; a wrong password
  says so at the field (`aria-invalid`, `role=alert`); a pause says "Try again in 59 s".
- **Expected:** back to the page asked for (a same-origin path only); a sentence after logout.
- **To see it:** without `--dev`, open a job page, log in.
- **Smallest fix:** carry the asked path in the login form (checked to start with `/c/` or be `/`).
- **Checks when fixed:** a handler test: login with `back=/c/wireless-network` answers 303 there.

### UI-12 · Low · DD-WRT import: "6 job(s) have a plan" when 5 have only problems; Back loses the pasted text
- **Kind:** bug
- **Where:** `/import/dd-wrt` (task 9)
- **Seen:** 13 made-up `nvram show` lines: "6 job(s) have a plan to read below"; five of the six
  are marked "problems" and only Wireless network has "plan ready". Each still offers "Open this
  plan", which opens "Problems: nothing can be applied". Browser Back returns an empty textarea.
  `time_zone=US/Pacific` (DD-WRT's own form) is refused: "Write it like Europe/Berlin".
- **Expected:** the count says "1 plan ready, 5 need a change first"; a problem card links the
  job's page with the values prefilled, not a plan that cannot run.
- **To see it:** Backup › "Bring your settings across from DD-WRT", paste the lines in
  `board/ui/nvram.txt`, Read and show the plans.
- **Smallest fix:** count ready plans and problems apart; show "Open the X page" only for
  problems.
- **Checks when fixed:** a dropin test on the summary sentence.

### UI-13 · Low · "On this page" on Wireless network has three links all named "Settings" (WCAG 2.4.6)
- **Kind:** bug
- **Where:** Wireless network, "On this page" row, all layouts
- **Seen:** "How this job is done, On the air now, Settings, Settings, Settings, Moving between
  access points ..." (three cards with the h2 "Settings" whose rows are the network, the radio and
  the advanced part).
- **Expected:** headings and link names that tell the parts apart (WCAG 2.4.6; 2.4.4 in a list of
  links).
- **To see it:** open `/c/wireless-network`.
- **Smallest fix:** name the three cards ("The network", "The radio", "Advanced").
- **Checks when fixed:** a test that no page's "On this page" row has two equal names.

### UI-14 · Low · One word for two things and two words for one: Shield/Shields, Safety rules/Hardening presets
- **Kind:** bug
- **Where:** Blocklist ("Shield", GLOSSARY "the Shield"), Gatekeeper (a card "Shields": BCP38 and
  the kernel switches), Simple menu "Safety rules (hardening presets)", Gatekeeper card "Hardening
  presets", fields "Preset: ...", Side menu "Firewall › Hardening presets"
- **Seen:** the same page set uses "Shield" for the DNS filter overview and "Shields" for the
  anti-spoofing rules; "safety rules" is not in GLOSSARY. After a decline: "The owner turned down
  the agent "dev"'s plan to change wireless-network" (the id, not "Wireless network").
- **Expected:** one name per thing, as GLOSSARY says (the swarm's standing rule).
- **To see it:** open `/c/blocklist` and `/c/gatekeeper`; the Simple menu.
- **Smallest fix:** rename the Gatekeeper card (for example "Spoofing guards"); use "hardening
  presets" in the Simple menu; the decline sentence uses the job's title.
- **Checks when fixed:** grep of the rendered pages.

### UI-15 · Low · The "Layout and theme" sheet does not close with Escape
- **Kind:** bug
- **Where:** Simple layout header, `details` holding the prefs form, 1280 and 390 px
- **Seen:** focus the summary, Enter opens it and Tab reaches the Layout select; Escape leaves it
  open (`open` stays true). Focus is not trapped (good); the sheet covers the page bottom on a phone.
- **Expected:** a sheet closes with Escape and returns focus to its button (WAI-ARIA APG disclosure
  and dialog patterns).
- **To see it:** `node board/ui/kb2.js`.
- **Smallest fix:** a few lines in the existing script file: on Escape inside the sheet, close it
  and focus its summary.
- **Checks when fixed:** the same walk shows `open=false` after Escape.

### UI-16 · Low · Door forwarding: a bad address marks all four cells, calls the row a "Line", and protocol is free text
- **Kind:** bug
- **Where:** Door forwarding, Doors rows (task 4)
- **Seen:** row 1 `game | tcp | 25565 | 10.77.0.999`: "Line 1: "10.77.0.999" is not an IPv4
  address" while the inputs are labelled "row 1"; all four inputs get `aria-invalid="true"`. The
  protocol cell is a text box labelled "tcp, udp or both, row 1".
- **Expected:** only the wrong cell marked, the same word as its label (WCAG 3.3.1), a choice for a
  three-value field.
- **To see it:** Door forwarding, that row, Check.
- **Smallest fix:** carry the column in the row problem and mark that cell; a select for the
  protocol column.
- **Checks when fixed:** a page test on the row problem's `aria-invalid` count (one).

### UI-17 · Low · A device row has no "skip ad block" or "open a door"; people type hardware addresses by hand
- **Kind:** gap
- **Where:** Devices (and the Status page's device rows); Blocklist "Devices that skip the
  blocklist"; Door forwarding
- **Seen:** a row offers Wake, Pause, Fixed address (each a prefilled suggested line, which works
  well). Letting one device off the block means typing `02:00:00:00:00:0d` into a textarea; a door
  means typing the address. In Simple at 390 px the device table is 1,135 px inside a 360 px box,
  so the action buttons are three screens to the right.
- **Expected:** the same suggested-line pattern for "Skip ad block" and "Open a door".
- **To see it:** open `/c/devices`.
- **Smallest fix:** two more row actions using `?add=exempt&line=<mac>` and
  `?add=doors&line=...`.
- **Checks when fixed:** a page test that the actions exist and prefill.
- known beside it: swarm-ux "Open issues after round 2" item 11 (wide tables scroll with no sign).

### UI-18 · Low · Moving the address pool to its own dnsmasq starts with an empty range, then refuses it
- **Kind:** bug
- **Where:** Address pool, Way "dnsmasq of its own" (step 1 of leaving shared mode)
- **Seen:** First and Last address to lend are empty and "How long an address is lent" is 0;
  Check: "The dnsmasq way needs the first and last address to lend". The page knows the network
  (10.77.0.1/24) and NetworkManager's current range.
- **Expected:** the handover form starts with the range in use (or a sensible one in the network).
- **To see it:** Address pool, Advanced details, Way "dnsmasq of its own", Check.
- **Smallest fix:** prefill first/last/lease from the look when the way changes.
- **Checks when fixed:** a job test that a way switch proposal with no range given gets one.

### UI-19 · Low · After the owner turns a plan down, the agent is told the plan was "applied, replaced or too old"
- **Kind:** bug
- **Where:** MCP `apply` after `POST /plans/{id}/decline` (task 13)
- **Seen:** agent proposes a Wi-Fi name change; `apply` answers "waits for the owner". Owner: banner
  "The agent "dev" asks to change Wireless network ... Read the plan / Turn it down"; Turn it down:
  "Nothing ran." The agent's next `apply`: "There is no plan with that id: it was applied, replaced
  by a newer change, or is too old."
- **Expected:** "The owner turned this plan down" so an agent does not propose it again.
- **To see it:** README's curl, `propose` with `changes`, `apply`, decline on the page, `apply`.
- **Smallest fix:** keep declined ids for a while and answer them by name.
- **Checks when fixed:** an MCP test after decline.

### UI-20 · Low · "How a change happens" is 27 px wider than a 390 px phone (WCAG 1.4.10)
- **Kind:** bug
- **Where:** `/lifecycle`, Simple layout, 390 px
- **Seen:** `scrollWidth - clientWidth = 27`; the element past the edge is a `span.badge.warning`
  (right edge 416 px). No other of the 16 pages scrolls sideways at 390 px or at 200 % zoom in any
  layout.
- **Expected:** no two-direction scrolling at 320 CSS px (SC 1.4.10).
- **To see it:** open `/lifecycle` at 390 px.
- **Smallest fix:** let badges wrap (`white-space: normal`) or the row wrap.
- **Checks when fixed:** `audit-all.js` reports scrollX 0 for `/lifecycle`.

## Already known (not filed again)

- known: swarm-ux "Open issues after round 2" 12 (the live graphs page has no top bar). New: the
  GET `/import/dd-wrt` form is drawn the same way (no menu, no skip link, no theme; only "Back to
  Backup"), though its result page has the frame.
- known: UI3-09 (graphs reload). Now a "Pause" link exists and the default is 10 s, so SC 2.2.1 is
  met; the page still reloads by default with `meta refresh`.
- known: INTEGRATION-LIST "dark-bar skin grey notes 3.75-3.95:1"; measured again (UI-7 has the new
  badge and tab numbers).
- known: swarm-ux 11 (wide tables); see UI-17.
- known: swarm-dropin "Applying one plan forgets the others"; seen as described.
- fixed since round 3: UI3-06 (the owner can turn down an agent's plan, and the banner names the
  agent).

## Seen working (no ticket)

One `h1` on all 144 page views; no skipped heading levels; one `main`; every visible field has a
label; every `th` in the pages' own tables has `scope` (the 3-12 without it per page are the guide's
markdown tables in "Learn": one header row, no `thead`, which a reader still maps); the Status timeline is `aria-hidden` but its events are
written out below it; graphs have `role="img"` and names; skip link lands in `main` in all three
layouts; focus ring on every one of 60 tab stops per layout; no focus hidden under the Simple
layout's fixed bars (84 stops at 390 px); `prefers-reduced-motion` turns off transitions and view
transitions; units shown beside every number field; the agent's plan waits and can be approved or
turned down; best channel advice leads to a prefilled plan.

## Could not test

- Re-authentication before a high-impact Apply (needs the 5-minute window to pass after login with
  apply mode and a firewall; not walked).
- A real desktop browser's "Confirm form resubmission" dialog (headless re-sent the POST silently;
  UI-2 reasons from the request log).
- A screen reader by ear: everything above is from the DOM and the accessibility tree.
- Moving the channel to the end (plan made, not applied; the showcase's Wi-Fi apply works only with
  `without_wicks_firewall`, UI-4).
- The full guest network walk (blocked on the showcase like UI-4); counted from the page's own
  checklist.
