# Home network

Think of your home network as a street. Every phone, laptop, printer and TV
at home lives on that street, and each has a house number (its address). The
router lives there too, usually at number 1. When a device wants to send
something to the internet, it hands it to the router at number 1.

The street has a size. A "/24" street has room for 254 houses: the router and
253 more. The numbers on the street all start the same way, like
10.77.0.something, and that shared beginning is the street's name.

Inside the router, the street is built from several pieces joined together:
the cable ports and the home Wi-Fi. Joining them makes one street, so a laptop
on Wi-Fi and a printer on a cable can talk as if they were plugged into the
same box. That joining piece is called a bridge.

If you change the router's number, or the street's name, the whole street
moves. Every device has to ask for a new number, and for a moment nobody can
reach anybody.

A home can have more than one street. Visitors can live on a guest street,
so they never share the family's; cameras or smart plugs can have a street
of their own. Each street has its own name, its own bridge, its own numbers
and its own address pool, and the gatekeeper decides who may cross from one
street to another.

A street can also reach a switch down a cable as a **VLAN**. The router and
the switch stick a small label with a number on every message of that
street (VLAN 20, say), so one cable carries several streets and keeps them
apart. A switch that understands labels (a "managed" switch) hands the
messages labelled 20 only to the ports of street 20.

## Best setup

For the fastest home with ads blocked everywhere:

- **Wired out for the main computer or a mesh.** Plug the main computer, or
  a Wi-Fi access point or mesh set to access point (bridge) mode, into a
  cable port of the router and add that port under "Wired out" below. It
  gets a home address and the blocklist over the cable, at full speed.
- **Tailscale DNS for phones away from home.** Turn on "Ad block everywhere
  through Tailscale" on the Blocklist page and set the router's Tailscale
  address as your tailnet's name server: phones and laptops get the
  blocklist on any network, and only their name questions travel to the
  router.
- **The router's own hotspot only for guests.** Its Wi-Fi is the slow
  path (below); keep it for visitors.

**Why two Wi-Fi hops on one router halve the speed.** On the board both Wi-Fi
radios work in the same 5 GHz band: the uplink (the router's own link to the
internet's Wi-Fi) is on channel 40, 40 MHz wide, and the home hotspot is on
channel 149, 80 MHz wide. A phone on the hotspot sends every packet over the
air twice: phone to router on channel 149, then router to the internet's
access point on channel 40. The uplink's 40 MHz channel is the narrower
pipe, every packet waits its turn on both, and both radios share one small
board and its antennas, so throughput falls to about half and every round
trip waits for two airtime slots, so ping rises. A cable from the router to
a computer or an access point takes one of those hops off the air.

## How it really works

- **Bridge.** A Linux bridge is a software switch (a learning bridge, IEEE
  802.1D/802.1Q). It learns which hardware address is behind which port and
  forwards frames there. The router's own address belongs on the bridge
  device (`br-wick`), never on its ports.
- **Address and subnet.** The router's LAN address with a prefix length:
  `10.77.0.1/24` means the network `10.77.0.0/24`, 256 addresses, of which
  the first (the network itself) and the last (broadcast) are not hosts. Home
  networks use private ranges (RFC 1918): `10.0.0.0/8`, `172.16.0.0/12`,
  `192.168.0.0/16`.
- **No overlaps.** Two networks the router is part of must never share an
  address: the router could not tell which way to send a packet. This page
  refuses a home network that overlaps the uplink's network (a hotel that
  uses `192.168.8.0/22`, say), Docker's bridges (`172.17.0.0/16` and more on
  the board), Tailscale and carrier-grade NAT (`100.64.0.0/10`, RFC 6598), or a
  tunnel. That check is shared: every job that claims addresses calls it
  (`packages/router/src/address_plan.rs`).
- **Shared mode.** NetworkManager's "shared" method also starts dnsmasq for
  the bridge (handing out addresses and answering names: the address pool
  and name lookup pages) and shares the uplink's address with the home
  network (NAT).
- **More than one network.** Each other home network is one more Linux
  bridge with its own private subnet, run the same way as the main one: a
  NetworkManager bridge profile in shared mode, so NetworkManager starts a
  dnsmasq for it too (its own address pool and name server) and adds its
  own NAT table (`nm-shared-br-<name>`). Two networks never share an
  address (the overlap check above), and nothing joins them but the router,
  whose gatekeeper decides who may cross.
