# Raspberry Pi: what "out of the box" takes

The owner's words: "It should work out of the box on raspberry as well. Some board can have
fixed items like the antenna and we should be able to read them accordingly."

This page says, for each Raspberry Pi that has Wi-Fi or a cable port, what wick needs, what
the Pi's own operating system already has, the one line to install the rest, what the Pi's
Wi-Fi chip can do as an access point, the safe order of the first start (section 4a: wick's
first guard closes SSH on a fresh Pi), and the one real obstacle: TLS on chips without the
ARMv8 cryptography instructions. **Nothing here was tried on a Pi**: no Pi has been recorded
for wick. Every fact names the source it was read from; a fact marked **(unverified)** could
not be checked in a source, and says what was tried.

Sources are named by short keys in brackets; section 9 lists them. "wick" facts come from this
repository at the commit of this page.

## 1. The verdict

| Model | wickd runs (64-bit OS) | Wi-Fi access point | HTTPS pages | What the owner installs |
|---|---|---|---|---|
| Pi 5, CM5 | yes | yes (NetworkManager's hotspot way; hostapd's way after one install) | **yes** | Pi OS: `hostapd` for the hostapd way; optional `chrony`, `systemd-resolved` |
| Pi 4 Model B, Pi 400, CM4 | yes | yes, as above | **no**: wickd refuses TLS on this chip (section 6) | as above |
| Pi 3 Model B+ | yes (unverified: a 64-bit OS on a 3B+ was not checked) | yes, as above | **no** (section 6) | as above |
| Pi Zero 2 W | yes (unverified, as the 3B+) | 2.4 GHz only | **no** (section 6) | as above; no cable port, so the uplink must be Wi-Fi or USB |

On **Raspberry Pi OS Lite (64-bit)** the programs wick's ways need are in the image:
NetworkManager, nftables, dnsmasq, iw and iproute2 [rpios-info] (unverified: not tried on a
Pi). That is not yet "out of the box", for two reasons:

- **The first guard closes SSH.** wick's first guard lets new connections in only from
  loopback, the home bridge `br-wick` and Tailscale (`server/systemd/first-guard.nft`). A fresh
  Pi has no `br-wick`: you reach it over `eth0` or `wlan0`. So the moment the guard starts, and
  at every boot after, SSH stops answering. Follow the safe order in section 4a.
- **A Pi 4 or older has no HTTPS.** On the Pi 4, 400, CM4, 3B+ and Zero 2 W wickd refuses to
  serve TLS (section 6; open item O30 in `docs/architecture.md`). Its pages are then reachable
  only on loopback (through `ssh -L`) or over Tailscale, never from the home network.

So today the nearest thing to out of the box is a **Pi 5 or CM5**, set up in the order of
section 4a. On **Ubuntu Server for Raspberry Pi** it does not: that image has no NetworkManager, no dnsmasq and
no iw [ubuntu-manifest], so most jobs say "needs something" until they are installed and
NetworkManager is given the network (section 4).

## 2. The models

| Model | Chip (CPU) | Device tree `compatible` (first) [dts] | Wi-Fi | Antenna | Cable port |
|---|---|---|---|---|---|
| Pi 5 | BCM2712, Cortex-A76, "with Cryptographic Extension" [pi5-brief, p. 2] | `raspberrypi,5-model-b` | Infineon CYW43455, dual band 802.11ac [pi5-news, "New platform, new chipset"] | built in; its kind is not in a source read (unverified) | Gigabit: RP1's controller and a Broadcom BCM54213 PHY [pi5-news, "RP1"] |
| Pi 4 Model B | BCM2711, Cortex-A72 | `raspberrypi,4-model-b` | the same chip and firmware as the Pi 5 [rpi-linux-3010, 2023-10-31] | built in (unverified, as the Pi 5) | Gigabit, "an external Broadcom PHY over a dedicated RGMII link" [pi4-news, "Ethernet and USB"] |
| Pi 400 | BCM2711 | `raspberrypi,400` | dual band 802.11b/g/n/ac; the chip is not named in its brief [pi400-brief, p. 3] (a search result suggests BCM43456: unverified) | built in (unverified) | Gigabit [pi400-brief, p. 3] |
| Compute Module 4 | BCM2711 | `raspberrypi,4-compute-module` | 2.4 and 5 GHz 802.11b/g/n/ac "with onboard and external antenna options" [cm4-brief, p. 2] | on the module, or outside through a u.FL socket, chosen in `config.txt` (section 5) [cm-docs, "Antenna (CM4 and CM5)"] | "Onboard Gigabit Ethernet PHY supporting IEEE1588" [cm4-brief, p. 2]; the PHY's part number is unverified |
| Compute Module 5 | BCM2712 | `raspberrypi,5-compute-module` | Cypress CYW43455, 2.4 and 5 GHz [cm5-datasheet, 2.1 "Wireless"] | as the CM4 [cm5-datasheet, 2.1] | Broadcom BCM54210PE, IEEE 1588-2008 [cm5-datasheet, 2.2] |
| Pi 3 Model B+ | BCM2837B0, Cortex-A53 [pi3bplus-brief] | `raspberrypi,3-model-b-plus` | Cypress CYW43455 "combo" chip [pi3bplus-news, "New features, new chips"] | a Proant PCB antenna; an outside antenna "isn't something we could officially support" [pi3bplus-news, its comments] | "Gigabit Ethernet over USB 2.0 (maximum throughput 300Mbps)" [pi3bplus-brief, p. 3], a LAN7515 [pi3bplus-news] |
| Pi Zero 2 W | RP3A0, Cortex-A53 [rpi-processors] | `raspberrypi,model-zero-2-w` | SYN43436S, SYN43436P on boards made from 1 Nov 2025; 2.4 GHz 802.11b/g/n [zero2w-pcn38; zero2w-brief, p. 3] | on board, no u.FL socket [zero2w-news, comments] | none [zero2w-brief, p. 3] |

