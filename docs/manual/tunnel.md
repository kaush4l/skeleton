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

One way does the job at a time: the one wickd found running when it
first started (or, when none was running, the first that can run here).
The form offers no way choice. Switching needs a handover plan (stop one
program, start the other), which is not written yet, so it is not
offered; a settings file edited by hand to name the other way is
refused, and the page says why (architecture A31).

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
  for the overlap checks), the profile file, and random bytes only while
  there is no private key yet.
- Its own settings (in `tunnel.json` under `way_settings`): on or off, the
  tunnel's address, the listen port, the other ends.
- Not yet: pre-shared keys, showing a phone's whole configuration (or a QR
  code) once, and the handshake time.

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
- The settings form, what this way may read and change, what was read, and
  this guide.

## Settings

### Allow carrying all internet traffic

Off unless you turn it on. Off, a peer with `0.0.0.0/0` (or any range wider
than a /8, or a /16 for IPv6) and a Tailscale exit node are refused, so a
typo cannot send everything through the tunnel. Expert note: full tunnel.

### Most other ends

How many other ends one WireGuard tunnel may list (1 to 1024, 64 unless you
change it). Expert note: parameter `most_peers`.

### Tunnel on

WireGuard: on brings the tunnel up now and whenever the router starts. Off
takes it down; anyone coming in through it is cut off. Expert note:
interface up, `autoconnect`.

### Tunnel address

WireGuard: this end's address inside the tunnel with the tunnel network's
size, like `10.8.0.1/24`. A private range (10.x, 172.16-31.x, 192.168.x or
`fd00::/8`) that no other network on the router uses. Expert note: interface
address.

### Listen port

WireGuard: the UDP port other ends knock on, 51820 unless you choose another.
Opening it on the uplink is the gatekeeper's job: when it is on and the
tunnel's connection (`wg0`) is listed in its tunnel zone, it reads this
profile's port from NetworkManager and opens it. A WireGuard connection is
zoned by name like any other; one in no zone is turned away. Expert note:
`ListenPort`.

### Other ends

WireGuard: one per line, a name, the other end's public key, the addresses
it may use (comma-separated whole networks, like `10.8.0.2/32`), and, if the
router should call it, `endpoint <host:port>` and `keepalive <seconds>`:

```
phone hSDwCYkwp1R0i33ctD73Wg2/Og0mOBr066SpjqqbTmo= 10.8.0.2/32
office 3p7bfXt9wbTTW2HC7OQ1Nz+DQ8hbeGdNrfx+FG+IK08= 10.20.0.0/24 endpoint vpn.example.org:51820 keepalive 25
```

Names are letters, digits and `-`. Ranges may not overlap each other, the
home network, the uplink, Docker, Tailscale or the tunnel's own other ends.
Expert note: peers, AllowedIPs, Endpoint, PersistentKeepalive.

### Exit node

Tailscale: another Tailscale device to send the router's whole internet
through, by its name (`studio`) or Tailscale address. It must offer itself as
an exit node, and "Allow carrying all internet traffic" must be on. Local
networks stay reachable directly. Empty: the router's own uplink. Expert
note: `tailscale set --exit-node`, with `--exit-node-allow-lan-access=true`.

### Use networks other devices offer

Tailscale: when on, the router can reach home networks other Tailscale
devices offer, through them. Expert note: `--accept-routes`.

### Networks to offer

Tailscale: this router's own networks that other Tailscale devices may reach
through it, one per line, like `10.77.0.0/24`: whole networks the router is
on, never the uplink's (that is someone else's network). A network that
another program's table closes to new connections from outside is refused,
with the table's name: on the board, NetworkManager's shared mode keeps
`table ip nm-shared-br-wick`, which rejects every new connection into
`br-wick` that did not start there, so other devices would reach the router
and no home device. Share the home network with wick's own table (Address
sharing) first. Expert note: `--advertise-routes` (subnet router).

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

Tailscale, one step:
`tailscale set --exit-node <address or ''> --exit-node-allow-lan-access=<true|false> --accept-routes=<true|false> --advertise-routes <ranges or ''>`.
Undo runs the same command with the preferences as they were read.

What you notice: with an exit node or a full tunnel, everything goes through
the far end; if it does not answer, the internet stops until undo. Press Keep
only when it works.

## Safety notes

- The private key is written only into one owner-only file, never shown,
  never logged, never in a plan's text, never on a command line, and the
  `wg show ... dump` command (which prints it) is never used.
- Peers' ranges may not overlap one another or any of the router's networks
  (docs/standard.md J-02, N-04).
- Which home devices a tunnel's other ends may reach, whether they may reach
  the admin doors, and opening the WireGuard port on the uplink, are the
  gatekeeper's: list `wg0` in its tunnel zone; tunnel to home and the admin
  doors over WireGuard are off until you turn them on. While the home
  network is in NetworkManager's shared mode, its table refuses new
  connections into `br-wick` from the tunnel whatever the gatekeeper says;
  the WireGuard plan's notice and this page say so.
- Tailscale's coordination server decides which keys the router trusts.

## Sources

- J. A. Donenfeld, "WireGuard: Next Generation Kernel Network Tunnel", NDSS 2017: https://www.wireguard.com/papers/wireguard.pdf
- RFC 7748, Elliptic Curves for Security (X25519): https://www.rfc-editor.org/rfc/rfc7748.html
- RFC 4648, Base64: https://www.rfc-editor.org/rfc/rfc4648.html
- RFC 6598, shared address space: https://www.rfc-editor.org/rfc/rfc6598.html
- NetworkManager WireGuard keyfile format: `man nm-settings-keyfile` (`[wireguard]`, `[wireguard-peer.<public key>]`).
- Tailscale, "How Tailscale works": https://tailscale.com/blog/how-tailscale-works
- CVE-2024-3661 (TunnelVision): https://nvd.nist.gov/vuln/detail/CVE-2024-3661
- The research notes behind this chapter: `docs/research/networking-sources.md`, section 11.
