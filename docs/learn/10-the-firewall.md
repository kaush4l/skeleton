# Lesson 10: The firewall

You will learn: how the router decides which messages may come in, go out or pass
through; what zones are; why the router remembers conversations; why "turn away
everything unless allowed" is the safe rule; and how guests, bedtimes and lists of
bad addresses are handled.

## The story

Think of the router as a house with many doors. Some face the street (the
internet), some face the family's rooms (the home network), one is a secret tunnel
to a friend's house far away, and one leads to the guest room.

All day, strangers walk down the street and knock on every door, just to see if
one opens. The **gatekeeper** stands at the doors. It remembers every conversation
someone inside started ("I asked that website for a picture"), so when the website
answers, the answer is let in. A stranger who knocks without being asked is turned
away. Family members may come and go, and may talk to the house itself.

The gatekeeper groups the doors: family rooms, the street, the tunnel, the guest
room, the storeroom where small boxes of programs live (containers). Each group has
its own rules. A door in no group stays shut, so a new door nobody thought about
can never be a way in.

Some doors are special: the ones where the owner changes the house's rules. They
open only to the family's rooms, the owner's own tunnel and the house itself. Never
to the street.

## The real words

- The **gatekeeper** (**firewall**) decides which traffic may come in, go out, or
  pass through.
- A **zone** (**firewall zone**) is a group of connections treated alike: home,
  uplink, tunnel, guest, containers. **Other zones** are ones you add, behaving like
  home, like guests, or isolated. An **isolated zone** (an **IoT** or camera zone)
  gives cameras and smart plugs the internet, but not the other networks.
- **In** (the **input** hook) is traffic for the router itself. **Through** (the
  **forward** hook) is traffic the router passes between connections.
- The gatekeeper remembers conversations (**stateful filtering**, **connection
  tracking**): a packet is **new**, **established** (part of a conversation already
  allowed), **related** (an error message about one), or **invalid** (part of
  nothing). Replies pass because they are established; invalid packets are dropped.
- **Default deny** (a **drop policy**): whatever no rule accepts is dropped.
- The **admin doors** are SSH (TCP 22) and the doors wickd listens on (8088 on the
  board): never open to the uplink.
- wick writes each firewall job as one **own table** (`table inet wick_<job>`, in
  `nftables`), and never touches a **foreign table**, one another program keeps
  (NetworkManager's `nm-shared-*`, Docker's, Tailscale's). **Drift** is a wick table
  that runs differently from its file because someone changed it by hand.
- The **lock-out check** reads who is talking to an admin door right now and refuses
  a plan that would turn away their next knock.
- The **guest network** gives visitors the internet, but not the family's devices
  or the router's settings. Its **guest wall** is its own table.
- **Access rules** (**per-device internet access**, by **MAC address**) say which
  devices may use the internet, and when. The days and times a rule holds are its
  **time window**.

## A picture: in and through

```text
                 +---------------- the router -----------------+
   uplink  ----->|  "in" (input): for the router itself         |
 (strangers)     |     admin doors 22, 8088: never from uplink  |
                 |     DHCP, DNS: home and guests may ask       |
                 |                                              |
   uplink  ----->|  "through" (forward): passing on             |-----> home
                 |     only replies come in from the uplink     |
   home    ----->|     home may go out to the uplink and tunnel |-----> uplink
   guest   ----->|     guests: internet only                    |-----> uplink
                 +----------------------------------------------+
   every chain ends with: anything not allowed is dropped (policy drop)
```

## How it really works

- **One table for both kinds of address.** The gatekeeper is one nftables table in
  the `inet` family, so IPv4 and IPv6 always get the same rules. Its `input` and
  `forward` chains have the policy `drop`.
- **What the uplink may still bring in:** replies; the router's own DHCP (UDP 67 to
  68) and DHCPv6 (UDP 547 to 546) replies; the error messages IPv4 and IPv6 need
  (such as "too big"), rate-limited; neighbour discovery from the link itself; pings
  if you want them; Tailscale's door (UDP 41641); doors you opened.
- **Shields.** Broken packets dropped; new connections from the uplink slowed past
  25 a second (burst 50); addresses that cannot come from the internet turned away;
  home devices may send only from home addresses (BCP 38).
- **Kernel switches** (**sysctl hardening**): while the gatekeeper is on, it keeps
  the kernel's safety switches: no ICMP redirects accepted or sent, source routing
  off, impossible addresses noted (`log_martians`), SYN cookies on, and the loose
  reverse-path check (2), kept in `/etc/sysctl.d/90-wick-gatekeeper.conf`.
- **Every table runs.** An `accept` in one table does not stop a `drop` in another:
  a packet must get past all of them.
