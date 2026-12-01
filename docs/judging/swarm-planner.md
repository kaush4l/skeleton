# Swarm: planner (the board's first filling)

Member: planner. Worktree `wick-router-s14`, branch `dev/swarm-planner`, from `dev/firmware`
`2ee50c7`. Documents only: no code, no test and no built-in page changed. Written 2026-12-01.

The owner: *"We include every possible feature any user can expect. A sub network, tailscale,
ad block, relay and even monitoring and observability."* And: *"Use jira board style of
passing work … they add issues and we clean the backlog."*

## 1. What was written

| File | What |
|---|---|
| `docs/board/features.md` | The catalogue: 321 features in 14 areas (334 rows; 13 repeat a feature of another area). Each row: the feature in a person's words, what other products call it, where wick stands, its tier, the ticket that would finish it. The five named areas have fuller tables; the relay table lists every kind (21) and says which was probably meant |
| `docs/board/README.md` | The board: how it works (one screen), the ids, the columns (Owner, Doing, Testing, Ready, Backlog, Done, Won't do), lanes and order, the round metrics with the baseline row |
| `docs/judging/swarm-planner.md` | This record |

Nothing was created under `docs/board/issues/`. `plan.md`, `architecture.md`, `GLOSSARY.md`
and `parity.md` were not edited; section 7 holds what I propose for them.

## 2. What was read

In the order the brief gave: the swarm's rules and the board's rules; `docs/plan.md`;
`docs/parity.md` (all 1,794 lines); `docs/comparison/dd-wrt.md`; `docs/dropin/dd-wrt.md`;
`docs/architecture.md` (the run, A113 to A153, the closed and open tables); `GLOSSARY.md` and
`docs/standard.md` by their headings, with the standard's severity levels and verdict rules in
full. Then `CHANGELOG.md`, `git log --oneline -150`, the three research reports, all eleven
`docs/judging/swarm-*.md`, the web member's record on its own branch (read with `git show`,
nothing changed there), the lead's integration list, `docs/boards/raspberry-pi.md` (TLS),
`SECURITY.md`, and the round-2 board and docs records where the brief's owner questions come
from.

Public pages read (names only, nothing copied): Tailscale's pages on subnet routers, exit
nodes, peer relays and DERP servers; OPNsense's mDNS Repeater page; Pi-hole's install page.
openwrt.org refused automated reading, as other members found.

## 3. How the states were checked

- **The program.** A copy of the debug build of `2ee50c7` (SHA-256 `936b93d9…762efd`, the
  same file the round-4 departments test) ran in the planner's scratch folder with
  `--machine simulated --dev` on `127.0.0.1:8339`, and was stopped by its PID.
- **Every job page.** All 29 job pages, the Status page, `/concepts` and `/graphs` were
  fetched. One script listed each page's sections, form fields and "Not here" card. A second
  script checked every `job › section` and every field key written in `features.md` against
  that list: 0 mistakes, and it fails when a reference is changed to a wrong one (tried).
- **By doing.** MCP `tools/list` (seven tools) and `look` on all 29 jobs (162 numbers);
  `wickd --help`; a timetable line for the guest Wi-Fi makes a ready plan (features 3.16).
- **In the code.** `grep` in `packages/router/src/jobs/` and `programs/` for what a page
  cannot show: no list of Wi-Fi networks in the uplink job; no exit-node, login or relay flag
  in the Tailscale way; the blocklist's catalogue refuses an address of the owner's own; two
  bands in the Wi-Fi job (2.4 and 5); the wait loop's 10 ms.
- **Open or fixed.** Each imported finding was checked before it was filed:

