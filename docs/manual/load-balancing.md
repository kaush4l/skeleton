# Load balancing

Some routers have more than one road to the internet: the hotel's Wi-Fi and
a phone plugged in by cable, say. Then the router has two choices.

It can keep one road as a spare. Everything goes the first way; if that road
disappears, everything moves to the spare, by itself. That is failover.

Or it can share. Some new conversations (a video, a download, a web page) go
one way, some the other. Each conversation stays on the road it started on,
because a web page that suddenly arrives from a different address breaks.
Never packet by packet: that would scramble every conversation.

## How it really works

- **Route costs.** Each uplink brings its own default route. The kernel uses
  the one with the lowest metric (cost), and removes a route when its link
  goes down; the next cheapest then carries everything at once. So failover is
  just "give the preferred uplink the lowest cost". NetworkManager keeps each
  uplink's cost in its profile (`ipv4.route-metric`; -1 means its default,
  100 for a Wi-Fi uplink on the board). wick gives IPv6 the same cost
  (`ipv6.route-metric`), so an uplink with IPv6 fails over in the same
  order; sharing (below) is IPv4 only.
- **Sharing (per flow).** One more default route, cheaper than all, with
  several next hops and a weight each (weighted ECMP:
  `ip route replace default ... nexthop via A dev X weight 2 nexthop via B dev
  Y weight 1`). The kernel picks a next hop per flow by hashing the packet's
  addresses; with `net.ipv4.fib_multipath_hash_policy=1` it hashes the ports
  too (layer 4), so flows between the same two machines spread as well. Each
  flow stays on its hop (docs/standard.md O-03).
- **A link that goes down while sharing.** The shared road is a route wick
  adds; NetworkManager does not take it away when an uplink's cable is pulled
  or its Wi-Fi is gone. The kernel only flags that next hop `linkdown`, and by
  default (`net.ipv4.conf.all.ignore_routes_with_linkdown=0`) it still sends
  new flows there. Sharing turns that setting on, so new flows skip a next hop
  whose link is down and come back to it when the link does. The kernel
  weighs the next hops when the road is made and when a link goes down or up
  (not when the setting is written), so the setting is written first. `all` is
  enough: the kernel takes `all` or the interface's own, whichever is on.
- **What the kernel does not do.** It never tests an upstream: an uplink
  whose link is up but whose internet is dead keeps its route. A real
  failover then needs a health check that takes the route out (OpenWrt's
  mwan3 tracks this way). Here that is the health checks job: a check bound
  to an uplink (`<name> ping <address> via <uplink>`) writes its verdict to
  `/var/lib/wick/health/state.json`, and this page reads that file. When
  every bound check that has a verdict says "down", the uplink is taken
  out: failover puts it after the uplinks that work, and sharing leaves it
  out of the shared road (unless every uplink is down). This happens in the
  next plan, which you (or an agent, as a high-impact plan you approve)
  apply; the page says "taken out" and why. The internet check through each
  uplink still runs when you look, if you turn it on.
- **Address sharing and replies.** Each uplink shares the home network's
  addresses with its own address (NAT), so a flow must keep its uplink; and
  replies on the other uplink need the reverse-path check loose (the road
  rules page says when it is strict; the gatekeeper keeps it loose).
