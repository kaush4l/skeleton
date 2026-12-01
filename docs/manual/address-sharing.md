# Address sharing

Imagine a block of flats with one street address. The postman only knows
the block's address, not the flats inside. When someone in flat 7 posts a
letter, the caretaker at the front desk crosses out "flat 7", writes the
block's address as the sender, and writes in a notebook: "letter to the
bakery came from flat 7". When the bakery answers to the block's address,
the caretaker looks in the notebook and carries the answer up to flat 7.

The router is that caretaker. The internet gives your home one address; the
router lets every phone, laptop and console use it. That is address sharing.
Without it, home devices could not use the internet at all.

The notebook cannot be kept forever. If a conversation goes quiet for long
enough, the router forgets it, and a late answer has nowhere to go. This page
shows how long the router remembers, and whether that is as long as the
standards ask.

## How it really works

- **Source NAT with ports (NAPT, RFC 3022).** In the `postrouting` hook, a
  packet from a home device leaving through the uplink gets its source
  address (and, when needed, port) rewritten to the uplink's. Connection
  tracking remembers the mapping and rewrites the answers back.
- **masquerade** uses the outgoing interface's address at that moment, so a
  new address from the provider needs no change (and mappings are dropped
  when the interface goes down). `snat to` would fix one address.
- **How long mappings live.** RFC 5382 §5 REQ-5 (TCP) asks that an
  established TCP conversation be remembered for at least 2 hours 4 minutes
  (7440 s); RFC 4787 §4.3 REQ-5 (UDP) at least 2 minutes, 5 recommended. Linux keeps these in
  `/proc/sys/net/netfilter/` (`nf_conntrack_tcp_timeout_established`, 5 days
  by default; `nf_conntrack_udp_timeout_stream`, 2 minutes;
  `nf_conntrack_udp_timeout`, 30 s for UDP that never got an answer). This
  page reads them and never sets them.
- **MSS clamping.** A TCP connection agrees on its largest segment at the
  start (the SYN). When the uplink carries smaller packets than the home
  network (DSL, tunnels), clamping the segment size to the route's MTU keeps
  pages from stalling (`docs/standard.md` B-07).
- **IPv6** is never shared: each device has its own global address.
- **Helpers.** No connection-tracking helpers are loaded: IPsec (ESP, IKE)
  and WireGuard pass as they are (RFC 6092 §3.2.4, REC-21 to REC-24). A PPTP helper
  is not planned: PPTP's encryption is broken.

## The ways

Two ways do this job. The board runs the first.

### NetworkManager shared mode

Trade-off: nothing to write: NetworkManager shares each network it runs in
shared mode, by itself; nothing here can change it, and it never fixes the
packet size.

On the board, the home profile `wick-lan` (bridge `br-wick`, 10.77.0.1/24)
is in shared mode. NetworkManager 1.46 keeps its own table for it,
`table ip nm-shared-br-wick`, with
`ip saddr 10.77.0.0/24 ip daddr != 10.77.0.0/24 masquerade` in a
`nat_postrouting` chain, and a forward chain that refuses traffic into or
out of the bridge that is not the bridge's own. This way finds those tables,
shows them, and adopts them as the settings. It writes nothing: any change
is refused with "NetworkManager does this".

- Needs: `nmcli` (`apt install network-manager`) and `nft`
  (`apt install nftables`, to read the rules).
- Reads: `nft -j list ruleset` (needs root), `ip -j addr`, the routes, and
  the three conversation timers.

### nftables: wick's own table

Trade-off: you choose which networks share and can fix the packet size, in
one table that loads in one step; it follows the uplink the roads use now,
and the home network must not also be in NetworkManager's shared mode (both
would share it).

- Needs: `nft` (`apt install nftables`).
- Reads: what the first way reads, its own file and `/etc/nftables.conf`.
- Writes: `/etc/wick/nftables/wick_nat.check` and
  `/etc/wick/nftables/wick_nat.nft`.

