# Batch 5: the services builder's record

Builder: services (router services, monitoring and QoS). Worktree `wick-router-p6`, branch
`dev/parity-6`, from `a647d4d`. Rules: the batch 5 brief. Nothing was run on the board; every
plan was judged as a plan, through the simulated machine and the tests. The server ran only with
`--machine simulated` on 127.0.0.1:8256, settings under the session's scratchpad, stopped by PID.

## 1. Checklist rows

Marks as the networking judge counts them (`docs/judging/round2-networking.md`, Part B.2).
"After" is our own re-count on the code, not a judge's.

| # | Feature | Before | After | Where | Tests |
|---|---|---|---|---|---|
| 70 | Per-device speed limits | missing | built | `jobs/traffic_shaping/table.rs`: `table inet wick_shaping`, one forward chain at `priority mangle`, policy accept; per device and direction `ip daddr\|saddr <device> limit rate over <bytes>/second burst <0.1 s of rate, at least 10 frames> drop` (LuCI nft-qos's model). Both ways; `nft -c` on a scratch copy, then `nft -f`; undo loads the old file or destroys the table. IPv4 only, with the reason | `table.rs` (parse, body), `cake.rs` `a_device_limit_and_a_voice_rule_load_the_shaping_table_after_checking_it`, `a_limit_below_the_slowest_speed_is_a_problem`, `htb_fq_codel.rs` `priority_rules_are_refused_and_device_limits_work_here_too` |
| 71 | Priority classes, DSCP | missing | built | The CAKE way's own "Priority classes" (`diffserv4` for a fresh start; no word, CAKE's own three, for settings kept before; `besteffort`), on both CAKE commands and in the applied note, so undo puts back the queue as it ran. "Priority rules" (`voice\|video\|bulk` by device or door) set DSCP `ef`, `af41`, `cs1` on what leaves, IPv4 and IPv6. **No packet mark**: nothing near `WICK_MARK_MASK`. The HTB way refuses rules (one queue) | `table.rs` `limits_police_each_direction_and_marks_set_dscp_never_a_packet_mark`, `cake.rs` `queues_kept_before_classes_existed_keep_cakes_own_three_and_a_change_is_planned_with_undo`, `shaping_both_ways_...` |
| 84 | NTP server for the LAN | missing | built (needs `apt install chrony`; not on the board) | New job `time-server` (`jobs/time_server/`), way `chrony`: `/etc/chrony/conf.d/wick-serve.conf` with one `allow <subnet>` per named home network (never the uplink, `lo` or link-local), `systemctl restart chrony.service`. Reads `chronyc -n -c tracking`. Never chrony's `local`: a board with no battery clock must not serve 1970. The way's need shows the install command on the board. DHCP option 42: needs from the lan builder | `chrony.rs`: `serving_writes_one_allow_line_per_home_subnet_and_restarts_chrony`, `serving_as_it_is_plans_nothing_and_off_removes_the_file`, `the_uplink_is_not_a_home_network_to_serve`, `without_chrony_the_way_says_what_to_install`, `subnets_are_written_from_the_network_part_only` |
| 86 | Wake-on-LAN | designed only | built | `devices`: a Wake button per device fills "Wake these devices now" (a request, never stored); the plan runs `/usr/local/bin/wickd wake <MAC> <broadcast>` once per home network with IPv4. wickd sends the 102-byte magic packet to UDP 9 itself (`programs/wickd.rs` `magic_packet`, `send_wake`): no WoL program is on the board. Low impact, no undo, never on a look; a timetable line may ask for it | `programs/wickd.rs` (packet bytes, a real datagram on loopback, strict words), `neighbours.rs` `wake_sends_one_magic_packet_...`, `a_group_address_cannot_be_woken`, `devices` `each_device_offers_wake_pause_and_a_fixed_address_...` |
| 88 | Connection watchdog | partial | partial | Watching is built; acting without the owner is O19, which stays the owner's decision. The health checks page and guide now carry the design (a watchdog line; its plan kept as a standing approval bound to commands and file contents like A49; capped, backing off; never a reboot for an upstream failure; journaled) | page text only |
| 91 | Traffic history (monthly) | designed only | built | `usage`: "Add the counters to the history now" (request) plans `wickd usage-snapshot <months>`: `/proc/net/dev` appended to `/var/lib/wick/usage/history` (owner-only), lines older than "Months of history kept" (13) forgotten, at most 25,000 lines, refused while the clock reads before 2026. Its words are the same every night, so a timetable line's approval fits (A49); the page suggests `usage-day daily 23:55 usage snapshot=on` for the Schedules form. Months (UTC) are sums of differences per connection; a counter that went down counts from zero. Per connection, never per device | `programs/wickd.rs` (parse, trim, refuse 1970), `usage` `each_month_adds_the_differences_and_a_restart_counts_from_zero`, `a_snapshot_runs_the_same_words_every_time_is_low_impact_and_is_never_stored` |
| 92 | Connection list (conntrack) | designed only | built | `usage`: the table's fill and limit (`nf_conntrack_count`, `_max`) always; the list from `/proc/net/nf_conntrack` (root only, through the helper) only when "Show the connection list" is on (personal data). `programs/conntrack.rs` reads the kernel's own lines (original direction); the `conntrack` tool is not needed. Synthetic fixture with documentation addresses | `programs/conntrack.rs` (3 tests), `usage` `the_connection_list_is_off_until_the_owner_turns_it_on`, `with_the_list_on_...` |
| 94 | Remote syslog | missing | built | `system`: "Send the system log to" and "Log server protocol". `/etc/rsyslog.d/60-wick-remote.conf`, one `omfwd` line from a checked `LogServer` (`programs/rsyslog.rs`), an in-memory queue of 10,000 lines and endless retries; `rsyslogd -N1`, then `systemctl restart rsyslog.service`; undo puts the file back and restarts. High impact (it decides where the router's diary goes). rsyslog is on the board (recorded) | `programs/rsyslog.rs` (2), `systemd.rs` `a_log_server_writes_one_forwarding_file_...`, `a_log_server_that_is_not_one_address_is_refused`; `helper.rs` `ssh_and_rsyslog_files_cannot_make_root_run_something` |
| 96 | Realtime graphs | missing | built | `server/src/graphs.rs`: `GET /graphs` (owner only) reads `ip -j -s link` once per visit under the usage job's link-counters declaration, keeps the last 60 readings in memory while someone watches, draws each busy connection's speed as inline SVG (presentation attributes only, CSP unchanged) and reloads with `<meta http-equiv="refresh" content="3">`. Linked from the usage page | `graphs.rs` (4), `handler_tests` `the_live_graphs_are_the_owners_and_reload_themselves` |
| 98 | Factory reset | designed only | built (as proposals) | `backup`: task "Factory reset" leaves each other job's defaults (a fresh concept's `settings()`, naming the way that job runs now) in `/etc/wick/restored/`, only where the kept settings differ; each goes through its own job's plan, apply, keep. Low impact itself; refused while a backup is open or anything waits. The page says what stays (wickd.json, journal, backups, usage history, certificate, the backup job's settings, Ubuntu) | `backup` `a_factory_reset_offers_each_changed_jobs_defaults_in_the_waiting_room_and_wipes_nothing` |
| 99 | wickd self-update | partial | partial (designed; refused with the reason) | `software`: "Update wickd itself" (request) is refused with one sentence while `programs::wickd::RELEASE_SIGNING_KEY` is `None`. Design in the constant's comment and the guide (pinned Ed25519 key, signature over SHA-256, version and target, HTTPS fetch to staging, check before anything, no downgrade, `wickd.previous`, swap by rename, restart under the keep window, put back when not kept) | `software` `updating_wickd_itself_is_refused_while_releases_are_not_signed`, `apt.rs` `the_page_shows_wickds_own_version_and_says_self_update_is_refused_until_releases_are_signed` |
| 100 | SSH server and keys | missing | built | `admin-access`, way `wickd`: "Let wick keep SSH's login rules", "SSH account", "SSH keys", "SSH password login" (advanced). `/etc/ssh/wick-keys/<account>` and `/etc/ssh/sshd_config.d/01-wick.conf` (`AuthorizedKeysFile .ssh/authorized_keys /etc/ssh/wick-keys/%u`; with passwords off `PasswordAuthentication no`, `KbdInteractiveAuthentication no`); `sshd -t`; `systemctl try-reload-or-restart ssh.service`; undo puts both back and reloads. High impact. **Lock-out check**: passwords off is refused while the key list is empty; the account must exist in `/etc/passwd`, never root; a key line is a type, a blob of that type and a comment, no options | `programs/sshd.rs` (5), `admin_access/wickd.rs` (4 SSH tests) |
| 102 | Several admin users | missing | designed only | Guide, "More than one admin": owner and viewer roles in `wickd.json`, per-user hash, sessions and journal names, only an owner keeps, approves or manages users, the last owner never removed. Reason not built: it is wickd's login (`account.rs`, `guard.rs`), not a job, and a home router has one person who answers for it | page and guide text |

