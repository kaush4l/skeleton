# Glossary

Every networking word this book uses, in plain words first, with the expert term and a link to the chapter that teaches it.

## Networking terms

### A

- **Access point** (AP, Wi-Fi access point): the radio that lets wireless devices join a network and joins them to the wired one. [Wi-Fi: networks made of radio](/learn/wi-fi)
- **Active queue management** (AQM): keeping a queue short on purpose by dropping or marking packets early, before it fills. [Latency, jitter, loss and bufferbloat](/learn/latency-and-bufferbloat)
- **AES** (Advanced Encryption Standard): the block cipher behind WPA2's CCMP, many TLS connections and sealed backups. [Wi-Fi security: WPA2 and WPA3](/learn/wi-fi-security)
- **ARP** (Address Resolution Protocol): how a device on IPv4 asks "who has this address?" to learn the hardware address to send a frame to. [Addresses and subnets](/learn/addresses)

### B

- **Band**: a range of radio frequencies Wi-Fi may use, such as 2.4 GHz, 5 GHz or 6 GHz. [Wi-Fi: networks made of radio](/learn/wi-fi)
- **Bandwidth** (line rate): the most bits per second a link can carry. [Throughput, counters and incidents](/learn/throughput-and-health)
- **Bit and byte**: a bit is one 0 or 1; a byte is eight bits. Speeds are in bits per second, file sizes in bytes. [Throughput, counters and incidents](/learn/throughput-and-health)
- **Bridge**: joining several ports and radios into one network, so devices on any of them reach each other directly. [Layers, cables and frames](/learn/layers-and-links)
- **Broadcast**: a frame or packet addressed to every device on the local network. [Layers, cables and frames](/learn/layers-and-links)
- **BSSID** (basic service set identifier): the hardware address of one access point radio, telling apart radios that share a network name. [Wi-Fi: networks made of radio](/learn/wi-fi)
- **Bufferbloat**: long delays caused by oversized queues that stay full under load. [Latency, jitter, loss and bufferbloat](/learn/latency-and-bufferbloat)

### C

- **CAKE** (Common Applications Kept Enhanced): a queue algorithm that combines a shaper, per-flow and per-device fairness and line-overhead compensation. [Latency, jitter, loss and bufferbloat](/learn/latency-and-bufferbloat)
- **CCMP** (Counter Mode with CBC-MAC Protocol): WPA2's encryption, AES-128 with a message check. [Wi-Fi security: WPA2 and WPA3](/learn/wi-fi-security)
- **Certificate** (X.509 certificate): a signed statement that binds a name to a public key, so a browser can check who it talks to. [TLS and the admin page: security by default](/learn/tls-and-admin)
- **Certificate authority** (CA): an organisation whose signature on a certificate browsers trust. [TLS and the admin page: security by default](/learn/tls-and-admin)
- **CGNAT** (carrier-grade NAT): address sharing done by the provider, so many customers share one public address; uses 100.64.0.0/10 (RFC 6598). [Sharing one address: NAT](/learn/nat)
- **Channel**: one slice of a band that a Wi-Fi network talks on. [Wi-Fi: networks made of radio](/learn/wi-fi)
- **Channel width**: how wide a slice a network uses, 20, 40, 80, 160 or 320 MHz; wider carries more but meets more neighbours. [Wi-Fi: networks made of radio](/learn/wi-fi)
- **CIDR** (Classless Inter-Domain Routing): writing a network as an address and a prefix length, such as 192.168.1.0/24. [Addresses and subnets](/learn/addresses)
- **Client** (station): a device that joins a network or asks a server for something. [Wi-Fi: networks made of radio](/learn/wi-fi)
- **CoDel** (Controlled Delay, RFC 8289): an AQM that drops when packets wait over 5 ms for at least 100 ms. [Latency, jitter, loss and bufferbloat](/learn/latency-and-bufferbloat)
- **Conntrack** (connection tracking): the router's table of conversations in progress, used by the firewall and by NAT. [The firewall: who may pass](/learn/firewall)
- **Counter**: a running total of bytes or packets; a rate comes from two readings. [Throughput, counters and incidents](/learn/throughput-and-health)

### D

