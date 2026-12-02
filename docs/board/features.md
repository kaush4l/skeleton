# Every feature a user can expect, and where wick stands

The owner, 2026-12-01: *"We include every possible feature any user can expect. A sub network,
tailscale, ad block, relay and even monitoring and observability."*

This page is the catalogue. One row is one thing a person would look for on a router, in their
words, with the name other products give it. It was written by the planner on 2026-12-01 against
`dev/firmware` at `2ee50c7` (29 jobs, 41 ways), and corrected the same day at `8437f28` with what
round 4's eight departments found, what the architect designed and what the owner's bar adds.
It was brought up to date at `16ff8a0`, after sixteen lanes of fixes merged: what they built
reads "built, in Testing", and every reference on the page was checked again. At `21f0ca8`,
after wave 5, six more rows changed state on the builders' tests. At `2cfa9e2`,
with round 5 whole, the rows its departments saw working read "seen in round 5", and the rows
of storage and hosting name the stories of the architect's third designs. The same day the
owner put storage and hosting in scope (decision A164): section 13 grew for it. The board
([README.md](README.md)) holds the tickets named here.

## How to read a row

| Column | Meaning |
|---|---|
| Feature | What a person wants, in plain words |
| Others call it | The expert's name, and what DD-WRT, OpenWrt (LuCI) or the product that is its usual home calls it |
| Where wick stands | One of the five states below, then where: `job › section` is a part of that job's page (`/c/<job>#section-<section>`); `job › settings` is its form, with field keys in brackets |
| Tier | T1 nearly everyone, T2 common power user, T3 expert (the legend of [parity.md](../parity.md)) |
| Ticket | The ticket that would finish it. `F-n` is the planner's; other ids are older and keep their names |

| State | Meaning |
|---|---|
| **built** | wickd serves it and tests cover it. Checked for this page: the section or field is on the page the running program draws (last on a build of `16ff8a0`) |
| **partly** | It is there, but a part a person would count on is missing. The row says which |
| **missing** | Not built. No decision says it never will be |
| **not planned** | The project decided against it; the row gives the reason and where it was decided |
| **out of reach** | Hardware or a licence stops it |

Four things hold for every row:

- **"Built" means built and tested on the simulated board.** Nothing has been applied on a real
  board yet (architecture O14, O22). A row does not repeat this.
- **† marks a decision made before the owner's words above.** The state is still "not planned",
  because nobody has changed the decision. The ticket beside it asks to open it again.
- **A row that starts with "=" repeats a row of another area.** It is listed so the area is
  whole, and counted once, in the other area.
- **"in Testing" after a state** means the code is merged on `dev/firmware` and no test
  department has looked at it yet. The row's ticket is in the board's Testing column; round 5
  confirms the state or sends the ticket back.
- **"seen in round 5" after a state** means a test department saw it work in round 5, or in its
  short look after it, and the
  row's tickets are Done on the board. What that department found beside it is in the Note.

---

## 1. Getting online

The uplink (expert: WAN) is the router's own road to the internet.

| # | Feature | Others call it | Where wick stands | Tier | Ticket | Note |
|---|---|---|---|---|---|---|
| 1.1 | Plug in the provider's cable and be online | WAN, DHCP client (DD-WRT: WAN Connection Type "Automatic"; OpenWrt: Interfaces › wan) | **built** `uplink › kind` | T1 | | the cable way |
| 1.2 | A fixed address from the provider | static IP | **built** `uplink › kind` (`addressing`, `address`, `gateway`, `name_servers`) | T2 | | |
| 1.3 | A line that asks for a user name and password | PPPoE | **built** `uplink › kind` (`pppoe_user`, `pppoe_password`, `pppoe_port`) | T1 | | needs the `ppp` package; never tried on a real line (O22) |
| 1.4 | The provider's tag on the line | WAN VLAN (802.1Q) | **built** `uplink › vlan` (`vlan_id`) | T3 | | |
| 1.5 | Use someone else's Wi-Fi as the internet (a hotel, a phone's hotspot) | client or station mode, WISP (OpenWrt: Travelmate) | **built** `uplink › wifi` (`wifi_network`, `wifi_password`) | T2 | | needs a second radio; the board is online this way today |
| 1.6 | See the Wi-Fi networks around and pick one | Site Survey › Join; Scan | **partly**: the name is typed; there is no list to pick from | T2 | F-1 | the architect's design: a request that looks for networks, then the list (R1) |
| 1.7 | Be told when a sign-in page stands in the way | captive portal detection (RFC 8910, RFC 8908) | **built** `uplink › status` (`check_internet`) | T2 | | off until the owner turns it on; signing in by script is not planned (no scripts, P-01) |
| 1.8 | A phone's internet over a USB cable | USB tethering (RNDIS, ipheth, NCM) | **built** `uplink › tether` | T2 | | no phone was ever recorded: tested with hand-written answers |
| 1.9 | A 4G or 5G stick | mobile broadband (QMI, MBIM, ModemManager) | **not planned** `uplink › modem`: no modem to test with, and a wrong SIM PIN tried again locks the SIM | T2 | | parity 1.29 #6; the drop-in plan says later |
| 1.10 | Show the provider my old router's hardware address | MAC Address Clone | **built** `uplink › mac-clone` (`cable_mac`) | T2 | | the cable way only |
| 1.11 | Set the largest packet size | WAN MTU | **built** `uplink › mtu` (`mtu`) | T3 | | |
| 1.12 | Old dial-in kinds | PPTP, L2TP, PPPoA, Heartbeat, dual PPPoE | **not planned**: old or with broken encryption (parity 2.1 row 1) | T3 | | |
| 1.13 | A DSL modem inside the router | xDSL | **out of reach**: no DSL hardware | T3 | | |
| 1.14 | See how the line is doing: address, next router, signal, a second router in front | Status › WAN; Status › Overview | **built** `uplink › status` | T1 | | |
| 1.15 | Ask for a new address now; reconnect now | DHCP Release / Renew | **missing**: wick has no buttons that do a thing once | T2 | O20 | |
| 1.16 | A spare line that takes over when the first fails | multi-WAN failover (mwan3; DD-WRT has none) | **partly** `load-balancing › policy`: a dead line is put last in the next plan and the owner applies it; nothing is taken out by itself | T2 | O19 | |
| 1.17 | Two lines sharing the work | multi-WAN load balancing | **built** `load-balancing › policy` (`share`) | T3 | | per conversation, never per packet |
| 1.18 | Some traffic over one chosen line | policy routing (mwan3 rules, pbr) | **built** `road-rules › by-device`, `gatekeeper › marks` | T3 | | |
| 1.19 | An internet check per line | mwan3track | **built** `load-balancing › uplinks` (`check_uplinks`) | T3 | | |
| 1.20 | The new long addresses from the provider | IPv6: DHCPv6 client, prefix delegation, SLAAC | **built** `ipv6 › uplink-v6` (`delegated`) | T2 | | to confirm on a line with IPv6 (O22) |
| 1.21 | IPv6 through a tunnel when the provider has none | 6in4 (tunnel broker), 6rd | **missing**: designed only `ipv6 › tunnels` | T3 | F-2 | |
| 1.22 | IPv6 when the provider gives one address and no block | NAT66, NPTv6 | **missing** `ipv6 › nptv6`: waits for the owner | T3 | O23 | |

## 2. The home network

| # | Feature | Others call it | Where wick stands | Tier | Ticket | Note |
|---|---|---|---|---|---|---|
| 2.1 | Choose the router's address and the size of the home network | Router IP, subnet mask | **built** `home-network › settings` (`address`) | T2 |  | warns when the change would cut you off; a change of the size alone now says the network grows, not that the router moves (LN-2, in Testing) |
| 2.2 | Cable ports and Wi-Fi in one network | bridge (`br-lan`) | **built** `home-network › ports` | T1 | | members are shown |
| 2.3 | Put a plain cable port into a network, or take it out | bridge ports | **missing**: a port joins only as a VLAN port | T2 | F-3 | |
| 2.4 | Stop loops between switches | STP | **built** `home-network › settings` (`spanning_tree`) | T3 | | |
| 2.5 | See which ports have a cable in, and how fast | port status | **built** `board › ports` | T1 | | |
| 2.6 | Groups of ports on the router's own switch | Switch Config, DSA | **missing**: the board has no switch chip; a flashed router has one | T3 | F-59 | |
| 2.7 | Two cables joined into one link | bonding, LACP (802.1AX) | **not planned** `home-network › bonding`: it takes both ports and needs an LACP switch | T3 | | |
| 2.8 | Use the box as a plain access point behind another router | AP mode, bridge mode | **missing**: sharing can be turned off, but the pool has no off switch and the uplink is never bridged into the home | T2 | F-4 | the owner decides whether the rule may be lifted (OW-20) |
| 2.9 | A login on the cable ports | wired 802.1X | **not planned** (parity 2.1 row 7) | T3 | | |
| 2.10 | A picture of what hangs where | network map, topology | **missing** | T2 | F-5 | |
| 2.11 | Doors and tunnels that reach home devices on the board | a routed LAN, out of NetworkManager's shared mode | **partly** `home-network › leave-shared-mode`: three plans, each made on the simulated board; the chain never ran end to end, and on a routed network name lookup's settings and IPv6 announcements stop | T3 | NW3-01 | the rest: names (F-70) and IPv6 (F-71) on a routed network |

## 3. Sub networks

*One of the owner's five named areas.* A sub network is a second (third, fourth) network at
home with its own address range, kept apart from the first.

