# The firewall: who may pass

Every minute, machines on the internet knock on random addresses to see what answers. A **firewall** decides, packet by packet, which of those knocks, and which of your own traffic, may pass. A good home firewall is almost invisible: everything you start works, and everything a stranger starts is turned away. This chapter explains how it tells the two apart, which messages must always pass, how a guest network is walled off, and how per-device rules work and where they fail.

## Packet filters and stateful firewalls

The simplest firewall is a **packet filter**: a list of rules, each looking at one packet's header alone (source and destination address, protocol, port) and saying accept or drop. It has a problem. When your laptop fetches a web page, the reply comes from the server's port 443 to some random high port on your laptop. A pure packet filter cannot tell that reply from a stranger's unsolicited knock on the same port, so it must either open all high ports or break the web.

A **stateful firewall** remembers. It keeps a table of every conversation (**connection tracking**) by its addresses, ports and protocol, and judges each new packet against that memory. A reply to a conversation someone inside started is let in; an unasked knock is not. UDP and ICMP have no connections, but the tracker treats a UDP exchange or a ping and its reply as a flow too, kept alive by traffic and forgotten after a quiet timeout.

## Connection states and zones

::: concept gatekeeper

Each packet the tracker sees gets a **state**:

| State | Meaning | Usual verdict |
|---|---|---|
| new | the first packet of a flow not seen before | judged by the rules |
| established | part of a flow already allowed, in either direction | accept |
| related | a new flow that belongs to an allowed one, such as an ICMP error about it | accept |
| invalid | belongs to nothing and makes no sense (a reply to nothing, a bad TCP flag mix) | drop, first |

So a whole rule set can be short: drop invalid, accept established and related, then decide only about new.

### Zones

Writing rules per interface gets messy. Firewalls group interfaces into **zones** and write policies between them. A home router's usual zones: **WAN** (the uplink, the street), **LAN** (the home network), **guest**, and perhaps **VPN** (tunnels). Two directions matter: **input**, traffic for the router itself (its name server, its admin page), and **forward**, traffic passing through it.

The classic home policy is **default deny inbound**: LAN may go anywhere; WAN may start nothing, either to the router or through it. Anything no rule accepts is dropped, and an interface in no zone is treated as hostile, so a new connection nobody thought about can never become a way in.

```svg
<svg class="diagram" viewBox="0 0 640 270" role="img" aria-label="Firewall zones: home may start connections out to the internet; the internet may start nothing inward; guests may reach only the internet">
<defs><marker id="a-zone" viewBox="0 0 10 10" refX="9" refY="5" markerWidth="7" markerHeight="7" orient="auto"><path d="M0 0L10 5L0 10z" class="dg-fill"/></marker></defs>
<rect class="dg-box" x="240" y="90" width="160" height="80" rx="8"/>
<text class="dg-text" x="320" y="125" text-anchor="middle" font-size="14">router</text>
<text class="dg-small" x="320" y="145" text-anchor="middle" font-size="12">input / forward</text>
<rect class="dg-box" x="470" y="100" width="150" height="60" rx="8"/>
<text class="dg-text" x="545" y="128" text-anchor="middle" font-size="14">WAN</text>
<text class="dg-small" x="545" y="146" text-anchor="middle" font-size="12">the internet</text>
<rect class="dg-box" x="20" y="30" width="150" height="60" rx="8"/>
<text class="dg-text" x="95" y="65" text-anchor="middle" font-size="14">LAN (home)</text>
<rect class="dg-box" x="20" y="170" width="150" height="60" rx="8"/>
<text class="dg-text" x="95" y="205" text-anchor="middle" font-size="14">guest</text>
<line class="dg-ok" x1="170" y1="60" x2="240" y2="105" marker-end="url(#a-zone)"/>
<line class="dg-ok" x1="400" y1="120" x2="470" y2="120" marker-end="url(#a-zone)"/>
<line class="dg-bad" x1="470" y1="145" x2="400" y2="145" stroke-dasharray="6 4" marker-end="url(#a-zone)"/>
<text class="dg-small" x="410" y="185" font-size="12">new from WAN: dropped</text>
<line class="dg-ok" x1="170" y1="190" x2="240" y2="155" marker-end="url(#a-zone)"/>
<line class="dg-bad" x1="95" y1="170" x2="95" y2="90" stroke-dasharray="6 4" marker-end="url(#a-zone)"/>
<text class="dg-small" x="105" y="135" font-size="12">guest to home: dropped</text>
<text class="dg-small" x="20" y="260" font-size="12">Replies (established) flow back along every green arrow.</text>
</svg>
```

### What must always pass

Blocking everything from outside sounds safest, but a few control messages are part of how the internet works. ICMP errors such as destination unreachable and time exceeded, and above all "fragmentation needed", which **path MTU discovery** relies on to learn how large a packet may be: drop it and some sites hang forever. For IPv6 the list is longer and RFC 4890 spells it out: destination unreachable, **packet too big** (IPv6 routers never fragment, so this message is essential), time exceeded and parameter problem must never be dropped, and **neighbour discovery** (router and neighbour solicitations and advertisements, RFC 4861) must work on the link; a correct router accepts those only with hop limit 255, proving they came from the link itself. Most of these errors arrive as related to an existing flow anyway.

How this router does it: the Gatekeeper (stateful firewall) writes one rule set for IPv4 and IPv6 alike, with input and forward both dropping by default. It drops invalid packets first and accepts replies. From the uplink it lets in only the router's own DHCP and DHCPv6 replies, the ICMP and ICMPv6 messages above, link-local neighbour discovery, and pings only if you want them (rate-limited). The admin doors (the settings pages and remote shell) answer only on the home network, the owner's chosen tunnel and the router itself, judged by the interface a knock arrives on, not the address it names. A lock-out check refuses any plan that would shut you out. On a new router it starts off and says so in red until you turn it on.

