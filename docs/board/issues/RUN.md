# RUN: stability and speed, round 4 (commit 7db7acf, web merge ee61a38)

**Verdict.** The web layer holds the promises it was built and tested for. Over 6.6 million
answers in the matrix and 606,030 in a 20-minute mixed soak, I counted **no broken answer**.
A stop finishes every answer already in flight and exits 0. A kill is undone at the next start.
Oversized heads and bodies are refused at once, trickled heads and bodies are cut on time, and a
panic-free run left `panics_caught` at 0. The steady-state promise does not hold, though, as soon as the
soak does what an owner or an agent does all day: make plans. Proposals are journaled even
when the journal is full, so the journal grows without end (RUN-1). Every new line makes the
next System page view re-check the whole chain (RUN-2). Throughput fell from 1,046 to 385 answers
a second and p99 rose from 31 ms to 623 ms within 12 minutes, before any outside noise. A crowd
of clients that never read holds every connection with no time limit, and nobody else is
answered (RUN-3). Idle memory after every page in all three layouts is 21.3 MB, just over the
20 MB budget on this Mac (RUN-4). Nothing here was measured on the board. The last section says
what a Mac cannot tell and gives the exact commands.

All numbers come from the release binary (SHA-256 `bb1f9bba…f18b9f`), the simulated machine,
`--dev`, plain HTTP on 127.0.0.1/[::1]:8337, on a shared Mac (16 cores). "Middle" means the median
of 3 runs. Everything after 13:03 (soak minutes 14 to 20, the second and third idle crawls, the
single chain-check time) ran while builders compiled (load average 10 to 12). Those timings are
marked *disturbed*. No ticket rests on a disturbed timing alone.

## What I covered

| Area | Count |
|---|---|
| Cold starts timed | 40 (20 with a fresh folder, 20 reusing one) |
| SIGTERM stops under load | 8 runs (5 with 32 clients asking, 3 idle) |
| SIGKILL during the keep window, then start | 1 (pending record undone and journaled) |
| Starts with a half-finished settings folder | 6 kinds (leftover `.wick-new`, truncated job file, truncated, empty pending record, truncated journal, truncated `wickd.json`) |
| Pages crawled for idle memory | 619 per crawl (3 layouts), 3 crawls, all 200 |
| Answer-time matrix | 7 endpoints x 4 client counts x 3 rounds, 8 s each: 6,642,204 answers by `ab`, 0 failed |
| Server's own count vs mine | 6,645,819 vs 6,642,204 + ~3,600 in flight at the runs' ends + ~65 single requests: agree |
| Limits under pressure | per-address limit, global limit (most_connections 8), 64 and 300 slow clients, 20 rounds of oversized heads and bodies under load, chunked 2 MiB bodies, trickled head and body, 1 and 256 never-reading clients, 500 keep-alive connections |
| Soak | 20 min, 8 clients, 9-way mix incl. plan-making and refused posts, 606,030 answers, 41 samples |
| Things that run by themselves | 10.5 min idle; 10.5 min with 3 health checks armed every 5 s; 3 min of /graphs in 3 tabs |
| Many hands | 5 rounds x (16 jobs at once + 16 posts to one job) = 160 posts |
| Caching and gzip | 10 addresses' headers, 4 files unpacked and compared, 7 Accept-Encoding values, 5 If-None-Match values |
| Files read | README, architecture A20/A147/A148/A157-A159/O31/O32, `steady.rs`, `main.rs` (web_server), `config.rs`, `journal.rs`, `pages.rs` (chain check), `no_links.rs`, `health.rs`, `load.rs`, `examples/load.rs`; then `swarm-web.md`, `research-blackbox.md`, `INTEGRATION-LIST.md` |

## My numbers

**Start and stop.** First good answer after spawn: fresh folder, middle **103 ms**, worst 209 ms.
Reused folder: middle **34 ms**, worst 47 ms (wickd itself says 6 to 19 ms; the rest is the process
and my poller). SIGTERM with 32 requests in flight (per-address limit raised): **32 of 32 whole
answers**, exit code 0, the process gone 1.35 s after the signal. Idle stop takes 0.30 to 0.36 s.
Under a steady 32-client load, 0 in-flight answers were cut and new connections were refused.
At the default limit, only 8 of 32 connections from one address are ever served: the other 24
are reset as they connect, which is the per-address rule doing its job. SIGKILL after Apply and
before Keep: the next start prints "applied but never kept; it was undone", journals each undo
step, and the System page says the chain is whole. Half-finished folder: a leftover
`time-server.json.wick-new` is ignored and left in place (RUN-11). A truncated or empty
`pending-apply.json` starts with Apply off and says why. A truncated journal starts. A truncated
job file or a truncated `wickd.json` stops the start with a clear sentence, as architecture
line 200 decides ("wickd does not guess").

