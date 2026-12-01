# Guest network

When friends visit, they ask for the Wi-Fi. If you give them the family's
Wi-Fi password, their phones join the family's network: they can see the
printer, the photo frame, the shared folders, and the router's own page.
Most visitors would never look. But a visitor's phone might carry something
nasty, and you would not know.

A guest network is a second network just for visitors: its own Wi-Fi name,
its own house numbers, and a wall around it. Behind the wall, guests may do
two things with the router: get a house number (an address) and ask for the
way to a website (a name lookup). Then they may go out to the internet.
Nothing else: not the family's devices, not the router's page, not the
hotel's network behind the router. And nobody outside can start a
conversation with a guest.

Building a guest network takes four parts. This page owns the wall. The
second network (the guest bridge with its own addresses) and the guest
Wi-Fi name are not built yet: the Home network page runs only the home
bridge, and the Wireless network page one network name. So this page says
"needs a second network" and "needs a second Wi-Fi name", and how to make
the bridge by hand meanwhile. The wall can go up first: the moment the
guest network appears, it is already walled in.

## How it really works

- **Zone.** The guest bridge (`br-guest`) is its own zone (`docs/standard.md`
  A-06). The wall is one nftables table, `table inet wick_guest`, so IPv4 and
  IPv6 are walled alike (A-05).
- **Input** (to the router itself): from the guest bridge, only DHCP (UDP
  67, RFC 2131), DHCPv6 (UDP 547, RFC 9915), DNS (UDP and TCP 53), and the
  ICMP and ICMPv6 messages a network needs (errors, echo, neighbour
  discovery, multicast listener reports; RFC 4890). Everything else is
  refused (a TCP reset or ICMP "administratively prohibited"), the admin
  page and SSH included.
- **Forward** (through the router): replies come back to guests; nothing
  new comes in; a guest using a source address outside the guest range is
  dropped (BCP 38, RFC 2827); destinations that are not the internet are
  dropped: private (RFC 1918), shared and Tailscale (100.64.0.0/10,
  RFC 6598), loopback, link-local, multicast, reserved, and IPv6 unique
  local (RFC 4193) and link-local. Then guests may go out through the
  uplink, and nowhere else.
- **Standing alone.** Every base chain on a hook runs, and a drop in any
  table wins. So the wall keeps guests in whether or not the gatekeeper is
  on. When the gatekeeper is on, it must know the guest bridge as a guest
  connection, or its own drop-by-default turns guests away; this page
  checks that.
- **Guests apart from each other.** Guests on the same Wi-Fi talk through
  the radio, not through the router's forwarding. Keeping them apart is the
  access point's job (`ap_isolate`), on the guest Wi-Fi name.

## The ways

One way does this job.

### nftables: wick's own table

Trade-off: a wall of its own that keeps guests in whether or not the
gatekeeper is on, for IPv4 and IPv6, ready before the guest network exists;
the guest network itself and its Wi-Fi name come from other jobs.

- Needs: `nft` (`apt install nftables`).
- Reads: `nft -j list ruleset` (its own table; the gatekeeper's, to see
  whether it knows the guest bridge; NetworkManager's shared table for the
  guest bridge, which means guests get addresses), its own file,
  `/etc/nftables.conf`, `ip -j addr` (the bridge, its address, its ports,
  the other networks), `iw dev` (an access point in the bridge is the guest
  Wi-Fi), and the routes (where the uplink is). It never reads another
  job's settings (architecture A23).
- Writes: `/etc/wick/nftables/wick_guest.check` and
  `/etc/wick/nftables/wick_guest.nft`.

## What this page shows

- **The guest network**: whether the wall is up, and what guests may and may
  not do.
- **What a guest network takes**: the five parts and whether each is there:
  the wall; the guest bridge and its address (needs home-network); addresses
  and names for guests on it (needs home-network); the guest Wi-Fi name
  with guests kept apart (needs wireless-network); and the gatekeeper
  knowing the bridge (needs gatekeeper, when it is on).
- **Not here**: a sign-in page for guests (not planned now), a speed limit
  for guests (traffic shaping, later).

## Settings

### Guest wall on

On loads `table inet wick_guest`; off removes it. It may go on before the
guest network exists.

### Guest network connection

The name of the guest bridge: `br-guest` unless you name another. It must
not be the uplink. Expert: the guest zone's interface.

### Guest addresses

The router's address on the guest network, with its range: `10.78.0.1/24`
gives guests 10.78.0.2 to 10.78.0.254. It must be a private address
(RFC 1918), the range from /16 to /29, not the range's first or last
address, and it must not overlap any other network of the router (the home
network, the hotel's network, Docker's). When the bridge already exists with
another address, the page asks you to make them the same: the wall drops
guests whose source is outside this range.

## Exactly what Apply does on the board

1. Write `/etc/wick/nftables/wick_guest.check` and run
   `nft -c -f /etc/wick/nftables/wick_guest.check` (low impact).
2. Write `/etc/wick/nftables/wick_guest.nft` and run
   `nft -f /etc/wick/nftables/wick_guest.nft` (high impact): one
   transaction that replaces only `table inet wick_guest`. Its forward
   chain, on the board:

```
chain forward {
	type filter hook forward priority filter; policy accept;
	oifname "br-guest" ct state { established, related } accept comment "replies to what guests started"
	oifname "br-guest" drop comment "nobody may start a conversation with a guest"
	iifname "br-guest" ip saddr != 10.78.0.0/24 drop comment "a guest pretending to be someone else (BCP 38)"
	iifname "br-guest" ip daddr { 0.0.0.0/8, 10.0.0.0/8, 100.64.0.0/10, ... } drop comment "internet only: ..."
	iifname "br-guest" ip6 daddr { fc00::/7, fe80::/10 } drop comment "internet only: ..."
	iifname "br-guest" oifname "wlx020000000a90" accept comment "guests may use the internet"
	iifname "br-guest" drop comment "guests reach nothing else"
}
```

Undo loads the old file again, or removes the table if there was none.
Turning it off removes the table and its file; undo loads it back. Home
devices notice nothing.

## Safety notes

- The wall is high impact: a wrong one could let guests into the home. Every
  plan waits for Keep.
- It fails closed: it can be up before the guest network exists, and with
  no road to the internet, guests reach nothing beyond the router.
- Guests never reach the router's admin page or SSH, over IPv4 or IPv6.
- The uplink is read from the machine (where the default roads leave). When
  the uplink changes, the page shows a plan again until it is applied.

## Sources

- `docs/standard.md` A-06 (guest networks), from BSI TR-03148 section 3.1.2.
- RFC 6890, special-purpose address registries:
  https://www.rfc-editor.org/rfc/rfc6890.html
- RFC 2827 (BCP 38), ingress filtering:
  https://www.rfc-editor.org/rfc/rfc2827.html
- RFC 4890, ICMPv6 filtering: https://www.rfc-editor.org/rfc/rfc4890.html
- OpenWrt guest Wi-Fi guide (a separate zone with DHCP and DNS input only):
  https://openwrt.org/docs/guide-user/network/wifi/guestwifi/start
