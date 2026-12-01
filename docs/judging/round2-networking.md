# Round 2: networking panel (Standards: networking correctness, and feature parity)

Judge: `networking` (a protocol-correctness engineer and a DD-WRT / OpenWrt parity expert,
working as one panel). Written 2026-12-01 UTC. Finding prefix `NW-`.

## Verdict

| Department | Scale | Verdict |
|---|---|---|
| Standards: networking correctness | not acceptable / acceptable / strong / exemplary | **acceptable** (strong in places) |
| Feature parity vs DD-WRT | percentage | **42 %** (47 % if what is "not planned" on purpose is left out) |
| Feature parity vs OpenWrt | percentage | **45 %** (49 % if "not planned" is left out) |

Why. The rules wick writes are, line by line, the rules an expert would write. The
gatekeeper is a correct `inet` default-deny table with invalid-drop, a SYN limit, the RFC 4890
local ICMPv6 set, hop-limit-255 neighbour discovery and link-local-only DHCPv6 replies. NAT,
hairpin, MSS clamping, CAKE with IFB, hostapd's 80 MHz centre indices, the SAE and PMF lines,
the ULA prefix with router lifetime 0, strict DNS over TLS, and the X25519 keys (RFC 7748
vectors) are right. Every table is replaced in one transaction after an `nft -c` check. The
design of one table per job is sound: the base-chain table below shows no ordering bug inside
wick's own tables. What holds the verdict at "acceptable" is the seams: between jobs, and with
the programs wick does not own. NetworkManager's shared table silently blocks the tunnel's
promise of reaching home (NW-01). Failover to a second uplink is thrown away by the
gatekeeper's frozen zones (NW-02). Access-rule windows land on the wrong weekday outside UTC
(NW-03). The address pool moved its fixed-address file, but two jobs still read the old one
(NW-04). IPv6 has no egress, ingress or ULA boundary filter yet (NW-05). None is Critical or
High. Parity is about 45 %: the jobs that exist are deep, but whole families an expert expects
are absent (PPPoE, VLANs, several SSIDs, 802.11r/k/v, DHCPv6 and prefix delegation, DoH and
DNSSEC, OpenVPN, per-device QoS, logs off the box).

Severity counts: **Critical 0, High 0, Medium 6, Low 9.**

## Build and environment

| Item | Value |
|---|---|
| Repository | `<local checkout>`, branch `dev/firmware` |
| Commit | `7738fa9401ab758c5532351d4664366c83bfdcd9` (`git rev-parse HEAD`) |
| Binary | prebuilt `wickd`, macOS arm64 release, SHA-256 `a29091a77b8ba67f6afe247872e56966fb8e0b7de3c28f7bcc320edbb0fe7bcd` (checked with `shasum -a 256`) |
| Judge role | networking correctness and feature parity |
| Dates (UTC) | 2026-12-01, about 04:30 to 05:45 |
| Port | 127.0.0.1:8215 only. Stopped at the end (`curl` to the port answers `000`; `pgrep` finds no wickd) |
| How it ran | `wickd --machine simulated --dev --settings <scratch>/settings --listen 127.0.0.1:8215`. For the round-1 re-check, also a settings folder whose state folder is not writable, in observe and in apply mode |
| What was run | `curl` of all 27 job pages; layout switch to the side menu through `POST /prefs`; MCP `tools/list`, `look` and 22 `propose` calls (no `apply`); `cargo test --workspace` (889 passed: 71 + 710 + 108) |
| Read | `docs/architecture.md`, `docs/standard.md` (sections 1, B, I, J), `docs/parity.md`, `docs/research/parity-sources.md`, the three layouts, every way that writes rules, routes, queues or configuration files, the board fixtures |
| Public sources | RFC 6092 and RFC 4890 (rfc-editor.org); Linux v6.8 `net/netfilter/nft_meta.c` and `net/ipv4/ip_output.c` (torvalds/linux tag v6.8 on raw.githubusercontent.com); the nft man page (netfilter.org). The hostapd.conf reference on w1.fi answered with a bot wall and was not read |

Path redacted on 2026-12-01 (private machine path).

## Findings, ranked

### NW-01 (Medium): Tunnel devices cannot reach home devices while the home network is in shared mode, and nothing says so

- **What happens.** The gatekeeper lets the tunnel zone reach home (`tunnel_to_home` is on by
  default, `packages/router/src/jobs/gatekeeper/mod.rs:635`; rule at
  `packages/router/src/jobs/gatekeeper/nftables.rs:320-322`). The tunnel job offers the home
  network to Tailscale, and says a WireGuard phone "can then reach home"
  (`packages/router/src/jobs/tunnel/wireguard_nm.rs:8`). But NetworkManager's own table on the
  board rejects every new forwarded connection into `br-wick` that did not start there. An
  accept in wick's table does not stop a reject in another table (architecture A22). So a
  WireGuard phone, or a Tailscale peer using the offered route, reaches the router but no home
  device.
- **Evidence.** `packages/router/fixtures/board/nft-ruleset.json`, table `ip nm-shared-br-wick`,
  chain `filter_forward` (hook forward, priority 0), in order: accept `ip daddr 10.77.0.0/24
  oifname "br-wick" ct state {established, related}`; accept `ip saddr 10.77.0.0/24 iifname
  "br-wick"`; accept `iifname "br-wick" oifname "br-wick"`; `iifname "br-wick" reject`;
  `oifname "br-wick" reject`. A new packet from `tailscale0` or `wg0` to 10.77.0.x matches only
  the last rule. MCP `propose` on `tunnel` with `ts_offer=10.77.0.0/24` returned one step,
  `tailscale set ... --advertise-routes 10.77.0.0/24`, and no notice. Door forwarding already
  detects this table (`packages/router/src/jobs/door_forwarding/mod.rs:296`; MCP refusal "table
  ip nm-shared-br-wick turns away every new connection into br-wick"). The knowledge is in the
  code; only one job uses it.
- **Why it matters.** Reaching home from outside is the main reason to run WireGuard on a
  router (standard J-03 expects the owner to be able to grant LAN access). The page and plan say
  it works; for IPv4 on the board as it runs today, it does not.
- **Smallest fix.** Move door forwarding's check into one helper on `nft::Ruleset` ("does a
  foreign table refuse new connections into this bridge?"). Call it from the tunnel job (a
  problem for `ts_offer` of a shared network, a notice on the WireGuard plan) and from the
  gatekeeper's zones card.

### NW-02 (Medium): Failover to a second uplink is dropped by the gatekeeper and not shared by wick's NAT table

- **What happens.** Load balancing gives each candidate uplink a cost, so the kernel moves to
  the next one when the first fails. The gatekeeper's forward rules name the uplink zone's
  interfaces, adopted once from the routes of that moment, and every interface in no zone meets
  the drop policy. On the board the zone holds only the hotel Wi-Fi, and the gatekeeper page
  already says the two Ethernet ports are "In no zone, so turned away", while load balancing
  lists them as uplinks. Wick's own NAT table has the same freeze: it masquerades only on the
  uplinks that held a default route when the plan was made.
- **Evidence.** `packages/router/src/jobs/gatekeeper/nftables.rs:317` (`pass(Zone::Home,
  Zone::Uplink, ...)` from the settings); `packages/router/src/jobs/gatekeeper/mod.rs:604-605`
  (uplink zone taken from `seen.uplinks_now` at adoption), `:755` and the test at `:1012`;
  `packages/router/src/jobs/address_sharing/wick_table.rs:150-156` (`oifname {uplink}` from
  `seen.uplinks_now`); `packages/router/src/programs/ip.rs:246-254` (only devices holding a
  default route now). MCP `look` on `load-balancing` lists `wlx020000000a90`, `end0` and
  `enx020000000e70`. `packages/router/src/jobs/load_balancing/route_metric.rs` reads no firewall
  table.
