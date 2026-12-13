# Getting an address: DHCP

A device that joins your network knows nothing: not its own address, not the router's, not who to ask for names. Typing all that into every phone by hand would be slow and error-prone. Instead, the device asks, and the router lends it everything it needs. That conversation is **DHCP**, the dynamic host configuration protocol, defined for IPv4 in RFC 2131 with its options in RFC 2132.

## The four-message exchange

DHCP runs over UDP: clients use port 68 and servers port 67. Because a new device has no address and does not know where the server is, it starts by shouting to everyone. The exchange has four steps, often remembered as **DORA**:

1. **Discover**: the client broadcasts "is there a DHCP server?" from source `0.0.0.0` to `255.255.255.255`, including its MAC address.
2. **Offer**: a server replies with an address it is willing to lend, plus the lease time and options.
3. **Request**: the client broadcasts "I'd like the address that server offered". It broadcasts so that any other server which also made an offer learns it was not chosen.
4. **Acknowledge** (ACK): the chosen server confirms. The client may now use the address. Many clients first check nobody else is already using it, with an ARP probe.

```svg
<svg class="diagram" viewBox="0 0 640 300" role="img" aria-label="DHCP DORA timeline: Discover broadcast from client, Offer from server, Request broadcast from client, ACK from server">
<defs><marker id="a-dora" viewBox="0 0 10 10" refX="9" refY="5" markerWidth="7" markerHeight="7" orient="auto"><path d="M0 0L10 5L0 10z" class="dg-fill"/></marker></defs>
<text class="dg-text" x="120" y="28" text-anchor="middle" font-size="14" font-weight="bold">Phone (client)</text>
<text class="dg-text" x="520" y="28" text-anchor="middle" font-size="14" font-weight="bold">Router (server)</text>
<line class="dg-muted" x1="120" y1="40" x2="120" y2="285" stroke-width="2"/>
<line class="dg-muted" x1="520" y1="40" x2="520" y2="285" stroke-width="2"/>
<line class="dg-sent" x1="120" y1="70" x2="518" y2="100" stroke-width="2" marker-end="url(#a-dora)"/>
<text class="dg-text" x="320" y="72" text-anchor="middle" font-size="12">1 DISCOVER (broadcast)</text>
<line class="dg-received" x1="520" y1="125" x2="122" y2="155" stroke-width="2" marker-end="url(#a-dora)"/>
<text class="dg-text" x="320" y="128" text-anchor="middle" font-size="12">2 OFFER 10.77.0.42, lease 1 h</text>
<line class="dg-sent" x1="120" y1="180" x2="518" y2="210" stroke-width="2" marker-end="url(#a-dora)"/>
<text class="dg-text" x="320" y="182" text-anchor="middle" font-size="12">3 REQUEST 10.77.0.42 (broadcast)</text>
<line class="dg-received" x1="520" y1="235" x2="122" y2="265" stroke-width="2" marker-end="url(#a-dora)"/>
<text class="dg-text" x="320" y="238" text-anchor="middle" font-size="12">4 ACK: yours until the lease ends</text>
</svg>
```

A broadcast never crosses a router, so a DHCP server only hears devices on its own network. A large company that wants one central server places a **relay agent** on each network to forward the messages (RFC 1542).

::: quiz
? Why is the first DHCP message a broadcast?
+ The client has no address and does not know where the server is
- Broadcasts are faster
- To tell the neighbours a device arrived
= With no address and no server address, broadcasting is the only option.
? What does the REQUEST being a broadcast achieve?
+ Other servers that made offers learn they were not chosen
- It doubles the chance of success
- It renews every device's lease
= Unchosen servers see the request and return their offered addresses to the pool.
:::

## Leases and renewal

An address from DHCP is not given, it is lent for a **lease time** (option 51), for example one hour, a day or a week. Before it runs out, the client tries to extend it:

- At **T1**, by default half the lease (option 58), the client sends a REQUEST directly to the server that lent the address. Usually the server ACKs and the lease starts again.
- If that server does not answer, at **T2**, by default seven eighths of the lease (option 59), the client broadcasts a REQUEST to any server.
- If the lease ends without an answer, the client must stop using the address and start over with DISCOVER.

For a one-hour lease: renew at 30 minutes, rebind at 52 minutes 30 seconds, give up at 60 minutes. A device that leaves simply stops renewing, and after its lease ends the address returns to the pool. A device that rejoins asks for its old address first (in the REQUEST, the "requested IP address", option 50), so most devices keep the same address for months.

