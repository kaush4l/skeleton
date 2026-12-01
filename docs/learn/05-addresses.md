# Lesson 5: Addresses

You will learn: the two kinds of address every device has (a hardware address and
an IP address), how an IPv4 address is written, which addresses are private, what a
subnet, a mask and a broadcast address are, and why two networks on one router must
never share addresses.

## The story

Every device has two addresses, a bit like a person.

The first is like a name you were born with: a **hardware address**, burnt into the
network card at the factory. It is unique in the world (mostly), but it only helps
on your own street: the post office in another town has no idea where "the laptop
born as 00:00:5e:00:53:01" lives.

The second is like a house number: an **IP address**. It says where the device is
on the map, so letters can find it from anywhere. When a device moves to another
network (from home to school), it gets a new house number there, but keeps its
birth name.

House numbers come in streets. Every house on a street shares the start of its
number, like `10.77.0.something`. That shared start is the street's name, and the
last part says which house. The router lives on the street too, usually at number
1, at the end where the road out begins.

Some streets are **private**. Millions of homes use the very same private street
names, like `192.168.1.x` or `10.x.x.x`, and that is fine, because those numbers
never travel on the internet: the router translates them on the way out (lesson 9).
It is like every block of flats having a "flat 7": inside the block, "flat 7" is
clear; outside, nobody uses it.

## The real words

- A **MAC address** (hardware address) is 6 bytes, written in hex: `02:00:00:00:00:0d`.
  If the second-lowest bit of the first byte is 1, the address was made up rather
  than given by the maker (expert: **locally administered**). Phones do this on
  purpose, a new one for each Wi-Fi, so they are harder to follow from place to
  place; wick marks those **private**. If the lowest bit of the first byte is 1, it
  is a group address (multicast or broadcast), never one device.
- An **IPv4 address** is 32 bits (4 bytes), written as four numbers from 0 to 255
  with dots: `10.77.0.203`.
- A **subnet** (the street) is a block of addresses that share their first bits.
  It is written with a slash and the number of shared bits (expert: **prefix
  length**, **CIDR** notation): `10.77.0.0/24` means "the first 24 bits are the
  street's name; the last 8 bits number the houses". 8 bits give 256 numbers.
- The **mask** (expert: **subnet mask**) says the same thing as the slash, as an
  address: /24 is `255.255.255.0`, all 1s for the street part and all 0s for the
  house part.
- The first address of a subnet is the street itself (the **network address**,
  `10.77.0.0`); the last is the **broadcast** address (`10.77.0.255`), which means
  "everyone on this street". Neither may be given to a device. So a /24 has 256 - 2
  = 254 house numbers: the router and 253 more.
- A **private address** is one from the three blocks set aside for private networks
  (expert: **RFC 1918**): `10.0.0.0/8`, `172.16.0.0/12` and `192.168.0.0/16`. They
  are never used on the public internet.
- Some other blocks are special too: `100.64.0.0/10` is shared by internet companies
  for their own address sharing and by Tailscale (expert: **shared address space**,
  RFC 6598); `127.0.0.0/8` is the device talking to itself (**loopback**);
  `169.254.0.0/16` is **link-local**, never routed.
- The **home network** is the private network behind the router. On the board it is
  `10.77.0.0/24`, with the router at `10.77.0.1`.
- An **other home network** is a second (third...) street at home, with its own
  bridge, addresses and address pool: a guest street, a street for cameras. On the
  page they are listed under **Other networks**, like `guest 10.78.0.1/24`. Each one
  the home network job makes is an **other network** of the router (a bridge
  `br-<name>`).
- The **address plan** is the router's list of every block it already uses (home,
  uplink, Docker's containers, Tailscale, tunnels). Every job asks it before it
  claims a new block, because two networks must never overlap.
- A **routed home network** is the home bridge with its address and nothing of
  NetworkManager's sharing on top (lesson 9 explains why that matters for doors).

## A picture: one street, bit by bit

```text
  10.77.0.203/24

  10       .77       .0        .203
  00001010  01001101  00000000  11001011
  |<------ 24 bits: the street ------>|<- 8 bits: the house ->|

  mask /24 = 11111111.11111111.11111111.00000000 = 255.255.255.0

  first address  10.77.0.0     the street itself (network)
  router         10.77.0.1
  houses         10.77.0.2 ... 10.77.0.254
  last address   10.77.0.255   everyone (broadcast)
```

