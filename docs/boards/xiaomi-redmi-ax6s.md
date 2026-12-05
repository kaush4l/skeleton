# Xiaomi Redmi Router AX6S (AX3200): what wick needs, what must be read on the device, and the first run

The owner's target is the router labelled **RB03**: a **Xiaomi Redmi Router AX6S** (also sold as
Xiaomi Router AX3200; the label RB01 is the same hardware under another name). This page says
what is known about it, what can only be read on the router itself, how much room wick has, and
the checklist for the first time the owner and wick meet that router (Wave E in
[plan.md](../plan.md)). The comparison with OpenWrt, and the image wick would ship, are in
[comparison/openwrt-ax6s.md](../comparison/openwrt-ax6s.md).

**Nothing here was run on the router.** This lane had no router. Every fact carries a label:

| Label | Meaning |
|---|---|
| **[o]** | the owner's word (the lane brief of 2026-12-05) or the OpenWrt wiki as the owner relayed it. The wiki page `openwrt.org/toh/xiaomi/ax3200` blocks automated reading, so this lane did not read it. |
| **[m]** | measured here, on files downloaded for this page (named in the text) |
| **[p]** | published by someone else, with the source named |
| **[e]** | estimated; how is said |
| **(unverified)** | not confirmed anywhere; what was tried is said |

## In plain words

The AX6S is a small, cheap Wi-Fi 6 router. Inside is a MediaTek MT7622B chip (two ARM cores),
256 MB of memory and 128 MB of flash. It has one cable port for the internet, three for the home
and two Wi-Fi radios, one for 2.4 GHz and one for 5 GHz. OpenWrt, the open router firmware,
already supports it, so wick does not have to bring its own Linux: the plan is OpenWrt underneath
and wick on top.

Three things make this router different from the Raspberry Pi wick has been shaped on:

1. **It can be broken for good by a wrong flash.** Some units reboot into a dead state after six
   restarts unless a few settings in the bootloader are fixed first, and some newer units have the
   flash partitions shifted so the normal upgrade command breaks them. Section 5 is the list of
   checks. A serial cable is the way back if the network way fails, so it comes first.
2. **Its Wi-Fi chips are MediaTek's (the `mt76` driver family)**, not Broadcom's. wick's Wi-Fi job
   reads what the radio can do from `iw phy`, so most of it should carry over; section 4 and the
   comparison page list the places that do not (it assumes one radio, systemd, and widths up to
   80 MHz).
3. **It has hardware that moves packets without the CPU** (the PPE, and for Wi-Fi the WED). With
   them on, a gigabit link costs the two weak cores almost nothing; with them off, the cores
   become the limit. wick has no job for them yet.

## 1. The hardware

| Part | Fact | Source |
|---|---|---|
| Label, model | RB03 = Xiaomi Redmi Router AX6S (AX3200 class); RB01 is identical | [o] |
| Power | 12 V, 1.5 A | [o] |
| SoC | MediaTek MT7622B, 2 x Cortex-A53 at 1350 MHz, aarch64 | [o] |
| Wi-Fi 5 GHz | MediaTek MT7915E on PCIe, 802.11ax, driver `mt76` (`mt7915e`), hostapd | [o] |
| Wi-Fi 2.4 GHz | the SoC's own radio, 802.11n only, its firmware is `mt7622_n9.bin` | [p] Dreyk007 README ("radio0 is the SoC-integrated 2.4 GHz (802.11n) radio, radio1 is the PCIe 5 GHz MT7915E"); [m] the file `lib/firmware/mediatek/mt7622_n9.bin` is in the OpenWrt image |
| Memory | 256 MB RAM, of which about 242 MB the kernel reports usable | [o]; [p] Dreyk007 RESEARCH.md section 8 ("of 242 MB") |
| Flash | 128 MB NAND | [o] |
| Ports | 4 gigabit ports: `wan` and `lan1` to `lan3`; the switch chip is the MT7531BE | [m] OpenWrt's `/etc/board.d/02_network` for this board lists `lan1 lan2 lan3` and `wan`; [p] Dreyk007 README ("MT7622B + MT7531BE + MT7915E") |
| USB | none | [o] |
| OpenWrt target | `mediatek/mt7622`, device `xiaomi_redmi-router-ax6s`, device-tree `compatible` `xiaomi,redmi-router-ax6s`, package architecture `aarch64_cortex-a53` | [o]; [m] `profiles.json` of release 25.12.6 |
| Antennas | not known (unverified): no source read says if they are internal or external, or how many for each band. The 5 GHz radio's `iw phy` lists the antenna masks; read them on the board (section 3). | |
| Hardware crypto for TLS | not known (unverified). wickd serves HTTPS only on a processor with the ARMv8 cryptography instructions (`server/src/tls.rs`). Dreyk007 builds with `-mcpu=cortex-a53+crypto+crc`, which suggests the MT7622's A53 has them, but a build flag is not a CPU report. First check on the board (section 3, the CPU row): `grep Features /proc/cpuinfo` must list `aes pmull sha1 sha2`. | [p] Dreyk007 README, section 1 |