- **VLANs (IEEE 802.1Q).** A VLAN tag is four bytes inside the Ethernet
  frame: a 12-bit VLAN id (VID) and a priority. VIDs 1 to 4094 name
  networks; 0 marks a frame that carries only a priority and 4095 is
  reserved (IEEE 802.1Q, the table of reserved VID values). A VLAN interface
  (`vlan20` on the cable port `end0`) sends and receives only the frames
  tagged 20 on that port, untagged; made a port of a bridge, it joins those
  frames to that network. Untagged frames on the cable port are not
  touched. The board has no switch chip of its own (DD-WRT's and OpenWrt's
  "switch" pages configure one), so VLANs ride on a cable port to a
  managed switch that tags the same numbers.
- **Spanning tree.** STP switches off one path when cables make a loop
  (switch A to switch B and back). With it on, a port listens and learns for
  about twice the forward delay (2 x 15 s) before it carries anything, long
  enough for devices to give up asking for an address. NetworkManager turns it
  on for a new bridge; with only Wi-Fi and one or two cables, there is no loop
  to protect against.

## The ways

Two ways do this job, over the same NetworkManager profiles. The board runs
the first. Each says it runs the job only from the main profile's IPv4
method (`shared` or `manual`), so exactly one does.

### NetworkManager bridges, shared mode

Trade-off: one setting gives each network its bridge, address pool, local
names and a share of the uplink, with nothing extra to install, and VLAN
ports are NetworkManager profiles too; NetworkManager chooses dnsmasq's
options and its own NAT rules, and every change to a network brings its
whole bridge down and up (its devices drop for a few seconds).

On the board the main home network is the NetworkManager profile
`wick-lan`: bridge `br-wick`, address `10.77.0.1/24`, shared mode. hostapd
puts the Wi-Fi radio `wlp3s0` into the bridge itself. Every other network
this page makes is a bridge profile `wick-net-<name>` with the bridge
`br-<name>` (the guest network: `wick-net-guest` on `br-guest`), in shared
mode, IPv6 off, spanning tree off. Every VLAN port is a VLAN profile
`wick-vlan-<id>` with the interface `vlan<id>` (`<port>.<id>` would not fit
the 15 bytes of an interface name for a USB port such as
`enx020000000e70`), a port of its network's bridge. The prefixes keep the
declaration narrow: this way may delete `wick-net-*` and `wick-vlan-*`
profiles, never `wick-lan` or the uplink's.

- Needs: `nmcli` (`apt install network-manager`).
- Reads: the main profile's fields
  (`nmcli -t -f connection.id,connection.uuid,connection.interface-name,ipv4.method,ipv4.addresses,bridge.stp,ipv6.method,ipv6.addresses connection show wick-lan`),
  the same fields of each `wick-net-*` profile, each `wick-vlan-*`
  profile's VLAN fields
  (`nmcli -t -f connection.id,connection.interface-name,vlan.parent,vlan.id,connection.master,connection.slave-type connection show wick-vlan-<id>`),
  the profile list (`nmcli -t -f NAME,UUID,TYPE,DEVICE,ACTIVE,FILENAME connection show`),
  NetworkManager's device list (which cable ports exist), `ip -j addr` (the
  bridges, their ports and every other network), `ip -j -4 route show table all`
  (which interface is the uplink), `iw dev` (which port is a Wi-Fi access
  point), the address pool's fixed-address files, read only, so a new
  address never strands a fixed one: `/etc/wick/dnsmasq/dhcp-hosts.d/address-pool`,
  the older `/etc/NetworkManager/dnsmasq-shared.d/wick-fixed-addresses.conf`,
  and `/etc/wick-dnsmasq/<bridge>.hosts`, through the one reader the door
  forwarding page uses too (`programs/dnsmasq.rs`); and whether the address
  pool's own dnsmasq runs on a bridge
  (`systemctl show -p ActiveState --value wick-dnsmasq@<bridge>.service`).
- Its own setting: the main profile's name, kept in `home-network.json`
  under `way_settings` (`wick-lan` unless it says otherwise).
