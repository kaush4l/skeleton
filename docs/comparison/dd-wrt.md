# wick-router and DD-WRT: a fair comparison, and a plan to measure both

Written 2026-12-01 on branch `dev/swarm-compare` (from `aaf6faf`). Owner's words: *"Show it as
a comparison plan between any DD-WRT generic build with all of the full features, given it's
already written in C, matching efficiency and parity and also stability."* And, on C
libraries (architecture A144): *"Most of the standard library packages are in C and if we can
directly link them, it would also be okay ... It is only the flow around it."*

Every number here carries a label: **measured** (we ran or counted it, and say where),
**published** (someone else's number, with its source), or **estimated** (worked out from the
other two; how is said). Sources are numbered `[S1]` and listed at the end.

---

## In plain words

A router's firmware is the program inside the box that hands out addresses, runs the Wi-Fi,
and keeps strangers out.

**DD-WRT** is an old, famous firmware, about twenty years old. It is like a huge toolbox: it
runs on more than five hundred kinds of router, and it can do almost anything, from sharing a
USB disk to running a hotel's "please log in" page. Its own parts are written in C, a fast
language where one small slip can let an attacker in.

**wick-router** is new. Its own part is written in Rust, a language that checks for those slips
before the program ever runs. wick does not bring its own copy of everything: it sits on top of
a normal Linux (Ubuntu) and tells the same helper programs DD-WRT uses (dnsmasq for addresses
and names, hostapd for Wi-Fi) what to do.

