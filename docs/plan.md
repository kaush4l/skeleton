# The plan: what runs now, what waits, and where every feature stands

One page for the whole project. It says which work runs **side by side** (parallel lanes, each
in its own worktree and branch), which work must **wait** for other work (sequential waves),
and how far each feature the owner asked for has come. Per-job detail lives in
[parity.md](parity.md); decisions live in [architecture.md](architecture.md); each member's
own record lives in [judging/](judging/). Updated by the lead at every merge.

Last update: 2026-12-05, `dev/firmware` at `595e1dd` (after the router-firmware session: the
target is chosen, and MIPS, init scripts, packages, signed releases, the supply-chain gate and
the round-6 fixes are merged; see "The target" and "What merged since 0c68e13" below). The
structure lane's own gate, some merges before that: 2,211 tests pass and a one-minute soak, and
the board binary was 8,555,008 of 12,000,000 bytes (A153); the arm64 base is 8,127,792 bytes
since the TLS fallback (RUN-4). Tickets live on the board ([board/README.md](board/README.md));
this page keeps the waves and the feature tracker.

## How work is split

- **Parallel** when the pieces touch different files. Each lane owns its files; shared files
  (`registry.rs`, `jobs/mod.rs`, `programs/mod.rs`, `simulated.rs`, the layout JSON files,
  `parity.md`, `GLOSSARY.md`, the fixtures README) take only *added* lines. A lane that needs
  another lane's file writes the need in its record instead.
- **Sequential** when one piece changes what another builds on: merges, anything that renames
  across the code, and anything that needs the board or the owner.
- **Every merge** runs `scripts/check.sh` (format, lints as errors, every test, the board build
  under its 12,000,000-byte budget) before the next one starts.

## The target (2026-12-05)

The owner confirmed the router wick is for: the **Xiaomi Redmi AX6S** (label RB03, also sold as
AX3200): MediaTek MT7622B (aarch64, two cores), 256 MB RAM, 128 MB NAND, two radios (2.4 GHz and
5 GHz Wi-Fi 6), running **OpenWrt `mediatek/mt7622` 25.12.6**, whose packages are `.apk`. Three
things follow:

- **aarch64 is the primary build; mipsel is secondary.** Packaging and the gate's step 4c make the
  aarch64 package first. The MIPS work (static `mipsel` wickd, 11,141,772 bytes, linked with zig,
  gate step 4b) stays as a second target for the older boards and is not the owner's router.
- **DD-WRT on this router is unconfirmed.** The owner said it might be DD-WRT; the OpenWrt page for
  the model never mentions it. Until the owner reads what is on the router (AX6S Q2 in
  [owner-questions.md](owner-questions.md)), the DD-WRT bundle stays "written, untried" and the
  way in is not chosen.
- **The 20 MB idle figure is an aim now, not a blocker.** With 256 MB the caps of
  [memory-caps.md](memory-caps.md) set C (128/256 MB) fit with room. Which set to adopt is the
  owner's (OQ-18).

