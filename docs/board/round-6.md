# Round 6: what each department checks

Written by the planner at `dev/firmware` `21f0ca8`, brought to `2672dda` (the owner's decisions A207 and A208, and `answers_held_most_mib` 16), from the board ([README.md](README.md)). One
list a department: the tickets in Testing to check again, each with where its own steps are;
the known-open ones not to file again; and what is new since round 5 that nobody has tried.

**Round 6 has been run since this page was written.** Its second half, at the end of this page
("Round 6, second pass"), files what the departments found: 29 tickets (NET, SEC, RUN, UI, DOC,
ARCH) with their status at `595e1dd`, and the 13 AX6S tickets for the owner's router, the
Xiaomi Redmi AX6S. The lists below are the first half: what was to be checked.

**How to use it.** Check a ticket by its own "Checks when fixed", or by the test its builder's
record names. Say fixed, fixed in part (and file the rest under a new id) or not fixed. A
ticket in another department's list is still fair game: say what you saw. Do not file a
known-open ticket again: say what is new about it instead.

**What round 6 tests.** Round 5 tested `16ff8a0`; security and black box took a short look at
`ac55108` (9.3 and 9.0). Since then 27 more merges are in, so nearly every row below was
merged after the last build a department saw.

**Round 6 runs on the head that has the look's part 2 and the state lane's part 2.** Four
lanes run as this is written (those two, ARCH-4, and the pages builder's small follow-up).
Each department's third table lists what is still in Doing for it, one line a ticket: when
a lane merges, move its lines up into "To check again".

## Stability and speed (RUN)

### To check again: 16

| id | What | Level | Where its steps are |
|---|---|---|---|
| RUN-12 | 256 clients that never read still stop every other client for 25.7 s, and memory in use reaches … | Medium | [issues/RUN-r5.md](issues/RUN-r5.md); the test named in `docs/judging/b4-steady.md` |
| RUN-13 | Four minutes of proposals fill the journal for 30 days; after that the monitor's outages and … | Medium | [issues/RUN-r5.md](issues/RUN-r5.md); the test named in `docs/judging/b5-door.md` |
| RUN-14 | Pages grew 12 to 22 % since round 4, and the Wi-Fi page draws a third to two thirds slower | Low | [issues/RUN-r5.md](issues/RUN-r5.md); the test named in `docs/judging/b5-wifi.md` |
| RUN-15 | A gate test that bounds wall time fails on a busy machine | Low | [issues/RUN-r5.md](issues/RUN-r5.md); the test named in `docs/judging/b5-machine.md`, `docs/judging/b5-small.md` |
| ARCH-22 | A program that will not die holds one of the helper's places for ever | Medium | `docs/judging/swarm-architect-3.md` 8.1; the test named in `docs/judging/b5-machine.md` |
| K-40 | No soak and no never-reading-client test in the gate | Medium | the test named in `docs/judging/b4-steady.md` |
| K-41 | Pictures are drawn while the monitor's lock is held, and the channel map asks the machine … | Medium | the test named in `docs/judging/b4-steady.md` |
| K-47 | Three small costs the builders left | Low | the test named in `docs/judging/b4-steady.md` |
| K-63 | wickd's own answer times read 1 ms for anything under 1 ms | Low | the test named in `docs/judging/b3-joins.md` |
| K-75 | wickd's answer-time graph still rounds each time up to a whole millisecond | Low | the test named in `docs/judging/b4-steady.md` |
| K-80 | Two new bounds on what wickd keeps were constants | Low | the test named in `docs/judging/b4-steady.md` |
| RQ-H2 | Slow work under the lifecycle's lock | High | `docs/judging/research-quality.md`; the test named in `docs/judging/swarm-web.md` |
| RQ-L5 | The pool of threads for slow work has no bound | Low | `docs/judging/research-quality.md`; the test named in `docs/judging/swarm-web.md` |
| RQ-M3 | Keep and undo hold by convention, not by types | Medium | `docs/judging/research-quality.md`; the test named in `docs/judging/b4-lifecycle.md` |
| RQ-M4 | Journal lines written on the one async worker | Medium | `docs/judging/research-quality.md`; the test named in `docs/judging/swarm-web.md` |
| RQ-M5 | Program flow decided by matching English sentences | Medium | `docs/judging/research-quality.md`; the test named in `docs/judging/b4-lifecycle.md` |

### Known and open: do not file again (7)

| id | What | Where it stands |
|---|---|---|
| RUN-4 | Idle memory after every page in three layouts is 21.3 MB (budget 20 MB; the README says 14.9 MB) | in work, or merged in part |
| RUN-5 | Soak memory 37.0 MB against the builder's 25.8 MB | in work, or merged in part |
| MS-7 | The gate for both budgets: the ledger, the two memory runs, the crowd | in work, or merged in part |
| K-90 | The count of programs that will not end is of all programs together, not the asking way's own | ready |
| O32 | A wickd that hangs is not started again (only one that crashes) | ready |
| O7 | wick's journal lines also go to the system log, so a log server carries them off the router | waits |
| RQ-L7 | The simulated machine keeps every command it ever ran | waits |

RUN-4 and RUN-5 need the board (musl). The memory ledger stands at 61.2 MiB against the small budget's 48 MB: the owner's (OW-27). The HTTPS check reads the whole page each round: ARCH-27, in networking's list.

### Still in Doing: move a line up when its lane merges (0)

None.

### New since round 5, tried by no department (6)

- RUN-12's two cuts: an answer nobody takes is cut after 2 s while the server is nearly full, and past 16 MiB of untaken answers (the owner's default since `2672dda`, A208; it was 32) a new request gets 503 (`answer_send_crowded_seconds`, `answers_held_most_mib`). Counted in tests only: the memory run is yours.
- The soak in the gate (K-40, step 3b of `scripts/check.sh`): one minute, three slow shapes of client from two addresses.
- The HTTPS health check (F-53): what an armed check costs each round, since it reads the whole page (K-93).
- `connections_kept_free`, `answers_kept_most_kib`, `survey_kept_minutes`: three parameters nobody has loaded.
- The state page (ST-6: `/state`, 31 tables): the list must ask the machine nothing, a table at most one question.
- Talk's own share of a full journal (RUN-13): an outage line written while proposals flood.

## Networking (NET)

### To check again: 32

| id | What | Level | Where its steps are |
|---|---|---|---|
| NET-15 | No automatic channel: neither hostapd's own choice at start nor a planned move on a schedule | Medium | [issues/NET.md](issues/NET.md); the test named in `docs/judging/b5-wifi.md` |
| NET-18 | The IPv6 exemption sends questions from the home's own (ULA) addresses to an internet server, … | Medium | [issues/NET-r5.md](issues/NET-r5.md); the test named in `docs/judging/b4-shield.md` |
| NET-19 | A hosts list that sinks to 127.0.0.1 (pgl.yoyo.org, someonewhocares) is read as empty | Medium | [issues/NET-r5.md](issues/NET-r5.md); the test named in `docs/judging/b4-shield.md` |
| NET-20 | With sharing on, the shared road keeps sending new flows to an uplink whose link is down | Medium | [issues/NET-r5.md](issues/NET-r5.md); the test named in `docs/judging/b4-roads.md` |
| NET-23 | The public name's IPv6 record points at the router itself, where no IPv6 door leads | Medium | [issues/NET-r5.md](issues/NET-r5.md); the test named in `docs/judging/b4-security.md` |
| NET-24 | A network behind a home device (Road map) cannot reach the internet | Medium | [issues/NET-r5.md](issues/NET-r5.md); the test named in `docs/judging/b5-firewall.md` |
| NET-25 | The DD-WRT importer still refuses a pool inside DD-WRT's own LAN as "must be inside the home … | Low | [issues/NET-r5.md](issues/NET-r5.md); the test named in `docs/judging/b5-flow.md`, `docs/judging/b4-steady.md` |
| NET-26 | Name records accept a CNAME beside other records of the same name, and MX or SRV that point at … | Low | [issues/NET-r5.md](issues/NET-r5.md); the test named in `docs/judging/b5-machine.md` |
| NET-27 | The IPv6 SYN limit is per address, not per /64, so one sender gets a fresh bucket for each … | Low | [issues/NET-r5.md](issues/NET-r5.md); the test named in `docs/judging/b5-firewall.md` |
| NET-28 | CAKE: ATM and PTM links keep overhead 0, and Ethernet lacks `mpu 84` | Low | [issues/NET-r5.md](issues/NET-r5.md); the test named in `docs/judging/b4-roads.md` |
| NET-29 | The join code of a WPA3-only network has no `R | Low | [issues/NET-r5.md](issues/NET-r5.md); the test named in `docs/judging/b5-wifi.md` |
| NET-30 | Counting IPv6 for each device fills its 1,024 places with temporary addresses and then stops … | Low | [issues/NET-r5.md](issues/NET-r5.md); the test named in `docs/judging/b5-firewall.md` |
| F-14 | The router picks its channel by itself | T1 | the test named in `docs/judging/b5-wifi.md` |
| F-53 | A health check over HTTPS | T3 | the test named in `docs/judging/b5-health.md` |
| F-61 | Bring settings from OpenWrt | T2 | the test named in `docs/judging/b5-flow.md` |
| K-4 | A service name the admin pages answer to is not refused | Low | the test named in `docs/judging/b3-links.md` |
| K-6 | The Wi-Fi page shows what the board's radio can do, and plans refuse what it cannot | Low | the test named in `docs/judging/b1-wifi.md` |
| K-30 | A port's top speed on a board wick does not know | Low | the test named in `docs/judging/b5-machine.md` |
| K-43 | The DD-WRT importer still leaves out doors for chosen senders and the Wi-Fi's country, which … | Low | the test named in `docs/judging/b5-flow.md` |
| K-50 | The gatekeeper's reader of its own table takes any `type` line inside a chain for the chain's … | Low | the test named in `docs/judging/b5-firewall.md` |
| K-54 | On the channel map, two loud names on the same channels are drawn on top of each other | Low | the test named in `docs/judging/b5-wifi.md` |
| K-55 | A job's folder reads a file by itself and names the machine | Low | the test named in `docs/judging/b5-wifi.md` |
| K-59 | A link that loses tests is told as a slowdown | Low | the test named in `docs/judging/b3-joins.md` |
| K-66 | On a router where wick has written nothing yet, a form saved unchanged still plans a step | Low | the test named in `docs/judging/b5-machine.md`, `docs/judging/b5-health.md` |
| K-68 | The rule "a name the router's own pages answer to" is written twice | Low | the test named in `docs/judging/b3-joins.md` |
| K-78 | The words "a door you opened" are written by the gatekeeper and read by hosting, each with its … | Low | the test named in `docs/judging/b5-firewall.md` |
| K-88 | The load balancing page takes NetworkManager's word for a link that is down, not the kernel's | Low | the test named in `docs/judging/b5-bits.md` |
| K-89 | The HTB way counts no overhead on an Ethernet line, and none for ATM unless the owner sets it | Low | the test named in `docs/judging/b5-bits.md` |
| K-96 | A road typed without its connection is planned again at every Check | Low | the test named in `docs/judging/b5-bits.md` |
| K-97 | DD-WRT's automatic channel (`wlX_channel=0`) is still imported as "wick has no automatic … | Low | the test named in `docs/judging/b5-bits.md` |
| O16 | No limit on how many connections one home device may open to the router | Medium | the test named in `docs/judging/b1-firewall.md` |
| W-4 | A timetable note that reads as news, not as a failure | Low | the test named in `docs/judging/b4-lifecycle.md`, `docs/judging/b5-wifi.md`, `docs/judging/b4-steady.md` |

### Known and open: do not file again (13)

| id | What | Where it stands |
|---|---|---|
| NET-21 | HTTPS (type 65) and other questions for a name blocked by the hosts file go upstream | waits |
| NET-22 | The public name follows the home's address only on a timetable | waits |
| NET-16 | One access point radio only: a dual-band router loses its 2.4 GHz network | waits |
| NET-17 | No latency-under-load or jitter measurement to go with the shaper | in work, or merged in part |
| F-15 | An open guest Wi-Fi that is still scrambled (OWE); 802.11r with WPA3 | ready |
| F-16 | Read Wi-Fi 7 widths | ready |
| W-3 | Keep the last scan answer a few minutes, so neighbours do not vanish after 30 s | in work, or merged in part |
| ARCH-27 | An HTTPS check reads the whole page on every round, and the time it reports is the page's | ready |
| K-93 | On an Ethernet-framed device HTB's overhead of 38 counts 14 bytes more than the line | ready |
| K-99 | A road behind a guest's or an owner's own zone connection is still dropped as spoofed, and no … | ready |
| K-104 | The home network plans again when a form with an added network is sent a second time | ready |
| NW3-01 | The way out of NetworkManager's shared mode has never run end to end | waits |
| K-28 | Settings from DD-WRT: what is still left out (a second radio, doors for chosen senders, the … | waits |

NET-21 waits for `dig HTTPS` on the board. Shared mode still refuses every door (NW3-01, the owner's O25). K-93 is yours to check first: on an Ethernet-framed device HTB's overhead of 38 counts 14 bytes more than the line.

### Still in Doing: move a line up when its lane merges (0)

None.

### New since round 5, tried by no department (8)

- A channel chosen at start (NET-15, F-14): never a radar channel. Not on a radio yet: the board's.
- A network behind a home device goes out when the owner made a road to it (NET-24); a masquerade names its sources. Never through `nft -c`: no nft on the Mac.
- The HTTPS health check (F-53): asked of curl at the pinned address.
- The OpenWrt reader (F-61): `uci export` text into the same import as DD-WRT's. No page yet (K-91): only its tests can be read.
- The device row's two actions (UI-17, F-82): skip the ad block, suggest an open door.
- The bits lane's four: a road typed without its connection plans nothing (K-96), a next hop down on the kernel's word (K-88), HTB's overhead as CAKE's (K-89), a channel DD-WRT or OpenWrt chose itself (K-97).
- With sharing on, a road whose link is down is skipped (NET-20, decision A184); CAKE's overhead by line type (NET-28).
- The IPv6 exemption refused in a home with only its own addresses (NET-18); a list that sinks to 127.0.0.1 read whole (NET-19).

## Security (SEC)

### To check again: 9

| id | What | Level | Where its steps are |
|---|---|---|---|
| SEC-15 | A list of your own may name a site that resolves to the router itself or a home device | Low | [issues/SEC-r5.md](issues/SEC-r5.md); the test named in `docs/judging/b4-shield.md`, `docs/judging/b5-small.md` |
| SEC-16 | The structure test's rule 9 counts only `machine.run(` | Low | [issues/SEC-r5.md](issues/SEC-r5.md); the test named in `docs/judging/b5-structure.md` |
| SEC-17 | The release binary carries the builder's home folder and user name in 289 strings | Low | [issues/SEC-r5.md](issues/SEC-r5.md); the test named in `docs/judging/b4-security.md` |
| SEC-18 | Install writes over a unit the owner masked, silently | Low | [issues/SEC-r5b.md](issues/SEC-r5b.md); the test named in `docs/judging/b5-small.md` |
| ARCH-23 | A session is not tied to the address it came from, and browsers do not keep cookies apart by … | Medium | `docs/judging/swarm-architect-3.md` 8.1; the test named in `docs/judging/b5-door.md` |
| F-55 | Install wick in one step (`wickd install`) | T1 | the test named in `docs/judging/b3-install.md` |
| F-87 | Take wick off a machine again in one step (`wickd uninstall`) | T2 | the test named in `docs/judging/b4-install.md` |
| K-85 | A public name's update server, or an update address of the owner's own, may resolve to the … | Low | the test named in `docs/judging/b5-small.md` |
| K-86 | Nothing on a page says the first guard is held | Medium | the test named in `docs/judging/b4-steady.md` |

### Known and open: do not file again (7)

| id | What | Where it stands |
|---|---|---|
| K-108 | The gatekeeper's downloaded lists are still fetched by name, not from an address checked and … | ready |
| K-72 | A timetable's approval binds a written file by its whole text, so a request cannot carry an … | ready |
| K-103 | The reserved test ranges count as "on the internet" for every fetch wick makes (192.0.2/24, … | ready |
| ARCH-24 | `RestrictNamespaces=yes` may do nothing on the board, by systemd's own manual | ready |
| F-56 | Set wick up from the browser the first time | waits |
| K-101 | The old flag `--first-guard-anyway` is still taken | ready |
| K-79 | A timetable line approved for the public name's update before K-69 no longer fits the command … | ready |

K-108 is the one Medium: the gatekeeper's downloaded lists are fetched by name, not pinned (decision A200). What an agent may see is the owner's (OW-23): a `read` token still gets the System page's log rows, a device's MAC among them. Supply-chain tools are not installed (the owner's).

### Still in Doing: move a line up when its lane merges (0)

None.

### New since round 5, tried by no department (6)

- A login tied to its place (ARCH-23): the same IPv4 address, the same IPv6 /64, loopback as one place.
- The first-guard flags and uninstall (K-76, F-87): `--first-guard-on`, `--first-guard-off`, `wickd uninstall --apply --erase`. Never run on Linux.
- A masked guard (SEC-18, `cb82f2d`): install leaves a masked unit alone, and a first guard the owner masked is held at boot.
- The public name's update server looked up, refused when it leads home, and pinned (K-85).
- The state page (ST-6): no secret in any drawn table, a personal column only for the owner; what an agent may see is still the owner's (OW-23), and the API is not built (ST-7).
- The structure test's rule 9 now counts every way a program is started (SEC-16).

## Documents (DOC)

### To check again: 19

| id | What | Level | Where its steps are |
|---|---|---|---|
| DOC-22 | The Pi page's "if you are locked out" step locks the owner out again at the next boot | High | [issues/DOC-r5.md](issues/DOC-r5.md); the test named in `docs/judging/b4-docs.md` |
| DOC-23 | Lesson 14's steps 2 and 3 fail on this build | High | [issues/DOC-r5.md](issues/DOC-r5.md); the test named in `docs/judging/b4-docs.md` |
| DOC-24 | Six pages still say `wickd install` is proposed or not built, one of them served in the Guide | Medium | [issues/DOC-r5.md](issues/DOC-r5.md); the test named in `docs/judging/b4-docs.md` |
| DOC-25 | `concepts.md`, `architecture.md` section 8 and a comment in `mcp.rs` still give five or six … | Medium | [issues/DOC-r5.md](issues/DOC-r5.md); the test named in `docs/judging/b4-docs.md` |
| DOC-26 | The engineer's manual is behind the merges | Medium | [issues/DOC-r5.md](issues/DOC-r5.md); the test named in `docs/judging/b4-docs.md` |
| DOC-27 | `architecture.md` A61 names `last_undo_by_itself`, which is gone, and says what A169 reversed; … | Low | [issues/DOC-r5.md](issues/DOC-r5.md) |
| DOC-28 | `docs/plan.md` is one merge behind and contradicts itself on install, the known exceptions and … | Low | [issues/DOC-r5.md](issues/DOC-r5.md) |
| DOC-29 | The CHANGELOG's round 4 section miscounts departments and lanes, and lists DOC-4, DOC-13 and … | Low | [issues/DOC-r5.md](issues/DOC-r5.md) |
| DOC-30 | The gatekeeper chapter's IPsec option says "On (the default)", then "Default | Low | [issues/DOC-r5.md](issues/DOC-r5.md); the test named in `docs/judging/b4-docs.md` |
| DOC-31 | Four sentences of 38 to 53 words remain in lessons 6 and 9 | Low | [issues/DOC-r5.md](issues/DOC-r5.md); the test named in `docs/judging/b4-docs.md` |
| DOC-32 | Small slips: a section number in `flashing.md`, lesson 16's "yes", the tunnel way's reads, a … | Low | [issues/DOC-r5.md](issues/DOC-r5.md); the test named in `docs/judging/b4-docs.md` |
| CR-2 | The code rule in the documents a builder reads | T3 | `docs/judging/swarm-architect-2.md` 3.7; the test named in `docs/judging/b2-structure.md` |
| K-39 | No test keeps the numbers in the documents, or the course's lab steps, true | Medium | the test named in `docs/judging/b4-docs.md`, `docs/judging/b5-docs.md` |
| K-45 | Two comments say what the code no longer does | Low | the test named in `docs/judging/b5-door.md` |
| K-67 | Nothing in the engineer's manual or the course points at `wickd install`; the units' own … | Low | the test named in `docs/judging/b4-docs.md`, `docs/judging/b4-install.md` |
| K-81 | The engineer's manual still describes one look per job | Low | the test named in `docs/judging/b5-docs.md` |
| K-82 | The comment at the head of the hosting way still says only deSEC's file holds a user and token, … | Low | the test named in `docs/judging/b5-small.md` |
| K-87 | Three places in the documents still name the old way to turn the first guard on | Low | the test named in `docs/judging/b5-docs.md` |
| P-L1 | The Guide links to the course | Low | the test named in `docs/judging/b1-flow.md` |

### Known and open: do not file again (5)

| id | What | Where it stands |
|---|---|---|
| K-53 | Two glossary rows the steady builder proposed were never added | in work, or merged in part |
| K-94 | The documents test cuts a file at its first `#[cfg(test)]` in two places | ready |
| K-102 | Four places in the documents are behind wave 5 | ready |
| K-83 | Six places in the lead's documents are behind the merges | ready |
| K-62 | `architecture.md` says the types a way declares live in `core/src/reach.rs`; they are in … | ready |

13 of the course's 137 lab steps cannot be marked; `b5-docs.md` lists them. Decisions A187 to A206 are new: each should name real code.

### Still in Doing: move a line up when its lane merges (1)

| id | What | Level | Its lane | Where its steps are |
|---|---|---|---|---|
| K-92 | The header table of `pages.rs` does not list the two state routes | Low | pages, a small follow-up | the test named in `docs/judging/b5-pages.md` |

### New since round 5, tried by no department (4)

- 124 marked lab steps held to what the lab shows (K-39); the 13 that cannot be marked.
- The engineer's manual after wave 5: one answer per question, the first guard's hold and its two commands, `wickd uninstall`, where `Wick` and the gate live now (K-81, K-87).
- The chapters of what is new: a channel chosen at start, the HTTPS check, a device row's actions, a network behind a home device, the OpenWrt reader (`docs/dropin/openwrt.md`).
- Decisions A175 to A186, and those the architect is numbering now (A187 onward): each should name real code.

## Black box (BB)

### To check again: 12

| id | What | Level | Where its steps are |
|---|---|---|---|
| BB-16 | For a way that is not in use, a borrowed MAC, a tunnel address and peer lines are not checked … | Low | [issues/BB-r5.md](issues/BB-r5.md); the test named in `docs/judging/b4-lifecycle.md` |
| BB-17 | The lease field states 0 to 31,536,000 seconds; the job refuses 1 to 119 and anything over … | Low | [issues/BB-r5.md](issues/BB-r5.md); the test named in `docs/judging/b5-machine.md` |
| BB-18 | An agent's `true` or `false` is answered "send on or off" for every field, names and numbers too | Low | [issues/BB-r5.md](issues/BB-r5.md); the test named in `docs/judging/b5-door.md` |
| BB-20 | `connections_kept_free` at or above `most_connections` less one is taken without a word, and … | Low | [issues/BB-r5b.md](issues/BB-r5b.md); the test named in `docs/judging/b4-steady.md` |
| BB-22 | A wrong-type value in `wickd.json`'s `tuning` is refused without naming its key | Low | [issues/BB-r5b.md](issues/BB-r5b.md); the test named in `docs/judging/b4-steady.md` |
| BB-L1 | Invisible characters are echoed two ways | Low | `docs/judging/research-blackbox.md`; the test named in `docs/judging/b4-pages.md` |
| BB-L8 | On list forms the text box silently beats the rows | Low | `docs/judging/research-blackbox.md`; the test named in `docs/judging/b4-pages.md`, `docs/judging/b4-steady.md` |
| K-37 | The rest of BB-L10: an empty name shown as a change; unknown layout values ignored without a … | Low | the test named in `docs/judging/b4-steady.md`, `docs/judging/b4-pages.md` |
| K-44 | The DD-WRT import tells an agent "High" where every other tool says `high` | Low | the test named in `docs/judging/b2-rest.md` |
| K-46 | A bad pasted backup is answered with two problems | Low | the test named in `docs/judging/b5-flow.md` |
| K-70 | The Backup form says a pasted backup may have 50,000 lines, which no request limit can carry | Low | the test named in `docs/judging/b3-joins.md` |
| K-77 | A known tuning key written at the top of `wickd.json` stops wickd from starting | Medium | the test named in `docs/judging/b4-steady.md` |

### Known and open: do not file again (5)

| id | What | Where it stands |
|---|---|---|
| BB-21 | Some of the web server's own refusals still come empty or as plain text; with a token, a … | in work, or merged in part |
| BB-7 | A chunked body that declares more than the limit waits 5 s for 408 instead of 413 at once | ready |
| BB-19 | A field's `kind` is a string for some kinds and a one-key object for others | waits |
| BB-L3 | The agent's schema promises more than is checked | in work, or merged in part |
| K-35 | Plain HTTP on the TLS port gets a TLS alert, not a pointer to https | ready |

BB-21's rest goes with BB-7, the owner's word on refusing a chunked body with 411. A malformed or oversized head is answered by the framework, empty: decision A174 names that exception, so it is not a finding. K-35 (plain HTTP on the TLS port) is a ticket of its own.

### Still in Doing: move a line up when its lane merges (0)

None.

### New since round 5, tried by no department (5)

- A login tied to its place (ARCH-23): a cookie replayed from a second address.
- RUN-12's two cuts from outside: the 503 before a page is made, the 2 s cut.
- `wickd install --first-guard-on|off` and `wickd uninstall` on a Mac refuse with one sentence; on Linux nobody has run them.
- GET and DELETE at `/mcp` answer 405 with a JSON-RPC body (BB-21, in part); a known tuning key at the top of `wickd.json` (K-77).
- The OpenWrt reader has no door yet (K-91): when its page merges, every hostile shape of `uci export`.

## Use (UI)

### To check again: 21

| id | What | Level | Where its steps are |
|---|---|---|---|
| UI-14 | One word for two things and two words for one | Low | [issues/UI.md](issues/UI.md); the test named in `docs/judging/b4-arch1.md`, `docs/judging/b4-lifecycle.md`, `docs/judging/b4-pages.md` |
| UI-16 | Door forwarding: a bad address marks all four cells, calls the row a "Line", and protocol is … | Low | [issues/UI.md](issues/UI.md); the test named in `docs/judging/b4-pages.md` |
| UI-17 | A device row has no "skip ad block" or "open a door"; people type hardware addresses by hand | Low | [issues/UI.md](issues/UI.md); the test named in `docs/judging/b5-health.md`, `docs/judging/b5-pages.md` |
| UI-18 | Moving the address pool to its own dnsmasq starts with an empty range, then refuses it | Low | [issues/UI.md](issues/UI.md); the test named in `docs/judging/b5-machine.md` |
| UI-21 | On the laptop showcase a door, ad block, a backup and the guest network still cannot be finished | Medium | [issues/UI-r5.md](issues/UI-r5.md); the test named in `docs/judging/b5-machine.md` |
| UI-22 | At a desk the Simple layout's menu rail is first on screen and last for the keyboard | Medium | [issues/UI-r5.md](issues/UI-r5.md); the test named in `docs/judging/b4-pages.md` |
| UI-23 | The banners that ask for a decision are below AA | Medium | [issues/UI-r5.md](issues/UI-r5.md); the test named in `docs/judging/b4-pages.md` |
| UI-24 | In the Tabs and Side menu skins on a phone, the "On this page" chips (16 px) and the "?" notes … | Medium | [issues/UI-r5.md](issues/UI-r5.md); the test named in `docs/judging/b4-pages.md` |
| UI-25 | Admin access says to put `reauth_window_minutes` in `wickd.json`; doing that stops wickd from … | Medium | [issues/UI-r5.md](issues/UI-r5.md); the test named in `docs/judging/b4-steady.md`, `docs/judging/b4-lifecycle.md` |
| UI-26 | The page that asks the password again names no change, has no way back, and is a POST answer … | Low | [issues/UI-r5.md](issues/UI-r5.md); the test named in `docs/judging/b4-steady.md`, `docs/judging/b4-pages.md` |
| UI-27 | DD-WRT import: Back still empties the pasted text, because the text box is `autocomplete="off"` | Low | [issues/UI-r5.md](issues/UI-r5.md); the test named in `docs/judging/b4-steady.md` |
| UI-28 | "Kept: one more step" is shown for a warning that is no step ("sysctl could not be read") | Low | [issues/UI-r5.md](issues/UI-r5.md); the test named in `docs/judging/b4-lifecycle.md` |
| UI-29 | Making a backup is called "high impact | Low | [issues/UI-r5.md](issues/UI-r5.md); the test named in `docs/judging/b5-flow.md` |
| UI-30 | The keep countdown gives a screen-reader user no warning before it ends, then reloads the page … | Low | [issues/UI-r5.md](issues/UI-r5.md); the test named in `docs/judging/b4-pages.md` |
| F-82 | From a device's row: let it skip the ad block, or open a door to it | T2 | the test named in `docs/judging/b5-health.md`, `docs/judging/b5-pages.md` |
| K-11 | A plan's change list does not say why a line shows "(hidden)" | Low | the test named in `docs/judging/b4-lifecycle.md` |
| K-42 | "On this page" lists a heading once for each anchor before it | Low | the test named in `docs/judging/b4-pages.md` |
| K-64 | No server test walks UI-4's check | Low | the test named in `docs/judging/b3-joins.md` |
| K-71 | After Keep, the page names a job's next step by reading its badges | Low | the test named in `docs/judging/b4-lifecycle.md` |
| K-73 | "How a change happens" ends in an ellipsis in the phone's tab bar | Low | the test named in `docs/judging/b4-pages.md` |
| ST-6 | The page `/state` and `/state/<table>`, in the menu beside Lifecycle and Concepts | T3 | `docs/judging/swarm-architect-2.md` 1.7; the test named in `docs/judging/b5-state.md` |

### Known and open: do not file again (8)

| id | What | Where it stands |
|---|---|---|
| UI-3 | Opening one port takes six plans on the out-of-box router; a guest network four pages; no … | waits |
| ARCH-28 | An import that moves the home network to other addresses cannot be finished while the pool … | waits |
| K-91 | The OpenWrt reader has no page: `/import/openwrt` and an agent tool beside `import_dd_wrt` | ready |
| K-95 | The page that asks the password again gives one reason for every high change ("could cut … | ready |
| K-100 | A suggested line carries one value | ready |
| K-107 | A page can link only to a job: the state list's links are drawn as Markdown because no action … | ready |
| O20 | Buttons that do a thing once: run now, renew, restart | ready |
| F-86 | A first-start path: the Status page says which three things to do first | waits |

UI-3, the one old High, waits for ARCH-6, the recipes (F-7) and the owner's OW-19. ARCH-28: on the laptop an import that moves the home network always stops, because the lab holds a fixed address.

### Still in Doing: move a line up when its lane merges (4)

| id | What | Level | Its lane | Where its steps are |
|---|---|---|---|---|
| K-98 | A plan with a problem shows a kept secret as "(hidden)" going to "(none)" | Low | pages, a small follow-up | the test named in `docs/judging/b5-pages.md` |
| K-105 | The state list shows 0 rows for a table whose rows it does not count | Low | state, part 2 | the test named in `docs/judging/b5-state.md` |
| ST-7 | `GET /api/state` and `/api/state/<table>` | T3 | state, part 2 | `docs/judging/swarm-architect-2.md` 1.7; the test named in `docs/judging/b5-state.md` |
| ST-9 | The ties: a job page's own state, each stage's state on `/lifecycle`, and `docs/state.md` made … | T3 | state, part 2 | `docs/judging/swarm-architect-2.md` 1.7; the test named in `docs/judging/b5-state.md` |

### New since round 5, tried by no department (7)

- The device row's two actions (UI-17, F-82), walked to the end: the pages builder could not walk Apply and Keep for "Open a door", because the lab refuses the door's plan for its known limit (UI-3, UI-21). Walk it.
- To note: the frame's glance asks the machine up to 4 questions on every skinned page, `/state` too (the state builder's record).
- The laptop showcase's four tasks to the end (UI-21): a door, ad block, a backup, the guest network.
- A login tied to its place (ARCH-23): what a person on a phone sees when the phone changes network.
- The first-guard card on the Status page (K-86), and the words of `--first-guard-on` and `wickd uninstall`.
- A channel chosen at start (F-14) as a task; the HTTPS check as a task.
- The state page (ST-6): `/state` and `/state/<table>`, reached by its address only (K-106): can a person read what a row means.

## The look (UX, the critic)

### To check again: 16

| id | What | Level | Where its steps are |
|---|---|---|---|
| UX-26 | A change waiting for Keep goes out of sight | High | [issues/UX-r5.md](issues/UX-r5.md); the test named in `docs/judging/b5-look.md` |
| UX-27 | Tables: Devices is 1,063 px in a 762 px card with its actions out of sight; Tabs breaks an … | High | [issues/UX-r5.md](issues/UX-r5.md); the test named in `docs/judging/b5-look.md` |
| UX-28 | In Safari's engine nothing folds | High | [issues/UX-r5.md](issues/UX-r5.md); the test named in `docs/judging/b5-look.md` |
| UX-29 | The bar cuts the page's title to the brand's width | Medium | [issues/UX-r5.md](issues/UX-r5.md); the test named in `docs/judging/b5-look.md`, `docs/judging/b5-pages.md` |
| UX-30 | From 720 to 1439 px the bar is two rows (92 px) and the sticky rail sits 14 px under it | Medium | [issues/UX-r5.md](issues/UX-r5.md); the test named in `docs/judging/b5-look.md` |
| UX-31 | The phone's tab bar cuts its fourth word on every screen | Medium | [issues/UX-r5.md](issues/UX-r5.md); the test named in `docs/judging/b4-pages.md` |
| UX-32 | An open select list is see-through with sharp words behind it, runs 10 px off the bottom of a … | Medium | [issues/UX-r5.md](issues/UX-r5.md); the test named in `docs/judging/b5-look.md` |
| UX-33 | On a phone a select with long words is cut mid-letter and loses its chevron | Medium | [issues/UX-r5.md](issues/UX-r5.md); the test named in `docs/judging/b5-look.md` |
| UX-34 | In the night sheet the chosen theme's name is 3.2 to 1, and the sheet draws the segmented … | Medium | [issues/UX-r5.md](issues/UX-r5.md); the test named in `docs/judging/b5-look.md` |
| UX-35 | Pages UX-1 did not name: Status is 15 phone screens, Concepts 46, and a long plan prints one … | Medium | [issues/UX-r5.md](issues/UX-r5.md); the test named in `docs/judging/b5-look.md`, `docs/judging/b5-pages.md` |
| UX-37 | On touch 18 row actions reach 32 px, the pace's segments 34, the file field 36 | Medium | [issues/UX-r5.md](issues/UX-r5.md); the test named in `docs/judging/b5-look.md` |
| UX-44 | The list of drops has no swatch, and says "slowdown" where its lane says "slow or lossy" | Low | [issues/UX-r5.md](issues/UX-r5.md); the test named in `docs/judging/b4-steady.md`, `docs/judging/b4-pages.md` |
| K-15 | A wide table on a phone gives no sign that it scrolls | Low | the test named in `docs/judging/b5-look.md` |
| K-25 | Four simple pages link the stylesheet without its version | Low | the test named in `docs/judging/b1-ux.md`, `docs/judging/b3-pages.md` |
| K-65 | The lab says on no page what it still pretends | Low | the test named in `docs/judging/b1-ux.md` |
| W-1 | The channel map on the Wireless network page | T2 | the test named in `docs/judging/b1-wifi.md` |

### Known and open: do not file again (6)

| id | What | Where it stands |
|---|---|---|
| UX-43 | A history's figures are still one sentence of 154 to 200 characters; the live graph has no time … | in work, or merged in part |
| UX-45 | Tiles are 104 to 168 px by page; two hold a sentence | in work, or merged in part |
| UX-42 | Type: a card's first paragraph is still the grey footnote; 9 and 10 px words in a picture; … | ready |
| K-21 | Not started: the lifecycle page as a timeline, a 404 page, the guide's chapters as rows | waits |
| K-22 | The keep countdown and the agent-waiting banner were styled but never seen live | waits |
| UX-38 | Job pages at a desk: the form starts 916 to 1,318 px down on 7 of 8 pages (Medium, the critic's … | decided against |

UX-38 was decided against by the lead (the state first, the form one tap away): the Won't do column has the reason; open it again only with a measure of the task.

### Still in Doing: move a line up when its lane merges (17)

| id | What | Level | Its lane | Where its steps are |
|---|---|---|---|---|
| UX-36 | Blur where it does no work: the rail and the sheets; with no GPU the page scrolls at 2 to 5 … | Medium | the look, second round, part 2 | [issues/UX-r5.md](issues/UX-r5.md); the test named in `docs/judging/b5-look.md` |
| UX-39 | The Keep banner looks like a note | Low | the look, second round, part 2 | [issues/UX-r5.md](issues/UX-r5.md); the test named in `docs/judging/b5-look.md` |
| UX-40 | Once scrolled, the top 22 px of the window is a band of flat colour that cuts the glow | Low | the look, second round, part 2 | [issues/UX-r5.md](issues/UX-r5.md); the test named in `docs/judging/b5-look.md` |
| UX-41 | A chip and a fold's row give the pointer no answer; 17 chips make a strip 2,502 px long | Low | the look, second round, part 2 | [issues/UX-r5.md](issues/UX-r5.md); the test named in `docs/judging/b5-look.md` |
| UX-46 | Three pages have no frame at all; two keep the title in a card; a quiet connection takes a full … | Low | the look, second round, part 2 | [issues/UX-r5.md](issues/UX-r5.md); the test named in `docs/judging/b5-look.md` |
| UX-47 | A plan's "What changes" puts the new value 579 px from the name; code wells cut long lines with … | Low | the look, second round, part 2 | [issues/UX-r5.md](issues/UX-r5.md); the test named in `docs/judging/b5-look.md` |
| UX-48 | The calm preferences on the new layers | Low | the look, second round, part 2 | [issues/UX-r5.md](issues/UX-r5.md); the test named in `docs/judging/b5-look.md` |
| UX-49 | The phone's top bar: "Log out" is its largest thing on every screen | Low | the look, second round, part 2 | [issues/UX-r5.md](issues/UX-r5.md); the test named in `docs/judging/b5-look.md` |
| UX-50 | Frosted, not liquid: nothing in the glass changes shape | Low | the look, second round, part 2 | [issues/UX-r5.md](issues/UX-r5.md); the test named in `docs/judging/b5-look.md` |
| K-14 | The dark-bar skin's grey notes are below AA contrast (3.75 to 3.95 to 1) | Low | the look, second round, part 2 | the test named in `docs/judging/b5-look.md` |
| K-16 | Column names scroll out of sight on long tables | Low | the look, second round, part 2 | the test named in `docs/judging/b5-look.md` |
| K-17 | The live graphs page has no top bar and no time axis; the import's form is drawn the same way | Low | the look, second round, part 2 | the test named in `docs/judging/b5-look.md` |
| K-18 | The phone's tab bar: one name takes three lines | Low | the look, second round, part 2 | the test named in `docs/judging/b5-look.md` |
| K-19 | The concepts page leaves holes beside a short panel | Low | the look, second round, part 2 | the test named in `docs/judging/b5-look.md` |
| K-24 | The board page's radio table wraps into tall rows on a phone | Low | the look, second round, part 2 | the test named in `docs/judging/b5-look.md` |
| K-36 | Column heads that say the thing twice ("expert term / term", "driver / driver") | Low | the look, second round, part 2 | the test named in `docs/judging/b5-look.md` |
| K-106 | The State page is in no menu: it is reached by its address only; on a phone its wide tables … | Low | the look, second round, part 2 | the test named in `docs/judging/b5-look.md` |

### New since round 5, tried by no department (5)

- Everything the look's part 1 changed, on a real phone and in Safari itself: only WebKit's headless build was seen (UX-28).
- Devices as a list of records (UX-27); the Keep banner in view (UX-26).
- The new cards: the first guard held (K-86), a device row's five actions, the Best channel card, the HTTPS check's row.
- The state page (ST-6): tables that must not break words or push the page sideways on a phone (K-106).
- Status's four tiles, the rest folded (UX-35): 3.8 phone screens where it was 16.6, 2.5 at 1280 where it was 10.2.

## Code structure (the architect, if it looks)

### To check again: 11

| id | What | Level | Where its steps are |
|---|---|---|---|
| ARCH-9 | Every part of wickd with its own memory adds a lock to `Wick` and lines to `main.rs` | Low | [issues/ARCH.md](issues/ARCH.md); the test named in `docs/judging/b4-steady.md` |
| ARCH-12 | The timetable's approvals live inside the lifecycle | Low | [issues/ARCH.md](issues/ARCH.md); the test named in `docs/judging/b4-lifecycle.md` |
| ARCH-14 | Two small circles: one line in the router package, and core's types | Low | [issues/ARCH.md](issues/ARCH.md); the test named in `docs/judging/b2-structure.md` |
| CR-1 | The structure test: the code rule's nine numbers held in the gate, with one list of known … | T3 | `docs/judging/swarm-architect-2.md` 3.7; the test named in `docs/judging/b2-structure.md` |
| K-52 | The test that keeps the server out of the jobs' modules never reads `main.rs` | Low | the test named in `docs/judging/b4-lifecycle.md` |
| K-56 | A timetable's target jobs are planned from a look that may be `look_cache_seconds` old, while … | Low | the test named in `docs/judging/b4-lifecycle.md` |
| K-84 | The test that no job imports another stops at a file's first `#[cfg(test)]` | Low | the test named in `docs/judging/b5-structure.md` |
| ST-1 | The declaration and the one renderer | T3 | `docs/judging/swarm-architect-2.md` 1.7; the test named in `docs/judging/b4-st1.md` |
| ST-2 | The machine's tables, the twelve most asked | T3 | `docs/judging/swarm-architect-2.md` 1.7; the test named in `docs/judging/b5-state.md` |
| ST-4 | wickd's own memory: each part counts its tables (rows, bytes, bytes at the cap) and gives rows … | T3 | `docs/judging/swarm-architect-2.md` 1.7; the test named in `docs/judging/b4-steady.md` |
| ST-5 | The disk tables: wickd's own files, and the files the ways declare | T3 | `docs/judging/swarm-architect-2.md` 1.7; the test named in `docs/judging/b5-state.md` |

### Still in Doing: move a line up when its lane merges (1)

| id | What | Level | Its lane | Where its steps are |
|---|---|---|---|---|
| ARCH-4 | The board in a test has no module | Medium | ARCH-4 | [issues/ARCH.md](issues/ARCH.md) |

The architect is not one of round 6's seven departments. These nine are code-shape tickets
no department filed: they are seen by reading the code and by the structure test's own
numbers (`WICK_PRINT_STRUCTURE=1 cargo test -p wickd structure -- --nocapture`).

## Only the board can show

Not round 6's on a Mac: the README's "Only the board can show" has the whole list. New since
round 5: a channel chosen at start (NET-15), a network behind a home device and every new
firewall rule through `nft -c` (NET-24, NET-27, NET-30), a cable pulled with sharing on
(NET-20), `dig HTTPS` for a blocked name (NET-21), the public name's update under the helper's
sandbox (SEC-9, SEC-11), install, the first-guard flags, a masked unit and uninstall on Linux
(SEC-12 to SEC-14, SEC-18, K-76, F-87), and memory under musl (RUN-4, RUN-5, RUN-12, MS-7).

---

## Round 6, second pass: what the departments filed against the merged head

Round 6's departments each scored and filed their own numbered tickets. The numbers start again
at 1 for each department, so **they are not round 4's tickets of the same name** (NET-1 here is
not the blocklist exemption of `issues/NET.md`). Written `(r6)` where both could be meant. The
filing texts are not in this repository: each title below is read from the commit that fixed it,
and the pkg group's ids are matched to its fixes in the order of its commit message, not from the
filed text. **Scores before fixes:** networking 7.5, security 8.5, documents 8.5, use 8.5, black
box 8.5, stability 7.5, structure 8.5. Status was confirmed against `dev/firmware` at `595e1dd`
(code, tests and docs of each merged branch). "Fixed" means merged and in Testing: no department
has looked again.

**The pkg group** (merged `4b2b6cc`, commits `3f91517` and `fc53ff8`): SEC-1 to SEC-4, RUN-1,
RUN-5, RUN-8, NET-3 and ARCH-4. Together: the DD-WRT account kept in `/jffs/wick/account`; the
helper and wickd loops give up loudly and clear their process ids; the DD-WRT stage scripts wait
up to 180 s for the helper in the background; `/etc/wick` and `/var/lib/wick` 0700 owned by `wick`
and umask 077; a stale socket removed; wickd waits inside its instance and stops (`STOP=5`) before
the helper (10); OpenWrt's network stage runs on a default route from a hotplug hook; messages
point at the package; the tests assert START/STOP order and umask; DD-WRT install and upgrade call
`verify-release`. All of it is read by `sh -n` and shellcheck and dry-run off the device; none has
run on a router.

### Networking (3)

| id | What | Status | Branch, and what is left |
|---|---|---|---|
| NET-1 | A DHCP reply from a private server outside the uplink's listed networks was dropped by the bogon drop, so a router behind another router got no address | fixed | fw, merged `a7ba9d6` (`cf8b075`); `gatekeeper/nftables.rs`; Testing |
| NET-2 | The forward chain carried a literal home IPv6 prefix; home IPv6 going out is now checked by route | fixed | fw, merged `a7ba9d6` (`cf8b075`); Testing |
| NET-3 | OpenWrt's network boot stage could run before a default route existed; it now runs when one exists, from a hotplug interface hook | fixed | pkg, merged `4b2b6cc` (`fc53ff8`); `init/openwrt/`; untried on a router |

### Security (8)

| id | What | Status | Branch, and what is left |
|---|---|---|---|
| SEC-1 | Init scripts and packages: the state folders (`/etc/wick`, `/var/lib/wick`) were not private and the programs ran with a loose umask; now 0700 owned by `wick`, umask 077 | fixed | pkg, merged `4b2b6cc` (`fc53ff8`); the pkg group, see the note below |
| SEC-2 | Init scripts: a socket left by an earlier run made "the socket is there" mean nothing; now removed at start and stop | fixed | pkg, same group |
| SEC-3 | DD-WRT: the `wick` account was lost when DD-WRT rebuilt `/etc/passwd`; now kept in `/jffs/wick/account` and added back at each start, and a script whose user cannot be made fails with a message | fixed | pkg, same group; untried on a router |
| SEC-4 | DD-WRT install and upgrade did not check a signature; they call `wickd verify-release` (with `--installed` and `--target`) when one is given | fixed | pkg, same group |
| SEC-5 | The release check opened the file twice and could follow a link or wait on a pipe; it now opens once, refuses a link, pipe or device, and returns the digest of what it read | fixed | relfix, merged `a46e60d` (`5c58e38`); Testing |
| SEC-6 | `verify-release` took `--key`, so a key given by the caller could make a trust decision; it has none, and `--installed` and `--target` are required. `owner-check-release` is a separate mode that prints "NOT A TRUST DECISION" and exits 3 | fixed | relfix, same merge |
| SEC-7 | The key file was read by path, accepted base64 with stray bits and one key; now one handle, canonical base64 only, up to four keys (removing a line revokes) and a version floor `MIN_VERSION` | fixed | relfix, same merge; [release-signing.md](../release-signing.md) says the revocation story |
| SEC-8 | The root helper's unit had a wide sandbox; it never sets the clock, has a private `/dev`, a system-call filter and no netlink socket, and says which options are left off on purpose | fixed in part | tlsrt, merged `a18a0c2` (`350fae6`); systemd only: the procd and DD-WRT scripts carry no copy of the sandbox ([dropin/dd-wrt.md](../dropin/dd-wrt.md) 6.6) |

### Stability and speed (8)

| id | What | Status | Branch, and what is left |
|---|---|---|---|
| RUN-1 | DD-WRT: the helper's and wickd's restart loops spun on a failing program; they now give up loudly after quick failures (5 runs in a row that end within 10 s) and say so | fixed | pkg, same group as SEC-1 to SEC-4; untried on a router |
| RUN-2 | On a board with no clock the self-signed certificate was valid from 1970 and kept for ever; it never starts before the build date and is made again when expired or wrong | fixed | relfix, merged `a46e60d` (`5c58e38`); Testing |
| RUN-3 | The memory notes named the wrong files and did not say `/var` is RAM on OpenWrt and DD-WRT (the journal, undo record and backups are router RAM and lost at reboot) | fixed (the words); the real question is OQ-17 | seam, merged `05368d1` (`e50a9b2`); [memory-caps.md](../memory-caps.md) |
| RUN-4 | TLS needed processor instructions an APU2 or a Pi 4 lacks; wickd now picks graviola or the pure-Rust RustCrypto provider at start | fixed | tlsrt, merged `a18a0c2` (`350fae6`); +350 KB on aarch64 (7,776,784 to 8,127,792); a pre-release crate in every build (OQ-13); not measured on a board |
| RUN-5 | DD-WRT: the boot stages could miss the helper; they wait up to 180 s for it in the background, one waiter at a time; OpenWrt's first stage waits up to 10 s by design | fixed | pkg, same group; untried on a router |
| RUN-6 | (no merged branch names it) | open | not found in any merged record; the lead to place it |
| RUN-7 | The ledger's memory bound was 72 MiB, loose against 45.2 MiB measured; now 48 MiB | fixed | seam, merged `05368d1` (`e50a9b2`) |
| RUN-8 | OpenWrt: wickd waited for the helper inside `start_service` and stopped after it; it now waits inside its own instance and stops first (`STOP=5` before the helper's 10) | fixed | pkg, same group; untried on a router |

### Use (5)

| id | What | Status | Branch, and what is left |
|---|---|---|---|
| UI-1 | The live note was a live region and spoke every update; a quiet one speaks state changes only | fixed | uifix, merged `a8d986e` (`b7822f3`); Testing |
| UI-2 | A network name of invisible or direction-changing characters showed as blank or reversed; they are cut out and an empty name gets a label | fixed | uifix, same merge |
| UI-3 | "Learn more" on `/live` led to a 404 when the learn add-on is not built; it shows only when it is | fixed | uifix, same merge |
| UI-4 | The tab bar and rail let the page show through; at least 80 % opaque in both themes, contrast tested | fixed | uifix, same merge |
| UI-5 | Small mends: black ground and `theme-color`, plain-text cards without script, a 405 with `Allow`, 401 and 429 for login, `Permissions-Policy`, `live.js` cached and gzipped, level track 3:1, no links into the source tree, 13-device update budget tested | fixed | uifix, same merge |

### Documents (1)

| id | What | Status | Branch, and what is left |
|---|---|---|---|
| DOC-1 | The memory notes named the wrong files and said nothing of `/var` being RAM (filed with RUN-3) | fixed | seam, merged `05368d1` (`e50a9b2`) |

### Code structure (4)

| id | What | Status | Branch, and what is left |
|---|---|---|---|
| ARCH-1 | Ways called `systemctl` directly; no way learned its init system | fixed in part | seam, merged `05368d1`: the seam checks every service name on every path and 17 call sites use it; they always pick systemd. Left: the probed manager threaded through every job, the procd and DD-WRT `Change` beside each `systemctl` one ([dropin/dd-wrt.md](../dropin/dd-wrt.md) 6.6) |
| ARCH-2 | The structure gate let a known-exception row stay above the code's real number | fixed | seam, same merge: a known row above the code's number now fails (STALE); eight ceilings lowered |
| ARCH-3 | A161's text did not say what the gate holds | fixed | seam, same merge |
| ARCH-4 | Install messages pointed at the systemd-only `wickd install` on OpenWrt and DD-WRT | fixed | pkg, same group; messages point at the package |

### The Redmi AX6S tickets (13)

Filed by the ax6s lane ([comparison/openwrt-ax6s.md](../comparison/openwrt-ax6s.md) section 10),
for the owner's router ([boards/xiaomi-redmi-ax6s.md](../boards/xiaomi-redmi-ax6s.md)). No merged
branch touches the Wi-Fi job for them: all 13 are open, and AX6S-5, -6, -9, -10, -11 and -12 need
the router itself (Wave E).

| id | What | Status | Branch, and what is left |
|---|---|---|---|
| AX6S-1 | The Wi-Fi job's hostapd way runs its own hostapd per radio under systemd; OpenWrt runs one `wpad` from `/etc/config/wireless` under procd and netifd. Blocks the way for the Wi-Fi job and the guest network | open | needs an OpenWrt way (`uci wireless` plus `wifi reload`, or `ubus`); the seam's OpenWrt name is `wpad` |
| AX6S-2 | The job has one radio and one band; the AX6S has two (2.4 GHz HT only, 5 GHz HE) | open | two radios under one job; an unreadable `iw phy` becomes a refusal |
| AX6S-3 | Width stops at 80 MHz; the parsers already know 160 | open | allow 160 where the radio lists it; keep the radar rules |
| AX6S-4 | The job writes 802.11v and Enterprise lines the image's `wpad-basic-mbedtls` builds without | open | `wpad-mbedtls` in the recipe; the job refuses what it cannot test |
| AX6S-5 | The radio's channel list is read before the country applies (OpenWrt 25.12.6 order, mended by `56d466a75d`) | open | `iw reg set` and `iw reg get` per radio first; needs the board |
| AX6S-6 | No mt76 `iw phy`, survey or radar fixtures | open | record both radios on the board; needs the router |
| AX6S-7 | wick knows nothing of hardware offload or WED (no flowtable code) | open | an offload section: read, then on/off as a plan; the default is OQ-23 |
| AX6S-8 | The first guard allows `br-wick`; the AX6S bridge is `br-lan`, so the guard would cut ssh and the pages at every boot | open | name `br-lan` by the board profile; `wick-first-guard` has no OpenWrt script yet |
| AX6S-9 | No board profile (`xiaomi,redmi-router-ax6s` unknown): no antennas, ports or chips on the page | open | a profile once the unit is read |
| AX6S-10 | Guest network: the second name needs its own BSSID inside the radio's address mask; mt76 may not set it | open | record the mask on the board; with AX6S-1, `uci` wireless, network and firewall |
| AX6S-11 | 5 GHz country, power and the `factory` partition's region may differ from wick's list | open | read `iw reg get` and the region word on the board |
| AX6S-12 | `parse_version` reads `v2.10`; OpenWrt's hostapd is a snapshot (unverified) | open | record the board's line as a fixture |
| AX6S-13 | `hostapd_cli` is in `hostapd-utils`, not `wpad`; without it reads fall back to `iw` | open | `hostapd-utils` is in the recipe; confirm on the image |

**Totals:** 29 tickets from the departments: 26 fixed (RUN-3 as words only; the real question is
OQ-17), 2 fixed in part (SEC-8, ARCH-1), 1 with no record (RUN-6). Beside them the 13 AX6S
tickets, all open. Severities were not kept with the filing.
