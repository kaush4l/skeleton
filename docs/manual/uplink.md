# Uplink

The home network is a quiet street where all your devices live. The uplink
is the road from that street to the rest of the world: the internet.

The road can be a cable from the internet company's box, plugged into the
router. Or it can be someone else's Wi-Fi: in a hotel, the router joins the
hotel's Wi-Fi just like a phone would, and shares it with every device at
home.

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
- **Make before break.** Changing the uplink takes it down and up again.
  When a second uplink has a road to the internet (its own default route),
  the kernel uses that one meanwhile, so the internet keeps working: make
  before break. With one uplink only, the internet drops until it is back.

## The ways

Two ways do this job. The board runs the second.

One way does the job at a time: the one wickd found running when it
first started (or, when none was running, the first that can run here).
The form offers no way choice. Switching needs a handover plan (stop one
program, start the other), which is not written yet, so it is not
offered; a settings file edited by hand to name the other way is
refused, and the page says why (architecture A31).

### Cable (NetworkManager Ethernet profile)

Trade-off: the steadiest road, nothing to join and no password; it needs a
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
- Its own settings: the profile and its port, adopted the first time.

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

## What this page shows

- **The road to the internet now**: connected or not, the interface and
  whether it is a cable or Wi-Fi, the profile, the address with its network
  size, the next router, the name servers, how the address was got (and for
  how long it is lent), and for Wi-Fi the network joined and its signal in
  dBm. "Read from" says where it came from; anything that could not be read
  is listed.
- **Is the internet reachable?**: works, a sign-in page (with where it
  points, as plain text), no answer, or not checked, and exactly which address
  the check asks. When the network names its sign-in page in DHCP (RFC 8910),
  that too.
- **Worth knowing**: double NAT, the uplink's address overlapping another
  network on the router, routes the network sent in DHCP, and a second
  uplink that is up.
- The settings form, what this way may read and change, what was read just
  now, and this guide.

## Settings

### How the uplink gets its address

Automatic (DHCP) suits almost every provider and every hotel. Fixed is for a
line where the provider gave you an address to type in. Expert note: IPv4
method, `auto` or `manual`.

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

Off unless you turn it on. When on, each time this page is looked at, the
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

How long the check waits for an answer, in seconds (1 to 15, 5 unless you
change it). Expert note: parameter `check_seconds`, curl `--max-time`.

### Longest the uplink may take to come up

After a change, NetworkManager must have the uplink up (joined, with an
address) within this many seconds (5 to 90, 15 unless you change it), or the
change counts as failed and is undone at once. Keep it below wickd's own
limit for one command, 20 s unless `wickd.json` says otherwise. Expert note:
parameter `join_seconds`, `nmcli --wait`.

### Wi-Fi network to join

Someone else's Wi-Fi only: the other network's name, exactly as a phone
shows it. This page accepts plain characters only (letters, digits, spaces
and punctuation, without `\` and `;`), at most 32. Expert note: SSID.

### Its security

Someone else's Wi-Fi only: WPA2 with a password (most networks), WPA3 with a
password, or open (no password; usually a sign-in page follows). Expert
note: `key-mgmt` `wpa-psk`, `sae` or none.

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
ipv4.addresses ... ipv4.gateway ... ipv4.dns ...`, then
`nmcli --wait 15 connection up <profile>`. Undo sets the four fields back
exactly as they were read and brings the profile up again.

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

- RFC 2131, Dynamic Host Configuration Protocol: https://www.rfc-editor.org/rfc/rfc2131.html
- RFC 3442, classless static route option: https://www.rfc-editor.org/rfc/rfc3442.html
- RFC 8952, captive portal architecture: https://www.rfc-editor.org/rfc/rfc8952.html
- RFC 8910, captive-portal identification in DHCP and RAs: https://www.rfc-editor.org/rfc/rfc8910.html
- RFC 8908, captive portal API: https://www.rfc-editor.org/rfc/rfc8908.html
- RFC 1918 (private addresses) and RFC 6598 (shared address space).
- CVE-2024-3661 (TunnelVision): https://nvd.nist.gov/vuln/detail/CVE-2024-3661
- NetworkManager keyfile format: `man nm-settings-keyfile`; nmcli: `man nmcli`.
- The research notes behind this chapter: `docs/research/networking-sources.md`, section 4.
