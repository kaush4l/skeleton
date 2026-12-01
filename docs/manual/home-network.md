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
- **Spanning tree.** STP switches off one path when cables make a loop
  (switch A to switch B and back). With it on, a port listens and learns for
  about twice the forward delay (2 x 15 s) before it carries anything, long
  enough for devices to give up asking for an address. NetworkManager turns it
  on for a new bridge; with only Wi-Fi and one or two cables, there is no loop
  to protect against.

## The ways

One way does this job today.

### NetworkManager bridge, shared mode

Trade-off: one setting gives the bridge, the address pool, local names and
sharing the uplink, with nothing extra to install; NetworkManager chooses
dnsmasq's options and its own NAT rules, and every change brings the whole
bridge down and up (every device drops for a few seconds).

On the board the home network is the NetworkManager profile `wick-lan`:
bridge `br-wick`, address `10.77.0.1/24`, shared mode. hostapd puts the Wi-Fi
radio `wlp3s0` into the bridge itself.

- Needs: `nmcli` (`apt install network-manager`).
- Reads: the profile's fields
  (`nmcli -t -f connection.id,connection.uuid,connection.interface-name,ipv4.method,ipv4.addresses,bridge.stp,ipv6.method,ipv6.addresses connection show wick-lan`),
  NetworkManager's device list, `ip -j addr` (the bridge, its ports and every
  other network), `ip -j -4 route show table all` (which interface is the
  uplink), `iw dev` (which port is the Wi-Fi access point), and the
  address pool's fixed-address files, read only, so a new address never
  strands a fixed one: `/etc/wick/dnsmasq/dhcp-hosts.d/address-pool`, the
  older `/etc/NetworkManager/dnsmasq-shared.d/wick-fixed-addresses.conf`,
  and `/etc/wick-dnsmasq/<bridge>.hosts`, through the one reader the door
  forwarding page uses too (`programs/dnsmasq.rs`).
- Its own setting: the profile's name, kept in `home-network.json` under
  `way_settings` (`wick-lan` unless it says otherwise).
- It cannot add or remove ports yet, and it changes only a profile that is
  already in shared mode.

## What this page shows

- **The home network now**: the bridge and its profile, the router's
  address, the network and how many devices fit, how NetworkManager runs it,
  and whether loop protection is on. "Read from" says where it came from.
- **What is joined into it**: each port of the bridge, what it is (the Wi-Fi
  access point, a cable port) and its state.
- **Other networks on this router**: every other address block (the uplink,
  Docker's bridges, Tailscale, tunnels), which the home network may not
  overlap.
- Links to the address pool, the devices and IPv6 pages; the settings form;
  what this way may read and change; what was read; this guide.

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
switches into each other. Expert note: STP, `bridge.stp`.

### Widest home network

The largest home network this page accepts, as a prefix length (8 to 24, 16
unless you change it: up to 65,534 devices). Wider networks overlap other
networks easily and make every broadcast reach more devices. Expert note:
parameter `widest_home_prefix`.

## Exactly what Apply does on the board

One step, **high impact**:

1. `nmcli connection modify wick-lan ipv4.addresses <address> bridge.stp <yes|no>`
2. `nmcli connection up wick-lan`
3. `systemctl restart hostapd@wlp3s0.service`, for every access point in the
   bridge: bringing the profile up can rebuild the bridge without the radio,
   and hostapd puts it back.

Undo sets both fields back exactly as they were read, then brings the profile
up and restarts the access points again.

What you notice: every device drops for a few seconds, Wi-Fi devices too.
When the address moves, devices keep their old addresses until they ask again
(reconnect them), and this page stops answering at the old address. wickd
listens only on the addresses `wickd.json` lists: add the new address there
first, or come back through Tailscale, or the change is undone when the keep
window ends.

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

## Sources

- RFC 1918, private address space: https://www.rfc-editor.org/rfc/rfc1918.html
- RFC 6598, shared address space: https://www.rfc-editor.org/rfc/rfc6598.html
- RFC 4632, CIDR: https://www.rfc-editor.org/rfc/rfc4632.html
- Linux kernel, Ethernet bridging: https://docs.kernel.org/networking/bridge.html
- NetworkManager: `man nmcli`, `man nm-settings-nmcli` (`bridge.stp`, `ipv4.method shared`).
- The research notes behind this chapter: `docs/research/networking-sources.md`, sections 1 and 3.
