# Lesson 9: Sharing one address

You will learn how a whole family of devices shares one internet address. You will
learn what doors (ports) are, and how the router remembers who asked for what. You
will see how a friend outside can reach one device at home (port forwarding), and
why that sometimes cannot work at all (double NAT).

## The story

Imagine a block of flats with one street address. The postman knows only the
block's address, never the flats inside. Someone in flat 7 posts a letter to the
bakery. The caretaker at the front desk crosses out "flat 7" and writes the block's
address as the sender. Then the caretaker notes in a notebook: "letter to the bakery
came from flat 7". When the bakery answers to the block's address, the caretaker looks in
the notebook and carries the answer up to flat 7.

The router is that caretaker. The internet gives your home one address; the router
lets every phone, laptop and console use it.

Now a friend outside wants to visit your game console. The friend can only knock
on the block's front door. So the caretaker puts up a sign: "visitors for door
8080, please go to the console". Visitors for door 8080 are walked to the console.
Everyone else is still turned away.

But what if your block stands inside a bigger block, with its own caretaker at the
gate? Then strangers knock on the big block's door, and its caretaker has no sign
for you. Your sign is never even seen. That is the lab's world: the router lives
behind a hotel's router.

## The real words

- A **door** (**port**) is a number from 1 to 65535 that says which program on a
  device a message is for. Web pages use door 443 (HTTPS) and 80 (HTTP), names use
  53 (DNS), SSH uses 22. Messages travel in one of two kinds of envelope: **TCP**
  (a conversation with every piece checked) or **UDP** (quick single notes).
- **Address sharing** (**NAT**, network address translation; here **NAPT** or
  **masquerade**) rewrites the sender of every packet leaving through the uplink to
  the uplink's address, and changes the door number when it must.
- The caretaker's notebook is the **connection table** (**conntrack table**): one
  line for each conversation passing the router, so replies find their way back.
  When it is full, new conversations are refused.
- A **rewriting rule** (**static SNAT**) makes one home network leave with an outside
  address you name, for owners whose provider gave them more than one.
- A **one-to-one address** (**1:1 NAT**) gives one home device a whole outside
  address, both ways.
- **Door forwarding** (**port forwarding**, **DNAT**, destination NAT) passes a knock
  on one of the router's doors from outside to one home device.
- The **DMZ device** (**DMZ host**) gets every knock no door takes. It then faces the
  whole internet unguarded.
- **Hairpin** (**NAT loopback**) lets a device at home use a forwarded door by the
  router's outside address, as a friend outside would.
- **Double NAT** is a router behind another router that already shares one address:
  the internet works, but knocks from outside never arrive. When the router in front
  belongs to the internet company and shares one address among many homes, it is
  called **carrier-grade NAT**, and its addresses come from `100.64.0.0/10`.
- The **door mark** is a sign door forwarding puts on an IPv6 conversation it lets
  in, so the gatekeeper knows to let it pass. (Expert: a bit of the connection's
  mark, `ct mark` `0x08000000`.) You meet it in Lesson 11.

## A picture: one conversation through the caretaker

```text
 home side                         router                       internet
 phone 10.77.0.203, door 51000 --> notebook line:            --> bakery 203.0.113.9:443
                                   10.77.0.203:51000 <->           sees the sender as
                                   192.168.10.212:51000            192.168.10.212:51000
 phone 10.77.0.203:51000  <------- the answer is written  <----- answer to
                                   back to the phone               192.168.10.212:51000

 the lab's extra layer:
 the internet --> hotel's router (one public address, its own notebook)
                  --> 192.168.10.212 (our router's uplink, a private address)
                      --> our router's notebook --> home devices
```

Every answer passes two caretakers on the way in. A stranger's knock reaches the
hotel's caretaker first, who has no line for it, and stops there.

## How it really works

New words first. The router's firewall program on Linux is **nftables**; its rules
are written as text, and `nft -c` checks a rules file without loading it. A
**hook** is a moment in a packet's trip through the router where rules run:
`prerouting` as it arrives, `postrouting` as it leaves. A **chain** is a list of
rules run at one hook. The **gatekeeper** is wick's job for the firewall. A **way**
is one program that can do a job. Lesson 10 says more about all of them.

- **Sharing** happens as a packet leaves (the `postrouting` hook). `masquerade` uses
  the uplink's address at that moment, so a new address from the provider needs no
  change. A rewriting rule (`snat to`) would always write one fixed address instead.
- **How long the notebook remembers.** RFC 5382 asks that a quiet TCP conversation
  be remembered for at least 2 hours 4 minutes (7440 s). RFC 4787 asks for at least 2
  minutes for UDP, and recommends 5. Linux's own numbers (TCP established: 5 days;
  UDP with answers: 120 s; UDP one way only: 30 s) live in
  `/proc/sys/net/netfilter/`. wick reads them and never sets them.
