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
ACKs it, with a lease time (RFC 2131 §3.1; the lease time is option 51,
RFC 2132 §9.2). Clients renew before the lease runs out: by default at half
the lease, and from any server at seven eighths (RFC 2131 §4.4.5).

- **Range.** The server lends addresses from a dynamic range inside the home
  network's subnet (for the board, 10.77.0.0/24, router at 10.77.0.1). The
  range must not include the network's first address (the network itself),
  its last address (broadcast) or the router's own address.
- **Static leases.** A reservation ties a MAC address to one address. The
  address must be inside the subnet; it may be inside or outside the dynamic
  range (dnsmasq never lends a reserved address to another device).
- **IPv6.** Handing out IPv6 addresses (DHCPv6, RFC 9915, which obsoletes
  RFC 8415; and router advertisements, RFC 4861) is not part of this page
  yet.

## The ways

Two ways do this job. The board runs the first.

One way does the job at a time: the one wickd found running when it
first started (or, when none was running, the first that can run here).
The form offers no way choice. Switching needs a handover plan (stop one
program, start the other), which is not written yet, so it is not
offered; a settings file edited by hand to name the other way is
refused, and the page says why (architecture A31).

### NetworkManager shared mode (dnsmasq)

Trade-off: nothing extra to install, and it follows the home network's
profile; a new fixed address needs no restart, but changing or removing one
restarts the home network for a few seconds, and before NetworkManager 1.52
the range and the lease time are NetworkManager's own.

On the board, the home network is the NetworkManager profile `wick-lan`
(bridge `br-wick`, address 10.77.0.1/24) in "shared" mode. NetworkManager
starts its own dnsmasq for the bridge, and that dnsmasq is the pool. Fixed
addresses go in one file of wick's shared folder,
`/etc/wick/dnsmasq/dhcp-hosts.d/address-pool`, one line per device. One wick
drop-in, `/etc/NetworkManager/dnsmasq-shared.d/wick.conf`, tells dnsmasq to
watch that folder (`dhcp-hostsdir=`); name lookup, the blocklist and hosting
use its sister folder for names (`hostsdir=`). dnsmasq(8) says new or changed
files in the folder "are read automatically, without the need to send
SIGHUP", but a record from a file that is "deleted or changed after it has
been read" stays "until dnsmasq receives a SIGHUP, or is restarted". So:

- **adding** a fixed address is one file write: nobody drops;
- **changing or removing** one also restarts the home network, so dnsmasq
  forgets the old line;
- the **first** plan that needs the folder also writes the drop-in, which
  dnsmasq reads only when it starts: the home network restarts once.

An older wick kept fixed addresses in
`/etc/NetworkManager/dnsmasq-shared.d/wick-fixed-addresses.conf`; this way
still reads it, and removes it (with one restart) the next time the pool
changes.

