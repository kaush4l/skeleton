# Tunnels and VPNs

A tunnel lets a packet travel inside another packet. Add encryption, and the inner packet crosses the public internet sealed, readable only at the far end: a **virtual private network (VPN)**. With one, your phone in a café can reach the printer at home as if it were on the home Wi-Fi, or the router can send some traffic out of a distant exit instead of its own uplink. This chapter explains encapsulation, the main shapes of VPN, WireGuard as a protocol, mesh networks, and, most importantly, what a VPN does and does not hide.

## Encapsulation inside encryption

Every packet is already layers inside layers (see [/learn/layers-and-links](/learn/layers-and-links)). A tunnel adds one more turn: take a whole IP packet, encrypt it, and put the result as the payload of a new, outer packet addressed from one tunnel end to the other. On the way, routers see only the outer header: two tunnel endpoints exchanging UDP. At the far end the outer packet is removed, the inner one decrypted, checked, and forwarded as if it had arrived on a local interface.

```svg
<svg class="diagram" viewBox="0 0 640 230" role="img" aria-label="Encapsulation: an inner IP packet is encrypted and carried inside an outer IP and UDP packet between the two tunnel ends">
<rect class="dg-box" x="20" y="20" width="600" height="44" rx="5"/>
<text class="dg-small" x="30" y="16" font-size="12">inner packet, as the phone sent it</text>
<text class="dg-text" x="90" y="47" text-anchor="middle" font-size="13">IP 10.8.0.2 to 10.77.0.30</text>
<line class="dg-muted" x1="180" y1="20" x2="180" y2="64"/>
<text class="dg-text" x="400" y="47" text-anchor="middle" font-size="13">TCP + data (print job)</text>
<rect class="dg-box" x="20" y="110" width="600" height="60" rx="5"/>
<text class="dg-small" x="30" y="104" font-size="12">outer packet, what the café network sees</text>
<text class="dg-text" x="80" y="145" text-anchor="middle" font-size="12">outer IP</text>
<line class="dg-muted" x1="140" y1="110" x2="140" y2="170"/>
<text class="dg-text" x="175" y="145" text-anchor="middle" font-size="12">UDP</text>
<line class="dg-muted" x1="210" y1="110" x2="210" y2="170"/>
<text class="dg-text" x="245" y="145" text-anchor="middle" font-size="12">tunnel hdr</text>
<rect class="dg-accent" x="290" y="118" width="320" height="44" rx="4" fill="none" stroke-width="2"/>
<text class="dg-text" x="450" y="145" text-anchor="middle" font-size="13">encrypted inner packet</text>
<text class="dg-small" x="20" y="200" font-size="12">Outer IP: phone's café address to the router's public address.</text>
<text class="dg-small" x="20" y="220" font-size="12">Everything inside the accent box is sealed and authenticated.</text>
</svg>
```

Two costs follow. Each packet carries extra headers, so the inner packets must be smaller: WireGuard adds 60 bytes over IPv4 and 80 over IPv6, which is why a tunnel interface usually has an MTU of 1420 on a 1500-byte link. And every packet is encrypted and decrypted, which uses processor time on a small router.

## Shapes of VPN

**Remote access**: one device (a phone, a laptop) joins a network from far away. The phone gets an address inside the tunnel's range, and the home network becomes reachable through it.

**Site-to-site**: two routers join two whole networks, say your home and a relative's, so every device on each side can reach the other. Each router routes the other network's prefix into the tunnel (see [/learn/routing](/learn/routing)); the two ranges must not overlap.

Then the question of what goes in:

- **Split tunnel**: only the listed ranges go through the tunnel (the home network, say); everything else uses the normal internet. Light, and the internet keeps working if the tunnel drops.
- **Full tunnel**: everything goes through (`0.0.0.0/0` and `::/0`), so all internet traffic leaves from the far end. Useful on untrusted Wi-Fi or to appear elsewhere; but if the far end stops answering, the internet stops, and if the tunnel drops without a kill switch, traffic may leak out the normal way (see the policy routing section of [/learn/routing](/learn/routing)).

