# wick in place of DD-WRT: the drop-in plan

## In plain words first

A home router is a small computer. **DD-WRT** is a program many people put on their router
instead of the one it came with. The owner of wick-router asked for this (architecture A146):

> "This software should allow for a drop in replacement in dd wrt. As we have all features, we
> should just required to flash for the hardware specific."

**Flashing** means writing a whole new program into the router's own memory chip, the way you
might wipe a game cartridge and put a different game on it. **Drop-in** means: you flash wick
onto a router that ran DD-WRT, and it keeps doing its job. The Wi-Fi has the same name and
password, the phones and laptops join without noticing, the internet still comes in, and the
doors you opened for a game console are still open. If you change your mind, you can put
DD-WRT back.

Three things have to be true for that:

1. **wick must run on that router's parts.** Every router model has a different chip, a
   different radio, a different memory layout. That part changes per model: the **hardware
   layer** (sections 4 and 6).
2. **wick must do the jobs DD-WRT did.** Mostly it does; some it does not, and some it never
   will on purpose (section 8).
3. **Your settings must come across.** DD-WRT keeps every setting as a name and a value
   (`wl0_ssid=Home`). wick can now read those and fill in each of its own pages the same way,
   then show you a plan for each page before anything changes (section 10, built).

What is true today, said plainly (the owner's "we have all features" is not yet true):

- wick does about **80 %** of what a networking expert looks for in DD-WRT (the integration's
  count on 95 of the 109 checklist rows, the ones DD-WRT offers; the last independent judge said
  77 % on the same rows, and 73 % on the judge's own 145 rows), and **20** of DD-WRT's 68
  menu items are not planned, each with a reason ([parity.md](../parity.md) 3.1 and 3.3).
- wick today runs on one board, which runs Ubuntu with NetworkManager and systemd. That is a
  computer that acts as a router, not a router image: no DD-WRT router can run it as it is.
- Some routers can never run it with Wi-Fi: their radios have only closed drivers (section 6).

**Labels.** Every fact below says where it comes from: **[measured]** (we measured it, with
how), **[published]** (a source says it; the link is in the row or in "Sources" at the end),
**[estimated]** (our own reasoning; check it before relying on it). Prices, sizes and versions
are as read on 2026-12-01.

---

## 1. What "drop-in" means, exactly

| Promise | What it means | Today |
|---|---|---|
| Flash | One image per router model, written by a way that model already has: DD-WRT's own upgrade page, or the bootloader's recovery (TFTP), with no soldering | not built (section 7) |
| Keep working | After the first start, the home network, the Wi-Fi, the internet connection, the address pool, name lookup and the doors work as DD-WRT had them | the jobs exist (all built: the count is in `docs/engineering/concepts.md`); they drive NetworkManager and systemd, which a router image does not have (section 5) |
| Settings come across | DD-WRT's settings are read into wick's jobs' forms and shown as plans the owner reads, one by one, before anything changes. Never applied unseen | **built**: `/import/dd-wrt` and the MCP tool `import_dd_wrt` (section 10) |
| A way back | The owner can put DD-WRT back, with the image DD-WRT publishes for that model | per device (section 9) |

Out of scope on purpose: a drop-in never copies DD-WRT's code or look (A145: written from
scratch, nothing copied), and never imports DD-WRT's admin password (section 10 says why).

---

## 2. "Flash ready": what it means for wick, concretely

The owner, 2026-12-01: *"The code should be ready enough to be flash ready. With this being a
binary and service. It should work out of the box on raspberry as well."*

**What wick is today** (README, "Run it on the board"; `server/systemd/`) [published, this repo]:

| Part | What | Where |
|---|---|---|
| One program | `wickd`, one static binary: the pages, the API, MCP, the root helper (`wickd helper`), the boot stages (`wickd apply-kept`), the admin tools (`wickd password`, `token`, `reset`) | `target/aarch64-unknown-linux-musl/release/wickd`, **6,949,472 bytes** at `640be66` (the README gives the last size) [measured: `cargo build --release --locked -p wickd --target aarch64-unknown-linux-musl`, `ls -l`]; **2,685,264 bytes** compressed with `xz -9e` [measured], which is about what it costs inside a squashfs image [estimated] |
| Five services | `wick-first-guard` (the firewall before the network), `wick-helper` (root, a Unix socket), `wick-apply-kept` and `wick-apply-kept-network` (what the owner kept, at boot), `wickd` (user `wick`, sandboxed) | `server/systemd/*.service` |
| Two firewall files and one drop-in | `first-guard.nft`, `first-guard-fallback.nft` in `/usr/lib/wick`; NetworkManager waits for the first guard | `server/systemd/` |
| An account and folders | user and group `wick`; `/etc/wick` and `/var/lib/wick`, mode 0700 | README |
| First start | `wickd password` (the owner's admin password), the listen address in `/etc/wick/wickd.json`; then wickd adopts what each job's way sees running and saves it; **observe mode** is the default: it looks and plans, changes nothing until `"mode": "apply"` | README; architecture A28 |

So wick is already "a binary and a service". **One-step install** took about a dozen
commands from the README by hand. Three ways to make it one step were compared; (a) is
built:

| | (a) `wickd install` | (b) a `.deb` package | (c) an image recipe |
|---|---|---|---|
| What it is | A subcommand of the same binary: shows the steps as a plan (account, folders, units, first-guard files, NetworkManager drop-in, `systemctl enable`), runs them on "yes" | `wick-router_<version>_arm64.deb`: the binary, the units and the files; its `postinst` makes the account and enables the units | A per-device firmware image: OpenWrt's ImageBuilder with wickd, its init scripts and a first-start config added (section 5) |
| Where it works | Any Linux with systemd: the board, Raspberry Pi OS, Debian, Ubuntu | Debian family only (the board, Raspberry Pi OS) | Each router model it is made for; the DD-WRT drop-in itself |
| Needs to build | Nothing new: the units are already in the repo and a test keeps them equal to the ways' declarations; they would be built in with `include_str!` | A `.deb` is an `ar` archive of three files; `ar` and `tar` are on this Mac [measured: `which`], so no packaging tool needs installing [estimated: not tried] | The ImageBuilder for each target (100 to 210 MB each, section 11) |
| Upgrades | `wickd install` again with the new binary | `apt`, which the software job already drives (signed releases first, parity #99) | `sysupgrade` (OpenWrt), keeping settings |
| Risk | Root code in the binary, only when run by hand | Maintainer scripts run as root at install | A wrong image can need the bootloader's recovery |

**Built: (a)** `wickd install` (F-55, `server/src/install.rs`): the plan alone, `--apply` takes the steps, run again to upgrade; with no `br-wick` it leaves the first guard off (DOC-2).
**Proposal (to decide):** (a) `wickd install` first, because it is the one step
every other route calls: the `.deb`'s `postinst` and an image's first boot would both run it.
Then (c) per device for the DD-WRT drop-in (it needs downloads, section 11), and (b) once
releases are signed. One more piece (c) needs and (a) does not: OpenWrt starts services with
**procd**, not systemd, so the five units become procd init scripts there, and the boot stages
(firewall before the network, the rest after) map to procd start priorities [estimated].

**On a Raspberry Pi.** Raspberry Pi OS (Bookworm) uses NetworkManager as its default network
controller [published: S36, "is now the default network controller for Bookworm, replacing the
previous system, dhcpcd"], and systemd, like the board. So route (a) or (b) is how wick would
come nearest to "work out of the box" on a Pi with the ways it has today [estimated: not tried
on a Pi]. Two things stand between today and that promise [published, this repo]: wick's first
guard closes SSH on a fresh Pi, which has no home bridge `br-wick` (the Pi page's section 4a
gives the safe order); and a **Pi 4**, 400, CM4, 3B+ or Zero 2 W cannot serve the pages over
HTTPS (open item O30), so there they are reached only on loopback or over Tailscale. Only the
**Pi 5** and CM5 serve HTTPS. The Pi is a target next to the DD-WRT routers in section 6; its
own facts (model, radio, antennas, ports) are on `docs/boards/raspberry-pi.md`.

---

## 3. Where wick stands against a DD-WRT router today

| Fact | Source |
|---|---|
| Every job built, each with one or more ways (the counts, made from the code: `docs/engineering/concepts.md`) | concepts.md [published, this repo] |
| 80 % of 95 checklist rows DD-WRT offers (integration's count, after round 3); the round-3 judge: 77 % on the same rows (73 % on the judge's own 145) | parity.md 3.3 [published, this repo] |
| 68 DD-WRT menu items: 48 reach a job (15 of them as a place holding several jobs), 20 not planned | parity.md 3.1, `layouts/tabs.json` [published, this repo] |
| The board: Ubuntu 24.04 arm64, NetworkManager 1.46, hostapd 2.10, nftables 1.0.9, dnsmasq; no switch chip; one built-in radio that lists only `managed` and `AP` | parity.md part 0 [published, this repo] |
| Six checklist rows wait for the "way out of NetworkManager's shared mode" (doors, DMZ, hairpin, 1:1 NAT, WireGuard for phones, forward rules) | parity.md 3.3 [published, this repo] |

The last row matters here: on a router image without NetworkManager (section 5), those six rows
are not blocked at all, because wick owns the home network's address sharing itself
[estimated].

---

## 4. The hardware layer: what changes per router model

Everything wick does sits on top of these. The jobs and ways do not change per model; this
layer does.

| Part | What it is (plain) | Expert detail | Where it comes from |
|---|---|---|---|
| Kernel | The core of the operating system | Linux built for the SoC, with the router's patches (OpenWrt 25.12.6 uses Linux 6.12 [published: S6, revision r33311, kernel 6.12.112]) | the base system (section 5) |
| Drivers | The programs that talk to each chip | Radio drivers (ath9k, ath10k, ath11k, mt76), the Ethernet MAC, the switch, flash (NAND/NOR, UBI) | kernel modules (`kmod-*`) |
| Device tree | A map of which chip is wired to which pin | DTS per model (ARM and MIPS); x86 finds its hardware itself | OpenWrt's `target/linux/<target>/dts/` [estimated] |
| Flash layout | Where on the memory chip each part lives | Partitions: bootloader, its settings, radio calibration (`art`), kernel, root file system, overlay; NAND devices use UBI volumes [estimated] | per model, in the image recipe (S15) |
| The switch | The chip behind the four LAN ports | DSA (`lan1`…`lan4`, `wan` as Linux interfaces) on current OpenWrt targets; the board has no switch chip | the kernel (DSA driver) [estimated] |
| Radio calibration | Numbers measured in the factory that make each radio legal and strong | ath10k/ath11k board data and pre-calibration, read from the `art` partition by the driver or a hotplug script | per model [estimated] |
| LEDs and buttons | The lights and the reset button | `/sys/class/leds`, `gpio-keys` input events; the reset button usually starts failsafe or a factory reset | per model; today "not planned" in wick (`lights-and-pins`, section 8 proposes it) |
| Image format | The file the flashing tool accepts | DD-WRT's upgrade page takes a TRX-wrapped image; vendor pages take their own (`.img`, `.chk`); OpenWrt has `factory` and `sysupgrade` images | sections 7 and 9 |
| Recovery | How to fix a router that does not start | Bootloader TFTP, serial console, OpenWrt failsafe | per model (section 6) |

**What DD-WRT's upgrade page accepts.** DD-WRT ships two images per model: `factory-to-ddwrt`
to go from the vendor's firmware to DD-WRT, and a `webflash`/`webupgrade` file to upgrade an
installed DD-WRT [published: S18]. The `write` tool behind the page refuses a file without a
TRX header ("Bad trx header"), checks the TRX checksum and that the image fits the partition
[published: S19, read for behaviour only]. On the DL-WRX36 the webflash file is exactly 28 bytes
longer than the factory file, the size of a TRX header [estimated from S17's sizes]. So an
OpenWrt (or wick) image put on that page is refused and the router comes back as DD-WRT; users
report exactly that on the Archer C7 and the R7800 [published: S20, S21].

---

## 5. The base system: three options

wick is the programs that decide; it still needs a kernel, a C library's programs (`ip`,
`nft`, `hostapd`, `dnsmasq`, `iw`, `tc`), a service manager and an image format. Three bases:

| | (a) OpenWrt's base | (b) Buildroot | (c) Debian family (like the board's Ubuntu) |
|---|---|---|---|
| Device support | Hundreds of routers, each with its DTS, flash layout, image formats and recovery notes; current stable 25.12.6 (2026-10-18) [published: S6] | Mainline kernel and generic boards; no per-router image formats or DTS beyond what mainline has [estimated] | No consumer router officially; the Turris Omnia "needs a custom non-Debian Linux kernel" [published: S33] |
| Size | x86/64 combined image 12,014.7 KB; R7800 sysupgrade 8,110.5 KB; Archer C7 v5 sysupgrade 7,232.3 KB [published: S7] | Smallest possible (only what is chosen); tarball 6.0 MB xz [published: S32] | A minimal arm64 userland is 30,198,034 bytes compressed with no kernel or init [published: S33]; a bootable system is hundreds of MB [estimated] |
| What wick needs, available? | `nftables` 1.1.6, `hostapd`/`wpad`, `dnsmasq-full` 2.93, `ip-full` 6.18.0, `iw` 6.17, `tc-full` 6.18.0, `ppp` 2.5.2, `wireguard-tools`, `chrony` 4.8 are all packages [published: S8]. No NetworkManager, no systemd: netifd, UCI, ubus, procd, firewall4 instead [published: S9] | Everything must be configured and built by us; Rust is supported for aarch64 and ARMv7 musl, not MIPS [published: S32] | Everything wick uses today, unchanged |
| Upgrades | `sysupgrade` keeps settings by default; `-T` tests an image without flashing [published: S10] | None built in: "binary packages … are not necessary, and potentially harmful" [published: S32] | `apt` (the software job's way today) |
| Upkeep | Security fixes from OpenWrt's releases; 24.10 still gets limited fixes [published: S6] | Every CVE is ours to follow [estimated] | Debian's or Ubuntu's |
| Licence duties | GPL sources: OpenWrt publishes its tree and source tarballs (git.openwrt.org, sources.openwrt.org) and each target's `config.buildinfo` [published: S34] | Ours to collect and publish [estimated] | The distribution publishes sources; an image we ship is still ours to answer for |

**Inside (a), two ways for wick to work:**

- **(a1) Drive netifd and UCI.** New ways that write `/etc/config/network`, `wireless`, `dhcp`
  through `uci` and reload with `ubus`. OpenWrt's own config stays the truth; LuCI still works.
  Every networking job needs a new way, and two owners (wick and UCI) describe one router.
- **(a2) Own the networking.** wick runs the programs it already speaks (`ip`, `nft`,
  `hostapd`, `dnsmasq`, `iw`, `tc`, `wg`) directly, and the image leaves out what would fight
  it (`firewall4`, `odhcpd`, netifd's LAN/WAN config: netifd keeps only loopback)
  [estimated]. Most of wick's ways already work this way; the ones that drive NetworkManager or
  systemd need a plain way beside them (section 6's table is that list). It is what
  architecture O1 already says: one link owner.

**GPL duties when shipping an image** [published: S34]. The kernel and BusyBox are GPLv2: whoever
ships an image must give "the complete corresponding machine-readable source code", including
"the scripts used to control compilation and installation", or a written offer "valid for at
least three years"; passing on someone else's offer is allowed only for non-commercial copies
(GPLv2 section 3). BusyBox asks for "the exact same source tree" and the build `.config`.
wickd stays **MIT/Apache-2.0**: putting a separate program next to GPL ones on one storage
medium "does not bring the other work under the scope of this License" (GPLv2 section 2), and
programs that talk through pipes, sockets and command lines are separate programs (GPL FAQ,
mere aggregation). A144 already keeps GPL-only libraries (libnftnl) behind their program
(`nft -f`) for the same reason. In practice: keep, for three years, the exact OpenWrt release's
source tarballs and our ImageBuilder recipe next to every image we publish [estimated].

**Recommendation: (a2), OpenWrt's base with wick owning the networking.** OpenWrt carries
exactly the part that changes per model (kernel, DTS, flash layout, image formats, sysupgrade,
recovery notes) for most DD-WRT routers with open radio drivers; wick keeps the part it is
built for. (a1) can come later as a second way for owners who want LuCI beside wick. (b) would
make every model's hardware layer ours to write. (c) stays the base for computers that act as
routers (the board, a Raspberry Pi, a PC), not for flashed routers.

---

## 6. Devices

### 6.1 Rust on router CPUs

| Rust target | Tier [published: S1] | Routers |
|---|---|---|
| `x86_64-unknown-linux-musl` | 2 with host tools | PCs, PC Engines APU2, x86 mini-routers (an APU2's Jaguar cores lack AVX2, BMI2 and ADX, so TLS there runs on the pure-Rust RustCrypto fallback, chosen at start: slower, pre-release, OQ-13) |
| `aarch64-unknown-linux-musl` | 2 with host tools; **installed on this Mac** [measured: `rustup target list --installed`] | the board, DL-WRX36, MX4200, E8450, Raspberry Pi 4 and 5, OpenWrt One |
| `armv7-unknown-linux-musleabihf` | 2 (no host tools) | R7800, EA8500 (Krait), WRT3200ACM (Cortex-A9), R7000 and RT-AC68U (Cortex-A9) |
| `mips-unknown-linux-musl`, `mipsel-unknown-linux-musl`, `mips64-unknown-linux-muslabi64` | **3** | Archer C7 (QCA9558/QCA9563, MIPS 74Kc, big-endian), MT7621 routers (R6220, R6350; MIPS 1004Kc, little-endian) |

**Yes, the MIPS targets are tier 3.** The compiler team agreed to "Drop MIPS to tier 3" in
July 2023 because "the existing tier 2 MIPS targets are causing problems in our CI" (LLVM bugs,
no maintainers) [published: S2]; Rust 1.72.0 (2023-08-24) "demoted `mips*-unknown-linux-gnu*`
targets from host tier 2 to target tier 3", and the musl ones were formally demoted for 1.75.0
[published: S3, S4]. Tier 3 means no official builds of the standard library: a MIPS router needs
a nightly compiler and `-Zbuild-std` [published: S1, S5]. The gates (`scripts/check.sh`) pin a
stable compiler (1.100.0), so a MIPS build would be outside them [measured: `rustc --version`].

### 6.2 Common DD-WRT routers

Flash and RAM against wick: the binary was 6,949,472 bytes at `640be66` (2.69 MB with xz; the README gives the last size) and the idle memory budget
is 20 MB [measured, section 2]; OpenWrt's own image is 6 to 13 MB on these models [published:
S7].

| Router | CPU, Rust tier | Flash / RAM | Radios, driver | OpenWrt target; DD-WRT | Fits wick? | Recovery |
|---|---|---|---|---|---|---|
| **Netgear R7800** | IPQ8065, 2× Krait 1.7 GHz, ARMv7: tier 2 | 128 MiB NAND / 512 MiB | 2× QCA9984: **ath10k** | ipq806x/generic, 25.12.6; DD-WRT yes | yes, easily [estimated] | bootloader TFTP: hold reset at power-on, `tftp 192.168.1.1`, put the factory image [published: S24, S21]; serial GND/RX/TX/3.3 V at 115200 [published: S25] |
| **Dynalink DL-WRX36** | IPQ8072A, 4× Cortex-A53 2.2 GHz: aarch64 tier 2 | 256 MB NAND / 1 GB | QCN5024 + QCN5054: **ath11k** | qualcommax/ipq807x, 24.10 and 25.12.6; DD-WRT yes | yes [estimated] | U-Boot from USB or TFTP over serial, then `ubiformat` both slots [published: S27] |
| Linksys MX4200 v1 | IPQ8174, 4× 1.4 GHz: aarch64 tier 2 [estimated core] | 512 MiB NAND / 512 MiB | QCN5024 + 2× QCN5054: ath11k | qualcommax/ipq807x, 24.10+; DD-WRT yes (v1, v2) | yes [estimated] | not looked up |
| Linksys EA8500 | IPQ8064, 2× Krait 1.4 GHz: ARMv7 tier 2 | 128 MiB NAND / 512 MiB | 2× QCA9980: ath10k | ipq806x/generic; DD-WRT yes | yes [estimated] | not looked up |
| Linksys WRT3200ACM | Armada 385, 2× Cortex-A9 1.8 GHz: ARMv7 tier 2 | 256 MiB NAND / 512 MiB | 88W8964: **mwlwifi** (open, unmaintained [estimated]) | mvebu/cortexa9; DD-WRT yes | flash and RAM yes; the radio is the risk | not looked up |
| Linksys E8450 / Belkin RT3200 | MT7622, 2× Cortex-A53: aarch64 tier 2 | 128 MiB SPI-NAND / 512 MiB | MT7622 + MT7915: **mt76** | mediatek/mt7622; **no DD-WRT folder** in build r66850 | yes, but not a DD-WRT router [published: S17] | not looked up |
| TP-Link Archer C7 v2 / v5 | QCA9558 / QCA9563, MIPS 74Kc: **tier 3** | 16 MiB NOR (15,360 KiB for the image) / 128 MiB | SoC radio ath9k + QCA9880 ath10k | ath79/generic; DD-WRT yes | flash: about 8 MB left after OpenWrt's 7.2 MB (15,360 KiB for the image), so wick fits at its size of `640be66` (2.7 MB with xz, section 2) [estimated; a bigger binary changes this sum]; RAM yes; the CPU tier is the problem | TFTP: PC at 192.168.0.66, file `ArcherC7v5_tp_recovery.bin` for a **v5**; for a **v2** the file's name was not found in a source read [unverified: look it up for your hardware version before you flash], hold reset ~15 s [published: S26] |
| Netgear R6220 / R6350 | MT7621, MIPS 1004Kc: **tier 3** | 128 MiB NAND / 128 MiB | MT7603 + MT7612/MT7615: mt76 | ramips/mt7621; DD-WRT yes | flash and RAM yes; the CPU tier is the problem | not looked up |
| PC Engines APU2 | AMD GX-412TC, x86_64: tier 2 | mSATA, SD / 2 or 4 GB | none built in; mini-PCIe ath9k/ath10k cards [estimated driver] | x86/64 generic; DD-WRT x86-64 builds | yes | serial 115200 8N1, boot from USB or SD [published: S29]; the SoC is end of life [published: S29] |
| Netgear R7000, Asus RT-AC68U | BCM4709/BCM4708, Cortex-A9: ARMv7 tier 2 | 128 MiB / 256 MiB | 2× BCM4360: **no working open driver** | bcm53xx: no Wi-Fi; DD-WRT yes (closed `wl`) | no Wi-Fi | — |
| Linksys WRT54G | BCM4712, MIPS: tier 3 | 4 MiB / 16 MiB | b43 or closed `wl` | last OpenWrt 10.03.1 (v1–v4) | **no** | — |

Sources for this table: OpenWrt's image Makefiles and release listings (S7, S15), WikiDevi
(S16), DD-WRT's download tree (S17), and the pages named in the Recovery column. Flash, RAM and
CPU are [published] unless marked.

### 6.3 Which classes are out, and why

1. **Closed Broadcom radios** (R7000, RT-AC68U, most Netgear "Nighthawk" and Asus AC routers):
   the BCM4360 has no open driver that works ("Both wireless radios are unsupported (no FOSS
   driver support)" [published: S30]); without an nl80211 driver there is nothing for hostapd to
   drive, so wick's wireless network has no way. An experimental `b43-next` driver appeared in
   late 2026, not merged in OpenWrt [published: S30]. Out until that lands.
2. **Too little flash or RAM** (4/32 and 8/64 devices, the WRT54G): OpenWrt itself left 4/32
   after 19.07 and needs 8/64 since 21.02, and its base image grows each release (6,016 kB in
   23.05.6 to 6,976 kB in 25.12.2 on one ath79 board) [published: S12, S13, S14]. Out.
3. **MIPS CPUs** (Archer C7, every MT7621 router, most older Atheros routers): Rust tier 3
   (section 6.1). Not out for ever, but out of the gates: possible with a nightly compiler,
   outside `check.sh`, and never as a first target.
4. **Unmaintained open drivers** (mwlwifi on the WRT3200ACM): in, with a warning [estimated].

### 6.4 First targets (recommendation)

1. **x86_64 generic** (OpenWrt x86/64 image; any PC or an APU2 with an ath10k or mt76 card).
   Why first: it can be tested in a virtual machine before any router is touched, recovery is
   "write the disk again", DD-WRT also ships x86-64 builds [published: S17], and nothing about it
   is model-specific, so it tests section 5's base and section 6.5's work list alone. Cost:
   installing one Rust target (section 11).
2. **Netgear R7800** as the first ARM router. Why: the most common DD-WRT router with open
   radios (ath10k), 128 MiB NAND and 512 MiB, an ARMv7 tier-2 target, and the best-documented
   way across and back: the bootloader's TFTP recovery with a button, no soldering, both
   directions (section 9).
3. Then **DL-WRX36** for Wi-Fi 6 (ath11k) on aarch64, the board's own Rust target, once a serial
   adapter is at hand (its recovery needs one).

**Raspberry Pi**, next to these, at plan level: a Pi 4 or 5 is aarch64 (the Rust target already
installed) and runs Raspberry Pi OS with NetworkManager and systemd [published: S36]. A **Pi 5**
(or CM5) takes wick as a service with today's ways (section 2, routes (a) or (b)), in the safe
order of the Pi page's section 4a. A **Pi 4** takes it only with its pages on loopback or
Tailscale: wickd refuses HTTPS on its chip (O30) [published, this repo]. OpenWrt also has Pi 4 and 5
targets (`bcm27xx/bcm2711`, `bcm2712`) [published: S37] for an image like the routers'. Its radio,
ports and antennas: the board member's `docs/boards/raspberry-pi.md`.

### 6.5 Per job: what each way needs, and the way it needs on the recommended base

What each way may run or needs installed, read from its declaration (`WayAbout::needs`,
`reads`, `changes`) on 2026-12-01 [measured: a throwaway test listed them]. "Board only" means
NetworkManager (`nmcli`), systemd (`systemctl`, `timedatectl`, `hostnamectl`, `journalctl`,
`resolvectl`, `systemd-run`), `apt` or OpenSSH, none of which an OpenWrt image has. The last
column is the work list for (a2) [estimated, each to be built and tested].

| Job | Its ways today | Board-only needs | On OpenWrt (a2): the way it needs |
|---|---|---|---|
| uplink | cable, pppoe, wifi-client (all `nmcli`) | NetworkManager | **new** `ip-dhcp` (cable: `udhcpc` or `odhcpc`, a fixed address with `ip`), `pppd` (pppoe, the `ppp` package), `wpa-client` (wpa_supplicant from `wpad`) |
| home-network | nm-bridge, nm-routed | NetworkManager, `systemctl` | **new** `ip-bridge` (`ip link add type bridge`, DSA ports as members); routed by default, so NW3-01 disappears |
| wireless-network | hostapd; nm-hotspot | hostapd way: `systemctl` to restart hostapd; nm-hotspot: all | **adapt** hostapd: start through procd instead of systemd (a service-manager seam); nm-hotspot not offered |
| guest-network | nftables | `systemctl` | adapt: service seam; `/etc/nftables.conf` not used |
| ipv6 | nm-dnsmasq | NetworkManager | **new** `dnsmasq-ra` (dnsmasq's `enable-ra` and DHCPv6), `odhcp6c` for the uplink's prefix |
| tunnel | wireguard-nm; tailscale | NetworkManager | **new** `wg` (`wireguard-tools`, `ip link add type wireguard`); tailscale as is (a large package [estimated]) |
| address-pool | nm-shared; dnsmasq (+ `wick-dnsmasq@` systemd unit) | NetworkManager; the unit | adapt dnsmasq: its own instance under procd; leases at OpenWrt's path |
| name-lookup | upstream; resolved-dot | NetworkManager, `resolvectl`, `timedatectl` | adapt upstream to dnsmasq's own file; **new** DNS over TLS way (stubby, or dnsmasq to a local DoT proxy) |
| blocklist | dnsmasq-hosts | NetworkManager's dnsmasq folder | adapt: wick's own dnsmasq folder; `curl` or `uclient-fetch` |
| hosting | nm-dnsmasq-curl | NetworkManager | adapt: wick's dnsmasq folder |
| road-map, road-rules | iproute2 | none, but `ip -j` (JSON) | `ip-full` (BusyBox `ip` has no `-j` [estimated]) |
| load-balancing | route-metric | `nmcli` | adapt: metrics with `ip` directly |
| traffic-shaping | cake, htb-fq-codel | none | `tc-full`, `kmod-sched-cake`; `modinfo` from OpenWrt's kmod tools [estimated] |
| gatekeeper | nftables | `journalctl`, `nmcli` | adapt: `logread` for drops; `firewall4` left out of the image |
| door-forwarding, address-sharing (wick-table), usage, access-rules | nftables / wick-table / nft-counters / nftables | NetworkManager's dnsmasq files (paths); access-rules: `systemctl`, `timedatectl`, `nmcli` | adapt paths; the shared-mode refusals go away |
| devices | neighbours | NetworkManager's lease path | adapt: wick's dnsmasq leases |
| diagnostics | tools | `nmcli`, `resolvectl`, `tracepath` | adapt: BusyBox `ping`/`traceroute`, `iputils-tracepath` [estimated] |
| health-checks | native-probes | `systemctl` | adapt: service seam |
| system | systemd | `hostnamectl`, `timedatectl`, `journalctl`, `systemctl`, `rsyslogd` | **new** `busybox-system`: hostname in `/proc/sys/kernel/hostname`, zone in `/etc/TZ`, `logread`, remote log through `logd` [estimated] |
| time-server | chrony | `systemctl` | adapt: `chrony` package under procd |
| software | apt | `apt-get`, `systemd-run` | **new** `apk` (25.12 uses apk [published: S6/S8]) and **new** image upgrade (`sysupgrade -T` then `sysupgrade`) |
| board | kernel-files | none: it reads `/proc`, `/sys`, `config.txt`, `iw phy` and `ip -j link`, and changes nothing | as is, with `iw` and `ip-full` in the image [estimated] |
| backup | gpg, plain | `gpg`, `install` | `gnupg2` package or plain; BusyBox `install` [estimated] |
| schedules | systemd-timers; wickd-clock | `systemctl`, `timedatectl` | wickd-clock as is (needs only `date`); a `crond` way optional |
| admin-access | wickd | `sshd` (OpenSSH) | **new** dropbear way (OpenWrt's SSH server), or the `openssh-server` package |
| wickd itself | systemd units, root helper | systemd | procd init scripts for the helper, the two boot stages and wickd (written, untried: 6.6); the helper's `ReadWritePaths` sandbox becomes procd's jail options [estimated] |

**Count:** of the 29 jobs in this table, about 9 need a new way, about 14 need an adapted way (a
path, a service seam), and 6 work as they are (road-map, road-rules, traffic-shaping, usage's
link counters, schedules' own clock, board) [estimated from the table]. The one piece many jobs share is a
**service-manager seam** (built, in part: 6.6): ways used to call `systemctl` directly; on procd they
need `/etc/init.d/<name> start|stop|restart`. The seam is `packages/router/src/programs/service_manager.rs`
(A33, one file). It knows systemd, procd and DD-WRT, and finds which one a router has by looking
for files. What is still to do is in 6.6.

### 6.6 The service-manager seam and the init scripts

**The seam** (`programs/service_manager.rs`). One file names how a service is started, stopped,
restarted, reloaded and switched on at boot, for each init system:

| Action | systemd | procd (OpenWrt) | DD-WRT |
|---|---|---|---|
| start / stop | `systemctl start\|stop <unit>` | `/etc/init.d/<name> start\|stop` | `startservice <name>` / `stopservice <name>` |
| restart | `systemctl restart <unit>` | `/etc/init.d/<name> restart` | `service <name> restart` |
| reload | `systemctl reload <unit>` | `/etc/init.d/<name> reload` | none: refused with a sentence |
| enable, disable (at boot) | `systemctl enable\|disable <unit>` | `/etc/init.d/<name> enable\|disable` | none: its startup scripts in `/jffs/etc/config` run at boot, so a service is switched on by putting its script there; refused with a sentence |
| enable now, disable now | `systemctl enable\|disable --now` | two calls: `enable` then `start`, `disable` then `stop` | as above |
| is it running | `systemctl show -p ActiveState` | `ubus call service list '{"name":"<name>"}'` | cannot tell (never read as "no") |

Procd's own `status` and `enabled` words exit non-zero for "stopped" and "not enabled", which the
machine reports as a failure, so "stopped" and "could not ask" would look alike; that is why
procd is asked through `ubus`, which exits 0 and prints `{}` for a service it does not hold.

**Finding the manager** is `probe`, which is given a way to ask "is this file there": OpenWrt if
`/sbin/procd` or `/etc/openwrt_release` exists; DD-WRT if `/usr/sbin/nvram` exists and so does
`/etc/dd-wrt_version` or `/tmp/loginprompt`; otherwise systemd (the board). `linux::service_manager(root)`
gives it a real folder, so a test can build a made-up root. **The DD-WRT marker files are
[estimated]**: nobody has looked at a router for them yet.

A service name that would be part of a path or an argument is checked first, on every path:
letters, digits and `- _ . @`, not empty, not starting with `-` or `.`. `../../bin/sh` is
refused, not run. `Manager::commands` and `Manager::state` check for systemd too, and
`service_manager::systemd` (the call the moved callers make) turns a bad name into a
`wick-refused-service-name` command that no way declares: the plan is refused where plans are
checked, and the refusal says why, instead of a name such as `-x` reaching `systemctl` as an option.

**Callers moved onto the seam** (they call `service_manager::systemd(Action, unit)`, which gives the
exact text they always gave, so nothing on the board changes): hostapd's restart, stop and start;
the address pool's dnsmasq enable, disable and restart (`programs/dnsmasq.rs`) and its restart and
reload in the job; rsyslog's restart; the wireless job's restart; the time server's chrony restart;
name lookup's resolved and timesyncd restarts; the schedules job's timer enable, disable and restart.

**Callers left, and why** (still `systemctl` by name):

- *Which manager to use (not done).* The moved callers always pick systemd, because no way learns
  its manager yet. `linux::service_manager(root)` finds it, but nothing calls it at startup: every
  job's `concept()` takes no argument, the way types are unit structs (`Hostapd`, `Chrony`), and
  the program files' builders (`hostapd::restart`, `dnsmasq::enable_pool_unit`, `rsyslog::restart`)
  take only a name. Threading it means one fact each job's `looks` reads and passes to `plan`, or a
  `Manager` held by each way and built in `registry.rs`, for all of the 17 call sites listed above,
  plus the OpenWrt names (`hostapd`, not `hostapd@wlp3s0.service`). Not started: it touches every
  job, and the lanes that own `init/` and the installer move at the same time.
- *The allowances (the matcher is ready, the declarations are not).* A way declares
  `Allow::Program { program: "systemctl", args: [...] }` (`programs/hostapd.rs`,
  `programs/dnsmasq.rs`, `programs/rsyslog.rs`, `programs/sshd.rs`, and the jobs'). The program
  word is now matched like a file path (`core/src/declare.rs` `allows_program`), so
  `Allow::Program { program: "/etc/init.d/wick-dnsmasq-*", args: ["restart"] }` allows that service's
  script and no other, and DD-WRT's `service wickd restart`, `startservice <name>` and
  `stopservice <name>` are written with the same words (test
  `a_service_script_is_allowed_one_service_at_a_time`). What is left: writing the procd and DD-WRT
  `Change` beside each `systemctl` one in the constants shared by many jobs; it has no use until a
  way learns its manager (the item above), and is done with it.
- *Reads of a unit's state:* `systemctl::active_state` and `running`, used by monitoring, the pool,
  chrony, the home network, the guest network, the health checks and the software job. The seam has
  the question for procd (`Manager::state`, `running`); the readers still ask systemd's.
- *Not service verbs:* `systemctl daemon-reload` and `list-units --type=timer` (the schedules job),
  `systemctl reboot` (the system job), `try-reload-or-restart ssh.service` (`programs/sshd.rs`).
- *The installer:* `server/src/install.rs`, `install/links.rs`, `install/uninstall.rs` and the mask
  check in `boot.rs` use `/usr/bin/systemctl` with absolute paths and systemd's mask (a unit linked
  to `/dev/null`), which has no twin on the other two.

**The init scripts** (`init/openwrt/`, `init/dd-wrt/`; POSIX `sh`). Each mirrors one of the
systemd units in `server/systemd/` and says which in its first lines.

| What | systemd unit | OpenWrt (procd), `/etc/init.d/` | DD-WRT, `/jffs/etc/config/` |
|---|---|---|---|
| root helper | `wick-helper.service` | `wick-helper`, START=17 (before the firewall, 19, and the network, 20). A procd instance, respawns after 2 s. Makes `/run/wick` and `/var/lib/wick-helper` | `wick-helper.startup`, run at start. A small loop restarts it after 2 s. Links `/etc/wick` to `/jffs/wick/settings` (DD-WRT's `/etc` is made again at every boot) |
| boot stage 1: the firewall the owner kept | `wick-apply-kept.service` | `wick-apply-kept`, START=18. Runs to the end as user `wick` before the next script starts | `wick-apply-kept.firewall`, run each time DD-WRT builds its firewall |
| boot stage 2: roads and queues | `wick-apply-kept-network.service` | `wick-apply-kept-network`, START=30, and the hotplug hook `hotplug-iface-wick-apply-kept-network` | `wick-apply-kept-network.wanup`, run each time the connection comes up |
| wickd | `wickd.service` | `wickd`, START=95. A procd instance as user `wick`, respawns after 5 s, 75 s to stop | `wickd.startup`. A loop restarts it after 5 s; stop waits up to 75 s |

Both stages do nothing without `/etc/wick/wickd.json`, stop a run past the unit's time limit (60 s,
300 s), run as `wick` with `umask 077` (the unit's `UMask=0077`), and log a failure without stopping the
boot. On OpenWrt the first stage waits up to 10 s for the helper's socket by design (it must finish before
the network starts). On DD-WRT both stages wait for the socket in the background, up to 180 s, one waiter at
a time, so the kept firewall is still put back when the helper's startup script runs after the `.firewall`
file. wickd waits up to 20 s for the socket inside its own supervised command, not in `start`, so the boot
goes on. The helper makes `/etc/wick` and `/var/lib/wick` (0700, owned by `wick`; `/var` is memory, so the
second is made at every boot), and removes a socket from an earlier run when it starts (and when it stops),
so "the socket is there" means "this helper made it". On OpenWrt wickd has `STOP=5` and the helper
`STOP=10`: a lower number stops first, so wickd's 75 s drain ends before the helper goes. OpenWrt's second
stage is not "after START=30": its init script runs it only when a default route exists, and
`/etc/hotplug.d/iface/90-wick-apply-kept-network` runs it once per boot on the first interface that comes
up with a default route. The DD-WRT loops give up after 5 runs in a row that end within 10 s, say so (system
log, output, `status` prints "failed: ..."), and clear the tracked process id when the program ends.
The first guard (`wick-first-guard.service`) has no script yet.

**What is tested here:** each script is read by `sh -n` and, when installed, `shellcheck`
(`server/tests/init_scripts.rs`); the test also checks that each names the unit it mirrors, runs the
same stage, and uses the same socket and folders. No script has been run.

**Untested until the owner runs it on the router:**

- Everything a script does on a router: procd's params (`user`, `respawn`, `term_timeout`,
  `no_new_privs`; an older procd may ignore the last two), BusyBox `su -s` and `timeout` for the
  stages, that `su -c exec` keeps the program as one process on DD-WRT.
- That DD-WRT runs `.startup`, `.firewall` and `.wanup` files in the order and at the moments
  assumed, and that a `.firewall` run may come before the helper is up.
- The user `wick`. The packages make it (docs/install.md): OpenWrt's package writes the account into
  `/etc/passwd` and `/etc/group`; on DD-WRT `wick-0-user.startup` keeps the account in
  `/jffs/wick/account` and adds it back at each start (DD-WRT rebuilds `/etc/passwd` at every boot), and
  every DD-WRT script runs it when the user is missing, so file-name order does not matter. `wickd install`
  is systemd's and is not used here: the scripts' messages point at the package. A DD-WRT script whose user
  cannot be made fails with a message instead of looping.
- The unit sandboxes (`ProtectSystem`, `CapabilityBoundingSet`, `SystemCallFilter`, ...) have no copy
  yet. procd's jail options could take part of them; which folders to allow is not worked out.
- Where state lives. `/var` is memory on both OpenWrt and DD-WRT, so `/var/lib/wick` (the journal,
  undo record, backups) is lost at reboot, while writing it to flash wears the flash. wickd's paths
  are fixed in code today; this needs an owner decision.
- Binary paths: `/usr/local/bin/wickd` on OpenWrt, `/jffs/usr/local/bin/wickd` on DD-WRT (its root
  is read-only).

---

## 7. The way across: from DD-WRT to wick

| Route | Works? | Per model |
|---|---|---|
| DD-WRT's upgrade page with a wick image | Only with a TRX-wrapped image laid out as DD-WRT lays out its own (the page writes the payload to the `linux` partition after the TRX checks) [published: S19]; an OpenWrt-style image is refused [published: S20, S21]. Making such an image per model is possible but per-model engineering [estimated] | later, model by model |
| The bootloader's recovery (TFTP) with the wick factory image | Yes, as for OpenWrt: R7800 (button + TFTP) [published: S22, S24]; Archer C7 (TFTP, fixed file name) [published: S26] | the first route |
| DD-WRT's shell: `mtd -f write <image> linux` | Reported to work for TP-Link models with OpenWrt images [published: S20, S23] | possible, riskier (no checks) |
| x86: write the disk | Always | any PC |

**Before flashing, in this order:** (1) on DD-WRT, take the settings off (Administration ›
Backup gives `nvrambak.bin`; or `nvram show` in Administration › Commands); (2) write down the
model and its DD-WRT build; (3) flash wick by the route above; (4) on wick's first start, set the
admin password, then open **Backup › Bring your settings across from DD-WRT** (`/import/dd-wrt`)
and give it the file; (5) apply the plans one by one, in the order shown (section 10).

## 8. The parity gaps for a drop-in claim

"Needed" means a DD-WRT owner who used it loses something real after flashing; "later" means
useful but not needed to keep a home working; "never" means rightly left out, with the reason.

### 8.1 The 20 DD-WRT menu items not planned (`tabs.json`)

| # | DD-WRT item | Class | Why, and the proposal |
|---|---|---|---|
| 1 | Wireless › SuperChannel | never | It unlocks channels outside the country's rules: against radio law |
| 2 | Wireless › WiMAX | never | No WiMAX hardware; the technology is retired |
| 3 | Wireless › WDS | **needed** (per model) | A DD-WRT owner who links two access points by WDS loses the link. Proposal: a `wds` section on radios whose `iw phy` lists 4-address mode (ath9k, ath10k and mt76 usually do [estimated]); off by default; never on the board's radio |
| 4 | Services › FreeRADIUS | never (in the router package) | Enterprise Wi-Fi to a RADIUS server elsewhere is built; a server belongs in another package |
| 5 | Services › PPPoE Server | never | An internet provider's job |
| 6 | Services › USB | **needed** (owners who use it) | USB drives and printers on routers with USB ports. Proposal: the storage package the architecture plans ("later packages plug into the same server"), first a USB drive shared on the home network |
| 7 | Services › NAS | **needed** (same) | Same package as #6 |
| 8 | Services › Hotspot | later | A captive portal; the guest network is walled without one |
| 9 | Services › Nintendo | never | A vendor service |
| 10 | Services › Milkfish | never | A vendor service |
| 11 | Services › Ad Blocking (Privoxy) | never | Blind to HTTPS; the Blocklist does the job by name |
| 12 | NAT / QoS › Port Triggering | never | Any device at home could take the door; door forwarding to one named device covers it |
| 13 | NAT / QoS › P2P | later | A download client belongs to a media package |
| 14 | Administration › Sysctl | never | Free-form kernel settings skip check and plan |
| 15 | Status › Sputnik | never | A defunct vendor service |
| 16 | Status › Sys Info | never | A page without login tells strangers about the router |
| 17 | Status › Activate | never | A licence page; wick needs no activation |
| 18 | Status › My Page | never | Free-form |
| 19 | Status › GPIO I/O | **needed** (as the hardware layer) | The reset button and the status LED are part of a flashed router. Proposal: `lights-and-pins` becomes a per-model job: hold reset 10 s to start over (failsafe), lights show "starting", "internet", "Wi-Fi"; raw GPIO stays never |
| 20 | Status › CWMP (TR-069) | never | Hands control of the router to an internet provider |

### 8.2 The checklist rows not planned (13), partial (11) and designed only (5)

From parity.md 3.3 ("After round 3"). The six rows held by NetworkManager's shared mode change
class on the recommended base.

| Row | Feature | Now | Class for drop-in | Proposal |
|---|---|---|---|---|
| #23 | Mesh, WDS, repeater bridge | not planned | **needed** (WDS, as 8.1 #3); mesh later | as 8.1 #3 |
| #25 | Wi-Fi MAC allow list | not planned | never | A MAC address is easy to copy (K-04); the importer says so |
| #28 | WPS | not planned | never | PIN guessing (VU#723755) |
| #43 | UPnP, NAT-PMP, PCP | not planned | never, with a cost said plainly | Game consoles that relied on UPnP need a door each; the importer lists `upnp_enable` with that reason |
| #45 | Port triggering | not planned | never | as 8.1 #12 |
| #56 | OpenVPN | not planned | **needed for owners who use it** (owner's decision) | DD-WRT owners often run an OpenVPN client to a VPN provider. Proposal: a client-only `openvpn` way under tunnel, if the owner accepts its attack surface; WireGuard covers new set-ups |
| #57 | IPsec | not planned | never (home) | Rare on DD-WRT homes [estimated] |
| #74 | Bonding | not planned | never | A home router's ports go to one switch |
| #80 | Dynamic routing | not planned | never | One road out per uplink |
| #85 | USB storage, Samba | not planned | **needed** (owners who use it) | as 8.1 #6 |
| #87 | Captive portal | not planned | later | as 8.1 #8 |
| #95 | SNMP, collectd | not planned | later | Some power users graph their router; the JSON API covers reads |
| #107 | Speed test | not planned | never | Needs a third party's servers |
| #5 | LTE modem | partial | later | Tethering is built; a modem is niche on DD-WRT homes |
| #33, #40, #41, #42, #44, #54 | Forward rules, doors, DMZ, hairpin, 1:1 NAT, WireGuard for phones | partial (shared mode) | **needed**, and **solved by the base** | On (a2) the home network is wick's routed bridge from the first start: no NetworkManager shared table to turn doors away |
| #78 | Multi-WAN failover acting alone | partial | not needed (DD-WRT has no multi-WAN) | O19 |
| #81 | Dynamic DNS | partial (DuckDNS, deSEC, any dyndns2 server, an update address of the owner's own; an IPv6 record) | **needed** | DD-WRT offers about ten providers by name; the dyndns2 kind and the own address reach most of them. Cloudflare is missing: it needs two calls and the address written into the request |
| #88 | Connection watchdog acting | partial | **needed** | DD-WRT's Keep Alive restarts the router when pings fail; decide O19, then let health checks act |
| #99 | Firmware upgrade | partial | **needed** | A flashed router upgrades by image: `sysupgrade` way with signed images |
| #52 | NPTv6 | designed only | not needed | DD-WRT lacks it |
| #53 | 6in4, 6rd | designed only | **needed** (owners with a tunnel broker) | DD-WRT's IPv6 page has 6in4; on (a2) `ip tunnel add mode sit` has no NetworkManager limit |
| #62 | DNS over HTTPS | designed only | later | DNS over TLS covers the same protection |
| #82 | ACME certificates | designed only | later | |
| #102 | Several admin users | designed only | not needed | DD-WRT has one admin |

**The gap count for a drop-in claim.** Across the 20 menu items and the 29 checklist rows above
(some name the same feature):

- **9 needed**, each with a proposal: (1) WDS on radios that can (per model); (2) the storage
  package (USB, NAS, Samba); (3) lights and the reset button; (4) an OpenVPN client (the
  owner's decision); (5) the six shared-mode rows, solved by the base itself; (6) more dynamic
  DNS providers; (7) the watchdog acting (O19); (8) image upgrades; (9) 6in4.
- **7 later**: a captive portal (Hotspot, #87), P2P, SNMP, an LTE modem, DNS over HTTPS, ACME
  certificates, mesh.
- **3 not needed** (DD-WRT does not have them either): multi-WAN acting alone, NPTv6, several
  admin users.
- **Rightly never**: 14 menu items and 8 more checklist rows, each with its reason on its page.

---

## 9. The way back: from wick to DD-WRT

| Model | How [published unless marked] | File (DD-WRT build r66850, S17) |
|---|---|---|
| Netgear R7800 | The bootloader's TFTP recovery with DD-WRT's factory image (as for wick) [estimated: the same recovery, with DD-WRT's file] | `netgear-r7800/factory-to-ddwrt.img`, 30,007,425 bytes |
| TP-Link Archer C7 | `mtd write /tmp/factory-to-ddwrt.bin firmware` from the shell [published: S23], or TFTP with the file renamed `ArcherC7v5_tp_recovery.bin` on a v5 (a v2's name: not found, see 6.2) [estimated] | `tplink-archer-c7-v5/factory-to-ddwrt.bin`, 14,555,790 bytes |
| Dynalink DL-WRX36 | `ubiformat` DD-WRT's UBI image onto both slots, as the OpenWrt install does in reverse [estimated; one user reports "the same procedure", S27] | `dynalink-dl-wrx36/factory-to-ddwrt.ubi`, 62,259,200 bytes |
| x86-64 | Write DD-WRT's x86-64 image to the disk | `x86-64/` folder |

`sysupgrade -F` with a DD-WRT image is not documented: OpenWrt's `-F` forces only failures its
image check marks as forceable [published: S10]. wick's own image upgrade (section 8, #99) must
refuse a foreign image unless the owner forces it, and say which recovery to use instead.
DD-WRT's settings come back from the `nvrambak.bin` the owner kept (DD-WRT restores it only on
the same model and build [published: K4]).

---

## 10. Settings: what comes across (built)

### 10.1 The settings file

DD-WRT keeps settings as **nvram** pairs, `name=value` [published: N1, N3]. An owner can take
them off in two forms, and wick reads both (`packages/router/src/dropin/nvram.rs`):

- **Text**: `nvram show` in Administration › Commands or over SSH prints one `name=value` per
  line in no order, plus a line `size: N bytes (M left)` (M can be negative) that can land
  anywhere [published: N1, N5]. A value with line breaks (a startup script, a certificate) goes
  on over the next lines with no name in front, and a value may hold `=` [published: N6], so the
  text form cannot always tell where a value ends. wick keeps a line that does not start with a
  name (letters, digits, `_ . : /`) as part of the value before it, and a name that comes twice
  with two values is left out with that reason. Mapped settings that run over lines are left
  out the same way. The backup file is the surer form.
- **The backup file** `nvrambak.bin` (Administration › Backup, or `nvram backup`) [published:
  B5]: the six letters `DD-WRT`; a two-byte count of pairs; then per pair a one-byte name length,
  the name, a two-byte value length and the value; the two-byte numbers low byte first.
  **What this rests on:** four public descriptions that agree: a forum post with a small decoder
  (no licence stated) [B1], a format note in a GPL-3.0 repository whose prose we read, not its
  code [B2], an MIT-licensed converter [B3] and a gist [B4]. Two of them follow the count, two
  read to the end of the file; wick reads to the end and notes a count that differs. Byte order:
  one source reads low byte first explicitly, one says it "appears" so, two use x86's native
  order [published: B1–B4]. The reader was written from these descriptions; **no DD-WRT code
  and no GPL code was copied**.

### 10.2 How it is used

1. The owner opens **Backup › Bring your settings across from DD-WRT** (`/import/dd-wrt`,
   owner-only, with the form's CSRF token) and pastes the text or chooses the file; an agent
   with a `plan` token can call the MCP tool `import_dd_wrt` with the text.
2. `dropin::dd_wrt::import` maps names onto 13 jobs' form fields (10.3) and lists every name left
   out with why.
3. The server looks at each job, checks each value against the job's form as this router shows
   it now (`JobImport::fit`), skips what already matches, and proposes each job exactly as if
   its page had been sent (`Lifecycle::propose`): the job reads the values into its own settings
   type and checks them (A23); no job is imported (A33); a test checks every key the importer
   writes against the registry's jobs on the simulated board.
4. The page lists one plan per job **in the order to apply them** (system, home network, address
   pool, name lookup, Wi-Fi, uplink, doors, shaping, roads, IPv6, gatekeeper, admin access,
   schedules), each with its settings, its readiness or its problems, then everything left out.
   Applying one plan forgets the others (they were made against the router as it was), so the
   owner applies one, keeps it, and brings the same file again: what matches is skipped.
5. Lists (doors, fixed addresses, roads) are **replaced** by DD-WRT's, not added to; each plan
   shows the lines that go.

**Secrets.** The Wi-Fi and guest passwords, a RADIUS secret and a PPPoE password are carried as
secrets into the plans and shown as "(hidden)" on the import page, on every plan page and to an
agent; `{:?}` of every importer type hides them; a handler test checks that no page shows them.
The admin login (`http_username`, `http_passwd`) is never read, and the owner sets wick's
password on its first start. DD-WRT's own source stores an MD5-crypt hash [published: N1], but
some builds have kept administrative credentials in clear text in nvram (CVE-2025-56565, in
`docs/comparison/dd-wrt.md`) [published]: so wick never reads either, and an exported nvram
text should be handled as a secret.

### 10.3 The table, name by name

Name formats are [published] at the sources given unless marked [inferred].

| DD-WRT name(s) | wick job › field | How it is read |
|---|---|---|
| `router_name` | system › hostname | lower-cased; left out unless a host name (letters, digits, `-`) [N3] |
| `time_zone` | system › time_zone | a place name like `Europe/Berlin` (newer builds); an old hour offset is left out [N2, N3, K8] |
| `ntp_enable` | system › ntp | 1/0 [N3] |
| `syslogd_enable`, `syslogd_rem_ip` | system › log_server | when on [N1] |
| `lan_ipaddr`, `lan_netmask` | home-network › address | `a.b.c.d/nn`; a mask whose ones do not come first is refused [N1] |
| `lan_stp` | home-network › spanning_tree | [N3] |
| `dhcp_start`, `dhcp_num` | address-pool › first, last | `dhcp_start` is the last number (`100`) in older builds and a whole address in newer ones; both are read [N1, N2, N3]; the range is checked against DD-WRT's own home network (`lan_ipaddr`, `lan_netmask`): one that starts before its first host, runs past its last host or holds the router's own address is left out, with why. When the import also brings the home network, the pool's plan comes **after** the Home network plan: while that plan changes the router's home network, the pool and fixed addresses are listed as "ready after the Home network plan" (this router checks a pool against the home network it has), and bringing the file again once it is kept proposes them |
| `dhcp_lease` | address-pool › lease_seconds | minutes × 60; 0 is left out (its meaning is not described) [N3, K1] |
| `static_leases` | address-pool › fixed | entries separated by spaces, `MAC=name=address[=minutes]`; a name that is not a host name is dropped, per-address lease times are left out [K1] |
| `lan_proto` | (address pool) | `static` means DD-WRT's DHCP server was off: left out, wick's pool has no off switch [N1, K10] |
| `wan_dns` | name-lookup › servers (and uplink › name_servers with a fixed address) | space-separated, `0.0.0.0` skipped [N3] |
| `lan_domain` | name-lookup › local_domain | the job refuses a domain someone else may own (it suggests `home.arpa`) [N1] |
| `dns_redirect`, `dnssec` | name-lookup › forced_dns, dnssec | [N3, N1] |
| `wlanN_*` (newer mac80211), `athN_*` (older), `wlN_*` (Broadcom) | wireless-network | the first family present; of its radios that are on and in AP mode, the 5 GHz one, else the first; the others are left out as one line each [N3, K7, N1] |
| `…_ssid` | name | at most 32 bytes |
| `…_channel` | band, channel | MHz on mac80211 (`5180` → 36), a number on Broadcom; `0` (the radio chooses at start) → `auto`, the Wireless network page's "chosen at start", which never takes a radar channel [N3, N1, D3] |
| `…_channelbw` (mac80211), `…_nbw` (Broadcom) | width | `20`, `40`/`2040` → 40 [N3]; `80` [inferred]; others left out |
| `…_akm`, `…_security_mode`, `…_psk`/`_psk2`/`_psk3`/`_sae` | security | `psk2 psk3` → WPA2/WPA3; `psk3`/`sae` → WPA3 [inferred]; `psk2` → WPA2; WPA1 alone → WPA2 with a note; `wpa`/`wpa2`/`wpa3` → Enterprise; open or WEP → left out; a word wick does not know, with a pass phrase → WPA2 with that pass phrase and a note (the name and its password move together) [N1, N3] |
| `…_wpa_psk` | password (secret) | 8–63 plain characters; a raw 64-digit key is left out [N1] |
| `…_radius_ipaddr`, `_radius_port`, `_radius_key` | radius_server, radius_port, radius_secret (secret) | Enterprise only [inferred from Broadcom names] |
| `…_closed`, `…_ap_isolate` | hidden, isolation | [N3, K10] |
| `…_bcn`, `…_dtim`, `…_maxassoc` | beacon_interval, dtim_period, most_devices | advanced: changing them is high impact [inferred] |
| `wlan0_regdomain` | country | DD-WRT's mac80211 builds keep one country for every radio, by name in capitals with `_` (`UNITED_STATES`, `GERMANY`), and write its two letters into hostapd's file [D2]; read through a table made from the time zone database's `iso3166.tab` (public domain) plus the eleven DD-WRT spellings that differ (`KOREA_REPUBLIC`, `UNITED_KINGDOM`…) [D2]. A name that is no country (`EUROPE`, test and band entries, `CONGO` for two) is left out. A new country is proposed **in a plan of its own**, as the Wireless network page asks; the rest of the Wi-Fi settings wait for it, in one line, until the file is brought again. Another radio's `…_regdomain` is not used by DD-WRT; Broadcom's `wl_regdomain` is left out (its form was not found in a source read) |
| `…_txpwrdbm` | transmit_power | 1–30 dBm; Broadcom's `…_txpwr` (milliwatts) is left out [N3, N1] |
| `wlanN.1_*` | guest_name, guest_security, guest_password (secret), guest_isolation | "Guest Wi-Fi on" is left to the owner: it goes on the air only once the guest network exists [K7] |
| `wan_proto` | uplink › way, addressing | `dhcp` → cable, automatic; `static` → cable, fixed; `pppoe` → the PPPoE way; PPTP, L2TP, 3G, Heartbeat, PPPoE dual and DHCP with a login are left out (not planned) [N1, N2] |
| `wan_ipaddr`, `wan_netmask`, `wan_gateway` | uplink › address, gateway | with `static` [K11] |
| `ppp_username` or `pppoe_username`, `ppp_passwd` or `pppoe_passwd` | uplink › pppoe_user, pppoe_password (secret) | both spellings appear in public dumps [N1, K11] |
| `mtu_enable`, `wan_mtu` | uplink › mtu | only when DD-WRT's MTU was set by hand [N1] |
| `mac_clone_enable`, `def_hwaddr` | uplink › cable_mac | cable only [N3] |
| `forward_spec` | door-forwarding › doors | `name:on:tcp:8080>192.168.1.50:80`; switched-off entries skipped; a `<senders` suffix is the source DD-WRT gives the firewall for that door (one address or network) [K2, D1], and comes across as the door's "only from" column (`cam tcp 554 10.77.0.52 198.51.100.0/24`); `0.0.0.0/0` is everyone; senders written another way (host bits set, IPv6, a word) leave the door out rather than open it to everyone. Like the pool, the doors **come after** the Home network plan when the import brings the home network (their devices are on DD-WRT's network) |
| `forward_port` | door-forwarding › doors | `name:on:both:6000:6010>192.168.1.50` [K3] |
| `dmz_enable`, `dmz_ipaddr` | door-forwarding › dmz | the last number or a whole address [K4] |
| `wshaper_enable`, `wshaper_downlink`, `wshaper_uplink` | traffic-shaping › download_kbit, upload_kbit | kbit/s [K5] |
| `static_route` | road-map › roads | `network:mask:next router:cost:connection` → `net/nn via … cost …`; other field counts and roads with no next router are left out [K6] |
| `ipv6_enable`, `ipv6_typ` | ipv6 › enabled, delegated | `ipv6pd` → a prefix from the provider; tunnels left out [N1, K12] |
| `log_enable` | gatekeeper › log_drops | [N1] |
| `sshd_enable`, `sshd_authorized_keys`, `sshd_passwd_auth` | admin-access › ssh_keys, ssh_passwords | keys take effect once "Let wick keep SSH's login rules" is on, which is left to the owner [N1] |
| `schedule_enable`, `schedule_hour_time`, `schedule_hours`, `schedule_minutes`, `schedule_weekdays` | schedules › entries | only "every day at HH:MM" (`*`) becomes `dd-wrt-restart daily HH:MM system reboot=on`; other days are left out, their numbers are not described well enough [K9] |

**Coverage, counted from the code** (`dd_wrt.rs`): 48 DD-WRT names, plus about 23 names per
radio and about 10 for its guest network, fill 54 fields of 13 jobs. About 60 more names are
read and listed with a reason each, left out (UPnP, port triggering, Telnet,
cron and startup scripts, `dnsmasq_options`, OpenVPN, PPTP, file sharing, proxies, SNMP,
SmartDNS, DNSCrypt, Unbound, the hotspot, DDNS, the admin login, remote admin) or read with
nothing to bring (a feature that was off, a count of rows, a setting wick does itself). Every
other name is listed by name only, never its value: names describing the old router's hardware
(radio calibration `pci/…`, `0:…`, hardware addresses, the board) and names with no rule (most
are DD-WRT's own defaults). **Not covered, on purpose or for lack of a public description:**
DD-WRT's QoS priority rules, VLAN and switch settings, the provider VLAN, WireGuard and other
tunnels (their keys), DDNS (wick's providers differ), a second radio's network, a third SSID.

---

## 11. What the owner must approve

Nothing below was downloaded or installed. Each is needed only for the step named.

| For | What | From | Size [published unless marked] |
|---|---|---|---|
| x86_64 builds (6.4 step 1) | the Rust target `x86_64-unknown-linux-musl` (`rustup target add`) | rustup's servers | not looked up; tens of MB [estimated] |
| ARMv7 builds (R7800) | the Rust target `armv7-unknown-linux-musleabihf` | rustup's servers | not looked up; tens of MB [estimated] |
| x86_64 image (step 1) | `openwrt-imagebuilder-25.12.6-x86-64.Linux-x86_64.tar.zst` | https://downloads.openwrt.org/releases/25.12.6/targets/x86/64/ | 41,527.0 KB |
| A ready x86 image to compare against | `openwrt-25.12.6-x86-64-generic-squashfs-combined.img.gz` | same folder | 12,014.7 KB |
| R7800 image (step 2) | `openwrt-imagebuilder-25.12.6-ipq806x-generic.Linux-x86_64.tar.zst` | https://downloads.openwrt.org/releases/25.12.6/targets/ipq806x/generic/ | 206,229.3 KB |
| R7800, the way back | `factory-to-ddwrt.img` | https://download1.dd-wrt.com/dd-wrtv2/downloads/betas/2026/11-29-2026-r66850/netgear-r7800/ | 30,007,425 bytes |
| DL-WRX36 image (step 3) | `openwrt-imagebuilder-25.12.6-qualcommax-ipq807x.Linux-x86_64.tar.zst` | https://downloads.openwrt.org/releases/25.12.6/targets/qualcommax/ipq807x/ | 99,091.8 KB |
| DL-WRX36, the way back | `factory-to-ddwrt.ubi` | https://download1.dd-wrt.com/dd-wrtv2/downloads/betas/2026/11-29-2026-r66850/dynalink-dl-wrx36/ | 62,259,200 bytes |
| Testing an image without a router | a virtual machine program (QEMU or similar) | its project | not looked up; an install |
| Shipping any image (GPL, section 5) | the exact source tarballs of the OpenWrt release used | https://sources.openwrt.org/ | not looked up; large [estimated] |

Not needed: the OpenWrt SDK (279,133.0 KB for x86/64 [published: S7]): wickd is a static
Rust binary built with Rust's own musl targets, so OpenWrt's compiler is not used. Buildroot
(not recommended, section 5).

---

## 12. Decisions to propose (for architecture.md)

- **D-A146a** The drop-in base is OpenWrt's (kernel, device support, images, sysupgrade,
  recovery) with wick owning the networking (5, option a2); netifd/UCI ways may come later.
- **D-A146b** A service-manager seam in `programs/` (systemd or procd), so ways stop calling
  `systemctl` directly. Built in part (6.6).
- **D-A146c** First targets: x86_64 generic, then the Netgear R7800, then the DL-WRX36; MIPS
  routers are outside the gates while Rust's MIPS targets are tier 3.
- **D-A146d** `wickd install` is the one-step install every route calls (2).
- **D-A146e** Settings come across only as plans, one per job, in a fixed order; lists are
  replaced; secrets hidden; the admin password never read (10).

---

## Sources

Rust: S1 https://doc.rust-lang.org/rustc/platform-support.html · S2
https://github.com/rust-lang/compiler-team/issues/648 · S3 https://releases.rs/docs/1.72.0/ · S4
https://github.com/rust-lang/rust/pull/115238 · S5 https://doc.rust-lang.org/cargo/reference/unstable.html

OpenWrt: S6 https://downloads.openwrt.org/ (releases, dates, kernel) · S7
https://downloads.openwrt.org/releases/25.12.6/targets/ (image, ImageBuilder and SDK sizes per
target folder) · S8 https://downloads.openwrt.org/releases/25.12.6/packages/x86_64/base/ · S9
https://git.openwrt.org/ · S10
https://raw.githubusercontent.com/openwrt/openwrt/main/package/base-files/files/sbin/sysupgrade ·
S11 https://raw.githubusercontent.com/openwrt/openwrt/main/package/base-files/files/lib/preinit/30_failsafe_wait
(failsafe: press `f` and Enter on the serial console, or a button; a root shell without a
password at 192.168.1.1) · S12 http://lists.openwrt.org/pipermail/openwrt-devel/2021-September/036260.html ·
S13 https://github.com/openwrt/openwrt/pull/12672 · S14
https://forum.openwrt.org/t/is-there-an-8-64-or-8-128-warning-yes/252325 · S15 image Makefiles under
https://raw.githubusercontent.com/openwrt/openwrt/main/target/linux/ (`ipq806x/image/generic.mk`,
`ath79/image/generic-tp-link.mk`, `qualcommax/image/ipq807x.mk`, `ramips/image/mt7621.mk`,
`mediatek/image/mt7622.mk`, `mvebu/image/cortexa9.mk`) · S37
https://downloads.openwrt.org/releases/25.12.6/targets/bcm27xx/

Hardware: S16 WikiDevi mirror, https://wikidevi.wi-cat.ru/ + `Netgear_R7800`,
`TP-LINK_Archer_C7_v2.x`, `TP-LINK_Archer_C7_v5.x`, `Linksys_WRT3200ACM`, `Linksys_EA8500`,
`Netgear_R6220`, `Netgear_R6350`, `Linksys_MX4200`, `Linksys_E8450`, `Netgear_R7000`,
`ASUS_RT-AC68U`, `Linksys_WRT54G_v2.0` · S29 https://pcengines.ch/apu2.htm,
https://pcengines.ch/ht_com.htm, https://pcengines.ch/eol.htm · S30
https://oldwiki.archive.openwrt.org/toh/netgear/r7000,
https://forum.openwrt.org/t/broadcom-open-source-wifi/254888 · S31
https://oldwiki.archive.openwrt.org/toh/linksys/wrt54g · DL-WRX36 support:
https://git.freifunk-franken.de/mirror/openwrt/commit/26c095cb4d27428acedf1b738507a585f1585fe4

DD-WRT images and flashing: S17
https://download1.dd-wrt.com/dd-wrtv2/downloads/betas/2026/11-29-2026-r66850/ (per-model folders,
file sizes) · S18 https://dd-wrt.com/wiki/index.php/Index:FAQ · S19
https://raw.githubusercontent.com/mirror/dd-wrt/master/src/router/rc/mtd.c and
`…/src/router/httpd/modules/upgrade.c` (read for behaviour only, nothing copied) · S20
https://forum.openwrt.org/t/issues-upgrading-from-dd-wrt-to-openwrt-archer-c7-v4/60218 · S21
https://forum.openwrt.org/t/unable-to-flash-openwrt-image/244365 · S22
https://forum.openwrt.org/t/install-openwrt-instead-of-dd-wrt-netgear-r7800/135963 · S23
https://forum.openwrt.org/t/reverting-back-to-openwrt-from-dd-wrt/47619/4 · S24
https://forum.openwrt.org/t/bricked-netgear-x4s-r7800-with-even-power-button-not-working/87784 ·
S25 https://forum.openwrt.org/t/netgear-r7800-exploration-ipq8065-qca9984/285/2 · S26
https://github.com/openwrt/openwrt/pull/1462 · S27
https://forum.openwrt.org/t/solved-installing-openwrt-on-the-dynalink-dl-wrx36/213256

Bases and licences: S32 https://buildroot.org/download.html, https://buildroot.org/downloads/,
https://raw.githubusercontent.com/buildroot/buildroot/master/package/rustc/Config.in.host,
https://buildroot.org/downloads/manual/manual.html · S33
https://wiki.debian.org/InstallingDebianOn/Turris/Omnia,
https://hub.docker.com/v2/repositories/library/debian/tags/trixie-slim · S34
https://www.gnu.org/licenses/old-licenses/gpl-2.0.html,
https://www.gnu.org/licenses/gpl-faq.html#MereAggregation, https://busybox.net/license.html,
https://softwarefreedom.org/resources/2014/SFLC-Guide_to_GPL_Compliance_2d_ed.html,
https://sources.openwrt.org/ · OpenWrt One: https://sfconservancy.org/activities/openwrt-one.html,
https://docs.banana-pi.org/en/openwrt-one/GettingStarted_openwrt-one · S36
https://www.raspberrypi.com/news/bookworm-the-new-version-of-raspberry-pi-os/

DD-WRT settings: N1 https://gist.github.com/zid/a585ce1f0a79732dc4edf9fe7fbb9b36 (an `nvram
show` dump, 2019) · N2 https://lists.infradead.org/pipermail/openwrt-devel/2014-October/002834.html
(a 2013 build's dump) · N3 https://forum.dd-wrt.com/phpBB2/viewtopic.php?p=1236557 (a 2021
mac80211 build) · N4 https://gist.github.com/hectorm/10b0279e7c3c446c55055e49f9381019 (key names
by page, MIT) · D1 DD-WRT's `src/router/services/networking/generic/firewall.c`
(`parse_spec_forward`, `create_spec_forward`: the seventh field of a `forward_spec` entry is the
firewall's source match), read on the `mirror/dd-wrt` copy on GitHub, 2026-12-01, for behaviour
only, nothing copied · D2 the same tree's `services/networking/wifi/mac80211.c` and `madwifi.c`
(every radio's country from `wlan0_regdomain`, default `UNITED_STATES`) and
`libutils/libwireless/country.c` (the name-to-letters lookup), same day, for the facts only;
the table wick uses is made from the time zone database's `iso3166.tab` (public domain) · D3
the same tree's `services/networking/wifi/mac80211.c` (`setupHostAP_generic_ath9k`: a radio's
`<prefix>_channel` read with 0 when unset, and 0 has DD-WRT choose a channel itself as the radio
starts, through `mac80211autochannel`), read on the `mirror/dd-wrt` copy on GitHub, 2026-12-01,
for the fact only, nothing copied · N5 https://forum.dd-wrt.com/phpBB2/viewtopic.php?t=164161,
https://forum.dd-wrt.com/phpBB2/viewtopic.php?p=1097456 · N6
https://forum.dd-wrt.com/phpBB2/viewtopic.php?t=325657 · B1
https://forum.dd-wrt.com/phpBB2/viewtopic.php?p=894018 · B2
https://raw.githubusercontent.com/tknarr/ddwrt-nvram-tools/master/NvramBackupFormat.txt · B3
https://github.com/fnphat/ddwrt-cfg-conv-tool · B4
https://gist.github.com/jonathanduke/10f6c05223847fed322d37d713305cd2 · B5
https://ooblick.com/2015/11/dd-wrt-config-backups/ · K1
https://deviwiki.com/wiki/DeviWiki:DD-WRT/Static_DHCP · K2
https://forum.dd-wrt.com/phpBB2/viewtopic.php?p=760634,
https://forum.dd-wrt.com/phpBB2/viewtopic.php?p=776803 · K3
https://wiki.dd-wrt.com/wiki/Dual-WAN_for_simple_round-robin_load_equalization · K4
https://wiki.dd-wrt.com/wiki/Factory_Defaults · K5 https://wiki.dd-wrt.com/wiki/Quality_of_Service ·
K6 https://cyberforat.squat.net/openwrt/OpenWrt-HOWTO/x402.html · K7
https://forum.dd-wrt.com/phpBB2/viewtopic.php?t=313682,
https://wiki.dd-wrt.com/wiki/QCA_wireless_settings · K8
https://support.flashrouters.com/troubleshooting/dd-wrt-firmware/why-is-my-time-zone-set-to-europe-berlin/ ·
K9 https://2tazasdelinux.blogspot.com/2017/11/reinicio-periodico-en-dlink-dir-860l.html · K10
https://paulslinuxbox.net/articles/2018/08/02/quickly-configuring-dd-wrt/ · K11
https://forum.dd-wrt.com/forum/viewtopic.php?t=283010&view=next · K12
https://oneuptime.com/blog/post/2026-03-20-ipv6-dd-wrt-routers/view

Some DD-WRT wiki, DD-WRT forum and openwrt.org pages refused automated reading behind a bot
check on 2026-12-01; those facts were read through search caches, OpenWrt's source tree or
forum threads quoting the pages, as the source column says.
