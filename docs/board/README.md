# The board

Every known piece of open work on wick-router, in one place. First filled by the planner on
2026-12-01 at `dev/firmware` `2ee50c7`. Brought up to date at `8437f28`, after all eight
departments of round 4 filed and scored, the architect's first designs were merged and the
owner set the bar; and again at `2fe3ce8`, after seventeen lanes of fixes merged (wave 1's nine,
wave 1b's four, install, the first half of pages, links and joins), the architect's second
designs came in, the owner put storage and hosting in scope, and the first five departments
of round 5 filed. The lead keeps it between those. What users expect, and where each feature
stands, is in [features.md](features.md). To count the board again after a merge:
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
| `OW-` | a question for the owner that had no id | planner. OW-22, the space study as one item, is Q1 to Q9 now; OW-23 to OW-25 came with the second designs; OW-26 is the hosting study's choices |
| `K-` | known from a member's, a department's or a builder's record, with no id of its own | planner. K-29 is O31 and O32 now; K-32 is DOC-21; K-41 to K-75 are what the builders of wave 1 and its later parts asked of others, saw on the way or proposed as work, with three the architect saw; K-51 is SEC-15 now |
| `SEC-9` on, `NET-18` on | round 5's tickets: a department goes on with its own numbers, in `issues/<department>-r5.md` | the department; the planner gives each a row |
| `F-` | a feature users expect: [features.md](features.md) | planner; F-67 to F-82 came with the architect's designs and the departments' gaps; F-83 to F-85 are the owner's three epics; F-86 is the first-start path; F-87 is the uninstall the install builder proposed; F-88 to F-92 are the owner's storage and hosting epics (decision A164); F-93 is one more provider of a public name |
| `ST-`, `MS-`, `CR-` | the stories of the architect's second designs ([swarm-architect-2](../judging/swarm-architect-2.md) 1.7, 2.9, 3.7) | each sits under its epic and has its tier: ST under F-83 (the state view), MS under F-84 (the two memory scenarios), CR under F-85 (the code rule). Where a story is an `ARCH` ticket, the `ARCH` row carries it: MS-2 is ARCH-16, MS-3 ARCH-19, CR-3 ARCH-18, CR-4 ARCH-13, CR-5 ARCH-14, CR-6 ARCH-15 |
| `Q` + number | the nine choices of [the space study](../research/space.md) | the page the owner has; in the Owner list |

The stories of the architect's first designs (N1…, T1…, R1…, M0…) are named in the last cell
of the ticket that carries each. Its proposed decisions P-1 to P-31, and the builders' own, are
in "Lanes and order".

---

## Owner

One list, ordered by how much work waits on each answer. The groups follow the order the work
comes in: the nine choices of [the space study](../research/space.md), which is the page the
owner has now; the picks wave 2 needs; what the second designs ask; the hosting study's
choices, once it is written; then the older questions.
Inside a group, the answer that frees the most comes first. "Waits" counts the tickets that
cannot start, or cannot finish, without the answer. The first choice is the advice, where
there is one. Nothing that waits on a question moves until the owner answers.

**What blocks work today.** Four of the study's nine choices block the memory scenarios
(F-84): **Q1, Q3, Q5 and the second half of Q7**. The other five block nothing: the study's
first option is built as a named default, and the owner curates the number when ready.
**OW-19** holds the one High that has no lane (UI-3). **OW-15** and **O25** hold 21 of
wave 2's tickets between them. **OW-7** holds the first run of `wickd install` and every
number only the board can show. **OW-26** holds storage and hosting, five epics: its
study is merged with fifteen choices (H1 to H15), and nothing of it is built before the owner
answers.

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
| OW-26 | hosting | The hosting study's choices: what the router may hold and host for the home (storage, the owner's own services, add-ons that wick itself supports, servers that already run at home), and how each is kept apart from the router's own work and reached over the owner's own tailnet or mesh | the study is merged (`88cfc0a`): fifteen choices, H1 to H15, each with what it costs and buys, in `docs/research/hosting.md`, "Choices for the owner". They become rows of their own, as the space study's did, in the planner's next pass | 5 | the five epics F-88 to F-92, with F-63 and F-64 and the storage and hosting rows of [features](features.md) 13. Nothing of it is built before the answers. The design is `docs/judging/swarm-architect-3.md`: it proposes seven tickets (ARCH-20 to ARCH-26) and stories under the epics, which get rows in the planner's next pass | the owner, 2026-12-01, twice; decision A164 |
| OW-7 | older | May wick's five service units be enabled on the board (first guard, helper, the two boot stages, wickd)? | (a) yes, the owner present: `nft -c -f` of both guard files first, observe mode first; (b) not yet: keep running it by hand, read-only | 10 | the first run of `wickd install` on a Linux machine (F-55 is merged and has never run on one: it is the command that enables these units); O14, O22, O31; then O1, O28, F-22, NW3-01; RUN-4 and RUN-5, which only the board's own allocator settles; and every row of "Only the board can show" | [round2-board](../judging/round2-board.md) "Not tried"; architecture O22 |
| OW-8 | older | May the board be cleaned before that run, and of what? The repository knows only what was recorded: three container bridges, two unused hotspot profiles, throwaway folders of the read-only runs | (a) leave everything; (b) only what wick's own runs left; (c) the unused profiles and container networks too | 1 | O14 | the lead's brief; [parity](../parity.md) part 0 |
| OW-13 | older | Which earlier "not planned" decisions do the words "every possible feature" open again? The architect's designs open three (the finder, the address relay, the numbers door, with SNMP last), and the owner's words on storage and hosting open five more (A164: a drive shared at home, media, a web server, apps and containers, a service shown to the tailnet). Still closed: lights and the reset button; upgrade by image; Wi-Fi bridge links and mesh | open or keep closed, one by one | 4 | F-60, F-59, F-40, F-41 | features † rows |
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

No branch is named now: the joins lane merged at `2fe3ce8`, and the nine lanes that start
next have their tickets in Ready until the lead names each branch. "Lanes and order" says
who owns which file.

**Merged in part.** These stay here so the open half is not lost; each cell says which
lane takes the rest, or what it waits for.

| id | Title | Severity or tier | Size | Lane | Waits for | Source |
|---|---|---|---|---|---|---|
| UX-1 | A job page is one column of 14 equal boxes, 16 to 70 phone screens long; the form sits ten screens down | High | L | ux (in part, merged `16ff8a0`); the rest: ux, second round | the rest: on a phone the gatekeeper is still 9 screens long; at a desk the Wi-Fi and gatekeeper pages are over 4 screens, and only health checks has its form within 900 px; the two columns from 1100 px are not built. The critic judges what is left in round 5 | UX; pages are four to eight times shorter now: the state and the form come first, and every reference part is a shut fold |
| RQ-M3 | Keep and undo hold by convention, not by types | Medium | M | lifecycle (in part, merged `daa6919`); the rest: lifecycle, second round | the rest, with ARCH-3: the keeper holds the change by type (the builder's P-1), and one door for the five places that still change the machine outside a plan (its P-2): `boot.rs:225`, `health.rs:103`, `listen.rs:79`, `new_end.rs:148`, `schedule.rs:321` | research-quality; ARCH-3 is the deepening that closes it; the five places are the structure test's number 9 |
| BB-L3 | The agent's schema promises more than is checked | Low | M | door (in part, merged `c6490d8`); the rest: a design first | the rest: `outputSchema` for the seven tools that return structured content, with a contract test for each, so it needs a design of its own (the architect); then door, second round | research-blackbox L3; BB saw its merged part in round 5; `outputSchema` is on its list to 9.5 |
| NET-17 | No latency-under-load or jitter measurement to go with the shaper | Medium | M | health (in part, merged `eb716bf`); the rest: monitor | the rest: delay while the line is busy, with F-81, after ARCH-2. The health builder's design note says how: the uplink's bytes beside each answer, a busy mark, busy against idle, and a test that fills the line only as a button | NET; same root as F-81; each check's jitter is merged; its jitter was seen mended by NET in round 5 |
| UX-20 | Colour means two things in one card | Low | S | ux (in part, merged `16ff8a0`); the rest: steady, second round | the rest: each drop's row starts with its lane's colour, and its badge says the lane's word (`monitor.rs:119-126`, `jobs/health_checks/drops.rs:342`; b1-ux needs 2) | UX |
| UX-23 | Number tiles: 105 to 274 px tall in one grid; a sentence where a number goes | Low | S | ux (in part, merged `16ff8a0`); the rest: pages, second half | the rest: a tile's name in two lines needs one assertion changed in `server/src/concepts.rs:364` (b1-ux needs 4); a few tiles hold a sentence, which is the jobs' own words (K-74) | UX |
| UX-24 | Pages with no frame put the title inside a card and stretch their button | Low | S | ux (in part, merged `16ff8a0`); the rest: steady, second round | the rest: the backup upload and the DD-WRT import still put their title in a card (`backups.rs:184`, `dropin.rs:219`; b1-ux needs 5) | UX; K-17 is the live graphs' missing top bar |
| RUN-4 | Idle memory after every page in three layouts is 21.3 MB (budget 20 MB; the README says 14.9 MB) | Medium | M | steady (its layer's part merged `61805ed`) | the board: 14.4 to 14.7 MB after every page on the Mac now (20.1 to 20.4 before); musl decides | RUN; O31; the budgets are the owner's choice Q2 |
| RUN-5 | Soak memory 37.0 MB against the builder's 25.8 MB | Medium | S | steady (its layer's part merged `61805ed`) | the board: 1.4 MB in use after a 3-minute soak on the Mac (5.3 before); musl decides | RUN; O31 |

## Testing

Merged on `dev/firmware` with the gate green, and not yet seen mended by a department.
Round 5 is running on `16ff8a0`: as each department files, what it saw fixed moves to Done
and what it did not goes back to Ready. "Round 5's scope" says who looks at what. Nine more
tickets are merged in part and stay in Doing for the rest: UX-1, UX-20, UX-23, UX-24, RQ-M3,
BB-L3, NET-17, RUN-4 and RUN-5.

Eleven rows merged after `16ff8a0`, so round 5 does not cover them, and their "Waits for"
cell says so: the joins lane's seven, one mended on the way (K-25), and three documents
tickets of round 5 that the lead mended the same day (DOC-27 to DOC-29).

RQ-H2, RQ-M4 and RQ-L5 are the web lane's: RUN measured them in round 4 (the page that waited
154 ms behind another now answers in half a millisecond; 6.6 million answers came back with
none broken), and they wait for the lead's word. RUN-2, the busy case RQ-H2's mend did not
cover, is merged now too.

| id | Title | Severity or tier | Size | Lane | Waits for | Source |
|---|---|---|---|---|---|---|
| RQ-H2 | Slow work under the lifecycle's lock: one page slows every other | High | M | web (merged `ee61a38`) | the lead's word | research-quality; RUN's "Builder's number / my number" |
| RQ-M4 | Journal lines written on the one async worker | Medium | S | web (merged `ee61a38`) | the lead's word | research-quality |
| RQ-L5 | The pool of threads for slow work has no bound | Low | S | web (merged `ee61a38`) | the lead's word | research-quality |
| RQ-H3 | Parsed firewall rulesets are copied whole and kept by many jobs (4.5 MB of a 6.3 MB heap) | High | M | firewall (firewall, merged `9989354`) | round 5's re-check | research-quality; P-E1 |
| RQ-M1 | The same text is parsed again and again in one look | Medium | M | firewall (firewall, merged `9989354`) | round 5's re-check | research-quality |
| O16 | No limit on how many connections one home device may open to the router | Medium | S | firewall (firewall, merged `9989354`) | round 5's re-check | architecture O16 |
| RQ-H4 | Look answers and plans are kept and copied without a bound | High | L | lifecycle (lifecycle, merged `daa6919`) | round 5's re-check | research-quality; P-E2 |
| RQ-M2 | A look started before an apply can be handed back after it | Medium | S | lifecycle (lifecycle, merged `daa6919`) | round 5's re-check | research-quality |
| RQ-L2 | All 29 jobs are built to find one | Low | S | lifecycle (lifecycle, merged `daa6919`) | round 5's re-check | research-quality; P-E3 |
| S-1 | Block lists by reference: no list text in wickd's memory, a look or a plan | High | L | shield (second pass, merged `8e71689`) | round 5's re-check | swarm-shield 5 and 6; RQ-H4. Measured by the builder: about 1.6 MB more whatever the lists hold, where one list (StevenBlack) cost 14.9 MB |
| K-6 | The Wi-Fi page shows what the board's radio can do, and plans refuse what it cannot | Low | M | wifi (wifi, merged `705b380`) | round 5's re-check | swarm-board "Not done" |
| W-1 | The channel map on the Wireless network page | T2 | S | wifi (wifi, merged `705b380`) | round 5's re-check | swarm-wifi W-1; A151 |
| P-L1 | The Guide links to the course | Low | S | flow (flow, merged `cb51a6b`) | round 5's re-check | swarm-learn P-L1 |
| RUN-1 | The journal grows without end while plans are made: 6.67 MB against a 1 MB limit after 20 minutes | High | M | door (door, merged `c6490d8`) | round 5's re-check | RUN; the same family as BB-M5 and RQ-L4; its last line, a proposal written as talk, merged with the rest lane (`521ce78`) |
| RQ-L4 | With the journal full, proposal lines are still written past its limit | Low | S | door (door, merged `c6490d8`) | round 5's re-check | research-quality; same root as BB-M5; the same family as RUN-1 |
| RUN-2 | Any new journal line makes the next System page re-check the whole chain; the soak slows minute by minute | High | M | door (door, merged `c6490d8`) | round 5's re-check | RUN; it touches decision A159 (the kept check); the busy case of BB-H1's System page part; the check is in `pages.rs`, the flow lane's file |
| RUN-3 | Clients that never read hold connections with no time limit: 256 of them stop wickd answering anyone and take memory to 274 MB | High | M | steady (steady, merged `61805ed`) | round 5's re-check | RUN; same root as BB-1 |
| RUN-6 | wickd's own answer times miss the wait before a request is read | Medium | S | steady (steady, merged `61805ed`) | round 5's re-check | RUN; an answer under 1 ms reads in microseconds since the joins lane merged (K-63) |
| RUN-8 | `gzip;q=0.0` still gets gzip; `GZIP` and weak ETags are not recognised | Low | S | steady (steady, merged `61805ed`) | round 5's re-check | RUN |
| RUN-9 | A gzip answer hashes the whole stylesheet on every request: half the plain throughput | Low | S | steady (steady, merged `61805ed`) | round 5's re-check | RUN |
| RUN-10 | The load maker reads answer heads a byte at a time, so its tables measure the client | Low | S | steady (steady, merged `61805ed`) | round 5's re-check | RUN |
| RUN-11 | A `<file>.wick-new` left by an interrupted write stays in the settings folder forever | Low | S | steady (steady, merged `61805ed`) | round 5's re-check | RUN; the suffix is one named constant since the machine lane merged |
| CR-1 | The structure test: the code rule's nine numbers held in the gate, with one list of known exceptions that may only shrink | T3 | M | structure (merged `c81df48`) | round 5's re-check | swarm-architect-2 3.5 and 3.7; under F-85; P-29. As built: 71 known exceptions, each with a ticket, and three ways to fail. Three of its rows said "none yet" for a ticket: K-55 and K-60 are those now. A fourth way to fail is proposed (K-61) |
| ARCH-14 | Two small circles: one line in the router package, and core's types | Low | S | structure (merged `c81df48`) | round 5's re-check | ARCH; the architect's CR-5: no circle is left in core or in the router package. The last use was turned round when the machine lane merged, and `firewall.rs` no longer hands the number on |
| CR-2 | The code rule in the documents a builder reads: the order and the names in `writing-a-job.md`, the layers in `lifecycle.md`, the job-by-step table made from the code | T3 | S | structure (merged `c81df48`) | round 5's re-check | swarm-architect-2 3.3 and 3.7; under F-85. The rule is `writing-a-job.md` 3.1; the tables are in `lifecycle.md`, held by a test |
| PC-1 | Every program wick starts is waited on for 10 ms too long | Medium | S | machine (merged `dbd967d`) | round 5's re-check | swarm-compare PC-1; comparison 5.1 |
| RQ-L1 | Every machine read copies its output twice | Low | S | machine (merged `dbd967d`) | round 5's re-check | research-quality |
| RUN-7 | The Status page is answered one at a time: about 190 a second whatever the clients | Low | S | rest (merged `521ce78`) | round 5's re-check | RUN; 937 answers a second at one client where it was 194, and 4,370 at eight (the rest builder, `ab` on the Mac). The same handler still copies the whole layout on every view (K-47) |
| RQ-M5 | Program flow decided by matching English sentences | Medium | M | lifecycle, flow, steady, rest and joins (merged `daa6919`, `cb51a6b`, `61805ed`, `521ce78`, `2fe3ce8`) | round 5's re-check | research-quality; on the architect's shortest list for code structure. How each plan ended is a value, and the pages read no sentence of the journal. One place is left, found by the joins builder: `main.rs` `apply_kept_once` counts failures by the words of `boot::apply_kept`'s sentences. A value per job goes with ARCH-3, in lifecycle's second round |
| K-44 | The DD-WRT import tells an agent "High" where every other tool says `high` | Low | S | rest (merged `521ce78`) | round 5's re-check | b1-door needs 8; the rest of BB-L5; mended with the rest lane (`8daf337`) |
| F-55 | Install wick in one step (`wickd install`) | T1 | M | install (merged `c74dc8f`) | round 5's re-check | features 12.12; drop-in 2. `wickd install` shows the README's steps as a plan, `--apply` takes them, and a second run upgrades; with no home bridge the first guard is held, so SSH is not cut off (DOC-2). Never run on a Linux machine: the owner's first run is under "With the owner". Security reads `server/src/install.rs` in round 5: as root it runs `groupadd`, `useradd`, `install`, `chown`, `chmod` and `systemctl` by bare name |
| K-4 | A service name the admin pages answer to is not refused | Low | S | links (merged `2aed58c`) | round 5's re-check | parity, hosting Status; the rule has one home since the joins lane merged (K-68). NET could not check it in round 5: its lab publishes no admin names |
| UX-2 | Nowhere to go from where you are: the only menu is at the end of the page; a phone has no bar once it scrolls | High | M | ux (merged `16ff8a0`) | round 5's re-check | UX |
| UX-3 | Tables break words: "-46 dBm" one character to a line at 1280 | High | M | ux (merged `16ff8a0`) | round 5's re-check | UX |
| UX-4 | Closing a help note on a phone sets the label one letter to a line and the row jumps 190 px | High | S | ux (merged `16ff8a0`) | round 5's re-check | UX |
| UX-5 | The top bar cuts "How a change happens" from 1440 px up and touches both window edges from 720 to 1108 | High | S | ux (merged `16ff8a0`) | round 5's re-check | UX |
| UX-6 | Glass is on the layer that does not float and missing from the ones that do | High | M | ux (merged `16ff8a0`) | round 5's re-check | UX |
| UX-7 | A band of plain air is painted over the top 22 px of every page at rest | Medium | S | ux (merged `16ff8a0`) | round 5's re-check | UX |
| UX-8 | Type: 14 sizes, 6 weights and 9 leadings on a 6-step scale | Medium | M | ux (merged `16ff8a0`) | round 5's re-check | UX |
| UX-9 | History pictures have no scale, no time marks and no legend | Medium | M | ux (merged `16ff8a0`) | round 5's re-check | UX |
| UX-10 | "On this page" is up to 17 blue pills that take a third to half of a phone's first screen | Medium | S | ux (merged `16ff8a0`) | round 5's re-check | UX |
| UX-11 | Forms at a desk: the "?" is 202 to 695 px from its control | Medium | S | ux (merged `16ff8a0`) | round 5's re-check | UX |
| UX-12 | Reduced motion is not honoured where the most moves: a 2,205 px fold still takes 405 ms | Medium | S | ux (merged `16ff8a0`) | round 5's re-check | UX |
| UX-13 | Motion that does not say where things went | Medium | M | ux (merged `16ff8a0`) | round 5's re-check | UX |
| UX-14 | The phone sheet is a solid card 2.9 px above the tab bar: no scrim, no handle | Medium | S | ux (merged `16ff8a0`) | round 5's re-check | UX; its one change also fixes UI-15 |
| UX-15 | The phone tab bar is four words: no pictures, 12.5 px, nothing current on a job page | Medium | M | ux (merged `16ff8a0`) | round 5's re-check | UX; K-18 is its three-line label |
| UX-16 | At a desk a name and its value are 662 to 776 px apart, and 41 % of every card is empty | Medium | M | ux (merged `16ff8a0`) | round 5's re-check | UX |
| UX-17 | Warning banners are grey mud with the deepest shadow in the system | Medium | S | ux (merged `16ff8a0`) | round 5's re-check | UX |
| UX-18 | A name in a table's first column is drawn as a text field | Medium | S | ux (merged `16ff8a0`) | round 5's re-check | UX |
| UX-19 | Buttons: nine 40 px capsules in a three-row table, three buttons 1,034 px wide | Medium | M | ux (merged `16ff8a0`) | round 5's re-check | UX |
| UX-21 | Components not finished in every state | Low | S | ux (merged `16ff8a0`) | round 5's re-check | UX |
| UX-22 | Shape: 10 radii, corners concentric only on a phone, three left edges on every page | Low | M | ux (merged `16ff8a0`) | round 5's re-check | UX |
| UX-25 | On touch: card titles and job links 24 to 26 px tall, chips 32, switches 31 | Low | S | ux (merged `16ff8a0`) | round 5's re-check | UX |
| K-65 | The lab says on no page what it still pretends | Low | S | ux (merged `16ff8a0`) | round 5's re-check | b2-machine needs 2, and its P-1 (decision A167); mended with the ux lane: the list is a line under the banners on every page of the lab |
| K-58 | No token can be given the owner's word to see who is at home: the make-token form has no box for it, and `wickd token` has no `--people` | Medium | S | joins (merged `2fe3ce8`) | a look after round 5: the round tests `16ff8a0`, the build before this merge | b1-door needs 4; b2-rest needs 1 and 2; K-1's rest. The make-token form has "May see who is at home", off unless ticked, and `wickd token` has `--people`. For security to check again (b3-joins) |
| K-27 | A full DD-WRT settings file can pass the 64 KiB request limit (a 200 KB file got 413) | Low | S | door, rest and joins (merged `c6490d8`, `521ce78`, `2fe3ce8`) | a look after round 5: the round tests `16ff8a0`, the build before this merge | swarm-dropin needs; BB "Could not test"; the import alone may say a length up to 1 MiB and its form, and only the owner's POST is read that far (b3-joins, "How the three body limits relate"); BB saw the same on `16ff8a0`, and one more thing: at the largest request limit a file of exactly 1 MiB is still 413, because the form's own parts add 312 bytes. The joins lane's limit counts the form (b3-joins) |
| K-63 | wickd's own answer times read 1 ms for anything under 1 ms: `Reading::Microseconds` is not built | Low | S | joins (merged `2fe3ce8`) | a look after round 5: the round tests `16ff8a0`, the build before this merge | b2-rest needs 5; the rest of RUN-6: the rest builder's patch, applied whole. The history graph still rounds up to a whole millisecond (K-75) |
| K-64 | No server test walks UI-4's check: on the lab, a kept gatekeeper lets a Wi-Fi plan offer Apply, and Backup finds the job files | Low | S | joins (merged `2fe3ce8`) | a look after round 5: the round tests `16ff8a0`, the build before this merge | b2-machine needs 3; `handler_tests.rs`: on the showcase board in apply mode the gatekeeper is kept, a Wi-Fi plan offers Apply, and Backup plans |
| K-59 | A link that loses tests is told as a slowdown: the timeline's lane and the Status card say "slowdown" alone, and loss has no kind of its own | Low | S | ux and joins (merged `16ff8a0`, `2fe3ce8`) | a look after round 5: the round tests `16ff8a0`, the build before this merge | b2-health needs 1 and 2, and decision A165. The timeline says "slow or lossy", and the Status card says a slowdown may be many tests with no answer. Loss has no kind of its own, by A165; the badge's word is UX-20's rest |
| K-70 | The Backup form says a pasted backup may have 50,000 lines, which no request limit can carry: about 3.2 MiB against 1,024 KiB at the most | Low | S | joins (merged `2fe3ce8`) | a look after round 5: the round tests `16ff8a0`, the build before this merge | b3-pages, seen, its need 8; decision A171. Mended by the field's words: the number stays 50,000, because a sealed copy at the default largest backup is about 43,700 lines, and the field and the chapter say the request limit cuts first |
| K-68 | The rule "a name the router's own pages answer to" is written twice: in name lookup and in hosting | Low | S | joins (merged `2fe3ce8`) | a look after round 5: the round tests `16ff8a0`, the build before this merge | b3-links needs 1: `net::is_an_admin_name`; name lookup and hosting call it, and hosting's copy is gone |
| K-25 | Four simple pages link the stylesheet without its version | Low | S | ux and pages (merged `16ff8a0`, `c847705`) | a look after round 5: the round tests `16ff8a0`, the build before this merge | swarm-web needs. Mended on the way: every simple page starts with `html::bare_page_start`, which links the stylesheet by its version. Seen by the planner in the code at `2fe3ce8` and on the saved pages of `16ff8a0` |
| DOC-27 | `architecture.md` A61 names `last_undo_by_itself`, which is gone, and says what A169 reversed; A37 still names `FAIL_CLOSED` | Low | S | the lead (merged `d1a4686`) | the documents department's next look | DOC, round 5; the rest of DOC-13; mended by the lead the same day |
| DOC-28 | `docs/plan.md` is one merge behind and contradicts itself on install, the known exceptions and Wave D | Low | S | the lead (merged `d1a4686`) | the documents department's next look | DOC, round 5; mended by the lead the same day |
| DOC-29 | The CHANGELOG's round 4 section miscounts departments and lanes, and lists DOC-4, DOC-13 and K-1 as wholly fixed | Low | S | the lead (merged `d1a4686`) | the documents department's next look | DOC, round 5; mended by the lead the same day |

