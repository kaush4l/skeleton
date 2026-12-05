# Layers, cables and frames

Every web page you open travels through a stack of simple jobs, each done by a different part of the network. This chapter takes that stack apart from the bottom: the cable, the frames that travel on it, the box that links your home to your provider, and the way a router keeps one network apart from another. By the end you will know what a router actually touches when it "routes", and what it leaves to the cable and the switch.

## Layers: one job each

Sending a letter abroad involves several people who never need to understand each other's work. You write the letter, an envelope gets an address, the postal service picks a route, and a van drives it down a road. Networks are built the same way, as a stack of **layers**, where each layer does one job and trusts the layer below it to do the next.

The model most people learn first is the seven-layer **OSI model** (ISO/IEC 7498-1): physical, data link, network, transport, session, presentation, application. The internet itself was built on the simpler **TCP/IP model** (described in RFC 1122), which folds those into four:

| TCP/IP layer | OSI layers | Job | Examples |
|---|---|---|---|
| Application | 5, 6, 7 | What the program wants to say | HTTP, DNS, DHCP |
| Transport | 4 | Conversations between programs, by port number | TCP, UDP |
| Internet | 3 | Getting a packet across many networks, by IP address | IPv4, IPv6 |
| Link | 1, 2 | Getting a frame across one cable or one radio channel | Ethernet, Wi-Fi |

People still say "layer 2" for the link and "layer 3" for IP, borrowing OSI's numbers, so you will hear both vocabularies. A **switch** works at layer 2: it moves frames within one network. A **router** works at layer 3: it moves packets between networks. Your home router is really both, plus a small computer that answers names, lends addresses and filters traffic.

### Encapsulation

Each layer wraps the data from the layer above in its own header, the way a letter goes into an envelope that goes into a mail sack. This is **encapsulation**. A web request becomes a TCP **segment**, which becomes an IP **packet**, which becomes an Ethernet **frame**. On arrival each layer peels off its own wrapping and hands the rest up.

```svg
<svg class="diagram" viewBox="0 0 640 250" role="img" aria-label="Encapsulation: application data is wrapped by a TCP header, then an IP header, then an Ethernet header and trailer">
<rect class="dg-box" x="380" y="20" width="200" height="36" rx="4"/>
<text class="dg-text" x="480" y="43" text-anchor="middle" font-size="13">Application data</text>
<text class="dg-small" x="20" y="43" font-size="12">Application</text>
<rect class="dg-box" x="300" y="76" width="80" height="36" rx="4"/>
<text class="dg-text" x="340" y="99" text-anchor="middle" font-size="13">TCP</text>
<rect class="dg-box" x="380" y="76" width="200" height="36" rx="4"/>
<text class="dg-small" x="480" y="99" text-anchor="middle" font-size="12">data</text>
<text class="dg-small" x="20" y="99" font-size="12">Transport: segment</text>
<rect class="dg-box" x="220" y="132" width="80" height="36" rx="4"/>
<text class="dg-text" x="260" y="155" text-anchor="middle" font-size="13">IP</text>
<rect class="dg-box" x="300" y="132" width="280" height="36" rx="4"/>
<text class="dg-small" x="440" y="155" text-anchor="middle" font-size="12">TCP + data</text>
<text class="dg-small" x="20" y="155" font-size="12">Internet: packet</text>
<rect class="dg-box" x="140" y="188" width="80" height="36" rx="4"/>
<text class="dg-text" x="180" y="211" text-anchor="middle" font-size="13">Ethernet</text>
<rect class="dg-box" x="220" y="188" width="360" height="36" rx="4"/>
<text class="dg-small" x="400" y="211" text-anchor="middle" font-size="12">IP + TCP + data</text>
<rect class="dg-box" x="580" y="188" width="44" height="36" rx="4"/>
<text class="dg-text" x="602" y="211" text-anchor="middle" font-size="12">FCS</text>
<text class="dg-small" x="20" y="211" font-size="12">Link: frame</text>
</svg>
```

The payoff of layering is that the layers can be swapped. The same IP packet can ride an Ethernet cable into the router, then a fibre line out of it, then a mobile network on the far side, and the web server never knows.

