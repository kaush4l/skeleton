# Uplink

The home network is a quiet street where all your devices live. The uplink
is the road from that street to the rest of the world: the internet.

The road can be a cable from the internet company's box, plugged into the
router. On many lines the router must also log in on that cable, with a
name and a password from the internet company (PPPoE). A phone can be the
road too: plugged into the router's USB port with its sharing turned on, it
looks just like a cable. Or the road can be someone else's Wi-Fi: in a
hotel, the router joins the hotel's Wi-Fi just like a phone would, and
shares it with every device at home.

Whichever road it is, the router needs three things on it. Its own address
on that road (like a house number). The next router along the road, which
passes its letters on to the internet. And somebody to ask when it needs to
turn a name like example.com into an address. Usually the road hands out all
three by itself; sometimes the internet company gives you numbers to type in.

Hotels often put a gate on the road: a sign-in page you have to accept before
anything gets through. This page can check whether the road is really open,
or whether a gate is in the way, by asking a web address whose answer is
known in advance: "nothing, on purpose".

## How it really works

- **Addressing.** Automatic means a DHCPv4 client (RFC 2131): the router
  broadcasts a DISCOVER, the network's DHCP server OFFERs an address, the
  router REQUESTs it and gets an ACK with a lease time, the next router
  (option 3) and the name servers (option 6). It renews at half the lease.
  Fixed means a static address with its prefix length, a default gateway that
  must be on that network (on-link), and one to three DNS servers (the C
  library reads at most three).
- **Double NAT.** When the uplink's own address is private (RFC 1918) or in
  the shared address space of carrier-grade NAT (`100.64.0.0/10`, RFC 6598),
  another router in front already shares one public address among many. Door
  forwarding from the internet cannot reach this router then; a tunnel can.
  The board's uplink address, 192.168.10.212/22, is such an address.
- **Captive portals.** RFC 8952 describes them. A network may name its
  sign-in page in DHCP option 114 (RFC 8910); the page then offers a small
  JSON API (RFC 8908). The older, universal test is an HTTP probe of a known
  address: Android's `http://connectivitycheck.gstatic.com/generate_204`
  answers `204 No Content` when the internet is open. A redirect or any other
  answer means a portal; no answer means no internet. The probe is plain HTTP,
  follows no redirect and is bound to the uplink's interface.
- **Routes from DHCP.** A DHCP server can also send routes of its own
  (classless static routes, option 121, RFC 3442). They can pull traffic out
  of a VPN tunnel (TunnelVision, CVE-2024-3661), so the page says when the
  uplink's network sent any.
- **PPPoE** (RFC 2516). On DSL and many fibre lines the router logs in on
  the cable: discovery (PADI, PADO, PADR, PADS), then a PPP session that
  checks the name and password (PAP or CHAP) and hands out the IPv4
  address (IPCP). Its header takes 8 bytes, so the largest packet is 1492
  (RFC 2516, section 7: the MRU "MUST NOT be negotiated to a larger size
  than 1492"); address sharing's "Fix the packet size" (the MSS clamp)
  keeps TCP under it.
- **Provider VLAN** (IEEE 802.1Q). Some providers only answer frames that
  carry their VLAN number (a 12-bit tag: 1 to 4094; 0 marks priority only
  and 4095 is reserved). The router then talks on a tagged interface,
  `end0.7`, instead of the port itself.
- **MAC clone.** A provider that remembers one device's hardware address
  serves only that device. The router can show the provider another
  device's address (NetworkManager's `cloned-mac-address`).
- **MTU.** The largest packet a link carries: 1500 on Ethernet, 1492 with
  PPPoE. IPv6 needs at least 1280 (RFC 8200, section 5).
- **USB tethering.** A phone sharing its internet over USB shows up as an
  Ethernet port (Android: the `rndis_host` driver; iPhone: `ipheth`), and
  NetworkManager gives it a cable profile with DHCP. The page names such a
  port by its driver.
- **IPv6 on the uplink.** NetworkManager's `ipv6.method auto`: it listens
  to the provider's router advertisements, makes addresses itself (SLAAC),
  and asks a DHCPv6 server when the advertisement says so (the M or O
  flag); RFC 7084 W-1 and WAA-3. When the Next-generation addresses page
  shares IPv6 with the home, NetworkManager also asks the uplink for a
  prefix to hand out (DHCPv6 prefix delegation, WPD-1). Every way here
  keeps `auto`; the page shows the IPv6 address and next router the uplink
  got.
