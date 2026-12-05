# wick-router and OpenWrt on the Xiaomi Redmi AX6S: what is in the box, how the jobs map, and what an image would weigh

Written 2026-12-05 on branch `dev/ax6s` (from `a18a0c2`), for the owner's router RB03. Same idea as
[dd-wrt.md](dd-wrt.md): put the two side by side with numbers that say where they came from. The
board itself is in [boards/xiaomi-redmi-ax6s.md](../boards/xiaomi-redmi-ax6s.md), with the first-run
checklist.

Every number carries a label:

| Label | Meaning |
|---|---|
| **[m]** | measured here, on files downloaded for this page; the file is named |
| **[p]** | published by someone else (source named) |
| **[e]** | estimated; how is said |
| **(unverified)** | not confirmed; what was tried is said |

**Nothing here ran on a router.** The files were read on a Mac, never run. The OpenWrt wiki page
for this model blocks automated reading, so it was not fetched; the facts from it are the owner's,
relayed.

## In plain words

OpenWrt is a router firmware: a small Linux with a set of helper programs (one hands out
addresses, one runs the Wi-Fi, one keeps strangers out) and a web page, LuCI, to change their
settings. wick-router does the same jobs with its own program, written in Rust, and its own
pages.

For this router, the plan is to **keep OpenWrt underneath** and put wick on top, instead of making
a Linux of our own. OpenWrt has the drivers for the two Wi-Fi chips and the switch, the way to
write the flash safely, and a recovery path; none of that is wick's to redo. Then the question is
how much of OpenWrt wick can leave alone and how much it must replace.

What this page found:

- **OpenWrt's own image is small:** 10.6 MiB to flash, 154 packages, of which LuCI is a small part
  [m]. A build with wick, the few tools it needs and the full Wi-Fi daemon would be **about 14.2 MiB** [e] (13.3 MiB with only wick on the official set), much less than Dreyk007's popular extra-featured build (17.4 MiB [m]), and it still leaves about 80 to 88 MiB of the 111 MiB flash free for settings and data [e].
- **wick runs only part of its jobs on this image today.** Of its 29 jobs, 10 run with the few extra tools of section 9, 8 run only in part, and 11 need a new way written for OpenWrt (section 7).
  The reason is simple: many of wick's ways drive NetworkManager (`nmcli`) or systemd, and
  OpenWrt has neither. It has `uci`, `ubus` and `netifd`.
- **The Wi-Fi job needs real work for this chip** (section 10): it assumes one radio (this router
  has two), a hostapd of its own under systemd (OpenWrt has one shared `wpad` under `procd`), and
  channels up to 80 MHz (the 5 GHz radio can do 160).
- **Hardware offload is the big win and wick does not know it exists.** The router's packet
  engine (PPE) and Wi-Fi offload (WED) move traffic without the CPU. A third-party build says it
  is line-rate with almost no CPU load with them on [p]. wick must set them up, and must count
  traffic that never reaches the CPU.

The rest is the exact version.

## 1. What was downloaded and checked

All from `downloads.openwrt.org` and the GitHub release the owner approved, into a scratch folder
outside the repository, each source in its own folder. Nothing was run; the root file systems were
unpacked with `unsquashfs` on the Mac, read only. `squashfs-tools` came from Homebrew under
its formula name `squashfs` (the package `squashfs-tools` that was approved is that program).

| File | Size (bytes) | Check |
|---|---|---|
| OpenWrt 25.12.6 `...xiaomi_redmi-router-ax6s-squashfs-sysupgrade.itb` | 11,108,971 (10.59 MiB) | matches `sha256sums` [m] |
| OpenWrt 25.12.6 `...xiaomi_redmi-router-ax6s-factory.bin` | 12,976,128 (12.37 MiB) | matches `sha256sums` [m] |
| OpenWrt 25.12.6 `profiles.json`, `config.buildinfo`, `feeds.buildinfo`, `version.buildinfo`, `sha256sums`, `openwrt-25.12.6-mediatek-mt7622.manifest` (151 packages; the target's, not this device's), `packages/index.json`, `packages/packages.adb` | small | the manifest matches the `sha256sums` line (`ee89c477...`); the others are not listed there |
| Dreyk007 `v25.12.6-ax3200-r16`: sysupgrade `.itb` | 18,236,011 (17.39 MiB) | matches its `sha256sums` [m] |
| same: `factory.bin` | 20,316,160 (19.37 MiB) | matches [m] |
| same: `initramfs-recovery.itb` 15,794,176; `ubi-loader.itb` 249,936; two `mt7622-ram-*-bl2.bin` (54,488 each); `.manifest` (276 packages); `config.buildinfo`; `feeds.buildinfo`; `profiles.json`; `release.json`; `version.buildinfo` | | all match [m] |

**Not downloaded:** the ImageBuilder (not approved; it is 121,816,522 bytes by the server's header,
116.2 MiB, and needs Linux); any Xiaomi firmware. **Not on the OpenWrt server for this device:** a
per-device `.manifest`. The target manifest is the whole `mt7622` target; the device's list was
read instead from the image's own package database (`/lib/apk/db/installed`) [m]. The image has
154 packages; the target manifest has 151; the difference is `kmod-mt7915-firmware`,
`kmod-mt7915e` and `kmod-thermal` [m].

The image is **not** a tar of a kernel and a root file system. It is a **FIT** image
(`d00dfeed`): a device-tree-format container with `kernel-1` (gzip, 5,903,909 bytes), `fdt-1`
(29,489 bytes) and `rootfs-1` (a squashfs, xz, 5,165,056 bytes with padding) [m]. The squashfs was
cut out by its offset and unpacked.

## 2. The kernel and the packages

### 2.1 The kernel

| | OpenWrt 25.12.6 | Dreyk007 r16 |
|---|---|---|
| Linux | **6.12.112** [m] | 6.12.112 [m] |
| Vermagic | `685dcedeed3538a4cc670fc3fd59eac1` | the same (so the official `kmod-` packages load) [m] |
| Built with | GCC 14.3.0, binutils 2.44, `-Os` [m] (the string in the kernel) | GCC 15.3.0, `-O2 -mcpu=cortex-a53+crypto+crc`, LTO [p] |
| Kernel in the image | 5,903,909 B compressed; 13,277,192 B unpacked [m] | 5,799,768 B compressed [m] |
| Build | `r33311-981c978eff`, squashfs made 2026-10-17 [m] | the same base `r33311`, squashfs made 2026-11-22 [m] |
| `mtk_wed` | built into the kernel [m] (the strings `mtk_wed`, `mtk_wed_amsdu_init` are in the unpacked kernel) | yes [p] |
| `wed_enable` | not set: OpenWrt leaves it off [p] | `options mt7915e wed_enable=Y` in `/etc/modules.conf` [p] |

### 2.2 What the image has (OpenWrt 25.12.6 [m], from `/lib/apk/db/installed`)

