# Round 3: the integration

Integrator: one person (Claude Opus 5.5) on `dev/firmware`, from `c9f4f3d` (the five round-3
reports). Nothing here ran on the board; every claim about the board is listed under
"Board checks" at the end, to run there before anything is enabled.

## 1. Merges

One merge commit per branch, `cargo test --workspace` after each (core + router + server):

| Order | Branch | Merge | Tests after |
|---|---|---|---|
| 1 | `dev/fix3-2` ways (handovers, the routed home network, uplink, tunnel, pool, sharing, shaping, road rules, load balancing) | `2bd7bdd` | 83 + 1,077 + 202, pass |
| 2 | `dev/fix3-1` trust (first guard, helper hardening, secret masking, sealed backups, gatekeeper scope, `wickd reset`) | `497cf00` | 85 + 1,084 + 228, pass |
| 3 | `dev/fix3-3` names (per-network dnsmasq lines, chrony, DNSSEC cache, rebinding, forced DNS, RADIUS, file checkers) | `60c577e` | 85 + 1,113 + 228, pass |
| 4 | `dev/fix3-4` ui (unique ids, gatekeeper-off notes, hidden jobs, guide contents) | `c4752d7` | 95 + 1,117 + 245, pass |

No textual conflicts (shared files: `README.md`, `core/src/screen.rs`, `layouts/tabs.json`, each
auto-merged). One behaviour disagreed, and **the safer one won**: the trust fixer made
NetworkManager `Requires=` the first guard (closed if it fails), which would lock the owner out of
Tailscale if the table ever failed on the board. Safer is guarded *and* reachable: NetworkManager
now only waits for it, with a fallback guard under it (cross item 1).

## 2. Cross items ("Needs from others")

