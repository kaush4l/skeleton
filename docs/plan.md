# The plan: what runs now, what waits, and where every feature stands

One page for the whole project. It says which work runs **side by side** (parallel lanes, each
in its own worktree and branch), which work must **wait** for other work (sequential waves),
and how far each feature the owner asked for has come. Per-job detail lives in
[parity.md](parity.md); decisions live in [architecture.md](architecture.md); each member's
own record lives in [judging/](judging/). Updated by the lead at every merge.

Last update: 2026-12-01, `dev/firmware` after the monitor merge (1,712 tests, board binary
7,631,184 of 8,000,000 bytes).

## How work is split

- **Parallel** when the pieces touch different files. Each lane owns its files; shared files
  (`registry.rs`, `jobs/mod.rs`, `programs/mod.rs`, `simulated.rs`, the layout JSON files,
  `parity.md`, `GLOSSARY.md`, the fixtures README) take only *added* lines. A lane that needs
  another lane's file writes the need in its record instead.
- **Sequential** when one piece changes what another builds on: merges, anything that renames
  across the code, and anything that needs the board or the owner.
- **Every merge** runs `scripts/check.sh` (format, lints as errors, every test, the board build
  under its 12,000,000-byte budget) before the next one starts.

## Wave A: running now (parallel)

| Lane | Branch | What it delivers | Owner's words it answers |
|---|---|---|---|
| ux builder + critic | `dev/swarm-ux` | round 1 merged (glass on unskinned pages, skins untouched); the critic reviews, the builder does round 2 | "a UX focussed group that is never satisfied" |
| web | `dev/swarm-web` | named limits, panic safety, wickd's own p99, soak test (A147); RQ-H2, RQ-M4, RQ-L5 | "actix web … a stability expectation" |
| board | `dev/swarm-board` | board facts (model, radios, antennas, ports, LEDs, temperatures), a "This board" page, `docs/boards/raspberry-pi.md`, TLS on chips without crypto instructions (proposal) | "work out of the box on raspberry … fixed items like the antenna … read them" |

Done and merged: learn (kids' course, `docs/learn/`), ui (`/concepts`, every option, metrics),
engineer (`docs/engineering/`, the concept test), wifi (channel planner, survey), compare
(`docs/comparison/dd-wrt.md`), look (DD-WRT and LuCI skins, A149, A150), shield (ad block
catalogue, known-bad addresses, hardening presets), research (standards, quality, black-box
reports), ux round 1, dropin (`/import/dd-wrt` and the MCP tool `import_dd_wrt`;
[dropin/dd-wrt.md](dropin/dd-wrt.md)), monitor (p50/p95/p99, drops, timeline, auto check, A151,
A152).

## Wave B: merges (sequential, lead)

Order chosen so the biggest shared-file changes land first and later merges resolve against
them: **web → monitor → shield → look → ux → dropin → board** when two finish together;
otherwise each merges as soon as it finishes, so conflicts stay small. After each: the gate, a crawl of every page, the concept index
regenerated if options changed, and this page updated. A UX critic (read-only, never satisfied)
reviews the ux lane's screenshots and its notes go back for more rounds before the ux merge.

## Wave C: after Wave B (parallel again)

| Lane | What | Why it waits |
|---|---|---|
| live | real-time pages: one server-sent-events stream that pushes a page's readings while someone watches it (a short script allowed by the content security policy, which then needs `connect-src 'self'`), and the plain refresh kept for no-script browsers | builds on monitor's history and web's limits, and touches the page frame the ux and look lanes are changing |
| install | flash-ready as a binary and a service: the one-step install the dropin lane proposes (units, folders, first start in observe mode), its tests | needs the dropin proposal and the board lane's Pi findings |
| architecture | deepening the modules the owner's architecture review picks (the owner starts that review) | must not collide with Wave B's merges |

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
4. memory and speed: the ruleset copies, bounded caches, the token hash (RQ-H3, RQ-H4, H1);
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
| 28 jobs, 40 ways, 247 options, every one explained | built | [parity.md](parity.md), [engineering/concepts.md](engineering/concepts.md) |
| Plan → apply → keep or undo, crash-safe | built; C1 (a command-only step not undone after a crash) fixed 2026-12-01 | `packages/router/src/applier.rs` |
| Concepts, options and metrics on every page | built | `/concepts`, each job page |
| Kids' networking course; engineer manual | built | [learn/](learn/), [engineering/](engineering/) |
| Wi-Fi channel planner | built; the channel map picture can now use pictures after anchors (A151) | Wireless network page |
| Ad block and known threat lists | built: eight lists with keeper and licence, per-device exemptions, Spamhaus DROP, six hardening presets; big lists wait on the memory work (S-1, RQ-H4) | Blocklist and Gatekeeper pages |
| Liquid-glass look; DD-WRT and LuCI look parity | look parity built (9 of 10 page pairs score 8 or more of 10); glass look round 1 built, critic rounds running | Tabs and Side menu layouts; Simple layout |
| p99, drops, auto check | built: answer times kept an hour (and a p99 a minute for a day), drops with start and end, a timeline, the auto check by drop, button, `wickd check` and MCP `check` | Status and Health checks pages |
| Web server stability promise | Wave A (web) | — |
| DD-WRT drop-in, settings import | settings import built (47 names plus about 23 per radio fill 54 fields in 13 jobs, one plan per job); about 80 % parity, 9 items needed for a drop-in claim; the image base is open (O29) | Backup page, `/import/dd-wrt` |
| Board facts, antennas; Raspberry Pi | Wave A (board) | — |
| Real-time pages | Wave C (live); today the live speed graph refreshes itself | `/graphs` |
| Flash-ready binary and service | partly: one static arm64 binary and systemd units exist; one-step install is Wave C | `server/systemd/` |
| Every line to the standard | Wave D | research reports |
| C libraries where they measurably help (A144) | none linked; the wait loop in `linux.rs` is fixed in plain Rust first | [dd-wrt.md](comparison/dd-wrt.md) |

## Parity snapshot

- Against a DD-WRT full build's 46 pages: 16 fully and 19 partly done, 55 % (71 % counting only
  what wick plans to do) ([dd-wrt.md](comparison/dd-wrt.md)).
- Against the expert checklist: 80 % against DD-WRT and 80 % against OpenWrt after round 3
  ([parity.md](parity.md) 3.3).

## Flash-ready checklist

| Item | State |
|---|---|
| One static binary for arm64, under budget | done (7,154,432 of 8,000,000 bytes at `d6cd84d`) |
| Service units (wickd, root helper, apply-kept, first guard) | done (`server/systemd/`) |
| First start is safe: observe mode, nothing changed | done |
| A plan stopped by a crash is undone at the next start | done (C1 fixed) |
| One step to install as a service | Wave C (install): `wickd install`, then a `.deb`, then per-device images (dropin's order) |
| Idle memory under 20 MB in real use | Wave D (H1, RQ-H3, RQ-H4) |
| TLS on chips without crypto instructions (Raspberry Pi 4) | Wave A proposal (board), owner decides |
| Apply mode proven on a real board | Wave E (owner present) |
| Supply-chain checks in the gate (cargo-deny, cargo-audit) | owner decision: installing them |
