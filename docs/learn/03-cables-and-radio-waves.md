# Lesson 3: Cables and radio waves

You will learn: how bits travel down a cable or through the air, what a port is,
how a switch and a bridge join devices into one network, why cable loops are
dangerous, how VLAN labels let one cable carry several networks, and the different
roads a router can use to reach the internet.

## The story

Bits need a road. Lesson 2 said the road can be electricity, light or radio waves.
Here are the two roads every home has.

The first is a **cable**. Inside a network cable are eight thin copper wires,
twisted in pairs. The sender changes the electricity on the wires very fast, and
the receiver at the other end reads the changes as bits. A cable is private (only
the two ends hear it), steady and fast. But it has to be plugged in.

The second is **radio waves**: invisible waves, like light that our eyes cannot
see. A radio sends by making the wave wiggle in patterns. Anyone nearby with a
radio can hear it, which is why Wi-Fi needs passwords and locks (lesson 4).
Radio needs no plug, but walls and distance make it weaker, and neighbours share
the same air.

Now picture a hall with many doors along one wall. Each door is a **port**: a
place where one cable plugs in. A box with many ports, which passes each message
only to the port where the right device is, is a **switch**. Inside the router,
wick joins its Wi-Fi radio and its cable ports into one software switch, called a
**bridge**. Then a laptop on Wi-Fi and a printer on a cable are on the same street,
as if they were plugged into the same box.

## The real words

- A **port** (expert: **network interface**, here an Ethernet port) is where one
  cable plugs in. Linux gives every interface a name: the board's cable ports are
  `end0` and a USB one, `enx020000000e70`; its Wi-Fi radios are `wlp3s0` (the home
  Wi-Fi) and `wlx020000000a90` (a second, USB radio).
- **Ethernet** is the rule book for cables (IEEE 802.3). Every Ethernet frame
  carries the hardware addresses of the sender and the receiver.
- A **switch** passes each frame only to the port the receiver is behind. It learns
  this by watching which hardware address sends from which port.
- A **bridge** (expert: **Linux bridge**, a learning bridge) is a switch inside the
  router, made of software. The home network's bridge on the board is `br-wick`.
  The router's own address lives on the bridge, never on one port.
- **Spanning tree** (expert: **STP**, the Spanning Tree Protocol) protects against
  cable loops. If someone plugs switch A into switch B and back again, frames could
  run round the loop for ever. Spanning tree switches one path off. The price: with
  it on, a port waits about 30 seconds (2 x 15 s) before it carries anything.
- A **VLAN** (expert: **IEEE 802.1Q virtual LAN**) is a label with a number, put on
  every frame of one network, so one cable can carry several networks and keep them
  apart. The label is four bytes inside the frame; the number is 1 to 4094 (0 means
  "priority only, no network", 4095 is reserved).
- A **VLAN port** is the router's end of such a labelled road: frames tagged with
  one number on one cable port, joined to one home network.
- The **uplink** (expert: **WAN**) is the router's own road to the internet. It can
  be one of four kinds, below.

## The four roads to the internet

1. **A cable** from the internet company's box into an Ethernet port. The steadiest
   road.
2. A **login on the cable** (expert: **PPPoE**, PPP over Ethernet). On many DSL and
   fibre lines the router must log in with a name and a password from the internet
   company before anything passes. The login takes 8 bytes of every packet, so the
   largest packet is 1492 bytes instead of 1500.
3. A **phone over USB** (expert: **USB tethering**). A phone sharing its internet
   through a USB cable looks to the router like one more Ethernet port.
4. **Someone else's Wi-Fi** (expert: Wi-Fi **client**, or station). In a hotel the
   router joins the hotel's Wi-Fi, just like a phone would, and shares it with
   every device at home. It needs a second radio, because the first one runs the
   home Wi-Fi. The lab's board does exactly this.

Two more words belong to the cable roads:

- A **provider VLAN** is a VLAN number some internet companies want on every frame
  (7, 10, 101...). The uplink then runs on a labelled interface, like `end0.7`.
- A **borrowed hardware address** (expert: **MAC clone**): some internet companies
  remember the hardware address of the first device they saw, and serve only that
  one. The router can show them another device's address instead.

## A picture: the board's ports