## 2. What is known

### 2.1 The flash, as OpenWrt sees it

The layout below is from the owner's brief [o]; the volume facts are read from the OpenWrt
25.12.6 images [m].

| Partition | Size | What it holds |
|---|---|---|
| `mtd3` (`u-boot-env`) | small | the bootloader's settings: boot flags, and `ethaddr` values. The six-reboot problem lives here. |
| `mtd5` (`factory`) | small | the radio calibration of this one router. **Unique to the unit. Lose it and the Wi-Fi is wrong or dead.** |
| `mtd8` (`kernel`) | 4 MiB | in the new layout (OpenWrt 24.10 and later) this holds the second-stage bootloader, `ubi-loader`; the OpenWrt images carry it first, padded to 512 KiB |
| `mtd9` (`ubi`) | 111 MiB = 888 blocks of 128 KiB | one UBI container. Inside it: one volume `fit` (the kernel, the device tree and the read-only root file system, all in one FIT image), and, made at first boot from what is left, `rootfs_data`, the writable part (`/overlay`) |

[m] The factory image of release 25.12.6 holds `ubi-loader` padded to 512 KiB, then a UBI image
with one volume, `fit`, of **88 blocks** (11,173,888 bytes); Dreyk007's r16 holds **144 blocks**
(18,284,544 bytes). Block size 128 KiB, a page of 2 KiB, so a data block holds 126,976 bytes.

**Everything wick keeps across a reboot goes to `/overlay`** (`/etc/wick`), not `/var`, which is
memory on OpenWrt (docs/install.md). `/var/lib/wick` is memory too, and counts against RAM
(section 3).

### 2.2 What the router runs today

Not known. The owner said it **may be DD-WRT**. The OpenWrt wiki page for this model, as
relayed, does not mention DD-WRT. So:

> **The DD-WRT bundle (`packaging/dd-wrt/`) is unconfirmed for this router until the owner says
> what is on it.** Do not build or try it for the AX6S before that. If the router is on
> Xiaomi's own firmware, the way in is section 5, step 3. If it is already on DD-WRT or OpenWrt,
> the way in is different, and which one is first thing the owner tells us (owner question Q2).

DD-WRT's own build for this model, if any, is not in any source this lane could read.

### 2.3 Two ways in, and which wick uses

| Way | What it is | Source |
|---|---|---|
| OpenWrt's own image | the factory image from stock; later `sysupgrade` of the `.itb` | [o]; [m] files in release 25.12.6 |
| Dreyk007's build (`xq-25.12`, tag `v25.12.6-ax3200-r16`) | the same OpenWrt release, rebuilt with a faster compiler, hardware NAT and WED on by default, 46 Wi-Fi driver fixes, LuCI and many extras; 17.4 MiB | [m] downloaded and checked against its `sha256sums`; the comparison page has the diff |

wick's first release goes on **OpenWrt's own image plus wick**, not on a fork (the base should
come from OpenWrt, as the drop-in plan says, O29 in [architecture.md](../architecture.md)).
Dreyk007's build is a measuring stick and a source of fixes, not a base: GitHub shows its
licence as "Other" (it is a fork of OpenWrt, whose `COPYING` file is in the tree; the licence of
its own additions was not checked), the Wi-Fi password is a public default (`12345678`) and the
web page has no password until set [p].

## 3. What must be read on the device

Everything in this list is a command to run on the router. None is known from a source.

