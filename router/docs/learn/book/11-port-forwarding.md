# Port forwarding: a door from outside

Address sharing lets every home device reach out to the internet through one public address (see [/learn/nat](/learn/nat)), and the firewall turns away every conversation a stranger starts (see [/learn/firewall](/learn/firewall)). Together that is safe, and it is also a wall: a game console that needs friends to connect in, or a camera you want to see from work, cannot be reached. **Port forwarding** cuts one deliberate door in that wall. This chapter explains ports, how the door works, its sharp edges, and when it cannot work at all.

## Ports: flat numbers in one building

An IP address gets a packet to a machine. A **port** gets it to one program on that machine. Think of the address as a building and the port as a flat number. The two common transport protocols each have their own set of ports, numbered 0 to 65535 (16 bits): **TCP** (reliable, ordered streams: web, mail, remote shells) and **UDP** (single datagrams: DNS, games, voice, WireGuard). TCP port 80 and UDP port 80 are different doors.

RFC 6335 splits the range in three:

| Range | Name | Examples |
|---|---|---|
| 0 to 1023 | system (well-known) ports | 22 SSH, 53 DNS, 80 HTTP, 443 HTTPS |
| 1024 to 49151 | user (registered) ports | 3074 game consoles, 8080 alternative web |
| 49152 to 65535 | dynamic (private) ports | chosen at random by clients for each outgoing connection |

A connection is named by five things: protocol, source address, source port, destination address, destination port. That **5-tuple** is what connection tracking remembers.

::: quiz
? Are TCP port 53 and UDP port 53 the same door?
- Yes, a port number is a port number
+ No, each protocol has its own ports
= TCP and UDP keep separate port spaces; DNS happens to use both.
:::

## Destination NAT: how a door works

::: concept door-forwarding

Ordinary address sharing rewrites the source of outgoing packets. A port forward is **destination NAT (DNAT)**: when a packet arrives on the uplink for a chosen protocol and port, the router rewrites its destination to a home device's address and port, then forwards it. Connection tracking remembers the rewrite, so every later packet of that flow is rewritten too, and the replies get the router's public address put back as their source. To the outside, the router itself seems to answer.

### Worked example

The router's public address is 203.0.113.5. A camera at home is 10.77.0.50 and serves its page on TCP 80. You create a door: TCP 8080 outside goes to 10.77.0.50 port 80.

1. A phone at 198.51.100.7 sends a packet from its port 51000 to 203.0.113.5:8080.
2. Before routing, the router matches the door and rewrites the destination to 10.77.0.50:80.
3. The routing table sends it out the home network; the firewall's forward rules accept it because it was let in by a door.
4. The camera replies from 10.77.0.50:80 to 198.51.100.7:51000.
5. The router recognises the flow and rewrites the source back to 203.0.113.5:8080. The phone sees a normal answer.

```svg
<svg class="diagram" viewBox="0 0 640 250" role="img" aria-label="Destination NAT: a packet to 203.0.113.5 port 8080 is rewritten to 10.77.0.50 port 80, and the reply is rewritten back">
<defs><marker id="a-dnat" viewBox="0 0 10 10" refX="9" refY="5" markerWidth="7" markerHeight="7" orient="auto"><path d="M0 0L10 5L0 10z" class="dg-fill"/></marker></defs>
<rect class="dg-box" x="10" y="90" width="130" height="60" rx="6"/>
<text class="dg-text" x="75" y="117" text-anchor="middle" font-size="13">phone</text>
<text class="dg-small" x="75" y="136" text-anchor="middle" font-size="12">198.51.100.7</text>
<rect class="dg-box" x="250" y="80" width="140" height="80" rx="6"/>
<text class="dg-text" x="320" y="110" text-anchor="middle" font-size="13">router</text>
<text class="dg-small" x="320" y="130" text-anchor="middle" font-size="12">203.0.113.5</text>
<text class="dg-small" x="320" y="148" text-anchor="middle" font-size="12">door 8080 to :80</text>
<rect class="dg-box" x="500" y="90" width="130" height="60" rx="6"/>
<text class="dg-text" x="565" y="117" text-anchor="middle" font-size="13">camera</text>
<text class="dg-small" x="565" y="136" text-anchor="middle" font-size="12">10.77.0.50</text>
<line class="dg-sent" x1="140" y1="100" x2="250" y2="100" marker-end="url(#a-dnat)"/>
<text class="dg-small" x="140" y="70" font-size="12">to 203.0.113.5:8080</text>
<line class="dg-sent" x1="390" y1="100" x2="500" y2="100" marker-end="url(#a-dnat)"/>
<text class="dg-small" x="400" y="70" font-size="12">to 10.77.0.50:80</text>
<line class="dg-received" x1="500" y1="140" x2="390" y2="140" marker-end="url(#a-dnat)"/>
<line class="dg-received" x1="250" y1="140" x2="140" y2="140" marker-end="url(#a-dnat)"/>
<text class="dg-small" x="140" y="180" font-size="12">from 203.0.113.5:8080</text>
<text class="dg-small" x="400" y="180" font-size="12">from 10.77.0.50:80</text>
<text class="dg-small" x="10" y="230" font-size="12">The rewrite is remembered per flow, so both directions are translated.</text>
</svg>
```

A door must point at an address that does not move, so the device needs a **fixed address** (a DHCP reservation, see [/learn/dhcp](/learn/dhcp)). And it opens the device to the whole internet: scanners find a new open port within hours, so the program behind it must be kept up to date and have a strong password.