::: quiz
? Which device decides where a packet goes between two different networks?
- A switch
+ A router
- A modem
= Routers work at layer 3 and move packets between networks; switches move frames within one network.
? What does encapsulation mean?
- Encrypting data so nobody can read it
+ Each layer wrapping the data from above in its own header
- Splitting a file into equal pieces
= Each layer adds its own header (and Ethernet a trailer) around what the layer above gave it.
:::

## Ethernet: frames on a cable

Almost every wired network in the world speaks **Ethernet**, standardised as **IEEE 802.3**. An Ethernet frame carries, in order: the destination hardware address, the source hardware address, a two-byte **EtherType** saying what is inside (0x0800 for IPv4, 0x86DD for IPv6, 0x0806 for ARP), the payload, and a four-byte check value (**FCS**, a CRC-32) so the receiver can throw away a frame that was damaged on the way.

The hardware addresses are **MAC addresses**: 48-bit numbers usually written as six pairs of hexadecimal digits, like `3c:22:fb:12:a4:07`. Every network card has one. Chapter [Addresses and subnets](/learn/addresses) looks at them closely.

### Switches learn

Old Ethernet put every computer on one shared wire, where only one could talk at a time and two talking at once caused a **collision**. Modern Ethernet uses a **switch**: every device gets its own cable to the switch, and the switch decides which cable each frame goes out on.

A switch learns by listening. Whenever a frame arrives on a port, the switch notes "this source MAC lives behind this port" in its **MAC address table** (also called the forwarding database). When a frame arrives for a destination it already knows, it sends it out only on that port. For an unknown destination, or a broadcast to `ff:ff:ff:ff:ff:ff`, it **floods** the frame out of every other port. Entries age out after a while (300 seconds by default in IEEE 802.1D) so a device that moves is found again.

Because each cable now joins exactly two ends, both ends can send at the same time, one pair of wires each way. This is **full duplex**, and with it collisions simply do not happen.

### Speeds and names

Ethernet speeds have names that say the rate, the signalling and the medium:

| Name | Speed | Medium |
|---|---|---|
| 100BASE-TX | 100 Mbit/s | Two copper pairs, Cat 5 |
| 1000BASE-T | 1 Gbit/s | Four copper pairs, Cat 5e, up to 100 m |
| 2.5GBASE-T | 2.5 Gbit/s | Cat 5e, up to 100 m |
| 10GBASE-T | 10 Gbit/s | Cat 6A, up to 100 m |
| 1000BASE-X / 10GBASE-R | 1 or 10 Gbit/s | Fibre or SFP modules |

Two ends agree on a speed by themselves (**auto-negotiation**). A gigabit port that shows 100 Mbit/s usually has a damaged cable or a bad pair.

### MTU: the biggest packet

Ethernet carries at most 1500 bytes of payload in a frame. That limit is the **MTU** (maximum transmission unit), and it is the biggest IP packet the link can carry in one piece. The whole frame on the wire is 1518 bytes with its 14-byte header and 4-byte FCS. Some links add their own wrapping and leave less room: PPPoE, used on many DSL and fibre lines, takes 8 bytes and leaves 1492. Chapter [Sharing one address: NAT](/learn/nat) shows how a router copes with that.

::: quiz
? How does a switch learn which port a device is on?
- The device tells it in a special message
+ It notes the source MAC address of frames arriving on each port
- The router programs it
= Switches learn from the source address of every frame they receive.
? What is the usual Ethernet MTU?
- 1024 bytes
+ 1500 bytes
- 9000 bytes
= Standard Ethernet carries up to 1500 bytes of payload per frame; 9000-byte "jumbo frames" are an optional extension.
:::

## How the internet reaches your house

::: concept uplink

Somewhere outside your home, your internet company's network ends at a box. What kind of box depends on the line:

- **Fibre** (FTTH) usually ends at an **ONT** (optical network terminal), which turns light into Ethernet. Many fibre networks are passive optical networks (GPON, ITU-T G.984, or XGS-PON, G.9807.1), where one fibre is shared by dozens of homes and each ONT only reads its own slots.
- **Cable TV** lines end at a **cable modem** speaking DOCSIS (3.0, 3.1 or 4.0), which shares the coaxial cable of a neighbourhood.
- **Telephone** lines end at a **DSL modem** (VDSL2 is common), whose speed falls with the length of the copper to the street cabinet.
- **Mobile** links use a 4G or 5G modem, or a phone sharing its connection.

