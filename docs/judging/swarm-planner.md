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

# Third pass: sixteen lanes merged, the second designs, what the builders asked, storage and hosting

Asked by the lead with `dev/firmware` at `8e71689`. While the pass ran, eight more lanes merged
(health, structure, machine, rest, install, the first half of pages, links, and ux, the last
of wave 1), the joins lane started, the lead recorded decisions A161 to A173, and the owner
put storage and hosting in scope (A164). The board was rebuilt after each of the lead's notes
and after each merge I saw, and stands at `16ff8a0`. Documents only, and one small change to
`scripts/board-count.py` (section 31). Nothing was pushed.

## 25. What changed

| Asked | Done |
|---|---|
| The lead's rows kept | The lead's 94 moved rows and its notes on the part-done ones are kept as written; what I added to a row comes after its own words. The page is rebuilt from the lead's copy by scripts, so no row of the lead's was typed again |
| Lanes merged while the pass ran | 154 tickets are in Testing: 99 after wave 1's first eight lanes (with S-1 and F-31), then NET-3, NET-4, CR-1, CR-2, ARCH-14; the machine lane's eleven; RUN-7, UI-10, BB-L7, RQ-M5 and K-44; F-55; BB-M2, BB-L6, K-20, K-12; K-4, F-35 and F-20; and the ux lane's 25 with K-65. Twelve more are merged in part and stay in Doing |
| Lanes as they run | Doing holds one: joins. Its second table holds ten tickets merged in part whose rest no running lane has; UX-1, a High, is one of them |
| The builders' records | All sixteen read: "Needs from others", "Seen" and the proposals. 34 tickets, K-41 to K-74 (three of them from the architect's second record: K-45 in part, K-56, K-57), each in the lane that holds its file. Needs the lead gave to a running lane at a merge are not tickets (the pages builder's eight), but for K-70, kept in case the lane leaves it |
| The steady builder's 411 | BB-7 is Ready in steady's second round. It waits for the lead's number for that builder's P-2, which is in the decisions table with what BB should try first |
| Pictures under the monitor's lock | K-41, Medium, Ready. `server/src/monitor.rs` is the joins lane's now, and the ticket is not on its list |
| Proposals that are work | Tickets: K-71 (the rest builder's P-2), K-72 (the links builder's P-2), F-93 (its P-3), K-69 (its P-4), F-87 (the install builder's uninstall), K-70 (the pages builder's need 8) |
| The architect's second record | Rows for ARCH-13 to ARCH-19. Seventeen stories as tickets under F-83, F-84 and F-85, with what each waits for from its build table; the six stories that are an `ARCH` ticket ride on that row. P-21 to P-31 in a table. Its section 7 as Owner questions |
| One Owner list | 44 questions in one table: the study's nine choices, wave 2's nine, three from the second designs, the hosting study's choices, sixteen older, six for later. A paragraph on top says which block work today |
| Storage and hosting (A164) | Five epics in Backlog: F-88 hosted services, F-89 storage, F-90 add-ons, F-91 known servers, F-92 reach over the owner's own tailnet or mesh. One Owner item, OW-26. A section in "Lanes and order" with the owner's words and the order. In the catalogue, five rows that read "not planned" are planned, and fourteen rows were added to section 13 |
| The order from here | Six steps in "Lanes and order", with where ARCH-13 with ARCH-9, ARCH-17 and ARCH-3 fit, and where storage and hosting comes |
| Scores | Code structure 7.0 with its five parts and its shortest list. A new column says where each area's list stands now. A table of the code rule's nine numbers, as the gate holds them |
| Round 5's scope | Who looks again at each of the 154 tickets in Testing; what round 4 could not reach; what only the board can show, with what the builders could not check |
| `features.md` | 25 features moved to built and one to partly; 44 rows say "in Testing"; every reference checked again on the running program, last on a build of `16ff8a0`; recounted |
| `scripts/board-count.py` ends with "No problems" | It does. One change to it: section 31 |

## 26. How each new ticket was checked

No builder's sentence became a ticket on its word alone, where it could be checked. "Read" is
the code in the tree; "run" is a copy of the built program with `--machine simulated --dev`.

| Ticket | Checked by |
|---|---|
| K-41 | read: `server/src/monitor.rs` `with_pictures` takes the monitor's lock, then calls `registry::picture` with the machine inside it |
| K-42 | run: Uplink's "On this page" says "The road to the internet now" three times; still so on the build of `16ff8a0` |
| K-43 | read: `dropin/dd_wrt.rs:922` still says wick cannot limit a door to some senders; `:624` says there is nothing to set for the country |
| K-44 | read at `8e71689`: `server/src/dropin.rs` printed the impact as it was. Mended since by the rest lane: in Testing |
| K-45 | read: `mcp.rs:278` "All six tools"; `helper.rs:121` |
| K-46 | run: a pasted text that is not a backup is answered with two problems under "Paste a backup" |
| K-47 | read: `pages.rs` copies the chosen layout for each view of the Status page; `chain_facts_for`; `registry.rs` `find_way` builds every job |
| K-48 | read: `registry.rs` `SHOWS_PEOPLE` |
| K-49 | read: `programs/nft.rs:249` keeps a rule's body as JSON values |
| K-50 | read: `jobs/gatekeeper/nftables.rs:567` `chains_in` |
| K-51 | not run: the shield builder's own statement of what its check does not catch |
| K-52 | read: `boot.rs:1024` and `:1041` split at the first `#[cfg(test)]`; `main.rs` has one near its top |
| K-53 | read: `GLOSSARY.md` has neither row |
| K-54 | run: in the channel map's picture, "Hotel-Staff" starts at x 85 and "Hotel-Guest" at x 75, three pixels apart in height; still so on the build of `16ff8a0` |
| K-55 | read: `jobs/wireless_network/pictures.rs:62` reads the settings file with `std::fs`, and line 35 names the machine; the structure test lists two rows for the file with "none yet" |
| K-56 | not checked beyond the architect's own reading |
| K-57 | not checked: the architect says it was not measured |
| K-58 | read: `cli.rs` has no `--people`; `account.rs` reads `people` from a form that `jobs/admin_access/mod.rs` draws without it; `main.rs:302` says so in a comment |
| K-59 | run: on the build of `16ff8a0` the timeline says "slow or lossy", and the Status card still says "slowdowns (answers took much longer than usual)" |
| K-60 | read: `jobs/health_checks/mod.rs:1183` `utc_now` reads the clock; called from `server/src/health.rs` |
| K-61, K-62 | the structure builder's own statements; `core/src/declare.rs` is in the tree |
| K-63 | read: `core/src/metric.rs` has no `Microseconds` |
| K-64 | a test that is not there: the machine builder's ask |
| K-65 | read, then run: the list was on no page; since the ux lane merged it is a line under the banners. In Testing |
| K-66 | run: a form saved unchanged plans "Check and write the name server's settings, then restart the home network" for name lookup, and "Arm 0 health check(s)" for health checks, both high impact |
| K-67 | read: no file under `docs/engineering/` or `docs/learn/` names `wickd install`; the units' comments list the commands |
| K-68 | read: `jobs/hosting/mod.rs:516` `is_an_admin_name`, and the same two lines in `jobs/name_lookup/mod.rs:630` |
| K-69, K-71, K-72, F-87, F-93 | the builders' own proposals, as the lead named them |
| K-70 | read: `jobs/backup/carry.rs:35` `PASTED_LINES_MOST` is 50,000 |
| K-73, K-74 | the ux builder's own needs; its record says what is not done and why |

One need was already done and got no ticket: the steady builder asked for `ANSWER_SEND` in
`config.rs`'s list of parameters, and it is there.

## 27. Choices of mine the lead may want to undo

- **Ids.** The stories keep the architect's own ids (ST, MS, CR), because the lead's lane
  briefs already use them. Each has its epic's tier, so six `MS` rows count as T1 tickets.
  The study's choices are rows Q1 to Q9, as the study and the architect name them; OW-22 is
  retired. The count script learned one more shape of id for this.
- **The Owner list's order.** The groups are in the order the lead gave, with the hosting
  study after the second designs' questions. Inside a group the count decides. By the count
  alone, OW-15 (12 tickets), OW-7 (10) and O25 (9) would stand above Q1 (3).
- **Two tickets left Doing though the lead's rows were to be kept.** BB-7, which the lead asked
  to be placed, and UI-16, which was never started and which nobody builds. Both are Ready.
- **Ready or Backlog.** A ticket whose only wait is the merge of a running lane is Ready, by
  the board's own words. So ARCH-1 and ARCH-17 are Ready and can start now; ARCH-13 with
  ARCH-9 is Ready and waits for the joins lane; ARCH-3, ARCH-4 and ARCH-2 stay in Backlog
  behind them.
- **ARCH-2 after ARCH-13.** Mine, not the architect's: both change `monitor.rs`, `health.rs`
  and `auto_check.rs`, and ARCH-13 with ARCH-9 makes the seam the monitor should land on.
- **ARCH-19 (MS-3) is Ready.** The architect's build table says "after MS-1"; its 2.8 and its
  section 4 say it can start now. I followed the latter two.
- **ARCH-18 moved to Ready**, first in the jobs' sweep, on the structure builder's finding that
  lines written twice stand at the gate's limit. Its four pairs are in folders no lane holds.
- **Severities that are mine**: K-41 Medium (slow work under a lock the health tick needs, of
  one family with RQ-H2; RUN has not measured it); K-58 Medium (until it lands, no agent can
  see Devices or Usage at all, so a merged feature cannot be used).
- **Tiers for storage and hosting.** The five epics and the new rows are T2, by the catalogue's
  own legend, though the owner calls them "basic expected features". Row 13.2 went from T3 to
  T2, because the owner named a streaming server among the add-ons.
- **Rows the lead did not ask for.** Four rows of section 13 beside the ten named: quotas
  (13.22), a server already at home (13.23), reach for each service and person (13.24), and a
  service kept apart from the router's own work (13.25). Each anchors an epic or the owner's
  own question. "Media to a TV" is row 13.2, which was there; no second row was made.
- **Feature 7.33 is half opened.** A164 keeps "hosting opens no door to the internet" (A86),
  so the row says: shown to the tailnet, planned; shown to the internet, still decided against.
- **Things the architect or the study wrote that a merge has since changed**, and how the
  board says them: a token is no longer hashed on every call (BB-H1), so Q3 is about one
  login; an agent no longer reads the device list through `look` without the owner's word
  (K-1), so OW-23's second choice names that word; the first block list is no longer refused,
  because the shield lane raised the default to 150,000 names, which the study's "small:
  85,000" (Q6) did not know.
- **The lead's "111 in Testing".** The board counted 99 at `8e71689` after S-1 and F-31 moved,
  with ten more merged in part. It is 154 now, with twelve in part.
- **UX-1 stays a High in Doing.** The ux lane's record and the lead's merge line both say "in
  part". The pages are four to eight times shorter; what is left is for the critic to judge
  in round 5. So two Highs are open, not one.

## 28. What I could not place, or placed with doubt

- **Six second rounds are new on this page** and have no branch: flow (K-43, K-46, F-61),
  shield (K-51, F-34), wifi (K-54, K-55, NET-15 with F-14, F-15, F-16), health (UI-17 with
  F-82, F-53), machine (K-30, K-66, K-68), links (K-69, F-93). The lead may fold them into
  other lanes. With ux merged, about a dozen second rounds can start, and ARCH-1 with them:
  more places would be wanted at once than the rule of six gives. "The order from here" says
  which two go first.
- **Tickets that sit in the joins lane's files and not on its list**: K-41 (`monitor.rs`) and
  the rests of UX-20 (`monitor.rs`) and UX-24 (`backups.rs`). They say "the lead's word", or
  that the lane holds the file.
- **The joins lane's files.** The lead named three; the page adds the files its tickets reach
  and says the lead's brief is what holds.
- **BB-L3's rest needs a design** (seven output schemas, a contract test each). No ticket
  asks the architect for it yet.
- **K-57** (the order of the locks) waits for a measurement nobody is asked to make.
- **K-61** is the structure builder's proposed story. It has a `K` id until the architect
  gives it a `CR` one, or says no.
- **K-33 and K-34** are still unverified sightings with no lane.
- **NET-17 and F-81** are one root with two rows: NET-17 is merged in part, F-81 holds what is
  left, with the health builder's design note.
- **What the hosting epics stand on** is my reading, and the table says so: the study and the
  architect's third designs replace it. F-64 (certificates, one front door) moved under
  hosting; the study may give it back to another lane.
- **Seen in the records, and not made a ticket**: a parsed ruleset changed in place is copied
  first now, which would surprise in code that is not a test (firewall; a note for review); a
  link that loses half its tests goes down and up often (health; by design today);
  `nft::Element` has no `expires` (shield; an idea, not a defect); `programs/sshd.rs` as a
  home for the SSH door's number, and `no_links::text_from` as better placed in `machine.rs`
  (structure, machine); the range rule would want a typed unit if units grow (pages); the
  units' comments in `server/systemd/` cannot change without every installed machine seeing
  an upgrade (install). For the lead: the merge commit `e9b5847` in the firewall lane has no
  Co-Authored-By line, because the builder's safety hook refused the amend; it holds
  documents only.

## 29. Changes proposed to documents that are the lead's

- `docs/architecture.md`: K-62 (A16, A17 and the sketch at line 59 name `core/src/reach.rs`;
  the types are in `core/src/declare.rs`). Numbers still owed: the architect's P-1 to P-28,
  P-30 and P-31 when each is built, and wave 1's merged proposals (docs P-1 and P-2, door P-1
  to P-6, firewall P-1 to P-3, flow P-1 and P-2, shield P-2 to P-6, steady P-1 and P-3, wifi
  P-1 to P-3), of which steady's P-1 amends A157.
