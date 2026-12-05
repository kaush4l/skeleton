# Addresses and subnets

Every device on a network has two kinds of address. A hardware address names the network card itself and only matters on the local cable or radio channel. An IP address says where the device sits in the internet's map and lets a packet travel across the world. This chapter explains both, how a network is carved into subnets, why your home uses addresses nobody else can see, and how the two kinds of address are tied together.

## Hardware addresses

A **MAC address** (media access control address) is 48 bits, written as six pairs of hex digits: `3c:22:fb:12:a4:07`. The first three bytes are usually the **OUI** (organizationally unique identifier), a block the IEEE sells to each manufacturer; the last three are chosen by the maker for each card. Looking up the OUI often tells you who made a device.

Two bits in the first byte have special meaning. The lowest bit marks a **multicast** (group) address; the broadcast address `ff:ff:ff:ff:ff:ff` has it set. The second-lowest bit marks a **locally administered** address, one not assigned by a maker.

### Private, randomised MACs

A fixed hardware address lets anyone with a Wi-Fi receiver follow a phone from café to café. Modern phones and laptops therefore invent a **private** (randomised) MAC address for each Wi-Fi network they join, with the locally administered bit set. You can spot one because the second hex digit is 2, 6, A or E (for example `a6:...` or `de:...`). The address usually stays the same for one network, so your router still recognises the device, but changing it (or "forgetting" the network) makes the device look new.

## IPv4 addresses and subnets

An **IPv4 address** (RFC 791) is 32 bits, written as four numbers from 0 to 255 separated by dots: `192.168.1.20`. That gives about 4.3 billion addresses in total.

An address has two parts: the **network** (the street) and the **host** (the house number). Where the split falls is given by the **prefix length** in **CIDR** notation (classless inter-domain routing, RFC 4632): `192.168.1.20/24` means the first 24 bits name the network and the last 8 name the host. The older way to write the same split is a **subnet mask**, here `255.255.255.0`.

### A /24 worked out

Take the network `192.168.1.0/24`. The last 8 bits are for hosts, so there are 2^8 = 256 addresses, from `.0` to `.255`. Two are reserved:

- `192.168.1.0`, all host bits zero, is the **network address**, the name of the street itself.
- `192.168.1.255`, all host bits one, is the **broadcast address**, which reaches every device on the street.

That leaves 254 usable addresses, `.1` to `.254`. The router usually takes one (often `.1`), leaving 253 for devices.

```svg
<svg class="diagram" viewBox="0 0 640 200" role="img" aria-label="The 32 bits of 192.168.1.20/24 split into a 24-bit network part and an 8-bit host part, with the usable range .1 to .254">
<rect class="dg-box" x="20" y="30" width="450" height="44" rx="4"/>
<path class="dg-accent" d="M20 30h450v44h-450z" fill="none" stroke-width="2"/>
<rect class="dg-box" x="470" y="30" width="150" height="44" rx="4"/>
<text class="dg-text" x="245" y="57" text-anchor="middle" font-size="14">192 . 168 . 1</text>
<text class="dg-text" x="545" y="57" text-anchor="middle" font-size="14">20</text>
<text class="dg-small" x="245" y="96" text-anchor="middle" font-size="12">network: 24 bits (fixed for the street)</text>
<text class="dg-small" x="545" y="96" text-anchor="middle" font-size="12">host: 8 bits</text>
<rect class="dg-box" x="20" y="130" width="40" height="34" rx="3"/>
<text class="dg-text" x="40" y="152" text-anchor="middle" font-size="12">.0</text>
<rect class="dg-box" x="60" y="130" width="520" height="34" rx="3"/>
<path class="dg-ok" d="M60 130h520v34h-520z" fill="none" stroke-width="2"/>
<text class="dg-text" x="320" y="152" text-anchor="middle" font-size="12">.1 to .254 usable (254 addresses)</text>
<rect class="dg-box" x="580" y="130" width="40" height="34" rx="3"/>
<text class="dg-text" x="600" y="152" text-anchor="middle" font-size="12">.255</text>
<text class="dg-small" x="40" y="186" text-anchor="middle" font-size="12">network</text>
<text class="dg-small" x="600" y="186" text-anchor="middle" font-size="12">broadcast</text>
</svg>
```

The general rule: a /n network has 2^(32-n) addresses and 2^(32-n) - 2 usable hosts. A /25 has 128 addresses (126 hosts), a /22 has 1024 (1022 hosts), a /30 has 4 (2 hosts), the classic size for a link between two routers. (A /31 point-to-point link may use both of its addresses, RFC 3021.)

### Is it on my street?

A device decides whether a destination is local by comparing network parts. With `192.168.1.20/24`, the address `192.168.1.77` is on the same street, so the device delivers it directly. `192.168.2.5` is not, so the device hands the packet to its **default gateway**, the router. That one comparison is the heart of routing; [Routing](/learn/routing) goes further.

::: quiz
? How many usable host addresses does a /26 have?
- 64
+ 62
- 30
= 2^(32-26) = 64 addresses, minus network and broadcast leaves 62.
? With address 10.0.0.9/24, which destination goes to the gateway?
- 10.0.0.200
+ 10.0.1.9
- 10.0.0.1
= Only 10.0.1.9 has a different network part (10.0.1 vs 10.0.0).
:::

## Private addresses and special ranges

There are not enough IPv4 addresses for every device on Earth. **RFC 1918** sets aside three ranges for private networks, which anyone may use inside a home or company and which are never routed on the public internet:

| Range | CIDR | Size |
|---|---|---|
| 10.0.0.0 to 10.255.255.255 | 10.0.0.0/8 | 16,777,216 |
| 172.16.0.0 to 172.31.255.255 | 172.16.0.0/12 | 1,048,576 |
| 192.168.0.0 to 192.168.255.255 | 192.168.0.0/16 | 65,536 |