**Idle cost.**

| | RSS | Footprint (macOS private) | Threads | Open files |
|---|---|---|---|---|
| Right after start (3 runs) | 14.1 / 14.2 / 14.4 MB, middle **14.2 MB** | 9.0 MB | 5 | 19 |
| After 619 pages in 3 layouts (3 runs) | 21.3 / 22.2 / 20.9 MB, middle **21.3 MB** | 15.0 to 16.3 MB | 5 to 6 | 19 to 20 |
| After sitting 10.5 min | 21.3 MB (flat: +0.03 MB) | 15.5 MB | 5 | 19 |

CPU while sitting 10.5 minutes: **0.10 s** (0.92 s to 1.02 s), about **0.57 s an hour**. `top`
counted about 4 idle wakeups in 20 to 30 s. The keep tick wakes once a second by design. The
state folder stayed at 8 KB and the settings folder at 33 entries.

**Answer times** (`ab -k`, 8 s per run, middle of 3; ms; 0 failed in every run).

| Endpoint | 1 client: /s, p50/p95/p99 | 8 | 32 | 128 |
|---|---|---|---|---|
| Status page `/` (27 to 60 KB) | 166; 5.97/6.36/6.77 | 194; 40.8/42.4/47.3 | 192; 163/169/177 | 181; 647/720/721 |
| Small job page `/c/time-server` (18 KB) | 2,016; 0.49/0.55/0.62 | 12,382; 0.63/0.78/0.94 | 13,267; 2.35/2.97/3.36 | 12,580; 9.7/13.6/15.9 |
| Heavy `/concepts` (271 KB) | 175; 5.64/5.91/6.13 | 592; 13.7/16.8/18.4 | 650; 46.9/65.1/76.0 | 597; 208/238/297 |
| Long form `/c/wireless-network` (144 KB) | 163; 6.08/6.34/6.77 | 259; 30.6/39.3/49.3 | 250; 124/170/191 | 237; 507/538/769 |
| `/style.css?v=` plain (79 KB) | 19,316; 0.050/0.060/0.067 | 41,278; 0.20/0.23/0.26 | 41,584; 0.78/0.90/1.02 | 38,828; 3.3/3.8/4.1 |
| `/style.css?v=` gzip (13.9 KB) | 9,816; 0.100/0.112/0.123 | 12,091; 0.66/0.71/0.76 | 11,940; 2.63/2.84/2.94 | 12,109; 10.5/10.9/11.2 |
| `GET /api/wickd` | 9,772; 0.101/0.111/0.121 | 12,100; 0.65/0.71/0.78 | 12,112; 2.61/2.83/2.96 | 12,024; 10.5/11.3/11.7 |
| MCP `tools/call look` (1 client, 30 calls, at the 60/min limit) | p50 1.17, max 2.17 | - | - | - |

At 32 and 128 clients, `connections_per_address` was raised to 256 and `mcp_calls_per_minute`
to 6000, as the builder did. With default MCP limits, 8 `ab` clients got 81,441 of 81,499 answers
as 429 (the limit at work). One light request is not held up behind heavy pages. `/api/wickd` at
1 client has p50 0.110 ms and p99 0.17 to 0.22 ms while 8 clients load `/`, `/concepts` or the long
form; alone it has p50 0.101 ms and p99 0.132 ms.
**wickd's own count agrees with mine. Its own times agree for pages and do not for the API and files** (RUN-6).

**Limits under pressure** (default limits unless said otherwise).

| Pressure | What happened | Who suffered, for how long |
|---|---|---|
| 12 idle connections from one address | the 9th to 12th closed at once | that address only; the next client from it served 1.1 to 6 ms after the 8 closed |
| Global limit (`most_connections` 8, 8 held keep-alive) | the next client waits in the backlog | it waited 4.44 to 4.46 s, until keep-alive freed a slot; then 0.9 ms |
| 64 slow clients from [::1], one normal client | 1,143 to 1,148 opened, 1,088 to 1,105 cut, longest 3.52 to 3.54 s | normal client p50 0.67 ms, p99 6.39 to 6.62 ms (alone: 0.67 / 6.51); nobody |
| 64 / 300 slow clients, per-address 256 | 256 held at once; the rest wait | normal client p99 0.73 / 0.75 ms; max 1.4 ms / **1.93 s** at 300 |
| Oversized: 2 MiB body, 60/120 header lines, 20/200 KiB header, 20 rounds, under load | 413, 431, 431, 431, 431 every time; chunked 2 MiB body to a page or to `/mcp`: 413 at once | normal client p50 0.52, p99 0.58, max 1.13 ms; nobody |
| Trickled body / trickled head | 408 at 5.0 s / 3.6 s | nobody |
| 500 idle keep-alive connections, per-address 256 | 256 served, 128 in the backlog, 116 refused by the kernel | a new client failed (backlog full) until keep-alive freed slots at about 5 s; then served |
| A client that never reads (400 pipelined `/concepts`) | its connection still ESTABLISHED on wickd's side after 181 s | others fine (one address holds 8 at most) |
| **256 clients that never read** (per-address 256, i.e. 32 addresses at the default) | every connection held; RSS 14 MB to **274 MB**, not given back | **every other client timed out (20 s) at 2, 30 and 60 s**; served at once after they left (RUN-3) |

