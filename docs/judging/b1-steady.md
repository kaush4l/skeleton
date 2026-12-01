# Board wave 1: steady builder (the web server's outermost layer)

Builder: steady, worktree `wick-router-s10`, branch `dev/b1-steady`, from `dev/firmware` `8437f28`,
with `dev/firmware` merged in at `1c28700` (no conflict). Lane: connections, limits, methods,
caching (`server/src/steady.rs`, `main.rs`, `listen.rs`, `load.rs`, `examples/load.rs`,
`web_tests.rs`). Every number was taken on the owner's Mac, shared with eight builders
compiling (timings disturbed): each fix is proven by a count or a deadline, never by speed alone.
Each test was written first and seen failing (BB-6 by putting the old code back).

## Tickets

| id | state | the test's name | commit | what changed, in one line |
|---|---|---|---|---|
| BB-1, RUN-3 | fixed | `a_client_that_never_reads_its_answers_is_closed_at_the_send_limit_and_others_are_answered` | `32ed8a0` | an answer is handed over in 32 KiB pieces as the client takes them; one not taken within `answer_send_seconds` (30) closes its connection, counted as `answers_not_taken`; a client holds one answer, not two |
| RUN-6 | fixed | `the_wait_for_a_busy_worker_is_measured_and_shown` | `efbb177` | each worker's lateness sampled once a second: `answer_wait_p50/p95/p99` and a row on the card; the card says what answer times leave out |
| BB-4 | fixed | `every_get_path_answers_head_with_its_status_and_headers_and_no_body` | `65588de` | HEAD is routed as GET; actix sends GET's head (with Content-Length) and no body |
| BB-5 | fixed | `a_long_address_is_414_and_an_upgrade_is_ignored_at_once` | `2132b3c` | the request line alone over `header_limit_kib` is 414 with its own sentence; a long header stays 431 |
| BB-6 | fixed | same | `2132b3c` | a request with `Upgrade` has no body (actix gave it the connection's rest), so a GET answers at once |
| BB-7 | not done | | | the chunk size line is read inside actix's decoder and never reaches a middleware; see P-2 |
| RUN-8 | fixed | `gzip_and_etag_asks_are_read_as_rfc_9110_says` | `22b0490` | q read as a number, coding and `q` without case, `W/` tags matched |
| RUN-9 | fixed | `a_gzipped_copy_is_reused_without_reading_the_file_again` | `5048f27` | the gzip copy found by path (length as a check), no per-request hash |
| RUN-7 | not done | | | the lock is the lifecycle's, held by `pages.rs` `overview`, not in my files: Needs from others |
| RUN-11 | fixed | `a_start_removes_half_written_files_and_journals_each` | `ba15858` | each start removes `*.wick-new` (files only) in the settings and state folders and journals each |
| RUN-10 | fixed | `an_answer_is_read_in_a_few_reads_not_one_a_byte` | `0516182` | one `BufReader` per connection; heads by line, bodies skipped by length |
| RUN-4, RUN-5 | measured; my layer's part done | (BB-1's test) | `32ed8a0` | below: what my layer holds, and what is left for after RQ-H3 and RQ-H4 |
| RQ-M5 (lead's ask) | done in `main.rs` | `apply_kept` tests unchanged | `01c7f72` | `apply-kept` reads an undo from `Lifecycle::last_undo`; its dead-code expectation removed; typed results asked of `boot.rs` |

## Numbers (release build, simulated machine, 127.0.0.1:8357)

**BB-1 / RUN-3**, 256 clients each asking for `/concepts` 60 times and never reading
(`load --never-read 256`, `connections_per_address` 256):

| | before (7db7acf) | after |
|---|---|---|
| closed by wickd | 0 of 256 | 256 of 256 (248 in a second run; the rest had their answers fit the kernel's buffers and ended by keep-alive) |
| a normal client | no answer at 5, 40 s | waits until the 30 s limit, then answered in 1 to 4 ms |
| RSS while they stay / after | 341 / 343 MB | 317 to 371 / 318 to 371 MB |
| heap in use after they leave | | **7.8 MB** (`vmmap`: 304 MB in the malloc zone, 97 % of it free) |

The memory a crowd makes wickd hold is now one answer per connection for at most
`answer_send_seconds`; what RSS keeps above the heap is the macOS allocator's free memory (O31),
which only the board's musl build can answer. RUN-3's "RSS within 2 MB of start" therefore cannot
be met on a Mac by any change to wickd; the heap figure is the check here.

**RUN-4** (RSS after start, then after every page in three layouts with the department's
`crawl.py`; two runs each):

| | after start | after every page | heap in use |
|---|---|---|---|
| 7db7acf | 14.2 MB | 20.1, 20.4 MB | 6.9 MB |
| this branch (with dev/firmware `1c28700`) | 9.8, 10.0 MB | **14.7, 14.4 MB** | 1.4 MB |

Most of the drop is the other lanes' heap cuts merged from `dev/firmware`; my layer's own live
memory is small and bounded: the answer times (6 histories of `answer_times_kept`, 24 B each:
144 KB at the default), three gzip copies (about 20 KB), one `Connection` (a socket handle copy
and a few words) per open connection, and one sampler task per worker. Since RUN-3, a large
page is handed to actix as shared pieces instead of being copied into its write buffer, so a
connection no longer keeps a buffer as large as the page.

**RUN-5** (3-minute soaks, 8 clients, `/style.css,/login,/,/c/system,/c/time-server,/api/wickd,/concepts`):

| | RSS start | minute 1, 2, 3 | broken | heap in use after |
|---|---|---|---|---|
| 7db7acf | 14.2 MB | 47.3, 47.6, 47.8 MB | 0 of 160,677 | 5.3 MB (of 39.9 MB in the zone) |
| this branch | 10.0 MB | 47.3, 47.5, 47.6 MB | 0 of 142,026 (minute 3 ran beside the gate) | **1.4 MB** (96 % of the zone free) |

RSS flattens after minute 1 in both (no growth from my layer); the heap in use after the soak is
1.4 MB. The 37 MB RUN-5 saw is the allocator's high-water mark of 8 clients drawing
pages at once (its plan posts are RUN-1 and RUN-2, other lanes'). Left for after RQ-H3 and
RQ-H4 merge: the same soak on the board (musl), whose allocator gives freed pages back; if it
still stays over budget there, `blocking_threads` (8, the pages drawn at once) is the lever
that sets this high-water mark.

**RUN-6**: 128 clients on `/api/wickd` (ab): clients p50 11 ms, p99 14 ms; wickd's
`answer_p50_api` 1 ms (its own work); `answer_wait_p95` 28 ms, the worker's lateness, now visible.
**RUN-9**: the versioned stylesheet at 1 client: plain 13,028 a second, gzip 27,123.
**RUN-10**: `/c/time-server` at 8 clients: load 12,364 a second, ab 6,578 (before: load 2,362,
ab 12,382).

## Decisions to propose

- **P-1** (amends A157): `answer_send_seconds` (default 30, 5 to 600) is the web server's write
  limit: an answer is handed to the connection in 32 KiB pieces as the client takes them, and one
  not wholly taken in that time closes its connection (`answers_not_taken`). Each open connection
  costs one more file handle (a copy of its socket, used only to close it); at the defaults
  (256 connections) that is 512 handles, under systemd's default soft limit of 1,024.
- **P-2** (BB-7): actix reads a chunk's size inside its own decoder; no layer of ours sees it. The
  choices: (a) refuse a chunked request body with 411 Length Required (RFC 9112 6.3 lets a server
  do so; browsers' forms and MCP clients send Content-Length), which also answers BB-7 at once;
  (b) leave it to `body_timeout_seconds` (5 s, today). I suggest (a), for the owner or architect.
- **P-3** (RUN-6): wickd's answer times are "from the moment wickd turned to a request"; the
  worker's lateness, sampled each second, is shown beside them as the wait before that.

## Glossary rows added

None in `GLOSSARY.md` (not mine to edit beyond added lines; these are proposed):

| Plain | Expert | Meaning here |
|---|---|---|
| Answer not taken | write timeout, slow reader | A client that stops reading its answer; closed at `answer_send_seconds` |
| Waiting before wickd turns to a request | event-loop lag | How late a worker runs its work; requests arriving then wait that long |

## Needs from others

- **`server/src/config.rs`** (its holder): add one line to `PARAMETERS`, after `ANSWER_TIMES_KEPT,`:
  `    crate::steady::ANSWER_SEND,` — until then `answer_send_seconds` works at its default and
  the concept index lists it (the index reads `steady.rs`), but `wickd.json` refuses the key
  ("There is no parameter called ...") and the "How a change happens" page does not show it.
- **`server/src/pages.rs`** (RUN-7): `overview` holds `shared.life()` while it looks at every home
  job, reads the journal's tail (`life.recent`), lists every page and checks the layout files; two
  views wait for each other. Take under the lock only what is copied (each home job's first card,
  `waiting_lines`, `every_page`), let go, then read the journal tail (`wick.journal.recent`) and
  draw. Check: at 8 clients, `/` throughput at least three times the 1-client number.
- **`server/src/boot.rs`** (RQ-M5): `apply_kept` returns sentences only, so `apply-kept` still
  counts "not put back" and "could not" by words (and misses "the plan disappeared"). Return
  `Vec<(String, bool)>` (the sentence and whether the job is as kept), and `apply_kept_once` in
  `main.rs` counts the `false`s.
- **`packages/router/src/no_links.rs`**: export the `.wick-new` suffix as a `pub const`, so
  `main.rs`'s `HALF_WRITTEN` names it instead of repeating it.
- **`core/src/metric.rs`**: a `Reading::Microseconds` would let `/api/wickd` give 0.12 ms instead
  of rounding every answer under 1 ms up to 1 ms (RUN-6's second half).

## Seen for other lanes or the architect

- `guard::Slots::on_connect` and `steady::on_connect` both find the TCP stream under plain and TLS
  connections: one small `connection_stream(io)` in `listen.rs` could serve both.
- The memory question (O31, RUN-4, RUN-5) is the allocator's on a Mac: heap in use after the
  crowd is 7.8 MB of 318 MB RSS. Only the board's musl numbers decide it.

## The gate

`scripts/check.sh` on this branch (dev/firmware `1c28700` merged): **exit 0**. Formatting, clippy
`-D warnings`, **1,832 tests** (wickd 320, of them 7 new: the five web tests above, RUN-8's,
RUN-9's, RUN-10's and RUN-11's), the concept index made again (it now lists
`answer_send_seconds`). Board binary (aarch64 musl): **7,903,400** at `dev/firmware` `1c28700`,
**7,926,344** on this branch, +22,944 (budget 12,000,000; aim 10,000,000). Supply chain: NOT CHECKED
(cargo-deny and cargo-audit are not installed).

Every server I started (port 8357, scratch settings) was stopped by its PID.