- `docs/parity.md`: one line for the firewall builder's P-3 (the flood limit counts each
  sender, where firewall4 counts all together); the Status lines of door forwarding (a door
  for chosen senders), wireless network (the country, a join code, the channel map), blocklist
  (lists by address, a pause, IPv6 exemptions), gatekeeper (a cap for each home device) and
  health checks (loss, a named status, jitter), where the lead has not mended them yet.
- `docs/plan.md`: "The order from here" in the board's lanes section is what I propose for it.
- `GLOSSARY.md`: K-53.
- The builders' rules: a lane that merges `dev/firmware` runs `cargo test -p wickd structure`
  (the structure builder asks it of every lane). The board says so at the top of "Lanes and
  order", with the gate's new step 0c.

## 30. Counts at `16ff8a0`

| Column | Tickets | High | Medium | Low | With a tier | Questions |
|---|---|---|---|---|---|---|
| Owner | 44 | | | | | 44 |
| Doing | 16 | 1 | 6 | 9 | 0 | |
| Testing | 154 | 21 | 51 | 70 | 12 | |
| Ready | 64 | 0 | 8 | 45 | 11 | |
| Backlog | 145 | 1 | 9 | 35 | 100 | |
| Done | 20 | | | | | |
| Won't do | 3 | | | | | |
| Open (Owner, Backlog, Ready, Doing) | 269 | 2 | 23 | 89 | 111 | 44 |

