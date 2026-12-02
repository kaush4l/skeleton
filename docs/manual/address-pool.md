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

With the number, the router tells the phone a few more things: "send
letters for far away to me" (the gateway), "ask me for names" (the name
server). Usually the router names itself. You can name someone else, like a
time server or the computer that other computers start from over the cable:
those are DHCP options.

A home can have more than one street (a guest network, a street for
cameras: the Home network page makes them). Each street has its own pool.

This page shows the home network, which numbers the pool lends and for how
long, how many are lent right now, the pools on the other networks, your
list of fixed addresses and your DHCP options.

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
- **Options.** With the address the server sends options (RFC 2132):
  the router (option 3, section 3.5), the name servers (6, section 3.8), the
  domain name (15, section 3.17), the NTP servers (42, section 8.3), the
  TFTP server name (66, section 9.4) and the boot file (67, section 9.5;
  with the BOOTP `file` and `sname` fields and `siaddr`, RFC 2131 section
  2, that is how a computer starts over the network, PXE). An option's
  length is one octet (RFC 2132 section 2), so a list holds at most 63
  IPv4 addresses.
- **Several networks.** Each home network is its own subnet with its own
  DHCP server. A client's first DHCP message is a broadcast, which never
  crosses a router, so each pool serves only the devices of its own network
  (a relay agent would carry it across, RFC 1542 section 4; none is used).
- **IPv6.** Handing out IPv6 addresses (DHCPv6, RFC 9915, which obsoletes
  RFC 8415; and router advertisements, RFC 4861) is not part of this page
  yet.

## The ways

Two ways do this job. The board runs the first.

