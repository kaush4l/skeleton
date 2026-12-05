# Wi-Fi security: WPA2 and WPA3

A cable stays inside your walls; a radio signal does not. Anyone sitting in the street can hear every frame your Wi-Fi sends. Wi-Fi security is the set of rules that decides who may join, and that scrambles what is said so that a listener hears only noise. This chapter walks from the open café network to WPA3, explains why the old ways broke, and shows how to choose a password that survives a determined guesser.

## Open, WEP and why the first lock broke

An **open network** has no lock at all. Anyone may join, and every frame travels in the clear: a listener with an ordinary laptop can read any page that is not itself protected by TLS. Café and airport networks are often open, which is why the browser's padlock matters so much there.

The first lock was **WEP** (Wired Equivalent Privacy), part of the original IEEE 802.11 standard of 1997. It mixed a shared key with a 24-bit counter (the **initialisation vector**, IV) and fed both to the RC4 cipher. Twenty-four bits give only about 16.7 million values, so on a busy network they repeat within hours, and in 2001 researchers showed that some IVs leak bits of the key itself. With a few tens of thousands of captured frames, the key can be computed in minutes. WEP also checked integrity with a CRC, which an attacker can patch to match a forged frame. WEP is broken beyond repair; a modern router should refuse to offer it, and this one does.

::: quiz
? Why does WEP's 24-bit initialisation vector cause trouble?
- It makes the key too long to type
+ It repeats quickly on a busy network, and repeated or weak values leak the key
- It stops older phones from joining
= 2 to the power 24 is about 16.7 million; a busy network uses them up fast, and RC4 with related keys leaks key bits.
? What does an open network protect?
- Everything except passwords
+ Nothing: every frame can be read by anyone in range
- Only the network name
= Open means no encryption at the Wi-Fi layer. Only TLS inside the traffic keeps it private.
:::

## WPA2-Personal: one shared secret and a four-way handshake

**WPA2** is the Wi-Fi Alliance's name for IEEE 802.11i (2004). It encrypts with **CCMP**, which is AES with a 128-bit key in counter mode plus a message check, so a changed frame is detected and dropped.

In the home version (**WPA2-Personal**, also called **PSK**, pre-shared key) everyone types the same passphrase of 8 to 63 characters. Both sides turn it into a 256-bit **pairwise master key** (PMK) with PBKDF2: HMAC-SHA1 repeated 4,096 times, salted with the network name (**SSID**). The PMK is never sent. Instead, when a device joins, the router and the device run the **four-way handshake**: each sends a fresh random number (the **ANonce** and **SNonce**), and both mix the PMK, the two numbers and the two hardware addresses into a per-session key (the **PTK**). Messages 2 to 4 carry a check value computed with that key, proving each side knew the passphrase. Message 3 also delivers the **group key** used for broadcasts.

### The weakness: offline guessing

Everything an attacker needs to test a guess is in those four frames: the nonces, the addresses, the SSID and a check value. So an attacker records one handshake (or forces a device to rejoin by spoofing a "disconnect" frame), goes home, and tries passphrases on a graphics card as fast as it can compute PBKDF2. The router never sees a single attempt. A short or common passphrase falls in hours; a long random one does not fall at all. And because every device shares the same PMK, anyone who knows the passphrase and captured your handshake can decrypt your traffic too: there is no **forward secrecy**.