The two ways hand the job to each other (A67). Choose "nftables: wick's
own table" under **Way** (Advanced details), with the networks and the
packet-size fix, and one plan loads wick's table while NetworkManager keeps
sharing as it does: the plan's first step says so and runs nothing. For a
while both share the same network; that does no harm (the first rule that
matches a new conversation decides). This is the second of the steps that
take the home network out of NetworkManager's shared mode, which doors, the
DMZ, one-to-one addresses and the packet-size fix need: the Home network
page leads through them in order. Handing back unloads wick's table; it is
refused while NetworkManager shares nothing, so the home never loses the
internet that way.

## What this page shows

- **Sharing now.** Every rule on the router that shares an address: who made
  it (NetworkManager, Docker, Tailscale, wick), for which source, in which
  table. On the board: NetworkManager for 10.77.0.0/24; Docker for its
  container networks; Tailscale for traffic it marks.
- Where the road to the internet leaves, and what these settings ask for.
- **How long a shared conversation is remembered**, each timer against the
  RFC that sets its minimum.
- **Rewriting rules and one-to-one addresses**, each in words, with a
  warning that a one-to-one device has every door open.
- **Not here.** VPN passthrough helpers, IPv6.

When the firewall rules cannot be read (they need root), "Sharing now"
says **not known**, never "nobody shares": a page draws no conclusion from
something it could not read (round-2 board run, BD-05). The same holds for
the road to the internet when the routes cannot be read.

## What this job measures

Each number below is read by the same look as the page and drawn in its **Numbers now**
card, on the concepts page and in MCP's `look`. One that could not be read says "not known"
and why, never a zero. The table is made from the code by the concept test
(`every_chapter_names_each_number_its_job_reports`); its unit is the one read on the
recorded board.

<!-- numbers: made by numbers_part() in packages/router/tests/every_concept_is_explained.rs; a test checks this part -->
| Key | Plain name | Expert term | Unit |
|---|---|---|---|
| `sharing_tables` | Tables sharing an address | masquerade (NAT) tables running | count |
| `uplinks_now` | Uplinks | interfaces with a road to the internet | count |
| `home_networks_now` | Home networks | IPv4 networks other than the uplink | count |
| `tcp_remembered_for` | A quiet conversation is remembered for | conntrack TCP established timeout | not known on the recorded board: the conntrack timeout could not be read (conntrack may not be loaded) |
<!-- end of the numbers -->

Beside them, the page shows these facts: how long a shared conversation is remembered, each timer beside the minimum its RFC sets.

## Settings

### Share the uplink's address

On: home devices reach the internet through the router's one outside
address. Off cuts the whole home off the internet. Default: off. Expert:
masquerade on the uplink.

First start: on (adopted from what runs).

### Shared networks

The home networks whose devices share the address, by connection name,
separated by spaces: `br-wick`. The uplink itself cannot be one of them.
Expert: the source interfaces of the masquerade rule.

What is shared from them is their own addresses only: each connection's
own IPv4 network (`10.77.0.0/24`), and each network behind a device on it
that a road you added on the Road map names (`192.168.50.0/24 via
10.77.0.20`: `proto static`, the main table). A packet from any other
source is not shared (networking NET-24). A connection with no IPv4
network has nobody to share for, and the check says so. NetworkManager's
shared mode shares only the home's own network and turns a network behind
a home device away; to share one, choose the wick-table way.

### Fix the packet size

On: the router tells each new TCP connection through the uplink the largest
segment the route carries. Expert: TCP MSS clamping,
`tcp option maxseg size set rt mtu`. Only the wick-table way can do it.
Default: off.

### Way

Which way shares the address: NetworkManager's shared mode, or wick's own
table. Choosing the other makes one handover plan (see "The ways"). Always
high impact. Default: the way found running when wickd first started; on a
machine where none runs yet, the first that can run here, `nm-shared`
(NetworkManager shared mode). Expert note: a handover plan between two ways
of one job (architecture A67).

### Rewriting rules

For owners whose provider gave more than one outside address. One rule per
line: a name, a home network, the outside address its traffic leaves with,
and `via <uplink>` to use it on one uplink only:
`office 10.77.0.0/24 203.0.113.7`. Expert: static source NAT,
`ip saddr <network> oifname <uplink> snat ip to <address>`, before the
masquerade (the first NAT rule that matches a new conversation decides).
The address must reach the router: either the uplink holds it, or the
provider routes it to the router (the page says when the uplink does not
hold it). Only the wick-table way can do it. At most 32.

