# Road rules

The road map page shows that the router can keep more than one map of roads.
The main map sends everything to the internet through the uplink. Another map
(say, map 100) might send everything into a tunnel instead.

Road rules decide which map each packet uses. They are read in order, by
their number, smallest first, and the first rule that fits decides:

- "Anything from the TV uses map 100" sends only the TV through the tunnel.
- "Anything marked by the firewall as a video call uses map 200."

A rule can also say what happens when its map has no road for a packet: by
itself, the packet just moves on to the next rule (in the end, the main map,
straight out to the internet). With "else block", the packet is stopped
instead. That is a kill switch: the TV's traffic never slips out the normal
way when the tunnel is down.

Other programs keep rules too. The kernel has three of its own (numbers 0,
32766, 32767; for IPv6 only 0 and 32766), and Tailscale has four on the board (5210, 5230,
5250 and 5270), the same for IPv4 and IPv6. This page
shows them all and never touches them: wick's rules live only in their own
range of numbers, 10000 to 19999.

## How it really works

- **The routing policy database.** Linux keeps a list of rules (`ip rule`),
  read by priority. Each rule has selectors (`from` a source prefix, `to` a
  destination prefix, `iif` the arriving interface, `fwmark value/mask` a mark
  a firewall set) and an action: `lookup <table>`, or stop the packet
  (`unreachable`, `blackhole`, `prohibit`). If the looked-up table has no
  route that fits, the lookup fails and the next rule is tried.
- **Tables.** `local` (255) and `default` (253) belong to the kernel; `main`
  (254) is the normal map; 1 to 252 are free for other maps. The road map page
  adds roads to them.
- **Separate families.** IPv4 and IPv6 have separate rule lists
  (`ip -6 rule`); a rule written for one does nothing for the other.
- **Marks.** A mark is a number the firewall puts on a packet. Several
  programs mark packets (Tailscale uses the bits `0xff0000`), so each uses
  only its own bits, given by the mask. This page refuses a mask that shares
  bits with another program's.
- **Reverse-path check.** With rules by sender, replies may come back on
  another road than the kernel expects; a strict check (`rp_filter` 1) drops
  them. Loose (2) is the usual setting with policy routing; the board's is 2.
  The kernel uses the larger of `conf/all` and the interface's own value
  (ip-sysctl.rst, "rp_filter"), so the page reads both, for each uplink
  and each interface a rule arrives on, and names the strict ones (NW-11).

## The ways

One way does this job today.

### iproute2 (ip rule)

Trade-off: takes effect at once with nothing extra installed, and matches by
sender, destination, arriving interface or firewall mark; the kernel forgets
the rules when the router restarts.

- Needs: `ip` (`apt install iproute2`).
- Reads: `ip -j rule` and `ip -j -6 rule`, `ip -j -4 route show table all`
  and `ip -j -6 route show table all` (which maps have roads), `ip -j addr`
  (interface names), `/proc/sys/net/ipv4/conf/all/rp_filter`, and
  `/proc/sys/net/ipv4/conf/<interface>/rp_filter` for each uplink and each
  `iif` a rule names.
- A rule in wick's range that uses something this page does not write
  (`uidrange`, `ipproto`, `not`, `suppress_prefixlength`...) is refused,
  never changed or removed.
- Matching by port or protocol: the gatekeeper's "Roads by port or
  protocol" put road 1 to 7 on traffic by its kind, in the bits
  `0x07000000` wick keeps for it, and a rule here with `mark road 2` picks
  that road's map (`fwmark 0x02000000/0x07000000`; architecture O17). Rules
  are put back after a restart of the router by `wickd apply-kept --stage
  after-network`, once the network is up, from the settings you kept (apply
  mode only; architecture A29).
- Also reads `nft -j list ruleset` (root), only to name the roads the
  gatekeeper marks now. Without it, the page says that is not known.

