# RUN: stability and speed, round 5 (commit 16ff8a0)

## 1. Verdict

**Score: 8.3 / 10.** No High is left. Two Mediums and two Lows are new, and the board still has to give the memory numbers.

Round 4's three Highs are fixed, each checked with its own steps:

- **RUN-1:** the journal stops at 5,144 KiB by minute 4 of a plan-making soak and stays there for 40 minutes.
- **RUN-2:** the System page answers in a median of 12 ms during that soak (round 4: 310 to 810 ms). Throughput no longer falls minute by minute.
- **RUN-3:** a client that never reads is closed. All 256 of them are closed at the send limit, and others are answered again.

The other fixes also hold:

- The Status page now scales with clients: 585 → 3,140 answers a second from 1 to 8 clients (round 4: 166 → 194).
- gzip is faster than plain.
- The load maker now matches `ab`.
- Half-written files are removed at start.
- Idle memory after every page in three layouts is **15.1 MB** (round 4: 21.3 MB). That is under the 20 MB budget on this Mac.

A 40-minute mixed soak (8 clients, plan posts, 16 health checks armed every 5 s) gave **2,609,147 answers, 0 broken, 0 unexpected**.

What keeps the score under 9.5:

- **RUN-12:** a crowd of clients that never read can still stop every other client for 25.7 s, the whole send limit. It also pushes macOS resident size to 384 MB.
- **RUN-13:** four minutes of proposals fill the journal, and for the next 30 days the monitor's outage and drop lines are only counted.
- **Not measured on the board.** Memory under the board's allocator (musl) and the board's idle numbers are still unknown (RUN-4, RUN-5).
- **RQ-L7 hides any real leak in a Mac soak.** The simulated machine keeps every command it ran, so with health checks armed the heap grows about 0.25 MB a minute.

**How the numbers were taken:**

- **Program.** All from the release program (SHA-256 `1c01770c…e8c02b`), with `--machine simulated --dev`, over plain HTTP unless marked TLS, on 127.0.0.1:8416.
- **A shared Mac.** The Mac has 16 cores and was badly shared. The load average was 4 to 16 during the matrix, 22 to **150** during the soak (minutes 23 to 40 were the worst), and 35 to 50 during the round-4-vs-round-5 page comparison.
- **Repeats.** Every number is the middle of three runs, with the spread. Runs that look disturbed are marked. No ticket rests on one disturbed timing: RUN-14 rests on three runs taken in pairs, each round-4 run next to a round-5 run at the same moment.
- **Memory measure.** Every memory number is **macOS resident size (RSS, `ps -o rss`)**, not the board's VmRSS. macOS "footprint" and "heap in use" (`vmmap`, allocated bytes in the malloc zone) are given beside it where they help.

## 2. What I covered

| Area | Count |
|---|---|
| Tickets checked again | 22 (RUN-1 to RUN-11; RQ-H3, RQ-H4, RQ-M1, RQ-M2, RQ-M3, RQ-M5, RQ-L1, RQ-L2, RQ-L4, PC-1, S-1) |
| Cold starts timed | 42 (21 with a fresh folder, 21 reusing one, in 6 batches) |
| Pages crawled for idle memory | 632 per crawl (3 layouts), 4 crawls, all 200 |
| Answer-time matrix | 9 endpoints x 4 client counts x 3 rounds, 8 s each (`ab -k`). Every answer counted; `failed` is only the Status page's changing length (Length: 299 of 300 in a check run, Exceptions 0) and the MCP 429s |
| MCP door, paced under its limit | 9 runs (1, 8, 32 clients x 3), 961 calls each, all 200 |
| TLS | 36 `ab` runs (2 paths x 3 client counts x keep-alive or not x 3 rounds); 3 head-of-line runs during a handshake storm; 3 SIGTERM stops under TLS load |
| SIGTERM under load | 6 (3 plain, 3 TLS), 32 clients on `/concepts` |
| Never-reading clients | 3 runs of 256 (`load --never-read 256`) |
| Soak | 40 min load + 4 min idle, 8 clients, 9-way mix incl. plan posts; 16 checks armed every 5 s (apply mode); 2,609,147 answers; 44 System page and API probes; 44 samples |
| Memory after a login | 4 servers without `--dev` (3 measured 1 s after the login, 1 watched for 90 s and 4 logins) |
| Block lists (S-1) | 3 servers: all 8 catalogue lists, 4 own lists, 500 + 500 own names, the plan, 20 page views |
| Plans past their lifetime (RQ-H4) | 3 servers x 29 plans (one per job), 75 s wait |
| Round 4 vs round 5 program, paired | 3 pairs x 4 pages |
| Cargo tests run (scratch target) | `linux::tests` (PC-1), 4 runs |
| Files read | the board README rows, ROUND-5-DEPTS, my round-4 file, `space.md`; records `b1-steady`, `b1-door`, `b1-lifecycle`, `b1-firewall`, `b1-shield`, `b2-machine`, `b2-rest`; code `journal.rs`, `linux.rs`, `simulated.rs`, `health.rs`, `lifecycle.rs`, `main.rs`, `pages.rs`, `nft.rs`, `no_links.rs`, `health_checks/drops.rs`, `blocklist/mod.rs` (parts) |
| Hours of load | about 1.6 (soak 0.73, matrix 0.25, TLS 0.1, the rest in short runs) |