| What | Command | Why wick needs it |
|---|---|---|
| Partitions and sizes | `cat /proc/mtd` | confirm `mtd3`, `mtd5`, `mtd8`, `mtd9` and the sizes above |
| The `-0x20000` check | `hexdump /dev/mtd8 \| head` | **must start `0000000 0dd0 edfe`.** A unit whose partitions are shifted by -0x20000 starts differently and is bricked by `sysupgrade` (risk 2) |
| The boot flags | `fw_printenv` (needs `uboot-envtools`, which is in the image) | `boot_fw1` must be `run boot_rd_img;bootm`; the six `flag_` values (risk 1) |
| UBI state | `ubinfo -a`, `df -h /overlay /rom /tmp` | the real free flash for wick; the volume sizes above are [m] from the images, not from the unit |
| Memory | `free -k`; `grep -E 'MemTotal|MemAvailable|Shmem' /proc/meminfo` | the base line for section 6 |
| CPU | `cat /proc/cpuinfo` (look at `Features`) | TLS needs the crypto instructions (section 1) |
| The radios | `iw phy` (both radios), `iw reg get`, `iw dev`, `ls /sys/class/ieee80211/*/device/driver` | the 5 GHz radio's widths (does it list `HE160`?), radar widths, access-point limit per radio, antenna masks, the address mask |
| Device tree names | `cat /proc/device-tree/compatible \| tr '\0' '\n'` | expect `xiaomi,redmi-router-ax6s`, then `mediatek,mt7622`; the board page reads these |
| The bridge and ports | `ip -d link`, `bridge link` (if present), `cat /etc/board.json` | DSA ports `lan1` to `lan3`, `wan`, and the bridge `br-lan` |
| Offload state | `nft list flowtables`; `lsmod \| grep -E 'mt7915|mtk'`; `cat /sys/module/mt7915e/parameters/wed_enable` | whether hardware offload and WED are on (OpenWrt leaves WED off by default, [p] Dreyk007 RESEARCH.md) |
| Running firmware | `cat /etc/openwrt_release`, `cat /proc/version` | what the router really runs (answers owner question Q2) |
| Boot log | the serial console during a power-on (section 5) | the real boot time, the DDR size line, the bootloader version |

## 4. How wick's Wi-Fi job meets these radios

Read from `packages/router/src/jobs/wireless_network/` at `a18a0c2`; the full list is the
wireless tickets in the comparison page, section 10. No code was changed.

- **Nothing in the job is Broadcom- or Atheros-specific.** It reads the radio from
  `iw phy` and from `/sys/class/ieee80211`, and writes standard hostapd lines, so a mt76 radio is
  not foreign to it. The words `brcmfmac` and Cypress appear only in the Raspberry Pi tables
  and as examples.
- **The job's shape does not fit this board.** It has one radio and one band at a time (its own
  text says "the board has one radio serving the home"); the AX6S has two radios on two bands
  (2.4 GHz is HT only; 5 GHz is HE).
- **It runs its own hostapd, under systemd** (`hostapd@<radio>.service`,
  `/etc/hostapd/<radio>.conf`). On OpenWrt one `wpad` process, started by netifd from
  `/etc/config/wireless`, owns the radios. Two programs fighting over one radio is the first
  thing to solve.
- **Channel width stops at 80 MHz** in the job; the 5 GHz radio can do 160 MHz.

## 5. Wave E checklist

For the first time wick goes on the router. Done in order, with the owner present. A step that
fails stops the list; the next step is not tried until the owner says so.

### 5.0 Before anything is touched

- [ ] **Say what is on the router now** (owner question Q2): Xiaomi's own firmware, DD-WRT or
  OpenWrt, and its version. Photograph the label (RB03) and the date on it.
- [ ] **Take a full backup of every flash partition, by name, three copies**, and keep them
  off the router (laptop, a second disk, and one more place). XMiR-Patcher's "Create full
  backup" does this on stock firmware; otherwise `cat /dev/mtdN` to a file over ssh for every
  `mtdN` listed in `/proc/mtd`. **The `factory` partition (`mtd5` under OpenWrt) is the one that
  cannot be remade.** Check each copy's size against `/proc/mtd` and its `sha256sum`.
- [ ] Have a laptop on a cable port, a second way to the internet for downloads, and the
  serial adapter (step 5.1).