The board page ([boards/xiaomi-redmi-ax6s.md](boards/xiaomi-redmi-ax6s.md)) has the hardware, the
four brick risks, serial recovery, the first-run checklist and the owner's questions; the
comparison ([comparison/openwrt-ax6s.md](comparison/openwrt-ax6s.md)) maps wick's 29 jobs onto
OpenWrt (10 run with a few extra tools, 8 in part, 11 need a way written for OpenWrt) and prices
the image (about 14.2 MiB estimated, against 10.6 MiB for OpenWrt's own). Its 13 tickets,
AX6S-1 to AX6S-13, are on the board ([board/round-6.md](board/round-6.md), "Round 6, second
pass"). Nothing of it has run on a router.

## What merged since 0c68e13 (session of 2026-12-04 and 2026-12-05)

Each lane in its own worktree, merged alone, the gate after it:

| Lane | What landed |
|---|---|
| mips | a static `mipsel` wickd linked with zig as the linker, soft float, 11,141,772 bytes; gate step 4b (`WICK_REQUIRE_MIPS=1` makes a missing zig a failure) |
| init | the service-manager seam (`programs/service_manager.rs`: systemd, OpenWrt procd, DD-WRT) and init scripts for OpenWrt (`init/openwrt/`) and DD-WRT (`init/dd-wrt/`); the scripts are read by `sh -n` and shellcheck, none has run |
| supply | `cargo deny` and `cargo audit` pass and are in the gate (`WICK_REQUIRE_SUPPLY_CHAIN=1`); `deny.toml` and `.cargo/audit.toml` |
| sign | signed releases in minisign's format (Ed25519 over BLAKE2b-512, a signed note with version and target); `wickd verify-release`, `wickd owner-check-release`, `scripts/sign-release.sh`; [release-signing.md](release-signing.md). No key is pinned yet: every release is refused (OQ-4, OQ-5) |
| study | [memory-caps.md](memory-caps.md) (what adds up; sets for 20 MB, 64 MB and 128/256 MB) and [mips-tls.md](mips-tls.md) (crypto options on MIPS) |
| hygiene | [owner-questions.md](owner-questions.md), one list; README numbers current |
| fw | NET-1 (a DHCP reply from a private server is let through before the bogon drop) and NET-2 (home IPv6 out is checked by route, not by a baked prefix) |
| relfix | SEC-5, SEC-6, SEC-7 (the release check) and RUN-2 (a certificate never starts before the build date) |
| uifix | UI-1 to UI-5 (the live note, invisible name characters, the solid nav, honest statuses, the small mends) |
| pkg | the OpenWrt `.ipk` and the DD-WRT bundle (`scripts/package.sh`, `scripts/test-package.sh`, gate step 4c); SEC-1 to SEC-4, RUN-1, RUN-5, RUN-8, NET-3 and ARCH-4 in the init scripts and packages |
| seam | ARCH-1 (in part), ARCH-2, ARCH-3, RUN-7 (the ledger's bound 72 to 48 MiB), DOC-1, RUN-3's doc (`/var` is RAM on OpenWrt and DD-WRT), OQ-17 |
| tlsrt | RUN-4: TLS picks graviola or the pure-Rust RustCrypto provider at start by the processor's features, so an APU2 or a Pi 4 runs TLS, slower; SEC-8: the helper's unit sandbox |
| ax6s | the Redmi AX6S board page and the OpenWrt comparison; tickets AX6S-1 to AX6S-13 |
| apk | the OpenWrt 25.12 `.apk` (apk v3) staged, aarch64 first; the `.apk` itself is built only where apk-tools is installed, which is an owner step on Linux |

**What remains** (no lane running on the router's own work yet):

1. **The way for OpenWrt** (AX6S-1): the Wi-Fi job drives `uci wireless` or `ubus`, not a hostapd
   of its own under systemd; the same for the 10 other jobs that drive NetworkManager or systemd.
   Nothing else on the router moves until it exists.
2. **ARCH-1's rest**: the probed manager threaded through every job (17 call sites;
   [dropin/dd-wrt.md](dropin/dd-wrt.md) 6.6), then the procd and DD-WRT `Change` beside each
   `systemctl` one.
3. **The Wi-Fi job for two radios and 160 MHz** (AX6S-2, AX6S-3, AX6S-5), the offload and WED
   section (AX6S-7), a profile for the board (AX6S-9), the guard's bridge name (AX6S-8).
4. **Where state lives on OpenWrt** (OQ-17), then the paths as one setting the installer writes.
5. **The `.apk`, the key, the image**: the `.apk` built on Linux, the release key made
   (OQ-4 to OQ-6) and the ImageBuilder run (AX6S Q1); all owner steps.
6. **Everything the router alone shows**: Wave E below.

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
(what the merged lanes asked of each other).

**Round 5** (on `16ff8a0`, all seven departments on one build): 170 tickets checked again by
their own steps: 130 fixed, 30 fixed in part, 6 not fixed, 3 that only the board can show, and
one not in that build. 79 new tickets: 7 High, 30 Medium, 42 Low. Scores: stability 8.3 (it was
6.0), networking 7.8 (6.5), security 7.6 (8.4: one new High in root's code, SEC-9), documents 7.5
(6.5), black box 7.4 (7.0), use 7.2 (6.5), the look 7.0 (5.5). Four of the seven new Highs are
mended and merged (SEC-9, BB-13, DOC-22, DOC-23). **The short look after round 5** (on
`ac55108`, two departments): security 9.3 (15 checked again, all fixed but one in part; one new
Low, SEC-18) and black box 9.0 (6 checked again; three new Lows, BB-20 to BB-22). All four are
merged since, but for what BB-21 leaves to a lower layer.

**Wave 2 of the fixes** (the board's wave 4), one lane at a time with the gate after each:
documents, shield,
security, lifecycle (one answer per question, ARCH-17; then the keeper holding the change in
flight, ARCH-3), ST-1 (the state view's declaration), ARCH-1 (one module finds the inside
networks), steady (its mends; then `Wick` out of `main.rs`, ARCH-13 with ARCH-9, wickd's own
tables, ST-4, RUN-12's two cuts and a soak in the gate), roads, install (a held first guard
stays held across a reboot; `wickd uninstall`), pages (its first part).

**Wave 3 of the fixes** (the board's wave 5), cut by file from round 5's lists: door (a login good only from where
it was made, ARCH-23), documents (124 of the course's 137 lab steps held to the lab), firewall
(a network behind a home device, NET-24), machine (the laptop's four tasks to the end, UI-21),
flow (a first reader for OpenWrt), a small lane for the blocklist and hosting (a masked unit
left alone, SEC-18), wifi (a channel chosen at start, NET-15), health (a device row's two
actions; a web check over HTTPS), the look (its part 1: the critic's three Highs, UX-26 to
UX-28), structure (rule 9 counts every way a program is started, SEC-16), bits (five small
mends in the jobs), state (the state view's page: `/state`, 31 tables) and pages (its step A:
a suggested line edited in its row; the Status page from 16.6 phone screens to 3.8). The
architect numbered what they built: decisions A187 to A206. Every High since
round 4 is merged but the guided path (UI-3), which waits for ARCH-6, the recipes and the owner.

**In work now**: the look (its part 2, with `/state` in the menu), state (its part 2: the API
and the ties), ARCH-4 (the board in a test becomes a module), and the pages builder's small
follow-up. **Round 6** runs on the head that has the look's and the state lane's part 2: 136
tickets wait in Testing now,
and [board/round-6.md](board/round-6.md) has each department's list.

**The hosting study** (the owner, 2026-12-01: "a router with a space and hosting, we can write
the base infrastructure to host personal stuff, because they can connect to this using their
own tailscale or their personal mesh. We also want to include a study on that."; A164) is
written: [research/hosting.md](research/hosting.md), with its two research parts
([hosting-field.md](research/hosting-field.md), [hosting-load.md](research/hosting-load.md)) and
the design a builder follows ([swarm-architect-3](judging/swarm-architect-3.md)). By its
estimates routing alone takes 30 to 120 MB. What is hosted lives in walled rooms whose walls the
root helper checks, the store is always a file system of its own, and nobody reaches a room
until the owner says who. The owner took every advised choice on 2026-12-01 (A207, H1 to H15
option A), and every space question's option A with it (A208, Q1 to Q9; `answers_held_most_mib`
16). Nothing of either is built yet; the board's epics are Ready in H3's order.

**Then**, in this order:

1. **ARCH-4** (the board in a test becomes a module) runs now: bits was the last lane in the
   jobs' folders. ARCH-4 changes the tests of every way, so it runs alone there.
2. **The jobs' sweep** after it: the order and names the code rule asks of every job
   (ARCH-18's rest), a job's parameters drawn by the concept (ARCH-16), "parsed at most once"
   (ARCH-17's rest), the jobs' own words the look asks for, and K-47's third part
   (`registry::find_way`, one line, with the lead's word on the shared file).
3. **The gatekeeper lists' pin** (A200, K-108): the downloaded lists fetched from an address
   checked and pinned, as every other fetch is; the small security lane, with K-103.
4. **ARCH-27**: the HTTPS check gets a size cap and reports the time to the first byte
   (health, third round).
5. **Pages, part 2, to its end**: the kinds of the view tree (K-23 with ARCH-8), the skins'
   on and off pair (K-13), and last ARCH-10, which splits `html.rs` and ends one of the
   server's two last circles.
6. **The profile setting** (A208): `profile` small or roomy (MS-1), then each cap's two
   defaults: Argon2id by profile (MS-5), the journal after RUN-1 (MS-9), block lists by
   reference (MS-10), backups 5/50 with the oldest removed by a plan (MS-11), plans and looks
   after RQ-H4 (MS-12), connections 64/512 (MS-13); the installer writes the first (MS-8).
7. **Hosting's first add-on** (A207): the Personal VPN (F-90), then the store (F-89), the room
   that streaming and the backup server need (F-88), reach (F-92) and known servers (F-91).

ARCH-6 (one way to fill another job's form, with ARCH-28 on its shape) and ARCH-2 (the monitor
as a module) follow when the pages builder leaves `pages.rs` and ARCH-4 is merged.

**Then wave 2**, lanes side by side: networks, the anywhere network, relays, the monitor, and
the two memory profiles (F-84), whose numbers the owner chose: the space study's option A
([research/space.md](research/space.md), A208); the state view's page (F-83) is merged already.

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

The first meeting with the router is the checklist in
[boards/xiaomi-redmi-ax6s.md](boards/xiaomi-redmi-ax6s.md) section 5, done in order, a failed step
stopping the list: say what is on the router; three backups of every flash partition (the
`factory` one cannot be remade); a 3.3 V serial adapter before any flash; the four brick risks,
each checked; OpenWrt installed from its own image; what OpenWrt does by itself recorded; wick
installed in observe mode only; measured (RAM at start under musl, after every page, after a
login, a crowd); and only then the first apply. Its owner questions are in
[owner-questions.md](owner-questions.md) (OQ-19 to OQ-28). The list before it:

- First apply-mode run on the board: `nft -c -f` first, the owner present.
- The OpenWrt packages on the router: the `.apk` built on a Linux machine (an owner step), the
  init scripts, the first start. None of it has run.
- The MIPS build on a MIPS board, if one is ever put in service (secondary now).
- DD-WRT side by side in a virtual machine: the images need the owner's approval
  ([dd-wrt.md](comparison/dd-wrt.md) lists names, sources and sizes). Lower priority: DD-WRT on
  this router is unconfirmed.
- A Raspberry Pi trial, when a Pi is at hand.

## Feature tracker

| Feature | State | Where |
|---|---|---|
| 29 jobs, every way and option explained (a test keeps the index equal to the code) | built | [parity.md](parity.md), [engineering/concepts.md](engineering/concepts.md) |
| Plan → apply → keep or undo, crash-safe | built; C1 (a command-only step not undone after a crash) fixed 2026-12-01 | `packages/router/src/applier.rs` |
| Concepts, options and metrics on every page | built | `/concepts`, each job page |
| Kids' networking course; engineer manual | built | [learn/](learn/), [engineering/](engineering/) |
| Wi-Fi channel planner | built; the channel map picture can now use pictures after anchors (A151); a channel can be chosen at start, never a radar channel (NET-15, in Testing; not on a radio yet) | Wireless network page |
| Ad block and known threat lists | built: eight lists with keeper and licence, a list of your own by its HTTPS address (F-31), per-device exemptions, Spamhaus DROP, six hardening presets; no list text is held in wickd's memory, a look or a plan (S-1) | Blocklist and Gatekeeper pages |
| Liquid-glass look; DD-WRT and LuCI look parity | look parity built (9 of 10 page pairs score 8 or more of 10); glass look built in three rounds (the third answered the critic's 25 tickets; round 5 scores it again) | Tabs and Side menu layouts; Simple layout |
| p99, drops, auto check | built: answer times kept an hour (and a p99 a minute for a day), drops with start and end, a timeline, the auto check by drop, button, `wickd check` and MCP `check`; a lossy link is judged apart from a slow one (NET-3), each check reports its jitter; a web check over HTTPS (F-53, in Testing) | Status and Health checks pages |
| Web server stability promise | built: named limits, a page's bug answered 500 while wickd goes on, wickd's own p50/p95/p99, static files kept and gzipped; a 30-minute soak of 1.46 M answers with none broken, on a Mac (the board's run is Wave E; memory under a crowd is O31). Since round 5: a body that never ends closes its connection, places are kept for an address that holds none, an answer nobody takes is cut after 2 s when the server is nearly full, and the gate runs a one-minute soak with three slow shapes of client (BB-13, BB-14, RUN-12, K-40) | Status page, `GET /api/wickd`, `server/src/steady.rs` |
| DD-WRT drop-in, settings import | settings import built (47 names plus about 23 per radio fill 54 fields in 13 jobs, one plan per job); about 80 % parity, 9 items needed for a drop-in claim; the image base is open (O29). A first reader for OpenWrt's `uci export` is merged; it has no page yet (F-61, K-91) | Backup page, `/import/dd-wrt`, [dropin/openwrt.md](dropin/openwrt.md) |
| Board facts, antennas; Raspberry Pi | built: the machine's name, each radio's bands, widths, antennas and access point limits, ports, lights, heat; known Raspberry Pi boards from a table with sources. Nothing has run on a Pi yet; TLS on a Pi 4 is open (O30) | This board page, [boards/raspberry-pi.md](boards/raspberry-pi.md) |
| Real-time pages | Wave C (live); today the live speed graph refreshes itself | `/graphs` |
| Sub networks, Tailscale as a job of its own, relays, monitoring and observability | designed by the architect; the board's wave 2 (four lanes), after ARCH-1, ARCH-4 and ARCH-2 | [swarm-architect](judging/swarm-architect.md), [board/README.md](board/README.md) |
| The state view for engineers (every table wickd keeps, and what it means) | the page is built (F-83; ST-1, ST-2, ST-4, ST-5, ST-6, in Testing): `/state` and `/state/<table>` list 31 tables (9 in memory, 8 on disk, 14 on the machine); `GET /api/state` and the ties are next (ST-7, ST-9); it is in no menu yet (K-106); the agent tool waits for the owner (OW-23) | [swarm-architect-2](judging/swarm-architect-2.md), `core/src/state.rs`, `server/src/state.rs` |
| Memory: small and roomy (about 1 GB) profiles | decided (A208: the space study's option A, every question): one `profile` setting that sets 23 caps (F-84; MS-1 is Ready, MS-9 to MS-13 filed); `answers_held_most_mib` is 16. A ledger now adds up wickd's memory at its caps, table by table: 61.2 MiB today, over the study's 48 MB for a small router (MS-7; the owner's OW-27) | [research/space.md](research/space.md), [b4-steady](judging/b4-steady.md) |
| Flash-ready binary and service | built: one static arm64 binary (the target is aarch64, the Redmi AX6S), systemd units, and the one-step install (`wickd install` shows the plan, `--apply` takes the steps, a second run upgrades; F-55, A170). A held first guard stays held across a reboot, with one command each way; `wickd uninstall` takes wick off again; a unit the owner masked is left alone (K-76, F-87, SEC-18). Not yet run on Linux or the board. Since 2026-12-05 also: OpenWrt procd and DD-WRT init scripts, an OpenWrt `.ipk`, an `.apk` stage (aarch64 first) and a DD-WRT bundle, all dry-run off the device in gate step 4c; none has run on a router | `server/systemd/`, `server/src/install.rs` |
| Every line to the standard | the code rule is a gate test: nine measured numbers whose limits only move down, with a list of known exceptions that each have a ticket and that only shrinks (the count is `KNOWN` in `server/src/structure.rs`: 51 rows where there were 71; F-85, A161 to A163). The server's circle of modules fell from 26 to 5, lines written twice from 500 to 356, and the rule now counts every way a program is started (SEC-16); the standards pass is the board's wave 3 | `server/src/structure.rs`, [b2-structure](judging/b2-structure.md), research reports |
| Storage, and the owner's own servers and services hosted on the router, reached over their own mesh | designed (A164): add-ons in walled rooms, a store of its own, reach only by the owner's word. Decided by the owner (A207, every option A); the epics are Ready, the Personal VPN first; nothing is built yet | [research/hosting.md](research/hosting.md), [swarm-architect-3](judging/swarm-architect-3.md) |
| Redmi AX6S as the target; OpenWrt underneath | chosen 2026-12-05 (aarch64 primary, mipsel secondary; DD-WRT on it unconfirmed). Board page and OpenWrt comparison written from the real images; nothing ran on the router. 10 of 29 jobs run on OpenWrt with a few extra tools, 8 in part, 11 need a way written; the Wi-Fi job needs a way for OpenWrt, two radios and 160 MHz (AX6S-1 to AX6S-13, all open) | [boards/xiaomi-redmi-ax6s.md](boards/xiaomi-redmi-ax6s.md), [comparison/openwrt-ax6s.md](comparison/openwrt-ax6s.md) |
| Service-manager seam and init scripts | built in part (ARCH-1): `programs/service_manager.rs` knows systemd, procd and DD-WRT and checks every service name; 17 call sites use it but always pick systemd until the probed manager is threaded through the jobs. Scripts for both written, shell-checked, never run | [dropin/dd-wrt.md](dropin/dd-wrt.md) 6.6, `init/` |
| Signed releases | built: minisign-format check (`wickd verify-release`), the owner's own check (`owner-check-release`, never a trust decision), a key file of up to four keys and a version floor (SEC-5 to SEC-7). No key is pinned, so every release is refused until the owner makes one (OQ-4 to OQ-6) | [release-signing.md](release-signing.md), `packages/router/src/release.rs` |
| Supply chain in the gate | built: `cargo deny` and `cargo audit` pass; the gate fails on a missing tool when `WICK_REQUIRE_SUPPLY_CHAIN=1`, and likewise `WICK_REQUIRE_MIPS` and `WICK_REQUIRE_SHELLCHECK` (CI sets only the first today: OQ-29) | `deny.toml`, `.cargo/audit.toml`, `scripts/check.sh` |
| TLS on every processor | built: graviola where the processor has the instructions, the pure-Rust RustCrypto provider (pre-release) otherwise, chosen at start (RUN-4); about 350 KB larger on aarch64. Not measured on a board | [mips-tls.md](mips-tls.md), `server/src/tls/crypto.rs` |
| C libraries where they measurably help (A144) | none linked; the wait loop in `linux.rs` is fixed in plain Rust first | [dd-wrt.md](comparison/dd-wrt.md) |

## Parity snapshot

- Against a DD-WRT full build's 46 pages: 16 fully and 19 partly done, 55 % (71 % counting only
  what wick plans to do) ([dd-wrt.md](comparison/dd-wrt.md)).
- Against the expert checklist: 80 % against DD-WRT and 80 % against OpenWrt after round 3
  ([parity.md](parity.md) 3.3).

## Flash-ready checklist

| Item | State |
|---|---|
| One static binary for arm64, under budget | done (8,127,792 bytes for the base after RUN-4, of 12,000,000); it names no home folder of its builder (SEC-17). A static `mipsel` base builds too (11,141,772 bytes, gate step 4b), secondary |
| Service units (wickd, root helper, apply-kept, first guard) | done (`server/systemd/`); the helper's sandbox hardened (SEC-8). procd and DD-WRT scripts written (`init/`), never run; they carry no copy of the sandbox |
| Packages for the router | OpenWrt `.ipk`, `.apk` stage (aarch64 first) and DD-WRT bundle built and dry-run off the device (gate step 4c); the `.apk` itself needs apk-tools on Linux (owner); none tried on a router |
| Releases signed and checked | the check is built (SEC-5 to SEC-7); no key yet (OQ-4, OQ-5) |
| First start is safe: observe mode, nothing changed | done |
| A plan stopped by a crash is undone at the next start | done (C1 fixed) |
| One step to install as a service | built (F-55, A170, A185): `wickd install`, with `--first-guard-on` and `--first-guard-off`, and `wickd uninstall`; not yet run on Linux or the board; then a `.deb`, then per-device images (dropin's order) |
| Idle memory under 20 MB in real use | an aim now, not a blocker: the router has 256 MB (OQ-18). The three known costs are mended (RQ-H3, RQ-H4, BB-H1); the study puts idle at caps near 14 MiB and the ledger at 45.2 MiB since `answers_held_most_mib` 16, with about 60 MiB worst case today (38 under set C) [memory-caps.md](memory-caps.md); none measured on a board (round 4's RUN-4, RUN-5, O31) |
| TLS on chips without crypto instructions (Raspberry Pi 4, APU2) | built: the RustCrypto fallback at start (RUN-4); slower, not measured. O30 and OQ-13 to OQ-15 are lower priority since the target is aarch64 |
| Apply mode proven on a real board | Wave E (owner present), on the Redmi AX6S: [the checklist](boards/xiaomi-redmi-ax6s.md) |
| Supply-chain checks in the gate (cargo-deny, cargo-audit) | done (supply lane); both pass |