- **At boot.** Before the network comes up (**before the network**:
  `Before=network-pre.target`), root loads the **fallback guard**, a very small
  table, then the **first guard** over it: a default-deny table that lets in only
  loopback, the home bridge `br-wick` and Tailscale. If the first guard will not
  load, the fallback stays. The gatekeeper's kept rules then replace it. NetworkManager
  **waits for, never needs** it (systemd `After=` and `Wants=`, not `Requires=`): if
  both fail, the network still comes up, so Tailscale can still reach the board. (The
  older plan, a **fail-closed table**, was replaced by these two guards in round 3.)
- **Apply mode waits for the gatekeeper.** In apply mode, a high-impact plan of any
  other job waits while wick's gatekeeper is not running, and every page shows the
  **gatekeeper banner** saying so.
- **Rules that need the gatekeeper.** A saved setting that has no effect until the
  gatekeeper runs (road rules that match a road mark, for example) says it
  **does nothing yet**.
- **The owner's lists.** **Rules for traffic passing through** (`from to protocol
  doors decision`, read in order, the first that fits decides; a rule may turn
  traffic from the uplink away but never let it in). An **address list** (a named
  set of addresses) can be typed or a **downloaded address list** (fetched over
  HTTPS from an address you name, checked line by line). **Lists to turn away** are
  dropped through the uplink both ways. With logging on, **turned away lately** shows
  the newest packets the rules dropped.
- **The guest wall** (`table inet wick_guest`) lets guests on `br-guest` reach only
  DHCP (67), DHCPv6 (547), DNS (53) and the ICMP messages IP needs on the router, then
  the internet; never private addresses, never the router's pages. It works whether
  or not the gatekeeper is on.
- **Access rules** (`table inet wick_access`, on the `forward` hook) match a device's
  hardware address (`ether saddr`), so IPv4 and IPv6 alike, with `meta day` and
  `meta hour`. The kernel judges the day on its own **day clock** (UTC, unless the
  board's battery clock keeps local time), so wick works out which days each piece of
  a window falls on. A window past midnight is cut in two.

## Try it in the lab

1. Open **Gatekeeper** (<http://127.0.0.1:8199/c/gatekeeper>). **Is the gatekeeper
   on?** says **off: wick guards nothing of its own**, and lists what the uplink can
   knock on right now: `udp 59138` and `udp 5353` (avahi-daemon), `udp 67`
   (dnsmasq), `udp 41641` (tailscaled), `tcp 22` (sshd).
   <!-- lab: gatekeeper -->
2. Read the **Zones** table: home `br-wick`, uplink `wlx020000000a90`, tunnel
   `tailscale0`, guest `(none)`, containers `docker0 ...`. Below it: "In no zone, so
   turned away at the door and never let through: end0, enx020000000e70."
   <!-- lab: gatekeeper -->
3. In **Doors**, the admin doors are `tcp 22, 8088`, and "Talking to an admin door
   right now": `10.77.0.203` on 8088 through `br-wick` (home), and `100.71.1.33` on
   22 through `tailscale0` (tunnel).
   <!-- lab: gatekeeper -->
4. Turn **Gatekeeper on** and press **Check and show the plan**. Step 1 checks the
   rules with `nft -c` (low impact); step 2 loads them (high impact): "If this shuts
   you out, do nothing: without Keep, the old rules come back by themselves". In the
   rules, find `policy drop`, `ct state invalid drop`, `ct state { established,
   related } accept`, the admin door rule `tcp dport { 22, 8088 } iifname != { "lo",
   "br-wick", "tailscale0" } drop`, and the last word for strangers: `reject with tcp
   reset comment "strangers: closed"`.
   <!-- lab: gatekeeper | on=on -->
5. Now empty **Tunnels that may reach the admin doors** and check again. The lock-out
   check refuses: "You (or someone) are talking to the router right now from
   100.71.1.33 on door 22, through tailscale0 ... you could be shut out."
   <!-- lab: gatekeeper | on=on | admin_tunnels= -->
6. Scroll to **Turned away lately** (three recorded drops, such as a knock on TCP 23
   from `198.51.100.7`) and **Other firewalls on this router**: `table ip
   nm-shared-br-wick`, "6 rules, 2 of them turn traffic away". wick never changes it.
   <!-- lab: gatekeeper -->
7. Open **Guest network**. It lists every part a guest network needs (the wall, a
   second network `br-guest`, an address pool there, a guest Wi-Fi name), and which
   are missing. Turn **Guest wall on** and check: find `udp dport { 67, 547 } accept`,
   `th dport 53 accept`, `"nobody may start a conversation with a guest"` and `"guests
   may use the internet"`.
   <!-- lab: guest-network | on=on -->
   <!-- lab: guest-network -->
8. Open **Access rules**. In **Devices off the internet**, type
   `tablet 02:00:00:00:00:0d sun-thu 21:00-07:00` and check. The window is cut in two:
   `meta day { "Monday", "Tuesday", "Wednesday", "Thursday", "Sunday" } meta hour
   "21:00:00"-"23:59:59"` and `meta day { "Monday", ... "Friday" } meta hour
   "00:00:00"-"06:59:59"`, each ending `reject`.
   <!-- lab: access-rules | rules=tablet 02:00:00:00:00:0d sun-thu 21:00-07:00 -->