**Soak** (20 min, 8 clients, connections_per_address 16): `/`, a job page among 10, `/concepts`,
the stylesheet plain and gzip, `/api/wickd`, `/graphs`, a valid settings post (303 to a plan),
a refused one (200 with the problem). **606,030 answers, 0 broken, 0 unexpected statuses.**

| | First (1 s) | 2 min (64 s) | Last (20 min) | Slope after minute 2 |
|---|---|---|---|---|
| RSS | 14.3 MB | 32.6 MB | 37.0 MB | +0.23 MB/min, mostly early (35.9 at 5.5 min) |
| Footprint | 10.8 MB | 17.2 MB | 15.6 MB | falling |
| Threads | 13 | 13 | 13 (5 after the load) | flat |
| Open files | 28 | 27 | 28 | flat |
| State folder (journal) | 20 KB | 1.2 MB | **11.3 MB** | **+0.58 MB/min, without end** (RUN-1) |
| Settings folder entries | 34 | 35 | 38 | stops at 4 put-aside journal files |
| Answers a second / p99 | 1,046 / 31 ms (min 1) | 1,017 / 45 ms | 385 / 623 ms (min 12, before noise); 204 / 1,191 ms (min 20, *disturbed*) | **falling all the way** (RUN-2) |
| wickd CPU | 0.1 s | 2 min 15 s | 36 min 37 s | about 1.8 cores for 200 to 1,000 answers a second |

**Things that run by themselves.** Idle, nothing armed: 0.57 CPU-seconds an hour. With 3 checks
armed every 5 s (ping, DNS, HTTP; simulated probes): 0.06 s to 0.20 s over 630 s, about **0.8
CPU-seconds an hour**. RSS went from 15.1 to 16.7 MB and the state folder stayed at 12 KB. The
monitor's history at its largest settings (`history_kept` 1000, 48 h, 8192 KiB) grew by only
1.6 MB in 10 minutes. Ten minutes cannot show where it stops: its 2 to 8 MiB bound
(`history_memory_most_kib`) needs hours (could not test). `/graphs`: the page refreshes at 2 s
at the fastest (`every=1` gives 10). Three tabs asking every second for 3 minutes (270 loads)
used 0.24 CPU-seconds (about 0.9 ms a load). RSS stayed at 15.3 to 15.4 MB, and stayed there after
watching stopped.

