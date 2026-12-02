# Board round 6: steady builder

Builder: steady, worktree `wick-router-s10`, branch `dev/b6-steady` from `dev/firmware` `bbf5471`.
Port 8288, scratch folder `scratchpad/board/steady6/`. Every number below is from the tester's own
steps (RUN-r6, RUN-16): a release build, `--dev`, `{"tuning":{"connections_per_address":256}}`,
`load --paths /concepts --never-read N`, `vmmap --summary` for the heap in use
(`DefaultMallocZone`, "allocated"). The server was started and stopped by its PID only.

| id | state | the test's name | commit | what changed, in one line |
|---|---|---|---|---|
| RUN-16 (High) | fixed | `web_tests::a_crowd_holding_answers_over_the_limit_is_cut_and_a_reading_client_gets_its_page`, `web_tests::while_answers_not_taken_hold_too_much_the_stalled_ones_are_let_go` | `8b85cf6` | over `answers_held_most_mib`, the connections whose answers stalled longest are cut and the page is made; 503 only while answers still being read hold over twice the limit; bytes over the limit count as nearly full |
| RUN-12 (memory half) | bounded where wickd holds it; the rest found, measured and named | the same | `8b85cf6` | an answer is held as pieces that own their bytes; a page's text is shrunk to its length; `answers_held` and `connections_open` on `/api/wickd` |
| RUN-19 | fixed | (the tool) | `ae85126` | the normal client asks `--probe` (default `/c/system`) every second and prints its statuses |
| RUN-18 | fixed | the concept index | `8b85cf6` | README says 16 (A208), and the new rule |

The new test was seen failing first (503 five times out of five). The old RUN-12 test asserted
the old rule (503 while over the limit); it now asserts the new one and waits until the crowd has
stalled, so it no longer races the kernel's buffers.

## Before and after (the tester's steps)

| N never-reading | probe `/c/system`, each second for 12 s | heap in use at 6 s | RSS at 6 s |
|---|---|---|---|
| 128, before (`bbf5471`) | **503 in 12 of 12** (and 503 from 1 s to 30 s in the 35-s run) | **128.8 MB** | 210 MB |
| 128, after | **200 in 12 of 12** (35-s run: 200 every second) | **62.7 MB** | 178 MB |
| 256, before | 503 in 9, no answer in 3 | **245.6 MB** | 384 MB |
| 256, after | 200 in 11; at 1 s no answer (every place of 127.0.0.1 taken; free at 2 s) | **68.3 MB** | 328 MB |

RSS stays high on a Mac after the burst: it is the allocator's high-water mark of the first second
(all pages made at once), not memory in use (O31).

## What holds the bytes the counter did not count

Measured with `malloc_history` on a build with symbols, at N = 64 on `/c/system`:

1. **The answer's whole chunk.** A page was one large chunk handed to actix in 32 KiB slices; a
   slice keeps the whole chunk, so a half-sent answer held all of it while the counter said only
   what was left. Mended: the chunk is copied once into pieces that each own their bytes, and a
   page's text is shrunk to its length (it was grown piece by piece). Heap at N = 128 went from
   84 to 50 MB with this alone.
2. **actix's parsed pipelined requests.** 3,329 allocations of 5,120 bytes (17 MB) came from
   `actix_http::h1::Codec::decode` → `HeaderMap::with_capacity` (`h1/decoder.rs:302`, called from
   `InnerDispatcher::poll_request`, `h1/dispatcher.rs:1048`): every request actix has read is
   parsed at once, each with a header map sized for 96 headers, and its pipelining limit
   (`MAX_PIPELINED_MESSAGES`, 16) is checked only before a read, not inside one. One connection
   that sends 120 KB of asks and reads nothing holds **14.6 MB** (measured: 2,560 asks). wickd
   sees none of it: the requests reach wickd one at a time, after the answer before them.
   - What bounds it now: time. Such a connection's answer is stalled, so it is cut when untaken
     answers pass the limit or places run short (2 s), else at `answer_send_seconds`.
   - What would bound it in bytes: a reader of wickd's own ahead of actix-http, which reads a
     connection's request heads under wickd's limits (P-5 of the steady record, BB-21, K-35). A
     small receive buffer on each accepted socket would also bound one read, but setting it needs
     `setsockopt`, which is unsafe code (forbidden) or a new crate.

## Decisions to propose

- **P-1** (RUN-16): over `answers_held_most_mib`, cut the stalled (no piece taken for 250 ms,
  `STALLED_AT_LEAST`), oldest first, instead of refusing the newcomer; refuse (503) only beyond
  twice the limit. Bytes over the limit count as nearly full for `answer_send_crowded_seconds`.
- **P-2** (RUN-12): P-5 of round 5 now has a second reason: actix's pipelined requests are the
  largest memory a never-reading client can make wickd hold, and only a reader ahead of actix
  bounds them in bytes. For the architect.

## Lines in other lanes' files

- `server/src/pages.rs` (`render_asked`): the page's text is shrunk before it becomes the answer's
  body (four lines).

## For the departments

- **Stability**: RUN-16's run at N = 128 and 256, and the heap with `vmmap`; and N at the pipelining
  case: one connection with 120 KB of `/c/system` asks, not read (14.6 MB, cut only by time).
- **Black box**: a crowd from 16 addresses while another address asks pages.

## The gate

`scripts/check.sh` exits 0 on `581dcff` (`dev/firmware` merged in): **2,286 tests** passed and none
failed; the soak (K-40): 8 clients, 0 broken, no 5xx; the structure gate unchanged; supply chain
NOT CHECKED. Board binary: **8,754,864 bytes** (budget 12,000,000).