wick's board page (`/c/board`, `packages/router/src/board/`) reads the `compatible` names, never
the `model` words, to find a known board: the running model text differs from the source's
("Raspberry Pi 3 Model B+" is shown as "Raspberry Pi 3 Model B Plus Rev 1.3" [jperkin-gist]).
Every fact in the last three columns that no chip reports is in its table of known boards,
`packages/router/src/board/profiles.rs`, with the same sources. The Pi 500 and the CM4S are
not in that table: the Pi 500's brief could not be fetched, and the CM4S has no Wi-Fi.

## 3. The operating systems

- **Raspberry Pi OS** moved to Debian Trixie on 2025-10-01; Bookworm stays as "oldstable".
  The newest 64-bit Lite images of both are dated 2026-12-01 [rpios-notes]. Since Bookworm
  (2023-10-10) "NetworkManager used instead of dhcpcd" [rpios-notes; rpios-bookworm-news,
  "Networking"]; since the same release the boot partition is at `/boot/firmware` [rpios-notes].
- **Ubuntu Server for Raspberry Pi** (24.04.5 and 26.04.1 preinstalled images) has netplan and
  cloud-init, no NetworkManager [ubuntu-manifest]; netplan's renderer "Defaults to networkd if
  not defined" [netplan-yaml], so the network is systemd-networkd's.
- **32-bit images** (armhf) are still published, newest 2026-12-01 [rpios-armhf]. wickd for them
  needs the `armv7-unknown-linux-musleabihf` target, which is **not installed** on the machine
  that builds wick (`rustup target list --installed`, 2026-12-01: `aarch64-unknown-linux-musl`
  only, for Linux), and it was not installed for this page. Without it, use a 64-bit image. On
  32-bit ARM wickd would also serve no TLS: its cryptography "runs on arm64 and x86-64
  processors only" (`server/src/tls.rs`, `processor_problem`).

## 4. What each way needs, and what the image has

A **way** is one program that does a job (GLOSSARY). Each way lists what it needs in its
declaration (`needs`, `packages/router/src/jobs/*/`). At start wickd checks every need
(`Concept::probe`); a way with something missing is never used, and its page says "needs
something" with the install command instead of failing (docs/writing-a-job.md, section 7.2).
A job keeps its place in every menu either way. The board page needs nothing: without `iw` its
radios card says why the radios are not known.

Package presence below is from the images' own package lists: Raspberry Pi OS Lite arm64's
`.info` files (Trixie and Bookworm, 2026-12-01) [rpios-info] and Ubuntu's `.manifest` files
[ubuntu-manifest]. "yes (1.52.1)" gives the version in the image.

