# Lesson 1: What a network is

You will learn what a network is made of and what a router does. You will learn why
a home has two sides (the home network and the uplink). And you will find your way
around the lab.

## The story

Think of a town. Every house has people who want to send letters to people in
other houses. A letter needs three things: a road to travel on, an address on the
envelope, and rules everybody agrees on. (The rules say, for example, that the
address goes on the front and the stamp goes top right.) With those three things, a
letter can go from any house to any other house.

A **network** is the same idea for computers. Phones, laptops, televisions and
printers are the houses. Cables and radio waves are the roads. Every device has an
address. And all of them follow the same rules for how a message looks.

At your home there is one special box: the **router**. It stands at the edge of
your home, like the post office at the edge of a village. On one side is your
home: all your family's devices, on a quiet street of their own. On the other side
is one road out to the rest of the world. Every message for somewhere far away is
handed to the router, and the router sends it out along that road. Every answer
comes back the same way, and the router carries it to the right device at home.

The rest of the world is not one giant network. It is millions of small ones,
homes, schools, companies, phone networks, each with its own routers at its edges,
all joined together. A network of networks: that is what **internet** means.

## The real words

- A **device** (expert: **host**) is anything that sends or receives messages: a
  phone, a laptop, a printer, the router itself.
- A **link** is a road between devices: a cable, or radio waves (Wi-Fi).
- A **network** is devices joined by links, all able to send messages to each
  other.
- The **rules** for how messages look and what each part means are called a
  **protocol**. Wi-Fi, IP, DNS and DHCP, which you will meet in this course, are all
  protocols.
- The **router** passes messages from one network to another.
- The **home network** (expert: **LAN**, local area network) is the private network
  behind the router; every home device is on it.
- The **uplink** (expert: **WAN**, wide area network) is the router's own road to
  the internet: a cable from the internet company, or, in the lab, a hotel's Wi-Fi.
- The **internet** is a network of networks, joined by routers.

## A picture: the lab's network

This is the network the lab pretends to be. Every name in it comes from the real
board's recordings. Names like `wlx020000000a90`, `br-wick` and `wlp3s0` are
**interface** names: the name the router gives each of its links, a cable port, a
radio or a bridge. [Lesson 3](03-cables-and-radio-waves.md) says more about them.

```text
   the internet  (millions of networks)
        |
   the hotel's router  192.168.8.1
        |   the hotel's Wi-Fi "Hotel-Guest"
        |   (the router's uplink: wlx020000000a90, address 192.168.10.212)
  +-----+-------------------------------------------+
  |            the router ("wick-board")             |
  |   home side: br-wick, address 10.77.0.1          |
  +-----+--------------------------------------------+
        |   the home Wi-Fi "Wick" (wlp3s0, channel 149)
        |
   pixel-9 (a phone)  10.77.0.203        printer  10.77.0.150 (not seen now)
```

The router has two sides. Everything below it is the home network. Everything above
it is somebody else's: the hotel's network, then the internet.

## What a router really does

A router does many jobs at once. wick-router splits them into **jobs**: one job is
one thing a router does for people, with one page each. There are 29, in six groups:

- **The links**: the uplink, the home network, the wireless network, the guest
  network, the newer IPv6 addresses (next-generation addresses), the tunnel.
- **Addresses and names**: the address pool, name lookup, the blocklist, hosting,
  the time server.
- **Roads and queues**: the road map, road rules, load balancing, traffic shaping.
- **The firewall family**: the gatekeeper, door forwarding, address sharing, access
  rules.
- **Watching**: devices, usage, diagnostics, health checks.
- **Housekeeping**: system, this board (the router's own hardware: its ports,
  radios and antennas), software and updates, backup, schedules, admin access.

Every lesson in this course explains some of these jobs. By the end you will know
all 29.

## Try it in the lab

Start the lab as the [course map](README.md) shows, then open
<http://127.0.0.1:8199/>.

1. **The status page** is the first page. At the top it says "observe mode:
   nothing on the machine is changed" and "simulated machine": this is the pretend
   router. "Waiting for you" says nothing waits for you.
2. Below come the now cards: each **now card** says what one job is doing right now. Find the
   **Uplink** card, "The road to the internet now". It says the router goes
   **Through** `wlx020000000a90 (Wi-Fi)`, joined to the **Wi-Fi network**
   `Hotel-Guest`, with the **Address** `192.168.10.212/22` and the **Next router**
   `192.168.8.1`. That is the top half of the picture above. (The `/22` after the
   address says how big the hotel's network is; [lesson 5](05-addresses.md) explains
   it.)
   <!-- lab: uplink -->
3. Find the **Wireless network** card: the router's own Wi-Fi is called `Wick`. That
   is the bottom half.
   <!-- lab: wireless-network -->
4. At the top of the page, **Layout** has three choices: Tabs (DD-WRT order), Side
   menu (OpenWrt LuCI order) and Simple. Pick **Simple** and press **Use**. The menu
   changes; the router does not. A **layout** only arranges the pages into a menu.
   DD-WRT and OpenWrt are two other router programs many people already know; the
   Tabs and Side menu layouts put things where their users expect them.