| # | Feature | Others call it | Where wick stands | Tier | Ticket | Note |
|---|---|---|---|---|---|---|
| 3.1 | Make another network at home with its own address range | network, VLAN (UniFi "Networks"; DD-WRT bridges with Multiple DHCP Servers) | **built** `home-network › networks` | T2 | | each is a bridge `br-<name>` |
| 3.2 | Each network lends its own addresses | DHCP server per interface | **built** `address-pool › networks` | T2 | | |
| 3.3 | Choose each network's range and lease time | DHCP range, lease | **partly**: only with the address pool's own dnsmasq; NetworkManager 1.46's shared mode, which the board runs, fixes both | T2 | F-68 |  |
| 3.4 | Networks kept apart unless I say otherwise | firewall zones, inter-VLAN isolation | **built** `gatekeeper › zones` | T2 | | each network is a zone by name |
| 3.5 | Let chosen things cross (the printer from the guest network) | traffic rules between zones | **partly** `gatekeeper › rules`: on the board NetworkManager's shared table still turns away new connections into a shared network | T2 | F-69 | needs the other network routed; for the first home network it is NW3-01 |
| 3.6 | A Wi-Fi name of its own for a network | SSID per VLAN, virtual interfaces | **partly** `wireless-network › guest`: one extra name, and only for the guest network | T2 | F-6 | |
| 3.7 | A cable port for a network, by its tag | VLAN port (802.1Q) | **built** `home-network › vlans` | T3 | | |
| 3.8 | A plain cable port for a network | untagged port | **missing** | T2 | F-3 | the same gap as 2.3 |
| 3.9 | A guest network: its own Wi-Fi name, its own addresses, a wall | guest network (DD-WRT: an unbridged virtual interface with Net Isolation) | **built** `guest-network › settings` (`on`, `bridge`, `address`), `wireless-network › guest` | T2 | | its parts are made on four pages; the Guest network page shows which is missing |
| 3.10 | Turn the guest network on in one go | guest Wi-Fi switch | **partly**: four plans on four pages, in an order the page explains | T1 | F-7 | UI-3: four pages, and no guided path |
| 3.11 | Guests cannot see each other | client isolation (`ap_isolate`) | **built** `wireless-network › guest` (`guest_isolation`) | T2 | | |
| 3.12 | Guests reach the internet only: not the home, not the router's pages | guest isolation | **built** `guest-network › settings` (`on`) | T1 | | the wall, `table inet wick_guest` |
| 3.13 | Names and name servers of a network's own (home names hidden from guests) | DNS per network | **missing**: every shared network's name server reads one folder | T3 | F-70 | the Guest network page says so |
| 3.14 | A speed limit for guests, or for any one network | guest bandwidth limit | **missing**; a limit per device exists (10.4) | T2 | F-8 | |
| 3.15 | A sign-in page or vouchers for guests | captive portal, hotspot (CoovaChilli) | **not planned** now: the wall gives the safety, a portal adds a login (parity 3.3 #87) | T3 | | |
| 3.16 | Guest Wi-Fi off at night | Wi-Fi schedule | **built** `schedules › timetable` | T2 | | a line sets `wireless-network guest_on=off`; checked by making the plan |
| 3.17 | The new long addresses on every network | IPv6 per interface | **missing**: IPv6 runs on the first home network only and is refused beside another shared network | T2 | F-71 |  |
| 3.18 | A network for smart things: they reach the internet, the home reaches them, they do not reach the home | IoT network | **partly**: can be made by hand (a network, a zone, a rule); a ready-made kind for it is designed, not built | T2 | F-67 |  |
| 3.28 | A network that never reaches the internet (cameras) | isolated network, no-internet VLAN | **partly**: a zone and a rule made by hand can do it; a ready-made kind for it is designed, not built | T3 | F-67 |  |
| 3.19 | A network for the children with its own hours and blocked sites | kids' profile | **partly** `access-rules › block-device`, `access-rules › sites`: hours and sites are per device, not per network | T2 | F-9 | |
| 3.20 | Ad blocking on for one network, off for another | blocking per group | **missing**: the lists are for every network; devices can skip one by one | T2 | F-9 | |
| 3.21 | Send a whole network out through a tunnel or a second line | policy routing by interface | **built** `road-rules › by-device` | T3 | | a rule may say `in <bridge>` |
| 3.22 | = 7.25 Reach a network at home from far away through Tailscale | subnet router | **partly** | T2 | F-27 | |
| 3.23 | A network behind another router at home | static route | **built** `road-map › routes` | T3 | | |
| 3.24 | A new network may not collide with the uplink, containers or the tunnel | overlap check | **built** `home-network › networks` | T2 | | one shared check (`address_plan.rs`) |
| 3.25 | See how much each network used | per-interface counters | **built** `usage › now` | T2 | | per connection, so per network's bridge |
| 3.26 | = 9.11 Printers and casts found from another network | mDNS reflector | **missing** | T2 | F-37 |  |
| 3.27 | = 9.1 Addresses for a network from a server elsewhere | DHCP relay | **missing** | T3 | F-38 |  |

## 4. Wi-Fi

| # | Feature | Others call it | Where wick stands | Tier | Ticket | Note |
|---|---|---|---|---|---|---|
| 4.1 | A Wi-Fi name and password | SSID, WPA key | **built** `wireless-network › network` (`name`, `password`) | T1 | | |
| 4.2 | Modern locks | WPA2 with WPA3 (SAE), WPA3 only, protected frames | **built** `wireless-network › network` (`security`) | T1 |  | WPA3 is now checked against what the radio can run, and the page says "not known" where the radio does not say (NET-8, in Testing) |
| 4.3 | Wi-Fi on and off | radio enable | **built** `wireless-network › network` (`on`) | T1 | | |
| 4.4 | Hide the name | hidden SSID | **built** `wireless-network › network` (`hidden`) | T2 | | |
| 4.5 | Choose band, channel and width | channel, HT/VHT/HE width | **built** `wireless-network › network` (`band`, `channel`, `width`), seen in round 5: the channels and the power come from the radio's own list for its country, so 12 and 13 are offered where the country allows them | T2 | NET-14 | 2.4 or 5 GHz; 20, 40 or 80 MHz |
| 4.6 | Be told the best channel | channel analysis | **built** `wireless-network › channels`, seen in round 5: on 2.4 GHz only 1, 6 and 11 are ranked; another channel is warned about | T2 | NET-7 | scored for speed, stability or a balance; a move is a normal plan |
| 4.7 | See the networks around | site survey | **built** `wireless-network › scan` | T2 | | only when asked |
| 4.8 | A picture of the channels and who sits on them | channel graph | **built** `wireless-network › scan`, in Testing: the channel map is drawn on the page for the logged-in owner | T2 | W-1 | two loud names on the same channels are drawn over each other (K-54) |
| 4.9 | The router picks its channel by itself | "Auto" channel, ACS | **built** `wireless-network › network` (`channel`), in Testing: `auto` lets the radio choose at start, and never a radar channel; wick still suggests a better one and moves on one press | T1 | F-14 | NET-15; merged with the Wi-Fi lane's second round; nothing of it has run on a radio: the board shows it. A move by itself on a timetable waits for the owner (O19) |
| 4.10 | The country's radio rules | regulatory domain, country code | **built** `wireless-network › advanced` (`country`), seen in round 5: the owner chooses the country; its rules come from the radio's own list, and wick holds no table of its own | T1 | F-10 | NET-14; a new country is a change of its own, before a new channel; not tried on a board |
| 4.11 | 2.4 and 5 GHz at the same time | dual band, a network per radio | **missing**: one access point radio is driven | T1 | F-11 | the board has one; most home routers have two; NET-16: a router with two radios loses one of its networks |
| 4.12 | Move devices to the better band | band steering | **missing** | T2 | F-11 | needs 4.11 |
| 4.13 | The 6 GHz band | Wi-Fi 6E | **missing**: the radio lists it; the band choice is 2.4 or 5 | T3 | F-11 | |
| 4.14 | 160 MHz wide channels | VHT160, HE160 | **missing**: the planner scores them; wick writes up to 80 MHz | T3 | W-2 | |
| 4.15 | Wi-Fi 6 | 802.11ax (HE) | **built** `wireless-network › radio` | T2 | | the HE lines are made from what the radio reports |
| 4.16 | Wi-Fi 7 | 802.11be (EHT), 320 MHz | **missing** `board › wifi-7`: not read yet | T3 | F-16 | |
| 4.17 | A guest Wi-Fi name | guest SSID | **built** `wireless-network › guest` | T2 | | |
| 4.18 | More names (smart things, children) | multiple SSIDs | **missing** | T2 | F-6 | the same gap as 3.6 |
| 4.19 | Sending power | TX power | **built** `wireless-network › advanced` (`transmit_power`) | T2 | | |
| 4.20 | Help devices move between access points | 802.11k, 802.11v, 802.11r | **built** `wireless-network › roaming` | T3 | | 802.11r with a shared password only (FT-PSK) |
| 4.21 | Each person logs in with their own name | WPA-Enterprise, RADIUS | **built** `wireless-network › enterprise` | T3 | | |
| 4.22 | A login server on the router | FreeRADIUS | **not planned** (parity 2.1 row 19) | T3 | | |
| 4.23 | A list of devices that may join | MAC filter | **not planned** `wireless-network › who-may-join`: a hardware address is easy to copy (K-04) | T2 | | |
| 4.24 | One-button pairing | WPS | **not planned** `wireless-network › wps`: its PIN can be guessed (VU#723755) | T2 | | |
| 4.25 | A code to scan to join the Wi-Fi | Wi-Fi QR code | **built** `wireless-network › join`, seen in round 5: a code for the home Wi-Fi, and one for the guest Wi-Fi while it is on | T2 | F-12 | drawn only for the logged-in owner: never in a plan, the journal or an answer to an agent; a network that takes WPA3 only lacks `R:1` in its code (NET-29) |
| 4.26 | Wi-Fi off at night | wifischedule, Radio Time Restrictions | **built** `schedules › wifi-off` | T2 | | |
| 4.27 | Devices on the Wi-Fi kept apart | client isolation | **built** `wireless-network › network` (`isolation`) | T2 | | |
| 4.28 | Send a device off the Wi-Fi | kick, deauthenticate | **missing** | T2 | F-13 | |
| 4.29 | Each device's signal and speed | Wireless Nodes, Associated Stations | **built** `devices › details` | T1 | | |
| 4.30 | Fine tuning | beacon interval, DTIM, most stations | **built** `wireless-network › advanced` (`beacon_interval`, `dtim_period`, `most_devices`) | T3 | | |
| 4.31 | An open guest Wi-Fi that is still scrambled | OWE (Enhanced Open) | **missing** | T3 | F-15 | |

## 5. Names and addresses

| # | Feature | Others call it | Where wick stands | Tier | Ticket | Note |
|---|---|---|---|---|---|---|
| 5.1 | Devices get an address by themselves | DHCP server | **built** `address-pool › settings` (`first`, `last`) | T1 | | |
| 5.2 | Choose the range and how long an address is lent | DHCP range, lease time | **built** `address-pool › settings` (`first`, `last`, `lease_seconds`) | T2 |  | with the pool's own dnsmasq, reached by one plan; NetworkManager 1.46's shared mode fixes both; the form for that plan starts with an empty range (UI-18) |
| 5.3 | The same address for a device every time | static lease, reservation | **built** `address-pool › fixed` | T1 | | |
| 5.4 | Extra facts handed to devices (a time server, a boot server) | DHCP options, PXE | **built** `address-pool › options` | T3 | | a boot file server on the router is not planned |
| 5.5 | See who holds which address | DHCP leases | **built** `devices › list` | T1 | | |
| 5.6 | No address pool at all, because another server lends | DHCP server off | **missing**: the pool has no off switch | T2 | F-4 | |
| 5.7 | Names for home devices (`printer.home.arpa`) | local DNS records, Hostnames | **built** `name-lookup › settings` (`local_names`, `local_domain`) | T2 | | |
| 5.8 | Choose the name servers | upstream DNS | **built** `name-lookup › upstream` (`servers`) | T2 |  | an address the router itself holds is now refused as a server (NET-5, in Testing) |
| 5.9 | Questions leave the router scrambled | DNS over TLS | **built** `name-lookup › upstream` | T2 | | the systemd-resolved way, chosen by one plan |
| 5.10 | The same over HTTPS | DNS over HTTPS (https-dns-proxy) | **missing**: designed only `name-lookup › doh` | T2 | F-17 | |
| 5.11 | Forged answers refused | DNSSEC | **built** `name-lookup › dnssec` | T3 | | |
| 5.12 | Every device must ask the router | forced DNS redirection | **built** `name-lookup › forced-dns` | T2 | | |
| 5.13 | Public names may not point inside the home | DNS rebinding protection | **built** `name-lookup › rebinding` | T2 | | on by default |
| 5.14 | Another server for one domain | split DNS, conditional forwarding | **built** `name-lookup › forwards` | T3 | | |
| 5.15 | Other kinds of records | CNAME, MX, SRV, TXT | **built** `name-lookup › records` (`records`), seen in round 5: lines for names in the local domain, 64 at most | T3 | F-18 | a CNAME points only at a local name; the helper's checker knows the four options |
| 5.16 | A log of the questions asked | query log | **missing** `name-lookup › log`: it is personal data about everyone at home; not decided | T2 | F-33 | |
| 5.17 | The router finds every answer itself | recursive resolver (Unbound) | **missing** | T3 | F-19 | |
| 5.18 | A public name that follows my home | dynamic DNS (DDNS) | **built** `hosting › public-name` (`provider`, `update_server`, `update_address`, `ipv6_record`), in Testing: DuckDNS, deSEC, any dyndns2 server, or an update address of the owner's own over HTTPS; an IPv6 record as a second request over IPv6 | T2 | F-20, NET-23 | security saw root's curl file and the helper's folder mended in its short look (SEC-9, SEC-11: the board confirms the update); an update server that leads home is refused and the request pinned (K-85, in Testing); an IPv6 record is refused while no door leads to the router (NET-23, in Testing). It follows the home only on a timetable (NET-22). Cloudflare is not built (F-93); an address cannot be written into the request yet (K-72) |
| 5.19 | The right time on the router | NTP client, time zone | **built** `system › clock` | T1 | | |
| 5.20 | The router gives the time to the home | NTP server (chrony) | **built** `time-server › server` | T2 | | needs chrony installed |
| 5.21 | The new long addresses at home | IPv6: SLAAC, DHCPv6, ULA | **built** `ipv6 › settings` (`enabled`, `dhcpv6`, `local_prefix`) | T2 | | on the first home network only (3.17) |

## 6. The firewall and doors

| # | Feature | Others call it | Where wick stands | Tier | Ticket | Note |
|---|---|---|---|---|---|---|
| 6.1 | Strangers kept out unless the home started the talk | stateful firewall, default deny | **built** `gatekeeper › policy` | T1 | | found off on the board until the owner applies it; once installed, a first guard loads before the network at every boot |
| 6.2 | See whether it is on, and its rules as they run | Status › Firewall | **built** `gatekeeper › policy`, `gatekeeper › live` | T1 | | |
| 6.3 | Rooms: home, guest, uplink, tunnel, and my own | zones | **built** `gatekeeper › zones` | T3 | | |
| 6.4 | Rules for traffic passing through: who, where to, which door | traffic rules, forward rules | **partly** `gatekeeper › rules`: on the board NetworkManager's shared table still turns away new connections into the home network | T2 | NW3-01 | also blocks one service for one device |
| 6.5 | Open a door to one device | port forwarding, single ports and ranges | **partly** `door-forwarding › forwards`: refused on a home network in shared mode, with the way out named | T1 | NW3-01 | UI-3: six plans on the router as it comes |
| 6.6 | A door only for chosen senders | source-restricted forward | **built** `door-forwarding › forwards`, seen in round 5: a door line may end with the address or network it is open to | T2 | F-21 | the DD-WRT importer still leaves such doors out (K-43) |
| 6.7 | Every knock to one device | DMZ host | **partly** `door-forwarding › dmz`: as 6.5 | T2 | NW3-01 | |
| 6.8 | Reach my own server by its outside name from inside | hairpin, NAT loopback | **partly** `door-forwarding › settings` (`hairpin`): as 6.5 | T2 | NW3-01 | |
| 6.9 | Games and apps open doors by themselves | UPnP IGD, NAT-PMP, PCP | **not planned** `door-forwarding › auto`: any device at home, malware too, could open a door to itself (A-07) | T1 | | the cost: a console needs a door made by hand |
| 6.10 | A door that opens when a device sends first | port triggering | **not planned**: any device at home could take the door (parity 2.1 row 35) | T3 | | |
| 6.11 | Doors for the new long addresses | IPv6 pinholes | **built** `door-forwarding › pinholes` | T3 | | |
| 6.12 | One outside address for one device; rewriting rules | 1:1 NAT, SNAT | **partly** `address-sharing › one-to-one`, `address-sharing › snat`: sure only once the home network leaves shared mode | T3 | NW3-01 | |
| 6.13 | Share one internet address, per network | NAT, masquerade | **built** `address-sharing › masquerade` | T1 | | |
| 6.14 | Fix the packet size on narrow lines | MSS clamping | **built** `address-sharing › settings` (`fix_packet_size`) | T3 | | |
| 6.15 | Shields against floods, forged senders and broken packets | SYN-flood limit, BCP 38, invalid drop, ICMP policy | **built** `gatekeeper › shields` | T2 |  | the flood limit now counts each sender on its own (NET-11, in Testing) |
| 6.16 | My own lists of addresses to turn away | IP sets, country lists | **built** `gatekeeper › ip-sets` | T3 | | typed, or fetched from an HTTPS address the owner names |
| 6.17 | Known-bad addresses, ready to switch on | Spamhaus DROP (banIP feeds) | **built** `gatekeeper › known-lists` | T2 | | |
| 6.18 | Ready-made hardening | presets | **built** `gatekeeper › presets` | T2 |  | six, each counted; the redirect switch now reaches the connections that already exist (NET-10, in Testing) |
| 6.19 | See what was turned away | firewall log | **built** `gatekeeper › log` | T2 | | |
| 6.20 | The fast path | flow offloading, hardware NAT | **missing** | T3 | F-22 | |
| 6.21 | My own rule text or scripts | custom rules | **not planned**: every change is a plan of declared commands (P-03) | T3 | | |
| 6.22 | Keep one device off the internet | access restrictions | **built** `access-rules › block-device` | T2 | | |
| 6.23 | Internet hours for a device | time restrictions, bedtime | **built** `access-rules › block-device`, `schedules › device-bedtime` | T2 | | |
| 6.24 | Keep some sites from one device | website blocking by name | **built** `access-rules › sites` | T2 | | the limits are said on the page |
| 6.25 | Block by words in the address | keyword and URL filters | **not planned**: HTTPS hides them | T3 | | |
| 6.26 | Pause a device now | pause | **built** `devices › list` | T1 | | the Pause button fills an access rule |
| 6.27 | Through the tunnel, or not at all | kill switch | **built** `gatekeeper › marks`, `road-rules › by-device` | T2 | | |
| 6.28 | A limit on how many connections one home device may open to the router | per-source connection limit | **built** `gatekeeper › settings` (`most_connections_per_home_device`), in Testing: 256 for each device by default | T3 | O16 |  |
| 6.29 | VPNs of home devices pass | VPN passthrough | **built** `address-sharing › helpers` | T2 | | no helper is needed for IPsec or WireGuard |

## 7. VPN and Tailscale

### 7a. Tunnels of your own

| # | Feature | Others call it | Where wick stands | Tier | Ticket | Note |
|---|---|---|---|---|---|---|
| 7.1 | Reach home from my phone | WireGuard server | **partly** `tunnel › wireguard`: the tunnel is made; reaching home devices on the board waits for the way out of shared mode | T2 | NW3-01 | a port another program already holds is now refused, with its name (NET-6, in Testing) |
| 7.2 | A phone's settings as a code to scan, shown once | peer config, QR code | **built** `tunnel › new-end` | T2 | | |
| 7.3 | An extra shared key per phone | pre-shared key | **built** `tunnel › settings` (`wg_peers`) | T3 | | |
| 7.4 | Send traffic out through a VPN provider | WireGuard client | **built** `tunnel › settings` (`wg_peers`, `wg_table`) | T2 | | |
| 7.5 | Only chosen devices through the VPN | policy routing, split tunnel | **built** `road-rules › by-device`, `gatekeeper › marks` | T2 | | |
| 7.6 | See when each end last spoke, and its bytes | WireGuard status (handshake) | **partly** `tunnel › status`: the ends are listed; handshake times are not read | T2 | F-23 | |
| 7.7 | Bring in the provider's settings file | import a `.conf` | **missing** | T2 | F-24, AD-11 | the hosting record's story for it: a provider's WireGuard file as a plan (AD-11; the owner's H13) |
| 7.8 | More than one tunnel at once | several WireGuard interfaces | **missing**: one WireGuard tunnel; Tailscale may run beside it | T3 | F-24 | |
| 7.9 | Two homes joined | site-to-site | **partly** `tunnel › wireguard`: as 7.1 | T3 | NW3-01 | |
| 7.10 | OpenVPN | OpenVPN client and server | **not planned** `tunnel › openvpn`: WireGuard and Tailscale do the job with less to attack † | T2 | F-66 | the drop-in plan asks the owner about a client |
| 7.11 | IPsec | strongSwan, IKEv2 | **not planned** now | T3 | | |
| 7.12 | Old or odd tunnels | PPTP, L2TP, SoftEther, EoIP, GRE, VXLAN | **not planned** | T3 | | |
| 7.13 | Change from Tailscale to WireGuard and back in one plan | — | **built** `tunnel › page-ways` | T3 | | |

### 7b. Tailscale

*One of the owner's five named areas.* Tailscale joins the router to a private network (a
tailnet) of the owner's devices. Names from Tailscale's own pages (see Sources).

