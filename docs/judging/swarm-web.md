# Swarm: web (the web server's stability promise, A147)

Member: web. Worktree `wick-router-s10`, branch `dev/swarm-web`, from `640be66`, with
`dev/firmware` merged in at `a180e92` (the monitor's merge). Port 8322, the simulated machine
only, settings under the swarm's scratch folder. Every number below was measured on the
owner's Mac (M4, 16 cores, shared with the rest of the swarm: load average 13 to 23 while
measuring), never on the board.

## In plain words

wickd's pages and its agents' door now keep answering when something goes wrong:

- Every limit of the web server has a name, a plain help line and safe bounds, and is shown
  where wickd's settings are shown (the "How a change happens" page) and in the concepts
  index.
- A bug in a page (a panic) is answered "500, wickd hit a bug", written in the journal once,
  by file and line, never with the bug's own message; the connection, the worker and every
  other request go on. The root helper does the same, and no longer gets stuck "busy".
- wickd times every answer it gives, by kind (pages, API, MCP, files, logging in), and the
  Status page shows the usual (p50) and slow (p95, p99) times beside the monitor's cards,
  drawn with the monitor's picture of a history. The same numbers are metrics at
  `GET /api/wickd`.
- A load generator written in plain Rust (no installs) measured it under 1, 8, 32 and 128
  clients, a slow-client attack, oversized requests and a 30-minute soak; a short version of
  each runs in the tests, so `scripts/check.sh` keeps the promise honest.
- A stop lets answers in flight finish (within `stop_wait_seconds`), and the unit starts wickd
  again after a crash.
- The research findings given to this member are fixed (the lifecycle held across slow work,
  journal writes on the async worker, an unbounded thread pool), and two asks from the lead
  (static files cached and gzipped).

## 1. What was built (files)

