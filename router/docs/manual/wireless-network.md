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

Which lane is best? Two routers in the same lane take turns, like two
people sharing one phone line. Two whose lanes only partly overlap talk
over each other, which is worse. The page compares every lane the radio
may use, gives each one points against it, and tells you the best one for
what you want most: **speed** (a wide, empty lane) or **stability** (a
narrow lane with no radar and nobody talking over it), or a balance. It
never moves by itself: you press the button, and you can take it back.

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
- **Bands and channels, and the country.** Each country has its own radio
  rules: which channels may be used, how loud, and where the radio must
  listen for radar first, and for how long. The US allows 2.4 GHz channels
  1 to 11; most of Europe 1 to 13. wick keeps no list of countries. The
  kernel holds the rules (its regulatory database), and the radio says, per
  channel, what the country it follows allows (`iw phy`: "disabled", "no
  IR", "radar detection", the power in dBm, and on newer iw "DFS CAC time",
  the radar wait). `iw reg get` names that country (`country US: DFS-FCC`
  on the board). The owner chooses the country ("Country", under Advanced
  details); the hostapd way writes it (`country_code=`, with `ieee80211d=1`,
  so devices hear it too). A channel the country does not allow is refused,
  naming the country. The form offers every channel of the bands (2.4 GHz
  1 to 13, 5 GHz 36 to 165); the radio's list decides. Some radios choose
  their country themselves ("self-managed" in `iw reg get`, as the board's
  Intel radio does): the page says so when the country chosen and the one
  the radio follows differ, and checks channels against the one it follows.
- **Width.** A 5 GHz channel can be 20, 40 or 80 MHz wide. 40 MHz pairs two
  channels (the HT40+ or HT40- flag says whether the partner is above or
  below); 80 MHz uses a fixed block of four (36-48, 52-64, 100-112, 116-128,
  132-144, 149-161), and the radio is told the block's centre channel
  (`vht_oper_centr_freq_seg0_idx`, and the same for 802.11ax "HE").
  Channel 165 has no partner and can only be 20 MHz wide.
