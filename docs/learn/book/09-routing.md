# Routing: which way out

A router's main job is in its name: for each packet it receives, it decides which way the packet should go next. It does not know the whole path to the destination; it only knows its own neighbours and a list of "addresses like this go that way". That list is the **routing table**, and the act of passing a packet along by it is **forwarding**. This chapter reads a routing table line by line, works through a lookup by hand, then shows how a router can keep several tables and several ways out to the internet. It builds on [/learn/addresses](/learn/addresses).

## The routing table

::: concept road-map

Think of a post office with a map of roads on the wall. Each road says: "letters for these addresses go to that next post office, out through that door". In network words, each **route** has:

- a **destination prefix**: a block of addresses written in CIDR form (RFC 4632), such as `10.77.0.0/24`, meaning every address whose first 24 bits match;
- a **gateway** or **next hop** (optional): the neighbouring router to hand the packet to;
- an **output interface**: the port or connection the packet leaves through;
- a **metric** (cost): used to choose between routes to the same prefix; lower wins;
- the **source** of the route: who put it there.

### Connected, static and learned routes

When an interface gets an address such as `10.77.0.1/24`, the router automatically knows that the whole `10.77.0.0/24` network is directly reachable on that interface, with no gateway: a **connected route**. A **static route** is one a person typed. Others are **learned**: from DHCP on the uplink (that is usually where the default route comes from) or from a VPN or a routing protocol. A gateway is only usable if it lies inside a connected network; you cannot hand a packet to a neighbour you cannot reach directly.

### The default route

The prefix `0.0.0.0/0` has zero bits to match, so it matches every address. It is the **default route**: "if nothing better fits, go this way", nearly always towards the internet. Its IPv6 twin is `::/0`. A home router typically has one connected route per home network and one default route through the uplink.

How this router does it: the Road map page (routing table) shows every table the router keeps, main first, each road with plain column names and the expert words beside them (to, via, out through, cost, made by), and badges for the road to the internet and the roads you added. Roads the system, DHCP or a VPN made are shown but never replaced. Roads you add are marked as yours and are put back after a restart from the settings you kept.

::: try
Open `/c/road-map` and find the road marked as the road to the internet. Read its via (gateway) and its out through (interface). On your own computer, `traceroute example.org` lists the routers a packet passes.
:::

::: quiz
? What does the route 0.0.0.0/0 match?
+ Every IPv4 address
- Only the address 0.0.0.0
- No address
= A /0 prefix fixes no bits, so every address fits; it is the default route.
? Where does a connected route come from?
- A person types it
+ An address on an interface implies its whole network is reachable there
- The internet provider sends it by email
= Giving an interface 10.77.0.1/24 makes 10.77.0.0/24 directly reachable through it.
:::

## Longest prefix match: a worked example

When several routes fit an address, the router picks the one with the **longest prefix**, the most specific. A road for one street beats a road for the whole town. Only when two routes have the same prefix does the metric decide. Take this table:

| Destination | Via | Out through | Metric |
|---|---|---|---|
| 0.0.0.0/0 | 192.168.8.1 | uplink | 100 |
| 10.0.0.0/8 | 10.8.0.1 | tunnel | 50 |
| 10.77.0.0/24 | (connected) | home | 0 |
| 10.77.0.128/25 | 10.77.0.2 | home | 0 |

Now four packets arrive:

1. To `93.184.215.14`: only `0.0.0.0/0` fits. Out to the uplink.
2. To `10.20.30.40`: `/0` and `/8` fit. `/8` is longer: into the tunnel.
3. To `10.77.0.20`: `/0`, `/8` and `/24` fit (20 is below 128, so `/25` does not). `/24` wins: delivered directly on the home network.
4. To `10.77.0.200`: all four fit. `/25` is longest: handed to `10.77.0.2`.