- **Default route**: the road for every destination not listed elsewhere, usually towards the internet (0.0.0.0/0 or ::/0). [Routing: which way out](/learn/routing)
- **DFS** (Dynamic Frequency Selection): rules for 5 GHz channels shared with radar: listen before talking and move away if radar appears. [Wi-Fi: networks made of radio](/learn/wi-fi)
- **DHCP** (Dynamic Host Configuration Protocol, RFC 2131): how a device gets an address, gateway and name server automatically. [Getting an address: DHCP](/learn/dhcp)
- **DNAT** (destination NAT): rewriting where a packet is going, as port forwarding does. [Port forwarding: a door from outside](/learn/port-forwarding)
- **DNS** (Domain Name System, RFC 1034 and RFC 1035): the internet's phone book, turning names into addresses. [Names: DNS](/learn/dns)
- **DNS sinkhole**: answering "no such place" for names on a list, to block ads and trackers. [Blocklists: saying "no such place"](/learn/blocklists)
- **DNSSEC** (DNS Security Extensions): signatures on DNS answers so a resolver can detect forged ones. [Names: DNS](/learn/dns)
- **DoH** (DNS over HTTPS, RFC 8484): DNS questions carried inside encrypted HTTPS. [Names: DNS](/learn/dns)
- **DoT** (DNS over TLS, RFC 7858): DNS questions carried over TLS on port 853. [Names: DNS](/learn/dns)
- **Double NAT**: two routers in a row each sharing an address; doors from outside cannot reach home. [Sharing one address: NAT](/learn/nat)
- **Dynamic DNS**: keeping a public name pointed at a home address that changes. [Names: DNS](/learn/dns)

### E

- **ECN** (Explicit Congestion Notification, RFC 3168): marking a packet instead of dropping it, to tell the sender to slow down. [Latency, jitter, loss and bufferbloat](/learn/latency-and-bufferbloat)
- **Encryption**: scrambling data so only holders of the key can read it. [TLS and the admin page: security by default](/learn/tls-and-admin)
- **Enhanced Open** (OWE, Opportunistic Wireless Encryption, RFC 8110): per-device encryption on a passwordless Wi-Fi network. [Wi-Fi security: WPA2 and WPA3](/learn/wi-fi-security)
- **Ethernet** (IEEE 802.3): the wired network standard of cables, ports and frames. [Layers, cables and frames](/learn/layers-and-links)

### F

- **Fingerprint** (certificate hash): a short SHA-256 hash of a certificate, compared by eye to confirm it is the right one. [TLS and the admin page: security by default](/learn/tls-and-admin)
- **Firewall**: the gatekeeper that decides, by rules, which packets may pass. [The firewall: who may pass](/learn/firewall)
- **Flow**: one conversation, identified by its addresses, ports and protocol. [Latency, jitter, loss and bufferbloat](/learn/latency-and-bufferbloat)
- **Forward secrecy**: a property where learning a long-term secret later does not unlock recorded past sessions. [Wi-Fi security: WPA2 and WPA3](/learn/wi-fi-security)
- **Four-way handshake**: the WPA2 exchange that proves both sides know the key and derives a session key. [Wi-Fi security: WPA2 and WPA3](/learn/wi-fi-security)
- **FQ-CoDel** (RFC 8290): a separate CoDel queue per flow, served in turn. [Latency, jitter, loss and bufferbloat](/learn/latency-and-bufferbloat)
- **Frame**: one unit of data on a local link, with hardware addresses and a check. [Layers, cables and frames](/learn/layers-and-links)

### G

- **Gateway** (default gateway): the router a device sends to for anything outside its own network. [Routing: which way out](/learn/routing)
- **Goodput**: the useful data per second, without headers and resends. [Throughput, counters and incidents](/learn/throughput-and-health)
- **Guest network**: a separate network for visitors, kept apart from home devices. [The firewall: who may pass](/learn/firewall)

### H

- **Health check** (probe with up/down verdict): a test repeated over time to tell whether something works. [Throughput, counters and incidents](/learn/throughput-and-health)
- **Hop**: one router along a packet's path. [Routing: which way out](/learn/routing)
- **Host name**: a device's name on the network. [How this router is built](/learn/how-this-router-is-built)
- **HSTS** (HTTP Strict Transport Security): an instruction to the browser to use only HTTPS for a site. [TLS and the admin page: security by default](/learn/tls-and-admin)
- **HTTPS**: web pages carried over TLS. [TLS and the admin page: security by default](/learn/tls-and-admin)
- **Hysteresis**: changing a verdict only after several results in a row, so it does not flicker. [Throughput, counters and incidents](/learn/throughput-and-health)

