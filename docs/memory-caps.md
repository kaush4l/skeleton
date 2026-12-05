# Memory caps: what adds up, and caps that fit

> Made on 2026-12-04 by the study lane, for the owner's OW-27 and the ledger of MS-7. Code read at
> `e4d0d9e` (`dev/firmware`); no code changed. Labels: **[m]** measured here, **[c]** from the code
> (file and name), **[e]** estimated (why is said). Nothing here was measured on a board (that is
> O31, RUN-4, RUN-5).

## Verdict

1. The 61.2 MiB of the board rows is out of date and is not an idle number. The ledger test today
   (`web_tests::the_ledger_of_wickds_memory_at_its_caps_holds`, run for this page) prints
   **46,331 KiB = 45.2 MiB** [m], because `answers_held_most_mib` went from 32 to 16 (A208).
2. **Idle at caps already fits 20 MB.** Every kept table full, nobody logging in, no crowd: about
   **14 MiB** [e: the tables are [c], plans and the 8 MiB start are not measured on a board].
   The 20 MB budget is not what the ledger breaks.
3. What breaks the *small* budget (48 MB at worst) is the crowd and the login: one password check
   19 MiB [c], answers not taken 16 MiB [c], 256 connections' buffers about 11 MiB [e]. The ledger
   leaves out the last, and also plans and slow reads (below), so its 45.2 MiB is not the whole worst
   case: with them it is about **60 MiB**, and about **92 MiB** if every slow-work thread reads a
   largest answer at once [e].
4. A208's small column (64 connections, 8 plans, 7 MiB password check) brings the worst case to
   **38 MiB** [e], under 48. It is not built yet: MS-1, MS-5, MS-12, MS-13.
5. Few caps can be lowered with no change a user would notice. The cheap ones were taken. The
   levers that matter all change behaviour, so they are owner questions.

## What "at caps" means here

| Level | Counts | Budget today |
|---|---|---|
| Idle at caps | start, every kept table full, plans, settings; nobody logs in, no crowd | 20 MB (`wickd_memory_most_mb`: the parameter in `jobs/health_checks/drops.rs:208`, read in `monitoring.rs:339`) |
| Worst at caps | idle, plus one password check, plus answers not taken, plus every connection's buffers | small 48 MB, roomy 320 MB (A208) |
| Reads in flight | worst, plus each slow-work thread holding one largest answer | no budget; not in the ledger |

## Every cap, in bytes at its cap

Today's defaults. "In ledger" says whether MS-7's test adds it.

| Cap (key) | Where | Today | Bytes at the cap | In ledger |
|---|---|---|---|---|
| Wickd at start | `LEDGER_AT_START`, `web_tests.rs` | - | 8 MiB, measured on a Mac [m] | yes |
| `answers_kept_most_kib` | `config.rs`, `lifecycle/said.rs` | 2048 | 2 MiB [c] | yes |
| `ENDINGS_KEPT` (two lists) | `lifecycle/endings.rs` | 64 | 15 KiB [c] | yes |
| `most_sessions` | `guard.rs` `sessions_state` | 16 | 1 KiB [c] | yes |
| `answer_times_kept` (5 kinds + waits) | `config.rs`, `steady.rs` | 1000 | 6 x 1000 x 24 B = 141 KiB [c] | yes |
| Monitor histories: `most_checks`, `day_history_hours`, `day_pace_seconds`, `history_memory_most_kib` | `jobs/health_checks/drops.rs` `bytes_at_fullest` | 16 checks, 24 h, 60 s | 94 KiB base + 36,040 B a check = 0.64 MiB at 16 checks [c]; settings that need over 2 MiB are refused | base only (94 KiB) |
| `most_plans` per asker (one plan per job and asker) | `lifecycle.rs` ~line 853 | 32 | about 30 jobs x 9 askers x 10 KB = 2.6 MiB [e: a plan's size is not measured; `Planned` is a shared `Arc<Proposal>`] | no (by rows) |
| `most_tokens` (the askers) | `config.rs` | 8 | multiplies plans: 1 owner + 8 | no |
| Settings with every list full | study `space.md` | - | 0.5 MiB [e] | no |
| Graph readings | `wick/speeds.rs` | 8 x 60 | under 0.1 MiB [e] | no (by rows) |
| Auto-check reports | `auto_check.rs` `REPORTS_KEPT` | 5 | under 0.1 MiB [e] | no (by rows) |
| Wrong-password minutes | `wick/logins.rs` | by time | under 0.1 MiB [e] | no (by time) |
| TLS session cache | rustls default, not set in `tls.rs` | 256 | about 0.1 MiB [e] | no |
| One password check | `secrets.rs` (`Argon2::default()`), one at a time (`guard.rs` `hashing` lock) | m = 19 MiB, t = 2 | 19 MiB [c] | yes |
| `answers_held_most_mib` | `config.rs` | 16 | 16 MiB [c] | yes |
| `most_connections` x a connection | `config.rs`, `main.rs`, `header_limit_kib` 16, `request_limit_kib` 64 | 256 | 256 x about 44 KiB = 11 MiB [e: 16 KiB head, about 24 KiB TLS, 4 KiB task; a 64 KiB body would add up to 16 MiB] | no |
| `blocking_threads` x `answer_limit_kib` | `config.rs`, `machine.rs` | 8 x 4096 KiB | 32 MiB if all read a largest answer at once [c, a ceiling; seldom reached] | no |
| Journal | `journal_most_kib` x `journal_files_kept` | 1 MiB x 4 | up to 4 MiB in a file under `/var/lib/wick` (`journal.rs`): not wickd's memory, but on an OpenWrt or DD-WRT board `/var` is RAM, so there it counts against the *router's* RAM [c: `journal.rs`; the `/var` claim is from the OpenWrt and DD-WRT layouts, not yet seen on a board, so [e]] | n/a here; yes on those boards |
| Block lists | `most_blocked_names` 500,000 | | not wickd's memory (S-1); dnsmasq's: 24 MB at 500,000 names, so it counts against the *router's* RAM [c: the parameter's help] | n/a |