One way does the job at a time: the one wickd found running when it
first started (or, when none was running, the first that can run here).
Moving to the other way is a handover plan (below, "Moving the pool to the
other way"): under Advanced details, **Way** offers the other way when it
can run here (the dnsmasq way needs its unit installed), and choosing it
plans the whole move as one high-impact plan (architecture A67, which
amends A31).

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

**Other networks.** Every other bridge NetworkManager keeps on disk and runs
in shared mode (the guest network `br-guest` that the Home network page
makes, a VLAN's network) has a dnsmasq of its own, started the same way.
This way finds them in the profile list (Docker's bridges are kept in
memory only and are never asked), shows each one's pool, and accepts a
fixed address on any of them: the one fixed-address file is read by every
shared dnsmasq, and each serves only its own subnet.

**DHCP options** go in one more drop-in,
`/etc/NetworkManager/dnsmasq-shared.d/wick-dhcp-options.conf`. Every shared
dnsmasq reads that folder, so each line is limited to its network by the
bridge's own tag: dnsmasq sets "a tag whose name is the name of the
interface on which the request arrived" (dnsmasq(8), NOTES), and
`dhcp-option=tag:br-guest,...` reaches only devices on `br-guest`. dnsmasq
reads the file when it starts, so a change is checked first
(`dnsmasq --test` on a copy, `/etc/wick-dnsmasq/shared-options.check`),
then restarts each network whose lines changed. Options work on
NetworkManager 1.46: they are not something it fixes itself.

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
  `/var/lib/NetworkManager/dnsmasq-br-wick.leases`, `/etc/hostname` (the
  router's own name, which no device may take), the profile list
  (`nmcli -t -f NAME,UUID,TYPE,DEVICE,ACTIVE,FILENAME connection show`) and
  each other shared bridge's profile and lease file, the options drop-in,
  and `wick-no-pool-br-wick.conf` (if it is there, the pool on `br-wick`
  was handed to dnsmasq of its own, and this way says it does not run it).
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
  (`dhcp-range=`), the lease file, the fixed-address file, two lines that
  make dnsmasq ignore a device calling itself `wpad`, then the DHCP options
  for `br-wick`; a copy, `/etc/wick-dnsmasq/br-wick.check`, is checked with
  `dnsmasq --test --conf-file=/etc/wick-dnsmasq/br-wick.check` before the
  real file is written;
- `/etc/wick-dnsmasq/br-wick.hosts`: one fixed address per line
  (`02:00:00:00:00:0d,10.77.0.50,printer`), re-read on `systemctl reload`;
- `/var/lib/wick-dnsmasq/br-wick.leases`: who has which address now.

Like NetworkManager's shared mode, this dnsmasq also answers name lookups on
the home network, passing them on to the router's own resolver. While
NetworkManager shares the bridge (its home profile `wick-lan` is in shared
mode, read from the machine), NetworkManager's dnsmasq answers names there,
so this dnsmasq lends addresses only: `port=0`, and
`dhcp-option=option:dns-server,10.77.0.1` names NetworkManager's name
server (dnsmasq names itself only when it answers names on port 53), unless
your own `dns` option names others. Once the home network leaves shared
mode (its routed way), this dnsmasq's next plan drops `port=0` and answers
names itself, reading wick's names folder (`hostsdir=/etc/wick/dnsmasq/hosts.d`,
made first by an empty marker file) as NetworkManager's dnsmasq did: local
names and the blocklist's exact names keep working there.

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
- Reads: `ip -j addr`, its two files, its lease file, `/etc/hostname`,
  `systemctl show -p ActiveState --value wick-dnsmasq@br-wick.service`, the
  home profile's fields (whether NetworkManager shares the bridge), and,
  while it does not lend yet, NetworkManager's lease file on the bridge (to
  carry the leases across).
- It serves one network: a fixed address or an option on another network
  is refused with it.
- Its own setting: the interface it serves (`br-wick` unless
  `address-pool.json` says otherwise under `way_settings`).
- Not yet run on the board, which uses NetworkManager's shared mode; it is
  tested with hand-written answers.

## Moving the pool to the other way

The board runs NetworkManager's shared mode, which chooses the range and the
lease time itself (before 1.52). To choose them, choose "dnsmasq of its own"
under Advanced details › Way, with the first and last address and the lease
time (left empty, the range is the one NetworkManager lends now, 10.77.0.10
to 10.77.0.254 on the board, so devices keep their addresses): the pool
moves to dnsmasq of its own on the same bridge. NetworkManager keeps the bridge, the name
server, the IPv6 announcements and the internet sharing; only the lending
of addresses moves. One high-impact plan of two steps does it, and undo
puts all of it back. First NetworkManager's half, run as its way:

```
write /etc/NetworkManager/dnsmasq-shared.d/wick-no-pool-br-wick.conf   (dhcp-ignore=tag:br-wick)
remove /etc/wick/dnsmasq/dhcp-hosts.d/address-pool          (if it is there)
remove /etc/NetworkManager/dnsmasq-shared.d/wick-dhcp-options.conf     (if it is there)
nmcli connection up wick-lan
systemctl restart hostapd@wlp3s0.service
```

then dnsmasq's half, run as its way:

```
write /etc/wick-dnsmasq/br-wick.check                       (the new settings, to check)
dnsmasq --test --conf-file=/etc/wick-dnsmasq/br-wick.check
write /etc/wick-dnsmasq/br-wick.conf                        (range, lease, options, port=0)
write /etc/wick-dnsmasq/br-wick.hosts                       (your fixed addresses, carried across)
write /var/lib/wick-dnsmasq/br-wick.leases                  (NetworkManager's leases as read, carried across)
systemctl enable --now wick-dnsmasq@br-wick.service
```

Between the two, for the second or so it takes, no pool lends on the
bridge; every device is dropping anyway while the bridge restarts, and asks
again. `dhcp-ignore=tag:br-wick` (dnsmasq(8), `--dhcp-ignore`, with the
interface's own tag) makes NetworkManager's dnsmasq ignore every DHCP
request on `br-wick` while it keeps answering names and announcing IPv6
there. Undo, newest first: `systemctl disable --now
wick-dnsmasq@br-wick.service`, then every file put back,
`nmcli connection up wick-lan` and `systemctl restart hostapd@wlp3s0.service`.

Before it: choose a range (dnsmasq of its own has none), and keep fixed
addresses and options on `br-wick` only (dnsmasq of its own serves one
network; the other networks stay with NetworkManager). After it, names that
devices give themselves are no longer answered by the router: give a name
that matters a line on the Name lookup page.

Moving back first turns `wick-dnsmasq@br-wick.service` off (`systemctl
disable --now`, as the dnsmasq way; its files stay for a return), then
writes NetworkManager's files again (turning wick's folders on the first
time), removes the no-pool drop-in and restarts the home network, as the
NetworkManager way. On NetworkManager before 1.52 it needs the range and lease
left empty. NetworkManager's dnsmasq does not know the leases the other
gave, but it pings an address before lending it (dnsmasq(8), `--no-ping`
is not set) and accepts a device renewing a free address in its range.

Every other plan that rebuilds the bridge (the Home network page's) restarts
`wick-dnsmasq@br-wick.service` when it runs: it was bound to the old bridge.

Expert note, how it is one plan: both ways take part in handovers
(`Way::HANDOVER`), through the concept's one seam: the old way's stop, then
the new way's start, each run, undone and recovered after a crash with its
own way's declaration. So neither way's declaration names the other's
commands: the dnsmasq way can never restart the bridge or the radio, and
NetworkManager's way never starts or stops the other dnsmasq (round-3
judging, CD3-03).

To verify on the board before apply mode offers it: that the no-pool
drop-in silences NetworkManager's dnsmasq on `br-wick` only, and that
renewals sent to the router reach `wick-dnsmasq@br-wick` (both bind port 67,
as dnsmasq allows several instances to with `bind-interfaces`); if they do
not, devices still renew by broadcast at seven eighths of the lease (RFC
2131, section 4.4.5).

## What this page shows

- **The pool now**: the home network (subnet with the router's address), the
  interface it is served on, the range lent now and the lease time (with who
  chose them, when it was the program and not you), and how many addresses
  are lent right now. "Read from" says where the facts came from, and anything that could
  not be read is listed. A link leads to the Devices page.
- **Pools on the other home networks**: each network's bridge, the
  router's address, the range lent (and who chose it), the lease time and
  how many addresses are lent now.
- **Fixed addresses**: a table of each device's hardware address, the
  address it always gets, and its name.
- **DHCP options**: each line, its network, and the line exactly as
  dnsmasq reads it.
- The settings form, what this way may read and change on the machine, and
  what was read just now.

## What this job measures

Each number below is read by the same look as the page and drawn in its **Numbers now**
card, on the concepts page and in MCP's `look`. One that could not be read says "not known"
and why, never a zero. The table is made from the code by the concept test
(`every_chapter_names_each_number_its_job_reports`); its unit is the one read on the
recorded board.

<!-- numbers: made by numbers_part() in packages/router/tests/every_concept_is_explained.rs; a test checks this part -->
| Key | Plain name | Expert term | Unit |
|---|---|---|---|
| `leases_in_use` | Addresses lent now | active DHCP leases | count |
| `pool_size` | Addresses in the pool | DHCP range size | count |
| `pool_full` | How full the pool is | lease occupancy | a share, in tenths of a percent |
| `fixed_addresses` | Fixed addresses | static leases (reservations) | count |
| `lease_seconds` | Each address lent for | DHCP lease time | seconds |
| `other_pools` | Pools on other home networks | DHCP ranges on other bridges | count |
<!-- end of the numbers -->

Beside them, the page shows these facts: how many addresses are lent right now on each home network, and the lease time.

## Settings

### First address to lend

The first address of the pool, like 10.77.0.100. Leave both this and the
last address empty for the range NetworkManager's shared mode lends in the
network (for 10.77.0.1/24: 10.77.0.10 to 10.77.0.254); dnsmasq of its own
lends the same one, so moving the pool from one way to the other keeps
every device's address. Expert note: dynamic range start.

### Last address to lend

The last address of the pool, like 10.77.0.200. It must not be lower than
the first, and the range must leave out the router's own address and stay
inside the home network. Expert note: dynamic range end.

### How long an address is lent

In seconds. 0 means the program's own default (one hour for both ways). One
hour (3600) suits most homes. Any other value must lie between the two
parameters below, "Shortest lease allowed" and "Longest lease allowed", and
the field says so: its largest is the longest lease allowed now. Unit:
seconds. Default 0, range 0, or 120 to 604,800 (one week) at the parameters'
first-start values; the longest can be raised to 31,536,000 (one year).
Expert note: lease time.

### Fixed addresses

One device per line: its hardware (MAC) address, the address it should
always get, and a name if you like, separated by spaces:

```
02:00:00:00:00:0d 10.77.0.50 printer
```

Each address must be a free address inside one of the pool's networks (not
the router's own, not the first or last), each device may appear once, and
each address may be given once. An address another device holds right now,
on any network, is refused: giving it away would cut that device off.

The hardware address must be one device's own: not all zeros, and not a
group address (multicast or broadcast, like `ff:ff:ff:ff:ff:ff`).

A name uses letters, digits and `-`, up to 63 characters, not only digits,
and not starting or ending with `-` (RFC 952 and RFC 1123). Some names are
refused because they mean something on a home network: `wpad` (Windows and
browsers ask for it to find a web proxy, so a device with that name could see
everyone's web traffic), `isatap`, `localhost`, `localdomain`, `local` and
`broadcasthost`. So are the router's own name and a name another device uses
now. Expert note: static leases (`dhcp-host`).

### DHCP options

What the pool tells devices besides their address, one per line: the
network's bridge, the option and its value. Under "Advanced details":
a wrong gateway or name server cuts a network off.

```
br-wick ntp 10.77.0.5
br-wick dns 10.77.0.1,192.0.2.53
br-guest domain guest.home.arpa
br-wick boot pxelinux.0 nas 10.77.0.5
```

The options: `router` (the gateway, one address on that network: a device
can only send to a gateway on its own network, RFC 2132 section 3.5), `dns`
(name servers, comma-separated, up to 63), `domain` (a domain name), `ntp`
(time servers, comma-separated), `tftp-server`
(the address a phone or a boot loader fetches files from, option 66) and
`boot` (the boot file, the boot server's name and its address: what a
computer starting over the network asks for; the router hands it out but
runs no TFTP server). Each network appears with each option once. The
network must be one the pool serves. Options by number are not offered on
purpose: option 252 (web proxy auto-discovery) would let one line send
every browser through a proxy, and option 121 (classless static routes, RFC
3442) can steer a device's traffic past its VPN (TunnelVision,
CVE-2024-3661). Expert note: DHCP options (RFC 2132), written as dnsmasq's
`dhcp-option=tag:<bridge>,option:<name>,...` and
`dhcp-boot=tag:<bridge>,<file>,<server name>,<server address>`.

While the router's time server runs (the Time server page), the pool also
tells devices on each network it serves to ask the router for the time
(`ntp` with the router's address), unless you wrote an `ntp` line for that
network yourself: yours wins. That line is not one of your settings; the
pool reads it from the machine (wick's chrony file allows the network and
`chrony.service` runs, `programs/chrony.rs`) and writes it after its own
mark in the options file, `# Added by wick from the machine, not from
settings: ...`, which is never read back as yours. When the time server
starts or stops, this page says the next plan here puts it right (the
network restarts once). Expert note: DHCP option 42, NTP servers (RFC 2132,
section 8.3).

### Way

Which program lends the addresses: NetworkManager's own dnsmasq (shared
mode), or a dnsmasq of its own. Choosing the other makes one handover plan
(see "Moving the pool to the other way"): devices keep their addresses, and
without Keep it all goes back. Offered only when the other way can run here
(dnsmasq of its own needs its unit installed). Always high impact.
Default: the way found running when wickd first started; on a machine where
none runs yet, the first that can run here, `nm-shared` (NetworkManager
shared mode). Expert note: a handover plan between two ways of one job
(architecture A67).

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

### Most DHCP options

How many lines the DHCP options list may hold. Unit: options. Default 32,
range 1 to 256.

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

When the DHCP options change, three more commands come first in that
step (or, when only another network's options change, in a step that
restarts only that network: `nmcli connection up wick-net-<name>`):

```
write /etc/wick-dnsmasq/shared-options.check
dnsmasq --test --conf-file=/etc/wick-dnsmasq/shared-options.check
write /etc/NetworkManager/dnsmasq-shared.d/wick-dhcp-options.conf
```

with one `dhcp-option=tag:<bridge>,option:<name>,<value>` (or
`dhcp-boot=tag:<bridge>,...`) line per option. With no options left, the
file is removed instead.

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

A change to the range, lease or options writes the copy
`/etc/wick-dnsmasq/br-wick.check`, runs
`dnsmasq --test --conf-file=/etc/wick-dnsmasq/br-wick.check`, writes
`/etc/wick-dnsmasq/br-wick.conf` (and the hosts file, if it changed too) and
runs `systemctl restart wick-dnsmasq@br-wick.service`. A change to the fixed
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
- **Options redirect people.** A `router` or `dns` line decides where a
  whole network's traffic and names go: a name server outside the router
  also skips the blocklist and local names. That is why options sit under
  "Advanced details" (an agent's change waits for you), why only named
  options exist, and why WPAD (252) and classless routes (121) are not
  among them.
- **Agents.** An AI agent using MCP goes through the same checks and plans.
  With either way an agent may add a fixed address itself (low impact);
  every other pool change waits for you.

## Sources

- RFC 2131, DHCP: §3.1 (the DISCOVER, OFFER, REQUEST, ACK exchange), §4.4.5
  (renewing at half the lease, rebinding at seven eighths):
  https://www.rfc-editor.org/rfc/rfc2131.html
- RFC 2131, DHCP: section 2 (the `file`, `sname` and `siaddr` fields used
  for network boot).
- RFC 2132, DHCP options: §2 (one octet of length), §3.5 (router, option 3),
  §3.8 (name servers, 6), §3.14 (host name, option 12), §3.17 (domain name,
  15), §8.3 (NTP servers, 42), §9.2 (lease time, option 51), §9.4 (TFTP
  server name, 66), §9.5 (boot file name, 67):
  https://www.rfc-editor.org/rfc/rfc2132.html
- RFC 3442, classless static routes: "Classless Route Option Format"
  (option 121), and CVE-2024-3661 (TunnelVision), for why options by number
  are not offered:
  https://www.rfc-editor.org/rfc/rfc3442.html
- RFC 1542, section 4 (relay agents), for why a pool serves only its own
  network: https://www.rfc-editor.org/rfc/rfc1542.html
- RFC 9915, DHCPv6 (obsoletes RFC 8415): section 6.2 (DHCP for
  non-temporary address assignment: handing out IPv6 addresses), for the
  IPv6 part this page does not do yet:
  https://www.rfc-editor.org/rfc/rfc9915.html
- dnsmasq(8), version 2.90 (`dhcp-range`, `dhcp-host`, `dhcp-hostsdir`, the
  quoted lines on re-reading a folder; `dhcp-option`, `dhcp-boot`,
  `dhcp-ignore`, `--test`, `--no-ping`, `port=0`; NOTES, the interface's own
  tag):
  https://thekelleys.org.uk/dnsmasq/docs/dnsmasq-man.html
- nm-settings-nmcli(5), NetworkManager (`ipv4.method shared`, and from 1.52
  `ipv4.shared-dhcp-range` and `ipv4.shared-dhcp-lease-time`):
  https://networkmanager.dev/docs/api/latest/nm-settings-nmcli.html
- The research notes behind this chapter: `docs/research/networking-sources.md`,
  section 5 (DHCP server, leases, static leases).