### I

- **ICMP** (Internet Control Message Protocol, RFC 792; ICMPv6, RFC 4443): the network's error and test messages, used by ping and traceroute. [Throughput, counters and incidents](/learn/throughput-and-health)
- **Interface**: one network connection of a device, such as a port, a radio or a tunnel. [Layers, cables and frames](/learn/layers-and-links)
- **IP address**: the number that says where a device is on a network. [Addresses and subnets](/learn/addresses)
- **IPv4** (Internet Protocol version 4, RFC 791): 32-bit addresses written as four numbers, such as 192.168.1.10. [Addresses and subnets](/learn/addresses)
- **IPv6** (Internet Protocol version 6, RFC 8200): 128-bit addresses written in hexadecimal groups. [IPv6: the next-generation addresses](/learn/ipv6-addresses)

### J

- **Jitter**: how much latency varies from packet to packet. [Latency, jitter, loss and bufferbloat](/learn/latency-and-bufferbloat)

### L

- **LAN** (local area network): the home network inside your walls. [Layers, cables and frames](/learn/layers-and-links)
- **Latency** (delay; round-trip time when measured there and back): how long a packet takes to arrive. [Latency, jitter, loss and bufferbloat](/learn/latency-and-bufferbloat)
- **Lease**: an address lent by DHCP for a limited time. [Getting an address: DHCP](/learn/dhcp)
- **Link-local address**: an address valid only on one link: 169.254.0.0/16 in IPv4, fe80::/10 in IPv6. [IPv6: the next-generation addresses](/learn/ipv6-addresses)
- **Load average**: the average number of tasks running or waiting over 1, 5 and 15 minutes. [How this router is built](/learn/how-this-router-is-built)
- **Load balancing** (multi-WAN): spreading traffic over more than one uplink, and moving off one that fails. [Routing: which way out](/learn/routing)

### M

- **MAC address** (media access control address): a device's hardware address on a local link, 48 bits. [Layers, cables and frames](/learn/layers-and-links)
- **MCS** (modulation and coding scheme): a Wi-Fi index of how densely data is packed and how much error correction is added. [Wi-Fi: networks made of radio](/learn/wi-fi)
- **MIMO** (multiple input, multiple output): using several antennas to send several streams at once. [Wi-Fi: networks made of radio](/learn/wi-fi)
- **MTU** (maximum transmission unit): the largest packet a link carries without splitting it, 1,500 bytes on Ethernet. [Layers, cables and frames](/learn/layers-and-links)

### N

- **Name server** (DNS server): a server that answers name lookups. [Names: DNS](/learn/dns)
- **NAT** (network address translation): rewriting addresses so many devices share one public address. [Sharing one address: NAT](/learn/nat)
- **NTP** (Network Time Protocol, RFC 5905): how devices set their clocks from time servers, over UDP port 123. [How this router is built](/learn/how-this-router-is-built)

### O

- **Overhead**: bytes spent on headers and framing rather than data. [Throughput, counters and incidents](/learn/throughput-and-health)

### P