**RAM that is not wickd's heap.** On a systemd board `/var/lib/wick` is on disk. On OpenWrt and
DD-WRT `/var` is a RAM filesystem (`/var` links to `/tmp`), so everything wickd keeps under
`/var/lib/wick` (the journal up to 4 MiB, the undo record, the backups) is router RAM, is not in
the ledger above, and is lost at reboot. Add it to the RAM ledger of those boards. Where it should
live instead is owner question OQ-17.

The four rows the ledger leaves out (plans, settings, connections, reads) are about 14 MiB of the worst
case [e]. MS-7's rest should add each as a line: plans and connections from their counts times a measured
size, reads from `blocking_threads x answer_limit_kib`.

## Proposed sets

Same program, three settings of the same keys. Totals use the table above; the 8 MiB start is assumed
for MIPS too and needs the board. "Worst" excludes reads in flight; the next column adds them.

| Cap | Today | **C** MT7621, 128 or 256 MB | **B** MT7628, 64 MB |
|---|---|---|---|
| `most_connections` | 256 | 64 (A208) | 32 |
| `connections_per_address` | 8 | 8 | 4 |
| `answers_held_most_mib` | 16 | 16 | 4 (the smallest allowed) |
| `most_plans` | 32 | 8 (A208) | 4 (the smallest) |
| `most_tokens` | 8 | 8 | 2 |
| `most_checks` | 16 | 16 | 8 |
| `answers_kept_most_kib` | 2048 | 2048 | 1024 |
| `answer_times_kept` | 1000 | 1000 | 200 |
| `blocking_threads` | 8 | 4 | 2 (the smallest) |
| `answer_limit_kib` | 4096 | 4096 | 2048 |
| Password check, Argon2id | 19 MiB, t=2 | 7 MiB, t=5 (A208) | 7 MiB, t=5 |
| **Idle at caps** | **14.2 MiB** | **12.3 MiB** | **10.3 MiB** |
| **Worst at caps** | **60.2 MiB** | **38.0 MiB** (budget 48) | **22.7 MiB** |
| Worst, with reads in flight | 92.2 MiB | 54.0 MiB | 26.7 MiB |

How the totals come (MiB): idle = start 8 + answers + tables + histories + plans + 0.8 for settings,
graphs, reports, TLS cache and wrong passwords. Worst = idle + password check + answers not taken
+ connections x 44 KiB. B: 10.3 + 7 + 4 + 1.4 = 22.7. C: 12.3 + 7 + 16 + 2.8 = 38.0.

