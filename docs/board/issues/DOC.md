# DOC: documents department, round 4 (commit 2ee50c7)

**Verdict.** The documents are mostly accurate. Links are clean, and most named code exists. No private value is in the code or the docs. The 18 lessons get nearly every networking fact right.

But six places give a reader something they could act on wrongly:

- The gatekeeper chapter swaps two defaults. It tells the owner the router is silent to pings from the internet; it answers them.
- The Raspberry Pi page promises "out of the box" without saying two things:
  - the first guard cuts off SSH on a fresh Pi;
  - a Pi 4 or older cannot serve the pages over HTTPS.
- Two lab steps in the kids' course fail as written (lesson 15 step 2, lesson 4 step 2).
- Six documents say MCP has five tools with narrower scopes than the code gives.
- `concepts.md` and the chapters use "default" for two different things.
- Counts and sizes have drifted across about 40 places: "28 jobs", "40 ways", 1,337, 1,479 or 1,712 tests, 6.6 to 7.6 MB, the 8,000,000 budget. This includes the header of the generated, tested `concepts.md`.

The CHANGELOG misses five merged features.

Nothing here breaks a router through the code. But the gatekeeper and Pi pages would make a careful reader trust the wrong thing.

## What was covered

| Check | How | Numbers |
|---|---|---|
| Relative links and `#anchors` | script over every `.md` (GitHub slug rules, fenced code skipped) | 119 files, 256 links: **0 broken** |
| File paths named in backticks | script against `git ls-files` (suffix match) | 1,379 paths. 2 real misses; the rest are files on the router at run time (`wickd.json`, `config.txt`) |
| Functions, types, constants, keys named in backticks | script against every identifier in the code | 2,098 names. 83 not in the code: 76 are DD-WRT, kernel or library names; **7 point at wick code that is gone** (DOC-13) |
| Stale numbers | grep of counts, sizes, budgets, tests and parity across every doc outside `docs/judging` and `docs/research` | about 40 stale statements (DOC-6, DOC-7, DOC-8) |
| Glossary | rows checked against code paths; bold words in `docs/engineering` checked against the glossary; new features' words | 349 terms, 0 rows pointing at missing code, 38 bold words with no row (DOC-15) |
| Private values | script over all 421 tracked files: universally administered MACs, e-mail addresses, public IPv4 addresses, the raw recordings' values, host and network names, local paths | 0 real MACs, 0 personal e-mails, 0 values from the raw recordings, 0 owner public addresses. 2 public addresses in fixtures belong to Canonical and GitHub services. **2 private local paths** (DOC-20) |
| README, CONTRIBUTING, CHANGELOG, plan, writing-a-job | read, and their commands run where the rules allow | `wickd --help`, `wickd check` (simulated), the MCP `tools/list` and `look` curl commands, 9 routes, headers |
| Manual (`docs/manual`, 29 chapters) | script: option headings, defaults, ranges, units and way headings against `concepts.md` section 8, the code and the live `/c/<job>` form | 296 options (114 numbers) and 41 ways compared three ways. 6 chapters read in depth: board, blocklist, gatekeeper, wireless network, health checks, name lookup |
| Kids' course (`docs/learn`, 18 lessons + README) | every lab step done on the simulated program; facts checked against the RFC text | about 134 of 135 steps tried, about 64 plans proposed (none kept), about 120 facts, 52 code snippets, 98 paths. Readability: lessons 1, 6 and 9 |
| Engineer's manual (`docs/engineering`) | claims checked against the code | 30 claims, 26 hold |
| `boards/raspberry-pi.md`, `comparison/dd-wrt.md`, `dropin/dd-wrt.md` | agreement with each other and with the code; claim marks; sources spot-checked | about 80 claims; 10 sources checked, 9 fetched (all 10 say what is claimed) |
| Running program | `--machine simulated --dev` on 127.0.0.1:8333, scratch settings, stopped by PID at the end | about 230 requests, 29 job pages, 1 `wickd check` run |

## All tickets

