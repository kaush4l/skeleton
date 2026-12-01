# Gatekeeper

Think of the router as a house with many doors. Some doors face the street
(the internet), some face the family's rooms (the home network), and one is
a secret tunnel to a friend's house far away.

All day, strangers walk down the street and knock on every door, just to see
whether one opens. The gatekeeper stands at the doors. It remembers every
conversation someone inside started ("I asked that website for a picture"),
so when the website answers, the answer is let in. A stranger who knocks
without being asked is turned away. Family members may come and go, and may
talk to the house itself, for example to this page.

The gatekeeper puts every door into a group called a **zone**: home, uplink
(the street), tunnel, guest, and containers (small boxes of programs, like
Docker's). Each zone has its own rules. A door that is in no zone is kept
shut, so a new door nobody thought about can never be a way in.

Some doors are special: the **admin doors**, where the owner changes the
router (SSH, and this page). They never open to the street. On the board
they do today, because the SSH server answers on every address, the hotel's
side included. Turning the gatekeeper on closes that.

## How it really works

The gatekeeper is a stateful firewall built on Linux netfilter, written as
one nftables table in the `inet` family, so IPv4 and IPv6 always get the same
rules (`docs/standard.md` A-05).

- **Connection tracking.** The kernel remembers every flow. A packet is
  `new` (the first of a flow), `established` (part of one already allowed),
  `related` (an error message or helper flow belonging to one), or `invalid`
  (belongs to nothing). Replies pass because their flow is `established`;
  `invalid` packets are dropped first.
- **Hooks.** The `input` chain judges packets for the router itself; the
  `forward` chain judges packets passing through it. Both have the policy
  `drop`: whatever no rule accepts is dropped, including everything from a
  connection in no zone (B-10).
- **Zones and policies** follow OpenWrt's firewall4 defaults (B-01): home
  input accept and forward to the uplink; uplink input reject, forward drop;
  nothing new from the uplink passes through.
- **What the uplink may still bring in**: the router's own DHCP replies (UDP
  67 to 68, RFC 2131) and DHCPv6 replies (UDP 547 to 546 from a link-local
  address, RFC 9915); ICMP errors (destination unreachable, time exceeded,
  parameter problem: path MTU discovery needs "fragmentation needed"); the
  ICMPv6 messages RFC 4890 says must not be dropped (destination unreachable,
  packet too big, time exceeded, parameter problem); neighbour discovery
  (router and neighbour solicitations and advertisements, only with hop limit
  255, as RFC 4861 requires, so they come from the link itself); multicast
  listener discovery from link-local addresses; pings if you want them; the
  tunnel's UDP door (Tailscale listens on 41641 by default); the UDP door of
  every WireGuard tunnel NetworkManager runs (its profile's
  `wireguard.listen-port`, read with `nmcli`); and doors you opened. Errors
  and pings are rate-limited. Everything else from the uplink, IPv4 and IPv6
  alike, is turned away: one `inet` table, so the two families cannot
  drift apart, and nothing new is forwarded from the uplink (RFC 6092).
- **Shields.** `ct state invalid drop`; a SYN-flood limit on new TCP
  connections from the uplink (firewall4's 25 per second, burst 50).
- **Door forwarding.** Forwarded doors are DNAT rules in another table
  (`wick_doors`). The gatekeeper accepts `ct status dnat` in forward, so those
  knocks pass; nothing else new from the uplink does.
- **Other tables.** Every base chain on a hook runs. An `accept` in one table
  does not stop a `drop` in another: a packet must get past all of them.
  NetworkManager's shared mode, Docker and Tailscale keep tables of their own
  on the board; the gatekeeper reads and shows them, and never changes them.

## The ways

One way does this job.

### nftables: wick's own table

Trade-off: one table holds IPv4 and IPv6 alike and loads in one step, and
every rule says why it is there; other programs' tables (NetworkManager,
Docker, Tailscale) still apply beside it, and reading the live rules needs
root.

- Needs: `nft` (`apt install nftables`; the board has 1.0.9). Removing the
  table uses `nft destroy table`, which needs nftables 1.0.8 or later and
  Linux 6.3 or later.