- [ ] Download the images only after the owner approves each file, and check each against
  the `sha256sums` of its release before it goes near the router. This lane checked the 25.12.6
  files named in the comparison page against the release's list [m].

### 5.1 Serial (UART) console, for recovery

This is the way back when the network way fails, so wire it **before** the first flash.

- [ ] A USB serial adapter set to **3.3 V logic** (not 5 V, not 12 V). 115200 baud, 8 data bits,
  no parity, 1 stop bit (8N1) is the usual setting for this chip family (unverified for this
  unit: the page that would say is blocked).
- [ ] Open the case and find the UART pads on the board (unverified where: a four-pad row
  marked or traced as 3V3, TX, RX, GND is typical; confirm with a multimeter: GND is the pad
  joined to the shield or a screw hole).
- [ ] Connect: adapter GND to board GND, adapter RX to board TX, adapter TX to board RX.
  **Leave the adapter's power pin unconnected** (the router has its own 12 V).
- [ ] Power on and watch the log scroll. Keep the log of this first boot as the baseline
  (bootloader version, DDR size, the time the kernel starts).
- [ ] Confirm the keys that stop the bootloader and give a prompt (unverified; read in the
  log). Write the keys down.
- [ ] **What recovery looks like if OpenWrt does not start.** For a unit that soft-bricks, the
  bootloader's own recovery (a TFTP server, with the reset button held at power-on) is
  tried first; it fails on some bootloader versions (risk 3). The last way is to load the first
  stage over the serial line: a RAM image of the first-stage bootloader (`BL2`) is sent with
  `mtk_uartboot`, then the rest is loaded from a TFTP server. Dreyk007's release carries two such
  images, `mt7622-ram-1ddr-bl2.bin` and `mt7622-ram-2ddr-bl2.bin` (the name is the number of DDR
  chips on the board; which one this unit needs is not known: unverified) [m] (downloaded, checked
  against its `sha256sums`, not run). Do not try the serial recovery for the first time on a
  broken router; rehearse reading the log first.

### 5.2 The four risks (all four are checked, in this order)

**Risk 1. A newer unit's 2022 bootloader soft-bricks after six reboots.** U-Boot counts boots
in its settings and, after six, switches to a second firmware slot that OpenWrt has written
over. The router ends in a solid orange light. After install, run, on the router:

```sh
fw_setenv boot_fw1 "run boot_rd_img;bootm"
fw_setenv flag_try_sys1_failed 8
fw_setenv flag_try_sys2_failed 8
fw_setenv flag_boot_rootfs 0
fw_setenv flag_boot_success 1
fw_setenv flag_last_success 1
fw_printenv | grep -e ^flag_ -e ^boot_fw
```

- [ ] The last command shows exactly those six values.
- [ ] Reboot eight times in a row, with the serial log open; the router must come up every time.
- [ ] **OpenWrt's own 25.12.6 image does nothing about this:** its `bootcount` script has no case for this router [m] (read in the extracted image), so the fix is by hand, as above. `fw_printenv` and `fw_setenv` are set up for the router in the image (environment in `/dev/mtd3`, a second settings area in `/dev/mtd4`) [m]. Dreyk007's build runs a boot script that **sets the two `flag_try_*` values to `0` at every boot** (its `bootcount`, read in its image [m]), where the brief above says `8`. The two
  are not the same and this lane cannot say which is right (the wiki is blocked). Owner question
  Q6. Until answered, use the owner's `8` and watch `fw_printenv` after each reboot to see
  whether the bootloader changes the numbers.

**Risk 2. Some units made after December 2023 have the partitions shifted by -0x20000, and
`sysupgrade` bricks them.** Before the first `sysupgrade`, on the router:

```sh
hexdump /dev/mtd8 | head
fw_printenv | grep -e ^flag_try -e ^boot_fw
```

- [ ] The first line of `hexdump` starts **`0000000 0dd0 edfe`**.
- [ ] `boot_fw1` is `run boot_rd_img;bootm`.
- [ ] If either is wrong: **do not run `sysupgrade`.** Stop and ask the owner (it is a
  re-flash by serial for that unit).

**Risk 3. The network recovery (TFTP) fails on some bootloader versions; the serial line is
the fallback.** Nothing to do now except: the serial cable works (step 5.1), the backups are
safe (step 5.0), and the BL2 RAM images and `mtk_uartboot` are known by name.

