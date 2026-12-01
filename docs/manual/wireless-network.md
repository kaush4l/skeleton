# Wireless network

Think of the router as a lighthouse with a voice. Many times every second it
calls out a name, "Wick, Wick, Wick", on an invisible radio wave. Phones and
laptops nearby hear the name and show it in their Wi-Fi list. If you pick it
and say the right password, the router lets you in, and from then on your
phone is part of the home network, just as if it were plugged in with a
cable.

The air is shared by everyone nearby, so the radio talks on one **channel**,
like one lane of a wide road. A wider lane carries more at once but takes up
more of the road. Some lanes are also used by weather and airport radar;
on those, the router must stop and listen for a minute before it may speak,
and move away if it hears radar.

The same radio can call out a second name, for visitors: a guest network
with its own password, in a room of its own. It can also listen for a
moment to the other routers nearby, to find a quieter lane.

This page shows what the radio is doing now and who has joined, and lets you
change the name, the password, the channel and how wide a lane it uses, add
a guest name, and choose how loud the radio may call.

## How it really works

The radio runs as an IEEE 802.11 access point ("AP mode"). Devices that join
are called stations.

- **Security.** WPA2 uses a pre-shared key with CCMP encryption. WPA3 uses
  SAE (Simultaneous Authentication of Equals), defined in IEEE 802.11-2020
  §12.4. SAE is built on the "dragonfly" key exchange, which RFC 7664
  describes; it resists password guessing from a captured handshake. Both at once is called transition mode: new
  devices use WPA3, old ones WPA2, and a nearby attacker can pretend to be
  a WPA2-only copy of the network and make a device fall back (the
  "Dragonblood" downgrade, 2019). WPA3 requires protected management frames
  (802.11w). With WPA3 only, the hostapd way also sends "transition
  disable", so a device that joined once never falls back to WPA2 for this
  network again.
- **Bands and channels.** 2.4 GHz channels 1 to 11 are allowed in the US;
  5 GHz channels 36 to 165. The page knows the US rules only, because the
  board's regulatory domain is `country US: DFS-FCC` (`iw reg get`).
- **Width.** A 5 GHz channel can be 20, 40 or 80 MHz wide. 40 MHz pairs two
  channels (the HT40+ or HT40- flag says whether the partner is above or
  below); 80 MHz uses a fixed block of four (36-48, 52-64, 100-112, 116-128,
  132-144, 149-161), and the radio is told the block's centre channel
  (`vht_oper_centr_freq_seg0_idx`, and the same for 802.11ax "HE").
  Channel 165 has no partner and can only be 20 MHz wide.
