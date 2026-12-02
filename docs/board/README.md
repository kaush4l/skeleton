# The board

Every known piece of open work on wick-router, in one place. First filled by the planner on
2026-12-01 at `dev/firmware` `2ee50c7`. Brought up to date at `8437f28`, after all eight
departments of round 4 filed and scored, the architect's first designs were merged and the
owner set the bar; again at `2fe3ce8`, after seventeen lanes of fixes merged, the architect's
second designs came in and the owner put storage and hosting in scope; at `2cfa9e2`, after
round 5 was whole, nine more lanes merged, and the hosting study and the architect's third
designs came in; and at `21f0ca8`, after 20 more merges (wave 4's last three lanes, wave 5's
thirteen), the two short looks that followed round 5, and the architect's decisions A187 to A206. The lead keeps it between those. What users expect, and where each feature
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
| `OW-` | a question for the owner that had no id | planner. OW-22, the space study as one item, is Q1 to Q9 now; OW-23 to OW-25 came with the second designs; OW-26 holds the third designs' smaller questions; OW-27 is the memory ledger against the small budget; OW-28 is more than one admin |
| `K-` | known from a member's, a department's or a builder's record, with no id of its own | planner. K-29 is O31 and O32 now; K-32 is DOC-21; K-41 to K-104 are what the builders asked of others, saw on the way or proposed as work, with three the architect saw; K-51 is SEC-15 now, and K-74 is UX-42, UX-43 and UX-45 |
| `SEC-9` on, `NET-18` on | round 5's tickets: a department goes on with its own numbers, in `issues/<department>-r5.md`; the two short looks after round 5 are `SEC-r5b.md` (SEC-18) and `BB-r5b.md` (BB-20 to BB-22) | the department; the planner gives each a row |
| `RM-`, `SR-`, `AD-`, `RC-` | the stories of the architect's third designs ([swarm-architect-3](../judging/swarm-architect-3.md) 8.2): rooms, the store, add-ons, reach | each sits under its epic, F-88 to F-92, and waits for the owner's answers; ARCH-20 to ARCH-26 are that record's seven tickets, to be copied into `issues/ARCH.md` by the lead |
| `H` + number | the fifteen choices of [the hosting study](../research/hosting.md) | the page the owner has; in the Owner list |
| `F-` | a feature users expect: [features.md](features.md) | planner; F-67 to F-82 came with the architect's designs and the departments' gaps; F-83 to F-85 are the owner's three epics; F-86 is the first-start path; F-87 is the uninstall the install builder proposed; F-88 to F-92 are the owner's storage and hosting epics (decision A164); F-93 is one more provider of a public name |
| `ST-`, `MS-`, `CR-` | the stories of the architect's second designs ([swarm-architect-2](../judging/swarm-architect-2.md) 1.7, 2.9, 3.7) | each sits under its epic and has its tier: ST under F-83 (the state view), MS under F-84 (the two memory scenarios), CR under F-85 (the code rule). Where a story is an `ARCH` ticket, the `ARCH` row carries it: MS-2 is ARCH-16, MS-3 ARCH-19, CR-3 ARCH-18, CR-4 ARCH-13, CR-5 ARCH-14, CR-6 ARCH-15 |
| `Q` + number | the nine choices of [the space study](../research/space.md) | the page the owner has; in the Owner list |

The stories of the architect's first designs (N1…, T1…, R1…, M0…) are named in the last cell
of the ticket that carries each. Its proposed decisions P-1 to P-47, and the builders' own, are
in "Lanes and order".

---

## Owner

One list, ordered by how much work waits on each answer. The groups follow the order the work
comes in: the nine choices of [the space study](../research/space.md), which is the page the
owner has now; the picks wave 2 needs; what the second designs ask; the fifteen choices of
[the hosting study](../research/hosting.md), whose page for the owner is published; then the
older questions.
Inside a group, the answer that frees the most comes first. "Waits" counts the tickets that
cannot start, or cannot finish, without the answer. The first choice is the advice, where
there is one. Nothing that waits on a question moves until the owner answers.

