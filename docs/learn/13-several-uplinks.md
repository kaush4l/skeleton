# Lesson 13: More than one uplink

You will learn: how a router uses two roads to the internet, the difference between
keeping a spare and sharing, why a conversation must never be split between roads,
how the router finds out that a road is dead, and why answers must go home the way
they came.

## The story

Imagine a village on an island with two ways to the mainland: a big bridge and a
small ferry. Most days everybody uses the bridge, because it is quicker. The ferry
waits. If the bridge is closed, everybody takes the ferry, and nobody has to be told
twice. That is keeping a **spare**.

On busy days the village could also **share**: some families take the bridge, others
the ferry, so neither gets crowded. But there is one rule. A family that starts a
trip on the bridge comes back on the bridge. If you sent half of a family's
suitcases by bridge and half by ferry, they would arrive in the wrong order, at the
wrong pier, and nobody would know whose bag is whose.

There is one more trap. The village can see whether the bridge is still *standing*.
But the bridge can stand while the road on the other side is flooded. So every few
seconds a scout walks across and comes back to say "the road beyond is fine". After
three scouts in a row do not come back, the village stops using that bridge.

A router with two uplinks (say, a cable from the internet company and a phone over
USB) works exactly like that village.

## The real words

- **Load balancing** (expert: **multi-WAN**) spreads traffic over several uplinks,
  and stops using one that fails.
- **Failover** keeps one uplink as a spare: everything goes the first way; if that
  road disappears, everything moves to the next.
- A road's **cost** (expert: **route metric**) is a number on each road to the
  internet. Between two roads to the same place, the cheaper one is used. Failover is
  just "give the preferred uplink the lowest cost".
- A **conversation** (expert: **flow**) is all the packets of one exchange: one
  video, one download, one web page. Each conversation stays on one road.
- The **shared road** (expert: **weighted multipath route**, **ECMP**) is one road
  over several uplinks; each new conversation goes one way, by weight, and stays
  there (expert: sharing **per flow**, never packet by packet).
- **Make before break**: a second uplink carries the internet while the first is
  changed, so nothing drops.
- **Health checks** are repeated small tests that say whether a link or a service
  is up. A check can be bound to one uplink, so it tests that road and no other.
- The **road back** (expert: **source-based policy routing**) is an uplink's own
  road map and road rule, so replies from its address leave through it.
- The **arrival mark** (expert: **per-WAN connection mark**, `ct mark`) is the number
  of the uplink a conversation arrived by, kept with the conversation so its replies
  leave the same way.
- The **internet check** (expert: **connectivity probe**, HTTP 204) is one request
  through one uplink that tells "works", "a sign-in page is in the way" or "no
  answer". It is off until the owner turns it on.
- A **sign-in page** (expert: **captive portal**) is a page a hotel or café puts in
  front of the internet until someone accepts it.

## A picture

```text
                      the internet
                  /                   \
      uplink 1: cable              uplink 2: phone over USB
      cost 100                     cost 200
                  \                   /
                   +---- the router ---+
                             |
                        home network

  Failover:  everything takes cost 100; cost 200 waits as the spare.
  Sharing:   one more road, cost 50, over BOTH uplinks:
             conversation A -> cable, conversation B -> phone,
             conversation C -> cable ...  each stays on its road.
  Never:     packet 1 -> cable, packet 2 -> phone  (that scrambles everything)
```

## How it really works

- Each uplink brings its own road to the internet (a default route) with a cost.
  The Linux kernel uses the one with the lowest cost. When a link goes down (the
  cable is pulled), the kernel removes its road at once and the next cheapest
  carries everything. wick gives the first uplink cost 100 and each next one 100 more
  (the parameters `first_uplink_cost` and `uplink_cost_step`), for IPv4 and IPv6
  alike.
- **The kernel never tests the road beyond.** An uplink whose link is up but whose
  internet is dead keeps its road. That is what health checks are for: a ping check
  bound to an uplink (`hotel ping 192.168.8.1 via wlx020000000a90`) writes its
  verdict to `/var/lib/wick/health/state.json`. When every bound check that has a
  verdict says "down", load balancing takes that uplink out: the next plan puts it
  after the uplinks that work.