```svg
<svg class="diagram" viewBox="0 0 640 260" role="img" aria-label="WPA2 four-way handshake between device and router, with an eavesdropper recording all four messages for offline guessing">
<defs><marker id="a-wpa2" viewBox="0 0 10 10" refX="9" refY="5" markerWidth="7" markerHeight="7" orient="auto"><path d="M0 0L10 5L0 10z" class="dg-fill"/></marker></defs>
<rect class="dg-box" x="20" y="20" width="130" height="40" rx="6"/>
<text class="dg-text" x="85" y="45" text-anchor="middle" font-size="14">Router</text>
<rect class="dg-box" x="370" y="20" width="130" height="40" rx="6"/>
<text class="dg-text" x="435" y="45" text-anchor="middle" font-size="14">Device</text>
<line class="dg-muted" x1="85" y1="60" x2="85" y2="240" stroke-width="1"/>
<line class="dg-muted" x1="435" y1="60" x2="435" y2="240" stroke-width="1"/>
<line class="dg-accent" x1="85" y1="85" x2="433" y2="85" stroke-width="2" marker-end="url(#a-wpa2)"/>
<text class="dg-small" x="260" y="80" text-anchor="middle" font-size="12">1: ANonce</text>
<line class="dg-accent" x1="435" y1="125" x2="87" y2="125" stroke-width="2" marker-end="url(#a-wpa2)"/>
<text class="dg-small" x="260" y="120" text-anchor="middle" font-size="12">2: SNonce + check value</text>
<line class="dg-accent" x1="85" y1="165" x2="433" y2="165" stroke-width="2" marker-end="url(#a-wpa2)"/>
<text class="dg-small" x="260" y="160" text-anchor="middle" font-size="12">3: group key (sealed) + check</text>
<line class="dg-accent" x1="435" y1="205" x2="87" y2="205" stroke-width="2" marker-end="url(#a-wpa2)"/>
<text class="dg-small" x="260" y="200" text-anchor="middle" font-size="12">4: done + check</text>
<rect class="dg-box" x="520" y="110" width="110" height="70" rx="6"/>
<text class="dg-text" x="575" y="135" text-anchor="middle" font-size="13">Listener</text>
<text class="dg-small" x="575" y="155" text-anchor="middle" font-size="12">records all 4,</text>
<text class="dg-small" x="575" y="170" text-anchor="middle" font-size="12">guesses offline</text>
<line class="dg-bad" x1="505" y1="145" x2="519" y2="145" stroke-width="2" stroke-dasharray="4 3"/>
</svg>
```

::: quiz
? In WPA2-Personal, what does an attacker need in order to test passphrase guesses?
- A live connection to the router for every guess
+ One recorded four-way handshake
- The router's admin password
= The handshake holds everything needed to check a guess, so guessing happens offline at full speed.
? What is salted into the WPA2 pairwise master key?
- The device's IP address
+ The network name (SSID)
- The current time
= PBKDF2 uses the SSID as salt, which is why precomputed tables only work for common network names.
:::

## WPA3-Personal: SAE and the dragonfly exchange

**WPA3** (Wi-Fi Alliance, 2018) replaces the PSK step with **SAE**, Simultaneous Authentication of Equals, defined in IEEE 802.11-2020 and built on the **dragonfly** key exchange (described in RFC 7664). Both sides turn the password into a point on an elliptic curve, then each picks fresh random secrets and exchanges a "commit" and a "confirm" message. Out of that comes a new PMK that depends on both sides' random secrets. Only after SAE does the familiar four-way handshake run, now from that fresh PMK.

Two things change:

- **No offline guessing.** A recorded SAE exchange does not let a listener check passwords at home. Each guess needs a fresh, live exchange with the router, which can slow down or refuse repeated failures. Guessing becomes as slow as knocking on a door.
- **Forward secrecy.** The PMK is new for every session and cannot be rebuilt later from the password. Someone who learns your password next year cannot decrypt what they recorded today.

WPA3 also requires **Protected Management Frames** (PMF, IEEE 802.11w). Management frames are the radio's housekeeping, such as "disconnect" and "disassociate". Without PMF anyone can forge them and kick devices off at will, which is exactly how WPA2 attackers force a fresh handshake. With PMF those frames are signed and forgeries are ignored. WPA2 networks may use PMF as an option; WPA3 must.

