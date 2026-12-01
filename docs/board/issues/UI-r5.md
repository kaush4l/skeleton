# UI: the use department, round 5 (16ff8a0)

**Verdict.** The two Highs a person met most are gone. Ad block now starts with any offered list at
the defaults (UI-1). Apply, Keep, Undo and Turn it down answer with a page you can reload, so the
keep timer, a reload and a double click no longer say "Not done" (UI-2). The look's third round
gave the Simple layout a working menu rail and a phone sheet that Escape closes, with focus going
back to its button. Nothing scrolls sideways at 320 px, 390 px or 200 % in any of 264 page views,
and the skins' header controls are 44 px on a phone. Backup, logging in and out, and the agent's
turned-down plan now read right. The password asked again before a high-impact Apply works:
wrong, then right, then applied, and inside the window it is not asked.

What still fails people:
- **Tasks that span pages (UI-3, High, open).** One port still takes 6 plans and about 21
  presses. The guest network takes 4 plans on 4 pages, and its checklist names a step there is
  nothing to do for.
- **The laptop showcase.** A door, ad block, a backup and the guest network still cannot be
  finished there (UI-21).
- **New, from the third round of the look:**
  - At a desk, the Simple layout's rail is the first thing on screen but the last thing the
    keyboard reaches (UI-22).
  - The Keep and Undo banner is below AA contrast in the Side menu skin and at night in Simple
    (UI-23).
  - Content controls in both skins are too small and too close on a phone (UI-24).
- **Admin access** tells the owner to write a key into `wickd.json` that stops wickd from
  starting (UI-25).

**Score: 7.2 / 10** (round 4: 6.5). Both bug Highs are fixed. One High gap (UI-3) and six
Mediums (UI-21 to UI-25 and the rest of UI-4) are open.

## What was covered

| What | Count |
|---|---|
| Tickets checked again by their own steps | 23 (UI-1 to UI-20, K-9, K-12, K-20) |
| Server runs (simulated, 127.0.0.1:8414): `--dev --mode apply`; no `--dev`, apply mode, a test password, `tuning.reauth_window_minutes` 1, `without_wicks_firewall` | 2 starts (plus 1 start that wickd refused, UI-25), all stopped by PID |
| Page views in the headless browser | about 560: a DOM audit of 264 views (3 layouts x 22 pages x 1280, 390, 320 px and 200 % zoom); 108 contrast views (9 pages x 3 layouts x desk and phone, by day and by night); 42 target-spacing views; 18 screenshots by day and night; the task walks |
| Plans made; applied; kept; undone by hand; left to run out | 41; 18; 12; 3; 3 |
| Form posts (curl and browser); MCP calls | about 70; 3 |
| Keyboard walks | 4 widths x 2 sheets; the form path with its "?" notes in 6 views; Tab presses to the rail on 4 pages; focus under the fixed bars at 200 %, 390 and 320 px (62 stops a page, 2 pages, none wholly hidden) |
| Accessibility tree (Playwright aria snapshots; **no real screen reader can be driven here**) | 4 trees (Simple at 390 and 1280, Tabs at 1280, Side menu at 390), 264 to 372 lines each |
| Code and docs read | `b1-ux.md`, `b1-flow.md`, `b1-door.md`, `b1-shield.md`, `b1-lifecycle.md`, `b1-wifi.md`, `b1-firewall.md`, `b2-machine.md`, `b2-rest.md`, `b3-pages.md`; README "Try it on a laptop"; `guard.rs` (re-auth), `pages.rs` 1200-1290, `html.rs` (keep script, sheets), `config.rs` (tuning), `simulated.rs` (what it pretends), `admin_access/mod.rs` |
| Screenshots | 41, in `scratchpad/board/ui/r5/shots/` |

## Check again

