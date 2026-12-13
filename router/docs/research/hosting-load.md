# Hosting study, load: what personal services, walls, routing and storage cost

> The load part of the hosting and storage study (see `docs/research/hosting.md`). Made on 2026-12-01 from public pages
> only: nothing was measured, installed or run. Every number is **[p]** published (the source number in brackets, see
> Sources) or **[e]** estimated (the reason is given). Forum and blog figures are marked "forum" or "blog".

Labels: **[p n]** = published, source n in the Sources list, read 2026-12-01. **[e]** = estimated, reason given.
"MB" = megabytes of resident memory unless said otherwise. "Idle" = running, nobody using it.

## Verdict

1. Routing itself is small: about 30 to 60 MB for a home of 20 devices and 40 to 120 MB for 200, plus about 80 to 120 MB if Tailscale runs [e: C3]. On a 1 GB machine most memory is left, and until something asks for it the kernel uses it as file cache, which is not waste [p 62].
2. The services people expect first (file sharing, Time Machine, a backup target, music and DLNA, Vaultwarden, MQTT, Syncthing, a static web server) each take tens of MB; they fit beside routing when 128 to 500 MB is left [A5].
3. Photo libraries (Immich 4 to 6 GB, PhotoPrism 3 GB), Frigate (4 GB), Paperless (about 0.8 to 2.5 GB), Home Assistant OS (2 GB) and Jellyfin or Plex (maker asks 4 to 8 GB) need more than a 1 GB machine [p 1, 5, 7, 39, 2, 4].
4. The cheapest wall that holds on every target with systemd is a systemd service with `DynamicUser`, its own network namespace and cgroup limits: no daemon, no image, no extra memory [p 48, 49]. Docker's daemon alone costs about 110 to 160 MB idle; Podman has no daemon [p 53].
5. The reserve is guaranteed by limiting the hosted slice (`MemoryMax`, `MemoryHigh`, `TasksMax`, `CPUWeight`), not only by protecting the router: `memory.min` does not stop an OOM kill, and the kernel's own tables are charged to nobody [p 46]. Add `OOMScoreAdjust=-1000` to the router's daemons [p 49].
6. On a Raspberry Pi none of the memory limits work until `cgroup_enable=memory` is on the kernel command line; the Pi kernel turns the controller off, and a 2025 Pi 5 kernel was reported to lose it even with the line [p 41]. wick must check the controller before it promises a reserve.
7. Virtual machines are possible only where `/dev/kvm` exists: not proven on today's Pi OS, and on Qualcomm boards only when the chip boots at EL2 with KVM instead of Gunyah [p 42, 43]. Containers and VMs are not needed for the first add-ons.
8. Several people, each with their own Tailscale, can reach one router at once through Tailscale's node sharing, limited by the owner's ACL to the service's port; the person who accepts must be a user, not a tag [p 79]. One tailscaled sits in one tailnet only [p 85]; ZeroTier, Nebula and WireGuard can join several meshes [p 84].
9. For the owner's add-ons: a WireGuard VPN fits every class (about 880 Mbit/s on a Pi 4, 2.6 Gbit/s on a Pi 5 [p 74]); direct-play streaming and a backup target fit every class with a disk; transcoding does not fit Pi-class boards (no Pi 5 encoder; one 1080p software encode takes 60 % of a Pi 5 [p 76]).
10. Storage: keep the router's state off the data disk and the journal off SD cards, use an SSD or NVMe with its own power for data (a Pi 5 on a 3 A supply gives USB 600 mA in all [p 71]), and size LUKS2's key memory by hand on small machines (it can ask up to 1 GiB [p 67]).

## What I covered

| Thing | Count |
|---|---|
| Services sized (A) | 33 (Immich with and without learning, and Home Assistant OS and Core, counted apart) |
| Services with a maker's stated minimum | 10 |
| Ways of keeping apart compared (B) | 13, plus cgroup v2 (11 files) and the OOM path |
| Kernel tables and router programs sized (C) | 6 tables, 8 programs |
| Media and file systems compared (D) | 6 media, 7 file systems, 3 backup tools |
| Meshes compared (E) | 7 |
| Chips with a WireGuard figure (F) | 7 |
| Licences checked | 41 repositories (GitHub licence field) + 4 licence files |
| Pages opened directly | 44 |
| Search result summaries used | about 50 (marked "search" in Sources) |
| Numbers measured by me | 0 (no machine was used) |

## A. Services, sized

Most makers do not publish a memory figure. Where the maker gives one it is a **stated minimum**; where it comes from
someone who ran the program it is a **measured** figure, and its source is a forum or blog unless said. Licences are the
SPDX name GitHub reports for the project's repository, or the project's own licence file where GitHub reports none
[p 60].

### A1. File sharing and backup

