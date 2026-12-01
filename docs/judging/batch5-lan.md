# Batch 5, the LAN builder: home networks, VLANs, address pools, DHCP options

Builder: lan. Worktree `wick-router-p2`, branch `dev/parity-2`, from `a647d4d`. Rules:
`BUILD5-RULES.md` (batch 5). Owned: `jobs/home_network/`, `jobs/address_pool/`,
`programs/{nmcli,dnsmasq,keyfile}.rs`, their manual pages; additive lines in shared files.
Nothing was run on the board; the server ran only with `--machine simulated` on 127.0.0.1:8252.

## 1. Checklist rows

The rows are the networking judge's (`round2-networking.md`, Part B.2).

| # | Feature | Before | After | Where | Tests |
|---|---|---|---|---|---|
| 12 | DHCP range and lease time | partial (dnsmasq way only; NetworkManager 1.46 fixes them; way switch refused, O6) | **built in code, offered at integration**: the handover plan from NetworkManager's pool to dnsmasq of its own (which chooses both), and back, written as the functions the concept's handover seam calls | `jobs/address_pool/handover.rs` (`TO_DNSMASQ`, `TO_NM_SHARED`, `HANDOVERS`), `jobs/address_pool/dnsmasq.rs` (`conf_text`, handed-over mode), `jobs/address_pool/nm_shared.rs` (`in_use` false once handed over) | `the_board_hands_its_pool_to_dnsmasq_in_one_step_carrying_fixed_addresses_and_leases`, `the_plan_runs_on_the_simulated_board_and_its_files_make_each_way_see_the_other_side`, `a_handover_without_a_range_or_with_another_networks_addresses_is_refused`, `handing_back_puts_networkmanagers_files_back_stops_the_unit_and_restarts_the_bridge`, `a_pool_handed_to_dnsmasq_is_not_claimed_by_networkmanager`, `handed_over_from_networkmanager_it_lends_addresses_only_and_names_the_name_server` |
| 14 | Custom DHCP options (gateway, DNS, NTP, domain, PXE/TFTP boot) | missing | **built**, both ways, on NetworkManager 1.46 too: `router`, `dns`, `domain`, `ntp`, `tftp-server`, `boot` per network; options by number refused on purpose (252 WPAD, 121 classless routes / TunnelVision) | `jobs/address_pool/options.rs`, `mod.rs` (`options` field, `check_options`, options card), `nm_shared.rs` (`OptionsChange`, `restart_other_step`), `dnsmasq.rs` (`conf_text`), `programs/dnsmasq.rs` (`OPTIONS_DROP_IN`, `CHECK_OPTIONS`) | `each_option_becomes_one_dnsmasq_line_for_its_network_only`, `options_by_number_wpad_and_anything_that_could_start_a_new_line_are_refused`, `a_list_holds_at_most_what_one_option_octet_allows`, `only_the_networks_whose_lines_differ_restart`, `a_file_reads_back_the_options_it_was_written_from`, `options_on_the_boards_networkmanager_are_checked_written_and_restart_only_their_network`, `an_option_for_the_home_network_restarts_it_once_with_the_folders`, `options_read_back_from_their_file_and_unchanged_options_plan_nothing`, `options_for_a_network_the_pool_does_not_serve_or_a_gateway_elsewhere_are_refused`, `options_go_into_its_own_file_checked_first_and_read_back`, `an_option_for_another_network_is_refused_because_this_dnsmasq_serves_one` |
| 15 | Several LAN subnets with their own DHCP | partial (guest wall only; no second bridge or pool) | **built**: the home network makes other networks, each a shared bridge with NetworkManager's own pool; the address pool shows every network's pool and takes fixed addresses on any of them | `jobs/home_network/` (`networks`), `jobs/address_pool/nm_shared.rs` (`see_others`), `mod.rs` (`Seen::networks`, `others_card`) | `a_guest_network_on_the_board_is_one_new_shared_bridge_and_leaves_br_wick_alone`, `the_guest_networks_pool_is_shown_and_docker_is_never_asked`, `a_fixed_address_on_the_guest_network_is_one_more_line_in_the_same_file` |
| 72 | 802.1Q VLAN interfaces | missing (home-network "Not here") | **built**: VLAN ports (id 1 to 4094, a cable port, a network), NetworkManager VLAN profiles `wick-vlan-<id>` (interface `vlan<id>`) as ports of a network's bridge | `jobs/home_network/mod.rs` (`Vlan`, `check_vlans`, `port_problems`, VLAN card), `nm_bridge.rs` (`add_vlan_step`, `remove_vlan_step`), `programs/nmcli.rs` (`ADD_VLAN`, `REMOVE_VLAN`, `VLAN_FIELDS`) | `a_vlan_on_the_boards_cable_port_joins_a_new_network_after_the_network_is_made`, `a_vlan_moved_to_another_network_is_taken_off_then_made_again`, `removing_a_network_removes_its_vlan_first_and_undo_makes_both_again_as_read`, `a_vlan_needs_a_free_cable_port_and_a_network_that_exists`, `a_vlan_line_with_a_typo_says_what_is_wrong` |
| 73 | Several bridges | partial (guest bridge expected, not made) | **built**: other home networks, `wick-net-<name>` on `br-<name>` (the guest network is `guest`, `br-guest`, 10.78.0.1/24); add, move, remove, with undo from the fields as read | `jobs/home_network/` (`Network`, `check_networks`, `add_network_step`, `move_network_step`, `remove_network_step`), `programs/nmcli.rs` (`ADD_NETWORK`, `CHANGE_NETWORK`, `REMOVE_NETWORK`) | `another_network_and_its_vlan_are_seen_and_adopted`, `moving_another_network_restarts_only_its_bridge`, `other_networks_may_not_overlap_the_main_one_each_other_or_the_uplink`, `a_name_a_bridge_already_uses_or_twice_is_refused`, `a_network_with_its_guest_wifi_cannot_be_removed_from_here`, `fixed_addresses_inside_another_network_are_not_stranded`, `every_plan_uses_only_what_the_way_declared` |
| 74 | Bonding | missing (absent) | **not planned**, with the reason on the page (`bonding` "Not here"), in the guide and in `parity.md`: the board has one built-in cable port (`end0`) and one USB cable port (`enx020000000e70`); a bond takes both, leaving none for the uplink or a second network, needs a switch that speaks LACP, and one conversation never goes faster than one cable (IEEE 802.1AX, clause 6). OpenWrt's default menu has none (the judge's "N"). On a router with more ports it would be another way of the home network (`nmcli connection add type bond`) | `jobs/home_network/mod.rs` `page` | `the_boards_home_network_is_adopted_as_it_runs` (the reason is on the page) |