**Many hands.** 16 posts to 16 different jobs at the same moment: 16 x 303 in every round,
slowest 16 to 17 ms. 16 posts to the System job, each a different router name, at the same
moment: 16 distinct plans in every round, **0 plans mixing two requests**, slowest 4 to 5 ms. No
deadlock and no timeout. (At the default per-address limit, 16 posts from one address get 8
connections reset. A household's devices each have their own address, so this did not get a ticket.)

**Caching.** `/style.css?v=<version>`, the skins and `/keep.js?v=` answer `public,
max-age=31536000, immutable`. Unversioned or stale `?v=` answers `no-cache` with the ETag, and
`If-None-Match` with the tag answers 304. Pages and `/api/wickd` answer `no-store`. gzip goes
only to a client that asks: style 79,089 to 13,888 bytes, blue-tabs 17,837 to 4,040, dark-bar
20,695 to 4,708, each **byte-identical** after `gunzip`. keep.js (435 bytes) is sent plain, as the
1 KiB floor says. Exceptions are in RUN-8.

## Tickets

| id | severity | kind | title |
|---|---|---|---|
| RUN-1 | High | bug | The journal grows without end while plans are made: 6.67 MB against a 1 MB limit after 20 minutes |
| RUN-2 | High | bug | Any new journal line makes the next System page re-check the whole chain; the soak slows down minute by minute |
| RUN-3 | High | bug | Clients that never read hold connections with no time limit: 256 of them stop wickd answering anyone and take RSS to 274 MB |
| RUN-4 | Medium | bug | Idle RSS after every page in three layouts is 21.3 MB (budget 20 MB; README says 14.9 MB) |
| RUN-5 | Medium | bug | Soak memory 37.0 MB against the builder's 25.8 MB |
| RUN-6 | Medium | bug | wickd's own answer times miss the wait before a request is read: API p50 1 ms on the Status page while clients wait 10.5 ms |
| RUN-7 | Low | debt | The Status page is answered one at a time: about 190 a second whatever the clients, p50 647 ms at 128 |
| RUN-8 | Low | bug | gzip and 304 negotiation: `gzip;q=0.0` still gets gzip; `GZIP` and weak ETags are not recognised |
| RUN-9 | Low | debt | A gzip answer hashes the whole stylesheet on every request: half the plain throughput |
| RUN-10 | Low | debt | The load maker reads answer heads a byte at a time, so its tables measure the client |
| RUN-11 | Low | debt | A `<file>.wick-new` left by an interrupted write stays in the settings folder forever |

### RUN-1 · High · The journal grows without end while plans are made: 6.67 MB against a 1 MB limit after 20 minutes
- **Kind:** bug
- **Where:** `packages/router/src/journal.rs:234-254` (`note`), `:470` (`room_for_one_more`), `:493` (`rotate_if_full`); lines from `server/src/lifecycle.rs:662` ("the owner proposed a change to …")
- **Seen:** soak, 8 clients, 1 in 30 requests a valid settings post. After 4 minutes there were 4 put-aside files of 1 MB each, all younger than `journal_keep_days`, so rotation stopped. `journal.log` then kept growing: 1.36 MB at 6 min, **6,665,150 bytes at 20 min**. The state folder went from 1.2 MB (2 min) to 11.3 MB (20 min), +0.58 MB a minute, and it never flattened. Each line is a "proposed a change" line with a plan id. `note` drops only lines whose plan is `NO_PLAN` when the journal is full. A plan line is always written, even though a proposal changes nothing.
- **Expected:** README's `journal_keep_days`: "until then, lines that record no change are not written when the journal is full". The journal.rs header: "a flood of lines … can fill neither the disk …". A proposal records no change. Only apply, step, keep and undo lines change the router.
- **To see it:** 1. Start wickd with `--dev` and a fresh folder. 2. POST `/c/time-server` with `csrf=…&serve=off&serve=on&networks=br-wick` about 10 times a second (or run my `run/soak.py 127.0.0.1 8337 8 20`). 3. `ls -la <settings>/state` every minute.
- **Smallest fix:** when the journal is full, treat "proposed" and "refused" lines like `NO_PLAN` lines (count them, write the one "not written" line), and write only lines that record a change. Better still, cap the current file at `journal_most_kib` x 2 whatever the line.
- **Checks when fixed:** a journal test that writes 10,000 proposal lines into a full journal whose files are young, and asserts the total size stays under `(journal_files_kept + 1) x journal_most_kib` plus one line. Repeat the soak: the state folder stops growing by minute 5.

### RUN-2 · High · Any new journal line makes the next System page re-check the whole chain; the soak slows down minute by minute
- **Kind:** bug
- **Where:** `server/src/pages.rs:740-786` (`chain_facts_for`, `CHAIN_RECHECK`); A159
- **Seen:** the kept check is reused only while the journal looks the same, and any new line changes its look. In the soak, a new line arrived every ~16 ms (RUN-1), so nearly every System page view (1 in 30 requests, 10 job pages in turn) re-read and re-hashed every file under one mutex. Before outside noise, throughput fell 1,046 → 1,017 → 979 → 799 → 701 → 597 → 554 → 504 → 463 → 418 → 424 → 385 answers a second over minutes 1 to 12, and p99 rose 31 → 623 ms. wickd used 36.6 CPU-minutes in 20 minutes. Mid-soak, `/c/system` took **0.44, 0.31 and 0.81 s**, while the same page took 1.2 to 1.7 ms on a fresh instance at the same time. After the soak, with 10.9 MB of journal: 1.6 ms while unchanged, **139 ms right after one new line** (*disturbed*). The cost grows with the journal, and RUN-1 makes the journal grow without end. On the board's small cores it will be several times slower.
- **Expected:** A159 promises the check is kept for up to 60 s. Black-box H1 (round 3) was closed on that promise: a System page view must not re-verify the whole journal. A busy router writes lines all the time (agent calls, logins, health checks turning, plans).
- **To see it:** 1. Make the journal a few MB (RUN-1 steps). 2. Keep posting one plan a second. 3. `curl -w '%{time_total}' /c/system` a few times.
- **Smallest fix:** check incrementally. Keep the last verified line's hash and its file offset, and on a new look verify only the lines after it. Re-verify everything only when a file shrank, its time moved back, or `CHAIN_RECHECK` passed. Then hold the mutex only for the bookkeeping, not the reading.
- **Checks when fixed:** a test with a 4 MB journal, one appended line and one page view, asserting fewer than 2 KB were hashed (or the view takes < 5 ms). Repeat the soak: throughput at minute 20 is within 10 % of minute 2.

### RUN-3 · High · Clients that never read hold connections with no time limit: 256 of them stop wickd answering anyone and take RSS to 274 MB
- **Kind:** bug
- **Where:** `server/src/main.rs:816-828` (`web_server`): `client_request_timeout`, `client_disconnect_timeout` and `keep_alive` are set. No limit applies to an answer the client does not take. `answer_time_seconds` ends when the answer is ready, not when it is sent.
- **Seen:** (a) one client pipelined 400 `GET /concepts` with a 4 KB receive buffer and read nothing. wickd's side of the connection was still `ESTABLISHED` at 0, 15, … **181 s**. (b) With `connections_per_address` 256 (equal to 32 home devices at the default 8), 256 such clients held every slot. A normal `GET /api/wickd` **timed out after 20 s at 2 s, 30 s and 60 s**. RSS went from 14 MB to **280,592 KiB** and stayed there after they left. Service came back at once when they closed.
- **Expected:** A147: "pages and its MCP endpoint keep answering under load, slow clients and bad input … every limit (connections, request size, time per request, keep-alive) is a named parameter". A slow reader is the other half of Slowloris. Each limit that guards slow senders needs a match for slow receivers.
- **To see it:** 1. Run wickd with `{"tuning":{"connections_per_address":256}}`. 2. Open 256 connections, each with `SO_RCVBUF` 2048, send 60 pipelined `GET /concepts` on each, and never read. 3. `curl -m 20 /api/wickd`. (My script is inline in the run log; any 30-line Python does it.)
- **Smallest fix:** a send time limit, a named parameter (say `answer_send_seconds`, default 30). A connection whose answer has made no progress for that long is closed. Stop reading pipelined requests while one answer is unsent, so one connection never buffers more than one answer.
- **Checks when fixed:** a `web_tests.rs` test. Open `most_connections` non-reading connections, assert a new client is answered within `answer_send_seconds` + 1 s, and assert RSS returns within 2 MB of its start.

### RUN-4 · Medium · Idle RSS after every page in three layouts is 21.3 MB (budget 20 MB; README says 14.9 MB)
- **Kind:** bug
- **Where:** budget A20; README "The gates" ("idle memory 12.0 MB after start and 14.9 MB after that walk")
- **Seen:** three fresh starts, each crawled on 619 pages (every link in the Tabs, Side menu and Simple layouts), then left 2 s or 10 minutes: RSS **21.3, 22.2, 20.9 MB** (middle 21.3). After start: 14.1, 14.2, 14.4 MB (builder 12.6). macOS footprint 15.0 to 16.3 MB. It stayed at 21.3 MB after 10.5 minutes idle.
- **Expected:** idle RSS under 20 MB (A20), on the same measure README uses.
- **To see it:** start, then `run/crawl.py 8337` three times with the cookie `wick_layout=` tabs/sidebar/simple, then `ps -o rss= -p <pid>`.
- **Smallest fix:** first find what stays (the answer histories are 24 B x 1000 x 5; the pictures, the concepts index and the look cache are candidates). Then measure on the board (musl), where RSS may come back. The budget is the board's, so a board number decides.
- **Checks when fixed:** the board commands below give `VmRSS` after the same crawl, under 20 MB.

### RUN-5 · Medium · Soak memory 37.0 MB against the builder's 25.8 MB
- **Kind:** bug
- **Where:** `docs/judging/swarm-web.md` "The 30-minute soak"; O31
- **Seen:** my 20-minute soak (8 clients with plan posts, see above): RSS 32.6 MB at 2 min, 35.9 at 5.5 min, 37.0 at 20 min. The builder measured 25.0 → 25.8 MB over 30 min without plan posts or job pages. After my answer matrix (128 clients on 271 KB pages), RSS was **155.5 MB** and the footprint peaked at **93.1 MB**. The builder reports 35 to 50 MB after 128 clients. That is O31's case with worse numbers (known: O31).
- **Expected:** the builder's 25.8 MB; the 20 MB budget is idle-only.
- **To see it:** run `run/soak.py` and `run/sample.sh` as in this file.
- **Smallest fix:** RUN-2 removes most of the journal re-reading's allocations. Then re-measure on the board before choosing O31's lever.
- **Checks when fixed:** the soak on the board, RSS at minute 2 and 20 within 2 MB.

### RUN-6 · Medium · wickd's own answer times miss the wait before a request is read: API p50 1 ms on the Status page while clients wait 10.5 ms
- **Kind:** bug
- **Where:** `server/src/steady.rs:440` (time starts when the request reaches the middleware), `:293` and `:704` (`div_ceil(1000)`); A147, A148
- **Seen:** the last 1000 API answers of the matrix came at 128 clients. My client measured p50 10.5 ms and p99 11.7 ms; `/api/wickd` said `answer_p50_api` 1 ms and p99 1 ms. For pages, where the wait is inside the handler (the blocking pool), the two agree (507 ms vs my 507 ms). Every answer under 1 ms shows as 1 ms, so the API and files show 1/1/1 when the real values are 0.10/0.11/0.12 ms. The monitor's auto check (A148: "an answer time's p99 rise well above its usual value") cannot see a saturated worker: 10x slower to clients, unchanged on its own page.
- **Expected:** A147: wickd "measures its own answer times … and shows them". The owner wants "the p99, or the drop in speed or service … visible in the UI".
- **To see it:** `ab -k -c 128 -t 8 /api/wickd` with `connections_per_address` 256, then `curl /api/wickd`.
- **Smallest fix:** time from the connection's first byte (actix `on_connect` stores an `Instant` in the connection's extensions; a keep-alive request uses the moment its head was parsed). Keep microseconds, or round to 0.1 ms, in the Reading.
- **Checks when fixed:** a `web_tests.rs` test that holds the worker busy for 50 ms and asserts the next request's recorded time is ≥ 50 ms.