### One-to-one addresses

A whole outside address for one home device, both ways: a name, the
device's address, the outside address: `nas 10.77.0.40 203.0.113.8`.
Expert: bidirectional 1:1 NAT (RFC 2663, section 4.1.1, static address
assignment): `dnat ip to <device>` for the outside address coming in,
`snat ip to <outside>` for the device going out. **Every door of that
device answers the internet on that address**: the gatekeeper lets through
what is rewritten to a home device (`ct status dnat`), as DD-WRT's IP
Forwarding does. The device must be in a home network and must have a
**fixed address** in the address pool (read from the pool's files: an
address it only borrows could go to another device, which would then answer
the internet). The outside address must not be a home one, must not be the
router's own address on the uplink (every knock on the router, its admin
doors and Tailscale's and WireGuard's ports included, would go to the
device), and must not carry doors door forwarding already forwards on every
outside address (two tables would disagree where a knock goes): those are
refused. It must reach the router: wick never puts it on the uplink and does
not answer for it on the uplink's network (no proxy ARP), so it works when
your provider routes it to the router (a routed block); the page and the
plan say so when the uplink does not hold it. At most 32.

## Exactly what Apply does on the board

With the NetworkManager way (the board): nothing. A change is refused.

With the wick-table way:

1. Write `/etc/wick/nftables/wick_nat.check` and run
   `nft -c -f /etc/wick/nftables/wick_nat.check` (low impact: checks,
   loads nothing).
2. Write `/etc/wick/nftables/wick_nat.nft` and run
   `nft -f /etc/wick/nftables/wick_nat.nft` (high impact), for example:

```
chain srcnat {
	type nat hook postrouting priority srcnat; policy accept;
	meta nfproto ipv4 iifname "br-wick" oifname "wlx020000000a90" ip saddr 10.77.0.0/24 masquerade comment "home devices share the uplink's address"
}
```

With rewriting rules, they come first in `srcnat`, then each one-to-one
device's way out, then the masquerade; one-to-one adds a `dstnat` chain
(`type nat hook prerouting priority dstnat`) with
`iifname <uplink> ip daddr <outside> dnat ip to <device>`.

Undo loads the old file again, or removes the table if there was none.
Sharing off: `nft destroy table inet wick_nat` and the file is removed;
undo loads it back. New conversations use the new rules at once; ones going
on keep their old address until they end.

## Safety notes

- Turning sharing off, or naming the wrong network, cuts the home off the
  internet: every step is high impact and waits for Keep.
- wick never changes NetworkManager's, Docker's or Tailscale's rules; it
  shows them.
- The conversation timers are Linux's; wick reads them so you can see
  whether calls and games will survive a quiet minute.

## Sources

- RFC 3022, traditional NAT: section 2.2 (NAPT: many home addresses and
  ports behind one outside address): https://www.rfc-editor.org/rfc/rfc3022.html
- RFC 2663, NAT terminology: §4.1.1 (static address assignment, one-to-one):
  https://www.rfc-editor.org/rfc/rfc2663.html
- nft(8), nftables 1.0.9: "NAT statements" (`snat`, `dnat`, `ip to` in the
  `inet` family).
- RFC 4787, NAT behaviour for UDP: §4.3 (mapping refresh, REQ-5):
  https://www.rfc-editor.org/rfc/rfc4787.html
- RFC 5382, NAT behaviour for TCP: §5 (session refresh, REQ-5):
  https://www.rfc-editor.org/rfc/rfc5382.html
- RFC 6092, simple security for IPv6 home routers: §3.2.4 (IPsec and IKE,
  REC-21 to REC-24): https://www.rfc-editor.org/rfc/rfc6092.html
- Linux conntrack sysctls: `nf_conntrack_tcp_timeout_established`
  (default 432000 s, 5 days), `nf_conntrack_udp_timeout_stream` (120 s),
  `nf_conntrack_udp_timeout` (30 s):
  https://docs.kernel.org/networking/nf_conntrack-sysctl.html
- NetworkManager's shared-mode rules: `src/core/nm-firewall-utils.c`
  (NetworkManager 1.46).