- **Sharing** adds one more road, cheaper than all (cost 50 by default), with several
  next routers and a weight each. The kernel picks a next router for each new
  conversation by mixing up its addresses (a hash); with
  `net.ipv4.fib_multipath_hash_policy=1` it mixes in the doors (ports) too, so even
  conversations between the same two machines spread. Sharing is IPv4 only.
- **Roads back.** With two or more uplinks listed, each gets a road map of its own
  holding only its road out (table 201 for the first, 202 for the next) and a road
  rule "from this uplink's address, use its table" (rule 9001, 9002...). Without it,
  a reply to a knock that came in through the spare would leave by the cheaper road
  with the spare's address, and the first provider would drop it.
- **Arrival marks.** A device's reply still carries the device's own address while
  the router routes it, so the source rule cannot see it. So each new conversation
  that arrives through a listed uplink gets that uplink's number in its connection
  mark, in the bits `0xf0000000` (`0x10000000` for the first uplink, `0x20000000` for
  the second), and a road rule per uplink sends packets carrying it out the same
  way. These rules start at 9009, after the eight source rules.
- **The internet check** asks `http://connectivitycheck.gstatic.com/generate_204`
  through one uplink. The right answer is `204 No Content`. A redirect or any other
  answer means a sign-in page is in the way; no answer means no internet. It is plain
  HTTP, follows no redirect, and is bound to the uplink's interface.

## Try it in the lab