| id | severity | kind | title |
|---|---|---|---|
| DOC-1 | High | doc | The gatekeeper chapter swaps two defaults: it says pings from the internet are off (they are answered) |
| DOC-2 | High | doc | "Out of the box on a Raspberry Pi" leaves out two things: the first guard cuts off SSH, and a Pi 4 or older has no HTTPS |
| DOC-3 | High | doc | Two lab steps in the kids' course fail as written (lesson 15 step 2, lesson 4 step 2) |
| DOC-4 | Medium | doc | "Five MCP tools" and the token scopes are wrong in six documents (the code has seven tools; `read` also runs `check`) |
| DOC-5 | Medium | doc | "Default" means two things: `concepts.md` says off where the router starts on (and the reverse) |
| DOC-6 | Medium | doc | "28 jobs", "40 ways" and "247 options" are stale in about 35 places, including the tested `concepts.md` |
| DOC-7 | Medium | doc | The binary size, its budget and the test counts are stale and disagree between pages |
| DOC-8 | Medium | doc | The README's "What is verified" is from batch 5, and the parity percentages disagree between five pages |
| DOC-9 | Medium | doc | The CHANGELOG leaves out five merged features a user will notice |
| DOC-10 | Medium | doc | Lesson 9 cites the wrong RFC sections; lesson 11 misstates the IPv6 notation |
| DOC-11 | Low | doc | Lessons 4, 5, 11 and 15 describe older pages (noise, problem count, reason, three lists) |
| DOC-12 | Low | doc | The course quotes code that changed (`read_list`, `assert_eq!(count, 28)`) |
| DOC-13 | Low | doc | Seven names in the docs point at code that is gone |
| DOC-14 | Low | doc | `writing-a-job.md` section 14 leaves out `registry::AREAS`, which the tests require |
| DOC-15 | Low | doc | The engineer's README says every bold word is in the glossary; 38 are not (borrow, move, lifetime…) |
| DOC-16 | Low | doc | `docs/plan.md` still shows the board lane running and its tracker rows stale |
| DOC-17 | Low | doc | Small contradictions in manual chapters (usage refresh 3 s vs 10 s, Wi-Fi impact, txpower command) |
| DOC-18 | Low | doc | Drop-in and comparison details: Archer C7 v2 recovery name, program counts, unmarked claims, services two vs five |
| DOC-19 | Low | doc | Lessons 1, 6 and 9 use words before defining them, and lesson 9 step 6 skips the plan names |
| DOC-20 | Low | doc | Two judging records hold a private local path that names the owner's account |

---

### DOC-1 · High · The gatekeeper chapter swaps two defaults: it says pings from the internet are off (they are answered)
- **Kind:** doc
- **Where:** `docs/manual/gatekeeper.md:516-522` (Answer pings from the internet), `:534-546` (Tunnel devices may reach home devices)
- **Seen:**
  - **Pings.** `:522` says the default is off: "a request, never stored, so it is off again after Keep". That sentence belongs to the one-shot "Download the address lists again now".
  - In the code, `answer_pings` is a stored `bool` (`packages/router/src/jobs/gatekeeper/mod.rs:257`). The first start sets it to `true` (`mod.rs:1146`). The first guard accepts echo-request (`server/systemd/first-guard.nft`, "pings, rate-limited"). The live `/c/gatekeeper` form shows it checked.
  - **Tunnel to home.** `:546` says "off in a fresh settings file; the first start sets it on (firewall4 answers pings too)". That is the pings default, pasted under the wrong heading.
  - The first start sets `tunnel_to_home: false` (`mod.rs:1148`). The same section says "Off at first" (`:538`).
- **Expected:** The chapter states what the router does. A security chapter that says the router does not answer the internet when it does breaks the trust bar.
- **To see it:**
  1. Read `gatekeeper.md:516-546`.
  2. Read `gatekeeper/mod.rs:1140-1152`.
  3. Open `/c/gatekeeper` on a fresh simulated start.
- **Smallest fix:**
  - Pings: "Default: on at the first start (as firewall4); stored."
  - Tunnel to home: "Default: off."
- **Checks when fixed:** make the concept test (or a new one) compare each chapter's "Default:" line with the first-start settings, not only with `Settings::default()`. See DOC-5.

### DOC-2 · High · "Out of the box on a Raspberry Pi" leaves out two things: the first guard cuts off SSH, and a Pi 4 or older has no HTTPS
- **Kind:** doc
- **Where:**
  - `docs/boards/raspberry-pi.md:25` ("works out of the box", not marked) and `:134-136` (install "with its two services and first guard as in the README")
  - `docs/dropin/dd-wrt.md:92-95` and `:262-266` ("a Pi 4 or 5 … takes wick as a service with today's ways")
- **Seen:**
  - **SSH.** The first guard lets in only `lo`, `br-wick` and `tailscale0` (`server/systemd/first-guard.nft:12`). A fresh Pi reaches its network through `eth0` or `wlan0` and has no `br-wick`, so once the guard starts, SSH stops answering, now and at every boot.
  - The README warns about this (`README.md:161-167`). The Pi page and the drop-in route (a) do not, and the Pi page sends readers to the README's install block, not its warning.
  - **HTTPS.** The Pi page's own table (`:21-23`) and section 6 (`:160-166`) say wickd refuses TLS on the Pi 4, 400, CM4, 3B+ and Zero 2 W. The code agrees: `server/src/tls.rs:198-209` needs neon, aes, pmull and sha2. graviola's README says the same: "excludes Raspberry PI 4 and earlier".
  - The README says the pages use HTTPS on every listener but loopback. So on those Pis the pages are reachable only on loopback or over Tailscale, never from the home network. The drop-in page names the Pi 4 as ready with today's ways.
- **Expected:** "Out of the box" holds only for a Pi 5 or CM5 that already has a `br-wick` home bridge, or with a console at hand. The pages must say that, at the step where it matters (owner: "work out of the box on raspberry").
- **To see it:**
  1. Read `raspberry-pi.md:134-136`, then `first-guard.nft:12`.
  2. Read `dropin/dd-wrt.md:262-266` beside `raspberry-pi.md:21`.
