# Batch 5, uplink builder: WAN types, IPv6 from the provider, IPv6 doors

Builder: uplink (WAN and IPv6). Branch `dev/parity-3` from `a647d4d`, worktree
`wick-router-p3`. Written 2026-12-01. Nothing ran on the board; every plan below was
checked as a plan (exact commands, exact undo, impact) through the job's `Concept` on the
simulated board and on hand-written (synthetic) answers, and the pages were read on
`--machine simulated` at 127.0.0.1:8253.

Jobs owned: `uplink`, `ipv6`, `door-forwarding`, `hosting`.

## 1. Checklist rows

| # | Feature | Round 2 → now | Where | Tests |
|---|---|---|---|---|
| 3 | PPPoE | designed only → **built** | `jobs/uplink/pppoe.rs` (new way): NM `pppoe` profile written whole as a 0600 keyfile (`pppoe.parent`, `username`, `password` marked secret, `[ppp] mtu/mru`), `nmcli connection reload`, `nmcli --wait <s> connection up`; way parameters `mtu` (default 1492, range 1280 to 1492, RFC 2516 §7) and `vlan_id`; need `pppd` (`apt install ppp`). Adopted only where a PPPoE profile already runs (A31; switching from cable waits for handover plans, O6) | `pppoe::tests` (adoption without the password, password asked once, whole file with `password=(hidden)`, VLAN parent, fixed address refused, >1492 refused, the need, runs on the simulated board) |
| 5 | LTE modem / USB tethering | missing → **partial** | USB tethering built: a phone over USB is an Ethernet port with NM's cable profile; every way reads each port's driver (`nmcli -t -f GENERAL.DRIVER device show <port>`) and names `rndis_host`, `ipheth`, `cdc_ncm` on the page (uplink › tether); the cable way drives it. LTE modem designed only, reason on the page (uplink › modem) and below | `cable::tests::a_phone_shared_over_usb_is_named_by_its_driver` |
| 6 | MAC clone | designed only → **built** | cable way field `cable_mac` (`802-3-ethernet.cloned-mac-address`: a `Mac`, or `permanent`, `preserve`, `random`, `stable`; checked type `port::MacChoice`); undo puts back what was read | `cable::tests::a_borrowed_address_and_a_packet_size_...`, `port::tests` |
| 7 | WAN MTU | missing → **built** | cable way parameter `mtu` (0 = the port's, else at least 1280, RFC 8200 §5, at most 9000), PPPoE way parameter `mtu` | same, plus `a_packet_size_ipv6_cannot_carry_...` |
| 8 | 802.1Q-tagged WAN | missing → **built** | way parameter `vlan_id` (0 to 4094) on cable and PPPoE: one wick-written profile `wick-uplink-vlan` (type `vlan`, `<port>.<id>`, or `vlan<id>` past 15 bytes) in `jobs/uplink/port.rs`; for cable it carries the IPv4 settings and the port's own profile keeps only the link (`ipv4.method disabled`, `ipv6.method disabled`); for PPPoE it carries no address and PPPoE runs on it | `cable::tests::a_provider_vlan_is_a_tagged_profile_...`, `a_tagged_uplink_is_adopted_...`, `pppoe::tests::a_provider_vlan_puts_the_login_on_the_tagged_interface` |
| 9 | IPv6 on WAN (DHCPv6 and PD client) | designed only → **built** | NM `ipv6.method auto` on every uplink way (SLAAC, DHCPv6 on the M/O flags: RFC 7084 W-1, WAA-3); the uplink page shows its global IPv6 address and IPv6 next router (from `ip -j addr` and `ip -j -6 route`); the PD request is NM's when ipv6 shares (row 50). To confirm on a line with IPv6 | uplink page tests; ipv6 tests below |
| 49 | DHCPv6 server | missing → **built** | ipv6 field `dhcpv6`: off (`ra-only`), stateless (`ra-stateless`, O flag), addresses (`::1000,::1fff,constructor:br-wick,slaac`, M flag with SLAAC kept); RFC 7084 L-8 on the checklist; adopted from wick's own drop-in | `nm_dnsmasq::tests::dhcpv6_answers_...`, `a_dhcpv6_mode_is_adopted_...` |
| 50 | Prefix delegation downstream | designed only → **built** | ipv6 field `delegated`: `ipv6.method shared` on `wick-lan`, the ULA kept in `ipv6.addresses`; NM 1.46 asks the device with the best IPv6 default route for a prefix and announces it itself (no DHCPv6 server), so the drop-in keeps only `listen-address`. Refused while the gatekeeper does not run (`wanted_public`, `public_needs_the_guard`, A42). WPD-1 on the checklist | `a_public_prefix_from_the_uplink_waits_for_the_gatekeeper`, `..._shares_ipv6_and_networkmanager_announces_it`, `a_shared_home_profile_is_adopted_as_a_delegated_prefix` |
| 51 | IPv6 pinholes | designed only → **built** (opens once the gatekeeper accepts the mark) | door-forwarding field `pinholes`; chain `pinholes` in `table inet wick_doors`, `type filter hook forward priority filter - 10`: `meta nfproto ipv6 iifname <uplinks> ip6 daddr <addr> <proto> dport <ports> ct state new ct mark set ct mark or 0x08000000` (`firewall::PINHOLE_MARK`); targets must be global (2000::/3) on a home network, never the router, ULA or link-local; the page reads from the running rules whether the gatekeeper accepts the mark | `door_forwarding::nftables::tests::an_ipv6_door_marks_new_connections_...`, `the_mark_is_wicks_pinhole_bit_and_no_road_bit`, `the_pinhole_chain_runs_before_the_gatekeepers_forward_chain`, `without_the_gatekeepers_rule_...`, `an_ipv6_door_leads_only_to_...`, `an_ipv6_door_line_reads_back_as_written` |
| 52 | NPTv6, NAT66 | missing → **designed only** | ipv6 › nptv6 ("Not here"): RFC 6296 is Experimental; with PD every device has its own address (RFC 7084 asks for PD, not translation); the one useful case (an uplink with an address but no prefix) means masquerading ULA out, which the gatekeeper's ULA boundary forbids on purpose (RFC 6092 REC-7, NW-05). Needs a decision (D-5 below) | page text |
| 53 | 6in4, 6rd | missing → **designed only** | ipv6 › tunnels ("Not here"): 6in4 (RFC 4213) needs a public IPv4 address reached by IP protocol 41, which the board's double NAT cannot give, so it could never be tried here; NM has `ip-tunnel` mode `sit` but nothing to keep a broker's endpoint updated, and no 6rd (RFC 5969) at all. Designed: an `ip-tunnel` `sit` way of ipv6 once a router with a public IPv4 address can test it | page text |

Our re-count over these eleven rows: none built or partial before; 8 built (3, 6, 7, 8, 9,
49, 50, 51), 1 partial (5) and 2 designed only (52, 53) now. On the judge's scoring that is
+8.5 points: WAN +5.5 (rows 3, 5, 6, 7, 8, 9), IPv6 +3 (rows 49, 50, 51).

Why the modem stays out (row 5): ModemManager is not installed on the board and no modem was
ever recorded there; and a SIM locks after three wrong PINs, which only the provider's PUK
undoes. A plan that writes a wrong PIN, is undone and is tried again could lock the SIM, and no
undo here can put that back. A small honest way needs a modem to test that guard on.

### Must be confirmed on the board (or a board with that line)

- PPPoE with `pppoe.parent` on NM 1.46 and `pppd` installed; the `ppp0` name in the profile list.
- The cable VLAN: `<port>.<id>` comes up with the port's profile link-only.
- `ipv6.method shared`: that a prefix arrives, that NM sends no announcement with a non-zero
  router lifetime before it does (RFC 7084 L-4), and which DNS its announcements carry (NM
  copies the uplink's, so IPv6 lookups may bypass the router's dnsmasq and blocklist).
- dnsmasq `slaac` with a constructor range and `ra-stateless` on 2.90 (the board's version;
  Ubuntu noble-updates now ships 2.91). The judge's open DAD question (`listen-address` on a
  tentative ULA) still stands.