Short leases free addresses quickly in busy places like cafés; long leases mean fewer messages and more stable addresses at home. A few hours to a day suits most homes.

::: quiz
? With a 24-hour lease, when does the client first try to renew?
- After 21 hours
+ After 12 hours
- After 24 hours
= T1 defaults to half the lease time.
? What does the client do if no server answers by the end of the lease?
+ Stops using the address and starts again with DISCOVER
- Keeps the address forever
- Picks a random address in the range
= Once the lease expires, the address may no longer be used.
:::

## The address pool and its options

::: concept address-pool

The server's **pool** (or dynamic range) is the set of addresses it may lend. It sits inside the network's subnet and must leave out the network address, the broadcast address and the router's own address. For `10.77.0.0/24` with the router at `10.77.0.1`, a pool of `10.77.0.100` to `10.77.0.249` would be typical, leaving the rest for fixed addresses.

Along with the address, the server sends **options** (RFC 2132), each a numbered field:

| Option | Meaning |
|---|---|
| 1 | Subnet mask |
| 3 | Router (default gateway) |
| 6 | Name servers (DNS) |
| 12 | Host name (sent by the client) |
| 15 | Domain name |
| 42 | NTP time servers |
| 51 | Lease time |
| 66 / 67 | Boot server and file, for starting a computer over the network |

Usually the router names itself as gateway and name server, so that it can answer names (and block ads, see [Blocklists](/learn/blocklists)).

### Fixed addresses (reservations)

A printer or a home server is easier to reach if its address never changes. A **static lease** (reservation) ties a MAC address to one address: whenever that device asks, it gets the same one, and the server never lends it to anyone else. This is better than typing a fixed address into the device itself, because the router still knows about it and still hands it the gateway and name servers.

### How this router does it

The Address pool page (DHCP server) shows the home network's subnet, the range it lends from, the lease time, how many addresses are lent right now, your fixed addresses and your extra options. Every network the router makes, such as a guest network, has its own pool. Adding a fixed address or changing the range makes a plan you can read before applying, and the change undoes itself if you do not keep it. The Devices page can take you here with a device already filled in.

::: try
Open /c/address-pool and compare the number of addresses lent now with the size of the range. Then look at "Devices online" on /live.
:::

::: quiz
? Which DHCP option tells a device its default gateway?
- Option 6
+ Option 3
- Option 51
= Option 3 is the router; option 6 is name servers, 51 the lease time.
? Why is a reservation usually better than typing a fixed address into a device?
+ The router still knows the device and still sends it gateway and name servers
- It makes the device faster
- It encrypts the device's traffic
= A reservation keeps configuration in one place while the address stays fixed.
? Which address must never be in the pool of 192.168.5.0/24 with the router at .1?
+ 192.168.5.255
- 192.168.5.100
- 192.168.5.200
= .255 is the broadcast address; .0 and the router's .1 are also excluded.
:::

## What goes wrong

**Pool exhausted.** If the pool has 50 addresses and 50 devices hold leases, the next device gets no offer. It typically gives itself a `169.254.x.x` address and has no internet. Long leases plus many short-lived visitors (or phones with changing private MACs) make this worse. The fix is a bigger range or a shorter lease.

**Two DHCP servers.** If a second router, or an internet company's box, also hands out addresses on the same network, devices take whichever offer arrives first. Some get the wrong gateway and cannot reach the internet, or end up on a different subnet. The cure is to have exactly one server per network: put the second box in bridge or access-point mode. Some switches offer **DHCP snooping**, which drops server messages from untrusted ports.

**Address conflict.** A device with a hand-typed address inside the pool may clash with a leased one. Keep fixed addresses outside the dynamic range, or use reservations.

**Wrong options.** A device that gets an address but cannot open web pages may have been sent a name server that does not answer. Check option 6.

::: try
On your own computer, look up the address, gateway and name servers it got by DHCP, for example with the read-only command `ipconfig getpacket en0` on a Mac or `ipconfig /all` on Windows.
:::

## Check yourself

::: quiz
? What are the four DHCP messages, in order?
+ Discover, Offer, Request, Acknowledge
- Request, Offer, Accept, Done
- Hello, Address, Confirm, Lease
= DORA: Discover, Offer, Request, ACK.
? On which UDP port does a DHCPv4 server listen?
+ 67
- 68
- 53
= Servers use 67, clients 68; 53 is DNS.
? Devices sometimes get the wrong gateway after a second box is plugged in. Most likely cause?
+ Two DHCP servers on one network
- The pool is too large
- The lease is too long
= Two servers race to answer; whichever offer arrives first wins.
:::