- **Why it matters.** The failover happens in the routing table and is then thrown away by the
  firewall (or leaves without NAT under the wick-table way). The owner sees failover on and loses
  the internet exactly when the first uplink dies (standard I-05: no fall-through to an
  unintended path).
- **Smallest fix.** In load balancing's check, read `wick_gatekeeper` (A23) and refuse, or warn
  about, any listed uplink that is not in the uplink zone. In `wick_table.rs`, masquerade on
  every interface of the uplink zone (or `oifname != { home networks }`), not only today's
  default-route devices.

### NW-03 (Medium): Access-rule windows fire on the wrong weekday in time zones other than UTC

- **What happens.** Each window is written in local time as `meta day {...} meta hour
  "21:00:00"-"23:59:59"`. nft turns `hour` into UTC when it loads the file, but not `day`. In the
  kernel, the hour is compared in UTC and the weekday with the kernel's `sys_tz` offset, which
  systemd leaves at 0 when the hardware clock keeps UTC (the board: `LocalRTC=no`). So the day is
  judged in UTC and the hour in shifted UTC. West of UTC, a whole evening window moves to the day
  before: in New York, "Mon-Fri 21:00-23:59" matches Sunday to Thursday evenings. East of UTC,
  the hour after local midnight is missed or added.
- **Evidence.** `packages/router/src/jobs/access_rules/mod.rs:125-137` (pieces in local time).
  `packages/router/src/clock.rs:28-29` says "the kernel compares times in UTC; nft turns the local
  times ... into UTC", which holds for the hour only. Linux v6.8 `net/netfilter/nft_meta.c`:
  `nft_meta_weekday()` subtracts `sys_tz.tz_minuteswest`; `nft_meta_hour()` calls
  `time64_to_tm(secs, 0, ...)`. MCP `propose` on `access-rules` with
  `tablet 02:00:00:00:00:0e mon-fri 21:00-07:00` produced the two local-time pieces (Mon-Fri
  21:00-23:59:59, Tue-Sat 00:00-06:59:59). The board itself is in `Etc/UTC`
  (`fixtures/board/timedatectl.txt`), so it is not affected.
- **Why it matters.** School-night limits are what this page is for. For most owners the rule
  silently guards the wrong nights.
- **Smallest fix.** Turn the window into UTC in wick (shift days and hours by the zone's current
  offset, split at UTC midnight) and load it with `env TZ=UTC0 nft -f <file>`, so nft does not
  shift again; re-plan at each daylight-saving change (the page already says the rules drift
  then). Or let the schedules job switch the rule at local times; systemd's `OnCalendar=` is
  local-time correct.

### NW-04 (Medium): The address pool moved its fixed-address file; door forwarding and the home network still read the old one

- **What happens.** The NetworkManager way of the address pool now writes fixed addresses to
  `/etc/wick/dnsmasq/dhcp-hosts.d/address-pool`, and deletes the old
  `/etc/NetworkManager/dnsmasq-shared.d/wick-fixed-addresses.conf` on its next change. The home
  network reads only the old file for its "a new home address must not strand fixed addresses"
  check. Door forwarding reads the old file and the dnsmasq way's files, not the new one.
- **Evidence.** `packages/router/src/jobs/address_pool/nm_shared.rs:58` (new path), `:62` (old
  path), `:354` (`Command::remove_file(OLD_FIXED_FILE)`);
  `packages/router/src/jobs/home_network/nm_bridge.rs:42`, `:163-164` (old path only);
  `packages/router/src/jobs/door_forwarding/nftables.rs:44`, `:59`, `:84`. MCP `propose` on
  `address-pool` with `02:00:00:00:00:0e 10.77.0.50 console` writes
  `/etc/wick/dnsmasq/dhcp-hosts.d/address-pool`; MCP `propose` on `door-forwarding` for
  10.77.0.50 answers "10.77.0.50 is not a fixed address yet".
- **Why it matters.** After the first pool change, moving the home network to a new subnet is no
  longer stopped when it would orphan every reservation; and doors to reserved devices are
  refused for a wrong reason. It is the cross-job drift A23 depends on never happening.
- **Smallest fix.** One public constant for the fixed-address file in `programs/dnsmasq.rs`, used
  by all three jobs, and one test that a pool plan's file is the file the other two read.

### NW-05 (Medium): No IPv6 egress, ingress or ULA boundary filter; the page says rp_filter covers it

- **What happens.** The forward chain accepts anything from a home interface to the uplink
  (`iifname "br-wick" oifname <uplink> accept`), with no source check, for both families. No rule
  keeps unique-local traffic (fc00::/7) off the uplink, and no reverse-path rule exists in
  nftables (`fib saddr . iif oif missing drop`). The gatekeeper page says BCP 38 is the kernel's
  `rp_filter`. But `rp_filter` is IPv4 only, and on the board it is 2 (loose), which only asks
  that some route back exists; with a default route nearly everything passes.
- **Evidence.** `packages/router/src/jobs/gatekeeper/nftables.rs:305-330`;
  `packages/router/src/jobs/gatekeeper/mod.rs:653` (the rp_filter sentence);
  `packages/router/fixtures/board/proc-rp-filter-all.txt` (`2`); the ipv6 job gives the home a
  ULA (`packages/router/src/jobs/ipv6/nm_dnsmasq.rs:131-155`). RFC 6092 section 3.1: REC-3
  (addresses forbidden on the Internet), REC-5 (outbound source must be in the interior prefix),
  REC-6 (inbound source must not be the interior prefix), REC-7 (ULA does not cross by default).
  Standard B-09. For IPv4 on the board, NetworkManager's table does it by accident (it rejects
  `iifname "br-wick"` unless `ip saddr 10.77.0.0/24`).
- **Why it matters.** Latent today (the hotel uplink has no IPv6). With a delegated prefix,
  spoofed sources and ULA traffic would leave the home unfiltered.
- **Smallest fix.** In `forward`: drop `ip6 saddr fc00::/7` and `ip6 daddr fc00::/7` across the
  uplink; drop uplink-bound IPv6 whose source is not a home prefix (a named set the ipv6 job
  fills). Add a `prerouting` filter chain with `fib saddr . iif oif missing drop` for both
  families. Remove the rp_filter sentence.

### NW-06 (Medium): In the default state the uplink can reach sshd; B-01 depends on the owner turning the gatekeeper on

- **What happens.** The gatekeeper is adopted "off", because nothing of wick's runs yet. On the
  board the only tables are NetworkManager's (no input chain), Docker's and Tailscale's (input
  policy accept), and `sshd` listens on every address, so the hotel network can reach port 22.
- **Evidence.** `packages/router/src/jobs/gatekeeper/nftables.rs:368-373` (test
  `the_board_adopts_the_gatekeeper_off_with_its_zones`); `fixtures/board/ss-tulpn.txt` (sshd on
  0.0.0.0:22 and [::]:22); `fixtures/board/nft-ruleset.json` (`ip filter INPUT` policy accept).
  Standard B-01 (a Critical criterion) asks for WAN input dropped "in the default state".
- **Why it matters.** It is a stated design (observe first, adopt what runs; architecture O12),
  so I do not rate it higher. Still, the networking default is open until the owner acts.
- **Smallest fix.** Show the "turn the gatekeeper on" plan on the home page whenever the uplink
  can reach an admin door; adopt it "on" when no other table guards input on the uplink.

### NW-07 (Low): Radar (DFS) channels are offered without `ieee80211h=1` and without asking the radio; capability flags are fixed text