So the two are like two kitchens with the same appliances and a different chef. To compare
them fairly we compare the appliances (the same), the chef (DD-WRT's C programs against wick's
Rust program), and the building (DD-WRT's own small Linux against Ubuntu).

What we know today:

- **Size and memory.** wick's own program is about 7 MB and uses about 6 to 18 MB of memory.
  But wick needs Ubuntu underneath, which wants at least 1 GB of memory; DD-WRT's whole firmware
  is built to fit much smaller routers. We have not yet measured DD-WRT's memory.
- **Features.** DD-WRT does more. Of the 46 pages a DD-WRT full build shows, wick does 16
  fully and 19 partly; with half a point for a partly, that is 55 %. Counting only what wick
  means to do, about 71 %. An independent judge, counting 122 features an expert looks for,
  gave wick 73 %.
- **Breaking less.** DD-WRT has many years of use on hundreds of router models, and a list of known
  security holes in its web pages. wick has a careful way of changing things (it shows the plan
  first, and undoes the change by itself if you do not say "keep"), and Rust rules out a whole
  family of mistakes. But wick has run on one board, and has never yet changed that board's
  settings for real. That is not proven.
- **A surprise we found while measuring:** most of the time wick spends running a helper
  program is not the program at all. wick asks "are you done yet?" at once, and after that only
  every 10 thousandths of a second. Most programs finish in 1 to 3 thousandths, so wick waits
  about 10 for each. Fixing that is a small Rust change, and needs no C library.

The rest of this page is the exact version, for an engineer.

---

## 0. Which DD-WRT, and why

**Picked: the x86-64 "full" image of build r66850** (2026-11-29), file
`dd-wrt_x64_full_serial.image` [S1].

| Why | Fact | Label |
|---|---|---|
| Generic, not tied to one router's chip | DD-WRT has no generic arm64 build. Build r66850 has 524 device folders; the only generic ones are `x86/` and `x86-64/`. So DD-WRT cannot run on wick's board (Ubuntu 24.04 arm64) at all | measured: folder listing [S1] |
| The most features in one build | The x64 full build's config (`.config_x64`) has 206 active `CONFIG_...=y` lines; `build_x64.sh` appends 39 more for the full image (WireGuard, CAKE, Samba 4, nginx, mDNS, SmartDNS, Plex, ZFS, ...) and `CONFIG_REGISTER` (activation) | measured: counted in source at mirror commit `817daa0` (svn r66870, 20 revisions after the image) [S4] |
| Runs in a virtual machine | Raw, VDI, VHDX and VMDK images are published for x86-64 | measured: listing [S1] |
| Current | Built 2026-11-29; the newest build on 2026-12-01 | measured: listing [S2] |

The other x86-64 image, **"public"** (`.config_x64_free`), is free but sets `CONFIG_NOWIFI`
and leaves out every Wi-Fi driver (ath5k/9k/10k/11k/12k, mt76, rt2800, rtlwifi, brcmfmac,
iwlwifi) [S4, measured]. DD-WRT's wiki (an older mirror, last edited 2016) says the full x86
image is for registered users who enter a System Key at dd-wrt.com, and the public one is
limited to 4,096 connections without Wi-Fi [S5, published]. Whether the full image runs
unregistered, and what it then limits, is **not verified**. The owner decides which to use
(section 6).

What the chosen build is made of (all measured in source [S4] unless marked):

| Part | DD-WRT x64 full, r66850 |
|---|---|
| Kernel | Linux 6.6 (`KERNELVERSION=6.6` in `build_x64.sh`) |
| C library | the build's output folder is named `x86_64-uclibc`; the tree also has `musl`. Which one the x64 image links is not confirmed here |
| Web server | `src/router/httpd/httpd.c`, C: a `select()` loop and one detached thread per request |
| Settings store | nvram; on x86 a file, `/usr/local/nvram/nvram.bin` (`nvram_linux.c`) |
| Service control | `rc` and `services` in C; programs started with `eval()`, which forks, `execvp`s and waits with a blocking `waitpid` (`libshutils/shutils.c`) |
| Firewall | iptables: rules written to `/tmp/.ipt` and loaded with one `iptables-restore`, plus direct `iptables` calls (`firewall.c`) |
| DNS and DHCP | dnsmasq **2.93** (`src/router/dnsmasq/VERSION`) |
| Wi-Fi | hostapd, several snapshots in the tree, newest `hostapd-2025-02-25` |

---

## 1. What is compared fairly: three layers

| Layer | DD-WRT | wick | Fair to compare? |
|---|---|---|---|
| **(a) The C services** | dnsmasq 2.93, hostapd (2025-02-25 snapshot), iptables, WireGuard, `tc` with CAKE, chronyd, dropbear SSH, pppd [S4] | the board's: dnsmasq 2.90, hostapd 2.10, nftables 1.0.9, iproute2 6.1, NetworkManager 1.46, OpenSSH [measured: board recordings, `docs/parity.md` 0]; Ubuntu keeps the upstream version and adds fixes as patches (dnsmasq `2.90-2ubuntu0.3` 2026-05-12, `2.90-2ubuntu0.4` 2026-07-14, then `2.91-0ubuntu0.24.04.2` 2026-10-06 [S9, published]) | **Same programs, different versions and patch route.** Their speed is not wick's or DD-WRT's merit. The difference that matters is how fixes arrive (section 4) |
| **(b) The flow** | `httpd` + nvram + `rc`/`services`, all C, one process each, sharing nvram | `wickd` (Rust, actix-web): pages, MCP, plans, the keeper, the journal; settings as one JSON file per job; a root helper (`wickd helper`) runs the programs | **This is the real comparison.** Both flows start programs: DD-WRT's apply handlers name hundreds of `eval()` calls; wick's ways declare 31 programs |
| **(c) The base system** | its own kernel, busybox, its own small C library, built for each of 524 devices | Ubuntu 24.04: systemd, NetworkManager, glibc, apt; one board | **Not equal.** Ubuntu is a general-purpose system; its memory and image size are not wick's. Section 2 keeps wick's own numbers apart from the base's |

---

## 2. Efficiency

| What | DD-WRT x64 full (r66850) | wick | Labels and sources |
|---|---|---|---|
| Image | raw disk image 521,142,272 bytes (BIOS, serial) / 797,212,160 (EFI); public 374,341,632. These are whole disks with free space: the firmware's own bytes inside are smaller and **to measure** | `wickd` for the board 6,949,808 bytes when this page was written (from `aaf6faf`), static, stripped (the budget was 8,000,000 then; 12,000,000 since A153, and the README gives the last size measured); the base Ubuntu 24.04 cloud image 621,284,352 bytes (qcow2) | DD-WRT: published [S1]. wick: measured today by `scripts/check.sh`. Ubuntu: published [S15] |
| Minimum memory | not published for x86 (the old wiki gives only disk: at least 64 MB) | Ubuntu 24.04 cloud images: 1 GB minimum; wickd's own budget: 20 MB idle RSS | published [S5], [S13]; budget from `docs/architecture.md` |
| Web server's memory | `httpd` resident memory: **to measure** (section 6, W4) | Board: **5.5 MB** listening, **6.6 MB** after all 27 jobs were looked at once (round 2, observe mode, normal user, binary 6,712,240 bytes). This Mac: **9.9 MB** after a later start, **13.7 MB** after a first start (all 28 jobs adopted), **16.8 MB** idle after 84 job pages; **17.9 MB** after 508 pages (round 3) | Board: measured, `docs/judging/round2-board.md`. Mac: measured today (release build, `--machine simulated`, macOS on an Apple M4 Max, not the board) and `docs/judging/round3-integration.md`. Note: the 17.9 MB is the Mac's, not the board's |
| Start to serving | **to measure** (W1) | Board: **5.9 s** to listening, a first start in a fresh folder (BD-06); a later start asks the machine nothing (0 looks; the first asks 359). Mac: first answer **0.12 to 0.29 s** after start (first start), **0.13 s** (later start) | Board: measured, round-2 board record and `docs/judging/batch5-services.md`. Mac: measured today |
| Page answer time | **to measure** (W7) | Mac, simulated machine: 84 job pages, p50 **1.2 ms**, p95 **4.0 ms**, max 6.1 ms. Board: 113 to 835 ms per job's look (the real programs run) | Mac: measured today. Board: measured, round 2 |
| CPU at idle | **to measure** (W4) | **to measure** (W4) | |
| "Apply" to working | Each page's apply handler restarts services. Call sites in `rc/services.c`: Basic Setup (`handle_index`) 20 starts, 20 stops, 10 restarts; Wireless (`handle_wireless`) 20, 19, 8; DHCP (`handle_dhcpd`) 2 restarts. Some sit behind build flags. Seconds: **to measure** (W2, W3) | Plan, apply, keep. A Wi-Fi name change is one file write and one `systemctl restart hostapd@wlp3s0.service`. A fixed address, the first time on the board's way (NetworkManager's shared mode), is 4 file writes, 1 removal, `nmcli connection up wick-lan` and a hostapd restart, so the first change of that kind also restarts the home network; later ones are only a file dnsmasq re-reads. Then a keep window of 90 s (30 to 600) before an automatic undo. Seconds: **to measure** (W2, W3) | DD-WRT: measured (counted in source [S4]). wick: measured today, plans from MCP `propose` on the simulated machine; keep window from `core/src/keep.rs` |
| Programs started | `eval()` call sites: `firewall.c` 168, `network.c` 144, `qos.c` 173, `mac80211.c` 74 (559 in these four files). The firewall itself is one `iptables-restore`. Each `eval()` is a fork and a blocking wait | 31 programs declared in the ways, plus `apt-get` (started by `systemd-run`) and wickd itself (`nmcli`, `nft` and `systemctl` have the most allowances, about 30 to 45 each when counted; the exact list is each way's declaration, `Allow::Program`, and section 5). Every look and command is one program start, through the root helper on the board | DD-WRT: measured (counted in source; call sites, not starts per apply). wick: measured (counted in `Allow::Program` declarations in the source, tests included) |
| Cost of one program start | fork + exec + blocking `waitpid` (no polling) [S4] | Measured on this Mac (section 5): a plain start of `/usr/bin/true` costs **1.0 to 2.1 ms** (median); the same through wick's own wait loop cost **12.8 ms** when this was measured, because `wait_within` in `packages/router/src/linux.rs` checked every 10 ms. Fixed since (PC-1, `0eba93c`): the wait now ends when the program closes its output, and the same start costs **2.0 ms** | measured today, Mac. On the board: estimated below |

**Estimated, the board's first start.** The first start asks 359 looks. Every look that runs a
program pays wick's 10 ms check at least once (the program has rarely finished at the first
check, which comes at once). So up to about 3.6 s of the board's 5.9 s first start may be
waiting on that check, not on the programs (359 × 10 ms; some looks are files, which do not
pay it). This is an estimate; W1 measures it. It describes wick before PC-1 (`0eba93c`), which
took the fixed check out; the board's first start has not been measured since.

---

## 3. Parity

### 3.1 How it is counted

The DD-WRT full build's feature list is its pages (the eight top tabs, `menu.c`, as mapped in
[docs/parity.md](../parity.md) part 2.1) plus the modules on its Services page, plus the extra
packages in the x64 full build that have no page of their own. Each page that the x64 full build
shows is marked against what wick does now (parity.md's Status lines and the round-3 judge's
marks):

- **done** (1 point): wick does what the page is for; anything missing is a rare or old option,
  named.
- **partial** (½): wick does part of it; a commonly used part is missing or only designed.
- **not here** (0): not planned, or not built.

Left out of the count (not shown in an x64 full build, or not a feature): Switch Config (no switch
chip on x86), WiMAX, Wireless › RADIUS and Advanced Settings (Broadcom only), Roaming (needs
`usteer`, which the x64 config does not set; not verified either way, and wick has 802.11k/v/r,
so leaving it out lowers wick's number), Nintendo, Milkfish, P2P, Sysctl (flag not confirmed),
Status › Sputnik and OpenVPN (status of features counted elsewhere), Activate (DD-WRT's
licence), My Page, GPIO, CWMP. The marks are this member's, not a judge's.

### 3.2 Pages, by DD-WRT's own categories (its top tabs)

| Tab | Pages counted | Done | Partial | Not here | Score | What decides it (parity.md 2.1 row) |
|---|---|---|---|---|---|---|
| Setup | 7 | 1 | 6 | 0 | **57 %** | Done: MAC clone (4). Partial: Basic Setup (1: no PPTP, L2TP, PPPoA or mobile-broadband uplink), IPv6 (2: 6in4/6rd designed only), DDNS (3: two providers, no AAAA), Advanced Routing (5: no OSPF, BGP, RIP), Networking (7: no bonding, wired 802.1X, IPVS), Tunnels (8: WireGuard yes; EoIP, VXLAN no) |
| Wireless | 5 | 1 | 1 | 3 | **30 %** | Done: Wireless Security (13; WEP refused). Partial: Basic Settings (9: access point, client and guest names yes; repeater bridge, WDS, ad-hoc, mesh no). Not here: SuperChannel (10, outside the country rules), MAC Filter (15, on purpose), WDS (17) |
| Services | 9 | 0 | 3 | 6 | **17 %** | Partial: Services (18: 10 of 28 modules, 3.3), VPN (21: WireGuard and Tailscale do the job; OpenVPN, PPTP, SoftEther not offered), Ad Blocking (27: DNS blocklist yes; the Privoxy proxy no). Not here: FreeRADIUS (19), PPPoE Server (20), USB (22), NAS (23; flag not confirmed, its Samba, FTP and DLNA are in the build), Hotspot (24), SpeedChecker (28, not built) |
| Security | 2 | 2 | 0 | 0 | **100 %** | Firewall (29; the old proxy, cookie, Java and ActiveX filters are not planned: blind to HTTPS), VPN Passthrough (30) |
| Access Restrictions | 1 | 1 | 0 | 0 | **100 %** | WAN Access (31: per device, days and hours, sites; keyword blocking not planned) |
| NAT / QoS | 7 | 1 | 4 | 2 | **43 %** | Done: QoS (38). Partial: Port Forwarding, Port Range Forwarding, IP Forwarding, DMZ (32, 33, 34, 37: planned on the board only after the way out of NetworkManager's shared mode, which has not run end to end; judge rows #40, #41, #44). Not here: Port Triggering (35), UPnP (36), both on purpose |
| Administration | 7 | 4 | 3 | 0 | **79 %** | Done: Management (40), WOL (44), Factory Defaults (45), Backup (47). Partial: Keep Alive (41: a watchdog that acts without the owner is designed only, O19), Commands (43: the point-and-click tools; no shell or startup scripts, on purpose), Firmware Upgrade (46: package updates; no image flashing; wickd's own update waits for signed releases) |
| Status | 8 | 6 | 2 | 0 | **88 %** | Done: Router, LAN, Wireless with site survey, Bandwidth, Syslog, Crashlog (48, 50, 51, 54, 55, 56). Partial: WAN (49: no speed test), Sys Info (57: shown after login only, on purpose) |
| **All pages** | **46** | **16** | **19** | **11** | **55 %** | 25.5 points of 46. Leaving out the 10 "not here" pages that are not planned on purpose: **71 %** (25.5 of 36) |

### 3.3 Services › Services modules (28, parity.md 2.1)

Done 9 (DHCP client, DHCP server with static leases, dnsmasq, dnsmasq IPv6, SSH with keys, remote
syslog, WAN traffic counter, bandwidth monitoring, chronyd NTP server), partial 1 (hardware
monitoring: system status), not here 18 (SmartDNS, mDNS, Telnet, RFlow, SNMP, Zabbix, Tor,
SMCRoute, PPPoE relay, PPTP client, Lighttpd, irqbalance, ARPd, MAC Telnet, nstx, VNC repeater,
LLTD, the WPS button). **34 %** (9.5 of 28). The modules were not checked flag by flag against
the x64 config.

### 3.4 Packages in the x64 full build with no page and no wick job

Measured from `.config_x64` and `build_x64.sh` [S4]: Samba 3 and 4, NFS, FTP, MiniDLNA, Plex,
Transmission, Asterisk, a print server (p910nd), nginx, lighttpd, PHP, Python, Java, Squid, Privoxy, Tor, Snort, OpenDPI,
Zabbix, SNMP, NoCat, Chillispot, WiFiDog, OLSRd, batman-adv, Quagga, OpenVPN, SoftEther, Unbound,
SmartDNS, DNSCrypt, FreeRADIUS, ZFS, btrfs, XFS, RAID, NUT, BlueZ, BOINC, aircrack, nmap, tcpdump,
iperf, mtr, htop. wick offers none of these as jobs; most are on its "not planned" list
(`docs/parity.md` 1.28), because wick is a router, not a home server.

### 3.5 The independent counts

| Measure | Score against DD-WRT | Source |
|---|---|---|
| Round-3 networking judge, 145 expert rows (122 DD-WRT offers) | **73 %**; 83 % leaving out the rows not planned | measured by the judge, `docs/judging/round3-networking.md` |
| The integration's re-count after round 3, 109 rows (95 DD-WRT offers) | **80 %**; 92 % leaving out not planned | `docs/parity.md` 3.3 (the integration's count, not a judge's) |
| Old-menu coverage: DD-WRT sub-tabs in `tabs.json` | 48 of 68 open a wick page (**71 %**); 20 not planned | `docs/parity.md` 3.1 |
| This page, DD-WRT x64 full pages | **55 %**; 71 % leaving out not planned | 3.2 |

The page count is the lowest because a page counts as partial when any common part is missing,
and the Services tab is many home-server pages wick does not mean to have.

### 3.6 Where DD-WRT is far ahead, plainly

- **Hardware.** 524 device folders in one build against one board (and the simulated board).
  DD-WRT carries the closed vendor drivers (Broadcom `wl`, Qualcomm NSS) that many routers need;
  wick's ways need nl80211 and hostapd.
- **Years in the field.** Its download tree holds a file from 2005 and v24 builds from 2008 [S3]. wick
  has none.
- **Uplink kinds.** PPTP, L2TP, PPPoA, mobile broadband, dual PPPoE.
- **Wi-Fi modes.** Repeater bridge, WDS, ad-hoc, mesh (802.11s, batman-adv, OLSR).
- **Home-server features.** USB disks, Samba, DLNA, torrents, print server, VoIP, web servers.
- **Hotspot portals.** Chillispot, NoCat, WiFiDog.
- **Dynamic routing.** OSPF, BGP, RIP (Quagga).
- **VPN breadth.** OpenVPN, PPTP, SoftEther, besides WireGuard.

Where wick is ahead (the round-3 judge's list): every command shown before it runs, apply with
automatic undo, a guest network on one page, per-device usage with monthly history, multi-WAN in
a DD-WRT-style layout, the network doctor, and an MCP endpoint whose high-impact changes wait for
the owner.

---

## 4. Stability

### 4.1 DD-WRT

**Release model.** Builds are named by their Subversion revision and published in a `betas/`
folder; the `stable/` folder was last changed on 2008-10-18 [S3, measured]. 57 builds in 2024,
73 in 2025, 54 in 2026 up to 2026-11-29 (r63230 on 2026-01-01 to r66850) [S2, measured: folder
listings]. No checksum file sits next to the x86-64 images [S1, measured]. A user picks a build
by reading forum reports for their router.

**Problems users report** (DD-WRT's wiki and forum; the wiki refuses automated readers, so these
were read through a search engine's summary of the pages, not fetched [S6]):

- *Settings across upgrades.* The wiki's reset page advises a reset before and after every
  firmware upgrade; the FAQ says a settings backup is only for the same build on the same router,
  and advises typing settings in again after a build change.
- *nvram.* Erasing nvram from the shell is a documented step; the FAQ warns that some models
  should not use it. One published CVE is about secrets kept in clear text in nvram
  (CVE-2025-56565).
- *The web server.* Forum threads report the web pages dying while SSH still works, cured by
  restarting `httpd`; the wiki's "Insufficient RAM" page lists a slow or unreachable web
  interface as a symptom.

**Public CVEs naming DD-WRT** (NVD, keyword "dd-wrt": 10 records; by DD-WRT's CPE: 4) [S7]:

| CVE | Where | Class | CVSS |
|---|---|---|---|
| CVE-2008-6974, CVE-2008-6975 | `apply.cgi` (web server) | cross-site request forgery leading to commands | 6.8 (v2) |
| CVE-2009-2765 | `httpd.c`, `cgi-bin/` | command injection through shell characters | 8.3 (v2) |
| CVE-2009-2766 | `httpd.c`, `cgi-bin/` | no authentication for programs under `cgi-bin/` | 7.5 (v2) |
| CVE-2012-6297 | web server, settings values | command injection through cross-site request forgery | 8.8 |
| CVE-2020-13976 | Diagnostics page (ping) | command injection through shell characters | 8.8 |
| CVE-2022-27631 | `httpd` unescape, r32270 to r48599 | memory corruption | 9.8 |
| CVE-2021-27137 | UPnP `ssdp.c`, before r45724 | buffer overflow (`strcpy`) | 8.1 |
| CVE-2021-47854 | UPnP discovery, r45723 | buffer overflow | 9.8 |
| CVE-2025-56565 | nvram on a TP-Link deployment | credentials stored in clear text | 7.6 |

Classes: command injection through a shell (3), cross-site request forgery or missing
authentication (3), memory corruption in C (3), secrets at rest (1). Seven of the ten are in the
web server or what it runs.

**The C services both run** have their own CVEs, which reach both firmwares: dnsmasq
CVE-2017-14491 to CVE-2017-14496, "DNSpooq" CVE-2020-25681 to CVE-2020-25687, and in 2026
CVE-2026-2291, CVE-2026-4890 to CVE-2026-4893 and CVE-2026-5172; hostapd "Dragonblood"
CVE-2019-9494 to CVE-2019-9499, CVE-2022-23303 and CVE-2022-23304, and CVE-2026-58374 (Wi-Fi 7
multi-link, before 2.12) [S8]. The fix route differs: DD-WRT ships a new build, a whole image to
flash; Ubuntu ships a patched package in its security pocket (for dnsmasq on 24.04: 2026-05-12
and 2026-07-14 [S9]), installed by apt without reflashing, with standard security maintenance
until May 2029 [S14]. The board reports `dnsmasq 2.90`; which patch level it has is not recorded.

### 4.2 wick

How wick answers each of DD-WRT's CVE classes, and what is still unproven:

| Class | wick's answer | Where |
|---|---|---|
| Command injection through a shell | Programs start with an exact argument list, never a shell; an allowance's free word can never start with `-`; the helper checks every request against its own compiled-in declarations | `packages/router/src/linux.rs`, `core/src/reach.rs`, `server/src/helper.rs` |
| Request forgery, missing authentication | CSRF, Host and Origin checks; login and token limits; TLS on every listener that is not loopback (A25) | README "What is verified"; `server/src/` |
| Memory corruption | No `unsafe` in any wick crate (`unsafe_code = "forbid"` in the workspace); no `unwrap`/`expect` (clippy deny); a panic ends one request, not the daemon (`panic = "unwind"`) | `Cargo.toml` |
| Secrets at rest | Files holding a secret written 0600; backups sealed with gpg on the owner's approval | `linux.rs`, `jobs/backup/gpg.rs` |
| UPnP overflows | UPnP is not offered (any home device could open a door to itself) | parity.md 2.1 row 36 |

The change model: **observe mode by default**; every change is a **plan** shown in full first;
**apply** writes the undo record before each command; **keep** within the keep window (90 s
default) or every step is undone, newest first; a crash mid-apply is undone at the next start;
a hash-chained **journal** of every change. Every test passes in `scripts/check.sh` (1,479 when
this page was written; the README's "What is verified" gives the last count).

**Pending, not yet in this page:**

- The research team's black-box testing and fuzzing (its reports will be
  `docs/judging/research-*.md`, written by the lead).
- The web server's soak tests (A147, the "web" member): answer times p50/p95/p99, slow clients,
  resident memory over 30 minutes.
- `cargo deny` and `cargo audit` have never run on the gate machine (not installed; no installs
  allowed). wick's own Rust dependencies (actix-web, tokio, rustls, graviola, ...) have their
  own advisories, unchecked.

**Unproven, said plainly:** no field years; one board; apply mode, the boot order and the root
helper have never run on the board (architecture O22); every count above is from the code and
the simulated board.

---

## 5. C libraries (A144)

A144 lets wick call a standard C library the board already has instead of running a program,
if its licence allows (LGPL, MIT, BSD, Apache; not GPL-only), all `unsafe` sits in one
`wick-sys` crate, and a measured gain is shown. It also says the board build moves from static
musl to the board's glibc only for a measured gain. That move matters: a static musl binary
cannot load glibc's shared libraries, so linking any C library means building against the
board's libraries (a sysroot) instead of today's one-command build. A pure-Rust crate, or plain
`std`, keeps the static build.

### 5.1 What one program start costs (measured on this Mac)

A small Rust program (`std::process::Command`, release build, 1,000 runs each, after 5 warm-up
runs; macOS 27.2 on an Apple M4 Max; not the board; its source is in the record,
`docs/judging/swarm-compare.md`). Three runs (500, 500 and 1,000 starts); the first had no
waiter rows, and the second's waiter rows were noisier (medians 3.4 and 7.9 ms). This is the
third:

| What | Median | p90 |
|---|---|---|
| start `/usr/bin/true` and read its output (`output()`) | 2.11 ms | 4.74 ms |
| the same, the way wick's `linux.rs` waits (two reader threads, `try_wait` then a 10 ms sleep) | **12.80 ms** | 12.97 ms |
| the same with a waiter thread and a timed channel instead of the 10 ms sleep | 1.19 ms | 1.40 ms |
| start `/sbin/ifconfig -a` and read it (`output()`) | 3.34 ms | 3.81 ms |
| the same, wick's way of waiting | **12.79 ms** | 12.96 ms |
| the same with a waiter thread | 3.42 ms | 3.87 ms |
| one library call that answers the same question (`getifaddrs()`) | **0.033 ms** | 0.034 ms |

Across the three runs the plain start of `true` ranged 1.0 to 2.1 ms (median) and wick's way
12.7 to 12.8 ms every time. A fourth run (1,000 starts, while other work shared the Mac, so
every row was slower) added the smallest possible fix: the same loop, sleeping 0.5 ms first and
doubling up to 10 ms. Medians: `true` 2.1 ms with it against 13.0 ms with wick's loop;
`ifconfig -a` 4.7 ms against 13.0 ms. A fifth run of the bench exactly as the record shows it
(500 starts, a busy Mac) kept the shape for `true` (waiter 1.1 ms, growing sleep 2.1 ms, wick's
loop 12.8 ms) but showed the growing sleep's weakness: a program that ends just after a wake
waits for the next, longer sleep (`ifconfig -a` 10.5 ms with it, 6.6 ms with the waiter). So:

**Fixed since (PC-1, `0eba93c`).** `wait_within` no longer sleeps a fixed 10 ms: the readers
tell it when the program has closed its output, and only a program that closes its output and
runs on is checked at a growing pause (0.5 ms doubling to 10 ms). Measured by the builder on
this Mac (release build, 300 runs): `true` 2.0 ms (median) where it was 12.8 ms, `ifconfig -a`
4.2 ms where it was 12.8 ms. The two points below are what was found before that fix.

1. **When this was measured the biggest cost was the flow, not the program**: about 10 ms of
   every program wick ran was the fixed poll in `wait_within`. A waiter thread that blocks in `wait()` while the
   caller waits on a channel with the time limit (keeping the pid for the kill) removes it
   exactly, in safe Rust with no new crate; a growing sleep is a smaller change that removes
   most of it. This is the first thing to do (proposed in the record; `linux.rs` is not this
   member's file).
2. After that, a program start costs about 1 to 3 ms on this Mac and a library call about 0.03
   ms: roughly a hundred times less, per question. On the board both are slower; the ratio is
   to measure there (W1).

### 5.2 Every program wick runs, and what could replace it

Counts are `Allow::Program` declarations in the ways (measured). "On the board" means installed
as a dependency of a program the board already runs, from Ubuntu 24.04's package pages [S10];
licences from Ubuntu's copyright files [S11]; crate licences and versions from crates.io [S12].

| Program (declarations) | What wick asks it | C library, licence, on the board? | Pure-Rust alternative, licence | Gain | Risk | Recommendation |
|---|---|---|---|---|---|---|
| `nmcli` (45) | profiles, devices, connectivity; up, down, modify | libnm (LGPL-2.1+), `libnm0` 1.46.0: yes (network-manager depends on it). Or NetworkManager's D-Bus API through libdbus-1 (GPL-2+ or AFL-2.1) or sd-bus in libsystemd (LGPL-2.1+): yes | NetworkManager's D-Bus API with `zbus` 6.6 (MIT) | The most used program. Each `nmcli` start connects to D-Bus and loads NetworkManager's objects: the board cost is **to measure**; structured errors instead of parsed text | libnm brings GLib and its main loop; zbus brings many crates (binary size, against the 12,000,000-byte budget of A153). The plan must still show a readable line for each change | **Keep `nmcli`** now; measure one `nmcli -t` call on the board; if it costs well over 20 ms, move to the D-Bus API with zbus, not libnm |
| `systemctl` (35), `timedatectl` (5), `resolvectl` (2), `hostnamectl` (1) | unit state and restarts; clock, time zone; resolver; host name | sd-bus in libsystemd (LGPL-2.1+), `libsystemd0`: yes (always, with systemd) | systemd's D-Bus APIs with `zbus` (MIT) | many short reads per page | as above | **Keep**; join the nmcli decision (one D-Bus client serves all four) |
| `nft` (29) | read the ruleset as JSON; check and load one wick table atomically | libnftables (GPL-2), libnftnl (GPL-2+): installed, but **may not be linked** (A144) | `nftnl` crate (MIT or Apache-2.0, but it binds libnftnl: GPL); `rustables` (GPL-3.0-or-later) | one start per apply; DD-WRT also loads its firewall with one program | licence | **Keep `nft -f`**, behind the process boundary, as A144 says |
| `ip` (27) | addresses, routes, rules, links, neighbours as JSON; route and rule changes | libmnl (LGPL-2.1), `libmnl0` 1.0.5: yes (iproute2 depends on it); libnl-route-3 (LGPL-2.1): yes (hostapd depends on it) | `netlink-packet-route` 0.34 + `netlink-sys` 0.9 (MIT), `rtnetlink` 0.24 (MIT, async); `neli` 0.7.5 (BSD-3-Clause) | read on almost every page; no JSON from a program to parse; kernel errors as numbers | crates are 0.x and change; a change must still show an `ip`-like line in the plan and undo exactly | **Rust crate for the reads first** (the netlink-packet-route family); keep `ip` for changes until the plan's text and undo are proven the same |
| `iw` (12) | radios, stations, scans, transmit power | libnl-genl-3 (LGPL-2.1), `libnl-genl-3-200`: yes (iw and hostapd depend on it) | `wl-nl80211` 0.9 (MIT), `neli-wifi` 0.6.1 (MIT) | station dump on the devices page; scans are rare | crates may lack some nl80211 attributes (survey, station details) | **Keep** now; the second netlink step after `ip`. If a crate lacks what the planner needs, libnl-genl is the one C library worth linking |
| `tc` (12) | queues (JSON), CAKE, HTB, ingress | libnl-route-3 (LGPL-2.1): yes | `netlink-packet-route` tc messages (partial) | changes are rare | queue options are many | **Keep** |
| `sysctl` (16) | read and set kernel switches | none needed: the switches are files under `/proc/sys` | `std::fs` | no program; the same values | none new: the helper already writes files | **Use `std`**: write `/proc/sys/...` through the helper |
| `hostapd_cli` (3) | status, stations, version | hostapd's control socket is plain text over a Unix datagram socket; hostapd's own client code is BSD-3-Clause | `std::os::unix::net::UnixDatagram` | no program | the socket is root-only on the board (round 2), so it goes through the helper anyway | **Use `std`**, through the helper |
| `dnsmasq` (5), `sshd -t` (1), `rsyslogd -N1` (1), `chronyc` (1) | the service's own check of its own file; versions | none: the check is the program's own parser | none | none | none | **Keep**: asking the service itself is the point |
| `curl` (6) | downloads (lists), a probe through one uplink, dynamic DNS | libcurl (curl licence, MIT-style): yes on Ubuntu (curl depends on libcurl4t64) | `ureq` with the rustls already in wickd | rare | binding to one interface | **Keep** |
| `ping` (2), `tracepath` (1) | diagnostics | none simple (raw or ping sockets) | `socket2` | rare | privileges | **Keep** |
| `gpg` (3) | seal and open backups | GnuPG is a GPL program | `age` would change the file format the owner keeps | rare | format | **Keep** |
| `apt` (1), `systemd-run` (2, runs `apt-get`) | updates | libapt-pkg (GPL) | none | rare | apt's own locking | **Keep** |
| `tailscale` (3) | status, preferences, set | Tailscale's local API over a Unix socket | `std` + HTTP | rare | the program is the stable interface | **Keep** |
| `journalctl` (2) | newest log lines | sd-journal in libsystemd (LGPL-2.1+): yes | none mature | rare (system page) | journal format | **Keep** |
| `od` (2), `ls` (4), `stat` (1), `cp` (1), `install` (3) | random bytes; folder lists; a time stamp; copy; make folders | none needed | `std::fs` (`/dev/urandom` is a file) | no program | none new | **Use `std`**, through the helper where root is needed |
| `date` (3), `modinfo` (1), `ss` (1) | time and time zone; a module's file; listening doors | libkmod (LGPL-2.1+), sock_diag netlink | `netlink-packet-sock-diag` 0.5 (MIT) | rare | time zones need the tz database; `ss -p` maps sockets to programs | **Keep** for now |

**In one line:** link nothing today. In order: (1) remove the 10 ms poll (Rust, the flow only);
(2) replace `sysctl`, `hostapd_cli`, `od`, `ls`, `stat`, `cp`, `install` with `std`; (3) read
addresses, routes and links with the rust-netlink crates; (4) move `nmcli` and `systemctl` to
D-Bus only if the board's measured cost justifies it; keep `nft`, the services' own checks,
`gpg` and `apt` behind their programs. A C library is worth linking (through `wick-sys`) only
where no pure-Rust path covers what the planner needs: today the one candidate is libnl-genl-3
for nl80211, if the crates fall short. Note that the workspace forbids `unsafe` today
(`unsafe_code = "forbid"`), so a `wick-sys` crate would need its own lint exception, as A144
says.

---

## 6. The head-to-head plan

### 6.1 Where to run both on equal terms

| Option | How | Fair? |
|---|---|---|
| **A. Both in UTM on this Mac** | UTM 4.7.5 is installed with QEMU's x86-64 emulator (`qemu-x86_64-softmmu`) and `utmctl` (measured: the app bundle). Both run as x86-64 guests under the same emulator | Equal handicap: x86-64 on Apple Silicon is emulated, not virtualised, so absolute times are slow and say little. Compare ratios and memory (memory is not slowed by emulation) |
| B. A spare x86-64 PC with two network ports | each image in turn on the same machine | The fairest; needs hardware the owner has or buys |
| Not possible | DD-WRT on wick's board | No DD-WRT build exists for it (0) |

Shape for option A, the same for both: 2 virtual CPUs, 1 GiB memory (Ubuntu's minimum for
cloud images [S13]), port 1 on UTM's shared network (the uplink), port 2 on a host-only network
(the home side; the Mac is the client), the serial console logged to a file, a snapshot before
each test. Tests talk to the guests from the Mac with `curl` and `python3 -I` (standard library
only) and read the guests through their serial consoles: no ssh, no installs on the Mac.

### 6.2 The workload

| # | Test | What is timed or counted | Notes |
|---|---|---|---|
| W1 | Boot to serving | power-on to: the web page answers 200 on the home side; a DHCP lease reaches the Mac; a DNS answer | wick: also the first start (359 looks) against a later start, and the number of programs started |
| W2 | Apply a DHCP change (a new fixed address; then the range) | submit to: the new lease is offered; services restarted (count) | DD-WRT Services page Apply against wick's plan, apply, keep |
| W3 | Apply a Wi-Fi change (the network's name) | submit to: the new name in a beacon; devices back | Only with a USB Wi-Fi adapter both drive, passed through to the guest (UTM offers USB sharing to QEMU guests; not tried here); an Atheros AR9271 (`ath9k_htc`, in the x64 full config) is one choice. Without one, W3 is skipped and says so |
| W4 | Idle memory and CPU | 10 minutes after boot: `MemAvailable`, the web server's resident memory (`httpd` against `wickd`), CPU % | the base system's share reported apart from the web server's |
| W5 | One-hour soak | 1 request per second to the status page, one DHCP renewal per minute, DNS queries at 10 per second; every minute: resident memory, answer time, errors | A147's soak tool (the web member's) for both, when it lands |
| W6 | Black-box form fuzzing | the same fuzzer and the same number of requests per form, on DD-WRT's `apply.cgi` forms and wick's forms: crashes, web server restarts, hangs, 5xx answers, settings corrupted (nvram against the settings files) | the research team's fuzzer, when its reports land; snapshots restore each guest between forms |
| W7 | Page answer times | p50, p95, p99 for the status page and one form page, 1,000 requests, one client and 20 at once | same tool as W5 |

### 6.3 What the owner must approve before anything is downloaded

Nothing below has been downloaded. The lead asks the owner first.

| # | What | File | Source | Size (published) |
|---|---|---|---|---|
| 1 | DD-WRT x86-64 full, r66850 (needs a registered System Key for full use, per the wiki) | `dd-wrt_x64_full_serial.image` | https://download1.dd-wrt.com/dd-wrtv2/downloads/betas/2026/11-29-2026-r66850/x86-64/raw/dd-wrt_x64_full_serial.image | 521,142,272 bytes |
| 2 | DD-WRT x86-64 public, r66850 (free; no Wi-Fi; for W1, W2, W4 to W7 if the full image will not run unregistered) | `dd-wrt_x64_public_serial.image` | https://download1.dd-wrt.com/dd-wrtv2/downloads/betas/2026/11-29-2026-r66850/x86-64/raw/dd-wrt_x64_public_serial.image | 374,341,632 bytes |
| 3 | Ubuntu 24.04 amd64 cloud image, for wick's guest | `noble-server-cloudimg-amd64.img` | https://cloud-images.ubuntu.com/noble/current/noble-server-cloudimg-amd64.img | 621,284,352 bytes |
| 4 | The Rust target for an x86-64 wickd | `rustup target add x86_64-unknown-linux-musl` | rustup's servers | rustup shows it; not looked up |
| 5 | Packages inside wick's guest | `network-manager`, `hostapd`, `dnsmasq-base`, `nftables`, `iw` (apt, inside the guest only) | Ubuntu's archive | apt shows it |

The VMDK versions are smaller to download (full 496,631,808 bytes; public 350,486,528) [S1];
UTM can import either. DD-WRT publishes no checksum next to these files; Ubuntu publishes
`SHA256SUMS` [S15].

---

## 7. Drop-in readiness (A146)

The owner's goal (A146) is that a router running DD-WRT can be flashed with a wick image made
for its hardware and keep doing what it did. The device, base-system and settings-import plan
is the drop-in member's: [docs/dropin/dd-wrt.md](../dropin/dd-wrt.md) (written on its own
branch; the link works once that branch is joined). What this comparison says would block it
today:

- **Efficiency.** wick today needs Ubuntu (1 GB minimum for cloud images); most routers DD-WRT
  supports have much less memory than that (estimated; not counted device by device). wickd
  itself (about 7 MB on disk, under the gate's 12,000,000-byte budget; 5.5 to 18 MB resident) could fit, but only on a router-sized base, and
  that base's memory is not measured.
- **Parity.** 55 % of the x64 full build's pages (71 % of what wick means to do). A DD-WRT owner
  who uses PPTP or L2TP uplinks, WDS or repeater bridges, OpenVPN, USB disks, hotspot portals
  or dynamic routing loses them. The NAT pages wait for the way out of NetworkManager's shared
  mode, which is the board's base, not a router image's.
- **Stability.** No field years; apply mode never run on a board; the fuzzing and soak results
  are pending. A drop-in replacement also inherits DD-WRT's own warning that settings do not
  carry across builds: the import has to read the old settings into plans the owner reviews.

---

## 8. Scorecard

| Area | DD-WRT x64 full, r66850 | wick today | Still to measure |
|---|---|---|---|
| **Efficiency: size** | 521,142,272-byte disk image (published) | wickd 6,949,808 bytes (measured from `aaf6faf`; the README has the last size); the Ubuntu base 621,284,352 (published) | DD-WRT's firmware bytes inside the image; wick's base without what a router does not need |
| **Efficiency: memory** | not published | board 5.5 to 6.6 MB (measured, round 2); Mac 9.9 to 17.9 MB (measured); budget 20 MB | both web servers' and both bases' memory in the same guest (W4, W5) |
| **Efficiency: start and apply** | services restarted per Apply: 20 + 20 + 10 call sites on Basic Setup (counted) | board 5.9 s first start; Mac 0.13 to 0.29 s; a Wi-Fi change is 1 restart; about 10 ms of poll per program start (measured on the Mac) | W1 to W3 on both, after the poll is removed |
| **Parity** | the reference | 55 % of pages (71 % of what is planned); judge 73 % of 122 rows; 71 % of the old menu | the modules flag by flag; the NAT rows on the board |
| **Stability** | 10 NVD records (7 in or behind the web server); files from 2005 and builds from 2008 in its download tree; 54 to 73 builds a year | the gate's tests (README, "What is verified"); no `unsafe`; no shell; observe mode, plan, keep, undo; no field years, one board, apply never run there | W6 fuzzing (research team), W5 and A147 soak (web member), the board's apply mode (O22) |

---

## Sources

- [S1] DD-WRT build r66850, x86-64 folders (raw, vmdk, vdi, vhdx, web) and the build's device
  folders: https://download1.dd-wrt.com/dd-wrtv2/downloads/betas/2026/11-29-2026-r66850/ (read
  2026-12-01).
- [S2] DD-WRT builds by year: https://download1.dd-wrt.com/dd-wrtv2/downloads/betas/2024/,
  .../2025/, .../2026/ (read 2026-12-01).
- [S3] DD-WRT download tree (`stable/`, `betas/`, `v24/`):
  https://download1.dd-wrt.com/dd-wrtv2/downloads/ (read 2026-12-01).
- [S4] DD-WRT source, GitHub mirror of svn.dd-wrt.com at commit `817daa0` (svn r66870):
  https://github.com/mirror/dd-wrt/tree/817daa015b672a6578270cb86bbb3f9da91d60ed. Files read
  (counts only, nothing copied): `src/router/configs/x86/.config_x64`, `.config_x64_free`,
  `src/router/configs/buildscripts/build_x64.sh`, `src/router/httpd/httpd.c`,
  `src/router/nvram/nvram_linux.c`, `src/router/rc/services.c`,
  `src/router/libutils/libshutils/shutils.c`, `src/router/services/networking/generic/firewall.c`,
  `network.c`, `qos.c`, `src/router/services/networking/wifi/mac80211.c`,
  `src/router/dnsmasq/VERSION`.
- [S5] DD-WRT wiki "X86", as mirrored by DeviWiki (last edited 2016-07-06):
  https://deviwiki.com/wiki/DeviWiki:DD-WRT/X86. The original,
  https://wiki.dd-wrt.com/wiki/index.php/X86, refuses automated readers.
- [S6] DD-WRT wiki and forum, read through a search engine's summaries (the wiki refuses
  automated readers): https://wiki.dd-wrt.com/wiki/index.php/Hard_reset_or_30/30/30,
  https://wiki.dd-wrt.com/wiki/index.php/Index:FAQ,
  https://wiki.dd-wrt.com/wiki/index.php/Insufficient_ram,
  https://forum.dd-wrt.com/phpBB2/viewtopic.php?p=1205275.
- [S7] NVD: https://services.nvd.nist.gov/rest/json/cves/2.0?keywordSearch=dd-wrt and
  https://services.nvd.nist.gov/rest/json/cves/2.0?virtualMatchString=cpe:2.3:o:dd-wrt:dd-wrt
  (read 2026-12-01); each record at https://nvd.nist.gov/vuln/detail/CVE-YYYY-NNNNN.
- [S8] NVD: https://services.nvd.nist.gov/rest/json/cves/2.0?keywordSearch=dnsmasq and
  `keywordSearch=hostapd` (read 2026-12-01).
- [S9] Launchpad, dnsmasq published for Ubuntu 24.04:
  https://api.launchpad.net/1.0/ubuntu/+archive/primary?ws.op=getPublishedSources&source_name=dnsmasq&distro_series=https://api.launchpad.net/1.0/ubuntu/noble&exact_match=true
- [S10] Ubuntu 24.04 arm64 package pages, e.g. https://packages.ubuntu.com/noble/arm64/iproute2,
  `.../iw`, `.../hostapd`, `.../network-manager`, `.../nftables`, `.../libnftables1`,
  `.../libmnl0`, `.../libnl-3-200`, `.../libnl-genl-3-200`, `.../libnl-route-3-200`,
  `.../libnm0`, `.../libsystemd0`, `.../libdbus-1-3`, `.../curl`, `.../dnsmasq-base`.
- [S11] Ubuntu copyright files, e.g.
  https://changelogs.ubuntu.com/changelogs/pool/main/libm/libmnl/libmnl_1.0.5-2build1/copyright
  (and libnl3, libnftnl, nftables, network-manager, systemd, dbus, wpa, kmod, iproute2, iw, curl).
- [S12] crates.io: https://crates.io/api/v1/crates/{rtnetlink, netlink-packet-route,
  netlink-sys, neli, wl-nl80211, neli-wifi, zbus, dbus, nftnl, rustables, mnl,
  netlink-packet-sock-diag} (read 2026-12-01).
- [S13] Ubuntu Server system requirements:
  https://ubuntu.com/server/docs/reference/installation/system-requirements/
- [S14] Ubuntu release cycle: https://ubuntu.com/about/release-cycle
- [S15] Ubuntu 24.04 cloud images: https://cloud-images.ubuntu.com/noble/current/
- wick's own numbers: `scripts/check.sh` (2026-12-01, this branch), the bench and run described
  in 2 and 5.1 (record: `docs/judging/swarm-compare.md`), `docs/judging/round2-board.md`,
  `docs/judging/round3-integration.md`, `docs/judging/batch5-services.md`,
  `docs/judging/round3-networking.md`, `docs/parity.md`.