Before wave 1, the web lane's merge (`ee61a38`) had already closed parts of three of these:
BB-H1's quiet case (the System page checking the whole journal on every view), BB-L4's
plain-text 429 and BB-L10's waiting Content-Length. The black-box department saw the last two
mended at `7db7acf`; RUN found the first mended when quiet and filed the busy case as RUN-2.

The seventeen lanes merged since round 4 are listed in "Lanes and order". Every lane merged
between round 3 (judged at `1f297f8`) and round 4 is what round 4's departments checked:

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

Each needs only a free place. The rows come lane by lane: first the nine lanes that start
now, in the board's order (helper; ARCH-1; lifecycle; steady; pages; shield; roads and pairs
with ST-1; docs), then the second rounds that wait for a place. "Lanes and order" has the
cut: who owns which file. Where "Waits for" names a lane, that lane holds the file, and the
ticket starts when it merges.

| id | Title | Severity or tier | Size | Lane | Waits for | Source |
|---|---|---|---|---|---|---|
| SEC-9 | Root's `curl` reads its options from a file wickd controls, unchecked: a compromised wickd gets root's writes and reads past every content check | High | M | helper |  | SEC, round 5; the same class as WB3-05. `helper_content.rs` has no check for `/etc/wick/hosting/`, and the folder is the user `wick`'s. End to end it needs the helper under systemd: the board |
| SEC-11 | The public name's update writes its answer into a folder the helper's sandbox keeps read-only: on the board the update should fail | Medium | S | helper |  | SEC, round 5; features 5.18; `jobs/hosting/nm_dnsmasq_curl.rs:59-102`, the helper's unit, `helper.rs:194-218`. Read in the code: the board confirms |
| NET-23 | The public name's IPv6 record points at the router itself, where no IPv6 door leads | Medium | S | helper |  | NET, round 5; hosting's `ipv6_record`; the same file as SEC-9, so the helper lane takes it; features 5.18 |
| SEC-12 | `wickd install` runs its root programs by bare name, through the `PATH` and environment it was started with | Low | S | helper |  | SEC, round 5; `server/src/install.rs:287-311`, `:385-400`, `:633`, `:641`; with SEC-13 |
| SEC-13 | `wickd install` writes through a link planted beside the target, and gives the linked file the program's mode | Low | S | helper |  | SEC, round 5; `install.rs:651-665`; `no_links::write_without_links` is there for this |
| SEC-14 | A second `wickd install --apply` overwrites a unit or guard file the owner changed, with no copy and no word that it differs | Low | S | helper |  | SEC, round 5; `install.rs:327-334`, `:461-489` |
| K-69 | A public name's update that the provider refuses with a status alone (401, 429) is tried again at every run: the status is not kept | Low | S | helper |  | b3-links, not done, and its P-4; `jobs/hosting/`; curl 8.3 or newer can write the status beside the answer; deSEC answers a wrong token this way; the helper lane holds `jobs/hosting/` for SEC-9, so it goes there |
| SEC-17 | The release binary carries the builder's home folder and user name in 289 strings | Low | S | helper | one line in the gate (`scripts/check.sh`) is the lead's | SEC, round 5; the release profile and `.cargo/config.toml`; the board build is made the same way |
| ARCH-1 | The inside networks are one idea spread over ten jobs and one program file | Medium | M | first of three |  | ARCH; the architect's N1; P-1, P-2; The machine lane is in: it can start; It also holds the folders of the gatekeeper, the Wi-Fi, the guest network and admin access: their production code names the main bridge |
| ARCH-18 | Small departures from the lifecycle's order and names: 11 ways, 12 pages, 9 checks, two command builders | Low | S | ARCH-1 (two pairs), roads and pairs (two pairs); the rest: the jobs' sweep |  | ARCH; the architect's CR-3; RS-09 is its `page` and `draw_page` half. Lines written twice stand at 500, exactly the gate's limit: its pairs go first, and take the count to about 380. As they stand at `2fe3ce8`: `name_lookup/upstream.rs:79-90` and `:103-120` with `resolved_dot.rs`, `home_network/routed.rs:68-82` and `:89-98` with `nm_bridge.rs` (ARCH-1's folders); `traffic_shaping/htb_fq_codel.rs:56-77` with `cake.rs`, `uplink/mod.rs:366-385` with `load_balancing/mod.rs` (roads and pairs). The order and names wait for the sweep |
| UI-25 | Admin access says to put `reauth_window_minutes` in `wickd.json`; doing that stops wickd from starting | Medium | S | ARCH-1 (the sentence) |  | UI, round 5; `jobs/admin_access/mod.rs:685` at `2fe3ce8`: the key lives under `tuning`. ARCH-1 holds the folder, so the sentence goes with it; a refusal that names the right place would be in `server/src/config.rs`, steady's file |
| ARCH-17 | What the machine said is kept once per job: the same answer is asked and kept up to twenty times | Medium | L | lifecycle, second round |  | ARCH; P-24. What is left of RQ-H4, RQ-H3 and RQ-M1, which merged in the builders' own shapes: one answer per question, counted, capped, parsed once. Also the first cap of the small scenario and the `answers` table of the state view; `take_look`'s extra copy goes with it (b1-lifecycle); The rest lane is in: it can start. The rest builder saw one more thing for it: the Status page still looks again under the lock, once in each reuse time |
| K-11 | A plan's change list does not say why a line shows "(hidden)" | Low | S | lifecycle, second round |  | swarm-learn needs 7; NET saw it hide which Wi-Fi lines go. The rows are made at `lifecycle.rs:1416-1428`, so it moved from the pages lane to the lane that holds the file |
| K-52 | The test that keeps the server out of the jobs' modules never reads `main.rs`: it stops at a file's first `#[cfg(test)]`, and `main.rs` has one at line 51 | Low | S | lifecycle, second round |  | b1-shield second pass, seen; `boot.rs:1024`, `:1041`. The structure test reads every file now (CR-1, merged), so this older test can go, or be mended |
| K-71 | After Keep, the page names a job's next step by reading its badges: a job cannot say its next step as a value | Low | S | lifecycle, second round |  | b2-rest, its P-2; UI-10 is met without it today. A `Job::next_step` in `core/src/job.rs`, answered by the blocklist and read by `finish_keep`; the blocklist's own answer is added after shield's second round merges |
| UI-28 | "Kept: one more step" is shown for a warning that is no step ("sysctl could not be read") | Low | S | lifecycle, second round |  | UI, round 5; `server/src/lifecycle.rs`, the Keep sentence of UI-10's mend; K-71 is its cure: a job says its next step as a value |
| BB-16 | For a way that is not in use, a borrowed MAC, a tunnel address and peer lines are not checked for shape | Low | S | lifecycle, second round |  | BB, round 5; the rest of BB-M1; the fields are the uplink's `cable_mac` and the tunnel's `wg_address` and `wg_peers`. Where a way's fields are checked while another way is drawn is `concept.rs`: the builder says whether the check belongs there or in the two jobs |
| BB-13 | A request whose chunked body never ends is answered, and then its connection is kept for good: eight of them hang the pages for everyone | High | S | steady, second round |  | BB, round 5; the web server's layer, `steady.rs`; the same path as BB-7. After any answer to a request whose body was not read to its end, the connection must be closed, as the path with a length already does. First in the lane |
| BB-14 | A client that never reads and reopens each time it is cut keeps other addresses out most of the time | Medium | M | steady, second round |  | BB, round 5; the rest of BB-1: 11 times in 13. A few places kept free for addresses that hold none, or a pause for an address whose answers were not taken. No gate test holds the connections full with each slow shape (K-40 asks for one) |
| K-41 | Pictures are drawn while the monitor's lock is held, and the channel map asks the machine (`iw`) there: a slow answer holds up the health tick and every page with a picture | Medium | S | steady, second round |  | b1-wifi needs; `monitor.rs:203` `with_pictures`; the family of RQ-H2; the severity is the planner's. The same function is the deepest nesting in the code (ARCH-15). First in the round's first part, before ARCH-9 reshapes the file |
| K-38 | A bug inside the auto check would leave it marked as running for good: nothing gives the turn back | Low | S | steady, second round |  | SEC "Could not test" (`auto_check.rs:123-151`); still so in round 5, and on the security department's list to 9.5. The round holds the file |
| K-47 | Three small costs the builders left: the Status page copies the whole layout on every view, the System page keeps its own 60 s copy of the chain check on top of the journal's, and finding a way at recovery builds all 29 jobs | Low | S | steady, second round |  | b1-lifecycle and b1-door, seen; `pages.rs:523` (the Status page's handler copies the layout), `:818` `chain_facts_for`; the rest of RQ-L2. Its third part, `registry.rs:195` `find_way`, is a changed function in a shared file: the lead's word, or the jobs' sweep |
| K-75 | wickd's answer-time graph still rounds each time up to a whole millisecond | Low | S | steady, second round |  | b3-joins, seen; `steady.rs:1003`; the rest of RUN-6, now that a reading may be in microseconds (K-63) |
| BB-15 | Six refusals still come as plain text, an empty body or 200 | Low | S | steady, second round |  | BB, round 5; the rest of BB-5 and BB-L4, seen on `16ff8a0`. The joins lane has mended the guard's and the backups' since (decision A174). Left: the web server's own (413, 431, 503, 500, and 400 with an empty body for a very long address), `/skins/<name>.css`, and the import's own limit told as `request_limit_kib` |
| BB-7 | A chunked body that declares more than the limit waits 5 s for 408 instead of 413 at once | Low | S | steady, second round | the owner's or the lead's word (the steady builder's P-2: refuse a chunked body with 411) | BB; the chunk's size is read inside actix, so no layer of wick's sees it; `steady.rs` is in no running lane; BB did not see it done in round 5, and BB-13 is on the same path: a chunked body that never ends |
| UI-26 | The page that asks the password again names no change, has no way back, and is a POST answer titled "Confirm" | Low | S | steady, second round |  | UI, round 5; `server/src/pages.rs` `confirm_page` |
| UI-27 | DD-WRT import: Back still empties the pasted text, because the text box is `autocomplete="off"` | Low | S | steady, second round |  | UI, round 5; the rest of UI-12; `server/src/dropin.rs` |
| ARCH-13 | 26 of the server's 35 modules are one circle, through `main.rs` | Medium | M | steady, second round |  | ARCH; the architect's CR-4; with ARCH-9. Two of its lines are in `lifecycle.rs` and one in `schedule.rs`, the lifecycle second round's files. Its deletion test no longer holds: without `main.rs` the server's circle is one of 22 modules now, not one of 10 and one of 7 (b2-structure); the structure test prints every use inside it. With it: the two `on_connect` functions that both find the TCP stream (b1-steady); The joins lane is in: it starts now. Its three uses in `lifecycle.rs` and `schedule.rs` are the lifecycle builder's to turn round, and `html.rs:53` with `look.rs:41` is the pages lane's |
| ARCH-9 | Every part of wickd with its own memory adds a lock to `Wick` and lines to `main.rs` | Low | M | steady, second round |  | ARCH; before F-51 adds another part, and before ARCH-2 moves the monitor onto its seam |
| K-40 | No soak and no never-reading-client test in the gate | Medium | M | steady, second round |  | RUN, round 4 "not covered"; the steady builder's test for BB-1 is its seed; BB asks for more in round 5: a gate test that holds the connections full with each slow shape (never reading, reopening, an unfinished chunked body) and checks that another address is answered |
| O32 | A wickd that hangs is not started again (only one that crashes) | Medium | S | monitor | steady's second round (`main.rs`); then a check on the board | architecture O32; features 11.51; the architect's M2; P-20; swarm-web 7; the install lane is in, so the unit's file is free; a changed unit shows as an upgrade on every installed machine (b3-install) |
| K-42 | "On this page" lists a heading once for each anchor before it: Uplink says "The road to the internet now" three times and "The port" three times | Low | S | pages, second half |  | b1-wifi needs; `core/src/screen.rs` `on_this_page`; seen again by the planner at `8e71689`; same root as UI-13, which mended one page; still so on the build of `16ff8a0`; the ux builder says it is a few lines |
| K-73 | "How a change happens" ends in an ellipsis in the phone's tab bar: the tool needs a name of nine letters or fewer | Low | S | pages, second half | the name: the lead's word, or the owner's. The planner's proposal: "Lifecycle", nine letters and the page's own address | b1-ux needs 1, and its P-1; the rest of UX-15 |
| UI-14 | One word for two things and two words for one: Shield and Shields, Safety rules and Hardening presets | Low | S | pages, second half; one part each: ARCH-1, lifecycle |  | UI; every word is in another file (b1-ux needs 6). The gatekeeper's heading "Shields" becomes "Spoofing guards", with a glossary row (`jobs/gatekeeper/mod.rs:1340`, `:1349`: ARCH-1 holds the folder); `layouts/simple.json:79` says "Hardening presets" (pages); `lifecycle.rs:1051` names a job by its title (lifecycle); UI saw it still open in round 5 |
| K-37 | The rest of BB-L10: an empty name shown as a change; unknown layout values ignored without a word; one problem said once per line | Low | S | pages, second half; its layout part: steady, second round |  | research-blackbox L10, its rest. Two parts are in core, the pages lane's files: an empty name shown as a change (`core/src/screen.rs:544`), one problem said once per line (`core/src/field.rs:340`). The layout part is in `pages.rs` (`:168`, `:173`, `:1808`), steady's file; BB saw both parts again in round 5 |
| BB-L1 | Invisible characters are echoed two ways | Low | S | pages, second half |  | research-blackbox L1; seen again by BB at `7db7acf`; BB saw it again in round 5, in a name record too |
| BB-L8 | On list forms the text box silently beats the rows | Low | S | pages, second half |  | research-blackbox L8 |
| UI-16 | Door forwarding: a bad address marks all four cells, calls the row a "Line", and protocol is free text | Low | S | pages, second half |  | UI; not started. The firewall builder wrote the change in three parts (b1-firewall, needs): the reader names the column it failed on, only that cell is marked, and a column with a fixed set of words is drawn as a choice. `Changes` is in `core/src/field.rs` since the structure lane merged; UI saw it still open in round 5 |
| K-23 | A plan's changes are found by their column names; they need a kind of their own | Low | M | pages, second half |  | swarm-ux needs; same root as ARCH-8; the ux builder's P-3: a names-and-values table is known today by its middle column's word; a flag or a node of its own would say it |
| ARCH-8 | The view tree carries words where the renderer needs types | Low | M | pages, second half |  | ARCH; same root as K-23; the family of RQ-M5 |
| K-13 | A skin cannot ask for an On and Off pair instead of a checkbox | Low | M | pages, second half |  | swarm-look needs; one method is added to `impl Skin` in `look.rs`, lifecycle's file |
| UI-22 | At a desk the Simple layout's menu rail is first on screen and last for the keyboard: 37 to 153 presses of Tab | Medium | S | pages, second half |  | UI, round 5; WCAG 2.4.3, 1.3.2; `server/src/html.rs`: `nav#menu` comes after `main` in the page |
| UI-23 | The banners that ask for a decision are below AA: Keep, Undo now and the banner links, 3.39 to 4.39 to 1 | Medium | S | pages, second half |  | UI, round 5; WCAG 1.4.3; `server/src/skins/dark-bar.css`, `style.css` (night) |
| UI-24 | In the Tabs and Side menu skins on a phone, the "On this page" chips (16 px) and the "?" notes (18 px) are too small and too close | Medium | S | pages, second half |  | UI, round 5; WCAG 2.5.8; `server/src/skins/blue-tabs.css`, `dark-bar.css`; UI-8 mended the header only |
| UI-30 | The keep countdown gives a screen-reader user no warning before it ends, then reloads the page under them | Low | S | pages, second half |  | UI, round 5; WCAG 2.2.1; `server/src/html.rs` `KEEP_SCRIPT` |
| ARCH-10 | `html.rs` is five modules in one file, two of them deep and hidden | Low | S | pages, second half |  | ARCH; `html.rs` is under 1,500 lines since the ux lane moved the CSS writers to `core/src/theme.rs`, and its row in the structure test is gone. The five modules are still one file: the ux builder proposes moving the markdown renderer out first (its P-4); it goes last in the lane, and ends the use `html.rs:53` with `look.rs:41` (ARCH-13) |
| O20 | Buttons that do a thing once: run now, renew, restart | T2 | M | pages, second half | lifecycle's ARCH-3: a thing done once is "apply and keep at once" | architecture O20; features 1.15, 14.22 |
| NET-19 | A hosts list that sinks to 127.0.0.1 (pgl.yoyo.org, someonewhocares) is read as empty | Medium | S | shield, second round |  | NET, round 5; NET-9's mend went too far; `jobs/blocklist/mod.rs:866`, `:899-904`. A bug a user meets: first in the lane |
| SEC-10 | An agent that may apply can still turn the phishing or malware list off with no approval from the owner | Medium | S | shield, second round |  | SEC, round 5; the rest of SEC-1. Mended inside the job (a list going from on to off is rated high), so the field kind in core that SEC-1's row asked for is not needed |
| NET-18 | The IPv6 exemption sends questions from the home's own (ULA) addresses to an internet server, and the gatekeeper drops them: exempt devices' IPv6 lookups time out | Medium | S | shield, second round |  | NET, round 5; the rest of NET-2; `jobs/blocklist/dnsmasq_hosts.rs` `exempt_text` and `check`. The smallest fix refuses it with a reason and stays in the folder |
| NET-21 | HTTPS (type 65) and other questions for a name blocked by the hosts file go upstream | Medium | M | shield, second round |  | NET, round 5; round 4's "could not test", answered from the manual and the code; `jobs/blocklist/dnsmasq_hosts.rs`. The board confirms (`dig HTTPS`) |
| SEC-15 | A list of your own may name a site that resolves to the router itself or a home device | Low | S | shield, second round |  | SEC, round 5; `jobs/blocklist/mod.rs:304-336`; K-51 was the planner's row for it (b1-shield); F-31's check reads the name, not what it resolves to; BB saw the same for a public name's update server (`127.0.0.1.nip.io`): the provider's token would go to the router's own address |
| F-34 | Ad block: safe search | T2 | S | shield, second round |  | features 8.19 |
| NET-20 | With sharing on, the shared road keeps sending new flows to an uplink whose link is down | Medium | S | roads and pairs |  | NET, round 5; `jobs/load_balancing/`; the kernel's `ignore_routes_with_linkdown` is never set. A bug a user meets; proved on the board (pull a cable) |
| NET-28 | CAKE: ATM and PTM links keep overhead 0, and Ethernet lacks `mpu 84` | Low | S | roads and pairs |  | NET, round 5; `jobs/traffic_shaping/`, the `cake` lines |
| ST-1 | The declaration and the one renderer: a table as data (its names, what a row is, its columns, its cap, its steps), drawn for a viewer | T3 | M | state |  | swarm-architect-2 1.4 and 1.7; under F-83; P-21, P-23. A new file, `core/src/state.rs`, so it meets no lane |
| ARCH-19 | Eight bounds on what wickd keeps are constants, and the password check's cost has no name | Low | S | scenarios |  | ARCH; the architect's MS-3; P-27. The two the profile sets become parameters now; naming every table's cap goes with ST-4; the password check's two numbers are MS-5 |
| ARCH-15 | Eleven functions over 100 lines, four files over 1,500, nine functions nested deeper than six levels | Low | M | whoever next touches each file |  | ARCH; the architect's CR-6. As the structure test lists them at `c81df48`: 14 functions, 4 files (the largest 2,055 lines) and 9 nestings, each a row with this ticket; each mend deletes its row. ARCH-10 is `html.rs`'s; K-41 mends the deepest |
| DOC-22 | The Pi page's "if you are locked out" step locks the owner out again at the next boot: NetworkManager's drop-in still wants the guard | High | S | docs, second round |  | DOC, round 5; `docs/boards/raspberry-pi.md:192-194`, the step DOC-2's mend added; the same commands are in the install builder's record. First in the lane |
| DOC-23 | Lesson 14's steps 2 and 3 fail on this build: the lab answers `modinfo` now, so the modules are "present" and the speeds give a plan | High | S | docs, second round |  | DOC, round 5; `docs/learn/14-speed-and-fairness.md:101-107`, `:163-165`; `docs/manual/traffic-shaping.md:118-121`. LN-6's mend changed what the lab says; K-39's test would have caught it |
| DOC-24 | Six pages still say `wickd install` is proposed or not built, one of them served in the Guide | Medium | S | docs, second round |  | DOC, round 5; K-67 is the same root: nothing points at the command either |
| DOC-25 | `concepts.md`, `architecture.md` section 8 and a comment in `mcp.rs` still give five or six agent tools, and `read` as look only | Medium | S | docs, second round | the lines in `architecture.md` are the lead's | DOC, round 5; the rest of DOC-4. K-45's comment in `mcp.rs:278` ("All six tools") is part of it |
| DOC-26 | The engineer's manual is behind the merges: the guard is not the outermost layer, `LONGEST_VALUE` is gone, and new modules, routes, tasks and fields of `Wick` are missing | Medium | M | docs, second round | better after ARCH-13 with ARCH-9: they move `Wick` and the server's parts again | DOC, round 5; `docs/engineering/` |
| K-39 | No test keeps the numbers in the documents, or the course's lab steps, true | Medium | M | docs, second round |  | DOC, round 4 "not covered"; same root as P-L2; DOC-3, DOC-6 and DOC-7 are what it would have caught; the docs builder's P-3: the lab half needs a harness over the server's handlers (`handler_tests.rs`, the rest lane's file today); on the documents department's list to 9.5 in round 5: it would have caught DOC-23 |
| DOC-30 | The gatekeeper chapter's IPsec option says "On (the default)", then "Default: off" | Low | S | docs, second round |  | DOC, round 5; `docs/manual/gatekeeper.md:554`, `:562-564` |
| DOC-31 | Four sentences of 38 to 53 words remain in lessons 6 and 9 | Low | S | docs, second round |  | DOC, round 5; the rest of DOC-19; `docs/learn/06-dhcp.md`, `09-sharing-one-address.md` |
| DOC-32 | Small slips: a section number in `flashing.md`, lesson 16's "yes", the tunnel way's reads, a stale curl comment, the README folder map's four units | Low | S | docs, second round |  | DOC, round 5 |
| K-53 | Two glossary rows the steady builder proposed were never added: "answer not taken" and "waiting before wickd turns to a request" | Low | S | docs, second round |  | b1-steady, "Glossary rows added"; the health builder asks that the `drop` row and its new row on loss be folded into one (b2-health); the second designs propose ten more rows, which come with their stories (swarm-architect-2 6) |
| K-67 | Nothing in the engineer's manual or the course points at `wickd install`; the units' own comments still list the commands by hand; the gatekeeper's chapter does not say that a first guard enabled later loads over kept rules until the next boot | Low | S | docs, second round |  | b3-install, needs and seen; the CHANGELOG has its line since `6dec101`; DOC-24 is the same root |
| K-14 | The dark-bar skin's grey notes are below AA contrast (3.75 to 3.95 to 1) | Low | S | ux, second round |  | swarm-ux needs; the same file as UI-7 |
| K-15 | A wide table on a phone gives no sign that it scrolls | Low | S | ux, second round |  | swarm-ux open 11; the critic measured it again |
| K-16 | Column names scroll out of sight on long tables | Low | M | ux, second round |  | swarm-ux round 1 open |
| K-17 | The live graphs page has no top bar and no time axis; the import's form is drawn the same way | Low | M | ux, second round |  | swarm-ux open 12; UI "known"; UX-24 holds the rest |
| K-18 | The phone's tab bar: one name takes three lines | Low | S | ux, second round |  | swarm-ux open 20; UX-15 holds the rest |
| K-19 | The concepts page leaves holes beside a short panel | Low | S | ux, second round |  | swarm-ux open |
| K-24 | The board page's radio table wraps into tall rows on a phone | Low | S | ux, second round |  | swarm-board needs |
| K-36 | Column heads that say the thing twice ("expert term / term", "driver / driver") | Low | S | ux, second round |  | the critic's round 1, note 16; still so |
| K-35 | Plain HTTP on the TLS port gets a TLS alert, not a pointer to https | Low | S | door, second round |  | round-3 black box; seen again by BB |
| K-45 | Two comments say what the code no longer does: "All six tools" (there are seven), and that a refusal's journal line is dropped when the journal is full (it is a door line now) | Low | S | door, second round |  | swarm-architect-2 8; b1-door needs 9; `mcp.rs:278`, `helper.rs:121` (the shield lane's file). ST-8 adds the eighth tool and rewrites the first; its `mcp.rs` comment is in DOC-25 now |
| BB-18 | An agent's `true` or `false` is answered "send on or off" for every field, names and numbers too | Low | S | door, second round |  | BB, round 5; `server/src/mcp.rs`, the type check of `changes` in `propose` |
| F-65 | More admins; an account that may only look | T3 | M | door, second round |  | features 14.7 |
| K-43 | The DD-WRT importer still leaves out doors for chosen senders and the Wi-Fi's country, which wick has now | Low | S | flow, second round |  | b1-firewall and b1-wifi needs; `dropin/dd_wrt.rs:922`, `:624`; features 12.8; the two parts of K-28 that can start. No running or planned lane holds `packages/router/src/dropin/` |
| NET-25 | The DD-WRT importer still refuses a pool inside DD-WRT's own LAN as "must be inside the home network 10.77.0.1/24" | Low | S | flow, second round |  | NET, round 5; the rest of NET-12; `dropin/dd_wrt.rs`; features 12.8 |
| K-46 | A bad pasted backup is answered with two problems: what is wrong with it, then "Paste the whole text of the backup to add." | Low | S | flow, second round |  | b1-flow, seen; `jobs/backup/mod.rs:605`; seen again by the planner at `8e71689` |
| F-61 | Bring settings from OpenWrt | T2 | M | flow, second round |  | features 12.9 |
| UI-29 | Making a backup is called "high impact: could cut someone off", so it asks the password again, while its own step says "Nothing anyone uses changes" | Low | S | flow, second round |  | UI, round 5; `packages/router/src/jobs/backup/`: how the write is declared |
| UI-17 | A device row has no "skip ad block" or "open a door"; people type hardware addresses by hand | Low | S | health, second round |  | UI; same root as F-82; UI saw it still open in round 5 |
| F-82 | From a device's row: let it skip the ad block, or open a door to it | T2 | S | health, second round |  | features 11.15; same root as UI-17 |
| F-53 | A health check over HTTPS | T3 | S | health, second round |  | features 11.31 |
| K-30 | A port's top speed on a board wick does not know | Low | S | machine, second round |  | swarm-board "Not done" |
| K-66 | On a router where wick has written nothing yet, a form saved unchanged still plans a step: name lookup would write its files and restart the home network, health checks would "arm 0 checks"; both are rated high impact | Low | S | machine, second round | its half in name lookup: ARCH-1 (it holds the folder) | b2-rest, seen; seen again by the planner on the build of `c74dc8f`; `jobs/name_lookup/`, `jobs/health_checks/`. For NET to rate in round 5 |
| NET-26 | Name records accept a CNAME beside other records of the same name, and MX or SRV that point at an alias | Low | S | machine, second round | ARCH-1 (it holds `jobs/name_lookup/`) | NET, round 5; `jobs/name_lookup/records.rs` `problems`; features 5.15 |
| UI-21 | On the laptop showcase a door, ad block, a backup and the guest network still cannot be finished | Medium | M | machine, second round | `simulated.rs` wholly: a shared file, so a lane of its own, not beside ARCH-4 | UI, round 5; the rest of UI-4; `packages/router/src/simulated.rs`: the lab does not remember a command's declared output file; features 14.25 |
| BB-17 | The lease field states 0 to 31,536,000 seconds; the job refuses 1 to 119 and anything over 604,800 | Low | S | machine, second round | ARCH-1 (it holds `jobs/address_pool/`) | BB, round 5; against decision A171: a field states what the job takes |
| NET-15 | No automatic channel: neither hostapd's own choice at start nor a planned move on a schedule | Medium | S | wifi, second round | ARCH-1 (it holds `jobs/wireless_network/`) | NET; same root as F-14. The wifi builder: a choice at start needs the radio's own ability to pick (ACS) read first; a move on a timetable is O19's kind, and its ranking must count a radar channel's wait (600 s under ETSI rules) |
| F-14 | The router picks its channel by itself | T1 | S | wifi, second round | ARCH-1 (it holds `jobs/wireless_network/`) | features 4.9; same root as NET-15. A choice at start needs no new rule; a move by itself on a schedule waits for O19 |
| F-15 | An open guest Wi-Fi that is still scrambled (OWE); 802.11r with WPA3 | T3 | M | wifi, second round | ARCH-1 (it holds `jobs/wireless_network/`) | features 4.31 |
| F-16 | Read Wi-Fi 7 widths | T3 | S | wifi, second round | ARCH-1 (it holds `jobs/wireless_network/`) | features 4.16; swarm-board "Not done" |
| K-54 | On the channel map, two loud names on the same channels are drawn on top of each other | Low | S | wifi, second round | ARCH-1 (it holds `jobs/wireless_network/`) | b1-wifi, seen; seen again by the planner at `8e71689`: "Hotel-Staff" and "Hotel-Guest" start 10 px apart; features 4.8 |
| NET-29 | The join code of a WPA3-only network has no `R:1` | Low | S | wifi, second round | ARCH-1 (it holds `jobs/wireless_network/`) | NET, round 5; `jobs/wireless_network/pictures.rs:121-127`; features 4.25 |
| F-87 | Take wick off a machine again in one step (`wickd uninstall`): what it removes, what it keeps | T2 | M | install, second round | the helper lane (it holds `install.rs` for SEC-12 to SEC-14) | b3-install, its proposed ticket; features 12.29. It keeps the settings, the journal and its key, the backups and root's own record unless the owner types a second word, and says that loaded rules stay until the next boot |
| SEC-16 | The structure test's rule 9 counts only `machine.run(`: a `std::process::Command` in a server file is never measured | Low | S | structure, second round |  | SEC, round 5; `server/src/structure.rs:1306-1336`; `install.rs:633`, `:641`, `secrets.rs:220`, `load.rs:317`. It changes the rule itself, as K-61 does |
| K-62 | `architecture.md` says the types a way declares live in `core/src/reach.rs`; they are in `core/src/declare.rs` now | Low | S | the lead |  | b2-structure needs; decisions A16 and A17, and the sketch at line 59; the file is the lead's |

