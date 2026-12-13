# Sharing one address: NAT

Your internet company usually gives your home one public IPv4 address, yet a dozen devices use the internet at once. The router makes that work by rewriting the sender's address on every packet that leaves and remembering how to undo it for every answer that comes back. This is **network address translation**, NAT. It is clever, nearly universal, and the reason some things on the internet (games, video calls, hosting a server) need extra help.

## Why sharing is needed

IPv4 has 2^32, about 4.3 billion, addresses, and large blocks are reserved or wasted. The regional registries ran out of fresh blocks between 2011 (Asia-Pacific) and 2019 (Europe). There are far more phones, laptops and televisions than addresses. Two answers exist: share addresses (NAT), and move to a much larger address space ([IPv6](/learn/ipv6-addresses)). Most homes use both today.

Inside the home, devices use private addresses from RFC 1918 ([Addresses and subnets](/learn/addresses)), which the public internet never routes. Only the router's uplink has a public address. Without translation, a packet from `192.168.1.20` could reach a server, but the answer would have nowhere to go.

::: quiz
? Why can a packet from a private address not simply be answered?
+ Private addresses are not routed on the public internet
- Servers refuse private addresses on purpose
- Private addresses are encrypted
= RFC 1918 ranges are used by millions of networks at once, so the internet cannot route back to them.
? Which two approaches address IPv4 exhaustion?
+ Sharing addresses with NAT, and moving to IPv6
- Faster cables and more routers
- Shorter DHCP leases and bigger subnets
= NAT stretches IPv4; IPv6 replaces it with a vastly larger space.
:::

## How translation works

::: concept address-sharing

The form used in homes is **NAPT**, network address and port translation (RFC 3022), also called masquerading or "NAT overload". It rewrites both the **source address** and, when needed, the **source port**. Ports are 16-bit numbers that tell apart conversations between programs; one address has 65,535 usable ports per protocol, so thousands of conversations can share it.

When a device sends a packet out, the router:

1. Replaces the source address with its own public address.
2. Keeps the source port if it is free, or picks another one.
3. Records the pair, inside and outside, in its **translation table**, which is part of **connection tracking**: the router's memory of every conversation in flight.

When an answer arrives at the public address and port, the router looks up the table, rewrites the destination back to the inside device's address and port, and forwards it.

### A worked example

The router's public address is `203.0.113.7`. Two devices open web pages at the same time, and both happen to choose source port 51000:

| Inside (device) | Outside (router) | Remote server |
|---|---|---|
| 192.168.1.20 : 51000 | 203.0.113.7 : 51000 | 198.51.100.10 : 443 |
| 192.168.1.31 : 51000 | 203.0.113.7 : 51001 | 198.51.100.10 : 443 |
| 192.168.1.31 : 40122 | 203.0.113.7 : 40122 | 192.0.2.53 : 53 (UDP) |

The second laptop's port was already taken outside, so the router used 51001. When the server answers to port 51001, the table says it belongs to `192.168.1.31:51000`.

```svg
<svg class="diagram" viewBox="0 0 640 230" role="img" aria-label="A packet from 192.168.1.31 port 51000 leaves as 203.0.113.7 port 51001; the reply is translated back using the table">
<defs><marker id="a-nat" viewBox="0 0 10 10" refX="9" refY="5" markerWidth="7" markerHeight="7" orient="auto"><path d="M0 0L10 5L0 10z" class="dg-fill"/></marker></defs>
<rect class="dg-box" x="10" y="70" width="150" height="70" rx="6"/>
<text class="dg-text" x="85" y="98" text-anchor="middle" font-size="13">Laptop</text>
<text class="dg-small" x="85" y="118" text-anchor="middle" font-size="12">192.168.1.31</text>
<rect class="dg-box" x="245" y="50" width="150" height="110" rx="6"/>
<text class="dg-text" x="320" y="78" text-anchor="middle" font-size="13">Router</text>
<text class="dg-small" x="320" y="100" text-anchor="middle" font-size="12">table:</text>
<text class="dg-small" x="320" y="118" text-anchor="middle" font-size="12">.31:51000 = :51001</text>
<text class="dg-small" x="320" y="140" text-anchor="middle" font-size="12">203.0.113.7</text>
<rect class="dg-box" x="480" y="70" width="150" height="70" rx="6"/>
<text class="dg-text" x="555" y="98" text-anchor="middle" font-size="13">Server</text>
<text class="dg-small" x="555" y="118" text-anchor="middle" font-size="12">198.51.100.10</text>
<line class="dg-sent" x1="160" y1="85" x2="243" y2="85" stroke-width="2" marker-end="url(#a-nat)"/>
<line class="dg-sent" x1="395" y1="85" x2="478" y2="85" stroke-width="2" marker-end="url(#a-nat)"/>
<line class="dg-received" x1="480" y1="125" x2="397" y2="125" stroke-width="2" marker-end="url(#a-nat)"/>
<line class="dg-received" x1="245" y1="125" x2="162" y2="125" stroke-width="2" marker-end="url(#a-nat)"/>
<text class="dg-small" x="200" y="190" text-anchor="middle" font-size="12">from .31:51000</text>
<text class="dg-small" x="440" y="190" text-anchor="middle" font-size="12">from 203.0.113.7:51001</text>
<text class="dg-small" x="320" y="215" text-anchor="middle" font-size="12">replies to :51001 are rewritten back to 192.168.1.31:51000</text>
</svg>
```

### Timeouts