```text
                  the hotel's Wi-Fi "Hotel-Guest"
                              ^
                              | radio (the uplink)
                     wlx020000000a90  (USB Wi-Fi radio)
  +-------------------------------------------------------------+
  |  the router                                                 |
  |                                                             |
  |   bridge br-wick (10.77.0.1)  <-- the home network          |
  |      |                                                      |
  |      +-- wlp3s0  (Wi-Fi radio, the access point "Wick")     |
  |                                                             |
  |   end0             enx020000000e70    (cable ports: no      |
  |                                        cable plugged in)    |
  +-------------------------------------------------------------+

  a VLAN on a cable:  router end0 ====[ 20 | 30 | 20 | 30 ]==== managed switch
                      one cable, frames labelled 20 (cameras) and 30 (home)
```

## Try it in the lab

1. Open **Uplink** (<http://127.0.0.1:8199/c/uplink>). Under **How this job is
   done** you see the three ways a router can be connected: **Cable (NetworkManager
   Ethernet profile)** (available), **Login on the cable (PPPoE, NetworkManager)**
   (available) and **Someone else's Wi-Fi (NetworkManager Wi-Fi client)**, which is
   **in use**. Each says what it costs: "it is slower and less steady than a cable,
   often behind a sign-in page and someone else's address sharing".
   <!-- lab: uplink -->
2. In **The road to the internet now**: **Through** `wlx020000000a90 (Wi-Fi)`,
   **Wi-Fi network** `Hotel-Guest`, **Signal** `-63 dBm` (lesson 4 explains the
   number).
   <!-- lab: uplink -->
3. Find **The port** card. It says this way has no port settings: the borrowed
   hardware address, the largest packet and the provider's VLAN belong to the cable
   and PPPoE ways. And: "No phone is sharing its internet over USB. Plug one in and
   turn on its USB tethering: it appears here as one more port."
   <!-- lab: uplink -->
4. Open **Home network** (<http://127.0.0.1:8199/c/home-network>). In **The home
   network now**: **Bridge** `br-wick`, **Cable loop protection** (spanning tree)
   `on`. In **What is joined into it**: `wlp3s0`, a **Wi-Fi access point**, state
   `UP`. Under **VLAN ports** it says the cable ports are `end0` and
   `enx020000000e70`, both "unavailable" (no cable), and "The router has no switch
   chip of its own: VLANs ride on a cable port to a switch that tags the same
   numbers."
   <!-- lab: home-network -->
5. Try a VLAN port. In the form, under **VLAN ports**, type `20 end0 home` and press
   **Check and show the plan**. The plan's step is "Join VLAN 20 on end0 to br-wick"
   (high impact), and **You will notice** says: "Frames tagged 20 on end0 join
   br-wick as soon as a cable is there; untagged frames on end0 are not changed. The
   switch must tag the same number." The command makes a profile `wick-vlan-20` with
   the interface `vlan20`, and the undo deletes it again.
   <!-- lab: home-network | vlans=20 end0 home -->
6. Go back and set **Protect against cable loops** to off. The plan says the home
   network restarts: "every device drops for a few seconds". Turning spanning tree
   on or off is a real restart, so it is high impact.
   <!-- lab: home-network | spanning_tree=off -->
7. Open **This board** (<http://127.0.0.1:8199/c/board>). It only reads; it changes
   nothing. **Cable ports (2)** lists `end0` ("on the board") and `enx020000000e70`
   ("named after its hardware address (often USB)"), both with no cable in the
   recording. **Wi-Fi radios (2)** lists `phy0`, which runs the home Wi-Fi
   (`wlp3s0`, as an access point), and `phy1`, which joins the hotel's Wi-Fi
   (`wlx020000000a90`). That second radio is the answer to quiz question 5.
   <!-- lab: board -->

## Look at the code

How does the page know a USB port is a phone? It asks for the port's **driver**
(the small program that talks to that piece of hardware), and looks it up in a list
in [`packages/router/src/jobs/uplink/mod.rs`](../../packages/router/src/jobs/uplink/mod.rs):

```rust
pub const PHONE_DRIVERS: &[(&str, &str)] = &[
    ("rndis_host", "an Android phone sharing its internet over USB (RNDIS)"),
    ("ipheth", "an iPhone sharing its internet over USB"),
    ("cdc_ncm", "a phone sharing its internet over USB, or a USB Ethernet adapter (CDC NCM)"),
];
```

- `&[ ... ]` is a fixed list, and each `(..., ...)` is a pair: the driver's name, and
  what it means in words.
- So when Linux says a port's driver is `ipheth`, the page can say "an iPhone sharing
  its internet over USB". The code is written as a little dictionary a person can
  read.

The provider's VLAN number is a **parameter**: a number with a unit, a default and
a range, in [`packages/router/src/jobs/uplink/port.rs`](../../packages/router/src/jobs/uplink/port.rs):

```rust
pub const VLAN_ID: Parameter = Parameter {
    key: "vlan_id",
    label: "Provider VLAN (802.1Q)",
    help: "Some providers only answer packets that carry their VLAN number (7, 10, 101...). 0 means none: leave it unless the provider gave you a number.",
    unit: "VLAN id",
    default: 0,
    min: 0,
    max: 4_094,
};
```

`min: 0` and `max: 4_094` are the rule from the standard: 12 bits make 0 to 4095,
and 4095 is reserved. (Rust lets you write `4_094` with a `_` so long numbers are
easier to read; it is the same as 4094.) A little further down, the same file names
the labelled interface:

```rust
pub fn vlan_interface(port: &str, id: u16) -> String {
    let name = format!("{port}.{id}");
    if crate::net::is_interface_name(&name) {
        name
    } else {
        format!("vlan{id}")
    }
}
```

`format!("{port}.{id}")` glues the port and the number together: `end0` and `7`
make `end0.7`. Linux interface names may be at most 15 characters, so if the glued
name is too long (a USB port's name is already 15), it uses `vlan7` instead.

## What wick cannot do

- The board has no switch chip, so wick cannot be a many-port switch itself; VLANs
  need a managed switch at the other end of the cable.
- Joining a plain (untagged) cable port into the home bridge is not written yet.
- A mobile-broadband modem (LTE, 5G) is not a way: it needs ModemManager, which is
  not on the board, and a plan that tried a wrong SIM PIN could lock the SIM in a way
  no undo can put back.
- PPPoE packets larger than 1492 bytes (RFC 4638) are not offered.

## Quiz

1. What is the difference between a switch and a bridge, in wick's words?
2. Why can spanning tree make a device fail to get an address?
3. What range of numbers can a VLAN have, and why does it stop there?
4. Why is the largest packet smaller with a login on the cable?
5. Why does the router need a second radio to use a hotel's Wi-Fi as its uplink?

## For grown-ups

- Ethernet: IEEE Std 802.3 (frame format, clause 3; 1000BASE-T, clause 40).
- Bridges and VLANs: IEEE Std 802.1Q-2022 (the VLAN tag's 12-bit VID and reserved
  values 0 and 4095, in its table of reserved VID values); classic STP from IEEE
  802.1D, now inside 802.1Q. Linux: the kernel's "Ethernet Bridging" document.
  With STP on, a port spends about 2 x forward delay (15 s default) listening and
  learning.
- PPPoE: RFC 2516, section 5 (discovery: PADI, PADO, PADR, PADS) and section 7 (MRU
  at most 1492); larger PPPoE MTUs: RFC 4638.
- USB tethering drivers: the Linux kernel's `drivers/net/usb/` (`rndis_host`,
  `ipheth`, `cdc_ncm`).
- In wick: `docs/manual/uplink.md` ("The ways", "Phones over USB, and modems",
  settings "Borrowed hardware address", "Largest packet (MTU)", "Provider VLAN") and
  `docs/manual/home-network.md` ("How it really works", settings "Protect against
  cable loops" and "VLAN ports"); research notes `docs/research/networking-sources.md`
  sections 3 and 4.

## Answers

1. A switch is a box with many ports that sends each frame only to the right port; a
   bridge is the same thing made of software inside the router (`br-wick`).
2. With spanning tree on, a port listens and learns for about 30 seconds before it
   carries anything, and a device may give up asking for an address before then.
3. 1 to 4094. The number has 12 bits (0 to 4095); 0 means "priority only" and 4095
   is reserved.
4. The login (PPPoE) adds an 8-byte header to every packet, and the cable still
   carries at most 1500, so 1500 - 8 = 1492 are left.
5. One radio runs the home Wi-Fi (the access point); joining another Wi-Fi as a
   client needs a radio of its own (on the board, the USB radio `wlx020000000a90`).
