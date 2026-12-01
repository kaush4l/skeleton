# Lesson 8: The router's job: roads

You will learn: how a router decides where each packet goes next, why the most
exact road wins, what the road to "everywhere else" is, what a road's cost is, and
how a router can keep more than one map of roads and choose between them.

## The story

Imagine every message is a letter, and the router is a post office. On the wall
hangs a map of roads. Each road on the map says: "letters for *these* addresses go
*this* way: through that door, to that next post office".

A letter arrives for `10.77.0.203`. The clerk looks at the map and finds two roads
that fit: one for the street `10.77.0.something`, and one for "everywhere else".
The street road is more exact, so the clerk sends the letter down the home street.
A letter for `9.9.9.9` fits only the "everywhere else" road, so it goes out of the
house, to the next post office along the road (the hotel's router).

Sometimes two roads fit equally well. Then the clerk picks the cheaper one, the
road with the lower cost.

Some post offices are fancier: they keep several maps on the wall, and a short list
of rules on the door that says which map to use. "Letters from the TV use map 100."
"Letters with a red sticker use map 2." The clerk reads the rules in order, number
by number, and the first rule that fits says which map to look at.

## The real words

- The **road map** (**routing table**) is the list of roads. Each road (**route**)
  has a destination (a range of addresses written as a prefix, like
  `10.77.0.0/24`), and either the next router (**gateway**, **next hop**) or just the
  connection to send it out of (**interface**).
- The most exact road wins (**longest-prefix match**): a road for a `/24` beats a
  road for a `/22`, which beats the road to everywhere (`/0`).
- The road to "everywhere else" is the **default route**. A connection that a road
  to the internet leaves by now is a **road out**.
- When two roads have the same destination, the one with the lower **cost**
  (**route metric**) is used.
- A router can keep many road maps (**routing tables**), each with a number. The
  kernel's own are `local` (255), `main` (254) and `default` (253). Numbers 1 to 252
  are free for other maps.
- **Road rules** (**policy routing**, `ip rule`) pick which road map a packet uses,
  by who sends it (`from`), where it goes (`to`), which connection it arrived on
  (`iif`), or a mark the firewall stuck on it (`fwmark`).
- Road rules are read in order of their **rule number** (**`ip rule` priority**),
  smallest first. wick's own rules use only 10000 to 19999.
- If the chosen map has no road for a packet, the packet falls through to the next
  rule. **Else block** (a **kill switch**, an `unreachable` rule) stops it instead,
  so it can never slip out another way.
- A **road mark** (**firewall mark**, `fwmark`) is a small number the gatekeeper
  sticks on a packet by its kind, so a road rule can choose a map for it. The
  gatekeeper's list that does this is called **roads by port or protocol**.
- **wick's mark bits** (**packet-mark mask `0xff000000`**) are the part of a mark
  wick may use. Other programs mark packets too (Tailscale uses `0x00ff0000`), so
  each program keeps to its own bits.

## A picture: how one packet finds its road

```text
 a packet arrives, for 9.9.9.9
          |
          v
 road rules, smallest number first        (ip rule)
   0      everything      -> map "local"     the router's own addresses? no road fits
   5270   everything      -> map 52          Tailscale's map: no road for 9.9.9.9
   32766  everything      -> map "main"      read the main map:
          |
          v
 map "main" (the lab's real one)
   10.77.0.0/24     out br-wick                   does not fit 9.9.9.9
   192.168.8.0/22   out wlx020000000a90           does not fit
   default          via 192.168.8.1, cost 100     fits (it fits everything)
          |
          v
 out through wlx020000000a90, to the hotel's router 192.168.8.1
```

A packet for `100.71.1.33` (the owner's computer `studio`) stops earlier: at rule
5270, Tailscale's map 52 has a road for exactly that address, out through the tunnel
`tailscale0`.

## How it really works

- The Linux kernel keeps the road maps and picks the road for every packet. wick's
  **Road map** page reads them (`ip -j -4 route show table all`, and the same for
  IPv6) and can add roads of your own; the kernel forgets added roads when the
  router restarts, and wick puts kept ones back.
- A road with no next router means the network is directly reachable on that
  connection (a **connected** network). A next router must be on one of those
  networks, or the kernel could not hand the packet to it.
- The kernel has rules of its own: 0 (map `local`), 32766 (map `main`) and, for
  IPv4, 32767 (map `default`). Tailscale has four on the board, in both families:
  5210, 5230, 5250 and 5270 (5210 to 5250 match only Tailscale's own marked
  packets). wick shows them all and never changes them.
- When two or more uplinks are listed on the Load balancing page, each gets a map
  of its own (201, 202 ...) and a rule "from this uplink's address, use its map"
  (9001, 9002 ...). That is a **road back** (**source-based policy routing**): a
  reply leaves through the uplink its address belongs to. Lesson 13 tells that story.
- A WireGuard tunnel's roads can go into a map of their own, a
  **tunnel's own road map** (`route-table` with `never-default`): only traffic a
  road rule sends there uses the tunnel, and the tunnel never becomes the router's
  road out by itself (Lesson 12).
- IPv4 and IPv6 have separate rule lists. A rule written for one does nothing for
  the other.

## Try it in the lab

1. Open **Road map** (<http://127.0.0.1:8199/c/road-map>). Under **Table main**, find
   the first row: **everywhere else (default)**, "road to the internet", via
   `192.168.8.1`, out through `wlx020000000a90`, cost `100`, made by `dhcp`. The
   hotel's DHCP server gave the router that road.
   <!-- lab: road-map -->
2. In the same table: `10.77.0.0/24` out through `br-wick` (the home network, no next
   router: it is connected), and `192.168.8.0/22` out through `wlx020000000a90` (the
   hotel's network). Docker's networks `172.17.0.0/16`, `172.18.0.0/16` and
   `172.19.0.0/16` say **link down**.
   <!-- lab: road-map -->
3. Scroll to **Table 52**: Tailscale's map, with roads to `100.71.1.33` and
   `100.100.100.100` through `tailscale0`. Then **Table local**: the router's own
   addresses (`10.77.0.1`) and the home network's broadcast address `10.77.0.255`.
   <!-- lab: road-map -->
4. Open **Road rules** (<http://127.0.0.1:8199/c/road-rules>). "Road rules now, in the
   order they are read" lists numbers 0, 5210, 5230, 5250, 5270, 32766 and (IPv4
   only) 32767, each with its owner: the kernel or Tailscale. Under the list: "wick's rules use
   numbers 10000 to 19999".
   <!-- lab: road-rules -->
5. Back on **Road map**, in **Roads you added**, type `10.99.0.0/24 via 10.77.0.20`
   and press **Check and show the plan**. The plan's one step is
   `ip route replace 10.99.0.0/24 via 10.77.0.20 metric 0 table main proto static`,
   high impact, with its undo `ip route del ...`. Nothing runs: "apply is off".
   <!-- lab: road-map | roads=10.99.0.0/24 via 10.77.0.20 -->
6. Change it to `10.99.0.0/24 via 172.31.0.9` and check again. Refused: "the next
   router 172.31.0.9 is not on any network this router is connected to".
   <!-- lab: road-map | roads=10.99.0.0/24 via 172.31.0.9 -->
7. On **Road rules**, in **Your road rules**, type
   `10010 from 10.77.0.150/32 use 100 else block` and check. The plan has two steps:
   `ip rule add priority 10010 from 10.77.0.150/32 lookup 100`, then
   `ip rule add priority 10011 from 10.77.0.150/32 unreachable`. That second rule is
   the else block: it takes the next number. Try the number `5210` instead: refused,
   "its number must be from 10000 to 19999 (wick's range; else block also takes the
   next number)".
   <!-- lab: road-rules | rules=10010 from 10.77.0.150/32 use 100 else block -->
   <!-- lab: road-rules | rules=5210 from 10.77.0.150/32 use 100 else block -->

## Look at the code

How does wick know which connection is the uplink? It asks the road map. The answer
is in [`packages/router/src/programs/ip.rs`](../../packages/router/src/programs/ip.rs):

```rust
/// The road to the internet: the main table's IPv4 default route with the
/// lowest metric (no metric counts as 0, as the kernel does). Its `dev` is
/// the uplink (A7 in docs/architecture.md uses the same rule).
pub fn default_route(routes: &[Route]) -> Option<&Route> {
    routes.iter().filter(|r| r.dst == "default" && r.table() == "main" && !r.ipv6 && r.dev.is_some()).min_by_key(|r| r.metric.unwrap_or(0))
}
```

- `routes.iter()` walks through every road the kernel listed.
- `.filter(...)` keeps only roads where the destination is `default`, the map is
  `main`, it is not IPv6, and it names a connection (`dev`). `&&` means "and", `!`
  means "not".
- `.min_by_key(|r| r.metric.unwrap_or(0))` picks the one with the lowest cost; a road
  with no cost counts as 0, exactly as the kernel counts it.
- `Option<&Route>` means the answer may be "none": a router with no road to the
  internet. Rust makes the code say what happens then; it cannot forget.

This is the story's rule, "the cheaper road wins", written as code.

Marks are shared between programs, so wick writes down which bits are whose, in
one place:
[`packages/router/src/firewall.rs`](../../packages/router/src/firewall.rs):

```rust
/// | bits         | name    | who sets it                                  |
/// |--------------|---------|----------------------------------------------|
/// | `0x07000000` | road    | gatekeeper's marks chain, read by road rules |
/// | `0x08000000` | pinhole | door forwarding (IPv6), read by gatekeeper   |
/// | `0xf0000000` | arrival | load balancing (`ct mark`, replies' road)    |
pub const WICK_MARK_MASK: u32 = 0xff00_0000;
```

A mark is a 32-bit number. wick may use only the top 8 bits (`0xff000000`). Three of
those bits (`0x07000000`) hold a road number from 1 to 7; one bit is the IPv6 door
mark (Lesson 11); the top four hold which uplink a conversation arrived by
(Lesson 13). A test reads every job's code and fails if a job invents a mark of its
own outside this list.

## What wick cannot do

- wick does not route between whole networks of networks the way internet routers
  do (no BGP, OSPF or RIP): a home router has a few roads, typed or learnt from DHCP.
- Roads you add live in the kernel's memory: wick puts them back after a restart
  only from settings you kept.

## Quiz

1. A packet is for `192.168.9.5`. The main map has `192.168.8.0/22` and `default`.
   Which road wins, and why?
2. Two default roads exist, one with cost 100 and one with cost 600. Which is used?
3. In what order are road rules read?
4. A road rule sends the TV to map 100, but map 100 has no road right now. What
   happens without "else block"? And with it?
5. Why does wick keep its marks inside the bits `0xff000000`?

## For grown-ups

- Forwarding by longest match: RFC 1812, section 5.2.4.3 ("Next Hop Address").
  Prefix notation: RFC 4632, section 3.1 (CIDR); IPv6 prefixes: RFC 4291,
  section 2.3.
- Tables, `ip rule` priorities, selectors and actions: ip-route(8) and ip-rule(8)
  (the routing policy database, RPDB). Reverse-path filtering with policy routing: RFC 3704
  (loose mode), and the kernel's `rp_filter` in Documentation/networking/ip-sysctl.rst
  (the larger of `conf/all` and the interface's value applies).
- The manual chapters: `docs/manual/road-map.md` and `docs/manual/road-rules.md`;
  research notes: `docs/research/networking-sources.md`, section 8.
- wick's mark layout and the test that holds every job to it:
  `packages/router/src/firewall.rs` (`WICK_MARKS`), architecture O17, A84.

## Answers

1. `192.168.8.0/22`. Both fit, but the `/22` is more exact (22 bits match, against 0
   for the default road): longest-prefix match.
2. The one with cost 100: between equal destinations, the lower cost wins.
3. By rule number, smallest first. The first rule that fits, and whose map has a
   road, decides.
4. Without it, the packet falls through to the next rule and, in the end, the main
   map sends it straight to the internet. With it, an `unreachable` rule stops the
   packet: the TV's traffic never leaves another way.
5. Other programs mark packets too (Tailscale uses `0x00ff0000`). Keeping to its own
   bits means wick never changes another program's marks, and they never change
   wick's.