- **Make before break.** Changing the uplink takes it down and up again.
  When a second uplink has a road to the internet (its own default route),
  the kernel uses that one meanwhile, so the internet keeps working: make
  before break. With one uplink only, the internet drops until it is back.

## The ways

Three ways do this job. The board runs the third.

One way does the job at a time: the one wickd found running when it
first started (or, when none was running, the first that can run here).
The three ways hand the job to each other: under **Way** (Advanced details)
choose the new one, fill in its fields in the same change (they are under
Advanced details too, each saying "Only for ..."), and press Plan. One
plan takes the old uplink down, then brings the new one up; it is high
impact, and without Keep everything goes back, the old uplink included
(architecture A67).

- **Moving to a login on the cable (PPPoE)**, the usual move to DSL or
  fibre: choose "Login on the cable" under Way, then **Cable port of the
  line** (the port the provider's box is plugged into), **Login name** and
  **Login password**. From a cable on the same port, the cable's profile
  first keeps only the link (no address), so the login runs on top of it.
- **Moving to a cable**: plug the provider's cable in first. Without a
  cable in a port, NetworkManager makes no profile to drive, and the plan
  is refused with that sentence.
- **Moving to someone else's Wi-Fi**: give the network's name and password.
- **The old way's profile stays.** A login or a Wi-Fi network you leave
  keeps its profile and password, but no longer comes up by itself
  (`connection.autoconnect no`) and is taken down now; coming back
  rewrites it. A cable you leave keeps only the link.
- A choice that would change nothing on the machine is refused, never
  saved as a plan with nothing to run.

### Cable (NetworkManager Ethernet profile)

Trade-off: the steadiest road, a cable from the provider's box (or a phone
shared over USB) into an Ethernet port, nothing to join and no password,
with the port's hardware address, packet size and VLAN tag; it needs a
cable, and each change brings the port up again (a few seconds without
internet).

The way drives the NetworkManager Ethernet profile that holds the road to
the internet (or the one named in `uplink.json` under `way_settings`). The
board has two Ethernet ports, `end0` and a USB one, and no cable in either, so
this way is not in use there, and its page says so with the port names.

- Needs: `nmcli` (`apt install network-manager`).
- Reads: the profile list and the device list, the profile's address fields
  (`nmcli -t -f connection.id,...,ipv4.dns connection show <profile>`), the
  device's addresses and DHCP answer
  (`nmcli -t -f GENERAL.STATE,...,DHCP4 device show <port>`), `ip -j addr`,
  `ip -j -4 route show table all`, and the internet check when it is on.
- Its own settings: the profile and its port, adopted the first time; the
  borrowed hardware address (on the form); the largest packet and the
  provider's VLAN (under "Advanced details").
- Also reads: the port fields
  (`nmcli -t -f 802-3-ethernet.mtu,802-3-ethernet.cloned-mac-address connection show <profile>`),
  each Ethernet port's driver (`nmcli -t -f GENERAL.DRIVER device show <port>`),
  `ip -j -6 route show table all`, and the tagged profile's own file.
- A provider VLAN is a second profile, `wick-uplink-vlan`, of type `vlan`
  on `<port>.<id>` (or `vlan<id>` when that name is longer than Linux's 15
  bytes), written whole as
  `/etc/NetworkManager/system-connections/wick-uplink-vlan.nmconnection`.
  It then holds the address settings, the packet size and the borrowed
  address; the port's own profile keeps only the link
  (`ipv4.method disabled` and `ipv6.method disabled`, so NetworkManager
  brings it up at once instead of waiting for an address that never comes).
  A port profile with IPv6 addresses typed in is refused: clear them first.

### Login on the cable (PPPoE, NetworkManager)

Trade-off: the usual way onto DSL and many fibre lines: the router logs in
with the provider's name and password (and its VLAN, if it has one);
packets are 8 bytes smaller, each change rewrites the whole profile file
and logs in again, and it needs pppd installed.

The way drives a NetworkManager profile of type `pppoe`: `pppoe.parent`
names the Ethernet port (or its tagged interface), `pppoe.username` and
`pppoe.password` the login, `ppp.mtu` and `ppp.mru` the packet size, and
`connection.interface-name` the PPP interface it makes (`ppp0`).
NetworkManager runs `pppd` for it.

- Needs: `nmcli` (`apt install network-manager`) and `pppd`
  (`apt install ppp`; NetworkManager only recommends it).
- Reads: the same as the cable way, but `pppoe.parent,pppoe.username,ppp.mtu`
  instead of the port fields; never the password.