The range and the lease time: NetworkManager 1.46 (the board's) has no
setting for them. It lends a range it works out from the profile's address
(for 10.77.0.1/24: 10.77.0.10 to 10.77.0.254; up to eight addresses next to
the router are left for fixed ones) for one hour. The page shows that range
and says NetworkManager chose it. Changing the range or the lease with this
way is refused with a sentence that points to the dnsmasq way. NetworkManager
1.52 added `ipv4.shared-dhcp-range` and `ipv4.shared-dhcp-lease-time`; with
1.52 or later this way reads and changes them.

- Needs: `nmcli` (`apt install network-manager`) and `dnsmasq`
  (`apt install dnsmasq-base`).
- Reads: `nmcli --version` (to know which fields exist), the profile's
  interface, method and address
  (`nmcli -t -f connection.interface-name,ipv4.method,ipv4.addresses connection show wick-lan`),
  the pool fields only from 1.52 on, `ip -j addr` and `iw dev` (to find the
  access points that are ports of the bridge), wick's drop-in, the
  fixed-address file (and the older one, if it is there), the lease file
  `/var/lib/NetworkManager/dnsmasq-br-wick.leases` and `/etc/hostname` (the
  router's own name, which no device may take).
- Its own setting: the profile's name, kept in `address-pool.json` under
  `way_settings` (`profile`); it is not on the page.

### dnsmasq of its own

Trade-off: you choose the range and the lease time, and a new fixed address
needs only a reload (nobody drops); it needs its own systemd unit installed,
and the home network must not also be a NetworkManager shared profile (two
pools on one network would fight).

wickd writes a dnsmasq configuration of its own, and one dnsmasq runs per home
network as `wick-dnsmasq@<interface>.service`:

- `/etc/wick-dnsmasq/br-wick.conf`: the interface, the range and lease
  (`dhcp-range=`), the lease file, the fixed-address file, and two lines that
  make dnsmasq ignore a device calling itself `wpad`;
- `/etc/wick-dnsmasq/br-wick.hosts`: one fixed address per line
  (`02:00:00:00:00:0d,10.77.0.50,printer`), re-read on `systemctl reload`;
- `/var/lib/wick-dnsmasq/br-wick.leases`: who has which address now.

Like NetworkManager's shared mode, this dnsmasq also answers name lookups on
the home network, passing them on to the router's own resolver.

The unit is something you install once (the page lists it under "needs
something" until it is there). Save this as
`/etc/systemd/system/wick-dnsmasq@.service`, then run
`systemctl daemon-reload`:

```
[Unit]
Description=wick-router address pool (dnsmasq) on %i
After=network.target

[Service]
ExecStart=/usr/sbin/dnsmasq --keep-in-foreground --conf-file=/etc/wick-dnsmasq/%i.conf
ExecReload=/bin/kill -HUP $MAINPID
StateDirectory=wick-dnsmasq
Restart=on-failure

[Install]
WantedBy=multi-user.target
```

- Needs: `dnsmasq` (`apt install dnsmasq-base`) and the unit above.
- Reads: `ip -j addr`, its two files, its lease file, `/etc/hostname`, and
  `systemctl show -p ActiveState --value wick-dnsmasq@br-wick.service`.
- Its own setting: the interface it serves (`br-wick` unless
  `address-pool.json` says otherwise under `way_settings`).
- Not yet run on the board, which uses NetworkManager's shared mode; it is
  tested with hand-written answers.

## What this page shows

- **The pool now**: the home network (subnet with the router's address), the
  interface it is served on, the range lent now and the lease time (with who
  chose them, when it was the program and not you), and how many addresses
  are lent right now. "Read from" says where the facts came from, and anything that could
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

In seconds. 0 means the program's own default (one hour for both ways). One
hour (3600) suits most homes. Any other value must lie between the two
parameters below. Expert note: lease time.

### Fixed addresses

One device per line: its hardware (MAC) address, the address it should
always get, and a name if you like, separated by spaces:

```
02:00:00:00:00:0d 10.77.0.50 printer
```

Each address must be a free address inside the home network (not the
router's own, not the first or last), each device may appear once, and each
address may be given once. An address another device holds right now is
refused: giving it away would cut that device off.

The hardware address must be one device's own: not all zeros, and not a
group address (multicast or broadcast, like `ff:ff:ff:ff:ff:ff`).

A name uses letters, digits and `-`, up to 63 characters, not only digits,
and not starting or ending with `-` (RFC 952 and RFC 1123). Some names are
refused because they mean something on a home network: `wpad` (Windows and
browsers ask for it to find a web proxy, so a device with that name could see
everyone's web traffic), `isatap`, `localhost`, `localdomain`, `local` and
`broadcasthost`. So are the router's own name and a name another device uses
now. Expert note: static leases (`dhcp-host`).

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

### With NetworkManager shared mode

Up to two steps, holding only the parts that change. First, when the fixed
list changed (low impact):

```
write /etc/wick/dnsmasq/dhcp-hosts.d/address-pool
```

with one `<mac>,<address>[,<name>]` line per device, nothing else:

```
02:00:00:00:00:0d,10.77.0.50,pixel-9
```

Then, only when dnsmasq must start again (a fixed address changed or was
removed, the range or lease changed, the folders are not on yet, or the older
file is still there), one high-impact step, "Restart the home network
(wick-lan) so its dnsmasq reads the pool again":

```
write /etc/wick/dnsmasq/hosts.d/wick-folder           (the first time: an empty file)
write /etc/wick/dnsmasq/dhcp-hosts.d/wick-folder      (the first time: an empty file)
write /etc/NetworkManager/dnsmasq-shared.d/wick.conf  (the first time)
remove /etc/NetworkManager/dnsmasq-shared.d/wick-fixed-addresses.conf   (only if an older wick left it)
nmcli connection modify wick-lan ipv4.shared-dhcp-range 10.77.0.100,10.77.0.200 ipv4.shared-dhcp-lease-time 3600   (NetworkManager 1.52 or later, only if the range or lease changed)
nmcli connection up wick-lan
systemctl restart hostapd@wlp3s0.service
```

The drop-in turns on both folders and keeps the two `wpad` lines for every
job:

```
# Written by wick-router (docs/architecture.md, A24). wickd rewrites it.
# dnsmasq re-reads the files in these two folders by itself; each wick job writes one file there.
hostsdir=/etc/wick/dnsmasq/hosts.d
dhcp-hostsdir=/etc/wick/dnsmasq/dhcp-hosts.d
dhcp-name-match=set:wpad-ignore,wpad
dhcp-ignore-names=tag:wpad-ignore
```

Why hostapd is restarted too: on the board, hostapd adds the radio to
`br-wick` itself, and bringing the profile up again can rebuild the bridge
without the radio. Restarting hostapd for every access point in the bridge
puts it back.

Undo: put back the old files (or remove them, if there were none), set the
old range and lease again (1.52 and later), then
`nmcli connection up wick-lan` and `systemctl restart hostapd@wlp3s0.service`.
To verify on the board (NetworkManager 1.46, dnsmasq 2.90): that the shared
dnsmasq reads the drop-in and watches the folder, before apply mode is used.

### With dnsmasq of its own

A change to the range or lease writes `/etc/wick-dnsmasq/br-wick.conf` (and
the hosts file, if it changed too) and runs
`systemctl restart wick-dnsmasq@br-wick.service`. A change to the fixed
addresses alone writes `/etc/wick-dnsmasq/br-wick.hosts` and runs
`systemctl reload wick-dnsmasq@br-wick.service`: dnsmasq re-reads the list
and nobody is dropped. Undo puts the old files back and restarts or reloads
again.

If nothing differs from what the machine has, nothing runs.

### Impact and what you will notice

Impact is not chosen by the plan: each command a way may run is rated in its
declaration (shown on this page), and a step is as risky as its riskiest
command.

- With NetworkManager shared mode, a **new** fixed address is **low
  impact** (once the folders are on): the file write is rated low, dnsmasq
  reads the new line by itself, and an address another device holds is
  refused. Changing or removing one, a new range or lease, and the first
  plan are **high impact**: `nmcli connection up` restarts the whole home
  network, and an agent's plan waits for your approval.
- With dnsmasq of its own, a fixed-address change is **low impact** (the
  write and the reload are rated low: nobody is dropped, and an address
  another device holds is refused). A new range or lease is **high impact**:
  it changes what every device gets, and dnsmasq restarts.
- Changing a parameter on this page (the advanced settings) is high impact
  for an agent too, even though nothing runs: parameters are the limits the
  checks use.

You will notice (NetworkManager shared mode, when it restarts): every device
drops for a few seconds, and Wi-Fi devices too, because the access point is
restarted to rejoin the bridge. A new fixed address alone is not noticed. Devices keep their addresses
until their lease ends. (dnsmasq of its own: a restart makes devices that ask
for an address wait a few seconds; a reload is not noticed.)

## Safety notes

- **Keep or undo.** After Apply you have the keep window (the server
  parameter `keep_window_seconds`, 90 seconds unless the owner changed it)
  to press Keep. If the restart cut you off and you
  cannot press Keep, everything goes back by itself. If wickd stops before
  you press Keep, the change is undone when it starts again.
- **The bridge and the radio.** Never bring `wick-lan` up by hand without
  restarting `hostapd@wlp3s0.service` afterwards; the Wi-Fi may fall out of
  the bridge. The plan always does both.
- **Shared folder.** Files in `/etc/NetworkManager/dnsmasq-shared.d/` and
  wick's two folders are read by every shared profile's dnsmasq, not only
  `wick-lan`'s. Each wick job writes only its own file there.
- **Untrusted names.** The names devices give themselves come from the
  network. They are shown escaped and cut to 63 characters, and they are
  never written into a configuration file: only the names you type in the
  fixed list are, after checking. A device that calls itself `wpad` is
  ignored by dnsmasq (the two `wpad` lines above).
- **Agents.** An AI agent using MCP goes through the same checks and plans.
  With either way an agent may add a fixed address itself (low impact);
  every other pool change waits for you.

## Sources

- RFC 2131, DHCP: §3.1 (the DISCOVER, OFFER, REQUEST, ACK exchange), §4.4.5
  (renewing at half the lease, rebinding at seven eighths):
  https://www.rfc-editor.org/rfc/rfc2131.html
- RFC 2132, DHCP options: §3.14 (host name, option 12), §9.2 (lease time,
  option 51): https://www.rfc-editor.org/rfc/rfc2132.html
- RFC 9915, DHCPv6 (obsoletes RFC 8415), for the IPv6 part this page does
  not do yet: https://www.rfc-editor.org/rfc/rfc9915.html
- dnsmasq(8), version 2.90 (`dhcp-range`, `dhcp-host`, `dhcp-hostsdir`, the
  quoted lines on re-reading a folder):
  https://thekelleys.org.uk/dnsmasq/docs/dnsmasq-man.html
- nm-settings-nmcli(5), NetworkManager (`ipv4.method shared`, and from 1.52
  `ipv4.shared-dhcp-range` and `ipv4.shared-dhcp-lease-time`):
  https://networkmanager.dev/docs/api/latest/nm-settings-nmcli.html
- The research notes behind this chapter: `docs/research/networking-sources.md`.