- **What happens.** The channel list includes 52 to 144, with a warning about the radar wait. The
  hostapd file never sets `ieee80211h=1`, and the radio's channel flags are never read. The
  board's radio has a self-managed regulatory domain, typical of client chips that cannot do radar
  detection as an access point. The HT, VHT and HE capability strings are constants that match the
  board's radio, not read from `iw phy`.
- **Evidence.** `packages/router/src/jobs/wireless_network/mod.rs:90-95`;
  `packages/router/src/jobs/wireless_network/hostapd.rs:58-59`, `:251-300`. MCP `propose` with
  `channel=100` wrote `channel=100`, `vht_oper_centr_freq_seg0_idx=106`, and no `ieee80211h` line.
  `fixtures/board/iw-reg.txt`: `phy#0 (self-managed)` with DFS ranges. The hostapd.conf
  reference could not be fetched (bot wall), so the `ieee80211h` requirement is the panel's
  knowledge, not a citation.
- **Why it matters.** Such a plan fails at apply; undo restores the old file, but Wi-Fi is off for
  over a minute and the owner learns little.
- **Smallest fix.** Read `iw phy` channel flags and offer only channels the radio may start a
  network on; write `ieee80211h=1` on radar channels; derive `ht_capab` and `vht_capab` from the
  same answer.

### NW-08 (Low): Transit ICMPv6 Echo Request from the uplink is dropped

- **What happens.** The forward chain has no ICMPv6 rule. Errors pass as `related`, but an echo
  request to a home device's global address meets the drop policy.
- **Evidence.** `packages/router/src/jobs/gatekeeper/nftables.rs:305-330`. RFC 4890 section 4.3.1
  lists Echo Request (128) and Echo Reply (129) as transit traffic that must not be dropped;
  OpenWrt's default has a rate-limited "Allow-ICMPv6-Forward" (standard B-01, "Why").
- **Smallest fix.** `iifname <uplink> icmpv6 type echo-request limit rate <icmp_per_second>/second
  accept` in `forward`, under the existing "answer pings" switch.

### NW-09 (Low): Multi-WAN has no per-uplink table or source rule

- **What happens.** Load balancing sets only metrics and one weighted multipath route in `main`.
  Packets whose source is a non-primary uplink's address (replies to a connection that came in on
  it, a tunnel bound to it) leave by the cheapest uplink with the wrong source, and that provider
  drops them.
- **Evidence.** `packages/router/src/jobs/load_balancing/route_metric.rs:1-29` (no `ip rule`);
  the mwan3 model named in `docs/parity.md` ("ip rules, fwmarks, health pings").
- **Smallest fix.** One table per uplink and `ip rule add priority <in wick's range> from
  <uplink address> lookup <table>`, made by load balancing inside the road rules' range.

### NW-10 (Low): A dead upstream is taken out only by a plan the owner applies and keeps

- **What happens.** Health checks mark an uplink down; load balancing uses that in its next plan,
  which still needs Apply and Keep. mwan3 acts by itself.