Whatever the box, it hands the router Ethernet frames on one port. That side of the router is the **WAN** (wide area network), the uplink. Everything on your side is the **LAN** (local area network). The router's uplink then needs three things: its own IP address, the address of the next router along (the **default gateway**), and a name server. Usually the line hands all three out by DHCP ([Getting an address](/learn/dhcp)); some lines first need a PPPoE log-in (RFC 2516) with a name and password from the provider.

### How this router does it

The Uplink page (WAN) shows which road the router is on: a cable, a phone sharing its connection over USB, or a public Wi-Fi network the router joins like a phone would. It shows the address it was given, the gateway and the name servers. It also checks whether the road is really open: it asks a web address whose answer is known in advance, and if a hotel sign-in page answers instead, it says a gate is in the way. If the uplink's own address is private, it warns that another router in front is already sharing an address, so doors opened from outside cannot reach this router. Like every change here, switching the uplink makes a plan first; Apply runs it, and it undoes itself if you do not press Keep in time.

::: try
Open the Dashboard (/live) and look at the "Way in" tile. Then open /c/uplink and find the gateway address: that is the next router on the road out of your house.
:::

::: quiz
? What usually turns a fibre line into Ethernet at your home?
- A DSL modem
+ An ONT (optical network terminal)
- A switch
= On fibre-to-the-home the ONT converts the optical signal into an Ethernet port.
? What three things does the uplink need to reach the internet?
+ Its own address, a default gateway and a name server
- A password, a Wi-Fi channel and a MAC address
- A subnet mask, a port number and a certificate
= Address, gateway and DNS are the minimum; DHCP usually supplies all three.
:::

## One home network: bridges

::: concept home-network

Your home has wired devices and Wi-Fi devices, yet they all seem to be on one network: a laptop on Wi-Fi can print to a printer on a cable. Inside the router, the cable ports and the Wi-Fi radio are joined by a **bridge**: a switch made in software, defined by IEEE 802.1D (now folded into IEEE 802.1Q). It learns MAC addresses and forwards frames between its member ports exactly like the switch above.

The router's own LAN address lives on the bridge, not on any single port. Every device on the bridge shares one **broadcast domain**: a broadcast from any one of them reaches them all, which is how DHCP and ARP find each other. Chapter [Addresses and subnets](/learn/addresses) explains the numbers.

### VLANs: many networks on one cable

Sometimes you want two networks to share the same switch without seeing each other: the family and the guests, or the family and the cameras. **VLANs** (IEEE 802.1Q) do this by inserting a 4-byte **tag** into each frame, just after the source MAC. The tag holds a 12-bit **VLAN ID**, so IDs run from 1 to 4094 (0 and 4095 are reserved). A port that carries several VLANs with tags is a **trunk**; a port that belongs to one VLAN and sends untagged frames is an **access** port. A switch that understands tags is called a managed switch.

```svg
<svg class="diagram" viewBox="0 0 640 170" role="img" aria-label="An 802.1Q tag of 4 bytes is inserted between the source MAC and the EtherType of an Ethernet frame">
<rect class="dg-box" x="20" y="40" width="100" height="44" rx="4"/>
<text class="dg-text" x="70" y="67" text-anchor="middle" font-size="12">Dest MAC 6</text>
<rect class="dg-box" x="120" y="40" width="100" height="44" rx="4"/>
<text class="dg-text" x="170" y="67" text-anchor="middle" font-size="12">Src MAC 6</text>
<rect class="dg-box" x="220" y="40" width="100" height="44" rx="4"/>
<path class="dg-accent" d="M220 40h100v44h-100z" fill="none" stroke-width="2"/>
<text class="dg-text" x="270" y="67" text-anchor="middle" font-size="12">802.1Q tag 4</text>
<rect class="dg-box" x="320" y="40" width="80" height="44" rx="4"/>
<text class="dg-text" x="360" y="67" text-anchor="middle" font-size="12">Type 2</text>
<rect class="dg-box" x="400" y="40" width="160" height="44" rx="4"/>
<text class="dg-text" x="480" y="67" text-anchor="middle" font-size="12">Payload 46-1500</text>
<rect class="dg-box" x="560" y="40" width="60" height="44" rx="4"/>
<text class="dg-text" x="590" y="67" text-anchor="middle" font-size="12">FCS 4</text>
<text class="dg-small" x="270" y="114" text-anchor="middle" font-size="12">TPID 0x8100, priority 3 bits,</text>
<text class="dg-small" x="270" y="132" text-anchor="middle" font-size="12">DEI 1 bit, VLAN ID 12 bits</text>
<text class="dg-small" x="320" y="24" text-anchor="middle" font-size="12">Sizes in bytes</text>
</svg>
```