- **Radar (DFS).** Channels 52 to 144 share the air with radar in the US
  and Europe (the radio's list marks each one for its country). Before
  using one, the radio must listen for at least 60 seconds (channel
  availability check, 47 CFR §15.407(h)(2)(ii) in the US), and for ten
  minutes on the weather radar channels 120 to 128 in Europe (ETSI EN 301
  893, section 4.2.6); it must leave if radar appears. Where `iw phy`
  prints "DFS CAC time" under a channel, the page, the ranking and the
  plan's notice give that wait; where it does not (the board's iw), at
  least 60 s. Only some radios can do this while
  they are an access point: the radio says so in `iw phy` ("radar detect
  widths" under its valid interface combinations). Both ways read the
  radio's rules there, and a radar channel is refused unless the radio can
  listen for radar at the chosen width; a channel the radio lists as
  disabled, or "no IR" (it may not start a network there), is refused too.
  When the rules cannot be read, radar channels (52 to 144) are refused,
  and so are 2.4 GHz channels 12 and 13, which not every country allows. The hostapd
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
  is set with `iw phy <phy> set txpower limit <mBm>` (mBm is hundredths
  of a dBm; `iw dev <radio> ...` only when the radio's name could not be
  read); the kernel takes whole dBm only and never goes above the legal
  limit. The kernel reports how loud the radio sends now, not whether a cap
  was set. wick sets the cap on the radio, not on one interface: the kernel then holds every interface of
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
- **How busy each channel is.** The radio counts, for every channel it
  listened on, how many milliseconds it listened, how many of those the
  air was busy, and the background noise. `iw dev <radio> survey dump`
  reads those counts (nl80211's channel survey): it only reads what the
  kernel already counted, so nobody's Wi-Fi pauses, and it is read with
  every look. Other channels are counted when the radio last listened
  there (when the access point started, or during your last survey), a
  sample of tens of milliseconds each; on the channel in use, this
  network's own devices count as busy too. A driver may leave numbers out
  (the board's USB radio reports no noise, and once a busy time longer
  than it listened: such a count is not used).
- **Choosing a channel (the channel planner).** Best channel scores every
  channel and width the radio may start a network on (both bands; 20, 40
  and 80 MHz, and 160 MHz for comparison, since wick writes up to 80).
  Points against a block, every weight a parameter below:
  - each network whose **main channel** is the block's main channel (10
    points when loud): they take turns (CSMA/CA);
  - each other network whose block **overlaps** it (15 points when loud):
    a 2.4 GHz signal is 22 MHz wide on channels 5 MHz apart, so 2.4 GHz
    channels within 4 of each other overlap (1, 6 and 11 never do); on 5
    GHz two blocks overlap when they share any 20 MHz part, taken from the
    main channel and the 40, 80 or 160 MHz block each network announces
    (its HT and VHT operation elements). Overlap costs more than sharing:
    a radio waits for a signal it can decode from -82 dBm but for other
    energy only from -62 dBm (clear channel assessment), so overlapping
    networks talk over each other instead of taking turns;
  - "loud" runs from nothing at -90 dBm to full at -60 dBm;
  - **busy air**: 40 points for a channel busy all the time, in proportion;
  - **noise**: 2 points per dB above -95 dBm;
  - **range**: 1 point per dB the rules allow less than the band's
    strongest channels (24 dBm on 36 to 144 against 30 on 149 to 165 on
    the board's radio), plus 3 dB each time the width doubles (the same
    power spread over twice the spectrum);
  - **2.4 GHz**: 20 points (three clean channels, older devices, Bluetooth
    and microwave ovens);
  - **radar**: 5 points with the speed goal, 30 with stability (the
    minute of listening at every start, and a forced move when radar is
    heard);
  - **width** (speed only): 15 points off for each doubling.
  On 2.4 GHz only channels 1, 6 and 11 are ranked (and their 40 MHz
  pairs): busy time measured on a channel between them undercounts the
  neighbours whose edges it hears, so it would look quieter than it is,
  and a network there overlaps two of the three without taking turns with
  either.
  Balanced takes half of the speed and the stability numbers. 40 MHz on
  2.4 GHz is never suggested while the last survey heard networks on 2.4
  GHz (or when there was no survey): it covers two of the three channels
  that never overlap and slows the neighbours down; such rows go to the
  bottom of the table and say why. A move is
  suggested only when it wins by at least 10 points, because every device
  must join again. A channel the radio did not listen on counts no busy or
  noise points, and its table row says "unknown".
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
  rules (`iw phy`), the country it follows (`iw reg get`) and hostapd's
  version (`hostapd_cli -v`).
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
  the radio is doing, the radio's rules (`iw phy`) and the country it
  follows (`iw reg get`). It cannot change the country.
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
- **The settings, in three parts**, each with its own heading so "On this
  page" names each once. **The network**: the name, security, whether a
  password is set (never the password itself), whether the Wi-Fi is on,
  whether the name is hidden, and whether devices are kept apart. **Each
  person's own login**: with Enterprise security, the RADIUS server, the
  second server, accounting and whether the secret is set; otherwise a
  line saying it is off. **The radio**: the country (and whose rules the
  radio follows), band, channel and width, the transmit power choice, and
  what the radio can do, from the board facts (the same `iw phy`): whether
  it can be an access point, how many at once, and its antennas (how many
  its driver says it has, and uses; some drivers, such as the Raspberry
  Pi's brcmfmac, say nothing). A radio that cannot be an access point
  ("AP" missing from its interface modes) is refused before any plan.
  A radar channel gets a warning badge with its wait; a 2.4 GHz channel
  other than 1, 6 or 11 gets one naming the channels it overlaps; a
  country the radio does not follow gets one saying why. Below, "Moving
  between access points": 802.11k, 802.11v and 802.11r, with the mobility
  domain when 802.11r is on.
- **Guest Wi-Fi**: off, or its name, whether its password is set, and
  whether guests are kept apart; an open guest network gets a warning.
- **Best channel**: the goal; the recommendation (a green "this channel is
  fine", or "a better channel exists" with the reason and a button that
  plans the move); this network's place among the blocks the radio may use;
  a ranked table (place, channel, width, centre frequency, networks on the
  same channel, overlapping networks, busy share, noise, radar, points and
  what to expect), the ten best plus this network's row; the 160 MHz
  blocks the radio could use, for comparison; and what the ranking was made
  from.
- **The air around**: after a survey, each network heard (hidden ones as
  "(hidden)"): its main channel, the channels its block uses and their
  frequencies, how loud it is, and how long ago it was heard. The kernel
  forgets what it heard after about 30 seconds. wickd keeps the last survey
  that heard networks a while longer, for pages only: up to
  `survey_kept_minutes` (5 minutes; 0 to 30; 0 shows only what the kernel
  still knows), set under `"tuning"` in `wickd.json`. A plan never uses it:
  it reads the air as it is. Without a survey, what one does and what it costs; on a radio
  that cannot listen while serving, that it is not offered.
- **The channel map**, at the top of The air around: the band's
  frequencies from left to right with the channel numbers, each network
  heard as a bar over the frequencies it uses, as tall as it is loud, this
  network's block shaded, the planner's best block dashed when it
  recommends a move, and a strip showing how busy each channel was; it
  describes itself to screen readers and needs no JavaScript. The page
  leaves a mark (`picture-wifi-channel-map`) and wickd draws the picture
  there after the page (architecture A151), from this job's settings and
  the answers the page's own look just read (what the machine said lately,
  P-24), so `iw` runs once for both; the table under it holds the same
  networks in words.
- **Join with a code**: a square code (a QR code) a phone's camera reads to
  join without typing the password, and one for the guest network while it
  is on (an open guest network's code has no password). It holds the
  password, so it is never part of the page's facts: plans, the journal,
  the API and an agent's answers are made from those, and none ever holds
  it. wickd draws it after the mark (`picture-wifi-join-code`) in the
  logged-in owner's page only, which is sent with `Cache-Control:
  no-store`. With Enterprise security there is no code (each person logs
  in), nor while the Wi-Fi is off or wickd does not know the password.
  With WPA3 only, the code also says `R:1` (the WPA3 specification's
  "transition disable" for WPA3-Personal, the same bit hostapd sends as
  `transition_disable=0x01`): a phone joins with WPA3 and never falls back
  to WPA2 for this name. WPA2 + WPA3 and WPA2 say nothing more, so a phone
  may still use WPA2 there.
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

## What this job measures

Nine numbers (`Job::metrics`), all read by the same look as the page; one
that could not be read is "not known" with the reason, never a zero.

| Key | Plain name | Expert term | Unit | Read from |
|---|---|---|---|---|
| `channel` | Channel | primary channel (IEEE 802.11 channel number) | a state (the number) | `iw dev` or hostapd |
| `channel_width` | Channel width | operating channel width | MHz | `iw dev` or hostapd |
| `frequency` | Frequency | primary channel centre frequency | MHz | `iw dev` or hostapd |
| `devices_joined` | Devices on the Wi-Fi | associated stations | count | `hostapd_cli all_sta` or `iw dev <radio> station dump` |
| `busy_share` | Air busy on this channel | channel busy time / active time | tenths of a percent, shown as % | `iw dev <radio> survey dump`, the channel `[in use]` |
| `noise_floor` | Background noise | noise floor | dBm | `iw dev <radio> survey dump`, the channel `[in use]` |
| `best_signal` | Strongest device signal | highest station signal (RSSI) | dBm | `iw dev <radio> station dump` |
| `networks_on_our_channel` | Other networks on this channel | co-channel BSSs (last survey) | count | `iw dev <radio> scan dump`; not known when the kernel forgot the last survey (about 30 s) and wickd keeps none (a page keeps it up to `survey_kept_minutes`) |
| `better_channel` | A better channel | channel planner recommendation | a state: "stay on ..." (good) or the better block and by how many points | Best channel, from all of the above and `iw phy` |

## Settings

### Wi-Fi on

On: the access point sends. Off stops it: every Wi-Fi device drops, and the
other settings are kept for when it is switched on again. The Schedules page
can switch it at set times, for example Wi-Fi off at night:
`night daily 23:00-07:00 wireless-network on=off/on`. Expert note: hostapd's
unit stopped or started, or the NetworkManager profile brought down or up.
A file from before this switch means on.

Default: on.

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

WPA3's handshake (SAE) runs either in hostapd, when the radio's driver
hands it the frames (`iw phy`: "Device supports SAE with AUTHENTICATE
command", nl80211's `NL80211_FEATURE_SAE`; the board's radio says so), or
in the radio's firmware (`SAE_OFFLOAD_AP` among its extended features, for
radios that do the access point's work themselves, such as the Raspberry
Pi's brcmfmac). When iw lists the radio's extended features and neither
appears, WPA2 + WPA3 and WPA3 only (and the same for the guest network)
are refused, and WPA2 only is offered. When this iw lists no extended
features, the page says "not known" and nothing is refused.

Default: WPA2 + WPA3 (`wpa2-wpa3`).

### Band

5 GHz is faster but reaches less far through walls. 2.4 GHz reaches further
but is slower and busier. Expert note: 2.4 GHz (802.11b/g/n/ax) or 5 GHz
(802.11a/n/ac/ax).

Default: 5 GHz.

### Channel

Which slice of the air to use. Pick one your neighbours use less. Channels
marked "radar check" wait at least a minute before sending, and only work
with a radio that can listen for radar as an access point; the radio's own
rules (`iw phy`) decide, for the country it follows, and a channel that
country does not allow is refused, saying so. A 2.4 GHz channel other
than 1, 6 or 11 is allowed, but the page and the plan say which of the
three it overlaps and suggest them instead. Expert note: the 802.11
channel number; 2.4 GHz 1 to 13 and 5 GHz 36 to 165 are offered, each
country allows some of them.

**Chosen at start** (`auto`) lets the radio pick: at each start it
listens to every channel of the band that the country allows and that has
no radar, and starts on the quietest. While it listens the Wi-Fi is off,
some seconds; then every device joins again by itself. "On the air now"
shows the channel it chose ("chosen by the radio at start"), and Best
channel, the channel map and the numbers compare that channel. Radar
channels are left out on purpose: on one, every start would keep the
Wi-Fi off for the radar check, a minute or more (ten minutes on the
weather-radar channels 120 to 128 in Europe), and a radar heard later
would move the network again. To use a radar channel, pick it by number:
the page and the plan then say how long the radio waits. It needs the
hostapd way (NetworkManager's hotspot cannot do it), the radio's rules
(`iw phy`), and a radio whose survey counts busy time per channel (`iw
dev <radio> survey dump`), which is what the choice compares; otherwise
it is refused, saying which is missing. Changing the band in the same plan
is fine: the kept number, only a fallback, becomes the new band's first
channel every country allows (1 or 36). Picking a number, or "Plan the
move" on Best channel, ends it. Expert note: hostapd's automatic channel
selection (ACS), `channel=acs_survey` with `acs_exclude_dfs=1`; hostapd
surveys `acs_num_scans` times (5 unless set) and works out the 40 or 80
MHz block itself (`[HT40+]`, no `vht_oper_centr_freq_seg0_idx`). It needs
a hostapd built with `CONFIG_ACS`. It chooses only at start: moving later
by itself, on a timetable, waits for the owner's decision O19.

Default: 36 (5 GHz) for a fresh copy. First start on the recorded board: 149, as hostapd runs it.

### Channel width

Wider is faster but uses more of the air. 80 MHz exists only on 5 GHz and
needs a channel inside one block. 40 MHz on 2.4 GHz is allowed but warned
about, on the page and in the plan: it covers two of the three 2.4 GHz
channels that never overlap (1, 6 and 11), so it talks over the networks
around and slows them down, and hostapd narrows it to 20 MHz anyway when it
hears them. The warning names the 20 MHz channel Best channel would use
instead. Expert note: 20, 40 or 80 MHz (HT40,
VHT80/HE80).

Default: 80 MHz.

### Hide the network name

Devices must type the name to join. This hides nothing from anyone who
looks, and some devices struggle with it. Expert note:
`ignore_broadcast_ssid`.

Default: off.

### Keep devices apart

Devices on this Wi-Fi can reach the internet but not each other. Good for
guests; it breaks casting to a TV. Expert note: client isolation
(`ap_isolate`).

Default: off.

### Survey the air now

Listen to the other Wi-Fi networks around, to pick a quieter channel. The
radio leaves its channel for a moment on each channel it listens to:
devices may pause, and a few drivers drop them. It runs only when you ask,
as a change of its own, with the Wi-Fi on, and only on a radio that can
listen while it is the access point. It is never stored. Expert note:
`iw dev <radio> scan ap-force`, then `iw dev <radio> scan dump` on the
next look.

Default: off (it is a one-time request).

### Channel goal

What Best channel aims for when it compares channels. **Speed** picks the
widest clean block, a radar channel too if it is clean. **Stability** picks
a narrow channel without radar, with the least overlap and busy air.
**Balanced** (the default) weighs both. Changing it moves nothing: it only
changes the recommendation. Expert note: the planner's objective; balanced
is the mean of the speed and stability weights.

### Check for a better channel

For a schedule. It reads again how busy each channel is (`iw dev <radio>
survey dump`, nobody's Wi-Fi pauses) and compares the channels for the
channel goal. When a better channel exists it stops with a note saying
which and why, told as news, not as a failure: the Schedules page shows
the line as "news" (not "did not run"), and every page shows the note
until you open the Schedules page. When the radio's rules cannot be read
(`iw phy`), that is a failure: the line "did not run". When none is better it only reads,
and nothing changes. It never moves the channel. Make the line while this
channel is the best (apply the recommendation first), for example
`channel-watch daily 06:00 wireless-network channel_check=on`. It is a
change of its own and never stored. Expert note: low impact; the plan's one
step runs `iw dev <radio> survey dump`.

Default: off (it is a one-time request).

### Guest Wi-Fi on

A second Wi-Fi name on the same radio for visitors, in the guest network
(the Guest network page), which reaches the internet and nothing else. It
is refused until the guest network's bridge exists and the guest wall is
loaded, so guests are walled in from their first moment, and on a radio
that cannot run two access points. Expert note: a second BSS, hostapd
`bss=<radio>-guest`, `bridge=br-guest`, and its own `bssid=`.

Default: off.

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

Default: WPA2 + WPA3 (`wpa2-wpa3`).

### Keep guests apart

Guests reach the internet but not each other's phones. On unless you
choose otherwise. Expert note: `ap_isolate=1` in the guest block.

Default: on.

### Tell devices about access points near

Under "Advanced details". A phone may ask which access points of this
network are near. With one access point the answer names only this one.
Expert note: 802.11k neighbour report, hostapd `rrm_neighbor_report=1`.

Default: off.

### Suggest a better access point

Under "Advanced details". The router may suggest to a phone that another
access point would serve it better. With one there is no other to suggest;
it does no harm. Expert note: 802.11v BSS transition management, hostapd
`bss_transition=1`.

Default: off.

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

Default: off.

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

Default: as the radio decides (`auto`).

### Country

Under "Advanced details". The two letters of the country the router is in
(ISO 3166-1 alpha-2: US, DE, JP), in either case; kept in capitals. Codes
left for private use (AA, QM to QZ, XA to XZ, ZZ) are refused. Each
country allows its own channels, power and radar waits; wick keeps no list
of them, the radio reports them once it follows the country. So change the
country on its own, keep it, and then choose a channel: a new country
together with a new channel is refused, because the new country's channels
are known only once the radio follows it. If the channel in use is not
allowed in the new country, the access point does not start, and without
Keep the old country comes back. The NetworkManager hotspot way cannot set
it (NetworkManager has no such setting). Expert note: hostapd
`country_code` with `ieee80211d=1`; the kernel's regulatory domain
(`iw reg get`).

Default: US (the board's adopted settings keep what its hostapd file says).

### Networks count from

Under "Advanced details", like every planner weight below. A network heard
this faintly or fainter counts for nothing when channels are compared.
Unit: dBm. Default -90, range -100 to -40. It must be below "Networks count
fully from".

### Networks count fully from

A network heard this loudly or louder counts fully; between the two levels
it counts in proportion. Unit: dBm. Default -60, range -90 to -20. Expert
note: around the -62 dBm energy-detect level of clear channel assessment.

### Points per network on the same channel

Points against a channel for each loud network whose main channel it is.
Unit: points. Default 10, range 0 to 100.

### Points per overlapping network

Points against a channel for each loud network that overlaps it without
sharing its main channel. Unit: points. Default 15, range 0 to 100.

### Points for air that is always busy

Points against a channel whose air was busy all the time the radio
listened; half busy is half of this. Unit: points. Default 40, range 0 to
200.

### Noise counts from

Noise at or below this level costs nothing. Unit: dBm. Default -95, range
-120 to -50.

### Points per dB of noise

Points for each dB of noise above "Noise counts from". Unit: points per dB.
Default 2, range 0 to 20.

### Points per dB of range lost

Points for each dB a channel reaches less far: the rules allow less power
there, or a wider block spreads the same power thinner (3 dB per
doubling). Unit: points per dB. Default 1, range 0 to 20.

### Points for the 2.4 GHz band

Points against every 2.4 GHz channel. Unit: points. Default 20, range 0 to
200.

### Speed: points won per doubling of width

With the speed goal, points taken off for each doubling of the width (40
MHz once, 80 twice, 160 three times); balanced gets half. Unit: points.
Default 15, range 0 to 100.

### Speed: points for a radar channel

With the speed goal, points against a channel shared with radar. Unit:
points. Default 5, range 0 to 200.

### Stability: points for a radar channel

With the stability goal, points against a channel shared with radar;
balanced takes the middle of the two. Unit: points. Default 30, range 0 to
200.

### Suggest a move from

A move is suggested only when it is at least this many points better than
the channel in use. Unit: points. Default 10, range 0 to 100.

### Same network on the other radio

The hostapd way only, under "Advanced details", for a router with two radios
(a 2.4 GHz and a 5 GHz one, like the Xiaomi Redmi AX6S). On: this network's
name, password and security are sent on the other radio too, from a hostapd
file of its own for that radio, with that radio's own abilities (a 2.4 GHz
radio gets no 802.11ac or 802.11ax lines when it has none) and a channel of
its own: channel 1 at 20 MHz on 2.4 GHz, channel 36 at 80 MHz on 5 GHz, changed
in the settings file (`way_settings`, `also`, with `channel` and `width`). The
other radio must be an access point already, and its channel, width and band
are checked against its own rules, each problem naming the radio. The guest
network and the power cap stay on the first radio. Switching the Wi-Fi off
stops both. Default: off. Turning this off leaves the other radio's access point as it is
(stop it yourself). Changing it is high impact. Expert note: a second
`hostapd@<interface>.service` and `/etc/hostapd/<interface>.conf`.

### Resist key reinstallation

The hostapd way only, under "Advanced details". On: the radio never resends
the messages that install keys, which protects devices that never got the
2017 fix for the KRACK attack. Most devices are fixed, and a few join less
reliably with it on, so it is off unless you choose it (as in OpenWrt).
Changing it is high impact. Expert note: hostapd
`wpa_disable_eapol_key_retries=1`.

Default: off.

### Most devices at once

The hostapd way's own number (below too). How many devices may be joined at
the same time; more are turned away.
Unit: devices. Default 32, range 1 to 2007. Expert note: hostapd
`max_num_sta`.

### Time between name announcements

How often the radio announces the network name. 100 is the usual value;
longer saves a little power but devices find the network more slowly. The
kernel takes at most 10000. Unit: time units (1.024 ms). Default 100, range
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

### The recommended move

The button under Best channel sends the band, channel and width fields,
filled with the recommendation, through the same check and plan as the
settings form: with hostapd the file is written with the new `channel=`,
`ht_capab` HT40 flag and centre lines, and the access point restarts (high
impact). Every device joins again on the new channel. Without Keep, or with
Undo, the old file comes back and the access point restarts on the old
channel.

### The schedule's check

"Check for a better channel" plans one low-impact step, "Read again how
busy each channel is (wlp3s0); nothing changes", running `iw dev wlp3s0
survey dump`, with nothing to undo; or, when a better channel exists,
nothing at all (its check stops with the note).

### Impact and what you will notice

Every step that changes the radio or its security is **high impact**: it can
cut off every Wi-Fi device, including yours, and an agent's plan with one
waits for you to approve it. One step only reads and is **low impact**:
the schedule's check for a better channel, which reads `iw dev <radio>
survey dump` again and is refused when mixed with any other change.

You will notice: Wi-Fi devices drop for about 5 s while the access point
restarts. If the name, password, security or hiding changed, devices must
join again with the new settings. On a radar channel, Wi-Fi is off for over
a minute while the radio listens.

## Safety notes

- **The join code is the password.** Anyone who sees the code on your
  screen, or a photo of it, can join. It is drawn only on this page for the
  logged-in owner. For visitors, show the guest network's code instead.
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
- **The channel planner never moves the channel.** It recommends; you apply
  the move as a plan, and Keep or Undo decide. A schedule can only say that
  a better channel exists. A 2.4 GHz 40 MHz channel may come up 20 MHz
  wide: hostapd listens first and narrows it when other networks are there
  (20/40 MHz coexistence).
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
  `dtim_period`; the automatic channel selection: `channel=acs_survey`,
  `acs_num_scans`, `acs_exclude_dfs`): https://w1.fi/cgit/hostap/plain/hostapd/hostapd.conf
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
- ETSI EN 301 893 (5 GHz RLAN), section 4.2.6 (DFS; a 10-minute channel
  availability check on 5600 to 5650 MHz); the kernel's regulatory
  database is where each country's rules live, read here only through what
  the radio reports (`iw reg get`, `iw phy`). ISO 3166-1 (two-letter
  country codes, and the ones left for private use).
- 47 CFR §15.407 (US rules for 5 GHz devices; (h) dynamic frequency
  selection, with the 60-second channel availability check):
  https://www.ecfr.gov/current/title-47/chapter-I/subchapter-A/part-15/subpart-E/section-15.407
- nmcli(1) and nm-settings-nmcli(5), NetworkManager 1.46
  (`802-11-wireless-security.pmf`, `802-11-wireless.ap-isolation`):
  https://networkmanager.dev/docs/api/latest/nm-settings-nmcli.html
- ZXing, "Barcode Contents", the Wi-Fi network config section (the
  `WIFI:T:WPA;S:...;P:...;H:true;;` text and its backslash escapes):
  https://github.com/zxing/zxing/wiki/Barcode-Contents; ISO/IEC 18004 (QR
  code).
- Wi-Fi Alliance, WPA3 Specification v3.1 and later, the Wi-Fi URI
  section (`R:`, the transition disable bitmap in hex: 1 WPA3-Personal, 2
  SAE-PK, 4 WPA3-Enterprise, 8 Enhanced Open).
- Linux `include/uapi/linux/nl80211.h` (`NL80211_FEATURE_SAE`,
  `NL80211_EXT_FEATURE_SAE_OFFLOAD_AP`) and iw's `info.c`, which prints
  them as "Device supports SAE with AUTHENTICATE command" and
  "SAE_OFFLOAD_AP".
- Vanhoef and Ronen, "Dragonblood: Analyzing the Dragonfly Handshake of
  WPA3 and EAP-pwd" (IEEE S&P 2020): https://wpa3.mathyvanhoef.com/
- Vanhoef, "Fragment and Forge: Breaking Wi-Fi Through Frame Aggregation
  and Fragmentation" (USENIX Security 2021): https://www.fragattacks.com/
- Vanhoef and Piessens, "Key Reinstallation Attacks" (ACM CCS 2017):
  https://www.krackattacks.com/
- The channel planner: IEEE 802.11-2020 clause 15 (DSSS: 2.4 GHz channels
  5 MHz apart, a 22 MHz wide signal), clause 17.3.10.6 (CCA: -82 dBm for a
  decodable OFDM PPDU, -62 dBm for any energy), the HT Operation and VHT
  Operation elements (a network's main channel, secondary channel offset,
  channel width and centre segments; 160 MHz as a width of 1 with a second
  centre 8 channels away), Annex E (the US channel sets; 160 MHz centres 50
  and 114); FCC KDB 905462 D02 (DFS: channel availability check 60 s,
  channel move time 10 s, non-occupancy period 30 minutes) with 47 CFR
  §15.407(h) (find publication 905462 in the FCC's Knowledge Database,
  https://apps.fcc.gov/oetcf/kdb/); ETSI EN 301 893 for the same rules in
  Europe.
- nl80211's channel survey (`NL80211_CMD_GET_SURVEY`: noise, channel time,
  busy, receive and transmit time) and iw's `survey dump`; iw's `scan.c`,
  which prints the HT and VHT operation elements read here; cfg80211's
  `IEEE80211_SCAN_RESULT_EXPIRE` (30 s), after which `scan dump` no longer
  lists a network: https://git.kernel.org/pub/scm/linux/kernel/git/jberg/iw.git
