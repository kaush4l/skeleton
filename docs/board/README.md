# The board

Every known piece of open work on wick-router, in one place. First filled by the planner on
2026-12-01 at `dev/firmware` `2ee50c7`; kept by the lead from then on. What users expect, and
where each feature stands, is in [features.md](features.md).

## How this board works

The owner: *"Use jira board style of passing work to complete a task, pass them in parallel to
the testing for different departments, they add issues and we clean the backlog."*

**Who does what.** The **owner** says what is wanted and answers the Owner column. The **lead**
merges, runs the gate, moves tickets and reports each round. The **architect** designs how a
feature fits jobs and ways before it is built (`ARCH-n`). The **planner** lists what users
expect and turns gaps into tickets (`F-n`). A **builder** takes the Ready tickets of one lane,
in its own worktree and branch; every fix has a test that fails without it, and its commits
name the ticket ids. A **test department** checks what was merged from one point of view and
files tickets. The **critic** judges the look and is never satisfied (`UX-n`).

**A ticket moves left to right.**

| Column | A ticket is here when |
|---|---|
| Backlog | it is known, but not shaped: it waits for a design, a decision or another ticket |
| Ready | it has a lane, a check that proves it done, and nothing it waits for |
| Doing | a builder's branch is named |
| Testing | it is merged on `dev/firmware`, the gate is green, the departments are checking |
| Done | the department that filed it, or the lead by the ticket's own steps, saw it fixed |
| Owner | only the owner can decide it |
| Won't do | it was decided against; the reason stays, so nobody files it again |

**A ticket** lives in its department's file under `issues/`: one line that says what is wrong,
then Kind, Where, Seen, Expected, To see it, Smallest fix, Checks when fixed. Severity is
Critical, High, Medium or Low ([standard.md](../standard.md) 1.1). A feature has a tier
instead: T1 nearly everyone, T2 common power user, T3 expert. Size is S (one file, a day), M
(one job, a few files) or L (a new job, or a seam many files meet at).

**Departments and their prefixes.** `NET` networking, `SEC` security by reading the code, `BB`
black box, `RUN` stability and speed, `DOC` documents, `UI` use, `UX` the critic, `ARCH` the
architect, `F` the planner. A department files at most 25 tickets a round, each one checked,
and names what is already known instead of filing it again.

**After every round of testing the lead reports the metrics** (the last table of this page):
tickets filed per department and severity, how many were real, fixed and still open, the
tests, the binary's size, and the features built, partly and missing.

### Ids on this page

Older ids keep their names. Where a finding had no id, the planner gave it one.

| Prefix | From | Note |
|---|---|---|
| `RS-` | [research-standards](../judging/research-standards.md) | |
| `RQ-` | [research-quality](../judging/research-quality.md) | |
| `BB-C1`, `BB-H1`, `BB-M1`…, `BB-L1`… | [research-blackbox](../judging/research-blackbox.md) | its bare ids (C1, H1, M1, L1) with `BB-` in front. The black-box department's new tickets are `BB-1`, `BB-2`…; the standard's test plans are `BB-01` to `BB-22`. Three different things |
| `LN-` | the learn member's findings (the lead's integration list) | |
| `W-`, `S-`, `PC-`, `P-E`, `P-L` | proposals of the wifi, shield, compare, engineer and learn members | |
| `NW3-01`, `NW-11` | round 2 and round 3 networking judges | |
| `O` + number | the Open table of [architecture.md](../architecture.md) | |
| `OW-` | a question for the owner that had no id | planner |
| `K-` | known from a member's record ("Not done", "Needs from others") with no id of its own | planner |
| `F-` | a feature users expect: [features.md](features.md) | planner |

---

## Owner

Each is a question with its choices. Nothing here moves until the owner answers.

### Asked now