- [ ] A test of the cable: read the boot log once before any change (step 5.1).

**Risk 4. Going from OpenWrt 23.05 or older to 24.10 or newer needs one setting, or later
upgrades are refused.** If the router is, or has been, on OpenWrt 23.05 or older:

```sh
uci set system.@system[0].compat_version="2.0"
uci commit system
```

- [ ] Run on a router whose previous OpenWrt was 23.05 or older. Not needed after a install
  from stock to 25.12 (the board script sets it: [m] `/etc/uci-defaults/05_fix-compat-version`
  in the image).

### 5.3 Install OpenWrt

- [ ] From **Xiaomi's firmware**: telnet must be on. On the model RB03 that needs either the
  closed-beta stock firmware **1.2.7** or **XMiR-Patcher** [o]. Then write `factory.bin` with
  `mtd -r write`. The exact partition name and the full command are on the wiki page; copy them
  from there, not from this page.
- [ ] From **OpenWrt 24.10 or newer**: `sysupgrade` of the `.itb`, only after Risk 2's checks.
- [ ] From **DD-WRT or OpenWrt 23.05 or older**: a different, one-time path with its own
  commands; the first thing is the answer to Q2.
- [ ] After the first boot: `ssh root@192.168.1.1` (OpenWrt's default; no root password is set
  until you set one). Set the root password. Put the owner's public key in
  `/etc/dropbear/authorized_keys` and turn password login off after the key works
  (`uci set dropbear.main.PasswordAuth=off`).
- [ ] Run the Risk 1 commands; run the Risk 2 checks.
- [ ] **Compat setting (Risk 4)** if it applies.

### 5.4 Before wick is installed: record what OpenWrt does by itself

- [ ] The commands of section 3 (the whole table), saved to a file with the date.
- [ ] `logread` of the first boot, `dmesg`.
- [ ] Idle memory and the boot time of the **plain OpenWrt image** (section 6, rows 2 and 3):
  this is the baseline wick must not make worse by much.
- [ ] A throughput run with offload **off**, then **on** (row 4), so wick has a baseline of
  its own.

### 5.5 Install wick, observe mode only

wick's packages are built for OpenWrt's `opkg` (`.ipk`); 25.12 uses `apk` and the apk package is
not built yet (docs/install.md, "apk (OpenWrt 25.12)"). So, by hand, from a folder on the
laptop:

- [ ] Copy `wickd` (the aarch64 build, about 7.8 MB) to `/usr/local/bin/`, and the four init scripts of `init/openwrt/` to `/etc/init.d/`;
  `/etc/init.d/<name> enable` for each of them. Make the user `wick`, and `/etc/wick` (0700, owned by `wick`).
  (This is what `packaging/openwrt/postinst.sh` does; it can be run by hand with `IPKG_NO_SCRIPT` unset.)
- [ ] Check there is room first: `df /usr/local /overlay` shows at least 12 MB free (the program, plus its parts).
- [ ] Start the helper, then `wickd`, in **observe mode** (the default: it looks, plans, changes
  nothing). `/etc/init.d/wickd status`; `logread -e wick`.
- [ ] Open the pages from the laptop (over `ssh -L`, until the CPU row of section 3 shows the crypto
  instructions and HTTPS is confirmed). **Apply mode stays off** until the owner turns it on.
- [ ] For each of the 29 jobs: the page opens, says what it sees, and says "needs something" for
  the ways whose programs are missing (the comparison page, section 7, lists which). **Nothing
  may change on the router.** Check with `uci changes`, `nft list ruleset | sha256sum` and
  `ip addr` before and after: the same.
- [ ] Record the pages that show something wrong. These are tickets; do not fix them on the
  router.

### 5.6 Measure (section 6), then the first apply

- [ ] The measures of section 6, in order.
- [ ] First apply, the owner present: `nft -c -f` first (plan.md, Wave E), a harmless change
  (a DHCP lease time), the serial console open, the laptop on a cable port.

## 6. How to measure each target

The targets are **proposals** for the owner, not decisions. Each says how to measure it, so the
same measure can be run on the plain OpenWrt image and on the wick image, and the two compared.
The column "Beat or hold" is the number to compare with (with its source).

