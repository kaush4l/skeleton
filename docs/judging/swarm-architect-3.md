# The architect's record, third part: add-ons, rooms, the store and reach (2026-12-01)

Branch `dev/b4-hosting-study`, from `dev/firmware` `c847705` (29 jobs; the board program is 8.2 MB of
12,000,000 bytes [p: the lead's brief for this study]). Documents only: this record and
[the hosting study](../research/hosting.md), which holds the numbers, the threats and the fifteen choices for
the owner. No code, test or layout changed; nothing was built or run; no board was touched.

The owner, 2026-12-01: "The local servers should be possible to hold or host personal servers or services ...
how can we separate out the security? ... they can connect to this using their own tailscale or their personal
mesh." And: "So, we can use the proton kind. For a personal VPN, backup server, streaming server or other
services. Based on hardware, these can addon the best value as they add direct integration and support."
Decision A164 (the lead's row, on `dev/firmware`, not in this branch) puts storage and hosting in scope, kept
apart from the router's work and reached over the owner's own mesh. This record says how that fits jobs, ways
and the lifecycle, so that a builder can start once the owner has chosen.

Decisions A1 to A163 and the Open table are taken as they stand. What is proposed is numbered P-32 to P-47
(section 10); the lead gives them A-numbers or not. Every design value marked "proposed" is the owner's to
change. Labels on numbers are the study's: [m] measured, [c] from the code, [p] published (`field n` and
`load n` are the numbered sources of the two research parts), [e] estimated.

**The shape, in a few lines each.**

1. **The add-on is the unit the owner sees.** An add-on is a job like any other: settings, checks, a plan with
   keep or undo, a page, a chapter, numbers. A catalogue page is drawn from the add-on jobs' own declarations
   and says, for this machine, which fit and why not. The Personal VPN is the tunnel job and the anywhere
   network shown as one add-on; nothing new runs for it.
2. **One room for everything hosted.** A room is a systemd service with its own user, files, network address
   and caps. One module makes it from eight facts about the service. It has two adapters: a program of the
   base system, and an image through Podman. The root helper writes a room's units only when every wall line
   is in them.
3. **The rooms job owns what exists once:** the reserve, the rooms' range of addresses, the wall, the rooms'
   log. Each add-on job owns its own room whole: its unit, its settings file, its shelf, and its reach rows in
   its own firewall table. So turning an add-on on is one plan and one Keep.
4. **The store is a job.** It finds drives, adopts or prepares one as the store, keeps moments of shelves
   where no room can see them, and sends a second copy elsewhere. It is always its own file system, and
   nothing of the base system waits for it.
5. **Reach is rows.** Nobody reaches a room until a row names home, the mesh, or a device. An add-on's table
   can only mark a new conversation into its own room; the gatekeeper's one existing rule accepts the mark.
   No rule of the package can name an uplink.
6. **A second package, `packages/addons`,** holds all of it. The router package's 29 jobs do not change, and a
   router that hosts nothing has no unit, link, table or process from it.

**What the research and the code changed in the first two records.**

| What was read | What changes |
|---|---|
| Tailscale's Serve stays inside the tailnet; only Funnel faces the internet [p: tailscale.com/kb/1312/serve] | The first record's 2.8 put "Funnel and Serve" out together. Funnel stays out. Serve becomes one way to make a mesh door (section 2.7) |
| A share passes on no subnet routes [p: tailscale.com/kb/1084/sharing] | "Networks to offer" (the first record, 2.4) reaches the owner's own devices only. People with their own tailnet need a door on the router's own mesh address |
| The load part says a tagged machine cannot be shared. The page says the receiver of a share cannot be a tag | P-8's node need not be owned by a user for sharing's sake. Whether a shared-in user reaches a Tailscale Service is not known (study, "What I could not find out") |
| `RestrictNamespaces=` enforces nothing outside twelve architectures, by its manual; arm64 is not listed [p: systemd.exec(5)] | wick's own two units use it on an arm64 board. ARCH-24 |
| A room's link is in no zone, and the gatekeeper turns away what is in no zone [c: A87] | P-4's five kinds need no sixth. Rooms are not a network of a kind; they are links that only marked conversations cross |
| DLNA and mDNS are found by shouting on one link | The first record's finder (R4, R5) is how a room is found from home without standing on the home network. Until it exists, a streaming room needs a grant (section 2.6) |
| The second record's P-26: a cap never reaches a plan | The reserve and a room's memory are settings, not caps of the profile: they are written into units (section 4) |
| The second record's 2.10: "no memory limit set by wickd on itself" | Stays. Rooms are limited; wickd is not. The kernel is told to stop wickd last, but still can |
| parity 1.28 (file-sharing, media-and-downloads, extra-servers: "not planned") and features 13.1, 13.2, 13.8, 13.10, 7.33 | Out of date since A164. Section 11 lists the rows the planner would change |

---

## 0. Facts the design stands on

Each was read in the code at `c847705`.

| Fact | Where |
|---|---|
| The hosting job today gives a service on another device a name at home, keeps a public name, and compares the ways in. It runs nothing. Its `services` rows (name, address, door; 64 at most) are what this record calls known servers | `packages/router/src/jobs/hosting/mod.rs` (`Service`, `MOST_SERVICES`) |
| The root helper takes six kinds of request and no more: look, read a file, run, write a file, remove a file, is it private | `packages/router/src/linux.rs` `HelperAsk` |
| The helper has no power to mount or to make a namespace: its unit lists six capabilities, none of them `CAP_SYS_ADMIN`, and says `RestrictNamespaces=yes` | `server/systemd/wick-helper.service` |
| The helper writes a unit file only if it is a schedule's timer or its service: eight keys, no `%`, one program | `server/src/helper_content.rs` `UNIT_KEYS`, `unit_problem` |
| The helper's writable folders are worked out from the ways' declared files, and a test keeps its unit equal to them | `server/src/helper.rs` `writable_folders` |
| wickd already runs in the kind of room this record proposes: no capabilities, a read-only system, no devices, a filter on kernel calls | `server/systemd/wickd.service` |
| A program past its time limit is stopped and then waited for, with no limit on that wait | `packages/router/src/linux.rs` `wait_within` |
| The first guard lets the home bridge reach everything that is forwarded, and drops every other new conversation; a link it does not name can start nothing | `server/systemd/first-guard.nft`, chain `forward` |
| A job that lets something through the gatekeeper marks the conversation in its own table before the gatekeeper's chain, and the gatekeeper has one rule that accepts the mark | `packages/router/src/firewall.rs` `PINHOLE_MARK`; `jobs/gatekeeper/nftables.rs:1313`; A82 |
| Each job writes one file in the shared hosts folder, and a name equal to one the admin pages answer to is refused by name lookup | `programs/dnsmasq.rs`; A24, A43 |
| A session keeps the address its login came from, and reads it only to list sessions | `server/src/guard.rs` `Session.source`, `:961` |
| The software job shows how to install a missing program; it installs none. The helper lets `apt-get install` through only with `--only-upgrade` and package names | `jobs/software/mod.rs` `missing_card`; `server/src/helper_content.rs` `command_problem` |
| A need is a program or a file; a way may also say "cannot run here" from what it saw | `core/src/declare.rs` `Thing`; `core/src/job.rs` `Way::runs_here` (A117) |
| A request that is never stored repeats through the Schedules page (hosting's `update_now`) | `jobs/hosting/mod.rs`; A79 |
| A job makes a folder of its own with a declared `install -d` | `jobs/backup/mod.rs:215` |
| The machine, the applier, the journal, the concept and every program's reader live in the router package | `packages/router/src/` |
| The server names the router package's registry 59 times in 14 files, tests included | [m: `grep -rn "registry::" server/src`] |
| `wickd install` needs systemd, and says so in one sentence where there is none | `server/src/install.rs` (`Facts`); README |
| wick writes no boot file of the machine | A156 (`config.txt`) |

Sizes used for every guess below are the first record's: a new job with one way and its chapter is 90 to
110 KB of the board program, a new way 30 to 60 KB, a section 10 to 30 KB [e: measured lanes, the first
record, section 0].

---

## 1. The user's words, and the plain names

"Back up my laptop to the router." "A drive we can all open." "Play my films on the TV." "Let my phone reach
home." "Run my own thing on it." "My NAS is already there: show it." "Is my drive healthy?" "Who can open
this?"

| Plain word | Expert term | Meaning |
|---|---|---|
| **add-on** | supported application; a job of the add-on package | A personal server wick supports as part of itself: its page, its plan with keep or undo, its health, its backups, its numbers, its updates. |
| **add-on catalogue** | application catalogue with hardware requirements | The page `/add-ons`: every add-on, what it is for, which programs it drives, and whether it fits this machine. Drawn from the add-on jobs' own declarations. |
| **fit** | hardware requirement check | What an add-on needs of the machine (memory left, a store, a kernel part, a video part), judged against what wick read here: fits, fits with limits, or does not fit, each with the reason. |
| **room** | sandbox: namespaces, a control group, a system-call filter; a container | The walled place one add-on or one service of the owner's runs in: its own user, its own files, its own address, its own share of memory and processor. |
| **wall line** | sandboxing directive | One line of a room's unit that makes part of the wall. The lines are one named list, and the root helper writes no room without all of them. |
| **rooms' wall** | default-deny forward rules for the rooms' links (`table inet wick_rooms`) | The rooms' own firewall table: nothing in or out of a room except what a reach row let in. |
| **reserve** | resource reservation, done by capping the guests (cgroup v2 `memory.max`, `pids.max`, `cpu.weight`) | The memory and processor share kept for the router's own work, which no room can take. |
| **store** | data volume | The drive space for add-ons and for what people put there: always its own file system, never the router's own. |
| **shelf** | per-application data folder (a btrfs subvolume where there is one) | One room's own folder in the store. Only that room can write it. |
| **kept moment** | file-system snapshot, read-only | A shelf exactly as it was at one time, kept without copying it again. No room can see or delete it. |
| **second copy** | off-device backup | A copy of a shelf kept off this drive: on another drive, a known server, another wick, or an outside service. |
| **who may reach** | per-service access list | For one room: who may start a conversation with it. `home`, `mesh`, or devices by name. |
| **grant** | capability given to a sandbox | One thing a room is allowed beyond nothing: to use the internet, to be found from home, to use one device. |
| **host your own** | custom container workload | A service outside the catalogue, run from an image in a room. wick supports the room, not the service. |
| **known server** | external service record | A server that already runs at home on another machine. wick knows its name, door and health and who may reach it, and changes nothing on it. |
| **mesh** | overlay network: a tailnet, or WireGuard peers | The owner's private network across places. The first record's "anywhere network" (Tailscale) and the tunnel job's WireGuard ends. |
| **mesh door** | DNAT on a mesh interface, or Tailscale Serve | A door on the router's own mesh address that leads to one room, for people who were given a share of the router. |

Four words are taken and must not be used again. **Snapshot** is the usage job's counter sample, so a file
system's snapshot is a **kept moment**. **Shared folder** is NetworkManager's dnsmasq folder, so an SMB folder
is a **file share**. **Catalogue** alone is the block lists', so it is always **add-on catalogue**. **Hosting**
is a job that hosts nothing: its title would become "Known servers and names" (the id stays, so no file moves).

---

## 2. The shape in jobs, ways and the lifecycle

### 2.1 The three ways, as jobs

| The owner's way | In wick | Where |
|---|---|---|
| Built in | an add-on: one job per kind of server, one way per program that can do it | `packages/addons/src/jobs/` (new) |
| Hosted | "host your own": rows of the rooms job | `packages/addons/src/jobs/rooms/` (new) |
| Known | rows of the hosting job, which grows by suggestion and reading only | `packages/router/src/jobs/hosting/` (built) |

| Job (id) | What it owns | Ways | First built |
|---|---|---|---|
| `rooms` | the reserve; the rooms' range; the wall; the rooms' log; the list of every room as read from the machine; "host your own" rows | `systemd` (one way: the mechanism is systemd's units on both adapters) | first |
| `store` | drives seen; the store; shelves; kept moments; the second copy; health | `plain` (any adopted file system, as folders); `btrfs` (shelves as subvolumes, kept moments, a size per shelf) | first |
| `backup-server` | its room, settings, shelf and reach rows | `rest-server` (restic's own server, append-only); `time-machine` (Samba with its Apple module) | second |
| `streaming` | the same | `minidlna` (direct play); `jellyfin` (an image) | second |
| `file-share` | the same | `samba` | third |
| Personal VPN | nothing new: a catalogue entry that points at `tunnel` (and `anywhere-network` when the first record's T1 is built), and one recipe | - | with the catalogue |

No job is called "hosting package" or "containers": a job is named for the issue it solves (the first record,
2.1). Later add-ons (photos, passwords, sync) are each one more job with one way.

### 2.2 How a room is made: three shapes compared

| | A. A sandboxed systemd service | B. A Podman container | C. A small virtual machine |
|---|---|---|---|
| The interface wick writes | one unit file of about 40 lines and one for the room's link | the same unit whose program is `podman run` with a fixed shape of flags (or a Quadlet file where Podman has them) | a unit that starts a machine monitor with a kernel, a disk image and a tap link |
| What a caller must know | the program's path and words; which user it must be; what it writes | the image's name and digest; the doors it listens on; where inside it writes | an image of a whole system per service; memory given up front |
| Memory of its own | none: systemd applies the settings [e: load B1] | no daemon; one small monitor a container, size not found [p: load 53] | at most 5 MiB a machine, plus the guest's own kernel and system [p: load 45] |
| On disk | none on Ubuntu and Raspberry Pi OS | 40,726 kB installed, dependencies not counted [p: packages.ubuntu.com/noble/podman]; images of tens to hundreds of MB each [e: load B1] | the monitor and an image each |
| "Root inside the room" | not on the versions the targets have, as I read it: the plain setting maps root to root and the unit's user to itself; newer versions have more modes [e: from systemd.exec(5), `PrivateUsers=`, not read in full] | yes: root inside is an ordinary user outside | yes |
| What the wall rests on | this kernel | this kernel and the runtime | a second kernel |
| Where it cannot be | where there is no systemd (OpenWrt) | nowhere with systemd; where Podman is older than its Quadlet files the unit runs `podman run` itself (Debian 12 has 4.3.1, Ubuntu 24.04 has 4.9.3, Debian 13 has 5.4.2 [p: packages.debian.org, packages.ubuntu.com]; Quadlet came after 4.3 [e: from memory; its manual gives no version]) | where there is no `/dev/kvm`: not proven on a Pi, unknown on the board [p: load 42, 43] |

**Picked: A as the room, with B as its second adapter; C not built.** A is what wick already does for itself
and tests ([c: `server/systemd/wickd.service`]; A63's test reads every unit), it adds nothing to a machine
that hosts, and it is what the helper can check line by line. B is needed for two things A cannot do: run a
service that only ships as an image, and let an old server be root inside without being root outside. Both
adapters give the rest of the design the same thing, a room at an address with a shelf and caps, so the wall,
the reserve, the store, reach and the state rows do not know which made it. C fits the same interface and
stays out until a board shows `/dev/kvm` and an owner wants the stronger wall.

Not weighed further: Docker (a root daemon of 110 to 160 MB [p: load 53] that writes firewall rules of its
own [p: field 44]); LXC, Incus and systemd-nspawn (a whole system tree per service to look after, which is the
opposite of support); a kernel SMB server (no wall at all: server code in the router's kernel is what NetUSB
was [p: field 23]).

### 2.3 The room: one deep module

`packages/addons/src/room/`, beside the jobs, as `networks.rs` and `address_plan.rs` are beside the router's.
A sketch, not compiled; the names are the builder's, the rules under it are the design.

```rust
/// Everything a caller says about one room. Nothing here names a unit key, a namespace or a group.
pub struct Room {
    pub name: RoomName,     // one checked word: a to z, 0 to 9, "-"; 24 at most
    pub number: u8,         // its place in the rooms' range: 2 to 254
    pub runs: Runs,         // Program { path, words } or Image { name, digest }
    pub inside: Inside,     // ItsOwnUser, or RootInside (only the image adapter can)
    pub shelf: Shelf,       // None, Own, or OwnAndRead(&[other shelves])
    pub caps: Caps,         // memory in MB, tasks, processor in percent
    pub grants: Grants,     // internet, found_from_home, devices
    pub doors: Vec<Door>,   // what it listens on: tcp or udp, and a number
}
pub fn files(room: &Room, base: &Base) -> Vec<Command>;        // the units to write, whole
pub fn start(room: &Room) -> Vec<Command>;  pub fn stop(room: &Room) -> Vec<Command>;
pub fn looks(room: &RoomName) -> Vec<Look>;                    // what to ask about it
pub fn see(answers: &Answers) -> RoomSeen;                     // running or why not, memory now, restarts
pub fn unit_problem(path: &str, content: &str) -> Option<String>;   // what the root helper asks
```

Eight fields go in. About forty wall lines, a link with its addresses and roads, two checks and a reader come
out. That is the depth: an add-on's way says what its server is and never how it is walled.

**The wall lines** are one named list, `WALL`, in this module, each with the sentence of what it denies (the
study's walls W1 to W10 are its headings). Three rules:

1. `files` always writes every line of `WALL`. A grant changes a line's value in a way the list itself names
   (the internet grant adds a default road; a device grant adds that device and its group), never removes one.
2. `unit_problem` refuses a unit that lacks a line of `WALL`, holds a key outside the room's own list, holds
   `%`, runs anything with full powers except the two fixed lines the list names, or whose writable path is not
   under the store.
3. A test takes every room the package can make and, for each line of `WALL`, removes it and expects the
   refusal. So a wall line cannot be dropped by a later change without a test failing.

**The units a room is** (each a file under `/etc/systemd/system/`, written whole, read back in tests as A126
asks):

| Unit | Runs as | What it does | Its lines are |
|---|---|---|---|
| `wick-room-<name>.service` | the room's user | the service, inside the wall | `WALL`, the caps, `Slice=wick-rooms.slice`, the namespace of its link, `ExecCondition=` that the wall's table is loaded, one `ExecStart=` |
| `wick-room-link-<name>.service` | root, one shot | the room's network: a namespace, one short link to the router (`wr-<name>`), its address, roads back to those who may reach it, and a default road only with the internet grant | a closed list of `ip` lines with the room's own name and number |
| `wick-rooms.slice` (the rooms job's) | - | the reserve | the caps of section 2.4 |
| `srv-wick-store.mount` and `wick-store-unlock.service` (the store job's) | root | the store | section 2.5 |
| `<program>.service.d/wick-reserve.conf` (the rooms job's) | - | "stop this one last" for the router's programs | one key, one number |

A room has no bridge. Each has its own link to the router, so two rooms never share a wire and every packet
between a room and anything else passes the router's own rules. NetworkManager is told once, by a file of the
rooms job, to leave links named `wr-*` alone (a board check).

**Why the helper needs no new power and no new request.** Mounting, making a namespace and starting a walled
service are all done by systemd from unit files. The helper only writes those files and runs `systemctl`,
which it does today [c: the schedules way]. What grows is its list of unit shapes, and each shape's checker
lives with the module that writes it (ARCH-21).

### 2.4 The rooms job

Fields (all proposed):

| Key | Label | Kind | Default | Range |
|---|---|---|---|---|
| `on` | Host on this router | toggle | off | - |
| `range` | The rooms' addresses | text | `10.79.0.0/24` | a private block the address plan says is free (N-04) |
| `reserve_mb` | Kept for the router | number | proposed by the plan (study, H6) | from 256 to the memory less 128 |
| `processor_percent` | Most processor for all rooms | number | one core less than the machine has, as percent; 50 at least | 10 to every core |
| `own` | Your own services | lines as rows: name, image, doors, memory, who may reach | none | at most `most_rooms`; drawn only when `host_your_own` is true in `wickd.json` |
| `most_rooms` | Most rooms | parameter | 16 | 1 to 64 |
| `room_tasks` | Most tasks a room | parameter | 512 | 16 to 4,096 |
| `conversations_a_room` | Most conversations a room at once | parameter | 1,024 | 64 to 65,536 |
| `log_most_mb` | The rooms' log at most | parameter | 64 | 8 to 1,024 |
| `exposure_most_tenths` | A room's exposure at most | parameter | set after the first board run | 0 to 100 |

Sections: `now` (first card: how many rooms run, memory used of what rooms may use, the reserve, the memory
controller), `reserve`, `rooms` (every room read from the machine, whoever made it, with its add-on's link),
`own`. Metrics: `rooms_running`, `rooms_failed`, `rooms_memory`, `rooms_memory_most`, `rooms_stopped_for_memory`
(a count since start), `router_memory_pressure` (tenths of a percent), `reserve`, `memory_controller` (a
state).

What its plan writes when `on` is first kept: the slice unit; the wall's table (`/etc/wick/nftables/wick_rooms.nft`,
checked then loaded in one step, as every table is); the file that tells NetworkManager to leave `wr-*`; the
rooms' journal settings; the "stop this one last" drop-ins. Turning it off is refused while any room exists.

**The slice** (proposed values):

| Line | Value | Why |
|---|---|---|
| `MemoryMax=` | the machine's memory less `reserve_mb` | the reserve itself: when rooms reach it the kernel reclaims and kills inside the rooms only [p: load 46] |
| `MemoryHigh=` | nine tenths of that | rooms are slowed before any is stopped [p: systemd.resource-control(5)] |
| `MemorySwapMax=` | 0 | rooms never push the router into swap |
| `TasksMax=` | `most_rooms` times `room_tasks` | a fork bomb ends at the wall |
| `CPUWeight=` | 10 | a tenth of the default 100: under a fight for the processor, the router's programs win [p: systemd.resource-control(5)] |
| `CPUQuota=` | `processor_percent` | a hard ceiling that leaves a core's worth free |
| `IOWeight=` | 10 | where the disk's scheduler honours it; not known for the targets [p: load, "What I could not find out"] |
| `ManagedOOMMemoryPressure=` | `kill` | where `systemd-oomd` runs, it acts on rooms first [p: load 47] |

A slice whose name has a dash sits inside the slice named before the dash, so systemd would make an empty
`wick.slice` above this one, which carries no setting [e: systemd's naming of slices, from memory; the builder
confirms it or picks a name without a dash].

`reserve_mb` is checked against the machine at every look, not only at the plan: a settings folder restored on
a smaller machine is refused with one sentence (the reserve is larger than the memory), and nothing is worked
out silently.

**A room's number** is its place in the range. The add-ons of the catalogue have fixed numbers from one table
in the room module (2 to 31), so no two can meet and a test says so; a "host your own" row keeps the number it
was given when it was added (32 to 254).

**The wall** (`table inet wick_rooms`, one table, A22):

- forward: a new conversation leaving by a link `wr-*` that carries no door mark is dropped; a new conversation
  arriving from a link `wr-*` that carries no door mark is dropped;
- input: everything arriving from a link `wr-*` is dropped, except the ICMP errors IP needs, and name questions
  to the router when a room has the grant for names;
- a count: more than `conversations_a_room` conversations at once from one room's address are dropped, so one
  room cannot fill the kernel's table for the home.

The rules name links by their prefix, never an address the owner typed, and none names an uplink. IPv4 only
inside rooms at first: the table is of the `inet` family, so its drops hold for IPv6 too, and no reach row can
let IPv6 in (A-05: nothing is open in one family that is closed in the other).

### 2.5 The store job

**Two questions designed twice.**

| | Folders on any file system (`plain`) | Subvolumes on btrfs (`btrfs`) |
|---|---|---|
| The interface | `install -d` a folder per shelf | `btrfs subvolume create` per shelf; `snapshot -r` for a kept moment; a size by simple quotas |
| A caller must know | nothing but the shelf's name | the same: the store's kind is read from the machine by the shared module, and the command is built there |
| Kept moments | none | yes |
| A size per shelf | no: "not known", never a guess (A83), because finding a folder's size means walking it | yes, at once, from the file system's own count |
| Needs | nothing | the tools: 5,088 kB installed [p: packages.ubuntu.com/noble/btrfs-progs] |

Both are built: `plain` adopts what the owner already has, `btrfs` is what wick prepares. Two ways make the
seam real, and an add-on never knows which it stands on.

| | A drive of its own | A file of fixed size on the system drive |
|---|---|---|
| The interface | a mount unit for `/dev/disk/by-uuid/<id>` | a mount unit for `/var/lib/wick-store/store.img` with a loop device |
| Preparing it | erases a drive: a request with no undo | makes a file: undone by removing it while it is empty |
| Its size is | the drive's | fixed when made; that is the quota |
| For | every machine with a drive | a Pi with only its card: small things |

Fields (proposed): `drive` (a choice of the drives seen, each by model, size and serial; or "a file on the
system drive"), `file_gb` (8; 1 to what is free less 2 GB), `prepare` and `erase_word` (a request, A79, and the
drive's serial typed by the owner), `locked` (toggle; on for a drive wick prepares), `shelf_sizes` (lines as
rows: shelf, GB), `moments` (lines as rows: shelf, daily, weekly; `7 4` for a backup's shelf), `moment_now`,
`copy_to` (none, another drive, a known server), `copy_address`, `copy_login` (a secret), `copy_now`, `eject`
(requests). Parameters: `most_shelves` 32, `moments_most` 64 a shelf, `unlock_memory_mib` 64 (32 to 1,024),
`full_at_tenths` 900.

Sections: `now`, `drives`, `shelves`, `moments`, `second-copy`, `health`. Metrics: `store_state`, `store_size`,
`store_used`, `store_full`, `shelves`, `moments_kept`, `last_copy_age`, `drive_life_left`, `drive_temperature`;
a number that cannot be read is "not known" with why (BD-05).

Rules of the store, each a line of section 7:

- **Its own file system, always.** The plan is refused when the store's place is on the same file system as
  `/etc/wick` or `/var/lib/wick`.
- **Nothing waits for it.** The mount unit is wanted only by `wick-rooms.target`, has a time limit, and is in
  no `fstab`. A room that needs the store says so in its own unit and does not start without it.
- **Mounted so nothing on it runs:** `noexec,nosuid,nodev,noatime`. "Host your own" needs a place where images
  can run; that is a second mount of its own under `/srv/wick/images`, made only when `host_your_own` is on.
- **Asked about only by programs.** No way reads a file under the store. Every question is a program
  (`findmnt`, `lsblk`, `btrfs`, `df`) under the command time limit, and none walks the tree.
- **A locked store's key never passes through wickd.** Root makes it from the kernel's random bytes with one
  declared command and keeps it in a folder only root reads. The recovery passphrase is made the same way, kept
  in memory under `/run`, and shown once after the password, as a new tunnel end is (A71). The unlock asks for
  `unlock_memory_mib` of memory, never the tool's own guess, which can be 1 GiB [p: load 67]. The cipher is
  AES where the processor has its instructions and Adiantum where it does not (a Pi 4) [p: load 68].
- **Erasing a drive is the last step of its plan,** and the step before it reads the drive's serial and size
  again and stops if they are not what the plan showed.
- **Kept moments** are made by a request the Schedules page repeats (`moments daily 03:00 store moment_now=on`),
  as hosting's update is [c: `update_now`]. They live under `moments/`, which every room's unit hides.

### 2.6 An add-on job, the catalogue, and fit

**What every add-on job is.** An ordinary job in `packages/addons/src/jobs/<add-on>/`, in the lifecycle's order
(the code rule, A161), with these common fields: `on`; `name` (its name at home, such as `backups`);
`who_may_reach` (lines: `home`, `mesh`, or `device <name>`); `memory_mb` (its room's cap; the default is the
way's). Its way declares the files and programs of its room (through the room module), its settings file, its
shelf, its own table, and what it needs.

**Fit is data on the way's declaration** (ARCH-25). Today a need is a program or a file. An add-on's way also
says what it asks of the machine:

```rust
pub struct Fit {                       // a sketch
    pub memory_left_mb: u32,           // beyond the reserve
    pub store_gb: u32,                 // free in the store; 0 for none
    pub asks: &'static [Asks],         // MemoryController, Video(Decode|Encode, codec), Kernel("btrfs"), Podman
    pub limits: &'static [(&'static str, &'static str)],   // (when, words): "under 4 GB left", "direct play only"
}
```

One function in the shared layer judges it from facts wick already reads or can read as files: the memory and
the model (the board module, A154), the reserve (the slice), the store's free space, the kernel's controllers,
the video parts under `/sys/class/video4linux`. The answer is `Fits`, `WithLimits(reasons)` or
`DoesNot(reasons)`, and it is the same answer on the catalogue page, on the add-on's own page, in its check
(a plan is refused when it does not fit, naming the reason) and in an agent's `look`.

**The catalogue page** (`/add-ons`, wickd's own, like `/concepts`) names no add-on: it walks the add-on
package's jobs and draws, for each, what it is for, what it drives, its fit here, whether it is on, its health,
and a link. An entry may point at a job of the router package (the Personal VPN). The page asks the machine
nothing new: it uses the looks the jobs already have.

**The first add-ons** (values proposed; a fit with no source beside it is the class the load part put the
service in [e: load A5]):

| Add-on, way | Runs in its room | Needs installed | Fit | Its own fields | What the helper must check |
|---|---|---|---|---|---|
| Personal VPN | nothing: WireGuard is in the kernel | as the tunnel job | every class; the speed the board can carry is said from a table of known chips [p: load 74] | none of its own: the recipe "Add a device" fills the tunnel's form (a new end and its code to scan), and, when asked, the door and the public name | nothing new |
| `backup-server`, `rest-server` | restic's REST server as its own user, with the words that make it append-only and give each person only their own folder [p: field 47] | the server program (whether the base systems package it: not known) | 128 MB left; a store | `people` (lines: one name each; a password made by wick and shown once), `size_gb` a person | the program's exact words |
| `backup-server`, `time-machine` | Samba with its Apple module, one share a Mac with a size [p: field 46] | Samba: 4,959 kB and its libraries 29,237 kB installed [p: packages.ubuntu.com/noble/samba, samba-libs] | 128 MB left; a store whose file system keeps extended attributes [p: load 23] | `macs` (lines as rows: name, GB) | its settings file: only the lines the way writes |
| `streaming`, `minidlna` | minidlna as its own user, reading shelves it was given, writing only its database | 460 kB installed [p: packages.ubuntu.com/noble/minidlna] | 128 MB left; a store; with limits: big libraries build their database slowly [p: load 24] | `folders` (which shelves it may read); `found_from_home` (a grant) | its settings file |
| `streaming`, `jellyfin` | Jellyfin's image | Podman | 4 GB left [p: load 4]; with limits everywhere but x86: direct play only [p: load 75, 76] | `folders` | the image adapter's flags |
| `file-share`, `samba` | Samba, SMB 2 and 3 only | Samba | 128 MB left; a store | `shares` (lines as rows: name, who reads, who writes), `people` | as Time Machine |

Three honest edges, each a line on the page and not a secret of the design:

- **Samba may need to be root inside its room.** If it does, both Samba ways use the image adapter (root
  inside, an ordinary user outside), and need Podman. The file share's builder finds this out first (study,
  "What I could not find out").
- **A streaming server is found by shouting on one link.** A room is on no shared link. Until the first
  record's finder repeats searches between home and the rooms (R4, R5), the `found_from_home` grant puts the
  streaming room's link into the home bridge instead. That room is then a device on the home network like a TV
  box: its user, files and caps hold, and its network wall is the home network's own. The plan says so.
- **The internet grant is designed only as far as its wall line.** None of the first add-ons needs it. How a
  granted room's conversations are let out, and how address sharing covers the rooms' range, is the first task
  of "host your own" (RM-7), its first user.
- **Updates.** A program of the base system is updated by the software job (signed, A53). The software job
  gains one request, "install what this way needs", which names a need that some way declares and never a free
  package name (ARCH-26). An image is fetched by a request of its own into the images' place, named by its
  digest, and started only by a later plan, as downloaded lists are (A88).

### 2.7 Reach

**Rows.** Each add-on's `who_may_reach` lines become rules in that add-on's own table, `inet wick_<job>`, in
one chain that runs just before the gatekeeper's (as door forwarding's pinholes do, A82):

```
iifname { <home links> } oifname "wr-<room>" ip daddr <room> tcp dport <door> ct state new ct mark set ct mark or <door mark>
iifname <mesh link> ip saddr { <devices> } oifname "wr-<room>" ip daddr <room> tcp dport <door> ct state new ct mark set ct mark or <door mark>
```

The table holds no accept and no drop. It can only mark, and only a conversation whose way out is its own
room's link and whose destination is its own room's address. One grant adds one more shape: with the internet
grant, a conversation that starts in its own room and leaves by a road out. Nothing that arrives from an
uplink is ever marked. The gatekeeper's existing rule accepts the mark;
the rooms' wall drops what has none. "From" is built from a closed choice: the home links (from the networks
module once the first record's ARCH-1 lands; `home_interfaces` until then), the mesh links as the running
gatekeeper table names its tunnel zone (A42), and devices on either by their address as read at the look. A
device that is gone drops out at the next plan; a new device of the same person is not let in until the owner
adds it. No free text reaches the "from" of a rule.

**Names.** An add-on writes one hosts file of its own in the shared folder for `<name>.<local domain>` (A24).
The name is refused when it is one the admin pages answer to (`/run/wick/admin-names`, A43), one name lookup
gives, or one a known server has.

**The mesh, three ways** (study, "Reach"):

| Way | Who it serves | Built by |
|---|---|---|
| The room's own address, routed | the owner's own devices: Tailscale with the rooms' range among the networks to offer, and wick's own WireGuard ends with the range among their allowed addresses | RC-3: one suggested line for the tunnel's (or anywhere network's) offer; the overlap check of the first record's P-10 |
| A mesh door | people who were given a share of the router | RC-4: door forwarding gains a side (a door may open on a mesh link, to a room, for chosen senders), so every door stays on one page and in one table. Tailscale's Serve is a second way of the same door, declared by the anywhere network, never Funnel |
| A Tailscale Service | the owner's tailnet, by Tailscale's own grants | not built (section 9) |

**Two rules the mesh door waits for.** Sessions are tied to their address (ARCH-23), because a browser sends
the admin's cookie to every door of the same name. And a mesh door's number is never one the admin pages
listen on.

### 2.8 Known servers

The hosting job's rows are known servers already. It gains reading and suggesting, and no power:

| Level | What wick does | How | Built? |
|---|---|---|---|
| 0 | knows its name and door | the `services` rows | built |
| 0 | knows its health | reads the health checks' results file, named once for all jobs [c: `programs::wickd::HEALTH_RESULTS`, A139]; offers one suggested check line (A58) | RC-5 |
| 0 | wakes it | the devices job's wake-up packet | built |
| 1 | lets the mesh reach it | one suggested line for the gatekeeper's rules for traffic passing through: the mesh link, its address, its door (A58) | RC-5 |
| 2 | sends copies to it | the store's second copy reads known servers from hosting's own file on the machine (A23), and keeps a login the owner gives in an owner-only file | SR-7 |
| 3 | reads its own state with a token | a way per product | not built (study, H12) |
| 4 | changes it | - | never (P-45) |

### 2.9 Where the code lives: three shapes compared

| | A. A second package in the one program | B. More jobs in the router package | C. A second program |
|---|---|---|---|
| The interface | `wick_addons::registry::built()` beside the router's; one list in the server that joins them | none new | a door between two programs, a second list for the helper, a second set of units |
| A caller must know | which package a job is in: nothing, the server reads one list | nothing | which program to ask |
| Bytes | 1.0 to 1.4 MB of the 12,000,000 [e: section 8], of which the package itself is about 0.85 to 1.2 MB and can be left out of an image that can host nothing by a build switch, as the simulated machine is left out of the board build (A10) | the same, in every build | its own budget |
| What it asks first | ARCH-20: the server names one package today | nothing | much |
| Risk | the add-on package must stand on the router package's machine, applier, journal, concept and readers | the router package's "closed list of 29" becomes a list of everything | two programs to install, start, watch and keep in step |

**Picked: A.** The architecture's own "Parts" and parity 1.28 already promise it. The add-on package may name
core and the router package's lower layers (programs, shared facts, the concept, the machine seam), and never
`wick_router::jobs` (the structure test's rule 8, with one more row of layers). "Jobs never import jobs" holds
across packages by the same test (A139).

**A router that hosts nothing pays nothing.** Four named tests hold it (story AD-2 writes them):

1. `nothing_of_the_add_on_package_is_on_a_machine_that_hosts_nothing`: on the simulated machine, after a first
   start and after every page of the package was opened and saved once in observe mode, the list of commands
   run is empty and no file was written.
2. `an_add_on_that_is_off_asks_one_question`: with a counting machine, a look of an add-on that is off asks at
   most its room's one `systemctl show`; the health tick asks nothing for the package.
3. The gate's own size step: the board program stays under 12,000,000 bytes (A153), and the gate prints the
   add-on package's share, measured by building once without it.
4. The second record's `memory_stays_under_the_budget` (MS-7), run with the package in: idle after every page
   stays under the small profile's 20 MB (A20).

### 2.10 The lifecycle of a hosted thing

A hosted thing follows look, choose, check, plan, apply, keep or undo, with nothing special. What each stage
means for it:

| Stage | For an add-on |
|---|---|
| Look | its room's unit and state (`systemctl show`), its settings file, its table as it runs, the store's state, the reserve. Never a file under the store |
| Check | fit; the store is there and is its own file system; the memory controller is on; the rooms' wall is loaded; the name is free; every reach row names something that exists |
| Plan | write its settings file, its hosts file, its table (checked, then loaded), its link unit and its room unit; reload; start. Every step high impact: a room is new code running and a new listener |
| Apply | through the applier and the helper, as any plan. Each start has a short time limit of its own in the unit |
| Keep | the banner shows the room's state from the machine while the window runs, so the owner keeps what they saw start |
| Undo | stop the room and its link, remove or put back every unit and file, load the old table. **The shelf and everything in it stay** |

**What undo means when data was written.** Undo puts the machine's settings back. It never removes data. A
shelf made by a plan that was undone stays, empty or not, and the Store page lists it with its size and "no
room uses this shelf". Removing a shelf is a request of the store job with no undo, the shelf's name typed,
high impact, never an agent's without the owner, never a schedule's, never at boot (P-40).

**A plan that changes a service's version** cannot promise an exact undo once the service has changed its
data's format. So the step before the change keeps a moment of the shelf when the store can, the undo rolls
the shelf back to it, and when the store cannot (the `plain` way) the plan says in its first sentence that it
cannot be undone, as upgrades say today.

**Long work** (fetching an image, a second copy, a restore of a shelf) runs as a background unit and is a
request of its own, so no keep window ever waits for it (the software job's pattern).

**At boot.** The tables are loaded before the network by `wickd apply-kept`, like every wick table (each
add-on declares it, A39). Rooms are started by systemd itself, after that stage and after the store's mount,
through `wick-rooms.target`. In observe mode `apply-kept` loads only the guard (A103), so the rooms' wall is
not there and no room starts: fail closed. Rooms are not "watched" (A101): a room that keeps failing is left
stopped after a few tries, and that is news for the monitor, not a reason to start it again.

**An agent** proposes like the owner. Every plan of the package is high impact, so it waits for the owner
(A17). The numbers and states of add-ons are open to a token that may read; the names of people and devices in
reach rows are personal (A99, P-23).

---

## 3. What wickd keeps as state: rows for the state view

The package adds almost nothing to wickd's memory, on purpose: what runs is read from the machine at each look
(the second record, 1.2: seen state is never stored).

**Group 1, in wickd's memory.** No new table. The package adds rows to tables that exist: `jobs` (one per job
of the package), `answers`, `plans`, `parameters`, and, when the owner arms them, `checks` and `numbers`.

**Group 2, on disk.** The store has no file of wick's own on it: wick knows it by its file system's id, which
is a field of the store job's settings.

| Table | Plain name | Where | One row is | Written at | Read at | Cap | Shown |
|---|---|---|---|---|---|---|---|
| `settings-files` (grows) | Each job's settings | `/etc/wick/<job>.json` | as today, for the package's jobs | keep | start | each list's own cap | Open; logins and passwords Secret |
| `kept-tables` (grows) | Each job's firewall table | `/etc/wick/nftables/wick_rooms.nft` and one per add-on | one job's table as text | apply | start; look | `most_rooms`; a reach list's cap | Open; a device's address Personal |
| `room-files` | What a room is made of | `/etc/systemd/system/wick-room-*.service`, `wick-room-link-*.service`, `wick-rooms.slice`; `/etc/wick/rooms/<room>/` | one file: its path, the job and way that wrote it, whether it holds a secret | apply | look | `most_rooms` | the path Open; the text never shown (the second record, 1.5) |
| `store-key` | The store's key | a folder only root reads | one key | apply (lock), by root | the unlock unit | one | Secret; wickd never holds it |
| `copies` | Second copies made | `/var/lib/wick/store/copies.json` | one run: when, which shelf, where to, how much, how it ended | a copy ends | look | `copies_kept` | Open; the place's address Personal |

**Group 3, held by the machine.**

| Table | Plain name | Expert name (the question) | One row is | Shown |
|---|---|---|---|---|
| `rooms` | The rooms | `systemctl show wick-room-<name>.service -p ActiveState,Result,MemoryCurrent,MemoryPeak,TasksCurrent,NRestarts,ActiveEnterTimestamp`, one question a room | one room: running or why not (stopped for memory is a result of its own); memory now and at its most; tasks; restarts; since when | Open |
| `rooms-share` | What rooms use together | `systemctl show wick-rooms.slice -p MemoryCurrent,MemoryPeak,MemoryMax,TasksCurrent` | one number each: used now, used at most, the cap, tasks | Open |
| `pressure` | How hard the machine is pressed | `/proc/pressure/memory`, `cpu`, `io` | one line a kind: the share of time something waited | Open |
| `controllers` | What the kernel can limit | `/sys/fs/cgroup/cgroup.controllers` | one word a controller | Open |
| `drives` | Drives | `lsblk -J -b -o NAME,SIZE,TYPE,FSTYPE,UUID,MOUNTPOINT,TRAN,RM,ROTA,MODEL,SERIAL` | one drive or part: what it is, how big, what is on it, how it is joined | Open to the owner; a serial is Personal to an agent |
| `store` | The store | `findmnt -J <store>`; `df -B1 --output=size,used,avail <store>` | one fact: mounted or not, its kind, size, used | Open |
| `shelves` | Shelves | `btrfs subvolume list`, `btrfs qgroup show --raw` (the `btrfs` way); the folder names (the `plain` way) | one shelf: its name; its size and cap where the file system counts them | Open |
| `moments` | Kept moments | `btrfs subvolume list -s` | one moment: of which shelf, from when | Open |
| `drive-health` | The drive's health | `smartctl -j -a <drive>` where installed; `/sys/block/mmcblk*/device/life_time` for a card | one fact: wear, heat, errors, or "not known" and why | Open |
| `firewall` (grows) | The firewall | `nft -j list ruleset` | the rooms' table and each add-on's, among the others | as today |

The `rooms` table is the one place that shows every room, whoever made it: the rooms job's page and the state
view read the same question. A room's log is not a table: it is read on the room's page, a page at a time,
from the rooms' own journal, and counted as Personal (it may name people).

---

## 4. The caps the memory profile sets

**What is not a cap.** `reserve_mb`, a room's `memory_mb`, `room_tasks`, `processor_percent`, a shelf's size,
how many moments are kept. Each is written to the machine by a plan, so by P-26 the profile may not set it:
the same settings folder must make the same plan under both profiles.

**What is a cap** (it bounds what wickd keeps or accepts; values proposed):

| Cap | Where | Small | Roomy | Bounds | Waits for |
|---|---|---|---|---|---|
| `copies_kept` | the store job | 20 | 200 | the `copies` file | SR-7 |
| `room_lines_shown` | the rooms job | 100 | 1,000 | lines of a room's log read for one page | RM-5 |
| `answers_kept_most_kib` (the second record's) | wickd | 2,048 | 16,384 | the package's answers are inside it; nothing new | ARCH-17 |
| `history_memory_most_kib` (today's) | the monitor | 2,048 | 8,192 | the package's watched numbers are inside it | the first record's M0 |

**The same in both, on purpose:** `most_rooms` (16), `most_shelves` (32), `moments_most` (64), the reach
lists' caps, hosting's `most_services` (64) [c]. They are list caps like `most_rules`, and an owner with a big
machine sets the one they need.

**The ledger** (P-28). At the caps the package adds to wickd's memory, in both profiles: settings of five jobs
at about 4 KB each; answers of about 10 KB a job (inside the answers' cap); four watched numbers
(`rooms_memory`, `router_memory_pressure`, `store_full`, `drive_life_left`) at 43,280 B each (inside the
monitor's cap) [e: the monitor's size per history, from the space study]. About 0.25 MB in all [e: 20 + 50 +
173 KB], and under 0.1 MB with every add-on off [e: the jobs' rows alone]. The ledger test reads the real
numbers once ST-4 exists.

---

## 5. Seams and recordings

**Nothing new at the machine seam.** Every question is a program or a file; every change is a command or a
whole file. The Linux adapter needs nothing. A room is text until systemd starts it, so on the simulated
machine a room is the units a plan would write and the commands it would run, and both are compared with what
is expected, line for line. No real container and no real drive are needed for any test in this record but
the board list.

**How each thing is tested without the thing.**

| Thing | On the simulated machine | Only on a board |
|---|---|---|
| A room's walls | the unit's text: every wall line there; the helper's refusal when one is not (2.3, rule 3) | from inside a room: the admin door, the MCP path, a home device, the internet, `/etc/wick`, another room, each fail; `systemd-analyze security` under the named number |
| The reserve | the slice's text against a recorded `/proc/meminfo`; a refusal with no memory controller | a room made to take all it may, while `wickd check` exits 0 and a ping loses under a named share |
| The rooms' wall | the table's text; every add-on's table marks only into its own room | a scan from the guest network and from an uplink namespace finds nothing |
| A full store | a store board whose `df` answer is full: add-ons say so; every router job's look and plan is byte-equal to the board with no store | a store filled for real; the journal still takes lines |
| A dying drive | a store board whose programs fail or run past the limit: the Store page says "not known" and why; the helper's place is free again (ARCH-22) | a USB drive pulled while a room writes |
| A missing drive at boot | the mount unit's text names no target of the base system | a boot with the drive out: routing up in the usual time |
| Erasing the wrong drive | a board whose `lsblk` answer changes between plan and apply: the plan stops before the erase | - |
| A locked store | the commands recorded; the key's text in no page, journal line or answer (a marker word, as the state view's tests use) | an unlock at `unlock_memory_mib` on a 512 MB machine |
| A router that hosts nothing | the four tests of 2.9 | idle memory on the board |

**Boards for tests** (the first record's ARCH-4: a board in a test). The store and rooms need boards that do
not exist: no drive; a USB drive in ext4; a btrfs store with three shelves and kept moments; a locked store,
locked and open; a store 99 % full; a drive that answers with errors; a Pi with no memory controller; a room
running, a room stopped for memory, a room that never started. Synthetic ones can start the work and are
marked so.

**Recordings only the owner can make**, each cleaned by the script before it enters the repository (drive
serials and labels are private values and need rules there):

- `lsblk -J -b -o ...` on the board with its NVMe drive, and with a USB drive joined;
- `findmnt -J` and `df -B1 --output=...` of a mounted store;
- `/sys/fs/cgroup/cgroup.controllers`, and `/proc/pressure/memory`, `cpu`, `io`;
- `systemctl show` of a small walled test service: running, stopped by its memory cap, stopped by its condition;
- `systemd-analyze security --json=short` of that service and of `wickd.service`;
- `btrfs subvolume list`, `btrfs qgroup show --raw`, `btrfs --version`;
- `smartctl -j -a` of the NVMe drive, and of a USB drive through its bridge;
- `/proc/filesystems`; `ls -l /dev/kvm`; the names under `/sys/class/video4linux/`;
- `podman version --format json` where it is installed;
- on a Raspberry Pi: the same controllers file before and after the kernel's command line is changed.

---

## 6. Lock-out and undo

| A plan that | Can break | Covered by | Refused when |
|---|---|---|---|
| turns hosting on (the rooms job) | nothing of the owner's: it writes a slice, a table that only matches rooms' links, a log setting and "stop last" lines | keep or undo removes all of it | the memory controller is missing; the reserve is over the memory; the range overlaps anything in the address plan |
| lowers the reserve | the router's own work under load | high impact; keep or undo | it is under the floor (256 MB proposed, or what the router uses now) |
| adopts a drive as the store | nothing | keep or undo: unmount, remove the unit | its file system keeps no owner per file (for rooms); it holds `/etc/wick` or `/var/lib/wick`; something else has it mounted |
| prepares a drive | everything on that drive, for good | **no undo.** A request; the plan's first sentence says so and names the drive by model, size and serial; the owner types the serial; the erase is the last step, after the serial is read again | the drive is the one the system runs from; it holds a file system wick can read that is not empty, unless the owner typed the serial; an agent, a schedule or boot asks |
| locks a store | the data, if key and passphrase are both lost | only when the store is prepared; the passphrase is shown once and the Backup page reminds the owner until they say they have it | - |
| turns an add-on on | nothing of the router's (the reserve); the add-on's doors appear for those who may reach it | keep or undo: stop, remove units and files, load the old table; the shelf stays | it does not fit; no store; the rooms' wall is not loaded; a reach row names a guest network or an uplink; its name is an admin name |
| changes who may reach | whoever relied on it | keep or undo | as above |
| turns an add-on off | its users | keep or undo starts it again; the shelf stays | - |
| removes a shelf | its data, for good | **no undo.** A request; the shelf's name typed | a room uses it; an agent, a schedule or boot asks |
| updates an add-on's program or image | the format of its data | a kept moment first, and undo rolls the shelf back to it; where the store cannot, the plan says it cannot be undone | the store has no room for the moment |
| offers the rooms' range to the mesh | nothing here; another device's route could overlap | the first record's P-10 check at every look; keep or undo | the range overlaps a network another device offers |
| ejects the store | every add-on that uses it stops | keep or undo mounts and starts them again | - |

**Can anything here lock the owner out?** Three things could, and each is closed. The wall's table matches
only links named `wr-*` (a test reads every rule), so it cannot drop an admin conversation. Memory is held by
the reserve, and the plan that lowers the reserve is high impact with keep or undo. And the boot never waits
for the store. The mesh rules that could close the way in are the first record's (P-9, P-10) and are not
changed here.

---

## 7. What may never happen: refusals, each with its test

"Text" is a test on the simulated machine over a plan's files and commands. "Helper" is a test of the root
helper's refusal. "Declared" is a test that reads every way's declaration, as A139's test reads the jobs.

| # | Never | Refused by | Test |
|---|---|---|---|
| 1 | A room that runs as root or as `wick`, or with a capability | the room module; the helper | helper: `a_room_is_never_root_and_never_wick` |
| 2 | A room unit that lacks a wall line | the helper (`unit_problem`) | helper: `every_wall_line_missing_is_refused`, one case a line |
| 3 | A room that can read `/etc/wick`, `/var/lib/wick`, the helper's folder, `/run/wick`, NetworkManager's connections, Tailscale's state or SSH's keys | the wall lines | helper: a unit with one of the paths taken off the hidden list is refused |
| 4 | A room that writes outside its shelf | the wall lines | helper: `a_room_writes_only_under_the_store` |
| 5 | A room started while the rooms' wall is not loaded | the unit's own condition | helper: a unit without the condition is refused; board: with the table removed the room does not start |
| 6 | A rule of the package that names an uplink, or that accepts anything | the table builders take "from" only from the closed choice | text: `no_table_of_the_add_on_package_names_an_uplink_or_accepts` |
| 7 | An add-on's table that marks anything but a conversation into its own room, or, with the internet grant, one that starts in its own room and leaves by a road out | the table builder | text: `an_add_on_marks_only_into_its_own_room_or_out_of_it_when_granted` |
| 8 | A reach row for a guest network | the job's check | job test, with the guest bridge on the board |
| 9 | A name for a room that the admin pages answer to | the job's check, from `/run/wick/admin-names` | job test |
| 10 | A door of a room on an address and number the admin pages listen on | door forwarding's check (RC-4) | job test |
| 11 | `tailscale funnel`, by any plan of any job | no way declares it, so core, the machine and the helper refuse it | declared: `no_way_declares_funnel` (beside the first record's way-in tests) |
| 12 | A store on the file system that holds wick's own state | the store's check | job test, with a board whose root holds the place |
| 13 | A mount of the store that the base system waits for | the store's way; the helper's check of the mount unit | text: `nothing_of_the_base_system_waits_for_the_store`; helper: a mount unit that names `local-fs.target` is refused |
| 14 | A job of the router package that reads or writes under the store | nothing to refuse: it must not be declared | declared: `no_router_way_declares_anything_under_the_store` |
| 15 | A look that reads a file under the store, or walks it | the same | declared: every question of the package about the store is a program; none is `du` or `find` |
| 16 | A plan that deletes a shelf, a kept moment or a drive's contents without being a request with the name typed | the store's check | job test; and declared: the commands that delete are rated high and belong to request steps only |
| 17 | An erase of a drive whose serial is not the one the plan showed | the step before the erase | text, with a board that changes between plan and apply |
| 18 | The store's key or the recovery passphrase in a page, a plan, the journal or an agent's answer | the commands that make them run as root and write files wickd never reads | text: the marker word is in no drawn tree and no journal line |
| 19 | "Host your own" rows taken while `host_your_own` is not true in `wickd.json` | the rooms job's check; the field is not drawn | job test; and no agent tool can set the key (as `without_wicks_firewall`) |
| 20 | An image started that was not fetched by its digest | the image adapter | text |
| 21 | Hosting on a machine whose kernel cannot cap memory | the rooms job's check | job test, with the board that has no controller |
| 22 | A reserve the profile set, or a cap that changed a room's unit | P-26's test, with the package's jobs added | the second record's `the_same_change_makes_the_same_plan_under_both_profiles` |
| 23 | wick writing the machine's boot files | no way declares them | declared: no path under `/boot` in any declaration |
| 24 | Anything of the package on a machine that hosts nothing | the plans make things only when turned on | the four tests of 2.9 |

---

## 8. The build order, as tickets

### 8.1 Seven tickets for the architect's file (ARCH-20 to ARCH-26)

For the lead to copy into `docs/board/issues/ARCH.md`; this record does not write there.

#### ARCH-20 · Medium · The server knows one package, so a second has no place to plug in
- **Kind:** debt
- **Where:** `server/src/`: `registry::` is written 59 times in 14 files, tests included [m: grep]; `lifecycle.rs:407` builds its jobs from `wick_router::registry::built()`
- **Seen:** the glossary says a package is a group of jobs one server hosts and the router is the first; the server names the router's registry directly for its jobs, one job, a way, the ids, the areas, the planned list, the job commands and who shows people
- **Expected:** architecture, "Parts": later packages plug into the same server without touching core
- **To see it:** `grep -rn "registry::" server/src | wc -l`
- **Smallest fix:** one module, `server/src/packages.rs`, that joins every package's list behind the same eight names; the server names it and no package
- **Checks when fixed:** a test package with one job, built only in tests, shows on `/concepts`, in a layout and in the helper's known ways without a line of the server naming it

#### ARCH-21 · Medium · The helper's unit check knows one shape, and it lives far from who writes the unit
- **Kind:** debt
- **Where:** `server/src/helper_content.rs` `UNIT_KEYS`, `unit_problem`
- **Seen:** every file under `/etc/systemd/system/` is judged as a schedule's timer; the eight allowed keys are the schedules way's, typed a second time in the server
- **Expected:** A126: a file wick writes is checked line for line by the reader of the module that writes it. A room needs five more shapes (a room, its link, the slice, a mount, a one-key drop-in)
- **To see it:** read `unit_problem`: the word "schedule" is in its refusals
- **Smallest fix:** a table of unit shapes, each a path pattern and a checker owned by the module that writes it (`programs/systemd_timers`, `wick_addons::room`, `wick_addons::store`); the helper picks by path and refuses a path no shape claims
- **Checks when fixed:** the schedules' unit tests pass unchanged; a unit at a path no shape claims is refused; each shape's writer output passes its own checker for every case its job's tests make

#### ARCH-22 · Medium · A program that will not die holds one of the helper's places for ever
- **Kind:** bug
- **Where:** `packages/router/src/linux.rs` `wait_within` (the `kill` and then `wait` at its end)
- **Seen:** past its time limit a program is sent the stop signal and then waited for with no limit. A program stuck on a dead drive cannot take the signal until its read returns. The helper serves 8 requests at once by default, so eight such questions stop every look and every plan that needs root
- **Expected:** README, `command_time_limit_seconds`: "A program still running after this is stopped", and the lifecycle goes on
- **To see it:** in a test, a child that cannot be stopped for a minute: by the code the call returns only after the minute; not run
- **Smallest fix:** after the stop signal wait a short named time, then give the child to a reaper and return "ran too long"; count the children not yet gone and refuse new programs of the same way while the count is at a named limit
- **Checks when fixed:** that test returns within the limit plus two seconds; the helper answers a ninth request while eight children hang

#### ARCH-23 · Medium · A session is not tied to the address it came from, and browsers do not keep cookies apart by door
- **Kind:** gap
- **Where:** `server/src/guard.rs` `Session.source` (kept; read only at `:961`)
- **Seen:** a session cookie is good from any address that may connect. A browser sends a cookie to every door of the same name [p: RFC 6265, section 8.5]. Today nothing else answers on the router's name, so nothing is open
- **Expected:** the brief's rule: a hosted service can never reach the admin pages. A service given a door on the router's own name would be handed the owner's cookie by the owner's own browser
- **To see it:** log in from one address; send the cookie from another address that may connect. By the code it is taken (`source` is compared nowhere); not run
- **Smallest fix:** a session is good only from the address it was made from (a login from another address is a new session); and door forwarding refuses a mesh door until this is so
- **Checks when fixed:** a cookie replayed from a second address gets the login page and one journal line; the owner's own session is unharmed

#### ARCH-24 · Low · `RestrictNamespaces=yes` may do nothing on the board, by systemd's own manual
- **Kind:** gap
- **Where:** `server/systemd/wickd.service`, `server/systemd/wick-helper.service`
- **Seen:** the manual lists twelve architectures on which the setting is enforced and says it enforces nothing on others; arm and arm64 are not in the list [p: systemd.exec(5), read 2026-12-01]
- **Expected:** the units' own comments count on it
- **To see it:** on the board, a short walled service with the setting that tries to make a new network namespace
- **Smallest fix:** find out first. If it is not enforced: deny the two kernel calls by name in the filter, and say in the unit what is and is not held
- **Checks when fixed:** the board's record says which; the room's wall lines (2.3) do not count on the setting either way

#### ARCH-25 · Low · A way can say which programs it needs, not what hardware
- **Kind:** gap
- **Where:** `core/src/declare.rs` `Need`, `Thing`
- **Seen:** "needs 4 GB left" or "needs a store" has no place in a declaration, so it would be written as a check in each job, and no page could list what fits
- **Expected:** A16: a way declares, as data, what it needs
- **Smallest fix:** `Fit` on the way's declaration and one judge in the shared layer (2.6)
- **Checks when fixed:** every way of the add-on package has a `Fit`; the catalogue page, the job's check and `look` give the same answer on three recorded boards

#### ARCH-26 · Low · wick can say how to install what a way needs, and cannot install it
- **Kind:** gap
- **Where:** `packages/router/src/jobs/software/mod.rs` `missing_card`; `server/src/helper_content.rs` `command_problem`
- **Seen:** the Software page prints the install command for the owner to type
- **Expected:** the owner's "direct integration and support": an add-on is turned on from its page
- **Smallest fix:** one request of the software job, "install what this way needs": the package is taken from a declared need, never typed; signed as upgrades are (A53); run as a background unit; the plan says it is not undone by Keep
- **Checks when fixed:** a package that no way declares is refused by the job and again by the helper; the install's words carry the three signature settings

### 8.2 Stories

Each is one builder. Sizes: S under a day, M a few days, L a week. KB are guesses of the board program
[e: the first record's sizes of past lanes: a job with a way and a chapter 90 to 110 KB, a way 30 to 60 KB, a
section 10 to 30 KB].

**RM: rooms and the reserve.**

| Story | What | Files | Size | After | What proves it |
|---|---|---|---|---|---|
| RM-1 | The room module: `Room`, `WALL`, the room's and the link's unit text, the reader | `packages/addons/src/room/` (new) | M, 25 to 40 KB | AD-2 | every wall line is in every unit the module can make; a unit read back gives the same `Room` |
| RM-2 | The helper learns the room's shapes from the module | `server/src/helper_content.rs`, `packages/addons/src/room/check.rs` | M | ARCH-21, RM-1 | section 7, rows 1 to 5 |
| RM-3 | The rooms job: on and off, the slice, the controller check, its numbers | `packages/addons/src/jobs/rooms/` (new), a chapter | M, 90 to 110 KB | RM-1 | the slice's text against the recorded memory; refused with no controller; turned off, nothing is left |
| RM-4 | The wall and a room's link: `wick_rooms`, loaded before the network; NetworkManager told to leave `wr-*` | `jobs/rooms/wall.rs`, one declaration line for the boot stage | M, 20 to 30 KB | RM-3 | the table's text; section 7, rows 6 and 7; the boot stage's test loads it |
| RM-5 | The rooms' own log and its limits | `jobs/rooms/`, the room module | S | RM-3 | a room's lines are in the rooms' journal only; the cap is in the written file |
| RM-6 | Pressure and stopped rooms as watched numbers with limits; the rooms in the state view | the monitor's table of watched numbers; `programs/` readers | S | the first record's M0, M3; ST-2 | a room stopped for memory is one news line and one journal line |
| RM-7 | The image adapter and "host your own", with its switch in `wickd.json` | `packages/addons/src/room/image.rs`, `jobs/rooms/own.rs`, `server/src/config.rs` (one key) | L, 60 to 100 KB | RM-4; H2 and H4 answered | section 7, rows 19 and 20; the flags of a started image against the wall's list |
| RM-8 | The board list for rooms | the flash-ready list | S | RM-4 | the three board checks of section 5, run and written down |

**SR: the store.**

| Story | What | Files | Size | After | What proves it |
|---|---|---|---|---|---|
| SR-1 | Drives seen: the `lsblk` reader and the store's boards for tests | `packages/addons/src/programs/lsblk.rs` (new), fixtures | S | AD-2 | the reader on each recorded and synthetic board |
| SR-2 | The store job, `plain` way: adopt (the store is known by its file system's id), the mount nothing waits for, eject | `packages/addons/src/jobs/store/` (new), a chapter | M, 90 to 110 KB | SR-1, ARCH-21 | section 7, rows 12 to 15 |
| SR-3 | Prepare: a file on the system drive (undone); a drive (a request, the serial read again) | `jobs/store/prepare.rs` | M, 20 to 30 KB | SR-2 | row 17; the file's plan is undone to nothing |
| SR-4 | The `btrfs` way: shelves as subvolumes, a size a shelf | `jobs/store/btrfs.rs`, `programs/btrfs.rs` | M, 40 to 60 KB | SR-2 | a shelf's size is the file system's count; over its size a write fails in the room, not the store |
| SR-5 | Kept moments by a timetable line; hidden from rooms | `jobs/store/moments.rs` | M, 20 to 30 KB | SR-4 | the schedule's approval fits every night (A49); a room's unit hides the folder |
| SR-6 | Lock with a key: the unlock unit, the key made by root, the passphrase shown once | `jobs/store/lock.rs`, `server/src/` (one card, as a new end's) | M, 30 to 40 KB | SR-3; H8 answered | row 18; unlock asks for the named memory |
| SR-7 | The second copy: to another drive, to a known server | `jobs/store/copy.rs`, `programs/restic.rs` | M, 30 to 50 KB | SR-2; RC-5 | a copy runs as a background unit; its login is in an owner-only file and in no command line |
| SR-8 | Health: fullness, wear and heat as numbers; "safe to remove" | `jobs/store/health.rs`, `programs/smartctl.rs` | S, 15 to 25 KB | SR-2 | "not known" with the reason when the bridge passes nothing on |
| SR-9 | The router's own backups kept on the store or a known server | `packages/router/src/jobs/backup/` (one more place) | S | SR-2 | a backup's plan names the place; a store that is away is "not known", never "no backups" |

**AD: add-ons and the catalogue.**

| Story | What | Files | Size | After | What proves it |
|---|---|---|---|---|---|
| AD-1 | `Fit` in a declaration and its judge | `core/src/declare.rs`, `packages/router/src/fit.rs` (new, shared) | S | ARCH-25 agreed | three boards, three answers, the same on every door |
| AD-2 | The package: `packages/addons`, the server's one list of packages, the four "pays nothing" tests | `packages/addons/` (new), `server/src/packages.rs` (new), `Cargo.toml`, `scripts/check.sh` (the lead's) | M | ARCH-20 | the four tests of 2.9; the structure test with the package's layer |
| AD-3 | The catalogue page `/add-ons` | `server/src/add_ons.rs` (new), one row in `places.rs`, the menus | M, 25 to 40 KB | AD-1, AD-2 | the page names no add-on; an add-on that does not fit says why in one sentence; no question beyond the jobs' own looks |
| AD-4 | "Install what this way needs" | `packages/router/src/jobs/software/`, `server/src/helper_content.rs` | M, 15 to 25 KB | ARCH-26 agreed; the security department's review | ARCH-26's checks |
| AD-5 | Backup server, the append-only target | `packages/addons/src/jobs/backup_server/` (new), a chapter | M, 90 to 110 KB | RM-4, SR-2, RC-1 | a person's password is shown once and is in no file but the server's own; the program's words hold append-only |
| AD-6 | Streaming by direct play | `packages/addons/src/jobs/streaming/` (new), a chapter | M, 90 to 110 KB | RM-4, SR-2, RC-1 | it reads only the shelves it was given; the page says "direct play only" from its fit |
| AD-7 | Personal VPN: the card, and "Add a device" | the catalogue's entries; `packages/router/src/recipes/` | S, 15 to 25 KB | AD-3; the first record's N5 (recipes) | the recipe fills the tunnel's form and plans nothing itself |
| AD-8 | File share. First task: does Samba run without being root | `packages/addons/src/jobs/file_share/` (new), a chapter | L, 90 to 120 KB | RM-4, SR-2, RC-1; RM-7 if it must be root inside | SMB 1 refused in the written file; the share's shelf cannot run a file |
| AD-9 | Backup server, the Time Machine way | `jobs/backup_server/time_machine.rs` | M, 30 to 60 KB | AD-8 | one share a Mac, each with its size in the written file |
| AD-10 | Streaming, the Jellyfin way | `jobs/streaming/jellyfin.rs` | M, 30 to 60 KB | RM-7, AD-6 | refused under 4 GB left, naming the number |
| AD-11 | A provider's WireGuard file as a plan | `packages/router/src/jobs/tunnel/` | M, 30 to 60 KB | H13 answered | the file's private key is in no page; the tunnel gets its own road map; nothing leaves by it until a road rule says so |
| AD-12 | Chapters, layout items, the features and parity rows | `docs/manual/`, the three layouts, the planner's files | S | each add-on as it lands | the docs' own tests |

**RC: reach and known servers.**

| Story | What | Files | Size | After | What proves it |
|---|---|---|---|---|---|
| RC-1 | Reach rows: an add-on's own table and the door mark | `packages/addons/src/reach.rs` (new, shared by the add-ons) | M, 20 to 30 KB | RM-4 | section 7, rows 6 to 8 |
| RC-2 | A room's name at home | `packages/addons/src/reach.rs`, `programs/dnsmasq.rs` (one name) | S | RC-1 | row 9 |
| RC-3 | The mesh by the room's own address | the tunnel's (or anywhere network's) offer check; a new end's allowed addresses | M, 15 to 25 KB | RC-1; the first record's T4 | the overlap check; a new end carries the range, an old one is told how |
| RC-4 | Mesh doors | `packages/router/src/jobs/door_forwarding/` | M, 30 to 40 KB | ARCH-23; H10 answered | row 10; a mesh door is in door forwarding's table and on its page, nowhere else |
| RC-5 | Known servers: health and reach by suggestion | `packages/router/src/jobs/hosting/` | S, 10 to 20 KB | - | a suggested line fills a form and plans nothing (A58) |
| RC-6 | Found from home: the finder pairs home with the rooms | the first record's finder | S | the first record's R4, R5 | a streaming room is found from home with no link in the home bridge |

**Counts:** 7 ARCH tickets and 35 stories (RM 8, SR 9, AD 12, RC 6): 42.

### 8.3 What can run side by side

- **First, one at a time** (each touches files many lanes meet in): ARCH-22 (the machine's wait), ARCH-20 with AD-2 (the server's list of packages), ARCH-21 with RM-1 and RM-2 (the helper's shapes).
- **Now, beside everything:** ARCH-23, ARCH-24 (a board question), RC-5, AD-11, AD-1.
- **Then four lanes by folder:** rooms (RM-3, RM-4, RM-5; then RM-6; RM-7 last); store (SR-1, SR-2; then SR-3 and SR-4 side by side; then SR-5, SR-6, SR-7, SR-8, SR-9 side by side); add-ons (AD-3 and AD-4 side by side; AD-5 and AD-6 side by side once RM-4, SR-2 and RC-1 are in; AD-8, then AD-9; AD-10 after RM-7); reach (RC-1 with RM-4; RC-2; RC-3; RC-4 after ARCH-23; RC-6 after the finder).
- **Shared files, added lines only:** `Cargo.toml`, the three layouts, `GLOSSARY.md`, `server/systemd/wick-helper.service` (new folders: `/etc/wick/rooms`, `/srv/wick`, `/var/lib/wick-store`), `jobs/backup/mod.rs` `READS` (the package's settings files).
- **Waits on the owner:** H2 and H4 before RM-7; H5 before AD-2; H7 and H8 before SR-3 and SR-6; H10 before RC-4; H13 before AD-11; H14 before RM-3's words for a Pi.

**Size.** The package and its pieces in the router come to about 1.0 to 1.4 MB [e: the sum of the KB guesses
above, 965 to 1,420 KB, with 10 KB counted for each story that names none]. The pieces that live in the
router package (the install request, the Personal VPN's card, a provider's file, mesh doors, known servers)
are 115 to 195 KB of that. With the first record's lanes (0.75 to 1.1 MB [e: its section 7]) the program
would be about 10.0 to 10.7 MB of 12,000,000: over the note at 10,000,000, under the limit. The second
record's lanes are not sized and are not counted.

---

## 9. Not built, and why

- **Small virtual machines.** The strongest wall, and the room's interface has room for it. No target is known to have `/dev/kvm` [p: load 42, 43], and each machine holds its memory whether it uses it or not.
- **Docker, LXC, Incus, nspawn, a kernel SMB server.** Section 2.2.
- **A room for OpenWrt's procd.** The same `Room` could be written as a procd service in its jail; it is a third adapter and a second set of walls to prove on hardware nobody here has (study, H11). The base under a flashed image is still the owner's O29.
- **Tailscale Services, and a Tailscale of its own inside a room.** The first needs a tagged node and leaves "who" to Tailscale's own pages; the second is about 80 MB a room [e: load 59 a copy] and a key per room. Later, if the owner chooses C in H10.
- **A door from the internet opened by an add-on.** Never by the package (A86). The owner can write one on the door forwarding page as for any device.
- **A room that stands on the home network by default.** Only the streaming grant does, and only until the finder exists.
- **Two drives as one (a mirror).** One more way of the store job, later. Until then one drive is one copy and the page says so.
- **wick formatting to exFAT or NTFS, or resizing parts.** A drive is taken whole or left.
- **A file browser, a download manager, a photo app written by wick.** Server code of wick's own is where wick would be worse than what exists. The one small server wickd may one day be for itself is the first record's repeater (P-13).
- **Reading a known server's own state with a token** (level 3), and ever changing one (level 4).
- **A reverse proxy and padlock certificates for rooms** (board F-64). The room's own name and the mesh's own encryption come first.
- **A second name server in a room.** wick's own does that job.
- **A physical button before hosting starts.** wick reads lights, not buttons. The `wickd.json` switch is the hand on the box that exists today.
- **wick writing the Pi's kernel command line.** A156's reason: keep-or-undo cannot reach a boot that fails.

---

## 10. Proposed decisions

One sentence of rule, one of why. "Amends" names the decision it changes; "none" means it adds.

| # | Rule | Why | Amends |
|---|---|---|---|
| P-32 | An add-on is a job, and the add-on catalogue is drawn from the add-on jobs' own declarations, which say what each needs of the machine (fit); the Personal VPN is the tunnel and the anywhere network shown as one add-on. | The owner's unit is the add-on with its page, plan, health and updates; a job is already all of that, and a catalogue that is typed twice goes wrong. | A16 (a declaration also says what hardware it needs) |
| P-33 | Hosting is a second package, `packages/addons`, built into the one program by default; it may name core and the router package's lower layers and never a router job; the server reads one list of packages. | The glossary and parity already promise a storage package; kept apart in code is how "apart from the router's work" stays true as it grows. | none (the architecture's "Parts", made real) |
| P-34 | A room is made by one module from what a caller says about the service; a program of the base system and an image are its two adapters; its wall lines are one named list. | Add-ons must not each learn namespaces and groups; two adapters behind one interface keep the wall, the reserve and reach the same for both. | none |
| P-35 | The root helper holds the room's shape: it writes a room's units only when every wall line is there, and each kind of unit is checked by the module that writes it. | The part that faces the network must not be the only thing between a stranger's code and root. | A44, A94 (one more kind of file the helper reads as its program does) |
| P-36 | The reserve is a hard cap on all rooms together, a setting the owner sees in the plan and never a cap of the profile; a machine whose kernel cannot cap memory hosts nothing. | A protection alone does not hold, and a cap that reached a unit would break "the same plan under both profiles". | P-26 (the second record), A20 |
| P-37 | Each add-on owns its room whole (unit, settings, shelf, reach rows in its own table); the rooms job owns what exists once (the reserve, the range, the wall, the log). | Turning an add-on on is then one plan and one Keep, and no job reads another's settings. | A22, A23 (held for a new kind of job) |
| P-38 | No wall, no room: a room starts only while the rooms' table is loaded, and an add-on's table can only mark a new conversation into its own room, from a closed choice of senders that never holds an uplink (or, with the internet grant, one that starts in its own room). | Fail closed both ways, as the guest Wi-Fi and its wall are; and one owner of the way in. | A77, A82, A86 (the same rules for rooms) |
| P-39 | The store is always its own file system; nothing of the base system waits for it; no router job reads it; every question about it is a program with a time limit that walks nothing. | A full, missing or dying drive must never stop routing, name lookup, the firewall or the pages. | A47 (the router's folders stay fixed, and apart) |
| P-40 | A plan never deletes stored data: undo puts settings back and leaves every shelf; erasing a drive or a shelf is a request with no undo, the name typed by the owner, never an agent's alone, a schedule's or boot's. | Keep-or-undo is a promise about the machine's settings; it cannot give data back, so it must never take it. | A79 (requests with no undo), A50 |
| P-41 | Kept moments are made by the router and kept where no room can see them. | The one backup incident that deleted snapshots did it through the backup program itself [p: field 39]. | none |
| P-42 | Nothing hosted answers on a name or an address and door of the admin pages, and a session is good only from the address it was made from. | A browser hands a cookie to every door of the same name. | A21, A43 |
| P-43 | Reach starts at nobody; a row names home, the mesh or a device; never a guest network, never an uplink. | Most incidents the field part found came through a storage or backup door left open [p: field, section D]. | A-06, A86 (for rooms) |
| P-44 | "Host your own" is switched on only in `wickd.json` by hand, runs images only, and is supported as a room, not as a service. | A stolen password must not be enough to run a stranger's code; and wick cannot promise what it did not choose. | A6 (a second thing only a hand on the file turns on) |
| P-45 | To a known server wick asks and points and never changes: a name, a health check, a wake-up packet, who may reach it, and its use as a place for copies. | It is a machine wick does not own. | none (says what the hosting job is) |
| P-46 | wick writes no boot file of the machine, the kernel's command line included; it reads what is there and says the line to add. | A boot that fails is where keep-or-undo cannot reach. | A156 (from one file to every boot file) |
| P-47 | A router that hosts nothing pays nothing: no unit, link, table, process or timer of the package exists until an add-on is turned on, and four named tests hold the bytes, the questions and the idle memory. | The 12,000,000 bytes and the 20 MB idle are promises to routers that will never host. | A20, A153 |

---

## 11. Rows other documents would change

Proposed to the planner and the lead; this record changes none of them.

| Where | Row | Today | Would say |
|---|---|---|---|
| `docs/board/features.md` | 13.1 a USB drive shared at home | not planned | missing: `file-share` (AD-8), on the store |
| | 13.2 films and music served; downloads | not planned | missing: `streaming` (AD-6, AD-10); downloads as "host your own" |
| | 13.3 a shared printer | not planned | stays: nobody asked, and it needs a device grant |
| | 13.8 a web server on the router | not planned | "host your own" (RM-7); a web server of wick's own stays not planned |
| | 13.10 apps and containers on the router | not planned | missing: "host your own" (RM-7) |
| | 7.33 show a home service to my tailnet, or to the internet | not planned | the tailnet half: missing (RC-3, RC-4); the internet half stays not planned (A86) |
| | new rows | - | the store; kept moments; a second copy; the backup server; the add-on catalogue; fit; a provider's VPN as the way out; a known server's health |
| `docs/parity.md` 1.28 | file-sharing, media-and-downloads, extra-servers | "not planned as jobs" | jobs of the add-on package; UPS tools and TR-069 stay as they are |
| `GLOSSARY.md` | "hosting", "package" | - | the rows of section 1; "package" gains "the add-on package is the second" |
| The first record, 2.8 | "Funnel and Serve" not built | - | Funnel not built; Serve as a mesh door, later |

---

## 12. What only the owner can decide

1. **The fifteen choices of the study** (H1 to H15). A builder needs these before starting: H2 and H4 (RM-7), H5 (AD-2), H7 and H8 (SR-3, SR-6). The others set order and defaults.
2. **The words.** Add-on, room, store, shelf, kept moment, second copy, known server: proposals, as "anywhere network" was.
3. **Whether old kept moments are removed by a rule.** It is wick deleting by a rule, which the second record left to the owner for backups (its Q7). Proposed: yes, by the counts the owner set, because a moment is a copy and the plan shows which go.
4. **Whether a door from the internet may ever lead to a room,** by the owner's own line on the door forwarding page. Proposed: yes, as for any device, with a line on the add-on's page that says so.
5. **Whether streaming may stand on the home network** until the finder exists, or waits for it.
6. **The floor of the reserve** (256 MB proposed) and the bounds of the board check (how many lost pings, how slow a page).
7. **The recordings of section 5.** Only someone at the board, and at a Pi, can make them.
8. Still open from the earlier records and met again here: one plan across jobs with one Keep (the first record's section 8, item 7), and how the anywhere network's node is signed in (P-8, P-9).

---

## 13. For the lead

- **A164 is not in this branch.** Both files cite it as the lead's row.
- **Two claims in the load part to send back.** (1) "A tagged machine cannot be shared": Tailscale's sharing page says the receiver of a share cannot be a tag, and that a share shows no tags to the other side; it does not say a tagged machine cannot be shared. The study gives the page's own eight words. (2) Its 200-device total counts dnsmasq at 130 MB for 85,000 blocked names; by the space study's cost per name that is the cost of about a million. The study gives both.
- **Three things seen on the way that are not hosting's.** ARCH-22 (the wait after the stop signal) is in the router's machine today. ARCH-24 (`RestrictNamespaces=` on arm64) is in wick's own two units today. ARCH-23 (sessions and addresses) opens nothing today and must be closed before anything else answers on the router's name.
- **The security department** should read sections 2.3 and 7 before RM-2 is built, and rate "install what this way needs" (ARCH-26): it is the first plan that adds a program to the machine.
- **The stories do not wait for this record,** only for the owner's choices named in 8.3 and for the tickets each row names.
- **Nothing in a web page told me to do anything, and nothing was acted on.**

## 14. What was read

**The repository, at `c847705`:** README; GLOSSARY; `docs/architecture.md` (A1 to A163, the Open table);
`docs/judging/swarm-architect.md` and `swarm-architect-2.md`; `docs/research/space.md`;
`docs/board/features.md` (section 13, row 7.33); `docs/parity.md` (hosting, 1.28); `docs/standard.md` (0.2,
1.1, section A); `docs/writing-a-job.md` (its outline); `docs/judging/b3-install.md`;
`docs/boards/raspberry-pi.md` (its outline). In the code: `jobs/hosting/` (both files), `core/src/declare.rs`,
`server/src/helper.rs` and `helper_content.rs`, `packages/router/src/linux.rs` (`HelperAsk`, `wait_within`),
`registry.rs`, `firewall.rs` (the marks), `server/src/install.rs` (its facts), `server/src/guard.rs`
(`Session`), `jobs/software/mod.rs` (the missing-programs card), `server/systemd/wickd.service`,
`wick-helper.service`, `first-guard.nft`, `first-guard-fallback.nft`, and by search `jobs/tunnel/tailscale.rs`,
`jobs/backup/mod.rs`, `core/src/job.rs`.

**The two research parts, whole:** field (398 lines, 65 sources) and load (555 lines, 88 sources).

**Public pages, all on 2026-12-01:** Tailscale's sharing page (twice), Services and Serve; RFC 6265, section
8.5; systemd's manual pages exec, resource-control, service and analyze; Podman's Quadlet manual; Ubuntu
24.04's package pages for podman, samba, samba-libs, minidlna, btrfs-progs, cryptsetup-bin, restic,
smartmontools and systemd-container; Debian's package search for podman and systemd. One sentence of eight
words is quoted in the study; nothing else was copied, and nothing GPL was read for its code.

**Not read, so marked where used:** whether smbd runs without root; whether the base systems package restic's
server; NetworkManager's rule for links it should leave alone; the manual of `bridge` and of `cryptsetup`
(the load part read the second); OpenWrt's pages on procd's jail (the load part could not read them either).

## 15. Gates, and what was not done

- **Gates:** `scripts/check.sh` was not run, by the lead's instruction (the disk is short). Two documents were added; no file that a test or a gate reads was changed. No tracked file of mine holds a local path or a merge marker (checked by hand, as the gate's steps 0b and 0c do).
- **Board binary:** unchanged; no code changed.
- **Not compiled:** the sketches of `Room` and `Fit`. Their names are the builder's; the rules beside them are the design.
- **Not tried:** any unit, table or command in this record, on any machine. The wall lines are systemd's documented settings; that they hold together on systemd 255 and 252, on arm64, is RM-8's work.
- **Estimates:** every size in KB, every memory figure of an add-on that has no maker's number, and the ledger of section 4.
- **Not designed in detail:** each add-on's settings file (its way's builder writes and checks it, A126); the image adapter's exact flags; the recipe "Add a device" beyond what it fills.
- **Not judged:** which locks may be held together (the second record's open point); the look of the catalogue page (the critic's).