**What blocks work today.** Four of the study's nine choices block the memory scenarios
(F-84): **Q1, Q3, Q5 and the second half of Q7**. The other five block nothing: the study's
first option is built as a named default, and the owner curates the number when ready.
**OW-19** holds the one High that has no lane (UI-3). **OW-15** and **O25** hold 21 of
wave 2's tickets between them. **OW-7** holds the first run of `wickd install` and every
number only the board can show. **H1 and H5** hold storage and hosting: 35 stories and four of the
architect's tickets under five epics, and nothing of them is built before the owner answers.
H2, H4, H7, H8, H10, H13 and H14 each hold one or two stories more; the other six set order
and defaults. **OW-27** is new and touches the memory scenarios: at today's caps wickd's memory
adds up to 61.2 MiB, over the study's 48 MB for a small router.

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
| OW-27 | space study | wickd's memory at today's caps adds up to 61.2 MiB; the study's small budget is 48 MB. Which gives? | (a) halve the one largest line: answers nobody has taken yet may hold 16 MiB, not 32 (`answers_held_most_mib`); the sum is then about 45 MiB. (b) keep 32 MiB and raise the small budget: a crowd of slow clients is what the line guards against (RUN-12). (c) leave both until the board has measured real memory (RUN-4, RUN-5) | 2 | MS-7's test holds today's sum under 72 MiB and no more; the profile's two budgets (MS-1, MS-4) are set against this number. Q2 (the budgets) and Q9 (connections at once) are the same question from the study's side | b4-steady, part 2, "MS-7: what is built, what waits"; the ledger: answers 2 MiB, answers not taken 32 MiB, one password check 19 MiB, wickd at start 8 MiB |
| OW-15 | wave 2 | Does Tailscale become a job of its own, and is it called the "Anywhere network"? | (a) a job of its own, with that name; (b) a job of its own, with a name the owner picks; (c) it stays a way of the tunnel | 12 | ARCH-5, then F-25, F-26, F-27, F-28, F-29, F-72, F-73, F-74; and F-30, F-23, F-24, which follow ARCH-5 | swarm-architect 2, 8; P-8 |
| O25 | wave 2 | Does each network get a name and address server of its own? | (a) yes: every routed network gets its own dnsmasq, with one folder for each network; (b) no: NetworkManager's one folder stays, so guests can look up home names and IPv6 runs on one network only | 9 | F-68, then F-69, F-70, F-71, F-38, NW3-01, F-9, F-17, F-19 | swarm-architect 1, 8; P-6; architecture O25 |
| OW-19 | wave 2 | A task that takes several jobs: one Keep for each, or one for all? | (a) a recipe: a few answers fill each job's form; the answers are kept, and each job's step is proposed, checked, applied and kept on its own when its turn comes; (b) one plan across jobs with one Keep, which changes "one change at a time" (A55) | 4 | F-7, UI-3 (a High: six plans to open a door), F-86, F-27. The second designs moved the recipes up: they are what makes several networks usable at all | swarm-architect 8; swarm-architect-2, its first table; P-7 |
| OW-18 | wave 2 | May the router send news by itself? | (a) yes: to the one place the owner armed, a few messages an hour at most, naming no device; arming a place is a high-impact plan; (b) no: news stays on the pages | 3 | F-46, then F-45 and F-74's message | swarm-architect 4, 8; P-17 |
| OW-16 | wave 2 | May wick ever turn Tailscale off? | (a) yes: only by the owner's own plan, from a session that does not come in through it, undone by itself without Keep; never a logout; (b) never: by hand, as today | 2 | F-25 (its Connected switch), F-73 | swarm-architect 2, 8; P-9 |
| OW-17 | wave 2 | May each device's history be kept? An earlier decision (A99) said never | (a) only when the owner turns it on: the owner alone sees it, for a set number of months, never through the numbers door or an agent; (b) never | 1 | F-47 | swarm-architect 4, 8; P-18 |
| OW-20 | wave 2 | Access point mode: may the uplink be bridged into the home network? | (a) no: the rule stays (today); (b) yes, as a recipe over five jobs, with what the gatekeeper guards changed. The architect gives no advice | 1 | F-4 | swarm-architect 3.1, 8 |
| OW-21 | wave 2 | Will the owner make the recordings the designs need, at the board? (Two shared networks at once; hostapd with more names; the whole Tailscale status; avahi's file; a Wi-Fi list after a scan; and, from wave 1, the firewall while a pause runs.) | (a) yes: each is cleaned by the script before it enters the repository; (b) later: the lanes build against made-up boards and say so | 0 | nothing stops: F-29, F-6, F-68, F-37 and F-1 work from made-up boards until then | swarm-architect 1.5, 2.6, 3.4, 4.6; b1-shield |
| OW-10 | wave 2 | What does "relay" mean in "a sub network, tailscale, ad block, relay"? | (a) the Wi-Fi relay: join another Wi-Fi and serve your own, as the board does today (the architect's reading); (b) the Tailscale kinds: offering a home network, a way out, a helper (the planner's reading); (c) the address relay (DHCP); (d) the finder: printers and TV across networks; (e) all of them | 0 | nothing: every kind has a place in the design. The answer sets the order inside the relay lane | [features](features.md) 9; swarm-architect 3.1 |
| OW-23 | second designs | What may an agent see of the state? | (a) everything open; for personal tables (devices seen, devices on the Wi-Fi, addresses handed out, the air, the system's log, the Tailscale network) and for who is at the door, the count only; nothing secret; (b) the same, and the rows the Devices page shows, for a token that has the owner's word to see who is at home (K-1); (c) nothing personal on any door: `look` is narrowed to match | 1 | ST-8 (the agent tool `state`) | swarm-architect-2 1.5, 7; P-23; black box, the short look: a `read` token without the word still gets the System page's log rows, a device's MAC joining the Wi-Fi among them |
| OW-24 | second designs | Does the owner's own state page show personal rows at once, or behind one more click? | (a) at once, as the design is drawn; (b) behind one more click | 0 | nothing: ST-6 builds (a), and the other is one switch | swarm-architect-2 7 |
| OW-25 | second designs | The code rule's three limits | (a) a function at most 100 lines, a file at most 1,500 lines outside its tests, nesting at most 6 levels: 71 known exceptions as built, each with a ticket; (b) the owner's own numbers: tighter makes the list of exceptions longer, looser makes it shorter | 0 | nothing: CR-1 is merged with (a), and each limit is one named constant the owner may move | swarm-architect-2 3.4, 7; P-29; b2-structure P-1; ARCH-15 |
| OW-28 | second designs | More than one admin, and an account that may only look: build it as designed? | (a) yes, as the admin access chapter has it ("More than one admin"). (b) one owner only, as today | 1 | F-65 | b5-door, its P-3; features 14.7 |
| H1 | hosting | What does "the proton kind" mean here? | (a) add-ons that wick supports, offered by hardware, over one general base; and, as a small extra, wick as a client of outside services (H13). (b) only the client reading: a provider's VPN as the way out and a cloud drive for copies, nothing hosted. (c) only the general base ("run anything"), no catalogue | 39 | everything of storage and hosting: the 35 stories under F-88 to F-92 and ARCH-20, ARCH-21, ARCH-25, ARCH-26. (b) would leave AD-11 and little else | the hosting study, "Choices for the owner"; swarm-architect-3 8.3 and 12 |
| H5 | hosting | Where does hosting's code live? | (a) a second package, `packages/addons`, built into the one `wickd` by default and left out by a build switch; about 1.0 to 1.4 MB, so the program would be 10.0 to 10.7 MB of 12,000,000 with the first designs' lanes. (b) more jobs inside the router package. (c) a second program with its own budget | 32 | AD-2 with ARCH-20, and through it every story that lives in the package: all of RM and SR, AD-3, AD-5 to AD-10 and AD-12, RC-1 to RC-4 and RC-6 | the hosting study, "Choices for the owner"; swarm-architect-3 8.3 and 12 |
| H2 | hosting | How does a hosted thing run? | (a) a room is a sandboxed systemd service, and Podman makes the same room for images (40.7 MB installed, only when the owner turns images on). (b) Podman for everything. (c) small virtual machines. (d) Docker: not advised | 2 | RM-7, and AD-10 behind it; the room module's two adapters (RM-1) are written for (a) | the hosting study, "Choices for the owner"; swarm-architect-3 8.3 and 12 |
| H4 | hosting | May anything outside the catalogue be hosted? | (a) yes, as "host your own": images only, in the same room, off until the owner writes one line in `wickd.json` by hand, and only where 2 GB are left after the reserve. (b) no: the catalogue only. (c) yes, with a hand on the box the first time | 2 | RM-7, and AD-10 behind it | the hosting study, "Choices for the owner"; swarm-architect-3 8.3 and 12 |
| H7 | hosting | What storage is required, and what is optional? | (a) a store that is its own file system for every add-on but the VPN: on a drive of its own by default, on the system drive only as a fixed-size image, never on a router's flash; stores wick prepares are btrfs. (b) ext4 everywhere: no kept moments, no size for a shelf. (c) wick never formats | 2 | SR-3 and SR-6; SR-4 and SR-5 stand on (a) | the hosting study, "Choices for the owner"; swarm-architect-3 8.3 and 12 |
| H8 | hosting | Is stored data encrypted by default? | (a) yes on stores wick prepares, with a key file on the system drive and a recovery passphrase shown once. (b) no by default; the owner turns it on. (c) yes, with a passphrase typed on the admin page after every start | 2 | SR-3 and SR-6 | the hosting study, "Choices for the owner"; swarm-architect-3 8.3 and 12 |
| H10 | hosting | How do people with their own tailnet, or with no mesh at all, reach a service? | (a) reach by the room's own address first; then a mesh door for each service, once a session is tied to its address (ARCH-23); then a WireGuard end of wick's own. (b) invite them into the owner's tailnet. (c) Tailscale Services: a name, an address and a certificate for each service | 1 | RC-4 | the hosting study, "Choices for the owner"; swarm-architect-3 8.3 and 12 |
| H13 | hosting | Outside services: the second reading | (a) a provider's WireGuard file as a plan in the tunnel job now; a cloud drive as a place for the second copy later. (b) neither. (c) both now | 1 | AD-11 | the hosting study, "Choices for the owner"; swarm-architect-3 8.3 and 12 |
| H14 | hosting | Who turns on the Raspberry Pi's memory controller? | (a) the owner, by hand, from the exact line the page shows: wick writes no boot file. (b) wick, by a plan with a restart: the one plan Keep could not undo. (c) `wickd install` offers it as a step | 1 | RM-3's words for a Pi | the hosting study, "Choices for the owner"; swarm-architect-3 8.3 and 12 |
| H3 | hosting | Which add-ons come first? | (a) the Personal VPN, the store, streaming by direct play, the backup server with an append-only target, then file share and Time Machine. (b) file share first, as every router does. (c) only the three the owner named, no file share | 0 | the order of AD-5 to AD-10, not whether they start | the hosting study, "Choices for the owner"; swarm-architect-3 8.3 and 12 |
| H6 | hosting | How much memory is kept back for routing? | (a) worked out once by the plan that turns hosting on, shown in it, then the owner's number; never under 256 MB. (b) a fixed share: half. (c) fixed numbers by profile: 256 MB small, 1,024 MB roomy | 0 | a default in RM-3; the third record also asks for the floor itself (OW-26) | the hosting study, "Choices for the owner"; swarm-architect-3 8.3 and 12 |
| H9 | hosting | What does the mesh see by default? | (a) nothing: each add-on asks who may reach it when it is turned on, and "home only" is offered first. (b) every add-on open to the owner's whole mesh. (c) home sees nothing either: every device is named | 0 | a default in RC-1 | the hosting study, "Choices for the owner"; swarm-architect-3 8.3 and 12 |
| H11 | hosting | Which hardware classes get hosting at all? | (a) machines with systemd and at least 256 MB left after the reserve: a Pi with 2 GB or more, the board, any PC; flashed OpenWrt routers get the Personal VPN and known servers, and say why. (b) also write the procd way now. (c) roomy machines only | 0 | what AD-1's judge says; feature 13.26 | the hosting study, "Choices for the owner"; swarm-architect-3 8.3 and 12 |
| H12 | hosting | What may "known servers" do to a machine wick does not own? | (a) ask and point, never change: a name, a health check, a wake-up packet, who on the mesh may reach it, and its use as a place for copies. (b) also read its state with a read-only token. (c) names only, as today | 0 | the reach of RC-5 and SR-7 | the hosting study, "Choices for the owner"; swarm-architect-3 8.3 and 12 |
| H15 | hosting | Is the owner's password enough to turn hosting on? | (a) for add-ons of the catalogue, yes: apply mode, the password asked again, and an agent's plan waits for the owner; "host your own" also needs the line in `wickd.json`. (b) the line for all hosting. (c) the password for everything | 0 | a rule in RM-3 and RM-7 | the hosting study, "Choices for the owner"; swarm-architect-3 8.3 and 12 |
| OW-26 | hosting | What the third designs ask beside the fifteen choices: the words (add-on, room, store, shelf, kept moment, second copy, known server); whether old kept moments are removed by a rule; whether a door from the internet may ever lead to a room; whether streaming may stand on the home network until the finder exists; the floor of the reserve, and the bounds of the board check | each has the architect's proposal: the words as written; yes, by the counts the owner set; yes, by the owner's own line on the door forwarding page; the owner's call; 256 MB | 0 | defaults and names in RM-3, RM-8, SR-5, AD-6 and RC-1; none stops a story from starting | swarm-architect-3 12, items 2 to 6; the owner, 2026-12-01, twice; decision A164 |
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

Four lanes run, each on its branch: **the look, second round, part 2** (`dev/b5-look`),
**state, part 2** (`dev/b5-state`), **ARCH-4** (`dev/b5-arch4`) and **the pages builder's small
follow-up** (`dev/b5-pages`). Round 6 runs on the head that has the look's and the state
lane's part 2: [round-6.md](round-6.md) lists each of these rows under the department that
takes it when its lane merges. A row that says "in part" is merged for its larger half, and
its "Waits for" cell says what is left.

| id | Title | Severity or tier | Size | Lane | Waits for | Source |
|---|---|---|---|---|---|---|
| ST-7 | `GET /api/state` and `/api/state/<table>` | T3 | S | state, part 2 (`dev/b5-state`) |  | swarm-architect-2 1.7; under F-83; the send limit it waited for is merged (RUN-3, in Testing) |
| ST-9 | The ties: a job page's own state, each stage's state on `/lifecycle`, and `docs/state.md` made from the code | T3 | S | state, part 2 (`dev/b5-state`) |  | swarm-architect-2 1.6 and 1.7; under F-83; its parts outside the look's files |
| K-98 | A plan with a problem shows a kept secret as "(hidden)" going to "(none)": a refused plan has empty settings, and the secrets are compared against them | Low | S | pages, a small follow-up (`dev/b5-pages`) |  | b5-bits needs; `server/src/lifecycle.rs` `setting_changes`; seen with the hosting token beside a refused change. The bits builder found the pages builder's other reading (six fields not marked `empty_keeps`) not real: core already keeps a secret sent empty, and tests pin it |
| K-105 | The state list shows 0 rows for a table whose rows it does not count: the journal's lines and the machine's tables read as empty | Low | S | state, part 2 (`dev/b5-state`) |  | b5-state needs 1; `core/src/state.rs` `Counted.rows` as a value that may be unknown, drawn "-" |
| K-106 | The State page is in no menu: it is reached by its address only; on a phone its wide tables scroll inside their box | Low | S | the look, second round, part 2 (`dev/b5-look`) |  | b5-state needs 2 and 3; `server/src/html.rs` `TOOLS` (a fifth tool, and its sign in `style.css`); the layouts' files cannot hold a path. The design wants each row as a short block on a phone (UX-3's shape) |
| UX-39 | The Keep banner looks like a note: the same amber, the seconds as body text, two banners stuck together, the float shadow at rest | Low | S | the look and pages (in part, merged `d13cf98`, `0e054af`); the rest: the look, second round, part 2 (`dev/b5-look`) | the rest: a bar that drains with the keep window | UX, round 5; `style.css`; with UX-26; the Keep banner stays in view, and the applied page no longer repeats the Keep line |
| UX-36 | Blur where it does no work: the rail and the sheets; with no GPU the page scrolls at 2 to 5 frames a second | Medium | S | the look, part 1 (in part, merged `d13cf98`); the rest: the look, second round, part 2 (`dev/b5-look`) | the rest: a "Glass: off" choice in Layout and theme | UX, round 5; the rest of UX-6; `style.css`; no blur on the rail and the two sheets |
| K-16 | Column names scroll out of sight on long tables | Low | M | the look, second round, part 2 (`dev/b5-look`) |  | swarm-ux round 1 open |
| UX-40 | Once scrolled, the top 22 px of the window is a band of flat colour that cuts the glow | Low | S | the look, second round, part 2 (`dev/b5-look`) |  | UX, round 5; `style.css`; after UX-7 |
| UX-41 | A chip and a fold's row give the pointer no answer; 17 chips make a strip 2,502 px long | Low | S | the look, second round, part 2 (`dev/b5-look`) |  | UX, round 5; `style.css` |
| UX-47 | A plan's "What changes" puts the new value 579 px from the name; code wells cut long lines with no sign | Low | S | the look, second round, part 2 (`dev/b5-look`) |  | UX, round 5; the rest of UX-16; `style.css`, `table.diff` |
| UX-48 | The calm preferences on the new layers: sheets cut in one frame; a sheet stays 86 % under reduced transparency; bars stay 58 % under forced colours | Low | S | the look, second round, part 2 (`dev/b5-look`) |  | UX, round 5; `style.css` |
| UX-49 | The phone's top bar: "Log out" is its largest thing on every screen | Low | S | the look, second round, part 2 (`dev/b5-look`) |  | UX, round 5; `style.css` |
| UX-50 | Frosted, not liquid: nothing in the glass changes shape | Low | M | the look, second round, part 2 (`dev/b5-look`) |  | UX, round 5; `style.css:62`; the critic: the one Low that decides whether the owner's word "liquid" is met |
| K-14 | The dark-bar skin's grey notes are below AA contrast (3.75 to 3.95 to 1) | Low | S | the look, second round, part 2 (`dev/b5-look`) |  | swarm-ux needs; the same file as UI-7 |
| K-17 | The live graphs page has no top bar and no time axis; the import's form is drawn the same way | Low | M | the look, second round, part 2 (`dev/b5-look`) |  | swarm-ux open 12; UI "known"; UX-24 holds the rest; UX-46 and UX-43 are the same pages |
| K-18 | The phone's tab bar: one name takes three lines | Low | S | the look, second round, part 2 (`dev/b5-look`) |  | swarm-ux open 20; UX-15 holds the rest; UX-31 is its last word |
| K-19 | The concepts page leaves holes beside a short panel | Low | S | the look, second round, part 2 (`dev/b5-look`) |  | swarm-ux open |
| K-24 | The board page's radio table wraps into tall rows on a phone | Low | S | the look, second round, part 2 (`dev/b5-look`) |  | swarm-board needs |
| K-36 | Column heads that say the thing twice ("expert term / term", "driver / driver") | Low | S | the look, second round, part 2 (`dev/b5-look`) |  | the critic's round 1, note 16; still so; the critic, round 5: words other lanes own; it stays open however good the stylesheet is |
| UX-46 | Three pages have no frame at all; two keep the title in a card; a quiet connection takes a full row among half-width graphs | Low | S | steady, part 1 (in part, merged `5a93cf5`); the rest: the look, second round, part 2 (`dev/b5-look`) | the rest: three pages with no frame, and a quiet connection's full row | UX, round 5; the rest of UX-24; the two titles are above the card since steady's part 1 merged; K-17 is the same pages |
| ARCH-4 | The board in a test has no module: one helper copied 33 times, 46 hand-made boards | Medium | L | ARCH-4 (`dev/b5-arch4`) |  | ARCH; ARCH-1 is merged. It takes ARCH-1's left-over check with it: a board with three networks; every lane in a job's folder is merged, so it runs alone in the jobs' tests |
| K-92 | The header table of `pages.rs` does not list the two state routes | Low | S | pages, a small follow-up (`dev/b5-pages`) |  | b5-state needs; `/state` and `/state/<table>` in the table that names every route |

**Merged in part, and no running lane holds the rest.** They stay here so the open half is
not lost; each cell says which lane takes it, or what it waits for.

| id | Title | Severity or tier | Size | Lane | Waits for | Source |
|---|---|---|---|---|---|---|
| ARCH-17 | What the machine said is kept once per job: the same answer is asked and kept up to twenty times | Medium | L | lifecycle, second round, part 1 (in part, merged `ee02c86`); the rest: the jobs' sweep | the rest: "parsed at most once". Each job still parses the shared answer in its own `Way::see`; a parsed form that hangs off the answer needs twenty-odd way files | ARCH; P-24. What is left of RQ-H4, RQ-H3 and RQ-M1, which merged in the builders' own shapes: one answer per question, counted, capped, parsed once. Also the first cap of the small scenario and the `answers` table of the state view; `take_look`'s extra copy goes with it (b1-lifecycle); The rest lane is in: it can start. The rest builder saw one more thing for it: the Status page still looks again under the lock, once in each reuse time; as built: a full refresh on the recorded board runs 83 programs where it ran 192, and keeps 137,761 bytes where it kept 619,910. `ANSWERS_KEPT_MOST` and `SURVEY_KEPT` are constants until K-80; W-3's age of a survey is the same carrying: an answer's own facts reaching the job |
| ARCH-1 | The inside networks are one idea spread over ten jobs and one program file | Medium | M | ARCH-1 (in part, merged `7c66ae7`); the rest: with ARCH-4 | the rest: the ticket's second check, one made-up board with three networks on which every per-network page lists three. It waits for ARCH-4, the board in a test as a module; `with_guest_network` moves there too | ARCH; the architect's N1; P-1, P-2; The machine lane is in: it can start; It also holds the folders of the gatekeeper, the Wi-Fi, the guest network and admin access: their production code names the main bridge; as built: `packages/router/src/networks.rs`; 21 places in 13 files named a network, none does now, and a test holds it. The server's own names for the bridge are left (`config.rs`, `install.rs`, `cli.rs`) |
| ARCH-18 | Small departures from the lifecycle's order and names: 11 ways, 12 pages, 9 checks, two command builders | Low | S | ARCH-1 and roads (in part, merged `7c66ae7`, `8400749`); the rest: the jobs' sweep | the rest: the order of eight ways (the three uplink ways are done), `draw_page` to `page` in twelve jobs, the nine checks' names, two command builders; nine lines a file of the fourth pair stay (the roads builder's P-1: a default for `check_file` in the `Job` trait, for the architect); the `wick-ifb` redirect's words are written twice in traffic shaping | ARCH; the architect's CR-3; RS-09 is its `page` and `draw_page` half. Lines written twice stand at 500, exactly the gate's limit: its pairs go first, and take the count to about 380. As they stand at `2fe3ce8`: `name_lookup/upstream.rs:79-90` and `:103-120` with `resolved_dot.rs`, `home_network/routed.rs:68-82` and `:89-98` with `nm_bridge.rs` (ARCH-1's folders); `traffic_shaping/htb_fq_codel.rs:56-77` with `cake.rs`, `uplink/mod.rs:366-385` with `load_balancing/mod.rs` (roads and pairs). The order and names wait for the sweep; three pairs and most of the fourth are gone: lines written twice fell from 500 to 400 with ARCH-1's two |
| K-53 | Two glossary rows the steady builder proposed were never added: "answer not taken" and "waiting before wickd turns to a request" | Low | S | docs, second round (in part, merged `5f07eb1`); the rest: the lead, and the stories | the rest: folding "lost lately" into the "drop" row changes a row of `GLOSSARY.md`, which is the lead's; the ten rows of the second designs come with their stories | b1-steady, "Glossary rows added"; the health builder asks that the `drop` row and its new row on loss be folded into one (b2-health); the second designs propose ten more rows, which come with their stories (swarm-architect-2 6) |
| BB-L3 | The agent's schema promises more than is checked | Low | M | door (in part, merged `c6490d8`); the rest: a design first | the rest: `outputSchema` for the seven tools that return structured content, with a contract test for each, so it needs a design of its own (the architect); then door, second round | research-blackbox L3; BB saw its merged part in round 5; `outputSchema` is on its list to 9.5 |
| NET-17 | No latency-under-load or jitter measurement to go with the shaper | Medium | M | health (in part, merged `eb716bf`); the rest: monitor | the rest: delay while the line is busy, with F-81, after ARCH-2. The health builder's design note says how: the uplink's bytes beside each answer, a busy mark, busy against idle, and a test that fills the line only as a button | NET; same root as F-81; each check's jitter is merged; its jitter was seen mended by NET in round 5 |
| RUN-4 | Idle memory after every page in three layouts is 21.3 MB (budget 20 MB; the README says 14.9 MB) | Medium | M | steady (its layer's part merged `61805ed`) | the board: 14.4 to 14.7 MB after every page on the Mac now (20.1 to 20.4 before); musl decides | RUN; O31; the budgets are the owner's choice Q2; RUN could not check it in round 5: it needs the board. On the Mac: 15.1 MB after 632 pages, where it was 21.3 |
| RUN-5 | Soak memory 37.0 MB against the builder's 25.8 MB | Medium | S | steady (its layer's part merged `61805ed`) | the board: 1.4 MB in use after a 3-minute soak on the Mac (5.3 before); musl decides | RUN; O31; RUN could not check it in round 5: it needs the board (musl) |
| BB-21 | Some of the web server's own refusals still come empty or as plain text; with a token, a malformed chunk gets no answer at all | Low | M | steady, part 2 (in part, merged `58a95d8`); the rest: with BB-7, the owner's | the rest: no answer to a malformed chunk sent with a token goes with BB-7 (refusing a chunked body with 411: the owner's word). An empty 400 or 431 for a malformed or oversized head stays the framework's: decision A174 names the exception | BB, the short look; the rest of BB-15. Mended: GET and DELETE at `/mcp` answer 405 with a JSON-RPC body, and the skins' 404 has the asker's shape |
| ARCH-3 | A change in flight is three modules the lifecycle keeps in step by hand | Medium | M | lifecycle, second round, part 2 (in part, merged `a31cf96`); the rest: install, third round | the rest: one place still writes on the machine outside a plan: `boot.rs`, loading the first guard at boot (`put_back_guard`). Its row in the structure test stays | ARCH; it closes RQ-M3 with the lifecycle builder's P-1 and P-2, and takes RQ-M5's last place in `boot.rs`; it goes before F-46 and F-79. Two tests say "only the applier runs a command" now (the structure test's number 9 and the lifecycle's own text search): one can go here (b2-structure); as built: the keeper holds the change in flight, and four of the five places go through one door (`lifecycle::outside_a_plan`), each allowed only to write or only to remove |
| UX-45 | Tiles are 104 to 168 px by page; two hold a sentence | Low | S | pages, part 1 (in part, merged `e86d931`); the rest: the jobs' sweep | the rest: two tiles hold a sentence, which is the jobs' own words (with UX-42) | UX, round 5; the rest of UX-23; `server/src/concepts.rs:364` and `style.css` (b1-ux needs 4); the jobs' values (needs 7); a tile's name clamps to two lines |
| ARCH-13 | 26 of the server's 35 modules are one circle, through `main.rs` | Medium | M | steady, part 2 (in part, merged `454ab73`); the rest: lifecycle and pages | the rest: five server modules still go round. `lifecycle.rs:966` fetches the guard's fact from `boot` (the lifecycle lane's line), and `html` with `look` ends with ARCH-10 (the pages lane, running) | ARCH; the architect's CR-4; with ARCH-9. Two of its lines are in `lifecycle.rs` and one in `schedule.rs`, the lifecycle second round's files. Its deletion test no longer holds: without `main.rs` the server's circle is one of 22 modules now, not one of 10 and one of 7 (b2-structure); the structure test prints every use inside it. With it: the two `on_connect` functions that both find the TCP stream (b1-steady); The joins lane is in: it starts now. Its three uses in `lifecycle.rs` and `schedule.rs` are the lifecycle builder's to turn round, and `html.rs:53` with `look.rs:41` is the pages lane's; as built: `Wick` left `main.rs`, and the circle of server modules fell from 26 to 5 |
| MS-7 | The gate for both budgets: the ledger, the two memory runs, the crowd | T1 | M | steady, part 2 (in part, merged `58a95d8`); the rest: the board, and the owner | the rest: the two memory runs and the crowd's memory (Linux or the board only); the second profile after MS-1 (the owner's Q1). The ledger itself is over the small budget: OW-27 | swarm-architect-2 2.7 and 2.9; under F-84; P-28; the send limit is merged (RUN-3, in Testing); as built: a ledger adds up wickd's memory at its caps, table by table: 61.2 MiB today, held under 72 MiB by a test |
| W-3 | Keep the last scan answer a few minutes, so neighbours do not vanish after 30 s | Low | S | lifecycle, part 1 (in part, merged `ee02c86`); the rest: a small design in core | the rest: the page does not say how old a survey is. The age never reaches the job: `Ask` would return it beside the answer, and `Answers` keep it (b5-wifi need 1); or the server says "read N min ago" under any job's facts from the look's own time | swarm-wifi W-3; the Wi-Fi's two sentences no longer say "30 s" (`c82bd6c`) |
| UX-43 | A history's figures are still one sentence of 154 to 200 characters; the live graph has no time marks | Low | S | steady, part 1 (in part, merged `5a93cf5`); the rest: steady, third round | the rest: the live graph has no time marks (`graphs.rs`) | UX, round 5; the rest of UX-9; the figures are tiles since steady's part 1 merged (after the critic looked); K-74 was the planner's row for it |

## Testing

Merged on `dev/firmware` with the gate green, and not yet seen mended by a department.
**Round 6 checks all of these**: [round-6.md](round-6.md) has each department's list, with
where each ticket's own steps are. A ticket seen mended moves to Done; one that is not goes
back to Ready, with what was seen.

Eighteen more are merged in part and stay in Doing: fifteen with no lane for the rest,
three whose rest is in a lane that runs (UX-36, UX-39, UX-46).

| id | Title | Severity or tier | Size | Lane | Waits for | Source |
|---|---|---|---|---|---|---|
| RQ-H2 | Slow work under the lifecycle's lock: one page slows every other | High | M | web (merged `ee61a38`) | the lead's word | research-quality; RUN's "Builder's number / my number" |
| RQ-M4 | Journal lines written on the one async worker | Medium | S | web (merged `ee61a38`) | the lead's word | research-quality |
| RQ-L5 | The pool of threads for slow work has no bound | Low | S | web (merged `ee61a38`) | the lead's word | research-quality |
| O16 | No limit on how many connections one home device may open to the router | Medium | S | firewall (firewall, merged `9989354`) | round 5's re-check | architecture O16 |
| K-6 | The Wi-Fi page shows what the board's radio can do, and plans refuse what it cannot | Low | M | wifi (wifi, merged `705b380`) | round 5's re-check | swarm-board "Not done" |
| W-1 | The channel map on the Wireless network page | T2 | S | wifi (wifi, merged `705b380`) | round 5's re-check | swarm-wifi W-1; A151 |
| P-L1 | The Guide links to the course | Low | S | flow (flow, merged `cb51a6b`) | round 5's re-check | swarm-learn P-L1 |
| CR-1 | The structure test: the code rule's nine numbers held in the gate, with one list of known exceptions that may only shrink | T3 | M | structure (merged `c81df48`) | round 5's re-check | swarm-architect-2 3.5 and 3.7; under F-85; P-29. As built: 71 known exceptions, each with a ticket, and three ways to fail. Three of its rows said "none yet" for a ticket: K-55 and K-60 are those now. A fourth way to fail is proposed (K-61) |
| ARCH-14 | Two small circles: one line in the router package, and core's types | Low | S | structure (merged `c81df48`) | round 5's re-check | ARCH; the architect's CR-5: no circle is left in core or in the router package. The last use was turned round when the machine lane merged, and `firewall.rs` no longer hands the number on |
| CR-2 | The code rule in the documents a builder reads: the order and the names in `writing-a-job.md`, the layers in `lifecycle.md`, the job-by-step table made from the code | T3 | S | structure (merged `c81df48`) | round 5's re-check | swarm-architect-2 3.3 and 3.7; under F-85. The rule is `writing-a-job.md` 3.1; the tables are in `lifecycle.md`, held by a test |
| K-44 | The DD-WRT import tells an agent "High" where every other tool says `high` | Low | S | rest (merged `521ce78`) | round 5's re-check | b1-door needs 8; the rest of BB-L5; mended with the rest lane (`8daf337`) |
| F-55 | Install wick in one step (`wickd install`) | T1 | M | install (merged `c74dc8f`) | round 5's re-check | features 12.12; drop-in 2. `wickd install` shows the README's steps as a plan, `--apply` takes them, and a second run upgrades; with no home bridge the first guard is held, so SSH is not cut off (DOC-2). Never run on a Linux machine: the owner's first run is under "With the owner". Security reads `server/src/install.rs` in round 5: as root it runs `groupadd`, `useradd`, `install`, `chown`, `chmod` and `systemctl` by bare name |
| K-4 | A service name the admin pages answer to is not refused | Low | S | links (merged `2aed58c`) | round 5's re-check | parity, hosting Status; the rule has one home since the joins lane merged (K-68). NET could not check it in round 5: its lab publishes no admin names |
| K-65 | The lab says on no page what it still pretends | Low | S | ux (merged `16ff8a0`) | round 5's re-check | b2-machine needs 2, and its P-1 (decision A167); mended with the ux lane: the list is a line under the banners on every page of the lab |
| K-63 | wickd's own answer times read 1 ms for anything under 1 ms: `Reading::Microseconds` is not built | Low | S | joins (merged `2fe3ce8`) | a look after round 5: the round tests `16ff8a0`, the build before this merge | b2-rest needs 5; the rest of RUN-6: the rest builder's patch, applied whole. The history graph still rounds up to a whole millisecond (K-75) |
| K-64 | No server test walks UI-4's check: on the lab, a kept gatekeeper lets a Wi-Fi plan offer Apply, and Backup finds the job files | Low | S | joins (merged `2fe3ce8`) | a look after round 5: the round tests `16ff8a0`, the build before this merge | b2-machine needs 3; `handler_tests.rs`: on the showcase board in apply mode the gatekeeper is kept, a Wi-Fi plan offers Apply, and Backup plans |
| K-59 | A link that loses tests is told as a slowdown: the timeline's lane and the Status card say "slowdown" alone, and loss has no kind of its own | Low | S | ux and joins (merged `16ff8a0`, `2fe3ce8`) | a look after round 5: the round tests `16ff8a0`, the build before this merge | b2-health needs 1 and 2, and decision A165. The timeline says "slow or lossy", and the Status card says a slowdown may be many tests with no answer. Loss has no kind of its own, by A165; the badge's word is UX-20's rest |
| K-70 | The Backup form says a pasted backup may have 50,000 lines, which no request limit can carry: about 3.2 MiB against 1,024 KiB at the most | Low | S | joins (merged `2fe3ce8`) | a look after round 5: the round tests `16ff8a0`, the build before this merge | b3-pages, seen, its need 8; decision A171. Mended by the field's words: the number stays 50,000, because a sealed copy at the default largest backup is about 43,700 lines, and the field and the chapter say the request limit cuts first |
| K-68 | The rule "a name the router's own pages answer to" is written twice: in name lookup and in hosting | Low | S | joins (merged `2fe3ce8`) | a look after round 5: the round tests `16ff8a0`, the build before this merge | b3-links needs 1: `net::is_an_admin_name`; name lookup and hosting call it, and hosting's copy is gone |
| K-25 | Four simple pages link the stylesheet without its version | Low | S | ux and pages (merged `16ff8a0`, `c847705`) | a look after round 5: the round tests `16ff8a0`, the build before this merge | swarm-web needs. Mended on the way: every simple page starts with `html::bare_page_start`, which links the stylesheet by its version. Seen by the planner in the code at `2fe3ce8` and on the saved pages of `16ff8a0` |
| DOC-27 | `architecture.md` A61 names `last_undo_by_itself`, which is gone, and says what A169 reversed; A37 still names `FAIL_CLOSED` | Low | S | the lead (merged `d1a4686`) | the documents department's next look | DOC, round 5; the rest of DOC-13; mended by the lead the same day |
| DOC-28 | `docs/plan.md` is one merge behind and contradicts itself on install, the known exceptions and Wave D | Low | S | the lead (merged `d1a4686`) | the documents department's next look | DOC, round 5; mended by the lead the same day |
| DOC-29 | The CHANGELOG's round 4 section miscounts departments and lanes, and lists DOC-4, DOC-13 and K-1 as wholly fixed | Low | S | the lead (merged `d1a4686`) | the documents department's next look | DOC, round 5; mended by the lead the same day |
| DOC-23 | Lesson 14's steps 2 and 3 fail on this build: the lab answers `modinfo` now, so the modules are "present" and the speeds give a plan | High | S | docs, second round (merged `5f07eb1`) | a look after round 5: it merged after the round's build (`16ff8a0`) | DOC, round 5; `docs/learn/14-speed-and-fairness.md:101-107`, `:163-165`; `docs/manual/traffic-shaping.md:118-121`. LN-6's mend changed what the lab says; K-39's test would have caught it |
| DOC-26 | The engineer's manual is behind the merges: the guard is not the outermost layer, `LONGEST_VALUE` is gone, and new modules, routes, tasks and fields of `Wick` are missing | Medium | M | docs, second round (merged `5f07eb1`) | a look after round 5: it merged after the round's build (`16ff8a0`) | DOC, round 5; `docs/engineering/` |
| DOC-30 | The gatekeeper chapter's IPsec option says "On (the default)", then "Default: off" | Low | S | docs, second round (merged `5f07eb1`) | a look after round 5: it merged after the round's build (`16ff8a0`) | DOC, round 5; `docs/manual/gatekeeper.md:554`, `:562-564` |
| DOC-31 | Four sentences of 38 to 53 words remain in lessons 6 and 9 | Low | S | docs, second round (merged `5f07eb1`) | a look after round 5: it merged after the round's build (`16ff8a0`) | DOC, round 5; the rest of DOC-19; `docs/learn/06-dhcp.md`, `09-sharing-one-address.md` |
| DOC-22 | The Pi page's "if you are locked out" step locks the owner out again at the next boot: NetworkManager's drop-in still wants the guard | High | S | docs, second round (merged `5f07eb1`) | a look after round 5: it merged after the round's build (`16ff8a0`) | DOC, round 5; `docs/boards/raspberry-pi.md:192-194`, the step DOC-2's mend added; the same commands are in the install builder's record. First in the lane; mended by hand steps: the page's way back undoes all three loaders of the first guard, and a test reads the units and `boot.rs` for them. The one command the builder wished for came with K-76 (`wickd install --apply --first-guard-off`, in Testing); the page still gives the hand steps |
| DOC-24 | Six pages still say `wickd install` is proposed or not built, one of them served in the Guide | Medium | S | docs, second round (merged `5f07eb1`) | a look after round 5: it merged after the round's build (`16ff8a0`) | DOC, round 5; K-67 is the same root: nothing points at the command either; mended in the builder's files; the last place is one cell of `docs/parity.md`, the lead's (K-83) |
| DOC-25 | `concepts.md`, `architecture.md` section 8 and a comment in `mcp.rs` still give five or six agent tools, and `read` as look only | Medium | S | docs, second round (merged `5f07eb1`) | a look after round 5: it merged after the round's build (`16ff8a0`) | DOC, round 5; the rest of DOC-4. K-45's comment in `mcp.rs:278` ("All six tools") is part of it; mended in `concepts.md`, the admin access chapter and `mcp.rs`; three places in `architecture.md` are the lead's (K-83) |
| DOC-32 | Small slips: a section number in `flashing.md`, lesson 16's "yes", the tunnel way's reads, a stale curl comment, the README folder map's four units | Low | S | docs, second round (merged `5f07eb1`) | a look after round 5: it merged after the round's build (`16ff8a0`) | DOC, round 5; mended but for one stale comment at the head of `jobs/hosting/nm_dnsmasq_curl.rs` (K-82) |
| NET-19 | A hosts list that sinks to 127.0.0.1 (pgl.yoyo.org, someonewhocares) is read as empty | Medium | S | shield, second round (merged `cdd89bc`) | a look after round 5: it merged after the round's build (`16ff8a0`) | NET, round 5; NET-9's mend went too far; `jobs/blocklist/mod.rs:866`, `:899-904`. A bug a user meets: first in the lane |
| NET-18 | The IPv6 exemption sends questions from the home's own (ULA) addresses to an internet server, and the gatekeeper drops them: exempt devices' IPv6 lookups time out | Medium | S | shield, second round (merged `cdd89bc`) | a look after round 5: it merged after the round's build (`16ff8a0`) | NET, round 5; the rest of NET-2; `jobs/blocklist/dnsmasq_hosts.rs` `exempt_text` and `check`. The smallest fix refuses it with a reason and stays in the folder; mended the first way: refused, with why, while no home bridge has an address from the provider. The board shows the rest: which source a device picks on a delegated prefix |
| NET-23 | The public name's IPv6 record points at the router itself, where no IPv6 door leads | Medium | S | security (merged `a241d6c`) | a look after round 5: it merged after the round's build (`16ff8a0`) | NET, round 5; hosting's `ipv6_record`; the same file as SEC-9, so the helper lane takes it; features 5.18; mended by refusing: while wick's guard runs with no door opened on the router, the IPv6 record is refused with the reason. Naming a home device's address waits for K-72; security saw it fixed in its short look; networking's own look is round 6's |
| SEC-17 | The release binary carries the builder's home folder and user name in 289 strings | Low | S | security (merged `a241d6c`) | a look after round 5: it merged after the round's build (`16ff8a0`) | SEC, round 5; the release profile and `.cargo/config.toml`; the board build is made the same way; security's short look: the board build is clean; a macOS build still names its builder, and `writing-a-job.md` gave the build without the remap. The docs lane mended that line since (`9bf85c2`) |
| K-11 | A plan's change list does not say why a line shows "(hidden)" | Low | S | lifecycle, second round, part 1 (merged `ee02c86`) | a look after round 5: it merged after the round's build (`16ff8a0`) | swarm-learn needs 7; NET saw it hide which Wi-Fi lines go. The rows are made at `lifecycle.rs:1416-1428`, so it moved from the pages lane to the lane that holds the file |
| K-56 | A timetable's target jobs are planned from a look that may be `look_cache_seconds` old, while the plan's own job always gets a fresh one | Low | S | lifecycle, second round, part 1 (merged `ee02c86`) | a look after round 5: it merged after the round's build (`16ff8a0`) | swarm-architect-2 8 and 2.4; `lifecycle.rs:800`; harmless at 2 s. The test `a_plan_is_made_from_a_fresh_look` closes it before MS-4 raises the number |
| ST-1 | The declaration and the one renderer: a table as data (its names, what a row is, its columns, its cap, its steps), drawn for a viewer | T3 | M | ST-1 (merged `17f8292`) | a look after round 5: it merged after the round's build (`16ff8a0`) | swarm-architect-2 1.4 and 1.7; under F-83; P-21, P-23. A new file, `core/src/state.rs`, so it meets no lane; the builder's choices where the design was open are in b4-st1 (eight of them); `state_rows_shown` is declared by ST-6 in `config.rs` |
| K-41 | Pictures are drawn while the monitor's lock is held, and the channel map asks the machine (`iw`) there: a slow answer holds up the health tick and every page with a picture | Medium | S | steady, second round, part 1 (merged `5a93cf5`) | a look after round 5: it merged after the round's build (`16ff8a0`) | b1-wifi needs; `monitor.rs:203` `with_pictures`; the family of RQ-H2; the severity is the planner's. The same function is the deepest nesting in the code (ARCH-15). First in the round's first part, before ARCH-9 reshapes the file |
| K-47 | Three small costs the builders left: the Status page copies the whole layout on every view, the System page keeps its own 60 s copy of the chain check on top of the journal's, and finding a way at recovery builds all 29 jobs | Low | S | steady, second round, part 1 (merged `5a93cf5`) | a look after round 5: it merged after the round's build (`16ff8a0`) | b1-lifecycle and b1-door, seen; `pages.rs:523` (the Status page's handler copies the layout), `:818` `chain_facts_for`; the rest of RQ-L2. Its third part, `registry.rs:195` `find_way`, is a changed function in a shared file: the lead's word, or the jobs' sweep; two parts mended. The third, `registry::find_way` building all 29 jobs, is a changed function in a shared file and waits for the lead's word; its third part is one changed line in the shared `registry.rs`: `find_way` builds all 29 jobs with `built()` where `one(job)` builds the one it needs (`registry.rs:219-221`) |
| K-75 | wickd's answer-time graph still rounds each time up to a whole millisecond | Low | S | steady, second round, part 1 (merged `5a93cf5`) | a look after round 5: it merged after the round's build (`16ff8a0`) | b3-joins, seen; `steady.rs:1003`; the rest of RUN-6, now that a reading may be in microseconds (K-63) |
| NET-20 | With sharing on, the shared road keeps sending new flows to an uplink whose link is down | Medium | S | roads (merged `8400749`) | a look after round 5: it merged after the round's build (`16ff8a0`) | NET, round 5; `jobs/load_balancing/`; the kernel's `ignore_routes_with_linkdown` is never set. A bug a user meets; proved on the board (pull a cable); the sharing step sets the kernel's `ignore_routes_with_linkdown` and undo puts the old value back. The board must show it (pull a cable). The page still takes NetworkManager's word for a link that is down (K-88) |
| NET-28 | CAKE: ATM and PTM links keep overhead 0, and Ethernet lacks `mpu 84` | Low | S | roads (merged `8400749`) | a look after round 5: it merged after the round's build (`16ff8a0`) | NET, round 5; `jobs/traffic_shaping/`, the `cake` lines; mended for CAKE; the HTB way's size table has the same gap (K-89) |
| F-87 | Take wick off a machine again in one step (`wickd uninstall`): what it removes, what it keeps | T2 | M | install, second round (merged `2cfa9e2`) | a look after round 5: it merged after the round's build (`16ff8a0`) | b3-install, its proposed ticket; features 12.29. It keeps the settings, the journal and its key, the backups and root's own record unless the owner types a second word, and says that loaded rules stay until the next boot; `wickd uninstall` shows its plan and `--apply` takes it; the stores stay unless `--erase` and the typed word. Not run on Linux |
| K-67 | Nothing in the engineer's manual or the course points at `wickd install`; the units' own comments still list the commands by hand; the gatekeeper's chapter does not say that a first guard enabled later loads over kept rules until the next boot | Low | S | docs and install, second rounds (merged `5f07eb1`, `2cfa9e2`) | a look after round 5: it merged after the round's build (`16ff8a0`) | b3-install, needs and seen; the CHANGELOG has its line since `6dec101`; DOC-24 is the same root |
| K-80 | Two new bounds on what wickd keeps were constants: the machine's answers (2 MiB) and how long the last survey is shown (5 min) | Low | S | steady, second round, part 1 (merged `5a93cf5`) | a look after round 5: it merged after the round's build (`16ff8a0`) | b4-lifecycle needs 1; done by steady's part 1: `answers_kept_most_kib` and `survey_kept_minutes` are parameters, and a build-time check holds the defaults to the lifecycle's; P-27 |
| SEC-18 | Install writes over a unit the owner masked, silently | Low | S | shield and links, small (merged `af9db91`, `cb82f2d`) | round 6 ([round-6.md](round-6.md)) | SEC, the short look (`issues/SEC-r5b.md`). Install leaves a masked unit as it is and says so; only `--first-guard-on` unmasks the guard; a first guard the owner masked is held at boot. Shown on the recorder, never run on Linux |
| BB-20 | `connections_kept_free` at or above `most_connections` less one is taken without a word, and then every address gets one connection only | Low | S | steady, second round, part 2 (merged `454ab73`, `55e2cba`, `f6cc787`, `58a95d8`) | round 6 ([round-6.md](round-6.md)) | BB, the short look (`issues/BB-r5b.md`); a setting that leaves too few places is refused at start |
| BB-22 | A wrong-type value in `wickd.json`'s `tuning` is refused without naming its key | Low | S | steady, second round, part 2 (merged `454ab73`, `55e2cba`, `f6cc787`, `58a95d8`) | round 6 ([round-6.md](round-6.md)) | BB, the short look; a wrong kind of value names its setting |
| RQ-M3 | Keep and undo hold by convention, not by types | Medium | M | lifecycle, second round, part 2 (merged `a31cf96`) | round 6 ([round-6.md](round-6.md)) | research-quality; ARCH-3 is the deepening that closes it; the five places are the structure test's number 9; RUN saw its merged part in round 5; the keeper holds the change in flight by type now (the builder's P-1) |
| RQ-M5 | Program flow decided by matching English sentences | Medium | M | lifecycle, second round, part 2 (merged `a31cf96`) | round 6 ([round-6.md](round-6.md)) | research-quality; on the architect's shortest list for code structure. How each plan ended is a value, and the pages read no sentence of the journal. One place is left, found by the joins builder: `main.rs` `apply_kept_once` counts failures by the words of `boot::apply_kept`'s sentences. A value per job goes with ARCH-3, in lifecycle's second round; the boot stage answers with a value for each job; no place counts by a sentence's words |
| ARCH-12 | The timetable's approvals live inside the lifecycle | Low | S | lifecycle, second round, part 2 (merged `a31cf96`) | round 6 ([round-6.md](round-6.md)) | ARCH; one home for the next standing approval, so before O19's work |
| K-52 | The test that keeps the server out of the jobs' modules never reads `main.rs`: it stops at a file's first `#[cfg(test)]`, and `main.rs` has one at line 51 | Low | S | lifecycle, second round, part 2 (merged `a31cf96`) | round 6 ([round-6.md](round-6.md)) | b1-shield second pass, seen; `boot.rs:1024`, `:1041`. The structure test reads every file now (CR-1, merged), so this older test can go, or be mended |
| K-71 | After Keep, the page names a job's next step by reading its badges: a job cannot say its next step as a value | Low | S | lifecycle, second round, part 2 (merged `a31cf96`) | round 6 ([round-6.md](round-6.md)) | b2-rest, its P-2; UI-10 is met without it today. A `Job::next_step` in `core/src/job.rs`, answered by the blocklist and read by `finish_keep`; the blocklist's own answer is added after shield's second round merges; a job states its own next step as a value, and UI-28 is mended with it |
| UI-28 | "Kept: one more step" is shown for a warning that is no step ("sysctl could not be read") | Low | S | lifecycle, second round, part 2 (merged `a31cf96`) | round 6 ([round-6.md](round-6.md)) | UI, round 5; `server/src/lifecycle.rs`, the Keep sentence of UI-10's mend; K-71 is its cure: a job says its next step as a value |
| BB-16 | For a way that is not in use, a borrowed MAC, a tunnel address and peer lines are not checked for shape | Low | S | lifecycle, second round, part 2 (merged `a31cf96`) | round 6 ([round-6.md](round-6.md)) | BB, round 5; the rest of BB-M1; the fields are the uplink's `cable_mac` and the tunnel's `wg_address` and `wg_peers`. Where a way's fields are checked while another way is drawn is `concept.rs`: the builder says whether the check belongs there or in the two jobs |
| W-4 | A timetable note that reads as news, not as a failure | Low | S | lifecycle, wifi and steady (merged `a31cf96`, `66a000e`, `f6cc787`) | round 6 ([round-6.md](round-6.md)) | swarm-wifi W-4; a timetable's better-channel note is news, in the runner, on the Schedules page, in the Wi-Fi job's word and on the banner |
| UI-22 | At a desk the Simple layout's menu rail is first on screen and last for the keyboard: 37 to 153 presses of Tab | Medium | S | pages, second half, part 1 (merged `e86d931`) | round 6 ([round-6.md](round-6.md)) | UI, round 5; WCAG 2.4.3, 1.3.2; `server/src/html.rs`: `nav#menu` comes after `main` in the page |
| UI-23 | The banners that ask for a decision are below AA: Keep, Undo now and the banner links, 3.39 to 4.39 to 1 | Medium | S | pages, second half, part 1 (merged `e86d931`) | round 6 ([round-6.md](round-6.md)) | UI, round 5; WCAG 1.4.3; `server/src/skins/dark-bar.css`, `style.css` (night) |
| UI-24 | In the Tabs and Side menu skins on a phone, the "On this page" chips (16 px) and the "?" notes (18 px) are too small and too close | Medium | S | pages, second half, part 1 (merged `e86d931`) | round 6 ([round-6.md](round-6.md)) | UI, round 5; WCAG 2.5.8; `server/src/skins/blue-tabs.css`, `dark-bar.css`; UI-8 mended the header only |
| UI-30 | The keep countdown gives a screen-reader user no warning before it ends, then reloads the page under them | Low | S | pages, second half, part 1 (merged `e86d931`) | round 6 ([round-6.md](round-6.md)) | UI, round 5; WCAG 2.2.1; `server/src/html.rs` `KEEP_SCRIPT` |
| K-42 | "On this page" lists a heading once for each anchor before it: Uplink says "The road to the internet now" three times and "The port" three times | Low | S | pages, second half, part 1 (merged `e86d931`) | round 6 ([round-6.md](round-6.md)) | b1-wifi needs; `core/src/screen.rs` `on_this_page`; seen again by the planner at `8e71689`; same root as UI-13, which mended one page; still so on the build of `16ff8a0`; the ux builder says it is a few lines |
| K-73 | "How a change happens" ends in an ellipsis in the phone's tab bar: the tool needs a name of nine letters or fewer | Low | S | pages, second half, part 1 (merged `e86d931`) | round 6 ([round-6.md](round-6.md)) | b1-ux needs 1, and its P-1; the rest of UX-15; the lead's word: the name is "Lifecycle". UX-31 is the same root |
| UX-31 | The phone's tab bar cuts its fourth word on every screen: "How a c…" | Medium | S | pages, second half, part 1 (merged `e86d931`) | round 6 ([round-6.md](round-6.md)) | UX, round 5; the rest of UX-15; same root as K-73: the tool is named "Lifecycle" (the lead's word) |
| BB-L1 | Invisible characters are echoed two ways | Low | S | pages, second half, part 1 (merged `e86d931`) | round 6 ([round-6.md](round-6.md)) | research-blackbox L1; seen again by BB at `7db7acf`; BB saw it again in round 5, in a name record too |
| UI-16 | Door forwarding: a bad address marks all four cells, calls the row a "Line", and protocol is free text | Low | S | pages, second half, part 1 (merged `e86d931`) | round 6 ([round-6.md](round-6.md)) | UI; not started. The firewall builder wrote the change in three parts (b1-firewall, needs): the reader names the column it failed on, only that cell is marked, and a column with a fixed set of words is drawn as a choice. `Changes` is in `core/src/field.rs` since the structure lane merged; UI saw it still open in round 5 |
| K-37 | The rest of BB-L10: an empty name shown as a change; unknown layout values ignored without a word; one problem said once per line | Low | S | steady and pages (merged `5a93cf5`, `e86d931`) | round 6 ([round-6.md](round-6.md)) | research-blackbox L10, its rest. Two parts are in core, the pages lane's files: an empty name shown as a change (`core/src/screen.rs:544`), one problem said once per line (`core/src/field.rs:340`). The layout part is in `pages.rs` (`:168`, `:173`, `:1808`), steady's file; BB saw both parts again in round 5; all three parts are merged; BB saw the `/prefs` part fixed in its short look. A cookie that names a layout that has gone still gets the default without a word |
| BB-L8 | On list forms the text box silently beats the rows | Low | S | pages and steady (merged `e86d931`, `454ab73`) | round 6 ([round-6.md](round-6.md)) | research-blackbox L8; a list changed two ways at once is refused; UI-17's rest is what that refusal now does to a suggested row |
| UI-26 | The page that asks the password again names no change, has no way back, and is a POST answer titled "Confirm" | Low | S | steady and pages (merged `5a93cf5`, `e86d931`, `454ab73`) | round 6 ([round-6.md](round-6.md)) | UI, round 5; `server/src/pages.rs` `confirm_page`; the page names the change, shows "What changes" and leads back to the plan; the password asked again takes the focus |
| UX-44 | The list of drops has no swatch, and says "slowdown" where its lane says "slow or lossy" | Low | S | steady and pages (merged `5a93cf5`, `e86d931`) | round 6 ([round-6.md](round-6.md)) | UX, round 5; the rest of UX-20; the row has its mark and the badge says the lane's word since steady's part 1 merged; the swatch has its rules; merged after the critic looked |
| UI-14 | One word for two things and two words for one: Shield and Shields, Safety rules and Hardening presets | Low | S | ARCH-1, lifecycle, pages and docs (merged `7c66ae7`, `ee02c86`, `e86d931`, `9bf85c2`) | round 6 ([round-6.md](round-6.md)) | UI. All four places are mended: the gatekeeper's card and its chapter say "Spoofing guards", the Simple layout says "Hardening presets", and a turned-down plan names the job by its title |
| K-77 | A known tuning key written at the top of `wickd.json` stops wickd from starting: the owner is left with no admin page | Medium | S | steady, second round, part 2 (merged `454ab73`, `55e2cba`, `f6cc787`, `58a95d8`) | round 6 ([round-6.md](round-6.md)) | b4-steady, its P-1; the root of UI-25. wickd should take the key as if it stood under "tuning", write one journal line, and say on every page to move it; an unknown key still stops the start. First in part 2 (the lead's order); wickd starts, takes the key as tuning, and says on every page to move it |
| ARCH-9 | Every part of wickd with its own memory adds a lock to `Wick` and lines to `main.rs` | Low | M | steady, second round, part 2 (merged `454ab73`, `55e2cba`, `f6cc787`, `58a95d8`) | round 6 ([round-6.md](round-6.md)) | ARCH; before F-51 adds another part, and before ARCH-2 moves the monitor onto its seam |
| ST-4 | wickd's own memory: each part counts its tables (rows, bytes, bytes at the cap) and gives rows for a viewer | T3 | M | steady, second round, part 2 (merged `454ab73`, `55e2cba`, `f6cc787`, `58a95d8`) | round 6 ([round-6.md](round-6.md)) | swarm-architect-2 1.7 and 4; under F-83; P-28. One function added at the end of seven server files; the lifecycle builder's need 2 says what it reads of the answers kept: `Lifecycle::said()`, `Said::questions(now)`, `Said::bytes()` (b4-lifecycle); nine tables wickd keeps in memory are declared, each beside its owner; one list gathers them under one lock at a time. The page is ST-6, in the state lane |
| RUN-12 | 256 clients that never read still stop every other client for 25.7 s, and memory in use reaches 384 MB | Medium | M | steady, second round, part 2 (merged `454ab73`, `55e2cba`, `f6cc787`, `58a95d8`) | round 6 ([round-6.md](round-6.md)) | RUN, round 5; `server/src/steady.rs`. Measured on `16ff8a0`; BB-14's kept places merged since and may shorten the wait, which RUN must see. The bytes one unsent answer may hold are not bounded; while the server is nearly full an answer nobody takes is cut after 2 s, and past 32 MiB of untaken answers a new request gets 503 before its page is made (the builder's P-6). Counted in tests; the memory run is stability's to repeat |
| K-86 | Nothing on a page says the first guard is held: once the home network exists, the router boots with no guard of wick's until the owner types one command | Medium | S | steady, second round, part 2 (merged `454ab73`, `55e2cba`, `f6cc787`, `58a95d8`) | round 6 ([round-6.md](round-6.md)) | b4-install needs 1, which gives the banner's words and the two facts it reads (`boot::first_guard_held`, `boot::guard_on_machine`); install's plan and every boot's journal say it, a page does not. The severity is the planner's; a card says when the first guard is held and how to turn it on |
| UI-27 | DD-WRT import: Back still empties the pasted text, because the text box is `autocomplete="off"` | Low | S | steady, second round, part 2 (merged `454ab73`, `55e2cba`, `f6cc787`, `58a95d8`) | round 6 ([round-6.md](round-6.md)) | UI, round 5; the rest of UI-12; `server/src/dropin.rs` |
| K-40 | No soak and no never-reading-client test in the gate | Medium | M | steady, second round, part 2 (merged `454ab73`, `55e2cba`, `f6cc787`, `58a95d8`) | round 6 ([round-6.md](round-6.md)) | RUN, round 4 "not covered"; the steady builder's test for BB-1 is its seed; BB asks for more in round 5: a gate test that holds the connections full with each slow shape (never reading, reopening, an unfinished chunked body) and checks that another address is answered; on the stability department's list to 9.5 in round 5; three slow shapes of client cannot keep a second address out, and the gate runs a one-minute soak (its step 3b) |
| NET-25 | The DD-WRT importer still refuses a pool inside DD-WRT's own LAN as "must be inside the home network 10.77.0.1/24" | Low | S | flow and steady (merged `403b7b2`, `58a95d8`) | round 6 ([round-6.md](round-6.md)) | NET, round 5; the rest of NET-12; `dropin/dd_wrt.rs`; features 12.8; the importer checks the pool against DD-WRT's own home network, and the page says which parts wait for the Home network plan. A renumbering import can still wait on itself (K-92) |
| ARCH-23 | A session is not tied to the address it came from, and browsers do not keep cookies apart by door | Medium | S | door, second round (merged `73c0ebd`) | round 6 ([round-6.md](round-6.md)) | swarm-architect-3 8.1; `server/src/guard.rs` `Session.source` is kept and compared nowhere. Nothing is open today; it must be closed before anything else answers on the router's name (P-42). RC-4 waits for it; a login is good only from where it was made: the same IPv4 address, the same IPv6 /64, loopback as one place |
| RUN-13 | Four minutes of proposals fill the journal for 30 days; after that the monitor's outages and drops are only counted | Medium | S | door, second round (merged `73c0ebd`) | round 6 ([round-6.md](round-6.md)) | RUN, round 5; `packages/router/src/journal.rs:339-361`, `:665-679`; `server/src/health.rs:216-219`. Talk needs a share of its own, or a drop's two lines are door lines; talk has a share of its own in a full journal, so an outage line is always written (the first way). The second way, a drop's two lines as door lines, was not taken |
| BB-18 | An agent's `true` or `false` is answered "send on or off" for every field, names and numbers too | Low | S | door, second round (merged `73c0ebd`) | round 6 ([round-6.md](round-6.md)) | BB, round 5; `server/src/mcp.rs`, the type check of `changes` in `propose` |
| K-45 | Two comments say what the code no longer does: "All six tools" (there are seven), and that a refusal's journal line is dropped when the journal is full (it is a door line now) | Low | S | door, second round (merged `73c0ebd`) | round 6 ([round-6.md](round-6.md)) | swarm-architect-2 8; b1-door needs 9; `mcp.rs:278`, `helper.rs:121` (the shield lane's file). ST-8 adds the eighth tool and rewrites the first; its `mcp.rs` comment is in DOC-25 now |
| K-39 | No test keeps the numbers in the documents, or the course's lab steps, true | Medium | M | docs, second and third rounds (merged `5f07eb1`, `9bf85c2`) | round 6 ([round-6.md](round-6.md)) | DOC, round 4 "not covered"; same root as P-L2; DOC-3, DOC-6 and DOC-7 are what it would have caught; the docs builder's P-3: the lab half needs a harness over the server's handlers (`handler_tests.rs`, the rest lane's file today); on the documents department's list to 9.5 in round 5: it would have caught DOC-23; the test would have caught DOC-23 and DOC-3 (b4-docs); it cannot see the server's own words around a job; 124 of the course's 137 lab steps are marked and held to what the lab shows; the record lists the 13 that cannot be |
| K-81 | The engineer's manual still describes one look per job: five places are behind the answers kept once per question | Low | S | docs, third round (merged `9bf85c2`) | round 6 ([round-6.md](round-6.md)) | b4-lifecycle needs 3, which gives each line: `docs/engineering/ownership.md` 74, 99, 359, 402; `working.md` 230 |
| K-87 | Three places in the documents still name the old way to turn the first guard on | Low | S | docs, third round (merged `9bf85c2`) | round 6 ([round-6.md](round-6.md)) | b4-install needs 2 and 3, word for word: `docs/engineering/working.md:586`, `docs/manual/gatekeeper.md:370-371`; `GLOSSARY.md:484` and decision A170 are the lead's (with K-83). Then `cli.rs` can drop `--first-guard-anyway` |
| NET-24 | A network behind a home device (Road map) cannot reach the internet: the gatekeeper and the address sharing know only the home's own network | Medium | M | firewall, second round (merged `1222865`) | round 6 ([round-6.md](round-6.md)) | NET, round 5; `jobs/gatekeeper/nftables.rs:1272-1275`, `:734`; `jobs/address_sharing/nm_shared.rs:8`; the road map plans the road with no notice; a little easier since ARCH-1: the gatekeeper's adoption and the networks it serves come from one module (b4-arch1); a network behind a home device may go out when the owner made a road to it, and no other source may; a masquerade names its sources; the lab remembers a road a plan makes. The new rules never ran through `nft -c` (no nft on the Mac): the board's to show. A road behind a guest's connection is still dropped, with no word (K-99) |
| NET-27 | The IPv6 SYN limit is per address, not per /64, so one sender gets a fresh bucket for each address | Low | S | firewall, second round (merged `1222865`) | round 6 ([round-6.md](round-6.md)) | NET, round 5; the gatekeeper's `syn_senders_v6`; IPv6 doors take no senders either (its note) |
| K-50 | The gatekeeper's reader of its own table takes any `type` line inside a chain for the chain's own: a set written after a chain would be read as one | Low | S | firewall, second round (merged `1222865`) | round 6 ([round-6.md](round-6.md)) | b1-firewall, seen; `jobs/gatekeeper/nftables.rs:567` `chains_in`; latent: every set comes before the first chain today; NET-27 is in the same table |
| K-78 | The words "a door you opened" are written by the gatekeeper and read by hosting, each with its own copy | Low | S | firewall, second round (merged `1222865`) | round 6 ([round-6.md](round-6.md)) | b4-security needs 1; `jobs/gatekeeper/nftables.rs:1229`, `jobs/hosting/nm_dnsmasq_curl.rs:137`: name it once in `firewall.rs` |
| NET-30 | Counting IPv6 for each device fills its 1,024 places with temporary addresses and then stops counting | Low | S | firewall, second round (merged `1222865`) | round 6 ([round-6.md](round-6.md)) | NET, round 5; `jobs/usage/nft_counters.rs`: the sets have no timeout; the IPv6 counting sets forget a silent address after a day, and Usage says when a set is full |
| UI-21 | On the laptop showcase a door, ad block, a backup and the guest network still cannot be finished | Medium | M | machine, second round (merged `3270f8a`) | round 6 ([round-6.md](round-6.md)) | UI, round 5; the rest of UI-4; `packages/router/src/simulated.rs`: the lab does not remember a command's declared output file; features 14.25; it takes `simulated.rs` as a whole, so it goes before ARCH-4; on the laptop showcase a door, ad block, a backup and the guest network can be finished: the lab reads back what a plan writes and runs |
| ARCH-22 | A program that will not die holds one of the helper's places for ever | Medium | S | machine, second round (merged `3270f8a`) | round 6 ([round-6.md](round-6.md)) | swarm-architect-3 8.1; a fault in today's code: `packages/router/src/linux.rs` `wait_within` waits with no limit after the stop signal, so eight stuck programs stop every look and plan that needs root. Read in the code, not run; a program that will not die gives its helper place back after 2 s |
| UI-18 | Moving the address pool to its own dnsmasq starts with an empty range, then refuses it | Low | S | machine, second round (merged `3270f8a`) | round 6 ([round-6.md](round-6.md)) | UI; ARCH-1 is merged, so it can go; first of the Lows on the use department's list to 9.5 |
| BB-17 | The lease field states 0 to 31,536,000 seconds; the job refuses 1 to 119 and anything over 604,800 | Low | S | machine, second round (merged `3270f8a`) | round 6 ([round-6.md](round-6.md)) | BB, round 5; against decision A171: a field states what the job takes |
| NET-26 | Name records accept a CNAME beside other records of the same name, and MX or SRV that point at an alias | Low | S | machine, second round (merged `3270f8a`) | round 6 ([round-6.md](round-6.md)) | NET, round 5; `jobs/name_lookup/records.rs` `problems`; features 5.15 |
| K-30 | A port's top speed on a board wick does not know | Low | S | machine, second round (merged `3270f8a`) | round 6 ([round-6.md](round-6.md)) | swarm-board "Not done" |
| RUN-15 | A gate test that bounds wall time fails on a busy machine: the fastest of five `true` took 81 ms | Low | S | machine and small (merged `3270f8a`, `af9db91`) | round 6 ([round-6.md](round-6.md)) | RUN, round 5; `packages/router/src/linux.rs:493-507`, PC-1's test. Same root: the blocklist's quick-read test took 10.1 s against its 10 s at a load of 130 and failed a gate (b4-st1; `jobs/blocklist/dnsmasq_hosts.rs`), and the guard's old 5 ms test (RS-08, mended). One fix serves all: a test counts work, not time; both tests count work now, not time |
| K-66 | On a router where wick has written nothing yet, a form saved unchanged still plans a step: name lookup would write its files and restart the home network, health checks would "arm 0 checks"; both are rated high impact | Low | S | machine and health (merged `3270f8a`, `4445ff7`) | round 6 ([round-6.md](round-6.md)) | b2-rest, seen; seen again by the planner on the build of `c74dc8f`; `jobs/name_lookup/`, `jobs/health_checks/`. For NET to rate in round 5 |
| UI-25 | Admin access says to put `reauth_window_minutes` in `wickd.json`; doing that stops wickd from starting | Medium | S | steady, lifecycle and docs (merged `5a93cf5`, `a31cf96`, `454ab73`, `9bf85c2`) | round 6 ([round-6.md](round-6.md)) | UI, round 5; `jobs/admin_access/mod.rs:685` at `2fe3ce8`: the key lives under `tuning`. ARCH-1 holds the folder, so the sentence goes with it; a refusal that names the right place would be in `server/src/config.rs`, steady's file; the tokens-full sentence writes the key under "tuning", and a test follows the page's own advice; a known tuning key at the top of `wickd.json` no longer stops the start (K-77), so the sentences that name the key bare can be followed; the sentences in steady's, the lifecycle's and lesson 16's files say "tuning" |
| UI-29 | Making a backup is called "high impact: could cut someone off", so it asks the password again, while its own step says "Nothing anyone uses changes" | Low | S | flow, second round (merged `403b7b2`) | round 6 ([round-6.md](round-6.md)) | UI, round 5; `packages/router/src/jobs/backup/`: how the write is declared; mended by the words, not the rating: a sealed backup stays high impact because it holds every secret, and its step says both halves. The page that asks the password again still gives one reason for every high change (K-95) |
| K-43 | The DD-WRT importer still leaves out doors for chosen senders and the Wi-Fi's country, which wick has now | Low | S | flow, second round (merged `403b7b2`) | round 6 ([round-6.md](round-6.md)) | b1-firewall and b1-wifi needs; `dropin/dd_wrt.rs:922`, `:624`; features 12.8; the two parts of K-28 that can start. No running or planned lane holds `packages/router/src/dropin/` |
| K-46 | A bad pasted backup is answered with two problems: what is wrong with it, then "Paste the whole text of the backup to add." | Low | S | flow, second round (merged `403b7b2`) | round 6 ([round-6.md](round-6.md)) | b1-flow, seen; `jobs/backup/mod.rs:605`; seen again by the planner at `8e71689` |
| F-61 | Bring settings from OpenWrt | T2 | M | flow, second round (merged `403b7b2`) | round 6 ([round-6.md](round-6.md)) | features 12.9; a first reader: `uci export` text into the same import as DD-WRT's (name, time zone, home network, pool, the access point, uplinks, doors). It has no page yet: K-91 |
| K-85 | A public name's update server, or an update address of the owner's own, may resolve to the router itself or a home device: the provider's token would be sent there | Low | S | shield and links, small (merged `af9db91`, `cb82f2d`) | round 6 ([round-6.md](round-6.md)) | BB, round 5, "known" under SEC-15 (`127.0.0.1.nip.io` is planned); b4-shield, its P-2: the check and the pin SEC-15 gave the blocklist fit this fetch too; `jobs/hosting/` |
| K-82 | The comment at the head of the hosting way still says only deSEC's file holds a user and token, and shows the old curl command | Low | S | shield and links, small (merged `af9db91`, `cb82f2d`) | round 6 ([round-6.md](round-6.md)) | b4-docs needs 2; `jobs/hosting/nm_dnsmasq_curl.rs:18-22`; the last slip of DOC-32; seen by the planner at `7c66ae7` |
| SEC-15 | A list of your own may name a site that resolves to the router itself or a home device | Low | S | shield, second round, and small (merged `cdd89bc`, `af9db91`) | round 6 ([round-6.md](round-6.md)) | SEC, round 5; `jobs/blocklist/mod.rs:304-336`; K-51 was the planner's row for it (b1-shield); F-31's check reads the name, not what it resolves to; BB saw the same for a public name's update server (`127.0.0.1.nip.io`): the provider's token would go to the router's own address; the look now resolves each own list's name, refuses one that answers with the router's or a home address, and pins curl to the address it checked. The public name's update server has the same gap (K-85); security saw its first part fixed in the short look. Since then every network on the router's own interfaces counts as near, and a name with no answer is said on the page; what wick cannot know (a NAT in front that sends an address home) is said in both chapters |
| NET-29 | The join code of a WPA3-only network has no `R:1` | Low | S | wifi, second round (merged `66a000e`) | round 6 ([round-6.md](round-6.md)) | NET, round 5; `jobs/wireless_network/pictures.rs:121-127`; features 4.25 |
| K-55 | A job's folder reads a file by itself and names the machine: the Wi-Fi's pictures | Low | S | wifi, second round (merged `66a000e`) | round 6 ([round-6.md](round-6.md)) | b1-wifi, seen for the architect; b2-structure, seen; `jobs/wireless_network/pictures.rs:62` (the file) and `:35` (the machine); against the code rule's R6 and its layers. Its two rows in the structure test's list say "none yet": this is their ticket; ARCH-17 is merged: a picture can ask the store for its answers |
| RUN-14 | Pages grew 12 to 22 % since round 4, and the Wi-Fi page draws a third to two thirds slower | Low | S | wifi, second round (merged `66a000e`) | round 6 ([round-6.md](round-6.md)) | RUN, round 5; `/c/wireless-network`; the pages `html.rs` and `pages.rs` draw |
| NET-15 | No automatic channel: neither hostapd's own choice at start nor a planned move on a schedule | Medium | S | wifi, second round (merged `66a000e`) | round 6 ([round-6.md](round-6.md)) | NET; same root as F-14. The wifi builder: a choice at start needs the radio's own ability to pick (ACS) read first; a move on a timetable is O19's kind, and its ranking must count a radar channel's wait (600 s under ETSI rules); a channel chosen at start, never a radar channel. Nothing of it ran on a radio: the board's to show |
| F-14 | The router picks its channel by itself | T1 | S | wifi, second round (merged `66a000e`) | round 6 ([round-6.md](round-6.md)) | features 4.9; same root as NET-15. A choice at start needs no new rule; a move by itself on a schedule waits for O19 |
| K-54 | On the channel map, two loud names on the same channels are drawn on top of each other | Low | S | wifi, second round (merged `66a000e`) | round 6 ([round-6.md](round-6.md)) | b1-wifi, seen; seen again by the planner at `8e71689`: "Hotel-Staff" and "Hotel-Guest" start 10 px apart; features 4.8 |
| F-53 | A health check over HTTPS | T3 | S | health, second round (merged `4445ff7`) | round 6 ([round-6.md](round-6.md)) | features 11.31; a web check over HTTPS, asked of curl at the pinned address. It reads the whole page (K-93) |
| UX-26 | A change waiting for Keep goes out of sight: on a phone and on every job page the banner with the clock scrolls away, and nothing else says a change waits | High | S | the look, second round, part 1 (merged `d13cf98`) | round 6 ([round-6.md](round-6.md)) | UX, round 5; `style.css` (the banners' sticky rule), and where `html.rs` puts the banners |
| UX-27 | Tables: Devices is 1,063 px in a 762 px card with its actions out of sight; Tabs breaks an address in two; a phone breaks "through" and sets sentences flush right | High | M | the look, second round, part 1 (merged `d13cf98`) | round 6 ([round-6.md](round-6.md)) | UX, round 5; the rest of UX-3; `.table-wrap`, `skins/blue-tabs.css`; K-15 and K-16 are the same tables; Devices is a list of records and fits. A stuck first column is not built: a card is a see-through tint |
| UX-28 | In Safari's engine nothing folds: folds, help notes and menu sections open in one frame | High | S | the look, second round, part 1 (merged `d13cf98`) | round 6 ([round-6.md](round-6.md)) | UX, round 5; `style.css:126` and the `details` transition; seen in WebKit, not on a phone itself; folds, the rail and help notes move in WebKit's headless build; Safari itself and a phone were not seen |
| UX-30 | From 720 to 1439 px the bar is two rows (92 px) and the sticky rail sits 14 px under it | Medium | S | the look, second round, part 1 (merged `d13cf98`) | round 6 ([round-6.md](round-6.md)) | UX, round 5; `style.css`, the 720 px block |
| UX-32 | An open select list is see-through with sharp words behind it, runs 10 px off the bottom of a phone, and has 38 px rows on touch | Medium | S | the look, second round, part 1 (merged `d13cf98`) | round 6 ([round-6.md](round-6.md)) | UX, round 5; `style.css`, the `appearance: base-select` block |
| UX-33 | On a phone a select with long words is cut mid-letter and loses its chevron | Medium | S | the look, second round, part 1 (merged `d13cf98`) | round 6 ([round-6.md](round-6.md)) | UX, round 5; the rest of UX-21; `style.css` |
| UX-34 | In the night sheet the chosen theme's name is 3.2 to 1, and the sheet draws the segmented control another way than the form does | Medium | S | the look, second round, part 1 (merged `d13cf98`) | round 6 ([round-6.md](round-6.md)) | UX, round 5; `style.css`, `form.prefs .segmented` |
| UX-37 | On touch 18 row actions reach 32 px, the pace's segments 34, the file field 36 | Medium | S | the look, second round, part 1 (merged `d13cf98`) | round 6 ([round-6.md](round-6.md)) | UX, round 5; the rest of UX-25; `style.css`, the `pointer: coarse` block |
| K-15 | A wide table on a phone gives no sign that it scrolls | Low | S | the look, second round, part 1 (merged `d13cf98`) | round 6 ([round-6.md](round-6.md)) | swarm-ux open 11; the critic measured it again; with UX-27 (the critic's known item 11: Devices is 1,033 px in 360) |
| SEC-16 | The structure test's rule 9 counts only `machine.run(`: a `std::process::Command` in a server file is never measured | Low | S | structure, second round (merged `50110b2`) | round 6 ([round-6.md](round-6.md)) | SEC, round 5; `server/src/structure.rs:1306-1336`; `install.rs:633`, `:641`, `secrets.rs:220`, `load.rs:317`. It changes the rule itself, as K-61 does; on the security department's hygiene list; rule 9 counts every way a program is started, in the server and the router package, outside the files named for it |
| K-84 | The test that no job imports another stops at a file's first `#[cfg(test)]`: the production code of three jobs below it is never read | Low | S | structure, second round (merged `50110b2`) | round 6 ([round-6.md](round-6.md)) | b4-arch1, seen; `packages/router/src/registry.rs:303`; address pool, uplink and tunnel have a one-line `#[cfg(test)] mod` above their code. `networks.rs` reads past it; the same fault as K-52's; the test reads past a test module to the end of the file. Its twin in the documents test is K-94 |
| ST-2 | The machine's tables, the twelve most asked: a declaration and a rows function beside each reader | T3 | M | state (merged `202aafd`) | round 6 ([round-6.md](round-6.md)) | swarm-architect-2 1.7; under F-83. It adds lines to seven files of `programs/`; ARCH-1 moves code out of three of them |
| ST-5 | The disk tables: wickd's own files, and the files the ways declare | T3 | S | state (merged `202aafd`) | round 6 ([round-6.md](round-6.md)) | swarm-architect-2 1.7; under F-83; no file's text is in any answer |
| ST-6 | The page `/state` and `/state/<table>`, in the menu beside Lifecycle and Concepts | T3 | M | state (merged `202aafd`) | round 6 ([round-6.md](round-6.md)) | swarm-architect-2 1.5 and 1.7; under F-83; P-22: the list asks the machine nothing, a machine table at most its one question. OW-24 says whether personal rows show at once; UX-3 (tables that break words) is merged, in Testing; the state view has its page, `/state` and `/state/<table>`: 31 tables wick keeps or reads (9 in memory, 8 on disk, 14 on the machine), each with what a row is, where it is held, the number that bounds it, and which step writes and reads it. It is in no menu yet (K-106) |
| K-88 | The load balancing page takes NetworkManager's word for a link that is down, not the kernel's: the next hop's own flags are not read | Low | S | bits (merged `e2acc3a`) | round 6 ([round-6.md](round-6.md)) | b4-roads needs: `programs/ip.rs`, `struct Nexthop` gains `flags` (`linkdown`, `dead`, `onlink`); no lane holds the file |
| K-89 | The HTB way counts no overhead on an Ethernet line, and none for ATM unless the owner sets it: the gap NET-28 closed for CAKE | Low | S | bits (merged `e2acc3a`) | round 6 ([round-6.md](round-6.md)) | b4-roads, seen: `stab overhead 0 linklayer ethernet`; tc-stab(8) has `mpu` too; `jobs/traffic_shaping/` |
| K-96 | A road typed without its connection is planned again at every Check: the kernel always names the connection | Low | S | bits (merged `e2acc3a`) | round 6 ([round-6.md](round-6.md)) | b5-machine needs; `jobs/road_map/mod.rs` `Seen::has`: a road typed without `out` is compared as typed now |
| K-97 | DD-WRT's automatic channel (`wlX_channel=0`) is still imported as "wick has no automatic channel" | Low | S | bits (merged `e2acc3a`) | round 6 ([round-6.md](round-6.md)) | b5-wifi needs 2; a channel DD-WRT or OpenWrt chose itself comes across as chosen at start |
| UI-17 | A device row has no "skip ad block" or "open a door"; people type hardware addresses by hand | Low | S | health and pages (merged `4445ff7`, `0e054af`) | round 6 ([round-6.md](round-6.md)) | UI; same root as F-82; UI saw it still open in round 5; a device's row can skip the ad block or suggest an open door, and a suggested line can be edited in its row. On the lab the door's plan from Devices is then refused for the laptop's known limit (UI-3, UI-21), so Apply and Keep were not walked: the use department walks it in round 6 |
| F-82 | From a device's row: let it skip the ad block, or open a door to it | T2 | S | health and pages (merged `4445ff7`, `0e054af`) | round 6 ([round-6.md](round-6.md)) | features 11.15; same root as UI-17; a device's row can skip the ad block or suggest an open door, and a suggested line can be edited in its row. On the lab the door's plan from Devices is then refused for the laptop's known limit (UI-3, UI-21), so Apply and Keep were not walked: the use department walks it in round 6 |
| UX-29 | The bar cuts the page's title to the brand's width: "Wireless …" from 800 px, nothing from 720 to 799; the rail lights the wrong row on Gatekeeper | Medium | S | the look and pages (merged `d13cf98`, `0e054af`) | round 6 ([round-6.md](round-6.md)) | UX, round 5; the rest of UX-2; `style.css:475-495`, the rail's current row in `html.rs`; the bar keeps its title at every width, and a job's page opened plainly lights the item for the whole job |
| UX-35 | Pages UX-1 did not name: Status is 15 phone screens, Concepts 46, and a long plan prints one file twice with Apply at the very end | Medium | M | the look and pages (merged `d13cf98`, `0e054af`) | round 6 ([round-6.md](round-6.md)) | UX, round 5; `server/src/concepts.rs`; the Status page's view tree (`pages.rs`, `monitor.rs`: steady's); a plan's steps; Concepts is a shut row a job, a long plan folds its long code, and the Status page went from 16.6 phone screens to 3.8 |

## Ready

Each needs only a free place. Where "Waits for" names a lane, that lane holds the file and
the ticket starts when it merges; "the lead's word" means a running lane holds the file and
the ticket is not on its list. "Lanes and order" says which lane comes when.

| id | Title | Severity or tier | Size | Lane | Waits for | Source |
|---|---|---|---|---|---|---|
| BB-7 | A chunked body that declares more than the limit waits 5 s for 408 instead of 413 at once | Low | S | steady, second round, part 2 | the owner's word, or the lead's: refuse a chunked body with 411 (the steady builder's P-2 of round 1) | BB; the chunk's size is read inside actix, so no layer of wick's sees it; `steady.rs` is in no running lane; BB did not see it done in round 5, and BB-13 is on the same path: a chunked body that never ends; not done in part 1: BB-13 was mended without refusing chunked bodies. A chunk's size is read inside actix, before any layer of wickd; BB, the short look: now that BB-13 is mended it is only about a 5 s wait. The architect's verdict (`5f335ec`): BB-21's rest goes with it |
| O32 | A wickd that hangs is not started again (only one that crashes) | Medium | S | monitor | a check on the board after it is built | architecture O32; features 11.51; the architect's M2; P-20; swarm-web 7; the install lane is in, so the unit's file is free; a changed unit shows as an upgrade on every installed machine (b3-install); `main.rs` is free since steady's part 2 merged |
| K-23 | A plan's changes are found by their column names; they need a kind of their own | Low | M | pages, second half, part 2, to its end | the pages builder's small follow-up, and the look's part 2 (the same files); ARCH-10 last | swarm-ux needs; same root as ARCH-8; the ux builder's P-3: a names-and-values table is known today by its middle column's word; a flag or a node of its own would say it |
| ARCH-8 | The view tree carries words where the renderer needs types | Low | M | pages, second half, part 2, to its end | the pages builder's small follow-up, and the look's part 2 (the same files); ARCH-10 last | ARCH; same root as K-23; the family of RQ-M5 |
| K-13 | A skin cannot ask for an On and Off pair instead of a checkbox | Low | M | pages, second half, part 2, to its end | the pages builder's small follow-up, and the look's part 2 (the same files); ARCH-10 last | swarm-look needs; one method is added to `impl Skin` in `look.rs`, lifecycle's file |
| ARCH-10 | `html.rs` is five modules in one file, two of them deep and hidden | Low | S | pages, second half, part 2, to its end | the pages builder's small follow-up, and the look's part 2 (the same files); ARCH-10 last | ARCH; `html.rs` is under 1,500 lines since the ux lane moved the CSS writers to `core/src/theme.rs`, and its row in the structure test is gone. The five modules are still one file: the ux builder proposes moving the markdown renderer out first (its P-4); it goes last in the lane, and ends the use `html.rs:53` with `look.rs:41` (ARCH-13) |
| O20 | Buttons that do a thing once: run now, renew, restart | T2 | M | pages, second half, part 2, to its end |  | architecture O20; features 1.15, 14.22 |
| UX-42 | Type: a card's first paragraph is still the grey footnote; 9 and 10 px words in a picture; "Wi-" and "Fi" on two lines | Low | M | the jobs' sweep; the type sizes: ux, second round | ARCH-4 (the sweep follows it in the jobs' folders) | UX, round 5; the rest of UX-8; the jobs' `Node::muted` first lines are the jobs' own words (b1-ux needs 7); K-74 was the planner's row for it |
| ARCH-19 | Eight bounds on what wickd keeps are constants, and the password check's cost has no name | Low | S | scenarios |  | ARCH; the architect's MS-3; P-27. The two the profile sets become parameters now; naming every table's cap goes with ST-4; the password check's two numbers are MS-5; steady's part 2 is merged: `config.rs` is free |
| ARCH-15 | Eleven functions over 100 lines, four files over 1,500, nine functions nested deeper than six levels | Low | M | whoever next touches each file |  | ARCH; the architect's CR-6. As the structure test lists them at `c81df48`: 14 functions, 4 files (the largest 2,055 lines) and 9 nestings, each a row with this ticket; each mend deletes its row. ARCH-10 is `html.rs`'s; K-41 mends the deepest; wave 5's builders name three more files near their limit: `journal.rs` (1,100 lines, three ideas), `install.rs` (1,440 with its tests), `jobs/gatekeeper/mod.rs` (at its listed 1,763) |
| ARCH-24 | `RestrictNamespaces=yes` may do nothing on the board, by systemd's own manual | Low | S | install, third round | its first step is a check on the board (with the owner, OW-7); then the units say what is and is not held | swarm-architect-3 8.1; `server/systemd/wickd.service`, `wick-helper.service`: arm and arm64 are not among the architectures the manual lists |
| K-79 | A timetable line approved for the public name's update before K-69 no longer fits the command and must be approved again, and nothing tells the owner | Low | S | the lead (the upgrade's note); the page's words: lifecycle, with ARCH-12 |  | b4-security needs 2; K-69 added two words to the curl command. Not seen on the running program: what the Schedules page says of such a line is to be checked; b5-small needs 4: K-85 added a pin to the same command, so the same holds again |
| K-83 | Six places in the lead's documents are behind the merges: the agent tools in `architecture.md`, its A33, one cell of `parity.md`, one row of `GLOSSARY.md` | Low | S | the lead |  | b4-docs needs 3 and 4, word for word: `architecture.md:313`, the tools' table, `:335-336` (DOC-25), `docs/parity.md:1583` (DOC-24); b4-arch1 needs: A33 names `programs::hostapd::GUEST_BRIDGE`, which is `networks::GUEST` now; b4-install needs 3: `GLOSSARY.md:484` still says `--first-guard-anyway` (decision A185 has amended A170 since) |
| K-62 | `architecture.md` says the types a way declares live in `core/src/reach.rs`; they are in `core/src/declare.rs` now | Low | S | the lead |  | b2-structure needs; decisions A16 and A17, and the sketch at line 59; the file is the lead's |
| K-72 | A timetable's approval binds a written file by its whole text, so a request cannot carry an address that changes: no `{ipv4}` or `{ipv6}` in an update address, no IPv6 record at DuckDNS, no Cloudflare | Low | M | lifecycle, third round | the security department's view: it loosens what an approval binds (b4-lifecycle, "K-72, for the security department") | b3-links, its P-2: an approval that binds a file by its shape, with named places; F-93 waits for it; not done in part 2: left out on purpose until security has read the builder's note |
| K-35 | Plain HTTP on the TLS port gets a TLS alert, not a pointer to https | Low | M | steady, third round |  | round-3 black box; seen again by BB; not done by the door lane (b5-door, "K-35: why it is not done"). The architect's verdict: its own ticket, of size M: one look at the first byte before TLS, with `web_server` rebuilt from the framework's parts and the soak as proof |
| F-15 | An open guest Wi-Fi that is still scrambled (OWE); 802.11r with WPA3 | T3 | M | wifi, third round |  | features 4.31; not done in the second round: the brief put them last |
| F-16 | Read Wi-Fi 7 widths | T3 | S | wifi, third round |  | features 4.16; swarm-board "Not done"; not done in the second round: the brief put them last |
| K-107 | A page can link only to a job: the state list's links are drawn as Markdown because no action names a server path | Low | S | core: no lane holds it |  | b5-state needs 4; `core/src/action.rs`: an action for a server path, or one for a state table |
| ARCH-6 | Four ways to fill another job's form, each with its own types | Medium | M | networks | the pages lane's part 2 (`pages.rs`); ARCH-4 if it runs first (the same jobs' tests) | ARCH; it goes before F-7; ARCH-1 is merged. It is what F-7's recipes, and with them the High UI-3, wait for beside the owner's OW-19; steady's part 2 and the flow round are merged, so its files are free but `pages.rs`. K-92 is a case of what it would mend: one handover across two jobs |
| K-90 | The count of programs that will not end is of all programs together, not the asking way's own: one stuck kind of question can stop every other | Low | S | machine, third round |  | the architect, at `5f335ec`, "where the code contradicts": decision A196 against `packages/router/src/linux.rs`; to mend before any job asks a drive (the store) |
| K-91 | The OpenWrt reader has no page: `/import/openwrt` and an agent tool beside `import_dd_wrt` | T2 | M | steady, third round |  | b5-flow needs 2; F-61's second half; `server/src/dropin.rs` takes DD-WRT's own type today; features 12.9 |
| K-93 | On an Ethernet-framed device HTB's overhead of 38 counts 14 bytes more than the line: the kernel has already counted the frame's header there | Low | S | roads, third round |  | b5-bits, for networking to check: the manual says so; make the number exact for each device. K-89 gave HTB the line type's usual overhead |
| ARCH-27 | An HTTPS check reads the whole page on every round, and the time it reports is the page's | Medium | S | health, third round |  | ARCH (`issues/ARCH.md`); b5-health, seen: `--max-filesize` from a named parameter, and the time read to the first byte. `jobs/health_checks/native.rs`. Decision A166's amendment says "not built" until then |
| K-108 | The gatekeeper's downloaded lists are still fetched by name, not from an address checked and pinned as every other fetch root makes is | Medium | S | shield and links, third round | ARCH-4 (it holds the jobs' tests): the small security lane's next job after it | the architect, at `5f335ec`, "where the code contradicts": decision A200 against the gatekeeper's lists (A88). The severity is the architect's: for security |
| K-94 | The documents test cuts a file at its first `#[cfg(test)]` in two places: a quoted block or a named number below a one-line test module is not seen | Low | S | docs, fourth round |  | b5-structure needs; `packages/router/tests/every_concept_is_explained.rs` near lines 456 and 1212; K-84's twin. Three test files each read "the code outside tests" their own way (with `networks.rs`): one reader for all would close the family |
| K-95 | The page that asks the password again gives one reason for every high change ("could cut someone off"), also for a backup that cuts nobody off | Low | S | steady, third round |  | b5-flow needs 3 and its P-2: name the step's own high change (`core/src/declare.rs` `Impact::says`, `server/src/pages.rs:1244`); the rest of UI-29. Decision A199 has the rule and is written as not built: the card "Is it you?" and both approval sentences still give the general reason |
| K-99 | A road behind a guest's or an owner's own zone connection is still dropped as spoofed, and no notice says so | Low | S | firewall, third round |  | b5-firewall, seen; deliberate for guests; only the home zone's connections get networks behind them (NET-24) |
| K-100 | A suggested line carries one value: "Skip ad block" from a device's row still needs the name server typed on first use | Low | S | pages, second half, part 2, to its end |  | b5-health, seen; `Action::Suggest` in `core/src/action.rs` takes one line |
| K-101 | The old flag `--first-guard-anyway` is still taken: no page gives it any more | Low | S | install, third round |  | b5-docs needs 3; `server/src/cli.rs:359-370`; a test keeps the pages free of it |
| K-102 | Four places in the documents are behind wave 5: a masked unit at install, the study's line on a program that will not die, the laptop's four tasks, and the glossary's "talk, door, change" | Low | S | docs, fourth round |  | the architect, at `5f335ec`: the glossary row still says talk is only counted, and it has a share of its own since RUN-13; b5-small needs 2 and 3 (`README.md:173-176`, `docs/engineering/working.md` section 11, word for word); b5-machine needs (`docs/research/hosting.md:240`, README "Try it on a laptop") |
| K-103 | The reserved test ranges count as "on the internet" for every fetch wick makes (192.0.2/24, 198.51.100/24, 203.0.113/24, 198.18/15) | Low | S | shield and links, third round |  | SEC, the short look, "what no ticket covers"; b5-small, seen: one rule now lives in `fetch_pin` |
| K-104 | The home network plans again when a form with an added network is sent a second time | Low | S | machine, third round | to be seen again first: the builder saw it once and did not chase it | b5-machine, seen, while walking the guest network on the lab |

## Backlog

| id | Title | Severity or tier | Size | Lane | Waits for | Source |
|---|---|---|---|---|---|---|
| ARCH-2 | The monitor is eight files in three crates, put in order by the server's tick | Medium | M | third of three | ARCH-4; the last of ARCH-13 (two lines in other lanes' files) | ARCH; the architect's M0; P-15 |
| F-67 | Two more kinds of network: things (home reaches it) and local (no internet) | T2 | M | networks | ARCH-1 | features 3.18, 3.28; the architect's N2; P-3, P-4 |
| F-6 | More Wi-Fi names, each in its own network | T2 | M | networks | ARCH-1 | features 3.6, 4.18; the architect's N3; P-5; the second designs: a radio is a row too, so a name is given to a network on a radio (NET-16) |
| F-3 | A plain cable port into a network; a card for each network | T2 | M | networks | ARCH-1 | features 2.3, 3.8; the architect's N4 |
| F-8 | A speed limit for a whole network | T2 | S | networks | ARCH-1 | features 3.14; the architect's N10 |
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
| NET-22 | The public name follows the home's address only on a timetable: no update when the address changes | Medium | M | links, second round | the owner's O19 (it is a change wick makes by itself); ARCH-12 is merged | NET, round 5; `jobs/hosting/mod.rs:25-30`; features 5.18 |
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
| O7 | wick's journal lines also go to the system log, so a log server carries them off the router | T3 | S | monitor | RUN-1 and RUN-2 were seen mended in round 5: it can start | architecture O7 (rest); features 11.52; the architect's M7; P-19; `main.rs` is free |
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
| K-21 | Not started: the lifecycle page as a timeline, a 404 page, the guide's chapters as rows | Low | M | ux, second round | the critic's next round | swarm-ux open; the critic did not judge them |
| K-22 | The keep countdown and the agent-waiting banner were styled but never seen live | Low | S | ux, second round | apply mode, or an agent's plan: the critic could not see them either | swarm-ux open; UX "Could not test" |
| O5 | The final look and motion (the critic: 5 of 10, then 5.5) | T2 | L | ux | the critic's next round, round 5: the ux lane's third round is merged | architecture O5; features 14.15 |
| K-33 | One system-log line shows a raw terminal colour code | Low | S |  | a department to confirm it | DOC, seen in passing, not verified |
| K-34 | Address sharing says the connection tracker is "not loaded" while Usage counts its entries | Low | S |  | a department to confirm it | DOC, seen in passing, not verified |
| F-2 | IPv6 through a tunnel (6in4, 6rd) | T3 | M | relay | a public IPv4 address to test on, or O29 | features 1.21; drop-in 8.2 #53 |
| F-22 | The fast path (flow offloading) | T3 | M | firewall, later | a board check (O22) | features 6.20 |
| F-34 | Ad block: safe search | T2 | S | shield, third round | NET-21 (the lead's order) | features 8.19 |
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
| F-88 | Hosted services: the owner's own service runs on the router, kept apart from the router's own work | T2 | L | rooms | its stories: RM-1 to RM-8; the owner's answers (H1 and H5 for all of it; H2, H4 and H14 for three stories) | the owner, 2026-12-01 (decision A164): "The local servers should be possible to hold or host personal servers or services", and "how can we separate out the security?"; features 13.8, 13.10, 13.16, 13.20, 13.25; the third designs call the thing a room: a walled service that one module makes, for a program of the base system or for an image |
| ARCH-21 | The helper's unit check knows one shape, and it lives far from who writes the unit | Medium | M | rooms | with RM-1 and RM-2; the owner's answers (H1, H5) | swarm-architect-3 8.1; `server/src/helper_content.rs` `unit_problem`; P-35 |
| RM-1 | The room module: a room, its wall lines, the text of its unit and its link, the reader | T2 | M | rooms | AD-2 | swarm-architect-3 8.2; under F-88 |
| RM-2 | The helper learns the room's shapes from the module | T2 | M | rooms | ARCH-21, RM-1; the security department reads the design first | swarm-architect-3 8.2; under F-88 |
| RM-3 | The rooms job: on and off, the slice, the controller check, its numbers | T2 | M | rooms | RM-1; H14 for its words on a Pi | swarm-architect-3 8.2; under F-88 |
| RM-4 | The wall and a room's link, loaded before the network | T2 | M | rooms | RM-3 | swarm-architect-3 8.2; under F-88 |
| RM-5 | The rooms' own log and its limits | T2 | S | rooms | RM-3 | swarm-architect-3 8.2; under F-88 |
| RM-6 | Pressure and stopped rooms as watched numbers with limits; the rooms in the state view | T2 | S | rooms | ARCH-2, F-78; ST-2 | swarm-architect-3 8.2; under F-88 |
| RM-7 | The image adapter and "host your own", with its switch in `wickd.json` | T2 | L | rooms | RM-4; H2 and H4 | swarm-architect-3 8.2; under F-88 |
| RM-8 | The board list for rooms: three checks, run and written down | T2 | S | rooms | RM-4; the board | swarm-architect-3 8.2; under F-88 |
| F-89 | Storage: drives, shares, quotas, disk health | T2 | L | store | its stories: SR-1 to SR-9; the owner's answers (H7, H8 for two of them) | the owner (A164): "a router with a space and hosting"; features 13.1, 13.13, 13.17, 13.18, 13.19, 13.21, 13.22; F-63 is its first story |
| SR-1 | Drives seen: the `lsblk` reader and the store's boards for tests | T2 | S | store | AD-2 | swarm-architect-3 8.2; under F-89 |
| SR-2 | The store job, plain way: adopt, a mount nothing waits for, eject | T2 | M | store | SR-1, ARCH-21 | swarm-architect-3 8.2; under F-89 |
| SR-3 | Prepare a store: a file on the system drive (undone), or a drive (a request) | T2 | M | store | SR-2; H7 and H8 | swarm-architect-3 8.2; under F-89 |
| SR-4 | The `btrfs` way: shelves, each with a size | T2 | M | store | SR-2 | swarm-architect-3 8.2; under F-89 |
| SR-5 | Kept moments by a timetable line, hidden from rooms | T2 | M | store | SR-4 | swarm-architect-3 8.2; under F-89 |
| SR-6 | Lock with a key: the unlock unit, the key made by root, the passphrase shown once | T2 | M | store | SR-3; H8 | swarm-architect-3 8.2; under F-89 |
| SR-7 | The second copy: to another drive, to a known server | T2 | M | store | SR-2; RC-5 | swarm-architect-3 8.2; under F-89 |
| SR-8 | Health: fullness, wear and heat as numbers; "safe to remove" | T2 | S | store | SR-2 | swarm-architect-3 8.2; under F-89 |
| SR-9 | The router's own backups kept on the store or a known server | T2 | S | store | SR-2 | swarm-architect-3 8.2; under F-89 |
| F-90 | Add-ons: servers wick itself joins in and supports (a personal VPN, a backup server, a streaming server, others), each offered only where the machine can carry it | T2 | L | add-ons | its stories: AD-1 to AD-12, with ARCH-20, ARCH-25 and ARCH-26; the owner's answers (H5 first: it holds the package, and so all of it) | the owner (A164), first: "inbuilt servers like the backup server"; later the same day: "So, we can use the proton kind. For a personal VPN, backup server, streaming server or other services. Based on hardware, these can addon the best value as they add direct integration and support." The lead's reading: a short suite that wick joins in and supports. Features 13.2, 13.14, 13.15, 13.26; its personal VPN stands on the tunnel job and the anywhere network |
| ARCH-20 | The server knows one package, so a second has no place to plug in | Medium | M | add-ons | with AD-2; the owner's H5 (where hosting's code lives) | swarm-architect-3 8.1; `registry::` is written 59 times in 14 server files; P-33. For the lead to copy into `issues/ARCH.md` |
| ARCH-25 | A way can say which programs it needs, not what hardware | Low | S | add-ons | the owner's answers (H1); AD-1 builds it | swarm-architect-3 8.1; `core/src/declare.rs` `Need`, `Thing`; P-32 |
| ARCH-26 | wick can say how to install what a way needs, and cannot install it | Low | M | add-ons | the owner's answers (H1); the security department's rating: it is the first plan that adds a program to the machine | swarm-architect-3 8.1; `jobs/software/mod.rs` `missing_card`; AD-4 builds it |
| AD-1 | What a way needs of the hardware (fit) in its declaration, and one judge | T2 | S | add-ons | ARCH-25 agreed | swarm-architect-3 8.2; under F-90 |
| AD-2 | The package `packages/addons`, the server's one list of packages, and the four "pays nothing" tests | T2 | M | add-ons | ARCH-20; H5 | swarm-architect-3 8.2; under F-90 |
| AD-3 | The catalogue page `/add-ons` | T2 | M | add-ons | AD-1, AD-2 | swarm-architect-3 8.2; under F-90 |
| AD-4 | "Install what this way needs" | T2 | M | add-ons | ARCH-26 agreed; the security department's review | swarm-architect-3 8.2; under F-90 |
| AD-5 | Backup server, the append-only target | T2 | M | add-ons | RM-4, SR-2, RC-1 | swarm-architect-3 8.2; under F-90 |
| AD-6 | Streaming by direct play | T2 | M | add-ons | RM-4, SR-2, RC-1 | swarm-architect-3 8.2; under F-90 |
| AD-7 | Personal VPN: the card, and "Add a device" | T2 | S | add-ons | AD-3; F-7 (recipes) | swarm-architect-3 8.2; under F-90 |
| AD-8 | File share; its first task: does Samba run without being root | T2 | L | add-ons | RM-4, SR-2, RC-1; RM-7 if it must be root inside | swarm-architect-3 8.2; under F-90 |
| AD-9 | Backup server, the Time Machine way | T2 | M | add-ons | AD-8 | swarm-architect-3 8.2; under F-90 |
| AD-10 | Streaming, the Jellyfin way | T2 | M | add-ons | RM-7, AD-6 | swarm-architect-3 8.2; under F-90 |
| AD-11 | A provider's WireGuard file as a plan | T2 | M | add-ons | H13 | swarm-architect-3 8.2; under F-90 |
| AD-12 | Chapters, layout items, the features and parity rows | T2 | S | add-ons | each add-on as it lands | swarm-architect-3 8.2; under F-90 |
| F-91 | Known servers: one that already runs at home, which wick knows by name, door, health and reach | T2 | L | reach | its story: RC-5; the owner's answers (H12) | the owner (A164): "integrations for the existing home servers"; features 13.23; a name for a service and help choosing how to reach it are built (13.4, 13.5) |
| RC-5 | Known servers: health and reach by suggestion | T2 | S | reach | the owner's answers (H1, H12); nothing else | swarm-architect-3 8.2; under F-91 |
| F-92 | Reach over the owner's own tailnet or mesh, for each service and each person | T2 | L | reach | its stories: RC-1 to RC-4 and RC-6; ARCH-23; the owner's answers (H10) | the owner (A164): "they can connect to this using their own tailscale or their personal mesh"; features 7.33, 13.24 |
| RC-1 | Reach rows: an add-on's own table and the door mark | T2 | M | reach | RM-4 | swarm-architect-3 8.2; under F-92 |
| RC-2 | A room's name at home | T2 | S | reach | RC-1 | swarm-architect-3 8.2; under F-92 |
| RC-3 | The mesh by the room's own address | T2 | M | reach | RC-1; F-29 (the anywhere network offers home) | swarm-architect-3 8.2; under F-92 |
| RC-4 | Mesh doors | T2 | M | reach | ARCH-23; H10 | swarm-architect-3 8.2; under F-92 |
| RC-6 | Found from home: the finder pairs home with the rooms | T2 | S | reach | F-37 (the finder) | swarm-architect-3 8.2; under F-92 |
| K-28 | Settings from DD-WRT: what is still left out (a second radio, doors for chosen senders, the country, priority rules, VLANs, tunnels' keys, the public name, a third Wi-Fi name) | T2 | M | flow, second round | F-20, F-6, F-11 for the rest; K-43 is its two parts that can start | drop-in 10.3; features 12.8; NET-16, NET-14 |
| K-31 | Small parts the job pages say are not built: a usage period from a chosen day; sticky timeouts in load balancing; names through a tunnel's own name server; probes tied to one uplink; a secret per RADIUS server | T3 | M |  |  | parity, Status lines of usage, load-balancing, road-rules, health-checks, wireless-network |
| NW-11 | The road rules page's where-from warning: parity says it reads one switch only; the code now reads more | Low | S |  | NET to confirm (it did not name it this round) | parity, road-rules Status; `road_rules/mod.rs` |
| PC-5 | wick and DD-WRT side by side in a virtual machine (workloads W1 to W7) | T2 | L |  | OW-1 | swarm-compare PC-5 |
| O26 | Three jobs read the job list from the registry (a cycle a test pins) | Low | M |  | a seam change; the architect did not place it | architecture O26 |
| O1 | Who owns the radios on the board, settled job by job | T3 | S |  | O14 | architecture O1 |
| O10 | Agent tokens that run out | T3 | S | door, later | O22 (a clock the board can trust) | architecture O10 (rest); features 14.12 |
| F-83 | The state view: every table wick keeps in memory, on disk or reads from the machine, what each row means, and which step of the lifecycle reads and writes it (a page, an API, an MCP read) | T3 | L | state | its stories: ST-1 to ST-9; ARCH-17 for a row per question | the owner's bar; features 11.53; swarm-architect-2 1 |
| ST-3 | The other twelve machine tables | T3 | S | state | ST-2 | swarm-architect-2 1.7; under F-83 |
| ST-8 | The agent tool `state`, the eighth, with scope `read` | T3 | S | state | ST-6; OW-23 | swarm-architect-2 1.5 and 1.7; under F-83; nothing secret, no personal row, no other asker's plan, no journal line |
| F-84 | Two memory scenarios: a small router within the 20 MB budget, and a machine with about 1 GB that is fast | T1 | L | scenarios | its stories: MS-1 and MS-4 to MS-8, with ARCH-16 and ARCH-19; the owner's Q1, Q3, Q5 and Q7 for four of them | the owner's bar; features 12.27, 12.28; swarm-architect-2 2; RUN-4, RUN-5 and O31 are its first numbers |
| MS-1 | The switch: `profile` in `wickd.json` (`small` or `roomy`), the one table of roomy values, and where each value in use came from | T1 | M | scenarios | Q1 | swarm-architect-2 2.2 and 2.9; under F-84; P-25; one line in `main.rs` |
| MS-4 | The rows of the roomy table, switched on one by one: plans, connections, the journal, names, answers; then the small defaults that change | T1 | S | scenarios | MS-1; ARCH-17 for the answers row; Q7 for the backups row | swarm-architect-2 2.3 and 2.9; under F-84; P-26. The mends its other rows waited for are merged, in Testing (RQ-H4, RUN-3, RUN-1, S-1). The numbers are the study's until the owner curates them (Q2, Q4, Q6, Q8, Q9) |
| MS-5 | The password check's cost as two named numbers; a hash made at one cost is checked at the other and replaced at the next correct login | T1 | M | scenarios | Q3; the security department's review | swarm-architect-2 2.6 and 2.9; under F-84; P-31; ARCH-19's third bound |
| MS-6 | Long monitor history, where the owner chooses | T1 | M | scenarios | Q5; ARCH-2 | swarm-architect-2 2.9; under F-84 |
| MS-8 | The installer writes the first profile and says why; the System page shows the machine's memory beside the profile in use | T1 | S | install | MS-1 (F-55 is merged) | swarm-architect-2 2.9; under F-84 |
| ARCH-16 | A job's parameters are drawn, taken and checked by hand in 25 jobs; a way's are done by the concept | Low | M | the jobs' sweep | the window in which ARCH-1 and ARCH-4 hold the jobs' folders | ARCH; the architect's MS-2; P-30: it is also where the profile reaches a job's caps |
| F-85 | The code rule: each concept related to the lifecycle, and "no spaghetti" measured in the gate | T3 | L | structure, then the sweeps | its stories: CR-1 and CR-2 are merged (in Testing), and ARCH-14 with them; ARCH-13, ARCH-15 and ARCH-18 are left; K-61 is proposed | the owner's bar; swarm-architect-2 3; the limits are the owner's to move (OW-25) |
| K-61 | The structure test lets a known number that fell grow back to its listed value: a fourth way to fail ("FELL: write the new number") would hold it | T3 | S | structure, second round | the architect's word | b2-structure, seen; a proposed story under F-85 |
| K-48 | Which jobs show who is at home is a list in the registry, not a fact each job declares | Low | M | the jobs' sweep | the window in which ARCH-1 and ARCH-4 hold the jobs' folders | b1-door, seen; `registry::SHOWS_PEOPLE`; 17 files' declarations change |
| RS-02 | The `unwrap` ban reaches tests, so some tests can pass without testing | Medium | M | standards 1 | the feature waves | research-standards |
| RS-07 | A thin lint table and gate | Low | S | standards 1 | the feature waves | research-standards |
| RS-08 | A test that depends on 5 ms; no test feeds broken input to every parser | Low | M | standards 1 | the feature waves | research-standards; its first half is done: the guard's 5 ms test counts hashes now and reads no clock (the joins lane, `58f5b49`), after the ux builder saw it fail now and then under load |
| P-L2 | A test that keeps the course true | Low | S | standards 1 | the feature waves | swarm-learn P-L2; DOC-3 shows why |
| RQ-L3 | Static text copied into owned strings on every view | Low | M | standards 2 | standards 1 | research-quality |
| RQ-L6 | Layouts stored twice; the stylesheet copied on every request | Low | S | standards 2 | standards 1 | research-quality |
| RQ-L7 | The simulated machine keeps every command it ever ran | Low | S | standards 2 | standards 1 | research-quality; ARCH-4 may close it; on the stability department's list to 9.5 in round 5: so that a soak with armed checks can show a real leak again |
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
| K-57 | No rule or test says in which order wickd's locks may be taken: eight on `Wick`, eight more in the guard | Low | M | steady, second round | the architect to measure it first; then with ARCH-13, which moves `Wick` | swarm-architect-2 3.6, "what no ticket covers yet"; RQ-H2 and K-41 are cases of slow work under one lock; no case of two locks taken in the wrong order has been shown |
| BB-19 | A field's `kind` is a string for some kinds and a one-key object for others | Low | S | door, second round | the design for BB-L3: it changes what an agent reads | BB, round 5; the rest of BB-L5; `/api/jobs/{id}` and the agent tool `look`; the type is in `core/src/field.rs` |
| NET-21 | HTTPS (type 65) and other questions for a name blocked by the hosts file go upstream | Medium | M | shield, third round | the board first: `dig HTTPS` for a blocked name, by the shield builder's five steps (b4-shield). If dnsmasq forwards it, the builder's P-3: a switch that names its cost | NET, round 5; round 4's "could not test", answered from the manual and the code; `jobs/blocklist/dnsmasq_hosts.rs`. The board confirms (`dig HTTPS`); not done: the ticket's own fix would block every name under each of 150,000 exact names, and the manual does not say what dnsmasq answers |
| F-65 | More admins; an account that may only look | T3 | M | door, third round | the owner (OW-28); the design is written (`docs/manual/admin-access.md`, "More than one admin") | features 14.7; not done by the door lane: its P-3 leaves the choice to the owner |
| ARCH-28 | An import that moves the home network to other addresses cannot be finished while the pool holds a fixed address | Medium | M | flow, third round | ARCH-6: the import's order learns "before" as well as "after", on its shape | ARCH (`issues/ARCH.md`); b5-flow, seen: on the lab the Home network plan and the pool's each wait for the other. For the use department: the laptop's showcase always stops there; a router fresh from install does not. Decision A198's last sentence goes when it is built |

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
| UX-1 | A job page is one column of 14 equal boxes, 16 to 70 phone screens long; the form sits ten screens down (High); seen fixed by the critic in round 5 (in part: what is left is UX-38, and UX-35 for pages it did not name) | `16ff8a0` |
| UX-2 | Nowhere to go from where you are: the only menu is at the end of the page; a phone has no bar once it scrolls (High); seen fixed by the critic in round 5 (in part: what is left is UX-29) | `16ff8a0` |
| UX-3 | Tables break words: "-46 dBm" one character to a line at 1280 (High); seen fixed by the critic in round 5 (in part: what is left is UX-27) | `16ff8a0` |
| UX-4 | Closing a help note on a phone sets the label one letter to a line and the row jumps 190 px (High); seen fixed by the critic in round 5 | `16ff8a0` |
| UX-5 | The top bar cuts "How a change happens" from 1440 px up and touches both window edges from 720 to 1108 (High); seen fixed by the critic in round 5 | `16ff8a0` |
| UX-6 | Glass is on the layer that does not float and missing from the ones that do (High); seen fixed by the critic in round 5 (in part: what is left is UX-36) | `16ff8a0` |
| UX-7 | A band of plain air is painted over the top 22 px of every page at rest (Medium); seen fixed by the critic in round 5 | `16ff8a0` |
| UX-8 | Type: 14 sizes, 6 weights and 9 leadings on a 6-step scale (Medium); seen fixed by the critic in round 5 (in part: what is left is UX-42) | `16ff8a0` |
| UX-9 | History pictures have no scale, no time marks and no legend (Medium); seen fixed by the critic in round 5 (what is left is UX-43) | `16ff8a0` |
| UX-10 | "On this page" is up to 17 blue pills that take a third to half of a phone's first screen (Medium); seen fixed by the critic in round 5 | `16ff8a0` |
| UX-11 | Forms at a desk: the "?" is 202 to 695 px from its control (Medium); seen fixed by the critic in round 5 | `16ff8a0` |
| UX-12 | Reduced motion is not honoured where the most moves: a 2,205 px fold still takes 405 ms (Medium); seen fixed by the critic in round 5 | `16ff8a0` |
| UX-13 | Motion that does not say where things went (Medium); seen fixed by the critic in round 5 | `16ff8a0` |
| UX-14 | The phone sheet is a solid card 2.9 px above the tab bar: no scrim, no handle (Medium); seen fixed by the critic in round 5 | `16ff8a0` |
| UX-15 | The phone tab bar is four words: no pictures, 12.5 px, nothing current on a job page (Medium); seen fixed by the critic in round 5 (in part: what is left is UX-31) | `16ff8a0` |
| UX-16 | At a desk a name and its value are 662 to 776 px apart, and 41 % of every card is empty (Medium); seen fixed by the critic in round 5 (in part: what is left is UX-47) | `16ff8a0` |
| UX-17 | Warning banners are grey mud with the deepest shadow in the system (Medium); seen fixed by the critic in round 5 | `16ff8a0` |
| UX-18 | A name in a table's first column is drawn as a text field (Medium); seen fixed by the critic in round 5 | `16ff8a0` |
| UX-19 | Buttons: nine 40 px capsules in a three-row table, three buttons 1,034 px wide (Medium); seen fixed by the critic in round 5 | `16ff8a0` |
| UX-20 | Colour means two things in one card (Low); seen fixed by the critic in round 5 (in part: what is left is UX-44) | `16ff8a0` |
| UX-21 | Components not finished in every state (Low); seen fixed by the critic in round 5 (in part: what is left is UX-33) | `16ff8a0` |
| UX-22 | Shape: 10 radii, corners concentric only on a phone, three left edges on every page (Low); seen fixed by the critic in round 5 | `16ff8a0` |
| UX-23 | Number tiles: 105 to 274 px tall in one grid; a sentence where a number goes (Low); seen fixed by the critic in round 5 (in part: what is left is UX-45) | `16ff8a0` |
| UX-24 | Pages with no frame put the title inside a card and stretch their button (Low); seen fixed by the critic in round 5 (in part: what is left is UX-46) | `16ff8a0` |
| UX-25 | On touch: card titles and job links 24 to 26 px tall, chips 32, switches 31 (Low); seen fixed by the critic in round 5 (in part: what is left is UX-37) | `16ff8a0` |
| RUN-1 | The journal grows without end while plans are made: 6.67 MB against a 1 MB limit after 20 minutes (High); seen fixed by RUN in round 5 | `c6490d8` |
| RUN-2 | Any new journal line makes the next System page re-check the whole chain; the soak slows minute by minute (High); seen fixed by RUN in round 5 | `c6490d8` |
| RUN-3 | Clients that never read hold connections with no time limit: 256 of them stop wickd answering anyone and take memory to 274 MB (High); seen fixed by RUN in round 5 (every other client still waits 25.7 s: RUN-12) | `61805ed` |
| RUN-6 | wickd's own answer times miss the wait before a request is read (Medium); seen fixed by RUN in round 5 (in part: what was left merged since as K-63 and K-75) | `61805ed` |
| RUN-7 | The Status page is answered one at a time: about 190 a second whatever the clients (Low); seen fixed by RUN in round 5 | `521ce78` |
| RUN-8 | `gzip;q=0.0` still gets gzip; `GZIP` and weak ETags are not recognised (Low); seen fixed by RUN in round 5 | `61805ed` |
| RUN-9 | A gzip answer hashes the whole stylesheet on every request: half the plain throughput (Low); seen fixed by RUN in round 5 | `61805ed` |
| RUN-10 | The load maker reads answer heads a byte at a time, so its tables measure the client (Low); seen fixed by RUN in round 5 | `61805ed` |
| RUN-11 | A `<file>.wick-new` left by an interrupted write stays in the settings folder forever (Low); seen fixed by RUN in round 5 | `61805ed` |
| RQ-H3 | Parsed firewall rulesets are copied whole and kept by many jobs (4.5 MB of a 6.3 MB heap) (High); seen fixed by RUN in round 5 | `9989354` |
| RQ-H4 | Look answers and plans are kept and copied without a bound (High); seen fixed by RUN in round 5 | `daa6919` |
| RQ-M1 | The same text is parsed again and again in one look (Medium); seen fixed by RUN in round 5 (read in the code) | `9989354` |
| RQ-M2 | A look started before an apply can be handed back after it (Medium); seen fixed by RUN in round 5 (read in the code) | `daa6919` |
| RQ-L1 | Every machine read copies its output twice (Low); seen fixed by RUN in round 5 | `dbd967d` |
| RQ-L2 | All 29 jobs are built to find one (Low); seen fixed by RUN in round 5 | `daa6919` |
| RQ-L4 | With the journal full, proposal lines are still written past its limit (Low); seen fixed by RUN in round 5 | `c6490d8` |
| PC-1 | Every program wick starts is waited on for 10 ms too long (Medium); seen fixed by RUN in round 5 (its own gate test is RUN-15) | `dbd967d` |
| S-1 | Block lists by reference: no list text in wickd's memory, a look or a plan (High); seen fixed by RUN in round 5 | `8e71689` |
| SEC-9 | Root's `curl` reads its options from a file wickd controls, unchecked: a compromised wickd gets root's writes and reads past every content check (High); seen fixed by SEC in the short look after round 5 (end to end only on the board) | `a241d6c` |
| SEC-10 | An agent that may apply can still turn the phishing or malware list off with no approval from the owner (Medium); seen fixed by SEC in the short look after round 5 | `cdd89bc` |
| SEC-11 | The public name's update writes its answer into a folder the helper's sandbox keeps read-only: on the board the update should fail (Medium); seen fixed by SEC in the short look after round 5 (in the code; the board must show the update) | `a241d6c` |
| SEC-12 | `wickd install` runs its root programs by bare name, through the `PATH` and environment it was started with (Low); seen fixed by SEC in the short look after round 5 | `a241d6c` |
| SEC-13 | `wickd install` writes through a link planted beside the target, and gives the linked file the program's mode (Low); seen fixed by SEC in the short look after round 5 | `a241d6c` |
| SEC-14 | A second `wickd install --apply` overwrites a unit or guard file the owner changed, with no copy and no word that it differs (Low); seen fixed by SEC in the short look after round 5 | `a241d6c` |
| K-38 | A bug inside the auto check would leave it marked as running for good: nothing gives the turn back (Low); seen fixed by SEC in the short look after round 5 | `5a93cf5` |
| K-76 | A held first guard does not stay held across a reboot: install holds the guard on a machine with no home bridge, and the boot stage loads it all the same once a password is set (High); seen fixed by SEC in the short look after round 5 (the helper cannot reach the guard's two starters) | `2cfa9e2` |
| K-69 | A public name's update that the provider refuses with a status alone (401, 429) is tried again at every run: the status is not kept (Low); seen fixed by SEC in the short look after round 5 (security: a provider can only make wick stop or wait its own updates) | `a241d6c` |
| K-27 | A full DD-WRT settings file can pass the 64 KiB request limit (a 200 KB file got 413) (Low); seen fixed by SEC and BB in the short look after round 5 (a file of exactly 1 MiB is taken, one byte more is 413) | `c6490d8`, `521ce78`, `2fe3ce8` |
| K-58 | No token can be given the owner's word to see who is at home: the make-token form has no box for it, and `wickd token` has no `--people` (Medium); seen fixed by SEC and BB in the short look after round 5 (a token made with `--people` reads Devices and Usage, and each read is journaled) | `2fe3ce8` |
| BB-13 | A request whose chunked body never ends is answered, and then its connection is kept for good: eight of them hang the pages for everyone (High); seen fixed by BB in the short look after round 5 | `5a93cf5` |
| BB-14 | A client that never reads and reopens each time it is cut keeps other addresses out most of the time (Medium); seen fixed by BB in the short look after round 5 (its own case; whether an address that holds one connection can starve one that holds none needs three addresses: K-40's test has them) | `5a93cf5` |
| BB-15 | Six refusals still come as plain text, an empty body or 200 (Low); seen fixed by BB in the short look after round 5 (in part: what is left is BB-21) | `5a93cf5` |

## Won't do

Decided against, with the reason. Do not file these again; argue with the reason instead.

| id | What | Why |
|---|---|---|
| F-42 | Wake packets passed on from another network | the router's own page already wakes a device on whichever network it is on, so nothing needs passing on (swarm-architect 3.1) |
| BB3-01 | `Host: localhost:<port>` is accepted | only on a loopback listener from a loopback peer; pinned by a test in round 3 |
| BB3-02 | The pause after wrong passwords from one address holds out an owner who shares that address | by decision A110: it is temporary and counted before hashing, and the owner can log in from another address. BB-2, the global bucket, is a different thing and is open |
| UX-38 | Job pages at a desk: the form starts 916 to 1,318 px down on 7 of 8 pages (Medium, the critic's round 5) | The lead's decision: the state comes first and the form is one tap away, by UX-1's own order. On Devices the state is the list itself, so no rule puts every form within 900 px without moving it above what the page is for (b5-look, its P-4). The critic may open it again with a measure of the task |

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
Four run now, and the architect numbers the decisions: "The next lanes" says who follows.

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

### Wave 4: all merged

The cut of 2026-12-01 gave nine lanes their files. Six have merged whole, and steady's and
the lifecycle's first parts; install's second round was added, and merged too. Their records are `docs/judging/b4-<lane>.md`.

| Lane | Merged at | What it did | What is left, and where it went |
|---|---|---|---|
| docs, second round | `5f07eb1` | DOC-22 to DOC-26, DOC-30 to DOC-32; a test that posts a lesson's marked lab steps and looks for what the lesson quotes (K-39) | about 100 of the course's 123 lab steps are not marked (K-39, in part); a row of `GLOSSARY.md` to fold (K-53, the lead's); the units' comments (K-67, install); five places in the lead's documents (K-83); one comment in the hosting way (K-82). It found a High: K-76 |
| shield, second round | `cdd89bc` | NET-19, SEC-10, NET-18 (the first way), SEC-15 | NET-21 waits for the board (the builder's five steps, its P-3); F-34 after it; three cases of SEC-15 (a NAT in front, CGNAT, a name with no answer) |
| security (the "helper" lane) | `a241d6c` | SEC-9, SEC-11, NET-23, SEC-12, SEC-13, SEC-14, K-69, SEC-17 | the words "a door you opened" written twice (K-78); a timetable approved before K-69 must be approved again (K-79). Nothing of install ran on Linux: its list for the owner is under "With the owner" |
| lifecycle, second round, part 1 | `ee02c86` | ARCH-17: one answer per question (83 program runs for a full refresh where there were 192; 137,761 bytes kept where there were 619,910); K-11, K-56, W-3, UI-14's line | "parsed at most once" (ARCH-17, in part: the jobs' sweep); how old a survey is, on the page (W-3, in part: wifi); five places in the engineer's manual (K-81) |
| ST-1 | `17f8292` | the state view's declaration and its one renderer, in core | nothing. ST-2 and ST-4 can start from it |
| ARCH-1 | `7c66ae7` | one module finds the inside networks: 21 places in 13 files named one, none does now; ARCH-18's two pairs (lines written twice: 500 to 400); UI-14's two words | a board with three networks on which every page lists three (ARCH-1, in part: with ARCH-4); the registry's test of the layers stops at a file's first `#[cfg(test)]` (K-84); A33 in `architecture.md` (K-83) |
| steady, second round, part 1 | `5a93cf5` | BB-13 (a High), BB-14, K-41, K-38, K-47's two parts, K-75, K-37's layout part, and the monitor's rows, tiles and titles the look asked for; the lifecycle builder's two parameters (K-80) | one skin's refusal and a head too large for actix (BB-15, in part); three more sentences that name a tuning key bare (UI-25, in part); a field with no autofocus (UI-26, in part); the swatch's CSS (UX-44); BB-7 waits for a decision |

| install, second round | `2cfa9e2` | K-76 (a High: a held first guard stays held across a reboot, and one command each way switches it); F-87 (`wickd uninstall`); K-67's rest | nothing on a page says a guard is held (K-86); three places in the documents and the glossary name the old flag (K-87, K-83). Nothing ran on Linux |
| roads | `8400749` | ARCH-18's other two pairs and the three uplink ways' order; NET-20; NET-28 | nine lines a file of the fourth pair; the kernel's own word for a link that is down (K-88); the HTB way's overhead (K-89). NET-20 must be shown on the board |

Wave 4's last three merged after that: the lifecycle's part 2 (`a31cf96`), the pages lane's
part 1 (`e86d931`) and steady's part 2 in four stops (`454ab73`, `55e2cba`, `f6cc787`,
`58a95d8`). Their rows are in the next table.

### Wave 5: sixteen merges, four lanes running

The second cut gave each next lane its files. All of them are merged; their records are
`docs/judging/b5-<lane>.md` (and `b4-lifecycle.md`, `b4-pages.md`, `b4-steady.md` for the three above).

| Lane | Merged at | What it did | What is left, and where it went |
|---|---|---|---|
| lifecycle, part 2 | `a31cf96` | the keeper holds the change in flight, and four of five places that wrote outside a plan go through one door (ARCH-3); a value for each job from the boot stage (RQ-M5); approvals in a module of their own (ARCH-12); BB-16, K-52, K-71 with UI-28, W-4 | the fifth place, loading the first guard at boot (ARCH-3, in part); K-72 waits for security's view |
| pages, part 1 | `e86d931` | UI-22, UI-23, UI-24, UI-30; the tool is named "Lifecycle" (K-73, UX-31); K-42; K-37's two parts in core; BB-L1; UI-16; the swatch's rules (UX-44) | six secret fields not marked "empty keeps" (K-98, bits); two tiles hold a sentence (UX-45, the sweep) |
| steady, part 2 | `454ab73`, `55e2cba`, `f6cc787`, `58a95d8` | `Wick` left `main.rs` and the circle fell from 26 modules to 5 (ARCH-13, ARCH-9); a tuning key at the top of the settings no longer stops the start (K-77); ST-4; RUN-12's two cuts; K-86; BB-20, BB-22; UI-27; three slow shapes cannot keep a second address out, and a soak in the gate (K-40); the memory ledger (MS-7) | two circles in other lanes' files (ARCH-13, in part); the memory runs and the ledger's 61.2 MiB (MS-7, in part; OW-27); what the framework answers before wick (BB-21's rest: it goes with BB-7) |
| door, second round | `73c0ebd` | a login is good only from where it was made (ARCH-23); talk's own share of a full journal (RUN-13); BB-18; K-45 | K-35 is a ticket of its own (a look at the first byte before TLS); F-65 waits for the owner (OW-28) |
| docs, third round | `9bf85c2` | 124 of the course's 137 lab steps marked (K-39); K-81; K-87; the board build's command in the documents (SEC-17's rest) | K-84's twin in the documents test (K-94); three lines behind wave 5 (K-102) |
| firewall, second round | `1222865` | NET-24; NET-27; K-50; K-78; NET-30 | never through `nft -c`; a road behind a guest's connection is dropped with no word (K-99) |
| machine, second round | `3270f8a` | the laptop's four tasks to the end (UI-21); ARCH-22; UI-18, BB-17, NET-26, K-66's half, K-30; RUN-15's test | a road typed without its connection is planned again (K-96, bits); the home network plans again once (K-104) |
| flow, second round | `403b7b2` | UI-29 by its words; K-46; NET-25, K-43; a first reader for OpenWrt (F-61) | the reader has no page (K-91); a renumbering import can wait on itself (ARCH-28); the re-auth sentence (K-95) |
| shield and links, small | `af9db91`, `cb82f2d` | SEC-18 (a masked unit is left alone, and a masked first guard is held at boot); K-85; K-82; SEC-15's rest as far as wick can know; RUN-15's other test | the reserved test ranges count as the internet (K-103); a timetable approved before must be approved again (K-79) |
| wifi, second round | `66a000e` | NET-29; K-55; RUN-14; a channel chosen at start (NET-15, F-14); K-54; W-4's word | how old a survey is (W-3, in part); F-15 and F-16 not started; DD-WRT's automatic channel in the importer (K-97, bits) |
| health, second round | `4445ff7` | a device's row can skip the ad block or suggest an open door (UI-17, F-82); a web check over HTTPS (F-53); K-66's other half | a suggested row cannot be edited (UI-17's rest: pages); the check reads the whole page (ARCH-27); a suggestion carries one value (K-100) |
| the look, part 1 | `d13cf98` | UX-26, UX-27, UX-28, UX-30, UX-32 to UX-34, UX-37, K-15; parts of UX-29, UX-35, UX-36, UX-39 | the four rests (pages and the look's part 2); K-16 and the Lows (part 2); UX-38 decided against |
| structure, second round | `50110b2` | rule 9 counts every way a program is started (SEC-16); the test of the layers reads to the end of a file (K-84) | K-61 waits for the architect |
| bits | `e2acc3a` | a road typed without its connection plans nothing (K-96); a next hop is down on the kernel's word (K-88); HTB's overhead as CAKE's (K-89); a channel DD-WRT or OpenWrt chose itself comes across as chosen at start (K-97) | a refused plan shows a kept secret as going to none (K-98, the lifecycle's file) |
| state, part 1 | `202aafd` | the state view has its page, `/state` and `/state/<table>`: 31 tables (9 in memory, 8 on disk, 14 on the machine) (ST-2, ST-5, ST-6) | part 2 runs: rows the list does not count (K-105), the API and the ties (ST-7, ST-9); the page in the menu (K-106, the look); an action for a server path (K-107, no lane) |
| pages, part 2, step A | `0e054af` | a suggested line can be edited in its row (UI-17's rest); a job's page opened plainly lights the item for the whole job (UX-29); the applied page no longer repeats the Keep line (UX-39); the Status page went from 16.6 phone screens to 3.8 (UX-35) | on the lab the door's plan from Devices is refused for the laptop's known limit, so Apply and Keep were not walked: the use department's in round 6 |

The architect numbered what these lanes built: **decisions A187 to A206** (`5f335ec`), with eight
older rows amended; ARCH-20 to ARCH-28 have their text in [issues/ARCH.md](issues/ARCH.md).

**Four lanes run.**

| Lane | Branch | Tickets | Files |
|---|---|---|---|
| the look, second round, part 2 | `dev/b5-look` | UX-39's draining bar; UX-36's "Glass: off"; K-16; `/state` in the menu and its tables on a phone (K-106); the Lows (UX-40, UX-41, UX-46 to UX-50, K-14, K-17 to K-19, K-24, K-36) | `server/src/style.css`, `base.css`, `skins/`, `keep.js`, `html.rs` for the menu |
| state, part 2 | `dev/b5-state` | an unknown row count (K-105); what the answers kept hold; ST-7; ST-9's parts outside the look's files | `server/src/state.rs`, `state/`, `core/src/state.rs`, `api.rs` |
| ARCH-4 | `dev/b5-arch4` | the board in a test becomes a module; with it ARCH-1's check on a board with three networks | `packages/router/src/simulated.rs`, one line in each file of `programs/`, the tests of every way |
| the pages builder's small follow-up | `dev/b5-pages` | a refused plan shows a kept secret as going to none (K-98); the two state routes in `pages.rs`' table of routes (K-92) | `server/src/lifecycle.rs` (one function), `pages.rs` |

Round 6 runs on the head that has the look's part 2 and the state lane's part 2.

### The next lanes

At most six at once; two places are free. In order:

| # | Lane | Tickets | Starts when | What it needs |
|---|---|---|---|---|
| 1 | **the jobs' sweep** | the order and names of ARCH-18 (eight ways, twelve pages, nine checks); ARCH-16; K-48; "parsed at most once" (ARCH-17); the jobs' own words (UX-42, UX-45) | ARCH-4 merges (it runs now) | every job's folder, one builder a group of folders |
| 2 | **pages, part 2, to its end** | K-23 with ARCH-8; K-13; K-100; O20; ARCH-10 last, which also ends one of the server's two circles (ARCH-13) | the pages builder's follow-up and the look's part 2 merge | `html.rs` and what it becomes |
| 3 | **K-47's third part** | `registry::find_way` builds all 29 jobs to find one way | the lead's word: it is one changed line in a shared file | `packages/router/src/registry.rs:219-221`: ask `one(job)` where it calls `built()`; a test that every job's every way is found the same. The jobs' sweep can carry it |
| 4 | **the small security lane** | K-108 (the gatekeeper's lists fetched from an address checked and pinned, decision A200); K-103 | ARCH-4 merges | `jobs/gatekeeper/` for its lists, `programs/fetch_pin.rs` |
| 5 | **ARCH-6**, then the import's order and the recipes | ARCH-6; ARCH-28 on its shape (the flow lane); then F-7 with UI-3 and F-86 | the pages builder leaves `pages.rs`; the owner's OW-19 for the recipes | `packages/router/src/dropin/`, `jobs/backup/`, `jobs/home_network/mod.rs`, `server/src/dropin.rs`, `pages.rs` |
| 6 | **ARCH-2** | the monitor as a module; K-60 with it | ARCH-4 merges | the monitor's eight files |

Small third rounds, each a day, as a place is free: **steady** (K-35, of size M: a look at the
first byte before TLS; K-91, the OpenWrt page; K-95, decision A199's sentence; UX-43's time
marks), **health** (ARCH-27: the HTTPS check's size cap and its time to the first byte),
**install** (ARCH-3's fifth place, decision A188; K-101; ARCH-24 after the board's answer; MS-8
after MS-1), **docs** (K-94, K-102), **wifi** (F-15, F-16; W-3 once its small design is
agreed), **lifecycle** (K-72 after security's view), **machine** (K-90, before any job asks a
drive; K-104, once seen again), **firewall** (K-99), **roads** (K-93), **shield** (NET-21 and
F-34 after the board). K-107, an action for a server path, is core's and has no lane.

**A reader of wick's own on each connection was judged not worth it** (the architect, on the
steady builder's P-5: a second parser on every request's path). So BB-21's rest goes with
BB-7, the owner's word on refusing a chunked body with 411; a slow header is closed; a
malformed head stays the framework's, and decision A174 names the exception.

Wave 2's lanes follow as designed (networks, anywhere network, relay, monitor, scenarios; the
state view's page is merged): each waits for the owner (OW-15, OW-19, O25, Q1) or for ARCH-2.

### What the builders asked of others

Every "Needs from others", "Seen for other lanes or the architect" and proposal in the
42 records was read: wave 1's nine, wave 1b's four, the install, pages, links and joins lanes', wave 4's nine, and the sixteen of its end and wave 5. What another
lane had already done is not listed (the firewall, wifi and shield lanes did the documents
builder's needs; the flow and door lanes did the lifecycle builder's; the lead mended
`architecture.md` and `GLOSSARY.md`, and made the machine builder's needs at its merge; the
health lane wrote its tick's lines as talk; `answer_send_seconds` is in the list of
parameters). The rest became tickets, each checked in the code or on the running program:

| Ticket | What | From | Lane that holds the file | Column |
|---|---|---|---|---|
| K-41 | pictures are drawn while the monitor's lock is held, and the channel map runs `iw` there | wifi | steady, second round, part 1 (merged `5a93cf5`) | Testing |
| BB-7 | refuse a chunked request body with 411 | steady (its P-2) | steady, second round (`steady.rs`), once the lead numbers the decision | Ready |
| K-42 | "On this page" repeats a heading | wifi | pages, second half, part 1 (merged `e86d931`) | Testing |
| K-43 | the importer leaves out doors for chosen senders and the country | firewall, wifi | flow, second round (merged `403b7b2`) | Testing |
| K-44 | the import says "High" where the tools say `high` | door | rest (merged `521ce78`) | Testing |
| K-45 | two comments that are no longer true | door, the architect | door, second round (merged `73c0ebd`) | Testing |
| K-46 | a bad pasted backup gets two problems | flow | flow, second round (merged `403b7b2`) | Testing |
| K-47 | three small costs: the layout copied, the chain check kept twice, 29 jobs built to find one | lifecycle, door | steady, second round, part 1 (merged `5a93cf5`) | Testing |
| K-48 | which jobs show who is at home is a list in the registry | door | the jobs' sweep | Backlog |
| K-49 | one parsed ruleset is still 265 KB | firewall | standards 2 (`programs/nft.rs`) | Backlog |
| K-50 | the gatekeeper's reader of its own table, and a set after a chain | firewall | firewall, second round (merged `1222865`) | Testing |
| SEC-15 (was K-51) | a list of your own may resolve to the router or a home device | shield; the security department filed it in round 5 | shield, second round, and small (merged `cdd89bc`, `af9db91`) | Testing |
| K-52 | the older test that keeps the server out of the jobs never reads `main.rs` | shield | lifecycle, second round, part 2 (merged `a31cf96`) | Testing |
| K-53 | glossary rows proposed and not added, or to be folded | steady, health | two rows added by the docs lane; the fold is the lead's | Doing |
| K-54 | two names drawn on top of each other on the channel map | wifi | wifi, second round (merged `66a000e`) | Testing |
| K-55 | a job's folder reads a file by itself and names the machine | wifi, structure | wifi, second round (merged `66a000e`) | Testing |
| K-56 | a timetable's target jobs are planned from an old look | the architect | lifecycle, second round, part 1 (merged `ee02c86`) | Testing |
| K-57 | no rule says in which order the locks are taken | the architect | steady, second round, after it is measured | Backlog |
| K-58 | no token can be given the owner's word: the form has no box, `wickd token` no `--people` | door, rest | seen fixed by its department | Done |
| K-59 | loss is told as a slowdown, and has no lane of its own on the timeline | health | ux and joins (merged `16ff8a0`, `2fe3ce8`) | Testing |
| K-60 | the health checks job reads the clock itself | structure | with ARCH-2, which moves the code | Backlog |
| K-61 | a fourth way for the structure test to fail: a number that fell may not grow back | structure | structure, second round, on the architect's word | Backlog |
| K-62 | `architecture.md` names the old home of a way's declared types | structure | the lead | Ready |
| K-63 | `Reading::Microseconds`: an answer under 1 ms reads as 1 ms | steady, rest | joins (merged `2fe3ce8`) | Testing |
| K-64 | no server test walks UI-4's check on the lab | machine | joins (merged `2fe3ce8`) | Testing |
| K-65 | the lab says on no page what it still pretends | machine | ux (merged `16ff8a0`) | Testing |
| K-66 | a form saved unchanged still plans a step, on a router where wick has written nothing | rest | machine and health (merged `3270f8a`, `4445ff7`) | Testing |
| K-67 | nothing in the engineer's manual or the course points at `wickd install`; two more lines of documents | install | docs and install, second rounds (merged `5f07eb1`, `2cfa9e2`) | Testing |
| K-68 | one rule written twice, in name lookup and in hosting | links | joins (merged `2fe3ce8`) | Testing |
| K-69 | a refusal by status alone does not stop a public name's updates | links (its P-4) | seen fixed by its department | Done |
| K-70 | the Backup form states a limit no request can carry | pages (its need 8) | joins (merged `2fe3ce8`) | Testing |
| K-71 | a job cannot say its next step as a value | rest (its P-2) | lifecycle, second round, part 2 (merged `a31cf96`) | Testing |
| K-72 | an approval binds a file by its whole text, so a request cannot carry a changing address | links (its P-2) | lifecycle, second round, part 2 (running), after ARCH-12 | Ready |
| F-93 | a public name kept at Cloudflare | links (its P-3) | none: links, second round, after K-72 | Backlog |
| K-73 | the fourth tool needs a short name for the phone's tab bar | ux (its P-1) | pages, second half, part 1 (merged `e86d931`) | Testing |
| UX-42, UX-43, UX-45 (were K-74) | jobs' own words work against the look: muted first paragraphs, sentences in number tiles, a history's figures as a sentence | ux; the critic filed them in round 5 | the figures are tiles now (steady's part 1); the tile's name: pages; the words: the jobs' sweep | Ready |
| F-87 | `wickd uninstall` | install (its proposed ticket) | install, second round (merged `2cfa9e2`) | Testing |
| K-76 | a held first guard did not stay held across a reboot (High) | docs, security | seen fixed by its department | Done |
| K-77 | a known tuning key at the top of `wickd.json` stops wickd from starting | steady (its P-1) | steady, second round, part 2 (merged `454ab73`, `55e2cba`, `f6cc787`, `58a95d8`) | Testing |
| K-78 | the words "a door you opened" are written by the gatekeeper and read by hosting, each with its own copy | security | firewall, second round (merged `1222865`) | Testing |
| K-79 | a timetable approved before K-69 must be approved again, and nothing says so | security | the lead (the upgrade's note); the page's words with ARCH-12 | Ready |
| K-80 | two bounds on what wickd keeps were constants | lifecycle | steady, second round, part 1 (merged `5a93cf5`) | Testing |
| K-81 | five places in the engineer's manual still describe one look per job | lifecycle | docs, third round (merged `9bf85c2`) | Testing |
| K-82 | a stale comment at the head of the hosting way | docs | shield and links, small (merged `af9db91`, `cb82f2d`) | Testing |
| K-83 | seven places in the lead's documents are behind the merges | docs, ARCH-1, install | the lead | Ready |
| K-84 | the test that no job imports another stops at a file's first `#[cfg(test)]` | ARCH-1 | structure, second round (merged `50110b2`) | Testing |
| K-85 | a public name's update server may resolve to the router or a home device | black box, shield (its P-2) | shield and links, small (merged `af9db91`, `cb82f2d`) | Testing |
| K-86 | nothing on a page says the first guard is held | install | steady, second round, part 2 (merged `454ab73`, `55e2cba`, `f6cc787`, `58a95d8`) | Testing |
| K-87 | three places in the documents name the old way to turn the first guard on | install | docs, third round (merged `9bf85c2`) | Testing |
| K-88 | the load balancing page takes NetworkManager's word for a link that is down, not the kernel's | roads | bits (merged `e2acc3a`) | Testing |
| K-89 | the HTB way counts no overhead on an Ethernet line | roads | bits (merged `e2acc3a`) | Testing |
| K-75 | the answer-time graph still rounds each time up to a whole millisecond | joins | steady, second round, part 1 (merged `5a93cf5`) | Testing |
| K-90 | the count of programs that will not end is of all programs together, not the asking way's own | the architect (decision A196 against the code) | machine, third round | Ready |
| K-91 | the OpenWrt reader has no page | flow | steady, third round | Ready |
| K-92 | the header table of `pages.rs` does not list the two state routes | state | the pages builder's follow-up (running) | Doing |
| K-93 | on an Ethernet-framed device HTB's overhead counts 14 bytes more than the line | bits | roads, third round | Ready |
| K-94 | the documents test cuts a file at its first `#[cfg(test)]` | structure | docs, fourth round | Ready |
| K-95 | the page that asks the password again gives one reason for every high change | flow (its P-2) | steady, third round | Ready |
| K-96 | a road typed without its connection is planned again at every Check | machine | mended by the bits lane | Testing |
| K-97 | DD-WRT's automatic channel is imported as "no automatic channel" | wifi | mended by the bits lane | Testing |
| K-98 | a refused plan shows a kept secret as going to none | bits (after pages) | the pages builder's follow-up (running) | Doing |
| K-99 | a road behind a guest's connection is dropped as spoofed, with no word | firewall | firewall, third round | Ready |
| K-100 | a suggested line carries one value | health | pages, part 2: the lead's word | Ready |
| K-101 | the old flag `--first-guard-anyway` is still taken | docs | install, third round | Ready |
| K-102 | three places in the documents are behind wave 5 | small, machine | docs, fourth round | Ready |
| K-103 | the reserved test ranges count as on the internet for every fetch | security (the short look), small | shield and links, third round | Ready |
| K-104 | the home network plans again when a form with an added network is sent twice | machine | machine, third round, once seen again | Ready |
| K-105 | the state list shows 0 rows for a table whose rows it does not count | state | state, part 2 (running) | Doing |
| K-106 | the State page is in no menu | state | the look, part 2 (running) | Doing |
| K-107 | a page can link only to a job, not to a server path | state | core: no lane holds it | Ready |
| K-108 | the gatekeeper's downloaded lists are fetched by name, not pinned | the architect (decision A200 against the code) | the small security lane, after ARCH-4 | Ready |
| ARCH-27 | an HTTPS check reads the whole page on every round | health; the architect | health, third round | Ready |
| ARCH-28 | an import that moves the home network cannot be finished while the pool holds a fixed address | flow; the architect | flow, third round, on ARCH-6's shape | Backlog |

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
`boot::apply_kept` (RQ-M5's last place, with ARCH-3). From wave 4's records: the steady
builder's seven exact changes for UI-25, UI-26, UX-44 and BB-15 (the rests of those four); the
lifecycle builder's lines for ST-4 (what it reads of the answers kept); the shield builder's
five steps on the board for NET-21; the security builder's list for the owner's first run on
Linux; the ST-1 builder's eight choices where the design was open. One more became part of a
department's ticket: the blocklist's 10-second test that failed a gate at a load of 130 is
RUN-15's.

### Later, and what each waits for

| What | Tickets | Waits for |
|---|---|---|
| the board | NET-21 then F-34; ARCH-24; NET-15, NET-24 and NET-20 shown; SEC-9 and SEC-11 end to end; RUN-4, RUN-5; MS-7's memory runs | the owner's OW-7 |
| the owner | F-65 (OW-28); the memory budgets (OW-27, Q1, Q2); NET-22 (O19); BB-7 with BB-21's rest (411 for a chunked body); the recipes (OW-19); storage and hosting (H1 to H15) | an answer |
| a design | BB-L3 and BB-19 (the agents' schemas); W-3's age of a survey; K-61 (the architect's word) | the architect |
| security's view | K-72 (an approval that binds a file by its shape); F-56 | the security department |

### The order from here

1. **Now.** Four lanes run: the look's part 2, the state lane's part 2, ARCH-4, and the pages
   builder's small follow-up. Round 6 runs on the head that has the first two:
   [round-6.md](round-6.md) has each department's list.
2. **The jobs' sweep when ARCH-4 merges.** ARCH-4 runs alone in the jobs' tests until then.
3. **The pages lane's part 2 to its end**, ARCH-10 last; with it the server's second circle
   ends, and one line in the lifecycle's file ends the last (ARCH-13).
4. **K-47's third part** is one changed line in a shared file: the lead's word, or the sweep.
5. **ARCH-6, then ARCH-2.** ARCH-6 needs `pages.rs` back from the pages lane; ARCH-2 needs
   ARCH-4. With them the architect's list for code structure is down to ARCH-5 (the owner's
   OW-15).
6. **Wave 2**, then **storage and hosting**: both wait for the owner's answers.

The three that sweep, with what rides in their window:

| Order | Ticket | What it does | Starts after |
|---|---|---|---|
| 1 | ARCH-1 (the architect's N1) | one module finds the inside networks; the jobs stop naming the main bridge | merged, `7c66ae7` |
| 2 | ARCH-4 | the board in a test becomes a module; 33 copies of one helper go | it runs now (`dev/b5-arch4`) |
| 3 | ARCH-2 (the architect's M0) | the monitor becomes a module of its own; K-26 and K-60 are done with it | ARCH-4; ARCH-13 with ARCH-9 |
| after 2 | ARCH-18 (CR-3), ARCH-16 (MS-2), K-48, UX-42 and UX-45 | pairs of blocks written twice move below both; eleven ways go into the trait's order, and the pages and checks get one name; the concept draws, takes and checks a job's parameters; each job declares whether it shows who is at home | after ARCH-4 merges; ARCH-18's four pairs are merged (ARCH-1, roads) |

### Wave 2: the owner's named features and the second designs, six lanes

From the architect's designs ([swarm-architect](../judging/swarm-architect.md) 1.7, 2.7, 3.6,
4.8 and 7; [swarm-architect-2](../judging/swarm-architect-2.md) 1.7, 2.9 and 4), in its order.

| Lane | Tickets, in order | Files it owns | Waits for |
|---|---|---|---|
| networks | UI-18; then ARCH-6 and F-7 with UI-3 and F-86 (the recipes, moved up), beside F-67, F-6, F-3 and F-8, one builder a folder; K-50 and NET-27 before F-67; NET-24 with ARCH-1's module. Second track: F-68, then F-69, F-70 and F-71 side by side; then NW3-01, F-9, F-17, F-19 | `packages/router/src/networks.rs` (from ARCH-1); `jobs/gatekeeper/`, `jobs/wireless_network/`, `jobs/home_network/`, `jobs/traffic_shaping/`; new `recipes/` and `server/src/recipes.rs`; second track: `jobs/address_pool/`, `jobs/name_lookup/`, `jobs/ipv6/` | ARCH-1; F-7 also ARCH-6 and OW-19; the second track O25 |
| anywhere network | ARCH-5; then F-29 beside the settings (F-26, F-28, F-72, F-25); F-73; F-74; F-27 | new `jobs/anywhere_network/`; `jobs/tunnel/` during the move; `programs/tailscale.rs` | OW-15; F-25's switch OW-16; F-74 after F-78; F-27 after F-7 |
| relay | F-1 with O27 and K-3, beside F-37; then F-75, F-38, F-76, F-77 | `jobs/uplink/`; new `jobs/finder/`, `programs/avahi.rs` | F-37 after ARCH-1 and F-67; F-75 after F-6; F-38 after F-68 |
| monitor | O32 and O7 at once; then F-51 beside F-78; F-46; F-79; F-47; F-81 with the rest of NET-17; F-45, F-48, F-50, F-52; F-80 last | `packages/router/src/monitor/` (from ARCH-2); new `server/src/numbers.rs`, `heartbeat.rs`; `jobs/usage/` for F-47 | ARCH-2; F-46 also ARCH-3 and OW-18; F-47 OW-17 |
| state | ST-1 is merged; ST-2 then ST-3 can start, beside ST-4 (in steady's part 2, which runs) then ST-5; ST-6; then ST-7, ST-8 and ST-9 side by side | new `core/src/state.rs`, `server/src/state.rs`; added lines in the files of `programs/` and `board/mod.rs`; one added function in `journal.rs`, `applier.rs`, `config.rs`, `tls.rs`, `schedule.rs`; `api.rs`, `mcp.rs`; new `docs/state.md` | ST-4 on ARCH-13 with ARCH-9; ST-6 on UX-3; ST-8 on OW-23 |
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
| P-2 | One shared module finds the inside networks; no job names a bridge | **A182.** ARCH-1, merged |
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
which belong to the same rule. **The lead has numbered that rule: A161, A162 and A163**, and since then A180 (P-24) and A181 (P-21, P-23). Five
carry a question for the owner: P-23 (OW-23, OW-24), P-25 (Q1), P-28 (Q2), P-29 (OW-25), P-31
(Q3).

| # | Rule, in short | Built with |
|---|---|---|
| P-21 | State is declared as data, beside what owns it; the page, the API and the agent tool name no table | **A181.** ST-1, merged |
| P-22 | The state doors never make the router work: the list asks the machine nothing, a machine table at most its one question, and nothing reads again by itself | ST-6, ST-7, ST-8 |
| P-23 | How a value may be shown (open, personal, secret) is a property of its column, with no default; a program's answer and a file's text are never shown as they are | **A181.** ST-1, merged |
| P-24 | One answer per question: kept once, counted, capped, parsed at most once | **A180.** ARCH-17, merged but for "parsed at most once" |
| P-25 | One program, two profiles: `small` or `roomy` in `wickd.json`; wickd never chooses from the machine while it runs | MS-1 |
| P-26 | A cap never reaches a plan; a plan is always made from a fresh look; lowering a cap removes nothing | MS-4 |
| P-27 | Every bound on kept state has a name | ARCH-19 |
| P-28 | The state tables are the memory ledger; the gate holds its sum under each profile's budget | ST-4, MS-7 |
| P-29 | The code rule is held by one test whose limits only move down | **A161.** CR-1, merged. The structure builder's P-1 is this rule as built: each limit a named constant the owner may move, one at a time |
| structure P-2 | A program's file may name the checked value types `net` and `clock`, as well as core | **A162.** CR-1, merged: about 20 lines name `net` today, and the architect's table said "core" only |
| structure P-3 | The list of known exceptions moves up only at a merge of code written before the gate, with the reason in that lane's record; after that, a number that grew is mended, not raised | **A163.** CR-1, merged: done once, for the blocklist's `fields` |
| P-30 | The concept draws, takes and checks a job's parameters, as it does a way's | ARCH-16 |
| P-31 | The password check's cost is two named numbers, written into each hash | MS-5 |

**The architect's P-32 to P-47** (the third designs: storage and hosting). They wait for the
owner's answers, and for the lead's number when each is built. In short: an add-on is a job,
and the catalogue is drawn from the add-ons' own declarations (P-32); hosting is a second
package, `packages/addons` (P-33); a room is made by one module, with two adapters (P-34);
the root helper holds the room's shape (P-35); the reserve is a hard cap on all rooms together
(P-36); each add-on owns its room whole (P-37); no wall, no room (P-38); the store is always
its own file system, and nothing of the base system waits for it (P-39); a plan never deletes
stored data (P-40); kept moments are made by the router, where no room can see them (P-41);
nothing hosted answers on a name or door of the admin pages, and a session is good only from
the address it was made from (P-42, ARCH-23); reach starts at nobody (P-43); "host your own"
is switched on only in `wickd.json` by hand (P-44); to a known server wick asks and points and
never changes (P-45); wick writes no boot file of the machine (P-46); a router that hosts
nothing pays nothing (P-47). The whole table is in
[swarm-architect-3](../judging/swarm-architect-3.md), section 10.

**Wave 4's builders.** The lead has numbered what is merged: A175 to A186.

| From | # | Rule, in short | State |
|---|---|---|---|
| docs | P-1 | A lab step the course quotes is marked and kept by the test; a lesson's new step comes with its mark | **A186**, with P-2. merged for 19 steps; K-39's rest |
| docs | P-2 | A recovery command on a page is checked against the files it undoes, not only read | **A186.** merged for the Pi page |
| shield | P-1 | Turning a protection off is rated by the job, from what was built, until core has a field for the owner's word | **A175.** merged (SEC-10) |
| shield | P-2 | A list of your own is fetched from an address checked at the last look, and pinned | **A176.** merged (SEC-15); the hosting fetch could take the same: K-85 |
| shield | P-3 | NET-21 waits for the board; if dnsmasq forwards, a switch that names its cost | not built: NET-21 |
| security | P-1 | Root reads its curl files only from root's own `/etc/wick-hosting` | **A177.** merged (SEC-9) |
| security | P-2 | Install keeps any shipped file whose text differs as `<file>.wick-old` | **A178**, with install's other rules as root. merged (SEC-14) |
| security | P-3 | The IPv6 record stays the router's own address until an approval can bind a file by its shape | **A179.** merged (NET-23); the rest is K-72 |
| lifecycle | P-1 | An answer about the air is kept for pages five minutes after the kernel forgets it, and never reaches a plan | **A180**, with the architect's P-24. merged (W-3) |
| ST-1 | P-T1 | `state_rows_shown` is declared in the server with its other parameters, by ST-6 | not built: ST-6 |
| ST-1 | P-T2 | "At" (a stage, the start, a tick, a request) is the word for when a table is touched | **A181**, with the architect's P-21 and P-23. merged (ST-1) |
| ARCH-1 | P-a | A way's allowances may be joined from shared parts, which live in the layer below both ways | **A182**, with the architect's P-2. merged (`programs::join`) |
| steady | P-1 | wickd starts when a known tuning key sits at the top of `wickd.json`, takes it as tuning, and says to move it | in work: K-77 |
| steady | P-2 | A request whose body was not read to its end ends its connection | **A183**, with P-3 and P-4. merged (BB-13) |
| steady | P-3 | `connections_kept_free`: the last places are for an address that holds no connection yet | merged (BB-14) |
| steady | P-4 | One rule says who asks, for the guard's refusals and the web layer's | merged (A174's last place) |
| install | P-1 to P-4 | A held first guard is the absence of both its starters, read by install and by the boot stage; one command each way (`--first-guard-on`, `--first-guard-off`); install turns the guard on by itself only on a first install that finds the home bridge; turning it off never stops the unit | **A185**, which amends A170. merged (K-76) |
| install | P-5 | `wickd uninstall` shows its plan and takes `--apply`; it keeps the stores unless `--erase` and the typed word | **A185.** merged (F-87) |
| roads | (its mend) | With sharing on, a road whose link is down is skipped | **A184.** merged (NET-20) |
| roads | P-1 | A default for `check_file` in the `Job` trait would remove the forwarding every job writes alike | not built: for the architect; the last of ARCH-18's fourth pair |

**Wave 4's end and wave 5.** The architect numbered what these lanes built: **A187 to A206**
(`5f335ec`), and amended eight older rows (A58, A149, A151, A166, A167, A174, A176, A185). Where
the code does not yet do what a decision says, there is a ticket: A188 (the boot stage still
writes outside the one door: ARCH-3's rest), A196 (K-90), A199 (written as not built: K-95),
A200 (K-108), and A166 and A198, each amended with a "not built" that ARCH-27 and ARCH-28 lift.
Two proposals were turned down or left to the owner: the steady builder's P-5 (a reader of
wick's own on each connection: not worth a second parser on every request's path) and the door
builder's P-3 (more than one admin: OW-28). The steady builder's P-6 (RUN-12's two numbers) is
what the memory ledger now questions (OW-27). The look builder's P-4 was decided by the lead:
UX-38 is in Won't do.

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
| steady | P-2 | A chunked request body is refused with 411 (RFC 9112, 6.3) | not built: BB-7, the owner's or the lead's call. BB-13 was mended without it. Browsers' forms and the agents' clients send a length; BB should try the usual agent clients before it merges |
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

Five epics, all in Backlog, with their stories under them since the architect's third
designs came in ([swarm-architect-3](../judging/swarm-architect-3.md), 8.2): **RM** rooms and
the reserve (8, under F-88), **SR** the store (9, under F-89), **AD** add-ons and the
catalogue (12, under F-90), **RC** reach and known servers (6: RC-5 under F-91, the others
under F-92). Seven tickets came with them. Four are hosting's own and wait with it: ARCH-20
(the server knows one package), ARCH-21 (the helper's unit check knows one shape), ARCH-25
(what a way needs of the hardware) and ARCH-26 (install what a way needs). Three are faults in
today's code and are Ready: ARCH-22, ARCH-23, ARCH-24.

The owner's fifteen choices are H1 to H15 in the Owner list. H1 and H5 hold all of it; H2 and
H4 hold RM-7; H7 and H8 hold SR-3 and SR-6; H10 holds RC-4; H13 holds AD-11; H14 holds RM-3's
words for a Pi. The architect's order once they are answered: ARCH-20 with AD-2, and ARCH-21
with RM-1 and RM-2, one at a time; then four lanes by folder (rooms, store, add-ons, reach).
The package would add about 1.0 to 1.4 MB: with the first designs' lanes the program would be
10.0 to 10.7 MB of its 12,000,000.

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
| Storage and hosting | F-88 to F-92 and their 35 stories, with F-63 and F-64 | H1 to H15, on the page the owner has; OW-26 for five smaller questions |
| The owner's own try of install's mends on Linux | SEC-12, SEC-13, SEC-14, SEC-9, SEC-11; K-76 | OW-7. The security builder's record has the commands ("What the owner must try on Linux"): a hostile `PATH`, a planted link, a changed unit, and the two hosting folders |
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
| The Pi page's way back from a lock-out, walked on a Pi with the guard enabled; a held first guard after a reboot | DOC-22, K-76 |
| Whether dnsmasq forwards a question of another type for a blocked name: the shield builder's five steps with `dig` | NET-21: it decides whether there is anything to mend |
| Whether `RestrictNamespaces=` holds on arm64 | ARCH-24 |
| A channel chosen at start on a real radio: the radio's own choice, and never a radar channel | NET-15, F-14: nothing of the Wi-Fi lane ran on a radio |
| A network behind a home device reaching the internet; every rule the firewall lane wrote, through `nft -c` | NET-24, NET-27, NET-30, K-50: there is no nft on the Mac, so `nft -c` never ran |
| A masked first guard at boot; install and uninstall with a masked or linked unit | SEC-18, K-76, F-87: shown on the recorder only |
| The memory ledger's lines against real memory | MS-7, OW-27: 61.2 MiB at the caps is a sum, not a measure |
| A cable pulled with sharing on; `dig HTTPS` for a blocked name; an exempt device's IPv6 lookups in a home with only its own (ULA) addresses; whether the uplink's IPv6 address is a temporary one | NET-20, NET-21, NET-18, NET-23 |
| A service name equal to one of the router's own names, on a machine that publishes them | K-4: round 5's lab publishes none |
| Every Raspberry Pi claim | F-57, NET-8, DOC-2 |

---

## Round 6

Round 6 tests what is merged at `21f0ca8`. **[round-6.md](round-6.md) has the lists**: for each
department the tickets in Testing to check again, each with where its own steps are; the
known-open ones not to file again; and what is new since round 5 that nobody has tried.

| Department | To check again | Known and open | Still in Doing | New, tried by nobody |
|---|---|---|---|---|
| stability and speed | 16 | 7 | 0 | 6 |
| networking | 32 | 13 | 0 | 8 |
| security | 9 | 7 | 0 | 6 |
| documents | 19 | 5 | 1 | 4 |
| black box | 12 | 5 | 0 | 5 |
| use | 21 | 8 | 4 | 7 |
| the look | 16 | 6 | 17 | 4 |
| code structure (the architect, if it looks) | 11 | | 1 | |

"Still in Doing" is what the four running lanes hold for that department: round 6 runs on the
head that has the look's part 2 and the state lane's part 2, and each such ticket has one
line in [round-6.md](round-6.md) to move up when its lane merges.

### What round 5 said, and the short looks after it

Round 5 tested `16ff8a0`, all seven departments on one build: 79 new tickets (7 High, 30
Medium, 42 Low) and 145 seen fixed. Scores: stability 8.3 (it was 6.0), networking 7.8 (6.5),
security 7.6 (8.4), documents 7.5 (6.5), black box 7.4 (7.0), use 7.2 (6.5), the look 7.0
(5.5). Each department's file is `issues/<department>-r5.md`.

Two departments looked again at `ac55108`, after the first lanes of wave 4:

| Department | Score | Checked again | New | What kept it under 9.5 |
|---|---|---|---|---|
| security | 9.3 (7.6) | 15: all fixed, SEC-17 in part | SEC-18 (Low) | SEC-18, SEC-16 and SEC-17's rest: all three are merged since |
| black box | 9.0 (7.4) | 6: five fixed, BB-15 in part | BB-20, BB-21, BB-22 (Low) | BB-21, then BB-20 and BB-22, and a gate test with each slow shape: all merged since but BB-21's rest |

Fourteen tickets moved to Done on the two looks. Their files are `issues/SEC-r5b.md` and
`issues/BB-r5b.md`.

### What round 4 and round 5 could not reach

Testing still owed. What was work became a ticket.

| Department | Not covered yet |
|---|---|
| networking | Twelve jobs not swept since round 4: load balancing, road map, hosting, usage, devices, diagnostics, schedules, backup, software, admin access, system, This board. How the router behaves when the uplink's network overlaps the home's. Whether road-map roads outlive a NetworkManager restart |
| security | The release build's supply chain: cargo-deny and cargo-audit are not installed. Every file root's programs read from a folder wickd owns (`/etc/wick/dnsmasq/*`) |
| black box | BB-14's second question: whether an address that holds one connection can starve one that holds none (three addresses). The 12-hour session limit, never waited out. A 503 for an answer over `answer_time_seconds` |
| stability and speed | The monitor's history at its memory bound over hours (the lab keeps every results file, which drowns it). TLS under load. A real `systemctl stop` and a watchdog (O32) |
| documents | Prose numbers outside the generated parts. The 13 lab steps that cannot be marked |
| use | A real screen reader. The guest network walk on a router that has a second Wi-Fi name |
| the look | Safari itself, a real phone, glass with no GPU, the first screen of a real router (no test banner) |
| code structure | Which locks may be held together (K-57). The structure of the tests |

---

## Round metrics

The owner: *"If a round of testing is done, tell me the metrics."* The lead adds a row to each
table after every round. The ticket and feature tables are printed by
`python3 -I scripts/board-count.py`.

**Round 4's testing is complete.** Eight departments filed 132 tickets, seven of them with the
architect's second designs: none Critical, 18 High, 52 Medium, 62 Low.

**46 merges of fixes are in**: wave 1's nine lanes, wave 1b's four, the third part's four, wave
4's twelve and wave 5's thirteen, some in parts. Four lanes run.

**Round 5 is whole, and two short looks followed it.** Round 5's seven scores were 7.0 to
8.3. Security and black box looked again at `ac55108` and scored 9.3 and 9.0. **One High is
open: UI-3**, the guided path, which waits for ARCH-6, the recipes and the owner (OW-19). The
critic's three Highs of round 5 are merged and in Testing (UX-26, UX-27, UX-28), like every
other High since round 4. No department has seen them yet: round 6 does.

**Round 6 can start**: 136 tickets wait in Testing, and [round-6.md](round-6.md) has each
department's list.

**Storage and hosting** wait for the owner's fifteen choices (H1 to H15); nothing of it is
built.

### Scores by area

The owner's line is **9.5** in every area. Rounds go on until no cell is under it.

| Round | Networking | Security | Black box | Stability and speed | Documents | Use | The look | Code structure | Features |
|---|---|---|---|---|---|---|---|---|---|
| Round 4 | 6.5 | 8.4 | 7.0 | 6.0 | 6.5 | 6.5 | 5.5 | 7.0 | 6.0 |
| Round 5 | 7.8 | 7.6 | 7.4 | 8.3 | 7.5 | 7.2 | 7.0 | not scored again (7.0) | 6.5 |
| The short look after round 5 (`ac55108`) | | 9.3 | 9.0 | | | | | | |

No area is at the line yet. What stands between each department and 9.5, as the planner
reads its last file and what merged since. "Merged" means in Testing: no department has seen
it, so no score has moved for it.

| Area | Last score | Highs open | What stands between it and 9.5 |
|---|---|---|---|
| Security | 9.3 (the short look) | none | Its three were SEC-18, SEC-16 and SEC-17's rest: all merged, so round 6 can close the list. Then only what the board must show (SEC-9, SEC-11, install on Linux) and the owner's OW-23 |
| Black box | 9.0 (the short look) | none | BB-20, BB-22 and the gate's slow shapes are merged. BB-21's rest goes with BB-7, the owner's word on a chunked body; a malformed head stays the framework's by decision A174. Then BB-16 to BB-19: two merged, BB-19 waits for a design |
| Stability and speed | 8.3 (round 5) | none | RUN-12 and RUN-13 are merged, and so is K-40. Left: RUN-4 and RUN-5 on the board, RQ-L7, the HTTPS check's size (ARCH-27), and the memory ledger's 61.2 MiB against 48 (OW-27) |
| Networking | 7.8 (round 5) | none | Of its seven Mediums five are merged (NET-18, 19, 20, 23, 24). NET-21 waits for the board, NET-22 for the owner (O19). Then NET-15 is merged and NET-16 needs a board with two radios |
| Documents | 7.5 (round 5) | none | Its list (DOC-22 to DOC-26, K-39) is merged whole. Left are slips: K-94, K-102, and the lead's own lines (K-83) |
| Use | 7.2 (round 5) | UI-3 | UI-3 waits for ARCH-6, the recipes and OW-19; ARCH-28 (an import that stops on a router in use) waits for ARCH-6 too. UI-21 to UI-25 and UI-17's rest are merged, and so are the Lows of its list |
| The look | 7.0 (round 5) | none open; three in Testing | UX-26, UX-27, UX-28 and nine of the ten Mediums are merged, UX-29 and UX-35 with the pages lane's step. Parts of UX-36 and UX-39 are in the look's part 2; UX-38 was decided against. Then the twelve Lows, and Safari and a real phone, which nobody has seen |
| Code structure | 7.0 (round 4) | none | ARCH-17, ARCH-1, ARCH-3 and ARCH-13 are merged, each with a small rest; the server's circle fell from 26 modules to 5. Left: ARCH-4 (next), ARCH-2, ARCH-6, and ARCH-5, which waits for the owner |
| Features | 6.5 (the planner's count) | | Ten gaps among the 60 features nearly everyone expects: four partly, six missing. Five of the six wait for the owner or a board (two radios, wick updating itself, a first-start page, an image, a message when something is wrong); the sixth is the guided path (UI-3) |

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
| The joins lane merged; round 5, five of seven departments | `2fe3ce8`; round 5 tests `16ff8a0` | 50: SEC-9 to SEC-17, NET-18 to NET-30, DOC-22 to DOC-32, UI-21 to UI-30, BB-13 to BB-19 | 50 placed; none turned down | 102 seen fixed in round 5, so 105 Done; 65 in Testing; 9 more merged in part | 306 | 0 | 6 | 39 | 106 | 111 (T1 16, T2 51, T3 44) | 44 |
| Round 5 whole; 26 lanes merged; the hosting record placed | `2cfa9e2`; round 5 tested `16ff8a0` | 79 in the round: the critic's 25 (UX-26 to UX-50) and stability's 4 (RUN-12 to RUN-15) came last. 7 High, 30 Medium, 42 Low | 79 placed; none turned down. Two were the planner's rows already (K-51, K-74). Beside them: fourteen more from the builders' records (K-76 to K-89), and the third designs' 7 tickets and 35 stories | 145 seen fixed in round 5, so 148 Done; 59 in Testing; 15 more merged in part | 368 | 0 | 4 | 47 | 114 | 144 (T1 16, T2 85, T3 43) | 59 |
| Wave 4's end and wave 5 merged; two short looks | `21f0ca8`; the looks tested `ac55108` | 4 in the short looks: SEC-18, BB-20, BB-21, BB-22 (Low) | 4 placed; none turned down. Beside them: 19 from the builders' records and the architect's reading of its decisions (K-90 to K-108), the architect's ARCH-27 and ARCH-28, and two questions for the owner (OW-27, OW-28) | 14 seen fixed in the short looks, so 179 Done; 136 in Testing for round 6; 18 more merged in part; 1 decided against (UX-38) | 303 | 0 | 1 | 24 | 80 | 137 (T1 15, T2 84, T3 38) | 61 |

"Still open" rose in round 4 because the round filed 125 tickets, the architect's designs and
the departments' gaps added seventeen feature tickets, and the owner's bar added three epics.

At `21f0ca8` it is 303, where it was 368 at `2cfa9e2` and 343 at round 4's end. The twenty
merges since moved 85 tickets from the open columns to Testing, and two more left them: BB-15
closed with its rest filed as BB-21, and UX-38 was decided against. 136 tickets wait in Testing
for round 6. 27 rows are new, 22 of them open: the short looks' four, nineteen for what the
builders and the architect found, the architect's two tickets, and two questions for the owner.

Without storage and hosting (60 rows that wait for the owner's choices) the count is 243:
what is open of the router itself. Of that, 23 tickets are in the four lanes that run, 15
are merged in part with no lane for the rest, and 45 are questions for the owner.

One High is open at `21f0ca8`: UI-3, which waits for ARCH-6, the recipes (F-7) and the owner's
OW-19.

After five lanes merged, 14 Highs are open: UX-1 to UX-6 (ux), BB-1 with RUN-3 (steady), RUN-1, RUN-2
and BB-H1 (door), UI-2 (flow), S-1 (shield, second pass), and UI-3, which waits for the recipes.
Before those merges: the 22 open Highs: 21 are in the nine running lanes (NET-1, UI-1, S-1, RQ-H4, DOC-1, RQ-H3,
NET-14, DOC-2, DOC-3, UX-1 to UX-6, BB-1, RUN-3, RUN-1, RUN-2, BB-H1, UI-2). One waits for the
recipes (UI-3).

### Tickets by column

| Column | Critical | High | Medium | Low | T1 | T2 | T3 | No level | All |
|---|---|---|---|---|---|---|---|---|---|
| Owner | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 61 | 61 |
| Doing | 0 | 0 | 9 | 26 | 1 | 0 | 2 | 0 | 38 |
| Testing | 0 | 6 | 35 | 81 | 2 | 4 | 8 | 0 | 136 |
| Ready | 0 | 0 | 4 | 25 | 0 | 2 | 2 | 0 | 33 |
| Backlog | 0 | 1 | 11 | 29 | 14 | 82 | 34 | 0 | 171 |
| Done | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 179 | 179 |
| Won't do | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 4 | 4 |
| **Open** (Owner, Backlog, Ready, Doing) | 0 | 1 | 24 | 80 | 15 | 84 | 38 | 61 | 303 |

As counted at `21f0ca8`. Doing holds the four running lanes' tickets and what is merged in part.
At `2cfa9e2` Testing held 59 and Done 165; at `16ff8a0`, 154 and 20.

### Open tickets by where they came from

| From | Critical | High | Medium | Low | T1 | T2 | T3 | No level | All |
|---|---|---|---|---|---|---|---|---|---|
| `F` | 0 | 0 | 0 | 0 | 8 | 44 | 26 | 0 | 78 |
| `K` | 0 | 0 | 1 | 40 | 0 | 2 | 2 | 0 | 45 |
| `OW` | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 26 | 26 |
| `ARCH` | 0 | 0 | 12 | 11 | 0 | 0 | 0 | 0 | 23 |
| `architecture's open rows (O)` | 0 | 0 | 1 | 2 | 0 | 2 | 4 | 11 | 20 |
| `the hosting study's choices (H)` | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 15 | 15 |
| `AD` | 0 | 0 | 0 | 0 | 0 | 12 | 0 | 0 | 12 |
| `UX` | 0 | 0 | 1 | 11 | 0 | 0 | 0 | 0 | 12 |
| `RS` | 0 | 0 | 3 | 6 | 0 | 0 | 0 | 0 | 9 |
| `SR` | 0 | 0 | 0 | 0 | 0 | 9 | 0 | 0 | 9 |
| `the space study's choices (Q)` | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 9 | 9 |
| `RM` | 0 | 0 | 0 | 0 | 0 | 8 | 0 | 0 | 8 |
| `MS` | 0 | 0 | 0 | 0 | 6 | 0 | 0 | 0 | 6 |
| `RC` | 0 | 0 | 0 | 0 | 0 | 6 | 0 | 0 | 6 |
| `NET` | 0 | 0 | 4 | 0 | 0 | 0 | 0 | 0 | 4 |
| `ST` | 0 | 0 | 0 | 0 | 0 | 0 | 4 | 0 | 4 |
| `BB` | 0 | 0 | 0 | 3 | 0 | 0 | 0 | 0 | 3 |
| `RQ` | 0 | 0 | 0 | 3 | 0 | 0 | 0 | 0 | 3 |
| `PC` | 0 | 0 | 0 | 0 | 0 | 1 | 1 | 0 | 2 |
| `RUN` | 0 | 0 | 2 | 0 | 0 | 0 | 0 | 0 | 2 |
| `W` | 0 | 0 | 0 | 1 | 0 | 0 | 1 | 0 | 2 |
| `networking judges (NW)` | 0 | 0 | 0 | 1 | 1 | 0 | 0 | 0 | 2 |
| `P-E, P-L` | 0 | 0 | 0 | 1 | 0 | 0 | 0 | 0 | 1 |
| `UI` | 0 | 1 | 0 | 0 | 0 | 0 | 0 | 0 | 1 |
| `research black box (BB-H1, BB-M1…)` | 0 | 0 | 0 | 1 | 0 | 0 | 0 | 0 | 1 |

### By department

| Round | NET | SEC | BB | RUN | DOC | UI | UX | ARCH | Total filed | Real | Fixed in the round |
|---|---|---|---|---|---|---|---|---|---|---|---|
| Round 4 | 17 | 8 | 12 | 11 | 20 | 20 | 25 | 19 (7 with the second designs) | 132 | 132 placed; none turned down | 102 Done, 99 of them seen fixed in round 5; 1 of the 132 in Testing at `2cfa9e2` |
| Round 5 | 13 | 9 | 7 | 4 | 11 | 10 | 25 | none: the third designs instead | 79 | 79 placed; none turned down | none Done yet: 25 are merged and in Testing |
| The short looks after round 5 | | 1 | 3 | | | | | | 4 | 4 placed; none turned down | SEC-18, BB-20 and BB-22 are merged and in Testing; BB-21 is merged in part |

Where each round's tickets are now, and how severe they were filed. A row whose name ends in `-r5` is that department's round 5 file, and in `-r5b` its short look after it:

| Department | Filed | Critical | High | Medium | Low | Done | Testing | Doing | Ready | Backlog | Won't do |
|---|---|---|---|---|---|---|---|---|---|---|---|
| ARCH | 28 | 0 | 0 | 14 | 14 | 0 | 5 | 6 | 7 | 10 | 0 |
| BB-r5 | 7 | 0 | 1 | 1 | 5 | 3 | 3 | 0 | 0 | 1 | 0 |
| BB-r5b | 3 | 0 | 0 | 0 | 3 | 0 | 2 | 1 | 0 | 0 | 0 |
| BB | 12 | 0 | 1 | 2 | 9 | 11 | 0 | 0 | 1 | 0 | 0 |
| DOC-r5 | 11 | 0 | 2 | 3 | 6 | 0 | 11 | 0 | 0 | 0 | 0 |
| DOC | 20 | 0 | 3 | 7 | 10 | 20 | 0 | 0 | 0 | 0 | 0 |
| NET-r5 | 13 | 0 | 0 | 7 | 6 | 0 | 11 | 0 | 0 | 2 | 0 |
| NET | 17 | 0 | 2 | 10 | 5 | 14 | 1 | 1 | 0 | 1 | 0 |
| RUN-r5 | 4 | 0 | 0 | 2 | 2 | 0 | 4 | 0 | 0 | 0 | 0 |
| RUN | 11 | 0 | 3 | 3 | 5 | 9 | 0 | 2 | 0 | 0 | 0 |
| SEC-r5 | 9 | 0 | 1 | 2 | 6 | 6 | 3 | 0 | 0 | 0 | 0 |
| SEC-r5b | 1 | 0 | 0 | 0 | 1 | 0 | 1 | 0 | 0 | 0 | 0 |
| SEC | 8 | 0 | 0 | 2 | 6 | 8 | 0 | 0 | 0 | 0 | 0 |
| UI-r5 | 10 | 0 | 0 | 5 | 5 | 0 | 10 | 0 | 0 | 0 | 0 |
| UI | 20 | 0 | 3 | 7 | 10 | 15 | 4 | 0 | 0 | 1 | 0 |
| UX-r5 | 25 | 0 | 3 | 10 | 12 | 0 | 12 | 11 | 1 | 0 | 1 |
| UX | 25 | 0 | 6 | 13 | 6 | 25 | 0 | 0 | 0 | 0 | 0 |
| **All** | 224 | 0 | 25 | 88 | 111 | 111 | 67 | 21 | 9 | 15 | 1 |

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
| The joins lane merged | `2fe3ce8` | 2,026 | 8,305,496 (69 %) | not measured again | 29 | 41 | wickd's own times are kept to the microsecond |
| Nine more lanes merged (docs, shield, security, the lifecycle's part 1, ST-1, ARCH-1, steady's part 1, install's second round, roads) | `2cfa9e2`: **the lead fills this row from its gate** | the lanes' own gates: docs 2,032; shield 2,030; ARCH-1 2,040; lifecycle 2,043; security 2,045; ST-1 2,048; roads 2,071; steady 2,085, with most of the others merged in | the lanes' own: docs 8,307,288; shield 8,313,960; ARCH-1 8,316,472; ST-1 8,317,768; security 8,321,280; lifecycle 8,324,128; roads 8,344,656; steady 8,356,664 (70 %), with most of the others merged in | on the recorded board a full refresh keeps 137,761 bytes of the machine's answers where it kept 619,910, and runs 83 programs where it ran 192 (ARCH-17). RUN on `16ff8a0`, on the Mac: 15.1 MB after 632 pages where round 4 saw 21.3; 384 MB under 256 clients that never read (RUN-12) | 29 | 41 | three parameters more: `connections_kept_free`, `answers_kept_most_kib`, `survey_kept_minutes` |
| Wave 4's end and wave 5 merged | `21f0ca8`: **the lead fills this row from its gate** | the structure lane's own gate, some merges before the head: 2,211, and a one-minute soak | the same gate: 8,555,008 (71 %) | the ledger: 61.2 MiB at today's caps, table by table (MS-7); a full refresh keeps 137,761 bytes of answers (ARCH-17). Not measured on the board | 29 | 41 | five parameters more since round 5: `connections_kept_free`, `answers_kept_most_kib`, `survey_kept_minutes`, `answer_send_crowded_seconds`, `answers_held_most_mib` |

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
a `std::process::Command` in a server file is never measured (SEC-16). Number 6 left its
limit: ARCH-1's two pairs took the lines written twice from 500 to 400, and the roads lane
mended the third pair and most of the fourth. The registry's own test of the layers reads no code below a file's first
`#[cfg(test)]` (K-84).

At `50110b2`, by the structure builder's print (the bits lane has since brought one function under its listed length): 10 functions over 100 lines (the longest 205),
3 files over 1,500 (the largest 2,000), 7 nestings over six levels, a circle of 5 server
modules where there were 26 and none in core or the router package, 356 lines written twice,
8 ways out of the trait's order, 28 lines across a layer, and 1 file that still runs a command
outside a plan (`boot.rs`, ARCH-3's fifth place). The list of known exceptions holds 51 rows
where it held 71. Rule 9 counts every way a program is started now (SEC-16), and the layers'
test reads a file to its end (K-84).

### Features ([features.md](features.md))

| Round | Commit | Built | Partly | Missing | Not planned | Out of reach | All | Built or partly, of what is not decided against |
|---|---|---|---|---|---|---|---|---|
| Baseline | `2ee50c7` | 166 | 33 | 77 | 43 | 2 | 321 | 66 % (partly counts half; 182.5 of 276) |
| Round 4 | `8437f28` | 155 | 49 | 90 | 41 | 2 | 337 | 61 % (179.5 of 294) |
| Sixteen lanes merged; storage and hosting in scope | `16ff8a0` | 180 | 31 | 103 | 36 | 2 | 352 | 62 % (195.5 of 314) |
| Round 5 whole; the hosting record's rows | `2cfa9e2` | 181 | 31 | 104 | 36 | 2 | 354 | 62 % (196.5 of 316) |
| Wave 5 merged | `21f0ca8` | 185 | 30 | 101 | 36 | 2 | 354 | 63 % (200 of 316) |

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
Testing" in the catalogue until round 5 has looked. All seven departments have: the rows
they saw working read "seen in round 5" now. Two states changed since `16ff8a0`. Trying wick
on a laptop (14.25) went back from built to partly, because a door, ad block, a backup and
the guest network still cannot be finished there (UI-21). An agent within limits (14.11) went
from partly to built, in Testing, when turning a list off came to wait for the owner (SEC-10).
Taking wick off a machine again (12.29) is built, in Testing, since install's second round.

**The owner widened the scope** on 2026-12-01 (decision A164): storage and hosting are in.
Five rows that read "not planned" are planned now and read "missing" (13.1, 13.2, 13.8, 13.10,
7.33), and fourteen rows were added to section 13 for what a user expects there. With one
more row for taking wick off a machine (12.29), the catalogue grew by fifteen. Without those
rows and the five opened again the share would be 66 % (195.5 of 295); with them it is 62 %:
more was built, and more is wanted. The architect's third designs added two rows more (a
backup server that a hijacked computer cannot empty, 13.27; the add-on catalogue, 13.28), and
every row of storage and hosting names its stories now.

Wave 5 changed six rows, by the builders' tests: a channel chosen at start (4.9), a web check
over HTTPS (11.31) and trying wick on a laptop (14.25) are built, in Testing; settings from
OpenWrt (12.9) have a reader and no page, and the state view (11.53) a page and no API, so
both rows are partly; a device row's two actions (11.15) are built, in Testing, since the
pages lane's step A. Of the 60 features nearly everyone expects,
48 are built, 4 partly and 6 missing.

| Named area | built | partly | missing | not planned | out of reach | All |
|---|---|---|---|---|---|---|
| Sub networks | 12 | 8 | 7 | 1 | 0 | 28 |
| Tailscale | 7 | 3 | 11 | 1 | 0 | 22 |
| Ad block | 16 | 0 | 4 | 1 | 0 | 21 |
| Relays (every kind) | 5 | 1 | 11 | 6 | 0 | 23 |
| Monitoring and observability | 26 | 3 | 15 | 2 | 0 | 46 |