| Checked how | Items |
|---|---|
| Run again on the program, still wrong | BB-M1 (`mtu = -1` on a way not in use: `ready: true`), BB-M2 (900 local names: "far too long"), BB-M3 (a sentence cut at 300 characters, mid-word), BB-L2 (`hostname: true` plans "on"), BB-L4 (`/old/tabs/abc` answers the framework's own text), BB-L6 ("from 1 to 32765 priority") |
| Read in the code or the documents, still there | RS-02 to RS-10 (no `clippy.toml`, no `cargo doc` in the gate, 326 `Result<_, String>`, no `FromStr`, `max_width = 140`, three lints); RQ-H3 (`nft.rs:291` still copies); RQ-H4 and P-E2 (`lifecycle.rs:590`); RQ-M2, RQ-M3 (no generation counter, no `compile_error`); PC-1 (`WAIT_STEP` 10 ms); LN-1, LN-2, LN-4, LN-5, LN-6; W-1 (no picture anchor in the Wi-Fi job); S-2 and K-2; K-14 (`#808080` in the dark-bar skin); K-12; K-20; K-4; K-7 |
| No commit names it, not tried again | BB-M4, BB-M5, BB-L1, L3, L5, L7 to L10, RQ-M1, RQ-M5, RQ-L1 to L4, L6, L7 |
| Fixed: in Done with its commit | BB-C1 `0440541`, RQ-H1 `23c0a26`, RS-01 `d6d166e`, LN-3 `01379d5`, P-E4 `c62fbd2`, P-E5 `3d8f40d`, and eight needs of members that later merges met |
| Fixed on a branch not merged: in Doing | RQ-H2, RQ-M4, RQ-L5, and parts of BB-H1, BB-L4, BB-L10 (`dev/swarm-web`) |

- **Not checked:** anything on a real board; a second home network on the simulated board
  (so "which network a device is on" is left out of the catalogue).

## 4. The counts

**Features** (each counted once): 166 built, 33 partly, 77 missing, 43 not planned, 2 out of
reach; 321 in all. By tier: T1 58 (42 built), T2 158 (89 built), T3 105 (35 built).

| Named area (every row) | Built | Partly | Missing | Not planned | All |
|---|---|---|---|---|---|
| Sub networks | 12 | 7 | 5 | 3 | 27 |
| Tailscale | 7 | 3 | 10 | 0 | 20 |
| Ad block | 12 | 2 | 6 | 1 | 21 |
| Relays, every kind | 5 | 1 | 7 | 8 | 21 |
| Monitoring and observability | 23 | 2 | 11 | 4 | 40 |

**Tickets**: 186 open (Owner 22, Doing 3, Ready 84, Backlog 77) and 14 in Done. By severity:
Critical 0, High 5 (RQ-H2 in the web lane; RQ-H3, RQ-H4, BB-H1, S-1 in wave 1), Medium 17, Low
63. With a tier instead of a severity: T1 12, T2 41, T3 26. Owner questions: 22.

| Imported from | Open | Done | Note |
|---|---|---|---|
| research-standards | 9 | 1 | RS-02 to RS-10 |
| research-quality | 15 | 1 | three of them in the web lane |
| research-blackbox | 16 | 1 | as BB-H1, BB-M1 to M5, BB-L1 to L10 |
| the learn member (LN, P-L) | 7 | 1 | |
| wifi, shield, compare proposals (W, S, PC) | 9 | 0 | PC-3 and PC-4 are decisions, not tickets (section 7) |
| engineer proposals (P-E) | 0 | 2 | P-E1, P-E2, P-E3 are the same fixes as RQ-H3, RQ-H4, RQ-L2: one row each |
| architecture's Open table | 17 rows | 0 | 20 rows there; O4 is in F-47, O13 is F-5, O14 and O22 share a row |
| round-2 and round-3 networking | 2 | 0 | NW3-01, NW-11 |
| members' "Not done" and "Needs from others" with no id (K) | 31 | 8 | |
| features.md (F) | 66 | 0 | |
| owner questions with no id (OW) | 14 | 0 | |

## 5. The first wave

Step 0 is the lead's: merge `dev/swarm-web` (finished on its branch). Then six lanes:

| Lane | Tickets | Why first |
|---|---|---|
| firewall | RQ-H3, RQ-M1, O16, F-21 | High: 4.5 MB of copies of the firewall's rules |
| lifecycle | RQ-H4, RQ-M2, RQ-M3, RQ-L2, BB-M1 | High: looks and plans kept without a bound |
| door | BB-H1, K-1, BB-M3 to M5, RQ-M5, the BB-L items | High: 20 MB per agent call that never comes back |
| shield | S-1, S-2, K-2, F-32, F-31 | High: big block lists break the memory budget; ad block is a named area |
| machine | PC-1, RQ-L1, LN-2, LN-4, LN-5, LN-6, F-18 | the 10 ms wait on every program; frees the name lookup files before the sub networks lane |
| install | F-55 | the owner's "flash ready … a binary and service" |

The file each lane owns is in the board. Wave 2 is the owner's named features (sub networks,
Tailscale, relays, observability), which wait for the architect's designs, beside two lanes
that wait for nothing (wifi, pages). Wave 3 is the standards pass, renames last.