Rows touched: 13. Ten move to built (70, 71, 84, 86, 91, 92, 94, 96, 98, 100), each from 0
points to 1 by the judge's scoring: +10 points over the 109 rows. 88 and 99 stay partial (0.5),
102 stays designed only (0).

## 2. Findings

| ID | What | Fixed | Where | Tests |
|---|---|---|---|---|
| BD-06 | 5.9 s from start to listening on the board | Fixed as far as main.rs reaches; measured | `server/src/main.rs`: start-up split into `prepare` (wickd.json, folders, the machine) and `start_prepared` (recovery, needs, load or adopt). `serve_forever` checks the listen rule and binds the sockets between the two (`open_listeners`); actix takes them over (`listen`, `listen_rustls_0_23`). A browser that knocks meanwhile waits in the kernel's queue and is answered, through the guard, once the jobs are loaded. Measured on the simulated board: **the first start asks 359 looks** (adopting all 28 jobs) and **a later start 0**. The board's 5.9 s was a first start in a fresh folder; later starts load the settings files and ask nothing. Making the first start's adoption lazy needs `lifecycle.rs` (proposed below) | `only_the_first_start_looks_at_the_machine_and_the_listeners_open_before_it` |
| BD-07 | `wickd --version` unknown | Fixed | `packages/router/build.rs` writes `git rev-parse --short=12 HEAD` into `WICK_COMMIT` (reruns only when HEAD or the branch moves; no git: "commit not recorded at build"); `programs::wickd::version()` is the one text for `wickd --version` (`-V`), the System page's status card, the Software page and MCP `serverInfo` (`mcp.rs`, one line) | `cli.rs` `the_version_flag_is_known`, `programs::wickd` `the_version_names_the_crate_version` |
| Stale HTTPS text (Admin access) | The card and the way's trade-off said HTTPS was not built | Fixed | The HTTPS card says on (or the owner's `tls: off`, now read from wickd.json), whose certificate, where the fingerprint is; the trade-off, the expert line and the guide match A25 | `the_https_card_says_https_is_on` |

