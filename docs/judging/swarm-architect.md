# The architect's record (round 4, 2026-12-01)

Branch `dev/swarm-architect`, from `dev/firmware` `2ee50c7` (29 jobs, 1,771 tests, board binary
7,738,472 of 12,000,000 bytes). Documents only: this record and
[`docs/board/issues/ARCH.md`](../board/issues/ARCH.md). No code changed, nothing built, nothing
run, the board never touched.

The owner, 2026-12-01: "We include every possible feature any user can expect. A sub network,
tailscale, ad block, relay and even monitoring and observability." This record says how four of
those fit the jobs and ways that exist (ad block is built: the Blocklist and Gatekeeper pages).
Part B, where the code should be deeper, is the ARCH file; its first four tickets are named
here wherever a feature lane must wait for one.

Decisions A1 to A153 and the Open table are taken as they stand. What is proposed is numbered
P-1 to P-20, each with the A-number it amends, if any; the lead gives them A-numbers or not.

**The four shapes, in one line each.**

1. **Sub networks:** a network is a row, not a job. The home network job already keeps any
   number of them; six other jobs treat every network past the first as second-class. One
   shared module finds the inside networks, each job keeps its own rows by the network's name,
   and a recipe (a set of proposals) leads the owner through the four plans.
2. **Tailscale:** its own job (the "anywhere network"), not a way of the tunnel: reads for
   everything a user wants to see, nine settings (three are built) each changed by one small
   plan, and three things wick never does (log it out, raise its shields, turn it off for an
   owner who is coming in through it).
3. **Relay:** five different mechanisms share the word. Each stays with the job that owns its
   packets, and one "Relays" place in the layouts gathers them. One new job, the finder (names
   and searches repeated between paired networks). I think the owner meant the Wi-Fi relay.
4. **Monitoring and observability:** the monitor becomes a module of its own and every door
   (the numbers door for Prometheus, the heartbeat, the pages, MCP) reads only its memory, so
   an idle router still does almost nothing. Limits, news told to a place the owner arms, step
   times and each device's history are sections of jobs that exist. SNMP is one small job,
   last. Flow export is not built.

---

## 0. Facts the designs stand on

Each was read in the code or a recording at `2ee50c7`.

| Fact | Where |
|---|---|
| The home network job already makes N networks: `networks` rows (`guest 10.78.0.1/24`; 8 by default, 32 at most), each a bridge `br-<name>` with profile `wick-net-<name>`, always in NetworkManager's shared mode; and VLAN ports (`20 end0 cameras`) | `jobs/home_network/mod.rs:191`, `:279`, `:309`; A72 |
| The guest network job owns one thing, the wall (`table inet wick_guest`) for one bridge | `jobs/guest_network/mod.rs:86` |
| The gatekeeper already has owner zones by name with three kinds: home, guest, isolated. A new bridge is in no zone and is turned away until named | `jobs/gatekeeper/rules.rs:57-93`; A87 |
| No zone kind lets the home network start conversations into another network today: the main `home` list reaches the uplink, the tunnel and itself; an owner's zone reaches only onward | `jobs/gatekeeper/nftables.rs:1259-1285` |
| The Wi-Fi job has one radio, one name and one fixed guest name in `br-guest` | `jobs/wireless_network/mod.rs:152`, `:171`, `:241` |
| The address pool sets the range for the main network only; other networks' pools are seen, not set; its own dnsmasq way is offered only on `br-wick` | `jobs/address_pool/mod.rs:127-141`, `:178`; A74 |
| Name lookup, the blocklist and IPv6 write into one folder that every shared network's dnsmasq reads; IPv6 is refused while a second network is shared | `programs/dnsmasq.rs:440-449`; A125; O25 |
| In shared mode NetworkManager's own table refuses every new connection into a shared bridge | `jobs/tunnel/tailscale.rs` (`check_offer`); parity, tunnel Status |
| All eight bits of `WICK_MARK_MASK` are taken: road 3, pinhole 1, arrival 4 | `firewall.rs:347-370` |
| Tailscale's own rules on the board: 5210, 5230, 5250 match mark `0x80000/0xff0000`; 5270 looks up table 52, before the main table | `fixtures/board/ip-rule.json` |
| The Tailscale recordings are synthetic and hold only the fields the code reads today (no `CurAddr`, `Relay`, `KeyExpiry`, `PrimaryRoutes`); the board runs Tailscale 1.90.0 | `fixtures/board/tailscale-status.json`, `tailscale-prefs.json` |
| A way has no page: `Way` gives fields, checks, looks and a plan; the page is the job's | `core/src/job.rs` (`Way`), `writing-a-job.md` section 1 |
| The tunnel's `Seen` tells its two ways apart by comments | `jobs/tunnel/mod.rs:100-135` |
| `avahi-daemon` already runs on the board, listening on every address at UDP 5353 | `fixtures/board/ss-tuanp.txt:2-3,9` |
| The access point's radio allows `#{ managed } <= 2, #{ AP } <= 16` on one channel; neither radio lists mesh point; the USB radio lists AP/VLAN, the built-in one does not | `fixtures/board/iw-phy.txt:26-32`, `:953-955`, `:1732-1737` |
| The wake-up packet already goes to the broadcast address of the network the device is on | `jobs/devices/mod.rs:124-126` |
| A log server (rsyslog `omfwd`) is built in the system job | `programs/rsyslog.rs`, `jobs/system/mod.rs:184` |
| The health tick is where news appears (`take_news`), and where the watched jobs are looked at on a timer | `server/src/health.rs:114-132` |
| Five places already run a command outside any plan | `health.rs:103`, `schedule.rs:321`, `boot.rs:225`, `new_end.rs:148`, `listen.rs:79` |
| No test or gate reads `docs/judging` or `docs/board` | `grep` over `core`, `packages`, `server`, `scripts/check.sh` |

Sizes past lanes measured on the board binary, used for every guess below: a few glossary rows
+9 KB (learn); a manual built in +25 KB (engineer); two stylesheets and a reader +51 KB (look);
a planner with its reader +66 KB (wifi); a new job with its module and chapter +97 KB (board);
metrics across 28 jobs and a page about +100 KB (ui); a settings import +104 KB (dropin); lists,
presets and metrics +113 KB (shield); the monitor with pictures, a command and a tool +117 to
+122 KB (monitor). Rule of thumb from these: a new job with one way and its chapter is 90 to
110 KB, a new way 30 to 60 KB, a section 10 to 30 KB.

---

## 1. Sub networks

### 1.1 The user's words, and the plain names

"A network for guests." "My smart plugs should not see my laptop." "The cameras must never
phone home." "A network for work." "Put this cable port on the cameras' network." "Why can't
my phone find the printer on the other network?"

| Plain word | Expert term | Meaning |
|---|---|---|
| **network** | LAN segment: a bridge, a subnet, its pool; reached by a Wi-Fi name, a VLAN or a cable port | One street behind the router. The first is `home`; the owner makes more, each with a short name. |
| **network kind** | zone policy | What a network may reach. Five words, the gatekeeper's: `home`, `guest`, `things`, `local`, `isolated`. |
| **things network** | IoT zone: the LAN may initiate, the zone may not | For plugs, speakers and TVs: they use the internet; home devices may start conversations with them; they may start none with home. |
| **local network** | no-internet zone | For cameras: home reaches them; they reach nothing, the internet included. |
| **plain cable port** | untagged (access) bridge port | A cable port that belongs to one network, with no tag. |
| **inside networks** | LAN-side bridges, as a machine fact | Every network behind the router as read from the machine, the same for every job. |
| **a network's own dnsmasq** | per-bridge instance (`wick-dnsmasq@<bridge>`), one `--conf-dir` each | One address-and-name server per routed network, with a folder of its own where each job writes one file. |
| **recipe** | guided multi-job change; a set of proposals | Several jobs' plans in order that together do one thing. Each is still checked, applied and kept on its own. |

### 1.2 Is "a network" a thing a user makes any number of, or two fixed jobs?

