# Batch 5 (parity): the integration record

Integrator: one session, 2026-12-01, in the main checkout `wick-router` on `dev/firmware`, from
`a647d4d`. Rules: `BUILD5-RULES.md` (the owner's bar, the dependency rule, the run rules and the
gates; the integrator may touch any file). Nothing ran on the board; the server ran only with
`--machine simulated` on 127.0.0.1:8260, its settings in the session's scratchpad, stopped by
its PID. Nothing was pushed.

## 1. Merges

One merge commit each, `cargo test --workspace` green after each.

| # | Branch (tip) | Merge | Conflicts and how they were joined |
|---|---|---|---|
| 1 | `dev/parity-5` names (`f844249`) | `0bf3549` | none |
| 2 | `dev/parity-2` lan (`c27f052`) | `931858b` | `wick-helper.service` (both builders' folders kept); `parity.md` DD-WRT rows 6 to 8 (the lan builder's VLAN words, the names builder's forced DNS and split DNS places; row 7's mixed-job "not built" words made exact) and both batch-5 sections kept |
| 3 | `dev/parity-1` wifi (`ff1f85c`) | `70b02f8` | `parity.md` section-3 rows 62 to 67 (wifi words for its rows, lan words for port groups and joined cables) |
| 4 | `dev/parity-3` uplink (`a2d4a8c`) | `49b9dd0` | none |
| 5 | `dev/parity-4` firewall (`a060dfe`) | `6ad1169` | `wick-helper.service` (`/var/lib/wick-gatekeeper` added); `parity.md` (both sections; top gaps 4 and 5 say what both built) |
| 6 | `dev/parity-6` services (`1a8bea7`) | `4a11437` | `main.rs` (both route groups), `handler_tests.rs` (both tests), `wick-helper.service`, `parity.md` |

Every conflict was additive; no two changes disagreed in behaviour, so no "safer wins" choice
was needed at merge time. Tests after the six merges: core 83, router 1,034, wickd 200. Board
binary after the merges (opt-level "s"): **7,714,168 bytes** (+979,792 over `a647d4d`'s
6,734,376), over the old 7,000,000 budget, as the builders expected.

## 2. Cross items

