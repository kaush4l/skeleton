# The plan: what runs now, what waits, and where every feature stands

One page for the whole project. It says which work runs **side by side** (parallel lanes, each
in its own worktree and branch), which work must **wait** for other work (sequential waves),
and how far each feature the owner asked for has come. Per-job detail lives in
[parity.md](parity.md); decisions live in [architecture.md](architecture.md); each member's
own record lives in [judging/](judging/). Updated by the lead at every merge.

Last update: 2026-12-01, `dev/firmware` after the steady lane's first part (`5a93cf5`). The gate at
the ARCH-1 merge before it (`7c66ae7`): 2,072 tests pass, the board binary is 8,340,440 of
12,000,000 bytes (A153). Tickets live on the board
([board/README.md](board/README.md)); this page keeps the waves and the feature tracker.

## How work is split

- **Parallel** when the pieces touch different files. Each lane owns its files; shared files
  (`registry.rs`, `jobs/mod.rs`, `programs/mod.rs`, `simulated.rs`, the layout JSON files,
  `parity.md`, `GLOSSARY.md`, the fixtures README) take only *added* lines. A lane that needs
  another lane's file writes the need in its record instead.
- **Sequential** when one piece changes what another builds on: merges, anything that renames
  across the code, and anything that needs the board or the owner.
- **Every merge** runs `scripts/check.sh` (format, lints as errors, every test, the board build
  under its 12,000,000-byte budget) before the next one starts.

## Wave A: done (parallel lanes, all merged)

