# Tunnel

Imagine a secret underground pipe between your home and somewhere far away.
Letters sent through the pipe travel under the busy streets of the internet,
and nobody up there can read them or even tell what is inside. Only the two
ends of the pipe have the keys.

With a tunnel, your phone in a café can reach the printer at home as if it
were on the home Wi-Fi. Or the router can send some of its traffic out the
far end of the pipe instead of out its own uplink.

Each end of a tunnel has two keys. The private key stays at that end, always,
and is never shown to anyone. The public key is made from it and handed to the
other end, so the other end can tell it is really talking to you.

## How it really works

- **WireGuard.** A small modern VPN in the Linux kernel (since 5.6). It runs
  over UDP. Its handshake is Noise IK with Curve25519 keys, and traffic is
  sealed with ChaCha20-Poly1305. Each other end (a peer) is a public key with a
  list of address ranges, its AllowedIPs: they are both where the router sends
  traffic for that peer, and the only source addresses it accepts from it
  ("cryptokey routing"). So the ranges of two peers must never overlap, and
  must not include the home network.
- **Keys.** A private key is 32 random bytes, clamped as X25519 (RFC 7748)
  needs; the public key is X25519 of the private key and the base point 9.
  Both are written in base64, 44 characters. This router has no `wg` tool,
  and `wg show <if> dump` prints private keys anyway, so wickd works out the
  public key with the audited `x25519-dalek` crate (wick never writes its
  own cryptography), checked against RFC 7748's test vectors.
- **Full and split tunnel.** A split tunnel carries only the listed ranges. A
  full tunnel (`0.0.0.0/0`, `::/0`, or a Tailscale exit node) carries all
  of the router's internet traffic; if the far end stops answering, the
  internet stops. That is why it needs its own switch.
- **Tailscale.** A mesh of WireGuard tunnels between all of one owner's
  devices, found through NAT without opening ports. A coordination server
  hands out the devices' public keys, so it decides whom the router trusts.
  Devices get addresses from `100.64.0.0/10` (the shared address space of
  RFC 6598) and `fd7a:115c:a1e0::/48`. A device can offer itself as an exit
  node, or offer its home networks (subnet routes).
- **TunnelVision.** Routes a network pushes in DHCP (option 121) can pull
  traffic out of a tunnel (CVE-2024-3661); the uplink page warns when the
  uplink's network sends any.

## The ways

Two ways do this job. The board runs Tailscale.

One way does the job at a time: the one wickd found running when it first
started (or, when none was running, the first that can run here). The two
ways hand the job to each other: choose the other under **Way** (Advanced
details) and the page makes one plan. On the board, where Tailscale runs,
that is how a WireGuard tunnel for phones is started: under Advanced
details the form also shows WireGuard's own fields (each says "Only for
WireGuard through NetworkManager"); choose WireGuard under Way, turn
**Tunnel on**, give the **Tunnel address**, and press Plan. Tailscale has
nothing to stop and keeps running exactly as it is (it may be the road you
use to reach these pages): the plan's first step says so and runs nothing.
Choosing WireGuard with nothing filled in, or with the tunnel off, is
refused with what to fill in: a plan that would only rename the way is
never offered. After Keep, add a phone the usual way (`phone new
10.8.0.2/32` under **Other ends**, with **Reached at**). Handing back to
Tailscale takes the WireGuard tunnel down and keeps its profile (with
`autoconnect=false` and a first line saying it is parked), so its keys, and
every phone's, still work when you come back. The plan is high impact, and
without Keep it is all undone.

Which way runs the tunnel is read from the machine: WireGuard while its
profile is up, or while wick's profile file is there and not parked (a
tunnel you turned off is still WireGuard's); Tailscale while it runs. So a
Tailscale that keeps running beside a WireGuard tunnel never takes the job
back by itself.

### WireGuard through NetworkManager

Trade-off: small, fast and standard, with nothing to install (the kernel has
WireGuard and NetworkManager drives it); you hand each other end its keys
yourself, and the last handshake time is not shown, because the only tool that
prints it also prints the private key.

The tunnel is one NetworkManager profile, `wick-wg0`, interface `wg0`, kept in
one file wick writes:
`/etc/NetworkManager/system-connections/wick-wg0.nmconnection`, readable by
its owner only. The private key is made once, from 32 bytes of the kernel's
random source (`od -A n -t x1 -N 32 /dev/urandom`), and lives in that file
alone: never in `tunnel.json`, never on a command line, never on a page. When
the file is written again (a new peer), the key is read back from it.

- Needs: `nmcli` (`apt install network-manager`).
- Reads: NetworkManager's profile list, `ip -j addr` (every other network,
  for the overlap checks), the profile file, the sockets in use (`ss`: a
  listen port another program holds is refused), the running firewall rules
  (`nft -j list ruleset`: a home network another table closes to new
  connections is named), and random bytes only
  while there is no private key yet.