A recipe, "only the TV through the VPN, and never around it": the Tunnel
page makes the WireGuard client (`wg0`); the Road map puts a default road
through `wg0` in map 100; the Gatekeeper's roads say `tv 10.77.0.50 any -
road 1 only wg0`; here, `10010 mark road 1 use 100 else block`. Two kill
switches then hold: the road rule stops the TV's traffic when map 100 has no
road, and the gatekeeper drops it if it would leave by any other
connection.

## What this page shows

- **Road rules now, in the order they are read**: every rule of both
  families with its number, what it matches, what it does (and "it has no
  roads: falls through" when its map is empty), and whose it is: wick's, the
  kernel's, Tailscale's or another program's.
- **Roads by mark**: what `mark road N` means, and the roads the gatekeeper
  marks now (by its rules' reasons), or "not known" when its rules cannot be
  read.
- **Worth knowing**: a strict reverse-path check when you have rules by
  sender, and what "else block" is for. A link to the road maps.

With a rule list that could not be read, the page says **not known** and
nothing is planned: a plan from an unread list could add a rule twice
(round-2 board run, BD-05). An empty map is said only when the routes were
read.
- The settings form, what this way may read and change, what was read, and
  this guide.

## What this job measures

Each number below is read by the same look as the page and drawn in its **Numbers now**
card, on the concepts page and in MCP's `look`. One that could not be read says "not known"
and why, never a zero. The table is made from the code by the concept test
(`every_chapter_names_each_number_its_job_reports`); its unit is the one read on the
recorded board.

<!-- numbers: made by numbers_part() in packages/router/tests/every_concept_is_explained.rs; a test checks this part -->
| Key | Plain name | Expert term | Unit |
|---|---|---|---|
| `rules_on_machine` | Rules on the machine | policy routing rules (ip rule, both families) | count |
| `rules_owned` | Your rules | road rules in this job's settings | count |
| `road_maps_with_roads` | Road maps with roads | routing tables holding routes | count |
| `roads_marked` | Roads the gatekeeper marks | fwmark rules in table inet wick_gatekeeper | count |
| `source_check` | Where-from check | reverse path filter (rp_filter, all) | a state, in words |
<!-- end of the numbers -->

Beside them, the page shows these facts: each rule's number (its priority), and the road map (table) it uses.

## Settings

### Your road rules

One rule per line: its number, what it matches, which map to use, and if you
like "else block":

```
10010 from 10.77.0.50/32 use 100 else block
10020 in br-wick to 10.20.0.0/16 use 100
10030 mark road 2 use 202 else block
10040 from fd4a:7f13:c290::/64 use 100
10050 mark 0x100/0xff00 use 200
```

The words: `from <range>` (who sends), `to <range>` (where to), `in
<interface>` (arriving on), `mark road <1-7>` (a road the gatekeeper marks)
or `mark <value/mask>` (marked by another firewall rule; it may not use
wick's bits `0xff000000`, which hold its road, door and arrival marks,
nor Tailscale's `0x00ff0000`),
`use <map>` (main, or 1 to 252), `else block`, and `ipv6` for an IPv6 rule
that names no address. The expert words `iif`, `fwmark`, `lookup` and
`table` work too. Ranges are whole networks (`10.77.0.50/32`, not
`10.77.0.50/24`). A rule must match something; one that matches everything
would move all traffic. "else block" takes the next number too. Expert note:
`ip rule add priority <n> ... lookup <table>`, plus `unreachable` at n+1.

A kill switch by a device's IPv4 address holds IPv4 only. While a home
network holds a public IPv6 address (2000::/3), the device has one too, and
its IPv6 traffic would match no IPv4 rule and leave the normal way. So an
IPv4 rule `from` an address with "else block" is refused then, until an
IPv6 rule with "else block" to the same map holds the device's IPv6
addresses too (`10012 from 2001:db8:1::50/128 use 100 else block`), or
public IPv6 is off for the home. Marking by hardware address, both families
at once, is the gatekeeper's to add (its road marks match by IPv4 address
today).

### First rule number wick may use

The start of wick's own range of rule numbers. wick never adds, changes or
removes a rule outside its range. Unit: rule number (rule priority). Default
10000, range 1 to 32765. Expert note: parameter `first_rule_number`.

### Last rule number wick may use

The end of wick's range: at most 32765, so the kernel's 32766 (`main`) and
32767 (`default`) stay its own. Unit: rule number (rule priority). Default
19999, range 1 to 32765. Expert note: parameter `last_rule_number`.

### Most road rules

How many rules the list may hold. Unit: rules. Default 64, range 1 to
1024. Expert note: parameter `most_rules`.

## Exactly what Apply does on the board

One step per kernel rule that changes, each **high impact** (it moves
traffic):

- adding: `ip rule add priority 10010 from 10.77.0.50/32 lookup 100`, and for
  else block `ip rule add priority 10011 from 10.77.0.50/32 unreachable`
  (`ip -6 rule add ...` for IPv6); undo deletes exactly that rule;
- removing: `ip rule del priority <n> <its selectors as read> <its action>`;
  undo adds it back exactly so.

Removals run first, then additions in number order, so a rule's "else block"
comes after its lookup. What you notice: matching traffic takes the new road
at once; connections already open may stop and start again.

## Safety notes

- Rules outside wick's range (the kernel's, Tailscale's) are never changed or
  removed.
- A rule into a map with no roads falls through to the next rule; use "else
  block" for traffic that must never leave another way (a kill switch).
- A rule that matches everything is refused: it would move all traffic, the
  owner's too.
- Rules by sender with a strict reverse-path check can drop replies; the page
  says so.
- A Tailscale exit node's rule (5270, table 52) comes before every wick
  rule, so no road rule can send traffic around it.

## Sources

- ip-rule(8): https://man7.org/linux/man-pages/man8/ip-rule.8.html
  (`fwmark MARK[/MASK]`)
- nftables wiki, "Setting packet metainformation" (`meta mark set`):
  https://wiki.nftables.org/
- Kernel IP sysctls (`rp_filter`): https://docs.kernel.org/networking/ip-sysctl.html
- RFC 3704, ingress filtering for multihomed networks (reverse-path checks):
  section 2.2 (strict: a packet passes only when it arrives on the road back
  to its sender) and section 2.4 (loose: a road to the sender is enough):
  https://www.rfc-editor.org/rfc/rfc3704.html
- The research notes behind this chapter: `docs/research/networking-sources.md`, section 8.
