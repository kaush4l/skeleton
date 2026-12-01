# Space study: how much storage and memory wick-router needs, and for what

> Made on 2026-12-01 for the owner, who asked: "How much of a space is really required by the router and for
> what purposes will also be studied and inputs taken from me to curate." The nine choices at the end are the
> owner's; the board holds them as one Owner item. Numbers marked [m] were measured on a Mac, not on the board.

Commit 7db7acf (code of ee61a38), read-only checkout. Release build (macOS arm64, simulated machine)
and the board build (aarch64 musl, 7,821,304 bytes). Port 127.0.0.1:8338, settings in my scratch folder.

Labels: **[m]** measured (how is said), **[c]** from the code (file and name), **[p]** published
(source), **[e]** estimated (why is said). RUN = the stability department's report of today
([RUN](../board/issues/RUN.md)); I reuse its numbers and did not measure them again.

## Verdict

1. wick's own storage is small: a 3.0 MB program under xz, 5.5 KB of settings, and a journal meant to stop at 5 MB. The programs wick drives take 1.8 MB on OpenWrt and 18 MB on Ubuntu, Tailscale not counted. The base system decides the rest.
2. Memory is where the two scenarios part. Idle is 8 to 21 MB. One login holds 19 MiB more (Argon2), and that stayed in memory on this Mac. Crowds, big block lists and kept plans each add tens of MB, and some have no cap that holds.
3. Scenario A (small, 20 MB idle) is reachable once four things are fixed: Argon2 sized for small, lists by reference (S-1), expired plans dropped, and a send time limit (RUN-3).
4. Scenario B (12 MB program, about 1 GB) fits today. Use the room for history, journal and lists, not for unbounded copies.
5. My advice: one `profile` setting (small or roomy) that sets every cap's default, and nine choices below.

## What I covered

| Thing | Count |
|---|---|
| Fresh starts measured (settings folder, RSS) | 1 dev first start; 3 later starts in apply mode, no --dev |
| Job pages saved once, unchanged (observe, --dev) | 29 of 29 answered 303 to a plan |
| Full plan, apply, keep (apply mode, logged in) | 1 (time server, 1 step) |
| Logins measured for RSS | 3 (with 3 starts) |
| Compressors run on the board build | gzip -9, xz -6, xz -9e, zstd -19 |
| Parameters read from the code | 141 (`Parameter` constants in router and server) |
| Package pages read | 10 Ubuntu noble arm64 pages; 2 OpenWrt 25.12.6 aarch64 listings; Ubuntu system requirements |

## Storage, by purpose