- It cannot join a plain (untagged) cable port into a network yet.
- Also reads: each PPPoE login's and provider VLAN's parent port
  (`nmcli -t -f connection.id,connection.type,pppoe.parent,vlan.parent connection show <profile>`),
  so no home VLAN rides on a port an uplink uses, and the running firewall
  rules (`nft -j list ruleset`, needs root), to show whether wick's own
  table shares the home network yet.

### NetworkManager bridges, routed (wick lends and shares)

Trade-off: the main home network is a plain routed bridge, so doors, the
DMZ, one-to-one addresses and tunnels to home devices work, and wick's own
pool and table do what NetworkManager did; it needs both of them running
first, names wait for the pool's next plan, and Name lookup's own settings
do not reach this bridge until Name lookup has a way for it.

Why it exists: in shared mode NetworkManager keeps a table of its own,
`table ip nm-shared-br-wick`, whose forward chain ends
`iifname "br-wick" reject` and `oifname "br-wick" reject`. A drop or a
reject in any table wins, and the table is not wick's to change, so no door
to a home device can open while the home network is shared. This way keeps
the bridge, its address (`10.77.0.1/24` on the board) and its devices'
leases, and tells NetworkManager it is a plain bridge
(`ipv4.method manual`). NetworkManager then stops lending addresses,
answering names, sharing the uplink and turning connections away there;
wick's address pool and wick's sharing table go on with the first and the
third, and the address pool's next plan answers names too.

- Needs: `nmcli` (`apt install network-manager`).
- Reads: what the shared way reads, and `/proc/sys/net/ipv4/ip_forward`.
- Its own setting: the same as the shared way's. Only `wick-lan` leaves
  shared mode this way.
