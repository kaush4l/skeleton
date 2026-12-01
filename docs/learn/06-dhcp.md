# Lesson 6: Getting an address (DHCP)

You will learn how a phone that has just joined the Wi-Fi gets its address, and
what a lease is. You will learn how the router chooses which addresses to lend, and
how a device can always get the same address. And you will see what else the router
tells a device with its address.

## The story

A new family moves onto your street. They have no house number yet, so they cannot
receive any letters. What do they do? They stand in the middle of the street and
call out: "Hello! We are new! May we have a number?"

Only one person on the street hands out numbers: the router. It keeps a list of
free numbers, the **pool**. It calls back: "You may have number 203." The family
says: "Yes please, we take 203." The router writes it down: "203 is lent to them,
for one hour." Then it adds a few useful things: "For letters far away, give them
to me at number 1. If you need to look up a name, ask me too."

Why only for an hour? Because families move away without saying goodbye. If a
phone leaves and never comes back, its number goes back into the pool after a
while, ready for someone else. A phone that stays simply asks again before the
hour is up, and usually gets the same number.

Some houses should never move: the printer, for example, so every computer can
always find it. You can write in the router's book: "the device with this birth
name (hardware address) always gets number 150". That is a fixed address.

## The real words

- The **address pool** (expert: **DHCP server**, Dynamic Host Configuration
  Protocol for IPv4, RFC 2131) hands each device a free address when it joins, for a
  while.
- The four calls are DISCOVER ("may I have a number?", sent to everyone, because the
  device has no address yet), OFFER ("you may have this one"), REQUEST ("I take it")
  and ACK ("it is yours"). Each call travels in a quick single note (**UDP**) to a
  numbered door (a **port**): devices send from door 68, and the server answers from
  door 67. Lesson 9 says more about doors.
- A **lease** is one address lent for a time, the **lease time**. A device renews at
  half its lease, and if its own server does not answer, asks any server at seven
  eighths.
- The **range** (expert: **dynamic range**) is the part of the network the pool lends
  from. It must leave out the network's first address, its last (broadcast) address
  and the router's own address.
- A **fixed address** (expert: **static lease**, DHCP reservation) ties one hardware
  address to one IP address, for ever.
- A **DHCP option** is something extra the pool tells a device with its address.
  Each has a number:
  - option 3, the gateway: the router to send far-away letters to;
  - option 6, the name servers;
  - option 15, the domain name;
  - option 42, the time servers;
  - options 66 and 67, which let a computer start over the network.
- A **suggested line** is a line another page writes into this page's form for you,
  like **Fixed address** on the Devices page. Nothing changes until you check the
  plan and apply it.

## A picture: four calls

```text
   phone (no address yet)                       router (address pool)
          |                                            |
          | DISCOVER  "may I have a number?"  -------> |   to everyone on
          |           from 0.0.0.0 port 68             |   the street
          |                                            |
          | <------  OFFER  "10.77.0.203, for 3600 s,  |
          |                  gateway 10.77.0.1,        |
          |                  name server 10.77.0.1"    |
          |                                            |
          | REQUEST  "I take 10.77.0.203"  ----------> |
          |                                            |
          | <------  ACK  "it is yours"                |   written in the
          |                                            |   lease file
   ... 1800 s later (half the lease): "may I keep it?" -> ACK again
```

DISCOVER goes to everyone on the street (a broadcast), and broadcasts never cross a
router. So every street needs its own pool: the guest street has a pool of its
own, and the home street's pool never hears guests.

## The router asks too

The router plays the other part as well. On its uplink it is a **DHCP client**: it
asked the hotel's DHCP server for an address, and got `192.168.10.212` for 3600 s.
With it came the next router (option 3, `192.168.8.1`) and a name server (option 6,
`192.168.8.1`). The **Uplink** page shows it: "Address got: automatic (DHCP), lent
for 3600 s". Some internet companies instead give you a fixed address to type in.

## How it really works on the board

New words first. **NetworkManager** is the program that runs the board's network
connections. Its **shared mode** means "this network shares my internet connection":
NetworkManager then lends addresses on it and shares the uplink's address (lesson
9). A **drop-in** is a small extra settings file put in a folder a program reads, so
nobody has to edit the program's main file.

