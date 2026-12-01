# Round 1: the foundation on the real board

2026-12-01 ~02:00 UTC. The release binary (`aarch64-unknown-linux-musl`, 2,343,072 bytes)
ran on the router board (Ubuntu 24.04 arm64, NetworkManager 1.46.0, iproute2 6.1,
hostapd 2.10) as the normal user `arduino`, in a throwaway settings folder
(`~/wick-test/etc`), with `--machine linux`, observe mode, listening on 127.0.0.1:8088
only. Access was through an MCP token made for this test (`wickd token`); no admin
password was set, so the server correctly refused every login. Each built job was read
with the MCP `look` tool. The server was stopped afterwards.

## What worked

| Check | Result |
|---|---|
| Start, observe mode, loopback only | serves; says "no admin password is set, so nobody can log in" |
| Memory | 2,268 KB resident after start |
| `wireless-network` | Network name, channel 153 (5765 MHz), 80 MHz, 1 device, radio `wlp3s0`: all match the board. hostapd's control socket is root-only, so it fell back to `iw` and **said so on the page**. The hostapd file is root-only too: reported as "could not read", password shown as "not known to wickd". |
| `devices` | The one phone, 10.77.0.203, Wi-Fi on `wlp3s0`, signal -37 dBm "strong", MAC flagged **private** (randomised). Lease file root-only: reported, not hidden. |
| `road-map` | Default route via 192.168.8.1 on the USB Wi-Fi (metric 100), the home network on `br-wick`, docker bridges marked "link down", Tailscale's table 52 explained in plain words. |
| Token shown once, only its hash stored, settings file mode 600 | yes |

## Bugs found (to fix)

| ID | Job | What happened | Cause | Fix |
|---|---|---|---|---|
| BD-01 | address-pool | Every field "unknown"; `nmcli … -f …ipv4.shared-dhcp-range…` exits 2: "invalid field 'ipv4.shared-dhcp-range'" | NetworkManager 1.46 has no `ipv4.shared-dhcp-range` / `ipv4.shared-dhcp-lease-time` (the brief that said it does was wrong). In 1.46, shared mode's range and lease are fixed by NetworkManager. | The `nm-shared` way reads only fields 1.46 has, reports the fixed range NetworkManager uses, and its `Way::check` says it cannot change the range or lease ("use the dnsmasq way"). Probe the NetworkManager version (or the field list) instead of assuming. Add a standalone-dnsmasq way for custom ranges. |
| BD-02 | road-map | Every IPv6 route listed twice | On iproute2 6.1, `ip -j route show table all` already returns both families (36 rows, 14 IPv6); the way also runs `ip -j -6 route show table all` | Ask `ip -j -4 route show table all` and `ip -j -6 route show table all`; add a test that no route appears twice. Re-record the fixture with `-4`. |
| BD-03 | MCP | With the version header but no `_meta`, the error says "Unsupported protocol version" while listing that same version as supported; header and body rules are hard to discover | error path picks the wrong message | Say exactly which of header / `_meta` / `Mcp-Method` / `Mcp-Name` is missing; document a working `curl` example in the README. |
| BD-04 | server | Journal and undo record default to `/var/lib/wick`, which a normal user cannot write; observe mode starts anyway without saying apply would fail | default path | Say at start when the journal folder is not writable, and refuse apply mode in that case. |

## Fixes

Fixed on `dev/firmware` (not committed), 2026-11-30. Board binary after the fixes: 2,454,232 bytes (`aarch64-unknown-linux-musl`).

(Status on 2026-12-01: committed in `8c3cfef`; places, tests and later changes are in "Status on 2026-12-01" at the end of this section.)