| # | Item | State | Commit | Tests |
|---|---|---|---|---|
| 1 | **Lock-out safety of the first guard.** NetworkManager's drop-in is `After=` + `Wants=`; a test fails on `Requires=`, `BindsTo=`, `Requisite=`, `PartOf=` or `Upholds=` of the first guard in any unit. `wick-first-guard.service` loads the even smaller **fallback guard** (`FALLBACK_GUARD`, `/usr/lib/wick/first-guard-fallback.nft`: loopback, replies, `br-wick`, `tailscale0` and UDP 41641, DHCP/DHCPv6 client replies, ICMP and ICMPv6 essentials; no rate limits, no hop-limit match, numeric priorities), then the first guard over it, each `ExecStart=-` (`nft -f` is all or nothing, so a failed first guard leaves the fallback); `ExecStartPost=nft list table inet wick_gatekeeper` makes the unit fail only when neither loaded. The gatekeeper adopts the fallback like the first guard and its page says "wick's fallback guard runs" with the journalctl line | done | `ec7f6e6` | `networkmanager_waits_for_the_first_guard_but_never_needs_it`, `the_first_guard_loads_before_the_network_over_its_fallback_without_anything_of_wicks`, `the_fallback_guard_is_smaller_and_still_keeps_home_and_tailscale_in_and_everyone_else_out`, `the_fallback_guard_is_seen_as_wicks_guard_and_its_page_says_the_first_guard_did_not_load` |
| 2 | **Mark bits.** `firewall.rs` names every mark in `WICK_MARKS` (road `0x07000000`, pinhole `0x08000000`, arrival `0xf0000000`) inside `WICK_MARK_MASK = 0xff000000`, beside `TAILSCALE_MARK_MASK`; the arrival mask moved there; road rules refuse an owner's mark in any of wick's bits | done | `dbccfbc` | `every_mark_any_job_uses_is_one_of_wicks_named_marks_inside_its_mask` (reads every production file), `wicks_mark_bits_stay_clear_of_tailscales_and_hold_every_road` |
| 3 | **NW3-04, WB3-17:** every file in `/etc/NetworkManager/system-connections/` is 0600 (`linux.rs` `OWNER_ONLY_FOLDERS`, `mode_for`, undo writes included). **WB3-06 writes:** one module, `no_links.rs`, for `linux.rs`, the helper and wickd's own `files.rs`: lstat walk (links only root made in root-only folders), `O_NOFOLLOW` reads with the `/proc/self/fd` check, and writes and removals that hold their folder open (`O_DIRECTORY\|O_NOFOLLOW`, checked) and name the file through `/proc/self/fd/<n>/` on Linux. New direct dependency: `libc` 0.2.191 in the router package (already in the build; three flags, no unsafe code) | done | `0f535bc` | `every_networkmanager_keyfile_is_owner_only_even_without_a_secret`, `a_folder_swapped_for_a_link_is_refused_for_reads_writes_and_removals`, `the_helper_reads_and_writes_only_through_links_root_made` |
| 4a | UI3-06: `Lifecycle::decline`, `Action::Decline`, `POST /plans/{plan}/decline` (CSRF, no password), "Turn it down" on the plan and the banner | done | `e0db60a` | `the_owner_can_turn_down_an_agents_waiting_plan_and_the_journal_names_the_agent` |
| 4b | UI3-03: `FromWickd::needs_guard` (road rules' mark rules); the "does nothing yet" card covers every such job, linking to the gatekeeper's settings | done | `9bc5c8d` | `rules_saved_while_the_gatekeeper_is_not_running_say_they_do_nothing_yet` |
| 4c | UI3-09: `graphs_reload_seconds` in `PARAMETERS`, README row | done | `3a970e2` | `the_live_graphs_pace_is_a_tuning_key_within_its_range` |
| 4d | UI3-08: layout mistakes printed and journaled at start | done (seen live: two `wickd: layout:` lines) | `7b2cdf6` | live run, section 5 |
| 4e | UI3-02: "WAN Connection Type" and "Protocol" on `uplink.way` in tabs and sidebar | done | `4ea90e1` | `the_built_in_layouts_have_no_mistakes` |
| 4f | UI3-02: "not offered here" badge (`WayStatus::offered`) | done | `4a28ec6` | `a_way_that_cannot_be_chosen_is_badged_not_offered_here` |
| 5a | WB3-03: the plan page shows `Lifecycle::file_changes`; CD3-11: the timetable preview by `AfterKeep::StoreTimetableApprovals`, `schedule::JOB` gone | done | `2a37947` | `a_plan_says_what_changes_from_what`, `the_server_keeps_no_list_of_job_ids_of_its_own` |
| 5b | WB3-13: drift by a rule's statements (`nft.rs` `body_agrees`: verdicts, quoted names, sets, numbers, addresses) | done; nft 1.0.9's JSON is a board check | `270e29d` | `a_rule_changed_by_hand_under_its_own_comment_is_caught_by_its_statements`, `what_nftables_keeps_differently_from_the_file_is_still_the_same_rule`, `a_table_whose_rule_was_changed_by_hand_has_drifted` |
| 5c | "fail-closed" renamed: `AtRestart::Guard { first_guard_file, first_guard }` | done | `a506574` | existing |
| 5d | WB3-18 uplink side: `dhcp-send-hostname=false` in the VLAN, client Wi-Fi and PPPoE profiles | partly: the cable way modifies a profile it did not write; an exact undo needs the old value read (O27) | `7148f46` | `a_tagged_uplink_is_one_whole_vlan_profile`, `the_logins_profile_never_sends_the_routers_name_to_the_provider` |
| 5e | Trust's optional fold of `ALSO_NEVER_FROM_THE_INTERNET_V6` into `firewall.rs` | not done: optional, and the two lists serve different chains | - | - |
| 6a | NW3-03 other order: the home network refuses a new network while `wick-ipv6.conf` holds `listen-address` (path named once in `programs/dnsmasq.rs`) | done | `252c2de` | `a_new_network_is_refused_while_ipv6_listens_at_the_home_address` |
| 6b | Address-pool files through the dnsmasq checker for each network | done | `26fb622` | `every_file_the_pool_puts_in_the_shared_folder_is_one_each_networks_dnsmasq_takes` |
| 6c | NW3-01 rest: name lookup and IPv6 on a routed bridge | **open** (O25): not one clear step. It needs a dnsmasq that answers names on the bridge with name lookup's settings (servers, DNSSEC, rebinding, local names) and IPv6 announcements without NetworkManager's dnsmasq, i.e. the names fixer's proposed per-network dnsmasq (`wick-dnsmasq@<bridge>` with `port=53`), a decision first | - | - |
| 6d | NW3-08 rest: road marks by hardware address (`Endpoint::Device`, `ether saddr`, both families; refused as a forward rule's "to") | done | `c61a3a4` | `a_road_for_a_device_by_its_hardware_address_marks_both_families` |
| 6e | CD3-13: one `net::Ssid` (`parse`, `parse_for_keyfile`, `fits_a_keyfile`) | done | `826d542` | `a_name_that_could_break_the_file_is_refused` |
| 6f | CD3-01 rest: usage hands over both ways; wireless network, schedules and backup give `WHY_NO_HANDOVER` | done (wireless and schedules handovers open: O28) | `af2460a` | `counts_are_joined_by_hardware_address_and_shown`, `the_connection_counters_hand_over_to_the_per_device_counters_with_count_each_device_on` |
| 6g | Hosting: guests can look its names up | done | `9373fcf` | `the_page_says_guests_can_look_the_names_up_but_never_reach_them` |
| 6h | UI3-13/UI3-07 in other jobs: tunnel page's kill-switch link, plain re-authentication words, SSH's place once, the lease problem at its field, the upload name's rule, the QR's name | done | `04a2023` | existing page tests, live crawl |
| 6i | UI3-13 rest: ping as a run-now action, Restart as a button (O20); the one-time config page's password problem as a field problem | **open**: O20 needs a one-time-request field kind; `new_end.rs` draws raw HTML | - | - |
| 7 | CD3-02: `net::safe_name`, `programs::wickd::HEALTH_RESULTS`; registry test `no_job_imports_another_job_in_its_production_code` | done for job-to-job imports; **open** for backup, schedules and software reading the job list from the registry (pinned with why; O26) | `4b3b698`, `9879449` | that test; the server's pinned reaches shrink |
| - | CD3-17: `places.rs` names `Way::in_use`, `runs_here`, `adopt`, `stop`, `start`, `Proposal::handover`, `Concept::handover_targets`, `not_offered_notes`; `docs/lifecycle.md` regenerated | done; `has_function` still matches by name | `e222a72` | `every_function_named_is_in_its_file`, `the_lifecycle_doc_matches_the_code` |

## 3. Decisions numbered

A102 to A143 in `docs/architecture.md`, dated 2026-12-01, each with code and commit:

- trust D-T1 to D-T12: A102 (first guard, with the integration's fallback and "never needs"),
  A103 to A113;
- ways: A114 to A119, A121 to A124;
- names 1, 2, 4, 5, 6: A125 to A129 (names 3, a dnsmasq per network, is open: O25);
- ui: A130 to A136;
- integration: A120 (one mark mask), A137 (turn down), A138 (owner-only folders), A139 (jobs never
  import jobs, tested), A140 (drift by statements), A141 (marks by hardware address), A142 (one
  SSID type), A143 (no host name to the provider), and A105 widened to wickd.

Amended rows say so: A24, A31, A32, A33, A37, A67, A72, A74, A84. Open: O24 (`/etc/wick`
root-owned), O25 (a dnsmasq per network), O26 (the job catalogue handed in), O27 (the cable
uplink's host name), O28 (wireless and schedules handovers); O22 gains round 3's board checks;
**O19 and O23 stay open for the owner.** Glossary: a round-3 section (29 rows); "fail-closed
table" points to the first guard.

## 4. Docs truth

| Finding | State | Commit |
|---|---|---|
| CD3-05 `writing-a-job.md` drift | fixed: `FromWickd`'s four parts quoted from the code (`watched`, `NewTunnelEnd`, the `FirewallTable` jobs, `needs_guard`), section 13 and 15.14 counts, the jobs-never-import test named | `9723e01` |
| CD3-06 stale counts | fixed: `jobs/mod.rs`, `registry.rs`, `main.rs` say "every job"; CONTRIBUTING's budget is 8,000,000; architecture's dependencies and way choice | `9723e01`, `1a6d77c` |
| CD3-07 CHANGELOG | fixed: batch 5 and round 3 entries | `3101691` |
| CD3-08 parity contradictions | fixed: 1.29 rows 7, 68, 69 and others that said built features were not built | `308988f` |
| CD3-16 "row N" | fixed: code comments say `docs/parity.md 3.3 row N`; the time server's header names no builder | `9723e01` |
| CD3-19 residues | partly: `home_network` echoes through `wick_core::plan::shown`, `health.rs`'s idle wait reads `TEST_EVERY`. Open: nine `format!("Line {}: ...")` beside `Changes::lines`; `WATCH_EVERY` and `GUARD_FACT_REUSE` stay constants (behaviour choices, not tuning) | `9723e01` |

## 5. Parity re-count

The round-3 networking judge re-marked the project's 109 rows at **77 % against DD-WRT (95 rows)
and 78 % against OpenWrt (102 rows)**, not the 84 % / 83 % batch 5 claimed; on the judge's own
145 rows, 73 % / 72 % (about 75 %). Starting from the judge's marks, a row moved only where it can
now be planned on the recorded board:

| # | Feature | Judge | Now | Why |
|---|---|---|---|---|
| 3 | PPPoE | partial | built | uplink handovers (NW3-06) |
| 8 | 802.1Q-tagged WAN | partial | built | keyfiles 0600 (NW3-04, `0f535bc`) |
| 46 | MSS clamping | partial | built | address sharing hands over to wick's table while NetworkManager keeps sharing |
| 55 | VPN client, policy routing, kill switch | partial | built | marks by hardware address, IPv6-leak refusal, the tunnel's own road map (NW3-08) |
| 84 | NTP server for the LAN | partial | built | chrony's file reads back, option 42 added (NW3-05) |

#33, #40, #41, #42, #44, #54 stay partial: the way out of shared mode is three plans that have
not run end to end, and a routed bridge loses name lookup's settings (O25). #81 unchanged. **Now
80 % against DD-WRT (95 rows) and 80 % against OpenWrt (102 rows)**; 92 % / 89 % leaving out the
13 not planned. The integration's count, not a judge's (`docs/parity.md` 3.3, "After round 3").

## 6. Gates, size, memory

- `scripts/check.sh` (rustc 1.100.0): exit 0. Formatting, clippy with `-D warnings`, tests
  **96 + 1,138 + 243 = 1,477, all pass**, the board binary. Supply chain: NOT CHECKED (cargo-deny
  and cargo-audit are not installed; no installs allowed).
- Board binary (`aarch64-unknown-linux-musl`, release): **6,949,808 bytes** (6,647,752 at
  `c9f4f3d`: +302,056 for the four fixers and the integration; budget 8,000,000).
- Live run: the host release build (macOS, arm64) with `--machine simulated --dev` on
  127.0.0.1:8295, a settings folder in the scratchpad holding one owner layout with two
  mistakes and a `hidden` list. Start printed both mistakes (`wickd: layout: ...`). Fetched
  **508 pages**: a crawl of every link from `/`, the three layouts' menus, `/guide`, `/graphs`
  and `/lifecycle` (163); every place page of every layout (tabs 68, sidebar 145, simple 29, the
  owner's 1) with `/guide`, `/graphs` (three paces) and `/` (249); every job page, `/guide`,
  `/graphs`, `/` and `/lifecycle` with each layout's cookie (96). **All 200, no duplicate id,
  no label without its field, no panic in the log.** `/graphs` draws the simple frame in every
  layout (its own page).
- Idle RSS (`ps -o rss`, macOS host, not the board): **8.9 MB after start**, **17.9 MB idle after
  the 508 pages** (steady 20 s later). Not comparable with the board's 12 MB; measure it there.
- The server was stopped by its PID; 8295 is free.

## 7. Board checks (before enabling the units; observe mode first)

1. **Both guards parse on nft 1.0.9, before anything is enabled:**
   `nft -c -f /usr/lib/wick/first-guard-fallback.nft` and `nft -c -f /usr/lib/wick/first-guard.nft`.
   Then `systemctl start wick-first-guard` and `nft list table inet wick_gatekeeper` shows the
   first guard; rename the first guard's file and reboot once with the console at hand: the
   fallback runs, the gatekeeper's page says so, and Tailscale still reaches the board.
2. NetworkManager starts after `wick-first-guard.service` and also when it failed
   (`systemctl list-dependencies NetworkManager` shows it under Wants, not Requires).
3. The helper as root: `O_NOFOLLOW`, writes through `/proc/self/fd/<n>/<name>` inside its
   `ReadWritePaths` sandbox, keyfiles landing 0600 and loading (`nmcli connection load`).
4. The gatekeeper adopted on its own kept rules shows **no drift** (nft 1.0.9's JSON against
   `body_agrees`), and a rule edited by hand shows drift.
5. The ways fixer's list (uplink handovers, the two-step pool, the routed home network, arrival
   marks, WireGuard's road map, CAKE `overhead 38`, Tailscale through a WireGuard handover) and
   the names fixer's list (dnsmasq 2.90 taking every shared file, `dnssec` below cache 150,
   `listen-address` stopping a second network, chrony's comment line, `iw phy set txpower limit`,
   hostapd's RADIUS lines, forced DNS's IPv6 reject), both in their records.
6. `ether saddr` road marks for a device on `br-wick`, both families; `dhcp-send-hostname=false`
   in a written profile and no host name in the provider's DHCP log.
