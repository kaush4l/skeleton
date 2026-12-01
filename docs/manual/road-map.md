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

There can be more than one map on the wall. The router's road rules (not
built yet) decide which map a letter uses. This page shows every map, and
lets you add your own roads.

## How it really works

The Linux kernel forwards packets by longest-prefix match over routing
tables (forwarding behaviour as in RFC 1812). A route has a destination
prefix (CIDR, RFC 4632; IPv6 prefixes per RFC 4291), an optional gateway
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

- Needs: the `ip` program (`apt install iproute2`).
- Reads: `ip -j route show table all` and `ip -j -6 route show table all`.
- Marks every road it adds with `proto static`, so the next look knows which
  roads are yours. Roads the kernel, DHCP or a VPN made are shown, never
  owned or replaced.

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

## Settings

### Roads you added

One road per line:

```
<to> [via <gateway>] [out <interface>] [cost <metric>] [table <id>]
10.20.0.0/24 via 10.77.0.5 out br-wick cost 10
```

`to` is an address range like `10.20.0.0/24` (no bits set after the
prefix), or `default`. A road needs a next router (`via`), a connection
(`out`), or both. `table` is `main` or a number from 1 to 252; the `local`
and `default` tables belong to the kernel. The expert words `dev` and
`metric` work too. Expert note: static routes.

Checks: two roads may not go to the same place in the same table with the
same cost; the next router and the destination must both be IPv4 or both
IPv6; the next router must be on a network the router is connected to (and
through `out`, when given); a road may not replace one the kernel, DHCP or a
VPN made at the same destination, table and cost (use another cost).

### Allow changing the road to the internet

Off keeps the road to the internet (the default road the uplink made) safe
from a typo: a `default` road in `main` is refused. Turn it on only if you
mean to change it. Expert note: replace the default route in the main table.
This is under Advanced details.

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

`replace` adds the road, or replaces your earlier road at the same
destination, table and cost. Undo: if you had an earlier road there, it is
put back with `ip route replace`; otherwise the new road is removed:

```
ip route del 10.20.0.0/24 via 10.77.0.5 dev br-wick metric 10 table main proto static
```

An IPv6 road uses `ip -6 route ...`. A road you removed from the list runs
`ip route del ...`; undo adds it again with `ip route replace ...`.

### Impact and what you will notice

Every road step is **high impact**: a wrong road can cut a connection,
including the one you are using to reach this page. An agent's road plan
waits for your approval. Nothing visible happens unless traffic uses the
new road.

## Safety notes

- **Keep or undo.** After Apply you have 90 seconds (the server parameter
  `keep_window_seconds`) to press Keep. If a road cut you off, you cannot
  press Keep, and the road is undone by itself. If wickd stops before you
  press Keep, the change is undone when it starts again.
- **The road to the internet** is guarded: a `default` road in `main` needs
  the "Allow changing the road to the internet" setting first.
- **Roads made by others** (kernel, DHCP, VPNs) are never replaced or
  deleted by this page.
- **Restarts.** Roads added with this way are lost when the router
  restarts. On the next look they are missing, and planning again puts them
  back.
- **Arguments.** Every value in a road is checked (an address range, an
  address, an interface name, a number), and no value can start with `-`,
  so nothing typed here can become an option of `ip`.