The packages OpenWrt lists as the default for this device (`profiles.json`, `default_packages`,
plus the device's `kmod-mt7915-firmware`): `apk-mbedtls base-files ca-bundle dnsmasq dropbear
firewall4 fitblk fstools kmod-gpio-button-hotplug kmod-leds-gpio kmod-mt7622-firmware
kmod-nft-offload libc libgcc libustream-mbedtls logd mtd netifd nftables odhcp6c
odhcpd-ipv6only ppp ppp-mod-pppoe procd-ujail uboot-envtools uci uclient-fetch urandom-seed urngd
wpad-basic-mbedtls`. The official image adds LuCI on top (`luci`, `luci-light`, `luci-ssl`,
`uhttpd`, `rpcd` and friends, `owut` and the attended-sysupgrade page).

The pieces wick cares about, and their versions:

| Piece | What it is here | Package, version |
|---|---|---|
| Firewall | **firewall4** (fw4) writes nftables rules from `/etc/config/firewall`; kernel offload from `kmod-nft-offload` | `firewall4 2025.03.17`, `nftables-json 1.1.6`, `kmod-nft-offload` |
| Addresses, names | **dnsmasq** (DHCP and DNS for IPv4) | `dnsmasq 2.93` |
| IPv6 | **odhcpd** (router advertisements, DHCPv6), client `odhcp6c` | `odhcpd-ipv6only 2026.06.29`, `odhcp6c 2026.06.27` |
| Wi-Fi | **wpad-basic-mbedtls** (one program, hostapd and wpa_supplicant together, WPA3 included, no 802.11v, no enterprise) | `wpad-basic-mbedtls 2025.08.26`, `hostapd-common`, `iw 6.17`, `wifi-scripts 1.0` (ucode that turns `/etc/config/wireless` into hostapd settings) |
| Driver | **mt76**, built outside the kernel tree with mac80211 | `kmod-mac80211`, `kmod-cfg80211` (6.18.55 backport), `kmod-mt76-core`, `kmod-mt7915e`, `kmod-mt7615e` (the SoC radio), `kmod-mt7915-firmware` 1.5 MB, `kmod-mt7622-firmware` 0.4 MB; mt76 git 2026-03-19 |
| Interfaces | **netifd** owns interfaces, bridges, Wi-Fi bring-up, protocols (dhcp, static, pppoe) | `netifd 2026.02.26` |
| Services | **procd** starts and watches services; `ubus` is the message bus; `uci` is the settings store | `procd-ujail 2026.03.13`, `ubus 2026.06.28`, `uci 2025.12.02` |
| Packages | **apk** (replaced opkg in 25.12) | `apk-mbedtls 3.0.5` |
| Shell and tools | busybox with these applets only: `ip`, `ifconfig`, `route`, `brctl`, `ping`, `traceroute`, `nslookup`, `ntpd`, `udhcpc`, `date`, `netstat` and so on (117 listed) | `busybox 1.37.0` |
| Remote login | dropbear | `dropbear 2025.89` |
| Flash tools | `mtd`, `ubi-utils`, `fstools`, `uboot-envtools` (`fw_printenv`, `fw_setenv`) | present |
| Regulatory | `wireless-regdb` and `/lib/firmware/regulatory.db` | present |

**Not in the image, and wick's ways look for:** `ip` with JSON output (the image has busybox's `ip`,
and wick reads `ip -j`), `ss`, `tc`, `curl`, `chronyd`, `gpg`, `install` (not in busybox's list),
`resolvectl`, `conntrack`, `hostapd_cli`, `hostnamectl`, `systemctl`, `nmcli`, `apt-get` [m]. Section 7
says which jobs each absence stops.

The busybox applet list was read from the binary's own table (117 names): treat "not an applet" as
firm and "this applet does what wick needs" (for example `ip link add type bridge`) as
(unverified: busybox's `ip` is a reduced one).

### 2.3 Sizes of the largest parts [m]

By installed size, from the package database (bytes on the file system, before compression): the
5 GHz Wi-Fi firmware 1.52 MB, `wpad-basic-mbedtls` 1.14 MB, `kmod-mac80211` 0.94 MB,
`nftables-json` 0.81 MB, `luci-base` 0.74 MB, `libmbedtls21` 0.72 MB, `libc` 0.59 MB,
`kmod-cfg80211` 0.51 MB, `busybox` 0.43 MB. All 154 packages: **15.67 MB installed, 6.48 MB as
packages**. Dreyk007's 276: **38.07 MB installed, 15.73 MB as packages** [m].

## 3. The default configuration (the extracted root file system [m])

Read from `/etc/config`, `/etc/board.d`, `/bin/config_generate`, `/lib/wifi/mac80211.uc` and
`/etc/uci-defaults` of the official image.

**Which files exist at all:** `/etc/config/` holds only `dhcp`, `dropbear`, `firewall`, `luci`,
`rpcd` and `uhttpd`. **`network`, `wireless` and `system` do not exist in the image.** They are
written on the first boot, by `/bin/config_generate` (network and system, from the board's
description in `/etc/board.json`) and by the Wi-Fi detection (`wifi config`, run from `/etc/board.d`
and `/lib/wifi/mac80211.uc`, which finds the radios and writes `wireless`). So **what follows for
`network` and `wireless` is what those scripts write; it was read from the scripts, not seen in a
file.**

### 3.1 `network` (written at first boot)

- `lan1`, `lan2`, `lan3` go into a bridge `br-lan`; `wan` is the fourth port (`/etc/board.d/02_network`:
  `ucidef_set_interfaces_lan_wan "lan1 lan2 lan3" wan`).
- `lan`: static, **192.168.1.1/24**, `ip6assign 60`; a random ULA prefix is made (`ula_prefix 'auto'`).
- `wan`: DHCP client; `wan6`: DHCPv6 client on the same port.
- `loopback` as usual. The WAN and label addresses come from the `ethaddr_wan` value in the
  `bdata` partition (`mtd_get_mac_ascii bdata ethaddr_wan`).
- On a router that had OpenWrt before: the script `05_fix-compat-version` sets
  `system.@system[0].compat_version` (the setting of Risk 4).

### 3.2 `wireless` (written at first boot)

One `wifi-device` per radio and one `wifi-iface` on it: `radio0` is the first radio found
(2.4 GHz: HT20, channel `auto`), `radio1` the 5 GHz one (the widest mode its abilities give,
capped at 80 MHz: **`HE80`**, channel `auto`). Each `wifi-iface`: `mode ap`, `network lan`, SSID
`OpenWrt`, **encryption `none`**, **`disabled 1`** (so no open network is ever on the air by
default). The country is empty. If the bootloader's settings hold `owrt_ssid` and `owrt_wifi_key`
(and `owrt_country`), the script `05_fw_defaults` uses them instead and turns the radios on with
`sae-mixed`. Which radio is `radio0` is decided at probe time (the radio's order is not fixed):
read it on the board.

### 3.3 `firewall` (a real file)

`defaults`: `syn_flood 1`, `input REJECT`, `output ACCEPT`, `forward REJECT`. Zones `lan` (accept
all) and `wan` (`input REJECT`, `forward DROP`, `masq 1`, `mtu_fix 1`; networks `wan` and `wan6`);
one forwarding `lan` to `wan`. Rules open from `wan`: DHCP renew (UDP 68), IPv4 ping, IGMP,
DHCPv6 replies (UDP 546), MLD, essential ICMPv6 (input and forward, rate-limited), IPsec ESP and
ISAKMP (UDP 500) to `lan`. **Offload is not on** (`flow_offloading` is not set).

### 3.4 `dhcp` (a real file)

`dnsmasq`: `domainneeded`, `boguspriv`, `rebind_protection 1`, `local '/lan/'`, `domain 'lan'`,
`expandhosts`, `cachesize 1000`, `authoritative`, `readethers`, lease file `/tmp/dhcp.leases`,
`localservice 1`, `ednspacket_max 1232`. `dhcp lan`: pool **start 100, limit 150, lease 12h**
(addresses 192.168.1.100 to .249). `dhcp wan`: `ignore 1`. The first-boot script `15_odhcpd` adds
the `odhcpd` section and turns on DHCPv4 server mode and IPv6 router advertisements on `lan`.

### 3.5 The rest

- `dropbear`: port 22, password login on, root password login on (no password is set until you
  set one; `ssh root@192.168.1.1`).
- `/etc/sysctl.d/10-default.conf`: IPv4 and IPv6 forwarding on, `arp_ignore 1`, `tcp_syncookies`,
  `bpf_jit_enable 1`; conntrack: accounting on, TCP established timeout 7440 s, UDP 60 s / 180 s
  stream.
- Services started at boot, in order (`/etc/rc.d`): `sysfixtime`, `urngd`, `boot`, `system`,
  `sysctl`, `log`, `rpcd`, `dnsmasq`, `dropbear`, `firewall`, `wpad`, `network`, `packet_steering`,
  `odhcpd`, `cron`, `uhttpd`, `ucitrack`, `gpio_switch`, `done`, `led`, `sysntpd`, `bootcount`,
  `ubihealthd`, `urandom_seed`.

Dreyk007's build changes the defaults in a script that runs once (`99-custom-settings`) [p]: flow
offload on (software and hardware), packet steering mode 2, an `fw4` with `DROP` instead of
`REJECT` and `drop_invalid`, ssh on `lan` only, Wi-Fi **on** with a public default password,
channel 36 / HE80 on 5 GHz and country `PA`, zram swap of 120 MB, TCP BBR, a conntrack table of
32,768, the NTP server on. See section 6.

## 4. The flash, the free space, the RAM left for wick

| | OpenWrt 25.12.6 | Dreyk007 r16 | wick image (estimate, section 9) |
|---|---|---|---|
| Image to flash (sysupgrade) | 11,108,971 B = 10.59 MiB [m] | 18,236,011 B = 17.39 MiB [m] | 14,860,907 B = **14.17 MiB**, about 14.2 with `ss` and `hostapd-utils` (the "E" build, the recipe) [e] |
| The `fit` volume in UBI | 88 blocks of 126,976 B = 11,173,888 B [m] | 144 blocks = 18,284,544 B [m] | 117 blocks [e] |
| Root file system (squashfs, xz) | 5,163,808 B [m] | 12,395,789 B [m] | 8,916,992 B [e] |
| UBI container (`mtd9`) | 111 MiB = 888 blocks [o] | the same | the same |
| Left for `/overlay` | about 866 − 88 = 778 blocks of which UBIFS keeps some: **about 88 to 94 MiB** free [e] | about 722 blocks: **about 82 to 88 MiB** [e] | 866 − 117 = 749 blocks: **about 80 to 88 MiB** [e] |
| Kernel part of the image | 5.63 MiB (55 % of the image) [m] | 5.53 MiB [m] | the same kernel, 5.63 MiB [e] |

How the `/overlay` figure is worked out: UBI keeps back blocks for its own table (2), wear
levelling (1) and a share for blocks that wear out (the default reserves about 2 % of the
container [e]), so about 866 of 888 are usable; the `fit` volume takes its blocks; what is left
becomes the UBIFS volume `rootfs_data`; UBIFS keeps part of that for its journal and index (a
few MiB [e]). The figure is a range, and the board's `df -h /overlay` is the one that counts.
**All three columns leave 80 MiB or more.** The image is not what limits wick on this router.

**RAM** [p] (Dreyk007 RESEARCH.md, section 8): 242 MB usable of 256. MemAvailable five minutes
after boot: **114 MB** for its full build, **134 MB** for a stripped build with no package manager,
no PPPoE, no SQM. WAN up 20.6 to 21.0 s after power-on for the full build, 17.5 to 17.9 s for the
stripped one. The OpenWrt image without LuCI is between the two, so **about 125 to 135 MB
available** [e]. wickd's budget is 20 MB idle (docs/memory-caps.md), which leaves **about
105 to 115 MB** for everything else [e]. RAM, not flash, is where wick's cost shows: a block list of
500,000 names is 24 MB in dnsmasq (memory-caps.md), and `/var` is memory on OpenWrt.

## 5. Official OpenWrt against Dreyk007: the diff

### 5.1 What it is

`Dreyk007/openwrt-ax3200`, branch `xq-25.12`: a fork of the OpenWrt `v25.12.6` tag, with the
`remittor` tree's changes for these devices, and commits of its own [p] (README and
UPGRADING.md of the repository). The release r16 was built 2026-11-22 by GitHub Actions; the tag
is `v25.12.6-ax3200-r16`, dated 2026-11-23 [m] (`release.json`). Pushed to as late as
2026-12-03 [p] (GitHub). GitHub shows the licence as "Other" [m]; the tree carries OpenWrt's
`COPYING`; the licence of its own additions was not checked.

### 5.2 `config.buildinfo` and the feeds

- **The feeds are the same:** all five `src-git` lines in `feeds.buildinfo` are byte for byte the
  same commits [m]. Same LuCI, same packages feed.
- **`config.buildinfo`** (the settings the image was built with) differs in these ways [m]:
  - the official file builds all 24 mt7622 device variants (`CONFIG_TARGET_MULTI_PROFILE`, `ALL_NONSHARED`,
    SDK and ImageBuilder on); Dreyk007's builds one;
  - **compiler:** `CONFIG_GCC_VERSION="15.3.0"` and `CONFIG_TARGET_OPTIMIZATION="-O2 -pipe
    -mcpu=cortex-a53+crypto+crc"` (the official one is `-Os`, GCC 14.3);
  - **hardening:** `CONFIG_PKG_FORTIFY_SOURCE_2=y`;
  - **Wi-Fi defaults baked in:** `CONFIG_PACKAGE_MAC80211_ENABLE=y`, `..._COUNTRY="PA"`,
    `..._ENCRYPTION="psk2+ccmp"`, `..._PASSWORD="12345678"` (the Wi-Fi is on, with a public
    password, from the first boot);
  - **zram and kernel options:** `KERNEL_ZRAM_*`, lz4 as the default;
  - **languages:** Russian LuCI (`LUCI_LANG_ru`) and the Footstrap theme.

### 5.3 The package manifests

| | Official (the image's database) | Dreyk007 (its `.manifest`, and its image's database) |
|---|---|---|
| Packages | 154 | **276** |
| Packages as files | 6.48 MB | 15.73 MB |
| Installed | 15.67 MB | 38.07 MB |

**Only in the official image (6):** `attendedsysupgrade-common`, `luci-app-attendedsysupgrade`,
`owut` (the "attended sysupgrade" web page), `rpcd-mod-rpcsys`, `ucode-mod-uclient`, and
`wpad-basic-mbedtls` (replaced by the full `wpad-mbedtls`: 2.41 MB installed against 1.14 MB, the
extra is 802.11v, WPS, enterprise (802.1X), mesh and DPP).

**Only in Dreyk007's (128), by purpose:**

| Purpose | Packages |
|---|---|
| Tools | `curl`, `htop`, `nano`, `iperf3`, `mtr-nojson`, `tcpdump-mini`, `ethtool`, `etherwake`, `bind-dig`, `lm-sensors`, `ip-full`, `tc-tiny`, `iptables-nft`, `xtables-nft` |
| Statistics and accounting | `collectd` and eleven modules, `rrdtool1`, `nlbwmon` (per-client traffic), `luci-app-statistics`, `luci-app-nlbwmon` |
| Shaping, hardware path | `sqm-scripts`, `kmod-sched-core`, `-cake`, `-flower`, `-bpf`, `kmod-ifb`, `bridger`, `libbpf1`, `libelf1`, `luci-app-sqm` |
| Services | `https-dns-proxy` (DNS over HTTPS), `miniupnpd-nftables` (UPnP), `ddns-scripts`, `watchcat`, `wifischedule`, `ttyd` (web terminal), `xl2tpd` and `kmod-l2tp`, `zram-swap` and `kmod-zram`, `kmod-tcp-bbr` |
| The build's own pages | `luci-app-tuning` (operating modes), `luci-app-fwupdate` (updates), `luci-theme-footstrap` |
| Russian translations | 17 `luci-i18n-*-ru` |

**Version differences in shared packages** [m]: `ppp` 2.5.2 to 2.5.5, `dnsmasq` r1 to r2 (the
dnsmasq developer's security fixes and a faster hosts-file loader [p]), `libgcc` 14.3 to 15.3,
`netifd` r2 to r3, `wifi-scripts` r1 to r2, `uhttpd`, `libubox`, `jshn` newer, `ca-bundle` r2,
`hostapd-common` r6 to r8, and the **mt76 packages r3 to r7** (the Wi-Fi driver, the most
important one for wick).

### 5.4 The Wi-Fi driver and hostapd fixes, and the offload patches

From Dreyk007's UPGRADING.md and README [p], with the patch file names read from its tree [m].

**mt76 (the Wi-Fi driver):** 46 patches `0300` to `0346` on top of OpenWrt 25.12's mt76 (git
2026-03-19 plus the fixes of Linux 6.18.55): 44 from `openwrt/mt76` master (up to 2026-11-20), 2
its own. By theme [m, from the names]:

- **Station add and remove races (wcid):** `0300` to `0304`, `0330` to `0335`, `0339`, `0343`.
- **A radio firmware crash and recovery (SER):** `0306` ("trigger L1 SER on PLE MDP RIOC hang"),
  `0307` (stuck TX queues after a restart).
- **Aggregation and reordering of received frames:** `0337` to `0342` (A-MSDU, block-ack and PN
  checks), `0346` (replayed frames freed), **`0345` (reorder received frames when WED does not
  handle receive: MT7622 with `wed_enable`; its own patch, sent to linux-wireless and accepted on
  2026-11-28 [p])**.
- **Capabilities reported to clients:** `0311` (HE DCM), `0312` (VHT Rx STBC), `0309` (TX
  aggregation on the voice queue).
- **Length checks on firmware replies (hardening):** `0313` to `0328`.
- **Noise and survey:** `0316` (noise floor), `0329` (the channel survey).
- **TWT:** `0333`, `0334`.
- **The 2.4 GHz radio's adaptive sensitivity (SCS)**, which a driver bug had kept at its default
  since 2022 (`README`, section 4): "halved the time the radio considered the channel busy"
  (31 to 15 %) on a busy channel [p].

**hostapd:** `471-acs_survey_fallback_one_log`, `472-acs_scan_duration` (automatic channel choice
when a radio lacks survey fields; one log line per run) and `923-AP-ignore-a-Deauth-Disassoc-TX-status`
(a crash on a late status) [m, names]; plus a cherry-pick of `56d466a75d` (the country is applied
with `iw reg set` **before** hostapd reads the channel flags), and a change that stops
automatic-channel choice from using DFS at 160 MHz unless a whole block is usable [p].

**Hardware offload and the counters (WED, PPE):** `970` to `976` in `target/linux/mediatek/patches-6.12/`:
the PPE flow counters kept correct (taken from the MIB and saved before a flow is dropped or
re-bound), counters of hardware flows fetched before removal, hardware flows flushed before the
flowtable is unbound (a firewall reload left entries behind), stale entries replaced, 64-bit
conntrack counts, and the layer-2 flow kept when a sub-flow ends (needed by `bridger`). **Without
them, per-client traffic statistics miss part of offloaded traffic or jump by about 4 GB** [p]
(README, section 2). That is what wick's `usage` job reads (section 7, row 28).

**Other kernel patches:** `977` (a TCP-options use-after-free, CVE-2026-98432 as numbered by the
repository, fixed in Linux 6.12.113 [p]), `978` (no kernel panic when NFQUEUE reinjects an unexpected
packet), `979` to `984` (PPPoE and ppp fixes, PPPoE receive offload), `985` to `987` (flowtable
fixes), and `799-0x` (the switch's hardware port counters as the statistics of `wan` and `lan1`
to `lan3`).

**Boot protection:** an init script, `bootcount`, run at every boot, repairs the bootloader settings of Risk 1 if they drifted. **The official 25.12.6 image has a `bootcount` script too, but with no case for this router** (it handles only two D-Link boards and the Linksys E8450) [m]: so the official image does nothing about the six-reboot problem. Dreyk007's added case [m] sets `boot_wait on`, `uart_en 1`, `boot_fw1 "run boot_rd_img;bootm"`, `flag_boot_rootfs 0`, `flag_boot_success 1`, `flag_last_success 1` and **`flag_try_sys1_failed 0`, `flag_try_sys2_failed 0`**, and writes only the values that differ (no needless flash writes). Both images set up `fw_printenv`/`fw_setenv` for this router: the settings in `/dev/mtd3` and a second settings area in `/dev/mtd4`, with offsets `0x10000` and `0x40000` (`30_uboot-envtools`) [m].

**What we should take, and what not:** the mt76 fixes `0300` to `0346` and hostapd's three are
bug fixes with clear aims; the offload and counter patches matter only once wick turns offload on.
They are a source of ideas and, one by one and where the licence allows, patches. They are not a
base (board page, Q3).

## 6. Install path: apk, not opkg

- **On OpenWrt 25.12 the package manager is `apk`**, which does not read `.ipk`. wick's `.ipk` package
  (`packaging/openwrt/`, built by `package.sh --kind ipk`) is for 24.10 and earlier. An `apk` package
  is a follow-up (docs/install.md, "apk (OpenWrt 25.12)"): it needs `apk mkpkg`, which a laptop does
  not have. Until then, on 25.12, wick goes on by hand (copy `wickd` and the four scripts of
  `init/openwrt/`, `enable` each), **or it is baked into the image** (section 9), which is the
  better way for a router.
- **Package sizes on this architecture** (`aarch64_cortex-a53`, the official feeds, by the server's
  `content-length`) [m]: `ip-full` 240,379 B, `ss` 45,202, `hostapd-utils` 22,832, `tc-tiny` 171,753,
  `chrony` 142,068, `conntrack` 26,796, `curl` 76,223, `libcurl4` 271,205, `wireguard-tools` 28,423,
  `dnsmasq-full` 215,028, `wpad-basic-mbedtls` 565,012, `tailscale` 10,721,980.
- Sysupgrade on this device is `fit_do_upgrade` from `/lib/upgrade/platform.sh` [m]. Image
  check on the router: `ubus call system validate_firmware_image` and `sysupgrade -T`.

## 7. How each wick job maps onto OpenWrt

wick has **29 jobs**, one folder each in `packages/router/src/jobs/`. A **way** is one program doing
a job (the glossary). A way is used only if every program it needs is present
(`Concept::probe`); otherwise its page says "needs something". The table says, for each job:
which ways exist and what they need; whether they can run **on OpenWrt's own image as it is**
(Y), **with the few tools of section 9** (P: part of the job, or the way fights with an OpenWrt
daemon), or **not at all** (N: needs NetworkManager, systemd or apt); what OpenWrt does itself;
and the parity.

**Parity** here is: Y, P, N for "does the job fully / partly / not". "OpenWrt" is the
stock image with LuCI plus the usual packages; "wick on it" is wick running on the OpenWrt image
with the section 9 tools, with the ways wick has today (no new ways).

| # | Job | wick's ways and what they need | Runs on the plain image? | What OpenWrt does | Parity: OpenWrt / wick on it |
|---|---|---|---|---|---|
| 1 | access_rules | `nftables` (`nft`) | Y: `nft` is there | fw4 rules in `/etc/config/firewall`; time windows by `fw4` | Y / Y |
| 2 | address_pool | `dnsmasq` (`dnsmasq`); `nm_shared` (`nmcli`) | P: dnsmasq is there but **procd starts it from uci-written files**; wick's own file and restart would fight | `dhcp` config, dnsmasq | Y / P |
| 3 | address_sharing | `nm_shared` (`nmcli`, `nft`); `wick_table` (`nft`) | P: `wick_table` runs, **but fw4 already masquerades**; two NAT tables | fw4 `masq 1` on the wan zone | Y / P |
| 4 | admin_access | `wickd` (`ip`, `ss`) | P: `ss` missing; `ip` is busybox's | dropbear and uhttpd config | Y / Y with `ss`, `ip-full` |
| 5 | backup | `gpg` (`gpg`, `install`); `plain` (`install`) | N: neither `gpg` nor `install` is in the image | `sysupgrade -b` archive; LuCI's backup page | Y / N |
| 6 | blocklist | `dnsmasq_hosts` (`curl`, `dnsmasq`, `nmcli`) | N: `curl`, `nmcli` missing | `adblock` package (extra) | P / N |
| 7 | board | none | Y: needs only `/sys` and `iw`; **no profile for this board in the table yet** (ticket AX6S-9) | `ubus call system board` | P / Y |
| 8 | devices | `neighbours` (`ip`, `iw`) | P: needs `ip` with JSON | LuCI status pages, `iwinfo` | Y / Y with `ip-full` |
| 9 | diagnostics | `tools` (`ip`, ping, traceroute, nslookup) | Y: busybox has them | LuCI's diagnostics page | Y / Y |
| 10 | door_forwarding | `nftables` (`nft`) | Y, **beside fw4's redirects** | `config redirect` | Y / Y |
| 11 | gatekeeper | `nftables` (`nft`) | Y, beside fw4 | fw4 zones | Y / Y |
| 12 | guest_network | `nftables` (`nft`); needs a guest bridge and a second Wi-Fi name | P: Wi-Fi part is the wireless job's (section 10) | a second `wifi-iface` plus an interface and zone | Y / P |
| 13 | health_checks | `native` (`ping`, `systemctl`) | P: `systemctl` missing; **procd's `ubus call service list` is the OpenWrt way** | `watchcat` (extra) | P / P |
| 14 | home_network | `nm_bridge`, `routed` (`nmcli`) | N | `network` config, netifd | Y / N |
| 15 | hosting | `nm_dnsmasq_curl` (`curl`, `dnsmasq`, `nmcli`) | N, and by decision (A207, H11) OpenWrt gets only the VPN and known servers | none | N / N |
| 16 | ipv6 | `nm_dnsmasq` (`dnsmasq`, `nmcli`) | N: OpenWrt does IPv6 by `odhcpd` and `odhcp6c`, not dnsmasq | `odhcpd`, `wan6` | Y / N |
| 17 | load_balancing | `route_metric` (`ip`, `nmcli`) | N | `mwan3` (extra) | P / N |
| 18 | name_lookup | `upstream`, `resolved_dot` (`dnsmasq`, `nmcli`, `resolvectl`) | N: no `resolvectl`; DoT needs `stubby` or DoH `https-dns-proxy` on OpenWrt | dnsmasq `server` lines, `https-dns-proxy` (extra) | P / N |
| 19 | road_map | `iproute2` (`ip`) | P: needs `ip-full` for JSON | `ip route`, LuCI routing page | Y / Y with `ip-full` |
| 20 | road_rules | `iproute2_rules` (`ip`) | P: `ip-full` | `network` `rule` sections | Y / Y with `ip-full` |
| 21 | schedules | `wickd_clock` (`date`); `systemd_timers` (`systemctl`) | Y: the clock way needs only `date` | `cron`; `wifischedule` (extra) | P / Y |
| 22 | software | `apt` (`apt-get`, `systemctl`, `systemd-run`) | N: **needs an apk way** | `apk`, `owut`, attended sysupgrade | Y / N |
| 23 | system | `systemd` (`hostnamectl`, `journalctl`, `systemctl`, `timedatectl`) | N: hostname, time zone and logs on OpenWrt are `uci system`, `logread`, `ubus` | `system` config, `logread` | Y / N |
| 24 | time_server | `chrony` (`chronyd`) | N: busybox `ntpd` is what OpenWrt runs; `chrony` is an extra | `sysntpd` | Y / N (P with `chrony`) |
| 25 | traffic_shaping | `htb_fq_codel`, `cake` (`tc`, `modinfo`) | P: `tc` and the `sch_` modules are extras; **conflicts with hardware offload** (offloaded flows skip the queues) | `sqm-scripts` (extra) | P / P with `tc-tiny`, `kmod-sched-cake` |
| 26 | tunnel | `wireguard_nm` (`nmcli`); `tailscale` (`tailscale`) | N / P: Tailscale is a 10.7 MB package | `wireguard-tools` and `luci-proto-wireguard` (extra) | P / P with Tailscale |
| 27 | uplink | `cable`, `pppoe`, `wifi_client` (`nmcli`, `pppd`, `iw`) | N: no way without `nmcli`. `pppd` and the PPPoE protocol are in the image | `network` `wan`, netifd's `pppoe`, wifi-client | Y / N |
| 28 | usage | `link_counters` (`ip`), `nft_counters` (`nft`) | P: with `ip-full` runs, **but offloaded flows never reach the CPU, so counters undercount** unless the offload patches (`970`-`976`) or hardware counters are read | `nlbwmon` (extra), `collectd` | P / P |
| 29 | wireless_network | `hostapd` (`hostapd`, `iw`); `nm_hotspot` (`nmcli`) | P: programs there; **the way fights `wpad`** (section 10) | `wifi`, `wireless` config, `wpad` | Y / P |

**Counts.** Run as they are on the plain image (Y): jobs 1, 7, 9, 10, 11 and 21 (6). Run once the
section 9 tools are in (`ip-full`, `ss`): jobs 4, 8, 19 and 20 (4 more, so **10 run**). Run **in
part**, or fight an OpenWrt daemon (P): jobs 2, 3, 12, 13, 25, 26, 28 and 29 (**8**). **Need a way
written for OpenWrt** (N: they need NetworkManager, systemd or apt): jobs 5, 6, 14, 15, 16, 17,
18, 22, 23, 24 and 27 (**11**). 10 + 8 + 11 = 29. Counted from the "needs" lines of each way
(`grep` of `Need {` in `packages/router/src/jobs/`) and the image's file list; none ran.

### 7.1 Gaps, each way

**What stock OpenWrt does that wick does not (yet), and the parity pages already say so**
(parity.md, 3.3: 80 % of an expert checklist for both): VLAN and switch settings (the MT7531 is a
DSA switch, `lan1` to `lan3`, `wan` are ports), several uplinks with failover (`mwan3`), UPnP/NAT-PMP,
SQM as a tested package, WireGuard as a first-class tunnel, mesh, LED and button settings, the
package manager and the attended sysupgrade, `ubihealthd`, and many more through its packages.

**What wick does that stock OpenWrt does not:** one plan before any change, with keep-or-undo for
every change (OpenWrt's LuCI has it only for network changes), an observe mode that never changes
anything, an ad-block and threat-list job, a channel planner, a device list with usage, drop
history and a check, hardening presets, one page per job with every option explained, and an
MCP interface.

## 8. Where wick should drive OpenWrt's daemons, and where it should replace them

The brief's rule for the first release: **drive the kernel, the offload (WED, PPE) and hostapd;
do not replace OpenWrt's daemons.** In a table:

| Piece | First release | Later (the owner decides, board page Q7) | What can go wrong |
|---|---|---|---|
| `procd`, `ubus`, `uci`, `netifd` | **keep**; wick reads them; changes go through `uci` and `ubus call network.interface`, so netifd stays the owner of interfaces and bridges | maybe a plain-kernel way for a router with no netifd | wick must never `ip link del` a device netifd made, or netifd undoes it |
| `firewall4` | **keep** its table; **add wick's own nftables table beside it** (its gatekeeper, door, guest and access rules). wick does not edit `/etc/config/firewall` | wick replaces fw4 (removes `firewall4`, 131 KB installed, and with `odhcpd-ipv6only` and `kmod-nft-fib` 3 packages in build D [m]) | two tables mean two sets of rules; a drop in wick's table is final, so is one in fw4's. `fw4 reload` removes only `inet fw4`, not wick's table (unverified) |
| Offload (PPE, WED) | **drive**: put a flowtable in nft (`flags offload`), turn on `flow_offloading_hw`, set `options mt7915e wed_enable=Y` | the same | **WED needs the receive-reorder fix** (`0345`) or 5 GHz uploads slow down [p]; hardware offload and SQM do not mix; counters (section 7, row 28) |
| `dnsmasq` | **keep**; wick drives it through `uci dhcp` and `/tmp/dnsmasq.d/*` for its lists | wick writes the whole file and restarts it | procd restarts dnsmasq on any `dhcp` change; wick's restart is a second restart |
| `odhcpd`, `odhcp6c` | **keep** (IPv6 is theirs) | a wick IPv6 way | |
| `wpad` (hostapd) | **drive**: through `uci wireless` and `wifi reload`, or `ubus call hostapd.<if> config_add`; **not a second hostapd** | the same | section 10 |
| `dropbear` | **keep**; wick's admin job reads and changes `uci dropbear` | | wick's first guard closes ssh on a fresh board (docs/boards/raspberry-pi.md 4a): the AX6S has a bridge `br-lan` and no `br-wick`, so the guard's allowed list must name `br-lan` |
| LuCI (`uhttpd`, `rpcd`, `luci-*`, `cgi-io`) | **remove** (wick's pages replace them): 36 packages, about 0.47 MB less in the compressed root [m] | | the owner loses the old page as a second way in; the serial console and ssh are the way back |
| `apk` | **keep** (software job needs an apk way) | | |
| `owut`, attended sysupgrade | **remove** (a page for the stock update service) | wick's own update way | |

## 9. The smallest image, an estimate, and the recipe

### 9.1 How the estimate was made

1. Take the official image's package database (154 packages).
2. Remove LuCI, `uhttpd`, `rpcd`, `cgi-io`, `owut`, the attended-sysupgrade page and what only
   they needed (`liblucihttp`, `libiwinfo`, five `ucode-mod-` helpers, `px5g`): **36 packages**,
   found by following the package dependencies [m] (the first of the two variants, "no LuCI").
3. Unpack that tree and **actually compress it** with the same program (`mksquashfs`, xz, 256 KiB
   blocks): a trial on the unchanged tree gave 5,193,728 bytes against the real 5,163,808 (0.6 %
   more) [m], so the method is close.
4. Add wick: the real aarch64 binary built from this repository (`target/aarch64-unknown-linux-musl/release/wickd`,
   **7,772,848 bytes**, static, stripped; it **compresses to 3,088,440 bytes with xz** and 4,150,817
   with gzip, which is the `.ipk` size the owner gave) [m], and the four init scripts.
5. Add what wick's ways need that the image lacks (`ip-full` and what it needs: `libbpf1`,
   `libelf1`, from Dreyk007's image, as the closest built copy [m]; `ss` and `hostapd-utils`
   are not counted in the byte totals, **add 0.07 MB** from their package sizes [e]).
6. The image = the same kernel (5,903,909 B) + device tree + this root, in the official FIT
   wrapping: the official image has **5,943,915 bytes** that are not the root file system, so
   image = root (padded to 4 KiB) + 5,943,915.

### 9.2 The result

| Build | Packages | Root (squashfs, xz) [m] | Image (sysupgrade) [e] | `fit` blocks [e] |
|---|---|---|---|---|
| OpenWrt official, as flashed | 154 | 5,163,808 | **11,108,971 B = 10.59 MiB** [m] | 88 [m] |
| the same, rebuilt by trial | 154 | 5,193,728 | 11,137,643 B = 10.62 MiB (the 0.6 % error) | 88 |
| **V1: no LuCI** | 118 | 4,722,688 | 10,666,603 B = 10.17 MiB | 85 |
| **A: V1 + wick** (binary, scripts) | 118 | 7,995,392 | 13,939,307 B = **13.29 MiB** | 110 |
| **B: A + `ip-full`** (+ `ss`, `hostapd-utils`) | 121 | 8,421,376 (+0.07 MB) | 14,365,291 B = **13.70 MiB** (about 13.8 MiB with the two) | 114 |
| **E: B with the full `wpad-mbedtls` instead of `wpad-basic-mbedtls`: the recipe of 9.4** | 121 | 8,916,992 (+0.07 MB) | 14,860,907 B = **14.17 MiB** (about 14.2 MiB with the two) | 117 |
| **C: B + `curl`, `libcurl4`, `libnghttp2`, `tc-tiny`, `kmod-sched-core`, `-cake`, `ethtool`** | 128 | 9,043,968 | 14,987,883 B = **14.29 MiB** | 119 |
| **D: wick-owned later** (B without `firewall4`, `odhcpd-ipv6only`, `kmod-nft-fib`) | 118 | 8,347,648 | 14,291,563 B = 13.63 MiB | 113 |
| Dreyk007 r16, as built | 276 | 12,395,789 | **18,236,011 B = 17.39 MiB** [m] | 144 [m] |

Reading it:

- **wick adds about 3.3 MB to the compressed root** (its xz size is 3.09 MB; the squashfs blocks
  cost a little more). The kernel, at 5.9 MB, is the biggest part of every image, and is the same
  in all (a different kernel configuration is not available to an ImageBuilder, which only
  chooses packages).
- **Without LuCI the official image would be 0.44 MB smaller (4 %)**; wick costs seven times that.
  The recipe's image (E) is about **3.6 MiB larger than the official one and 3.2 MiB smaller than Dreyk007's**; the full Wi-Fi daemon alone costs 0.5 MB of it.
- Dreyk007's is bigger because of its **rootfs** (12.4 MB against 5.2 MB), not its kernel:
  276 packages, LuCI in two languages, `bind-libs` (3.6 MB), `libopenssl3` (5.6 MB installed),
  collectd, a web terminal.
- The estimate's error: the trial's 0.6 % on the unchanged tree; wick's share (3.3 MB) is the
  real binary compressed. The big uncertainty is not the size but the **kernel**: if a package
  pulls a kernel module the official image does not have, the result grows by its size. The
  **sizes will move** when the packages of the 25.12.6 feeds are the ones installed (newer
  revisions: the official feeds now carry `-r7` mt76 and `-r8` wpad against the image's `-r3`
  and `-r6`).
- **Flash is not the limit** (section 4). The limit is RAM and the CPU's speed.

### 9.3 What goes in, what comes out

**Out (the 36 packages above, plus, if wick drives hostapd itself later, nothing more):**
`luci luci-light luci-ssl luci-base luci-mod-admin-full luci-mod-network luci-mod-status
luci-mod-system luci-app-firewall luci-app-package-manager luci-app-attendedsysupgrade
luci-proto-ipv6 luci-proto-ppp luci-lib-uqr luci-theme-bootstrap uhttpd uhttpd-mod-ubus rpcd
rpcd-mod-file rpcd-mod-iwinfo rpcd-mod-luci rpcd-mod-rpcsys rpcd-mod-rrdns rpcd-mod-ucode cgi-io
liblucihttp0 liblucihttp-ucode libiwinfo20230701 libiwinfo-data owut attendedsysupgrade-common
px5g-mbedtls ucode-mod-html ucode-mod-log ucode-mod-math ucode-mod-uclient`.

**Replaced:** `wpad-basic-mbedtls` by `wpad-mbedtls`, because wick writes `bss_transition` (802.11v)
and enterprise settings that the basic build does not know (ticket AX6S-4). Cost: +0.62 MB as a package, +1.27 MB installed [m], +0.5 MB in the compressed root (build E against B, by trial [m]).

**In, because wick's ways need them:** `ip-full` (JSON for `ip -j`), `ss` (admin access),
`hostapd-utils` (`hostapd_cli`, the control program wick's hostapd way reads with). Optional, with
the jobs they open: `curl libcurl4` (blocklist, hosting), `tc-tiny kmod-sched-core kmod-sched-cake`
(traffic shaping), `chrony` (time server), `conntrack`, `wireguard-tools kmod-wireguard` (tunnel),
`tailscale` (10.7 MB: probably an add-on, not in the image).

### 9.4 The recipe (not run)

**Not run. The ImageBuilder was not downloaded** (not approved; 121,816,522 bytes; it runs on
Linux x86-64 only, not on this Mac). It is an **owner step and question** (board page Q1).

The file is
`https://downloads.openwrt.org/releases/25.12.6/targets/mediatek/mt7622/openwrt-imagebuilder-25.12.6-mediatek-mt7622.Linux-x86_64.tar.zst`
(listed on the server; size from the server's header [m]); check it against the release's
`sha256sums` and its `sha256sums.sig` before use.

Make a folder of the files wick puts on the router (`FILES`). The modes below must be set before
the build; the ImageBuilder copies the folder as it is:

```text
files/usr/local/bin/wickd                                   (0755)  the aarch64 build of this repository
files/etc/init.d/wick-helper                                (0755)  from init/openwrt/
files/etc/init.d/wick-apply-kept                            (0755)  from init/openwrt/
files/etc/init.d/wick-apply-kept-network                    (0755)  from init/openwrt/
files/etc/init.d/wickd                                      (0755)  from init/openwrt/
files/etc/hotplug.d/iface/90-wick-apply-kept-network        (0755)  from init/openwrt/hotplug-iface-wick-apply-kept-network
files/etc/uci-defaults/90-wick                              (0755)  first boot: add user and group wick (numbers from 1100), make /etc/wick (0700, wick), enable the four services
```

`90-wick` is the work of `packaging/openwrt/postinst.sh` and `lib.sh`, run once. It must not run
the bootloader-settings fix of Risk 1 unless the owner says so (board page Q9).

Then, on the Linux machine:

```sh
tar --zstd -xf openwrt-imagebuilder-25.12.6-mediatek-mt7622.Linux-x86_64.tar.zst
cd openwrt-imagebuilder-25.12.6-mediatek-mt7622.Linux-x86_64
make info | sed -n '/xiaomi_redmi-router-ax6s/,/^$/p'      # confirms the profile name and the default packages
make image PROFILE=xiaomi_redmi-router-ax6s \
  PACKAGES="-luci -luci-light -luci-ssl -uhttpd -uhttpd-mod-ubus -rpcd -rpcd-mod-file -rpcd-mod-iwinfo -rpcd-mod-luci -rpcd-mod-rpcsys -rpcd-mod-rrdns -rpcd-mod-ucode -cgi-io -owut -attendedsysupgrade-common -wpad-basic-mbedtls wpad-mbedtls hostapd-utils ip-full ss" \
  FILES=/path/to/files \
  BIN_DIR=/path/to/out
```

- The words with a leading `-` take a package out. On this release's ImageBuilder the default
  package list (`profiles.json`) does not name LuCI at all, so some of the `-` words may do
  nothing: `make info` shows the real list (unverified: not run). A `-` word for a package that is
  not in the list is harmless.
- The image to flash is `.../openwrt-25.12.6-mediatek-mt7622-xiaomi_redmi-router-ax6s-squashfs-sysupgrade.itb`
  (and `-factory.bin` for the first install from Xiaomi's firmware).
- The ImageBuilder fetches the packages from `downloads.openwrt.org` when it builds, so it needs
  the network (or a local copy of the feeds).
- **Check the result, never flash it blind:** compare the file's size with section 9.2 (about 14.2 MiB for this recipe); `unsquashfs -ll` its root and look for `usr/local/bin/wickd`, the four scripts and
  absence of `luci`; `sha256sum`; read the FIT with `dumpimage -l` (needs `u-boot-tools`) or by
  the 40 lines of Python used here; compare the package list with `apk` database of the root.
- **Dreyk007's own build recipe is not copied.** It builds from source (20 minutes on a fast
  desktop [p]), not from the ImageBuilder.

## 10. The wireless job against these radios: findings as tickets

Read from `packages/router/src/jobs/wireless_network/` (`mod.rs`, `hostapd.rs`, `channel_plan.rs`, `nm_hotspot.rs`) and
`packages/router/src/programs/iw.rs`, `hostapd.rs`, `service_manager.rs`, at `a18a0c2`. **No code was
changed.** The first lines are the answer to "anything Broadcom- or Atheros-specific?":

**No.** Nothing in the Wi-Fi job is specific to Broadcom or Atheros hardware. It asks the kernel
what the radio can do (`iw phy`, `/sys/class/ieee80211/<phy>`) and writes standard hostapd
settings. `brcmfmac` and Cypress appear only in the Raspberry Pi tables and in comments and test
fixtures about the Pi's radio; nothing in the job branches on them. So the MT7915E and the 2.4 GHz
radio are not foreign to the reader. What fails is the **shape** (one radio, one hostapd, systemd,
80 MHz), not the vendor. The tickets:

| Ticket | Finding | Where | Why it matters on the AX6S | Suggested fix |
|---|---|---|---|---|
| **AX6S-1** (blocks the way) | The hostapd way runs **its own hostapd per radio under systemd**: unit `hostapd@<radio>.service`, file `/etc/hostapd/<radio>.conf`, control socket `/run/hostapd`, bridge `br-wick`. OpenWrt runs **one `wpad` for all radios** from `/etc/config/wireless`, started by procd and netifd; its settings reach it over `ubus` (`hostapd.<ifname>`), the generated files are in `/var/run/hostapd-<phy>.conf` [m: `wifi-scripts` `hostapd.uc`, line 561], and it uses `/var/run/hostapd` for its sockets | `jobs/wireless_network/hostapd.rs` lines 4 to 6, 116, 120, 307, 512, 777 and 956; `programs/service_manager.rs` maps a name to the init script of the manager (it has the Procd manager, but not for a unit `hostapd@x`) | Two hostapd programs on one radio fail (the radio is in use), or the second steals the sockets; netifd would also restart `wpad` and undo wick's file | An OpenWrt way: drive `uci wireless` + `wifi reload`, or `ubus call hostapd.<if> config_add`. Add to `service_manager.rs` the OpenWrt name (`wpad`, not `hostapd`) |
| **AX6S-2** | The job has **one radio and one band at a time** (`Settings.interface`, `band`). The AX6S has **two radios: 2.4 GHz (the SoC's, HT only, no HE) and 5 GHz (MT7915E, HE)**. The job text says "the board has one radio serving the home" | `mod.rs` lines 230, 250 and 1956 | The owner gets one band, or two jobs fighting for the same name. If `iw phy` cannot be read, the template writes `ieee80211ax=1` for any radio (`hostapd.rs` line 816, the fallback `Some(HeAbilities {..})`), and the 2.4 GHz radio has no HE: hostapd would not start | Two radios under one job (one name on both bands, or two names); use the per-band abilities from `iw phy`, and make an unreadable `iw phy` a refusal, not a template |
| **AX6S-3** | **Width stops at 80 MHz**: `WIDTHS_MHZ = [20, 40, 80]`, `check_channel` says "must be 20, 40 or 80", `radio_lines` writes `wide = if 80 {1} else {0}` for `vht_oper_chwidth` and `he_oper_chwidth`. The parsers already know 160 MHz (`iw.rs`: `VHT_CAN_SEND_160_MHZ`, the `HE160/5GHz` line, bonded 160) | `mod.rs` line 124 and 1513; `hostapd.rs` line 768; `iw.rs` lines 982, 1040 and 1109 | The MT7915E lists HE160 (2402 Mbit/s for a 2x2 client against 1201 at 80 MHz [p]); Dreyk007 measured 1.25 to 1.35 Gbit/s wired to a 2x2 HE160 client [p] | Allow 160 where the radio lists it, with `he_oper_chwidth=2` and the segment-0 centre; keep radar rules (a 160 MHz block with DFS channels waits on radar) |
| **AX6S-4** | The job writes **802.11v (`bss_transition=1`)** and WPA2/WPA3-**Enterprise** lines. The image's `wpad-basic-mbedtls` **builds without WNM and without 802.1X** [p] (Dreyk007's README, section 4: the full one "adds 802.11v (WNM) ... WPS, WPA2/WPA3-Enterprise"). The job names the build flags in a comment (`CONFIG_WNM`) but does not read them | `hostapd.rs` lines 59 to 64 and 733 | hostapd refuses to start on a line it does not know ("unknown configuration item"): a plan that turns "roaming help" on would **take the Wi-Fi down** | Install `wpad-mbedtls` (the recipe does); and have the job refuse the settings it cannot test: ask the running hostapd (for example write the file, run `hostapd -t`/check config where the build supports it) or read the package name from `apk info` |
| **AX6S-5** | The country is set in the file (`country_code=`, `ieee80211d=1`) but the **radio's channel list is read from `iw phy` before the country applies**. On OpenWrt 25.12.6 the order was wrong until a fix (`56d466a75d`, which Dreyk007 cherry-picked: "the country is applied with `iw reg set` before hostapd reads the channel flags") [p] | `hostapd.rs` lines 779 and 780; `mod.rs` `check_country_change` (line 636) | The plan's list of allowed channels and its radar checks are for the wrong country; the page says a channel is fine and hostapd then refuses it | Run `iw reg set <cc>` and verify `iw reg get` per radio before reading the rules; add `wireless-regdb` to the "needs" list (it is in the image) |
| **AX6S-6** | **Radar (DFS) and the survey on mt76 are not recorded**: the fixtures are from a Raspberry-Pi-class USB radio and a laptop radio (`iw-phy.txt`, `hostapd-wlp3s0.conf`). mt76's `iw phy` has its own wording for "radar detect widths", the interface combinations (`#{ AP } <= 16`, `#channels <= 1`) and the survey; hostapd's automatic channel choice on mt76 needed patches in OpenWrt (`470-survey_data_fallback`) and more in Dreyk007's (`471`, `472`: one log line per missing field, the scan duration) [p] | `jobs/wireless_network/channel_plan.rs`, `best_channel.rs`; `programs/iw.rs` `parse_radios`, `READ_RADIOS` | The planner may say "no data" or rank channels from missing noise values; the radar widths may be read wrong, so a DFS channel is allowed or refused wrongly | Record `iw phy`, `iw reg get`, `iw dev <if> survey dump`, `iw dev <if> info` for **both** radios on the board and add them as fixtures; make a missing survey field (noise) a "not known" in the planner (it should already: confirm) |
| **AX6S-7** | **wick has no knowledge of hardware offload or WED.** There is no flowtable or offload code in the packages. The jobs that write nft rules (gatekeeper, guest, door, access) write their own table, with no `flowtable` and no `flow add`. The `usage` job counts from `nft` counters and `ip -s link` | `grep` of `packages/` for `flowtable`/`offload`: none outside the SAE line in the Wi-Fi job | With fw4 left in place the offload still works (fw4 owns the flowtable); the day wick replaces fw4, or when the owner expects "offload on" from wick, there is none, and the CPU becomes the limit. With offload on, **counters undercount** (section 5.4) and **shaping (`cake`) is bypassed** | A section "Hardware offload" in a job (the system job or a new one): read `nft list flowtables`, `/sys/module/mt7915e/parameters/wed_enable`, the PPE's debugfs; offer on/off as a plan; warn when shaping is on |
| **AX6S-8** | The **first guard** allows new connections only from loopback, `br-wick` and Tailscale (`server/systemd/first-guard.nft`). On the AX6S the bridge is `br-lan` (netifd's) | `docs/boards/raspberry-pi.md` section 1, `server/systemd/first-guard.nft` | The guard blocks ssh and the pages the moment it starts, and at every boot: the router is out of reach except by serial | Name `br-lan` in the guard on an OpenWrt board, by the board profile |
| **AX6S-9** | **No profile for this board** in `board/profiles.rs` (it has the Raspberry Pi family only): the device-tree `compatible` `xiaomi,redmi-router-ax6s` is not known, so the board page shows no antennas, ports or chip names for it. The ports are read from `/sys` and the driver; the DSA switch is `lan1` to `lan3`, `wan` | `packages/router/src/board/profiles.rs` | The page says "not known" for facts the owner knows | Add a profile with the sources of the board page, once antennas and chips are read on the unit |
| **AX6S-10** | **Guest network:** the second name needs its own BSSID inside the radio's address mask, read from `/sys/class/ieee80211/<phy>/address_mask`. mt76 radios may or may not set it; a bad mask makes hostapd refuse the second BSS. On OpenWrt the guest name would be another `wifi-iface` and zone | `hostapd.rs` lines 51 to 57, 975 | The guest Wi-Fi may not start | Record the mask on the board; with AX6S-1's way the guest network is `uci wireless` + `network` + `firewall` |
| **AX6S-11** | **Country, power and WED limits for 5 GHz:** Dreyk007 uses `PA`, which allows more channels and power; wick's country list and the "radar wait" text come from `iw reg`. The unit's calibration (`factory`) may carry its own region (Xiaomi sells region-locked units) | `mod.rs` `Country`, `check_radio` | A channel listed as legal may not be on this unit | Read `iw reg get` and the `factory` partition's region word on the board; show a notice if they differ |
| **AX6S-12** | **hostapd version string:** `parse_version` reads `hostapd_cli v2.10`; OpenWrt's hostapd is a snapshot (`2025.08.26~ca266cc2`), whose `hostapd_cli -v` prints a `v2.12-devel`-style line (unverified: not run; the test in `programs/hostapd.rs` covers `v2.11-devel`) | `programs/hostapd.rs` lines 56 and 66 | A line it cannot read gives "version could not be read", with a note, not a failure | Add the recorded line of the board as a fixture |
| **AX6S-13** | **`hostapd_cli` missing from the image:** the hostapd way's reads (`status`, `all_sta`) use it; OpenWrt puts it in `hostapd-utils`, not in `wpad`. Without it the way falls back to `iw` (read-only facts) and says so | `hostapd.rs` `Facts`, `programs/hostapd.rs` | Reads are poorer | `hostapd-utils` in the recipe (it is) |

Smaller notes, not tickets: WPA3 needs hostapd 2.10 or later (the image has a newer one); SAE is a
mac80211 feature on mt76 (the radio lists "Device supports SAE with AUTHENTICATE command", expected,
unverified); mesh and WDS are "not planned" in the job and mt76 can do both; the survey needs the
radio to leave the channel for a moment and is only run when the owner asks.

## 11. What is not known yet (and how to find out)

- Which firmware is on the router now: the owner (board page, Q2).
- Whether the unit is one of the shifted-partition units, or has the six-reboot bootloader: the
  commands of the board page, section 5.2.
- Idle memory and boot time of the plain OpenWrt image: the board page, section 6.
- Whether the A53 has the cryptography instructions wick's HTTPS needs: `grep Features /proc/cpuinfo`.
- Whether busybox's `ip` can make bridges and read JSON (it cannot read JSON, by its applet list):
  run it on the board.
- Whether `fw4 reload` leaves another nftables table alone: run it on the board with a test
  table.
- The real `iw phy` of both radios: the board page, section 3.

## Sources

[S1] OpenWrt 25.12.6, `downloads.openwrt.org/releases/25.12.6/targets/mediatek/mt7622/`: the
sysupgrade and factory images of `xiaomi_redmi-router-ax6s`, `profiles.json`, `config.buildinfo`,
`feeds.buildinfo`, `version.buildinfo`, `sha256sums`, `openwrt-25.12.6-mediatek-mt7622.manifest`,
`packages/index.json`, `packages/packages.adb`, and `.../packages/aarch64_cortex-a53/{base,packages}/`
(listings, and the sizes of the files by their `content-length`). Fetched 2026-12-05.
[S2] Dreyk007, `github.com/Dreyk007/openwrt-ax3200`, release `v25.12.6-ax3200-r16` (all files,
checked against its `sha256sums`), and its `README.md`, `UPGRADING.md`, `RESEARCH.md`, `TODO.md` and
file tree, read with `gh api` on 2026-12-05.
[S3] This repository at `a18a0c2`: `packages/router/src/jobs/`, `programs/`, `board/`,
`init/openwrt/`, `packaging/openwrt/`, `docs/install.md`, `docs/memory-caps.md`,
`docs/parity.md`, `docs/dropin/openwrt.md`, and the built binary
`target/aarch64-unknown-linux-musl/release/wickd` (7,772,848 bytes).
[S4] The owner's lane brief of 2026-12-05 (the board, the four risks, the flash layout), which relays
the OpenWrt wiki page `openwrt.org/toh/xiaomi/ax3200`; that page itself was not read.