Nothing is Critical. The two open Highs are UX-1 (Doing: merged in part) and UI-3 (Backlog:
it waits for the recipes and OW-19).

New rows in this pass: 7 `ARCH` (13 to 19), 9 `ST`, 6 `MS`, 2 `CR`, 34 `K` (41 to 74), 7 `F`
(87 to 93), 9 `Q`, 4 `OW` (23 to 26); OW-22 went. Features: 180 built, 31 partly, 103 missing,
36 not planned, 2 out of reach, of 352; of the 60 nearly everyone expects, 47 built, 5 partly,
6 missing.

## 31. The script, the program and the gate

- `scripts/board-count.py`: an id may now be `Q` and a number, and such rows are counted as
  "the space study's choices (Q)". Nothing else changed. `python3 -I scripts/board-count.py`
  exits 0 and ends with "No problems".
- The built program was not built by me. A copy of the lead's debug build was run four times
  on `127.0.0.1:8339` with `--machine simulated --dev` and settings under
  `scratchpad/board/plan/`: a build of `8e71689`, one of `eb716bf`, one that has `wickd
  install`, and one of `16ff8a0`. Each was stopped by its PID. Pages were fetched with curl;
  eight forms were posted in observe mode on the simulated machine (a bad backup paste,
  twice; a first block list, twice; four forms saved unchanged), which changes nothing
  outside the scratch folder.