| ID | Status | Where | Tests |
|---|---|---|---|
| BD-01 | Fixed. The `nm-shared` way asks `nmcli --version` first and reads only `connection.interface-name, ipv4.method, ipv4.addresses`; it asks `ipv4.shared-dhcp-range, ipv4.shared-dhcp-lease-time` only on NetworkManager 1.52 or later (NEWS: "Add new ipv4.shared-dhcp-range and ipv4.shared-dhcp-lease-time" under 1.52). On 1.46 it shows NetworkManager's own range, worked out as `nm_dnsmasq_utils_get_range` in `src/core/dnsmasq/nm-dnsmasq-utils.c` does (10.77.0.10 to 10.77.0.254 for 10.77.0.1/24), and its one-hour lease (`--dhcp-range=%s,%s,60m` in `nm-dnsmasq-manager.c`, 1.46.0), both cited in comments, marked "chosen by NetworkManager 1.46.0" on the page; `Way::check` refuses a range or lease and points at the dnsmasq way. New second way, `dnsmasq` (its own config, hosts file, lease file and `wick-dnsmasq@<if>.service`; the unit is a declared need, given in the guide); not run on the board; tested with hand-written answers. Fixtures: `nmcli-wick-lan.txt` now holds only the three fields; `nmcli-version.txt` (synthetic: 1.46.0, from this report). | `packages/router/src/jobs/address_pool/nm_shared.rs:151`, `:277`, `packages/router/src/programs/nmcli.rs:58`, `packages/router/src/jobs/address_pool/dnsmasq.rs:55` | `the_board_pool_is_adopted_and_only_fields_1_46_has_are_asked`, `networkmanager_lends_ten_to_254_of_the_boards_network`, `the_page_shows_networkmanagers_own_range_and_the_leases`, `a_range_or_lease_change_is_refused_and_points_at_the_dnsmasq_way`, `on_networkmanager_1_52_the_range_can_change`, `the_boards_networkmanager_is_too_old_for_the_pool_fields`, `without_networkmanager_this_way_is_adopted_with_its_range`, `a_new_fixed_address_only_reloads_and_is_low_impact`, `on_the_board_it_waits_for_its_unit_and_says_what_to_install` |
| BD-02 | Fixed. Routes are asked one family at a time (`ip -j -4 route show table all`, `ip -j -6 route show table all`); each route remembers its family (so the two `default`s stay apart); the simulated machine answers `-4` from `fixtures/board/ip4-route-all.json`. | `packages/router/src/programs/ip.rs:27`, `packages/router/src/simulated.rs:32` | `the_simulated_road_map_lists_each_route_once`, `the_ipv4_recording_holds_no_ipv6_route` |
| BD-03 | Fixed. Each mistake names the header or field and what it must be: `MCP-Protocol-Version` header without `params._meta` (the reported case: no longer "Unsupported protocol version"), `_meta` without the header, the two different, `Mcp-Method` missing or different, `Mcp-Name` missing or different. README has working `curl` examples for `tools/list` and `tools/call look` (checked by a test, and run against the release binary). | `server/src/mcp.rs:145`, `README.md` ("Talking to MCP with curl") | `each_header_mistake_names_the_header_and_what_it_must_be`, `the_readme_curl_examples_pass_the_header_checks` |
| BD-04 | Fixed. At start wickd checks it can create and remove a file in the state folder: in apply mode it refuses to start with a sentence; in observe mode it says the journal and undo record cannot be written and goes on. | `server/src/main.rs:262`, `packages/router/src/files.rs:44` | `apply_mode_refuses_to_start_without_a_writable_state_folder`, `a_folder_wickd_cannot_write_is_found_at_once` |

### Status on 2026-12-01

Added in the round-2 docs pass (DP-04 in `round2-docs-process.md`). The text and the table
above are left as they were. These fixes were committed in `8c3cfef`, so "not committed"
above no longer holds. Line numbers have moved since; each row below gives the place again,
by function name as well. Every test named above still exists (`git grep -n "fn <name>"`).
The board binary is larger now: 6,712,240 bytes with TLS and the root helper
(`round2-integration.md`, section 6).

| ID | Now | Test that pins it now | Note |
|---|---|---|---|
| BD-01 | `packages/router/src/jobs/address_pool/nm_shared.rs:174` `networkmanager_range`, `:296` the way's `check`; `packages/router/src/programs/nmcli.rs:296` `parse_version`; `jobs/address_pool/dnsmasq.rs:55` `WAY` (unchanged) | as listed | Lines moved only. |
| BD-02 | `packages/router/src/programs/ip.rs:34` `routes_v4`; `packages/router/src/simulated.rs:41` (the `-4` recording in `RECORDED`) | as listed | Lines moved only. |
| BD-03 | `server/src/mcp.rs:152` `check_headers` | as listed | Line moved only. |
| BD-04 | `server/src/main.rs:642` `state_folder_problem`; `packages/router/src/files.rs:44` `writable_folder` (unchanged) | as listed | Line moved only. |

A commit that deletes a test named in a Fixes table updates that table.