Millions of homes reuse `192.168.1.0/24` at the same time. That works because the router translates them to its one public address on the way out ([Sharing one address: NAT](/learn/nat)).

Other ranges you will meet:

- **100.64.0.0/10** (RFC 6598), the **shared address space** for carrier-grade NAT. If your router's uplink address is in 100.64.0.0 to 100.127.255.255, your provider is sharing a public address among many customers.
- **127.0.0.0/8**, **loopback**: `127.0.0.1` always means "this machine itself" and never leaves it.
- **169.254.0.0/16**, **link-local** (RFC 3927): a device that asked for an address and got no answer gives itself one here. Seeing it usually means DHCP failed.
- **0.0.0.0** means "no address yet" or "any address", and **255.255.255.255** is the limited broadcast.

::: quiz
? Which address is private under RFC 1918?
- 172.32.0.1
+ 172.20.5.4
- 100.64.0.1
= 172.16.0.0/12 covers 172.16 to 172.31; 172.32 is public, and 100.64/10 is CGNAT space, not RFC 1918.
? A laptop shows 169.254.33.10. What probably happened?
+ It got no answer from a DHCP server
- It is connected to a VPN
- It is the router itself
= 169.254/16 is self-assigned link-local addressing, used when DHCP fails.
:::

## Tying the two together: ARP and the neighbour table

::: concept devices

To send an IP packet to `192.168.1.77` on the same street, a device still needs that neighbour's MAC address to put in the Ethernet frame. It finds it with **ARP** (address resolution protocol, RFC 826). It broadcasts "who has 192.168.1.77? tell 192.168.1.20", and the owner replies directly with its MAC address. The asker stores the answer in its **ARP cache**, or **neighbour table**, for a while, so it does not ask before every packet. For a destination off the street, it ARPs for the gateway's MAC instead: the frame goes to the router, while the IP packet inside still names the far destination.

```svg
<svg class="diagram" viewBox="0 0 640 180" role="img" aria-label="ARP: a laptop broadcasts who has 192.168.1.77 and the printer replies with its MAC address">
<defs><marker id="a-arp" viewBox="0 0 10 10" refX="9" refY="5" markerWidth="7" markerHeight="7" orient="auto"><path d="M0 0L10 5L0 10z" class="dg-fill"/></marker></defs>
<rect class="dg-box" x="20" y="60" width="150" height="60" rx="6"/>
<text class="dg-text" x="95" y="86" text-anchor="middle" font-size="13">Laptop</text>
<text class="dg-small" x="95" y="105" text-anchor="middle" font-size="12">192.168.1.20</text>
<rect class="dg-box" x="470" y="60" width="150" height="60" rx="6"/>
<text class="dg-text" x="545" y="86" text-anchor="middle" font-size="13">Printer</text>
<text class="dg-small" x="545" y="105" text-anchor="middle" font-size="12">192.168.1.77</text>
<line class="dg-sent" x1="170" y1="70" x2="468" y2="70" stroke-width="2" marker-end="url(#a-arp)"/>
<text class="dg-text" x="320" y="56" text-anchor="middle" font-size="12">broadcast: who has 192.168.1.77?</text>
<line class="dg-received" x1="470" y1="112" x2="172" y2="112" stroke-width="2" marker-end="url(#a-arp)"/>
<text class="dg-text" x="320" y="140" text-anchor="middle" font-size="12">unicast: 192.168.1.77 is at 3c:22:fb:12:a4:07</text>
</svg>
```

The router keeps a neighbour table too, and it is one of the best records of what is on your network right now. IPv6 does the same job with Neighbor Discovery (RFC 4861) instead of ARP; see [IPv6](/learn/ipv6-addresses).

### How this router does it

The Devices page (clients) builds its list by joining three things the router already knows, keyed by MAC address: the neighbour table (which IP answered from which MAC recently), the Wi-Fi station list (who is joined, with signal and traffic), and the address pool's leases (which address was lent to whom, with the name the device gave). It marks private, randomised MACs as such. It mostly looks; its buttons only take you to other pages, such as giving a device a fixed address or pausing it, with the device already filled in for you to plan and apply.

::: try
Open /c/devices and find a device marked private. Check the second hex digit of its hardware address. On your own computer you can also run the read-only command `arp -a` to see your own neighbour table.
:::

::: quiz
? What does ARP find?
+ The MAC address for an IP address on the same network
- The IP address for a name
- The fastest route to a server
= ARP maps local IPv4 addresses to hardware addresses.
? A laptop sends a packet to a web server far away. Whose MAC goes in the Ethernet frame?
- The web server's
+ The router's (the default gateway's)
- The broadcast address
= Frames only travel one link; the gateway's MAC is used, with the far IP inside.
? Why can a private MAC make a device look new to the router?
+ If the phone picks a new random MAC, the router sees a different hardware address
- Private MACs hide the IP address
- Private MACs block DHCP
= The router identifies devices by MAC, so a changed random MAC looks like a new device.
:::

## Check yourself

::: quiz
? What is the broadcast address of 10.77.0.0/24?
- 10.77.0.0
+ 10.77.0.255
- 10.77.255.255
= All host bits set to one gives .255 for a /24.
? Which of these is the loopback address?
+ 127.0.0.1
- 192.168.0.1
- 0.0.0.0
= 127.0.0.0/8 is loopback; 127.0.0.1 is the usual one.
? What do the first three bytes of a maker-assigned MAC usually identify?
+ The manufacturer (OUI)
- The country
- The network
= The OUI is a block the IEEE assigns to each manufacturer.
:::