## WireGuard as a protocol

::: concept tunnel

WireGuard is a small modern VPN protocol, in the Linux kernel since version 5.6. Its design choices make it easy to reason about:

- **Keys, not passwords.** Each end has a **private key** (32 random bytes, never leaves that device) and a **public key** derived from it (Curve25519). Both are written as 44 base64 characters. You give each side the other's public key. There are no user names, certificates or cipher negotiation: the cryptography is fixed (the Noise IK handshake, Curve25519, ChaCha20-Poly1305, BLAKE2s), so there is nothing to misconfigure.
- **Peers and allowed IPs.** Each other end is a **peer**: its public key plus its **AllowedIPs**, a list of address ranges. That list works both ways, called **cryptokey routing**: packets for those ranges are sent to that peer, and packets from that peer are accepted only if their inner source address is in its list. So two peers' ranges must never overlap.
- **UDP only.** It runs over UDP, on a port you choose (51820 is customary). It is silent: a packet that does not carry a valid handshake for a known key gets no reply at all, so a scanner cannot tell a WireGuard port is there.
- **Roaming.** A peer's outside address is learned from the last authenticated packet, so a phone moving from Wi-Fi to mobile data keeps its tunnel. A keepalive every 25 seconds or so keeps a NAT on the path from forgetting the flow.
- **Fresh keys.** The handshake is repeated about every two minutes, so session keys change constantly (forward secrecy).

How this router does it: the Tunnel page (VPN) can run a WireGuard tunnel or a mesh overlay, one at a time, and hands the job from one to the other in a single plan. It works out public keys with an audited library rather than its own cryptography and never shows a private key. Each phone or remote site is listed as another end with its tunnel address and where it is reached. A full tunnel has its own switch because it can take the whole internet away if the far end fails. The page also warns when the uplink's network pushes routes by DHCP that could pull traffic out of a tunnel (TunnelVision, CVE-2024-3661).

::: try
Open `/c/tunnel` and read which way runs the tunnel now, the tunnel's own address, and whether it is a full or split tunnel.
:::

::: quiz
? A peer's AllowedIPs is 10.8.0.2/32. A packet from that peer has inner source 10.8.0.9. What happens?
+ It is dropped, because the source is not in the peer's allowed list
- It is accepted, since the key is valid
- It is forwarded to the internet
= Cryptokey routing: a peer may only send from its own allowed ranges.
? What do you give the other end of a WireGuard tunnel?
- Your private key
+ Your public key
- A password
= The private key never leaves its device; the public key identifies you.
? Why does a scanner usually not notice a WireGuard port?
+ It never replies to packets without a valid handshake
- It uses TCP port 443
- It changes port every minute
= WireGuard stays silent to unauthenticated packets.
:::

## Mesh and overlay networks

Hand-made WireGuard needs every pair of devices to know each other's keys and addresses, and at least one side reachable from the internet. **Overlay** or **mesh** VPNs automate this. Generically they have:

- a **coordination server** that each device logs in to; it hands out every device's public key and current addresses. Your traffic does not pass through it, but it decides which keys your devices trust, so you are trusting its operator;
- **NAT traversal**: two devices behind NAT both send to each other's observed outside address at about the same time, so each NAT sees an outgoing flow and lets the reply in (**hole punching**). When that fails, as with some strict NATs, traffic goes through a **relay** server, still encrypted end to end;
- **exit nodes**: a member that offers to be the far end of a full tunnel for the others;
- **subnet routes**: a member (such as a home router) that offers its whole local network to the mesh, so devices without the software can still be reached.

Many overlays give devices addresses from the shared address space 100.64.0.0/10 (RFC 6598), which can clash with a carrier-grade NAT uplink using the same range. Because the home side connects outward, an overlay works even behind carrier-grade NAT, where a port forward cannot (see [/learn/port-forwarding](/learn/port-forwarding)).