::: try
Open `/c/gatekeeper` and read which zone each connection is in, and the input and forward policy for the uplink zone.
:::

::: quiz
? A reply arrives for a web page your laptop requested. Which state is it?
- new
+ established
- invalid
= It belongs to a flow the laptop started, so the tracker marks it established.
? Why must ICMPv6 packet too big pass the firewall?
+ IPv6 routers do not fragment, so senders need it to size packets
- It carries web pages
- It is how DHCP works
= Without it path MTU discovery fails and large transfers hang (RFC 4890).
? What happens to traffic on an interface that is in no zone?
- It is accepted
+ It is dropped
= The default is drop, so a forgotten interface cannot be a way in.
:::

## IPv6 and simple security

With IPv4 and NAT (see [/learn/nat](/learn/nat)), home devices hide behind one shared address, and many people mistook that for a firewall. With IPv6 every device has its own global address (see [/learn/ipv6](/learn/ipv6-addresses)), so the firewall must do the protecting explicitly. RFC 6092 describes **simple security** for home routers: allow everything outbound, allow replies, block new inbound connections by default, let essential ICMPv6 through, and allow exceptions only when someone configures them on purpose (a pinhole, see [/learn/port-forwarding](/learn/port-forwarding)). It also asks the router to drop packets with spoofed sources, such as a packet from inside whose source address is not from the home prefix.

## The guest network

::: concept guest-network

A guest network is a second home network for visitors: its own Wi-Fi name, its own address range, and a wall. Behind the wall a guest may ask the router for exactly two things, an address (DHCP, UDP 67; DHCPv6, UDP 547) and name lookups (DNS, port 53), plus the ICMP a network needs. Then the guest may go out to the internet and nowhere else: not to private ranges (RFC 1918), not to the shared address space 100.64.0.0/10 (RFC 6598), not to IPv6 unique local (RFC 4193) or link-local addresses, not to the router's admin page. A guest whose source address is outside the guest range is dropped (**source address validation**, BCP 38, RFC 2827).

There is one more gap: two guests on the same Wi-Fi talk to each other through the radio, not through the router's forwarding, so firewall rules never see it. Keeping them apart is the access point's job, **client isolation** (see [/learn/wi-fi](/learn/wi-fi)).

How this router does it: the Guest network page owns the wall, a rule set of its own for IPv4 and IPv6 that keeps guests in whether or not the gatekeeper is on, because a drop in any rule set wins. The Wireless network page puts the guest name on the air only while the wall is loaded, and turns client isolation on for guests unless you choose otherwise.

::: try
Open `/c/guest-network` and read which of the parts (bridge, address pool, guest Wi-Fi, wall) are there.
:::

::: quiz
? Why does guest-to-guest traffic need client isolation on the access point?
+ It goes through the radio and never reaches the router's forwarding rules
- Firewalls cannot read IPv6
- Guests share one address
= Same-network traffic between wireless clients is switched by the access point itself.
? Which may a guest reach on the router itself?
- The admin page
+ DHCP and DNS
- Every port
= Only addresses and name lookups, and the needed ICMP.
:::

## Per-device access rules

::: concept access-rules

Sometimes you want "the tablet may not go online from 21:00 to 07:00 on school nights". The router identifies a device by its **hardware address** (MAC address), which every packet on the local link carries, so one rule covers IPv4 and IPv6 alike and stops conversations already open, not only new ones. Rules apply only to traffic going through the router to the internet: the device can still print and reach the router.

Know the limits. A rule is not a lock the device cannot pick:

- **MAC randomisation.** Phones and laptops now use a private, made-up hardware address per Wi-Fi network, and may change it; the rule then no longer matches.
- **Spoofing.** Anyone with a little skill can set any hardware address.
- **Other paths.** A phone on mobile data never passes the router.
- **Clocks.** A time window is only as good as the router's clock and time zone; a router without a battery clock waits for the network time first (see [/learn/throughput-and-health](/learn/throughput-and-health)).

How this router does it: the Access rules page (per-device access windows) writes rules that only ever turn traffic away, matched by source hardware address. Windows that cross midnight are split into pieces, times are converted to the clock the system compares against, and windows wait until the clock is set. The page states the limits above rather than hiding them.

::: try
Look at the Devices online tile on `/live`, then open `/c/access-rules` and read which devices have rules and whether the clock is set.
:::

::: quiz
? A phone turns on a private Wi-Fi address. What happens to its access rule?
+ It no longer matches, because the rule is keyed to the old hardware address
- It moves to the new address automatically
- The phone is blocked forever
= MAC-based rules follow the hardware address, not the person.
? During its window, can the blocked tablet still print at home?
+ Yes, traffic within the home network does not pass the rule
- No, everything is blocked
= Rules apply to forwarding towards the internet only.
:::

## Check yourself

::: quiz
? What makes a firewall stateful?
- It has more rules
+ It tracks connections and judges packets by the flow they belong to
- It inspects web page contents
= Connection tracking lets replies in while unasked knocks are dropped.
? What does RFC 6092 recommend for new inbound IPv6 connections by default?
- Accept them, since IPv6 has no NAT
+ Block them, with configured exceptions only
- Translate them to IPv4
= Simple security: outbound and replies allowed, unsolicited inbound blocked.
? Which packets should be dropped first, before any accept?
+ invalid
- established
- related
= Packets that belong to nothing are dropped before replies are accepted.
:::
