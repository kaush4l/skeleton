# Round 2 fixes: jobs

Fixer: jobs (worktree `wick-router-f5`, branch `dev/fix-5`, from `7d10f4e`). Findings are in
`round2-code.md` (CD), `round2-networking.md` (NW), `round2-security-whitebox.md` (WB2),
`round2-ui.md` (UI) and `round2-docs-process.md` (DP). No private value is repeated here.

## 1. Findings

| ID | Status | Where | Tests |
|---|---|---|---|
| CD-04 | **Fixed** for the seam; name lookup's part handed over (section 4) | `core/src/job.rs:157` `Way::PARAMETERS`, `:162` `Way::tuning`, `in_use` contract above them; `packages/router/src/concept.rs` `Kept::fields`/`propose`/`load_own` (way parameters drawn, taken, checked, rated high), `adopt` (`:587`, looks through every way; several claimers named on the page), `Standing` (`:353`). Proof on a real two-way job: `jobs/wireless_network/hostapd.rs:86` (`PARAMETERS`: most devices, beacon interval, DTIM period moved off the job, which NetworkManager's hotspot never used), `jobs/wireless_network/mod.rs:265` (`check_file` says where an older file's values go) | `concept::tests::a_ways_own_parameter_is_drawn_taken_checked_and_rated_like_the_jobs`, `two_ways_that_both_say_they_run_are_named_on_the_page_and_the_first_is_used`, `on_the_recorded_board_at_most_one_way_of_each_job_says_it_runs`; `hostapd::tests::the_radios_numbers_are_the_hostapd_ways_own_not_the_jobs`, `a_settings_file_from_before_with_the_numbers_in_the_jobs_part_says_where_they_go`, `parameters_reach_the_file`; `nm_hotspot::tests::the_hostapd_ways_numbers_are_not_on_this_ways_form` |
| CD-05 | **Fixed** (one story: no switch anywhere) | `concept.rs:397` `NO_SWITCH` (one sentence for form, loader, guide); `:431` `without_way_choice` (a typed `way` naming another way is refused; naming the way in use is ignored); `:621` `load` (another way refused once the way is known: keep, restore; its `way_settings` not fitting says the file was switched by hand); `:446` `check_standing` (first look after a start-time load: another way running means a page note and every proposal refused); `:487` `way_note` (also: the named way cannot run here, with what it needs) | `concept::tests::switching_ways_is_refused_until_handover_plans_exist`, `a_file_naming_another_way_is_refused_once_the_way_is_known`, `at_start_a_hand_edited_way_is_checked_against_the_machine_and_nothing_is_planned`, `a_hand_edited_way_whose_own_settings_belong_to_another_way_is_refused_at_load_with_the_reason`, `a_hand_edited_way_is_used_when_no_other_way_runs`, `a_named_way_that_cannot_run_here_says_what_it_needs`. Also checked on the running simulated server (port 8235): a hand-edited `"way"` is refused at start with the reason, and without `way_settings` the page names the running way and plans nothing |
| UI-09 | **Fixed** | `concept.rs` `Held::fields` (no Way choice on any form); manuals: `### Way` in `wireless-network.md`, `address-pool.md`, `uplink.md`, `usage.md`, `traffic-shaping.md` | `concept::tests::the_form_offers_no_way_choice_and_naming_the_way_in_use_changes_nothing`; server smoke test: the wireless page has no `way` field, `POST way=nm-hotspot` shows the plain refusal |
| CD-03 | **Partly fixed** (every site in this fixer's files; the rest handed over) | `programs/hostname.rs` (router names), `programs/wpa.rs` (WPA passphrase), `programs/nmcli.rs:30,39` (`HOME_PROFILE`, `HOME_BRIDGE`, `is_safe_profile_name`), `programs/nft.rs:97` (`DOORS`, door forwarding's table, read by hosting), `programs/dnsmasq.rs:81-105` (the pool's fixed-address files, name lookup's two files, `HOME_ARPA`). Hosting and the uplink import no job now. Two thin re-exports stay only for files others own: `jobs/address_pool/mod.rs` `router_names` (name lookup), `jobs/uplink/cable.rs` `wifi_safe_name` (load balancing) | `programs::dnsmasq::tests::name_lookups_files_and_domain_are_the_ones_named_here` (ties name lookup's copies until it switches), `programs::hostname::tests::*`, `programs::nmcli::tests::a_safe_profile_name_can_never_be_an_option_or_a_path` |
| CD-06 | **Partly fixed** (this fixer's files) | `core/src/job.rs:490` `Changes::lines`, used by access rules, address pool, blocklist, door forwarding, hosting, road map, road rules; `core/src/plan.rs:34,40` `ECHO_MOST`, `shown`, used in `job.rs`, `clock.rs`, `address_plan.rs`, `programs/{curl,ss}.rs`, road rules, blocklist, diagnostics, hosting, uplink (each other cap named, with why); `"wick-lan"`/`"br-wick"` one constant each (`programs/nmcli.rs`), used by `programs/dnsmasq.rs`, the home network, the address pool's dnsmasq way, usage | existing list-field tests of those seven jobs (e.g. `access_rules::tests::badly_written_rules_say_what_is_wrong`) |
| CD-10 | **Fixed** | `.cargo/config.toml.backup-drive` removed from the repository (nothing read it). The same path is still in a comment in `.gitignore:1-2` (section 4) | — |
| NW-03 | **Fixed** | `clock.rs:241` `UtcOffset`, `:316` `week_spans` (cut at the end of a day on the router's clock, on UTC and on the kernel's day clock); `programs/date.rs` `date +%z`; `jobs/access_rules/mod.rs:153` `nft_pieces(Clocks)`, `:273` `clocks` (UTC router: nothing asked; otherwise the offset, and the battery clock's `LocalRTC` picks the kernel's day clock); `nftables.rs:83` (second-round look). Without the offset, time windows are refused, "always" rules still work | `clock::tests::a_window_matches_exactly_its_own_minutes_in_every_zone_and_on_either_kernel_clock` (every minute of a week; 10 zones incl. -03:30, +05:30, +05:45, +12:45, -12:00, +14:00; both day clocks; 7 windows; simulates nft's conversion and the kernel's match), `in_new_york_a_school_night_window_is_judged_on_the_next_utc_days`, `an_offset_reads_as_date_prints_it`; `access_rules::nftables::tests::in_new_york_a_school_night_rule_is_loaded_on_the_next_utc_days`, `half_hour_zones_cut_a_window_where_utc_midnight_falls`, `a_battery_clock_on_local_time_makes_the_kernel_judge_local_days`, `a_zone_whose_offset_cannot_be_read_refuses_time_windows_but_not_always`; `access_rules::tests::west_of_utc_a_window_is_written_on_the_days_the_kernel_judges` |
| NW-04 | **Fixed** | `programs/dnsmasq.rs:81-95` (the three files the pool may leave), `:361` `fixed_addresses` (the one reader), used by `jobs/address_pool/{nm_shared,dnsmasq}.rs`, `jobs/door_forwarding/nftables.rs`, `jobs/home_network/nm_bridge.rs` | `door_forwarding::nftables::tests::a_fixed_address_the_pool_just_kept_is_one_a_door_may_point_at` and `home_network::nm_bridge::tests::a_new_address_that_would_strand_a_fixed_address_the_pool_just_kept_is_refused` (each runs the pool's plan on the simulated board, then looks with the other job); `programs::dnsmasq::tests::fixed_addresses_read_from_every_kind_of_file_the_pool_leaves` |
| NW-07 | **Partly fixed** | `programs/iw.rs:52,226` (`iw phy` reader: channels with disabled / no IR / radar, and radar detect widths); `jobs/wireless_network/mod.rs:279` `radio_rules`, `:480` `check_radio` (both ways); `hostapd.rs:407` `ieee80211h=1` on radar channels. **Not done:** `ht_capab`/`vht_capab` stay the board's template, because `iw phy` was never recorded on the board and a wrong guess would stop the radio (section 4) | `programs::iw::tests::a_radio_lists_its_channels_their_limits_and_its_radar_widths`, `older_iw_writes_whole_megahertz_and_passive_scan`; `hostapd::tests::a_radar_channel_needs_a_radio_that_can_listen_for_radar`, `a_channel_the_radio_lists_as_disabled_is_refused` |
| NW-12 | **Fixed** | `jobs/usage/nft_counters.rs:48` `COUNT_PRIORITY = "filter + 10"` | `usage::nft_counters::tests::counting_devices_loads_four_counting_sets_and_one_chain` |
| NW-13 | **Fixed** (the drop-in, like A24, to verify on the board) | `jobs/blocklist/mod.rs:135` `Matches` per catalogue list; `dnsmasq_hosts.rs:64` `WILDCARD_FILE`, `:434` `blocked_below` (`local=/<name>/` lines, a home-network restart, high impact; a wildcard name covering the router's needs or an allowed name is left out) | `blocklist::dnsmasq_hosts::tests::a_wildcard_list_blocks_each_name_and_everything_under_it_and_restarts_the_home_network`, `wildcard_names_already_in_place_restart_nothing` |
| WB2-15 | **Partly fixed** | G-02: `nm_hotspot.rs:43,278` PMF required (`pmf 3`) with SAE; hostapd already wrote `ieee80211w=2`, `sae_pwe=2`, `sae_require_mfp=1`. G-03: `mod.rs` security choices no longer say "recommended", name the downgrade; `hostapd.rs:463` `transition_disable=0x01` with WPA3 only. G-08: `hostapd.rs:446` `wpa_disable_eapol_key_retries` as the hostapd way's own advanced switch (off by default, as OpenWrt); `programs/hostapd.rs:47,57` `hostapd_cli -v` and `FIXED_SINCE` 2.10; `hostapd.rs:350` names an older hostapd on the page and refuses WPA3 with it. **Not done:** a kernel and driver version check (only documented in the wireless guide: distribution kernels carry the fixes as backports, so a version number would mislead) | `hostapd::tests::wpa3_only_requires_protected_frames_and_tells_devices_never_to_fall_back`, `the_key_reinstallation_workaround_is_this_ways_own_advanced_switch`, `an_old_hostapd_is_named_on_the_page_and_refused_for_wpa3`; `nm_hotspot::tests::wpa3_requires_protected_management_frames_and_wpa2_keeps_the_profiles_own`; `programs::hostapd::tests::the_version_is_read_from_its_first_line` |
| WB2-20 | **Partly fixed** | `scripts/sanitize-fixtures.py` (`--host-name`); the host name is gone from this fixer's source files (`programs/tailscale.rs` reads it from the fixture; the address pool's and hosting's tests use `wick-board`). The fixtures still hold it: three test lines owned by others read it (section 4) | `programs::private_values::the_boards_host_name_is_a_stand_in` (**ignored** until those lines change; its reason says so) |
| DP-11 | **Fixed** | `scripts/sanitize-fixtures.py` (report first, `--write` to change; MACs, MAC-made interface names, UUIDs, the Tailscale network by shape; host name; a private file kept outside the repo; lists global and e-mail addresses for a person); the 12 real NetworkManager connection ids replaced; `packages/router/fixtures/README.md` (table rows for ids and host name, how to run it, the two public services named on purpose, `iw-phy.txt` listed as synthetic) | `programs::private_values::every_hardware_address_is_a_stand_in`, `every_connection_id_is_a_stand_in`, `no_address_on_the_internet_but_public_services`, `no_e_mail_address_and_no_real_tailscale_network` (each checked by planting a value of each kind in a scratch fixture: all four failed, as they should) |

Counts: fixed 9 (CD-05, UI-09, CD-10, NW-03, NW-04, NW-12, NW-13, DP-11, CD-04's seam), partly
fixed 5 (CD-03, CD-06, NW-07, WB2-15, WB2-20), not fixed 0.

## 2. Decisions to record

1. **A way may have numbers of its own.** `Way::PARAMETERS` (data, like the rest of the
   declaration) and `Way::tuning` (where its `Own` keeps the values). The concept draws them
   under "Advanced details" after the job's, takes them, refuses a hand-edited file with one
   out of range, and rates a change to one as high impact. Stored in `way_settings`. A new
   way is then one file plus one `.way(...)`, with its own numbers. Extends A14 and A15.
   Code: `core/src/job.rs` (`Way::PARAMETERS`), `packages/router/src/concept.rs` (`Kept`);
   first user `jobs/wireless_network/hostapd.rs`.
2. **One way does a job; switching is not offered (O6 until handover plans exist).** The
   form has no way choice; a typed `way` naming another way is refused; a settings file
   naming another way is refused when loaded while wickd runs (keep, restore), and one whose
   `way_settings` do not fit says it was switched by hand. At start, the first look checks
   the file's way against the machine: if another way is running, the page says so and
   every proposal is refused until the file names the running way. Why: a hand edit used to
   switch with no handover (CD-05), and the form offered a choice it always refused (UI-09).
   Code: `concept.rs` (`NO_SWITCH`, `Standing`, `check_standing`, `way_note`).
3. **`Way::in_use` is a positive claim, and at most one way claims a job.** Adoption looks
   through every available way; when several claim the job, the first listed is used and the
   page says so; a test checks the recorded board. Why: an `in_use` that means "the other
   way is not running" blocks a third way (CD-04). Code: `core/src/job.rs` (contract),
   `concept.rs` (`adopt`, `Standing::Crowded`).
4. **What one job leaves on the machine for another is named once, in `programs/`.** The
   file and its reader live beside the program that reads it (`programs/dnsmasq.rs`: the
   pool's fixed-address files and `fixed_addresses`; name lookup's files and `home.arpa`;
   `programs/nft.rs`: `DOORS`; `programs/hostname.rs`; shared types in `programs/wpa.rs`,
   `programs/nmcli.rs`). Jobs never import jobs. Extends A23. Why: NW-04 and CD-03.
5. **Time windows are written for the clocks the kernel uses.** nftables' `meta day` is judged
   on the kernel's day clock (UTC unless the battery clock keeps local time) and `meta hour`
   in UTC, which nft converts from the router's clock at load. Access rules ask `date +%z`
   when the zone is not UTC and write each window cut at every midnight of the three clocks
   (`clock::week_spans`). After a daylight-saving change the rules are an hour off until
   applied again (said in the plan). Why: NW-03.
6. **Wildcard blocklists use a dnsmasq drop-in with a restart.** A list whose names cover
   everything under them is written as `local=/<name>/` lines in
   `/etc/NetworkManager/dnsmasq-shared.d/wick-blocklist.conf`; a change restarts the home
   network (high impact); exact-name lists stay in the hosts folder (low impact). Amends
   A24's list of files (to verify on the board with it). Why: NW-13.
7. **Fixtures are cleaned by a script and checked by shape.** `scripts/sanitize-fixtures.py`
   (standard library, report first) and the test `programs::private_values`, which never
   needs a private value written down. Why: WB2-20, DP-11.

## 3. Glossary rows

| Plain word | Expert term | Meaning |
|---|---|---|
| **way parameter** | way-level tuning (`Way::PARAMETERS`) | A number only one way is tuned by (how many devices hostapd lets join); shown under "Advanced details" while that way is in use, kept in `way_settings`. |
| **way note** | — | The sentence a job's page shows first when something about its way needs the owner: the settings file names a way that is not the one running, two ways say they run, or the named way cannot run here. |
| **wildcard list** | wildcard blocklist (OISD `domainswild2`, Hagezi `wildcard`) | A blocklist whose every name blocks itself and every name under it; written as `local=/name/` in a dnsmasq drop-in, so changing it restarts the home network. |
| **day clock** | the kernel's weekday clock (`sys_tz`) | The clock the kernel judges a time rule's day on: UTC, unless the battery clock keeps local time. |
| **radar channel** | DFS channel (802.11h) | A 5 GHz channel shared with radar (52 to 144): the access point must listen first and leave when it hears radar, which only some radios can do. |
| **stand-in** | sanitized fixture value | A harmless value put in a recording in place of a private one (`02:00:00:00:00:NN`, `example.ts.net`). |

Proposed change to the **way** row: "... The way is the one found running at first start
(or the first that can run); the settings file records it, and switching ways is not
offered until handover plans exist."

## 4. Needs from others

| File | What | Why |
|---|---|---|
| `jobs/name_lookup/{mod,upstream,resolved_dot}.rs` (firewall fixer) | Move what both ways share (`dnsmasq_looks`, `see_dnsmasq`, `drop_in_text`, `dnsmasq_steps`) into a file the ways import (`name_lookup/dnsmasq_common.rs`), and replace the `Forward` enum with what each way hands that code (the upstream lines it wants: plain `server=` lines, or `server=127.0.0.53`), so a third way adds no variant; make `upstream::in_use` a positive claim (wick's name-lookup drop-in is there and forwards to plain servers), not `shared && !encrypted`; a way-only number goes in that way's `Way::PARAMETERS` | CD-04 items 2-4 for name lookup |
| `jobs/name_lookup/mod.rs` | Use `programs::dnsmasq::{NAME_LOOKUP_HOSTS, NAME_LOOKUP_DROP_IN, HOME_ARPA}` and `programs::hostname::{router_names, look, READ}`; then the jobs fixer drops the `router_names` re-export in `address_pool/mod.rs` and the tie test in `programs/dnsmasq.rs`. Line 698: the test's router name can be `wick-board` | CD-03, WB2-20 |
| `jobs/load_balancing/route_metric.rs:143` | Call `crate::programs::nmcli::is_safe_profile_name`; then the alias in `uplink/cable.rs` goes. Also: `in_use` (`:194`) as a positive claim; NetworkManager words out of the job's `Seen` and form; `upstream_of` in a shared file | CD-03, CD-04 |
| `jobs/tunnel/mod.rs:55` | `MOST_PEERS` as the WireGuard way's `Way::PARAMETERS` | CD-04 item 1 |
| `jobs/system/systemd.rs:291,320,393`, `jobs/tunnel/tailscale.rs:475` | Stop naming the board's real host name: read it from `programs::fixture("hostname.txt")` (as `programs/tailscale.rs` now does) or expect `wick-board`. Then run `python3 -I scripts/sanitize-fixtures.py --host-name wick-board --write packages/router/fixtures/board` and remove the `#[ignore]` from `the_boards_host_name_is_a_stand_in` | WB2-20 |
| `jobs/system/mod.rs:611,659`, `docs/manual/system.md:164` | The same host name in literals: use `wick-board` | WB2-20, DP-11 |
| `.gitignore:1-2` | The comment names the same machine-local path the removed file held: drop it | CD-10 |
| `jobs/{gatekeeper,health_checks,load_balancing,name_lookup,schedules,software,tunnel}` | The remaining "Line {}:" loops (9) to `Changes::lines` | CD-06 |
| `net.rs:159,207,355`, `jobs/{schedules,tunnel,system,backup,health_checks}`, `jobs/devices/mod.rs:161` `safe_name` (and its users in `admin_access`, `health_checks`, `server/src/account.rs`) | Use `wick_core::plan::shown` with `ECHO_MOST` or a named cap | CD-06, CD-03 |
| `jobs/ipv6/nm_dnsmasq.rs:47`; `jobs/gatekeeper/mod.rs:615`, `jobs/address_sharing/wick_table.rs:104`, `jobs/admin_access/mod.rs:76` | `programs::nmcli::HOME_PROFILE` / `HOME_BRIDGE` instead of the literals | CD-06 |
| `simulated.rs` `RECORDED` | Answer `iw phy` and `hostapd_cli -v` once they are recorded on the board (then `iw-phy.txt` stops being synthetic, and the capability strings can be read from it: NW-07's last part). Until then the simulated wireless page says hostapd's version could not be read, and radar channels are refused there | NW-07, WB2-15 |
| `core/src/screen.rs` `ways_card` (UI fixer) | One sentence under the ways: "Switching ways is not written yet; the way is the one found running at first start" | UI-09 polish |
| `docs/writing-a-job.md` | Section 2: a new way may bring numbers of its own (`Way::PARAMETERS`, `Way::tuning`); `in_use` must be a positive claim. Section 15.5: files one job leaves for another are named in `programs/`. Section 15.9: replace with decision 2 above (there is no Way field and no `### Way` heading is needed) | CD-04, CD-05 |
| `docs/manual/{name-lookup,tunnel,schedules,backup,address-sharing}.md` | Their `### Way` sections describe a form field that is gone: reword as in `wireless-network.md` | UI-09 |
| `docs/architecture.md` (integrator) | Decisions 1-7; O6 now reads "not offered until handover plans exist" | — |

## 5. Gates

All on the last commit:

```
cargo fmt --all --check                                         ok
cargo clippy --workspace --all-targets -- -D warnings            ok
cargo test --workspace                                           ok: core 71, router 751 (+1 ignored, above), wickd 108
cargo build --release -p wickd --target aarch64-unknown-linux-musl   ok
```

- musl binary: **4,572,368 bytes before** (measured at `7d10f4e` in this worktree), **4,699,512
  bytes after** (+127,144 bytes, +2.8%). The growth is the new readers (`iw phy`, `hostapd_cli -v`,
  `date +%z`), the window splitting, the wildcard blocklist and the longer built-in manual
  chapters; per-way tuning code is compiled only for ways that declare parameters.
- Idle RSS (macOS, release, simulated machine, port 8235): 5.9 MB after start, 11.0 MB idle
  after drawing the 19 job pages the overview links, in all three layouts (A20: 8.9 and 11.9
  MB). Every page answered 200.
- New crates: none. The sanitizer is a Python 3 standard-library script (run with
  `python3 -I`), not part of the build.
