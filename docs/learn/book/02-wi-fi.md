# Wi-Fi: networks made of radio

Wi-Fi does the same job as an Ethernet cable, carrying frames between devices, but through shared air instead of a private wire. That one difference explains almost everything odd about it: why speeds on the box are never the speeds you see, why a neighbour's network slows yours, and why one old phone can make the whole house slower. This chapter builds the picture from radio waves up to the numbers a router shows.

## The standards and their names

Wi-Fi is the family of **IEEE 802.11** standards. Each new generation added faster ways to encode bits and wider channels. In 2018 the Wi-Fi Alliance gave the generations simple numbers:

| Standard | Name | Year | Bands | Widest channel | Top rate on paper |
|---|---|---|---|---|---|
| 802.11b | (none) | 1999 | 2.4 GHz | 22 MHz | 11 Mbit/s |
| 802.11a | (none) | 1999 | 5 GHz | 20 MHz | 54 Mbit/s |
| 802.11g | (none) | 2003 | 2.4 GHz | 20 MHz | 54 Mbit/s |
| 802.11n | Wi-Fi 4 | 2009 | 2.4 and 5 GHz | 40 MHz | 600 Mbit/s |
| 802.11ac | Wi-Fi 5 | 2013 | 5 GHz | 160 MHz | 6.9 Gbit/s |
| 802.11ax | Wi-Fi 6 / 6E | 2019 / 2020 | 2.4, 5 (and 6 for 6E) GHz | 160 MHz | 9.6 Gbit/s |
| 802.11be | Wi-Fi 7 | 2024 | 2.4, 5 and 6 GHz | 320 MHz | about 46 Gbit/s |

The top rates assume eight spatial streams and the widest channel, which no phone has. A real phone usually has two streams. A good Wi-Fi 6 phone on an 80 MHz channel links at 1201 Mbit/s and typically moves 500 to 800 Mbit/s of real data close to the router; through two walls, a few hundred. The difference between the link rate and real throughput is overhead: acknowledgements, waiting for a quiet moment, and retries.

::: quiz
? What is Wi-Fi 6E?
- Wi-Fi 6 with a stronger password
+ 802.11ax extended into the 6 GHz band
- The same as Wi-Fi 7
= Wi-Fi 6E is 802.11ax operating in the 6 GHz band.
? Why is the speed on the box rarely seen in practice?
+ It assumes many spatial streams, the widest channel and perfect signal
- Routers are throttled by law
- Speeds are measured in bytes, not bits
= Box figures are theoretical maximums for configurations few devices have.
:::

## Bands and channels

Wi-Fi uses three slices of radio spectrum. **2.4 GHz** travels far and goes through walls well but is narrow and crowded, shared with Bluetooth and microwave ovens. **5 GHz** has much more room and is faster but reaches less far. **6 GHz**, opened for Wi-Fi 6E and 7 (in the US since 2020, 5925 to 7125 MHz; less in many other countries), is clean and wide but has the shortest reach.

Each band is cut into **channels**. In 2.4 GHz, channel centres are only 5 MHz apart while a transmission is about 20 MHz wide, so neighbouring channels overlap. Only three channels in most of the world do not overlap each other: **1, 6 and 11**.

