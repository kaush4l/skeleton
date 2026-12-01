# Address pool

Every device on the home network needs its own address, like every house
on a street needs its own number. Without one, nobody could send it a
letter.

When a phone joins the Wi-Fi, it does not know its number yet, so it calls
out: "Hello, may I have a number?" The router keeps a pool of free numbers,
picks one, and lends it to the phone for a while, say an hour. That loan is
called a lease. Before the hour is up, the phone asks again and usually gets
the same number back. If the phone leaves and stops asking, the number goes
back into the pool for someone else.

Some devices are easier to find if they always live at the same number, like
a printer. You can write that down once: "the device with this hardware
address always gets 10.77.0.50". That is a fixed address.

This page shows the home network, which numbers the pool lends and for how
long, how many are lent right now, and your list of fixed addresses.

## How it really works

The pool is a DHCP server for IPv4 (DHCPv4, RFC 2131). A client broadcasts a
DISCOVER, the server OFFERs an address, the client REQUESTs it and the server
ACKs it, with a lease time. Clients renew before the lease runs out.

- **Range.** The server lends addresses from a dynamic range inside the home
  network's subnet (for the board, 10.77.0.0/24, router at 10.77.0.1). The
  range must not include the network's first address (the network itself),
  its last address (broadcast) or the router's own address.
- **Static leases.** A reservation ties a MAC address to one address. The
  address must be inside the subnet; it may be outside the dynamic range.
- **IPv6.** Handing out IPv6 addresses (DHCPv6, RFC 9915, which obsoletes
  RFC 8415; and router advertisements, RFC 4861) is not part of this page
  yet.

## The ways

One way does this job today. Later ways could be a standalone dnsmasq, or
odhcpd.

### NetworkManager shared mode (dnsmasq)

Trade-off: nothing extra to install, and it follows the home network's
profile; every change restarts the home network for a few seconds.

On the board, the home network is the NetworkManager profile `wick-lan`
(bridge `br-wick`, address 10.77.0.1/24) in "shared" mode. NetworkManager
starts its own dnsmasq for the bridge, and that dnsmasq is the pool.
NetworkManager 1.46 has two settings for it: `ipv4.shared-dhcp-range` and
`ipv4.shared-dhcp-lease-time`. Fixed addresses go in a dnsmasq file,
`/etc/NetworkManager/dnsmasq-shared.d/wick-fixed-addresses.conf`, which the
dnsmasq of every shared profile reads when it starts.

- Needs: `nmcli` (`apt install network-manager`) and `dnsmasq`
  (`apt install dnsmasq-base`).
- Reads: the profile's address and pool settings
  (`nmcli -t -f ... connection show wick-lan`), `ip -j addr` and `iw dev`
  (to find the access points that are ports of the bridge), the fixed-address
  file, and the lease file `/var/lib/NetworkManager/dnsmasq-br-wick.leases`.
- The profile's name is kept in `address-pool.json` (`profile`); it is not
  on the page.

## What this page shows

- **The pool now**: the home network (subnet with the router's address), the
  interface it is served on, the range lent now ("the program's own default"
  when none is set), the lease time, and how many addresses are lent right
  now. "Read from" says where the facts came from, and anything that could
  not be read is listed. A link leads to the Devices page.
- **Fixed addresses**: a table of each device's hardware address, the
  address it always gets, and its name.
- The settings form, what this way may read and change on the machine, and
  what was read just now.

## Settings

### First address to lend

The first address of the pool, like 10.77.0.100. Leave both this and the
last address empty to use the program's own range. Expert note: dynamic
range start.

### Last address to lend

The last address of the pool, like 10.77.0.200. It must not be lower than
the first, and the range must leave out the router's own address and stay
inside the home network. Expert note: dynamic range end.

### How long an address is lent

In seconds. 0 means the program's own default. One hour (3600) suits most
homes. Any other value must lie between the two parameters below. Expert
note: lease time.

### Fixed addresses

One device per line: its hardware (MAC) address, the address it should
always get, and a name if you like, separated by spaces:

```
02:00:00:00:00:0d 10.77.0.50 printer
```

Each address must be a free address inside the home network (not the
router's own, not the first or last), each device may appear once, and each
address may be given once. A name uses letters, digits and `-`, up to 63
characters. Expert note: static leases (`dhcp-host`).

### Shortest lease allowed

The shortest lease this page accepts. Very short leases make devices ask
again and again. Unit: seconds. Default 120, range 120 to 86400.

### Longest lease allowed

The longest lease this page accepts. Long leases keep addresses taken by
devices that left. Unit: seconds. Default 604800 (one week), range 3600 to
31536000.

### Most fixed addresses

How many fixed addresses the list may hold. Unit: addresses. Default 256,
range 1 to 4096.

## Exactly what Apply does on the board

One step: "Change the address pool and restart the home network (wick-lan)".
It holds only the parts that change:

```
write /etc/NetworkManager/dnsmasq-shared.d/wick-fixed-addresses.conf   (only if the fixed list changed)
nmcli connection modify wick-lan ipv4.shared-dhcp-range 10.77.0.100,10.77.0.200 ipv4.shared-dhcp-lease-time 3600   (only if the range or lease changed)
nmcli connection up wick-lan
systemctl restart hostapd@wlp3s0.service
```

The fixed-address file has a header line and one line per device:

```
# Written by wick-router (address pool). Fixed addresses for the home network.
dhcp-host=02:00:00:00:00:0d,10.77.0.50,pixel-9
```

Why hostapd is restarted too: on the board, hostapd adds the radio to
`br-wick` itself, and bringing the profile up again can rebuild the bridge
without the radio. Restarting hostapd for every access point in the bridge
puts it back.

Undo: put back the old fixed-address file (or remove it, if there was none),
set the old range and lease again (for example
`nmcli connection modify wick-lan ipv4.shared-dhcp-range '' ipv4.shared-dhcp-lease-time 0`
for the default), then `nmcli connection up wick-lan` and
`systemctl restart hostapd@wlp3s0.service`.

If nothing differs from what the machine has, nothing runs.

### Impact and what you will notice

- A change to the fixed addresses alone is **low impact**: it cannot cut
  anyone off or open the router up, and the restart recovers by itself. An
  agent may apply it without asking you.
- A new range or lease time is **high impact**: it changes what every device
  gets. An agent's plan waits for your approval.

You will notice: the home network restarts. Every device drops for a few
seconds, and Wi-Fi devices too, because the access point is restarted to
rejoin the bridge. Devices keep their addresses until their lease ends.

## Safety notes

- **Keep or undo.** After Apply you have 90 seconds (the server parameter
  `keep_window_seconds`) to press Keep. If the restart cut you off and you
  cannot press Keep, everything goes back by itself. If wickd stops before
  you press Keep, the change is undone when it starts again.
- **The bridge and the radio.** Never bring `wick-lan` up by hand without
  restarting `hostapd@wlp3s0.service` afterwards; the Wi-Fi may fall out of
  the bridge. The plan always does both.
- **Shared file.** Files in `/etc/NetworkManager/dnsmasq-shared.d/` are read
  by every shared profile, not only `wick-lan`.
- **Untrusted names.** The names devices give themselves come from the
  network. They are shown escaped and cut to 63 characters, and they are
  never written into a configuration file: only the names you type in the
  fixed list are, after checking.
- **Agents.** An AI agent using MCP goes through the same checks and plans.
  It may add fixed addresses; a new range or lease waits for you.