| File | What |
|---|---|
| `server/src/steady.rs` (new) | The outermost middleware (`steady`): head limits (431), a body declared too large (413 at once), the time limit (503 + `Retry-After`), a panic caught as 500 with the hardening headers and journaled once a minute per place (`catch`, `watch_panics`), each answer timed by `Kind` into bounded `History`s; the card (`card`, `with_pictures`), the metrics (`metrics`, `GET /api/wickd`); static files' version, ETag, `immutable`/`no-cache`, 304, gzip (`asset_version`, `asset_url`, `cached`, `gzip`, `crc32`). Test-only routes `/test/panic`, `/test/panic-in-body`, `/test/slow`. |
| `server/src/config.rs` | Six new parameters (section 2). |
| `server/src/main.rs` | `web_server` (the one builder, used by `serve_forever` and the tests), `WebLimits`, connections closed as they open counted, `StartSteps` (each start step's time, said once wickd answers), `note_off`/`wrong_password_off` (journal lines from async code on a blocking thread), `Wick.machine`, `Wick.steady`, `Wick.chain_checked`. |
| `server/src/web_tests.rs` (new) | The real server, on 127.0.0.1 at a port of its own (section 3). |
| `server/src/load.rs` (new), `server/examples/load.rs` (new) | The load generator: std threads and TCP, HTTP/1.1 keep-alive, Slowloris, oversized requests, RSS by `ps`. The example refuses any address that is not loopback. |
| `server/src/helper.rs` | The socket loop (`serve_on`): a request's place given back by a guard even on a panic (`Turn`), the panic caught, answered and journaled, a thread that cannot start journaled. |
| `packages/router/src/journal.rs` | `recent` reads the tail after the lock is let go; `append` writes a line and its newline in one write (RQ-M4). The verify path is untouched. |
| `server/src/pages.rs` | The chain check before the lifecycle, kept while the journal looks the same (`chain_facts_for`, `ChainChecked`); `draw` lets the lifecycle go before the journal tail, the glance and the HTML; `guard_not_running` uses the cached guard fact; async journal lines off the worker; the answer-times card on the Status page; its pictures after the monitor's. |
| `server/src/lifecycle.rs` | `guard_runs` (the guard fact, read at most once per `GUARD_FACT_REUSE`, shared by the banner and the cards); `journal_chain` removed (the chain is checked off the lifecycle). |
| `server/src/guard.rs` | `Refusal::response_to`: MCP refusals as JSON-RPC errors, 429 with `Retry-After: 60`; the wrong-token journal line written inside the existing blocking call. |
| `server/src/account.rs`, `mcp.rs`, `new_end.rs` | Journal lines from async code through `note_off` (RQ-M4). |
| `server/src/graphs.rs` | The live graphs read the machine kept in `Wick`, not through the lifecycle (RQ-H2). |
| `server/src/look.rs` | `glance_ways` + `glance_with`: the skinned frame's four machine reads made after the lifecycle is let go. |
| `server/src/html.rs` | URLs only: the stylesheet, the skin and the countdown script linked by their version. |
| `server/systemd/wickd.service` | Added `TimeoutStopSec=75` (above the longest `stop_wait_seconds`, 60). |
| `Cargo.toml`, `server/Cargo.toml`, `Cargo.lock` | `miniz_oxide =0.8.9` (deflate, pure Rust; section 6). |
| `docs/engineering/concepts.md` | The generated parameter table gains the six new rows. |

## 2. Every limit, named

| Limit | Parameter | Default | Bounds | Where it acts |
|---|---|---|---|---|
| Connections at once | `most_connections` | 256 per worker | 8 to 4,096 | actix `max_connections` (more wait in the kernel's queue) |
| Connections from one address | `connections_per_address` | 8 | 1 to 256 | `guard::Slots`; the rest closed as they open, **counted** (new) |
| Largest body | `request_limit_kib` | 64 | 4 to 1,024 | guard (413 on what arrives); **413 at once when Content-Length says more** (new, `steady`) |
| Header lines | `most_headers` (new) | 48 | 16 to 96 | `steady` (431); actix's own ceiling is 96 |
| Head size | `header_limit_kib` (new) | 16 | 4 to 64 | `steady` (431); actix's own ceiling is a 128 KiB head |
| Time for one answer | `answer_time_seconds` (new) | 120 | 30 to 900 | `steady` (503, `Retry-After: 5`); keep it above 4 x `command_time_limit_seconds` (a job's look may take that long) |
| Time to send the head | `request_timeout_seconds` | 3 | 1 to 60 | actix (408, then closed): the slow-client cut |
| Time to send the body | `body_timeout_seconds` | 5 | 1 to 60 | guard (408) |
| Time to say goodbye | `disconnect_timeout_seconds` | 2 | 1 to 60 | actix |
| Keep-alive | `keep_alive_seconds` | 5 | 1 to 300 | actix |
| Agent and API calls per minute | `mcp_calls_per_minute` | 60 | 1 to 6,000 | guard (429; now with `Retry-After` and, at `/mcp`, a JSON-RPC body). Checked: tested in `guard.rs` |
| Threads for slow work | `blocking_threads` (new, RQ-L5) | 8 per worker | 2 to 64 | actix `worker_max_blocking_threads` (it was 512 / cores, unbounded in practice) |
| Time to finish when stopping | `stop_wait_seconds` (new) | 10 | 1 to 60 | actix `shutdown_timeout`; the unit waits 75 s |
| Answer times kept | `answer_times_kept` (new) | 1,000 per kind | 100 to 10,000 | `steady` (24 bytes each: 120 KB for five kinds at the default, 1.2 MB at the most) |
| Workers | `workers` | 1 | 1 to 16 | actix |

The listen backlog is the standard library's (128), since wickd opens its sockets itself before
the web server starts (BD-06); not a parameter.

## 3. Tests

In `server/src/web_tests.rs`, on the real server (`web_server`) with one worker, all in the
gates (about 7 s together):

- `a_panic_is_answered_500_journaled_once_without_its_secret_and_the_server_goes_on`: 500
  with every hardening header; the same keep-alive connection answers `/style.css` and
  `/c/system` after it; a panic while a body is being sent ends only that connection and a
  new connection is answered (the worker is back: the runtime catches a task's panic); one
  journal line for three panics at one place, with the method, path and `file:line`, never the
  test's secret or the query; three panics and their 500s counted.
- `many_clients_slow_clients_and_oversized_requests_never_stop_the_answers`: 1, 8 and 32
  clients for 0.8 s each, none broken, no status 400 or above; 16 slow clients (a byte every
  50 ms) while one normal client asks for 1.5 s: none broken, its p99 under a named bound
  (`NORMAL_CLIENT_P99_DURING_ATTACK`, 1 s in a debug build), every slow client cut within the
  head time + 1.5 s; a 128 KiB body 413, 60 header lines 431, a 20 KiB header 431, 120 lines
  431 (actix), and the server answers after; `/api/wickd` answers.
- `an_address_with_too_many_connections_has_the_rest_closed_and_counted`.
- `an_answer_that_takes_too_long_is_cut_with_503_and_the_server_goes_on`.
- `a_graceful_stop_lets_an_answer_in_flight_finish_within_the_stop_wait`: a 1 s answer in
  flight finishes 200, the stop takes under the stop wait, no connection after.
- `the_unit_restarts_wickd_after_a_crash_and_waits_longer_than_the_stop_wait`: reads
  `wickd.service` (`Restart=on-failure`, `RestartSec` at most 10, `TimeoutStopSec` above the
  largest `stop_wait_seconds`).
- `static_files_are_cached_by_their_version_gzipped_and_pages_never_cached`: versioned
  `immutable`, unversioned `no-cache` + ETag, an old version not kept, 304 with no body and the
  hardening headers, gzip unpacks to the same bytes, `q=0` honoured, a page `no-store` and
  linking the versioned stylesheet, the Status page carrying the card and its picture.
- `a_form_post_from_our_own_page_passes_and_origin_null_stays_refused` (the lead's
  referrer-policy fix, through the whole server: our own origin 303, `Origin: null` 403).

In `steady.rs`: kinds by path, bounded histories summarised through `core::history`, metrics
with both names and times rounded up, time formatting, one journal line per place per
minute, the card's words, the gzip format and CRC-32 check value, the journal's path
cleaning. In `helper.rs`: `a_panic_answering_one_request_never_leaves_the_helper_busy_or_stopped`
(room for one request, three panicking requests in a row, each answered "hit a bug", each
journaled once without its message, the place given back each time). `handler_tests.rs`:
unchanged tests, the test `Wick` gains its new fields.

## 4. Measurements

Commands (the release build, the simulated machine, `--dev`, wickd on `127.0.0.1:8322` and
`[::1]:8322`; scripts in the swarm scratch folder `swarm-web/`):

```text
wickd --machine simulated --dev --listen 127.0.0.1:8322 --listen '[::1]:8322' --settings <folder>
cargo run --release -p wickd --example load -- --clients 1,8,32,128 --seconds 10 --pid <pid>
cargo run --release -p wickd --example load -- --slow 64 --seconds 10           # slow clients from [::1]
cargo run --release -p wickd --example load -- --big                           # oversized requests
cargo run --release -p wickd --example load -- --clients 8 --soak-minutes 30 --pid <pid> \
    --paths /style.css,/login,/,/c/system,/c/time-server,/api/wickd
```

For 32 and 128 clients from one address, `wickd.json` sets `connections_per_address` to 256
(at the default 8, the other clients' connections are closed as they open, as intended: at 32
clients the load client saw 100,918 refused tries in 5 s, retrying at once, while the first
eight were answered throughout).

### Many clients (paths `/style.css`, `/login`, `/`, `/c/system` in turn; 10 s each)

| Clients | Before (640be66): answers/s, p50 / p95 / p99 ms | After: answers/s, p50 / p95 / p99 ms |
|---|---|---|
| 1 | 1,188; 0.83 / 1.89 / 2.67 | 1,199; 0.81 / 1.90 / 2.64 |
| 8 | 1,756; 2.39 / 12.6 / 17.1 | 1,321; 4.07 / 16.9 / 20.4 |
| 32 | 1,428; 15.6 / 68.7 / 110 | 1,479; 16.3 / 53.9 / 79.5 |
| 128 | 1,726; 52.0 / 215 / 305 | 1,227; 59.2 / 296 / 336 |

None broken in either. Interleaved A/B runs (3 rounds, 5 s, `ab.txt`) put the two builds within
noise at 128 clients (before 1,174 to 1,866; after 1,394 to 1,608 answers/s; after's p99 lower,
233 to 294 ms against 242 to 395) and after about 9 % lower at 8 clients. The cause is found:
section 5's trade-off.

### The research's case (RQ-H2): a full journal (31,128 chained lines in 5 files)

Two clients load the System page while one client asks for `/c/time-server` (`contended-full.txt`):

| Build | `/c/time-server` p50 / p99 | System page answers/s | RSS after |
|---|---|---|---|
| Before | 167 ms / 252 ms | 11 | 29.7 MB |
| After, lifecycle kept through drawing | 1.76 ms / 1.99 ms | 1,149 | 20.0 MB |
| After (as committed) | **0.72 ms / 1.11 ms** | **1,582** | 20.9 MB |

The research's baseline was p50 154 ms, p99 512 ms. The chain check now runs off the lifecycle
and is kept while the journal looks the same (its newest hash, each file's size and time), at
most 60 s (`CHAIN_RECHECK`), so viewing the System page again reads no file; two views at once
wait for one check.

### Slow clients (64 connections from `[::1]`, a byte every 200 ms, 10 s, while one client asks from 127.0.0.1)

| Build | Normal client p50 / p99 / max | Slow connections opened, cut by wickd, longest held |
|---|---|---|
| Before | 0.85 / 4.07 / 70.6 ms | 256, 192, 3.56 s |
| After | 0.84 / 6.85 / 28.9 ms | 256, 192, 3.54 s |

The named bound: the head must arrive within `request_timeout_seconds` (3 s); one address holds
at most `connections_per_address` (8) of them. The normal client was never refused.

### Oversized requests (`--big`)

| Request | Before | After |
|---|---|---|
| 2 MiB body (Content-Length says so) | 413 after reading 64 KiB | 413 at once, nothing read |
| 60 header lines | answered (303) | 431 |
| 20 KiB header | answered (303) | 431 |
| 120 header lines | 431 (actix) | 431 (actix) |
| 200 KiB header | 431 (actix) | 431 (actix) |

### Memory

| | Before | After |
|---|---|---|
| Idle RSS, 10 s after the first start (simulated) | 12.9 MB (12,864 KiB) | 12.6 MB (12,592 KiB) |
| After 1, 8, 32, 128 clients (10 s each), 12 s later | 43.7 MB | 49.5 MB |

The idle budget (20 MB) holds. Under 128 clients at once both builds reach 35 to 50 MB on this
Mac and keep it (the macOS allocator keeps freed memory; the black-box research saw the same
after Argon2 and journal checks). The board's musl allocator behaves differently; not measured
there. A home router does not see 128 admin clients, and one address holds 8; section 7 has a
proposal.

### The 30-minute soak

The final build (`wickd-final`, this branch after the first merge), 8 clients for 30 minutes
on `/style.css`, `/login`, `/`, `/c/system`, `/c/time-server`, `/api/wickd`, with
`connections_per_address` 64; the gates ran twice on the same machine during minutes 5 to 20.
The per-minute lines are in the swarm scratch folder (`swarm-web/soak.txt`).

| | Value |
|---|---|
| Answers | 1,461,572 (about 812 a second), **none broken** |
| Statuses | 200 and 303 only (no 4xx, no 5xx) |
| p50 / p99 per minute | 3.4 to 4.0 ms / 44 to 71 ms (the Status page `/` is the slow one: it draws the monitor's cards) |
| Slowest answer | 221 ms (minute 1) |
| RSS at start (idle) | 14.3 MB |
| RSS after minute 1, 5, 17, 30 | 25.0, 25.4, 25.6, 25.8 MB |
| RSS 5 s after the soak | 25.6 MB |

Memory grows to its working set in the first minute (eight connections, eight blocking
threads, the answer histories filling) and then stays: +0.4 MB from minute 5 to minute 30,
+0.2 MB over the last 13 minutes, which is the noise of the allocator, not a leak. As above,
the macOS allocator keeps the working set after the load; the 20 MB budget is met at idle
(12.6 MB after start), not with 8 clients asking without a pause.

### Start time (BD-06)

The board measured 5.9 s from start to listening (round 2, before round 3 opened the doors
first). Each step, release build, simulated machine, from wickd's own start line:

| Step | First start (no settings files) | Later start | First start with TLS on (certificate made) |
|---|---|---|---|
| settings and machine | 0.6 ms | 0.2 ms | 0.3 ms |
| addresses checked (one `ip` read) | 0.4 ms | 0.1 ms | 0.1 ms |
| doors opened (web) | 0.0 ms | 0.0 ms | 0.0 ms |
| jobs loaded (probes, settings files) | 23.4 ms | 1.8 ms | 16.6 ms |
| names published | 0.0 ms | 0.0 ms | 0.0 ms |
| TLS (web) | 0.1 ms | 0.1 ms | **18.4 ms** (a P-256 key and certificate, once) |
| guard, stylesheet, panic watch (web) | 0.1 ms | 0.1 ms | 0.1 ms |
| layout files checked | 1.2 ms | 1.0 ms | 1.1 ms |
| web server started (web) | 0.6 ms | 0.0 ms | 0.1 ms |
| **Total in wickd** | 26.4 ms | 3.4 ms | 36.6 ms |
| Spawn to the first answer (polled every ms) | about 200 ms with `curl` | 10.4 to 11.0 ms (before: 10.8 ms) | 41.9 ms |

The web layer's own steps total under 1 ms, and 19 ms once when TLS makes its certificate; on
the board that certificate may take ten times longer, once. Nothing of the web layer's is left to
fix. The rest, for the board: "addresses checked" and "jobs loaded" are the machine's reads
(each a program through the root helper on the board; the first start's adopting looks run in
the background since round 3), so the 5.9 s should be measured again on the board with the
start line wickd now prints and journals (`wickd started in ... (each step)`).

## 5. Research findings and the lead's asks

| Finding | Status | Where |
|---|---|---|
| RQ-H2: lifecycle held across slow work | **Fixed**, measured above | chain check off the lifecycle and kept; `draw` lets go before the tail, the glance and the HTML; guard fact cached (`Lifecycle::guard_runs`); graphs use `Wick.machine`. `health.rs:51` still takes the lifecycle for the machine: the monitor's file (section 8). |
| RQ-M4: journal writes on the async worker; `recent` holding its lock over 64 KiB | **Fixed** | `note_off` at every async call site (login, confirm, MCP, sign-out, new tunnel end, the token check); `Journal::recent`, `append` |
| RQ-L5: unbounded blocking pool | **Fixed** | `blocking_threads` (8). Measured: 64 against 8 was 0 to 20 % more throughput at 128 clients, no memory difference |
| Black-box (1): System page re-verifies the chain each view, RSS grows | **Fixed** | the kept check (above) |
| Black-box (2): Argon2 on every token-authenticated MCP call (RSS 7.4 to 27 MB after one call) | **Left for the fix pass** | a cache of verified tokens is an auth change (by a hash of the token, constant time, cleared on a token change); not done here |
| Black-box (3): 10 MB Content-Length waits 7 s for 408 | **Fixed** | 413 at once (`steady`) |
| Black-box (3): MCP 429 plain text, no Retry-After | **Fixed** | `Refusal::response_to` |
| Lead: static files `no-store` | **Fixed** | versioned + `immutable`, else `no-cache` + ETag + 304 |
| Lead: compress text | **Done for static files** | gzip: stylesheet 74,191 to 13,123 bytes, skin 17,837 to 4,040; pages are not compressed (their size is a few KB and they are `no-store`; compressing every page would cost CPU per answer) |
| Lead: reuse `pictures::history_svg` | **Done** | the card on the Status page, after the monitor's cards |

**The one trade-off.** Letting the lifecycle go before the HTML is drawn (RQ-H2's ask) makes
the mixed case faster (above) but, when 8 clients ask for the same small page at once, costs
about 70 microseconds of CPU per answer more and halves throughput on this machine
(`/c/time-server`: 4,100 answers/s with the lifecycle kept through drawing, 2,300 without; 1 and
4 clients are equal or faster). The cause is more threads drawing at once (allocation and lock
hand-offs), not the steady layer (a build without it measured the same). It stays as committed:
2,300 answers/s is far above a router's need, and no page waits for another's drawing. If the
board shows the same, `blocking_threads` 4 caps it.

## 6. Size and dependency

Board binary (`aarch64-unknown-linux-musl`, release):

| Build | Bytes |
|---|---|
| `640be66` (this branch's start) | 6,949,504 |
| This branch before the merge (steady, tests' code is not in it) | 7,005,632 (+56,128) |
| + caching + gzip (miniz_oxide's deflate, about 20 KB) | 7,029,376 (+79,872 in all) |
| After merging `dev/firmware` twice (to `6f37dab`, the monitor's follow-up) | **7,716,336** |

The lead gave dev/firmware as about 7,631,184 bytes after the monitor's merge, so this branch
adds about 85 KB (its own growth measured before the merges: 79,872 bytes), under the 130 KB
asked and the 8,000,000-byte budget.

`miniz_oxide =0.8.9` (and its `adler2`): pure Rust, `MIT OR Zlib OR Apache-2.0` and `0BSD OR
MIT OR Apache-2.0`, both allowed by `deny.toml`; it was already in this Mac's cargo cache (no
download). Proposed as an A13 amendment below.

## 7. Decisions to propose

- **A147a**: the web server's limits are the parameters of section 2; `steady.rs` is the
  outermost layer (head limits, time limit, panic caught, answer times). A panic in a request
  is answered 500 and journaled once a minute per place by file and line, never with its
  message; a release build prints only the place.
- **A147b**: static files are linked by a version (a hash of their bytes and the program's
  version) and kept a year (`immutable`); pages stay `no-store`; static files are gzipped for
  browsers that accept it. **A13 amendment**: `miniz_oxide` (deflate, pure Rust), about 20 KB.
- **A147c**: the journal chain's check is kept while the journal looks the same, at most 60 s:
  an edit to the journal (size or time) or a new line means a fresh check, so tampering still
  shows within a minute at worst.
- **Proposal (memory under a crowd)**: an RSS check in the soak on the board, and if musl keeps
  more than 20 MB after 128 clients, lower `most_connections`' default (256 to 64) or add a
  total body memory bound (`most_connections` x `request_limit_kib` can reach 16 MB at the
  defaults).
- **Proposal (watchdog)**: `Type=notify` with `WatchdogSec` and a ping from the tick, so a hung
  (not crashed) wickd is restarted too. Not done: it changes the unit's type, not only adds.

## 8. Glossary rows (to add)

| Plain | Expert | Meaning here |
|---|---|---|
| Answer time | server-side latency | From a request reaching wickd to its answer ready; the network's time is not in it |
| Usual, slow, slowest 1 in 100 | p50, p95, p99 | Nearest-rank percentiles over the newest answers (`core::history`) |
| A bug caught | panic caught (unwound) | A page's bug answered 500 while wickd goes on |
| Slow client | Slowloris | A sender of a request one byte at a time, cut at `request_timeout_seconds` |
| Soak | soak test | Hours of steady load, watching memory for growth |
| Kept for a year | `Cache-Control: immutable` | A static file at a versioned address is never asked for again |

## 9. Needs from others

- **monitor (s9)**: `health.rs:51` takes the lifecycle only to clone the machine: use
  `wick.machine` (RQ-H2). The answer-times card sits after `status_cards`; if the monitor wants
  wickd's p99 in its auto check, `Steady::summary(Kind)` and `Steady::metrics()` are there.
- **ui (s3) / look (s7)**: `html.rs` changed only in URLs (`steady::asset_url`), and `look.rs`'s
  `glance` became `glance_ways` + `glance_with` (same reads, made after the lifecycle is let go).
  A new static file must add its bytes to `steady::asset_version` and its path to `Kind::of`
  (`/skins/` is there).
- **ui (s3)**: `pages.rs` changes are listed in section 1; the simple pages (login, graphs, new
  tunnel end, backups) still link `/style.css` unversioned (they get `no-cache` + 304); they could
  use `steady::asset_url` too.
- **fix pass**: the verified-token cache (black-box 2).
- **board run**: the start line, the soak's RSS on musl, the 8-client throughput trade-off.

## 10. Gates

`scripts/check.sh` on the final tree (`084511f` plus this record): the compiler 1.100.0,
formatting, clippy `-D warnings`, every test (116 core, 1,314 router with 1 ignored, 5 concept
index, 297 wickd), the board binary 7,716,336 bytes (budget 8,000,000), no fixtures in it:
**passed**. Supply chain: not checked here (cargo-deny and cargo-audit are not installed; no
installs in the swarm). The first run failed one test of the look member's
(`each_layout_draws_its_skin_and_the_frame_pieces_it_needs`) that asked for the skin's link
without its version; the assertion now asks for the versioned link.

Merged `dev/firmware` twice (at `a180e92` and `6f37dab`), as the lead asked; the referrer-policy
line and its test are kept, and `a_form_post_from_our_own_page_passes_and_origin_null_stays_refused`
checks the same rule through the whole server.
