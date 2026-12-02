# Road map

Imagine every message a device sends is a letter, and the router is the
post office. On the wall there is a map of roads. Each road says: "letters
for these addresses go this way: to that next post office, out through that
door".

When a letter arrives, the clerk looks for the road that fits the address
best. A road for one street beats a road for the whole town. If no road
fits better, the letter takes the road to "everywhere else", which usually
leads out to the internet. If two roads fit equally well, the cheaper one
wins.

There can be more than one map on the wall. The router's road rules (the
Road rules page) decide which map a letter uses. This page shows every map,
and lets you add your own roads.

## How it really works

The Linux kernel forwards packets by longest-prefix match over routing
tables (forwarding behaviour as in RFC 1812 §5.2.4.3, "Next Hop Address").
A route has a destination prefix (CIDR, RFC 4632 §3.1; IPv6 prefixes per
RFC 4291 §2.3), an optional gateway
(next hop), an output interface, a metric (lower wins between equal
prefixes) and the protocol that installed it (`kernel`, `dhcp`, `static`,
`boot`, or a number).

- **Tables.** `main` (254) is used unless a policy rule says otherwise.
  `local` (255) holds the router's own and broadcast addresses and is kept by
  the kernel. `default` (253) is the last resort. Programs such as a VPN may
  add numbered tables (on the board, Tailscale uses table 52).
- **Connected networks.** A route with no gateway in `main` (for example
  `10.77.0.0/24 dev br-wick`) means the network is directly reachable. A
  gateway is only reachable if it lies inside one of these.
- **The default route.** `default via 192.168.8.1` in `main` is the road to
  the internet; on the board the uplink's DHCP made it.

## The ways

One way does this job today. A later way could keep roads in NetworkManager
profiles, so they survive a restart.

### iproute2 (ip route)

Trade-off: takes effect at once with nothing extra installed; the kernel
forgets added roads when the router restarts.

In apply mode, wick puts your roads back at boot: once the network is up,
`wickd apply-kept --stage after-network` (`wick-apply-kept-network.service`)
plans them again from the settings you kept and applies that plan
(architecture A29).

- Needs: the `ip` program (`apt install iproute2`).
- Reads: `ip -j -4 route show table all` and `ip -j -6 route show table all`,
  one family each (without `-4`, iproute2 6.1 prints both families, which
  listed every IPv6 road twice).
- Marks every road it adds with `proto static`, so the next look knows which
  roads are yours. Roads the kernel, DHCP or a VPN made are shown, never
  owned or replaced.
- A road already in the kernel is not planned again. A road typed without
  `out` matches the kernel's road whatever connection the kernel chose (the
  kernel always names one); a road typed with `out` must leave through it.

## What this page shows

- One card per routing table, `main` first, numbered tables next, `local`
  last, each with a sentence saying what the table is for.
- Each road has the plain column names with the expert names beside them:
  **to** (destination), **via** (gateway), **out through** (interface),
  **cost** (metric), **made by** (protocol), **kind** (type).
- Badges: **road to the internet** on the default route of `main`, **you
  added this** on your own roads, **link down** when the interface has no
  link.
