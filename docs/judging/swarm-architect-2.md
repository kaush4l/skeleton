# The architect's record, second part: the state view, two memory scenarios, the code rule (2026-12-01)

Branch `dev/swarm-architect`, on `dev/firmware` `0006c7c`. The code was measured at `c16fc7f`
(203 Rust files, 108,488 lines, 80,007 of them outside tests); the commits since changed only
documents and one script. Documents only: this record and seven new tickets in
[`docs/board/issues/ARCH.md`](../board/issues/ARCH.md) (ARCH-13 to ARCH-19). No code changed
and the board was never touched. Two small tools were written and run in the architect's
scratch folder (`board/arch/`): a std-only Python script that measures the code, and a small
Rust program that asks every job to look at the recorded board once. Section 9 says how.

The owner's bar, 2026-12-01: "Nothing below a 9.5/10 in each area. Very specifically, no
spaghetti code and it follows code principles of instructions to relate the concept with the
lifecycle." And three asks: a **state view** ("what we maintain as a state with all of the
complete tables and what do they mean as well"), a **second memory scenario** ("12 MB along
with about 1 GB of RAM and also capable of doing it fast"), and the rule itself. This record
designs the three. They are the board's F-83, F-84 and F-85.

Decisions A1 to A160 and the Open table are taken as they stand. What is proposed is numbered
P-21 to P-31 (section 5); the lead gives them A-numbers or not.

**The three shapes, in a few lines each.**

1. **The state view.** wick's state is three groups of tables: 19 that wickd keeps in memory,
   16 that it keeps on disk, and 24 that the machine holds and wick reads or changes. Each
   table is declared once as data, in the file that owns it: a plain and an expert name, what
   one row is, each column and how it may be shown, and the named cap that bounds it. A page
   (`/state`), `GET /api/state` and one more agent tool are drawn from those declarations and
   name no table themselves. The list asks the machine nothing; opening one machine table asks
   at most its one question.
2. **Two memory scenarios.** One program and one setting: `profile` in `wickd.json`, `small`
   (the default) or `roomy`. A cap's default is its small value, one table gives the roomy
   value of the 23 caps that differ, and any single cap can still be set by hand. wickd never
   picks the profile from the machine while it runs. A cap bounds what is kept or accepted and
   never reaches a plan: the same change on the same machine makes the same plan under both.
3. **The code rule.** A job's code is laid out in the order of the lifecycle, one function does
   one step, and each layer calls only the layer below it. The jobs, 56 % of the code outside
   tests, already follow it almost to the letter. The server does not: 26 of its 35 modules
   are one circle through `main.rs`. Nine numbers measure "spaghetti", with today's values and
   a limit each; one test holds them, and its list of exceptions may only shrink. Code
   structure scores **7.0** today; section 3.6 names the shortest list to 9.5.

**What the departments' tickets change in the first record** (`swarm-architect.md`):