## Backlog

| id | Title | Severity or tier | Size | Lane | Waits for | Source |
|---|---|---|---|---|---|---|
| ARCH-4 | The board in a test has no module: one helper copied 33 times, 46 hand-made boards | Medium | L | second of three | ARCH-1; every lane of waves 1 and 1b (it sweeps every way's tests, and the machine lane holds `simulated.rs` wholly) | ARCH |
| ARCH-2 | The monitor is eight files in three crates, put in order by the server's tick | Medium | M | third of three | ARCH-4; ARCH-13 with ARCH-9 (the monitor goes onto their seam: `monitor.rs`, `health.rs` and `auto_check.rs` are in both) | ARCH; the architect's M0; P-15 |
| ARCH-3 | A change in flight is three modules the lifecycle keeps in step by hand | Medium | M | lifecycle, second round | ARCH-17 (the same file, first) | ARCH; it closes RQ-M3 with the lifecycle builder's P-1 and P-2, and takes RQ-M5's last place in `boot.rs`; it goes before F-46 and F-79. Two tests say "only the applier runs a command" now (the structure test's number 9 and the lifecycle's own text search): one can go here (b2-structure) |
| ARCH-12 | The timetable's approvals live inside the lifecycle | Low | S | lifecycle, second round | ARCH-3 (the same file) | ARCH; one home for the next standing approval, so before O19's work |
| K-72 | A timetable's approval binds a written file by its whole text, so a request cannot carry an address that changes: no `{ipv4}` or `{ipv6}` in an update address, no IPv6 record at DuckDNS, no Cloudflare | Low | M | lifecycle, second round | ARCH-12 (one home for the standing approvals, first); the security department's view, because it loosens what an approval binds | b3-links, its P-2: an approval that binds a file by its shape, with named places; F-93 waits for it |
| W-3 | Keep the last scan answer a few minutes, so neighbours do not vanish after 30 s | Low | S | lifecycle, second round | ARCH-17 (it changes how long an answer is kept) | swarm-wifi W-3 |
| W-4 | A timetable note that reads as news, not as a failure | Low | S | lifecycle, second round | ARCH-3 (the same file) | swarm-wifi W-4 |
| K-56 | A timetable's target jobs are planned from a look that may be `look_cache_seconds` old, while the plan's own job always gets a fresh one | Low | S | lifecycle, second round | ARCH-17 (the same code) | swarm-architect-2 8 and 2.4; `lifecycle.rs:800`; harmless at 2 s. The test `a_plan_is_made_from_a_fresh_look` closes it before MS-4 raises the number |
| K-57 | No rule or test says in which order wickd's locks may be taken: eight on `Wick`, eight more in the guard | Low | M | steady, second round | the architect to measure it first; then with ARCH-13, which moves `Wick` | swarm-architect-2 3.6, "what no ticket covers yet"; RQ-H2 and K-41 are cases of slow work under one lock; no case of two locks taken in the wrong order has been shown |
| UI-18 | Moving the address pool to its own dnsmasq starts with an empty range, then refuses it | Low | S | networks | ARCH-1 | UI |
| F-67 | Two more kinds of network: things (home reaches it) and local (no internet) | T2 | M | networks | ARCH-1 | features 3.18, 3.28; the architect's N2; P-3, P-4 |
| F-6 | More Wi-Fi names, each in its own network | T2 | M | networks | ARCH-1 | features 3.6, 4.18; the architect's N3; P-5; the second designs: a radio is a row too, so a name is given to a network on a radio (NET-16) |
| F-3 | A plain cable port into a network; a card for each network | T2 | M | networks | ARCH-1 | features 2.3, 3.8; the architect's N4 |
| F-8 | A speed limit for a whole network | T2 | S | networks | ARCH-1 | features 3.14; the architect's N10 |
| ARCH-6 | Four ways to fill another job's form, each with its own types | Medium | M | networks | ARCH-1 (both change `jobs/home_network/mod.rs`); its other files are free since the rest lane merged | ARCH; it goes before F-7 |
| F-7 | Recipes: add a network in one go, and a guided path for a task that takes several plans | T2 | L | networks | ARCH-6, OW-19; its "add a network" recipe also F-67, F-6, F-3 | features 3.10; the architect's N5; P-7. The second designs move it up: its first recipes are the guest network and opening a door (UI-3), which need no new kind of network. A recipe keeps the owner's answers, not plans, and proposes each step when its turn comes |
| UI-3 | Opening one port takes six plans on the out-of-box router; a guest network four pages; no guided path | High | M | networks | F-7 | UI; same root as F-7 (the recipes) and NW3-01 (why a door takes six plans); not fixed, as UI saw again in round 5: the door is still refused twice and the walk is still 6 plans |
| F-68 | A pool of its own on every network: its range and lease | T2 | M | networks | ARCH-1, O25 | features 3.3; the architect's N6; P-6 |
| F-69 | Other networks out of shared mode (routed), so home can reach them | T2 | M | networks | F-68 | features 3.5; the architect's N7 |
| F-70 | Name lookup's own way: home names kept from guests, and names on a routed network | T2 | M | networks | F-68 | features 3.13; the architect's N8; architecture O25 |
| F-71 | IPv6 on every routed network | T2 | M | networks | F-68 | features 3.17; the architect's N9 |
| NW3-01 | The way out of NetworkManager's shared mode has never run end to end | T1 | M | networks | F-70, F-71; then the board (O14) | parity 3.3 "After round 3"; features 2.11, 6.4 to 6.8, 6.12, 7.1; seen again by NET |
| F-9 | Blocking and rules for one network or one group of devices | T2 | M | networks | F-70 | features 3.19, 3.20, 8.7; S-1 is merged (in Testing); the second designs: exemptions are written per network, for both families of address |
| F-4 | A plain access point mode: no sharing, no pool | T2 | M | networks | OW-20 | features 2.8, 5.6 |
| F-17 | DNS over HTTPS | T2 | M | networks | F-70 (the same job) | features 5.10 |
| F-19 | A resolver of the router's own (Unbound) | T3 | M | networks | F-70 | features 5.17 |
| K-50 | The gatekeeper's reader of its own table takes any `type` line inside a chain for the chain's own: a set written after a chain would be read as one | Low | S | networks | ARCH-1; before F-67 adds sets to the table | b1-firewall, seen; `jobs/gatekeeper/nftables.rs:567` `chains_in`; latent: every set comes before the first chain today; NET-27 is in the same table |
| NET-24 | A network behind a home device (Road map) cannot reach the internet: the gatekeeper and the address sharing know only the home's own network | Medium | M | networks | ARCH-1 (which networks are inside is its module) | NET, round 5; `jobs/gatekeeper/nftables.rs:1272-1275`, `:734`; `jobs/address_sharing/nm_shared.rs:8`; the road map plans the road with no notice |
| NET-27 | The IPv6 SYN limit is per address, not per /64, so one sender gets a fresh bucket for each address | Low | S | networks | ARCH-1 (it holds `jobs/gatekeeper/`) | NET, round 5; the gatekeeper's `syn_senders_v6`; IPv6 doors take no senders either (its note) |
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
| F-93 | A public name kept at Cloudflare | T3 | M | links, second round | K-72: an address can be written into a request only once an approval binds a file by its shape | b3-links, its P-3; features 5.18. Its API needs the record's id from one request and the address written into a second |
| NET-22 | The public name follows the home's address only on a timetable: no update when the address changes | Medium | M | links, second round | O19 (it is a change wick makes by itself); ARCH-12, one home for the standing approvals | NET, round 5; `jobs/hosting/mod.rs:25-30`; features 5.18 |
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
| O7 | wick's journal lines also go to the system log, so a log server carries them off the router | T3 | S | monitor | steady's second round (`main.rs`); RUN-1 and RUN-2 seen mended in round 5, or a second writer doubles a leak | architecture O7 (rest); features 11.52; the architect's M7; P-19 |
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
| NET-30 | Counting IPv6 for each device fills its 1,024 places with temporary addresses and then stops counting | Low | S | monitor | ARCH-1 (it holds `jobs/usage/`) | NET, round 5; `jobs/usage/nft_counters.rs`: the sets have no timeout |
| K-21 | Not started: the lifecycle page as a timeline, a 404 page, the guide's chapters as rows | Low | M | ux, second round | the critic's next round | swarm-ux open; the critic did not judge them |
| K-22 | The keep countdown and the agent-waiting banner were styled but never seen live | Low | S | ux, second round | apply mode, or an agent's plan: the critic could not see them either | swarm-ux open; UX "Could not test" |
| O5 | The final look and motion (the critic: 5 of 10, then 5.5) | T2 | L | ux | the critic's next round, round 5: the ux lane's third round is merged | architecture O5; features 14.15 |
| K-33 | One system-log line shows a raw terminal colour code | Low | S |  | a department to confirm it | DOC, seen in passing, not verified |
| K-34 | Address sharing says the connection tracker is "not loaded" while Usage counts its entries | Low | S |  | a department to confirm it | DOC, seen in passing, not verified |
| F-2 | IPv6 through a tunnel (6in4, 6rd) | T3 | M | relay | a public IPv4 address to test on, or O29 | features 1.21; drop-in 8.2 #53 |
| F-22 | The fast path (flow offloading) | T3 | M | firewall, later | a board check (O22) | features 6.20 |
| F-36 | Watch for attacks inside the traffic | T3 | L |  | no decision yet | features 8.24 |
| F-44 | Shaping that follows a line whose speed changes | T3 | M |  | F-81 would show whether it is needed | features 10.10 |
| F-54 | Search and filter the logs | T3 | S | pages | the pages lane | features 11.41 |
| F-56 | Set wick up from the browser the first time | T1 | M | install | SEC's view on who may set the first password (F-55 is merged) | features 12.13 |
| F-86 | A first-start path: the Status page says which three things to do first | T1 | M | networks | F-7 (it is a recipe) | UI, round 4 "not covered"; features 14.26; same root as UI-3's guided path |
| F-57 | A Raspberry Pi out of the box, proven on a Pi | T1 | M | install | a Pi; O30 | features 12.14; swarm-board "Not done"; DOC-2 and NET-8 are what the documents and the Wi-Fi job must say until then |
| F-58 | wick updates itself, with a way back | T1 | M | install | OW-11 | features 12.11 |
| F-59 | A wick image for a router model: the base, a seam for the service manager, plain ways, switch ports, upgrade by image | T1 | L | image | O29, OW-2 | features 2.6, 12.15, 12.16; drop-in 5 to 7 |
| F-60 | Lights that mean something; a reset button that works | T2 | M | image | O29, OW-13 | features 12.19; drop-in 8.1 #19 |
| F-62 | Pages in other languages | T2 | L | pages | the pages lane | features 12.26 |
| F-63 | A USB drive shared at home (a storage package) | T2 | L | hosting | F-89, of which it is the first story; so the hosting study and OW-26 | features 13.1; drop-in 8.1 #6; the owner's A164 opened the earlier decision again |
| F-64 | Certificates and one front door for home services | T3 | L | hosting | the hosting study: it says where a front door for home services stands | features 13.6, 13.7, 9.20; it was the links lane's before A164 |
| F-88 | Hosted services: the owner's own service runs on the router, kept apart from the router's own work | T2 | L | hosting | the hosting study and the owner's answers to it (OW-26); then the architect's third designs; after wave 2's networks and anywhere network | the owner, 2026-12-01 (decision A164): "The local servers should be possible to hold or host personal servers or services", and "how can we separate out the security?"; features 13.8, 13.10, 13.16, 13.20, 13.25 |
| F-89 | Storage: drives, shares, quotas, disk health | T2 | L | hosting | the hosting study and the owner's answers to it (OW-26); then the architect's third designs; after wave 2's networks and anywhere network | the owner (A164): "a router with a space and hosting"; features 13.1, 13.13, 13.17, 13.18, 13.19, 13.21, 13.22; F-63 is its first story |
| F-90 | Add-ons: servers wick itself joins in and supports (a personal VPN, a backup server, a streaming server, others), each offered only where the machine can carry it | T2 | L | hosting | the hosting study and the owner's answers to it (OW-26); then the architect's third designs; after wave 2's networks and anywhere network | the owner (A164), first: "inbuilt servers like the backup server"; later the same day: "So, we can use the proton kind. For a personal VPN, backup server, streaming server or other services. Based on hardware, these can addon the best value as they add direct integration and support." The lead's reading: a short suite that wick joins in and supports. Features 13.2, 13.14, 13.15, 13.26; its personal VPN stands on the tunnel job and the anywhere network |
| F-91 | Known servers: one that already runs at home, which wick knows by name, door, health and reach | T2 | L | hosting | the hosting study and the owner's answers to it (OW-26); then the architect's third designs; after wave 2's networks and anywhere network | the owner (A164): "integrations for the existing home servers"; features 13.23; a name for a service and help choosing how to reach it are built (13.4, 13.5) |
| F-92 | Reach over the owner's own tailnet or mesh, for each service and each person | T2 | L | hosting | the hosting study and the owner's answers to it (OW-26); then the architect's third designs; after wave 2's networks and anywhere network; it stands on the anywhere network (ARCH-5) | the owner (A164): "they can connect to this using their own tailscale or their personal mesh"; features 7.33, 13.24 |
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
| ST-6 | The page `/state` and `/state/<table>`, in the menu beside Lifecycle and Concepts | T3 | M | state | ST-2, ST-4, ST-5 | swarm-architect-2 1.5 and 1.7; under F-83; P-22: the list asks the machine nothing, a machine table at most its one question. OW-24 says whether personal rows show at once; UX-3 (tables that break words) is merged, in Testing |
| ST-7 | `GET /api/state` and `/api/state/<table>` | T3 | S | state | ST-6 | swarm-architect-2 1.7; under F-83; the send limit it waited for is merged (RUN-3, in Testing) |
| ST-8 | The agent tool `state`, the eighth, with scope `read` | T3 | S | state | ST-6; OW-23 | swarm-architect-2 1.5 and 1.7; under F-83; nothing secret, no personal row, no other asker's plan, no journal line |
| ST-9 | The ties: a job page's own state, each stage's state on `/lifecycle`, and `docs/state.md` made from the code | T3 | S | state | ST-6 | swarm-architect-2 1.6 and 1.7; under F-83 |
| F-84 | Two memory scenarios: a small router within the 20 MB budget, and a machine with about 1 GB that is fast | T1 | L | scenarios | its stories: MS-1 and MS-4 to MS-8, with ARCH-16 and ARCH-19; the owner's Q1, Q3, Q5 and Q7 for four of them | the owner's bar; features 12.27, 12.28; swarm-architect-2 2; RUN-4, RUN-5 and O31 are its first numbers |
| MS-1 | The switch: `profile` in `wickd.json` (`small` or `roomy`), the one table of roomy values, and where each value in use came from | T1 | M | scenarios | Q1 | swarm-architect-2 2.2 and 2.9; under F-84; P-25; one line in `main.rs` |
| MS-4 | The rows of the roomy table, switched on one by one: plans, connections, the journal, names, answers; then the small defaults that change | T1 | S | scenarios | MS-1; ARCH-17 for the answers row; Q7 for the backups row | swarm-architect-2 2.3 and 2.9; under F-84; P-26. The mends its other rows waited for are merged, in Testing (RQ-H4, RUN-3, RUN-1, S-1). The numbers are the study's until the owner curates them (Q2, Q4, Q6, Q8, Q9) |
| MS-5 | The password check's cost as two named numbers; a hash made at one cost is checked at the other and replaced at the next correct login | T1 | M | scenarios | Q3; the security department's review | swarm-architect-2 2.6 and 2.9; under F-84; P-31; ARCH-19's third bound |
| MS-6 | Long monitor history, where the owner chooses | T1 | M | scenarios | Q5; ARCH-2 | swarm-architect-2 2.9; under F-84 |
| MS-7 | The gate for both budgets: the ledger, the two memory runs, the crowd | T1 | M | steady, second round | ST-4; MS-1 for the second profile | swarm-architect-2 2.7 and 2.9; under F-84; P-28; the send limit is merged (RUN-3, in Testing) |
| MS-8 | The installer writes the first profile and says why; the System page shows the machine's memory beside the profile in use | T1 | S | install | MS-1 (F-55 is merged) | swarm-architect-2 2.9; under F-84 |
| ARCH-16 | A job's parameters are drawn, taken and checked by hand in 25 jobs; a way's are done by the concept | Low | M | the jobs' sweep | the window in which ARCH-1 and ARCH-4 hold the jobs' folders | ARCH; the architect's MS-2; P-30: it is also where the profile reaches a job's caps |
| F-85 | The code rule: each concept related to the lifecycle, and "no spaghetti" measured in the gate | T3 | L | structure, then the sweeps | its stories: CR-1 and CR-2 are merged (in Testing), and ARCH-14 with them; ARCH-13, ARCH-15 and ARCH-18 are left; K-61 is proposed | the owner's bar; swarm-architect-2 3; the limits are the owner's to move (OW-25) |
| K-61 | The structure test lets a known number that fell grow back to its listed value: a fourth way to fail ("FELL: write the new number") would hold it | T3 | S | structure, second round | the architect's word: it costs a row edit each time a long function shrinks | b2-structure, seen; a proposed story under F-85 |
| K-48 | Which jobs show who is at home is a list in the registry, not a fact each job declares | Low | M | the jobs' sweep | the window in which ARCH-1 and ARCH-4 hold the jobs' folders | b1-door, seen; `registry::SHOWS_PEOPLE`; 17 files' declarations change |
| K-74 | Jobs' own words work against the look: a card's first paragraph is drawn muted in most jobs, some number tiles hold a sentence, and a history's figures are a sentence under its picture | Low | M | the jobs' sweep | the window in which ARCH-1 and ARCH-4 hold the jobs' folders; the history's figures are in `monitor.rs` | b1-ux needs 3 and 7; the rests of UX-8, UX-9 and UX-23 |
| RS-02 | The `unwrap` ban reaches tests, so some tests can pass without testing | Medium | M | standards 1 | the feature waves | research-standards |
| RS-07 | A thin lint table and gate | Low | S | standards 1 | the feature waves | research-standards |
| RS-08 | A test that depends on 5 ms; no test feeds broken input to every parser | Low | M | standards 1 | the feature waves | research-standards; its first half is done: the guard's 5 ms test counts hashes now and reads no clock (the joins lane, `58f5b49`), after the ux builder saw it fail now and then under load |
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
| BB-19 | A field's `kind` is a string for some kinds and a one-key object for others | Low | S | door, second round | the design for BB-L3: it changes what an agent reads | BB, round 5; the rest of BB-L5; `/api/jobs/{id}` and the agent tool `look`; the type is in `core/src/field.rs` |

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
| SEC-1 | An agent that may apply can sinkhole any name for every device, or remove the whole blocklist, with no approval (Medium); seen fixed by SEC in round 5 (in part: what is left is SEC-10) | `1c28700` |
| SEC-2 | A list full of names under a router-needed name makes each blocklist look quadratic (Medium); seen fixed by SEC in round 5 | `1c28700` |
| SEC-3 | An agent can leave SSH keys waiting in Admin access with a zero-step, low-impact plan (Low); seen fixed by SEC in round 5 | `dbd967d` |
| SEC-4 | A DD-WRT backup file can put a working link into the import page (Low); seen fixed by SEC in round 5 | `cb51a6b` |
| SEC-5 | The root helper treats `/var/lib/wick-helper` as one of wick's folders (Low); seen fixed by SEC in round 5 | `1c28700` |
| SEC-6 | The root helper's hostapd check misses options that make hostapd read a file (Low); seen fixed by SEC in round 5 | `1c28700` |
| SEC-7 | Plans are forgotten oldest-first across all callers: four agent imports wipe out the owner's open plan (Low); seen fixed by SEC in round 5 | `daa6919` |
| SEC-8 | MCP `check` runs the auto check up to 60 times a minute, past the monitor's own spacing (Low); seen fixed by SEC in round 5 | `c6490d8` |
| K-1 | An agent that may only look gets the device list and each device's usage with no consent step (Medium); seen fixed by SEC in round 5 (the door's part; the word a token needs is K-58, in Testing) | `c6490d8` |
| NET-1 | A blocklist exemption to a name server at home breaks name lookup for the exempt devices (High); seen fixed by NET in round 5 | `1c28700` |
| NET-2 | Blocklist exemptions are IPv4 only, but the router announces itself as the IPv6 name server (Medium); seen fixed by NET in round 5 (in part: what is left is NET-18) | `1c28700` |
| NET-3 | The monitor cannot see packet loss: a lossy, slow link reports neither a slowdown nor an outage (Medium); seen fixed by NET in round 5 | `eb716bf` |
| NET-4 | An HTTP health check counts a captive portal's redirect (3xx) as up (Medium); seen fixed by NET in round 5 | `eb716bf` |
| NET-5 | Name lookup accepts the router's own home address as its upstream server (Medium); seen fixed by NET in round 5 | `dbd967d` |
| NET-6 | The WireGuard way accepts a listen port that is already in use (Tailscale's 41641, DNS 53) (Medium); seen fixed by NET in round 5 | `dbd967d` |
| NET-7 | The channel planner can rank an off-grid 2.4 GHz channel (3, 4, 8, 9) first and call it the best (Medium); seen fixed by NET in round 5 | `705b380` |
| NET-8 | WPA2+WPA3 (the default) is not checked against the radio's SAE support (a Pi's brcmfmac) (Medium); seen fixed by NET in round 5 | `705b380` |
| NET-9 | Reading a hosts-format list blocks `localhost.localdomain` (Low); seen fixed by NET in round 5 (its mend broke another kind of list: NET-19) | `1c28700` |
| NET-10 | `all.send_redirects=0` does not stop existing interfaces from sending redirects until a reboot (Low); seen fixed by NET in round 5 | `9989354` |
| NET-11 | The SYN flood limit is one global bucket, so one sender can block every new TCP knock (Low); seen fixed by NET in round 5 (IPv6 is counted per address: NET-27) | `9989354` |
| NET-12 | The DD-WRT importer does not keep the DHCP range inside the LAN, and the refusal names the wrong network (Low); seen fixed by NET in round 5 (in part: what is left is NET-25) | `cb51a6b` |
| NET-13 | The importer renames the Wi-Fi but drops its password when the security word is unknown (Low); seen fixed by NET in round 5 | `cb51a6b` |
| NET-14 | Wi-Fi knows only the US channel rules; any other country is refused (High); seen fixed by NET in round 5 | `705b380` |
| F-10 | The Wi-Fi's country (T1); seen fixed by NET in round 5 | `705b380` |
| F-12 | A code to scan to join the Wi-Fi (T2); seen fixed by NET in round 5 (a WPA3-only code lacks `R:1`: NET-29) | `705b380` |
| F-18 | Other name records (CNAME, MX, SRV, TXT) (T3); seen fixed by NET in round 5 (two gaps against the RFCs: NET-26) | `dbd967d` |
| F-20 | A public name: more providers, a custom address, an IPv6 record (T2); seen fixed by NET in round 5 (new with it: NET-22 and NET-23; its curl file: SEC-9, SEC-11) | `2aed58c` |
| F-21 | A door only for chosen senders (T2); seen fixed by NET in round 5 (read in the code: the lab refuses every door in shared mode (NW3-01)) | `9989354` |
| F-31 | Ad block: add a list by its address (T2); seen fixed by NET in round 5 (what a name resolves to: SEC-15) | `8e71689` |
| F-32 | Ad block: pause for a while (T1); seen fixed by NET in round 5 (the board says how nft reads the pause's number) | `1c28700` |
| F-35 | A switch for security fixes that install by themselves (T1); seen fixed by NET in round 5 (SEC read its helper check and found it sound) | `2aed58c` |
| K-2 | The dnsmasq checker does not know `log-queries` (Low); seen fixed by NET in round 5 | `1c28700` |
| K-5 | One home for the Wi-Fi width rule (Low); seen fixed by NET in round 5 | `705b380` |
| LN-2 | Changing only the home network's size warns that the router moves (Low); seen fixed by NET in round 5 | `dbd967d` |
| LN-4 | Name lookup shows "off" right above "On (on by default)" (Low); seen fixed by NET in round 5 | `dbd967d` |
| LN-5 | The lab says SSH's server is "not installed" while it listens (Low); seen fixed by NET in round 5 | `dbd967d` |
| LN-6 | The lab cannot plan shaping or try a backup (Low); seen fixed by NET in round 5 | `dbd967d` |
| S-2 | The table that lets chosen devices skip the blocklist is not loaded at boot (Medium); seen fixed by NET in round 5 | `1c28700` |
| DOC-1 | The gatekeeper chapter swaps two defaults: it says pings from the internet are off (they are answered) (High); seen fixed by DOC in round 5 | `9989354` |
| DOC-2 | "Out of the box on a Raspberry Pi" leaves out two things: the first guard cuts off SSH, and a Pi 4 or older has no HTTPS (High); seen fixed by DOC in round 5 (the step it added is wrong: DOC-22) | `38dd69b` |
| DOC-3 | Two lab steps in the kids' course fail as written (lesson 15 step 2, lesson 4 step 2) (High); seen fixed by DOC in round 5 | `38dd69b` |
| DOC-4 | "Five MCP tools" and the token scopes are wrong in six documents (Medium); seen fixed by DOC in round 5 (in part: what is left is DOC-25) | `38dd69b` |
| DOC-5 | "Default" means two things: `concepts.md` says off where the router starts on (Medium); seen fixed by DOC in round 5 | `38dd69b` |
| DOC-6 | "28 jobs", "40 ways" and "247 options" are stale in about 35 places (Medium); seen fixed by DOC in round 5 | `38dd69b` |
| DOC-7 | The binary size, its budget and the test counts are stale and disagree between pages (Medium); seen fixed by DOC in round 5 | `38dd69b` |
| DOC-8 | The README's "What is verified" is from batch 5, and the parity percentages disagree between five pages (Medium); seen fixed by DOC in round 5 | `38dd69b` |
| DOC-10 | Lesson 9 cites the wrong RFC sections; lesson 11 misstates the IPv6 notation (Medium); seen fixed by DOC in round 5 | `38dd69b` |
| DOC-11 | Lessons 4, 5, 11 and 15 describe older pages (Low); seen fixed by DOC in round 5 | `38dd69b` |
| DOC-12 | The course quotes code that changed (Low); seen fixed by DOC in round 5 | `38dd69b` |
| DOC-13 | Seven names in the docs point at code that is gone (Low); seen fixed by DOC in round 5 (in part: what is left is DOC-27) | `38dd69b` |
| DOC-14 | `writing-a-job.md` section 14 leaves out `registry::AREAS`, which the tests require (Low); seen fixed by DOC in round 5 | `38dd69b` |
| DOC-15 | The engineer's README says every bold word is in the glossary; 38 are not (Low); seen fixed by DOC in round 5 | `38dd69b` |
| DOC-17 | Small contradictions in manual chapters (usage refresh, Wi-Fi impact, the power command) (Low); seen fixed by DOC in round 5 | `38dd69b` |
| DOC-18 | Drop-in and comparison details: a recovery file's name, program counts, unmarked claims (Low); seen fixed by DOC in round 5 | `38dd69b` |
| DOC-19 | Lessons 1, 6 and 9 use words before defining them (Low); seen fixed by DOC in round 5 (in part: what is left is DOC-31) | `38dd69b` |
| DOC-21 | About 24 manual chapters say their job measures nothing, while every job reports numbers (Medium); seen fixed by DOC in round 5 | `38dd69b` |
| LN-1 | The road rules chapter says Tailscale has five rules; the recordings show four (Low); seen fixed by DOC in round 5 | `38dd69b` |
| K-7 | Documents still say 28 jobs (26 lines in 13 files); the registry holds 29 (Low); seen fixed by DOC in round 5 | `38dd69b` |
| K-8 | Glossary rows proposed and never added (ux 4, compare 3, web 6) (Low); seen fixed by DOC in round 5 | `38dd69b` |
| K-9 | A manual chapter "Moving from DD-WRT" (Low); seen fixed by DOC and UI in round 5 | `38dd69b` |
| K-10 | A page for children on what flashing is (Low); seen fixed by DOC in round 5 | `38dd69b` |
| UI-1 | Turning on ad block with the first list (StevenBlack) is refused with the default limits (High); seen fixed by UI in round 5 | `1c28700` |
| UI-2 | The Apply result is a POST page: reload, a double click and the keep timer's reload say "Not done" (High); seen fixed by UI in round 5 | `cb51a6b` |
| UI-4 | On the laptop showcase the gatekeeper, port forwarding and backup tasks cannot be finished (Medium); seen fixed by UI in round 5 (in part: what is left is UI-21) | `dbd967d` |
| UI-5 | Bringing back a backup from a file answers about "the backup pasted", with a parser message (Medium); seen fixed by UI in round 5 | `cb51a6b` |
| UI-6 | The Backup page sends people to a control that does not exist (Medium); seen fixed by UI in round 5 | `cb51a6b` |
| UI-7 | Contrast below AA in the skins: Side menu green badges 2.98:1, Tabs tab names 4.43:1 (Medium); seen fixed by UI in round 5 | `16ff8a0` |
| UI-8 | Tabs and Side menu header controls are 16 to 22 px tall on a phone (Medium); seen fixed by UI in round 5 (the skins' small targets on a phone: UI-24) | `16ff8a0` |
| UI-9 | A Wi-Fi password change is missing from the plan's "What changes" table (Medium); seen fixed by UI in round 5 | `daa6919`, `cb51a6b`, `c6490d8` |
| UI-10 | Ad block says "Kept" while nothing is blocked; a second Apply is needed (Medium); seen fixed by UI in round 5 (a warning that is no step: UI-28) | `1c28700`, `521ce78` |
| UI-11 | After logging in, the page asked for is lost; logging out says nothing (Low); seen fixed by UI in round 5 | `cb51a6b`, `c6490d8` |
| UI-12 | DD-WRT import: "6 job(s) have a plan" when 5 have only problems; Back loses the pasted text (Low); seen fixed by UI in round 5 (in part: what is left is UI-27) | `cb51a6b`, `c6490d8` |
| UI-13 | "On this page" on Wireless network has three links all named "Settings" (Low); seen fixed by UI in round 5 | `705b380` |
| UI-15 | The "Layout and theme" sheet does not close with Escape (Low); seen fixed by UI in round 5 | `16ff8a0` |
| UI-19 | After the owner turns a plan down, the agent is told the plan was "applied, replaced or too old" (Low); seen fixed by UI in round 5 | `c6490d8` |
| UI-20 | "How a change happens" is 27 px wider than a 390 px phone (Low); seen fixed by UI in round 5 | `16ff8a0` |
| K-12 | Tabs › Security › Firewall opens the whole Gatekeeper page, not its settings (Low); seen fixed by UI in round 5 | `c847705` |
| K-20 | A tunnel's new-end page ignores the chosen theme (Low); seen fixed by UI in round 5 | `c847705` |
| BB-1 | A client that never reads its answer keeps the connection for good; a few home devices hang the pages and MCP for everyone (High); seen fixed by BB in round 5 (in part: what is left is BB-14) | `61805ed` |
| BB-2 | The global login bucket lets a stranger on the home network keep the owner from logging in (Medium); seen fixed by BB and SEC in round 5 | `c6490d8` |
| BB-3 | "Check now" has no spacing: 200 presses ran 186 full auto checks in one second (Medium); seen fixed by BB in round 5 | `c6490d8` |
| BB-4 | HEAD answers 405 on every page, static file and API path (Low); seen fixed by BB in round 5 | `61805ed` |
| BB-5 | A long address is answered 431 "too many header lines" instead of 414 (Low); seen fixed by BB in round 5 (in part: what is left is BB-15) | `61805ed` |
| BB-6 | A GET with an `Upgrade` header waits 5 s and is answered 408 (Low); seen fixed by BB in round 5 | `61805ed` |
| BB-8 | The login form's token can be used again after a successful login (Low); seen fixed by BB in round 5 | `cb51a6b` |
| BB-9 | A POST with no `Origin` and a foreign `Referer` is accepted (Low); seen fixed by BB in round 5 | `c6490d8` |
| BB-10 | "Not done" answers (second Apply, second Keep, late Keep, stale plan) come back 200 OK (Low); seen fixed by BB in round 5 | `cb51a6b` |
| BB-11 | The importer's refusal of a non-multipart post sends people to the backup page (Low); seen fixed by BB in round 5 | `cb51a6b` |
| BB-12 | The self-made TLS certificate is valid from 1975 to 4096 and has no key-usage limits (Low); seen fixed by BB in round 5 | `c6490d8` |
| BB-H1 | One agent call takes 20 MB that never comes back (the password hash is run for every token call) (High); seen fixed by BB and SEC in round 5 | `c6490d8` |
| BB-M1 | Fields of the way not in use accept anything, silently (Medium); seen fixed by BB in round 5 (in part: what is left is BB-16) | `daa6919` |
| BB-M2 | A hidden 16 KiB cap per value makes the stated limits unreachable (Medium); seen fixed by BB in round 5 | `c847705` |
| BB-M3 | An agent's problem sentence is cut at 300 characters, mid-word (Medium); seen fixed by BB in round 5 | `c6490d8` |
| BB-M4 | A "change undone" banner stays after later changes were kept (Medium); seen fixed by BB in round 5 | `cb51a6b` |
| BB-M5 | A look-only agent can fill the journal so wrong passwords are no longer written (Medium); seen fixed by BB in round 5 | `c6490d8` |
| BB-L2 | Wrong JSON types are taken instead of refused (`true` becomes "on") (Low); seen fixed by BB in round 5 | `c6490d8` |
| BB-L4 | Errors come in five shapes (Low); seen fixed by BB in round 5 (in part: what is left is BB-15) | `521ce78`, `c847705`, `2fe3ce8` |
| BB-L5 | One field name means two things in the agent's answers (Low); seen fixed by BB in round 5 (in part: what is left is BB-19) | `c6490d8` |
| BB-L6 | Units glued on: "from 1 to 32765 priority" (Low); seen fixed by BB in round 5 | `c847705` |
| BB-L7 | Some refusals give a misleading reason (Low); seen fixed by BB in round 5 | `c6490d8`, `521ce78`, `c847705`, `2fe3ce8` |
| BB-L9 | Journal lines end "refused: " with no reason (Low); seen fixed by BB in round 5 | `c6490d8` |
| BB-L10 | Apply answers its own POST (the last of a list of small items) (Low); seen fixed by BB in round 5 | `cb51a6b` |

## Won't do

Decided against, with the reason. Do not file these again; argue with the reason instead.

| id | What | Why |
|---|---|---|
| F-42 | Wake packets passed on from another network | the router's own page already wakes a device on whichever network it is on, so nothing needs passing on (swarm-architect 3.1) |
| BB3-01 | `Host: localhost:<port>` is accepted | only on a loopback listener from a loopback peer; pinned by a test in round 3 |
| BB3-02 | The pause after wrong passwords from one address holds out an owner who shares that address | by decision A110: it is temporary and counted before hashing, and the owner can log in from another address. BB-2, the global bucket, is a different thing and is open |

[features.md](features.md) carries each of these rows, and the seven rows still marked †
(decided against earlier, and asked about again in OW-12 and OW-13). Five rows left this table
on 2026-12-01, when the owner put storage and hosting in scope (decision A164): a drive shared
at home (13.1), films and music (13.2), a web server (13.8), apps and containers (13.10) and a
home service shown to the tailnet (7.33, its first half). They are planned now and wait for
the hosting study (OW-26):

| What | Why | Decided in | Features |
|---|---|---|---|
| Apps opening doors by themselves (UPnP, NAT-PMP, PCP); port triggering | any device at home, malware too, could open a door to itself | standard A-07; parity 2.1 rows 35, 36 | 6.9, 6.10 |
| A list of devices that may join the Wi-Fi; one-button pairing | a hardware address is easy to copy; the WPS PIN can be guessed | standard K-04, G-06 | 4.23, 4.24 |
| A login server on the router (FreeRADIUS) | a server belongs elsewhere; Wi-Fi to an outside server is built | parity 2.1 row 19 | 4.22 |
| Old dial-in kinds and old tunnels (PPTP, L2TP, PPPoA, SoftEther, EoIP, GRE, VXLAN); IPsec for now | old, or with broken encryption; WireGuard and Tailscale do the job | parity 2.1 rows 1, 8, 21 | 1.12, 7.11, 7.12 |
| Tailscale's Funnel; Tailscale's own SSH | a door to the internet the gatekeeper would not see, which A164 keeps closed (hosting opens no door to the internet); logins handed past the SSH rules on Admin access | swarm-architect 2.8 (A86, A94); A164 | 7.33 (its internet half), 7.34 |
| A mobile modem | no modem to test with; a wrong SIM PIN tried again locks the SIM | parity 1.29 #6 | 1.9 |
| Joined cables; a login on cable ports | it takes both ports and a special switch; rare at home | parity, home-network; 2.1 row 7 | 2.7, 2.9 |
| A sign-in page for guests | the wall gives the safety; a portal adds a login | parity 3.3 #87 | 3.15 |
| Raw rule text, scripts, a raw crontab, kernel switches by hand, Telnet | every change is a plan of declared commands | standard P-01, P-03; parity 1.28 | 6.21, 12.22, 12.23, 12.24 |
| Filters by keyword or URL; a proxy that strips ads | blind to HTTPS unless it breaks it | parity, access-rules and blocklist | 6.25, 8.20 |
| A speed test | tens of megabytes to a stranger's server | parity 3.3 #107 | 10.3 |
| Flow records sent out; packet capture | the finest-grained personal data the router has, sent away; a shell's job | parity, usage and diagnostics; swarm-architect 4.8 | 11.48, 11.49 |
| A second router standing by | one board | parity 1.28 spare-router | 12.25 |
| A login line passed through, or served | a provider's job | parity 1.28 dial-in-server | 9.19 |
| A shared printer, Tor and proxies, a company's tunnel, the provider managing the router | not a router's job in this package; TR-069 hands control away | parity 1.28 | 13.3, 13.9, 13.11, 13.12 |

Out of reach, so not tickets either: a DSL modem inside the router (1.13); routers with closed
Wi-Fi drivers, 4 MB of flash or MIPS processors (12.17).

---

## Lanes and order

A lane is the work one builder owns, in its own worktree and branch. Two lanes never own the
same file. The shared files take **added lines only**: `registry.rs`, `jobs/mod.rs`,
`programs/mod.rs`, the three layout files, `GLOSSARY.md`, the fixtures README. `simulated.rs`
is one of them too, except while the machine lane holds it wholly.

**How many side by side.** Six by rule. While Highs were open the lead ran nine in wave 1.
None runs at this moment: the joins lane merged at `2fe3ce8`, and nine are cut to start
("The lanes that start now"). Four new Highs are in them (SEC-9, BB-13, DOC-22, DOC-23), so
the lead may run all nine.

The order: what is Critical or High first; then what the owner named; then the standards pass,
with renames last because they touch every file.

**Since `c81df48` the gate holds the code rule.** A lane that merges `dev/firmware` runs
`cargo test -p wickd structure`. NEW and GREW name the file, the line, the rule and what to
do; DONE asks for a row to be deleted. One number stands exactly at its limit: 500 lines sit
in a block of 8 lines or more that is written twice. One more copy anywhere fails the gate,
until ARCH-18 mends its four pairs. Since `8044c34` the gate also refuses a tracked file that
still holds the markers of a merge conflict (its step 0c): `GLOSSARY.md` carried three such
lines through five gates before a builder saw them.

### Wave 1: all nine lanes merged

Each lane's record is `docs/judging/b1-<lane>.md`.

| Lane | Merged at | What is left of its tickets, and where it went |
|---|---|---|
| docs | `38dd69b` | nothing. Its second round: K-39, K-53 |
| firewall | `9989354`, `c268dcd` | UI-16, never started: its code is in other lanes' files (pages) |
| lifecycle | `daa6919` | the rest of RQ-M3, with ARCH-3 |
| shield | `1c28700`, `8e71689` (its second pass: S-1, F-31) | the rest of SEC-1 (a field kind in core: pages). The rest of UI-10 merged with the rest lane |
| wifi | `705b380` | nothing |
| flow | `cb51a6b` | nothing: UI-4's backup third merged with the machine lane |
| door | `c6490d8` | BB-L3's `outputSchema` (a design first); nothing else: what the rest lane left of BB-L4 and K-27, and the word a token needs to see who is at home (K-58), merged with the joins lane |
| steady | `61805ed` | BB-7 (a decision: the lead's number); RUN-4 and RUN-5 (the board); `Reading::Microseconds` (K-63) merged with the joins lane, RUN-7 with the rest lane; the web server's own refusals (BB-L4's rest) are for its second round |
| ux | `16ff8a0` (its third round) | UX-1 in part (High: the critic judges what is left in round 5); the rests of UX-20, UX-23 and UX-24; UI-14, not done, because every word is in another lane's file; a short name for the fourth tool (K-73); the jobs' own words (K-74). Its files are free: `server/src/style.css`, `html.rs`, `graphs.rs`, `pictures.rs`; `core/src/screen.rs`, `node.rs`, `theme.rs`; the skins |

### Wave 1b: four lanes merged

Their records are `docs/judging/b2-<lane>.md`.

| Lane | Merged at | What it did | What is left, and where it went |
|---|---|---|---|
| machine | `dbd967d` | NET-5, UI-4, NET-6, PC-1, SEC-3, LN-2, LN-4, LN-5, LN-6, RQ-L1, F-18, and RUN-11's constant. The lead made its needs at the merge: the helper's checker knows the four record options, `main.rs` hands the lab its settings folder, `firewall.rs` no longer hands the SSH door's number on, and the tunnel chapter, lesson 7 and the comparison say the new truth | nothing: a server test of UI-4's walk (K-64) merged with the joins lane, and what the lab still pretends is on every page (K-65, the ux lane) |
| health | `eb716bf` | NET-3, NET-4, the health tick's journal lines as talk; NET-17 in part (each check's jitter) | delay while the line is busy (NET-17 with F-81, the monitor lane); the words for a lossy link merged with the ux and joins lanes (K-59) |
| rest | `521ce78` | the proposal line as talk (RUN-1), RUN-7, UI-10, BB-L7, a typed ending for every plan (RQ-M5), the import's impact words (K-44) | K-1's rest (K-58), K-27's rest, BB-L4's rest and `Reading::Microseconds` (K-63) merged with the joins and pages lanes; one place of RQ-M5 is left, the count in `main.rs` over `boot::apply_kept`'s sentences (with ARCH-3) |
| structure | `c81df48` | CR-1 (the structure test: nine numbers held in the gate), CR-5 (ARCH-14: no circle left in core or the router package) and CR-2. The lead numbered its rule: A161, A162, A163 | the server's circle of 26 (ARCH-13); K-55 and K-60 for three rows that had no ticket; K-61, proposed |

### The third part: four lanes merged

| Lane | Branch | Tickets | Files |
|---|---|---|---|
| install, merged `c74dc8f` | `dev/b3-install` | F-55: `wickd install` shows the steps as a plan, `--apply` takes them, a second run upgrades. Nothing ran on Linux. Its record ([b3-install](../judging/b3-install.md)) proposes `wickd uninstall`: F-87 | new `server/src/install.rs`; `cli.rs`; one arm in `main.rs`. Free again |
| links, merged `2aed58c` | `dev/b3-links` | K-4, F-35, and F-20 in part: any dyndns2 server, an update address of the owner's own, an IPv6 record. Its record is [b3-links](../judging/b3-links.md). Left: Cloudflare (F-93), an address written into the request (K-72), a refusal by status alone (K-69), one rule written twice (K-68) | `jobs/hosting/`, `jobs/software/`; `programs/apt.rs`; one arm of the helper's checker. Free again |
| pages, its first half merged `c847705` | `dev/b3-pages` | BB-M2, BB-L6, K-20, K-12; and BB-L4's and BB-L7's refusals in `new_end.rs`. Its record is [b3-pages](../judging/b3-pages.md). Left: five places outside core that still write a range themselves (K-68), the documents that still name the old cap (K-69), one stated limit no request can carry (K-70) | `core/src/field.rs`, `parameter.rs`; `server/src/new_end.rs`; one item in `layouts/tabs.json`; two new test files. Free again |
| joins, merged `2fe3ce8` | `dev/b3-joins` | what the merged lanes left in each other's files: the word a token needs to see who is at home (K-58), the import's length (K-27), every refusal in its asker's shape (BB-L4, BB-L7; decision A174), `Reading::Microseconds` (K-63), UI-4's server test (K-64), the Status card's words for a lossy link (K-59), the pages builder's needs 3 to 8 (K-70 among them), one home for the admin-name rule (K-68), and the guard's 5 ms test, which counts hashes now. Its record is [b3-joins](../judging/b3-joins.md). Left: the web server's own refusals in `steady.rs` (BB-L4's rest), a value per job from `boot::apply_kept` (RQ-M5's last place, with ARCH-3), the answer-time graph's rounding (K-75) | `server/src/guard.rs`, `backups.rs`, `monitor.rs`, and lines in `steady.rs`, `main.rs`, `cli.rs`, `handler_tests.rs`, `core/src/metric.rs`, `net.rs`. Free again |

The ux lane took three asks with its merge: the lab's "what it pretends" line (K-65), the
pages builder's needs 1 and 2, and the timeline's lane for a lossy link (half of K-59).

The gates. At `c81df48`: 1,910 tests, the board binary 8,102,376 bytes. At `16ff8a0`, the
build round 5 tests: 2,017 tests, 8,301,344 bytes (69 % of the budget). The joins lane's own
gate, on its branch with everything merged in: 2,026 tests, 8,305,496 bytes; the lead's gate
at `2fe3ce8` was running when this page was written.

### The lanes that start now

Nine, cut so that no file has two owners. The lead's brief to each builder holds; this is
its short form. Three came with round 5's files, after the other six were planned: helper,
shield and docs. A High goes first.

| Lane | Tickets, in order | Files it owns | Where it meets another lane |
|---|---|---|---|
| **helper** (new) | **SEC-9** (High); SEC-11; NET-23; SEC-12 with SEC-13, SEC-14; K-69; SEC-17 | `server/src/helper_content.rs`, `helper.rs`, `helper_files.rs`, `server/systemd/`, `server/src/install.rs`; `jobs/hosting/`, `programs/curl.rs`; the build's settings for SEC-17 | nobody. SEC-9 and SEC-11 are proved end to end only on the board |
| **ARCH-1** | ARCH-18's two pairs in its folders, first; ARCH-1; UI-14's two words in the gatekeeper; UI-25's sentence in admin access | new `packages/router/src/networks.rs`; `programs/dnsmasq.rs`, `nmcli.rs`, `hostapd.rs`; fourteen job folders: access rules, address pool, address sharing, admin access, gatekeeper, guest network, home network, IPv6, name lookup, road map, time server, tunnel, usage, wireless network | shield's round, in one file (`jobs/blocklist/dnsmasq_hosts.rs`): shield merges first, ARCH-1 does that file last. No server file |
| **lifecycle, second round** | UI-14's one line; K-11; ARCH-17, with K-56 and then W-3; ARCH-3, with the rest of RQ-M3 and RQ-M5's last place; ARCH-12, then K-72; W-4, K-52, K-71 with UI-28; BB-16 | `server/src/lifecycle.rs`, `lifecycle/`, `boot.rs`, `schedule.rs`, `look.rs`; `packages/router/src/concept.rs`, `applier.rs`; `core/src/keep.rs`, `job.rs`, `plan.rs` | it turns round ARCH-13's three uses in its own files (`lifecycle.rs:919`, `:963`; `lifecycle.rs:89` with `schedule.rs:49`). In steady's files it changes the caller of `apply_kept` (`main.rs:604-622`) and two calls (`health.rs:105`, `listen.rs:79`); in the pages lane's, one (`new_end.rs:159`) |
| **steady, second round** | first part: **BB-13** (High), BB-14; then small mends: K-41, BB-15 (with it BB-L4's rest), K-38, UX-20's rest, K-74's part in the monitor, UX-24's rest, K-47, K-37's layout part, K-75, UI-26, UI-27, BB-7 once it has its number. Second part: ARCH-13 with ARCH-9; ST-4; MS-7; beside them K-40 | `server/src/main.rs`, a new file for `Wick`, new `state.rs`, `config.rs`, `steady.rs`, `listen.rs`, `load.rs`, `web_tests.rs`, `places.rs`, `pages.rs`, `monitor.rs`, `pictures.rs`, `graphs.rs`, `health.rs`, `auto_check.rs`, `account.rs`, `backups.rs`, `dropin.rs`, `guard.rs`; `jobs/health_checks/drops.rs` | it changes the path of `Wick` in the pages lane's `concepts.rs` and `new_end.rs`, and of `asset_url` on four lines of `html.rs`. ST-4 adds one function at the end of `lifecycle.rs` and `schedule.rs`, after ARCH-17 |
| **pages, second half** | UI-22, UI-23, UI-24 (round 5's Mediums); K-42; K-73; UX-23's rest; UI-14's label; K-37's two parts in core; BB-L1, BB-L8; UI-16; UI-30; K-23 with ARCH-8; K-13; ARCH-10 last | `server/src/html.rs`, `style.css`, `base.css`, `text.rs`, `new_end.rs`, `concepts.rs`, `skins/`; `core/src/field.rs`, `parameter.rs`, `screen.rs`, `node.rs`, `theme.rs`; `jobs/door_forwarding/` for UI-16 | K-13 adds one method to `impl Skin` in `look.rs` (lifecycle's). ARCH-10 ends the use `html.rs:53` with `look.rs:41` |
| **shield, second round** (new) | NET-19; SEC-10; NET-18; NET-21; SEC-15; F-34 | `jobs/blocklist/` | ARCH-1, as above; lifecycle adds the blocklist's answer for K-71 after it merges |
| **docs, second round** (new) | **DOC-22**, **DOC-23** (High); DOC-24 with K-67; DOC-25; K-39; DOC-30, DOC-31, DOC-32; K-53; DOC-26 after ARCH-13 | `docs/boards/`, `docs/learn/`, `docs/engineering/`, `docs/dropin/`, `README.md`, and the chapters of jobs no other lane holds | a chapter of a job another lane holds: only the lines its tickets name (`docs/manual/traffic-shaping.md:118-121`, `gatekeeper.md:554`, `:562-564`). One comment in `mcp.rs:278`. `architecture.md` is the lead's |
| **roads and pairs** (small) | ARCH-18's other two pairs; NET-20; NET-28 | `jobs/traffic_shaping/`, `jobs/uplink/`, `jobs/load_balancing/` | nobody |
| **ST-1** (small) | ST-1 | new `core/src/state.rs`; one added line in `core/src/lib.rs` | nobody. ST-4 and ST-2 wait for it |

Three rules keep the cut whole. **A moved name**: a lane that moves or renames a thing other
files name, or changes a function's signature, changes those other files itself: only the
path, the name or the call on that line, in one last commit after merging `dev/firmware`,
listed in its record. That is how `Wick` leaves `main.rs`, which 17 files name. **Anything
else** in another lane's file is a need in the record. **In `structure.rs`** a lane deletes
the rows of `KNOWN` it mends and changes no rule (SEC-16 and K-61 do: structure's second
round).

Two tickets changed lane because the code is in another lane's file: K-11 (the "(hidden)"
rows are made in `lifecycle.rs`) and the layout part of K-37 (`pages.rs`). One is no longer
needed: the field kind in core that SEC-1's rest asked for (SEC-10 is mended inside the
blocklist). One was found mended: K-25, in Testing.

**The ux builder's seven needs**, by file: the short name is the pages lane's (K-73); the
swatches, the tiles and the titles are in steady's files (UX-20's rest, K-74's part,
UX-24's rest); the assertion is the pages lane's (UX-23's rest); UI-14's words are in three
lanes; and the seventh, the jobs' own paragraphs and tile values, fits no lane that starts
now: fifteen of the job folders are ARCH-1's, and the jobs' sweep renames the same page
functions (ARCH-18). It stays K-74, in the sweep.

### What the builders asked of others

Every "Needs from others", "Seen for other lanes or the architect" and proposal in the
seventeen records was read: wave 1's nine, wave 1b's four, and the install, pages, links and joins lanes'. What another
lane had already done is not listed (the firewall, wifi and shield lanes did the documents
builder's needs; the flow and door lanes did the lifecycle builder's; the lead mended
`architecture.md` and `GLOSSARY.md`, and made the machine builder's needs at its merge; the
health lane wrote its tick's lines as talk; `answer_send_seconds` is in the list of
parameters). The rest became tickets, each checked in the code or on the running program:

| Ticket | What | From | Lane that holds the file | Column |
|---|---|---|---|---|
| K-41 | pictures are drawn while the monitor's lock is held, and the channel map runs `iw` there | wifi | steady, second round (`monitor.rs`), first in its first part | Ready |
| BB-7 | refuse a chunked request body with 411 | steady (its P-2) | steady, second round (`steady.rs`), once the lead numbers the decision | Ready |
| K-42 | "On this page" repeats a heading | wifi | pages, second half (`core/src/screen.rs`) | Ready |
| K-43 | the importer leaves out doors for chosen senders and the country | firewall, wifi | none: flow, second round (`packages/router/src/dropin/`) | Ready |
| K-44 | the import says "High" where the tools say `high` | door | mended by the rest lane | Testing |
| K-45 | two comments that are no longer true | door, the architect | door, second round (`mcp.rs`); one line is shield's (`helper.rs`) | Ready |
| K-46 | a bad pasted backup gets two problems | flow | none: flow, second round (`jobs/backup/`) | Ready |
| K-47 | three small costs: the layout copied, the chain check kept twice, 29 jobs built to find one | lifecycle, door | steady, second round (`pages.rs`); its third part is a changed function in the shared `registry.rs` | Ready |
| K-48 | which jobs show who is at home is a list in the registry | door | the jobs' sweep | Backlog |
| K-49 | one parsed ruleset is still 265 KB | firewall | standards 2 (`programs/nft.rs`) | Backlog |
| K-50 | the gatekeeper's reader of its own table, and a set after a chain | firewall | networks (`jobs/gatekeeper/`) | Backlog |
| SEC-15 (was K-51) | a list of your own may resolve to the router or a home device | shield; the security department filed it in round 5 | shield, second round | Ready |
| K-52 | the older test that keeps the server out of the jobs never reads `main.rs` | shield | lifecycle, second round (`boot.rs`) | Ready |
| K-53 | glossary rows proposed and not added, or to be folded | steady, health | docs, second round | Ready |
| K-54 | two names drawn on top of each other on the channel map | wifi | none: wifi, second round, after ARCH-1 | Ready |
| K-55 | a job's folder reads a file by itself and names the machine | wifi, structure | none: wifi, second round, after ARCH-17 | Backlog |
| K-56 | a timetable's target jobs are planned from an old look | the architect | lifecycle, second round | Backlog |
| K-57 | no rule says in which order the locks are taken | the architect | steady, second round, after it is measured | Backlog |
| K-58 | no token can be given the owner's word: the form has no box, `wickd token` no `--people` | door, rest | mended by the joins lane | Testing |
| K-59 | loss is told as a slowdown, and has no lane of its own on the timeline | health | mended by the ux and joins lanes | Testing |
| K-60 | the health checks job reads the clock itself | structure | with ARCH-2, which moves the code | Backlog |
| K-61 | a fourth way for the structure test to fail: a number that fell may not grow back | structure | structure, second round, on the architect's word | Backlog |
| K-62 | `architecture.md` names the old home of a way's declared types | structure | the lead | Ready |
| K-63 | `Reading::Microseconds`: an answer under 1 ms reads as 1 ms | steady, rest | mended by the joins lane; the graph's rounding is K-75 | Testing |
| K-64 | no server test walks UI-4's check on the lab | machine | mended by the joins lane | Testing |
| K-65 | the lab says on no page what it still pretends | machine | mended by the ux lane | Testing |
| K-66 | a form saved unchanged still plans a step, on a router where wick has written nothing | rest | none: machine, second round; its half in name lookup waits for ARCH-1 | Ready |
| K-67 | nothing in the engineer's manual or the course points at `wickd install`; two more lines of documents | install | docs, second round | Ready |
| K-68 | one rule written twice, in name lookup and in hosting | links | mended by the joins lane | Testing |
| K-69 | a refusal by status alone does not stop a public name's updates | links (its P-4) | helper (it holds `jobs/hosting/` for SEC-9) | Ready |
| K-70 | the Backup form states a limit no request can carry | pages (its need 8) | mended by the joins lane, by the field's words | Testing |
| K-71 | a job cannot say its next step as a value | rest (its P-2) | lifecycle, second round; one function in `core/src/job.rs` | Ready |
| K-72 | an approval binds a file by its whole text, so a request cannot carry a changing address | links (its P-2) | lifecycle, second round, after ARCH-12 | Backlog |
| F-93 | a public name kept at Cloudflare | links (its P-3) | none: links, second round, after K-72 | Backlog |
| K-73 | the fourth tool needs a short name for the phone's tab bar | ux (its P-1) | pages, second half, once the name is given; the planner proposes "Lifecycle" | Ready |
| K-74 | jobs' own words work against the look: muted first paragraphs, sentences in number tiles, a history's figures as a sentence | ux | the jobs' sweep; one part in `monitor.rs` | Backlog |
| F-87 | `wickd uninstall` | install (its proposed ticket) | install, second round, after the helper lane leaves `install.rs` | Ready |
| K-75 | the answer-time graph still rounds each time up to a whole millisecond | joins | steady, second round (`steady.rs`) | Ready |

Needs that an existing ticket already carries: the firewall builder's three changes for UI-16;
the lifecycle builder's two places outside a plan and the steady builder's typed `apply_kept`
(RQ-M3 and RQ-M5, with ARCH-3); the shield builder's field kind (SEC-1) and next-step sentence
(UI-10); the door builder's output schemas (BB-L3); the documents builder's course test (K-39);
the wifi builder's notes for an automatic channel and a second radio (NET-15, NET-16); the
health builder's design for delay while the line is busy (NET-17, F-81); the structure
builder's notes that the server's circle is one of 22 modules now (ARCH-13), that the sizes
are 14 functions, 4 files and 9 nestings (ARCH-15), that two tests say the same thing (ARCH-3),
and that ARCH-18 should move up; the rest builder's four files of plain refusals (BB-L4)
and the length check that still refuses a big import (K-27); the ux builder's exact changes
for UI-14, its swatches and badges in the monitor's list (UX-20), one assertion for a tile's
name (UX-23), two titles to take out of a card (UX-24), and its note that the 5 ms test in the
guard fails now and then (RS-08: mended by the joins lane); the joins builder's two: the web
server's own refusals in the asker's shape (BB-L4's rest), and a value per job from
`boot::apply_kept` (RQ-M5's last place, with ARCH-3).

**Files nobody holds after this cut.** Free for a second round when a place opens.

| File or folder | What waits in it | Its lane |
|---|---|---|
| `packages/router/src/dropin/`, `jobs/backup/` | K-43, NET-25, K-46, UI-29; F-61, K-28 | flow, second round |
| `jobs/devices/`, the rest of `jobs/health_checks/` | UI-17 with F-82; F-53; half of K-66; K-60 with ARCH-2 | health, second round |
| `jobs/software/`, `jobs/system/`, `jobs/schedules/`, `jobs/diagnostics/`, `jobs/board/`, `jobs/road_rules/` | nothing on the board | none needed |
| `server/src/mcp.rs`, `api.rs` | K-35, K-45, BB-18, F-65; a design for BB-L3 and BB-19 | door, second round |
| `server/src/cli.rs` | F-87, MS-8, F-56 (with `install.rs`, once the helper lane is in) | install, second round |
| the rules of `server/src/structure.rs` | SEC-16, K-61 | structure, second round |
| `packages/router/src/simulated.rs`, as a whole | UI-21 | machine, second round: a shared file, so no other lane may change it meanwhile |

Held by ARCH-1 until it merges, so these wait for it: K-66's half and NET-26 (name lookup);
K-50, NET-24 and NET-27 (gatekeeper); NET-15 with F-14, F-15, F-16, K-54, NET-29 and K-55
(Wi-Fi); NET-30 (usage); K-30.

### Second rounds: the places that open as lanes merge

| Lane | Tickets, in order | Starts when |
|---|---|---|
| lifecycle, second round | see "The lanes that start now" | now |
| steady, second round | see "The lanes that start now"; K-57 once it is measured; O32 and O7 wait for its `main.rs` | now: the joins lane is merged |
| pages, second half | see "The lanes that start now"; O20 after lifecycle's ARCH-3 | now |
| shield, second round | see "The lanes that start now" | now, before ARCH-1 reaches the blocklist |
| the jobs' sweep | the order and names of ARCH-18; ARCH-16; K-48; K-74 | after ARCH-1 merges, in the window before ARCH-4 |
| ux, second round | K-14 to K-19, K-24, K-36; the rest of UX-1; K-21 and K-22 | after the critic's round 5, which says what is left of the look |
| docs, second round | see "The lanes that start now" | now: two Highs |
| door, second round | K-35, K-45, BB-18; F-65; BB-L3 and BB-19 after their design; O10 after the board | a free place |
| flow, second round | K-43, NET-25, K-46, UI-29; F-61; K-28 as its features land | a free place |
| wifi, second round | NET-29, K-54, NET-15 with F-14 (the choice at start), F-15, F-16; K-55 after ARCH-17 | after ARCH-1, before the networks lane takes the folder for F-6 |
| health, second round | UI-17 with F-82; F-53 | a free place, before ARCH-2 moves its files |
| machine, second round | UI-21 (the lab, in `simulated.rs`); K-30, K-66, NET-26, BB-17 | UI-21 at a free place, and not beside ARCH-4; the rest after ARCH-1 (name lookup is its folder) |
| structure, second round | SEC-16; K-61, if the architect agrees | a free place |
| install, second round | F-87; MS-8 after MS-1; F-56 after security's view | after the helper lane |
| links, second round | NET-22 after O19 and ARCH-12; F-93 after K-72; F-30 after ARCH-5 | after the helper lane |

ARCH-1 owns fourteen job folders and three program files while it runs. A second round
that needs one of them waits for its merge; only shield's round goes before it, in the one
file the two share.

### The order from here

1. **Now: nine lanes**, in the board's order. **helper**, **steady** and **docs** hold the four
   new Highs (SEC-9; BB-13; DOC-22 and DOC-23, which are a day's work), each first in its
   lane. Then the others that were waiting: **ARCH-1**; **lifecycle's second round**, with
   ARCH-17 and then ARCH-3; **steady's second round**, whose small mends go before **ARCH-13
   with ARCH-9**; and **the pages lane's second half**. Then **shield's second round**
   (three Mediums in the blocklist), and the two small ones: **roads and pairs**, and
   **ST-1**. If only six run, the two small ones wait, and docs takes its two Highs and stops.
2. **Where they meet.** ARCH-13 turns round ten uses: three are in lifecycle's files and the
   lifecycle builder makes them; one pair ends with the pages lane's ARCH-10; the rest are
   steady's own. With ARCH-17, ARCH-13 and ARCH-3 done, the first three entries of the
   architect's shortest list for code structure are closed (its second record, 3.6). ST-4
   and MS-7 follow on the seam ARCH-13 makes.
3. **The three that sweep go one at a time, as before**: ARCH-1 (it starts now), then ARCH-4,
   then ARCH-2. ARCH-1 and ARCH-4 touch no server file, so they run beside the two server
   rounds. The jobs' sweep goes between them: the order and names of ARCH-18, ARCH-16, K-48
   and K-74, in the same folders. ARCH-2 goes last, after ARCH-4 **and** ARCH-13: it moves
   the monitor onto the seam ARCH-13 makes.
4. **Wave 2, six lanes.** networks, anywhere network, relay and monitor, as designed; and the
   two the second designs add, **state** (F-83) and **scenarios** (F-84). Round 5 gave the
   networks lane two more (NET-24, NET-27).
5. **Storage and hosting** (decision A164). The study is merged (`docs/research/hosting.md`).
   Next come the owner's answers to its fifteen choices (OW-26); the architect's third
   designs are written against the answers it proposes.
   Nothing of it is built before the answers. It comes after wave 2's networks and anywhere
   network, because hosting stands on both: a service needs a network of its kind to sit in,
   and a way to be reached from far.
6. **Round 5 is running** on `16ff8a0`, beside steps 1 to 5. Five departments have filed
   (security 7.6, networking 7.8, documents 7.5, use 7.2, black box 7.4): 50 new tickets, 102
   seen fixed. Stability and the critic are still to file; their tickets get rows as they
   come, in the lane that holds the file. Eleven tickets merged after the round's build and
   wait for a look of their own. The board run
   comes whenever the owner answers OW-7.

The three that sweep, with what rides in their window:

| Order | Ticket | What it does | Starts after |
|---|---|---|---|
| 1 | ARCH-1 (the architect's N1) | one module finds the inside networks; the jobs stop naming the main bridge | nothing: it starts now |
| 2 | ARCH-4 | the board in a test becomes a module; 33 copies of one helper go | ARCH-1, and every lane that runs then (it sweeps every way's tests) |
| 3 | ARCH-2 (the architect's M0) | the monitor becomes a module of its own; K-26 and K-60 are done with it | ARCH-4; ARCH-13 with ARCH-9 |
| between 1 and 2 | ARCH-18 (CR-3), ARCH-16 (MS-2), K-48, K-74 | pairs of blocks written twice move below both; eleven ways go into the trait's order, and the pages and checks get one name; the concept draws, takes and checks a job's parameters; each job declares whether it shows who is at home | after ARCH-1 merges; ARCH-18's four pairs now (two with ARCH-1, two in roads and pairs) |

### Wave 2: the owner's named features and the second designs, six lanes

From the architect's designs ([swarm-architect](../judging/swarm-architect.md) 1.7, 2.7, 3.6,
4.8 and 7; [swarm-architect-2](../judging/swarm-architect-2.md) 1.7, 2.9 and 4), in its order.

| Lane | Tickets, in order | Files it owns | Waits for |
|---|---|---|---|
| networks | UI-18; then ARCH-6 and F-7 with UI-3 and F-86 (the recipes, moved up), beside F-67, F-6, F-3 and F-8, one builder a folder; K-50 and NET-27 before F-67; NET-24 with ARCH-1's module. Second track: F-68, then F-69, F-70 and F-71 side by side; then NW3-01, F-9, F-17, F-19 | `packages/router/src/networks.rs` (from ARCH-1); `jobs/gatekeeper/`, `jobs/wireless_network/`, `jobs/home_network/`, `jobs/traffic_shaping/`; new `recipes/` and `server/src/recipes.rs`; second track: `jobs/address_pool/`, `jobs/name_lookup/`, `jobs/ipv6/` | ARCH-1; F-7 also ARCH-6 and OW-19; the second track O25 |
| anywhere network | ARCH-5; then F-29 beside the settings (F-26, F-28, F-72, F-25); F-73; F-74; F-27 | new `jobs/anywhere_network/`; `jobs/tunnel/` during the move; `programs/tailscale.rs` | OW-15; F-25's switch OW-16; F-74 after F-78; F-27 after F-7 |
| relay | F-1 with O27 and K-3, beside F-37; then F-75, F-38, F-76, F-77 | `jobs/uplink/`; new `jobs/finder/`, `programs/avahi.rs` | F-37 after ARCH-1 and F-67; F-75 after F-6; F-38 after F-68 |
| monitor | O32 and O7 at once; then F-51 beside F-78; F-46; F-79; F-47; F-81 with the rest of NET-17; F-45, F-48, F-50, F-52; F-80 last | `packages/router/src/monitor/` (from ARCH-2); new `server/src/numbers.rs`, `heartbeat.rs`; `jobs/usage/` for F-47 | ARCH-2; F-46 also ARCH-3 and OW-18; F-47 OW-17 |
| state | ST-1 (it may start now); ST-2 then ST-3, beside ST-4 (in steady's second round) then ST-5; ST-6; then ST-7, ST-8 and ST-9 side by side | new `core/src/state.rs`, `server/src/state.rs`; added lines in the files of `programs/` and `board/mod.rs`; one added function in `journal.rs`, `applier.rs`, `config.rs`, `tls.rs`, `schedule.rs`; `api.rs`, `mcp.rs`; new `docs/state.md` | ST-4 on ARCH-13 with ARCH-9; ST-6 on UX-3; ST-8 on OW-23 |
| scenarios | ARCH-19 (MS-3); MS-1; MS-4 row by row; MS-5; MS-6; MS-8 in install's second round | `core/src/parameter.rs`; new `packages/router/src/profile.rs`; `server/src/config.rs`, `graphs.rs`, `auto_check.rs`, `secrets.rs`; for MS-6 `jobs/health_checks/` and `programs/wickd.rs` | MS-1 on Q1; MS-5 on Q3 and the security department; MS-6 on Q5 and ARCH-2; MS-8 on MS-1 |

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
which belong to the same rule. **The lead has numbered that rule: A161, A162 and A163.** Five
carry a question for the owner: P-23 (OW-23, OW-24), P-25 (Q1), P-28 (Q2), P-29 (OW-25), P-31
(Q3).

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
| P-29 | The code rule is held by one test whose limits only move down | **A161.** CR-1, merged. The structure builder's P-1 is this rule as built: each limit a named constant the owner may move, one at a time |
| structure P-2 | A program's file may name the checked value types `net` and `clock`, as well as core | **A162.** CR-1, merged: about 20 lines name `net` today, and the architect's table said "core" only |
| structure P-3 | The list of known exceptions moves up only at a merge of code written before the gate, with the reason in that lane's record; after that, a number that grew is mended, not raised | **A163.** CR-1, merged: done once, for the blocklist's `fields` |
| P-30 | The concept draws, takes and checks a job's parameters, as it does a way's | ARCH-16 |
| P-31 | The password check's cost is two named numbers, written into each hash | MS-5 |

**The other builders.** Each is already in the merged code unless its last cell says otherwise.
The lead has numbered ten of them since: A165 to A174. (A164 is the owner's own: storage and
hosting are in scope.) A proposal that is work, not a decision, is a ticket: the last cell
names it.

| From | # | Rule, in short | State |
|---|---|---|---|
| docs | P-1 | "Default" is the value in a fresh settings file; a chapter says "first start" where the first start adopts another | merged, held by the concept test |
| docs | P-2 | A number that goes stale at every merge is written once, where a gate or a test makes it | merged |
| docs | P-3 | A course test: each lesson's lab steps posted on the simulated machine | not built: K-39 |
| door | P-1 | A journal line is talk, door or change; a full journal counts talk, and keeps room for door lines and changes | merged; extends A65 and O7 |
| door | P-2 | The chain check goes on from where the last one ended, with a whole walk at least every 60 s | merged; A159 holds |
| door | P-3 | A token is checked with the slow hash once for each start of wickd, then by a keyed proof | merged |
| door | P-4 | An agent sees who is at home only when its token has the owner's word | merged; the owner can give the word since the joins lane (K-58, in Testing) |
| door | P-5 | One spacing for every auto check, however it is started | merged |
| door | P-6 | Addresses that never guessed wrong have a login bucket of their own; a known-good address has none | merged |
| firewall | P-1 | A parsed machine answer that many jobs keep is shared, and read once for each text | merged for the firewall's; ARCH-17 is the general shape |
| firewall | P-2 | A limit that protects everyone is counted per sender, never in one bucket for all | merged |
| firewall | P-3 | The gatekeeper differs from firewall4 here on purpose | merged; its line in `parity.md` is the lead's to add |
| flow | P-1 | A form that changes the machine answers 303 to a page that reads the state; a refusal is 409 | merged |
| flow | P-2 | A keep countdown runs only on a page asked for with GET | merged |
| health | P-1 | A day step is the p99 of the answers that came; lost tests are judged on their own, against a named limit, only while the check is up | **A165.** merged; it amends A152 |
| health | P-2 | Until the timeline has a lane for it, loss is told as a slowdown whose words say which | **A165**, with P-1. merged; the timeline and the Status card both say it now (K-59, in Testing) |
| health | P-3 | A web check passes on a success (2xx), or on exactly the status its line names | **A166.** merged |
| install | P-1 | The word is `--apply`: `wickd install` is the plan, `wickd install --apply` takes the steps | **A170**, with the four below. merged |
| install | P-2 | `--first-guard-anyway` enables the first guard with no home bridge, after the warning; it does not stand in for a missing `nft` | merged |
| install | P-3 | NetworkManager's drop-in goes in only with the guard | merged |
| install | P-4 | Install never starts a running first guard again; new guard files take effect at the next boot | merged |
| install | P-5 | Install never reads `wickd.json`; it only asks whether it exists | merged |
| install | (its note) | `install.rs` is named among the files that may run a command outside the applier, because it runs before the helper or any plan exists | merged; for the architect to confirm or remove (rule 9 of A161) |
| joins | P-1 | Every refusal has its asker's shape: JSON-RPC at `/mcp`, an `error` object under `/api/`, a page for a person | **A174.** merged; the web server's own refusals are left (BB-15, steady's second round) |
| lifecycle | P-1 | The keeper holds the change in flight by type | not built: ARCH-3 |
| links | P-1 | A job's switch for a setting the machine already has is adopted at first start; one that could not be read shows "as the router has it" and is never written | **A172.** merged |
| links | P-2 | A timetable's approval may bind a written file by its shape, with named places, instead of its whole text | work, not a decision yet: K-72, with security's view |
| links | P-3 | Cloudflare as a provider of a public name | work: F-93, after K-72 |
| links | P-4 | curl's HTTP status is kept beside the answer, so a refusal by status alone also stops repeats | work: K-69 |
| links | P-5 | Each family's request goes over that family, because a provider sets the record of the family the request came over | **A173.** merged |
| lifecycle | P-2 | One door for the machine outside a plan, with a typed reason for each place | not built: ARCH-3 |
| lifecycle | P-3 | The last undo is kept in the state folder, so its notice survives a restart | not taken: A169 keeps how a plan ended in memory |
| machine | P-1 | The lab remembers what plans do (files, firewall tables, units) and says in one list what it still pretends | **A167.** merged; the list is under the banners on every page of the lab (K-65) |
| machine | P-2 | Other name records are only for names in the local domain; a CNAME points only at a local name | **A168.** merged |
| pages | P-1 | No hidden cap on a value: each is bounded by what its own field states, and the request limit bounds the whole request. A field must not state a limit no request can carry | **A171**, with P-2. merged; the one field that did says so now (K-70, in Testing) |
| pages | P-2 | One place says a range, in core; a renderer or a test that writes one itself is a bug | **A171.** merged, in core and in the five places outside it |
| rest | P-1 | How a plan ended lives in memory; after a restart its page says wickd does not know the plan and points at the journal | **A169.** merged; so the lifecycle builder's P-3 is not taken |
| rest | P-2 | A job says its own next step as a value (`Job::next_step` in core) | work, not a decision: K-71 |
| shield | P-1 | A field that is drawn with the basic ones and counts as advanced | not taken: what it was for is SEC-10 now, mended inside the blocklist |
| shield | P-2 | The blocklist writes two hosts files, one for each family of address | merged |
| shield | P-3 | A pause is a rule with an end, not a timer | merged |
| shield | P-4 | An exempt device's name server must be outside the home | merged |
| shield | P-5 | A job may give wickd small commands, each run in a process of its own | merged |
| shield | P-6 | Built files carry their recipe's fingerprint in their first line | merged |
| steady | P-1 | `answer_send_seconds` is the web server's write limit | merged; amends A157 |
| steady | P-2 | A chunked request body is refused with 411 (RFC 9112, 6.3) | not built: BB-7; BB-13, a High, is on the same path. Browsers' forms and the agents' clients send a length; BB should try the usual agent clients before it merges |
| steady | P-3 | wickd's answer times start when it turns to a request; the wait before that is shown beside them | merged |
| ux | P-1 | The fourth tool needs a name of nine letters or fewer for the phone's tab bar | work, and a name to choose: K-73; the planner proposes "Lifecycle" |
| ux | P-2 | A sheet is a popover over a scrim, and any new sheet takes the same shape | merged |
| ux | P-3 | A names-and-values table is known by its middle column's word; a flag or a node of its own would say it outright | not built: K-23 with ARCH-8 |
| ux | P-4 | The markdown renderer could leave `html.rs` for a file of its own | not built: ARCH-10 |
| wifi | P-1 | A country's radio rules are never written in wick: the radio's own list is the source | merged |
| wifi | P-2 | A country change is a change of its own | merged |
| wifi | P-3 | A secret picture goes through A151, never through the tree | merged |

### Storage and hosting (decision A164): after the study, the owner's answers and wave 2

The owner, 2026-12-01: *"The local servers should be possible to hold or host personal servers
or services. If that is what you mean by space, then yes, do them. Those are basic expected
features. What we can also improve upon is the inclusion of storage, because a simple router
works, but a router with a space and hosting, we can write the base infrastructure to host
personal stuff, because they can connect to this using their own tailscale or their personal
mesh. We also want to include a study on that."* The owner's question with it: *"how can we
separate out the security?"* And later the same day, on add-ons: *"So, we can use the proton
kind. For a personal VPN, backup server, streaming server or other services. Based on
hardware, these can addon the best value as they add direct integration and support."*

Five epics, all in Backlog. The study is merged (`88cfc0a`): `docs/research/hosting.md`, with
fifteen choices for the owner (H1 to H15; OW-26), and the architect's third designs
(`docs/judging/swarm-architect-3.md`), which propose seven tickets (ARCH-20 to ARCH-26) and
stories under these epics. Neither has rows here yet: both landed while this page was being
brought up to date, and they come with the planner's next pass.

| Epic | What it is | Rows of [features](features.md) | Likely stands on (the planner's reading, until the study says) |
|---|---|---|---|
| F-88 | hosted services: the owner's own service runs on the router, kept apart from the router's own work | 13.8, 13.10, 13.16, 13.20, 13.25 | a network of its own kind for a service (the networks lane: F-67) |
| F-89 | storage: drives, shares, quotas, disk health | 13.1, 13.13, 13.17, 13.18, 13.19, 13.21, 13.22 | the board's own facts (which ports and drives it has); F-63 is its first story |
| F-90 | add-ons: servers wick itself joins in and supports (a personal VPN, a backup server, a streaming server, others), each offered only where the machine can carry it | 13.2, 13.14, 13.15, 13.26 | F-88 and F-89; the tunnel job and the anywhere network for the VPN; the memory profile for "can carry" (F-84) |
| F-91 | known servers: one that already runs at home, which wick knows by name, door, health and reach | 13.23; built already: 13.4, 13.5 | the hosting job; the health checks; the finder (F-37) |
| F-92 | reach over the owner's own tailnet or mesh, for each service and each person | 7.33, 13.24 | the anywhere network (ARCH-5, F-29, F-73) |

The order inside is the study's and the architect's to say. What the board holds: nothing of
it starts before wave 2's networks and anywhere network are in, because hosting stands on
both. A164 holds the study to three things earlier decisions ask: routing comes first whatever
is hosted; a router that hosts nothing pays nothing (A20, A153); and hosting opens no door to
the internet (A86), so the internet half of feature 7.33 stays decided against. F-64 (certificates, and one front door for home services) moved here from the links
lane.

### Wave 3: the standards pass (one group at a time)

Each group touches most files, so the groups run one after another, after the feature waves.
Storage and hosting cannot start before its study and the owner's answers, so the pass may
fit in that wait: the lead says which goes first.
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
| The first run of `wickd install` on a Linux machine | F-55 | OW-7. The install builder's record has the commands in a safe order ("Could not test"): the plan first; `--apply`, with the first guard held while there is no home bridge; a second look that finds every step done; the password as the user `wick`; a new SSH session opened before the old one is closed; then an upgrade |
| The first apply-mode run on the board | O14, O22, O31, then O1, O28, F-22, NW3-01; RUN-4 and RUN-5 | OW-7, OW-8; the owner present |
| The recordings the designs need | F-29, F-6, F-68, F-37, F-1; and the firewall while a pause runs | OW-21 |
| wick and DD-WRT side by side | PC-5 | OW-1 |
| A Raspberry Pi trial | F-57 | a Pi; O30 |
| Storage and hosting | F-88 to F-92, with F-63 and F-64 | OW-26: the study's fifteen choices (H1 to H15); the architect's third designs are in, and wait for the answers |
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
| How nft 1.0.9 reads the number in a pause's rule (`meta time <`); Germany's 600 s radar wait; `send_redirects` for each interface | F-32, NET-14, NET-10: NET's round 5, "could not test" |
| The Wi-Fi's country from `iw reg get`, a radio set to another country, WPA3 read from `iw phy`; a join code scanned by a real phone | NET-14, F-10, NET-8, F-12: nothing of the wifi lane ran on a board |
| A link that really loses packets: the lossy judgement and each check's jitter against real answers | NET-3, NET-17: the health lane's tests feed the monitor made-up answers |
| 512 file handles at 256 connections, against the service manager's limit of 1,024 | the steady builder's P-1 |
| `wickd install` on a real machine: the facts it reads, `groupadd` and `useradd`, GNU `install -d`, `systemctl`, `nft -c`; that a second run does nothing; an upgrade | F-55: no Linux was at hand, so none of it ran |
| How long a program really takes to start and end, now that wick no longer waits 10 ms a time | PC-1: 2.0 ms on the Mac, where it was 12.8 |
| Root's `curl` honouring a planted options file inside the helper's sandbox; the public name's update failing because its answer folder is read-only there | SEC-9, SEC-11: both need the helper under systemd on Linux |
| The Pi page's way back from a lock-out, walked on a Pi with the guard enabled | DOC-22 |
| A cable pulled with sharing on; `dig HTTPS` for a blocked name; an exempt device's IPv6 lookups in a home with only its own (ULA) addresses; whether the uplink's IPv6 address is a temporary one | NET-20, NET-21, NET-18, NET-23 |
| A service name equal to one of the router's own names, on a machine that publishes them | K-4: round 5's lab publishes none |
| Every Raspberry Pi claim | F-57, NET-8, DOC-2 |

---

## Round 5's scope

Round 5 is running on `16ff8a0`, all seven departments on one build. It has three parts: what
is merged and waits for a second look; what round 4 could not reach; and what only the board
can show, which is under "With the owner", above.

### What round 5 has said so far

Five departments have filed: security, networking, documents, use and black box. Stability
and the critic have not. Each file is beside round 4's, as `issues/<department>-r5.md`.

| Department | Score (round 4) | Checked again | New tickets | Its list to 9.5 |
|---|---|---|---|---|
| security | 7.6 (8.4) | 11: ten fixed (SEC-2 to SEC-8, K-1, BB-H1, BB-2), SEC-1 in part | 9: SEC-9 (High), SEC-10 and SEC-11 (Medium), SEC-12 to SEC-17 (Low) | SEC-9; SEC-10; SEC-11; SEC-12 with SEC-13; K-38 |
| networking | 7.8 (6.5) | 34: 31 fixed, NET-2 and NET-12 in part, K-4 not checkable in its lab | 13: NET-18 to NET-24 (Medium), NET-25 to NET-30 (Low) | NET-18 to NET-24; then NET-15 and NET-16 |
| documents | 7.5 (6.5) | 23: 20 fixed, DOC-4, DOC-13 and DOC-19 in part | 11: DOC-22 and DOC-23 (High), DOC-24 to DOC-26 (Medium), DOC-27 to DOC-32 (Low) | DOC-22 to DOC-26, and K-39 |
| use | 7.2 (6.5) | 23: 16 fixed, UI-4 and UI-12 in part, five not fixed (nothing was merged for them) | 10: UI-21 to UI-25 (Medium), UI-26 to UI-30 (Low) | UI-3; UI-21 to UI-25; then UI-18, UI-16, UI-28, UI-29, UI-27, UI-26 |
| black box | 7.4 (7.0) | 27: 20 fixed, six in part, BB-7 waiting for a decision | 7: BB-13 (High), BB-14 (Medium), BB-15 to BB-19 (Low) | BB-13; BB-14; then BB-15 to BB-19, BB-7 and the rest of BB-L3 |

Security's score fell although every round 4 ticket of its own is mended: the trouble is in
code that is new since then (the hosting job's requests through root's `curl`, and `wickd
install`). The documents department's two Highs are a recovery step that locks the owner out
again at the next boot (DOC-22, in the step DOC-2's mend added) and a lesson whose steps fail
because the lab learnt to answer (DOC-23). The use department's two bug Highs are gone; its
High gap stays (UI-3). Black box found one new High in the web server's layer: a request whose
chunked body never ends keeps its connection for good (BB-13).

102 tickets moved to Done on these five files. Thirteen were fixed in part, and each rest
has its own id now: SEC-10 (of SEC-1), NET-18 (of NET-2), NET-25 (of NET-12), DOC-25 (of
DOC-4), DOC-27 (of DOC-13), DOC-31 (of DOC-19), UI-21 (of UI-4), UI-27 (of UI-12), BB-14 (of
BB-1), BB-15 (of BB-5 and BB-L4), BB-16 (of BB-M1), BB-19 (of BB-L5). BB-L3 keeps its own row
for `outputSchema`. The planner's K-51 is SEC-15. The lead mended
three of the documents tickets the same day (DOC-27 to DOC-29, in Testing).

**Each department's file needs rows here before the count passes**: `scripts/board-count.py`
reads every file in `issues/` and names a ticket that has no row.

### What is in Testing, and who looks again

65 tickets are in Testing. Nine more are merged in part and stay in Doing:
UX-1, UX-20, UX-23, UX-24, RQ-M3, BB-L3, NET-17, RUN-4, RUN-5. The
department that filed a ticket re-checks it by the ticket's own "Checks when fixed". An older id goes to the department whose
point of view it is. A ticket seen mended moves to Done; one that is not goes back to Ready,
with what was seen. Eleven of these merged after the round's build (K-58, K-27, K-63, K-64,
K-59, K-70, K-68, K-25, DOC-27, DOC-28, DOC-29): round 5 does not cover them, and each waits
for a look of its own.

| Department | Its own tickets | Older ids it takes | Count | Also: a second point of view, or merged in part |
|---|---|---|---|---|
| networking | none | K-4, K-6, K-59, K-68, O16 | 5 | **Filed: 7.8.** 31 of the 34 it checked are fixed, two in part (NET-2, NET-12), one it could not check (K-4). Still its own: K-4 on a machine that publishes admin names; K-59 and K-68, merged after the round's build; a form saved unchanged that still plans a step (K-66, to rate) |
| security | none | F-55, K-58 | 2 | it must read `server/src/install.rs`: as root it runs `groupadd`, `useradd`, `install`, `chown`, `chmod` and `systemctl` by bare name. Also the helper's new arm for `/etc/apt/` and its unit's new folder, and the hosting job's new curl files (the links builder lists them); the token's proof (BB-H1); a full journal still writing wrong passwords (BB-M5); the login buckets (BB-2); where a login goes back to (UI-11); the join code staying in the owner's page (F-12). **Filed: 7.6.** All of its own are fixed but SEC-1's rest (SEC-10); it saw BB-H1 and BB-2 fixed too. Still its own: F-55 until the installer's three are mended (SEC-12 to SEC-14); K-58, merged after the round's build |
| black box | none | K-27, K-44, K-70 | 3 | **Filed: 7.4.** 20 of the 27 it checked are fixed, six in part (BB-1, BB-5, BB-M1, BB-L3, BB-L4, BB-L5), and BB-7 waits for a decision. Still its own: K-27, K-70 and K-44. Before it filed: from outside: a look-only token gets no device list, and one made with the box ticked does (K-58, merged after the round's build); RUN-3 with its own BB-1; a big import sent with its length (K-27, after the build). In part: BB-L3 |
| stability and speed | RUN-1, RUN-2, RUN-3, RUN-6, RUN-7, RUN-8, RUN-9, RUN-10, RUN-11 | K-63, PC-1, RQ-H2, RQ-H3, RQ-H4, RQ-L1, RQ-L2, RQ-L4, RQ-L5, RQ-M1, RQ-M2, RQ-M4, S-1 | 22 | memory after an agent's call (BB-H1). In part: RUN-4 and RUN-5 on the Mac again; the board decides |
| documents | DOC-27, DOC-28, DOC-29 | P-L1 | 4 | **Filed: 7.5.** 20 of the 23 it checked are fixed, three in part (DOC-4, DOC-13, DOC-19). Still its own: DOC-27 to DOC-29, which the lead mended after the round's build. Before it filed: the lab steps the machine lane changed (LN-2 to LN-6), walked in the course; a chapter heading with default, unit and range for each new option (F-10, F-12, F-18, F-21, F-31, F-32, the lossy limit, a web check's `expect`); the README's install steps against `wickd install` |
| use | none | K-64 | 1 | **Filed: 7.2.** 16 of the 23 it checked are fixed, two in part (UI-4, UI-12), and five are as they were because nothing was merged for them (UI-3, UI-14, UI-16, UI-17, UI-18). Still its own: K-64, merged after the round's build. Before it filed: the new options as tasks (F-10, F-18, F-21, F-31); what the radio can do, on the page (K-6); `wickd install`'s words as a person reads them |
| the look (the critic) | UX-2, UX-3, UX-4, UX-5, UX-6, UX-7, UX-8, UX-9, UX-10, UX-11, UX-12, UX-13, UX-14, UX-15, UX-16, UX-17, UX-18, UX-19, UX-21, UX-22, UX-25 | K-25, K-65, W-1 | 24 | the new cards: the join code, the pause, the channel map (K-54), other records. Its scripts that open the layout sheet need the new names (`.display-tab`, `form.prefs`): the sheet is a popover now. In part: UX-1, UX-20, UX-23, UX-24 |
| code structure (the architect) | ARCH-14 | CR-1, CR-2, RQ-M5 | 4 | the nine numbers, measured again by its own script. In part: RQ-M3; RQ-H3 and RQ-H4 against ARCH-17, which says what is left of both |

Round 5 also meets code no department has read: `wickd install`, which runs as root before any
plan exists (`server/src/install.rs`); the two wickd commands that build the block lists in a
process of their own, run through the root helper (`jobs/blocklist/build.rs`); a token known
by a keyed proof after its first check; the journal's three kinds of line; the change's own
page, `/plans/<plan>`, and how each plan ended (`server/src/lifecycle/endings.rs`); the Wi-Fi's
country and the join code; loss judged apart from slowness; other name records; the lab that
remembers what plans do; and the structure test itself (`server/src/structure.rs`).

### What round 4 could not reach

Testing still owed stays in this table. What was work became a ticket.

| Department | Not covered yet | Became a ticket |
|---|---|---|
| networking | Twelve jobs not swept: load balancing, road map, hosting, usage, devices, diagnostics, schedules, backup, software, admin access, system, This board. Traffic shaping, which could not be tested then because the lab had no answer for `modinfo`: it has one now (LN-6, in Testing). What dnsmasq answers for HTTPS (type 65) questions about a blocked name. DHCP after the uplink's network changes | LN-6 |
| security | Logging in, TLS and the login limiter were not read again; the limiter changed in wave 1 (BB-2), so it must be read now. The release build. Whether a bug in the auto check stops it for good | K-38 (the auto check's turn is given back) |
| black box | BB-1 at the default 256 connections from 32 real addresses. The 12-hour session limit, never waited out. A chunked request from each usual agent client, before BB-7's refusal merges | |
| stability and speed | The monitor's history reaching its memory limit over hours. TLS under load. A real `systemctl stop`. How long a slow `iw` holds the monitor (K-41) | K-40 (no soak and no never-reading-client test in the gate) |
| documents | The prose of 23 chapters, not read line by line | DOC-21 (in Testing), K-39 (no test keeps numbers in prose, or the course's lab steps, true) |
| use | Typing the password again before a high-impact Apply. A real screen reader. The whole guest network walk. The three tasks of UI-4 on the lab, in apply mode | F-86 (a first-start path), tied to UI-3's guided path; K-64 (a server test of UI-4's walk) |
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

**Seventeen lanes are merged**: wave 1's nine, wave 1b's four, install, the first half of
pages, links and joins. 65 tickets are in Testing and nine more are merged in part.

**Round 5 is running** on `16ff8a0`. Five of seven departments have filed: security 7.6 (it was
8.4), networking 7.8 (6.5), documents 7.5 (6.5), use 7.2 (6.5) and black box 7.4 (7.0). They
filed 50 tickets, four High, 18 Medium and 28 Low, and saw 102 fixed, which are Done now
with round 4's three. **Six Highs are open.** Four are new: SEC-9 (root's `curl` reads an
options file wickd controls), BB-13 (a chunked body that never ends keeps its connection for
good), DOC-22 (a recovery step that locks the owner out again at the next boot) and DOC-23 (a
lesson whose steps fail). Two are older: UX-1, merged in part (the critic judges what is
left), and UI-3, which waits for the recipes and for the owner (OW-19). Nine lanes are cut to
start, the new Highs first in theirs; none has a branch yet.

### Scores by area

The owner's line is **9.5** in every area. Rounds go on until no cell is under it.

| Round | Networking | Security | Black box | Stability and speed | Documents | Use | The look | Code structure | Features |
|---|---|---|---|---|---|---|---|---|---|
| Round 4 | 6.5 | 8.4 | 7.0 | 6.0 | 6.5 | 6.5 | 5.5 | 7.0 | 6.0 |
| Round 5, so far (five of seven departments) | 7.8 | 7.6 | 7.4 | | 7.5 | 7.2 | | | |

No area is at the line. Each department's parts, the shortest list of tickets that reaches
9.5, and where that list stands now. A ticket "in Testing" is merged and not yet seen mended
by its department, so its score has not moved. Security, networking, documents, use and black
box have scored again in round 5; the other rows keep round 4's score until their department files.

| Area | Score | Its parts | The shortest list to 9.5 | Where that list stands at `2fe3ce8` |
|---|---|---|---|---|
| Security | 7.6 in round 5 (8.4) |  | round 5's list: SEC-9; SEC-10; SEC-11; SEC-12 with SEC-13; K-38. Round 4's was SEC-1 to SEC-7, and BB-M5 with SEC-8 | done: SEC-1, SEC-2, SEC-3, SEC-4, SEC-5, SEC-6, SEC-7, BB-M5, SEC-8; ready: SEC-9, SEC-10, SEC-11, SEC-12, SEC-13, K-38. Every ticket of round 4's list was seen fixed; SEC-1's rest is SEC-10. |
| Black box | 7.4 in round 5 (7.0) |  | round 5's list: BB-13; BB-14; then BB-15 to BB-19, BB-7 and the rest of BB-L3. Round 4's was BB-1; BB-2; BB-3 with SEC-8; UI-2 with BB-10; BB-M1; BB-M4 | done: BB-1, BB-2, BB-3, SEC-8, UI-2, BB-10, BB-M1, BB-M4; in Doing: BB-L3; ready: BB-13, BB-14, BB-15, BB-16, BB-17, BB-18, BB-7; waiting: BB-19. Round 4's list was seen fixed, two of its tickets in part. |
| Networking | 7.8 in round 5 (6.5) |  | round 5's list: NET-18 to NET-24; then NET-15 and NET-16. Round 4's was NET-1, NET-14, NW3-01, NET-2 to NET-8, S-2 | done: NET-1, NET-14, NET-2, NET-3, NET-4, NET-5, NET-6, NET-7, NET-8, S-2; ready: NET-18, NET-19, NET-20, NET-21, NET-23, NET-15; waiting: NET-22, NET-24, NET-16, NW3-01. Round 4's list was seen fixed but for NW3-01, which waits for the owner (O25). |
| Documents | 7.5 in round 5 (6.5) | in round 4: manual chapters 6.5; the course 6.5; the engineer's manual 7.5; top-level pages 7.5 | round 5's list: DOC-22 to DOC-26, and K-39. Round 4's was DOC-1 to DOC-10 | done: DOC-1, DOC-2, DOC-3, DOC-4, DOC-5, DOC-6, DOC-7, DOC-8, DOC-9, DOC-10; ready: DOC-22, DOC-23, DOC-24, DOC-25, DOC-26, K-39. Round 4's list was seen fixed. |
| Use | 7.2 in round 5 (6.5) | in round 4: task flow 6.0; accessibility 8.0; DD-WRT and LuCI support 7.0 | round 5's list: UI-3; UI-21 to UI-25; then UI-18, UI-16, UI-28, UI-29, UI-27, UI-26. Round 4's was UI-1 to UI-10 | done: UI-1, UI-2, UI-4, UI-5, UI-6, UI-7, UI-8, UI-9, UI-10; ready: UI-21, UI-22, UI-23, UI-24, UI-25, UI-16, UI-28, UI-29, UI-27, UI-26; waiting: UI-3, UI-18, UI-3. Round 4's list was seen fixed but for UI-3. |
| Stability and speed | 6.0 | answering under load 6.0; memory 6.0; start and stop 9.0 | RUN-1, RUN-2, RUN-3, RUN-6; RUN-4 measured on the board; O32 | in Testing: RUN-1, RUN-2, RUN-3, RUN-6; in Doing: RUN-4; ready: O32. RUN-4 is merged in part and waits for the board. |
| The look | 5.5 | the system 5.5, held down by the pages; a phone 4.5 | not named by the critic yet; its six Highs are UX-1 to UX-6 | in Testing: UX-2, UX-3, UX-4, UX-5, UX-6; in Doing: UX-1. UX-1 is merged in part: the critic judges what is left in round 5. |
| Code structure | 7.0 | the jobs 9.0; the words 8.5; the programs' files 8.5; shared modules and the machine 7.0; the server 6.0 | twelve tickets and a gate (the architect's second record, 3.6): RQ-H4 and RQ-H3 in the shape of ARCH-17; ARCH-13 with ARCH-9; ARCH-3, which closes RQ-M3; ARCH-1, ARCH-4, ARCH-2; ARCH-5 and ARCH-6; RQ-M5; and CR-1, so that none of it grows back | in Testing: RQ-H4, RQ-H3, RQ-M5, CR-1; in Doing: RQ-M3; ready: ARCH-17, ARCH-13, ARCH-9, ARCH-1; waiting: ARCH-3, ARCH-4, ARCH-2, ARCH-5, ARCH-6. RQ-H3 and RQ-H4 are merged in the builders' own shapes: ARCH-17 says what is left. RQ-M3 is merged in part. The gate is merged, and its rule is A161. |
| Features | 6.0 | of 60 features nearly everyone expects, 39 were built, 12 partly, 7 missing | F-32, UI-1, S-2, F-10 with NET-14, UI-8, DOC-1 with DOC-21; then F-55, F-35, NW3-01, F-7 with UI-3 and F-86, F-14, F-46, F-56, F-84; behind the owner or a board: F-11, F-57, F-58, F-59. That closes what nearly everyone expects; 9.5 also needs the common power user's rows of the five named areas (wave 2) | done: F-32, UI-1, S-2, F-10, NET-14, UI-8, DOC-1, DOC-21, F-35; in Testing: F-55; ready: F-14; waiting: NW3-01, F-7, UI-3, F-86, F-46, F-56, F-84, F-11, F-57, F-58, F-59. At `2fe3ce8` the count is 47 built, 5 partly, 6 missing, by the builders' tests; round 5 confirms. |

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
| Sixteen lanes merged (wave 1's nine, wave 1b's four, install, pages, links) | `16ff8a0` | 7 more, with the architect's second designs (ARCH-13 to ARCH-19): 132 in the round | 132 placed; none turned down. Beside them: 34 from the builders' records and the architect's second one (K-41 to K-74), 17 stories of the second designs, and seven features (F-87 to F-93: an uninstall, the five epics of storage and hosting, one more provider of a public name) | 3 Done; 154 in Testing; 12 more merged in part | 269 | 0 | 2 | 23 | 89 | 111 (T1 16, T2 51, T3 44) | 44 |
| The joins lane merged; round 5 so far (five of seven departments) | `2fe3ce8`; round 5 tests `16ff8a0` | 50: SEC-9 to SEC-17, NET-18 to NET-30, DOC-22 to DOC-32, UI-21 to UI-30, BB-13 to BB-19 (4 High, 18 Medium, 28 Low) | 50 placed; none turned down. One was known under the planner's id (K-51 is SEC-15). Beside them: K-75, from the joins builder's record | 102 seen fixed in round 5, so 105 Done; 65 in Testing, eleven of them merged after the round's build; 9 more merged in part | 306 | 0 | 6 | 39 | 106 | 111 (T1 16, T2 51, T3 44) | 44 |

"Still open" rose in round 4 because the round filed 125 tickets, the architect's designs and
the departments' gaps added seventeen feature tickets, and the owner's bar added three epics.

At `2fe3ce8` it is 306, where round 4 ended at 343 and the count at `16ff8a0` was 269. The
seventeen merged lanes took 164 tickets out of the open columns: 62 are in Testing and
102 are Done on round 5's word. The second designs added 24 rows (seven `ARCH` tickets and 17
stories), the records of the builders and the architect 36 (K-41 to K-75 less K-51, F-87 and
F-93), the owner's storage and hosting five epics (F-88 to F-92), the Owner list 12, and
round 5's first five departments 50. So the count rose by 37 since `16ff8a0`: 50 filed and
one more found, against eight that went to Testing, three the lead mended the same day, one
that was a row already, and SEC-1 and BB-L4, which closed with their rests filed (SEC-10,
BB-15).

Six Highs are open at `2fe3ce8`: SEC-9, BB-13, DOC-22 and DOC-23, new in round 5; UX-1, merged in part;
and UI-3, which waits for the recipes (F-7) and the owner's OW-19.

After five lanes merged, 14 Highs are open: UX-1 to UX-6 (ux), BB-1 with RUN-3 (steady), RUN-1, RUN-2
and BB-H1 (door), UI-2 (flow), S-1 (shield, second pass), and UI-3, which waits for the recipes.
Before those merges: the 22 open Highs: 21 are in the nine running lanes (NET-1, UI-1, S-1, RQ-H4, DOC-1, RQ-H3,
NET-14, DOC-2, DOC-3, UX-1 to UX-6, BB-1, RUN-3, RUN-1, RUN-2, BB-H1, UI-2). One waits for the
recipes (UI-3).

### Tickets by column

| Column | Critical | High | Medium | Low | T1 | T2 | T3 | No level | All |
|---|---|---|---|---|---|---|---|---|---|
| Owner | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 44 | 44 |
| Doing | 0 | 1 | 4 | 4 | 0 | 0 | 0 | 0 | 9 |
| Testing | 0 | 12 | 21 | 28 | 1 | 1 | 2 | 0 | 65 |
| Ready | 0 | 4 | 24 | 64 | 1 | 5 | 5 | 0 | 103 |
| Backlog | 0 | 1 | 11 | 38 | 15 | 46 | 39 | 0 | 150 |
| Done | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 122 | 122 |
| Won't do | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 3 | 3 |
| **Open** (Owner, Backlog, Ready, Doing) | 0 | 6 | 39 | 106 | 16 | 51 | 44 | 44 | 306 |

As counted at `2fe3ce8`, after seventeen lanes merged and five of round 5's departments filed.
Doing holds only what is merged in part: no branch is named, and the nine lanes that start
next have their tickets in Ready. At `16ff8a0` Testing held 154 and Done 20. At `705b380`,
with five merged, Doing held 85 and Testing 56. At the planner's count for the round's end (`8437f28`) Doing held 138 and
Testing 3.

### Open tickets by where they came from

| From | Critical | High | Medium | Low | T1 | T2 | T3 | No level | All |
|---|---|---|---|---|---|---|---|---|---|
| `F` | 0 | 0 | 0 | 0 | 9 | 47 | 27 | 0 | 83 |
| `K` | 0 | 0 | 3 | 45 | 0 | 1 | 2 | 0 | 51 |
| `OW` | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 24 | 24 |
| `architecture's open rows (O)` | 0 | 0 | 1 | 2 | 0 | 2 | 4 | 11 | 20 |
| `ARCH` | 0 | 0 | 8 | 10 | 0 | 0 | 0 | 0 | 18 |
| `NET` | 0 | 0 | 10 | 6 | 0 | 0 | 0 | 0 | 16 |
| `UI` | 0 | 1 | 5 | 9 | 0 | 0 | 0 | 0 | 15 |
| `RS` | 0 | 0 | 3 | 6 | 0 | 0 | 0 | 0 | 9 |
| `SEC` | 0 | 1 | 2 | 6 | 0 | 0 | 0 | 0 | 9 |
| `ST` | 0 | 0 | 0 | 0 | 0 | 0 | 9 | 0 | 9 |
| `the space study's choices (Q)` | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 9 | 9 |
| `BB` | 0 | 1 | 1 | 6 | 0 | 0 | 0 | 0 | 8 |
| `DOC` | 0 | 2 | 3 | 3 | 0 | 0 | 0 | 0 | 8 |
| `MS` | 0 | 0 | 0 | 0 | 6 | 0 | 0 | 0 | 6 |
| `RQ` | 0 | 0 | 1 | 3 | 0 | 0 | 0 | 0 | 4 |
| `UX` | 0 | 1 | 0 | 3 | 0 | 0 | 0 | 0 | 4 |
| `W` | 0 | 0 | 0 | 2 | 0 | 0 | 1 | 0 | 3 |
| `research black box (BB-H1, BB-M1…)` | 0 | 0 | 0 | 3 | 0 | 0 | 0 | 0 | 3 |
| `PC` | 0 | 0 | 0 | 0 | 0 | 1 | 1 | 0 | 2 |
| `RUN` | 0 | 0 | 2 | 0 | 0 | 0 | 0 | 0 | 2 |
| `networking judges (NW)` | 0 | 0 | 0 | 1 | 1 | 0 | 0 | 0 | 2 |
| `P-E, P-L` | 0 | 0 | 0 | 1 | 0 | 0 | 0 | 0 | 1 |

### By department

| Round | NET | SEC | BB | RUN | DOC | UI | UX | ARCH | Total filed | Real | Fixed in the round |
|---|---|---|---|---|---|---|---|---|---|---|---|
| Round 4 | 17 | 8 | 12 | 11 | 20 | 20 | 25 | 19 (7 with the second designs) | 132 | 132 placed; none turned down | 68 Done, 65 of them seen fixed in round 5; 31 of the 132 in Testing at `2fe3ce8` |
| Round 5, so far | 13 | 9 | 7 | | 11 | 10 | | | 50 | 50 placed; none turned down | none Done yet; three in Testing, mended by the lead (DOC-27 to DOC-29) |

Where each round's tickets are now, and how severe they were filed. A row whose name ends in `-r5` is that department's round 5 file; stability and the critic have not filed yet:

| Department | Filed | Critical | High | Medium | Low | Done | Testing | Doing | Ready | Backlog | Won't do |
|---|---|---|---|---|---|---|---|---|---|---|---|
| ARCH | 19 | 0 | 0 | 8 | 11 | 0 | 1 | 0 | 9 | 9 | 0 |
| BB-r5 | 7 | 0 | 1 | 1 | 5 | 0 | 0 | 0 | 6 | 1 | 0 |
| BB | 12 | 0 | 1 | 2 | 9 | 11 | 0 | 0 | 1 | 0 | 0 |
| DOC-r5 | 11 | 0 | 2 | 3 | 6 | 0 | 3 | 0 | 8 | 0 | 0 |
| DOC | 20 | 0 | 3 | 7 | 10 | 20 | 0 | 0 | 0 | 0 | 0 |
| NET-r5 | 13 | 0 | 0 | 7 | 6 | 0 | 0 | 0 | 9 | 4 | 0 |
| NET | 17 | 0 | 2 | 10 | 5 | 14 | 0 | 1 | 1 | 1 | 0 |
| RUN | 11 | 0 | 3 | 3 | 5 | 0 | 9 | 2 | 0 | 0 | 0 |
| SEC-r5 | 9 | 0 | 1 | 2 | 6 | 0 | 0 | 0 | 9 | 0 | 0 |
| SEC | 8 | 0 | 0 | 2 | 6 | 8 | 0 | 0 | 0 | 0 | 0 |
| UI-r5 | 10 | 0 | 0 | 5 | 5 | 0 | 0 | 0 | 10 | 0 | 0 |
| UI | 20 | 0 | 3 | 7 | 10 | 15 | 0 | 0 | 3 | 2 | 0 |
| UX | 25 | 0 | 6 | 13 | 6 | 0 | 21 | 4 | 0 | 0 | 0 |
| **All** | 182 | 0 | 22 | 70 | 90 | 68 | 34 | 7 | 56 | 17 | 0 |

### The program

| Round | Commit | Tests | Board binary (of 12,000,000 bytes) | Idle memory | Jobs | Ways | Numbers measured |
|---|---|---|---|---|---|---|---|
| Baseline | `2ee50c7` | 1,771 (core 116, router 1,368, concepts 5, server 282) | 7,738,472 (64 %) | 5.5 to 6.6 MB on the board (round 2, an older build); 12.6 to 18.5 MB on the Mac | 29 | 41 | 162 |
| Round 4 | `8437f28` (the last code merge is the web lane, `ee61a38`) | 1,788 | 7,821,304 (65 %) | on the Mac, by RUN: 14.2 MB after start, 21.3 MB after every page (budget 20 MB), 37.0 MB in a soak; not measured on the board | 29 | 41 | 162 on the job pages, and wickd's own at `/api/wickd` |
| Wave 1, five lanes merged | `705b380` | 1,842 (core 116, router 1,403, concepts 11, server 312) | 7,957,832 (66 %) | not measured again as a whole; the firewall builder measured the heap after every page at 2.28 MB, from 7.18 (RQ-H3) | 29 | 41 | not counted again |
| Wave 1, eight lanes merged | `61805ed` | 1,877 | 8,052,728 (67 %) | on the Mac, by the steady builder: 9.8 to 10.0 MB after start, 14.4 to 14.7 MB after every page (20.1 to 20.4 before), 1.4 MB of heap in use after a soak. With block lists chosen, about 1.6 MB more whatever they hold (the shield builder; 14.9 MB before for one list). Not measured on the board | 29 | 41 | not counted again |
| Wave 1b, health merged | `eb716bf` | 1,891 | 8,101,352 (68 %) | not measured again: the health lane keeps no new history | 29 | 41 | each check gained its jitter and its tests lost lately; wickd's own gained the wait before a request and answers not taken |
| Wave 1b, structure merged | `c81df48` | 1,910 | 8,102,376 (68 %) | not measured again: the structure test is not in the program | 29 | 41 | not counted again |
| Wave 1 whole: sixteen lanes merged | `16ff8a0`, the build round 5 tests | 2,017 | 8,301,344 (69 %) | not measured again as a whole. The Status page answers 937 times a second at one client where it answered 194 (RUN-7, the rest builder) | 29 | 41 | not counted again |
| The joins lane merged | `2fe3ce8`: **the lead's gate was running; the lead fills this row** | the lane's own gate: 2,026 | the lane's own: 8,305,496 (69 %) | not measured again | 29 | 41 | wickd's own times are kept to the microsecond |

### The code rule's nine numbers

"No spaghetti" as numbers, since `c81df48` held by a test in the gate
(`server/src/structure.rs`; decision A161). The limits are the architect's proposal and the
owner's to move (OW-25). A number over its limit is a row in the test's list of known
exceptions, each with a ticket; the list may only shrink (A163). From
[b2-structure](../judging/b2-structure.md).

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

The test listed 71 known exceptions at `c81df48`. Sizes grew between the two counts because
wave 1's merges came before the gate did. Number 6 stands exactly at its limit: one more copy
of 8 lines anywhere fails the gate, until ARCH-18 mends its four pairs (about 380 then). Since
then the machine, rest and links lanes each brought a long function under 100 lines, the ux
lane brought `html.rs` under 1,500, and each deleted its row: the list holds 67 at `16ff8a0`.
In round 5 the security department found a hole in number 9: it counts only `machine.run(`, so
a `std::process::Command` in a server file is never measured (SEC-16).

### Features ([features.md](features.md))

| Round | Commit | Built | Partly | Missing | Not planned | Out of reach | All | Built or partly, of what is not decided against |
|---|---|---|---|---|---|---|---|---|
| Baseline | `2ee50c7` | 166 | 33 | 77 | 43 | 2 | 321 | 66 % (partly counts half; 182.5 of 276) |
| Round 4 | `8437f28` | 155 | 49 | 90 | 41 | 2 | 337 | 61 % (179.5 of 294) |
| Sixteen lanes merged; storage and hosting in scope | `16ff8a0` | 180 | 31 | 103 | 36 | 2 | 352 | 62 % (195.5 of 314) |
| Round 5 so far (five of seven departments) | `2fe3ce8` | 179 | 32 | 103 | 36 | 2 | 352 | 62 % (195 of 314) |

"Built" fell by eleven: the departments showed eleven built features to be only partly there.
The web merge finished two more, and RUN then showed those two to be partly there as well.
Sixteen features were added: twelve from the architect's designs and the departments' gaps,
four from the owner's bar and round 4's "not covered" lists. [features.md](features.md) names
each row.

The sixteen merged lanes moved 25 features to built, nineteen that were partly there and six
that were missing: the Wi-Fi's country and its channels, the channel map, a join code, a door
for chosen senders, a cap on one device's connections, lists by address, pausing the ad block,
big lists, exemptions that work and come back at boot, a lossy link told, a web check that a
sign-in page cannot fool, other name records, a public name at more providers, a switch for
security fixes, installing in one step, the lab on a laptop, a phone in every layout, the
chapters, the course, pages that keep answering. One more went from missing to partly: each check's jitter. Each reads "in
Testing" in the catalogue until round 5 has looked. Five departments have looked: the rows
they saw working read "seen in round 5" now. One state changed: trying wick on a laptop
(14.25) went from built to partly, because a door, ad block, a backup and the guest network
still cannot be finished there (UI-21).

**The owner widened the scope** on 2026-12-01 (decision A164): storage and hosting are in.
Five rows that read "not planned" are planned now and read "missing" (13.1, 13.2, 13.8, 13.10,
7.33), and fourteen rows were added to section 13 for what a user expects there. With one
more row for taking wick off a machine (12.29), the catalogue grew by fifteen. Without those
rows and the five opened again the share would be 66 % (195.5 of 295); with them it is 62 %:
more was built, and more is wanted.

| Named area | built | partly | missing | not planned | out of reach | All |
|---|---|---|---|---|---|---|
| Sub networks | 12 | 8 | 7 | 1 | 0 | 28 |
| Tailscale | 7 | 3 | 11 | 1 | 0 | 22 |
| Ad block | 16 | 0 | 4 | 1 | 0 | 21 |
| Relays (every kind) | 5 | 1 | 11 | 6 | 0 | 23 |
| Monitoring and observability | 24 | 3 | 17 | 2 | 0 | 46 |
