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
- **IPv6** has no NAT. A "door" there is a firewall opening (a pinhole) to a
  device's own global address. The page reads from the machine what the
  Next-generation addresses page left there (an IPv6 road to the internet,
  global IPv6 addresses at home) and says whether such a door could matter;
  on the board there is no IPv6 road, so none can. Writing pinholes is not
  built yet; meanwhile the gatekeeper turns every new IPv6 knock away.

## The ways

One way does this job.

### nftables: wick's own table

Trade-off: exact and visible: every door is one rule with its name, in one
table that loads in one step; IPv4 only, and every door must point at a
fixed address.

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
- Cannot: open IPv6 doors (pinholes are not written yet), or let apps open
  doors themselves (below).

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
- **Not here.** UPnP, NAT-PMP and PCP, IPv6 pinholes (with what the machine
  shows about IPv6 now) and port triggering, with the reasons.

## Settings

### Doors

One door per line: a name, `tcp`, `udp` or `both`, the outside door number
or range, and the device's fixed address, with its own door number after a
colon if it differs:

```
console tcp 8080 10.77.0.50:80
games udp 3074-3076 10.77.0.50
```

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
high impact.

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

Undo puts the old file back and loads it, or removes the table
(`nft destroy table inet wick_doors`) if there was none. With no doors and
no DMZ device, the plan removes the table and its file; undo loads it back.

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
- Double NAT is said plainly on the page and in the plan.
- The gatekeeper must be on for the uplink to be guarded at all; door
  forwarding only adds doors, it never removes the guard.

## Sources

- RFC 3022, traditional NAT: https://www.rfc-editor.org/rfc/rfc3022.html
- RFC 4787 (UDP) and RFC 5382 (TCP), NAT behaviour and hairpinning:
  https://www.rfc-editor.org/rfc/rfc4787.html,
  https://www.rfc-editor.org/rfc/rfc5382.html
- RFC 6598, shared address space (carrier-grade NAT):
  https://www.rfc-editor.org/rfc/rfc6598.html
- nftables wiki, Performing Network Address Translation:
  https://wiki.nftables.org/wiki-nftables/index.php/Performing_Network_Address_Translation_(NAT)
- CallStranger, CVE-2020-12695: https://nvd.nist.gov/vuln/detail/CVE-2020-12695