A shorter slash means a bigger street. The hotel's network is `192.168.8.0/22`: 22
bits for the street, 10 for houses, so 1024 addresses, from `192.168.8.0` to
`192.168.11.255`. The board's uplink address, `192.168.10.212`, is one of them.

## Try it in the lab

1. Open **Home network** (<http://127.0.0.1:8199/c/home-network>). In **The home
   network now**: **Router's address** `10.77.0.1`, **Network** `10.77.0.0/24`,
   **Room for** `253 devices`. That is 256 - 2 (network and broadcast) - 1 (the
   router).
   <!-- lab: home-network -->
2. Scroll to **Other networks on this router**. The address plan lists every block in
   use: `100.64.0.10/32` (Tailscale), three Docker bridges (`172.17.0.0/16`,
   `172.18.0.0/16`, `172.19.0.0/16`) and `192.168.8.0/22` (the uplink). It says: "No
   home network may share a single address with any of these, nor with
   100.64.0.0/10 (Tailscale and carrier-grade NAT)."
   <!-- lab: home-network -->
3. In the form, change **Router address and network size** to `192.168.9.1/24` and
   press **Check and show the plan**. Nothing is planned. The problem says
   "192.168.9.0/24 (the home network) overlaps 192.168.8.0/22 used by the uplink
   (wlx020000000a90). Two networks cannot share addresses; choose another range."
   Can you see why? `192.168.9.x` is inside `192.168.8.0` to `192.168.11.255`. A
   second problem comes with it: "The address pool gives fixed addresses outside
   192.168.9.0/24: 10.77.0.150". The printer's fixed address would be left outside
   the new network. You will see that second problem in the next two steps too.
   <!-- lab: home-network | address=192.168.9.1/24 -->
4. Try `100.64.5.1/24`. Two problems about the address itself: it "is not a private
   address", and it overlaps the shared address space "which Tailscale also uses for
   its devices". (And the printer's problem again: three in all.)
   <!-- lab: home-network | address=100.64.5.1/24 -->
5. Try `8.8.8.1/24`: "8.8.8.1 is not a private address. A home network uses
   10.0.0.0/8, 172.16.0.0/12 or 192.168.0.0/16 (RFC 1918), so it never hides a real
   place on the internet." (And the printer's problem: two in all.)
   <!-- lab: home-network | address=8.8.8.1/24 -->
6. Now leave the main address alone and add an other home network: under **Other
   networks** type `guest 10.78.0.1/24`. The plan's step is "Make the network guest
   on br-guest with the router at 10.78.0.1/24", and **You will notice** says "A new
   network br-guest (10.78.0.0/24) appears, with nothing in it yet". Then try
   `guest 10.77.0.129/25`: refused, because "guest (10.77.0.128/25) overlaps the
   main home network 10.77.0.0/24".
   <!-- lab: home-network | networks=guest 10.78.0.1/24 -->
   <!-- lab: home-network | networks=guest 10.77.0.129/25 -->
7. Open **Devices** (<http://127.0.0.1:8199/c/devices>). The phone `pixel-9` has the
   hardware address `02:00:00:00:00:0d` with a **private** badge: its first byte,
   `02`, is `00000010` in bits, and that second-lowest bit is on.
   <!-- lab: devices -->
8. Open **Road map** (<http://127.0.0.1:8199/c/road-map>) and look at **Table
   local**: `10.77.0.1` is marked `local` (the router's own) and `10.77.0.255` is
   marked `broadcast`.
   <!-- lab: road-map -->

## Look at the code

The test for a made-up hardware address is one line, in
[`packages/router/src/net.rs`](../../packages/router/src/net.rs):

```rust
/// A made-up ("locally administered") address, as phones use for privacy.
pub fn is_private_mac(mac: [u8; 6]) -> bool {
    mac[0] & 0b0000_0010 != 0
}
```

- `mac: [u8; 6]` is the six bytes of the address; `mac[0]` is the first one.
- `0b0000_0010` is a byte written in bits (`0b` means "bits follow"): only the
  second-lowest bit is on.
- `&` keeps only the bits that are on in both. If the answer is not 0 (`!= 0`), that
  bit was on: the address is made up.

The first and last address of a street are worked out in the same file:

```rust
    pub fn ipv4_bounds(&self) -> Option<(u32, u32)> {
        let IpAddr::V4(a) = self.address else { return None };
        let host = 32 - u32::from(self.prefix);
        let mask = if host == 32 { 0 } else { u32::MAX << host };
        let first = u32::from(a) & mask;
        Some((first, first | !mask))
    }
```

- `host` is how many bits number the houses: 32 - 24 = 8 for a /24.
- `u32::MAX` is 32 bits all on. `<< host` slides them 8 places left, so the last 8
  become 0: that is the mask, `255.255.255.0`.
- `first = address & mask` keeps the street bits and clears the house bits: the
  network address.
- `first | !mask` turns all the house bits on (`!` flips every bit, `|` keeps any
  bit that is on in either): the broadcast address.

And the overlap check every job calls, in
[`packages/router/src/address_plan.rs`](../../packages/router/src/address_plan.rs):

```rust
/// Do two blocks share any address? Never across families.
pub fn overlaps(a: &Cidr, b: &Cidr) -> bool {
    let (a, b) = (network(*a), network(*b));
    if a.address.is_ipv4() != b.address.is_ipv4() {
        return false;
    }
    let (wide, narrow) = if a.prefix <= b.prefix { (a, b) } else { (b, a) };
    wide.contains(narrow.address)
}
```

Two streets overlap exactly when the bigger one (the shorter slash, `wide`) holds
the smaller one's first address. An IPv4 block and an IPv6 block never overlap. The
same file lists the private ranges:

```rust
pub const PRIVATE_V4: &[&str] = &["10.0.0.0/8", "172.16.0.0/12", "192.168.0.0/16"];
```

## What wick cannot do

- A home network smaller than /30 or wider than the "Widest home network" parameter
  (/16 unless changed) is refused.
- Joining a plain (untagged) cable port into a network is not written yet; a cable
  port joins as a VLAN port (lesson 3).
- Bonding two cables into one link is not planned: the board has too few ports.

## Quiz

1. How many bytes is a MAC address, and how many is an IPv4 address?
2. In `10.77.0.0/24`, which address is the broadcast address, and how many devices
   besides the router fit?
3. Is `172.20.5.9` a private address? Is `172.40.5.9`?
4. Why does the lab refuse `192.168.9.1/24` as the home network?
5. The phone's hardware address starts with `02`. What does that tell you?

## For grown-ups

- IPv4 addresses: RFC 791, section 2.3. CIDR prefix notation: RFC 4632, section 3.1.
  Private address space: RFC 1918, section 3. Shared address space: RFC 6598.
  Special-purpose blocks: RFC 6890 (IANA registry). Link-local: RFC 3927. Broadcast
  and directed broadcast: RFC 919, RFC 922. Documentation blocks (`192.0.2.0/24`
  and others): RFC 5737.
- MAC addresses and the U/L and I/G bits: IEEE Std 802-2014, clause 8; explained in
  RFC 7042, section 2.1 (and its documentation range `00:00:5e:00:53:xx`, section
  2.1.2, used in the lab's recordings).
- In wick: `packages/router/src/net.rs` (`Cidr`, MAC readers),
  `packages/router/src/address_plan.rs` (the address plan, standard N-04), and
  `docs/manual/home-network.md` ("How it really works", settings "Router address
  and network size" and "Other networks"). Research: `docs/research/networking-sources.md`
  section 1.

## Answers

1. 6 bytes (48 bits); 4 bytes (32 bits).
2. `10.77.0.255`; 253 devices (254 house numbers, one of them the router's).
3. Yes: `172.16.0.0/12` runs from `172.16.0.0` to `172.31.255.255`. `172.40.5.9` is
   not private.
4. `192.168.9.0/24` lies inside the uplink's network `192.168.8.0/22` (which runs to
   `192.168.11.255`), and two networks on one router may never share an address.
5. The second-lowest bit of the first byte is on: the phone made the address up (a
   private address), so it may show a new one on another network.