- **Each uplink's road back** (policy routing by source, as mwan3 does).
  With two or more uplinks listed, each gets a routing table of its own
  holding only its road to the internet (table 201 for the first, 202 for the
  next...), and a road rule "from this uplink's address, use its table"
  (rule 9001, 9002...). Without it, a reply to a knock that came in through
  a spare uplink (a forwarded door, a tunnel's door) would leave by the
  cheapest road with the spare's address, and the first provider would drop
  it. The rules come after Tailscale's (5210 to 5270) and before the road
  rules page's own (10000 and up); only rules and tables in these ranges are
  ever changed. An uplink whose provider gives it a new address needs a new
  plan; the page shows each road back with its address. These per-uplink
  tables also let the gatekeeper and address sharing find every uplink as a
  machine fact, so failover is guarded and shared.
- **Replies to a forwarded door go back the way the knock came.** A
  device's reply to a door forwarded on the spare uplink carries the
  device's own address while the router routes it (address sharing puts
  the uplink's address back only as it leaves), so the source rule above
  never matches it. So this job also keeps a table of its own,
  `table inet wick_balance`: each new conversation that arrives through a
  listed uplink is marked with that uplink's number in the connection
  (`ct mark`, in the bits `0xf0000000`, part of wick's own mask
  `0xff000000` and clear of its road and door marks and of Tailscale's;
  every mark wick uses is named in `packages/router/src/firewall.rs`), and every packet of it coming from inside carries the
  number as its own mark; a road rule per uplink (`fwmark 0x20000000/0xf0000000
  lookup 202`, rule 9009, 9010...) sends it out that uplink, as mwan3 does
  with its connection marks. The marking chain runs at `mangle - 5`, before
  the gatekeeper's road marks, which keep these bits.

## The ways

One way does this job today.

### Route costs through NetworkManager

Trade-off: simple and built from what is there: failover happens in the
kernel the moment a link goes down, and a shared road skips that uplink at
once (sharing turns on the kernel's ignore_routes_with_linkdown), with nothing
to install; an uplink whose
link stays up while its internet is dead is taken out by the next plan its
health checks lead to, not by the kernel, and a shared road must be planned
again when an uplink's next router changes.

- Needs: `nmcli` (`apt install network-manager`) and `ip`
  (`apt install iproute2`).
- Reads: NetworkManager's device list (cable ports and Wi-Fi radios it
  manages, and their profiles), each profile's cost
  (`nmcli -t -f connection.id,connection.interface-name,ipv4.route-metric,ipv6.route-metric connection show <profile>`),
  `ip -j -4 route show table all` (each uplink's road, and the shared road),
  `/proc/sys/net/ipv4/fib_multipath_hash_policy`,
  `/proc/sys/net/ipv4/conf/all/ignore_routes_with_linkdown`, the health checks' results
  file `/var/lib/wick/health/state.json`, and, only when you turn it
  on, the internet check through each uplink.
- A cable port that never had a cable has no profile yet, so its cost cannot
  be set until it has one.

The board has one uplink up (the hotel Wi-Fi, `wlx020000000a90`, cost 100)
and two cable ports waiting without a cable (`end0`, `enx020000000e70`).

## What this page shows

- **The uplinks**: every cable port and Wi-Fi client, with its place in your
  list and the cost it gets, what it is and its state, its road to the
  internet now (next router and cost), and the internet check's answer. Then
  which road carries the traffic now.
- **How traffic is spread**: failover, or sharing with each uplink's weight;
  whether ports count when spreading; and what the kernel does not do. With
  an uplink the health checks find dead, the plan that takes it out is
  ready: you apply it. Taking it out without you would need a standing
  approval only the owner can give (architecture O19, left open on
  purpose).
- **Traffic by its kind on one uplink** (two or more uplinks): each uplink's
  table (201, 202...), so a Road rules line `mark road 2 use 202` sends the
  Gatekeeper's road 2 (games, say) out through the second uplink.
- The settings form, what this way may read and change, what was read, and
  this guide.

Nothing is concluded from what could not be read (round-2 board run,
BD-05): an unread device list stops every plan with uplinks listed (it does
not say "none"); unread routes stop sharing and the roads back, and the page
does not say "no road"; an unreadable health results file says "not known",
never "no check bound to it" (a missing file is a fact: no check runs).

## What this job measures

Each number below is read by the same look as the page and drawn in its **Numbers now**
card, on the concepts page and in MCP's `look`. One that could not be read says "not known"
and why, never a zero. The table is made from the code by the concept test
(`every_chapter_names_each_number_its_job_reports`); its unit is the one read on the
recorded board.

<!-- numbers: made by numbers_part() in packages/router/tests/every_concept_is_explained.rs; a test checks this part -->
| Key | Plain name | Expert term | Unit |
|---|---|---|---|
| `possible_uplinks` | Possible uplinks | WAN-capable interfaces (cable ports, Wi-Fi clients) | count |
| `uplinks_connected` | Uplinks connected | WAN interfaces NetworkManager calls connected | count |
| `uplinks_with_road` | Uplinks with a road out | interfaces with a default route | count |
| `road_in_use` | Road in use | lowest-cost default route, or the multipath route | a state, in words |
<!-- end of the numbers -->

Beside them, the page shows these facts: each uplink's cost (metric), its weight when sharing, and its table number.

## Settings

### Uplinks, preferred first

One uplink per line, the one you prefer first: `wlx020000000a90`, then
`end0`. The first gets the lowest cost, each next one more. With sharing on,
`end0 weight 2` gives that uplink two shares of the new conversations for
every one share of a weight-1 uplink (weights 1 to 256). Empty: every cost
stays as NetworkManager chose it. Expert note: WAN members, metric order,
nexthop weights.

### Share new conversations

Off: the first uplink carries everything, the others wait as spares. On: new
conversations are spread over every uplink in the list by weight, each one
staying on its road. Needs at least two uplinks with a road to the internet
now. An advanced switch: changing it is high impact. Expert note: weighted
multipath default route, layer-4 hash.

### Check each uplink's internet

When on, each time this page is looked at the router asks the check address
once through each uplink with a road to the internet, and shows which ones
really reach it. That address learns the router's public addresses.
Default: off. Expert note: connectivity probe per WAN interface.

### Uplink check address

The web address each check asks; it must answer `204`, with no content.
Default: `http://connectivitycheck.gstatic.com/generate_204`, the one Android
phones use. Expert note: probe URL.

### Cost of the first uplink

The route cost the uplink you prefer gets. The kernel uses the road with
the lowest cost. Unit: route cost (metric). Default 100, range 1 to 30000.
Expert note: parameter `first_uplink_cost`, `ipv4.route-metric`.

### Cost added for each next uplink

The second uplink costs this much more than the first, the third twice as
much more. Unit: route cost (metric). Default 100, range 1 to 10000. Expert
note: parameter `uplink_cost_step`.

### Cost of the shared road

The cost of the one road over every uplink when sharing is on. It must be
lower than the first uplink's cost, so it is used while it exists. Unit:
route cost (metric). Default 50, range 1 to 30000. Expert note: parameter
`shared_road_cost`.

### Longest each uplink check waits

How long each internet check waits for an answer. Unit: seconds. Default
5, range 1 to 15. Expert note: parameter `uplink_check_seconds`.

### Table of the first uplink

The routing table number of the first listed uplink's road back; the next
uplink gets the next number. No other program should use these
(Tailscale uses 52; 253 to 255 are the kernel's own). Unit: table number.
Default 201, range 100 to 240. Expert note: parameter `first_uplink_table`.

### Rule number of the first uplink's road back

The road rule number of the first listed uplink's "from its address, use
its table" rule; the next uplink gets the next number. It must come after
Tailscale's rules (5210 to 5270) and before the road rules page's (10000 and
up). Unit: rule number. Default 9001, range 5300 to 9900. Expert note:
parameter `first_source_rule`.

## Exactly what Apply does on the board

Every step is **high impact**: it changes which uplink carries the traffic.

For each listed uplink whose cost changes, one step:
`nmcli connection modify <profile> ipv4.route-metric <cost> ipv6.route-metric <cost>`, then, when it
is connected, `nmcli device reapply <interface>` (the new cost without
bringing it down). Undo sets both costs back as they were read (`''` puts back
NetworkManager's default; whether nmcli 1.46 takes `''` for that is
unverified on the board) and reapplies.

Sharing on, one step: `sysctl -w net.ipv4.fib_multipath_hash_policy=1` (when
it is not 1 already), `sysctl -w net.ipv4.conf.all.ignore_routes_with_linkdown=1`
(when it is not 1 already), then
`ip route replace default proto static metric 50 nexthop via <gw> dev <if> weight <w> ...`.
Undo: `ip route del default proto static metric 50` (or the shared road put
back as it was), then the linkdown setting and the hash setting as they were.
Sharing is refused while either setting cannot be read, since undo could not
put it back. The page shows each shared uplink whose link is down, by the
kernel's word: the `linkdown` flag on that next hop in `ip -j route` (each
next hop has its own `flags` list), not NetworkManager's device state, which
can lag behind. It also says whether new flows skip it.

Sharing off, one step: `ip route del default proto static metric 50`; undo
puts the road back exactly as it was read.

With two or more uplinks listed, one step for the roads back, when they
differ: for each uplink, `ip route replace default via <gw> dev <if> table
<n> proto static` and `ip rule add priority <n> from <its address> lookup
<n>` and `ip rule add priority <n+8> fwmark <mark>/0xf0000000 lookup <n>`; a
road back no longer wanted is removed with `ip rule del priority <n>` (and
its mark rule) and `ip route del default table <n>`. Undo does the opposite,
newest first, so the rules and tables are exactly as they were read. If
`ip -j rule` cannot be read, nothing is planned for two or more uplinks.
Then the arrival marks: `table inet wick_balance` written to a scratch copy,
checked with `nft -c -f`, written and loaded with `nft -f` (one transaction
that replaces only that table); with fewer than two uplinks it is removed
(`nft destroy table inet wick_balance`). If the running rules cannot be
read, the table is left as it is. To verify on the board: that the marks
survive Docker's and Tailscale's tables and that a reply to a door on the
spare uplink leaves through it (`conntrack -L` shows the mark).

What you notice: an uplink's connections may pause for a moment while its
routes are made again; conversations moved to another uplink start again
once.

## Safety notes

- Never per packet: each conversation stays on its uplink, so address
  sharing and the far end see one address per conversation.
- The shared road's next routers come from the uplinks' own roads as read;
  if an uplink gets a new next router (a new DHCP answer), plan again.
- An uplink with a dead upstream but a working link keeps carrying its share
  until a plan made from its health checks is applied: bind a check to each
  uplink, and watch the "health checks" column on this page.
- Changing costs while away from home can move your own connection to the
  router: the keep window puts everything back if you cannot press Keep.
- **Restarts.** The shared road, each uplink's road back and the multipath
  hash setting live in the kernel, which forgets them at a restart. In apply
  mode, `wickd apply-kept --stage after-network` plans them again at boot
  from the settings you kept (architecture A29).
- **Nothing happens by itself.** A dead upstream leaves the shared road
  only when you apply the plan its health checks lead to: wick does not yet
  apply a plan on its own in reaction to the network (architecture O19).

## Sources

- ip-route(8) (multipath `nexthop ... weight`, NHFLAGS `onlink`): https://man7.org/linux/man-pages/man8/ip-route.8.html
- A next hop's `flags` in `ip -j route` (`linkdown`, `dead`, `onlink`…): iproute2's
  `ip/iproute.c`, `print_rta_multipath` calling `print_rt_flags` for each next hop
- Kernel IP sysctls (`fib_multipath_hash_policy`, `ignore_routes_with_linkdown`, `rp_filter`): https://docs.kernel.org/networking/ip-sysctl.html
  (`Documentation/networking/ip-sysctl.rst`); how the next hops are weighed:
  `fib_rebalance` and `fib_select_multipath` in the kernel's
  `net/ipv4/fib_semantics.c`, and `IN_DEV_IGNORE_ROUTES_WITH_LINKDOWN` in
  `include/linux/inetdevice.h`
- RFC 2991 and RFC 2992, multipath next-hop selection: RFC 2991 section 2
  (splitting one flow packet by packet reorders it) and section 3 (each flow
  keeps one path), RFC 2992 section 1 (hash-threshold: a hash of the flow's
  header fields picks the next hop): https://www.rfc-editor.org/rfc/rfc2991.html and https://www.rfc-editor.org/rfc/rfc2992.html
- OpenWrt mwan3 (the model for per-flow sharing with tracking), "How mwan3
  load-balancing works" (per connection, never one download over two
  uplinks) and "Architecture of mwan3" (a routing table and a mark per
  uplink; `mwan3track` checks each one): https://openwrt.org/docs/guide-user/network/wan/multiwan/mwan3
- The research notes behind this chapter: `docs/research/networking-sources.md`, sections 8 and 13.