5. Pick **Tabs** again and open **Setup**, then **Basic Setup**. DD-WRT kept several
   jobs on that one page, so wick shows it as one **place**: each **part** is one job,
   in DD-WRT's order, under DD-WRT's words. Beside a setting you see its **old name**,
   like "DD-WRT: WAN Connection Type". Every old menu item lands on the **section** of
   a job's page it means (the address ends in `#section-...`).
6. Open any job page, for example **Home network**
   (<http://127.0.0.1:8199/c/home-network>). Under its title, **On this page** lists
   the page's parts. The first card is its now card. The last link, **Learn**, opens
   the job's chapter of the guide. The `?` beside each setting says in one sentence
   what it does.
   <!-- lab: home-network -->
7. At the end of the menu, **Not in wick-router** lists the old menu items wick does
   not do, each with the reason. Some pages also have a **Not here** card for the
   same thing.
8. Press **Guide** in the header: every chapter, and the glossary.

## Look at the code

The list of every job lives in one file,
[`packages/router/src/registry.rs`](../../packages/router/src/registry.rs). Here is
the start of the list:

```rust
pub fn built() -> Vec<Concept> {
    vec![
        uplink::concept(),
        home_network::concept(),
        wireless_network::concept(),
```

- `pub fn built()` is a **function** (a small machine with a name) called `built`.
  `pub` means other parts of the program may use it.
- `-> Vec<Concept>` says what it hands back: a `Vec`, which is Rust's word for a
  list, of `Concept`s (the program's word for a job together with its ways of doing
  it).
- `vec![ ... ]` makes the list. Each line asks one job's folder for its job:
  `uplink::concept()` means "the `concept` function in the `uplink` folder".

Further down the same file, a **test** checks the list. Tests run every time the
project is checked, and fail loudly if something is wrong:

```rust
        assert_eq!(count, 29);
```

`assert_eq!` means "these two must be equal, or stop and complain". So the program
itself makes sure there are exactly 29 jobs.

Every job also describes itself. The home network's description is at the top of
[`packages/router/src/jobs/home_network/mod.rs`](../../packages/router/src/jobs/home_network/mod.rs):

```rust
pub const ABOUT: wick_core::About = wick_core::About {
    id: "home-network",
    title: "Home network",
    expert: "LAN: Linux bridges with the router's address, private IPv4 subnets (RFC 1918), spanning tree, 802.1Q VLANs",
    summary: "The private networks behind the router; every home device is on one of them.",
```

The plain title first, then the expert words, then one line about the problem it
solves: the same order as this course. The expert words are for grown-ups: later
lessons explain each one (private addresses, RFC 1918, in lesson 5; bridges, spanning
tree and VLANs, 802.1Q, in lesson 3). The `id` is the job's name in web addresses:
that is why the page is `/c/home-network`.

## How the lab pretends

The lab is a real copy of wickd. Only one part is swapped: the **machine**, the part
that talks to the real computer. The `simulated` machine answers every question from
a **fixture**: a real output recorded on the router board. Private values in the
recordings are replaced by harmless values, each a **stand-in** (hardware addresses like
`02:00:00:00:00:0d`, the name `wick-board`). A few answers that were never recorded
were written by hand and say "synthetic" in their first line. The recorded board
plus those few extras is called the **showcase board**. When a recording is
missing, the lab says so on the page instead of guessing: that is why some pages
say "could not tell".

A **package** is a group of jobs one server runs; the router is the first package.
The **theme** is the set of colours and sizes the pages are drawn with (auto, light
or dark, at the top of every page).

## Quiz

1. What are the three things a letter (or a message) needs to get from one house to
   another?
2. What are the two sides of the router called, in plain words and in expert words?
3. In the lab, what is the router's uplink, and what is the address of the next
   router along it?
4. You change the layout from Tabs to Simple. What changes on the router?
5. Why is the internet called "a network of networks"?

## For grown-ups

- The layered model (link, internet, transport, application) and the words host and
  gateway: RFC 1122, "Requirements for Internet Hosts", section 1.1.3 (the Internet
  protocol suite). What a router must do: RFC 1812, "Requirements for IP Version 4
  Routers", section 2 (Internet architecture).
- LAN and WAN as IEEE 802 uses them: IEEE Std 802-2014, "Overview and Architecture".
- The jobs and their order: `packages/router/src/registry.rs`; each job's chapter:
  `docs/manual/<job id>.md`; how to read a chapter: `docs/manual/00-how-to-read.md`.
- Layouts are data (`packages/router/layouts/tabs.json`, `sidebar.json`,
  `simple.json`), described in `packages/router/src/layout.rs`. A layout may leave a
  job out of its menu on purpose (**hidden (in a layout)**); the page still opens. A
  layout that names something a job does not have (a **layout mistake**) is listed on
  the status page and in the log. DD-WRT and LuCI menu items are mapped one by one in
  `docs/parity.md`.
- What the simulated machine answers from: `packages/router/fixtures/board/` and its
  README.

## Answers

1. A road (a link), an address, and rules everybody agrees on (a protocol).
2. The home network (LAN) and the uplink (WAN).
3. The uplink is the hotel's Wi-Fi `Hotel-Guest`, through the interface
   `wlx020000000a90`; the next router is `192.168.8.1`.
4. Nothing on the router. A layout only arranges the pages into a menu.
5. Because it is not one network: it is millions of separate networks (homes,
   schools, companies, phone networks) joined to each other by routers.