- If a table is very large, only the first rows are shown (see "Roads shown
  per table") and the page says how many were left out.
- "Read from", anything that could not be read, and a note that the road
  rules choose which table a packet uses.

## What this job measures

Each number below is read by the same look as the page and drawn in its **Numbers now**
card, on the concepts page and in MCP's `look`. One that could not be read says "not known"
and why, never a zero. The table is made from the code by the concept test
(`every_chapter_names_each_number_its_job_reports`); its unit is the one read on the
recorded board.

<!-- numbers: made by numbers_part() in packages/router/tests/every_concept_is_explained.rs; a test checks this part -->
| Key | Plain name | Expert term | Unit |
|---|---|---|---|
| `roads` | Roads | routes (IPv4 and IPv6, every table) | count |
| `roads_out` | Roads to the internet | default routes in the main table | count |
| `road_maps` | Road maps in use | routing tables with routes | count |
<!-- end of the numbers -->

Beside them, the page shows these facts: each road's cost (metric), and how many roads a very large table left out.

## Settings

### Roads you added

One road per line:

```
<to> [via <gateway>] [out <interface>] [cost <metric>] [table <id>]
10.20.0.0/24 via 10.77.0.5 out br-wick cost 10
```

`to` is an address range like `10.20.0.0/24` (no bits set after the
prefix), or `default`. Destinations are compared as ranges, not as text:
`default`, `0.0.0.0/0` and `::/0` (IPv6) are all the road to everywhere
else. A road needs a next router (`via`), a connection (`out`), or both.
`table` is `main` or a number from 1 to 252; the `local` and `default`
tables belong to the kernel. The expert words `dev` and `metric` work too.
Expert note: static routes.

Checks:

- two roads may not go to the same place in the same table with the same
  cost;
- no road may lead to this machine itself (127.0.0.0/8, ::1), link-local
  addresses (169.254.0.0/16, fe80::/10), group addresses (multicast) or the
  broadcast address, nor to one of the router's own addresses;
- no road may lead into a network the router reaches directly (the home
  network, the uplink's network): it would pull that network's traffic away;
- the next router and the destination must both be IPv4 or both IPv6; the
  next router must be another machine on a network the router is connected
  to (and through `out`, when given): not the router itself, not the
  network's first or last address. A link-local next router (`fe80::1`)
  needs `out` and is reached on that connection. `out` must be a connection
  the router has;
- a numbered table that another program made (Tailscale's table 52, say)
  is not yours;
- a road may not replace one the kernel, DHCP or a VPN made at the same
  destination, table and cost (use another cost), unless it is the road to
  the internet and you allowed that.

### Allow changing the road to the internet

Off keeps the road to the internet (the default road the uplink made) safe
from a typo: in `main`, a `default` road is refused, however it is written,
and so is any road wider than a /8 (IPv4) or a /16 (IPv6), because two halves
like `0.0.0.0/1` and `128.0.0.0/1` take over from the default road without
touching it. Turn it on only if you mean to change it. Expert note: replace
the default route in the main table. This is under Advanced details; an
agent's change to it waits for your approval.

### Most roads you can add

How many roads the list may hold. Unit: roads. Default 64, range 1 to 1024.

### Roads shown per table

A router with a very large table (a full internet table) would make the
page huge; show at most this many roads per table. Unit: roads. Default 200,
range 10 to 5000.

## Exactly what Apply does on the board

One step per road that changes. A road that already exists exactly as
written needs no step.

A new or changed road, for example "Add the road to 10.20.0.0/24":

```
ip route replace 10.20.0.0/24 via 10.77.0.5 dev br-wick metric 10 table main proto static
```

`replace` adds the road, or replaces the road at the same destination,
table and cost. Undo puts back exactly the road that was there, as it was
read (its next router, connection, source address and maker), or removes
the new road when there was none:

```
ip route del 10.20.0.0/24 via 10.77.0.5 dev br-wick metric 10 table main proto static
```

So replacing the road to the internet (allowed by the switch above) is
undone by putting back the uplink's own road, never by deleting it:

```
ip route replace default via 192.168.8.1 dev wlx020000000a90 src 192.168.10.212 metric 100 table main proto dhcp
```

An IPv6 road uses `ip -6 route ...`. A road you removed from the list runs
`ip route del ...`; undo puts it back as it was read.

### A network behind a home device

A road in the main table that leads through a home connection, not to the
internet (`192.168.50.0/24 via 10.77.0.20`, where 10.77.0.20 is a lab
router at home), names a network behind a home device. Its step says what
else must change before that network reaches the internet (networking
NET-24):

- the **Gatekeeper** and **Address sharing** must plan again: each reads
  your road (`proto static`) from the machine, and only then does the
  gatekeeper let that network's sources out and wick's own sharing table
  share them. A source no road names is still dropped;
- **NetworkManager's shared mode** (the board's way) shares only the home's
  own network and turns this one away: choose "nftables: wick's own table"
  on Address sharing;
- the device at the next router must route the network back to this router.

An IPv6 road of this kind needs the gatekeeper only: IPv6 is not shared, so
the provider must route the network to this router.

### Impact and what you will notice

Every road step is **high impact**: a wrong road can cut a connection,
including the one you are using to reach this page. An agent's road plan
waits for your approval. Nothing visible happens unless traffic uses the
new road.

## Safety notes

- **Keep or undo.** After Apply you have the keep window (90 seconds unless changed; the server parameter
  `keep_window_seconds`) to press Keep. If a road cut you off, you cannot
  press Keep, and the road is undone by itself. If wickd stops before you
  press Keep, the change is undone when it starts again.
- **The road to the internet** is guarded: a `default` road in `main` needs
  the "Allow changing the road to the internet" setting first.
- **Roads made by others** (kernel, DHCP, VPNs) are never replaced or
  deleted by this page.
- **Restarts.** The kernel forgets roads added with this way when the
  router restarts. In apply mode the boot stage after the network puts back
  the ones you kept; in observe mode the next look shows them missing, and
  planning again puts them back.
- **Arguments.** Every value in a road is checked (an address range, an
  address, an interface name, a number), and no value can start with `-`,
  so nothing typed here can become an option of `ip`.

## Sources

- RFC 1812, Requirements for IP Version 4 Routers: §5.2.4.3 (choosing the
  next hop: the longest matching prefix wins):
  https://www.rfc-editor.org/rfc/rfc1812.html
- RFC 4632, Classless Inter-domain Routing (CIDR): §3.1 (prefixes and their
  lengths): https://www.rfc-editor.org/rfc/rfc4632.html
- RFC 4291, IPv6 Addressing Architecture: §2.3 (text form of prefixes),
  §2.5.6 (link-local addresses): https://www.rfc-editor.org/rfc/rfc4291.html
- ip-route(8), iproute2 6.1 (`replace`, `del`, `table`, `metric`, `proto`,
  `-j`): https://man7.org/linux/man-pages/man8/ip-route.8.html
- The kernel's reserved table numbers and route protocols:
  `/etc/iproute2/rt_tables` and `/etc/iproute2/rt_protos` (iproute2).
- Tailscale's table 52, as recorded on the board:
  `packages/router/fixtures/board/ip-rule.json` and `ip4-route-all.json`.