- Its own settings: the profile, the port the line is on (adopted from a
  running login, else the first Ethernet port that is not a phone; on the
  form as **Cable port of the line**), the login name and password (on the
  form), the largest packet and the provider's VLAN (under "Advanced
  details").
- Like the Wi-Fi client way, it writes the whole profile file, owner-only,
  because the password may never travel on a command line; after adopting
  a profile someone else made, the first change asks for the password once.
- With no login running, choosing it under Way makes a new profile,
  `wick-uplink-pppoe`, on the port you name (above). The board has no DSL
  or fibre line.
- Cannot: a fixed address (the provider hands it out when the line logs
  in), a PPPoE service name, or a packet larger than 1492 (RFC 4638).

### Someone else's Wi-Fi (NetworkManager Wi-Fi client)

Trade-off: no cable needed, join a hotel's or a phone's Wi-Fi on a second
radio; it is slower and less steady than a cable, often behind a sign-in page
and someone else's address sharing, and each change rewrites the whole
profile file and joins again.

The router needs a second radio for this: the first runs the home Wi-Fi. On
the board that is the USB adapter `wlx020000000a90`, joined to the hotel's
network `Hotel-Guest` with the profile `guest-a9000`. The page refuses to use
the home Wi-Fi's own radio.

The network's name, its security and its password are this way's own
settings. A Wi-Fi password may never travel on a command line, so this way
never uses `nmcli connection modify` for it: it writes the whole profile file
instead, readable by its owner only, and asks NetworkManager to read it again.

When wickd first started, it adopted `guest-a9000` as it found it. It does not
know that profile's password: NetworkManager keeps it to itself, and this way
never reads a secret it did not write. So the first change asks you to type
the Wi-Fi password once; after that it is kept in `uplink.json` (owner-only)
and in the profile file.

- Needs: `nmcli` (`apt install network-manager`) and `iw`
  (`apt install iw`, to tell the client radio from the access point).
- Reads: the same as the cable way, plus `iw dev` (which radio is which)
  and `iw dev <radio> link` (the network joined and its signal).
- It writes only the file the profile already lives in
  (`/etc/NetworkManager/system-connections/<profile>.nmconnection`); a profile
  kept anywhere else is refused with a sentence.
- Settings of the profile this page does not know (a cloned hardware
  address, say) are not carried into the new file. The plan shows the whole
  new file, and undo puts the old one back.

### Phones over USB, and modems

A phone sharing its internet over USB needs no way of its own: it is an
Ethernet port with NetworkManager's cable profile. The page names it by its
driver (`rndis_host`: Android; `ipheth`: iPhone; `cdc_ncm`: a newer phone,
or a USB Ethernet adapter). With the cable way it is driven like any cable;
with another way it shows up as one more road to the internet, which the
Load balancing page can use.

A mobile-broadband modem (LTE, 5G) is not a way here. It needs ModemManager
(`apt install modemmanager`), which is not on the board, and no modem was
ever recorded on it. And a SIM card locks itself after three wrong PINs;
only the PUK from the provider opens it again. A plan that tries a wrong
PIN, is undone and tried again could lock the SIM, and no undo here could
put that back. Until a modem can be tested on the board, it stays out.

## What this page shows

- **The road to the internet now**: connected or not, the interface and
  whether it is a cable, a PPPoE login or Wi-Fi, the profile, the address
  with its network size, the next router, the name servers, how the address
  was got (and for how long it is lent), for Wi-Fi the network joined and
  its signal in dBm, and the IPv6 address and next router the uplink got. "Read from" says where it came from; anything that could not be read
  is listed.
- **Is the internet reachable?**: works, a sign-in page (with where it
  points, as plain text), no answer, or not checked, and exactly which address
  the check asks. When the network names its sign-in page in DHCP (RFC 8910),
  that too.
- **The port**: for the cable way the port, the provider VLAN, the largest
  packet and the hardware address shown; for PPPoE what it logs in on, the
  VLAN, the packet size and the login name; any phone sharing its internet
  over USB, by its driver.
- **Worth knowing**: double NAT, the uplink's address overlapping another
  network on the router, routes the network sent in DHCP, and a second
  uplink that is up.
- The settings form, what this way may read and change, what was read just
  now, and this guide.

## What this job measures

Each number below is read by the same look as the page and drawn in its **Numbers now**
card, on the concepts page and in MCP's `look`. One that could not be read says "not known"
and why, never a zero. The table is made from the code by the concept test
(`every_chapter_names_each_number_its_job_reports`); its unit is the one read on the
recorded board.