| id | verdict | evidence, in one line |
|---|---|---|
| UI-1 | fixed | StevenBlack alone, defaults: "Step 1: Download StevenBlack unified hosts", Apply, Keep. No refusal. |
| UI-2 | fixed | `POST /plans/p-…/apply` returns 303, then `GET /plans/p-…` "Applied: waiting for Keep". Reload is the same GET. After 100 s the timer's reload reads only "Undone … because nobody pressed Keep within 90 seconds". A double click gives one apply. |
| UI-3 | not fixed | The door is still refused twice ("not a fixed address yet"; "table ip nm-shared-br-wick turns away every new connection"). The walk is still 6 plans, about 21 presses, 5 pages, 3 folds opened. Door forwarding has no checklist. The guest page's checklist has state, but its links are not prefilled, it has no Address pool link, and step 3 "needs an address pool" has no form in shared mode. |
| UI-4 | fixed in part | (a) Gatekeeper kept: "on, and its rules are loaded", and a Wi-Fi password plan now offers Apply. (c) "Seal a copy of the settings of 29 jobs". (b) Steps 1 and 2 now read "done". The rest is UI-21: step 3 ends with "way: the settings file names nm-routed, but nm-bridge is doing this job", and the door is still refused. |
| UI-5 | fixed | Wrong file returns 422 on the upload form: "This file is not a wick-router backup … Choose the file again". `aria-invalid` on `#file`, `role=alert`, name `old-one` kept, no "line 1 column". |
| UI-6 | fixed | No "Show this backup as text". The page names "Backup files" (a fold on the page), "Point to this backup" and "Bring back a backup from a file on this computer" (3 times, linked). |
| UI-7 | fixed | Tabs: 0 runs under 4.5 in 36 views. Side menu badges and greys: none under 4.5. New failures are in the banners only (UI-23). |
| UI-8 | fixed | At 390 and 320 px no header control in either skin is under 24 px. Content controls are UI-24. |
| UI-9 | fixed | "What changes": "Network name / Wick / Wick Home" and "Password / (hidden) / changed (hidden)". |
| UI-10 | fixed | Keep page: "Kept: one more step … chosen, not in use yet … nothing is blocked until a second 'Check and show the plan' and Apply". Beside it: UI-28. |
| UI-11 | fixed | `/c/wireless-network` logged out goes to `/login?next=/c/wireless-network`, and after the password to that page. Log out goes to `/login?out=1` "You are logged out." (`role=status`). |
| UI-12 | fixed in part | "1 plan ready …; 5 jobs need a change first; 0 already match"; only the ready plan offers "Open this plan". Back still gives an empty textarea (UI-27). |
| UI-13 | fixed | "On this page": The network, Each person's own login, The radio. |
| UI-14 | not fixed | Blocklist "Shield"; Gatekeeper "Shields" card and "See Shields."; Simple menu "Safety rules (hardening presets)" and "Shield (ad block and safety rules at a glance)". |
| UI-15 | fixed | Popover sheet at 1280, 800, 390 and 320 px: Enter opens it, Tab goes in, Escape closes it, focus goes back to "Layout and theme". The Menu sheet does the same. |
| UI-16 | not fixed | `game tcp 25565 10.77.0.999`: "Line 1: …", `aria-invalid` on all five cells and the textarea; protocol is still a text box. |
| UI-17 | not fixed | Device rows offer Wake, Pause, Fixed address only. |
| UI-18 | not fixed | Way "dnsmasq of its own", Check: "The dnsmasq way needs the first and last address to lend"; first and last are empty and the lease is 0. |
| UI-19 | fixed | After Turn it down, the agent's `apply` answers "The owner turned this plan down; nothing ran. Propose it again only if the owner asks." The page h1 is "Turned down". |
| UI-20 | fixed | scrollX 0 on `/lifecycle` (and 21 other pages) at 390, 320 and 200 % in all three layouts. |
| K-9 | fixed | `/guide/moving-from-dd-wrt` and `/guide/course` return 200 and are linked from the Guide. The course map names each lesson by its file and says why the lessons are not built in. |
| K-12 | fixed | Tabs › Security › Firewall is "Security › Firewall": Firewall Protection (Gatekeeper on) and Block WAN Requests (pings, strangers' knocks), each with its own plan. |
| K-20 | fixed | `/tunnel/new-end` with theme dark gives `data-theme="dark"`; light gives light. |

Totals: 16 fixed, 2 fixed in part, 5 not fixed, 0 could not check.

## Counts beside round 4

| Task | Round 4 | Round 5 |
|---|---|---|
| Ad block with the first list | refused | 1 plan, 3 presses, then a second plan to start blocking (on the laptop that second plan never comes: UI-21) |
| One port, out of the box | 6 plans, 18 presses of Check/Apply/Keep, 5 pages | 6 plans, about 21 presses (3 folds opened), 5 pages; on the laptop still refused at the end |
| Guest network from nothing | counted from the page: 4 pages | walked: wall (3 presses), second network (3), Wi-Fi (refused on the laptop: br-guest never appears), gatekeeper zone (3); 4 plans on 4 pages, plus a step 3 with nothing to do |
| High-impact Apply with a stale login | not walked | +1 page, 1 field, 1 press; a wrong password says "Not applied: That password is not right." at the field |
| Wi-Fi name and password | 2 presses to a plan | the same; password now in "What changes" |
| Reach another page from the rail, keyboard, 1280 px | the menu was at the page's end | 37 to 153 Tab presses (UI-22) |

## New tickets

| id | severity | kind | title |
|---|---|---|---|
| UI-21 | Medium | bug | On the laptop showcase a door, ad block, a backup and the guest network still cannot be finished (rest of UI-4) |
| UI-22 | Medium | bug | At a desk, the Simple layout's menu rail is first on screen but last for the keyboard: 37 to 153 Tab presses (WCAG 2.4.3, 1.3.2) |
| UI-23 | Medium | bug | The banners that ask for a decision are below AA: Keep, Undo now and the banner links, 3.39 to 4.39:1 (WCAG 1.4.3) |
| UI-24 | Medium | bug | In the Tabs and Side menu skins on a phone, "On this page" chips (16 px) and "?" notes (18 px) are too small and too close (WCAG 2.5.8) |
| UI-25 | Medium | bug | Admin access says to put `reauth_window_minutes` in `wickd.json`; doing that stops wickd from starting |
| UI-26 | Low | bug | The password-again page names no change, has no way back, and is a POST answer titled "Confirm" |
| UI-27 | Low | bug | DD-WRT import: Back still empties the pasted text, because the textarea is `autocomplete="off"` (rest of UI-12) |
| UI-28 | Low | bug | "Kept: one more step" is shown for a warning that is no step ("sysctl could not be read") |
| UI-29 | Low | bug | Making a backup is called "high impact: could cut someone off", so it asks the password again, while its own step says "Nothing anyone uses changes" |
| UI-30 | Low | bug | The keep countdown gives a screen-reader user no warning before it ends, then reloads the page under them (WCAG 2.2.1) |

### UI-21 · Medium · On the laptop showcase a door, ad block, a backup and the guest network still cannot be finished (rest of UI-4)
- **Kind:** bug
- **Where:** `packages/router/src/simulated.rs` (what the simulated machine remembers); README "Try it on a laptop"
- **Seen:** On `--machine simulated --dev --mode apply` (settings in `scratchpad/board/ui/r5/dev-settings`):
  - **Ad block.** StevenBlack on, then plan, Apply, Keep gives "Kept: one more step … nothing is
    blocked until a second Check and Apply". The page says "Last fetched: StevenBlack … not fetched
    yet". The second Check gives the same "Step 1: Download …" plan, and "What changes" reads "No
    setting on this page changes value". It loops; nothing is ever blocked.
  - **Backup.** Make a backup now, then plan ("Seal a copy of the settings of 29 jobs"), Apply,
    Keep gives "Kept. … saved". Then "Backups kept on this router (0 of at most 10)" and "No kept
    copy can be downloaded yet: make one above first".
  - **Door.** Shared-mode steps 1 and 2 kept ("done"). Step 3 (Home network way "routed") kept
    reads "Kept: one more step … The settings file names the way nm-routed, but nm-bridge is the
    one doing this job on the machine. Nothing else is planned until they agree: choose nm-bridge
    … or put "way": "nm-bridge" back in home-network.json and start wickd again." The door is
    then still refused: "table ip nm-shared-br-wick turns away every new connection".
  - **Guest network.** Wall on (kept), and "guest 10.78.0.1/24" kept on Home network. The guest
    page still says "needs a second network". Guest Wi-Fi is refused: "The guest network's bridge
    br-guest is not there yet."

  The pages' own line says the simulated machine "remembers the files plans write … the services
  they start or stop". A command's output file (curl, gpg) and a NetworkManager profile are not
  remembered, so the task never ends. Each Keep page says "Kept" as if it worked.
- **Expected:** what the README invites people to try on a laptop can be walked to the end. Where
  it cannot, the Keep page says so ("On the laptop this download is pretended; nothing is blocked
  here").
- **To see it:**
  1. `wickd --machine simulated --dev --mode apply --settings <dir>`.
  2. Blocklist: StevenBlack on, then Check, Apply, Keep, then Check again.
  3. Backup: Make a backup now, a name and passphrase, then Check, Apply, Keep. Open Backup.
  4. Home network shared-mode steps 1 to 3 (Address pool way with a range, Address sharing way,
     Home network way), then Door forwarding `game tcp 25565 <a fixed address>`.
  5. Guest network: wall on; Home network "guest 10.78.0.1/24"; Wireless network guest Wi-Fi on.
- **Smallest fix:** let the simulated machine remember a command's declared output file (curl
  `--output`, gpg `--output`). Let it remember a NetworkManager profile or way a kept plan made, in
  the same way it now remembers nft tables. Until then, add "pretended on the laptop" on those Keep
  pages.
- **Checks when fixed:** a server test on `Simulated::showcase()`: blocklist fetch, Keep, plan again
  gives a plan that writes the hosts file. Backup kept, then the list has 1. Shared-mode steps 1 to 3
  kept, then a door plan offers Apply.

### UI-22 · Medium · At a desk, the Simple layout's menu rail is first on screen but last for the keyboard: 37 to 153 Tab presses (WCAG 2.4.3, 1.3.2)
- **Kind:** bug
- **Where:** Simple layout from 1024 px; `nav#menu` comes after `main` in the page (`server/src/html.rs`, UX-2's rail)
- **Seen:** At 1280 px the rail sits at x 100, y 120, 248 px wide, left of the content. From the
  top of the page, Tab reaches its first item ("Wi-Fi and devices") after 57 presses on Status, 78
  on Wireless network, 153 on Gatekeeper and 37 on Devices. In the accessibility tree,
  `navigation "Menu"` is line 264 of 284, after the whole of `main`. The skip link only goes to
  `main`. Below 1024 px the same menu is a button in the header, so it is reached in about 6
  presses.
- **Expected:** keyboard and screen-reader order follows what is seen (WCAG 2.4.3 Focus Order,
  1.3.2 Meaningful Sequence). Getting to another page should not mean tabbing through a whole form.
  Round 4's menu was at the page's end, so this mismatch is new with the rail.
- **To see it:** layout Simple, 1280 px, open `/c/gatekeeper`, press Tab until focus is in the rail
  (`scratchpad/board/ui/r5/railtab.js`).
- **Smallest fix:** put `nav#menu` before `main` in the page (the CSS grid already places it), or
  add a second skip link, "Skip to the menu".
- **Checks when fixed:** the same script reaches the rail in under 10 presses on every page.

### UI-23 · Medium · The banners that ask for a decision are below AA: Keep, Undo now and the banner links, 3.39 to 4.39:1 (WCAG 1.4.3)
- **Kind:** bug
- **Where:** the keep banner and the "no firewall of wick's" banner: `server/src/skins/dark-bar.css` (Side menu) and `server/src/style.css` (Simple, night)
- **Seen:** Measured on rendered pixels (`scratchpad/board/ui/r5/contrast.js`, 108 views), text
  against the commonest colour behind it, on every page that shows the banners. Round 4's ticket
  had not measured banners.

  | Skin, view | Text | Text colour on background | Ratio |
  |---|---|---|---|
  | Side menu, day | link "Gatekeeper" in the warning banner | `25,118,210` on `239,221,151` | 3.45 (3.39 on a phone) |
  | Side menu, day | button "Undo now" | `246,43,18` on `248,248,248` | 3.78 |
  | Side menu, night | "Gatekeeper" / "Open Blocklist" | | 3.56 to 4.05 |
  | Side menu, night | "Keep" | white on `0,135,85` | 4.29 |
  | Simple, night | badge "no firewall of wick's" | `255,138,128` on `81,66,69` | 4.15 |
  | Simple, night | "Undo now" | | 4.39 |

  Tabs: none.
- **Expected:** 4.5:1 for text under 24 px (WCAG 2.2 SC 1.4.3), most of all on the two buttons a
  person must read within 90 s.
- **To see it:** apply any plan; while it waits for Keep, run `node contrast.js out.json` with
  layouts Side menu and Simple, by night.
- **Smallest fix:** in dark-bar, darken the banner's link blue (or underline it on the amber) and
  the danger red on white. In both skins, give Keep a darker green under white. In Simple at night,
  lighten the danger text or darken its badge.
- **Checks when fixed:** the script shows no run under 4.5 while a keep waits, in all three layouts.

### UI-24 · Medium · In the Tabs and Side menu skins on a phone, "On this page" chips (16 px) and "?" notes (18 px) are too small and too close (WCAG 2.5.8)
- **Kind:** bug
- **Where:** `server/src/skins/blue-tabs.css`, `dark-bar.css` at 390 px and below (UI-8 mended the header only)
- **Seen:** Undersized targets whose 24 px circle meets another target (`scratchpad/board/ui/r5/t258.js`, folds open, help shut):

  | Skin at 390 px | Page | Failing targets | Examples |
  |---|---|---|---|
  | Tabs | Wireless network | 10 | "On this page" chips 16 px tall: "Guest Wi-Fi" 74x16, "Join with a code" 97x16 |
  | Tabs | Gatekeeper | 11 | |
  | Tabs | Devices | 5 | |
  | Tabs | Blocklist | 4 | second-level tab links 13 px tall: "Network Setup: Router IP" 125x13 |
  | Side menu | Wireless network | 17 | "?" notes 18x18 one under another ("Help for RADIUS secret") |
  | Side menu | Gatekeeper | 14 | "Type the lines instead" 370x18 |
  | Side menu | Address pool | 6 | |
  | Side menu | Blocklist | 4 | |

  Simple: 0 on every page.
- **Expected:** at least 24 x 24 CSS px, or the spacing that makes up for it (WCAG 2.2 SC 2.5.8,
  AA). The phone's 44 px is what UX-25 gave Simple.
- **To see it:** layout Tabs or Side menu, 390 px, open `/c/wireless-network`, measure the chips and
  the "?".
- **Smallest fix:** in the skins' narrow-screen block (the one UI-8 added), give `.on-this-page a`,
  `details.help > summary`, the sub-tab links and `summary` of a fold a `min-block-size: 44px`
  (or 24 px with 8 px between).
- **Checks when fixed:** `t258.js` reports 0 failing in both skins at 390 and 320 px.

### UI-25 · Medium · Admin access says to put `reauth_window_minutes` in `wickd.json`; doing that stops wickd from starting
- **Kind:** bug
- **Where:** `packages/router/src/jobs/admin_access/mod.rs:640` (the sentence); `server/src/config.rs` (the key lives under `tuning`)
- **Seen:** The Admin access page says "… unless you logged in within 1 minutes (reauth_window_minutes
  in wickd.json)." Writing `"reauth_window_minutes": 1` at the top of `wickd.json`, as the sentence
  says, then starting wickd gives: "wickd: …/wickd.json: unknown field `reauth_window_minutes`,
  expected one of `listen`, …, `layout`, `tuning` at line 3 column 24." The process exits. Only
  `"tuning": {"reauth_window_minutes": 1}` works, and no page says `tuning`. On the board this
  leaves the router with no admin page until someone edits the file by hand. The kids' course
  (lesson 16) names the key in the same bare way.
- **Expected:** the page says where the key goes (`"tuning": {"reauth_window_minutes": 5}`), or
  offers it as a field. The same for every tuning key a page names.
- **To see it:**
  1. Open Admin access and read the sentence under the password form.
  2. Put the key at the top of `wickd.json` in a scratch settings folder.
  3. Start wickd with that folder.
- **Smallest fix:** change the sentence to name `tuning` (and "1 minute" for 1). Better: make
  "Password asked again after" a field on Admin access.
- **Checks when fixed:** a test that every `wickd.json` key a page names is accepted at the path
  the page gives.

### UI-26 · Low · The password-again page names no change, has no way back, and is a POST answer titled "Confirm"
- **Kind:** bug
- **Where:** `server/src/pages.rs` `confirm_page` (around line 1205)
- **Seen:** With a stale login, Apply on a Wireless network plan returns `200` at
  `POST /plans/p-…/apply`. The h1 is "Confirm with your password" and the title is "Confirm ·
  wick-router". The text "This plan is high impact … Type your password to apply it" does not say
  which job or what changes. There is no link back to the plan or a Cancel. Focus stays on `body`,
  not the password field. A reload repeats the POST (in a desktop browser, "Confirm form
  resubmission"). A wrong password is answered at the field ("Not applied: That password is not
  right.", `aria-invalid`, described by), which is good.
- **Expected:** the page names the change ("Apply the change to Wireless network: Network name
  Wick to Wick Stale") so a person with two tabs knows what they confirm (WCAG 2.4.2 for the
  title, 3.3.4 for checking before a submission). It has "Back to the plan". Focus starts in the
  password field.
- **To see it:** no `--dev`, `tuning.reauth_window_minutes` 1. Log in, wait 65 s, plan a Wi-Fi name
  change, Apply (`scratchpad/board/ui/r5/reauth2.js`).
- **Smallest fix:** draw the plan's job title and "What changes" rows above the field, add a "Back
  to the plan" link, and `autofocus` the field. Answer the empty-password POST with 303 to
  `GET /plans/{id}?confirm=1`.
- **Checks when fixed:** a handler test that the confirm page holds the job's title and a link to
  `/plans/{id}`.

### UI-27 · Low · DD-WRT import: Back still empties the pasted text, because the textarea is `autocomplete="off"` (rest of UI-12)
- **Kind:** bug
- **Where:** `GET /import/dd-wrt`, `<textarea id="pasted" … autocomplete="off">` (`server/src/dropin.rs` or `pages.rs`)
- **Seen:** The page is now `Cache-Control: private, no-cache`, as the door builder did. Even so,
  after reading the plans, browser Back shows an empty textarea (length 0). The cause is the
  attribute: on a two-page test, a textarea with `autocomplete="on"` keeps "pasted nvram text"
  after Back, and with `autocomplete="off"` it is "" (`scratchpad/board/ui/r5/ac.js`).
- **Expected:** Back returns the pasted lines, so a person fixes one and reads again (the rest of
  UI-12).
- **To see it:** Backup › "Bring your settings across from DD-WRT", paste `nvram.txt`, "Read and
  show the plans", then press Back.
- **Smallest fix:** drop `autocomplete="off"` from that textarea. It holds no secret until posted,
  as the door builder argued for the headers.
- **Checks when fixed:** the same browser walk shows the text after Back.

### UI-28 · Low · "Kept: one more step" is shown for a warning that is no step ("sysctl could not be read")
- **Kind:** bug
- **Where:** `server/src/lifecycle.rs` keep sentence (b2-rest's UI-10 fix: "names what the job's first card newly warns about")
- **Seen:** Gatekeeper on, Apply, Keep gives h1 "Kept: one more step" and "Its page says now: could
  not read: The kernel's network safety switches (sysctl) could not be read, so the gatekeeper does
  not change them." There is nothing for the person to do. Seen on the laptop, but the rule takes
  any new warning (a read that fails on the board too) as a step.
- **Expected:** "one more step" only when the job's look names something to press. A new warning is
  "Kept. Its page now says: …".
- **To see it:** a fresh `--dev --mode apply` run; Gatekeeper on, Apply, Keep.
- **Smallest fix:** say "one more step" only for a warning that carries a next action (the
  blocklist's "chosen, not in use yet"); otherwise "Kept" plus the sentence.
- **Checks when fixed:** a lifecycle test: a keep whose new warning has no action is titled "Kept".

### UI-29 · Low · Making a backup is called "high impact: could cut someone off", so it asks the password again, while its own step says "Nothing anyone uses changes"
- **Kind:** bug
- **Where:** Backup, "Make a backup now" plan (`packages/router/src/jobs/backup/`)
- **Seen:** "Step 1: Seal a copy of the settings of 29 jobs as first.json.asc | high impact | high
  impact: could cut someone off or open the router up | you will notice | Nothing anyone uses
  changes." A high-impact plan asks for the password again after the window (`pages.rs:1205`,
  `if high && !wick.guard.fresh(session)`), so taking a copy, the safest thing a person does, is
  treated like a firewall change.
- **Expected:** one impact that matches what the step does. A copy written to the router's own
  backup folder is low impact.
- **To see it:** Backup, Make a backup now, a name and passphrase, Check.
- **Smallest fix:** declare the backup's write and `gpg --output` into the backups folder as low
  impact. A restore stays high.
- **Checks when fixed:** a job test that a "save" plan's impact is low.

### UI-30 · Low · The keep countdown gives a screen-reader user no warning before it ends, then reloads the page under them (WCAG 2.2.1)
- **Kind:** bug
- **Where:** `server/src/html.rs` `KEEP_SCRIPT` (around line 1491)
- **Seen:** The banner "Keep the change to …? 89 s left" counts down in a `<p>` inside an `<aside>`
  with no live region. That is on purpose, so the number is not read every second (the code's own
  comment). At 0 the script calls `location.reload()`, and the reader starts again at the top of a
  page that now says "Undone". Nothing tells a non-sighted person that time is nearly up.
- **Expected:** a single announcement near the end ("20 seconds left to keep the change", in a
  polite live region), as SC 2.2.1 asks for a time limit the user cannot extend. The 90 s are a
  safety limit, which is why this is Low and not more.
- **To see it:** apply any plan; read the accessibility tree of the banner; wait for the reload.
- **Smallest fix:** in the script, put one sentence into an `aria-live="polite"` element at 20 s
  left. Before reloading, set the focus target to the result's h1.
- **Checks when fixed:** a page test that the banner has a live region that the script fills once.

## Already known (not filed again)

- known: UX-24 and K-17 (frameless pages). `/backups`, `/import/dd-wrt` (GET) and `/graphs` still
  have no skip link and no menu, in all 12 views each. The new upload answer (UI-5) is drawn the
  same way.
- known: UX-15 "not done". "How a change happens" is cut to "How a change ha…" in the phone tab bar,
  and in Simple at 200 % zoom.
- known: UX-1 "not met". On a phone, Gatekeeper is 9.3 screens, Concepts 46.3, Status 15.6.
- known: F-82 (same root as UI-17).
- known: ARCH-1 (UI-18 waits on it, the board says).

## Seen working (no ticket)

- One h1, no skipped heading level, one `main`, no unlabelled field and no sideways scroll in all
  264 views (3 layouts x 22 pages x 1280, 390, 320 px and 200 %).
- Phone sheets: Escape closes them and focus returns. Tab goes into an open sheet next.
- From 720 px, Tab goes name, control, "?" in Simple and Side menu. Tabs keeps DD-WRT's separate
  help column.
- No focus wholly hidden under the Simple bars: 62 stops a page on Wireless network and
  Gatekeeper at 200 %, 390 and 320 px; 5 to 10 partly covered, which SC 2.4.11 allows.
- The login goes back to the page asked for, and logout says so in a status region.
- The agent's turned-down plan is named as such.
- Two changes at once: a second plan while one waits says "Another change is still in flight. Keep
  it or undo it first."
- A replaced plan's page says "A newer plan … replaced this one; nothing ran."
- The re-auth window works both ways: asked after 62 s, not asked again within the window.

## To 9.5

The shortest list: **UI-3** (the guided path for a door and a guest network); **UI-21**; **UI-22**;
**UI-23**; **UI-24**; **UI-25**; then the Low bugs a person meets: **UI-18**, **UI-16**, **UI-28**,
**UI-29**, **UI-27**, **UI-26**. UI-14, UI-17 and UI-30 are words, a shortcut and a warning; the
area can reach 9.5 with them open, though not 10.

What no ticket covers yet and still keeps use under 9.5:
- A first-start path on Status (F-86 is filed but not built). A new owner still meets two warning
  banners and no "do these three things first".
- The guest checklist's step 3 says "needs an address pool" when, in shared mode, there is no form
  to fill. It belongs with UI-3.

Could not test:
- A real screen reader by ear. Everything above is from the DOM and Playwright's accessibility
  tree.
- A real desktop browser's "Confirm form resubmission" dialog on the confirm page (UI-26 reasons
  from the request log).
- The guest network walk to its end: on the laptop br-guest never appears (UI-21).

Only the board can show:
- Whether ad block blocks after the second Apply.
- Whether the backup appears and downloads.
- Whether a door works after the shared-mode handover.
- Whether a guest gets online behind the wall.
- How long the keep window feels on a real Wi-Fi change that drops the phone doing the keeping.