- `nft -c -f` accepting `ct mark set ct mark or 0x08000000` (the plan checks before loading).

## 2. Findings owned

| Finding | State | Where |
|---|---|---|
| Docs pass note: `jobs/hosting/mod.rs` header called schedules, door forwarding and tunnel "not built" (round2-docs.md §5) | fixed (`d992d1a`) | `jobs/hosting/mod.rs` header |
| Judge's top gap 2 (PPPoE, MTU, MAC clone, provider VLAN) | built | rows 3, 6, 7, 8 |
| Judge's top gap 3 (PD, DHCPv6, pinholes) | built; pinholes wait for the gatekeeper's rule | rows 9, 49, 50, 51 |
| Round-2 "could not test": dnsmasq `listen-address` on a tentative ULA (DAD) | open, to confirm on the board | `jobs/ipv6/nm_dnsmasq.rs` |

No BD-xx finding was assigned to these jobs.

## 3. Decisions to record, glossary rows, needs from others

Proposed decisions (for `docs/architecture.md`; not edited here):

- **D-1. A provider VLAN is a way parameter, not a way.** `vlan_id` on the cable and PPPoE
  ways; the tag is one wick-written profile `wick-uplink-vlan` (`port.rs`), the port's own
  profile keeps only the link. A way could not be switched to (A31), so a tag must live inside
  the ways that need it.
