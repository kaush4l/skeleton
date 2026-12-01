# Hosting study: what is left when a machine only routes, and how a router can hold storage and host personal services

> Made on 2026-12-01 for the owner, who asked: "What can we do with the memory we have if all we are doing is
> routing? ... how can we separate out the security? The local servers should be possible to hold or host
> personal servers or services ... they can connect to this using their own tailscale or their personal mesh.
> We also want to include a study on that." And later the same day: "So, we can use the proton kind. For a
> personal VPN, backup server, streaming server or other services. Based on hardware, these can addon the best
> value as they add direct integration and support." The fifteen choices at the end are the owner's.

This is the design part of the study (decision A164). Two research parts stand beside it and the lead commits
them as `docs/research/hosting-field.md` (what other routers and home servers do, what went wrong) and
`docs/research/hosting-load.md` (what services, walls, routing and storage cost). The design a builder follows
is [the architect's third record](../judging/swarm-architect-3.md).

Code read at `c847705` (branch `dev/firmware`). Nothing was built, run or measured for this page, and nothing
touched a board.

Labels: **[m]** measured (how is said), **[c]** from wick's code (file and name), **[p]** published (the page;
`field n` and `load n` are the numbered sources of the two research parts, read on 2026-12-01; a page I read
myself is given by its address), **[e]** estimated (why is said). "Space" is [the space study](space.md).

**The reading I took of "the proton kind".** A short list of personal **add-ons** that wick itself supports
(a personal VPN, a backup server, a streaming server, a file share, others later). Each is a full part of
wick: its page, its plan with keep or undo, its health, its backups, its rows in the state view, its updates.
Each is offered only where this machine can carry it, and the page says why when it cannot. Under the add-ons
lies one general base for hosting anything else. The second reading, wick as a *client* of outside services of
that kind, is covered briefly in its own section. Choice H1 lets the owner correct this.

## Verdict