- **Smallest fix:**
  - On the Pi page: "Before you start the first guard, make the home bridge `br-wick` or use the console (README, Read this before you start the first guard)". Mark line 25 [estimated] and limit it to Pi 5 and CM5.
  - On the drop-in page: say "Pi 5" and name the TLS limit for the Pi 4.
  - Small, same page: the Bookworm advice at `:118-121` (the address pool's dnsmasq way) does not mention that this way needs the `wick-dnsmasq@.service` unit copied from the address-pool chapter (`jobs/address_pool/dnsmasq.rs:75,130`).
- **Checks when fixed:** a reader following only the Pi page on a fresh Pi OS Lite keeps SSH. A grep for "Pi 4" next to "out of the box" finds the TLS caveat.

### DOC-3 · High · Two lab steps in the kids' course fail as written (lesson 15 step 2, lesson 4 step 2)
- **Kind:** doc
- **Where:** `docs/learn/15-blocking-ads.md:92-105`; `docs/learn/04-wi-fi.md:160-164`
- **Seen:**
  - **Lesson 15 step 2:** "Turn on Use StevenBlack unified hosts … Check and show the plan. Step 1: Download StevenBlack …". On the program, `POST /c/blocklist` with `list_stevenblack=on` answers:

    > Problems: nothing was planned … The chosen lists come to about 2403 KiB of text, more than wickd may hold … (2048 KiB, Most list text held)

    Lines 92-93 ("one of the lists fits") are also wrong for StevenBlack.
  - **Lesson 4 step 2** quotes "Quietest channel this radio may use at 80 MHz: 100 (radar check …)" and asks "Why 100?". `/c/wireless-network` has no such line. Its **Best channel** card says "Stay on channel 149 at 80 MHz: it is the best this radio may use…", so the question and its answer no longer match the page.
- **Expected:** Every exercise works on the simulated machine exactly as written (the course's own promise in `docs/learn/README.md`).
- **To see it:**
  1. Start the program with `--machine simulated --dev`.
  2. Open `/c/blocklist`, turn on StevenBlack, and press Check and show the plan.
  3. Open `/c/wireless-network` and search for "Quietest".
- **Smallest fix:**
  - Lesson 15: use OISD small or Hagezi Light (each fits), or add "raise Most list text held to 4096" as a step and say why.
  - Lesson 4: rewrite step 2 around the Best channel card's answer (149) and its noise and busy columns.
- **Checks when fixed:** the step-by-step lab run (or a test that posts each lesson's forms) shows a plan where the lesson promises one.

### DOC-4 · Medium · "Five MCP tools" and the token scopes are wrong in six documents (the code has seven tools; `read` also runs `check`)
- **Kind:** doc
- **Where:**
  - `README.md:78-79` ("`read`: look; `plan`: look and propose; `apply`: all five")
  - `GLOSSARY.md:67` ("five tools (look, propose, apply, keep, undo)")
  - `docs/engineering/working.md:395`
  - `docs/learn/16-keeping-the-router-safe.md:59-60`, `docs/learn/18-changing-things-safely.md:196` ("exactly five tools") and `:289`
  - Code comment `server/src/mcp.rs:2` ("six tools")
- **Seen:** the README's own `tools/list` curl command, run against the program, answers `['look', 'check', 'propose', 'import_dd_wrt', 'apply', 'keep', 'undo']`. `scope_needed` (`server/src/mcp.rs:240-246`) gives `read` both `look` and `check`, and `plan` also `import_dd_wrt`.
- **Expected:** An owner who makes a `read` token should know that it may also run the auto check (which does work on the router; see SEC-8), and that `plan` may import DD-WRT settings.
- **To see it:** run the README's "List the tools" command with `--dev`.
- **Smallest fix:**
  - Name the seven tools and the three scopes once, in the glossary.
  - Make the other pages link to it, or quote `scope_needed`.
- **Checks when fixed:** a test that compares the tool list in `GLOSSARY.md` with `mcp.rs`'s list (the lifecycle doc already has such a test).

### DOC-5 · Medium · "Default" means two things: `concepts.md` says off where the router starts on (and the reverse)
- **Kind:** doc
- **Where:** `docs/engineering/concepts.md` section 8 (generated from `Settings::default()`), against the chapters and the running pages (the first start's settings).
- **Seen:**

| Option | concepts.md | First start: code and page | Chapter |
|---|---|---|---|
| Refuse names that point inside the home | off (`concepts.md:510`) | on (`name_lookup/mod.rs:308`) | "On by default" (`name-lookup.md:256`) |
| Let IPsec reach home devices over IPv6 | off | on (`gatekeeper/mod.rs:261`, `:1147`) | on (`gatekeeper.md:524`) |
| Priority classes | three (`concepts.md:662`) | four (`traffic_shaping/cake.rs:172`, `:181`) | names only "CAKE's default" three (`traffic-shaping.md:211-214`) |
| Protect against cable loops | off | on | "Default: off" (`home-network.md:224`) |
| Share | off | on | "Default: off" (`address-sharing.md:121`) |

  The concept test passes all of these, because it checks only that a "default" sentence exists.
- **Expected:** One meaning, written once: "the value a fresh router uses". `docs/manual/00-how-to-read.md` should say whether the first start may change it.
- **To see it:** compare `concepts.md:510` with `/c/name-lookup` on a fresh simulated start.
- **Smallest fix:**
  - Generate section 8's Default column from the first-start settings, or add a "first start" column.
  - Correct the two home-network and address-sharing lines.
- **Checks when fixed:** `every_job_way_and_option_is_explained` compares the value in each chapter's "Default:" line with the generated column.

### DOC-6 · Medium · "28 jobs", "40 ways" and "247 options" are stale in about 35 places, including the tested `concepts.md`
- **Kind:** doc
- **Where:**
  - Front-door docs: `README.md:14` and `:89`; `docs/architecture.md:68` and `:557`; `docs/writing-a-job.md:3` and `:762`; `docs/plan.md:82`; `docs/parity.md:73` and `:1252`.
  - Drop-in page: `docs/dropin/dd-wrt.md:50`, `:105` and `:306`. The work table at `:306` has no `board` row.
  - Engineer's manual:
    - `concepts.md:19` and `:21-24`: "28 jobs, 40 ways, 247 options". It also says four chapters are listed in `CHANGED_BY_OTHERS_NOW`, but that list is now empty (`every_concept_is_explained.rs:75`).
    - `engineering/README.md:73` and `:88`.
    - `ownership.md:48, 67, 186, 284, 375, 377, 418`.
    - `working.md:51, 82, 129`.
  - Course:
    - `learn/01-what-is-a-network.md:72, 85, 148, 152, 202`. The six groups at `:74-82` and the "which lesson explains which page" table in `learn/README.md:100-130` leave out **This board**.
    - `learn/18-changing-things-safely.md:192` ("28 jobs adopted").
- **Seen:**
  - The registry asserts 29 (`packages/router/src/registry.rs:193`).
  - `concepts.md` section 8 itself lists 29 jobs, 41 ways and 296 option rows (114 of them numbers).
  - The prose above the generated part is not regenerated, so the "kept true by a test" page contradicts itself.
- **Expected:** Statements about today match the code (BOARD-RULES: 29 jobs).
- **To see it:** run `grep -rn '28 jobs' --include=*.md .` outside `docs/judging`.
- **Smallest fix:**
  - Generate the coverage sentence in `concepts.md` with the sections.
  - Say "every job" elsewhere instead of a number.
  - Add This board to lesson 1's groups and to the course table.
- **Checks when fixed:** the concept test also compares the coverage line. The grep finds no "28 jobs" outside dated history.
- Partly known: the "Needs from others" in swarm-board asks to fix the count in `writing-a-job.md`. The other places are new.

### DOC-7 · Medium · The binary size, its budget and the test counts are stale and disagree between pages
- **Kind:** doc
- **Where:**
  - `docs/plan.md:9-10`: "1,712 tests, board binary 7,631,184 of 8,000,000 bytes"; `:109`: "7,154,432 of 8,000,000".
  - `README.md:89-90`: 6,647,752 bytes.
  - `docs/comparison/dd-wrt.md`:
    - `:106` and `:452`: 6,949,808 bytes against an 8,000,000 budget
    - `:350`: "the 8 MB budget"
    - `:436`: 6.9 MB
    - `:276` and `:456`: "1,479 tests (98 + 1,138 + 243)"
  - `docs/dropin/dd-wrt.md`:
    - `:68`: 6,949,472 bytes
    - `:213`: 6.95 MB and 2.69 MB with xz
    - `:225`: the Archer C7 fit is worked out from 2.7 MB compressed
  - `docs/engineering/ownership.md:436`: 6.95 MB.
- **Seen:**
  - UNDER-TEST says 7,738,472 bytes and 1,771 tests (core 116, router 1,368, concepts 5, server 282).
  - `scripts/check.sh:39-40` has `BOARD_BINARY_MOST=12000000`, `BOARD_BINARY_AIM=10000000` (A153).
  - The two DD-WRT pages also disagree with each other on the size (6,949,808 against 6,949,472).
- **Expected:** One measured number with its commit, or a sentence that says the gate checks it. Today's budget is 12,000,000 with a note above 10,000,000.
- **To see it:** grep `8,000,000|6,9[0-9]{2},|1,479|1,712` in `docs/`.
- **Smallest fix:**
  - Write "under 12,000,000 bytes (A153); measured N at <commit>" once, in the README.
  - Link to it from the other pages. Drop the 8 MB arithmetic in the drop-in flash-fit table, or mark it with its commit.
- **Checks when fixed:** the grep finds no 8,000,000 outside dated history.

### DOC-8 · Medium · The README's "What is verified" is from batch 5, and the parity percentages disagree between five pages
- **Kind:** doc
- **Where:**
  - `README.md:465-494`:
    - "Tests: 1,337 (core 83, router package 1,052, wickd 202)"
    - "all 28 job pages … 102 pages"
    - "84 % against DD-WRT, 83 % against OpenWrt (the judge: 42 % and 45 %)"
  - `docs/parity.md:9-10` and `:1207-1211`: 80 % and 80 % (the integration's count); the judge's figures are 77 % and 78 %, or 73 % and 72 % on the judge's own 145 rows.
  - `docs/dropin/dd-wrt.md:32` and `:106`: "the last independent judge said 77 %", with no word that this is on the project's 109 rows.
  - `docs/comparison/dd-wrt.md:41-42`, `:182` and `:455`: "judge 73 %".
  - `docs/plan.md:91` and `:103-104`: "about 80 %"; and "55 % of pages (71 %…)".
- **Seen:** the README section that a new reader trusts is three merges old. The judge's figure is 77 % on one page and 73 % on another, without saying the row sets differ.
- **Expected:** "Never let a page or a doc claim more than the code does" (CONTRIBUTING). One parity statement, with its row set, quoted the same way everywhere.
- **To see it:** read `README.md:465-494` beside `parity.md:1207-1211`.
- **Smallest fix:**
  - Date the README block as batch 5, or refresh it at each merge (the lead's list).
  - In the drop-in page, say "77 % on the project's 109 rows (73 % on the judge's 145)".
- **Checks when fixed:** every parity percentage outside `docs/judging` names its row set and appears in `parity.md` 3.3.

### DOC-9 · Medium · The CHANGELOG leaves out five merged features a user will notice
- **Kind:** doc
- **Where:** `CHANGELOG.md:15-52` (Swarm, 2026-12-01)
- **Seen:** the section lists the course, the engineer's manual, `/concepts`, Best channel, the DD-WRT comparison and This board. It leaves out five lanes merged since `af11ea6` (`git log --oneline af11ea6..2ee50c7`):
  - the ad block catalogue, known-bad address lists and hardening presets (`3158926`)
  - the Tabs and Side menu skins (`5528b94`)
  - the glass look, rounds 1 and 2 (`5e3ab26`, `3c6006f`)
  - the DD-WRT settings import (`/import/dd-wrt`, MCP `import_dd_wrt`, `b1b5307`)
  - the monitor: p50/p95/p99, drops, timeline, auto check, `wickd check` (`a180e92`)
- **Expected:** "Every change a user of the router would notice is written here" (`CHANGELOG.md:3`).
- **To see it:** compare the Added list with the merges.
- **Smallest fix:** add five lines with their decisions (A145, A146, A148, A149-A152).
- **Checks when fixed:** each merge commit's lane has a CHANGELOG line.

### DOC-10 · Medium · Lesson 9 cites the wrong RFC sections; lesson 11 misstates the IPv6 notation
- **Kind:** doc
- **Where:** `docs/learn/09-sharing-one-address.md:206-207`; `docs/learn/11-ipv6.md:32`
- **Seen:**
  - `:206` cites "RFC 3022, section 3 (3.1 Basic NAT, 3.2 NAPT)". In RFC 3022, section 2.1 is "Overview of Basic NAT", 2.2 is "Overview of NAPT", and section 3 is "Translation phases of a session" (3.1 Address binding).
  - `:207` cites "RFC 2663, section 4.1.1" for static address assignment. That is section 3.1.1 ("Static Address assignment"); 4.1.1 is Basic NAT.
  - `11-ipv6.md:32` says "eight groups of four hexadecimal digits". RFC 4291 section 2.2 allows one to four digits per group (leading zeros may be dropped), and the lesson's own example on the next line writes `0`.
- **Expected:** The "For grown-ups" sources are exact (the course's promise to experts).
- **To see it:** check the section headings of RFC 3022 and RFC 2663 on rfc-editor.org.
- **Smallest fix:**
  - "RFC 3022 section 2 (2.1, 2.2)"; "RFC 2663 section 3.1.1".
  - "up to four hexadecimal digits each".
- **Checks when fixed:** re-read against the RFC headings.

### DOC-11 · Low · Lessons 4, 5, 11 and 15 describe older pages (noise, problem count, reason, three lists)
- **Kind:** doc
- **Where and seen:**
  - **Noise.** `04-wi-fi.md:124` says "wick shows signal; it does not read the noise yet", and `:267` says it does not read the noise or how busy each channel is. The page now shows "Background noise -111 dBm", "Air busy on this channel 2.6 %", and noise and busy columns in Best channel.
  - **Three lists.** `15-blocking-ads.md:73` and `:98` say the Lists table shows three lists. It shows eight.
  - **Problem count.** `05-addresses.md:107-111` expects one problem, then two. The page shows two, then three: each time it adds "The address pool gives fixed addresses outside …".
  - **Reason.** `11-ipv6.md:120-121` gives the reason for "not yet" as the gatekeeper's rules. The page says "The uplink has no IPv6 road to the internet now".
- **Expected:** Lab text matches the page a child is looking at.
- **To see it:** open `/c/wireless-network`, `/c/blocklist`, `/c/address-pool` and `/c/ipv6` and follow the steps.
- **Smallest fix:** update the four passages.
- **Checks when fixed:** a lab re-run.

### DOC-12 · Low · The course quotes code that changed (`read_list`, `assert_eq!(count, 28)`)
- **Kind:** doc
- **Where:** `docs/learn/15-blocking-ads.md:148-156`; `docs/learn/01-what-is-a-network.md:148`
- **Seen:**
  - **`read_list`.** The lesson quotes `let words: Vec<&str> = …` and the slice patterns `[first, rest @ ..]` and `[one] =>`. The function at `packages/router/src/jobs/blocklist/mod.rs:616` was rewritten without them.
  - **The count.** Lesson 1 quotes `assert_eq!(count, 28);`. The code says 29 (`registry.rs:193`).
  - The other 50 snippets match their files.
- **Expected:** A child who opens the file finds the lines.
- **To see it:** open both files.
- **Smallest fix:** re-quote both snippets, or quote with `include_str!` markers that a test checks, as `docs/lifecycle.md` does.
- **Checks when fixed:** a test that each fenced Rust block in `docs/learn` appears in the file it names.

### DOC-13 · Low · Seven names in the docs point at code that is gone
- **Kind:** doc
- **Where and seen:**
  - `docs/architecture.md:416` (A67) and `:423` (A74) name `packages/router/src/jobs/address_pool/handover.rs`. That file is gone; only `handover_tests.rs` and the halves in `nm_shared.rs` and `dnsmasq.rs` remain (A116).
  - `docs/architecture.md:386` names `jobs/gatekeeper/nftables.rs` `FAIL_CLOSED`: no such name in the code.
  - `docs/architecture.md:393` and `:443` name `server/src/helper.rs` `services_problem`: no such function. The checks now live in `server/src/helper_content.rs`.
  - `docs/writing-a-job.md:358` names `DNSMASQ_RUNS`: no such constant.
  - `docs/manual/gatekeeper.md:669` gives the expert key `list_spamhaus_dropv6_v6`. The key is `known_spamhaus_dropv6` (`jobs/gatekeeper/known.rs:67`).
  - `docs/engineering/README.md:53` says decisions run "A1 to A143" and open questions "O1 to O28". `architecture.md` has A153 and O29.
  - `docs/engineering/ownership.md:397` says "10 job files call" `parse_ruleset`; 11 do.
- **Expected:** Every name a document gives exists at this commit. Only `docs/lifecycle.md` is checked by a test today; the same test, `every_function_the_engineering_manual_names_is_in_the_code`, covers only part of `docs/engineering`.
- **To see it:** `git grep -n FAIL_CLOSED`, `services_problem`, `DNSMASQ_RUNS`, `list_spamhaus_dropv6_v6`.
- **Smallest fix:** correct the seven names. Extend the name test to `architecture.md` and `writing-a-job.md`.
- **Checks when fixed:** the extended test passes.

### DOC-14 · Low · `writing-a-job.md` section 14 leaves out `registry::AREAS`, which the tests require
- **Kind:** doc
- **Where:** `docs/writing-a-job.md:757-792` ("Nothing else: …")
- **Seen:**
  - A new job must be placed in exactly one area of `registry::AREAS`. The test panics with "place {id} in one area of registry::AREAS" (`packages/router/src/registry.rs:177-181`). Section 14 never says so.
  - It also still says "all 28 jobs are built" (`:762`; known, swarm-board).
- **Expected:** A writer who follows section 14 passes the gates first time.
- **To see it:** read `:757-792`, then `registry.rs:177-181`.
- **Smallest fix:** add step "2b. Put the id in one `registry::AREAS` entry".
- **Checks when fixed:** read against `registry.rs`.

### DOC-15 · Low · The engineer's README says every bold word is in the glossary; 38 are not (borrow, move, lifetime…)
- **Kind:** doc
- **Where:**
  - `docs/engineering/README.md:56` says `GLOSSARY.md` holds "every word in bold in these pages".
  - Bold words with no glossary row, in `docs/engineering/ownership.md`: **owner** (`:3`), **borrow** (`:5`), **dropped** (`:27`), **moves** (`:29`), **temporary** (`:247`), **monomorphised** (`:296`), **lifetime** (`:337`), `Arc<T>` and `Mutex<T>` (`:193`, `:200`).
  - In `docs/engineering/working.md`: **scope** (`:394`) and **autonomy** (`:396`).
  - The rest of the 38 are sentence lead-ins in bold, not terms.
- **Seen:** the Rust words the engineer's manual is about are not in the glossary that it says holds them.
- **Expected:** The README's promise holds, or it says "terms in bold" and the lead-ins stop being bold.
- **To see it:** search `GLOSSARY.md` for "borrow".
- **Smallest fix:** add rows for owner, borrow, move, drop, lifetime, `Arc`, `Mutex`, monomorphisation, scope and autonomy (the last two exist only inside the MCP row).
- **Checks when fixed:** a script or test that compares bold terms in `docs/engineering` with `GLOSSARY.md`.

### DOC-16 · Low · `docs/plan.md` still shows the board lane running and its tracker rows stale
- **Kind:** doc
- **Where:**
  - `docs/plan.md:28` (Wave A: board) and `:93` ("Board facts, antennas; Raspberry Pi | Wave A (board)").
  - `:9-10` (the header line).
  - `:82` (28, 40, 247).
  - `:109` (the flash-ready budget, 8,000,000).
- **Seen:** board merged at `2ee50c7`. The page says "Updated by the lead at every merge" (`:7`).
- **Expected:** The plan says what runs now.
- **To see it:** read `plan.md` beside `git log`.
- **Smallest fix:**
  - Move board to "Done and merged" and mark its tracker row built.
  - Refresh the header line and the counts (with DOC-6 and DOC-7).
- **Checks when fixed:** read again.

### DOC-17 · Low · Small contradictions in manual chapters (usage refresh 3 s vs 10 s, Wi-Fi impact, txpower command)
- **Kind:** doc
- **Where and seen:**
  - **Refresh.** `docs/manual/usage.md:121` says `/graphs` "reloads itself every 3 seconds". The page says "reloads itself every 10 s", and `server/src/graphs.rs:339` tests `content="10"`.
  - **Impact.** `docs/manual/wireless-network.md:785` says "Every Wi-Fi step is high impact". `:777` (and the page, `wireless_network/mod.rs:670`) says the schedule's channel check is one low-impact, read-only step.
  - **Transmit power.** `wireless-network.md:739` shows `iw phy phy0 set txpower limit 1700`. The page's help says `iw dev <radio> set txpower …` (`mod.rs:683`). Both are allowed (`programs/iw.rs:494-540`), but the reader sees two commands.
  - **Way heading.** `docs/manual/board.md`'s way heading carries the id (`kernel-files`). No other chapter does this.
- **Expected:** Each chapter agrees with itself and with its page.
- **To see it:** open `/graphs`, then read `usage.md:121`.
- **Smallest fix:** correct the four lines.
- **Checks when fixed:** read again.

### DOC-18 · Low · Drop-in and comparison details: Archer C7 v2 recovery name, program counts, unmarked claims, services two vs five
- **Kind:** doc
- **Where and seen:**
  - **Recovery file.** `docs/dropin/dd-wrt.md:225` and `:411` cover the Archer C7 "v2 / v5", but name only the v5 TFTP recovery file (`ArcherC7v5_tp_recovery.bin`). This is in the way-back path and marked only [estimated]. A v2 reader has no file name.
  - **Program counts.** `docs/comparison/dd-wrt.md:113` gives counts that no longer match the declarations in `packages/router/src`:

| Program | Doc | Code today |
|---|---|---|
| `nmcli` | 45 | 44 |
| `systemctl` | 35 | 30 |
| `nft` | 29 | 32 |
| `iw` | 12 | 13 |
| `curl` | 6 | 4 |
| `ls` | 4 | 6 |

    The total of 31 programs still holds. The doc says "tests included", so counted that way the numbers may differ slightly.
  - **Unmarked claims.**
    - `raspberry-pi.md:25` ("works out of the box") and `:104` ("every job has a way that can run except the time server").
    - `dropin/dd-wrt.md:472` ("DD-WRT keeps only an MD5-crypt hash"). The comparison's own CVE-2025-56565 row (NVD) says administrative passwords sit in clear in nvram.
  - **Wrong interface.** `raspberry-pi.md:109` shows a command with `ifname wlan1` (a second adapter). Copied onto `wlan0` while connected over Wi-Fi, it drops the link, and the page does not warn.
  - **Services.** README `:104` and the Pi page `:135` say "two services"; `dropin/dd-wrt.md:69` says "Five services". `server/systemd/` has five units.
- **Expected:** Every claim is marked; the drop-in path has exact file names; counts match the code.
- **To see it:** read the lines above.
- **Smallest fix:** correct each line.
- **Checks when fixed:** read again.
- **Note:** the source spot-check passed. 10 sources were checked: graviola, the Raspberry Pi Bookworm news, Rust 1.72 MIPS tier 3, rustc platform support, the rustls-rustcrypto warning, Pi thermal limits, netplan's renderer default, CVE-2022-27631, and CVE-2025-56565. Each says what the docs claim.

### DOC-19 · Low · Lessons 1, 6 and 9 use words before defining them, and lesson 9 step 6 skips the plan names
- **Kind:** doc
- **Where and seen:**
  - **Lesson 1** has 3 sentences over 30 words (`:3`, `:8`, `:138`). Words used before they are explained:
    - interface names `wlx…`, `br-wick`, `wlp3s0` (`:198`, `:239`)
    - "interface" (`:359`; defined in lesson 3)
    - "/22" (`:240`; prefixes come in lesson 5)
    - "DD-WRT" and "OpenWrt LuCI" (`:244`; explained at `:247`)
    - the expert string quoted at `:303` (RFC 1918, 802.1Q, spanning tree)
  - **Lesson 6** has 6 sentences over 30 words (`:3`, `:33`, `:45` with 51 words, `:78`, `:98`, `:135`). Words used before they are explained:
    - "UDP port" (`:35`; ports come in lesson 9)
    - "NetworkManager", "shared mode", "drop-in" and `tag:` (`:86-101`)
    - "handover" (`:105`; defined in lesson 18)
    - "Advanced details" (`:140`)
  - **Lesson 9** has 5 sentences over 30 words (`:3`, `:10`, `:36`, `:83`, `:88`). Words used before they are explained:
    - "hook" and "postrouting" (`:80`), "`snat to`" (`:82`), "MSS" (`:88`), "chain" and "gatekeeper" (`:93`): all defined in lesson 10
    - "nftables" and "`nft -c`" (`:106-115`)
    - `ct mark` (`:56`)
    - "IPsec" and "PPTP" (`:99`): never explained
    - "Way" (`:113`; lesson 18)
  - **Lesson 9 step 6** (`:128-129`) says the page "leads you through the three plans" but never names them: the address pool, address sharing, and the home network's routed way.
- **Expected:** "Short sentences. Define a word before you use it" (`CONTRIBUTING.md`). The audience is ten years old.
- **To see it:** read the lines.
- **Smallest fix:**
  - Split the long sentences.
  - Add a one-line "new word" box where a later lesson's word is used early.
  - Name the three plans.
- **Checks when fixed:** a sentence-length script over `docs/learn`, and a re-read.

### DOC-20 · Low · Two judging records hold a private local path that names the owner's account
- **Kind:** doc (privacy)
- **Where:** `docs/judging/swarm-board.md:145`, `docs/judging/swarm-ux.md:120`
- **Seen:** each line gives a scratch folder under this Mac's temporary folder. The path includes the owner's home-folder name; it is not repeated here. Round 2 handled the same kind of line as a privacy fix (`docs/judging/round2-docs.md:84`: replaced with `<local checkout>`).
- **Expected:** No private value in the repo (BOARD-RULES rule 6). The fixture sanitizer covers fixtures, not `docs/judging`.
- **To see it:** search the tracked files for a path under a home folder (the gate's step 0b does it since this ticket).
- **Smallest fix:** replace both with `<scratch folder>`. Have `scripts/sanitize-fixtures.py` (or a gate step) scan `docs/` for local home paths.
- **Checks when fixed:** the grep finds nothing.

---

## Already known (not filed again)

- **known: swarm-engineer "Needs from others"** asks the ui member to list each job's metrics in its chapter (P-E4).
  - New: this is now actively false, not just missing. 24 chapters say the job "does not report one in this version" or "Nothing yet", for example `docs/manual/health-checks.md:192`. Yet every one of the 29 jobs has `fn metrics`; health checks reports `checks_armed`, `checks_up` and four more.
  - It contradicts `docs/manual/00-how-to-read.md:22-24`.
  - The 24 chapters: access-rules, address-pool, address-sharing, admin-access, backup, devices, diagnostics, door-forwarding, guest-network, health-checks, home-network, hosting, ipv6, load-balancing, road-map, road-rules, schedules, software, system, time-server, traffic-shaping, tunnel, uplink, usage.
  - The five chapters that list their metrics (board, blocklist, gatekeeper, name lookup, wireless network) match the code exactly.
- **known: swarm-board "Needs from others"** (`writing-a-job.md` still says 28 jobs). Folded into DOC-6 and DOC-14 with the other ~33 places.
- **known: swarm-learn item 1** (the road-rules guide says Tailscale has five rules; the recording has four). Still on the page at 2ee50c7.
- **known: swarm-board "TLS proposal not built".** The documents' contradiction about it is DOC-2.
- **known: RQ-H4 / S-1** (big lists and memory). The 2048 KiB limit that refuses StevenBlack is by design; only the lesson is wrong (DOC-3).
- **known: CD3-07** (CHANGELOG missing batch 5). Fixed: batch 5 now has an entry. DOC-9 is the same kind of gap for the swarm lanes.

## Could not test

- Every command that needs the board or root: the README's "Run it on the board" and "Once, on the board" (`sudo`, `scp`, `systemctl`, `nft -c`), and `wickd password`, `wickd reset` and `wickd helper` on a real machine. The rules forbid a real machine.
- The README and CONTRIBUTING commands `cargo run …`, `cargo build --release … aarch64-unknown-linux-musl`, `rustup target add` and `scripts/check.sh`. Not run: no builds and no downloads. The given binary was run instead.
- Raspberry Pi steps (no Pi); the DD-WRT image and recovery steps (images not downloaded).
- Lesson 1 step 4 (Layout, then Use) was skipped, because it saves a layout preference.
- Seen in passing, not verified, for UI or BB:
  - one System-log line shows a raw terminal colour code (`[31m`);
  - Address sharing says the connection tracker is "not loaded" while Usage counts its entries.
