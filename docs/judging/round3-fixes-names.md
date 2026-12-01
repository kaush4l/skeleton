# Round 3 fixes: names (DNS, DHCP, IPv6, time, Wi-Fi)

Fixer: names (worktree `wick-router-r3`, branch `dev/fix3-3`, from `c9f4f3d`). Findings are in
`round3-networking.md` (NW3), `round3-security-whitebox.md` (WB3) and `round3-code-docs.md`
(CD3). No private value is repeated here. Nothing ran on the board; every claim about what
dnsmasq 2.90, hostapd 2.10, chrony, NetworkManager 1.46 or the kernel accepts is from their
documentation or source and is listed in section 6 to confirm there.

## 1. Findings

| ID | Status | Where | Tests |
|---|---|---|---|
| NW3-05 (High) | **Fixed** | `jobs/time_server/chrony.rs:167` `drop_in_text` (the network's name on a comment line of its own above each `allow`); `programs/chrony.rs:61` `allowed` (reads `allow <subnet>` exactly as chronyd does: comments only as whole lines starting `!;#%`, nothing after the subnet), `:82` `file_problems` (what chronyd would refuse); `docs/manual/time-server.md` | `time_server::chrony::tests::the_written_file_is_one_chronyd_takes_and_the_address_pool_reads_back_as_served`, `an_older_file_with_comments_after_the_subnet_is_written_again`, `serving_writes_one_allow_line_per_home_subnet_and_restarts_chrony`; `programs::chrony::tests::an_allow_line_with_a_comment_after_it_is_neither_served_nor_taken_by_chronyd` |
| NW3-03 (High) | **Fixed** by refusal (IPv6 on every network is not built) | `jobs/ipv6/mod.rs:427` `other_networks_problem` (IPv6 refused while a `wick-net-*` network is shared, or while the profile list cannot be read; off always allowed), page warning when both run; `jobs/ipv6/nm_dnsmasq.rs:267` the DNS option carries `tag:br-wick`, `:444` turning IPv6 off restarts every other shared network the old drop-in may have stopped; `programs/dnsmasq.rs:433` `OtherNetwork`, `:457` `see_other_networks`, `:481`/`:492` `restart_every_network`/`restart_networks`; the proof: `programs/dnsmasq_conf.rs:151` `network_problems`; `docs/manual/ipv6.md` | `ipv6::nm_dnsmasq::tests::ipv6_is_refused_while_another_network_shares_the_folder_and_off_is_always_allowed`, `the_page_warns_when_ipv6_runs_beside_another_shared_network`, `turning_ipv6_off_beside_another_network_restarts_that_network_too`, `with_a_local_prefix_names_are_answered_and_announced_over_ipv6_too`; `programs::dnsmasq_conf::tests::with_only_the_home_network_every_file_in_the_shared_folder_is_one_its_dnsmasq_takes`, `with_a_guest_network_each_networks_dnsmasq_takes_every_file_and_ipv6_is_why_it_is_refused`, `one_network_cannot_listen_on_another_networks_address` |
| NW3-07 | **Fixed** | `jobs/name_lookup/upstream.rs:142` `DNSSEC_LEAST_CACHE`, `:147` `cache_problem` (DNSSEC with fewer than 150 names refused, the plain way: the DoT way's DNSSEC is resolved's); help and `docs/manual/name-lookup.md` | `name_lookup::upstream::tests::dnssec_with_fewer_than_150_names_remembered_is_refused_before_it_could_stop_dnsmasq`; `programs::dnsmasq_conf::tests::a_dhcp_option_or_range_must_name_its_network_and_once_options_appear_once` (the checker's own rule) |
| NW3-09 | **Fixed** | `jobs/name_lookup/forced.rs:93` `table_text` (every inside bridge; IPv4 turned around; IPv6 port 53 to other servers refused in `forward`, so devices ask again over IPv4), `:135` `inside_bridges`, `:154` `problems` (waits while the other networks cannot be read); page text and `docs/manual/name-lookup.md` say what a port cannot catch (DoH on 443, DoT/DoQ on 853 without its switch, a VPN) | `name_lookup::forced::tests::forced_dns_covers_every_home_network_and_refuses_ipv6_questions_to_other_servers`; `name_lookup::upstream::tests::forced_dns_covers_the_guest_network_too`, `forced_dns_loads_its_own_table_for_the_home_bridge_and_tells_firefox` |
| CD3-14 | **Fixed** (with NW3-09) | as NW3-09; the field's help and the checks card now say "every home network (the guest network too)" | as NW3-09 |
| NW3-11 | **Partly fixed** | Fixed: a change to name lookup's drop-in now restarts every active shared network, so the guest's dnsmasq gets the new servers, DNSSEC and protection (`jobs/name_lookup/dnsmasq_common.rs:431`); the same for the blocklist's wildcard drop-in (`jobs/blocklist/dnsmasq_hosts.rs:431`). Not fixed: guests can still look up home names. NetworkManager gives every shared dnsmasq one folder and dnsmasq has no per-network view, so it cannot be done in shared mode; said on both pages and guides (`jobs/guest_network/mod.rs:389` `GUEST_NAMES`; name lookup's Local names card when another network is shared); the guest wall still drops every connection to those addresses. Proposed decision 3 | `name_lookup::upstream::tests::a_changed_drop_in_restarts_the_guest_network_too_and_says_so`; `blocklist::dnsmasq_hosts::tests::a_wildcard_change_restarts_the_guest_network_too`; `programs::dnsmasq::tests::restarting_every_network_brings_each_profile_up_then_restarts_each_radio_once`, `the_other_shared_networks_are_found_with_their_bridges_and_access_points`; `guest_network::tests::the_page_says_guests_can_look_up_home_names_but_never_reach_them` |
| WB3-11 | **Fixed** | `jobs/name_lookup/mod.rs:253` `Settings::first` (a router never written for starts with `stop-dns-rebind` on, the resolver's routed domains such as `ts.net` let through), used by both ways' `adopt`; `dnsmasq_common.rs:118` `rebind-domain-ok=/<local domain>/...` (the local domain always first, not read back as an exception); `mod.rs:742` `rebinding_words` (the page says what it drops and that it is on by default); `docs/manual/name-lookup.md` | `name_lookup::upstream::tests::a_router_never_written_for_starts_with_rebinding_protection_on_and_tailscales_domain_let_through`; `name_lookup::tests::the_drop_in_reads_back_into_the_same_settings` |
| NW3-14 | **Fixed** | `jobs/wireless_network/hostapd.rs:159` `BEACON_INTERVAL.max` 10000 (cfg80211's ceiling), help and guide | `wireless_network::hostapd::tests::a_beacon_interval_above_the_kernels_10000_is_refused` |
| NW3-16 | **Fixed** | `programs/iw.rs:479` `SET_RADIO_POWER_LIMIT`, `:497` `set_radio_power` (`iw phy <phy> set txpower limit`); `jobs/wireless_network/hostapd.rs:592` `power_step` (on the radio, so the guest BSS and the interface hostapd makes again at each restart are covered; a kept cap is set again when any of the radio's access points is louder), `:623` `power_command` (the interface only when the radio's name is unread) | `wireless_network::hostapd::tests::a_power_cap_covers_the_guest_network_on_the_same_radio`, `a_power_cap_is_its_own_step_and_undo_lifts_it`, `a_kept_cap_is_set_again_only_when_the_radio_sends_louder` |
| NW3-20 | **Partly fixed** | `jobs/access_rules/nftables.rs:348` `networks_for_sites`, `:370` `sites_step`: only the network each named device was last seen on restarts (`ip -j neigh`; home when not seen); moving a line to another device or changing a window restarts nothing (the drop-in names sites and sets only); a guest device's sites now work at all (before, only the home dnsmasq read them); `:330` `nftset_problem` (sites wait for a dnsmasq built with `nftset`). Not fixed: a new site still restarts that device's network, because NetworkManager starts its dnsmasq only with the network. Proposed decision 3 | `access_rules::nftables::tests::sites_for_a_device_on_the_guest_network_restart_only_the_guest_network`, `moving_a_site_line_to_another_device_restarts_nothing`, `sites_wait_for_a_dnsmasq_built_with_nftset`, `sites_for_one_device_are_sets_dnsmasq_fills_and_a_reject_for_that_device_only` |
| NW3-22 | **Fixed** (a different secret or port per server, and RadSec, not built; said in the guide) | `jobs/wireless_network/hostapd.rs:871` `radius_lines`: `own_ip_addr` (the home bridge's address of the server's family; was 127.0.0.1), `nas_identifier` (the radio's address) without 802.11r, a second server (`radius_backup_server`), accounting (`radius_accounting`, port 1813, same secret); `from_file` reads both servers and accounting back; `:527` `SECRET_KEYS` (the RADIUS secret may appear on each of its own lines); `jobs/wireless_network/mod.rs:308` `Radius::backup`/`accounting`, fields, checks; `docs/manual/wireless-network.md` | `wireless_network::hostapd::tests::enterprise_security_names_the_router_and_can_ask_a_second_server_and_send_accounting`, `every_hostapd_file_written_is_taken_line_for_line_and_reads_back_into_its_settings` |
| NW3-23 | **Fixed** | `packages/router/layouts/tabs.json:433` (FreeRADIUS: only a RADIUS server on the router is not planned; Enterprise Wi-Fi is built), `:549` (port triggering's own reason; UPnP/PCP said to be not planned too). The layout is outside my listed folders: two strings changed because the brief gave me the finding | layout tests (`layout::tests::*`) |
| Every daemon file (brief) | **Done** for dnsmasq, hostapd, chrony | `programs/dnsmasq_conf.rs` (new: known options, a value exactly when taken, no trailing comment, once-only options once across the folder, `listen-address` only on its own network, DHCP options and ranges naming their network, DNSSEC cache); `programs/hostapd.rs:165` `file_problems`; `programs/chrony.rs:82` `file_problems`. Found and fixed beyond the findings: the IPv6 DNS option was untagged; access rules wrote `nftset` without asking whether dnsmasq has it; the blocklist's wildcard drop-in never reached the guest's dnsmasq | `programs::dnsmasq_conf::tests::*` (6), `programs::dnsmasq_conf::tests::every_hosts_file_reads_back_line_for_line`, `programs::hostapd::tests::a_hostapd_line_is_key_and_value_with_comments_on_their_own_lines`, `wireless_network::hostapd::tests::every_hostapd_file_written_is_taken_line_for_line_and_reads_back_into_its_settings` |

Counts: fixed 10 (NW3-05, NW3-03, NW3-07, NW3-09, CD3-14, WB3-11, NW3-14, NW3-16, NW3-22,
NW3-23), partly fixed 2 (NW3-11, NW3-20), not fixed 0.

## 2. Decisions to record

1. **One folder for every shared dnsmasq.** NetworkManager 1.46 gives each shared network's
   dnsmasq the same `--conf-dir`, so every line wick writes there is read by the home's, the
   guest's and each VLAN network's dnsmasq. Rule: a line wick writes there is either right for
   every network (names, servers, protection, blocklist, sets), or names its network
   (`tag:<bridge>`, `constructor:<bridge>`, `ra-param=<bridge>`); a line that cannot
   (`listen-address`) is written only while no other shared network exists, and the job
   refuses otherwise. A change to a file every network reads restarts every active shared
   network (profiles first, each radio once after). Checked by `programs/dnsmasq_conf.rs` in
   tests, one network at a time. Amends A24, A73. Code: `programs/dnsmasq.rs` `OtherNetwork`,
   `see_other_networks`, `restart_networks`; `programs/dnsmasq_conf.rs`.
2. **Every daemon file wick writes is checked line for line, and read back, in tests.**
   dnsmasq (`programs/dnsmasq_conf.rs`), hostapd (`programs/hostapd.rs` `file_problems`),
   chrony (`programs/chrony.rs` `file_problems`): a comment only on its own line; each line one
   the daemon takes; wick's reader gets back what was written. Extends rule 11 of
   `docs/writing-a-job.md` (check before writing) to what `--test` cannot see.
3. **(Proposed, not built) A dnsmasq of each network's own for DNS.** Per-network views (home
   names kept from guests, NW3-11), IPv6 on every network (NW3-03), and a site blocked without
   restarting a network (NW3-20) all need a dnsmasq wick starts per network with its own
   files, beside NetworkManager's (which would keep only the bridge and NAT). The address
   pool's `wick-dnsmasq@<bridge>` unit (A74) is the natural home: give it `port=53` and its own
   conf folder. Open until decided.
4. **Forced DNS covers every inside network and IPv6.** IPv4 turned around to the network's own
   dnsmasq; IPv6 to other servers refused (a redirect would pick an address dnsmasq is not known
   to answer on). Code: `jobs/name_lookup/forced.rs`.
5. **Rebinding protection on by default.** Adopted on for a router wick never wrote for, the
   resolver's routed domains let through, the local domain always let through by name. Code:
   `jobs/name_lookup/mod.rs` `Settings::first`.
6. **A Wi-Fi power cap is the radio's.** `iw phy <phy> set txpower limit`, so every BSS of the
   radio is covered, including the guest's made again at each hostapd restart. Code:
   `programs/iw.rs` `set_radio_power`.

## 3. Glossary rows

| Plain word | Expert term | Meaning |
|---|---|---|
| **shared folder** | NetworkManager's `dnsmasq-shared.d` (`--conf-dir`) | The one folder every network NetworkManager shares hands to its dnsmasq; a file there is read by the home's, the guest's and each other network's dnsmasq. |
| **other network** | additional shared bridge (`wick-net-<name>` on `br-<name>`) | A network the home network job made beside the home one (the guest's, a VLAN network's); found in the profile list. |
| **rebinding protection** | DNS rebinding protection (`stop-dns-rebind`) | Drops answers from the internet that point a name at an address inside a home; on by default. |
| **second RADIUS server** | RADIUS failover (a second `auth_server_addr`) | Asked when the first does not answer; same port and secret. |
| **accounting** | RADIUS accounting (RFC 2866) | The servers are told who joined, when they left and how much they sent. |

## 4. Needs from others

- **Home network job** (`jobs/home_network/nm_bridge.rs`): refuse adding a `wick-net-*` network
  while `/etc/NetworkManager/dnsmasq-shared.d/wick-ipv6.conf` holds a `listen-address=` line
  (read the file; A23), and say why (the new network's dnsmasq would stop). The IPv6 job
  refuses the other order; this closes NW3-03 both ways.
- **Address pool** (`jobs/address_pool/options.rs`, `nm_shared.rs`): run
  `programs::dnsmasq_conf::network_problems` over `wick-dhcp-options.conf` and
  `wick-no-pool-*.conf` in its tests for each network (its lines are tagged; the checker knows
  `dhcp-option`, `dhcp-ignore`, `dhcp-boot`). Option 42 now fires: chrony's `allow` lines read
  back (NW3-05); its test fixture (`nm_shared.rs:931`) already has the new form.
- **Hosting** (`jobs/hosting`): its hosts file in `hosts.d` is read by the guest's dnsmasq too
  (NW3-11); its page could say so, as name lookup's does.
- **Integrator**: `docs/parity.md` rows 36, 41, 84/111, 86, 87 and the port triggering and
  FreeRADIUS reasons mirror what changed here; in the wireless network's section (line 137)
  `beacon_interval` is now 15 to 10000, and (line 140) the power cap is `iw phy <phy> set txpower
  limit` and RADIUS accounting is built (a RADIUS server on the router still is not); `packages/router/layouts/tabs.json` was edited
  for NW3-23 (two strings), outside my listed folders.
- **Architecture/GLOSSARY** (integrator): decisions 1 to 6 and the rows above.

## 5. Gates

`scripts/check.sh` passed (exit 0) on the code of `c9193cd`; after it, one test was added
(NW3-14's) and fmt, clippy and the workspace tests were run again and pass.

- 0. rustc 1.100.0; 1. `cargo fmt --all --check`: clean; 2. `cargo clippy --workspace
  --all-targets -- -D warnings`: clean; 3. `cargo test --workspace --locked`: core 83, router
  1081 (1052 at `c9f4f3d`), server 202, all passing.
- 4. Board binary (`aarch64-unknown-linux-musl`, release): **6,685,416 bytes** (before:
  6,647,752; +37,664; budget 8,000,000).
- 5. Supply chain: not checked here (cargo-deny and cargo-audit are not installed; installs
  are not allowed). No crate was added.
- Idle RSS: not measured. A smoke run of the simulated server (`--machine simulated --dev`,
  127.0.0.1:8293, settings under the scratch folder `fix3-names`) answered 200 for name
  lookup, IPv6, wireless network, guest network, access rules, time server and blocklist, with
  the new page text; it was stopped by its PID.

## 6. To confirm on the board (observe mode first)

- dnsmasq 2.90 takes each file as wick writes it: `wick.conf`, `wick-name-lookup.conf`
  (`rebind-domain-ok=/home.arpa/ts.net/` with `stop-dns-rebind`), `wick-ipv6.conf` with
  `dhcp-option=tag:br-wick,option6:dns-server,[...]` (that the interface tag is set for
  router advertisements and DHCPv6, so RDNSS still names the router), `wick-blocklist.conf`,
  `wick-access.conf` (`nftset`), each with `dnsmasq --test` and by starting it.
- dnsmasq refuses to start with `dnssec` and `cache-size` below 150, after `--test` passes
  (the reason for NW3-07's refusal).
- NetworkManager 1.46 starts every shared network's dnsmasq with the same `--conf-dir`, and a
  second one stops on `listen-address=<br-wick's ULA>` (the reason for NW3-03's refusal).
- chronyd takes `# br-wick` then `allow 10.77.0.0/24`, and the address pool then adds option 42.
- `iw phy phy0 set txpower limit 1700` caps `wlp3s0-guest` too, and the guest interface hostapd
  makes at its next restart (`iw dev` shows both at 17 dBm); the board's driver takes a beacon
  interval of 10000 and refuses more.
- hostapd 2.10 takes `own_ip_addr`, `nas_identifier`, two `auth_server_addr` blocks and the
  `acct_server_*` lines; the RADIUS server sees the router's address as NAS-IP-Address.
- nft 1.0.9 takes `iifname { "br-wick", "br-guest" } meta nfproto ipv6 udp dport 53 reject` in
  `wick_names`' forward chain; a device whose IPv6 name server is refused asks again over IPv4.
- `nmcli connection up wick-lan`, `nmcli connection up wick-net-guest`, then one
  `systemctl restart hostapd@wlp3s0.service` puts both access points back in their bridges.
- A guest device's neighbour entry names `br-guest` (access rules restart only that network).
- With rebinding protection on and `ts.net` let through, Tailscale names still answer for home
  devices that ask the router.
