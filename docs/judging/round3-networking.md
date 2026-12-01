# Round 3: networking panel (Standards: networking correctness, and feature parity)

Judge: `networking` (a protocol-correctness engineer and a DD-WRT / OpenWrt parity expert, one
panel). Commit `1f297f8` on `dev/firmware`. Everything below ran on the simulated machine or
was read from the code; nothing ran on the board.

## Verdict

- **Networking correctness: acceptable.**
- **Feature parity, my own 145-row checklist:** **73 % against DD-WRT** (122 rows it offers)
  and **72 % against OpenWrt** (136 rows). Leaving out the 16 rows not planned on purpose:
  83 % and 79 %.
- **The project's own 109 rows, re-marked by me:** 77 % against DD-WRT and 78 % against
  OpenWrt. The builders claim 84 % and 83 % (`docs/parity.md` 3.3). The honest single number is
  **about 75 %**, not 84 %.

Why. The firewall core is strong. The gatekeeper's rules follow RFC 4890 and RFC 4861, keep
unique-local IPv6 off the uplink, check every inside source with `fib` for both families, pin
the admin doors to interfaces, and load a fail-closed table at boot. The marks discipline is
careful: wick uses only `0x0f000000`, never Tailscale's `0x00ff0000`, and the pinhole mark and
its accept are proven across two tables. Most batch-5 config (hostapd 802.11k/v/r and DFS, CAKE
with IFB, DNSSEC anchors, nftset, rsyslog, sshd) is protocol-correct. But batch 5 also brought
five High defects: a Wi-Fi password printed in a plan, an IPv6 file that stops every other
network's dnsmasq, a provider-VLAN profile NetworkManager will not load, a chrony line that
breaks the time server, and, largest of all, no way out of NetworkManager's shared mode. Every
home network wick makes is in shared mode, so port forwarding, the DMZ, hairpin NAT, 1:1 NAT,
static SNAT, MSS clamping, tunnel-to-home and accepting forward rules cannot be planned on
wick's own setup. The project counts all of them as built. That, PPPoE that cannot be chosen,
and per-device VPN routing that leaks IPv6, are why my parity number is lower than the claim.

Severity counts: **High 5, Medium 7, Low 11.**

## Build and environment

| Item | Value |
|---|---|
| Commit | `1f297f88aab81b241d826a6aa357a69f20ca8d97` (`dev/firmware`), working tree as given |
| Binary | prebuilt `wickd` (macOS arm64, release), SHA-256 `eeca9798fbc72bbee8336584453b5fbf2af25137745d296063866ebc9f024482` (checked with `shasum -a 256`) |
| Judge role | networking: standards (protocol correctness) and feature parity |
| Date (UTC) | 2026-12-01 |
| Server | `wickd --settings <scratch>/settings --listen 127.0.0.1:8271 --machine simulated --dev` (observe mode); stopped by its PID at the end |
| What was run | `cargo test --workspace --locked`: core 83, router 1,052, wickd 202 passed (1,337, 0 failed). MCP `look` on all 28 jobs; about 40 MCP `propose` calls (gatekeeper, door forwarding, address sharing, access rules, name lookup, ipv6, guest network, tunnel, wireless network, uplink, time server, address pool, home network, traffic shaping). `GET` of all 28 job pages, `/`, `/graphs`, `/guide`, `/lifecycle`, the three old-menu lists and the gatekeeper page in all three layouts: all 200. Three sub-reviews by the same panel (Wi-Fi; uplink, LAN and IPv6; DNS, QoS and services), each re-checked by me where a finding is High. Public reading: RFC 6092 (rfc-editor.org). |
| Board facts used | `packages/router/fixtures/board/` (nft ruleset, ip rules, routes, iw phy, hostapd file, NetworkManager lists) |
| Not done | no board, no `nft -c`, `dnsmasq --test`, `hostapd` or `chronyd` run (none on this Mac; no installs) |

## Findings, ranked

Severity: High = a feature the project counts as built cannot work on the target, or a secret
is exposed; Medium = it works with a reachable failure or a protocol deviation; Low = polish or
a conditional case. Where the standard has a criterion, it is named.

### NW3-01 (High): No way out of NetworkManager's shared mode, so IPv4 doors, DMZ, hairpin, 1:1 NAT, SNAT, MSS clamping and tunnel-to-home cannot be planned; the advice given is a dead end

- **What happened.** The home-network job has one way, `nm-bridge`. It makes every network in
  NetworkManager's shared mode (`wick-lan` and each `wick-net-<name>`), and it refuses a profile
  that is not shared. NetworkManager's shared table rejects every new forwarded connection into
  the bridge. So door forwarding refuses every IPv4 door and the DMZ. Address sharing refuses
  1:1 NAT, static SNAT and the MSS clamp under its `nm-shared` way, and its handover to
  `wick-table` "is not written yet". The tunnel job refuses `ts_offer` and tells the owner to
  "Share that network with wick's own table first (Address sharing)", which no plan can do. An
  accepting forward rule into any home network meets the same reject.
- **Evidence.** MCP `propose door-forwarding` (doors and a DMZ): "table ip nm-shared-br-wick
  turns away every new connection into br-wick ... the home network would have to leave shared
  mode". MCP `propose address-sharing {"one_to_one":"cam 10.77.0.20 198.51.100.77"}` and
  `{"fix_packet_size":true}`: "NetworkManager does this ... a handover between these two ways is
  not written yet". MCP `propose tunnel {"ts_offer":"10.77.0.0/24"}`: refused with the advice
  above. Code: `packages/router/src/jobs/home_network/nm_bridge.rs:315-320` (refuses a profile
  not in shared mode), `:505` (other networks added as `shared`),
  `packages/router/src/jobs/address_sharing/nm_shared.rs:114`,
  `packages/router/src/jobs/door_forwarding/mod.rs:348-354`. Fixture
  `fixtures/board/nft-ruleset.json`, `ip nm-shared-br-wick` chain `filter_forward` (forward,
  priority 0) ends `iifname "br-wick" reject` and `oifname "br-wick" reject`.