- `scripts/check.sh` was not run: Markdown under `docs/board/` and `docs/judging/` changed,
  and one Python file that no gate step runs. Steps 0b and 0c by hand: no path under a home
  folder, and no marker of a merge conflict, in any tracked file.
- The board was rebuilt from the lead's own copy of the page by scratch scripts
  (`scratchpad/board/plan/tools/pass4_*.py`), so every row the lead wrote is carried by its
  id, never typed again.

---

# After the third pass: the joins lane, the cut for the next lanes, round 5's first five files

At `dev/firmware` `2fe3ce8` for the code and `2a67115` for the departments' files. The lead
asked for two things: the joins lane's states on the board, and one file to brief the next
builders (`scratchpad/board/plan/next-lanes.md`; the board's "The lanes that start now" is its
short form). While that was written, five departments filed round 5, one after another:
security, networking, documents, use, black box. Their tickets had to get rows at once:
`scripts/board-count.py` reads every file in `docs/board/issues/`, and on `dev/firmware` it
named each ticket that had no row.

## 32. What changed

- **The joins lane**: K-58, K-27, K-63, K-64, K-59, K-70 and K-68 to Testing. One place of
  RQ-M5 is left, found by the joins builder: `main.rs` counts failures by the words of
  `boot::apply_kept`. One new row from its record: K-75.