- **Radar (DFS).** Channels 52 to 144 share the air with radar. Before using
  one, the radio must listen for at least 60 seconds (channel availability
  check, 47 CFR §15.407(h)(2)(ii) in the US) and must leave if radar
  appears. Only some radios can do this while
  they are an access point: the radio says so in `iw phy` ("radar detect
  widths" under its valid interface combinations). Both ways read the
  radio's rules there, and a radar channel is refused unless the radio can
  listen for radar at the chosen width; a channel the radio lists as
  disabled, or "no IR" (it may not start a network there), is refused too.
  When the rules cannot be read, radar channels are refused. The hostapd
  way turns radar listening on (`ieee80211h=1`, with `ieee80211d=1`) on a
  radar channel.
- **The radio's abilities.** `iw phy` lists, per band, numbers that say
  what the radio can do: `Capabilities: 0x19e3` is the HT Capability
  Information field, `VHT Capabilities (0x33800176)` the VHT Capabilities
  Information field (IEEE 802.11-2020), and `HE Iftypes: AP` its 802.11ax
  abilities as an access point. hostapd will not start when its
  `ht_capab` or `vht_capab` asks for more than the driver reports. The
  hostapd way writes each flag of the board's working template only when
  the radio reports its bit (for example `[SHORT-GI-40]` is bit 6 of the HT
  field, `[MAX-A-MPDU-LEN-EXP7]` is bits 23 to 25 of the VHT field equal to
  7) and adds no flag beyond the template, because the template is what is
  proven on the board. On the board's radio this gives the same lines as
  the template. When `iw phy` cannot be read, the template is written as it
  is. A width the radio cannot use (40 MHz without the HT bit 1, 80 MHz
  without VHT) is refused.
- **More than one name (multiple BSS).** One radio can run several
  networks on its one channel; each has its own name, security and
  hardware address (BSSID). The radio must list two or more access points
  in its "valid interface combinations" (`#{ AP } <= 16` on the board's).
  hostapd runs the second network from a `bss=` block in the same file.
  The guest network's block puts it into the guest network's bridge
  (`br-guest`), with guests kept apart (`ap_isolate=1`); the Guest network
  page walls that bridge in.
- **Helping devices move.** 802.11k lets a phone ask which access points of
  the network are near (a neighbour report); 802.11v lets the access point
  suggest a better one (BSS transition management); 802.11r (fast BSS
  transition, IEEE 802.11-2020 clause 13) lets a phone move to another
  access point without the full login. With one access point 802.11k and
  802.11v help a phone decide sooner and do no harm; 802.11r only helps
  once a second access point sends the same name and password, and some
  older devices cannot join a network that offers it, so it is off unless
  chosen.
- **Transmit power.** How loud the radio sends, in dBm (0 dBm is 1 mW,
  every 10 dBm more is ten times as much: 20 dBm is 100 mW). Each channel
  has a legal limit the radio knows (`iw phy`, for example 24 dBm on
  channels 36 to 144 and 30 dBm on 149 to 165 on the board's radio). A cap
  is set with `iw dev <radio> set txpower limit <mBm>` (mBm is hundredths
  of a dBm); the kernel takes whole dBm only and never goes above the legal
  limit. The kernel reports how loud the radio sends now, not whether a cap
  was set. wick sets the cap on the radio (`iw phy <phy> set txpower limit
  <mBm>`), not on one interface: the kernel then holds every interface of
  that radio to it, the guest network's too, including the one hostapd
  makes again at each restart.
- **Listening to the neighbours (site survey).** To hear the other
  networks, an access point must leave its own channel for a moment on each
  channel it listens to. The kernel refuses that on an access point unless
  asked with `ap-force`, and only radios that say "Device supports AP scan"
  in `iw phy` can do it while serving. Devices on the Wi-Fi may pause
  during the survey, and with a few drivers they drop, so it runs only when
  you ask. What was heard is read back with `iw dev <radio> scan dump`,
  which needs no root and makes the radio do nothing.
- **Enterprise (802.1X).** With WPA2/WPA3-Enterprise each person logs in
  with their own name and password, and the router passes the login (EAP)
  to a RADIUS server, which says yes or no (RFC 2865, RFC 3579). The router
  and the server share a secret; RFC 2865 section 3 asks for at least 16
  characters. hostapd writes `wpa_key_mgmt=WPA-EAP WPA-EAP-SHA256`: older
  devices use WPA2-Enterprise, newer ones the SHA-256 form WPA3-Enterprise
  uses, with protected management frames offered.
- **Versions.** hostapd 2.10 or later is needed for WPA3 as written here
  (`sae_pwe`, `transition_disable`) and carries the fixes for Dragonblood
  (CVE-2019-9494 and others) and FragAttacks (CVE-2020-24588 and others);
  the hostapd way reads `hostapd_cli -v`, names an older hostapd on the
  page and refuses WPA3 plans with it. The kernel's Wi-Fi stack had its
  FragAttacks fixes in Linux 5.13 (2021) and in the stable kernels
  distributions carry (the board runs Ubuntu 24.04's 6.8); the radio's
  driver and firmware come from the same kernel and its firmware package.
  Keep them updated on the Software page.

## The ways

Two programs can run the radio. The page shows both, which one is in use,
and what each needs. Switching from one way to the other needs a handover
plan (stop one program, start the other, A67), which this job's ways do not
write yet, so the form offers no choice: the way is the one found running when wickd first
started. Editing `"way"` in `wireless-network.json` by hand does not switch
either: while wickd runs such a file is refused, and at start, if the other
way is the one running, the page says so and nothing is planned until the
file names the running way again.

### hostapd

Trade-off: full control of the radio (width, WPA2 and WPA3 together, every
timing) from one file; wickd must write that file as root.

- Needs: the `hostapd` program (`apt install hostapd`) and `iw`
  (`apt install iw`).
- Reads: `hostapd_cli -i <radio> status` and `hostapd_cli -i <radio> all_sta`
  (hostapd's own control interface, the stable way to ask it), falling back
  to `iw dev` and `iw dev <radio> station dump` when the control socket
  cannot be used (on the board it belongs to root). The page says which
  source it used. It also reads `/etc/hostapd/<radio>.conf`, the radio's
  rules (`iw phy`) and hostapd's version (`hostapd_cli -v`).
- Its own numbers: how many devices may join, the time between name
  announcements and the wake-up interval for sleeping devices are this
  way's parameters (NetworkManager's hotspot cannot set them, so its form
  does not show them). They are kept with the bridge under `way_settings`
  -> `tuning` in `wireless-network.json`. A file kept before they moved
  there, with values under `settings` -> `tuning`, is refused at start with
  a sentence saying where to move them.
- Its own switch: "Resist key reinstallation" (below).
- Also reads: `ip -j addr` (does the guest bridge exist?), `nft -j list
  ruleset` (is the guest wall loaded?), `iw dev <radio> scan dump` (the
  last survey) and the radio's address mask
  (`/sys/class/ieee80211/<phy>/address_mask`).
- Its own setting `guest_bridge` (default `br-guest`): the bridge the
  guest network's block names, read from that block's `bridge=` line.
- Debian's and Ubuntu's hostapd is built with 802.11v and 802.11r
  (`CONFIG_WNM`, `CONFIG_IEEE80211R` in the package's build
  configuration). A hostapd built without them refuses those lines and does
  not start; the keep window then puts the old file back.
- Cannot work without a password, and needs the home bridge's name. The
  bridge is this way's own setting: it is read from the file's `bridge=`
  line and kept in `wireless-network.json` under `way_settings`, apart from
  the job's settings (the hotspot way has no bridge).
- Refuses a password that appears anywhere else in the file (inside the
  network name, say): the plan hides the password wherever it appears, so it
  would hide that setting too.

### NetworkManager hotspot

Trade-off: managed by NetworkManager with the rest of the network and no
extra program; it cannot set the width, mix WPA2 with WPA3, or change the
password safely from here.

- Needs: `nmcli` (`apt install network-manager`) and `iw`.
- Uses the NetworkManager profile named `wick-ap-<radio>`.
- Reads the profile's Wi-Fi fields (never the password) and `iw` for what
  the radio is doing and the radio's rules (`iw phy`).
- With WPA3 it requires protected management frames
  (`802-11-wireless-security.pmf 3`); with WPA2 the profile keeps its own
  value.
- Refuses, with a plain problem: a new password (nmcli would carry it on its
  command line, where other users of the router can read it), a new width
  (NetworkManager picks it), WPA2 + WPA3 together, a network name starting
  with `-`, and creating the profile if it does not exist.
- Cannot do, and says so: a guest network (one name per hotspot), 802.11k,
  802.11v and 802.11r (NetworkManager has no setting for them), Enterprise
  security (its hotspot is WPA-Personal only). Not written for this way: a
  transmit power cap and a survey.

## What this page shows

- **How this job is done**: both ways, which is in use, their trade-offs,
  and anything that is not installed.
- **On the air now**: a badge (on the air, or no access point is running),
  then the network name being sent, the channel and its frequency, the
  width, how many devices are joined, and the radio's interface. If the
  radio reports a different channel from the settings, a note says so
  (inside one 40 or 80 MHz block the radio may report another channel of the
  same block). "Read from" says where the facts came from, and any file
  that could not be read is listed.
- **On the air now** also shows how loud the radio sends, every other
  network this radio sends (the guest network), and whether the radio's
  rules and abilities could be read from `iw phy`.
- **Settings**: the name, whether a password is set (never the password
  itself), security (with Enterprise: the RADIUS server, and whether its
  secret is set), band, channel and width, the transmit power choice,
  whether the name is hidden, and whether devices are kept apart. A radar
  channel gets a warning badge. Below, "Moving between access points":
  802.11k, 802.11v and 802.11r, with the mobility domain when 802.11r is
  on.
- **Guest Wi-Fi**: off, or its name, whether its password is set, and
  whether guests are kept apart; an open guest network gets a warning.
- **The air around**: after a survey, the networks heard per channel with
  the strongest, their names (hidden ones as "(hidden)"), and the quietest
  channel this radio may use at the width in use (radar channels marked).
  Without a survey, what one does and what it costs; on a radio that
  cannot listen while serving, that it is not offered.
- **Not here**, with the reason: a list of devices that may join (a MAC
  address is easy to copy); one-button pairing (WPS: its eight-digit PIN is
  checked in two halves, so about 11,000 guesses find it, US-CERT
  VU#723755, and the button lets in whoever presses first); mesh and WDS
  (the board's radio lists only `managed` and `AP` interface kinds, so it
  cannot be a mesh point or carry WDS's 4-address frames, and one radio
  relaying would halve the speed; the Uplink page joins another Wi-Fi
  instead).
- The settings form, what this way may read and change on the machine, and
  what was read just now.

## Settings

### Wi-Fi on

On: the access point sends. Off stops it: every Wi-Fi device drops, and the
other settings are kept for when it is switched on again. The Schedules page
can switch it at set times, for example Wi-Fi off at night:
`night daily 23:00-07:00 wireless-network on=off/on`. Expert note: hostapd's
unit stopped or started, or the NetworkManager profile brought down or up.
A file from before this switch means on.

### Network name

The name devices show in their Wi-Fi list. Expert note: the SSID, 1 to 32
bytes. Line breaks and other control characters are refused.

### Password

What people type to join. Leave it empty to keep the current one. It must be
8 to 63 characters, plain letters, digits, spaces and the symbols on a US
keyboard, and cannot start or end with a space. Expert note: the WPA
passphrase, also used as the SAE password for WPA3. It is never shown back,
never written to the journal, and appears as `(hidden)` in every plan.

### Security

How joining is protected. WPA2 + WPA3 lets new devices use the stronger
WPA3 while old ones still join, but a nearby attacker can make a device fall
back to WPA2 and try passwords against what it captures. WPA3 only closes
that door and tells devices never to fall back for this network again;
choose it once every device has WPA3. WPA2 only is for very old devices.
Expert note: WPA2-PSK (`ieee80211w=1`), transition mode (`WPA-PSK SAE`,
`ieee80211w=1`, `sae_require_mfp=1`, `sae_pwe=2`), or WPA3-SAE
(`ieee80211w=2`, `sae_pwe=2`, `transition_disable=0x01`).

### Band

5 GHz is faster but reaches less far through walls. 2.4 GHz reaches further
but is slower and busier. Expert note: 2.4 GHz (802.11b/g/n/ax) or 5 GHz
(802.11a/n/ac/ax).

### Channel

Which slice of the air to use. Pick one your neighbours use less. Channels
marked "radar check" wait at least a minute before sending, and only work
with a radio that can listen for radar as an access point; the radio's own
rules (`iw phy`) decide, and a channel it cannot use is refused with a
reason. Expert note: the 802.11 channel number, US rules.

### Channel width

Wider is faster but uses more of the air. 80 MHz exists only on 5 GHz and
needs a channel inside one block. Expert note: 20, 40 or 80 MHz (HT40,
VHT80/HE80).

### Hide the network name

Devices must type the name to join. This hides nothing from anyone who
looks, and some devices struggle with it. Expert note:
`ignore_broadcast_ssid`.

### Keep devices apart

Devices on this Wi-Fi can reach the internet but not each other. Good for
guests; it breaks casting to a TV. Expert note: client isolation
(`ap_isolate`).

### Survey the air now

Listen to the other Wi-Fi networks around, to pick a quieter channel. The
radio leaves its channel for a moment on each channel it listens to:
devices may pause, and a few drivers drop them. It runs only when you ask,
as a change of its own, with the Wi-Fi on, and only on a radio that can
listen while it is the access point. It is never stored. Expert note:
`iw dev <radio> scan ap-force`, then `iw dev <radio> scan dump` on the
next look.

### Guest Wi-Fi on

A second Wi-Fi name on the same radio for visitors, in the guest network
(the Guest network page), which reaches the internet and nothing else. It
is refused until the guest network's bridge exists and the guest wall is
loaded, so guests are walled in from their first moment, and on a radio
that cannot run two access points. Expert note: a second BSS, hostapd
`bss=<radio>-guest`, `bridge=br-guest`, and its own `bssid=`.

### Guest network name

The name visitors see. It must differ from the home network's name.
Expert note: the guest SSID, 1 to 32 bytes.

### Guest password

What visitors type to join; empty keeps the current one. Same rules as the
home password, and it must differ from it, or a guest could join the home
network with it. Never shown. Expert note: the guest block's
`wpa_passphrase`.

### Guest security

WPA2 + WPA3, WPA3 only, WPA2 only, or open. Open needs no password: anyone
nearby joins, and anyone nearby can read what a guest sends that is not
encrypted by itself (most websites are). Expert note: the same lines as the
home network's choice, or none (`wpa=0`).

### Keep guests apart

Guests reach the internet but not each other's phones. On unless you
choose otherwise. Expert note: `ap_isolate=1` in the guest block.

### Tell devices about access points near

Under "Advanced details". A phone may ask which access points of this
network are near. With one access point the answer names only this one.
Expert note: 802.11k neighbour report, hostapd `rrm_neighbor_report=1`.

### Suggest a better access point

Under "Advanced details". The router may suggest to a phone that another
access point would serve it better. With one there is no other to suggest;
it does no harm. Expert note: 802.11v BSS transition management, hostapd
`bss_transition=1`.

### Fast handover between access points

Under "Advanced details". A phone moves to another access point of this
network without logging in again. Off unless you choose it: it helps only
with a second access point of the same name and password, and some older
devices cannot join a network that offers it. With WPA3 only or Enterprise
it is refused: their fast handover needs the access points to share keys
with each other, which wick does not write yet. Expert note: 802.11r FT-PSK
(`wpa_key_mgmt` gains `FT-PSK`), `mobility_domain` made from the network
name (so wick access points with one name agree; set it by hand on another
make), `ft_over_ds=0`, `ft_psk_generate_local=1`, `nas_identifier` = the
radio's address.

### RADIUS server

With Enterprise security: the address of the server that checks each
login (IPv4 or IPv6). It is not on the router. Expert note: hostapd
`auth_server_addr`.

### RADIUS secret

With Enterprise security: the secret the router and the RADIUS server
share, 16 to 128 characters (RFC 2865 section 3 asks for at least 16).
Empty keeps the current one. Never shown, never on a command line; it
appears as `(hidden)` in every plan. Expert note: hostapd
`auth_server_shared_secret`.

### RADIUS port

Under "Advanced details". The server's port for logins. Unit: port. Default
1812 (RFC 2865 section 3), range 1 to 65535. Expert note: hostapd
`auth_server_port`.

### Second RADIUS server

Under "Advanced details". With Enterprise security: a second server, asked
when the first does not answer, with the same port and secret. Empty: none.
It may not be the first server again. Expert note: a second
`auth_server_addr` block in hostapd's file (hostapd tries them in order).

### Tell the RADIUS servers who joined

Under "Advanced details". With Enterprise security: the servers are told
when each person joins and leaves and how much they sent (RADIUS
accounting, RFC 2866), on port 1813 with the same secret. Off by default.
Expert note: hostapd `acct_server_addr`, `acct_server_port`,
`acct_server_shared_secret`.

### Transmit power

Under "Advanced details". How loud the radio may send: as the radio decides
(the most its legal limit allows on the channel), or at most 1 to 30 dBm.
A cap above the channel's limit is refused, with the limit. Lower reaches
less far: fewer neighbours hear it, and devices at the far end may lose
the Wi-Fi. The cap covers the guest network too (same radio). Expert note:
`iw phy <phy> set txpower limit <mBm>` or `auto` (the access point's
interface, `iw dev`, only when the radio's name could not be read).

### Resist key reinstallation

The hostapd way only, under "Advanced details". On: the radio never resends
the messages that install keys, which protects devices that never got the
2017 fix for the KRACK attack. Most devices are fixed, and a few join less
reliably with it on, so it is off unless you choose it (as in OpenWrt).
Changing it is high impact. Expert note: hostapd
`wpa_disable_eapol_key_retries=1`.

### Most devices at once

The hostapd way's own number (below too). How many devices may be joined at
the same time; more are turned away.
Unit: devices. Default 32, range 1 to 2007. Expert note: hostapd
`max_num_sta`.

### Time between name announcements

How often the radio announces the network name. 100 is the usual value;
longer saves a little power but devices find the network more slowly. The
kernel takes at most 10000. Unit: time units of 1.024 ms. Default 100, range
15 to 10000. Expert note: hostapd `beacon_int`; the ceiling is the kernel's
(cfg80211 refuses a beacon interval above 10000, and hostapd would not start
the access point).

### Wake-up interval for sleeping devices

Every how many announcements sleeping phones wake to collect messages.
Higher saves their battery but can delay messages. Unit: announcements.
Default 2, range 1 to 255. Expert note: hostapd `dtim_period`.

## Exactly what Apply does on the board

### With hostapd

One step: "Write the new Wi-Fi settings to /etc/hostapd/wlp3s0.conf and
restart the access point". If the new file has the same meaningful lines as
the old one, nothing runs. The radio's capability lines (`ht_capab`,
`vht_capab`, the `he_` lines) are made from `iw phy` as described above;
on the board's radio they are the working template, line for line.

```
write /etc/hostapd/wlp3s0.conf   (the whole file; wpa_passphrase=(hidden))
systemctl restart hostapd@wlp3s0.service
```

The file follows the template that works on the board today: 39 lines on
5 GHz, in the same order, with the password last. Because it holds the
password, it is written owner-only (mode 0600), and the password reaches
hostapd only through this file, never through a command line.

With the guest network on, the same file ends with its block:

```
bss=wlp3s0-guest
bssid=<the radio's address, made locally administered>
bridge=br-guest
ctrl_interface=/run/hostapd
ctrl_interface_group=0
ssid=<guest name>
utf8_ssid=1
ignore_broadcast_ssid=0
max_num_sta=32
ap_isolate=1
wmm_enabled=1
auth_algs=1
wpa=2
wpa_key_mgmt=WPA-PSK SAE   (and the rest of the guest's security lines)
wpa_passphrase=(hidden)
```

The guest network's hardware address is the radio's with the "locally
administered" bit (0x02 of the first byte) set and the bit beside it
(0x04) flipped, so it never equals the radio's; when the radio's address
mask allows other bits, the lowest of them is flipped instead. Naming it
keeps hostapd from checking a BSSID mask that a radio with an odd address
fails ("Multiple BSSID support" in hostapd.conf).

With Enterprise security the password line is replaced by:

```
ieee8021x=1
own_ip_addr=10.77.0.1
nas_identifier=020000000004
auth_server_addr=<server>
auth_server_port=1812
auth_server_shared_secret=(hidden)
```

`own_ip_addr` is the router's own address on the home bridge, of the
server's family: the server sees it as the NAS-IP-Address (hostapd's own
default, 127.0.0.1, names nobody). `nas_identifier` is the radio's address
(with 802.11r it is already among the fast-roaming lines). With a second
server, its `auth_server_addr`, `auth_server_port` and
`auth_server_shared_secret` follow; with accounting on, each server again
as `acct_server_addr`, `acct_server_port=1813` and
`acct_server_shared_secret`. Still not built: a different secret or port
for the second server or for accounting, RADIUS over TLS (RadSec, RFC
6614), and the server's own certificates (they live on the RADIUS server,
not the router).

Undo: put back the old `/etc/hostapd/wlp3s0.conf`, then
`systemctl restart hostapd@wlp3s0.service`.

A transmit power cap is a step of its own, after the file, on the whole
radio so the guest network's interface is covered too:
`iw phy phy0 set txpower limit 1700` (17 dBm) or
`iw phy phy0 set txpower auto`. Undo sets the old choice again. When a cap
is kept, the step runs again only when the radio sends louder than the cap
on any of its networks (after a restart of the router the kernel has
forgotten it) or the access point was just restarted.

A survey is a step of its own with no undo: `iw dev wlp3s0 scan ap-force`.

Switching it off is one step, `systemctl stop hostapd@wlp3s0.service`
(undo: `systemctl start hostapd@wlp3s0.service`); switching it on again when
nothing else changed is `systemctl start hostapd@wlp3s0.service` (undo:
`stop`). While it is off, other changes wait in the settings and are written
when it is switched on.

### With the NetworkManager hotspot

One step: "Change the NetworkManager profile wick-ap-wlp3s0 and bring it up
again".

```
nmcli connection modify wick-ap-wlp3s0 802-11-wireless.ssid <name> 802-11-wireless.band <a or bg> 802-11-wireless.channel <channel> 802-11-wireless.hidden <yes or no> 802-11-wireless.ap-isolation <1 or 0> 802-11-wireless-security.key-mgmt <wpa-psk or sae> 802-11-wireless-security.pmf <3 with WPA3, else the profile's own>
nmcli connection up wick-ap-wlp3s0
```

Undo: the same `modify` with the values read before, then
`nmcli connection up wick-ap-wlp3s0`.

Off is `nmcli connection down wick-ap-wlp3s0` (undo: `up`); on again is
`nmcli connection up wick-ap-wlp3s0` (undo: `down`).

### Impact and what you will notice

Every Wi-Fi step is **high impact**: a radio or security change can cut off
every Wi-Fi device, including yours. An agent's Wi-Fi plan waits for you to
approve it.

You will notice: Wi-Fi devices drop for about 5 s while the access point
restarts. If the name, password, security or hiding changed, devices must
join again with the new settings. On a radar channel, Wi-Fi is off for over
a minute while the radio listens.

## Safety notes

- **Keep or undo.** After Apply you have the keep window (90 seconds unless changed; the server parameter
  `keep_window_seconds`) to press Keep. If you are on this Wi-Fi and the
  change cut you off, join the network again (with the new name or password)
  and press Keep in time. If you cannot, the router undoes everything by
  itself. If wickd stops before you press Keep, the change is undone when it
  starts again.
- **Radar channels.** On channels 52 to 144 the radio waits at least 60
  seconds before it sends. With the default 90 second keep window, rejoin quickly (or raise `keep_window_seconds`).
- **Lock-out.** Changing the Wi-Fi from a device on that Wi-Fi is the
  classic way to lock yourself out. Prefer a cable, or the other band, when
  you change the password or security.
- **Secrets.** The password is never shown on a page, in a plan, in the
  journal, or in anything an agent can read. It never goes on a command
  line. The settings file and the hostapd file that hold it are owner-only.
- **Country rules.** Only the US channel rules are written. Another country
  code is refused rather than guessed.
- **The guest network.** Its Wi-Fi name goes on the air only while the
  guest bridge exists and the guest wall (`table inet wick_guest`) is
  loaded, and the Guest network page refuses to take the wall down while a
  guest Wi-Fi is in the bridge. Its password must differ from the home
  password. An open guest network is marked on the page.
- **Transmit power and surveys** can cut off far devices or pause every
  device: both are high impact and wait for the owner.
- **The RADIUS secret** is treated like a password: never shown, never on
  a command line, owner-only files.
- **Agents.** An AI agent using MCP sees the same checks and plans, cannot
  read the password, and cannot apply a Wi-Fi change without your approval
  on this page.

## Sources

- IEEE 802.11-2020: §12.4 (SAE, the WPA3 handshake), protected management
  frames (from the 802.11w amendment), DFS (from 802.11h). IEEE standards
  are free to read through the IEEE GET program:
  https://standards.ieee.org/standard/802_11-2020.html
- RFC 7664, Dragonfly key exchange (the idea SAE is built on):
  https://www.rfc-editor.org/rfc/rfc7664.html
- Wi-Fi Alliance, WPA3 specification (transition mode, "transition
  disable"): https://www.wi-fi.org/discover-wi-fi/security
- hostapd.conf, the annotated reference for hostapd 2.10 (`ieee80211w`,
  `sae_pwe`, `sae_require_mfp`, `transition_disable`, `ieee80211h`,
  `wpa_disable_eapol_key_retries`, `max_num_sta`, `beacon_int`,
  `dtim_period`): https://w1.fi/cgit/hostap/plain/hostapd/hostapd.conf
- iw(8) and `iw phy` (channels, "no IR", radar detect widths, interface
  combinations, "AP scan"); `iw help`: `scan [...] ap-force`, `scan dump`,
  `set txpower <auto|fixed|limit> [<tx power in mBm>]`:
  https://wireless.docs.kernel.org/en/latest/en/users/documentation/iw.html
- hostapd.conf for 2.10 as Debian ships it, sections "Multiple BSSID
  support" (`bss`, `bssid`, the BSSID mask check), "IEEE 802.11r
  configuration" (`mobility_domain`, `ft_over_ds`, `ft_psk_generate_local`;
  "nas_identifier must be set" with 802.11r), "IEEE 802.11v-2011"
  (`bss_transition`), "Radio measurements / location"
  (`rrm_neighbor_report`), "RADIUS client configuration" (`auth_server_*`,
  `own_ip_addr`), "Wi-Fi Protected Setup (WPS)":
  https://sources.debian.org/src/wpa/2:2.10-24/hostapd/hostapd.conf/
- Debian's hostapd build configuration (`debian/config/hostapd/linux` in
  the wpa source package: `CONFIG_WNM=y`, `CONFIG_IEEE80211R=y`):
  https://salsa.debian.org/debian/wpa
- IEEE 802.11-2020: the HT Capability Information and VHT Capabilities
  Information fields (the bits `ht_capab` and `vht_capab` name); clause 13,
  fast BSS transition (802.11r); radio measurement and neighbour reports
  (from 802.11k); BSS transition management (from 802.11v).
- RFC 2865, RADIUS, section 3 (port 1812; the shared secret "at least 16
  octets"): https://www.rfc-editor.org/rfc/rfc2865.html
- RFC 3579, RADIUS support for EAP, section 3.2 (Message-Authenticator):
  https://www.rfc-editor.org/rfc/rfc3579.html
- US-CERT Vulnerability Note VU#723755 (2011), WPS PIN brute force:
  https://www.kb.cert.org/vuls/id/723755
- Linux 6.8, `net/mac80211/cfg.c` `ieee80211_set_tx_power` (a cap in whole
  dBm; the channel's limit still applies).
- 47 CFR §15.407 (US rules for 5 GHz devices; (h) dynamic frequency
  selection, with the 60-second channel availability check):
  https://www.ecfr.gov/current/title-47/chapter-I/subchapter-A/part-15/subpart-E/section-15.407
- nmcli(1) and nm-settings-nmcli(5), NetworkManager 1.46
  (`802-11-wireless-security.pmf`, `802-11-wireless.ap-isolation`):
  https://networkmanager.dev/docs/api/latest/nm-settings-nmcli.html
- Vanhoef and Ronen, "Dragonblood: Analyzing the Dragonfly Handshake of
  WPA3 and EAP-pwd" (IEEE S&P 2020): https://wpa3.mathyvanhoef.com/
- Vanhoef, "Fragment and Forge: Breaking Wi-Fi Through Frame Aggregation
  and Fragmentation" (USENIX Security 2021): https://www.fragattacks.com/
- Vanhoef and Piessens, "Key Reinstallation Attacks" (ACM CCS 2017):
  https://www.krackattacks.com/