| # | Measure | How to measure | Proposed target | Beat or hold |
|---|---|---|---|---|
| 1 | **Compressed image size and flash used** | `ls -l` of the `sysupgrade` image; `ubinfo -a` (the `fit` volume's blocks); `df -h /overlay` right after install and after a week; `cat /proc/mtd`. Record the squashfs size from `unsquashfs -s` on the laptop. | image no larger than 14.5 MiB (the estimate for the recipe's image is 14.2 MiB, section 9 of the comparison page); `/overlay` used under 3 MiB after install | OpenWrt 25.12.6: 10.59 MiB, `fit` volume 88 blocks [m]. Dreyk007: 17.39 MiB, 144 blocks [m] |
| 2a | **Idle RAM after boot** | 5 minutes after boot, nobody connected: `grep -E 'MemTotal|MemAvailable|Shmem' /proc/meminfo`; `grep -E 'VmRSS|VmHWM' /proc/<pid>/status` for `wickd` and the helper | `wickd` under 20 MB (the idle budget, `wickd_memory_most_mb`, docs/memory-caps.md); MemAvailable not under 100 MB | Dreyk007's full build: 114 MB available; its trimmed experiment: 134 MB [p] (RESEARCH.md section 8) |
| 2b | **RAM with 20 Wi-Fi clients** | the same readings with 20 devices joined and sending some traffic (phones and laptops; count them with `iw dev <wlan> station dump \| grep -c Station`); then 30 minutes later. Note `/var` use too: `df /var` (it is memory) | `wickd` under 48 MB (the small-profile worst case, memory-caps.md: about 38 MB estimated); MemAvailable not under 80 MB | the plain image with the same 20 clients, measured first |
| 3 | **Boot time to the first DHCP lease** | power on, start a stopwatch (or read the serial log's timestamps); a laptop on a LAN port runs `dhclient -v` or `dhcpcd` in a loop, and the first `DHCPACK` is the time. On the router: `logread -e DHCPACK` and `dmesg \| head` (the router's clock is not set at that point, so use the kernel's seconds) | under 30 seconds, and no more than 3 seconds slower than the plain image | Dreyk007: WAN up 20.6 to 21.0 seconds after power-on (17.5 to 17.9 for its trimmed build) [p]. Plain OpenWrt: to measure |
| 4 | **Routed throughput with offload on** | a PC on the WAN port acts as the "internet" (static address, `iperf3 -s`); a PC on a LAN port runs `iperf3 -c <WAN PC> -P 4 -t 60`, both directions; at the same time `top` (both cores) and `nft list flowtables`; for the hardware path `cat /sys/kernel/debug/mtk_ppe/entries` (the exact path is unverified: look under `/sys/kernel/debug` for `mtk` or `ppe`). Then the 5 GHz client: WAN to a 5 GHz phone or laptop, with WED on, then off | at least 900 Mbit/s each way; both cores under 25 % busy; offload entries present while it runs | Dreyk007: line rate with almost no CPU load with offload on; wired to a 2x2 HE160 client 1.25 to 1.35 Gbit/s [p]. Plain OpenWrt with offload off: to measure (the cores are the limit) |
| 5 | **DNS answer times** | from a LAN PC: 200 different names (cold) and the same 200 again (cached) with `dig +noall +stats` in a loop (or `dnsperf`); record the median and the 99th percentile. Compare dnsmasq alone and dnsmasq with wick's name-lookup job on | cached median under 2 ms and 99th under 10 ms on the LAN; cold = the upstream's time plus under 5 ms | dnsmasq on the plain image, measured first |
| 6 | **UI page times** | from a LAN PC, over HTTPS if TLS works (else over `ssh -L`): `curl -s -o /dev/null -w '%{time_total}\n'` for each of the 29 job pages, 20 times each, first load and repeat; and wickd's own `GET /api/wickd` for its answer-time numbers (p50, p95, p99) | p50 under 150 ms and p95 under 1 s for a page; no page over 2 s | the Mac: 84 job pages, p50 1.2 ms, p95 4.0 ms; a board's look took 113 to 835 ms per job (the real programs run) (docs/comparison/dd-wrt.md, section 2) |
| 7 | **Settings change to applied** | apply a harmless change (a DHCP lease time; then a radio change); measure from the click to the page's state "applied" **and** to the effect seen from a client (`dhcp` option on a renewed lease; the SSID or channel seen by `iw dev <if> info` and a phone). Use the timestamps in `logread -e wick` | non-radio change under 3 seconds; a radio restart under 15 seconds | LuCI "Save and apply" of the same change on the plain image, timed the same way |
| 8 | **A missed Keep is undone** | a change that would cut the owner off (move the home address) with the serial console open and a second cable ready; **do not press Keep**; time from the apply to the old state back and the laptop reachable again. The keep window is 90 seconds by default (30 to 600) (A8). Then the same with a power cut in the middle of a plan | undone within the window plus 10 seconds, reachable again, nothing half-applied; the crash case undone at the next start (C1) | OpenWrt's own "revert in 90 seconds" on a LuCI network change |

All times from the router are read from its own log or from the laptop's clock; no clock is
trusted before the router has the time (set by NTP).

## 7. Room for wick: RAM and flash

### 7.1 Flash

- **The `fit` volume** grows with the image: 88 blocks for OpenWrt's own, 144 for Dreyk007's,
  about 110 to 119 for the wick images of the comparison page, 117 for the recipe's [e].
- **The UBI container is 888 blocks** (111 MiB). UBI keeps back a few for its own table, one for
  wear levelling, and a share for blocks that wear out (it reserves about 2 % by default [e]);
  call it **about 866 usable** [e].
- **What is left for `/overlay`** (where wick, its settings and packages go) is therefore
  866 minus the `fit` volume, so about 750 blocks = **about 90 MiB raw**; UBIFS keeps some for
  itself, so expect **80 to 88 MiB free** [e]. Dreyk007's image leaves about 7 MiB less.
  **Read `df -h /overlay` on the unit** (section 3). It is the unit's real number.
- wick needs about 12 MB free at install and little after (settings, a few MB of kept state);
  its journal is up to 4 MiB but in memory (below).
- Flash wear: UBI spreads writes. wick writes settings when the owner applies a plan and
  state at its own pace; keep any frequent log on `/var` (memory), not in `/overlay`.

### 7.2 RAM

- 256 MB, of which about 242 MB usable [p].
- Dreyk007 measured MemAvailable at **114 MB** five minutes after boot for its full build
  (LuCI, statistics, DoH, more), and **134 MB** for a stripped one [p]. The plain OpenWrt image
  without LuCI is between them, **estimated at about 125 to 135 MB** [e]; measure it (row 2a).
- wickd's memory: 6 to 18 MB measured on other machines (docs/comparison/dd-wrt.md);
  budget **20 MB idle**, and a ledger of its caps that adds up to 45 MiB at the caps and about
  38 MB at the small profile's worst case [e] (docs/memory-caps.md).
- **So wick leaves at least about 100 MB for the router's jobs, on the estimates.**
  Not measured on a router.
- Things in RAM that are not wickd's own: `/var` (a 4 MiB journal at most, plus
  state), and a block list: dnsmasq holds 24 MB at 500,000 names (memory-caps.md). On this router
  the list size is a RAM choice, not a flash one.