## 3. Check again

| id | verdict | evidence, in one line |
|---|---|---|
| RUN-1 | fixed | Soak with 1 in 24 requests a plan post: state folder 56 K → 1,676 K (1 min) → **5,144 K at 4 min, flat to 44 min** (5 files of 1 MiB = `(kept + 1) x most`); 24,354 proposal lines, then one "the journal is full" line |
| RUN-2 | fixed | Same soak: `/c/system` once a minute: median **12.3 ms**, 1.6 to 192 ms (round 4: 310 to 810 ms mid-soak). Throughput minutes 2 to 13: median 1,183 a second with no downward trend (round 4: 1,046 → 385 by minute 12). Right after the soak, two views: 2.7 and 2.4 ms |
| RUN-3 | fixed | 256 never-reading clients, 3 runs: **256 of 256 closed** by wickd, `answers_not_taken` 256; a normal client is answered at 25.7 s (25.63 to 25.74), within the 30 + 1 s of the check. What is left is new: RUN-12 |
| RUN-4 | could not check | Needs the board. On this Mac: after 632 pages in 3 layouts **15.1 MB** RSS (15.0 to 15.7 over 4 crawls; round 4: 21.3). After start 10.4 MB (10.2 to 10.5) |
| RUN-5 | could not check | Needs the board (musl). On this Mac the soak's RSS was 41.2 MB at 4 min and 54.0 MB at 40 min, with heap in use 9.8 MB after the load. Most of the growth is the simulated machine's command list (known: RQ-L7, below), so a Mac soak can no longer show a real leak |
| RUN-6 | fixed in part | `ab -c 128 /api/wickd`: clients p50 13.2 ms; wickd now shows `answer_wait_p50/p95/p99` **2 / 7 / 17 ms**, so a saturated worker is visible at p95/p99. Still left: `answer_p50_api` reads 1 ms (microseconds: the joins lane, not in this build), and the wait's p50 (2 ms) understates what clients wait (13 ms) |
| RUN-7 | fixed | `/` at 1 / 8 / 32 / 128 clients: **585 / 3,140 / 3,489 / 3,001** a second (round 4: 166 / 194 / 192 / 181); 8 clients = 5.4 x 1 client |
| RUN-8 | fixed | `gzip;q=0.0`, `gzip; q=0.000`, `gzip;Q=0` → plain; `GZIP` → gzip; `W/"…"`, a list with `W/"…"`, and `*` in If-None-Match → 304 |
| RUN-9 | fixed | 1 client: gzip **24,315** a second, plain 19,040 (round 4: 9,816 vs 19,316) |
| RUN-10 | fixed | `/c/time-server`, 8 clients, 3 pairs: load maker 12,217 / 10,523 / 11,412 a second, `ab` 8,474 / 9,854 / 9,524: within 20 % (round 4: 2,362 vs 12,382) |
| RUN-11 | fixed | `time-server.json.wick-new` and `state/pending-apply.json.wick-new` placed before start: both gone, two journal lines "removed …, a file a write cut short left behind" |
| RQ-H3 | fixed | Heap in use after 632 pages: **1.47 MB** (1.47 to 1.48, 3 runs; the report's figure was 6.26 MB). `Ruleset(Arc<RulesetParts>)` at `nft.rs:182` |
| RQ-H4 | fixed | 29 plans (one per job) with `plan_lifetime_minutes` 1: heap 2.22 / 2.30 / 2.30 MB → **1.49 MB in all 3** after 75 s; the soak's thousands of proposals stay one plan per job and asker |
| RQ-M1 | fixed (read) | `nft.rs:311-314`: rulesets read lately are held weakly and handed back for the same text; no separate measurement (it is inside RQ-H3's heap number) |
| RQ-M2 | fixed (read) | `lifecycle.rs:271-300`: a look carries the generation it was ordered in, and `take_look` drops one ordered before the last forgetting. The race cannot be timed from outside |
| RQ-M3 | fixed in part | `catch_unwind` on keep and undo (`lifecycle.rs:1156`, `:1316`), `#[cfg(panic = "abort")]` compile error (`:104`), a test that names every place outside a plan (`:2318-2324`). Still left, already on the board as RQ-M3's rest: the keeper holding the change by type (P-1); `boot.rs` and `health.rs` still marked "to move" |
| RQ-M5 | fixed in part | The banner and `apply-kept`'s undo now read `last_undo()` (`pages.rs:328`, `main.rs:613`). Still matched by words: `main.rs:615` (`contains("not put back") \|\| contains("could not")`) and `pages.rs:296` (`contains("was skipped")`). The first is the board row's "last place" (`boot.rs`'s typed results) |
| RQ-L1 | fixed | `no_links.rs:133` and `journalctl.rs:73` keep the buffer and mend only bad bytes; `linux.rs:262` copies stderr only on failure |
| RQ-L2 | fixed | `registry::one(id)` at `lifecycle.rs:721` and `:1410`; `Concept::way()` asks the held way |
| RQ-L4 | fixed | As RUN-1: proposals are talk; once the journal is full they are counted, not written |
| PC-1 | fixed | `linux::tests::a_program_that_ends_at_once…` passed 3 of 4 runs (load 22); the one failure was at load about 50 (fastest `true` 81 ms, while Python's own `true` took 5 to 10 ms). The code waits on the output's close, 0.5 ms doubling to 10 ms (`linux.rs:430-455`). The flaky gate is new: RUN-15 |
| S-1 | fixed | All 8 catalogue lists on + 4 own lists + 500 allow + 500 block names: plan page **41.6 KB**, RSS 9.8 → **12.2 MB** after the plan and 20 views (12.2 / 12.4 / 12.4; round 4: +8.1 to +20.6 MB). Only the simulated summary runs here; the build process's memory with real lists is on the board |

Verdicts: **17 fixed, 3 fixed in part, 0 not fixed, 2 could not check.**

## 4. New tickets

| id | severity | kind | title |
|---|---|---|---|
| RUN-12 | Medium | bug | 256 never-reading clients still stop every other client for 25.7 s, and RSS reaches 384 MB |
| RUN-13 | Medium | bug | Four minutes of proposals fill the journal for 30 days; after that the monitor's outages and drops are only counted |
| RUN-14 | Low | debt | Pages grew 12 to 22 % since round 4, and the Wi-Fi page draws a third to two thirds slower |
| RUN-15 | Low | debt | PC-1's gate test fails on a busy machine: the fastest of 5 `true` took 81 ms |

## 5. The tickets

### RUN-12 · Medium · 256 never-reading clients still stop every other client for 25.7 s, and RSS reaches 384 MB
- **Kind:** bug
- **Where:** `server/src/steady.rs` (the send limit, `answer_send_seconds`); `most_connections` per worker. P-1 of `b1-steady.md`.
- **Seen:** three runs, `connections_per_address` 256 (the same as 32 home addresses at the default 8). `load --never-read 256 --paths /concepts`:
  - A normal client's request at 5 s was answered after **25.63, 25.73 and 25.74 s**. It is answered at once after the cut.
  - RSS while they held their slots: **379 to 387 MB** (from 9.0 MB).
  - Afterwards, RSS stayed at 379 to 386 MB and the macOS footprint at **202 to 209 MB**, though the heap in use is 4.1 to 4.2 MB.
- **Expected:** A147: pages and MCP "keep answering under load, slow clients". RUN-3 is fixed by its own check line (served within the limit + 1 s). But the outcome for everyone is still a 25 to 30 s outage, repeatable every 30 s by the same clients. And the memory peak is 40 times the idle budget.
- **To see it:** 1. `{"tuning":{"connections_per_address":256}}` in `wickd.json`. 2. `load --address 127.0.0.1:PORT --paths /concepts --never-read 256 --seconds 35 --pid PID`. 3. Read the first "normal client" line and the RSS.
- **Smallest fix:** when every slot is taken, close the connection whose answer has waited longest without progress, instead of letting the newcomer wait. Or give an answer that is not being taken a shorter limit (say 5 s) while slots are full. Bound the bytes one unsent answer may hold (send `/concepts` in pieces generated as taken, or count the bytes held and refuse beyond a named limit).
- **Checks when fixed:** the same run. A normal client is answered within 2 s at every sample, and heap in use peaks at under 64 MB (on the board: VmHWM).

### RUN-13 · Medium · Four minutes of proposals fill the journal for 30 days; after that the monitor's outages and drops are only counted
- **Kind:** bug
- **Where:** `packages/router/src/journal.rs:339-361` (`note`, kinds), `:665-679` (`room_for`). `server/src/health.rs:216-219` (`every_line_the_health_tick_writes_is_talk`). README `journal_keep_days`.
- **Seen:** in the soak (1 request in 24 a valid plan post):
  - The five journal files were full at **16:04:02, minute 4**, holding 24,354 "the owner proposed a change" lines.
  - From then to the stop 40 minutes later, **nothing more was written** except at a restart. The last line of `journal.log` is "the journal is full of recent lines; lines about looking and asking are not written until its oldest file may be removed (journal_keep_days)…".
  - Put-aside files are removed only after 30 days. Until then every talk line is only counted. By `health.rs:219`, that includes every outage, slowdown and drop the monitor writes, and by README every agent call and auto-check report.
  - A proposal line is about 232 B (space study), so an agent proposing at its 60-a-minute limit fills the 5 MiB in about **6 hours**.
- **Expected:** A148: "the p99, or the drop in speed or service should be visible". The journal is the only lasting record of a drop: the monitor's own list is in memory and is gone at a restart. The journal header promises that a flood "can fill neither the disk" (held) "…nor push out what changed" (held for changes). It should also not silence the monitor for a month because of plans nobody applied.
- **To see it:** 1. Start wickd with `--dev` and a fresh folder. 2. Run `soak.py 127.0.0.1 PORT 8 5` (or post `/c/time-server` with `serve=off&serve=on&networks=br-wick` about 100 times a second). 3. After 5 minutes `ls -la <settings>/state` shows five full files. `tail -c 400 journal.log` shows the "full" line, with nothing after it at any later time.
- **Smallest fix:** give talk its own share. Talk may use at most half of the files (or `journal_files_kept - 1`), and once that share is full the oldest talk file may go early, as a change's does. Or fold repeated proposals for the same job and asker into one line with a count. Or write monitor drop lines as door lines (they are few: one start and one end per event).
- **Checks when fixed:** a journal test: 30,000 proposal lines into an empty journal with young files, then one health drop line, which is found in the journal. Repeat the soak: a drop line written at minute 30 is in `journal.log`.

### RUN-14 · Low · Pages grew 12 to 22 % since round 4, and the Wi-Fi page draws a third to two thirds slower
- **Kind:** debt
- **Where:** the pages drawn by `server/src/html.rs` and `pages.rs` (the ux and pages lanes). The Wi-Fi page `/c/wireless-network`.
- **Seen:** the round-4 program (`7db7acf`) and this one, started in turn on the same port, three pairs, `ab -k -c 1 -t 4`. Load was 35 to 50 for both; each pair was taken at the same moment.

  | Page | Round 4 size | Round 5 size | Round 4 p50 (ms) | Round 5 p50 (ms) |
  |---|---|---|---|---|
  | `/c/wireless-network` | 144,125 B | **175,865 B** (+22 %) | 11.9 / 9.2 / 10.8 | **15.8 / 13.8 / 18.7** (+33 %, +50 %, +73 %) |
  | `/concepts` | 271,017 B | 302,504 B (+12 %) | 9.7 / 8.9 / 10.3 | 10.2 / 8.9 / 10.3 (same) |
  | `/c/time-server` | 18,513 B | 19,801 B (+7 %) | 0.70 / 0.72 / 0.94 | 0.68 / 0.62 / 0.77 (same) |
  | `/` (Status) | 27.5 to 30.2 KB | 40.3 to 42.6 KB fresh; **75.8 KB** once the answer-times picture is full | 10 to 228 | 1.6 to 2.0 (RUN-7's fix) |

  In the matrix, the Wi-Fi page at 128 clients: 182 a second, p50 653 ms, **p99 935 ms** (round 4: 237, 507, 769).
- **Expected:** no stated promise. It is the page a user opens most after Status, and on the board's small cores (3 to 6 times slower) one view takes 40 to 110 ms.
- **To see it:** run both programs in turn with a fresh folder each; `ab -k -c 1 -t 4 http://127.0.0.1:PORT/c/wireless-network`, three times; `curl -s -o /dev/null -w '%{size_download}'`.
- **Smallest fix:** find what the Wi-Fi page now draws that it did not (likely the channel tables of the look's third round). Draw the channel plan's table once per look and reuse it, as RUN-7's fix did for the home cards.
- **Checks when fixed:** at 1 client, the Wi-Fi page's p50 within 10 % of the round-4 program in paired runs.

### RUN-15 · Low · PC-1's gate test fails on a busy machine: the fastest of 5 `true` took 81 ms
- **Kind:** debt
- **Where:** `packages/router/src/linux.rs:493-507` (`a_program_that_ends_at_once_is_answered_without_a_fixed_wait`).
- **Seen:** `cargo test --release -p wick-router --lib linux::tests` (scratch target folder) failed once, at load average about 50: `81.035ms`. It passed 3 of 3 runs at load 22. Python's own `subprocess.run(['true'])` took 4.8 to 10.5 ms at the same time.
- **Expected:** a gate that is red only for a bug. This Mac's gates run beside builders and departments.
- **To see it:** run that test while another `cargo build` runs.
- **Smallest fix:** compare with a baseline taken in the same test: spawn `true` with `std::process::Command` five times, and assert wick's fastest is within the baseline's fastest + 5 ms. Or count the wait steps (zero sleeps of 10 ms) instead of timing them.
- **Checks when fixed:** the test passes 10 of 10 runs beside a parallel build.

## 6. Numbers, round 4 → round 5

All memory figures are macOS RSS, not board numbers.

| Measure | Round 4 (7db7acf) | Round 5 (16ff8a0) |
|---|---|---|
| Spawn to first answer, fresh folder (middle of 3 batches of 7) | 103 ms | **113.4 ms** (112.8 to 119.7) |
| Spawn to first answer, reused folder | 34 ms | **33.4 ms** (33.3 to 64.8; one batch disturbed) |
| wickd's own "started in" | 6.5 to 20.8 ms | 15.7 to 39.8 ms (disturbed; jobs loaded 6 to 26 ms) |
| SIGTERM with 32 in flight: whole answers / exit / time | 32 of 32 / 0 / 1.35 s | **0 cut** in 6 runs / 0 / **1.33 s** plain (1.31 to 1.36), 1.36 s TLS (1.31 to 1.37) |
| Idle stop | 0.30 to 0.36 s | 0.39 s (after the soak) |
| RSS right after start | 14.2 MB | **10.4 MB** (10.2 to 10.5) |
| RSS after every page, 3 layouts | 21.3 MB (619 pages) | **15.1 MB** (632 pages; 14.9 to 15.7, 4 crawls) |
| Heap in use after every page | n/a (report: 6.26 MB) | 1.47 MB |
| RSS after one login (no `--dev`) | not measured (space study: 30.7 to 30.9) | **29.4 MB** 1 s after (29.3 to 29.5), **28.4 MB** 90 s later; heap 0.9 MB |
| Idle CPU | 0.57 s an hour (10.5 min) | about 1.0 s an hour (150 s only) |
| RSS after 128 clients (matrix) | 155.5 MB | **166.4 MB** after round 1, 170.4 after round 3; heap 3.7 MB; footprint 15.4 MB |
| 256 never-reading clients: others served / RSS | never (20 s timeouts) / 274 MB | after **25.7 s** / **384 MB**, kept after (RUN-12) |
| Soak: broken answers | 0 of 606,030 (20 min) | **0 of 2,609,147** (40 min) |
| Soak: state folder at the end | 11.3 MB, growing 0.58 MB/min | **5,144 KiB, flat from minute 4** |
| Soak: System page mid-soak | 310 to 810 ms | median **12.3 ms** (1.6 to 192, the high ones at load above 70) |
| Soak: throughput minute 1 → 12 | 1,046 → 385 | 1,409 → 869 to 1,959 (median 1,183, no trend) |
| Soak: RSS at 2 / 20 / end | 32.6 / 37.0 / 37.0 MB | 38.1 / 47.1 / **54.0 MB** (RQ-L7 growth; heap 9.8 MB) |
| Board binary | 7,821,304 B | **8,301,344 B** (+480,040; 69 % of 12,000,000) |
| Mac release program | 7,367,152 B | 7,832,256 B |

**Answer times** (`ab -k`, 8 s, middle of 3; answers a second; p50 / p95 / p99 in ms; 0 failed except the Status page's length and the MCP 429s):

| Endpoint | Round 4: 1 client | Round 5: 1 | Round 4: 8 | Round 5: 8 | Round 4: 32 | Round 5: 32 | Round 4: 128 | Round 5: 128 |
|---|---|---|---|---|---|---|---|---|
| Status `/` | 166; 5.97/6.36/6.77 | **585; 1.66/1.91/2.24** | 194; 40.8/42.4/47.3 | **3,140; 2.27/3.43/5.60** | 192; 163/169/177 | **3,489; 8.96/12.9/17.7** | 181; 647/720/721 | **3,001; 38.9/58.5/85.3** |
| Job page `/c/time-server` | 2,016; 0.49/0.55/0.62 | 2,263; 0.44/0.51/0.59 | 12,382; 0.63/0.78/0.94 | 11,710; 0.62/1.05/1.56 | 13,267; 2.35/2.97/3.36 | 13,007; 2.33/3.32/4.41 | 12,580; 9.7/13.6/15.9 | 12,644; 9.6/12.7/15.3 |
| `/concepts` | 175; 5.64/5.91/6.13 | 163; 6.09/6.65/8.73 | 592; 13.7/16.8/18.4 | 476; 16.8/17.8/18.9 | 650; 46.9/65.1/76.0 | 620; 49.3/67.1/80.2 | 597; 208/238/297 | 588; 211/244/269 |
| Wi-Fi `/c/wireless-network` | 163; 6.08/6.34/6.77 | 112; 8.74/9.59/12.4 | 259; 30.6/39.3/49.3 | 276; 28.2/38.5/50.8 | 250; 124/170/191 | 242; 127/168/187 | 237; 507/538/769 | 182; 653/771/935 |
| A plan `/plans/p-…` (6.3 KB) | - | 5,752; 0.17/0.20/0.24 | - | 23,214; 0.31/0.59/0.83 | - | 29,809; 0.99/1.63/2.40 | - | 29,398; 3.62/6.73/8.81 |
| `/style.css?v=` plain | 19,316; 0.050/0.060/0.067 | 19,040; 0.051/0.062/0.081 | 41,278; 0.20/0.23/0.26 | 26,025; 0.27/0.47/0.75 | 41,584; 0.78/0.90/1.02 | 35,966; 0.86/1.11/1.23 | 38,828; 3.3/3.8/4.1 | 35,975; 3.49/4.23/4.43 |
| `/style.css?v=` gzip | 9,816; 0.100/0.112/0.123 | **24,315; 0.039/0.052/0.074** | 12,091; 0.66/0.71/0.76 | **46,339; 0.16/0.25/0.36** | 11,940; 2.63/2.84/2.94 | **50,326; 0.64/0.71/0.80** | 12,109; 10.5/10.9/11.2 | **50,460; 2.54/2.81/3.14** |
| `GET /api/wickd` | 9,772; 0.101/0.111/0.121 | 7,592; 0.121/0.190/0.273 | 12,100; 0.65/0.71/0.78 | 9,675; 0.81/0.91/1.14 | 12,112; 2.61/2.83/2.96 | 9,829; 3.24/3.42/3.54 | 12,024; 10.5/11.3/11.7 | 9,649; 13.2/13.9/14.9 |
| MCP `tools/call look` | p50 1.17, max 2.17 (1 client, 30 calls) | paced 80 a second, 961 calls: **0.55 / 0.78 / 0.99** | - | 0.52 / 0.72 / 0.96 | - | 0.56 / 0.82 / 1.21 | - | - |

Notes on the table:

- **Disturbance.** The 8-client plain stylesheet and the API column ran at load 6 to 16, against round 4's quieter Mac, so their 10 to 20 % losses are not filed. `/api/wickd` now carries more metrics.
- **MCP.** With `ab`, MCP is beyond its 6,000-a-minute limit, so the 429 answers are what was timed (0.08 to 0.85 ms). The paced rows above are the real ones.
- **Rounds.** One MCP round in three was disturbed: p99 21 to 25 ms.

**TLS** (`ab -f TLS1.2`, 5 s, middle of 3, all at load 6 to 40):

| Path | Keep-alive, 1 / 8 / 32 clients | New connection each time, 1 / 8 / 32 |
|---|---|---|
| `/c/time-server` | 1,783 a second, p50 0.50 / 4,092, p50 1.43 / 8,008, p50 3.59 | 88 a second, p50 4.5 / 449, p50 15.6 / 416, p50 54.5 |
| `/api/wickd` | 3,536, p50 0.19 / 8,667, p50 0.82 / 6,510, p50 4.56 | 414, p50 2.1 / 525, p50 11.9 / 667, p50 39.5 |

- **Head of line:** one keep-alive client while 16 others did handshakes. p99 0.89 / 1.85 / 2.28 ms against 0.66 ms alone. A handshake storm hardly holds others up.
- **Memory:** RSS 11.1 MB → 18.8 MB after the TLS runs.
- **No round 4 number.** Round 4 had no TLS.

**Idle sit** (after a 632-page crawl, nothing armed):

- **The sit was short.** Only 150 s, because of the hour's budget.
- **CPU:** 1.54 → 1.58 s, 0.04 s in 150 s, about **1.0 CPU-second an hour** (round 4: 0.57 s over 10.5 min).
- **Memory:** RSS 16.0 MB flat; heap 2.09 → 1.47 MB as looks were let go (RQ-H4's tick).
- **State folder:** stays at 2.8 KB.

## 7. To 9.5, what no ticket covers, could not test, only the board

**The shortest list to 9.5:**

- RUN-12.
- RUN-13.
- RUN-4 and RUN-5 measured on the board, using the commands at the end of round 4's file. They are unchanged.
- RQ-L7, so that a soak with armed checks can show a real leak again.
- K-40 (a soak and a never-reading-client test in the gate).

RUN-14, RUN-15 and RUN-6's rest are taste-level Lows.

**What no ticket covers yet:**

- **The monitor history at its memory bound over hours.** I armed 16 checks every 5 s, with a 10-minute detail and a 1-hour day, for 44 minutes. But the simulated machine keeps every results file the health tick writes (`health.rs:105`, `simulated.rs:660`). That grows the heap by about 0.25 MB a minute (9.86 → 10.7 MB in 3.3 idle minutes), which drowns the history's own bound. By the code, the bound is under 80 KB for those 16 checks.
- **Memory after one login.** Idle RSS is **28.4 to 29.5 MB** after one login, against the 20 MB budget. Heap in use is 0.9 MB; the 19 MiB Argon2 block is kept by the macOS allocator. This is known as OW-22 (the space study) and in the ARCH file. Only musl decides it; the owner's choice of Argon2 cost is the lever.

**Could not test:**

- A real `systemctl stop` and a watchdog (known: O32).
- Wakeups exactly.
- RQ-M2's race from outside.
- A health drop line actually being lost in RUN-13 (the simulated monitor gave no new drop during the 40 minutes; the loss is shown by the code and the full journal).

**Only the board can show:**

- Memory under musl: idle, after a login, the soak, 128 clients, and RUN-12's 384 MB.
- Flash write time with the journal full (RUN-13 means fewer writes, not more).
- The Wi-Fi page and TLS handshakes on four small cores.
- `wickd blocklist-build` memory with real lists (S-1).

**Known items (not filed again):**

- known: **RQ-L7**. New: 0.25 MB a minute with 16 checks armed, about 360 MB a day; it makes RUN-5 unmeasurable on a Mac.
- known: **OW-22**. A login holds 19 MiB.
- known: **O31**. 166 MB RSS after 128 clients, heap 3.7 MB.
- known: **K-40**.
- known: **O32**.
- known: **RQ-M5's last place** (`main.rs:615`, plus the `pages.rs:296` badge).
- known: **RQ-M3's rest** (P-1, P-2).
- known: **RUN-6's microseconds** (joins lane).

Every server I started (port 8416, settings under `scratchpad/board/run/r5/`) was stopped by its PID. My scripts and raw outputs are in `scratchpad/board/run/r5/`: `matrix5.txt`, `matrix-mem.txt`, `tls-matrix.txt`, `soak6-load.txt`, `soak6-samples.txt`, `soak6-probe.txt`, `soak.py`, `submit.py`, `s1.py`, `h4run.sh`, `mcppace.py`, `term.py`, `cold.py`, `crawl.py`, `sit5.txt`.
