# Parity: jobs, ways, and every old menu item

What wick-router must do to stand beside DD-WRT and OpenWrt, written as **jobs** and **ways**.
Planning date 2026-11-30, branch `dev/firmware`. Updated 2026-12-01 after the round-2 fixes:
every job's status line, the old-UI lists (part 2) and the counts (3.1) now follow the code and
the layout files, and 3.3 sums up the networking judge's expert checklist. Updated again on
2026-12-01 after the round-3 fixes: the status lines those fixes touched, the cross-map (1.29),
the counts (3.1) and a re-count of the expert checklist that starts from the round-3 judge's
marks (3.3, "After round 3": 80 % against DD-WRT and 80 % against OpenWrt, the integration's
count, not a judge's; the judge's was 77 % and 78 %).

The owner's model: *"features are the jobs, are to solve an issue. And the solution also have
alternative implementations."* So:

- a **job** is one issue a router solves (in code: one concept, one settings file, one page);
- a **way** is one alternative implementation of that job, chosen by what the machine has and
  runs (one way does a job at a time; since round 3, eight jobs move between their ways in one
  handover plan and the others' pages say why not, 3.1; architecture A31, A67);
- a **section** is a part of a job's page. The old-UI tables in part 2 point at `job › section`.

Inputs: [parity-sources](research/parity-sources.md) (DD-WRT and LuCI trees read from source,
the cross-map, usage tiers), [networking-sources](research/networking-sources.md) (concepts,
Linux mechanisms, safety rules), [the standard](standard.md) (criterion ids such as `B-01`),
[GLOSSARY](../GLOSSARY.md), [architecture](architecture.md), `packages/router/src/` and the board
fixtures in `packages/router/fixtures/board/`. For this file the DD-WRT menu array (`menu.c` at
the pinned commit) and the LuCI `menu.d` files of 24.10 and 25.12 were read again, so the orders
in part 2 are exact.

Legend

| Mark | Meaning |
|---|---|
| T1 / T2 / T3 | Tier from parity-sources §4.3: nearly everyone / common power user / expert. Mostly judgement there, not measurement. |
| built | served by `wickd` and tested. The job does its main work; a part it lacks is named in its Status line and on a "Not here" card on its page. |
| partly built | served and tested, but a main part of the job's own issue is missing (the header says which). |
| in progress | code exists in `packages/router/src/` but the job is not served yet. No job is in this state now. |
| planned | not written yet; in a batch in part 4. "Later" = planned after the first pass. No job is in this state now; a section can be. |
| not planned | with the reason. |
| impact low | cannot cut anyone's access or widen exposure. |
| impact high | can. Plans for these jobs run under keep-or-undo and flag lock-out (E-05, E-07). |
| (proposed) | a default this file proposes; no source sets it. |
| (unverified) | not confirmed in a source or on the board. |

---

## 0. The board, in facts

"On board" in the ways tables means the board as recorded in the fixtures
(`packages/router/fixtures/README.md`; Ubuntu 24.04 arm64, NetworkManager 1.46, hostapd 2.10,
nftables 1.0.9, iproute2 6.1, dnsmasq, tc; no `wireguard-tools`; no `conntrack` tool).

| Fact | Fixture | Matters for |
|---|---|---|
| Access point `wlp3s0`, SSID "Wick", 5 GHz channel 149, 80 MHz, bridged into `br-wick`, run by hostapd 2.10; the radio's channels, limits and radar widths from `iw phy` | `iw-dev.txt`, `hostapd-wlp3s0.conf`, `hostapd-v.txt`, `iw-phy.txt` | wireless-network |
| `phy#0` regulatory is self-managed, country US | `iw-reg.txt` | wireless-network › radio |
| Home network `br-wick` 10.77.0.1/24, NM profile `wick-lan`, `ipv4.method shared` (NM runs dnsmasq: 10.77.0.1:53, 0.0.0.0:67) | `nmcli-wick-lan.txt`, `ss-tulpn.txt` | home-network, address-pool, name-lookup |
| Uplink = hotel Wi-Fi on a USB adapter `wlx…` (profile `guest-a9000`), 192.168.10.212/22, default via 192.168.8.1; `end0` and `enx…` Ethernet present, no cable | `ip-addr.json`, `ip-route-all.json`, `nmcli-devices.txt` | uplink, door-forwarding (behind NAT), load-balancing |
| No global IPv6 on the uplink (link-local only) | `ip-addr.json`, `ip6-route-all.json` | ipv6 |
| Tailscale running: `tailscale0` 100.64.0.10, table 52, rules 5210–5270 | `ip-rule.json`, `ip-route-all.json` | tunnel, road-rules, admin-access |
| Docker bridges 172.17.0.0/16, 172.18.0.0/16, 172.19.0.0/16 | `ip-addr.json` | overlap checks, gatekeeper (foreign tables) |
| systemd-resolved stub on 127.0.0.53, no DoT configured | `resolvectl.txt` | name-lookup |
| NTP synced by systemd; RTC reads 1970 (no battery clock) | `timedatectl.txt` | system › clock, DNSSEC, schedules (L-08) |
| `sshd` listens on 0.0.0.0:22 and [::]:22 | `ss-tulpn.txt` | gatekeeper, admin-access (A-01, A-03) |
| Queues: `fq_codel` on `end0`, `noqueue` on the bridge and radios | `tc-qdisc.json` | traffic-shaping |
| Inactive NM access-point profiles `wick-hotspot-builtin`, `wick-hotspot-a9000` | `nmcli-connections.txt` | wireless-network (second way) |

---

## 1. Job catalogue

### 1.0 Index

29 jobs: the 22 ids the layouts list, plus 5 added from the research (`guest-network`, `ipv6`,
`software`, `backup`, `admin-access`), `time-server` (batch 5) and `board` (the swarm). The
count the code holds today is in [concepts.md](engineering/concepts.md), made from the registry. The glossary's **system** row ("hostname, time/NTP, logs,
backup, reboot, admin") is split here: backup, updates and admin access get their own jobs
because their impact and machinery differ (restore, updates and credentials are high-impact
changes in the standard's definition; hostname is not). GLOSSARY.md should follow.

Other research concepts were **folded** into these jobs (each fold is in 1.29): dynamic DNS →
hosting; wake-on-LAN and network map → devices; Wi-Fi MAC filter → wireless-network; UPnP/NAT-PMP
→ door-forwarding; network doctor and speed test → diagnostics; fixed addresses →
address-pool; Wi-Fi repeater and captive portals on the uplink → uplink; traffic history →
usage. Thirteen concepts are **not planned** as jobs (1.28).

| # | Job | Plain title | Expert term | Tier | Status | Impact | Batch |
|---|---|---|---|---|---|---|---|
| 1 | [wireless-network](#wireless-network) | Wireless network | Wi-Fi access point (hostapd) | T1 | built | high | 0 |
| 2 | [home-network](#home-network) | Home network | LAN, Linux bridge | T2 | built | high | 2 |
| 3 | [uplink](#uplink) | Uplink | WAN | T1 | built | high | 2 |
| 4 | [address-pool](#address-pool) | Address pool | DHCP server, static leases | T2 | built | high | 0 |
| 5 | [name-lookup](#name-lookup) | Name lookup | DNS forwarder/cache | T2 | built | high | 3 |
| 6 | [blocklist](#blocklist) | Blocklist | DNS sinkhole | T2 | built | low (high for a wildcard list) | 3 |
| 7 | [road-map](#road-map) | Road map | routing table, static routes | T3 | built | high | 0 |
| 8 | [road-rules](#road-rules) | Road rules | policy routing | T3 | built | high | 2 |
| 9 | [gatekeeper](#gatekeeper) | Gatekeeper | zone firewall (nftables) | T3 (T2 "is it on") | built | high | 1 |
| 10 | [address-sharing](#address-sharing) | Address sharing | NAT, masquerade | T3 | built | high | 1 |
| 11 | [door-forwarding](#door-forwarding) | Door forwarding | port forwarding, DMZ, UPnP/PCP | T1 | built | high | 1 |
| 12 | [tunnel](#tunnel) | Tunnel | VPN (WireGuard, Tailscale) | T2 | built | high | 2 |
| 13 | [traffic-shaping](#traffic-shaping) | Traffic shaping | SQM (CAKE, fq_codel) | T2 | built | high | 3 |
| 14 | [load-balancing](#load-balancing) | Load balancing | multi-WAN (mwan3 model) | T3 | built | high | 2 |
| 15 | [health-checks](#health-checks) | Health checks | probes, watchdog | T3 | built | high | 4 |
| 16 | [hosting](#hosting) | Hosting | dynamic DNS, ACME, reverse proxy | T2/T3 | built | high | 3 |
| 17 | [devices](#devices) | Devices | clients: leases, neighbours, stations | T1 | built | low | 0 |
| 18 | [usage](#usage) | Usage | bandwidth accounting | T2 | built | low (high for the per-device table) | 1 |
| 19 | [schedules](#schedules) | Schedules | timed actions | T2/T3 | built | high | 4 |
| 20 | [access-rules](#access-rules) | Access rules | parental controls | T2 | built | high | 1 |
| 21 | [diagnostics](#diagnostics) | Diagnostics | ping, traceroute, lookup, doctor | T2 | built | low | 3 |
| 22 | [system](#system) | System | hostname, time, status, logs, reboot | T1 | built | high | 4 |
| 23 | [guest-network](#guest-network) | Guest network | isolated SSID + subnet + zone | T2 | built (its parts across four jobs, A26) | high | 1 |
| 24 | [ipv6](#ipv6) | Next-generation addresses | IPv6: RA, SLAAC, DHCPv6, PD, ULA | T2 | built | high | 2 |
| 25 | [software](#software) | Software and updates | package and self-update | T1 | built | high | 4 |
| 26 | [backup](#backup) | Backup | save, restore, factory reset | T2 | built | low (restore proposes, A50) | 4 |
| 27 | [admin-access](#admin-access) | Admin access | login, listen, HTTPS, SSH, MCP tokens | T1 | built | high | 4 |
| 28 | [time-server](#time-server) | Time server | NTP server for the home (chrony) | T2 | built (needs chrony on the board) | high | 5 |
| 29 | [board](#board) | This board | hardware inventory: identity, radios and antennas, ports, LEDs, thermal zones | T1 | built (swarm board member) | none (reads only) | swarm |

Batch 0 = the writer already on these files (part 4).

How to read each job below: the bold line under its name gives its tier, status and impact; the
"Ways" table and the "Sections" line are the plan written before the build (2026-11-30); the
"Status" line says what the code does now (2026-12-01). Where they differ, Status wins.

---

### wireless-network

**Wireless network** · Wi-Fi access point (hostapd, IEEE 802.11, WPA2/WPA3) · T1 · built · impact high

- **Issue.** Phones and laptops have no cable. The router sends out a network name by radio and lets in the devices that know the password, scrambling everything so the neighbours can't read it.
- **DD-WRT today.** Wireless > Basic Settings (radio mode, network mode, channel, width, SSID, virtual interfaces), Wireless Security (WPA2/WPA3/SAE, ciphers, 802.11w), MAC Filter, Roaming (mac80211 builds), Advanced Settings and RADIUS (Broadcom builds only), WDS; hostapd and wpa_supplicant on mac80211 [dd-wlbasic] [dd-wpa] [dd-wlmac] [dd-roaming] [dd-wladv] [dd-wds] [dd-mac80211] [dd-menu].
- **OpenWrt today.** Network > Wireless: per radio (channel, width, TX power, country), per network General Setup, Wireless Security, MAC-Filter, Advanced Settings, WLAN roaming; Status > Channel Analysis; hostapd/wpad via netifd [l-v-wireless] [l-status-2410].
- **Ways.**

| Way | Linux mechanism | Needs | Trade-off | On board |
|---|---|---|---|---|
| hostapd file (written) | write `/etc/hostapd/<if>.conf`, `systemctl restart hostapd@<if>.service` | hostapd, iw | full control of the SAE/PMF/H2E lines; a restart drops every device for a few seconds | yes, running |
| NetworkManager access point | NM Wi-Fi profile in AP mode; NM drives wpa_supplicant | NM | one owner for uplink, home network and radio; fewer AP options; WPA3 in AP mode depends on the driver (unverified) | profiles exist, inactive |
| Live changes over the control socket | `hostapd_cli -i <if> reload`, `set` + `update_beacon` | hostapd_cli (ships with hostapd; unverified on board) | no full restart for some changes (which ones: unverified) | likely |

- **Sections.** network (name, password, security, hidden) · radio (band, channel, width, country, power) · guest (a second name on one radio, DD-WRT's "virtual interfaces") · enterprise (WPA2/WPA3-Enterprise, the RADIUS server) · who-may-join (MAC allow/deny list; not offered) · advanced (beacon, DTIM, most devices, client isolation, transmit power) · scan (survey: neighbour networks, channel use, quietest channel) · roaming (802.11k/v/r) · not planned: wps, mesh (802.11s, batman-adv), wds (4-address bridge; use uplink › wifi, routed).
- **Settings.** name; password; security (WPA2 + WPA3 recommended / WPA3 only / WPA2 only / Enterprise); hidden; band; channel; width; country; guest network (on, name, password, security or open, guests apart); 802.11k, 802.11v, 802.11r; transmit power cap; RADIUS server, port, secret; survey (one-time, never stored).
- **Parameters.** The job has none of its own. The hostapd way has three (A30, `packages/router/src/jobs/wireless_network/hostapd.rs` `PARAMETERS`; NetworkManager's hotspot cannot set them): `most_devices` 32 (1 to 2007), `beacon_interval` 100 TU of 1.024 ms (15 to 10000, the kernel's ceiling; round 3, NW3-14), `dtim_period` 2 (1 to 255). Not parameters: `sae_pwe=2`, `ieee80211w` and `transition_disable` are lines the security choice writes; 40 MHz on 2.4 GHz stays off (networking §2).
- **Impact.** High: changing name, security, channel or width disconnects every device on that radio, the admin's too.
- **Security.** G-01, G-02, G-03, G-04 (no configuration injection into the hostapd file), G-05, G-06 (WPS off), G-08, F-04, F-06 (password file owner-only, shown "(hidden)"), C-07 and D-09 (SSIDs from scans are network-sourced), K-04 (MAC lists are bypassable), E-07. On a self-managed `phy#0`, a `country_code` line may not change what the radio allows (unverified).
- **Status.** Built: two ways in `packages/router/src/jobs/wireless_network/`, hostapd (adopted on the board) and NetworkManager's hotspot, with sections radio, network, advanced and a "Wi-Fi on" switch schedules can drive; who-may-join (MAC filter) lands on a "Not here" card that says why. Batch 5 (`docs/judging/batch5-wifi.md`): a guest network as a second `bss=` block in the hostapd file, in `br-guest`, `ap_isolate=1` by default, its own BSSID, on the air only while the guest bridge exists and the guest wall is loaded (row 20); 802.11k (`rrm_neighbor_report`) and 802.11v (`bss_transition`), 802.11r as FT-PSK with `ft_psk_generate_local`, off by default (row 22); a transmit power cap with `iw dev <if> set txpower limit`, within the channel's limit from `iw phy` (row 26); a survey only when the owner asks (`iw dev <if> scan ap-force`, refused on a radio without "AP scan"), channel use and the quietest allowed channel (row 27); WPA2/WPA3-Enterprise with hostapd's RADIUS client, the secret written-only (row 29); `ht_capab`, `vht_capab` and the HE lines made from `iw phy`, each template flag only when the radio reports its bit, a width the radio cannot use refused (row 30, NW-07; proposes closing O21). Not planned, with the reason on the page: WPS (row 28: PIN brute force, VU#723755; push-button), mesh and WDS (row 23: the radio lists only `managed` and `AP`). NetworkManager's hotspot refuses all of these with a reason. Round 2: protected frames are required with WPA3 in both ways, WPA3 only also writes `transition_disable=0x01`, the hostapd way has a key-reinstallation switch (`wpa_disable_eapol_key_retries`, off by default) and refuses WPA3 with a hostapd older than 2.10 (read with `hostapd_cli -v`) (WB2-15); a radar channel is offered only on a radio whose `iw phy` lists it, with `ieee80211h=1` (NW-07). Round 3 (`docs/judging/round3-fixes-names.md`): the power cap is the radio's, `iw phy <phy> set txpower limit`, so the guest network and the interface hostapd makes again at each restart are capped too (NW3-16); the beacon interval is 15 to 10000 (NW3-14); Enterprise names the router to the RADIUS server (`own_ip_addr`, `nas_identifier`), can ask a second server and sends accounting (port 1813, the same secret) (NW3-22); no plan shows the old Wi-Fi password or RADIUS secret (NW3-02, WB3-03); every hostapd file wick writes is checked line by line and read back in tests. The two ways do not hand over, and the page says why: one program drives the radio, and an undo would have to bring back every device that lost the Wi-Fi. Not yet: FT-SAE and FT-EAP (key lists between access points), a different secret or port per RADIUS server, OWE (Enhanced Open) for an open guest network. Not planned: a RADIUS server on the router.
- **Swarm (wifi, `docs/judging/swarm-wifi.md`).** Best channel replaces the quietest-channel line: every channel and width the radio and the US rules allow is scored by named weights (same channel, overlap by shared 20 MHz parts, busy time and noise from the passive `iw dev <if> survey dump`, range, the 2.4 GHz band, radar, width) for speed, stability or a balance, and the move is a normal plan (keep, undo); `channel_check=on` lets a schedule say a better channel exists without changing anything; 40 MHz on 2.4 GHz is never suggested while 2.4 GHz is heard, and is warned about; the job reports nine metrics. The channel map is drawn as SVG but waits for a way onto a page (W-1).

### home-network

**Home network** · LAN, Linux bridge · T2 · built · impact high

- **Issue.** Every home device, wired or Wi-Fi, has to live in one neighbourhood with the router so they can find each other and the router.
- **DD-WRT today.** Setup > Basic Setup > Router IP [dd-index]; Setup > Networking (bridging, VLAN tagging, port setup, bonding) [dd-networking] [dd-portsetup] [dd-bonding]; Setup > Switch Config [dd-vlan].
- **OpenWrt today.** Network > Interfaces (`lan`, device `br-lan`; Devices grid: bridge, VLAN, MAC, MTU, bridge VLAN filtering) [l-v-interfaces] [l-tools-network]; Network > Switch on swconfig devices [l-v-switch]; netifd.
- **Ways.**

| Way | Linux mechanism | Needs | Trade-off | On board |
|---|---|---|---|---|
| NM bridge, shared mode (now) | profile `wick-lan`: bridge `br-wick`, `ipv4.method shared` (NM also starts dnsmasq and adds NAT) | NM | one switch gives pool, names and sharing; NM picks dnsmasq flags and NAT rules; re-activating bounces the bridge | yes, running |
| NM bridge, manual addressing | same bridge, `ipv4.method manual`; pool, names and sharing come from address-pool, name-lookup, address-sharing | NM + those jobs | every part validated and owned by wick; the take-over is one high-impact change | yes |
| systemd-networkd | `.netdev` / `.network` files | networkd (present, not managing) | a second link owner | not planned while NM owns links (architecture O1) |

- **Sections.** address (router address, subnet size) · members (ports and radios in the bridge) · stp · networks (other home networks, one bridge each) · vlans (802.1Q VLAN ports) · not planned: bonding (one built-in cable port and one USB port: a bond takes both, needs an LACP switch, and one conversation never goes faster than one cable, IEEE 802.1AX clause 6), multicast (→ group-tv).
- **Settings.** router address; subnet size; members; STP on/off; bridge MAC pinned.
- **Parameters.** STP off (kernel default, unverified); `forward_delay` 15 s (about 30 s link-up delay when STP is on, networking §3); MTU 1500 (the bridge follows its smallest member).
- **Impact.** High: a new router address or moving the admin's port cuts the admin off; devices keep old addresses until their leases end.
- **Security.** N-01, N-02, N-04 (must not overlap the uplink 192.168.8.0/22, Docker 172.17–19.0.0/16, Tailscale 100.64.0.0/10, other networks), B-10, E-07. Never bridge the uplink into the home network (networking §3).
- **Status.** Built: two ways in `packages/router/src/jobs/home_network/`: NetworkManager bridges in shared mode (adopted on the board) and, since round 3, `nm-routed` (the same bridge with `ipv4.method manual`, below); sections address (router address and size, with lock-out notice, E-07), members (shown), stp, networks (batch 5: other home networks, each a bridge profile `wick-net-<name>` on `br-<name>` in shared mode, so each has its own pool and name server; the guest network is `guest` on `br-guest`), vlans (batch 5: 802.1Q VLAN ports, `wick-vlan-<id>` on a cable port, a port of a network's bridge). The shared overlap check (N-04) is `packages/router/src/address_plan.rs`; a new address that strands the address pool's fixed addresses is refused. Bonding not planned (reason above and on the page). Round 3 (`docs/judging/round3-fixes-ways.md`, NW3-01): the way out of shared mode. `nm-routed` keeps `br-wick`'s address and leases and keeps IPv4 forwarding at boot (`/etc/sysctl.d/90-wick-home-routed.conf`); it is refused until the address pool lends with its own dnsmasq and a table other than NetworkManager's shares the network, both read from the machine. The page leads through the three plans (address pool, address sharing, then this way) with each one's state, and the two ways hand over. Each plan is made on the simulated board; the chain has not run on the board. On a routed bridge, name lookup's settings and the IPv6 job's announcements do not arrive yet: names come from the pool's dnsmasq without them, and the plan says so. Also round 3: a home VLAN is refused on any port an uplink rides on (a default route in any table, or under a PPPoE login or the provider's VLAN, NW3-12); no new network is added while IPv6 listens at the home address (NW3-03, the other order). Not yet: joining a plain (untagged) cable port into a network.

### uplink

**Uplink** · WAN: DHCP client, static, PPPoE, Wi-Fi client · T1 · built · impact high

- **Issue.** The router itself needs a road onto the internet: a cable from the provider's box, a line that needs a login, or someone else's Wi-Fi (a hotel, a phone). If a sign-in page stands in the way, someone has to open it.
- **DD-WRT today.** Setup > Basic Setup > WAN Connection Type (Static, DHCP, PPPoE, PPTP, L2TP, PPPoA, DSL modem bridge, tethering, mobile broadband …) [dd-index] [dd-ddwrt-c]; Setup > MAC Address Clone [dd-wanmac]; Wireless > Basic Settings radio modes Station/Repeater [dd-wlbasic]; Status > WAN [dd-st-inet].
- **OpenWrt today.** Network > Interfaces > wan, protocol (static, DHCP, PPP family, 3g/qmi/mbim/ncm/modemmanager) [l-v-interfaces] [l-protocols-2410]; Network > Wireless > Scan/Join; Services > Travelmate for hotel Wi-Fi and portals [a-travelmate]; netifd, udhcpc, pppd.
- **Ways.** Each is a different road to the internet, picked by what the machine has.

| Way | Linux mechanism | Needs | Trade-off | On board |
|---|---|---|---|---|
| Cable, automatic | NM Ethernet profile, `ipv4.method auto` | NM, an Ethernet port | simplest | ports present, no cable now |
| Cable, fixed address | NM `ipv4.method manual` + gateway + DNS | NM | for fixed-address lines; a typo cuts the internet | yes |
| Cable, login (PPPoE) | NM `pppoe` profile (`pppoe.parent`, username, password in a 0600 keyfile) → pppd; `ppp.mtu`/`mru` 1492 + MSS clamp; optional provider VLAN | NM, `pppd` (`apt install ppp`, a declared need) | DSL/fibre lines with a username | no line; plans tested with hand-written answers |
| Someone else's Wi-Fi | NM Wi-Fi client profile on a second radio, routed | NM, a second radio | no cable; often behind a portal and double NAT | yes, running (`guest-a9000`) |
| Phone over USB | NM sees the phone as Ethernet (`rndis_host`, `ipheth`, `cdc_ncm`); the cable way drives it, the page names it by its driver | NM, USB | quick backup line; metered | no phone recorded; detection tested with hand-written answers |
| Mobile modem | ModemManager, NM `gsm` profile | a modem, `modemmanager` | — | designed only: no modem or ModemManager on the board, and a wrong SIM PIN retried by a plan locks the SIM (only the PUK undoes it) |

  Sign-in page detection, two ways: NM's connectivity check (`nmcli networking connectivity check` can report `portal`; needs a check URL configured, unverified on board), or wick's own probe over the uplink with no redirects, a configurable URL, and the RFC 8908 API when DHCP option 114 is present (networking §4).
- **Sections.** kind (way, address, gateway, DNS from the uplink) · wifi (scan, join) · captive-portal · mac-clone · mtu · status · not planned: modem, dsl, pptp/l2tp/pppoa.
- **Settings.** way; its fields; use the uplink's DNS; borrowed MAC; MTU; probe URL.
- **Parameters.** DHCP timeout 45 s (NM default, unverified); MTU 1500, PPPoE 1492 (RFC 2516); probe every 300 s (proposed); route metric per way (NM defaults, unverified).
- **Impact.** High: switching uplinks drops the internet and any remote admin over a tunnel.
- **Security.** A-05, A-08, B-07, F-04, F-06, F-07 (Wi-Fi and PPPoE passwords go into a 0600 keyfile, never onto an `nmcli` command line), I-03 (`accept_ra=2` on the uplink only), K-03 (probe URL and DHCP identifiers disclosed), E-07, L-09. Ignore DHCP option 121 routes unless needed (TunnelVision, networking §4). The board's uplink address is private and behind the hotel's NAT, so door-forwarding must say inbound cannot work.
- **Status.** Built: three ways in `packages/router/src/jobs/uplink/`: cable (NM Ethernet profile, `nmcli connection modify`; its own settings are the port's: a borrowed hardware address `802-3-ethernet.cloned-mac-address`, the MTU, and a provider VLAN as its own whole profile `wick-uplink-vlan` on `<port>.<id>`), PPPoE (an NM `pppoe` profile written whole, mode 0600, password never on a command line, MTU 1492 by default and at most 1492, RFC 2516 §7, optional VLAN; adopted where a PPPoE profile runs, A31; needs `pppd`) and someone else's Wi-Fi (whole NM keyfile, mode 0600, F-07; `guest-a9000` adopted). Sections kind, wifi (join), captive-portal (internet check through the uplink, off until the owner turns it on, K-03), status (signal, double NAT, DHCP option 121 warning, make-before-break notice, the uplink's IPv6 address and next router from NM's `ipv6.method auto`), mac-clone, mtu, vlan, tether (a phone over USB named by its driver). Batch 5 (2026-12-01). Round 3: the three ways hand over in one plan (NW3-06): a login or a Wi-Fi leaves by keeping its profile and password with `autoconnect no`; a cable leaves by keeping only the link, so a login runs on its port; PPPoE asks for the line's cable port. Every file under `/etc/NetworkManager/system-connections/` is written 0600, so NetworkManager loads the provider VLAN's profile (NW3-04, `linux.rs` `OWNER_ONLY_FOLDERS`). The profiles wick writes whole ask for addresses without the router's name (`dhcp-send-hostname=false`, WB3-18); the cable way, which changes a profile it did not write, still sends NetworkManager's default. Not yet: scanning for networks; a mobile modem is designed only (reason on the page).

### address-pool

**Address pool** · DHCP server, leases, static leases · T2 · built · impact high

- **Issue.** Every device that joins needs a free house number for a while. The router lends them out and remembers who has which; some devices (a printer, a console) should always get the same one.
- **DD-WRT today.** Setup > Basic Setup > DHCP (server or forwarder, start, maximum users, lease) [dd-dhcp-c]; Services > Services > DHCP Server Setup, static leases [dd-mod-dhcpd]; Setup > Networking > Multiple DHCP Servers [dd-mdhcp].
- **OpenWrt today.** Network > Interfaces > (iface) > DHCP Server (start, limit, lease time) [l-v-interfaces]; Network > DHCP and DNS > Static Leases (24.10), Network > DHCP > Leases (25.12) [l-v-dhcp-2410] [l-v-dhcp-2512]; dnsmasq, odhcpd.
- **Ways.**

| Way | Linux mechanism | Needs | Trade-off | On board |
|---|---|---|---|---|
| NM shared-mode pool (now) | `nmcli connection modify wick-lan ipv4.shared-dhcp-range …`, `ipv4.shared-dhcp-lease-time …` | NM (properties present in the fixture) | no static-lease property; a change re-activates the home network | yes |
| Fixed addresses as a dnsmasq drop-in | `dhcp-host=` lines in `/etc/NetworkManager/dnsmasq-shared.d/` (NM's shared dnsmasq reading this folder is unverified on 1.46) | NM, dnsmasq | keeps NM; validation is wick's, not `dnsmasq --test` | unverified |
| wick-run dnsmasq | own config (`dhcp-range`, `dhcp-host`), `dnsmasq --test` before apply, own unit; home network in manual mode | dnsmasq binary (present), a service unit (unverified) | full control and a syntax check; replaces NM's instance | partly |
| systemd-networkd `DHCPServer=` | — | — | second link owner | not planned |

- **Sections.** pool · networks (the pool on every other home network) · fixed · leases (live; also shown on devices) · options (gateway, DNS, domain, NTP, TFTP server and network boot handed out; batch 5) · not planned: relay (each network has its own pool), a TFTP server on the router (the boot option points at one on the home network).
- **Settings.** first and last address; lease time; fixed addresses (device MAC or client id → address, name).
- **Parameters.** lease 3600 s (dnsmasq default; NM's `shared-dhcp-lease-time 0` means its own default, unverified); pool range defaults to NM's (unverified).
- **Impact.** High: a bad pool stops new devices joining; re-activating the network bounces everyone.
- **Security.** H-07, H-08, A-08, N-01, N-02, N-04, K-04 (warn on randomised MACs), C-07 and D-09 (hostnames are attacker-controlled).
- **Status.** Built: two ways in `packages/router/src/jobs/address_pool/`, NetworkManager shared mode (adopted on the board; fixed addresses through the shared dnsmasq folders, A24) and a dnsmasq of its own; sections fixed, networks and options (batch 5). The files it leaves for other jobs are named once in `programs/dnsmasq.rs`, whose `fixed_addresses` door forwarding and the home network read (A33, NW-04). In shared mode NetworkManager 1.46 fixes the range and the lease, so only the dnsmasq way changes them. The two ways hand over (round 3, CD3-03): NetworkManager's stop silences its pool on the bridge (`dhcp-ignore=tag:<bridge>`) and restarts it; the dnsmasq way's start writes its files with the fixed addresses and leases carried across and starts its unit; each half runs under its own way's declaration, and the gap between them is said. This move is step 1 of the way out of shared mode (home-network). DHCP options work with either way, on NetworkManager 1.46 too (one drop-in, each line limited to its bridge by dnsmasq's interface tag); since round 3 its files in the shared folder pass the dnsmasq checker for every network (`programs/dnsmasq_conf.rs`), and option 42 is added while the time server serves a network (NW3-05).

### name-lookup

**Name lookup** · DNS forwarder and cache · T2 · built · impact high

- **Issue.** People type names; computers need numbers. The router asks the internet's phone book for every device, remembers recent answers, answers for home names itself, and refuses tricks that point public names at home devices.
- **DD-WRT today.** Setup > Basic Setup (Static DNS, Use dnsmasq for DNS, Recursive DNS via Unbound, Forced DNS Redirection incl. DoT) [dd-dhcp-c]; Services > Services > Dnsmasq Infrastructure (cache, DNSSEC, encrypt DNS, rebind protection), SmartDNS [dd-mod-dhcpd].
- **OpenWrt today.** Network > DHCP and DNS (24.10), Network > DNS (25.12): General, Cache, DNS Records, DNSSEC, Filter, Forwards, Limits, Log, Resolv & Hosts Files, Hostnames, SRV, MX, CNAME [l-v-dhcp-2410] [l-v-dns-2512]; Services > HTTPS DNS Proxy [a-https-dns-proxy]; dnsmasq.
- **Ways.**

| Way | Linux mechanism | Needs | Trade-off | On board |
|---|---|---|---|---|
| NM's dnsmasq + drop-ins (now) | the dnsmasq NM starts on 10.77.0.1:53; extra lines (`domain=home.arpa`, `local=/home.arpa/`, `stop-dns-rebind`, `host-record=`) in `dnsmasq-shared.d` (unverified) | NM, dnsmasq | no new program; structural changes need the home network re-activated | running |
| Encrypted upstream (DoT) | systemd-resolved drop-in `DNSOverTLS=yes` + `DNS=`; dnsmasq forwards to the stub (that path unverified) | systemd-resolved 255 | hides questions from the hotel or ISP; the chosen resolver sees them all; needs a synced clock; DoT only, no DoH | yes |
| wick-run dnsmasq | own config + `dnsmasq --test` | as address-pool | full control | partly |
| Recursive resolver | unbound | `apt install unbound` | no single upstream sees everything; slower first lookups | no (later) |

- **Sections.** upstream (from uplink / chosen / encrypted; per-domain servers = split DNS) · local-names (under `home.arpa`) · cache · rebind (protection and exemptions) · dnssec · forced-dns (catch devices that use their own resolver; later) · records (MX, SRV, CNAME; later) · log (query log, off).
- **Settings.** upstream; local domain; local names; rebinding protection and exemptions; DNSSEC; query log.
- **Parameters.** cache 150 names (dnsmasq default); local domain `home.arpa` (RFC 8375); DNSSEC only after NTP sync (networking §6); query-log retention 24 h when on (proposed).
- **Impact.** High: the standard counts DNS upstreams and rebinding protection as high-impact; a wrong upstream breaks every lookup.
- **Security.** H-01, H-02, H-03, H-04, H-05, H-09, A-08 (the board already binds 10.77.0.1:53 only), K-02, L-08, L-09, C-09.
- **Status.** Built: `jobs/name_lookup/` with two ways, `upstream` (NM's dnsmasq, `server=`/`no-resolv` in its own drop-in `wick-name-lookup.conf`, checked with `dnsmasq --test`, high impact) and `resolved-dot` (resolved drop-in `DNSOverTLS=yes`, `Domains=~.`, refused until the clock is synced). The two **hand over** (batch 5, O6): on the board, where the plain way runs, choosing systemd-resolved under Way is one high-impact plan, and handing back stops resolved's files as the DoT way (row 61). **DNSSEC** (row 66): the plain way writes dnsmasq `dnssec` with the root's trust anchors 20326 and 38696 (IANA), only when `dnsmasq --version` lists DNSSEC (2.90 on the board does) and servers are chosen; the DoT way writes resolved `DNSSEC=yes` and `/etc/dnssec-trust-anchors.d/wick.positive`; both wait for a set clock and give the clock time servers by address (NW-14, now shared by both ways). **Per-domain servers** (row 68): `server=/domain/address`. **Forced DNS** (row 67): its own `table inet wick_names`, home IPv4 port 53 redirected to the router, TCP/UDP 853 optionally refused, put back at boot before the network; Firefox's canary domain answered "no such name"; DNS over HTTPS on 443 cannot be caught, said on the page. **DNS over HTTPS** (row 62): designed only, with the reason (neither dnsmasq nor resolved speaks it; a dnscrypt-proxy way is designed in the guide). Local names are one file in the shared hosts folder (A24), rated high, and a name wickd's pages answer to is refused (A43). Round 3 (`docs/judging/round3-fixes-names.md`): DNSSEC is refused with fewer than 150 names remembered, because dnsmasq would stop (NW3-07); forced DNS covers every home network, the guest's too, and refuses IPv6 questions to other servers in `forward`, so devices ask again over IPv4 (NW3-09); a change to its drop-in restarts every shared network, so the guest's dnsmasq gets it too (NW3-11); rebinding protection is on for a router wick never wrote for, with the resolver's routed domains (`ts.net`) and the local domain let through (WB3-11). Guests can still look up home names, because NetworkManager gives every shared dnsmasq one folder; both pages say so, and the guest wall still drops every connection to those addresses. Not yet: a way for a routed home bridge (NW3-01; there, names come from the address pool's dnsmasq without these settings), other records, the query log. Not run on the board.

### blocklist

**Blocklist** · DNS sinkhole ad and tracker blocking · T2 · built · impact low (high for a wildcard list, which restarts the home network)

- **Issue.** Many ads and trackers come from known names. If the router answers "no such place" for those names, they never load, on every device at once.
- **DD-WRT today.** Setup > Basic Setup "Block ads using DNS" [dd-dhcp-c]; Services > Ad Blocking, which is the Privoxy filtering proxy [dd-mod-privoxy]; country lists in Security > Firewall [dd-firewall].
- **OpenWrt today.** Services > Adblock (allowlist, blocklist, feeds, DNS report, log) [a-adblock]; Services > AdBlock Fast [a-adblock-fast]; Services > banIP (IP feeds in nftables sets) [a-banip].
- **Ways.**

| Way | Linux mechanism | Needs | Trade-off | On board |
|---|---|---|---|---|
| DNS sinkhole | lists converted to `addn-hosts` files in `/var/lib/wick/blocklists/` (SIGHUP reload, no network bounce); answer 0.0.0.0/:: or NXDOMAIN; allowlist via `server=/name/#` | dnsmasq (name-lookup's way) | every device at once; blind to encrypted DNS that bypasses the router, hard-coded addresses, first-party ads | yes |
| Address sets in the gatekeeper | nft sets from IP feeds (banIP model), dropped in forward | nftables | catches hard-coded addresses; lists go stale | built in the gatekeeper (batch 5: address lists, downloaded lists, lists to turn away) |
| Filtering proxy | Privoxy | privoxy | blind to HTTPS without interception | not planned |

- **Sections.** lists · allow · block (own names) · pause · report (recent blocks; off) · ip-sets (later) · not planned: proxy.
- **Settings.** sources (URL, licence shown); allowlist; own blocklist; update time; answer kind; pause for N minutes.
- **Parameters.** update every 24 h (proposed); answer = null address (networking §7, StevenBlack's reason); largest download 50 MB and 1,000,000 names (proposed; measure memory on the board); fetch timeout 60 s (proposed).
- **Impact.** Low for exact-name lists: the router's own needs (NTP, update source, portal probes, list sources, DoT upstream, local names) are never blocked, and the allowlist wins. High when a wildcard list changes: its dnsmasq drop-in restarts the home network (A35).
- **Security.** H-06, D-11 (HTTPS only, no private or loopback targets, size and time caps), K-02, K-03, C-07 and D-09 (list entries are network-sourced). Lists are fetched at runtime, never bundled: StevenBlack mixes non-commercial sources, Hagezi is GPL-3.0, OISD's terms are unclear (networking §7).
- **Status.** Built: `jobs/blocklist/`, one way `dnsmasq-hosts` (a hosts file in the shared folder, A24). Catalogue: StevenBlack, OISD small, Hagezi Light, each fetched by a fully declared `curl` command (HTTPS only, size cap, time limit), read with the strict domain grammar, the IP column ignored, allowlist and router needs taken out; answers `0.0.0.0` and `::`. Sections built: lists, allow, block, and the home name server's state; a refresh is a schedules line; not yet: pause, a report of what was blocked, ip-sets. Default cap about 85,000 names (the server's 4 MiB file limit). A list whose names cover everything under them (wildcards) is written as `local=/<name>/` lines in a dnsmasq drop-in that restarts the home network, high impact; exact-name lists stay in the hosts folder, low impact (A35, NW-13; to check on the board with A24). Not run on the board.

### road-map

**Road map** · routing table, static routes · T3 · built · impact high

- **Issue.** For every packet the router picks a way out. Usually "anywhere else" goes to the internet, but some places (another building, the other end of a tunnel) need their own road.
- **DD-WRT today.** Setup > Advanced Routing > Routing Tables [dd-routing].
- **OpenWrt today.** Network > Routing > Static IPv4/IPv6 Routes; Status > Routing [l-v-routes] [l-status-2410].
- **Ways.**

| Way | Linux mechanism | Needs | Trade-off | On board |
|---|---|---|---|---|
| Routes in NM profiles | `ipv4.routes` / `ipv6.routes` on a profile | NM | survive reboots and link flaps; tied to one profile | yes |
| Runtime routes | `ip route replace …`, re-applied by wick at boot | iproute2 6.1 | immediate, no profile bounce; wick must restore them | yes |

- **Sections.** table (live, every table including Tailscale's 52 and Docker's bridges; read-only) · routes · test (`ip -j route get`: "which way would this packet go") · not planned: dynamic (OSPF, BGP, RIP, Babel).
- **Settings.** static routes (family, destination, via, interface, metric, table).
- **Parameters.** default metric 100 (proposed).
- **Impact.** High: replacing the default route cuts remote admin.
- **Security.** I-04, N-01, N-02, N-03, N-04 (gateway on-link; no routes for the router's own addresses; warn when a route is more specific than a connected home route), E-07. IPv4 and IPv6 changed together.
- **Status.** Built: one way, iproute2 (`packages/router/src/jobs/road_map/`): every table read per family, the owner's roads (static routes) planned with exact undo; sections table and routes.

### road-rules

**Road rules** · policy routing (`ip rule`, tables, fwmark) · T3 · built · impact high

- **Issue.** Sometimes one device should take a different road, such as only the TV going through a tunnel, while everything else goes the normal way.
- **DD-WRT today.** Setup > Advanced Routing > Routing Policies; "Source Routing (PBR)" in Setup > Tunnels and the OpenVPN client [dd-routing] [dd-eop] [dd-mod-ovpncl].
- **OpenWrt today.** Network > Routing > IPv4/IPv6 Rules [l-v-routes]; Services > Policy Routing (pbr) [a-pbr].
- **Ways.**

| Way | Linux mechanism | Needs | Trade-off | On board |
|---|---|---|---|---|
| Rules in NM profiles | `ipv4.routing-rules` / `ipv6.routing-rules` (unverified on 1.46) | NM | persistent; address selectors only (unverified) | yes |
| Rules + marks | `ip rule … fwmark/mask lookup <table>` with nft `meta mark set` and `ct mark` in a wick table | iproute2, nftables | any match nft can make (device, port, protocol); two parts kept in step | yes |

- **Sections.** rules · by-device (send a device or port via an uplink or tunnel) · kill-switch (block when the tunnel is down) · dns-policy (names via a tunnel's DNS; later).
- **Settings.** rules (who, what traffic, which road, priority); kill switch per rule.
- **Parameters.** wick rule priorities 10000–19999 (proposed: clear of Tailscale's 5210–5270 and the defaults 32766/32767 in `ip-rule.json`); `rp_filter` 2 (loose) while rules exist (networking §8).
- **Impact.** High.
- **Security.** I-05, J-05, O-03, E-07. Foreign rules (Tailscale) are shown and never changed. Policy routing with marks is the TunnelVision defence (networking §11).
- **Status.** Built: one way, `ip rule` (`packages/router/src/jobs/road_rules/`), wick's range 10000 to 19999 (parameters), sections rules, by-device (`from`, `in`), kill-switch ("else block": `unreachable` at the next number). Foreign rules (kernel, Tailscale) shown, never changed; marks sharing bits with another program's are refused (I-05). Rules live in the kernel, so after a restart `wickd apply-kept --stage after-network` plans them again from kept settings (A29). The page's reverse-path warning still reads only `conf/all` (NW-11, open). Batch 5: `mark road 1-7` matches the gatekeeper's road marks (`fwmark 0x0N000000/0x07000000`, O17), and the page names the roads the gatekeeper marks now; an unread rule list refuses every plan (BD-05). Round 3: an IPv4 rule from an address with "else block" is refused while a home network holds a public IPv6 address, until an IPv6 rule holds the device too (the refusal points to a road mark by hardware address instead, NW3-08); rules on `mark road 1-7` say "does nothing yet" while the gatekeeper is not running (UI3-03). Not yet: dns-policy.

### gatekeeper

**Gatekeeper** · stateful zone firewall (nftables) · T3 (T2 for "is it on") · built · impact high

- **Issue.** Strangers on the internet knock on the router all day. The gatekeeper lets in replies to conversations the home started, turns everyone else away, and keeps guests and tunnels in their own rooms.
- **DD-WRT today.** Security > Firewall (SPI, filters, block WAN requests, flood and brute-force limits, log) [dd-firewall]; `firewall.c` builds an `iptables-restore` file [dd-fw-c].
- **OpenWrt today.** Network > Firewall > General Settings (defaults, zones, offloading), Traffic Rules, IP Sets, Custom Rules; Status > Firewall [l-fw-views] [l-status-2410]; firewall4 → nftables [ow-fw4].
- **Ways.**

| Way | Linux mechanism | Needs | Trade-off | On board |
|---|---|---|---|---|
| wick-owned nftables tables | `inet` tables owned by wick; `nft -c -f` to check, one `nft -f` transaction to load; loaded at boot before links come up | nftables 1.0.9; `CAP_NET_ADMIN` to read the live ruleset | one owner, IPv4 and IPv6 alike; foreign tables' drops still apply | yes |
| NM shared-mode rules only (now) | the rules NM adds for `wick-lan` (exact rules unverified) | NM | nothing to write; no protection for the router itself | running |
| ufw / firewalld | — | — | a second owner fights wick's tables | not planned |

- **Sections.** zones (home, uplink, guest, tunnel; each interface in exactly one) · policy (default in/out/forward per zone) · rules (traffic rules) · shields (invalid drop, SYN-flood limit, anti-spoofing/BCP38, ICMP and ICMPv6 policy) · ip-sets · log (rate-limited drops) · live (the whole running ruleset, including Docker, Tailscale and NM tables; read-only) · offload (flowtable; later) · not planned: custom (raw rule text, P-03).
- **Settings.** zones and their interfaces; per-zone policies; rules (from, to, protocol, ports, addresses, action); shields on/off; log drops.
- **Parameters.** uplink input drop, forward drop; home input accept (firewall4 defaults, networking §9); log at most 10 per minute (proposed); SYN-flood limit on (firewall4 `syn_flood 1`; rate unverified); `nf_conntrack_tcp_timeout_established` 432000 s and `nf_conntrack_max` (kernel; read and watched, not set).
- **Impact.** High: the main lock-out risk (networking §9).
- **Security.** A-01, A-03, A-05, A-08, B-01, B-02, B-03, B-07, B-08, B-09, B-10, B-11, E-07. On the board today `sshd` answers on every address, so the hotel side reaches port 22 unless something drops it.
- **Status.** Built: one way, wick's own table `table inet wick_gatekeeper` (`jobs/gatekeeper/`), with sections zones, policy, rules (doors open to the internet), shields (invalid drop, SYN-flood limit, ICMP/ICMPv6 per RFC 4890), live, and the lock-out check (E-07). Shared machinery: `programs/nft.rs` (reader, check-then-load step, drift), `programs/ss.rs`. Round 2: the admin doors answer only loopback, the home connections and the tunnels named for them, by the connection a knock arrives on (A40); every connection is zoned by name, and every connection a default route leaves by is in the uplink zone (A41, NW-02); the uplink drops impossible sources, home and guest may send only from their own addresses (BCP 38, IPv4 and IPv6, with a `fib` reverse-path check), and unique local IPv6 never crosses the uplink (NW-05, WB2-12); kernel switches (redirects, source routing, SYN cookies, loose `rp_filter`) are kept in `/etc/sysctl.d/90-wick-gatekeeper.conf` (`gatekeeper/hardening.rs`). At boot `wick-apply-kept.service` loads its kept table before the network comes up, and a fail-closed table if that will not load (A29, A37); no `nftables.service` or include line is needed. It is adopted off (nothing of wick's runs on a fresh router), its page says so in red, and in apply mode every other high-impact plan waits until its table runs (A38). Batch 5: rules for traffic passing through (zone, address or @list, protocol, doors; accept, drop or reject; never an accept from the uplink), the owner's own zones by interface name (home- or guest-like; VLAN bridges, a second guest network), roads by port or protocol (`marks` chain at prerouting/mangle setting `RoadMark` bits, O17) with a kill switch ("only wg0"), address lists typed or downloaded from an HTTPS address the owner names (checked line by line, interval sets), lists turned away both ways, rate-limited drop logging with a "Turned away lately" card from `journalctl -k`, and the IPv6 pinhole accept (`ct mark & 0x08000000`, door forwarding sets it). Nothing is concluded from unread rules (BD-05). Round 3: a road mark may name a device by its hardware address (`ether saddr`), which holds its IPv4 and IPv6 alike (NW3-08); the whole tailnet is left unmarked (NW3-18); turned-away lists also stop what the router itself sends (an `output` chain, NW3-19); the rest of RFC 6092's never-from-the-internet ranges, and IPsec to home IPv6 on by default (NW3-13); forwarded doors pass only from the uplink to home, guest and the owner's zones (WB3-09). The install's first guard (`wick-first-guard.service`, with a smaller fallback guard under it) loads a default-deny table before the network at every boot; the gatekeeper adopts it as its own, so on a router with wick installed it starts on (WB3-01, WB3-02; the recorded board has no first guard, so there it is still adopted off). Missing: offload.

### address-sharing

**Address sharing** · NAT, masquerade, SNAT · T3 (on by default) · built · impact high

- **Issue.** The internet gives the home one address. The router lets every device use it by rewriting the sender on the way out and the receiver on the way back.
- **DD-WRT today.** Implicit; Setup > Advanced Routing > Operating Mode (Gateway or Router); per-interface Masquerade in Setup > Networking > Port Setup; NAT / QoS > IP Forwarding (1:1 NAT); Security > VPN Passthrough [dd-routing] [dd-portsetup] [dd-fwdip] [dd-vpnpass].
- **OpenWrt today.** Firewall zone "Masquerading" and MSS clamping; Network > Firewall > NAT Rules; zone conntrack helpers [l-fw-views].
- **Ways.**

| Way | Linux mechanism | Needs | Trade-off | On board |
|---|---|---|---|---|
| NM shared-mode masquerade (now) | NM's rule for 10.77.0.0/24 | NM | nothing to write; one subnet; NM owns it | running |
| wick table | `masquerade` (changing uplink address) or `snat to` (fixed) in `srcnat`; MSS clamp `tcp option maxseg size set rt mtu` | nftables | per zone and per uplink (load balancing needs it); visible in the plan | yes |

- **Sections.** masquerade (on/off per zone toward the uplink) · snat (NAT rules) · one-to-one (1:1 NAT; later) · hairpin (reach a forwarded service by the public address from inside) · mss · helpers (VPN passthrough).
- **Settings.** share per zone; SNAT rules; hairpin on/off; MSS clamp on/off.
- **Parameters.** hairpin off (proposed; local names preferred, networking §10); MSS clamp on for the uplink (B-07); UDP mappings ≥ 120 s and TCP established ≥ 2 h 4 min (RFC 4787 REQ-5, RFC 5382; checked against kernel values, not set).
- **Impact.** High: turning sharing off cuts the internet for the whole home.
- **Security.** B-06, B-07, B-09, O-03 (source NAT matches the uplink traffic leaves by). IPsec ESP/IKE pass by default (RFC 6092 REC-21..24, networking §9); a PPTP helper is not planned (broken crypto).
- **Status.** Built: two ways, `nm-shared` (adopts and shows NetworkManager's masquerade; any change is refused with "NetworkManager does this") and `wick-table` (`table inet wick_nat`: masquerade per network, MSS clamping); masquerade section and the RFC 4787/5382 timer check. `wick-table` masquerades on every connection a default route leaves by, so failover to a second uplink is shared too (A41, NW-02). Batch 5: rewriting rules (static SNAT) and one-to-one addresses (1:1 NAT, dnat plus snat; every door of that device open, said on the page) in the wick-table way; "not known" instead of "nobody shares" when the rules cannot be read (BD-05). Missing: helpers (none needed for IPsec or WireGuard; PPTP not planned). Round 3: the two ways hand over (NW3-01, step 2 of the way out of shared mode): to `wick-table` in one plan while NetworkManager keeps sharing, and back only while NetworkManager still shares. While both tables share, whichever rule matches first does it. The packet-size fix does not depend on that (it is a forward chain of its own, ahead of NetworkManager's filter), but a rewriting rule or a one-to-one address is sure only once NetworkManager stops sharing (the routed home network). A one-to-one address never takes the router's uplink address, an address the pool only lends, or an address door forwarding forwards on (WB3-10); an outside address the uplink does not hold is said to need a routed block from the provider (NW3-21).

### door-forwarding

**Door forwarding** · port forwarding (DNAT), DMZ, UPnP IGD / NAT-PMP / PCP · T1 · built · impact high

- **Issue.** Sometimes someone outside must reach one device at home (a game server, a camera). The router puts up a sign: "visitors for door 8080, go to the console". Apps can ask for signs themselves, which is handy and risky.
- **DD-WRT today.** NAT / QoS > Port Forwarding, Port Range Forwarding, Port Triggering, UPnP, DMZ [dd-fwdspec] [dd-fwd] [dd-trig] [dd-upnp] [dd-dmz]; `upnpd` [dd-upnp-svc].
- **OpenWrt today.** Network > Firewall > Port Forwards [l-fw-views]; Services > UPnP IGD & PCP (miniupnpd) [a-upnp]; no DMZ or triggering page (parity-sources §5).
- **Ways.**

| Way | Linux mechanism | Needs | Trade-off | On board |
|---|---|---|---|---|
| By hand | nft `dnat to <device>:<port>` in `dstnat`; the gatekeeper accepts `ct status dnat` in forward | nftables | exact and visible; the device needs a fixed address | yes |
| Everything to one device (DMZ) | catch-all DNAT to one device, never the router's own ports | nftables | one setting; the device faces the whole internet | yes, with a warning |
| Apps ask | miniupnpd (UPnP IGD, NAT-PMP, PCP) on home interfaces only, `secure_mode`, ports ≥ 1024, leases | `apt install miniupnpd` (nftables build unverified) | consoles and calls just work; malware can open doors too | no |
| IPv6 doors | firewall allow to a stable IPv6 address (no NAT) | nftables, the ipv6 job | addresses change with the prefix | when IPv6 exists |

- **Sections.** forwards (single ports and ranges) · dmz · auto (UPnP/NAT-PMP/PCP; live mappings; remove all) · pinholes (IPv6) · not planned: triggering (it opens a door to whichever home device last sent on the trigger port, so any device at home could take it; door forwarding to one named device covers the job; LuCI dropped it; automatic doors, UPnP/NAT-PMP/PCP, are not planned either: corrected in round 3, NW3-23).
- **Settings.** forwards (name, protocol, outside port or range, inside device by fixed address, inside port, allowed sources); DMZ device; auto doors on/off and allowed ports.
- **Parameters.** auto doors off (A-07); allowed ports 1024–65535 (miniupnpd sample, networking §10); mapping lease at most 3600 s (proposed); 16 mappings per device (proposed; RFC 6887 §17.2 asks for a quota).
- **Impact.** High: every forward widens exposure.
- **Security.** A-05, A-07, B-04, B-05, E-07. Refuse forwards to the router's admin page, MCP and SSH; warn on 22, 80, 443; require address-pool › fixed. On the board the uplink is behind the hotel's NAT, so the page must say inbound cannot work and point to tunnel or hosting (networking §1, §10).
- **Status.** Built: one way, `table inet wick_doors` with forwards (single and ranges), dmz (minus the router's own doors), hairpin, and pinholes (IPv6 doors, batch 5: a `pinholes` chain at forward priority `filter - 10` sets `firewall::PINHOLE_MARK` on a new connection from the uplink to one device's global address and door; the gatekeeper accepts the mark, and the page reads from its running rules whether it does); double NAT is said plainly and points at the tunnel; targets must be fixed addresses, read from the address pool's files with `programs::dnsmasq::fixed_addresses` (A23, A33, NW-04); NetworkManager's shared table refusing new connections into `br-wick` is a problem on the board: every IPv4 door and the DMZ are refused on a home network in shared mode, and since round 3 the refusal points to the way out (Home network: the address pool, address sharing, then the routed way; NW3-01), which is planned on the simulated board but has not run on the board. auto (UPnP IGD, NAT-PMP, PCP) is now **not planned** (A-07: any home device could open a door to itself unasked). Missing: allowed sources per door.

### tunnel

**Tunnel** · VPN: WireGuard, Tailscale, OpenVPN · T2 · built · impact high

- **Issue.** A private, locked road through the public internet: to reach home from outside, or to send traffic out somewhere else, without anyone on the way reading it.
- **DD-WRT today.** Setup > Tunnels (WireGuard, EoIP, VXLAN; keys, peers, kill switch, PBR, split DNS, watchdog) [dd-eop]; Services > VPN (PPTP, OpenVPN server and client, SoftEther) [dd-pptp] [dd-mod-ovpn] [dd-mod-ovpncl] [dd-mod-softether]; Status > OpenVPN [dd-st-ovpn].
- **OpenWrt today.** Network > Interfaces, protocol "WireGuard VPN", and Status > WireGuard [l-wg]; VPN > OpenVPN (24.10, 25.12) [a-openvpn]; VPN > strongSwan, Libreswan, Cloudflare [l-menus-2410].
- **Ways.**

| Way | Linux mechanism | Needs | Trade-off | On board |
|---|---|---|---|---|
| WireGuard through NetworkManager | wick makes the keys (Curve25519, CSPRNG), writes a 0600 wg-quick-format file, `nmcli connection import type wireguard file <file>` (unverified on 1.46) | in-kernel WireGuard (since 5.6), NM | no extra package; keys never on a command line | yes; `wireguard-tools` absent and not needed |
| WireGuard through wg-quick | `wg-quick up` (table 51820, `suppress_prefixlength 0`, fwmark) | `apt install wireguard-tools` | standard tooling, full-tunnel routing built in; `wg show dump` prints private keys | no |
| Mesh VPN (Tailscale) | `tailscaled`; status, exit node, subnet routes (CLI flags unverified) | tailscale | no open port, NAT traversal; a third-party server decides which keys are trusted | yes, running |
| OpenVPN client | NM OpenVPN plugin | `openvpn`, `network-manager-openvpn` | works where UDP is blocked; slower | no (later) |
| IPsec | strongSwan | strongswan | company VPNs | not planned now |

- **Sections.** wireguard (interfaces, peers; a peer's config or QR shown once) · mesh-vpn · openvpn (later) · status (handshakes, bytes) · not planned: ipsec, pptp (broken crypto), softether, other (EoIP, GRE, VXLAN).
- **Settings.** role (home server for phones, or client to a provider); address; listen port; peers (name, public key, allowed addresses, endpoint, keepalive, pre-shared key); full or split; DNS through the tunnel; zone.
- **Parameters.** MTU 1420 (wg-quick: route MTU − 80); listen port 51820 (convention; no protocol default); keepalive 25 s behind NAT (proposed).
- **Impact.** High: a full tunnel on the router can cut remote admin and DNS.
- **Security.** J-01, J-02, J-03, J-04, J-05, F-04, F-06, F-07, N-04 (allowed addresses and remote subnets must not overlap each other, the home network or 100.64.0.0/10), B-10, A-05, K-03.
- **Status.** Built: two ways in `packages/router/src/jobs/tunnel/`: WireGuard through NetworkManager (one keyfile, mode 0600; private key from the kernel's random bytes via `od`, never shown; public key by X25519 in `keys.rs`, tested against RFC 7748) and Tailscale (`tailscale set`: exit node with LAN access, accept routes, routes offered). The two **hand over** (batch 5, O6): on the board, where Tailscale runs, choosing WireGuard under Way starts the tunnel while Tailscale keeps running; handing back takes `wg0` down and keeps its keys. **Pre-shared keys** (row 54): `psk` on an end, 32 random bytes kept only in the profile. **A phone's config** (row 58): `phone new 10.8.0.2/32` makes the phone's key pair and pre-shared key on the router; its wg-quick config waits in `/run/wick-tunnel/new-end.conf` (0600, memory only) and wickd shows it once, after the password, as text and an SVG QR code (`qrcode` crate), then removes it (J-01, C-12). Full tunnel behind its own switch; peers' ranges checked for overlap (J-02, N-04). A WireGuard tunnel is zoned by name in the gatekeeper and reaches home devices only when "Tunnel devices may reach home devices" is on (J-03); on the board NetworkManager's shared table still refuses new connections into `br-wick`, and the plan and the page say so (NW-01); since round 3 they point to the way out of shared mode (home-network, NW3-01). Round 3: choosing WireGuard while Tailscale runs is a real plan (WireGuard's fields drawn beside, a tunnel left off refused, Tailscale kept running), and a phone's config can be made after it on the simulated board (UI3-01); WireGuard can have a road map of its own (`route_table` 1 to 252, not 52: routes only there, never the router's default, no automatic default route), so a provider's end with `0.0.0.0/0` carries only what road rules send there (NW3-08); the page links to the kill switch (the gatekeeper's roads by port or protocol). Not yet: handshake times (needs `wg`). OpenVPN is not planned as a way (its card says why).

### traffic-shaping

**Traffic shaping** · QoS, SQM (CAKE, fq_codel, IFB) · T2 · built · impact high

- **Issue.** When a big download fills the line, a queue builds up in the provider's box and video calls stutter. The router sends just under the line speed and gives every conversation a small, fair turn.
- **DD-WRT today.** NAT / QoS > QoS (HTB/HFSC with fq_codel, cake, pie; priorities by service, interface, netmask, MAC, port; per-user limits) [dd-qos] [dd-qos-c].
- **OpenWrt today.** Network > SQM QoS (cake with `piece_of_cake.qos`, link-layer overhead) [a-sqm]; Network > QoS (qos-scripts) [a-qos]; Services > QoS over Nftables (24.10) [l-menus-2410].
- **Ways.**

| Way | Linux mechanism | Needs | Trade-off | On board |
|---|---|---|---|---|
| CAKE | `tc qdisc replace dev <uplink> root cake bandwidth <up> nat dual-srchost`; ingress via IFB + `mirred`, `cake … ingress dual-dsthost` | `sch_cake`, `ifb` modules (unverified on the board kernel) | best result, one qdisc | unverified |
| HTB + fq_codel | sqm-scripts `simple.qos` model: HTB rate limit, fq_codel leaves, IFB for ingress | `sch_htb`, `sch_fq_codel` (fq_codel seen on `end0`), `ifb` (unverified) | widely available; more knobs, a little less fair | likely |
| No shaping (now) | default `fq_codel` | — | free; the provider's box keeps the queue | running |

- **Sections.** line (download and upload rates, link type) · queue (which way) · per-device (fair share per device) · priorities (DSCP tins; T3) · measure (→ diagnostics › speed).
- **Settings.** on/off; rates; link type (Ethernet, PPPoE, DOCSIS, DSL ATM/PTM); per-device fairness.
- **Parameters.** rates: no default (must be below the measured line rate; margin unverified, networking §12); overhead per link type, 0 for plain Ethernet; `wash` on ingress; `ack-filter` off (proposed); CoDel target 5 ms, interval 100 ms (RFC 8289).
- **Impact.** Planned as low (a too-low rate slows everything but cuts nobody off); built as high: the declaration rates every `tc` command high, because a redirect or a rate that went wrong would stop the internet for every device (Status).
- **Security.** O-06 (validate rates; refuse rather than apply half when a module is missing), M-08, L-09. Re-apply when the uplink device is re-created (PPPoE). The board's uplink is Wi-Fi with a varying rate.
- **Status.** Built: `jobs/traffic_shaping/`, ways `cake` and `htb-fq-codel`, adopted by whether `modinfo` finds `sch_cake`; ingress through `wick-ifb`. Impact raised to high: the declaration rates every `tc` command high (a redirect or a rate that went wrong would stop the internet for every device). Sections built: line, queue, and (batch 5) per-device and priorities: `table inet wick_shaping` holds a policer per device and direction (row 70, LuCI nft-qos's model) and DSCP marks by device or door (row 71: ef, af41, cs1; no packet mark); the CAKE way's own "Priority classes" (diffserv4 for a fresh start, CAKE's default three for settings kept before); the HTB way refuses marks (one queue). Queues live in the kernel, so after a restart `wickd apply-kept --stage after-network` plans them again from kept settings (A29). The board's modules were not recorded, so the simulated board plans nothing. Round 3: CAKE and HTB hand over in one plan, and each way claims the job only from its own queue (CD3-09); on an Ethernet line an overhead left at 0 is sent to CAKE as 38 bytes, its `ethernet` preset (NW3-17); the page says priority labels sort uploads only.

### load-balancing

**Load balancing** · multi-WAN failover and per-flow sharing (mwan3 model) · T3 · built · impact high

- **Issue.** With two roads to the internet, the router can keep one as a spare or share the work, and stop using a road that has failed.
- **DD-WRT today.** No multi-WAN page; only PPPoE Dual/MLPPP, bonding, and a VPN "Failover Member" [dd-ddwrt-c] [dd-eop] (parity-sources §5).
- **OpenWrt today.** Network > MultiWAN Manager (Globals, Interface, Member, Policy, Rule, Notify); Status > MultiWAN Manager [a-mwan3].
- **Ways.**

| Way | Linux mechanism | Needs | Trade-off | On board |
|---|---|---|---|---|
| Failover by metric | each uplink keeps its own default route and metric; health-checks raise or remove a failed one | NM / iproute2, health-checks | simple; no sharing | yes |
| Per-flow sharing (mwan3 model) | per-uplink tables, `ip rule fwmark`, nft `ct mark` save/restore, weighted choice per new flow, sticky rules | iproute2, nftables | uses both; each conversation stays on one road | yes |
| ECMP nexthop groups | `ip nexthop … group … type resilient`, `fib_multipath_hash_policy=1` | iproute2 6.1, kernel 6.8 (resilient groups unverified) | kernel-only; no health check of its own | unverified |

- **Sections.** uplinks (members, weight, metric) · policy (failover or share; last resort) · rules (which traffic uses which policy; sticky) · status.
- **Settings.** uplinks in the mix; mode; weights; rules; clear NAT state on failover.
- **Parameters.** sticky timeout 600 s and last resort `unreachable` (mwan3 defaults, networking §13); IPv6 failover only (proposed, networking §13); metered links never shared by default.
- **Impact.** High.
- **Security.** O-02, O-03, I-05 (`rp_filter` loose), K-03. The board has four possible uplinks (hotel Wi-Fi up; `end0` and `enx…` without cable; a Tailscale exit node), one up today.
- **Status.** Built: one way, route costs through NetworkManager (`packages/router/src/jobs/load_balancing/`): failover by metric, per-flow sharing (weighted multipath, layer-4 hash) as an advanced switch, never per packet; its own internet check per uplink (off until turned on). It reads the health checks' results file as typed verdicts (A23, CD-07): an uplink whose bound checks all say down is put after the working ones and left out of a shared road in the next plan, which the owner applies; nothing is taken out without the owner (architecture O19, NW-10). With two or more uplinks, each gets its own routing table and source rule, so replies leave by the line they came in on (NW-09). Batch 5: traffic by its kind on one uplink is the gatekeeper's road marks plus a road rule into the uplink's own table (the page names each table); unread device lists, routes or health results are "not known", never "none" (BD-05). Round 3 (NW3-10): arrival marks. Its own table `inet wick_balance` gives a new conversation that arrives through a listed uplink that uplink's number in its connection mark (bits `0xf0000000`), every packet of it from inside carries the number, and one `fwmark` rule per uplink (9009, 9010 and on) sends it to that uplink's table, so replies to a door forwarded on a spare uplink leave by that uplink; to verify on the board. Not yet: sticky timeouts, IPv6 costs; taking a dead uplink out without the owner stays O19.

### health-checks

**Health checks** · connectivity and service monitoring, watchdog (mwan3track, watchcat) · T3 · built (watching; recovery not built) · impact high (which checks run decides where the router sends tests every few seconds)

- **Issue.** The router keeps asking "are you OK?" of the internet and of home services, decides calmly when something is really down, and can try a fix (restart the uplink) without falling into a loop.
- **DD-WRT today.** Administration > Keep Alive (Connection/WDS Watchdog, Proxy Watchdog); the OpenVPN client watchdog; Security > Connection Warning Notifier [dd-alive] [dd-mod-wdswd] [dd-mod-proxywd] [dd-mod-notifier].
- **OpenWrt today.** Services > Watchcat [a-watchcat]; mwan3 interface tracking [a-mwan3].
- **Ways.**

| Way | Linux mechanism | Needs | Trade-off | On board |
|---|---|---|---|---|
| Native probes | Rust: ICMP datagram socket, TCP connect, HTTP status and body, DNS query to a chosen server; each bound to its uplink (`SO_BINDTODEVICE` or a mark); verdict from core `UpDownRule` | `CAP_NET_RAW` or `ping_group_range` (unverified on board) | no child processes; exact timing | yes |
| Program probes | `ping -I <if>`, `curl --interface <if>`, bounded | iputils-ping, curl (unverified on board) | less code; spawns and parses text | likely |

- **Sections.** checks (what, how, how often, from which uplink) · recovery (restart the uplink, reboot; capped) · history (per check: time, result, delay; availability, p50/p95) · notify (later).
- **Settings.** checks; thresholds; recovery action and its caps.
- **Parameters.** interval 10 s, timeout 4 s (mwan3track); down after 3 failures, up after 2 successes (`DOWN_AFTER`, `UP_AFTER` in `core/src/health.rs`); at most 2 recovery actions per hour with exponential back-off (proposed); never reboot because the upstream is down (networking §14); ±10 % jitter (proposed).
- **Impact.** High: choosing which checks run decides where the router sends tests every few seconds (those places learn its address). Recovery actions, when built, would be high too.
- **Security.** O-01, L-03, L-04, K-03 (probe targets are third parties and configurable), D-07 (an agent cannot switch on reboot-recovery without a human).
- **Status.** Built. One way, native probes: TCP, HTTP and DNS probes done by the machine itself (`Look::Probe`, `packages/router/src/probe.rs`), `ping [-I <uplink>]` and `systemctl show -p ActiveState`; core's up/down rule with every threshold a parameter; a server health tick that only sleeps between rounds; a history ring per check; the results file `/var/lib/wick/health/state.json` for load balancing (A23). Each probe has one deadline for the whole test (A52, WB2-19); results are written as the typed `Verdict` that load balancing reads (CD-07). Recovery actions and notices are later; TCP/HTTP/DNS probes are not bound to an uplink (no `SO_BINDTODEVICE` without `unsafe`); no HTTPS probe (the router package has no TLS library; the probes speak plain HTTP).
- **Monitor (A148, swarm monitor, 2026-12-01).** The history section is built: every answer time for the last hour and one p99 a minute for the last day (`core::history`), p50/p95/p99, the slowest and the missed count per check on this page and the Status page; outages, slowdowns and speed drops (the uplink's signal and link rate from its own metrics, never traffic) with start and end, journaled, on a timeline (`server/src/pictures.rs`); the auto check (`packages/router/src/monitoring.rs`): one fixed read-only list, started by the monitor on a drop, by the owner's button, by `wickd check` (exit 0/1/2) and by the MCP tool `check` (read scope). Beyond DD-WRT's Keep Alive and OpenWrt's watchcat, which act but keep no percentiles (closest: SmokePing's latency spread, not shipped by either). Recovery stays the owner's (O19).

### hosting

**Hosting** · dynamic DNS, ACME certificates, reverse proxy, inbound tunnels · T2 (public name) / T3 (rest) · built · impact high

- **Issue.** A service at home (photos, a game server) needs a name, and maybe a safe way to be reached from outside. The router keeps a public name pointing home, and never puts its own settings page on the internet.
- **DD-WRT today.** Setup > DDNS (inadyn) [dd-ddns] [dd-ddns-svc]; Services > Services > Lighttpd [dd-mod-lighttpd].
- **OpenWrt today.** Services > Dynamic DNS (ddns-scripts) [a-ddns]; Services > ACME certificates [a-acme]; Services > uHTTPd [a-uhttpd]; frp, Reverse proxy (xfrpc), NATMap; VPN > Cloudflare Zero Trust Tunnel [l-menus-2410].
- **Ways.**

| Way | Linux mechanism | Needs | Trade-off | On board |
|---|---|---|---|---|
| Public name over HTTPS (dynamic DNS) | wick calls the provider's HTTPS update API when the uplink address changes | outbound HTTPS | most providers; proprietary APIs | yes |
| DNS UPDATE with TSIG | RFC 2136 update signed with HMAC-SHA256 (RFC 8945) | a DNS server that accepts it | standard | yes (later) |
| Through the mesh VPN | Tailscale serve/funnel (vendor feature, unverified) | tailscale | no inbound port; a third party relays | yes |
| Reverse proxy with certificates | Caddy or nginx; ACME `dns-01` | `apt install caddy` or nginx (unverified) | TLS and many names; one more listener to keep safe | no (later) |
| Forward + public name | door-forwarding + dynamic DNS | a public address | the classic way | not on this uplink (hotel NAT) |

- **Sections.** local-names (→ name-lookup › local-names) · public-name · certificates · reverse-proxy · reach-from-outside (forward vs tunnel vs mesh VPN, compared) · not planned: web-server (a general web server on the router).
- **Settings.** services (name, inside device and port, who may reach it); dynamic DNS provider, hostname, token (secret); certificate provider and DNS token (secret).
- **Parameters.** check the address every 300 s (proposed); update only on change, with back-off (O-07); forced refresh 72 h (ddns-scripts default, unverified).
- **Impact.** High: publishing a service widens exposure.
- **Security.** O-07, O-08, A-01 (never publish admin or MCP), F-04, F-06, F-07, K-03. Public certificates publish names to Certificate Transparency logs (networking §15).
- **Status.** Built: `jobs/hosting/`, one way `nm-dnsmasq-curl`. Service names in the shared hosts folder (A24, low impact); public name over HTTPS (DuckDNS, deSEC, any dyndns2 server, an own HTTPS update address; an IPv6 record over IPv6) with the token only in a 0600 curl config (`curl --disable --config`), high impact. Reach-from-outside compares door forwarding and tunnel ("needs door-forwarding", "needs tunnel", A23) and detects double NAT and Tailscale. An update repeats as a schedules line (the page links the Schedules page). A service name that wickd's own pages answer to is refused, as name lookup refuses it (K-4, A43). Not yet: certificates, reverse-proxy, RFC 2136 updates. Not run on the board.

### devices

**Devices** · connected clients: DHCP leases, neighbour table, Wi-Fi stations · T1 · built · impact low

- **Issue.** "Who is here?" The router lists each device, how it is connected and how strong its Wi-Fi is, and lets the owner name it, wake it, or send it off the Wi-Fi.
- **DD-WRT today.** Status > LAN (Active Clients, DHCP Clients), Status > Wireless (nodes) [dd-st-lan] [dd-st-wl]; Administration > WOL [dd-wol].
- **OpenWrt today.** Status > Overview (DHCP leases, associated stations) [l-status-include]; Services > Wake on LAN [a-wol]; Station History (master) [l-tree-master].
- **Ways.**

| Way | Linux mechanism | Needs | Trade-off | On board |
|---|---|---|---|---|
| Leases + neighbours + stations | dnsmasq lease file, `ip -j neigh`, `iw dev <if> station dump` | dnsmasq, iproute2, iw | passive; `iw` output is declared unstable (networking §0.3) | yes (readers written) |
| hostapd control socket | `hostapd_cli -i <if> all_sta`, `deauthenticate <mac>` | hostapd_cli (unverified on board) | richer station data; kick | likely |
| nl80211 netlink | `NL80211_CMD_GET_STATION` from Rust | a netlink crate | stable interface, no text parsing | yes (later) |

  Wake has two ways: wick sends the magic packet itself (UDP broadcast on the home bridge; on board), or etherwake/wakeonlan (not on board, unverified).
- **Sections.** list · details (signal, rates, connected time) · names (owner labels) · kick · wake · map (uplink → router → bridge → radios and ports → devices) · history (later).
- **Settings.** device names; "known" flag; signal cut-offs.
- **Parameters.** weak below −70 dBm, poor below −80 dBm (proposed); gone after 300 s inactive (proposed).
- **Impact.** Low: a kicked device rejoins; blocking lives in wireless-network › who-may-join and access-rules.
- **Security.** C-07, D-09, D-10 (the device list is personal data in MCP output), K-01, K-04, H-07. No active address sweeps (networking §16).
- **Status.** Built: one way (`packages/router/src/jobs/devices/`): neighbour table, Wi-Fi stations and leases joined per device; sections list and details; wake (Wake-on-LAN, batch 5, row 86): a Wake button per device fills a request field; the plan runs `wickd wake <MAC> <broadcast>`, and wickd sends the magic packet itself (no WoL program on the board), low impact, never on a look.

### usage

**Usage** · bandwidth accounting per link and per device · T2 · built (history by month in batch 5) · impact low for link counters; high for the per-device counting table (it loads into the firewall's forward path)

- **Issue.** "Who used all the internet?" The router counts bytes per link and per device, by day and by month.
- **DD-WRT today.** Status > Bandwidth (live), Status > WAN > Traffic by Month; Services > WAN Traffic Counter (ttraff), Bandwidth Monitoring (rstats); no per-device page [dd-st-bw] [dd-st-inet] [dd-mod-ttraff] [dd-mod-rstats].
- **OpenWrt today.** Status > Realtime Graphs; Services > Bandwidth Monitor (nlbwmon); Status > Traffic Monitor (vnstat2); Statistics (collectd) [l-status-2410] [a-nlbwmon] [a-vnstat2] [a-statistics].
- **Ways.**

| Way | Linux mechanism | Needs | Trade-off | On board |
|---|---|---|---|---|
| Link counters | `ip -j -s link`, `/proc/net/dev` | iproute2 | free; per link only | yes (fixtures) |
| Per-device counters | wick nft table: a set keyed by device address with counters (or one rule per device) in forward | nftables; `CAP_NET_ADMIN` to read | no new package (architecture O4 leaning); IPv6 privacy addresses joined through neighbours | yes |
| Connection accounting (nlbwmon model) | `nf_conntrack_acct=1`, conntrack dumps over netlink from Rust | netlink; the `conntrack` tool is absent | per device and per protocol; polling costs CPU | yes (later) |

- **Sections.** now (live rate per link) · per-device · history (per link, per month) · connections (count against the limit; later) · not planned: export (flow export, SNMP).
- **Settings.** period start day; retention; per-device counting on/off; which networks count.
- **Parameters.** refresh 30 s; write to disk every 24 h; keep 10 periods; monthly periods (nlbwmon defaults, networking §17).
- **Impact.** Planned as low. Built: the link counters change nothing; the per-device counting table is rated high, because loading it touches the firewall's forward path and resets every count.
- **Security.** K-01, K-02, K-04, K-05, D-10 (consent before MCP returns usage), L-05.
- **Status.** Built: two ways, `nft-counters` (connection counters plus per-device counters in `table inet wick_usage`, joined by MAC through the neighbour table) and `link-counters` (`ip -j -s link` only). Sections now and per-device. Per-device counters count after the firewall's filter (`filter + 10`), so packets the firewall drops are not counted (NW-12). Batch 5 (2026-12-01): traffic by month per connection (row 91: `wickd usage-snapshot <months>` adds `/proc/net/dev` to `/var/lib/wick/usage/history`, usually from a nightly timetable line the page suggests; "Months of history kept", 13), the connection table (row 92: fill and limit always, the list from `/proc/net/nf_conntrack` only when the owner turns it on), and live graphs (row 96: wickd's `/graphs`, SVG, reloads itself). Round 3: the two ways hand over (the per-device counters' stop removes the counting table, undone by loading it again; their start needs "Count each device"), tested on the simulated board both ways; turning the connection list on is high impact, because it is personal data (WB3-08); the graphs' pace is a parameter, 2 to 20 s, and can be paused (UI3-09). Not built: a period that starts on a chosen day, per-application flows. Consent before an agent sees per-device usage or the device list (D-10, K-1): only tokens in `people_tokens`.

### schedules

**Schedules** · timed actions (cron, radio off-hours, scheduled reboot) · T2 (scheduled reboot) / T3 (rest) · built · impact high

- **Issue.** Some things should happen by the clock: Wi-Fi off at night, a reboot on Sunday at 4, a device off the internet at bedtime.
- **DD-WRT today.** Administration > Management > Cron; Administration > Keep Alive > Schedule Reboot; Radio Time Restrictions [dd-base] [dd-mod-sched] [dd-wladv].
- **OpenWrt today.** System > Scheduled Tasks (crontab); Services > wifischedule; Services > Watchcat periodic reboot [l-system-2410] [a-wifischedule] [a-watchcat].
- **Ways.**

| Way | Linux mechanism | Needs | Trade-off | On board |
|---|---|---|---|---|
| systemd timers | wick writes `wick-<name>.timer` + `.service` that ask wickd to run a plan approved when the entry was made | systemd 255 | survives wickd restarts; one unit pair per entry | yes |
| wickd's own clock | in-process timetable | — | simplest; nothing happens while wickd is down | yes |
| Kernel time match | nft `meta day` / `meta hour` inside a rule (used by access-rules for each rule's hours) | nftables (kernel support unverified) | no process at all; firewall rules only | yes |

- **Sections.** timetable · wifi-off · reboot · device-bedtime (→ access-rules: each rule's days and hours).
- **Settings.** entries: what (Wi-Fi off/on, reboot, rule on/off), days, times; time zone from system.
- **Parameters.** nothing runs while the clock is unsynced (proposed; the board has no RTC).
- **Impact.** High: Wi-Fi off and reboot cut access.
- **Security.** N-08 (daylight-saving and time arithmetic), L-08, O-09, D-07 (a timed high-impact action is approved by a human when made), P-01 (no raw crontab lines).
- **Status.** Built, two ways: systemd timers (`wick-schedule-<name>.timer`, a due note wickd picks up) and wickd's own clock. Each line's plan is approved when the owner keeps the timetable; at its time wickd proposes it through the same lifecycle and runs it only within the approved commands and impact, with the clock synced, then keeps it; otherwise nothing runs and the owner is told (`server/src/schedule.rs`). An approval binds each file a line will write by a hash of its content (A49). "Wi-Fi off" drives the wireless network's "Wi-Fi on" switch. The kernel time-match way is not built.

### access-rules

**Access rules** · per-device internet restrictions: block, allowed hours, sites (parental controls) · T2 · built (sites for one device in batch 5) · impact high

- **Issue.** A family wants a child's tablet off the internet at bedtime, or kept away from some sites, without touching the tablet.
- **DD-WRT today.** Access Restrictions > WAN Access (policies, clients, days, time, blocked services, URL and keyword blocking, country) [dd-filters].
- **OpenWrt today.** Network > Firewall > Traffic Rules > Time Restrictions [l-fw-views]; no per-device site page (parity-sources §5).
- **Ways.**

| Way | Linux mechanism | Needs | Trade-off | On board |
|---|---|---|---|---|
| Device rules with time windows | wick nft table in forward: device MAC and addresses (IPv4 and IPv6), `meta day` / `meta hour`, drop or reject | nftables (time matching on 6.8: unverified) | enforced by the kernel even if wickd stops; a MAC change escapes it | yes |
| Sites by name | dnsmasq `nftset=/name/…` fills an nft set with the addresses it resolved; the device's rule drops that set | dnsmasq ≥ 2.87 (2.90 on board; built with nftset: unverified) | follows names without breaking encryption; misses encrypted DNS and shared CDNs | unverified |
| Keep off the Wi-Fi | hostapd deny list (wireless-network › who-may-join) | hostapd | cannot join at all | yes |

- **Sections.** block-device · hours (built inside block-device: each rule carries its days and hours) · sites · services (ports and protocols) · not planned: keyword and URL (HTTPS hides them), country (→ blocklist › ip-sets, later).
- **Settings.** rules (devices, block or allow, days, hours, sites, services); pause.
- **Parameters.** none of its own; the router's offset from UTC is read with `date +%z` (A34).
- **Impact.** High: a rule can cut off the admin's own device (the plan checks the admin's address, E-07).
- **Security.** O-09, K-04, N-08, A-05, E-07. The page states the bypasses (MAC change, the device's own DNS, another SSID).
- **Status.** Built: one way, `table inet wick_access`: block-device with each rule's days and hours (`ether saddr` with `meta day`/`meta hour`; waits for a set clock; the plan names the owner's own device). The windows are written for the clocks the kernel uses: `meta hour` is UTC and `meta day` follows the kernel's day clock, so each window is cut at every midnight of those clocks and the router's own (A34, NW-03); after a daylight-saving change the rules are an hour off until applied again, and the plan says so. Batch 5: sites kept from one device (this job's own dnsmasq drop-in `wick-access.conf` with `nftset=` lines filling timeout sets in `wick_access`; the limits are on the page: encrypted DNS on the device, shared CDN addresses, only after a lookup), and the page says when daylight saving made the windows an hour off (the file records its offset). Blocking a service by its port for one device is the gatekeeper's forward rules (batch 5); pausing a device is the Devices page's button. Missing here: nothing of the job's own issue.

### diagnostics

**Diagnostics** · ping, traceroute, DNS lookup, speed test, network doctor · T2 · built · impact low

- **Issue.** When "the internet is broken", find where: the cable, the router, the provider, the phone book, or the far end.
- **DD-WRT today.** No point-and-click page; Administration > Commands is a shell [dd-diag]; Status > WAN > Speedtest, Services > SpeedChecker [dd-st-inet] [dd-speedchecker].
- **OpenWrt today.** Network > Diagnostics (ping, traceroute, nslookup, arp-scan) [l-v-diag]; LibreSpeed (master) [l-tree-master]; MultiWAN Manager > Diagnostics [a-mwan3].
- **Ways.**

| Way | Linux mechanism | Needs | Trade-off | On board |
|---|---|---|---|---|
| Run tools | `ping -c N -W T -- <target>`, `tracepath`, `resolvectl query` (argv, `--` before targets) | iputils (unverified), systemd-resolved | familiar output | likely |
| Native | Rust ICMP and DNS clients shared with health-checks | — | exact limits, no parsing | yes |
| Network doctor | a fixed ladder: link up → address → gateway answers → DNS answers → sign-in page → MTU → double NAT/CGNAT → IPv6 → delay under load; explains the first failing rung | facts from uplink, home-network, name-lookup | no old UI has it | yes, after batch 2 |
| Speed test | against a server the owner picks (LibreSpeed-style) | outbound HTTPS | measures the line for traffic-shaping; the server learns your address | later |

- **Sections.** ping · trace · lookup · doctor · speed · not planned: shell, arp-scan (active sweeps), packet capture.
- **Settings.** none stored (inputs per run); speed-test server.
- **Parameters.** at most 10 pings, 30 hops, 30 s per run, one run at a time per session (L-04; values proposed).
- **Impact.** Low.
- **Security.** L-04, P-01, P-02 (a target like `-f` never becomes a flag), D-11 (no broadcast or multicast targets), C-07, K-03.
- **Status.** Built: `jobs/diagnostics/`, one way `tools` that declares no change. Network doctor (access point, default route, double NAT, resolver and one lookup, NetworkManager's connectivity check incl. portal) and ping, tracepath, lookup as declared looks with the target after `--`. Sections built: ping, trace, lookup, doctor; not yet: speed. Choosing a tool is a plan with no steps, so it may be kept in observe mode too (A28); the chosen tool then runs on each look of the page while a tool and target are saved (architecture O20: a one-time "Run now" needs a request kind core does not have). The doctor runs in both modes.

### system

**System** · hostname, time and NTP, status, logs, reboot, look · T1 (status, reboot) / T2 (name, clock, logs) · built · impact high for reboot and clock, low for the rest

- **Issue.** The router's own housekeeping: its name, the time, how it is feeling, what happened, and turning it off and on again.
- **DD-WRT today.** Setup > Basic Setup (Router Name, Hostname, NTP client); Status > Router, Syslog, Crashlog; Services > System Log, Hardware Monitoring, Chronyd; Administration > Management (language, styles, units) [dd-index] [dd-st-router] [dd-syslog] [dd-crashlog] [dd-mod-syslog] [dd-mod-hwmon] [dd-mod-chrony] [dd-mgmt].
- **OpenWrt today.** System > System (hostname, time zone, NTP client and server, logging, language and style); Status > Overview, System Log, Kernel Log, Processes, Realtime Graphs > Load; System > Reboot [l-v-system] [l-status-2410] [l-system-2410].
- **Ways.**

| Way | Linux mechanism | Needs | Trade-off | On board |
|---|---|---|---|---|
| systemd tools (now) | `hostnamectl`, `timedatectl`, a systemd-timesyncd drop-in, `journalctl -o json`, `systemctl reboot`, `/proc`, `/sys/class/thermal` | systemd 255 | what Ubuntu already runs | yes |
| Serve time to the home | chrony | `apt install chrony` | devices get time even when the internet is down | no (later) |
| Send logs elsewhere | rsyslog or systemd-journal-upload | (unverified on board) | a copy off the box | later |

- **Sections.** status (uptime, load, memory, temperature, versions, services per interface) · name · clock · logs (system, kernel, wick's journal of changes) · reboot · processes (read-only; T3) · look (layout, theme, language).
- **Settings.** hostname; description; time zone; NTP servers; log level; layout; theme.
- **Parameters.** status refresh 5 s (proposed); 500 log lines per view (proposed).
- **Impact.** High for reboot and clock changes (a clock jump breaks DNSSEC, TLS and schedules); low for the rest.
- **Security.** O-04, O-05, A-09 (nothing before login: DD-WRT's "Sys Info" page is not reproduced), L-08, K-01, D-07.
- **Status.** Built, way `systemd`: status, name, clock with the no-battery-clock warning, time zone and NTP, system log (tail only), wickd's journal with the chain check (E-10), restart (a transient field in the form, high impact; a button of its own waits for O20). The clock card lists every time zone of the router's own region from `timedatectl list-timezones` (the field stays text, checked against that list). Batch 5: remote syslog (row 94: one rsyslog `omfwd` drop-in, `rsyslogd -N1`, restart; high impact; the helper refuses any other rsyslog content); `wickd --version` on the status card (BD-07). Serving the time is the new time-server job (row 84). Processes, temperature and the pages' language are later.

### time-server

**Time server** · NTP server for the home network (chrony; RFC 5905) · T2 · built (batch 5; needs chrony, not on the board) · impact high

- **Issue.** Devices need the right time; asking the router keeps every question at home and gives the time to devices that may not reach the internet.
- **DD-WRT today.** Services > Chronyd [dd-mod-chrony]. **OpenWrt today.** System > System > Time Synchronization ("Provide NTP server"); Services > Chrony [l-system-2410].
- **Ways.** `chrony`: `/etc/chrony/conf.d/wick-serve.conf` with one `allow <subnet>` per named home network (never the uplink or link-local), `systemctl restart chrony.service`; needs `apt install chrony` (it replaces systemd-timesyncd). Never chrony's `local` directive: a board without a battery clock must not serve 1970.
- **Status.** Built (row 84). Round 3 (NW3-05): the network's name is a comment line of its own above each `allow` line (chrony takes comments only at the start of a line), and wick reads the file back the way chronyd does, so the address pool adds DHCP option 42 pointing at the router while it serves that network; an older file, with the comment after the subnet, is written again. UDP 123 from home is the gatekeeper's. To confirm on the board once chrony is installed.

### board

**This board** · hardware inventory: device tree or DMI identity, nl80211 radio capabilities (bands, widths, antenna masks, interface combinations), Ethernet ports, LEDs, thermal zones · T1 · built · no impact (it changes nothing)

- **Issue.** Every page and plan must know the real board's limits: what it is, its radios and antennas, its ports, and how warm it runs. Some facts no chip reports (an antenna printed on the board, a port behind USB 2.0).
- **DD-WRT today.** Status > Router shows the router model, CPU and temperatures [dd-st-router] (exact words unverified). **OpenWrt today.** Status > Overview, "System": Model and Architecture [l-status-2410].
- **Ways.** `kernel-files`: `/proc/device-tree/{model,compatible}`, `/sys/class/dmi/id/`, `iw phy`, `iw dev`, `ip -j link`, `/sys/class/{net,ieee80211,leds,thermal}/`, `config.txt` (read only). Needs nothing; without `iw` the radios say why they are not known.
- **Status.** Built by the swarm board member (`docs/judging/swarm-board.md`): the shared module `packages/router/src/board/` (any job may use it, A23, A33), known boards in `board/profiles.rs` (Raspberry Pi 5, 4, 400, CM4, CM5, 3B+, Zero 2 W, with sources), a CM4/CM5's antenna read from `config.txt`, eleven metrics. In the layouts: a part of Status › Router (tabs), of Status › Overview (sidebar), and its own item in the simple layout. Raspberry Pi out of the box: `docs/boards/raspberry-pi.md`. Not yet: a port's top speed on an unknown board (ethtool), Wi-Fi 7 widths.

### guest-network

**Guest network** · isolated SSID on its own subnet and zone · T2 · built across four jobs (the wall here; the guest Wi-Fi name in wireless-network; the bridge and pool from home-network and address-pool; its zone in the gatekeeper; all batch 5) · impact high

- **Issue.** Visitors need the internet, but should not see the family's computers, printers or the router's settings.
- **DD-WRT today.** Composed: a virtual interface in Wireless > Basic Settings set Unbridged with Net Isolation, plus Setup > Networking (bridges, multiple DHCP) [dd-wlbasic] [dd-portsetup] [dd-mdhcp]. No single page.
- **OpenWrt today.** Composed: a new interface, an SSID, a firewall zone, a DHCP pool; "Isolate Clients" [l-v-interfaces] [l-v-wireless]. No single page (parity-sources §5).
- **Ways.**

| Way | Linux mechanism | Needs | Trade-off | On board |
|---|---|---|---|---|
| Own network | a second name on the radio (wireless-network › networks, `ap_isolate=1`) on its own bridge `br-guest` (NM shared profile) and subnet; zone "guest": internet only, DHCP and DNS from the router, nothing else | NM, hostapd, nftables; the radio must allow two access points (`iw phy` combinations: the board's lists `#{ AP } <= 16`) | real separation; one more subnet | radio allows it; bridge and pool not yet |
| Isolated ports on the home bridge | `bridge link set dev <if> isolated on` + bridge-family nft rules | iproute2, nftables | no new subnet; weaker (same addresses, same DHCP) | yes (T3) |
| Guest VLAN for wired guests | a VLAN on a home port | VLAN support | wired guests | later |

- **Sections.** network (name, password, subnet) · isolation · limits (guest bandwidth → traffic-shaping) · not planned now: portal (captive sign-in page).
- **Settings.** on/off; name; password; security; subnet; guests see each other (off).
- **Parameters.** subnet 10.78.0.0/24 (proposed, overlap-checked); lease 1 h (proposed; guests come and go, networking §5).
- **Impact.** High: wrong isolation exposes the home.
- **Security.** A-06, G-07, A-01, A-08, B-10, K-04; H-10 only if a portal is ever built.
- **Status.** Built (with the parts other jobs make, A26): the isolation part, `table inet wick_guest` (input DHCP/DHCPv6/DNS/ICMP only; forward to the uplink only, never to private, shared, link-local or ULA destinations; BCP 38 on the guest range), with the guest range checked against every other network. The page shows each part as there or missing, read from the machine, with the page that makes it: the `br-guest` bridge (Home network), its pool (Address pool: NetworkManager's shared table or `wick-dnsmasq@br-guest.service`), the guest SSID with `ap_isolate` (Wireless network, built in batch 5: on the air only while this wall is loaded), and "needs gatekeeper" when its table does not know `br-guest`. Taking the wall down is refused while a guest Wi-Fi is in the bridge. Round 3: forced DNS covers the guest network (NW3-09); a name-lookup or wildcard-blocklist change restarts the guest's dnsmasq too (NW3-11); guests can still look up the home's local names (NetworkManager gives every shared dnsmasq one folder), which the page says, and the wall still drops every connection to them; IPv6 is not offered while the guest network is shared (NW3-03). Missing: limits (traffic-shaping), the parts other jobs own (A26).

### ipv6

**Next-generation addresses** · IPv6: router advertisements, SLAAC, DHCPv6, prefix delegation, ULA · T2 · built · impact high

- **Issue.** The newer, much longer addresses. The provider hands the router a block; the router announces a piece of it to each home network so devices make their own addresses, and keeps the door shut to strangers exactly as for old addresses.
- **DD-WRT today.** Setup > IPv6 (type, prefix, DHCPv6 client and server, radvd, tunnel endpoint); Services > Dnsmasq IPv6 [dd-ipv6] [dd-mod-dhcpd].
- **OpenWrt today.** Network > Interfaces (DHCPv6 client, delegate prefixes, assignment length, IPv6 Settings and RA tabs; ULA prefix in Global network options) [l-v-interfaces]; odhcpd, odhcp6c.
- **Ways.**

| Way | Linux mechanism | Needs | Trade-off | On board |
|---|---|---|---|---|
| NM shared IPv6 | `ipv6.method shared` on the home profile: NM asks the uplink for a prefix and announces a /64 (details unverified) | NM 1.46 | one setting; NM's choices | yes (no upstream IPv6 today) |
| dnsmasq announcements | `enable-ra`, `dhcp-range=::,constructor:br-wick,ra-stateless` | dnsmasq (NM's or wick's) | DNS inside the announcement; stateless DHCPv6 | unverified (drop-in) |
| Local IPv6 only (ULA) | a stable random `fd…::/48`, a /64 per network, announcements with router lifetime 0 while there is no upstream | either above | local names and rules work over IPv6 without an upstream | yes |
| systemd-networkd or radvd | `IPv6SendRA=`, `DHCPPrefixDelegation=`, or radvd | — | a second link owner | not planned while NM owns links |

- **Sections.** uplink-v6 (SLAAC or DHCPv6, prefix size to ask for, persistent DUID) · lan-v6 (announcements, SLAAC or stateless DHCPv6, DNS in announcements) · ula · pinholes (→ door-forwarding › pinholes) · not planned: tunnels (6in4, 6rd, DS-Lite, MAP).
- **Settings.** on/off; uplink mode; prefix size to ask for; home mode; ULA prefix (made once).
- **Parameters.** announced preferred lifetime ≤ 2700 s, valid ≤ 5400 s (RFC 9096); ask for a /56 (proposed; RFC 7084 WPD-2 "one /64 per network"); `accept_ra=2` on the uplink only (I-03).
- **Impact.** High: every home device can get a global address; inbound IPv6 must already be denied (B-08).
- **Security.** A-05, B-07, B-08, I-01, I-02, I-03, H-09. With no global IPv6 on the board's uplink, announcements must not offer a default router (RFC 7084 G-4, L-4).
- **Status.** Built: one way, NM address plus NM's dnsmasq announcements (`packages/router/src/jobs/ipv6/`): a ULA /48 made once from random bits and kept, router lifetime 0 (G-4, L-4), lifetimes capped at 2700 s (RFC 9096), the drop-in checked with `dnsmasq --test` first; the page marks each RFC 7084 item met or not. Batch 5: a public prefix from the uplink (`ipv6.method shared`: NM 1.46 asks the device with the best IPv6 default route for a prefix and announces it itself, WPD-1; to confirm on a line with IPv6) and a DHCPv6 server (stateless `ra-stateless`, or addresses with `slaac`, L-8). Public IPv6 addresses at home, a delegated prefix included, are refused unless the gatekeeper's table runs, read from the machine (A42, WB2-01); the gatekeeper keeps unique local addresses off the uplink and lets home send only from its own prefixes (NW-05). The board's uplink offers no IPv6 prefix. Pinholes are door-forwarding › pinholes. Round 3 (NW3-03): IPv6 is refused while another network is shared (its `listen-address` line would stop that network's dnsmasq, since NetworkManager gives every shared dnsmasq one folder), and the home network refuses a new network while IPv6 listens; turning IPv6 off restarts every other shared network; the DNS option names its network (`tag:br-wick`). Not yet: IPv6 on every network, announcements on a routed home bridge (NW3-01), deprecating an old prefix (L-13). Designed only, with reasons on the page: tunnels (6in4, 6rd) and NPTv6/NAT66.

### software

**Software and updates** · OS package updates, missing programs, wick self-update · T1 (updates) / T2 (add-on software) · built · impact high

- **Issue.** Programs have holes that get fixed. The router should take the fixes safely, install the programs a chosen way needs, and have a way back if an update goes wrong.
- **DD-WRT today.** Administration > Firmware Upgrade (keep or reset settings) [dd-upgrade]; no package page [dd-menu].
- **OpenWrt today.** System > Software (opkg on 24.10, apk on 25.12); System > Attended Sysupgrade; System > Backup / Flash Firmware (flash image); System > Administration > Repo Public Keys [a-package-manager] [a-asu] [l-v-flash] [l-system-2410].
- **Ways.**

| Way | Linux mechanism | Needs | Trade-off | On board |
|---|---|---|---|---|
| Ubuntu packages | `apt-get update`; security upgrades (unattended-upgrades, unverified on board); `apt-get install -y <pkg>` for a way's needs; apt checks repository signatures | apt | the OS's own signed channel; an upgrade can restart services | yes |
| wick self-update | download a signed wickd release, verify it, keep the previous binary, restart under the keep timer | a release signing key (M-05) | one-step rollback | later |
| Flash a whole image | — | — | the board runs Ubuntu; image flashing is the board vendor's tool | not planned |

- **Sections.** updates · missing (each way's needs: installed or not, with its install step) · wickd (version; self-update later) · repo-keys (read-only).
- **Settings.** automatic security updates on/off; update window (→ schedules); notify only.
- **Parameters.** check every 24 h (proposed).
- **Impact.** High: installing updates is a high-impact change in the standard.
- **Security.** M-01, M-02, M-05, M-06, M-07, M-08, D-07, K-03 (update checks are disclosed outbound traffic), L-07.
- **Status.** Built, way `apt`: upgradable packages (`apt list --upgradable`), security-update status, package servers and their signing, each way's needs, wickd's version; an upgrade is a high-impact plan run as a background unit (`systemd-run`), never automatic, with no undo. Every `apt-get` it starts says on its command line that signatures are required, and an upgrade is refused while any package source turns signature checks off or cannot be read (A53). wickd self-update (row 99, batch 5) is designed and refused with one sentence while no release signing key is pinned (`programs::wickd::RELEASE_SIGNING_KEY`): Ed25519, HTTPS fetch, checked before anything, never a downgrade, the previous binary kept and put back without Keep.

### backup

**Backup** · save, restore, factory reset · T2 · built · impact low (a restore only proposes; each job's own plan carries its impact)

- **Issue.** Settings take time to get right. Keep a copy, put it back after a mistake or on a new board, and wipe everything before giving the router away.
- **DD-WRT today.** Administration > Backup (backup, restore), Factory Defaults [dd-backup] [dd-factory].
- **OpenWrt today.** System > Backup / Flash Firmware (generate archive, restore, perform reset) [l-v-flash].
- **Ways.**

| Way | Linux mechanism | Needs | Trade-off | On board |
|---|---|---|---|---|
| Encrypted archive | the settings folder (`/etc/wick`, one file per job) packed and sealed with a key from the owner's passphrase (authenticated cipher; crate not chosen) | wick | portable; secrets protected | yes |
| On-board snapshots | last-known-good and earlier copies under `/var/lib/wick`, root-only | wick | instant; lost with the board | yes |

- **Sections.** save · restore (validated, then plan and keep) · snapshots · factory-reset (erase wick settings, secrets, journal and usage; back to first run; does not reinstall Ubuntu).
- **Settings.** passphrase (per export, never stored); include secrets; snapshots kept.
- **Parameters.** `most_backups` 10 (1 to 100); `largest_backup_kib` 2048 (64 to 10240); `shortest_passphrase` 15 characters (8 to 128). An upload is also held to the server's `request_limit_kib` (64 KiB unless changed).
- **Impact.** Planned as high (restore and reset). Built as low: every step the backup job declares is rated low (make, add a pasted copy, open, restore, close, forget), because a restore only proposes and each restored job's own plan carries its own impact (A50). Factory reset, when built, would be high.
- **Security.** F-08, F-10, E-08, C-14 (no path traversal or links inside archives), L-01, D-07, K-05.
- **Status.** Built, two ways: `gpg` (sealed with the owner's passphrase, `gpg --symmetric --cipher-algo AES256 --armor`, the passphrase in a 0600 file, written as text, `.json.asc`) and `plain` (secrets left out, and said so). A restore is a set of proposals (A50): it never writes a settings file the owner kept; each differing job's restored settings wait in `/etc/wick/restored/<job>.json` and go through that job's own check, plan, apply and keep (secrets typed again). Restore, close and forget are low impact. It reads each job's settings file by name, never `wickd.json` (A51). A kept copy can be shown as text and pasted back, downloaded (`GET /backups/{name}`) and uploaded (`POST /backups`, which only proposes adding it, A66). Factory reset (row 98, batch 5): every other job's defaults are left in the waiting room as proposals, each through its own plan; the page says what stays (wickd.json, the journal, backups, the usage history, the certificate).

### admin-access

**Admin access** · admin login, listen addresses, HTTPS, SSH, MCP tokens · T1 (password) / T2 (SSH, HTTPS) · built · impact high (its way changes nothing on the machine; the password and tokens are changed by wickd's own forms, which always ask for the password again)

- **Issue.** Only the owner may change the router: a strong password, a settings page that answers only at home or through a private tunnel, and a record of who tried to log in.
- **DD-WRT today.** Administration > Management (Login Credentials, Web Access, Remote Access); Services > Services > Secure Shell [dd-mgmt] [dd-base] [dd-mod-sshd].
- **OpenWrt today.** System > Administration (Router Password, SSH Access, SSH-Keys, HTTP(S) Access); System > ACL Settings; Services > uHTTPd [l-system-2410] [l-v-dropbear] [l-v-uhttpd-sys] [a-uhttpd].
- **Ways.**

| Way | Linux mechanism | Needs | Trade-off | On board |
|---|---|---|---|---|
| wickd login | Argon2id hash in `wickd.toml`; session cookie (HttpOnly, SameSite); CSRF token; Host allowlist; listens only on loopback, home addresses and Tailscale (architecture A7) | `server/` | one place for UI and MCP authentication | to build |
| Remote admin through a tunnel | reach the admin page over Tailscale or WireGuard; never a listener on the uplink | tunnel job | no internet-facing admin | yes (Tailscale) |
| HTTPS for the admin page | per-device certificate made by wickd (pure Rust) | — | a browser warning until trusted | later |
| SSH | OpenSSH; `ListenAddress` limited by a drop-in in `/etc/ssh/sshd_config.d/` | openssh-server | the owner's shell | yes, on every address today |

- **Sections.** password · listen · https · sessions (login attempts, logout) · ssh · tokens (MCP: create, scope, expiry, revoke) · remote · users (read-only and admin roles; later).
- **Settings.** admin password; listen addresses; HTTPS; SSH on/off and where; MCP tokens; session lifetimes.
- **Parameters.** password at least 15 characters, 64 or more allowed (F-02); idle timeout 15 min, absolute 12 h (proposed; C-05 asks for both); login delay doubles per failure (proposed; C-06); tokens ≥ 128 bits (D-03).
- **Impact.** High.
- **Security.** C-01 to C-15, D-01 to D-14, F-01, F-02, F-03, F-09, A-01, A-02, A-09, A-10, E-09, E-10. C-11 asks for TLS on any non-LAN admin path; admin over Tailscale counts.
- **Status.** Built, way `wickd`: the listen rule shown for every address (one rule, shared with `server/src/listen.rs`), SSH exposure (blocking it is the gatekeeper's), what listens; the owner's cards: password change (current password required), named MCP tokens listed with scope and time and revocable (D-03), logins with sign-out-everywhere, recent logins; re-authentication before a high-impact Apply from a page (C-12, `reauth_window_minutes`). wickd runs as the user `wick` and asks a root helper for every change (A44). HTTPS on every listener that is not loopback (A25: the owner's certificate, or a self-signed one wickd makes once; its fingerprint is printed at start and journaled; the HTTPS card says so, batch 5). SSH server and keys (row 100, batch 5): when the owner lets wick keep SSH's rules, `/etc/ssh/wick-keys/<account>` and `/etc/ssh/sshd_config.d/01-wick.conf` (password login off only while a key is listed: the lock-out check), `sshd -t`, reload; high impact. More admins with roles (row 102): designed in the guide, not built (server login work).

---

### 1.28 Not planned as jobs

Research concepts that are not router jobs for this package. Each still appears in the old-UI
tables of part 2 with this reason.

| Id | Plain title (expert term) | DD-WRT | OpenWrt | Tier | Reason |
|---|---|---|---|---|---|
| file-sharing | USB drive and file sharing (USB storage, SMB, NFS, FTP, rsync) | Services > USB, NAS [dd-mod-usb] [dd-mod-samba4] | System > Mount Points; Services > Network Shares [l-v-mounts] [a-samba4] | T2 | Belongs to a storage package; architecture "Parts" says later packages plug into the same server. |
| media-and-downloads | Media and downloads (DLNA, Plex, BitTorrent, Aria2) | Services > NAS; NAT / QoS > P2P [dd-mod-minidlna] [dd-p2p] | Services > miniDLNA, Transmission, Aria2 [l-menus-2410] | T3 | Same: a media package. |
| printer-sharing | Printer sharing (USB print server) | Services > USB [dd-mod-usb] | Services > p910nd [l-menus-2410] | T3 | Same. |
| spare-router | Spare router (VRRP) | — | Services > VRRP [l-menus-2410] | T3 | One board; nothing to fail over to. |
| group-tv | Group TV (multicast routing, IGMP proxy, IPTV) | Services > Services > SMCRouted [dd-mod-smcroute] | Services > omcproxy, udpxy [l-menus-2410] | T3 | No IPTV upstream to test against; revisit when one exists. |
| dial-in-server | Dial-in server (PPPoE server and relay) | Services > PPPoE Server; PPPoE Relay [dd-pppoesrv] [dd-mod-pppoerelay] | Services > RP PPPoE Server/Relay [l-menus-2410] | T3 | An ISP-side function. |
| anonymity-proxies | Anonymity and proxies (Tor, Privoxy, Squid, Tinyproxy) | Services > Services > Tor; Ad Blocking [dd-mod-tor] [dd-mod-privoxy] | Services > Tor, Squid, Tinyproxy, Privoxy [l-menus-2410] | T3 | Not a router job; HTTP proxies are blind to HTTPS without interception. |
| lights-and-pins | Lights and pins (LEDs, GPIO) | Status > GPIO I/O [dd-gpio] | System > LED Configuration [l-system-2410] | T3 | Board-specific; revisit per board. |
| custom-commands | Custom commands (shell, startup and firewall scripts, web terminal) | Administration > Commands [dd-diag] | System > Startup, Custom Commands; Services > Terminal [l-system-2410] [a-commands] [a-ttyd] | T3 | P-01 (no shell), P-02, P-03: every change is a plan of argv commands. |
| kernel-knobs | Kernel knobs (sysctl editor, overclocking, irqbalance, packet steering, ZRam) | Administration > Sysctl; Management modules [dd-sysctl] [dd-mod-netset] | Global network options; System > ZRam; irqbalance [l-v-interfaces] [l-v-system] | T3 | Free-form knobs skip check and plan; the few that matter are parameters of their jobs. |
| metrics-export | Long-term monitoring (SNMP, Zabbix, collectd, RFlow) | Services > Services > SNMP, Zabbix, RFlow [dd-mod-snmp] [dd-mod-zabbix] [dd-mod-rflow] | Statistics; Services > SNMPD [a-statistics] [l-menus-2410] | T3 | Another listener (A-03); the JSON API and MCP `look` already serve reads. |
| extra-servers | Extra servers (IPVS, containers, TR-069, UPS tools, vendor services) | Setup > Networking > IPVS; Status > CWMP; Nintendo, Milkfish, SpeedChecker [dd-ipvs] [dd-menu] | Network UPS Tools; Docker/LXC apps [l-tree-2410] | T3 | Not router jobs; TR-069 hands control to an ISP. |
| neighbour-discovery | Neighbour discovery (LLDP, LLTD, mDNS/Avahi, MAC Telnet) | Services > Services > LLTD, mDNS, MAC Telnet [dd-mod-lltd] [dd-mod-mactelnet] | Services > LLDP [l-menus-2410] | T3 | Not now; an mDNS reflector between guest and home would break isolation (A-06). |

### 1.29 Where every cross-map concept went

The 84 rows of parity-sources §3, in order (that file's footer says 83; the table has 84).

| # | Concept | Job › section | Status |
|---|---|---|---|
| 1 | Wireless network | wireless-network › network | built |
| 2 | Wi-Fi radio tuning | wireless-network › radio, advanced | built (transmit power cap within the channel's limit, set on the radio so the guest network is capped too, round 3; capability lines from `iw phy`) |
| 3 | Wi-Fi neighbourhood scan | wireless-network › scan | built (survey only when asked, `scan ap-force` on a radio with "AP scan"; channel use, quietest channel) |
| 4 | Home network | home-network | built |
| 5 | Uplink | uplink › kind | built |
| 6 | Mobile data and DSL uplink | uplink › modem, dsl | not planned (no hardware) |
| 7 | Borrowed MAC | uplink › mac-clone | built (batch 5: the cable way's `802-3-ethernet.cloned-mac-address`, checked by `uplink/port.rs` `MacChoice`; not on PPPoE) |
| 8 | Address pool | address-pool | built |
| 9 | Fixed addresses | address-pool › fixed | built |
| 10 | Name lookup | name-lookup › upstream (local names on the same page) | built |
| 11 | Private name lookup | name-lookup › upstream (the DNS over TLS way); dnssec; forced-dns | built (batch 5): DNS over TLS chosen by a handover plan, DNSSEC through either way, forced DNS; DNS over HTTPS designed only |
| 12 | Blocklist | blocklist › lists | built (exact and wildcard lists, A35) |
| 13 | Bad-address blocklist | gatekeeper › ip-sets (blocklist › ip-sets is a "Not here" card that points there) | built (batch 5: address lists typed or downloaded, lists turned away both ways; the router's own traffic too since round 3) |
| 14 | Road map | road-map › routes | built |
| 15 | Rules for roads | road-rules › by-device; gatekeeper › marks | built (by device and, batch 5, by the gatekeeper's road marks, O17; a device named by its hardware address, round 3) |
| 16 | Road-map sharing | road-map › dynamic | not planned |
| 17 | Gatekeeper | gatekeeper › zones, policy, rules | built |
| 18 | Attack shields | gatekeeper › shields | built (invalid drop, SYN-flood limit, ICMP limits, BCP 38 for IPv4 and IPv6; logging dropped packets: gatekeeper › log) |
| 19 | Address sharing | address-sharing › masquerade | built |
| 20 | Door forwarding | door-forwarding › forwards | built (IPv4 doors are refused on a home network in NetworkManager's shared mode until the way out of it runs: 3.3, After round 3) |
| 21 | Open-to-all host | door-forwarding › dmz | built (refused in shared mode like a door, as #20) |
| 22 | One-to-one address | address-sharing › one-to-one | built (batch 5, wick-table way; sure only once the home network leaves shared mode, as #20) |
| 23 | Knock-to-open | door-forwarding › triggering | not planned |
| 24 | Automatic door opening | door-forwarding › auto | not planned (A-07: any home device could open a door to itself unasked) |
| 25 | VPN pass-through | address-sharing › helpers | shown: no helper is needed for IPsec or WireGuard; PPTP's is not planned |
| 26 | Tunnel (WireGuard) | tunnel › wireguard; new-end (a phone's config, shown once) | built (batch 5: pre-shared keys, a phone's config and QR code, WireGuard taken over from Tailscale by a handover plan) |
| 27 | Tunnel (other VPN) | tunnel (its Tailscale way); tunnel › openvpn; ipsec, pptp, softether | Tailscale built; OpenVPN not planned as a way (its card says why); IPsec, PPTP, SoftEther not planned |
| 28 | Network-in-a-pipe | tunnel › other | not planned |
| 29 | Traffic shaping | traffic-shaping › line | built |
| 30 | Fair share per device | traffic-shaping › per-device | built (batch 5: a speed limit per device in `table inet wick_shaping`; CAKE already shares fairly per host) |
| 31 | Load balancing | load-balancing | built |
| 32 | Health checks | health-checks › checks, recovery | partly built (checks; recovery not built) |
| 33 | Scheduled reboot | schedules › reboot | built |
| 34 | Name for my home | hosting › public-name | built |
| 35 | Padlock certificate | hosting › certificates | not built (later) |
| 36 | Hosting | hosting › reverse-proxy; reach from outside on the same page | partly built (local service names and the reach-from-outside comparison; reverse proxy later) |
| 37 | Router web page access | admin-access › listen, https, remote | built (HTTPS on every non-loopback listener, A25) |
| 38 | Devices | devices › list | built |
| 39 | Usage | usage › per-device | built |
| 40 | Traffic history | usage › history | built (batch 5: by month per connection, `wickd usage-snapshot`) |
| 41 | Long-term monitoring | metrics-export | not planned |
| 42 | Speed test | diagnostics › speed | not built (its card says why) |
| 43 | Schedules | schedules › timetable | built |
| 44 | Allowed hours | access-rules › block-device (each rule's days and hours) | built (windows for the kernel's clocks, A34) |
| 45 | Website blocking | access-rules › sites; keyword and URL not planned | built for one device (batch 5, dnsmasq nftset; limits on the page) |
| 46 | Wi-Fi off hours | schedules › wifi-off | built (drives the wireless network's on switch) |
| 47 | Diagnostics | diagnostics › ping (with tracepath and lookup), doctor | built |
| 48 | Live system status | system › status | built |
| 49 | System name and clock | system › name, clock | built |
| 50 | Logs | system › logs | built (the newest lines; remote syslog, batch 5) |
| 51 | Save and restore | backup › save, restore, factory-reset | built (save, restore as proposals, download and upload; factory reset as proposals, never a wipe, batch 5; `wickd reset` erases wick's own stores, round 3) |
| 52 | Firmware upgrade | software › updates | built (signed packages; wickd self-update later; image flashing not planned) |
| 53 | Reboot | system › reboot | built |
| 54 | Admin password | admin-access › password | built |
| 55 | More admin users | admin-access › users | not built (later) |
| 56 | Remote shell | admin-access › ssh | built (batch 5: who can reach SSH, its login rules and keys, `01-wick.conf`, `sshd -t`) |
| 57 | Custom scripts | custom-commands | not planned |
| 58 | Add-on software | software › missing | built |
| 59 | Wi-Fi allow/deny list | wireless-network › who-may-join | not offered ("Not here": a MAC address is easy to copy, K-04) |
| 60 | Guest network | guest-network; wireless-network › guest | built (batch 5: the wall, the guest Wi-Fi name, its own bridge and pool, its zone, across four jobs, A26; guests can still look up home names, round 3) |
| 61 | Wireless bridge / repeater | uplink › wifi (routed); wireless-network › wds not planned | built (routed client) |
| 62 | Mesh | wireless-network › mesh | not planned (the radio lists only `managed` and `AP` interface kinds; one radio) |
| 63 | Roaming help | wireless-network › roaming | built (802.11k, 802.11v; 802.11r FT-PSK, off by default) |
| 64 | One-button pairing | wireless-network › wps | not planned (G-06; PIN brute force VU#723755, push-button) |
| 65 | Company-style Wi-Fi login | wireless-network › enterprise | built (WPA2/WPA3-Enterprise, hostapd's RADIUS client to the owner's server; a second server and accounting, round 3; a RADIUS server on the router not planned) |
| 66 | Port groups | home-network › vlans | built (batch 5: 802.1Q VLAN ports on a cable port; the board has no switch chip) |
| 67 | Joined cables | home-network (members shown); bonding not planned | partly built (members shown; VLAN ports added and removed; plain ports not built; bonding not planned, with the reason) |
| 68 | Next-generation addresses | ipv6 | built (local addresses and announcements; the DHCPv6 server and a prefix from the uplink, batch 5, the ipv6 job's Status; refused beside another shared network, round 3) |
| 69 | Wake a computer | devices › wake | built (batch 5: the devices job's `wake` field; wickd sends the magic packet itself) |
| 70 | USB drive | file-sharing | not planned |
| 71 | File sharing | file-sharing | not planned |
| 72 | Media and downloads | media-and-downloads | not planned |
| 73 | Printer sharing | printer-sharing | not planned |
| 74 | Hotspot login page | guest-network › portal | not planned now |
| 75 | Dial-in server | dial-in-server | not planned |
| 76 | Lights and pins | lights-and-pins | not planned |
| 77 | Kernel knobs | kernel-knobs | not planned |
| 78 | Look and language | system › look (layouts and themes) | built (layouts and colours; the pages' language later) |
| 79 | Anonymity and proxies | anonymity-proxies | not planned |
| 80 | Group TV | group-tv | not planned |
| 81 | Spare router | spare-router | not planned |
| 82 | Neighbour discovery | neighbour-discovery | not planned |
| 83 | Alerts | health-checks › notify | not built (later) |
| 84 | Extra servers | extra-servers | not planned |
---

## 2. Old-UI navigation (support for old UIs)

The `tabs` layout (`packages/router/layouts/tabs.json`) reproduces 2.1 and the `sidebar`
layout (`sidebar.json`) reproduces 2.2, in these orders, one row per layout item. Three words:

- **To a job**: the item opens one job's page at one part of it, `job › section` (the link is
  `/c/<job>#section-<section>`; a test, `layout.rs` `the_built_in_layouts_have_no_mistakes`,
  checks that the page draws that anchor). A job with no section opens at the top of its page.
- **A place**: an old page that held several jobs (DD-WRT's Basic Setup) is one page of its own,
  `/old/<layout>/<n>`, with each job's part in the old page's order, under the old page's words
  (architecture A55). The row says "A place" and lists the parts in that order.
- **Not planned**: the item has no job. The menu does not draw it; it is on the layout's one
  list "Not in wick-router", with its reason (`/old/<layout>`, A56).

In the last column the first `job › section` (or, for a place, the list of parts) is exactly
what the layout file says. What follows says where the old page's other settings went; "not
built" marks a part the job does not do yet, and its page says so on a "Not here" card.

### 2.1 DD-WRT tab tree (v3.0 trunk, `menu.c` at `4590aab`)

Eight top tabs, from `menu_t` / `menuname_t` in [dd-menu], labels from [dd-en]: **Setup,
Wireless, Services, Security, Access Restrictions, NAT / QoS, Administration, Status.** Sub-tabs
are in array order. Target the mac80211 build (parity-sources §5), which is the board's
hostapd stack: there, Wireless > RADIUS and Wireless > Advanced Settings never show (their
settings sit in Basic Settings) and Roaming does.

| # | Tab › Sub-tab | Page | Shown when | Job › section |
|---|---|---|---|---|
| 1 | Setup › Basic Setup | `index.asp` | always | A place: uplink › kind (WAN Connection Type), system › name (Router Name), home-network (Router IP, STP), address-pool (DHCP start, last address, lease), name-lookup › upstream (Static DNS, Domain), blocklist › lists (Block ads using DNS), system › clock (Time Zone, NTP Client). PPPoE and MTU → uplink › kind, mtu (batch 5). Not built: SFE/NSS offload, Recursive DNS via Unbound. Not planned: PPTP, L2TP, PPPoA, PPPoE Dual/MLPPP, DSL Modem Bridge, Heartbeat, Mobile Broadband |
| 2 | Setup › IPv6 | `IPV6.asp` | `HAVE_IPV6` | ipv6 › uplink-v6 (the home side's router advertisements, the DHCPv6 server and prefix delegation are on the same page, batch 5); tunnel endpoints → designed only (ipv6 › tunnels: protocol 41 cannot cross the board's double NAT) |
| 3 | Setup › DDNS | `DDNS.asp` | always | hosting › public-name |
| 4 | Setup › MAC Address Clone | `WanMAC.asp` | always | uplink › mac-clone (built, batch 5: `cloned-mac-address` on the cable way; clone of the wireless MAC: not planned) |
| 5 | Setup › Advanced Routing | `Routing.asp` | always | A place: address-sharing › masquerade (Operating Mode: Gateway), road-map › routes (Routing Tables), road-rules › by-device (Routing Policies), gatekeeper › marks (Policy Routing by port or protocol, added in round 3, UI3-07). OSPF, BGP, RIP2, Zebra, Dynamic Routing: not planned (road-map › dynamic) |
| 6 | Setup › Switch Config | `Vlan.asp` | configurable switch | home-network › vlans (VLAN ports on a cable port; DD-WRT shows this item only with a configurable switch, which the board has not got, so there are no switch port groups to set) |
| 7 | Setup › Networking | `Networking.asp` | `HAVE_VLANTAGGING` | A place: home-network › vlans (VLAN Tagging and Bridging: VLAN ports joined to a network's bridge, batch 5), uplink › kind (Port Setup: WAN Port), address-sharing › masquerade (Masquerade / NAT), guest-network (Net Isolation), name-lookup › forced-dns (Forced DNS Redirection, built in batch 5), address-pool (Multiple DHCP Servers: a pool on every home network, batch 5). Wired 802.1X, Bonding, IP Virtual Server (extra-servers): not planned |
| 8 | Setup › Tunnels | `eop-tunnel.asp` | `HAVE_EOP_TUNNEL` | A place: tunnel › wireguard (WireGuard), road-rules › by-device (Source Routing), gatekeeper › marks (Kill Switch: a mark rule ending `only wg0`, added in round 3, UI3-07; road rules' "else block" is the other kill switch), name-lookup › forwards (Split DNS: per-domain servers, batch 5), health-checks › checks (Watchdog), load-balancing › uplinks (Failover Member). EoIP, VXLAN: not planned (tunnel › other) |
| 9 | Wireless › Basic Settings | `Wireless_Basic.asp` | wireless present | A place: wireless-network › radio (on or off, name, band, channel, width, hidden, AP isolation), uplink › wifi (Client mode), guest-network (unbridged interface with isolation), schedules › wifi-off (Radio Time Restrictions; placement unverified). Virtual interfaces (a second name on the radio): wireless-network › guest (built, batch 5). Repeater Bridge, WDS, Ad-Hoc, Mesh: not planned (wireless-network › wds, mesh: the radio lists only managed and AP) |
| 10 | Wireless › SuperChannel | `SuperChannel.asp` | `HAVE_SUPERCHANNEL` | not planned: unlocks channels outside the country rules (networking §2) |
| 11 | Wireless › WiMAX | `WiMAX.asp` | `HAVE_WAVESAT` | not planned: no hardware |
| 12 | Wireless › RADIUS | `Wireless_radauth.asp` | Broadcom only | wireless-network › enterprise (built, batch 5: WPA2/WPA3-Enterprise to an outside RADIUS server); hidden on mac80211 |
| 13 | Wireless › Wireless Security | `WL_WPATable.asp` | wireless present | wireless-network › network (security); Enterprise, 802.1X → wireless-network › enterprise (built, batch 5); WEP → not planned (G-01) |
| 14 | Wireless › Roaming | `Roaming.asp` | mac80211 + usteer | wireless-network › roaming (built, batch 5: 802.11k, 802.11v, 802.11r as FT-PSK, off by default) |
| 15 | Wireless › MAC Filter | `Wireless_MAC.asp` | wireless present | wireless-network › who-may-join (a "Not here" card: not offered; a MAC address is easy to copy, K-04) |
| 16 | Wireless › Advanced Settings | `Wireless_Advanced-wlN.asp` | Broadcom only | A place: wireless-network › advanced, schedules › wifi-off (Radio Time Restrictions). Hidden on mac80211 builds |
| 17 | Wireless › WDS | `Wireless_WDS-wlanN.asp` | wireless, not client-only | not planned (wireless-network › wds); use uplink › wifi |
| 18 | Services › Services | `Services.asp` | always | A place: address-pool › fixed (DHCP Server: static leases), uplink › kind (DHCP Client), name-lookup › upstream (Dnsmasq), ipv6 (Dnsmasq IPv6), admin-access › ssh (Secure Shell), usage › history (WAN Traffic Counter, Bandwidth Monitoring: built, batch 5). Every module: the table below |
| 19 | Services › FreeRADIUS | `FreeRadius.asp` | `HAVE_FREERADIUS` | not planned: a RADIUS server on the router. Enterprise Wi-Fi to a RADIUS server elsewhere is built (wireless-network › enterprise); reason corrected in round 3 (NW3-23) |
| 20 | Services › PPPoE Server | `PPPoE_Server.asp` | `HAVE_PPPOESERVER` | not planned (dial-in-server) |
| 21 | Services › VPN | `PPTP.asp` | always | tunnel › openvpn (a "Not here" card: OpenVPN is not planned as a way; WireGuard and Tailscale do the job). PPTP Server and Client: not planned (broken encryption); SoftEther: not planned |
| 22 | Services › USB | `USB.asp` | `HAVE_USB` | not planned (file-sharing) |
| 23 | Services › NAS | `NAS.asp` | `HAVE_NAS_SERVER` | not planned (file-sharing, media-and-downloads) |
| 24 | Services › Hotspot | `Hotspot.asp` | build-dependent | not planned now (guest-network › portal) |
| 25 | Services › Nintendo | `Nintendo.asp` | `HAVE_SPOTPASS` | not planned (extra-servers) |
| 26 | Services › Milkfish | `Milkfish.asp` | `HAVE_MILKFISH` | not planned (extra-servers) |
| 27 | Services › Ad Blocking | `Privoxy.asp` | `HAVE_PRIVOXY` | not planned (blocklist › proxy); DNS blocking is blocklist |
| 28 | Services › SpeedChecker | `Speedchecker.asp` | `HAVE_SPEEDCHECKER` | diagnostics › speed (a "Not here" card: a speed test is not built; the vendor service: not planned) |
| 29 | Security › Firewall | `Firewall.asp` | always | gatekeeper › policy (SPI firewall). On the same page: ARP spoofing, invalid packets, Block WAN requests, Impede WAN DoS → gatekeeper › shields, rules. Log → gatekeeper › log. Country lists → gatekeeper › ip-sets (downloaded from a source the owner names). Filters for proxy, cookies, Java, ActiveX: not planned (blind to HTTPS). Connection Warning Notifier → health-checks › notify (later). Logged drops → gatekeeper › log (built, batch 5) |
| 30 | Security › VPN Passthrough | `VPN.asp` | always | address-sharing › helpers (no helper is needed for IPsec or WireGuard; PPTP's is not planned) |
| 31 | Access Restrictions › WAN Access | `Filters.asp` | always | A place: access-rules › block-device (Access Policy and clients; each rule carries its days and hours), schedules › device-bedtime (Days and Times), blocklist › block (Website Blocking by URL, for every device). Blocked services (by port): gatekeeper › rules (forward rules, batch 5). Websites for one device → access-rules › sites (built, batch 5). Keyword: not planned. Country → gatekeeper › ip-sets |
| 32 | NAT / QoS › Port Forwarding | `ForwardSpec.asp` | always | door-forwarding › forwards |
| 33 | NAT / QoS › Port Range Forwarding | `Forward.asp` | always | door-forwarding › forwards |
| 34 | NAT / QoS › IP Forwarding | `ForwardIP.asp` | always | address-sharing › one-to-one (built, wick-table way) |
| 35 | NAT / QoS › Port Triggering | `Triggering.asp` | always | not planned (door-forwarding › triggering: any device at home could take the door; door forwarding to one named device covers the job; reason corrected in round 3, NW3-23) |
| 36 | NAT / QoS › UPnP | `UPnP.asp` | always | door-forwarding › auto (its card: not planned, A-07: any home device could open a door to itself unasked) |
| 37 | NAT / QoS › DMZ | `DMZ.asp` | always | door-forwarding › dmz |
| 38 | NAT / QoS › QoS | `QoS.asp` | always | traffic-shaping › line (the line's speeds and the smart queue). Priorities by service, interface, netmask, MAC or port → traffic-shaping › priorities (priority rules, CAKE's classes), Default Bandwidth Level → traffic-shaping › per-device (device limits): both built, batch 5 |
| 39 | NAT / QoS › P2P | `P2P.asp` | `HAVE_CTORRENT` | not planned (media-and-downloads) |
| 40 | Administration › Management | `Management.asp` | always | A place: admin-access › password (Router Password), schedules › timetable (Cron), system › look (Language and Styles: layouts and colours; language later). Web Access → admin-access › https, sessions (info page without login: not planned, A-09); Remote Access → admin-access › remote; Network Stack Tuning → the gatekeeper's kernel switches. POE Switch, Boot Time Recovery, Reset Button, Bootfail, JFFS2, MMC/SD, CIFS automount, Overclocking, Grub, Display New Features: not planned |
| 41 | Administration › Keep Alive | `Alive.asp` | always | A place: schedules › reboot (Schedule Reboot), health-checks › recovery (Connection Watchdog: watching built, acting without the owner designed only, waits for O19). Proxy Watchdog → health-checks › checks |
| 42 | Administration › Sysctl | `Sysctl.asp` | `HAVE_SYSCTL_EDIT` | not planned (kernel-knobs) |
| 43 | Administration › Commands | `Diagnostics.asp` | always | diagnostics › ping (the point-and-click tools: ping, tracepath, lookup). A shell is not planned (custom-commands, P-01) |
| 44 | Administration › WOL | `Wol.asp` | `HAVE_WOL` | devices › wake (built, batch 5: wickd sends the magic packet) |
| 45 | Administration › Factory Defaults | `Factory_Defaults.asp` | always | backup › factory-reset (built, batch 5: every job's defaults as proposals, never a wipe) |
| 46 | Administration › Firmware Upgrade | `Upgrade.asp` | always | software › updates (signed packages; image flashing not planned) |
| 47 | Administration › Backup | `config.asp` | always | backup › save (on the same page: restore as proposals, A50; download and upload, A66) |
| 48 | Status › Router | `Status_Router.asp` | always | system › status |
| 49 | Status › WAN | `Status_Internet.asp` | always | A place (each job's state): uplink › status (Connection status), usage › history (Traffic by Month: built, batch 5), diagnostics › speed (Speedtest: not built) |
| 50 | Status › LAN | `Status_Lan.asp` | always | A place (state): devices › list (DHCP Clients), home-network (LAN Status) |
| 51 | Status › Wireless | `Status_Wireless.asp` | wireless present | A place (state): devices › details (Wireless Nodes), wireless-network › radio (Wireless Status). Site survey → wireless-network › scan (built, batch 5: `iw scan ap-force` on request) |
| 52 | Status › Sputnik | `Status_SputnikAPD.asp` | Sputnik on | not planned (extra-servers) |
| 53 | Status › OpenVPN | `Status_OpenVPN.asp` | OpenVPN on | tunnel › status |
| 54 | Status › Bandwidth | `Status_Bandwidth.asp` | always | usage › now |
| 55 | Status › Syslog | `Syslog.asp` | always | system › logs |
| 56 | Status › Crashlog | `Crashlog.asp` | always | system › logs (previous boot) |
| 57 | Status › Sys Info | `Info.htm` | always | not planned as a page reachable without login (A-09); its content is system › status |
| 58 | Status › Activate | `register.asp` | `HAVE_REGISTER` | not planned (licence) |
| 59 | Status › My Page | `MyPage.asp` | build-dependent | not planned |
| 60 | Status › GPIO I/O | `Gpio.asp` | build-dependent | not planned (lights-and-pins) |
| 61 | Status › CWMP | `Status_CWMP.asp` | build-dependent | not planned (extra-servers, TR-069) |

**Services › Services modules** (row 18), in the order parity-sources §1.3 lists them (on-page
order follows the build's module files, unverified). The layout's place for row 18 holds the six
parts named there; the other modules are on its "Not in wick-router" list or say where they went:

| Module | Job › section |
|---|---|
| DHCP Client | uplink › kind |
| DHCP Server Setup (static leases) | address-pool › fixed |
| SmartDNS Resolver | not planned (another resolver; name-lookup covers the job) |
| Dnsmasq Infrastructure | name-lookup › upstream (cache size is a parameter; rebinding protection is a setting there; DNSSEC built, batch 5) |
| Dnsmasq IPv6 | ipv6 (router advertisements on the home side) |
| mDNS / Avahi | not planned (neighbour-discovery) |
| Secure Shell (SSH) + Key Handling | admin-access › ssh (who can reach it is shown; its login rules and keys built, batch 5) |
| Telnet | not planned (cleartext admin) |
| System Log (remote syslog) | system › logs (remote syslog built, batch 5) |
| WAN Traffic Counter (ttraff) | usage › history (built, batch 5) |
| Bandwidth Monitoring (rstats) | usage › history (built, batch 5) |
| RFlow / MACupd | not planned (metrics-export) |
| SNMP | not planned (metrics-export) |
| Zabbix | not planned (metrics-export) |
| Chronyd NTP Server | system › clock; time-server (serving the time, built, batch 5) |
| The Onion Router (Tor) | not planned (anonymity-proxies) |
| SMCRouted multicast router | not planned (group-tv) |
| PPPoE Relay | not planned (dial-in-server) |
| PPTP client | not planned (broken crypto) |
| Hardware Monitoring | system › status |
| Lighttpd Web Server | not planned (hosting › web-server) |
| irqbalance | not planned (kernel-knobs) |
| ARPd Caching | not planned (kernel-knobs) |
| Mikrotik MAC Telnet | not planned (neighbour-discovery) |
| IP over DNS Tunneling (nstx) | not planned |
| VNC repeater | not planned (extra-servers) |
| LLTD | not planned (neighbour-discovery) |
| SES / AOSS / WPS button | not planned (wireless-network › wps, G-06) |

### 2.2 OpenWrt LuCI menu tree (24.10, with 25.12 changes)

From the `menu.d` JSON of luci-base, luci-mod-status/system/network, luci-app-firewall and each
app at the pinned 24.10 commit ([l-base], [l-status-2410], [l-system-2410], [l-network-2410],
[a-firewall], [l-menus-2410]); the three Lua-controller apps (OpenVPN, Privoxy, QoS over
Nftables) from their controllers. Order is LuCI's own rule: by `order` (missing = 1000), then by
the path name in natural order ([l-ui-sort]). Top level: Dashboard (optional
`luci-mod-dashboard`), Status 10, System 20, Services 40, Network 50, VPN 70, Statistics 80
(add-on), Log out 999. Note: Services comes before Network. "Core" = in the default `luci`
install ([l-collections]); everything else is an add-on package.

| Menu item | Path | Package | Job › section |
|---|---|---|---|
| Dashboard | admin/dashboard | luci-mod-dashboard (add-on) | not in the sidebar layout (an add-on). The status page (`/`) and the `simple` layout do its job: system › status, devices › list, uplink › status, wireless-network |
| **Status** | admin/status | a heading of the menu, not an item |
| Status › Overview | …/overview | core | A place (each job's state): system › status (System), uplink › status (Network), devices › list (DHCP Leases and Associated Stations), wireless-network › radio (Wireless) |
| Status › Routing | …/routes (25.12 also routesj) | core | A place (state): road-map › table (Routes), devices › list (ARP: the neighbours) |
| Status › Firewall | …/nftables (…/iptables without nft) | core | gatekeeper › live |
| Status › System Log | …/logs | core | system › logs |
| Status › System Log › System Log | …/logs/syslog | core | system › logs |
| Status › System Log › Kernel Log | …/logs/dmesg | core | system › logs |
| Status › Babeld | …/babeld | luci-app-babeld | not planned (road-map › dynamic) |
| Status › Processes | …/processes | core | system › processes (its card: later; sending signals not planned) |
| Status › Channel Analysis | …/channel_analysis | core | wireless-network › scan (built, batch 5) |
| Status › xDSL (Stats, Spectrum) | …/dsl | luci-mod-dsl | not planned (no DSL hardware) |
| Status › Realtime Graphs | …/realtime | a heading of the menu, not an item |
| Status › Realtime Graphs › Load | …/realtime/load | core | system › status |
| Status › Realtime Graphs › Bandwidth | …/realtime/bandwidth | core | usage › now |
| Status › Realtime Graphs › Wireless | …/realtime/wireless | core | devices › details |
| Status › Realtime Graphs › Connections | …/realtime/connections | core | usage › conntrack (the connection list, off until the owner turns it on; built, batch 5) |
| Status › Realtime Graphs › Rate | …/realtime/rate | luci-app-nft-qos | usage › per-device |
| Status › VRRP | …/keepalived | luci-app-keepalived | not planned (spare-router) |
| Status › DAWN (Network Overview, Hearing Map) | …/dawn | luci-app-dawn | wireless-network › roaming (802.11k/v built, batch 5); DAWN itself not planned |
| Status › strongSwan IPsec | …/strongswan | luci-app-strongswan-swanctl | not planned now (tunnel › ipsec) |
| Status › Traffic Monitor | …/vnstat2 | luci-app-vnstat2 | usage › history (built, batch 5) |
| Status › Traffic Monitor › Graphs | …/vnstat2/graphs | luci-app-vnstat2 | usage › history (built, batch 5); live graphs → wickd's /graphs |
| Status › Traffic Monitor › Configuration | …/vnstat2/config | luci-app-vnstat2 | usage › settings |
| Status › WireGuard | …/wireguard | luci-proto-wireguard | tunnel › status |
| Status › SoftEther Status | …/softether | luci-app-softether | not planned (tunnel › softether) |
| Status › MultiWAN Manager | …/mwan3 | luci-app-mwan3 | load-balancing › status |
| Status › MultiWAN Manager › Overview | …/mwan3/overview | luci-app-mwan3 | load-balancing › status |
| Status › MultiWAN Manager › Status | …/mwan3/detail | luci-app-mwan3 | health-checks › history |
| Status › MultiWAN Manager › Diagnostics | …/mwan3/diagnostics | luci-app-mwan3 | diagnostics › ping (per uplink) |
| Status › MultiWAN Manager › Troubleshooting | …/mwan3/troubleshooting | luci-app-mwan3 | diagnostics › doctor |
| **System** | admin/system | a heading of the menu, not an item |
| System › System | …/system | core | system › name (clock, logs and look on the same page); ZRam → not planned (kernel-knobs) |
| System › Administration | …/admin | a heading of the menu, not an item |
| System › Administration › Router Password | …/admin/password | core | admin-access › password |
| System › Administration › SSH Access | …/admin/dropbear | core | admin-access › ssh |
| System › Administration › SSH-Keys | …/admin/sshkeys | core | admin-access › ssh |
| System › Administration › HTTP(S) Access | …/admin/uhttpd | core | admin-access › https |
| System › Administration › Repo Public Keys | …/admin/repokeys | core | software › repo-keys |
| System › ACL Settings | …/acl | luci-app-acl | admin-access › users (designed only: one owner account; the reason is in the guide) |
| System › Software | …/package-manager | core (`luci`) | software › missing (updates on the same page) |
| System › Startup | …/startup | core | not planned (custom-commands: starting arbitrary services and local scripts); system › status lists the services wick's ways use |
| System › Scheduled Tasks | …/crontab | core | schedules › timetable (no raw crontab) |
| System › Mount Points | …/mounts | core | not planned (file-sharing) |
| System › Attended Sysupgrade | …/attendedsysupgrade | luci-app-attendedsysupgrade | software › updates |
| System › Attended Sysupgrade › Overview | …/attendedsysupgrade/overview | luci-app-attendedsysupgrade | software › updates |
| System › Attended Sysupgrade › Configuration | …/attendedsysupgrade/configuration | luci-app-attendedsysupgrade | software › settings |
| System › LED Configuration | …/leds | core | not planned (lights-and-pins) |
| System › Backup / Flash Firmware | …/flash | core | backup › save (restore, download and upload on the same page; factory reset built, batch 5); flash image and mtdblock save → not planned |
| System › Custom Commands (Dashboard, Configure) | …/commands | luci-app-commands | not planned (custom-commands) |
| System › File Browser | …/filebrowser | luci-app-filebrowser | not planned (file-sharing) |
| System › File Manager | …/filemanager | luci-app-filemanager | not planned (file-sharing) |
| System › Advanced Reboot | …/advanced_reboot | luci-app-advanced-reboot | not planned (dual-partition boot is board-specific) |
| System › Reboot | …/reboot | core | system › reboot |
| **Services** | admin/services | a heading of the menu, not an item |
| Services › VRRP (Globals, IP Address, Route, URLs, Scripts, Interfaces, Peers, Instance, Servers, Sync Group, Notification) | …/keepalived | luci-app-keepalived | not planned (spare-router) |
| Services › Aria2 (Configuration, Files, Log) | …/aria2 | luci-app-aria2 | not planned (media-and-downloads) |
| Services › Chrony | …/chrony | luci-app-chrony | system › clock; time-server (serving time to the home built, batch 5) |
| Services › ACME certificates | …/acme | luci-app-acme | hosting › certificates (later) |
| Services › Dynamic DNS | …/ddns | luci-app-ddns | hosting › public-name |
| Services › Privoxy WEB proxy | …/privoxy | luci-app-privoxy | not planned (blocklist › proxy) |
| Services › Adblock | …/adblock | luci-app-adblock | blocklist |
| Services › Adblock › Overview | …/adblock/overview | luci-app-adblock | blocklist › lists |
| Services › Adblock › Edit Allowlist | …/adblock/allowlist | luci-app-adblock | blocklist › allow |
| Services › Adblock › Edit Blocklist | …/adblock/blocklist | luci-app-adblock | blocklist › block |
| Services › Adblock › Custom Feed Editor | …/adblock/feeds | luci-app-adblock | blocklist › lists |
| Services › Adblock › DNS Report | …/adblock/dnsreport | luci-app-adblock | blocklist › report (the home name server's state; a report of what was blocked is not built) |
| Services › Adblock › Log View | …/adblock/logread | luci-app-adblock | system › logs |
| Services › banIP (Overview, Edit Allowlist, Edit Blocklist, Custom Feed Editor, Set Reporting, Firewall Log, Processing Log) | …/banip | luci-app-banip | gatekeeper › ip-sets (address lists, typed or downloaded from an HTTPS source the owner names; built, batch 5) |
| Services › HDD Idle | …/hd_idle | luci-app-hd-idle | not planned (file-sharing) |
| Services › NextDNS (Overview, Logs) | …/nextdns | luci-app-nextdns | name-lookup › upstream (an encrypted upstream; the vendor client is not planned) |
| Services › QoS over Nftables | …/nft-qos | luci-app-nft-qos | traffic-shaping › per-device (device limits, built, batch 5) |
| Services › p910nd - Printer server | …/p910nd | luci-app-p910nd | not planned (printer-sharing) |
| Services › Tor onion router (Tor Onion Services, Tor Onion router) | …/tor | luci-app-tor | not planned (anonymity-proxies) |
| Services › Travelmate | …/travelmate | luci-app-travelmate | uplink › wifi (the internet check through the uplink, for sign-in pages, is on the same page) |
| Services › Travelmate › Overview | …/travelmate/overview | luci-app-travelmate | uplink › status |
| Services › Travelmate › Wireless Stations | …/travelmate/stations | luci-app-travelmate | uplink › wifi |
| Services › Travelmate › Log View | …/travelmate/logread | luci-app-travelmate | system › logs |
| Services › LLDP (Status, Settings) | …/lldpd | luci-app-lldpd | not planned (neighbour-discovery) |
| Services › Bandwidth Monitor | …/nlbw | luci-app-nlbwmon | usage |
| Services › Bandwidth Monitor › Display | …/nlbw/display | luci-app-nlbwmon | usage › per-device |
| Services › Bandwidth Monitor › Configuration | …/nlbw/config | luci-app-nlbwmon | usage › settings |
| Services › Bandwidth Monitor › Backup | …/nlbw/backup | luci-app-nlbwmon | backup › save (usage is in the settings folder's data) |
| Services › HTTPS DNS Proxy | …/https-dns-proxy | luci-app-https-dns-proxy | name-lookup › doh (DNS over HTTPS designed only, with the reason; DNS over TLS built, batch 5) |
| Services › Policy Routing | …/pbr | luci-app-pbr | road-rules › by-device; rules by port or protocol → gatekeeper › marks (DNS policies not built) |
| Services › Watchcat | …/watchcat | luci-app-watchcat | A place: health-checks › recovery (Watchcat: acting without the owner designed only, waits for O19), schedules › reboot (Periodic reboot) |
| Services › Wake on LAN | …/wol | luci-app-wol | devices › wake (built, batch 5: wickd sends the magic packet) |
| Services › AdBlock Fast | …/adblock-fast | luci-app-adblock-fast | blocklist › lists |
| Services › CoovaChilli | …/coovachilli | luci-app-coovachilli | not planned now (guest-network › portal) |
| Services › frp Client | …/frpc | luci-app-frpc | not planned (the Hosting page covers reaching a home service) |
| Services › frp Server | …/frps | luci-app-frps | not planned |
| Services › Network Shares | …/ksmbd, …/samba4 | luci-app-ksmbd, luci-app-samba4 | not planned (file-sharing); one item in the layout for both packages, which share the title |
| Services › miniDLNA | …/minidlna | luci-app-minidlna | not planned (media-and-downloads) |
| Services › NATMap | …/natmap | luci-app-natmap | not planned (the Hosting page covers reaching a home service) |
| Services › Network UPS Tools (NUT Server, NUT Monitor, NUT CGI) | …/nut | luci-app-nut | not planned (extra-servers) |
| Services › omcproxy | …/omcproxy | luci-app-omcproxy | not planned (group-tv) |
| Services › RP PPPoE Relay | …/rp-pppoe-relay | luci-app-rp-pppoe-server | not planned (dial-in-server) |
| Services › RP PPPoE Server | …/rp-pppoe-server | luci-app-rp-pppoe-server | not planned (dial-in-server) |
| Services › SmartDNS | …/smartdns | luci-app-smartdns | not planned (name-lookup covers the job) |
| Services › SNMPD | …/snmpd | luci-app-snmpd | not planned (metrics-export) |
| Services › Squid | …/squid | luci-app-squid | not planned (anonymity-proxies) |
| Services › Tinyproxy | …/tinyproxy | luci-app-tinyproxy | not planned (anonymity-proxies) |
| Services › Transmission | …/transmission | luci-app-transmission | not planned (media-and-downloads) |
| Services › Terminal (Terminal, Config) | …/ttyd | luci-app-ttyd | not planned (custom-commands) |
| Services › udpxy | …/udpxy | luci-app-udpxy | not planned (group-tv) |
| Services › uHTTPd | …/uhttpd | luci-app-uhttpd | admin-access › https (listen addresses on the same page) |
| Services › UPnP IGD & PCP | …/upnp | luci-app-upnp | door-forwarding › auto (its card: not planned, A-07) |
| Services › wifischedule | …/wifischedule | luci-app-wifischedule | schedules › wifi-off |
| Services › Reverse proxy | …/xfrpc | luci-app-xfrpc | hosting › reverse-proxy (later; xfrpc itself not planned) |
| **Network** | admin/network | a heading of the menu, not an item |
| Network › Interfaces | …/network | core | A place: home-network (Interface lan: address, STP), uplink › kind (Interface wan: protocol), ipv6 › uplink-v6 (wan6 and lan IPv6), address-pool (lan DHCP Server), gatekeeper › zones (Firewall Settings), tunnel › wireguard (Interface wg0: WireGuard peers, added in round 3, UI3-07). Devices → home-network (members shown; VLAN ports and other networks built, batch 5; joining a plain cable port not built); ULA prefix → ipv6 (made once and kept); packet steering → not planned (kernel-knobs) |
| Network › Wireless | …/wireless | core | A place: wireless-network (Wireless Overview), uplink › wifi (Scan and Join Network), guest-network (a second network). MAC-Filter → wireless-network › who-may-join (not offered); WLAN roaming → wireless-network › roaming (built, batch 5); WPS → not planned (PIN brute force, VU#723755) |
| Network › Switch | …/switch | core (swconfig devices only) | home-network › vlans (VLAN ports on a cable port; no swconfig switch on the board) |
| Network › Routing | …/routes | core | A place: road-map › routes (Static Routes), road-rules › by-device (IPv4 and IPv6 Rules) |
| Network › DHCP and DNS | …/dhcp (24.10; split in 25.12, below) | core | A place: name-lookup › upstream (General Settings, Forwards, Cache), address-pool › fixed (Static Leases), address-pool (lan DHCP range). Hostnames → name-lookup's local names; DNSSEC → name-lookup (built, batch 5); Filter's rebind protection → name-lookup (on by default since round 3); the other Filter switches, Limits, Log, Resolv and Hosts Files, other records (SRV, MX, CNAME, DNS-RR): not built; IP Sets → access-rules › sites (built, batch 5); PXE/TFTP → address-pool › options (`boot`, `tftp-server`, batch 5); Relay → not planned |
| Network › Diagnostics | …/diagnostics | core | diagnostics › ping (tracepath and lookup are tools on the same card); Arp-scan → not planned |
| Network › SQM QoS | …/sqm | luci-app-sqm | traffic-shaping › line (the line's speeds and the smart queue) |
| Network › DAWN | …/dawn | luci-app-dawn | not planned (wireless-network › roaming covers 802.11k/v) |
| Network › Firewall | …/firewall | core | gatekeeper |
| Network › Firewall › General Settings | …/firewall/zones | core | A place: gatekeeper › zones (zones; policy and shields on the same page), address-sharing › masquerade (Masquerading and MSS clamping). Routing/NAT Offloading: not built; conntrack helpers → address-sharing › helpers |
| Network › Firewall › Port Forwards | …/firewall/forwards | core | door-forwarding › forwards |
| Network › Firewall › Traffic Rules | …/firewall/rules | core | A place: gatekeeper › rules (Traffic Rules), access-rules › block-device (Time Restrictions, per device) |
| Network › Firewall › NAT Rules | …/firewall/snats | core | address-sharing › snat (rewriting rules, wick-table way) |
| Network › Firewall › IP Sets | …/firewall/ipsets | core | gatekeeper › ip-sets (address lists, typed or downloaded) |
| Network › Firewall › BCP38 | …/firewall/bcp38 | luci-app-bcp38 | gatekeeper › shields (BCP 38 for home and guest, IPv4 and IPv6) |
| Network › Firewall › Custom Rules | …/firewall/custom | core | not planned (raw rule text, P-03) |
| Network › Usteer | …/usteer | luci-app-usteer | wireless-network › roaming (built, batch 5; usteer itself not planned) |
| Network › MultiWAN Manager | …/mwan3 | luci-app-mwan3 | load-balancing |
| Network › MultiWAN Manager › Globals | …/mwan3/globals | luci-app-mwan3 | load-balancing › policy |
| Network › MultiWAN Manager › Interface | …/mwan3/interface | luci-app-mwan3 | A place: load-balancing › uplinks (Interfaces), health-checks › checks (Tracking) |
| Network › MultiWAN Manager › Member | …/mwan3/member | luci-app-mwan3 | load-balancing › uplinks |
| Network › MultiWAN Manager › Policy | …/mwan3/policy | luci-app-mwan3 | load-balancing › policy |
| Network › MultiWAN Manager › Rule | …/mwan3/rule | luci-app-mwan3 | load-balancing › rules (how traffic is spread; per kind of traffic: gatekeeper › marks plus a road rule into the uplink's table) |
| Network › MultiWAN Manager › Notify | …/mwan3/notify | luci-app-mwan3 | health-checks › notify (later; no user scripts) |
| Network › EoIP tunnel | …/eoip | luci-app-eoip | not planned (tunnel › other) |
| Network › QoS | …/qos | luci-app-qos | traffic-shaping › priorities (built, batch 5) |
| **VPN** | admin/vpn | a heading of the menu, not an item |
| VPN › Cloudflare Zero Trust Tunnel (Configuration, Tunnels, Log) | …/cloudflared | luci-app-cloudflared | not planned now (the Hosting page compares it with a door and a tunnel) |
| VPN › Libreswan IPSec (Overview, IPSec Globals, IPSec Proposals, IPSec Tunnels) | …/libreswan | luci-app-libreswan | not planned now (tunnel › ipsec) |
| VPN › strongSwan IPsec | …/strongswan-swanctl | luci-app-strongswan-swanctl | not planned now (tunnel › ipsec) |
| VPN › OpenVPN | …/openvpn | luci-app-openvpn | tunnel › openvpn (its card: not planned as a way) |
| VPN › WireGuard (added by the layout; not in LuCI's menu) | — | — | A place (round 3, UI3-07): tunnel › wireguard (peers), gatekeeper › marks (Kill switch: a mark rule ending `only wg0`), road-rules › by-device (Policy Routing) |
| **Statistics** | admin/statistics | a heading of the menu, not an item |
| Statistics › Graphs | …/statistics/graphs | luci-app-statistics | A place (state): usage › history (Traffic: built, batch 5), system › status (System load) |
| Statistics › Setup | …/statistics/collectd | luci-app-statistics | not planned (metrics-export) |
| Log out | admin/logout | core | not a menu item in the layout: the header's "Log out" ends the session (admin-access › sessions) |

**25.12 changes** (read from the 25.12 `menu.d` files, [l-network-2512] and app menus):

| Change | 24.10 | 25.12 | Job › section |
|---|---|---|---|
| DHCP and DNS split | Network › DHCP and DNS (order 40) | Network › DHCP (40), Network › DNS (45) | DHCP → address-pool (its range; fixed addresses at address-pool › fixed; leases → devices › list); DNS → name-lookup › upstream. The `sidebar` layout follows 24.10 |
| Software backend | opkg | apk | software (no change for wick) |
| ACME pages | one page | adds Configure (10), Log View (20) | hosting › certificates (later); system › logs |
| Status › Routing | one view | JSON view `routesj` when `ip-full`/`ip-tiny` exists, same title | road-map › table |
| wifischedule title | "wifischedule" | "WiFi Schedule" | schedules › wifi-off |
| SNMPD | no order | order 5, children SNMP, Download | not planned |
| Network UPS Tools | three children | order 1, six children (server/monitor/CGI × main/admin) | not planned |
| Advanced Reboot path | advanced_reboot | advanced-reboot | not planned |

Later (master, after 25.12; parity-sources §2.1): Network › Switch/VLAN config → home-network ›
vlans; System › Password Policy → admin-access › password; System › Plugins → not planned;
OpenVPN moves to an Interfaces protocol → tunnel › openvpn (not planned as a way); LibreSpeed →
diagnostics › speed (not built); Tailscale → tunnel (its Tailscale way, built); AdGuard Home →
blocklist; Station History → devices (history not built).

**Interface protocols** (Network › Interfaces › Protocol; `luci-proto-*` on 24.10
[l-protocols-2410], with static, DHCP and none built into luci-base):

| Protocol package | Job › section |
|---|---|
| static, DHCP client, none (built in) | uplink › kind; home-network |
| ppp (PPPoE) | uplink › kind (the PPPoE way, batch 5; chosen from cable or Wi-Fi by a handover plan since round 3) |
| ppp (PPPoA, L2TP, PPTP) | not planned (uplink › pptp/l2tp/pppoa) |
| ipv6 (DHCPv6 client) | ipv6 › uplink-v6 (what the uplink offers is read; prefix delegation built, batch 5) |
| ipv6 (6in4, 6rd, 6to4, DS-Lite, MAP) | not planned (ipv6 › tunnels) |
| wireguard | tunnel › wireguard |
| 3g, qmi, mbim, ncm, modemmanager | not planned (uplink › modem; no modem) |
| relay (relayd) | not planned (uplink › wifi routes instead) |
| batman-adv | not planned (wireless-network › mesh) |
| gre, ipip, vxlan, vti, xfrm | not planned (tunnel › other) |
| openconnect, openfortivpn, sstp, vpnc, nebula, yggdrasil, unet, pppossh, hnet, autoip, external | not planned |

---

## 3. Parity summary

### 3.1 Counts

Jobs in the catalogue (28) by tier and status, on 2026-12-01 after batch 5 (parity) and the
round-3 fixes were joined. Every job is served by `wickd` and tested. "Partly built" means a main part of the job's own issue
is missing (legend); a built job may still lack a part, which its Status line and its page say.

| Tier | Built | Partly built | Planned | Total |
|---|---|---|---|---|
| T1 | 8 | 0 | 0 | 8 |
| T2 | 15 | 0 | 0 | 15 |
| T3 | 6 | 0 | 0 | 6 |
| **All** | **29** | **0** | **0** | **29** |

Round 2 had 24 built and 3 partly built of 27; batch 5 finished the three (usage's monthly
history, access rules' sites for one device, the guest network's own bridge, pool and Wi-Fi name)
and added the time server. Round 3 changed no job's status. The swarm added `board` (This
board, T1), built.

**The expert checklist (3.3), the headline number.** After the round-3 fixes the integration
counts **80 % against DD-WRT (95 rows) and 80 % against OpenWrt (102 rows)** on the same 109
rows (3.3, [After round 3](#after-round-3-2026-12-01-the-integrations-re-count-starting-from-the-round-3-networking-judges-marks)).
That is the integration's count after round 3, not a judge's. The last independent count is the
round-3 networking judge's: 77 % and 78 % on these rows, 73 % and 72 % on the judge's own 145
rows. The 84 % and 83 % that "After batch 5" claimed were the builders' marks, and the judge
lowered them.

Every section a layout links to (`#section-<id>`) is drawn on its job's page: the test
`layout.rs` `the_built_in_layouts_have_no_mistakes` (round 3; it also checks every field list
and word) checks all 198 of them (81 in `tabs.json`, 114 in `sidebar.json`, 3 in `simple.json`,
whose other items open whole pages; 189 after batch 5). Where a part is not built, the link
lands on a "Not here" card that says why.

Not planned as jobs: 13 (1.28), of which 1 is T2 (file-sharing) and 12 are T3.
Cross-map concepts (84, table 1.29), recounted after round 3 from that table's Status column,
once its rows that batch 5 had made stale were corrected (#7, #13, #30, #40, #56, #60 and #69
moved to built; #15, #50, #51 and #68 had stale notes): 52 built (#45 is built for one device; #20, #21 and #22 are refused on a home
network in NetworkManager's shared mode until the way out runs), 3 partly built (#32 health
checks, #36 hosting, #67 joined cables), 1 shown only (#25), 1 mixed (#27), 4 not built (#35
certificates, #42 speed test, #55 more admin users, #83 alerts), 23 not planned or not offered.
Before batch 5 they were 38, 5, 2, 1, 14 and 24.

Old-UI coverage, counted from the layout files after round 3 (each item once, in the menu's
order; words as in part 2: "to a job" includes places):

| Tree | Items | To a job | of which places | Not planned |
|---|---|---|---|---|
| DD-WRT sub-tabs (2.1, `tabs.json`) | 68 | 48 | 15 | 20 |
| LuCI 24.10 items (2.2, `sidebar.json`) | 145 | 102 | 13 | 43 |
| DD-WRT Services › Services modules (2.1, one place) | 28 | 10 | (in row 18's place: 6) | 18 |

How the layout rows were counted: a script read each layout file's `sections[].pages[]`, counted
an item with `not_planned` as not planned, an item with a `job` and a non-empty `also` as a place,
and every other item with a `job` as to a job. Batch 5 added items an old-UI user looks for
(DD-WRT: Virtual Interfaces, WPS, Site Survey, MTU, VLAN Tagging, 6in4, Log Management, Website
Blocking for one device; LuCI: wan Advanced Settings, Devices VLAN, ModemManager, IPv6-in-IPv4,
IPv6 Masquerading, Traffic Rules for IPv6 pinholes, Logged drops, Rules by port or protocol,
Traffic Monitor › Configuration and others) and moved Realtime Graphs › Connections from not
planned to usage › conntrack and banIP to gatekeeper › ip-sets. Round 3 added one LuCI item,
VPN › WireGuard (a place: peers, the kill switch, policy routing; not in LuCI's own menu, UI3-07),
and put the kill switch and policy routing by port on DD-WRT's Setup › Tunnels and Advanced
Routing as parts of places already counted. Earlier counts (round 2: 61, 40, 13, 21 and 135, 91,
11, 44; batch 5: 68, 48, 15, 20 and 144, 101, 12, 43) are in git history. The Services modules
row was not recounted.

Ways: in the code (`packages/router/src/jobs/*/mod.rs`, `concept()`), the 28 jobs had 40 built
ways after round 3 (the swarm's `board` brought one more, `kernel-files`; today's counts, made
from the code, are in [concepts.md](engineering/concepts.md)): the uplink has three (cable, Wi-Fi client, PPPoE); ten jobs have two (address
pool, address sharing, backup, home network, name lookup, schedules, traffic shaping, tunnel,
usage, wireless network; the home network's second, `nm-routed`, is new in round 3); the rest
one. One way does a job at a time. Eight jobs hand over between their ways in one plan (the
uplink, the home network, the address pool, address sharing, name lookup, traffic shaping, the
tunnel, usage: `Way::HANDOVER`; architecture A67, which amends A31; round 3 added the uplink, the
home network, address sharing, traffic shaping and usage). The other three with two ways
(wireless network, schedules, backup) say on their page why they do not
(`Way::WHY_NO_HANDOVER`). The "Ways" tables in part 1 list 89 ways, built or not, counted before
the build and not recounted here.

### 3.2 The ten most important gaps

Written before the build, kept as the plan was made. All ten jobs below are now built; what
each still lacks is on its page ("Not here") and in the Open table of
[architecture.md](architecture.md). The gaps an expert sees now are in 3.3.

Ranked by tier, then by the standard's severity of what is missing.

1. **admin-access** (T1): nothing is served, so no page reaches the owner; login, the listen rule, CSRF and Host checks come first (C-01, C-02, C-09, F-01, F-03).
2. **gatekeeper** (T2/T3, foundation): no wick-owned firewall. The board relies on NM's shared-mode rules plus Docker and Tailscale tables, and `sshd` answers on every address, including the hotel side (A-01, A-03, B-01, B-08).
3. **uplink** (T1): no page to pick, join or sign in to an uplink; the board's uplink is a hotel Wi-Fi behind a sign-in page.
4. **door-forwarding** (T1): no forwards, and no detection that the board sits behind the hotel's NAT where forwards cannot work (B-04, B-05).
5. **software** (T1): no update path or "missing program" view (M-06, M-08).
6. **system** (T1): no status page or reboot; the clock has no RTC (L-08, O-05).
7. **name-lookup** (T2): no rebinding protection or `home.arpa` names under wick's control (H-02, H-04).
8. **guest-network** (T2): neither DD-WRT nor OpenWrt has a one-page guest network; isolation is a High criterion (A-06, G-07).
9. **ipv6** (T2): no IPv6 at home; when an upstream appears, inbound IPv6 must already be denied (A-05, B-08, I-01).
10. **backup** (T2): no encrypted save or validated restore (F-08, F-10).

Next after these: traffic-shaping, tunnel (no `wireguard-tools`; the NM import way avoids it),
blocklist, usage, access-rules.

Where wick will go past both: one guest-network page, per-device usage (DD-WRT has none),
multi-WAN (DD-WRT has none), DMZ and per-device site blocking (LuCI has none), the network
doctor, and a plan that shows every command before it runs.

### 3.3 Expert checklist, round 2

On 2026-12-01 the round-2 networking judge scored wick against a checklist of 109 router
features an expert would look for, in 16 categories
([the report, Part B.2](judging/round2-networking.md#part-b2-parity-checklist-109-rows)). This is
a different measure from 3.1. 3.1 asks "does an old menu item land on a page?" (a "Not here" card
counts); the checklist asks "does wick do the feature?".

How the judge counted ([Parity summary](judging/round2-networking.md#parity-summary)): each row
is built (1 point), partial (half a point), or designed only, missing or not planned (0). Each
row also says whether DD-WRT and OpenWrt offer the feature in their pages. The percentage
against a firmware is wick's points on the rows that firmware offers, divided by how many it
offers (in brackets). The judge read commit `7738fa9`, before the round-2 fixes.

| Category | Rows | vs DD-WRT | vs OpenWrt |
|---|---|---|---|
| WAN | 10 | 33 % (9) | 40 % (10) |
| LAN/DHCP | 7 | 71 % (7) | 71 % (7) |
| Wi-Fi | 13 | 35 % (13) | 35 % (13) |
| Firewall | 8 | 57 % (7) | 56 % (8) |
| NAT | 8 | 62 % (8) | 67 % (6) |
| IPv6 | 7 | 25 % (4) | 29 % (7) |
| VPN | 6 | 25 % (4) | 20 % (5) |
| DNS | 9 | 50 % (9) | 56 % (8) |
| QoS | 3 | 33 % (3) | 33 % (3) |
| VLAN/bridge | 3 | 17 % (3) | 25 % (2) |
| Routing | 6 | 50 % (4) | 58 % (6) |
| Services | 8 | 36 % (7) | 31 % (8) |
| Monitoring | 8 | 29 % (7) | 38 % (8) |
| Admin | 9 | 50 % (7) | 50 % (9) |
| Diagnostics | 2 | 0 % (1) | 100 % (1) |
| Access | 2 | 25 % (2) | 50 % (1) |
| **All** | **109** | **42 % (95)** | **45 % (102)** |

Over all 109 rows: 42 built, 12 partial, 16 designed only, 29 missing, 10 not planned. Leaving out
the 10 not planned on purpose, the judge gives 47 % against DD-WRT and 49 % against OpenWrt, and
calls the honest overall number "about 45 %".

#### After batch 5 (2026-12-01; the integration's re-count on the code, not a judge's)

Kept as history. The round-3 networking judge re-marked these rows and lowered this count from
84 % and 83 % to 77 % and 78 %; the current count is
[After round 3](#after-round-3-2026-12-01-the-integrations-re-count-starting-from-the-round-3-networking-judges-marks).

Batch 5 (parity) built the missing and partial rows: six builders, then the integration
(`docs/judging/batch5-*.md`, `batch5-integration.md`). The same 109 rows, the same scoring
(built 1, partial 0.5, the rest 0), the same "does the firmware offer it" flags as the judge's:

| Category | Rows | vs DD-WRT, round 2 → now | vs OpenWrt, round 2 → now | Now: built / partial / designed only / missing / not planned |
|---|---|---|---|---|
| WAN | 10 | 33 % (9) → 94 % (9) | 40 % (10) → 95 % (10) | 9 / 1 / 0 / 0 / 0 |
| LAN/DHCP | 7 | 71 % (7) → 100 % (7) | 71 % (7) → 100 % (7) | 7 / 0 / 0 / 0 / 0 |
| Wi-Fi | 13 | 35 % (13) → 77 % (13) | 35 % (13) → 77 % (13) | 10 / 0 / 0 / 0 / 3 |
| Firewall | 8 | 57 % (7) → 100 % (7) | 56 % (8) → 100 % (8) | 8 / 0 / 0 / 0 / 0 |
| NAT | 8 | 62 % (8) → 75 % (8) | 67 % (6) → 83 % (6) | 6 / 0 / 0 / 0 / 2 |
| IPv6 | 7 | 25 % (4) → 75 % (4) | 29 % (7) → 71 % (7) | 5 / 0 / 2 / 0 / 0 |
| VPN | 6 | 25 % (4) → 75 % (4) | 20 % (5) → 60 % (5) | 4 / 0 / 0 / 0 / 2 |
| DNS | 9 | 50 % (9) → 89 % (9) | 56 % (8) → 88 % (8) | 8 / 0 / 1 / 0 / 0 |
| QoS | 3 | 33 % (3) → 100 % (3) | 33 % (3) → 100 % (3) | 3 / 0 / 0 / 0 / 0 |
| VLAN/bridge | 3 | 17 % (3) → 67 % (3) | 25 % (2) → 100 % (2) | 2 / 0 / 0 / 0 / 1 |
| Routing | 6 | 50 % (4) → 75 % (4) | 58 % (6) → 75 % (6) | 4 / 1 / 0 / 0 / 1 |
| Services | 8 | 36 % (7) → 64 % (7) | 31 % (8) → 56 % (8) | 4 / 1 / 1 / 0 / 2 |
| Monitoring | 8 | 29 % (7) → 86 % (7) | 38 % (8) → 88 % (8) | 7 / 0 / 0 / 0 / 1 |
| Admin | 9 | 50 % (7) → 93 % (7) | 50 % (9) → 83 % (9) | 7 / 1 / 1 / 0 / 0 |
| Diagnostics | 2 | 0 % (1) → 0 % (1) | 100 % (1) → 100 % (1) | 1 / 0 / 0 / 0 / 1 |
| Access | 2 | 25 % (2) → 100 % (2) | 50 % (1) → 100 % (1) | 2 / 0 / 0 / 0 / 0 |
| **All** | **109** | **42 % (95) → 84 % (95)** | **45 % (102) → 83 % (102)** | **87 / 4 / 5 / 0 / 13** |

Over all 109 rows: 87 built (round 2: 42), 4 partial (12), 5 designed only (16), none missing
(29), 13 not planned (10). Leaving out the not planned rows, as the judge also did: 96 % against
DD-WRT (83 rows) and 92 % against OpenWrt (92 rows).

**How honest these numbers are.** They count code, tests and pages, not a router in a home:
none of the 50 rows batch 5 moved was run on the board (the rule: nothing runs there yet), and
several wait for a board check before they can be trusted (O22: PPPoE on NetworkManager 1.46,
`ipv6.method shared` receiving a prefix, dnsmasq's DNSSEC and nftset, the gatekeeper's marks and
logs on nft 1.0.9, the pool's handover with two dnsmasq on port 67). Two rows need a program the
board does not have yet, which their page says how to install (#84 chrony; #12 the pool's
dnsmasq unit). A judge, not the builders, should re-score: the round-2 judge's 42 % and 45 %
stand as the last independent measure. Against both firmwares, what wick still lacks is mostly
what it decided not to do (13 rows, each with a reason below) and five designs.

Partial (4): #5 LTE modem (USB tethering built; a modem needs ModemManager and a SIM's PIN
guard, never tried: a wrong PIN plan undone and tried again could lock the SIM); #78 multi-WAN
failover (everything up to taking a dead uplink out without the owner, which is the owner's
decision O19); #88 connection watchdog (watching built; acting alone waits for O19); #99
firmware upgrade (packages built; wickd's own update refused until releases are signed with a
pinned key).

Designed only (5), each with the reason on its page: #52 NPTv6/NAT66 (RFC 6296 is
Experimental; with prefix delegation every device has its own address; masquerading ULA out
would cross the gatekeeper's ULA boundary: the owner's decision D-5); #53 6in4 and 6rd (protocol
41 cannot cross the board's double NAT, and NetworkManager has no 6rd); #62 DNS over HTTPS
(neither dnsmasq nor systemd-resolved speaks it; a dnscrypt-proxy way is designed; DNS over TLS
gives the same protection on the path); #82 ACME certificates (later, in hosting); #102 several
admin users (wickd's login, not a job; a home router has one person who answers for it).

Not planned (13), each with the reason on its page: #23 mesh, WDS, repeater bridge (the radio
lists only managed and AP; one radio halves the speed; the routed Wi-Fi uplink is the
repeater); #25 Wi-Fi MAC allow list (a MAC address is easy to copy, K-04); #28 WPS (the PIN is
checked in two halves, about 11,000 guesses, US-CERT VU#723755; push-button lets in whoever
presses first); #43 UPnP IGD, NAT-PMP, PCP (any device could open doors; door forwarding is
explicit); #45 port triggering (door forwarding covers it without guessing from outbound
traffic); #56 OpenVPN and #57 IPsec (WireGuard and Tailscale cover the VPN uses with far less
attack surface); #74 bonding (one built-in and one USB cable port: a bond takes both and needs
an LACP switch, IEEE 802.1AX); #80 dynamic routing (a home router has one road out per uplink);
#85 USB storage, Samba (file sharing is not a router's job here); #87 captive portal for guests
(the guest network is walled; a portal adds a web login without adding safety); #95 SNMP,
collectd (the pages, the journal and remote syslog cover a home's monitoring); #107 speed test
(it needs a third party's servers; the network doctor and the usage page cover the home's
question).

**The 53 rows whose mark changed since the judge's run** (judge's mark → now; where; the builder's record has the tests). Three of them, #38, #101 and #108, were already built in round 2's re-count; batch 5 moved the other 50 and finished #38 and #108:

| # | Feature | Round 2 → now | Where (job › section) | Record |
|---|---|---|---|---|
| 3 | PPPoE | designed only → built | uplink › kind (the PPPoE way, `jobs/uplink/pppoe.rs`) | uplink |
| 5 | LTE modem / USB tethering | missing → partial | uplink › tether (built), uplink › modem (designed) | uplink |
| 6 | MAC clone | designed only → built | uplink › mac-clone | uplink |
| 7 | WAN MTU | missing → built | uplink › mtu | uplink |
| 8 | 802.1Q-tagged WAN | missing → built | uplink › vlan (`wick-uplink-vlan`) | uplink |
| 9 | IPv6 on WAN (DHCPv6, PD client) | designed only → built | uplink › status; ipv6 | uplink |
| 12 | DHCP range and lease time | partial → built | address-pool › Way (the handover to dnsmasq of its own) | lan, integration |
| 14 | Custom DHCP options | missing → built | address-pool › options (and option 42 while the time server runs) | lan, integration |
| 15 | Several LAN subnets with DHCP | partial → built | home-network › networks; address-pool | lan |
| 20 | Several SSIDs (guest SSID) | designed only → built | wireless-network › guest | wifi |
| 22 | 802.11r/k/v | missing → built | wireless-network › roaming | wifi |
| 23 | Mesh, WDS, repeater | missing → not planned | wireless-network › mesh, wds | wifi |
| 26 | Transmit power | missing → built | wireless-network › power | wifi |
| 27 | Site survey | missing → built | wireless-network › scan | wifi |
| 28 | WPS | missing → not planned | wireless-network › wps | wifi |
| 29 | WPA-Enterprise, RADIUS | missing → built | wireless-network › enterprise | wifi |
| 30 | DFS-aware channel choice | partial → built | wireless-network › radio (flags from `iw phy`, O21) | wifi |
| 33 | Forward rules | missing → built | gatekeeper › rules | firewall |
| 35 | Logging of drops | missing → built | gatekeeper › log | firewall |
| 36 | IP sets, country blocking | designed only → built | gatekeeper › ip-sets | firewall |
| 38 | Anti-spoofing (BCP 38) | partial → built | gatekeeper (every inside zone) | firewall |
| 44 | 1:1 NAT, SNAT | designed only → built | address-sharing › one-to-one, snat | firewall |
| 49 | DHCPv6 server | missing → built | ipv6 › dhcpv6 | uplink |
| 50 | Prefix delegation downstream | designed only → built | ipv6 › delegated (the router named as the only name server) | uplink, integration |
| 51 | IPv6 pinholes | designed only → built | door-forwarding › pinholes; the gatekeeper accepts the mark | uplink, firewall, integration |
| 52 | NPTv6, NAT66 | missing → designed only | ipv6 › nptv6 | uplink |
| 53 | 6in4, 6rd | missing → designed only | ipv6 › tunnels | uplink |
| 54 | WireGuard server for phones | partial → built | tunnel (pre-shared keys; WireGuard by handover, Tailscale untouched) | names, integration |
| 55 | VPN client, policy routing, kill switch | partial → built | gatekeeper › marks; road-rules | firewall |
| 58 | Peer config, QR, pre-shared key | missing → built | tunnel › new end | names |
| 61 | DNS over TLS | partial → built | name-lookup › Way (handover) | names |
| 62 | DNS over HTTPS | missing → designed only | name-lookup › doh | names |
| 66 | DNSSEC validation | missing → built | name-lookup | names |
| 67 | Forced DNS redirect | missing → built | name-lookup › forced-dns | names |
| 68 | Per-domain servers | missing → built | name-lookup › forwards | names |
| 70 | Per-device speed limits | missing → built | traffic-shaping › per-device | services |
| 71 | Priority classes, DSCP | missing → built | traffic-shaping › priorities | services |
| 72 | 802.1Q VLAN interfaces | missing → built | home-network › vlans | lan |
| 73 | Several bridges | partial → built | home-network › networks (each zoned by name, isolated by default) | lan, integration |
| 74 | Bonding | missing → not planned | home-network › bonding | lan |
| 77 | Routing by port or protocol | designed only → built | gatekeeper › marks; road-rules (O17) | firewall |
| 84 | NTP server for the LAN | missing → built | time-server (new job; needs chrony) | services, integration |
| 86 | Wake-on-LAN | designed only → built | devices › wake | services |
| 91 | Traffic history (monthly) | designed only → built | usage › history | services |
| 92 | Connection list | designed only → built | usage › conntrack | services |
| 94 | Remote syslog | missing → built | system › logs | services |
| 96 | Realtime graphs | missing → built | wickd's `/graphs` | services |
| 98 | Factory reset | designed only → built | backup › factory-reset (proposals, never a wipe) | services |
| 100 | SSH server and keys | missing → built | admin-access › ssh | services |
| 101 | HTTPS admin | designed only → built | admin-access › https (round 2, A25) | round 2 |
| 102 | Several admin users | missing → designed only | admin-access › users | services |
| 108 | Per-device internet hours | partial → built | access-rules (round 2; the daylight-saving note, batch 5) | firewall |
| 109 | Per-device website blocking | designed only → built | access-rules › sites (O18) | firewall |

(Rows 78, 88 and 99 changed inside their mark: see "Partial" above.)

The judge's ten gaps an expert would miss most
([Top 10 gaps](judging/round2-networking.md#top-10-gaps-an-expert-would-miss-most)), after
batch 5:

1. **A second network and Wi-Fi name for guests.** Built: the home network makes `guest`
   (`br-guest`, its own pool), the wireless page puts the guest Wi-Fi name in it, only behind
   the guest wall; the gatekeeper's first start zones it.
2. **Uplink types: PPPoE, MTU, MAC clone, a provider's VLAN.** Built (uplink); traffic shaping's
   queues come back within a minute when a PPPoE login makes `ppp0` again.
3. **IPv6 from the provider (prefix delegation, DHCPv6, pinholes).** Built (ipv6, door
   forwarding, the gatekeeper's mark), to confirm on a line with IPv6.
4. **VLANs on the home side (802.1Q).** Built (home network › vlans); each network's bridge is a
   gatekeeper zone by name, isolated until the owner says otherwise.
5. **Forward rules by host and port, with drop logging.** Built (gatekeeper › rules, › log).
6. **DNSSEC, forced DNS, DNS over HTTPS; DNS over TLS usable on the board.** Built but DNS over
   HTTPS, which is designed only with the reason.
7. **WireGuard that reaches home, with a pre-shared key and a phone config.** Built (pre-shared
   keys, a new end's config and QR code shown once); home devices behind NetworkManager's shared
   table is still NW-01, said by the plan and the page.
8. **Routing by port or protocol, and a table per uplink.** Built (marks, O17; tables, NW-09);
   IPv6 route costs follow IPv4's.
9. **History and logs off the box.** Built (monthly history, connection list, remote syslog).
10. **Wi-Fi depth: transmit power, 802.11k/v, site survey.** Built.

#### After round 3 (2026-12-01; the integration's re-count, starting from the round-3 networking judge's marks)

**What the judge found.** The round-3 networking judge (commit `1f297f8`,
[Parity summary](judging/round3-networking.md#parity-summary)) re-marked these same 109 rows,
with the same "does the firmware offer it" flags and the same scoring: **77 % against DD-WRT
(95 rows) and 78 % against OpenWrt (102 rows)**, where "After batch 5" claimed 84 % and 83 %. On
the judge's own, longer list of 145 rows: **73 % against DD-WRT (122 rows) and 72 % against
OpenWrt (136 rows)**, or 83 % and 79 % leaving out its 16 rows not planned. The judge marked 12
of these rows lower than the builders, each from built to partial: #3, #8, #33, #40, #41, #42,
#44, #46, #54, #55, #81, #84
([Differences from the project's claim](judging/round3-networking.md#differences-from-the-projects-claim)).
The gap was in the marks, not the sums: scored this file's way, the judge's marks give 77.4 % and
77.9 %, the judge's own figures.

**How this re-count was made.** It starts from the judge's marks, not the builders', and moves
a row only where the round-3 fixes (`docs/judging/round3-fixes-ways.md`, `-names.md`,
`-trust.md`, `-ui.md`, and the integration commits after them) let the feature be planned on the
board. In practice that means on the simulated board, from the recorded board answers, with
nothing refused. A row with a precondition still unmet, or a gap still open, stays partial.
Nothing here ran on the board.

**Rows whose mark moved since the judge** (5, each partial → built):

| # | Feature | Judge | Now | Why | Evidence |
|---|---|---|---|---|---|
| 3 | PPPoE | partial | built | The uplink's three ways (cable, PPPoE, someone else's Wi-Fi) now hand over in one plan, so PPPoE can be chosen, not only adopted. A login or a Wi-Fi leaves by keeping its profile and password with `autoconnect no`; a cable leaves by keeping only the link, so a login runs on its port. `way=pppoe` from the page or MCP makes a real plan on the recorded board, applied and undone on the simulated board. The MSS clamp the judge also missed can now be planned (#46). | NW3-06; `jobs/uplink/mod.rs` `park_profile`, `cable.rs`, `pppoe.rs`, `wifi_client.rs`; tests `uplink::handover_tests::*` (7) |
| 8 | 802.1Q-tagged WAN | partial | built | Every file under `/etc/NetworkManager/system-connections/` is written 0600, secret or not, so NetworkManager loads the provider VLAN's profile `wick-uplink-vlan`. | NW3-04, WB3-17; `packages/router/src/linux.rs` `OWNER_ONLY_FOLDERS` (integration commit `0f535bc`) |
| 46 | MSS clamping | partial | built | Address sharing hands over from NetworkManager's masquerade to wick's own table in one plan while NetworkManager keeps sharing; that plan can turn the packet-size fix on, and it is ready on the recorded board. The clamp is a forward chain of its own at mangle priority, ahead of NetworkManager's filter, so the shared table does not stop it. | NW3-01 (step 2 of the way out of shared mode); `jobs/address_sharing/wick_table.rs`, test `on_the_board_sharing_moves_to_wicks_table_in_one_plan_while_networkmanager_keeps_sharing` |
| 55 | VPN client, policy routing, kill switch | partial | built | Both of the judge's reasons are fixed. A road mark may name a device by its hardware address (`ether saddr`), which holds its IPv4 and its IPv6 alike, and road rules refuse an IPv4-only kill switch while a home network holds public IPv6. WireGuard can have a road map of its own (`route-table`, `never-default`, no automatic default route), so a provider's `0.0.0.0/0` end carries only the devices road rules send there. On the board's way (NetworkManager's shared mode), NetworkManager's own masquerade covers `wg0`. | NW3-08; `jobs/gatekeeper/nftables.rs` (`Endpoint::Device`, commit `c61a3a4`), `jobs/road_rules/mod.rs` `ipv6_leaks`, `jobs/tunnel/wireguard_nm.rs` `route_table`; tests `a_road_for_a_device_by_its_hardware_address_marks_both_families`, `an_ipv4_kill_switch_is_refused_while_the_home_has_public_ipv6_unless_an_ipv6_rule_holds_it_too`, `an_end_that_may_use_everything_in_a_road_map_of_its_own_needs_no_full_tunnel_switch_and_never_becomes_the_road_out` |
| 84 | NTP server for the LAN | partial | built (needs chrony on the board, as before) | chrony's file puts the network's name on a comment line of its own above each `allow` line, so chronyd takes it and wick reads it back; the address pool then adds DHCP option 42 pointing at the router. | NW3-05; `jobs/time_server/chrony.rs` `drop_in_text`, `programs/chrony.rs` `allowed`, `file_problems`; test `the_written_file_is_one_chronyd_takes_and_the_address_pool_reads_back_as_served` |

**Rows that stay partial, and what moved under them.**

- **#33 forward rules, #40 port forward, #41 DMZ, #42 hairpin NAT, #44 1:1 NAT and SNAT, #54
  WireGuard server for phones** (NW3-01). The way out of NetworkManager's shared mode now exists:
  three plans in order, each its own handover, each checked against what the machine shows.
  (1) The address pool hands its lending to its own dnsmasq. (2) Address sharing hands over to
  wick's table. (3) The home network moves to a new way, `nm-routed` (`ipv4.method manual` on
  `wick-lan`; the address and leases kept; IPv4 forwarding kept at boot by
  `/etc/sysctl.d/90-wick-home-routed.conf`), refused until (1) and (2) run. Each plan is made on
  the simulated board (step 3 with the recorded answers changed as if 1 and 2 had run); the
  chain has not run end to end, there or on the board. And today it costs something: on a routed
  bridge, names are answered by the pool's dnsmasq without name lookup's settings (servers,
  DNSSEC, rebinding protection, local names), and the IPv6 job's announcements stop, until those
  two jobs have a way for a routed bridge. Step 2 alone does not open these rows: NetworkManager's
  shared table still turns away new connections into `br-wick`, and its masquerade may match
  before wick's rewriting rules.
- **#81 dynamic DNS**: unchanged (two providers, no AAAA record, no custom update address).

**Rows already built whose note changed this round** (marks unchanged): #26 transmit power (the
cap is the radio's, `iw phy <phy> set txpower limit`, so the guest network is capped too,
NW3-16); #29 WPA-Enterprise (the old Wi-Fi password no longer shows in a plan, NW3-02; the router
named to the server, a second server and accounting, NW3-22; a RADIUS server on the router is
still not planned, and the FreeRADIUS item says so, NW3-23); #66 DNSSEC (refused with fewer than
150 names remembered, NW3-07); #67 forced DNS (every home network, the guest's too; IPv6
questions to other servers refused, NW3-09); #15, #49, #50, #73 (IPv6 and a second shared
network are refused together, in both orders, instead of breaking each other, NW3-03). Partial
#78 multi-WAN failover gained arrival marks: replies to a door on a spare uplink leave by that
uplink (NW3-10). Not planned #45 port triggering keeps its mark with a corrected reason (NW3-23).

**The numbers now.** Same 109 rows, flags and scoring: 80 built, 11 partial, 5 designed only,
none missing, 13 not planned. Only four categories moved; the other twelve are as the judge
counted them (round-3 report, Parity summary).

| Category | Rows | vs DD-WRT, judge → now | vs OpenWrt, judge → now | Now: built / partial / designed only / missing / not planned |
|---|---|---|---|---|
| WAN | 10 | 83 % (9) → 94 % (9) | 85 % (10) → 95 % (10) | 9 / 1 / 0 / 0 / 0 |
| NAT | 8 | 44 % (8) → 50 % (8) | 50 % (6) → 58 % (6) | 2 / 4 / 0 / 0 / 2 |
| VPN | 6 | 50 % (4) → 62 % (4) | 40 % (5) → 50 % (5) | 3 / 1 / 0 / 0 / 2 |
| Services | 8 | 50 % (7) → 57 % (7) | 44 % (8) → 50 % (8) | 3 / 2 / 1 / 0 / 2 |
| The other 12 | 77 | unchanged | unchanged | 63 / 3 / 4 / 0 / 7 |
| **All** | **109** | **77 % (95) → 80 % (95)** | **78 % (102) → 80 % (102)** | **80 / 11 / 5 / 0 / 13** |

Leaving out the 13 not planned on purpose: 92 % against DD-WRT (83 rows) and 89 % against
OpenWrt (92 rows). These are the integration's marks, not a judge's; the round-3 judge's 77 %
and 78 % stay the last independent measure.

**What still holds the number down.** Six rows wait for the way out of shared mode, which has
not run on a board and today trades name lookup's settings and IPv6 announcements for open doors
(NW3-01); four more are partial for older reasons (a mobile modem, failover and a watchdog that
act without the owner, O19, and a signed wickd self-update), plus dynamic DNS's two providers;
five features are designs only and thirteen are left out on purpose. Every row that moved here
also still waits for its board check: PPPoE and the VLAN profile on NetworkManager 1.46, chronyd
taking the file, NetworkManager honouring WireGuard's own road map, and the gatekeeper's marks on
nft 1.0.9.

### 3.4 Drop-in for DD-WRT (A146, 2026-12-01)

Added by the drop-in plan ([dropin/dd-wrt.md](dropin/dd-wrt.md)); nothing above changed.

| Item | Job › section | Status |
|---|---|---|
| Settings from DD-WRT (`nvram show` text or `nvrambak.bin`) | backup (a link on its page) → `/import/dd-wrt`; MCP `import_dd_wrt` (scope plan) | built: 47 names plus about 23 per radio fill 54 fields of 13 jobs, one plan per job, never applied unseen; every other name listed with why (dropin/dd-wrt.md 10) |
| A wick image per router model (flash, keep working, a way back) | the hardware layer, not a job | not built: base, devices and first targets proposed (dropin/dd-wrt.md 4 to 7, 9) |
| One-step install as a service (`wickd install`, a `.deb`, an image recipe) | wickd, not a job | built: `wickd install` (F-55, A170), not yet run on Linux or the board; a `.deb` and an image recipe come after it (dropin/dd-wrt.md 2) |

The 20 DD-WRT items not planned (2.1) and the checklist's 13 not planned, 11 partial and 5
designed-only rows (3.3), classified for a drop-in claim: 9 needed (each with a proposal), 7
later, 3 not needed (DD-WRT lacks them too), the rest rightly never
([dropin/dd-wrt.md 8](dropin/dd-wrt.md#8-the-parity-gaps-for-a-drop-in-claim)).

---

## 4. Build order

This part is the plan as written on 2026-11-30, kept for the record. All four batches were
built and joined on 2026-11-30 (architecture A26); round-2 fixes followed on 2026-12-01.

Batch 0 is the writer already on these files: **wireless-network, address-pool, devices,
road-map** (in progress). They stay with that writer. Suggested second ways for them, both on the
board: wireless-network (hostapd file, NM access-point profile) and address-pool (NM shared
pool, dnsmasq drop-in for fixed addresses).

The 23 planned jobs split into four batches for four parallel writers. Each batch shares one
piece of machinery, so its writer builds that piece once. Inside a batch, jobs are in writing
order: prerequisites first, then T1, T2, T3.

| Batch | Shared machinery | Jobs in order | Two ways now | One way now |
|---|---|---|---|---|
| 1 Firewall family | nftables: wick-owned `inet` tables, `nft -c -f` then one `nft -f` transaction, boot restore before links (B-02, B-11); `programs/nft.rs` reader | gatekeeper (T2/T3, first: zones and default policy), door-forwarding (T1), address-sharing (T3), access-rules (T2), usage (T2), guest-network (T2) | **address-sharing**: NM shared masquerade (adopt) / wick table · **usage**: link counters / per-device nft counters | gatekeeper (wick tables), door-forwarding (by hand; DMZ is a setting of it), access-rules (device rules with time windows), guest-network (own network) |
| 2 Links and roads | NetworkManager profiles through `nmcli` (keyfiles for secrets, F-07) and `ip -j` readers (`programs/nmcli.rs`, `programs/ip.rs` exist); one shared address-plan overlap check (N-04) | uplink (T1), home-network (T2), ipv6 (T2), tunnel (T2), road-rules (T3), load-balancing (T3) | **uplink**: cable / someone else's Wi-Fi · **tunnel**: WireGuard through NM / Tailscale | home-network (NM bridge, shared), ipv6 (NM shared + ULA), road-rules (rules + marks), load-balancing (failover by metric) |
| 3 Names and queues | dnsmasq configuration (NM's instance and its drop-ins; SIGHUP vs re-activation) and `tc` | name-lookup (T2), blocklist (T2), traffic-shaping (T2), diagnostics (T2), hosting (T2/T3) | **name-lookup**: plain upstream / DoT through systemd-resolved · **traffic-shaping**: CAKE / HTB + fq_codel, picked by the kernel's modules | blocklist (DNS sinkhole), diagnostics (tools; doctor after batch 2), hosting (dynamic DNS over HTTPS) |
| 4 Housekeeping and watchers | wickd's own files and systemd (`systemctl`, `timedatectl`, `hostnamectl`, `journalctl`, `apt`); native probes; `server/` for login | admin-access (T1), software (T1), system (T1), backup (T2), health-checks (T3), schedules (T2/T3) | **schedules**: systemd timers / wickd's own clock | admin-access (wickd login), software (apt), system (systemd tools), backup (encrypted archive), health-checks (native probes) |

Sizes: 6, 6, 5, 6. Seven jobs get two ways now, enough to prove the job/way seam in every batch.

Cross-batch dependencies, so writers can order their work:

- door-forwarding needs address-pool › fixed (batch 0).
- guest-network needs wireless-network › networks (batch 0) and a second network from home-network (batch 2); batch 1 writes it last.
- load-balancing needs health-checks' probes (batch 4); batch 4 writes the probe code before its pages, or load-balancing goes last in batch 2.
- access-rules › sites needs name-lookup's dnsmasq (batch 3).
- diagnostics › doctor reads uplink and home-network facts (batch 2).
- hosting › reach-from-outside compares door-forwarding (batch 1) and tunnel (batch 2).
- schedules › wifi-off drives wireless-network; backup covers every job's settings file.
- admin-access shares `server/` with whoever writes the server.

### 4.1 Questions for architecture.md

Decisions this plan leans on but does not make. All five are now answered in
[architecture.md](architecture.md): 1 by A22 (one table per job), 2 by A23 (no; jobs meet on the
machine), 3 by A24 (NetworkManager's dnsmasq, with wick's drop-in folders), 4 by A25 (replaced on
2026-12-01: TLS on every listener that is not loopback, Tailscale's included), 5 by fixing the
order (2.2 and `sidebar.json` follow LuCI's).

1. **One nftables table per job, or one table with a section per job?** Separate tables (each
   loaded in one shared transaction) keep each job's file its own; it works because a drop in
   any table wins, provided the gatekeeper accepts `ct status dnat` for door-forwarding.
2. **Can a job read another job's settings?** guest-network needs the gatekeeper to put
   `br-guest` in the guest zone (B-10).
3. **Who runs dnsmasq: NM's shared mode or wick?** The drop-in path keeps NM but is unverified
   on 1.46; the take-over is one high-impact change that address-pool, name-lookup and blocklist
   should make together.
4. **Admin over Tailscale and C-11.** Architecture A7 allows Tailscale listening; the standard
   asks for TLS on any non-LAN path.
5. **Sidebar order.** Architecture.md lists the side menu as "Status, System, Network, …"; LuCI's
   real order is Status, System, Services, Network, VPN, Statistics, Log out.

---

## References

Research files: [parity-sources](research/parity-sources.md),
[networking-sources](research/networking-sources.md), [standard](standard.md). DD-WRT links are
pinned to mirror commit `4590aab`; LuCI links to 24.10 `aa4865e`, 25.12 `a3a5e96`, master
`50e4585`. All below are from parity-sources §6 except [l-ui-sort].

[dd-menu]: https://github.com/mirror/dd-wrt/blob/4590aabbd4605bcf98d131efc28621f8d6af46e7/src/router/httpd/visuals/menu.c
[dd-en]: https://github.com/mirror/dd-wrt/blob/4590aabbd4605bcf98d131efc28621f8d6af46e7/src/router/kromo/dd-wrt/lang_pack/english.js
[dd-index]: https://github.com/mirror/dd-wrt/blob/4590aabbd4605bcf98d131efc28621f8d6af46e7/src/router/kromo/dd-wrt/index.asp
[dd-dhcp-c]: https://github.com/mirror/dd-wrt/blob/4590aabbd4605bcf98d131efc28621f8d6af46e7/src/router/httpd/visuals/dhcp.c
[dd-ddwrt-c]: https://github.com/mirror/dd-wrt/blob/4590aabbd4605bcf98d131efc28621f8d6af46e7/src/router/httpd/visuals/dd-wrt.c
[dd-ipv6]: https://github.com/mirror/dd-wrt/blob/4590aabbd4605bcf98d131efc28621f8d6af46e7/src/router/ipv6/ipv6.ipv6config
[dd-ddns]: https://github.com/mirror/dd-wrt/blob/4590aabbd4605bcf98d131efc28621f8d6af46e7/src/router/kromo/dd-wrt/DDNS.asp
[dd-ddns-svc]: https://github.com/mirror/dd-wrt/blob/4590aabbd4605bcf98d131efc28621f8d6af46e7/src/router/services/services/ddns.c
[dd-wanmac]: https://github.com/mirror/dd-wrt/blob/4590aabbd4605bcf98d131efc28621f8d6af46e7/src/router/kromo/dd-wrt/WanMAC.asp
[dd-routing]: https://github.com/mirror/dd-wrt/blob/4590aabbd4605bcf98d131efc28621f8d6af46e7/src/router/kromo/dd-wrt/Routing.asp
[dd-vlan]: https://github.com/mirror/dd-wrt/blob/4590aabbd4605bcf98d131efc28621f8d6af46e7/src/router/kromo/dd-wrt/Vlan.asp
[dd-networking]: https://github.com/mirror/dd-wrt/blob/4590aabbd4605bcf98d131efc28621f8d6af46e7/src/router/kromo/dd-wrt/Networking.asp
[dd-portsetup]: https://github.com/mirror/dd-wrt/blob/4590aabbd4605bcf98d131efc28621f8d6af46e7/src/router/httpd/visuals/portsetup.c
[dd-bonding]: https://github.com/mirror/dd-wrt/blob/4590aabbd4605bcf98d131efc28621f8d6af46e7/src/router/httpd/visuals/bonding.c
[dd-mdhcp]: https://github.com/mirror/dd-wrt/blob/4590aabbd4605bcf98d131efc28621f8d6af46e7/src/router/httpd/visuals/mdhcp.c
[dd-ipvs]: https://github.com/mirror/dd-wrt/blob/4590aabbd4605bcf98d131efc28621f8d6af46e7/src/router/httpd/visuals/ipvs.c
[dd-eop]: https://github.com/mirror/dd-wrt/blob/4590aabbd4605bcf98d131efc28621f8d6af46e7/src/router/httpd/visuals/eoptunnel.c
[dd-wlbasic]: https://github.com/mirror/dd-wrt/blob/4590aabbd4605bcf98d131efc28621f8d6af46e7/src/router/kromo/dd-wrt/Wireless_Basic.asp
[dd-wpa]: https://github.com/mirror/dd-wrt/blob/4590aabbd4605bcf98d131efc28621f8d6af46e7/src/router/kromo/dd-wrt/WL_WPATable.asp
[dd-roaming]: https://github.com/mirror/dd-wrt/blob/4590aabbd4605bcf98d131efc28621f8d6af46e7/src/router/httpd/visuals/roaming.c
[dd-wlmac]: https://github.com/mirror/dd-wrt/blob/4590aabbd4605bcf98d131efc28621f8d6af46e7/src/router/kromo/dd-wrt/Wireless_MAC.asp
[dd-wladv]: https://github.com/mirror/dd-wrt/blob/4590aabbd4605bcf98d131efc28621f8d6af46e7/src/router/kromo/dd-wrt/Wireless_Advanced.asp
[dd-wds]: https://github.com/mirror/dd-wrt/blob/4590aabbd4605bcf98d131efc28621f8d6af46e7/src/router/kromo/dd-wrt/Wireless_WDS.asp
[dd-mac80211]: https://github.com/mirror/dd-wrt/blob/4590aabbd4605bcf98d131efc28621f8d6af46e7/src/router/services/networking/wifi/mac80211.c
[dd-mod-dhcpd]: https://github.com/mirror/dd-wrt/blob/4590aabbd4605bcf98d131efc28621f8d6af46e7/src/router/udhcpd/config/dhcpd.webservices
[dd-mod-sshd]: https://github.com/mirror/dd-wrt/blob/4590aabbd4605bcf98d131efc28621f8d6af46e7/src/router/dropbear/config/sshd.webservices
[dd-mod-syslog]: https://github.com/mirror/dd-wrt/blob/4590aabbd4605bcf98d131efc28621f8d6af46e7/src/router/syslog/syslog.webservices
[dd-mod-ttraff]: https://github.com/mirror/dd-wrt/blob/4590aabbd4605bcf98d131efc28621f8d6af46e7/src/router/ttraff/ttraff.webservices
[dd-mod-rstats]: https://github.com/mirror/dd-wrt/blob/4590aabbd4605bcf98d131efc28621f8d6af46e7/src/router/rstats/config/rstats.webservices
[dd-mod-rflow]: https://github.com/mirror/dd-wrt/blob/4590aabbd4605bcf98d131efc28621f8d6af46e7/src/router/rflow/config/rflow.webservices
[dd-mod-snmp]: https://github.com/mirror/dd-wrt/blob/4590aabbd4605bcf98d131efc28621f8d6af46e7/src/router/snmp/config/snmp.webservices
[dd-mod-zabbix]: https://github.com/mirror/dd-wrt/blob/4590aabbd4605bcf98d131efc28621f8d6af46e7/src/router/zabbix/config/zabbix.webservices
[dd-mod-chrony]: https://github.com/mirror/dd-wrt/blob/4590aabbd4605bcf98d131efc28621f8d6af46e7/src/router/chrony/config/chronyd.webservices
[dd-mod-tor]: https://github.com/mirror/dd-wrt/blob/4590aabbd4605bcf98d131efc28621f8d6af46e7/src/router/tor/config/tor.webservices
[dd-mod-smcroute]: https://github.com/mirror/dd-wrt/blob/4590aabbd4605bcf98d131efc28621f8d6af46e7/src/router/smcroute/config/smcrouted.webservices
[dd-mod-pppoerelay]: https://github.com/mirror/dd-wrt/blob/4590aabbd4605bcf98d131efc28621f8d6af46e7/src/router/rp-pppoe/config/pppoe-relay.webservices
[dd-mod-hwmon]: https://github.com/mirror/dd-wrt/blob/4590aabbd4605bcf98d131efc28621f8d6af46e7/src/router/hwmon/hwmon.webservices
[dd-mod-lighttpd]: https://github.com/mirror/dd-wrt/blob/4590aabbd4605bcf98d131efc28621f8d6af46e7/src/router/lighttpd/configs/lighttpd.webservices
[dd-mod-mactelnet]: https://github.com/mirror/dd-wrt/blob/4590aabbd4605bcf98d131efc28621f8d6af46e7/src/router/mactelnet/config/mactelnet.webservices
[dd-mod-lltd]: https://github.com/mirror/dd-wrt/blob/4590aabbd4605bcf98d131efc28621f8d6af46e7/src/router/lltd/config/lltd.webservices
[dd-pppoesrv]: https://github.com/mirror/dd-wrt/blob/4590aabbd4605bcf98d131efc28621f8d6af46e7/src/router/kromo/dd-wrt/PPPoE_Server.asp
[dd-pptp]: https://github.com/mirror/dd-wrt/blob/4590aabbd4605bcf98d131efc28621f8d6af46e7/src/router/kromo/dd-wrt/PPTP.asp
[dd-mod-ovpn]: https://github.com/mirror/dd-wrt/blob/4590aabbd4605bcf98d131efc28621f8d6af46e7/src/router/openvpn/config/openvpn.webvpn
[dd-mod-ovpncl]: https://github.com/mirror/dd-wrt/blob/4590aabbd4605bcf98d131efc28621f8d6af46e7/src/router/openvpn/config/openvpncl.webvpn
[dd-mod-softether]: https://github.com/mirror/dd-wrt/blob/4590aabbd4605bcf98d131efc28621f8d6af46e7/src/router/softether/config/softether.webvpn
[dd-mod-usb]: https://github.com/mirror/dd-wrt/blob/4590aabbd4605bcf98d131efc28621f8d6af46e7/src/router/usb/usb.webusb
[dd-mod-samba4]: https://github.com/mirror/dd-wrt/blob/4590aabbd4605bcf98d131efc28621f8d6af46e7/src/router/samba4/config/samba4.webnas
[dd-mod-minidlna]: https://github.com/mirror/dd-wrt/blob/4590aabbd4605bcf98d131efc28621f8d6af46e7/src/router/minidlna/config/minidlna.webnas
[dd-mod-privoxy]: https://github.com/mirror/dd-wrt/blob/4590aabbd4605bcf98d131efc28621f8d6af46e7/src/router/privoxy/configs/privoxy.webproxy
[dd-speedchecker]: https://github.com/mirror/dd-wrt/blob/4590aabbd4605bcf98d131efc28621f8d6af46e7/src/router/kromo/dd-wrt/Speedchecker.asp
[dd-firewall]: https://github.com/mirror/dd-wrt/blob/4590aabbd4605bcf98d131efc28621f8d6af46e7/src/router/kromo/dd-wrt/Firewall.asp
[dd-mod-notifier]: https://github.com/mirror/dd-wrt/blob/4590aabbd4605bcf98d131efc28621f8d6af46e7/src/router/conntrack/notifier.websecurity
[dd-vpnpass]: https://github.com/mirror/dd-wrt/blob/4590aabbd4605bcf98d131efc28621f8d6af46e7/src/router/kromo/dd-wrt/VPN.asp
[dd-fw-c]: https://github.com/mirror/dd-wrt/blob/4590aabbd4605bcf98d131efc28621f8d6af46e7/src/router/services/networking/generic/firewall.c
[dd-filters]: https://github.com/mirror/dd-wrt/blob/4590aabbd4605bcf98d131efc28621f8d6af46e7/src/router/kromo/dd-wrt/Filters.asp
[dd-fwdspec]: https://github.com/mirror/dd-wrt/blob/4590aabbd4605bcf98d131efc28621f8d6af46e7/src/router/kromo/dd-wrt/ForwardSpec.asp
[dd-fwd]: https://github.com/mirror/dd-wrt/blob/4590aabbd4605bcf98d131efc28621f8d6af46e7/src/router/kromo/dd-wrt/Forward.asp
[dd-fwdip]: https://github.com/mirror/dd-wrt/blob/4590aabbd4605bcf98d131efc28621f8d6af46e7/src/router/kromo/dd-wrt/ForwardIP.asp
[dd-trig]: https://github.com/mirror/dd-wrt/blob/4590aabbd4605bcf98d131efc28621f8d6af46e7/src/router/kromo/dd-wrt/Triggering.asp
[dd-upnp]: https://github.com/mirror/dd-wrt/blob/4590aabbd4605bcf98d131efc28621f8d6af46e7/src/router/kromo/dd-wrt/UPnP.asp
[dd-upnp-svc]: https://github.com/mirror/dd-wrt/blob/4590aabbd4605bcf98d131efc28621f8d6af46e7/src/router/services/services/upnp.c
[dd-dmz]: https://github.com/mirror/dd-wrt/blob/4590aabbd4605bcf98d131efc28621f8d6af46e7/src/router/kromo/dd-wrt/DMZ.asp
[dd-qos]: https://github.com/mirror/dd-wrt/blob/4590aabbd4605bcf98d131efc28621f8d6af46e7/src/router/kromo/dd-wrt/QoS.asp
[dd-qos-c]: https://github.com/mirror/dd-wrt/blob/4590aabbd4605bcf98d131efc28621f8d6af46e7/src/router/services/networking/generic/qos.c
[dd-p2p]: https://github.com/mirror/dd-wrt/blob/4590aabbd4605bcf98d131efc28621f8d6af46e7/src/router/kromo/dd-wrt/P2P.asp
[dd-mgmt]: https://github.com/mirror/dd-wrt/blob/4590aabbd4605bcf98d131efc28621f8d6af46e7/src/router/kromo/dd-wrt/Management.asp
[dd-base]: https://github.com/mirror/dd-wrt/blob/4590aabbd4605bcf98d131efc28621f8d6af46e7/opt/etc/config/base.webconfig
[dd-mod-netset]: https://github.com/mirror/dd-wrt/blob/4590aabbd4605bcf98d131efc28621f8d6af46e7/src/router/networksettings/networksettings.webconfig
[dd-alive]: https://github.com/mirror/dd-wrt/blob/4590aabbd4605bcf98d131efc28621f8d6af46e7/src/router/kromo/dd-wrt/Alive.asp
[dd-mod-sched]: https://github.com/mirror/dd-wrt/blob/4590aabbd4605bcf98d131efc28621f8d6af46e7/src/router/scheduler/schedulerb.webalive
[dd-mod-wdswd]: https://github.com/mirror/dd-wrt/blob/4590aabbd4605bcf98d131efc28621f8d6af46e7/src/router/wdswatchdog/wdswatchdog.webalive
[dd-mod-proxywd]: https://github.com/mirror/dd-wrt/blob/4590aabbd4605bcf98d131efc28621f8d6af46e7/src/router/proxywatchdog/proxywatchdog.webalive
[dd-sysctl]: https://github.com/mirror/dd-wrt/blob/4590aabbd4605bcf98d131efc28621f8d6af46e7/src/router/kromo/dd-wrt/Sysctl.asp
[dd-diag]: https://github.com/mirror/dd-wrt/blob/4590aabbd4605bcf98d131efc28621f8d6af46e7/src/router/kromo/dd-wrt/Diagnostics.asp
[dd-wol]: https://github.com/mirror/dd-wrt/blob/4590aabbd4605bcf98d131efc28621f8d6af46e7/src/router/kromo/dd-wrt/Wol.asp
[dd-factory]: https://github.com/mirror/dd-wrt/blob/4590aabbd4605bcf98d131efc28621f8d6af46e7/src/router/kromo/dd-wrt/Factory_Defaults.asp
[dd-upgrade]: https://github.com/mirror/dd-wrt/blob/4590aabbd4605bcf98d131efc28621f8d6af46e7/src/router/kromo/dd-wrt/Upgrade.asp
[dd-backup]: https://github.com/mirror/dd-wrt/blob/4590aabbd4605bcf98d131efc28621f8d6af46e7/src/router/kromo/dd-wrt/config.asp
[dd-st-router]: https://github.com/mirror/dd-wrt/blob/4590aabbd4605bcf98d131efc28621f8d6af46e7/src/router/kromo/dd-wrt/Status_Router.asp
[dd-st-inet]: https://github.com/mirror/dd-wrt/blob/4590aabbd4605bcf98d131efc28621f8d6af46e7/src/router/kromo/dd-wrt/Status_Internet.asp
[dd-st-lan]: https://github.com/mirror/dd-wrt/blob/4590aabbd4605bcf98d131efc28621f8d6af46e7/src/router/kromo/dd-wrt/Status_Lan.asp
[dd-st-wl]: https://github.com/mirror/dd-wrt/blob/4590aabbd4605bcf98d131efc28621f8d6af46e7/src/router/kromo/dd-wrt/Status_Wireless.asp
[dd-st-ovpn]: https://github.com/mirror/dd-wrt/blob/4590aabbd4605bcf98d131efc28621f8d6af46e7/src/router/kromo/dd-wrt/Status_OpenVPN.asp
[dd-st-bw]: https://github.com/mirror/dd-wrt/blob/4590aabbd4605bcf98d131efc28621f8d6af46e7/src/router/kromo/dd-wrt/Status_Bandwidth.asp
[dd-syslog]: https://github.com/mirror/dd-wrt/blob/4590aabbd4605bcf98d131efc28621f8d6af46e7/src/router/kromo/dd-wrt/Syslog.asp
[dd-crashlog]: https://github.com/mirror/dd-wrt/blob/4590aabbd4605bcf98d131efc28621f8d6af46e7/src/router/kromo/dd-wrt/Crashlog.asp
[dd-gpio]: https://github.com/mirror/dd-wrt/blob/4590aabbd4605bcf98d131efc28621f8d6af46e7/src/router/kromo/dd-wrt/Gpio.asp
[l-base]: https://github.com/openwrt/luci/blob/aa4865e8e6472d6ba68e541688065fc2235bbd83/modules/luci-base/root/usr/share/luci/menu.d/luci-base.json
[l-ui-sort]: https://github.com/openwrt/luci/blob/aa4865e8e6472d6ba68e541688065fc2235bbd83/modules/luci-base/htdocs/luci-static/resources/ui.js
[l-status-2410]: https://github.com/openwrt/luci/blob/aa4865e8e6472d6ba68e541688065fc2235bbd83/modules/luci-mod-status/root/usr/share/luci/menu.d/luci-mod-status.json
[l-status-include]: https://github.com/openwrt/luci/tree/aa4865e8e6472d6ba68e541688065fc2235bbd83/modules/luci-mod-status/htdocs/luci-static/resources/view/status/include
[l-system-2410]: https://github.com/openwrt/luci/blob/aa4865e8e6472d6ba68e541688065fc2235bbd83/modules/luci-mod-system/root/usr/share/luci/menu.d/luci-mod-system.json
[l-network-2410]: https://github.com/openwrt/luci/blob/aa4865e8e6472d6ba68e541688065fc2235bbd83/modules/luci-mod-network/root/usr/share/luci/menu.d/luci-mod-network.json
[l-network-2512]: https://github.com/openwrt/luci/blob/a3a5e96149f527eebdb40e7ef50d7f78ce27e2f2/modules/luci-mod-network/root/usr/share/luci/menu.d/luci-mod-network.json
[l-v-system]: https://github.com/openwrt/luci/blob/aa4865e8e6472d6ba68e541688065fc2235bbd83/modules/luci-mod-system/htdocs/luci-static/resources/view/system/system.js
[l-v-flash]: https://github.com/openwrt/luci/blob/aa4865e8e6472d6ba68e541688065fc2235bbd83/modules/luci-mod-system/htdocs/luci-static/resources/view/system/flash.js
[l-v-mounts]: https://github.com/openwrt/luci/blob/aa4865e8e6472d6ba68e541688065fc2235bbd83/modules/luci-mod-system/htdocs/luci-static/resources/view/system/mounts.js
[l-v-dropbear]: https://github.com/openwrt/luci/blob/aa4865e8e6472d6ba68e541688065fc2235bbd83/modules/luci-mod-system/htdocs/luci-static/resources/view/system/dropbear.js
[l-v-uhttpd-sys]: https://github.com/openwrt/luci/blob/aa4865e8e6472d6ba68e541688065fc2235bbd83/modules/luci-mod-system/htdocs/luci-static/resources/view/system/uhttpd.js
[l-v-interfaces]: https://github.com/openwrt/luci/blob/aa4865e8e6472d6ba68e541688065fc2235bbd83/modules/luci-mod-network/htdocs/luci-static/resources/view/network/interfaces.js
[l-tools-network]: https://github.com/openwrt/luci/blob/aa4865e8e6472d6ba68e541688065fc2235bbd83/modules/luci-mod-network/htdocs/luci-static/resources/tools/network.js
[l-v-wireless]: https://github.com/openwrt/luci/blob/aa4865e8e6472d6ba68e541688065fc2235bbd83/modules/luci-mod-network/htdocs/luci-static/resources/view/network/wireless.js
[l-v-switch]: https://github.com/openwrt/luci/blob/aa4865e8e6472d6ba68e541688065fc2235bbd83/modules/luci-mod-network/htdocs/luci-static/resources/view/network/switch.js
[l-v-routes]: https://github.com/openwrt/luci/blob/aa4865e8e6472d6ba68e541688065fc2235bbd83/modules/luci-mod-network/htdocs/luci-static/resources/view/network/routes.js
[l-v-dhcp-2410]: https://github.com/openwrt/luci/blob/aa4865e8e6472d6ba68e541688065fc2235bbd83/modules/luci-mod-network/htdocs/luci-static/resources/view/network/dhcp.js
[l-v-dhcp-2512]: https://github.com/openwrt/luci/blob/a3a5e96149f527eebdb40e7ef50d7f78ce27e2f2/modules/luci-mod-network/htdocs/luci-static/resources/view/network/dhcp.js
[l-v-dns-2512]: https://github.com/openwrt/luci/blob/a3a5e96149f527eebdb40e7ef50d7f78ce27e2f2/modules/luci-mod-network/htdocs/luci-static/resources/view/network/dns.js
[l-v-diag]: https://github.com/openwrt/luci/blob/aa4865e8e6472d6ba68e541688065fc2235bbd83/modules/luci-mod-network/htdocs/luci-static/resources/view/network/diagnostics.js
[l-protocols-2410]: https://github.com/openwrt/luci/tree/aa4865e8e6472d6ba68e541688065fc2235bbd83/protocols
[l-wg]: https://github.com/openwrt/luci/tree/aa4865e8e6472d6ba68e541688065fc2235bbd83/protocols/luci-proto-wireguard
[l-collections]: https://github.com/openwrt/luci/tree/aa4865e8e6472d6ba68e541688065fc2235bbd83/collections
[l-tree-2410]: https://github.com/openwrt/luci/tree/aa4865e8e6472d6ba68e541688065fc2235bbd83/applications
[l-tree-master]: https://github.com/openwrt/luci/tree/50e4585f1064f27edb054f7469d6751e3b5fef1b/applications
[l-menus-2410]: https://github.com/openwrt/luci/tree/aa4865e8e6472d6ba68e541688065fc2235bbd83/applications
[l-fw-views]: https://github.com/openwrt/luci/tree/aa4865e8e6472d6ba68e541688065fc2235bbd83/applications/luci-app-firewall/htdocs/luci-static/resources/view/firewall
[a-firewall]: https://github.com/openwrt/luci/tree/aa4865e8e6472d6ba68e541688065fc2235bbd83/applications/luci-app-firewall
[a-sqm]: https://github.com/openwrt/luci/tree/aa4865e8e6472d6ba68e541688065fc2235bbd83/applications/luci-app-sqm
[a-mwan3]: https://github.com/openwrt/luci/tree/aa4865e8e6472d6ba68e541688065fc2235bbd83/applications/luci-app-mwan3
[a-adblock]: https://github.com/openwrt/luci/tree/aa4865e8e6472d6ba68e541688065fc2235bbd83/applications/luci-app-adblock
[a-adblock-fast]: https://github.com/openwrt/luci/tree/aa4865e8e6472d6ba68e541688065fc2235bbd83/applications/luci-app-adblock-fast
[a-banip]: https://github.com/openwrt/luci/tree/aa4865e8e6472d6ba68e541688065fc2235bbd83/applications/luci-app-banip
[a-openvpn]: https://github.com/openwrt/luci/tree/aa4865e8e6472d6ba68e541688065fc2235bbd83/applications/luci-app-openvpn
[a-ddns]: https://github.com/openwrt/luci/tree/aa4865e8e6472d6ba68e541688065fc2235bbd83/applications/luci-app-ddns
[a-upnp]: https://github.com/openwrt/luci/tree/aa4865e8e6472d6ba68e541688065fc2235bbd83/applications/luci-app-upnp
[a-statistics]: https://github.com/openwrt/luci/tree/aa4865e8e6472d6ba68e541688065fc2235bbd83/applications/luci-app-statistics
[a-nlbwmon]: https://github.com/openwrt/luci/tree/aa4865e8e6472d6ba68e541688065fc2235bbd83/applications/luci-app-nlbwmon
[a-acme]: https://github.com/openwrt/luci/tree/aa4865e8e6472d6ba68e541688065fc2235bbd83/applications/luci-app-acme
[a-uhttpd]: https://github.com/openwrt/luci/tree/aa4865e8e6472d6ba68e541688065fc2235bbd83/applications/luci-app-uhttpd
[a-asu]: https://github.com/openwrt/luci/tree/aa4865e8e6472d6ba68e541688065fc2235bbd83/applications/luci-app-attendedsysupgrade
[a-watchcat]: https://github.com/openwrt/luci/tree/aa4865e8e6472d6ba68e541688065fc2235bbd83/applications/luci-app-watchcat
[a-pbr]: https://github.com/openwrt/luci/tree/aa4865e8e6472d6ba68e541688065fc2235bbd83/applications/luci-app-pbr
[a-package-manager]: https://github.com/openwrt/luci/tree/aa4865e8e6472d6ba68e541688065fc2235bbd83/applications/luci-app-package-manager
[a-wol]: https://github.com/openwrt/luci/tree/aa4865e8e6472d6ba68e541688065fc2235bbd83/applications/luci-app-wol
[a-samba4]: https://github.com/openwrt/luci/tree/aa4865e8e6472d6ba68e541688065fc2235bbd83/applications/luci-app-samba4
[a-travelmate]: https://github.com/openwrt/luci/tree/aa4865e8e6472d6ba68e541688065fc2235bbd83/applications/luci-app-travelmate
[a-vnstat2]: https://github.com/openwrt/luci/tree/aa4865e8e6472d6ba68e541688065fc2235bbd83/applications/luci-app-vnstat2
[a-https-dns-proxy]: https://github.com/openwrt/luci/tree/aa4865e8e6472d6ba68e541688065fc2235bbd83/applications/luci-app-https-dns-proxy
[a-wifischedule]: https://github.com/openwrt/luci/tree/aa4865e8e6472d6ba68e541688065fc2235bbd83/applications/luci-app-wifischedule
[a-ttyd]: https://github.com/openwrt/luci/tree/aa4865e8e6472d6ba68e541688065fc2235bbd83/applications/luci-app-ttyd
[a-qos]: https://github.com/openwrt/luci/tree/aa4865e8e6472d6ba68e541688065fc2235bbd83/applications/luci-app-qos
[a-commands]: https://github.com/openwrt/luci/tree/aa4865e8e6472d6ba68e541688065fc2235bbd83/applications/luci-app-commands
[ow-fw4]: https://github.com/openwrt/openwrt/blob/openwrt-24.10/package/network/config/firewall4/Makefile