| id | Question | Choices | What waits on it | Source |
|---|---|---|---|---|
| OW-1 | May the files for the side-by-side with DD-WRT be downloaded? Two DD-WRT x86-64 images (full 521 MB, public 374 MB), the Ubuntu cloud image (621 MB), the Rust target `x86_64-unknown-linux-musl`, packages inside the guest. The full image needs a registered System Key | (a) all, and register the full image; (b) the public image only (no Wi-Fi tests); (c) not now | PC-5 | [comparison](../comparison/dd-wrt.md) 6.3 |
| OW-2 | May the files for the drop-in be downloaded? Rust targets (x86_64, ARMv7); OpenWrt's ImageBuilder for x86-64 (41.5 MB) with a ready image (12 MB); for the R7800 (206 MB) with DD-WRT's way back (30 MB); for the DL-WRX36 (99 MB, 62 MB); the release's source files if an image is ever shipped | (a) step 1 only, x86-64 in a virtual machine; (b) steps 1 and 2, the R7800 too; (c) not now | F-59 | [drop-in](../dropin/dd-wrt.md) 11 |
| O29 | What is the base under a flashed wick image? | (a) OpenWrt's base, wick owning the networking (the drop-in member's advice); (b) OpenWrt's base, wick driving its netifd and UCI; (c) Buildroot; (d) no image: stay a service on Debian-family systems | F-59, F-60, F-2 | architecture O29; drop-in 5 |
| OW-3 | How does a Raspberry Pi 4 (and 400, CM4, 3B+, Zero 2 W) serve the admin pages? Its processor lacks the instructions wickd's TLS needs, so wickd refuses HTTPS there | (a) loopback and Tailscale only, TLS off, said on the Admin access page; (b) a second build with `ring` (C code), after measuring size, handshake and memory on a Pi 4; (c) the pure-Rust `rustls-rustcrypto` (its README says not for production); (d) Pi 5 and CM5 only for now | F-57 | [raspberry-pi](../boards/raspberry-pi.md) 6; swarm-board decision 4 |
| OW-4 | May cargo-deny and cargo-audit be installed on the gate machine? Until then every gate says "supply chain: NOT CHECKED" | (a) install both at pinned versions; (b) leave them out | the gate's step 5; RS-10 | every member's record; plan.md |
| O19 | May wick act by itself when the network fails: take a dead uplink out, restart an uplink? | (a) yes, by a standing approval bound to the plan's shape, a few times an hour at most; (b) failover only, never a restart; (c) no: it tells, the owner applies (today) | features 1.16, 11.36 | architecture O19 |
| O23 | An uplink that gives one IPv6 address and no block: share the home's local addresses out (NAT66)? | (a) keep refusing (today); (b) a switch in the gatekeeper that lifts the boundary for a table of its own | F-43, feature 1.22 | architecture O23 |
| OW-5 | Who is the second private contact in SECURITY.md, and do the times hold (an answer in 7 days, a fix in 30)? | give an address or a key; or "private advisories only" | the first public release | SECURITY.md (three `TODO(owner)` notes) |
| OW-6 | A private folder path is still in the history of commit `8b0eb04` and before. Rewrite the history? | (a) rewrite before the first public push (every branch and worktree is made again); (b) leave it: a path, no secret | the first public push | [round2-docs](../judging/round2-docs.md) |
| OW-7 | May wick's five service units be enabled on the board (first guard, helper, the two boot stages, wickd)? | (a) yes, the owner present: `nft -c -f` of both guard files first, observe mode first; (b) not yet: keep running it by hand, read-only | O14, O22 | [round2-board](../judging/round2-board.md) "Not tried"; architecture O22 |
| OW-8 | May the board be cleaned before that run, and of what? The repository knows only what was recorded: three container bridges, two unused hotspot profiles, throwaway folders of the read-only runs | (a) leave everything; (b) only what wick's own runs left; (c) the unused profiles and container networks too | O14 | the lead's brief; [parity](../parity.md) part 0 |
| OW-9 | Keep the Wi-Fi at 80 MHz? | (a) keep channel 149 at 80 MHz (the planner's pick for speed and balance); (b) build 160 MHz for the hostapd way (radar channels: a 60 s wait at each start, a forced move when radar is heard); (c) move to 157 at 20 MHz (its pick for stability) | W-2 | swarm-wifi 1 and W-2 |
| OW-10 | What does "relay" mean in "a sub network, tailscale, ad block, relay"? | (a) the Tailscale kinds: subnet router, exit node, peer relay (the planner's guess); (b) the Wi-Fi kinds: repeater, bridge link, mesh; (c) DHCP relay; (d) finding printers and TV across networks; (e) all of them | F-37 to F-43 | [features](features.md) 9 |

### Added by the planner

| id | Question | Choices | What waits on it | Source |
|---|---|---|---|---|
| OW-11 | Who makes and keeps the key that signs wick's releases? wick's own update is refused until one is pinned | (a) make an Ed25519 key now, keep it off the machines, pin its public half; (b) at the first release | F-58 | parity, software Status; standard M-05, M-06 |
| OW-12 | An OpenVPN client, for people who come from DD-WRT with a VPN provider? | (a) a client-only way; (b) stay with WireGuard and Tailscale | F-66 | drop-in 8.2 #56; swarm-dropin needs |
| OW-13 | Which earlier "not planned" decisions do the words "every possible feature" open again? A page of numbers for monitoring tools, or SNMP; a USB drive shared at home; lights and the reset button; upgrade by image | open or keep closed, one by one | F-51, F-63, F-60, F-59 | features † rows |
| OW-14 | A log of who asked for which name is personal data about everyone at home. Build it? | (a) never: counts only (today); (b) off by default, kept for hours, the owner only, never to an agent without consent | F-33 | name-lookup page; standard K-02 |

### Later (nothing waits on these today)

| id | Question | Source |
|---|---|---|
| O3 | The project's name, before the first public release | architecture O3 |
| O7 | Where the journal's newest hash is sent off the box, so a cut-off end shows | architecture O7 (rest) |
| O9 | Which second proof at login (feature 14.6) | architecture O9 (rest) |
| O24 | Must wick's own settings survive a taken-over wickd? Then `/etc/wick` becomes root's and every write goes through the helper | architecture O24 |
| O14, O22 | The first apply-mode run on the board, with the list of board-only checks. The owner is present (plan.md Wave E) | architecture O14, O22 |

---

## Doing

| id | Title | Severity or tier | Size | Lane | Waits for | Source |
|---|---|---|---|---|---|---|
| RQ-H2 | Slow work under the lifecycle's lock: one page slows every other | High | M | web (`dev/swarm-web`) | its merge | research-quality |
| RQ-M4 | Journal lines written on the one async worker | Medium | S | web (`dev/swarm-web`) | its merge | research-quality |
| RQ-L5 | The pool of threads for slow work has no bound | Low | S | web (`dev/swarm-web`) | its merge | research-quality |

The web lane is finished on its branch (`447e0a9`: its record and a green gate) and not merged.
It also holds the web server's stability promise (A147; features 11.50 and 14.23), and fixes
parts of three tickets that stay open below: BB-H1 (the System page checking the whole journal
on every view), BB-L4 (an agent's 429 as plain text), BB-L10 (a 10 MB Content-Length waiting 7
s). Static files are cached and compressed there too (two asks of the ux lane).

Also running, with no ticket here yet: the **architect** (`dev/swarm-architect`: designs for sub
networks, Tailscale, relays and observability, as `ARCH-n`), and the round-4 **test
departments** (NET, SEC, BB, RUN, DOC, UI, UX), whose files the lead copies into `issues/`.

## Testing

Merged on `dev/firmware` since round 3 judged `1f297f8`; the gate is green at `2ee50c7`
(1,771 tests; board binary 7,738,472 of 12,000,000 bytes). The round-4 departments are checking
these now.

| Lane | What it delivered | Merged at |
|---|---|---|
| learn | the networking course for children, `docs/learn/` | `abe3a95` |
| ui | `/concepts`, every option, numbers on every job page | `62eb3ad` |
| engineer | the engineer's manual, the concept index and its test | `97529b1` |
| wifi | the channel planner, the survey, Best channel | `40a2fbe`, `f4f0615` |
| compare | wick against a DD-WRT full build | `aa847bf` |
| look | the DD-WRT-like and LuCI-like skins | `5528b94` |
| shield | the ad block catalogue, known-bad addresses, hardening presets | `3158926` |
| ux | wick's own look, rounds 1 and 2 | `5e3ab26`, `3c6006f` |
| dropin | settings from DD-WRT as plans; the drop-in plan | `b1b5307` |
| monitor | history, p50/p95/p99, drops, the timeline, the auto check | `a180e92`, `6f37dab` |
| board | board facts, the This board job, the Raspberry Pi page | `2ee50c7` |

## Ready

Each has a lane and a check that proves it done. "Waits for" in this table names only an
order: a merge, or a ticket of the same lane that goes first. It never names a design or a
decision; those tickets are in the Backlog. Step 0 of the order below is the web lane's
merge, so a ticket that touches its files says "web merge".

| id | Title | Severity or tier | Size | Lane | Waits for | Source |
|---|---|---|---|---|---|---|
| RQ-H3 | Parsed firewall rulesets are copied whole and kept by many jobs (4.5 MB of a 6.3 MB heap) | High | M | firewall | | research-quality; P-E1 |
| RQ-M1 | The same text is parsed again and again in one look | Medium | M | firewall | | research-quality |
| O16 | No limit on how many connections one home device may open to the router | Medium | S | firewall | | architecture O16 |
| F-21 | A door only for chosen senders | T2 | S | firewall | | features 6.6 |
| RQ-H4 | Look answers and plans are kept and copied without a bound | High | L | lifecycle | web merge | research-quality; P-E2 |
| RQ-M2 | A look started before an apply can be handed back after it | Medium | S | lifecycle | web merge | research-quality |
| RQ-M3 | Keep and undo hold by convention, not by types | Medium | M | lifecycle | web merge | research-quality |
| RQ-L2 | All 29 jobs are built to find one | Low | S | lifecycle | web merge | research-quality; P-E3 |
| BB-M1 | Fields of the way not in use accept anything, silently | Medium | M | lifecycle | web merge | research-blackbox M1; seen again at `2ee50c7` |
| BB-H1 | One agent call takes 20 MB that never comes back (the password hash is run for every token call) | High | M | door | web merge | research-blackbox H1; swarm-web 5 |
| BB-M3 | An agent's problem sentence is cut at 300 characters, mid-word | Medium | S | door | web merge | research-blackbox M3; seen again at `2ee50c7` |
| BB-M4 | A "change undone" banner stays after later changes were kept | Medium | S | door | web merge | research-blackbox M4 |
| BB-M5 | A look-only agent can fill the journal so wrong passwords are no longer written | Medium | M | door | web merge | research-blackbox M5; RQ-L4 |
| RQ-L4 | With the journal full, proposal lines are still written past its limit | Low | S | door | web merge | research-quality |
| RQ-M5 | Program flow decided by matching English sentences | Medium | M | door | web merge | research-quality |
| K-1 | An agent that may only look gets the device list and each device's usage with no consent step | Medium | M | door | web merge | parity, usage Status (D-10); round-3 security D-10 |
| BB-L2 | Wrong JSON types are taken instead of refused (`true` becomes "on") | Low | S | door | web merge | research-blackbox L2; seen again at `2ee50c7` |
| BB-L3 | The agent's schema promises more than is checked | Low | M | door | web merge | research-blackbox L3 |
| BB-L4 | Errors come in five shapes | Low | M | door | web merge | research-blackbox L4; seen again at `2ee50c7` |
| BB-L5 | One field name means two things in the agent's answers | Low | S | door | web merge | research-blackbox L5 |
| BB-L7 | Some refusals give a misleading reason | Low | S | door | web merge | research-blackbox L7 |
| BB-L9 | Journal lines end "refused: " with no reason | Low | S | door | web merge | research-blackbox L9 |
| BB-L10 | Small items: an empty name shown as a change, unknown layout values ignored silently, Apply answers its own POST | Low | S | door | web merge | research-blackbox L10 |
| K-27 | A full DD-WRT settings file can pass the 64 KiB request limit | Low | S | door | web merge | swarm-dropin needs |
| S-1 | Block lists by reference: no list text in wickd's memory, a look or a plan | High | L | shield | | swarm-shield 5 and 6; RQ-H4 |
| S-2 | The table that lets chosen devices skip the blocklist is not loaded at boot | Medium | S | shield | | swarm-shield 6; features 8.18 |
| K-2 | The dnsmasq checker does not know `log-queries` | Low | S | shield | | swarm-shield needs |
| F-32 | Ad block: pause for a while | T1 | M | shield | | features 8.8 |
| F-31 | Ad block: add a list by its address | T2 | M | shield | S-1 | features 8.3 |
| PC-1 | Every program wick starts is waited on for 10 ms too long | Medium | S | machine | | swarm-compare PC-1; comparison 5.1 |
| RQ-L1 | Every machine read copies its output twice | Low | S | machine | | research-quality |
| LN-5 | The lab says SSH's server is "not installed" while it listens | Low | S | machine | | swarm-learn needs 5 |
| LN-6 | The lab cannot plan shaping or try a backup (answers never recorded) | Low | S | machine | | swarm-learn needs 6 |
| LN-2 | Changing only the home network's size warns that the router moves | Low | S | machine | | swarm-learn needs 2 |
| LN-4 | Name lookup shows "off" right above "On (on by default)" | Low | S | machine | | swarm-learn needs 4 |
| F-18 | Other name records (CNAME, MX, SRV, TXT) | T3 | S | machine | | features 5.15 |
| F-55 | Install wick in one step (`wickd install`) | T1 | M | install | | features 12.12; plan.md Wave C; drop-in 2 |
| F-10 | The Wi-Fi's country | T1 | S | wifi | | features 4.10 |
| F-12 | A code to scan to join the Wi-Fi | T2 | S | wifi | | features 4.25 |
| W-1 | The channel map on the Wireless network page | T2 | S | wifi | | swarm-wifi W-1; A151 |
| K-5 | One home for the Wi-Fi width rule | Low | S | wifi | | swarm-board needs |
| K-6 | The Wi-Fi page shows what the board's radio can do, and plans refuse what it cannot | Low | M | wifi | | swarm-board "Not done" |
| O20 | Buttons that do a thing once: run now, renew, restart | T2 | M | pages | web merge | architecture O20; features 1.15, 14.22 |
| BB-M2 | A hidden 16 KiB cap per value makes the stated limits unreachable | Medium | S | pages | web merge | research-blackbox M2; seen again at `2ee50c7` |
| BB-L1 | Invisible characters are echoed two ways | Low | S | pages | web merge | research-blackbox L1 |
| BB-L6 | Units glued on: "from 1 to 32765 priority" | Low | S | pages | web merge | research-blackbox L6; seen again at `2ee50c7` |
| BB-L8 | On list forms the text box silently beats the rows | Low | S | pages | web merge | research-blackbox L8 |
| K-11 | A plan's change list does not say why a line shows "(hidden)" | Low | S | pages | web merge | swarm-learn needs 7 |
| K-12 | Tabs › Security › Firewall opens the whole Gatekeeper page, not its settings | Low | S | pages | web merge | swarm-look needs |
| K-13 | A skin cannot ask for an On and Off pair instead of a checkbox | Low | M | pages | web merge | swarm-look needs |
| K-14 | The dark-bar skin's grey notes are below AA contrast (3.75 to 3.95 to 1) | Low | S | pages | web merge | swarm-ux needs |
| K-15 | A wide table on a phone gives no sign that it scrolls | Low | S | pages | web merge | swarm-ux open 11 |
| K-16 | Column names scroll out of sight on long tables | Low | M | pages | web merge | swarm-ux round 1 open |
| K-18 | The phone's tab bar: one name takes three lines | Low | S | pages | web merge | swarm-ux open 20 |
| K-19 | The concepts page leaves holes beside a short panel | Low | S | pages | web merge | swarm-ux open |
| K-20 | A tunnel's new-end page ignores the chosen theme | Low | S | pages | web merge | swarm-ux open |
| K-23 | A plan's changes are found by their column names; they need a kind of their own | Low | M | pages | web merge | swarm-ux needs |
| K-24 | The board page's radio table wraps into tall rows on a phone | Low | S | pages | web merge | swarm-board needs |
| K-25 | Four simple pages link the stylesheet without its version | Low | S | pages | web merge | swarm-web needs |
| F-1 | See the Wi-Fi networks around and pick one to join | T2 | S | links | | features 1.6 |
| O27 | The cable uplink still sends the router's name when it asks for an address | Low | S | links | | architecture O27 |
| K-3 | The Uplink page offers a container's pipe (`veth…`) as a cable port | Low | S | links | | seen by the planner at `2ee50c7` |
| F-20 | A public name: more providers, a custom address, an IPv6 record | T2 | M | links | | features 5.18; drop-in 8.2 #81 |
| K-4 | A service name the admin pages answer to is not refused | Low | S | links | | parity, hosting Status |
| F-35 | A switch for security fixes that install by themselves | T1 | S | links | | features 8.23 |
| LN-1 | The road rules chapter says Tailscale has five rules; the recordings show four | Low | S | docs | | swarm-learn needs 1 |
| K-7 | Documents still say 28 jobs (26 lines in 13 files); the registry holds 29 | Low | S | docs | | swarm-board needs; counted by the planner |
| K-8 | Glossary rows proposed and never added (ux 4, compare 3, web 6) | Low | S | docs | | swarm-ux, swarm-compare, swarm-web |
| K-9 | A manual chapter "Moving from DD-WRT" | Low | S | docs | | swarm-dropin needs |
| K-10 | A page for children on what flashing is | Low | S | docs | | swarm-dropin needs |
| P-L1 | The Guide links to the course | Low | S | docs | | swarm-learn P-L1 |
| RS-02 | The `unwrap` ban reaches tests, so some tests can pass without testing | Medium | M | standards 1 | the feature waves | research-standards |
| RS-07 | A thin lint table and gate | Low | S | standards 1 | the feature waves | research-standards |
| RS-08 | A test that depends on 5 ms; no test feeds broken input to every parser | Low | M | standards 1 | the feature waves | research-standards |
| P-L2 | A test that keeps the course true | Low | S | standards 1 | the feature waves | swarm-learn P-L2 |
| RS-03 | No tool checks the documentation (1,331 public items without a comment) | Medium | L | standards 2 | standards 1 | research-standards |
| RS-05 | 51 results thrown away, 25 of them journal writes | Medium | M | standards 3 | standards 2 | research-standards |
| RS-04 | Errors are plain strings | Low | L | standards 3 | standards 2 | research-standards |
| RQ-L3 | Static text copied into owned strings on every view | Low | M | standards 4 | standards 3 | research-quality |
| RQ-L6 | Layouts stored twice; the stylesheet copied on every request | Low | S | standards 4 | standards 3 | research-quality |
| RQ-L7 | The simulated machine keeps every command it ever ran | Low | S | standards 4 | standards 3 | research-quality |
| RS-06 | Lines up to 1,422 characters; settings named `s` in 236 functions | Low | L | standards 5 | everything else | research-standards |
| RS-09 | Small differences: `page` and `draw_page`, three `lock` helpers | Low | M | standards 5 | everything else | research-standards |
| RS-10 | 79 public types without `Debug`; manifests without `publish = false` | Low | M | standards 5 | everything else | research-standards |

## Backlog

| id | Title | Severity or tier | Size | Lane | Waits for | Source |
|---|---|---|---|---|---|---|
| O25 | A name server of each network's own (guests see home names; IPv6 only on one network; names lost on a routed network) | T2 | L | subnets | ARCH design | architecture O25; features 3.3, 3.13, 3.17 |
| NW3-01 | The way out of NetworkManager's shared mode has never run end to end | T1 | M | subnets | ARCH design, O25 | parity 3.3 "After round 3"; features 2.11, 6.4 to 6.8, 6.12, 7.1 |
| F-3 | A plain cable port into a network | T2 | M | subnets | ARCH design | features 2.3, 3.8 |
| F-6 | More Wi-Fi names, each in its own network | T2 | M | subnets | ARCH design, the wifi lane | features 3.6, 4.18 |
| F-7 | Ready-made networks: a guest network in one go, smart things, children | T2 | M | subnets | ARCH design | features 3.10, 3.18 |
| F-8 | A speed limit for a whole network | T2 | S | subnets | ARCH design | features 3.14 |
| F-9 | Blocking and rules for one network or one group of devices | T2 | M | subnets | ARCH design, S-1 | features 3.19, 3.20, 8.7 |
| F-25 | Tailscale: sign in and out from the page; a warning before the key runs out | T2 | M | tailscale | ARCH design | features 7.23, 7.24 |
| F-26 | Tailscale: be an exit node; only chosen devices through one | T2 | M | tailscale | ARCH design | features 7.28, 7.29 |
| F-27 | Tailscale: offer the board's home network (a subnet router past shared mode) | T2 | M | tailscale | ARCH design, NW3-01 | features 7.25 |
| F-28 | Tailscale: its names at home, a real certificate, Serve and Funnel, its SSH | T3 | M | tailscale | ARCH design | features 7.30, 7.32 to 7.34 |
| F-29 | Tailscale: direct or relayed, be a peer relay, an own coordination server | T2 | M | tailscale | ARCH design | features 7.35 to 7.37 |
| F-30 | Tailscale: install it from the Software page | T2 | S | links | ARCH design | features 7.22 |
| F-37 | Relay: printers and casts found across chosen networks (mDNS, SSDP, broadcasts) | T2 | M | relays | ARCH design, OW-10 | features 9.11, 9.12 |
| F-38 | Relay: DHCP relay | T3 | S | relays | ARCH design, OW-10 | features 9.1 |
| F-39 | Relay: group TV (IGMP proxy) | T3 | M | relays | ARCH design, OW-10 | features 9.13 |
| F-40 | Relay: Wi-Fi bridge links (WDS, client bridge) on radios that can | T2 | M | relays | ARCH design, OW-10, a radio that lists 4-address mode | features 9.3, 9.4; drop-in 8.1 #3 |
| F-41 | Relay: mesh, and more access points set up from one place | T3 | L | relays | ARCH design, OW-10 | features 9.5, 9.6 |
| F-42 | Relay: wake packets passed on from another network | T3 | S | relays | ARCH design | features 9.15 |
| F-43 | Relay: IPv6 passed down when the provider gives one small block | T3 | M | relays | ARCH design, O23 | features 9.18 |
| F-46 | Notices: tell me when something is wrong (and when a new device joins) | T1 | L | observability | ARCH design | features 11.35, 8.25 |
| F-47 | History that lasts: by hour and day, across restarts, per device, as a file | T2 | L | observability | ARCH design | features 11.23, 11.24, 11.27; architecture O4 |
| F-48 | Device history: joined, left, first seen | T2 | M | observability | ARCH design | features 11.25 |
| F-50 | Numbers not read yet: free space, the queue's drops and delay, running programs | T2 | M | observability | ARCH design | features 10.12, 11.12, 11.13; the lead's integration list |
| F-52 | Pages that change while you watch | T2 | L | observability | ARCH design, web merge | features 11.14; plan.md Wave C "live" |
| F-5 | A picture of what hangs where (network map) | T2 | M | observability | ARCH design | features 2.10; architecture O13 |
| F-45 | A monthly allowance, with a warning | T2 | M | observability | ARCH design, F-46 | features 10.11 |
| F-33 | Ad block: who asked for what, counts per device, charts over days | T2 | L | observability | ARCH design, OW-14 | features 5.16, 8.11, 8.12 |
| F-49 | What a device talks to | T3 | L | observability | ARCH design, a privacy decision | features 11.26 |
| F-51 | Numbers for outside tools: a metrics page, or SNMP | T3 | M | observability | ARCH design, OW-13 | features 11.46, 11.47 |
| K-26 | The health tick takes the lifecycle only to copy the machine | Low | S | observability | web merge | swarm-web needs |
| K-17 | The live graphs page has no top bar and no time axis | Low | M | observability | F-52 | swarm-ux open 12 |
| K-21 | Not started: the lifecycle page as a timeline, a 404 page, the guide's chapters as rows | Low | M | pages | the critic's round | swarm-ux open |
| K-22 | The keep countdown and the agent-waiting banner were styled but never seen live | Low | S | UX critic | apply mode, or an agent's plan | swarm-ux open |
| O5 | The final look and motion (the critic's first round: 5 of 10) | T2 | L | pages | the critic's `UX-n` tickets | architecture O5; features 14.15 |
| F-11 | Two radios at once (a network per band), band steering, 6 GHz | T1 | L | wifi | a board with two access point radios | features 4.11 to 4.13 |
| W-2 | 160 MHz for the hostapd way | T3 | M | wifi | OW-9 | swarm-wifi W-2; features 4.14 |
| F-13 | Send a device off the Wi-Fi | T2 | S | wifi | O20 | features 4.28 |
| F-14 | The router picks its channel by itself | T1 | S | wifi | O19 (the same rule: nothing moves by itself) | features 4.9 |
| F-15 | An open guest Wi-Fi that is still scrambled (OWE); 802.11r with WPA3 | T3 | M | wifi | | features 4.31 |
| F-16 | Read Wi-Fi 7 widths | T3 | S | wifi | | features 4.16; swarm-board "Not done" |
| W-3 | Keep the last scan answer a few minutes, so neighbours do not vanish after 30 s | Low | S | lifecycle | | swarm-wifi W-3 |
| W-4 | A timetable note that reads as news, not as a failure | Low | S | lifecycle | | swarm-wifi W-4 |
| K-30 | A port's top speed on a board wick does not know | Low | S | machine | | swarm-board "Not done" |
| F-2 | IPv6 through a tunnel (6in4, 6rd) | T3 | M | links | a public IPv4 address to test on, or O29 | features 1.21; drop-in 8.2 #53 |
| F-4 | A plain access point mode: no sharing, no pool | T2 | M | subnets | a decision on the rule "never bridge the uplink" | features 2.8, 5.6 |
| F-17 | DNS over HTTPS | T2 | M | subnets | O25 (the same files) | features 5.10 |
| F-19 | A resolver of the router's own (Unbound) | T3 | M | subnets | O25 | features 5.17 |
| F-22 | The fast path (flow offloading) | T3 | M | firewall | a board check (O22) | features 6.20 |
| F-23 | WireGuard: when each end last spoke, and its bytes | T2 | S | tailscale | PC-2 (a netlink read), or `wg` | features 7.6 |
| F-24 | WireGuard: bring in a provider's file; more than one tunnel | T2 | M | tailscale | the tailscale lane (the same job) | features 7.7, 7.8 |
| F-34 | Ad block: safe search | T2 | S | shield | S-1 | features 8.19 |
| F-36 | Watch for attacks inside the traffic | T3 | L | | no decision yet | features 8.24 |
| F-44 | Shaping that follows a line whose speed changes | T3 | M | | | features 10.10 |
| F-53 | A health check over HTTPS | T3 | S | observability | | features 11.31 |
| F-54 | Search and filter the logs | T3 | S | pages | | features 11.41 |
| F-56 | Set wick up from the browser the first time | T1 | M | install | F-55; SEC's view on who may set the first password | features 12.13 |
| F-57 | A Raspberry Pi out of the box, proven on a Pi | T1 | M | install | a Pi (plan.md Wave E), OW-3 | features 12.14; swarm-board "Not done" |
| F-58 | wick updates itself, with a way back | T1 | M | install | OW-11 | features 12.11 |
| F-59 | A wick image for a router model: the base, a seam for the service manager, plain ways, switch ports, upgrade by image | T1 | L | image | O29, OW-2 | features 2.6, 12.15, 12.16; drop-in 5 to 7 |
| F-60 | Lights that mean something; a reset button that works | T2 | M | image | O29, OW-13 | features 12.19; drop-in 8.1 #19 |
| F-61 | Bring settings from OpenWrt | T2 | M | | | features 12.9 |
| F-62 | Pages in other languages | T2 | L | pages | | features 12.26 |
| F-63 | A USB drive shared at home (a storage package) | T2 | L | | OW-13 | features 13.1; drop-in 8.1 #6 |
| F-64 | Certificates and one front door for home services | T3 | L | links | | features 13.6, 13.7 |
| F-65 | More admins; an account that may only look | T3 | M | door | | features 14.7 |
| F-66 | An OpenVPN client | T2 | M | tailscale | OW-12 | features 7.10 |
| K-28 | Settings from DD-WRT: what is still left out (doors for chosen senders, priority rules, VLANs, tunnels' keys, the public name, a second radio, a third Wi-Fi name) | T2 | M | | F-21, F-20, F-6, F-11 | drop-in 10.3 |
| K-29 | After the web merge: measure memory under a crowd on the board; a watchdog ping so a hung wickd is started again | Low | M | door | web merge, O22 | swarm-web 7 |
| K-31 | Small parts the job pages say are not built: a usage period from a chosen day; sticky timeouts in load balancing; names through a tunnel's own name server; probes tied to one uplink; a secret per RADIUS server | T3 | M | | | parity, Status lines of usage, load-balancing, road-rules, health-checks, wireless-network |
| NW-11 | The road rules page's where-from warning: parity says it reads one switch only; the code now reads more | Low | S | NET to confirm | | parity, road-rules Status; `road_rules/mod.rs` 329 to 333 |
| PC-2 | Fewer programs started: plain file reads for seven small tools, then netlink for `ip`'s reads | T3 | L | standards 4 | PC-1, a measurement on the board | swarm-compare PC-2; comparison 5.2 |
| PC-5 | wick and DD-WRT side by side in a virtual machine (workloads W1 to W7) | T2 | L | | OW-1 | swarm-compare PC-5; plan.md Wave E |
| O26 | Three jobs read the job list from the registry (a cycle a test pins) | Low | M | ARCH | ARCH design | architecture O26 |
| O28 | Handover plans for the wireless network and for schedules | T3 | M | wifi | O14 (to be tried on the board) | architecture O28 |
| O1 | Who owns the radios on the board, settled job by job | T3 | S | | O14 | architecture O1 |
| O10 | Agent tokens that run out | T3 | S | door | O22 (a clock the board can trust) | architecture O10 (rest); features 14.12 |

## Done

| id | What | Fixed in |
|---|---|---|
| BB-C1 | A crash or stop in the keep window left the last step applied, while the journal said "undone" (Critical) | `0440541` |
| RQ-H1 | The journal check skipped an oversized file and still said every line follows (High) | `23c0a26` |
| RS-01 | Two tests used fixed `/tmp` folders and failed when runs overlapped (Medium) | `d6d166e` |
| LN-3 | 40 MHz on 2.4 GHz was planned without a word | `01379d5` |
| P-E4 | The concept hands a job's numbers to the server (`Concept::metrics`) | `c62fbd2`, merged `62eb3ad` |
| P-E5 | Every manual chapter is held to the explained-concepts test (no chapter is exempt) | `3d8f40d`, merged `3158926` |
| swarm-ui needs | A long time reads as days, hours and minutes | `485d5d6` |
| swarm-ui needs | The numbers grid, the folds and the Concepts link are styled | `5e3ab26` |
| swarm-wifi needs, swarm-shield needs | Pages wider than a phone's screen (the Wi-Fi, Blocklist and Status pages) | `3c6006f` |
| swarm-ux round 1 | The "?" jumped a row when its help opened | `6333478` |
| swarm-look 5 | A layout names its skin; the glance reads by declaration (now A149, A150) | `d7e3f0f` |
| swarm-monitor decisions | Pictures after anchors; watched numbers as data (now A151, A152) | `ec0a52b` |
| swarm-engineer needs | The engineer's manual links the course | on `dev/firmware` (`docs/engineering/README.md`) |
| the lead's integration list | Numbers the ui member could not read: the uplink's bytes (Usage), whether the next router answers (the auto check), temperature (This board) | `203de13`, `a180e92`, `2ee50c7` |

## Won't do

Decided against, with the reason. Do not file these again; argue with the reason instead.
[features.md](features.md) carries each row. Thirteen more rows there are marked †: decided
against earlier, and asked about again in OW-10, OW-12 and OW-13.

| What | Why | Decided in | Features |
|---|---|---|---|
| Apps opening doors by themselves (UPnP, NAT-PMP, PCP); port triggering | any device at home, malware too, could open a door to itself | standard A-07; parity 2.1 rows 35, 36 | 6.9, 6.10 |
| A list of devices that may join the Wi-Fi; one-button pairing | a hardware address is easy to copy; the WPS PIN can be guessed | standard K-04, G-06 | 4.23, 4.24 |
| A login server on the router (FreeRADIUS) | a server belongs elsewhere; Wi-Fi to an outside server is built | parity 2.1 row 19 | 4.22 |
| Old dial-in kinds and old tunnels (PPTP, L2TP, PPPoA, SoftEther, EoIP, GRE, VXLAN); IPsec for now | old, or with broken encryption; WireGuard and Tailscale do the job | parity 2.1 rows 1, 8, 21 | 1.12, 7.11, 7.12 |
| A mobile modem | no modem to test with; a wrong SIM PIN tried again locks the SIM | parity 1.29 #6 | 1.9 |
| Joined cables; a login on cable ports | it takes both ports and a special switch; rare at home | parity, home-network; 2.1 row 7 | 2.7, 2.9 |
| A sign-in page for guests | the wall gives the safety; a portal adds a login | parity 3.3 #87 | 3.15 |
| Raw rule text, scripts, a raw crontab, kernel switches by hand, Telnet | every change is a plan of declared commands | standard P-01, P-03; parity 1.28 | 6.21, 12.22, 12.23, 12.24 |
| Filters by keyword or URL; a proxy that strips ads | blind to HTTPS unless it breaks it | parity, access-rules and blocklist | 6.25, 8.20 |
| A speed test | tens of megabytes to a stranger's server | parity 3.3 #107 | 10.3 |
| Flow records sent out; packet capture | another way for data to leave; a shell's job | parity, usage and diagnostics | 11.48, 11.49 |
| A second router standing by | one board | parity 1.28 spare-router | 12.25 |
| A login line passed through, or served | a provider's job | parity 1.28 dial-in-server | 9.19 |
| Media, printers, a web server, Tor and proxies, containers, a company's tunnel, the provider managing the router | not a router's job in this package; TR-069 hands control away | parity 1.28 | 13.2, 13.3, 13.8 to 13.12 |

Out of reach, so not tickets either: a DSL modem inside the router (1.13); routers with closed
Wi-Fi drivers, 4 MB of flash or MIPS processors (12.17).

---

## Lanes and order

A lane is the work one builder owns, in its own worktree and branch. Two lanes never own the
same file. The shared files take **added lines only**: `registry.rs`, `jobs/mod.rs`,
`programs/mod.rs`, `simulated.rs`, the three layout files, `GLOSSARY.md`, the fixtures README.
At most six lanes run side by side.

The order: what is Critical or High first; then what the owner named; then the standards pass,
with renames last because they touch every file.

### Step 0: one merge (the lead)

Merge `dev/swarm-web`. It is finished. It changes thirteen files in `server/src/` and adds
three, and three lanes of wave 1 (lifecycle, door, shield) own some of those files next.
Nothing in `server/src/` starts before it.

### Wave 1: now (six lanes)

Nothing Critical is open. Every open High is here, except RQ-H2, which the web lane holds.

| Lane | Tickets, in order | Files it owns |
|---|---|---|
| firewall | RQ-H3, RQ-M1, O16, F-21 | `programs/nft.rs`; `jobs/gatekeeper/`, `jobs/door_forwarding/`, `jobs/address_sharing/`, `jobs/access_rules/`; the one line that holds a ruleset in `jobs/tunnel/tailscale.rs` |
| lifecycle | RQ-H4, RQ-M2, RQ-M3, RQ-L2, BB-M1 | `server/src/lifecycle.rs`; `packages/router/src/concept.rs`, `applier.rs`; one added function in `registry.rs` |
| door | BB-H1, K-1, BB-M3, BB-M4, BB-M5 with RQ-L4, RQ-M5, then BB-L2, L3, L4, L5, L7, L9, L10, K-27 | `server/src/guard.rs`, `account.rs`, `mcp.rs`, `api.rs`, `pages.rs`, `main.rs`, `config.rs`; `packages/router/src/journal.rs` |
| shield | S-1, S-2, K-2, F-32, F-31 | `jobs/blocklist/`; `programs/dnsmasq_conf.rs`, `dnsmasq_log.rs`; `server/src/helper.rs`, `boot.rs`; `core/src/reach.rs` if S-1 needs a new kind of look |
| machine | PC-1, RQ-L1, LN-5, LN-6, LN-2, LN-4, F-18 | `packages/router/src/linux.rs`, `no_links.rs`; `programs/journalctl.rs`; `fixtures/` (added files); `jobs/name_lookup/`, `jobs/admin_access/`; `jobs/home_network/nm_bridge.rs` |
| install | F-55 | `server/src/install.rs` (new), `cli.rs`; `server/systemd/`; README "Run it on the board"; one added line in `main.rs`, handed to the door lane |

What waits for what inside the wave, and where two lanes meet:

- F-31 after S-1: a new list must not bring its text into memory.
- BB-M5 and RQ-L4 are one change.
- S-1 needs a verb in the helper, which is why the shield lane owns `helper.rs`.
- RQ-H3 changes the inside of `programs/nft.rs` and keeps its public functions, so the
  fourteen jobs that read a ruleset do not change. If one must, that line goes to its lane.
- RQ-M3 ends with two places that change the machine outside a plan (`health.rs`, `boot.rs`).
  Those two lines go to the lanes that own the files; the lifecycle lane writes the rule and
  its test.
- RQ-M5 keeps the last undo as a typed value. The value lives in `lifecycle.rs`: the
  lifecycle lane adds it, the door lane reads it.

### Wave 2: when the architect's designs are merged (six lanes)

The owner's named features. The first four wait for the **ARCH design**; the last two wait for
nothing and may start as soon as a wave 1 lane is free.

| Lane | Tickets, in order | Files it owns | Waits for |
|---|---|---|---|
| subnets | O25, NW3-01, F-3, F-7, F-8, F-9, then F-6, F-4, F-17, F-19 | `jobs/home_network/`, `jobs/address_pool/`, `jobs/name_lookup/`, `jobs/ipv6/`, `jobs/guest_network/`, `jobs/traffic_shaping/`; `programs/dnsmasq.rs` | ARCH design (sub networks); the machine lane's merge; F-6 also the wifi lane's; F-9 also S-1 |
| tailscale | F-25, F-26, F-29, F-28, F-27, then F-24, F-23, F-66 | `jobs/tunnel/`; `programs/tailscale.rs` | ARCH design (Tailscale); F-27 also NW3-01; F-66 also OW-12 |
| relays | F-37 to F-43, in the order the owner's answer gives | what the design names (a new job is a new folder and added lines in `registry.rs` and `jobs/mod.rs`) | ARCH design (relays); OW-10 |
| observability | F-46, F-47, F-50, F-48, F-52, F-5, F-45, then F-33, F-49, F-51, F-53; K-26, K-17 | `jobs/health_checks/`, `jobs/usage/`, `jobs/devices/`, `jobs/system/`; `packages/router/src/monitoring.rs`; `server/src/monitor.rs`, `pictures.rs`, `health.rs`, `auto_check.rs`, `graphs.rs`, `steady.rs`; `core/src/history.rs`, `metric.rs` | ARCH design (observability); F-33 also OW-14; F-51 also OW-13 |
| wifi | F-10, F-12, W-1, K-5, K-6 | `jobs/wireless_network/`; `programs/iw.rs`, `hostapd.rs`; one added line in `server/src/monitor.rs` (a picture's name) | nothing |
| pages | O20, BB-M2, BB-L1, BB-L6, BB-L8, K-11 to K-16, K-18 to K-20, K-23 to K-25 | `core/src/field.rs`, `screen.rs`, `node.rs`; `server/src/html.rs`, `text.rs`, `new_end.rs`, `style.css`, `base.css`, `skins/`; one changed item in `layouts/tabs.json` (K-12, by the lead) | the lifecycle lane's merge (O20 needs a one-time request in the lifecycle) |

Two small lanes take a free place when one opens: **links** (F-1, O27, K-3, F-20, K-4, F-35,
then F-30 once the Tailscale design is in; it owns `jobs/uplink/`, `jobs/hosting/` and
`jobs/software/`) and **docs** (LN-1, K-7 to K-10, P-L1; it owns files under `docs/` only,
and leaves `plan.md`, `architecture.md` and `GLOSSARY.md` to the lead). If the relays lane
still waits for the owner, its place goes to links.

The round-4 departments' tickets arrive during wave 1. The lead puts each Critical or High
one at the head of the lane that owns its file.

### Wave 3: the standards pass (one group at a time)

Each group touches most files, so the groups run one after another, after the feature waves
are merged. This is plan.md's Wave D.

| Group | Tickets | Why here |
|---|---|---|
| standards 1: tests and lints | RS-02, RS-07, RS-08, P-L2 | tests that cannot pass by accident come before anything is renamed |
| standards 2: the documentation gate | RS-03, with the `DOC` tickets | `cargo doc` with broken links as errors, then the missing comments, core first |
| standards 3: errors and journal writes | RS-05, RS-04 | one helper for journal writes; `FromStr` on the 50 parsers |
| standards 4: memory and speed, the rest | RQ-L3, RQ-L6, RQ-L7, PC-2 | what the High fixes of wave 1 left |
| standards 5: readability and renames, last | RS-06, RS-09, RS-10 | `settings` for `s` and split lines touch every file: nothing else may be open |

### With the owner (never without)

Plan.md's Wave E. Each waits for an answer in the Owner column.

| What | Tickets | Waits for |
|---|---|---|
| The first apply-mode run on the board | O14, O22, then O1, O28, F-22, K-29 | OW-7, OW-8; the owner present |
| wick and DD-WRT side by side | PC-5 | OW-1 |
| A Raspberry Pi trial | F-57 | a Pi; OW-3 |
| The first image | F-59, F-60, F-2 | O29, OW-2 |

---

## Round metrics

The owner: *"If a round of testing is done, tell me the metrics."* The lead adds a row to each
table after every round.

### Tickets

"Filed" counts what a round's departments filed. "Real" is what the lead and the builder
agreed is a true finding. The baseline row counts what was known before any department filed.

| Round | Commit | Filed | Real | Fixed | Still open | Critical open | High open | Medium open | Low open | Features open (F and tiered) |
|---|---|---|---|---|---|---|---|---|---|---|
| Baseline (planner) | `2ee50c7` | — (no department had filed yet) | — | 14 closed since round 3 judged (6 of them with an id) | 186 | 0 | 5 | 17 | 63 | 79 (T1 12, T2 41, T3 26), and 22 questions for the owner |
| Round 4 | | | | | | | | | | |

Open at the baseline, by where the ticket came from:

| From | Critical | High | Medium | Low | T1 | T2 | T3 | Owner questions | All |
|---|---|---|---|---|---|---|---|---|---|
| `F` | 0 | 0 | 0 | 0 | 11 | 35 | 20 | 0 | 66 |
| `K` | 0 | 0 | 1 | 28 | 0 | 1 | 1 | 0 | 31 |
| `O (architecture, open)` | 0 | 0 | 1 | 2 | 0 | 3 | 3 | 8 | 17 |
| `BB (research black box)` | 0 | 1 | 5 | 10 | 0 | 0 | 0 | 0 | 16 |
| `RQ` | 0 | 3 | 5 | 7 | 0 | 0 | 0 | 0 | 15 |
| `OW` | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 14 | 14 |
| `RS` | 0 | 0 | 3 | 6 | 0 | 0 | 0 | 0 | 9 |
| `LN` | 0 | 0 | 0 | 5 | 0 | 0 | 0 | 0 | 5 |
| `W` | 0 | 0 | 0 | 2 | 0 | 1 | 1 | 0 | 4 |
| `PC` | 0 | 0 | 1 | 0 | 0 | 1 | 1 | 0 | 3 |
| `S` | 0 | 1 | 1 | 0 | 0 | 0 | 0 | 0 | 2 |
| `P-E, P-L` | 0 | 0 | 0 | 2 | 0 | 0 | 0 | 0 | 2 |
| `NW (networking judges)` | 0 | 0 | 0 | 1 | 1 | 0 | 0 | 0 | 2 |
| **All** | 0 | 5 | 17 | 63 | 12 | 41 | 26 | 22 | 186 |

The same 186, by column:

| Column | Tickets | Critical | High | Medium | Low | T1 | T2 | T3 | Questions |
|---|---|---|---|---|---|---|---|---|---|
| Owner | 22 | | | | | | | | 22 |
| Doing | 3 | 0 | 1 | 1 | 1 | | | | |
| Ready | 84 | 0 | 4 | 16 | 52 | 4 | 7 | 1 | |
| Backlog | 77 | 0 | 0 | 0 | 10 | 8 | 34 | 25 | |
| **Open** | **186** | **0** | **5** | **17** | **63** | **12** | **41** | **26** | **22** |
| Done | 14 | | | | | | | | |

Counted by a script from the tables above, which also checks that no id is on the board
twice, that every ticket [features.md](features.md) names has a row, and that every Ready
ticket is in a lane of the order.

### By department (filled from round 4 on)

| Round | NET | SEC | BB | RUN | DOC | UI | UX | ARCH | Total filed | Real | Fixed in the round |
|---|---|---|---|---|---|---|---|---|---|---|---|
| Round 4 | | | | | | | | | | | |

### The program

| Round | Commit | Tests | Board binary (of 12,000,000 bytes) | Idle memory | Jobs | Ways | Numbers measured |
|---|---|---|---|---|---|---|---|
| Baseline | `2ee50c7` | 1,771 (core 116, router 1,368, concepts 5, server 282) | 7,738,472 (64 %) | 5.5 to 6.6 MB on the board (round 2, an older build); 12.6 to 18.5 MB on the Mac | 29 | 41 | 162 |
| Round 4 | | | | | | | |

The baseline's tests and size are the gate's at `2ee50c7`, as the lead wrote them for the
departments. One commit earlier the gate counted 1,717 tests and 7,641,608 bytes; the This
board job added the rest.

### Features ([features.md](features.md))

| Round | Commit | Built | Partly | Missing | Not planned | Out of reach | All | Built or partly, of what is not decided against |
|---|---|---|---|---|---|---|---|---|
| Baseline | `2ee50c7` | 166 | 33 | 77 | 43 | 2 | 321 | 66 % (partly counts half; 182.5 of 276) |
| Round 4 | | | | | | | | |

| The five named areas, baseline | Built | Partly | Missing | Not planned | All |
|---|---|---|---|---|---|
| Sub networks | 12 | 7 | 5 | 3 | 27 |
| Tailscale | 7 | 3 | 10 | 0 | 20 |
| Ad block | 12 | 2 | 6 | 1 | 21 |
| Relays (every kind) | 5 | 1 | 7 | 8 | 21 |
| Monitoring and observability | 23 | 2 | 11 | 4 | 40 |
