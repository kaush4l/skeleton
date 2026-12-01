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

This page only looks. It changes nothing on the router. Beside each device
are two buttons that take you to another page with the device already
written in: **Pause** (Access rules: keep it off the internet) and **Fixed
address** (Address pool: always give it the same address). There you read
the line, check the plan and apply it, like any change.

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
- Changes: nothing.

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
| on other pages | actions | **Pause** and, when it has an IPv4 address, **Fixed address** |

**Pause** opens Access rules with one line added to "Devices off the
internet": `<name> <MAC address> always`. **Fixed address** opens the
Address pool with one line added to "Fixed addresses": `<MAC address>
<address> <name>`. The name is the device's own name in lower case, with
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

## Settings

This job has no settings of its own, only three parameters, under Advanced
details.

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

Nothing runs. Applying only saves the new cut-offs in `devices.json`. The
plan page says "Nothing on the machine needs to change", and there is no
waiting for Keep.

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

## Sources

- RFC 826, the Address Resolution Protocol (ARP):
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
