# Round 3 fixes: ways (handovers, the way out of shared mode, routing)

Fixer: **ways**, branch `dev/fix3-2` from `c9f4f3d`, worktree `wick-router-r2`. Findings
from `round3-code-docs.md` (CD3), `round3-ui.md` (UI3), `round3-networking.md` (NW3) and
`round3-security-whitebox.md` (WB3). Nothing here ran on the board; every test runs on the
recorded board (the simulated machine) or hand-written answers marked synthetic.

## 1. Findings

| ID | State | Where | Tests |
|---|---|---|---|
| CD3-01 | **Fixed** for every multi-way job of mine: the uplink (3 ways), the home network (new routed way), address sharing and traffic shaping now hand over, besides the tunnel, the address pool and name lookup. The seam itself: the form draws the new way's fields, a move that runs nothing is refused, a way not offered is named on the page with its reason (`Way::WHY_NO_HANDOVER`). The wireless network, usage, schedules and backup are not mine: their pages now say "not offered from this page: nobody has written the plan" (needs from others) | `core/src/job.rs:240` `WHY_NO_HANDOVER`; `packages/router/src/concept.rs:659` `beside_fields`, `:677` `not_offered_notes`, `:925` refusal; README | `concept::tests::a_handover_that_would_run_nothing_is_refused_unless_the_new_way_already_runs`, `the_form_draws_the_fields_of_the_way_beside_under_advanced_details_and_only_a_handover_reads_them`, `a_field_both_ways_have_starts_from_the_new_ways_value_unless_the_owner_changed_it`, `a_way_that_could_run_but_is_not_offered_is_named_on_the_page_with_the_reason` |
| NW3-06 | **Fixed**: cable, PPPoE and someone else's Wi-Fi hand over; a login or a Wi-Fi leaves by keeping its profile and password, `autoconnect no`, taken down; a cable leaves by keeping only the link, so a login runs on its port; PPPoE gets "Cable port of the line" (first Ethernet port that is not a phone) | `jobs/uplink/mod.rs:144` `park_profile`; `cable.rs:605` `stop`, `:635` `start`; `pppoe.rs:522`; `wifi_client.rs:431` | `uplink::handover_tests::*` (7 tests: offered with fields, Wi-Fi to a new login, apply and undo on the simulated board, whole form as a browser posts it, no cable plugged in, cable to login on its own port, login back to cable with IPv6, login to Wi-Fi) |
| UI3-02 | **Partly fixed**: PPPoE is chosen under Way with its fields on the same form; a choice that cannot work says why ("Plug the provider's cable into end0, enx020000000e70"). The old layouts still put "WAN Connection Type" on `uplink.addressing`: the layout files are not mine (needs from others), and the ways card's "available" badge is `core/src/screen.rs` (needs from others) | as NW3-06; `docs/manual/uplink.md` "The ways", "### Way" | as NW3-06 |
| UI3-01 | **Fixed**: the Tailscale → WireGuard switch is a real plan: WireGuard's fields are drawn beside, `start` refuses a tunnel left off, Tailscale's stop is one step that runs nothing and says it keeps running; WireGuard claims the job while its profile is up or wick's file is there and not parked, so after the switch the simulated board shows WireGuard (no "settings name WireGuard but Tailscale runs"), and a `phone new` end with its one-time config (the QR's text) is made there. The Tailscale safety test is extended: NetworkManager or `ip` cutting `tailscale0` off is caught, and every job's handover on the recorded board, the whole form posted, is checked | `jobs/tunnel/wireguard_nm.rs:853` `stop` (parked), `:865` `start`, `in_use`; `tailscale.rs:266` `stop` | `wireguard_nm::tests::choosing_wireguard_with_nothing_filled_in_or_turned_off_is_refused_with_what_to_do`, `after_the_switch_a_phone_and_its_one_time_config_can_be_made_on_the_simulated_board`, `a_tunnel_turned_off_is_still_this_ways_and_a_parked_one_is_not`; `way_in_tests::no_handover_of_any_job_on_the_recorded_board_stops_or_cuts_off_tailscale`, `the_check_catches_every_usual_way_of_stopping_tailscale_and_nothing_else` |
| CD3-03 | **Fixed**: the address pool's private seam (`Handover`, `HANDOVERS`, `kept_answers`) is gone; NetworkManager's stop silences its DHCP on the bridge and restarts it, the dnsmasq way's start writes its files with fixed addresses and leases carried and starts its unit; back, the dnsmasq way's stop turns its unit off and NetworkManager's start puts its files back (planned without the other dnsmasq). The dnsmasq way no longer declares `nmcli`, `hostapd`, the no-pool drop-in or NetworkManager's files; NetworkManager's no longer declares the pool unit. `handover.rs` is now `handover_tests.rs` | `jobs/address_pool/nm_shared.rs:415` `stop`, `:449` `start`; `dnsmasq.rs:308` `start`, `:352` `stop` | `address_pool::handover_tests::*` (5 tests, among them `neither_ways_declaration_names_the_others_commands_any_more` and apply and undo on the simulated board) |
| NW3-01 | **Partly fixed**: the way out exists. A second home-network way, `nm-routed` (`ipv4.method manual` on `wick-lan`, br-wick keeps 10.77.0.1/24 and its leases, IPv4 forwarding kept at boot by its own sysctl drop-in), refused until the pool's own dnsmasq runs on the bridge and a table other than NetworkManager's shares its network, both read from the machine. Address sharing hands over to wick's table. The home network page's card leads through the steps with each one's state; the door, Tailscale and WireGuard messages point there. What stays open: names on the routed bridge are answered by the pool's dnsmasq after its next plan (a gap the notice states), and Name lookup's own settings and the IPv6 job's dnsmasq announcements do not reach a routed bridge until those jobs have a way for it (needs from others) | `jobs/home_network/routed.rs`; `nm_bridge.rs:348` `method_step`, `:444` `shared_by_another_table`; `mod.rs:897` `leaving_card`; `address_sharing/nm_shared.rs:137`, `wick_table.rs:150` | `routed::tests::*` (3), `address_sharing::wick_table::tests::on_the_board_sharing_moves_to_wicks_table_in_one_plan_while_networkmanager_keeps_sharing`, `handing_back_unloads_wicks_table_but_never_while_networkmanager_shares_nothing` |
| NW3-04 | **Not fixed** (the file mode is decided in `linux.rs` from the secret list, and `core/src/plan.rs` has no owner-only mark: neither is mine). Needs from others, below | `jobs/uplink/port.rs` `vlan_path` | none |
| NW3-12 | **Fixed**: a home VLAN is refused on any port an uplink rides on: a default route in any table (a spare uplink), or under a PPPoE login or the provider's VLAN, followed down (`ppp0` on `end0.7` on `end0`) | `jobs/home_network/nm_bridge.rs:466` `uplink_ports`; `mod.rs:674`; `programs/nmcli.rs:202` `parse_parent` | `nm_bridge::tests::a_home_vlan_on_the_port_under_a_login_or_a_spare_uplink_is_refused`; `home_network::tests::a_vlan_needs_a_free_cable_port_and_a_network_that_exists` |
| NW3-08 | **Partly fixed**: road rules refuse an IPv4 rule from an address with "else block" while a home network holds a public IPv6 address, until an IPv6 rule to the same map holds the device too; the WireGuard way gets "Road map for the tunnel" (`route-table`, `never-default`, no automatic default route), so a provider end with `0.0.0.0/0` carries only what road rules send there. The gatekeeper's road marks still match by IPv4 address (not mine: needs from others) | `jobs/road_rules/mod.rs:395` `ipv6_leaks`; `tunnel/wireguard_nm.rs:338` `route_table` | `road_rules::tests::an_ipv4_kill_switch_is_refused_while_the_home_has_public_ipv6_unless_an_ipv6_rule_holds_it_too`; `wireguard_nm::tests::an_end_that_may_use_everything_in_a_road_map_of_its_own_needs_no_full_tunnel_switch_and_never_becomes_the_road_out` |
| NW3-10 | **Fixed** (to verify on the board): load balancing keeps its own table `inet wick_balance` (A22): a new conversation arriving through a listed uplink gets that uplink's number in its connection mark (bits `0xf0000000`), every packet of it from inside carries the number, and one `fwmark` rule per uplink (9009, 9010...) sends it to that uplink's table | `jobs/load_balancing/roads_back.rs:60`, `:185` `table_body`; `route_metric.rs` `arrival_marks` | `route_metric::tests::two_listed_uplinks_each_get_their_own_road_back_undone_exactly`, `roads_back::tests::putting_them_in_is_undone_exactly_and_what_is_there_already_runs_nothing` |
| NW3-21 | **Fixed** (said, not added): the plan and the guide say an outside address the uplink does not hold is reached only when the provider routes it here; wick adds no address and no proxy ARP | `jobs/address_sharing/wick_table.rs` `plan`; `docs/manual/address-sharing.md` | `wick_table::tests::an_outside_address_the_uplink_does_not_hold_is_said_to_need_a_routed_block` |
| WB3-10 | **Fixed**: a one-to-one address may not take the router's own uplink address, an address the pool only lends (read from its fixed-address files, A33), or an outside address on which door forwarding forwards doors on every address (read from the running `wick_doors`) | `jobs/address_sharing/mod.rs:403`, `:558` `doors_on_every_address` | `wick_table::tests::a_one_to_one_address_never_takes_the_routers_own_uplink_address_a_lent_address_or_forwarded_doors` |
| NW3-17 | **Partly fixed**: with the overhead left at 0 on an Ethernet line CAKE is told 38 bytes (its `ethernet` preset's), never `overhead 0`; the field's help and the guide give DOCSIS 18 and PPPoE-over-VDSL 30 and say priority labels sort uploads only. Presets as choices (`docsis`, `pppoe-ptm`) are not added | `jobs/traffic_shaping/cake.rs:247` `ETHERNET_OVERHEAD`; `mod.rs` `OVERHEAD`, priorities help | `cake::tests::shaping_both_ways_sets_the_upload_then_redirects_downloads_with_exact_undo` |
| CD3-09 | **Fixed**: each shaping way claims the job only from its own queue; whether its module is there is its check and the new `Way::runs_here`, which the concept uses on a first start; CAKE and HTB hand over (old queues off as if both speeds were 0, new ones on as if none were there) | `core/src/job.rs:188` `runs_here`; `concept.rs:387`, adopt; `traffic_shaping/mod.rs:534` `stop_steps`, `:544` `start_steps` | `cake::tests::a_kernel_without_cake_starts_on_htb_and_each_way_claims_only_its_own_queue`, `cakes_queues_hand_over_to_htb_in_one_plan_cake_off_then_htb_on_with_exact_undo` |
| CD3-13 | **Partly fixed** in my files: `home_network::NetworkName` is `HomeNetworkName`; the uplink's `NetworkName` is `KeyfileSsid`, documented as the same idea as the wireless network's `Ssid`. One shared SSID type in `net.rs` is not mine (needs from others) | `jobs/home_network/mod.rs:141`; `jobs/uplink/wifi_client.rs:153` | existing tests, renamed types |

Counts: fixed 9 (CD3-01, NW3-06, UI3-01, CD3-03, NW3-12, NW3-10, NW3-21, WB3-10, CD3-09),
partly fixed 5 (UI3-02, NW3-01, NW3-08, NW3-17, CD3-13), not fixed 1 (NW3-04).

### What must be confirmed on the board (observe mode first, then apply)

1. **Uplink handovers** (NetworkManager 1.46): a cable profile with `ipv4.method disabled` and
   `ipv6.method disabled` comes up at once and PPPoE with `pppoe.parent=end0` logs in on top of
   it; `nmcli connection modify <p> connection.autoconnect no` then `down` keeps the password in
   the profile; undo's `up` brings the hotel Wi-Fi back within the join time.
2. **Address pool, two steps**: the gap between NetworkManager's stop and dnsmasq's start is a
   second or so; unicast renewals reach `wick-dnsmasq@br-wick` (the old A74 items stay).
3. **Routed home network**: `ipv4.method manual` on the active `wick-lan` removes
   `table ip nm-shared-br-wick` and NetworkManager's dnsmasq for br-wick, keeps hostapd's radio
   after its restart, and leaves `net.ipv4.ip_forward` at 1 (the drop-in keeps it at boot); the
   pool's dnsmasq then starts on port 53 after its next plan; a door to 10.77.0.x opens.
4. **Arrival marks**: nft 1.0.9 takes `ct mark set ct mark & 0x0fffffff | 0x20000000` and
   `meta mark set ct mark & 0xf0000000` at `mangle - 5`; `conntrack -L` shows the mark on a
   door's conversation on the spare uplink and the reply leaves through it; Docker's and
   Tailscale's tables keep the bits.
5. **WireGuard road map**: NetworkManager 1.46 honours `ipv4.route-table`, `never-default` and
   `wireguard.ip4-auto-default-route=false` (no fwmark rules of its own); the parked first line
   does not stop NetworkManager loading the profile.
6. **CAKE** accepts `overhead 38 noatm` on the board's kernel.
7. **Tailscale** keeps running and reachable through a WireGuard handover (observe the plan's
   commands: none touches it).

## 2. Decisions to record (proposed)

| Title | Decision | Why | Code |
|---|---|---|---|
| Every job with two ways hands over, or says why (amends A31, A67) | A job with two ways or more offers moving between them through the one seam; a way that cannot be moved to safely says why in `Way::WHY_NO_HANDOVER`, and the page names every way that could run but is not offered, with the reason | A way chosen only at first start is a dead end for the owner; the owner's "dynamism" bar (CD3-01) | `core/src/job.rs` `WHY_NO_HANDOVER`; `concept.rs` `not_offered_notes` |
| The form carries the new way's fields; a move that runs nothing is refused | The concept draws each way beside's own fields (Advanced details, "Only for <way>"), reads them only with a handover, keeps a value left as drawn out of the new way's settings, and refuses a handover whose stop and start run no command unless the new way already does the job | "nothing to run" plans that only renamed the way left pages stuck (UI3-01) | `concept.rs` `beside_fields`, `propose` |
| Each half of a handover changes only its own way's things (amends A67, A74) | The old way's stop and the new way's start each run, undo and recover under their own declaration; no way's `changes` hold another way's commands; a move that needs both sides is two steps with the gap said | Least reach: the dnsmasq way could restart the bridge in any plan (CD3-03) | `address_pool/nm_shared.rs`, `dnsmasq.rs` |
| `Way::runs_here`: availability beyond needs (amends A32) | A way may say it cannot do the job on this machine from what it saw (a kernel module); a first start adopts the first available way that can; `in_use` stays a positive claim about the way's own work | HTB's `in_use` encoded "CAKE cannot run" (CD3-09) | `core/src/job.rs` `runs_here`; `concept.rs` `adopt` |
| The way out of shared mode (amends A72) | The home network's routed way (`ipv4.method manual` on `wick-lan`) after the address pool lends with its own dnsmasq and address sharing runs wick's table, each its own handover checked by machine facts; the routed way keeps IPv4 forwarding at boot (`/etc/sysctl.d/90-wick-home-routed.conf`) | Doors, the DMZ, one-to-one NAT and tunnels to home need it (NW3-01) | `jobs/home_network/routed.rs` |
| Arrival marks (amends A22's own tables, A84's marks) | Load balancing's own table `inet wick_balance` marks each conversation with the uplink it arrived by (`ct mark`, bits `0xf0000000`) and copies it to the packet on replies; `fwmark` rules at the source rules' number + 8 | Replies to doors on a spare uplink (NW3-10) | `jobs/load_balancing/roads_back.rs` |
| A tunnel in a road map of its own | WireGuard's `route_table` 1 to 252 (not 52): routes only there, never default; an end that may use everything then needs no full-tunnel switch | Per-device VPN without making the tunnel the router's road (NW3-08) | `jobs/tunnel/wireguard_nm.rs` |
| WireGuard claims the job by its own profile | Up, or wick's file there and not parked; a handover away parks it (first line) | A Tailscale that keeps running must never take the job back (UI3-01) | `wireguard_nm.rs` `in_use`, `PARKED` |
| One-to-one guards | Never the router's uplink address, only a fixed address inside, never an address door forwarding forwards on | WB3-10 | `address_sharing/mod.rs` `check_rewrites` |
| CAKE's Ethernet overhead | 0 on Ethernet means 38 bytes | NW3-17 | `traffic_shaping/cake.rs` `ETHERNET_OVERHEAD` |

## 3. Glossary rows to add

| Plain word | Expert term | Meaning |
|---|---|---|
| **way beside** | handover target | A way the active one may hand the job to; the form shows its own fields, marked "Only for ..." |
| **routed home network** | LAN bridge with `ipv4.method manual` (not NetworkManager shared mode) | The home bridge with its address and nothing of NetworkManager's on top: wick's pool lends, wick's table shares, and nothing turns new connections away but the gatekeeper |
| **parked tunnel** | WireGuard profile kept with `autoconnect=false` | A WireGuard profile kept only for its keys after a handover to Tailscale; its first line says so |
| **arrival mark** | per-WAN connection mark (`ct mark`, mwan3-style) | The number of the uplink a conversation arrived by, kept with the conversation so its replies leave the same way |
| **tunnel's own road map** | WireGuard `route-table` with `never-default` | A road map only the tunnel's routes are in, used only by traffic a road rule sends there |
| **can run here** | way availability (`Way::runs_here`) | A way that is installed but cannot do the job on this machine (no kernel module) is not adopted on a first start while another can |

## 4. Needs from others

| File | What | Why |
|---|---|---|
| `packages/router/src/linux.rs` (and `simulated.rs`, `server/src/helper.rs`), or `core/src/plan.rs` | Write every file under `/etc/NetworkManager/system-connections/` with mode 0600, decided by the folder (the judge's fix), or add `Command::write_file(..).owner_only()` honoured by the machines and the helper; the applier's `keep_private` then follows | NW3-04: the provider-VLAN keyfile (`wick-uplink-vlan.nmconnection`) has no secret, is written 0644, and NetworkManager ignores it; an open Wi-Fi uplink's keyfile has the same bug |
| `packages/router/layouts/tabs.json`, `sidebar.json` | Put DD-WRT's "WAN Connection Type" and LuCI's "Protocol" on `uplink.way` (Cable, Login on the cable (PPPoE), Someone else's Wi-Fi), and keep "IP addressing" words on `uplink.addressing` | UI3-02: the old label promises PPPoE on a field that cannot hold it |
| `core/src/screen.rs` `ways_card` | Badge "not offered here" (instead of "available") for an available way the active one cannot hand to, and its intro sentence: ways that hand over are chosen under Way, the others are named with why | UI3-02; the concept's "Ways not offered here" card says it meanwhile |
| `jobs/wireless_network`, `usage`, `schedules`, `backup` | `HANDOVER` with `stop`/`start`, or `WHY_NO_HANDOVER` with the reason | CD3-01: their pages say "nobody has written the plan" until then |
| `jobs/name_lookup`, `jobs/ipv6` | A way for a routed home bridge (no NetworkManager dnsmasq there): name lookup's settings (servers, DNSSEC, rebinding, wildcard lists, local names) on a dnsmasq that answers on the bridge; IPv6 announcements without NetworkManager's dnsmasq | NW3-01: after the routed switch, names come from the pool's dnsmasq without Name lookup's settings |
| `jobs/gatekeeper` (marks chain) | Road marks by hardware address (`ether saddr`, both families), or an IPv6 line beside each IPv4 one | NW3-08: a mark rule by IPv4 address leaks the device's IPv6 |
| `packages/router/src/firewall.rs` | Name `ARRIVAL_MARK_MASK` (`0xf0000000`, now in `load_balancing/roads_back.rs`) beside `ROAD_MARK_MASK` and add it to `WICK_MARK_MASK`, so road rules refuse owner marks in it | NW3-10 |
| `packages/router/src/net.rs`, `jobs/wireless_network` | One SSID type in `net.rs` with two constructors (any SSID; keyfile-safe), used by the wireless network and the uplink's `KeyfileSsid` | CD3-13 |
| `server/src/places.rs` | Name `Way::stop`, `Way::start`, `Way::runs_here` in the lifecycle view | the seam grew (CD3-17's line) |
| `docs/architecture.md`, `GLOSSARY.md` | Sections 2 and 3 above; A67's and A74's text still describe the pool's joint step | integration |

## 5. Gates and size

`scripts/check.sh` on `2d8d2a4` (rustc 1.100.0), exit 0:

- formatting: `cargo fmt --all --check`, passed;
- lints: `cargo clippy --workspace --all-targets -- -D warnings`, passed;
- tests: `cargo test --workspace --locked`, passed (wick-core 83, wick-router 1,077, wickd
  202; 1,056 router tests at `c9f4f3d`);
- the board binary: `cargo build --release -p wickd --target aarch64-unknown-linux-musl`,
  **6,791,528 bytes** (6,647,752 before: +143,776; budget 8,000,000);
- supply chain: NOT CHECKED (cargo-deny and cargo-audit are not installed here; no install
  was allowed).

No new crate. Idle RSS was not measured. The server ran only with `--machine simulated
--dev` on 127.0.0.1:8292 (settings under the scratchpad's `fix3-ways/`): every job page
answered 200; MCP `propose` showed the uplink's Wi-Fi to PPPoE plan, the tunnel's switch
refused without the tunnel on and planned with a `phone new` end, the routed home network
refused with steps 1 and 2, address sharing's move to wick's table, and the cable refused
with "Plug the provider's cable into end0, enx020000000e70". The server was stopped by its
PID.