Read as "fits 20 MB at caps": idle fits under today's caps already, and under B and C with room. The
worst case does **not** fit 20 MB under any set that keeps a login and a crowd: the password check
alone is 7 MiB, and the start is 8. B comes closest (22.7); to reach 20 it needs the password check
at about 4 MiB (owner question 1).

Which caps already exist as settings (`tuning` in `wickd.json`) and so can be tried today: all but the
password check's cost (a constant in `secrets.rs` until MS-5) and the TLS cache. The profile (MS-1) will
carry the same keys as a table.

### Changes a user would not notice (and the code ones)

| Change | Saves | Why no one sees it |
|---|---|---|
| `history_memory_most_kib` 2048 to 1024 | 1 MiB of the ceiling | 16 checks at the defaults need 0.64 MiB; only a raised day length or 40+ checks reaches it, and those settings would be refused with a clear message |
| `most_checks` 16 to 8, **only for B** | 0.27 MiB | an owner with 9 or more checks would notice: moved to owner questions if B is wanted |
| TLS session cache 256 to 32 entries (a line in `tls.rs`) | about 0.1 MiB | resumption only; a home has fewer than 32 browsers. A code change |
| Add plans, connections and reads to the ledger | none | the test, not wickd |

These save under 2 MiB together: the cheap caps were the ones already taken in A208 and RUN-12.

## Owner questions

The questions below are numbered OQ-7 to OQ-12 in [owner-questions.md](owner-questions.md), the one list; their text is kept here for the reasoning.

1. **Password check on a 64 MB router.** Argon2id at 7 MiB (A208) is 7 of the 22.7 MiB worst case on
   B. At 3 MiB with more passes it is 3 MiB, but below the OWASP minimum (7 MiB, five passes) for the passwords of a
   login that faces a LAN. Trade-off: memory on the smallest router against the cost of an
   attacker who has the hash file. Keep 7?
2. **A 64 MB profile, or only `small` and `roomy`.** A208 has two profiles. B above needs a third
   (`tiny`), or the installer writes B's keys when `MemTotal` is under 100 MB. Without one, a 64 MB
   router runs C (38 MiB worst) and a crowd could push it into the kernel's out-of-memory killer.
   A 256 MB router could also take a middle step (held answers 32, connections 128). Add profiles?
3. **Connections 32 on B.** A browser opens up to 6 connections to one address; 32 serves five
   devices loading a page at once, and a sixth device's wait is a refused connection, not a
   slow page. `connections_per_address` 4 also makes one browser's 6th connection wait. Accept?
4. **`answers_held_most_mib` 4 on B.** At 4 MiB about 13 full 300 KB pages can be waiting for slow
   clients; a ninth phone on a bad Wi-Fi link is cut sooner (the oldest stalled answer is closed).
   Accept?
5. **`most_plans` 4 per asker and `most_tokens` 2 on B.** Opening a fifth job page before applying
   the first forgets the oldest plan ("check again"); a third agent token is refused. Accept?
6. **`answer_limit_kib` 2048 on B** (a program's output over that is refused, not cut). A busy
   router's connection list can come to about 1 MB at 4096 conntrack entries; over 2 MiB is
   unlikely on a 64 MB router, but it is a refusal where today there is none. This is the only
   way to shrink reads in flight other than fewer threads. Accept, or keep 4096 and `blocking_threads` 2?
7. **`blocking_threads` 4 on C.** A page waits its turn when more than 4 slow reads run together; the
   single owner of a home router seldom has 5. It halves the reads ceiling (32 to 16 MiB). Accept?
8. **`answers_kept_most_kib` 1024 on B.** Pages ask the machine again after the oldest answers go; it
   costs time, not correctness. Needs one measurement first: the bytes held after visiting every
   page once. If that is under 1 MiB, nothing changes. Measure, then decide?
9. **dnsmasq's memory is not wickd's.** A block list of 500,000 names is 24 MB of dnsmasq on the
   64 MB router, more than all of wickd. `most_blocked_names` 85,000 small (A208) is about 4 MB. B
   should have it lower, say 30,000 (about 1.4 MB). Which list size is the 64 MB router for?

## What to run next (not done here)

- The board runs of O31 and RUN-4, RUN-5: RSS at start under musl, after every page, after a login.
  The 8 MiB, the 44 KiB and the 10 KB a plan are the three estimates that move the totals most.
- MS-7's rest: three more ledger lines (plans, connections, reads) so the test says what this page
  says by hand.
