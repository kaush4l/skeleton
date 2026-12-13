# Changelog

Every change a user of the router would notice is written here, newest first. The
format follows [Keep a Changelog 1.1.0](https://keepachangelog.com/en/1.1.0/); version
numbers will follow [Semantic Versioning 2.0.0](https://semver.org/spec/v2.0.0.html)
once releases begin. Each line names the decision (`A<n>`, in
[docs/architecture.md](docs/architecture.md)) or the judging finding (in
[docs/judging/](docs/judging/)) behind it, so an expert can check it.

## [Unreleased]

### OpenWrt 25.12 apk (2026-12-05)

- **apk package for the Redmi AX6S**: `scripts/package.sh` now defaults to `aarch64_cortex-a53`
  and stages an OpenWrt 25.12 (apk v3) package: the file tree, `post-install`/`post-upgrade`/
  `pre-deinstall`/`post-deinstall` (the ipk's scripts), the metadata and `build-apk.sh`, the one
  `apk mkpkg` call. The `.apk` itself is made only where apk-tools is installed; otherwise it is
  the owner's step on Linux. The `.ipk` stays for older OpenWrt. Gate step 4c builds and tests
  aarch64 first, then mipsel. Not tried on a router. [docs/install.md](docs/install.md)

### Release checks and the certificate's clock (2026-12-05)

#### Fixed

- **SEC-5**: the release check opens the file once, refuses a symbolic link, a pipe or a device
  (no waiting), reads through that one handle, and returns its BLAKE2b-512 digest so the
  installer installs exactly what was verified.
- **SEC-6**: `wickd verify-release` no longer has `--key`, and `--installed` and `--target` are
  required. The owner's check against a key file is the separate `wickd owner-check-release`, which
  prints "NOT A TRUST DECISION" and exits 3 even on a good signature.
- **SEC-7**: the key file is read through one open handle (owner and mode from the handle), base64
  with stray trailing bits is refused, the key file may list up to four keys (rotation; removing a
  line revokes), and releases below a version floor (`MIN_VERSION`) are refused even with
  `--allow-older`. `docs/release-signing.md` says the revocation story, and no longer says
  `wickd self-update` exists (it does not).
- **RUN-2**: on a board with no clock, the self-signed certificate was made valid from 1970 and
  kept for ever. It now never starts before the build date, and is made again (new fingerprint,
  said at start) when it has expired, starts before the build date, or starts a day ahead of a sane
  clock.

Version 0.1.0, not yet released or tagged. It has run on the real board in observe mode
only (read-only), and apply mode is not yet tried there.

### The board, round 5 (2026-12-01): seven departments score again, nineteen lanes of fixes so far

Round 5 checked 170 tickets again by their own steps (130 fixed, 30 in part) and filed 79 new
ones, seven of them High. The scores, of 10: stability 8.3, networking 7.8, security 7.6,
documents 7.5, black box 7.4, use 7.2, the look 7.0. The files are in
[docs/board/issues/](docs/board/issues/) (`…-r5.md`), the lanes' records in
[docs/judging/](docs/judging/) (`b4-…`, `b5-…`). Lanes still in work are not listed here.
A short look at two departments after their fixes, on `ac55108`: security 9.3, black box
9.0. The rules the lanes proposed are decisions A187 to A206 in
[docs/architecture.md](docs/architecture.md).

#### Added

- **Signed releases** (A97): `wickd verify-release FILE SIG` checks a release's minisign signature, key
  id, target and version (never older than installed without `--allow-older`) before anything is
  installed; `scripts/sign-release.sh` signs with the owner's own key. No key is built in yet, so
  every release is refused until the owner makes one ([docs/release-signing.md](docs/release-signing.md)).
- **Packages for the router**: `scripts/package.sh` makes an OpenWrt `.ipk` and a DD-WRT
  bundle (install, upgrade and uninstall scripts) from a built `wickd`, the same bytes each
  time, with a SHA-256 list; `scripts/test-package.sh` checks them and dry-runs install,
  upgrade and uninstall in a temporary folder (gate step 4c). Not yet tried on a router.
  [docs/install.md](docs/install.md)
- **`wickd uninstall`** takes wick off a machine again: it shows its plan, takes `--apply`,
  and keeps the settings, the journal and the backups unless told to erase them (F-87, A185).
- **`wickd install --first-guard-on` and `--first-guard-off`**: one command each way for
  wick's first guard (A185).
- **The first piece of the state view**: a table wickd keeps is declared beside its owner,
  and one renderer draws any declaration, never showing a secret value (ST-1, A181). No page
  shows it yet.
- **Settings**: how much wickd keeps of what the machine said (`answers_kept_most_kib`), how
  long the last Wi-Fi survey stays on the page (`survey_kept_minutes`), and how many
  connections stay free for addresses that hold none (`connections_kept_free`).
- **The hosting study** ([docs/research/hosting.md](docs/research/hosting.md)): what a machine
  that only routes uses, and how storage and the owner's own services could be hosted, kept
  apart from the router's work (A164). Nothing of it is built.
- **A web check over HTTPS** in Health checks: `<name> https <address>:<port> <host> [path]
  [expect N]`. It is asked of curl at the address the line names, trusts the system's
  certificates and the host's name, follows no redirect and sends nothing of the owner's
  (F-53).
- **From a device's row, "Skip ad block" and "Open a door"** suggest the line on the other
  job's page, where the owner edits, checks and keeps it (UI-17, F-82).
- **Auto channel that keeps off radar channels**: the access point picks at its start, from
  the channels that need no radar watch (NET-15, F-14).
- **A first reader for OpenWrt's settings**, with no page yet (F-61, in part). The DD-WRT
  importer now brings a door's allowed senders and the Wi-Fi's country (NET-25, K-43).
- **The state view has its page**: `/state` lists 31 tables wick keeps or reads (9 in
  wickd's memory, 8 on disk, 14 on the machine), and `/state/<table>` shows one: what a row
  is, where it is held, the number that bounds it, and which step writes and reads it. The
  list asks the machine nothing; a secret value is drawn on no page (ST-2, ST-4, ST-5,
  ST-6). It is not in the menu yet.
- **Settings**: after how long an answer nobody takes is cut while the server is nearly full
  (`answer_send_crowded_seconds`), and how much of untaken answers wickd holds before it
  answers 503 (`answers_held_most_mib`) (RUN-12).
- **The gate runs a one-minute soak** of mixed clients (K-40), and **a ledger adds up
  wickd's memory at its caps**: 61.2 MiB today (MS-7, in part).

#### Changed

- **wickd asks the machine each question once**: a full refresh runs 83 programs where it
  ran 192 (ARCH-17, A180).
- **A block list in use that an agent turns off waits for the owner** (SEC-10, A175); **a
  list of your own is refused when its name leads to the router or the home**, and its fetch
  is pinned to the address that was checked (SEC-15, A176).
- **An IPv6 exemption is refused until the home has a provider's IPv6 address** (NET-18),
  and **a public name's IPv6 record is refused while no door on the router is open**
  (NET-23, A179). A timetable line approved for the public name's update must be approved
  again: its command gained two words (K-69).
- **With uplink sharing on, a road whose link is down is skipped** (NET-20, A184), and
  **CAKE counts each link's real overhead** for Ethernet, ATM and PTM (NET-28).
- **The web server's own refusals have their asker's shape** too: a page, JSON under
  `/api/`, JSON-RPC at `/mcp` (BB-15 in part, A174).
- **The gatekeeper's card says "Spoofing guards"** where it said "Shields" (UI-14).
- **A login is good only from where it was made**: the same IPv4 address, the same IPv6
  /64, loopback as one place. A session refused for its address sees a page that says why
  (ARCH-23).
- **A network behind a home device may go out only when the owner made a road to it**
  (NET-24); a masquerade names its sources; an IPv6 sender is its /64 for the SYN limit
  (NET-27); the IPv6 counting sets forget a silent address after a day, and Usage says when
  a set is full (NET-30). These plans' lines changed on purpose.
- **While the server is nearly full an answer nobody takes is cut after 2 s, and past 16 MiB
  of untaken answers a new request gets 503** before its page is made (RUN-12).
- **Devices is a list of records and fits its card** (UX-27, K-15); the bar keeps the page's
  title and is one row from 1024 px (UX-29 in part, UX-30); a change waiting for Keep stays
  in view (UX-26, UX-39 in part); Concepts is 4.2 phone screens where it was 46.2, and
  Status 3.8 where it was 16.6: four tiles first, the rest folded (UX-35).
- **The menu rail is reached in 9 Tab presses** where it took 38 to 154 (UI-22); the banners
  that ask for a decision reach 4.5:1 (UI-23); the phone's fourth tab is called "Lifecycle"
  (K-73, UX-31).
- **Making a sealed backup stays high impact, and its step says both halves of why**
  (UI-29).
- **The public name's update command gained two words** (K-85): a timetable line approved
  for it must be approved again.
- **Inside the server**: `Wick` leaves `main.rs` and the circle of server modules falls from
  26 to 5 (ARCH-13, ARCH-9); the keeper holds the change in flight, and four of five places
  that wrote on the machine outside a plan go through one door (ARCH-3, in part); one module
  finds the inside networks (ARCH-1); lines written twice fall from 500 to 356 (ARCH-18, in
  part).

#### Fixed

- **A machine with no home bridge keeps its SSH after a reboot**: a first guard that install
  held back was loaded all the same at the next boot (A185). Not yet tried on a Raspberry Pi.
- **A request whose body never ends no longer keeps its connection for good** (BB-13, A183).
- **A hosts list that sinks its names to 127.0.0.1 is read in full** (NET-19).
- **A fault inside one auto check no longer stops the next** (K-38).
- **A plan says why a line shows as hidden** (K-11); the page that asks for the password
  again names the change (UI-26, in part); three help sentences say that a tuning key goes
  under `"tuning"` in `wickd.json` (UI-25).
- **The documents**: the Raspberry Pi page's way back in holds across a reboot, lesson 14
  shows what the lab gives, and marked lab steps are checked against the lab (DOC-22 to
  DOC-26, DOC-30 to DOC-32, K-39, A186).
- **On the laptop showcase a door, ad block, a backup and the guest network can be
  finished**: the lab reads back what a plan writes and runs (UI-21).
- **A program that will not die gives its helper place back after 2 s** (ARCH-22).
- **A known tuning key at the top of `wickd.json` no longer stops the start** (UI-25); a
  wrong kind of value names its setting (BB-22); a setting that leaves too few free places
  is refused at start (BB-20).
- **Folds, the rail and help notes move in Safari's engine** (UX-28); an open list fits a
  phone and its rows are 44 px on touch (UX-32, UX-33, UX-37); the chosen theme reads at
  night (UX-34).
- **A road typed without `out` no longer plans itself again at every Check**; a next hop is
  "link down" on the kernel's word (K-88); HTB counts the line type's usual overhead and
  smallest packet, as CAKE does (K-89); a channel DD-WRT or OpenWrt chose itself is imported
  as "chosen at start".
- **A WPA3-only join code carries `R:1`** (NET-29); the channel table is ranked once a page
  where it was ranked four times (RUN-14); names on the channel map no longer overlap
  (K-54).
- **Three slow shapes of client cannot keep a second address out** (K-40); GET and DELETE
  at `/mcp` answer 405 with a JSON-RPC body (BB-21, in part).
- **Talk gets a share of its own in a full journal**, so an outage line is always written
  (RUN-13).
- **A form saved unchanged plans nothing** in name lookup and health checks (K-66); the
  address pool's empty range, the lease field's limits and what may stand beside a CNAME
  (UI-18, BB-17, NET-26).
- **The import keeps its pasted text on Back** (UI-27), says which parts wait for the Home
  network plan (NET-25), and a pasted backup that is bad gets one problem (K-46).
- **The documents**: 124 of the course's 137 lab steps are marked and held to what the lab
  shows (K-39); the engineer's manual says one answer per question and what the merges
  since round 5 changed (K-81, K-87).

#### Security

- **root's curl reads only the lines wick writes, from a folder only root owns** (SEC-9,
  SEC-11, A177): a wickd that was taken over could have made root write or send any file.
- **`wickd install` runs every program by its full path in a cleared environment, never
  writes through a link, and keeps a changed file as `.wick-old`** (SEC-12 to SEC-14, A178).
- **The board binary no longer names its builder's home folder**, and the gate counts
  (SEC-17, A178).
- **A first guard the owner masked stays masked**: install leaves the unit as it is, only
  `--first-guard-on` unmasks it, and the boot never loads it over the mask (SEC-18).
- **A public name's update server is looked up, refused when it leads home, and pinned**, as
  a list of the owner's own is (K-85); the page says what wick can and cannot know of its
  public address (SEC-15, in part).

### The board, round 4 (2026-12-01): seven test departments, seventeen lanes of fixes

Six test departments, the critic of the look and the architect filed 125 tickets on one
build; builders fixed them lane by lane, each joined alone with every gate after it. The ticket ids (`NET`,
`SEC`, `BB`, `RUN`, `DOC`, `UI`, `UX`) are on [the board](docs/board/README.md), and each lane's record is in
[docs/judging/](docs/judging/) (`b1-…`, `b2-…`, `b3-…`).

#### Added

- **`wickd install`** puts wick on a Linux machine that runs systemd in one step. Alone it
  shows the plan and changes nothing; `--apply` takes the steps as root; run again, it is
  the upgrade. Where the home bridge is missing it holds the first guard back, so SSH
  stays reachable (F-55, A170). Not yet run on the board.
- **A list of your own** for the blocklist, by its HTTPS address (F-31), and **pause for a
  while** (F-32).
- **Other name records for the home**: CNAME, MX, SRV and TXT for names in the local
  domain (F-18, A168).
- **A door for chosen senders**: a forwarded door can name who may knock (F-21).
- **Security fixes that install by themselves** as a setting of the Software job, adopted
  from the machine and changed by a plan (F-35, A172).
- **More ways to keep a public name**: an IPv6 record, any dyndns2 server and an update
  address of your own; each provider's answer is read into a sentence (F-20, in part,
  A173).
- **The Wi-Fi's country from the radio's own list**, what the radio can do on its page, the
  channel map and a code to join (NET-14, F-10, K-6, W-1, F-12).
- **A lossy link is judged apart from a slow one**, and each check reports its jitter
  (NET-3, NET-17 in part, A165).
- **The code rule as a gate test**: nine measured numbers of the code's structure, whose
  limits only move down (F-85, A161 to A163).

#### Changed

- **Apply, Keep, Undo and Turn it down answer with the change's own page**, and a login
  goes back where it was asked (UI-2, UI-11, BB-8, BB-10).
- **A value is bounded by what its field states**, never by a hidden 16 KiB cap, and a
  range reads as a person says it: "a priority from 1 to 32765" (BB-M2, BB-L6, A171).
- **An address that names nothing is a page for a person and JSON for an agent**; so is a
  refusal (BB-L4, BB-L7).
- **A web check is up on a success or on the status it names**, never on a redirect
  (NET-4, A166).
- **Only channels 1, 6 and 11 are ranked on 2.4 GHz**, and WPA3 is checked against the
  radio (NET-7, NET-8).
- **The lab (the simulated machine) remembers what plans do**: a kept gatekeeper reads back
  as on, and the page says what the lab still pretends (UI-4, A167).
- **Tabs › Security › Firewall shows the Gatekeeper's settings**, as DD-WRT's page does
  (K-12).
- **The look, third round**: a job page is four to eight times shorter, with its form
  nearer the top; the menu stays in reach (a rail at a desk, a sheet on a phone that Escape
  closes); glass only on what floats; seven type sizes where there were thirteen; nothing
  scrolls sideways at 320 px, 390 px or 200 % zoom; both skins reach 4.5:1 contrast (UX-1 in
  part, UX-2 to UX-19, UX-21, UX-22, UX-25, UI-7, UI-8, UI-15, UI-20).
- **Every refusal has its asker's shape**: a page for a person, JSON under `/api/`,
  JSON-RPC at `/mcp` (BB-L4, BB-L7).
- **The import of DD-WRT settings takes up to 1 MiB**; every other request keeps the web
  server's own limit (K-27).

#### Fixed

- **A full journal stays bounded and never loses a wrong password**; an agent's proposals
  are journaled as talk, so they never push a change out of it (RUN-1, BB-M5).
- **The Status page answers 937 times a second where it answered 194** (RUN-7), and the
  journal's chain is checked from where the last check ended (RUN-2).
- **An answer nobody takes closes its connection** instead of holding memory (BB-1, RUN-3).
- **No block-list text is held in wickd's memory, a look or a plan** (S-1); rulesets and
  looks are shared, not copied (RQ-H3, RQ-H4).
- **Refused now, each with its reason**: a name server that is the router's own address
  (NET-5), an exempt name server at home (NET-1), a tunnel port another program holds
  (NET-6), and a service name the router's own pages answer to (K-4).
- **A program that ends at once is answered at once**: 2.0 ms where it was 12.8 (PC-1).
- **The documents**: the round's documents tickets, and every chapter checked key by key
  against the code (DOC-1 to DOC-8, DOC-10 to DOC-15, DOC-17 to DOC-19, DOC-21; of these
  DOC-4, DOC-13 and DOC-19 in part).

#### Security

- **The owner's right password is not locked out by others' wrong ones** (BB-2), and a
  token is hashed once (BB-H1).
- **Devices and usage are shown to an agent only with the owner's word** (K-1): a token
  may be granted "who is at home" when it is made, and is refused otherwise.
- **A change to the SSH keys always waits for the owner** (SEC-3); names to block and
  allow wait for the owner (SEC-1, in part); plans are counted per asker (SEC-7).
- **A hostile block list no longer costs quadratic time** (SEC-2), and the helper's folder
  and hostapd checks are tighter (SEC-5, SEC-6).
- **The SYN limit is per sender**, with a connection limit per home device (NET-11, O16).

### Swarm (2026-12-01): documentation, concepts, the channel planner, research

Members worked side by side on their own branches and were joined one at a time with every
gate after each; [docs/plan.md](docs/plan.md) says what runs now and what waits.

#### Added

- **A networking course for children** in [docs/learn/](docs/learn/): 18 lessons, every
  idea the router uses, from zero ([swarm-learn](docs/judging/swarm-learn.md)).
- **The engineer's manual** in [docs/engineering/](docs/engineering/): the whole working,
  who owns each value and lock, measured memory, and an index of every job, way, option
  and parameter that a test keeps equal to the code; every manual chapter now gives each
  option's default and each number's unit and range ([swarm-engineer](docs/judging/swarm-engineer.md)).
- **Concepts, options and numbers on every page**: `/concepts` lists every job by area;
  each job page shows what it measures now and an "Every option" card
  ([swarm-ui](docs/judging/swarm-ui.md)).
- **Best channel** on the Wireless network page: reads how busy each channel is, ranks
  every channel and width the radio and the rules allow, and suggests a move only when it
  clearly wins; nothing moves on its own ([swarm-wifi](docs/judging/swarm-wifi.md)).
- **wick against a DD-WRT full build**: efficiency, parity and stability, and when C
  libraries are worth linking (A144) ([dd-wrt.md](docs/comparison/dd-wrt.md)).
- **This board** (`/c/board`): what machine the router is and its parts: each Wi-Fi
  radio's bands, widths, antennas and access point limits, the cable ports, lights and
  heat sensors, and for known boards (Raspberry Pi 5, 4, 400, CM4, CM5, 3B+, Zero 2 W) the
  facts no chip reports; changes nothing. **Raspberry Pi out of the box**:
  [docs/boards/raspberry-pi.md](docs/boards/raspberry-pi.md) ([swarm-board](docs/judging/swarm-board.md)).

- **Two familiar looks**: the Tabs layout drawn like DD-WRT and the Side menu like LuCI,
  written from scratch as skins a layout names (A145, A149)
  ([swarm-look](docs/judging/swarm-look.md)).
- **Ad block and known threats**: eight block lists with their keeper and licence,
  devices let off the block, known-bad addresses, six hardening presets
  ([swarm-shield](docs/judging/swarm-shield.md)).
- **The monitor**: the usual value and the bad tail (p50, p95, p99) of every watched
  number, drops with their start and end, a timeline, and a check that runs itself after a
  drop, by a button, by `wickd check` or over MCP (A148, A151, A152)
  ([swarm-monitor](docs/judging/swarm-monitor.md)).
- **Settings brought across from DD-WRT**: `/import/dd-wrt` and the MCP tool
  `import_dd_wrt` read `nvram show` or a backup file and make one plan per job (A146)
  ([dropin/dd-wrt.md](docs/dropin/dd-wrt.md)).
- **The glass look**, two rounds, on the pages no skin dresses: the page first, bars that
  blur what is under them, one row per field ([swarm-ux](docs/judging/swarm-ux.md)).
- **A steady web server** (A147, A157 to A159): every limit has a name; a page's bug is
  answered 500 while wickd goes on; wickd's own answer times are on the Status page and at
  `GET /api/wickd`; static files are kept a year and gzipped
  ([swarm-web](docs/judging/swarm-web.md)).

#### Changed

- **The board binary's budget is 12,000,000 bytes**, with a note from the gate above
  10,000,000 (A153; it was 8,000,000).

#### Fixed

- **A page beside a full journal answers in a millisecond again** (research-quality RQ-H2,
  RQ-M4, RQ-L5): the journal's check is kept while the journal looks the same and its tail
  is read outside the lock.
- **A change stopped by a crash is now undone completely** (research-blackbox C1): a step
  that only ran a program (a host name, a route, a rule) was left in place after a stop in
  the keep window, while the journal said "undone".
- **Forms work in a real browser again**: pages were sent with `Referrer-Policy:
  no-referrer`, under which a browser sends `Origin: null` even on a post to the same site,
  and wickd refuses that origin, so login, Apply, Keep and the layout form all failed. The
  policy is now `same-origin`: still no referrer to any other site.
- **The journal check walks every file whole and fails closed** (research-quality RQ-H1):
  a file too big or unreadable is a break, never a skip.

### Round 3 (2026-12-01): five judges, four fixers, one integration

Five judges reported first (networking and parity, security white-box, black-box, UI and
old UIs, code and docs); four fixers worked on their own branches, joined one at a time
with the tests after each, then the integration did every item one fixer needed from
another ([round3-integration.md](docs/judging/round3-integration.md)).

#### Added

- **wick's first guard, with a smaller fallback under it** (A102, WB3-01, WB3-02): the
  router boots behind a default-deny table root loads before the network, in every mode.
  NetworkManager waits for it but never needs it, so a guard that will not load never
  locks you out of Tailscale. The gatekeeper's page says which runs.
- **Every job with two ways moves between them, or says why** (A114, CD3-01): the uplink
  (cable, PPPoE, someone else's Wi-Fi), the home network (a new routed way out of
  NetworkManager's shared mode, A118), address sharing, traffic shaping (CAKE and HTB),
  the tunnel (Tailscale to WireGuard is a real plan), usage. The wireless network,
  schedules and backup say why not. A way that cannot be chosen is badged "not offered here".
- **Turn down an agent's plan** (A137, UI3-06): beside "Approve and apply".
- **Replies leave by the uplink they came in on** (arrival marks, A119, NW3-10).
- **A road or kill switch for a device by its hardware address**, IPv4 and IPv6 alike
  (A141, NW3-08); a WireGuard tunnel can carry only chosen devices (A121).
- **RADIUS: a second server and accounting** (NW3-22); **`wickd reset`** erases wick's own
  stores (A112, WB3-12); **hidden jobs** in an owner's layout (A132, UI3-08); "On this page"
  links and a guide with contents (UI3-12); the live graphs' pace and pause (A136, UI3-09).

#### Changed

- **No secret in "What changes"**, old or new, on a page or to an agent (A107, WB3-03,
  NW3-02); no backup's text on any page, and sealing a copy is high impact (A108, WB3-04).
- **Root follows no link someone else made**, and neither does wickd (A105, WB3-06); every
  NetworkManager keyfile is written owner-only, so the provider VLAN loads (A138, NW3-04).
- **Forced DNS covers every home network and IPv6** (A127, NW3-09); **rebinding protection
  is on by default** (A128, WB3-11); DNSSEC needs a cache of 150 (NW3-07); name changes
  reach the guest network too (NW3-11); IPv6 and a second shared network are refused
  together instead of breaking each other (A125, NW3-03).
- **The time server's chrony file reads back**, so devices are told to ask the router for
  the time (NW3-05); a Wi-Fi power cap covers the guest network (A129, NW3-16); the
  beacon interval stops at the kernel's 10000 (NW3-14).
- The gatekeeper: forwarded doors only to inside zones, IPsec to home IPv6, the turned-away
  lists stop the router's own traffic too, drift by a rule's statements (A113, A140).
- DHCP requests to the provider carry no host name on the profiles wick writes (A143,
  WB3-18). The rules saved while the gatekeeper is off say they do nothing yet (A135,
  UI3-03). Every id is unique on every page (A130, UI3-04).

#### Fixed

- A home VLAN can no longer be put on the provider's cable (NW3-12); a one-to-one NAT can
  no longer take the router's own address (A123, WB3-10); CAKE counts Ethernet overhead
  (A124, NW3-17).

### Batch 5 (2026-12-01): parity builders

Parity work across the jobs, joined one builder at a time
([batch5-integration.md](docs/judging/batch5-integration.md)).

#### Added

- **Handover plans** (A67): choosing another way is one plan, the old way's stop then the
  new way's start (the address pool first, A74).
- **The 28th job, the time server** (A98); **PPPoE and a provider VLAN** (A80); **more home
  networks and VLANs** (A72); **guest Wi-Fi behind its wall** (A77); **IPv6 doors** (A82)
  and **prefix delegation** (A81); **forced DNS** (A69) and **DNSSEC** (A70); **road marks
  with a kill switch** (A84); **sites for one device** (A85); **owner zones** (A87);
  **downloaded address lists** (A88); **logged drops** (A90); **Wake-on-LAN** (A91);
  **traffic shaping's own table** with priority classes (A95); **live graphs** (A100); a
  **new tunnel end with its QR code**, shown once (A71); 802.11r (A78).

#### Changed

- Factory reset is a restore of defaults, never a wipe (A96); personal data stays opt-in
  (A99); wickd's self-update waits for a pinned signing key (A97); queues are put back
  within a minute after a PPPoE login (A101).

### Round 2 (2026-12-01): six judges, five fixers, one integration, a docs pass

Six independent judges reported first (black-box, code, docs and process, networking and
parity, security white-box, UI); the fixes followed on five branches, joined one at a
time with the gates after each ([round2-integration.md](docs/judging/round2-integration.md)).

#### Security

- **TLS on every listener that is not loopback** (A25): HTTPS only, the owner's
  certificate or a self-signed P-256 one made at first start and shown by its SHA-256
  fingerprint; HSTS, `__Host-` session cookie, `https://` origins. Pure-Rust
  cryptography (rustls with graviola).
- **Privilege separation** (A44): wickd runs as the user `wick` with no root powers; a
  small root helper (`wickd helper`, its own unit, a Unix socket only) runs each
  declared command and file write after checking it again against its own compiled-in
  list of ways, and refuses content that would make root run something. The old sudo
  prefix is gone.
- **Boot in order, firewall before the network** (A29, A63): the helper, then the kept
  firewall tables (the gatekeeper's first) before `network-pre.target`, then the rest
  the kernel forgot, then wickd; all as `wick`, each with a sandbox.
- **Fail-closed guard** (A37): if the gatekeeper's kept table will not load, or its
  settings cannot be used, a built-in table that lets nothing new in goes up instead.
- **Apply mode waits for the guard** (A38): every other high-impact plan waits until the
  gatekeeper's table runs, read from the machine, unless `wickd.json` says
  `without_wicks_firewall`; every page says so in a banner.
- **Who may connect at all** (A7): only loopback, the home networks wickd listens on, and
  Tailscale; admin doors answered by connection, not by address (A40).
- **Restore is a set of proposals** (A50): restoring a backup never writes kept settings;
  each job's restored settings go through that job's own check, plan, apply and keep.
- A plan belongs to the token that proposed it (A46); schedule approvals are bound to
  the exact content they write (A49); the journal's hash chain is keyed (O7); wrong
  passwords are journaled once a minute per address (A65); a request body must arrive
  within its deadline (A20).
- Anti-spoofing and kernel switches on the uplink, an IPv6 guard (unique local addresses
  never cross the uplink; home sends only from its own prefixes), and public IPv6 at
  home refused until the gatekeeper runs (NW-05, WB2-12).
- `apt` runs with signature checks forced on, and an upgrade is refused while any
  package source turns them off (A53).

#### Added

- **Backups as files** (A66): download a kept copy, and bring one back from a file; both
  through the backup job's own plan.
- **Old pages that held several jobs are one page** ("places", A55), each part with its
  own form and plan; menus show only what exists, with one "Not in wick-router" list
  per layout and the reasons (A56).
- A job's page starts with its "now" card (A57); "What changes" on every ready plan
  (A59); the most-edited lists drawn as rows (A60); suggestions from one job's page to
  another's form (A58); the undo notice (A61).
- The guide's intro and the glossary are built in (`/guide`), and multi-line list items
  in every chapter render whole (DP-02, DP-06).
- A way may have numbers of its own (A30); access-rule time windows follow the clocks
  the kernel judges them by (A34); wildcard blocklists (A35); each uplink gets its own
  road back (NW-09), and every road out is zoned and shared (NW-02).
- One gate script, `scripts/check.sh`, also run in CI; a pinned compiler (1.100.0); a
  budget for the board binary (12,000,000 bytes today; it began at 7,000,000 and was raised, see `scripts/check.sh`); `deny.toml`; a fixture sanitizer and a
  test that fails on private values (A36, A48).

#### Changed

- **One way does a job; switching is not offered** until handover plans exist (A31). The
  Way field is gone from every form. (Batch 5 brought handover plans back, A67; round 3
  made every job with two ways hand over or say why, A114.)
- Looks run outside the lifecycle's lock, so the web server never waits for a change
  being applied (A45).
- On the router the settings and state folders are fixed (A47); observe mode may use a
  test folder for a read-only try-out.
- The simulated machine and `--dev` are left out of the board's build (A10).

#### Documentation

- The manual describes each job as it runs now; six chapters gained Sources, and numbers
  taken from a standard name their section (DP-10).
- `docs/parity.md` matches the code and the layouts, with the networking judge's expert
  checklist summarised (DP-05); `docs/architecture.md` records carry dates, code links
  and owners (DP-09); `docs/writing-a-job.md` matches how a job is written now (DP-12);
  the lifecycle page lists the root helper and backups, and its prose is tested (CD-09).
- Licence texts (`LICENSE-MIT`, `LICENSE-APACHE`), [SECURITY.md](SECURITY.md),
  [CONTRIBUTING.md](CONTRIBUTING.md) and this changelog (DP-03).
- The round-1 fix records carry a dated status note (DP-04); the docs pass is recorded in
  [round2-docs.md](docs/judging/round2-docs.md).

### Round 1 (2026-11-30): the first build, four judges, their fixes

#### Added

- **27 jobs**, each a page with its settings form, plan, keep window and guide: the links
  (uplink, home network, wireless network, guest network, IPv6, tunnel), addresses and
  names (address pool, name lookup, blocklist, hosting), roads and queues (road map, road
  rules, load balancing, traffic shaping), the firewall family (gatekeeper, door
  forwarding, address sharing, access rules), watching (devices, usage, diagnostics,
  health checks) and housekeeping (system, software, backup, schedules, admin access).
- **The lifecycle every job follows** (A3): look, choose, check, plan, apply, keep; no
  Keep within the window (90 seconds by default) undoes everything (A8), even after a
  crash, from a record written before each command (A18).
- **Observe mode by default** (A6): look and plan, change nothing.
- **Three layouts** over the same pages (A4): DD-WRT's tabs, OpenWrt's side menu, a
  simple one; every old menu item lands on the part of a page it means.
- **MCP** for AI agents, revision 2026-07-28 and the older handshake (A5): an agent's
  high-impact plan waits for the owner's approval (A17).
- The guide built into every page (A19), and the lifecycle view of the code
  (`/lifecycle`, `docs/lifecycle.md`), both kept true by tests.
- A health tick, one nftables table per job (A22), and a journal whose lines are chained
  by hash (O7).
- Admin access: changing the password, named agent tokens with a scope each, listed and
  revocable (O10); the password asked again before a high-impact Apply from a page (O9).

#### Fixed

- Every High finding of the four round-1 judges (black-box, code, white-box security,
  board), committed in `8c3cfef` before the four build batches: the job and way seam
  (CD-01), impact rated from each way's declaration (WB-01), the listen rule decided by
  the interface that holds the address (WB-07), and the four bugs found on the board
  (BD-01 to BD-04). Each report's Fixes section lists them, with a dated status note.
