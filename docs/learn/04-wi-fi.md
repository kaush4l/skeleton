# Lesson 4: Wi-Fi

You will learn: how Wi-Fi uses radio, what frequencies and channels are, why some
channels overlap, how 2.4 GHz and 5 GHz differ, why a wider channel is faster but
less steady, what radar channels are, how signal and noise are measured in dBm, and
how a Wi-Fi network is locked.

## The story

Think of the router as a lighthouse with a voice. About ten times every second it
calls out a name, "Wick, Wick, Wick", on an invisible radio wave. Phones nearby hear
the name and show it in their Wi-Fi list. If you pick it and say the right password,
the router lets you in, and your phone is part of the home network, as if it were
plugged in with a cable.

Now think of a school playground. Everybody talks at once. If two groups stand close
together and talk at the same pitch, they drown each other out. If one group talks
in a high voice and the other in a low voice, both can be heard. Radio is the same.
Each radio talks at one **frequency**, its pitch, and the air is cut into slices
called **channels**, so different networks can talk side by side.

But the slices are not neat. On the older Wi-Fi band, each network's voice is much
wider than the step between two channel numbers, so neighbouring channels bump into
each other. Only three channels there are far enough apart never to bump: 1, 6 and
11. On the newer band the channels sit side by side without touching, and there are
many more of them.

A network can also take a wider slice: two, or four, channels at once. A wider slice
carries more at the same time, like a wider road. But it takes more of the
playground, so it is more likely to bump into someone, and when it does, more of it
is spoiled.

Some slices are also used by weather radar and airport radar. On those, the router
must keep quiet and listen for a whole minute before it may speak, and must move
away at once if it hears radar.

## The real words

- **Radio waves** are waves of electricity and magnetism that travel through the
  air. Their **frequency** is how many times they wave each second, in hertz (Hz):
  1 GHz (gigahertz) is a thousand million waves a second, 1 MHz (megahertz) a
  million.
- Wi-Fi at home uses two **bands** (ranges of frequencies): **2.4 GHz** (2400 to
  2483.5 MHz) and **5 GHz** (about 5150 to 5850 MHz).
- A **channel** is a numbered slice of a band. Its number gives its centre
  frequency: on 2.4 GHz, centre = 2407 + 5 x number MHz (channel 1 is 2412 MHz,
  channel 6 is 2437, channel 11 is 2462); on 5 GHz, centre = 5000 + 5 x number MHz
  (channel 36 is 5180 MHz, channel 149 is 5745, channel 165 is 5825).
- **Channel width** is how wide the slice is: 20, 40 or 80 MHz here.
- The **wireless network** (expert: **Wi-Fi access point**, IEEE 802.11) is the
  router's own Wi-Fi. Devices that join it are **stations**. The network's name is
  the **SSID** (1 to 32 bytes).
- The name call is the **beacon**. wick's default is one every 100 time units of
  1.024 ms, so 102.4 ms: just under ten a second.
- A **radar channel** (expert: **DFS channel**, dynamic frequency selection, IEEE
  802.11h) is a 5 GHz channel shared with radar: channels 52 to 144.
- **Signal strength** is how loud a radio sounds when it arrives, in **dBm**.
  **Noise** is the hiss of everything else in the air. The gap between them is the
  **signal-to-noise ratio** (SNR).
- **Transmit power** (expert: **tx power**) is how loud the router's radio sends.
- A **survey** (expert: **site survey**, AP scan) is the router listening to the
  other networks around, so you can pick a quieter channel.
- **WPA2** and **WPA3** are the locks on a Wi-Fi network (expert: WPA2-PSK and
  WPA3-SAE).

## A picture: why channels 1, 6 and 11

Each 2.4 GHz channel is 5 MHz from the next, but a Wi-Fi voice is 20 MHz wide. Here
each `=` is 1 MHz, and `|` in a bar is its centre:

```text
MHz     2400      2410      2420      2430      2440      2450      2460      2470
        |         |         |         |         |         |         |         |
ch 1      [=========|=========]
ch 3                [=========|=========]
ch 6                               [=========|=========]
ch 11                                                       [=========|=========]
```

Channel 3 sits on top of both 1 and 6. Channels 1, 6 and 11 do not touch at all. A
neighbour on channel 3 spoils two clean channels at once.

On 5 GHz the channel numbers go up in steps of 4, and 4 steps of 5 MHz are 20 MHz:
every 20 MHz channel sits right beside the next, with no overlap. Wider channels
take fixed blocks:

```text
20 MHz:  36 40 44 48 | 52 56 60 64 | 100 ... 112 | 116 ... 128 | 132 ... 144 | 149 153 157 161 | 165
80 MHz:  [  36-48   ] [  52-64    ] [ 100-112   ] [ 116-128   ] [ 132-144   ] [    149-161    ]   alone
                      <------------- radar channels: 52 to 144 ------------->
```

Channel 165 has no partner in the US list, so it can only ever be 20 MHz wide.

## How it really works

**2.4 GHz or 5 GHz.** 2.4 GHz reaches further through walls, but it has only three
clean channels and it is busy: neighbours' Wi-Fi, Bluetooth and even microwave ovens
use it. 5 GHz is faster and has many more channels, but its waves fade sooner
through walls. On 2.4 GHz wick allows 20 or 40 MHz; 80 MHz exists only on 5 GHz.

**Width, speed and stability.** A 40 MHz channel joins two 20 MHz channels, an
80 MHz channel four. Twice as wide carries about twice as much at once. But a wide
channel has more chances to overlap a neighbour, and the radio must share time with
everyone on any part of it. In a crowded place, a narrow channel nobody else uses
can be faster in practice than a wide one everybody uses. 20 MHz is the most
compatible and steadiest; 80 MHz is the fastest when the air is quiet.

**Radar channels.** Before using a channel from 52 to 144, the radio must listen for
at least 60 seconds (the channel availability check) and must leave if radar
appears. Only some radios can do that while they run a network, and the radio says
so itself (`iw phy`, "radar detect widths"). wick refuses a radar channel unless the
radio can listen for radar at the chosen width.