## 6. What I could not decide, and why

1. **What "relay" means.** The repository does not say. My guess is the Tailscale kinds (the
   word follows "tailscale", and a subnet router is what joins a sub network to a tailnet);
   second, a Wi-Fi repeater. It is OW-10; every relay ticket waits for it.
2. **"Cleaning the board" and "the board's service units".** The brief names both as owner
   decisions. I found the second in `round2-board.md` ("Not tried: the boot units") and
   architecture O22. For the first I found only what was recorded on the board (parity part
   0). OW-8 says so.
3. **"Keeping 80 MHz."** I tied it to W-2 (160 MHz was not built "to keep the board's working
   setup untouched") and to the channel planner's two picks. If the lead meant something
   else, OW-9 needs new words.
4. **Decisions made before the owner's words.** Thirteen features were "not planned" with a
   reason (DHCP relay, bridge links, mesh, mDNS across networks, group TV, a metrics page,
   SNMP, image upgrade, lights and buttons, a shared USB drive, OpenVPN). "Every possible
   feature" may open them again. I kept the state as decided, marked each †, filed a ticket
   in the Backlog, and asked in OW-10, OW-12 and OW-13. I did not count them as missing.
5. **Severity for in-between words.** The research reports say "medium-high" and
   "medium-low"; the board has four levels. I filed RS-01 Medium, RS-05 Medium (a lost audit
   line), RS-04 and RS-06 Low.
6. **K-1's severity.** The standard rates D-10 High. The round-3 judge failed it for two
   reasons the round-3 fixes closed; what is left (an agent that may only look gets the
   device list and usage) is filed Medium for SEC to grade.
7. **NW-11.** parity says the where-from warning reads one kernel switch only. The code at
   `road_rules/mod.rs` 329 to 333 seems to read more. Left in the Backlog for NET to confirm.
8. **Ready or Backlog for the standards pass.** Those tickets wait for an order, not for a
   design. They are in Ready, with the order written in "Waits for".
9. **Tiers and sizes are judgement.** Tiers follow the legend of `parity.md`; sizes are from
   reading, not from trying.
10. **Names from other products.** DD-WRT and LuCI names come from `parity.md`'s pinned
    sources, Tailscale's from its pages. Pi-hole, AdGuard Home, UniFi and pfSense names are
    from memory.
11. **Older judging records.** The brief's list of sources does not name the round 1 to 3
    records. Their leftovers are on the board only where architecture's Open table or a
    Status line of `parity.md` carries them (O24 to O28, NW3-01). SEC should score D-10, E-10,
    M-05 and M-06 again.
12. **The word "board" now means two things**: the hardware ("on the board", the This board
    job) and this work board (`docs/board/`). I did not rename anything. "The work board" in
    prose would keep them apart.

## 7. Changes I propose to other documents

**`docs/plan.md`** should point at the board instead of repeating it:

- Keep: "How work is split" (the rules), the parity snapshot, the flash-ready checklist.
- Replace Waves A to E with three lines: what runs now, what is ready and what waits are the
  columns of `docs/board/README.md`; the order is its "Lanes and order"; wave C is F-52 and
  F-55, wave D is "Wave 3: the standards pass", wave E is "With the owner".
- Replace the feature tracker with a link to `docs/board/features.md` and the one-line count
  (166 built, 33 partly, 77 missing of 321).
- Stale today: the header (1,712 tests, 7,631,184 of 8,000,000 bytes; now 1,771 and 7,738,472
  of 12,000,000); "28 jobs, 40 ways" (29 and 41); the board and web lanes shown as running in
  Wave A (board is merged, web is finished and not merged); the checklist's binary line
  (7,154,432 of 8,000,000).

**`docs/architecture.md`**: line 68 and the last section say 28 jobs. O4 and O13 can point at
F-47 and F-5. Four owner questions have no row in the Open table: TLS on a Raspberry Pi 4
(OW-3), the release signing key (OW-11), an OpenVPN client (OW-12), the query log (OW-14).
Proposed decision: *the work board (`docs/board/`) is the one tracker; a ticket's id is named
in the commit that fixes it.* The compare member's PC-3 (a C library only where no pure-Rust
path covers the need) and PC-4 (a change made without a program still shows a readable line
in the plan) are decisions to record, not tickets.