<!-- numbers: made by numbers_part() in packages/router/tests/every_concept_is_explained.rs; a test checks this part -->
| Key | Plain name | Expert term | Unit |
|---|---|---|---|
| `uplink_connected` | Connected | WAN link state | a state, in words |
| `internet` | The internet answers | connectivity check (HTTP 204) | not known on the recorded board: not checked: the check is off |
| `uplink_addresses` | Addresses on the uplink | IPv4 addresses | count |
| `uplink_ipv6_addresses` | IPv6 addresses on the uplink | global IPv6 addresses (2000::/3) | count |
| `other_uplinks` | Other roads out | other interfaces with a default route | count |
| `lease_seconds` | Address lent for | DHCP lease time | seconds |
| `uplink_signal` | Signal from the network | RSSI | dBm |
| `uplink_rate` | Link rate from the network | PHY receive bitrate (iw rx bitrate) | bits per second |
<!-- end of the numbers -->

Beside them, the page shows these facts: the Wi-Fi signal in dBm, how long the address is lent, and the largest packet in bytes.

## Settings

### How the uplink gets its address

Automatic (DHCP) suits almost every provider and every hotel. Fixed is for a
line where the provider gave you an address to type in. Default: Automatic
(DHCP). Expert note: IPv4 method, `auto` or `manual`.

### Fixed address

Only for a fixed address: the router's address on the uplink with the size
of its network, like `192.168.1.20/24`. It may not be the network's first or
last address, and it may not overlap any other network on the router (the
home network, Docker's bridges, Tailscale). Expert note: IPv4 address with
prefix length.

### Next router

Only for a fixed address: the provider's router, like `192.168.1.1`. It must
be inside the fixed address's network, and not the router itself. Expert
note: default gateway.

### Name servers

Only for a fixed address: one to three addresses to ask for names, separated
by spaces, like `9.9.9.9 1.1.1.1`. Expert note: DNS servers.

### Check the internet

Default: off. When on, each time this page is looked at, the
router asks the check address once through the uplink, and says whether the
internet works or a sign-in page is in the way. That address learns the
router's public address, which is why it is your choice. Expert note:
connectivity and captive-portal probe.

### Check address

The web address the check asks. It must answer `204`, with no content. The
default is the one Android phones use,
`http://connectivitycheck.gstatic.com/generate_204`. Only plain web addresses
are accepted: `http://` or `https://`, a host name or IPv4 address, a port if
needed and a plain path, nothing else. Expert note: probe URL.

### Longest the internet check waits

How long the check waits for an answer before it says there is none. Unit:
seconds. Default 5, range 1 to 15. Expert note: parameter `check_seconds`,
curl `--max-time`.

### Longest the uplink may take to come up

After a change, NetworkManager must have the uplink up (joined, with an
address) within this time, or the change counts as failed and is undone at
once. Unit: seconds. Default 15, range 5 to 90. Keep it below wickd's own
limit for one command, 20 s unless `wickd.json` says otherwise. Expert note:
parameter `join_seconds`, `nmcli --wait`.

### Borrowed hardware address

Cable way only. Empty: the port's own hardware address. Type another
device's address (the old router's, like `02:00:00:00:00:1a`) only when the
provider serves just the device it first saw. NetworkManager's words work
too: `permanent` (the port's factory address), `preserve` (whatever it has
now), `random` (a new one each time it connects), `stable` (one made up
for this profile). A group address or all zeros is refused. Expert note:
MAC clone, `802-3-ethernet.cloned-mac-address`.

### Largest packet (MTU)

The largest packet the uplink sends, in bytes, under "Advanced details".
Cable way: 0 leaves it to the port (1500 on almost every Ethernet port);
otherwise from 1280 (the least IPv6 allows, RFC 8200 section 5) to 9000.
Unit: bytes. Default 0, range 0 to 9000. PPPoE way: the session's MTU and
MRU; PPPoE takes 8 bytes of each 1500. Unit: bytes. Default 1492, range
1280 to 1492 (RFC 2516, section 7). Lower it only when the provider says
so. Expert note: `802-3-ethernet.mtu`; for PPPoE `ppp.mtu` and `ppp.mru`.

### Provider VLAN (802.1Q)