### RUN-7 · Low · The Status page is answered one at a time: about 190 a second whatever the clients, p50 647 ms at 128
- **Kind:** debt
- **Where:** the Status page handler (`/`); its monitor cards and answer-times picture
- **Seen:** 166, 194, 192 and 181 answers a second at 1, 8, 32 and 128 clients (p50 5.97 / 40.8 / 163 / 647 ms). `/concepts`, which is 10 times larger, scales from 175 to 650 a second. Other requests are not held up (the head-of-line test above). The page also grows from 27 KB to 60 KB as the answer-times picture fills (bounded by `answer_times_kept`).
- **Expected:** not a stated promise. It is the page every visit starts on, and two people with three tabs each queue on one lock.
- **To see it:** `ab -k -c 8 -t 8 http://…/`.
- **Smallest fix:** find the lock held while drawing (likely the monitor or the steady histories). Copy what is needed, let go, then draw.
- **Checks when fixed:** at 8 clients, `/` throughput at least 3 times the 1-client number.

### RUN-8 · Low · gzip and 304 negotiation: `gzip;q=0.0` still gets gzip; `GZIP` and weak ETags are not recognised
- **Kind:** bug
- **Where:** `server/src/steady.rs:527-536` (`AssetAsk::of`)
- **Seen:** `Accept-Encoding: gzip; q=0.0` and `gzip;q=0.000` get `Content-Encoding: gzip`. The trimming turns `q=0.0` into `q=0`, not `q=`. `GZIP` gets plain. `If-None-Match: W/"0be9b260562e647c"` gets 200 with the full 79,089 bytes.
- **Expected:** RFC 9110 §12.4.2: qvalue 0 means "not acceptable", and `0.0`/`0.000` are valid spellings. §8.4.1: content codings are case-insensitive. §13.1.2: If-None-Match uses weak comparison.
- **To see it:** `curl -sD- -o/dev/null -H 'Accept-Encoding: gzip;q=0.0' '/style.css?v=<v>'`.
- **Smallest fix:** parse q as a number (`q.parse::<f32>() == Ok(0.0)`), compare codings ignoring case, and strip `W/` before matching.
- **Checks when fixed:** a unit test with those five header values.