```svg
<svg class="diagram" viewBox="0 0 640 200" role="img" aria-label="Comparison: with PSK a recorded handshake allows unlimited offline guesses; with SAE every guess needs a live exchange with the router">
<rect class="dg-box" x="20" y="20" width="290" height="160" rx="8"/>
<text class="dg-text" x="165" y="45" text-anchor="middle" font-size="15" font-weight="bold">WPA2 (PSK)</text>
<text class="dg-text" x="40" y="80" font-size="13">record 1 handshake</text>
<text class="dg-text" x="40" y="105" font-size="13">guess offline: billions per day</text>
<text class="dg-text" x="40" y="130" font-size="13">same key every session</text>
<text class="dg-small" x="40" y="160" font-size="12">no forward secrecy</text>
<rect class="dg-box" x="330" y="20" width="290" height="160" rx="8"/>
<text class="dg-text" x="475" y="45" text-anchor="middle" font-size="15" font-weight="bold">WPA3 (SAE)</text>
<text class="dg-text" x="350" y="80" font-size="13">recording is useless for guessing</text>
<text class="dg-text" x="350" y="105" font-size="13">1 guess = 1 live exchange</text>
<text class="dg-text" x="350" y="130" font-size="13">fresh key every session</text>
<text class="dg-small" x="350" y="160" font-size="12">forward secrecy, PMF required</text>
<line class="dg-bad" x1="40" y1="170" x2="290" y2="170" stroke-width="2"/>
<line class="dg-ok" x1="350" y1="170" x2="600" y2="170" stroke-width="2"/>
</svg>
```

::: quiz
? What does forward secrecy mean for a home Wi-Fi network?
+ Learning the password later does not unlock traffic recorded earlier
- The password changes by itself every week
- Old devices are moved forward to a newer standard
= With SAE each session's key comes from fresh random secrets, so it cannot be rebuilt from the password.
? Why does WPA3 require Protected Management Frames?
- To make the network name invisible
+ So forged "disconnect" frames cannot kick devices off
- To double the speed
= PMF (IEEE 802.11w) signs management frames; forged ones are ignored.
:::

## Transition mode, WPS and Enhanced Open

::: live wireless-network

### Transition mode

Old devices speak only WPA2. **WPA3 transition mode** offers both on one network name: new devices use SAE, old ones use PSK with the same password. It is a practical bridge, but the network is only as strong as its weakest door. An attacker can set up a fake copy that offers only WPA2, coax a device into joining it, capture a handshake and guess offline (one of the 2019 "Dragonblood" findings). Newer devices defend themselves with **transition disable**: once they have joined with WPA3, the router tells them never to accept WPA2 for this network again. The best end state is WPA3 only. On the 6 GHz band WPA3 (or Enhanced Open) is mandatory anyway.

On this router the Wireless network page (Wi-Fi access point) offers WPA2 only, WPA2 + WPA3, or WPA3 only. Protected management frames are offered in all three and required in the last two, and with WPA3 only it also sends transition disable. As with every change here, choosing a security mode makes a plan, Apply runs it, and if you do not press Keep in time the router puts the old setting back by itself. That matters: a security change can drop every device, including the laptop you are using.

### WPS: the button that should stay off

**Wi-Fi Protected Setup** (WPS) lets a device join by pushing a button or typing an 8-digit PIN. The PIN design was broken in 2011: the router confirms the first four digits separately from the last four, and the last digit is only a checksum, so an attacker needs at most 10,000 + 1,000 = 11,000 tries instead of 100 million. A later attack ("Pixie Dust") recovers the PIN from a single exchange on some chips. Even the push button opens a two-minute window for anyone in range. Turn WPS off. This router does not offer it at all, and its Wireless network page says why; it also does not offer a list of allowed hardware addresses, because a hardware address is easy to copy.

### Enhanced Open (OWE)

What about a café that wants no password? **Opportunistic Wireless Encryption** (OWE, RFC 8110), sold as **Wi-Fi Enhanced Open**, runs an unauthenticated Diffie-Hellman exchange when a device joins. Anyone may still join, but each device gets its own key, so neighbours cannot read each other's traffic by listening. It does not prove the network is the real one; it only stops passive listening.

### Enterprise: one login per person

