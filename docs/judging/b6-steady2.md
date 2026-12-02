# Board round 6b: steady builder (second lane)

Builder: steady, worktree `wick-router-s10`, branch `dev/b6-steady2` from `dev/firmware` `f7fddf5`.
Port 8291, scratch folder `scratchpad/board/steady7/`. Numbers are from the tester's steps (RUN-r6,
"Round 6b"): a release build, `--dev`, `vmmap --summary` for the heap in use (`DefaultMallocZone`,
"allocated"), one connection or eight sending 2,560 pipelined asks and reading nothing, and
`load --paths /concepts --never-read N` with `{"tuning":{"connections_per_address":256}}`. The
server was started and stopped by its PID only.

| id | state | the test's name | commit | what changed, in one line |
|---|---|---|---|---|
| RUN-21 (Medium) | fixed | `reading::tests::a_connection_waiting_for_a_request_reads_a_step_at_a_time`, `reading::tests::nothing_is_read_while_a_request_is_answered_or_its_answer_not_taken`, and every web test (they now all run through the pacer) | `3351bf8` | each accepted connection is read through a pacer: actix never reads ahead of the answers taken |
| RUN-20 | fixed | `tests::a_bad_owner_layout_file_is_skipped_with_a_sentence_and_wickd_still_starts` (asserts the kind) | `36d8e7d` | the badge comes from `layout::FileNote`'s kind, not from matching "was skipped" |
| RUN-16 (new finding) | fixed | `web_tests::a_crowd_holding_answers_over_the_limit_is_cut_and_a_reading_client_gets_its_page` | `9313afc` | cut first, then make the page; the test waits on the count, not 600 ms |
| RUN-17 | not taken | | | `/concepts` is the pages lane's page; making it smaller is not cheap here (see below) |

## RUN-21: before and after

| step | heap before (`f7fddf5`) | heap after | probe from `[::1]` |
|---|---|---|---|
| 1 connection x 2,560 asks, at 6 s | **14.6 MB** | **1.5 MB** | 200 / 200 |
| 8 connections x 2,560 asks, at 6 s | **110.0 MB** | **5.4 MB** | 200 / 200 |
| 128 never-reading `/concepts`, at 8 s | 55.2 MB | 44.5 MB | 200 in 13 of 13 / 13 of 13 |
| 256 never-reading `/concepts`, at 8 s | 59.2 MB | 44.9 MB | 200 in 11 of 11 / 12 of 12 |

Idle heap is 0.97 MB in both. Per never-reading pipelining connection: about 0.5 MB after (was
14 MB). At 128/256 the heap is the answers held (one `/concepts` page of 364 KB each, under the
`answers_held_most_mib` rule); the RSS high-water (180 / 330 MB both before and after) is every
page made in the first second, which is RUN-17's size, not reading ahead.

### How it works (no parser, no unsafe, no new crate)

`server/src/reading.rs`: `Paced<T>` wraps the accepted `TcpStream` (plain, and under TLS) and is
what actix reads. It counts bytes and obeys three facts the web layer sets on its `Pace`:

- waiting for a request: hand a step of 4 KiB (`READ_STEP`), and only up to the last whole
  request head in it (the rest is kept), so actix never holds half a head and its head timer never
  fires on a client that did nothing wrong; after a step, stop once so actix parses it;
- a request in service (`steady.rs` middleware start): read nothing, unless `gate.rs` wants its
  body (`Content-Length`, at most the body limit);
- an answer in hand and not taken (`steady.rs`'s `Connection`): read nothing until it is taken.

So a client must take answers for wickd to read more: what it sent waits in the kernel's socket
buffer. The soak and slow-client tests are unchanged and pass; the whole wickd suite passes with
the pacer on every connection.

To hand actix our own stream the listeners are built with `actix_web::dev::Server::build()` and
`actix_http::HttpService` (`HttpServer` takes only a `TcpListener`). That names three crates as
direct dependencies of wickd, all already in the build at the same versions (`Cargo.lock` gained
only wickd's own lines): `actix-http =3.22.1`, `actix-service =2.0.3`, `tokio =1.54.1`.

## RUN-16: pages got 503 before the cut

With the test waiting on the count, the reading client got `[503,503,503,200,200]`: only answers
stalled 250 ms were cut, so a crowd still filling its buffers was refused instead. Now, past twice
the limit, the oldest untaken answers are cut however lately they moved, and 503 is answered only
if nothing could be cut and the uncut answers in hand are still over. A cut connection no longer
counts (`Connection::close` clears its due time). The test is `[200; 5]` on every run (full suite
twice). README and the parameter's help say the new rule.

## RUN-17 not taken

`/concepts` (364 KB) is made by `concepts.rs`, the pages lane's. Smaller would mean paging it or
caching it, a page decision; it is not a steady-lane fix. The pacer does not change its time.

## Decisions to propose

- **P-1** (RUN-21): a Decided row: wickd reads each connection through `reading::Paced`; the
  listeners are built with `Server::build` + `HttpService`; actix-http, actix-service and tokio
  are direct dependencies (pinned like actix-web). Replaces the "reader of wickd's own" idea (P-5
  of round 5).
- **P-2** (RUN-16): 503 only when cutting cannot bring the held answers under twice the limit.

## Lines in other lanes' files

- `packages/router/src/layout.rs`: `FileNote` (new), `with_extra` returns `Vec<FileNote>`, its two
  tests (rule 3, signature change).
- `server/src/guard.rs`: `Slots::on_connect` finds the stream through `reading::stream_of`.
- `server/src/gate.rs`: the body read grants the pacer the body's length.
- `docs/engineering/concepts.md`: one server row for `reading.rs`.
- `README.md`, `server/src/config.rs`: `answers_held_most_mib` help.

## What departments re-check

Tester: RUN-21 steps (1 and 8 connections, 128/256), TLS listener with a browser, an upload with
`Transfer-Encoding: chunked`. Web: the head timer (a slow head is still cut). Lead: P-1.

## The gate

`scripts/check.sh` exit 0 after merging `dev/firmware` (`53cd1ae`): 2299 tests passed, 0 failed (wickd 551). Board binary 8,754,864 -> 8,776,184 bytes (+21,320; budget 12,000,000). cargo-deny and cargo-audit not installed (not checked).