- **Packet**: one unit of data at the IP layer, with source and destination addresses. [Layers, cables and frames](/learn/layers-and-links)
- **Packet loss**: the share of packets that never arrive. [Latency, jitter, loss and bufferbloat](/learn/latency-and-bufferbloat)
- **Passphrase entropy** (bits of entropy): how many guesses a randomly chosen password takes, as a power of two. [Wi-Fi security: WPA2 and WPA3](/learn/wi-fi-security)
- **Path MTU**: the smallest MTU along a whole path. [Throughput, counters and incidents](/learn/throughput-and-health)
- **Ping** (ICMP echo): asking a host "are you there?" and timing the answer. [Throughput, counters and incidents](/learn/throughput-and-health)
- **PMF** (Protected Management Frames, IEEE 802.11w): signing Wi-Fi housekeeping frames so forged disconnects are ignored. [Wi-Fi security: WPA2 and WPA3](/learn/wi-fi-security)
- **Policy routing**: choosing a road by more than the destination, such as by which device sent the packet. [Routing: which way out](/learn/routing)
- **Port**: a number from 0 to 65535 that says which program on a device a conversation is for. [Port forwarding: a door from outside](/learn/port-forwarding)
- **Port forwarding**: sending connections that arrive on a public port to one device at home. [Port forwarding: a door from outside](/learn/port-forwarding)
- **Prefix**: the network part of an address, written as a length such as /24 or /64. [Addresses and subnets](/learn/addresses)
- **PSK** (pre-shared key): one shared password for everyone, as in WPA2-Personal. [Wi-Fi security: WPA2 and WPA3](/learn/wi-fi-security)
- **Public and private address**: public addresses are unique on the internet; private ones are reused inside homes. [Addresses and subnets](/learn/addresses)

### Q

- **QAM** (quadrature amplitude modulation): packing bits into a radio wave's strength and timing; 4096-QAM carries 12 bits per symbol. [Wi-Fi: networks made of radio](/learn/wi-fi)
- **Queue** (buffer): packets waiting their turn to be sent. [Latency, jitter, loss and bufferbloat](/learn/latency-and-bufferbloat)

### R

- **Resolver** (recursive resolver): the server that chases a name through DNS on your behalf and remembers answers. [Names: DNS](/learn/dns)
- **RFC** (Request for Comments): the numbered documents that define internet standards. [Layers, cables and frames](/learn/layers-and-links)
- **RFC 1918**: the private IPv4 ranges 10.0.0.0/8, 172.16.0.0/12 and 192.168.0.0/16. [Addresses and subnets](/learn/addresses)
- **Route**: one line of the road map: for these addresses, go this way. [Routing: which way out](/learn/routing)
- **Routing table**: the road map a router reads for every packet, longest matching prefix first. [Routing: which way out](/learn/routing)
- **RTT** (round-trip time): time there and back. [Latency, jitter, loss and bufferbloat](/learn/latency-and-bufferbloat)

### S

- **SAE** (Simultaneous Authentication of Equals): WPA3's password exchange, which stops offline guessing. [Wi-Fi security: WPA2 and WPA3](/learn/wi-fi-security)
- **Self-signed certificate**: a certificate signed by its own key, trusted by checking its fingerprint once. [TLS and the admin page: security by default](/learn/tls-and-admin)
- **Session** (login session): what keeps you logged in after the password, usually a random value in a cookie. [TLS and the admin page: security by default](/learn/tls-and-admin)
- **Shaping** (traffic shaping, SQM): sending at a set rate, slightly below the line, so the queue stays where it can be managed. [Latency, jitter, loss and bufferbloat](/learn/latency-and-bufferbloat)
- **SLAAC** (stateless address autoconfiguration, RFC 4862): IPv6 devices making their own addresses from the router's advertised prefix. [IPv6: the next-generation addresses](/learn/ipv6-addresses)
- **SNR** (signal-to-noise ratio): how far a signal stands above background noise, in dB. [Wi-Fi: networks made of radio](/learn/wi-fi)
- **SSID** (service set identifier): the network name people see in the Wi-Fi list. [Wi-Fi: networks made of radio](/learn/wi-fi)
- **Stateful firewall**: a firewall that remembers conversations and lets replies back in. [The firewall: who may pass](/learn/firewall)
- **Subnet**: a block of addresses that share a prefix and reach each other directly. [Addresses and subnets](/learn/addresses)
- **Subnet mask**: the prefix written as an address, such as 255.255.255.0 for /24. [Addresses and subnets](/learn/addresses)
- **Switch**: a device that forwards frames between ports by hardware address. [Layers, cables and frames](/learn/layers-and-links)

### T