### RUN-9 · Low · A gzip answer hashes the whole stylesheet on every request: half the plain throughput
- **Kind:** debt
- **Where:** `server/src/steady.rs:547-561` (`gzipped`: `plain.hash(&mut hasher)` per request)
- **Seen:** 1 client: plain 19,316 a second, p50 0.050 ms; gzip 9,816 a second, p50 0.100 ms, though the gzipped bytes are made once. At 8 to 128 clients, gzip is a third of plain (12,091 vs 41,278).
- **Expected:** the doc comment says "compressed once … then reused". The bytes are, but the 79 KB SipHash is not.
- **To see it:** the two `ab` runs above.
- **Smallest fix:** key the store by path and `asset_version()` (already a hash of every static file's bytes), and drop the per-request hash.
- **Checks when fixed:** gzip throughput within 20 % of plain at 1 client.

### RUN-10 · Low · The load maker reads answer heads a byte at a time, so its tables measure the client
- **Kind:** debt
- **Where:** `server/src/load.rs:94-133` (`read_answer`, `read_chunks`: one `read` call per byte)
- **Seen:** the same server and page (`/c/time-server`) at 8 clients: load maker 2,362 a second, p50 3.51 ms; `ab` 12,382 a second, p50 0.63 ms. The builder's many-clients table (1,199 to 1,479 a second) and the soak's p50 are client-bound. That hides changes of the server's own speed in either direction.
- **Expected:** a load tool much faster than the server it measures.
- **To see it:** `load --address [::1]:8337 --paths /c/time-server --clients 8 --seconds 4`, then `ab -k -c 8 -t 4` on the same page.
- **Smallest fix:** wrap the stream in a `BufReader` once per connection.
- **Checks when fixed:** load and `ab` within 20 % on the same page.

### RUN-11 · Low · A `<file>.wick-new` left by an interrupted write stays in the settings folder forever
- **Kind:** debt
- **Where:** `packages/router/src/no_links.rs:172-193` (`write_without_links`); start-up
- **Seen:** a `time-server.json.wick-new` placed in the folder (what a power cut between write and rename leaves) is ignored at start and still there after the run. It is cleaned only by the next write of that job.
- **Expected:** a start cleans its own half-written files, or says so on the System page. A backup made meanwhile does not need it.
- **To see it:** put `{"way":"chr` in `<settings>/time-server.json.wick-new`, start, `ls`.
- **Smallest fix:** at start, remove `*.wick-new` in the settings and state folders and journal each one.
- **Checks when fixed:** a start test with a leftover file.

## Known items (not filed again)

- known: lead's round-4 note "HEAD on any path answers 405" (INTEGRATION-LIST). Confirmed on `/`, `/c/time-server`, `/api/wickd`, `/style.css`, `/concepts`, `/graphs`. An uptime check that uses HEAD (`curl -I`) sees the router as broken.
- known: O31 (memory under a crowd). New numbers: RSS 155.5 MB and footprint peak 93.1 MB after 128 clients on 144 to 271 KB pages, and 274 MB with 256 non-reading clients (RUN-3).
- known: O32 (watchdog). Not tested; the Mac has no systemd.
- known: black-box H1 (System page re-verifies the chain). The kept check fixes the quiet case only; RUN-2 is the busy case.
- known: black-box (2), Argon2 on every token MCP call. Not re-measured: my runs used `--dev`.

## Could not test

- The monitor history's memory at its bound (`history_memory_most_kib`): needs hours of armed checks.
- TLS: every run was plain HTTP on loopback; the board serves HTTPS beyond loopback.
- A real `systemctl stop` (75 s `TimeoutStopSec`) and restart after a crash.
- Wakeups exactly: macOS `top` gives only a rough idle-wakeup count.

## Builder's number / my number

| Claim (swarm-web.md, UNDER-TEST-2) | Builder | Me |
|---|---|---|
| wickd's own start time | ~18 ms (3.4 ms later start) | 6.5 to 20.8 ms printed; spawn to first answer 103 ms fresh, 34 ms reused (middle) |
| Spawn to first answer, later start | 10.4 to 11.0 ms | 34 ms middle, 47 ms worst (my poller in Python adds some) |
| Idle RSS after start | 12.6 MB | 14.2 MB (middle of 3) |
| Idle RSS after every page | 14.9 MB (README) | 21.3 MB (middle of 3) — RUN-4 |
| RSS after 128 clients | 35 to 50 MB | 155.5 MB RSS, 93.1 MB footprint peak |
| Soak RSS | 25.0 → 25.8 MB (30 min) | 32.6 → 37.0 MB (20 min) — RUN-5 |
| Soak broken answers | 0 of 1.46 M | 0 of 606,030 |
| Soak p99 per minute | 44 to 71 ms | 31 → 623 ms by min 12 — RUN-2 (different mix: plan posts) |
| 64 slow clients, normal client p99 | 6.85 ms | 6.39 to 6.62 ms |
| Slow clients opened / cut / longest | 256 / 192 / 3.54 s (per-address 256) | 256 / 192 / 3.54 s |
| Oversized requests | 413 / 431 | 413 / 431, also chunked, under load |
| Graceful stop | in-flight answer finishes | 32 of 32 finish, exit 0, 1.35 s |
| `/c/time-server` p50 / p99 (contended) | 0.72 / 1.11 ms | 0.49 / 0.62 ms at 1 client; 0.63 / 0.94 at 8 |
| Gzip stylesheet | 74,191 → 13,123 B | 79,089 → 13,888 B, byte-identical |
| Answer-times memory | 24 B each, 120 KB at default | not separable from RSS here |

## What a Mac cannot tell, and the commands for the board

A Mac cannot tell four things:

- **The musl allocator.** It gives freed memory back differently from macOS, so every RSS number here (RUN-4, RUN-5, O31, RUN-3's 274 MB) may be better or worse on the board.
- **A slow flash card.** Every journal line is an append, every settings write is `sync_all` plus a folder flush, and RUN-1 makes about 10 lines a second. Flash write latency and wear show only there.
- **Four small cores.** The board is roughly 3 to 6 times slower per page than this Mac. The chain check (RUN-2: 139 ms here with 10.9 MB) and the Status page lock (RUN-7) scale with that.
- **Real programs.** Commands run through the root helper and HTTPS handshakes; here, looks come from fixtures and the connection is plain HTTP.

Run as the owner on the board, with wickd under systemd and logged in (the board build has no `--dev`):

```sh
# 0. what is running
P=$(systemctl show -p MainPID --value wickd); echo $P

# 1. start: wickd's own line, and spawn to first answer (20 times, take the middle)
for i in $(seq 1 20); do
  sudo systemctl restart wickd; t0=$(date +%s%N)
  until curl -sk -o /dev/null -w '%{http_code}' https://10.77.0.1:8088/login | grep -q 200; do sleep 0.01; done
  echo $(( ($(date +%s%N)-t0)/1000000 )) ms
done
journalctl -u wickd -n 20 | grep 'started in'

# 2. stop: time and exit code
time sudo systemctl stop wickd; systemctl show -p ExecMainStatus wickd; sudo systemctl start wickd

# 3. idle cost: memory, threads, files, CPU ticks and context switches now and 600 s later
P=$(systemctl show -p MainPID --value wickd)
grep -E 'VmRSS|VmHWM|Threads|voluntary_ctxt' /proc/$P/status; ls /proc/$P/fd | wc -l
awk '{print "utime",$14,"stime",$15}' /proc/$P/stat; sleep 600
grep -E 'VmRSS|voluntary_ctxt' /proc/$P/status; awk '{print "utime",$14,"stime",$15}' /proc/$P/stat
getconf CLK_TCK

# 4. after every page once (from a laptop at home; COOKIE from a login in the browser)
#    run crawl.py from this folder against https, or click every menu item, then step 3 again

# 5. the load maker for the board (on the laptop, then copy)
cargo build --release --example load -p wickd --target aarch64-unknown-linux-musl
scp target/aarch64-unknown-linux-musl/release/examples/load board:/tmp/load
#    on the board (loopback; wickd must also listen on 127.0.0.1:8088, tls off on loopback):
/tmp/load --address 127.0.0.1:8088 --cookie "$COOKIE" --clients 1,8,32 --seconds 10 --pid $P \
  --paths /c/time-server,/api/wickd,/,/concepts
/tmp/load --address 127.0.0.1:8088 --cookie "$COOKIE" --clients 8 --soak-minutes 20 --pid $P \
  --paths /,/c/system,/c/time-server,/api/wickd,/style.css
#    meanwhile, every 30 s:
while sleep 30; do date +%T; grep VmRSS /proc/$P/status; ls /proc/$P/fd | wc -l; du -sk /var/lib/wick; done

# 6. RUN-2 on the board: the System page right after one new line
curl -sk -o /dev/null -w '%{time_total}\n' -b "$COOKIE" https://10.77.0.1:8088/c/system   # twice: kept
#    make any plan on a page (a new journal line), then:
curl -sk -o /dev/null -w '%{time_total}\n' -b "$COOKIE" https://10.77.0.1:8088/c/system

# 7. the flash: how long one journal append with fsync and one settings write take
sudo strace -f -T -e trace=fsync,fdatasync,rename -p $P   # while proposing and keeping one change
```

Every server, sampler and load I started has been stopped by PID; `lsof -iTCP:8337` shows nothing.
My scripts and raw outputs are in `.../scratchpad/board/run/` (`matrix.txt`, `soak-load.txt`,
`soak-samples.txt`, `idle-sit.txt`, `hc-samples.txt`, `cold.py`, `term.py`, `term2.py`,
`pressure.py`, `soak.py`, `hands.py`, `crawl.py`, `sample.sh`).