On the board, NetworkManager runs the home network in shared mode, and starts a
program called **dnsmasq** for the bridge `br-wick`. That dnsmasq is the pool (and
also the name server, lesson 7). wick does not write NetworkManager's settings for
it; it writes small files into folders dnsmasq reads:

- The **shared folder** is the one folder NetworkManager hands to every dnsmasq it
  starts: `/etc/NetworkManager/dnsmasq-shared.d`. One wick file there, `wick.conf`,
  turns on two more folders.
- The **shared dnsmasq folders** are those two: `/etc/wick/dnsmasq/dhcp-hosts.d`
  (fixed addresses) and `/etc/wick/dnsmasq/hosts.d` (names). Each wick job writes
  exactly one file there, so no job can overwrite another's. dnsmasq reads new
  files in them by itself.
- A **no-pool drop-in** is one more file in the shared folder. Its line,
  `dhcp-ignore=tag:br-wick`, tells NetworkManager's dnsmasq to stop lending on one
  bridge (`tag:br-wick` names that bridge). The pool's own dnsmasq (wick's second
  **way**, the second program that can do this job) lends there instead.

NetworkManager 1.46, the board's version, chooses the range and the lease time
itself: `10.77.0.10` to `10.77.0.254`, for one hour. To choose them yourself, the
pool must move to its second way, a dnsmasq of its own, in one plan. Moving a job
from one way to another in one plan is called a **handover** (lesson 18).

## Try it in the lab