- **Evidence.** `docs/architecture.md` section 7 ("The checks only watch; recovery actions are
  later"); `packages/router/src/jobs/load_balancing/mod.rs:22-30`; MCP `look` on load balancing.
- **Smallest fix.** Let the schedules runner propose the load-balancing plan when a bound check
  changes state, approved once by the owner for that kind of change.

### NW-11 (Low): The reverse-path filter is read only from `conf/all`

- **What happens.** The road-rules page warns about strict `rp_filter` from
  `/proc/sys/net/ipv4/conf/all/rp_filter` only. The kernel uses the larger of `all` and the
  interface's own value, so a strict uplink is missed.
- **Evidence.** `packages/router/src/jobs/road_rules/iproute2_rules.rs:32`, `:245`; Linux
  `Documentation/networking/ip-sysctl.rst`, `rp_filter` (the maximum of `conf/all` and
  `conf/<interface>` is used).
- **Smallest fix.** Also read `conf/<interface>/rp_filter` for each uplink and each `iif` a rule
  names.

### NW-12 (Low): Usage counts packets the firewall then drops

- **What happens.** The counting chain hooks `forward` at priority `mangle` (-150), before the
  gatekeeper, guest and access-rule chains at `filter` (0). A device blocked by an access rule
  still "uses" every byte it tries to send.
- **Evidence.** `packages/router/src/jobs/usage/nft_counters.rs:139`; base-chain table below.
- **Smallest fix.** Hook the count chain at `priority filter + 10`: a drop in an earlier chain is
  final, so only traffic that passed is counted.

### NW-13 (Low): Wildcard blocklists are applied as exact names

- **What happens.** OISD "domainswild2" and Hagezi "wildcard" lists mean "this name and every name
  under it". The hosts-file way matches each name exactly, so `x.tracker.example` passes when the
  list names `tracker.example`.
- **Evidence.** `packages/router/src/jobs/blocklist/mod.rs:126-127`; the manual says so
  (`docs/manual/blocklist.md:37-39`).
- **Smallest fix.** For wildcard lists, write `local=/<name>/` lines in a dnsmasq drop-in (a
  restart, high impact), or offer only exact-name lists until then.

### NW-14 (Low; not verified on the board): DNS over TLS with no battery clock can lock DNS and NTP after a long power-off

- **What happens.** The DoT way refuses to plan until the clock is synced, but once kept, the
  resolved drop-in stays across reboots. The board's hardware clock reads 1970. If the restored
  clock (timesyncd's saved time) is before a server certificate's start, TLS fails, every lookup
  fails, and timesyncd cannot resolve its NTP server's name.
- **Evidence.** `packages/router/src/jobs/name_lookup/resolved_dot.rs:20-27`;
  `fixtures/board/timedatectl.txt` (`RTCTimeUSec=Thu 1970-01-01 ...`).
- **Smallest fix.** When DoT is on, also write a timesyncd drop-in with an NTP server given by
  address, and say why on the page.

### NW-15 (Low): A later `systemctl reload nftables` wipes NetworkManager's sharing table

- **What happens.** The guide adds wick's include to Ubuntu's `/etc/nftables.conf`, which starts
  with `flush ruleset`, and calls that "fine at boot". At boot it is. A reload or restart later
  (by the owner or a package) also flushes NetworkManager's shared NAT, Docker's and Tailscale's
  tables, and the home loses the internet until NetworkManager re-activates the profile.
- **Evidence.** `docs/manual/gatekeeper.md:94-108`. Wick's own files already replace only their
  own table (`table X` / `delete table X` / `table X {...}`,
  `packages/router/src/programs/nft.rs:553-561`), so the flush is not needed.
- **Smallest fix.** Tell the owner to drop `flush ruleset` from the boot file, or ship a boot file
  that holds only the include line.

## Base-chain table

Every base chain on the board once all wick tables are loaded. Wick's chains come from the plans
(MCP `propose`) and the code; the others from `fixtures/board/nft-ruleset.json`. Priorities:
`mangle` = -150, `dstnat` = -100, `filter` = 0, `srcnat` = 100.

| # | Table | Chain | Hook | Priority | Policy | What it can decide | Source |
|---|---|---|---|---|---|---|---|
| 1 | `inet wick_gatekeeper` | `input` | input | filter (0) | **drop** | accept, drop, reject | `gatekeeper/nftables.rs:202` |
| 2 | `inet wick_gatekeeper` | `forward` | forward | filter (0) | **drop** | accept, drop | `gatekeeper/nftables.rs:306` |
| 3 | `inet wick_guest` | `input` | input | filter (0) | accept | reject guests | `guest_network/nftables.rs:167` |
| 4 | `inet wick_guest` | `forward` | forward | filter (0) | accept | drop guests | `guest_network/nftables.rs:192` |
| 5 | `inet wick_access` | `forward` | forward | filter (0) | accept | reject by MAC and time | `access_rules/nftables.rs:160` |
| 6 | `inet wick_usage` | `count` | forward | mangle (-150) | accept | none (counts) | `usage/nft_counters.rs:139` |
| 7 | `inet wick_nat` | `mss` | forward | mangle (-150) | accept | none (MSS rewrite) | `address_sharing/wick_table.rs:158` |
| 8 | `inet wick_doors` | `dstnat` | prerouting | dstnat (-100) | accept | dnat | `door_forwarding/nftables.rs:233` |
| 9 | `inet wick_doors` | `srcnat` | postrouting | srcnat (100) | accept | masquerade (hairpin) | `door_forwarding/nftables.rs:234` |
| 10 | `inet wick_nat` | `srcnat` | postrouting | srcnat (100) | accept | masquerade | `address_sharing/wick_table.rs:151` |
| 11 | `ip nm-shared-br-wick` | `filter_forward` | forward | 0 | accept | **reject** into and out of `br-wick` | NetworkManager |
| 12 | `ip nm-shared-br-wick` | `nat_postrouting` | postrouting | 100 | accept | masquerade 10.77.0.0/24 | NetworkManager |
| 13 | `ip filter` | `INPUT` | input | 0 | accept | Tailscale `ts-input` (drops 100.64/10 not from `tailscale0`) | iptables-nft |
| 14 | `ip filter` | `FORWARD` | forward | 0 | accept | Docker chains, `ts-forward` | iptables-nft |
| 15 | `ip filter` | `OUTPUT` | output | 0 | accept | none | iptables-nft |
| 16 | `ip nat` | `PREROUTING` | prerouting | -100 | accept | Docker DNAT | iptables-nft |
| 17 | `ip nat` | `OUTPUT` | output | -100 | accept | Docker DNAT | iptables-nft |
| 18 | `ip nat` | `POSTROUTING` | postrouting | 100 | accept | Docker and Tailscale masquerade | iptables-nft |
| 19 | `ip6 filter` | `INPUT`, `FORWARD`, `OUTPUT` | input, forward, output | 0 | accept | Tailscale | iptables-nft |

What the table shows:

- **Forward, priority 0: five chains (2, 4, 5, 11, 14).** Their order at one priority is not
  defined. It does not matter here: only the gatekeeper has a drop policy, and every other chain
  only drops, rejects or accepts. A packet must pass all five; an accept in one never saves it
  from another. The order changes only counters and which refusal is sent. No bug.
- **The consequence of "a drop in any table wins".** Row 11 rejects new connections into
  `br-wick`. Door forwarding knows this and refuses (`door_forwarding/mod.rs:296`); the tunnel and
  the gatekeeper's tunnel-to-home rule do not (NW-01).
- **Forward, priority -150 (rows 6, 7).** No verdicts, so they are safe; but counting before the
  filter counts dropped packets (NW-12).
- **Prerouting -100 (rows 8, 16).** Both are NAT chains at one priority. The first chain to set a
  binding wins. Door forwarding refuses doors the router itself listens on (read from `ss`), which
  covers Docker's ports while docker-proxy runs; with Docker's userland proxy off, a clash would not
  be seen (not tested).
- **Postrouting 100 (rows 9, 10, 12, 18).** All masquerade to the uplink's address, so the first
  binding is right whichever runs first. Hairpin is right: NetworkManager's rule skips
  `ip daddr 10.77.0.0/24`, and wick's hairpin rule catches it. Wick matches `iifname` in
  postrouting; in Linux v6.8 `ip_output()` passes `indev = skb->dev` to `NF_INET_POST_ROUTING`, and
  `nft_meta.c` puts no hook limit on `iifname`, so the rule works for forwarded packets (verified in
  source).
- **Conntrack.** The gatekeeper accepts `ct status dnat`. That lets door forwarding through, and
  also every Docker-published port from the uplink (rows 16, 14). That is Docker's intent, but the
  zones card's "uplink: nothing new" is then not literally true.
- **Missing chains.** No `prerouting` filter (no `fib` reverse-path rule, NW-05); no `output`
  filter (the router's own traffic is not limited, the same as OpenWrt's default).

## Policy-routing table

From `fixtures/board/ip-rule.json`, `ip4-route-all.json` and the road rules and load balancing
code.

| Priority | Selector | Action | Owner | Notes |
|---|---|---|---|---|
| 0 | all | lookup `local` | kernel | |
| 5210 | fwmark 0x80000/0xff0000 | lookup `main` | Tailscale | Tailscale's own packets skip table 52 |
| 5230 | fwmark 0x80000/0xff0000 | lookup `default` | Tailscale | |
| 5250 | fwmark 0x80000/0xff0000 | unreachable | Tailscale | |
| 5270 | all | lookup `52` | Tailscale | Holds only tailnet routes today. With an exit node it holds a default route and wins over every wick rule below |
| 10000-19999 (parameters, 1 to 32765) | from, to, iif, fwmark | lookup 1-252 or `main`; "else block" adds `unreachable` at N+1 | wick road rules | `road_rules/mod.rs:52-70`, `iproute2_rules.rs:91-120` |
| 32766 | all | lookup `main` | kernel | NetworkManager default routes (metric 100 on the board); load balancing's shared road is `proto static metric 50` here |
| 32767 | all | lookup `default` | kernel | |

Checks:

- **No collision.** Wick's default range sits between Tailscale's and the kernel's. The page
  names each foreign rule's owner (`road_rules/mod.rs:316-325`) and never changes it.
- **Marks.** Tailscale owns mask 0xff0000 (0x40000 for routed traffic, 0x80000 for its own).
  Wick sets no marks yet (architecture O17); a road rule whose mark shares bits with a foreign mask
  is refused (`road_rules/mod.rs:343-347`). Good (I-05).
- **Tables.** Road map refuses a table whose routes another program made; table 52's routes carry
  no protocol and are treated as foreign (`road_map/mod.rs:365-373`). Good.
- **Edge.** If the owner moves wick's range over 5210-5270, Tailscale's rules become "wick's"; only
  the lone-`unreachable` check (`iproute2_rules.rs:259-271`) stops a plan from deleting them, and its
  message does not name Tailscale. Low; a direct refusal would be clearer.
- **Exit node.** Because 5270 comes first, no wick rule can send a device around a Tailscale exit
  node. The road rules page should say so.
- **Kill switch (J-05).** `else block` puts `unreachable` with the same selectors at N+1: when
  table N has no route, the packet stops instead of falling to `main`. Correct.
- **Multi-WAN.** No per-uplink tables or source rules (NW-09). Hash policy is 0 on the board;
  sharing sets 1 (per flow, never per packet).
- **rp_filter.** Loose (2) on the board, which is right for policy routing; read only from `all`
  (NW-11).

## Per-job correctness table

Scale: not acceptable / acceptable / strong / exemplary. "Spec" names what the produced
commands and files were checked against.

| # | Job | Ways | What was checked (spec) | Verdict | Notes |
|---|---|---|---|---|---|
| 1 | wireless-network | hostapd, nm-hotspot | hostapd keys; HT40+/- rule; 80 MHz centre index (36 to 42, 100 to 106, 149 to 155; plans checked); SAE, `ieee80211w=2` for WPA3, transition with `sae_require_mfp=1`, `sae_pwe=2`; 802.11d | acceptable | NW-07. One SSID only. The hotspot way says honestly what NetworkManager cannot do |
| 2 | home-network | nm-bridge | `nmcli connection modify ipv4.addresses bridge.stp`, then `up`, then hostapd restart to re-join the bridge | acceptable | NW-04 (reads the old fixed-address file) |
| 3 | uplink | cable, wifi-client | NM keyfile mode 0600 for the Wi-Fi password; `nmcli --wait`; DHCP option 121 warning (TunnelVision, `uplink/mod.rs:503`) | strong | No PPPoE, MTU, MAC clone, VLAN or IPv6 settings |
| 4 | address-pool | nm-shared, dnsmasq | NM 1.46 has no pool fields (version probed); `dhcp-hostsdir` semantics (removal needs a restart); WPAD name ignored | strong | Its file move broke two readers (NW-04) |
| 5 | name-lookup | upstream, resolved-dot | `domain-needed`, `bogus-priv` (RFC 6303), `home.arpa` (RFC 8375), `stop-dns-rebind`; resolved strict DoT (RFC 7858, RFC 8310), `Domains=~.`; refused until the clock is synced | strong | NW-14. No DNSSEC, forced DNS, DoH. DoT cannot be switched to on the board (O6) |
| 6 | blocklist | dnsmasq-hosts | `hostsdir` re-read without restart; `0.0.0.0` and `::`; allow list wins; router's needs never blocked; `curl --proto =https --tlsv1.2 --max-filesize` | acceptable | NW-13 |
| 7 | road-map | iproute2 | `ip route replace ... proto static`, family match, foreign table refused, internet-road guard (I-04); re-applied at boot | strong | |
| 8 | road-rules | iproute2-rules | range clear of 0/32766/32767 and Tailscale; mask overlap refused (I-05); kill switch (J-05) | strong | NW-11 |
| 9 | gatekeeper | nftables | B-01, B-03, B-07, B-08, B-10, B-11; RFC 4890 4.4.1 local ICMPv6; RFC 4861 hop limit 255; RFC 6092 section 3 | acceptable | NW-02, NW-05, NW-06, NW-08 |
| 10 | address-sharing | nm-shared, wick-table | masquerade with `iifname` in postrouting (valid on 6.8); MSS `rt mtu`; RFC 4787 REQ-5 and RFC 5382 REQ-5 timers read and judged | strong | Uplink frozen at plan time (NW-02). Mapping and filtering behaviour (RFC 4787 REQ-1, REQ-8) not stated |
| 11 | door-forwarding | nftables | DNAT at `dstnat`; hairpin DNAT plus `ct status dnat` masquerade (RFC 4787 REQ-9, RFC 5382 REQ-8); DMZ minus the router's own doors and DHCP client ports (B-04); NM table and double NAT detected | acceptable | NW-04. IPv4 only; no allowed source per door |
| 12 | tunnel | wireguard-nm, tailscale | keyfile fields (`allowed-ips` with `;`, `listen-port`, `private-key` in a 0600 file, never in a plan); X25519 matches RFC 7748 sections 5.2 and 6.1 (`tunnel/keys.rs:184-210`); overlap (J-02); `wg*` in the tunnel zone (J-03) | acceptable | NW-01. No pre-shared key, no QR |
| 13 | traffic-shaping | cake, htb-fq-codel | tc-cake keywords (`bandwidth`, `overhead`, `noatm/atm/ptm`, `nat`, `dual-srchost`, `dual-dsthost ingress wash`); IFB with `matchall` `mirred egress redirect`; `stab ... linklayer` | strong | HTB has no explicit burst or quantum for fast lines (minor). The simulated board plans nothing (modules not recorded) |
| 14 | load-balancing | route-metric | metric failover; weighted ECMP; `fib_multipath_hash_policy=1` (O-02, O-03) | acceptable | NW-02, NW-09, NW-10 |
| 15 | health-checks | native | down after 3, up after 2 (mwan3 idea); `ping -I <uplink>` | acceptable | TCP, HTTP and DNS probes are not bound to an uplink (said) |
| 16 | hosting | nm-dnsmasq-curl | local names in the hosts folder; dynamic DNS over HTTPS, token only in a 0600 curl config | acceptable | No ACME, no RFC 2136 |
| 17 | devices | neighbours | `ip neigh`, `iw` station list and leases joined | strong | Read only |
| 18 | usage | nft-counters, link-counters | dynamic sets with per-element counters, one per family and direction | acceptable | NW-12. Counters reset on reload. Kernel acceptance not testable here |
| 19 | schedules | systemd-timers, wickd-clock | `OnCalendar=` in local time; runs only with a synced clock | strong | Little networking |
| 20 | access-rules | nftables | `ether saddr` in an `inet` forward chain; windows split at midnight | acceptable on the UTC board; not acceptable elsewhere | NW-03 |
| 21 | diagnostics | tools | ping, tracepath and lookup with the target after `--` | strong | Little networking |
| 22 | system | systemd | `hostnamectl`, `timedatectl` | acceptable | No NTP server for the LAN |
| 23 | guest-network | nftables | input: DHCP, DHCPv6, DNS, essential ICMP; forward: uplink only, private, shared, link-local and ULA destinations dropped; IPv4 BCP 38 | acceptable | No IPv6 source check. The bridge and SSID are not built |
| 24 | ipv6 | nm-dnsmasq | ULA /48 from random bits (RFC 4193); `ra-only` with `ra-param` router lifetime 0 (RFC 7084 G-4 and ULA-5); lifetimes capped at 2700 s (RFC 9096); RDNSS (RFC 8106) | acceptable | No prefix delegation (RFC 8415), no DHCPv6, no L-13 deprecation. See "Could not test" for a bind risk |
| 25 | software | apt | not networking | not judged | |
| 26 | backup | gpg, plain | not networking | not judged | |
| 27 | admin-access | wickd | listen rule by the interface that holds the address (A7); SSH exposure shown | acceptable | No HTTPS (O8) |

## Part B.1: rows marked built, verified on the running binary

| # | Row (job, section) | Job and way exist | Plan produced (MCP `propose`) | Page draws |
|---|---|---|---|---|
| 1 | wireless-network, radio | hostapd | yes: hostapd file, `channel=36`, centre 42, restart | yes: sections radio, network, advanced |
| 2 | wireless-network, security WPA3 | hostapd | yes: `wpa_key_mgmt=SAE`, `ieee80211w=2` | yes |
| 3 | home-network, spanning tree | nm-bridge | yes: `nmcli connection modify wick-lan ipv4.addresses 10.77.0.1/24 bridge.stp no`, `up`, hostapd restart | yes |
| 4 | address-pool, fixed | nm-shared | yes: `dhcp-hosts.d/address-pool` plus the one-time folder drop-in | yes; NM 1.46's range and lease shown as NetworkManager's |
| 5 | name-lookup, upstream and rebind | upstream | yes: `dnsmasq --test`, drop-in, `nmcli connection up` | yes |
| 6 | blocklist, lists | dnsmasq-hosts | yes: one `curl` download step, low impact | yes |
| 7 | road-map, routes | iproute2 | yes: `ip route replace 10.20.0.0/24 via 10.77.0.5 metric 0 table main proto static` | yes |
| 8 | road-rules, by device and kill switch | iproute2-rules | yes: `ip rule add priority 10010 ... lookup 100`, then `10011 ... unreachable` | yes |
| 9 | gatekeeper, zones and policy | nftables | yes: `nft -c -f` then `nft -f`, full table shown | yes |
| 10 | address-sharing, masquerade | nm-shared | refused with the reason ("NetworkManager does this") | yes |
| 11 | door-forwarding, forwards | nftables | refused on the board, two correct reasons (shared mode; no fixed address) | yes |
| 12 | tunnel, Tailscale routes | tailscale | yes: `tailscale set ... --advertise-routes 10.77.0.0/24` (see NW-01) | yes |
| 13 | traffic-shaping, line | cake / htb-fq-codel | refused: modules unknown on the simulated board | yes |
| 14 | load-balancing, uplinks | route-metric | yes: settings-only plan; `look` lists the uplinks and costs | yes |
| 15 | health-checks, checks | native | yes: `checks.json` written | yes |
| 16 | hosting, local names | nm-dnsmasq-curl | yes: folder drop-in, then the names file | yes |
| 17 | access-rules, hours | nftables | yes: two pieces, `nft -c -f`, `nft -f` | yes |
| 18 | ipv6, local prefix | nm-dnsmasq | yes: `dnsmasq --test`, drop-in, `nmcli ... ipv6.method manual ipv6.addresses fd4a:7f13:c290::1/64` | yes |
| 19 | guest-network, wall | nftables | yes: `wick_guest` table | yes ("needs home-network", "needs wireless-network") |
| 20 | usage, per device | nft-counters | yes: four dynamic sets and the count chain | yes |
| 21 | schedules, Wi-Fi off | systemd-timers | yes: `.service` and `.timer` files | yes |
| 22 | name-lookup, DNS over TLS | resolved-dot | refused: "Switching to another way needs a handover plan" | yes (the upstream way) |

All 27 pages answered 200. The side-menu layout drew after `POST /prefs` with `layout=sidebar`.

## Part B.2: parity checklist (109 rows)

Marks: built, partial, designed only (a design or a "Not here" card, no code), missing, not
planned (with a reason). "DD-WRT" and "OpenWrt" say whether that firmware offers the feature in
its UI (from `docs/research/parity-sources.md` and the panel's knowledge). Scoring: built 1,
partial 0.5, everything else 0.

| # | Category | Feature | DD-WRT | OpenWrt | wick | Where / note |
|---|---|---|---|---|---|---|
| 1 | WAN | DHCP client uplink | Y | Y | built | uplink cable, wifi-client |
| 2 | WAN | Static address uplink | Y | Y | built | uplink cable (`ipv4.method manual`) |
| 3 | WAN | PPPoE | Y | Y | designed only | parity.md uplink table; "Not yet" |
| 4 | WAN | Wi-Fi client uplink (WISP, travelmate) | Y | Y | built | uplink wifi-client, 0600 keyfile |
| 5 | WAN | LTE modem / USB tethering | Y | Y | missing | modem not planned; phone over USB unverified |
| 6 | WAN | MAC clone | Y | Y | designed only | uplink "Not here" card |
| 7 | WAN | WAN MTU | Y | Y | missing | no field |
| 8 | WAN | 802.1Q-tagged WAN (provider VLAN) | Y | Y | missing | no field |
| 9 | WAN | IPv6 on WAN (DHCPv6 and PD client) | Y | Y | designed only | ipv6 page, WPD-1 "not yet" |
| 10 | WAN | Captive-portal detection on uplink | N | Y | built | uplink internet check |
| 11 | LAN/DHCP | LAN address and size | Y | Y | built | home-network |
| 12 | LAN/DHCP | DHCP range and lease time | Y | Y | partial | dnsmasq way only; NM 1.46 fixes them; way switch refused (O6) |
| 13 | LAN/DHCP | Static leases | Y | Y | built | address-pool `dhcp-hostsdir` |
| 14 | LAN/DHCP | Custom DHCP options (gateway, NTP, PXE) | Y | Y | missing | none |
| 15 | LAN/DHCP | Several LAN subnets with their own DHCP | Y | Y | partial | guest wall only; no second bridge or pool |
| 16 | LAN/DHCP | Bridge STP | Y | Y | built | home-network |
| 17 | LAN/DHCP | Active lease list | Y | Y | built | address-pool, devices |
| 18 | Wi-Fi | SSID, channel, width, country | Y | Y | built | hostapd file; centre index right |
| 19 | Wi-Fi | WPA2, WPA3-SAE, transition, PMF | Y | Y | built | `security_lines` |
| 20 | Wi-Fi | Several SSIDs per radio (guest SSID) | Y | Y | designed only | guest page "needs wireless-network" |
| 21 | Wi-Fi | Hidden SSID, client isolation | Y | Y | built | `ignore_broadcast_ssid`, `ap_isolate` |
| 22 | Wi-Fi | 802.11r/k/v roaming | Y | Y | missing | "Not here": not built |
| 23 | Wi-Fi | Mesh 802.11s, WDS, repeater bridge | Y | Y | missing | absent |
| 24 | Wi-Fi | Radio off by schedule | Y | Y | built | schedules plus the wireless "on" switch (plan produced) |
| 25 | Wi-Fi | MAC allow/deny list | Y | Y | not planned | "Not here", with the reason |
| 26 | Wi-Fi | Transmit power | Y | Y | missing | no field |
| 27 | Wi-Fi | Site survey, channel analysis | Y | Y | missing | "Not here" |
| 28 | Wi-Fi | WPS push button | Y | Y | missing | absent |
| 29 | Wi-Fi | WPA-Enterprise, RADIUS | Y | Y | missing | absent |
| 30 | Wi-Fi | DFS-aware channel choice | Y | Y | partial | radar warning; no `ieee80211h`, no phy check (NW-07) |
| 31 | Firewall | Default-deny zones, IPv4 and IPv6 | Y | Y | built | `wick_gatekeeper` (starts off, NW-06) |
| 32 | Firewall | Open a port to the router | Y | Y | built | gatekeeper `open_doors` |
| 33 | Firewall | Forward rules by host, port, protocol | Y | Y | missing | zone pairs only |
| 34 | Firewall | SYN-flood limit, invalid drop | Y | Y | built | gatekeeper shields |
| 35 | Firewall | Logging of drops | Y | Y | missing | guide: "Cannot: log dropped packets yet" |
| 36 | Firewall | IP sets, country blocking | Y | Y | designed only | "Not here" |
| 37 | Firewall | Live ruleset view, foreign tables | Y | Y | built | gatekeeper live and foreign cards |
| 38 | Firewall | Anti-spoofing (BCP 38) | N | Y | partial | guest IPv4 only (NW-05) |
| 39 | NAT | Masquerade | Y | Y | built | nm-shared (adopted), `wick_nat` |
| 40 | NAT | Port forward, single and range | Y | Y | built | `wick_doors` (refused on the board while shared) |
| 41 | NAT | DMZ host | Y | N | built | `wick_doors`, minus the router's doors |
| 42 | NAT | Hairpin NAT | Y | Y | built | dstnat plus `ct status dnat` masquerade |
| 43 | NAT | UPnP IGD, NAT-PMP, PCP | Y | Y | not planned | reason given (A-07) |
| 44 | NAT | 1:1 NAT, SNAT rules | Y | Y | designed only | "later" |
| 45 | NAT | Port triggering | Y | N | not planned | reason given |
| 46 | NAT | MSS clamping | Y | Y | built | `rt mtu` in `wick_nat` |
| 47 | IPv6 | ULA prefix | N | Y | built | ipv6 job, /48 from random bits |
| 48 | IPv6 | RA, SLAAC, RDNSS | Y | Y | built | dnsmasq `ra-only`, lifetime 0 |
| 49 | IPv6 | DHCPv6 server | Y | Y | missing | `ra-only` |
| 50 | IPv6 | Prefix delegation downstream | Y | Y | designed only | WPD-1 "not yet" |
| 51 | IPv6 | IPv6 pinholes | N | Y | designed only | door-forwarding "Not here" |
| 52 | IPv6 | NPTv6, NAT66 | N | Y | missing | absent |
| 53 | IPv6 | 6in4, 6rd tunnels | Y | Y | missing | absent |
| 54 | VPN | WireGuard server for phones | Y | Y | partial | built; home devices unreachable while shared (NW-01); no PSK |
| 55 | VPN | VPN client with policy routing and kill switch | Y | Y | partial | road rules plus "else block"; no marks |
| 56 | VPN | OpenVPN | Y | Y | not planned | "not planned as a way" |
| 57 | VPN | IPsec | N | Y | not planned | not planned |
| 58 | VPN | Peer config, QR, pre-shared key | Y | Y | missing | "Not yet" |
| 59 | VPN | Tailscale | N | N | built | wick extra (not counted in either percentage) |
| 60 | DNS | Upstream servers | Y | Y | built | name-lookup upstream |
| 61 | DNS | DNS over TLS | Y | Y | partial | resolved-dot way built; cannot be switched to on the board (O6) |
| 62 | DNS | DNS over HTTPS | Y | Y | missing | absent |
| 63 | DNS | Local host names | Y | Y | built | hosts folder |
| 64 | DNS | Ad blocking by DNS | Y | Y | built | blocklist (exact names, NW-13) |
| 65 | DNS | Rebind protection | Y | Y | built | `stop-dns-rebind` |
| 66 | DNS | DNSSEC validation | Y | Y | missing | "not yet" |
| 67 | DNS | Forced DNS redirect | Y | N | missing | "not yet" |
| 68 | DNS | Per-domain servers | Y | Y | missing | "not yet" |
| 69 | QoS | SQM: CAKE or HTB plus fq_codel, with overhead | Y | Y | built | traffic-shaping |
| 70 | QoS | Per-device speed limits | Y | Y | missing | "Not here" |
| 71 | QoS | Priority classes, DSCP | Y | Y | missing | "Not here" |
| 72 | VLAN/bridge | 802.1Q VLAN interfaces | Y | Y | missing | home-network "Not here" |
| 73 | VLAN/bridge | Several bridges | Y | Y | partial | guest bridge expected, not made |
| 74 | VLAN/bridge | Bonding | Y | N | missing | absent |
| 75 | Routing | Static routes, IPv4 and IPv6 | Y | Y | built | road-map |
| 76 | Routing | Policy rules (`ip rule`) | Y | Y | built | road-rules |
| 77 | Routing | Routing by port or protocol (fwmark) | Y | Y | designed only | architecture O17 |
| 78 | Routing | Multi-WAN failover | N | Y | partial | link-down automatic; dead upstream needs a kept plan (NW-02, NW-10) |
| 79 | Routing | Multi-WAN load sharing | N | Y | built | weighted ECMP, layer-4 hash |
| 80 | Routing | Dynamic routing (OSPF, BGP, Babel) | Y | Y | not planned | not planned |
| 81 | Services | Dynamic DNS | Y | Y | built | hosting (DuckDNS, deSEC) |
| 82 | Services | ACME certificates | N | Y | designed only | "later" |
| 83 | Services | NTP client and time zone | Y | Y | built | system |
| 84 | Services | NTP server for the LAN | Y | Y | missing | absent |
| 85 | Services | USB storage, Samba | Y | Y | not planned | later package |
| 86 | Services | Wake-on-LAN | Y | Y | designed only | devices "Not here" |
| 87 | Services | Captive portal for guests | Y | Y | not planned | not planned now |
| 88 | Services | Connection watchdog | Y | Y | partial | health-checks watch only; recovery later |
| 89 | Monitoring | Connected devices | Y | Y | built | devices |
| 90 | Monitoring | Per-device usage (live) | N | Y | built | usage nft-counters |
| 91 | Monitoring | Traffic history (monthly) | Y | Y | designed only | usage history "missing" |
| 92 | Monitoring | Connection list (conntrack) | Y | Y | designed only | usage connections "missing" |
| 93 | Monitoring | System log view | Y | Y | built | system logs (tail) |
| 94 | Monitoring | Remote syslog | Y | Y | missing | "later" |
| 95 | Monitoring | SNMP, collectd | Y | Y | not planned | reason given |
| 96 | Monitoring | Realtime graphs | Y | Y | missing | absent |
| 97 | Admin | Backup and restore | Y | Y | built | backup gpg and plain |
| 98 | Admin | Factory reset | Y | Y | designed only | "later" |
| 99 | Admin | Firmware or package upgrade | Y | Y | partial | apt; no wickd self-update |
| 100 | Admin | SSH server and keys | Y | Y | missing | exposure shown only |
| 101 | Admin | HTTPS admin | Y | Y | designed only | O8 |
| 102 | Admin | Several admin users | N | Y | missing | "later" |
| 103 | Admin | Password change | Y | Y | built | admin-access |
| 104 | Admin | Reboot, scheduled reboot | Y | Y | built | system, schedules |
| 105 | Admin | Apply with automatic rollback | N | Y | built | keep window |
| 106 | Diagnostics | Ping, traceroute, lookup | N | Y | built | diagnostics |
| 107 | Diagnostics | Speed test | Y | N | not planned | reason given |
| 108 | Access | Per-device internet hours | Y | Y | partial | access-rules; wrong day outside UTC (NW-03) |
| 109 | Access | Per-device website blocking | Y | N | designed only | architecture O18 |

## Parity summary

Percent = score of the rows that firmware offers, divided by their count (in brackets).

| Category | Rows | Built | Partial | Designed only | Missing | Not planned | vs DD-WRT | vs OpenWrt |
|---|---|---|---|---|---|---|---|---|
| WAN | 10 | 4 | 0 | 3 | 3 | 0 | 33 % (9) | 40 % (10) |
| LAN/DHCP | 7 | 4 | 2 | 0 | 1 | 0 | 71 % (7) | 71 % (7) |
| Wi-Fi | 13 | 4 | 1 | 1 | 6 | 1 | 35 % (13) | 35 % (13) |
| Firewall | 8 | 4 | 1 | 1 | 2 | 0 | 57 % (7) | 56 % (8) |
| NAT | 8 | 5 | 0 | 1 | 0 | 2 | 62 % (8) | 67 % (6) |
| IPv6 | 7 | 2 | 0 | 2 | 3 | 0 | 25 % (4) | 29 % (7) |
| VPN | 6 | 1 | 2 | 0 | 1 | 2 | 25 % (4) | 20 % (5) |
| DNS | 9 | 4 | 1 | 0 | 4 | 0 | 50 % (9) | 56 % (8) |
| QoS | 3 | 1 | 0 | 0 | 2 | 0 | 33 % (3) | 33 % (3) |
| VLAN/bridge | 3 | 0 | 1 | 0 | 2 | 0 | 17 % (3) | 25 % (2) |
| Routing | 6 | 3 | 1 | 1 | 0 | 1 | 50 % (4) | 58 % (6) |
| Services | 8 | 2 | 1 | 2 | 1 | 2 | 36 % (7) | 31 % (8) |
| Monitoring | 8 | 3 | 0 | 2 | 2 | 1 | 29 % (7) | 38 % (8) |
| Admin | 9 | 4 | 1 | 2 | 2 | 0 | 50 % (7) | 50 % (9) |
| Diagnostics | 2 | 1 | 0 | 0 | 0 | 1 | 0 % (1) | 100 % (1) |
| Access | 2 | 0 | 1 | 1 | 0 | 0 | 25 % (2) | 50 % (1) |
| **All** | **109** | **42** | **12** | **16** | **29** | **10** | **42 % (95)** | **45 % (102)** |

Leaving out the 10 rows not planned on purpose: 47 % vs DD-WRT (86 rows), 49 % vs OpenWrt
(94 rows). The honest overall number is **about 45 %**.

This is a different measure from `docs/parity.md` section 3.1, which counts menu items that land
on a page (DD-WRT 39 of 61 sub-tabs mapped, LuCI 94 of 138). Mapping a menu item to a page, even
to a "Not here" card, is good old-UI support; it is not the feature. Wick is ahead where it said it
would be (multi-WAN, per-device usage, a guest wall, DMZ in a LuCI-style layout, apply with
rollback, a network doctor, plans that show every command).

## Top 10 gaps an expert would miss most

| Rank | Gap | Why an expert misses it | Smallest job or way that closes it |
|---|---|---|---|
| 1 | A second SSID and network (guest Wi-Fi) | The guest wall exists but guards nothing: no bridge, pool or SSID | wireless-network/hostapd: a second `bss=` block in the same file; home-network/nm-bridge: a second bridge profile; address-pool: a second range. The wall is already written |
| 2 | Uplink types: PPPoE, MTU, MAC clone, provider VLAN | Many fibre and DSL lines need PPPoE or a tagged VLAN; nothing else works without them | uplink: a `pppoe` way (NM `pppoe` keyfile, 0600, MTU 1492; the MSS clamp already exists) and three fields on the cable way (`ethernet.mtu`, `ethernet.cloned-mac-address`, a VLAN id) |
| 3 | IPv6 from the provider: prefix delegation, DHCPv6, pinholes | Most modern lines are dual-stack; ULA only gives no IPv6 internet | ipv6: a way using NetworkManager's `ipv6.method shared` on the home profile (it asks the uplink for a prefix; to verify on 1.46); door-forwarding: an IPv6 accept rule per device instead of DNAT. Do NW-05 first |
| 4 | VLANs on the LAN (802.1Q) | Segmenting IoT, cameras and guests is the first thing power users do | home-network: an `nm-vlan` way (`nmcli connection add type vlan` on the bridge's port), each VLAN a zone in the gatekeeper |
| 5 | Forward rules by host and port, with drop logging | "Let the camera reach only the NVR", "log what is blocked" | gatekeeper: a list `<from zone> <to address> <proto> <port> accept/drop`, and `log prefix "wick drop " limit rate 5/minute` before the policy |
| 6 | DNSSEC, forced DNS, DoH; DoT usable on the board | Privacy and integrity of names; stop devices bypassing the resolver | name-lookup: `dnssec` and `trust-anchor` lines in its drop-in (dnsmasq 2.90 has them); a `prerouting` `redirect to :53` for the home zone; the way handover (O6) so resolved-dot can be chosen |
| 7 | WireGuard that reaches home, with PSK and a phone config | Road-warrior access is the top VPN use | tunnel: fix NW-01; a pre-shared key per peer in the keyfile; the peer's config shown once behind re-authentication (J-01) |
| 8 | Routing by port or protocol, per-uplink tables | "Only the TV through the VPN", "games on line 2", replies on the right line | gatekeeper: the O17 mark chain (`prerouting`, `mangle`, wick-reserved mask); load balancing: per-uplink tables and source rules (NW-09) |
| 9 | History and logs off the box: monthly traffic, connection list, remote syslog | Owners ask "who used the data this month" and want logs to survive a reboot | usage: a daily snapshot file written by a schedules entry; system: a `journald` or `rsyslog` forward drop-in to one address |
| 10 | Wi-Fi depth: TX power, 802.11k/v, site survey | Tuning one AP and helping clients choose a band | wireless-network/hostapd: `tx power` via `iw dev set txpower`, `rrm_neighbor_report=1`, `bss_transition=1` (useful even with one AP); a scan only when the radio is idle |

## Round-1 re-check (`docs/judging/round1-board.md`)

| ID | Result | Evidence |
|---|---|---|
| BD-01 | Fixed | The address-pool page shows "dynamic range 10.77.0.10 to 10.77.0.254 (chosen by NetworkManager 1.46.0)" and "lease time 3600 s (chosen by NetworkManager 1.46.0)"; the way asks `nmcli --version` first and reads the pool fields only from 1.52 (`packages/router/src/jobs/address_pool/nm_shared.rs:21-27`) |
| BD-02 | Fixed | The road-map page shows `fe80::/64` four times and the IPv6 fixture holds four `fe80::/64` rows (one per interface), so nothing is doubled; the IPv4 fixture holds no IPv6 row; routes are asked with `-4` and `-6` |
| BD-03 | Fixed | With the version header and no `_meta`: error -32020, "The MCP-Protocol-Version header says 2026-07-28, but the body has no params._meta[...]"; with no `Mcp-Method`: "The Mcp-Method header is missing; it must be "tools/list"" |
| BD-04 | Fixed | Observe mode with an unwritable state folder: "The journal and the undo record cannot be written ... apply mode would be refused until the folder is writable", then it serves. Apply mode: "Apply mode needs a state folder wickd can write ..." and it exits |

## Could not test, and why

- **The real board and apply mode.** The rules forbid it. Every plan here was judged as a plan
  (the "plan oracle", E1), never run.
- **Kernel acceptance of the generated nftables files.** There is no `nft` on this Mac. Not tested:
  `update @set { ip saddr counter }` (usage), `ether saddr` in an `inet` forward chain (access
  rules), `meta day` sets, and the wildcard `iifname "wg*"`. The code runs `nft -c` before every
  load on the board, which would catch a syntax error safely.
- **hostapd on a radar channel.** Needs the radio. The hostapd.conf reference could not be read (bot
  wall), so NW-07's `ieee80211h` point rests on the panel's knowledge.
- **dnsmasq binding to the ULA address.** The ipv6 drop-in adds `listen-address=<ULA>::1`
  (`packages/router/src/jobs/ipv6/nm_dnsmasq.rs:144-153`), and NetworkManager starts its dnsmasq
  with `--bind-interfaces`. If the address is still tentative (duplicate address detection) when
  dnsmasq starts, the bind may fail and the whole home's DHCP and DNS with it. Whether dnsmasq 2.90
  waits for DAD here is unverified. To check on the board before turning IPv6 on.
- **Traffic shaping plans.** The simulated board has no `modinfo` answers, so no plan was made; the
  commands were read from the code and its tests.
- **The DoT way end to end.** It cannot be chosen on the board (no way handover); only its tests
  and drop-in text were read.
- **NAT behaviour on the wire** (endpoint-independent mapping and filtering, RFC 4787 REQ-1 and
  REQ-8; timers on idle flows). Needs a lab with two outside servers.
- **Docker DNAT and wick's doors at the same priority** with Docker's userland proxy off.
- **NetworkManager's shared table live.** Judged from the recorded fixture only.

## What is genuinely good (verified)

- Every nftables change is one file of the form `table X` / `delete table X` / `table X {...}`,
  checked first with `nft -c -f` on a scratch copy that boot never loads, then loaded in one
  transaction; every rule carries its reason as a comment, and drift is shown.
- The gatekeeper's input chain is textbook: admin doors dropped on the uplink before any opened
  door; DHCPv6 replies only from link-local; neighbour discovery only with hop limit 255; the RFC
  4890 local error set rate-limited; one `icmpx` reject for both families.
- Door forwarding found NetworkManager's rejecting table and the hotel's double NAT by itself and
  refused with both reasons. The DMZ leaves out the router's own doors and its DHCP client ports.
  Hairpin is done the right way (DNAT for home sources plus a `ct status dnat` masquerade).
- Address sharing reads the conntrack timers and judges them against RFC 4787 and RFC 5382.
- hostapd: the 80 MHz centre indices (36 to 42, 100 to 106, 149 to 155) and HT40 directions are
  right; WPA3 writes `SAE` with `ieee80211w=2`; transition writes `sae_require_mfp=1`, `sae_pwe=2`.
- CAKE on egress and on an IFB for ingress with `nat dual-dsthost ingress wash` is the standard
  sqm setup, with exact undo.
- The ULA comes from kernel randomness, RAs carry router lifetime 0 (RFC 7084), lifetimes are
  capped (RFC 9096), and the router announces itself for DNS (RFC 8106).
- X25519 comes from an audited crate and passes RFC 7748's vectors; the WireGuard private key never
  appears in a plan or on a page.
- Road rules keep clear of Tailscale's rules and marks, and the kill switch is correct.
- The uplink page warns about DHCP option 121 routes (TunnelVision), and DHCP ignores a device
  calling itself `wpad`.
- All four round-1 board findings are fixed on the binary.