Learn (kids' course, `docs/learn/`), ui (`/concepts`, every option, metrics), engineer
(`docs/engineering/`, the concept test), wifi (channel planner, survey), compare
(`docs/comparison/dd-wrt.md`), look (DD-WRT and LuCI skins, A149, A150), shield (ad block
catalogue, known-bad addresses, hardening presets), research (standards, quality, black-box
reports), ux (two rounds), dropin (`/import/dd-wrt` and the MCP tool `import_dd_wrt`;
[dropin/dd-wrt.md](dropin/dd-wrt.md)), monitor (p50/p95/p99, drops, timeline, auto check, A151,
A152), board (board facts, the This board job, [boards/raspberry-pi.md](boards/raspberry-pi.md),
A154 to A156) and web (limits, panics caught, wickd's own answer times, soak, A157 to A159). Each
worked in its own worktree and branch and was merged alone, with the gate after it; each one's
record is in [judging/](judging/).

## Now: the board's rounds (parallel)

The owner, 2026-12-01: "Use jira board style of passing work to complete a task, pass them in
parallel to the testing for different departments, they add issues and we clean the backlog. We
include every possible feature any user can expect. A sub network, tailscale, ad block, relay and
even monitoring and observability." And: "Nothing below a 9.5/10 in each area."

| Role | Runs on | What it delivers |
|---|---|---|
| architect | Claude Fable 5.2 | two sets of designs ([swarm-architect](judging/swarm-architect.md), [swarm-architect-2](judging/swarm-architect-2.md)): networks, the anywhere network, relays, the monitor; the state view, the two memory profiles, the code rule (`ARCH` tickets) |
| planner | Claude Fable 5.2 | every feature a user can expect against what is built ([board/features.md](board/features.md), `F` tickets); every finding as a ticket; lanes that run side by side |
| critic | Claude Fable 5.2 | the look, scored after each ux round (`UX` tickets) |
| test departments | Claude Opus 5.5 | networking (`NET`), security (`SEC`), documents (`DOC`), use (`UI`), black box (`BB`), stability (`RUN`) |
| builders | Claude Opus 5.5 | one lane each, in its own worktree: the Ready tickets of the files it owns |

A ticket moves Backlog → Ready → Doing → Testing → Done; what waits for the owner has its own
column. After each testing round the lead reports that round's numbers, and every department
scores its area out of 10. The rounds go on until no area is under 9.5.

**Round 4** (on `2ee50c7` and `7db7acf`): 125 tickets, none Critical, 18 High. Scores: security
8.4, black box 7.0, code structure 7.0, networking 6.5, documents 6.5, use 6.5, stability 6.0,
the look 5.5.

**Wave 1 of the fixes**, merged one lane at a time with the gate after each: docs, firewall,
lifecycle, shield (two passes), wifi, flow, door, steady, health, structure (the code rule as a
gate test), machine, rest (what the server lanes left), install (`wickd install`), pages (first
half), links (public names, security fixes by themselves), ux (the look's third round) and joins
(what the merged lanes asked of each other). **In work now**: the planner's third pass over the
board. **Round 5** (on `16ff8a0`, all seven departments on one build): 170 tickets checked again by
their own steps: 130 fixed, 30 fixed in part, 6 not fixed, 3 that only the board can show, and
one not in that build. 79 new tickets: 7 High, 30 Medium, 42 Low. Scores: stability 8.3 (it was
6.0), networking 7.8 (6.5), security 7.6 (8.4: one new High in root's code, SEC-9), documents 7.5
(6.5), black box 7.4 (7.0), use 7.2 (6.5), the look 7.0 (5.5). Four of the seven new Highs are
mended and merged (SEC-9, BB-13, DOC-22, DOC-23); the look's three are open (UX-26 to UX-28),
and so is the guided path (UI-3), which is wave 2's.

**Wave 2 of the fixes**, one lane at a time with the gate after each: documents, shield,
security, lifecycle (its first part: one answer per question, ARCH-17), ST-1 (the state view's
declaration), ARCH-1 (one module finds the inside networks), steady (its first part). **In work
now**: lifecycle and steady (their second parts: ARCH-3, ARCH-13), roads, install (a held first
guard must stay held across a reboot; `wickd uninstall`), pages, and the planner's fourth pass.

**The hosting study** (the owner, 2026-12-01: "a router with a space and hosting, we can write
the base infrastructure to host personal stuff, because they can connect to this using their
own tailscale or their personal mesh. We also want to include a study on that."; A164) is
written: [research/hosting.md](research/hosting.md), with its two research parts
([hosting-field.md](research/hosting-field.md), [hosting-load.md](research/hosting-load.md)) and
the design a builder follows ([swarm-architect-3](judging/swarm-architect-3.md)). By its
estimates routing alone takes 30 to 120 MB. What is hosted lives in walled rooms whose walls the
root helper checks, the store is always a file system of its own, and nobody reaches a room
until the owner says who. Fifteen choices (H1 to H15) wait for the owner, and nothing of it is
built before those answers.

**Then**, one at a time because each sweeps shared files: ARCH-1 (one module finds the inside
networks), ARCH-4 (the board in a test becomes a module), ARCH-2 (the monitor becomes a module).
**Then wave 2**, four lanes side by side: networks, the anywhere network, relays, the monitor;
with them the state view (F-83) and the two memory profiles (F-84), whose numbers the owner
chooses from the space study ([research/space.md](research/space.md)).

## Wave B: merges (sequential, lead)

One lane at a time: the merge, the gate, a look at every page, the concept index made again if
options changed, then this page and the board updated. When two lanes finish together, the one
that changes the most shared files goes first, so the later one resolves against it. A merged
ticket moves to Testing; it is Done when the department that filed it, or the lead by the ticket's
own steps, has seen it fixed.

## Wave C: after Wave B (parallel again)

| Lane | What | Why it waits |
|---|---|---|
| live | real-time pages: one server-sent-events stream that pushes a page's readings while someone watches it (a short script allowed by the content security policy, which then needs `connect-src 'self'`), and the plain refresh kept for no-script browsers | builds on monitor's history and web's limits, and touches the page frame the ux and look lanes are changing |
| install | merged in the board's round 4 (`wickd install`, F-55, A170); its second round (F-87, F-56) is on the board | not yet run on Linux or the board |
| architecture | deepening the modules the architect's review picks (`ARCH` tickets; the owner may run their own review too) | must not collide with other lanes' files |

## Wave D: the standards pass (sequential groups, after Wave C)

From [research-standards](judging/research-standards.md), [research-quality](judging/research-quality.md)
and [research-blackbox](judging/research-blackbox.md). One group at a time, because each touches
most files:

1. tests and lints: `clippy.toml` for tests, no silent `unwrap_or_default` in tests, the lint
   table (RS-02, RS-07, RS-08);
2. the documentation gate: `cargo doc` with broken links as errors, then `missing_docs` worked
   down (RS-03);
3. errors and journal writes: `FromStr`, one journal-write helper that says when it cannot write
   (RS-04, RS-05), and the black-box M and L findings;
4. memory and speed: the ruleset copies, the bounded caches and the token hash were mended in the
   board's round 4 (RQ-H3, RQ-H4, BB-H1); what is left is the two memory profiles (F-84);
5. readability last, because renames touch everything: `settings` for `s`, long lines split
   (RS-06, RS-09, RS-10).

## Wave E: with the owner (sequential, never without them)

- First apply-mode run on the board: `nft -c -f` first, the owner present.
- DD-WRT side by side in a virtual machine: the images need the owner's approval
  ([dd-wrt.md](comparison/dd-wrt.md) lists names, sources and sizes).
- A Raspberry Pi trial, when a Pi is at hand.

## Feature tracker

| Feature | State | Where |
|---|---|---|
| 29 jobs, every way and option explained (a test keeps the index equal to the code) | built | [parity.md](parity.md), [engineering/concepts.md](engineering/concepts.md) |
| Plan → apply → keep or undo, crash-safe | built; C1 (a command-only step not undone after a crash) fixed 2026-12-01 | `packages/router/src/applier.rs` |
| Concepts, options and metrics on every page | built | `/concepts`, each job page |
| Kids' networking course; engineer manual | built | [learn/](learn/), [engineering/](engineering/) |
| Wi-Fi channel planner | built; the channel map picture can now use pictures after anchors (A151) | Wireless network page |
| Ad block and known threat lists | built: eight lists with keeper and licence, a list of your own by its HTTPS address (F-31), per-device exemptions, Spamhaus DROP, six hardening presets; no list text is held in wickd's memory, a look or a plan (S-1) | Blocklist and Gatekeeper pages |
| Liquid-glass look; DD-WRT and LuCI look parity | look parity built (9 of 10 page pairs score 8 or more of 10); glass look built in three rounds (the third answered the critic's 25 tickets; round 5 scores it again) | Tabs and Side menu layouts; Simple layout |
| p99, drops, auto check | built: answer times kept an hour (and a p99 a minute for a day), drops with start and end, a timeline, the auto check by drop, button, `wickd check` and MCP `check`; a lossy link is judged apart from a slow one (NET-3), each check reports its jitter | Status and Health checks pages |
| Web server stability promise | built: named limits, a page's bug answered 500 while wickd goes on, wickd's own p50/p95/p99, static files kept and gzipped; a 30-minute soak of 1.46 M answers with none broken, on a Mac (the board's run is Wave E; memory under a crowd is O31) | Status page, `GET /api/wickd`, `server/src/steady.rs` |
| DD-WRT drop-in, settings import | settings import built (47 names plus about 23 per radio fill 54 fields in 13 jobs, one plan per job); about 80 % parity, 9 items needed for a drop-in claim; the image base is open (O29) | Backup page, `/import/dd-wrt` |
| Board facts, antennas; Raspberry Pi | built: the machine's name, each radio's bands, widths, antennas and access point limits, ports, lights, heat; known Raspberry Pi boards from a table with sources. Nothing has run on a Pi yet; TLS on a Pi 4 is open (O30) | This board page, [boards/raspberry-pi.md](boards/raspberry-pi.md) |
| Real-time pages | Wave C (live); today the live speed graph refreshes itself | `/graphs` |
| Sub networks, Tailscale as a job of its own, relays, monitoring and observability | designed by the architect; the board's wave 2 (four lanes), after ARCH-1, ARCH-4 and ARCH-2 | [swarm-architect](judging/swarm-architect.md), [board/README.md](board/README.md) |
| The state view for engineers (every table wickd keeps, and what it means) | designed: a `/state` page, `GET /api/state` and an MCP tool over 59 tables (F-83) | [swarm-architect-2](judging/swarm-architect-2.md) |
| Memory: small and roomy (about 1 GB) profiles | designed: one `profile` setting that sets 23 caps (F-84); the numbers are the owner's, from the space study | [research/space.md](research/space.md) |
| Flash-ready binary and service | built: one static arm64 binary, systemd units, and the one-step install (`wickd install` shows the plan, `--apply` takes the steps, a second run upgrades; F-55, A170). Not yet run on Linux or the board; a `.deb` and per-device images follow | `server/systemd/`, `server/src/install.rs` |
| Every line to the standard | the code rule is a gate test: nine measured numbers whose limits only move down, with a list of known exceptions that each have a ticket and that only shrinks (the count is `KNOWN` in `server/src/structure.rs`; F-85, A161 to A163); the standards pass is the board's wave 3 | `server/src/structure.rs`, [b2-structure](judging/b2-structure.md), research reports |
| Storage, and the owner's own servers and services hosted on the router, reached over their own mesh | designed (A164): add-ons in walled rooms, a store of its own, reach only by the owner's word. Fifteen choices wait for the owner, and nothing is built before the answers | [research/hosting.md](research/hosting.md), [swarm-architect-3](judging/swarm-architect-3.md) |
| C libraries where they measurably help (A144) | none linked; the wait loop in `linux.rs` is fixed in plain Rust first | [dd-wrt.md](comparison/dd-wrt.md) |

## Parity snapshot

- Against a DD-WRT full build's 46 pages: 16 fully and 19 partly done, 55 % (71 % counting only
  what wick plans to do) ([dd-wrt.md](comparison/dd-wrt.md)).
- Against the expert checklist: 80 % against DD-WRT and 80 % against OpenWrt after round 3
  ([parity.md](parity.md) 3.3).

## Flash-ready checklist

| Item | State |
|---|---|
| One static binary for arm64, under budget | done (8,340,440 of 12,000,000 bytes at `7c66ae7`); it names no home folder of its builder (SEC-17) |
| Service units (wickd, root helper, apply-kept, first guard) | done (`server/systemd/`) |
| First start is safe: observe mode, nothing changed | done |
| A plan stopped by a crash is undone at the next start | done (C1 fixed) |
| One step to install as a service | built (F-55, A170): `wickd install`, not yet run on Linux or the board; then a `.deb`, then per-device images (dropin's order) |
| Idle memory under 20 MB in real use | the three known costs are mended (RQ-H3, RQ-H4, BB-H1); not measured on the board since, and under a crowd it needs the board (RUN-4, RUN-5, O31) |
| TLS on chips without crypto instructions (Raspberry Pi 4) | proposal written (O30); the owner decides |
| Apply mode proven on a real board | Wave E (owner present) |
| Supply-chain checks in the gate (cargo-deny, cargo-audit) | owner decision: installing them |