Any number, and the code is half way there. Since batch 5 the list lives in the home network
job (A72). What is fixed is everything around it. To make a working "things" network today the
owner must: add the line on Home network; add a zone line on Gatekeeper, or the new bridge is
turned away; give up on a Wi-Fi name for it, because the radio has one extra name and it is
wired to `br-guest`; accept NetworkManager's own range and lease; accept that home cannot reach
it (no kind allows it, and NetworkManager's shared table refuses it anyway); and lose IPv6 at
home, which is refused beside a second shared network. So: one job holds the list, one job (the guest wall) serves one bridge, and
six jobs know "the main network and the others".

### 1.3 The shape

**No new job for networks.** A job per network would need a settings file, a page, a helper
entry and layout items per network, and still could not write the six other jobs' parts (A23).
A "networks" job that wrote them would import them all (A33). So (P-1) a network is a row, and
every job that does something per network keeps its own rows, keyed by the network's name,
with `home` for the main one.

**One shared module finds the inside networks** (P-2; ARCH-1). `packages/router/src/networks.rs`,
beside `address_plan.rs`. It owns the looks (NetworkManager's profile list, `ip -j addr`,
`iw dev`), one struct (name, bridge, profile, address, shared or routed, up or not, cable and
VLAN ports, Wi-Fi names in it) and the list of what restarts when a bridge is rebuilt (A75,
A125). Ten files stop naming `br-wick`.

**What each job keeps per network.**

| Job | Per-network rows | What the way runs and writes | Table |
|---|---|---|---|
| home-network (the list) | `networks`: `<name> <address/size>` (as today). `vlans` (as today). New `ports`: `<cable port> <network>` | `nmcli connection add/modify/delete` on `wick-net-*`, `wick-vlan-*`, and a port profile `wick-port-<port>` as a bridge port; bring the bridge up, restart what was bound to it | none |
| gatekeeper (what may cross) | `zones`: `<name> <kind> <connections>` with two new kinds, `things` and `local` (P-4). `forward_rules` as today for the small things | its whole table, checked then loaded in one step | `inet wick_gatekeeper` (one table, every network a set of names inside it: P-3) |
| guest-network (the wall) | as today: the guests' bridge and range | its table | `inet wick_guest` |
| wireless-network | more Wi-Fi names: the guest's five fields become a group drawn once per extra name, each with the network it joins | one more `bss=` block per name in `/etc/hostapd/<radio>.conf` with `bridge=br-<network>`; restart the radio's hostapd | none |
| address-pool | the dnsmasq way gains `pools`: `<network> <first> <last> <lease>` (NetworkManager's way cannot choose a range before 1.52, and says so today) | `/etc/wick-dnsmasq/<bridge>.d/pool.conf`, `wick-dnsmasq@<bridge>.service` | none |
| name-lookup | a third way, `own` (P-6): which networks may look up home names (`local_names_for`, default `home`) | `/etc/wick-dnsmasq/<bridge>.d/names.conf`; forced DNS already covers every inside bridge (A127) | `inet wick_names` |
| ipv6 | a way for routed networks: `networks_v6` (which networks get a /64 of the local prefix, and of a delegated one when it is at least a /60) | `/etc/wick-dnsmasq/<bridge>.d/ipv6.conf` with `ra-param=<bridge>` and a `constructor:<bridge>` range | none |
| finder (new, section 3) | `pairs`: `<network> <network>` | section 3 | `inet wick_finder` |
| traffic-shaping | a speed cap per network, like the device limit | one policer per bridge in its own table | `inet wick_shaping` |
| usage | nothing new: the monthly history is per connection, so per network already | - | `inet wick_usage` |
| devices | nothing new: wake-up packets already go to the device's own network | - | none |

**The five kinds** (P-4), each a fixed set of rules in the gatekeeper's own table:

| Kind | Reaches the router | Goes on to | Who may start conversations into it |
|---|---|---|---|
| `home` (today) | its services, never the admin doors (A87) | uplink, tunnel | nobody. (A network that should share the main network's trust, admin doors included, goes in the main `home` list, as today.) |
| `guest` (today) | an address, names, the ICMP IP needs | uplink | nobody |
| `isolated` (today: the guests' rules under another word; for a work laptop) | as guest | uplink | nobody |
| `things` (new) | as guest | uplink | the main home networks |
| `local` (new) | as guest | nothing | the main home networks |

`local` works on a shared network as it is (a drop in the gatekeeper's table wins). What
`things` adds does not: NetworkManager's own table still refuses new connections into a shared
bridge, so the page must say "home reaches it once this network is routed", as the tunnel page
says today.

**How another job learns a network's kind** (A23: not from the gatekeeper's settings). The
gatekeeper's table gets one named set of interface names per kind (`kind_guest`,
`kind_things`...), which its own rules use, named once in `programs/nft.rs` beside `DOORS`.
The wireless job (P-5), the finder (P-12), the per-network card and the anywhere network's
offer check read the running rules, as IPv6 already reads whether the guard runs (A42). A
network in no set is turned away, and the card says so. (Sets of interface names on nft 1.0.9:
to check on the board with the rest of O22.)

**Fields** (new or changed; every other field keeps its key).

| Page | Key | Label | Kind | Default | Range |
|---|---|---|---|---|---|
| Home network | `ports` | Cable ports | lines as rows: cable port, network | none | at most `most_ports` |
| Home network | `most_ports` | Most cable ports | parameter | 16 | 1 to 64 |
| Gatekeeper | `zones` | Other zones | lines (kept) | none | kind is one of five words |
| Wireless network | `guest_*` (kept), `name2_*`, `name3_*`... : `_on`, `_name`, `_password`, `_security`, `_network`, `_apart` | Wi-Fi name 2, 3... | toggle; text (1 to 32 bytes); secret (8 to 63); choice (WPA2/WPA3, WPA3, open); choice of the inside networks; toggle | off; empty; empty; WPA2/WPA3; `guest` for the first; on | - |
| Wireless network (hostapd way) | `most_wifi_names` | Most Wi-Fi names on the radio | way parameter | 4 | 1 to 8, never above the radio's `#{ AP }` from `iw phy` |
| Address pool (dnsmasq way) | `pools` | Pools | lines as rows: network, first, last, lease | none (the main network keeps `first`, `last`, `lease_seconds`) | lease within the job's shortest and longest |
| Name lookup (own way) | `local_names_for` | Who may look up home names | lines: network names | `home` | inside networks |
| IPv6 (routed way) | `networks_v6` | Networks with IPv6 | lines: network names | `home` | inside networks |
| Traffic shaping | `network_limits` | Speed cap per network | lines as rows: network, down, up | none | as the device limit |

**Sections** (anchors a layout can point at; the old menus' "Networking", "VLANs" and
"Interfaces" items land here). Home network: `networks` and `vlans` (built), new `ports` and
one `network-<name>` card each. Gatekeeper: `zones` (built). Wireless network: `guest` (built),
new `names`. Address pool: new `pools`. Name lookup: new `who-may-ask`. IPv6: new `networks`.

**Metrics.** Home network keeps `home_networks`, `home_networks_up`, `home_vlans` and gains
`cable_ports_joined`. Per network, as numbers named by the network (the form `set_size_<list>`
already uses): `devices_on_<network>`, `leases_on_<network>`, `pool_full_<network>`. The
gatekeeper gains `turned_away_from_<network>` from a counter on each kind's drop rule. Wireless
gains `wifi_names` and `devices_on_<wifi name number>`.

**A per-network card** on the Home network page, drawn from the networks module and each job's
leftovers on the machine (the pattern the Guest network page and `leaving_card` already use):
the bridge, who lends addresses, who answers names, its kind in the running gatekeeper table or
"turned away", its Wi-Fi names, its ports, IPv6, finder pairs. A missing part is a link with a
suggested line (A58).

**The recipe "Add a network"** (P-7; ARCH-6). A few answers (name, kind, address, a Wi-Fi name
or not, a port or not) fill four jobs' forms, as the DD-WRT import fills thirteen
(`packages/router/src/dropin/`). Each job then checks, plans, applies and keeps on its own, in
this order, so the network is ruled before anyone can join it:

1. Gatekeeper: the zone line. The bridge does not exist yet; the rule is ready when it does.
2. Guest network: the wall, only for kind `guest`.
3. Home network: the network, its VLAN or port.
4. Wireless network: its Wi-Fi name. Refused until a running table rules the network (P-5).
5. Finder: a pair, when home should find its devices.

The recipe's page shows each part done or not, read from the machine. Applying one plan forgets
the others (they were made against the router as it was), so the page offers the next one
freshly, as the import does.

### 1.4 What must change for N networks without breaking A22, A23 and A33

- **A22 holds as written.** One table per job, however many networks (P-3): a job's table names
  its networks as a set of interface names. Tables stay as many as jobs, so the boot order, the
  drift check and "a drop in any table wins" are unchanged. No network is told apart by a mark:
  there is no free bit.
- **A23 holds.** No job reads the home network's list. Each finds the networks on the machine
  through the one module, and keeps its own rows. Where the owner's intent must reach a second
  job (the kind), the owner writes it there, helped by a suggestion or the recipe.
- **A33 holds.** The module is shared, like `address_plan.rs`; a test like the one in
  `registry.rs:203` fails on `"br-wick"` in a job.
- **What changes:** A87 (two more kinds), A77 (the on-air rule for every network that is not
  home, P-5), A74 (the pool's own dnsmasq on every network), A24 and A125 (a folder per routed
  network beside NetworkManager's one shared folder, P-6, which is O25's answer if the owner
  agrees).

**The two tracks.** Shared mode gives a network its pool, names and sharing for free, so the
first track (kinds, Wi-Fi names, ports, the recipe) works on the board as it runs. But shared
mode also closes every network to new connections from outside it, shares one dnsmasq folder
and forbids IPv6 beside a second network. So "home reaches things", names kept from guests,
a blocklist per network and IPv6 on every network all need the second track: routed networks,
each with its own dnsmasq (P-6). That track is five stories and can only be proven on the
board.

### 1.5 Seams and recordings

Nothing new goes through the machine seam: every question is a program or a file, every change
a command or a whole file. The linux adapter needs nothing. The simulated one needs boards that
do not exist (ARCH-4).

Recordings only the owner can make (members never touch the board); the first three are on
O22's list already:

- two shared networks up at once: `ip -j addr`, `nmcli` profile list, `ss`, and, as root,
  `nft -j list ruleset` with both `nm-shared-*` tables (the ruleset recording is synthetic
  today);
- hostapd with a second and third `bss=`: `iw dev`, `hostapd_cli -i <name> status`,
  `/sys/class/ieee80211/phy0/address_mask`;
- the pool's own dnsmasq beside NetworkManager's on one bridge (two servers on port 67);
- a VLAN port and a plain port in a bridge: `ip -d -j link show`;
- `bridge -j fdb show br br-wick`, a new question, so the lock-out check can say which port the
  owner's own device is behind.

### 1.6 Lock-out and undo

| A plan that | Can break | Covered by | Refused when |
|---|---|---|---|
| adds a network | nothing of the owner's; every shared network restarts if a shared file changes (Wi-Fi drops about 5 s) | keep or undo; the undo deletes what was added | the range overlaps any other (N-04, built); the name exists |
| moves a cable port to another network | the owner, if their device is behind that port | keep or undo; the plan says "you are on this port" from the bridge's table | never refused: said, high impact |
| adds a Wi-Fi name | every Wi-Fi device for about 5 s (the radio's hostapd restarts) | keep or undo, with the rejoin notice that exists | no running table rules its network (P-5); the radio has no room |
| changes a zone's kind | whoever relied on the old kind | the gatekeeper's lock-out check (E-07), keep or undo | it would turn away someone talking to an admin door now |
| removes a network | devices on it | keep or undo puts the profiles back as read | a Wi-Fi name, a port or a VLAN is still in it (built for Wi-Fi names; the same check for ports) |
| takes a network out of shared mode | names and addresses on it, for a gap | the three handovers that exist, each with its own keep window | the pool's own dnsmasq or a sharing table is not running (machine facts, built for the main network) |

Other networks never carry an admin session: a home-kind owner zone never reaches the admin
doors (A87), and the first guard lets only `br-wick` and `tailscale0` reach the router. So only
the main network's address and the owner's own port can lock anyone out here.

### 1.7 Build order

| Story | Owns | Waits for | Size guess |
|---|---|---|---|
| N1 the inside networks module (ARCH-1) | new `networks.rs`; what moves out of `programs/dnsmasq.rs`, `nmcli.rs`, `hostapd.rs`; one line in each of ten ways | a quiet moment: it sweeps job files | about 0 (code moves) |
| N2 two more kinds | `jobs/gatekeeper/{rules,nftables,mod}.rs`, its chapter | - | 15 to 25 KB |
| N3 more Wi-Fi names | `jobs/wireless_network/{mod,hostapd}.rs`, `programs/hostapd.rs`, its chapter | N1 | 40 to 60 KB |
| N4 plain cable ports, the per-network card | `jobs/home_network/{mod,nm_bridge}.rs`, `programs/nmcli.rs` (added lines) | N1 | 25 to 35 KB |
| N5 recipes, and "Add a network" | new `packages/router/src/recipes/`, new `server/src/recipes.rs`, the general half of `dropin/mod.rs` | N2, N3, N4 (their keys), ARCH-6 | 60 to 100 KB |
| N6 pools on every network (dnsmasq way) | `jobs/address_pool/{mod,dnsmasq,options}.rs`, `programs/dnsmasq_conf.rs` | N1; the owner on O25 | 40 to 60 KB |
| N7 routed other networks | `jobs/home_network/routed.rs` | N6 | 25 to 40 KB |
| N8 name lookup's own way | new `jobs/name_lookup/own.rs`, `dnsmasq_common.rs` | N6 | 40 to 60 KB |
| N9 IPv6 on routed networks | new `jobs/ipv6/routed.rs` | N6 | 40 to 60 KB |
| N10 a speed cap per network | `jobs/traffic_shaping/table.rs` | N1 | 10 to 15 KB |

Side by side after N1: N2, N3, N4, N10 (different folders). N5 last of the first track. N6
then N7, with N8 and N9 side by side after N6. First track about 150 to 235 KB, second about
145 to 220 KB.

### 1.8 Not built, and why

- **A job per network, or a networks job.** Section 1.3.
- **A wall per network.** The gatekeeper's kinds rule every network in apply mode (a
  high-impact plan cannot run without the guard, A38), and the first guard turns other networks
  away when the kept table will not load. The guests' own wall stays as the second lock it is.
- **One plan across jobs** (one Keep for the whole recipe). It would amend A55's "never one
  across jobs" and "one change at a time", and the applier would carry a job per step as it
  carries a way per step for handovers. Possible later; the owner's call (section 8).
- **Bonding and a switch chip's port map.** Not on this board (A72).
- **A network told apart by a mark.** No free bit, and names do it.
- **Private VLANs and 802.1X on cable ports.** Nobody at home asks for them.

---

## 2. Tailscale

### 2.1 The user's words, and the plain names

"Is it up?" "Which of my devices are on it, and am I talking to them straight or through a
relay?" "Let my laptop reach home from the hotel." "Send this router's internet out through my
flat." "Why did it stop working after six months?"

| Plain word | Expert term | Meaning |
|---|---|---|
| **anywhere network** | mesh VPN, overlay network (a Tailscale tailnet) | The owner's own devices, wherever they are, on one private network with this router. |
| **way in** | remote admin path (the tailnet interface among the admin tunnels) | The road the owner reaches these pages by from far away. wick never closes it by itself. |
| **straight / through a relay** | direct (UDP between the two) / DERP relay / peer relay | How two of the devices talk: to each other, or through a helper in between, which is slower. |
| **networks to offer** (kept) | advertised routes; a subnet router | Home networks the other devices may reach through this router. |
| **way out for others** | advertised exit node | Other devices may send their internet through this router. |
| **key end** | node key expiry | The day the router's login to the anywhere network runs out (180 days unless turned off there). After it nothing connects until a person logs it in again. |
| **helper for others** | peer relay server | This router passes traffic between two other devices that cannot reach each other straight. |

A job is named for the issue it solves, not for the program that solves it. "Anywhere
network" is a proposal; the name is the owner's to choose (as O3 is).

### 2.2 The shape: a job of its own (P-8; ARCH-5)

Tailscale stops being a way of the tunnel and becomes the first way of a new job,
`anywhere-network`. Three reasons, each read in the code: it and WireGuard run at the same time
on the recorded board after the documented handover, and then no page shows Tailscale's own
state (it is only looked at beside, to plan a handover back); a way has no page, and what users
expect of Tailscale is mostly things to see; the tunnel's `Seen` already names its two ways in
comments. The job fits "features are jobs, ways are alternatives":
a second way could be the same program against another coordination server, or another mesh
program.

What moves: `jobs/tunnel/tailscale.rs` and `way_in_tests.rs` to `jobs/anywhere_network/` (the
tests then guard every job's plans, not one handover). The tunnel keeps WireGuard and its
`full_tunnel_allowed` switch. What stays where it is: `programs/tailscale.rs` (the readers),
`firewall.rs` `TAILSCALE_MARK_MASK`, the road rules' numbers (5210 to 5270 stay Tailscale's;
wick's are 10000 to 19999), the gatekeeper's tunnel zone, the 41641 door, and both first
guards. No table of its own: Tailscale's own chains are a foreign table, read and never
changed (A22).

A kept `tunnel.json` that names the way `tailscale` needs one named rule: the tunnel job reads
it as "no settings of mine", adopts again, and the journal says the settings moved. wick has not
run in apply mode on any board yet (O14), so this is one test, not a migration tool.

### 2.3 Reads (looks; nothing changes)

| What the page shows | Read from |
|---|---|
| State (running, stopped, needs login), this router's name and addresses, the network's name | `tailscale status --json`: `BackendState`, `Self`, `CurrentTailnet` |
| Each other device: name, system, online, used in the last minutes, straight or through which relay, last handshake, bytes each way, whether it offers a way out or networks | the same: `Peer[]` `Online`, `Active`, `CurAddr`, `Relay`, `PeerRelay`, `LastHandshake`, `RxBytes`, `TxBytes`, `ExitNodeOption`, `PrimaryRoutes` |
| The key's end, and whether it is past | `Self.KeyExpiry`, `Self.Expired` |
| Networks offered, and which are approved and in use | prefs `AdvertiseRoutes` against `Self.PrimaryRoutes` |
| Whether this router is approved as a way out | `Self.ExitNodeOption` |
| The exit node in use and whether it is alive | `ExitNodeStatus` |
| Problems Tailscale itself reports | `Health[]` |
| The settings as they are (for exact undo) | `tailscale debug prefs` (a debug command; the way says so when it cannot read it, as today) |
| Whether forwarding is on | `/proc/sys/net/ipv4/ip_forward`, `/proc/sys/net/ipv6/conf/all/forwarding` |
| Whether the gatekeeper lets the tunnel reach home or the uplink | the running rules (`nft -j list ruleset`), never the gatekeeper's settings (A42) |
| Whether Tailscale's rules are whole | `ip -j rule` (5210 to 5270) |
| Who is talking to an admin door through `tailscale0` now | `ss` (the gatekeeper's lock-out reader, shared in `programs/ss.rs`) |
| MagicDNS on the router | `resolvectl status` (the `tailscale0` link) |
| Only when asked (a one-time request, A79): can UDP get out, is the NAT hard, which relay is nearest | `tailscale netcheck --format=json` (it sends probes; K-03) |

**Sections:** `now` (the first card: state, this router, the key's end), `devices`, `offer`
(networks to offer, way out for others), `use` (exit node, networks others offer, name
servers), `helper`, `connect` (connected, join). In the layouts it takes the old menus' VPN
places beside the tunnel.

**Metrics:** `anywhere_state` (a state), `anywhere_devices`, `anywhere_online`,
`anywhere_straight`, `anywhere_through_relay`, `key_seconds_left`, `networks_offered`,
`networks_approved`, `way_out_in_use` (a state), `anywhere_bytes_in`, `anywhere_bytes_out`.

### 2.4 Plans

Each new setting is one `tailscale set` with that one flag, its own rated allowance, and its
undo is the same flag with the value that was read. The settings built today keep their one
command with its four flags: its allowance is exact and tested.

| Setting (key) | Kind, default | The plan runs | Undo | Checked first |
|---|---|---|---|---|
| Exit node (`ts_exit_node`, built) | text, empty | `tailscale set --exit-node=<address> --exit-node-allow-lan-access=true` | the values read | the device exists and offers one; the job's own switch is on (`full_tunnel_allowed`: the tunnel's key and words, kept by both jobs); this router is not offering a way out itself |
| Use networks others offer (`ts_accept_routes`, built) | toggle, off | `tailscale set --accept-routes=<bool>` | the value read | no other device's network overlaps one this router is on (P-10) |
| Networks to offer (`ts_offer`, built) | lines: a range, or a network's name | `tailscale set --advertise-routes=<list>` | the list read | a network this router is on, never the uplink's (built); not closed by NetworkManager's shared table (built); forwarding on; the page says when the gatekeeper's "tunnel to home" is off, and when Tailscale's admin page has not approved it |
| Way out for others (`ts_offer_exit`, new) | toggle, off | `tailscale set --advertise-exit-node=<bool>` | the value read | forwarding on for IPv4 and IPv6; this router uses no exit node; the page says when "tunnel to uplink" is off |
| Take its name servers (`ts_accept_dns`, new) | toggle, as found (on, on the board) | `tailscale set --accept-dns=<bool>` | the value read | the page says when the anywhere network decides all of this router's name servers (the `tailscale0` link routes `~.`) |
| Helper for others (`ts_relay_port`, new) | number, 0 = off | `tailscale set --relay-server-port=<port>` (empty to stop) | the value read | 1024 to 65535; the page says "this router is behind another NAT, nobody can reach a helper here" when that is so (a machine fact the uplink already reads) |
| Its name there (`ts_name`, new, advanced) | text | `tailscale set --hostname=<name>` | the value read | one name label |
| Connected (`on`, new) | toggle, as found | `tailscale down`, or `tailscale up` with no flags (to confirm on the board that this keeps every setting) | the other one | section 2.5 |
| Join (`ts_join_key`, new; a request, never stored) | secret | write the key to `/run/wick-anywhere/join.key` (0600), `tailscale up --auth-key=file:/run/wick-anywhere/join.key --timeout=15s`, remove the file | none (A79: no undo; said on the plan) | the state is "needs login"; the key never rides a command line (F-07) |

Not plans, by design:

- **MagicDNS for home devices.** The page offers one suggested line for name lookup's
  per-domain servers, `<the network's suffix> 100.100.100.100` (A58). Name lookup already lets
  `ts.net` past rebinding protection (A128).
- **Access rules for tailnet traffic.** The gatekeeper's: the tunnel zone, its two switches and
  forward rules by zone or address. A device's tailnet address is still the sender in the
  forward chain (Tailscale rewrites it only after). Who may use the tailnet at all is decided
  in Tailscale's own admin page; the page says so.
- **Key end.** Read, shown, and told (section 4: a limit on `key_seconds_left`, default 14
  days). Never renewed by a plan: renewal needs a person in a browser, and Tailscale's own page
  warns it may drop the connection. The page says what a router should have: key expiry turned
  off for this device in Tailscale's admin page.

### 2.5 What can lock the owner out

| # | What | Why | wick's answer |
|---|---|---|---|
| L1 | `tailscale logout`, `up --force-reauth`, `up --reset` | the login is gone; no undo command can bring it back | never declared by any way, so core, the machine and the root helper all refuse it (P-9) |
| L2 | `--shields-up=true` | every incoming connection over the tailnet is refused, these pages and SSH included | never declared (P-9) |
| L3 | `tailscale down` | the way in closes | one high-impact plan, undone by `tailscale up`; refused while an admin door is being talked to through `tailscale0`; an agent's waits for the owner; never a schedule, never boot (P-9) |
| L4 | Accept routes, when another device offers a network this router is on | rule 5270 (table 52) comes before the main table, so replies to home devices go into the tunnel; wick's own rules come after 5270 and cannot out-rank it | refused at check; and checked again at every look, because someone else can offer the route later: then every page says so (P-10) |
| L5 | The key's end | time, not a plan | section 2.4 |
| L6 | A gatekeeper plan that drops `tailscale0` from the admin tunnels | the doors close to it | built: the lock-out check (E-07) |
| L7 | An exit node that dies | this router's internet, not the way in: the recorded rule 5210 sends packets marked `0x80000` to the main table, which is how Tailscale keeps its own traffic off the exit node | keep or undo; "Press Keep only if the internet works" (built) |
| L8 | The clock at 1970 after a power cut | Tailscale cannot check certificates until time is synced | nothing to do; the page says "waiting for the clock" (L-08) |
| L9 | An upgrade of the tailscale package | it restarts and comes back | the software job's notice |
| L10 | wickd listening only on the tailnet address while Tailscale is off | the listener's address is gone | the Connected plan says so when wickd listens there |

What wick never touches: Tailscale's mark bits (A120), its rule numbers, its table 52, its
chains, its state file, its unit. `way_in_tests.rs` checks every job's plans for those.

### 2.6 Seams and recordings

Nothing new at the machine seam. Recordings only the owner can make, each cleaned by the
script before it enters the repository (the status holds public addresses of other devices,
node keys and, under `User`, e-mail addresses: the cleaning script needs rules for all three,
and the private-values test already refuses e-mail and public addresses):

- `tailscale status --json`, whole;
- `tailscale debug prefs`, whole;
- `tailscale netcheck --format=json`;
- `tailscale version`, and `tailscale up --help` (to confirm `--auth-key=file:` and `--timeout`
  on 1.90, which the page read today does not show);
- the two forwarding files under `/proc/sys`;
- as root, `nft -j list ruleset` with Tailscale's own chains.

From these, synthetic boards (ARCH-4): needs login; stopped; a key five days from its end; a
device through a relay; a device that offers a network this router is on.

### 2.7 Build order

| Story | Owns | Waits for | Size guess |
|---|---|---|---|
| T1 the job, moved and drawn | new `jobs/anywhere_network/`, `jobs/tunnel/{mod,way_in_tests}.rs`, the registry, layouts and backup lines, a chapter | P-8 agreed | 90 to 110 KB, less what moves |
| T2 everything to see | `programs/tailscale.rs`, the job's page and metrics | T1; the whole status recording (a synthetic one can start it) | 15 to 25 KB |
| T3 the new settings, one flag each | `jobs/anywhere_network/tailscale.rs` | T1 | 30 to 50 KB |
| T4 the checks that guard the way in (L3, L4), and the overlap banner | the same file, `server/src/pages.rs` (one banner) | T2 | 10 to 20 KB |
| T5 the key's end as a limit | the limits table (section 4) | M3 | under 5 KB |
| T6 the recipe "Share home with the anywhere network" (offer, gatekeeper switch, name lookup line) | `recipes/` | N5, T3 | 5 to 10 KB |

T1 alone first; T2 and T3 side by side (different files); the lane is about 150 to 220 KB.

### 2.8 Not built, and why

- **Tailscale's own SSH** (`--ssh`). It hands logins to the tailnet's policy, past the Admin
  access page's SSH rules and the helper's guard on sshd's files (A94). The page shows it when
  someone turned it on by hand.
- **Funnel and Serve.** A door to the internet that the gatekeeper and door forwarding do not
  see (A86: one owner of the way in).
- **A certificate from Tailscale for these pages** (`tailscale cert`). Wanted (no browser
  warning over the tailnet, A25 names it), but it is the admin access job's and needs a renewal
  line every 90 days. Later, its own story.
- **Tailnet lock, tags, policy.** Decided in Tailscale's admin page, not on a router.
- **`--snat-subnet-routes=false`.** Useful (home devices would see who is calling), but
  Tailscale's page warns about it together with an exit node. An advanced switch, later.
- **Running the coordination server.** Not a router's job.

---

## 3. Relay

### 3.1 What a router user means by the word

| Kind | The user's words | Plain name | Job, way or section | What runs it on the board |
|---|---|---|---|---|
| Wi-Fi relay, routed | "Join the hotel's Wi-Fi and give me my own" | **Wi-Fi relay** | built: the uplink's Wi-Fi way plus the home Wi-Fi. Missing: scan and join, one page that says so, one radio | NetworkManager and hostapd, both there |
| Wi-Fi relay on one radio | "I have only one radio" | **one-radio relay** | a rule in the wireless job, not a way (P-14) | the built-in radio allows it (`managed` and `AP` on one channel) |
| Client bridge, WDS | "Make my cable devices part of the other Wi-Fi's network" | **Wi-Fi bridge** | a way of the uplink, plus the home network without a pool: a recipe | 4-address frames on both ends; the other side must offer them, and the built-in radio lists no AP/VLAN, so it cannot be that other side. Designed, not built |
| Pseudo-bridge | the same, when the other side cannot do WDS | - | not built (3.6) | proxy ARP, host routes, an address relay |
| Mesh backhaul | "Two of these boxes, one network" | **mesh link** | a way of the wireless job; neither radio lists mesh point, so `runs_here` is no | not on this board |
| Access point mode | "Just be an access point behind my other router" | **access point mode** | a recipe over five jobs; lifts "never bridge the uplink into home" | the owner's call (section 8) |
| DHCP relay | "Another server hands out the addresses" | **address relay** | a field of the address pool's dnsmasq way, per network | dnsmasq `dhcp-relay`, there |
| DNS forwarder | "The router answers names and asks someone else" | name lookup | built | dnsmasq |
| Tailscale as relay: subnet router | "Reach home from the tailnet" | networks to offer | built; section 2 | tailscale |
| Tailscale as relay: exit node | "Leave through home" | way out for others | section 2, new | tailscale |
| Tailscale as relay: peer relay | "Help my devices talk when they cannot reach each other" | helper for others | section 2, new | tailscale 1.86 or later (the board's recording says 1.90.0) |
| Tailscale's own relays (DERP) | "Why is it slow?" | through a relay | section 2: read and shown | Tailscale's servers |
| mDNS and SSDP across networks | "Find the printer on the other network" | **finder** | a new job | avahi for names (running on the board; elsewhere the software job installs it); wickd's own repeater for searches |
| IGMP proxy | "The provider's TV" | group TV | a new job; designed, not built (3.6) | `igmpproxy`, to be installed by the software job |
| Wake-on-LAN across networks | "Wake the PC on the other network" | wake | built: the packet goes to the device's own network | wickd |

**Which was meant.** I think the **Wi-Fi relay**: the sentence lists the menu of a travel
router (sub network, Tailscale, ad block, relay, monitoring), that menu's "relay" is the
repeater, and this board runs as one today (a hotel's Wi-Fi on the USB radio, its own Wi-Fi on
the built-in one). The second reading is Tailscale's relay roles, since the word follows
"tailscale" closely. Every kind above has a place, so the owner's answer changes the order, not
the design.

### 3.2 The shape: "Relays" is a place, not a job (P-11)

A job called relay would own five mechanisms that belong to five jobs. The layouts already
have the answer: a place (A55), one page that shows each job's part under the old page's
words. "Relays" in the Simple layout, with parts: Wi-Fi relay (uplink, section `wifi`), address
relay (address pool, section `relay`), finder, the anywhere network's relay roles, and group TV
when it exists. No Rust: three JSON items and the sections' anchors.

### 3.3 The pieces

**Wi-Fi relay** (uplink and wireless network).

| Page | Key | Label | Kind | Default |
|---|---|---|---|---|
| Uplink (Wi-Fi way) | `scan` | Look for networks now | a request (A79), never stored | - |
| Uplink (Wi-Fi way) | `wifi_network`, `wifi_security`, `wifi_password` (built) | - | - | - |

`scan` runs `nmcli device wifi rescan ifname <radio>` and the next look lists what was heard
(a recording of the list exists, `nmcli-wifi-list.txt`; no reader yet). The uplink's "now" card
says "Wi-Fi relay: joined <name> on <radio>, serving <own name> on <radio>". The rule for one
radio (P-14): when the access point's radio also carries the uplink's link (`iw dev`, a machine
fact), the wireless job offers only that link's channel and says the speed is about half.
Metrics exist (`uplink_signal`, `uplink_rate`), and the monitor already watches them.

**Address relay** (address pool, dnsmasq way).

| Key | Label | Kind | Default | Range |
|---|---|---|---|---|
| `relays` | Ask another server | lines as rows: network, server address | none | the server is on another inside network or behind a tunnel; never through the uplink |

Writes `dhcp-relay=<this router's address on the network>,<server>` in that network's pool
file. dnsmasq's manual: it can lend on some interfaces and relay on others, not both on one.
The file checker (`programs/dnsmasq_conf.rs`, A126) learns the one line. Metric:
`relayed_networks`.

**Finder** (a new job, id `finder`, area Home network).

| Key | Label | Kind | Default | Range |
|---|---|---|---|---|
| `on` | Repeat between networks | toggle | off | - |
| `pairs` | Networks that find each other | lines as rows: network, network | none | at most `most_pairs`; never a guest-kind network, the uplink or a tunnel (P-12) |
| `only` | Only these kinds of device | lines (`_ipp._tcp`, `_airplay._tcp`) | empty: all | 32 |
| `most_pairs` | Most pairs | parameter | 8 | 1 to 32 |
| `shouts_a_second` | Most messages passed a second | parameter | 50 | 5 to 500 |

Sections: `now`, `pairs`, `kinds`. The uplink gains `relay` beside `wifi`; the address pool
gains `relay` beside `pools`.

Two ways:

- `avahi` (first, because the program already runs on the board): writes
  `/etc/avahi/avahi-daemon.conf` whole (`allow-interfaces=` the paired bridges,
  `enable-reflector=yes`, `reflect-ipv=no`, `reflect-filters=` from `only`), restarts
  `avahi-daemon.service`; undo puts the old file back and restarts. It is honest about its
  limits on the page: names only (no SSDP), and both sides of a pair find each other. A gain
  even with no pair: today avahi listens on every address, the uplink's too; this way names its
  interfaces.
- `repeater` (second): `wickd repeat`, a small service of its own (P-13), repeats questions
  one way and answers back, so `home things` can mean "home finds things" only, and it proxies
  SSDP searches from its own address so no door has to open for the answers. Pure Rust; it
  needs `SO_REUSEADDR` on port 5353, which the standard library cannot set and `socket2` can
  (already in `Cargo.lock`, brought by the web server's own crates; to be named in the
  manifest with why, as A13 asks).

Its table, `inet wick_finder` (A22): lets the two discovery ports in on the paired bridges
behind a rate limit, counts what is passed and dropped (its metrics: `finder_passed`,
`finder_dropped`, `finder_networks`, `finder_state`), and drops them on every other inside
bridge. The gatekeeper still decides who may connect to what was found.

### 3.4 Seams and recordings

Nothing new at the machine seam; the repeater is a program wick starts and stops with
`systemctl`, and its packet logic is tested as plain functions. Recordings from the owner:
`/etc/avahi/avahi-daemon.conf` as it is, `systemctl show -p ActiveState --value
avahi-daemon.service`, `nmcli -t -f ... device wifi list` after a rescan on the uplink's radio,
`iw dev` while one radio carries both.

### 3.5 Lock-out and undo

| A plan that | Can break | Covered by | Refused when |
|---|---|---|---|
| joins another Wi-Fi as the uplink | the internet, and the way in over it | keep or undo (built: the old profile is kept, `autoconnect no`) | - |
| pins the home Wi-Fi's channel to the uplink's | Wi-Fi devices for about 5 s | keep or undo | the radio cannot carry both |
| relays a network's addresses | devices on that network get no address if the server is wrong or away; the owner too, if it is their network and their lease runs out | keep or undo; the pool's old file goes back; the plan says so when the network is the one the owner's device is on | the server is through the uplink, or on the network being relayed |
| turns the finder on | nothing; it shows one network's device names to another | keep or undo | a pair names a guest network, the uplink or a tunnel |

### 3.6 Build order, and what is not built

| Story | Owns | Waits for | Size guess |
|---|---|---|---|
| R1 scan and join, the relay card | `jobs/uplink/{wifi_client,mod}.rs`, `programs/nmcli.rs` (added lines) | - | 20 to 30 KB |
| R2 one radio | `jobs/wireless_network/mod.rs` | N3 (same file) | 5 to 10 KB |
| R3 address relay | `jobs/address_pool/dnsmasq.rs`, `programs/dnsmasq_conf.rs` | N6 (same files) | 10 to 15 KB |
| R4 finder, the avahi way | new `jobs/finder/`, new `programs/avahi.rs`, the registry, layouts and backup lines, a chapter | N1; N2 (the kinds it refuses) | 60 to 80 KB |
| R5 finder, wickd's own repeater | new `jobs/finder/repeater.rs`, new `server/src/repeat.rs`, a unit | R4; P-13 agreed | 50 to 70 KB |
| R6 the Relays place | the three layout files | R1, R3, R4 | under 2 KB |

R1 and R4 side by side now. Not built:

- **Pseudo-bridge.** IPv4 only, breaks every protocol that shouts, and nothing checks it; the
  routed relay does the same job honestly.
- **Client bridge and mesh.** The built-in radio cannot (no AP/VLAN, no mesh point). Each is a
  way that says "cannot run here" until a board can.
- **Access point mode.** Section 8.
- **Group TV.** No provider line to record or test against (parity 1.28 said the same). The
  design, for when one exists: a job with `igmpproxy` as its way; its own table marks the
  provider's streams with the pinhole bit before the gatekeeper's chain, which already accepts
  that mark (A82), so no new bit and no accept from the uplink in the gatekeeper's rules (A86).
- **A relay for PPPoE, or for UPnP.** Parity already says why.

---

## 4. Monitoring and observability

### 4.1 The user's words, and the plain names

"Show it in Grafana." "Tell my phone when the internet drops." "Who used how much this month?"
"Is the router alive?" "Why did that change take so long?" "My old tool only speaks SNMP."

| Plain word | Expert term | Meaning |
|---|---|---|
| **numbers door** | metrics endpoint, Prometheus text exposition format 0.0.4 (`/metrics`) | Every number wick holds, as text another program reads, behind a read token. It never asks the machine anything. |
| **read on a timer** | sampled jobs, scrape freshness | The jobs wickd looks at by itself every so often so their numbers stay fresh; each costs the programs its look runs, and the page says how many. |
| **heartbeat** | liveness endpoint (`/healthz`); systemd watchdog (`WatchdogSec=`, `WATCHDOG=1`) | wickd saying "I am alive": to a tool that asks, and to the service manager, which restarts it when it stops. |
| **limit** | threshold rule | A line a number should not pass (the pool nine tenths full, the board at 80 °C). Passing it is news. |
| **news** | event: a drop started or ended, a limit was passed | What the monitor noticed, with its time. (The code's own word: `drops::News`.) |
| **place to tell** | alert target: ntfy, a webhook, mail (SMTP) | Where the monitor sends its news off the router, once the owner armed one. |
| **step times** | trace of a plan: a span per step and command | How long each step and each command of an applied plan took. |
| **each device's history** | per-client traffic accounting over time | How much each device sent and received by day and month. Off unless the owner turns it on. |
| **old-tools door** | SNMP agent (net-snmp `snmpd`, v2c or v3, UDP 161) | Lets older monitoring tools read the router's counters. |

"Notice" is taken (what people will notice while a step runs), so an alert is "news told".

### 4.2 What belongs in wick itself, and what is a way that uses a program

| Piece | Where | Why there |
|---|---|---|
| The monitor's memory: latest numbers of every job with their age, histories, drops, limits | a module of its own, outside `jobs/` (P-15; ARCH-2) | every door reads it; it must not sit in one job's folder |
| Numbers door | wickd's own route, like `/graphs` (A100) | one more renderer of numbers wick already holds; the same listener, guard and read token, so no new listener (the reason parity gave for not planning it) |
| Heartbeat | wickd's own route, and the keep tick | it is about wickd itself |
| Limits | data in the monitor, next to `WATCHED` (A152) | one more rule kind |
| News told | a section of the health checks job (parity already names it: `notify`), sent with `curl` | the armed list and the tick are that job's; the program is on the board and declared |
| Step times | the applier and the journal | they already see every command start and end |
| Each device's history | the usage job | its counters and its nightly snapshot exist |
| Logs to another machine | built: the system job's log server | add wickd's own journal lines to what it carries (P-19) |
| Old-tools door | a new job with one way (`snmpd`, to install) | a daemon with a config file and a listener of its own |
| Flow export | not built (4.8) | - |

### 4.3 The idle promise (A20) and wickd's own answer times (A147, A148)

A Prometheus that scrapes every 15 s must not make the router look 29 times. So (P-15): **no
door looks.** The monitor is handed each job's numbers whenever anyone looks at it anyway (a
page, an agent, the timer), and keeps the latest with the time. The door serves those, each
with its age (`wick_number_age_seconds{job=...}`), and a number never read since start is left
out and counted, never shown as zero (BD-05).

Which jobs are read on a timer is the owner's list (today it is fixed: the uplink, once a
minute, about 12 small programs: A20's last amendment). The list is a field; each row shows the
job's cost in programs, counted from its declared looks; the default stays the uplink alone.
With nothing else armed the router does exactly what it does today.

Three costs to say plainly:

- **The token check.** A scrape carries a bearer token, and every token check is an Argon2id
  hash today (black-box H1, queued for Wave D). At one scrape every 15 s that is the largest
  cost of the door. H1 (remember a checked token for a while) goes before M1.
- **The lock.** The door reads the monitor's own small lock, never the lifecycle's, so a scrape
  does not wait for an apply (RQ-H2's rule, kept).
- **wickd's own times.** The door and the heartbeat are ordinary routes: once the web lane
  merges, their p50, p95 and p99 are kept like every other route's and shown on the same page,
  and exported through the door itself.

### 4.4 Fields

| Page | Key | Label | Kind | Default | Range |
|---|---|---|---|---|---|
| Health checks | `read_on_a_timer` | Jobs read on a timer | lines: job ids | `uplink` | at most `most_timed_jobs` |
| Health checks | `most_timed_jobs` | Most jobs read on a timer | parameter | 6 | 1 to 29 |
| Health checks | `limits` | Limits | lines as rows: job, number, above or below, value | four rows as data: `address-pool pool_full above 900`; `board hottest_temperature above 80000`; `usage conversation_table_full above 800`; `anywhere-network key_seconds_left below 1209600` | a number the job measures, in its own unit |
| Health checks | `tell_kind` | Tell me by | choice: off, ntfy, webhook, mail | off | - |
| Health checks | `tell_address` | Where | text: an `https://` address, or `smtps://host:port` | empty | 200 |
| Health checks | `tell_to` | Mail to | text | empty | 254 |
| Health checks | `tell_token` | Its token or password | secret | empty | 256 |
| Health checks | `tell_about` | Tell me about | lines: outage, slowdown, signal, rate, limit | outage, limit | - |
| Health checks | `tell_end` | Also when it ends | toggle | on | - |
| Health checks | `tell_test` | Send a test now | a request (A79), never stored | - | - |
| Health checks | `tell_most_an_hour` | Most messages an hour | parameter | 6 | 1 to 60 |
| Health checks | `tell_wait_seconds` | Wait for the place to answer | parameter | 10 | 1 to 30 |
| Usage | `device_history` | Keep each device's history | toggle, advanced | off | - |
| Usage | `device_history_months` | Months of each device's history kept | parameter | 3 | 1 to 24 |
| `wickd.json` | `heartbeat_seconds` | Heartbeat to the service manager | server parameter | 30 | 0 (off), 10 to 300 |

Sections: on Health checks, `timer`, `limits` and `tell` (parity's planned `notify`) beside
`checks` and `how-it-has-been`; on Usage, `device-history` beside `history`; the plan's page
gains a "step times" card. The numbers door and the heartbeat are addresses, not sections.

One place to tell at first. A list of places, each with its own secret, needs rows with a
hidden column, which no field kind has; the same gap the extra Wi-Fi names work around with
numbered groups.

### 4.5 What each piece runs and writes

- **Numbers door.** `GET /metrics`, content type `text/plain; version=0.0.4`. Each number as
  `wick_<job>_<key>` with its unit said in the name (`_bytes`, `_seconds`, `_ratio`, `_dbm`,
  `_hertz`, `_celsius`, `_bits_per_second`); a state as `{state="..."} 1`; the monitor's
  histories as `wick_check_answer_p50_seconds{check="..."}` and the like; `wick_check_up`;
  `wick_drop_active{kind=...}`; `wick_build_info`. Label values escaped as the format asks. No
  number is named after a device, and no hardware address is a label. Nothing is written.
- **Heartbeat.** `GET /healthz` answers `200 ok` or `503` with one word, to whoever may connect
  at all (A7), with no token and no detail (A-09; it would be the fourth address that needs no
  login): the keep tick ran in the last few seconds, the journal can be written, applying is
  not blocked. And `wickd.service` becomes
  `Type=notify` with `WatchdogSec=`: the keep tick sends `WATCHDOG=1` (the helper already
  speaks this protocol, `helper.rs:308-331`). A wickd that stops ticking is restarted, and its
  start undoes any change nobody kept (A18): so a hung wickd cannot hold a change past its keep
  window (P-20).
- **Limits.** A fifth kind of news beside outage, slowdown, signal drop and rate drop: "past
  its limit", judged over the same few minutes as a drop so one reading is not news. Pure, in
  the monitor.
- **News told.** When the health tick takes the monitor's news (`health.rs:114`) and a place is
  armed, it runs one command through the machine with the health checks way's declaration:
  `curl --silent --show-error --max-time <n> --proto =https --config
  /var/lib/wick/health/tell.curl --data-binary <one line>` (for mail: `smtps` and
  `--upload-file`). The address and the token live in that 0600 file, written by the plan that
  armed the place; the line says what, where on the router, since when and for how long, and
  nothing about any device. Sent at most "Most messages an hour"; what was not sent is counted
  on the page and in the journal. `tell_test` sends one through an ordinary plan step, so the
  owner sees it arrive before trusting it.
- **Step times.** The applier notes when each command starts and ends; the journal line for a
  step gains "took 412 ms"; the plan's page, once applied, lists them; the monitor keeps a
  history of each job's apply time, so "this change usually takes 6 s" can be said before
  Apply.
- **Each device's history.** `wickd usage-snapshot` also adds the per-device counters of
  `table inet wick_usage` to `/var/lib/wick/usage/devices` (owner-only), by hardware address,
  day and month. Turning it on is high impact (A109's rule).
- **wickd's journal to the system log.** Each journal line, with its hash, is also written to
  wickd's standard output, where journald and so the log server get it. That copy elsewhere is
  what shows a line cut off the chain's end (O7, the rest).
- **Old-tools door.** `/etc/snmp/snmpd.conf` written whole (who may ask: the home networks by
  name; a community as a secret, or a v3 user), `systemctl restart snmpd.service`. The root
  helper must refuse every line that makes snmpd run or load something (`extend`, `exec`,
  `pass`, `proxy`, `dlmod`, `perl`, `includeFile`), as it does for sshd and rsyslog (A94).

No piece needs a table of its own or a mark.

### 4.6 Seams and recordings

One thing at the machine seam needs a decision, not code: the health tick would run a command
by itself. Five places already do (section 0), and RQ-M3 asks that everyone outside a plan get
a machine that can only look. So news told is the sixth, and should be the first one on a
short named list that ARCH-3 proposes, not a new habit. Recordings from the owner: `curl
--version` (does it speak `smtps`), a look at `/etc/snmp/` once `snmpd` is installed, `nft -j
list table inet wick_usage` as root. The numbers door, the heartbeat, limits and step times
need none: they are tested with plain numbers.

### 4.7 Lock-out, undo and what is refused

| A plan that | Can break | Covered by | Refused when |
|---|---|---|---|
| arms a place to tell | nothing on the router; a stranger learns the router's news if the address is wrong | high impact (the reason health checks are: K-03); keep or undo removes the file | the address is not `https://` or `smtps://`; it is an address inside the home |
| adds a job to the timer | the idle promise, by that job's programs every round | the page shows the cost; a parameter caps the list | the job's look has a question that leaves the machine |
| turns each device's history on | privacy, not the network | high impact; undo removes nothing already kept, and says so | - |
| turns the old-tools door on | a new listener | high impact; bound to home addresses only; undo puts the old file back | it would listen on the uplink or a guest network |

Nothing here can lock the owner out. What news told must never do is wait for, or take, the
one-change-at-a-time slot: an alert has to leave while a change waits for Keep, and while
applying is blocked. That is why it is not a plan (P-17).

### 4.8 Build order, and what is not built

| Story | Owns | Waits for | Size guess |
|---|---|---|---|
| M0 the monitor as a module (ARCH-2) | new `packages/router/src/monitor/`, `server/src/{health,monitor,auto_check}.rs` | a quiet moment | about 0 (code moves) |
| M1 numbers door, and jobs read on a timer | new `server/src/numbers.rs`, the monitor module, one field in `jobs/health_checks/mod.rs` | M0; H1 (the token check); the web lane's merge | 25 to 40 KB |
| M2 heartbeat | new `server/src/heartbeat.rs`, `server/systemd/wickd.service`, the notify lines moved out of `helper.rs` | - | 5 to 10 KB |
| M3 limits | the monitor module | M0 | 10 to 20 KB |
| M4 news told | `jobs/health_checks/{mod,native}.rs`, `programs/curl.rs` (added lines), `server/src/health.rs` | M0, M3; P-17 agreed; better after ARCH-3 | 30 to 40 KB |
| M5 step times | `packages/router/src/applier.rs`, `journal.rs`, `core/src/screen.rs` (one card) | ARCH-3 (same files) | 10 to 15 KB |
| M6 each device's history | `jobs/usage/{mod,nft_counters}.rs`, `programs/wickd.rs` | P-18 agreed | 20 to 30 KB |
| M7 journal lines to the system log | `packages/router/src/journal.rs`, `server/src/main.rs` (one line) | - | under 5 KB |
| M8 old-tools door | new `jobs/snmp/`, new `programs/snmpd.rs`, `server/src/helper_content.rs`, the registry, layouts and backup lines, a chapter | last | 60 to 90 KB |

M2 and M7 now, side by side with everything. M1 and M3 side by side after M0. The lane is
about 160 to 250 KB.

Not built:

- **Flow export** (NetFlow, IPFIX). Every packet through a program in user space breaks the
  idle promise on a small board, and it sends the finest-grained personal data the router has
  (every conversation of every device) to another machine. If it is ever wanted, the cheap way
  is records of finished conversations from the connection table, not a copy of the packets.
- **OpenTelemetry, a push gateway, a time-series store on the router.** Each is a new crate or
  a daemon with a disk; the numbers door lets the owner's own tool keep the history.
- **Syslog over TLS.** Wanted for a log server off the home network; it needs a package and a
  wider helper rule for rsyslog. Later.
- **A hardware watchdog.** Per board (`/dev/watchdog`, systemd's `RuntimeWatchdogSec`); it
  belongs with the board facts, after the first apply-mode run.
- **Acting on news.** O19, the owner's.

---

## 5. Proposed decisions

One sentence of rule, one of why. "Amends" names the decision it changes; "none" means it adds.

| # | Rule | Why | Amends |
|---|---|---|---|
| P-1 | A network is a row, never a job: the home network job holds the list, and every job that does something per network keeps its own rows by the network's name, `home` for the first. | A job per network could not write six other jobs' parts (A23), and a networks job would import them all (A33). | none (says where A72 leads) |
| P-2 | One shared module, `networks.rs`, finds the inside networks from the machine, and no job names a bridge. | Ten files name `br-wick` today, so every network after the first is second-class in each. | A33 (one more name "named once") |
| P-3 | One table per job, however many networks; a network is never told apart by a mark. | Tables as many as jobs keeps boot order and drift checks as they are, and all eight mark bits are taken. | A22, A120 (made explicit) |
| P-4 | A network's kind is the gatekeeper's zone word, and there are five: home, guest, things, local, isolated; its table holds one named set of interfaces per kind, which is how other jobs read a network's kind. | Users expect "home reaches the printer on the things network" and "cameras never phone home", and today both take hand-written rules; a kind another job must obey has to be a machine fact (A23). | A87 |
| P-5 | A Wi-Fi name joins a network other than home only while a running table already rules that network. | A name on the air is how strangers arrive; today the rule covers only the guests' bridge. | A77 |
| P-6 | Each routed network has its own dnsmasq, with one folder per network and one file per job in it; NetworkManager's one folder stays for shared networks. | One folder for every shared dnsmasq is why guests can look up home names, IPv6 cannot run beside a second network and a blocked site restarts every network. | A24, A74, A125; answers O25 (the owner's) |
| P-7 | A recipe is a set of proposals: a few answers fill several jobs' forms, and each job still checks, plans, applies and keeps on its own, in the recipe's order. | It is what the restore, the reset and the import already are (A50, A96, A146), and it leaves A23 and one change at a time whole. | A50, A58, A96, A146 (generalised) |
| P-8 | The anywhere network is a job of its own; Tailscale is its first way and leaves the tunnel's. | Both run at once, a way has no page, and the tunnel's facts already name its two ways in comments. | A67, A122 |
| P-9 | wick never logs the way in out or raises its shields (no way declares those commands), and turns it off only by the owner's own plan from a session that does not come through it. | A logout cannot be undone by any command, and the owner's standing rule is that Tailscale is the way in. | none |
| P-10 | While the router takes networks others offer, every look checks them against the address plan, and an overlap is said on every page. | Table 52 is asked before the main table and wick's rules come after it, so someone else's approval can cut the home off with no plan of wick's. | none (N-04 at run time) |
| P-11 | "Relays" is a place in the layouts, not a job. | The word covers five mechanisms that belong to five jobs. | none (uses A55) |
| P-12 | The finder repeats only between networks the owner pairs, and never a guest network, the uplink or a tunnel. | A-06's own test tries discovery from the guest side; parity 1.28 refused the whole feature for that reason. | parity 1.28 (neighbour discovery: planned, with this rule) |
| P-13 | wickd may run as a small service of its own for work no board program does, started and stopped by a job's plan. | One-way repeating and SSDP need a program that is not on the board; A91 allows one-shot runs only. | A91 |
| P-14 | One radio, one channel: when the access point's radio also carries the uplink, the wireless job follows that link's channel, read from the machine. | The radio's own rules say so (`#channels <= 1`), and a plan that ignores it takes the Wi-Fi down. | none |
| P-15 | The monitor is a module of its own and every door reads only its memory; which jobs are read on a timer is the owner's list, with each job's cost shown. | A scrape that looked would run hundreds of programs a minute on an idle router. | A20 (its last amendment), A152 |
| P-16 | A number may have a limit, kept as data beside what the monitor watches. | A full pool, a hot board and a key about to end are not "worse than usual"; they are past a line. | A152 |
| P-17 | News is told, not planned: sending the monitor's news to the place the owner armed is a declared, low-rated command the health tick runs by itself, outside the lifecycle, capped per hour and naming no device; arming a place is a high-impact plan. | An alert must leave while a change waits for Keep or applying is blocked; changing the router alone stays O19. | none (beside O19) |
| P-18 | Each device's history is kept only when the owner turns it on, owner-only, for a set number of months, and never leaves through the numbers door or an agent. | Users expect "who used how much this month"; A99 said never. | A99 |
| P-19 | wickd's journal lines, with their hashes, also go to the system log. | The log server then carries them off the box, which is the copy that shows a line cut off the chain's end. | none (answers O7, the rest) |
| P-20 | wickd tells the service manager it is alive, and is restarted when it stops. | A hung wickd would otherwise hold a change past its keep window; the restart undoes it (A18). | none |

## 6. Proposed GLOSSARY rows

The tables in 1.1, 2.1, 3.1 (its plain names) and 4.1 are the rows, in the glossary's own three
columns. Two more for the words every area shares:

| Plain word | Expert term | Meaning |
|---|---|---|
| **relay** | (an umbrella word) | Passing something on for someone else. Five kinds, each on its own job's page: a Wi-Fi relay, an address relay, the finder, group TV, and the anywhere network's helpers. |
| **shout** | multicast or broadcast packet | A message to everyone on one network at once. It does not leave that network unless something repeats it. |

Two existing rows would change: "other home network" (it says each is in shared mode: also
routed, after P-6) and "tunnel" (it lists Tailscale as a way: after P-8, WireGuard only).

Three rows of parity 1.28 ("Not planned as jobs") would change with the owner's new words:
neighbour discovery becomes the finder (with P-12's rule, which answers its reason); long-term
monitoring becomes the numbers door and, last, the old-tools door (its reason, "another
listener", holds for SNMP only and is why that one is last); group TV stays designed, not
built, for the reason it gives. Row 62 of 1.29 (mesh) and row 61's WDS stay as they are.

## 7. The four lanes together

**Must go first, one at a time** (each sweeps files many lanes touch): N1 (ARCH-1), then the
board in a test (ARCH-4), M0 (ARCH-2). T1 needs only P-8's yes.

**Then side by side, by folder:**

| Lane | Folder it owns | First stories |
|---|---|---|
| networks | `jobs/gatekeeper`, `jobs/wireless_network`, `jobs/home_network` (one builder each) | N2, N3, N4 |
| anywhere network | `jobs/anywhere_network`, `programs/tailscale.rs` | T1, then T2 and T3 |
| relay | `jobs/uplink`, `jobs/finder`, `programs/avahi.rs` | R1, R4 |
| monitor | `packages/router/src/monitor`, `server/src/{numbers,heartbeat}.rs` | M2, M7, then M1, M3 |

**Shared files** (added lines only, as today): `registry.rs` and its count (three new jobs:
`anywhere-network`, `finder`, later `snmp`: 29 becomes 32), `jobs/mod.rs`, `jobs/backup/mod.rs`
`READS`, the three layouts, `GLOSSARY.md`, `server/systemd/wick-helper.service` (new folders:
`/run/wick-anywhere`, `/etc/avahi`, `/etc/snmp`).

**Waits:** N3 before R2 (one file). N6 before R3 (one file). N5 before T6. M3 before T5.
ARCH-3 before M4 and M5. H1 and the web lane before M1. Everything that changes the board
before the owner's first apply-mode run is built against synthetic boards and says so.

**Size.** The four lanes together are about 0.75 to 1.1 MB on today's 7.74 MB: under the
10,000,000-byte note with room to spare, and far from the 12,000,000 limit.

## 8. What only the owner can decide

1. **Which relay was meant.** My reading is the Wi-Fi relay (3.1). The answer sets the order.
2. **Tailscale as a job of its own, and its name** (P-8): "Anywhere network" is a proposal.
3. **May wick ever turn Tailscale off?** P-9 says yes, by the owner's own plan from a session
   that does not come through it, undone by itself without Keep; never a logout. The other
   answer is "never, do it by hand", which is what the handover says today.
4. **A dnsmasq of each network's own** (P-6): O25 is already the owner's.
5. **Each device's history** (P-18): A99 said never.
6. **News leaving the router by itself** (P-17): the first message wick would send alone that
   says something about the router (its probes already leave by themselves, and say nothing).
7. **A recipe with four Keeps, or one plan across jobs with one Keep.** P-7 is the first; the
   second changes "one change at a time" and A55.
8. **Access point mode.** It bridges the uplink into the home network, which the networking
   rules forbid, and it changes what the gatekeeper guards.
9. **The recordings** in 1.5, 2.6, 3.4 and 4.6. Only someone at the board can make them, and
   the Tailscale ones hold other people's addresses until cleaned.

## 9. Sources read (2026-12-01)

Tailscale's own pages: the CLI reference (`tailscale.com/kb/1080/cli`: the flags of `set` and
`up`, `netcheck --format=json`, `status --json` "may change"); subnet routers (`kb/1019/subnets`:
the two forwarding settings, `set --advertise-routes`, approval, overlapping routes, the
warning on `--snat-subnet-routes=false` with an exit node; the page no longer calls a subnet
router a relay node, so that name is from the brief, not from what I read); exit nodes
(`kb/1103/exit-nodes`, the overview only); connection types (`kb/1257/connection-types`: direct,
DERP, peer relay; UDP 41641; hard NAT); key expiry (`kb/1028/key-expiry`: 180 days, connections
stop, `up --force-reauth` may drop the connection, turned off per device); DNS (`kb/1054/dns`);
peer relays (`kb/1591/peer-relays`: `set --relay-server-port`, 1.86 or later, the grant). The
Go documentation of `ipnstate.Status` and `PeerStatus` (`pkg.go.dev/tailscale.com/ipn/ipnstate`)
for the field names in 2.3. dnsmasq's manual (`thekelleys.org.uk/dnsmasq/docs/dnsmasq-man.html`:
`--dhcp-relay`, both families, server and relay on disjoint interfaces). `avahi-daemon.conf(5)`
(Debian's manual pages: `allow-interfaces`, `enable-reflector`, `reflect-ipv` "usually not
recommended", `reflect-filters`). Prometheus's exposition formats page (the text format's
content type, `HELP` and `TYPE` lines, escaping, one group per metric). No text was copied from
any of them; nothing GPL was read for its code.

Not read today, so marked where used or to be confirmed before a builder leans on them:
`tailscale up --help` on 1.90 (`--auth-key=file:`, `--timeout`, and that `up` with no flags
keeps every setting), how Tailscale marks its own packets, what Tailscale does on Linux when a
network it takes from another device overlaps one the router is on (P-10 assumes it takes the
route, as rule 5270's place before the main table allows; to be tried with a synthetic route
before the check is trusted either way), Prometheus's naming guide (base units in names),
net-snmp's `snmpd.conf(5)`, hostapd's and NetworkManager's 4-address options.

## 10. Gates, and what was not done

- **Gates:** `scripts/check.sh` was not run. No file a gate or a test reads was changed (a
  search of `core`, `packages`, `server` and the script finds no reader of `docs/judging` or
  `docs/board`), and the base passed its gate at `2ee50c7`.
- **Board binary:** 7,738,472 bytes before and after (no code changed).
- **Needs from others:** the lead, a yes or no on P-1 to P-20 and the first ARCH tickets before
  the lanes in section 7 start; the web lane's merge and black-box H1 before M1; the planner,
  to turn the stories into tickets with their checks; the owner, section 8 and the recordings.
- **Not done:** no interface is designed in detail for Part B (the lead picks first); no story
  has an acceptance check (the planner's tickets carry those); nothing was tried on the
  simulated machine; the planner's list was not read, so some stories here may be on it under
  another name.