1. Open **Address pool** (<http://127.0.0.1:8199/c/address-pool>). **The pool now**
   says: **Home network** `10.77.0.1/24`, **Served on** `br-wick`, **Addresses lent**
   `10.77.0.10 to 10.77.0.254 (chosen by NetworkManager 1.46.0)`, **Lent for**
   `3600 s`, **Lent right now** `3`. Under **Fixed addresses**: the printer,
   `00:00:5e:00:53:01`, always gets `10.77.0.150`.
   <!-- lab: address-pool -->
2. Open **Devices** (<http://127.0.0.1:8199/c/devices>). The column **address lent
   until** shows when each lease ends, in UTC. The printer is "not seen now
   (address still lent)": its lease has not run out yet, so its number is still
   kept for it.
   <!-- lab: devices -->
3. Press **Fixed address** beside `pixel-9`. You land on the Address pool page,
   which says: One line was added to "Fixed addresses" below:
   `02:00:00:00:00:0d 10.77.0.203 pixel-9`. That is a suggested line.
4. Press **Check and show the plan**. Step 1, "Write the fixed addresses into wick's
   dnsmasq folder", is **low impact** and writes two lines into
   `/etc/wick/dnsmasq/dhcp-hosts.d/address-pool`:
   `00:00:5e:00:53:01,10.77.0.150,printer` and `02:00:00:00:00:0d,10.77.0.203,pixel-9`.
   Step 2 is **high impact**: it writes `wick.conf` (turning on the shared folders)
   and restarts the home network, because dnsmasq reads that file only when it
   starts. This happens once; after that, adding a fixed address is a quiet file
   write.
   <!-- lab: address-pool | fixed=00:00:5e:00:53:01 10.77.0.150 printer\n02:00:00:00:00:0d 10.77.0.203 pixel-9 -->
5. Go back and try to make the pool include the router: **First address to lend**
   `10.77.0.1`, **Last address to lend** `10.77.0.50`. Nothing is planned: "The pool
   must leave out the router's own address 10.77.0.1." A second problem explains
   that NetworkManager 1.46.0 chooses the range itself, and points to the dnsmasq
   way.
   <!-- lab: address-pool | first=10.77.0.1 | last=10.77.0.50 -->
6. Try a fixed address on the broadcast address: `00:00:5e:00:53:01 10.77.0.255
   printer`. Refused: "Fixed address 10.77.0.255 is not a free address inside the
   home network 10.77.0.1/24." Try the name `wpad` instead of `printer`: refused,
   because `wpad` "is a reserved name with a meaning of its own on a home network"
   (a device with that name could make browsers send their web traffic through it).
   <!-- lab: address-pool | fixed=00:00:5e:00:53:01 10.77.0.255 printer -->
   <!-- lab: address-pool | fixed=00:00:5e:00:53:01 10.77.0.150 wpad -->
7. Open **Advanced details** (a folded part of the form, which holds
   the settings most people never need) and type the DHCP option `br-wick ntp 10.77.0.5`. The
   plan writes `dhcp-option=tag:br-wick,option:ntp-server,10.77.0.5`, checks it with
   `dnsmasq --test` first, and only then writes the real file. Now try
   `br-wick router 192.168.8.1`: refused, "a device can only send to a gateway on its
   own network (RFC 2132, section 3.5)".
   <!-- lab: address-pool | options=br-wick ntp 10.77.0.5 -->
   <!-- lab: address-pool | options=br-wick router 192.168.8.1 -->

## Look at the code

The pool's range is checked in
[`packages/router/src/jobs/address_pool/mod.rs`](../../packages/router/src/jobs/address_pool/mod.rs).
First it finds the network's first and last address (the `ipv4_bounds` from
lesson 5), then:

```rust
    let usable = |a: u32| a > network && a < broadcast && a != router;
```

This is a tiny function without a name (Rust calls it a **closure**): "an address
`a` is usable if it is after the network address, before the broadcast address, and
not the router's". Addresses are compared as plain numbers (`u32`), which is what
they really are.

```rust
            } else if first <= router && router <= last {
                problems
                    .push(Problem::about("first", format!("The pool must leave out the router's own address {}.", Ipv4Addr::from(router))));
            } else if !usable(first) || !usable(last) {
                problems.push(Problem::about("first", "The pool cannot use the network's first or last address."));
            }
```

If the router's number lies between the first and the last, that is a **problem**,
written in plain words and attached to the setting it is about (`"first"`). A plan
with problems never runs. That sentence is exactly what the lab showed you.

The lease file's lines are described in
[`packages/router/src/programs/dnsmasq.rs`](../../packages/router/src/programs/dnsmasq.rs):

```text
//! 1796088963 02:00:00:00:00:0d 10.77.0.203 pixel-9 01:02:00:00:00:00:0d
//! <expires, seconds since 1970> <MAC> <address> <name or *> <client id or *>
```

One line per lease: when it ends (counted in seconds since 1 January 1970), the
hardware address, the address lent, and the name the device gave.

## What wick cannot do

- With NetworkManager before 1.52 (the board has 1.46), wick cannot change the range
  or the lease time in shared mode; it needs the dnsmasq way.
- IPv6 addresses are not lent here: lesson 11 explains how IPv6 devices make their
  own.
- Options by number (like 121 or 252) are refused on purpose: one line could send
  every browser through a stranger's proxy, or pull traffic out of a VPN.
- No relay: each pool serves only its own street.

## Quiz

1. Why does the phone's first call (DISCOVER) go to everyone?
2. A lease is 3600 seconds. After how many seconds does the phone first ask to keep
   its address?
3. Name two addresses the pool's range must never include.
4. What is the difference between an address in the range and a fixed address?
5. Why does the first fixed-address plan restart the home network, when later ones
   do not?

## For grown-ups

- DHCPv4: RFC 2131 (message exchange, section 3.1; ports 67 and 68, section 4.1;
  renewing at T1 = half and rebinding at T2 = seven eighths of the lease, section
  4.4.5). Options: RFC 2132 (router 3, section 3.5; DNS 6, section 3.8; domain 15,
  section 3.17; host name 12, section 3.14; NTP 42, section 8.3; lease time 51,
  section 9.2; TFTP server 66 and boot file 67, sections 9.4 and 9.5). Relay agents:
  RFC 1542, section 4. Classless static routes (option 121): RFC 3442, and
  TunnelVision, CVE-2024-3661.
- dnsmasq(8): `--dhcp-hostsdir`, `--hostsdir`, `--dhcp-ignore`, `--test`.
- In wick: `docs/manual/address-pool.md` (ways, the handover, every setting),
  `packages/router/src/programs/dnsmasq.rs` (the shared folders, architecture A24),
  and `docs/research/networking-sources.md` section 5.

## Answers

1. Because the phone has no address yet and does not know who the server is, so it
   asks everyone on the street (a broadcast).
2. After 1800 seconds: half the lease.
3. Any two of: the network's first address (`10.77.0.0`), its last, broadcast,
   address (`10.77.0.255`), and the router's own address (`10.77.0.1`).
4. An address from the range is lent to whoever asks and may change; a fixed address
   always goes to the one device with that hardware address.
5. The first plan writes `wick.conf`, which turns on the shared folders, and dnsmasq
   reads that file only when it starts. After that, a new fixed address is a new
   line in a folder dnsmasq already watches.