```svg
<svg class="diagram" viewBox="0 0 640 240" role="img" aria-label="Longest prefix match for 10.77.0.200: four routes fit, and the /25 route wins because it is the longest">
<text class="dg-text" x="20" y="30" font-size="14">Packet to 10.77.0.200</text>
<rect class="dg-box" x="20" y="50" width="380" height="34" rx="5"/>
<text class="dg-text" x="35" y="72" font-size="13">0.0.0.0/0        fits (0 bits)</text>
<rect class="dg-box" x="20" y="90" width="380" height="34" rx="5"/>
<text class="dg-text" x="35" y="112" font-size="13">10.0.0.0/8       fits (8 bits)</text>
<rect class="dg-box" x="20" y="130" width="380" height="34" rx="5"/>
<text class="dg-text" x="35" y="152" font-size="13">10.77.0.0/24      fits (24 bits)</text>
<rect class="dg-box" x="20" y="170" width="380" height="34" rx="5"/>
<rect class="dg-ok" x="20" y="170" width="380" height="34" rx="5" fill="none" stroke-width="3"/>
<text class="dg-text" x="35" y="192" font-size="13" font-weight="bold">10.77.0.128/25   fits (25 bits)  wins</text>
<line class="dg-muted" x1="420" y1="67" x2="600" y2="67"/>
<line class="dg-muted" x1="420" y1="107" x2="560" y2="107"/>
<line class="dg-muted" x1="420" y1="147" x2="500" y2="147"/>
<line class="dg-ok" x1="420" y1="187" x2="460" y2="187" stroke-width="3"/>
<text class="dg-small" x="420" y="225" font-size="12">longer bar = less specific</text>
</svg>
```

::: quiz
? With the table above, where does a packet for 10.5.5.5 go?
- The uplink
+ The tunnel
- Directly on the home network
= 10.0.0.0/8 and 0.0.0.0/0 fit; /8 is longer, so the tunnel.
:::

## Forwarding and the hop limit

RFC 1812 sets out what an IPv4 router must do when it forwards a packet. In short: check the header is sane, look up the next hop by longest prefix match, lower the packet's **time to live (TTL)** by one, and send it on. If the TTL reaches zero, the router drops the packet and sends back an ICMP **time exceeded** message (type 11). IPv6 calls the same field the **hop limit** (RFC 8200) and the reply is ICMPv6 type 3. The TTL is not about time at all any more: it is a hop counter that stops a packet circling forever if two routers point at each other. `traceroute` uses it on purpose, sending packets with TTL 1, 2, 3 and listening for each router's "time exceeded".

If no route fits at all (no default route), the router drops the packet and replies with **destination unreachable**. Routers do not answer the sender of a packet they forward in any other way; everything else is the endpoints' business.

## Policy routing: more than one map

::: concept road-rules

The ordinary table chooses by destination only. Sometimes you want to choose by something else: "the TV's traffic goes through the tunnel, everyone else's goes straight out". That is **policy routing**. The router keeps several tables, and an ordered list of **rules** decides which table a packet uses. Each rule has selectors (from a source prefix, to a destination prefix, the interface it arrived on, or a **mark** a firewall rule put on the packet) and an action: look up a table, or stop the packet. Rules are read by priority number, smallest first. If the chosen table has no route that fits, the lookup fails and the next rule is tried; in the end the main table is used.

That fall-through is a trap for privacy. If the tunnel goes down, its table empties, and the TV's packets fall through to the main table and leave unprotected. The fix is a rule that says "else block": a **kill switch**.

IPv4 and IPv6 keep separate rule lists, so a rule written for one does nothing for the other. And because replies may now come back on a different road than the system expects, the **reverse-path check** (which drops packets arriving where the router would not send a reply) is usually set to loose with policy routing.

How this router does it: the Road rules page (policy routing) shows every rule, including the system's own and those of other programs, and never touches those; its own rules live in their own range of numbers. It refuses a mark that shares bits with another program's marks, and it names any interface where a strict reverse-path check would drop replies.

::: try
Open `/c/road-rules` and read the rules in order. Find the last rule that looks up the main table: that is where traffic ends up when nothing earlier fits.
:::

::: quiz
? A rule sends the TV to table 100, which routes into a tunnel. The tunnel drops. Without "else block", what happens?
+ The TV's traffic falls through to the main table and goes out normally
- The TV's traffic is queued until the tunnel returns
- The router restarts
= A failed lookup moves on to the next rule; only a blocking action stops it.
? Does an IPv4 rule apply to IPv6 traffic?
- Yes, rules cover both
+ No, each family has its own list
= IPv4 and IPv6 keep separate rule lists.
:::

## Two ways out: failover and load sharing

::: concept load-balancing

Some routers have more than one uplink: a cable line and a phone, say. Each brings its own default route. With **failover**, the preferred uplink's route has the lower metric, so it carries everything; if its link goes down, its route disappears and the next cheapest takes over at once. The catch: a link can be up while the internet behind it is dead. The routing system never tests that, so a real failover needs a health check that takes the route out when pings through that uplink fail.

