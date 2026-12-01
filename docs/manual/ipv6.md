# Next-generation addresses

The house numbers devices use today (like 10.77.0.20) are running out: there
are only about four billion of them for the whole world. IPv6 is the newer
kind. Its numbers are much longer, like `fd4a:7f13:c290::1`, and there are so
many that every home can have whole streets of its own.

With IPv6, the router does not hand each device a number. Instead it calls
out on the home network, every few minutes: "this street is called
fd4a:7f13:c290, make your own house number on it". Each device then makes
its own number. That call is a router announcement.

Usually the internet company gives the router a public IPv6 street to share:
the router asks for it, and announces it at home. The board's uplink, a
hotel Wi-Fi, gives none. The router can still give the
home a private IPv6 street of its own, so devices and names at home work over
IPv6 too. It then adds to every announcement: "I am not a road to the
internet", so no device tries IPv6 to the internet and waits for nothing.

## How it really works

- **Unique local addresses** (ULA, RFC 4193). A private IPv6 prefix:
  `fd`, then a 40-bit global id chosen at random, making a /48 for the whole
  site. Random, so two homes that ever join (by a tunnel) almost surely do not
  collide. This page makes it once from the kernel's random source
  (`od -A n -t x1 -N 32 /dev/urandom`) and keeps it in `ipv6.json`, so it
  stays the same across restarts (RFC 7084 ULA-1, ULA-2).
- **One /64 per network** (RFC 7084 L-2). Devices make their own addresses
  (SLAAC, RFC 4862) only on a /64. The home network gets subnet 0 of the
  site: `fd4a:7f13:c290::/64`, router `fd4a:7f13:c290::1`.
- **Router advertisements** (RFC 4861). The router announces the prefix with
  its lifetimes and a router lifetime. A router lifetime of 0 means "do not
  use me as the road to the internet": RFC 7084 G-4 and L-4 ask exactly that
  while there is no IPv6 upstream. This way always announces 0, because it
  only ever announces the local prefix.
- **Lifetimes** (RFC 9096 §3.4, requirement L-16, with the numbers in §4,
  ND_PREFERRED_LIMIT and ND_VALID_LIMIT). A home router should announce a
  preferred lifetime of at most 2700 s and a valid one of at most 5400 s,
  so a changed
  prefix fades out quickly. dnsmasq takes one number for the prefix, so this
  page caps it at 2700 s.
- **Prefix delegation** (DHCPv6 IA_PD; DHCPv6 is RFC 9915). With IPv6 from
  the provider, the router asks for a block (a /56, say) and announces one /64
  of it per network (RFC 7084 WPD-1). NetworkManager 1.46 does this when the
  home profile "shares" IPv6 (`ipv6.method shared`): it asks the device that
  holds the best IPv6 default route, puts a /64 of the answer and its `::1`
  on the bridge, and sends the announcements itself (router lifetime 900 s,
  the A and L flags, no DHCPv6 server). Static addresses stay allowed, so
  the local prefix stays on the bridge too, and is announced with it. The
  prefix size it asks for (a hint) is `ipv6.dhcp-pd-hint` on the uplink's
  profile; unset, the provider chooses. The board's uplink has no IPv6 to
  ask (link-local addresses only, no IPv6 default route), so this is to be
  confirmed on a line with IPv6: that a prefix arrives, that nothing is
  announced with a non-zero router lifetime before it does (L-4).
  **Name server.** NetworkManager announces the home profile's merged name
  servers (RDNSS, RFC 8106), and for shared IPv6 it copies the uplink's
  into them (NetworkManager 1.46.0, `src/core/devices/nm-device.c`,
  `nm_device_copy_ip6_dns_config`: "The ipv6.method=shared devices just
  reuse its DNS configuration"; `src/core/ndisc/nm-ndisc.c`,
  `nm_ndisc_set_config`). Left alone, home devices would ask the uplink's
  name servers over IPv6, past the router's name server and its blocklist.
  So with a delegated prefix the plan also sets `ipv6.dns` to the router's
  local address (`fd..::1`, where dnsmasq listens) and
  `ipv6.ignore-auto-dns yes` (the copied ones are dropped: the copy is an
  automatic source, merged with "no DNS" when that is on); undo puts back
  both as they were read. Without a delegated prefix dnsmasq announces and
  the profile names none. Expert note: NetworkManager also hands
  `ipv6.dns` to systemd-resolved for `br-wick`, but only a link with the
  default route gets every question (`nm-dns-manager.c`, the wildcard
  domain), so the router itself keeps asking upstream.