- **Found mended, by reading the code**: K-25. Every simple page starts with
  `html::bare_page_start`, which links the stylesheet by its version; the saved pages of
  `16ff8a0` agree. To Testing.
- **Round 5, 50 rows**: SEC-9 to SEC-17 (7.6), NET-18 to NET-30 (7.8), DOC-22 to DOC-32
  (7.5), UI-21 to UI-30 (7.2), BB-13 to BB-19 (7.4). Four are High: SEC-9, BB-13, DOC-22,
  DOC-23. The lead mended DOC-27 to DOC-29 the same day: those three are in Testing.
- **To Done, 102**: what the five departments saw fixed. Thirteen were fixed in part, and
  each rest has an id now, so the thirteen closed; BB-L3 keeps its own row.
- **K-51 is SEC-15**: the planner's row for the same finding went.
- **The catalogue**: seventeen rows read "seen in round 5". One state changed: trying wick
  on a laptop (14.25) is partly, not built (UI-21). Feature 5.18 (a public name) keeps "in
  Testing" and names SEC-11: by the code, the update should fail on the board.
- **The hosting study and the architect's third record landed** (`88cfc0a`) while this was
  written. OW-26 and the hosting section say so. The study's fifteen choices (H1 to H15) and
  the record's seven tickets and stories have no rows yet: that is the next pass.

## 33. The cut for the lanes that start now

Nine lanes, no file with two owners. The reasons a reader may not guess:

- **helper, shield and docs are new.** SEC-9 is a High in the root helper's checks and the
  hosting job; five of round 5's tickets are in `jobs/blocklist/`, three of them Medium;
  DOC-22 and DOC-23 are Highs in the documents.
- **BB-13, a High, goes first in steady's round**, before its small mends and before ARCH-13.
- **`pages.rs` is steady's**, not the pages lane's: ARCH-13 splits it, and K-47 is in it. So
  K-37's layout part moved to steady, and with it everything in `monitor.rs`, `backups.rs`
  and `dropin.rs` (the ux builder's needs 2, 3 and 5).
- **`look.rs` is lifecycle's**: ARCH-17 changes how the glance reads. The pages lane adds
  one method there (K-13).
- **K-11 moved to lifecycle**: the "(hidden)" rows are made in `lifecycle.rs`.
- **ARCH-1 owns fourteen job folders**, not ten: the architect's check ("no job's production
  code names the main bridge") reaches the gatekeeper, the Wi-Fi, the guest network and admin
  access too. Counted by a scratch script over production code only.
- **A moved name** is changed by the lane that moves it, in the other lanes' files, as its
  last commit. Without that rule `Wick` leaving `main.rs` is 17 hand-overs.
- **The ux builder's seventh need fits no lane that starts now** (the jobs' own paragraphs
  and tile values). It stays K-74, in the jobs' sweep.
- **ARCH-18's four pairs were measured again**: the lines moved since the architect's count.
  The brief has them as they stand at `2fe3ce8`.

## 34. Choices of mine the lead may want to undo