- Reads: `nft -j list ruleset` (every table; needs `CAP_NET_ADMIN`, so wickd
  must run as root or with that capability), `ip -j addr`, `ip -j -4 route
  show table all` and `-6` (where the roads to the internet leave),
  `ss -H -t -u -a -n -p` (who listens, and who is talking to the admin doors
  now), its own file `/etc/wick/nftables/wick_gatekeeper.nft`, and
  `/etc/nftables.conf` (does it load wick's tables at boot?).
- Writes: `/etc/wick/nftables/wick_gatekeeper.check` (a scratch copy) and
  `/etc/wick/nftables/wick_gatekeeper.nft`.
- Cannot: take raw rule text (every rule comes from the settings; P-03),
  log dropped packets yet, or manage tables it does not own.

### At boot

The file loads again at boot only if `nftables.service` loads it. Add this
line at the end of `/etc/nftables.conf` and enable the service once:

```
include "/etc/wick/nftables/*.nft"
```

```
sudo systemctl enable nftables.service
```

`nftables.service` runs before the network comes up, so the rules are there
before the uplink is (B-02). The page says "loaded at boot" when the line is
there. Ubuntu's own `/etc/nftables.conf` starts with `flush ruleset`, which
is fine at boot: Docker and Tailscale add their tables again when they start.

## What this page shows

- **Is the gatekeeper on?** On or off, whether its table is loaded, whether
  it loads at boot, and whether someone changed the running table by hand
  (every rule wick writes carries a comment; a rule without one, or a missing
  one, shows up here). While it is off, the page lists every door the
  uplink can knock on right now: programs listening on every address, or on
  the uplink's own.
- **Zones.** Each zone, its connections, what it may reach on the router
  (input) and where it may go on to (forward). Connections in no zone are
  listed: they are turned away. A warning appears when the road to the
  internet leaves through a connection that is not in the uplink zone.
- **Doors.** Doors open to the internet, the tunnel's door, the admin doors,
  and who is talking to an admin door right now, from where and through
  which zone.
- **Other firewalls on this router.** Every table wick does not own, who
  made it, where it runs, how many rules turn traffic away, and every rule,
  as nft prints it.
- **The gatekeeper's own rules, as they run**, each with its reason.

## Settings

### Gatekeeper on

On loads `table inet wick_gatekeeper`; off removes it. Off is how the job
starts on a router where it was never on, so the first start changes nothing.

### Home connections

The family's networks, by connection (interface) name, separated by spaces:
`br-wick`. Devices here may reach the router (every door) and go on to the
uplink, the tunnel and other home networks. Expert: zone home, input accept.
List a bridge, not its ports: the firewall sees a bridge's traffic as the
bridge's.

### Uplink connections

The connections to the internet: the board's hotel Wi-Fi adapter
`wlx020000000a90`, or a cable such as `end0`. Strangers are turned away here.
Expert: zone uplink (WAN), input reject or drop, forward drop. The first
start puts here the connections the default routes leave by.

### Tunnel connections

Private roads from far away, such as `tailscale0`. Devices on them may reach
the router, like home devices (A25: the Tailscale path is already encrypted
and authenticated). Every WireGuard interface (`wg*`, such as the Tunnel
page's `wg0`) is in this zone too, whatever the list says (one
`iifname "wg*"` rule), and may not be listed in another zone. Expert: zone
tunnel (VPN).

### Guest connections

Visitors' networks, such as `br-guest` (see Guest network). Guests may ask
the router for an address (DHCP, DHCPv6), look up names (DNS on 53) and send
the ICMP messages IPv4 and IPv6 need, and nothing else on the router; they
may go on to the uplink only. Expert: zone guest (A-06).

### Container connections

Docker's networks: `docker0` and its `br-` bridges. Containers may reach the
internet and each other, never the router or the home. Docker's own tables
decide the rest; doors Docker publishes pass as `ct status dnat`. The first
start puts here the connections Docker's tables name.

### Doors open to the internet

Doors on the router itself that strangers may knock on, one per line:
`tcp 443`, `udp 51820`, `both 3478-3479` (TCP and UDP). The admin doors
(SSH, this page), DNS (53), DHCP (67) and DHCPv6 (547) are refused here: the
router never offers them to the internet (A-01, A-08). Two lines that overlap
are refused. Expert: input accept on the uplink zone.

### Answer pings from the internet

On: the router answers echo requests (ping) on the uplink, rate-limited. It
helps tell whether the line works and costs nothing. Expert: ICMP and ICMPv6
echo-request accept.

### Tunnel devices may reach home devices

On: from far away over the tunnel you may reach devices at home (a printer, a
camera), not only the router. Expert: forward tunnel to home. On the board,
NetworkManager's shared table still refuses new connections into `br-wick`
from anywhere else; the page lists that table.

### Tunnel devices may use the uplink

On: a tunnel device may send its internet traffic out through this router
(a Tailscale exit node). Off by default. Expert: forward tunnel to uplink.

### Strangers' knocks

What happens to a knock from the uplink that is not let in: answer "closed"
(reject: a TCP reset, or ICMP port unreachable; honest mistakes fail fast) or
say nothing (drop: scanners learn less). Nobody gets in either way. Default:
reject, like firewall4. Advanced: changing it is high impact.

### The tunnel's own door

The UDP door Tailscale listens on (41641 unless tailscaled is told
otherwise), opened on the uplink so other tunnel devices can reach this
router directly. 0 keeps it closed; the tunnel then goes through Tailscale's
relays. Unit: UDP port. Default 41641, from 0 to 65535.

### Most error and ping answers per second

How many ICMP and ICMPv6 errors and pings from the uplink the router takes
in each second; more are dropped (B-07). Unit: packets per second. Default
1000 (firewall4's limit), from 1 to 100000.

### Most new connections per second from the uplink

New TCP connections from the uplink per second, before the rest are dropped:
the SYN-flood shield (B-03). It matters for doors you opened. Unit:
connections per second. Default 25 (firewall4), from 1 to 100000.

### Burst of new connections allowed

How many new connections may arrive at once before the per-second limit
starts. Unit: connections. Default 50 (firewall4), from 1 to 100000.

## Exactly what Apply does on the board

Turning it on, or changing any setting, is two steps:

1. Write `/etc/wick/nftables/wick_gatekeeper.check` and run
   `nft -c -f /etc/wick/nftables/wick_gatekeeper.check`. That checks the
   rules against the running kernel and loads nothing. Low impact. If the
   check fails, the plan stops here and nothing changed.
2. Write `/etc/wick/nftables/wick_gatekeeper.nft` and run
   `nft -f /etc/wick/nftables/wick_gatekeeper.nft`. The file starts with
   `table inet wick_gatekeeper`, `delete table inet wick_gatekeeper` and then
   the whole table, so this one command replaces only the gatekeeper's table,
   in one transaction: either all the new rules are there, or none changed.
   High impact.

Undo puts the old file back and runs `nft -f` on it again, or, if no table
was loaded before, runs `nft destroy table inet wick_gatekeeper`.

Turning it off is one step: `nft destroy table inet wick_gatekeeper`, then
remove the file. Undo puts the file back and loads it.

What you notice: new connections are judged by the new rules at once;
conversations already going on keep going (connection tracking remembers
them). Every plan waits for Keep. If the change shut you out, do nothing:
after the keep window the old rules come back by themselves.

## Safety notes

- **Lock-out check.** Before planning, the gatekeeper reads who is talking
  to an admin door right now (`ss`) and finds the connection they came
  through. If the new settings would turn away the next knock from there,
  the plan is refused and the page says who, which door and which
  connection. If `ss` cannot be read, nothing is planned (E-07).
- **Admin doors are closed to the uplink first**, before any door you open,
  by an explicit rule, not only by the policy (A-01).
- **Fail closed.** Input and forward drop by policy; a connection in no zone
  gets nothing (B-10). A file that does not pass `nft -c` never loads.
- **Never someone else's table.** Tables wick does not own are only read.
  Their drops still apply; the page shows them.
- **Exact undo.** If the table is loaded but its file is missing, nothing is
  planned: an undo could not put the running table back.
- **Root.** Reading the live rules needs `CAP_NET_ADMIN`. Without it, the
  page says so and nothing is planned.
- Not built yet: logging dropped packets (rate-limited), anti-spoofing
  (BCP 38) on the home side (NetworkManager's shared table refuses spoofed
  home traffic today), IP sets, flow offload, and a boot-time drop ruleset
  for the moment before `nftables.service` runs (B-02).

## Sources

- nftables wiki: Netfilter hooks, Atomic rule replacement, Simple ruleset for
  a home router: https://wiki.nftables.org/
- nft(8) and libnftables-json(5), Ubuntu 24.04:
  https://manpages.ubuntu.com/manpages/noble/man8/nft.8.html
- OpenWrt firewall4 and its default configuration:
  https://github.com/openwrt/firewall4
- RFC 6092, simple security for IPv6 home routers:
  https://www.rfc-editor.org/rfc/rfc6092.html
- RFC 4890, recommendations for filtering ICMPv6:
  https://www.rfc-editor.org/rfc/rfc4890.html
- RFC 4861, neighbour discovery for IPv6:
  https://www.rfc-editor.org/rfc/rfc4861.html
- NetworkManager's shared-mode rules: `src/core/nm-firewall-utils.c`
  (NetworkManager 1.46).