- The kernel's own use also depends on hardware offload (the PPE and WED keep tables) and on
  `zram`; Dreyk007 turns on a 120 MB zram swap [p]. Not wick's job to decide; the Wave E note is
  to read it.

## 8. What to learn from the original Xiaomi firmware

Without downloading the stock firmware from anywhere (this lane did not, and was told not to).
These are things to **read off the owner's own router** before it is flashed, all from the
backup of step 5.0 or from the running stock system over ssh/telnet:

1. The bootloader settings (`u-boot-env`): `boot_fw1`, the six `flag_` values, `boot_wait`,
   `uart_en`, `ssh_en`, `ethaddr` and `ethaddr_wan` (the OpenWrt boot script reads
   `ethaddr_wan` from the `bdata` partition for the WAN and label addresses [m]). The values the
   stock system leaves are the starting state wick's Risk 1 fix must cope with.
2. The partition table of the stock system: names, offsets, sizes, and which of the two
   firmware slots is in use. This is the check for the `-0x20000` shift (Risk 2).
3. The `factory` (calibration) partition: its size and a hash, as the proof of the backup. The
   country or region written there, if any, because it may limit the channels no matter what
   wick sets (read it; do not edit it).
4. The stock Wi-Fi settings: radio names, default channels and widths, power, country (Xiaomi
   routers for China typically ship with `CN`; unverified), the SSID/password scheme, whether
   the 5 GHz radio runs 160 MHz.