Some providers also require a VLAN tag on the uplink, so the router must tag every frame it sends towards them.

### How this router does it

The Home network page (LAN, bridge) shows the bridge, its member ports, the router's address and the subnet size. It can add more networks, each with its own bridge, numbers and address pool, and it can carry a network to a managed switch as a tagged VLAN. Changing the router's own address moves the whole street, so every device must fetch a new one; the page's plan says so before you apply it.

::: try
Open /c/home-network and read the router's address and the prefix length after the slash. Then open the Dashboard (/live) and compare "Wired out" and "Wi-Fi out": both are members of the same bridge.
:::

::: quiz
? What joins the router's cable ports and Wi-Fi into one network?
- A NAT table
+ A bridge
- A VLAN trunk
= A bridge is a software switch that forwards frames between its member ports.
? How many usable VLAN IDs does IEEE 802.1Q allow?
- 256
+ 4094
- 65535
= The ID is 12 bits (0 to 4095); 0 and 4095 are reserved, leaving 1 to 4094.
? Which messages reach every device on a bridge?
+ Broadcasts
- Unicasts to the router
- Nothing reaches every device
= All members of a bridge share one broadcast domain.
:::

## The machine underneath

::: concept board

A router is a small computer: a processor, memory, storage, one or more Ethernet ports driven by a network chip, and Wi-Fi radios with antennas. What it can promise depends on those parts. A gigabit port cannot carry 2.5 Gbit/s; a radio without 6 GHz support cannot offer Wi-Fi 6E; a slow processor may not keep up with traffic shaping at full line rate.

Each part can describe some facts itself: a radio reports its bands, channels and widths; an Ethernet port reports whether a cable is in (the **carrier**) and at what speed it linked. Some facts no part can report, such as whether an antenna is printed on the board or screwed into a socket. Those must come from the maker's papers.

### How this router does it

This board page (hardware) lists the machine's name, its radios with their bands, widths and antennas, its real Ethernet ports (it ignores the virtual ones, such as bridges and tunnels) with link state, and its temperature sensors. For boards on its known list it adds facts with the document they came from; for any other board it shows only what the board itself reports, and says so. It never invents a fact.

::: try
Open /c/board and find each Ethernet port's link speed. Then look at the "Temperature" tile on /live.
:::

::: quiz
? A port shows "no carrier". What does it mean?
+ Nothing is answering at the other end of the cable
- The port has no IP address
- The router is in observe mode
= Carrier means the link partner is present; no carrier means no cable or a dead device at the far end.
? Where can a router reliably learn whether a radio supports 6 GHz?
+ From what the radio itself reports
- From the Wi-Fi network name
- From the internet
= Radios report their bands and channels; that is what the router trusts.
:::

## Check yourself

::: quiz
? A frame arrives at a switch for a MAC address the switch has never seen. What happens?
- It is dropped
+ It is flooded out of every other port
- It is sent back to the sender
= Unknown destinations are flooded; the reply then teaches the switch where that device is.
? Which layer of the TCP/IP model does IP belong to?
- Link
+ Internet
- Transport
= IP is the internet layer (OSI layer 3).
? Why can a PPPoE line carry only 1492-byte IP packets?
- Fibre cannot carry more
+ PPPoE adds 8 bytes inside a 1500-byte Ethernet payload
- The provider limits speed that way
= The PPPoE and PPP headers take 8 bytes of the 1500, leaving 1492 for IP.
:::
