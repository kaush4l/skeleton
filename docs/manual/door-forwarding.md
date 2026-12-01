# Door forwarding

The router is like a building with one front door facing the street. Every
flat inside has its own door, but strangers only ever see the front door.

Sometimes a friend outside needs to reach one flat: your game console, so a
friend can join your game, or a camera you want to see from far away. So the
router puts up a sign at the front door: "visitors for door 8080, please go
to the console". That sign is a **door** on this page. Visitors who knock on
door 8080 are walked to the console; everyone else is still turned away.

A sign must point at a flat that never moves. Devices at home usually get a
different number now and then, so a door only points at a device with a
**fixed address** (set on the Address pool page).

You can also say "send every visitor nobody else wants to this one device".
That device is the **DMZ device**. It then stands on the street with no
gatekeeper at all, so do it only if you must.

On the board today, no door can work, and the page says why: the router's
own front door faces a hotel's building, not the street. The hotel's router
stands in front of ours (two routers in a row: double NAT), so strangers on
the internet knock on the hotel's door and never reach ours. The way in from
far away is the tunnel.

## How it really works

- **DNAT.** A door is destination NAT (traditional NAT, RFC 3022): in the
  `prerouting` hook, a packet arriving on the uplink for TCP or UDP port
  8080 gets its destination rewritten to `10.77.0.50:80`. Connection
  tracking rewrites every later packet of that flow, both ways. The
  rewritten packet goes through the `forward` hook, where the gatekeeper
  accepts `ct status dnat` (architecture A22).
- **Ranges** keep their numbers: `3074-3076` outside goes to `3074-3076`
  inside. A single door may go to another number inside (`8080` to `80`).
- **DMZ host.** A catch-all DNAT for every knock no door took, TCP and UDP,
  leaving out every door the router itself answers on from outside (found
  with `ss`) and the replies it needs as a DHCP and DHCPv6 client (UDP 68 and
  546). ICMP stays with the router (pings, path MTU errors).
- **Hairpin (NAT loopback).** A home device knocking on the router's outside
  address needs the same DNAT, and also a source NAT, so the answer comes
  back through the router instead of straight from the device (RFC 4787
  §6 REQ-9 for UDP, RFC 5382 §7.2 REQ-8 for TCP).
- **Double NAT.** If the uplink's own address is private (RFC 1918) or
  carrier-grade NAT space (100.64.0.0/10, RFC 6598), another NAT stands in
  front; inbound knocks cannot reach this router.