1. **Tickets moved to Done on a department's word**, 102 of them. The rule I used: Done when
   a round 5 department says "fixed" by the ticket's steps. A ticket with another
   department's prefix waited for that department (BB-H1 and BB-2 closed when BB filed).
2. **A ticket fixed in part closes when its rest has an id.** Thirteen did.
3. **SEC-10 is mended inside the blocklist**, not by the field kind in core that SEC-1's row
   asked for: one lane instead of three. The shield builder's P-1 reads "not taken".
4. **NET-23 is in the helper lane**, a networking ticket in a security lane: same file as
   SEC-9.
5. **K-38 moved from door's second round to steady's**: the file is `auto_check.rs`, and it
   is on security's list to 9.5.
6. **Tickets in ARCH-1's folders are Ready with "ARCH-1" in "Waits for"**, since it is about
   to run. NET-24, NET-27 and NET-30 are Backlog: each also waits for a wave 2 lane.
7. **UI-25 goes with ARCH-1**: the wrong sentence is in `jobs/admin_access/`, its folder.
8. **UI-21 is a lane of its own** (the lab, `simulated.rs` as a whole), not one of the nine.
9. **Feature 14.25 went from built to partly** on the use department's walk.
10. **The name proposed for K-73 is "Lifecycle"**: nine letters, and the page's address.
11. **Nine lanes against the rule of six.** If six, the two small ones wait and docs stops
    after its two Highs.

## 35. What I could not place, or did not check

- **Round 5's last two departments**, stability and the critic, have not filed. Each file
  needs rows before the count passes again.
- **The hosting study's choices and the third record's tickets**: no rows yet (above).
- **F-55** (installing in one step) stays in Testing though security read it and filed three
  Lows against it: nobody has run it on Linux.
- **Feature 5.18's state.** NET saw the public name work in its lab; SEC reads that on the
  board the update fails (SEC-11). It reads "built, in Testing" with both said.
- **BB-16's home**: `concept.rs` or the two jobs. The row says the builder decides.
- **The sizes of the 50 new tickets are mine**, from each ticket's "Smallest fix".
- Round 5's tickets quote lines of `16ff8a0`; one was checked and corrected (UI-25).
- Nothing was run for this part: no server, no build, no test. The code was read at
  `2fe3ce8`.

## 36. Counts at `2fe3ce8`, with five of round 5's seven files

Owner 44. Doing 9 (High 1), all merged in part. Testing 65. Ready 103. Backlog 150. Done
122. Won't do 3. Open 306: High 6 (SEC-9, BB-13, DOC-22, DOC-23; UX-1 in part; UI-3), Medium
39, Low 106, tiered 111, Owner 44. Features: 179 built, 32 partly, 103 missing of 352.
`python3 -I scripts/board-count.py` ends with "No problems".

---

# Fourth pass: round 5 whole, nine lanes merged, the hosting record, the next cut of lanes