| # | Item | State | Commit | Tests |
|---|---|---|---|---|
| 1 | Handover joins | **Done.** The address pool's `nm-shared` and `dnsmasq` say `HANDOVER`; each joining way asks the lan builder's handover questions in its own look (dnsmasq only while its own dnsmasq does not run; NetworkManager only while its pool is handed over), keeps the answers in its facts (`handover::kept_answers`), and its `start` is `TO_DNSMASQ` / `TO_NM_SHARED`; both stops are empty (one step changes both sides, run with the joining way's declaration). Row 12 is offered under Advanced details › Way. `Way::start` now returns `Result<Plan, Vec<Problem>>`, so a move that cannot be made is refused, never an empty plan that would only rename the way (the safer choice; names builder's interface amended). Backup: restored settings naming another way that hands over get the way choice on the job's form; others keep the refusal with the reason. Seven guides and three pages that said "switching ways is not written yet" made exact | `c7ea7a5` | `on_the_recorded_board_choosing_dnsmasq_is_one_handover_plan_that_sets_the_range_and_lease`, `a_handover_the_pool_cannot_make_is_refused_with_the_reason`, `after_the_handover_dnsmasq_runs_the_pool_and_offers_the_way_back`, `restored_settings_for_a_way_the_job_hands_over_to_offer_the_handover_on_the_jobs_form`, `restored_settings_for_a_way_that_does_not_hand_over_still_say_why_they_cannot_be_planned` |
| 2 | Tailscale safety (must hold) | **Done.** Read: Tailscale's `stop` is empty; WireGuard's `start` is its usual plan (nmcli on `wick-wg*` only). New `jobs/tunnel/way_in_tests.rs`: the check itself catches `tailscale down/logout/up --reset/set`, `systemctl stop/disable/restart/mask tailscaled`, `pkill` and Tailscale's files; the Tailscale → WireGuard handover on the recorded board for five owner's inputs (off, a peer, a new end, a full tunnel) names none in its steps or undo; no way of any job that hands over declares such a command (Tailscale's everyday `set` aside); the hand-back test asserts the same. Note for the owner: a WireGuard full tunnel (`0.0.0.0/0`, behind its own switch) could take Tailscale's own path; the keep window undoes it, and the plan's notice says all traffic leaves through the tunnel | `7f1f0d6` | `handing_the_tunnel_from_tailscale_to_wireguard_never_stops_changes_or_logs_out_tailscale`, `no_way_that_hands_over_may_declare_stopping_or_changing_tailscale`, `the_check_catches_every_usual_way_of_stopping_tailscale_and_nothing_else` |
| 3 | Bridges and zones | **Done.** Gatekeeper: a third owner-zone kind, `isolated` (cameras, smart plugs: the guests' rules under its own word). First start: `br-wick` home, `br-guest` guest, every other shared bridge an isolated zone of its own (it used to join home by its `nm-shared-*` table: the safer behaviour wins); a reserved name stays in no zone (fail closed). Home network: each other network's row suggests the gatekeeper line (isolated or like home). Rebuilt bridges: `SharedHome` (name lookup, blocklist, hosting, access rules) and IPv6 ask whether the pool's own dnsmasq runs on `br-wick` and restart it after `nmcli connection up` (seven ways declare `READ_POOL_UNIT`/`RESTART_POOL_UNIT`); the hand-back step never restarts the unit it stops; a guest Wi-Fi interface (`wlp3s0-guest`) restarts its radio's `hostapd@wlp3s0`, never a unit of its own, one restart per unit. The guest page's "home bridge only" text had already been replaced by the wifi builder (`a1f69a6`) | `85c63bb` | `other_home_networks_are_adopted_as_isolated_zones_of_their_own_and_never_as_home`, `an_isolated_zone_for_cameras_follows_the_guests_rules_and_reads_back_as_written`, `after_the_pools_handover_bringing_the_home_profile_up_restarts_the_pools_own_dnsmasq`, `a_guest_wifi_name_restarts_its_radios_hostapd_never_a_unit_of_its_own` |
| 4 | Time server | **Done.** New `programs/chrony.rs` (wick's drop-in, named once; chrony's state); `served` only while `chrony.service` runs. Both pool ways add `ntp <router>` (option 42) for each network a served subnet holds, unless the owner wrote an `ntp` line there; the lines follow a mark and are never adopted as the owner's; the page says when the next plan starts or stops them. Gatekeeper: no rule needed (home zones accept every door but the admin ones); guests, isolated zones and the uplink never reach 123 (tested). The simulated board answers `chrony.service` inactive (not installed, recorded) | `05eef76` | `while_the_time_server_runs_devices_are_told_to_ask_the_router_for_the_time`, `wicks_own_time_line_is_never_adopted_as_the_owners_and_once_written_plans_nothing`, `the_router_serves_the_time_only_while_chrony_runs_with_wicks_allow_lines`, `home_devices_may_ask_the_routers_time_server_and_the_uplink_and_guests_may_not` |
| 5 | IPv6 | **Done.** Read from NetworkManager 1.46.0's source: for `ipv6.method shared` it copies the uplink's name servers into the bridge's announcements (`nm_device_copy_ip6_dns_config`; `nm_ndisc_set_config` announces the merged servers; `ignore-auto-dns` drops the copied, automatic ones). With a delegated prefix the plan now sets `ipv6.dns` to the router's local address (where dnsmasq listens) and `ipv6.ignore-auto-dns yes`; undo puts both back as read (`HOME_FIELDS` reads them; nothing planned when unreadable). The router's own resolver keeps asking upstream (resolved's default route stays the uplink's, `nm-dns-manager.c`). Pinholes: one test builds door forwarding's and the gatekeeper's files from their plans and checks the mark value, the hook and the order (filter − 10 before filter), the accept after replies and the ULA drop, policy drop, and that neither sets the other's marks | `f771dbf` | `a_public_prefix_from_the_uplink_shares_ipv6_and_networkmanager_announces_it`, `the_pinhole_mark_and_the_gatekeepers_accept_agree_on_value_and_order_across_both_tables` |
| 6 | PPPoE re-creation | **Done.** `AtRestart::PlannedAgain` gains `watched` (traffic shaping only). Once a minute wickd looks at a watched job and, only when the plan from its kept settings is not empty, puts it back exactly as at boot; never in observe mode, while blocked or while a change waits for Keep; nothing journaled or stored as a plan otherwise (the owner's plans are never pushed out). Not chosen: re-running `wickd apply-kept` from a udev or dispatcher hook (a second process would recover wickd's own change in flight; a dispatcher script needs an executable root file the helper never writes). The per-device table matches addresses, so a new `ppp0` does not lose it | `b83b5f3` | `while_wickd_runs_a_watched_jobs_lost_work_is_put_back_and_nothing_else_is_touched` |
| 7 | Firewall rows deferred for bytes | **Done.** Row 78's rest: each listed uplink's IPv6 route cost follows its IPv4 one (`ipv6.route-metric`, undone as read; refused when either is unreadable). NW-11: `conf/<interface>/rp_filter` read for each uplink and each `iif` a rule names; the larger of it and `all` counts; the page names where the check is strict | `fcdb908` | `a_strict_uplink_is_found_even_when_conf_all_is_off_nw_11`; the load-balancing tests with both costs |
| 8 | BD-06 rest | **Done.** `Lifecycle::begin` no longer adopts; a job with no settings file is adopted when first looked at (`look`; `order_look` defers to it) or by `adopt_one`, which `adopt_in_background` calls once wickd listens, one job per turn of the lock. The listener still opens first. Measured (simulated board, test output): first start **0 looks before serving** (38 ms; it was 359 looks), then 463 looks to adopt every job (305 ms, after listening); later starts 0 (7 ms). Release server: first answer 0.3 s after the process started | `ad013fb` | `only_the_first_start_looks_at_the_machine_and_the_listeners_open_before_it`, `the_first_start_adopts_and_saves_every_jobs_settings_owner_only` |
| 9 | Helper unit | **Done.** The four merges' unions sorted, one entry per folder per line, a comment naming the eight batch-5 folders and their jobs. The existing test derives both lines from every way's declared files; a new one checks sorted and unique, every folder made is writable, the helper's journal the only extra, batch 5's folders present, and `/etc`, `/etc/ssh`, `/usr`, `/var/lib`, `/root`, `/home` never writable whole | `b2fa7ea` | `the_helpers_unit_lets_root_write_exactly_the_declared_folders`, `the_helpers_unit_is_one_sorted_list_per_line_so_merges_stay_readable` |
| 10 | `parity.md` | **Done.** See section 4. About 40 mixed-job "not built" or "later" words in part 2 made exact; banIP (LuCI) now lands on gatekeeper › ip-sets and the blocklist's card points there; the six builders' scattered sections folded into one recount | `7e29376` | `layout.rs` tests (189 anchors) |
| 11 | Board binary budget | **Done.** Same commit (`b2fa7ea`): "s" 7,787,312 bytes, "z" **6,640,392** (−1,146,920, −14.7 %). Speed (host release, every page in three layouts, 1,026 requests): 0.804 s at "s", 0.998 s at "z" (about 0.2 ms more a page); Argon2id hash and two checks 0.06 s at both (memory-bound); TLS's hot paths are graviola's assembly; idle RSS lower at "z" (12.6 / 15.7 MB against 13.6 / 17.0). "z" kept, reasons in `Cargo.toml`; `BOARD_BINARY_MOST` 8,000,000 with the dated reason | `864bbc3` | gate 4 |

Other "needs from others" in the six records, all met: the gatekeeper's pinhole accept (firewall
builder, proven by item 5's test); BCP 38 per network (the firewall builder's owner zones get the
`fib` check); the names builder's DNS from home stays accepted (home input accepts all); the lan
builder's `parity.md` mixed lines and the uplink builder's LuCI items and counts (item 10); the
wifi builder's unit for a second BSS (item 3). Asked of the owner and left open: the radio's
`address_mask` and a real `iw scan dump` (O22).

## 3. Decisions and words

`docs/architecture.md` (`72b3f46`), numbered in order of the records: names **A67–A71** (their
meaning kept; A67 gains that `start` may refuse), lan **A72–A75**, wifi **A76–A79**, uplink
**A80–A82**, firewall **A83–A90**, services **A91–A100**, integration **A101** (watched
put-back). Amended: A13 (`qrcode =0.15.0`), A20 (opt-level "z", budget 8,000,000), A22 (doors
mark, the gatekeeper accepts), A31 (by A67), A33 (guest, pool and chrony names), A44 (SSH and
rsyslog files guarded), A47 (`/var/lib/wick/usage`), A50 (factory reset). Closed: **O6** (A67),
**O17** (A84), **O18** (A85), **O21** (A76). Open: **O19** kept (what batch 5 built before it is
said); **O22** gains batch 5's board checks; **O23** new: D-5, NAT66 against the ULA boundary,
the owner's call. Step 1 of "One run" now says listeners first and lazy adoption.

`GLOSSARY.md`: one "Words added in batch 5" section with the six records' rows (handover once;
plus **watched** and **isolated zone**); the **way** row amended for A67.

