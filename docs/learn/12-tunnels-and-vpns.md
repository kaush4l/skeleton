# Lesson 12: Tunnels and VPNs

You will learn: what a tunnel is, how two keys let two ends trust each other, which
traffic goes through a tunnel and which does not, how Tailscale finds your devices
even behind a hotel's router, and why a tunnel is the way home when no door can
open.

## The story

Imagine a secret underground pipe between your home and somewhere far away.
Letters sent through the pipe travel under the busy streets of the internet, and
nobody up there can read them or even tell what is inside. Only the two ends of the
pipe have the keys.

With such a pipe, your phone in a café can reach the printer at home as if it were
on the home Wi-Fi. Or the router can send some of its own traffic out at the far end
of the pipe instead of out of its own uplink.

Each end of the pipe has two keys. The **private key** stays at that end, always,
and is never shown to anyone. The **public key** is made from it and handed to the
other end. It is like a padlock you give away: anyone can see it, but only the
private key fits it, so the other end can tell it is really talking to you.

In the lab, the router already has such a pipe: Tailscale, to the owner's computer
`studio`. That pipe is how the owner reaches the router from far away, because the
hotel's router in front lets no stranger's knock through (Lesson 9).

## The real words

- A **tunnel** (**VPN**, virtual private network) is a private, encrypted road
  between two places over the internet. Each message is sealed and put inside an
  ordinary-looking message for the other end.
- An **other end** (**peer**) is one device at the far end of a tunnel, known by its
  public key and the addresses it may use.
- **WireGuard** is a small, modern tunnel built into the Linux kernel. Each peer has
  a list of **allowed addresses** (**AllowedIPs**): where the router sends traffic for
  that peer, and the only sender addresses it accepts from it (**cryptokey routing**).
- A **pre-shared key** (**WireGuard PresharedKey**) is a 32-byte secret one pair of
  ends share, mixed into every handshake: an extra lock, in case the main key maths is
  ever broken.
- A **new end** (**router-generated peer**) is a tunnel end, such as a phone, whose
  keys the router makes. Its config is a **one-time config** (**ephemeral peer
  config**): shown once, after your password, then forgotten.
- A **split tunnel** carries only the listed ranges. A **full tunnel** (AllowedIPs
  `0.0.0.0/0` and `::/0`, or an exit node) carries all of the router's internet
  traffic.
- **Tailscale** is a mesh of WireGuard tunnels between all of one owner's devices. A
  device can offer itself as an **exit node**: another Tailscale device the router's
  whole internet goes out through. A device can also offer the networks behind it
  (**subnet routes**), so the other ends reach them through it.
- A **parked tunnel** (**WireGuard profile kept with `autoconnect=false`**) is a
  WireGuard tunnel kept only for its keys after the job was handed back to Tailscale.
- The **admin tunnels** are the tunnel connections whose devices may reach SSH and
  the router's pages (Tailscale's `tailscale0` at first).