- **Why it matters.** Port forwarding is a basic router function (standard B-04, B-05). Eight
  checklist rows the project counts as built (#33, #40, #41, #42, #44, #46, #54, parts of #55)
  cannot be planned on a router wick set up. NW-01 is now disclosed, not fixed.
- **Smallest fix.** One handover in address sharing, `nm-shared` to `wick-table`, that in one
  plan sets the bridge to `ipv4.method manual`, hands the pool to the dnsmasq way (that handover
  exists), and loads `wick_nat`; and let `nm-bridge` accept a manual bridge. Until then, mark
  these rows partial and say on the doors page that they wait for it.

### NW3-02 (High): Switching Wi-Fi to Enterprise prints the current Wi-Fi password in the plan

- **What happened.** The plan's "What changes" shows the old file's `wpa_passphrase=` line in
  clear. The new RADIUS secret is hidden.
- **Evidence.** MCP `propose wireless-network {"security":"enterprise","radius_server":"10.77.0.5","radius_secret":"<test value>"}`:
  the text holds `- wpa_passphrase=<the board fixture's sanitised value>`
  (`fixtures/board/hostapd-wlp3s0.conf:40`) and `+ auth_server_shared_secret=(hidden)`. Code:
  `packages/router/src/jobs/wireless_network/hostapd.rs:461-463` hides only the new settings'
  secrets; `core/src/screen.rs:290-310` hides an old line only when the new file hides the same
  key. By the same code (not run): Enterprise back to PSK shows the old RADIUS secret, and an
  open guest network shows the old guest passphrase.
- **Why it matters.** Standard E-02 (secrets redacted in plans), F-06 (secrets write-only
  through every channel) and D-10 (no disclosure beyond scope), all High. A token with `plan`
  scope can read the Wi-Fi password, and the plan page shows it to anyone looking.
- **Smallest fix.** In `screen.rs`, hide the value of every known secret key on the old side
  too (`wpa_passphrase`, `sae_password`, `auth_server_shared_secret`, `psk`, `password`,
  `private-key`, `preshared-key`), whatever the new file holds; add a test that removes a secret
  line.

### NW3-03 (High, likely; not run on the board): IPv6 writes `listen-address=<ULA>::1` where every shared dnsmasq reads it, so the guest's and every other network's dnsmasq stops at start

- **What happened.** The IPv6 drop-in goes to `/etc/NetworkManager/dnsmasq-shared.d/`, which
  NetworkManager passes (`--conf-dir`) to every shared-mode dnsmasq. Batch 5 made the guest and
  every other network a shared bridge. Each instance runs with `--bind-interfaces`, so the
  second one cannot bind `[fd4a:7f13:c290::1]:53` (br-wick's dnsmasq holds it) and exits.
- **Evidence.** MCP `propose ipv6 {"enabled":true,"dhcpv6":"stateless"}` writes
  `/etc/NetworkManager/dnsmasq-shared.d/wick-ipv6.conf` with `enable-ra`,
  `dhcp-range=::,constructor:br-wick,ra-stateless,64,2700`, `ra-param=br-wick,600,0`,
  `listen-address=fd4a:7f13:c290::1`. Code `packages/router/src/jobs/ipv6/nm_dnsmasq.rs:238-248`;
  other networks shared at `home_network/nm_bridge.rs:505`. The ipv6 job does not refuse while
  another shared bridge exists. The NetworkManager and dnsmasq behaviour is from their source;
  the project itself marks the shared folder as "unverified on 1.46" (`docs/parity.md:202`).
- **Why it matters.** Turning IPv6 on would take DHCP and DNS from the guest network and every
  VLAN network. Two batch-5 features break each other.
- **Smallest fix.** Never put untagged lines in the shared folder: serve br-wick's IPv6 from
  the pool's own dnsmasq way, or refuse IPv6 while any `wick-net-*` bridge exists.

### NW3-04 (High): The provider-VLAN profile is written world-readable, so NetworkManager will not load it

- **What happened.** The tagged uplink profile is a keyfile with no secret in it, so wick
  writes it with mode 0644. NetworkManager's keyfile plugin ignores profiles under
  `system-connections` that others can read ("File permissions ... are insecure", from its
  source; not run on the board). `nmcli connection up wick-uplink-vlan` fails and the step is
  undone.
- **Evidence.** `packages/router/src/jobs/uplink/port.rs:67-68` (`vlan_path()` is
  `/etc/NetworkManager/system-connections/wick-uplink-vlan.nmconnection`);
  `packages/router/src/jobs/uplink/cable.rs:546` and `packages/router/src/jobs/uplink/pppoe.rs:502`
  (`Command::write_file` with no secret); `packages/router/src/linux.rs:252-253` (0600 only when
  the command holds a secret, else 0644); `core/src/plan.rs:225-229`.
- **Why it matters.** Row #8 (802.1Q WAN) is counted built but cannot come up. Many fibre
  providers need it.
- **Smallest fix.** Write every file under `/etc/NetworkManager/system-connections/` with
  0600, decided by the folder, not by the secret list.

### NW3-05 (High): The time server's chrony line carries a trailing comment; wick cannot read it back, so DHCP option 42 is never added, and chronyd likely rejects it

- **What happened.** The drop-in line is `allow 10.77.0.0/24  # br-wick`. wick's own reader
  parses `10.77.0.0/24  # br-wick` as a network, which fails, so `served()` is always empty
  and neither pool way ever adds `ntp <router>`. chrony.conf(5) takes comments only at the start
  of a line, and chrony's `allow` parser refuses extra words (chrony's source; chrony is not on
  the board), so chronyd would stop on a parse error.
- **Evidence.** MCP `propose time-server` wrote `/etc/chrony/conf.d/wick-serve.conf` with
  `allow 10.77.0.0/24  # br-wick` then `systemctl restart chrony.service`. Code
  `packages/router/src/jobs/time_server/chrony.rs:166`; reader
  `packages/router/src/programs/chrony.rs:58`; `Cidr::parse` needs an all-digit prefix
  (`packages/router/src/net.rs:43-55`).
- **Why it matters.** Row #84 is counted built. The automatic option 42 cannot happen even with
  a working chrony.
- **Smallest fix.** Put the comment on its own line; add a test that reads back the file the way
  writes.

### NW3-06 (Medium): PPPoE and the other uplink kinds cannot be chosen; only the way found at first start is usable

- **What happened.** The uplink job has three ways and no handover between them.
- **Evidence.** MCP `propose uplink {"way":"pppoe"}`: "Moving this job to another way needs a
  handover plan ... The way is the one wickd found running when it first started." The board
  adopted `wifi-client`.
- **Why it matters.** An owner moving from a DHCP cable or a hotel Wi-Fi to a DSL login cannot
  get there from wick. PPPoE works only if it was set up by hand before wickd first started.
  Under shared mode it also gets no MSS clamp (NW3-01).
- **Smallest fix.** Handovers cable to PPPoE and back (same port: bring one profile down, the
  other up, in one plan), then Wi-Fi client to cable.

### NW3-07 (Medium): DNSSEC with a cache size of 0 passes the check, then stops the home network's dnsmasq

- **Evidence.** MCP `propose name-lookup {"dnssec":true,"servers":"9.9.9.9 dns.quad9.net","names_remembered":0}`
  is ready and writes `cache-size=0`, `dnssec` and both root anchors.
  `packages/router/src/jobs/name_lookup/mod.rs:92-100` allows 0. dnsmasq exits with "cannot
  reduce cache size from default when DNSSEC enabled" (dnsmasq.c), a check that runs after
  `--test` has already said "OK".
- **Why it matters.** Home DHCP and DNS stop until the keep window undoes the change, with a
  cause the owner cannot see.
- **Smallest fix.** Refuse a cache below 150 while DNSSEC is on.

### NW3-08 (Medium): Per-device VPN routing leaks IPv6, and a WireGuard client cannot carry only chosen devices

- **What happened.** (a) Road marks and road rules name a device by its IPv4 address, so its
  IPv6 traffic is never marked and the kill switch never sees it. (b) The WireGuard profile has
  no "routes in table N, never default" option, so a provider peer with `0.0.0.0/0` becomes the
  router's default for all traffic (NetworkManager's default for WireGuard).
- **Evidence.** MCP `propose gatekeeper` with `mark_rules "tv 10.77.0.50 any - road 1 only wg0"`:
  `ip saddr 10.77.0.50 ip daddr != {...} meta mark set meta mark & 0xf8ffffff | 0x01000000` and
  the kill switch `meta mark & 0x07000000 == 0x01000000 oifname != "wg0" drop`; no IPv6 or MAC
  match. `packages/router/src/jobs/tunnel/wireguard_nm.rs:466-495` writes no `ipv4.route-table`,
  `ipv4.never-default` or `wireguard.ip4-auto-default-route`.
- **Why it matters.** Standard J-05 (no leaks when a tunnel is down). Latent until the home has
  public IPv6, which batch 5 now offers.
- **Smallest fix.** Let a mark rule name a device by MAC (`ether saddr`, both families), or
  refuse an IPv4-only kill switch while home has global IPv6; add "table N, never default" to
  the WireGuard way.

### NW3-09 (Medium): Forced DNS covers IPv4 on `br-wick` only

- **Evidence.** MCP `propose name-lookup {"forced_dns":true,"refuse_dns_over_tls":true}`:
  `iifname "br-wick" meta nfproto ipv4 udp dport 53 fib daddr type != local redirect to :53`
  and the same for TCP. No IPv6 rule; guest, isolated and VLAN networks are not covered
  (`packages/router/src/jobs/name_lookup/forced.rs:80-95`).
- **Why it matters.** Once IPv6 is on, a television asking an IPv6 resolver escapes the
  blocklist and local names; other zones escape always.
- **Smallest fix.** Add the IPv6 redirect (or a forward reject of port 53 to non-local
  addresses for both families) for every inside zone.

### NW3-10 (Medium): Multi-WAN "roads back" covers only what the router sends; forwarded doors on the second uplink still answer through the first

- **What happened.** The rule is `from <uplink address> lookup <table>`. A reply from a home
  device to a door forwarded on uplink 2 carries the device's own address when it is routed;
  conntrack puts the uplink address back only at postrouting. So the rule never matches it.
- **Evidence.** `packages/router/src/jobs/load_balancing/roads_back.rs:1-12` says a forwarded
  door is covered; the rules it writes are source rules (test at `:216`). mwan3 uses a
  connection mark for this case. NW-02's rest: the gatekeeper and `wick_nat` follow only uplinks
  that hold a default route when the plan is made (`packages/router/src/jobs/gatekeeper/mod.rs:395-411`),
  and load balancing does not read the zones.
- **Smallest fix.** In the marks chain, set a `ct mark` per arriving uplink (in wick's bits),
  restore it to the packet mark on replies, and add one `fwmark` rule per uplink table.

### NW3-11 (Medium; not run on the board): Guests can look up the home's local names, and name changes do not reach the guest's dnsmasq

- **Evidence.** The name-lookup plan writes `/etc/NetworkManager/dnsmasq-shared.d/wick.conf`
  (`hostsdir=/etc/wick/dnsmasq/hosts.d`) and `wick-name-lookup.conf` (MCP `propose name-lookup`
  forced DNS). Every shared dnsmasq reads that folder, the guest's (`wick-net-guest`, shared,
  `home_network/nm_bridge.rs:505`) too. The plan restarts only `wick-lan`.
- **Why it matters.** Standard H-04 (local names stay local) and A-06 (guest isolation).
- **Smallest fix.** Give the guest network the pool's own dnsmasq with its own files, or keep
  home-only lines out of the shared folder.

### NW3-12 (Medium): A home VLAN can be put on the provider's cable

- **Evidence.** `packages/router/src/jobs/home_network/nm_bridge.rs:244` keeps only the first
  default-route device as the uplink; `packages/router/src/jobs/home_network/mod.rs:647-649`
  refuses only that port. With PPPoE (`ppp0` on `end0`), a tagged uplink (`end0.7`) or a spare
  uplink on a higher metric, `end0` passes.
- **Why it matters.** Home frames would leave tagged on the provider's wire.
- **Smallest fix.** Refuse every port that is an uplink's parent (`pppoe.parent`,
  `vlan.parent`) or holds a default route in any table (`firewall::roads_out`).

### NW3-13 (Low): RFC 6092 IPsec defaults and the REC-3 list

- **Evidence.** The forward chain (MCP `propose gatekeeper {"on":true}`) has no accept for ESP,
  AH, UDP 500 or HIP from the uplink to home IPv6. RFC 6092 REC-21, REC-22, REC-24 and REC-26
  say the default mode MUST NOT prohibit them (OpenWrt ships rules for ESP and ISAKMP). For
  REC-3, the "never from the internet" set is `{ ::1/128, ::ffff:0:0/96, fc00::/7, ff00::/8 }`;
  it lacks `2001:db8::/32`, `fec0::/10`, `::/96` and `2001:10::/28`.