- **The packet-size fix** (**MSS clamping**; MSS is the maximum segment size, the
  largest piece of a TCP conversation). Sometimes the uplink carries smaller packets
  than the home network (PPPoE's 1492, a tunnel). Then the router tells each new TCP
  conversation the largest piece the route carries, so pages do not stall.
- **Doors** are rewritten as a packet arrives (the `prerouting` hook): a knock on the
  uplink for TCP 8080 gets the destination `10.77.0.50:80`. The rewritten packet then
  passes the gatekeeper's `forward` chain, which accepts what door forwarding
  rewrote (`ct status dnat`). A range keeps its numbers (`3074-3076` goes to
  `3074-3076`); a single door may change its number (`8080` to `80`).
- A door must point at a **fixed address** (Lesson 6): a device that borrows a
  different address next week would leave the door pointing at a stranger.
- **IPv6 is never shared**: every IPv6 device has its own address (Lesson 11).
- **No helpers.** IPsec and WireGuard (two kinds of private tunnel, Lesson 12) pass
  as they are. PPTP is an old kind of tunnel whose encryption is broken; a helper
  for it is not planned.

## Try it in the lab

1. Open **Address sharing** (<http://127.0.0.1:8199/c/address-sharing>). **Sharing
   now** says NetworkManager's shared mode shares `10.77.0.0/24`, in the table
   `table ip nm-shared-br-wick`, and that "The road to the internet leaves
   through: wlx020000000a90". Docker and Tailscale share their own networks too.
   <!-- lab: address-sharing -->
2. **How long a shared conversation is remembered** lists the standards (at least
   7440 s for TCP, RFC 5382; at least 120 s, 300 s recommended, for UDP, RFC 4787).
   In the lab the numbers say "unknown": the recording has no connection tracker.
   The page says so instead of guessing.
   <!-- lab: address-sharing -->
3. Under **Advanced details**, choose **Way: nftables: wick's own table**, turn on
   **Fix the packet size**, and press **Check and show the plan**. Read the steps:
   the old way keeps sharing meanwhile (low impact), then wick's table is checked
   with `nft -c`, then loaded (high impact). Find the two lines that matter:
   `... iifname "br-wick" oifname "wlx020000000a90" ip saddr 10.77.0.0/24 masquerade` and
   `... tcp option maxseg size set rt mtu`.
   <!-- lab: address-sharing | way=wick-table | fix_packet_size=on -->
4. Open **Door forwarding** (<http://127.0.0.1:8199/c/door-forwarding>). **Can the
   internet knock here?** says **no: double NAT**: "The uplink's address
   (192.168.10.212) is a private one, so another router ... stands in front of this
   one."
   <!-- lab: door-forwarding -->
5. In **Doors**, type `phone tcp 8080 10.77.0.203` and check. Refused: "10.77.0.203
   is not a fixed address yet. Give that device a fixed address on the Address pool
   page first".
   <!-- lab: door-forwarding | doors=phone tcp 8080 10.77.0.203 -->
6. Now type `printer tcp 8080 10.77.0.150:80` (the printer has a fixed address) and
   check. Refused again, for another reason: `table ip nm-shared-br-wick` "turns away
   every new connection into br-wick that did not start there", so no door could
   ever open. Its link opens the **Home network** page. That page leads you through
   three plans that take the home network out of NetworkManager's shared mode. In
   order:
   1. the **address pool** moves to a dnsmasq of its own;
   2. **address sharing** moves to wick's own table;
   3. the **home network** moves to its routed way.
   <!-- lab: door-forwarding | doors=printer tcp 8080 10.77.0.150:80 -->
7. Open **Usage** and find **Conversations through the router now**: "4 of at most
   262144 (the kernel's connection tracking table). When it is full, new
   conversations are refused." That is the caretaker's notebook, counted.
   <!-- lab: usage -->

## Look at the code

Every job that needs to know "is there another router in front?" asks the same
function, in
[`packages/router/src/address_plan.rs`](../../packages/router/src/address_plan.rs):

```rust
pub fn is_behind_another_nat(address: IpAddr) -> bool {
    is_private_v4(address) || is_shared_v4(address)
}
```

- It takes the uplink's address and answers `true` or `false` (a `bool`).
- `||` means "or": the answer is yes if the address is private (`10.x`, `172.16` to
  `172.31`, `192.168.x`) **or** shared by a carrier-grade NAT (`100.64.0.0/10`). The
  internet cannot knock on either kind.
- Door forwarding, the uplink, diagnostics and hosting all call this one function,
  so they can never disagree.

A door is one line in a firewall file. It is written in
[`packages/router/src/jobs/door_forwarding/nftables.rs`](../../packages/router/src/jobs/door_forwarding/nftables.rs):

```rust
        dstnat.rule(
            &format!("meta nfproto ipv4 iifname {uplink} {only}{knock} dnat ip to {target}"),
            &format!("door {}{for_whom}", door.name),
        );
```

- `dstnat` is the chain that runs as packets arrive.
- `format!` fills in the blanks: for the door `console tcp 8080 10.77.0.50:80` it
  makes `meta nfproto ipv4 iifname "wlx020000000a90" tcp dport 8080 dnat ip to
  10.77.0.50:80`, which reads: "an IPv4 packet that came in on the uplink, for TCP
  door 8080: send it to 10.77.0.50, door 80".
- `{only}` is empty for a door that is open to everyone, as here. For a door kept
  for chosen senders it becomes `ip saddr` and their addresses, so only their
  knocks are sent on; anyone else's knock stays a knock on the router itself.
- The second part is the rule's comment, `door console`, so anyone reading the
  running rules sees which door made it. `{for_whom}` adds `, only from` and the
  senders when the door has them.

Address sharing's own line, in
[`packages/router/src/jobs/address_sharing/wick_table.rs`](../../packages/router/src/jobs/address_sharing/wick_table.rs),
is just as short:

```rust
        &format!("meta nfproto ipv4 iifname {} oifname {uplink} ip saddr {} masquerade", nft_names(&s.networks), sources(s, seen)),
        "home devices share the uplink's address",
```

"An IPv4 packet that came in from the home networks, from one of their own
addresses, and goes out of the uplink: give it the uplink's address." The second
line is its comment. The sources are each home network's own (`10.77.0.0/24`)
and any network the owner put behind a home device with a road on the Road map;
a packet from any other source is not shared.

## What wick cannot do

- **Apps opening doors by themselves** (UPnP IGD, NAT-PMP, PCP): not planned.
  Anything on the home network, malware included, could open a door to itself with
  no password and nobody asked. Open the doors you need on the page, where you see
  them.
- **Port triggering**: not planned; it opens doors for whichever home device sent the
  trigger.
- **Behind double NAT, no door works**, on any router. The way in from far away is a
  tunnel (Lesson 12).
- On the board today, doors also need the home network out of NetworkManager's
  shared mode first (step 6 above).

## Quiz

1. Your phone and your laptop both visit the same website at the same time. How does
   the router know which answer belongs to which?
2. Why must a door point at a fixed address?
3. The uplink's address is `100.71.20.5`. Can a friend outside reach a door on your
   router? Why?
4. What is the difference between a door and the DMZ device?
5. A quiet game connection over UDP drops after 30 seconds of silence. Which rule is
   the router breaking, and how long should it remember?

## For grown-ups

- Traditional NAT and NAPT: RFC 3022, section 2 (2.1 Overview of Basic NAT, 2.2
  Overview of NAPT). Terms (static address assignment, 1:1): RFC 2663, section 3.1.1.
- NAT behaviour: RFC 4787 (UDP), section 4.3 REQ-5 (mapping timer at least 2 minutes,
  5 recommended) and section 6 REQ-9 (hairpinning); RFC 5382 (TCP), section 5 REQ-5
  (established idle timeout at least 2 h 4 min) and section 7.2 REQ-8 (hairpinning
  for TCP).
- Private ranges: RFC 1918, section 3. Shared address space for carrier-grade NAT
  (`100.64.0.0/10`): RFC 6598. Carrier-grade NAT requirements: RFC 6888.
- Port numbers: the IANA Service Name and Transport Protocol Port Number Registry
  (RFC 6335).
- Linux: nftables `nat` hooks (`prerouting` dstnat, `postrouting` srcnat), conntrack
  timeouts in Documentation/networking/nf_conntrack-sysctl.rst.
- Manual chapters: `docs/manual/address-sharing.md`, `docs/manual/door-forwarding.md`;
  research notes: `docs/research/networking-sources.md`, section 10.

## Answers

1. From its notebook (the connection table): each conversation has its own line, with
   the inside address and door and the outside door it was given. Replies are matched
   to their line and rewritten back.
2. Devices usually borrow addresses for a while (Lesson 6). If the device later gets
   another address, a door to the old one would lead a stranger to whichever device
   has it now.
3. No. `100.71.20.5` is inside `100.64.0.0/10`, the shared address space of
   carrier-grade NAT: another router in front shares one address, so knocks from
   outside stop there (double NAT). Use a tunnel instead.
4. A door passes knocks on one door number to one device. The DMZ device gets every
   knock that no door takes, so it faces the whole internet with no gatekeeper.
5. RFC 4787 REQ-5: a UDP mapping must last at least 2 minutes (120 s), and 5 minutes
   (300 s) is recommended.