```svg
<svg class="diagram" viewBox="0 0 640 230" role="img" aria-label="A mesh: a coordination server hands out keys, while phone, laptop and home router connect directly to each other">
<rect class="dg-box" x="240" y="15" width="160" height="44" rx="6"/>
<text class="dg-text" x="320" y="42" text-anchor="middle" font-size="13">coordination</text>
<rect class="dg-box" x="30" y="150" width="130" height="44" rx="6"/>
<text class="dg-text" x="95" y="177" text-anchor="middle" font-size="13">phone</text>
<rect class="dg-box" x="255" y="150" width="130" height="44" rx="6"/>
<text class="dg-text" x="320" y="177" text-anchor="middle" font-size="13">laptop</text>
<rect class="dg-box" x="480" y="150" width="140" height="44" rx="6"/>
<text class="dg-text" x="550" y="170" text-anchor="middle" font-size="13">home router</text>
<text class="dg-small" x="550" y="186" text-anchor="middle" font-size="12">subnet route</text>
<line class="dg-muted" x1="280" y1="59" x2="110" y2="150" stroke-dasharray="4 4"/>
<line class="dg-muted" x1="320" y1="59" x2="320" y2="150" stroke-dasharray="4 4"/>
<line class="dg-muted" x1="360" y1="59" x2="530" y2="150" stroke-dasharray="4 4"/>
<line class="dg-accent" x1="160" y1="172" x2="255" y2="172" stroke-width="2"/>
<line class="dg-accent" x1="385" y1="172" x2="480" y2="172" stroke-width="2"/>
<path class="dg-accent" d="M95 194 Q320 240 550 194" fill="none" stroke-width="2"/>
<text class="dg-small" x="20" y="100" font-size="12">dashed: keys and addresses</text>
<text class="dg-small" x="20" y="118" font-size="12">solid: encrypted traffic, direct</text>
</svg>
```

::: quiz
? Does your traffic pass through a mesh VPN's coordination server?
- Yes, always
+ No, it only distributes keys and addresses; traffic goes directly or via a relay
= The coordination server is a control plane; trusting it still matters, because it chooses which keys you trust.
:::

## What a VPN hides, and from whom

A VPN moves trust; it does not create privacy from nothing.

| Who | Without a VPN sees | With a full tunnel sees |
|---|---|---|
| Café Wi-Fi, your provider | every destination address, DNS questions if unencrypted, site names in TLS handshakes | only that you talk to the tunnel's far end, how much and when |
| The far end (your home, or a VPN company) | nothing | everything the café used to see |
| The websites you visit | your public address | the far end's address |
| The websites, still | your logins, cookies, browser fingerprint | the same: a VPN does not hide who you are once you sign in |

It does not encrypt beyond the far end: from there, traffic travels as it would have anyway, so a site still needs HTTPS (see [/learn/tls-and-admin](/learn/tls-and-admin)). Name lookups must go through the tunnel too, or they leak (a **DNS leak**). And a split tunnel hides only what it carries.

## Check yourself

::: quiz
? With a full tunnel to home from a café, who can see which sites you visit?
- The café Wi-Fi
+ Your home connection's side, the far end of the tunnel
- Nobody at all
= The café sees only the tunnel; the far end and beyond see the traffic as usual.
? Which tunnel keeps working for the rest of the internet if the far end goes down?
+ A split tunnel
- A full tunnel
= Only the listed ranges use a split tunnel; everything else goes out normally.
? Why does WireGuard reduce the inner MTU, often to 1420?
- Encryption doubles every packet
+ The outer IP, UDP and WireGuard headers take room in each 1500-byte packet
- UDP cannot carry more than 1420 bytes
= 60 bytes over IPv4 (80 over IPv6) of headers must fit too.
:::