- **Smallest fix.** Add the four prefixes; add a switchable accept for `esp`, `ah` and UDP 500
  to home IPv6.

### NW3-14 (Low): The beacon interval accepts up to 65535; the kernel refuses more than 10000

- **Evidence.** `packages/router/src/jobs/wireless_network/hostapd.rs:145-152` (`max: 65_535`).
  cfg80211 allows 10 to 10000 TU (kernel source, from memory; not run). hostapd would fail to
  start the access point; the keep window undoes it.
- **Smallest fix.** `max: 10_000`.

### NW3-15 (Low, conditional): A Tailscale exit node hides every wick routing rule

- **Evidence.** Rule 5270 `lookup 52` comes before wick's 9001 and 10000 ranges
  (`fixtures/board/ip-rule.json`). With an exit node, table 52 holds a default route, so road
  rules, kill-switch tables and roads back are never read. Neither the road-rules nor the
  load-balancing page warns when `ts_exit_node` is set.
- **Smallest fix.** Warn on both pages, and in the tunnel plan when road rules exist.

### NW3-16 (Low): The transmit-power cap misses the guest network

- **Evidence.** `packages/router/src/jobs/wireless_network/hostapd.rs:549-568` and
  `packages/router/src/programs/iw.rs:475-482` set power on `wlp3s0` only. The radio sets power
  per interface (`fixtures/board/iw-phy.txt:1750`), so `wlp3s0-guest` keeps full power.
- **Smallest fix.** Set it on the guest interface too after each restart, or on the phy.

### NW3-17 (Low): CAKE overhead default and download priorities

- **Evidence.** With an `overhead` keyword, CAKE stops counting the MAC header (tc-cake(8)), so
  the default `overhead 0` under-counts every packet; the help says 0 for Ethernet
  (`traffic_shaping/mod.rs:86`). DSCP is set in the forward hook, after the ingress CAKE has
  sorted downloads, and `wash` clears it (`traffic_shaping/cake.rs:210-250`,
  `traffic_shaping/table.rs:236`): priorities shape uploads only.
- **Smallest fix.** Offer presets (`ethernet`, `docsis`, `pppoe-ptm`); say priorities apply to
  uploads.

### NW3-18 (Low): The road-mark "inside" set holds the router's own Tailscale /32, not the tailnet

- **Evidence.** MCP gatekeeper `mark_rules`: `ip daddr != { 100.64.0.10/32, 172.17.0.0/16, 172.19.0.0/16, 172.18.0.0/16, 10.77.0.0/24 }`
  and `ip6 daddr != fd7a:115c:a1e0::10/128`. Home traffic to other tailnet devices is marked,
  and with "only wg0" dropped.
- **Smallest fix.** Use `100.64.0.0/10` and `fd7a:115c:a1e0::/48`.

### NW3-19 (Low): Blocked address lists do not cover the router's own traffic

- **Evidence.** MCP gatekeeper with `blocked_lists "bad"`: drops only in `input` (after the
  `established` accept) and `forward`; no `output` chain exists. The help says "addresses the
  router never talks to through the uplink, either way".
- **Smallest fix.** An `output` chain drop for each blocked list, or change the words.

### NW3-20 (Low): Blocking one site for one device restarts the whole home network and Wi-Fi

- **Evidence.** MCP `propose access-rules` (`sites`): step 3 runs `nmcli connection up wick-lan`
  and `systemctl restart hostapd@wlp3s0.service` to load one `nftset=` line. Name-lookup
  changes do the same.
- **Smallest fix.** Say "every device drops for a few seconds" in the step's notice; later, a
  dnsmasq of wick's own that restarts alone.

### NW3-21 (Low): 1:1 NAT never puts the outside address on the uplink

- **Evidence.** `packages/router/src/jobs/address_sharing/wick_table.rs:170-196` writes `dnat`
  and `snat` only; no address and no proxy ARP. It works only if the provider routes that
  address to the router, and the page does not say so.
- **Smallest fix.** Say it, or add the address to the uplink profile.

### NW3-22 (Low): The RADIUS client is minimal

- **Evidence.** `packages/router/src/jobs/wireless_network/hostapd.rs:798-805`: no
  `own_ip_addr` (the NAS-IP-Address defaults to 127.0.0.1), no `nas_identifier` without 802.11r,
  no accounting, one server.
- **Smallest fix.** `own_ip_addr` set to the home address, `nas_identifier`, optional
  accounting server.

### NW3-23 (Low): Two "not planned" reasons contradict the code

- **Evidence.** `packages/router/layouts/tabs.json:549` (Port Triggering) says UPnP/PCP covers
  the job, but UPnP/PCP is itself not planned. `tabs.json:433` (FreeRADIUS) says "Enterprise
  Wi-Fi with a RADIUS server is not planned", but WPA-Enterprise with an outside server is
  built.
- **Smallest fix.** Reword both.

## Parity checklist (145 rows)