```svg
<svg class="diagram" viewBox="0 0 640 200" role="img" aria-label="2.4 GHz channels 1, 6 and 11 do not overlap; channel 3 overlaps both 1 and 6">
<line class="dg-muted" x1="30" y1="150" x2="610" y2="150" stroke-width="1"/>
<path class="dg-ok" d="M60 150 Q120 40 180 150" fill="none" stroke-width="2"/>
<path class="dg-ok" d="M260 150 Q320 40 380 150" fill="none" stroke-width="2"/>
<path class="dg-ok" d="M460 150 Q520 40 580 150" fill="none" stroke-width="2"/>
<path class="dg-bad" d="M140 150 Q200 60 260 150" fill="none" stroke-width="2" stroke-dasharray="5 4"/>
<text class="dg-text" x="120" y="172" text-anchor="middle" font-size="13">1</text>
<text class="dg-text" x="200" y="172" text-anchor="middle" font-size="13">3</text>
<text class="dg-text" x="320" y="172" text-anchor="middle" font-size="13">6</text>
<text class="dg-text" x="520" y="172" text-anchor="middle" font-size="13">11</text>
<text class="dg-small" x="320" y="192" text-anchor="middle" font-size="12">2412 MHz (ch 1) to 2462 MHz (ch 11), 5 MHz apart</text>
<text class="dg-small" x="200" y="56" text-anchor="middle" font-size="12">overlaps 1 and 6</text>
</svg>
```

Two networks on the same channel take polite turns: each listens before it speaks (**CSMA/CA**, carrier sense with collision avoidance). Two networks on partly overlapping channels cannot properly hear each other's frames, so they talk over each other and both suffer. That is why "same channel" is better than "nearly the same channel".

### Channel width

Wider channels carry more at once. 20 MHz is the base unit; 802.11n bonds two into 40 MHz, 802.11ac adds 80 and 160 MHz, and 802.11be adds 320 MHz in 6 GHz. Doubling the width roughly doubles the rate, but it also takes up twice the spectrum, collects twice the noise, and is more likely to overlap a neighbour. In 2.4 GHz, 20 MHz is the only polite choice; in 5 GHz, 80 MHz is a common balance.

### DFS: sharing with radar

Many 5 GHz channels (in the US, 52 to 144) are shared with weather and airport radar. An access point may use them only with **DFS** (dynamic frequency selection): before transmitting it must listen for radar, usually for 60 seconds (longer on some weather-radar channels in Europe), and if it hears radar later it must leave the channel. DFS channels are often empty and fast, but a radar hit causes a sudden move and a short outage.

::: quiz
? Which 2.4 GHz channels do not overlap each other?
- 1, 2 and 3
+ 1, 6 and 11
- 1, 7 and 13
= Centres are 5 MHz apart and signals about 20 MHz wide, so only 1, 6 and 11 stay clear.
? What must an access point do before using a DFS channel?
+ Listen for radar first
- Ask the neighbours
- Double its power
= DFS requires a channel availability check for radar before transmitting.
:::

## Signal, noise and modulation

Wi-Fi signal strength is measured in **dBm**, decibels relative to one milliwatt. The numbers are negative because received signals are tiny: -30 dBm is very strong (next to the router), -50 dBm excellent, -67 dBm good enough for video calls, -75 dBm weak, -85 dBm barely usable. Every 3 dB is a factor of two in power, every 10 dB a factor of ten.

Radios also hear background hiss, the **noise floor**, typically around -90 to -95 dBm. What matters is how far the signal stands above it: the **SNR** (signal-to-noise ratio), in dB. A signal of -60 dBm over a -92 dBm floor has an SNR of 32 dB.

### Packing bits into waves

A radio sends bits by changing a wave's phase and amplitude. **QAM** (quadrature amplitude modulation) picks one of many points on a grid for each symbol: 16-QAM carries 4 bits per symbol, 64-QAM 6, 256-QAM (Wi-Fi 5) 8, 1024-QAM (Wi-Fi 6) 10 and 4096-QAM (Wi-Fi 7) 12. More points means more bits, but the points sit closer together, so it needs a cleaner signal. 1024-QAM needs an SNR above roughly 35 dB; the simplest schemes work near 5 dB.

Each combination of modulation and error-correction coding rate is an **MCS** (modulation and coding scheme) index. The two radios constantly pick the fastest MCS the link can sustain, and step down as you walk away. That is why speed falls smoothly with distance instead of cutting out.

### Spatial streams and MIMO

