# Wave 1, docs builder (`dev/b1-docs`)

Branch `dev/b1-docs`, from `dev/firmware` `044ec8c`. Port 8356, simulated machine only, settings
in the scratch folder (`scratchpad/board/docs/`). Every lab step and default written here was
tried on the simulated program (first the round-4 build of `2ee50c7`, then this branch's), and
every RFC section was read in the RFC's own text.

DOC-21 came from the lead during the wave (the documents department's largest uncovered
finding) and is taken after DOC-10 as asked.

Commits are grouped by the files they change: several tickets meet in one file (the drop-in
page carries five), so each commit names every ticket id it holds. Each new test was first run
against the documents as they were at `044ec8c` and failed there (the "seen failing" column).

## Tickets

| id | state | the test | commit | what changed |
|---|---|---|---|---|
| DOC-2 | fixed | `the_pi_pages_safe_order_matches_the_first_guard` (seen failing: no section 4a) | `a7c0d21` | Pi page: "out of the box" limited to Pi 5 and CM5, with the two reasons; new section 4a, the safe order (a way in the guard lets through, listen address by model, check, the way back); WPA3 on the Pi's radio marked not known (NET-8); the dnsmasq way's unit named. Drop-in page: Pi 5 only, Pi 4 limited by O30 |
| DOC-3 | fixed (lesson 4); lesson 15 written for after UI-1 | `every_rust_block_in_the_course_is_in_its_file` covers the code part | `9eefe53` | Lesson 4 step 2 rewritten around The air around and the Best channel card (149, its row's numbers). Lesson 15 step 2 kept for StevenBlack, as the program will be when UI-1 lets it through at the defaults: **try it again after the shield merge** |
| DOC-4 | fixed | `the_glossary_lists_every_mcp_tool_and_scope` (seen failing) | `9a26834`, lessons 16 and 18 in `9eefe53` | Seven tools and three scopes written once, in the glossary's MCP row (read from `scope_needed`); README, working.md, lessons 16 and 18, concepts.md follow it |
| DOC-5 | fixed (my chapters) | `every_job_way_and_option_is_explained` now also checks the first start (seen failing: 4 gaps) | `105f2d8` | "Default" = the value in a fresh settings file; "first start" said beside it where it differs. Defined once in `00-how-to-read.md`; concepts.md section 8 has a new column, First start (recorded board), made by adopting each job on the simulated machine. Uplink, home network, name lookup, traffic shaping mended |
| DOC-6, K-7 | fixed | `the_concepts_index_matches_the_code` (coverage line now made; seen failing), `every_count_of_jobs_in_the_docs_is_the_registrys` (seen failing) | `105f2d8` | concepts.md's coverage line is made from the code; "28 jobs" gone from every current page (said as "every job", or 29 where a child needs the number); This board in lesson 1's groups, the course table and lesson 3's lab; drop-in work table has a board row |
| DOC-7, DOC-8 | fixed | (numbers point at the gate; the count test keeps "all N jobs" true) | `a7c0d21`, `105f2d8` | README: one "last measured" block with this branch's gate, the parity statement with its row sets, the batch-5 walk dated; size and test counts elsewhere say where the true one is. Drop-in and comparison: sizes carry their commit, the 8,000,000 budget is 12,000,000 (A153), judge figures name their row set |
| DOC-10 | fixed | read against RFC 3022, RFC 2663 and RFC 4291 at rfc-editor.org | `9eefe53` | RFC 3022 section 2 (2.1, 2.2); RFC 2663 section 3.1.1; IPv6 groups of one to four hexadecimal digits, leading zeros dropped |
| DOC-21 | fixed in my 21 chapters; 3 for others | `every_chapter_names_each_number_its_job_reports` (fails on the chapters as they were: usage.md, for one, named none of its 6 keys) | `1f7e93f` | Each "What this job measures" holds a table of every number's key, plain name, expert term and unit, made from the job's metrics on the recorded board; the index lists each job's keys; concepts.md section 5 no longer says no job reports one. Board and name lookup keep their richer hand lists, checked key by key |
| DOC-11 | fixed | lab steps tried on the program | `9eefe53` | Lesson 4 (noise and busy time are read), lesson 5 (the printer's problem: two, then three), lesson 11 (both IPv6-door reasons), lesson 15 (eight lists) |
| DOC-12 | fixed | `every_rust_block_in_the_course_is_in_its_file` (seen failing: 5 lines) | `9eefe53` | `read_list` and `assert_eq!(count, 29)` quoted as the code is now |
| DOC-13 | fixed in my files; 4 for others | - | `105f2d8` | `DNSMASQ_NEVER` (was `DNSMASQ_RUNS`), `helper_content::content_problem`, "A1 on / O1 on", 11 files call `parse_ruleset` |
| DOC-14 | fixed | read against `registry.rs` | `105f2d8` | Section 14 step 2 names `registry::AREAS` and the test `every_built_job_is_in_exactly_one_area` |
| DOC-15 | fixed | - | `9a26834` | 11 rows (owner, borrow, move, drop, temporary, lifetime, `Arc`, `Mutex`, monomorphised, scope, autonomy); the engineering README promises terms, not bold lead-ins |
| DOC-17 | fixed in my files; 2 for others | `/graphs` checked: `content="10"` | `0304bbd` | usage refresh 10 s; board's way heading without its id |
| DOC-18 | fixed | - | `a7c0d21` | Pi page: unmarked claims marked, the `wlan1` command warned; drop-in: C7 v2 recovery name marked not found, the MD5 claim set beside CVE-2025-56565; program counts no longer typed; README: five services |
| DOC-19 | fixed | sentences over 30 words split in the named places | `9eefe53` | Lessons 1, 6, 9: words defined before use (interface, `/22`, DD-WRT, UDP and port, NetworkManager, shared mode, drop-in, handover, hook, chain, nftables, MSS, IPsec, PPTP, way); lesson 9 step 6 names the three plans in their order |
| LN-1 | fixed | `the_road_rules_chapter_counts_tailscales_rules_on_the_board` (seen failing) | `0304bbd` | Tailscale has four rules (5210, 5230, 5250, 5270), as recorded |
| K-8 | fixed | - | `9a26834` | 13 proposed rows added (ux 4, compare 3, web 6), plus default, first start, drop-in file, shared mode, flashing, firewall hook |
| K-9 | fixed (file); not in the Guide yet | - | `0304bbd` | `docs/manual/moving-from-dd-wrt.md` |
| K-10 | fixed (file) | - | `9eefe53` | `docs/learn/flashing.md`, linked from the course map |
| P-L1 | not done: code I do not own | - | - | exact change under Needs from others |

DOC-9, DOC-16 and DOC-20 were done by the lead and not touched.

**Lesson 15 step 2 must be tried again after the shield merge (UI-1).** Today the program
refuses StevenBlack at the default "Most list text held" (2048 KiB against 2403 KiB). The
step is written for the program once that list is accepted at the defaults.

## Decisions to propose

- **P-1.** "Default" means the value in a fresh settings file, the same on every machine; a
  chapter says "first start: ..." where the first start adopts another value, and the concept
  index shows both (`00-how-to-read.md`, `every_job_way_and_option_is_explained`).
- **P-2.** A number that goes stale at every merge (tests, binary bytes, jobs, ways, options) is
  written once, where a gate or a test makes it (the gate's output; concepts.md's coverage
  line), and other pages point there. History pages keep their numbers.

- **P-3.** A course test: each lesson's "Try it in the lab" form changes posted on the simulated
  machine, each quoted sentence looked for in the answer.

## Glossary rows added

owner, borrow, move, drop, temporary, lifetime, shared owner (`Arc`), lock (`Mutex`),
monomorphised, scope, autonomy; the air, glass, lens, style hook, hook (firewall), program
start, revision build, head-to-head, answer time, a bug caught, slow client, soak, kept for a
year, default, first start, drop-in file, shared mode, flashing. The MCP row rewritten.

## Needs from others

- **Firewall lane** (`docs/manual/gatekeeper.md`): under "### Answer pings from the internet"
  and "### Let IPsec reach home devices over IPv6", add "First start: on" (the first start sets
  both on; their default is off). Also DOC-13: the expert key `list_spamhaus_dropv6_v6` is
  `known_spamhaus_dropv6`. Then remove `gatekeeper` from `FIRST_START_BY_OTHERS_NOW` in
  `packages/router/tests/every_concept_is_explained.rs`.
- **Owner of `docs/manual/address-sharing.md`**: under "### Share the uplink's address" add
  "First start: on (adopted from what runs)"; remove `address-sharing` from the same list.
- **Wifi lane** (`docs/manual/wireless-network.md`): under "### Channel" add "First start on the
  recorded board: 149"; DOC-17: ":785 Every Wi-Fi step is high impact" contradicts the
  schedule's low-impact channel check (`:777`); show one transmit-power command, the one the
  page's help gives (`iw dev <radio> set txpower ...`) or both with why. Remove
  `wireless-network` from the list.
- **Blocklist, door forwarding and access rules lanes**: no first-start gap today; remove your
  id from `FIRST_START_BY_OTHERS_NOW` when your chapter is merged.
- **DOC-21, door forwarding, address sharing and access rules chapters**: in "## What this job
  measures", replace the paragraph that starts "Nothing yet." with the paragraph and the two
  marker lines `docs/manual/usage.md` has there (from "Each number below is read by the same
  look" to `<!-- end of the numbers -->`), and "Until then, its page shows these numbers as
  facts:" with "Beside them, the page shows these facts:"; run
  `WICK_WRITE_DOCS=1 cargo test -p wick-router --test every_concept_is_explained`; remove the id
  from `NUMBERS_BY_OTHERS_NOW`. Blocklist, gatekeeper and wireless network already name every
  key: remove them from that list when merged (the test then checks them key by key). The shield lane changing
  `read_list` (NET-9) must re-quote it in `docs/learn/15-blocking-ads.md`: the test
  `every_rust_block_in_the_course_is_in_its_file` fails until it does.
- **Lead** (`docs/architecture.md`, DOC-13): `:416` and `:423` name
  `jobs/address_pool/handover.rs` (gone: `handover_tests.rs`, `nm_shared.rs`, `dnsmasq.rs`);
  `:386` names `FAIL_CLOSED` (no such name); `:393` and `:443` name `helper.rs`
  `services_problem` (now in `server/src/helper_content.rs`); `:68` and `:557` say 28 jobs.
- **Server owner** (`server/src/mcp.rs:2`): the header says "six tools"; it is seven (`check`
  is missing from the list).
- **Server owner** (`server/src/pages.rs`, P-L1 and K-9): add two pages to `GUIDE_PAGES`, so
  the Guide links to the course and to the new chapter:
  `("moving-from-dd-wrt", include_str!("../../docs/manual/moving-from-dd-wrt.md"))` and
  `("course", include_str!("../../docs/learn/README.md"))`. The course map's relative links
  then point at lesson files the program does not serve; either serve `docs/learn/*.md` under
  `/guide/learn/<file>` or link the course map to the repository instead.

## Seen for other lanes or the architect

- The README's lab line `cargo run -p wickd -- --machine simulated --dev --listen
  127.0.0.1:8199` and every lesson use port 8199; fine, but no test checks a lesson's lab
  quotes against the page. A test that posts each lesson's form changes on the simulated
  machine and looks for the quoted sentence would keep the course true the way the concept
  index is kept.
- Lab steps in the course still have no test (the documents department's second point): a test
  that posts each lesson's form changes on the simulated machine and looks for the sentence the
  lesson quotes would keep the course true after every merge. It needs a small harness over
  `server`'s handlers, so it belongs to whoever owns `server/src/` tests; proposed as **P-3**.

## Links

`scratchpad/board/docs/links.py` (relative links and `#anchors`, GitHub slug rules, fenced
code skipped): 130 Markdown files, 307 relative links, 0 broken (the round-4 count was 119 files, 256 links).

## The gate

`scripts/check.sh` exit 0 on the last code commit: formatting, `clippy -D warnings`, 1,794
tests (core 116, router package 1,368 with 1 ignored, concepts and docs 11, wickd 299), the board
binary. Supply chain not checked (cargo-deny and cargo-audit are not installed).

Board binary: **7,821,352 bytes before** (`044ec8c`, built from an export of that commit in the
scratch folder) and **7,841,400 after** (+20,048: the manual, the glossary and how-to-read are
built into the program, and the chapters now carry their numbers tables). Budget 12,000,000; under the 10,000,000 note.