5. How the stock system does hardware NAT and Wi-Fi offload (whether it uses MediaTek's own
   hardware path and its on/off switch): a hint for the defaults wick should set.
6. The LED and button map (which light means what, what the reset and the other buttons do),
   for the board page's lights and `gpio-button-hotplug`.
7. The stock firmware version, the stock system's own defaults (LAN `192.168.31.1`), and what it
   does at first start (the setup wizard, a cloud account, a language/region check) for the notes
   on going back to stock.
8. How the stock system takes a firmware update (so going back to stock is known before
   going forward).

## 9. Owner questions

| # | Question | Options | Recommendation |
|---|---|---|---|
| Q1 | Do you approve downloading the OpenWrt **ImageBuilder** for 25.12.6 mediatek/mt7622? It needs a Linux machine to run (it does not run on a Mac), so the second part is a question too: do you have one, or should the build run in a container or a rented machine? The size is the archive's (about 100 to 150 MB, unverified: not looked up). This lane did **not** download it. | (a) yes, and run it on a Linux machine you name; (b) yes, but only after the first flash worked with OpenWrt's own image; (c) no, install wick by hand on OpenWrt's own image (section 5.5) | (b): learn the hardware first, then bake the image |
| Q2 | **What is on the router now?** Xiaomi's firmware, DD-WRT (which version) or OpenWrt (which version)? You said it may be DD-WRT; the OpenWrt wiki for this model never mentions DD-WRT. Until you say, the DD-WRT bundle is "unconfirmed", and the way in is not chosen. | read it: log in to the router's page, or boot with the serial log and send the first screen | answer before the first flash |
| Q3 | **Base: OpenWrt's own image, or Dreyk007's build?** Dreyk007's build has hardware NAT and 46 Wi-Fi fixes, but a licence shown as "Other" on GitHub, a public default Wi-Fi password and its own update mechanism. | (a) OpenWrt's image + wick, take Dreyk007's fixes as ideas (and patches, one by one, where the licence allows); (b) Dreyk007's build as the base | (a) |
| Q4 | **Is the serial cable bought, and do you accept opening the case?** Recovery depends on it. | (a) buy a 3.3 V USB serial adapter first; (b) go without | (a). Do not flash without it |
| Q5 | **Hardware offload and WED: turn both on by default in wick?** Your line says wick's defaults should turn both on. One thing found while reading: OpenWrt's 25.12.6 Wi-Fi driver, with WED on, has a known problem on this chip: received frames from 5 GHz clients are not put back in order, which can cost speed. Dreyk007 patched it (patch `0345`, accepted by the kernel list on 2026-11-28 [p]); OpenWrt 25.12.6 does not carry it. | (a) on, and carry the patch in our image; (b) offload on, WED off until the fix is in OpenWrt; (c) both off in the first release | (b) for the first image, (a) once the fix is in a release |
| Q6 | **The boot-flag values.** Your brief says set `flag_try_sys1_failed` and `flag_try_sys2_failed` to 8; Dreyk007's boot script sets them to 0 at every boot. Which is right for the 2022 bootloader? | (a) use 8 and check after every reboot; (b) read the wiki page yourself and give the exact lines | (b) |
| Q7 | **Does wick turn off OpenWrt's firewall (fw4) and take over the rules in a later release?** The first release keeps it (section 7 of the comparison page). | (a) keep fw4 and add wick's table beside it; (b) wick replaces it | (a) for now |
| Q8 | **The Wi-Fi job: two radios.** The job has one radio. For this router, which should it do first: (a) one network name on both bands, (b) two names, (c) 5 GHz only to begin with? | | (a) once the job can handle two radios; (c) as a stop-gap |
| Q9 | **May wick write to `u-boot-env`** (the Risk 1 fix) as a one-time, shown plan, or is that always by hand? It is the one change that can brick the router if it goes wrong. | (a) by hand, with this checklist; (b) a wick plan with a keep step | (a). It cannot be undone by "keep" |