- A **kill switch** stops traffic meant for the tunnel when the tunnel is down, so it
  never leaves the normal way (Lesson 8's "else block").

## A picture: a letter inside a letter

```text
 phone in a café                     the internet                       the router
 (10.8.0.2 inside the tunnel)                                           (wg0, 10.8.0.1)
   +---------------------------+                                        +-----------+
   | to 10.77.0.150 (printer)  |  sealed with the pair's keys           | unseal,   |
   | "print this"              |  ---------------------------------->   | check the |
   +---------------------------+  outer envelope: phone's café address  | sender is |
                                  -> router's address, UDP door 51820   | 10.8.0.2, |
                                                                        | pass it on|
 the café can see: "something to that address, door 51820"              +-----------+
 the café cannot see: the printer, the words, anything inside
```

## How it really works

- **Keys.** A WireGuard private key is 32 random bytes, "clamped" as the X25519
  maths needs; the public key is X25519 of the private key and the number 9. Both are
  written in base64: 44 characters. The board has no `wg` tool, so wickd works out
  the public key itself, with an audited Rust library (wick never writes its own
  cryptography).
- **Where the private key lives.** The router's private key is made once from 32
  bytes of the kernel's random source and lives only in the tunnel's NetworkManager
  profile file, readable by its owner only: never in `tunnel.json`, never on a
  command line, never on a page.
- **WireGuard runs over UDP**, on door 51820 unless you choose another. Opening that
  door on the uplink is the gatekeeper's job: list `wg0` in its tunnel zone.
- **Split or full.** A peer allowed `0.0.0.0/0`, or any range wider than a /8 (a /16
  for IPv6), and a Tailscale exit node are refused unless **Allow carrying all
  internet traffic** is on, so a typo cannot send everything through the tunnel. If
  the far end of a full tunnel stops answering, the internet stops.
- **The tunnel's own road map.** WireGuard's routes can go into a map of their own
  (1 to 252, not 52, Tailscale's), so only traffic a road rule sends there uses the
  tunnel: `10010 from 10.77.0.50/32 use 100 else block` sends the TV, and stops it
  when the tunnel is down.
- **Tailscale** finds devices through address sharing without opening doors. A
  company's coordination server hands out the devices' public keys, so it decides
  whom the router trusts. Devices get addresses from `100.64.0.0/10` and
  `fd7a:115c:a1e0::/48`. On the board Tailscale keeps map 52 and rules 5210 to 5270.
- **Handing over.** The two ways (WireGuard through NetworkManager, Tailscale) hand
  the job to each other in one plan. Tailscale keeps running untouched (it may be your
  way in); handing back to Tailscale parks the WireGuard profile.
- **TunnelVision.** Routes a network pushes by DHCP (option 121) can pull traffic out
  of a tunnel (CVE-2024-3661); the Uplink page warns when the uplink's network sends
  any.

## Try it in the lab

1. Open **Tunnel** (<http://127.0.0.1:8199/c/tunnel>). **How this job is done** shows
   both ways: "WireGuard through NetworkManager" (available) and "Tailscale (mesh
   VPN)" (in use), each with its trade-off.
   <!-- lab: tunnel -->
2. **The tunnel now** says **running Tailscale**: interface `tailscale0`, this end's
   addresses `100.64.0.10, fd7a:115c:a1e0::10`, its name
   `wick-board.example.ts.net`.
   <!-- lab: tunnel -->
3. **The other ends** lists `studio`, `100.71.1.33, fd7a:115c:a1e0::4701:121`,
   online, "offers an exit node". **What goes through the tunnel** says "Nothing but
   traffic between the tunnel's own ends": a split tunnel.
   <!-- lab: tunnel -->
4. In the form, type `studio` as the **Exit node** and press **Check and show the
   plan**. Refused: "Using studio as the exit node would send all of the
   router's internet traffic through the tunnel." It asks you to turn on **Allow
   carrying all internet traffic** if you mean it.
   <!-- lab: tunnel | ts_exit_node=studio -->
5. Open **Advanced details**, turn that switch on too, and check again. Now there is a plan: "Send the router's
   internet out through the exit node studio" (high impact), running
   `tailscale set --exit-node 100.71.1.33 --exit-node-allow-lan-access=true ...`, and
   "Press Keep only if the internet works."
   <!-- lab: tunnel | ts_exit_node=studio | full_tunnel_allowed=on -->
6. Start again from the page. Under **Advanced details**, choose **Way: WireGuard
   through NetworkManager**, turn **Tunnel on** (each of its fields says it is only for
   this way, "used when you choose it under Way"), set **Tunnel address** `10.8.0.1/24`, **Other ends**
   `phone new 10.8.0.2/32`, **Reached at** `myhome.example.org:51820`, and check. Step
   1, the old way: "Tailscale keeps running as it is" (low impact). Step 2, the new way:
   "Write the tunnel's profile (wick-wg0, 1 other ends) and bring the tunnel up" (high
   impact). In the file, `private-key=(hidden)`, `allowed-ips=10.8.0.2/32;` and
   `preshared-key=(hidden)`: secrets are never shown. The notice says the phone's
   config "waits on the Tunnel page: shown once, after your password, then removed".
   <!-- lab: tunnel | way=wireguard-nm | wg_on=on | wg_address=10.8.0.1/24 | wg_peers=phone new 10.8.0.2/32 | wg_reached_at=myhome.example.org:51820 -->
7. Open **Hosting** and read **Reach from outside**: "A door open to everyone ...
   cannot work here" (double NAT), "A private tunnel ... running".
   <!-- lab: hosting -->

## Look at the code

The router's private key has a type of its own, in
[`packages/router/src/jobs/tunnel/keys.rs`](../../packages/router/src/jobs/tunnel/keys.rs):

```rust
/// The router's own private key. Never printed, never serialized.
#[derive(Clone, PartialEq, Eq)]
pub struct PrivateKey([u8; 32]);
```

- `[u8; 32]` is exactly 32 bytes. A `PrivateKey` holds them, and nothing else can
  pretend to be one.
- "Never serialized": the type has no way to be written into a settings file. Rust
  checks this when the program is built: code that tried would not compile.

Working out the public key is one line in the same file:

```rust
    /// The public key that belongs to it.
    pub fn public(&self) -> PublicKey {
        PublicKey(base64(&x25519(self.0, BASE_POINT)))
    }
```

Read it from the inside out: take the private bytes (`self.0`), run the X25519
function with the base point (the number 9), write the answer in base64, and call
that a `PublicKey`. `&self` means the function only looks at the key: it borrows it
and gives it back, it never takes or changes it.

Before a key is kept, its bits are "clamped":

```rust
fn clamp(mut k: [u8; 32]) -> [u8; 32] {
    k[0] &= 248;
    k[31] &= 127;
    k[31] |= 64;
    k
}
```

`&= 248` clears the three lowest bits of the first byte; `&= 127` clears the top bit
of the last byte; `|= 64` sets the bit below it. That is the key format RFC 7748 and
`wg genkey` use. The maths itself is not written here: the file's own comment says why
it comes from the audited `x25519-dalek` library ("A home-made curve can be right on
every test vector and still leak the key through its timing").

## What wick cannot do

- **OpenVPN and IPsec** are not ways of this job: WireGuard and Tailscale do the same
  job with less code; `openvpn` is not on the board.
- WireGuard's **last handshake time** is not shown: the only tool that prints it also
  prints the private key.
- On the board, tunnel devices reach the router but no home device, while
  NetworkManager's shared table turns away every new connection into `br-wick`.
- Behind double NAT, nothing outside can reach WireGuard's door either; Tailscale
  works there because it finds its way out from inside.

## Quiz

1. Which key may you give away, and which must never leave its end?
2. A peer's allowed addresses are `10.8.0.2/32`. A packet arrives through the tunnel
   from that peer with the sender `10.77.0.9`. What does WireGuard do?
3. What is the difference between a split tunnel and a full tunnel?
4. Why is "Allow carrying all internet traffic" off unless you turn it on?
5. The hotel's router lets no stranger in. How does the owner still reach the router?

## For grown-ups

- WireGuard: J. A. Donenfeld, "WireGuard: Next Generation Kernel Network Tunnel", NDSS
  2017: section 2 (cryptokey routing), section 5 (protocol; 5.2, the optional
  pre-shared key). Noise IK handshake, ChaCha20-Poly1305.
- X25519 and clamping: RFC 7748, section 5 (decodeScalar25519) and section 4.1 (base
  point u = 9). Base64: RFC 4648, section 4.
- Tailscale: "How Tailscale works" and "How NAT traversal works" (tailscale.com
  blog). Shared address space: RFC 6598.
- TunnelVision: CVE-2024-3661; DHCP classless static routes: RFC 3442.
- Manual chapters: `docs/manual/tunnel.md`, `docs/manual/hosting.md` ("Reach from
  outside"), `docs/manual/gatekeeper.md` (tunnel zone, admin tunnels); research
  notes: `docs/research/networking-sources.md`, section 11. No hand-written
  cryptography: architecture A27.

## Answers

1. The public key may be given away. The private key never leaves its end.
2. It drops it: `10.77.0.9` is not one of that peer's allowed addresses, and
   WireGuard accepts only those as senders (cryptokey routing).
3. A split tunnel carries only the listed ranges; everything else goes out the
   normal way. A full tunnel carries all internet traffic.
4. So a typo (or a peer allowed `0.0.0.0/0`) cannot send all of the router's
   internet through the tunnel by accident. If the far end stopped answering, the
   whole home would lose the internet.
5. Through the tunnel: Tailscale (`tailscale0`) reaches out from inside, so it works
   behind the hotel's router, and the gatekeeper lets `tailscale0` reach the admin
   doors.