| What was read | What changes |
|---|---|
| UI-3 (six plans to open a door, four pages for a guest network) | Recipes (P-7, F-7, F-86, OW-19) move up: the first record put them last in the networks lane. They are what makes N networks usable at all |
| SEC-7, UI-2, BB-10 (other plans push a waiting plan out; a second Apply says "Not done") | A recipe keeps the owner's answers, not plans, and proposes each step when its turn comes. P-7 said "a set of proposals"; read it as "a set of answers that are proposed one by one" |
| SEC-8, BB-3 (the auto check started 60 times a minute by an agent, 186 times a second by a button) | P-15's "doors never look" must name the auto check too: it is a door that looks, so it gets a named gap between runs whoever starts it. P-22 below is the same rule for the state view |
| NET-3 (the monitor cannot see packet loss) | Loss becomes a watched number before P-16 puts a limit on any: a limit on speed alone misses a lossy link |
| NET-16 (one access point radio only; a dual-band router loses a band) | In P-5 a radio is a row too: a Wi-Fi name is given to a network *on a radio*, so N networks on two radios is 2N names at most |
| NET-1, NET-2 (a blocklist exemption breaks name lookup at home; exemptions are IPv4 only) | Exemptions are written per network, in that network's own dnsmasq folder (P-6), for both families of address |
| NET-6 (the WireGuard way takes a door that is already in use, such as Tailscale's) | T2's overlap check reads the doors in use from the machine (`ss`), not from either job's settings (A23) |
| BB-1, RUN-3 (clients that never read) | The numbers door (M3) and the state API below must wait for the send time limit, or each is one more page a slow client can hold |
| SEC-1 (an agent that may apply can turn away any name for every device with no approval) | A rating decides what an agent may do alone. P-17 (news told) and each Tailscale setting (2.4) get their rating reviewed by the security department before they merge |
| DOC-4 (six documents say five agent tools; the code has seven) | The state tool below is the eighth. The comment at `mcp.rs:259` says "All six tools" |
| RUN-1, RUN-2 (the journal grows and is re-checked) | They go before P-19 (the journal to the system's log): a second writer would double a leak |
| F-43 (IPv6 passed down when the provider gives one small block) | A relay kind the first record did not design. It belongs to the IPv6 job and waits for O23, as the board says; "Relays" as a place (P-11) gains one more row |
| OW-10 (what the owner meant by "relay") | The planner guessed the Tailscale kinds, the first record guessed the Wi-Fi relay. Still the owner's to say; nothing in this record depends on it |
| My own number in 4.3 of the first record ("about 460 programs" for a full refresh) | Wrong. Measured: one look of every job is 384 questions, 174 of them programs and 210 files; only 239 are different (section 1.3) |

---

## 1. The state view (F-83)

### 1.1 The user's words, and the plain names

| The owner or an engineer says | Plain name here | In the code |
|---|---|---|
| "the state", "all of the complete tables" | **the state**: everything wick keeps or reads to do its work | no one name today: `Wick`, the settings and state folders, the machine |
| "a table" | **a table**: one kind of thing wick keeps many of, with one meaning per row | a `Vec`, a map, a file of lines, or a program's answer |
| "what do they mean" | **a row is…**, and one line per column | comments on struct fields, when there are any |
| routing table, ARP table, conntrack, nftables ruleset, leases | the road map, the neighbours, the tracked connections, the firewall, the addresses handed out | `ip -j route`, `ip -j neigh`, `conntrack`, `nft -j list ruleset`, dnsmasq's lease files |
| "how full is it" | **the cap**: the named number that bounds a table | a `Parameter`, or a constant |
| "who writes this" | the **step** of the lifecycle that writes or reads it | `places.rs` `PLACES` for the lifecycle; nothing for state |

The pages a user reads keep their plain words. The state view is the one page made for the
engineer, so each table shows its expert name beside the plain one, as job pages already do
under "Advanced details".

### 1.2 What wick's state is

Read in the code at `c16fc7f`. "Now" is the recorded board (the simulated machine's showcase
board) after a first start with every job looked at once. Sizes marked (study) are from
[the space study](../research/space.md); (RUN), (monitor), (web) are from those reports;
(est.) is an estimate from the struct's fields. Everything else was counted for this record.

How a value may be shown is written **Open** (anyone who may read the state), **Personal** (it
says something about a person or a device: A99) or **Secret** (never shown to anyone, on any
door: A107).

Who owns a table: in group 1 the part of wickd named under "In the code"; in group 2 wickd
itself or the job whose plan writes the file; in group 3 the kernel or the program that is
asked. "Written at" and "Read at" name the lifecycle's steps (look, choose, check, plan,
apply, keep, undo). "Start" and "the ticks" are wickd's own work, outside any change.

#### Group 1: what wickd keeps in memory

Everything hangs off one struct, `Wick` (`server/src/main.rs:115`, 22 fields, 8 of them behind
their own lock). Its parts are the lifecycle (`Lifecycle`, `server/src/lifecycle.rs:251`), the
guard (`Guard`, `guard.rs:370`), the steady layer (`Steady`, `steady.rs:158`), the monitor
(`Monitor`, which lives in the health checks job's folder: ARCH-2), and five small ones.

| Table | Plain name | In the code | One row is | Written at | Read at | Now | Cap | Shown |
|---|---|---|---|---|---|---|---|---|
| `jobs` | The jobs and what each holds | `Lifecycle::concepts`; each `Concept` is a `Holding` (`concept.rs:525`) | one job: its id; its ways; what each way misses on this machine; the active way; its standing (settled, runs elsewhere, crowded); its settings; what it last saw; whether it has looked | start (load, probe, adopt); look (what it saw); keep (settings) | every step | 29 rows; settings 5,524 B in 296 fields | the jobs built in; a settings file at most `LONGEST_SETTINGS` (256 KiB, a constant, `lifecycle.rs:85`) | Open; 8 settings fields are Secret (uplink 2, wireless network 3, backup 2, hosting 1) |
| `answers` | What the machine last said | `Lifecycle::looked`: a `Cached` per job (`lifecycle.rs:220`) | one job's last look: when; every question with its answer (text, no such file, or failed and why); whether a page is about to use it | look | choose, check, show. Never plan: `propose` drops a kept look first (`lifecycle.rs:656`), except for a timetable's target jobs (`:670`) | 29 rows holding 384 answers, 614,410 B; only 133,098 B are different (1.3) | none in bytes (RQ-H4). `look_cache_seconds` (2) is how long a look is reused, not a bound; rows stay until the next change | the row's facts Open; an answer's text is **never shown** (1.5) |
| `plans` | Plans waiting for Apply | `Lifecycle::plans`: `Planned` (`lifecycle.rs:178`) | one plan: its id; the job; the proposal (settings after, steps, files, impact, problems); who made it; whether it waits for the owner; a timetable's approvals; the secret values it must hide; when it was made | plan (`propose`) | show, apply; dropped at apply, at decline, when `most_plans` is passed | 0; 1 to 20 KB each (study, est.); up to 4 MB with a block list in it | `most_plans` (32); `plan_lifetime_minutes` (15) is checked only at Apply (RQ-H4), so worst case 32 × 4 MB = 128 MB (study) | Open to the owner; the hidden values Secret; to an agent only its own plans' content |
| `change` | The change in flight | `Lifecycle::in_flight`: `InFlight` (`lifecycle.rs:196`), with the keeper (`core/src/keep.rs`) and the undo record | none or one: the job; the settings before; who applied it; its impact; every step done with the old contents of each file it rewrote; the seconds left to Keep | apply | keep, undo, the keep tick | none; the record is 325 B for a one-step plan (study) | one at a time, by construction; `keep_window_seconds` (90); the record at most `answer_limit_kib` (4,096) | Open; old file contents Secret |
| `approvals` | Standing approvals | `Lifecycle::approvals`: `schedule::Approval` | one timetable line the owner approved: the line; its job; the shape of what it starts and ends; when | keep (of a schedules plan) | the clock's tick, plan | 0 | `most_entries` (32), the schedules job's | Open |
| `parameters` | Every named number | `Rules` (`lifecycle.rs`), `Config::tuning`, each job's `Tuning` | one named number: whose it is (wickd or a job); its key; the value in use; its default and range; its unit; where the value came from | start (wickd's); keep (a job's) | every step that has a cap or a time limit | 148 `Parameter` constants in the code; 162 number fields in the 29 forms | the parameters built in | Open |
| `sessions` | Who is logged in | `Guard::sessions`: `Session` | one login: its id; its request-forgery value; when made; when last used; the address it came from; when the password was last typed again | login | every request with a cookie; dropped at logout, when idle, when too old | 0 to 16; about 250 B each (study, est.) | `most_sessions` (16); `session_idle_minutes` (30); `session_longest_hours` (12) | id and forgery value Secret; the address Personal |
| `guesses` | Wrong passwords and tokens | `Guard::passwords`, `Guard::wrong_tokens`: `Guesses`; `pages::WrongPasswords` | one address that guessed wrong: how often; when last; whether the journal was told | a refused login or token | the next try from that address | 0 | `REMEMBERED_SOURCES` (1,024, a constant, `guard.rs:129`) for each list | Personal |
| `calls` | Calls this minute | `Guard::per_address`, `Guard::per_token` | one address or one token: its calls in the last 60 s | every agent request | the same | 0 | `REMEMBERED_SOURCES` (1,024) addresses; `most_tokens` (8) tokens; `mcp_calls_per_minute` (60) inside a row | address Personal; token name Open |
| `tokens` | Agent tokens | `Guard::tokens`: `Token` (`guard.rs:159`) | one token: its name; its first characters; its hash; its scope (read, plan, apply); when made | the Admin access page | every agent request | 0 | `most_tokens` (8) | the hash Secret; the rest Open to the owner, an agent sees only its own row |
| `connections` | Connections held now | `Slots::held` (`guard.rs`) | one address: how many connections it holds | a connection opens or closes | a connection opens | a few | `most_connections` (256) in all, `connections_per_address` (8) in a row. The memory is not in the row: a connection holds a read buffer and one whole answer, up to 271 KB (RUN); 256 clients that never read took wickd to 274 MB (RUN-3) | Personal |
| `checks` | The monitor's checks | `Monitor::tracks`: `Track` (`jobs/health_checks/mod.rs:705`) | one armed check: its line; its name; its health; since when; its last results; an hour of readings and a day of p99s | the health tick | the Status and health pages, the drop rules | none armed; 43,280 B a check (monitor) | `most_checks` (16); `history_kept` (60); `detail_minutes` (60); `day_history_hours` (24); `history_memory_most_kib` (2,048) for all the monitor's histories. 16 checks are 788,800 B | Open (a target the owner typed) |
| `numbers` | The watched numbers | `Monitor::numbers`, one per row of `drops::WATCHED` (A152) | one number a job measures: its job and key; its readings | the health tick, from jobs' metrics | the drop rules, the pictures | 69,120 B (monitor) | the rows of `drops::WATCHED`; `history_memory_most_kib` | Open |
| `events` | Outages, slowdowns and drops | `Monitor::events`: `drops::Event` (`drops.rs:338`) | one stretch that went wrong: its kind; what (a check's name or the uplink); when it started and ended; a few plain words | the health tick | the Status page, the journal | 0; 27,200 B when full (monitor) | `EVENTS_KEPT` (100, a constant, `drops.rs:226`) | Open |
| `reports` | Auto-check reports | `auto_check::Reports` | one run: when; who started it; one finding per test; how long it took | the auto check | the Status page, the agent tool `check` | 0; a few KB each (study, est.) | `REPORTS_KEPT` (5, a constant, `auto_check.rs:37`) | Open |
| `graph-readings` | Live speed readings | `graphs::Readings` (`graphs.rs:88`) | one reading: when; each connection's bytes in and out | a watched `/graphs` page reloads | the same page | 0 (kept only while someone watches) | `READINGS_KEPT` (60) and `MOST_GRAPHS` (8), constants (`graphs.rs:63`, `:72`); under 50 KB (study, est.) | Open |
| `answer-times` | wickd's own answer times | `Steady::times`: a `core::History` per kind (pages, API, MCP, files, login) | one answer: when; how long it took | every answer | the Status page, `GET /api/wickd`, the auto check | fills to 5,000 rows, 120 KB (web) | `answer_times_kept` (1,000 a kind) | Open |
| `faults` | Pages that broke, connections cut | `Steady::counts`, `closed_at_once`, `cut`, `panics`, `journaled` | one count by kind, or one place in the code that panicked (file and line, never the message) | every answer; a caught panic | the Status page | a few counters | `PLACES_REMEMBERED` (64, a constant, `steady.rs:187`) | Open |
| `wickd` | wickd itself | single fields of `Wick` and `Lifecycle` | one fact: when it started; where it listens; its version; its memory now (`VmRSS`, `auto_check.rs:82`); the clock's last minute; the journal chain's last check (kept 60 s, A159); whether the gatekeeper's table was seen (kept 15 s); why changes are blocked, if they are; jobs left out or not adopted; the jobs being looked at now | start; the ticks | pages | about 15 facts | built in | Open |

Not state, though `Wick` holds it: the stylesheet, the layouts and the skinned pages (made once
at start from the program's own files), and the handles (`machine`, `journal`, `steady`).

#### Group 2: what wick keeps on disk

Two folders are wick's own: the settings folder (`/etc/wick`) and the state folder
(`/var/lib/wick`). The rest are files wick writes for the programs it drives.

| Table | Plain name | Where | One row is | Written at | Read at | Now | Cap | Shown |
|---|---|---|---|---|---|---|---|---|
| `settings-files` | Each job's settings | `/etc/wick/<job>.json` | one job's file: which way does the job; the job's settings; the active way's own settings | keep (never before: a saved page makes only a plan) | start | 29 files, 5,524 B, the largest 840 B; about 300 to 500 KB with every list full (study, est.) | each list's own cap (`most_rules` 64, `most_doors` 64, `most_peers` 64, `most_fixed_addresses` 256, `most_entries` 32); a file at most 256 KiB | Open; secret fields Secret |
| `server-settings` | wickd's own settings | `/etc/wick/wickd.json` | one file: the password's hash; each token's hash, name and scope; where to listen; the home interfaces; the server's parameters (`tuning`); the mode; and, by P-25, the profile | the Admin access page; by hand | start | 129 B with a password (study) | `most_tokens` (8) | hashes Secret; the rest Open |
| `restored` | Settings put aside by a restore | `/etc/wick/restored/*.json` | one job's settings as a backup held them | apply (of a restore) | the Backup page | 0 | `most_backups` bounds what can be restored | as `settings-files` |
| `kept-tables` | Each job's firewall table, as kept for the next start | `/etc/wick/nftables/wick_*.nft` and `.check` (ten names: gatekeeper, doors, nat, access, guest, usage, names, balance, shaping, blocklist) | one job's table as text (A22) | apply | start (the first guard, then each table); look | a few KB each (study, est.) | the job's own list caps | Open |
| `journal` | The journal | `/var/lib/wick/journal.log` and its put-aside files | one line: when; who (the owner, an agent by name, the clock, wickd at start); what they did; the job and plan; the chain value that ties it to the line before | every step that changes or refuses something | the System page (the tail); the chain check | 2,855 B after a first start, 12 lines of 119 to 833 B (study) | `journal_most_kib` (1,024) × (`journal_files_kept` (4) + 1) = 5 MiB; `journal_keep_days` (30). It does not hold while plans are made (RUN-1) | Open to the owner; addresses in login lines Personal |
| `journal-key` | The journal's key | `/var/lib/wick/journal.key` | one key that makes the chain | first start | every journal line | 65 B | one | Secret |
| `undo-record` | What to put back | `/var/lib/wick/pending-apply.json` | none or one: the plan; the job and way; each step done, with the old contents of every file it rewrote | apply, step by step | keep (removed), undo, start (a crash is undone) | absent; 325 B for a one-step plan (study) | `answer_limit_kib` (4,096) | Secret (old file contents) |
| `approvals-file` | Standing approvals, kept | `/var/lib/wick/schedule-approvals.json` | as `approvals` in group 1 | keep | start | absent | `most_entries` (32) | Open |
| `timetable` | The timetable and what is due | `/var/lib/wick/schedules/timetable.json`, `schedules/due/*` | one timetable line; one mark that a line is due | apply (of a schedules plan); a systemd timer | the clock's tick | absent | `most_entries` (32) | Open |
| `health-files` | The armed checks and their sums | `/var/lib/wick/health/checks.json`, `state.json` | one armed check; one check's sums since it was armed | apply (of a health checks plan); the health tick | the health tick; look | a few KB (study, est.) | `most_checks` (16) | Open |
| `usage-history` | Traffic by month | `/var/lib/wick/usage/history` | one line: a month; a connection; bytes in and out | `wickd usage-snapshot` (A91), by a timetable line | look (the usage job) | 0 until the owner adds a snapshot | `history_months` (13); `HISTORY_MOST_LINES` (25,000, a constant, `programs/wickd.rs:152`): about 1.5 to 2 MB (study, est.) | per connection, never per device (A99): Open |
| `backups` | Backups | `/var/lib/wick/backups/*`, `backup-staging/*` | one backup: its name; when; its size; sealed or plain | apply (of a backup plan) | look; the Backups page | 0; 3 to 8 KB each (study, est.) | `most_backups` (10) × `largest_backup_kib` (2,048) = 20 MiB | the list Open; a backup's contents Secret |
| `lists` | Downloaded lists | `/var/lib/wick-blocklist/*.download`, `/var/lib/wick-gatekeeper/*.download` | one list: its name; its size; how many names or addresses; when fetched | apply (a download step) | look; plan | none by default | `largest_download_kib` (4,096) each and `most_list_text_kib` (2,048) together; `most_blocked_names` (85,000); `largest_list_download_kib` (1,024); `most_list_addresses` (20,000) | Open |
| `tls` | The certificate and its key | `certificate.pem`, `key.pem` (`tls.rs:125`) | one certificate; one key | first start with TLS | start | about 0.6 KB and 0.25 KB (study, est.) | one each | the key Secret |
| `written-files` | Files written for the programs wick drives | dnsmasq's, hostapd's, NetworkManager's, chrony's, systemd's folders; `/etc/wick/dnsmasq/…`, `/etc/wick-dnsmasq/…`, `/etc/wick/hosting/…` | one file: its path; the job and way that may write it; that change's impact; whether it holds a secret | apply | look (by the same way, and by the jobs that meet it on the machine: A23, A33) | the 29 active ways declare 221 changes (programs and files) | each job's own caps | the path Open; a file's text **never shown** (1.5) |
| `run-files` | Files for the helper, a new end and the first guard | `/run/wick/helper.sock`, `/run/wick/admin-names`, `/run/wick-tunnel/new-end.conf` (while wick runs); `/usr/lib/wick/first-guard*.nft` (installed) | one file and what it is for | start; apply | the helper; look; the first guard at boot | a few | built in | `new-end.conf` Secret (a new end's private key, shown once) |

#### Group 3: what the machine holds, that wick reads or changes

wick keeps none of these. A way reads one when it looks (`Way::looks`, then `Way::see`) and
changes one only through a plan's steps (`Way::plan`, run by the applier at apply and put back
at undo). "Asked by" counts the jobs whose active way asks the question in one look.

| Table | Plain name | Expert name (the question) | One row is | Now: rows, bytes | Asked by | Shown |
|---|---|---|---|---|---|---|
| `addresses` | Interfaces and their addresses | `ip -j addr` | one interface: its name; up or down; its hardware address; each address with its length | 11 interfaces, 13 addresses; 5,033 B | 20 jobs | Open (the router's own) |
| `links` | Links and their counters | `ip -j link`; `ip -j -s link` | one link: its kind; what it belongs to; bytes, packets, errors and drops each way | 2,918 B; 5,053 B | 1 each | Open |
| `roads` | The road map | `ip -j -4 route show table all`; the same with `-6` | one road: where to; through which next router and interface; its metric; its table; who made it | 22 and 17 roads; 2,937 B and 2,084 B | 17 and 11 | Open |
| `road-rules` | The road rules | `ip -j rule`; `ip -j -6 rule` | one rule: its place in the order; what it matches (a source, a mark); which table it sends to | 7 and 6; 446 B and 397 B | 2 and 1 | Open |
| `neighbours` | Devices seen nearby | `ip -j neigh` | one device: its address; its hardware address; on which interface; how sure the kernel is | 5; 415 B | 3 | Personal |
| `firewall` | The firewall | `nft -j list ruleset` | one table, chain, rule or set: whose it is (`wick_*` is a job's, A22); its hook and order; what a rule matches and does; its counters | 4 tables, 21 chains, 47 rules; 15,884 B | 15 | Open; a set's addresses Personal |
| `profiles` | NetworkManager's connections | `nmcli -t -f … connection show`, and one question per profile | one profile: its name and id; its kind; its device; active or not; its file | 12; 1,529 B, and 287 B for the home profile's own question | 9 | Open; a key in a profile Secret |
| `nm-devices` | NetworkManager's devices | `nmcli -t -f … device` | one device: its kind; its state; its profile | 12; 501 B | 3 | Open |
| `radios` | The radios | `iw phy`; `iw dev` | one radio: its bands, channels, widths and limits; or one interface on a radio: its kind, channel and name | 54,936 B; 598 B | 2; 13 | Open |
| `stations` | Devices on the Wi-Fi | `iw dev <interface> station dump`; `hostapd_cli all_sta` | one device: its hardware address; its signal; its rates; bytes each way; how long joined | 1; 715 B | 2 | Personal |
| `air` | The air: other networks and how busy each channel is | `iw dev <interface> scan dump`; `survey dump` | one network heard (its name, channel, signal); one channel's busy time | 6 networks, 99 channels; 1,239 B and 12,106 B | 1 each | other people's network names: Personal |
| `leases` | Addresses handed out | dnsmasq's lease files (`/var/lib/wick-dnsmasq/*.leases`, NetworkManager's) | one device: until when; its hardware address; its address; the name it gave | 3; 415 B | 2 | Personal |
| `name-servers` | Who answers names | `resolvectl status` | one link: its name servers; its search names; whether answers are checked | 3,627 B | 2 | Open |
| `doors` | Doors that are open on the router | `ss -H -t -u -a -n -p` | one listening door: the protocol; the address and number; the program behind it | 29; 3,603 B | 4 | Open |
| `queues` | The queues | `tc -j qdisc show` | one queue on an interface: its kind; its limits; what it sent, dropped and delayed | 15; 1,987 B | 1 | Open |
| `tracked` | Conversations the kernel follows | `/proc/net/nf_conntrack`, with its count and its limit beside it | one conversation: both ends; the protocol; its state; bytes each way | 4 in the recording; not asked until the owner turns the list on (A99) | 0 | Personal |
| `kernel-settings` | Kernel switches | `sysctl -n …` | one switch and its value (forwarding, redirects, source checks) | 2 questions | 1 each | Open |
| `services` | Services and timers | `systemctl show -p ActiveState …`; `systemctl list-units --type=timer` | one unit: running or not; one timer: when next | 6 units asked, 9 timers recorded | 7 for the busiest (the home network's dnsmasq) | Open |
| `clock` | The clock | `timedatectl show`; `date`; `chronyc -n -c tracking` | one fact: the time, the zone, whether it is set from a server, how far off | 145 B | 4 | Open |
| `system-log` | The system's log, its last lines | `journalctl -o json -n 200`, the same with `-k` | one line: when; which program; what it said | 2,934 B and 1,369 B | 1 each | Personal (devices' names appear) |
| `software` | Updates waiting | `apt list --upgradable`; the sources folder | one package with a newer version | 920 B | 1 | Open |
| `tailnet` | The Tailscale network | `tailscale status --json`; `tailscale debug prefs` | this router's own entry; one other machine; one switch | 1,126 B and 528 B | 1 | Personal (other machines, the account) |
| `board-files` | The board's own facts | 33 files under `/proc`, `/sys` and the device tree, through `board::READS` (A154) | one fact: the model; a sensor's heat; a light; the memory | 58,452 B with the radios | 1 job, and any job through the shared module | Open |
| `read-files` | Other programs' files that wick reads | each way's `Allow::File` reads | one file: read, or not there | 172 different files asked for; 14 read, 158 not there on the recorded board | several | the fact Open; the text **never shown** |

One look of each of the 29 jobs asks 384 questions (174 programs, 210 files) and gets 61 answers
with text, 158 "no such file" and 20 failures among the 239 that are different. The 29 active
ways declare 299 reads between them.

### 1.3 Two facts the design stands on

**The same answer is kept many times.** A kept look belongs to a job, so a question that
fifteen jobs ask is asked and kept fifteen times.

| Question | Bytes | Jobs that ask it | Bytes kept |
|---|---|---|---|
| `iw phy` | 54,936 | 2 | 109,872 |
| `nft -j list ruleset` | 15,884 | 15 | 238,260 |
| `ip -j addr` | 5,033 | 20 | 100,660 |
| `ip -j -4 route show table all` | 2,937 | 17 | 49,929 |
| `ss -H -t -u -a -n -p` | 3,603 | 4 | 14,412 |
| `ip -j -6 route show table all` | 2,084 | 11 | 22,924 |
| `nmcli … connection show` | 1,529 | 9 | 13,761 |
| all 38 questions that two or more jobs ask | 94,505 once | | 575,817 |
| everything, all 29 jobs | 133,098 once | | 614,410 |

So 4.6 times the bytes, and 174 program runs for a full refresh where 67 are different. This is
the root that RQ-H4 (kept without a bound), RQ-M1 (parsed again and again) and RQ-H3 (the
parsed ruleset copied by many jobs) share; ARCH-17 files what is new in it.

**A look's answers hold what no page shows.** Two of the 67 programs are `od … /dev/urandom`,
asked by the tunnel job (jobs do no input or output of their own, so a way that needs fresh
random bytes for a new key asks the machine for them in its look), and files are kept as their
whole text. So a kept answer is not safe to show as it is, to anyone. The state view shows
only what a declaration names, column by column (P-23).

### 1.4 The shape in code

**A table is data.** One declaration per table, in the file of the module that owns it:

```rust
// core/src/state.rs: data only. Names are a sketch; the rules below are the design.
pub struct Table {
    pub id: &'static str,           // "addresses": the page is /state/addresses
    pub plain: &'static str,        // "Interfaces and their addresses"
    pub expert: &'static str,       // "ip -j addr"
    pub row: &'static str,          // "one network interface"
    pub columns: &'static [Column],
    pub held: Held,                 // Memory, Disk or Machine
    pub cap: Cap,                   // a Parameter, a named constant, or the machine's own
    pub steps: &'static [Touch],    // which step reads or writes it, by which function
    pub source: &'static str,       // file!() of the owner
}
pub struct Column {
    pub key: &'static str,
    pub plain: &'static str,
    pub expert: &'static str,
    pub shown: Shown,               // no default: a column must say
}
pub enum Shown { Open, Personal, Secret }
pub enum Held { Memory, Disk, Machine }
pub enum Cap { Parameter(&'static Parameter), Constant(&'static str, u64), Machine }
pub struct Touch { pub stage: Stage, pub writes: bool, pub function: &'static str }
pub struct Counted {                // what a part answers about one of its tables
    pub table: &'static Table,
    pub rows: usize,
    pub bytes: usize,
    pub fullest: Option<usize>,     // bytes at the cap
    pub age: Option<Duration>,      // for a machine table: how old the kept answer is
}
```

Who declares what, so that nothing is gathered by a page:

| Kind of table | Declared in | How the view finds who reads and writes it |
|---|---|---|
| A machine table | the program's file in `programs/`, beside the allowance, the question and the parser that are there today (`ip.rs` has `READ_ADDRESSES`, `addresses()`, `Interface`, `parse_interfaces`). One list, `programs::TABLES`, names them all | read at look by every way whose `WayAbout::reads` holds the table's allowance; may be changed at apply by every way whose `WayAbout::changes` runs one of the programs the table names as its writers. Derived, never typed in twice |
| A job's settings | nowhere new: `Concept::fields()` already gives every field with its plain help, its expert text and whether it is secret | the job itself; written at keep |
| A file wick writes for a program | nowhere new: every way's `changes` already names each file with its impact | the way that declares it |
| A file wickd keeps for itself | the module that writes it: `journal.rs`, `applier.rs` (the undo record), `config.rs`, `tls.rs`, `schedule.rs` | its `steps` |
| A table in wickd's memory | the part of wickd that holds it reports its own tables: a count, the bytes now and the bytes at its cap. One list in the server names the parts. This is the seam ARCH-9 asks for, with one more thing to list | its `steps` |

Three rules make it hold:

1. **The view names no table.** The page, the API and the agent tool walk the declarations.
   A new table is one declaration and, for a machine table, one line in `programs::TABLES`.
2. **Each part counts itself.** A part of wickd answers "how many rows, how many bytes, how
   many at the cap" under its own lock and returns numbers; nobody else reaches into it. No two
   locks are ever held together for the view.
3. **A table's steps are checked like the lifecycle's places.** `steps` names functions the way
   `places.rs` does, and the same test (`every_function_named_is_in_its_file`) finds them.

**One answer per question (P-24, ARCH-17).** What the machine said is kept once per question,
with when it was read and which jobs ask it, in one module that counts its bytes and holds them
under a named cap. A job's look is then "these questions, as fresh as I need them". On the
recorded board that is 133 KB kept instead of 614 KB, and 67 program runs for a full refresh
instead of 174. The state view's machine tables read this same store, so the view adds no copy.
How it is built is the lifecycle lane's (RQ-H4 is in Doing); what the state view needs from it
is only "one answer per question, with its age and its askers".

**What the view costs.** The owner's rule for it: it must not make the router work harder than
its page says. So the page says, and a test holds it:

| Door | Asks the machine | Work in wickd | Answer size |
|---|---|---|---|
| The list (`/state`, `GET /api/state`, the agent tool with no table) | **nothing**: no look, no program, no file read | one count per table, each under its own part's lock for the time it takes to read a few lengths; about 60 rows | about 15 KB as a page, under 10 KB as JSON (est.: 60 rows of 150 to 250 B) |
| A table in wickd's memory | nothing | a copy of at most `state_rows_shown` (a new parameter, 200) rows under that part's lock | bounded by the cap and the page size |
| A table on disk | nothing new: sizes wickd already knows; for the journal, the tail reader the System page uses (A159) | reads at most `state_rows_shown` lines | the same |
| A machine table | **at most its one question**, asked as an active way that declares it (A150's rule), and not at all when an answer younger than `look_cache_seconds` is kept. When no active way declares it, the page says so and asks nothing | one parse | the answer's own size, cut at `state_rows_shown` rows |

No door refreshes by itself: the pages are `no-store` with a link to read again, and nothing in
them reloads. Agent calls count against `mcp_calls_per_minute` like any call. A machine
table's question runs through the machine seam, so it has the same time limit (20 s) and size
limit (4 MiB) as a look. The lesson is SEC-8 and BB-3: a door that can be made to sweep the
machine is a way to make the router busy.

### 1.5 The three doors, and who sees what

**The page, `/state`** (the owner, logged in). Tables, not cards: an engineer scans columns.

1. One line at the top: how many tables in each group, the bytes kept in memory now and at
   the fullest the caps allow, and the profile in use.
2. Three tables, one a group: the table's plain name with the expert name under it; what a
   row is; rows now; size now; the cap, as the parameter's name with its value in use; the
   step that writes it and the steps that read it; for a machine table, how old the kept
   answer is. A mark where a table holds Personal or Secret columns.
3. `/state/<table>`: what a row is and every column's meaning (plain and expert); the cap and
   where its value came from (the default, the profile, or the owner's own number); the steps
   with their functions and files; the jobs and ways that read or change it, each a link to
   its job page; then the rows, a page at a time.
4. On a phone each row becomes a short block (name, rows, size, cap) with the rest behind the
   row's link, and nothing scrolls sideways. The page adds no new kind of node: it stands on
   the view tree's table, so it wants UX-3 (tables break words) fixed first.

**The API.** `GET /api/state` gives the list and `GET /api/state/<table>` one table, in the
shape of the declaration: `id`, `plain`, `expert`, `held`, `row`, `columns` (each with `shown`),
`rows`, `bytes`, `fullest`, `cap` (`parameter`, `value`, `from`), `steps`, and for one table its
`cells`. A session is needed, as for `/api/jobs`.

**The agent tool, `state`** (the eighth; scope `read`). With no argument, the list. With a
table, that table. The same functions as the page, through the one renderer.

| What | The owner (page and API) | An agent |
|---|---|---|
| A Secret column | never: the cell says "kept secret", so the engineer knows the column exists | never, and the column is not listed |
| The text of a program's answer or of a file | never: only the columns a declaration names | never |
| A Personal column or table (`neighbours`, `stations`, `leases`, `air`, `tracked`, `system-log`, `tailnet`, a set's addresses) | shown | **the count only**, by default. An agent can already read what the Devices page shows through `look`; the state tool gives it nothing more. Whether to allow rows is the owner's (section 7) |
| Who is at the door (`sessions`, `guesses`, `calls`, `connections`) | shown, without the Secret columns | the counts only |
| `tokens` | every row, without the hash | its own row |
| `plans`, `change` | every row | the job, the age and who made it; the content only of its own |
| `journal` | the tail, as the System page shows it | its size, its line count and the chain check's result; no lines |
| `server-settings` | the keys and the named numbers | the named numbers only (`parameters`) |
| Everything Open | shown | shown |

One renderer decides this from the column's `shown` and the viewer. No table has code of its
own for it, so a new table cannot forget.

### 1.6 How it ties a concept to the lifecycle

- **From a job to its state.** Each job page gains, under "Advanced details", a section drawn by
  the shared screen from the declarations: the tables its active way reads when it looks, the
  tables and files it may change when a plan is applied (with each change's impact), its
  settings file, how many of its answers are kept and how old, and its plans that wait. Every
  row links to `/state/<table>`. The job writes none of it.
- **From a table back to the jobs.** `/state/<table>` lists every job and way that reads or
  changes it, with the step and the function (`uplink`, way `cable`, look, `looks` and `see` in
  `jobs/uplink/cable.rs`).
- **From a step to its state.** `/lifecycle` gains, under each stage, the tables that stage
  reads and writes. The same declarations, turned the other way.
- **Each row names its step where it has one.** A plan's row says who proposed it and when; a
  kept answer says which look asked it; a journal line carries its step's word; a parameter
  says where its value came from.
- **One document, kept true by a test.** `docs/state.md` holds the three tables above, made
  from the declarations, the way `docs/lifecycle.md` is made from `PLACES`
  (`the_lifecycle_doc_matches_the_code`). The tables in 1.2 are its first draft.

### 1.7 Build order

Each story is one builder. "After" names what must be merged first.

| Story | What | Files | Size | After | What proves it |
|---|---|---|---|---|---|
| ST-1 | The declaration and the one renderer: `Table`, `Column`, `Shown`, `Cap`, `Counted`; a table drawn as a view tree for a viewer | `core/src/state.rs` (new), one line in `core/src/lib.rs` | M | nothing | a Secret cell holding a marker word is in no drawn tree, for each of the three viewers; a column cannot be declared without `shown` (it does not compile) |
| ST-2 | The machine tables: a declaration and a rows function beside each reader, and `programs::TABLES`. First the twelve most asked (`addresses`, `roads`, `road-rules`, `neighbours`, `firewall`, `profiles`, `nm-devices`, `radios`, `stations`, `doors`, `name-servers`, `queues`) | `packages/router/src/programs/{ip,nft,nmcli,iw,ss,resolvectl,tc}.rs`, `programs/mod.rs` | M | ST-1 | every program a way declares in `reads` belongs to one table or is on a short named list with a reason (version questions, random bytes, `modinfo`); each rows function is tested on the recorded answer |
| ST-3 | The other twelve machine tables | the other files of `programs/`, `board/mod.rs` | S | ST-2 | the same test, with the named list shorter |
| ST-4 | wickd's own memory: each part reports its tables (count, bytes, bytes at the cap) and gives rows for a viewer; one list of parts | `server/src/state.rs` (new); one function added at the end of `lifecycle.rs`, `guard.rs`, `steady.rs`, `health.rs`, `auto_check.rs`, `graphs.rs`, `schedule.rs` | M | ST-1; the lifecycle lane's RQ-H4 merge (same file) | every field of `Wick` and `Lifecycle` that holds a collection belongs to a table or is on a named list with a reason (a test reads the struct, as A139's test reads the jobs); `fullest` moves when its parameter moves |
| ST-5 | The disk tables: wickd's own files, and the files ways declare | `packages/router/src/journal.rs`, `applier.rs`, `server/src/config.rs`, `tls.rs`, `schedule.rs`, `server/src/state.rs` | S | ST-4 | every path a way declares as a change is a row; no file's text is in any answer |
| ST-6 | The page `/state` and `/state/<table>`, in the menu beside Lifecycle and Concepts | `server/src/state.rs`, one row in `places.rs`, the menu's list | M | ST-2, ST-4, ST-5 | with a machine that counts, the list asks 0 questions and a machine table at most 1; every table id answers 200; the marker word is in no page; the phone layout has no sideways scroll (the look's own test) |
| ST-7 | `GET /api/state` and `/api/state/<table>` | `server/src/api.rs` | S | ST-6; RUN-3's send time limit | the same cost and marker tests through the API; no session, no answer |
| ST-8 | The agent tool `state`, scope `read` | `server/src/mcp.rs` | S | ST-6 | `tools/list` shows it for every scope; with the table above as a test: no Secret, no Personal row, no other actor's plan content, no journal line; the calls are counted |
| ST-9 | The ties: the job page's section, the stages' state on `/lifecycle`, and `docs/state.md` made from the code | `core/src/screen.rs`, `server/src/places.rs`, `docs/state.md` (new), `docs/guide` (one page) | S | ST-6 | `the_state_doc_matches_the_code`; every table names at least one step and every function it names exists |
| ARCH-17 | One answer per question (the lifecycle lane's, with RQ-H4) | `server/src/lifecycle.rs`, `server/src/look.rs`, `packages/router/src/concept.rs` | L | nothing here | on the recorded board the kept answers are under 140 KB with every job looked at; a full refresh runs each different program once |

After ST-1 two tracks run side by side: ST-2 then ST-3, and ST-4 then ST-5. ST-7, ST-8 and
ST-9 run side by side after ST-6. The view does not wait for ARCH-17: until it lands, `answers` is declared
with a row per job, and afterwards with a row per question.

### 1.8 Not built, and why

- **No changing anything from the state view.** It reads. Every change still goes through a
  job's own lifecycle, or it would be a second way to change the router with no plan.
- **No raw answers, no file text**, for the reason in 1.3.
- **No query language.** A table id and a page number are the whole interface.
- **No stream.** No socket, no events, no auto-refresh: a door that pushes is a door that
  works while nobody looks (A20).
- **No store.** No database and no new file on the router: every table is a view of what
  exists.
- **No "what changed" between two moments.** The journal already says what changed and who
  did it.

---

## 2. Two memory scenarios (F-84)

The owner: "the binary size being up to 12 MB is good, but also the memory is …
ultraefficient. Give another scenario, 12 MB along with about 1 GB of RAM and also capable of
doing it fast should be good." [The space study](../research/space.md) measured what wick
needs and proposed one `profile` setting. This section takes that proposal, says how it is
built so that it cannot change what a router does, and names every cap it sets. The budgets
themselves are the owner's (the study's Q2).

### 2.1 What the study found that the design stands on

| Fact | Number | From |
|---|---|---|
| Idle, after start | 8.2 to 8.4 MB on a Mac; 5.5 MB on the board in round 2, before 14 more jobs | study |
| Idle, after every page | 19.2 to 21.3 MB against a budget of 20 MB | study; RUN-4 |
| One login | 8.3 MB to 30.7 MB, and it stayed (one Argon2id hash holds 19 MiB) | study |
| One agent call | 7.4 MB to 27.0 MB: the token is checked with the same hash on **every** call (`guard.rs:694`) | `known:` black-box (2), left for the fix pass |
| Plans waiting | worst case 32 × 4 MB = 128 MB | study; RQ-H4 |
| A crowd | 128 clients 155.5 MB; 256 that never read 274 MB, never given back | RUN-3, O31 |
| A block list chosen | +8.1 to +20.6 MB of list text in wickd | swarm-shield; S-1 |
| What the machine said, kept | 614 KB where 133 KB is different | section 1.3 |

So the small scenario's 20 MB holds today only while nobody logs in and no agent calls. Four
fixes are in Doing and stand before any budget: lists by reference (S-1), kept looks
and plans with a bound (RQ-H4, ARCH-17), the send time limit (RUN-3), the journal's cap
(RUN-1). The fifth is the password check's cost (2.6, Q3). None of them is a profile matter:
copies and leaks cost the same on a big machine.

### 2.2 The mechanism (P-25)

**One program, one setting, read from a file.**

1. `wickd.json` gains one key: `"profile": "small"` or `"roomy"`. Absent means small. Any
   other word and wickd does not start, with one plain sentence, like any other bad setting.
2. **A cap's default is its small value.** Every cap is a named `Parameter` (A15); its
   `default` is what a small router gets. One table, `ROOMY`, gives the roomy value for the
   caps that differ (2.3). It is data in one file, as `drops::WATCHED` is (A152): a reader sees
   the whole difference between the two scenarios in one screen. It lives in the router
   package, where the concept and the server can both name it, and names each cap by its
   owner and key; the word `Profile` itself is core's.
3. **The value in use** is, in this order: the owner's own number for that cap (in
   `wickd.json`'s `tuning`, or the job's settings); else the profile's; else the default. One
   function decides it, `Tuning::get` (`core/src/parameter.rs:64`), which today returns "the
   chosen value, or the default". The profile's values are handed to a `Tuning` when its
   settings are loaded: by `Config::load` for wickd's own, by the concept for a job's. No
   global, so a test can run both profiles in one process.
4. **It is shown.** Every cap's field under "Advanced details" says its default, its roomy
   value, the value in use and where that came from ("from the profile", "set by you"). The
   state view's `parameters` table has the same column (1.2).
5. **It takes effect when wickd starts**, like `workers` and every other server setting, and
   the start's journal lines say which profile is in use.
6. **wickd never picks the profile from the machine while it runs.** The installer (F-55)
   writes the first value: `roomy` when the machine has at least `roomy_from_mb` of memory (a
   named default, 512), else `small`, and says which it wrote and why. The System page, which
   already reads the machine's memory, says it beside the profile in use (one of wickd's own
   cards, A39), so an owner sees when the two do not fit.

**Why a file and not the machine.** A settings folder is moved between machines by backup and
restore, and memory seen changes between boots (a container's limit, a board with shared
video memory). A profile read from the machine would change every cap of 2.3 with no line in
the journal and no change by the owner, and no test on the simulated machine could hold it.

**Why not the other shapes.**

| Shape | Why not |
|---|---|
| Only today's separate caps (the study's Q1.B) | The owner tunes twenty numbers by hand, and no test can say "the roomy machine", so scenario B has no gate |
| Two builds (a cargo feature) | Two programs to test, ship and flash; the owner asked for one binary |
| Caps worked out from the memory found (a formula) | Not explainable in one sentence, not testable without faking the machine, and the same file behaves differently after a restore |
| A third profile (medium) | No hardware class in the study needs it; a single cap set by hand covers the machine in between |

### 2.3 Every cap the profile sets

"Today" is the default in the code at `c16fc7f`. Where small differs from today (seven values,
marked *), today's default changes; that is part of what the owner is asked in Q2 to Q9.
Roomy values are the study's recommended options unless marked (mine).

| Cap | Where it is | Today | Small | Roomy | Bounds | Waits for |
|---|---|---|---|---|---|---|
| `look_cache_seconds` | `server/src/config.rs:259` `LOOK_CACHE` | 2 | 2 | 10 | how long an answer is reused | ARCH-17 (Q8) |
| `answers_kept_most_kib` | new, with ARCH-17 | none | 2,048 (mine) | 16,384 (mine) | `answers`, in bytes | ARCH-17 (Q8) |
| `most_plans` | `server/src/config.rs:129` `MOST_PLANS` | 32 | 8 * | 64 | `plans` | RQ-H4: expired plans dropped by the tick (Q8) |
| `most_sessions` | `server/src/config.rs:69` `MOST_SESSIONS` | 16 | 4 * | 64 | `sessions` | nothing |
| `most_connections` | `server/src/config.rs:159` `MOST_CONNECTIONS` | 256 | 64 * | 512 | `connections` | RUN-3 (Q9) |
| `workers` | `server/src/config.rs:249` `WORKERS` | 1 | 1 | 4 | threads | nothing |
| `blocking_threads` | `server/src/config.rs:314` `BLOCKING_THREADS` | 8 | 4 * | 16 | threads for slow work | nothing |
| `answer_times_kept` | `server/src/config.rs:324` `ANSWER_TIMES_KEPT` | 1,000 | 1,000 | 10,000 | `answer-times` | nothing |
| `journal_most_kib` | `packages/router/src/journal.rs:76` `JOURNAL_MOST` | 1,024 | 1,024 | 16,384 | `journal`, one file | RUN-1 (Q4) |
| `journal_files_kept` | `packages/router/src/journal.rs:87` `JOURNAL_KEPT` | 4 | 4 | 8 | `journal`, put-aside files | RUN-1 (Q4) |
| `history_kept` | `jobs/health_checks/mod.rs:129` `HISTORY_KEPT` | 60 | 60 | 1,000 | `checks`, the results list | MS-2 |
| `history_memory_most_kib` | `jobs/health_checks/drops.rs:198` `HISTORY_MEMORY_MOST` | 2,048 | 2,048 | 8,192 (mine: room for 1,000 results a check) | `checks`, `numbers`, `events` together | MS-2 |
| `history_days_kept` | new | none | 0 | 30 | a new disk table: a day's p99s, written once an hour | Q5 |
| `graph_readings_kept` | `server/src/graphs.rs:63` `READINGS_KEPT`, a constant today | 60 | 60 | 600 | `graph-readings` | ARCH-19 |
| `auto_check_reports_kept` | `server/src/auto_check.rs:37` `REPORTS_KEPT`, a constant today | 5 | 5 | 50 | `reports` | ARCH-19 |
| `password_check_memory_kib` | `server/src/secrets.rs:132`, `:140` (`Argon2::default()`), no name today | 19,456 | 7,168 * | 19,456 | the memory of one login or one agent call | Q3; security's review |
| `password_check_passes` | the same | 2 | 5 * | 2 | the same check's time | Q3 |
| `most_blocked_names` | `jobs/blocklist/mod.rs:139` `MOST_NAMES` | 85,000 | 85,000 | 1,000,000 | `lists`, the built hosts file | S-1; and `answer_limit_kib` must stop being the write limit (Q6) |
| `most_list_text_kib` | `jobs/blocklist/mod.rs:119` `MOST_LIST_TEXT` | 2,048 | 2,048 | 32,768 (mine: about 30 B a name) | `lists`, text taken in | S-1 (Q6) |
| `largest_download_kib` | `jobs/blocklist/mod.rs:109` `LARGEST_DOWNLOAD` | 4,096 | 4,096 | 32,768 (mine) | `lists`, one download | S-1 (Q6) |
| `most_backups` | `jobs/backup/mod.rs:108` `MOST_BACKUPS` | 10 | 5 * | 50 | `backups` | MS-2 (Q7) |
| `wickd_memory_most_mb` | `jobs/health_checks/drops.rs:187` `WICKD_MEMORY_MOST` | 20 | 20 | 64 | the idle budget the auto check holds | Q2 |
| `wickd_memory_worst_mb` | new | none | 48 | 320 | the worst-moment budget the gate holds (2.7) | Q2 |

That is 23 caps: 16 are parameters today, 2 are constants (ARCH-19), 5 are new. All the roomy
values fit the ranges the parameters have today.

**The same in both, on purpose.** `connections_per_address` (8), every request and header
limit, every time limit (`request_timeout_seconds`, `answer_time_seconds`,
`command_time_limit_seconds` 20, `keep_window_seconds` 90, `plan_lifetime_minutes` 15),
`answer_limit_kib` (4,096), every login and agent limit (`login_tries`, the pauses,
`login_attempts_per_minute`, `mcp_calls_per_minute`, `session_idle_minutes`,
`session_longest_hours`, `reauth_window_minutes`, `most_tokens`, `agent_apply_pause_seconds`),
`journal_keep_days`, `most_checks`, `detail_minutes`, `day_history_hours`, `history_months`,
each job's list caps (`most_rules`, `most_doors`, `most_peers`, `most_fixed_addresses`,
`most_entries`), the gatekeeper's list caps, `largest_backup_kib`, and the named constants
`REMEMBERED_SOURCES`, `EVENTS_KEPT`, `PLACES_REMEMBERED`, `MOST_GRAPHS`, `HISTORY_MOST_LINES`.
An owner who wants 256 door rules on a big machine sets that one cap.

### 2.4 What may never differ between the two (P-26)

1. **What a plan does.** A cap bounds what is kept or accepted. It never reaches `Way::plan`.
   The same change on the same machine makes the same steps, files and impact under both
   profiles, or is refused with a sentence that names the cap.
2. **How fresh a plan is.** A plan is made from a fresh look under both: `propose` drops a kept
   look first (`lifecycle.rs:656`). One place reuses a kept look today, the timetable's target
   jobs (`lifecycle.rs:670`); at 10 s that would matter, so the test in 2.7 closes it.
3. **The lifecycle.** Look, choose, check, plan, apply, keep or undo; the keep window; what is
   journaled. Roomy keeps more journal, not different lines.
4. **Every limit that guards.** Tries, pauses, sessions' lifetimes, request sizes, per-address
   limits, the time and size limit on every command.
5. **What is secret or personal**, and what each door shows.
6. **The files.** A settings folder, a backup and a journal made under one profile are read
   under the other. A password hash made under one cost is checked under the other (the hash
   carries its own cost) and replaced at the next correct login.
7. **Lowering a cap removes nothing.** A table over its new cap takes no more until it is
   under: ten backups stay ten when `most_backups` becomes five, and a new one is refused.
8. **The pages' words and the API's shapes.**
9. **The program.** One binary; `profile` is data.

### 2.5 What "fast" buys at each place

In the reports' numbers. "Not measured" means no report has the number on the board.

| Place | Small | Roomy | What roomy buys | What it costs |
|---|---|---|---|---|
| Answers reused | 2 s | 10 s | A page inside 10 s of the last look runs no program. A full refresh is 174 program runs today, 67 after ARCH-17. An agent at its 60 calls a minute causes at most 6 looks of a job a minute, not 30. How long a program takes on the board: not measured | numbers on a page up to 10 s old; never a plan (2.4) |
| Parsed once | both | both | Not a profile matter. One look of address sharing is 24,658 allocations and 4.2 MB (RQ-M1); one parse of the board's 15 KB ruleset is 633 KB and 14 jobs do it (RQ-H3). With one answer per question it is parsed once | nothing |
| Workers and threads | 1 and 4 | 4 and 16 | **Little, today.** One worker already answers 12,382 small pages a second at 8 clients (RUN). 64 threads for slow work against 8 gave 0 to 20 % at 128 clients (web). The Status page stays near 190 a second whatever the clients, because it is answered one at a time: p50 5.97 ms alone, 647 ms at 128 (RUN-7). On a roomy machine speed comes from RUN-7's fix and from keeping more, not from threads; the profile raises them only so that a page waiting for a slow program does not hold the next | a 2 MiB stack reserved a thread, tens of KB of it used (study) |
| Connections | 64 | 512 | more phones and tabs at once without waiting | up to about 300 KB each at the largest page: about 20 MB against about 150 MB (study, est.), and only bounded once RUN-3 is fixed |
| Plans waiting | 8 | 64 | more tabs and agents with a plan open | 1 to 20 KB each after S-1, so about 1.3 MB for 64; before S-1 a block-list plan is up to 4 MB |
| wickd's own answer times | 1,000 a kind | 10,000 | a p99 over ten times as many answers | 120 KB against 1.2 MB (web) |
| Monitor history | 1 h and 24 h in memory | the same, and 30 days on disk | "how was it last week" | about 16.6 MB of disk for 16 checks (study) |
| Results list | 60 | 1,000 | a longer list on a check's page | inside `history_memory_most_kib` |
| Journal | 5 MiB | 144 MiB | about 20 days of a busy household against about 1.5 years (study: 260 KB a day) | disk, and wear on flash |
| Block lists | 85,000 names | 1,000,000 | more names turned away | a 4.0 MB file against 47 MB; dnsmasq about 10 MB against 100 to 150 MB (study, est., not measured); nothing in wickd after S-1 |
| A login or an agent call | 7 MiB, 5 passes | 19 MiB, 2 passes | nothing for the owner: the same strength by OWASP's list (study). Small saves 12 MiB every time | time on a router's processor: not measured |
| Live speed readings | 60 | 600 | 10 to 100 minutes on the graph, not 2 to 10 (study) | under 0.5 MB |
| Auto-check reports, backups, sessions | 5, 5, 4 | 50, 50, 64 | more to compare, more to go back to, more devices logged in | under 1 MB together (study) |

### 2.6 The password check, and the token on every call

`secrets::hash` and `secrets::verify` use `Argon2::default()`: 19 MiB, two passes, no name.
Three things follow, and P-31 proposes one shape for them:

- The cost becomes two named parameters, set by the profile and written into each hash (the
  format already carries them, so a check reads the cost from the hash it checks).
- A hash made at another cost still checks, and is replaced at the next correct login.
- An agent's token is checked with the same hash on every call. A token is 256 random bits, so
  whether it needs a password hash at all is a question for the security department; it is
  `known:` black-box (2) and is not decided here. Until it is, an agent that calls a small
  router holds it 19 MiB above its budget.

This is the one place where the two scenarios touch security, so it has its own story (MS-5)
and waits for the owner's Q3 and the security department's review.

### 2.7 The gate for both budgets

| Test | What it holds | Where |
|---|---|---|
| `every_roomy_cap_names_a_parameter_and_fits_its_range` | each row of `ROOMY` names a parameter that exists (wickd's by key in `config::PARAMETERS`, a job's in that job's `ABOUT.parameters`), its value is inside the range, and it differs from the default | unit |
| `no_cap_outside_the_table_differs` | every other parameter has the same value in use under both profiles | unit |
| `the_same_change_makes_the_same_plan_under_both_profiles` | for each of the 29 jobs on the recorded board, the change its own tests already make gives equal steps, files and impact (P-26) | router tests |
| `a_plan_is_made_from_a_fresh_look` | with answers reused for 60 s: change the board, propose, and the plan shows the new board; the same for a timetable's target jobs | server tests |
| `lowering_a_cap_removes_nothing` | ten backups and `most_backups` 5: none is removed, a new one is refused naming the cap | job test |
| `the_ledger_fits_the_budget` (P-28) | for each profile: every memory table's bytes at its cap, plus one password check, plus `most_connections` times the largest page, is under `wickd_memory_worst_mb`; with nothing kept, under `wickd_memory_most_mb` | server test, after ST-4 |
| `memory_stays_under_the_budget`, once a profile | wickd on the simulated machine: every page in every layout, then one login; RSS under the idle budget before the login and under the worst budget after | `web_tests.rs`, on Linux only: a Mac's allocator is not the board's (study) |
| `a_crowd_stays_under_the_worst_budget` | `most_connections` clients, a tenth of them never reading: RSS under the worst budget and a normal client's p99 under a named bound | `load.rs`, after RUN-3 |
| On the board | `wickd check` exits 1 when `VmRSS` is over `wickd_memory_most_mb` (it reads it already, `auto_check.rs:82`), once for each profile | the flash-ready list; the commands at the end of [RUN](../board/issues/RUN.md) |

**The ledger, by hand, as a first check** (est.; the test replaces this with the code's own
numbers):

| What | Small, at the caps | Roomy, at the caps |
|---|---|---|
| After start | 8 MB | 8 MB |
| Settings with every list full | 0.5 MB | 0.5 MB |
| Answers kept | 2 MB | 16 MB |
| Plans waiting (after S-1) | 0.2 MB | 1.3 MB |
| The undo record | 4 MB | 4 MB |
| The monitor's histories | 2 MB | 8 MB |
| Answer times, readings, reports, guesses | 0.5 MB | 2 MB |
| Connections at the largest page | 19 MB | 154 MB |
| One password check | 7 MB | 19 MB |
| **Sum** | **about 43 MB** (budget 48) | **about 213 MB** (budget 320) |

Without the fixes the small column does not hold: a block-list plan alone is 4 MB a plan and a
password check is 19 MB.

### 2.8 The study's nine choices: which a builder needs first

| Choice | Decides | Needed before a builder starts? | Until answered |
|---|---|---|---|
| Q1 one switch or many | whether `profile` exists, and who writes its first value | **Yes, for MS-1.** MS-2, MS-3 and the ledger are the same under every answer and can start now | no profile; today's caps |
| Q2 the budgets | four numbers | No: named defaults (20 and 48, 64 and 320). They are the owner's to curate, and each is one row | the study's A |
| Q3 the password check | whether its cost may differ by profile, and the numbers | **Yes, for MS-5**: it changes what is stored for the login and every token. Blocks nothing else | 19 MiB in both |
| Q4 the journal | numbers | No. It waits for RUN-1, not for the owner | 1 MiB × 4 in both |
| Q5 monitor history | **where** long history lives: memory, or a file written once an hour | **Yes, for MS-6**: two designs, not two numbers. A file is a writer, wear and one more table | 24 h in memory in both |
| Q6 block lists | numbers | No. It waits for S-1 | 85,000 in both |
| Q7 backups | the number; and whether a full list removes its oldest instead of refusing | The number: no. The removing: **yes**, it is wick deleting the owner's data by a rule | a full list refuses, as today |
| Q8 plans and looks | numbers | No. It waits for RQ-H4 and ARCH-17 | today's |
| Q9 connections | numbers | No. It waits for RUN-3 | today's |

### 2.9 Build order

| Story | What | Files | Size | After | What proves it |
|---|---|---|---|---|---|
| MS-1 | The switch: `profile` in `wickd.json`, the `ROOMY` table (wickd's own caps first), `Tuning` with the profile's values under the owner's, the field's "where it came from", the start's journal line | `core/src/parameter.rs`, `packages/router/src/profile.rs` (new), `server/src/config.rs`, `server/src/main.rs` (one line, the steady lane's) | M | Q1 | the first two tests of 2.7; an unknown profile word does not start |
| MS-2 | The concept draws, takes and checks a job's parameters (P-30, ARCH-16), so a job's caps take the profile in one place | `core/src/job.rs`, `packages/router/src/concept.rs`, `registry.rs`; three lines out of 25 jobs' `mod.rs` | M | the window in which ARCH-1 and ARCH-4 sweep the jobs | every job's parameter tests pass unchanged; `tuning.fields(` and `tuning.apply(` are gone from the jobs |
| MS-3 | The two constants the profile sets become parameters; every other bound on kept state is named as its table's cap (ARCH-19, P-27) | `server/src/graphs.rs`, `auto_check.rs`, `config.rs` | S | MS-1 | the state view shows no table without a cap |
| MS-4 | The rows, switched on one by one as each ticket is Done: plans (RQ-H4), connections (RUN-3), journal (RUN-1), names (S-1), answers (ARCH-17), then the six changed small defaults | one line each in `ROOMY`, or a parameter's default | S each | each row's own ticket; Q2, Q4, Q6 to Q9 for the numbers | `the_same_change_makes_the_same_plan_under_both_profiles`, `lowering_a_cap_removes_nothing` |
| MS-5 | The password check's cost as two parameters; a hash replaced at the next correct login (P-31) | `server/src/secrets.rs`, `guard.rs`, `account.rs` | M | Q3; the security department | a hash made at each cost checks at the other; a login at the small cost holds 7 MiB, measured |
| MS-6 | Long history, as the owner chooses in Q5 | `jobs/health_checks/`, `programs/wickd.rs` | M | Q5; ARCH-2 | the file never passes its cap; a day is written once an hour, not once a reading |
| MS-7 | The gate: the ledger, the two memory runs, the crowd | `server/src/web_tests.rs`, `load.rs`, `server/src/state.rs`, `scripts/check.sh` | M | ST-4, RUN-3 | the tests of 2.7 |
| MS-8 | The installer writes the first profile and says why; the System page shows the machine's memory beside the profile | the install lane's file; `server/src/pages.rs` (wickd's own card) | S | F-55, MS-1 | on the recorded board (`MemTotal` about 15 GB) it writes `roomy`; with 256 MB recorded, `small` |

### 2.10 Not built, and why

- **No cap that changes a plan.** If a roomy machine should do something a small one does not
  (a second resolver, a cache), that is a setting on a job's page, chosen by the owner.
- **No picking from the machine at run time**, and no "auto" word for the profile.
- **No swap, no memory limit set by wickd on itself.** A limit that kills wickd is not a
  budget; the budget is held by caps and shown by the ledger.
- **No second allocator.** The numbers must be measured on the board's own (musl) first; that
  is O31 and it is the lead's board run.

---

## 3. The code rule, and "no spaghetti" as a number (F-85)

The owner: "no spaghetti code and it follows code principles of instructions to relate the
concept with the lifecycle."

### 3.1 The rule

**In one sentence.** A job's code is laid out in the order of the lifecycle (declare, look,
choose, check, plan, show), one function does one step, and each layer calls only the layer
below it; only the machine touches the computer and only the applier runs a plan.

It starts from what is there: [`docs/lifecycle.md`](../lifecycle.md) and `server/src/places.rs`
(the list `PLACES` and its two tests), [`docs/writing-a-job.md`](../writing-a-job.md), and A23,
A33 and A139. Most of it is what the jobs already do; the rule writes it down so that a test
can hold it. Ten rules, each with how a builder follows it, what checks it and what the code
does today.

| Rule | A builder follows it by | Checked by | Today |
|---|---|---|---|
| **R1. Layers.** Each layer names only the layers below it (3.2) | importing nothing from above; asking for what is needed as an argument | a test that reads every file's `use` lines and `crate::` paths against the list in 3.2 (A139's test is its first third) | core 0 crossings; jobs 0 to another job; 29 lines elsewhere (3.4) |
| **R2. One function, one step.** A function in a job's folder holds the words of one step: look (`Look::`, `answers.`), choose (`Field::new`, `changes.`), check (`Problem::`), plan (`Command::`, `Step::new`, `Plan::`), show (`Node::`) | splitting a function where its step changes | the same word lists, counted per function | 1 of 1,795 (`account_page`: it builds fields and draws them) |
| **R3. A job's file is in the lifecycle's order.** `ABOUT`, then `Settings`, then `Seen`, then `impl Job` in the trait's order (`about`, `page`, `fields`, `take`, `check`, `check_file`, `metrics`), then its helpers, then `concept()` last, then the tests | writing a new job from the newest one | the order of those items in each `mod.rs` | 29 of 29 |
| **R4. A way's file is in the trait's order.** `about`, `looks`, `see`, `tuning`, `in_use`, `runs_here`, `adopt`, `fields`, `take`, `make`, `check`, `plan`, `stop`, `start` | the same | the order of the methods in each `impl Way` | 30 of 41; 11 depart, mostly `stop` and `start` not at the end |
| **R5. A name says its step.** The function that does a step for a job is named for it: `looks`, `see`, `fields`, `take`, `check`, `plan`, `page`. A helper starts with its step's word (`see_…`, `check_…`, `plan_…`) or ends in what it draws (`…_card`). A function that builds a command is named for the command, never for a step | naming by step first | the names a trait method hands to; no function named `check` or `plan` in `programs/` | `Job::page` hands to `page` 17 times and `draw_page` 12 times; `Job::check` is done in place 13 times, hands to `check` 7 times, `check_settings` 7, `check_ssh` 1, `check_requests` 1; two command builders are named `check` (`jobs/address_pool/dnsmasq.rs:187`, `programs/rsyslog.rs:69`) |
| **R6. A step is given what it needs.** Settings, what was seen, the changes typed: all arguments. No clock, no file, no environment, no global | asking the machine in the look for anything the step needs to know (the time, random bytes) | no `std::fs`, `std::time`, `std::env`, `std::net`, `std::process` in core or a job | core 0; jobs: 0 files, 1 clock (`jobs/health_checks/mod.rs:1099`) |
| **R7. One list ties a concept to the lifecycle.** `PLACES` names, for each stage, the function and file; each job and way appears through its trait functions. Each state table names its steps the same way (1.4) | adding a row when a stage gains a place | `every_function_named_is_in_its_file`, `the_lifecycle_doc_matches_the_code`, and for state `the_state_doc_matches_the_code` | the two lifecycle tests pass; the state one is ST-9 |
| **R8. Sizes.** A function is at most 100 lines; a file at most 1,500 lines outside its tests; nesting at most 6 levels | splitting by step, then by section of the page or form | counted per function and file | 11 functions, 4 files and 9 functions over (3.4) |
| **R9. No circles.** Modules of one crate do not use each other in a circle (a job's folder counts as one module) | putting what two modules share below both | the `use` graph of each crate | core 6 of 14 modules in a circle, router 3 of 50, server 26 of 35 |
| **R10. Nothing written twice.** A block of 8 lines or more appears once | moving the block to the layer below both | lines compared after spaces are removed | 478 lines in 69 runs outside tests (0.6 %), the longest 17 |

### 3.2 What may call what

From the bottom. "Today" counts lines outside tests at `c16fc7f`.

| Layer | Where | May name | Never | Today |
|---|---|---|---|---|
| 1. The words | `core/` | nothing above it | a file, a clock, the network, a program | 0 lines |
| 2. Programs | `packages/router/src/programs/`: one file a program: what may be asked of it, how its answer is read, how its commands are built | core | a job; a shared module; input or output | names no job; 3 lines of input and output in `programs/wickd.rs` (A91 allows them); 1 line names a shared module (`programs/ss.rs:34`) |
| 3. Shared facts | `net`, `address_plan`, `firewall`, `board/`, and `networks` after ARCH-1 | core, programs | a job | 6 lines name a job (`monitoring.rs:41` to `:46`, `simulated.rs:73`) |
| 4. A job and its ways | `packages/router/src/jobs/<job>/` | core, programs, shared facts, its own folder | another job (A139); the machine, the applier, the journal; the registry; a clock | another job 0; 1 line names the applier (a constant, `backup/mod.rs:140`); 6 lines in 3 jobs name the registry (pinned, O26); 1 clock |
| 5. The concept and the registry | `concept.rs`, `registry.rs` | layers 1 to 4 | the machine: a look is handed in | holds |
| 6. The machine, the applier, the journal | `machine.rs`, `linux.rs`, `simulated.rs`, `applier.rs`, `journal.rs` | core, programs | a job | the test adapter names one (`simulated.rs:73`, counted above) |
| 7. The server | `server/` | everything below | a job's own module, except through the registry and the concept; running a command, except through the lifecycle; a circle among its own modules | 11 lines in 9 files name 7 jobs' modules; 5 places run a command themselves (`boot.rs:225`, `health.rs:103`, `listen.rs:79`, `new_end.rs:148`, `schedule.rs:321`); 26 of 35 modules in one circle |

Between a job, the programs and the machine there are three sentences: **a job asks and
reads, a program's file says how, the machine does it.** A job builds a `Look` or a `Command`
by calling its program's file; the concept hands the looks to the machine and the answers
back; only the applier hands a plan's commands to the machine.

### 3.3 Each job, step by step, from the code

Made by the measuring script from the 29 jobs' own files at `c16fc7f`. The header names the
function that does each step; a cell gives its length in lines, one number per way in the
order the ways are named. Where a trait's function only hands on, the helper's name is given.
Story CR-2 turns this into a table that a test keeps true.

| Job | Look (each way: `looks`, `see`) | Choose (`fields`, `take`) | Check (`Job::check`; each way's) | Plan (each way's) | Show (`Job::page`) | Where it departs |
|---|---|---|---|---|---|---|
| access-rules | nftables: 18, 76 | 26, 15 | in place, 42; 16 | 22 | `page` | nothing |
| address-pool | dnsmasq: 22, 54; nm_shared: 20, 64 | 54, 28 | `check_settings`; 12, 18 | 31, 40 | `draw_page` | `dnsmasq.rs`: `stop`, `start`, `adopt` out of the trait's order; `nm_shared.rs`: `stop`, `start` out of order; the page is `draw_page`; the check is `check_settings` |
| address-sharing | nm_shared: 3, 11; wick_table: 5, 9 | 47, 26 | in place, 16; 29, 15 | 5, 39 | `page` | `nm_shared.rs`: `stop`, `start` out of order; `wick_table.rs`: `stop` out of order |
| admin-access | wickd: 19, 37 | 40, 24 | `check_ssh`; 5 | 3 | `draw_page` | `wickd.rs`: `in_use`, `adopt` out of order; the page is `draw_page`; the check is `check_ssh`; `account_page` 159 lines and two steps (`mod.rs:591`) |
| backup | gpg: 3, 6; plain: 3, 7 | 40, 26 | `check_settings`; 18, 10 | 19, 16 | `draw_page` | the page is `draw_page`; the check is `check_settings`; `kept_card` nested 7 deep (`mod.rs:1063`); `mod.rs` 1,257 lines; reads the registry (`mod.rs:722`, O26) |
| blocklist | dnsmasq_hosts: 14, 91 | 100, 42 | in place, 5; 34 | 64 | `draw_page` | the page is `draw_page` |
| board | kernel: 5, 3 | 3, 4 | in place, 5; 5 | 4 | `page` | `temperatures_card` nested 7 deep (`mod.rs:450`) |
| devices | neighbours: 8, 57 | 12, 10 | in place, 13; 5 | 16 | `page` | nothing |
| diagnostics | tools: 5, 11 | 22, 16 | in place, 6; 4 | 4 | `draw_page` | the page is `draw_page` |
| door-forwarding | nftables: 8, 65 | 43, 26 | `check`; 3 | 25 | `page` | nothing |
| gatekeeper | nftables: 16, 82 | 205, 76 | in place, 7; 7 | 27 | `page` | `fields` 205 lines (`mod.rs:622`); `log_card` nested 7 deep (`mod.rs:1310`); `forward` 121 lines (`nftables.rs:1172`); `check_lists` 110 lines (`rules.rs:579`); `mod.rs` 1,717 lines; `nftables.rs` 1,315 lines |
| guest-network | nftables: 6, 48 | 28, 19 | in place, 39; 3 | 16 | `page` | nothing |
| health-checks | native: 3, 27 | 14, 14 | `check_settings`; 4 | 11 | `draw_page` | the page is `draw_page`; the check is `check_settings`; `mod.rs` 1,257 lines; reads a clock (`mod.rs:1099`) |
| home-network | nm_bridge: 21, 54; routed: 5, 8 | 42, 24 | `check`; 3, 7 | 5, 8 | `page` | `mod.rs` 1,012 lines |
| hosting | nm_dnsmasq_curl: 10, 34 | 47, 29 | `check_settings`; 6 | 49 | `draw_page` | the page is `draw_page`; the check is `check_settings`; `draw_page` 112 lines (`mod.rs:413`) |
| ipv6 | nm_dnsmasq: 17, 58 | 44, 25 | `check`; 21 | 84 | `page` | nothing |
| load-balancing | route_metric: 17, 111 | 41, 26 | `check`; 31 | 36 | `page` | `page` 105 lines (`mod.rs:492`); `see` 111 lines (`route_metric.rs:192`) |
| name-lookup | resolved_dot: 5, 22; upstream: 3, 5 | 82, 36 | `check_settings`; 23, 16 | 18, 3 | `draw_page` | the page is `draw_page`; the check is `check_settings`; `draw_page` 109 lines (`mod.rs:658`) |
| road-map | iproute2: 3, 21 | 25, 13 | `check`; 4 | 23 | `page` | nothing |
| road-rules | iproute2_rules: 7, 65 | 14, 10 | `check`; 20 | 14 | `page` | nothing |
| schedules | systemd_timers: 10, 23; wickd_clock: 3, 5 | 17, 14 | in place, 4; 5, 5 | 66, 10 | `draw_page` | the page is `draw_page`; reads the registry (`mod.rs:504`, O26) |
| software | apt: 15, 42 | 39, 17 | `check_requests`; 20 | 26 | `draw_page` | the page is `draw_page`; the check is `check_requests`; reads the registry (`mod.rs:500`, O26) |
| system | systemd: 14, 62 | 55, 39 | `check_settings`; 23 | 44 | `draw_page` | the page is `draw_page`; the check is `check_settings` |
| time-server | chrony: 3, 30 | 20, 11 | in place, 17; 4 | 19 | `page` | `see` nested 7 deep (`chrony.rs:81`) |
| traffic-shaping | cake: 5, 6; htb_fq_codel: 5, 6 | 55, 23 | `check_settings`; 5, 11 | 5, 5 | `draw_page` | the page is `draw_page`; the check is `check_settings` |
| tunnel | tailscale: 3, 65; wireguard_nm: 14, 53 | 13, 7 | in place, 6; 31, 32 | 20, 56 | `page` | `tailscale.rs`: `stop`, `adopt` out of order; `read_file` nested 8 deep (`wireguard_nm.rs:460`); `wireguard_nm.rs` 1,072 lines |
| uplink | cable: 19, 55; pppoe: 16, 47; wifi_client: 15, 37 | 57, 42 | `check`; 58, 54, 46 | 80, 38, 27 | `page` | `cable.rs`: `tuning` out of order; `pppoe.rs`: `tuning`, `stop` out of order; `wifi_client.rs`: `stop` out of order |
| usage | link_counters: 5, 5; nft_counters: 6, 16 | 42, 20 | in place, 15; 9, 3 | 5, 16 | `page` | `nft_counters.rs`: `stop`, `start` out of order |
| wireless-network | hostapd: 13, 61; nm_hotspot: 8, 21 | 3, 3 (both hand to helpers) | in place, 11; 47, 28 | 53, 48 | `page` | `hostapd.rs`: `tuning` out of order; `fields` 136 lines (`mod.rs:557`); `hostapd.rs` 1,117 lines; `mod.rs` 1,728 lines |

Seven jobs depart nowhere (access-rules, devices, door-forwarding, guest-network, ipv6,
road-map, road-rules). Every job has every step in a function of its own, in the same order.
The departures are of three kinds: a name (12 pages are `draw_page`, 9 checks have a name of
their own), an order (11 ways), and a size (9 long functions, 5 deep ones, 2 files over 1,500
lines).

### 3.4 Spaghetti, in nine numbers

Measured at `c16fc7f` with a std-only script (section 9). Tests are left out unless said.

| # | Number | Today | A limit the gate could hold | Worst |
|---|---|---|---|---|
| 1 | The longest function, in lines | 205. The middle function is 7 lines and 1 in 20 is over 44; 215 are over 40, 30 over 80, **11 over 100**, 2 over 150 | 100 | `fields` 205 (`jobs/gatekeeper/mod.rs:622`); `account_page` 159 (`jobs/admin_access/mod.rs:591`); `fields` 136 (`jobs/wireless_network/mod.rs:557`); `field` 128 (`server/src/html.rs:440`); `forward` 121 (`jobs/gatekeeper/nftables.rs:1172`); `serve_forever` 120 (`server/src/main.rs:611`); `draw_page` 112 (`jobs/hosting/mod.rs:413`); `see` 111 (`jobs/load_balancing/route_metric.rs:192`); `check_lists` 110 (`jobs/gatekeeper/rules.rs:579`); `draw_page` 109 (`jobs/name_lookup/mod.rs:658`); `page` 105 (`jobs/load_balancing/mod.rs:492`) |
| 2 | The largest file, in lines outside its tests | 1,728. 44 files are over 600, 15 over 1,000, **4 over 1,500** | 1,500; then 1,200 when the four are split | `jobs/wireless_network/mod.rs` 1,728; `jobs/gatekeeper/mod.rs` 1,717; `server/src/pages.rs` 1,581; `server/src/html.rs` 1,558 |
| 3 | The deepest nesting, in levels | 8. 147 functions go deeper than 4, 34 deeper than 5, **9 deeper than 6** | 6 | `with_pictures` 8 (`server/src/monitor.rs:206`); `read_file` 8 (`jobs/tunnel/wireguard_nm.rs:460`); at 7: `gate` (`server/src/guard.rs:963`), `log_card` (`jobs/gatekeeper/mod.rs:1310`), `tick` (`server/src/schedule.rs:289`), `temperatures_card` (`jobs/board/mod.rs:450`), `kept_card` (`jobs/backup/mod.rs:1063`), `see` (`jobs/time_server/chrony.rs:81`), `sections` (`core/src/node.rs:298`) |
| 4 | Modules that use each other in a circle | core 6 of 14 (13 uses); router 3 of 50 (4 uses); **server 26 of 35** (114 uses), through `main.rs`, where `Wick` lives: 15 modules use the root and the root uses 22. With `main.rs` left out, two circles remain, of 10 and of 7 | router 0. Server: none through `main.rs`, then 0. Core: the six named, none added | the server's (ARCH-13); in the router one line makes it (`programs/ss.rs:34` names `firewall` for `SSH_PORT`) |
| 5 | Functions that do two steps | **1** of 1,795 in the jobs. Five more are flagged through the names of the functions they call. Read by hand, none does two steps' work: three come from the two command builders named `check`, two are pages that call a helper holding another step's words (`ipv6`, `wireless-network`) | 0 | `account_page`: choose and show |
| 6 | Lines in a block written twice (8 lines or more) | **478** in 69 runs, 0.6 % of the code; the longest run is 17. In tests: 501 in 44 runs. With blocks of 6 lines: 996 and 1,082 | 500 lines and no run over 20; in tests under 200 once ARCH-4 lands | `jobs/traffic_shaping/htb_fq_codel.rs:57-75` and `cake.rs:121-139` (17); `jobs/name_lookup/upstream.rs:73-90` and `resolved_dot.rs:115-132` (16), and `:105-116` with `:146-157` (10); `jobs/home_network/routed.rs:68-82` and `nm_bridge.rs:85-99` (15); `jobs/uplink/mod.rs:366-385` and `jobs/load_balancing/mod.rs:367-386` (12) |
| 7 | Ways out of the trait's order | **11** of 41 | 0 | `address_pool/dnsmasq.rs` (three functions) |
| 8 | Lines that cross a layer (3.2) | core 0; jobs 0 to another job, 0 files, 1 clock, 7 pinned (the registry and one constant); programs 3 and 1; shared modules 6; the server 11 for 7 jobs | each number may only fall; core and "another job" stay 0 | `monitoring.rs` (5 lines; ARCH-2) |
| 9 | The lifecycle driven from outside it | **5** places in the server run a command themselves; **6** functions call two or more of look, propose, apply, keep, undo; `lifecycle.rs` has 49 public functions | 0 places outside the applier and one named list; the six named, none added | `schedule::run` does look, propose, apply and keep in one function (`server/src/schedule.rs:340`); `boot::put_back` does three (`boot.rs:352`) |

Also counted, and known: 876 lines are over 140 characters outside tests, the longest 1,853
(`server/src/dropin.rs:199`): `known: RS-06`.

What the numbers say, plainly: there is almost no spaghetti in the sense of tangled flow. No
function does two steps but one, no job reaches into another, almost nothing is written
twice, and the deepest nesting is 8 in two places. What there is: one big knot in the server
(number 4), a lifecycle that six functions drive from outside (number 9), and a short list of
functions and files that grew past a size where one reading holds them (numbers 1 to 3).

### 3.5 How the gate holds it (P-29)

One test, std only, that reads the source the way `places.rs`'s tests and A139's test do. No
new tool, nothing to install; it runs with `cargo test`.

- **`LIMITS`**: the nine numbers above as named constants, each with the rule's sentence.
- **`KNOWN`**: one list of exceptions. A row is a rule, a file, a function or module, today's
  number and a ticket. It starts as the "Worst" column above: 11 functions, 4 files, 9
  nestings, 3 circles, 1 two-step function, 11 ways, the 29 crossing lines, 5 command places
  and 6 drivers.
- **Three ways to fail**: something new is over a limit; a known row's number grew; a known
  row is no longer over its limit and is still listed. The third makes the list shrink: a fix
  must delete its row.
- **It says what to do**: the file and line, the rule in one sentence, and "split it by step"
  or "move what both use below both".

The limits are a proposal. They were chosen so that the list of exceptions is short enough to
read (about 80 rows) and every row has a ticket. The measuring script in the scratch folder is
the test's first draft and its cross-check for the first list.

### 3.6 The score, and the shortest list to 9.5

**Code structure: 7.0 of 10.** By the board's scale an 8 needs no High, and two are open that
are about structure: RQ-H3 (the parsed firewall ruleset copied by many jobs) and RQ-H4 (what
the machine said and the plans, kept and copied without a bound). Both are the same question,
where a shared fact is kept (1.3). With them stand eight Mediums: ARCH-1 to ARCH-6, ARCH-13
and ARCH-17.

| Part | Lines outside tests | Score | Why |
|---|---|---|---|
| The jobs and their ways | 44,639 | 9.0 | 29 of 29 in the lifecycle's order; no job names a job; no input or output; one function with two steps. Left: sizes (9 of the 11 long functions, 2 of the 4 big files), names, 11 ways out of order. All Low |
| The words (`core/`) | 4,465 | 8.5 | no input or output, no clock; one circle of six modules of types; the view tree carries words where the renderer needs types (ARCH-8) |
| The programs' files | 7,171 | 8.5 | name no job; one file holds an idea that is not a program's (the inside networks, ARCH-1) |
| Shared modules, the machine, the board in a test | 9,077 | 7.0 | two name a job (ARCH-2, ARCH-4); a change in flight is kept in step by hand (ARCH-3) |
| The server | 14,655 | 6.0 | 26 of 35 modules in one circle; six functions drive the lifecycle from outside; answers and plans without a bound (RQ-H4) |

By lines the code averages above 8, because the jobs are 56 % of it and follow the rule. The
score is 7.0 because the scale counts the worst that is open.

**The shortest list to 9.5** (twelve tickets):

1. **RQ-H4 and RQ-H3, in the shape of ARCH-17**: one answer per question, counted, capped,
   parsed once. This closes both Highs. They are in Doing now, so ARCH-17 should reach those
   two lanes before they merge.
2. **ARCH-13, with ARCH-9**: `Wick` out of `main.rs` and about ten uses turned round, so the
   server has no circle.
3. **ARCH-3** (it closes RQ-M3): one module for a change in flight, and no command runs
   outside it.
4. **ARCH-1, ARCH-4, ARCH-2**, already first on the board.
5. **ARCH-5 and ARCH-6**.
6. **RQ-M5**: no flow decided by matching an English sentence.
7. **F-85's gate** (story CR-1), so that none of it grows back.

After these only Lows are left (ARCH-7, 8, 10, 11, 12, 14, 15, 16, 18, 19; RS-06, RS-09), none
a bug a user meets, which is what 9.5 means on the scale.

**What no ticket covers yet.**

- **Which locks may be held together.** `Wick` has eight, the guard eight more, and nothing
  but habit says in which order. RQ-H2 was one case of it. Not measured here.
- **The structure of the tests** beyond repeated blocks: 28,481 lines.
- **The scripts, and the page's own JavaScript and stylesheet**: not measured.
- **Any of this on the real board**: nothing in this record ran there.

### 3.7 Build order

| Story | What | Files | Size | After | What proves it |
|---|---|---|---|---|---|
| CR-1 | The structure test: the nine numbers, `LIMITS`, `KNOWN`, the three ways to fail, plain messages | one new test-only file in `server/src/`, one `mod` line | M | nothing: it adds a test and changes no code, so it can land while every lane runs | fed a 101-line function, it fails; with a row removed whose function is still long, it fails; with a row left whose function is now short, it fails |
| CR-2 | The rule in the docs a builder reads: the order and the names into `writing-a-job.md`, the layers into `lifecycle.md`, the job-by-step table of 3.3 made from the code | `docs/writing-a-job.md`, `docs/lifecycle.md`, `server/src/places.rs` | S | CR-1; the docs lane | the table in the doc is what the test prints (as `the_lifecycle_doc_matches_the_code`) |
| CR-3 | Order and names (ARCH-18): eleven ways into the trait's order; `draw_page` to `page`; the checks to `check`; the two command builders renamed | 11 way files, 12 `mod.rs`, `programs/rsyslog.rs` | S | the window in which ARCH-1 and ARCH-4 sweep the jobs; it is the standards pass's fifth group (RS-09) | rows 5 and 7 of `KNOWN` are empty; no test changes |
| CR-4 | The server's circle (ARCH-13) | `server/src/main.rs`, a new file for `Wick`, and the ten lines the ticket names | M | the steady lane's current work (`main.rs` is its file); ARCH-9 with it | the server row of number 4 is empty |
| CR-5 | The two small circles (ARCH-14) | `programs/ss.rs`, `firewall.rs`; `core/src/job.rs` and one new leaf file | S | nothing | the router and core rows of number 4 are empty |
| CR-6 | The sizes (ARCH-15), worked off `KNOWN` by whoever next touches each file: a long `fields` becomes one function a section of its form, a long `page` one function a card | the files of 3.4, numbers 1 to 3 | S each, 24 in all | CR-1 | each fix deletes its row |

---

## 4. The three together

The three designs meet in four places, so the order across lanes matters more than the order
inside any one.

- **One answer per question (ARCH-17)** serves all three: it is the `answers` table of the
  state view, the first cap of the small scenario, and the fix that closes the two Highs of
  the code structure score. RQ-H4 and RQ-H3 are in Doing; this shape should reach those two
  lanes before they merge.
- **The parts of wickd (ARCH-9, ARCH-13, ST-4, MS-7)** are one seam seen four times: a part
  with its own memory lists its state, its routes, its tick and its cards (ARCH-9); `Wick`
  leaves `main.rs` so the server has no circle (ARCH-13); each part counts its own tables
  (ST-4); the sum of those counts at the caps is the ledger (MS-7). One builder, in that order.
- **A job's parameters (ARCH-16, MS-2)**: the concept takes over what 25 jobs do by hand, and
  that is also where the profile reaches a job's caps.
- **The gate (CR-1)** adds a test and changes no code. It can land first, and from then on no
  lane makes any of the nine numbers worse.

| Lane | Stories, in order | Waits for |
|---|---|---|
| lifecycle (its second round) | ARCH-17 with RQ-H4; then ARCH-3, ARCH-12 | nothing |
| steady (its second round) | ARCH-13 with ARCH-9 (CR-4); then ST-4; then MS-7 | its own current work; RUN-3 |
| a new lane, "state" | ST-1; ST-2 and ST-3; ST-5; ST-6; then ST-7, ST-8, ST-9 side by side | ST-4 for ST-5 and ST-6; UX-3 for the page's tables |
| a new lane, "scenarios" | MS-3; MS-1; MS-4 row by row; MS-5; MS-6; MS-8 | Q1 for MS-1; Q3 for MS-5; Q5 for MS-6; F-55 for MS-8 |
| the jobs' sweep (with ARCH-1 and ARCH-4) | MS-2 (ARCH-16); CR-3 (ARCH-18) | the sweep's window |
| standards | CR-1 first; CR-2; CR-5; CR-6 as files are touched | nothing |

Files where lanes meet: `server/src/lifecycle.rs` (ARCH-17, ARCH-3, ARCH-12, and ST-4's one
added function), `server/src/main.rs` (ARCH-13, and one line each for MS-1 and CR-1),
`server/src/config.rs` (MS-1, MS-3), every job's `mod.rs` (MS-2, CR-3, in the sweep),
`server/src/mcp.rs` (ST-8) and `server/src/api.rs` (ST-7).

---

## 5. Proposed decisions

One sentence of rule, one of why. "Amends" names the decision it changes; "none" means it adds.

| # | Rule | Why | Amends |
|---|---|---|---|
| P-21 | State is declared as data, beside what owns it: every table wick keeps or reads has one declaration (a plain and an expert name, what a row is, its columns, its cap, the steps that read and write it), and the page, the API and the agent tool are drawn from the declarations and name no table. | A page that gathers state knows every part's inside and is wrong the day a part changes; a declaration moves with its owner and a test can ask for it. | none (the pattern of A151, A152, A154) |
| P-22 | The state doors never make the router work: the list asks the machine nothing, one machine table asks at most its one question as an active way that declares it, and no door reads again by itself. | A door that can be made to sweep the machine is a way to keep the router busy (SEC-8, BB-3), and the idle promise is a promise about every door. | A20, A150 (the same rule for one more door) |
| P-23 | How a value may be shown is a property of its column (open, personal or secret), said in the declaration with no default; one renderer applies it for the owner's page, the owner's API and an agent; a program's answer and a file's text are never shown as they are. | A kept answer holds what no page shows (random bytes read for a new key, whole files), and a rule written once cannot be forgotten by the next table. | A99, A107 (made a property of data) |
| P-24 | One answer per question: what the machine said is kept once for each question, with its age and the jobs that ask it, counted and held under a named cap, and parsed at most once. | Today it is kept once per job: 614 KB where 133 KB is different, and 174 program runs where 67 are; it is the root RQ-H3, RQ-H4 and RQ-M1 share. | A20 (looks reused); answers RQ-H4's "where" |
| P-25 | One program, two profiles: `profile` in `wickd.json`, `small` (the default) or `roomy`, sets the default of every cap from one table; any single cap can still be set by hand; wickd never chooses the profile from the machine while it runs. | Two scenarios need one switch a test can name; a profile read from the machine would change them all with no line in the journal. | A15, A20 (the budget becomes one of two) |
| P-26 | A cap never reaches a plan: caps bound what is kept or accepted; the same change on the same machine makes the same plan under both profiles or is refused naming the cap; a plan is always made from a fresh look; lowering a cap removes nothing. | Otherwise "roomy" would be a second router to test, and a setting about memory could change what the firewall does. | none |
| P-27 | Every bound on kept state has a name: a parameter when the owner or the profile may change it, else a named constant shown as its table's cap. No table is without one. | Eight bounds are constants today, two of them ones the profile must set, and the password check's cost has no name at all. | A15 (extends it to what is kept) |
| P-28 | The state tables are the memory ledger: each table in wickd's memory reports its bytes now and at its cap, and the gate holds the sum under the named budget of each profile. | A budget checked only by measuring is found broken after the fact; a ledger says before the build which cap would break it. | A20, A153 (the memory side) |
| P-29 | The code rule is held by one test whose limits only move down: ten rules, nine numbers, one list of known exceptions each with a ticket; a new offender fails, a known one that grows fails, and one that is fixed must leave the list. | The owner's "no spaghetti" is a judgement until it is a number; a list that can only shrink turns the bar into a direction. | A139 (its test is the first third of R1) |
| P-30 | The concept draws, takes and checks a job's parameters, as it already does a way's. | 25 jobs write the same three lines today, and the profile needs one place to reach a job's caps. | A15, A30 (the same for a job as for a way) |
| P-31 | The password check's cost is two named parameters, set by the profile and written into each hash; a hash made at one cost is checked at any, and replaced at the next correct login. | One check holds 19 MiB today, on every login and every agent call, which is as much as the small router's whole budget. | A27 (the hash stays Argon2id; its cost gets a name) |

## 6. Proposed GLOSSARY rows

The table in 1.1 gives the rows for the state view's own words. The rest, in the glossary's
three columns:

| Plain word | Expert term | Meaning |
|---|---|---|
| **the state** | runtime state, persistent state, kernel and daemon state | Everything wick keeps or reads to do its work: what wickd holds in memory, what it keeps on disk, and what the machine holds that wick reads or changes. |
| **table** | a collection; a kernel table; a file of records | One kind of thing wick keeps many of, declared once: its names, what a row is, its columns, its cap, and the steps that read and write it. |
| **state view** | introspection endpoint | The page `/state`, `GET /api/state` and the agent tool `state`. They read and never change. |
| **cap** | limit, bound, quota | The named number that bounds a table: a parameter, or a named constant. |
| **open, personal, secret** | data classification | How a column may be shown: to anyone who may read the state; to the owner only, because it says something about a person or a device; to nobody. |
| **profile** | sizing preset | One word in `wickd.json` that sets the default of every cap: `small` or `roomy`. |
| **small**, **roomy** | - | The two profiles: a router with little memory (20 MB idle); a machine with about 1 GB, where speed counts. |
| **the ledger** | worst-case memory accounting | The sum of every memory table's size at its cap, held under the budget by the gate. |
| **the code rule** | layering and cohesion rules | A job's code in the lifecycle's order, one function a step, each layer calling only the layer below. |
| **known exception** | baseline, ratchet | A place over one of the rule's limits today, listed with its number and its ticket. The list may only shrink. |

One existing row would change: "parameter" gains "its default is its small value; the profile
may give a roomy one".

## 7. What only the owner can decide

1. **The profile itself** (the study's Q1): one switch, as proposed, and whether the installer
   writes the first value from the memory it finds or always writes `small`.
2. **The budgets** (Q2): 20 MB idle and 48 MB at worst for small; 64 and 320 for roomy. They are
   named defaults until the owner curates them.
3. **What one password check may cost on a small router** (Q3): 7 MiB with five passes, or
   today's 19 MiB. With the security department: whether an agent's token needs that check on
   every call.
4. **Where a month of monitor history lives** (Q5): a file written once an hour, or memory.
5. **Whether a full list of backups removes its oldest** (the second half of Q7), which is
   wick deleting something by a rule.
6. **What an agent may see of the state.** Proposed: everything open, counts only for personal
   tables and for who is at the door, nothing secret. An agent can already read what the
   Devices page shows through `look`; the owner may want the state tool to match that, or
   `look` to be narrowed to match this.
7. **Whether the owner's own page shows personal rows at once**, or behind one more click.
8. **The rule's limits**: 100 lines a function, 1,500 lines a file, 6 levels. They are numbers
   of taste, chosen so the list of exceptions is short; the owner asked for the rule, so the
   numbers are the owner's to move.
9. Still open from the first record: OW-10 (what "relay" means) and OW-15 to OW-21.

## 8. For the lead

- **Tickets.** ARCH-13 to ARCH-19 are appended to the issue file, two Medium and five Low.
  `scripts/board-count.py` will report them until the board has their rows.
- **F-83** is ST-1 to ST-9. **F-84** is MS-1 to MS-8. **F-85** is CR-1 to CR-6. None waits for
  this record any more; what each waits for is in its build table.
- **ARCH-17 is for two lanes that are working now** (lifecycle with RQ-H4, firewall with RQ-H3
  and RQ-M1).
- **Two things seen on the way, outside this record's area.** (1) A timetable's target jobs
  are planned against a look that may be `look_cache_seconds` old (`lifecycle.rs:670`), while
  the plan's own job always gets a fresh one (`:656`). Harmless at 2 s; the test in 2.7 closes
  it before anyone raises the number. (2) The comment at `mcp.rs:259` says "All six tools";
  there are seven (DOC-4 has the documents).
- **A correction to the first record**: 4.3's "about 460 programs" is 174 programs and 210
  file reads (section 1.2).

## 9. How it was measured, and what was read

**The measuring script** (Python 3, standard library only, run with `python3 -I`; in the
architect's scratch folder, `board/arch/measure.py`, with its output for `c16fc7f` beside it).
It blanks comments and strings, finds each function by matching braces, marks everything
behind `#[cfg(test)]` as a test, and then counts: lines by file and function; nesting as
rustfmt indents it; each crate's `use` graph and the groups that go round (Tarjan's method),
with a job's folder as one module; the words of each step in each function of a job; blocks
that are the same after spaces are removed; the order of the methods in every `impl Job` and
`impl Way` against core's traits; and which layer names which. It also prints the table of
3.3. Its limits: it matches braces and words and is not a parser, so a macro's body or a
re-export through `pub use` can hide a use; "two steps" is a word list; "written twice"
compares text, not meaning.

**The look harness** (a small Rust program in the same folder, with path dependencies on
`core` and `packages/router`, built offline into the scratch folder's own target directory).
It asks every job's active way to look at the simulated machine's showcase board once and
prints each question, its answer's size and the jobs that ask it. The numbers of 1.2 and 1.3
are its output.

**Read.** BOARD-RULES and the board after round 4 ([README](../board/README.md)); the issue
files NET, SEC, BB, RUN, DOC, UI, UX; [the space study](../research/space.md);
`swarm-web.md`; `docs/lifecycle.md`, `docs/writing-a-job.md`, `docs/standard.md` section 5;
`docs/architecture.md` A1 to A160 and the Open table. In the code: `server/src/main.rs`
(`Wick`), `lifecycle.rs` (`Lifecycle`, `Cached`, `Planned`, `InFlight`, `Rules`, `look`,
`propose`), `guard.rs` (`Guard`, `Token`, `check_token`), `steady.rs`, `config.rs` (every
parameter), `places.rs`, `mcp.rs` (the tools, `look`), `secrets.rs`, `graphs.rs`,
`auto_check.rs`, `schedule.rs`, `pages.rs` (`WrongPasswords`, `ChainChecked`);
`packages/router/src/concept.rs` (`Holding`), `journal.rs`, `applier.rs`, `programs/ip.rs`
and `conntrack.rs`, `jobs/health_checks/` (`Monitor`, `drops.rs`); `core/src/job.rs`,
`reach.rs`, `parameter.rs`, `history.rs`.

## 10. Gates, and what was not done

- **Nothing in the repo was built, run or changed** but the two documents. The harness was
  built in the scratch folder. No server was started. The board was never touched.
- **No local path** is in either file (the gate's step 0b).
- **Not compiled:** the sketch of `Table` in 1.4. Its names are the builder's to change; the
  three rules under it are the design.
- **Not tried as a test:** the limits of 3.4. The script found today's numbers; whether a
  Rust test reads them the same way is CR-1's first check, and the script's output is there
  to compare.
- **Estimates:** every size marked (est.), and the ledger of 2.7. No memory number here is
  from the board's own allocator (O31).
- **Not measured:** how long a program takes on the board, so what reusing an answer for 10 s
  saves in time; how long a password check takes on a router's processor; dnsmasq's memory
  for a million names.
- **Not judged:** which locks may be held together (3.6).
- **The numbers of the profile are proposals.** The mechanism does not depend on them.
