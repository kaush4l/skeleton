# Devices

This page is the router's guest book. It lists every phone, laptop, printer
and speaker on the home network, and for each one it tells you a few things.

- Its **name**, if it told the router one when it asked for an address.
- Its **address**, the house number it has on the home network.
- **How** it is connected: through the Wi-Fi, or through a cable.
- How **strong** its Wi-Fi signal is: strong, ok or weak. A weak signal
  usually means the device is far away or behind thick walls, and it will be
  slow.
- Its **hardware address**, a name burnt into its network card, like a
  serial number. Some phones make up a new hardware address for each
  network they join, so they are harder to follow from place to place. The
  page marks those as **private**.

This page mostly looks. Beside each device are five buttons. **Wake**
writes the device into this page's "Wake these devices now" box: apply it,
and the router sends a sleeping computer a wake-up call over the network
(it starts if its network card is set to listen). **Pause** (Access rules:
keep it off the internet), **Skip ad block** (Blocklist: let this one device
see every name), **Fixed address** (Address pool: always give it the same
address) and **Open a door** (Door forwarding: let a friend outside reach
it) take you to another page with the device already written in. There you
read the line, check the plan and apply it, like any change. A door still
needs one thing from you: which door number to open outside, because only
you know which game or program is waiting behind it.

## How it really works

The page merges three things the machine already knows, by hardware (MAC)
address:

- **The neighbour table**: which IP address answered from which MAC address
  recently. For IPv4 this is ARP (RFC 826); for IPv6, Neighbor Discovery
  (RFC 4861 §7: address resolution and neighbour unreachability detection).
  Read with `ip -j neigh`.
- **The station list** of each access point: which devices are joined to the
  Wi-Fi, their signal (in dBm, received signal strength) and how long they
  have been connected. Read with `iw dev <radio> station dump`.
- **The lease file** of the address pool: the address each device was lent,
  until when, and the host name it gave (DHCP option 12, RFC 2132 §3.14). On the board:
  `/var/lib/NetworkManager/dnsmasq-br-wick.leases` (NetworkManager's shared
  mode), or `/var/lib/wick-dnsmasq/br-wick.leases` (the address pool's own
  dnsmasq); both are asked, and the one that does not exist shows as "no such
  file".

A MAC address whose first byte has the second-lowest bit set is "locally
administered" (an IEEE 802 rule; RFC 7042 §2.1 explains the bit): it was
made up rather than assigned by the manufacturer. Phones use such addresses
for privacy. The documentation range `00:00:5e:00:53:xx` (RFC 7042 §2.1.2)
is used in examples.

The "home network" is the bridge each access point is a port of (found with
`ip -j addr`), or the access point itself if it is not bridged. Neighbours
on other networks (the uplink, containers) are counted, not listed.

## The ways

### Neighbour table, station list and leases

Trade-off: needs nothing extra and changes nothing; a device that is asleep
may be missing until it talks again.

- Needs: `ip` (`apt install iproute2`) and `iw` (`apt install iw`).
- Reads: `ip -j neigh`, `ip -j addr`, `iw dev`, then (once the access
  points and home networks are known) `iw dev <radio> station dump` and the
  lease file of each home network.
- Changes: only a wake-up packet, when asked: `/usr/local/bin/wickd wake
  <MAC> <broadcast>`, rated low (one packet cannot cut anyone off).

### Waking a device (Wake-on-LAN)

A sleeping computer's network card keeps listening for one pattern, the
**magic packet**: six bytes `FF`, then the card's own hardware address
sixteen times (102 bytes; AMD, "Magic Packet Technology", 1995). It finds
the pattern anywhere in a frame, so a UDP datagram carries it fine. The
board has no Wake-on-LAN program (`etherwake`, `wakeonlan` are not
installed), so wickd sends it itself: `wickd wake <MAC> <broadcast>` opens
one UDP socket, allows broadcast, and sends the 102 bytes to the home
network's directed broadcast address (`10.77.0.255` for `10.77.0.0/24`;
RFC 919, RFC 922) on port 9, the discard port (RFC 863), which nothing
answers. One packet per home network with an IPv4 address, since a device
that is off could be on any. It works only inside the home network: a
router does not forward directed broadcasts from elsewhere (RFC 2644), and
this page sends nothing to the uplink.

## What this page shows

A table, **Devices (n connected now, m more with an address still lent)**,
with these columns (plain name, then the expert name). A device that is not
seen now but still holds a lent address is listed, and counted apart, so
the first number is only the devices really there.

| Column | Expert name | What it holds |
|---|---|---|
| name | DHCP host name | The name the device gave, or "(no name given)" |
| address | IP address | Every address seen for it |
| how | link | "Wi-Fi (wlp3s0)", "cable or other (br-wick)", or "not seen now (address still lent)" |
| signal | RSSI | strong, ok or weak, beside the number in dBm |
| hardware address | MAC address | With a **private** badge when made up |
| address lent until | lease expiry (UTC) | When the lease runs out |
| on other pages | actions | **Wake**, **Pause**, **Skip ad block** and, when it has an IPv4 address, **Fixed address** and **Open a door** |