## 3. Decisions, glossary rows, needs from others

### Decisions to record (proposed for `docs/architecture.md`)

- **wickd is a declared program for small jobs no board program does.** `/usr/local/bin/wickd
  wake <MAC> <broadcast>` and `/usr/local/bin/wickd usage-snapshot <months>`: an allowance in
  the way's declaration, run through the root helper like any program, tested functions in
  `programs/wickd.rs`. Chosen over a new `Command` kind in core (it would touch every match in
  core, both machines, the helper and the schedules runner) and over a look (a wake-up packet
  must never go on a page view). The snapshot's words never change, so a schedule approval
  (A49) fits every night, which a written file with new content never could.
- **Listen first (BD-06).** wickd binds its checked listeners before the lifecycle starts.
  Proposed next step, in `lifecycle.rs` (not this builder's file): adopt a job lazily on its
  first look instead of at start, so the first start is fast too.
- **One version text (BD-07)**: crate version plus the commit from `packages/router/build.rs`.
- **The helper guards SSH's and rsyslog's files** (amends A44): an sshd drop-in may set only
  `AuthorizedKeysFile`, `PasswordAuthentication`, `KbdInteractiveAuthentication`; a wick key
  file only plain keys (no `command=`); an rsyslog file only `omfwd` lines. sshd and rsyslog run
  as root and can be told to run programs.
- **Traffic shaping's own table, `wick_shaping`** (A22): policers and DSCP, no packet marks;
  priority classes are the CAKE way's own setting (A30), CAKE's own default kept for older files.
- **Factory reset is a restore of defaults** (extends A50): never a wipe; each job's own plan.
- **wickd's self-update needs a pinned Ed25519 key**; refused while there is none (design above).
- **Time server is its own job** (28th): chrony's `allow` per home subnet, never `local`.
- **Personal data stays opt-in**: the connection list is off until turned on; the monthly
  history is per connection, never per device.
- **Live graphs are wickd's page** (`/graphs`): readings in memory only while watched.
- **Open, unchanged**: O19 (the watchdog acting alone); several admins (designed).
- New state folder `/var/lib/wick/usage` (A47's state folder; the helper's unit makes it).

### Glossary rows (proposed)

| Plain word | Expert term | Meaning |
|---|---|---|
| **time server** | NTP server (chrony `allow`) | The router answers home devices' time questions. |
| **wake-up packet** | Wake-on-LAN magic packet | Six bytes `FF` and a device's hardware address sixteen times, sent to the home network so a sleeping computer starts. |
| **snapshot** | counter sample | The connections' byte counters written down once, so a month's traffic can be added up later. |
| **connection table** | conntrack table | The kernel's list of conversations passing the router; full means new ones are refused. |
| **device limit** | per-host policer | A speed cap for one device; what is over is dropped. |
| **priority rule** | DSCP marking rule | A label (voice, video, bulk) on some traffic, which CAKE's classes read. |
| **priority classes** | CAKE tins (`diffserv4`) | The queues CAKE sorts traffic into by its label. |
| **log server** | remote syslog target | Another computer that keeps a copy of every log line. |
| **factory reset** | restore of defaults | Every job's defaults offered as proposals, one plan each; nothing wiped blindly. |
| **live graph** | realtime bandwidth graph | wickd's page that draws each connection's speed and reloads itself. |

### Needs from others

- **lan builder (address pool)**: hand out DHCP option 42 (NTP servers, RFC 2132 section 8.3)
  with the router's address on each home network while the time server runs; a machine fact,
  `/etc/chrony/conf.d/wick-serve.conf` exists (`jobs::time_server::chrony::DROP_IN`), never the
  time server's settings (A23).
- **firewall builder (gatekeeper)**: UDP 123 from the home zones to the router, if the home
  side's input is not already open; never from the uplink.
- **integrator**: shared-file edits below; `registry.rs` counts 28 jobs (other new jobs add to
  it); `handler_tests.rs` now counts the API's jobs from the registry.

### Shared files changed (additive, except where said)

`registry.rs` (one `use`, one `concept()`, the count 27 → 28), `jobs/mod.rs`, `programs/mod.rs`
(conntrack, rsyslog, sshd, wickd), `simulated.rs` (the conntrack list, its two numbers, a
synthetic `/etc/rsyslog.conf`), `fixtures/README.md`, the three layouts (new items and `also`
parts; **one existing item rewritten**: LuCI "Realtime Graphs › Connections" was `not_planned`
and now lands on usage#conntrack), `docs/parity.md` (rows, the index, status lines of this
builder's jobs, section 3.4), `jobs/backup/mod.rs` `READS` (time-server). Outside the shared
list, needed by the features: `server/systemd/wick-helper.service` (folders `/etc/chrony/conf.d`,
`/etc/rsyslog.d`, `/etc/ssh/sshd_config.d`, `/etc/ssh/wick-keys`, `/var/lib/wick/usage`; the
helper's unit test checks them), `server/src/helper.rs` (`services_problem`, one call),
`server/src/mcp.rs` (one line, BD-07), `server/src/handler_tests.rs` (the new `Wick` field, one
test, the job count), new `server/src/graphs.rs`, new `packages/router/build.rs`.

No new crate. `cargo tree` unchanged.

## 4. Gates, size, memory

`scripts/check.sh` passes (exit 0) on the last commit: rustc 1.100.0, fmt, clippy `-D warnings`,
tests (82 core, 886 router, 199 server; 22 of them new for this batch's rows and findings
beyond the per-file counts above), the board build and size, no fixture in the board binary.
Supply chain: NOT CHECKED here (cargo-deny and cargo-audit are not installed on this machine);
no crate was added, so `Cargo.lock` is unchanged.

| | Bytes |
|---|---|
| Board binary before (`a647d4d`) | 6,734,376 |
| Board binary after | 6,944,960 |
| Growth | +210,584 (budget 7,000,000; the lead will raise it at the merge, so nothing was trimmed) |

Where the bytes went, roughly: the new job and its guide, five guides grown (each chapter is
built into the program), the SSH, rsyslog, conntrack and wickd program files, the live graphs
page, and the traffic shaping table.

Idle memory (RSS), measured on the build machine (macOS, the release build, `--machine
simulated`, which also carries the recorded fixtures): 11.0 MB listening, 12.8 MB after nine
job pages and `/graphs`. The board measured 5.5 MB listening in round 2; nothing added here
lives in memory while idle except the live graphs' readings, at most 60 readings of the
connections' counters and only after someone opened `/graphs`. The board's figure for this
branch is not measured (no board access).