At `dev/firmware` `2cfa9e2` for the code (`ac55108` with the lead's decisions A175 to A186).
The lead asked for six things: what the merged lanes mended, to
Testing; the critic's 25 tickets; the hosting record's tickets, stories and choices; numbers
for what builders found and no ticket held; a second brief for the lanes that start as
places free (`scratchpad/board/plan/next-lanes-2.md`); and the commit. While it was written
the stability department filed (RUN-12 to RUN-15), and three more merges landed: steady's
part 1, install's second round, roads. All are in.

## 37. What changed

- **Nine lanes merged since round 5's build**: docs, shield, security, the lifecycle's
  part 1, ST-1, ARCH-1, steady's part 1, install's second round, roads. 45 tickets are in
  Testing on the builders' records. What a record calls "in part" or "not done" stays open
  with what is left: fifteen rows in Doing with no lane for the rest, six more whose rest is
  in a lane that runs.
- **Round 5 is whole**: the critic (7.0) and stability (8.3) filed last. 79 tickets in the
  round, 145 seen fixed and in Done. 26 tickets that were fixed in part closed, each with its
  rest under a new id.
- **Two of my rows were the departments' findings and went**: K-51 (SEC-15) and K-74
  (UX-42, UX-43, UX-45).
- **The hosting record**: ARCH-20 to ARCH-26; 35 stories (RM 8, SR 9, AD 12, RC 6) under
  F-88 to F-92, all in Backlog; H1 to H15 in the Owner list, ordered by what waits on each.
  OW-26 now holds the record's five smaller questions.
- **Fourteen new rows from the builders' records**, K-76 to K-89. K-76 was a High; it is
  mended and in Testing.
- **The count script** takes `H` and a number as an id.
- **The catalogue**: 181 built, 31 partly, 104 missing of 354. An agent within limits
  (14.11) and taking wick off a machine (12.29) are built, in Testing; two rows are new
  (13.27, 13.28); each row of storage and hosting names its stories.

## 38. How the new rows were checked

| Row | How |
|---|---|
| K-76 | read in the documents builder's record and the security builder's; mended by install's second round, on the recorder and the lab. Not run: no Linux here |
| K-77 | the steady builder's P-1, and the lead's word that part 2 does it first |
| K-78 | read in the code at `69faa10`: the words are at `jobs/gatekeeper/nftables.rs:1229` and `jobs/hosting/nm_dnsmasq_curl.rs:137` |
| K-79 | from the security builder's record only. What the Schedules page says of such a line was not looked at |
| K-80 | the steady lane's commits `b6c928d` and `da46091` name both parameters: it went straight to Testing |
| K-82 | read in the code: the header still says only deSEC's file holds a user and token, and shows `--fail` |
| K-84 | read in the code: `registry.rs:303` splits at the first `#[cfg(test)]` |
| K-85 | from the black-box department's "known" list and the shield builder's P-2; not tried |
| K-86 to K-89 | from the install and roads builders' records, each with its file; not looked at in the code |
| Two needs with no row | `cli.rs` lines 136 and 196 already read as the docs and shield builders asked |

## 39. Choices of mine the lead may want to undo

1. **A ticket fixed in part closes when its rest has an id.** So UX-1, a High, is Done, and
   its rest is two Mediums (UX-38, UX-35). The critic rated them; I did not.
2. **A merged ticket whose record says "in part" stays in Doing**, not Testing: SEC-15,
   BB-15, UI-25, UI-26, ARCH-17, ARCH-1, ARCH-18, W-3, K-39, K-53, UX-46.
3. **ARCH-24 is Ready**, as the lead said, though its first step is a check on the board.
4. **ARCH-22 is in machine's round and ARCH-23 in door's**, by file.
5. **RUN-15 carries the blocklist's 10-second test too**: one ticket for tests that bound
   wall time, as the lead proposed.
6. **K-86 is Medium**: nothing on a page says the first guard is held. The rating is mine.
7. **The features score reads 6.5**: eleven gaps among the 60 features nearly everyone
   expects, where round 4 had nineteen. It is my own count, as before.
8. **The order of the next lanes** puts small job lanes above their score, because ARCH-4
   cannot start until every one of them is merged.
9. **OW-26 is kept** for the third record's five smaller questions, where OW-22 was retired
   when the space study's choices became rows.

## 40. What I could not place, or did not check

- **Fourteen Testing rows were in round 5's scope and in no department's table** (the
  board's Testing column names them). They keep their place.
- **Five needs fall in running lanes' files and are on no list** (the brief names them).
- **The page published for the owner's fifteen choices**: I have not seen it; the Owner
  list's cells are written from `docs/research/hosting.md`.
- **The sizes and tiers of the 35 stories**: the sizes are the architect's; the tier is T2
  for all, the epics' own.
- **RUN-12 against BB-14's mend**: RUN measured `16ff8a0`; whether the kept places shorten
  the 25.7 s wait is for RUN to see.
- Nothing was run for this pass: no server, no build, no test. Line numbers from a round 5
  ticket are of `16ff8a0`.

## 41. Counts at `2cfa9e2`

Owner 59. Doing 46: 31 in the three lanes that run, 15 merged in part. Testing 59 (High 6:
SEC-9, BB-13, DOC-22, DOC-23, K-76, and the web lane's RQ-H2). Ready 87 (High 3: UX-26, UX-27, UX-28). Backlog 176
(High 1: UI-3). Done 165. Won't do 3. Open 368: High 4, Medium 47, Low 114, tiered 144,
Owner 59. Without storage and hosting, 306. Features: 181 built, 31 partly, 104 missing of
354. `python3 -I scripts/board-count.py` ends with "No problems".
