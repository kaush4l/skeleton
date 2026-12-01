# Next-generation addresses

The house numbers devices use today (like 10.77.0.20) are running out: there
are only about four billion of them for the whole world. IPv6 is the newer
kind. Its numbers are much longer, like `fd4a:7f13:c290::1`, and there are so
many that every home can have whole streets of its own.

With IPv6, the router does not hand each device a number. Instead it calls
out on the home network, every few minutes: "this street is called
fd4a:7f13:c290, make your own house number on it". Each device then makes
its own number. That call is a router announcement.

Usually the internet company gives the router a public IPv6 street to share.
The board's uplink, a hotel Wi-Fi, gives none. The router can still give the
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
  of it per network (RFC 7084 WPD-1). Not written yet; the board's uplink has
  no IPv6 to ask anyway (link-local addresses only, no IPv6 default route).
- **Guarding.** Inbound IPv6 must be refused exactly like IPv4 before any
  device gets a public IPv6 address (RFC 6092, RFC 7084 S-1; the
  gatekeeper's job). This page reads the running rules (`nft -j list
  ruleset`) and checks that wick's gatekeeper table is loaded with its drop
  policy for input and forward; it never reads the gatekeeper's settings
  (architecture A23). While it is not, turning IPv6 on is refused when the
  home network has public IPv6 addresses (put there by hand, or by
  NetworkManager's `ipv6.method shared`), and the checklist's S-1 line says
  "not met". Prefix delegation, when it is written, keeps the same rule.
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
shows; it needs the home network in shared mode, every change restarts the
home network, and it cannot yet ask the uplink for a public prefix.

The home profile (`wick-lan`) gets the prefix's first address with
`ipv6.method manual`, and NetworkManager's dnsmasq announces it from one file
of its own, `/etc/NetworkManager/dnsmasq-shared.d/wick-ipv6.conf`:

```
enable-ra
dhcp-range=::,constructor:br-wick,ra-only,64,2700
ra-param=br-wick,600,0
listen-address=fd4a:7f13:c290::1
dhcp-option=option6:dns-server,[fd4a:7f13:c290::1]
```

`constructor:br-wick` takes the prefix from the bridge's own address,
`ra-only` means devices make their own addresses, 2700 is the lifetime in
seconds, and `ra-param` sets one announcement every 600 s with a router
lifetime of 0.

The last two lines make name lookup work over IPv6 too, in step with IPv4:
NetworkManager starts dnsmasq listening on the bridge's IPv4 address only,
so `listen-address` adds the router's IPv6 address, and the announcements
name it as the devices' name server (RDNSS, RFC 8106). The Name lookup page
shows both addresses.

- Needs: `nmcli` (`apt install network-manager`) and `dnsmasq`
  (`apt install dnsmasq-base`).
- Reads: the home profile's fields
  (`nmcli -t -f ...,ipv6.method,ipv6.addresses connection show wick-lan`),
  `ip -j addr`, `ip -j -4 route show table all` (to find the uplink),
  `ip -j -6 route show table all` (an IPv6 road to the internet, if any),
  `iw dev`, the announcement file, and random bytes only while no local prefix
  is chosen.
- Its own setting: the home profile's name (`wick-lan`), in `ipv6.json` under
  `way_settings`.
- It cannot: ask the uplink for a prefix, or announce "this prefix is gone"
  when the local prefix changes (RFC 7084 L-13): devices drop old addresses
  when they expire. Whether dnsmasq also names itself as a name server in the
  announcements is unverified on the board; names keep working over IPv4.

## What this page shows

- **IPv6 at home now**: on or off, the local prefix (or the one offered),
  the home network's /64, the router's IPv6 addresses on the bridge, the
  bridge and NetworkManager's IPv6 method.
- **IPv6 from the uplink**: whether the uplink has IPv6 of its own. On the
  board: "the uplink offers no IPv6 prefix".
- **What RFC 7084 asks of a home router**: each requirement this job touches,
  marked met, not met or not yet, with why.
- The settings form, what this way may read and change, what was read, and
  this guide.

## Settings

### Use IPv6 at home

When on, home devices also get IPv6 addresses from the local prefix, and
reach each other and the router over IPv6. Without IPv6 from the uplink they
keep using the old addresses for the internet. Expert note: router
advertisements with a ULA prefix.

### Local prefix

The home's private IPv6 street name, a /48 starting with `fd`, made once at
random when wickd first looked. Keep it: devices, names and rules remember
it. Type another only to keep the one an old router used, like
`fd4a:7f13:c290::/48`. It may not overlap Tailscale's range
(`fd7a:115c:a1e0::/48`) or any other network. Expert note: ULA /48, RFC 4193.

### Time between announcements

How often the router announces the prefix, 4 to 1800 seconds (600 unless you
change it). Devices that join ask at once, so a long interval costs nothing.
Expert note: parameter `announce_every_seconds`, RFC 4861 MaxRtrAdvInterval,
dnsmasq `ra-param`.

### Address lifetime in announcements

How long devices may keep an address made from the prefix without hearing
the router again, 600 to 2700 seconds (2700 unless you change it). Expert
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

Turning it off: remove the announcement file,
`nmcli connection modify wick-lan ipv6.method disabled ipv6.addresses ''`,
then steps 5 and 6.

Undo puts the files back as they were (or removes new ones), sets the two
IPv6 fields back exactly as they were read, and repeats steps 5 and 6.

What you notice: every device drops for a few seconds while the home network
restarts, Wi-Fi devices too. Changing only the settings form's parameters
while IPv6 is off runs nothing.

## Safety notes

- Announcements never offer this router as an IPv6 road to the internet (a
  router lifetime of 0), so devices never wait on a road that is not there.
- The local prefix is random and kept: a guessable or changing one would
  collide with other sites and break every rule that names it.
- Turning IPv6 on with public addresses would expose devices unless inbound
  IPv6 is refused; that is why prefix delegation waits for the gatekeeper.
- The announcement file is checked with dnsmasq before it is written where
  NetworkManager's dnsmasq reads it.

## Sources

- RFC 4193, Unique Local IPv6 Unicast Addresses: https://www.rfc-editor.org/rfc/rfc4193.html
- RFC 4861, Neighbor Discovery: https://www.rfc-editor.org/rfc/rfc4861.html
- RFC 4862, IPv6 Stateless Address Autoconfiguration: https://www.rfc-editor.org/rfc/rfc4862.html
- RFC 7084, Basic Requirements for IPv6 Customer Edge Routers: §4.1
  (general, G-4), §4.3 (LAN side, L-2, L-4, L-13, ULA-1, ULA-2), §4.5
  (security considerations, S-1); §4.2 (WAN side, WPD-1):
  https://www.rfc-editor.org/rfc/rfc7084.html
- RFC 6092, simple security for IPv6 home routers: §3.1 (stateless
  filters): https://www.rfc-editor.org/rfc/rfc6092.html
- RFC 9096, CE router reaction to renumbering: §3.4 (LAN-side option
  lifetimes, L-16), §4 (ND_PREFERRED_LIMIT 2700 s, ND_VALID_LIMIT 5400 s):
  https://www.rfc-editor.org/rfc/rfc9096.html
- RFC 9915, DHCPv6: https://www.rfc-editor.org/rfc/rfc9915.html
- dnsmasq manual (`enable-ra`, `dhcp-range` with `constructor:` and `ra-only`, `ra-param`): https://thekelleys.org.uk/dnsmasq/docs/dnsmasq-man.html
- The research notes behind this chapter: `docs/research/networking-sources.md`, sections 1 and 5.