1. Open the **Load balancing** page (<http://127.0.0.1:8199/c/load-balancing>). The
   table **The uplinks** lists three: `wlx020000000a90` ("Wi-Fi, connected", road
   "via 192.168.8.1, cost 100"), `end0` and `enx020000000e70` (both "cable,
   unavailable", road "none now"). Below it: "Carrying the traffic now:
   wlx020000000a90." The board has only one working uplink, the hotel's Wi-Fi.
   <!-- lab: load-balancing -->
2. Read **How traffic is spread**: "Failover: the uplink with the lowest cost carries
   everything; the others wait as spares." It also says the kernel drops an
   uplink's road "only when its link goes down", and "Roads back: none."
   <!-- lab: load-balancing -->
3. In **Uplinks, preferred first** type `wlx020000000a90` and press **Check and show
   the plan**. Step 1 is "Make wlx020000000a90 uplink number 1 (cost 100, IPv4 and
   IPv6)", high impact. The command is
   `nmcli connection modify guest-a9000 ipv4.route-metric 100 ipv6.route-metric 100`,
   then `nmcli device reapply wlx020000000a90`. The undo puts both costs back to
   `''` (NetworkManager's own choice).
   <!-- lab: load-balancing | uplinks=wlx020000000a90 -->
4. Add `enx020000000e70` as a second line and check again. The plan is refused:
   "enx020000000e70 has no NetworkManager profile yet (a cable port gets one when a
   cable is first plugged in), so its cost cannot be set." The router never guesses.
   <!-- lab: load-balancing | uplinks=wlx020000000a90\nenx020000000e70 -->
5. Open **Health checks** (<http://127.0.0.1:8199/c/health-checks>): "No checks yet."
   It also says "A check is down after 3 failed tests in a row, and up again after 2
   passed tests in a row" and "Tests run every 10 s and wait 4 s for an answer." In
   **Checks** type `hotel ping 192.168.8.1 via wlx020000000a90` and check the plan:
   "Arm 1 health check(s) for wickd's health tick", high impact, which writes
   `/var/lib/wick/health/checks.json`. Load balancing reads the results of exactly
   such a check.
   <!-- lab: health-checks -->
   <!-- lab: health-checks | checks=hotel ping 192.168.8.1 via wlx020000000a90 -->
6. Open **Uplink**. "Is the internet reachable? not checked." It explains: turn on
   "Check the internet" and the router would ask
   `http://connectivitycheck.gstatic.com/generate_204` once through the uplink each
   time the page is looked at. Turn it on and check the plan: "nothing to run".
   Nothing on the machine changes; only the setting is saved.
   <!-- lab: uplink -->
   <!-- lab: uplink | check_internet=on -->

## Look at the code

How each uplink's cost is worked out, in
[`packages/router/src/jobs/load_balancing/mod.rs`](../../packages/router/src/jobs/load_balancing/mod.rs):

```rust
pub fn cost(s: &Settings, place: usize) -> i64 {
    s.tuning.get(&FIRST_COST) + i64::try_from(place).unwrap_or(0) * s.tuning.get(&COST_STEP)
}
```

- `place` is the uplink's place in your list: 0 for the first, 1 for the second.
- `s.tuning.get(&FIRST_COST)` reads the first uplink's cost (100 unless you change
  it); `COST_STEP` is the step (100). So the first costs 100 + 0 × 100 = 100, the
  second 100 + 1 × 100 = 200. The cheapest road wins, so the first is preferred.

And how an uplink with a dead internet is moved to the back of the line, in the same
file:

```rust
pub fn working_order<'a>(s: &'a Settings, seen: &Seen) -> Vec<&'a Member> {
    let dead = |m: &Member| seen.uplinks.iter().any(|u| u.interface == m.interface.as_str() && u.upstream_dead());
    let (alive, down): (Vec<&Member>, Vec<&Member>) = s.uplinks.iter().partition(|m| !dead(m));
    if alive.is_empty() {
        return s.uplinks.iter().collect();
    }
    alive.into_iter().chain(down).collect()
}
```

- `dead` is a little question: "do the health checks say this uplink's internet is
  dead?"
- `partition` sorts your list into two piles: the ones that work (`alive`) and the
  dead ones (`down`), each pile keeping your order.
- If every uplink is dead, moving them around helps nobody, so your own order
  stands.
- Otherwise the working ones come first, then the dead ones: `alive` `chain` `down`.
  The dead uplink is still there as a last spare; it is simply not first any more.

## What wick cannot do

- It does not move off a dead uplink by itself. The health checks notice, the page
  says "taken out" and why, and the **next plan** (yours, or an agent's that you
  approve) moves it. Doing it with nobody there (a watchdog) is designed but waits
  for the owner's decision (architecture O19).
- TCP, web and name checks cannot be bound to one uplink: that needs a system call
  the Rust standard library does not offer without `unsafe` code. Only ping checks
  take `via`. HTTPS is not tested.
- Sharing is IPv4 only; IPv6 fails over in the same order but is not shared.
- When a provider gives an uplink a new address, its road back needs a new plan.

## Quiz

1. What is the difference between failover and sharing?
2. Why must one conversation never be split over two uplinks, packet by packet?
3. A cable uplink's light is on, but the internet company's network beyond it is
   broken. Does the kernel notice? What does?
4. With the default parameters, what costs do the first and second uplinks get?
5. A hotel's internet check gets a redirect to a page instead of `204`. What does
   that mean?

## For grown-ups

- Per-flow next-hop choice and why per-packet spraying hurts TCP (reordering,
  different path MTUs): RFC 2991, "Multipath Issues in Unicast and Multicast
  Next-Hop Selection", section 2; hash-threshold analysis: RFC 2992.
- The kernel's multipath hash: Linux `Documentation/networking/ip-sysctl.rst`,
  `fib_multipath_hash_policy` (0: layer 3, 1: layer 4).
- Hysteresis for up/down verdicts: `core/src/health.rs`; the routing world's formal
  version is BFD, RFC 5880. OpenWrt's mwan3 (members, metrics, weights, per-WAN
  tables and connection marks) is the model this job follows; its defaults are in
  `docs/research/networking-sources.md`, section 13.
- `204 No Content`: RFC 9110, section 15.3.5. Captive portals: RFC 8952
  (architecture), RFC 8910 (DHCP option 114 naming the portal), RFC 8908 (the
  portal's API).
- The chapters: `docs/manual/load-balancing.md`, `docs/manual/health-checks.md`,
  and "Make before break" in `docs/manual/uplink.md`.

## Answers

1. Failover keeps the other uplinks waiting as spares and uses only the cheapest one;
   sharing spreads new conversations over every listed uplink, by weight.
2. Each uplink has its own outside address, so the far end would see one
   conversation arrive from two addresses; and the two roads have different delays,
   so packets would arrive out of order. Conversations break.
3. No: the kernel only removes a road when its link goes down. A health check bound
   to that uplink notices, after 3 failed tests in a row by default.
4. 100 and 200 (100, then 100 more for each next uplink).
5. A sign-in page (captive portal) is in the way: someone must accept it before the
   internet works.
