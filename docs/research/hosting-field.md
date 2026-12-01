# Hosting field study: what routers and home servers offer for storage and hosting today

> Made on 2026-12-01 for the owner, as the "field" part of the hosting and storage study (decision A164).
> It says what other routers and home servers do, how they keep hosted things apart, what went wrong, and what users expect.

Labels: **[p]** published (address and date read are in Sources; the number in brackets points there),
**[e]** estimated (why is said), **[c]** from wick's code (once, quoting the space study). Nothing here was measured: no product was installed or run.


## Verdict

1. Routers that hold storage mostly share a USB disk over SMB and serve media by DLNA; those that host things (OpenWrt, Turris, MikroTik, Firewalla, GL.iNet, Merlin's Entware) use containers or no wall at all, and only MikroTik both caps a hosted thing's memory and asks for the owner's hand on the box before hosting starts [p 1, 2].
2. Home-server systems agree on the unit: an app from a catalogue, installed in one step, run in a container (YunoHost alone has no strict wall); backup of an app's data is uneven, and only Home Assistant shows how much an app may do [p 26, 30].
3. Almost every incident I found came through a storage, backup or management door on the internet side: ASUS AiDisk and AiCloud (2014, 2025), DeadBolt, eCh0raix, the WD wipe, Qlocker through a backup app, and ports opened by UPnP [p 10, 12, 38-43].
4. Hosters reach home by VPN (71.1 %) far more than by forwarded ports (17.7 %) [p 37], yet routers offer a port or the maker's relay; reach per service and per person over the owner's mesh exists only on Unraid, and not for every container [p 29].
5. What people run most: media (Jellyfin 60.9 %), on-site backups (74.8 %), a NAS (67.8 %), file sync (26 to 30 %), phone photos (Immich) [p 37].
6. A backup server on a router means: an SMB share that speaks Time Machine (AFP is gone in macOS 27), an append-only target for restic or Borg, and snapshots the client cannot delete [p 20, 46-48].
7. "The Proton kind" is one account, one bill, one storage pool and a guide per device; makers already gate add-ons by processor and model and say so per package (Synology, UniFi, QNAP, FRITZ!Box, ASUS) [p 53, 56, 58-61].
8. On a Raspberry Pi or a router chip, a streaming add-on should promise direct play and DLNA, not transcoding: Jellyfin advises against Pis, and the one router with Plex built in transcoded only to 480p [p 55, 62].
9. wick can beat all of them on four points: a wall and a memory share for routing by default, the router owning every firewall rule, hosting off until the owner turns it on, and reach per service over the owner's mesh with no relay and no open port [e: from the gaps in section G].

## What I covered

| Thing | Count |
|---|---|
| Web searches run | about 47 |
| Pages fetched and read whole | 9 (2 more were closed to my reader: OpenWrt's wiki behind a bot wall) |
| Sources cited | 65 |
| Router products and firmware compared (A) | 16 |
| Home-server systems compared (B) | 10 |
| Rows in the one table (C) | 25 |
| Incidents and advisories (D) | 11 |
| Survey answers behind E | 4,081 (one survey) |
| Backup kinds (F) | 9 |
| Add-on makers compared by hardware (H) | 7; streaming boxes 5 |

## A. Routers and router firmware that hold storage or host things

Words used below. **Share**: a folder other machines open over the network (SMB is the Windows and macOS
protocol; NFS the Unix one). **Container**: a program run with its own view of files, processes and network,
on the same kernel. **Entware**: a third-party package store that installs extra programs into `/opt` on a
USB disk. **Relay**: a server of the maker that carries traffic when the box cannot be reached directly.

| Product | Storage and sharing it offers | Hosting it offers | How hosted things are kept apart | Reach from outside | Note |
|---|---|---|---|---|---|
| OpenWrt | USB disk; SMB by ksmbd (a kernel SMB server) or Samba 4; NFS by nfs-kernel-server; shares under LuCI › Services › Network Shares [p 4] | Docker (dockerd, luci-app-dockerman), Podman, LXC as packages [p 3] | Containers. Dockerman keeps its data in `/opt/docker`, so an outside disk or extroot is the usual way [p 3] | none built in; WireGuard, Tailscale as packages | Users report that Docker's own rules ignore the router's firewall rules (fw3) and accept any source address by default (forum only) [p 3] |
| DD-WRT | USB disk shared by SMB, FTP, NFS, scp; Samba missing from the "mini" and "micro" builds [p 24] | Entware into `/opt` (Optware before 2015) [p 24] | none: Entware programs run as ordinary programs on the router | none built in | the wiki's USB page says itself that it is out of date [p 24] |
| Asuswrt (ASUS stock) | AiDisk (FTP and SMB of a USB disk), AiCloud (files over the web), Time Machine, Download Master [p 12] | none beyond the built-ins | none: built-ins run in the router's own system | AiCloud is the web door; DDNS | AiCloud is the most attacked part (section D) [p 10, 11] |
| Asuswrt-Merlin | same as stock | Entware on a USB disk formatted ext2, ext3 or ext4; scripts managed by amtm, which needs "JFFS custom scripts" turned on [p 13] | none | as stock | `/jffs` is about 60 MB, so add-ons live on USB (third-party guide) [p 13] |
| AVM FRITZ!Box | FRITZ!NAS (USB storage through the box's pages and SMB), media server, FTP and FTPS [p 8, 9] | none | none (closed system) | MyFRITZ! fixed name; needs a public IPv4 or IPv6 address from the provider; per-user rights, per-folder access [p 8] | AVM warns that "all folders" also opens faxes and voice messages to that user [p 8] |
| Apple AirPort Time Capsule | a built-in disk as a Time Machine target, over AFP | none | none | none | sold until 2018. Apple no longer recommends it because it speaks AFP, which macOS 27 and later do not support [p 20, 21] |
| Synology routers (SRM) | USB and SD storage; File Station; Media Server (DLNA) [p 14] | packages from a Package Center: VPN Plus Server, Download Station, Media Server and others [p 14] | packages written by Synology; no third-party containers found | VPN Plus Server; QuickConnect (see Synology DSM in B) | |
| GL.iNet | file sharing and media sharing in the 3.x docs [p 15] | press says Docker on Flint 2 and Flint 3; I found no GL.iNet guide for it [p 15] | not documented | Tailscale built in on firmware 4.8 and later (Applications › Tailscale) [p 15] | Docker claim rests on press and forum posts only |
| Turris OS (CZ.NIC) | USB or mSATA drive set up by a Storage plugin; Nextcloud as a package [p 5, 6] | LXC containers (LuCI › Services › LXC Containers) [p 5] | LXC; a forum post says unprivileged containers are not supported, so the wall is thinner than it looks (forum only) [p 7] | none built in | the maker warns that LXC or Nextcloud on the internal flash wears it out fast; not on Turris Shield [p 5, 6] |
| MikroTik RouterOS 7 | disks, SMB | containers (`container` package; arm, arm64, x86) [p 1] | containers with their own veth network; separate bridges keep groups apart; `memory-high` and `memory-max` limits [p 1] | ordinary RouterOS forwarding | off by default and turned on only with the hand on the box (device-mode, below) [p 2]. The maker says containers carry "no security guarantee of any kind" [p 1] |
| Ubiquiti UniFi OS | "UniFi Drive" makes a console a NAS (UNAS 2, 4, Pro 4, Pro 8: 2 to 8 drive bays, NVMe as cache only) [p 16] | only Ubiquiti's own applications (Network, Protect, Access, Drive) | one application per purpose; a reviewer says no console runs Drive next to the others, and UNAS runs no Docker, Plex or virtual machines [p 16] | Ubiquiti's cloud sign-in (not checked) | |
| pfSense (Netgate) | none as a product feature | packages | packages run in the firewall's own system | packages (VPNs) | the maker says packages keep the base small and "without adding bloat and potential security vulnerabilities"; it told users to remove Squid for unfixed holes [p 18] |
| OPNsense | none as a product feature | plugins that "add additional server software" [p 19] | none found | plugins | I found no statement from the maker on hosting next to the firewall |
| Firewalla | none as a product feature | Docker on Gold and Purple models, as a "do it yourself" option [p 17] | containers | Firewalla's own VPN | the maker gives no support for containers; it advises against the UniFi controller on Purple and Orange for lack of memory; one Gold user saw it take about a third of 4 GB [p 17] |
| Netgear ReadySHARE | USB disk over SMB; on many older models only SMBv1, so Windows 10 and later will not open it unless SMBv1 is turned back on (forum) [p 22] | none | none | none | KCodes NetUSB kernel module on many models (section D) [p 23] |
| TP-Link USB sharing | USB disk sharing and USB printer over NetUSB on many models [p 23] | none | none | none | NetUSB advisory, section D |

**MikroTik device-mode in short** [p 2]. Since RouterOS 7.17, a router ships in a mode (home, basic, advanced, ROSE)
that switches off risky features. Containers are off in every mode but ROSE. To turn one on, an admin runs a
command and then, within 5 minutes by default, presses the reset or mode button or cuts the power; the box
reboots. Three tries without the button block further tries until a power cycle. The point is that a stolen
password alone cannot start a container. MikroTik also asks for an outside disk of at least 100 MB/s and 10,000
random operations a second, and advises against volumes on the built-in storage [p 1].

## B. Home-server systems: the model of "a place to host personal stuff"

| System | How an app is modelled | One-step install, updates | Backups of an app's data | How apps are kept apart | Reach from outside |
|---|---|---|---|---|---|
| Umbrel (umbrelOS) | an app is a docker-compose file plus an `umbrel-app.yml`; a shared `app_proxy` sits in front of each app's web page and checks the session [p 25] | yes, from the Umbrel App Store | not found | containers; the app proxy adds a login in front of every app [p 25] | none by default. The maker's page says built-in remote access "is still in development" and points to the Tailscale app or Tor [p 25] |
| CasaOS / ZimaOS | a Docker app store with a page per app [p 36] | yes | not found | containers; installs as root; a review found no fine-grained roles or audit log [p 36] | the maker's own help says to keep the dashboard private and use a VPN or private mesh; its client bundles ZeroTier [p 36] |
| YunoHost | an app is a set of shell scripts: install, remove, upgrade, backup, restore [p 26] | yes, from a catalogue | yes: each app has its own backup and restore script [p 26] | **none strict**: the docs say all apps share one system and YunoHost does not use Docker [p 26]; single sign-on and per-app permissions instead | a domain name and opened ports (not checked further) |
| StartOS (Start9) | a signed package (`.s9pk`, Ed25519) checked before install [p 27] | yes, from registries | yes: to a drive or a network folder; differential backups in 0.4.0 [p 27] | each service in its own LXC container (0.4.0) [p 27] | 0.3.x: only Tor from outside. 0.4.0: LAN, WireGuard gateways, domains with Let's Encrypt; Tor optional [p 27] |
| TrueNAS (SCALE, now Community Edition) | apps are Docker Compose since 24.10, replacing Kubernetes [p 28] | yes, from a catalogue | the app's data sits in ZFS datasets, so snapshots and replication of the pool cover it [e: from the release notes' "Docker dataset"] | containers; virtual machines for more | not built in; Tailscale is a catalogue app (not checked) |
| Unraid 7 | Docker containers from "Community Applications"; virtual machines [p 29] | yes | not found | containers; virtual machines | Tailscale built in for the server and, since 7.0, for each container as a sidecar; not for "host" network containers; the maker warns it does not work with all containers [p 29] |
| Synology DSM | packages from Package Center; Container Manager for Docker | yes | Hyper Backup (folders, packages, settings; to disks, other Synologys, rsync, clouds; up to 65,535 versions); Btrfs snapshots per shared folder [p 33] | containers for third-party software; how packages are kept apart: not checked | QuickConnect: direct first, then hole punching, then Synology's relay; works only for Synology's own apps; the relay is slow by the maker's own words [p 34]. Tailscale as a package (not checked) |
| QNAP QTS | App Center; Container Station for Docker and LXD [p 35] | yes | Hybrid Backup Sync (HBS) | containers | myQNAPcloud (not checked); Tailscale in App Center, x86-64 and arm64, often behind the current version [p 35] |
| Home Assistant OS | an "app" (formerly add-on) is a Docker container run by the Supervisor [p 30] | yes, from app stores | Home Assistant backups (whether apps are in the cloud backup: not found) | containers, AppArmor profiles, a 1-to-6 security rating per app; "protection mode" on by default; `full_access` or `docker_api` drops the rating to 1 [p 30] | Nabu Casa Cloud: a paid relay; the maker says traffic is encrypted end to end between the device and the home system [p 31] |
| Proxmox VE (contrast) | virtual machines (KVM) and LXC containers, not apps | no catalogue | backups of whole guests | unprivileged LXC by default (root inside maps to an ordinary user outside); the docs advise a VM for stronger walls [p 32] | none built in |

**What the B column shows.** Nine of ten use containers as the wall [p: rows above]; only YunoHost does not, and
says so. Three of ten have a built-in or one-click mesh path (Unraid, Umbrel through its app, QNAP through its
app) [p 25, 29, 35]; two have their own relay (Synology QuickConnect, Nabu Casa) [p 31, 34]; one leans on Tor
(StartOS, Umbrel) [p 25, 27]. Only Home Assistant shows the user a rating of how much an app may do [p 30].

## C. One table over everything

"–" means the product does not do it. "?" means I did not find it on a page.

| Product | Hosts or shares | Kept apart by | Memory and processor limits | Storage from | Reached from outside by | Who updates the hosted thing | Least hardware the maker asks for |
|---|---|---|---|---|---|---|---|
| OpenWrt | SMB, NFS; Docker, Podman, LXC | containers; nothing for plain packages | what the runtime offers (cgroups); none by default [e: no OpenWrt page read says otherwise] | USB disk, extroot [p 3, 4] | packages (WireGuard, Tailscale) | the owner, by package | ? (the maker's pages were closed to my reader) |
| DD-WRT | SMB, FTP, NFS; Entware | nothing | none | USB disk [p 24] | – | the owner | a build with USB; not the mini or micro build [p 24] |
| Asuswrt / Merlin | AiDisk, AiCloud, Time Machine, Download Master; Entware (Merlin) | nothing | none | USB disk; ext2/3/4 for Entware [p 13] | AiCloud web door, DDNS | ASUS (built-ins), owner (Entware) | a USB disk for most add-ons [p 13] |
| FRITZ!Box | FRITZ!NAS, media server, FTP/FTPS | – (closed) | – | USB storage [p 8] | MyFRITZ! name and port, public address needed [p 8] | AVM | ? |
| AirPort Time Capsule | Time Machine over AFP | – | – | built-in disk | – | Apple (ended) | – |
| Synology SRM | File Station, DLNA, downloads, VPN | Synology packages | ? | USB, SD [p 14] | VPN Plus, QuickConnect | Synology | ? |
| GL.iNet | file and media sharing; Docker on some models (press) | ? | ? | USB, some internal storage | Tailscale built in [p 15] | GL.iNet / owner | ? |
| Turris OS | NAS, Nextcloud, LXC | LXC (privileged, by a forum report) [p 7] | ? | USB 3 or mSATA; not internal flash [p 5, 6] | – | owner (inside the container) | not on Turris Shield [p 5] |
| MikroTik RouterOS 7 | containers | containers, separate veth and bridges | `memory-high` (soft), `memory-max` (hard, kills) per container [p 1] | outside disk ≥ 100 MB/s, 10k IOPS [p 1] | ordinary NAT | owner | arm, arm64 or x86; 16 MB flash boards only with images on USB [p 1] |
| UniFi OS | UniFi Drive NAS; Ubiquiti apps only | one app per console role [p 16] | ? | 2 to 8 drive bays; NVMe cache [p 16] | Ubiquiti cloud sign-in (not checked) | Ubiquiti | a UNAS or a console |
| pfSense | packages | nothing | ? | – | packages | Netgate / package makers | ? |
| OPNsense | plugins | nothing | ? | – | plugins | plugin makers | ? |
| Firewalla | Docker (do it yourself) | containers | none by maker; memory is the limit [p 17] | internal | Firewalla VPN | owner, no maker support [p 17] | Gold-class for UniFi controller; not Purple or Orange [p 17] |
| Netgear ReadySHARE | SMB of a USB disk | – | – | USB | – | Netgear | – |
| TP-Link USB | USB disk and printer over NetUSB | – | – | USB | – | TP-Link | – |
| Umbrel | Docker apps | containers + login proxy [p 25] | ? | the machine's disk | Tailscale app, Tor [p 25] | Umbrel store | no official list (forum) [p 25] |
| CasaOS / ZimaOS | Docker apps | containers | ? | the machine's disks | VPN or mesh; ZeroTier client [p 36] | app store | ? |
| YunoHost | packaged apps | **nothing strict** (one system) [p 26] | – | the machine's disk | domain + open ports | YunoHost packagers | ? |
| StartOS | signed services | LXC per service [p 27] | ? | the machine's disk | Tor; WireGuard gateways, domains (0.4.0) [p 27] | registry | ? |
| TrueNAS | SMB, NFS, apps, VMs | containers, VMs | ? | ZFS pools | ? | catalogue | 8 GB memory; boot SSD 16 GB (23.10) or 20 GB (27) [p 65] |
| Unraid 7 | shares, Docker, VMs | containers, VMs | ? | array and pools | Tailscale built in, per container too [p 29] | Community Applications | ? |
| Synology DSM | shares, packages, containers | containers | ? | drive bays, Btrfs | QuickConnect relay; Tailscale package | Synology / owner | ? |
| QNAP QTS | shares, App Center, Docker, LXD | containers | ? | drive bays | myQNAPcloud; Tailscale app [p 35] | QNAP / owner | ? |
| Home Assistant OS | apps (containers) | containers, AppArmor, rating 1 to 6 [p 30] | ? | the machine's disk | Nabu Casa relay (paid) [p 31] | app store | Raspberry Pi 4 or 5 with at least 2 GB memory; x86-64 with UEFI [p 66] |
| Proxmox VE | VMs, LXC | VMs (KVM), unprivileged LXC [p 32] | per guest (memory, cores) [e: a guest is given memory and cores when made] | local disks, ZFS, Ceph | – | owner | 2 GB memory for the host plus the guests' memory; about 1 GB more per TB with ZFS or Ceph [p 32] |

**Read across.** Of 25 rows, 9 keep hosted things apart by nothing at all, or host nothing [e: count of
"nothing" and "–" in the "Kept apart by" column]. Only one router maker (MikroTik) publishes a memory limit
per hosted thing, and only MikroTik asks for the owner's hand on the box before hosting can start [p 1, 2].
No router in the table ships a mesh path that shows one hosted service, and not the whole router, to the
owner's devices; Unraid does it per container on a home server [p 29].

## D. What went wrong

| Year | What | What was exposed, and why | What would have stopped it |
|---|---|---|---|
| 2013–2014 | ASUS AiDisk and AiCloud | Over 12,900 USB disks behind ASUS routers could be read from the internet; someone left a warning text file on them. AiDisk used plain FTP that ASUS called secure, and admin/admin logins were common. A researcher had reported more than 15,000 open AiDisk FTP servers in June 2013. ASUS settled with the US FTC in 2016: 20 years of audited security work and direct security notices to buyers [p 12] | no storage door to the internet by default; no plain FTP; no default password; tell owners directly |
| 2025 | ASUS AiCloud again | CVE-2025-2492: getting past the login of AiCloud with a crafted request, rated critical (CVSS v4 9.2) [p 10]. Late 2025: CVE-2025-59365 to 59371, among them a critical one (59366); ASUS gave only steps to lessen the risk for models past their end of life [p 11] | the web file door off unless asked for; a door reachable only over the owner's mesh |
| 2017 | SambaCry, CVE-2017-7494 | Every Samba from 3.5.0 on: a client that can write to a share can make the server load a library it uploaded. Netgear named all ReadyNAS and several router series; Synology, QNAP and others shipped Samba too [p 42] | a share that cannot run code (mounted `noexec`), Samba not reachable from outside, fast updates of the share server |
| 2018–2022 | UPnProxy and "Eternal Silence" | Routers whose UPnP (a protocol that lets any home device ask the router to open a port) answered from the internet were given port maps by attackers: first to make proxies, then to open ports 139 and 445 to Windows and Samba machines inside. Akamai counted about 277,000 such routers and over 45,000 with injected maps [p 43] | UPnP answers only from inside; every port map shown to the owner and removed when not kept |
| 2021 | WD My Book Live wipe | Small NAS disks, out of support since 2015, were reset to factory over the internet without a password (CVE-2021-35941), on some after a command-injection bug (CVE-2018-18472). The missing password check had come from a 2011 code change [p 38] | no administrator call without a login; no management door to the internet; a device out of support says so and closes its doors |
| 2021 | Qlocker on QNAP | A hole in the backup app HBS 3 (CVE-2021-28799) let attackers pack the owner's files into 7-Zip archives with a password and delete the snapshots [p 39] | a backup app is itself a door: keep it off the internet; snapshots that the app cannot delete |
| 2022 | DeadBolt on QNAP | About 4,988 infected of about 130,000 QNAP devices on the internet at the peak, 26 January 2022 [p 40]. QNAP told owners to turn off port forwarding on their routers and UPnP on the NAS [p 40] | no inbound port for a NAS at all; the mesh instead |
| 2019–2021 | eCh0raix on QNAP and Synology | On Synology: passwords guessed (defaults or word lists); one victim lost over 12 TB. Unit 42 counted about 250,000 QNAP and Synology NAS reachable from the internet [p 41] | no password door to the internet; lock-out after failed tries |
| 2021–2022 | KCodes NetUSB, CVE-2021-45608 | A kernel module that shares USB over the network, in routers of Netgear, TP-Link, D-Link and others, had an overflow reachable without login, on port 20005; patched in December 2021; no attacks known then [p 23] | no storage or USB server in the kernel; nothing listening on the outside interface |
| ongoing | Docker beside a firewall | Docker's own documentation says published container ports skip ufw's rules, because routing happens before them [p 44]. OpenWrt users report the same with fw3 (forum) [p 3] | the router's firewall owns every rule; hosted things never write firewall rules |
| ongoing | MikroTik's own warning | The maker says a container carries "no security guarantee of any kind" and a third-party image may open a hole [p 1] | hosting off until the owner turns it on, by hand (device-mode) |

**The lessons, as rules a design can follow**

1. No storage or hosted service listens on the internet side, ever, unless the owner opens one door for one service; the default way in is the owner's mesh. (ASUS 2014 and 2025, DeadBolt, eCh0raix, WD.)
2. Nothing hosted may open a port by itself: no UPnP from hosted things, and every port map is shown and expires unless kept. (Eternal Silence, DeadBolt.)
3. Hosted things never write the router's firewall; the router writes all of it. (Docker and ufw, OpenWrt fw3.)
4. No server code for storage in the router's kernel or in the router's own process. (NetUSB.)
5. A share or upload folder cannot run code, and the share server is updated faster than the rest. (SambaCry.)
6. Backups need a copy that the backup program and the client cannot delete: append-only targets and snapshots held by the router. (Qlocker deleted snapshots.)
7. No default passwords; a failed-login lock; plain FTP not offered. (ASUS 2014, eCh0raix.)
8. Turning hosting on needs the owner's hand, and a thing past its support says so and closes its doors. (MikroTik device-mode, WD.)
9. Owners are told directly about a hole in something they host. (FTC order on ASUS.)

## E. What users expect

**The survey.** selfh.st's 2025 survey: 4,081 completed answers; full data published as JSON [p 37].
**Its bias:** the readers of one self-hosting newsletter, who answer on their own; they already host, run
containers (96.3 %) and Proxmox (44.9 %) [p 37]. It says what keen hosters do, not what a buyer of a home
router expects. A second 2025 survey (850+ answers, deployn.de) is a different sample; I did not use its numbers [p 51].

| What they run or do (n = 4,081 unless said) | Count | Share |
|---|---|---|
| Media server: Jellyfin | 2,487 | 60.9 % |
| Media server: Plex | 1,219 | 29.9 % |
| File sync: Nextcloud | 1,236 | 30.3 % |
| File sync: Syncthing | 1,058 | 25.9 % |
| Run a NAS at all | 2,768 | 67.8 % |
| Back up on site | 3,054 | 74.8 % |
| Back up to a cloud | 2,100 | 51.5 % |
| No backup | 542 | 13.3 % |
| Reach from outside by a VPN | 2,902 | 71.1 % |
| Reach by a reverse proxy | 2,716 | 66.6 % |
| Forward ports | 721 | 17.7 % |
| Only at home | 510 | 12.5 % |
| Containers at all | 3,932 | 96.3 % |
| Update by hand / automatic (multi-select by mistake, n = 4,113) | 1,855 / 600 | – |

Favourite software (n = 3,678 who named one): Home Assistant 588, Jellyfin 522, Immich (phone photo backup)
429, Plex 208, Vaultwarden (passwords) 152, Nextcloud 118, Audiobookshelf 94, Paperless-ngx 85, the "*arr"
download tools 81, FreshRSS 52, Pi-hole 50 [p 37]. Shares are my sums [e: count ÷ 4,081].

**Storage features expected from a router or small NAS.** No survey asks this of router buyers. I rate by two
things: what the survey shows people do, and how many products in sections A and B ship the feature.

| Feature | Rating | Why I say so |
|---|---|---|
| Shares for Windows, macOS, Linux (SMB 2 or 3) | most expect | every product with storage in A and B offers SMB; Netgear owners lost ReadySHARE when Windows dropped SMBv1 [p 4, 8, 22] |
| Media to a TV (DLNA, Jellyfin or Plex) | most expect | 60.9 % run Jellyfin [p 37]; FRITZ!Box, SRM, Netgear X10 ship a media server [p 8, 14, 55] |
| Backups of computers | most expect | 74.8 % back up on site [p 37] |
| Time Machine over SMB | many expect | Apple sends Mac owners to a NAS that does it, now that AirPort is gone and AFP ends [p 20]; ASUS ships it [p 12] |
| Photo backup from phones | many expect | Immich is the third favourite app [p 37]; Synology sells it as a package [p 33] |
| Sync between devices | many expect | 30.3 % Nextcloud, 25.9 % Syncthing [p 37] |
| Versions or snapshots | many expect | Synology, TrueNAS, Qlocker's deleting of snapshots shows their worth [p 33, 39] |
| Recycle bin on shares | many expect | [e: shipped by the NAS makers; I did not find a router that offers it] |
| Disk health (SMART) and safe removal | many expect | Merlin's amtm offers a disk check at boot [p 13]; [e: no router page read shows SMART] |
| Reach from outside without opening ports | many expect | 71.1 % use a VPN, 17.7 % forward ports [p 37] |
| Downloads (torrents) | few expect | Download Station, Download Master ship on SRM and ASUS [p 12, 14]; "*arr" is 81 of 3,678 favourites [p 37] |
| Plain FTP | few expect, and should not get it | the ASUS case [p 12] |

## F. Backup servers in particular

| Kind | Client | What the server side must offer | Storage behaviour it needs |
|---|---|---|---|
| Time Machine (macOS) | built into macOS | an SMB share that says it supports Time Machine; in Samba, `vfs_fruit` with `fruit:time machine = yes`, stacked with `streams_xattr`; it turns on durable handles and is announced over mDNS [p 46]. AFP is ended in macOS 27 [p 20] | a size cap per share (`fruit:time machine max size`), counted from the sparse-bundle images only, so the volume should hold nothing else [p 46]; one share per Mac is my advice [e: the cap is per share] |
| Windows File History | Windows 10 and 11, through Control Panel | an SMB share (a "network location") [p 50] | Microsoft now points users at OneDrive (third-party page); users report File History bugs with SMB shares in 2026 updates (forum) [p 50] |
| Windows Backup app | Windows 11 | none found: it leads to OneDrive; I found no Microsoft page that says it can write to a share [p 50] | – |
| rsync target | any Unix, Synology Hyper Backup [p 33] | rsync over SSH, or the rsync daemon | ordinary files; versions only if the server snapshots |
| restic | restic | its REST server: `--append-only` (new backups only, nothing deleted), `--private-repos` (each user only their own folder), `--max-size` cap, TLS, bcrypt logins, Prometheus metrics [p 47]; or SFTP | append-only is the guard against a stolen client (lesson 6) |
| Borg | borg | SSH with a forced command `borg serve --restrict-to-path` (or `--restrict-to-repository`) per key; `--append-only` [p 48] | the borg program on the server; the man page warns that delete and prune still work unless planned for [p 48] |
| Kopia | kopia | its repository server: users, access rules per snapshot or user, TLS with a pinned fingerprint [p 49]; or SFTP, WebDAV | a forum thread says the server must be trusted, since it can read the data to deduplicate (forum) [p 49] |
| Photos from phones | Immich, Synology Photos, Nextcloud apps | the app's own server, usually HTTPS | large and growing; the phone app needs to reach it from outside: the mesh |
| The router's own settings | the router | – | wick has it already: settings backups, `most_backups` 10 [c: backup/mod.rs, from the space study] |

**What "a backup server on the router" means in the products above:** ASUS ships Time Machine [p 12];
Synology DSM ships Hyper Backup Vault, rsync and Time Machine (not all checked) [p 33]; FRITZ!Box offers
shares a client can back up to [p 8]; no router I read offers restic, Borg or Kopia targets as a feature.

## G. Where a router that hosts could do better than all of them

| Gap or pain | Who shows it | Source |
|---|---|---|
| Hosting next to routing with no wall at all | DD-WRT and Merlin (Entware), pfSense packages, YunoHost by design | [p 13, 18, 24, 26] |
| A wall that is thinner than it looks | Turris LXC without unprivileged containers (forum); Docker publishing ports past the host firewall | [p 7, 44] |
| No memory or processor share kept for routing | only MikroTik documents per-container memory limits; Firewalla leaves memory to the owner and a controller took a third of 4 GB | [p 1, 17] |
| Containers that nobody supports | Firewalla says it gives no support for them; MikroTik "no security guarantee"; UniFi allows only its own apps | [p 1, 16, 17] |
| Reach from outside is either a door to the internet or the maker's relay | FRITZ!Box needs a public address and a port; QuickConnect relays only Synology's apps and is slow; Nabu Casa is paid | [p 8, 31, 34] |
| Mesh reach is for the whole box, not per service and per person | Umbrel and QNAP join the whole machine to the tailnet; Unraid's per-container Tailscale is the exception and "does not work with all containers" | [p 25, 29, 35] |
| Turning hosting on is one click, or one stolen password | everyone but MikroTik | [p 2] |
| Flash worn out by hosting | Turris warns about the internal flash; MikroTik advises an outside disk | [p 1, 5] |
| A package falls behind the upstream program | Plex on the Netgear X10 (forum); Tailscale in QNAP's App Center | [p 35, 55] |
| Old share protocols left in | ReadySHARE on SMBv1; AiDisk on FTP | [p 12, 22] |

**Where wick can be better** [e: from the gaps above and wick's design as STUDY.md gives it]:
1. A wall by default for every hosted thing (its own user, its own network, its own files), with a
   memory and processor share held back for routing, as MikroTik does and nobody else does.
2. The router's firewall owns every rule; nothing hosted can open a port or speak UPnP.
3. Hosting off until the owner turns it on, and that step shown as a plan with keep or undo; a
   physical step for the first time is worth weighing (MikroTik's model).
4. Reach per service and per person over the owner's own mesh (Tailscale Serve already proxies one local
   port to the tailnet with its own name and certificate, and tells the service who is asking by headers [p 45]),
   with no maker relay and no open port.
5. Hosted data never on the router's own flash; the router's settings and journal stay safe when the disk fills or fails.
6. Backups with a copy the client cannot delete (append-only, snapshots held by the router).

## H. The owner's later words: add-ons "of the Proton kind", offered by hardware

**The reading I took.** The lead's reading in STUDY.md: a short catalogue of add-ons (personal VPN, backup
server, streaming server, others) that wick integrates and supports itself, offered by what the machine can
carry; and, briefly, wick as a client of outside services of that kind. Correct me if wrong.

**Proton as the model** (maker's pages only). One subscription, "Proton Unlimited", unlocks the paid parts of
Mail, Calendar, Drive, VPN and Pass; 500 GB of storage is shared by Mail, Calendar and Drive [p 53]. Proton VPN
Plus allows 10 devices at once, and a router counts as one connection (third-party page) [p 54]. Proton does not
make a router: it publishes setup guides for routers that can be a WireGuard or OpenVPN client (AsusWRT,
GL.iNet, MikroTik, OpenWrt, OPNsense, pfSense) and says most routers from internet providers cannot [p 56].
So "joined" at Proton means one account, one bill, one shared storage pool and the same apps everywhere;
"support" means Proton's help pages and guides for each device type. I did not find what Proton's support
promises in time or channels.

**How makers offer add-ons by hardware**

| Maker | How the offer depends on the machine | How the maker says so | Source |
|---|---|---|---|
| Synology DSM | Package Center lists only packages built for the machine's processor family; a package missing for a model is the usual question | per-package "applicable models"; the community store tells owners to look up the CPU first (third-party) | [p 61] |
| UniFi OS | the console decides the applications: Ubiquiti's help says Cloud Gateways run all UniFi applications except the EFG, which runs Network only; the UNAS runs only Drive; storage for Protect needs a disk or SSD slot | a table per product of "applications supported"; sources disagree for the Cloud Gateway Ultra | [p 16, 60] |
| GL.iNet | features differ by model and firmware (Tailscale from 4.8; Docker on some models by press only) | firmware notes and a forum list of tested models | [p 15] |
| ASUS | features by model and firmware: WireGuard in VPN Fusion needs 388.20000 or 388.23000 (sources differ); RT-ACxxx and some RT-AXxxx models have no WireGuard | FAQ per feature; Proton's guide names the models | [p 56, 58] |
| QNAP | App Center by processor: the Tailscale app for x86-64 and arm64 only; Plex hardware transcoding needs an NVIDIA card in the NAS | App Center listing; FAQ | [p 35, 64] |
| FRITZ!Box | WireGuard by model: not on the 6590 and 6490 Cable; the 7490 and 6820 LTE cannot connect to VPN providers | knowledge-base page per model | [p 59] |
| MikroTik | containers by architecture (arm, arm64, x86; arm32v5 images only on EN7562CT) and by storage | the container manual | [p 1] |

**Personal VPN server on routers** (the owner's first named add-on). FRITZ!Box: WireGuard for phones, computers and
between two boxes, set up by a wizard [p 59]. ASUS: the router is a VPN server for its Instant Guard app or any
WireGuard app [p 58]. GL.iNet: a WireGuard server tutorial; on firmware 3 the router cannot be VPN client and
server at once [p 57]. OpenWrt, OPNsense, pfSense, MikroTik: WireGuard as a package or built in [p 56].
Most of these let a phone into the whole home network; none I read scopes a phone to one service.

**VPN client for a commercial provider** (the second reading). ASUS VPN Fusion: upload a provider's WireGuard
file, then pick which devices use that tunnel; several tunnels at once [p 58]. GL.iNet: 30+ providers named on
its pages, a few with a built-in sign-in, the rest by a config file; per-device policy in a VPN dashboard [p 57].
FRITZ!Box: one provider tunnel, after removing other WireGuard links (by AVM's page); a third-party guide warns of
a limit on tunnels [p 59]. What it would take for wick [e: from these products]: import a provider's WireGuard
file, choose which devices or networks go out through it, a kill switch (no traffic if the tunnel drops), and
DNS through the tunnel. wick's tunnel job is the place [e: the job list in STUDY.md names "tunnel"].

**Streaming servers on routers and small boxes**

| Box | What it serves | Hardware the maker asked for | Limit the maker states | Source |
|---|---|---|---|---|
| Netgear Nighthawk X10 (R9000) | Plex Media Server in the firmware | 4-core 1.7 GHz ARMv7, a USB disk for the media and Plex's data | transcoding only to 480p; no Plex Pass previews; users report it fell behind Plex releases (forum) | [p 55] |
| FRITZ!Box | DLNA media server from USB | USB storage | off while "USB remote connection" is on | [p 8] |
| Synology SRM | DLNA Media Server from USB or SD | an SRM router | – | [p 14] |
| Any NAS with Plex | Plex Media Server | Intel Quick Sync or an NVIDIA card for hardware transcoding; a Plex Pass for the owner | CPU-only otherwise | [p 63, 64] |
| Jellyfin on a Raspberry Pi | Jellyfin | – | Jellyfin's own docs advise against Pis and other single-board computers; the Pi 5 has no hardware encoder and Pi support for it is deprecated | [p 62] |

What this means for wick [e]: on a Raspberry Pi and on router chips, a streaming add-on should promise direct
play (the file sent as it is) and DLNA, not transcoding; the hardware page should say why. Whether the owner's
Qualcomm board has a video encoder Linux can use is the load part's question.

## Lessons for the design

1. Make the add-on, not the container, the thing the owner sees: a short catalogue (VPN server, backup server, shares, media), each saying what hardware it needs, as Synology, UniFi and QNAP do per model (H).
2. Keep a general "host your own" base under the catalogue, but off by default and turned on by the owner's own step; weigh a physical step the first time, as MikroTik does (A, D lesson 8).
3. Every hosted thing gets a wall by default: its own user, its own network, its own files, and a memory and processor cap, so routing keeps its share (C, G).
4. The router's firewall writes every rule; a hosted thing cannot open ports, speak UPnP outward or reach the router's own pages (D lessons 2, 3).
5. Nothing hosted listens on the internet side. Reach is per service and per person over the owner's mesh; an internet door is a separate, visible choice (D lesson 1, E).
6. Backups: Time Machine over SMB with a size cap per Mac, an append-only restic or Borg target, and snapshots the router holds that clients cannot delete (F, D lesson 6).
7. Shares speak SMB 2 or 3 only, never SMBv1 or plain FTP, and share folders cannot run code (D, E).
8. Hosted data and its disk stay off the router's flash; a full or failing disk never stops routing or loses settings (A: Turris, MikroTik).
9. Streaming on small boards promises direct play and DLNA; transcoding only where the load part finds a video encoder Linux can use (H).
10. A VPN client for a commercial provider is a modest add to the tunnel job: import a WireGuard file, choose devices, kill switch, DNS through the tunnel (H).
11. Tell the owner directly when something they host has a known hole, and say when an add-on is past its support (D lesson 9).

## What I could not find out

- OpenWrt's own pages on Docker, Podman and LXC: its wiki refused my reader (a bot wall), so OpenWrt rows rest on search summaries of those pages and on forum posts.
- Least hardware for many products: OpenWrt hosting, FRITZ!Box NAS, SRM, GL.iNet, Umbrel (no official list, says its forum), CasaOS, YunoHost, StartOS, Unraid, DSM, QNAP.
- Memory and processor limits on hosted things for every product but MikroTik and Proxmox.
- Whether GL.iNet's Docker is official and on which models; the Cloud Gateway Ultra's applications (Ubiquiti's own pages disagree with a third party).
- Synology's own words for per-model package availability; how DSM keeps packages apart.
- myQNAPcloud's relay, UniFi's remote access and Synology's Tailscale package: not read.
- Whether the Windows Backup app can write to a network share; Microsoft's pages I found do not say.
- What Proton's "support" promises (hours, channels); Proton's free VPN device count (Proton and a third party differ).
- Whether Home Assistant's backups include apps; whether Plex is still supported on the Netgear X10.
- Any survey of what buyers of home routers (not keen self-hosters) expect from router storage.
- No page I read told me to do anything; nothing in the web text was acted on.

## Sources

All read on 2026-12-01. "(search)" means the facts came from the search tool's summary of that page, not a full read.

1. MikroTik, Container: https://help.mikrotik.com/docs/display/ROS/Container
2. MikroTik, Device-mode: https://help.mikrotik.com/docs/display/ROS/Device-mode
3. OpenWrt, Docker host (search; page closed to reader) and forum threads: https://openwrt.org/docs/guide-user/virtualization/docker_host ; https://forum.openwrt.org/t/help-me-set-up-docker/166119
4. OpenWrt, ksmbd and NAS (search): https://openwrt.org/docs/guide-user/services/nas/ksmbd ; https://openwrt.org/docs/guide-user/services/nas/start
5. Turris, LXC (search): https://docs.turris.cz/geek/lxc/lxc
6. Turris, Nextcloud (search): https://docs.turris.cz/geek/nextcloud/nextcloud
7. Turris forum, LXC (forum, search): https://forum.turris.cz/t/multiple-virtual-servers-lxc-containers-possible/443?page=2
8. AVM, Accessing FRITZ!NAS over the internet (search): https://fritz.com/en/apps/knowledge-base/fritz-box-7490/1217_Accessing-FRITZ-NAS-over-the-internet
9. AVM, NAS over FTP (search): https://fritz.com/en/apps/knowledge-base/FRITZ-Box-4060/24_Accessing-storage-NAS-over-the-internet-via-FTP
10. NVD, CVE-2025-2492 (search): https://nvd.nist.gov/vuln/detail/CVE-2025-2492
11. BleepingComputer, ASUS AiCloud 2025 (search): https://www.bleepingcomputer.com/news/security/asus-warns-of-new-critical-auth-bypass-flaw-in-aicloud-routers/
12. US FTC on ASUS (search): https://www.ftc.gov/business-guidance/blog/2016/02/asus-case-suggests-6-things-watch-internet-things ; https://www.theregister.com/2016/02/23/asus_router_flaws_settlement/
13. Asuswrt-Merlin wiki, Entware and AMTM (search): https://github.com/RMerl/asuswrt-merlin.ng/wiki/Entware ; https://github.com/RMerl/asuswrt-merlin.ng/wiki/AMTM
14. Synology, SRM packages (search): https://www.synology.com/en-global/srm/packages
15. GL.iNet forum, Tailscale (search): https://forum.gl-inet.com/t/how-to-configure-gl-inet-router-to-host-tailscale-exit-node/65958 ; Notebookcheck on Flint 3: https://www.notebookcheck.net/Flint-3-OpenWRT-WiFi-7-router-with-five-2-5-Gb-network-ports-Tailscale-and-Wireguard-available-for-pre-order-at-an-unbelievable-price.1033782.0.html
16. Dong Knows Tech, UniFi Drive (search): https://dongknows.com/ubiquiti-unifi-drive-overview ; Ubiquiti store: https://store.ui.com/us/en/category/network-storage
17. Firewalla, UniFi controller on Firewalla (search): https://help.firewalla.com/hc/en-us/articles/360053441074
18. Netgate, pfSense packages (search): https://docs.netgate.com/pfsense/en/latest/packages/ ; https://docs.netgate.com/pfsense/en/latest/packages/list.html
19. OPNsense plugins (search): https://github.com/opnsense/plugins
20. Apple, Backup disks you can use with Time Machine (read): https://support.apple.com/en-us/102423
21. TidBITS, AFP support disappearing (search): https://tidbits.com/2025/05/23/afp-support-disappearing-another-nail-in-the-time-capsule-coffin/
22. Netgear community, SMBv1 and ReadySHARE (forum, search): https://community.netgear.com/t5/Nighthawk-WiFi-Routers/SMBv1-disabled-Readyshare-unavailable/m-p/1443333
23. SentinelOne, CVE-2021-45608 NetUSB (search): https://sentinelone.com/labs/cve-2021-45608-netusb-rce-flaw-in-millions-of-end-user-routers ; TP-Link: https://www.tp-link.com/us/support/faq/3279
24. DD-WRT wiki, USB storage and Entware (search): https://dd-wrt.com/wiki/index.php/USB_storage ; https://dd-wrt.com/wiki/index.php/Installing_Entware
25. Umbrel, remote access (search): https://umbrel.com/support/basics/remote-access ; app framework: https://github.com/getumbrel/umbrel-apps ; hardware thread: https://community.umbrel.com/t/umbrelos-hardware-requirements/22002
26. YunoHost, packaging (search): https://doc.yunohost.org/dev/packaging/
27. Start9, StartOS 0.4.0 architecture and networking (search): https://docs.start9.com/start-os/0.4.0.x/architecture.html ; https://docs.start9.com/start-os/0.4.0.x/networking-strategy.html
28. TrueNAS 24.10 release notes (search): https://www.truenas.com/docs/scale/24.10/gettingstarted/scalereleasenotes
29. Unraid, Tailscale (search): https://docs.unraid.net/unraid-os/system-administration/secure-your-server/tailscale ; 7.0.1 notes: https://docs.unraid.net/unraid-os/release-notes/7.0.1
30. Home Assistant developers, App security (search): https://developers.home-assistant.io/docs/add-ons/security
31. Nabu Casa, remote access (search): https://support.nabucasa.com/hc/en-us/articles/25619268678557-Remote-UI-Deep-dive ; https://nabucasa.com/
32. Proxmox, pct and requirements (search): https://pve.proxmox.com/pve-docs/pct.1.html ; https://www.proxmox.com/en/products/proxmox-virtual-environment/requirements
33. Synology, Snapshot Replication and Hyper Backup (search): https://www.synology.com/en-global/dsm/feature/snapshot_replication ; https://www.synology.com/en-us/dsm/software_spec/hyper_backup
34. Synology, QuickConnect (search): https://kb.synology.com/en-global/DSM/tutorial/What_are_the_differences_between_QuickConnect_and_DDNS ; white paper: https://cndl.synology.cn/download/Document/Software/WhitePaper/Os/DSM/All/enu/Synology_QuickConnect_White_Paper_enu.pdf
35. Tailscale, QNAP (search): https://tailscale.com/kb/1273/qnap ; QNAP Container Station: https://www.qnap.com/en/how-to/tutorial/con_show.php?cid=510 ; QNAP community: https://community.qnap.com/t/quts-6-0-1-and-tailscale-and-zerotier/6474
36. ZimaSpace, exposing CasaOS (search): https://shop.zimaspace.com/pages/should-you-expose-casaos-to-internet ; dev.co review: https://dev.co/devops/open-source/casaos
37. selfh.st, 2025 survey results (read) and data (read): https://selfh.st/survey/2025-results/ ; https://github.com/selfhst/cdn/blob/main/assets/surveys/annual/2025-results.json
38. Western Digital, WDC-21008 (search): https://www.westerndigital.com/support/product-security/wdc-21008-recommended-security-measures-wd-mybooklive-wd-mybookliveduo ; NVD CVE-2021-35941: https://nvd.nist.gov/vuln/detail/CVE-2021-35941
39. QNAP, QSA-21-12 Qlocker (search): https://www.qnap.com/en/security-advisory/qsa-21-12
40. Censys, DeadBolt (search): https://censys.com/the-neverending-story-of-deadbolt ; SecurityWeek: https://www.securityweek.com/qnap-devices-targeted-new-wave-deadbolt-ransomware-attacks
41. Unit 42, eCh0raix (search): https://unit42.paloaltonetworks.com/ech0raix-ransomware-soho ; Bitdefender: https://www.bitdefender.com/box/blog/iot-news/poorly-protected-nas-devices-make-easy-targets-ransomware-attacks/
42. Samba, CVE-2017-7494 (search): https://www.samba.org/samba/security/CVE-2017-7494.html ; SecurityWeek on vendors: https://www.securityweek.com/vendors-investigating-impact-samba-vulnerability/
43. Akamai, UPnProxy: Eternal Silence (search): https://www.akamai.com/blog/security/upnproxy-eternal-silence
44. Docker, Packet filtering and firewalls (read): https://docs.docker.com/engine/network/packet-filtering-firewalls/
45. Tailscale, Serve (read): https://tailscale.com/kb/1312/serve
46. Samba, vfs_fruit manual page (read): https://www.samba.org/samba/docs/current/man-html/vfs_fruit.8.html
47. restic, rest-server (read): https://github.com/restic/rest-server
48. BorgBackup, borg serve (search): https://borgbackup.readthedocs.io/en/1.4.3/usage/serve.html
49. Kopia, Repository Server (search): https://kopia.io/docs/repository-server/ ; forum: https://kopia.discourse.group/t/server-mode-is-insecure-server-must-be-trusted/4834
50. Microsoft Q&A, backup to a network drive (forum, search): https://learn.microsoft.com/en-us/answers/a/1614285 ; Tech Community: https://techcommunity.microsoft.com/discussions/windows11/are-file-history-records-still-in-use/4551422
51. Second self-hosting survey 2025 (search, not used for numbers): https://selfhosted-survey-2025.deployn.de
53. Proton, Unlimited plan (search): https://proton.me/blog/proton-unlimited-plan
54. Proton VPN, plans explained (search): https://protonvpn.com/support/proton-vpn-plans
55. Plex, Netgear Nighthawk X10 (search): https://support.plex.tv/articles/230934267-netgear-nighthawk-x10-router/ ; Netgear community (forum): https://community.netgear.com/discussions/home-wifi-routers-nighthawk/plex-media-server-not-working-on-nighthawk-x10-r9000-router-firmware-version-v1-/1939981
56. Proton VPN, routers (search): https://protonvpn.com/support/installing-protonvpn-on-a-router ; https://protonvpn.com/support/asuswrt-router-wireguard-setup
57. GL.iNet, WireGuard client and VPN pages (search): https://docs.gl-inet.com/router/en/4/tutorials/wireguard_client/ ; https://www.gl-inet.com/pages/campaign-vpn/ ; https://docs.gl-inet.com/en/3/tutorials/wireguard_client/
58. ASUS, WireGuard client in VPN Fusion (search): https://www.asus.com/support/faq/1048282/ ; VPN overview: https://rog.asus.com/support/FAQ/1050842
59. AVM, WireGuard pages (search): https://uk.fritz.com/service/vpn/connecting-the-fritzbox-to-a-vpn-provider-via-wireguard/ ; https://en.fritz.com/service/vpn/setting-up-a-wireguard-vpn-to-the-fritzbox-on-a-smartphone-or-tablet
60. Ubiquiti help, Cloud Gateways (search): https://help.ui.com/hc/en-us/articles/30127033090071 ; https://ui.com/us/en/cloud-gateways/ultra
61. SynoCommunity, compatibility (search): https://docs.synocommunity.com/user-guide/compatibility/
62. Jellyfin, hardware acceleration (search): https://jellyfin.org/docs/general/post-install/transcoding/hardware-acceleration
63. Plex, hardware-accelerated streaming (search): https://support.plex.tv/articles/115002178853-using-hardware-accelerated-streaming/
64. QNAP, Plex hardware transcoding (search): https://www.qnap.com/en-us/how-to/faq/article/how-do-i-use-plex-hardware-transcoding-on-my-nas
65. TrueNAS, hardware guide (search): https://www.truenas.com/docs/scale/gettingstarted/tnhardwareguide ; 23.10: https://www.truenas.com/docs/scale/23.10/gettingstarted/scalehardwareguide/
66. Home Assistant, installation (search): https://www.home-assistant.io/installation/raspberrypi ; https://www.home-assistant.io/installation/generic-x86-64
