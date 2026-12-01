# The board

Every known piece of open work on wick-router, in one place. First filled by the planner on
2026-12-01 at `dev/firmware` `2ee50c7`; brought up to date at `8437f28`, after all eight
departments of round 4 filed and scored, the architect's designs were merged and the owner set
the bar. Kept by the lead from then on. What users expect, and where each feature stands, is in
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
| `OW-` | a question for the owner that had no id | planner |
| `K-` | known from a member's or a department's record, with no id of its own | planner. K-29 is O31 and O32 now; K-32 is DOC-21 |
| `F-` | a feature users expect: [features.md](features.md) | planner; F-67 to F-82 came with the architect's designs and the departments' gaps; F-83 to F-85 are the owner's three epics; F-86 is the first-start path |

The architect's stories (N1…, T1…, R1…, M0…) are named in the last cell of the ticket that
carries each. Its proposed decisions P-1 to P-20 are in "Lanes and order".

---

## Owner

Each is a question with its choices. Nothing that waits on one moves until the owner answers.

### Asked now

| id | Question | Choices | What waits on it | Source |
|---|---|---|---|---|
| OW-1 | May the files for the side-by-side with DD-WRT be downloaded? Two DD-WRT x86-64 images (full 521 MB, public 374 MB), the Ubuntu cloud image (621 MB), the Rust target `x86_64-unknown-linux-musl`, packages inside the guest. The full image needs a registered System Key | (a) all, and register the full image; (b) the public image only (no Wi-Fi tests); (c) not now | PC-5 | [comparison](../comparison/dd-wrt.md) 6.3 |
| OW-2 | May the files for the drop-in be downloaded? Rust targets (x86_64, ARMv7); OpenWrt's ImageBuilder for x86-64 (41.5 MB) with a ready image (12 MB); for the R7800 (206 MB) with DD-WRT's way back (30 MB); for the DL-WRX36 (99 MB, 62 MB); the release's source files if an image is ever shipped | (a) step 1 only, x86-64 in a virtual machine; (b) steps 1 and 2, the R7800 too; (c) not now | F-59 | [drop-in](../dropin/dd-wrt.md) 11 |
| O29 | What is the base under a flashed wick image? | (a) OpenWrt's base, wick owning the networking (the drop-in member's advice); (b) OpenWrt's base, wick driving its netifd and UCI; (c) Buildroot; (d) no image: stay a service on Debian-family systems | F-59, F-60, F-2 | architecture O29; drop-in 5 |
| O30 | Does a Raspberry Pi 4 matter (and the 400, CM4, 3B+, Zero 2 W)? Its processor lacks the instructions wickd's TLS needs, so wickd refuses HTTPS there | (a) for now: loopback and Tailscale only, TLS off, said on the Admin access page (the board member's advice); (b) then a second build with `ring` (C code), measured on a Pi 4 first; (c) the pure-Rust `rustls-rustcrypto` (its README says not for production); (d) Pi 5 and CM5 only | F-57 | architecture O30; [raspberry-pi](../boards/raspberry-pi.md) 6; DOC-2 |
| OW-4 | May cargo-deny and cargo-audit be installed on the gate machine? Until then every gate says "supply chain: NOT CHECKED" | (a) install both at pinned versions; (b) leave them out | the gate's step 5; RS-10 | every member's record |
| O19 | May wick act by itself when the network fails: take a dead uplink out, restart an uplink? | (a) yes, by a standing approval bound to the plan's shape, a few times an hour at most; (b) failover only, never a restart; (c) no: it tells, the owner applies (today) | features 1.16, 11.36; ARCH-12 goes before it | architecture O19 |
| O23 | An uplink that gives one IPv6 address and no block: share the home's local addresses out (NAT66)? | (a) keep refusing (today); (b) a switch in the gatekeeper that lifts the boundary for a table of its own | F-43 | architecture O23 |
| OW-5 | Who is the second private contact in SECURITY.md, and do the times hold (an answer in 7 days, a fix in 30)? | give an address or a key; or "private advisories only" | the first public release | SECURITY.md (three `TODO(owner)` notes) |
| OW-6 | A private folder path is still in the history of commit `8b0eb04` and before. Rewrite the history? | (a) rewrite before the first public push (every branch and worktree is made again); (b) leave it: a path, no secret | the first public push | [round2-docs](../judging/round2-docs.md); DOC-20 fixed the files, not the history |
| OW-7 | May wick's five service units be enabled on the board (first guard, helper, the two boot stages, wickd)? | (a) yes, the owner present: `nft -c -f` of both guard files first, observe mode first; (b) not yet: keep running it by hand, read-only | O14, O22, O31 | [round2-board](../judging/round2-board.md) "Not tried"; architecture O22 |
| OW-8 | May the board be cleaned before that run, and of what? The repository knows only what was recorded: three container bridges, two unused hotspot profiles, throwaway folders of the read-only runs | (a) leave everything; (b) only what wick's own runs left; (c) the unused profiles and container networks too | O14 | the lead's brief; [parity](../parity.md) part 0 |
| OW-9 | Keep the Wi-Fi at 80 MHz? | (a) keep channel 149 at 80 MHz (the channel planner's pick for speed and balance); (b) build 160 MHz for the hostapd way (radar channels: a 60 s wait at each start, a forced move when radar is heard); (c) move to 157 at 20 MHz (its pick for stability) | W-2 | swarm-wifi 1 and W-2 |
| OW-10 | What does "relay" mean in "a sub network, tailscale, ad block, relay"? | (a) the Wi-Fi relay: join another Wi-Fi and serve your own, as the board does today (the architect's reading); (b) the Tailscale kinds: offering a home network, a way out, a helper (the planner's reading); (c) the address relay (DHCP); (d) the finder: printers and TV across networks; (e) all of them | nothing waits: every kind has a place in the design. The answer sets the order inside the relay lane | [features](features.md) 9; swarm-architect 3.1 |

### The space study

| id | Question | Choices | What waits on it | Source |
|---|---|---|---|---|
| OW-22 | How much storage and memory may the router use, and for what? A researcher is measuring it now; the lead files the study as `docs/research/space.md`, and the owner chooses the budgets from it | the study comes first; then (a) the budgets it proposes, or (b) the owner's own numbers | the study itself waits on nothing. F-84 (the two memory scenarios), and the sizes the journal (RUN-1), the histories (F-47) and the block lists (S-1, UI-1) may grow to, wait on the owner's budgets | the owner's bar: "How much of a space is really required by the router and for what purposes will also be studied and inputs taken from me to curate" |

### From the architect's designs

What only the owner can decide (swarm-architect, section 8). The architect's advice is choice
(a), except for OW-20, where it gives none.

| id | Question | Choices | What waits on it | Source |
|---|---|---|---|---|
| OW-15 | Does Tailscale become a job of its own, and is it called the "Anywhere network"? | (a) a job of its own, with that name; (b) a job of its own, with a name the owner picks; (c) it stays a way of the tunnel | ARCH-5, then F-25, F-26, F-27, F-28, F-29, F-72, F-73, F-74 | P-8 |
| OW-16 | May wick ever turn Tailscale off? | (a) yes: only by the owner's own plan, from a session that does not come in through it, undone by itself without Keep; never a logout; (b) never: by hand, as today | F-25 (its Connected switch), F-73 | P-9 |
| O25 | Does each network get a name and address server of its own? | (a) yes: every routed network gets its own dnsmasq, with one folder per network; (b) no: NetworkManager's one folder stays, so guests can look up home names and IPv6 runs on one network only | F-68, then F-69, F-70, F-71, F-38, NW3-01, F-9 | P-6; architecture O25 |
| OW-17 | May each device's history be kept? An earlier decision (A99) said never | (a) only when the owner turns it on: the owner alone sees it, for a set number of months, never through the numbers door or an agent; (b) never | F-47 | P-18 |
| OW-18 | May the router send news by itself? | (a) yes: to the one place the owner armed, a few messages an hour at most, naming no device; arming a place is a high-impact plan; (b) no: news stays on the pages | F-46, then F-45 and F-74's message | P-17 |
| OW-19 | A task that takes several jobs: one Keep for each, or one for all? | (a) a recipe: a few answers fill each job's form, and each job checks, plans, applies and keeps on its own, in the recipe's order; (b) one plan across jobs with one Keep, which changes "one change at a time" (A55) | F-7, F-27, UI-3 | P-7 |
| OW-20 | Access point mode: may the uplink be bridged into the home network? | (a) no: the rule stays (today); (b) yes, as a recipe over five jobs, with what the gatekeeper guards changed | F-4 | swarm-architect 3.1, 8 |
| OW-21 | Will the owner make the recordings the designs need, at the board? (Two shared networks at once; hostapd with more names; the whole Tailscale status; avahi's file; a Wi-Fi list after a scan.) | (a) yes: each is cleaned by the script before it enters the repository; (b) later: the lanes build against made-up boards and say so | F-29, F-6, F-68, F-37, F-1 work from made-up boards until then | swarm-architect 1.5, 2.6, 3.4, 4.6 |

### Added by the planner

| id | Question | Choices | What waits on it | Source |
|---|---|---|---|---|
| OW-11 | Who makes and keeps the key that signs wick's releases? wick's own update is refused until one is pinned | (a) make an Ed25519 key now, keep it off the machines, pin its public half; (b) at the first release | F-58 | parity, software Status; standard M-05, M-06 |
| OW-12 | An OpenVPN client, for people who come from DD-WRT with a VPN provider? | (a) a client-only way; (b) stay with WireGuard and Tailscale | F-66 | drop-in 8.2 #56 |
| OW-13 | Which earlier "not planned" decisions do the words "every possible feature" open again? The architect's designs open three (the finder, the address relay, the numbers door, with SNMP last). Still closed: a USB drive shared at home; lights and the reset button; upgrade by image; Wi-Fi bridge links and mesh | open or keep closed, one by one | F-63, F-60, F-59, F-40, F-41 | features † rows |
| OW-14 | A log of who asked for which name is personal data about everyone at home. Build it? | (a) never: counts only (today); (b) off by default, kept for hours, the owner only, never to an agent without consent | F-33 | name-lookup page; standard K-02 |

### Later (nothing waits on these today)

| id | Question | Source |
|---|---|---|
| O3 | The project's name, before the first public release | architecture O3 |
| O9 | Which second proof at login (feature 14.6) | architecture O9 (rest) |
| O24 | Must wick's own settings survive a taken-over wickd? Then `/etc/wick` becomes root's and every write goes through the helper | architecture O24 |
| O14, O22, O31 | The first apply-mode run on the board, with the list of board-only checks and the memory of a crowd of clients. The owner is present | architecture O14, O22, O31 |

---

## Doing

Nine lanes run now. Each row's lane cell names the lane; the branch and the files are in
"Lanes and order".

| id | Title | Severity or tier | Size | Lane | Waits for | Source |
|---|---|---|---|---|---|---|
| S-1 | Block lists by reference: no list text in wickd's memory, a look or a plan | High | L | shield, second pass (`cli.rs` granted) |  | swarm-shield 5 and 6; RQ-H4 |
| SEC-1 | An agent that may apply can sinkhole any name for every device, or remove the whole blocklist, with no approval | Medium | S | shield (in part, merged `1c28700`) | the rest: turning a list off is still rated low; needs a field kind in core that is drawn with the basic fields and rated advanced | SEC |
| UI-10 | Ad block says "Kept" while nothing is blocked; a second Apply is needed | Medium | S | shield (in part, merged `1c28700`), then flow | the rest: the Keep page's own sentence, in the server's `finish_keep` | UI |
| F-31 | Ad block: add a list by its address | T2 | M | shield, second pass | S-1 | features 8.3 |
| RQ-M3 | Keep and undo hold by convention, not by types | Medium | M | lifecycle (in part, merged `daa6919`) | the rest: the keeper holding a change by type (core; the builder's P-1); `boot.rs:225` and `health.rs:103` still change the machine outside a plan (its P-2) | research-quality; ARCH-3 is the deepening that closes it |
| RQ-M5 | Program flow decided by matching English sentences | Medium | M | lifecycle, flow and steady (merged `daa6919`, `cb51a6b`, `61805ed`) | the last place: `boot.rs` `apply_kept` returns sentences, not typed results | research-quality. Its half here is the typed last undo. The pages that read it wait for this lane's merge, then go to the flow lane. One more place is in `main.rs`, the steady lane's file |
| UI-16 | Door forwarding: a bad address marks all four cells, calls the row a "Line", and protocol is free text | Low | S | pages | `core/src/job.rs` must say which column of a list line failed, and `html.rs` mark only that cell; the firewall builder left it for the lane that holds those files | UI |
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
| UI-14 | One word for two things and two words for one: Shield and Shields, Safety rules and Hardening presets | Low | S | ux | the shield and firewall lanes' merges (their pages hold the words) | UI |
| UI-15 | The "Layout and theme" sheet does not close with Escape | Low | S | ux |  | UI; same root as UX-14 |
| UI-20 | "How a change happens" is 27 px wider than a 390 px phone | Low | S | ux |  | UI |
| BB-7 | A chunked body that declares more than the limit waits 5 s for 408 instead of 413 at once | Low | S | steady (not done) | the chunk size is read inside actix; the builder proposes refusing chunked request bodies with 411: the architect's or the owner's call | BB |
| RUN-7 | The Status page is answered one at a time: about 190 a second whatever the clients | Low | S | rest |  | RUN; its handler and cards are in `pages.rs` and `monitor.rs` |
| RUN-4 | Idle memory after every page in three layouts is 21.3 MB (budget 20 MB; the README says 14.9 MB) | Medium | M | steady (its layer's part merged `61805ed`) | the board: 14.4 to 14.7 MB after every page on the Mac now (20.1 to 20.4 before); musl decides | RUN; O31; the space study (OW-22) |
| RUN-5 | Soak memory 37.0 MB against the builder's 25.8 MB | Medium | S | steady (its layer's part merged `61805ed`) | the board: 1.4 MB in use after a 3-minute soak on the Mac (5.3 before); musl decides | RUN; O31 |
| BB-L3 | The agent's schema promises more than is checked | Low | M | door (in part, merged `c6490d8`) | the rest: `outputSchema` for the agents' tools needs its own design | research-blackbox L3 |
| BB-L4 | Errors come in five shapes | Low | M | rest |  | research-blackbox L4; seen again by BB at `7db7acf`; its wrong-page-address item is in `pages.rs`, the flow lane's file |
| BB-L7 | Some refusals give a misleading reason | Low | S | door (two of four parts merged `c6490d8`), then rest | the other two refusals' words are in `pages.rs` and `main.rs` | research-blackbox L7; its plan sentence is UI-19 |
| K-27 | A full DD-WRT settings file can pass the 64 KiB request limit (a 200 KB file got 413) | Low | S | door (the guard's part merged `c6490d8`), then rest | the import route's own limit: `PayloadConfig::new(guard::IMPORT_MOST)` on `/import/dd-wrt` | swarm-dropin needs; BB "Could not test" |

Also running, with no ticket here: the **architect**, writing its second set of designs
(`docs/judging/swarm-architect-2.md`), which F-83, F-84 and F-85 wait for.

## Testing

Merged on `dev/firmware`. RUN measured the web lane's work: the page that waited 154 ms behind
another now answers in half a millisecond, and 6.6 million answers came back with none broken.
The three stay here until the lead moves them: RUN-2 is the busy case that RQ-H2's fix does
not cover.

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
| RUN-1 | The journal grows without end while plans are made: 6.67 MB against a 1 MB limit after 20 minutes | High | M | door (door, merged `c6490d8`) | round 5's re-check | RUN; the same family as BB-M5 and RQ-L4 |
| BB-M5 | A look-only agent can fill the journal so wrong passwords are no longer written | Medium | M | door (door, merged `c6490d8`) | round 5's re-check | research-blackbox M5; same root as RQ-L4; the same family as RUN-1 |
| RQ-L4 | With the journal full, proposal lines are still written past its limit | Low | S | door (door, merged `c6490d8`) | round 5's re-check | research-quality; same root as BB-M5; the same family as RUN-1 |
| RUN-2 | Any new journal line makes the next System page re-check the whole chain; the soak slows minute by minute | High | M | door (door, merged `c6490d8`) | round 5's re-check | RUN; it touches decision A159 (the kept check); the busy case of BB-H1's System page part; the check is in `pages.rs`, the flow lane's file |
| BB-H1 | One agent call takes 20 MB that never comes back (the password hash is run for every token call) | High | M | door (door, merged `c6490d8`) | round 5's re-check | research-blackbox H1; swarm-web 5; F-51 waits for it |
| BB-2 | The global login bucket lets a stranger on the home network keep the owner from logging in | Medium | M | door (door, merged `c6490d8`) | round 5's re-check | BB |
| BB-3 | "Check now" has no spacing: 200 presses ran 186 full auto checks in one second | Medium | S | door (door, merged `c6490d8`) | round 5's re-check | BB; same root as SEC-8: one fix in `auto_check.rs` |
| SEC-8 | MCP `check` runs the auto check up to 60 times a minute, past the monitor's own spacing | Low | S | door (door, merged `c6490d8`) | round 5's re-check | SEC; same root as BB-3 |
| K-1 | An agent that may only look gets the device list and each device's usage with no consent step | Medium | M | door (door, merged `c6490d8`) | round 5's re-check | parity, usage Status (standard D-10) |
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
| RUN-6 | wickd's own answer times miss the wait before a request is read | Medium | S | steady (steady, merged `61805ed`) | round 5's re-check | RUN |
| BB-4 | HEAD answers 405 on every page, static file and API path | Low | S | steady (steady, merged `61805ed`) | round 5's re-check | BB; the lead's own finding; RUN saw it too |
| BB-5 | A long address is answered 431 "too many header lines" instead of 414 | Low | S | steady (steady, merged `61805ed`) | round 5's re-check | BB |
| BB-6 | A GET with an `Upgrade` header waits 5 s and is answered 408 | Low | S | steady (steady, merged `61805ed`) | round 5's re-check | BB |
| RUN-8 | `gzip;q=0.0` still gets gzip; `GZIP` and weak ETags are not recognised | Low | S | steady (steady, merged `61805ed`) | round 5's re-check | RUN |
| RUN-9 | A gzip answer hashes the whole stylesheet on every request: half the plain throughput | Low | S | steady (steady, merged `61805ed`) | round 5's re-check | RUN |
| RUN-10 | The load maker reads answer heads a byte at a time, so its tables measure the client | Low | S | steady (steady, merged `61805ed`) | round 5's re-check | RUN |
| RUN-11 | A `<file>.wick-new` left by an interrupted write stays in the settings folder forever | Low | S | steady (steady, merged `61805ed`) | round 5's re-check | RUN; the write itself is in `no_links.rs` |

The same merge closed parts of three tickets that stay open for the rest: BB-H1 (the System
page checking the whole journal on every view), BB-L4 (an agent's 429 as plain text) and BB-L10
(a 10 MB Content-Length waiting 7 s). The black-box department saw the last two fixed at
`7db7acf`. Of the first, RUN found the quiet case fixed and filed the busy one as RUN-2.

Every lane merged since round 3 judged `1f297f8` is what round 4's departments checked:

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
ticket starts when it merges.

| id | Title | Severity or tier | Size | Lane | Waits for | Source |
|---|---|---|---|---|---|---|
| K-35 | Plain HTTP on the TLS port gets a TLS alert, not a pointer to https | Low | S | door, second round | the door lane | round-3 black box; seen again by BB |
| K-38 | A bug inside the auto check would leave it marked as running for good: nothing gives the turn back | Low | S | door, second round | the door lane | SEC "Could not test" (`auto_check.rs`); not shown from outside |
| PC-1 | Every program wick starts is waited on for 10 ms too long | Medium | S | machine |  | swarm-compare PC-1; comparison 5.1 |
| NET-5 | Name lookup accepts the router's own home address as its upstream server | Medium | S | machine |  | NET |
| SEC-3 | An agent can leave SSH keys waiting in Admin access with a zero-step, low-impact plan | Low | S | machine |  | SEC; the security side of BB-M1 |
| UI-4 | On the laptop showcase the gatekeeper, port forwarding and backup tasks cannot be finished | Medium | M | machine |  | UI. Its backup third is one line in `jobs/backup/`, the flow lane's file; same root there as LN-6's backup half |
| RQ-L1 | Every machine read copies its output twice | Low | S | machine |  | research-quality |
| LN-5 | The lab says SSH's server is "not installed" while it listens | Low | S | machine |  | swarm-learn needs 5 |
| LN-6 | The lab cannot plan shaping or try a backup | Low | S | machine |  | swarm-learn needs 6; its backup half is UI-4's backup third |
| LN-2 | Changing only the home network's size warns that the router moves | Low | S | machine |  | swarm-learn needs 2 |
| LN-4 | Name lookup shows "off" right above "On (on by default)" | Low | S | machine |  | swarm-learn needs 4 |
| F-18 | Other name records (CNAME, MX, SRV, TXT) | T3 | S | machine | the shield lane (one added line in its checker) | features 5.15 |
| F-55 | Install wick in one step (`wickd install`) | T1 | M | install | the docs lane (the README is its file) | features 12.12; drop-in 2. It must heed DOC-2: the first guard cuts off SSH on a machine with no home bridge. Its one line in `main.rs` is the steady lane's |
| NET-3 | The monitor cannot see packet loss: a lossy, slow link reports neither a slowdown nor an outage | Medium | M | health | the ux lane, for the timeline's new kind | NET |
| NET-4 | An HTTP health check counts a captive portal's redirect (3xx) as up | Medium | S | health |  | NET |
| UI-17 | A device row has no "skip ad block" or "open a door"; people type hardware addresses by hand | Low | S | health |  | UI; same root as F-82 |
| F-82 | From a device's row: let it skip the ad block, or open a door to it | T2 | S | health |  | features 11.15; same root as UI-17 |
| O20 | Buttons that do a thing once: run now, renew, restart | T2 | M | pages | the ux and lifecycle lanes | architecture O20; features 1.15, 14.22 |
| BB-M2 | A hidden 16 KiB cap per value makes the stated limits unreachable | Medium | S | pages |  | research-blackbox M2; seen again at `2ee50c7` |
| BB-L1 | Invisible characters are echoed two ways | Low | S | pages | the ux lane | research-blackbox L1; seen again by BB at `7db7acf` |
| BB-L6 | Units glued on: "from 1 to 32765 priority" | Low | S | pages |  | research-blackbox L6; seen again at `2ee50c7` |
| BB-L8 | On list forms the text box silently beats the rows | Low | S | pages | the ux lane | research-blackbox L8 |
| K-11 | A plan's change list does not say why a line shows "(hidden)" | Low | S | pages | the ux lane | swarm-learn needs 7; NET saw it hide which Wi-Fi lines go |
| K-12 | Tabs › Security › Firewall opens the whole Gatekeeper page, not its settings | Low | S | pages |  | swarm-look needs |
| K-13 | A skin cannot ask for an On and Off pair instead of a checkbox | Low | M | pages | the ux lane | swarm-look needs |
| K-20 | A tunnel's new-end page ignores the chosen theme | Low | S | pages |  | swarm-ux open |
| K-23 | A plan's changes are found by their column names; they need a kind of their own | Low | M | pages | the ux lane | swarm-ux needs; same root as ARCH-8 |
| K-25 | Four simple pages link the stylesheet without its version | Low | S | pages | the ux lane | swarm-web needs |
| K-37 | The rest of BB-L10: an empty name shown as a change; unknown layout values ignored without a word; one problem said once per line | Low | S | pages |  | research-blackbox L10, its rest; the layout part is in `pages.rs`, the flow lane's file |
| ARCH-8 | The view tree carries words where the renderer needs types | Low | M | pages | the ux lane | ARCH; same root as K-23; the family of RQ-M5 |
| ARCH-10 | `html.rs` is five modules in one file, two of them deep and hidden | Low | S | pages | the ux lane | ARCH |
| K-14 | The dark-bar skin's grey notes are below AA contrast (3.75 to 3.95 to 1) | Low | S | ux, second round | the ux lane | swarm-ux needs; the same file as UI-7 |
| K-15 | A wide table on a phone gives no sign that it scrolls | Low | S | ux, second round | the ux lane | swarm-ux open 11; the critic measured it again |
| K-16 | Column names scroll out of sight on long tables | Low | M | ux, second round | the ux lane | swarm-ux round 1 open |
| K-17 | The live graphs page has no top bar and no time axis; the import's form is drawn the same way | Low | M | ux, second round | the ux lane | swarm-ux open 12; UI "known"; UX-24 holds the rest |
| K-18 | The phone's tab bar: one name takes three lines | Low | S | ux, second round | the ux lane | swarm-ux open 20; UX-15 holds the rest |
| K-19 | The concepts page leaves holes beside a short panel | Low | S | ux, second round | the ux lane | swarm-ux open |
| K-24 | The board page's radio table wraps into tall rows on a phone | Low | S | ux, second round | the ux lane | swarm-board needs |
| K-36 | Column heads that say the thing twice ("expert term / term", "driver / driver") | Low | S | ux, second round | the ux lane | the critic's round 1, note 16; still so |
| K-39 | No test keeps the numbers in the documents, or the course's lab steps, true | Medium | M | docs, second round | the docs lane | DOC, round 4 "not covered"; same root as P-L2; DOC-3, DOC-6 and DOC-7 are what it would have caught |
| K-40 | No soak and no never-reading-client test in the gate | Medium | M | steady, second round | BB-1 with RUN-3 (their test is its seed) | RUN, round 4 "not covered" |
| F-20 | A public name: more providers, a custom address, an IPv6 record | T2 | M | links |  | features 5.18; drop-in 8.2 #81 |
| K-4 | A service name the admin pages answer to is not refused | Low | S | links |  | parity, hosting Status |
| F-35 | A switch for security fixes that install by themselves | T1 | S | links |  | features 8.23 |

## Backlog

| id | Title | Severity or tier | Size | Lane | Waits for | Source |
|---|---|---|---|---|---|---|
| ARCH-1 | The inside networks are one idea spread over ten jobs and one program file | Medium | M | first of three | the shield, firewall and machine lanes (it sweeps their jobs) | ARCH; the architect's N1; P-1, P-2 |
| ARCH-4 | The board in a test has no module: one helper copied 33 times, 46 hand-made boards | Medium | L | second of three | ARCH-1; every wave 1 lane (it sweeps every way's tests) | ARCH |
| ARCH-2 | The monitor is eight files in three crates, put in order by the server's tick | Medium | M | third of three | ARCH-4; the health and door lanes (it moves their files) | ARCH; the architect's M0; P-15 |
| ARCH-3 | A change in flight is three modules the lifecycle keeps in step by hand | Medium | M | lifecycle, second round | the lifecycle lane | ARCH; same root as RQ-M3; it goes before F-46 and F-79 |
| ARCH-12 | The timetable's approvals live inside the lifecycle | Low | S | lifecycle, second round | the lifecycle lane | ARCH; one home for the next standing approval, so before O19's work |
| W-3 | Keep the last scan answer a few minutes, so neighbours do not vanish after 30 s | Low | S | lifecycle, second round | the lifecycle lane | swarm-wifi W-3 |
| W-4 | A timetable note that reads as news, not as a failure | Low | S | lifecycle, second round | the lifecycle lane | swarm-wifi W-4 |
| ARCH-9 | Every part of wickd with its own memory adds a lock to `Wick` and lines to `main.rs` | Low | M | steady, second round | the steady lane; before F-51 adds another part | ARCH |
| UI-18 | Moving the address pool to its own dnsmasq starts with an empty range, then refuses it | Low | S | networks | ARCH-1 | UI |
| F-67 | Two more kinds of network: things (home reaches it) and local (no internet) | T2 | M | networks | the firewall lane | features 3.18, 3.28; the architect's N2; P-3, P-4 |
| F-6 | More Wi-Fi names, each in its own network | T2 | M | networks | ARCH-1; the wifi lane | features 3.6, 4.18; the architect's N3; P-5 |
| F-3 | A plain cable port into a network; a card for each network | T2 | M | networks | ARCH-1 | features 2.3, 3.8; the architect's N4 |
| F-8 | A speed limit for a whole network | T2 | S | networks | ARCH-1 | features 3.14; the architect's N10 |
| ARCH-6 | Four ways to fill another job's form, each with its own types | Medium | M | networks | the flow lane (its files) | ARCH; it goes before F-7 |
| F-7 | Recipes: add a network in one go, and a guided path for a task that takes several plans | T2 | L | networks | F-67, F-6, F-3, ARCH-6, OW-19 | features 3.10; the architect's N5; P-7 |
| UI-3 | Opening one port takes six plans on the out-of-box router; a guest network four pages; no guided path | High | M | networks | F-7 | UI; same root as F-7 (the recipes) and NW3-01 (why a door takes six plans) |
| F-68 | A pool of its own on every network: its range and lease | T2 | M | networks | ARCH-1, O25 | features 3.3; the architect's N6; P-6 |
| F-69 | Other networks out of shared mode (routed), so home can reach them | T2 | M | networks | F-68 | features 3.5; the architect's N7 |
| F-70 | Name lookup's own way: home names kept from guests, and names on a routed network | T2 | M | networks | F-68 | features 3.13; the architect's N8; architecture O25 |
| F-71 | IPv6 on every routed network | T2 | M | networks | F-68 | features 3.17; the architect's N9 |
| NW3-01 | The way out of NetworkManager's shared mode has never run end to end | T1 | M | networks | F-70, F-71; then the board (O14) | parity 3.3 "After round 3"; features 2.11, 6.4 to 6.8, 6.12, 7.1; seen again by NET |
| F-9 | Blocking and rules for one network or one group of devices | T2 | M | networks | F-70, S-1 | features 3.19, 3.20, 8.7 |
| F-4 | A plain access point mode: no sharing, no pool | T2 | M | networks | OW-20 | features 2.8, 5.6 |
| F-17 | DNS over HTTPS | T2 | M | networks | F-70 (the same job) | features 5.10 |
| F-19 | A resolver of the router's own (Unbound) | T3 | M | networks | F-70 | features 5.17 |
| NET-6 | The WireGuard way accepts a listen port that is already in use (Tailscale's 41641, DNS 53) | Medium | S | anywhere network | the three that go first | NET; first in the lane: a bug in a file the move does not touch |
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
| O32 | A wickd that hangs is not started again (only one that crashes) | Medium | S | monitor | the shield and install lanes (a file each); then a check on the board | architecture O32; features 11.51; the architect's M2; P-20; swarm-web 7 |
| O7 | wick's journal lines also go to the system log, so a log server carries them off the router | T3 | S | monitor | the door and steady lanes (a file each) | architecture O7 (rest); features 11.52; the architect's M7; P-19 |
| F-51 | The numbers door: a page of numbers for monitoring tools; which jobs are read on a timer | T3 | M | monitor | ARCH-2, BB-H1 | features 11.23, 11.27, 11.46; the architect's M1; P-15 |
| F-78 | Limits: a number may have a line it should not pass | T2 | M | monitor | ARCH-2 | features 11.37; the architect's M3; P-16 |
| F-46 | News told: a message when something is wrong, to a place the owner armed | T1 | L | monitor | ARCH-2, F-78, ARCH-3, OW-18 | features 11.35, 8.25; the architect's M4; P-17 |
| F-79 | Step times: how long each step of a change took | T3 | S | monitor | ARCH-3 (the same files) | features 11.28; the architect's M5 |
| F-47 | Each device's history by day and month | T2 | M | monitor | OW-17 | features 11.24; the architect's M6; P-18; architecture O4 |
| F-80 | The old-tools door (SNMP), as a job of its own | T3 | L | monitor | every other monitor ticket: it is last | features 11.47; the architect's M8 |
| NET-17 | No latency-under-load or jitter measurement to go with the shaper | Medium | M | monitor | ARCH-2 | NET; same root as F-81 |
| F-81 | Delay while the line is busy, and jitter | T3 | M | monitor | ARCH-2 | features 10.13; same root as NET-17 |
| F-45 | A monthly allowance, with a warning | T2 | M | monitor | F-78, F-46 | features 10.11 |
| F-48 | Device history: joined, left, first seen | T2 | M | monitor | ARCH-2; not in the design yet | features 11.25 |
| F-50 | Numbers not read yet: free space, the queue's drops and delay, running programs | T2 | M | monitor | ARCH-2 | features 10.12, 11.12, 11.13 |
| F-52 | Pages that change while you watch | T2 | L | monitor | ARCH-2; not in the design yet | features 11.14; the old plan's wave C "live" |
| F-5 | A picture of what hangs where (network map) | T2 | M | monitor | not in the design yet | features 2.10; architecture O13 |
| F-33 | Ad block: who asked for what, counts per device, charts over days | T2 | L | monitor | OW-14 | features 5.16, 8.11, 8.12 |
| F-49 | What a device talks to | T3 | L | monitor | a decision: the design advises against sending flows out (swarm-architect 4.8) | features 11.26 |
| F-53 | A health check over HTTPS | T3 | S | health | the health lane | features 11.31 |
| K-26 | The health tick takes the lifecycle only to copy the machine | Low | S | third of three | ARCH-2 moves the file: do it there | swarm-web needs |
| NET-16 | One access point radio only: a dual-band router loses its 2.4 GHz network | Medium | L | wifi, later | a board with two access point radios | NET; same root as F-11 |
| F-11 | Two radios at once (a network per band), band steering, 6 GHz | T1 | L | wifi, later | a board with two access point radios | features 4.11 to 4.13; same root as NET-16 |
| NET-15 | No automatic channel: neither hostapd's own choice at start nor a planned move on a schedule | Medium | S | wifi, later | the wifi lane | NET; same root as F-14 |
| F-14 | The router picks its channel by itself | T1 | S | wifi, later | the wifi lane. A choice at start needs no new rule; a move on a schedule by itself is O19's kind | features 4.9; same root as NET-15 |
| W-2 | 160 MHz for the hostapd way | T3 | M | wifi, later | OW-9 | swarm-wifi W-2; features 4.14 |
| F-13 | Send a device off the Wi-Fi | T2 | S | wifi, later | O20 | features 4.28 |
| F-15 | An open guest Wi-Fi that is still scrambled (OWE); 802.11r with WPA3 | T3 | M | wifi, later | the wifi lane | features 4.31 |
| F-16 | Read Wi-Fi 7 widths | T3 | S | wifi, later | the wifi lane | features 4.16; swarm-board "Not done" |
| O28 | Handover plans for the wireless network and for schedules | T3 | M | wifi, later | O14 (to be tried on the board) | architecture O28 |
| K-21 | Not started: the lifecycle page as a timeline, a 404 page, the guide's chapters as rows | Low | M | ux, second round | the critic's next round | swarm-ux open; the critic did not judge them |
| K-22 | The keep countdown and the agent-waiting banner were styled but never seen live | Low | S | ux, second round | apply mode, or an agent's plan: the critic could not see them either | swarm-ux open; UX "Could not test" |
| O5 | The final look and motion (the critic: 5 of 10, then 5.5) | T2 | L | ux | UX-1 to UX-25, then the critic's next round | architecture O5; features 14.15 |
| K-33 | One system-log line shows a raw terminal colour code | Low | S |  | a department to confirm it | DOC, seen in passing, not verified |
| K-34 | Address sharing says the connection tracker is "not loaded" while Usage counts its entries | Low | S |  | a department to confirm it | DOC, seen in passing, not verified |
| K-30 | A port's top speed on a board wick does not know | Low | S | machine | the machine lane | swarm-board "Not done" |
| F-2 | IPv6 through a tunnel (6in4, 6rd) | T3 | M | relay | a public IPv4 address to test on, or O29 | features 1.21; drop-in 8.2 #53 |
| F-22 | The fast path (flow offloading) | T3 | M | firewall, later | a board check (O22) | features 6.20 |
| F-34 | Ad block: safe search | T2 | S | shield, later | the shield lane | features 8.19 |
| F-36 | Watch for attacks inside the traffic | T3 | L |  | no decision yet | features 8.24 |
| F-44 | Shaping that follows a line whose speed changes | T3 | M |  | F-81 would show whether it is needed | features 10.10 |
| F-54 | Search and filter the logs | T3 | S | pages | the pages lane | features 11.41 |
| F-56 | Set wick up from the browser the first time | T1 | M | install | F-55; SEC's view on who may set the first password | features 12.13 |
| F-86 | A first-start path: the Status page says which three things to do first | T1 | M | networks | F-7 (it is a recipe) | UI, round 4 "not covered"; features 14.26; same root as UI-3's guided path |
| F-57 | A Raspberry Pi out of the box, proven on a Pi | T1 | M | install | a Pi; O30 | features 12.14; swarm-board "Not done"; DOC-2 and NET-8 are what the documents and the Wi-Fi job must say until then |
| F-58 | wick updates itself, with a way back | T1 | M | install | OW-11 | features 12.11 |
| F-59 | A wick image for a router model: the base, a seam for the service manager, plain ways, switch ports, upgrade by image | T1 | L | image | O29, OW-2 | features 2.6, 12.15, 12.16; drop-in 5 to 7 |
| F-60 | Lights that mean something; a reset button that works | T2 | M | image | O29, OW-13 | features 12.19; drop-in 8.1 #19 |
| F-61 | Bring settings from OpenWrt | T2 | M | flow, later | the flow lane | features 12.9 |
| F-62 | Pages in other languages | T2 | L | pages | the pages lane | features 12.26 |
| F-63 | A USB drive shared at home (a storage package) | T2 | L |  | OW-13 | features 13.1; drop-in 8.1 #6 |
| F-64 | Certificates and one front door for home services | T3 | L | links | the links lane | features 13.6, 13.7, 9.20 |
| F-65 | More admins; an account that may only look | T3 | M | door, later | the door lane | features 14.7 |
| K-28 | Settings from DD-WRT: what is still left out (a second radio, doors for chosen senders, the country, priority rules, VLANs, tunnels' keys, the public name, a third Wi-Fi name) | T2 | M | flow, later | the flow lane; F-21, F-10, F-20, F-6, F-11 | drop-in 10.3; features 12.8; NET-16, NET-14 |
| K-31 | Small parts the job pages say are not built: a usage period from a chosen day; sticky timeouts in load balancing; names through a tunnel's own name server; probes tied to one uplink; a secret per RADIUS server | T3 | M |  |  | parity, Status lines of usage, load-balancing, road-rules, health-checks, wireless-network |
| NW-11 | The road rules page's where-from warning: parity says it reads one switch only; the code now reads more | Low | S |  | NET to confirm (it did not name it this round) | parity, road-rules Status; `road_rules/mod.rs` |
| PC-5 | wick and DD-WRT side by side in a virtual machine (workloads W1 to W7) | T2 | L |  | OW-1 | swarm-compare PC-5 |
| O26 | Three jobs read the job list from the registry (a cycle a test pins) | Low | M |  | a seam change; the architect did not place it | architecture O26 |
| O1 | Who owns the radios on the board, settled job by job | T3 | S |  | O14 | architecture O1 |
| O10 | Agent tokens that run out | T3 | S | door, later | O22 (a clock the board can trust) | architecture O10 (rest); features 14.12 |
| F-83 | The state view: every table wick keeps in memory, on disk or reads from the machine, what each row means, and which step of the lifecycle reads and writes it (a page, an API, an MCP read) | T3 | L |  | ARCH design 2 | the owner's bar; features 11.53 |
| F-84 | Two memory scenarios: a small router within the 20 MB budget, and a machine with about 1 GB that is fast | T1 | L |  | ARCH design 2, OW-22 | the owner's bar; features 12.27, 12.28; RUN-4, RUN-5 and O31 are its first numbers |
| F-85 | The code rule: each concept related to the lifecycle, and "no spaghetti" measured in the gate | T3 | L |  | ARCH design 2 | the owner's bar; ARCH-1 to ARCH-12 and the standards pass are what is known of it today |
| RS-02 | The `unwrap` ban reaches tests, so some tests can pass without testing | Medium | M | standards 1 | the feature waves | research-standards |
| RS-07 | A thin lint table and gate | Low | S | standards 1 | the feature waves | research-standards |
| RS-08 | A test that depends on 5 ms; no test feeds broken input to every parser | Low | M | standards 1 | the feature waves | research-standards |
| P-L2 | A test that keeps the course true | Low | S | standards 1 | the feature waves | swarm-learn P-L2; DOC-3 shows why |
| RQ-L3 | Static text copied into owned strings on every view | Low | M | standards 2 | standards 1 | research-quality |
| RQ-L6 | Layouts stored twice; the stylesheet copied on every request | Low | S | standards 2 | standards 1 | research-quality |
| RQ-L7 | The simulated machine keeps every command it ever ran | Low | S | standards 2 | standards 1 | research-quality; ARCH-4 may close it |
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
`programs/mod.rs`, `simulated.rs`, the three layout files, `GLOSSARY.md`, the fixtures README.

**How many side by side.** Six by rule. While Highs are open the lead runs more: nine today.

The order: what is Critical or High first; then what the owner named; then the standards pass,
with renames last because they touch every file.

### Wave 1, running: nine lanes

| Lane | Branch | Tickets, in order | Files it owns |
|---|---|---|---|
| shield | `dev/b1-shield` | NET-1, UI-1, S-1 with SEC-2, SEC-1, NET-2, UI-10, S-2, SEC-5, SEC-6, NET-9, K-2, F-32, F-31 | `jobs/blocklist/`; `programs/dnsmasq_conf.rs`, `dnsmasq_log.rs`; `server/src/helper.rs`, `helper_content.rs`, `boot.rs`; `docs/manual/blocklist.md` |
| lifecycle | `dev/b1-lifecycle` | RQ-H4, RQ-M2, RQ-M3, RQ-M5 (the typed last undo), BB-M1, SEC-7, UI-9, RQ-L2 | `server/src/lifecycle.rs`; `packages/router/src/concept.rs`, `applier.rs`; one function in `registry.rs` |
| firewall | `dev/b1-firewall` | DOC-1, RQ-H3, RQ-M1, NET-11, NET-10, UI-16, O16, F-21 | `programs/nft.rs`; `jobs/gatekeeper/`, `jobs/door_forwarding/`, `jobs/address_sharing/`, `jobs/access_rules/`; one line in `jobs/tunnel/tailscale.rs`; their four chapters |
| wifi | `dev/b1-wifi` | NET-14 with F-10, NET-7, NET-8, K-5, K-6, UI-13, W-1, F-12 | `jobs/wireless_network/`; `programs/iw.rs`, `hostapd.rs`; its chapter; one line in `server/src/monitor.rs` |
| docs | `dev/b1-docs` | DOC-2, DOC-3, DOC-4, DOC-5, DOC-6 with K-7, DOC-7, DOC-8, DOC-10, DOC-11, DOC-12, DOC-19, DOC-13, DOC-14, DOC-15, DOC-17, DOC-18, LN-1, K-8, K-9, K-10, P-L1, DOC-21 | `README.md`, `CONTRIBUTING.md`, `docs/` (not `architecture.md`, `plan.md`, `board/`, `judging/`, nor the chapters other lanes own); `packages/router/tests/every_concept_is_explained.rs`; rows in `GLOSSARY.md` |
| ux | `dev/b1-ux` | UX-1 to UX-25, with UI-7, UI-8, UI-14, UI-15, UI-20 | `server/src/style.css`, `base.css`, `html.rs`, `graphs.rs`; `core/src/screen.rs`, `node.rs`, `theme.rs`; in `server/src/skins/` only what UI-7 and UI-8 need; in `server/src/pictures.rs` only the history and timeline drawing |
| steady | `dev/b1-steady` | BB-1 with RUN-3, RUN-6, BB-4, BB-5, BB-6, BB-7, RUN-8, RUN-9, RUN-7, RUN-11, RUN-10, RUN-4, RUN-5 | `server/src/steady.rs`, `main.rs`, `listen.rs`, `load.rs`, `web_tests.rs`; `server/examples/load.rs` |
| door | `dev/b1-door` | RUN-1 with BB-M5 and RQ-L4, RUN-2, BB-H1, BB-2, BB-3 with SEC-8, K-1, BB-8, BB-9, BB-M3, BB-L2, BB-L3, BB-L4, BB-L5, BB-L7, BB-L9, BB-12, K-27 | `server/src/guard.rs`, `account.rs`, `secrets.rs`, `mcp.rs`, `api.rs`, `config.rs`, `auto_check.rs`, `tls.rs`; `packages/router/src/journal.rs` |
| flow | `dev/b1-flow` | UI-2 with BB-10 and the last part of BB-L10, BB-M4, UI-11, UI-5, UI-6, SEC-4, UI-12, BB-11, NET-12, NET-13 | `server/src/pages.rs`, `handler_tests.rs`, the countdown script, `backups.rs`, `dropin.rs`; `packages/router/src/dropin/`, `jobs/backup/`; `docs/manual/backup.md` |

The first pass had one "door" lane for the whole server. The lead cut it into steady (the
server's outermost layer), door (who gets in, and what an agent is told) and flow (what a page
does after a button). Flow also took the tickets of the first-pass import lane, so there is no
import lane.

### Wave 1, the places that open next

| Lane | What it is | Tickets, in order | Files it owns | Starts |
|---|---|---|---|---|
| machine | the Linux adapter, the lab, and small fixes in jobs no other lane holds | PC-1, NET-5, SEC-3, UI-4, RQ-L1, LN-5, LN-6, LN-2, LN-4, F-18 | `packages/router/src/linux.rs`, `no_links.rs`, `simulated.rs` (more than added lines, for UI-4); `programs/journalctl.rs`; `fixtures/`; `jobs/name_lookup/`, `jobs/admin_access/`; `jobs/home_network/nm_bridge.rs` | the next free place |
| health | the checks, and the device rows | NET-3, NET-4, UI-17 with F-82 | `jobs/health_checks/`, `jobs/devices/`; `core/src/history.rs`; `server/src/monitor.rs` | the next free place; it merges before ARCH-2 |
| install | one step to a running service | F-55 | `server/src/install.rs` (new), `cli.rs`; `server/systemd/` | after the docs lane merges |
| pages | fields, and what is left of the first-pass pages lane | BB-M2, BB-L6, K-12, K-20, then O20, BB-L1, BB-L8, K-11, K-13, K-23 with ARCH-8, K-25, K-37, ARCH-10 | `core/src/field.rs`, `parameter.rs`; `server/src/text.rs`, `new_end.rs`; one item in `layouts/tabs.json` (K-12, by the lead); after the ux lane merges, its files for the second half of the list | the first four now; the rest after the ux and lifecycle lanes merge |
| links | names for services, and updates | F-20, K-4, F-35 | `jobs/hosting/`, `jobs/software/` | a free place |

When a running lane merges: **flow** takes the pages that read RQ-M5's typed undo, and UI-19,
once the lifecycle lane is in. Second rounds: **ux** (K-14 to K-19, K-24, K-36), **docs**
(K-39), **door** (K-35, K-38), **steady** (K-40, ARCH-9), **lifecycle** (ARCH-3, ARCH-12, W-3,
W-4).

Where the lanes meet. Each is one line or one function in another lane's file; the lead says
who makes it.

| Ticket | Its lane | The other lane's file |
|---|---|---|
| RUN-2 | door | the chain check it changes is in `pages.rs` (flow) |
| BB-M3 | door | the cut is `LONGEST_LINE` in `text.rs`, which no running lane holds (pages, later) |
| UI-2, for its countdown | flow | the countdown script is a constant in `html.rs` (ux) |
| UI-11 | flow | the redirect to the login page is in `guard.rs` (door) |
| BB-8 | door | the login handler that spends the token is in `pages.rs` (flow) |
| RUN-7 | steady | the Status page's handler and cards are in `pages.rs` (flow) and `monitor.rs` |
| RUN-11 | steady | the write that leaves the file is in `no_links.rs` (machine, next) |
| RQ-M5 | lifecycle, then flow | its third place is `apply-kept`'s exit code in `main.rs` (steady) |
| UI-4 | machine | its backup third is one line in `jobs/backup/` (flow); it is also why the lab cannot try a backup (LN-6) |
| F-55 | install | its README section is the docs lane's file; its one line in `main.rs` is steady's. `wickd install` must not cut off SSH on a machine with no home bridge (DOC-2) |
| NET-3 | health | the timeline's new kind is drawn in `pictures.rs` (ux, for now). The lane merges before ARCH-2, which moves the same code |
| F-18 | machine | one added line in the shield lane's checker. UI-4 changes `simulated.rs` beyond added lines, so the lane merges before ARCH-4 |
| NET-6 | anywhere network | a Medium bug that waits for wave 2 only because that lane owns `jobs/tunnel/`. If the machine lane takes `jobs/tunnel/wireguard_nm.rs`, it is fixed in wave 1; ARCH-5 does not touch that file |

RQ-H3 (firewall) changes the inside of `programs/nft.rs` and keeps its public functions, so the
fourteen jobs that read a ruleset do not change.

### Then three tickets, one at a time

Each sweeps files that many lanes touch, so nothing else runs in those files meanwhile.

| Order | Ticket | What it does | Starts after |
|---|---|---|---|
| 1 | ARCH-1 (the architect's N1) | one module finds the inside networks; ten ways stop naming the main bridge | the shield, firewall and machine lanes merge |
| 2 | ARCH-4 | the board in a test becomes a module; 33 copies of one helper go | ARCH-1, and every wave 1 lane |
| 3 | ARCH-2 (the architect's M0) | the monitor becomes a module of its own; K-26 is done with it | ARCH-4, and the health and door lanes |

### Wave 2: the owner's named features, four lanes side by side

From the architect's designs ([swarm-architect](../judging/swarm-architect.md) 1.7, 2.7, 3.6,
4.8 and 7), in its order.

| Lane | Tickets, in order | Files it owns | Waits for |
|---|---|---|---|
| networks | UI-18; then F-67, F-6, F-3 and F-8 side by side, one builder a folder; ARCH-6, then F-7 with UI-3 and F-86. Second track: F-68, then F-69, F-70 and F-71 side by side; then NW3-01, F-9, F-17, F-19 | `packages/router/src/networks.rs` (from ARCH-1); `jobs/gatekeeper/`, `jobs/wireless_network/`, `jobs/home_network/`, `jobs/traffic_shaping/`; new `recipes/` and `server/src/recipes.rs`; second track: `jobs/address_pool/`, `jobs/name_lookup/`, `jobs/ipv6/` | ARCH-1; F-7 also OW-19; the second track O25 |
| anywhere network | NET-6; ARCH-5; then F-29 beside the settings (F-26, F-28, F-72, F-25); F-73; F-74; F-27 | new `jobs/anywhere_network/`; `jobs/tunnel/` during the move; `programs/tailscale.rs` | OW-15; F-25's switch OW-16; F-74 after F-78; F-27 after F-7 |
| relay | F-1 with O27 and K-3, beside F-37; then F-75, F-38, F-76, F-77 | `jobs/uplink/`; new `jobs/finder/`, `programs/avahi.rs` | F-37 after ARCH-1 and F-67; F-75 after F-6; F-38 after F-68 |
| monitor | O32 and O7 at once; then F-51 beside F-78; F-46; F-79; F-47; F-81 with NET-17; F-45, F-48, F-50, F-52; F-80 last | `packages/router/src/monitor/` (from ARCH-2); new `server/src/numbers.rs`, `heartbeat.rs`; `jobs/usage/` for F-47 | ARCH-2; F-51 also BB-H1; F-46 also ARCH-3 and OW-18; F-47 OW-17 |

A small **tunnel** lane (F-23, F-24, F-66) takes `jobs/tunnel/` once ARCH-5 has moved Tailscale
out of it.

**What moved from the first-pass wave 2**, to follow the architect:

- *Sub networks → networks.* A network is a row, never a job. The work is two tracks: what
  works on the board as it runs (kinds, Wi-Fi names, ports, the recipe), and what needs each
  network routed with its own name and address server, which waits for the owner (O25).
  Name lookup, the address pool and IPv6 moved to that second track.
- *Tailscale → anywhere network.* It leaves the tunnel job and becomes a job of its own
  (ARCH-5). The tunnel keeps WireGuard. Serve, Funnel and Tailscale's own SSH are not built.
- *Relays.* No relay job. Each kind stays with the job that owns its packets, and one place in
  the layouts gathers them (F-77). The finder is the one new job. The address relay is a field
  of the address pool. The uplink's files moved here from the first-pass links lane.
- *Observability → monitor.* The monitor becomes a module first (ARCH-2), and every door reads
  only its memory. The numbers door, once "not planned", is the lane's centre; SNMP is last.
  Long history stays off the router. Flow export is not built.
- *wifi and pages* no longer wait for wave 2: wifi runs now, and pages lost its look files to
  the ux lane.

### The architect's proposed decisions

Six of the twenty are the owner's and are in the Owner column: P-6 (O25), P-7 (OW-19), P-8
(OW-15), P-9 (OW-16), P-17 (OW-18), P-18 (OW-17). The other fourteen wait for the lead's
number when their feature is built:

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

### Wave 3: the standards pass (one group at a time)

Each group touches most files, so the groups run one after another, after the feature waves.
The order follows the architect's note at the end of [ARCH.md](issues/ARCH.md): memory and
speed moved up to second, and the documentation gate is split.

| Group | Tickets | Why here |
|---|---|---|
| standards 1: tests and lints | RS-02, RS-07, RS-08, P-L2; with RS-03's first half, broken links as errors | tests that cannot pass by accident come before anything is renamed |
| standards 2: memory and speed, the rest | RQ-L3, RQ-L6, RQ-L7, PC-2, ARCH-7 | it stands between today and the 20 MB line of the flash-ready checklist |
| standards 3: errors and journal writes | RS-05, RS-04, ARCH-11 | one helper for journal writes; `FromStr` on the 50 parsers |
| standards 4: the documentation gate | RS-03 (the missing comments) | after the three go-first tickets, or it documents code about to move |
| standards 5: readability and renames, last | RS-06, RS-09, RS-10 | `settings` for `s` and split lines touch every file: nothing else may be open |

### With the owner (never without)

| What | Tickets | Waits for |
|---|---|---|
| The first apply-mode run on the board | O14, O22, O31, then O1, O28, F-22, NW3-01 | OW-7, OW-8; the owner present |
| The recordings the designs need | F-29, F-6, F-68, F-37, F-1 | OW-21 |
| wick and DD-WRT side by side | PC-5 | OW-1 |
| A Raspberry Pi trial | F-57 | a Pi; O30 |
| The first image | F-59, F-60, F-2 | O29, OW-2 |
| The budgets | F-84, and the sizes in RUN-1, F-47 and S-1 | OW-22, after the space study |

**Only the board can show** (round 4's departments, each from what a Mac cannot tell). These
go with the first run on the board:

| What | Whose number it settles |
|---|---|
| Memory under the board's own allocator (musl): idle, after every page, in a soak, after 128 clients | RUN-4, RUN-5, O31, F-84; RUN's commands are at the end of [issues/RUN.md](issues/RUN.md) |
| What an HTTPS handshake costs | O30, RUN "Could not test" |
| How long a write to flash takes (every journal line is an append, every settings write a sync) | RUN-1, OW-22 |
| The helper's content checks against the board's real dnsmasq and hostapd | SEC-5, SEC-6 |
| The new firewall text of the presets and the exemptions, through `nft -c` | SEC, round 4; NET-1, NET-2 |
| Hosts files with eight names a line, read by the board's dnsmasq | NET "Could not test"; S-1 |
| Every Raspberry Pi claim | F-57, NET-8, DOC-2 |

---

## Round 5's scope

What round 4 could not reach. Testing still owed stays in this table. What was work became a
ticket.

| Department | Not covered yet | Became a ticket |
|---|---|---|
| networking | Twelve jobs not swept: load balancing, road map, hosting, usage, devices, diagnostics, schedules, backup, software, admin access, system, This board. Traffic shaping, which could not be tested because the lab has no answer for `modinfo`. What dnsmasq answers for HTTPS (type 65) questions about a blocked name. DHCP after the uplink's network changes | LN-6 (the lab's missing answers), in the machine lane |
| security | Logging in, TLS and the login limiter were not read again. The release build. Whether a bug in the auto check stops it for good | K-38 (the auto check's turn is given back) |
| black box | BB-1 at the default 256 connections from 32 real addresses. The 12-hour session limit, never waited out | |
| stability and speed | The monitor's history reaching its memory limit over hours. TLS under load. A real `systemctl stop` | K-40 (no soak and no never-reading-client test in the gate) |
| documents | The prose of 23 chapters, not read line by line | DOC-21 (chapters that say their job measures nothing), K-39 (no test keeps numbers in prose, or the course's lab steps, true) |
| use | Typing the password again before a high-impact Apply. A real screen reader. The whole guest network walk | F-86 (a first-start path), tied to UI-3's guided path |
| the look | Browsers other than Chromium. A real phone. Glass with no GPU compositor. Live graphs with traffic. The apply-mode banners | K-22 |
| code structure | (the architect is scoring it; its second set of designs is being written) | F-85 |
| features | The catalogue's names for Pi-hole, AdGuard Home, UniFi and pfSense were written from memory, and no user has read it. Whether devices on a second network show on the Devices page | |

What only the board can show is under "With the owner", above.

---

## Round metrics

The owner: *"If a round of testing is done, tell me the metrics."* The lead adds a row to each
table after every round. The ticket and feature tables are printed by
`python3 -I scripts/board-count.py`.

**Round 4's testing is complete.** Eight departments filed 125 tickets: none Critical, 18
High, 50 Medium, 57 Low. Three are fixed, three more are merged and in Testing, and nine lanes
are building.

### Scores by area

The owner's line is **9.5** in every area. Rounds go on until no cell is under it.

| Round | Networking | Security | Black box | Stability and speed | Documents | Use | The look | Code structure | Features |
|---|---|---|---|---|---|---|---|---|---|
| Round 4 | 6.5 | 8.4 | 7.0 | 6.0 | 6.5 | 6.5 | 5.5 | being scored | 6.0 |
| Round 5 | | | | | | | | | |

No area is at the line. Each department's parts, and the shortest list of tickets that reaches
9.5:

| Area | Score | Its parts | The shortest list to 9.5 |
|---|---|---|---|
| Security | 8.4 | | SEC-1 to SEC-7; BB-M5 with SEC-8 |
| Black box | 7.0 | | BB-1; BB-2; BB-3 with SEC-8; UI-2 with BB-10; BB-M1; BB-M4 |
| Networking | 6.5 | | NET-1, NET-14, NW3-01, NET-2 to NET-8, S-2 |
| Documents | 6.5 | manual chapters 6.5; the course 6.5; the engineer's manual 7.5; top-level pages 7.5 | DOC-1 to DOC-10 |
| Use | 6.5 | task flow 6.0; accessibility 8.0; DD-WRT and LuCI support 7.0 | UI-1 to UI-10 |
| Stability and speed | 6.0 | answering under load 6.0; memory 6.0; start and stop 9.0 | RUN-1, RUN-2, RUN-3, RUN-6; RUN-4 measured on the board; O32 |
| The look | 5.5 | the system 5.5, held down by the pages; a phone 4.5 | not named by the critic yet; its six Highs are UX-1 to UX-6 |
| Code structure | | | the architect is scoring it; ARCH-1, ARCH-4 and ARCH-2 go first |
| Features | 6.0 | of 60 features nearly everyone expects, 39 are built, 12 partly, 7 missing | running now: F-32, UI-1, S-2, F-10 with NET-14, UI-8, DOC-1 with DOC-21. Next: F-55, F-35, NW3-01, F-7 with UI-3 and F-86, F-14, F-46, F-56, F-84. Behind the owner or a board: F-11, F-57, F-58, F-59. That closes what nearly everyone expects; 9.5 also needs the common power user's rows of the five named areas (wave 2) |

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

"Still open" rose because the round filed 125 tickets, the architect's designs and the
departments' gaps added seventeen feature tickets, and the owner's bar added three epics.

After five lanes merged, 14 Highs are open: UX-1 to UX-6 (ux), BB-1 with RUN-3 (steady), RUN-1, RUN-2
and BB-H1 (door), UI-2 (flow), S-1 (shield, second pass), and UI-3, which waits for the recipes.
Before those merges: the 22 open Highs: 21 are in the nine running lanes (NET-1, UI-1, S-1, RQ-H4, DOC-1, RQ-H3,
NET-14, DOC-2, DOC-3, UX-1 to UX-6, BB-1, RUN-3, RUN-1, RUN-2, BB-H1, UI-2). One waits for the
recipes (UI-3).

### Tickets by column

| Column | Critical | High | Medium | Low | T1 | T2 | T3 | No level | All |
|---|---|---|---|---|---|---|---|---|---|
| Owner | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 32 | 32 |
| Doing | 0 | 13 | 31 | 40 | 0 | 1 | 0 | 0 | 85 |
| Testing | 0 | 9 | 17 | 25 | 2 | 3 | 0 | 0 | 56 |
| Ready | 0 | 0 | 8 | 31 | 2 | 3 | 1 | 0 | 45 |
| Backlog | 0 | 1 | 14 | 27 | 10 | 43 | 33 | 0 | 128 |
| Done | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 20 | 20 |
| Won't do | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 3 | 3 |
| **Open** (Owner, Backlog, Ready, Doing) | 0 | 14 | 53 | 98 | 12 | 47 | 34 | 32 | 290 |

As counted at `705b380`, after five of wave 1's nine lanes were merged (docs, firewall,
lifecycle, shield, wifi): 53 tickets went from Doing to Testing. At the planner's count
(`8437f28`) Doing held 138 and Testing 3.

### Open tickets by where they came from

| From | Critical | High | Medium | Low | T1 | T2 | T3 | No level | All |
|---|---|---|---|---|---|---|---|---|---|
| `F` | 0 | 0 | 0 | 0 | 13 | 45 | 27 | 0 | 85 |
| `K` | 0 | 0 | 3 | 33 | 0 | 1 | 1 | 0 | 38 |
| `UX` | 0 | 6 | 13 | 6 | 0 | 0 | 0 | 0 | 25 |
| `OW` | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 21 | 21 |
| `architecture's open rows (O)` | 0 | 0 | 2 | 2 | 0 | 2 | 4 | 11 | 21 |
| `UI` | 0 | 3 | 7 | 10 | 0 | 0 | 0 | 0 | 20 |
| `DOC` | 0 | 3 | 7 | 8 | 0 | 0 | 0 | 0 | 18 |
| `NET` | 0 | 2 | 10 | 5 | 0 | 0 | 0 | 0 | 17 |
| `research black box (BB-H1, BB-M1…)` | 0 | 1 | 5 | 10 | 0 | 0 | 0 | 0 | 16 |
| `ARCH` | 0 | 0 | 6 | 6 | 0 | 0 | 0 | 0 | 12 |
| `BB` | 0 | 1 | 2 | 9 | 0 | 0 | 0 | 0 | 12 |
| `RQ` | 0 | 2 | 4 | 6 | 0 | 0 | 0 | 0 | 12 |
| `RUN` | 0 | 3 | 3 | 5 | 0 | 0 | 0 | 0 | 11 |
| `RS` | 0 | 0 | 3 | 6 | 0 | 0 | 0 | 0 | 9 |
| `SEC` | 0 | 0 | 2 | 6 | 0 | 0 | 0 | 0 | 8 |
| `LN` | 0 | 0 | 0 | 5 | 0 | 0 | 0 | 0 | 5 |
| `W` | 0 | 0 | 0 | 2 | 0 | 1 | 1 | 0 | 4 |
| `PC` | 0 | 0 | 1 | 0 | 0 | 1 | 1 | 0 | 3 |
| `P-E, P-L` | 0 | 0 | 0 | 2 | 0 | 0 | 0 | 0 | 2 |
| `S` | 0 | 1 | 1 | 0 | 0 | 0 | 0 | 0 | 2 |
| `networking judges (NW)` | 0 | 0 | 0 | 1 | 1 | 0 | 0 | 0 | 2 |

### By department

| Round | NET | SEC | BB | RUN | DOC | UI | UX | ARCH | Total filed | Real | Fixed in the round |
|---|---|---|---|---|---|---|---|---|---|---|---|
| Round 4 | 17 | 8 | 12 | 11 | 20 | 20 | 25 | 12 | 125 | 125 placed; none turned down | 3 so far |

Where round 4's tickets are now, and how severe they were filed:

| Department | Filed | Critical | High | Medium | Low | Done | Testing | Doing | Ready | Backlog | Won't do |
|---|---|---|---|---|---|---|---|---|---|---|---|
| ARCH | 12 | 0 | 0 | 6 | 6 | 0 | 0 | 0 | 2 | 10 | 0 |
| BB | 12 | 0 | 1 | 2 | 9 | 0 | 0 | 12 | 0 | 0 | 0 |
| DOC | 20 | 0 | 3 | 7 | 10 | 3 | 0 | 17 | 0 | 0 | 0 |
| NET | 17 | 0 | 2 | 10 | 5 | 0 | 0 | 10 | 3 | 4 | 0 |
| RUN | 11 | 0 | 3 | 3 | 5 | 0 | 0 | 11 | 0 | 0 | 0 |
| SEC | 8 | 0 | 0 | 2 | 6 | 0 | 0 | 7 | 1 | 0 | 0 |
| UI | 20 | 0 | 3 | 7 | 10 | 0 | 0 | 15 | 3 | 2 | 0 |
| UX | 25 | 0 | 6 | 13 | 6 | 0 | 0 | 25 | 0 | 0 | 0 |
| **All** | 125 | 0 | 18 | 50 | 57 | 3 | 0 | 97 | 9 | 16 | 0 |

### The program

| Round | Commit | Tests | Board binary (of 12,000,000 bytes) | Idle memory | Jobs | Ways | Numbers measured |
|---|---|---|---|---|---|---|---|
| Baseline | `2ee50c7` | 1,771 (core 116, router 1,368, concepts 5, server 282) | 7,738,472 (64 %) | 5.5 to 6.6 MB on the board (round 2, an older build); 12.6 to 18.5 MB on the Mac | 29 | 41 | 162 |
| Round 4 | `8437f28` (the last code merge is the web lane, `ee61a38`) | 1,788 | 7,821,304 (65 %) | on the Mac, by RUN: 14.2 MB after start, 21.3 MB after every page (budget 20 MB), 37.0 MB in a soak; not measured on the board | 29 | 41 | 162 on the job pages, and wickd's own at `/api/wickd` |
| Wave 1, five lanes merged | `705b380` | 1,842 (core 116, router 1,403, concepts 11, server 312) | 7,957,832 (66 %) | not measured again as a whole; the firewall builder measured the heap after every page at 2.28 MB, from 7.18 (RQ-H3) | 29 | 41 | not counted again |

### Features ([features.md](features.md))

| Round | Commit | Built | Partly | Missing | Not planned | Out of reach | All | Built or partly, of what is not decided against |
|---|---|---|---|---|---|---|---|---|
| Baseline | `2ee50c7` | 166 | 33 | 77 | 43 | 2 | 321 | 66 % (partly counts half; 182.5 of 276) |
| Round 4 | `8437f28` | 155 | 49 | 90 | 41 | 2 | 337 | 61 % (179.5 of 294) |

"Built" fell by eleven: the departments showed eleven built features to be only partly there.
The web merge finished two more, and RUN then showed those two to be partly there as well.
Sixteen features were added: twelve from the architect's designs and the departments' gaps,
four from the owner's bar and round 4's "not covered" lists. [features.md](features.md) names
each row.

| Named area | built | partly | missing | not planned | out of reach | All |
|---|---|---|---|---|---|---|
| Sub networks | 12 | 8 | 7 | 1 | 0 | 28 |
| Tailscale | 7 | 3 | 10 | 2 | 0 | 22 |
| Ad block | 10 | 4 | 6 | 1 | 0 | 21 |
| Relays (every kind) | 5 | 1 | 11 | 6 | 0 | 23 |
| Monitoring and observability | 21 | 6 | 17 | 2 | 0 | 46 |