The table cannot grow forever, so idle entries are forgotten. TCP has a clear start and end (SYN and FIN), but UDP has none, so the router can only guess from silence. The standards set minimums: RFC 5382 asks that an established TCP mapping last at least 2 hours and 4 minutes of idleness, and RFC 4787 asks at least 2 minutes for UDP, with 5 recommended. If a mapping is forgotten too early, a quiet connection (an idle SSH session, a chat app waiting for messages) silently dies. That is why many apps send small **keepalive** packets.

### How this router does it

The Address sharing page (NAT) shows which networks are shared through which uplink, and the router's conversation timers for established TCP, answered UDP and unanswered UDP, each compared with what the standards ask. It reads those timers and does not change them. It uses the uplink's address at that moment, so a new address from the provider needs no change. It loads no protocol helpers that rewrite traffic inside packets, so VPN protocols such as IPsec and WireGuard pass as they are. IPv6 is never shared: each device has its own address. Its "Fix the packet size" switch is explained below.

::: try
Open /c/address-sharing and compare the established-TCP timer with the 2 hours 4 minutes RFC 5382 asks for.
:::

::: quiz
? Two devices both use source port 51000 to the same server. What does NAPT do?
+ Gives one of them a different outside port
- Drops the second connection
- Gives the second device a second public address
= Port translation keeps outside port numbers unique on the shared address.
? What happens if a UDP mapping times out while a game is idle?
+ Later replies from the server have nowhere to go and are dropped
- The game moves to IPv6
- The router renews it automatically
= Once forgotten, an incoming packet matches no entry.
? What does RFC 5382 ask for an established TCP mapping?
+ At least 2 hours 4 minutes of idleness
- At least 30 seconds
- Forever
= REQ-5 sets 7440 seconds as the minimum.
:::

## Why outside cannot call in

NAT creates table entries only when an inside device starts a conversation. A packet that arrives from the internet unasked, say a friend trying to join your game server, matches no entry, so the router does not know which device to send it to and drops it. That is a side effect, not a security feature in itself; the real protection is the firewall ([Firewall](/learn/firewall)), but NAT does make inbound connections impossible without help.

The help is **port forwarding**: a fixed rule saying "anything arriving at outside port 25565 goes to `192.168.1.40:25565`" ([Port forwarding](/learn/port-forwarding)). Some devices ask the router to open such doors automatically with protocols like UPnP IGD or PCP (RFC 6887). Peer-to-peer apps also use **hole punching**: both sides send out first so that each router creates a mapping the other can reach.

## Double NAT and carrier-grade NAT

Sometimes there are two translators in a row. If your router plugs into an internet company's box that is itself a router, your router's uplink gets a private address and the traffic is translated twice: **double NAT**. Many providers also run **carrier-grade NAT** (CGNAT): they share one public address among many customers and give each home an address from `100.64.0.0/10` (RFC 6598).

Ordinary browsing works fine through double NAT. What breaks is anything inbound: a port forwarding rule on your router cannot help, because the outer translator, which you do not control, has no rule. The ways out are to put the provider's box in bridge mode, ask the provider for a public address, use IPv6, or reach your home through an outbound tunnel ([VPN](/learn/vpn)).

::: quiz
? Your uplink address is 100.72.14.9. What does that tell you?
+ Your provider uses carrier-grade NAT
- You have a public address
- Your router is broken
= 100.64.0.0/10 is the shared address space for CGNAT.
? Why does port forwarding fail behind CGNAT?
+ The provider's translator, which you cannot configure, drops the inbound packets first
- Port forwarding only works on IPv6
- Ports above 1024 are blocked
= Inbound traffic must pass the outer NAT before your rule ever sees it.
:::

## Packet size and MSS clamping

Every link has an MTU, its largest packet ([Layers, cables and frames](/learn/layers-and-links)). Ethernet allows 1500 bytes. PPPoE, used on many DSL and fibre lines, adds 8 bytes of its own, so the uplink can carry only 1492. VPN tunnels shrink it further.

A TCP connection agrees on its largest segment of data, the **MSS** (maximum segment size), in the opening SYN packets. Each side offers its own link's MTU minus 40 bytes of IPv4 and TCP headers: 1460 on Ethernet. Neither end knows the uplink is smaller. Normally, a router that cannot forward a too-large packet sends back an ICMP "fragmentation needed" message and the sender shrinks (path MTU discovery, RFC 1191). If those ICMP messages are filtered somewhere, big packets vanish silently: small pages load, large ones hang. This is a **PMTU black hole**.

**MSS clamping** fixes it at the router: as a SYN passes through, the router lowers the MSS it carries to fit the uplink, 1452 for PPPoE (1492 minus 40). Both ends then send packets small enough from the start.

::: quiz
? What MSS fits a PPPoE uplink for IPv4?
- 1460
+ 1452
- 1500
= 1492 minus 20 bytes of IPv4 header and 20 of TCP header is 1452.
? A site's front page loads, but large downloads hang. What is a likely cause?
+ A path MTU black hole
- The DHCP lease expired
- The Wi-Fi channel overlaps
= Large packets are dropped silently when ICMP "too big" messages are blocked.
:::

## Check yourself

::: quiz
? What does NAPT rewrite on outgoing packets?
+ The source address and, if needed, the source port
- The destination address only
- The packet's content
= Home NAT rewrites the sender's address and port.
? Which RFC defines the 100.64.0.0/10 shared address space?
- RFC 1918
+ RFC 6598
- RFC 3022
= RFC 6598 reserves 100.64/10 for carrier-grade NAT.
? Why does NAT alone block unsolicited inbound connections?
+ No table entry tells the router which inside device should get them
- NAT encrypts the home network
- NAT checks a password
= Entries are made by outgoing traffic; unasked packets match none.
:::