**WPA2/WPA3-Enterprise** replaces the shared passphrase with **IEEE 802.1X**: each person signs in with their own credentials, checked by a separate login server (usually over RADIUS) using an **EAP** method such as EAP-TLS. When someone leaves, you revoke their login instead of changing the password for everybody. It is the norm in offices and universities and rare in homes.

::: try
Open the Wireless network page at [/c/wireless-network](/c/wireless-network) and read which security mode it reports now, and whether protected management frames are on. Nothing on the page changes until you press a button.
:::

::: quiz
? How many PIN guesses does the WPS design flaw reduce an attack to, at most?
- 100,000,000
- 1,000,000
+ 11,000
= The two halves are checked separately (10,000 + 1,000 tries, since the last digit is a checksum).
? What does Enhanced Open (OWE) protect against?
+ Passive listeners reading other people's traffic on a passwordless network
- Strangers joining the network
- A fake copy of the network
= OWE gives each device its own key but authenticates nobody.
? What is the main risk of WPA3 transition mode?
- New devices cannot join
+ An attacker can push a device down to WPA2 and then guess offline
- It turns off encryption for guests
= Offering WPA2 keeps WPA2's offline guessing alive; transition disable closes it for devices that support it.
:::

## How strong is a passphrase?

Strength is measured in **bits of entropy**: if a passphrase was chosen at random from N equally likely possibilities, it has log2(N) bits, and a guesser needs on average half of N tries. Each extra bit doubles the work.

| Passphrase built from | Possibilities per piece | Bits |
|---|---|---|
| 8 random lowercase letters | 26 | 8 x 4.70 = 37.6 |
| 12 random lowercase letters | 26 | 12 x 4.70 = 56.4 |
| 12 random characters from 94 printable | 94 | 12 x 6.55 = 78.7 |
| 4 random words from a 7,776-word list | 7,776 | 4 x 12.9 = 51.7 |
| 6 random words from a 7,776-word list | 7,776 | 6 x 12.9 = 77.5 |

The math holds only if the pieces were really chosen at random, by dice or a generator. "Summer2024!" looks like 11 characters from a big set but sits near the top of every guess list, so its real strength is a handful of bits.

A worked example: suppose an attacker's graphics cards test one million WPA2 guesses per second (a plausible order of magnitude, since each guess costs 4,096 HMAC-SHA1 rounds). A 37.6-bit passphrase has about 2 x 10^11 possibilities: about 2.5 days to try them all. A 77.5-bit passphrase has about 2 x 10^23: billions of years. Under WPA3 each guess needs the router's cooperation, so even the weak one becomes impractical, but only while no WPA2 door is left open. Choose at least five or six random words, and the question goes away.

::: quiz
? How many bits does one word chosen at random from a 7,776-word list add?
- 7.8
+ About 12.9
- 7,776
= log2(7,776) is about 12.9, because 7,776 = 6 to the power 5 (five dice rolls).
? Why is "Summer2024!" weak despite its length?
+ It follows a pattern guess lists try early, so it was not chosen at random
- It is too long for WPA2
- Capital letters are not allowed
= Entropy comes from random choice, not from length or character variety alone.
:::

## Check yourself

::: quiz
? Which change most directly stops offline guessing of the Wi-Fi password?
- Hiding the network name
+ Moving from WPA2-Personal to WPA3-Personal only
- Turning on WPS
= SAE makes every guess a live exchange; hiding the name does nothing, since it appears in probe frames anyway.
? What cipher does WPA2's CCMP use?
- RC4
+ AES with a 128-bit key
- DES
= CCMP is AES-128 in counter mode with a message check; RC4 was WEP's (and TKIP's) cipher.
? A family has an old printer that speaks only WPA2 and phones that speak WPA3. Which setup keeps the phones safest?
- WPA2 for everyone with a short password
+ WPA3 only on the main network, and the printer on its own WPA2 network with a long random passphrase
- Turn off encryption for the printer
= Keeping the main network WPA3 only removes the downgrade path; the WPA2 network's long random passphrase resists offline guessing.
:::