Cable and PPPoE ways, under "Advanced details". The number some providers
put on every frame (7, 10, 101...); 0 means none. Unit: VLAN id. Default
0, range 0 to 4094 (4095 is reserved). With a number, the uplink runs on a
tagged interface, `<port>.<id>`, from its own profile `wick-uplink-vlan`.
Expert note: an IEEE 802.1Q VLAN sub-interface, NetworkManager `vlan.parent`
and `vlan.id`.

### Way

Which way runs the uplink: a cable, a login on the cable (PPPoE), or
someone else's Wi-Fi. Choosing another makes one handover plan (see "The
ways"). Always high impact. In the DD-WRT layout this is the closest to
"WAN Connection Type". Default: the way found running when wickd first
started; on a machine where none runs yet, the first that can run here,
`cable` (Cable, a NetworkManager Ethernet profile). First start on the
recorded board: `wifi-client`, the way found running there (the uplink is
the hotel's Wi-Fi). Expert note: a handover
plan between two ways of one job (architecture A67).

### Cable port of the line

PPPoE way only: the router's Ethernet port the provider's DSL modem or
fibre box is plugged into, like `end0`. It must be one of the router's
Ethernet ports. Expert note: `pppoe.parent` (or, with a provider VLAN, the
tagged interface on it).

### Login name

PPPoE way only: the name the provider gave you for the line, exactly as
written (often `name@provider.example`), 1 to 128 characters without
spaces. Expert note: `pppoe.username` (PAP or CHAP).

### Login password

PPPoE way only: the line's password, 1 to 128 plain characters. Leave it
empty to keep the current one. It is never shown again, never put on a
command line, and kept only in files readable by their owner. Expert note:
`pppoe.password`.

### Wi-Fi network to join

Someone else's Wi-Fi only: the other network's name, exactly as a phone
shows it. This page accepts plain characters only (letters, digits, spaces
and punctuation, without `\` and `;`), at most 32. Expert note: SSID.

### Its security

Someone else's Wi-Fi only: WPA2 with a password (most networks), WPA3 with a
password, or open (no password; usually a sign-in page follows). Default:
WPA2 (password). Expert note: `key-mgmt` `wpa-psk`, `sae` or none.

### Its password

Someone else's Wi-Fi only: the other network's password, 8 to 63 plain
characters. Leave it empty to keep the current one. It is never shown again,
never put on a command line, and kept only in files readable by their owner.
Expert note: WPA passphrase.

## Exactly what Apply does on the board

Every uplink step is **high impact**: a wrong value cuts the internet, and
with it anyone reaching the router through it.

Someone else's Wi-Fi, one step:

1. write `/etc/NetworkManager/system-connections/guest-a9000.nmconnection`
   (mode 0600), the whole profile: its name, its id (uuid; a new profile gets
   one from NetworkManager, made from the file's path), radio,
   network name, security and `psk=(hidden)`, how to get an address, IPv6
   automatic;
2. `nmcli connection reload`;
3. `nmcli --wait 15 connection up guest-a9000`, which fails if the radio has
   not joined and got an address within 15 s.

Undo: the old file is put back, then `nmcli connection reload` and
`nmcli --wait 15 connection up guest-a9000`. For a profile that did not exist
before, undo removes the new file and reloads.

Cable, one step: `nmcli connection modify <profile> ipv4.method ...
ipv4.addresses ... ipv4.gateway ... ipv4.dns ...` (when the address
settings change), `nmcli connection modify <profile> 802-3-ethernet.mtu <n>
802-3-ethernet.cloned-mac-address <address>` (when the port's settings
change), then `nmcli --wait 15 connection up <profile>`. Undo sets the
fields back exactly as they were read and brings the profile up again.

Cable with a provider VLAN, one step:

1. write `/etc/NetworkManager/system-connections/wick-uplink-vlan.nmconnection`:
   `type=vlan`, `interface-name=end0.7`, `[vlan] parent=end0 id=7`, the
   packet size and borrowed address under `[ethernet]`, the address
   settings under `[ipv4]`, IPv6 automatic;
2. `nmcli connection reload`;
3. `nmcli connection modify <profile> ipv4.method disabled ipv4.addresses ''
   ipv4.gateway '' ipv4.dns ''`, `nmcli connection modify <profile>
   ipv6.method disabled` and `nmcli --wait 15 connection up <profile>` (the
   port keeps only the link);
4. `nmcli --wait 15 connection up wick-uplink-vlan`.

Undo removes the file, reloads, puts the port profile's fields back
(IPv6's method as it was read) and brings it up. Taking the tag off is the
same backwards (the port's IPv6 goes back to `auto`); changing the tag or
the address rewrites the file and brings `wick-uplink-vlan` up again.

PPPoE, one step: with a VLAN, write the tagged profile first (no address of
its own: `ipv4.method disabled`, `ipv6.method disabled`); write the whole
profile file (mode 0600: `type=pppoe`, `[pppoe] parent=end0 username=...
password=(hidden)`, `[ppp] mtu=1492 mru=1492`, IPv4 and IPv6 automatic);
`nmcli connection reload`; bring the tagged profile up; then
`nmcli --wait 15 connection up <profile>`, which fails if the line has not
logged in and got an address within 15 s. Undo puts the old files back,
reloads, and brings the old profiles up again.

What you notice: with a second uplink up, nothing much (make before break:
it carries the internet meanwhile). With one uplink only, the internet is gone
until the uplink is back; if you reach this page through the internet
(Tailscale), you are cut off until then. Press Keep only when it is back;
with no Keep in time, everything goes back.

Turning the internet check on or off, or changing its address, runs nothing
on the machine.

## Safety notes

- Passwords never travel on a command line, where every user of the router
  could read them; they go only into the owner-only profile file and
  `uplink.json`, and every display shows "(hidden)".
- The internet check is the only look of any page that leaves the router.
  It is off until you turn it on, goes only to the address you see on the
  page, and never follows a redirect.
- A sign-in page's address comes from someone else's network: it is shown as
  plain text, cut short, never as a link.
- Never run a DHCP server or a name server toward the uplink (the address
  pool and name lookup pages keep to the home network), and never put the
  uplink into the home bridge: a Wi-Fi client cannot be bridged anyway.
- Before you change the uplink while away from home, make sure you can still
  reach the router another way, or have someone at home press Keep.

## Sources

- RFC 2131, Dynamic Host Configuration Protocol, section 3.1 (DISCOVER,
  OFFER, REQUEST, ACK) and section 4.4.5 (T1, the renewal time, defaults to
  half the lease): https://www.rfc-editor.org/rfc/rfc2131.html
- RFC 3442, classless static route option, "Classless Route Option Format"
  (option code 121): https://www.rfc-editor.org/rfc/rfc3442.html
- RFC 8952, captive portal architecture, section 2 (the parts of a captive
  portal): https://www.rfc-editor.org/rfc/rfc8952.html
- RFC 8910, captive-portal identification in DHCP and RAs, section 2.1 (the
  IPv4 DHCP option, code 114): https://www.rfc-editor.org/rfc/rfc8910.html
- RFC 8908, captive portal API, section 5 (the API's JSON state
  structure): https://www.rfc-editor.org/rfc/rfc8908.html
- RFC 1918, section 3 (private addresses), and RFC 6598, section 4 (shared
  address space for carrier-grade NAT) and section 7 (`100.64.0.0/10`).
- RFC 2516, PPP over Ethernet, section 7 (MRU at most 1492):
  https://www.rfc-editor.org/rfc/rfc2516.html; RFC 4638, sections 3 and 4
  (larger PPPoE packets with the PPP-Max-Payload tag, not offered).
- RFC 8200, IPv6, section 5 (1280-byte least MTU):
  https://www.rfc-editor.org/rfc/rfc8200.html
- RFC 7084, IPv6 CE router requirements, section 4.2 (W-1, WAA-3, WPD-1):
  https://www.rfc-editor.org/rfc/rfc7084.html
- IEEE 802.1Q (VLAN tags; 12-bit VLAN id, 0 and 4095 not used for a VLAN).
- NetworkManager 1.46 nm-settings-nmcli(5): "pppoe setting" (parent,
  username, password), "ppp setting" (mtu, mru), "vlan setting" (parent, id
  0 to 4094), "802-3-ethernet setting" (mtu, cloned-mac-address and its
  words), "ipv6 setting" (method auto):
  https://networkmanager.dev/docs/api/1.46.0/nm-settings-nmcli.html
- The Linux kernel's USB network drivers, `drivers/net/usb/` (`rndis_host`,
  `ipheth`, `cdc_ncm`).
- CVE-2024-3661 (TunnelVision): https://nvd.nist.gov/vuln/detail/CVE-2024-3661
- NetworkManager 1.46 keyfile format: `man nm-settings-keyfile`,
  "Description" (profiles in `/etc/NetworkManager/system-connections/`,
  ignored when anyone but root may read them) and "File Format"; nmcli:
  `man nmcli`, `connection reload` and `--wait`.
- The research notes behind this chapter: `docs/research/networking-sources.md`, section 4.