| Service | Idle | Ordinary home use | Processor | Disk: program / data | arm64 | Shape | Licence |
|---|---|---|---|---|---|---|---|
| Samba (smbd) | about 2 MiB per smbd process (old rule of thumb, mailing list 2005) [p 13]; RSS overstates it because shared libraries count in every process [p 13] | one smbd process per client. A busy server: 120 to 140 MB RSS per process (mailing list) [p 13]. A known bug grew smbd until the OOM killer stopped it unless `oplocks = no` [p 14] | light; SMB signing and encryption cost processor time | Ubuntu install is tens of MB (see the space study); data = the shares | yes | C daemons (smbd, nmbd, winbindd) | GPL-3.0 [p 60] |
| ksmbd (kernel SMB3 server) | not published. Its maintainer lists "small memory footprint and binary size" as its aim and says OpenWrt, DD-WRT and some cameras use it [p 15] | one forum user saw about 200 MB on a NAS with a USB disk (forum) [p 16]; a 64 MB OpenWrt router can run it with care (forum) [p 16] | file work runs in the kernel, so no copy to user space | a kernel module plus `ksmbd.mountd` in user space [p 17] | yes, in the mainline kernel | kernel module + small daemon | GPL-2.0 (kernel) |
| NFS (kernel nfsd) | kernel threads; no figure found | no figure found | light | none beyond `nfs-utils` | yes | kernel + rpc.mountd | GPL-2.0 (kernel) |
| WebDAV (for example `hacdias/webdav`, or Caddy's WebDAV module) | no figure found; one Go static program [e: Go programs of this size idle at 10 to 30 MB, by the Go services measured below] | grows with open transfers | light | one file, about 10 to 20 MB [e: typical Go static build] | yes | one static program | MIT (hacdias) [p 60] |
| SFTP (OpenSSH `internal-sftp`, or Dropbear) | one sshd per session; no figure found | | encryption per byte (ChaCha20 or AES) | already on the system | yes | C | BSD (OpenSSH), MIT-style (Dropbear) |
| Syncthing | "under 100 MB idle, more or less regardless of the number of files" (forum) [p 18]; Go | about 500 MB for 300 GB in 667,623 files while syncing (forum) [p 18]; the memory used while syncing is proportional to the files out of sync (developer, forum) [p 18]. Settings that cut it: database tuning "small", copiers and hashers 1, `GOMEMLIMIT` [p 19] | hashing on first scan is heavy | one static Go program; its database grows with file count | yes | one static program | MPL-2.0 [p 60] |
| restic rest-server | no figure found; small Go server [e: it only stores files the client sends; the index lives on the client] | the heavy work (index, prune) runs on the client, not the server [e: restic's design, the server is a file store over HTTP] | light | one Go program; data = the backups | yes | one static program | BSD-2-Clause [p 60] |
| restic (client, if run on the router) | - | forum rules of thumb: 1 GB per 7 million blobs; or 1 GB per 5 million files and per 5 TB (forum) [p 20]. Reports of 4 GB for a 1.5 TB repository during backup and 9 to 10 GB during prune (forum) [p 20] | heavy on first backup | one Go program | yes | one static program | BSD-2-Clause [p 60] |
| Borg (client or `borg serve`) | - | maker's formula: memory = chunks x 164 B + files x 240 B. For 1 Mi files in 1 TiB with default chunking: 0.31 GiB; with small chunks: 2.8 GiB [p 21]. A remote repository's index lives on the server side [p 21] | compression and encryption | Python program with C parts | yes | Python runtime | BSD-3-Clause |
| Kopia (repository server) | "without running tasks 2 to 4 GB" on a very large server (forum) [p 22]; a 2 vCPU, 4 GB guest ran without trouble (forum) [p 22] | the maker names compression and parallel uploads as the two big causes of memory use [p 22] | compression | one Go program | yes | one static program | Apache-2.0 [p 60] |
| rsync daemon | no figure found; one process per transfer | grows with the file list of a transfer | light | already on most systems | yes | C | GPL-3.0 |
| Time Machine over SMB | Samba plus the `vfs_fruit` module | the share sets `fruit:time machine = yes`; `fruit:time machine max size` limits the size the Mac sees [p 23]. Mailing-list reports say the size limit has broken backups (2020) and a band-size error (2025, Samba 4.23.2) [p 23]. Samba also needs the `streams_xattr` module and a file system with extended attributes [p 23] | as Samba | as Samba | yes | as Samba | GPL-3.0 |

### A2. Media

| Service | Idle | Ordinary home use | Processor | Disk | arm64 | Shape | Licence |
|---|---|---|---|---|---|---|---|
| minidlna / ReadyMedia | 10 to 25 MB (blog) [p 24] | serving is light; building the media database can run a 128 MB router out of memory (forum); OpenWrt's guide suggests building the database on a PC [p 24] | light | small C program; database grows with files | yes | C, SQLite inside | GPL-2.0 |
| Navidrome | 30 to 50 MB idle (blog), about 48 MB (blog) [p 25]; the maker says it runs on a Raspberry Pi Zero [p 25] | big library scans and transcoding raise it (blog) [p 25] | transcoding needs ffmpeg, which the maker requires [p 26] | one program + ffmpeg; SQLite | yes ("Intel and ARM, 32 and 64 bits") [p 26] | one Go program | GPL-3.0 [p 60] |
| Jellyfin | not published | maker recommends 8 GB of system memory; 4 GB "may be enough" on a Linux server without a desktop [p 4] | the maker says most single-board computers, the Raspberry Pi 5 included, are too slow for an acceptable experience because they lack proper hardware video support [p 4] | maker suggests 100 GB SSD for the system, Jellyfin files and transcode cache [p 4] | yes (RK3588 named) [p 4] | .NET runtime | GPL-2.0 [p 60] |
| Plex Media Server | not published | maker: "4GB of RAM is typically more than sufficient", some Linux installs run on less [p 27] | maker: a PassMark score of 2000 for one 1080p 10 Mbit/s H.264 transcode [p 27] | not published | yes | closed program | proprietary |

### A3. Home and network services

| Service | Idle | Ordinary home use | Processor | Disk | arm64 | Shape | Licence |
|---|---|---|---|---|---|---|---|
| Home Assistant OS | - | maker: Raspberry Pi 4 or 5 with "at least 2 GB of RAM", SD card of at least 32 GB, A2 class [p 2] | light to moderate | 32 GB [p 2] | yes | a whole operating system with containers | Apache-2.0 (core) [p 60] |
| Home Assistant Core | not published; forum reports span about 1.2 GB on a 2 GB Pi to 1.9 GB on a 4 GB Pi during a swap spike, and "1 GB is not enough" (forum) [p 28] | grows with integrations, entities and the history database [p 28] | light | database grows | yes | Python runtime | Apache-2.0 |
| Mosquitto (MQTT broker) | an old Eclipse proposal: a 120 kB program, about 3 MB with 1,000 clients [p 29]; an embedded port: about 2 kB heap at start + about 4 kB per client [p 29] | no built-in memory cap; `max_queued_messages` limits count, not bytes (mailing list) [p 29] | light | under 1 MB | yes | C | EPL-2.0 / EDL-1.0 |
| Zigbee2MQTT | not published | not published | light | Node.js runtime + program | yes; 32-bit support ends April 2027 [p 30] | Node.js 20 or newer [p 30] | GPL-3.0 [p 60] |
| AdGuard Home (contrast only) | not found on the maker's page [p 31] | grows with block lists and query log | light | one Go program | yes | one static program | GPL-3.0 [p 60] |
| Pi-hole (contrast only) | - | maker minimum: 512 MB RAM, 2 GB disk free (4 GB recommended) [p 32] | light | 2 to 4 GB [p 32] | yes | C (FTL) + PHP-free web since v6 [e: not checked on its page] | EUPL-1.2 [p 33] |
| Uptime Kuma | not published by the maker [p 34]; blog figures range from 256 MB with 50 monitors to "1 GB minimum" [p 34] | a v2 beta user reported running out of memory at 2 GB with about 50 monitors (issue, closed stale) [p 34] | light | Node.js + SQLite | yes | Node.js 20.4 or newer [p 34] | MIT [p 60] |
| Caddy (static web server) | not published; one Go program [e: as WebDAV above] | grows with connections | light; automatic HTTPS | one file | yes | one static program | Apache-2.0 [p 60] |
| Headscale | not published | a single tailnet only, for personal use or a small organisation [p 35] | light | one Go program; SQLite | yes | one static program | BSD-3-Clause [p 60] |

### A4. Applications

| Service | Idle | Ordinary home use | Processor | Disk | arm64 | Shape | Licence |
|---|---|---|---|---|---|---|---|
| Nextcloud | - | maker: minimum 128 MB per PHP process, 512 MB recommended per process [p 3] | moderate (PHP) | program about 1 GB with apps [e: not found]; database | yes [e: the maker only says 64-bit is "strongly recommended"] [p 3] | PHP 8.3 to 8.6 + a database (MariaDB, MySQL, PostgreSQL; SQLite "only for testing and minimal instances") [p 3] | AGPL-3.0 [p 60] |
| ownCloud Infinite Scale | not found | not found | moderate | one program; keeps users and data as files, no database [p 36] | yes [e: not on the page read] | one static Go program [p 36] | Apache-2.0 [p 60] |
| Immich, without machine learning | - | maker: 4 GB is enough only with machine learning turned off [p 1] | 2 cores minimum [p 1] | PostgreSQL 1 to 3 GB on local SSD; thumbnails add 10 to 20 % of the library [p 1] | yes [p 1] | Node.js server + PostgreSQL + Redis-compatible store (containers) | AGPL-3.0 [p 60] |
| Immich, with machine learning | - | maker: minimum 6 GB, recommended 8 GB; 4 cores recommended [p 1] | heavy | as above | yes | + a Python machine-learning container | AGPL-3.0 |
| PhotoPrism | - | maker: 3 GB minimum, and 4 GB of swap; at 1 GB or less, RAW conversion and face recognition are turned off [p 5] | 2 cores [p 5] | MariaDB or SQLite [p 5] | yes [p 5] | Go + TensorFlow + database | AGPL-3.0 |
| Vaultwarden | about 58 MB measured in one container with SQLite (vendor blog) [p 37]; about 50 MB (blog) [p 37] | under 200 MB for 3 users (forum) [p 37] | light | one program, SQLite | yes | one Rust program | AGPL-3.0 [p 60] |
| Gitea / Forgejo | about 120 MB idle for Forgejo (blog) [p 38] | Gitea guide: 1 GB and 2 cores for small teams (hosting blog) [p 38]; no maker figure [p 38] | light, more with CI runners | one Go program + SQLite | yes | one static program | Gitea MIT [p 60]; Forgejo GPL-3.0-or-later [e: Forgejo moved to GPL in v9; not checked today] |
| Paperless-ngx | about 800 MB idle for Paperless + PostgreSQL + Redis (blog) [p 39] | 1.5 to 2.5 GB while OCR runs (blog) [p 39]; Pi guides say 4 GB [p 39] | OCR is heavy: 20 to 40 s a page on a Pi 4 (blog) [p 39] | documents + database | yes, 64-bit only [p 39] | Python + database + Redis | GPL-3.0 [p 60] |
| Minecraft (Java Edition) | - | wiki: 1 GB for the server program with 1 to 4 players; 2 GB for 5 to 10; "at least 4 GB" for server and operating system together [p 6] | one strong core | worlds grow | yes | Java runtime | proprietary (EULA) |
| Transmission | under 12 MB with a 2 MB cache (forum) [p 40] | 536 MB peak with a 256 MB cache (forum); about 800 MB with 200 torrents (issue) [p 40] | light | small C program | yes | C | GPL-2.0 / GPL-3.0 |
| qBittorrent (nox) | not found | not found | light | C++ + Qt | yes | C++ | GPL-2.0-or-later |
| Frigate (cameras) | - | maker: 4 GB minimum with a detector and few cameras; 8 GB with face or plate recognition; 16 GB recommended [p 7] | needs AVX and AVX2 on x86; hardware video decoding strongly advised [p 7] | grows with cameras and days kept [p 7] | yes [e: images exist; not on the page read] | Python + ffmpeg + detector | MIT [p 60] |

### A5. Four classes

The class says how much memory is left beside routing (see C for what routing uses). A service is put in the lowest class
its ordinary home use fits, with room for its peaks. [e: from the figures above; where only a forum figure exists the
class is a judgement, said so with "?"]

| Fits when this is left | Services |
|---|---|
| **128 MB** | ksmbd; Samba for a few clients; NFS; SFTP; a WebDAV server; rsync daemon; restic rest-server; minidlna (database built elsewhere for big libraries); Mosquitto; Caddy; Headscale?; Navidrome (no transcoding); Vaultwarden; Syncthing for a small folder? |
| **500 MB** | Syncthing for a large folder; Forgejo or Gitea with SQLite; Transmission or qBittorrent with a small cache; Uptime Kuma?; Zigbee2MQTT?; ownCloud Infinite Scale?; Borg or restic as a client for under 1 TB of ordinary files; Kopia server for a small repository? |
| **800 MB** | Nextcloud with one database for a family [e: 512 MB per PHP process recommended, plus MariaDB]; Home Assistant Core with few integrations? (the maker asks 2 GB for the whole OS); Jellyfin or Plex for direct play only, no transcoding? |
| **Needs more than a 1 GB machine** | Immich (4 GB without learning, 6 GB with); PhotoPrism (3 GB); Frigate (4 GB); Paperless-ngx (about 800 MB idle, 1.5 to 2.5 GB in OCR); Minecraft (1 GB for the program alone); Home Assistant OS (2 GB); Jellyfin or Plex with transcoding; restic prune on a TB-size repository |

## B. Ways of keeping a service apart, and what each costs

Terms. A **namespace** gives a process its own view of one thing (files, network, users, process numbers). A **control
group** (cgroup) counts and limits what a group of processes uses (memory, processor, disk, process count). **seccomp**
filters which system calls a process may make. **Landlock** lets a process lock itself out of files and TCP ports. A
**way out** (escape) is a path from inside the wall to the rest of the machine.

### B1. The walls side by side

| Way | What it keeps apart | Its own idle memory | Disk | Kernel must have | Needs systemd | OpenWrt | Raspberry Pi OS | Ubuntu 24.04 arm64 | Known ways out (class: example) |
|---|---|---|---|---|---|---|---|---|---|
| systemd service with sandbox settings | files (read-only system, private /tmp, hidden home), devices, network (none, or a named namespace), address families, IP ranges, system calls, capabilities, memory, processor, tasks | none beyond systemd itself [e: the settings are applied by PID 1 at start] | none | namespaces; cgroup v2; eBPF cgroup hooks for `IPAddressDeny` (without them that setting "has no effect") [p 48]; seccomp | yes | no (procd, not systemd) | yes | yes | shared kernel: any kernel bug; a writable path left open; a setuid helper (blocked by `NoNewPrivileges`, which `DynamicUser` forces on) [p 49] |
| systemd-nspawn / portable services | a whole file tree, users, network | none beyond systemd [e] | the image | as above | yes | no | yes [e: in the `systemd-container` package] | yes [e] | shared kernel |
| Podman, rootless, with quadlets (systemd units made from a small file) | files, users (a user namespace), network, processes | no daemon: per container a small monitor (`conmon`) plus the container [p 53]; no measured figure for conmon found | images: tens to hundreds of MB each [e: typical images] | user namespaces; cgroup v2 with delegation; overlay file system | for quadlets, yes | a `podman` package exists [e: not checked on the OpenWrt site, which refused automated reading] | yes | yes, but Ubuntu 24.04 restricts unprivileged user namespaces through AppArmor and rootless containers may need a profile or a sysctl change [p 51] | shared kernel; runtime bugs (runc, crun); user-namespace kernel bugs |
| Docker | as Podman | daemon: 144 MB RSS for dockerd + containerd with no containers (blog, x86) [p 53]; dockerd 107 MB + containerd 56 MB (gist) [p 53] | as Podman | as Podman | no (but usual) | a package exists [e] | yes | yes | shared kernel; runtime bugs; the daemon socket is root: whoever reaches it owns the machine [e: Docker's own security model] |
| LXC / Incus | a whole system: files, users, network | Incus runs a daemon [e: not measured anywhere I found] | the system image | as Podman | no | LXC packages exist [e] | yes | yes | shared kernel |
| OpenWrt procd jail (`ujail`) | files (only named mounts), capabilities (`cap.keep`), seccomp filter, user; user and cgroup namespaces since 2020 [p 52] | none beyond procd [e] | none | namespaces, seccomp | no (it is OpenWrt's own) | yes (`procd-ujail`, `procd-seccomp`) [p 52] | no | no | shared kernel; a 2021 bug left dnsmasq not running under ujail after a restart [p 52]. Memory limits through it: not found [p 52] |
| bubblewrap | files, namespaces; a building block, not a manager | none (no daemon) [e] | none | user namespaces (or setuid) | no | not found | yes | yes, needs the AppArmor profile `bwrap-userns-restrict` on 24.04 [p 51] | shared kernel |
| gVisor | system calls: a user-space kernel (the "Sentry") answers them, so the host kernel sees fewer | not found [p 54] | tens of MB [e] | seccomp; the default platform (systrap) needs no `/dev/kvm` [p 54] | no | no [e] | arm64 builds exist; arm64 needs 4 KiB pages (the Pi 5's default kernel uses 16 KiB pages [e: Raspberry Pi's 2712 kernel; not checked today]); an open issue reports missing systrap patching on arm64 [p 54] | yes [e] | Sentry bugs; slower system calls |
| Small virtual machine (KVM + Firecracker or Cloud Hypervisor) | everything: its own kernel | Firecracker: at most 5 MiB of overhead per machine with 1 CPU and 128 MiB [p 45]; plus the guest kernel and system inside the machine's memory | guest image | KVM (`/dev/kvm`) | no | no [e] | see below | see below | hypervisor or device-model bugs (rare); side channels |
| WebAssembly (WASI) | memory and calls: the program sees only what the host hands it | runtime-dependent; not found | small | none special | no | no [e] | yes | yes | runtime bugs. Limit: WASI 0.2 servers are HTTP handlers where the host owns the socket; raw sockets and databases are the weak spot; real services (Samba, Jellyfin, Nextcloud) do not run on it today [p 55] |
| Landlock | files and TCP bind/connect, set by the program on itself | none | none | `CONFIG_SECURITY_LANDLOCK` and landlock in the LSM list; ABI 4 adds TCP [p 50] | no | kernel-dependent [e] | kernel-dependent [e] | yes [e: Ubuntu enables it] | kernel bugs; only what the program locks |
| seccomp | system calls | none | none | seccomp | no | yes | yes | yes | allowed calls with kernel bugs |
| User namespaces | maps root inside to an unprivileged user outside | none | none | user namespaces | no | yes [e] | yes | restricted by AppArmor [p 51] | they open kernel code to unprivileged users; Ubuntu restricts them for that reason [p 51] |

**KVM on the target machines.**
- Raspberry Pi 4 and 5: the Pi 4 has a GIC-400 interrupt controller and users report KVM working with a 64-bit kernel
  [p 42]; I found no official page saying today's Raspberry Pi OS kernel ships `/dev/kvm`. Checking `ls -l /dev/kvm` on a
  board is the only sure test [p 42].
- Qualcomm boards: KVM needs the kernel to start at exception level 2 (EL2). Qualcomm's own documentation lists which
  chips start with KVM (IQ-9075, IQ-8275, IQ-615) and which start under Qualcomm's Gunyah hypervisor (QCS6490, QCS5430,
  IQ-X7181, IQ-X5121); on Gunyah chips one flashes a KVM boot file to get `/dev/kvm` [p 43]. On Snapdragon X laptops
  under Ubuntu, Qualcomm keeps EL2 for Gunyah and users boot at EL2 by hand [p 44]. **So virtual machines on the owner's
  board depend on which chip it is and how it boots.**

**systemd sandbox settings that matter most** [p 48, 49; e for the ranking]:
1. `DynamicUser=yes`: a throw-away user; it forces `ProtectSystem=strict`, `ProtectHome=read-only`, `NoNewPrivileges`,
   `RestrictSUIDSGID` and `RemoveIPC` [p 49]. One line gives most of the file wall.
2. `PrivateNetwork=` or `NetworkNamespacePath=`: no network, or a named network namespace wick sets up (its own address,
   its own firewall rules). This is the network wall.
3. `RestrictAddressFamilies=AF_INET AF_INET6 AF_UNIX`, `IPAddressDeny=any` + `IPAddressAllow=` (eBPF) [p 48].
4. `CapabilityBoundingSet=` empty and `SystemCallFilter=@system-service` [p 49].
5. `MemoryMax=`, `MemoryHigh=`, `TasksMax=`, `CPUWeight=` (the resource wall) [p 48].
`systemd-analyze security <unit>` scores a unit's exposure from these settings [e: its man page; not read today].

### B2. Control groups v2 and the reserve

| File | What it does [p 46] |
|---|---|
| `memory.min` | hard protection: memory under it is not reclaimed "under any conditions"; if nothing else can be reclaimed, the OOM killer runs. Effective only up to what every parent also protects; overcommitted protection is shared out by use |
| `memory.low` | best-effort protection: reclaimed only when unprotected groups have nothing left |
| `memory.high` | throttle point: above it the group is slowed and reclaimed hard; it "never invokes the OOM killer" |
| `memory.max` | hard limit: at it, the OOM killer runs inside the group |
| `memory.swap.max` | swap cap for the group |
| `memory.oom.group` | 1 = the whole group is killed together; tasks with `oom_score_adj` -1000 are never killed |
| `cpu.weight` | share of processor time under contention; default 100, range 1 to 10000 |
| `cpu.max` | hard ceiling: `$MAX $PERIOD`, default `max 100000` |
| `io.max` | per-device byte and operation ceilings |
| `io.weight` | share of disk time; default 100, range 1 to 10000 |
| `pids.max` | process ceiling; fork fails with EAGAIN above it |

The kernel's OOM killer picks the process with the highest badness score (memory use, moved by `oom_score_adj`
from -1000 to 1000) [e: kernel behaviour; `OOMScoreAdjust=` range from p 49]. systemd-oomd acts earlier, on pressure
(PSI) or swap use: it kills a whole leaf cgroup (or one with `memory.oom.group`) of units marked
`ManagedOOMMemoryPressure=kill` or `ManagedOOMSwap=kill`; it needs cgroup v2, memory accounting and PSI (Linux 4.20+);
swap is "highly recommended"; 60 % pressure is the suggested limit for `system.slice` [p 47].

**The exact answer: what it takes to guarantee the router N MB and its share of the processor, whatever a hosted
service does.** [e: put together from p 46 to 49]

1. **Limit the guests, do not only protect the router.** Put every hosted service under one slice (say `hosting.slice`)
   with `MemoryMax = total − kernel − N − margin`, `MemoryHigh` a little under it, `MemorySwapMax` small or 0, `TasksMax`,
   and `ManagedOOMMemoryPressure=kill`. This is the only setting that holds regardless of what the kernel itself uses,
   because the kernel's own memory (connection tracking, socket buffers, page tables) is not charged to the router's
   group [e: kernel tables are global, see C].
2. **Protect the router**: put wickd, dnsmasq, hostapd, the helper and the tunnel in `router.slice` with `MemoryMin=N`.
   `memory.min` works only if every parent slice also allows it [p 46]; under `system.slice` that means setting it there
   too, or placing `router.slice` directly under the root.
3. **Keep the router from being chosen by the OOM killer**: `OOMScoreAdjust=-1000` on dnsmasq, hostapd and wickd's
   helper, because `memory.min` does not stop an OOM kill when nothing else is left [p 46].
4. **Processor**: `CPUWeight=1000` (router) against 100 (hosting) gives the router about 90 % under contention; add
   `CPUQuota=` (cpu.max) on hosting for a hard ceiling, which also keeps temperature and latency down [e: arithmetic of
   weights].
5. **Disk**: `IOWeight=` needs a disk scheduler that honours it (BFQ) or the io.cost model [e: not checked today];
   `IOReadBandwidthMax=`/`IOWriteBandwidthMax=` (io.max) work without it. Keep the router's state on a different device
   from hosted data where possible (D).
6. **Check at start**: `memory` must be listed in `/sys/fs/cgroup/cgroup.controllers`. If it is not, none of the memory
   lines above do anything.

**The Raspberry Pi catch.** The Raspberry Pi kernel turns the memory controller off by default ("most users won't use
the cgroup memory support"); `cgroup_enable=memory` on the kernel command line turns it back on [p 41]. Reports in 2025
say a 6.12.34 kernel on a Pi 5 showed no memory controller even with that line [p 41], and a third-party note says the Pi
firmware adds `cgroup_disable=memory` itself so the enable must come later on the line [p 41, unverified]. Ubuntu's
own Raspberry Pi kernel had a bug "kernel does not support memory limit capabilities", fixed by a January 2026 update
[p 41]. **So on a Pi, wick must check for the controller and, if missing, change `cmdline.txt` through a plan with a
reboot.** On OpenWrt, cgroup v2 exists but procd sets no memory limits that I could find [p 52].

## C. Routing itself, sized (question 1)

### C1. What the kernel holds

| Table | Default size | Bytes | 20 devices | 200 devices |
|---|---|---|---|---|
| Connection tracking | buckets = memory / 16384, between 1,024 and 262,144; `nf_conntrack_max` = buckets [p 56]. So 128 MB → 8,192 entries; 512 MB → 32,768; 1 GB → 65,536; 4 GB → 262,144 [e: arithmetic]. Established TCP stays 5 days by default; UDP 30 s, 120 s for streams [p 56] | about 300 to 320 B an entry: 304 B asked, 320 B slab object, measured in 2003 [p 57]; modern size not found, and NAT, accounting and timestamps add to it [p 57]. Hash table: 16 B a bucket on 64-bit [p 57] | 500 to 3,000 entries [e: 20 to 150 connections a device] → about 0.2 to 1 MB | 10,000 to 40,000 [e: same rate x 10, plus busy game and torrent machines] → about 3 to 13 MB; a full 65,536 table is about 21 MB + 1 MB of hash [e] |
| nftables sets | grow with entries | not found per element | wick's address lists: up to 20,000 addresses [c: gatekeeper `most_list_addresses`, from the space study] | same |
| Neighbour table (ARP/NDP) | `gc_thresh1` 128, `gc_thresh2` 512, `gc_thresh3` 1,024 entries [p 65] | a few hundred B an entry [e] | under 100 KB [e] | 200 devices fit under `gc_thresh3`; under 1 MB [e] |
| fq_codel queue | `limit` 10,240 packets, 1,024 flows, `memory_limit` 32 MB per queue [p 63] | only what is queued: near 0 when the line is idle | a few MB at most [e] | a few MB [e] |
| CAKE queue | `memlimit` computed from bandwidth and round-trip time [p 64]; formula not on the page | as above | a few MB [e] | a few MB [e] |
| Wi-Fi drivers and firmware | not found per driver; on many chips the firmware is loaded into the card, not the host [e] | - | - | - |

### C2. The programs wick drives

| Program | Memory | Grows with | Source |
|---|---|---|---|
| dnsmasq | default cache 150 names; `dhcp-lease-max` 1,000; `dns-forward-max` 150 [p 58]. A blocked name costs about 100 to 150 B inside dnsmasq [e: the space study's 100 to 150 MB for 1 M names] | cache size, leases, block list | [p 58], space study |
| hostapd | 1.8 MB and 2 to 3 MB for whole processes (mailing list, 2015) [p 61]; "a couple of kilobytes" a station without internal EAP-TLS (maintainer, 2009) [p 61] | stations | [p 61] |
| wpa_supplicant | not found | - | - |
| NetworkManager | not found | - | - |
| tailscaled | about 82 MB RSS on an OpenWrt router (blog, 2025, VmRSS 84,164 kB) [p 59]; 128 MB routers report OOM under load (issue) [p 59] | peers, traffic | [p 59] |
| WireGuard (kernel) | not found per peer; it is a kernel module with no daemon | peers | - |
| chrony | not found | - | - |
| wickd | 8 to 21 MB idle; tens of MB more with crowds, big lists and kept plans | sessions, lists | space study [m] |

### C3. Totals for routing, and what the rest does

| Home | Kernel tables | Programs (no Tailscale) | With Tailscale | Total [e: sums of C1 and C2] |
|---|---|---|---|---|
| 20 devices | about 1 to 3 MB | dnsmasq 2 to 15 MB (small list), hostapd 3 MB, wickd 10 to 20 MB, others 10 to 20 MB | + about 80 MB | **about 30 to 60 MB**, or **110 to 140 MB** with Tailscale |
| 200 devices | about 5 to 25 MB | dnsmasq about 9 to 13 MB with an 85,000-name list (85,000 x 100 to 150 B = 8.5 to 12.8 MB [e: the space study's bytes a name]), hostapd 3 MB, wickd 10 to 20 MB + 0 to 40 MB of crowd costs, others 10 to 20 MB | + about 80 to 120 MB | **about 40 to 120 MB** (5 + 9 + 3 + 10 + 0 + 10 = 37 up to 25 + 13 + 3 + 20 + 40 + 20 = 121), or **120 to 240 MB** with Tailscale |

The base system is extra: 40 to 60 MB on OpenWrt, 0.5 to 1 GB for Ubuntu [space study, e].

**What an unused megabyte does.** Linux keeps file data it has read in the page cache; that memory shows as used but
is handed back the moment a program asks, so `free` shows it under "available" and not under "free" [p 62]. The kernel's
rule is that "a page of free RAM is wasted RAM" [p 62]. For a router the cache holds the programs, the block lists and
the hosted files that were read lately, so the second read of a film or a backup chunk comes from memory. Left-over
memory is therefore never wasted, and a reserve for routing costs nothing while routing does not need it, as long as it
is a protection (`memory.min`) and not a fence around empty space. Shared memory (tmpfs) counts as cache but cannot be
dropped [p 62].

## D. Storage on small machines

### D1. Media

| Medium | Speed | Wear and failure | Notes |
|---|---|---|---|
| SD card | Pi 5 measured 90.5 MB/s read, 30.8 MB/s sequential write (review) [p 72] | flash blocks wear out after few erase cycles; a card that is logged to all the time may fail in 12 to 18 months (forum estimate) [p 70]. Endurance cards are rated for about 3 to 4 times more full writes (forum, not a spec) [p 70]; SD cards rarely publish a TBW (total bytes written) figure [p 70]. Most-frequent writer found in one study: journald [p 70] | Home Assistant asks for A2 cards [p 2]. Writes to keep off the card: the journal (`Storage=volatile` or a RAM log), databases, caches [p 70] |
| eMMC | not found for target boards | wears like SD, usually better controllers [e] | soldered; cannot be swapped |
| USB stick | not found | weakest flash, no wear reporting [e] | fine for a copy, not for live data [e] |
| USB SSD / HDD (UAS) | UASP gives about 50 % more disk speed than the old BOT mode on a Pi 4; a USB 3 SSD was ten times faster than the fastest card (blog) [p 73]; best USB SSD results about 310 to 335 MB/s sequential (blog table, units not stated) [p 73] | SSDs publish TBW; HDDs have SMART | UAS depends on the bridge chip; the kernel picks UAS by chip ID (ASM1153 named) [p 73] |
| NVMe on a Pi 5 | PCIe Gen 2 x1 officially: about 416 to 452 MB/s read; Gen 3 forced by one setting, not officially supported: 855 to 876 MB/s read (reviews) [p 72] | TBW, SMART | one drive (or a switch HAT) |
| NVMe on arm64 boards | the owner's board has NVMe; lanes and speed not checked | TBW, SMART | - |

**Power.** A Pi 5 gives the USB ports 600 mA in all unless the supply says it can give 5 A, then 1.6 A; a 3 A supply works
"if only lower-power peripherals are attached" [p 71]. A 2.5-inch USB hard disk can need about 1 A when it spins up
[e: common drive data sheets; not read today], so **a Pi 5 on a 3 A supply cannot be counted on to start a bus-powered
hard disk**; an SSD or a disk with its own power is safer. The Pi 4's USB budget: not found on a page I could read.

### D2. File systems

| File system | Good for | Memory | Snapshots / checksums | Notes |
|---|---|---|---|---|
| ext4 | the router's own state; simple data drives | small [e] | no / metadata only | project quotas per folder (prjquota) [e: ext4 and XFS feature; not read today] |
| btrfs | hosted data with snapshots and send/receive | no stated minimum found | yes / yes | quotas per subvolume (qgroups); qgroup accounting "can be expensive" and slows commits as snapshots grow; "simple quotas" avoid that cost with rougher numbers [p 69] |
| f2fs | flash (SD, eMMC) | small [e] | no | made for flash wear patterns [e] |
| XFS | large files, project quotas | small [e] | no / metadata | cannot shrink [e] |
| ZFS | pools with redundancy | ARC cache defaults to the larger of (all memory − 1 GiB) and 5/8 of memory; minimum the larger of 32 MiB and memory / 32 [p 66] | yes / yes | outside the kernel tree; on a 1 GB machine the ARC must be capped by hand [e: from p 66 defaults] |
| exFAT, NTFS | a drive someone plugs in | small | no | kernel drivers exist (exfat, ntfs3) [e: in mainline since 5.7 and 5.15; not checked today]; mount read-only or with care |

### D3. Encryption at rest

| Thing | Number |
|---|---|
| LUKS2 key derivation memory | benchmarked between 64 MiB and 1 GiB; hard limits 32 KiB to 4 GiB; it needs real memory, swap makes it unusable, and it "frequently causes out-of-memory failures" on small machines [p 67]. **On a 128 to 512 MB router, set `--pbkdf-memory` by hand** [e] |
| Raspberry Pi 4 (no AES instructions found) | `cryptsetup benchmark`: aes-xts 256-bit 52.5 MiB/s; Adiantum (xchacha12) 159.7 MiB/s (blog, memory only) [p 68] |
| Raspberry Pi 5 | not found on a page; the Cortex-A76 has the Armv8 crypto extensions [e: Arm core feature, not checked today], so AES should not be the limit |
| fscrypt | per-folder encryption inside ext4 or f2fs; supports Adiantum [e: kernel docs, not read today] |

### D4. Health, power loss, backups

- **SMART over USB**: works only when the USB bridge passes ATA commands through (SAT); some bridges do not. The
  smartmontools page refused automated reading, so I have no list [not found].
- **Spin-down**: `hdparm -S` or a daemon; some USB bridges ignore it [e].
- **Power loss**: ext4 with its journal survives a cut; turning journaling off to save the card makes corruption after
  a cut more likely [p 70]. Safe removal = unmount (and `sync`) before pulling; wick should show "safe to remove".
- **Backups of what is stored**: the 3-2-1 rule (three copies, two kinds of media, one elsewhere) [e: common practice].
  On a router: a btrfs or ZFS snapshot (the local copy, free in space until data changes) plus a copy elsewhere with
  restic, Borg or Kopia.
- **Memory per terabyte backed up** (the client side, which is where the work is):

| Tool | Memory per TB |
|---|---|
| Borg | 0.31 GiB for 1 TiB in 1 Mi files with default chunks; 2.8 GiB with small chunks; formula chunks x 164 B + files x 240 B [p 21] |
| restic | about 1 GB per 7 million blobs, or 1 GB per 5 TB (forum rules); 4 GB for 1.5 TB seen during backup, 9 to 10 GB in prune (forum) [p 20] |
| Kopia | no formula; compression and parallel uploads are the big users [p 22] |

As a **server** (the machine receiving backups), rest-server and Kopia's server keep the index work on the client
[e: design], and Borg keeps the repository index on the server side [p 21].

## E. Meshes, and what each can show to whom

| Mesh | Who runs the coordination | Open source | One service to one person? | Agent memory | Licence |
|---|---|---|---|---|---|
| Tailscale | Tailscale (company) | client yes, coordination server no | yes: ACLs or grants per user and port; **node sharing** gives a person in another tailnet only that machine, and the owner's ACL can limit it to ports (for example 80 and 443 through `autogroup:shared`) [p 79]; **Services** give a service its own name and virtual address, reached through grants (needs v1.86+) [p 80] | about 82 MB RSS on an OpenWrt router (blog) [p 59] | BSD-3-Clause (client) [p 60] |
| Headscale | you (one program on the router or elsewhere) | yes | yes, by ACLs and grants inside the one tailnet [p 82]; it serves "a single Tailscale network" by design [p 35]; sharing with other tailnets is not on its feature list [p 82]; Funnel and Serve are listed with open issues [p 82] | Tailscale's client as above | BSD-3-Clause [p 60] |
| NetBird | NetBird (company) or you (self-hosted management) | yes: client BSD-3, management/signal/relay AGPL-3.0 [p 86] | yes, by its access policies [e: product docs not read] | not found | BSD-3 / AGPL-3.0 [p 86] |
| ZeroTier | ZeroTier (company) or your own controller | core MPL, some parts under non-free source-available terms [p 87] | by flow rules [e: not read] | not found | MPL + non-free parts [p 87] |
| Nebula | you (a certificate authority and "lighthouses") | yes | by certificate groups and firewall rules in each node [e: not read] | not found | MIT [p 60] |
| Plain WireGuard | you | yes | yes: one peer per person, firewall per peer address [e] | kernel module, no daemon | GPL-2.0 (kernel) |
| Yggdrasil | nobody: a global self-arranging network | yes | firewall only; every node is on one shared network [e] | not found | LGPL-3.0 with an exception [p 88] |

Other Tailscale doors: **Serve** shows a local port to the tailnet; **Funnel** shows it to the whole internet, only on
ports 443, 8443 and 10000, TLS only, with bandwidth limits that cannot be changed [p 81]; **app connectors** route named
domains through a node and need a public address, so they do not fit a home router [p 83]; **subnet routers** are not
passed through a share: "Shared machines do not advertise subnets" [p 79]; an **exit node** can be shared [p 79].

**The owner's phrase, "they can connect to this using their own tailscale or their personal mesh". Can several
people, each with their own mesh, reach one router's service at once? Yes, in four ways:**

1. **Tailscale node sharing (best fit for Tailscale users).** The router's node stays in the owner's tailnet and is
   shared to each person; it appears in their own tailnet and only that machine is visible; the owner's ACL limits it to
   the service's port; a reusable link works up to 1,000 times and expires after 30 days unused [p 79]. Limits: the
   person must be an Owner, Admin or IT admin of their tailnet to accept; the receiver must be a user, never a tag: "A
   machine cannot be shared with a tag or accessed by tagged machines on another tailnet" [p 79]. The page does not
   forbid sharing a machine that is itself tagged; its tags are stripped and not shown to the other tailnet [p 79];
   email and machine addresses are shown to both sides [p 79];
   a shared machine is reached by its full name `<host>.<tailnet>.ts.net` [p 79]. One tailscaled, no extra memory.
2. **The router joins each person's mesh.** ZeroTier nodes join several networks at once on Linux [p 84]. WireGuard and
   Nebula can run one interface or instance per mesh [e]. Tailscale cannot: one tailscaled is in one tailnet;
   running a second tailscaled with its own state, socket and port is a community workaround, not supported, and two
   tailnets can hand out the same 100.x address [p 85]. Each extra tailscaled costs about another 80 MB [e: p 59 per
   instance]. Tailscale's own "multiple tailnets" feature is in alpha and needs the same domain and identity provider [p 85].
3. **Invite them into the owner's tailnet or Headscale** as users, with grants per service. Simple, but they join the
   owner's network instead of using their own.
4. **Plain WireGuard peer per person**, made by wick (a QR code). Works for people with no mesh at all.

Funnel is not one of the ways: it opens the service to everyone on the internet [p 81], which decision A86 and the
owner's words ("never the internet unless the owner opens a door") rule out by default.

## F. Add-ons of "the proton kind"

**Reading taken.** I took the lead's reading: a short list of add-ons that wick itself integrates and supports, each
offered only where the hardware can carry it. "Three sizes of home" I read as: **one person** (one user, 3 to 5
devices, one stream); **a family** (4 people, about 15 devices, 2 streams at once); **a house** (20 devices, 4 streams
at once, several backups a night). The second reading (wick as a client of outside services) is at the end.

### F1. Personal VPN (WireGuard, or Tailscale on top of it)

WireGuard throughput from the OpenWrt community's comparison (one test method, run inside one machine, mixed kernel
versions) [p 74]:

| Chip | Board | WireGuard |
|---|---|---|
| BCM2712 (4x A76, 2.4 GHz) | Raspberry Pi 5 | 2.6 Gbit/s (development kernel 6.1.77) |
| BCM2711 (4x A72, 1.5 GHz) | Raspberry Pi 4 | 881 Mbit/s (64-bit), 892 Mbit/s (32-bit) |
| MT7988A | Banana Pi BPI-R4 | 1.22 Gbit/s |
| MT7986AV | GL-MT6000 | 807 Mbit/s |
| MT7986B | TP-Link AX80 | 659 Mbit/s |
| MT7981 | OpenWrt One | 372 Mbit/s |
| MT7621 | various | about 100 to 120 Mbit/s (forum) |
| IPQ807x (DL-WRX36 class) | - | not found |

A Pi 4's plain Ethernet was 939 Mbit/s in iperf3, so WireGuard on a Pi 4 nearly fills its gigabit port [p 74].

| Home | Needs | Fits on |
|---|---|---|
| one person | 1 to 3 peers; speed capped by the home's upload, often 20 to 100 Mbit/s [e] | every class; memory: a kernel module; Tailscale adds about 80 MB |
| family | 5 to 10 peers | every class with WireGuard; Tailscale from 512 MB up |
| house | 20 peers, several at once at full upload | MT7621 is the limit near 100 Mbit/s; MT798x, Pi 4 and up carry a gigabit upload |

### F2. Streaming server

- **Direct play** (the player can decode the file): the server only reads the disk and sends bytes. A 4K film at 80 to
  100 Mbit/s is about 10 to 12 MB/s [e: arithmetic], so four streams are under 50 MB/s, inside a USB disk's speed
  [p 73]. Memory: minidlna 10 to 25 MB, Navidrome 30 to 50 MB [p 24, 25]; Jellyfin's maker asks for 4 to 8 GB [p 4].
- **Transcoding** (the server re-encodes): Plex asks a PassMark score of 2000 for one 1080p 10 Mbit/s H.264 transcode
  [p 27]; the 4K figure was on a page that refused automated reading [not found]. A Pi 5 encodes 1080p30 H.264 in
  software in real time at about 60 % of its processor [p 76]: **one 1080p transcode at most, none at 4K** [e: from p 76].

| Board | Video hardware | State under Linux |
|---|---|---|
| Raspberry Pi 4 | HEVC decode up to 4K60; H.264 decode 1080p60 and encode 1080p30 [p 77, secondary sources] | Jellyfin had OpenMAX through 10.8, partial V4L2 in 10.9, and now advises against hosting on any Pi [p 75] |
| Raspberry Pi 5 | HEVC 4Kp60 decode only; no H.264 encoder [p 76, 77] | Jellyfin calls further work "impractical" [p 75] |
| Qualcomm arm64 (QCS6490 and newer) | H.264/H.265/VP9 decode, H.264/H.265 encode in the "Iris" block [p 78] | a mainline V4L2 driver ("iris"); QCS6490 moved onto it in patches from October 2025; encoder tested with v4l2 tools on QCS6490 in December 2025 [p 78]. Whether ffmpeg and Jellyfin use it on QCS6490: not found |

| Home | Needs | Fits on |
|---|---|---|
| one person | 1 stream, direct play | any machine with a disk and 128 MB free (minidlna, Navidrome) |
| family | 2 streams; one may need a transcode | direct play anywhere with USB; one 1080p transcode needs a Pi 5 class processor, or Qualcomm hardware if the driver path works |
| house | 4 streams, some 4K, some transcodes | direct play only on Pi-class boards; 4K transcodes need x86 with Quick Sync or a board with working encoders [p 4, 75] |

### F3. Backup server

| Path | Throughput |
|---|---|
| Gigabit Ethernet | about 110 to 118 MB/s at most [e: 1 Gbit/s less overhead] |
| WireGuard on a Pi 4 | 881 Mbit/s ≈ 110 MB/s [p 74] |
| USB 3 SSD on a Pi 4 | about 300 MB/s sequential (blog table) [p 73] |
| NVMe on a Pi 5 | 416 to 452 MB/s (Gen 2), 855 to 876 MB/s (Gen 3, unofficial) [p 72] |
| SD card | 30.8 MB/s write [p 72]: not a backup target |

So the network, not the disk, is the limit from USB 3 up [e]. Memory per terabyte kept, on the server: restic
rest-server and Kopia's server keep the index on the client [e: design]; Borg's repository index sits on the server at
40 B a chunk, about 20 MiB per TiB with default 2 MiB chunks [p 21 formula, arithmetic].

| Home | Needs | Fits on |
|---|---|---|
| one person | 0.5 to 2 TB, one laptop, Time Machine or restic | Samba with `vfs_fruit`, or rest-server; any class with a USB disk; 128 MB |
| family | 2 to 6 TB, 4 to 6 machines | as above; memory small on the server side |
| house | 6 to 20 TB, nightly from many machines, a second copy elsewhere | disks with their own power; the second copy needs a client (restic or Borg) on the router: about 0.3 GiB per TiB (Borg) [p 21] |

### F4. Add-on by hardware class

Classes are the space study's five. [e: from F1 to F3, A and C]

| Add-on | 16 MB flash, 128 MB (Archer C7) | 128 MB flash, 512 MB (R7800) | 1 GB (DL-WRX36) | Raspberry Pi 4 / 5 | The owner's board |
|---|---|---|---|---|---|
| Personal VPN, WireGuard | fits with limits (MIPS: well under 100 Mbit/s [e: slower than MT7621]) | fits with limits (ARMv7: speed not found) | fits (speed not found for IPQ807x) | fits (Pi 4 about 880 Mbit/s, Pi 5 more) [p 74] | fits |
| Personal VPN, Tailscale | does not fit (10.4 MB package in 16 MB flash; 80 MB of memory) | fits with limits (80 MB of 400 free) | fits | fits | fits |
| Streaming, direct play (minidlna, Navidrome) | fits with limits (no USB 3; database built elsewhere) [p 24] | fits with limits (USB 2/3 on the board; small libraries) | fits | fits | fits |
| Streaming, Jellyfin or Plex | does not fit (memory) | does not fit (maker asks 4 GB) [p 4] | does not fit (maker asks 4 GB) | fits with limits (4 to 8 GB models; direct play; at most one 1080p software transcode on a Pi 5) [p 4, 75, 76] | fits with limits (transcoding only if the Iris driver path works) |
| Backup server (Samba Time Machine, rest-server) | fits with limits (USB 2, slow; few clients) | fits with limits (one disk) | fits | fits (powered disk or NVMe on Pi 5) | fits |
| Backup with a second copy elsewhere (client on the router) | does not fit (memory) | fits with limits (under 1 TB) | fits with limits (1 to 2 TB) [p 21] | fits | fits |

### F5. The second reading: wick as a client of outside services

- **A commercial VPN as the way out**: the provider hands a WireGuard configuration; wick's tunnel job sets it as the
  default route for some or all devices. Cost: the kernel module, no daemon; speed as F1 [e].
- **A cloud drive as the second copy of a backup**: restic, Borg or Kopia on the router push encrypted chunks to it;
  cost is the client memory in D4 and the upload speed [e].

## What I could not find out

- A measured idle and in-use memory figure from the maker for most services: Samba, ksmbd, NFS, WebDAV servers, SFTP,
  rest-server, rsync, Jellyfin, Home Assistant Core, Zigbee2MQTT, AdGuard Home, Uptime Kuma, Caddy, Headscale, ownCloud
  Infinite Scale, Forgejo, qBittorrent, Plex. Most numbers above are forum or blog measurements, with unknown method.
- The memory of conmon (Podman), the Incus daemon, gVisor's Sentry, a WASI runtime, NetBird, ZeroTier and Nebula agents,
  NetworkManager, wpa_supplicant, chrony, a WireGuard peer.
- The size of one connection-tracking entry on a current kernel (only a 2003 figure, 304 to 320 B). One `slabinfo`
  reading on the board would settle it.
- Whether today's Raspberry Pi OS kernel ships `/dev/kvm`, and whether the 6.12 memory-controller report on the Pi 5 is
  fixed. Whether the Pi 5 default kernel's 16 KiB pages rule out gVisor (gVisor needs 4 KiB) was not checked today.
- Which Qualcomm chip the owner's board is, so whether it boots with KVM or Gunyah; and whether ffmpeg or Jellyfin can use
  the Iris video driver on it.
- The Pi 4's total USB current; the Pi 5's AES-XTS speed; WireGuard throughput on IPQ807x and on ARMv7 router chips.
- Plex's 4K transcode figure and its RAM page (the site refused automated reading); the OpenWrt wiki and smartmontools
  pages (both behind a bot wall), so procd jail options and the USB bridge list come from mailing lists and forums.
- Whether `IOWeight=` works on the target kernels without BFQ.
- Whether Tailscale Services can be shared to another tailnet, and whether Funnel or Serve work on a shared machine.
- No web page I read told me to do anything; nothing was acted on from page text.

## Sources

All read 2026-12-01. "Search" means the figure came from a search result's summary of that page; I did not open the
page itself.

1. Immich requirements, https://docs.immich.app/install/requirements/
2. Home Assistant on Raspberry Pi, https://www.home-assistant.io/installation/raspberrypi
3. Nextcloud system requirements, https://docs.nextcloud.com/server/latest/admin_manual/installation/system_requirements.html
4. Jellyfin hardware selection, https://jellyfin.org/docs/general/administration/hardware-selection/
5. PhotoPrism getting started, https://docs.photoprism.app/getting-started/
6. Minecraft wiki, server requirements, https://minecraft.wiki/w/Server/Requirements
7. Frigate planning, https://docs.frigate.video/frigate/planning_setup/
13. Samba mailing lists: https://lists.samba.org/archive/samba/2020-March/229060.html, https://lists.samba.org/archive/samba-technical/2005-January/039197.html, https://lists.samba.org/pipermail/samba-technical/2016-February/111941.html (search)
14. Samba bug 15261, https://bugzilla.samba.org/show_bug.cgi?id=15261 (search)
15. ksmbd status, SambaXP 2024 slides, https://sambaxp.org/fileadmin/user_upload/sambaxp2024-Slides/sxp24-Jeon-ksmbd_status.pdf (search)
16. OpenWrt forum, ksmbd threads, https://forum.openwrt.org/t/ksmbd-samba3-4-alternative-ex-cifsd-smbd-package-support-thread/51695 and https://forum.openwrt.org/t/how-to-minimize-risk-of-ksmbd-usage-causing-out-of-memory-oom-on-device-with-only-64mb-ram/223942 (search)
17. Kernel docs, ksmbd, https://docs.kernel.org/filesystems/smb/ksmbd.html (search)
18. Syncthing forum, https://forum.syncthing.net/t/excessive-ram-usage/11650 and related threads (search)
19. Syncthing tuning, https://docs.syncthing.net/users/tuning.html (search)
20. restic forum, https://forum.restic.net/t/memory-usage-oom-etc-on-a-big-repository/8758 and related threads (search)
21. Borg data structures, memory usage, https://borgbackup.readthedocs.io/en/stable/internals/data-structures.html
22. Kopia FAQ and forum, https://kopia.io/docs/faqs/, https://kopia.discourse.group/t/kopia-server-taking-too-much-ram-swapping/1251 (search)
23. vfs_fruit manual, https://www.samba.org/samba/docs/man/manpages/vfs_fruit.8.html; https://lists.samba.org/archive/samba/2020-February/228398.html; https://lists.samba.org/archive/samba/2025-November/252421.html (search)
24. MiniDLNA: https://raspberry.tips/?p=9755 (blog), OpenWrt forum https://forum.openwrt.org/t/dlna-media-server-buffering-lots-of-memory/32622 (search)
25. Navidrome overview, https://www.navidrome.org/docs/overview/; blog comparison https://dev.to/selfhostingsh/navidrome-vs-airsonic-which-music-server-3lch (search)
26. Navidrome installation, https://www.navidrome.org/docs/installation/
27. Plex support, CPU guide https://support.plex.tv/articles/201774043-what-kind-of-cpu-do-i-need-for-my-server/ and requirements https://support.plex.tv/articles/200375666-plex-media-server-requirements/ (search; both refused automated reading)
28. Home Assistant community, https://community.home-assistant.io/t/minimum-ram-requirement-1gb-is-not-enough/1003104 and https://community.home-assistant.io/t/haos-on-raspberry-pi-swap-repeatedly-spikes-to-100-core-accumulates-tasks-coroutines-host-briefly-unreachable/1010498 (search)
29. Mosquitto: https://www.eclipse.org/proposals/technology.mosquitto, https://developer.espressif.com/blog/2025/05/esp-idf-mosquitto-port/, https://www.eclipse.org/lists/mosquitto-dev/msg01420.html (search)
30. Zigbee2MQTT Linux install, https://www.zigbee2mqtt.io/guide/installation/01_linux.html
31. AdGuard Home getting started, https://github.com/AdguardTeam/AdGuardHome/wiki/Getting-Started
32. Pi-hole prerequisites, https://docs.pi-hole.net/main/prerequisites/
33. Pi-hole licence, https://github.com/pi-hole/pi-hole/blob/master/LICENSE
34. Uptime Kuma: https://shop.zimaspace.com/pages/uptime-kuma-hardware-requirements, https://uptimekuma.org/, https://dev.to/royce_fabbd83cb268312e928/self-hosting-guide-deploy-uptime-kuma-for-monitoring-57m7 (search)
35. Headscale, https://headscale.net/stable/
36. ownCloud Infinite Scale general info, https://doc.owncloud.com/ocis/9.0/admin/deployment/general/general-info.html
37. Vaultwarden: https://www.ssdnodes.com/learn/vaultwarden-vs-bitwarden-self-hosted, https://dev.to/selfhostingsh/bitwarden-vs-vaultwarden-which-to-self-host-3ikn, https://forum.cloudron.io/topic/8671/1gb-of-ram-min/5 (search)
38. Forgejo/Gitea: https://dev.to/selfhostingsh/forgejo-vs-gitlab-ce-8a1, https://www.ssdnodes.com/learn/self-hosted-git-server-options (search)
39. Paperless-ngx: https://raspberry.tips/en/raspberrypi-einsteiger/raspberry-pi-paperless-ngx-setup, https://valebyte.com/en/blog/paperless-ngx-hardware-requirements-for-documents-and-ocr/ (search); the maker's setup page refused automated reading
40. Transmission: https://www.github.com/transmission/transmission/issues/313, https://forum.transmissionbt.com/viewtopic.php?p=63247 (search)
41. Raspberry Pi memory cgroup: https://github.com/raspberrypi/linux/issues/6980, https://archlinuxarm.org/forum/viewtopic.php?p=73115, https://github.com/home-assistant/operating-system/pull/3772, https://lists.snapcraft.io/archives/kernel-team/2026-January/165288.html, https://cdn.jsdelivr.net/npm/signalk-container@1.20.5/doc/cgroup-memory-on-raspberry-pi-os.md (search)
42. KVM on Raspberry Pi: https://linuxhint.com/kvm_virtualization_raspberry_pi4/, https://github.com/firecracker-microvm/firecracker/issues/1196, https://bugs.launchpad.net/ubuntu/+source/linux-raspi2/+bug/1783961 (search)
43. Qualcomm, enable virtualization, https://dragonwingdocs.qualcomm.com/System/Kernel/enable-virtualization
44. Ubuntu on Snapdragon X Elite, https://discourse.ubuntu.com/t/ubuntu-concept-snapdragon-x-elite/48800 (search)
45. Firecracker specification, https://github.com/firecracker-microvm/firecracker/blob/main/SPECIFICATION.md
46. Kernel docs, cgroup v2, https://docs.kernel.org/admin-guide/cgroup-v2.html
47. systemd-oomd, https://www.freedesktop.org/software/systemd/man/latest/systemd-oomd.service.html
48. systemd.resource-control, https://www.freedesktop.org/software/systemd/man/latest/systemd.resource-control.html
49. systemd.exec, https://www.freedesktop.org/software/systemd/man/latest/systemd.exec.html
50. Kernel docs, Landlock, https://docs.kernel.org/userspace-api/landlock.html
51. Ubuntu user namespace restriction: https://discourse.ubuntu.com/t/understanding-apparmor-user-namespace-restriction/58007, https://github.com/microsoft/vscode/issues/316046, https://discuss.linuxcontainers.org/t/error-with-rootless-podman/24250 (search)
52. procd jail: https://lists.openwrt.org/pipermail/openwrt-devel/2015-March/006165.html, https://lists.openwrt.org/pipermail/openwrt-devel/2020-March/028036.html, https://forum.openwrt.org/t/using-seccomp-and-ujail/15299, https://lists.openwrt.org/pipermail/openwrt-bugs/2021-October/003356.html (search)
53. Docker and Podman memory: https://botmonster.com/self-hosting/podman-vs-docker-for-self-hosting-measured-on-my-machine/, https://gist.github.com/danielrosehill/4d3f3fc4e52ebaea6e7e5e5bf4308689 (search)
54. gVisor platforms, https://gvisor.dev/docs/architecture_guide/platforms; arm64 compatibility https://gvisor.dev/docs/user_guide/compatibility/linux/arm64/ (search)
55. WASI: https://wasi.dev/releases, https://blog.codercops.com/blog/wasi-0-3-native-async-io-webassembly-2026 (search)
56. Kernel docs, nf_conntrack sysctl, https://docs.kernel.org/networking/nf_conntrack-sysctl.html
57. Conntrack entry size, 2003, https://lore.kernel.org/all/1058563690.26030.23.camel@tux.rsn.bth.se/ (search)
58. dnsmasq manual, https://thekelleys.org.uk/dnsmasq/docs/dnsmasq-man.html
59. tailscaled on OpenWrt: https://heuristicandrew.blogspot.com/2025/10, https://forum.openwrt.org/t/tailscale-using-130-of-memory/233649 (search)
60. GitHub repository licence fields (API `repos/<owner>/<name>`), and licence files: https://github.com/netbirdio/netbird/blob/main/LICENSE, https://github.com/zerotier/ZeroTierOne/blob/dev/LICENSE.txt, https://github.com/yggdrasil-network/yggdrasil-go/blob/develop/LICENSE
61. hostapd lists: https://lists.infradead.org/pipermail/hostap/2009-March/019499.html, https://lists.infradead.org/pipermail/ath10k/2015-May/005281.html (search)
62. Page cache: https://linuxatemyram.com/, https://linux-mm.org/Low_On_Memory, https://wiki.gentoo.org/wiki/Knowledge_Base:All_available_memory_is_being_used (search)
63. tc-fq_codel manual, https://man7.org/linux/man-pages/man8/tc-fq_codel.8.html
64. tc-cake manual, https://man7.org/linux/man-pages/man8/tc-cake.8.html
65. Kernel docs, ip-sysctl, https://docs.kernel.org/networking/ip-sysctl.html
66. OpenZFS zfs(4), https://openzfs.github.io/openzfs-docs/man/master/4/zfs.4.html
67. cryptsetup-luksFormat manual, https://man7.org/linux/man-pages/man8/cryptsetup-luksFormat.8.html
68. Pi 4 Adiantum benchmark, https://changelog.complete.org/archives/10868-performant-full-disk-encryption-on-a-rasberry-pi-foiled-by-uarts (search)
69. btrfs qgroups, https://btrfs.readthedocs.io/en/latest/Qgroups.html
70. SD wear: https://www.dzombak.com/blog/2024/04/pi-reliability-reduce-writes-to-your-sd-card/, https://www.thethingsnetwork.org/forum/t/how-can-microsd-flash-memory-wear-be-minimized/15896, https://community.home-assistant.io/t/log-files-against-the-sd-card/444075 (search)
71. Raspberry Pi white paper, USB power delivery on Pi 5, https://pip-assets.raspberrypi.com/categories/685-app-notes-guides-whitepapers/documents/RP-009856-WP-1-USB%20Power%20delivery%20on%20Raspberry%20Pi%205.pdf (search)
72. Pi 5 NVMe: https://magazine.raspberrypi.com/articles/nvme-base-review, https://www.tomshardware.com/raspberry-pi/pimoroni-nvme-base-for-raspberry-pi-5-review, https://forum.digikey.com/t/raspberry-pi-5-vs-other-models-tf-card-read-write-speed-test/53496 (search)
73. USB storage on Pi 4: https://www.jeffgeerling.com/blog/2020/uasp-makes-raspberry-pi-4-disk-io-50-faster (search), https://www.jeffgeerling.com/blog/2020/fastest-usb-storage-options-raspberry-pi/
74. OpenWrt forum, "A Wireguard comparison DB", https://forum.openwrt.org/t/a-wireguard-comparison-db/187586 (search)
75. Jellyfin hardware acceleration, https://jellyfin.org/docs/general/post-install/transcoding/hardware-acceleration (search)
76. Raspberry Pi white paper, H.264 encoding on Pi 5, https://pip-assets.raspberrypi.com/categories/685-app-notes-guides-whitepapers/documents/RP-010033-WP-1-H.264%20encoding%20performance%20on%20Raspberry%20Pi%205_series%20computers.pdf (search)
77. Pi video blocks: https://en.wikipedia.org/wiki/Raspberry_Pi_4, https://community.element14.com/products/raspberry-pi/f/raspberry-pi-5-faq/53739/does-the-raspberry-pi-5-support-h265-decoding-or-vc1-decoding, https://cdn.sparkfun.com/assets/9/9/0/d/e/raspberry-pi-5-product-brief.pdf (search)
78. Qualcomm Iris driver: https://lkml.iu.edu/2510.3/10604.html, https://lkml.iu.edu/2512.3/03587.html, https://www.cnx-software.com/2023/08/01/qualcomm-iris-video-decoder-encoder-gets-open-source-linux-v4l2-driver/ (search)
79. Tailscale, sharing, https://tailscale.com/kb/1084/sharing
80. Tailscale Services, https://tailscale.com/kb/1552/tailscale-services
81. Tailscale Funnel, https://tailscale.com/kb/1223/funnel
82. Headscale features, https://headscale.net/stable/about/features/
83. Tailscale app connectors, https://tailscale.com/kb/1281/app-connectors
84. ZeroTier multiple networks: https://docs.zerotier.com/start/, https://discuss.zerotier.com/t/joining-two-zerotier-networks/14692 (search)
85. Several tailnets: https://gist.github.com/dsnet/b0a602b15651e9502b9d8c5601053bb9, https://tailscale.com/docs/features/multiple-tailnets, https://github.com/tailscale/tailscale/issues/183 (search)
86. NetBird licence, https://github.com/netbirdio/netbird/blob/main/LICENSE
87. ZeroTier licence, https://github.com/zerotier/ZeroTierOne/blob/dev/LICENSE.txt
88. Yggdrasil licence, https://github.com/yggdrasil-network/yggdrasil-go/blob/develop/LICENSE

Also used: `docs/research/space.md` (this repository) for wickd's own memory, the base systems, dnsmasq's cost per
blocked name, Tailscale's package size and the five hardware classes.