| # | Feature | Others call it | Where wick stands | Tier | Ticket | Note |
|---|---|---|---|---|---|---|
| 7.20 | See that Tailscale runs, with this router's name and addresses | `tailscale status` | **built** `tunnel › status` | T2 | | |
| 7.21 | See my other devices and whether they are online | peers | **built** `tunnel › wireguard` | T2 | | the card "The other ends" |
| 7.22 | Install Tailscale from the router's pages | install | **partly** `software › missing`: the page says it is missing and gives the install line; wick does not run it | T2 | F-30 | |
| 7.23 | Sign the router in to my tailnet, and out | `tailscale up`, auth key, logout | **missing**: joining with a one-time key is designed; a logout is never offered, because no command can undo it | T2 | F-25 |  |
| 7.24 | Be warned before the router's key runs out | key expiry | **missing** | T2 | F-74 | seeing the day is F-29 |
| 7.25 | Offer a home network to my other devices | subnet router (`--advertise-routes`; an older name: relay node) | **partly** `tunnel › settings` (`ts_offer`): refused for a network in NetworkManager's shared mode, which the board's home network is | T2 | F-27 | still needs approval in Tailscale's admin page; said on the page |
| 7.26 | Use the networks my other devices offer | accept routes | **built** `tunnel › settings` (`ts_accept_routes`) | T2 | | |
| 7.27 | Send the home's internet out through another device | use an exit node | **built** `tunnel › settings` (`ts_exit_node`) | T2 | | home networks stay reachable |
| 7.28 | Let my other devices go out through this router | be an exit node (`--advertise-exit-node`) | **missing** | T2 | F-26 | |
| 7.29 | Only chosen home devices through the exit node | policy routing into Tailscale's table | **missing** | T3 | F-26 | not in the design yet |
| 7.30 | Tailnet names answer for home devices | MagicDNS | **partly**: names under `ts.net` are let through the router's rebinding protection; there is no switch for Tailscale's own name service; not tried | T3 | F-28 | the design: a switch for its name servers, and one suggested line for name lookup |
| 7.31 | The admin pages over Tailscale, with HTTPS | — | **built** `admin-access › listen`, `admin-access › https` | T2 | | a self-signed certificate |
| 7.32 | A real certificate for the router's tailnet name | `tailscale cert` | **missing** | T3 | F-28 | the design: later, a story of the admin access job |
| 7.33 | Show a home service to my tailnet, or to the internet | Serve, Funnel | **missing**: showing it to the tailnet is planned and waits for the owner's answers to the hosting study (H10); showing it to the internet stays decided against (A86, kept by A164: hosting opens no door to the internet) | T3 | F-92, RC-3, RC-4 | until 2026-12-01 both halves read "not planned" (the architect's design 2.8; A86). The owner put reach over one's own tailnet in scope (A164); the Hosting page compares it with a door and a tunnel |
| 7.34 | A shell on the router through Tailscale | Tailscale SSH | **not planned**: it hands logins to the tailnet's policy, past the SSH rules on Admin access (the architect's design 2.8; A94) | T3 |  |  |
| 7.35 | See whether a device is reached directly or through a relay, and which | direct, DERP, peer relay (`tailscale status`, `tailscale netcheck`) | **missing** | T2 | F-29 | |
| 7.36 | Carry my other devices' traffic when they cannot meet directly | peer relay (`--relay-server-port`) | **missing** | T3 | F-72 |  |
| 7.37 | My own coordination server | Headscale (`--login-server`) | **missing** | T3 | F-25 | the design: a second way of the same job, later |
| 7.38 | Say what tailnet devices may reach at home | a zone for the tunnel | **built** `gatekeeper › zones` (`tunnel_to_home`, `admin_tunnels`) | T2 | | |
| 7.39 | Tailscale's own rules and marks are left alone | — | **built** `road-rules › by-device` | T3 | | its rules 5210 to 5270 and table 52 are shown, never changed; wick's marks keep clear of its bits (A120) |
| 7.40 | Turn Tailscale off and on from the page | `tailscale down`, `tailscale up` | **missing** | T3 | F-25 | the owner decides whether wick may (OW-16) |
| 7.41 | Be warned when another device offers a network that collides with mine | route overlap | **missing** | T2 | F-73 | such an offer can cut the home off with no plan of wick's |