`docs/writing-a-job.md`: 15.9's `start` signature and the address pool's handover; 28 jobs; the
budget and opt-level. `docs/lifecycle.md`: its tables regenerated from `places.rs` (lazy
adoption, the watched put-back). README: what it does (28 jobs, the batch-5 features), the board
binary and budget, "What is verified" (these gates) and "Not done yet".

Docs drift left (not made wrong by the merge, or too large for this pass):

- `CHANGELOG.md` has no batch-5 entry.
- `docs/parity.md` part 1: the "Ways" tables (89 ways) and the cross-map table 1.29 (84
  concepts) were counted before the build and are not recounted; the DD-WRT Services modules
  row (28) was not recounted.
- `docs/architecture.md` steps 2 to 8 of "One run" still describe a single way per job in places.
- Code comments that cite the closed O6, O17, O18 by their old numbers (they read correctly
  against the Closed table).
- The judge's report (`round2-networking.md`) stays as written; a new judging round should
  re-score the checklist.

## 4. Parity, before → after

The round-2 judge's 109-row checklist, same flags and scoring (built 1, partial 0.5), our
re-count on the code after the cross items. None of the 50 rows batch 5 moved was run on the
board.

| Category | Rows | vs DD-WRT | vs OpenWrt | Now: built / partial / designed / missing / not planned |
|---|---|---|---|---|
| WAN | 10 | 33 → 94 % | 40 → 95 % | 9 / 1 / 0 / 0 / 0 |
| LAN/DHCP | 7 | 71 → 100 % | 71 → 100 % | 7 / 0 / 0 / 0 / 0 |
| Wi-Fi | 13 | 35 → 77 % | 35 → 77 % | 10 / 0 / 0 / 0 / 3 |
| Firewall | 8 | 57 → 100 % | 56 → 100 % | 8 / 0 / 0 / 0 / 0 |
| NAT | 8 | 62 → 75 % | 67 → 83 % | 6 / 0 / 0 / 0 / 2 |
| IPv6 | 7 | 25 → 75 % | 29 → 71 % | 5 / 0 / 2 / 0 / 0 |
| VPN | 6 | 25 → 75 % | 20 → 60 % | 4 / 0 / 0 / 0 / 2 |
| DNS | 9 | 50 → 89 % | 56 → 88 % | 8 / 0 / 1 / 0 / 0 |
| QoS | 3 | 33 → 100 % | 33 → 100 % | 3 / 0 / 0 / 0 / 0 |
| VLAN/bridge | 3 | 17 → 67 % | 25 → 100 % | 2 / 0 / 0 / 0 / 1 |
| Routing | 6 | 50 → 75 % | 58 → 75 % | 4 / 1 / 0 / 0 / 1 |
| Services | 8 | 36 → 64 % | 31 → 56 % | 4 / 1 / 1 / 0 / 2 |
| Monitoring | 8 | 29 → 86 % | 38 → 88 % | 7 / 0 / 0 / 0 / 1 |
| Admin | 9 | 50 → 93 % | 50 → 83 % | 7 / 1 / 1 / 0 / 0 |
| Diagnostics | 2 | 0 → 0 % | 100 → 100 % | 1 / 0 / 0 / 0 / 1 |
| Access | 2 | 25 → 100 % | 50 → 100 % | 2 / 0 / 0 / 0 / 0 |
| **All** | **109** | **42 → 84 % (95 rows)** | **45 → 83 % (102 rows)** | **87 / 4 / 5 / 0 / 13** |