- **TCP** (Transmission Control Protocol, RFC 9293): reliable, ordered delivery with resends and congestion control. [Layers, cables and frames](/learn/layers-and-links)
- **Throughput**: the bits per second actually passing. [Throughput, counters and incidents](/learn/throughput-and-health)
- **Time zone**: how the router shows its UTC clock in local time, named from the IANA database. [How this router is built](/learn/how-this-router-is-built)
- **TLS** (Transport Layer Security; TLS 1.3 is RFC 8446): encryption, integrity and server authentication for a connection. [TLS and the admin page: security by default](/learn/tls-and-admin)
- **Traceroute** (and tracepath): listing the hops to a destination by raising the TTL one step at a time. [Throughput, counters and incidents](/learn/throughput-and-health)
- **Trust on first use**: accepting a key after checking it once, then expecting the same key every time. [TLS and the admin page: security by default](/learn/tls-and-admin)
- **TTL** (time to live; hop limit in IPv6): a number in each packet lowered by every router, dropped at zero; in DNS, how long an answer may be remembered. [Throughput, counters and incidents](/learn/throughput-and-health)

### U

- **UDP** (User Datagram Protocol, RFC 768): quick, unchecked delivery without resends, used by DNS, calls and games. [Layers, cables and frames](/learn/layers-and-links)
- **ULA** (unique local address, fc00::/7): private IPv6 addresses for use inside a site. [IPv6: the next-generation addresses](/learn/ipv6-addresses)
- **Uplink** (WAN, wide area network): the router's connection towards the internet. [Layers, cables and frames](/learn/layers-and-links)

### V

- **VLAN** (virtual LAN, IEEE 802.1Q): tagging frames so one cable carries several separate networks. [Layers, cables and frames](/learn/layers-and-links)
- **VPN** (virtual private network): a tunnel that carries traffic encrypted between two places. [Tunnels and VPNs](/learn/vpn)

### W

- **WEP** (Wired Equivalent Privacy): the first Wi-Fi encryption, broken since 2001. [Wi-Fi security: WPA2 and WPA3](/learn/wi-fi-security)
- **Wi-Fi 6, 6E and 7** (IEEE 802.11ax and 802.11be): recent Wi-Fi generations; 6E adds the 6 GHz band, 7 adds 320 MHz channels and multi-link operation. [Wi-Fi: networks made of radio](/learn/wi-fi)
- **WireGuard**: a modern, small VPN protocol built on public keys. [Tunnels and VPNs](/learn/vpn)
- **WPA2** (Wi-Fi Protected Access 2, IEEE 802.11i): Wi-Fi security with AES; its Personal form allows offline guessing of weak passphrases. [Wi-Fi security: WPA2 and WPA3](/learn/wi-fi-security)
- **WPA3**: Wi-Fi security with SAE, forward secrecy and required PMF. [Wi-Fi security: WPA2 and WPA3](/learn/wi-fi-security)
- **WPS** (Wi-Fi Protected Setup): push-button or PIN joining; its PIN design is broken. [Wi-Fi security: WPA2 and WPA3](/learn/wi-fi-security)

### Numbers

- **802.1X** (IEEE 802.1X, port-based access control): one login per person on enterprise Wi-Fi, checked by a separate server. [Wi-Fi security: WPA2 and WPA3](/learn/wi-fi-security)

## Words this router uses

