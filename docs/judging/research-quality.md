# Research: code quality, ownership and memory (swarm, 2026-12-01)

A read-only, black-box-first review of `dev/firmware` at `af11ea6` by the research partner
for code quality: ownership, clones, locks and memory, measured under load. The release
binary was built with `--features simulated` and the same profile (opt-level z, LTO, strip),
run with `--machine simulated --dev` on 127.0.0.1:8311–8313; a symbol build showed which code
holds the memory; a benchmark crate in the reviewer's scratch folder (outside the repo)
counted allocations. Every server was stopped by its PID; the worktree stayed clean.

## Verdict: acceptable

Careful Rust at the small scale: no `unsafe`, `unwrap`/`expect` denied workspace-wide, no
reachable panic found in about 63,000 non-test lines, every read from the machine or the
network bounded in size or time, a plan made only through `Concept::propose` (jobs sit
behind a private trait), `leaks` clean, and memory stops growing under repeated load.

Not yet "strong" because:

1. One lock wraps most of every request: `Mutex<Lifecycle>` is held across file reads,
   commands, a 6.5 MB hash walk and HTML rendering. With a full journal one page (System)
   slows every other page by 50–500 ms.
2. Memory goes to deep copies: parsed nftables rulesets cloned into many jobs, cached look
   answers deep-cloned on every page, kept plans holding whole file contents. With the
   simulated board's 15 KB ruleset that is 4.5 MB of a 6.3 MB live heap; real blocklists or
   large rulesets would break the 20 MB idle budget.
3. The journal's tamper check can report a journal intact while skipping a file (H1).
4. Look → plan → apply → keep is a runtime state machine plus convention, not types.

## Findings

### High