- **DHCPv6 server** (RFC 7084 L-8). Devices always make their own addresses
  from the announcement. Some also ask over DHCPv6: for the name server only
  (stateless, the O flag in the announcement: dnsmasq's `ra-stateless`), or
  for an address too (stateful, the M flag: dnsmasq's `slaac` mode with a
  range, `::1000` to `::1fff` of the home /64, which keeps the A flag so
  devices without DHCPv6, Android among them, still make their own).
- **Guarding.** Inbound IPv6 must be refused exactly like IPv4 before any
  device gets a public IPv6 address (RFC 6092, RFC 7084 S-1; the
  gatekeeper's job). This page reads the running rules (`nft -j list
  ruleset`) and checks that wick's gatekeeper table is loaded with its drop
  policy for input and forward; it never reads the gatekeeper's settings
  (architecture A23). While it is not, turning IPv6 on is refused when the
  home network has public IPv6 addresses (put there by hand, or by
  NetworkManager's `ipv6.method shared`), and the checklist's S-1 line says
  "not met". A public prefix from the uplink (prefix delegation) is refused
  by the same rule until the gatekeeper runs.
  Local addresses cannot be reached from the internet at all. With the
  gatekeeper on, its table also keeps IPv6 in line on the way out: unique
  local addresses (`fc00::/7`) never cross the uplink, in or out; home
  devices may send to the internet only from the home networks' own
  addresses; with no IPv6 prefix from the uplink, no IPv6 from home leaves
  at all; and a packet from home whose source that connection does not
  route back to is dropped (RFC 6092 §3.1, REC-5 and REC-7; the
  Gatekeeper chapter, "Shields").

## The ways

One way does this job today.

### NetworkManager address, dnsmasq announcements

Trade-off: uses the dnsmasq NetworkManager already runs for the home
network, with nothing to install, and announces exactly what this page
shows (a public prefix from the uplink through NetworkManager's own
announcements); it needs the home network in shared mode, and every change
restarts the home network.

The home profile (`wick-lan`) gets the prefix's first address with
`ipv6.method manual`, and NetworkManager's dnsmasq announces it from one file
of its own, `/etc/NetworkManager/dnsmasq-shared.d/wick-ipv6.conf`:

```
enable-ra
dhcp-range=::,constructor:br-wick,ra-only,64,2700
ra-param=br-wick,600,0
listen-address=fd4a:7f13:c290::1
dhcp-option=tag:br-wick,option6:dns-server,[fd4a:7f13:c290::1]
```

`constructor:br-wick` takes the prefix from the bridge's own address,
`ra-only` means devices make their own addresses, 2700 is the lifetime in
seconds, and `ra-param` sets one announcement every 600 s with a router
lifetime of 0. With "Also answer DHCPv6" the range line becomes
`dhcp-range=::,constructor:br-wick,ra-stateless,64,2700` (name server only)
or `dhcp-range=::1000,::1fff,constructor:br-wick,slaac,64,2700`
(addresses too).

With "Public prefix from the uplink" the home profile gets
`ipv6.method shared` instead of `manual` (the local prefix's address stays
in `ipv6.addresses`), and the file keeps only the name lookup line
(`listen-address`): NetworkManager announces, and two announcers on one
network would contradict each other.

The last two lines make name lookup work over IPv6 too, in step with IPv4:
NetworkManager starts dnsmasq listening on the bridge's IPv4 address only,
so `listen-address` adds the router's IPv6 address, and the announcements
name it as the devices' name server (RDNSS, RFC 8106). The Name lookup page
shows both addresses.

**Only beside no other shared network.** NetworkManager gives every shared
network's dnsmasq the same folder (`--conf-dir`), so the guest network's
dnsmasq and each VLAN network's read this file too. The announcing lines name
the home bridge (`constructor:br-wick`, `ra-param=br-wick`, `tag:br-wick`)
and do nothing elsewhere, but `listen-address` cannot name a network: every
other dnsmasq would try to listen on the router's IPv6 address too, find it
taken, and stop (and if one starts first, the home network's stops). So the
page reads the profile list (`nmcli connection show`) and refuses to turn
IPv6 on while another `wick-net-*` network exists, and warns if it finds
both running. Turning IPv6 off is always allowed. IPv6 on every network
needs a dnsmasq of each network's own (not built yet).

- Needs: `nmcli` (`apt install network-manager`) and `dnsmasq`
  (`apt install dnsmasq-base`).
- Reads: the home profile's fields
  (`nmcli -t -f ...,ipv6.method,ipv6.addresses connection show wick-lan`),
  `ip -j addr`, `ip -j -4 route show table all` (to find the uplink),
  `ip -j -6 route show table all` (an IPv6 road to the internet, if any),
  `iw dev`, the announcement file, the profile list
  (`nmcli -t -f NAME,UUID,TYPE,DEVICE,ACTIVE,FILENAME connection show`, for
  other shared networks), and random bytes only while no local prefix is
  chosen.
- Its own setting: the home profile's name (`wick-lan`), in `ipv6.json` under
  `way_settings`.
- It cannot: announce "this prefix is gone" when the local prefix changes
  (RFC 7084 L-13): devices drop old addresses when they expire; or answer
  DHCPv6 next to a delegated prefix (NetworkManager runs no DHCPv6 server
  for shared IPv6); or run beside another shared network (above). Whether
  dnsmasq also names itself as a name server in the announcements is
  unverified on the board; names keep working over IPv4.

### Not built, with the reasons

- **IPv6 through a tunnel over IPv4** (6in4 to a tunnel broker, RFC 4213;
  6rd from the provider, RFC 5969). 6in4 needs a public IPv4 address that IP
  protocol 41 reaches; the board sits behind the hotel's address sharing,
  so it could never be tried here. NetworkManager has the tunnel
  (`ip-tunnel` mode `sit`) but nothing that keeps a broker's endpoint up to
  date, and no 6rd at all. Designed: an `ip-tunnel` `sit` way of this job,
  once a router with a public IPv4 address can test it.
- **Prefix translation** (NPTv6, RFC 6296, which is Experimental) and NAT66.
  With a delegated prefix every device has its own address, as RFC 7084
  asks. The one case it would help, an uplink that gives the router an
  address but no prefix, means sharing the home's local (`fd..`) addresses
  out; the gatekeeper keeps local addresses off the uplink on purpose (RFC
  6092 REC-7), so that needs a decision first.

## What this page shows

- **IPv6 at home now**: on or off, the local prefix (or the one offered),
  the home network's /64, the router's IPv6 addresses on the bridge, the
  bridge, NetworkManager's IPv6 method, whether a public prefix is asked
  for, and the DHCPv6 server's mode.
- **IPv6 from the uplink**: whether the uplink has IPv6 of its own. On the
  board: "the uplink offers no IPv6 prefix".
- **What RFC 7084 asks of a home router**: each requirement this job touches,
  marked met, not met or not yet, with why.
- The settings form, what this way may read and change, what was read, and
  this guide.

## What this job measures

Each number below is read by the same look as the page and drawn in its **Numbers now**
card, on the concepts page and in MCP's `look`. One that could not be read says "not known"
and why, never a zero. The table is made from the code by the concept test
(`every_chapter_names_each_number_its_job_reports`); its unit is the one read on the
recorded board.

<!-- numbers: made by numbers_part() in packages/router/tests/every_concept_is_explained.rs; a test checks this part -->
| Key | Plain name | Expert term | Unit |
|---|---|---|---|
| `ipv6_home_addresses` | IPv6 addresses at home | IPv6 addresses on the home bridge (link-local left out) | count |
| `ipv6_announcing` | Telling devices | router advertisements (RA) from the home bridge | a state, in words |
| `ipv6_public_addresses` | Public IPv6 on the uplink | global IPv6 addresses on the WAN | count |
| `ipv6_road` | IPv6 road out | IPv6 default route | a state, in words |
| `ipv6_inbound_guarded` | Unasked knocks turned away | gatekeeper drops unsolicited inbound IPv4 and IPv6 | a state, in words |
<!-- end of the numbers -->

Beside them, the page shows these facts: the local prefix, the home network's /64, and the router's IPv6 addresses on the bridge.

## Settings

### Use IPv6 at home

When on, home devices also get IPv6 addresses from the local prefix, and
reach each other and the router over IPv6. Without IPv6 from the uplink they
keep using the old addresses for the internet. Default: off. Expert note:
router advertisements with a ULA prefix.

### Local prefix

The home's private IPv6 street name, a /48 starting with `fd`, made once at
random when wickd first looked. Keep it: devices, names and rules remember
it. Type another only to keep the one an old router used, like
`fd4a:7f13:c290::/48`. It may not overlap Tailscale's range
(`fd7a:115c:a1e0::/48`) or any other network. Expert note: ULA /48, RFC 4193.

### Public prefix from the uplink

When on, the router asks the uplink for a public IPv6 prefix and hands a
/64 of it to the home network, so devices reach the internet over IPv6.
Refused while wick's gatekeeper is not running: public addresses can be
reached from the whole internet. With no IPv6 on the uplink nothing
arrives, and devices keep the local prefix. Default: off. Expert note:
DHCPv6 prefix delegation (IA_PD, RFC 7084 WPD-1) through NetworkManager's
`ipv6.method shared`.

### Also answer DHCPv6

What the router answers devices that ask over DHCPv6: "No: announcements
only" (devices make their own addresses and learn the name server from the
announcement), "Name server only (stateless)", or "Addresses too
(stateful)", from `::1000` to `::1fff` of the home /64, while devices
without DHCPv6 still make their own. Not with a public prefix from the
uplink (NetworkManager runs no DHCPv6 server then). Default: No:
announcements only (`off`). Expert note: RFC 7084
L-8, dnsmasq `ra-stateless` or `slaac` with a range.

### Time between announcements

How often the router announces the prefix. Unit: seconds. Default 600,
range 4 to 1800. Devices that join ask at once, so a long interval costs
nothing.
Expert note: parameter `announce_every_seconds`, RFC 4861 MaxRtrAdvInterval,
dnsmasq `ra-param`.

### Address lifetime in announcements

How long devices may keep an address made from the prefix without hearing
the router again. Unit: seconds. Default 2700, range 600 to 2700. Expert
note: parameter `address_lifetime_seconds`, prefix lifetimes capped as RFC
9096 asks.

## Exactly what Apply does on the board

Turning IPv6 on, one step, **high impact**:

1. write `/var/lib/wick-ipv6/announce.conf`, a copy nothing reads (low);
2. `dnsmasq --test --conf-file=/var/lib/wick-ipv6/announce.conf`: if the
   copy is wrong, the step stops here, before anything is live (low);
3. write `/etc/NetworkManager/dnsmasq-shared.d/wick-ipv6.conf`;
4. `nmcli connection modify wick-lan ipv6.method manual ipv6.addresses fd4a:7f13:c290::1/64`;
5. `nmcli connection up wick-lan`;
6. `systemctl restart hostapd@wlp3s0.service`.

With a public prefix from the uplink, step 4 is
`nmcli connection modify wick-lan ipv6.method shared ipv6.addresses fd4a:7f13:c290::1/64`,
and the file of steps 1 and 3 holds only the `listen-address` line.

Turning it off: remove the announcement file,
`nmcli connection modify wick-lan ipv6.method disabled ipv6.addresses ''`,
then steps 5 and 6.

Undo puts the files back as they were (or removes new ones), sets the two
IPv6 fields back exactly as they were read, and repeats steps 5 and 6.

What you notice: every device drops for a few seconds while the home network
restarts, Wi-Fi devices too. Changing only the settings form's parameters
while IPv6 is off runs nothing.

## Safety notes

- Announcements from dnsmasq never offer this router as an IPv6 road to the
  internet (a router lifetime of 0), so devices never wait on a road that is
  not there. With a public prefix from the uplink, NetworkManager announces
  instead, and does offer it (900 s): that is what a delegated prefix is
  for; whether it waits for the prefix is to be confirmed on a line with
  IPv6.
- The local prefix is random and kept: a guessable or changing one would
  collide with other sites and break every rule that names it.
- Turning IPv6 on with public addresses would expose devices unless inbound
  IPv6 is refused; that is why prefix delegation waits for the gatekeeper.
- The announcement file is checked with dnsmasq before it is written where
  NetworkManager's dnsmasq reads it.

## Sources

- RFC 4193, Unique Local IPv6 Unicast Addresses: §3.1 (the format: `fd`,
  a 40-bit global ID, a /48 per site), §3.2 (the global ID is
  pseudo-random), §3.2.3 (how unlikely two sites collide):
  https://www.rfc-editor.org/rfc/rfc4193.html
- RFC 4861, Neighbor Discovery: §4.2 (the M and O flags; a Router Lifetime
  of 0 means "not a default router"), §4.6.2 (the prefix's valid and
  preferred lifetimes, the L and A flags), §6.2.1 (MaxRtrAdvInterval, 4 to
  1800 s, default 600): https://www.rfc-editor.org/rfc/rfc4861.html
- RFC 4862, IPv6 Stateless Address Autoconfiguration: §5.5.3 (an address
  is made only when the prefix and the interface identifier add up to 128
  bits): https://www.rfc-editor.org/rfc/rfc4862.html
- RFC 7084, Basic Requirements for IPv6 Customer Edge Routers: §4.1
  (general, G-4), §4.3 (LAN side, L-2, L-4, L-13, ULA-1, ULA-2), §4.5
  (security considerations, S-1); §4.2 (WAN side, WPD-1):
  https://www.rfc-editor.org/rfc/rfc7084.html
- RFC 6092, simple security for IPv6 home routers: §3.1 (stateless
  filters): https://www.rfc-editor.org/rfc/rfc6092.html
- RFC 9096, CE router reaction to renumbering: §3.4 (LAN-side option
  lifetimes, L-16), §4 (ND_PREFERRED_LIMIT 2700 s, ND_VALID_LIMIT 5400 s):
  https://www.rfc-editor.org/rfc/rfc9096.html
- RFC 9915, DHCPv6: §6.3 (DHCP for prefix delegation), §21.21 (the IA_PD
  option): https://www.rfc-editor.org/rfc/rfc9915.html
- RFC 7084 §4.2 (WPD-1) and §4.3 (L-8, the LAN's DHCPv6 server).
- dnsmasq manual (`enable-ra`, `dhcp-range` with `constructor:`, `ra-only`,
  `ra-stateless` and `slaac`, `ra-param`; "By default, the managed address
  bits are set, and the use SLAAC bit is reset"): https://thekelleys.org.uk/dnsmasq/docs/dnsmasq-man.html
- NetworkManager 1.46 nm-settings-nmcli(5), "ipv6 setting": `method shared`
  ("requests a prefix from an upstream DHCPv6 server, assigns an address to
  the interface, and announces the prefix") and `dhcp-pd-hint` (since 1.44):
  https://networkmanager.dev/docs/api/1.46.0/nm-settings-nmcli.html
- RFC 4213 (6in4), §3.5 (the IPv4 header's protocol 41); RFC 5969 (6rd),
  §1 (IPv6 over a provider's IPv4 network); RFC 6296 (NPTv6), its header
  ("Category: Experimental"): not built, for the reasons above.
- The research notes behind this chapter: `docs/research/networking-sources.md`, sections 1 and 5.