**Signal and noise in dBm.** dBm counts power compared with one milliwatt (mW):
0 dBm is 1 mW, and every 10 dBm more is ten times as much. So 10 dBm is 10 mW,
20 dBm is 100 mW, 30 dBm is 1000 mW (one watt). Every 3 dBm is about double.
Signals that arrive are tiny, so they are negative numbers: -40 dBm is 0.0001 mW,
-50 dBm ten times weaker again. **Closer to zero is stronger.** wick calls a signal
**strong** from -60 dBm up and **weak** below -70 dBm (you can change both). The
noise in the air is far weaker still, often around -90 dBm or lower: a survey
recorded on the board on 2026-12-01 heard -111 dBm of noise on channel 149. A phone
heard at -60 dBm with noise at -95 dBm has an SNR of 35 dB; the bigger that gap, the
faster and steadier the link. wick shows both: the signal of each network it hears,
and the noise and how busy the air is on each channel (the radio's own survey).

**Transmit power.** The board's radio sends at 15 dBm (about 32 mW). The law sets a
limit per channel, and the radio knows it: on this radio 24 dBm on channels 36 to
144, 30 dBm on 149 to 165 and on 2.4 GHz. wick can cap the power lower, never above
the limit. Lower reaches less far: fewer neighbours hear you, and far devices may
lose the Wi-Fi.

**The locks.** WPA2 mixes your password into a pre-shared key; someone who records a
device joining can try guesses at home, as fast as their computer goes. WPA3 uses
SAE ("Simultaneous Authentication of Equals", a "dragonfly" key exchange), where
every guess needs a new try against the real router, so a recording does not help.
WPA3 also protects the messages that throw devices off the network (protected
management frames, 802.11w). **WPA2 + WPA3** lets old devices still join, but a
nearby attacker can make a device fall back to WPA2. **WPA3 only** closes that door
and tells devices never to fall back for this network. The password must be 8 to 63
characters.

**More on the same radio.** One radio can call out a second name: **guest Wi-Fi**
(expert: a second BSS, guest SSID), which puts visitors in the guest network (see
[lesson 10](10-the-firewall.md)). Phones moving between two access points of one
network can be helped: 802.11k tells a phone which access points are near, 802.11v
suggests a better one, and **fast handover** (802.11r) lets it move without logging
in again. With **Enterprise** security each person logs in with their own name, and
the router asks a **RADIUS server** (port 1812) whether to let them in; a **second
RADIUS server** is asked when the first does not answer, and **accounting** (port
1813) tells the servers who joined and how much they sent.

## Try it in the lab

Open <http://127.0.0.1:8199/c/wireless-network>.

1. **On the air now** shows: network name `Wick`, channel `149 (5745 MHz)`, width
   `80 MHz`, devices joined `1`, radio `wlp3s0`, sending power `15 dBm`. Check the
   formula: 5000 + 5 x 149 = 5745.
   <!-- lab: wireless-network -->
2. **The air around** lists what the radio heard in its last survey: `Hotel-Guest`
   on 36 to 40 at -63 dBm, `Hotel-Staff` on 40 at -64 dBm, a hidden network on 36
   at -81 dBm, `Cafe` on 52 at -85 dBm, and `Hotel-Guest` again on 149, this
   network's own channel, at -78 dBm. Now read the **Best channel** card just above
   it: "Stay on channel 149 at 80 MHz: it is the best this radio may use for a
   balance of speed and stability." Its table gives every channel points against
   it; fewer is better. Why does 149 win, when another network shares it? Read its
   row: that neighbour is faint (-78 dBm), the air is busy only 2.6 % of the time,
   the noise is -111 dBm, and there is no radar check. The 36-48 block has two loud
   neighbours (-63 and -64 dBm), and channels 52 to 144 are radar channels: the
   radar column says the radio must listen for 60 s before it sends.
   <!-- lab: wireless-network -->
3. In the form, set **Survey the air now** to on and press **Check and show the
   plan**. The plan runs `iw dev wlp3s0 scan ap-force`, and "you will notice" warns
   that devices may pause while the radio leaves its channel to listen.
   <!-- lab: wireless-network | survey=on -->
4. Go back, set **Channel** to `36` and check the plan. **What changes** shows the
   channel going from 149 to 36, and in the file `/etc/hostapd/wlp3s0.conf` the
   centre of the 80 MHz block moving from 155 to 42
   (`vht_oper_centr_freq_seg0_idx=42`). The step is **high impact**: "Wi-Fi devices
   drop for about 5 s while the access point restarts."
   <!-- lab: wireless-network | channel=36 -->
5. Try channel `52`. The plan adds: "Channel 52 is shared with radar: the radio
   listens for 60 s before it sends, so the Wi-Fi is off for that long." In some
   countries a few channels (120 to 128 in Europe) wait ten minutes; the radio's
   own list says so, and the plan then names 10 minutes (600 s).
   <!-- lab: wireless-network | channel=52 -->
6. Try channel `165` with width `80 MHz`. Nothing is planned: "Channel 165 has no
   neighbour to pair with; it can only be 20 MHz wide."
   <!-- lab: wireless-network | channel=165 | width=80 -->
7. Try band `2.4 GHz`, channel `6`, width `80 MHz`: "80 MHz only exists on 5 GHz;
   use 20 or 40 MHz on 2.4 GHz." With `20 MHz`, the file gets `hw_mode=g` and
   `channel=6`. With channel `9` and `40 MHz`, the file says `[HT40-]`: the partner
   channel is *below* (5): wick pairs channels from 8 up with the one below, so a pair
   never needs 12 or 13, which the US does not allow. (Lines taken out of a
   file that holds the password show as `(hidden)`: the router plays safe.)
   <!-- lab: wireless-network | band=2.4 | channel=6 | width=80 -->
8. Under **Advanced details**, set **Transmit power** to 10 dBm: the plan runs
   `iw phy phy0 set txpower limit 1000` (the number is in hundredths of a dBm). Now
   choose channel 36 with 25 dBm: "On channel 36 this radio may send at most 24 dBm
   (iw phy); choose that or less."
   <!-- lab: wireless-network | channel=36 | transmit_power=25 -->
9. Open <http://127.0.0.1:8199/c/devices>. The phone `pixel-9` shows **strong**
   `-46 dBm`. On the **Uplink** page, the hotel's Wi-Fi is heard at `-63 dBm`.
   <!-- lab: devices -->
   <!-- lab: uplink -->
10. Back on the Wi-Fi page, read **Not here**: no list of allowed hardware addresses
   (a MAC address is easy to copy), no one-button pairing (WPS: about 11,000 guesses
   find its PIN), no mesh (this radio cannot do it).
    <!-- lab: wireless-network -->

## Look at the code

The channel rules are named numbers at the top of
[`packages/router/src/jobs/wireless_network/mod.rs`](../../packages/router/src/jobs/wireless_network/mod.rs):

```rust
/// The 2.4 GHz channels wick offers (IEEE 802.11-2020 Annex E: 5 MHz
/// apart from 2412 MHz). Channel 14 (2484 MHz, Japan, 802.11b only) is
/// not offered.
pub const CHANNELS_2_4: std::ops::RangeInclusive<u32> = 1..=13;

/// The 2.4 GHz channels wick allows when the radio's rules cannot be read:
/// 1 to 11 are allowed in every country; 12 and 13 are not (the US and
/// Canada, for one, refuse them).
pub const CHANNELS_2_4_EVERYWHERE: std::ops::RangeInclusive<u32> = 1..=11;
```

- `const` means a value that never changes. `1..=13` is "1 to 13, both included".
- These are the channels that *exist*. Which of them a country allows is not
  written in wick at all: the radio says it, channel by channel, for the country
  it is set to (`iw phy`), and a channel that country does not allow is refused
  with a sentence that names the country. On the board (set to the US), 12 and 13
  are refused; on a radio set to Germany they are allowed.
- The `///` lines are comments for people: they say where the numbers come from.

The same file knows the 80 MHz blocks and the lonely channel:

```rust
/// The one 5 GHz channel with no neighbour to pair with in the US list.
pub const LONE_CHANNEL: u32 = 165;

/// How long a radio listens on a radar channel before sending (DFS channel
/// availability check, at least 60 s in ETSI EN 301 893 and FCC rules),
/// when its list does not say (`DFS CAC time`). Some countries ask for
/// ten minutes on some channels; the radio's list says so where it does.
pub const RADAR_LISTEN_SECONDS: u32 = 60;

/// The first channel of each 80 MHz block of four 20 MHz channels (US).
pub const BLOCKS_80: &[u32] = &[36, 52, 100, 116, 132, 149];
```

And it turns dBm into milliwatts for the transmit power menu, exactly as the story
says, "10 to the power of (dBm / 10)":

```rust
/// 1 to 30 dBm in milliwatts, rounded: 10 to the power of (dBm / 10).
const MILLIWATTS: [u32; 30] =
    [1, 2, 2, 3, 3, 4, 5, 6, 8, 10, 13, 16, 20, 25, 32, 40, 50, 63, 79, 100, 126, 158, 200, 251, 316, 398, 501, 631, 794, 1000];
```

Count along: the 10th number is 10 (10 dBm = 10 mW), the 15th is 32 (the board's
15 dBm), the 20th is 100, the 30th is 1000 (one watt). A test in the same file
checks every number against the formula.

The words "strong", "ok" and "weak" come from
[`packages/router/src/jobs/devices/mod.rs`](../../packages/router/src/jobs/devices/mod.rs):

```rust
pub fn signal_word(dbm: i32, s: &Settings) -> (&'static str, Status) {
    let dbm = i64::from(dbm);
    if dbm >= s.tuning.get(&STRONG_SIGNAL) {
        ("strong", Status::Ok)
    } else if dbm < s.tuning.get(&WEAK_SIGNAL) {
        ("weak", Status::Warning)
    } else {
        ("ok", Status::Neutral)
    }
}
```

`if`, `else if` and `else` choose one of three answers. `>=` means "at least": a
signal at or above the strong cut-off (-60 unless changed) is strong. `<` means
"below": under the weak cut-off (-70) it is weak. Anything between is "ok".

## What wick cannot do

- It keeps no list of countries: it plans with the rules of the country the radio
  follows (`iw reg get` says `country US: DFS-FCC` on the board). A new country
  is chosen on its own (Advanced details, "Country"); its channels show once the
  radio follows it.
- It offers 20, 40 and 80 MHz, not 160 MHz, and only 2.4 and 5 GHz, not 6 GHz.
- For every channel but its own, the noise and how busy the air is come from the
  last time the radio listened there, not from this moment.
- With NetworkManager's hotspot (the other way of running the radio) it cannot set
  the width, mix WPA2 with WPA3, run a guest Wi-Fi or a survey.

## Quiz

1. What is the centre frequency of 5 GHz channel 44?
2. A neighbour's network is on 2.4 GHz channel 4. Which of channels 1, 6 and 11
   does it bump into?
3. One phone shows -52 dBm, another -75 dBm. Which is stronger, and what word does
   wick give each (with the usual cut-offs)?
4. Why does choosing channel 100 take the Wi-Fi away for over a minute?
5. Why is WPA3 safer than WPA2 against someone who records a phone joining?

## For grown-ups

- Channel numbering and starting frequencies (2407 MHz for 2.4 GHz, 5000 MHz for
  5 GHz, centre = start + 5 x n): IEEE Std 802.11-2020 (now 802.11-2024), Annex E
  (operating classes). HT40 secondary channel above or below: the HT40+/- flag;
  80 MHz centre index (`vht_oper_centr_freq_seg0_idx`), clause 21 (VHT).
- DFS: IEEE 802.11h; US: 47 CFR section 15.407(h)(2) (channel availability check at
  least 60 s); EU: ETSI EN 301 893 (10 minutes on 5600 to 5650 MHz).
- WPA3-SAE: IEEE 802.11-2020 section 12.4; Dragonfly: RFC 7664; downgrade attacks on
  transition mode: Vanhoef and Ronen, "Dragonblood", IEEE S&P 2020; KRACK: Vanhoef and
  Piessens, ACM CCS 2017. Protected management frames: IEEE 802.11w (in 802.11-2020).
- Roaming: 802.11k (neighbour reports), 802.11v (BSS transition management),
  802.11r (fast BSS transition, 802.11-2020 clause 13).
- Enterprise: RADIUS, RFC 2865 section 3 (port 1812, shared secret of at least 16
  octets preferred); accounting, RFC 2866 (port 1813); EAP over RADIUS, RFC 3579.
- dBm: 10 x log10(P / 1 mW). The `iw` power unit mBm is hundredths of a dBm.
- The chapter: `docs/manual/wireless-network.md`; the research notes:
  `docs/research/networking-sources.md`, section 2.

## Answers

1. 5000 + 5 x 44 = 5220 MHz.
2. Channel 4 is centred on 2427 MHz and spans 2417 to 2437. Channel 1 spans 2402 to
   2422 and channel 6 spans 2427 to 2447, so it bumps into both 1 and 6. Channel 11
   (2452 to 2472) is clear.
3. -52 dBm is stronger (closer to zero). It is "strong" (at or above -60); -75 dBm is
   "weak" (below -70).
4. Channel 100 is a radar channel: the radio must listen for at least 60 seconds
   before it may send, so it is silent during that time.
5. With WPA2, a recording lets them try password guesses on their own computer as
   fast as they like. With WPA3 (SAE) every guess needs a new try against the real
   router, so a recording is no help.