**RQ-H1. The journal check skipped an oversized file and still said "all lines follow".**
`journal.rs:276` read each file with a size limit and `filter_map(… .ok().flatten())`
dropped any file over `journal_most_kib`. A file grows past the limit when rotation is
refused because the oldest kept file is younger than `journal_keep_days` (`journal.rs:401-409`)
while lines that carry a plan id (proposals) are still appended. Reproduced with a 64 KiB
limit: `journal.log` reached 214,360 B (920 lines); the System page said "All 282 chained
lines in 1 file(s) follow" (only `journal.log.1`) with a stale head; an edit to line 5 of
`journal.log` went unseen. With default limits, 28,000 proposals made a 2.34 MB current file
and the check read 4 of 5 files. An agent with `plan` scope at 60 calls a minute fills the
default 5 MiB in about 7.5 hours. Fix: verify every file line by line with a buffered reader
(no size limit needed; also removes H2's 6 MB peak), and say "could not check X" instead of
dropping a file. **Fixed on `dev/firmware`, see the commit after this report.**

**RQ-H2. Slow work under the lifecycle lock.**
The System page checks the journal chain under the lock (`pages.rs:680`): 50.3 ms per view
with a full default journal (0.77 ms empty), 17.4 MB allocated, +6.1 MB peak. While two
clients view System, `/c/time-server` p50 goes from 0.74 ms to 154 ms (p99 512 ms) and
`/graphs` p50 is 50.9 ms although it only clones the machine `Arc` under the lock
(`graphs.rs:179`; `health.rs:51` the same). `draw` holds the lock from `pages.rs:230` through
`html::page` (`pages.rs:299`) and reads the journal tail on every logged-in page
(`pages.rs:272`, 302 allocations, 343 KB). Commands run under the lock: the status page's
looks (`pages.rs:467`), the plan page's look (`pages.rs:886`), an uncached
`nft -j list ruleset` in `guard_not_running` (`pages.rs:635`), the once-a-minute
`put_back_watched` in apply mode (`boot.rs:338`), the re-parse in `take_look`
(`lifecycle.rs:631`). 8 clients reach 1,453–1,532 requests/s against about 1,170 for one
(1.3×). Fixes: check the chain through `wick.journal` before taking the lock; `drop(life)`
before building the `Frame` (everything it uses from the lifecycle is `&'static` or `Copy`);
keep `Arc<dyn Machine>` in `Wick` itself; reuse `guard_banner`'s cached guard fact in
`guard_not_running`.

**RQ-H3. Parsed nftables rulesets deep-cloned and kept by many jobs.**
`malloc_history`: 4.5 MB of live heap is copies of parsed JSON maps made in
`nft::parse_ruleset`; `nft.rs:291` does `r.get("expr")…cloned()` from a tree the function
already owns. The board's 15 KB ruleset: 3,554 allocations, 633 KB per parse, 265 KB kept
(17.7× the text); a 415 KB ruleset keeps 8.0 MB per copy, peak 18.5 MB. 14 jobs read the
ruleset on every look; at least six structs keep a whole `Option<Ruleset>` (`TableState`, and
the `Seen` of gatekeeper, door forwarding, address sharing, access rules, tailscale). Fix:
take values out of the tree (`Value::take`, `into_iter`); keep typed facts, or one shared
`Arc<Ruleset>` per look.

**RQ-H4. Look answers and plans kept and copied without a bound.**
Every job's raw answers stay in `Lifecycle.looked` until the next change and are deep-cloned
on every page (`lifecycle.rs:590`); one page view can hold the same text three times. Up to 32
plans keep full file contents; `plan_lifetime` is checked only at apply
(`lifecycle.rs:755`); plans are deep-cloned to satisfy the borrow checker (`pages.rs:876`,
`mcp.rs:484`). Idle after a crawl: footprint 13 MB / RSS 18.4 MB against 8.3 / 12.8 MB at
start, never coming back down. Blocklists (benchmark): one 4 MiB list parses in 141 ms with
683,000 allocations, 35.8 MB allocated, 3.3 MB kept; one clone of 4 × 4 MiB answers allocates
16.4 MB; on the board (estimated) a blocklist look would push idle memory far past 20 MB.
Fix: `Arc<Answers>` for the cache; drop old looks and expired plans in the existing
once-a-second tick; one waiting plan per job and actor; for list downloads keep the count and
a hash, not the text.

### Medium

**RQ-M1. The same text parsed again and again.** `see()` reruns after every look round
(`concept.rs:377`), the other way is looked at too, then `take_look` repeats the whole look
under the lock. Address sharing: 24,658 allocations and 4.2 MB per look, about 6 ruleset
parses, about 12 per page view. Fix: remember each answer's parsed form, or move the copy's
state into the job in `take_look`.

**RQ-M2. A look started before an apply can be handed back after it.** The apply clears the
cache (`lifecycle.rs:827`); a look already running outside the lock hands back facts from
before the change, and `take_look` only compares the settings text, which does not change
until Keep. Fix: a generation counter bumped when looks are forgotten, checked in `take_look`.

**RQ-M3. The lifecycle is enforced by convention, not types.** The `Keeper` state machine and
`in_flight` can disagree: an error from `keeper.handle(Applied)?` comes after the steps ran
(`lifecycle.rs:942`); `in_flight.take()` happens before `finish_keep` (`lifecycle.rs:998`);
`catch_unwind` wraps apply only. `Machine::run` and the applier are public, and two places
already change the machine outside plan/apply/keep (`health.rs:73` writes a file;
`boot.rs:225` runs `nft -f`). Nothing fails the build if `panic = "abort"` is set, though
recovery depends on unwinding. Fix: make the in-flight change part of the `Waiting` state;
give everyone else a read-only handle to the machine; make the applier crate-private; wrap
keep in `catch_unwind`; `#[cfg(panic = "abort")] compile_error!`.

**RQ-M4. Journal writes on the single async worker.** Every MCP call (`mcp.rs:416`), login
and wrong password writes a journal line on the async worker; with `workers = 1` that stalls
every connection. `Journal::recent` holds the journal lock while reading 64 KiB
(`journal.rs:258-260`). Fix: `web::block` or a journal thread; let go of the lock before
reading the tail.

**RQ-M5. Control flow by matching English.** The `apply-kept` exit code counts lines
containing "not put back", "undone" or "could not" (`main.rs:516`); the "undone by itself"
banner parses journal English (`pages.rs:350`); a layout badge uses
`contains("was skipped")` (`pages.rs:243`). Fix: typed outcomes; keep the last undo as a typed
value in `Lifecycle`.

### Low

- **RQ-L1.** Every machine read copies its output twice
  (`from_utf8_lossy(&bytes).into_owned()` at `no_links.rs:151`, `linux.rs:257`,
  `journalctl.rs:72`): use `String::from_utf8`, falling back only on invalid bytes.
- **RQ-L2.** Clones forced by closures and borrows: the status page clones the whole layout
  (`pages.rs:460`); `order_look` and `fields_after` build all 28 jobs to get one;
  `Concept::way()` builds the full list to find one.
- **RQ-L3.** Static text copied into owned `String`s: the guide chapter on every view
  (`screen.rs:78`; gatekeeper's is 37.7 KB); answer lookups allocate their key;
  `Cow<'static, str>` fits both; `html.rs` has 56 `push_str(&format!(…))` where `write!` would
  not allocate.
- **RQ-L4.** With the journal full, proposal lines keep being written past the size limit:
  about 11 MB a day from one agent at its rate limit.
- **RQ-L5.** The blocking pool is unbounded: 8 clients started 20 threads, all queued on one
  lock. Set `max_blocking_threads` to 4–8.
- **RQ-L6.** Layouts stored twice; the CSS string cloned on every `/style.css`.
- **RQ-L7.** The simulated machine keeps every command it ever ran (`Simulated.ran`), so long
  demos grow.

## Measurements (macOS host; on macOS RSS keeps freed pages, so footprint is the fairer figure)

| Measure | Result |
|---|---|
| Fresh start | RSS 12.8 MB, footprint 8.3 MB |
| Crawl of every page in all 3 layouts | 537 requests in 0.50 s; RSS 17.7 MB, footprint 13 MB |
| Page answer times in the crawl | p50 0.73 ms, p99 2.49 ms, max 9.4 ms |
| 1,000 requests each, p50 | `/` 1.52 ms; gatekeeper 1.73 ms (99 KB); system 0.77 ms; `/api/jobs` 0.31 ms |
| After those runs, then 60 s idle | RSS 18.4 MB, footprint 13 MB, live heap 6.26 MB (does not return to start) |
| 8 clients for 60 s | 1,453 req/s, p99 15.9 ms; RSS up to 24.5 MB; 25 threads |
| Second 8-client minute | RSS levels at 25.4 MB (+0.9 MB); idle footprint 13 MB |
| `leaks` | 12 objects, 384 B, none in wick code |
| System page, full journal | p50 50.3 ms; peak footprint 24.5 MB; RSS stays at 44 MB after |
| Other pages while 2 clients view System | `/c/time-server` p50 154 ms, p99 512 ms |
| Benchmark: one look of all 28 jobs | 15 ms, 160,000 allocations, 25.6 MB allocated, 2.0 MB kept |

## What an engineer must understand

1. `Mutex<Lifecycle>` is the server's one critical section: do slow work before taking it
   and hand the result back, as `LookOrder` → `Looked` does.
2. A look runs twice: once outside the lock, then again under it in `take_look`; inside a
   look `see()` reruns every round. Each parser runs 2–6 times per page view.
3. Machine output lives in `Answers`, cached until the next change and handed out by deep
   clone; each job keeps its own parsed copy. One answer can exist 3–4 times at once.
4. Parsed JSON trees are 15–40× the size of their text: never keep them in long-lived state;
   take values out of the tree instead of cloning them.
5. A plan owns its full file contents; up to 32 are kept; their age is checked only at apply.
6. Keep/undo is a runtime state machine plus `in_flight`, which must change together. "Only
   the lifecycle changes the machine" is a convention with two exceptions today.
7. `panic = "unwind"` is load-bearing: poisoned locks are recovered on purpose, so a panic can
   leave half-made state behind.
8. Lock order: life → clock / journal / guard sessions. No lock is held across `.await`; all
   14 lifecycle-lock sites run inside `web::block`.
9. Every long-lived map or list needs a bound and a place where old entries are dropped; the
   look cache and the plans have neither today.
10. On macOS measure memory with `footprint`, `heap` or `malloc_history`; on the board, RSS.

## What is genuinely good

No `unsafe`; no reachable panic (checked slicing, guarded indexing, saturating arithmetic).
Opaque look types checked on the way back; duplicate looks of one job prevented with a Condvar
and a drop guard. One door into each job (`Concept`); every command in a plan checked against
the way's declaration. Inputs bounded as read; Argon2 hashes one at a time. No leaks; memory
stops growing under repeated load. Secrets stay out of debug output. Every page's p99 under
2.5 ms.

## What happens next

RQ-H1 is fixed on `dev/firmware`. RQ-H2, RQ-M4 and RQ-L5 go to the swarm's web member
(A147, the web server's stability promise); RQ-H4's blocklist part to the shield member;
the rest to the fix pass after the swarm is merged.