Round 2: 42 built, 12 partial, 16 designed only, 29 missing, 10 not planned. Leaving out the
not planned rows: 96 % against DD-WRT, 92 % against OpenWrt. Partial: #5 (modem), #78 and #88
(O19), #99 (self-update unsigned). Designed only: #52, #53, #62, #82, #102. Not planned (13):
each with its reason in `docs/parity.md` 3.3. Jobs: 28 built of 28 (round 2: 24 built, 3
partly built of 27).

## 5. Gates, size, memory

`scripts/check.sh`, whole, on the tree of this record's commit (run again after the README and this record): **exit 0**.

| Gate | Result |
|---|---|
| 0. compiler | rustc 1.100.0 |
| 1. `cargo fmt --all --check` | pass |
| 2. `cargo clippy --workspace --all-targets -- -D warnings` | pass |
| 3. `cargo test --workspace --locked` | pass: core 83, router 1,052, wickd 202 (1,337; 0 ignored) |
| 4. board binary (`aarch64-unknown-linux-musl`) | pass: **6,647,752 bytes**, budget 8,000,000; no fixture inside |
| 5. supply chain | NOT CHECKED: cargo-deny and cargo-audit are not installed here (no installs) |

- Board binary: 6,734,376 (`a647d4d`) → 7,714,168 (six merges, "s") → 7,787,312 (cross items,
  "s") → **6,647,752** (final, "z"). Crates: wickd 135 on the board's target (`qrcode` the only
  new one).
- Server (release, `--machine simulated --dev`, 127.0.0.1:8260, a fresh settings folder, so the
  first start adopts all 28 jobs in the background): first answer 0.3 s after start; every job
  page, the status page, the guide, the glossary, the lifecycle page, the "Not in wick-router"
  list and `/graphs` in all three layouts (102 pages) and every old menu item's page (68 tabs,
  144 sidebar, 28 simple) — 342 requests, **all 200, no panic**.
- Idle RSS (macOS): **12.0 MB** after start (adoption done), **14.9 MB** after the walk (round 2:
  10.5 and 13.9 MB at "s" with 27 jobs; budget 20 MB). Not measured on the board.
- Servers started: three on 127.0.0.1:8260 (two for the opt-level comparison, three walks each;
  one final walk), each stopped by its PID; none left running.