## 8. Ad block and safety

*Ad block is one of the owner's five named areas.* The usual homes of these features are
Pi-hole and AdGuard Home.

| # | Feature | Others call it | Where wick stands | Tier | Ticket | Note |
|---|---|---|---|---|---|---|
| 8.1 | Ads and trackers blocked for every device | DNS sinkhole (Pi-hole, AdGuard Home; OpenWrt Adblock; DD-WRT "Block ads using DNS") | **built** `blocklist › lists` | T1 |  | turning it on takes two applies; after the first, Keep now says "Kept: one more step" and names it (UI-10, in Testing) |
| 8.2 | Ready lists by kind: ads, phishing, scams, adult sites, gambling | adlists, a blocklist catalogue | **built** `blocklist › lists`, seen in round 5: every offered list can be chosen alone at the limits wick ships (seen again for this page: the first list makes a plan) | T1 | UI-1 | eight lists, each with its keeper and its licence; two big lists together still need a limit raised |
| 8.3 | Add any list by its address | custom adlist | **built** `blocklist › lists` (`own_lists`), seen in round 5: up to four lists by their HTTPS address, under Advanced details; an agent's change waits for the owner | T2 | F-31 | a list whose name answers with the router's or a home address is refused, and the fetch is pinned to the address checked (SEC-15, merged in part: an address a NAT in front of the router sends home is not seen) |
| 8.4 | Names I always allow | allowlist | **built** `blocklist › allow` | T1 | | |
| 8.5 | Names I always block | denylist | **built** `blocklist › block` | T1 | | |
| 8.6 | Some devices skip the blocking | client exemption | **built** `blocklist › exempt` (`exempt`, `exempt_server`, `exempt_server_ipv6`), seen in round 5: a name server at home is refused at its field, and an IPv6 server covers the questions asked over IPv6 | T2 | NET-1 | NET-2 is the IPv6 half; with no IPv6 server named, the page says those questions still get the lists |
| 8.7 | Different lists for different devices or networks | groups, client profiles | **missing** | T2 | F-9 | |
| 8.8 | Pause blocking for a while | "Disable for 5 minutes" | **built** `blocklist › shield` (`pause`), seen in round 5: for 5, 30 or 60 minutes, or "Block again now"; it ends by itself, after a restart too | T1 | F-32 | how the board's nft lists the pause rule back is a board check |
| 8.9 | See that it is on, how much it holds and what it costs | dashboard | **built** `blocklist › shield` | T1 | | |
| 8.10 | Count what was turned away today, and the names most often | statistics, top blocked | **built** `blocklist › report` (`count_turned_away`, `top_names`) | T2 | | off until the owner turns it on |
| 8.11 | See who asked for what | query log, per-client view | **missing**: personal data; not decided | T2 | F-33 | |
| 8.12 | Charts over days | long-term statistics | **missing** | T2 | F-33 | |
| 8.13 | Lists fetched again by themselves | list update | **built** `schedules › timetable` | T2 | | two timetable lines the Blocklist page writes out; nothing is fetched until the owner adds them |
| 8.14 | Big lists (hundreds of thousands of names) | — | **built** `blocklist › settings` (`most_blocked_names`), seen in round 5: wickd holds none of a list's text any more (about 1.6 MB more whatever the lists, on a Mac); 150,000 names by default, up to 2,000,000 by the cap | T2 | S-1 | what dnsmasq itself needs for a big list is not measured: a board check, and the owner's choice Q6 |
| 8.15 | A list that covers every name under a domain | wildcard blocking | **built** `blocklist › lists` | T3 | | changing such a list restarts the home network (A35) |
| 8.16 | Devices cannot dodge it with another name server | forced DNS | **built** `name-lookup › forced-dns` | T2 | | |
| 8.17 | Nor with scrambled lookups | DoT refused, DoH server names blocked | **built** `name-lookup › settings` (`refuse_dns_over_tls`), `blocklist › lists` | T3 | | a device with a server's address built in still gets past; said on the page |
| 8.18 | Blocking comes back whole after a restart | — | **built**, seen in round 5: the names, and the table that lets chosen devices skip, are both loaded before the network comes up | T1 | S-2 |  |
| 8.19 | Safe search forced | Safe Search | **missing** | T2 | F-34 | |
| 8.20 | Ads inside pages and videos removed | HTTPS filtering proxy (Privoxy) | **not planned**: a proxy is blind to HTTPS unless it breaks it | T3 | | |
| 8.21 | Known-bad addresses turned away, not only names | IP blocklists (banIP, pfBlockerNG) | **built** `gatekeeper › known-lists` | T2 | | |
| 8.22 | Fixes for the router's own programs | package updates | **built** `software › updates` | T1 | | signatures are always required |
| 8.23 | Security fixes that install by themselves | unattended upgrades | **built** `software › updates` (`security_by_itself`), seen in round 5: a switch, adopted from the machine at first start; turning it on without its package says how to install the package | T1 | F-35 | the switch never runs an upgrade itself: it writes the system's own switch file (decision A172) |
| 8.24 | Watch for attacks inside the traffic | IDS, IPS (Snort, Suricata) | **missing** | T3 | F-36 | |
| 8.25 | Be told when a new device joins | new-device alert | **missing** | T2 | F-46 | |

## 9. Relays

*One of the owner's five named areas.* "Relay" has many meanings on a router. This table lists
every kind found, so the owner can say which was meant. A relay passes something on: a request,
a signal, a stream, across a boundary it could not cross alone.

| # | Feature | Others call it | Where wick stands | Tier | Ticket | Note |
|---|---|---|---|---|---|---|
| 9.1 | Pass address requests on to a server on another network | DHCP relay (DD-WRT "DHCP Forwarder"; dnsmasq `dhcp-relay`) | **missing**: decided against earlier (each network has its own pool); the architect's design adds it, per network | T3 | F-38 |  |
| 9.2 | Join another Wi-Fi and serve my own behind it | routed repeater, WISP, travel router | **built** `uplink › wifi`, `wireless-network › network` | T2 | | needs two radios; the board runs this way today |
| 9.3 | Stretch someone's network without a new address range | repeater bridge, client bridge (OpenWrt relayd) | **not planned**: the routed way (9.2) is offered instead (parity 2.2, protocols) † | T2 | F-40 | the design: not built (a bridge faked with routes breaks every protocol that shouts) |
| 9.4 | A radio link between two access points | WDS, 4-address mode | **not planned** `wireless-network › mesh`: the board's radio lists only "managed" and "AP" † | T2 | F-40 | the drop-in plan calls it needed, on radios that can |
| 9.5 | Access points that find each other and pass traffic on | mesh (802.11s, batman-adv, EasyMesh) | **not planned** `wireless-network › mesh`: one radio halves the speed † | T2 | F-41 | |
| 9.6 | More access points set up from one place | a controller (UniFi) | **missing** | T3 | F-41 | |
| 9.7 | = 7.25 My other tailnet devices reach a home network through this router | Tailscale subnet router (an older name: relay node) | **partly** | T2 | F-27 | |
| 9.8 | = 7.28 My other tailnet devices go out to the internet through this router | Tailscale exit node | **missing** | T2 | F-26 | using one is built (7.27) |
| 9.9 | = 7.35 See which relay a tailnet connection goes through | DERP | **missing** | T2 | F-29 | |
| 9.10 | = 7.36 Carry my other devices' traffic when they cannot meet directly | Tailscale peer relay | **missing** | T3 | F-72 |  |
| 9.11 | Printers and casts found across networks | mDNS, Bonjour reflector (Avahi; OPNsense "mDNS Repeater") | **missing**: decided against earlier (it breaks the guest wall, A-06); the architect's design builds it between networks the owner pairs, never a guest network | T2 | F-37 |  |
| 9.12 | Media boxes and old apps found across networks | SSDP, UDP broadcast relay | **missing**: decided against earlier, with 9.11; designed as a small repeater of its own | T3 | F-76 |  |
| 9.13 | Group TV from the provider | IGMP proxy, multicast routing (igmpproxy, SMCRoute, omcproxy) | **not planned**: no IPTV line to test with (parity 1.28 group-tv) † | T3 | F-39 | designed, not built |
| 9.14 | Wake a computer from the router's page, from far away too | Wake-on-LAN | **built** `devices › wake` | T2 | | wickd sends the packet on the device's own network; through the tunnel the page is reachable from outside |
| 9.15 | Wake packets passed on from another network | WoL relay, directed broadcast | **not planned**: the router's own page already wakes a device on whichever network it is on (9.14), so nothing needs passing on (the architect's design 3.1) | T3 |  |  |
| 9.16 | = 5.8 The router answers name questions for the home | DNS forwarder | **built** | T1 | | |
| 9.17 | = 5.14 One domain's questions passed to another server | conditional forwarder | **built** | T3 | | |
| 9.18 | The new long addresses passed down when the provider gives one small block | IPv6 relay (NDP proxy, RA relay) | **missing** | T3 | F-43 | touches O23 |
| 9.19 | A login line passed through | PPPoE relay | **not planned**: a provider's job (parity 1.28 dial-in-server) | T3 | | |
| 9.20 | = 13.7 Web requests passed on to services at home | reverse proxy | **missing** | T3 | F-64 | |
| 9.21 | = 11.33 Logs passed on to another machine | remote syslog | **built** | T3 | | |
| 9.22 | A Wi-Fi relay on one radio | one-radio repeater (`managed` and `AP` on one channel) | **missing** | T2 | F-75 | the board's built-in radio allows it; the speed is about half |
| 9.23 | One page that gathers every relay | — | **missing** | T3 | F-77 | a place in the layouts, not a job |