**`docs/parity.md`**: the index (1.0) and the counts (3.1) say 28 jobs above a table of 29.
The speed test is "not built" in 1.29 #42 and "not planned" in 3.3 #107; the catalogue
follows 3.3. The reasons in 1.28 for metrics-export, neighbour-discovery, group-tv,
file-sharing and lights-and-pins should say they were asked about again on 2026-12-01 (OW-10,
OW-13).

**`GLOSSARY.md`**: rows for ticket, lane, column and "work board"; the rows the ux, compare
and web members proposed and never added (K-8).

## 8. Questions for the owner

The Owner column of the board, in short: the downloads for the DD-WRT side-by-side (OW-1)
and for the drop-in (OW-2); the base under a flashed image (O29); HTTPS on a Raspberry Pi 4
(OW-3); installing cargo-deny and cargo-audit (OW-4); may wick act alone on a dead uplink
(O19); NAT66 (O23); the contact in SECURITY.md (OW-5); rewriting git history (OW-6); enabling
the service units on the board (OW-7); cleaning the board (OW-8); 80 MHz (OW-9); what "relay"
means (OW-10). Added by me: who holds the release key (OW-11); an OpenVPN client (OW-12);
which "not planned" decisions open again (OW-13); the query log (OW-14).

## 9. Seen while checking (new, small)

- **K-3.** The Uplink page's port card offers `vethfa59ed0`, a container's pipe, beside the
  two cable ports. The This board page leaves such pipes out.
- **K-7.** 26 lines in 13 documents say 28 jobs; some are history and could say so.
- The gate's numbers differ by where they are read: the brief gives 1,717 tests and
  7,641,608 bytes for the commit before `2ee50c7`; the lead's note for the departments gives
  1,771 and 7,738,472 at `2ee50c7`. The baseline row uses the second and names the first.
- wickd's own answer times and `/api/wickd` are not on `dev/firmware` yet (404): they are in
  the web lane.

## 10. Not filed, and why

- The lead's own tooling note (a preview wrapper that cannot open the debug build): not a
  product item.
- A recording from a real Raspberry Pi, a 32-bit build and the TLS note on the Admin access
  page: parts of F-57, behind OW-3 and OW-2.
- A fuzzer and a soak tool that can also be pointed at DD-WRT: parts of PC-5.
- S-3 and S-4 of the shield member: decisions already followed (presets stay in the
  gatekeeper; counting stays off until turned on).

## 11. Gates

`scripts/check.sh` was not run. This branch changes three Markdown files under `docs/board/`
and `docs/judging/` (`git diff --stat 2ee50c7..HEAD`). No Rust file, no fixture, no layout
and no document the program embeds (`docs/manual/`, `GLOSSARY.md`) changed, and no test reads
either folder (searched). The board binary is the same as at `2ee50c7`: 7,738,472 bytes by
the lead's gate.