With **load sharing**, one default route has several next hops, each with a weight (weighted **equal-cost multipath**). The router chooses a next hop **per flow**, by hashing the packet's addresses (and, if configured, its ports), so every packet of one conversation goes the same way.

Why never per packet? Each uplink shares the home's addresses with its own public address (see [/learn/nat](/learn/nat)). If one packet of a web connection left by uplink A and the next by uplink B, the server would see two different senders and drop the second. Even without NAT, packets on paths of different speed arrive out of order, and TCP treats that as loss and slows down. One flow, one road.

Replies matter too: a connection that came in through the second uplink (a forwarded door, a tunnel's door) must reply through the second uplink, with its address. Routers solve this with a small table per uplink and a rule "from this uplink's address, use its table".

How this router does it: the Load balancing page (multi-WAN) sets each uplink's cost for failover (IPv4 and IPv6 alike) or one shared road with weights (IPv4 only), skips next hops whose link is down, and reads the Health checks job: when every check bound to an uplink says down, the next plan takes that uplink out. It also keeps a road back for each uplink so replies leave the way the knock came in.

```svg
<svg class="diagram" viewBox="0 0 640 220" role="img" aria-label="Per-flow sharing: flow 1 always leaves by uplink A, flow 2 always by uplink B">
<defs><marker id="a-lb" viewBox="0 0 10 10" refX="9" refY="5" markerWidth="7" markerHeight="7" orient="auto"><path d="M0 0L10 5L0 10z" class="dg-fill"/></marker></defs>
<rect class="dg-box" x="230" y="70" width="140" height="70" rx="6"/>
<text class="dg-text" x="300" y="100" text-anchor="middle" font-size="14">router</text>
<text class="dg-small" x="300" y="120" text-anchor="middle" font-size="12">hash per flow</text>
<rect class="dg-box" x="480" y="25" width="140" height="44" rx="6"/>
<text class="dg-text" x="550" y="52" text-anchor="middle" font-size="13">uplink A (w 2)</text>
<rect class="dg-box" x="480" y="140" width="140" height="44" rx="6"/>
<text class="dg-text" x="550" y="167" text-anchor="middle" font-size="13">uplink B (w 1)</text>
<line class="dg-sent" x1="20" y1="85" x2="230" y2="85" marker-end="url(#a-lb)"/>
<text class="dg-small" x="20" y="75" font-size="12">flow 1: video</text>
<line class="dg-received" x1="20" y1="125" x2="230" y2="125" marker-end="url(#a-lb)"/>
<text class="dg-small" x="20" y="145" font-size="12">flow 2: download</text>
<line class="dg-sent" x1="370" y1="85" x2="480" y2="47" marker-end="url(#a-lb)"/>
<line class="dg-received" x1="370" y1="125" x2="480" y2="162" marker-end="url(#a-lb)"/>
<text class="dg-small" x="20" y="205" font-size="12">Every packet of a flow takes the same uplink; weights decide how many new flows each gets.</text>
</svg>
```

::: try
Look at the Way in tile on `/live`, then open `/c/load-balancing` and read whether it is set to failover or sharing, and each uplink's cost.
:::

::: quiz
? Why is traffic shared per flow, not per packet?
+ Each uplink has its own public address, so a flow split across them breaks
- Per-packet sharing is not allowed by RFC 1812
- Per flow is always faster
= A server sees two different senders, and reordering also hurts TCP.
? An uplink's cable is fine but its provider is down. What notices?
- The routing table, by itself
+ A health check through that uplink
= Routes vanish only when the link drops; a dead internet behind a live link needs a test.
:::

## Check yourself

::: quiz
? Two routes fit: 10.0.0.0/8 metric 10 and 10.1.0.0/16 metric 500. Which is used?
- The /8, because its metric is lower
+ The /16, because its prefix is longer
- Both, alternately
= Prefix length decides first; metric only breaks ties between equal prefixes.
? What does a router do when a packet's TTL reaches zero?
+ Drops it and sends ICMP time exceeded to the sender
- Resets it to 64 and forwards it
- Forwards it to the default route
= The TTL is a hop counter that stops loops; traceroute relies on the reply.
? What chooses which routing table a packet uses?
- The metric
+ The policy rules, read in priority order
- The packet's TTL
= Rules select a table by source, destination, arriving interface or mark.
:::
