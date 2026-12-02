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
- For a device on the Wi-Fi: how much it **got and sent** since it joined,
  how **fast** it is downloading and uploading **now**, how long it has been
  **joined**, and when the router **last heard** it. Under the table, the
  whole house on the Wi-Fi added up.

**When names are missing.** A device's name is written in one place: the
address pool's lease file. On the board that file sits in a folder only
root may open, so wickd can read it only through its root helper, which
comes with wickd installed as the service (`sudo wickd install`, then
`sudo wickd install --apply`). When wickd runs on its own, the page says so
in a yellow **Names are missing** line, and asks the home network's own
name server instead: it answers who an address belongs to with the name
the device gave. Any name found that way is shown, and the line says how
many came from there.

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
  Wi-Fi, their signal (in dBm, received signal strength), how long they
  have been connected (`connected time`), how long ago the access point last
  heard each (`inactive time`), and the bytes it handed each (`tx bytes`,
  the device's download) and got from each (`rx bytes`, its upload) since
  it joined. Read with `iw dev <radio> station dump`, which needs no root.
- **The lease file** of the address pool: the address each device was lent,
  until when, and the host name it gave (DHCP option 12, RFC 2132 §3.14). On the board:
  `/var/lib/NetworkManager/dnsmasq-br-wick.leases` (NetworkManager's shared
  mode), or `/var/lib/wick-dnsmasq/br-wick.leases` (the address pool's own
  dnsmasq); both are asked, and the one that does not exist shows as "no such
  file". NetworkManager's folder is root's own (mode 0700), so without the
  root helper it cannot be read.
- **The home name server**, only when no lease file could be read: for each
  device with no name and an IPv4 address, one DNS question for the name of
  its address (a PTR record, RFC 1035 §3.5: `203.0.77.10.in-addr.arpa`),
  sent by wickd itself to port 53 of the home network's own address. The
  dnsmasq that lends the addresses also answers in DNS with the names the
  devices gave. At most 16 questions a look (`MOST_NAMES_ASKED`), each
  waiting at most 300 ms (`NAME_WAIT_MS`): the server is the router itself.
  Not yet seen answering on the board itself: if it does not, the line says
  the name server did not know them either.

**Speed now.** The station list's counts are totals since the device
joined. Two looks a little apart give the speed: the bytes between them
times 8, over the joined seconds between them (`connected time`, the
access point's own clock, so the router's clock is not asked). The first
look of the page has no speed yet; the next has. The same answer read
twice keeps the speed it had; a device that joined again starts afresh.
Devices on a cable have no station list: the Usage page counts every
device, on a cable too, when its counting table is loaded.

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
  lease file of each home network, then, only when no lease file could be
  read, `probe name <home address>:53 <device address>` for each unnamed
  device.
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
| got / sent | station tx / rx bytes | Bytes the access point handed it and got from it since it joined, as `106.8 MB / 3.2 MB`; `-` on a cable |
| now (down / up) | throughput | Its speed from the last two looks, as `10.0 Mbit/s / 1.0 Mbit/s`; `-` on the first look |
| joined for | connected time | How long it has been on the Wi-Fi |
| last heard | inactive time | `10 s ago` on the Wi-Fi; on a cable, the neighbour table's word: "answering now" or "a while ago" |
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

Below the table: the whole house on the Wi-Fi, "got 106.8 MB, sent 3.2 MB;
now 10.0 Mbit/s down, 1.0 Mbit/s up"; what a private address means, how many neighbours on other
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
| `house_down` | Got by the Wi-Fi devices | sum of station tx bytes since each joined | bytes |
| `house_up` | Sent by the Wi-Fi devices | sum of station rx bytes since each joined | bytes |
| `house_down_rate` | Download now | sum of station tx throughput | not known on the recorded board: a speed needs two looks of the access point's list; the next look has one |
| `house_up_rate` | Upload now | sum of station rx throughput | not known on the recorded board: a speed needs two looks of the access point's list; the next look has one |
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