1. **Routing alone is small.** A home of 20 devices takes about 30 to 60 MB and a home of 200 about 40 to 120 MB with a block list of 85,000 names; Tailscale adds about 80 to 120 MB [e: load C3, sums of published figures]. The base system comes on top: 40 to 60 MB on OpenWrt, 0.5 to 1 GB on Ubuntu [e: space]. So a 1 GB router has about 820 to 950 MB left in a quiet home, and the owner's board has about 13 GB left [e: table below].
2. **The left-over is good for four things, in this order:** headroom and file cache (free), bigger caps (the roomy profile), insight into traffic, and hosting. Only hosting changes what the machine is, so only hosting needs walls.
3. **One kind of room for everything hosted.** A room is a systemd service with its own user, its own files, its own network address and its own caps. It costs no memory of its own and no package on Ubuntu or Raspberry Pi OS [e: load B1: systemd itself applies the settings; the settings are p: load 48, 49]. Images (for services that only come as one) run in the same room made by Podman, which has no daemon and is 40.7 MB installed [p: packages.ubuntu.com/noble/podman]. Docker is not used: its daemon idles at 110 to 160 MB [p: load 53, a blog and a gist] and its published ports skip the host's firewall rules by its own maker's words [p: field 44].
4. **The root helper holds the walls, not wickd.** The helper refuses to write a room's unit unless every wall line is in it, so a wickd that was taken over still cannot start anything outside a room, as root, or with a view of wick's own files [c: server/src/helper_content.rs `unit_problem` does this today for one kind of unit].
5. **The reserve is a cap on the rooms, not a promise to the router.** All rooms sit in one group with a hard memory cap, a task cap and a tenth of the processor weight; a protection alone does not hold, because the kernel's own tables are charged to no group [p: load 46]. On a Raspberry Pi no memory cap works until the kernel's memory controller is turned on [p: load 41]; wick must look for it and refuse to host until it is there.
6. **Stored data never shares a file system with the router's own state.** The store is always its own file system: a drive, or a fixed-size image file on the system drive. Nothing of the base system waits for it at boot, so a missing or dying drive cannot stop routing. Stores that wick prepares are btrfs (for kept moments a client cannot delete) and encrypted.
7. **Nothing hosted is reachable until the owner says who.** Reach is per service and per device over the owner's mesh. Hosting never opens a door from the internet: its firewall tables can only let traffic in to a room, and never from an uplink (A86).
8. **What fits:** the personal VPN on every class; a backup target, a file share and direct-play streaming wherever a drive and about 128 MB are left; Jellyfin and photo libraries only on 4 to 8 GB machines; transcoding on no Raspberry Pi [p: load 4, 75, 76; e: load A5, F4].
9. **A flashed OpenWrt router cannot have rooms today.** Rooms need systemd, and OpenWrt has procd [c: server/src/install.rs needs `/run/systemd/system`]. Such a router gets the personal VPN and known servers now, and hosted add-ons only when a procd way of the room is written (open question O29).
10. **Cost to a router that hosts nothing:** about 1.0 to 1.4 MB of the 12,000,000-byte program [e: the sum of the record's size guesses, its section 8], under 0.1 MB of idle memory [e: record section 4], and no process, table, link or unit on the machine until the first add-on is turned on.

## What I covered

| Thing | Count |
|---|---|
| Documents of the repository read | 14 (README, GLOSSARY, architecture A1 to A163 and the Open table, both earlier architect records, the space study, features section 13 and row 7.33, parity's hosting section and 1.28, the standard's threat model and section A, the job-writing guide's outline, the install record, the Raspberry Pi board page, the board's rules, the study's brief) |
| Code files read | 18 (the hosting job and its way, `core/src/declare.rs`, the root helper and its content checks, the Linux machine's time limit, the registry, the installer's facts, two units and the two guard files, the firewall marks, the guard's sessions, the software job's missing-programs card, and parts of the tunnel's Tailscale way, the backup job and `core/src/job.rs`) |
| Research parts read whole | 2 (field: 398 lines, 65 sources; load: 555 lines, 88 sources) |
| Public pages read by me | 20 (Tailscale: sharing (twice, the second time for every sentence about tags), Services, Serve; RFC 6265; systemd: exec, resource-control, service, analyze; Podman's Quadlet manual; 9 Ubuntu noble package pages; 2 Debian package searches) |
| Needs mapped to a way | 14 |
| Threats, walls, "can never" lines | 6, 10, 14 |
| Choices for the owner | 15 |
| Numbers measured by me | 0 |

## Routing only: what the memory and storage are used for, and what is left

### Memory, by purpose

| Purpose | A home of 20 devices | A home of 200 devices | Grows with | Source |
|---|---|---|---|---|
| The kernel's tables: tracked connections, neighbours, queues | 1 to 3 MB | 5 to 25 MB | connections. The table holds as many entries as memory / 16384 allows, from 1,024 to 262,144, so 65,536 on a 1 GB machine; a full table of that size is about 21 MB at about 320 B an entry | [p: load 56, docs.kernel.org nf_conntrack-sysctl]; entry size [p: load 57, a 2003 figure; today's size not found]; totals [e: load C1] |
| dnsmasq (names and addresses) | 2 to 15 MB with a small block list | about 9 to 13 MB with 85,000 blocked names, the small profile's most; 100 to 150 MB with 1,000,000, the roomy profile's most | blocked names | [e: load C3 and space, 100 to 150 B a name]; [p: load 58 for its defaults] |
| hostapd (the Wi-Fi) | about 3 MB | about 3 MB | joined devices, a few KB each | [p: load 61, mailing lists of 2009 and 2015] |
| NetworkManager, wpa_supplicant, chrony, avahi | 10 to 20 MB together | the same | little | [e: load C3; no maker's figure found] |
| wickd and its helper | 10 to 20 MB idle; 48 MB at the worst moment (small profile), 320 MB (roomy) | 10 to 20 MB, and up to 40 MB more under a crowd | logins, plans, connections, lists | [m: space, macOS]; the crowd [e: load C3]; budgets [p: space Q2, architect's second record 2.3] |
| Tailscale, when it runs | about 80 MB | 80 to 120 MB | other devices, traffic | [p: load 59, one blog measurement on an OpenWrt router, VmRSS 84,164 kB] |
| **Routing in all** | **30 to 60 MB** (110 to 140 with Tailscale) | **40 to 120 MB** with 85,000 blocked names (120 to 240 with Tailscale) | | [e: load C3] |
| The base system under it | 40 to 60 MB on OpenWrt; 0.5 to 1 GB on Ubuntu | the same | | [e: space] |

The 200-device total is the small profile's: a block list of 85,000 names, and wickd with its crowd. In the
roomy profile the list may hold up to 1,000,000 names, which costs dnsmasq 100 to 150 MB, and wickd's worst
moment may be 320 MB [e: space]. That makes the roomy worst case of the table further down: about 640 MB with
Tailscale [e: 25 + 150 + 3 + 320 + 20 + 120].

### Storage, by purpose (from the space study)

| Purpose | Small profile | Roomy profile | Source |
|---|---|---|---|
| The program | 8.2 MB today, 12,000,000 B at most; about 39 % of that under xz | the same | [p: the study's brief; A153]; [m: space, xz] |
| The programs wick drives | 1.8 MB on OpenWrt, 18 MB on Ubuntu; Tailscale 10.4 MB more as a package | the same | [p: space] |
| Settings | 5.5 KB at first start, 300 to 500 KB with every list full | the same | [m], [e: space] |
| Journal | 5 MiB | 144 MiB | [c], [p: space Q4] |
| Block lists and the built hosts file | about 4 MB at 85,000 names | about 47 MB at 1,000,000 | [c: space] |
| Backups of the settings | 20 MiB at the bound, under 100 KB in practice | 100 MiB at the bound | [c], [e: space] |
| Histories | under 2 MB | about 19 MB with 30 days of monitor history | [e: space] |
| **wick's own, at the caps** | **about 40 MB** beside the base and the driven programs | **about 330 MB** | [e: sum of the rows above it but the second] |

### What is left, per hardware class

"Quiet" is a home of 20 devices with no Tailscale and wick idle. "Worst" is a home of 200 devices with
Tailscale, each at the top of its range. In the small profile that is about 240 MB of routing, with a block
list of 85,000 names. In the roomy profile it is about 640 MB, with a block list of 1,000,000 names and wickd at
its roomy worst moment. Every cell is an estimate: memory, less the base at its top, less routing [e: rows
above].

| Class | Memory | Left, quiet | Left, worst | Storage left for anything but routing |
|---|---|---|---|---|
| 16 MB flash, 128 MB (Archer C7 v5) | 128 MB | 8 to 58 MB | none | about 3 MB of flash [e: space] |
| 128 MB flash, 512 MB (R7800) | 512 MB | 390 to 440 MB | about 210 MB (small profile; the roomy worst case does not fit) | about 100 MB of flash [e: space]; a USB disk if the owner adds one |
| 256 MB+ flash, 1 GB (DL-WRX36) | 1,024 MB | 900 to 950 MB; 820 to 870 MB with Tailscale | about 720 MB (small), about 330 MB (roomy) | about 200 MB of flash [e: space]; a USB disk |
| Raspberry Pi 4 or 5, 2 GB | 2,048 MB | 1.0 to 1.5 GB | about 0.8 GB (small), 0.4 GB (roomy) | gigabytes of card; a USB SSD; NVMe on a Pi 5 |
| Raspberry Pi 4 or 5, 4 GB | 4,096 MB | 3.0 to 3.5 GB | about 2.5 GB (roomy) | the same |
| Raspberry Pi 5, 8 GB | 8,192 MB | 7.1 to 7.7 GB | about 6.6 GB (roomy) | the same |
| The owner's board | about 15 GB [p: the architect's second record, MS-8, from the recorded board] | about 13.9 GB | about 13.4 GB (roomy) | an NVMe drive with gigabytes free |

A Pi with 1 GB has between nothing and 0.5 GB left, because the base system takes most of it [e: space].

### What the left-over is good for

| Use | What it takes | What it buys | Where it is designed |
|---|---|---|---|
| **Nothing: headroom and file cache** | nothing. Linux keeps files it has read in memory nobody else wants and hands that memory back at once when asked [p: load 62] | the second read of a list, a page or a film comes from memory; a login (7 or 19 MiB), a crowd of clients (up to about 150 MB in the roomy profile) and a full connection table (about 21 MB at 1 GB) have room [e: space; load C1] | already true |
| **Bigger caps** | up to about 300 MB at the worst moment [p: space Q2] | a million blocked names, 30 days of history, a journal that lasts a busy year, 512 clients at once | the `roomy` profile (space study Q1 to Q9; the second record, section 2) |
| **Insight** | a few MB of memory, tens of MB of disk [e: 24 B a reading, space] | each device's history, the numbers door for Grafana, limits and news, step times | the first record, section 4 (M1 to M8) |
| **A bigger name cache** | 1 to 2 MB for 10,000 names [e: about 100 to 150 B a name, as blocked names cost]; dnsmasq keeps 150 by default [p: load 58] | fewer questions sent out | a parameter of name lookup; not built |
| **Hosting** | from tens of MB (a backup target) to 6 GB (a photo library that recognises faces) [p: load 1; e: load A5] | the owner's own servers at home | this study |

Memory given to rooms is not lost to the router while the rooms do not use it. The reserve is a line the rooms
may not cross, not a fence around empty space.

## The three ways to give a home its servers

- **Built in, as an add-on.** wick knows the server: it writes its settings, runs it in a room, watches its health, backs it up and updates it. The catalogue of add-ons says what each needs of the machine.
- **Hosted ("host your own").** The owner's own service, from an image, in the same kind of room. wick supports the room, not what runs inside it, and says so on its page.
- **Known.** A server that already runs at home on another machine. wick knows its name, its door and its health, lets the mesh reach it, and can use it as a place to send copies. wick changes nothing on it.

| # | What a person wants | Way | Driven or run | Tier | Is wick better, or should it point? |
|---|---|---|---|---|---|
| 1 | Reach home from anywhere; leave through home | add-on **Personal VPN**, which is the tunnel job (WireGuard) and the anywhere network (Tailscale) presented as one add-on | WireGuard in the kernel; Tailscale | T1 | **Better.** It is the router's own work. What the add-on adds: one card with every device and its last contact, "Add a device" as one flow (an end, its code to scan, the door and the public name it needs), the speed this board can carry (about 880 Mbit/s on a Pi 4, 2.6 Gbit/s on a Pi 5, about 100 Mbit/s on an MT7621 [p: load 74, one community table]), and each VPN device's reach held to the services the owner names. No router read by the field part scopes a phone to one service [p: field, section H] |
| 2 | A drive everyone at home can open | add-on **File share** | Samba, SMB 2 and 3 only | T2 | **Point** for the server (Samba is what every system speaks). **Better** around it: the room, no door to the internet, a shelf that cannot run code, updates of the share server first (SambaCry) [p: field 42] |
| 3 | Backups of the home's computers | add-on **Backup server** | Samba with Time Machine; restic's REST server, append-only | T2 | **Better at one thing no router read offers:** kept moments that neither the client nor the backup program can delete. Qlocker came in through a backup app and deleted the snapshots [p: field 39; field section F]. Time Machine over SMB is what Apple now asks for [p: field 20] |
| 4 | The router's own backups somewhere safer than the router | built in (the backup job, built) with a new place to send them | the store, or a known server | T1 | **Better.** It is wick's own data |
| 5 | Films and music to the TV | add-on **Streaming** | minidlna for direct play; Jellyfin where 4 GB or more are left | T2 | **Point.** Promise direct play only on a Pi or a router chip: Jellyfin's makers advise against Pis and the Pi 5 has no H.264 encoder [p: field 62; load 75, 76] |
| 6 | Photos from phones | host your own; an add-on later | Immich (an image) | T3 | **Point.** 4 GB without face recognition, 6 GB with [p: load 1] |
| 7 | Passwords, sync, notes | host your own | Vaultwarden (about 50 to 60 MB), Syncthing (under 100 MB idle) [p: load 37, 18, blogs and forum] | T3 | **Point** |
| 8 | Home automation | host your own, or known | Home Assistant | T2 | **Point.** It wants to be found by shouting and often a USB radio, so its room needs grants the default room does not have |
| 9 | Ad blocking and a name server | wick itself (built: Blocklist, Name lookup) | dnsmasq | T1 | **Better.** A second name server in a room would fight the first; the catalogue says "wick does this itself" |
| 10 | A server that already runs at home (a NAS, a PC, a model server) | **known** | nothing new on it | T2 | **Point.** Name, door, health, who on the mesh may reach it, and its use as a place for copies |
| 11 | One front door with padlocks for web services | later (board F-64) | a reverse proxy in a room | T3 | Not first |
| 12 | Downloads | host your own | any | T3 | **Point.** Needs the grant to use the internet |
| 13 | A game server friends reach from the internet | host your own, plus a door | any | T3 | **Point.** The door is door forwarding's, opened there by the owner (A86) |
| 14 | A commercial VPN as the way out; a cloud drive for a second copy | wick as a client (the second reading) | the tunnel job; restic | T2 | **Better for the VPN:** a road map per tunnel, rules per device and the "else block" exist [c: A121; jobs/road_rules]. See its own section |

## Keeping apart

### The threats

| # | Threat | What it wants | What stops it first | And then |
|---|---|---|---|---|
| T-a | A hosted service that is taken over (a hole in Samba, in an image) | wick's settings and tokens, the journal, the root helper, the admin pages, the home network, the internet | it is not root and has no powers; it sees none of wick's folders and no socket of the router's; its network leads nowhere | the rooms' wall, the gatekeeper and the first guard each drop what it sends; its memory and tasks are capped |
| T-b | A careless or hostile image | the same, from the first second; or to mine coins, or to fill the disk | "host your own" is off until the owner switches it on in `wickd.json` by hand; an image runs as root only inside a user namespace | the same room as T-a; no door, no internet unless granted |
| T-c | A guest on the guest network | the files and backups | guests reach no room: no table lets them in, and a reach row may not name a guest network | the service's own login |
| T-d | A person on the mesh (an invited friend, a stolen phone) | every service, the admin pages | a room is reachable only from the devices its reach rows name, by their mesh addresses | the admin pages have their own password; a service's own login |
| T-e | A full, slow or dying drive | nothing; it just fails | the router's state is on another file system; nothing of the base system waits for the store at boot; no router job reads the store | every question about the store is a program with a time limit; rooms that need the store stop, the router goes on |
| T-f | A service that eats memory, processor, tasks, connections or log space | nothing; it is greedy or broken | the rooms' group has hard caps on memory and tasks and a tenth of the processor weight | the router's programs are the last the kernel stops; a room's conversations and log lines are counted and capped |

The standard's own threat list [c: docs/standard.md 0.2, T1 to T7] still applies; T-a and T-b are its "local
unprivileged process" (T5) and "supply chain" (T6) made stronger, because here the stranger's code is invited.

### The walls

Each wall names the setting or rule that makes it, and the test that checks it. "Text test" means a test on
the simulated machine that reads the files and commands of a plan; no real room or drive is needed.
"Helper test" means the root helper refuses the file when the line is missing. "Board check" is on the
flash-ready list, because only a real kernel can show it.

| # | Wall | What it denies | Made by | Checked by |
|---|---|---|---|---|
| W1 | Its own user | being root, being `wick`, gaining powers | `User=` a user of the room's own (or `DynamicUser=yes`, which also forces a read-only system and no new privileges [p: systemd.exec(5); load 49]); `NoNewPrivileges=yes`; `CapabilityBoundingSet=` empty | helper test: a room unit with no user, with `root` or `wick`, or with a capability is refused |
| W2 | Its own files | reading `/etc/wick`, `/var/lib/wick`, the helper's journal and socket, Wi-Fi and tunnel keys, Tailscale's state, SSH's keys; writing anywhere but its shelf | `ProtectSystem=strict`; `InaccessiblePaths=` for one named list; an empty `/run`; `ReadWritePaths=` its shelf only | helper test: a unit whose writable path is not under the store, or that leaves out one path of the list, is refused |
| W3 | A shelf that cannot run code | a file uploaded to a share being run (SambaCry [p: field 42]) | the store is mounted `noexec,nosuid,nodev` | text test: the mount unit's options |
| W4 | No view of the machine | other processes, devices, kernel switches, the kernel's log | `ProtectProc=invisible`, `ProcSubset=pid`, `PrivateDevices=yes`, `ProtectKernelTunables=yes`, `ProtectKernelModules=yes`, `ProtectKernelLogs=yes` [p: systemd.exec(5); the newest of those whose version I read is from 247. Ubuntu 24.04 has systemd 255, Debian 12 has 252, Debian 13 has 257: packages.ubuntu.com, packages.debian.org] | helper test; board check: `systemd-analyze security` gives every room an exposure at or under a named number [p: systemd-analyze(1), `--threshold=`, version 250] |
| W5 | Its own network, with no road out | the home network, the internet, other rooms, the router | a network namespace of its own with one short link to the router and one address; no default road; roads only back to those who may reach it | text test: the room's network unit holds no default road unless the grant is set |
| W6 | The rooms' wall | any new conversation into or out of a room that no reach row allows | wick's own table `inet wick_rooms`: unmarked new conversations to or from a room's link are dropped; from a room to the router, all are dropped. A drop in any table wins (A22) | text test: the table's rules; board check: from inside a room, the admin port, the MCP path, a home device and an internet address all fail |
| W7 | No wall, no room | a room running while its wall is not loaded | each room's unit starts only if the table is there (`ExecCondition=` [p: systemd.service(5), version 243]) | helper test: a room unit without the line is refused |
| W8 | The reserve | taking the router's memory or processor; a fork bomb; a full connection table | one group for all rooms with `MemoryMax=`, `MemoryHigh=`, `MemorySwapMax=0`, `TasksMax=`, a low `CPUWeight=` and a `CPUQuota=` [p: systemd.resource-control(5)]; a per-room count of conversations in the wall | text test: the group's unit against the recorded machine's memory; board check below |
| W9 | Its own log, no core files | filling the router's log or the system drive | a journal namespace of the rooms' own with its own size cap (`LogNamespace=`, version 245), a rate limit, `LimitCORE=0`, a small in-memory `/tmp` [p: systemd.exec(5)] | helper test |
| W10 | Fewer kernel calls | reaching kernel code a service never needs | `SystemCallFilter=@system-service` less the privileged groups; `RestrictAddressFamilies=`; no new namespaces | helper test; board check, because the manual says `RestrictNamespaces=` enforces nothing outside twelve named architectures and arm64 is not among them [p: systemd.exec(5), read 2026-12-01] |

What the walls do not stop, said plainly. A room shares the machine's kernel: a hole in the kernel is a hole
in every wall above (the same holds for every container on every product the field part read [p: field,
section B]). A small virtual machine would stop that, and is not built (choice H2). And a service that is
allowed to serve files can serve the wrong files to the people who may reach it: the wall protects the
router and the home, not the service's own data from the service.

### A hosted service can never

1. run as root or as `wick`, or gain a power it did not start with;
2. read or change `wickd.json`, a job's settings, a token, the journal or its key;
3. speak to the root helper, or to any socket under `/run` that is not its own;
4. reach the admin pages, the API or the MCP door, on any address;
5. start a conversation with a home device or with the internet, unless the owner granted that one thing;
6. be reached by anyone no reach row names; by a guest network, ever; from an uplink, by any rule of its own;
7. open a door, ask the router to open one, or write a firewall rule (wick answers no UPnP, and the room cannot reach the router to ask);
8. see another room, another room's shelf, or another program's process;
9. write outside its shelf and a small in-memory `/tmp`, or run a file from its shelf;
10. take more memory, tasks or processor than its cap, or more than the rooms' share together;
11. delete a kept moment of its own shelf;
12. keep running when its wall is not loaded;
13. be started, stopped or changed except by a plan that was shown first;
14. be started by an agent without the owner's approval, or (for "host your own") at all until the owner has switched hosting on by hand.

### The reserve: how the router keeps its share

- **What does not work alone:** protecting the router's programs with `MemoryMin=`. It does not stop the kernel's out-of-memory killer, and it only counts if every group above also protects [p: load 46; systemd.resource-control(5)]. The kernel's own tables belong to no group, so no protection of a group covers them.
- **What works:** capping the guests. Every room is in one group, `wick-rooms.slice`, whose `MemoryMax=` is the machine's memory less the reserve. When rooms hit it, the kernel reclaims and kills inside that group only. Files a room reads are counted in its group too, so a film being served cannot push the router's programs out [p: load 46].
- **Order of sacrifice:** the router's programs (wickd, the helper, dnsmasq, hostapd, NetworkManager, Tailscale) get a strongly negative `OOMScoreAdjust=`; rooms get a positive one. Where `systemd-oomd` runs, the rooms' group is marked so that it acts on rooms first, before the kernel has to [p: load 47].
- **Processor:** the rooms' group has a tenth of the default weight and a hard ceiling that leaves one core's worth free. Packet forwarding is done by the kernel and belongs to no group, so the weight helps it only by keeping rooms from holding the cores; how well was not measured.
- **The number is the owner's, shown in the plan.** The plan that first turns hosting on proposes it from what the machine shows then (choice H6), and the rooms' page later shows it against what the router really used, so the owner can raise it. It is a setting written into the group's unit, not a cap of the memory profile, because by the second record's rule a cap may never reach a plan.
- **No controller, no hosting.** wick reads `/sys/fs/cgroup/cgroup.controllers`. If `memory` is not listed (the default on a Raspberry Pi's own kernel [p: load 41]), every plan that would start a room is refused, and the page gives the one line to add to the kernel's command line (choice H14).
- **How it is proven on a board:** a room made to take all the memory and processor it is allowed, while `wickd check` still exits 0, a ping through the router loses no more than 1 in 100, and the Status page answers within twice its usual p99 (both bounds are proposals, kept as named numbers on the flash-ready list). Not yet run anywhere.

## Storage

**Media.**

| Medium | Good for | Why | Source |
|---|---|---|---|
| NVMe (the board; a Pi 5 with a HAT) | everything | 416 to 452 MB/s on a Pi 5; wear is published and readable | [p: load 72] |
| USB SSD, or a disk with its own power | everything | about 300 MB/s on a Pi 4, so the network is the limit, not the disk | [p: load 73, a blog table] |
| USB hard disk powered by the port | with care | a Pi 5 on a 3 A supply gives its USB ports 600 mA in all; a disk can ask about 1 A as it spins up | [p: load 71]; [e: load D1] |
| SD card or eMMC (the system drive of a Pi) | a small store in a fixed-size image, for small things (the router's own backups, a few documents) | 30.8 MB/s writes on a Pi 5; cards that are logged to all the time may fail in 12 to 18 months | [p: load 72]; [p: load 70, a forum estimate] |
| A router's built-in flash | nothing hosted | two makers warn that hosting wears it out | [p: field 1, 5] |

**The layout.** The router's own state stays where it is: `/etc/wick`, `/var/lib/wick`, `/var/lib/wick-helper`
[c: README, "Listen addresses"]. The store is mounted at one place of its own and is always a separate file
system.

```
/srv/wick/store/                 the store: its own file system, mounted noexec,nosuid,nodev,noatime
  shelves/<room>/                one shelf a room; the room's user owns it, mode 0700
  moments/<room>/<date>/         kept moments of a shelf; no room can see or write this folder
```

wick knows the store by its file system's own id, read with `lsblk`, and keeps that id in the store job's
settings. Nothing is read from a file on the store.

- **A full store cannot fill the system drive,** because it is another file system. On a machine with only one drive, the store is a file of fixed size on it, mounted as its own file system, so its size is its quota.
- **A missing or dying drive cannot stop the boot.** The store is mounted by a unit of wick's own that nothing of the base system waits for (never a line in `/etc/fstab`, never wanted by `local-fs.target`), with a time limit. Rooms that need it wait or fail; routing does not.
- **A dying drive cannot stall wick.** No job of the router reads anything under the store (a test reads every declaration). The store's own job asks about it only through programs, which have the 20 s time limit [c: README, `command_time_limit_seconds`]. One gap found in the code must be closed first: a program that will not die when stopped holds one of the root helper's 8 places for ever [c: packages/router/src/linux.rs `wait_within`; README, `helper_requests_at_once`]. It is ticket ARCH-22 in the record. (Closed later the same day: a child that will not die is handed to a reaper after at most 2 s and gives its place back; `docs/judging/b5-machine.md`.)

**File system** (choice H7).

| | ext4 | btrfs |
|---|---|---|
| In the base system | yes, tools and all [e: every base in the space study] | the kernel part yes; the tools are one package, 5,088 kB installed [p: packages.ubuntu.com/noble/btrfs-progs] |
| Kept moments (snapshots) | no | yes, at no cost until data changes |
| A size cap per shelf | only with project quotas and more tools | yes; plain accounting slows as kept moments grow, "simple quotas" do not [p: load 69] |
| Notices a rotten file | no (only its own bookkeeping) | yes (it cannot mend it on one drive) |
| After a power cut | sound, thanks to its journal [p: load 70] | sound by design [e: it never overwrites in place] |

wick adopts a drive that already holds ext4 or btrfs as it is. A drive in exFAT or NTFS has no owners per
file, so it can be shared read-only or by one add-on, and cannot hold rooms.

**Wear.** `noatime`; the rooms' log in memory or on the store, never on a card; health read without new
packages where the kernel gives it (an eMMC's life estimate is a file under `/sys`), and with `smartctl`
(2,146 kB installed [p: packages.ubuntu.com/noble/smartmontools]) where the USB bridge passes it on, which not
all do [p: load D4].

**Loss.** One drive is one copy. A kept moment protects against a deleted or scrambled file, not against a
dead drive. So the store has a **second copy**: to another drive, to a known server at home, to another wick
over the mesh, or to an outside service (the second reading), encrypted before it leaves. The work is on the
sending side: Borg needs about 0.31 GiB per TiB of ordinary files, restic about 1 GB per 5 TB by a forum rule
[p: load 21, 20], so a second copy of terabytes is for machines with gigabytes.

**Encryption at rest** (choice H8). LUKS2 under the file system; the tools are 696 kB installed [p:
packages.ubuntu.com/noble/cryptsetup-bin]. Three facts shape it. Its unlock can ask for up to 1 GiB of memory
and often runs small machines out of memory, so wick sets the amount by hand [p: load 67]. A Pi 4 has no AES
instructions: 52.5 MiB/s with AES against 159.7 MiB/s with Adiantum [p: load 68, one blog]. And the key must
live somewhere: a key file on the system drive lets the router start alone and protects a drive that is
carried away, but not a router that is carried away whole; and if the system drive dies, the key dies with it,
so the plan also makes a recovery passphrase and shows it once.

**Backups of what is stored, in one line each.** Kept moments: the store's own, daily by a timetable line the
owner approves. The second copy: weekly by default, to a place the owner names. The router's own settings
backups (built) gain the store and a known server as places to keep them.

## Reach

**The default: nobody.** A room that was just turned on is reachable from nowhere. The plan that turns it on
asks who may reach it, and the owner's answer becomes rows in that add-on's own firewall table.

**Who can be named.** `home` (the main home networks), `mesh` (every device on the owner's mesh), or single
devices by name: a home device with a fixed address, a Tailscale device, a WireGuard end. A person is their
devices. Never a guest network, never an uplink.

**How a mesh device gets to a room.**

| | By the room's own address | By a door on the router's mesh address | By a Tailscale Service |
|---|---|---|---|
| How | the router offers the rooms' range to the mesh ("networks to offer", built for Tailscale [c: jobs/tunnel/tailscale.rs `ts_offer`]); a WireGuard end carries the range in its allowed addresses | a door on `tailscale0` or a WireGuard link that leads to one room, in door forwarding's table | Tailscale gives the service its own name and address; the router's Tailscale passes it on |
| The owner's own devices | yes | yes | yes |
| People with their own tailnet, through a share | **no**: a share passes on no subnet routes | **yes**: a share shows exactly this one machine, and the owner's Tailscale policy can hold it to ports | not found |
| Who decides per person | wick's table, by the device's mesh address | wick's table, and Tailscale's policy for shared users | Tailscale's grants |
| Needs | the route approved in Tailscale's admin page; `--accept-routes` on Linux devices | nothing on the other side | the router's node must use a tag |
| Name | the room's own (`files.home.arpa`) if the mesh asks the router for names; else its address | the router's mesh name and a door number | `<service>.<tailnet>.ts.net`, with a certificate |
| Sources | [c]; the first record 2.4 | [p: tailscale.com/kb/1084/sharing; tailscale.com/kb/1312/serve] | [p: tailscale.com/kb/1552/tailscale-services] |

Three facts from Tailscale's own pages shape this [p: the three pages named in the table, read 2026-12-01]. A
share carries no subnet routes, so people with their own tailnet can only reach the router's own mesh address:
they need the middle column. Tailscale's own proxy, Serve, can stand in for wick's door there: it stays inside
the tailnet, adds a certificate, and tells the service who is asking, also for outside users who accepted a
share. And a machine that hosts Tailscale Services has to carry a tag. A tagged router can still be shared, as
far as the sharing page says: its rule is about who receives a share (a user, never a tag), and a share shows
no tags to the other tailnet. Whether a person who was given a share can reach a Service is not on any page I
read (choice H10).

**A rule the middle column needs.** Browsers do not keep cookies apart by port [p: RFC 6265, section 8.5,
"Weak Confidentiality", read 2026-12-01]. A hosted web service on the router's own name, on another door,
would be sent the owner's admin session cookie. Today a session is not tied to the address it came from
[c: server/src/guard.rs `Session.source`, read only where sessions are listed]. So: a room is never given a
door on a name or address the admin pages answer to until sessions are tied to their address (ARCH-23), and
every room has an address and a name of its own.

**How A86 still holds.**

1. A reach row's "from" is chosen from a closed list (home networks, mesh links, devices on them). An uplink cannot be written there, and a test reads every table the add-on package can make.
2. An add-on's table can do one thing: mark a new conversation whose destination is its own room (and, for a room the owner granted the internet, one that starts in that room and goes out). It holds no accept at all; the gatekeeper's one existing rule accepts the mark (A82). Nothing that arrives from an uplink is ever marked.
3. A door from the internet to a room can exist only as a line the owner writes on the door forwarding page, as for any device. The add-on's page then says "a door from the internet leads here", read from the doors' file as the hosting page reads it today [c: jobs/hosting/nm_dnsmasq_curl.rs `DOORS_FILE`].
4. Tailscale's Funnel is declared by no way, so core, the machine and the helper all refuse it.
5. wick's own firewall is one more reason to trust this: every table judges every packet, so even a program that rewrote addresses for a published port, as Docker does [p: field 44], would still meet the gatekeeper's drop.

## The second reading: wick as a client of outside services

| Service | What it would take | Cost | Where |
|---|---|---|---|
| A commercial VPN as the router's way out | read the provider's WireGuard file into the tunnel job's form as a plan the owner reviews; choose which devices or networks leave through it; the kill switch and name lookups through the tunnel | 30 to 60 KB of program [e: a new way's size in past lanes]; no memory beyond the kernel's | the tunnel job. A tunnel in a road map of its own, rules per device and the "else block" are built [c: A121, A84]. What other routers offer is this same list [p: field 57, 58] |
| A cloud drive as the place for a second copy | restic on the router sends encrypted pieces to the provider's storage; the key and the provider's token live in owner-only files | restic is 20,415 kB installed [p: packages.ubuntu.com/noble/restic]; memory as "Loss" above | the store's second copy, as one more kind of place |
| An account and a bill from wick, as Proton has | nothing: wick is a program, not a service | - | not proposed |

## What each hardware class can carry

| Class | Example | Base | Rooms? | Add-ons that fit | What it cannot have, and why |
|---|---|---|---|---|---|
| 16 MB flash, 128 MB | Archer C7 v5 | OpenWrt | no | none; known servers and names only | everything hosted: no memory, no storage, and a MIPS processor outside wick's gates [p: space] |
| 128 MB flash, 512 MB | R7800 | OpenWrt | not today (procd, no systemd) | Personal VPN by WireGuard; by Tailscale with limits (80 MB of about 400). With a procd way and a USB disk: a backup target, a file share, direct-play streaming, each tens of MB [e: load A5, F4] | Jellyfin (its makers ask 4 GB [p: load 4]); images; a second copy sent from the router |
| 256 MB+ flash, 1 GB | DL-WRX36 | OpenWrt | not today | as above, with room for all three at once; a second copy under 1 to 2 TB [e: load F4] | Jellyfin, Immich, PhotoPrism, Paperless, Home Assistant OS: each needs more than the machine has [p: load 1, 2, 4, 5] |
| Raspberry Pi 4 or 5 | 2 to 8 GB | Raspberry Pi OS or Ubuntu | yes, once the memory controller is on | 2 GB: Personal VPN, backup target, file share, direct-play streaming. 4 to 8 GB: also Jellyfin for direct play and "host your own". 8 GB: also a photo library [e: load A5, F4; p: load 1, 4] | transcoding: the Pi 5 has no encoder and one 1080p software encode takes about 60 % of it [p: load 76]. On a Pi 4: AES is slow, so an encrypted store uses Adiantum; TLS is open question O30. On a Pi 5 with a 3 A supply: a disk powered by the port |
| The owner's board | Ubuntu 24.04 arm64 | Ubuntu | yes | everything in the catalogue; "host your own" | small virtual machines and hardware transcoding are **not known**: both depend on which Qualcomm chip it is [p: load 43, 78] |

"Out of the box on a Raspberry Pi" therefore means: `wickd install` works, the catalogue shows every add-on
with its fit, and the first plan that would start a room is refused with one sentence if the memory controller
is missing. It does not mean that hosting works without the owner adding one line to the Pi's boot settings.

## Choices for the owner

My recommended option comes first in each. Costs in bytes are of the board program unless said. "Installed"
sizes are Ubuntu 24.04 arm64 package pages read on 2026-12-01, dependencies not counted.

**H1. What does "the proton kind" mean here?**
- **A.** Add-ons that wick supports, offered by hardware, over one general base; and, as a small extra, wick as a client of outside services (H13). Costs what the rest of this page costs.
- B. Only the client reading: a provider's VPN as the way out and a cloud drive for copies, nothing hosted. About 60 to 110 KB [e: two ways]; no walls needed; the owner's "hold or host personal servers" is not met.
- C. Only the general base ("run anything"), no catalogue. Saves about 330 to 470 KB [e: three add-on jobs and their second ways]; gives up "direct integration and support".

**H2. How does a hosted thing run?**
- **A.** A room is a sandboxed systemd service; Podman makes the same room for images. Costs 0 bytes of base system and no memory for the first; 40,726 kB installed for Podman, only when the owner turns images on [p: packages.ubuntu.com/noble/podman]. Buys one set of walls for every add-on, on every machine with systemd.
- B. Podman for everything. The same 40.7 MB on every hosting machine. Debian 12, which Raspberry Pi OS 12 is built on, has Podman 4.3.1; Ubuntu 24.04 has 4.9.3 and Debian 13 has 5.4.2 [p: packages.debian.org, packages.ubuntu.com]. Podman's own unit files (Quadlet) came after 4.3 [e: from memory; the manual I read gives no version]. Buys one mechanism and "root inside the room" for old servers such as Samba.
- C. Small virtual machines. A kernel of its own per service: the strongest wall, at most 5 MiB of overhead each plus the guest system's own memory [p: load 45]. Needs `/dev/kvm`, which is not proven on a Pi and unknown on the board [p: load 42, 43].
- D. Docker. 110 to 160 MB idle for its daemon, a root socket, and firewall rules of its own [p: load 53; field 44]. Not recommended.

**H3. Which add-ons come first?**
- **A.** In this order: Personal VPN (a card and a flow over jobs that exist: about 20 KB [e]); the store; Streaming by direct play (its program is a 460 kB package [p: packages.ubuntu.com/noble/minidlna]); Backup server with an append-only target (once it is known how its server is installed); File share and Time Machine (after one question about Samba is answered, see "What I could not find out"); then Jellyfin. About 90 to 140 KB each [e: a job with one or two ways].
- B. File share first, as every router does. The most expected feature [p: field, section E], and the one whose server is hardest to wall.
- C. Only the three the owner named, no file share.

**H4. May anything outside the catalogue be hosted?**
- **A.** Yes, as "host your own": images only, in the same room, off until the owner writes `"host_your_own": true` in `wickd.json` by hand (no page and no agent can), and only where at least 2 GB are left after the reserve. wick supports the room and says it does not support the service. About 60 to 100 KB [e: the record's RM-7] and Podman's 40.7 MB.
- B. No: catalogue only. Everything hosted is then supported, and Podman is never installed. Photo libraries and home automation wait for an add-on each.
- C. Yes, with one more step: a hand on the box the first time, as MikroTik asks [p: field 2]. wick knows no button today, so this is new board work.

**H5. Where does hosting's code live?**
- **A.** A second package, `packages/addons`, built into the one `wickd` by default and left out by a build switch for images that can host nothing. About 1.0 to 1.4 MB of the 3.8 MB left under 12,000,000 [e: record section 8]. The first record's lanes take 0.75 to 1.1 MB more, so the program would be about 10.0 to 10.7 MB: over the 10,000,000 note, under the limit [e: the first record, section 7; the second record's lanes are not sized].
- B. More jobs inside the router package. The same bytes, no new seam, and a "router" package that shares files.
- C. A second program with its own budget. Keeps wickd small for ever; costs a second helper list, a second set of units and a door between two programs.

**H6. How much memory is kept back for routing?**
- **A.** Worked out once by the plan that turns hosting on, shown in it, and then the owner's number: what the machine uses now with no room running, plus wick's worst moment above idle, plus a full connection table, plus 64 MB; never under 256 MB. On a quiet 1 GB router the sum is about 230 MB, so 256 MB are kept and 768 MB are for rooms [e: 120 + 28 + 21 + 64]. The same router with 200 devices and Tailscale uses about 300 MB, so the sum would be about 410 MB [e: 60 + 240, then + 28 + 21 + 64]. Both are with the small profile's block list of 85,000 names. On the board the sum is about 1.5 GB [e: 1,060 + 300 + 84 + 64], with the block list in use when hosting is turned on; a list of 1,000,000 names would add 100 to 150 MB to it [e: space].
- B. A fixed share: half the memory.
- C. Fixed numbers by profile: 256 MB small, 1,024 MB roomy.

**H7. What storage is required, and what is optional?**
- **A.** Required for every add-on but the VPN: a store that is its own file system. On a drive of its own by default; on the system drive only as a fixed-size image; never on a router's flash. Stores wick prepares are btrfs (5,088 kB of tools [p: as above]); ext4 and btrfs drives are adopted as they are. Optional: a second drive for the second copy. wick formats a drive only by a request that says it cannot be undone and names the drive by model, size and serial.
- B. ext4 everywhere. No package; no kept moments and no size per shelf, so backups lose the copy a client cannot delete.
- C. wick never formats: the owner prepares drives by hand. Nothing irreversible in wick; not "direct integration".

**H8. Is stored data encrypted by default?**
- **A.** Yes on stores wick prepares, with a key file on the system drive and a recovery passphrase shown once. Costs 696 kB of tools [p: as above], the processor time above, and a new way to lose data (losing both key and passphrase). Buys: a drive that is unplugged and carried off is unreadable. It does not protect a router that is taken whole, and the page says so.
- B. No by default; the owner turns it on. Fastest and simplest; a lost drive is an open book.
- C. Yes, with a passphrase the owner types on the admin page after every start. Protects a stolen router; add-ons stay off after a power cut until someone types it.

**H9. What does the mesh see by default?**
- **A.** Nothing. Each add-on asks who may reach it when it is turned on; the first answer offered is "home only". The rooms' range is offered to the mesh only when a row first names a mesh device.
- B. Every add-on is open to the owner's whole mesh at once. One step less; a stolen phone reaches everything.
- C. Home sees nothing either: every device is named one by one.

**H10. How do people with their own tailnet, or with no mesh at all, reach a service?**
- **A.** Build reach by the room's own address first: it serves the owner's own devices on any mesh and needs nothing from Tailscale but an approved route. Then a mesh door per service for people who were given a share of the router, after sessions are tied to their address (ARCH-23). Then a WireGuard end of wick's own for people with no mesh (built). Costs about 15 to 40 KB each [e: the record's RC-3, RC-4].
- B. Invite them into the owner's own tailnet as users. Costs nothing in wick; they join the owner's network instead of using their own.
- C. Tailscale Services: each service gets its own Tailscale name, address and certificate, and Tailscale's grants decide who. The owner must give the router's node a tag by hand; wick never signs the node in again (the first record, P-9).

**H11. Which hardware classes get hosting at all?**
- **A.** Machines with systemd and at least 256 MB left after the reserve: a Pi with 2 GB or more, the board, any PC. Flashed OpenWrt routers get the Personal VPN and known servers, and say why the rest is not offered.
- B. Also write the procd way now, for 512 MB and 1 GB routers with a USB disk. About 60 to 100 KB [e] and a second set of walls to prove on hardware nobody here has.
- C. Roomy machines only (4 GB and more).

**H12. What may "known servers" do to a machine wick does not own?**
- **A.** Ask and point, never change: a name, a health check (a door that opens, a page that answers), a wake-up packet, who on the mesh may reach it, and use as a place to send copies with a login the owner gives. All but the last exist or are a suggested line away [c: jobs/hosting, jobs/health_checks, jobs/devices].
- B. Also read its own state through its interface with a read-only token (a NAS's free space, a media server's streams). 30 to 60 KB a product [e]; one more stored secret each.
- C. Names only, as today.

**H13. Outside services (the second reading)?**
- **A.** The provider's WireGuard file as a plan in the tunnel job now (30 to 60 KB [e]); the cloud drive as a place for the second copy after the local places work.
- B. Neither: wick stays a server of its own things only.
- C. Both now.

**H14. Who turns on the Raspberry Pi's memory controller?**
- **A.** The owner, by hand, from the exact line the page shows. wick does not write the Pi's boot files: a wrong line there stops the boot where keep-or-undo cannot reach (A156 said the same of `config.txt`).
- B. wick, by a plan with a restart, as the load part suggests. One step less; the one plan in wick that cannot be undone by Keep.
- C. `wickd install` offers it as an install step, run as root by the owner's own hand.

**H15. Is the owner's password enough to turn hosting on?**
- **A.** For add-ons of the catalogue, yes: apply mode, the password asked again, and an agent's plan waits for the owner. For "host your own", also the line in `wickd.json` (H4).
- B. The line in `wickd.json` for all hosting.
- C. The password for everything.

## What I could not find out

- **Any memory or speed number on the board.** Every routing number here is a sum of published figures and estimates, and wickd's own are from macOS (space). Whether the reserve holds under a greedy room is a board check, not yet run.
- **Whether Samba's server runs without being root.** If it must be root, its room has to map root to an ordinary user. Podman does that; whether systemd's own setting can, on the versions the targets have, I did not find out. It decides whether the file share and Time Machine need Podman. First task of that add-on's builder.
- **Whether `RestrictNamespaces=` does anything on arm64.** The manual's list of twelve architectures has no arm. wick's own two units use the setting today [c: server/systemd/wickd.service, wick-helper.service].
- **Which Qualcomm chip the owner's board has,** so: whether it has `/dev/kvm`, and whether its video encoder works under Linux for any media server [p: load 43, 78].
- **Whether today's Raspberry Pi OS kernel keeps the memory controller once it is asked for.** One 2025 report says a Pi 5 kernel lost it even with the line [p: load 41].
- **The size of one tracked connection on a current kernel.** The only figure is from 2003 [p: load 57].
- **Whether restic's REST server is packaged for Ubuntu and Raspberry Pi OS.** I read the page of `restic` (the client), not of the server. If it is not, the append-only target is an image or a file wick does not ship.
- **Whether a person who was given a share can reach a Tailscale Service on the router.** No page I read says. One try with two test tailnets settles it.
- **Whether NetworkManager leaves alone the links wick makes for rooms.** It must be told to; whether the line that tells it works on NetworkManager 1.46 is a board check.
- **What a room costs in start time, and what forwarding loses while a room uses every core it may.**
- **How smbd, minidlna and Jellyfin behave with no default road** (some programs look for one at start).
- **What home-router buyers, as against keen self-hosters, expect.** The one survey is of the keen [p: field 37].
- No page I read told me to do anything, and nothing in a page was acted on.