- Its own settings (in `tunnel.json` under `way_settings`): on or off, the
  tunnel's address, the listen port, the other ends, and where other ends
  find the router (Reached at).
- **Pre-shared keys**: an end marked `psk` shares a 32-byte secret with the
  router, mixed into every handshake (the WireGuard paper, section 5.2: an
  extra symmetric layer, in case Curve25519 is ever broken). The router makes
  it from the kernel's random bytes and keeps it only in the profile file
  (`preshared-key`, with `preshared-key-flags=0`: NetworkManager keeps it
  there). It reaches the other end only inside that end's one-time config,
  so only an end the router makes gets one.
- **A phone the router sets up**: write an end as its name, `new` and its
  one address in the tunnel (`phone new 10.8.0.2/32`). The router makes the
  phone's key pair and a pre-shared key from 64 fresh random bytes
  (`od -A n -t x1 -N 64 /dev/urandom`), keeps the phone's public key in
  `tunnel.json` and the profile, and writes the phone's whole config once,
  owner-only, to `/run/wick-tunnel/new-end.conf` (in memory: a restart
  forgets it). The card "A new end's config" then offers to show it **once**:
  you give your password again (unless you gave it in the last few minutes),
  the router shows it as text and as a QR code for the WireGuard app, and
  removes it. Not before Keep (an undo would take the end away again), and
  never to an agent (its token never reaches that page). One new end per
  change.
- Not yet: the handshake time.

### Tailscale (mesh VPN)

Trade-off: no port to open and every device finds every other, even behind
hotel networks; a company's coordination server decides which devices' keys
the router trusts, and the tailscale program must be installed and logged in.

On the board Tailscale runs: `tailscale0`, 100.64.0.10, one other device
(`studio`, which offers an exit node). Tailscale keeps its own routing table
(52) and road rules (priorities 5210 to 5270); the road rules page shows them
and never changes them.