| Purpose | Today | Grows with | Cap today | Where |
|---|---|---|---|---|
| The program (board) | 7,821,304 B [m: `ls -l` of the board build]. xz -6: 2,998,004 B (38.3 %); xz -9e: 3,002,112; zstd -19: 3,431,390; gzip -9: 4,042,418 [m: each tool on this Mac] | features (A153) | 12,000,000 B, `BOARD_BINARY_MOST` [c: scripts/check.sh]; about 4.6 MB under xz at the same ratio [e: 38.3 % of 12 MB] | /usr/local/bin/wickd |
| Settings, first start | 30 job files, 5,524 B in all (smallest 56 B, largest `wireless-network.json` 840 B) [m: `wc -c`, --dev]. `wickd.json` with a password hash: 129 B [m] | the owner's entries: rules, doors, peers, fixed addresses | per list: `most_rules` 64, `most_doors` 64, `most_peers` 64, `most_fixed_addresses` 256, `most_entries` 32 … [c: each job's mod.rs] | /etc/wick |
| Settings, after saving every page once | unchanged: 31 files. A saved page makes a plan only; nothing is written until Keep [m: 29 saves in observe] | - | - | - |
| Settings, after one Keep | `time-server.json` 102 to 101 B [m: apply mode, plan, apply, keep] | as above | as above | /etc/wick |
| Fullest settings | about 300 to 500 KB with every list at its default cap [e: 1,000 entries x 100 to 300 B each, by the job files' own sizes] | entries | the sum of the per-list caps | /etc/wick |
| Journal | 2,855 B after the first start (12 lines; 9 come from --dev's pretend bad stretch) [m] | every line (table below) | `journal_most_kib` 1024 x (`journal_files_kept` 4 + 1) = 5 MiB, put-aside files removed after `journal_keep_days` 30 [c: journal.rs]. **Does not hold while plans are made:** 6.67 MB in 20 min (RUN-1) | /var/lib/wick/journal.log* |
| Journal key | 65 B [m] | - | - | /var/lib/wick/journal.key |
| Undo record | 325 B for a 1-step plan; exists only during the keep window [m] | the old contents of every file a plan rewrites | `answer_limit_kib` 4096 [c: main.rs `Pending::in_file`] | /var/lib/wick/pending-apply.json |
| Timetable approvals | absent until a timetable line is approved [m] | timetable lines | `most_entries` 32 [c: schedules/mod.rs] | /var/lib/wick/schedule-approvals.json |
| TLS certificate and key | about 0.6 KB + 0.25 KB, P-256 [e: one self-signed P-256 certificate in PEM; tls.rs `certificate.pem`, `key.pem`] | - | - | settings folder (tls.rs) |
| Backups | about 3 to 8 KB each [e: all settings (about 6 KB) through gpg, armored] | one file per backup | `most_backups` 10 x `largest_backup_kib` 2048 = 20 MiB at most [c: backup/mod.rs] | /var/lib/wick/backups, staging in /var/lib/wick/backup-staging |
| Block-list downloads | none by default. Catalogue: Hagezi DoH ~70 KiB, Hagezi Fake 184, OISD NSFW 243, Hagezi Gambling 931, OISD small 1,220, Hagezi Light ~1,600, StevenBlack 2,403, Phishing Army 3,123 [c: blocklist/catalogue.rs; swarm-shield.md] | lists chosen | `most_list_text_kib` 2048 together; `largest_download_kib` 4096 each [c: blocklist/mod.rs] | /var/lib/wick-blocklist |
| Built hosts file for dnsmasq | about 47 B a name: 85,000 names = 4.0 MB [c: `MOST_NAMES` help] | names | `most_blocked_names` 85,000; written through `answer_limit_kib` 4096, so 2,000,000 names (94 MB) cannot be written today [c] | /var/lib/wick-blocklist |
| Address lists (gatekeeper) | Spamhaus DROP 46 KiB + DROPv6 3 KiB [p: swarm-shield.md] | lists | `largest_list_download_kib` 1024, `most_list_addresses` 20,000 [c: gatekeeper/mod.rs] | /var/lib/wick-gatekeeper |
| Usage history | 0 until the owner adds a snapshot | connections x snapshots | `history_months` 13 and `HISTORY_MOST_LINES` 25,000 [c: usage/mod.rs, programs/wickd.rs]: about 1.5 to 2 MB at most [e: 60 to 80 B a line] | /var/lib/wick/usage/history |
| Health check state | a few KB [e: summaries and armed list] | checks | `most_checks` 16 | /var/lib/wick/health |
| Kept firewall tables, program configs | a few KB each [e: the plan pages show whole files of tens of lines] | rules | the job caps above | /etc/wick/nftables, /etc/hostapd, /etc/chrony/conf.d, … (31 folders in `wick-helper.service`) |
| dnsmasq query log (counting on) | outside wick's caps | questions asked | wick reads at most `query_lines_read` 20,000 [c]; the log size is the system's | system log |

**Journal line sizes** [m: bytes per line incl. newline, from my journals]:

| Line | Bytes |
|---|---|
| a wrong password | 119 |
| a login | 124 |
| a plan proposed (29 jobs) | 227 to 238, middle 232 |
| apply of a 1-step plan (apply, step, 2 x ran, applied) | 833 in all (148 to 186 each) |
| keep | 140 |
| a health event (outage, slowdown, drop, start and end) | 180 to 220 |
| an auto-check result | 570 |
| a start (3 lines) | 643 |
| an agent (MCP) call | about 150 [e: one `note` per call, mcp.rs:458, same frame as a login line] |

**A day's journal** [e: line sizes above x counts]:
- Quiet day: 2 logins, 4 health events, 1 auto check, about **1.6 KB**. 1 MiB lasts about 640 days.
- Busy household: 20 logins, 50 plans, 10 apply+keep of 3 steps, 50 health events, 10 auto checks, an agent once a minute. That is about **260 KB a day**, and 5 MiB lasts about 20 days.
- An agent at its 60-a-minute limit all day: about **13 MB a day**. Today's rule drops no-change lines when the journal is full. It does not drop proposals (RUN-1).
- Worst seen: **0.58 MB a minute** (RUN soak, about 835 MB a day).
- Trimming: the journal is put aside at 1 MiB. Put-aside files are removed only after 30 days. Until then the cap rests on dropping lines, and that leaks (RUN-1).

## Base system and the programs wick drives

| Program | Ubuntu 24.04 arm64: installed (download) | OpenWrt 25.12.6 aarch64: package file |
|---|---|---|
| dnsmasq | dnsmasq-base 868 KB (357.2) | dnsmasq-full 210.0 KB |
| hostapd | 2,232 KB (868.8) | hostapd 512.0 KB (wpad 813.4) |
| nftables | 221 KB + libnftables1 1,028 KB | nftables-json 318.6 KB + libnftnl11 62.6 KB |
| iproute2 (ip, tc) | 3,642 KB (1,094.7) | ip-full 234.7 KB + tc-full 204.7 KB |
| iw | 352 KB (113.7) | iw 55.7 KB |
| NetworkManager | 8,280 KB (2,219.6) | none (netifd instead) |
| WireGuard tools | 354 KB (91.9) | 27.8 KB |
| avahi | avahi-daemon 316 KB (64.5) | not read (listing cut) |
| chrony | 701 KB (311.4) | 138.7 KB |
| **Sum** | **about 18.0 MB installed**, dependencies not counted | **about 1.8 MB** (with hostapd) |
| Tailscale | not in Ubuntu; size not published on pkgs.tailscale.com | tailscale 1.104.1: **10,371.9 KB** package file |

Sources: [p: packages.ubuntu.com/noble/<name>, arm64 rows]; [p: downloads.openwrt.org/releases/25.12.6/packages/aarch64_cortex-a53/base/ and …/packages/].
OpenWrt's package files are compressed and its root is squashfs, so on flash they cost about the same [e].
Tailscale installed: about 25 to 30 MB unpacked [e: the 10.4 MB package at the usual 2.5 to 3 x for Go programs].

**The whole base:**
- OpenWrt image (kernel and base): R7800 8,110.5 KB, Archer C7 v5 7,232.3 KB, x86/64 12,014.7 KB [p: dropin/dd-wrt.md 5, S7].
- Ubuntu 24.04: at least 4 GB of storage and 1 GB of memory (cloud image), or 5 GB and 1.5 GB (ISO) [p: ubuntu.com/server/docs/reference/installation/system-requirements].
- Debian minimal arm64 userland: 30,198,034 B compressed, with no kernel [p: dropin S33].

## Memory, by purpose

The idle numbers come from macOS. The board (musl) may give memory back differently (RUN, last section).

| Purpose | Today | Grows with | Cap today | Small (A) | Roomy (B) | What more buys |
|---|---|---|---|---|---|---|
| Idle, after start | 14.2 MB (dev, first start) [RUN]; 8.2 to 8.4 MB (later start, no --dev, 3 runs) [m: `ps -o rss`]; 5.5 MB on the board [p: comparison/dd-wrt.md, round 2] | jobs, the program | budget 20 MB idle (A20) | ≤ 20 MB | ≤ 64 MB | - |
| Idle, after every page | 21.3 MB (619 pages, 3 layouts) [RUN]; 19.2 MB (29 job pages + 29 saves, 1 run) [m] | what pages keep (rows below) | none of its own | ≤ 20 MB | ≤ 64 MB | - |
| **A login (Argon2id)** | **8.3 MB to 30.7 to 30.9 MB after one login** (3 runs) [m]. 19 MiB a hash, one hash at a time [c: guard.rs:386; secrets.rs `Argon2::default()`] | - (one at a time) | 1 hash at once | 7 MiB, t=5 (an OWASP setting of the same strength) [e: OWASP Password Storage list] | 19 MiB, t=2 (today) | none to the owner; it only costs memory on small boards |
| Parsed firewall rulesets | 265 KB kept per copy of the board's 15 KB ruleset; 6 structs keep a copy (about 1.6 MB). A 415 KB ruleset: 8.0 MB a copy, peak 18.5 MB [p: research-quality RQ-H3] | ruleset size x copies | none | one shared copy a look (RQ-H3 fix) | same | nothing: copies only cost |
| Kept looks | all the board's recorded answers are 166 KB of text [m: `wc -c` of packages/router/fixtures/board]; the blocklist job's look +2.7 MB [p: swarm-shield 5]. Kept until the next change, cloned per page [p: RQ-H4] | jobs, answer sizes | `look_cache_seconds` 2 (reuse time, not a memory bound) [c: config.rs] | 2 s, one shared copy | 30 s | faster page views on a slow board; a look's programs run at most once in 30 s |
| Plans shown for Apply | 1 to 20 KB each [e: the plan page holds whole new files of tens of lines]; a blocklist plan holds the hosts file (up to 4 MB) [c: MOST_NAMES; RQ-H4] | plans made | `most_plans` 32; `plan_lifetime_minutes` 15, checked only at Apply [p: RQ-H4]. Worst case 32 x 4 MB = 128 MB [e] | 8, dropped when expired | 64 | more tabs and agents with plans waiting at once |
| Block-list text in wickd | +8.1 to +9.7 MB (OISD small), +14.0 (StevenBlack), +20.6 (StevenBlack + Hagezi Light) [p: swarm-shield 5, measured] | lists chosen | `most_list_text_kib` 2048 | 0 in wickd (S-1, lists by reference); 85,000 names | 0 in wickd; 1,000,000 names | more blocked names; it costs dnsmasq, not wickd |
| dnsmasq with a block list (not wickd) | not measured | names | `most_blocked_names` 85,000 | about 8 to 12 MB at 85,000 [e: 100 to 150 B a name in dnsmasq's tables] | about 100 to 150 MB at 1,000,000 [e: same] | more ads and trackers turned away |
| Monitor history | a reading is 24 B. One check: (361 + 1440) x 24 + 56 = 43,280 B; the watched numbers 69,120 B; drops 27,200 B; 16 checks 788,800 B [p: swarm-monitor, from the code] | checks x readings | `history_memory_most_kib` 2048 (max 8192) [c: drops.rs] | 1 h detail + 24 h at 60 s (today) | 30 days at 60 s: 43,200 x 24 = 1.04 MB a check, 16.6 MB for 16 [e] | "how was it last week": slow evenings, outages, trends |
| Health results list | 60 results a check [c: `history_kept`] | checks | `history_kept` 60 (max 1000) | 60 | 1000 | a longer list on the page |
| Answer times (wickd's own) | 24 B x 1000 x 5 kinds = 120 KB [p: swarm-web, from the code] | answers | `answer_times_kept` 1000 (max 10,000) | 1000 (120 KB) | 10,000 (1.2 MB) | steadier p99s that cover a longer time |
| Graphs | 60 readings, at most 8 graphs, only while someone watches [c: graphs.rs `READINGS_KEPT`, `MOST_GRAPHS`]; under 50 KB [e: about 300 B a reading x 60 x 8 / 3] | watchers | 60 | 60 | 600 | 10 to 100 minutes of live speed on the page instead of 2 to 10 |
| Auto-check reports | 5 kept [c: auto_check.rs `REPORTS_KEPT`]; a few KB each [e] | runs | 5 | 5 | 50 | more past reports to compare |
| Sessions | about 250 B each [e: csrf string + 3 Instants + address, guard.rs `Session`] | logins | `most_sessions` 16 (4 KB) | 4 | 64 | more devices logged in at once |
| One connection | a read buffer plus one whole answer: pages up to 271 KB (`/concepts`) [p: RUN]. 128 clients: 155.5 MB RSS on macOS; 256 that never read: 274 MB, never given back [p: RUN-3, O31] | clients | `most_connections` 256 per worker; `connections_per_address` 8; no send time limit (RUN-3) | 64 (about 20 MB at most) [e: 64 x 300 KB] | 512 (about 150 MB) [e] | more phones and tabs at once without waiting |
| Threads and stacks | 5 threads idle, 13 under load [p: RUN]; 2 MiB stack reserved each, a few tens of KB resident [e: Rust default, untouched pages] | load | `workers` 1, `blocking_threads` 8 [c: config.rs] | 1 + 4 | 4 + 16 | more slow pages served side by side |
| Journal chain check | re-reads and re-hashes the whole journal after any new line (RUN-2) | journal size | none | read only new lines (RUN-2 fix) | same | - |

**Totals:**
- Scenario A: about 8 MB after start, about 20 MB after every page, **about 40 MB at the moment of a login** [e: 21 + 19]. A 128 MB router with OpenWrt has room for this only if lists, plans and crowds are capped.
- Scenario B: everything roomy above comes to about 64 MB idle and about 300 MB at the worst moment [e: 20 + 17 history + 1 answer times + 150 connections + 64 plans x 1 MB]. That is under a third of 1 GB, and it does not count dnsmasq's lists or Tailscale.

## Hardware classes

| Class | Example | Base | What fits | What is left | What it cannot have |
|---|---|---|---|---|---|
| 16 MB flash, 128 MB memory | Archer C7 v5 (MIPS, Rust tier 3) | OpenWrt 7,232 KB in 15,360 KiB [p: dropin 6.2] | wickd at about 3.0 MB in squashfs [m: xz]; programs 1.8 MB [p] | about 3 MB of overlay for settings, journal and lists [e: 15.0 − 7.2 − 3.0 − 1.8]; about 60 to 80 MB of memory after the base [e: base 40 to 60 MB] | Tailscale (10.4 MB package); lists over about 1 MB; a journal over 1 MiB on flash; and the CPU class, which is out of the gates anyway (MIPS) |
| 128 MB flash, 512 MB memory | Netgear R7800 (ARMv7) | OpenWrt 8,110 KB [p] | everything, Tailscale included: about 3 + 1.8 + 10.4 MB of programs | about 100 MB of flash [e: 128 MiB NAND − image − UBI overhead]; about 400 MB of memory [e] | 1M-name lists only with care (dnsmasq about 100 to 150 MB [e]); a journal of 100 MB wears the NAND [e] |
| 256 MB+ flash, 1 GB memory (scenario B) | DL-WRX36 (aarch64) | OpenWrt [p] | everything, at roomy caps | about 200 MB of flash, about 800 MB of memory [e] | nothing wick asks for today |
| Raspberry Pi, card, 1 to 8 GB | Pi 4 or 5 | Raspberry Pi OS or Ubuntu [p: dropin 6.4] | everything, at roomy caps, with today's NetworkManager ways | gigabytes of card; 0.5 to 7 GB of memory [e: base 0.5 to 1 GB] | at 1 GB, Ubuntu's own minimum takes most of it [p: Ubuntu 1 to 1.5 GB]; card wear from fsync on every journal line [e] |
| The owner's board | Ubuntu arm64 | Ubuntu 24.04 [p: comparison 2] | everything | gigabytes of each | nothing; it is the measuring place for musl numbers |

## Choices for the owner

My recommended option comes first in each question.

**Q1. One switch or many?**
- **A.** One `profile` setting, `small` or `roomy`. It sets every cap's default below, and any single cap can still be changed. Costs 0 bytes; small comes first on flashed routers, roomy on a Pi or the board.
- B. Only today's separate caps. Costs 0 bytes; the owner tunes about 20 numbers by hand.
- C. The installer picks the profile from the memory it finds (under 512 MB means small). Costs 0 bytes; harder to explain.

**Q2. Memory budget per scenario?**
- **A.** Small: 20 MB idle and 48 MB at worst. Roomy: 64 MB idle and 320 MB at worst. Both checked on the board in the gate. A peak 19 MiB lower comes from Q3.
- B. 20 MB idle for both, and no worst-case budget. Wastes a 1 GB machine and leaves crowds unbounded (RUN-3).
- C. Roomy only (1 GB), with no small target. Gives up 128 MB routers.

**Q3. How much memory may one password check take?**
- **A.** Small: Argon2id 7 MiB, t=5. Roomy: 19 MiB, t=2 (today). Same strength by OWASP's list; small saves 12 MiB of peak.
- B. 19 MiB everywhere (today). The measured 8 to 31 MB jump after a login stays.
- C. 47 MiB, t=1 on roomy. 28 MiB more at every login, for no strength gain.

**Q4. How big may the journal get?**
- **A.** Fix RUN-1 first. Then small: 1 MiB x 4 kept (5 MiB). Roomy: 16 MiB x 8 kept (144 MiB), about 1.5 years of a busy household [e: 260 KB a day]. Small is about 20 days busy, 2 years quiet.
- B. 5 MiB everywhere (today, after the fix).
- C. On 16 MB flash, the journal in RAM (tmpfs) and only change lines on flash. Saves wear; lines are lost at a power cut.

**Q5. How much monitor history?**
- **A.** Small: 1 h detail and 24 h of p99s in memory (788,800 B for 16 checks; today). Roomy: the same in memory, plus 30 days of 60 s p99s written to disk once an hour (about 16.6 MB of disk).
- B. Roomy keeps 30 days in memory: 16.6 MB of RAM.
- C. 24 h for everyone (today).

**Q6. How big may block lists be?**
- **A.** Lists by reference first (S-1: 0 bytes of list text in wickd). Then small: 85,000 names (4.0 MB file, dnsmasq about 10 MB). Roomy: 1,000,000 names (47 MB file, dnsmasq about 100 to 150 MB [e]), with `answer_limit_kib` no longer the write limit.
- B. Keep today's path: +8 to +21 MB in wickd per list chosen, 2 MiB of text at most.
- C. Roomy allows 2,000,000 names: 94 MB file and about 200 to 300 MB in dnsmasq [e].

**Q7. How many backups, and kept how?**
- **A.** Small: 5. Roomy: 50, with the oldest removed by a plan rather than a new one refused. Each is about 3 to 8 KB, so 50 is under 0.5 MB in practice and 100 MiB at the `largest_backup_kib` bound.
- B. 10 everywhere (today); a new backup is refused when full.
- C. 100 on roomy. Under 1 MB in practice.

**Q8. Plans and looks kept?**
- **A.** Fix RQ-H4 first: drop expired plans in the tick, keep one shared copy of a look. Then small: 8 plans and looks reused 2 s. Roomy: 64 plans and looks reused 10 s. Worst case is about 32 MB small and about 64 MB roomy, counting a blocklist plan as about 4 MB until S-1 [e].
- B. 32 plans and 2 s (today). Up to 128 MB in the worst case [e].
- C. Roomy looks reused 30 s. Pages feel faster on the board, but the numbers are up to 30 s old.

**Q9. How many connections at once?**
- **A.** First a send time limit (RUN-3) and one answer buffered per connection. Then small: `most_connections` 64 (about 20 MB at most). Roomy: 512 (about 150 MB at most). Both use `connections_per_address` 8.
- B. 256 for both (today). RUN measured 155 to 274 MB with no bound that holds.
- C. Small 32, roomy 1024. About 10 MB and 300 MB.

## What I could not find out

- Any memory number on the board (musl). Every RSS here is macOS. The board measured 5.5 MB idle in round 2, before 14 more jobs. Whether musl gives Argon2's 19 MiB back after a login is the first thing to measure there (`grep VmRSS /proc/<pid>/status` before and after one login).
- dnsmasq's memory per blocked name: not measured, estimated at 100 to 150 B.
- Tailscale's installed size and memory. Its own site does not publish sizes; only OpenWrt's package file (10.4 MB) is known.
- An agent (MCP) call's exact journal line length. I used --dev and a password, not a token.
- The real size of a backup file. It needs gpg through the helper; the simulated machine only records the commands.
- The size of the base after boot on OpenWrt (free memory on a 128 MB router). The 40 to 60 MB used is an estimate, not a published number.
- How fast a flash card or NAND wears under the journal's fsync per line.
- avahi on OpenWrt: the package listing I read was cut before its row.

Every server I started was stopped by PID; nothing listens on 8338. My scripts are in
the researcher's scratch folder; the test password stayed in that folder and is in no file here.