What did run: the two checking scripts of section 3, kept in the planner's scratch folder
(`scratchpad/board/plan/tools/`): `check_features.py` (334 rows, 0 problems) and
`check_board.py` (200 rows, 0 problems: no id twice, every ticket the catalogue names has a
row, every Ready ticket is in a lane).

---

# Second pass: round 4 so far, and the architect's designs

Same day, `dev/firmware` at `c16fc7f` (fast-forwarded three times while working, as the black
box department and the critic filed). The first pass above stays as it was written; where a
number differs, this part is the newer one.

## 12. What changed

| Asked | Done |
|---|---|
| Every NET, SEC, DOC, UI, ARCH ticket in a column; then BB and UX too | 114 tickets of seven departments, each with a row: id, title, severity, size, lane, waits for, source. "Same root as" is in the last cell where two are one fix |
| The six lanes running now, as they are | Doing holds 91 tickets in six lanes (shield, lifecycle, firewall, wifi, docs, ux), in the lead's order, with their branches and files |
| Split "door" | Three lanes that share no file: door, flow, steady (section 13) |
| The next free places | machine, install, health, import checked for collisions; four corrections (section 13) |
| Wave 2 from the architect | Its 31 stories are tickets, in its order (section 14) |
| Its proposed decisions | Six are owner questions; fourteen are in one table, "waits for the lead's number" |
| `features.md` where a "built" was only partly there | Eleven rows corrected, twelve added, eight changed by the designs; every count redone |
| The counting script | `scripts/board-count.py`, standard library only |
| Round 4's rows | Filled; RUN's cells are empty and the page says the round is not finished |

Read for this pass: the six issue files in full (NET, SEC, BB) or by their tables, "Where"
lines, smallest fixes and known lists (DOC, UI, UX, ARCH); `swarm-architect.md` sections 0, 1.2
to 1.8, 2.2 to 2.8, 3, 4.1 to 4.4, 4.6 to 4.8, 5, 6, 7, 8; the new rows of
`architecture.md` (A154 to A160, O30 to O32). In the code, only to place tickets by file:
`server/src/main.rs` (its outline), `guard.rs`, `pages.rs`, `steady.rs`, `backups.rs`,
`text.rs`, `core/src/field.rs`, `parameter.rs`.

## 13. The lanes I made, and what I corrected