- Needs: `tailscale` (Tailscale's own install instructions).
- Reads: `tailscale status --json`, `tailscale debug prefs` (the current
  preferences; tailscaled removes keys from them; a debug command, so the
  page says so when it cannot read it), `ip -j addr` and the IPv4 routes.
- Its own settings: the exit node, whether to use networks other devices
  offer, which of the router's networks to offer.
- Offering a network also needs approval in Tailscale's admin page.

## What this page shows

- **The tunnel now**: running or not, the kind, the interface, this end's
  addresses, its name (Tailscale) or its public key and port (WireGuard).
  Anything worth knowing (Tailscale's own health messages, a missing file) is
  listed.
- **The other ends**: each one's name, addresses, where it is reached or
  whether it is online, and a note (its key, "offers an exit node", "exit node
  in use").
- **What goes through the tunnel**: each range and where it goes, a full
  tunnel said plainly, and the networks offered.
- **A new end's config**: whose config waits to be shown once, and the link
  to show it (wickd's own card); "waiting" in the first card too.
- The settings form, what this way may read and change, what was read, and
  this guide.

## What this job measures

Each number below is read by the same look as the page and drawn in its **Numbers now**
card, on the concepts page and in MCP's `look`. One that could not be read says "not known"
and why, never a zero. The table is made from the code by the concept test
(`every_chapter_names_each_number_its_job_reports`); its unit is the one read on the
recorded board.

<!-- numbers: made by numbers_part() in packages/router/tests/every_concept_is_explained.rs; a test checks this part -->
| Key | Plain name | Expert term | Unit |
|---|---|---|---|
| `tunnel_up` | Tunnel up | tunnel interface state (WireGuard or Tailscale) | a state, in words |
| `tunnel_peers` | Other ends | peers | count |
| `tunnel_addresses` | Addresses in the tunnel | this end's tunnel addresses | count |
| `tunnel_carries` | Networks it carries | allowed IPs and routes through the tunnel | count |
<!-- end of the numbers -->

Beside them, the page shows these facts: the WireGuard listen port, and each other end's addresses.

## Settings

### Allow carrying all internet traffic

Default: off. Off, a peer with `0.0.0.0/0` (or any range wider
than a /8, or a /16 for IPv6) and a Tailscale exit node are refused, so a
typo cannot send everything through the tunnel. Expert note: full tunnel.

### Most other ends

How many other ends one WireGuard tunnel may list. Unit: peers. Default 64,
range 1 to 1024. Expert note: parameter `most_peers`.

### Tunnel on

WireGuard: on brings the tunnel up now and whenever the router starts. Off
takes it down; anyone coming in through it is cut off. Default: off. Expert
note: interface up, `autoconnect`.

### Tunnel address

WireGuard: this end's address inside the tunnel with the tunnel network's
size, like `10.8.0.1/24`. A private range (10.x, 172.16-31.x, 192.168.x or
`fd00::/8`) that no other network on the router uses. Expert note: interface
address.

### Listen port

WireGuard: the UDP port other ends knock on. Unit: UDP port. Default 51820
(the usual one), range 1 to 65535.
Opening it on the uplink is the gatekeeper's job: when it is on and the
tunnel's connection (`wg0`) is listed in its tunnel zone, it reads this
profile's port from NetworkManager and opens it. A WireGuard connection is
zoned by name like any other; one in no zone is turned away. Expert note:
`ListenPort`. A port another program already holds (read with `ss`: Tailscale's
41641, the name server's 53) is refused, with the program's name.

### Other ends

WireGuard: one per line, a name, the other end's public key, the addresses
it may use (comma-separated whole networks, like `10.8.0.2/32`), and, if the
router should call it, `endpoint <host:port>` and `keepalive <seconds>`:

```
phone hSDwCYkwp1R0i33ctD73Wg2/Og0mOBr066SpjqqbTmo= 10.8.0.2/32
office 3p7bfXt9wbTTW2HC7OQ1Nz+DQ8hbeGdNrfx+FG+IK08= 10.20.0.0/24 endpoint vpn.example.org:51820 keepalive 25
```

Add `psk` at the end of a line for an end that shares a pre-shared key with
the router; only an end the router made has one (an end with its own key is
refused with `psk`, because the key could never reach it).

For a phone the router sets up, write its name, `new` and its one address
inside the tunnel's network, then fill in Reached at:

```
phone new 10.8.0.2/32
```

After the plan, the line reads `phone <its public key> 10.8.0.2/32 psk`, and
its config waits to be shown once (see "The ways"). The config says:

```
[Interface]
PrivateKey = (the phone's own, made on the router)
Address = 10.8.0.2/32

[Peer]
PublicKey = (the router's)
PresharedKey = (the pair's)
Endpoint = (Reached at)
AllowedIPs = 10.8.0.0/24, 10.77.0.0/24
PersistentKeepalive = 25
```

AllowedIPs are the tunnel's network and the home network (`br-wick`); 25
seconds is the keepalive wg(8) calls sensible behind most firewalls. It
names no DNS server: the phone keeps its own.

Names are letters, digits and `-`. Ranges may not overlap each other, the
home network, the uplink, Docker, Tailscale or the tunnel's own other ends.
Expert note: peers, AllowedIPs, Endpoint, PersistentKeepalive,
PresharedKey; a new end in wg-quick format.

### Reached at

Where other ends find this router from the internet, as `name:port` or
`address:port`, like `myhome.duckdns.org:51820` (a public name the Hosting
page keeps pointing at home). Written into a new end's config as its
Endpoint; needed to make one. Behind another router (double NAT, as on the
board's hotel uplink) nothing outside can reach the port. Expert note: the
server's public Endpoint for the peers' configs.

### Road map for the tunnel

WireGuard only: which road map the tunnel's routes go in. 0, the main one:
an end that may use `0.0.0.0/0` then carries all of the router's internet,
which needs "Allow carrying all internet traffic". A number from 1 to 252
(not 52, Tailscale's): a road map of the tunnel's own, so only traffic a
road rule sends there uses it (`10010 from 10.77.0.50/32 use 100 else
block` sends the TV, and stops it when the tunnel is down), and the tunnel
never becomes the router's road out by itself, whatever its ends may use.
For a device with public IPv6 at home, add the same rule for its IPv6
address (the road rules page refuses an IPv4-only kill switch then).
Expert note: `ipv4.route-table` (or `ipv6.route-table`) and
`never-default=true`, and `wireguard.ip4-auto-default-route=false`
(NetworkManager otherwise adds a default route for a `0.0.0.0/0` end).

### Way

Which program runs the tunnel: WireGuard through NetworkManager, or
Tailscale. Choosing the other makes one handover plan (see "The ways").
Always high impact. Default: the way found running when wickd first started;
on a machine where none runs yet, the first that can run here,
`wireguard-nm` (WireGuard through NetworkManager). Expert note: a handover
plan between two ways of one job (architecture O6).

### Exit node

Tailscale: another Tailscale device to send the router's whole internet
through, by its name (`studio`) or Tailscale address. It must offer itself as
an exit node, and "Allow carrying all internet traffic" must be on. Local
networks stay reachable directly. Empty: the router's own uplink. Expert
note: `tailscale set --exit-node`, with `--exit-node-allow-lan-access=true`.

### Use networks other devices offer

Tailscale: when on, the router can reach home networks other Tailscale
devices offer, through them. Default: off. Expert note: `--accept-routes`.

### Networks to offer

Tailscale: this router's own networks that other Tailscale devices may reach
through it, one per line, like `10.77.0.0/24`: whole networks the router is
on, never the uplink's (that is someone else's network). A network that
another program's table closes to new connections from outside is refused,
with the table's name: on the board, NetworkManager's shared mode keeps
`table ip nm-shared-br-wick`, which rejects every new connection into
`br-wick` that did not start there, so other devices would reach the router
and no home device. Take the home network out of shared mode first: the
Home network page leads through the three plans (address pool, address
sharing, then its routed way). Expert note: `--advertise-routes` (subnet
router).

## Exactly what Apply does on the board

Every tunnel step is **high impact**: a tunnel change can cut off anyone who
comes in through it, and a full tunnel carries all the router's traffic.

WireGuard, one step:

1. write `/etc/NetworkManager/system-connections/wick-wg0.nmconnection`
   (mode 0600; the private key shows as `(hidden)`);
2. `nmcli connection reload`;
3. `nmcli connection up wick-wg0` (or `nmcli connection down wick-wg0` to
   turn it off).

Undo puts the old file back (or removes the new one), reloads, and brings the
profile back up (or down) as it was.

With a new end, the same step also writes `/run/wick-tunnel/new-end.conf`
(mode 0600; its private key and pre-shared key show as `(hidden)`, as the
pre-shared keys do in the profile). Undo removes it with the end. When you
show it, wickd removes it through the root helper and writes in the journal
that it was shown (never what).

A handover to WireGuard is one step that runs nothing ("Tailscale keeps
running as it is"), then WireGuard's usual step, which must bring the
tunnel up. A handover to Tailscale first runs, as the WireGuard way, "write
the profile with `autoconnect=false` (parked), reload, `nmcli connection
down wick-wg0`", then Tailscale's step if its preferences change.

Tailscale, one step:
`tailscale set --exit-node <address or ''> --exit-node-allow-lan-access=<true|false> --accept-routes=<true|false> --advertise-routes <ranges or ''>`.
Undo runs the same command with the preferences as they were read.

What you notice: with an exit node or a full tunnel, everything goes through
the far end; if it does not answer, the internet stops until undo. Press Keep
only when it works.

## Safety notes

- The private key is written only into one owner-only file, never shown,
  never logged, never in a plan's text, never on a command line, and the
  `wg show ... dump` command (which prints it) is never used. So are the
  pre-shared keys.
- A phone's private key, made on the router, exists only in its one-time
  config: in memory, owner-only, shown once after the password, then removed;
  never in `tunnel.json`, never on the job's page, never to an agent
  (docs/standard.md J-01, C-12).
- Peers' ranges may not overlap one another or any of the router's networks
  (docs/standard.md J-02, N-04).
- Which home devices a tunnel's other ends may reach, whether they may reach
  the admin doors, and opening the WireGuard port on the uplink, are the
  gatekeeper's: list `wg0` in its tunnel zone; tunnel to home and the admin
  doors over WireGuard are off until you turn them on. While the home
  network is in NetworkManager's shared mode, its table refuses new
  connections into `br-wick` from the tunnel whatever the gatekeeper says;
  the WireGuard plan's notice and this page say so, and point at the Home
  network page, which leads it out of shared mode in three plans.
- Tailscale's coordination server decides which keys the router trusts.

## Sources

- J. A. Donenfeld, "WireGuard: Next Generation Kernel Network Tunnel", NDSS 2017: https://www.wireguard.com/papers/wireguard.pdf (section 5.2, the optional pre-shared symmetric key).
- wg(8) and wg-quick(8): `PresharedKey`, `PersistentKeepalive` ("a sensible interval ... is 25"), the config format the apps import.
- ISO/IEC 18004 (QR code), drawn by the `qrcode` crate 0.15 (error correction level M), as SVG.
- RFC 7748, Elliptic Curves for Security (X25519), section 5 (X25519, with
  the private key's bits clamped), section 5.2 (the test vectors) and
  section 6.1 (the public key is X25519 of 32 random bytes and the base
  point 9): https://www.rfc-editor.org/rfc/rfc7748.html
- RFC 4648, Base64, section 4 (the base 64 alphabet and its `=` padding):
  https://www.rfc-editor.org/rfc/rfc4648.html
- RFC 6598, shared address space, section 7 (`100.64.0.0/10`): https://www.rfc-editor.org/rfc/rfc6598.html
- NetworkManager WireGuard keyfile format: `man nm-settings-keyfile` (`[wireguard]`, `[wireguard-peer.<public key>]`).
- Tailscale, "How Tailscale works", "Mesh networks", "The control plane:
  key exchange and coordination" (the coordination server hands out the
  devices' public keys) and "NAT traversal": https://tailscale.com/blog/how-tailscale-works
- CVE-2024-3661 (TunnelVision): https://nvd.nist.gov/vuln/detail/CVE-2024-3661
- The research notes behind this chapter: `docs/research/networking-sources.md`, section 11.
