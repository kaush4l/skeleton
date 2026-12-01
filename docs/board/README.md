# The board

Every known piece of open work on wick-router, in one place. First filled by the planner on
2026-12-01 at `dev/firmware` `2ee50c7`. Brought up to date at `8437f28`, after all eight
departments of round 4 filed and scored, the architect's first designs were merged and the
owner set the bar; and again at `c81df48`, after ten lanes merged (eight of wave 1's nine, two of
wave 1b's four), the architect's second designs came in and two more lanes started. The lead
keeps it between those. What users expect, and where each feature stands, is in
[features.md](features.md). To count the board again after a merge:
`python3 -I scripts/board-count.py`.

## How this board works

The owner: *"Use jira board style of passing work to complete a task, pass them in parallel to
the testing for different departments, they add issues and we clean the backlog."*

**Who does what.** The **owner** says what is wanted and answers the Owner column. The **lead**
merges, runs the gate, moves tickets and reports each round. The **architect** designs how a
feature fits jobs and ways before it is built (`ARCH-n`). The **planner** lists what users
expect and turns gaps into tickets (`F-n`). A **builder** takes the tickets of one lane, in its
own worktree and branch; every fix has a test that fails without it, and its commits name the
ticket ids. A **test department** checks what was merged from one point of view and files
tickets. The **critic** judges the look and is never satisfied (`UX-n`).

**A ticket moves left to right.**

| Column | A ticket is here when |
|---|---|
| Backlog | it waits for something that has not started: a ticket that goes first, the owner, a board |
| Ready | it has a lane and a check that proves it done, and needs only a free place (or, where it says so, the merge of a lane that is running) |
| Doing | a builder's branch is named |
| Testing | it is merged on `dev/firmware`, the gate is green, a department is checking |
| Done | the department that filed it, or the lead by the ticket's own steps, saw it fixed |
| Owner | only the owner can decide it |
| Won't do | it was decided against; the reason stays, so nobody files it again |

**A ticket** lives in its department's file under [issues/](issues/): one line that says what
is wrong, then Kind, Where, Seen, Expected, To see it, Smallest fix, Checks when fixed. Severity
is Critical, High, Medium or Low ([standard.md](../standard.md) 1.1). A feature has a tier
instead: T1 nearly everyone, T2 common power user, T3 expert. Size is S (one file, a day), M
(one job, a few files) or L (a new job, or a seam many files meet at).

**Departments and their prefixes.** `NET` networking, `SEC` security by reading the code, `BB`
black box, `RUN` stability and speed, `DOC` documents, `UI` use, `UX` the critic, `ARCH` the
architect, `F` the planner. A department files at most 25 tickets a round, each one checked,
and names what is already known instead of filing it again.

**"Same root as"** in a row's last cell means two tickets are one fix. The fix closes both.

**The bar.** The owner, 2026-12-01: *"Nothing below a 9.5/10 in each area."* Every department
scores its area out of 10 each round, and rounds go on until no area is under 9.5. The scale:
**10** you would put your name to it as it stands; **9.5** only matters of taste are left;
**8** no High, a few Medium; **6** it works for the careful, Highs are open; **4** basic tasks
fail. With its score a department names the shortest list of tickets that reaches 9.5, and
what no ticket covers yet.

**After every round of testing the lead reports the metrics** (the last part of this page).

### Ids on this page

Older ids keep their names. Where a finding had no id, the planner gave it one.

| Prefix | From | Note |
|---|---|---|
| `NET-`, `SEC-`, `BB-`, `RUN-`, `DOC-`, `UI-`, `UX-`, `ARCH-` | this round's departments, [issues/](issues/) | `BB-1` to `BB-12` are the black-box department's. DOC-21 was filed by the lead with the docs builder and is not in the issue file |
| `RS-` | [research-standards](../judging/research-standards.md) | |
| `RQ-` | [research-quality](../judging/research-quality.md) | |
| `BB-H1`, `BB-M1`…, `BB-L1`… | [research-blackbox](../judging/research-blackbox.md) | its bare ids (H1, M1, L1) with `BB-` in front. Not the department's `BB-1`…, and not the standard's test plans `BB-01` to `BB-22` |
| `LN-` | the learn member's findings | |
| `W-`, `S-`, `PC-`, `P-E`, `P-L` | proposals of the wifi, shield, compare, engineer and learn members | |
| `NW3-01`, `NW-11`, `BB3-01`, `BB3-02` | the round 2 and round 3 judges | |
| `O` + number | the Open table of [architecture.md](../architecture.md) | O30 is the question this page first called OW-3. O31 and O32 are what it first called K-29 |
| `OW-` | a question for the owner that had no id | planner. OW-22, the space study as one item, is Q1 to Q9 now; OW-23 to OW-25 came with the second designs |
| `K-` | known from a member's, a department's or a builder's record, with no id of its own | planner. K-29 is O31 and O32 now; K-32 is DOC-21; K-41 to K-62 are what the builders of waves 1 and 1b asked of others or saw on the way, with three the architect saw |
| `F-` | a feature users expect: [features.md](features.md) | planner; F-67 to F-82 came with the architect's designs and the departments' gaps; F-83 to F-85 are the owner's three epics; F-86 is the first-start path |
| `ST-`, `MS-`, `CR-` | the stories of the architect's second designs ([swarm-architect-2](../judging/swarm-architect-2.md) 1.7, 2.9, 3.7) | each sits under its epic and has its tier: ST under F-83 (the state view), MS under F-84 (the two memory scenarios), CR under F-85 (the code rule). Where a story is an `ARCH` ticket, the `ARCH` row carries it: MS-2 is ARCH-16, MS-3 ARCH-19, CR-3 ARCH-18, CR-4 ARCH-13, CR-5 ARCH-14, CR-6 ARCH-15 |
| `Q` + number | the nine choices of [the space study](../research/space.md) | the page the owner has; in the Owner list |

The stories of the architect's first designs (N1…, T1…, R1…, M0…) are named in the last cell
of the ticket that carries each. Its proposed decisions P-1 to P-31, and the builders' own, are
in "Lanes and order".

---

## Owner

One list, ordered by how much work waits on each answer. The groups follow the order the work
comes in: the nine choices of [the space study](../research/space.md), which is the page the
owner has now; the picks wave 2 needs; what the second designs ask; then the older questions.
Inside a group, the answer that frees the most comes first. "Waits" counts the tickets that
cannot start, or cannot finish, without the answer. The first choice is the advice, where
there is one. Nothing that waits on a question moves until the owner answers.

**What blocks work today.** Four of the study's nine choices block the memory scenarios
(F-84): **Q1, Q3, Q5 and the second half of Q7**. The other five block nothing: the study's
first option is built as a named default, and the owner curates the number when ready.
**OW-19** holds the one High that has no lane (UI-3). **OW-15** and **O25** hold 21 of
wave 2's tickets between them. **OW-7** holds every number only the board can show.

| id | Group | Question | Choices | Waits | What waits on it | Source |
|---|---|---|---|---|---|---|
| Q1 | space study | One switch for the two memory scenarios, or many? | (a) one word, `profile`, in `wickd.json`: `small` or `roomy`. It sets every cap's default; any single cap can still be set by hand; the installer writes the first value from the memory it finds and says so; wickd never changes it by itself. (b) the same switch, and the installer always writes `small`. (c) only today's separate caps: about twenty numbers tuned by hand, and no test can name "the roomy machine" | 3 | MS-1, then MS-4 and MS-8, and with them the second scenario's gate (MS-7). ARCH-16, ARCH-19 and the ledger are the same under every answer and do not wait | space study Q1; swarm-architect-2 2.2, 2.8, 7; P-25 |
| Q3 | space study | What may one password check cost on a small router? | (a) small: 7 MiB and five passes; roomy: 19 MiB and two passes (today's). The same strength by OWASP's list; a hash made at one cost is checked at the other and replaced at the next correct login. (b) 19 MiB everywhere (today): one login holds as much as the small router's whole idle budget. (c) 47 MiB and one pass on roomy: more memory, no more strength | 1 | MS-5, with the security department's review. Since the door lane merged, an agent's token is checked this way once for each start of wickd, not on every call (BB-H1, in Testing) | space study Q3; swarm-architect-2 2.6, 7; P-31 |
| Q5 | space study | Where does a month of monitor history live? | (a) small: an hour of detail and a day of p99s in memory (today); roomy: the same, and 30 days written to a file once an hour (about 16.6 MB of disk for 16 checks). (b) roomy keeps the 30 days in memory (16.6 MB). (c) a day for everyone (today) | 1 | MS-6: two designs, not two numbers. A file is one more writer, and wear on flash | space study Q5; swarm-architect-2 2.8, 7 |
| Q7 | space study | How many backups are kept, and may a full list remove its oldest? | (a) small 5, roomy 50, and a full list removes its oldest by a plan (the study's advice; the architect gives none on the removing). (b) 10 everywhere, and a new backup is refused when the list is full (today). (c) 100 on roomy | 1 | the second half only: removing the oldest is wick deleting the owner's data by a rule, so the backups row of MS-4 waits for it. The number blocks nothing | space study Q7; swarm-architect-2 2.8, 7 |
| Q2 | space study | The memory budgets | (a) small: 20 MB idle and 48 MB at the worst moment; roomy: 64 MB and 320 MB; both held by the gate and checked on the board. (b) 20 MB idle for both, and no budget for the worst moment. (c) roomy only, which gives up routers with 128 MB | 0 | nothing: the numbers of (a) are built as named defaults and the owner curates each. MS-7 holds whatever they are | space study Q2; swarm-architect-2 2.3, 2.7, 7; P-28 |
| Q6 | space study | How big may block lists be? | (a) small: 85,000 names; roomy: 1,000,000 (a 47 MB file; dnsmasq about 100 to 150 MB, estimated). (b) today's path. (c) roomy 2,000,000 | 0 | nothing: lists by reference are merged (S-1, in Testing). One thing to settle with the answer: the shield lane has since made 150,000 names the default for every router, so that each offered list can be chosen alone (UI-1); the study's "small: 85,000" did not know that | space study Q6; b1-shield |
| Q8 | space study | Plans and looks kept | (a) small: 8 plans, and a look reused for 2 s; roomy: 64 plans and 10 s. (b) 32 plans and 2 s for both (today). (c) roomy reuses a look for 30 s: faster pages, numbers up to 30 s old | 0 | nothing: the answers row waits for ARCH-17, not for the owner; the plans' bound is merged (RQ-H4, in Testing) | space study Q8 |
| Q9 | space study | Connections at once | (a) small 64, roomy 512, and 8 for one address in both. (b) 256 for both (today). (c) small 32, roomy 1,024 | 0 | nothing: the send limit it waited for is merged (RUN-3, in Testing) | space study Q9 |
| Q4 | space study | How big may the journal get? | (a) small: 1 MiB and four put-aside files (5 MiB, today's); roomy: 16 MiB and eight (144 MiB, about a year and a half of a busy home). (b) 5 MiB everywhere. (c) on 16 MB of flash, the journal in memory and only change lines on flash: lines are lost at a power cut | 0 | nothing: the mend it waited for is merged (RUN-1, in Testing) | space study Q4 |
| OW-15 | wave 2 | Does Tailscale become a job of its own, and is it called the "Anywhere network"? | (a) a job of its own, with that name; (b) a job of its own, with a name the owner picks; (c) it stays a way of the tunnel | 12 | ARCH-5, then F-25, F-26, F-27, F-28, F-29, F-72, F-73, F-74; and F-30, F-23, F-24, which follow ARCH-5 | swarm-architect 2, 8; P-8 |
| O25 | wave 2 | Does each network get a name and address server of its own? | (a) yes: every routed network gets its own dnsmasq, with one folder for each network; (b) no: NetworkManager's one folder stays, so guests can look up home names and IPv6 runs on one network only | 9 | F-68, then F-69, F-70, F-71, F-38, NW3-01, F-9, F-17, F-19 | swarm-architect 1, 8; P-6; architecture O25 |
| OW-19 | wave 2 | A task that takes several jobs: one Keep for each, or one for all? | (a) a recipe: a few answers fill each job's form; the answers are kept, and each job's step is proposed, checked, applied and kept on its own when its turn comes; (b) one plan across jobs with one Keep, which changes "one change at a time" (A55) | 4 | F-7, UI-3 (a High: six plans to open a door), F-86, F-27. The second designs moved the recipes up: they are what makes several networks usable at all | swarm-architect 8; swarm-architect-2, its first table; P-7 |
| OW-18 | wave 2 | May the router send news by itself? | (a) yes: to the one place the owner armed, a few messages an hour at most, naming no device; arming a place is a high-impact plan; (b) no: news stays on the pages | 3 | F-46, then F-45 and F-74's message | swarm-architect 4, 8; P-17 |
| OW-16 | wave 2 | May wick ever turn Tailscale off? | (a) yes: only by the owner's own plan, from a session that does not come in through it, undone by itself without Keep; never a logout; (b) never: by hand, as today | 2 | F-25 (its Connected switch), F-73 | swarm-architect 2, 8; P-9 |
| OW-17 | wave 2 | May each device's history be kept? An earlier decision (A99) said never | (a) only when the owner turns it on: the owner alone sees it, for a set number of months, never through the numbers door or an agent; (b) never | 1 | F-47 | swarm-architect 4, 8; P-18 |
| OW-20 | wave 2 | Access point mode: may the uplink be bridged into the home network? | (a) no: the rule stays (today); (b) yes, as a recipe over five jobs, with what the gatekeeper guards changed. The architect gives no advice | 1 | F-4 | swarm-architect 3.1, 8 |
| OW-21 | wave 2 | Will the owner make the recordings the designs need, at the board? (Two shared networks at once; hostapd with more names; the whole Tailscale status; avahi's file; a Wi-Fi list after a scan; and, from wave 1, the firewall while a pause runs.) | (a) yes: each is cleaned by the script before it enters the repository; (b) later: the lanes build against made-up boards and say so | 0 | nothing stops: F-29, F-6, F-68, F-37 and F-1 work from made-up boards until then | swarm-architect 1.5, 2.6, 3.4, 4.6; b1-shield |
| OW-10 | wave 2 | What does "relay" mean in "a sub network, tailscale, ad block, relay"? | (a) the Wi-Fi relay: join another Wi-Fi and serve your own, as the board does today (the architect's reading); (b) the Tailscale kinds: offering a home network, a way out, a helper (the planner's reading); (c) the address relay (DHCP); (d) the finder: printers and TV across networks; (e) all of them | 0 | nothing: every kind has a place in the design. The answer sets the order inside the relay lane | [features](features.md) 9; swarm-architect 3.1 |
| OW-23 | second designs | What may an agent see of the state? | (a) everything open; for personal tables (devices seen, devices on the Wi-Fi, addresses handed out, the air, the system's log, the Tailscale network) and for who is at the door, the count only; nothing secret; (b) the same, and the rows the Devices page shows, for a token that has the owner's word to see who is at home (K-1); (c) nothing personal on any door: `look` is narrowed to match | 1 | ST-8 (the agent tool `state`) | swarm-architect-2 1.5, 7; P-23 |
| OW-24 | second designs | Does the owner's own state page show personal rows at once, or behind one more click? | (a) at once, as the design is drawn; (b) behind one more click | 0 | nothing: ST-6 builds (a), and the other is one switch | swarm-architect-2 7 |
| OW-25 | second designs | The code rule's three limits | (a) a function at most 100 lines, a file at most 1,500 lines outside its tests, nesting at most 6 levels: 71 known exceptions as built, each with a ticket; (b) the owner's own numbers: tighter makes the list of exceptions longer, looser makes it shorter | 0 | nothing: CR-1 is merged with (a), and each limit is one named constant the owner may move | swarm-architect-2 3.4, 7; P-29; b2-structure P-1; ARCH-15 |
| OW-7 | older | May wick's five service units be enabled on the board (first guard, helper, the two boot stages, wickd)? | (a) yes, the owner present: `nft -c -f` of both guard files first, observe mode first; (b) not yet: keep running it by hand, read-only | 9 | O14, O22, O31; then O1, O28, F-22, NW3-01; RUN-4 and RUN-5, which only the board's own allocator settles; and every row of "Only the board can show" | [round2-board](../judging/round2-board.md) "Not tried"; architecture O22 |
| OW-8 | older | May the board be cleaned before that run, and of what? The repository knows only what was recorded: three container bridges, two unused hotspot profiles, throwaway folders of the read-only runs | (a) leave everything; (b) only what wick's own runs left; (c) the unused profiles and container networks too | 1 | O14 | the lead's brief; [parity](../parity.md) part 0 |
| OW-13 | older | Which earlier "not planned" decisions do the words "every possible feature" open again? The architect's designs open three (the finder, the address relay, the numbers door, with SNMP last). Still closed: a USB drive shared at home; lights and the reset button; upgrade by image; Wi-Fi bridge links and mesh | open or keep closed, one by one | 5 | F-63, F-60, F-59, F-40, F-41 | features † rows |
| O29 | older | What is the base under a flashed wick image? | (a) OpenWrt's base, wick owning the networking (the drop-in member's advice); (b) OpenWrt's base, wick driving its netifd and UCI; (c) Buildroot; (d) no image: stay a service on Debian-family systems | 3 | F-59, F-60, F-2 | architecture O29; drop-in 5 |
| O19 | older | May wick act by itself when the network fails: take a dead uplink out, restart an uplink? | (a) yes, by a standing approval bound to the plan's shape, a few times an hour at most; (b) failover only, never a restart; (c) no: it tells, the owner applies (today) | 2 | features 1.16, 11.36; a Wi-Fi channel moved on a timetable is the same kind (NET-15 with F-14, their second half); ARCH-12 goes before it | architecture O19; b1-wifi |
| OW-4 | older | May cargo-deny and cargo-audit be installed on the gate machine? Until then every gate, and every builder's record, says "supply chain: NOT CHECKED" | (a) install both at pinned versions; (b) leave them out | 1 | the gate's step 5; RS-10 | every member's and builder's record |
| OW-2 | older | May the files for the drop-in be downloaded? Rust targets (x86_64, ARMv7); OpenWrt's ImageBuilder for x86-64 (41.5 MB) with a ready image (12 MB); for the R7800 (206 MB) with DD-WRT's way back (30 MB); for the DL-WRX36 (99 MB, 62 MB); the release's source files if an image is ever shipped | (a) step 1 only, x86-64 in a virtual machine; (b) steps 1 and 2, the R7800 too; (c) not now | 1 | F-59 | [drop-in](../dropin/dd-wrt.md) 11 |
| OW-1 | older | May the files for the side-by-side with DD-WRT be downloaded? Two DD-WRT x86-64 images (full 521 MB, public 374 MB), the Ubuntu cloud image (621 MB), the Rust target `x86_64-unknown-linux-musl`, packages inside the guest. The full image needs a registered System Key | (a) all, and register the full image; (b) the public image only (no Wi-Fi tests); (c) not now | 1 | PC-5 | [comparison](../comparison/dd-wrt.md) 6.3 |
| O30 | older | Does a Raspberry Pi 4 matter (and the 400, CM4, 3B+, Zero 2 W)? Its processor lacks the instructions wickd's TLS needs, so wickd refuses HTTPS there | (a) for now: loopback and Tailscale only, TLS off, said on the Admin access page (the board member's advice); (b) then a second build with `ring` (C code), measured on a Pi 4 first; (c) the pure-Rust `rustls-rustcrypto` (its README says not for production); (d) Pi 5 and CM5 only | 1 | F-57 | architecture O30; [raspberry-pi](../boards/raspberry-pi.md) 6; DOC-2 |
| OW-11 | older | Who makes and keeps the key that signs wick's releases? wick's own update is refused until one is pinned | (a) make an Ed25519 key now, keep it off the machines, pin its public half; (b) at the first release | 1 | F-58 | parity, software Status; standard M-05, M-06 |
| OW-12 | older | An OpenVPN client, for people who come from DD-WRT with a VPN provider? | (a) a client-only way; (b) stay with WireGuard and Tailscale | 1 | F-66 | drop-in 8.2 #56 |
| OW-14 | older | A log of who asked for which name is personal data about everyone at home. Build it? | (a) never: counts only (today); (b) off by default, kept for hours, the owner only, never to an agent without consent | 1 | F-33 | name-lookup page; standard K-02 |
| O23 | older | An uplink that gives one IPv6 address and no block: share the home's local addresses out (NAT66)? | (a) keep refusing (today); (b) a switch in the gatekeeper that lifts the boundary for a table of its own | 1 | F-43 | architecture O23 |
| OW-9 | older | Keep the Wi-Fi at 80 MHz? | (a) keep channel 149 at 80 MHz (the channel planner's pick for speed and balance); (b) build 160 MHz for the hostapd way (radar channels: a 60 s wait at each start, a forced move when radar is heard); (c) move to 157 at 20 MHz (its pick for stability) | 1 | W-2 | swarm-wifi 1 and W-2 |
| OW-5 | older | Who is the second private contact in SECURITY.md, and do the times hold (an answer in 7 days, a mend in 30)? | give an address or a key; or "private advisories only" | 0 | the first public release | SECURITY.md (three `TODO(owner)` notes) |
| OW-6 | older | A private folder path is still in the history of commit `8b0eb04` and before. Rewrite the history? | (a) rewrite before the first public push (every branch and worktree is made again); (b) leave it: a path, no secret | 0 | the first public push | [round2-docs](../judging/round2-docs.md); DOC-20 mended the files, not the history |
| O3 | later | The project's name, before the first public release | the owner's word | 0 | nothing today | architecture O3 |
| O9 | later | Which second proof at login (feature 14.6) | the owner's word | 0 | nothing today | architecture O9 (rest) |
| O24 | later | Must wick's own settings survive a taken-over wickd? Then `/etc/wick` becomes root's and every write goes through the helper | the owner's word | 0 | nothing today | architecture O24 |
| O14, O22, O31 | later | The first apply-mode run on the board itself, with the list of board-only checks and the memory of a crowd of clients. The owner is present | it follows OW-7 | 0 | they are the run that OW-7 allows | architecture O14, O22, O31 |

---

## Doing

Five lanes run now: **ux**, the last of wave 1, in its third round; **machine** and **rest**
of wave 1b; and two that took the next free places, **install** and **links**. Each row's
lane cell names the lane; the branch and the files are in "Lanes and order". A row that says
"in part" is merged for its larger half, and its "Waits for" cell says what is left.

| id | Title | Severity or tier | Size | Lane | Waits for | Source |
|---|---|---|---|---|---|---|
| UX-1 | A job page is one column of 14 equal boxes, 16 to 70 phone screens long; the form sits ten screens down | High | L | ux |  | UX |
| UX-2 | Nowhere to go from where you are: the only menu is at the end of the page; a phone has no bar once it scrolls | High | M | ux |  | UX |
| UX-3 | Tables break words: "-46 dBm" one character to a line at 1280 | High | M | ux |  | UX |
| UX-4 | Closing a help note on a phone sets the label one letter to a line and the row jumps 190 px | High | S | ux |  | UX |
| UX-5 | The top bar cuts "How a change happens" from 1440 px up and touches both window edges from 720 to 1108 | High | S | ux |  | UX |
| UX-6 | Glass is on the layer that does not float and missing from the ones that do | High | M | ux |  | UX |
| UX-7 | A band of plain air is painted over the top 22 px of every page at rest | Medium | S | ux |  | UX |
| UX-8 | Type: 14 sizes, 6 weights and 9 leadings on a 6-step scale | Medium | M | ux |  | UX |
| UX-9 | History pictures have no scale, no time marks and no legend | Medium | M | ux |  | UX |
| UX-10 | "On this page" is up to 17 blue pills that take a third to half of a phone's first screen | Medium | S | ux |  | UX |
| UX-11 | Forms at a desk: the "?" is 202 to 695 px from its control | Medium | S | ux |  | UX |
| UX-12 | Reduced motion is not honoured where the most moves: a 2,205 px fold still takes 405 ms | Medium | S | ux |  | UX |
| UX-13 | Motion that does not say where things went | Medium | M | ux |  | UX |
| UX-14 | The phone sheet is a solid card 2.9 px above the tab bar: no scrim, no handle | Medium | S | ux |  | UX; its one change also fixes UI-15 |
| UX-15 | The phone tab bar is four words: no pictures, 12.5 px, nothing current on a job page | Medium | M | ux |  | UX; K-18 is its three-line label |
| UX-16 | At a desk a name and its value are 662 to 776 px apart, and 41 % of every card is empty | Medium | M | ux |  | UX |
| UX-17 | Warning banners are grey mud with the deepest shadow in the system | Medium | S | ux |  | UX |
| UX-18 | A name in a table's first column is drawn as a text field | Medium | S | ux |  | UX |
| UX-19 | Buttons: nine 40 px capsules in a three-row table, three buttons 1,034 px wide | Medium | M | ux |  | UX |
| UX-20 | Colour means two things in one card | Low | S | ux |  | UX |
| UX-21 | Components not finished in every state | Low | S | ux |  | UX |
| UX-22 | Shape: 10 radii, corners concentric only on a phone, three left edges on every page | Low | M | ux |  | UX |
| UX-23 | Number tiles: 105 to 274 px tall in one grid; a sentence where a number goes | Low | S | ux |  | UX |
| UX-24 | Pages with no frame put the title inside a card and stretch their button | Low | S | ux |  | UX; K-17 is the live graphs' missing top bar |
| UX-25 | On touch: card titles and job links 24 to 26 px tall, chips 32, switches 31 | Low | S | ux |  | UX |
| UI-7 | Contrast below AA in the skins: Side menu green badges 2.98:1, Tabs tab names 4.43:1 | Medium | S | ux |  | UI; K-14 is the same file's grey notes |
| UI-8 | Tabs and Side menu header controls are 16 to 22 px tall on a phone | Medium | S | ux |  | UI |
| UI-14 | One word for two things and two words for one: Shield and Shields, Safety rules and Hardening presets | Low | S | ux |  | UI; the shield and firewall lanes are merged, so the pages that hold the words are free |
| UI-15 | The "Layout and theme" sheet does not close with Escape | Low | S | ux |  | UI; same root as UX-14 |
| UI-20 | "How a change happens" is 27 px wider than a 390 px phone | Low | S | ux |  | UI |
| NET-5 | Name lookup accepts the router's own home address as its upstream server | Medium | S | machine |  | NET |
| UI-4 | On the laptop showcase the gatekeeper, port forwarding and backup tasks cannot be finished | Medium | M | machine | one line in `main.rs`, the rest lane's file | UI. The flow builder found that its backup third is not a line in `jobs/backup/`: the simulated machine must answer `/etc/wick/*.json` from the `--settings` folder (same root there as LN-6's backup half). It is also why "no firewall of wick's" stays on a laptop after the gatekeeper is kept (UI-2, part d) |
| NET-6 | The WireGuard way accepts a listen port that is already in use (Tailscale's 41641, DNS 53) | Medium | S | machine |  | NET; the lead gave the lane `jobs/tunnel/wireguard_nm.rs`, so it no longer waits for wave 2. The second designs: the check reads the doors in use from the machine (`ss`), not from another job's settings |
| PC-1 | Every program wick starts is waited on for 10 ms too long | Medium | S | machine |  | swarm-compare PC-1; comparison 5.1 |
| SEC-3 | An agent can leave SSH keys waiting in Admin access with a zero-step, low-impact plan | Low | S | machine |  | SEC; the security side of BB-M1 |
| LN-2 | Changing only the home network's size warns that the router moves | Low | S | machine |  | swarm-learn needs 2 |
| LN-4 | Name lookup shows "off" right above "On (on by default)" | Low | S | machine |  | swarm-learn needs 4 |
| LN-5 | The lab says SSH's server is "not installed" while it listens | Low | S | machine |  | swarm-learn needs 5 |
| LN-6 | The lab cannot plan shaping or try a backup | Low | S | machine |  | swarm-learn needs 6; its backup half is UI-4's backup third |
| RQ-L1 | Every machine read copies its output twice | Low | S | machine |  | research-quality |
| F-18 | Other name records (CNAME, MX, SRV, TXT) | T3 | S | machine |  | features 5.15; one added line in the helper's checker (`helper_content.rs`, free since the shield lane merged) |
| RUN-7 | The Status page is answered one at a time: about 190 a second whatever the clients | Low | S | rest |  | RUN; its handler is `overview` in `pages.rs`, which also copies the whole layout on every view (K-47) |
| BB-L4 | Errors come in five shapes | Low | M | rest |  | research-blackbox L4; seen again by BB at `7db7acf`. The 404's shape is in `main.rs` and the forged form's in `pages.rs`, both the rest lane's now; its 429 part was mended by the web lane |
| UI-10 | Ad block says "Kept" while nothing is blocked; a second Apply is needed | Medium | S | shield (in part, merged `1c28700`), then rest | the rest: the Keep page's own sentence, in `finish_keep`. The shield builder's shape is a `Job::next_step` in `core/src/job.rs`, free again since the structure lane merged | UI |
| K-27 | A full DD-WRT settings file can pass the 64 KiB request limit (a 200 KB file got 413) | Low | S | door (the guard's part merged `c6490d8`), then rest | the import route's own limit: `PayloadConfig::new(guard::IMPORT_MOST)` on `/import/dd-wrt` | swarm-dropin needs; BB "Could not test" |
| BB-L7 | Some refusals give a misleading reason | Low | S | door (two of four parts merged `c6490d8`), then rest | the other two: the dropped plan's reason (`lifecycle.rs`) and the wrong-token wording (`pages.rs`) | research-blackbox L7; its plan sentence is UI-19 |
| RQ-M5 | Program flow decided by matching English sentences | Medium | M | lifecycle, flow and steady (merged `daa6919`, `cb51a6b`, `61805ed`), then rest | rest: the pages' last matches of English (`kept_since`, `ending_of`) read a typed ending for each recent plan. Then one place is left: `boot.rs` `apply_kept` returns sentences (lifecycle, second round, with ARCH-3) | research-quality; on the architect's shortest list for code structure |
| F-55 | Install wick in one step (`wickd install`) | T1 | M | install |  | features 12.12; drop-in 2. It must heed DOC-2: the first guard cuts off SSH on a machine with no home bridge. Its one line in `main.rs` is the rest lane's. The second designs: the installer also writes the first memory profile (MS-8) |
| K-4 | A service name the admin pages answer to is not refused | Low | S | links |  | parity, hosting Status |
| F-35 | A switch for security fixes that install by themselves | T1 | S | links |  | features 8.23 |
| F-20 | A public name: more providers, a custom address, an IPv6 record | T2 | M | links |  | features 5.18; drop-in 8.2 #81 |

Three pieces of the rest lane's work have no row here, because their tickets are in Testing:
the proposal line written as talk (the rest of RUN-1), the make-token form's choice (K-1's
other half) and `Reading::Microseconds` (the rest of RUN-6). So does one of the machine
lane's: RUN-11's suffix as one named constant.

**Merged in part, and no running lane holds the rest.** They stay here so the open half is
not lost; each cell says which lane takes it, or what it waits for.

| id | Title | Severity or tier | Size | Lane | Waits for | Source |
|---|---|---|---|---|---|---|
| SEC-1 | An agent that may apply can sinkhole any name for every device, or remove the whole blocklist, with no approval | Medium | S | shield (in part, merged `1c28700`); the rest: pages | the rest: turning a list off is still rated low. It needs a field kind in core that is drawn with the basic fields and counts as advanced (the shield builder's P-1): `core/src/field.rs`, with a line each in `concept.rs` and `html.rs` | SEC |
| RQ-M3 | Keep and undo hold by convention, not by types | Medium | M | lifecycle (in part, merged `daa6919`); the rest: lifecycle, second round | the rest, with ARCH-3: the keeper holds the change by type (the builder's P-1), and one door for the five places that still change the machine outside a plan (its P-2): `boot.rs:225`, `health.rs:103`, `listen.rs:79`, `new_end.rs:148`, `schedule.rs:321` | research-quality; ARCH-3 is the deepening that closes it; the five places are the structure test's number 9 |
| BB-L3 | The agent's schema promises more than is checked | Low | M | door (in part, merged `c6490d8`); the rest: a design first | the rest: `outputSchema` for the seven tools that return structured content, with a contract test for each, so it needs a design of its own (the architect); then door, second round | research-blackbox L3 |
| NET-17 | No latency-under-load or jitter measurement to go with the shaper | Medium | M | health (in part, merged `eb716bf`); the rest: monitor | the rest: delay while the line is busy, with F-81, after ARCH-2. The health builder's design note says how: the uplink's bytes beside each answer, a busy mark, busy against idle, and a test that fills the line only as a button | NET; same root as F-81; each check's jitter is merged |
| RUN-4 | Idle memory after every page in three layouts is 21.3 MB (budget 20 MB; the README says 14.9 MB) | Medium | M | steady (its layer's part merged `61805ed`) | the board: 14.4 to 14.7 MB after every page on the Mac now (20.1 to 20.4 before); musl decides | RUN; O31; the budgets are the owner's choice Q2 |
| RUN-5 | Soak memory 37.0 MB against the builder's 25.8 MB | Medium | S | steady (its layer's part merged `61805ed`) | the board: 1.4 MB in use after a 3-minute soak on the Mac (5.3 before); musl decides | RUN; O31 |

## Testing

Merged on `dev/firmware` with the gate green. "Round 5's scope" says which department looks
at which ticket again. Eleven more tickets are merged in part and stay in Doing for the rest:
SEC-1, RQ-M3, RQ-M5, BB-L3, BB-L4, BB-L7, K-27, UI-10, NET-17, RUN-4 and RUN-5.

RQ-H2, RQ-M4 and RQ-L5 are the web lane's: RUN measured them in round 4 (the page that waited
154 ms behind another now answers in half a millisecond; 6.6 million answers came back with
none broken), and they wait for the lead's word. RUN-2, the busy case RQ-H2's mend did not
cover, is merged now too.

| id | Title | Severity or tier | Size | Lane | Waits for | Source |
|---|---|---|---|---|---|---|
| RQ-H2 | Slow work under the lifecycle's lock: one page slows every other | High | M | web (merged `ee61a38`) | the lead's word | research-quality; RUN's "Builder's number / my number" |
| RQ-M4 | Journal lines written on the one async worker | Medium | S | web (merged `ee61a38`) | the lead's word | research-quality |
| RQ-L5 | The pool of threads for slow work has no bound | Low | S | web (merged `ee61a38`) | the lead's word | research-quality |
| DOC-2 | "Out of the box on a Raspberry Pi" leaves out two things: the first guard cuts off SSH, and a Pi 4 or older has no HTTPS | High | S | docs (docs, merged `38dd69b`) | round 5's re-check | DOC; its HTTPS half is O30 |
| DOC-3 | Two lab steps in the kids' course fail as written (lesson 15 step 2, lesson 4 step 2) | High | S | docs (docs, merged `38dd69b`) | round 5's re-check | DOC; its lesson 15 half follows from UI-1 |
| DOC-4 | "Five MCP tools" and the token scopes are wrong in six documents | Medium | S | docs (docs, merged `38dd69b`) | round 5's re-check | DOC |
| DOC-5 | "Default" means two things: `concepts.md` says off where the router starts on | Medium | M | docs (docs, merged `38dd69b`) | round 5's re-check | DOC |
| DOC-6 | "28 jobs", "40 ways" and "247 options" are stale in about 35 places | Medium | M | docs (docs, merged `38dd69b`) | round 5's re-check | DOC; same root as K-7 |
| K-7 | Documents still say 28 jobs (26 lines in 13 files); the registry holds 29 | Low | S | docs (docs, merged `38dd69b`) | round 5's re-check | swarm-board needs; same root as DOC-6 |
| DOC-7 | The binary size, its budget and the test counts are stale and disagree between pages | Medium | S | docs (docs, merged `38dd69b`) | round 5's re-check | DOC |
| DOC-8 | The README's "What is verified" is from batch 5, and the parity percentages disagree between five pages | Medium | S | docs (docs, merged `38dd69b`) | round 5's re-check | DOC |
| DOC-10 | Lesson 9 cites the wrong RFC sections; lesson 11 misstates the IPv6 notation | Medium | S | docs (docs, merged `38dd69b`) | round 5's re-check | DOC |
| DOC-11 | Lessons 4, 5, 11 and 15 describe older pages | Low | S | docs (docs, merged `38dd69b`) | round 5's re-check | DOC |
| DOC-12 | The course quotes code that changed | Low | S | docs (docs, merged `38dd69b`) | round 5's re-check | DOC |
| DOC-13 | Seven names in the docs point at code that is gone | Low | S | docs (docs, merged `38dd69b`) | round 5's re-check | DOC |
| DOC-14 | `writing-a-job.md` section 14 leaves out `registry::AREAS`, which the tests require | Low | S | docs (docs, merged `38dd69b`) | round 5's re-check | DOC |
| DOC-15 | The engineer's README says every bold word is in the glossary; 38 are not | Low | S | docs (docs, merged `38dd69b`) | round 5's re-check | DOC |
| DOC-17 | Small contradictions in manual chapters (usage refresh, Wi-Fi impact, the power command) | Low | S | docs (docs, merged `38dd69b`) | round 5's re-check | DOC; its Wi-Fi lines are in the wifi lane's chapter |
| DOC-18 | Drop-in and comparison details: a recovery file's name, program counts, unmarked claims | Low | S | docs (docs, merged `38dd69b`) | round 5's re-check | DOC |
| DOC-19 | Lessons 1, 6 and 9 use words before defining them | Low | S | docs (docs, merged `38dd69b`) | round 5's re-check | DOC |
| DOC-21 | About 24 manual chapters say their job measures nothing, while every job reports numbers | Medium | M | docs (docs, merged `38dd69b`) | round 5's re-check | the lead, filed with the docs builder (not in the issue file; the severity is the planner's); DOC's known list; this page first called it K-32 |
| LN-1 | The road rules chapter says Tailscale has five rules; the recordings show four | Low | S | docs (docs, merged `38dd69b`) | round 5's re-check | swarm-learn needs 1 |
| K-8 | Glossary rows proposed and never added (ux 4, compare 3, web 6) | Low | S | docs (docs, merged `38dd69b`) | round 5's re-check | swarm-ux, swarm-compare, swarm-web |
| K-9 | A manual chapter "Moving from DD-WRT" | Low | S | docs (docs, merged `38dd69b`) | round 5's re-check | swarm-dropin needs |
| K-10 | A page for children on what flashing is | Low | S | docs (docs, merged `38dd69b`) | round 5's re-check | swarm-dropin needs |
| DOC-1 | The gatekeeper chapter swaps two defaults: it says pings from the internet are off (they are answered) | High | S | firewall (firewall, merged `9989354`) | round 5's re-check | DOC |
| RQ-H3 | Parsed firewall rulesets are copied whole and kept by many jobs (4.5 MB of a 6.3 MB heap) | High | M | firewall (firewall, merged `9989354`) | round 5's re-check | research-quality; P-E1 |
| RQ-M1 | The same text is parsed again and again in one look | Medium | M | firewall (firewall, merged `9989354`) | round 5's re-check | research-quality |
| NET-11 | The SYN flood limit is one global bucket, so one sender can block every new TCP knock | Low | S | firewall (firewall, merged `9989354`) | round 5's re-check | NET |
| O16 | No limit on how many connections one home device may open to the router | Medium | S | firewall (firewall, merged `9989354`) | round 5's re-check | architecture O16 |
| NET-10 | `all.send_redirects=0` does not stop existing interfaces from sending redirects until a reboot | Low | S | firewall (firewall, merged `9989354`) | round 5's re-check | NET |
| F-21 | A door only for chosen senders | T2 | S | firewall (firewall, merged `9989354`) | round 5's re-check | features 6.6 |
| RQ-H4 | Look answers and plans are kept and copied without a bound | High | L | lifecycle (lifecycle, merged `daa6919`) | round 5's re-check | research-quality; P-E2 |
| RQ-M2 | A look started before an apply can be handed back after it | Medium | S | lifecycle (lifecycle, merged `daa6919`) | round 5's re-check | research-quality |
| BB-M1 | Fields of the way not in use accept anything, silently | Medium | M | lifecycle (lifecycle, merged `daa6919`) | round 5's re-check | research-blackbox M1; seen again by BB at `7db7acf`; SEC-3 is its security side |
| SEC-7 | Plans are forgotten oldest-first across all callers: four agent imports wipe out the owner's open plan | Low | S | lifecycle (lifecycle, merged `daa6919`) | round 5's re-check | SEC |
| RQ-L2 | All 29 jobs are built to find one | Low | S | lifecycle (lifecycle, merged `daa6919`) | round 5's re-check | research-quality; P-E3 |
| NET-1 | A blocklist exemption to a name server at home breaks name lookup for the exempt devices | High | S | shield (shield, merged `1c28700`) | round 5's re-check | NET |
| UI-1 | Turning on ad block with the first list (StevenBlack) is refused with the default limits | High | S | shield (shield, merged `1c28700`) | round 5's re-check | UI; same root as DOC-3's lesson 15 half |
| SEC-2 | A list full of names under a router-needed name makes each blocklist look quadratic | Medium | S | shield (shield, merged `1c28700`) | round 5's re-check | SEC; same root as S-1 (the names kept in a look) |
| NET-2 | Blocklist exemptions are IPv4 only, but the router announces itself as the IPv6 name server | Medium | M | shield (shield, merged `1c28700`) | round 5's re-check | NET; same root as NW3-09 (the same IPv4-only pattern in forced DNS, round 3) |
| S-2 | The table that lets chosen devices skip the blocklist is not loaded at boot | Medium | S | shield (shield, merged `1c28700`) | round 5's re-check | swarm-shield 6; features 8.18 |
| SEC-5 | The root helper treats `/var/lib/wick-helper` as one of wick's folders | Low | S | shield (shield, merged `1c28700`) | round 5's re-check | SEC |
| SEC-6 | The root helper's hostapd check misses options that make hostapd read a file | Low | M | shield (shield, merged `1c28700`) | round 5's re-check | SEC |
| NET-9 | Reading a hosts-format list blocks `localhost.localdomain` | Low | S | shield (shield, merged `1c28700`) | round 5's re-check | NET |
| K-2 | The dnsmasq checker does not know `log-queries` | Low | S | shield (shield, merged `1c28700`) | round 5's re-check | swarm-shield needs |
| F-32 | Ad block: pause for a while | T1 | M | shield (shield, merged `1c28700`) | round 5's re-check | features 8.8 |
| S-1 | Block lists by reference: no list text in wickd's memory, a look or a plan | High | L | shield (second pass, merged `8e71689`) | round 5's re-check | swarm-shield 5 and 6; RQ-H4. Measured by the builder: about 1.6 MB more whatever the lists hold, where one list (StevenBlack) cost 14.9 MB |
| F-31 | Ad block: add a list by its address | T2 | M | shield (second pass, merged `8e71689`) | round 5's re-check | features 8.3; K-51 is what its check does not catch |
| NET-14 | Wi-Fi knows only the US channel rules; any other country is refused | High | M | wifi (wifi, merged `705b380`) | round 5's re-check | NET; same root as F-10 |
| F-10 | The Wi-Fi's country | T1 | S | wifi (wifi, merged `705b380`) | round 5's re-check | features 4.5, 4.10; same root as NET-14 |
| NET-7 | The channel planner can rank an off-grid 2.4 GHz channel (3, 4, 8, 9) first and call it the best | Medium | S | wifi (wifi, merged `705b380`) | round 5's re-check | NET |
| NET-8 | WPA2+WPA3 (the default) is not checked against the radio's SAE support (a Pi's brcmfmac) | Medium | S | wifi (wifi, merged `705b380`) | round 5's re-check | NET; same root as K-6; its other half is a line of the Pi page (`raspberry-pi.md:110`), the docs lane's file |
| K-5 | One home for the Wi-Fi width rule | Low | S | wifi (wifi, merged `705b380`) | round 5's re-check | swarm-board needs |
| K-6 | The Wi-Fi page shows what the board's radio can do, and plans refuse what it cannot | Low | M | wifi (wifi, merged `705b380`) | round 5's re-check | swarm-board "Not done" |
| UI-13 | "On this page" on Wireless network has three links all named "Settings" | Low | S | wifi (wifi, merged `705b380`) | round 5's re-check | UI; the critic saw the same on Devices, Usage and Health checks |
| W-1 | The channel map on the Wireless network page | T2 | S | wifi (wifi, merged `705b380`) | round 5's re-check | swarm-wifi W-1; A151 |
| F-12 | A code to scan to join the Wi-Fi | T2 | S | wifi (wifi, merged `705b380`) | round 5's re-check | features 4.25 |
| UI-2 | The Apply result is a POST page: reload, a double click and the keep timer's reload say "Not done" | High | M | flow (flow, merged `cb51a6b`) | round 5's re-check | UI; same root as BB-10 and as BB-L10's Apply item |
| BB-10 | "Not done" answers (second Apply, second Keep, late Keep, stale plan) come back 200 OK | Low | S | flow (flow, merged `cb51a6b`) | round 5's re-check | BB; same root as UI-2 |
| BB-M4 | A "change undone" banner stays after later changes were kept | Medium | S | flow (flow, merged `cb51a6b`) | round 5's re-check | research-blackbox M4; seen again by BB at `7db7acf`; the typed last undo (RQ-M5) would make it exact |
| UI-5 | Bringing back a backup from a file answers about "the backup pasted", with a parser message | Medium | S | flow (flow, merged `cb51a6b`) | round 5's re-check | UI |
| UI-6 | The Backup page sends people to a control that does not exist | Medium | S | flow (flow, merged `cb51a6b`) | round 5's re-check | UI |
| BB-11 | The importer's refusal of a non-multipart post sends people to the backup page | Low | S | flow (flow, merged `cb51a6b`) | round 5's re-check | BB |
| BB-8 | The login form's token can be used again after a successful login | Low | S | door (flow, merged `cb51a6b`) | round 5's re-check | BB |
| SEC-4 | A DD-WRT backup file can put a working link into the import page | Low | S | flow (flow, merged `cb51a6b`) | round 5's re-check | SEC |
| NET-12 | The DD-WRT importer does not keep the DHCP range inside the LAN, and the refusal names the wrong network | Low | S | flow (flow, merged `cb51a6b`) | round 5's re-check | NET |
| NET-13 | The importer renames the Wi-Fi but drops its password when the security word is unknown | Low | S | flow (flow, merged `cb51a6b`) | round 5's re-check | NET |
| P-L1 | The Guide links to the course | Low | S | flow (flow, merged `cb51a6b`) | round 5's re-check | swarm-learn P-L1 |
| BB-L10 | Apply answers its own POST (the last of a list of small items) | Low | S | flow (flow, merged `cb51a6b`) | round 5's re-check | research-blackbox L10, its last part; same root as UI-2. Its Content-Length part is fixed (`ee61a38`); the rest is K-37 |
| RUN-1 | The journal grows without end while plans are made: 6.67 MB against a 1 MB limit after 20 minutes | High | M | door (door, merged `c6490d8`) | round 5's re-check | RUN; the same family as BB-M5 and RQ-L4; its last line, a proposal written as talk, is in the rest lane |
| BB-M5 | A look-only agent can fill the journal so wrong passwords are no longer written | Medium | M | door (door, merged `c6490d8`) | round 5's re-check | research-blackbox M5; same root as RQ-L4; the same family as RUN-1; the health tick's lines are talk too, since the health lane merged (`eb716bf`) |
| RQ-L4 | With the journal full, proposal lines are still written past its limit | Low | S | door (door, merged `c6490d8`) | round 5's re-check | research-quality; same root as BB-M5; the same family as RUN-1 |
| RUN-2 | Any new journal line makes the next System page re-check the whole chain; the soak slows minute by minute | High | M | door (door, merged `c6490d8`) | round 5's re-check | RUN; it touches decision A159 (the kept check); the busy case of BB-H1's System page part; the check is in `pages.rs`, the flow lane's file |
| BB-H1 | One agent call takes 20 MB that never comes back (the password hash is run for every token call) | High | M | door (door, merged `c6490d8`) | round 5's re-check | research-blackbox H1; swarm-web 5; F-51 waits for it |
| BB-2 | The global login bucket lets a stranger on the home network keep the owner from logging in | Medium | M | door (door, merged `c6490d8`) | round 5's re-check | BB |
| BB-3 | "Check now" has no spacing: 200 presses ran 186 full auto checks in one second | Medium | S | door (door, merged `c6490d8`) | round 5's re-check | BB; same root as SEC-8: one fix in `auto_check.rs` |
| SEC-8 | MCP `check` runs the auto check up to 60 times a minute, past the monitor's own spacing | Low | S | door (door, merged `c6490d8`) | round 5's re-check | SEC; same root as BB-3 |
| K-1 | An agent that may only look gets the device list and each device's usage with no consent step | Medium | M | door (door, merged `c6490d8`) | round 5's re-check | parity, usage Status (standard D-10); no token can be given the owner's word yet: the form's choice is in the rest lane (the checkbox is drawn by `jobs/admin_access/`, the machine lane's folder), and `--people` on the command line is K-58 |
| BB-9 | A POST with no `Origin` and a foreign `Referer` is accepted | Low | S | door (door, merged `c6490d8`) | round 5's re-check | BB |
| BB-12 | The self-made TLS certificate is valid from 1975 to 4096 and has no key-usage limits | Low | S | door (door, merged `c6490d8`) | round 5's re-check | BB |
| BB-M3 | An agent's problem sentence is cut at 300 characters, mid-word | Medium | S | door (door, merged `c6490d8`) | round 5's re-check | research-blackbox M3; seen again at `2ee50c7`; the cut is in `text.rs`, a file no running lane holds |
| BB-L2 | Wrong JSON types are taken instead of refused (`true` becomes "on") | Low | S | door (door, merged `c6490d8`) | round 5's re-check | research-blackbox L2; seen again at `2ee50c7` |
| BB-L5 | One field name means two things in the agent's answers | Low | S | door (door, merged `c6490d8`) | round 5's re-check | research-blackbox L5 |
| BB-L9 | Journal lines end "refused: " with no reason | Low | S | door (door, merged `c6490d8`) | round 5's re-check | research-blackbox L9 |
| UI-11 | After logging in, the page asked for is lost; logging out says nothing | Low | S | flow (its half merged `cb51a6b`), then door (door, merged `c6490d8`) | round 5's re-check | UI; one line of it is in `guard.rs`, the door lane's file |
| UI-12 | DD-WRT import: "6 job(s) have a plan" when 5 have only problems; Back loses the pasted text | Low | S | flow (in part, merged `cb51a6b`), then door (door, merged `c6490d8`) | round 5's re-check | UI |
| UI-19 | After the owner turns a plan down, the agent is told the plan was "applied, replaced or too old" | Low | S | door (`lifecycle.rs` granted for it) (door, merged `c6490d8`) | round 5's re-check | UI; same root as BB-L7's plan sentence |
| UI-9 | A Wi-Fi password change is missing from the plan's "What changes" table | Medium | S | lifecycle and flow (merged `daa6919`, `cb51a6b`), then door (door, merged `c6490d8`) | round 5's re-check | UI |
| BB-1 | A client that never reads its answer keeps the connection for good; a few home devices hang the pages and MCP for everyone | High | M | steady (steady, merged `61805ed`) | round 5's re-check | BB; same root as RUN-3 |
| RUN-3 | Clients that never read hold connections with no time limit: 256 of them stop wickd answering anyone and take memory to 274 MB | High | M | steady (steady, merged `61805ed`) | round 5's re-check | RUN; same root as BB-1 |
| RUN-6 | wickd's own answer times miss the wait before a request is read | Medium | S | steady (steady, merged `61805ed`) | round 5's re-check | RUN; an answer under 1 ms still reads as 1 ms: `Reading::Microseconds` is in the rest lane |
| BB-4 | HEAD answers 405 on every page, static file and API path | Low | S | steady (steady, merged `61805ed`) | round 5's re-check | BB; the lead's own finding; RUN saw it too |
| BB-5 | A long address is answered 431 "too many header lines" instead of 414 | Low | S | steady (steady, merged `61805ed`) | round 5's re-check | BB |
| BB-6 | A GET with an `Upgrade` header waits 5 s and is answered 408 | Low | S | steady (steady, merged `61805ed`) | round 5's re-check | BB |
| RUN-8 | `gzip;q=0.0` still gets gzip; `GZIP` and weak ETags are not recognised | Low | S | steady (steady, merged `61805ed`) | round 5's re-check | RUN |
| RUN-9 | A gzip answer hashes the whole stylesheet on every request: half the plain throughput | Low | S | steady (steady, merged `61805ed`) | round 5's re-check | RUN |
| RUN-10 | The load maker reads answer heads a byte at a time, so its tables measure the client | Low | S | steady (steady, merged `61805ed`) | round 5's re-check | RUN |
| RUN-11 | A `<file>.wick-new` left by an interrupted write stays in the settings folder forever | Low | S | steady (steady, merged `61805ed`) | round 5's re-check | RUN; the suffix as one named constant is in the machine lane |
| NET-3 | The monitor cannot see packet loss: a lossy, slow link reports neither a slowdown nor an outage | Medium | M | health (merged `eb716bf`) | round 5's re-check | NET; a link that loses 10 % of its tests or more is judged now. It is told as a slowdown until the timeline has a lane for loss (K-59). The second designs: loss is a watched number before any number gets a limit (F-78) |
| NET-4 | An HTTP health check counts a captive portal's redirect (3xx) as up | Medium | S | health (merged `eb716bf`) | round 5's re-check | NET |
| CR-1 | The structure test: the code rule's nine numbers held in the gate, with one list of known exceptions that may only shrink | T3 | M | structure (merged `c81df48`) | round 5's re-check | swarm-architect-2 3.5 and 3.7; under F-85; P-29. As built: 71 known exceptions, each with a ticket, and three ways to fail. Three of its rows said "none yet" for a ticket: K-55 and K-60 are those now. A fourth way to fail is proposed (K-61) |
| ARCH-14 | Two small circles: one line in the router package, and core's types | Low | S | structure (merged `c81df48`) | round 5's re-check | ARCH; the architect's CR-5: no circle is left in core or in the router package. One line is left for whoever holds `jobs/admin_access/mod.rs` (the machine lane today): it may name `programs::ss::SSH_PORT`, and then `firewall.rs` need not hand it on |
| CR-2 | The code rule in the documents a builder reads: the order and the names in `writing-a-job.md`, the layers in `lifecycle.md`, the job-by-step table made from the code | T3 | S | structure (merged `c81df48`) | round 5's re-check | swarm-architect-2 3.3 and 3.7; under F-85. The rule is `writing-a-job.md` 3.1; the tables are in `lifecycle.md`, held by a test |

Before wave 1, the web lane's merge (`ee61a38`) had already closed parts of three of these:
BB-H1's quiet case (the System page checking the whole journal on every view), BB-L4's
plain-text 429 and BB-L10's waiting Content-Length. The black-box department saw the last two
mended at `7db7acf`; RUN found the first mended when quiet and filed the busy case as RUN-2.

The ten lanes merged since round 4 are listed in "Lanes and order". Every lane merged between
round 3 (judged at `1f297f8`) and round 4 is what round 4's departments checked:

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
| web | a steady web server: named limits, a caught bug, its own answer times | `ee61a38` |
| planner, architect | this board and the catalogue; the four designs and the ARCH tickets | `044ec8c`, `2470c52` |

## Ready

Each needs only a free place. Where "Waits for" names a lane, that lane is running, and the
ticket starts when it merges. Where it says "the lead's word", a running lane holds the file
and the ticket is not on its list: the lead adds it, or it waits for that lane's second round.

| id | Title | Severity or tier | Size | Lane | Waits for | Source |
|---|---|---|---|---|---|---|
| ARCH-1 | The inside networks are one idea spread over ten jobs and one program file | Medium | M | first of three | the machine lane (it sweeps its jobs; the shield and firewall lanes are in) | ARCH; the architect's N1; P-1, P-2 |
| ARCH-17 | What the machine said is kept once per job: the same answer is asked and kept up to twenty times | Medium | L | lifecycle, second round | the rest lane (it holds `lifecycle.rs`) | ARCH; P-24. What is left of RQ-H4, RQ-H3 and RQ-M1, which merged in the builders' own shapes: one answer per question, counted, capped, parsed once. Also the first cap of the small scenario and the `answers` table of the state view; `take_look`'s extra copy goes with it (b1-lifecycle) |
| ARCH-13 | 26 of the server's 35 modules are one circle, through `main.rs` | Medium | M | steady, second round | the rest and ux lanes (`main.rs`, `pages.rs` and `html.rs` are theirs today) | ARCH; the architect's CR-4; with ARCH-9. Two of its lines are in `lifecycle.rs` and one in `schedule.rs`, the lifecycle second round's files. Its deletion test no longer holds: without `main.rs` the server's circle is one of 22 modules now, not one of 10 and one of 7 (b2-structure); the structure test prints every use inside it. With it: the two `on_connect` functions that both find the TCP stream (b1-steady) |
| ARCH-9 | Every part of wickd with its own memory adds a lock to `Wick` and lines to `main.rs` | Low | M | steady, second round | with ARCH-13; the same lanes | ARCH; before F-51 adds another part, and before ARCH-2 moves the monitor onto its seam |
| ARCH-18 | Small departures from the lifecycle's order and names: 11 ways, 12 pages, 9 checks, two command builders | Low | S | the jobs' sweep, first | the machine lane, for two of its four pairs of blocks (`jobs/name_lookup/`, `jobs/home_network/`); the other two can go now | ARCH; the architect's CR-3; RS-09 is its `page` and `draw_page` half. It moves up: lines written twice stand at 500, exactly the gate's limit, so one more copy of 8 lines anywhere fails; its four pairs take the count to about 380 (b2-structure). The last column of `lifecycle.md`'s job table is its list |
| ARCH-15 | Eleven functions over 100 lines, four files over 1,500, nine functions nested deeper than six levels | Low | M | whoever next touches each file |  | ARCH; the architect's CR-6. As the structure test lists them at `c81df48`: 14 functions, 4 files (the largest 2,055 lines) and 9 nestings, each a row with this ticket; each mend deletes its row. ARCH-10 is `html.rs`'s; K-41 mends the deepest |
| BB-7 | A chunked body that declares more than the limit waits 5 s for 408 instead of 413 at once | Low | S | steady, second round | the lead's number for the steady builder's P-2: refuse a chunked request body with 411 | BB; the chunk's size is read inside actix, so no layer of wick's sees it; `steady.rs` is in no running lane |
| K-40 | No soak and no never-reading-client test in the gate | Medium | M | steady, second round |  | RUN, round 4 "not covered"; the steady builder's test for BB-1 is its seed |
| K-58 | `wickd token` cannot let a token see who is at home: it has no `--people` | Low | S | install | the lead's word: the lane holds `cli.rs`, and the ticket is not on its list; one line in `main.rs` `make_token` (rest) | b1-door needs 4; the page's half is K-1's other half, in the rest lane |
| ST-1 | The declaration and the one renderer: a table as data (its names, what a row is, its columns, its cap, its steps), drawn for a viewer | T3 | M | state |  | swarm-architect-2 1.4 and 1.7; under F-83; P-21, P-23. A new file, `core/src/state.rs`, so it meets no lane |
| ARCH-19 | Eight bounds on what wickd keeps are constants, and the password check's cost has no name | Low | S | scenarios | the ux lane (`graphs.rs`) | ARCH; the architect's MS-3; P-27. The two the profile sets become parameters now; naming every table's cap goes with ST-4; the password check's two numbers are MS-5 |
| K-41 | Pictures are drawn while the monitor's lock is held, and the channel map asks the machine (`iw`) there: a slow answer holds up the health tick and every page with a picture | Medium | S | health, second round | the lead's word: `server/src/monitor.rs` was in no lane's list, and the health lane merged without it | b1-wifi needs; `monitor.rs:206` `with_pictures`, read by the planner at `8e71689`; the family of RQ-H2; the severity is the planner's. The same function is the deepest nesting in the code (ARCH-15), and ARCH-9 and ARCH-2 reshape the file later |
| UI-17 | A device row has no "skip ad block" or "open a door"; people type hardware addresses by hand | Low | S | health, second round |  | UI; same root as F-82 |
| F-82 | From a device's row: let it skip the ad block, or open a door to it | T2 | S | health, second round |  | features 11.15; same root as UI-17 |
| F-53 | A health check over HTTPS | T3 | S | health, second round |  | features 11.31 |
| K-44 | The DD-WRT import tells an agent "High" where every other tool says `high` | Low | S | rest | the lead's word: the lane holds `dropin.rs`, and the ticket is not on its list | b1-door needs 8; `server/src/dropin.rs:417`; the rest of BB-L5 |
| K-47 | Three small costs the builders left: the Status page copies the whole layout on every view, the System page keeps its own 60 s copy of the chain check on top of the journal's, and finding a way at recovery builds all 29 jobs | Low | S | rest | the lead's word: the lane holds `pages.rs`, and the ticket is not on its list | b1-lifecycle and b1-door, seen; `pages.rs:564` (RUN-7's handler), `pages.rs:845`, `registry.rs:195` (a shared file); the rest of RQ-L2 |
| K-52 | The test that keeps the server out of the jobs' modules never reads `main.rs`: it stops at a file's first `#[cfg(test)]`, and `main.rs` has one at line 51 | Low | S | lifecycle, second round | the rest lane (the round starts when it merges; the test is in `boot.rs`) | b1-shield second pass, seen; `boot.rs:1024`, `:1041`. The structure test reads every file now (CR-1, merged), so this older test can go, or be mended |
| K-30 | A port's top speed on a board wick does not know | Low | S | machine, second round | the machine lane | swarm-board "Not done" |
| BB-M2 | A hidden 16 KiB cap per value makes the stated limits unreachable | Medium | S | pages |  | research-blackbox M2; seen again at `2ee50c7` |
| BB-L6 | Units glued on: "from 1 to 32765 priority" | Low | S | pages |  | research-blackbox L6; seen again at `2ee50c7` |
| K-12 | Tabs › Security › Firewall opens the whole Gatekeeper page, not its settings | Low | S | pages |  | swarm-look needs |
| K-20 | A tunnel's new-end page ignores the chosen theme | Low | S | pages |  | swarm-ux open |
| K-37 | The rest of BB-L10: an empty name shown as a change; unknown layout values ignored without a word; one problem said once per line | Low | S | pages |  | research-blackbox L10, its rest; the layout part is in `pages.rs`, the rest lane's file now |
| O20 | Buttons that do a thing once: run now, renew, restart | T2 | M | pages | the ux and rest lanes | architecture O20; features 1.15, 14.22 |
| BB-L1 | Invisible characters are echoed two ways | Low | S | pages | the ux lane | research-blackbox L1; seen again by BB at `7db7acf` |
| BB-L8 | On list forms the text box silently beats the rows | Low | S | pages | the ux lane | research-blackbox L8 |
| K-11 | A plan's change list does not say why a line shows "(hidden)" | Low | S | pages | the ux lane | swarm-learn needs 7; NET saw it hide which Wi-Fi lines go |
| K-13 | A skin cannot ask for an On and Off pair instead of a checkbox | Low | M | pages | the ux lane | swarm-look needs |
| K-23 | A plan's changes are found by their column names; they need a kind of their own | Low | M | pages | the ux lane | swarm-ux needs; same root as ARCH-8 |
| ARCH-8 | The view tree carries words where the renderer needs types | Low | M | pages | the ux lane | ARCH; same root as K-23; the family of RQ-M5 |
| K-25 | Four simple pages link the stylesheet without its version | Low | S | pages | the ux lane | swarm-web needs |
| ARCH-10 | `html.rs` is five modules in one file, two of them deep and hidden | Low | S | pages | the ux lane | ARCH |
| UI-16 | Door forwarding: a bad address marks all four cells, calls the row a "Line", and protocol is free text | Low | S | pages | the ux lane (`html.rs`) | UI; not started. The firewall builder wrote the change in three parts (b1-firewall, needs): the reader names the column it failed on, only that cell is marked, and a column with a fixed set of words is drawn as a choice. `Changes` is in `core/src/field.rs` since the structure lane merged |
| K-14 | The dark-bar skin's grey notes are below AA contrast (3.75 to 3.95 to 1) | Low | S | ux, second round | the ux lane | swarm-ux needs; the same file as UI-7 |
| K-15 | A wide table on a phone gives no sign that it scrolls | Low | S | ux, second round | the ux lane | swarm-ux open 11; the critic measured it again |
| K-16 | Column names scroll out of sight on long tables | Low | M | ux, second round | the ux lane | swarm-ux round 1 open |
| K-17 | The live graphs page has no top bar and no time axis; the import's form is drawn the same way | Low | M | ux, second round | the ux lane | swarm-ux open 12; UI "known"; UX-24 holds the rest |
| K-18 | The phone's tab bar: one name takes three lines | Low | S | ux, second round | the ux lane | swarm-ux open 20; UX-15 holds the rest |
| K-19 | The concepts page leaves holes beside a short panel | Low | S | ux, second round | the ux lane | swarm-ux open |
| K-24 | The board page's radio table wraps into tall rows on a phone | Low | S | ux, second round | the ux lane | swarm-board needs |
| K-36 | Column heads that say the thing twice ("expert term / term", "driver / driver") | Low | S | ux, second round | the ux lane | the critic's round 1, note 16; still so |
| K-42 | "On this page" lists a heading once for each anchor before it: Uplink says "The road to the internet now" three times and "The port" three times | Low | S | ux | the lead's word, or the lane's second round | b1-wifi needs; `core/src/screen.rs` `on_this_page`; seen again by the planner at `8e71689`; same root as UI-13, which mended one page |
| K-59 | A link that loses tests is told as a slowdown: the timeline's lane and the Status card say "slowdown" alone, and loss has no kind of its own | Low | S | ux | the lead's word, or the lane's second round; one sentence is in `monitor.rs`, which no lane holds | b2-health needs 1 and 2, and its P-2; `server/src/pictures.rs` `lane`; a kind of its own is one variant in `drops::Kind`, added in the same merge |
| K-39 | No test keeps the numbers in the documents, or the course's lab steps, true | Medium | M | docs, second round |  | DOC, round 4 "not covered"; same root as P-L2; DOC-3, DOC-6 and DOC-7 are what it would have caught; the docs builder's P-3: the lab half needs a harness over the server's handlers (`handler_tests.rs`, the rest lane's file today) |
| K-53 | Two glossary rows the steady builder proposed were never added: "answer not taken" and "waiting before wickd turns to a request" | Low | S | docs, second round |  | b1-steady, "Glossary rows added"; the health builder asks that the `drop` row and its new row on loss be folded into one (b2-health); the second designs propose ten more rows, which come with their stories (swarm-architect-2 6) |
| K-35 | Plain HTTP on the TLS port gets a TLS alert, not a pointer to https | Low | S | door, second round |  | round-3 black box; seen again by BB |
| K-38 | A bug inside the auto check would leave it marked as running for good: nothing gives the turn back | Low | S | door, second round |  | SEC "Could not test" (`auto_check.rs`); not shown from outside |
| K-45 | Two comments say what the code no longer does: "All six tools" (there are seven), and that a refusal's journal line is dropped when the journal is full (it is a door line now) | Low | S | door, second round |  | swarm-architect-2 8; b1-door needs 9; `mcp.rs:278`, `helper.rs:121` (the shield lane's file). ST-8 adds the eighth tool and rewrites the first |
| F-65 | More admins; an account that may only look | T3 | M | door, second round |  | features 14.7 |
| K-43 | The DD-WRT importer still leaves out doors for chosen senders and the Wi-Fi's country, which wick has now | Low | S | flow, second round |  | b1-firewall and b1-wifi needs; `dropin/dd_wrt.rs:922`, `:624`; features 12.8; the two parts of K-28 that can start. No running or planned lane holds `packages/router/src/dropin/` |
| K-46 | A bad pasted backup is answered with two problems: what is wrong with it, then "Paste the whole text of the backup to add." | Low | S | flow, second round |  | b1-flow, seen; `jobs/backup/mod.rs:605`; seen again by the planner at `8e71689` |
| F-61 | Bring settings from OpenWrt | T2 | M | flow, second round |  | features 12.9 |
| NET-15 | No automatic channel: neither hostapd's own choice at start nor a planned move on a schedule | Medium | S | wifi, second round |  | NET; same root as F-14. The wifi builder: a choice at start needs the radio's own ability to pick (ACS) read first; a move on a timetable is O19's kind, and its ranking must count a radar channel's wait (600 s under ETSI rules) |
| F-14 | The router picks its channel by itself | T1 | S | wifi, second round |  | features 4.9; same root as NET-15. A choice at start needs no new rule; a move by itself on a schedule waits for O19 |
| F-15 | An open guest Wi-Fi that is still scrambled (OWE); 802.11r with WPA3 | T3 | M | wifi, second round |  | features 4.31 |
| F-16 | Read Wi-Fi 7 widths | T3 | S | wifi, second round |  | features 4.16; swarm-board "Not done" |
| K-54 | On the channel map, two loud names on the same channels are drawn on top of each other | Low | S | wifi, second round |  | b1-wifi, seen; seen again by the planner at `8e71689`: "Hotel-Staff" and "Hotel-Guest" start 10 px apart; features 4.8 |
| K-51 | A list of your own may name a site that resolves to an address at home | Low | S | shield, second round |  | b1-shield second pass, seen; F-31's check reads the name, not what it resolves to; one HTTPS request with no redirects is the limit today. For SEC to rate in round 5 |
| F-34 | Ad block: safe search | T2 | S | shield, second round |  | features 8.19 |
| K-62 | `architecture.md` says the types a way declares live in `core/src/reach.rs`; they are in `core/src/declare.rs` now | Low | S | the lead |  | b2-structure needs; decisions A16 and A17, and the sketch at line 59; the file is the lead's |

## Backlog

| id | Title | Severity or tier | Size | Lane | Waits for | Source |
|---|---|---|---|---|---|---|
| ARCH-4 | The board in a test has no module: one helper copied 33 times, 46 hand-made boards | Medium | L | second of three | ARCH-1; every lane of waves 1 and 1b (it sweeps every way's tests, and the machine lane holds `simulated.rs` wholly) | ARCH |
| ARCH-2 | The monitor is eight files in three crates, put in order by the server's tick | Medium | M | third of three | ARCH-4; ARCH-13 with ARCH-9 (the monitor goes onto their seam: `monitor.rs`, `health.rs` and `auto_check.rs` are in both) | ARCH; the architect's M0; P-15 |
| ARCH-3 | A change in flight is three modules the lifecycle keeps in step by hand | Medium | M | lifecycle, second round | ARCH-17 (the same file, first) | ARCH; it closes RQ-M3 with the lifecycle builder's P-1 and P-2, and takes RQ-M5's last place in `boot.rs`; it goes before F-46 and F-79. Two tests say "only the applier runs a command" now (the structure test's number 9 and the lifecycle's own text search): one can go here (b2-structure) |
| ARCH-12 | The timetable's approvals live inside the lifecycle | Low | S | lifecycle, second round | ARCH-3 (the same file) | ARCH; one home for the next standing approval, so before O19's work |
| W-3 | Keep the last scan answer a few minutes, so neighbours do not vanish after 30 s | Low | S | lifecycle, second round | ARCH-17 (it changes how long an answer is kept) | swarm-wifi W-3 |
| W-4 | A timetable note that reads as news, not as a failure | Low | S | lifecycle, second round | ARCH-3 (the same file) | swarm-wifi W-4 |
| K-56 | A timetable's target jobs are planned from a look that may be `look_cache_seconds` old, while the plan's own job always gets a fresh one | Low | S | lifecycle, second round | ARCH-17 (the same code) | swarm-architect-2 8 and 2.4; `lifecycle.rs:800`; harmless at 2 s. The test `a_plan_is_made_from_a_fresh_look` closes it before MS-4 raises the number |
| K-57 | No rule or test says in which order wickd's locks may be taken: eight on `Wick`, eight more in the guard | Low | M | steady, second round | the architect to measure it first; then with ARCH-13, which moves `Wick` | swarm-architect-2 3.6, "what no ticket covers yet"; RQ-H2 and K-41 are cases of slow work under one lock; no case of two locks taken in the wrong order has been shown |
| UI-18 | Moving the address pool to its own dnsmasq starts with an empty range, then refuses it | Low | S | networks | ARCH-1 | UI |
| F-67 | Two more kinds of network: things (home reaches it) and local (no internet) | T2 | M | networks | ARCH-1 | features 3.18, 3.28; the architect's N2; P-3, P-4 |
| F-6 | More Wi-Fi names, each in its own network | T2 | M | networks | ARCH-1 | features 3.6, 4.18; the architect's N3; P-5; the second designs: a radio is a row too, so a name is given to a network on a radio (NET-16) |
| F-3 | A plain cable port into a network; a card for each network | T2 | M | networks | ARCH-1 | features 2.3, 3.8; the architect's N4 |
| F-8 | A speed limit for a whole network | T2 | S | networks | ARCH-1 | features 3.14; the architect's N10 |
| ARCH-6 | Four ways to fill another job's form, each with its own types | Medium | M | networks | the rest lane (it holds `pages.rs` and `dropin.rs`) | ARCH; it goes before F-7 |
| F-7 | Recipes: add a network in one go, and a guided path for a task that takes several plans | T2 | L | networks | ARCH-6, OW-19; its "add a network" recipe also F-67, F-6, F-3 | features 3.10; the architect's N5; P-7. The second designs move it up: its first recipes are the guest network and opening a door (UI-3), which need no new kind of network. A recipe keeps the owner's answers, not plans, and proposes each step when its turn comes |
| UI-3 | Opening one port takes six plans on the out-of-box router; a guest network four pages; no guided path | High | M | networks | F-7 | UI; same root as F-7 (the recipes) and NW3-01 (why a door takes six plans) |
| F-68 | A pool of its own on every network: its range and lease | T2 | M | networks | ARCH-1, O25 | features 3.3; the architect's N6; P-6 |
| F-69 | Other networks out of shared mode (routed), so home can reach them | T2 | M | networks | F-68 | features 3.5; the architect's N7 |
| F-70 | Name lookup's own way: home names kept from guests, and names on a routed network | T2 | M | networks | F-68 | features 3.13; the architect's N8; architecture O25 |
| F-71 | IPv6 on every routed network | T2 | M | networks | F-68 | features 3.17; the architect's N9 |
| NW3-01 | The way out of NetworkManager's shared mode has never run end to end | T1 | M | networks | F-70, F-71; then the board (O14) | parity 3.3 "After round 3"; features 2.11, 6.4 to 6.8, 6.12, 7.1; seen again by NET |
| F-9 | Blocking and rules for one network or one group of devices | T2 | M | networks | F-70 | features 3.19, 3.20, 8.7; S-1 is merged (in Testing); the second designs: exemptions are written per network, for both families of address |
| F-4 | A plain access point mode: no sharing, no pool | T2 | M | networks | OW-20 | features 2.8, 5.6 |
| F-17 | DNS over HTTPS | T2 | M | networks | F-70 (the same job) | features 5.10 |
| F-19 | A resolver of the router's own (Unbound) | T3 | M | networks | F-70 | features 5.17 |
| K-50 | The gatekeeper's reader of its own table takes any `type` line inside a chain for the chain's own: a set written after a chain would be read as one | Low | S | networks | ARCH-1; before F-67 adds sets to the table | b1-firewall, seen; `jobs/gatekeeper/nftables.rs:567` `chains_in`; latent: every set comes before the first chain today |
| ARCH-5 | The tunnel job's two ways are two jobs | Medium | L | anywhere network | OW-15 | ARCH; the architect's T1; P-8 |
| F-29 | Tailscale: everything to see: straight or through a relay, bytes, the key's end, what is approved | T2 | M | anywhere network | ARCH-5 | features 7.35; the architect's T2 |
| F-26 | Tailscale: be a way out for the other devices | T2 | S | anywhere network | ARCH-5 | features 7.28, 7.29; the architect's T3 |
| F-28 | Tailscale: take its name servers; one suggested line for its names; later a real certificate | T3 | S | anywhere network | ARCH-5 | features 7.30, 7.32; the architect's T3 |
| F-72 | Tailscale: be a helper (a peer relay) for the other devices | T3 | S | anywhere network | ARCH-5 | features 7.36; the architect's T3 |
| F-25 | Tailscale: join with a one-time key; connected or not; never a logout | T2 | M | anywhere network | ARCH-5; OW-16 for the switch | features 7.23, 7.37, 7.40; the architect's T3; P-9 |
| F-73 | Tailscale: guard the way in, and say on every page when an offered network collides with the home | T2 | S | anywhere network | F-29 | features 7.41; the architect's T4; P-9, P-10 |
| F-74 | Tailscale: the key's end as a limit, told before it runs out | T2 | S | anywhere network | F-78 | features 7.24; the architect's T5 |
| F-27 | Tailscale: share home with it, as a recipe (the offer, the gatekeeper's switch, a name lookup line) | T2 | M | anywhere network | F-7, F-26; F-69 for a network in shared mode | features 7.25; the architect's T6 |
| F-30 | Tailscale: install it from the Software page | T2 | S | links | ARCH-5 | features 7.22 |
| F-23 | WireGuard: when each end last spoke, and its bytes | T2 | S | tunnel | ARCH-5 (it moves the folder); PC-2's netlink read, or `wg` | features 7.6 |
| F-24 | WireGuard: bring in a provider's file; more than one tunnel | T2 | M | tunnel | ARCH-5 | features 7.7, 7.8 |
| F-66 | An OpenVPN client | T2 | M | tunnel | OW-12 | features 7.10 |
| F-1 | See the Wi-Fi networks around and pick one to join; the relay card | T2 | M | relay | the three that go first | features 1.6; the architect's R1 |
| O27 | The cable uplink still sends the router's name when it asks for an address | Low | S | relay | the three that go first | architecture O27; the lane owns `jobs/uplink/` |
| K-3 | The Uplink page offers a container's pipe (`veth…`) as a cable port | Low | S | relay | the three that go first | seen by the planner at `2ee50c7` |
| F-37 | The finder: printers and casts found between networks the owner pairs (the avahi way) | T2 | L | relay | ARCH-1, F-67 | features 9.11; the architect's R4; P-12 |
| F-75 | A Wi-Fi relay on one radio: the home Wi-Fi follows the uplink's channel | T2 | S | relay | F-6 (the same file) | features 9.22; the architect's R2; P-14 |
| F-38 | The address relay: another server lends a network's addresses | T3 | S | relay | F-68 (the same files) | features 9.1; the architect's R3 |
| F-76 | The finder's own repeater: one-way finding, and searches by media boxes | T3 | M | relay | F-37 | features 9.12; the architect's R5; P-13 |
| F-77 | The Relays place in the layouts | T3 | S | relay | F-1, F-38, F-37 | features 9.23; the architect's R6; P-11 |
| F-39 | Group TV (IGMP proxy) | T3 | M | relay | a provider's TV line to record | features 9.13; designed, not built (swarm-architect 3.6) |
| F-40 | Wi-Fi bridge links (WDS, client bridge) on radios that can | T2 | M | relay | a board whose radio lists 4-address mode; OW-13 | features 9.3, 9.4; drop-in 8.1 #3 |
| F-41 | Mesh, and more access points set up from one place | T3 | L | relay | a board whose radio lists mesh point; OW-13 | features 9.5, 9.6 |
| F-43 | IPv6 passed down when the provider gives one small block | T3 | M | relay | O23 | features 9.18 |
| O32 | A wickd that hangs is not started again (only one that crashes) | Medium | S | monitor | the install lane (a file); then a check on the board | architecture O32; features 11.51; the architect's M2; P-20; swarm-web 7 |
| O7 | wick's journal lines also go to the system log, so a log server carries them off the router | T3 | S | monitor | the rest lane (`main.rs`); RUN-1 and RUN-2 seen mended in round 5, or a second writer doubles a leak | architecture O7 (rest); features 11.52; the architect's M7; P-19 |
| F-51 | The numbers door: a page of numbers for monitoring tools; which jobs are read on a timer | T3 | M | monitor | ARCH-2; BB-H1 and RUN-3 seen mended in round 5 (both in Testing) | features 11.23, 11.27, 11.46; the architect's M1; P-15 |
| F-78 | Limits: a number may have a line it should not pass | T2 | M | monitor | ARCH-2 | features 11.37; the architect's M3; P-16; NET-3 went first (merged): a limit on speed alone misses a link that loses packets. Slow and lossy are two rules of one shape (a number, a window, a limit), so they can be rows like `WATCHED` (b2-health) |
| F-46 | News told: a message when something is wrong, to a place the owner armed | T1 | L | monitor | ARCH-2, F-78, ARCH-3, OW-18 | features 11.35, 8.25; the architect's M4; P-17; its rating is reviewed by the security department before it merges (SEC-1's lesson) |
| F-79 | Step times: how long each step of a change took | T3 | S | monitor | ARCH-3 (the same files) | features 11.28; the architect's M5 |
| F-47 | Each device's history by day and month | T2 | M | monitor | OW-17 | features 11.24; the architect's M6; P-18; architecture O4 |
| F-80 | The old-tools door (SNMP), as a job of its own | T3 | L | monitor | every other monitor ticket: it is last | features 11.47; the architect's M8 |
| F-81 | Delay while the line is busy, and jitter | T3 | M | monitor | ARCH-2 | features 10.13; same root as NET-17; the health builder's design note for it is in b2-health, "Seen"; jitter is merged with NET-17 |
| F-45 | A monthly allowance, with a warning | T2 | M | monitor | F-78, F-46 | features 10.11 |
| F-48 | Device history: joined, left, first seen | T2 | M | monitor | ARCH-2; not in the design yet | features 11.25 |
| F-50 | Numbers not read yet: free space, the queue's drops and delay, running programs | T2 | M | monitor | ARCH-2 | features 10.12, 11.12, 11.13 |
| F-52 | Pages that change while you watch | T2 | L | monitor | ARCH-2; not in the design yet | features 11.14; the old plan's wave C "live" |
| F-5 | A picture of what hangs where (network map) | T2 | M | monitor | not in the design yet | features 2.10; architecture O13 |
| F-33 | Ad block: who asked for what, counts per device, charts over days | T2 | L | monitor | OW-14 | features 5.16, 8.11, 8.12 |
| F-49 | What a device talks to | T3 | L | monitor | a decision: the design advises against sending flows out (swarm-architect 4.8) | features 11.26 |
| K-26 | The health tick takes the lifecycle only to copy the machine | Low | S | third of three | ARCH-2 moves the file: do it there | swarm-web needs |
| K-60 | The health checks job reads the clock itself | Low | S | third of three | ARCH-2 moves the code: do it there | b2-structure, seen; `jobs/health_checks/mod.rs:1183` `utc_now`, called by the health tick in `server/src/health.rs`; against the code rule's R6 (the one clock the architect counted in the jobs). Its row in the structure test's list says "none yet": this is its ticket |
| NET-16 | One access point radio only: a dual-band router loses its 2.4 GHz network | Medium | L | wifi, later | a board with two access point radios | NET; same root as F-11; the wifi builder: it needs settings for each radio, a country for each self-managed radio, and `board::Radio` for each phy, which K-6 already reads |
| F-11 | Two radios at once (a network per band), band steering, 6 GHz | T1 | L | wifi, later | a board with two access point radios | features 4.11 to 4.13; same root as NET-16 |
| W-2 | 160 MHz for the hostapd way | T3 | M | wifi, later | OW-9 | swarm-wifi W-2; features 4.14 |
| F-13 | Send a device off the Wi-Fi | T2 | S | wifi, later | O20 | features 4.28 |
| O28 | Handover plans for the wireless network and for schedules | T3 | M | wifi, later | O14 (to be tried on the board) | architecture O28 |
| K-55 | A job's folder reads a file by itself and names the machine: the Wi-Fi's pictures | Low | S | wifi, second round | ARCH-17 (a picture then asks the store for its answers, and the concept for its settings) | b1-wifi, seen for the architect; b2-structure, seen; `jobs/wireless_network/pictures.rs:62` (the file) and `:35` (the machine); against the code rule's R6 and its layers. Its two rows in the structure test's list say "none yet": this is their ticket |
| K-21 | Not started: the lifecycle page as a timeline, a 404 page, the guide's chapters as rows | Low | M | ux, second round | the critic's next round | swarm-ux open; the critic did not judge them |
| K-22 | The keep countdown and the agent-waiting banner were styled but never seen live | Low | S | ux, second round | apply mode, or an agent's plan: the critic could not see them either | swarm-ux open; UX "Could not test" |
| O5 | The final look and motion (the critic: 5 of 10, then 5.5) | T2 | L | ux | UX-1 to UX-25, then the critic's next round | architecture O5; features 14.15 |
| K-33 | One system-log line shows a raw terminal colour code | Low | S |  | a department to confirm it | DOC, seen in passing, not verified |
| K-34 | Address sharing says the connection tracker is "not loaded" while Usage counts its entries | Low | S |  | a department to confirm it | DOC, seen in passing, not verified |
| F-2 | IPv6 through a tunnel (6in4, 6rd) | T3 | M | relay | a public IPv4 address to test on, or O29 | features 1.21; drop-in 8.2 #53 |
| F-22 | The fast path (flow offloading) | T3 | M | firewall, later | a board check (O22) | features 6.20 |
| F-36 | Watch for attacks inside the traffic | T3 | L |  | no decision yet | features 8.24 |
| F-44 | Shaping that follows a line whose speed changes | T3 | M |  | F-81 would show whether it is needed | features 10.10 |
| F-54 | Search and filter the logs | T3 | S | pages | the pages lane | features 11.41 |
| F-56 | Set wick up from the browser the first time | T1 | M | install | F-55; SEC's view on who may set the first password | features 12.13 |
| F-86 | A first-start path: the Status page says which three things to do first | T1 | M | networks | F-7 (it is a recipe) | UI, round 4 "not covered"; features 14.26; same root as UI-3's guided path |
| F-57 | A Raspberry Pi out of the box, proven on a Pi | T1 | M | install | a Pi; O30 | features 12.14; swarm-board "Not done"; DOC-2 and NET-8 are what the documents and the Wi-Fi job must say until then |
| F-58 | wick updates itself, with a way back | T1 | M | install | OW-11 | features 12.11 |
| F-59 | A wick image for a router model: the base, a seam for the service manager, plain ways, switch ports, upgrade by image | T1 | L | image | O29, OW-2 | features 2.6, 12.15, 12.16; drop-in 5 to 7 |
| F-60 | Lights that mean something; a reset button that works | T2 | M | image | O29, OW-13 | features 12.19; drop-in 8.1 #19 |
| F-62 | Pages in other languages | T2 | L | pages | the pages lane | features 12.26 |
| F-63 | A USB drive shared at home (a storage package) | T2 | L |  | OW-13 | features 13.1; drop-in 8.1 #6 |
| F-64 | Certificates and one front door for home services | T3 | L | links | a design; then the links lane's second round | features 13.6, 13.7, 9.20 |
| K-28 | Settings from DD-WRT: what is still left out (a second radio, doors for chosen senders, the country, priority rules, VLANs, tunnels' keys, the public name, a third Wi-Fi name) | T2 | M | flow, second round | F-20, F-6, F-11 for the rest; K-43 is its two parts that can start | drop-in 10.3; features 12.8; NET-16, NET-14 |
| K-31 | Small parts the job pages say are not built: a usage period from a chosen day; sticky timeouts in load balancing; names through a tunnel's own name server; probes tied to one uplink; a secret per RADIUS server | T3 | M |  |  | parity, Status lines of usage, load-balancing, road-rules, health-checks, wireless-network |
| NW-11 | The road rules page's where-from warning: parity says it reads one switch only; the code now reads more | Low | S |  | NET to confirm (it did not name it this round) | parity, road-rules Status; `road_rules/mod.rs` |
| PC-5 | wick and DD-WRT side by side in a virtual machine (workloads W1 to W7) | T2 | L |  | OW-1 | swarm-compare PC-5 |
| O26 | Three jobs read the job list from the registry (a cycle a test pins) | Low | M |  | a seam change; the architect did not place it | architecture O26 |
| O1 | Who owns the radios on the board, settled job by job | T3 | S |  | O14 | architecture O1 |
| O10 | Agent tokens that run out | T3 | S | door, later | O22 (a clock the board can trust) | architecture O10 (rest); features 14.12 |
| F-83 | The state view: every table wick keeps in memory, on disk or reads from the machine, what each row means, and which step of the lifecycle reads and writes it (a page, an API, an MCP read) | T3 | L | state | its stories: ST-1 to ST-9; ARCH-17 for a row per question | the owner's bar; features 11.53; swarm-architect-2 1 |
| ST-2 | The machine's tables, the twelve most asked: a declaration and a rows function beside each reader | T3 | M | state | ST-1 | swarm-architect-2 1.7; under F-83. It adds lines to seven files of `programs/`; ARCH-1 moves code out of three of them |
| ST-3 | The other twelve machine tables | T3 | S | state | ST-2 | swarm-architect-2 1.7; under F-83 |
| ST-4 | wickd's own memory: each part counts its tables (rows, bytes, bytes at the cap) and gives rows for a viewer | T3 | M | steady, second round | ST-1; ARCH-13 with ARCH-9 (the same seam: one builder, in that order) | swarm-architect-2 1.7 and 4; under F-83; P-28. One function added at the end of seven server files |
| ST-5 | The disk tables: wickd's own files, and the files the ways declare | T3 | S | state | ST-4 | swarm-architect-2 1.7; under F-83; no file's text is in any answer |
| ST-6 | The page `/state` and `/state/<table>`, in the menu beside Lifecycle and Concepts | T3 | M | state | ST-2, ST-4, ST-5; UX-3 (tables that break words) | swarm-architect-2 1.5 and 1.7; under F-83; P-22: the list asks the machine nothing, a machine table at most its one question. OW-24 says whether personal rows show at once |
| ST-7 | `GET /api/state` and `/api/state/<table>` | T3 | S | state | ST-6 | swarm-architect-2 1.7; under F-83; the send limit it waited for is merged (RUN-3, in Testing) |
| ST-8 | The agent tool `state`, the eighth, with scope `read` | T3 | S | state | ST-6; OW-23 | swarm-architect-2 1.5 and 1.7; under F-83; nothing secret, no personal row, no other asker's plan, no journal line |
| ST-9 | The ties: a job page's own state, each stage's state on `/lifecycle`, and `docs/state.md` made from the code | T3 | S | state | ST-6 | swarm-architect-2 1.6 and 1.7; under F-83 |
| F-84 | Two memory scenarios: a small router within the 20 MB budget, and a machine with about 1 GB that is fast | T1 | L | scenarios | its stories: MS-1 and MS-4 to MS-8, with ARCH-16 and ARCH-19; the owner's Q1, Q3, Q5 and Q7 for four of them | the owner's bar; features 12.27, 12.28; swarm-architect-2 2; RUN-4, RUN-5 and O31 are its first numbers |
| MS-1 | The switch: `profile` in `wickd.json` (`small` or `roomy`), the one table of roomy values, and where each value in use came from | T1 | M | scenarios | Q1 | swarm-architect-2 2.2 and 2.9; under F-84; P-25; one line in `main.rs` |
| MS-4 | The rows of the roomy table, switched on one by one: plans, connections, the journal, names, answers; then the small defaults that change | T1 | S | scenarios | MS-1; ARCH-17 for the answers row; Q7 for the backups row | swarm-architect-2 2.3 and 2.9; under F-84; P-26. The mends its other rows waited for are merged, in Testing (RQ-H4, RUN-3, RUN-1, S-1). The numbers are the study's until the owner curates them (Q2, Q4, Q6, Q8, Q9) |
| MS-5 | The password check's cost as two named numbers; a hash made at one cost is checked at the other and replaced at the next correct login | T1 | M | scenarios | Q3; the security department's review | swarm-architect-2 2.6 and 2.9; under F-84; P-31; ARCH-19's third bound |
| MS-6 | Long monitor history, where the owner chooses | T1 | M | scenarios | Q5; ARCH-2 | swarm-architect-2 2.9; under F-84 |
| MS-7 | The gate for both budgets: the ledger, the two memory runs, the crowd | T1 | M | steady, second round | ST-4; MS-1 for the second profile | swarm-architect-2 2.7 and 2.9; under F-84; P-28; the send limit is merged (RUN-3, in Testing) |
| MS-8 | The installer writes the first profile and says why; the System page shows the machine's memory beside the profile in use | T1 | S | install | F-55, MS-1 | swarm-architect-2 2.9; under F-84 |
| ARCH-16 | A job's parameters are drawn, taken and checked by hand in 25 jobs; a way's are done by the concept | Low | M | the jobs' sweep | the window in which ARCH-1 and ARCH-4 hold the jobs' folders | ARCH; the architect's MS-2; P-30: it is also where the profile reaches a job's caps |
| F-85 | The code rule: each concept related to the lifecycle, and "no spaghetti" measured in the gate | T3 | L | structure, then the sweeps | its stories: CR-1 and CR-2 are merged (in Testing), and ARCH-14 with them; ARCH-13, ARCH-15 and ARCH-18 are left; K-61 is proposed | the owner's bar; swarm-architect-2 3; the limits are the owner's to move (OW-25) |
| K-61 | The structure test lets a known number that fell grow back to its listed value: a fourth way to fail ("FELL: write the new number") would hold it | T3 | S | structure, second round | the architect's word: it costs a row edit each time a long function shrinks | b2-structure, seen; a proposed story under F-85 |
| K-48 | Which jobs show who is at home is a list in the registry, not a fact each job declares | Low | M | the jobs' sweep | the window in which ARCH-1 and ARCH-4 hold the jobs' folders | b1-door, seen; `registry::SHOWS_PEOPLE`; 17 files' declarations change |
| RS-02 | The `unwrap` ban reaches tests, so some tests can pass without testing | Medium | M | standards 1 | the feature waves | research-standards |
| RS-07 | A thin lint table and gate | Low | S | standards 1 | the feature waves | research-standards |
| RS-08 | A test that depends on 5 ms; no test feeds broken input to every parser | Low | M | standards 1 | the feature waves | research-standards |
| P-L2 | A test that keeps the course true | Low | S | standards 1 | the feature waves | swarm-learn P-L2; DOC-3 shows why |
| RQ-L3 | Static text copied into owned strings on every view | Low | M | standards 2 | standards 1 | research-quality |
| RQ-L6 | Layouts stored twice; the stylesheet copied on every request | Low | S | standards 2 | standards 1 | research-quality |
| RQ-L7 | The simulated machine keeps every command it ever ran | Low | S | standards 2 | standards 1 | research-quality; ARCH-4 may close it |
| K-49 | One parsed ruleset is still about 265 KB for the board's 15 KB of text: a rule's body is kept as a JSON tree | Low | M | standards 2 | standards 1 | b1-firewall, seen; `programs/nft.rs:249`; what is left of RQ-H3 now that the copies are gone |
| PC-2 | Fewer programs started: plain file reads for seven small tools, then netlink for `ip`'s reads | T3 | L | standards 2 | PC-1, a measurement on the board | swarm-compare PC-2; comparison 5.2 |
| ARCH-7 | "Read, or not known and why" has four spellings | Low | M | standards 2 | ARCH-1 | ARCH |
| RS-05 | 51 results thrown away, 25 of them journal writes | Medium | M | standards 3 | standards 2 | research-standards |
| RS-04 | Errors are plain strings | Low | L | standards 3 | standards 2 | research-standards |
| ARCH-11 | A line kept as written costs three hand-written impls, 49 times | Low | M | standards 3 | standards 2 | ARCH; it rewrites the code RS-04 touches |
| RS-03 | No tool checks the documentation (1,331 public items without a comment) | Medium | L | standards 4 | standards 3. Its first half, broken links as errors, goes into the gate with standards 1 | research-standards |
| RS-06 | Lines up to 1,422 characters; settings named `s` in 236 functions | Low | L | standards 5 | everything else | research-standards |
| RS-09 | Small differences: `page` and `draw_page`, three `lock` helpers | Low | M | standards 5 | everything else | research-standards |
| RS-10 | 79 public types without `Debug`; manifests without `publish = false` | Low | M | standards 5 | everything else | research-standards |

## Done

| id or source | What | Fixed in |
|---|---|---|
| DOC-20 | Two judging records held a private local path; a gate step now keeps such paths out | `e263231` |
| DOC-9 | The CHANGELOG left out five merged features | `7db7acf` |
| DOC-16 | `docs/plan.md` still showed the board lane running | `7db7acf` |
| BB-C1 | A crash or stop in the keep window left the last step applied, while the journal said "undone" (Critical); seen fixed again by SEC and BB | `0440541` |
| RQ-H1 | The journal check skipped an oversized file and still said every line follows (High) | `23c0a26` |
| RS-01 | Two tests used fixed `/tmp` folders and failed when runs overlapped (Medium) | `d6d166e` |
| LN-3 | 40 MHz on 2.4 GHz was planned without a word; seen fixed by NET | `01379d5` |
| P-E4 | The concept hands a job's numbers to the server (`Concept::metrics`) | `c62fbd2`, merged `62eb3ad` |
| P-E5 | Every manual chapter is held to the explained-concepts test | `3d8f40d`, merged `3158926` |
| the board's step 0 | The web lane is merged | `ee61a38` |
| swarm-ui needs | A long time reads as days, hours and minutes | `485d5d6` |
| swarm-ui needs | The numbers grid, the folds and the Concepts link are styled | `5e3ab26` |
| swarm-wifi needs, swarm-shield needs | Pages wider than a phone's screen (the Wi-Fi, Blocklist and Status pages) | `3c6006f` |
| swarm-ux round 1 | The "?" jumped a row when its help opened | `6333478` |
| swarm-ux needs | Static files were sent `no-store` and never compressed; seen fixed by BB | `ee61a38` |
| swarm-look 5 | A layout names its skin; the glance reads by declaration (now A149, A150) | `d7e3f0f` |
| swarm-monitor decisions | Pictures after anchors; watched numbers as data (now A151, A152) | `ec0a52b` |
| swarm-board, swarm-web decisions | Board facts as a module, the web server's limits, static files by version (now A154 to A160) | `7db7acf` |
| swarm-engineer needs | The engineer's manual links the course | on `dev/firmware` |
| the lead's integration list | Numbers the ui member could not read: the uplink's bytes, whether the next router answers, temperature | `203de13`, `a180e92`, `2ee50c7` |

## Won't do

Decided against, with the reason. Do not file these again; argue with the reason instead.

| id | What | Why |
|---|---|---|
| F-42 | Wake packets passed on from another network | the router's own page already wakes a device on whichever network it is on, so nothing needs passing on (swarm-architect 3.1) |
| BB3-01 | `Host: localhost:<port>` is accepted | only on a loopback listener from a loopback peer; pinned by a test in round 3 |
| BB3-02 | The pause after wrong passwords from one address holds out an owner who shares that address | by decision A110: it is temporary and counted before hashing, and the owner can log in from another address. BB-2, the global bucket, is a different thing and is open |

[features.md](features.md) carries each of these rows, and the eight rows still marked †
(decided against earlier, and asked about again in OW-12 and OW-13):

| What | Why | Decided in | Features |
|---|---|---|---|
| Apps opening doors by themselves (UPnP, NAT-PMP, PCP); port triggering | any device at home, malware too, could open a door to itself | standard A-07; parity 2.1 rows 35, 36 | 6.9, 6.10 |
| A list of devices that may join the Wi-Fi; one-button pairing | a hardware address is easy to copy; the WPS PIN can be guessed | standard K-04, G-06 | 4.23, 4.24 |
| A login server on the router (FreeRADIUS) | a server belongs elsewhere; Wi-Fi to an outside server is built | parity 2.1 row 19 | 4.22 |
| Old dial-in kinds and old tunnels (PPTP, L2TP, PPPoA, SoftEther, EoIP, GRE, VXLAN); IPsec for now | old, or with broken encryption; WireGuard and Tailscale do the job | parity 2.1 rows 1, 8, 21 | 1.12, 7.11, 7.12 |
| Tailscale's Serve and Funnel; Tailscale's own SSH | a door to the internet the gatekeeper would not see; logins handed past the SSH rules on Admin access | swarm-architect 2.8 (A86, A94) | 7.33, 7.34 |
| A mobile modem | no modem to test with; a wrong SIM PIN tried again locks the SIM | parity 1.29 #6 | 1.9 |
| Joined cables; a login on cable ports | it takes both ports and a special switch; rare at home | parity, home-network; 2.1 row 7 | 2.7, 2.9 |
| A sign-in page for guests | the wall gives the safety; a portal adds a login | parity 3.3 #87 | 3.15 |
| Raw rule text, scripts, a raw crontab, kernel switches by hand, Telnet | every change is a plan of declared commands | standard P-01, P-03; parity 1.28 | 6.21, 12.22, 12.23, 12.24 |
| Filters by keyword or URL; a proxy that strips ads | blind to HTTPS unless it breaks it | parity, access-rules and blocklist | 6.25, 8.20 |
| A speed test | tens of megabytes to a stranger's server | parity 3.3 #107 | 10.3 |
| Flow records sent out; packet capture | the finest-grained personal data the router has, sent away; a shell's job | parity, usage and diagnostics; swarm-architect 4.8 | 11.48, 11.49 |
| A second router standing by | one board | parity 1.28 spare-router | 12.25 |
| A login line passed through, or served | a provider's job | parity 1.28 dial-in-server | 9.19 |
| Media, printers, a web server, Tor and proxies, containers, a company's tunnel, the provider managing the router | not a router's job in this package; TR-069 hands control away | parity 1.28 | 13.2, 13.3, 13.8 to 13.12 |

Out of reach, so not tickets either: a DSL modem inside the router (1.13); routers with closed
Wi-Fi drivers, 4 MB of flash or MIPS processors (12.17).

---

## Lanes and order

A lane is the work one builder owns, in its own worktree and branch. Two lanes never own the
same file. The shared files take **added lines only**: `registry.rs`, `jobs/mod.rs`,
`programs/mod.rs`, the three layout files, `GLOSSARY.md`, the fixtures README. `simulated.rs`
is one of them too, except while the machine lane holds it wholly.

**How many side by side.** Six by rule. While Highs were open the lead ran nine in wave 1.
Five run now.

The order: what is Critical or High first; then what the owner named; then the standards pass,
with renames last because they touch every file.

**Since `c81df48` the gate holds the code rule.** A lane that merges `dev/firmware` runs
`cargo test -p wickd structure`. NEW and GREW name the file, the line, the rule and what to
do; DONE asks for a row to be deleted. One number stands exactly at its limit: 500 lines sit
in a block of 8 lines or more that is written twice. One more copy anywhere fails the gate,
until ARCH-18 mends its four pairs.

### Wave 1: eight lanes merged, one running

Each lane's record is `docs/judging/b1-<lane>.md`.

| Lane | Merged at | What is left of its tickets, and where it went |
|---|---|---|
| docs | `38dd69b` | nothing. Its second round: K-39, K-53 |
| firewall | `9989354`, `c268dcd` | UI-16, never started: its code is in other lanes' files (pages) |
| lifecycle | `daa6919` | the rest of RQ-M3, with ARCH-3 |
| shield | `1c28700`, `8e71689` (its second pass: S-1, F-31) | the rest of SEC-1 (a field kind in core: pages); the rest of UI-10 (the rest lane) |
| wifi | `705b380` | nothing |
| flow | `cb51a6b` | UI-4's backup third (the machine lane) |
| door | `c6490d8` | BB-L3's `outputSchema` (a design first); the rests of BB-L4, BB-L7 and K-27 (the rest lane) |
| steady | `61805ed` | BB-7 (a decision: the lead's number); RUN-7 (the rest lane); RUN-4 and RUN-5 (the board) |
| ux | still running, `dev/b1-ux`, in its third round | UX-1 to UX-25, with UI-7, UI-8, UI-14, UI-15, UI-20. Files: `server/src/style.css`, `base.css`, `html.rs`, `graphs.rs`; `core/src/screen.rs`, `node.rs`, `theme.rs`; in `server/src/skins/` only what UI-7 and UI-8 need; in `server/src/pictures.rs` only the history and timeline drawing |

### Wave 1b: two lanes merged, two running

As the lead started them. The two merged records are `docs/judging/b2-health.md` and
`b2-structure.md`.

| Lane | Branch | Tickets | Files it owns |
|---|---|---|---|
| machine, running | `dev/b2-machine` | NET-5, UI-4, NET-6, PC-1, SEC-3, LN-2, LN-4, LN-5, LN-6, RQ-L1, F-18, and RUN-11's constant | `packages/router/src/linux.rs`, `no_links.rs`, `simulated.rs` (wholly); `programs/journalctl.rs`; `fixtures/`; `jobs/name_lookup/`, `jobs/admin_access/`, `jobs/home_network/`; `jobs/tunnel/wireguard_nm.rs`; their three chapters |
| rest, running | `dev/b2-rest` | what the eight builders left in server files they did not own: the proposal line as talk (the rest of RUN-1), K-1's other half (the make-token form's choice), RUN-7, BB-L4, UI-10's rest, K-27's rest, BB-L7's rest, `Reading::Microseconds` (the rest of RUN-6), a typed record of how a change ended (RQ-M5) | `server/src/pages.rs`, `lifecycle.rs`, `main.rs`, `account.rs`, `dropin.rs`, `handler_tests.rs`; `core/src/metric.rs`; `docs/engineering/ownership.md`, `working.md` |
| health, merged `eb716bf` | `dev/b2-health` | NET-3 and NET-4 are mended, and the health tick's journal lines are talk. NET-17 in part: each check's jitter is merged; delay while the line is busy is left, with a design note in the record | free again: `jobs/health_checks/`; `server/src/health.rs`; `core/src/history.rs` |
| structure, merged `c81df48` | `dev/b2-structure` | CR-1 (the structure test: nine numbers held in the gate), CR-5 (ARCH-14: no circle left in core or the router package) and CR-2. The server's circle of 26 stays: ARCH-13 | free again: `programs/ss.rs`, `core/src/job.rs`, `server/src/places.rs`; new: `server/src/structure.rs`, `core/src/declare.rs` |

Two lanes took the next free places:

| Lane | Branch | Tickets | Files it owns |
|---|---|---|---|
| install | `dev/b3-install` | F-55 | as planned in wave 1: new `server/src/install.rs`, `cli.rs`, `server/systemd/`; the lead's brief to the builder is what holds |
| links | `dev/b3-links` | K-4, F-35, F-20 | as planned in wave 1: `jobs/hosting/`, `jobs/software/` |

The gate at `eb716bf`: 1,891 tests, the board binary 8,101,352 bytes. The gate for `c81df48`
was running when this page was written; the structure lane's own gate on the same code counted
1,910 tests and 8,102,376 bytes.

Where the running lanes meet. Each is one line or one function in another lane's file; the
lead says who makes it.

| Ticket | Its lane | The other lane's file |
|---|---|---|
| UI-4, its backup third | machine | the simulated machine must answer `/etc/wick/*.json` from the `--settings` folder. That is machine's (`simulated.rs`); the one line that hands it the folder is in `main.rs` (rest) |
| K-1's other half | rest | `account.rs` already reads `people` from the form. The checkbox itself is drawn by `jobs/admin_access/mod.rs` (machine). `wickd token --people` is K-58 (`cli.rs`: install) |
| RUN-11's constant | machine | `no_links.rs` gives the `.wick-new` suffix a name; `main.rs` (rest) then uses it |
| F-55 | install | its one line in `main.rs` is the rest lane's. `wickd install` must not cut off SSH on a machine with no home bridge (DOC-2) |
| ARCH-14, its last line | merged | `jobs/admin_access/mod.rs:52` (machine) may name `programs::ss::SSH_PORT`; then `firewall.rs` need not hand it on |
| F-18 | machine | one added line in the helper's checker, `helper_content.rs` (the shield lane's; merged, so free) |
| K-59 | ux | the timeline's lane is `pictures.rs` (ux); the Status card's sentence is in `monitor.rs`, which no lane holds |
| K-41 | none | `server/src/monitor.rs` was in no lane's list, and the health lane merged without it. ARCH-9 and ARCH-2 reshape the file later |

### What the builders asked of others

Every "Needs from others", "Seen for other lanes or the architect" and proposal in the ten
records was read: wave 1's eight, and the health and structure lanes'. What another lane had
already done is not listed (the firewall, wifi and shield lanes did the documents builder's
needs; the flow and door lanes did the lifecycle builder's; the lead mended `architecture.md`;
the health lane wrote its tick's lines as talk; `answer_send_seconds` is in the list of
parameters). What a running lane holds is in its row above. The rest became tickets, each
checked in the code or on the running program:

| Ticket | What | From | Lane that holds the file | Column |
|---|---|---|---|---|
| K-41 | pictures are drawn while the monitor's lock is held, and the channel map runs `iw` there | wifi | none (`monitor.rs`): health's second round by the lead's word, else steady's with ARCH-9 | Ready |
| BB-7 | refuse a chunked request body with 411 | steady (its P-2) | none running (`steady.rs`): steady, second round, once the lead numbers the decision | Ready |
| K-42 | "On this page" repeats a heading | wifi | ux (`core/src/screen.rs`) | Ready |
| K-43 | the importer leaves out doors for chosen senders and the country | firewall, wifi | none: flow, second round (`packages/router/src/dropin/`) | Ready |
| K-44 | the import says "High" where the tools say `high` | door | rest (`dropin.rs`), not on its list | Ready |
| K-45 | two comments that are no longer true | door, the architect | door, second round (`mcp.rs`); one line is shield's (`helper.rs`) | Ready |
| K-46 | a bad pasted backup gets two problems | flow | none: flow, second round (`jobs/backup/`) | Ready |
| K-47 | three small costs: the layout copied, the chain check kept twice, 29 jobs built to find one | lifecycle, door | rest (`pages.rs`), not on its list; one line in `registry.rs` | Ready |
| K-48 | which jobs show who is at home is a list in the registry | door | the jobs' sweep | Backlog |
| K-49 | one parsed ruleset is still 265 KB | firewall | standards 2 (`programs/nft.rs`) | Backlog |
| K-50 | the gatekeeper's reader of its own table, and a set after a chain | firewall | networks (`jobs/gatekeeper/`) | Backlog |
| K-51 | a list of your own may resolve to an address at home | shield | none: shield, second round | Ready |
| K-52 | the older test that keeps the server out of the jobs never reads `main.rs` | shield | lifecycle, second round (`boot.rs`) | Ready |
| K-53 | glossary rows proposed and not added, or to be folded | steady, health | docs, second round | Ready |
| K-54 | two names drawn on top of each other on the channel map | wifi | none: wifi, second round | Ready |
| K-55 | a job's folder reads a file by itself and names the machine | wifi, structure | none: wifi, second round, after ARCH-17 | Backlog |
| K-56 | a timetable's target jobs are planned from an old look | the architect | lifecycle, second round | Backlog |
| K-57 | no rule says in which order the locks are taken | the architect | steady, second round, after it is measured | Backlog |
| K-58 | `wickd token` has no `--people` | door | install (`cli.rs`), not on its list | Ready |
| K-59 | loss is told as a slowdown, and has no lane of its own on the timeline | health | ux (`pictures.rs`); one sentence in `monitor.rs` | Ready |
| K-60 | the health checks job reads the clock itself | structure | with ARCH-2, which moves the code | Backlog |
| K-61 | a fourth way for the structure test to fail: a number that fell may not grow back | structure | structure, second round, on the architect's word | Backlog |
| K-62 | `architecture.md` names the old home of a way's declared types | structure | the lead | Ready |

Needs that an existing ticket already carries: the firewall builder's three changes for UI-16;
the lifecycle builder's two places outside a plan and the steady builder's typed `apply_kept`
(RQ-M3 and RQ-M5, with ARCH-3); the shield builder's field kind (SEC-1) and next-step sentence
(UI-10); the door builder's output schemas (BB-L3); the documents builder's course test (K-39);
the wifi builder's notes for an automatic channel and a second radio (NET-15, NET-16); the
health builder's design for delay while the line is busy (NET-17, F-81); the structure
builder's notes that the server's circle is one of 22 modules now (ARCH-13), that the sizes
are 14 functions, 4 files and 9 nestings (ARCH-15), that two tests say the same thing (ARCH-3),
and that ARCH-18 should move up.

**Files no running lane holds.** For the first six, no lane was planned before this page was
written: the lead says who takes them.

| File or folder | What waits in it | A lane planned for it? |
|---|---|---|
| `server/src/monitor.rs` | K-41; one sentence of K-59 | no: health's second round by the lead's word, else steady's second round with ARCH-9 |
| `packages/router/src/dropin/`, `jobs/backup/` | K-43, K-46; and F-61, K-28 | no: "flow, second round" is new on this page |
| `jobs/blocklist/`; one line of `server/src/helper.rs` | K-51, F-34; one comment of K-45 | no: "shield, second round" is new |
| `jobs/wireless_network/` | K-54, K-55; and NET-15 with F-14, F-15, F-16 | no: "wifi, second round" is new; the networks lane takes the folder in wave 2 |
| `jobs/devices/` | UI-17 with F-82 | no: the health lane did not hold it |
| `jobs/health_checks/`, `server/src/health.rs` | F-53; K-60 | no, until ARCH-2 moves them: "health, second round" is new |
| `server/src/steady.rs`, `listen.rs`, `web_tests.rs` | BB-7, K-40 | yes: steady, second round |
| `server/src/boot.rs` | RQ-M5's last place, one of RQ-M3's five places, K-52's test | yes: lifecycle, second round, with ARCH-3 |
| `core/src/field.rs`, `parameter.rs`; `server/src/text.rs`, `new_end.rs` | the rest of SEC-1, BB-M2, BB-L6, K-20 | yes: pages, planned in wave 1 and never started |
| `server/src/guard.rs`, `mcp.rs`, `config.rs` | K-35, K-38, K-45; and a design for BB-L3 | yes: door, second round |

### Second rounds: the places that open as lanes merge

| Lane | Tickets, in order | Starts when |
|---|---|---|
| lifecycle, second round | ARCH-17; then ARCH-3, with the rest of RQ-M3 and RQ-M5's last place; ARCH-12; W-3, W-4, K-56, K-52 | the rest lane merges (`lifecycle.rs`) |
| steady, second round | ARCH-13 with ARCH-9; then ST-4; then MS-7. Beside them, in files of its own: BB-7, K-40; K-57 once it is measured | the rest and ux lanes merge |
| the jobs' sweep | ARCH-18 first: its four pairs of blocks, then its order and names; ARCH-16; K-48 | two of ARCH-18's pairs now; the rest when the machine lane merges, in the window of ARCH-1 and ARCH-4 |
| pages | BB-M2, BB-L6, K-12, K-20 and SEC-1's field kind; then O20, BB-L1, BB-L8, K-11, K-13, K-23 with ARCH-8, K-25, K-37, ARCH-10, UI-16 | the first five now; the rest after the ux and rest lanes |
| ux, second round | K-14 to K-19, K-24, K-36, K-42, K-59; K-21 and K-22 with the critic's next round | the ux lane merges |
| docs, second round | K-39, K-53 | a free place |
| door, second round | K-35, K-38, K-45; F-65; BB-L3 after its design; O10 after the board | a free place |
| flow, second round | K-43, K-46; F-61; K-28 as its features land | a free place |
| wifi, second round | NET-15 with F-14 (the choice at start), F-15, F-16, K-54; K-55 after ARCH-17 | a free place before ARCH-1 sweeps the folder, or after the networks lane's F-6 |
| shield, second round | K-51, F-34 | a free place |
| health, second round | UI-17 with F-82; F-53; K-41 if the lead gives it `monitor.rs` | a free place, before ARCH-2 moves its files |
| machine, second round | K-30 | the machine lane merges |
| structure, second round | K-61, if the architect agrees | a free place |
| install, after F-55 | K-58; MS-8 after MS-1; F-56 | the install lane merges |
| links, after its three | F-30 after ARCH-5; F-64 | the links lane merges |

### The order from here

1. **Now.** ux, machine, rest, install and links. Beside them, with no file of theirs:
   ARCH-18's two free pairs of blocks, so the gate's count of lines written twice leaves its
   limit; and ST-1, a new file in core.
2. **Then two server lanes, side by side**, when the rest and ux lanes are in. They hold what
   the architect's shortest list for code structure names (its record, 3.6):
   - *lifecycle, second round*: **ARCH-17**, one answer per question. RQ-H3 and RQ-H4 merged in
     the builders' own shapes; ARCH-17 is what is left of both. Then **ARCH-3**, a change in
     flight as one module: it closes RQ-M3 and takes in the five places that change the machine
     outside a plan.
   - *steady, second round*: **ARCH-13 with ARCH-9**. `Wick` leaves `main.rs`, and the circle
     of 26 server modules ends. Then ST-4 and MS-7, which stand on the same seam.

   They meet in three lines: ARCH-13 turns round two uses in `lifecycle.rs` and one in
   `schedule.rs`, and the lifecycle builder makes those.
3. **Beside them, in the router package, three tickets one at a time, as before.** ARCH-1,
   then ARCH-4, then ARCH-2. ARCH-1 and ARCH-4 touch no server file, so they run beside step 2.
   The jobs' sweep rides in their window: the rest of ARCH-18, ARCH-16 and K-48, in the same
   folders. ARCH-2 goes last, after ARCH-4 **and** ARCH-13: it moves the monitor onto the seam
   ARCH-13 makes.
4. **Wave 2, six lanes.** networks, anywhere network, relay and monitor, as designed; and the
   two the second designs add, **state** (F-83) and **scenarios** (F-84).
5. **Round 5** tests what is in Testing as soon as ux, machine and rest are merged at one
   commit. It does not wait for steps 2 to 4. The standards pass follows the feature waves.
   The board run comes whenever the owner answers OW-7.

The three that sweep, with what rides in their window:

| Order | Ticket | What it does | Starts after |
|---|---|---|---|
| 1 | ARCH-1 (the architect's N1) | one module finds the inside networks; ten ways stop naming the main bridge | the machine lane merges (shield and firewall are in) |
| 2 | ARCH-4 | the board in a test becomes a module; 33 copies of one helper go | ARCH-1, and every lane of waves 1 and 1b |
| 3 | ARCH-2 (the architect's M0) | the monitor becomes a module of its own; K-26 and K-60 are done with it | ARCH-4; ARCH-13 with ARCH-9 |
| in the window of 1 and 2 | ARCH-18 (CR-3), ARCH-16 (MS-2), K-48 | pairs of blocks written twice move below both; eleven ways go into the trait's order, and the pages and checks get one name; the concept draws, takes and checks a job's parameters; each job declares whether it shows who is at home | while ARCH-1 and ARCH-4 hold the jobs' folders; ARCH-18's pairs sooner |

### Wave 2: the owner's named features and the second designs, six lanes

From the architect's designs ([swarm-architect](../judging/swarm-architect.md) 1.7, 2.7, 3.6,
4.8 and 7; [swarm-architect-2](../judging/swarm-architect-2.md) 1.7, 2.9 and 4), in its order.

| Lane | Tickets, in order | Files it owns | Waits for |
|---|---|---|---|
| networks | UI-18; then ARCH-6 and F-7 with UI-3 and F-86 (the recipes, moved up), beside F-67, F-6, F-3 and F-8, one builder a folder; K-50 before F-67. Second track: F-68, then F-69, F-70 and F-71 side by side; then NW3-01, F-9, F-17, F-19 | `packages/router/src/networks.rs` (from ARCH-1); `jobs/gatekeeper/`, `jobs/wireless_network/`, `jobs/home_network/`, `jobs/traffic_shaping/`; new `recipes/` and `server/src/recipes.rs`; second track: `jobs/address_pool/`, `jobs/name_lookup/`, `jobs/ipv6/` | ARCH-1; F-7 also ARCH-6 and OW-19; the second track O25 |
| anywhere network | ARCH-5; then F-29 beside the settings (F-26, F-28, F-72, F-25); F-73; F-74; F-27 | new `jobs/anywhere_network/`; `jobs/tunnel/` during the move; `programs/tailscale.rs` | OW-15; F-25's switch OW-16; F-74 after F-78; F-27 after F-7 |
| relay | F-1 with O27 and K-3, beside F-37; then F-75, F-38, F-76, F-77 | `jobs/uplink/`; new `jobs/finder/`, `programs/avahi.rs` | F-37 after ARCH-1 and F-67; F-75 after F-6; F-38 after F-68 |
| monitor | O32 and O7 at once; then F-51 beside F-78; F-46; F-79; F-47; F-81 with the rest of NET-17; F-45, F-48, F-50, F-52; F-80 last | `packages/router/src/monitor/` (from ARCH-2); new `server/src/numbers.rs`, `heartbeat.rs`; `jobs/usage/` for F-47 | ARCH-2; F-46 also ARCH-3 and OW-18; F-47 OW-17 |
| state | ST-1 (it may start now); ST-2 then ST-3, beside ST-4 (in steady's second round) then ST-5; ST-6; then ST-7, ST-8 and ST-9 side by side | new `core/src/state.rs`, `server/src/state.rs`; added lines in the files of `programs/` and `board/mod.rs`; one added function in `journal.rs`, `applier.rs`, `config.rs`, `tls.rs`, `schedule.rs`; `api.rs`, `mcp.rs`; new `docs/state.md` | ST-4 on ARCH-13 with ARCH-9; ST-6 on UX-3; ST-8 on OW-23 |
| scenarios | ARCH-19 (MS-3); MS-1; MS-4 row by row; MS-5; MS-6; MS-8 in the install lane | `core/src/parameter.rs`; new `packages/router/src/profile.rs`; `server/src/config.rs`, `graphs.rs`, `auto_check.rs`, `secrets.rs`; for MS-6 `jobs/health_checks/` and `programs/wickd.rs` | MS-1 on Q1; MS-5 on Q3 and the security department; MS-6 on Q5 and ARCH-2; MS-8 on F-55 |

A small **tunnel** lane (F-23, F-24, F-66) takes `jobs/tunnel/` once ARCH-5 has moved Tailscale
out of it.

**What moved from the first-pass wave 2**, to follow the architect's first designs:

- *Sub networks → networks.* A network is a row, never a job. The work is two tracks: what
  works on the board as it runs (kinds, Wi-Fi names, ports, the recipe), and what needs each
  network routed with its own name and address server, which waits for the owner (O25).
- *Tailscale → anywhere network.* It leaves the tunnel job and becomes a job of its own
  (ARCH-5). The tunnel keeps WireGuard. Serve, Funnel and Tailscale's own SSH are not built.
- *Relays.* No relay job. Each kind stays with the job that owns its packets, and one place in
  the layouts gathers them (F-77). The finder is the one new job.
- *Observability → monitor.* The monitor becomes a module first (ARCH-2), and every door reads
  only its memory. The numbers door is the lane's centre; SNMP is last.

**What the second designs changed**, after reading round 4's tickets (swarm-architect-2, its
first table):

- *Recipes move up* (F-7, F-86, OW-19): UI-3 shows they are what makes several networks usable
  at all. A recipe keeps the owner's answers, not plans, and proposes each step in its turn.
- *The auto check is a door that looks*, so it has a named gap between runs whoever starts it
  (merged: BB-3 with SEC-8). The state view gets the same rule.
- *Loss becomes a watched number before any number gets a limit* (NET-3, merged, before F-78).
- *A radio is a row too*: a Wi-Fi name is given to a network on a radio (F-6; NET-16).
- *Exemptions are written per network*, for both families of address (F-9, after F-68).
- *The numbers door and the state API wait for the send limit* (merged: RUN-3).
- *A rating decides what an agent may do alone*, so the security department reviews the
  ratings of news told (F-46) and of each Tailscale setting before they merge.
- *The journal's leak goes before a second writer* (RUN-1 and RUN-2, merged, before O7).
- *One more relay kind*: IPv6 passed down from one small block (F-43; it waits for O23).
- *A number corrected*: one look of every job is 174 programs and 210 file reads, not "about
  460 programs"; only 239 of the 384 questions are different.

### The proposed decisions

They wait for the lead's number when their feature is built. Where one carries a question
that is the owner's, the Owner list has it.

**The architect's first twenty.** Six are in the Owner list: P-6 (O25), P-7 (OW-19), P-8
(OW-15), P-9 (OW-16), P-17 (OW-18), P-18 (OW-17). The other fourteen:

| # | Rule, in short | Built with |
|---|---|---|
| P-1 | A network is a row, never a job | ARCH-1, F-3, F-6 |
| P-2 | One shared module finds the inside networks; no job names a bridge | ARCH-1 |
| P-3 | One table per job, however many networks; never a mark per network | F-67 |
| P-4 | A network's kind is the gatekeeper's zone word, and there are five | F-67 |
| P-5 | A Wi-Fi name joins another network only while a running table rules it | F-6 |
| P-10 | Networks others offer are checked against the address plan at every look | F-73 |
| P-11 | "Relays" is a place in the layouts, not a job | F-77 |
| P-12 | The finder repeats only between networks the owner pairs, never a guest network, the uplink or a tunnel | F-37 |
| P-13 | wickd may run as a small service of its own, started and stopped by a job's plan | F-76 |
| P-14 | One radio, one channel: the home Wi-Fi follows the uplink's when they share a radio | F-75 |
| P-15 | The monitor is a module; every door reads only its memory; the owner lists what is read on a timer | ARCH-2, F-51 |
| P-16 | A number may have a limit, kept as data | F-78 |
| P-19 | wickd's journal lines also go to the system log | O7 |
| P-20 | wickd tells the service manager it is alive, and is started again when it stops | O32 |

**The architect's P-21 to P-31** (the second designs), with the structure builder's three,
which belong to the same rule. Five carry a question for the owner: P-23 (OW-23, OW-24), P-25
(Q1), P-28 (Q2), P-29 (OW-25), P-31 (Q3).

| # | Rule, in short | Built with |
|---|---|---|
| P-21 | State is declared as data, beside what owns it; the page, the API and the agent tool name no table | ST-1 |
| P-22 | The state doors never make the router work: the list asks the machine nothing, a machine table at most its one question, and nothing reads again by itself | ST-6, ST-7, ST-8 |
| P-23 | How a value may be shown (open, personal, secret) is a property of its column, with no default; a program's answer and a file's text are never shown as they are | ST-1 |
| P-24 | One answer per question: kept once, counted, capped, parsed at most once | ARCH-17 |
| P-25 | One program, two profiles: `small` or `roomy` in `wickd.json`; wickd never chooses from the machine while it runs | MS-1 |
| P-26 | A cap never reaches a plan; a plan is always made from a fresh look; lowering a cap removes nothing | MS-4 |
| P-27 | Every bound on kept state has a name | ARCH-19 |
| P-28 | The state tables are the memory ledger; the gate holds its sum under each profile's budget | ST-4, MS-7 |
| P-29 | The code rule is held by one test whose limits only move down | CR-1, merged. The structure builder's P-1 is this rule as built: each limit a named constant the owner may move, one at a time |
| structure P-2 | A program's file may name the checked value types `net` and `clock`, as well as core | CR-1, merged: about 20 lines name `net` today, and the architect's table said "core" only |
| structure P-3 | The list of known exceptions moves up only at a merge of code written before the gate, with the reason in that lane's record; after that, a number that grew is mended, not raised | CR-1, merged: done once, for the blocklist's `fields` |
| P-30 | The concept draws, takes and checks a job's parameters, as it does a way's | ARCH-16 |
| P-31 | The password check's cost is two named numbers, written into each hash | MS-5 |

**The other builders.** Each is already in the merged code unless its last cell says otherwise.

| From | # | Rule, in short | State |
|---|---|---|---|
| docs | P-1 | "Default" is the value in a fresh settings file; a chapter says "first start" where the first start adopts another | merged, held by the concept test |
| docs | P-2 | A number that goes stale at every merge is written once, where a gate or a test makes it | merged |
| docs | P-3 | A course test: each lesson's lab steps posted on the simulated machine | not built: K-39 |
| door | P-1 | A journal line is talk, door or change; a full journal counts talk, and keeps room for door lines and changes | merged; extends A65 and O7 |
| door | P-2 | The chain check goes on from where the last one ended, with a whole walk at least every 60 s | merged; A159 holds |
| door | P-3 | A token is checked with the slow hash once for each start of wickd, then by a keyed proof | merged |
| door | P-4 | An agent sees who is at home only when its token has the owner's word | merged; the word cannot be given yet (K-1's other half, K-58) |
| door | P-5 | One spacing for every auto check, however it is started | merged |
| door | P-6 | Addresses that never guessed wrong have a login bucket of their own; a known-good address has none | merged |
| firewall | P-1 | A parsed machine answer that many jobs keep is shared, and read once for each text | merged for the firewall's; ARCH-17 is the general shape |
| firewall | P-2 | A limit that protects everyone is counted per sender, never in one bucket for all | merged |
| firewall | P-3 | The gatekeeper differs from firewall4 here on purpose | merged; its line in `parity.md` is the lead's to add |
| flow | P-1 | A form that changes the machine answers 303 to a page that reads the state; a refusal is 409 | merged |
| flow | P-2 | A keep countdown runs only on a page asked for with GET | merged |
| health | P-1 | A day step is the p99 of the answers that came; lost tests are judged on their own, against a named limit, only while the check is up | merged; amends A152 |
| health | P-2 | Until the timeline has a lane for it, loss is told as a slowdown whose words say which | merged; K-59 gives loss its own lane |
| health | P-3 | A web check passes on a success (2xx), or on exactly the status its line names | merged |
| lifecycle | P-1 | The keeper holds the change in flight by type | not built: ARCH-3 |
| lifecycle | P-2 | One door for the machine outside a plan, with a typed reason for each place | not built: ARCH-3 |
| lifecycle | P-3 | The last undo is kept in the state folder, so its notice survives a restart | not built: the flow builder asks the same of every ending; the rest lane's typed record decides it |
| shield | P-1 | A field that is drawn with the basic ones and counts as advanced | not built: the rest of SEC-1 |
| shield | P-2 | The blocklist writes two hosts files, one for each family of address | merged |
| shield | P-3 | A pause is a rule with an end, not a timer | merged |
| shield | P-4 | An exempt device's name server must be outside the home | merged |
| shield | P-5 | A job may give wickd small commands, each run in a process of its own | merged |
| shield | P-6 | Built files carry their recipe's fingerprint in their first line | merged |
| steady | P-1 | `answer_send_seconds` is the web server's write limit | merged; amends A157 |
| steady | P-2 | A chunked request body is refused with 411 (RFC 9112, 6.3) | not built: BB-7. Browsers' forms and the agents' clients send a length; BB should try the usual agent clients before it merges |
| steady | P-3 | wickd's answer times start when it turns to a request; the wait before that is shown beside them | merged |
| wifi | P-1 | A country's radio rules are never written in wick: the radio's own list is the source | merged |
| wifi | P-2 | A country change is a change of its own | merged |
| wifi | P-3 | A secret picture goes through A151, never through the tree | merged |

### Wave 3: the standards pass (one group at a time)

Each group touches most files, so the groups run one after another, after the feature waves.
The order follows the architect's note at the end of [ARCH.md](issues/ARCH.md): memory and
speed moved up to second, and the documentation gate is split. The code rule's own test
(CR-1) did not wait for this pass: it is merged, and holds every lane from now on.

| Group | Tickets | Why here |
|---|---|---|
| standards 1: tests and lints | RS-02, RS-07, RS-08, P-L2; with RS-03's first half, broken links as errors | tests that cannot pass by accident come before anything is renamed |
| standards 2: memory and speed, the rest | RQ-L3, RQ-L6, RQ-L7, K-49, PC-2, ARCH-7 | it stands between today and the 20 MB line of the flash-ready checklist |
| standards 3: errors and journal writes | RS-05, RS-04, ARCH-11 | one helper for journal writes; `FromStr` on the 50 parsers |
| standards 4: the documentation gate | RS-03 (the missing comments) | after the tickets that sweep, or it documents code about to move |
| standards 5: readability and renames, last | RS-06, RS-09, RS-10; what is left of ARCH-15 | `settings` for `s` and split lines touch every file: nothing else may be open |

### With the owner (never without)

| What | Tickets | Waits for |
|---|---|---|
| The first apply-mode run on the board | O14, O22, O31, then O1, O28, F-22, NW3-01; RUN-4 and RUN-5 | OW-7, OW-8; the owner present |
| The recordings the designs need | F-29, F-6, F-68, F-37, F-1; and the firewall while a pause runs | OW-21 |
| wick and DD-WRT side by side | PC-5 | OW-1 |
| A Raspberry Pi trial | F-57 | a Pi; O30 |
| The first image | F-59, F-60, F-2 | O29, OW-2 |
| The budgets and the caps | F-84: MS-1, MS-4, MS-5, MS-6 | Q1 to Q9 |

**Only the board can show.** Round 4's departments said what a Mac cannot tell; the builders
added what they could not check. These go with the first run on the board:

| What | Whose number or claim it settles |
|---|---|
| Memory under the board's own allocator (musl): idle, after every page, in a soak, after 128 clients, after one login | RUN-4, RUN-5, O31, F-84, Q2, Q3; RUN's commands are at the end of [issues/RUN.md](issues/RUN.md). On the Mac the steady builder saw 7.8 MB of heap in use inside 318 MB held after a crowd left: only musl says what comes back |
| What an HTTPS handshake costs; how long one password check takes on a router's processor | O30, RUN "Could not test"; Q3 |
| How long a write to flash takes (every journal line is an append, every settings write a sync), and what it wears | RUN-1, Q4 |
| How long a program takes to answer, so what reusing an answer for 10 s saves | Q8, ARCH-17 |
| The helper's content checks against the board's real dnsmasq and hostapd; the helper running `wickd blocklist-summary` and `blocklist-build`, and its unit letting it write `/var/lib/wick-blocklist/previous` | SEC-5, SEC-6, S-1 |
| The new firewall text through `nft -c -f`: the presets and exemptions; a sender counted in a set of its own (`update @syn_senders_v4`, `ct count over`); a door for chosen senders; a pause's rule (`meta time <`) in a `type nat` chain, with `dnat ip6 to` | SEC, round 4; NET-1, NET-2, NET-11, O16, F-21, F-32 |
| How nft lists a pause's rule back, and that the drift check does not read it as drift | F-32; b1-shield |
| Two hosts files of 150,000 names, eight to a line, read by the board's dnsmasq; what dnsmasq holds for a big list | NET "Could not test"; S-1, UI-1, Q6 |
| The Wi-Fi's country from `iw reg get`, a radio set to another country, WPA3 read from `iw phy`; a join code scanned by a real phone | NET-14, F-10, NET-8, F-12: nothing of the wifi lane ran on a board |
| A link that really loses packets: the lossy judgement and each check's jitter against real answers | NET-3, NET-17: the health lane's tests feed the monitor made-up answers |
| 512 file handles at 256 connections, against the service manager's limit of 1,024 | the steady builder's P-1 |
| Every Raspberry Pi claim | F-57, NET-8, DOC-2 |

---

## Round 5's scope

Round 5 starts when the lanes that hold round 4's tickets are merged at one commit: ux, machine
and rest. It has three parts: what is merged and waits for a second look; what round 4 could
not reach; and what only the board can show, which is under "With the owner", above.

### What is in Testing, and who looks again

104 tickets are in Testing. Eleven more are merged in part and stay in Doing:
SEC-1, RQ-M3, RQ-M5, BB-L3, BB-L4, BB-L7, K-27, UI-10,
NET-17, RUN-4, RUN-5. The department that filed a ticket re-checks it by the ticket's own
"Checks when fixed". An older id goes to the department whose point of view it is. A ticket
seen mended moves to Done; one that is not goes back to Ready, with what was seen.

| Department | Its own tickets | Older ids it takes | Count | Also: a second point of view, or merged in part |
|---|---|---|---|---|
| networking | NET-1, NET-2, NET-3, NET-4, NET-7, NET-8, NET-9, NET-10, NET-11, NET-12, NET-13, NET-14 | F-10, F-21, F-31, K-5, K-6, O16, S-2 | 19 | the rules of F-32's pause; the channels W-1 draws. In part: NET-17, for its jitter |
| security | SEC-2, SEC-4, SEC-5, SEC-6, SEC-7, SEC-8 | K-1, K-2 | 8 | the token's proof (BB-H1); a full journal still writing wrong passwords (BB-M5); the login buckets (BB-2); where a login goes back to (UI-11); the join code staying in the owner's page (F-12); what F-31 fetches (K-51). In part: SEC-1 |
| black box | BB-1, BB-2, BB-3, BB-4, BB-5, BB-6, BB-8, BB-9, BB-10, BB-11, BB-12 | BB-H1, BB-L2, BB-L5, BB-L9, BB-L10, BB-M1, BB-M3, BB-M4, BB-M5 | 20 | from outside: a look-only token gets no device list (K-1); RUN-3 with its own BB-1. In part: BB-L3, BB-L4, BB-L7, K-27 |
| stability and speed | RUN-1, RUN-2, RUN-3, RUN-6, RUN-8, RUN-9, RUN-10, RUN-11 | RQ-H2, RQ-H3, RQ-H4, RQ-L2, RQ-L4, RQ-L5, RQ-M1, RQ-M2, RQ-M4, S-1 | 18 | memory after an agent's call (BB-H1). In part: RUN-4 and RUN-5 on the Mac again; the board decides |
| documents | DOC-1, DOC-2, DOC-3, DOC-4, DOC-5, DOC-6, DOC-7, DOC-8, DOC-10, DOC-11, DOC-12, DOC-13, DOC-14, DOC-15, DOC-17, DOC-18, DOC-19 | DOC-21, K-7, K-8, K-9, K-10, LN-1, P-L1 | 24 | a chapter heading with default, unit and range for each new option (F-10, F-12, F-21, F-31, F-32, the lossy limit, a web check's `expect`) |
| use | UI-1, UI-2, UI-5, UI-6, UI-9, UI-11, UI-12, UI-13, UI-19 | F-12, F-32 | 11 | the new options as tasks (F-10, F-21, F-31); what the radio can do, on the page (K-6). In part: UI-10 |
| the look (the critic) | none: its lane is still running | W-1 | 1 | the new cards: the join code, the pause, the channel map (K-54) |
| code structure (the architect) | ARCH-14 | CR-1, CR-2 | 3 | the nine numbers, measured again by its own script. In part: the merged halves of RQ-M3 and RQ-M5; RQ-H3 and RQ-H4 against ARCH-17, which says what is left of both |

Round 5 also meets code no department has read: the two wickd commands that build the block
lists in a process of their own, run through the root helper (`jobs/blocklist/build.rs`); a
token known by a keyed proof after its first check; the journal's three kinds of line; the
change's own page, `/plans/<plan>`; the Wi-Fi's country and the join code; loss judged apart
from slowness; and the structure test itself (`server/src/structure.rs`).

### What round 4 could not reach

Testing still owed stays in this table. What was work became a ticket.

| Department | Not covered yet | Became a ticket |
|---|---|---|
| networking | Twelve jobs not swept: load balancing, road map, hosting, usage, devices, diagnostics, schedules, backup, software, admin access, system, This board. Traffic shaping, which could not be tested because the lab has no answer for `modinfo`. What dnsmasq answers for HTTPS (type 65) questions about a blocked name. DHCP after the uplink's network changes | LN-6 (the lab's missing answers), in the machine lane |
| security | Logging in, TLS and the login limiter were not read again; the limiter changed in wave 1 (BB-2), so it must be read now. The release build. Whether a bug in the auto check stops it for good | K-38 (the auto check's turn is given back) |
| black box | BB-1 at the default 256 connections from 32 real addresses. The 12-hour session limit, never waited out. A chunked request from each usual agent client, before BB-7's refusal merges | |
| stability and speed | The monitor's history reaching its memory limit over hours. TLS under load. A real `systemctl stop`. How long a slow `iw` holds the monitor (K-41) | K-40 (no soak and no never-reading-client test in the gate) |
| documents | The prose of 23 chapters, not read line by line | DOC-21 (in Testing), K-39 (no test keeps numbers in prose, or the course's lab steps, true) |
| use | Typing the password again before a high-impact Apply. A real screen reader. The whole guest network walk | F-86 (a first-start path), tied to UI-3's guided path |
| the look | Browsers other than Chromium. A real phone. Glass with no GPU compositor. Live graphs with traffic. The apply-mode banners | K-22 |
| code structure | Which locks may be held together. The structure of the tests (28,481 lines) beyond repeated blocks. The scripts, and the pages' own JavaScript and stylesheet. Anything on the real board | K-57 (the order of the locks); F-85's stories for the rest |
| features | The catalogue's names for Pi-hole, AdGuard Home, UniFi and pfSense were written from memory, and no user has read it. Whether devices on a second network show on the Devices page | |

---

## Round metrics

The owner: *"If a round of testing is done, tell me the metrics."* The lead adds a row to each
table after every round. The ticket and feature tables are printed by
`python3 -I scripts/board-count.py`.

**Round 4's testing is complete.** Eight departments filed 132 tickets, seven of them with the
architect's second designs: none Critical, 18 High, 52 Medium, 62 Low.

**Ten lanes are merged**: eight of wave 1's nine, and two of wave 1b's four. Three tickets are
Done, 104 are in Testing for round 5's second look, eleven more are merged in part, and five
lanes are building. Seven Highs are open: UX-1 to UX-6, in the ux lane, and UI-3, which waits
for the recipes and for the owner (OW-19).

### Scores by area

The owner's line is **9.5** in every area. Rounds go on until no cell is under it.

| Round | Networking | Security | Black box | Stability and speed | Documents | Use | The look | Code structure | Features |
|---|---|---|---|---|---|---|---|---|---|
| Round 4 | 6.5 | 8.4 | 7.0 | 6.0 | 6.5 | 6.5 | 5.5 | 7.0 | 6.0 |
| Round 5 | | | | | | | | | |

No area is at the line. Each department's parts, the shortest list of tickets that reaches
9.5, and where that list stands now. A ticket "in Testing" is merged and not yet seen mended
by its department, so no score has moved: round 5 scores again.

| Area | Score | Its parts | The shortest list to 9.5 | Where that list stands at `c81df48` |
|---|---|---|---|---|
| Security | 8.4 |  | SEC-1 to SEC-7; BB-M5 with SEC-8 | in Testing: SEC-2, SEC-4, SEC-5, SEC-6, SEC-7, BB-M5, SEC-8; running: SEC-1, SEC-3. SEC-1 is merged in part. |
| Black box | 7.0 |  | BB-1; BB-2; BB-3 with SEC-8; UI-2 with BB-10; BB-M1; BB-M4 | in Testing: BB-1, BB-2, BB-3, SEC-8, UI-2, BB-10, BB-M1, BB-M4. |
| Networking | 6.5 |  | NET-1, NET-14, NW3-01, NET-2 to NET-8, S-2 | in Testing: NET-1, NET-14, NET-2, NET-3, NET-4, NET-7, NET-8, S-2; running: NET-5, NET-6; waiting: NW3-01. |
| Documents | 6.5 | manual chapters 6.5; the course 6.5; the engineer's manual 7.5; top-level pages 7.5 | DOC-1 to DOC-10 | done: DOC-9; in Testing: DOC-1, DOC-2, DOC-3, DOC-4, DOC-5, DOC-6, DOC-7, DOC-8, DOC-10. |
| Use | 6.5 | task flow 6.0; accessibility 8.0; DD-WRT and LuCI support 7.0 | UI-1 to UI-10 | in Testing: UI-1, UI-2, UI-5, UI-6, UI-9; running: UI-4, UI-7, UI-8, UI-10; waiting: UI-3. |
| Stability and speed | 6.0 | answering under load 6.0; memory 6.0; start and stop 9.0 | RUN-1, RUN-2, RUN-3, RUN-6; RUN-4 measured on the board; O32 | in Testing: RUN-1, RUN-2, RUN-3, RUN-6; running: RUN-4; waiting: O32. RUN-4 is merged in part and waits for the board. |
| The look | 5.5 | the system 5.5, held down by the pages; a phone 4.5 | not named by the critic yet; its six Highs are UX-1 to UX-6 | running: UX-1, UX-2, UX-3, UX-4, UX-5, UX-6. |
| Code structure | 7.0 | the jobs 9.0; the words 8.5; the programs' files 8.5; shared modules and the machine 7.0; the server 6.0 | twelve tickets and a gate (the architect's second record, 3.6): RQ-H4 and RQ-H3 in the shape of ARCH-17; ARCH-13 with ARCH-9; ARCH-3, which closes RQ-M3; ARCH-1, ARCH-4, ARCH-2; ARCH-5 and ARCH-6; RQ-M5; and CR-1, so that none of it grows back | in Testing: RQ-H4, RQ-H3, CR-1; running: RQ-M3, RQ-M5; ready: ARCH-17, ARCH-13, ARCH-9, ARCH-1; waiting: ARCH-3, ARCH-4, ARCH-2, ARCH-5, ARCH-6. RQ-H3 and RQ-H4 are merged in the builders' own shapes: ARCH-17 says what is left. RQ-M3 and RQ-M5 are merged in part. The gate is merged. |
| Features | 6.0 | of 60 features nearly everyone expects, 39 were built, 12 partly, 7 missing | F-32, UI-1, S-2, F-10 with NET-14, UI-8, DOC-1 with DOC-21; then F-55, F-35, NW3-01, F-7 with UI-3 and F-86, F-14, F-46, F-56, F-84; behind the owner or a board: F-11, F-57, F-58, F-59. That closes what nearly everyone expects; 9.5 also needs the common power user's rows of the five named areas (wave 2) | in Testing: F-32, UI-1, S-2, F-10, NET-14, DOC-1, DOC-21; running: UI-8, F-55, F-35; ready: F-14; waiting: NW3-01, F-7, UI-3, F-86, F-46, F-56, F-84, F-11, F-57, F-58, F-59. At `c81df48` the count is 44 built, 8 partly, 6 missing, by the builders' tests; round 5 confirms. |

The features score is the planner's own count, by the same scale: a missing or partly feature
that nearly everyone expects counts as a High.

### Tickets

"Filed" counts what a round's departments filed. "Real" is what the lead and the builders
agreed is a true finding. "Still open" is Owner, Backlog, Ready and Doing together.

| Round | Commit | Filed | Real | Fixed | Still open | Critical open | High open | Medium open | Low open | Open with a tier | Owner questions |
|---|---|---|---|---|---|---|---|---|---|---|---|
| Baseline (planner) | `2ee50c7` | none yet | | 14 closed since round 3 judged | 186 | 0 | 5 | 17 | 63 | 79 (T1 12, T2 41, T3 26) | 22 |
| Round 4 | `8437f28` | 125, by eight departments | 125 placed; none turned down | 3 (DOC-9, DOC-16, DOC-20); 3 more are in Testing (RQ-H2, RQ-M4, RQ-L5) | 343 | 0 | 22 | 69 | 122 | 98 (T1 14, T2 50, T3 34) | 32 |
| Wave 1, five lanes merged | `705b380` | | | 3 Done; 56 in Testing until round 5 looks again (53 from the docs, firewall, lifecycle, shield and wifi lanes) | 290 | 0 | 14 | 53 | 98 | 93 (T1 12, T2 47, T3 34) | 32 |
| Ten lanes merged (wave 1's eight, wave 1b's two) | `c81df48` | 7 more, with the architect's second designs (ARCH-13 to ARCH-19): 132 in the round | 132 placed; none turned down. Beside them: 22 from the builders' records and the architect's second one (K-41 to K-62), and 17 stories of the second designs | 3 Done; 104 in Testing; 11 more merged in part | 299 | 0 | 7 | 44 | 97 | 108 (T1 18, T2 46, T3 44) | 43 |

"Still open" rose in round 4 because the round filed 125 tickets, the architect's designs and
the departments' gaps added seventeen feature tickets, and the owner's bar added three epics.

At `c81df48` it is 299, where the round ended at 343. The ten merged lanes took 101 tickets to
Testing. The second designs added 24 rows (seven `ARCH` tickets and 17 stories; three of the
24 are merged already), the builders' records and the architect's notes 22, and the Owner
list 11: the study's nine choices are rows of their own now, and three questions are new.

Seven Highs are open at `c81df48`: UX-1 to UX-6 (ux), and UI-3, which waits for the recipes (F-7)
and the owner's OW-19.

After five lanes merged, 14 Highs are open: UX-1 to UX-6 (ux), BB-1 with RUN-3 (steady), RUN-1, RUN-2
and BB-H1 (door), UI-2 (flow), S-1 (shield, second pass), and UI-3, which waits for the recipes.
Before those merges: the 22 open Highs: 21 are in the nine running lanes (NET-1, UI-1, S-1, RQ-H4, DOC-1, RQ-H3,
NET-14, DOC-2, DOC-3, UX-1 to UX-6, BB-1, RUN-3, RUN-1, RUN-2, BB-H1, UI-2). One waits for the
recipes (UI-3).

### Tickets by column

| Column | Critical | High | Medium | Low | T1 | T2 | T3 | No level | All |
|---|---|---|---|---|---|---|---|---|---|
| Owner | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 43 | 43 |
| Doing | 0 | 6 | 26 | 21 | 2 | 1 | 1 | 0 | 57 |
| Testing | 0 | 16 | 29 | 51 | 2 | 4 | 2 | 0 | 104 |
| Ready | 0 | 0 | 8 | 43 | 1 | 4 | 5 | 0 | 61 |
| Backlog | 0 | 1 | 10 | 33 | 15 | 41 | 38 | 0 | 138 |
| Done | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 20 | 20 |
| Won't do | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 3 | 3 |
| **Open** (Owner, Backlog, Ready, Doing) | 0 | 7 | 44 | 97 | 18 | 46 | 44 | 43 | 299 |

As counted at `c81df48`, after ten lanes merged. At `705b380`, with five merged, Doing held 85 and
Testing 56. At the planner's count for the round's end (`8437f28`) Doing held 138 and
Testing 3.

### Open tickets by where they came from

| From | Critical | High | Medium | Low | T1 | T2 | T3 | No level | All |
|---|---|---|---|---|---|---|---|---|---|
| `F` | 0 | 0 | 0 | 0 | 11 | 42 | 27 | 0 | 80 |
| `K` | 0 | 0 | 3 | 46 | 0 | 1 | 2 | 0 | 52 |
| `UX` | 0 | 6 | 13 | 6 | 0 | 0 | 0 | 0 | 25 |
| `OW` | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 23 | 23 |
| `architecture's open rows (O)` | 0 | 0 | 1 | 2 | 0 | 2 | 4 | 11 | 20 |
| `ARCH` | 0 | 0 | 8 | 10 | 0 | 0 | 0 | 0 | 18 |
| `UI` | 0 | 1 | 4 | 6 | 0 | 0 | 0 | 0 | 11 |
| `RS` | 0 | 0 | 3 | 6 | 0 | 0 | 0 | 0 | 9 |
| `ST` | 0 | 0 | 0 | 0 | 0 | 0 | 9 | 0 | 9 |
| `the space study's choices (Q)` | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 9 | 9 |
| `research black box (BB-H1, BB-M1…)` | 0 | 0 | 1 | 6 | 0 | 0 | 0 | 0 | 7 |
| `MS` | 0 | 0 | 0 | 0 | 6 | 0 | 0 | 0 | 6 |
| `RQ` | 0 | 0 | 2 | 4 | 0 | 0 | 0 | 0 | 6 |
| `NET` | 0 | 0 | 5 | 0 | 0 | 0 | 0 | 0 | 5 |
| `LN` | 0 | 0 | 0 | 4 | 0 | 0 | 0 | 0 | 4 |
| `PC` | 0 | 0 | 1 | 0 | 0 | 1 | 1 | 0 | 3 |
| `RUN` | 0 | 0 | 2 | 1 | 0 | 0 | 0 | 0 | 3 |
| `W` | 0 | 0 | 0 | 2 | 0 | 0 | 1 | 0 | 3 |
| `SEC` | 0 | 0 | 1 | 1 | 0 | 0 | 0 | 0 | 2 |
| `networking judges (NW)` | 0 | 0 | 0 | 1 | 1 | 0 | 0 | 0 | 2 |
| `BB` | 0 | 0 | 0 | 1 | 0 | 0 | 0 | 0 | 1 |
| `P-E, P-L` | 0 | 0 | 0 | 1 | 0 | 0 | 0 | 0 | 1 |

### By department

| Round | NET | SEC | BB | RUN | DOC | UI | UX | ARCH | Total filed | Real | Fixed in the round |
|---|---|---|---|---|---|---|---|---|---|---|---|
| Round 4 | 17 | 8 | 12 | 11 | 20 | 20 | 25 | 19 (7 with the second designs) | 132 | 132 placed; none turned down | 3 Done; 64 of the 132 in Testing at `c81df48` |

Where round 4's tickets are now, and how severe they were filed:

| Department | Filed | Critical | High | Medium | Low | Done | Testing | Doing | Ready | Backlog | Won't do |
|---|---|---|---|---|---|---|---|---|---|---|---|
| ARCH | 19 | 0 | 0 | 8 | 11 | 0 | 1 | 0 | 9 | 9 | 0 |
| BB | 12 | 0 | 1 | 2 | 9 | 0 | 11 | 0 | 1 | 0 | 0 |
| DOC | 20 | 0 | 3 | 7 | 10 | 3 | 17 | 0 | 0 | 0 | 0 |
| NET | 17 | 0 | 2 | 10 | 5 | 0 | 12 | 3 | 1 | 1 | 0 |
| RUN | 11 | 0 | 3 | 3 | 5 | 0 | 8 | 3 | 0 | 0 | 0 |
| SEC | 8 | 0 | 0 | 2 | 6 | 0 | 6 | 2 | 0 | 0 | 0 |
| UI | 20 | 0 | 3 | 7 | 10 | 0 | 9 | 7 | 2 | 2 | 0 |
| UX | 25 | 0 | 6 | 13 | 6 | 0 | 0 | 25 | 0 | 0 | 0 |
| **All** | 132 | 0 | 18 | 52 | 62 | 3 | 64 | 40 | 13 | 12 | 0 |

### The program

| Round | Commit | Tests | Board binary (of 12,000,000 bytes) | Idle memory | Jobs | Ways | Numbers measured |
|---|---|---|---|---|---|---|---|
| Baseline | `2ee50c7` | 1,771 (core 116, router 1,368, concepts 5, server 282) | 7,738,472 (64 %) | 5.5 to 6.6 MB on the board (round 2, an older build); 12.6 to 18.5 MB on the Mac | 29 | 41 | 162 |
| Round 4 | `8437f28` (the last code merge is the web lane, `ee61a38`) | 1,788 | 7,821,304 (65 %) | on the Mac, by RUN: 14.2 MB after start, 21.3 MB after every page (budget 20 MB), 37.0 MB in a soak; not measured on the board | 29 | 41 | 162 on the job pages, and wickd's own at `/api/wickd` |
| Wave 1, five lanes merged | `705b380` | 1,842 (core 116, router 1,403, concepts 11, server 312) | 7,957,832 (66 %) | not measured again as a whole; the firewall builder measured the heap after every page at 2.28 MB, from 7.18 (RQ-H3) | 29 | 41 | not counted again |
| Wave 1, eight lanes merged | `61805ed` | 1,877 | 8,052,728 (67 %) | on the Mac, by the steady builder: 9.8 to 10.0 MB after start, 14.4 to 14.7 MB after every page (20.1 to 20.4 before), 1.4 MB of heap in use after a soak. With block lists chosen, about 1.6 MB more whatever they hold (the shield builder; 14.9 MB before for one list). Not measured on the board | 29 | 41 | not counted again |
| Wave 1b, health and structure merged | `eb716bf` (the gate for `c81df48` was running; the structure lane's own gate on the same code: 1,910 tests, 8,102,376 bytes) | 1,891 | 8,101,352 (68 %) | not measured again: the health lane keeps no new history, and the structure test is not in the program | 29 | 41 | not counted again; wickd's own gained the wait before a request and answers not taken; each check gained its jitter and its tests lost lately |

### The code rule's nine numbers

"No spaghetti" as numbers, since `c81df48` held by a test in the gate
(`server/src/structure.rs`). The limits are the architect's proposal and the owner's to move
(OW-25). A number over its limit is a row in the test's list of known exceptions, each with a
ticket; the list may only shrink. From [b2-structure](../judging/b2-structure.md).

| # | Number | Limit | At `c16fc7f` (the architect's count) | At `c81df48` (the gate) | The ticket |
|---|---|---|---|---|---|
| 1 | functions over 100 lines | 100 | 11 (the longest 205) | 14 | ARCH-15 |
| 2 | files over 1,500 lines outside their tests | 1,500 | 4 (the largest 1,728) | 4 (the largest 2,055) | ARCH-15; ARCH-10 |
| 3 | functions nested deeper than 6 levels | 6 | 9 (the deepest 8) | 9 | ARCH-15; K-41 for the deepest |
| 4 | modules in a circle: core, the router package, the server | 0 | 6, 3, 26 | 0, 0, 26 | ARCH-14 (merged); ARCH-13 |
| 5 | functions in a job that do two steps | 0 | 1 | 1 | ARCH-15 (`account_page`) |
| 6 | lines in a block of 8 or more written twice; the longest block | 500; 20 | 478; 17 | **500**; 17 | ARCH-18 |
| 7 | ways out of the trait's order | 0 | 11 | 11 (13 methods to move) | ARCH-18 |
| 8 | lines that cross a layer | 0 | 29 | 31, in 20 rows | ARCH-9 for the server's 11 lines; ARCH-2; ARCH-4; pinned: O26 and one constant; allowed by A91: 4. Three rows had no ticket: K-55 and K-60 are theirs now |
| 9 | commands run outside the applier; functions that drive two or more of look, propose, apply, keep, undo | 0; one verb a function | 5; 6 | 5; 6 | ARCH-3 (with the rest of RQ-M3) |

The test lists 71 known exceptions. Sizes grew between the two counts because wave 1's merges
came before the gate did. Number 6 stands exactly at its limit: one more copy of 8 lines
anywhere fails the gate, until ARCH-18 mends its four pairs (about 380 then).

### Features ([features.md](features.md))

| Round | Commit | Built | Partly | Missing | Not planned | Out of reach | All | Built or partly, of what is not decided against |
|---|---|---|---|---|---|---|---|---|
| Baseline | `2ee50c7` | 166 | 33 | 77 | 43 | 2 | 321 | 66 % (partly counts half; 182.5 of 276) |
| Round 4 | `8437f28` | 155 | 49 | 90 | 41 | 2 | 337 | 61 % (179.5 of 294) |
| Ten lanes merged | `c81df48` | 174 | 36 | 84 | 41 | 2 | 337 | 65 % (192 of 294) |

"Built" fell by eleven: the departments showed eleven built features to be only partly there.
The web merge finished two more, and RUN then showed those two to be partly there as well.
Sixteen features were added: twelve from the architect's designs and the departments' gaps,
four from the owner's bar and round 4's "not covered" lists. [features.md](features.md) names
each row.

The ten merged lanes moved nineteen features to built, fourteen that were partly there and
five that were missing: the Wi-Fi's country and its channels, the channel map, a join code, a
door for chosen senders, a cap on one device's connections, lists by address, pausing the ad
block, big lists, exemptions that work and come back at boot, a lossy link told, a web check
that a sign-in page cannot fool, the chapters, the course, pages that keep answering. One
more went from missing to partly: each check's jitter. Each reads "in Testing" in the
catalogue until round 5 has looked. Every reference in the catalogue was checked again
against the pages a build of `eb716bf` draws; the structure lane's merge changes no page.

| Named area | built | partly | missing | not planned | out of reach | All |
|---|---|---|---|---|---|---|
| Sub networks | 12 | 8 | 7 | 1 | 0 | 28 |
| Tailscale | 7 | 3 | 10 | 2 | 0 | 22 |
| Ad block | 16 | 0 | 4 | 1 | 0 | 21 |
| Relays (every kind) | 5 | 1 | 11 | 6 | 0 | 23 |
| Monitoring and observability | 24 | 3 | 17 | 2 | 0 | 46 |