With these, the judge's VLAN/bridge category reads 2 built and 1 not planned (was 0 built, 1
partial, 2 missing), and LAN/DHCP 6 built and 1 built-pending-integration (#12) of 7. Not
re-judged; nothing run on the board.

## 2. Findings

| ID | Status | Where | Tests |
|---|---|---|---|
| BD-01 (round 1) | Stays fixed (NetworkManager 1.46's fixed range and lease are shown as its own). The owner's way to choose them is now the handover (row 12) | `jobs/address_pool/handover.rs` | as row 12 |
| O6 (architecture), for the address pool | The handover plans are written; the seam that offers them is the names builder's (`concept.rs`), joined at integration | `jobs/address_pool/handover.rs` | as row 12 |

Two things found and handled while building:

- **A rebuilt bridge loses the pool's own dnsmasq.** `nmcli connection up` rebuilds the bridge,
  and a dnsmasq bound to it (`bind-interfaces`, its DHCP socket bound to the old device) answers
  nobody afterwards. The home network's plans now restart `wick-dnsmasq@<bridge>.service` when it
  runs there, as they restart hostapd (`nm_bridge.rs` `restarts`; test
  `a_rebuilt_bridge_gets_the_address_pools_own_dnsmasq_back`). Other jobs that bring the home
  profile up need the same before the handover is offered (needs, below).
- **dnsmasq names itself as name server only when it answers on port 53.** Handed over, the
  pool's dnsmasq runs `port=0` (NetworkManager's still answers names on the router's address), so
  it names that server itself (`dhcp-option=option:dns-server,<router>`) unless the owner's `dns`
  option names others; without it devices would get no name server.

## 3. Decisions to record, glossary rows, needs from others

### Proposed decisions (for `docs/architecture.md`)

- **More home networks are NetworkManager bridges in shared mode.** Each other network is a
  profile `wick-net-<name>` on bridge `br-<name>` (`ipv4.method shared`, IPv6 off, spanning tree
  off), so it has NetworkManager's pool, name server and NAT table like the main one; each VLAN
  port is a profile `wick-vlan-<id>` (interface `vlan<id>`) made a port of a network's bridge.
  The names are named once in `programs/nmcli.rs` (A33); the allowances delete only
  `wick-net-*` and `wick-vlan-*`, so `wick-lan` and the uplink's profile can never be deleted
  (test `the_commands_for_networks_and_vlans_are_the_ones_declared`).
- **DHCP options are named, checked, and per network.** Only `router`, `dns`, `domain`, `ntp`,
  `tftp-server`, `boot`; never by number (252 WPAD, 121 classless routes). One drop-in for every
  shared dnsmasq, each line limited by dnsmasq's interface tag (`tag:<bridge>`); checked with
  `dnsmasq --test` on a copy; a change restarts only the networks whose lines changed. Under
  "Advanced details": a change is high impact, and an agent's waits for the owner.
- **The address pool's handover keeps NetworkManager for everything but lending.** To dnsmasq of
  its own: NetworkManager keeps the bridge, NAT, names and IPv6 announcements;
  `dhcp-ignore=tag:<bridge>` in `wick-no-pool-<bridge>.conf` silences its DHCP there;
  `wick-dnsmasq@<bridge>` runs `port=0` and names NetworkManager's name server; fixed addresses
  and NetworkManager's leases are carried across; one high-impact step, undone whole. The cost,
  said on the plan: names devices give themselves are no longer answered. To verify on the board
  first (both dnsmasq bind port 67; unicast renewals must reach the new one, else devices renew
  by broadcast at 7/8 of the lease).
- **A plan that rebuilds a home bridge restarts what was bound to it**: hostapd for each access
  point in it, and the address pool's own dnsmasq when it runs there.
- **Bonding is not planned** on this board (reason above); a bond way of the home network on a
  router with more ports.

### Glossary rows (proposed for `GLOSSARY.md`)

| Plain word | Expert term | Meaning |
|---|---|---|
| **other home network** | additional LAN bridge and subnet (NetworkManager shared mode) | A second (third...) street at home: its own bridge `br-<name>`, addresses and address pool; the guest network is one. |
| **VLAN port** | 802.1Q VLAN interface as a bridge port | Frames tagged with one number on one cable port, joined to a home network, so one cable to a managed switch carries several networks apart. |
| **DHCP option** | DHCP option (RFC 2132) | Something the address pool tells a device with its address: the gateway, name servers, time servers, a boot server. |
| **handover** | way switch plan | The plan that moves a job from one way to another without losing what the old one held (the pool's fixed addresses and leases), undone whole. |
| **no-pool drop-in** | `dhcp-ignore=tag:<bridge>` in NetworkManager's dnsmasq folder | Tells NetworkManager's dnsmasq not to lend addresses on one bridge, because the pool's own dnsmasq does. |

### Needs from others

1. **names builder (the handover seam, `concept.rs`).** Call `address_pool::handover::HANDOVERS`.
   Each `Handover { from, to, says, looks, plan }`: `looks(own, &answers)` returns the questions
   to ask given the answers so far (ask again while it returns new ones, at most `LOOK_ROUNDS`),
   each checked against the **joining** way's `reads`; `plan(own, &settings, &answers)` returns
   one step or the problems. Check the plan with `reach::refused_commands(<joining WAY>, &plan)`
   and rate it with `Proposal::from_way(<joining WAY>, ...)` (the tests do both). `own` is the
   leaving way's own setting: nm-shared's `profile`, dnsmasq's `interface` (empty means
   `wick-lan` / `br-wick`). On keep, the settings file names the joining way with its own
   settings `{"interface": "<bridge>"}` (dnsmasq) or `{"profile": "<profile>"}` (nm-shared);
   the job's `settings` carry across unchanged. Offer it only when the joining way is available
   (dnsmasq needs its unit file, `dnsmasq::UNIT_FILE`). The struct names the address pool's
   `Settings`; a generic `Handover<S>` is a one-line change if the seam wants it.
2. **Every way that brings a home profile up** (name lookup, blocklist, hosting through
   `dnsmasq::SharedHome::restart_commands`; IPv6 directly): before the seam offers the handover,
   declare `dnsmasq::READ_POOL_UNIT` and `dnsmasq::RESTART_POOL_UNIT`, ask
   `dnsmasq::pool_unit_state(<bridge>)`, and add `dnsmasq::restart_pool_unit(<bridge>)` after
   `nmcli::bring_up_bridge` when it runs (as `home_network/nm_bridge.rs` `restarts` does).
   `SharedHome::restart_commands` was left unchanged so their tests stay as they are.
3. **firewall builder (gatekeeper, zones).** Each other home network is the bridge `br-<name>`
   (its VLAN port `vlan<id>` is a bridge port: match the bridge, never `vlan<id>`). Each needs a
   zone choice: home, guest, or an isolated home network (internet yes, other home networks no,
   the router only for DHCP, DNS and the ICMP it needs) for cameras and smart plugs. While the
   gatekeeper is on, a new network is closed until named (the page says so: fail closed, keep
   it). Adoption (`first_settings`) should not put a `wick-net-*` bridge into the home zone by
   its `nm-shared-*` table alone (today every shared bridge but `br-guest` goes there). BCP 38
   per network (`iifname br-<name> ip saddr != <subnet> drop`). Note: NetworkManager's
   `nm-shared-br-<name>` table already rejects forwarding into or out of each shared bridge for
   other subnets, so networks are apart by default; letting home reach a network needs the
   gatekeeper and that table both.
4. **wifi builder.** The guest Wi-Fi name joins `br-guest` (= `nmcli::network_bridge("guest")`,
   made by the home network as `guest 10.78.0.1/24`). The home network refuses to remove a
   network whose bridge holds an access point. When a network's bridge is brought up again, its
   plans restart `hostapd@<ap>.service` for each access point in it (`iw::access_points_in`); for
   a second BSS that is not the radio's own interface, please give the unit to restart
   (`iw::hostapd_units_in(bridge, ...)` or the BSS naming), so `nmcli::bring_up_bridge` restarts
   the right one.
5. **guest-network page owner.** Its text "The Home network page runs only the home bridge
   today" is out of date: the Home network page makes `guest` (`br-guest`, shared, with its
   pool).
6. **integrator.** `parity.md` lines that mix several jobs still say VLANs are not built in
   their home-network part (DD-WRT `Setup › Networking`, LuCI `Network › Interfaces` and
   `Network › DHCP and DNS`); I changed only lines that name my jobs alone. The root helper's unit
   (`server/systemd/wick-helper.service`) gained `/var/lib/wick-dnsmasq` on its `mkdir` and
   `ReadWritePaths=` lines (the handover writes the carried leases there): merge with other
   builders' folders.

## 4. Gates, size, memory

- `scripts/check.sh`: compiler 1.100.0, format, clippy `-D warnings`, tests (wick-core 82,
  wick-router 883, wickd 190), board build: all pass. Supply chain: NOT CHECKED
  (cargo-deny and cargo-audit are not installed here; no installs).
- No new crate.
- Board binary (`aarch64-unknown-linux-musl`, release): **6,734,376 bytes** at `a647d4d` →
  **6,858,720 bytes** now (+124,344), within the gate's 7,000,000. About 18.7 KB of it is the
  two longer manual chapters (built in); network and VLAN lines and DHCP options are kept in the
  settings file as their one-line spelling, which kept serde's code smaller (-5,568 bytes
  against the first version). Nothing was dropped to fit: the lead said the integrator raises
  the budget when the six branches merge.
- Idle RSS (macOS, release, `--machine simulated --dev`, a fresh settings folder: the first start
  adopts all 27 jobs, observe mode, plain HTTP on loopback): **12.0 MB** after start, **13.8 MB**
  after drawing all 27 job pages (all 200). The integration record measured 10.5 to 12.1 MB after
  start and 13.9 to 14.1 MB after a longer walk; within the 20 MB budget. Not measured on the
  board.
- Servers started: two on 127.0.0.1:8252 (a debug one to read the pages and propose through MCP,
  then the release one above), each with its own settings folder under the scratchpad, each
  stopped by its PID; none left running.
