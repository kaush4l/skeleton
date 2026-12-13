# Networking sources for the wick-router manual

Research notes for the manual writer. Researched 2026-11-30 on branch `dev/firmware`.
Audience of the manual: a curious 10-year-old first, with enough precision that network
engineers can check every claim.

## 0. How to use this file

Every concept below has the same five parts, so text can be lifted section by section:

- **Plain language**: two to four sentences, no unexplained jargon.
- **Expert view**: the precise model, in the standard's own terms.
- **Sources**: RFCs (number, title, status, date, link), IEEE / Wi-Fi Alliance documents, kernel docs, man pages, papers.
- **Linux mechanism and read commands**: what an Ubuntu 24.04 router uses, and the exact read command (JSON where the tool supports it).
- **Safety rules and pitfalls**: what the router UI (and the MCP endpoint) must enforce.

### 0.1 How things were verified

- **RFCs**: every RFC number, title, status, date, "obsoleted by" and "updated by" was read from the
  RFC Editor's metadata (`https://www.rfc-editor.org/rfc/rfcNNNN.json`) on 2026-11-30. Specific
  numbers quoted from inside an RFC (timers, option codes, requirement IDs) were checked in the RFC
  text itself.
- **Ubuntu 24.04 ("noble") package versions** were read from the Launchpad API.
- **Behaviour of OpenWrt components** (LuCI, rpcd, firewall4, mwan3, watchcat, nlbwmon) was read from
  their source on GitHub (master), because openwrt.org's wiki is behind a bot challenge.
- **Man pages** come from manpages.ubuntu.com (noble) or man7.org; hostapd and iw facts come from
  their source trees (git.w1.fi, git.kernel.org).
- Anything not checked against a primary source is marked **(unverified)**.
- Quotes are kept under 15 words, with at most one per source. Everything else is paraphrased.

### 0.2 Ubuntu 24.04 baseline (Launchpad, 2026-11-30)

| Component | Release version | Current update | Notes |
|---|---|---|---|
| Linux kernel (`linux-meta`) | 6.8.0-31 | 6.8.0-151 | GA kernel; HWE kernels are newer |
| iproute2 (`ip`, `tc`, `bridge`, `ss`) | 6.1.0 | 6.1.0-1ubuntu6.4 | `ip/tc/bridge -j` JSON; `ss` has **no** JSON in this version |
| nftables | 1.0.9 | 1.0.9-1ubuntu0.1 | `nft -j` JSON, `nft -c` check mode |
| hostapd / wpa_supplicant (source `wpa`) | 2.10 | 2.10-21ubuntu0.4 | some options in current hostapd.conf are newer than 2.10 |
| dnsmasq | 2.90 | 2.91 (noble-updates) | |
| wireguard-tools (source `wireguard`) | 1.0.20210914 | same | kernel module is in-tree |
| iw | 6.7 | same | no JSON; output declared unstable |
| systemd (networkd, resolved) | 255.4 | 255.4-1ubuntu8.19 | `networkctl --json=`, `resolvectl --json=` |
| ppp | 2.4.9 | same | ships `pppoe.so` and `rp-pppoe.so` plugins |
| conntrack-tools | 1.4.8 | same | output formats: extended, xml (no JSON) |
| unbound | 1.19.2 | 1.19.2-1ubuntu3.12 | recursive resolver option |

### 0.3 Read commands and their output formats

| Need | Command | Format |
|---|---|---|
| Addresses | `ip -j addr show` / `ip -6 -j addr show` | JSON |
| Links, stats | `ip -j -s -d link show` | JSON (stats64) |
| Routes (all tables) | `ip -j route show table all` / `ip -6 -j route show table all` | JSON |
| Policy rules | `ip -j rule show` / `ip -6 -j rule show` | JSON |
| Nexthop objects | `ip -j nexthop show` | JSON |
| Route lookup test | `ip -j route get 1.1.1.1 from 192.168.1.10 iif br0 mark 0x1` | JSON |
| Neighbours (ARP/NDP) | `ip -j neigh show` / `ip -6 -j neigh show` | JSON |
| Bridge ports, FDB, VLANs | `bridge -j link show`, `bridge -j fdb show br br0`, `bridge -j vlan show` | JSON |
| Firewall / NAT | `nft -j list ruleset`, `nft -j list counters` | JSON |
| Queues | `tc -j -s qdisc show` | JSON |
| Kernel SNMP counters | `nstat -j` | JSON |
| networkd state | `networkctl --json=short status <if>` | JSON |
| resolved state | `resolvectl query --json=short <name>` (v252+), `resolvectl show-server-state --json=short` (v255) | JSON |
| Listening sockets | `ss -tulpnH` | text only |
| Conntrack | `conntrack -L -o extended` (or `-o xml`), `conntrack -S`, `conntrack -C` | text / XML |
| WireGuard | `wg show all dump` | tab-separated (contains private keys) |
| Wi-Fi stations | `iw dev wlan0 station dump` | text (unstable) |
| hostapd | `hostapd_cli -i wlan0 status`, `all_sta` | `key=value` text |
| DHCP leases (dnsmasq) | `/var/lib/misc/dnsmasq.leases` | space-separated |

The iw source tells users "Do NOT screenscrape this tool, we don't consider its output stable"
(iw.c, v6.7). A Rust firmware should read Wi-Fi state over nl80211 netlink and hostapd's
control socket instead of parsing `iw`.

### 0.4 Places where the brief's assumptions have moved on

- **DHCPv6 is now RFC 9915** (January 2026, Internet Standard). It obsoletes RFC 8415 and drops
  IA_TA temporary addresses and the server-unicast option. Cite RFC 9915 and mention 8415 as its predecessor.
- **MCP's current revision is 2026-07-28.** It removed the `initialize` handshake and protocol
  sessions. `tools/list` and `tools/call` remain, but every request now carries version and
  capabilities in `_meta`, and servers must implement `server/discover`. See section 19.
- **RFC 7084 has been updated by RFC 9096 (2021) and RFC 9818 (July 2025)**, and RFC 6724 by
  RFC 10076 (November 2026). TLS 1.3 is now RFC 9846 (July 2026), which obsoletes RFC 8446.
- **OISD** dropped its hosts and plain-domains formats on 2024-01-01.
- **IEEE 802.11-2024** supersedes 802.11-2020. Its exact publication date was not confirmed.

---

## 1. IP addresses, subnets, CIDR, private ranges, IPv6

#### Plain language
Every device on a network needs an address, like a house number, so messages can find it. An
IPv4 address is four numbers such as `192.168.1.20`. A subnet is like a street: houses on the same
street share the first part of their number, and `/24` says how long that shared part is. Some
streets are "private": millions of homes reuse them, they never appear on the public internet, and
the router translates for them. IPv6 is the newer, much longer address format (for example
`fd12:3456:789a::1`). It has so many addresses that every device can have its own public one.

#### Expert view
- IPv4 addresses are 32 bits (RFC 791). CIDR prefix notation `a.b.c.d/n` gives a network of
  2^(32-n) addresses. For n ≤ 30, the all-zeros host address (network) and all-ones host address
  (broadcast) cannot be assigned to hosts. Aggregation follows RFC 4632.
- Special-purpose blocks are listed in the IANA registries defined by RFC 6890:
  - Private (RFC 1918): `10.0.0.0/8`, `172.16.0.0/12`, `192.168.0.0/16`.
  - Shared Address Space (RFC 6598): `100.64.0.0/10`, meant for carrier-grade NAT between an ISP's
    CGN and the customer's router. RFC 6598 forbids forwarding it across service-provider
    boundaries and forbids forwarding its reverse-DNS queries out of the provider network.
  - Link-local (RFC 3927): `169.254.0.0/16`. Loopback: `127.0.0.0/8`.
  - Documentation (RFC 5737): `192.0.2.0/24`, `198.51.100.0/24`, `203.0.113.0/24`. Use these in the
    manual's examples.
  - Duplicate-address detection for IPv4 is RFC 5227 (ARP probes).
- IPv6 addresses are 128 bits (RFC 8200, addressing architecture RFC 4291). Most unicast prefixes
  use a 64-bit interface identifier, so a LAN is a `/64`.
  - Link-local addresses are `fe80::/10`. Every interface has one, and it needs a zone ID to be used
    (`fe80::1%br0`; RFC 4007, and RFC 9844 for how a UI should accept zone IDs).
  - Unique Local Addresses (RFC 4193) are `fc00::/7`. In practice only `fd00::/8` is used (L bit = 1),
    followed by a **random** 40-bit Global ID, which makes collisions between sites unlikely.
  - Global unicast addresses come from `2000::/3`. Multicast is `ff00::/8`. Documentation prefixes are
    `2001:db8::/32` (RFC 3849) and `3fff::/20` (RFC 9637).
- RFC 6177 says ISPs should give end sites more than a single /64 but no longer recommends /48 as a
  universal default. Delivered sizes are commonly /48, /56, /60 or /64 (see section 5).
- Host address choice: RFC 8981 covers temporary (privacy) addresses and RFC 7217 stable opaque
  interface IDs. Source address selection is RFC 6724, updated by RFC 10076 (Nov 2026), which prefers
  "known-local" ULA-to-ULA traffic. Dual-stack connection racing is RFC 8305 (Happy Eyeballs v2).
- Text form: RFC 5952 requires lowercase hex, compressing the longest run of zero groups with `::`,
  and dropping leading zeros. A UI should display addresses in this form.

#### Sources
- RFC 791 — Internet Protocol (Internet Standard, Sep 1981) — https://www.rfc-editor.org/rfc/rfc791.html
- RFC 1918 — Address Allocation for Private Internets (BCP, Feb 1996) — https://www.rfc-editor.org/rfc/rfc1918.html
- RFC 4632 — Classless Inter-domain Routing (CIDR): The Internet Address Assignment and Aggregation Plan (BCP, Aug 2006) — https://www.rfc-editor.org/rfc/rfc4632.html
- RFC 6598 — IANA-Reserved IPv4 Prefix for Shared Address Space (BCP, Apr 2012) — https://www.rfc-editor.org/rfc/rfc6598.html
- RFC 6890 — Special-Purpose IP Address Registries (BCP, Apr 2013; updated by RFC 8190) — https://www.rfc-editor.org/rfc/rfc6890.html
- RFC 3927 — Dynamic Configuration of IPv4 Link-Local Addresses (Proposed Standard, May 2005) — https://www.rfc-editor.org/rfc/rfc3927.html
- RFC 5227 — IPv4 Address Conflict Detection (Proposed Standard, Jul 2008) — https://www.rfc-editor.org/rfc/rfc5227.html
- RFC 5737 — IPv4 Address Blocks Reserved for Documentation (Informational, Jan 2010) — https://www.rfc-editor.org/rfc/rfc5737.html
- RFC 8200 — Internet Protocol, Version 6 (IPv6) Specification (Internet Standard, Jul 2017; updated by RFC 9673) — https://www.rfc-editor.org/rfc/rfc8200.html
- RFC 4291 — IP Version 6 Addressing Architecture (Draft Standard, Feb 2006) — https://www.rfc-editor.org/rfc/rfc4291.html
- RFC 4193 — Unique Local IPv6 Unicast Addresses (Proposed Standard, Oct 2005) — https://www.rfc-editor.org/rfc/rfc4193.html
- RFC 4007 — IPv6 Scoped Address Architecture (Proposed Standard, Mar 2005; updated by RFC 9844) — https://www.rfc-editor.org/rfc/rfc4007.html
- RFC 9844 — Entering IPv6 Zone Identifiers in User Interfaces (Proposed Standard, Aug 2025) — https://www.rfc-editor.org/rfc/rfc9844.html
- RFC 5952 — A Recommendation for IPv6 Address Text Representation (Proposed Standard, Aug 2010) — https://www.rfc-editor.org/rfc/rfc5952.html
- RFC 3849 — IPv6 Address Prefix Reserved for Documentation (Informational, Jul 2004) — https://www.rfc-editor.org/rfc/rfc3849.html
- RFC 9637 — Expanding the IPv6 Documentation Space (Informational, Aug 2024) — https://www.rfc-editor.org/rfc/rfc9637.html
- RFC 6177 — IPv6 Address Assignment to End Sites (BCP, Mar 2011) — https://www.rfc-editor.org/rfc/rfc6177.html
- RFC 8981 — Temporary Address Extensions for Stateless Address Autoconfiguration in IPv6 (Proposed Standard, Feb 2021) — https://www.rfc-editor.org/rfc/rfc8981.html
- RFC 7217 — A Method for Generating Semantically Opaque Interface Identifiers with IPv6 SLAAC (Proposed Standard, Apr 2014) — https://www.rfc-editor.org/rfc/rfc7217.html
- RFC 6724 — Default Address Selection for IPv6 (Proposed Standard, Sep 2012) — https://www.rfc-editor.org/rfc/rfc6724.html
- RFC 10076 — Prioritizing Known-Local IPv6 ULAs Through Address Selection Policy (Proposed Standard, Nov 2026) — https://www.rfc-editor.org/rfc/rfc10076.html
- RFC 8305 — Happy Eyeballs Version 2: Better Connectivity Using Concurrency (Proposed Standard, Dec 2017) — https://www.rfc-editor.org/rfc/rfc8305.html
- IANA special-purpose registries: https://www.iana.org/assignments/iana-ipv4-special-registry/ and https://www.iana.org/assignments/iana-ipv6-special-registry/

#### Linux mechanism and read commands
Addresses live on interfaces. On Ubuntu 24.04, netplan YAML is rendered to systemd-networkd
(or NetworkManager). Forwarding is switched on with `net.ipv4.ip_forward=1` and
`net.ipv6.conf.all.forwarding=1`.
```sh
ip -j addr show                     # all IPv4/IPv6 addresses with prefix lengths
ip -j -d link show                  # interface types, MTU, state
networkctl --json=short status br0  # networkd's view of one link
sysctl -n net.ipv4.ip_forward net.ipv6.conf.all.forwarding
```

#### Safety rules and pitfalls
- Parse and normalise CIDR strictly: reject host bits set in a network prefix, and reject
  network/broadcast addresses as host addresses (for /≤30).