| Program | Package | Pi OS Trixie | Pi OS Bookworm | Ubuntu 24.04 | Ubuntu 26.04 | Ways that need it |
|---|---|---|---|---|---|---|
| `nmcli` | network-manager | yes (1.52.1) | yes (1.42.4) | no | no | home network (both), address pool (`nm-shared`), address sharing (`nm-shared`), uplink (all three), tunnel (`wireguard-nm`), Wi-Fi (`nm-hotspot`), name lookup (both), IPv6, hosting, blocklist, load balancing |
| `nft` | nftables | yes (1.1.3) | yes (1.0.6) | yes | yes | gatekeeper, door forwarding, guest network, access rules, address sharing, usage (`nft-counters`) |
| `dnsmasq` | dnsmasq-base | yes (2.91) | yes (2.90) | no | no | address pool (both), name lookup, IPv6, hosting, blocklist |
| `hostapd` | hostapd | no | no | no | no | Wi-Fi (`hostapd`) |
| `iw` | iw | yes (6.9) | yes (5.19) | **no** | **no** | Wi-Fi (both), devices, uplink (`wifi-client`); the board page's radios |
| `ip`, `ss`, `tc` | iproute2 | yes (6.15.0) | yes (6.1.0) | yes | yes | road map, road rules, devices, usage, diagnostics, admin access, load balancing, traffic shaping |
| `modinfo` | kmod | yes | yes | yes | yes | traffic shaping (both) |
| `curl` | curl | yes | yes | yes | yes | blocklist, hosting |
| `pppd` | ppp | yes (2.5.2) | yes (2.4.9) | no | no | uplink (`pppoe`) |
| `gpg` | gpg | yes | yes | yes | yes | backup (`gpg`) |
| `ping` | iputils-ping | yes | yes | yes | yes | health checks |
| `resolvectl` | systemd-resolved | **no** | **no** | yes | yes | name lookup (`resolved-dot`, DNS over TLS) |
| `chronyd` | chrony | no | no | no (systemd-timesyncd) | **yes** | time server |
| `tailscale` | (Tailscale's own repository) | no | no | no | no | tunnel (`tailscale`) |
| `systemctl`, `timedatectl`, `hostnamectl`, `journalctl`, `systemd-run` | systemd | yes (unverified in the lists: both systems start with systemd) | yes (unverified, as Trixie) | yes (unverified, as Pi OS) | yes (unverified) | system, schedules, software, health checks |
| `date`, `install` | coreutils | yes | yes | yes | yes: `coreutils-from-uutils` makes the Rust versions (`rust-coreutils`) the default, `gnu-coreutils` beside them; whether every option wick passes behaves the same was not checked (unverified) | schedules, backup |
| `apt-get` | apt | yes (unverified in the lists) | yes (unverified) | yes (unverified) | yes (unverified) | software |

wick needs no `wireguard-tools`: its WireGuard way drives NetworkManager's own WireGuard
(`jobs/tunnel/wireguard_nm.rs` needs only `nmcli`). Traffic shaping's ways also need the
kernel's `sch_cake` or `sch_htb` and `sch_fq_codel` modules, which they check with `modinfo`;
whether the Pi kernels ship them was not checked (unverified).

**On Raspberry Pi OS (Trixie or Bookworm), 64-bit Lite**, by the package lists above, every job
has a way that can run except the time server, whose one way needs chrony (unverified: not
tried on a Pi). Three other ways need an install: hostapd's Wi-Fi
way, DNS over TLS (systemd-resolved) and the Tailscale tunnel; their jobs run with their other
ways meanwhile. Traffic shaping's ways depend on the kernel's queue modules (above). The Wi-Fi runs through
NetworkManager's hotspot way; Raspberry Pi's own tutorial makes a hotspot the same way, `sudo
nmcli device wifi hotspot ssid <hotspot name> password <hotspot password> ifname wlan1`
[rpi-hotspot, "Create hotspot network"]. That tutorial's `wlan1` is a second, USB Wi-Fi
adapter. Do not run it on `wlan0` while you are connected to the Pi over `wlan0`: the radio
leaves your network to become the hotspot, and your connection drops. The owner's line, for the
hostapd way (channel width, a guest network on the same radio) and the two optional ways:

```sh
sudo apt install hostapd chrony systemd-resolved
```

The hostapd way's default security is WPA2 and WPA3 together. Whether the Pi's own radio can
serve WPA3 as an access point is **not known** (unverified): the Pi's driver, brcmfmac, leaves
WPA3's handshake (SAE) to the chip's firmware, and wick does not yet read whether the radio
offers it (ticket NET-8). Until it does, choose WPA2 on a Pi if WPA3 devices fail to join.

Each is optional and changes something of its own: chrony replaces systemd-timesyncd (Debian's
packaging; unverified for Pi OS), and systemd-resolved takes over `/etc/resolv.conf`
(unverified for Pi OS). Install only the ones whose way you want. On **Bookworm**,
NetworkManager is 1.42.4: like the board's 1.46 it cannot set the address pool's range or lease
time (that arrived in 1.52, `programs/nmcli.rs`), so the address pool's page points to its
dnsmasq way for those. That way also needs one file the image does not have: the unit
`/etc/systemd/system/wick-dnsmasq@.service`, copied from the address pool chapter
([dnsmasq of its own](../manual/address-pool.md#dnsmasq-of-its-own)). Trixie's 1.52.1 can.

**On Ubuntu Server for Raspberry Pi** (24.04 or 26.04):

```sh
sudo apt install network-manager dnsmasq-base hostapd iw ppp
```

and then NetworkManager must be given the network, by setting netplan's renderer to
`NetworkManager` [netplan-yaml, "renderer"]. Do that at the Pi's own keyboard and screen, not
over SSH: the network restarts. Not tried on a Pi (unverified).

**wickd itself** is one static arm64 binary (`aarch64-unknown-linux-musl`, the target already
installed here), with its five services and first guard as in the README ("Run it on the
board"). Nothing in it is Pi-specific. `sudo ./wickd install --apply` puts all of it in place
in one command (`server/src/install.rs`); it is built, but not yet run on Linux or on a Pi.

## 4a. The safe order on a fresh Pi

The README's steps were written for a board whose home side is already the bridge `br-wick`. A
fresh Pi is not. Do these in this order (unverified: not tried on a Pi).

1. **Keep a way in that the first guard lets through.** Choose one before anything else:
   - the Pi's own keyboard and screen, or a serial console; or
   - Tailscale, installed and logged in (`tailscale0` passes the guard): from now on, connect
     to the Pi's Tailscale address, not its home address.

   A home bridge named `br-wick` also passes the guard, but a fresh Pi has none, and making one
   by hand moves the Pi's own address. Leave it to the home network's page.
2. **Install wickd**: copy it to the Pi, then `sudo ./wickd install` (the plan, nothing
   changes) and `sudo ./wickd install --apply` (README, "Run it on the board"). On a Pi with
   no `br-wick` it puts the first guard's files in place but **holds** it, and says why:
   nothing starts it at boot. Then set the password, and start wickd again so it reads it:
   ```sh
   sudo -u wick wickd password --settings /etc/wick
   sudo systemctl restart wickd.service
   ```
   **A held guard stays held across a reboot.** Held means neither of the two things that
   start the first guard at boot is there: the unit's link
   (`/etc/systemd/system/sysinit.target.wants/wick-first-guard.service`) and NetworkManager's
   drop-in (`wick-first-guard.conf`). `wick-apply-kept.service` reads the same two places
   and, when both are missing, loads no first guard either; its journal says "the first
   guard is held" at every boot (`server/src/boot.rs`, `put_back_guard`). Both places are
   root's, so wickd cannot hold the guard by itself. Check it before you go on:
   ```sh
   sudo systemctl reboot
   ssh pi@<the Pi's home address> true        # still answers
   journalctl -b -u wick-apply-kept.service | grep "first guard is held"
   sudo nft list tables                       # no inet wick_gatekeeper
   ```
3. **Choose the listen address by model** (`listen` and `tls` in `/etc/wick/wickd.json`).
   - **Pi 5 or CM5:** the Tailscale address (or a home address, once `br-wick` exists), with
     `"tls": "auto"`. The pages are served over HTTPS.
   - **Pi 4, 400, CM4, 3B+, Zero 2 W:** wickd refuses HTTPS on these chips (section 6). Listen
     on `127.0.0.1:8088` only and reach the pages with `ssh -L 8088:127.0.0.1:8088` over your
     way in; or listen on the Tailscale address with `"tls": "off"` (Tailscale encrypts that
     path). Never `"tls": "off"` with a home address: the password would cross the home network
     in clear.

   Then `sudo systemctl restart wickd.service`: wickd reads `wickd.json` only when it starts.
4. **Turn the first guard on** once your way in from step 1 works, whether that is
   `br-wick`, Tailscale or the console: `sudo wickd install --apply --first-guard-on`.
   Install checks both guard files with `nft -c -f`, puts the drop-in back, enables the unit
   and starts it. Only a first install turns it on by itself (when it finds `br-wick`): a
   later `sudo wickd install --apply`, an upgrade say, leaves a held guard held and says so.
5. **Check you are still in**: open a new SSH session over the way in from step 1 before you
   close the old one. A session already open keeps working (the guard lets replies through),
   so an open session proves nothing.
6. **If you are locked out**, at the console (or over Tailscale, if it still answers), run
   the one command:
   ```sh
   sudo wickd install --apply --first-guard-off
   ```
   It holds the first guard, and so reaches all three things that load it at boot:
   - its own unit, enabled for every boot (`WantedBy=sysinit.target`): `systemctl disable
     wick-first-guard.service` takes away its link in `sysinit.target.wants`;
   - NetworkManager's drop-in `wick-first-guard.conf`, which wants the unit (`Wants=`) and
     starts it at every boot even when the unit is disabled: removed, then `systemctl
     daemon-reload`;
   - `wick-apply-kept.service`, which loaded the first guard's file itself when the
     gatekeeper had no kept rules: it now finds both places empty and loads nothing.

   Then, as the last step and only when what runs now is exactly the first guard (or its
   fallback), it takes it out (`nft delete table inet wick_gatekeeper`), so the Pi answers
   now, not only after a restart. It never stops the unit: stopping it would unload nothing.
   If the gatekeeper's own rules run (you applied and kept them), they stay, and they load at
   every boot from `/etc/wick/nftables/wick_gatekeeper.nft` whether the first guard is held or
   not: turn the gatekeeper off on its page, or move that file aside. Nothing here adds a
   rule, so a session that is open stays open.

   **Check it after a restart.** `sudo systemctl reboot`, then `sudo nft list tables` shows
   no `inet wick_gatekeeper`, SSH answers on the Pi's home address again, and `journalctl -b
   -u wick-apply-kept.service` says "the first guard is held".

   **To turn the guard on again later**, `sudo wickd install --apply --first-guard-on`.

   **To take wick off the Pi**, `sudo wickd uninstall` shows the plan and `sudo wickd
   uninstall --apply` takes it: the first guard no longer starts at boot, and its files,
   the units and the drop-in go. wick's settings, journal and backups stay unless you add
   `--erase`.

   **Not tried on a Pi.** These steps are read from `server/src/install.rs`,
   `server/src/boot.rs`, the units in `server/systemd/` and systemd.unit(5), and shown by
   install's tests on the recorder and on the simulated machine.

## 5. The antenna on a Compute Module

A CM4 or CM5 has an antenna on the module and a u.FL socket. The base device tree parameters
choose one at start: "ant1 Select antenna 1 (default). CM4/5 only.", "ant2 Select antenna 2",
"noant Disable both antennas" [overlays-readme, "Name: <The base DTB>"]. For Raspberry Pi's
antenna kit, add `dtparam=ant2` to `config.txt` [cm-docs, "Antenna (CM4 and CM5)"]; on a CM5
"dtparam=ant1 selects the internal PCB antenna", "dtparam=ant2 selects the external antenna
through a U.FL connector", and the choice "can't be changed during operation"
[cm5-datasheet, 2.1].

wick **reads** `config.txt` (`/boot/firmware/config.txt`, else `/boot/config.txt`) and shows the
choice on the board page; it never writes it (`board/config_txt.rs`). It follows the file's
sections: `[pi4]` applies to the 4B, 400, CM4 and CM4S, and a CM4 reads its `[cm4]` section as
well as `[pi4]`'s; `[pi5]` applies to the 5, 500, 500+ and CM5, and a CM5 reads `[cm5]` as well;
`[all]` resets, and `[board-type=0x14]` matches a CM4 [config-txt, "Model filters"]. A line under a condition wick
does not judge (a pin, a screen, a serial number) is shown as "not judged". What a Bookworm
image leaves at `/boot/config.txt` was not found in a source (unverified); wick reads the newer
place first.

## 6. TLS: the one real obstacle

wickd's TLS is rustls with rustls-graviola, pure Rust and Rust assembly, with no C compiler in
the build (README, "TLS"). graviola's own words: "aarch64 requires aes, sha2, pmull, and neon CPU
features … This notably excludes Raspberry PI 4 and earlier, but covers Raspberry Pi 5."
[graviola, "Limitations"]. wickd checks those four at start (`server/src/tls/crypto.rs`)
and, without them, uses the pure-Rust `rustls-rustcrypto` provider instead (RUN-4; a pre-release,
slower, OQ-13), so a Pi 4 serves TLS rather than refusing it. The older "refuse and say `"tls":
"off"`" text in README "TLS" and architecture O30 is superseded by this fallback.

| Chip | Models | AES, PMULL, SHA-2 | Source |
|---|---|---|---|
| BCM2712 (Cortex-A76) | Pi 5, CM5 (and Pi 500) | yes: "with Cryptographic Extension"; its `/proc/cpuinfo` lists `aes pmull sha1 sha2` | [pi5-brief, p. 2]; [t2linux-pi5] |
| BCM2711 (Cortex-A72) | Pi 4, Pi 400, CM4 | no: `fp asimd evtstrm crc32 cpuid` | [t2linux-pi4] (a cpuinfo dump, not a Raspberry Pi statement) |
| RP3A0 (Cortex-A53) | Zero 2 W | no: the same features line | [t2linux-zero2] (as above) |
| BCM2837B0 (Cortex-A53) | Pi 3 Model B+ | unverified: no cpuinfo was read; graviola's README excludes "Raspberry PI 4 and earlier" | [graviola] |

No Raspberry Pi document read says that the BCM2711 or BCM2837 lack the extensions; the
evidence is graviola's README and cpuinfo dumps by third parties.

The options, each with its cost:

1. **Plain HTTP, only where the path is already private.** wickd listens on loopback (reached
   with `ssh -L`) and on the Pi's Tailscale address, with `"tls": "off"`. Tailscale's WireGuard
   tunnel already encrypts the path between the phone and the Pi. Cost: no code, works today;
   but nobody on the home network reaches the pages without Tailscale or SSH, Tailscale is a
   third-party install (section 4), and the protection is Tailscale's, not wick's (standard
   C-11 asks for TLS on the LAN or "a documented local trust mechanism"). It must never be
   combined with a LAN listen address: `"off"` applies to every listener, and the password would
   cross the home network in clear (README, "TLS").
2. **A second, pure-Rust rustls provider** for chips without the extensions, chosen at start by
   the same check. The one that exists, `rustls-rustcrypto`, says "USE THIS AT YOUR OWN RISK! DO
   NOT USE THIS IN PRODUCTION." [rustls-rustcrypto]. Cost: no C compiler, but a provider its own
   authors call unready, a second provider's code in the binary (size not measured), and
   two code paths to test. Not acceptable today.
3. **`ring`, with a C cross compiler.** ring "requires a C (but not C++) toolchain"; a cross
   build sets `TARGET_CC` and `TARGET_AR` [ring-building]. It chooses its AES at run time: the
   hardware instructions, then a vector-permute path on aarch64, then a constant-time
   fallback [ring-aes], so it serves TLS on a Pi 4. A144 now allows C in principle. Cost: the
   build needs a C toolchain for `aarch64-unknown-linux-musl` on every machine that builds the
   board binary and in CI (none is installed here, and none was installed for this page);
   `deny.toml` refuses C crates today, so the policy changes with it; ring's C and assembly
   become part of what a reviewer must trust; binary size not measured. `aws-lc-rs` is the
   same trade with a C and C++ compiler [aws-lc-rs].

**Proposal.** Today, option 1 for the Pi 4, 400, CM4, 3B+ and Zero 2 W: listen on loopback and
the Tailscale address only, with `"tls": "off"`, and say so on the admin-access page when wickd
finds the processor lacks the instructions. Next, option 3 as a separate board build
(`tls-ring`, graviola stays the default for chips with the extensions), decided by
measurement: the binary's size against the budget, a TLS handshake's time and the idle memory
on a Pi 4, and the cost of the C toolchain in CI. Not option 2 while its authors say it is
not for production. No crate was added for this page.

## 7. The Wi-Fi chip as an access point

wick's Wi-Fi job reads the radio's own limits from `iw phy` and refuses what the radio does not
list (docs/parity.md, wireless-network, "Status"); these documents say what to expect on a Pi.

- **What the CYW43455 can do.** Single-stream 802.11ac, MCS 0-9 at 20, 40 and 80 MHz, up to
  433.3 Mbit/s, with 2.4 and 5 GHz amplifiers on the chip [bcm43455-datasheet, "General
  Description"]. Whether 80 MHz works in access point mode with the Pi's firmware depends on
  the firmware's per-country tables (the CLM blob): one report had 802.11ac at 80 MHz on
  channels 36 to 48 only [rpi-linux-3378]; others reported that EU country codes turn 80 MHz
  off [rpi-linux-2619] (forum and issue reports, unverified by a Raspberry Pi document).
- **5 GHz access point.** A Raspberry Pi engineer wrote in 2019 that "The RPi 5G WiFi
  configuration does not permit AP mode"; users later reported it working [rpi-linux-2619].
  Unverified for today's firmware: wick reads the channels the radio lists and offers only
  those.
- **Radar channels (DFS).** The default firmware lists no radar detection widths, so wick never
  offers a radar channel there (`iw phy`'s `radar detect widths`; brcmfmac advertises DFS
  offload only when the firmware's capability string has `802.11h` [brcmfmac-source,
  `feature.c`]). The "minimal" firmware drops "dfsradar" [firmware-readme].
- **How many devices at once.** "I don't think you will ever be able to get more than 7-10
  clients on a current firmware" (a Raspberry Pi engineer, 2021-01-20) [rpi-forum-291824]. The
  "minimal" firmware is "tuned to maximise the number of clients in AP mode. The expected
  number of supported clients using this firmware is now 19", without 802.11k/v/r, DFS,
  automatic channel choice and antenna diversity; it is chosen with `sudo update-alternatives
  --config cyfmac43455-sdio.bin` [firmware-readme]. The default is the "standard" firmware
  [firmware-nonfree-26]. Set wick's "Most devices at once" (hostapd way) no higher.
- **Antennas.** brcmfmac sets no antenna masks and has no antenna operations
  [brcmfmac-source, `cfg80211.c`], so `iw phy` prints no "Available Antennas" (an inference from
  the driver source; no Pi's `iw phy` was read). The board page then says "not reported by its
  driver" and shows the antenna from its table of known boards.
- **Zero 2 W.** 2.4 GHz only, 802.11b/g/n [zero2w-brief, p. 3]. Its widths and its client limit
  were not found in a source (unverified); a 2019 comment put the older 43438 at 19 clients
  [rpi-linux-3010].
- **How hot.** "between 80°C and 85°C, the Arm cores will be progressively throttled back"; "a
  limit which we define as 85°C on all models" [rpi-thermal, "Frequency management and thermal
  control"]. The board page marks a sensor hot from 80 °C by default ("Hot from"). The Pi 5's
  fan starts at 50 °C and runs full at 75 °C [rpi-thermal, "Raspberry Pi 5 fans"].

## 8. What the board page shows on a Pi

From the documents above, written into tests as answers written from documentation, not
recorded (`packages/router/src/board/pi_tests.rs`; `packages/router/fixtures/README.md` lists
them): a Pi 4 is named "Raspberry Pi 4 Model B Rev 1.4" and matched by
`raspberrypi,4-model-b`; its `eth0` is a real port (the kernel's files) on the `bcmgenet`
driver; `wlan0` is a radio, not a port; its lights are `ACT` and `PWR` (the labels the Pi 5's
device tree gives its two lights, and `PWR` the Pi 4's [dts]; the Pi 4's `ACT` label was not
found in the files read, unverified) and `mmc0::`, which is listed by name only; its sensor is
`cpu-thermal` (the zone Linux's `bcm283x.dtsi` names [dts]; the BCM2711's own device tree was
not checked, unverified). A CM4 whose `config.txt` has `[cm4]` then
`dtparam=ant2` shows "the antenna outside, through the u.FL socket". Without `iw` (Ubuntu
Server), the radios card says "`iw phy` could not be read" and the rest of the page still
shows.

## 9. Sources

Read on 2026-12-01 (by the board member and a research partner of the swarm).

- [dts] raspberrypi/linux branch rpi-6.12.y, `arch/arm64/boot/dts/broadcom/`:
  `bcm2712-rpi-5-b.dts`, `bcm2711-rpi-4-b.dts`, `bcm2711-rpi-400.dts`, `bcm2711-rpi-cm4.dts`,
  `bcm2712-rpi-cm5.dtsi`, `bcm2710-rpi-3-b-plus.dts`, `bcm2710-rpi-zero-2-w.dts` (root `model`
  and `compatible`, LED labels); Linux mainline
  `Documentation/devicetree/bindings/arm/bcm/bcm2835.yaml` and `bcm283x.dtsi` (`cpu-thermal`).
- [pi5-news] https://www.raspberrypi.com/news/introducing-raspberry-pi-5/ ("New platform, new
  chipset", "RP1", "DA9091").
- [pi5-brief] Raspberry Pi 5 product brief, p. 2.
- [pi4-news] https://www.raspberrypi.com/news/raspberry-pi-4-on-sale-now-from-35/ ("Ethernet and
  USB").
- [rpi-linux-3010] https://github.com/raspberrypi/linux/issues/3010 (2019-11-14 and 2023-10-31).
- [rpi-linux-2619] https://github.com/raspberrypi/linux/issues/2619.
- [rpi-linux-3378] https://github.com/raspberrypi/linux/issues/3378.
- [pi400-brief] Raspberry Pi 400 product brief, p. 3.
- [cm4-brief] Compute Module 4 product brief, p. 2.
- [cm5-datasheet] Compute Module 5 datasheet, sections 2.1 and 2.2.
- [cm-docs] https://www.raspberrypi.com/documentation/computers/compute-module.html ("Antenna
  (CM4 and CM5)").
- [pi3bplus-brief] Raspberry Pi 3 Model B+ product brief, p. 3.
- [pi3bplus-news] https://www.raspberrypi.com/news/raspberry-pi-3-model-bplus-sale-now-35/ ("New
  features, new chips", and its comments).
- [zero2w-brief] Raspberry Pi Zero 2 W product brief, p. 3.
- [zero2w-pcn38] Raspberry Pi PCN 38 ("Change Description", "Identification Method").
- [zero2w-news] https://www.raspberrypi.com/news/new-raspberry-pi-zero-2-w-2/ (comments).
- [rpi-processors] https://www.raspberrypi.com/documentation/computers/processors.html.
- [jperkin-gist] https://gist.github.com/jperkin/c37a574379ef71e339361954be96be12 (running
  `model` texts; third party).
- [t2linux-pi5], [t2linux-pi4], [t2linux-zero2] https://t2linux.com/hardware/board/Raspberry/Pi5/,
  `/Pi4/`, `/PiZero2/` (`/proc/cpuinfo` Features lines; third party).
- [rpios-notes] https://downloads.raspberrypi.com/raspios_lite_arm64/release_notes.txt (entries
  2023-10-10 and 2025-10-01).
- [rpios-bookworm-news] https://www.raspberrypi.com/news/bookworm-the-new-version-of-raspberry-pi-os/
  ("Networking").
- [rpios-info] the `.info` package lists beside the 2026-12-01 images in
  https://downloads.raspberrypi.com/raspios_lite_arm64/images/ (Trixie) and
  `raspios_oldstable_lite_arm64/images/` (Bookworm).
- [rpios-armhf] https://downloads.raspberrypi.com/raspios_lite_armhf/images/ and
  `raspios_oldstable_lite_armhf/images/`.
- [ubuntu-manifest] https://cdimage.ubuntu.com/releases/24.04/release/ and
  `releases/26.04/release/`, `ubuntu-24.04.5-preinstalled-server-arm64+raspi.manifest` and
  `ubuntu-26.04.1-preinstalled-server-arm64+raspi.manifest`.
- [netplan-yaml] https://netplan.readthedocs.io/en/stable/netplan-yaml/ ("renderer").
- [rpi-hotspot] https://www.raspberrypi.com/tutorials/host-a-hotel-wifi-hotspot/ ("Create
  hotspot network").
- [overlays-readme] raspberrypi/linux rpi-6.12.y, `arch/arm/boot/dts/overlays/README` ("Name:
  <The base DTB>").
- [config-txt] https://www.raspberrypi.com/documentation/computers/config_txt.html ("Conditional
  filters", "Model filters").
- [rpi-thermal] https://www.raspberrypi.com/documentation/computers/raspberry-pi.html
  ("Frequency management and thermal control", "Raspberry Pi 5 fans").
- [bcm43455-datasheet] Cypress BCM43455 datasheet, document 002-15051, "General Description".
- [firmware-readme] https://github.com/RPi-Distro/firmware-nonfree, branch bookworm,
  `debian/config/brcm80211/cypress/README.txt`.
- [firmware-nonfree-26] https://github.com/RPi-Distro/firmware-nonfree/issues/26 (2022-06-13).
- [rpi-forum-291824] https://forums.raspberrypi.com/viewtopic.php?t=291824&start=25
  (2021-01-20).
- [brcmfmac-source] Linux `drivers/net/wireless/broadcom/brcm80211/brcmfmac/cfg80211.c` and
  `feature.c`.
- [graviola] https://github.com/ctz/graviola ("Limitations").
- [rustls-rustcrypto] https://github.com/RustCrypto/rustls-rustcrypto (README).
- [ring-building] https://github.com/briansmith/ring, `BUILDING.md`.
- [ring-aes] ring 0.17.14, `src/aead/aes.rs` (docs.rs source view).
- [aws-lc-rs] https://github.com/aws/aws-lc-rs, `README.md`.

## 10. Not verified, and what would settle it

- A Pi 4, Pi 5 or Pi 400's antenna kind, and whether they have a socket: their briefs could not
  be fetched whole. A Raspberry Pi datasheet would settle it.
- The CM4's PHY part number and the Pi 400's Wi-Fi chip: the CM4 datasheet could not be
  fetched; a BCM43456 for the Pi 400 was only seen in a search result.
- A 64-bit OS on the 3B+ and Zero 2 W, and the 3B+'s cpuinfo: not read. Raspberry Pi's download
  page and one `/proc/cpuinfo` would settle it.
- 80 MHz, 5 GHz and DFS in access point mode on today's firmware: one `iw phy` and one
  `hostapd` start on a Pi would settle it, and its `iw phy` could then become a recording.
- What chrony and systemd-resolved replace on Pi OS, whether `hostapd.service` is masked after
  install, the Pi kernels' `sch_cake`, and systemd and apt in the package lists.
- Everything in section 4's install lines: not run on a Pi.