**Three lanes from "door".** The file that stood in the way of a clean split is
`server/src/main.rs`: it holds wickd's own state, every command's start, the server's builder
and the route table (the architect's ARCH-9 says the same of it). It goes to one lane, steady.

| Lane | Tickets | Files |
|---|---|---|
| steady | BB-1, BB-4, BB-5, BB-6, BB-7; RQ-M5's line in `main.rs`; RUN's when they come | `server/src/steady.rs`, `main.rs`, `web_tests.rs`, `load.rs`, `server/examples/load.rs` |
| door | BB-H1, BB-2, K-1, BB-3 with SEC-8, BB-M5 with RQ-L4, BB-9, BB-12, K-35, BB-L2, BB-L3, BB-L4 (the refusals), BB-L5, BB-L7, BB-L9, K-27 | `server/src/guard.rs`, `account.rs`, `mcp.rs`, `api.rs`, `tls.rs`, `auto_check.rs`; `packages/router/src/journal.rs` |
| flow | UI-2 with BB-10 and BB-L10, BB-M4, RQ-M5 (the pages), UI-11 with BB-8, UI-5, UI-6, the backup part of UI-4 and LN-6, BB-L4 (a wrong page address) | `server/src/pages.rs`, `backups.rs`; `jobs/backup/` |

Where the old research tickets went: BB-M3 to pages (the cut is in `text.rs`); BB-M4 to flow;
BB-M5 to door; BB-L2, L3, L5, L7, L9 to door; BB-L4 split in two; BB-L10 to flow (its Apply
item is UI-2; its Content-Length item is fixed); BB-M2, BB-L1, L6, L8 to pages.

**My choice for the two extra places** (the lead runs up to eight while Highs wait): steady
seventh, because BB-1 is this round's only black-box High, the lane is five tickets, and RUN's
findings will land in it; door eighth, for BB-H1. Flow waits for the lifecycle lane, whose
typed last undo and in-flight state its first tickets read. If UI-2 is wanted before BB-H1,
flow can take the eighth place and start with UI-2 and BB-10 alone.

**Corrections to the lead's cut of the next places:**

1. *machine and flow collide in `jobs/backup/`.* The third part of UI-4 (the backup job reads a
   fixed folder) is one line there, and it is the same root as half of LN-6. Both go to flow.
2. *install collides with docs and steady.* Its README section is the docs lane's file and its
   one line in `main.rs` is steady's. It starts after the docs lane merges. It must also heed
   DOC-2: the first guard cuts off SSH on a machine with no home bridge.
3. *health meets ux and ARCH-2.* NET-3's new kind on the timeline is drawn in `pictures.rs`,
   which the ux lane holds for now; and ARCH-2 moves the code NET-3 changes, so health merges
   first. UI-17 went to this lane (it takes `jobs/devices/`, which nobody else holds).
4. *import meets flow.* BB-11's sentence is in `backups.rs`: one handed line.

No two lanes on the board own the same file. Five lines are handed between lanes; each is
named in "Lanes and order".

## 14. Wave 2, as the architect designed it

First ARCH-1 (its N1), then ARCH-4, then ARCH-2 (its M0), one at a time. Then four lanes:

| Lane | Order | What moved from my first pass |
|---|---|---|
| networks | UI-18; F-67, F-6, F-3, F-8 side by side; ARCH-6, then F-7 with UI-3. After the owner's O25: F-68, then F-69, F-70, F-71; then NW3-01, F-9 | was "subnets". Two tracks now; name lookup, the pool and IPv6 are behind O25 |
| anywhere network | NET-6; ARCH-5; F-29 beside F-26, F-28, F-72, F-25; F-73; F-74; F-27 | was "tailscale". A job of its own, out of the tunnel; Serve, Funnel and its SSH are not built |
| relay | F-1 beside F-37; then F-75, F-38, F-76, F-77 | no relay job: a place in the layouts; the finder is the one new job; the uplink's files came from my links lane |
| monitor | O32 and O7; F-51 beside F-78; F-46; F-79; F-47; F-81; F-80 last | was "observability". A module first; the numbers door is planned now; long history stays off the router |

Sixteen new feature tickets (F-67 to F-82) carry stories and gaps that had none: N2, N6 to N9,
T3's helper, T4, T5, R2, R5, R6, M3, M5, M8, NET-17 and UI-17. F-42 moved to Won't do. O25,
O30, O31 and O32 keep the architecture's ids (my OW-3 and K-29 are retired into them).

## 15. Owner questions added

From the architect's section 8, its advice as the first choice: OW-15 (Tailscale a job of its
own, called the "Anywhere network"), OW-16 (may wick turn Tailscale off), O25 (a name and
address server per network; moved here from the Backlog), OW-17 (each device's history), OW-18
(news leaving the router by itself), OW-19 (a recipe with a Keep per job, or one plan across
jobs), OW-20 (access point mode; the architect gives no advice), OW-21 (the recordings only the
owner can make). OW-10 (what "relay" means) now carries both readings: the architect's, the
Wi-Fi relay, first; mine, the Tailscale kinds, second. Nothing waits for it any more.

## 16. What I could not place, or placed with doubt

1. **K-33 and K-34.** Two things the documents department saw in passing and did not verify:
   a raw terminal colour code in a system-log line, and Address sharing saying the connection
   tracker is "not loaded" while Usage counts its entries. In the Backlog with no lane until a
   department confirms them.
2. **NET-6.** Placed where the lead said (the lane that owns `jobs/tunnel/`), which makes a
   Medium bug wait for wave 2. The machine lane could take `wireguard_nm.rs` in wave 1.
3. **My K tickets in the ux lane's files** (K-14 to K-19, K-24, K-36) and **K-32** in the docs
   lane's. The lead's lists for those lanes do not name them, so they are "second round".
4. **Four features with no story in the design**: a network map (F-5), when a device joined
   and left (F-48), pages that change while you watch (F-52), what a device talks to (F-49).
   They sit in the monitor lane's Backlog. F-52 was the old plan's wave C "live".
5. **O26** (three jobs read the registry): the architect names it as known and gives it no
   story.
6. **BB-7** may not be fixable where wickd's own code runs: a chunk's declared size is read by
   the web framework. The steady lane should say so if that is what it finds.
7. **Severity of the gaps tied to features** (NET-15, NET-16, NET-17, UI-3, UI-17): each has
   its own row with the department's severity, and the feature ticket has its tier. Two rows,
   one fix, marked "same root as".
8. **Whether a design changes a state before the lead numbers its decision.** I followed the
   lead's instruction to follow the architect: what the designs plan reads "missing", and what
   they refuse reads "not planned". If the lead numbers a P-decision differently, the row
   follows.

## 17. Counts after the second pass

`python3 -I scripts/board-count.py` at `c16fc7f`:

| Column | Tickets | High | Medium | Low | With a tier |
|---|---|---|---|---|---|
| Owner | 31 ids in 29 questions | | | | |
| Doing | 91 | 15 | 35 | 35 | 6 |
| Testing | 3 | 1 | 1 | 1 | |
| Ready | 76 | 3 | 15 | 52 | 6 |
| Backlog | 125 | 1 | 14 | 28 | 82 |
| Open (the four above but Testing) | 323 | 19 | 64 | 115 | 94 |
| Done | 20 | | | | |
| Won't do | 3 | | | | |

Nothing Critical is open. Features: 157 built, 46 partly, 87 missing, 41 not planned, 2 out of
reach, of 333. Sub networks 12 built of 28 rows; Tailscale 7 of 22; ad block 10 of 21; relays
5 of 23; monitoring and observability 22 of 45.

## 18. The script, and the gate

`scripts/board-count.py` reads `docs/board/README.md`, `features.md` and `issues/*.md` and
prints every table of "Round metrics". It exits 1 on a doubled id, a filed ticket with no row,
a Ready ticket with no lane, a severity that differs from the issue file's, a feature ticket
the board does not hold, and a partly or missing feature with no ticket. Tried on a scratch
copy with six planted mistakes: six problems, exit 1. On the tree: no problems, exit 0.

`scripts/check.sh` was not run: this pass adds one Python file that no gate step runs, and
changes Markdown under `docs/board/` and `docs/judging/` only. Its new step 0b was run by hand
(`git grep` for a path under a home folder, untracked files included): none.

---

# Third part of the second pass: RUN, the lead's server lanes, the owner's bar

`dev/firmware` at `8437f28`. Round 4's testing is complete: 125 tickets from eight departments
(none Critical, 18 High, 50 Medium, 57 Low). Sections 13 and 17 above are older than this
part: where they differ, this part holds.

## 19. What changed

| Asked | Done |
|---|---|
| RUN's 11 tickets | Each has a row, in the lane the lead gave it. RUN-3 is the same root as BB-1; RUN-1 is of one family with BB-M5 and RQ-L4; RUN-2 touches decision A159 |
| The lead's cut of the server lanes | Doing holds nine lanes. My three-lane split of section 13 is replaced by the lead's: steady, door and flow as cut, with their branches and files. Flow took the import lane's tickets; there is no import lane |
| The owner's bar | One paragraph in "How this board works" with the words and the scale; a table "Scores by area" in "Round metrics", with every department's score, its parts and its shortest list to 9.5 |
| The three epics | F-83 the state view, F-84 the two memory scenarios, F-85 the code rule; each waits for the architect's second designs. Three rows in `features.md` (11.53, 12.27, 12.28) |
| The space study | OW-22 in the Owner column; F-84 and the sizes in RUN-1, F-47 and S-1 wait on the owner's budgets |
| What no ticket covered | A section "Round 5's scope". Work became tickets: K-38, K-39, K-40, F-86, and DOC-21 (which was my K-32). What only the board can show is under "With the owner" |

## 20. Where the lead's lanes meet

No two lanes own the same file. Thirteen tickets meet another lane's file in one line or one
function; they are in a table in "Lanes and order". The ones a builder will meet first:

- RUN-2 (door) changes the chain check, which is in `pages.rs` (flow).
- BB-8 (door) spends the login token, in the login handler in `pages.rs` (flow).
- BB-M3 (door): the cut is in `text.rs`, which no running lane holds.
- UI-2's countdown (flow) is a constant in `html.rs` (ux).
- UI-11 (flow) needs the redirect in `guard.rs` (door).
- RUN-7 (steady): the Status page's handler is in `pages.rs` (flow).
- UI-4 (machine, next): its backup third is in `jobs/backup/` (flow).

## 21. The features score, and why

**6.0 of 10.** By the board's scale, 6 is "it works for the careful, Highs are open". I counted
a feature nearly everyone expects as a High when it is missing or only partly there. Of 60
such features, 39 are built, 12 partly and 7 missing: nineteen Highs.

The shortest list that closes them. Running now: F-32, UI-1, S-2, F-10 with NET-14, UI-8,
DOC-1 with DOC-21. Next: F-55, F-35, NW3-01, F-7 with UI-3 and F-86, F-14, F-46, F-56, F-84.
Behind the owner or a board: F-11, F-57, F-58, F-59. That gives about 8. For 9.5 the common
power user's rows must follow, first in the five named areas (wave 2).

What no ticket covers in this area: nobody has read the catalogue but its writer; its names
for Pi-hole, AdGuard Home, UniFi and pfSense are from memory; and whether devices on a second
network show on the Devices page could not be seen on the simulated board.

## 22. Counts now

`python3 -I scripts/board-count.py` at `8437f28`:

| Column | Tickets | High | Medium | Low | With a tier |
|---|---|---|---|---|---|
| Owner | 32 ids | | | | |
| Doing | 138 | 21 | 47 | 64 | 6 |
| Testing | 3 | 1 | 1 | 1 | |
| Ready | 45 | 0 | 8 | 31 | 6 |
| Backlog | 128 | 1 | 14 | 27 | 86 |
| Open (the four above but Testing) | 343 | 22 | 69 | 122 | 98 |
| Done | 20 | | | | |
| Won't do | 3 | | | | |

Nothing Critical is open. Features: 155 built, 49 partly, 90 missing, 41 not planned, 2 out of
reach, of 337.

## 23. What I could not place, or placed with doubt (after this part)

1. **K-33 and K-34**: two things the documents department saw in passing and did not verify.
   No lane until a department confirms them.
2. **NET-6**: in the anywhere network lane, as the lead said; a Medium bug that waits for wave
   2 unless the machine lane takes `wireguard_nm.rs`.
3. **The second rounds**: my K tickets in the ux lane's files (K-14 to K-19, K-24, K-36), K-39
   (docs), K-35 and K-38 (door), K-40 (steady). The lead's lists for those lanes do not name
   them.
4. **F-83, F-84, F-85** have no lane: they wait for the architect's second designs.
5. **DOC-21's severity** is mine (Medium); the lead filed it with the builder, and it is not
   in the issue file, so the script does not count it among the round's 125.
6. **RQ-H2, RQ-M4, RQ-L5** stay in Testing. RUN measured the fix and filed the busy case as
   RUN-2. Moving them to Done is the lead's word.
7. **Four features with no story in any design**: F-5, F-48, F-49, F-52.
8. **Code structure has no score yet**, so the board cannot say that area's shortest list.

## 24. The gate

`scripts/check.sh` was not run: Markdown under `docs/board/` and `docs/judging/` changed, and
`scripts/board-count.py` (already committed) did not. Step 0b by hand: no path under a home
folder in any tracked or new file. `scripts/board-count.py`: no problems, exit 0.