- **IPv6 doors (pinholes).** IPv6 has no address sharing: every home
  device has its own internet address. So an IPv6 door rewrites nothing;
  it is an exception to the rule that home devices start every
  conversation (RFC 6092 section 2, "manually configured exceptions"). The
  gatekeeper's `forward` chain drops new connections from the uplink, and
  an `accept` in another table cannot overrule a drop there (nftables runs
  every table's chains; a drop in any of them wins). So this job does not
  accept: in its own table, in a `forward` chain at priority `filter - 10`
  (before the gatekeeper's, at `filter`, 0; lower runs first), it puts one
  bit on the connection's mark, `ct mark set ct mark or 0x08000000`, for a
  new connection from the uplink to that device's address and door. The
  gatekeeper's forward chain accepts connections whose mark holds that bit
  (`ct mark & 0x08000000 == 0x08000000 accept`). The bit is wick's own
  (`firewall::PINHOLE_MARK`), clear of Tailscale's marks and of the road
  marks, and `or` keeps every other bit. Later packets of the connection
  pass as established. The page reads from the running rules whether the
  gatekeeper has that rule; until it has, an IPv6 door opens nothing.

## The ways

One way does this job.

### nftables: wick's own table

Trade-off: exact and visible: every door is one rule with its name, in one
table that loads in one step; every IPv4 door must point at a fixed
address, and IPv6 doors open only once the gatekeeper honours their mark.

- Needs: `nft` (`apt install nftables`).
- Reads: `nft -j list ruleset` (its own table, and any other table that
  would turn the knocks away; needs root), `ip -j addr` and the routes (the
  uplink, its address, the home networks), `ss -H -t -u -a -n -p` (the
  router's own doors), and the fixed addresses the address pool left on the
  machine, through the one reader every job uses (`programs/dnsmasq.rs`):
  `/etc/wick/dnsmasq/dhcp-hosts.d/address-pool` (the NetworkManager way),
  `/etc/NetworkManager/dnsmasq-shared.d/wick-fixed-addresses.conf` (where
  an older wick kept them) and `/etc/wick-dnsmasq/<home>.hosts` (the
  dnsmasq way). It never reads the address pool's settings (architecture
  A23).
- Writes: `/etc/wick/nftables/wick_doors.check` and
  `/etc/wick/nftables/wick_doors.nft`.
- Cannot: let apps open doors themselves (below), or follow a device whose
  IPv6 address changes (a door names one address).

### Apps opening doors themselves: not planned

UPnP IGD, NAT-PMP and PCP let any program on the home network ask the
router to open a door to itself, with no password and nobody asked. Malware
uses that too, and UPnP has a long record of flaws reachable from the
internet (CERT's UPnP advisory; CallStranger, CVE-2020-12695). The standard
this project is judged by asks for these to be off by default and tightly
fenced (`docs/standard.md` A-07). wick does not offer them; open the doors
you need here, where you can see them. Port triggering is not planned
either: it opens doors for whichever home device sent the trigger.

## What this page shows

- **Can the internet knock here?** Yes, or "no: double NAT" with the
  uplink's address and a link to the tunnel.
- **Doors.** Each door's name, kind, outside door and where it goes; the
  DMZ device if any; whether hairpin is on.
- **The doors' table.** Loaded or not, changed by hand or not, and its rules
  as they run.
- **IPv6 doors.** Whether the internet can reach a home device over IPv6
  now (an IPv6 road out, and the home networks' internet IPv6 prefixes),
  whether the gatekeeper lets marked connections through ("passes", "not
  yet" or "unknown", read from its running forward chain), and the doors.
- **Not here.** UPnP, NAT-PMP and PCP, and port triggering, with the
  reasons.

## What this job measures

Each number below is read by the same look as the page and drawn in its **Numbers now**
card, on the concepts page and in MCP's `look`. One that could not be read says "not known"
and why, never a zero. The table is made from the code by the concept test
(`every_chapter_names_each_number_its_job_reports`); its unit is the one read on the
recorded board.

<!-- numbers: made by numbers_part() in packages/router/tests/every_concept_is_explained.rs; a test checks this part -->
| Key | Plain name | Expert term | Unit |
|---|---|---|---|
| `doors_table` | Doors table | nftables table inet wick_doors | a state, in words |
| `doors_open` | Doors open | IPv4 port forwards (DNAT) | count |
| `ipv6_doors_open` | IPv6 doors open | IPv6 pinholes | count |
| `every_other_knock` | Every other knock goes to | DMZ host | a state, in words |
| `router_doors` | Doors the router answers on | listening sockets reachable from the WAN | count |
<!-- end of the numbers -->

Beside them, the page shows these facts: each door with its outside door number, and the rules of the doors' table as they run.

## Settings

### Doors

One door per line: a name, `tcp`, `udp` or `both`, the outside door number
or range, and the device's fixed address, with its own door number after a
colon if it differs. A door only for some senders (a friend's house, your
office) ends with their IPv4 address or network:

```
console tcp 8080 10.77.0.50:80
games udp 3074-3076 10.77.0.50
camera tcp 8443 10.77.0.60:443 198.51.100.0/24
```

A knock from anyone else on a door kept for some senders is not passed on:
it reaches the router itself, and the gatekeeper turns it away (or, with a
device set below in "Everything else to one device", it goes there, as
every knock no door takes does). The senders must be a network written with
its host part zero (`198.51.100.0/24`, not `198.51.100.7/24`), or one
address; `0.0.0.0/0` is refused: leave the senders out for everyone. With
"Reach doors from home by the outside address" on, a home device uses such
a door only when it is among the senders. Expert: a source-restricted
port forward, `ip saddr 198.51.100.0/24 tcp dport 8443 dnat ip to
10.77.0.60:443`.

Refused: two doors on the same knock (same kind, overlapping numbers); two
doors with one name; a door the router itself answers on from outside (SSH,
the tunnel's UDP 41641, DHCP replies): use another outside number; a device
that is the router, not on one of its networks, a network's first or last
address, or not a fixed address. Doors on 22, 80, 443 and 3389 get a
warning: the whole internet tries passwords there. Expert: DNAT rules.

### Everything else to one device

The fixed address of the DMZ device: every knock no door takes goes there.
It then faces the whole internet. Leave empty unless you must. Expert: DMZ
host, a catch-all DNAT minus the router's own doors.

### Reach doors from home by the outside address

On: a home device may use a door by the router's outside address, as a
friend outside would (hairpin, NAT loopback). Off: use the device's own
address at home, or give it a name (name lookup). Advanced: changing it is
high impact. Default: off.

### IPv6 doors

One door per line: a name, `tcp`, `udp` or `both`, the door number or a
range, and the device's own internet IPv6 address:

```
nas tcp 443 2001:db8:77::50
games udp 3074-3076 2001:db8:77::51
```

Nothing is rewritten: the device answers on its own address and door. The
address must be an internet address (global unicast, `2000::/3`) inside one
of the router's home networks; a unique local (`fd..`), link-local
(`fe80::..`) or group address, the router itself, and an address on no home
network are refused. Two devices may each have the same door open; one
device may not have the same door twice. Point the door at the device's
stable address, not a temporary (privacy) one, which changes every day
(RFC 8981); and when the provider hands out another prefix, the door points
nowhere until you change it. Doors on 22, 80, 443 and 3389 get the same
warning as IPv4 doors. Expert: IPv6 pinholes (RFC 6092 section 2), a
`ct mark` bit honoured by the gatekeeper.

### Most doors

How many doors the list may hold. Every door is one more way in from the
internet. Unit: doors. Default 64, from 1 to 1024.

## Exactly what Apply does on the board

1. Write `/etc/wick/nftables/wick_doors.check` and run
   `nft -c -f /etc/wick/nftables/wick_doors.check` (checks, loads nothing;
   low impact).
2. Write `/etc/wick/nftables/wick_doors.nft` and run
   `nft -f /etc/wick/nftables/wick_doors.nft`: one transaction that replaces
   only `table inet wick_doors` (high impact). For example:

```
chain dstnat {
	type nat hook prerouting priority dstnat; policy accept;
	meta nfproto ipv4 iifname "wlx020000000a90" tcp dport 8080 dnat ip to 10.77.0.50:80 comment "door console"
}
```

With IPv6 doors, the same file also holds:

```
chain pinholes {
	type filter hook forward priority filter - 10; policy accept;
	meta nfproto ipv6 iifname "wlx020000000a90" ip6 daddr 2001:db8:77::50 tcp dport 443 ct state new ct mark set ct mark or 0x08000000 comment "IPv6 door nas: the gatekeeper lets marked connections in"
}
```

Undo puts the old file back and loads it, or removes the table
(`nft destroy table inet wick_doors`) if there was none. With no doors, no
DMZ device and no IPv6 doors, the plan removes the table and its file; undo
loads it back.

What you notice: new knocks follow the new doors at once; conversations
already going on keep their old way until they end.

## Safety notes

- Every door widens what the internet can reach: every plan is high impact
  and waits for Keep.
- Doors only point at fixed addresses, never at the router itself, and never
  take one of the router's own doors.
- NetworkManager's shared mode keeps a table (`table ip nm-shared-br-wick`)
  that turns away every new connection into `br-wick` that did not start
  there. wick never changes another program's table, so while the home
  network is in shared mode, a door into it is refused with that reason.
  The way out is three plans the Home network page leads through (the
  address pool to dnsmasq of its own, address sharing to wick's own table,
  then the home network's routed way); then doors and the DMZ can open.
- Double NAT is said plainly on the page and in the plan (it stops IPv4
  doors only; IPv6 has no address sharing).
- An IPv6 door only marks; it accepts nothing. If the gatekeeper is not
  running, nothing guards IPv6 at all, and the Next-generation addresses
  page refuses public addresses at home until it runs.
- The gatekeeper must be on for the uplink to be guarded at all; door
  forwarding only adds doors, it never removes the guard.

## Sources

- RFC 3022, traditional NAT: section 2.2 (inbound access by mapping one
  home device to each door of the outside address):
  https://www.rfc-editor.org/rfc/rfc3022.html
- RFC 4787 (UDP), section 6 (hairpinning, REQ-9), and RFC 5382 (TCP),
  section 7.2 (hairpinning, REQ-8), NAT behaviour and hairpinning:
  https://www.rfc-editor.org/rfc/rfc4787.html,
  https://www.rfc-editor.org/rfc/rfc5382.html
- RFC 6092, simple security in IPv6 customer edge routers, section 2
  (filter state started from inside; "manually configured exceptions"):
  https://www.rfc-editor.org/rfc/rfc6092.html
- RFC 8981, temporary (privacy) IPv6 addresses, section 3:
  https://www.rfc-editor.org/rfc/rfc8981.html
- nft(8), "CHAINS" (standard priority names; lower priority runs first)
  and "CONNTRACK EXPRESSIONS" (`ct mark`).
- RFC 6598, shared address space (carrier-grade NAT): section 4 (its use
  for carrier-grade NAT) and section 7 (the range `100.64.0.0/10`):
  https://www.rfc-editor.org/rfc/rfc6598.html
- nftables wiki, Performing Network Address Translation: "Destination NAT"
  (`dnat to` in a `prerouting` chain) and "Inet family NAT" (`dnat ip to`
  in an `inet` table):
  https://wiki.nftables.org/wiki-nftables/index.php/Performing_Network_Address_Translation_(NAT)
- CallStranger, CVE-2020-12695: https://nvd.nist.gov/vuln/detail/CVE-2020-12695