- **Overlap check** whenever a subnet is created or changed. The LAN must not overlap:
  - the WAN subnet (double NAT behind an ISP box that uses `192.168.0.0/24` or `192.168.1.0/24`);
  - `100.64.0.0/10` (ISP CGNAT, and Tailscale's node range per Tailscale docs, unverified here);
  - VPN peer subnets and other LANs/VLANs;
  - container bridges on the same host (Docker's default `172.17.0.0/16`, unverified for this image).
- Do not offer `100.64.0.0/10` as a LAN choice. RFC 6598 reserves it for provider networks.
- If the WAN address is RFC 1918 or `100.64.0.0/10`, tell the user that port forwarding from the
  internet will not work. Suggest a tunnel instead (sections 10 and 15).
- IPv6 LANs must be /64 for SLAAC to work (RFC 4862, RFC 7084 L-2).
- Global IPv6 prefixes can change when the ISP renumbers. Do not freeze GUAs into firewall rules or
  DNS. Prefer ULAs for local names and rules, or match on the interface-ID suffix.
- Display IPv6 in RFC 5952 form. Accept zone IDs per RFC 9844.

---

## 2. Wireless access point

#### Plain language
Wi-Fi is radio. The router talks on a channel, like a walkie-talkie channel. Wider channels carry
more data but are more likely to bump into the neighbours' Wi-Fi. Some 5 GHz channels are shared
with weather and aircraft radar. On those, the router must listen quietly first (a minute,
sometimes ten) and jump away if radar shows up. Your country's rules decide which channels you may
use and how loud the radio may be. WPA2 and WPA3 are the locks on the network. WPA3 makes it
practically impossible to guess your password from a recording. "Transition mode" lets old and new
devices share one network, but that network is only as strong as its WPA2 half.

#### Expert view
- **Generations**:
  - 802.11n (HT, "Wi-Fi 4"): 2.4 and 5 GHz, 20/40 MHz.
  - 802.11ac (VHT, "Wi-Fi 5"): 5 GHz only, 20/40/80/160 and 80+80 MHz.
  - 802.11ax (HE, "Wi-Fi 6/6E"): 2.4, 5 and 6 GHz.
  - 802.11be (EHT, "Wi-Fi 7"): up to 320 MHz in 6 GHz, plus multi-link operation.

  All of these are rolled into IEEE Std 802.11-2024, which supersedes 802.11-2020.
- **Channels and width**:
  - Wider channels bond adjacent 20 MHz channels around a primary channel. hostapd takes the
    primary `channel=` plus a centre-frequency index (`vht_oper_centr_freq_seg0_idx`,
    `he_oper_centr_freq_seg0_idx`). In 6 GHz it uses `op_class=`.
  - 2.4 GHz: in most domains only 1, 6 and 11 do not overlap at 20 MHz, so 40 MHz there usually hurts
    neighbours.
  - 5 GHz: UNII-1 (36–48) has no DFS. UNII-2A (52–64) and UNII-2C (100–144) require DFS. UNII-3
    (149–165) depends on the country.
  - 160 MHz in 5 GHz almost always includes DFS channels.
- **Regulatory domain**: the country code is ISO 3166-1 alpha-2. Linux cfg80211 enforces the signed
  `wireless-regdb` database. In hostapd, `country_code=`, `ieee80211d=1` (advertise the country) and
  `ieee80211h=1` (DFS/radar support) work together, and 11h requires 11d.
- **DFS** (radar avoidance):
  - Before transmitting on a DFS channel, the AP must do a Channel Availability Check (CAC). This is
    typically 60 s. Under ETSI EN 301 893 it is 10 minutes for channels overlapping 5600–5650 MHz
    (weather radar).
  - If radar is detected, the AP must stop within about 10 s and avoid that channel for a 30-minute
    non-occupancy period.
  - hostapd runs CAC and switches channel with a channel-switch announcement. `iw phy phy0 channels`
    prints each channel's "DFS state" and "DFS CAC time".
  - FCC weather-band details were not confirmed in this pass (unverified).
- **Security**:
  - **WPA2-Personal** uses a pre-shared key plus the 4-way handshake. One captured handshake allows
    an offline dictionary attack on the passphrase. KRACK (Vanhoef & Piessens, CCS 2017) attacked
    the handshake itself and was patched.
  - **WPA3-Personal** uses SAE, a "Dragonfly" password-authenticated key exchange (Dragonfly is
    RFC 7664, Informational; IEEE 802.11 specifies the Wi-Fi variant). SAE resists offline
    dictionary attacks, gives forward secrecy, and requires PMF.
  - **Hash-to-element** (hostapd `sae_pwe`: 0 = hunting-and-pecking only, which is hostapd's default;
    1 = H2E only; 2 = both) removes the timing side channels shown in Dragonblood (Vanhoef & Ronen,
    IEEE S&P 2020).
  - **Transition mode**: the AP offers both AKMs (`wpa_key_mgmt=WPA-PSK SAE`) with PMF optional
    (`ieee80211w=1`). `sae_require_mfp=1` forces PMF for SAE clients only. Dragonblood also showed
    downgrade attacks against transition mode. `transition_disable=0x01` tells clients that have
    seen WPA3 on this network to stop using WPA2-PSK for it.
  - **6 GHz**: PMF is required, WPA2 is not allowed, and only H2E is permitted. This comes from
    vendor documentation (Cisco, Meraki, HPE Aruba); the Wi-Fi Alliance WPA3 specification text was
    not fetched (unverified). Vendors disagree on whether a transition-style network can be
    broadcast on 6 GHz.
- **PMF (802.11w)**: protects deauthentication and disassociation frames, so forged "kick" frames
  stop working. hostapd `ieee80211w` is 0 off (default), 1 optional, 2 required. `beacon_prot=1`
  also protects beacons, if the driver supports it.
- **Band steering** has no IEEE standard. APs either delay probe responses on 2.4 GHz, or use
  802.11v BSS Transition Management (hostapd `bss_transition=1`, `hostapd_cli bss_tm_req`) with
  802.11k neighbour reports (`rrm_neighbor_report=1`). The client always decides in the end.
- **Client isolation**: hostapd `ap_isolate=1` stops the AP from relaying frames between stations
  of the same BSS. Traffic between different SSIDs, radios or wired ports still passes through the
  Linux bridge. Isolating those needs bridge port isolation (`bridge link set dev wlan0 isolated on`)
  or nftables `bridge` family rules.
- **hostapd control interface**: a UNIX socket per interface under `ctrl_interface=/var/run/hostapd`,
  with access controlled by `ctrl_interface_group`. `hostapd_cli` commands (from hostapd_cli.c)
  include:
  - read: `status`, `all_sta`, `sta <addr>`, `list_sta`, `get_config`, `show_neighbor`;
  - change: `deauthenticate <addr>`, `disassociate <addr>`, `reload`, `chan_switch`, `bss_tm_req`,
    `update_beacon`.
- Version caveat: the current hostapd.conf documents `rsn_override_*` (WPA3 compatibility and MLO
  options). Whether hostapd 2.10 in Ubuntu 24.04 has them was not checked (unverified). Assume it
  does not.

#### Sources
- IEEE Std 802.11-2024 (supersedes 802.11-2020) — https://standards.ieee.org/ieee/802.11/10548/
- IEEE Std 802.11be-2024 (EHT / Wi-Fi 7) — https://standards.ieee.org/standard/802_11be.html
- IEEE 802.11w-2009 (PMF), 802.11n-2009, 802.11ac-2013, 802.11ax-2021: incorporated into 802.11-2024.
- Wi-Fi Alliance security overview (WPA3 specification is linked from there) — https://www.wi-fi.org/discover-wi-fi/security
- RFC 7664 — Dragonfly Key Exchange (Informational, Nov 2015) — https://www.rfc-editor.org/rfc/rfc7664.html
- Vanhoef & Ronen, "Dragonblood: Analyzing the Dragonfly Handshake of WPA3 and EAP-pwd", IEEE S&P 2020, DOI 10.1109/SP40000.2020.00031 — https://wpa3.mathyvanhoef.com/
- Vanhoef & Piessens, "Key Reinstallation Attacks: Forcing Nonce Reuse in WPA2", ACM CCS 2017, DOI 10.1145/3133956.3134027 — https://www.krackattacks.com/
- FragAttacks (Vanhoef, 2021) — https://www.fragattacks.com/ (venue not verified here)
- hostapd reference configuration (option semantics above) — https://git.w1.fi/cgit/hostap/plain/hostapd/hostapd.conf ; project page https://w1.fi/hostapd/
- hostapd_cli command table — https://git.w1.fi/cgit/hostap/plain/hostapd/hostapd_cli.c
- Linux wireless regulatory — https://wireless.docs.kernel.org/en/latest/en/developers/regulatory.html
- Linux wireless DFS — https://wireless.docs.kernel.org/en/latest/en/developers/dfs.html
- ETSI EN 301 893 (5 GHz RLAN harmonised standard), e.g. https://www.etsi.org/deliver/etsi_en/301800_301899/301893/
- iw documentation — https://wireless.docs.kernel.org/en/latest/en/users/documentation/iw.html
- Vendor notes on WPA3 and 6 GHz: Cisco WPA3 deployment guide https://www.cisco.com/c/en/us/products/collateral/wireless/catalyst-9100ax-access-points/wpa3-dep-guide-og.html ; Meraki WPA3 guide https://documentation.meraki.com/MR/Encryption_and_Authentication/WPA3_Encryption_and_Configuration_Guide ; HPE Aruba security modes https://arubanetworking.hpe.com/techdocs/aos/wifi-design-deploy/security/modes/

#### Linux mechanism and read commands
The mac80211/cfg80211 driver stack is managed by hostapd (package `hostapd`, from the `wpa` 2.10
source). Regulatory data comes from `wireless-regdb`. networkd does not run an AP; netplan can, via
NetworkManager. For a Rust daemon, prefer writing hostapd.conf and talking to the control socket.
```sh
iw dev                                   # interfaces, type (AP/managed), channel, width
iw reg get                               # active regulatory domain(s)
iw phy phy0 channels                     # per-channel flags, DFS state, DFS CAC time
iw dev wlan0 survey dump                 # noise / channel busy time (driver dependent)
iw dev wlan0 station dump                # per-station signal, bitrates, bytes, inactive time
hostapd_cli -i wlan0 status              # key=value: state, channel, freq, ssid, num_sta
hostapd_cli -i wlan0 all_sta             # every station, key=value blocks
hostapd_cli -i wlan0 get_config          # effective security settings
# write examples (gate behind confirmation):
hostapd_cli -i wlan0 deauthenticate aa:bb:cc:dd:ee:ff
```

#### Safety rules and pitfalls
- **Country code is mandatory** and must be the user's real location. Never let the UI pick a
  country to unlock channels or transmit power.
- **DFS**:
  - Show "checking for radar" with the real CAC time from `iw phy … channels` (60 s, up to
    10 min). The AP is silent during CAC.
  - A radar hit moves the AP and blocks the channel for 30 min.
  - Warn before choosing a DFS channel when the admin is connected over this radio.
- Any change to SSID, security, channel or width disconnects every client on that radio. If the
  admin is on Wi-Fi, use apply-with-rollback (section 18).
- Do not enable 40 MHz on 2.4 GHz by default. Know that 160 MHz in 5 GHz brings DFS with it.
- **Security settings must be coherent**:
  - WPA3-only: `wpa_key_mgmt=SAE`, `ieee80211w=2`.
  - Transition mode: `WPA-PSK SAE` with `ieee80211w=1`, plus `sae_require_mfp=1`.
  - Never offer WEP or TKIP.
  - 6 GHz: WPA3/OWE only, PMF required, H2E only.
- Transition-mode quirks:
  - Some old clients fail to join networks that advertise mixed AKMs.
  - `ieee80211w=2` locks out WPA2-only clients.
  - Transition mode keeps WPA2's offline-guessing weakness.
  - Explain these trade-offs in the UI and offer a separate legacy SSID as the alternative.
- Passphrases for PSK must be 8–63 printable ASCII characters (or 64 hex). Transition mode inherits
  that limit. Warn on weak passphrases even with WPA3, since online guessing still works.
- Client isolation breaks casting, printing and mDNS discovery. Say so. Isolation on one SSID does
  not isolate it from the wired LAN unless bridge isolation or bridge-family rules are used too.
- `deauthenticate` is not a block: the client reconnects. Blocking needs an ACL (`macaddr_acl` /
  deny list) and is easily evaded by MAC randomisation (section 16).
- The control socket is root-equivalent for Wi-Fi. Keep it 0700 or restricted to an admin group.

---

## 3. LAN bridge (Linux bridge, STP)

#### Plain language
A bridge is a switch built in software inside the router. It joins the wired ports and the Wi-Fi
radios into one neighbourhood, so a laptop on Wi-Fi and a printer on a cable can talk directly. The
router's own home address sits on the bridge. Spanning Tree Protocol (STP) is a safety rule: if
someone plugs a cable in a loop, it switches one path off so messages don't run in circles forever.

#### Expert view
- **Learning bridge**: the Linux bridge learns source MACs per port into a forwarding database (FDB),
  forwards known unicast to that port, and floods unknown unicast, broadcast and multicast (subject
  to IGMP/MLD snooping). The router's LAN address belongs on the bridge device (`br0`), not on
  member ports.
- **VLANs**: `vlan_filtering 1` enables IEEE 802.1Q-aware forwarding with per-port PVID and tagged
  or untagged membership.
- **STP history**: the kernel bridge implements classic STP (originally IEEE 802.1D). Per the kernel
  docs, 802.1D-2004 replaced STP with RSTP, the functions moved into 802.1Q, and 802.1D was withdrawn
  in 2022. RSTP/MSTP on Linux needs a user-space daemon via the `/sbin/bridge-stp` helper. Recent
  kernels add an explicit `stp_mode` attribute; it is not in the Ubuntu 6.8 kernel (unverified).
- **STP timing**: STP is off by default on a new Linux bridge (unverified as a quoted default).
  With classic STP on, a port goes through listening and learning before forwarding, which costs
  about 2 × forward_delay (15 s default) on every link-up. That is long enough to make DHCP time out.
- **Port isolation** (`bridge link set dev X isolated on`): isolated ports can only talk to
  non-isolated ports. This is used for guest Wi-Fi.
- **Firewalling bridged traffic**: bridged frames do not cross IP forwarding. Filter them with an
  nftables `bridge` family table, or with `br_netfilter` (`net.bridge.bridge-nf-call-*`), which
  pushes bridged IP into IP hooks and often surprises people.

#### Sources
- Linux kernel, Ethernet Bridging — https://docs.kernel.org/networking/bridge.html
- bridge(8) — https://man7.org/linux/man-pages/man8/bridge.8.html ; ip-link(8) bridge options — https://man7.org/linux/man-pages/man8/ip-link.8.html
- IEEE Std 802.1Q-2022, Bridges and Bridged Networks — https://standards.ieee.org/ieee/802.1Q/10323/ (URL unverified; standard name confirmed via the kernel doc)
- netplan bridges — https://netplan.readthedocs.io/en/stable/
- nftables bridge family and hooks — https://wiki.nftables.org/wiki-nftables/index.php/Netfilter_hooks

#### Linux mechanism and read commands
```sh
ip -j -d link show type bridge        # stp_state, forward_delay, vlan_filtering, ageing_time
bridge -j link show                   # member ports, state (forwarding/blocking), isolated flag
bridge -j fdb show br br0             # which MAC is behind which port
bridge -j vlan show                   # per-port VLAN membership
bridge -j mdb show                    # multicast snooping groups
```

#### Safety rules and pitfalls
- Moving the admin's port or the LAN IP onto or off a bridge causes a link flap and moves the IP.
  Always use apply-with-rollback.
- **Never bridge WAN into LAN.** The DHCP server would then answer the ISP's network, handing out
  leases to strangers, and the LAN would sit exposed on the ISP segment.
- A client-mode (station) Wi-Fi interface cannot be bridged without 4-address/WDS mode. The UI must
  refuse that combination or route instead.
- Turning STP on adds roughly 30 s of forwarding delay at link-up. Enable it only when loops are
  possible, or use RSTP.
- The bridge MAC can change as ports are added or removed, which changes upstream DHCP identities.
  Pin the bridge MAC.
- The bridge MTU follows its smallest member. Adding a port can lower it.
- Mistakes with VLAN filtering (a wrong PVID on the admin's port) lock the admin out at layer 2.
  Use rollback.

---

## 4. Uplink / WAN: DHCP client, static, PPPoE, captive portals

#### Plain language
The uplink is the router's own connection to the internet. Usually the internet provider's box
hands the router an address automatically (DHCP). Sometimes you type it in yourself (static). Some
DSL and fibre lines need a login with a username and password (PPPoE). Hotels and cafés often use a
"captive portal": a sign-in page that blocks the internet until you accept the terms. The router
can spot one by asking a known web address that should answer with "nothing". If a sign-in page
answers instead, there is a portal in the way.

#### Expert view
- **DHCPv4 client** (RFC 2131):
  - The exchange is DISCOVER → OFFER → REQUEST → ACK.
  - The client renews at T1 and rebinds at T2. They default to 0.5 and 0.875 of the lease time.
  - Options a router should use: 1 subnet mask, 3 router, 6 DNS, 15 domain, 26 interface MTU
    (RFC 2132), 121 classless static routes (RFC 3442), 108 IPv6-only preferred (RFC 8925) and
    114 captive-portal URI (RFC 8910).
- **Static**: address/prefix, gateway and DNS servers. The gateway must be inside the configured
  subnet (on-link).
- **PPPoE** (RFC 2516):
  - Discovery is PADI → PADO → PADR → PADS, and PADT ends the session. PPP itself (RFC 1661) runs LCP,
    authenticates with PAP or CHAP (RFC 1994), then runs IPCP and/or IPv6CP.
  - The PPPoE header plus PPP protocol field cost 8 bytes, so the MTU is 1492 on a 1500-byte
    Ethernet. RFC 4638 allows 1500 if the access network supports "baby jumbo" frames.
  - Many ISPs require a VLAN tag on the WAN.
- **IPv6 on the WAN** (RFC 7084 W-1…W-6, WAA-*, WPD-*): the router acts as a host for SLAAC or
  DHCPv6 address assignment, and as a requesting router for prefix delegation. It must keep a
  persistent DUID across reboots (W-5). With forwarding on, Linux only accepts RAs on an interface
  when `accept_ra=2` (ip-sysctl).
- **Captive portals**:
  - Architecture: RFC 8952.
  - RFC 8910 advertises the portal API URI in DHCPv4 option 114, DHCPv6 option 103 and IPv6 RA
    option type 37. It obsoletes RFC 7710, which had used code 160.
  - RFC 8908 defines the API itself: JSON over HTTPS with media type `application/captive+json`.
    Fields: `captive` (bool), `user-portal-url`, `venue-info-url`, `can-extend-session`,
    `seconds-remaining`, `bytes-remaining`.
  - Legacy detection is an HTTP probe whose exact answer is known in advance. These were checked
    live on 2026-11-30:
    - Android: `http://connectivitycheck.gstatic.com/generate_204` returns 204 with an empty body.
      Android NetworkStack's defaults also use `https://www.google.com/generate_204`.
    - Apple: `http://captive.apple.com/hotspot-detect.html` returns 200 and a body containing "Success".
    - Windows NCSI: `http://www.msftconnecttest.com/connecttest.txt` returns 200 with
      `Microsoft Connect Test`.
  - Interpreting a probe: a redirect, a different status or a different body means a portal. A
    timeout or DNS failure means no connectivity.
- **Router behind a portal** (travel-router case): the portal authorises the router's WAN MAC/IP,
  so every LAN device behind NAT shares that authorisation. The UI must give the user a way to open
  the portal page.

#### Sources
- RFC 2131 — Dynamic Host Configuration Protocol (Draft Standard, Mar 1997) — https://www.rfc-editor.org/rfc/rfc2131.html
- RFC 2132 — DHCP Options and BOOTP Vendor Extensions (Draft Standard, Mar 1997) — https://www.rfc-editor.org/rfc/rfc2132.html
- RFC 3442 — The Classless Static Route Option for DHCPv4 (Proposed Standard, Dec 2002) — https://www.rfc-editor.org/rfc/rfc3442.html
- RFC 8925 — IPv6-Only Preferred Option for DHCPv4 (Proposed Standard, Oct 2020) — https://www.rfc-editor.org/rfc/rfc8925.html
- RFC 2516 — A Method for Transmitting PPP Over Ethernet (PPPoE) (Informational, Feb 1999) — https://www.rfc-editor.org/rfc/rfc2516.html
- RFC 1661 — The Point-to-Point Protocol (PPP) (Internet Standard, Jul 1994) — https://www.rfc-editor.org/rfc/rfc1661.html
- RFC 1994 — PPP Challenge Handshake Authentication Protocol (CHAP) (Draft Standard, Aug 1996) — https://www.rfc-editor.org/rfc/rfc1994.html
- RFC 4638 — Accommodating a Maximum Transit Unit/Maximum Receive Unit (MTU/MRU) Greater Than 1492 in PPPoE (Informational, Sep 2006) — https://www.rfc-editor.org/rfc/rfc4638.html
- RFC 7084 — Basic Requirements for IPv6 Customer Edge Routers (Informational, Nov 2013; updated by RFC 9096 and RFC 9818) — https://www.rfc-editor.org/rfc/rfc7084.html
- RFC 8910 — Captive-Portal Identification in DHCP and Router Advertisements (RAs) (Proposed Standard, Sep 2020; obsoletes RFC 7710) — https://www.rfc-editor.org/rfc/rfc8910.html
- RFC 8908 — Captive Portal API (Proposed Standard, Sep 2020) — https://www.rfc-editor.org/rfc/rfc8908.html
- RFC 8952 — Captive Portal Architecture (Informational, Dec 2020) — https://www.rfc-editor.org/rfc/rfc8952.html
- Android NetworkStack captive-portal defaults (config.xml) — https://android.googlesource.com/platform/packages/modules/NetworkStack/+/refs/heads/main/res/values/config.xml
- Linux `accept_ra` semantics — https://docs.kernel.org/networking/ip-sysctl.html
- systemd.network(5) (DHCP client, IPv6 RA, PD) — https://www.freedesktop.org/software/systemd/man/latest/systemd.network.html
- pppd(8) (noble) — https://manpages.ubuntu.com/manpages/noble/man8/pppd.8.html

#### Linux mechanism and read commands
DHCP, static addressing and DHCPv6-PD are handled by netplan → systemd-networkd (v255).
PPPoE uses `pppd` with `plugin pppoe.so`; the noble ppp 2.4.9 package ships both `pppoe.so` and
`rp-pppoe.so`.
```sh
networkctl --json=short status wan0         # addresses, gateway, DNS, DHCP lease info
ip -j addr show dev wan0 ; ip -j route show default ; ip -6 -j route show default
ip -j -d link show dev ppp0                 # PPPoE session interface, MTU
sysctl -n net.ipv6.conf.wan0.accept_ra      # must be 2 on a forwarding router
# captive-portal probe, bound to the WAN, no redirects followed:
curl -s -o /dev/null -w '%{http_code}' --max-redirs 0 --interface wan0 http://connectivitycheck.gstatic.com/generate_204
```

#### Safety rules and pitfalls
- Changing the WAN type drops internet, and with it any remote admin over a VPN. Use rollback when
  the admin session arrives through the WAN.
- For static addresses, reject a gateway outside the subnet and require at least one DNS server.
- **Double NAT**: if the WAN address is RFC 1918 or `100.64.0.0/10`, warn that inbound forwarding
  and UPnP will not be reachable from the internet.
- **PPPoE MTU 1492**: clamp TCP MSS to the path MTU, e.g. nftables
  `tcp flags syn tcp option maxseg size set rt mtu`. Otherwise large HTTPS transfers stall where
  Path MTU Discovery is blackholed.
- PPPoE passwords, DDNS tokens and similar secrets must never appear in logs, backups in clear,
  or MCP tool output.
- **DHCP option 121 can install routes that override the default route.** "TunnelVision"
  (CVE-2024-3661) used this to pull traffic out of a VPN. On the WAN client, ignore classless
  routes unless a user needs them, and especially when the router itself runs a full-tunnel VPN.
- Never run a DHCP or DHCPv6 server on the WAN (RFC 6092 REC-9). A zone or bridge mistake here harms
  the ISP's other customers.
- Captive-portal probes:
  - The probe URLs belong to third parties, so each probe tells them your IP. Make the URL
    configurable and allow a self-hosted one.
  - Prefer RFC 8908 when option 114/103/RA 37 is present.
  - Probe over plain HTTP and do not follow redirects.
- No real-time clock means TLS, DNSSEC and HTTPS probes fail until NTP has synchronised. Order the
  boot sequence and surface "clock not set" as its own state.

---

## 5. DHCP server, leases, static leases; DHCPv6, SLAAC/RA, prefix delegation

#### Plain language
When a phone joins, it calls out "I'm new, who can give me an address?" The router's DHCP server
answers with an address from its pool, plus the router's own address and where to look up names.
It works like a hotel front desk handing out room keys that expire unless renewed: that is the
lease. A static lease means one device always gets the same room. With IPv6, devices usually make
their own address from the router's announcement (SLAAC) or ask DHCPv6. Prefix delegation is the
internet provider handing the router a whole block of IPv6 addresses to share out.

#### Expert view
- **DHCPv4 server** (RFC 2131):
  - DORA as above. A client DECLINEs an address if its ARP probe finds a conflict. It RELEASEs on
    shutdown and uses INFORM when it only wants options.
  - Clients renew by unicast at T1 and rebind by broadcast at T2.
  - Client identity is the client-identifier (option 61) if sent, otherwise `chaddr`. Static leases
    must match the right one.
  - Further options from RFC 2132: 12 host name, 28 broadcast, 42 NTP, 51 lease time, 53 message
    type, 54 server identifier, 55 parameter request list. Also 81 client FQDN (RFC 4702) and 82
    relay agent information (RFC 3046).
- **dnsmasq** model:
  - `dhcp-range=start,end[,netmask][,lease]` defines the pool.
  - `dhcp-host=MAC|id:client-id,IP,name,lease` defines a static lease. Static addresses do not
    have to sit inside the range, but they must be inside the subnet.
  - `dhcp-authoritative` should be set only if dnsmasq is the only DHCP server on the segment.
  - The lease file is `/var/lib/misc/dnsmasq.leases` on Debian/Ubuntu. Each line holds expiry
    (epoch), MAC, IP, hostname and client-id.
  - `--dhcp-script` runs on lease events. `--test` syntax-checks the configuration.
- **Router Advertisements** (RFC 4861):
  - Flags: M (addresses via DHCPv6) and O (other config via DHCPv6).
  - Prefix Information Option: A (SLAAC allowed), L (on-link) and P (new, RFC 9762: DHCPv6-PD
    available to clients), with preferred and valid lifetimes.
  - Router Lifetime 0 means "not a default router". MaxRtrAdvInterval defaults to 600 s.
  - DNS options: RDNSS (type 25) and DNSSL (type 31) from RFC 8106. Route Information Option from
    RFC 4191.
- **SLAAC** (RFC 4862, updated by RFC 9762) needs a /64 and duplicate-address detection. Clients
  add temporary addresses (RFC 8981). Android is widely reported not to support DHCPv6 address
  assignment (unverified here), so DNS should always be in the RA (RDNSS) as well.
- **DHCPv6** is **RFC 9915** (Jan 2026, Internet Standard, obsoletes RFC 8415):
  - Messages: Solicit/Advertise/Request/Reply, Renew/Rebind and Information-request (stateless).
  - Identities and assignments: DUIDs, IA_NA for addresses and IA_PD for prefixes.
- **Prefix delegation, CE-router duties**:
  - Request a prefix with IA_PD (RFC 7084 WPD-1), and hint at a size big enough for one /64 per LAN
    (WPD-2). Accept a different size than requested (WPD-3). Support Prefix Exclude (WPD-8, RFC 6603).
  - Assign one /64 per LAN interface (L-2).
  - Don't advertise as a default router without IPv6 upstream (G-4, L-4).
  - Deprecate an old prefix immediately when it changes (L-13).
- **Newer refinements**:
  - RFC 9096: cap LAN-side PIO lifetimes at ND_PREFERRED_LIMIT 2700 s and ND_VALID_LIMIT 5400 s,
    and handle renumbering explicitly.
  - RFC 9818: the CE router hands DHCPv6-PD prefixes to LAN devices.
  - RFC 9663: a unique prefix per client on large networks.
- **Implementation choices on Linux**: dnsmasq (`enable-ra`,
  `dhcp-range=::,constructor:br0,ra-stateless|slaac|ra-only`), systemd-networkd (`IPv6SendRA=`,
  `DHCPPrefixDelegation=`), radvd, or odhcpd (OpenWrt).

#### Sources
- RFC 2131, RFC 2132 (see section 4)
- RFC 3046 — DHCP Relay Agent Information Option (Proposed Standard, Jan 2001) — https://www.rfc-editor.org/rfc/rfc3046.html
- RFC 4702 — The DHCP Client Fully Qualified Domain Name (FQDN) Option (Proposed Standard, Oct 2006) — https://www.rfc-editor.org/rfc/rfc4702.html
- RFC 9915 — Dynamic Host Configuration Protocol for IPv6 (DHCPv6) (Internet Standard, Jan 2026; obsoletes RFC 8415) — https://www.rfc-editor.org/rfc/rfc9915.html
- RFC 8415 — DHCPv6 (Proposed Standard, Nov 2018; **obsoleted by RFC 9915**) — https://www.rfc-editor.org/rfc/rfc8415.html
- RFC 4861 — Neighbor Discovery for IP version 6 (IPv6) (Draft Standard, Sep 2007) — https://www.rfc-editor.org/rfc/rfc4861.html
- RFC 4862 — IPv6 Stateless Address Autoconfiguration (Draft Standard, Sep 2007; updated by RFC 9762) — https://www.rfc-editor.org/rfc/rfc4862.html
- RFC 8106 — IPv6 Router Advertisement Options for DNS Configuration (Proposed Standard, Mar 2017) — https://www.rfc-editor.org/rfc/rfc8106.html
- RFC 4191 — Default Router Preferences and More-Specific Routes (Proposed Standard, Nov 2005) — https://www.rfc-editor.org/rfc/rfc4191.html
- RFC 6603 — Prefix Exclude Option for DHCPv6-based Prefix Delegation (Proposed Standard, May 2012) — https://www.rfc-editor.org/rfc/rfc6603.html
- RFC 9096 — Improving the Reaction of Customer Edge Routers to IPv6 Renumbering Events (BCP, Aug 2021) — https://www.rfc-editor.org/rfc/rfc9096.html
- RFC 9818 — DHCPv6 Prefix Delegation on IPv6 Customer Edge (CE) Routers in LANs (Informational, Jul 2025) — https://www.rfc-editor.org/rfc/rfc9818.html
- RFC 9762 — Using Router Advertisements to Signal the Availability of DHCPv6 Prefix Delegation to Clients (Proposed Standard, Jun 2025) — https://www.rfc-editor.org/rfc/rfc9762.html
- RFC 9663 — Using DHCPv6-PD to Allocate Unique IPv6 Prefixes per Client in Large Broadcast Networks (Informational, Oct 2024) — https://www.rfc-editor.org/rfc/rfc9663.html
- RFC 7084 (requirement IDs above) — https://www.rfc-editor.org/rfc/rfc7084.html
- dnsmasq man page — https://thekelleys.org.uk/dnsmasq/docs/dnsmasq-man.html (noble copy: https://manpages.ubuntu.com/manpages/noble/man8/dnsmasq.8.html)

#### Linux mechanism and read commands
```sh
cat /var/lib/misc/dnsmasq.leases            # expiry MAC IP hostname client-id
dnsmasq --test -C /etc/dnsmasq.d/wick.conf  # syntax check before applying
networkctl --json=short status br0          # if networkd sends RAs / does PD
ip -6 -j addr show dev br0                  # the /64 carved from the delegated prefix
ip -6 -j route show table all               # delegated prefix (often an unreachable route for the remainder)
```

#### Safety rules and pitfalls
- **Pool validation**:
  - The pool must lie inside the LAN subnet.
  - The pool must exclude the router's own address, the network and broadcast addresses, and every
    static-lease address.
  - start ≤ end.
- **Static leases**: unique MAC (or client-id) and unique IP, inside the subnet, and not the router.
  Warn when the MAC is locally administered (randomised; section 16).
- **Exactly one DHCP server per L2 segment.** Detect a rogue or ISP DHCP server on the LAN before
  enabling `dhcp-authoritative`.
- **Changing the LAN subnet** leaves clients on old addresses until their leases expire, and cuts the
  admin off. Use rollback, and say in the UI that devices may need to reconnect.
- Short leases help with randomised MACs and guest churn. Long leases suit stable devices.
- **IPv6 RAs**:
  - Never send RAs with a non-zero Router Lifetime while there is no IPv6 upstream (RFC 7084 G-4/L-4).
  - Keep the M/O flags consistent with the services actually running.
  - Cap lifetimes (RFC 9096).
  - Deprecate old prefixes on change.
- Persist the DUID. Otherwise every reboot can bring a new delegated prefix (RFC 7084 W-5).
- If the ISP delegates only a /64, only one LAN can do SLAAC (WPD-3). Tell the user rather than
  silently breaking the other LANs.
- Hostnames from DHCP (option 12/81) are attacker-controlled strings. Escape them everywhere: UI,
  DNS, logs and MCP output.

---

## 6. DNS: recursion vs forwarding, caching, local names, rebinding, DoH/DoT, DNSSEC

#### Plain language
People remember names like example.com, but computers need number addresses. DNS is the internet's
phone book. A *recursive* resolver looks a name up itself: it asks the root, then ".com", then
example.com's own server. A *forwarder* passes the question to another resolver and remembers the
answer for a while (its cache). The router can also answer for home names like
`printer.home.arpa`. Encrypted DNS (DoT and DoH) hides your questions from people listening on the
way. DNSSEC lets a resolver check that an answer wasn't forged.

#### Expert view
- **Basics**: terminology follows RFC 9499. The protocol is RFC 1034/1035, negative caching is
  RFC 2308, and defence against forged answers (random IDs and source ports) is RFC 5452.
- **Recursive vs forwarding**:
  - A recursive resolver (e.g. Unbound 1.19.2 on noble) iterates from the root hints.
  - A forwarder (dnsmasq 2.90/2.91) sends queries to upstream recursive servers and caches answers.
    dnsmasq's cache defaults to 150 names; `--cache-size` changes it.
- **Local names**:
  - dnsmasq answers from `/etc/hosts` and from DHCP hostnames, and `domain=` / `local=/home.arpa/`
    keep the local zone from leaking upstream.
  - `home.arpa.` is the special-use domain for home networks (RFC 8375). `.local` belongs to
    Multicast DNS (RFC 6762) and should not be served by unicast DNS.
  - Reverse lookups for private ranges are "locally served zones" (RFC 6303). dnsmasq's
    `bogus-priv` answers them NXDOMAIN, and `domain-needed` never forwards dotless names.
- **DNS rebinding**: a malicious domain first resolves to the attacker's server, then to a LAN
  address. The victim's browser then lets attacker script talk to LAN devices, such as the router UI
  or an MCP endpoint (Jackson et al., CCS 2007). Two defences, both needed:
  - **Resolver side**: drop upstream answers that point into private ranges (dnsmasq
    `stop-dns-rebind`, with exemptions `rebind-localhost-ok` and `rebind-domain-ok=/example/`; Unbound
    `private-address`).
  - **Service side**: every LAN HTTP service validates the `Host` header (and `Origin` for MCP).
- **Encrypted DNS**:
  - DoT (RFC 7858) runs on TCP 853, with usage profiles (strict vs opportunistic) in RFC 8310.
  - DoH (RFC 8484) uses HTTPS with media type `application/dns-message`, by GET with `?dns=`
    base64url or by POST.
  - DoQ is RFC 9250.
  - Discovery: DDR (RFC 9462) via the `_dns.resolver.arpa` SVCB lookup, and DNR (RFC 9463) via
    DHCP/RA options.
  - dnsmasq does not speak DoT or DoH upstream. Use systemd-resolved `DNSOverTLS=`, Unbound
    `forward-tls-upstream`, or a separate stub proxy (packaging for the latter unverified).
- **DNSSEC**: specified in RFC 4033/4034/4035, with operational BCP RFC 9364.
  - A validator needs the root trust anchor and **correct time**. dnsmasq `--dnssec` plus
    `--trust-anchor`; `--dnssec-no-timecheck` exists precisely because clockless devices cannot
    validate before NTP.
  - Validated answers carry the AD bit. With DNSSEC on, dnsmasq won't allow a cache smaller than the
    default.
  - Local unsigned zones must be marked insecure or kept out of validation.

#### Sources
- RFC 1034 — Domain names - concepts and facilities (Internet Standard, Nov 1987) — https://www.rfc-editor.org/rfc/rfc1034.html
- RFC 1035 — Domain names - implementation and specification (Internet Standard, Nov 1987) — https://www.rfc-editor.org/rfc/rfc1035.html
- RFC 9499 — DNS Terminology (BCP, Mar 2024; obsoletes RFC 8499) — https://www.rfc-editor.org/rfc/rfc9499.html
- RFC 2308 — Negative Caching of DNS Queries (DNS NCACHE) (Proposed Standard, Mar 1998) — https://www.rfc-editor.org/rfc/rfc2308.html
- RFC 5452 — Measures for Making DNS More Resilient against Forged Answers (Proposed Standard, Jan 2009) — https://www.rfc-editor.org/rfc/rfc5452.html
- RFC 8375 — Special-Use Domain 'home.arpa.' (Proposed Standard, May 2018) — https://www.rfc-editor.org/rfc/rfc8375.html
- RFC 6761 — Special-Use Domain Names (Proposed Standard, Feb 2013) — https://www.rfc-editor.org/rfc/rfc6761.html
- RFC 6762 — Multicast DNS (Proposed Standard, Feb 2013) — https://www.rfc-editor.org/rfc/rfc6762.html
- RFC 6303 — Locally Served DNS Zones (BCP, Jul 2011) — https://www.rfc-editor.org/rfc/rfc6303.html
- RFC 7858 — Specification for DNS over Transport Layer Security (TLS) (Proposed Standard, May 2016; updated by RFC 8310) — https://www.rfc-editor.org/rfc/rfc7858.html
- RFC 8310 — Usage Profiles for DNS over TLS and DNS over DTLS (Proposed Standard, Mar 2018) — https://www.rfc-editor.org/rfc/rfc8310.html
- RFC 8484 — DNS Queries over HTTPS (DoH) (Proposed Standard, Oct 2018) — https://www.rfc-editor.org/rfc/rfc8484.html
- RFC 9250 — DNS over Dedicated QUIC Connections (Proposed Standard, May 2022) — https://www.rfc-editor.org/rfc/rfc9250.html
- RFC 9462 — Discovery of Designated Resolvers (Proposed Standard, Nov 2023) — https://www.rfc-editor.org/rfc/rfc9462.html
- RFC 9463 — DHCP and Router Advertisement Options for the Discovery of Network-designated Resolvers (DNR) (Proposed Standard, Nov 2023) — https://www.rfc-editor.org/rfc/rfc9463.html
- RFC 4033 — DNS Security Introduction and Requirements (Proposed Standard, Mar 2005) — https://www.rfc-editor.org/rfc/rfc4033.html
- RFC 4034 — Resource Records for the DNS Security Extensions (Proposed Standard, Mar 2005) — https://www.rfc-editor.org/rfc/rfc4034.html
- RFC 4035 — Protocol Modifications for the DNS Security Extensions (Proposed Standard, Mar 2005) — https://www.rfc-editor.org/rfc/rfc4035.html
- RFC 9364 — DNS Security Extensions (DNSSEC) (BCP, Feb 2023) — https://www.rfc-editor.org/rfc/rfc9364.html
- Jackson, Barth, Bortz, Shao, Boneh, "Protecting Browsers from DNS Rebinding Attacks", ACM CCS 2007, DOI 10.1145/1315245.1315298
- dnsmasq man page (rebind, DNSSEC, cache options) — https://thekelleys.org.uk/dnsmasq/docs/dnsmasq-man.html
- unbound.conf(5) — https://unbound.docs.nlnetlabs.nl/en/latest/manpages/unbound.conf.html
- resolvectl(1) (noble) — https://manpages.ubuntu.com/manpages/noble/man1/resolvectl.1.html

#### Linux mechanism and read commands
Ubuntu runs systemd-resolved with a stub listener on 127.0.0.53:53. If dnsmasq binds
0.0.0.0:53 it will clash. Give dnsmasq `bind-interfaces` and `interface=br0` (or
`listen-address=`), or set `DNSStubListener=no` in resolved.
```sh
resolvectl status
resolvectl query --json=short example.com          # v252+
resolvectl show-server-state --json=short          # v255
dig @192.168.1.1 example.com +dnssec               # from bind9-dnsutils; check the AD flag
kill -USR1 "$(pidof dnsmasq)"                       # dnsmasq writes cache statistics to the log
ss -tulpnH 'sport = :53'                            # who is listening on 53 (text only)
```

#### Safety rules and pitfalls
- Never answer DNS on the WAN (RFC 6092 REC-8). Open resolvers get abused for amplification.
- Bind DNS to LAN/VPN interfaces explicitly, and resolve the port-53 clash with systemd-resolved.
- DNSSEC with a wrong clock breaks all DNS. Gate validation on time sync, and show the reason.
- Rebind protection breaks services that legitimately return private IPs (split-horizon corporate
  VPN names, some media servers). Provide a per-domain exemption list. Don't turn protection off globally.
- Choosing a DoH/DoT upstream is a trust decision, because that provider sees every query. Show who
  it is.
- Apps and browsers can bypass the router with their own DoH, which skips local names and blocking
  (section 7). Document this honestly.
- If DNS policy is applied on IPv4 only, IPv6 clients that learn other resolvers from RDNSS bypass
  it. Keep v4 and v6 DNS settings in step.
- The local domain must not be a real public TLD. Default to `home.arpa`.

---

## 7. DNS-based ad and tracker blocking (sinkhole)

#### Plain language
A blocklist is a long list of names of ad and tracker servers. When a device asks the router for
one of those names, the router answers "no such place" (or "0.0.0.0"), so the ad never loads. It
can't block ads that come from the same name as the thing you want, like ads inside some video
apps. Sometimes it blocks something you need. When that happens, you add the name to an allowlist.

#### Expert view
- **List formats**:
  - *hosts*: `0.0.0.0 ads.example.com`, one exact name per line, no wildcards.
  - *Plain domains*: one name per line. Whether subdomains are included depends on the consumer.
  - *Adblock style*: `||example.com^`, which includes subdomains.
  - *dnsmasq*: `local=/example.com/` or `address=/example.com/`. Both cover all subdomains.
    `address=/example.com/` (no IP) returns NXDOMAIN; `address=/example.com/#` returns 0.0.0.0 and
    `::`. A more specific `server=/good.example.com/#` sends that subdomain to the normal upstreams,
    which is the allowlist mechanism.
  - *RPZ* (Response Policy Zones): for BIND, Unbound, Knot and PowerDNS.
- **Response choice**: NXDOMAIN, or the null address 0.0.0.0/`::`. StevenBlack recommends 0.0.0.0
  over 127.0.0.1: it fails faster and does not hit a local web server. Always answer AAAA as well,
  or IPv6 leaks past the block.
- **Limits**:
  - Encrypted DNS that bypasses the router (section 6).
  - Hard-coded IPs.
  - Ads served from first-party hostnames.
  - CNAME cloaking: a first-party name that CNAMEs to a tracker. Whether dnsmasq matches the CNAME
    target was not checked (unverified).
- **Well-known open lists** (licences checked 2026-11-30):

  | List | Licence | Formats | Notes |
  |---|---|---|---|
  | StevenBlack/hosts — https://github.com/StevenBlack/hosts | Repo: **MIT** | hosts | Unified list merges upstream sources with their own licences, e.g. AdAway CC BY 3.0, KADhosts CC BY-SA 4.0, MVPS **CC BY-NC-SA 4.0**, Dan Pollock / someonewhocares **"non-commercial with attribution"**, Tiuxo CC BY 4.0, minecraft-hosts CC0, yoyo.org (no licence listed). Optional category extensions exist (social, porn, etc.). |
  | Hagezi DNS blocklists — https://github.com/hagezi/dns-blocklists | **GPL-3.0** | Adblock, dnsmasq (2.86+), wildcard, RPZ | Tiers light / normal ("multi") / pro / pro.plus / ultimate. Hosts format moved to a separate legacy repo. |
  | OISD — https://oisd.nl/ | Website states no licence. The GitHub repo `sjhgvr/oisd` reports **GPL-3.0** (unclear; confirm with the maintainer). | ABP, dnsmasq, wildcard domains | Variants big / small / nsfw. Hosts and plain-domains formats discontinued 2024-01-01. Stated aim is functionality first, few false positives. |

- **False positives** usually hit:
  - CDNs and shared hosts;
  - link shorteners and affiliate or email click-tracking redirects;
  - telemetry endpoints an app needs to work;
  - push-notification or OS-update hosts;
  - captive-portal and connectivity-check hosts.

  Mitigations:
  - allowlist with priority over the blocklist;
  - per-device bypass;
  - "pause for N minutes";
  - a recent-blocks view.

#### Sources
- dnsmasq `--address`, `--server`, `--local`, `--addn-hosts` semantics — https://thekelleys.org.uk/dnsmasq/docs/dnsmasq-man.html
- StevenBlack hosts README (source table with per-source licences; 0.0.0.0 rationale) — https://github.com/StevenBlack/hosts/blob/master/readme.md
- Hagezi README (formats and tiers) — https://github.com/hagezi/dns-blocklists
- OISD home page (variants, formats, philosophy) — https://oisd.nl/
- Unbound RPZ / local-zone — https://unbound.docs.nlnetlabs.nl/en/latest/manpages/unbound.conf.html

#### Linux mechanism and read commands
With dnsmasq, put converted lists in `addn-hosts=/var/lib/wick/blocklists/` (a directory is
allowed) or as `local=/…/` lines in a `conf-dir`. SIGHUP re-reads addn-hosts files but **not** the
main configuration, so dnsmasq-format lists in conf-dir need a restart. Large lists (200k+ names)
cost memory; measure on the target.
```sh
dig @192.168.1.1 doubleclick.net A +short ; dig @192.168.1.1 doubleclick.net AAAA +short
grep -c . /var/lib/wick/blocklists/*.hosts        # entry counts per list
```

#### Safety rules and pitfalls
- **Ignore the IP column in hosts-format lists.** A malicious or compromised list could map
  `bank.example` to an attacker's address. Only ever synthesise NXDOMAIN or the null address.
- **Licences**:
  - Do not bundle third-party lists in the firmware image. Some StevenBlack sources are
    non-commercial, Hagezi is GPL-3.0, and OISD's terms are unclear.
  - Download lists at runtime, on the user's choice.
  - Record for each list: source URL, licence, fetch time, SHA-256, entry count.
- **Fetching**: use HTTPS, cap the size, parse strictly (valid hostnames only), and keep the
  last-known-good list if an update fails.
- **Never block** the router's own needs: NTP, its update source, captive-portal and connectivity
  checks, list sources, the configured DoH/DoT upstream, and local names.
- Allowlist always wins. Show which list blocked a name.
- Per-client query logs reveal people's browsing. Keep them off by default, keep retention short,
  and restrict access (including through MCP).

---

## 8. Routing table, longest-prefix match, metrics, default route, static and policy routing, ECMP

#### Plain language
The routing table is the router's map of which door leads where. For each packet it picks the most
specific entry that matches: a street address beats a city, and a city beats "anywhere else".
"Anywhere else" is the default route, usually the door to the internet. Policy routing lets the
router keep several maps and pick one based on who is sending or what kind of traffic it is. ECMP
spreads traffic over two equally good doors.

#### Expert view
- **Lookup**: longest-prefix match wins (the IPv4 router requirements are RFC 1812). Among routes with
  equal prefixes, the lowest `metric` (preference) wins.
- **Route types**: unicast, `unreachable`, `blackhole`, `prohibit`, `local`, `broadcast`.
- **Tables**: `local` (255), `main` (254), `default` (253), plus user tables 1–252 (names in
  `/etc/iproute2/rt_tables`).
- **Policy routing (RPDB)**: rules are evaluated by priority. The defaults are 0 → lookup local,
  32766 → lookup main, 32767 → lookup default.
  - Selectors: `from`, `to`, `iif`, `oif`, `fwmark[/mask]`, `uidrange`, `ipproto`, `sport`/`dport`.
  - `suppress_prefixlength N` rejects a lookup result whose prefix length is N or shorter.
    wg-quick uses `suppress_prefixlength 0` to ignore the main table's default route.
  - Marks are set by nftables (`meta mark set`) and saved and restored per connection with
    `ct mark`.
- **Static routes**: `ip route add 10.20.0.0/16 via 192.168.1.2 dev br0 metric 100`. The gateway
  must be reachable on-link.
- **ECMP**:
  - Classic form: `ip route add default nexthop via A dev wan0 weight 3 nexthop via B dev wan1
    weight 1`. Selection is hash-threshold per flow.
  - Nexthop objects: `ip nexthop add id 1 via A dev wan0`, then
    `ip nexthop add id 10 group 1,3/2,1 type mpath|resilient`. A **resilient** group uses buckets
    so that adding or removing a member moves as few flows as possible.
  - The hash fields come from `net.ipv4.fib_multipath_hash_policy`: 0 = L3 (default), 1 = L4
    5-tuple, 2 = L3 or inner L3, 3 = custom via `fib_multipath_hash_fields`. IPv6 has its own
    `net.ipv6.fib_multipath_hash_policy`.
  - `fib_multipath_use_neigh` avoids nexthops whose neighbour entry has failed.
  - Linux does **not** health-check gateways. A route stays as long as its link is up (section 13).
- **Background**: RFC 2991/2992 analyse multipath next-hop selection and the cost of reordering.
  RFC 6438 covers the IPv6 flow label for ECMP.
- **Reverse-path filtering**: `rp_filter` 1 is strict (RFC 3704 strict reverse path) and 2 is loose.
  systemd v255's `50-default.conf` sets interfaces to 2. Whether Ubuntu overrides this was not
  checked; read it on the target.

#### Sources
- RFC 1812 — Requirements for IP Version 4 Routers (Proposed Standard, Jun 1995) — https://www.rfc-editor.org/rfc/rfc1812.html
- RFC 4632 — CIDR (BCP, Aug 2006) — https://www.rfc-editor.org/rfc/rfc4632.html
- RFC 2991 — Multipath Issues in Unicast and Multicast Next-Hop Selection (Informational, Nov 2000) — https://www.rfc-editor.org/rfc/rfc2991.html
- RFC 2992 — Analysis of an Equal-Cost Multi-Path Algorithm (Informational, Nov 2000) — https://www.rfc-editor.org/rfc/rfc2992.html
- RFC 6438 — Using the IPv6 Flow Label for Equal Cost Multipath Routing and Link Aggregation in Tunnels (Proposed Standard, Nov 2011) — https://www.rfc-editor.org/rfc/rfc6438.html
- RFC 3704 — Ingress Filtering for Multihomed Networks (BCP, Mar 2004) — https://www.rfc-editor.org/rfc/rfc3704.html
- ip-route(8) — https://man7.org/linux/man-pages/man8/ip-route.8.html ; ip-rule(8) — https://man7.org/linux/man-pages/man8/ip-rule.8.html ; ip-nexthop(8) — https://man7.org/linux/man-pages/man8/ip-nexthop.8.html
- Kernel IP sysctls (`fib_multipath_hash_policy`, `fib_multipath_use_neigh`, `rp_filter`) — https://docs.kernel.org/networking/ip-sysctl.html
- systemd default sysctls — https://github.com/systemd/systemd/blob/v255/sysctl.d/50-default.conf

#### Linux mechanism and read commands
```sh
ip -j route show table all ; ip -6 -j route show table all
ip -j rule show ; ip -6 -j rule show
ip -j nexthop show
ip -j route get 1.1.1.1 from 192.168.1.10 iif br0 mark 0x100     # dry-run a lookup
sysctl net.ipv4.fib_multipath_hash_policy net.ipv4.conf.all.rp_filter
```

#### Safety rules and pitfalls
- Replacing or deleting the default route cuts remote admin. Use rollback.
- Reject a static route whose gateway is not on-link, and reject routes for the router's own
  addresses.
- Warn when a static route is **more specific than a connected LAN route** and would steal LAN
  traffic.
- Rules are ordered by priority. Show the evaluated order, and offer a "test this packet" box backed
  by `ip route get`.
- IPv4 and IPv6 have separate tables and rules. A change made in one family only is a common bug.
- With a full-tunnel VPN, keep a route to the tunnel endpoint outside the tunnel to avoid a routing
  loop (wg-quick does this with fwmark).
- Strict `rp_filter` drops legitimate replies under multi-WAN or policy routing. Use loose mode (2)
  there.

---

## 9. Firewall: stateful filtering, conntrack, zones, nftables, default deny, RFC 6092 / RFC 7084

#### Plain language
The firewall is the guard at the door. It remembers conversations your devices started (that is
what "stateful" means), so it lets the replies back in, and it turns away strangers knocking from
the internet. Zones group the doors: "lan" is the family, "wan" is the street. Policies say what
happens if no rule matches. Inside to outside is allowed; outside to inside is refused.

#### Expert view
- **Netfilter hooks**:
  - `prerouting`, `input` (to the router itself), `forward` (through the router), `output` (from the
    router) and `postrouting`;
  - `ingress` and `egress` in the netdev family.
- **nftables structure**:
  - Families: `ip`, `ip6`, `inet` (both), `bridge`, `arp`, `netdev`.
  - A base chain declares `type filter|nat|route hook <h> priority <p>; policy accept|drop;`.
  - Named priorities: raw −300, conntrack −200, mangle −150, dstnat −100, filter 0, security 50,
    srcnat 100. Bridge-family values differ. Lower numbers run first.
  - Every base chain on a hook runs. An `accept` in one table does **not** stop a `drop` in another
    table at the same hook. This matters when ufw, Docker or other managers add their own tables.
- **Conntrack**:
  - States are `new`, `established`, `related`, `invalid`, `untracked`.
  - The usual chain opens with `ct state established,related accept` and `ct state invalid drop`.
  - Timeouts are sysctls (`nf_conntrack_tcp_timeout_established` defaults to 432000 s, i.e. 5 days).
    `nf_conntrack_max` caps the table size.
- **Atomic loading**: an `nft -f` file is applied as one transaction, so a file that starts with
  `flush ruleset` replaces everything atomically. `nft -c -f file` validates without applying.
- **OpenWrt firewall4 model**, from `/etc/config/firewall` in openwrt/firewall4. This is a
  reference design, not something to import.
  - `defaults`: input REJECT, output ACCEPT, forward REJECT, `syn_flood 1`.
  - Zone `lan`: input/output/forward ACCEPT.
  - Zone `wan` (networks wan and wan6): input REJECT, output ACCEPT, forward DROP, `masq 1`,
    `mtu_fix 1`.
  - `forwarding lan → wan`.
  - Default WAN rules: Allow-DHCP-Renew (UDP 68, IPv4), Allow-Ping (IPv4 echo-request),
    Allow-IGMP, Allow-DHCPv6 (UDP 546 to `fe80::/10`), Allow-MLD (ICMPv6 130/131/132/143 from
    `fe80::/10`), Allow-ICMPv6-Input (echo, unreachable, packet-too-big, time-exceeded,
    parameter-problem codes, RS/RA/NS/NA; limit 1000/s), Allow-ICMPv6-Forward, Allow-IPSec-ESP,
    Allow-ISAKMP.
- **RFC 6092** (IPv6 simple security for residential CPE). The recommendations to mirror:
  - Inbound and outbound anti-spoofing: REC-5 and REC-6.
  - Don't forward ULA to or from outside by default: REC-7.
  - No DNS (REC-8) and no DHCPv6 (REC-9) service on the exterior.
  - Filter idle timers of at least 2 minutes (REC-12/14). Endpoint-independent filtering if
    transparency matters, address-dependent if strictness matters (REC-11/17/33).
  - Don't block IPsec ESP/AH/IKE by default: REC-21..24.
  - Answer unsolicited inbound SYN with ICMPv6 "administratively prohibited" after at least 6 s:
    REC-34.
  - Offer a "transparent mode" option: REC-49.
  - **No management services on the exterior by default: REC-50.**
- **ICMPv6 must pass**: neighbour discovery and Packet Too Big are required for IPv6 to work at all
  (RFC 4890, RFC 4443).
- **Anti-spoofing**: BCP 38 (RFC 2827) and BCP 84 (RFC 3704). RFC 7084 S-2 says a CE router SHOULD
  filter ingress, and S-1 says it SHOULD implement RFC 6092.
- **RFC 7084 as a parity checklist**:
  - G-1..G-5 general;
  - W-1..W-6 WAN;
  - WAA-1..WAA-10 WAN addressing;
  - WPD-1..WPD-8 prefix delegation;
  - L-1..L-14 LAN;
  - S-1..S-3 security;
  - plus 6RD/DS-Lite sections.

  Updated by RFC 9096 (renumbering) and RFC 9818 (PD to LAN devices).

#### Sources
- nftables wiki: Netfilter hooks (hooks, families, priorities) — https://wiki.nftables.org/wiki-nftables/index.php/Netfilter_hooks
- nftables wiki: Atomic rule replacement — https://wiki.nftables.org/wiki-nftables/index.php/Atomic_rule_replacement
- nftables wiki: conntrack matching — https://wiki.nftables.org/wiki-nftables/index.php/Matching_connection_tracking_stateful_metainformation
- nftables wiki: simple home-router ruleset — https://wiki.nftables.org/wiki-nftables/index.php/Simple_ruleset_for_a_home_router
- nft(8) (noble; `-j`, `-c`) — https://manpages.ubuntu.com/manpages/noble/man8/nft.8.html
- Kernel conntrack sysctls — https://docs.kernel.org/networking/nf_conntrack-sysctl.html
- OpenWrt firewall4 source and default config — https://github.com/openwrt/firewall4 (wiki: https://openwrt.org/docs/guide-user/firewall/firewall_configuration)
- RFC 6092 — Recommended Simple Security Capabilities in Customer Premises Equipment (CPE) for Providing Residential IPv6 Internet Service (Informational, Jan 2011) — https://www.rfc-editor.org/rfc/rfc6092.html
- RFC 7084 — Basic Requirements for IPv6 Customer Edge Routers (Informational, Nov 2013) — https://www.rfc-editor.org/rfc/rfc7084.html
- RFC 9096 and RFC 9818 (see section 5)
- RFC 4890 — Recommendations for Filtering ICMPv6 Messages in Firewalls (Informational, May 2007) — https://www.rfc-editor.org/rfc/rfc4890.html
- RFC 4443 — ICMPv6 for IPv6 (Internet Standard, Mar 2006) — https://www.rfc-editor.org/rfc/rfc4443.html
- RFC 2827 — Network Ingress Filtering: Defeating Denial of Service Attacks which employ IP Source Address Spoofing (BCP 38, May 2000) — https://www.rfc-editor.org/rfc/rfc2827.html
- RFC 3704 — Ingress Filtering for Multihomed Networks (BCP 84, Mar 2004) — https://www.rfc-editor.org/rfc/rfc3704.html

#### Linux mechanism and read commands
nftables 1.0.9 on kernel 6.8. iptables on Ubuntu 24.04 is the nft backend, so ufw and Docker rules
show up as extra nft tables.
```sh
nft -j list ruleset                 # whole ruleset, every table (including foreign ones)
nft -j list counters                # named counters
nft -c -f /run/wick/candidate.nft   # validate a candidate before applying
conntrack -C ; conntrack -S         # table size and per-CPU stats
conntrack -L -o extended            # flows (text; -o xml also available)
sysctl net.netfilter.nf_conntrack_max net.netfilter.nf_conntrack_count
```

#### Safety rules and pitfalls
- **Lockout is the main risk.** Every firewall change must:
  1. pass `nft -c`;
  2. be applied atomically;
  3. keep `ct state established,related accept` first;
  4. keep an explicit allow for the admin's *current* source address/interface to the admin port;
  5. run under apply-with-rollback (section 18).
- Default-deny inbound on WAN for **both** IPv4 and IPv6. Use the `inet` family so rules can't
  diverge. If IPv6 is forgotten, LAN devices with global addresses are exposed.
- Keep the essential ICMPv6 types (NDP, Packet Too Big) and the DHCP/DHCPv6 client replies on WAN
  open. Blocking them breaks connectivity in confusing ways.
- Show foreign nft tables (Docker, ufw) and explain that their drops still apply.
- Rule changes affect only **new** connections. Existing established flows keep going, and NAT changes
  need a targeted `conntrack -D`. Say this in the UI.
- Watch `nf_conntrack_count` against `nf_conntrack_max`. A full table silently drops new
  connections.
- Prefer REJECT on LAN-facing input (fast failure) and DROP or REJECT on WAN. Rate-limit what gets
  logged.

---

## 10. NAT: masquerade/SNAT, DNAT (port forwarding), RFC 3022/4787, hairpinning, UPnP/NAT-PMP/PCP, DMZ

#### Plain language
At home, all your devices share one public internet address. The router rewrites each outgoing
letter so it carries the shared address, remembers who really sent it, and rewrites the replies on
the way back. That is masquerading. Port forwarding is a sign on the front door: "visitors for door
8080, please go to the game console". UPnP lets apps put up those signs by themselves. That's handy,
but malware can do it too. A "DMZ host" receives every stranger who knocks. Avoid it.

#### Expert view
- **Standards**:
  - Traditional NAT/NAPT is RFC 3022. RFC 2663 is the terminology.
  - **RFC 4787** (UDP behaviour) requirements:
    - REQ-1: endpoint-independent mapping, so the same internal endpoint gets the same external
      endpoint whatever the destination.
    - REQ-5: the UDP mapping timer must not expire in under 2 minutes, and a default of 5 minutes or
      more is RECOMMENDED.
    - REQ-8: endpoint-independent filtering for transparency, address-dependent filtering for
      strictness.
    - REQ-9: a NAT MUST support hairpinning, and the hairpinned packet carries the external source
      address and port.
  - **RFC 5382** (TCP): the established idle timeout must be at least 2 h 4 min, and the transitory
    timeout at least 4 min.
  - RFC 5508 covers ICMP. RFC 7857 updates all three. RFC 6888 covers carrier-grade NAT.
- **Linux implementation**:
  - `masquerade` (srcnat hook in postrouting) uses the outgoing interface's current address. It
    suits dynamic WANs, and its mappings are dropped when the interface goes down.
  - `snat to <addr>` suits a static WAN address.
  - Port forwarding is `dnat to 192.168.1.20:8080` in prerouting (dstnat), plus a forward-chain
    accept (`ct status dnat accept`). DNATed traffic goes through **forward**, not input.
  - Linux NAT keeps mappings per conntrack 5-tuple. How closely it matches RFC 4787 EIM/EIF should
    be measured (for example with STUN, RFC 8489), not assumed (unverified).
- **Hairpinning / NAT loopback**: a LAN client uses the public address to reach a LAN server.
  This needs DNAT on LAN-ingress traffic to the WAN address **plus** SNAT, so the reply returns
  through the router. Split-horizon DNS, where the name resolves to the LAN IP inside, is the
  cleaner fix.
- **Automatic port mapping**:
  - UPnP IGD (Open Connectivity Foundation, formerly the UPnP Forum) uses SSDP discovery and SOAP
    AddPortMapping.
  - NAT-PMP (RFC 6886) and PCP (RFC 6887) both run on UDP 5351. PCP has MAP and PEER opcodes and a
    THIRD_PARTY option that maps ports for *another* host.
  - miniupnpd implements all three. It has `secure_mode` (a client may only map to its own IP; on
    by default), allow/deny ACLs (the sample config suggests ports ≥1024 and ending in a deny-all),
    and lease expiry.
  - RFC 6092 REC-48 says gateways SHOULD offer such a protocol. RFC 7084 W-6 asks for a PCP
    client for the router's own apps.
- **Known abuse**: CallStranger (CVE-2020-12695) abused UPnP SUBSCRIBE callbacks to other networks.
  UPnP exposed on the WAN side is a long-standing problem.
- **DMZ host**: every unsolicited inbound flow goes to one internal host. That is equivalent to
  putting it on the internet with no firewall.

#### Sources
- RFC 3022 — Traditional IP Network Address Translator (Traditional NAT) (Informational, Jan 2001) — https://www.rfc-editor.org/rfc/rfc3022.html
- RFC 2663 — IP Network Address Translator (NAT) Terminology and Considerations (Informational, Aug 1999) — https://www.rfc-editor.org/rfc/rfc2663.html
- RFC 4787 — Network Address Translation (NAT) Behavioral Requirements for Unicast UDP (BCP, Jan 2007; updated by RFC 6888, RFC 7857) — https://www.rfc-editor.org/rfc/rfc4787.html
- RFC 5382 — NAT Behavioral Requirements for TCP (BCP, Oct 2008) — https://www.rfc-editor.org/rfc/rfc5382.html
- RFC 5508 — NAT Behavioral Requirements for ICMP (BCP, Apr 2009) — https://www.rfc-editor.org/rfc/rfc5508.html
- RFC 7857 — Updates to Network Address Translation (NAT) Behavioral Requirements (BCP, Apr 2016) — https://www.rfc-editor.org/rfc/rfc7857.html
- RFC 6888 — Common Requirements for Carrier-Grade NATs (CGNs) (BCP, Apr 2013) — https://www.rfc-editor.org/rfc/rfc6888.html
- RFC 6886 — NAT Port Mapping Protocol (NAT-PMP) (Informational, Apr 2013) — https://www.rfc-editor.org/rfc/rfc6886.html
- RFC 6887 — Port Control Protocol (PCP) (Proposed Standard, Apr 2013) — https://www.rfc-editor.org/rfc/rfc6887.html
- RFC 8489 — Session Traversal Utilities for NAT (STUN) (Proposed Standard, Feb 2020) — https://www.rfc-editor.org/rfc/rfc8489.html
- UPnP specifications (OCF) — https://openconnectivity.org/developer/specifications/upnp-resources/upnp/
- miniupnpd (sample config: `secure_mode`, ACLs) — https://github.com/miniupnp/miniupnp
- CVE-2020-12695 (CallStranger) — https://nvd.nist.gov/vuln/detail/CVE-2020-12695
- nftables wiki: NAT — https://wiki.nftables.org/wiki-nftables/index.php/Performing_Network_Address_Translation_(NAT)

#### Linux mechanism and read commands
```sh
nft -j list ruleset                   # masquerade / snat / dnat rules
conntrack -L --src-nat                # flows being source-NATed
conntrack -L --dst-nat                # flows hitting a port forward
ip -j addr show dev wan0              # detect RFC1918 / 100.64/10 => double NAT / CGNAT
```

#### Safety rules and pitfalls
- A port forward must target an address that won't change, so require a static lease. Block
  forwards to the router itself, and warn on 22, 80, 443 and the admin port.
- Reject duplicate external port/protocol pairs and overlapping ranges.
- **CGNAT / double NAT**: inbound forwarding cannot work. Say so, and offer a VPN or tunnel.
- IPv6 has no NAT. "Port forwarding" becomes a firewall pinhole to a global address, which changes
  with the prefix or with temporary addresses. Pin it to a stable address or ULA mapping.
- **UPnP/NAT-PMP/PCP**:
  - Off by default.
  - LAN interfaces only, never answering on the WAN.
  - `secure_mode` on, PCP THIRD_PARTY off.
  - Restrict to ports ≥1024 and set lease expiry.
  - Show a live list of mappings with the requesting host, plus a "remove all" button.
- **DMZ host**: show a strong warning. Prefer specific forwards.
- Hairpin NAT needs both DNAT and SNAT. Offer split-horizon DNS as the default way to reach
  internal services by name.

---

## 11. Tunnels / VPN: WireGuard, OpenVPN, IPsec; split vs full tunnel; Tailscale

#### Plain language
A VPN is a private tunnel through the public internet. Everything sent inside is locked, so nobody
along the way can read it. A "full tunnel" sends all your traffic through the tunnel. A "split
tunnel" only sends traffic for certain places through it, like using the tunnel only to visit
grandma's house. WireGuard is a small, modern tunnel. OpenVPN and IPsec are older and bigger.
Tailscale builds a mesh out of WireGuard so every device can reach every other device.

#### Expert view
- **WireGuard** (Donenfeld, NDSS 2017; whitepaper at wireguard.com/papers/wireguard.pdf):
  - Handshake: Noise IK, with Curve25519, ChaCha20-Poly1305 and BLAKE2s.
  - **Cryptokey routing**: each peer is a public key with `AllowedIPs`. That list is the routing
    table for outbound packets and the source-address filter for inbound packets.
  - Transport is UDP only. The interface stays silent to unauthenticated packets, and endpoints can
    roam. `PersistentKeepalive` keeps NAT mappings open.
  - In mainline Linux since 5.6, so it is in Ubuntu's 6.8 kernel. Tools: `wg` and `wg-quick`
    (wireguard-tools 1.0.20210914). systemd-networkd also supports `Kind=wireguard`.
  - **wg-quick details** (from its source): MTU = route MTU − 80 (1420 on a 1500-byte link). For a
    full tunnel (`0.0.0.0/0` or `::/0`) it creates routing table 51820, sets an fwmark on its own
    UDP packets, and adds `ip rule … table main suppress_prefixlength 0`. The tunnel's encrypted
    packets thus still use the real default route.
- **OpenVPN**:
  - TLS control channel with a user-space data channel over tun/tap, on UDP or TCP (1194 is
    customary).
  - It can push routes and DNS to clients.
  - It is bigger and slower than WireGuard, but runs over TCP/443 where UDP is blocked.
  - OpenVPN 2.6 can offload data to a kernel module (DCO); Ubuntu packaging not checked (unverified).
- **IPsec**:
  - Architecture RFC 4301, ESP RFC 4303, IKEv2 RFC 7296.
  - IKE uses UDP 500, NAT-T uses UDP 4500 (RFC 3948).
  - Algorithm guidance: RFC 8221 for ESP, RFC 8247 for IKEv2.
  - On Linux it is the kernel XFRM framework plus strongSwan (`swanctl`), either policy-based or
    route-based (XFRM interfaces).
- **Full vs split tunnel**:
  - Full tunnel: AllowedIPs/routes `0.0.0.0/0, ::/0`, plus DNS through the tunnel, plus a
    "kill switch". The wg-quick man page shows an fwmark-based REJECT rule for this.
  - Split tunnel: only the listed prefixes. Remote subnets must not overlap the local LAN.
- **TunnelVision (CVE-2024-3661)**: DHCP option 121 routes more specific than the VPN's routes pull
  traffic outside the tunnel. Policy routing with fwmark (the wg-quick approach), or ignoring
  option 121, defends against it.
- **Tailscale**:
  - A coordination server distributes WireGuard public keys and ACLs. Peers connect directly
    using NAT traversal (STUN-style probing), and fall back to DERP relays over HTTPS.
  - It offers subnet routers and exit nodes.
  - Node addresses come from `100.64.0.0/10` per Tailscale's docs (unverified here). That range
    collides with ISP CGNAT ranges, so overlap checks matter.
  - Self-hosting the control plane is possible with Headscale (unverified).

#### Sources
- J. A. Donenfeld, "WireGuard: Next Generation Kernel Network Tunnel", NDSS 2017, DOI 10.14722/ndss.2017.23160 — https://www.wireguard.com/papers/wireguard.pdf (HTTP 200, PDF, checked 2026-11-30)
- WireGuard quick start — https://www.wireguard.com/quickstart/
- wg(8) (noble; `show … dump` fields) — https://manpages.ubuntu.com/manpages/noble/man8/wg.8.html ; wg-quick(8) — https://manpages.ubuntu.com/manpages/noble/man8/wg-quick.8.html
- wg-quick Linux script (MTU −80, table 51820, suppress_prefixlength) — https://git.zx2c4.com/wireguard-tools/plain/src/wg-quick/linux.bash
- OpenVPN 2.6 reference manual — https://openvpn.net/community-resources/reference-manual-for-openvpn-2-6/
- RFC 4301 — Security Architecture for the Internet Protocol (Proposed Standard, Dec 2005) — https://www.rfc-editor.org/rfc/rfc4301.html
- RFC 4303 — IP Encapsulating Security Payload (ESP) (Proposed Standard, Dec 2005) — https://www.rfc-editor.org/rfc/rfc4303.html
- RFC 7296 — Internet Key Exchange Protocol Version 2 (IKEv2) (Internet Standard, Oct 2014) — https://www.rfc-editor.org/rfc/rfc7296.html
- RFC 3948 — UDP Encapsulation of IPsec ESP Packets (Proposed Standard, Jan 2005) — https://www.rfc-editor.org/rfc/rfc3948.html
- RFC 8221 — Cryptographic Algorithm Implementation Requirements and Usage Guidance for ESP and AH (Proposed Standard, Oct 2017) — https://www.rfc-editor.org/rfc/rfc8221.html
- RFC 8247 — Algorithm Implementation Requirements and Usage Guidance for IKEv2 (Proposed Standard, Sep 2017) — https://www.rfc-editor.org/rfc/rfc8247.html
- strongSwan documentation — https://docs.strongswan.org/docs/latest/index.html
- CVE-2024-3661 (TunnelVision) — https://nvd.nist.gov/vuln/detail/CVE-2024-3661
- Tailscale, "How Tailscale works" — https://tailscale.com/blog/how-tailscale-works ; "How NAT traversal works" — https://tailscale.com/blog/how-nat-traversal-works
- RFC 8656 — TURN: Relay Extensions to STUN (Proposed Standard, Feb 2020) — https://www.rfc-editor.org/rfc/rfc8656.html (background for relaying)

#### Linux mechanism and read commands
```sh
wg show all dump        # TSV. Interface line: private-key public-key listen-port fwmark.
                        # Peer lines: public-key preshared-key endpoint allowed-ips
                        # latest-handshake transfer-rx transfer-tx persistent-keepalive
ip -j -d link show type wireguard
ip -j rule show ; ip -j route show table 51820
networkctl --json=short status wg0      # when managed by networkd
```

#### Safety rules and pitfalls
- **`wg show … dump` prints private keys.** Strip them before anything reaches the UI, logs or MCP.
  Key files are mode 0600 and never appear in backups in clear.
- AllowedIPs must not overlap between peers of one interface. Adding a prefix to one peer silently
  takes it from another.
- Remote subnets must not overlap the LAN or other tunnels (section 1).
- A full tunnel on the router itself can cut remote admin and DNS. Use rollback, and keep the
  endpoint route outside the tunnel.
- Clamp MSS or lower the MTU (WireGuard overhead: 60 bytes over IPv4, 80 over IPv6). Otherwise large
  packets blackhole.
- Leak checks to show in the UI for full tunnel:
  - IPv6 not routed through the tunnel;
  - DNS going to the ISP;
  - option-121 routes (TunnelVision).
- VPN peers get their own firewall zone. Do not give them LAN-equivalent trust by default.
- Mind third-party trust: with Tailscale, the coordination server controls which keys your devices
  accept.

---

## 12. Traffic shaping / QoS: bufferbloat, CoDel, fq_codel, CAKE, SQM, IFB, DSCP

#### Plain language
When your internet line is full, the modem keeps a long waiting line of packets (a buffer). A big
download fills that line, and your video call has to wait behind it. That lag is called
"bufferbloat". Smart queue management makes the router the bottleneck instead, by sending a little
slower than the line can carry. It also gives each conversation a fair, small turn, so calls and
games stay snappy while downloads still finish.

#### Expert view
- **Background**: bufferbloat.net documents the problem and the fixes. RFC 7567 (BCP) recommends
  deploying AQM.
- **CoDel** (RFC 8289, Experimental) drops or marks based on packet sojourn time. TARGET is 5 ms and
  INTERVAL 100 ms for normal Internet traffic. (Nichols & Jacobson, "Controlling Queue Delay", ACM
  Queue 2012, DOI 10.1145/2208917.2209336.)
- **FQ-CoDel** (RFC 8290, Experimental) hashes flows into queues (1024 by default) served by
  deficit round robin with a quantum of 1514 bytes, with CoDel on each queue. Through systemd's
  `50-default.conf` it is the default qdisc on Ubuntu (`net.core.default_qdisc = fq_codel`).
- **CAKE** (Høiland-Jørgensen, Täht, Morton, "Piece of CAKE: A Comprehensive Queue Management
  Solution for Home Gateways", IEEE LANMAN 2018, DOI 10.1109/LANMAN.2018.8475045; arXiv 1804.07617):
  - A deficit-mode shaper with no initial burst.
  - COBALT AQM (CoDel + BLUE).
  - Flow and host isolation (`triple-isolate` by default; `dual-srchost` / `dual-dsthost` for
    egress/ingress per-host fairness), made NAT-aware with the `nat` keyword.
  - Diffserv tins (`diffserv3` by default; `diffserv4` = Bulk / Best Effort / Video / Voice; `besteffort`).
  - Link-overhead compensation (`overhead N`, `mpu`, `atm`, `ptm`), an `ingress` mode, `ack-filter`,
    `wash` to clear DSCP, and `autorate-ingress` for variable links such as cellular.
- **SQM**: put shaper + AQM + FQ at the router so that the router, not the modem, owns the queue.
  The reference scripts are sqm-scripts (Høiland-Jørgensen).
- **Ingress shaping**: Linux can only queue on egress. Redirect WAN ingress to an IFB device with
  the `mirred` action and shape there:
  `tc qdisc add dev wan0 handle ffff: ingress` (or `clsact`), then
  `tc filter add dev wan0 parent ffff: matchall action mirred egress redirect dev ifb0`, then
  `tc qdisc add dev ifb0 root cake bandwidth 90Mbit ingress nat dual-dsthost`.
- **DSCP**:
  - DS field: RFC 2474. Architecture: RFC 2475. Service classes: RFC 4594.
  - Lower-Effort PHB (DSCP 1): RFC 8622. NQB PHB (DSCP 45): RFC 9956, May 2026.
  - Wi-Fi user-priority mapping: RFC 8325.
  - ECN: RFC 3168. L4S: RFC 9330/9331/9332.
  - Marks arriving from the internet are untrusted, and ISPs often bleach them.

#### Sources
- Bufferbloat project (CoDel, CAKE, SQM pages) — https://www.bufferbloat.net/projects/codel/wiki/ ; https://www.bufferbloat.net/projects/codel/wiki/Cake/ ; https://www.bufferbloat.net/projects/cerowrt/wiki/Smart_Queue_Management/
- RFC 7567 — IETF Recommendations Regarding Active Queue Management (BCP, Jul 2015) — https://www.rfc-editor.org/rfc/rfc7567.html
- RFC 8289 — Controlled Delay Active Queue Management (Experimental, Jan 2018) — https://www.rfc-editor.org/rfc/rfc8289.html
- RFC 8290 — The Flow Queue CoDel Packet Scheduler and Active Queue Management Algorithm (Experimental, Jan 2018) — https://www.rfc-editor.org/rfc/rfc8290.html
- Høiland-Jørgensen, Täht, Morton, "Piece of CAKE…", IEEE LANMAN 2018, DOI 10.1109/LANMAN.2018.8475045 — https://arxiv.org/abs/1804.07617
- Nichols & Jacobson, "Controlling Queue Delay", ACM Queue 10(5), 2012, DOI 10.1145/2208917.2209336
- tc-cake(8) — https://man7.org/linux/man-pages/man8/tc-cake.8.html ; tc-fq_codel(8) — https://man7.org/linux/man-pages/man8/tc-fq_codel.8.html ; tc-mirred(8) (IFB example) — https://man7.org/linux/man-pages/man8/tc-mirred.8.html
- sqm-scripts — https://github.com/tohojo/sqm-scripts
- RFC 2474 — Definition of the Differentiated Services Field (DS Field) in the IPv4 and IPv6 Headers (Proposed Standard, Dec 1998) — https://www.rfc-editor.org/rfc/rfc2474.html
- RFC 2475 — An Architecture for Differentiated Services (Informational, Dec 1998) — https://www.rfc-editor.org/rfc/rfc2475.html
- RFC 4594 — Configuration Guidelines for DiffServ Service Classes (Informational, Aug 2006) — https://www.rfc-editor.org/rfc/rfc4594.html
- RFC 8622 — A Lower-Effort Per-Hop Behavior (LE PHB) for Differentiated Services (Proposed Standard, Jun 2019) — https://www.rfc-editor.org/rfc/rfc8622.html
- RFC 9956 — A Non-Queue-Building Per-Hop Behavior (NQB PHB) for Differentiated Services (Proposed Standard, May 2026) — https://www.rfc-editor.org/rfc/rfc9956.html
- RFC 8325 — Mapping Diffserv to IEEE 802.11 (Proposed Standard, Feb 2018) — https://www.rfc-editor.org/rfc/rfc8325.html
- RFC 3168 — The Addition of Explicit Congestion Notification (ECN) to IP (Proposed Standard, Sep 2001) — https://www.rfc-editor.org/rfc/rfc3168.html
- RFC 9330 — L4S Internet Service: Architecture (Informational, Jan 2023) — https://www.rfc-editor.org/rfc/rfc9330.html

#### Linux mechanism and read commands
```sh
tc -j -s qdisc show                      # every qdisc with drops/marks/backlog (JSON)
tc -s qdisc show dev ifb0                # CAKE per-tin table (richer in text form)
ip -j link show type ifb
sysctl net.core.default_qdisc
```

#### Safety rules and pitfalls
- The shaper rate must be **below** the real bottleneck, or it does nothing. Set it too low and the
  user loses bandwidth. Ask for (or measure) line rates and show the trade-off. The exact
  recommended margin was not checked (unverified).
- Set overhead correctly for PPPoE, DSL (ATM/PTM) or DOCSIS. A wrong overhead under-shapes small
  packets.
- Shaping costs CPU. On small hardware, show achievable throughput with SQM on.
- A PPPoE reconnect recreates `ppp0`, and the qdisc/IFB setup is lost. Re-apply it on interface
  events.
- Don't trust inbound DSCP (`wash` on ingress). Don't let LAN devices self-prioritise without a
  policy.
- Shape the WAN only, never the LAN bridge.

---

## 13. Load balancing and failover across uplinks (mwan3 model)

#### Plain language
With two internet connections, the router can keep one as a spare (failover), or share traffic
across both (load balancing). It keeps checking each connection by pinging well-known servers. If
one stops answering several times in a row, it is marked "down" and traffic moves to the other.
Each conversation stays on one connection, because websites get confused if one conversation
suddenly arrives from a different address.

#### Expert view
- **mwan3 objects** (from `net/mwan3` in openwrt/packages):
  - *interfaces*: tracked uplinks.
  - *members*: an interface with a `metric` and a `weight`.
  - *policies*: a list of members. The lowest metric is used; equal metrics share traffic by weight.
    `last_resort` defaults to `unreachable`.
  - *rules*: match criteria → policy, first match wins. `sticky 1` with `timeout` (default 600 s)
    pins a source to an interface.
- **mwan3 mechanics**:
  - Per-connection marks inside `mmx_mask` (`0x3F00`), saved and restored through CONNMARK.
  - Per-interface routing tables and `ip rule`s.
  - New connections pick a member at weighted random, so balancing is **per flow**.
  - `flush_conntrack` can be set per interface event.
- **Health tracking** (mwan3track defaults read from source):
  - `track_method ping` (also arping, httping, nping-*).
  - `reliability 1`, `count 1`, `timeout 4` s, `interval 10` s.
  - `failure_interval` and `recovery_interval` default to `interval`.
  - `down 5`, `up 5`, `initial_state online`, `size 56`, `max_ttl 60`.
  - Optional quality check: `failure_latency 1000` ms, `recovery_latency 500` ms, `failure_loss 40` %,
    `recovery_loss 10` %.
  - The shipped sample config tracks 1.0.0.1, 1.1.1.1, 208.67.222.222 and 208.67.220.220 with
    `reliability 2`.
- **Why per-packet balancing breaks TCP**:
  - Each uplink has its own public address after NAT. A server would see one connection's packets
    arrive from two addresses and reset it.
  - Without NAT, different path delays still reorder packets, and TCP reads reordering as loss
    (RFC 2991 discusses this).
  - Even per-flow balancing breaks applications that tie a *session* to one IP (banking, some
    logins). That is what sticky rules are for.
- **Kernel-only alternative**: ECMP with weighted nexthops and
  `net.ipv4.fib_multipath_hash_policy=1` (L4 hash). It is per-flow, and resilient nexthop groups
  reduce reshuffling, but it has **no** health checks. A tracker has to remove dead nexthops.

#### Sources
- mwan3 default config and tracker (defaults above) — https://github.com/openwrt/packages/tree/master/net/mwan3 (files `files/etc/config/mwan3`, `files/usr/sbin/mwan3track`, `files/lib/mwan3/mwan3.sh`)
- mwan3 documentation — https://openwrt.org/docs/guide-user/network/wan/multiwan/mwan3
- Kernel `fib_multipath_hash_policy` and `fib_multipath_use_neigh` — https://docs.kernel.org/networking/ip-sysctl.html
- ip-nexthop(8) (mpath/resilient groups) — https://man7.org/linux/man-pages/man8/ip-nexthop.8.html
- RFC 2991, RFC 2992 (section 8)

#### Linux mechanism and read commands
```sh
ip -j rule show ; ip -j route show table all ; ip -j nexthop show
nft -j list ruleset                          # mark-setting rules
conntrack -L -o extended --mark 0x100/0x3f00 # flows pinned to one uplink
sysctl net.ipv4.fib_multipath_hash_policy net.ipv4.conf.all.rp_filter
```

#### Safety rules and pitfalls
- Use at least two independent probe targets with a reliability threshold. Some targets rate-limit
  ICMP.
- **Probes must leave through the interface under test.** Bind them to the device, source address or
  mark. Otherwise you test the other link and never notice the failure.
- An ISP's DNS servers often answer only on that ISP's link. Route resolver traffic to match, or use
  resolvers reachable from both.
- On failover, flows NATed to the dead link hang until they time out. Flush the conntrack entries
  for that interface.
- Use loose `rp_filter` (2) with multi-WAN.
- IPv6 multi-WAN gives hosts two prefixes, and they may pick the wrong source address. Default to
  failover-only for IPv6 unless the design handles source selection.
- Never load-balance onto metered backup links (LTE) by default.
- Flapping links need hysteresis (section 14).

---

## 14. Service monitoring and health checks

#### Plain language
A health check is the router asking "are you OK?" again and again. It can ping a machine (are you
there?), knock on a port (is the door open?), fetch a web page (does the shop actually work?), or
look up a name (does the phone book answer?). One missed answer is no reason to panic. Only after
several misses in a row is something "down", and only after several good answers is it "up" again,
so the status doesn't flicker.

#### Expert view
- **Probe types**:
  - ICMP echo (RFC 792 and RFC 4443). Cheap, but often rate-limited or deprioritised.
  - TCP connect (SYN → SYN/ACK). Shows the listener is reachable, not that the application is healthy.
  - HTTP(S) GET checking the expected status class (RFC 9110), optionally a body keyword, and the TLS
    certificate's validity and expiry.
  - DNS query to a *specific* server for a known name: check RCODE (NOERROR vs NXDOMAIN vs SERVFAIL)
    and that an answer is present. Bypass the local cache.
- **State machine with hysteresis**: up after N consecutive successes ("rise"), down after M
  consecutive failures ("fall"). mwan3 uses `up 5` / `down 5` with `interval 10`, `timeout 4`.
  BFD (RFC 5880/5881) is the routing world's formal version: detect-multiplier × interval.
- **watchcat** (openwrt/packages `utils/watchcat`, defaults from its init script):
  - Modes: `periodic_reboot`, `ping_reboot` (default), `restart_iface`, `run_script`.
  - `period` 120 s (the sample config uses 6h), `pinghosts` 8.8.8.8, `pingperiod` 60 s,
    `forcedelay` 60 s (sample 30), `addressfamily any`.
  - An optional `reset_failure_timer` starts a fresh failure window after each recovery action.
- **Flapping**: count transitions within a window, then hold the state down (dampening) and back off
  exponentially. Report "flapping" as its own state.
- **History**: a ring buffer per check holding timestamp, outcome, latency and error class. "Probe
  could not run" (a local error) must be kept apart from "target failed". Derive availability % and
  p50/p95 latency.
- Add jitter to intervals so many checks don't fire in lock-step.

#### Sources
- RFC 792 — Internet Control Message Protocol (Internet Standard, Sep 1981) — https://www.rfc-editor.org/rfc/rfc792.html
- RFC 4443 — ICMPv6 (Internet Standard, Mar 2006) — https://www.rfc-editor.org/rfc/rfc4443.html
- RFC 9110 — HTTP Semantics (Internet Standard, Jun 2022) — https://www.rfc-editor.org/rfc/rfc9110.html
- RFC 5880 — Bidirectional Forwarding Detection (BFD) (Proposed Standard, Jun 2010) — https://www.rfc-editor.org/rfc/rfc5880.html
- RFC 5881 — BFD for IPv4 and IPv6 (Single Hop) (Proposed Standard, Jun 2010) — https://www.rfc-editor.org/rfc/rfc5881.html
- mwan3track source — https://github.com/openwrt/packages/blob/master/net/mwan3/files/usr/sbin/mwan3track
- watchcat source — https://github.com/openwrt/packages/tree/master/utils/watchcat

#### Linux mechanism and read commands
In Rust, do the probes natively: raw or DGRAM ICMP sockets, TCP connect with a timeout, an HTTP
client, a DNS client. Bind each probe with `SO_BINDTODEVICE` or a mark. Shell equivalents for
debugging:
```sh
ping -c 1 -W 4 -I wan0 1.1.1.1
curl -s -o /dev/null -w '%{http_code} %{time_total}\n' --interface wan0 --max-time 5 https://example.com/
dig +time=2 +tries=1 @1.1.1.1 example.com A
ip -j route get 1.1.1.1 oif wan0
```

#### Safety rules and pitfalls
- A probe from the router is not the same as a client's view, because of policy routing and DNS.
  Label checks with where they run from.
- A captive portal can make an HTTP check "succeed". Check the expected status *and* body.
- **Recovery actions need limits.** Cap reboots and interface restarts (max N per hour), back off
  exponentially, and never start a reboot loop when the *upstream* is down. watchcat's
  `ping_reboot` against a dead ISP is the classic trap.
- Thresholds too tight cause flapping. Too loose means slow failover. Ship mwan3-like defaults and
  explain them.
- Probe targets are third parties that learn your IP and timing. Make them configurable and modest
  in rate.

---

## 15. Hosting: local names, reverse proxy, forwarding vs tunnels, dynamic DNS, ACME

#### Plain language
If you run something at home, like a photo server, devices in the house can reach it by a friendly
name. To reach it from outside, you can open a door in the router (port forwarding), but strangers
can find that door too. Or you can dig a private tunnel to it (a VPN or tunnel service). Dynamic
DNS keeps a public name pointing at your home even when your internet provider changes your
address. Let's Encrypt gives free certificates so browsers show the padlock. Never put the router's
own settings page on the internet.

#### Expert view
- **Local names**:
  - DHCP hostname, a static `host-record=`, or `address=` in dnsmasq under `home.arpa` (RFC 8375).
  - mDNS / DNS-SD (RFC 6762/6763, Avahi) for `.local` service discovery.
- **Reverse proxy** (nginx, Caddy, HAProxy):
  - Terminates TLS and routes by SNI and `Host` (RFC 9110).
  - Passes client info via `Forwarded` (RFC 7239) or X-Forwarded-For. Backends must trust those
    headers only from the proxy.
  - Service identity in TLS: RFC 9525. TLS 1.3: RFC 9846 (July 2026, obsoletes RFC 8446).
- **Exposure options**:
  - *Port forward*: needs public IPv4 or an IPv6 pinhole, publishes your IP, and draws constant
    scanning.
  - *VPN*: only authenticated peers (section 11).
  - *Third-party reverse tunnel*: no inbound port, but you trust the relay with the TLS endpoint
    unless TLS is end-to-end.
- **Dynamic DNS**:
  - The standard is DNS UPDATE (RFC 2136), authenticated with TSIG (RFC 8945) or secured per RFC 3007.
  - Most consumer DDNS services use proprietary HTTP APIs. The common "dyndns2" style has no RFC.
  - Update only when the address changes, and respect provider rate limits.
  - For IPv6, publish the *host's* address (no NAT), not the router's.
- **ACME** (RFC 8555): account key, order, authorisation, challenge, finalize. Challenge types:
  - `http-01`: port 80 only, no wildcards.
  - `dns-01`: TXT record at `_acme-challenge`. Wildcards allowed, works for hosts not reachable from
    the internet, but needs a DNS API credential.
  - `tls-alpn-01` (RFC 8737): port 443, no wildcards.
  - TLS-SNI-01 was removed in 2019.
  - Let's Encrypt publishes rate limits.
  - CAA records (RFC 8659) restrict which CAs may issue.
  - Certificate Transparency logs (RFC 6962; v2.0 is RFC 9162) **publish every hostname** on a
    public certificate.
- **Admin UIs on the internet**: RFC 6092 REC-50 says management must not be offered on the exterior
  by default. Router admin UIs are frequent attack targets; combine this with DNS rebinding and
  CSRF (section 18).

#### Sources
- RFC 8375 (section 6); RFC 6762 — Multicast DNS — https://www.rfc-editor.org/rfc/rfc6762.html ; RFC 6763 — DNS-Based Service Discovery (Proposed Standard, Feb 2013) — https://www.rfc-editor.org/rfc/rfc6763.html
- RFC 7239 — Forwarded HTTP Extension (Proposed Standard, Jun 2014) — https://www.rfc-editor.org/rfc/rfc7239.html
- RFC 9110 — HTTP Semantics — https://www.rfc-editor.org/rfc/rfc9110.html
- RFC 9525 — Service Identity in TLS (Proposed Standard, Nov 2023) — https://www.rfc-editor.org/rfc/rfc9525.html
- RFC 9846 — The Transport Layer Security (TLS) Protocol Version 1.3 (Proposed Standard, Jul 2026; obsoletes RFC 8446) — https://www.rfc-editor.org/rfc/rfc9846.html
- RFC 2136 — Dynamic Updates in the Domain Name System (DNS UPDATE) (Proposed Standard, Apr 1997) — https://www.rfc-editor.org/rfc/rfc2136.html
- RFC 3007 — Secure Domain Name System (DNS) Dynamic Update (Proposed Standard, Nov 2000) — https://www.rfc-editor.org/rfc/rfc3007.html
- RFC 8945 — Secret Key Transaction Authentication for DNS (TSIG) (Internet Standard, Nov 2020) — https://www.rfc-editor.org/rfc/rfc8945.html
- RFC 8555 — Automatic Certificate Management Environment (ACME) (Proposed Standard, Mar 2019) — https://www.rfc-editor.org/rfc/rfc8555.html
- RFC 8737 — ACME TLS ALPN Challenge Extension (Proposed Standard, Feb 2020) — https://www.rfc-editor.org/rfc/rfc8737.html
- RFC 8659 — DNS Certification Authority Authorization (CAA) Resource Record (Proposed Standard, Nov 2019) — https://www.rfc-editor.org/rfc/rfc8659.html
- RFC 9162 — Certificate Transparency Version 2.0 (Experimental, Dec 2021) — https://www.rfc-editor.org/rfc/rfc9162.html
- Let's Encrypt challenge types — https://letsencrypt.org/docs/challenge-types/ ; rate limits — https://letsencrypt.org/docs/rate-limits/

#### Linux mechanism and read commands
```sh
ss -tulpnH                      # what listens where (0.0.0.0 / [::] means every interface) — text only
nft -j list ruleset             # forwards and pinholes actually in force
openssl s_client -connect host.example:443 -servername host.example </dev/null
dig +short myhome.example.net A ; dig +short myhome.example.net AAAA
```

#### Safety rules and pitfalls
- Services on the router must bind to LAN/VPN addresses, not `0.0.0.0`. The firewall is a second
  layer, not the only one.
- Refuse forwarding the router's own admin or MCP ports to the WAN. If the user insists, require
  VPN-only exposure instead.
- Prefer `dns-01` (works for internal names, no inbound port). `http-01` means opening port 80 to
  the internet.
- Scope DNS API tokens to the one zone and record type where the provider allows it, and store them
  as secrets.
- Public certificates publish hostnames to CT logs. Don't put secret internal names on them. Use a
  wildcard via `dns-01`.
- Detect CGNAT before offering port forwarding (section 10). Offer split-horizon DNS for
  inside-the-house access.

---

## 16. Connected devices: neighbour tables, leases, Wi-Fi stats, MAC randomisation

#### Plain language
The router keeps a "who's here" list. It remembers which hardware address (MAC) goes with which
internet address, who got an address from DHCP, and which Wi-Fi devices are connected and how
strong their signal is. Many phones now invent a private hardware address for each network, to
protect privacy. So the router may see your phone as a "new" device, and rules tied to its old
address stop working.

#### Expert view
- **ARP and NDP**:
  - ARP (RFC 826) maps IPv4 to MAC addresses. Address conflict detection is RFC 5227.
  - IPv6 uses Neighbor Discovery (RFC 4861: NS/NA). Cache states are INCOMPLETE, REACHABLE, STALE,
    DELAY and PROBE; Linux adds FAILED, NOARP and PERMANENT.
  - STALE does not mean the device is gone.
  - With SLAAC and temporary addresses one MAC has several IPv6 addresses. Join them through the
    neighbour table.
- **DHCP leases** give the hostname (option 12 / FQDN 81), client-id (61) and vendor class (60).
- **Wi-Fi station data** from nl80211 (shown by `iw … station dump`):
  - signal and signal avg (dBm), tx/rx bitrate (MCS, width, NSS);
  - inactive time, connected time, rx/tx bytes, tx retries and failures, authorised flag.
  - hostapd's `all_sta` gives per-station blocks too.
- **MAC randomisation**:
  - A randomised address has the locally-administered bit set, so the second hex digit is 2, 6, A or E.
  - IETF: RFC 9724 (state of affairs, Mar 2025) and RFC 9797 (network impacts and use cases,
    Jun 2025). IEEE 802.11bh-2024 lets services keep working across MAC changes (IEEE lists
    publication 2025-06-03).
  - **Apple**: private Wi-Fi addresses since iOS 14. iOS 18 / macOS 15 offer Off, Fixed (default
    on WPA2+ networks) and Rotating (changes every 2 weeks; default on weak or open networks).
  - **Android 10+**: persistent per-network randomisation by default, kept until factory reset.
    Android 12+ may use non-persistent randomisation in some cases, re-randomising when the MAC is
    over 24 h old, or when the lease has expired and the device has been gone over 4 h.
  - **What breaks**: MAC allow/deny lists, static leases, per-device parental controls and schedules,
    usage history, "new device" alerts, Wake-on-LAN, and DHCP pool usage.

#### Sources
- RFC 826 — An Ethernet Address Resolution Protocol (Internet Standard, Nov 1982) — https://www.rfc-editor.org/rfc/rfc826.html
- RFC 4861 — Neighbor Discovery for IPv6 — https://www.rfc-editor.org/rfc/rfc4861.html
- RFC 9724 — State of Affairs for Randomized and Changing Media Access Control (MAC) Addresses (Informational, Mar 2025) — https://www.rfc-editor.org/rfc/rfc9724.html
- RFC 9797 — Randomized and Changing Media Access Control (MAC) Addresses: Context, Network Impacts, and Use Cases (Informational, Jun 2025) — https://www.rfc-editor.org/rfc/rfc9797.html
- IEEE 802.11bh-2024 — https://standards.ieee.org/ieee/802.11bh/10525/
- Apple, "Use private Wi-Fi addresses on Apple devices" — https://support.apple.com/en-us/102509
- Android, "MAC randomization behavior" — https://source.android.com/docs/core/connect/wifi-mac-randomization-behavior
- ip-neighbour(8) — https://man7.org/linux/man-pages/man8/ip-neighbour.8.html
- iw station.c (field names) — https://git.kernel.org/pub/scm/linux/kernel/git/jberg/iw.git/tree/station.c

#### Linux mechanism and read commands
```sh
ip -j neigh show ; ip -6 -j neigh show      # dst, dev, lladdr, state[]
cat /var/lib/misc/dnsmasq.leases
iw dev wlan0 station dump                   # or nl80211 NL80211_CMD_GET_STATION directly
hostapd_cli -i wlan0 all_sta
bridge -j fdb show br br0                   # which bridge port a MAC sits behind
```

#### Safety rules and pitfalls
- Identify devices by a *combination* of MAC, DHCP client-id and hostname, and say "probably the
  same device". Never claim certainty. Flag locally-administered MACs in the UI.
- When a rule is keyed on a MAC, warn that private addresses can defeat it. Suggest asking the user
  to set "Fixed" or turn private addressing off for this network.
- **Hostnames and vendor strings are attacker-controlled.** Escape them in HTML, logs, DNS and MCP
  output. XSS through DHCP hostnames is a classic router bug.
- The device list shows who is home. Restrict access, and treat it as personal data in MCP tool
  output.
- Don't scan the LAN aggressively (ARP/ND sweeps) to populate the list. Use passive tables.

---

## 17. Bandwidth accounting per device

#### Plain language
To know which device used how much internet, the router counts bytes. It can count every connection
and add them up per device, keep a simple counter per device in the firewall, or just count per
network port. These numbers are good estimates of what went through the router. They don't see
traffic that stays between two devices inside the house.

#### Expert view
- **Per-interface counters**: `/proc/net/dev`, or `ip -j -s link` (64-bit rx/tx bytes, packets,
  errors, drops).
- **Per-flow conntrack accounting**: `net.netfilter.nf_conntrack_acct` (default **0**) adds 64-bit
  byte and packet counters per direction to every flow. `nf_conntrack_timestamp` adds start/stop
  times.
- **nlbwmon model** (jow-/nlbwmon and openwrt/packages `net/nlbwmon`):
  - It reads conntrack over netlink. It polls established flows with zero-on-read counters
    (`refresh_interval 30s`) and catches destroy events for finished flows.
  - It aggregates by MAC, IP, family and protocol/port, for `local_network` subnets only (default
    192.168/16, 172.16/12, 10/8 and the `lan` interface).
  - Accounting periods are monthly (`database_interval '1'`), with 10 generations kept,
    `database_limit 10000` entries, `commit_interval 24h` to flash and `netlink_buffer_size 524288`.
- **nftables counters**: named counters, per-rule counters, and per-element counters in sets/maps
  (a dynamic set keyed by `ip saddr` with counters gives per-host totals).
- **Export**: IPFIX (RFC 7011) if flows have to go to an external collector.
- **Correctness notes**:
  - Count on the LAN side of NAT, or use the conntrack *original* tuple.
  - IPv6 temporary addresses must be joined to a MAC through the neighbour table.
  - LAN-to-LAN bridged traffic is not routed and is not seen by IP-level counters.
  - Whether flow offload (nft flowtables) bypasses accounting was not checked (unverified).
  - Counters reset at reboot. Persisting them wears flash; batch the writes.

#### Sources
- nlbwmon README — https://github.com/jow-/nlbwmon ; OpenWrt packaging and default config — https://github.com/openwrt/packages/tree/master/net/nlbwmon
- Kernel conntrack sysctls (`nf_conntrack_acct`, `nf_conntrack_timestamp`) — https://docs.kernel.org/networking/nf_conntrack-sysctl.html
- nftables wiki: Counters — https://wiki.nftables.org/wiki-nftables/index.php/Counters ; Sets — https://wiki.nftables.org/wiki-nftables/index.php/Sets
- RFC 7011 — Specification of the IP Flow Information Export (IPFIX) Protocol for the Exchange of Flow Information (Internet Standard, Sep 2013) — https://www.rfc-editor.org/rfc/rfc7011.html

#### Linux mechanism and read commands
```sh
ip -j -s link show                    # per-interface stats64
cat /proc/net/dev
sysctl net.netfilter.nf_conntrack_acct   # must be 1 for per-flow bytes
conntrack -L -o extended              # shows bytes=/packets= per direction once acct=1
nft -j list counters ; nft -j list set inet wick lan_hosts
nstat -j                              # kernel SNMP counters
```

#### Safety rules and pitfalls
- Per-device usage history is personal data. Set retention, restrict who can see it, and require
  explicit consent before an MCP tool returns it.
- MAC randomisation splits one device's history across identities. Say so.
- State the period boundary (e.g. "resets on the 1st") wherever a cap or alert is computed.
- Polling conntrack has a CPU cost on busy routers. Keep the nlbwmon-like intervals.

---

## 18. Router administration safety: apply-with-rollback, backup/restore, least privilege, binding, CSRF

#### Plain language
Changing router settings can saw off the branch you are sitting on. A firewall rule might block your
own laptop, for example. So a careful router applies the change, starts a countdown, and waits for
your browser to say "I can still reach you". If that never comes, it puts the old settings back by
itself. Also: keep backups, give each person only the access they need, let the settings page be
reached only from home or your VPN, and make sure other websites can't trick your browser into
pressing buttons on the router's page.

#### Expert view
- **How LuCI and rpcd do apply-with-rollback** (read from source, master, 2026-11-30):
  - **rpcd** exposes a ubus object `uci` with methods `apply {rollback: bool, timeout: int}`,
    `confirm` and `rollback`. When `apply` is called with rollback, it:
    1. snapshots the current files into `/var/run/rpcd/snapshot-files/` and pending deltas into
       `snapshot-delta/`;
    2. applies and reloads the affected configs;
    3. arms a timer of `timeout` seconds. If the caller gives none, the default `RPC_APPLY_TIMEOUT`
       is **60**.

    If the timer fires, it copies the snapshots back to `/etc/config/` and reloads those configs.
    `confirm` from the same session cancels the timer. Only one rollback can be pending.
  - **LuCI's apply path** (`admin/uci/apply_rollback`):
    - Calls `uci apply` with `rollback: true` and a timeout of `max(config.apply.rollback ?? 90, 90)`.
      So LuCI's rollback window is **90 s by default and never shorter**.
    - Generates a random 16-byte token and stores it, with the session id and absolute deadline, in
      the anonymous ubus session. The confirm can then arrive over a *new* connection (for example
      to a new IP).
    - The browser polls the device (apply_holdoff 4 s, per-request apply_timeout 5 s, apply_display
      1.5 s) and posts `admin/uci/confirm` with the token. LuCI then calls `uci confirm`.
    - If the change touches the admin's current connection, the UI warns that they must reconnect
      to the new address within the rollback window. Without a confirm, the config is rolled back,
      and the UI offers an "unchecked apply" as an explicit override.
- **Design for wick-router**, following the same pattern:
  1. Generate the full candidate config.
  2. Validate it: `nft -c -f`, `dnsmasq --test`, and schema checks for overlap, pool and DFS rules.
  3. Snapshot the last-known-good state.
  4. Apply.
  5. Arm a rollback timer that does not depend on the web process (for example a transient systemd
     timer, `systemd-run --on-active=90 …`).
  6. Require a confirm that *proves reachability over the new path*.
  7. Revert automatically otherwise.
  8. If the device reboots while a change is unconfirmed, boot the last-known-good config.
- **Backup and restore**: export a versioned schema. Secrets (Wi-Fi PSK, WireGuard private keys,
  PPPoE and DDNS credentials) are excluded or encrypted with a user passphrase. A restore goes
  through the same validate-and-rollback path.
- **Least privilege**:
  - Split daemons so only the network applier holds `CAP_NET_ADMIN`, and harden them with systemd
    sandboxing.
  - Separate read-only and admin roles.
  - Give MCP tools scopes (section 19).
  - Keep an append-only audit log of who changed what, with a diff, that tools cannot turn off.
- **Binding**:
  - Admin UI and MCP listen only on LAN/VPN addresses or a UNIX socket (RFC 6092 REC-50).
  - The WAN input policy rejects them anyway.
  - The guest network cannot reach them.
- **Browser attacks**:
  - CSRF defences (OWASP cheat sheet): a synchronizer token, `SameSite` cookies (RFC 6265; the
    successor draft-ietf-httpbis-rfc6265bis is not yet an RFC), Origin/Referer checks, and no
    state change on GET.
  - DNS rebinding: reject requests whose `Host` is not an expected router name or IP.
  - Session cookies `HttpOnly`, and `Secure` when served over TLS. Rate-limit logins.
  - No universal default password: generate one at first boot, or require setup.

#### Sources
- rpcd `uci.c` (apply/confirm/rollback, snapshot dirs) — https://github.com/openwrt/rpcd/blob/master/uci.c ; default timeout `RPC_APPLY_TIMEOUT 60` — https://github.com/openwrt/rpcd/blob/master/include/rpcd/uci.h
- LuCI controller (`uci_apply`, token, confirm) — https://github.com/openwrt/luci/blob/master/modules/luci-base/ucode/controller/admin/uci.uc
- LuCI apply timing defaults (`apply_rollback` ≥ 90, holdoff 4, timeout 5, display 1.5) — https://github.com/openwrt/luci/blob/master/modules/luci-base/ucode/template/header.ut
- LuCI client-side apply/confirm/rollback UI — https://github.com/openwrt/luci/blob/master/modules/luci-base/htdocs/luci-static/resources/ui.js
- RFC 6092 REC-50 — https://www.rfc-editor.org/rfc/rfc6092.html
- OWASP CSRF Prevention Cheat Sheet — https://cheatsheetseries.owasp.org/cheatsheets/Cross-Site_Request_Forgery_Prevention_Cheat_Sheet.html
- RFC 6265 — HTTP State Management Mechanism (Proposed Standard, Apr 2011) — https://www.rfc-editor.org/rfc/rfc6265.html ; draft-ietf-httpbis-rfc6265bis — https://datatracker.ietf.org/doc/draft-ietf-httpbis-rfc6265bis/
- nftables atomic replacement — https://wiki.nftables.org/wiki-nftables/index.php/Atomic_rule_replacement
- ETSI EN 303 645 (consumer IoT baseline, includes no universal default passwords) (unverified; not fetched)

#### Linux mechanism and read commands
```sh
nft -c -f /run/wick/candidate.nft && dnsmasq --test -C /run/wick/dnsmasq.conf
systemd-run --on-active=90 --unit=wick-rollback /usr/lib/wick/rollback   # timer outside the UI process
systemctl list-timers --all              # pending rollback visible (text; JSON output for this verb unverified)
ss -tlpnH                                 # admin/MCP bound only to LAN/VPN addresses?
journalctl -o json -u wick-*              # structured audit trail
```

#### Safety rules and pitfalls
- **Rollback is the default** for anything that can cut the admin path: firewall, addresses or
  subnets, bridge or VLAN membership, WAN type, Wi-Fi security or channel when the admin is on
  Wi-Fi, routes and VPN. The window is at least 90 s (LuCI's floor). The confirm must arrive over
  the new path. The timer must survive the UI process.
- Show the countdown, and tell the user *where* to reconnect (a new IP, SSID or password).
- Validate before applying. A failed validation never touches the running system.
- Keep only one pending change at a time, as rpcd does.
- Backups never contain clear-text secrets. Restore uses validate + rollback.
- Admin UI and MCP: LAN/VPN only, Host/Origin checks, CSRF tokens, authentication, and
  rate-limiting.

---

## 19. Model Context Protocol (MCP) endpoint

#### Plain language
MCP is a common language that AI assistants use to talk to tools. The router can offer tools such
as "list connected devices" or "show the firewall", and an assistant can call them. Because those
tools can change how your network works, a person must be able to see what the assistant wants to
do and say no. And the door to these tools must be reachable only from inside your home or your VPN.

#### Expert view
- **Current revision: 2026-07-28** (fetched 2026-11-30 from
  `https://modelcontextprotocol.io/specification/latest`). The previous revision was 2025-11-25.
- **Base protocol**: JSON-RPC 2.0 messages, UTF-8.
  - Requests need a string or integer id. MCP forbids a null id.
  - Results must carry `resultType`: `"complete"`, or `"input_required"` for multi round-trip
    requests (MRTR). Clients treat a missing `resultType` from older servers as complete.
  - Standard JSON-RPC errors are −32700 and −32600..−32603.
  - MCP-defined errors: −32020 HeaderMismatch, −32021 MissingRequiredClientCapability,
    −32022 UnsupportedProtocolVersion.
- **What changed in 2026-07-28**:
  - **The protocol is stateless.** The `initialize` / `notifications/initialized` handshake is gone,
    and so are protocol sessions (`Mcp-Session-Id`).
  - Every request carries `_meta` with `io.modelcontextprotocol/protocolVersion` (required) and
    `io.modelcontextprotocol/clientCapabilities` (required), and SHOULD carry `clientInfo`.
    Servers SHOULD return `serverInfo` in each result's `_meta`.
  - Servers **MUST** implement `server/discover`, which returns supported versions, capabilities
    and identity.
  - Version mismatch returns `UnsupportedProtocolVersionError` with a `supported` list, and the
    client retries.
  - `ping` and `logging/setLevel` were removed. Roots, Sampling and Logging are deprecated, and
    Dynamic Client Registration (RFC 7591) is deprecated in favour of Client ID Metadata Documents.
  - Change notifications come from a `subscriptions/listen` stream.
- **Tools**:
  - **`tools/list`**: cursor pagination, a deterministic order, `ttlMs`/`cacheScope` cache hints,
    and `listChanged`. The result may vary with the caller's authorisation but not per connection.
  - Each tool has `name`, `title`, `description`, `inputSchema` (JSON Schema 2020-12 by default),
    optional `outputSchema` and `annotations`. Tool annotations are **untrusted** unless the server
    is trusted. The exact annotation field names were not re-checked in this revision's schema
    (unverified).
  - **`tools/call`** takes `{name, arguments}` and returns `content[]`, optional `structuredContent`,
    and `isError`.
  - Two kinds of error: an unknown tool or malformed request is a JSON-RPC error (−32602).
    Execution or validation failures come back as `isError: true` so the model can correct itself.
- **Streamable HTTP transport**:
  - One MCP endpoint, accepting POST only. A modern-only server answers GET/DELETE with 405.
  - The client sends `Accept: application/json, text/event-stream`.
  - Required headers: `MCP-Protocol-Version` (must match the body), `Mcp-Method`, and `Mcp-Name`
    for `tools/call`, `resources/read` and `prompts/get`. A mismatch gets 400 with −32020.
  - The response is a single JSON object or a request-scoped SSE stream. Closing the stream cancels
    the request.
  - The other standard transport is stdio.
- **Backward compatibility**: a server MAY also accept legacy (2025-11-25 and earlier) clients by
  answering `initialize` ("dual-era"). A modern-only server should list its supported versions in
  any error it returns to `initialize`.
- **Security requirements in the spec**:
  - *Transport*: servers MUST validate `Origin` on every request and answer 403 to an invalid one,
    against DNS rebinding. They SHOULD bind to localhost when running locally, and SHOULD
    authenticate every connection.
  - *Key principles*: user consent and control, data privacy, and tool safety. Hosts must get
    explicit consent before invoking tools.
  - *Tools*: a human in the loop SHOULD be able to deny invocations. Servers MUST validate inputs,
    enforce access control, rate-limit and sanitise outputs. Clients SHOULD confirm sensitive
    operations, show inputs, apply timeouts and log.
  - *Authorization* (HTTP), following OAuth best practice:
    - RFC 9728 protected-resource metadata, RFC 8707 resource indicators, RFC 8414 AS metadata.
    - RFC 9207 `iss` validation; RFC 9700 is the security BCP.
    - Tokens must be audience-bound to this server. **Token passthrough is forbidden.**
  - *State handles* (the replacement for sessions) must be random, expiring, and bound server-side to
    the authenticated user. Never treat possession of a handle as authentication.
  - *SSRF*: tools that fetch URLs should block private, loopback and link-local ranges. Network
    `$ref` dereferencing in schemas is off by default.
  - *Scope minimisation*: least-privilege scopes, with step-up for dangerous tools.

#### Sources
- MCP specification (latest = 2026-07-28) — https://modelcontextprotocol.io/specification/latest
- Changelog 2025-11-25 → 2026-07-28 — https://modelcontextprotocol.io/specification/2026-07-28/changelog.md
- Base protocol and `_meta` — https://modelcontextprotocol.io/specification/2026-07-28/basic.md
- Versioning and compatibility (`server/discover`, dual-era) — https://modelcontextprotocol.io/specification/2026-07-28/basic/versioning.md
- Streamable HTTP transport — https://modelcontextprotocol.io/specification/2026-07-28/basic/transports/streamable-http.md
- Tools — https://modelcontextprotocol.io/specification/2026-07-28/server/tools.md
- Security best practices — https://modelcontextprotocol.io/specification/2026-07-28/basic/security_best_practices.md
- Authorization — https://modelcontextprotocol.io/specification/2026-07-28/basic/authorization.md
- Schema (source of truth) — https://github.com/modelcontextprotocol/specification/blob/main/schema/2026-07-28/schema.ts
- JSON-RPC 2.0 — https://www.jsonrpc.org/specification
- RFC 9728 — OAuth 2.0 Protected Resource Metadata (Proposed Standard, Apr 2025) — https://www.rfc-editor.org/rfc/rfc9728.html
- RFC 8707 — Resource Indicators for OAuth 2.0 (Proposed Standard, Feb 2020) — https://www.rfc-editor.org/rfc/rfc8707.html
- RFC 8414 — OAuth 2.0 Authorization Server Metadata (Proposed Standard, Jun 2018) — https://www.rfc-editor.org/rfc/rfc8414.html
- RFC 9207 — OAuth 2.0 Authorization Server Issuer Identification (Proposed Standard, Mar 2022) — https://www.rfc-editor.org/rfc/rfc9207.html
- RFC 9700 — Best Current Practice for OAuth 2.0 Security (BCP, Jan 2025) — https://www.rfc-editor.org/rfc/rfc9700.html
- RFC 7591 — OAuth 2.0 Dynamic Client Registration Protocol (Proposed Standard, Jul 2015; deprecated for MCP use) — https://www.rfc-editor.org/rfc/rfc7591.html
- OAuth 2.1 is still an Internet-Draft (draft-ietf-oauth-v2-1, rev 17) — https://datatracker.ietf.org/doc/draft-ietf-oauth-v2-1/

#### Linux mechanism and read commands
MCP is application-level. The Linux parts are where it listens and who can reach it:
```sh
ss -tlpnH                                   # MCP must listen on LAN/VPN IP or a UNIX socket only
nft -j list ruleset                         # WAN input rejects the MCP port regardless
curl -s -X POST http://192.168.1.1/mcp \
  -H 'Content-Type: application/json' -H 'Accept: application/json, text/event-stream' \
  -H 'MCP-Protocol-Version: 2026-07-28' -H 'Mcp-Method: server/discover' \
  -d '{"jsonrpc":"2.0","id":1,"method":"server/discover","params":{"_meta":{"io.modelcontextprotocol/protocolVersion":"2026-07-28","io.modelcontextprotocol/clientCapabilities":{}}}}'
```

#### Safety rules and pitfalls
- Implement `server/discover` and `tools/list` / `tools/call` for 2026-07-28. Decide deliberately
  whether to be dual-era, i.e. also answer legacy `initialize` clients. Many deployed clients may
  still be legacy (unverified).
- **Read tools are free. Write tools go through the same validate → apply-with-rollback → confirm
  path as the UI.** Never add a tool that runs arbitrary shell.
- Tool results never contain secrets (PSKs, private keys, PPPoE or DDNS credentials). Personal data
  (device lists, usage history, DNS logs) needs explicit consent.
- Validate `Origin` (403 on mismatch) and `Host`. Authenticate every request. Bind to LAN/VPN only.
  Rate-limit. Log every call to the audit log.
- Tools that fetch URLs (for example blocklist sources) apply the SSRF rules: no private, loopback or
  link-local destinations, and bounded size and time.

---

## 20. Cross-cutting safety rules for the router UI and MCP (ranked)

1. **Apply-with-rollback** for every change that can cut the management path. The timer lives
   outside the UI process, lasts at least 90 s, and is cancelled only by a confirm that arrives
   over the new path. Boot into last-known-good if the device reboots while a change is
   unconfirmed. (LuCI/rpcd model.)
2. **Management (UI and MCP) is never on the WAN by default** (RFC 6092 REC-50). Bind to LAN/VPN,
   check Host and Origin (DNS rebinding), use CSRF tokens, require authentication, rate-limit, keep
   an audit log.
3. **Default-deny inbound on the WAN for IPv4 and IPv6 alike** (one `inet` ruleset). Allow
   established/related flows, essential ICMPv6 and the DHCP/DHCPv6 client replies. Validate with
   `nft -c` and load atomically.
4. **Address-plan validation**:
   - No overlap between LAN, WAN, VPN, CGNAT (`100.64.0.0/10`) and container subnets.
   - The DHCP pool is inside the subnet and excludes the router, the network/broadcast addresses and
     static leases.
   - Static leases are unique.
   - IPv6 LANs are /64.
5. **Radio compliance and coherence**:
   - The real country code is set.
   - DFS CAC waits and radar moves are surfaced.
   - WPA3/PMF settings are internally consistent, and 6 GHz is WPA3-only.
   - The trade-offs of transition mode are explained.
6. **Secrets never leave the box in clear text**: not in UI, logs, backups or MCP results. Note that
   `wg show dump` prints private keys.
7. **Attacker-controlled strings** (DHCP hostnames, SSIDs, list entries) are escaped everywhere.
8. **Blocklists** are downloaded rather than bundled (licences), validated, and limited to
   NXDOMAIN/null answers. The allowlist wins, and the router's own needs are never blocked.
9. **Recovery automation has limits**: hysteresis, flap detection, capped reboots and backoff.
10. **IPv6 renumbering**: never hard-code global prefixes. Cap RA lifetimes (RFC 9096). Persist the
    DUID.

## 21. Unverified or open items

- Wi-Fi Alliance WPA3 specification text for the 6 GHz rules (only vendor docs were read). FCC DFS
  rules for the weather-radar sub-band.
- Whether hostapd 2.10 (Ubuntu 24.04) supports `rsn_override_*` and other options documented in
  current hostapd.conf.
- Linux bridge STP default (believed off) and the kernel version that added `stp_mode`.
- Exact behaviour of Linux NAT against RFC 4787 EIM/EIF. Measure instead.
- OISD licence (GitHub says GPL-3.0; the website states none).
- Whether dnsmasq applies `address=`/`local=` blocks to CNAME targets (CNAME cloaking).
- Whether nftables flow offload bypasses conntrack byte accounting.
- Tailscale's use of `100.64.0.0/10` and Headscale details (vendor docs not fetched).
- Android's lack of DHCPv6 IA_NA support (widely reported; no primary source fetched).
- Whether Ubuntu overrides systemd's `rp_filter=2`. Read it on the target.
- MCP tool-annotation field names in the 2026-07-28 schema. How many clients in the field are still
  legacy (`initialize`-based).
- OpenVPN DCO packaging on Ubuntu 24.04. ETSI EN 303 645 wording.
- IEEE 802.11-2024 publication date. The IEEE 802.1Q-2022 product URL.