9. Open **Road rules**, type `10030 mark road 2 use 202 else block` and check. A card
   says **does nothing yet**: the gatekeeper is not running, so rules that match mark
   road 1 to 7 "do nothing until it runs".
   <!-- lab: road-rules | rules=10030 mark road 2 use 202 else block -->

## Look at the code

The first guard is a constant in
[`packages/router/src/jobs/gatekeeper/nftables.rs`](../../packages/router/src/jobs/gatekeeper/nftables.rs).
Here are the first lines of its `input` chain, exactly as the file has them:

```rust
table inet wick_gatekeeper {
\tchain input {
\t\ttype filter hook input priority filter; policy drop;
\t\tiifname \"lo\" accept comment \"first guard: the router talking to itself\"
\t\tct state invalid drop comment \"first guard: broken packets that belong to no conversation\"
\t\tct state { established, related } accept comment \"first guard: replies to conversations already allowed\"
\t\tiifname { \"br-wick\", \"tailscale0\" } accept comment \"first guard: only the home bridge and Tailscale may reach the router\"
```

It is text inside Rust: `\t` is a tab and `\"` is a quote mark. Read it line by
line, top to bottom, the way the kernel does:

- `policy drop`: whatever reaches the end of this chain is dropped. Default deny.
- `iifname "lo" accept`: the router may talk to itself.
- `ct state invalid drop`: a packet that belongs to no conversation is broken; drop.
- `ct state { established, related } accept`: replies to conversations already
  allowed come in. This one line is the gatekeeper's memory.
- `iifname { "br-wick", "tailscale0" } accept`: the home bridge and Tailscale may
  reach the router. Nothing else new from anywhere.

Every rule carries a `comment` saying why it is there, so the running firewall
explains itself to anyone who reads it.

The kernel switches are a list of plain values with reasons, in
[`packages/router/src/jobs/gatekeeper/hardening.rs`](../../packages/router/src/jobs/gatekeeper/hardening.rs):

```rust
    Setting { key: "net.ipv4.tcp_syncookies", value: "1", why: "a flood of half-open connections cannot fill the router up" },
```

The setting's name, the value the router should have, and why, in one line.

## What wick cannot do

- An access rule is not a lock a device cannot pick: a phone that makes up a new
  hardware address ("private address") is a new device, and a device on mobile data
  never passes the router at all. The page says so.
- On the board, NetworkManager's shared mode keeps its own table that turns away
  every new connection into `br-wick`; wick's accept cannot overrule another table's
  drop.
- Flow offload (a faster path for established conversations) is not built yet.

## Quiz

1. What is the difference between "in" and "through"?
2. A website answers your phone. Which line of the first guard lets the answer in?
3. Why is "drop everything unless a rule allows it" safer than "allow everything
   unless a rule drops it"?
4. What does the lock-out check protect you from?
5. Name two things a guest may still ask the router for.

## For grown-ups

- Stateful filtering for home routers, inbound refusal by default: RFC 6092, sections
  3.1 (REC-3, REC-5, REC-6, REC-7), 3.2.4 (IPsec, REC-21 to REC-24) and 3.3
  (connection-oriented filters); IPv6 CPE security: RFC 7084, S-1.
  ICMPv6 that must pass: RFC 4890, sections 4.3.1 and 4.4.1. Neighbour discovery hop
  limit 255: RFC 4861, sections 6.1 and 7.1. Ingress filtering: BCP 38 (RFC 2827),
  BCP 84 (RFC 3704).
- nftables: nft(8) (families, hooks, priorities, `ct state`, `meta day`/`meta hour`),
  the nftables wiki's "Netfilter hooks" and "Atomic rule replacement". Zone defaults
  follow OpenWrt's firewall4.
- Boot order: systemd.unit(5) (`After=`, `Wants=`, `Requires=`) and
  systemd.special(7) (`network-pre.target`).
- Manual chapters: `docs/manual/gatekeeper.md`, `docs/manual/guest-network.md`,
  `docs/manual/access-rules.md`; project standard items A-01, B-01, B-02, B-10, I-06
  in `docs/standard.md`; research notes: `docs/research/networking-sources.md`,
  section 9.

## Answers

1. "In" (input) is traffic for the router itself, such as its pages. "Through"
   (forward) is traffic the router passes on between connections, such as your phone
   talking to a website.
2. `ct state { established, related } accept`: the answer belongs to a conversation
   your phone started, so it is established.
3. With default deny, a door nobody thought about stays shut. With "allow unless
   dropped", every forgotten door is open.
4. From a plan that would shut you out: if the new rules would turn away the next
   knock from the connection you are using right now, the plan is refused.
5. Any two of: an address (DHCP or DHCPv6), names (DNS), the ICMP messages IP needs
   (pings, errors). Then only the internet.