**Which was meant?** Two readings, to be confirmed by the owner (OW-10 on the board):

1. **The architect's: the Wi-Fi relay (9.2, 9.22).** The owner's sentence lists the menu of a
   travel router: a sub network, Tailscale, ad block, relay, monitoring. On that menu "relay" is
   the repeater, and the board runs as one today (a hotel's Wi-Fi on one radio, its own Wi-Fi on
   the other).
2. **The planner's: the Tailscale kinds (9.7 to 9.10).** The word comes right after "tailscale",
   and a router that offers a home network to the tailnet is what joins a sub network to it.
3. **Third: the address relay (9.1)**, the oldest use of the word on router menus.

Nothing waits for the answer. The architect's design gives every kind a place (a field, a
section, one new job called the finder, and a "Relays" place in the layouts that gathers them);
the answer only sets which is built first.

## 10. Speed and fairness

| # | Feature | Others call it | Where wick stands | Tier | Ticket | Note |
|---|---|---|---|---|---|---|
| 10.1 | Big downloads no longer ruin calls | SQM (CAKE, fq_codel) | **built** `traffic-shaping › line` | T2 | | the board's kernel parts were never recorded: to check there |
| 10.2 | Tell the router the line's speed | download and upload rate | **built** `traffic-shaping › settings` (`download_kbit`, `upload_kbit`) | T2 | | |
| 10.3 | The router measures the line's speed itself | speed test | **not planned** `diagnostics › speed`: it sends tens of megabytes to a stranger's server (parity 3.3 #107) | T2 | | |
| 10.4 | A speed cap for one device | per-device limit (nft-qos) | **built** `traffic-shaping › per-device` | T2 | | |
| 10.5 | Calls and games first | priorities, DSCP classes | **built** `traffic-shaping › priorities` | T3 | | by device or door; sorts uploads only, said on the page |
| 10.6 | Every device gets a fair share | per-host fairness (CAKE) | **built** `traffic-shaping › line` | T2 | | |
| 10.7 | = 3.14 A cap for a whole network | per-network limit | **missing** | T2 | F-8 | |
| 10.8 | The right overhead for my kind of line | link layer adaptation (PPPoE, DOCSIS, DSL) | **built** `traffic-shaping › settings` (`link`, `overhead_bytes`) | T3 | | |
| 10.9 | Shaping comes back after a restart, or a new login on the line | — | **built** `traffic-shaping › line` | T2 | | put back at boot, and within a minute of a new `ppp0` (A29, A101) |
| 10.10 | Shaping that follows a line whose speed changes | autorate | **missing** | T3 | F-44 | the board's own uplink, a Wi-Fi, is such a line |
| 10.11 | A monthly allowance, with a warning | data quota | **missing** | T2 | F-45 | |
| 10.12 | See the queue at work: drops, delay | queue statistics | **missing** | T3 | F-50 | |
| 10.13 | See whether calls will stutter: delay while the line is busy, and jitter | latency under load, jitter | **partly** `health-checks › checks`: each check shows its jitter, how much one answer differs from the one before; delay while the line is busy is not measured | T3 | F-81 | NET-17, merged for its jitter (in Testing); the health builder wrote how the rest is built: the uplink's bytes beside each answer, busy against idle |

## 11. Monitoring and observability

*One of the owner's five named areas.* Monitoring says what is happening. Observability lets a
person, or a program, work out why.

### 11a. Now

| # | Feature | Others call it | Where wick stands | Tier | Ticket | Note |
|---|---|---|---|---|---|---|
| 11.1 | One page that says how the router is | status page, dashboard | **built** `/` | T1 | | |
| 11.2 | Numbers now on every page | metrics | **built** `uplink › page-metrics` | T2 | | every job page has the card: 162 numbers over 29 jobs; an unread number says why, never zero |
| 11.3 | Every job, option and number in one list | — | **built** `/concepts` | T2 | | |
| 11.4 | Who is connected, how, and how strong | client list | **built** `devices › list`, `devices › details` | T1 |  | a value no longer breaks one character to a line at a desk (UX-3, in Testing) |
| 11.5 | The live speed of each connection | realtime graphs | **built** `/graphs` | T2 | | reloads itself; keeps 60 readings, only while watched |
| 11.6 | Who used how much | per-device traffic (nlbwmon) | **built** `usage › per-device` | T2 | | off until turned on |
| 11.7 | Open conversations, and how full the table is | conntrack | **built** `usage › conntrack` | T3 | | the list is off until turned on: it is personal data |
| 11.8 | The air: how busy the channel is, noise, neighbours | channel utilisation | **built** `wireless-network › channels` | T2 | | |
| 11.9 | The uplink's signal and link rate | — | **built** `uplink › page-metrics` | T2 | | |
| 11.10 | Load, memory, time switched on | system status | **built** `system › status` | T1 | | |
| 11.11 | How warm it runs | temperature | **built** `board › temperatures` | T2 | | |
| 11.12 | Free space on its storage | disk usage | **missing** | T2 | F-50 | |
| 11.13 | The programs running | process list | **missing** `system › processes`: later | T3 | F-50 | |
| 11.14 | Pages that change while I watch | real-time pages | **partly**: the live graphs reload themselves; every other page shows the moment it was drawn | T2 | F-52 | |
| 11.15 | From a device's row: let it skip the ad block, or open a door to it | row actions | **built** `devices › list`, in Testing: from a device's row, "Skip ad block" and "Open a door" each open the right page with the line suggested, and the line can be edited in its row | T2 | F-82, UI-17 | merged with the health lane's second round and the pages lane's step A; on the lab the door's plan is refused for the laptop's known limit, so the use department walks Apply and Keep in round 6. "Skip ad block" still needs the name server typed on first use (K-100) |

### 11b. How it has been

| # | Feature | Others call it | Where wick stands | Tier | Ticket | Note |
|---|---|---|---|---|---|---|
| 11.20 | Outages, slowdowns and speed drops on a timeline | — | **built** `health-checks › how-it-has-been` (`lossy_percent`), seen in round 5: a link that loses a tenth of its tests or more is told as slow or lossy | T2 | NET-3 | the last 24 hours; on the Status page too; the Status page's card says it too since the joins lane merged (K-59, in Testing); loss has no kind of its own, by decision A165 |
| 11.21 | Usual and slow answer times of each check | latency percentiles: p50, p95, p99 | **built** `health-checks › history` | T3 |  | an hour of every answer, a day of one p99 a minute; the pictures now have a scale, time marks and named lines (UX-9, in Testing) |
| 11.22 | Traffic by month | vnstat, ttraff | **built** `usage › history` | T2 | | per connection, 13 months |
| 11.23 | Traffic by hour and day, and history that outlives a restart | long-term graphs (collectd) | **missing**: the monitor's histories live in memory and start again with wickd; the design keeps long history off the router, in the owner's own tool | T2 | F-51 |  |
| 11.24 | Each device's use over time | per-client history | **missing** | T2 | F-47 | architecture O4 leans to nft counters; the owner decides whether it may be kept (OW-17) |
| 11.25 | When each device joined and left | client history | **missing** | T2 | F-48 | |
| 11.26 | What a device talks to | per-protocol, per-destination (DPI) | **missing** | T3 | F-49 | |
| 11.27 | Take the history out as a file | export | **missing** | T3 | F-51 |  |
| 11.28 | See how long each step of a change took | trace of a plan | **missing** | T3 | F-79 |  |

### 11c. Checks and alarms

| # | Feature | Others call it | Where wick stands | Tier | Ticket | Note |
|---|---|---|---|---|---|---|
| 11.30 | Checks of my own: a ping, a door, a web page, a name, a service | health checks (watchcat, mwan3track) | **built** `health-checks › checks`, seen in round 5: a web-page check is up on a success, or on exactly the status its line names; a sign-in page's redirect no longer counts | T3 | NET-4 |  |
| 11.31 | A check of a web page over HTTPS | HTTPS probe | **built** `health-checks › checks`, in Testing: a web check over HTTPS, asked of curl at the address the look pinned | T3 | F-53 | merged with the health lane's second round; it reads the whole page each time (K-93) |
| 11.32 | One fixed check-up when something drops, or when I ask | — | **built** `/` | T2 | | the auto check: by the monitor, a button, `wickd check`, MCP `check` |
| 11.33 | A network doctor that finds the broken step | — | **built** `diagnostics › doctor` | T1 | | |
| 11.34 | Ping, trace and look up a name from the router | diagnostics | **built** `diagnostics › ping` | T2 | | |
| 11.35 | Tell me when something is wrong | notifications: mail, push, a web address called | **missing** `health-checks › notify`: later | T1 | F-46 | |
| 11.36 | Do something by itself when a check fails | watchdog (Keep Alive, watchcat) | **missing** `health-checks › recovery`: designed; waits for the owner | T2 | O19 | |
| 11.37 | Tell me when a number passes a line (the pool nearly full, the board hot) | threshold, limit | **missing** | T2 | F-78 |  |

### 11d. Logs, and numbers for other tools

| # | Feature | Others call it | Where wick stands | Tier | Ticket | Note |
|---|---|---|---|---|---|---|
| 11.40 | The system's log and the kernel's | syslog, dmesg | **built** `system › logs` | T2 | | the newest lines |
| 11.41 | Search and filter the log | — | **missing** | T3 | F-54 | |
| 11.42 | Every change wick made, in a journal nobody can quietly edit | audit log, hash chain | **built** `system › logs` | T2 |  | a full journal now stays bounded and still writes wrong passwords (RUN-1, BB-M5, in Testing) |
| 11.43 | = 6.19 What the firewall turned away | firewall log | **built** | T2 | | |
| 11.44 | Logs sent to another machine | remote syslog | **built** `system › remote-log` (`log_server`) | T3 | | |
| 11.45 | Numbers a program can read | JSON API, MCP `look` | **built** `/api/jobs`, `/mcp` | T3 | | |
| 11.46 | A page of numbers for a monitoring system | Prometheus exporter, collectd | **missing**: decided against earlier (another listener); the architect's design serves it on wickd's own listener, behind a read token | T3 | F-51 |  |
| 11.47 | SNMP | SNMP | **missing**: decided against earlier, with 11.46; designed as a small job of its own, built last | T3 | F-80 |  |
| 11.48 | Flow records sent out | NetFlow, IPFIX (RFlow) | **not planned** | T3 | | |
| 11.49 | Capture packets | tcpdump | **not planned** | T3 | | |
| 11.50 | wickd's own answer times and memory | — | **built** `/api/wickd`, seen in round 5: the wait before wickd turns to a request is shown beside its answer times | T3 | RUN-6 | also on the Status page; an answer under 1 ms reads in microseconds since the joins lane merged (K-63, in Testing); the history graph still rounds up (K-75) |
| 11.51 | The router starts its own program again when it hangs | watchdog, heartbeat | **partly**: started again after a crash; not after a hang | T2 | O32 | the install lane is merged, so the unit's file is free; the check itself needs the board |
| 11.52 | wick's own journal carried off the router | — | **missing** | T3 | O7 | the design: its lines also go to the system log, which the log server carries |
| 11.53 | See everything wick holds: each table in memory, on disk and read from the machine, what a row means, and which step reads and writes it | state view, introspection | **partly** `/state`: a page lists 31 tables wick keeps or reads (9 in memory, 8 on disk, 14 on the machine), each with what a row is, where it is held, the number that bounds it and which step writes and reads it; no API or agent tool yet, and the page is in no menu | T3 | F-83, ST-7, K-106 | the owner's bar, 2026-12-01: for advanced engineers; merged with the state lane (ST-1, ST-2, ST-4, ST-5, ST-6, in Testing); the agent tool waits for the owner (OW-23) |

## 12. The router itself

| # | Feature | Others call it | Where wick stands | Tier | Ticket | Note |
|---|---|---|---|---|---|---|
| 12.1 | Give the router a name | hostname | **built** `system › name` (`hostname`) | T1 | | |
| 12.2 | Restart it | reboot | **built** `system › reboot` (`reboot`) | T1 | | a switch in the form; a button of its own waits for O20 |
| 12.3 | Restart it on a timetable | scheduled reboot | **built** `schedules › reboot` | T2 | | |
| 12.4 | Things that happen by the clock | cron, scheduled tasks | **built** `schedules › timetable` | T2 | | a line sets a job's settings; no raw commands (P-01) |
| 12.5 | Save my settings and put them back | backup, restore | **built** `backup › save`, `backup › restore` | T1 | | a restore only proposes: each job gets its own plan |
| 12.6 | Keep a copy off the router | download and upload a backup | **built** `backup › export` | T2 | | sealed with a passphrase |
| 12.7 | Start over | factory reset | **built** `backup › factory-reset` | T1 | | as proposals; `wickd reset` erases wick's own stores |
| 12.8 | Bring my settings from DD-WRT | — | **partly** `/import/dd-wrt`: a two-radio router's second network is not brought across; doors for chosen senders, the Wi-Fi's country and a pool inside DD-WRT's own home network are brought since the flow lane's second round, in Testing | T2 | K-28, K-43, NET-25 | 47 names plus about 23 per radio fill 54 fields of 13 jobs; one plan per job; NET-16; the pool's range and an unknown security word are mended (NET-12, NET-13, seen by NET in round 5), though a pool inside DD-WRT's own LAN is still refused (NET-25); a big settings file is read whichever way it is sent since the joins lane merged (K-27, in Testing) |
| 12.9 | Bring my settings from OpenWrt | — | **partly**: a reader takes `uci export` text into the same import as DD-WRT's (the name, the home network, the pool, the access point, the uplinks, doors); there is no page for it yet | T2 | F-61, K-91 | merged with the flow lane's second round; `docs/dropin/openwrt.md`; the page and an agent tool are K-91 |
| 12.10 | Install what a feature needs | package install | **built** `software › missing` | T2 | | |
| 12.11 | wick updates itself, with a way back | firmware upgrade | **missing** `software › wickd`: designed; refused until releases are signed with a pinned key | T1 | F-58 | |
| 12.12 | Install wick in one step | — | **built**, in Testing: `wickd install` shows the steps as a plan, `--apply` takes them as root, and a second run upgrades; with no home network yet the first guard is held, so SSH is not cut off | T1 | F-55 | never run on a Linux machine: the owner's first run is on the board. Security's findings are mended and seen (SEC-12 to SEC-14; K-76, a held first guard that stays held). Since then install leaves a masked unit alone (SEC-18, in Testing), and a card says when the first guard is held (K-86, in Testing). `wickd uninstall` is 12.29 |
| 12.13 | Set it up from the browser the first time | first-run wizard | **missing**: the first password is set on the command line (`wickd password`) | T1 | F-56 | the install lane is merged; who may set the first password is security's to say first |
| 12.14 | Works out of the box on a Raspberry Pi | — | **partly**: by the documents it runs with today's ways on Raspberry Pi OS; no Pi has run it; HTTPS is refused on a Pi 4 and earlier | T1 | F-57 | `docs/boards/raspberry-pi.md` now gives the safe order of a first start, so the first guard does not cut off SSH (DOC-2, in Testing); WPA3 on the Pi's own radio reads "not known" (NET-8, in Testing) |
| 12.15 | A ready image to flash onto my router | firmware image (factory, sysupgrade) | **missing**: today's base is Ubuntu or Raspberry Pi OS with NetworkManager | T1 | F-59 | the base is the owner's to choose (O29) |
| 12.16 | Upgrade by flashing a new image | sysupgrade | **not planned** (parity, software: image flashing) † | T1 | F-59 | the drop-in plan needs it |
| 12.17 | Routers with closed Wi-Fi drivers, tiny memory or MIPS chips | Broadcom `wl`; 4/32 MB devices | **out of reach**: no open driver for hostapd to drive; too small for any base; Rust's MIPS targets are tier 3 (drop-in plan 6.3) | T2 | | |
| 12.18 | Know what this machine is: model, radios, antennas, ports, lights, heat | Status › Router; Overview "Model" | **built** `board › identity`, `board › radios` | T1 | | |
| 12.19 | Lights that mean something; a reset button that works | LED configuration, reset button | **not planned**: board-specific (parity 1.28 lights-and-pins) † | T2 | F-60 | lights are read, never set |
| 12.20 | After a restart everything is back, the firewall first | — | **built** `gatekeeper › policy` | T1 | | two boot stages put back what the kernel forgot; 8.18 is the one gap; never run on the board (O22) |
| 12.21 | A shell on the router, by key | SSH access, SSH keys | **built** `admin-access › ssh` (`ssh_keys`) | T2 | | |
| 12.22 | Telnet | Telnet | **not planned**: it is not scrambled | T3 | | |
| 12.23 | My own commands and scripts | Commands, startup scripts, a raw crontab | **not planned** (P-01) | T3 | | |
| 12.24 | Kernel switches by hand | sysctl editor | **not planned**: free-form switches skip check and plan | T3 | | |
| 12.25 | A second router standing by | VRRP (keepalived) | **not planned**: one board | T3 | | |
| 12.26 | Pages in my language | translations | **missing** `system › look` | T2 | F-62 | |
| 12.27 | Runs within a small router's memory | memory footprint (the 20 MB budget) | **partly**: 5.5 to 6.6 MB on the board in round 2, read-only; on a Mac 14.4 to 14.7 MB after every page was opened (21.3 MB before wave 1), and 1.4 MB of heap in use after a soak; never measured on the board since | T1 | F-84 | RUN-4, RUN-5, O31; the allocator on the board (musl) decides; the budgets are the owner's choice Q2 |
| 12.28 | Uses the memory of a bigger machine to be fast (about 1 GB) | a performance profile | **missing**: wick has one way of using memory, the lean one | T3 | F-84 | the owner's second scenario, 2026-12-01 |
| 12.29 | Take wick off a machine again in one step | uninstall | **built** `wickd uninstall`, in Testing: it shows what it would remove as a plan, and `--apply` takes it; the settings, the journal and the backups stay unless `--erase` and the typed word | T2 | F-87 | merged with install's second round; never run on a Linux machine; it turns the first guard off and never stops what runs, which stays until the next boot |

## 13. Storage and extras

The owner put storage and hosting in scope on 2026-12-01 (decision A164): *"The local servers
should be possible to hold or host personal servers or services … Those are basic expected
features … a router with a space and hosting"*; and, on add-ons: *"For a personal VPN, backup
server, streaming server or other services. Based on hardware, these can addon the best
value."* Five rows that read "not planned" are planned now, and rows 13.13 to 13.26 were added
for what a user expects of a router that stores and hosts. They are written from the
catalogues the planner knows; the hosting study (`docs/research/hosting.md`) and the architect's third designs are in since: each row names the stories that would build it, and all of them wait for the owner's answers (H1 to H15).
The owner answered the study on 2026-12-01: every option A (decision A207). Nothing here is built yet; the epics F-88 to F-92 are Ready, the Personal VPN first.

| # | Feature | Others call it | Where wick stands | Tier | Ticket | Note |
|---|---|---|---|---|---|---|
| 13.1 | A USB drive shared at home | Samba, NFS, FTP (Services › NAS; Network Shares) | **missing**: planned; the owner chose every option A of the hosting study (A207); its epic is Ready | T2 | F-89, F-63, AD-8, SR-2 | until 2026-12-01 "not planned" in the router package: it belonged to a storage package (parity 1.28 file-sharing). The owner put storage in scope (A164). The drop-in plan calls it needed for owners who use it |
| 13.2 | Films and music played on a TV, a phone or a speaker | a streaming or media server: DLNA, Plex, Jellyfin | **missing**: planned as an add-on; the owner chose every option A of the hosting study (A207); its epic is Ready | T2 | F-90, AD-6, AD-10 | until 2026-12-01 "not planned" (media-and-downloads), and T3. The owner named a streaming server among the add-ons (A164). Downloads go with one-step apps (13.20) |
| 13.3 | A shared printer | print server (p910nd) | **not planned** | T3 | | |
| 13.4 | A name at home for a service | local service names | **built** `hosting › settings` (`services`) | T2 |  | a name the router's own pages answer to is now refused (K-4, in Testing) |
| 13.5 | Help choosing how to reach a service from outside | — | **built** `hosting › settings` | T2 | | the card "Reach from outside" compares a door, a tunnel and the mesh VPN, and says when another router stands in front |
| 13.6 | Padlock certificates for home services | ACME (Let's Encrypt) | **missing** `hosting › certificates`: later | T3 | F-64 | |
| 13.7 | One front door for web services at home | reverse proxy | **missing** `hosting › reverse-proxy`: later | T3 | F-64 | |
| 13.8 | A web server on the router | lighttpd, uHTTPd | **missing**: planned; the owner chose every option A of the hosting study (A207); its epic is Ready | T3 | F-88, RM-7 | until 2026-12-01 "not planned"; a web server is one kind of hosted service (A164) |
| 13.9 | Tor and web proxies | Tor, Squid, Privoxy, Tinyproxy | **not planned** (anonymity-proxies) | T3 | | |
| 13.10 | Apps and containers on the router | Docker, LXC | **missing**: planned; the owner chose every option A of the hosting study (A207); its epic is Ready | T3 | F-88, RM-7 | until 2026-12-01 "not planned" (extra-servers); how an app is kept apart from the router's own work is 13.25 (A164) |
| 13.11 | A company's tunnel to reach home | Cloudflare Tunnel, frp | **not planned** now | T3 | | |
| 13.12 | The provider manages my router | TR-069 (CWMP) | **not planned**: it hands control to the provider | T3 | | |
| 13.13 | Folders shared with Windows, macOS and phones | SMB (Samba), NFS; the Files app on a phone | **missing**: planned; the owner chose every option A of the hosting study (A207); its epic is Ready | T2 | F-89, AD-8 | 13.1 is the drive itself |
| 13.14 | A place for a Mac's Time Machine backups | Time Machine over SMB | **missing**: planned; the owner chose every option A of the hosting study (A207); its epic is Ready | T2 | F-90, AD-9 | the owner's own example of a built-in server is the backup server |
| 13.15 | Photos from phones backed up by themselves | photo backup (Immich, Synology Photos, Nextcloud's auto upload) | **missing**: planned; the owner chose every option A of the hosting study (A207); its epic is Ready | T2 | F-90 |  |
| 13.16 | Files kept the same on all my devices | sync (Syncthing, Nextcloud) | **missing**: planned; the owner chose every option A of the hosting study (A207); its epic is Ready | T2 | F-88, RM-7 |  |
| 13.17 | Go back to an earlier version of a file | versions, snapshots (btrfs, ZFS; "Previous Versions") | **missing**: planned; the owner chose every option A of the hosting study (A207); its epic is Ready | T2 | F-89, SR-5 |  |
| 13.18 | Be told before a drive fails | disk health (S.M.A.R.T.) | **missing**: planned; the owner chose every option A of the hosting study (A207); its epic is Ready | T2 | F-89, SR-8 |  |
| 13.19 | Take a drive out safely | eject, safe removal | **missing**: planned; the owner chose every option A of the hosting study (A207); its epic is Ready | T2 | F-89, SR-8 |  |
| 13.20 | Add an app in one step, and keep it up to date | app store, one-click apps (Docker Compose; Umbrel, CasaOS, Synology's Package Center) | **missing**: planned; the owner chose every option A of the hosting study (A207); its epic is Ready | T2 | F-88, AD-3, AD-4 | downloads (torrent clients) would be one of these |
| 13.21 | What is stored is itself backed up somewhere else | backup of the storage: a second drive, another machine, a bucket (restic, rclone); the 3-2-1 rule | **missing**: planned; the owner chose every option A of the hosting study (A207); its epic is Ready | T2 | F-89, SR-7 |  |
| 13.22 | A limit on how much each person or share may fill | quotas | **missing**: planned; the owner chose every option A of the hosting study (A207); its epic is Ready | T3 | F-89, SR-4 |  |
| 13.23 | A server I already run at home is known to the router: its name, its door, whether it is up, who may reach it | a service list (Uptime Kuma, Homepage) | **missing**: planned; the owner chose every option A of the hosting study (A207); its epic is Ready | T2 | F-91, RC-5 | a name for it and help choosing how to reach it are built (13.4, 13.5) |
| 13.24 | Each service reached over my own tailnet or mesh, only by the people I choose | Tailscale grants and Serve; per-service access | **missing**: planned; the owner chose every option A of the hosting study (A207); its epic is Ready | T2 | F-92, RC-1, RC-3, RC-4 | 7.33 is Tailscale's own way of it |
| 13.25 | A service on the router is kept apart from the router's own work: its own user, its own folder, its own share of memory and processor, its own network | sandboxing (systemd units, cgroups, namespaces, containers) | **missing**: planned; the owner chose every option A of the hosting study (A207); its epic is Ready | T2 | F-88, RM-1, RM-4 | the owner's question: "how can we separate out the security?" |
| 13.26 | This machine is offered only the add-ons it can carry, and is told why not | hardware requirements for an app | **missing**: planned; the owner chose every option A of the hosting study (A207); its epic is Ready | T2 | F-90, AD-1, AD-3 | the owner: "Based on hardware, these can addon the best value as they add direct integration and support"; what the machine has is on This board |
| 13.27 | A place my computers back up to, which a broken or hijacked computer cannot empty | a backup server with an append-only target (restic's rest-server, Borg) | **missing**: planned as an add-on; the owner chose every option A of the hosting study (A207); its epic is Ready | T2 | F-90, AD-5 | the architect's third designs: a person's password is shown once; kept moments are made by the router, where no room can see them (SR-5) |
| 13.28 | One page that lists what this router can host, and what each thing needs | an app store, a package centre | **missing**: planned; the owner chose every option A of the hosting study (A207); its epic is Ready | T2 | F-90, AD-3 | `/add-ons`: drawn from the add-ons' own declarations; an add-on that does not fit says why in one sentence |

## 14. The admin pages and agents

| # | Feature | Others call it | Where wick stands | Tier | Ticket | Note |
|---|---|---|---|---|---|---|
| 14.1 | A password for the admin pages | Router Password | **built** `admin-access › password` | T1 | | at least 15 characters |
| 14.2 | The admin pages over HTTPS | HTTPS access | **built** `admin-access › https` | T1 | | a self-signed certificate; refused on processors without the crypto instructions (12.14) |
| 14.3 | The admin pages never face the internet | remote access off | **built** `admin-access › listen` | T1 | | |
| 14.4 | Reach the admin pages from far away, safely | remote admin | **built** `admin-access › remote` | T2 | | through a tunnel only |
| 14.5 | See who is logged in; sign out everywhere | sessions | **built** `admin-access › sessions` | T2 | | |
| 14.6 | A second proof at login | two-factor (TOTP) | **missing** | T2 | O9 | "O9 (rest)" in the architecture's open list |
| 14.7 | More admins; an account that may only look | users, ACL | **missing** `admin-access › users`: designed only | T3 | F-65 | the door lane left it to the owner (OW-28) |
| 14.8 | See every command before anything changes | — | **built** `/lifecycle` | T1 |  | every change is a plan; a changed password is now a row of "What changes", hidden on both sides (UI-9, in Testing) |
| 14.9 | A change that cuts me off undoes itself | apply with rollback | **built** `/lifecycle` | T1 |  | Keep within 90 s, or everything is undone, after a crash too; Apply, Keep and Undo now answer with the change's own page, so a reload reads the same (UI-2, in Testing) |
| 14.10 | Look and plan without changing anything | — | **built** `/lifecycle` | T2 | | observe mode, the default |
| 14.11 | An AI agent may drive the router, within limits | MCP | **built** `/mcp`, `admin-access › tokens`, seen in round 5: an agent that may apply waits for the owner before a name is blocked or allowed, a list of the owner's own is added, or a list in use is turned off | T3 | SEC-10 | seven tools; a token has a scope; who is at home is shown to an agent only with the owner's word, which the owner can give (K-58, in Testing); turning a list off is rated by the job from what was built (SEC-10, merged after round 5's build, for security to see); a change to the SSH keys waits for the owner (SEC-3, seen by SEC in round 5) |
| 14.12 | Agent tokens that run out | token expiry | **missing** | T3 | O10 | "O10 (rest)": waits for a clock the board can trust |
| 14.13 | The menus I know from DD-WRT or OpenWrt | — | **built** `/old/tabs`, `/old/sidebar` | T2 | | every old item lands on a page, or on one list with the reason |
| 14.14 | The look I know from DD-WRT or OpenWrt | themes | **built** `system › look` | T2 |  | two skins written from scratch; 9 of 10 page pairs scored 8 or more of 10; their words now read at 4.5 to 1 or better (UI-7, in Testing) |
| 14.15 | wick's own look: glass, fluid, like a phone's | — | **partly** `system › look`: a real design system under pages that are not composed; the critic gave 5 of 10, then 5.5, with six High tickets | T2 | O5 | the look's third round is merged: job pages are four to eight times shorter, with the state and the form first (UX-1, in part; UX-2 to UX-25, in Testing); the critic scores it again in round 5 |
| 14.16 | Works on a phone | responsive pages | **built** `system › look`, seen in round 5: every layout fits a phone, and in both skins every control in the bar is 44 px tall there | T1 | UI-8 | nothing scrolls sideways at 320 px, 390 px or 200 % zoom (UI-20, in Testing); a help note folds in place (UX-4, in Testing); "How a change happens" is cut short in the phone's tab bar (K-73) |
| 14.17 | Light and dark | theme | **built** `system › look` | T1 | | |
| 14.18 | Help beside every option; a chapter per job; a glossary | documentation | **built** `/guide`, seen in round 5: the gatekeeper chapter's two defaults are mended, and every chapter names the numbers its job reports | T1 | DOC-1 | the second half is DOC-21; a test now holds both |
| 14.19 | How a change happens, with the code behind each stage | — | **built** `/lifecycle` | T3 | | |
| 14.20 | A networking course for children | — | **built** `docs/learn/`, `/guide/course`, seen in round 5: the lab steps were tried again on the program, and the Guide links the course map | T2 | DOC-3 | 18 lessons; the lessons are files, not pages of the program; no test keeps the lab steps true yet (K-39) |
| 14.21 | An engineer's manual | — | **built** `docs/engineering/` | T3 | | |
| 14.22 | Buttons that do a thing once: run now, renew, restart | — | **missing**: a job has only settings | T2 | O20 | |
| 14.23 | The pages keep answering under load; one page's bug never stops the rest | — | **built** `/api/wickd`, seen in round 5: a client that never reads is closed at the send limit, a full journal stays bounded, and the chain check goes on from where it ended | T2 | RUN-3 | BB-1, RUN-1, RUN-2; the Status page is drawn once for each look now: 937 answers a second where it gave 194 (RUN-7, in Testing); no soak in the gate yet (K-40) |
| 14.24 | Tools on the command line | — | **built** `docs/manual/` | T3 | | `wickd password`, `token`, `check`, `reset`, `apply-kept`, `helper` (`wickd --help`) |
| 14.25 | Try it on a laptop before trusting it with a router | the simulated board | **built**, in Testing: the lab reads back what a plan writes and runs, so a door, ad block, a backup and the guest network can be finished on a laptop | T2 | UI-21 | merged with the machine lane's second round, after the use department sent it back in round 5 (UI-4, UI-21); what the lab still pretends is said under the banners on every page (K-65) |
| 14.26 | Be told what to do first on a new router | first-start checklist | **missing**: the Status page never says "do these three things first" | T1 | F-86 | UI, round 4; tied to the guided path of 3.10 |

---

## Counts

365 rows: 352 features, and 13 rows that repeat a feature of another area (marked "=").
Counted by `python3 -I scripts/board-count.py` on 2026-12-01 at `21f0ca8`, after wave 5 merged and before round 6.

### By area (each feature counted once)

| Area | built | partly | missing | not planned | out of reach | All |
|---|---|---|---|---|---|---|
| 1. Getting online | 14 | 2 | 3 | 2 | 1 | 22 |
| 2. The home network | 4 | 1 | 4 | 2 | 0 | 11 |
| 3. Sub networks | 12 | 7 | 5 | 1 | 0 | 25 |
| 4. Wi-Fi | 20 | 0 | 8 | 3 | 0 | 31 |
| 5. Names and addresses | 17 | 0 | 4 | 0 | 0 | 21 |
| 6. The firewall and doors | 19 | 5 | 1 | 4 | 0 | 29 |
| 7. VPN and Tailscale | 12 | 6 | 13 | 4 | 0 | 35 |
| 8. Ad block and safety | 18 | 0 | 6 | 1 | 0 | 25 |
| 9. Relays | 2 | 0 | 7 | 6 | 0 | 15 |
| 10. Speed and fairness | 7 | 1 | 3 | 1 | 0 | 12 |
| 11. Monitoring and observability | 25 | 3 | 15 | 2 | 0 | 45 |
| 12. The router itself | 13 | 4 | 5 | 6 | 1 | 29 |
| 13. Storage and extras | 2 | 0 | 22 | 4 | 0 | 28 |
| 14. The admin pages and agents | 20 | 1 | 5 | 0 | 0 | 26 |
| **All** | 185 | 30 | 101 | 36 | 2 | 354 |

### By tier (each feature counted once)

| Tier | built | partly | missing | not planned | out of reach | All |
|---|---|---|---|---|---|---|
| T1 | 48 | 4 | 6 | 2 | 0 | 60 |
| T2 | 98 | 19 | 54 | 9 | 1 | 181 |
| T3 | 39 | 7 | 41 | 25 | 1 | 113 |

### The five named areas (every row of the area, repeats included)

| Named area | built | partly | missing | not planned | out of reach | All |
|---|---|---|---|---|---|---|
| Sub networks | 12 | 8 | 7 | 1 | 0 | 28 |
| Tailscale | 7 | 3 | 11 | 1 | 0 | 22 |
| Ad block | 16 | 0 | 4 | 1 | 0 | 21 |
| Relays (every kind) | 5 | 1 | 11 | 6 | 0 | 23 |
| Monitoring and observability | 26 | 3 | 15 | 2 | 0 | 46 |

Read with care:

- 185 of 354 features are built (52 %), 30 partly (8 %), 101 missing (29 %), 36 not planned
  (10 %), 2 out of reach. Counting partly as half: 56 % of everything a user can expect, and
  63 % of what wick has not decided against (200 of 316). Wave 5 changed five rows: a channel
  chosen at start (4.9), a web check over HTTPS (11.31) and trying wick on a laptop (14.25) are
  built, in Testing; settings from OpenWrt (12.9) went from missing to partly, with a reader
  and no page, and so did the state view (11.53), with a page and no API; a device row's two
  actions (11.15) went from partly to built, in Testing.
  Before that, since `16ff8a0`: an agent within limits (14.11) and taking wick off a machine
  (12.29) became built, and two rows were added for storage and hosting (13.27, 13.28).
- **33 rows say "in Testing", and 21 say "seen in round 5".** At `16ff8a0` 44 rows said "in
  Testing"; all seven departments of round 5 have filed since. A row still "in Testing" was
  merged after the round's build, or its department could not check it. Sixteen lanes of fixes merged after round 4. They moved
  25 features to built (nineteen that were partly there, six that were missing) and one from
  missing to partly (10.13). 18 more rows name a defect that was mended, or a part that
  was. The count above takes the builders' tests at their word where no department has
  looked yet; round 5 confirms it, or sends a ticket back and its row with it. So far one row
  went back, from built to partly: trying wick on a laptop (14.25, UI-21). What else the
  seven departments found beside a row is a new ticket, named in its Note. At the
  round's end (`8437f28`) the count was 155 built, 49 partly, 90 missing.
- **The owner widened the scope on 2026-12-01 (decision A164): storage and hosting are in.**
  Five rows that read "not planned" are planned now and read "missing" (7.33, 13.1, 13.2,
  13.8, 13.10); each keeps its earlier reason in its note. Fourteen rows were added to section
  13 (13.13 to 13.26), and one to section 12 for taking wick off a machine again (12.29).
  Without those rows and the five opened again the share above would be 66 % (195.5 of 295);
  with them it is 62 %: more was built, and more is wanted. The fourteen are written from
  what the planner knows of such products; the hosting study will refine them, and nothing
  of them is built before the owner answers it.
- **Why "built" fell from 166 to 155 in one day.** Nothing was taken out of the program. Round
  4's departments showed eleven "built" features to be only partly there (4.5, 4.6, 8.2, 8.6,
  11.20, 11.30, 12.8, 14.11, 14.16, 14.18, 14.20). The web lane's merge finished two more
  (11.50, 14.23), and the stability department then showed both to be partly there as well.
- **Sixteen features were added**: eight the architect's designs name, four gaps the
  departments found, three from the owner's bar (the state view, 11.53; the two memory
  scenarios, 12.27 and 12.28) and a first-start path (14.26).
- **What the designs changed.** Five features that were decided against are planned now (the
  address relay, the finder, searches by media boxes, the numbers door, SNMP last): they read
  "missing". Three that were missing are decided against by the design (Tailscale's Serve and
  Funnel, its own SSH, passing on wake packets): they read "not planned".
- This is a wider list than the expert checklist in [parity.md](../parity.md) 3.3 (109 rows,
  80 % against DD-WRT). It adds what Tailscale, Pi-hole, UniFi and pfSense users expect, so
  the number is lower. The two are not the same measure.
- 7 rows carry †: decided against before the owner's words of 2026-12-01, with a ticket that
  asks to open the decision again (7.10, 9.3, 9.4, 9.5, 9.13, 12.16, 12.19). The eighth, a
  drive shared at home (13.1), was opened by the owner (A164).
- Of the 60 features nearly everyone expects (T1), 48 are built, 4 partly and 6 missing: two
  radios at once (4.11), a message when something is wrong (11.35), wick updating itself
  (12.11), a first-start page (12.13), an image to flash (12.15), being told what to do
  first (14.26). Seven of the 48 were seen working in round 5: the Wi-Fi's country (4.10),
  the first list accepted (8.2), pausing the ad block (8.8), blocking whole after a restart
  (8.18), security fixes that install by themselves (8.23), a phone in every layout (14.16),
  the chapters (14.18). Two are in Testing: installing in one step (12.12) and a channel
  chosen at start (4.9).
- **The planner's score for this area in round 4 was 6.0 of 10**, by the scale on the board: a
  feature nearly everyone expects that is missing or partly there counts as a High, and
  nineteen were. Eleven are now, if round 5 confirms the eight. The score is given again
  with round 5.

## How the states were checked

- The program built from `2ee50c7` (SHA-256 `936b93d9…762efd`, the one the round-4 departments
  test) was run with `--machine simulated --dev` on `127.0.0.1:8339`. All 29 job pages were
  fetched. A script listed each page's sections (`id="section-…"`), its form fields and its
  "Not here" card. Every `job › section` and every field key on this page was then checked
  against that list by a second script: a reference that is not on the running page fails the
  check.
- "Missing" and "partly" come from the page's own "Not here" card, from the job's Status line
  in [parity.md](../parity.md), from the code, or from the member's record in
  [judging/](../judging/). Where the simulated board cannot show it (a second home network, a
  real Pi, a PPPoE line), the row says so.
- Checked by doing: a timetable line for the guest Wi-Fi (3.16) makes a ready plan; the uplink
  job has no list of networks to pick from (1.6); the blocklist refuses a list address of the
  owner's own (8.3); the Tailscale way has no flag for an exit node of its own, a login or a
  relay (7.23, 7.28, 7.36).
- Not checked: anything on a real board. Whether devices on a second home network show on the
  Devices page (left out of the table for that reason).

### The second pass (round 4, `8437f28`)

- Every ticket in [issues/](issues/) (NET, SEC, BB, RUN, DOC, UI, UX, ARCH) was read against
  this table. A row changed only where a department gave evidence: a request and its answer, a plan,
  a file and line, or a measurement. The department's ticket is then the row's ticket.
- The rows the architect's designs add or change follow
  [swarm-architect](../judging/swarm-architect.md) 1 to 4. A feature the design plans reads
  "missing", even where an earlier decision said no: the design says how the reason is
  answered, and the lead numbers the new decision when the feature is built.
- The references were checked again by the same script against the pages of `2ee50c7`. The
  two rows the web lane finished point at `/api/wickd`, which is in the code at `ee61a38`
  (`server/src/steady.rs`) and was not opened in a browser for this pass.

### The third pass (sixteen lanes merged, `16ff8a0`)

- The built program was copied from the lead's worktree and run with `--machine simulated
  --dev` on `127.0.0.1:8339`, four times as lanes merged: a build of `8e71689`, one of
  `eb716bf` with the health lane's work, one that has `wickd install`, and one of `16ff8a0`
  with the look's third round, which put much of every job page into folds. Each time all 29
  job pages were fetched again, and the same script checked every `job › section` and field
  key on this page against them: no reference failed.
- A row moved to "built, in Testing" only where its ticket is merged and the thing is on the
  running page: the `country` field, the join code's card and its picture, the channel map's
  picture, a fifth column for a door's senders, `most_connections_per_home_device`,
  `own_lists`, `pause`, `exempt_server_ipv6`, `lossy_percent`, the `records` field and its
  card, `update_server`, `update_address` and `ipv6_record`, `security_by_itself`, the wait
  and the answers not taken at `/api/wickd`, the course map at `/guide/course`.
  Two rows rest on a builder's word alone and say so: installing in one step (12.12: the
  command exists and refuses on a Mac; it never ran on Linux) and the lab's three tasks
  (14.25: walked by the machine builder in apply mode, which this pass did not run).
- Checked by doing: the first offered list (StevenBlack) makes a plan at the limits wick
  ships (8.2); a bad pasted backup still gets two problems (K-46); Uplink's "On this page"
  repeats a heading three times (K-42); two names overlap on the channel map (K-54); a form
  saved unchanged still plans a step for name lookup and for health checks (K-66). The last
  three were seen again on the build of `16ff8a0`.
- Not checked: whether each mend holds against its ticket's own steps. That is round 5's work,
  and the reason the rows say "in Testing".

## Sources

Read on 2026-12-01. Nothing was copied; names are quoted as names.

- DD-WRT and OpenWrt names: [parity.md](../parity.md) part 2, which pins the DD-WRT menu source
  and the LuCI menu files it read.
- Tailscale: [Subnet routers](https://tailscale.com/kb/1019/subnets) (`--advertise-routes`,
  approval in the admin console; an earlier version of the page called a subnet router a relay
  node), [Exit nodes](https://tailscale.com/kb/1103/exit-nodes),
  [Tailscale Peer Relays](https://tailscale.com/kb/1591/peer-relays) (`--relay-server-port`;
  `tailscale status` shows direct, relay or peer-relay),
  [DERP servers](https://tailscale.com/kb/1232/derp-servers) (`tailscale netcheck`).
- OPNsense: [mDNS Repeater](https://docs.opnsense.org/manual/how-tos/multicast-dns.html).
- Pi-hole, AdGuard Home, UniFi and pfSense names are the products' common menu words, written
  from memory and not fetched; treat them as pointers, not quotes. The same holds for the
  storage and hosting names in section 13 (Samba, Time Machine, Immich, Syncthing, Nextcloud,
  Jellyfin, Plex, Umbrel, CasaOS, Synology's packages, Uptime Kuma, restic, rclone): nothing
  was fetched for them, and the hosting study's field research replaces them. openwrt.org refused
  automated reading on this day.