- **D-2. PPPoE is a way of the uplink** (`pppoe`), adopted where a PPPoE profile runs; moving a
  cable uplink to PPPoE waits for handover plans (O6). Secrets of an uplink live only in a 0600
  keyfile and the job's file (as the Wi-Fi client way).
- **D-3. Prefix delegation is a mode of the one IPv6 way** (`delegated`: `ipv6.method shared`),
  and one network has one announcer: dnsmasq stops announcing when NM does.
- **D-4. IPv6 doors mark, the gatekeeper accepts** (amends A22's "accepts `ct status dnat`"):
  an accept in one table cannot overrule another table's drop, so a job that opens something
  through the gatekeeper sets `firewall::PINHOLE_MARK` on the connection in its own table at a
  priority before the gatekeeper's chain (`filter - 10`), and the gatekeeper has one rule that
  accepts the mark. Whether it does is read from the running rules (A23, A42).
- **D-5 (open). NAT66 for an uplink without a prefix.** Masquerading ULA out conflicts with the
  ULA boundary (RFC 6092 REC-7). Options: keep refusing (today), or an owner switch in the
  gatekeeper that lifts the boundary for a masquerade table. Owner's call.

Glossary rows proposed (for `GLOSSARY.md`; not edited here):

| Plain word | Expert term | Meaning |
|---|---|---|
| **login on the cable** | PPPoE (RFC 2516) | The router logs in with the provider's name and password before anything passes; packets are 8 bytes smaller (1492). |
| **provider VLAN** | 802.1Q-tagged WAN | A number the provider wants on every frame; the uplink then runs on `<port>.<id>`. |
| **borrowed hardware address** | MAC clone (`cloned-mac-address`) | The port shows the provider another device's hardware address. |
| **largest packet** | MTU | The biggest packet a link carries: 1500 on Ethernet, 1492 with PPPoE, at least 1280 for IPv6. |
| **phone over USB** | USB tethering (`rndis_host`, `ipheth`) | A phone sharing its internet over USB; it is one more Ethernet port. |
| **public prefix from the uplink** | DHCPv6 prefix delegation (IA_PD) via NM `ipv6.method shared` | The router asks the provider for a block of public IPv6 addresses and hands a piece to the home. |
| **IPv6 door** | pinhole (RFC 6092 §2) | New connections from the internet to one device's own IPv6 address and door may come in; nothing is rewritten. |
| **door mark** | `ct mark` bit `PINHOLE_MARK` (`0x08000000`) | The bit door forwarding puts on a connection it lets in, which the gatekeeper accepts. |

Needs from others:

- **Firewall builder (gatekeeper), required for row 51 to open anything.** In the gatekeeper's
  forward chain, after `ct state established,related accept` and before the uplink drops, one
  rule built from the constant:
  `meta nfproto ipv6 ct mark & 0x08000000 == 0x08000000 accept comment "IPv6 doors: door forwarding marked this connection"`
  (`format!("ct mark & {PINHOLE_MARK:#010x} == {PINHOLE_MARK:#010x}")`). Keep the forward chain
  at priority `filter` (or anything above `filter - 10`): door forwarding's test
  `the_pinhole_chain_runs_before_the_gatekeepers_forward_chain` reads the gatekeeper's source
  for `"type filter hook forward priority filter; policy drop"` and will fail, on purpose, if
  that line changes. The doors page reads the rule back (`gatekeeper_takes_pinholes`: a rule in
  `inet wick_gatekeeper` that accepts and names the mark).
- **Firewall builder (address sharing):** nothing new; the MSS clamp ("Fix the packet size")
  already follows every road out (A41), so it covers `ppp0` and `<port>.<id>`.
- **Services builder (traffic shaping):** a PPPoE uplink's device (`ppp0`) is re-created at each
  login; shaping must be put back when it is (parity.md already says so).
- **Names builder:** with a delegated prefix, NM's announcements carry the uplink's DNS, so IPv6
  lookups may bypass dnsmasq and the blocklist; forced DNS (row 67) for IPv6 would close that.
- **Integrator:** the LuCI layout gains six items (Interfaces › wan Advanced Settings, Devices
  VLAN, ModemManager, IPv6-in-IPv4, IPv6 Masquerading, Firewall › Traffic Rules (IPv6
  pinholes)) and DD-WRT three (MTU, VLAN Tagging, 6in4 Tunnel); 3.1's menu counts in
  `parity.md` were not recomputed.

New crates: none.

## 4. Gates, size, memory

`scripts/check.sh` on `f9f863e` plus three comment-only words in `jobs/uplink/mod.rs`
(committed with this record): exit 0. Gates 0 (rustc 1.100.0), 1 (fmt), 2 (clippy
`-D warnings`), 3 (tests: core 82, router 867, server 190) and 4 (board build and size) pass;
5 (supply chain) says NOT CHECKED: cargo-deny and cargo-audit are not installed here (no
installs allowed; CI requires them).

Board binary (`aarch64-unknown-linux-musl`, release): 6,734,376 bytes at `a647d4d` (before);
6,852,480 bytes after: +118,104 bytes (three ways' worth of code, two manual chapters grown
by about 12 KB, the pinhole chain), 147,520 under the 7,000,000 budget. The lead asked not to shrink features for the 7,000,000-byte budget
(the integrator will raise it when the six branches merge); this branch passes it as it
stands.

Idle RSS: 9,936 KB, about 9.7 MiB (`--machine simulated`, release build on the Mac, 127.0.0.1:8253, a few
seconds after start, one page load each of uplink, ipv6 and door-forwarding).

Commits on `dev/parity-3`: `d992d1a` hosting header; `0f7a711` IPv6 doors; `1db59dd` uplink
PPPoE, MAC clone, MTU, VLAN, tethering, IPv6 shown; `f3fbf2c` ipv6 PD, DHCPv6, tunnels and
NPTv6 reasons; `cbcb0c3` parity rows and small fixes; `f9f863e` tagged port link-only for IPv6;
and this record.