With several antennas, a radio can send different data on each at the same time and the receiver can tell them apart from the way they bounce around a room. That is **MIMO** (multiple input, multiple output), and each independent path is a **spatial stream**. Two streams double the rate. **MU-MIMO** lets an access point send to several devices at once, and Wi-Fi 6's **OFDMA** splits one channel into small resource units so several devices share one transmission.

::: quiz
? Which signal is stronger: -45 dBm or -70 dBm?
+ -45 dBm
- -70 dBm
- They are equal
= Closer to zero is stronger; -45 dBm is about 300 times more power than -70 dBm.
? Why does 1024-QAM need a better signal than 64-QAM?
+ Its points are closer together, so noise confuses them more easily
- It uses a different band
- It needs more antennas
= Denser constellations carry more bits per symbol but tolerate less noise.
:::

## Access points, stations and airtime

::: concept wireless-network

A Wi-Fi network has an **access point** (AP), which is the router's radio here, and **stations**, the phones and laptops that join it. The AP announces itself in **beacons**, about ten times a second, carrying the network's name, the **SSID**, up to 32 bytes. Each radio's own hardware address is its **BSSID**; one AP can send several SSIDs (for example home and guest), each with its own BSSID. When you join, your device authenticates and associates, then proves it knows the password. How the password is checked, WPA2 and WPA3, is the subject of [Wi-Fi security](/learn/wi-fi-security).

### Why the slowest device costs everyone

The air in one channel carries one transmission at a time, so what is shared is not bandwidth but **airtime**. A device far away at a slow MCS needs many times longer to send the same megabyte than a device near the router. While it sends, everyone waits. One old 802.11g laptop linked at 6 Mbit/s can drag a whole network down. **Airtime fairness** is the idea of giving each station an equal share of time instead of an equal number of packets, so a slow device only slows itself.

### Roaming

Your device, not the router, decides when to move to another access point, usually when the signal drops below some threshold. Standards help it decide: **802.11k** lets the AP share a list of neighbouring APs, **802.11v** lets it suggest a better one, and **802.11r** (fast BSS transition) makes the hand-over quick enough for a call.

### How this router does it

The Wireless network page (Wi-Fi access point) shows the radio's band, channel, width and country, and every station with its signal in dBm, its link rate, how long it has been joined and what it sent and received. It can scan neighbouring networks and score each channel the radio may use, against what you want: speed (a wide, empty channel) or stability (narrow, no radar, nobody overlapping), or a balance. It never moves by itself; it proposes a plan, and you apply and keep it. The radio's own rules for your country decide which channels are offered.

::: try
Open /c/wireless-network and find the station with the weakest signal. Compare its link rate with the strongest one. Then look at the "Signal" tile on /live.
:::

::: quiz
? What is the difference between an SSID and a BSSID?
+ The SSID is the network name; the BSSID is the radio's hardware address for it
- They are the same thing
- The BSSID is the password
= Several BSSIDs can share one SSID, for example two access points in one home.
? Why does one far-away device slow the others?
- It uses more electricity
+ It takes longer to send each frame, using up shared airtime
- It changes the channel
= Airtime is shared; slow transmissions occupy the channel longer.
? Who decides when a phone roams to another access point?
+ Mostly the phone
- Only the router
- The internet company
= Clients make the roaming decision; 802.11k/v/r only help them.
:::

## Check yourself

::: quiz
? Which band reaches furthest through walls?
+ 2.4 GHz
- 5 GHz
- 6 GHz
= Lower frequencies lose less energy through walls.
? A signal is -62 dBm and the noise floor -92 dBm. What is the SNR?
- 154 dB
+ 30 dB
- -30 dB
= SNR is the difference: -62 minus -92 is 30 dB.
? Why is 320 MHz width only offered in 6 GHz?
+ Only the 6 GHz band has enough contiguous spectrum
- 320 MHz is illegal elsewhere for safety
- Older devices would break
= Wi-Fi 7's 320 MHz channels fit only in the wide 6 GHz band.
:::