How this router does it: the Door forwarding page (port forwarding) makes each door one named rule in a rule set of its own. IPv4 doors must point at a fixed address from the Address pool page. A port range keeps its numbers inside; a single door may go to a different port inside. The page first answers "Can the internet knock here?", and names double NAT when it is the reason the answer is no.

::: try
Open `/c/door-forwarding` and read the answer to "Can the internet knock here?" and the uplink address it is based on.
:::

::: quiz
? In the example, which address does the phone think answered?
+ 203.0.113.5
- 10.77.0.50
- 198.51.100.7
= The router rewrites the reply's source back to its public address and door.
? Why must a door point at a fixed address?
- Ports only work with fixed addresses
+ A device's address from the pool can change, and the door would point at the wrong device
= A reservation keeps the device's address the same, so the door stays correct.
? What is DNAT short for?
- Dynamic NAT
+ Destination NAT
- Double NAT
= It rewrites the destination of incoming packets.
:::

## Hairpin NAT: knocking from inside

You set up the door, then try it from your own phone on home Wi-Fi using the public address, and it fails. The packet goes to the router's public address, gets rewritten to the camera, but its source is still your phone's home address, so the camera replies straight to the phone. The phone expected an answer from 203.0.113.5 and drops a reply from 10.77.0.50.

**Hairpin NAT** (NAT loopback) fixes this: for traffic that comes from inside to the public address, the router also rewrites the source to itself, so the reply comes back through the router and is translated properly. RFC 4787 (REQ-9, for UDP) and RFC 5382 (for TCP) ask NATs to support hairpinning. The simpler alternative at home is a local name (see [/learn/dns](/learn/dns)) that points straight at the camera's home address.

## DMZ host, IPv6 pinholes and automatic doors

A **DMZ host** (a borrowed military word for "no man's land") is a catch-all door: every knock no other door takes goes to one device. That device then stands on the street with no firewall in front of it, every port it opens reachable by anyone. Use it only for a device built to face the internet, and only if a specific door will not do. This router keeps the ports it needs itself, and ICMP, out of the catch-all.

With IPv6 there is no address sharing: every device has its own global address, so a door rewrites nothing. It is just a firewall exception, a **pinhole**, letting new connections in to one address and port (the configured exceptions of RFC 6092). Because privacy addresses change, a pinhole for a device that changes its IPv6 address stops matching.

**UPnP IGD**, **NAT-PMP** (RFC 6886) and **PCP** (RFC 6887) let any program inside ask the router to open a door for it, with no password and nobody asked. Convenient for games; equally convenient for malware, and UPnP implementations have a long record of flaws, some reachable from the internet (CallStranger, CVE-2020-12695). This router does not offer them, and its gatekeeper drops those protocols arriving from outside. Open the doors you need by hand, where you can see them.

## When a door cannot work: CGNAT

A door only helps if knocks reach your router. If the uplink's own address is private (RFC 1918) or in the **shared address space** 100.64.0.0/10 (RFC 6598, used for **carrier-grade NAT**), another NAT stands in front: your provider's, or a hotel's or landlord's router. Strangers knock on that device, which knows nothing of your doors. This is **double NAT**, and no setting on your router fixes it; you would need the upstream owner to forward the port to you, or a public address from your provider. IPv6, where available, may still allow a pinhole.

```svg
<svg class="diagram" viewBox="0 0 640 170" role="img" aria-label="Double NAT: a knock from the internet reaches the provider's NAT and stops there, never reaching the home router">
<defs><marker id="a-cg" viewBox="0 0 10 10" refX="9" refY="5" markerWidth="7" markerHeight="7" orient="auto"><path d="M0 0L10 5L0 10z" class="dg-fill"/></marker></defs>
<rect class="dg-box" x="10" y="55" width="120" height="50" rx="6"/>
<text class="dg-text" x="70" y="85" text-anchor="middle" font-size="13">stranger</text>
<rect class="dg-box" x="230" y="45" width="160" height="70" rx="6"/>
<text class="dg-text" x="310" y="75" text-anchor="middle" font-size="13">provider NAT</text>
<text class="dg-small" x="310" y="95" text-anchor="middle" font-size="12">public address</text>
<rect class="dg-box" x="480" y="45" width="150" height="70" rx="6"/>
<text class="dg-text" x="555" y="75" text-anchor="middle" font-size="13">your router</text>
<text class="dg-small" x="555" y="95" text-anchor="middle" font-size="12">100.64.x.x</text>
<line class="dg-line" x1="130" y1="80" x2="230" y2="80" marker-end="url(#a-cg)"/>
<line class="dg-bad" x1="390" y1="80" x2="480" y2="80" stroke-dasharray="6 4"/>
<text class="dg-small" x="400" y="140" font-size="12">no door here: the knock stops</text>
</svg>
```

### The alternative: a tunnel

Instead of letting strangers knock, connect out. A **tunnel** (see [/learn/vpn](/learn/vpn)) lets your own authenticated devices reach home without opening any public door, and because the home side can start the connection outward, it works even behind carrier-grade NAT. For most people who want to reach a camera or files from away, it is the better choice.

## Check yourself

::: quiz
? Your uplink address is 100.72.4.9. Will a port forward on your router work from the internet?
- Yes, any address works
+ No, it is carrier-grade NAT space, so another NAT stands in front
= 100.64.0.0/10 is shared address space (RFC 6598); knocks reach the provider's NAT, not you.
? Why is a DMZ host risky?
+ Every unclaimed port on it is reachable from the whole internet
- It slows down the network
- It disables DNS
= It removes the firewall for that device.
? What does hairpin NAT fix?
- Forwarding behind CGNAT
+ Reaching a forwarded door from inside using the public address
- IPv6 pinholes
= It rewrites the source too, so the reply returns through the router.
:::