- The other networks (the guest network's `br-guest` and any other) stay
  in shared mode; only the main one leaves.

### Leaving shared mode, in order

Each step is its own page's plan, high impact, with the keep window, and
each is undone by handing back. The page's card "Out of NetworkManager's
shared mode" shows each step's state, read from the machine.

1. **Address pool**: choose "dnsmasq of its own" under Way, with a range.
   It lends the addresses from then on; the leases and fixed addresses are
   carried across.
2. **Address sharing**: choose "nftables: wick's own table" under Way. It
   shares the uplink beside NetworkManager for a while (no harm).
3. **Home network**: choose "NetworkManager bridges, routed" under Way.
   Refused until steps 1 and 2 run (the pool's unit on `br-wick`, and a
   table other than NetworkManager's sharing `10.77.0.0/24`).
4. **Address pool once more**: plan it; its dnsmasq drops `port=0` and
   answers names on the bridge, passing them to the router's own resolver.
   Until then, names on the bridge are not answered: Keep says so ("one more
   step"), and so does Status under "Waiting for you", while the pool's
   configuration still holds `port=0`.

What stops applying on the bridge once it is routed: Name lookup's own
settings (chosen servers, DNSSEC, rebinding protection, wildcard
blocklists; they are written for NetworkManager's dnsmasq) and IPv6
announcements made by NetworkManager's dnsmasq. Going back is the same
steps in reverse: this page first (choose the shared way), then address
sharing, then the address pool.

## What this page shows

- **The home network now**: the bridge and its profile, the router's
  address, the network and how many devices fit, how NetworkManager runs it,
  and whether loop protection is on. "Read from" says where it came from.
- **What is joined into it**: each port of the main bridge, what it is (the
  Wi-Fi access point, a cable port, a VLAN port) and its state.
- **Other home networks**: each one's name, bridge, router address, room,
  how NetworkManager runs it, whether it is up, and its ports.
- **VLAN ports**: each VLAN number, its cable port, the bridge it joins and
  whether it is up ("waiting" until a cable is there); then the router's
  cable ports and their state.
- **Other networks on this router**: every other address block (the uplink,
  Docker's bridges, Tailscale, tunnels), which the home network may not
  overlap.
- Links to the address pool, the devices and IPv6 pages; the settings form;
  what this way may read and change; what was read; this guide.

## What this job measures

Each number below is read by the same look as the page and drawn in its **Numbers now**
card, on the concepts page and in MCP's `look`. One that could not be read says "not known"
and why, never a zero. The table is made from the code by the concept test
(`every_chapter_names_each_number_its_job_reports`); its unit is the one read on the
recorded board.

<!-- numbers: made by numbers_part() in packages/router/tests/every_concept_is_explained.rs; a test checks this part -->
| Key | Plain name | Expert term | Unit |
|---|---|---|---|
| `home_networks` | Home networks | LAN bridges (the main one and wick's others) | count |
| `home_networks_up` | Home networks up | active bridge profiles | count |
| `bridge_ports` | Ports in the home network | bridge ports (main bridge) | count |
| `bridge_ports_up` | Ports up | bridge ports in state UP | count |
| `cables_plugged_in` | Cables plugged in | Ethernet ports with carrier (connected) | count |
| `home_vlans` | Home VLANs | 802.1Q VLAN ports | count |
| `home_room` | Room for devices | usable IPv4 host addresses on the main network | count |
<!-- end of the numbers -->

Beside them, the page shows these facts: how many devices fit on each home network (its room).

## Settings

### Router address and network size

The router's own address at home with the size of the home network, like
`10.77.0.1/24`. It must be a private address (10.x, 172.16-31.x, 192.168.x),
not the network's first or last address, no wider than the parameter below
allows and no narrower than /30, and it may not overlap any other network on
the router. If the address pool gives fixed addresses that would fall outside
the new network, change them there first. Expert note: LAN IPv4 address with
prefix length.

### Protect against cable loops

Spanning tree: when on, the router switches off one path if cables make a
loop. It makes every port wait about 30 s before it carries anything, which
can make devices give up asking for an address. Leave it off unless you plug
switches into each other. Default: off. At the first start wick adopts what
the bridge already has: on the recorded board, on (NetworkManager's own
default for a bridge). Expert note: STP, `bridge.stp`.

### Other networks

One network per line: a short name and the router's address on it with its
size, separated by a space:

```
guest 10.78.0.1/24
cameras 10.79.0.1/24
```

The name is 1 to 12 lower-case letters, digits or `-`, starting with a
letter (the bridge `br-<name>` must fit 15 bytes); `home` is the main
network's word. Each address follows the same rules as the main one
(private, not the first or last address, from the widest size to /30), and
no two networks may overlap each other, the main one, the uplink, Docker,
Tailscale or a tunnel. The network called `guest` is the one the Guest
network page walls in (`br-guest`). A network whose bridge holds a Wi-Fi
name cannot be removed here: take the Wi-Fi name off first. Expert note:
more LAN bridges, one subnet and DHCP server each (NetworkManager shared
mode); at most the parameter "Most other networks".

### VLAN ports

One per line: the VLAN number (1 to 4094), the cable port, and the network
it joins (`home`, or another network's name):

```
20 end0 cameras
30 end0 home
```

The port must be one of the router's cable ports, not one an uplink rides
on: not one a road to the internet leaves by (in any routing table, a spare
uplink waiting with a higher cost included), and not the port under a PPPoE
login or the provider's VLAN (home frames would leave tagged on the
provider's wire; a provider's VLAN belongs on the Uplink page), and not
already a plain port of
a bridge (the bridge would take every frame first). One VLAN number appears
once. The network must be in the list above. Expert note: 802.1Q VLAN
interfaces (`vlan<id>`), each a port of its network's bridge; at most the
parameter "Most VLAN ports".

### Wired out: plug a computer or a Wi-Fi access point in here

One cable port per line, like `end0` (the board's built-in port) or its USB
port (`enx…`, a gigabit RTL8153). Whatever is plugged in there joins the home
network as if it were on the home Wi-Fi: it gets a home address from the
address pool and the blocklist's names, over a cable. A computer gets the
full speed of the cable. A Wi-Fi access point or mesh (set to **access point**
or **bridge** mode, not router mode) gives Wi-Fi in more rooms, and its
devices reach the router over the cable instead of a second Wi-Fi hop on
the board. A plain switch there gives more cable ports.

The port must be a cable port of this router, not the uplink's (no road to
the internet, PPPoE login or provider VLAN on it), listed once, with no VLAN
port of this page on it, and in no other bridge. Nothing drops when it is
added: NetworkManager joins the port when a cable is plugged in. Default:
empty (no cable port is joined). Expert note: a NetworkManager Ethernet
profile `wick-wired-<port>` per port, a plain port of the main bridge
(`connection.master br-wick`, `connection.slave-type bridge`), with
`connection.autoconnect-priority 10` so it wins over NetworkManager's own
"Wired connection N" DHCP-client profiles. DHCP and DNS come from the
bridge's dnsmasq at 10.77.0.1, exactly as for the home Wi-Fi.

### Way

Which way runs the home networks: NetworkManager's shared mode, or a plain
routed bridge with wick's own pool and sharing. Choosing the other makes one
handover plan (see "Leaving shared mode, in order"). Always high impact.
Default: the way found running when wickd first started; on a machine where
none runs yet, the first that can run here, `nm-bridge` (NetworkManager
bridges, shared mode). Expert note: a handover plan between two ways of one
job (architecture A67).

### Widest home network

The largest home network this page accepts, as a prefix length: 16 allows
up to 65,534 devices. Wider networks overlap other networks easily and make
every broadcast reach more devices. Unit: prefix length. Default 16, range 8
to 24. Expert note: parameter `widest_home_prefix`.

### Most other networks

How many networks the Other networks list may hold. Each is a bridge with
its own dnsmasq, which costs memory on a small router. Unit: networks.
Default 8, range 1 to 32. Expert note: parameter `most_other_networks`.

### Most VLAN ports

How many lines the VLAN ports list may hold. Unit: VLAN ports. Default 16,
range 1 to 64. Expert note: parameter `most_vlans`.

## Exactly what Apply does on the board

Only the parts that change, each its own step, every one **high impact**,
removals first:

1. A VLAN port taken away (or moved): `nmcli connection delete wick-vlan-<id>`.
   Undo makes it again as it was read
   (`nmcli connection add type vlan con-name wick-vlan-<id> ifname vlan<id> vlan.parent <port> vlan.id <id> connection.master <bridge> connection.slave-type bridge`).
2. A network taken away: `nmcli connection delete wick-net-<name>`. Undo
   makes it again from its fields as read, and brings it up.
3. The main network, when its address or loop protection changes:
   1. `nmcli connection modify wick-lan ipv4.addresses <address> bridge.stp <yes|no>`
   2. `nmcli connection up wick-lan`
   3. `systemctl restart hostapd@wlp3s0.service`, for every access point in
      the bridge: bringing the profile up can rebuild the bridge without the
      radio, and hostapd puts it back.
   4. `systemctl restart wick-dnsmasq@br-wick.service`, only when the
      address pool's own dnsmasq runs there: it was bound to the old bridge.

   Undo sets both fields back exactly as they were read, then brings the
   profile up and restarts the same things again.
4. Another network moved: `nmcli connection modify wick-net-<name> ipv4.addresses <address>`,
   `nmcli connection up wick-net-<name>`, and the same restarts for its
   bridge. Undo puts the address back as read.
5. A new network:
   `nmcli connection add type bridge con-name wick-net-<name> ifname br-<name> ipv4.method shared ipv4.addresses <address> ipv6.method disabled bridge.stp no`,
   then `nmcli connection up wick-net-<name>`. Undo:
   `nmcli connection delete wick-net-<name>`.
6. A new VLAN port:
   `nmcli connection add type vlan con-name wick-vlan-<id> ifname vlan<id> vlan.parent <port> vlan.id <id> connection.master <bridge> connection.slave-type bridge`.
   NetworkManager brings it up by itself (autoconnect) once a cable is
   there, so the plan does not wait for one; the page shows "waiting" until
   then. Undo: `nmcli connection delete wick-vlan-<id>`.

Adding a guest network on the board is step 5 alone: `br-wick`, its address
and its leases are not touched.

What you notice: a change to the main network drops every device for a few
seconds, Wi-Fi devices too; a change to another network drops only its
devices; a new network or VLAN port is not noticed. When the main address
moves, devices keep their old addresses until they ask again
(reconnect them), and this page stops answering at the old address. wickd
listens only on the addresses `wickd.json` lists: add the new address there
first, or come back through Tailscale, or the change is undone when the keep
window ends. When only the size changes (`10.77.0.1/24` to `10.77.0.1/23`),
the router stays where it is and this page keeps answering: the plan says the
network grows, or, when it shrinks, that a device outside the smaller network
must reconnect.

### Wired out, on the board

Joining `end0` is one step:

```
nmcli connection add type ethernet con-name wick-wired-end0 ifname end0 connection.master br-wick connection.slave-type bridge connection.autoconnect-priority 10
```

Undo is `nmcli connection delete wick-wired-end0`; taking a port out again
is that delete, with the add as its undo. High impact (the plan says so),
but nobody on the home network drops: nothing is restarted.

## Safety notes

- Changing the address is the change most likely to lock you out. Plan it
  from a path that survives it (Tailscale, or the router itself), and read
  the notice on the plan.
- The overlap check refuses the uplink's own network: a home network inside
  the hotel's or the provider's network would make the internet unreachable.
- Never put the uplink into the home bridge: the address pool would then
  answer strangers on the provider's network.
- Loop protection on costs about 30 s at every link-up; off, a cable loop
  floods the network until someone pulls a cable.
- A new network is shared to the internet by NetworkManager, but while the
  gatekeeper is on it turns away the new network's devices (even from an
  address) until the network is named in one of its zones: a new street is
  closed until you say who may use it. Each network's row on this page has
  two buttons that suggest the gatekeeper's line: **isolated** (cameras and
  smart plugs: the internet only, never the other networks) or **like
  home**. The gatekeeper's own first start puts networks it finds in an
  isolated zone each.
- Rebuilding a network's bridge (moving it to new addresses) restarts what
  was bound to the old bridge: hostapd for each access point in it (a guest
  Wi-Fi name restarts its radio's hostapd, which carries it, so the home
  Wi-Fi drops for a moment too), and the address pool's own dnsmasq on
  `br-wick` when the pool was handed to it. Every other page that brings
  the home profile up does the same.
- A VLAN is a separation only as good as the switch: a switch port that
  sends every VLAN to every device, or a device that tags frames itself,
  reaches the network of any number it uses. Give untrusted devices
  untagged ports on the switch.
- **Bonding** (joining two cables into one link, IEEE 802.1AX, LACP) is not
  planned. The board has one built-in cable port (`end0`) and one USB cable
  port (`enx020000000e70`); a bond takes both, leaving none for the uplink
  or a second network; it needs a switch that speaks LACP; and one
  conversation never goes faster than one cable, because the bond hashes
  each flow onto one link (IEEE 802.1AX, clause 6). OpenWrt's
  default web menu has no bonding page either. On a router with more ports it would be
  another way of this page (`nmcli connection add type bond`).

## Sources

- RFC 1918, private address space: section 3 (the three private ranges):
  https://www.rfc-editor.org/rfc/rfc1918.html
- RFC 6598, shared address space: section 4 (it is for carrier-grade NAT)
  and section 7 (the range `100.64.0.0/10`):
  https://www.rfc-editor.org/rfc/rfc6598.html
- RFC 4632, CIDR: section 3.1 (an address with its prefix length):
  https://www.rfc-editor.org/rfc/rfc4632.html
- Linux kernel, Ethernet bridging: "Introduction" and the FAQ "What does a
  bridge do?" (frames forwarded by hardware address), "STP" with "Bridge
  Ports and STP States" (listening, learning, forwarding), and the bridge
  netlink attribute `IFLA_BR_FORWARD_DELAY` (15 s in each of listening and
  learning by default): https://docs.kernel.org/networking/bridge.html
- IEEE 802.1Q-2018, Bridges and Bridged Networks: clause 9.6, the VLAN tag
  control information (the 12-bit VID), and its table of reserved VID
  values (0 and FFF).
- IEEE 802.1AX-2020, Link Aggregation: clause 6, the Frame Distributor,
  which keeps each conversation on one link.
- NetworkManager 1.46: `man nmcli` (`connection add`, `connection delete`),
  `man nm-settings-nmcli` (`bridge.stp`, `ipv4.method shared`, `vlan.parent`,
  `vlan.id`, `connection.master`, `connection.slave-type`):
  https://networkmanager.dev/docs/api/latest/nm-settings-nmcli.html
- The research notes behind this chapter: `docs/research/networking-sources.md`, sections 1 and 3.