I wrote these rows before opening `docs/parity.md` or the round-2 checklist (draft kept in my
scratch folder). Marks: **built** (code, tests, a plan I saw or a test's expected output, the
page draws, and it can be planned on a router wick set up), **partial** (built but blocked on
wick's own setup, missing a main part, or broken by a defect), **designed only**, **missing**,
**not planned** (with my view of the reason). "DD-WRT" and "OpenWrt" say whether that firmware
offers the feature in its stock web UI (DD-WRT v3 builds; LuCI 24.10 with its usual packages).
Scoring: built 1, partial 0.5, the rest 0. "R2 #" is the matching row of the round-2 checklist.

| # | Category | Feature | DD-WRT | OpenWrt | wick (judge) | Evidence / note | R2 # |
|---|---|---|---|---|---|---|---|
| 1 | WAN | DHCP client uplink | Y | Y | built | uplink cable and wifi-client (wifi-client adopted on the board) | 1 |
| 2 | WAN | Static IPv4 uplink | Y | Y | built | uplink cable `ipv4.method manual` (tests) | 2 |
| 3 | WAN | PPPoE | Y | Y | partial | pppoe way built and tested, but no uplink handover: can only be adopted, never chosen from cable or Wi-Fi (NW3-06); no MSS clamp under shared mode | 3 |
| 4 | WAN | PPTP / L2TP client | Y | Y | missing | no code | - |
| 5 | WAN | Wi-Fi as uplink (WISP) | Y | Y | built | wifi-client way, 0600 keyfile | 4 |
| 6 | WAN | LTE modem / USB tethering | Y | Y | partial | USB tether = cable; modem designed | 5 |
| 7 | WAN | MAC clone | Y | Y | built | cable way `cloned-mac-address`, unicast check (net.rs); not on PPPoE | 6 |
| 8 | WAN | WAN MTU | Y | Y | built | cable 1280-9000, PPPoE 1280-1492 | 7 |
| 9 | WAN | 802.1Q provider VLAN | Y | Y | partial | `wick-uplink-vlan` keyfile written without secrets, so mode 0644; NetworkManager ignores such keyfiles (NW3-04) | 8 |
| 10 | WAN | DHCP client options (hostname, vendor class, client ID) | Y | Y | missing | no field in any uplink way | - |
| 11 | WAN | Static IPv6 on the uplink | Y | Y | missing | uplink is always `ipv6.method auto` | - |
| 12 | WAN | IPv6 on WAN (SLAAC/DHCPv6, PD client) | Y | Y | built | NM `ipv6.method auto` + `shared` asks PD; unverified on a line with IPv6 | 9 |
| 13 | WAN | Captive-portal detection on uplink | N | Y | built | uplink internet check (204) | 10 |
| 14 | WAN | Uplink watchdog (act on dead WAN) | Y | Y | partial | health checks watch; acting waits for O19 | 88 |
| 15 | LAN/DHCP | LAN address and size | Y | Y | built | home-network, overlap checks | 11 |
| 16 | LAN/DHCP | DHCP range and lease time | Y | Y | built | dnsmasq way via handover (needs wick-dnsmasq@ unit on the board) | 12 |
| 17 | LAN/DHCP | Static leases | Y | Y | built | dhcp-hostsdir, unicast MACs | 13 |
| 18 | LAN/DHCP | Named DHCP options (router, DNS, domain, NTP, PXE boot) | Y | Y | built | `dhcp-option=tag:br-wick,...`, `dhcp-boot=` (proposed) | 14 |
| 19 | LAN/DHCP | Arbitrary DHCP options by number (121, 43, 252) | Y | Y | missing | options are a closed list | - |
| 20 | LAN/DHCP | Several LAN subnets with their own DHCP | Y | Y | built | extra NM-shared bridges; breaks when IPv6 is on (NW3-03) | 15 |
| 21 | LAN/DHCP | Bridge STP | Y | Y | built | main bridge only; extra networks always off | 16 |
| 22 | LAN/DHCP | Active lease list | Y | Y | built | address-pool, devices | 17 |
| 23 | LAN/DHCP | Local domain, DHCP names in DNS | Y | Y | built | `domain=home.arpa`, `local=/home.arpa/` | - |
| 24 | LAN/DHCP | DHCP relay | Y | Y | missing | no code | - |
| 25 | LAN/DHCP | TFTP server for PXE | N | Y | missing | options only; no `enable-tftp` | - |
| 26 | Wi-Fi | SSID, channel, width, country | Y | Y | built | hostapd file; centre index right | 18 |
| 27 | Wi-Fi | WPA2, WPA3-SAE, transition, PMF | Y | Y | built | `sae_require_mfp`, `transition_disable` (proposed) | 19 |
| 28 | Wi-Fi | Guest SSID (second BSS on its own bridge) | Y | Y | built | `bss=wlp3s0-guest`, `bridge=br-guest` (tests; board lacks br-guest) | 20 |
| 29 | Wi-Fi | Three or more SSIDs per radio | Y | Y | missing | main + guest only | - |
| 30 | Wi-Fi | Hidden SSID, client isolation | Y | Y | built | `ignore_broadcast_ssid`, `ap_isolate` | 21 |
| 31 | Wi-Fi | 802.11r fast roaming | Y | Y | built | FT-PSK with local key generation; no FT-SAE | 22 |
| 32 | Wi-Fi | 802.11k/v | Y | Y | built | `rrm_neighbor_report`, `bss_transition`; no beacon report | 22 |
| 33 | Wi-Fi | Mesh 802.11s, WDS, repeater bridge | Y | Y | not planned | radio has no 4-address/mesh mode (iw phy) -- accepted | 23 |
| 34 | Wi-Fi | Radio off by schedule | Y | Y | built | schedules + wireless on | 24 |
| 35 | Wi-Fi | MAC allow/deny list | Y | Y | not planned | 'MAC is easy to copy' -- partly accepted (owners use it as admission, not security) | 25 |
| 36 | Wi-Fi | Transmit power | Y | Y | built | `iw dev set txpower limit` mBm; guest BSS not capped (NW3-16) | 26 |
| 37 | Wi-Fi | Site survey | Y | Y | built | `iw scan ap-force`, own plan | 27 |
| 38 | Wi-Fi | WPS | Y | Y | not planned | PIN brute force (VU#723755) -- accepted | 28 |
| 39 | Wi-Fi | WPA-Enterprise with external RADIUS | Y | Y | built | `ieee8021x=1`, WPA-EAP; no own_ip_addr/NAS-ID/accounting; old passphrase leaks into the plan (NW3-02) | 29 |
| 40 | Wi-Fi | DFS-aware channel choice | Y | Y | built | `ieee80211h=1`, radar flags from iw phy | 30 |
| 41 | Wi-Fi | Beacon, DTIM, client limit | Y | Y | built | beacon upper bound 65535 > kernel 10000 (NW3-14) | - |
| 42 | Wi-Fi | Associated clients with signal | Y | Y | built | devices job, signal thresholds | - |
| 43 | Firewall | Default-deny zones, IPv4 and IPv6 | Y | Y | built | `wick_gatekeeper` input/forward drop (adopted off: NW-06) | 31 |
| 44 | Firewall | Open a port on the router | Y | Y | built | `open_doors` -> `tcp dport 443 accept` (proposed) | 32 |
| 45 | Firewall | Forward rules by host, port, protocol | Y | Y | partial | drop and reject rules work; accept rules into a home bridge meet NM's shared reject (NW3-01) | 33 |
| 46 | Firewall | Named zones (guest, isolated, extra) | N | Y | built | `zones` lines; isolated kind (proposed) | - |
| 47 | Firewall | SYN-flood limit, invalid drop | Y | Y | built | global SYN limit, `ct state invalid drop` | 34 |
| 48 | Firewall | Logging of drops | Y | Y | built | `limit rate 10/minute log prefix wick-drop` (proposed) | 35 |
| 49 | Firewall | IP sets, downloaded feeds, country blocking | Y | Y | built | interval sets, HTTPS feeds (proposed) | 36 |
| 50 | Firewall | Live ruleset view, foreign tables | Y | Y | built | gatekeeper live/foreign cards | 37 |
| 51 | Firewall | Anti-spoofing (BCP 38), both families | N | Y | built | `fib saddr . iif oif missing drop` (proposed) | 38 |
| 52 | Firewall | WAN ping answer switch | Y | Y | built | `answer_pings` | - |
| 53 | Firewall | Fail-closed at boot | N | Y | built | FAIL_CLOSED table, before-network unit | - |
| 54 | Firewall | Custom raw rules | Y | Y | not planned | injection risk -- accepted | - |
| 55 | NAT | Masquerade | Y | Y | built | nm-shared adopted; wick_nat | 39 |
| 56 | NAT | Port forward, single and range | Y | Y | partial | `wick_doors` built; refused on every home network wick can make (NM shared mode) (NW3-01) | 40 |
| 57 | NAT | DMZ host | Y | N | partial | same refusal (NW3-01) | 41 |
| 58 | NAT | Hairpin NAT | Y | Y | partial | same refusal (NW3-01) | 42 |
| 59 | NAT | UPnP IGD, NAT-PMP, PCP | Y | Y | not planned | 'any device could open doors' -- partly accepted (ACL-limited miniupnpd is the usual answer) | 43 |
| 60 | NAT | 1:1 NAT, static SNAT | Y | Y | partial | wick-table only; refused under shared mode, no handover (NW3-01) | 44 |
| 61 | NAT | Port triggering | Y | N | not planned | reason cites UPnP/PCP, itself not planned -- not accepted as written | 45 |
| 62 | NAT | MSS clamping | Y | Y | partial | wick-table only; refused under shared mode (NW3-01) | 46 |
| 63 | NAT | NAT helpers (FTP, SIP) | N | Y | missing | none, no page reason | - |
| 64 | NAT | Conntrack timeouts and size | Y | N | partial | read and warned against RFC 4787/5382; never set | - |
| 65 | IPv6 | ULA prefix | N | Y | built | /48 from 40 random bits | 47 |
| 66 | IPv6 | RA, SLAAC, RDNSS | Y | Y | built | `enable-ra`, `ra-param=br-wick,600,0`, RDNSS (proposed) | 48 |
| 67 | IPv6 | DHCPv6 server | Y | Y | built | `ra-stateless` / `slaac` range (proposed) | 49 |
| 68 | IPv6 | Prefix delegation downstream | Y | Y | built | NM `ipv6.method shared`; unverified on a line with IPv6 | 50 |
| 69 | IPv6 | IPv6 pinholes | N | Y | built | ct mark 0x08000000 at filter-10, gatekeeper accept (tests) | 51 |
| 70 | IPv6 | NPTv6, NAT66 | N | Y | designed only | D-5 | 52 |
| 71 | IPv6 | 6in4, 6rd | Y | Y | designed only | designed | 53 |
| 72 | IPv6 | A /64 for every LAN (RFC 7084 L-2) | N | Y | missing | extra networks get `ipv6.method disabled` | - |
| 73 | IPv6 | Transit ICMPv6 per RFC 4890 | N | Y | built | echo-request forward rule (proposed) | - |
| 74 | VPN | WireGuard server for phones | Y | Y | partial | reaches the router; home devices refused by NM's shared table (NW-01, NW3-01) | 54 |
| 75 | VPN | VPN client with policy routing and kill switch | Y | Y | partial | marks + rules + kill switch built; IPv4-only device match leaks IPv6 (NW3-08); no NAT on wg0 under wick-table | 55 |
| 76 | VPN | WireGuard pre-shared key | Y | Y | built | `preshared-key-flags=0`, hidden in plans | 58 |
| 77 | VPN | Peer config and QR code | Y | Y | built | new end, shown once | 58 |
| 78 | VPN | OpenVPN | Y | Y | not planned | 'WireGuard covers it' -- partly accepted (TCP/443 fallback, provider configs) | 56 |
| 79 | VPN | IPsec | N | Y | not planned | accepted for a home router | 57 |
| 80 | DNS | Upstream servers | Y | Y | built | `server=` | 60 |
| 81 | DNS | DNS over TLS | Y | Y | built | resolved-dot via handover; not run on board | 61 |
| 82 | DNS | DNS over HTTPS | Y | Y | designed only | designed (dnscrypt-proxy) | 62 |
| 83 | DNS | Local host names | Y | Y | built | hosts folder | 63 |
| 84 | DNS | Ad blocking by DNS | Y | Y | built | hosts + `local=/x/` for wildcard lists | 64 |
| 85 | DNS | Rebind protection | Y | Y | built | `stop-dns-rebind`, exceptions | 65 |
| 86 | DNS | DNSSEC validation | Y | Y | built | root anchors 20326, 38696; cache 0 accepted (NW3-07) | 66 |
| 87 | DNS | Forced DNS redirect | Y | N | built | `redirect to :53`, IPv4 and br-wick only (NW3-09) | 67 |
| 88 | DNS | Per-domain servers | Y | Y | built | `server=/corp.example/10.8.0.53` | 68 |
| 89 | DNS | Query log | N | Y | missing | 'Not yet' | - |
| 90 | DNS | CNAME, MX, SRV records | N | Y | missing | 'Not yet: other records' | - |
| 91 | QoS | SQM CAKE / HTB+fq_codel with overhead | Y | Y | built | cake egress; overhead default 0 (NW3-17) | 69 |
| 92 | QoS | Download shaping (IFB) | Y | Y | built | matchall mirred to wick-ifb | - |
| 93 | QoS | Per-device speed limits | Y | Y | built | nft policer, IPv4 only | 70 |
| 94 | QoS | Priority classes, DSCP | Y | Y | built | ef/af41/cs1 -> diffserv4; uploads only | 71 |
| 95 | QoS | ATM/PTM link layer | N | Y | built | `link` choice | - |
| 96 | VLAN/bridge | 802.1Q VLAN interfaces on LAN | Y | Y | built | `wick-vlan-<id>` port of a bridge | 72 |
| 97 | VLAN/bridge | Several bridges | Y | Y | built | `wick-net-<name>` | 73 |
| 98 | VLAN/bridge | Bonding | Y | N | not planned | one fixed + one USB port -- accepted | 74 |
| 99 | VLAN/bridge | Add an untagged cable port to a home network | Y | Y | missing | 'Not yet: joining a plain (untagged) cable port' | - |
| 100 | Routing | Static routes, IPv4 and IPv6 | Y | Y | built | road-map | 75 |
| 101 | Routing | Policy rules (ip rule) | Y | Y | built | road-rules 10000-19999 | 76 |
| 102 | Routing | Routing by port or protocol (fwmark) | Y | Y | built | marks 0x0N000000/0x07000000 (needs gatekeeper on) | 77 |
| 103 | Routing | Multi-WAN failover | N | Y | partial | metric failover; dead upstream waits for O19; forwarded-door replies leave by the wrong uplink (NW3-10) | 78 |
| 104 | Routing | Multi-WAN load sharing | N | Y | built | weighted ECMP, L4 hash | 79 |
| 105 | Routing | Dynamic routing (OSPF, BGP, Babel) | Y | Y | not planned | one road out per uplink -- accepted | 80 |
| 106 | Routing | IGMP proxy / multicast routing | Y | Y | not planned | 'no IPTV provider to test against' -- not accepted (a test limit, not a product reason) | - |
| 107 | Routing | Route table view | Y | Y | built | road-map, every table | - |
| 108 | Services | Dynamic DNS | Y | Y | partial | two providers (DuckDNS, deSEC), no AAAA, no custom URL | 81 |
| 109 | Services | ACME certificates | N | Y | designed only | later | 82 |
| 110 | Services | NTP client and time zone | Y | Y | built | system | 83 |
| 111 | Services | NTP server for the LAN | Y | Y | partial | chrony `allow` line with a trailing comment; option 42 never added (NW3-05) | 84 |
| 112 | Services | USB storage, Samba | Y | Y | not planned | later storage package -- accepted | 85 |
| 113 | Services | Wake-on-LAN | Y | Y | built | 102-byte magic packet to the subnet broadcast | 86 |
| 114 | Services | Captive portal for guests | Y | Y | not planned | walled guest network -- partly accepted | 87 |
| 115 | Services | Remote syslog | Y | Y | built | rsyslog omfwd with queue, `rsyslogd -N1` | 94 |
| 116 | Services | SNMP, collectd | Y | Y | not planned | JSON API and MCP serve reads -- partly accepted | 95 |
| 117 | Services | SSH server and keys | Y | Y | built | `01-wick.conf`, `sshd -t`, lock-out check | 100 |
| 118 | Services | Scheduled changes (cron) | Y | Y | built | schedules (systemd timers) | 104 |
| 119 | Monitoring | Connected devices | Y | Y | built | devices | 89 |
| 120 | Monitoring | Per-device usage (live) | N | Y | built | nft counters at filter+10 | 90 |
| 121 | Monitoring | Traffic history (monthly) | Y | Y | built | usage history | 91 |
| 122 | Monitoring | Connection list (conntrack) | Y | Y | built | off until asked | 92 |
| 123 | Monitoring | System log view | Y | Y | built | system logs | 93 |
| 124 | Monitoring | Firewall drop log view | Y | Y | built | gatekeeper drops (journalctl -k) | - |
| 125 | Monitoring | Realtime graphs | Y | Y | built | /graphs | 96 |
| 126 | Admin | Backup and restore | Y | Y | built | gpg and plain | 97 |
| 127 | Admin | Factory reset | Y | Y | built | per-job default plans, never a wipe | 98 |
| 128 | Admin | Firmware or package upgrade | Y | Y | partial | apt; wickd self-update refused until signed | 99 |
| 129 | Admin | HTTPS admin | Y | Y | built | A25 | 101 |
| 130 | Admin | Several admin users | N | Y | designed only | designed | 102 |
| 131 | Admin | Password change | Y | Y | built | admin-access | 103 |
| 132 | Admin | Reboot, scheduled reboot | Y | Y | built | system, schedules | - |
| 133 | Admin | Apply with automatic rollback | N | Y | built | keep window | 105 |
| 134 | Admin | Hostname, time zone | Y | Y | built | system | - |
| 135 | Admin | Remote administration | Y | Y | built | only over a chosen tunnel (admin_tunnels) -- the safer form | - |
| 136 | Admin | Scriptable API / CLI | Y | Y | built | JSON API, MCP (look/propose/apply/keep/undo) | - |
| 137 | Admin | Interface language choice | Y | Y | missing | English only | - |
| 138 | Diagnostics | Ping, traceroute, lookup | N | Y | built | diagnostics tools | 106 |
| 139 | Diagnostics | Speed test | Y | N | not planned | third-party servers -- accepted | 107 |
| 140 | Diagnostics | Packet capture | N | N | missing | none (neither offers it in the stock UI) | - |
| 141 | Access | Per-device internet hours | Y | Y | built | `ether saddr` + `meta day/hour`, UTC-correct (tests) | 108 |
| 142 | Access | Per-device website blocking | Y | N | built | dnsmasq `nftset` + timeout sets; IP-based | 109 |
| 143 | Access | Per-device port or service blocking | Y | Y | built | gatekeeper forward rules (by address) | - |
| 144 | Access | Keyword / URL-path blocking | Y | N | not planned | HTTPS hides paths -- accepted | - |
| 145 | Access | Admin access limited by source address | Y | Y | partial | by interface/zone, not by address | - |

## Parity summary

Percent = points on the rows that firmware offers, divided by how many it offers (in
brackets).

| Category | Rows | Built | Partial | Designed only | Missing | Not planned | vs DD-WRT | vs OpenWrt |
|---|---|---|---|---|---|---|---|---|
| WAN | 14 | 7 | 4 | 0 | 3 | 0 | 62 % (13) | 64 % (14) |
| LAN/DHCP | 11 | 8 | 0 | 0 | 3 | 0 | 80 % (10) | 73 % (11) |
| Wi-Fi | 17 | 13 | 0 | 0 | 1 | 3 | 76 % (17) | 76 % (17) |
| Firewall | 12 | 10 | 1 | 0 | 0 | 1 | 83 % (9) | 88 % (12) |
| NAT | 10 | 1 | 6 | 0 | 1 | 2 | 44 % (9) | 43 % (7) |
| IPv6 | 9 | 6 | 0 | 2 | 1 | 0 | 75 % (4) | 67 % (9) |
| VPN | 6 | 2 | 2 | 0 | 0 | 2 | 60 % (5) | 50 % (6) |
| DNS | 11 | 8 | 0 | 1 | 2 | 0 | 89 % (9) | 70 % (10) |
| QoS | 5 | 5 | 0 | 0 | 0 | 0 | 100 % (4) | 100 % (5) |
| VLAN/bridge | 4 | 2 | 0 | 0 | 1 | 1 | 50 % (4) | 67 % (3) |
| Routing | 8 | 5 | 1 | 0 | 0 | 2 | 67 % (6) | 69 % (8) |
| Services | 11 | 5 | 2 | 1 | 0 | 3 | 60 % (10) | 55 % (11) |
| Monitoring | 7 | 7 | 0 | 0 | 0 | 0 | 100 % (6) | 100 % (7) |
| Admin | 12 | 9 | 1 | 1 | 1 | 0 | 85 % (10) | 79 % (12) |
| Diagnostics | 3 | 1 | 0 | 0 | 1 | 1 | 0 % (1) | 100 % (1) |
| Access | 5 | 3 | 1 | 0 | 0 | 1 | 70 % (5) | 83 % (3) |
| **All** | **145** | **92** | **18** | **5** | **14** | **16** | **73 % (122)** | **72 % (136)** |

- Leaving out the 16 rows not planned on purpose: **83 % against DD-WRT** (107 rows) and
  **79 % against OpenWrt** (124 rows).
- The weakest categories are NAT (one built row of ten: everything but masquerade waits for
  NW3-01), VPN, WAN and Services. QoS and Monitoring are at full parity on my rows; Firewall is
  close.
- Where wick goes past both: per-device usage with monthly history, the guest wall on one page,
  multi-WAN in a DD-WRT-style layout, apply with automatic rollback, the network doctor, plans
  that show every command, and an MCP endpoint whose high-impact changes wait for the owner.

**The 16 rows not planned, and whether an expert accepts the reason**

| Row | Reason on the page (paraphrased) | Accepted? |
|---|---|---|
| Mesh, WDS, repeater | the radio lists only managed and AP modes (`iw phy`) | yes: a real platform limit |
| MAC allow list | a MAC address is easy to copy | partly: true as security, but owners use it as admission control |
| WPS | the PIN falls to about 11,000 guesses | yes |
| Custom raw rules | text would skip check and plan | yes |
| UPnP IGD, NAT-PMP, PCP | any device could open doors | partly: right as a default, but an allow-listed miniupnpd is the usual answer for consoles |
| Port triggering | "door forwarding and UPnP/PCP cover it" | no: UPnP/PCP is itself not planned (NW3-23) |
| OpenVPN | WireGuard and Tailscale cover it | partly: TCP 443 fallback and provider configs are real needs |
| IPsec | not a home job | yes |
| Bonding | one fixed and one USB port | yes |
| Dynamic routing | one road out per uplink | yes |
| IGMP proxy, multicast TV | no IPTV provider to test against | no: a test limit, not a product reason |
| USB storage, Samba | a later storage package | yes |
| Captive portal | the guest wall is enough | partly: venues need terms acceptance, not safety |
| SNMP, collectd | the JSON API and MCP serve reads | partly: monitoring systems speak SNMP |
| Speed test | needs a third party's servers | yes |
| Keyword or URL-path blocking | HTTPS hides paths | yes |

**The project's 109 rows, re-marked by me.** Same rows, same flags, same scoring as
`docs/parity.md` 3.3. My marks differ on 12 rows (next section). Result: **77 % against DD-WRT
(95 rows)** and **78 % against OpenWrt (102 rows)**, against the claimed 84 % and 83 %. By
category on those rows: WAN 83 / 85 %, LAN/DHCP 100 / 100 %, Wi-Fi 77 / 77 %, Firewall 93 / 94 %,
NAT 44 / 50 %, IPv6 75 / 71 %, VPN 50 / 40 %, DNS 89 / 88 %, QoS 100 / 100 %, VLAN/bridge
67 / 100 %, Routing 75 / 75 %, Services 50 / 44 %, Monitoring 86 / 88 %, Admin 93 / 83 %,
Diagnostics 0 / 100 %, Access 100 / 100 %. I reproduced the builders' own count from their
marks (83.7 % and 83.3 %), so the gap is the marks, not the arithmetic.

## Differences from the project's claim

Every row where my mark differs from `docs/parity.md` 3.3 "After batch 5", with evidence.

| R2 # | Feature | Project | Judge | Evidence |
|---|---|---|---|---|
| 3 | PPPoE | built | partial | no uplink handover: MCP `propose uplink {"way":"pppoe"}` refused (NW3-06) |
| 8 | 802.1Q-tagged WAN | built | partial | keyfile written 0644, NetworkManager will not load it (NW3-04) |
| 33 | Forward rules | built | partial | accepts into a home bridge meet NM's shared reject (NW3-01) |
| 40 | Port forward | built | partial | refused on every network wick makes (MCP door-forwarding, NW3-01) |
| 41 | DMZ host | built | partial | same (NW3-01) |
| 42 | Hairpin NAT | built | partial | same (NW3-01) |
| 44 | 1:1 NAT, SNAT | built | partial | refused under the `nm-shared` way; no handover (MCP, NW3-01) |
| 46 | MSS clamping | built | partial | refused under the `nm-shared` way (MCP, NW3-01) |
| 54 | WireGuard server for phones | built | partial | home devices unreachable (NW-01 still open, NW3-01) |
| 55 | VPN client, policy routing, kill switch | built | partial | IPv4-only device match leaks IPv6; no per-device WireGuard routing (NW3-08) |
| 81 | Dynamic DNS | built | partial | two providers, no AAAA, no custom URL (hosting `provider` choice: none, duckdns, desec) |
| 84 | NTP server for the LAN | built | partial | chrony line and option 42 (NW3-05) |
| 20 | Several SSIDs | built | built, split | the guest SSID is built; a third SSID is missing (my row 30) |
| 45 | Port triggering | not planned | not planned | same mark; I do not accept the reason (NW3-23) |
| 43 | UPnP, NAT-PMP, PCP | not planned | not planned | same mark; reason partly accepted |

Rows I added that the project's list does not have, all scored against wick: PPTP/L2TP client,
DHCP client options, static IPv6 uplink, arbitrary DHCP options by number, DHCP relay, TFTP
server, three or more SSIDs, NAT helpers, conntrack timeouts (partial), a /64 for every LAN,
DNS query log, CNAME/MX/SRV records, adding an untagged cable port to a home network, IGMP
proxy (not planned), interface language, admin access by source address (partial), packet
capture (neither firmware offers it). Wick-only rows I added: named zones, fail-closed boot,
transit ICMPv6, download shaping, ATM/PTM, route view, drop-log view, remote administration over
a tunnel, the API.

Rows where I agree with the project and the round-2 judge did not: #6, #7, #9, #12, #14, #15, #20 (the guest SSID), #22, #26,
#27, #29, #30, #35, #36, #38, #49, #50, #51, #58, #61, #66, #67, #68, #70, #71, #72, #73, #77,
#86, #91, #92, #94, #96, #98, #100, #101, #108, #109. Each has a plan I saw or a test's expected
output, and its page draws. Several of those (#9, #50, #51, #61) are still unverified on a real
line.

## Base-chain table

Every base chain any job writes, plus the foreign ones on the board
(`fixtures/board/nft-ruleset.json`). Priorities as nft(8) names them (`mangle` -150, `dstnat`
-100, `filter` 0, `srcnat` 100). Verified from MCP plans or the tests' expected text.

| Table | Owner | Chain | Hook | Priority | Policy | What it does |
|---|---|---|---|---|---|---|
| `inet wick_gatekeeper` | gatekeeper | `input` | input | filter (0) | drop | loopback; invalid drop; replies; admin doors only from lo, home, admin tunnels; bogons from the uplink; home and tunnel accept; SYN limit; DHCP/DHCPv6 replies; RFC 4890 ICMPv6; ND with hop limit 255; MLD from fe80::/10; pings; tunnel port; open doors; logged reject |
| | | `forward` | forward | filter (0) | drop | invalid drop; ULA boundary both ways; kill switches; blocked lists; replies; BCP 38 per network; bogons; owner's rules; `ct status dnat` accept; `ct mark & 0x08000000` accept; IPv6 echo to home; zone pairs; logged drop |
| | | `prerouting` | prerouting | filter (0) | accept | `fib saddr . iif oif missing drop` for every inside zone (DHCP `0.0.0.0` and DAD `::` first) |
| | | `marks` | prerouting | mangle (-150) | accept | `meta mark set meta mark & 0xf8ffffff \| 0x0N000000` (only with road rules) |
| `inet wick_gatekeeper` (fail-closed, boot only) | gatekeeper | `input`, `forward` | input, forward | filter (0) | drop | lo, br-wick, tailscale0, replies, DHCP, RFC 4890 |
| `inet wick_doors` | door forwarding | `dstnat` | prerouting | dstnat (-100) | accept | `iifname <uplinks> ... dnat ip to`; hairpin dnat; DMZ minus the router's doors and 68/546 |
| | | `srcnat` | postrouting | srcnat (100) | accept | hairpin `iifname home oifname home ct status dnat masquerade` |
| | | `pinholes` | forward | filter - 10 | accept | `ct state new ct mark set ct mark or 0x08000000` for IPv6 doors |
| `inet wick_nat` | address sharing (`wick-table`) | `dstnat` | prerouting | dstnat (-100) | accept | 1:1 `dnat` |
| | | `srcnat` | postrouting | srcnat (100) | accept | SNAT, 1:1 `snat`, then masquerade |
| | | `mss` | forward | mangle (-150) | accept | `tcp option maxseg size set rt mtu` both ways |
| `inet wick_guest` | guest network | `input` | input | filter (0) | accept | guests: DHCP, DHCPv6, DNS, ICMP; the rest rejected |
| | | `forward` | forward | filter (0) | accept | nothing new into guests; BCP 38; no private destinations; uplink only |
| `inet wick_access` | access rules | `forward` | forward | filter (0) | accept | `ether saddr ... meta day ... meta hour ... reject`; site sets |
| `inet wick_names` | name lookup | `prerouting` | prerouting | dstnat (-100) | accept | forced DNS `redirect to :53` (IPv4, br-wick) |
| | | `forward` | forward | filter (0) | accept | reject TCP/UDP 853 from home |
| `inet wick_usage` | usage | `count` | forward | filter + 10 | accept | per-address counters in dynamic sets |
| `inet wick_shaping` | traffic shaping | `shape` | forward | mangle (-150) | accept | per-device policers (IPv4); DSCP set |
| `ip nm-shared-br-wick` (one per shared bridge) | NetworkManager | `nat_postrouting` | postrouting | 100 | accept | masquerade the bridge's subnet |
| | | `filter_forward` | forward | 0 | accept | replies and the bridge's own traffic accepted, then **reject** anything else into or out of the bridge |
| `ip filter` (iptables-nft) | Docker, Tailscale | `INPUT`, `FORWARD`, `OUTPUT` | input, forward, output | 0 | accept | their own chains |
| `ip nat` (iptables-nft) | Docker, Tailscale | `PREROUTING`, `OUTPUT`, `POSTROUTING` | prerouting, output, postrouting | -100, -100, 100 | accept | Docker DNAT, Tailscale masquerade by mark |
| `ip6 filter` (iptables-nft) | Docker, Tailscale | `INPUT`, `FORWARD`, `OUTPUT` | input, forward, output | 0 | accept | their own chains |

What the order means, per hook:

- **forward:** -150 (`wick_shaping`, `wick_nat.mss`) → -10 (`wick_doors.pinholes`) → 0 (seven
  chains from six owners) → +10 (`wick_usage`). A drop or reject in any chain is final; an accept
  is not. NetworkManager's reject at 0 therefore vetoes every wick accept into a shared bridge
  (NW3-01). Usage counts only what passed (NW-12 fixed). Policers drop before the firewall
  decides, which is harmless.
- **prerouting:** -150 (`marks`) runs before the routing decision, as `fwmark` routing needs;
  -100 holds four NAT chains (`wick_doors`, `wick_nat`, `wick_names`, `ip nat`). The first chain
  that binds NAT for a new connection wins, and the order between tables at one priority is
  not defined. A 1:1 address, a door and the DMZ can match the same knock: which one wins is
  chance (Low; unreachable today because of NW3-01). Forced DNS and a hairpin door on port 53
  would race the same way.
- **postrouting:** three masquerade sources at 100 (`wick_nat`, `wick_doors`, NetworkManager)
  and Tailscale's; under shared mode only NetworkManager's and Tailscale's run.
- **output:** wick has no chain. The router's own traffic is not filtered (NW3-19).

**Marks.** No collision found.

| Bits | Kind | Owner | Set | Read |
|---|---|---|---|---|
| `0x00ff0000` | packet mark | Tailscale | `0x40000` in its forward chain; `0x80000` on its own sockets | rules 5210-5250; its masquerade |
| `0x07000000` | packet mark | wick road marks 1-7 | `wick_gatekeeper.marks`, masked so other bits stay | `ip rule fwmark 0x0N000000/0x07000000`; the gatekeeper's kill switch |
| `0x08000000` | connection mark | wick pinholes | `wick_doors.pinholes` (`ct mark or`) | `wick_gatekeeper.forward` |
| chosen by NetworkManager | packet mark | WireGuard full tunnel only | NetworkManager | NetworkManager's own rules (value unverified) |

Nothing in wick copies a connection mark to a packet mark or back. The road-rules check refuses
an owner's mask that touches wick's bits or another program's (`jobs/road_rules/mod.rs:452-466`).

## Policy-routing table

From `fixtures/board/ip-rule.json`, `ip-6-rule.json` and the jobs' code. IPv4 and IPv6 have
separate lists with the same shape.

| Priority | Selector | Action | Owner | Notes |
|---|---|---|---|---|
| 0 | all | lookup local | kernel | |
| 5210 | fwmark 0x80000/0xff0000 | lookup main | Tailscale | its own packets never enter table 52; wick can never misroute them |
| 5230 | fwmark 0x80000/0xff0000 | lookup default | Tailscale | |
| 5250 | fwmark 0x80000/0xff0000 | unreachable | Tailscale | |
| 5270 | all | lookup 52 | Tailscale | tailnet routes; with an exit node also a default route, which hides every rule below (NW3-15) |
| 9001 + n | from <uplink n address> | lookup 201 + n | load balancing (two or more uplinks) | replies the router itself sends; not forwarded doors (NW3-10) |
| 10000-19999 | from / to / iif / fwmark 0x0N000000/0x07000000 | lookup 1-252 (52 refused) | road rules | "else block" adds `unreachable` at N+1 |
| NetworkManager's | not fwmark X | lookup X | WireGuard full tunnel only (`0.0.0.0/0` behind its switch) | priority and value chosen by NetworkManager; unverified |
| 32766 | all | lookup main | kernel | load balancing's metrics and the weighted multipath route live here |
| 32767 | all | lookup default | kernel | |

Tables: `main`; `52` (Tailscale; road-map refuses it, `jobs/road_map/mod.rs:366-372`); `201+`
(one per uplink, a default route through that uplink only); the owner's `1-252`. The road-map
check names a table's owner from its routes' protocol, so it would let an owner reuse a load
balancing table whose routes carry `proto static`. Rule numbers are kept apart: wick's range
cannot hold 0, 32766 or 32767, and the load-balancing range sits between Tailscale's and the
road rules'.


## Per-job correctness (28 rows)

Scale: not acceptable / acceptable / strong / exemplary. "Light check" means I looked at the
page, the form and one plan or the tests, not every line.

| # | Job | Way(s) looked at | Verdict | Why (evidence) |
|---|---|---|---|---|
| 1 | uplink | wifi-client (adopted), cable, pppoe | acceptable | DHCP/static/MAC clone/MTU correct (`net.rs` unicast check, cable tests); PPPoE profile right (`pppoe.parent`, MTU/MRU 1492, password 0600) but not selectable (NW3-06); VLAN keyfile 0644 (NW3-04) |
| 2 | home-network | nm-bridge | acceptable | bridges and 802.1Q ports correct (`vlan.parent`, `connection.master`); overlap checks; shared mode only (NW3-01); VLAN guard misses uplink parents (NW3-12); other networks get no IPv6 and no STP |
| 3 | wireless-network | hostapd | acceptable | 802.11k/v/r, DFS (`ieee80211h=1`), SAE with `sae_require_mfp`, `transition_disable`, centre channels right; plan leaks the passphrase (NW3-02); beacon bound (NW3-14); guest power (NW3-16) |
| 4 | guest-network | nftables | strong | `wick_guest` verified by MCP: nothing new into guests, BCP 38, private and ULA destinations dropped, input limited to DHCP/DNS/ICMP; guests see home names through the shared folder (NW3-11) |
| 5 | ipv6 | nm-dnsmasq | acceptable | ULA from 40 random bits; RA router lifetime 0 (RFC 7084 G-4); lifetime 2700 s; DHCPv6 lines right; shared-folder `listen-address` (NW3-03); no prefix deprecation (L-13) or /64 per network (L-2) |
| 6 | tunnel | tailscale (adopted), wireguard-nm | strong | key never shown; PSK `preshared-key-flags=0`; new end shown once; Tailscale-safety tests; full tunnel behind a switch; per-device routing gaps (NW3-08) |
| 7 | address-pool | nm-shared, dnsmasq | strong | `dhcp-option=tag:<bridge>,...`, `dhcp-boot=`, unicast-only `dhcp-host`, handover never runs two DHCP servers (`dhcp-ignore=tag:br-wick` first); option 42 never fires (NW3-05) |
| 8 | name-lookup | upstream, resolved-dot | strong | root anchors 20326 and 38696; `stop-dns-rebind`; `server=/domain/ip`; DoT strict with SNI; Firefox canary; cache 0 with DNSSEC (NW3-07); forced DNS IPv4 only (NW3-09) |
| 9 | blocklist | dnsmasq-hosts | strong | HTTPS-only fetch with caps; `0.0.0.0`/`::`; wildcard lists as `local=/x/` (NW-13 fixed) |
| 10 | hosting | nm-dnsmasq-curl | acceptable | DDNS token only in a 0600 curl config, never in argv; two providers, no AAAA |
| 11 | road-map | iproute2 | strong | table 52 refused; changing the internet road behind a switch; every table shown |
| 12 | road-rules | iproute2-rules | strong | own range; kernel rules refused; foreign masks refused; `else block` as `unreachable`; IPv4-only device rules (NW3-08); no exit-node warning (NW3-15) |
| 13 | load-balancing | route-metric | acceptable | weighted multipath with L4 hash; a table and source rule per uplink; IPv6 costs follow IPv4; forwarded replies not covered (NW3-10); dead uplink waits for O19 |
| 14 | traffic-shaping | cake, htb-fq-codel | strong | CAKE `nat dual-srchost diffserv4` egress, IFB `ingress wash dual-dsthost`, queue built before the redirect; policers IPv4 only; overhead and download priorities (NW3-17) |
| 15 | gatekeeper | nftables | strong | see "What is genuinely good"; RFC 6092 IPsec defaults and REC-3 list (NW3-13); blocked lists skip output (NW3-19); global SYN limit (one knob for all sources) |
| 16 | door-forwarding | nftables | acceptable | rules correct and tested (dnat, hairpin masquerade, pinhole mark at filter-10, DMZ minus the router's doors and 68/546); IPv4 doors unreachable on wick's own networks (NW3-01) |
| 17 | address-sharing | nm-shared, wick-table | acceptable | `wick-table` correct (SNAT before masquerade, `rt mtu` clamp, follows every default route); unreachable (NW3-01); 1:1 address not added (NW3-21); RFC 4787 timers reported, not set |
| 18 | access-rules | nftables | strong | windows cut at UTC midnight with tests for New York and half-hour zones; `nftset=` syntax right for dnsmasq 2.90; whole-network restart per site (NW3-20) |
| 19 | devices | neighbours | strong | Wake-on-LAN: 6 x 0xFF then 16 x MAC, UDP 9 to the subnet broadcast |
| 20 | usage | nft-counters, link-counters | strong | counts at filter+10; connection list off until asked; nothing stored |
| 21 | diagnostics | tools | acceptable (light check) | ping, trace, lookup, bounded by parameters; no capture |
| 22 | health-checks | native-probes | acceptable (light check) | watches only; acting waits for O19 |
| 23 | system | systemd | strong | rsyslog `omfwd` with a 10000-line queue, checked with `rsyslogd -N1`; hostname and zone checked; the page's "RFC 5424" claim is inexact (omfwd's default template is the old format) |
| 24 | time-server | chrony | not acceptable | the only plan it makes writes a line chrony will not take, and the pool can never read it back (NW3-05) |
| 25 | software | apt | acceptable (light check) | package plans; wickd's own update refused until signed |
| 26 | backup | gpg, plain | acceptable (light check) | factory reset as per-job default plans, never a wipe |
| 27 | schedules | systemd-timers | acceptable (light check) | a schedule changes one job's settings at local times (OnCalendar) |
| 28 | admin-access | wickd | strong | SSH drop-in `01-wick.conf`, `sshd -t` before reload, password logins off only while a key is listed; admin doors pinned in the gatekeeper |

## Top 10 gaps an expert would still miss

Ranked by how often a home or small-office owner needs them. Each with the smallest job or way
that closes it.

1. **Port forwarding, DMZ, 1:1 NAT and reaching home over the tunnel, on wick's own setup.**
   Close: an address-sharing handover `nm-shared` → `wick-table` that also sets the bridge to
   `ipv4.method manual` and hands the pool to the dnsmasq way in the same plan; `nm-bridge`
   accepting a manual bridge (NW3-01).
2. **Choosing PPPoE or a tagged cable from the page.** Close: uplink handovers cable ↔ pppoe ↔
   wifi-client, and 0600 for every keyfile (NW3-06, NW3-04).
3. **"Only this device through the VPN", without leaks.** Close: mark rules by MAC for both
   families; a WireGuard "routes in table N, never default" option; a warning while a Tailscale
   exit node is set (NW3-08, NW3-15).
4. **Multi-WAN that holds forwarded doors and fails over on its own.** Close: a connection mark
   per arriving uplink in the gatekeeper's marks chain plus one `fwmark` rule per uplink table;
   the O19 decision for automatic take-out (NW3-10).
5. **IPv6 on every network, and renumbering.** Close: serve each bridge's IPv6 from the pool's
   own dnsmasq (fixes NW3-03), a /64 per network (RFC 7084 L-2), prefix deprecation (L-13), a
   static IPv6 uplink in the cable way.
6. **A full DHCP server.** Close: in the address pool's dnsmasq way, options by number (121, 43,
   252), `dhcp-relay`, and `enable-tftp` with a root folder.
7. **DNS depth.** Close: a query log switch, CNAME/MX/SRV lines, the designed DoH way
   (dnscrypt-proxy), and forced DNS for IPv6 and every inside zone (NW3-09).
8. **More Wi-Fi names and an admission list.** Close: a list of BSS sections in the hostapd way
   (three or more SSIDs, each to a zone), FT-SAE for WPA3, and a MAC allow list framed as
   admission, not security.
9. **Game consoles and calls behind NAT.** Close: an allow-listed UPnP/PCP way (miniupnpd, off
   by default, only named devices and port ranges, each mapping journaled), and conntrack
   helpers where the owner asks.
10. **Plain LAN ports and multicast.** Close: in `nm-bridge`, add an untagged cable port to a
    network (`nmcli connection add type ethernet ... master br-x`); then IGMP snooping/proxy and
    an mDNS reflector between chosen zones, so casting works across guest and VLAN networks.

## Round-2 re-check (NW-01 to NW-15)

| ID | Round 2 | Now | Evidence |
|---|---|---|---|
| NW-01 | Tunnel devices cannot reach home in shared mode, and nothing says so | **Partly fixed** | Said now: the tunnel job refuses `ts_offer` for a shared network (MCP) and the gatekeeper's Zones card warns. Not fixed: there is still no way to reach home devices, the advice ("share with wick's own table") has no plan behind it, and the `tunnel_to_home` plan's notice does not mention it (NW3-01). |
| NW-02 | Failover dropped by the gatekeeper and not shared by `wick_nat` | **Partly fixed** | `uplink_connections` adds every default-route device in any table (`jobs/gatekeeper/mod.rs:395-411`); `wick_nat` the same (`jobs/address_sharing/mod.rs:583`). An uplink with no default route when the plan is made is still in no zone; load balancing does not check zones (NW3-10). |
| NW-03 | Access windows on the wrong weekday outside UTC | **Fixed** | Windows cut at UTC midnight; tests `in_new_york_a_school_night_rule_is_loaded_on_the_next_utc_days` (`jobs/access_rules/nftables.rs:444`) and `a_window_matches_exactly_its_own_minutes_in_every_zone_and_on_either_kernel_clock` (`clock.rs:438`). |
| NW-04 | Fixed-address file moved; two jobs read the old one | **Fixed** | One reader, `dnsmasq::fixed_addresses`, used by door forwarding (`jobs/door_forwarding/nftables.rs:261`) and the home network (`jobs/home_network/nm_bridge.rs:267`). |
| NW-05 | No IPv6 egress, ingress or ULA boundary | **Fixed** | MCP gatekeeper: ULA dropped both ways on the uplink, home IPv6 out only from home prefixes, `fib` check in prerouting for every inside zone. REC-3's list is short (NW3-13). |
| NW-06 | Default state: uplink can reach sshd | **Partly fixed** | Still adopted off. The home page now lists the doors the uplink can knock on (tcp 22 sshd among them) and says to turn the gatekeeper on first (`GET /`). |
| NW-07 | DFS without `ieee80211h`, fixed capability text | **Fixed** | `ieee80211h=1` on radar channels; flags and widths read from `iw phy` (Wi-Fi sub-review, proposals on channel 100). |
| NW-08 | Transit ICMPv6 echo dropped | **Fixed** | `iifname <uplink> oifname "br-wick" icmpv6 type echo-request limit rate 1000/second accept` (MCP). |
| NW-09 | No per-uplink table or source rule | **Partly fixed** | Tables 201+ and rules 9001+ (`jobs/load_balancing/roads_back.rs`); forwarded doors' replies are not covered (NW3-10). |
| NW-10 | Dead upstream taken out only by a kept plan | **Not fixed** | Unchanged by decision O19 (`docs/parity.md` 3.3 "Partial"). |
| NW-11 | `rp_filter` read only from `conf/all` | **Fixed** | `conf/<interface>/rp_filter` read for each uplink and `iif` (`jobs/road_rules/iproute2_rules.rs:6-9`, `:41`). |
| NW-12 | Usage counts dropped packets | **Fixed** | `priority filter + 10` (`jobs/usage/nft_counters.rs:48`). |
| NW-13 | Wildcard blocklists applied as exact names | **Fixed** | Wildcard lists written as `local=/<name>/` (blocklist; DNS sub-review). |
| NW-14 | DoT without a battery clock could lock DNS and NTP | **Fixed** | Both DNS ways give the clock time servers by address (`jobs/name_lookup/dnsmasq_common.rs:58-63`); plans wait for a set clock. Minor: it mixes a leap-smearing and a non-smearing NTP provider. |
| NW-15 | `systemctl reload nftables` wipes NM's table | **Fixed** | The guide no longer adds an include to a file that flushes (`docs/manual/gatekeeper.md:256-262`); the page warns when it finds both lines. |

Summary: 9 fixed, 5 partly fixed, 1 not fixed (by decision), none regressed.

## Could not test, and why

- **Nothing ran on the board** (rules). Every claim about what NetworkManager 1.46, dnsmasq
  2.90, hostapd 2.10, chrony or the kernel will accept is from their documentation or source,
  and is marked "likely" or "unverified" where it decides a finding (NW3-03, NW3-04, NW3-05,
  NW3-07, NW3-14).
- **No `nft -c`, `dnsmasq --test`, `hostapd` or `chronyd` here.** None is on this Mac and
  installs are not allowed, so generated files were read, not loaded.
- **Simulated-board refusals.** Traffic shaping (no `modinfo` answers), IPv4 doors, 1:1 NAT,
  SNAT and the MSS clamp (shared mode), the guest Wi-Fi (no `br-guest`), PPPoE and the provider
  VLAN (no handover) could not be proposed on the server; I judged them from the code and the
  tests' expected output.
- **IPv6 from a provider.** The board's uplink has none, so prefix delegation, DHCPv6-PD,
  pinholes on a real prefix and RFC 7084 L-4 during start-up are unverified.
- **Two uplinks.** The simulated board has one default route, so failover and roads back were
  judged from code and tests.
- **Form posts.** Pages were fetched with GET; a POST without the page's CSRF token was
  refused (403), so changes were proposed through MCP instead.
- **Other round-3 reports** were not read (rules).

## What is genuinely good

Only what I verified.

- **The gatekeeper's rules** (MCP plans): RFC 4890 ICMPv6 set with rate limits, ND accepted only
  with hop limit 255, MLD only from link-local, DHCPv6 replies only from `fe80::/10`, the ULA
  boundary both ways, BCP 38 with `fib saddr . iif oif missing` for both families, admin doors
  pinned to interfaces "whatever address is knocked on", a fail-closed table at boot, a
  lock-out check before any plan, and a reason on every rule.
- **Mark discipline.** wick sets only `0x0f000000`, masks so Tailscale's `0x00ff0000` stays,
  refuses foreign masks and table 52, and proves the pinhole mark and its accept across two
  tables in one test (`door_forwarding/nftables.rs:603-650`).
- **Atomic, owned tables.** Each job owns one `inet` table, checked with `nft -c` on a copy and
  replaced in one transaction (`table X` / `delete table X` / `table X {...}`).
- **Access windows that are right in every time zone**, with tests (NW-03).
- **Batch-5 config that is protocol-correct:** hostapd 802.11k/v/r, DFS and SAE lines; CAKE
  with IFB in the right order; the DNSSEC root anchors including KSK-2024; `nftset=` syntax for
  dnsmasq 2.90; DoT strict with SNI; the DDNS token kept out of argv; the WireGuard PSK kept in
  the 0600 profile only; Wake-on-LAN's packet.
- **Honesty on the page.** Shared-mode blocks, double NAT, DoH limits and unverified board
  behaviour are said in plain words, and the project's own parity section asks for a judge's
  re-count.
- **The gates hold:** 1,337 tests pass, and every page I asked for answered 200.