- **Job** (feature, service): one issue the router solves for people, with one page. [How this router is built](/learn/how-this-router-is-built)
- **Way** (implementation, back end): one program that can do a job; a job may have several. [How this router is built](/learn/how-this-router-is-built)
- **Plan** (change set, diff): the ordered steps from old to new, shown before anything runs. [How this router is built](/learn/how-this-router-is-built)
- **Apply** (commit): run a plan's steps, keeping copies so each can be undone. [How this router is built](/learn/how-this-router-is-built)
- **Keep** (confirm): confirm an applied change within the keep window, 90 seconds by default; settings are saved only then. [How this router is built](/learn/how-this-router-is-built)
- **Undo** (rollback): put a change back, newest step first; happens by itself if nobody keeps it. [How this router is built](/learn/how-this-router-is-built)
- **Observe mode** (dry run): the router looks and plans but changes nothing; the default. [How this router is built](/learn/how-this-router-is-built)
- **Apply mode**: the router may run plans you apply. [How this router is built](/learn/how-this-router-is-built)
- **Add-on** (build feature): a part of the router chosen when it is built, such as this Learn view; left out entirely when not chosen. [How this router is built](/learn/how-this-router-is-built)
- **Dashboard** (status overview): the page of tiles at /live with live numbers at a glance. [Throughput, counters and incidents](/learn/throughput-and-health)
- **Tile** (widget): one live number on the Dashboard, such as Ping or Devices online. [Throughput, counters and incidents](/learn/throughput-and-health)
- **Control** (settings view): the view with every job's page, plans, keep and undo. [How this router is built](/learn/how-this-router-is-built)
- **Panel** (settings page): one job's page in Control, at /c/ followed by the job's name. [How this router is built](/learn/how-this-router-is-built)
- **Journal** (audit log): the router's own record of every apply, keep, undo, login and scheduled run, each line chained by a hash. [How this router is built](/learn/how-this-router-is-built)
- **Look** (status read): one read-only question the router asks the machine. [How this router is built](/learn/how-this-router-is-built)
- **Uplink** (WAN): the connection towards the internet. [Layers, cables and frames](/learn/layers-and-links)
- **Home network** (LAN, bridge): the network inside the house. [Layers, cables and frames](/learn/layers-and-links)
- **This board** (hardware): the router's own computer, its ports and sensors. [Layers, cables and frames](/learn/layers-and-links)
- **Wireless network** (Wi-Fi access point): the router's radio and network names. [Wi-Fi: networks made of radio](/learn/wi-fi)
- **Devices** (clients): everything joined to the home network. [Addresses and subnets](/learn/addresses)
- **Address pool** (DHCP server): lending addresses to devices. [Getting an address: DHCP](/learn/dhcp)
- **Address sharing** (NAT): many devices behind one public address. [Sharing one address: NAT](/learn/nat)
- **Next-generation addresses** (IPv6): the newer address system. [IPv6: the next-generation addresses](/learn/ipv6-addresses)
- **Name lookup** (DNS resolver): answering devices' name questions. [Names: DNS](/learn/dns)
- **Hosting** (local names, dynamic DNS): names for home devices, and a public name for the home. [Names: DNS](/learn/dns)
- **Blocklist** (DNS sinkhole): names answered with "no such place". [Blocklists: saying "no such place"](/learn/blocklists)
- **Road map** (routing table): where each packet goes next. [Routing: which way out](/learn/routing)
- **Road rules** (policy routing): roads chosen by more than the destination. [Routing: which way out](/learn/routing)
- **Load balancing** (multi-WAN): using more than one uplink. [Routing: which way out](/learn/routing)
- **Gatekeeper** (stateful firewall): what may pass, and in which direction. [The firewall: who may pass](/learn/firewall)
- **Guest network** (isolated guest LAN): a separate network for visitors. [The firewall: who may pass](/learn/firewall)
- **Access rules** (per-device access windows): when each device may use the internet. [The firewall: who may pass](/learn/firewall)
- **Door forwarding** (port forwarding): a door from outside to one device. [Port forwarding: a door from outside](/learn/port-forwarding)
- **Tunnel** (VPN): an encrypted road to another place. [Tunnels and VPNs](/learn/vpn)
- **Admin access** (management access): the password, sessions and where the admin pages answer. [TLS and the admin page: security by default](/learn/tls-and-admin)
- **Software and updates** (package updates): fixed versions of the router's programs. [TLS and the admin page: security by default](/learn/tls-and-admin)
- **Backup** (configuration backup): a copy of every choice, sealed or without secrets. [TLS and the admin page: security by default](/learn/tls-and-admin)
- **Traffic shaping** (SQM, smart queue management): keeping latency low under load. [Latency, jitter, loss and bufferbloat](/learn/latency-and-bufferbloat)
- **Usage** (byte counters): how much each connection, and optionally each device, carried. [Throughput, counters and incidents](/learn/throughput-and-health)
- **Health checks** (monitoring probes): repeated tests with an up or down verdict. [Throughput, counters and incidents](/learn/throughput-and-health)
- **Diagnostics** (ping, trace, lookup): tools that only ask, and a network doctor. [Throughput, counters and incidents](/learn/throughput-and-health)
- **System** (host settings): the router's name, time zone, logs and restart. [How this router is built](/learn/how-this-router-is-built)
- **Time server** (NTP server): the router serving the time to the home. [How this router is built](/learn/how-this-router-is-built)
- **Schedules** (timed changes): changes approved once and run by the clock. [How this router is built](/learn/how-this-router-is-built)