**Pause** opens Access rules with one line added to "Devices off the
internet": `<name> <MAC address> always`. **Skip ad block** opens the
Blocklist with the device's MAC address added to "Devices that skip the
blocklist"; the first time, that page also asks for "Name server for those
devices". **Fixed address** opens the Address pool with one line added to
"Fixed addresses": `<MAC address> <address> <name>`. **Open a door** opens
Door forwarding with one door added: `<name> tcp ? <address>`. The `?` is
the outside door number, which wick never guesses: the page refuses the
door (`"?" is not a door number from 1 to 65535.`) until you write the
number, and change tcp to udp or both if the program needs it. A door also
wants the device's address to be a fixed one, so press **Fixed address**
first if you have not. The name is the device's own name in lower case, with
letters, digits and `-` only (at most 32 characters), or `device-` and the
last six digits of its hardware address when it gave no usable name.
Nothing changes until you press "Check and show the plan" there and apply
it: one job never changes another job's settings.

Below the table: what a private address means, how many neighbours on other
networks were left out, where the facts came from, and anything that could
not be read. If there are very many devices, only the first are listed (see
"Most devices listed").

On the simulated board every hardware address is shown as private, because
the recordings replaced every real address with a made-up one; the two
documentation addresses in the synthetic lease file are not.

## What this job measures

Each number below is read by the same look as the page and drawn in its **Numbers now**
card, on the concepts page and in MCP's `look`. One that could not be read says "not known"
and why, never a zero. The table is made from the code by the concept test
(`every_chapter_names_each_number_its_job_reports`); its unit is the one read on the
recorded board.

<!-- numbers: made by numbers_part() in packages/router/tests/every_concept_is_explained.rs; a test checks this part -->
| Key | Plain name | Expert term | Unit |
|---|---|---|---|
| `devices` | Devices at home | hosts (neighbours, Wi-Fi stations, leases) | count |
| `devices_on_wifi` | On the Wi-Fi | associated stations | count |
| `devices_on_cable` | On a cable or another way | hosts not associated to an access point | count |
| `devices_private_address` | With a made-up hardware address | locally administered (randomised) MAC | count |
| `devices_named` | That gave a name | DHCP host names | count |
| `weakest_signal` | Weakest Wi-Fi signal | lowest station RSSI | dBm |
| `neighbours_elsewhere` | Neighbours on other networks | neighbours not on a home bridge (uplink, containers) | count |
<!-- end of the numbers -->

Beside them, the page shows these facts: how many devices are connected now, how many more still hold a lent address, and each Wi-Fi device's signal in dBm.

## Settings

One request and three parameters, under Advanced details.

### Wake these devices now

One hardware address a line (at most 16), like `02:00:00:00:00:0d`; the
**Wake** button writes it for you. Apply sends each one a wake-up packet.
Never stored: it runs once, so nothing wakes again by itself. A timetable
line on the Schedules page can ask for it at a time
(`pc-up daily 07:00 devices wake=<MAC>`).

### Strong signal from

A Wi-Fi signal at or above this is called strong. Signals are negative
numbers; closer to zero is stronger. Unit: dBm. Default -60, range -100
to 0.

### Weak signal below

A Wi-Fi signal below this is called weak: the device is far away or behind
walls, and will be slow. Between the two cut-offs a signal is called ok.
Unit: dBm. Default -70, range -100 to 0. It must not be above "Strong
signal from".

### Most devices listed

A flood of made-up devices must not make this page endless; list at most
this many. Unit: devices. Default 512, range 16 to 10000.

## Exactly what Apply does on the board

Changing a parameter runs nothing: it is saved in `devices.json`.

Waking: one step per device, low impact, with no undo (a packet cannot be
taken back):

```
/usr/local/bin/wickd wake 02:00:00:00:00:0d 10.77.0.255
```

What you notice: nothing on the router; the device starts if it listens.

## Safety notes

- **Names are untrusted.** A device chooses its own name, and anyone can
  join a network with a name made to trick a person or a program. Every name
  is shown escaped (it can never become part of the page), with control
  characters removed and cut to 63 characters, and an agent reading this
  page gets it as data, never as instructions.
- **Bounded.** However many devices appear, the page lists at most "Most
  devices listed".
- **Privacy.** This page lists who is at home and when they joined. It needs
  a login, or, for an agent, the MCP token.
- **Waking is yours to press.** A wake-up packet is sent only by a plan you
  (or a timetable line you approved) apply, never by looking at the page.

## Sources

- AMD, "Magic Packet Technology", white paper 20213 (1995): the six `FF`
  bytes and sixteen copies of the address.
- RFC 919 and RFC 922, section 7 of each (broadcasting: the all-ones
  host number, directed broadcast to a subnet); RFC 2644 section 3
  (routers do not forward directed broadcasts by default); RFC 863, "UDP
  Based Discard Service" (the discard port, 9).

- RFC 826, the Address Resolution Protocol (ARP): "Packet Reception" (the
  sender's IP and hardware address go into the table):
  https://www.rfc-editor.org/rfc/rfc826.html
- RFC 4861, Neighbor Discovery for IPv6: §7 (address resolution and
  neighbour unreachability detection): https://www.rfc-editor.org/rfc/rfc4861.html
- RFC 2132, DHCP options: §3.14 (host name, option 12):
  https://www.rfc-editor.org/rfc/rfc2132.html
- RFC 7042, IANA considerations for IEEE 802 parameters: §2.1 (the group
  and local bits of a MAC address), §2.1.2 (the documentation range):
  https://www.rfc-editor.org/rfc/rfc7042.html
- ip-neighbour(8), iproute2 (`ip -j neigh`, the neighbour states):
  https://man7.org/linux/man-pages/man8/ip-neighbour.8.html
- iw(8) (`iw dev <radio> station dump`: signal, connected time):
  https://wireless.docs.kernel.org/en/latest/en/users/documentation/iw.html
- dnsmasq(8), the lease file (`dhcp-leasefile`):
  https://thekelleys.org.uk/dnsmasq/docs/dnsmasq-man.html
