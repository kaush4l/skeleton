# Glossary

The words this project uses, so code, pages and the manual say the same thing.
Plain word first; the expert term after it, so experts can find their way and
learners can look it up.

## How the program works

| Word | Meaning |
|---|---|
| **job** | One issue a router solves for people, such as handing out addresses or forwarding a door. One folder per job in `packages/router/src/jobs/`: the job in `mod.rs`, one file per way. Written once: its settings, checks, page and guide (`wick_core::Job`, in `core/src/job.rs`). |
| **concept** | Only this: the `Concept` the server holds, one per job: the job together with its ways, its current settings and its latest look (`packages/router/src/concept.rs`). It keeps the rules every job follows. In plain talk, say "job". |
| **concepts page** | `/concepts`: every concept on one page, grouped by **area** (internet, home network, Wi-Fi, safety, names, speed, watching, the router itself; `registry::AREAS`), each with its names, the issue it solves, its ways, every option and its numbers, read from the program itself (`server/src/concepts.rs`). Linked from every page's top bar. |
| **number** (metric: a gauge or a counter) | One thing a job measures now (devices joined, bytes sent, leases in use), named plainly and expertly, with its unit (`Reading`). Code: `core::metric::Metric`, from `Job::metrics`. Shown in a job's "Numbers now" card, on the concepts page and in MCP's `look`. A number that could not be read is "not known" with the reason, never zero (BD-05). Not a route's metric, which is its **cost**. |
| **option** (setting, parameter, form field) | Anything a job can be told: a setting on its form or a parameter that tunes it. A job's "Every option" card lists each with what it does, its value now, its default and what it may be. |
| **way** | One alternative implementation of a job: a program that does the work (hostapd, or NetworkManager's hotspot, for the wireless network). A way supplies only what differs: what it needs installed, what it reads and changes, how it looks at the machine, and its plan (`wick_core::Way`). The way is the one found running at first start (or the first that can run); the settings file records it. Moving the job to another way is a **handover**, offered only between two ways that both take part (architecture A67); for every other job switching is not offered (A31). |
| **way settings** | Settings only one way has, which the job never sees (the hostapd way's bridge, the NetworkManager way's profile name): the way's `Own` type, stored in the job's settings file under `"way_settings"`. |
| **way facts** | What only one way needs to know from the machine to plan (the hostapd file as it is now): the way's `Facts` type, made on every look, never stored. |
| **declaration** | What a job or way says about itself, as data at the top of its file (the code types are `About` and `WayAbout`): its name, what it reads, what it changes and how much harm each change could do, what it needs, its parameters. Each page shows it ("What this page may read and change on the machine"). |
| **allowance** | One line of a way's declaration: a program with the exact shape of its arguments (`iw dev * station dump`; `*` is one name, `?` one value, a final `…` (the one Unicode character) any further values, none starting with `-`) or a file path (`/etc/hostapd/*.conf`). The code module is `reach`. Anything not allowed is refused by core and again by the machine. |
| **rated change** | An allowance in a way's `changes`, with its impact and what it does to people (`Change::high(..., "restarts the access point: ...")`). A step's impact comes from these, never from the way. |
| **need** | Something a way needs installed (the `hostapd` program), with how to install it. At start the server probes every need; a way with a need missing cannot be active, and the page says what to install instead of breaking. |
| **lifecycle** | look -> choose -> check -> plan -> apply -> keep (or undo). The same for every job and every way. |
| **stage** | One of the lifecycle's six steps: look, choose, check, plan, apply, keep (`wick_core::Stage`). The word means only these. |
| **keep state** | Where the one change in flight stands for the keeper: quiet, applying, waiting for Keep, undoing (`KeepState`). |
| **lifecycle view** | The page `/lifecycle` (and `docs/lifecycle.md`): every stage, what happens, and which function in which file does it, for core, the router package, the server and each job and its active way. Both are made from one list, `PLACES` in `server/src/places.rs`, and tests check every function is in its file and the doc matches. It shows where a plan in flight is. |
| **the code rule** | A job's code in the lifecycle's order (declare, look, choose, check, plan, show), one function a step, each layer calling only the layer below it; only the machine touches the computer and only the applier runs a plan (`docs/writing-a-job.md` 3.1; the layers in `docs/lifecycle.md`). Held by the **structure test**. Expert: layering and cohesion rules. |
| **structure test** | `server/src/structure.rs`: the code rule as nine numbers with named limits (`LIMITS`: a function's lines, a file's, nesting, modules in a circle, steps in a function, blocks written twice, a way's order, lines across a layer, the lifecycle driven from outside). It fails on something new over a limit, on a **known exception** that grew, and on one that is no longer over its limit. |
| **known exception** | A place over one of the code rule's limits today, a row of `KNOWN` in `server/src/structure.rs` with its number and the ticket that removes it. A fix deletes its row, so the list only shrinks. Expert: a baseline, a ratchet. |
| **look** | One read-only question for the machine: a program to run or a file to read (`Look`). A way asks only the looks it declared, in up to three rounds. |
| **answers** | What the machine said to each look: the text, "no such file", or why it failed (`Answers`). |
| **proposal** | The reply to changes: problems, or a plan with the settings it leads to (`Proposal`). Problems mean no plan. |
| **tuning** | The values chosen for a job's parameters; only those that differ from the default are stored (`Tuning`). |
| **metric** | One number a job measures now (devices joined, bytes sent, names turned away), named twice, plain and expert, with its unit (`Metric`, `core/src/metric.rs`; a job's `Job::metrics`). A number the job could not read is "not known" with the reason, never a zero. Each chapter lists its job's under "What this job measures". |
| **reading** | A metric's value with its unit: a count, bytes, bits per second, tenths of a percent, dBm, milliseconds, seconds, megahertz, a state in words, or not known and why (`Reading`). Whole numbers only. |
| **concept index** | `docs/engineering/concepts.md`: every type, part, parameter, job, way and option of the project in one place; its job and parameter tables are made from the code, and `packages/router/tests/every_concept_is_explained.rs` keeps them equal to it and checks every one is explained in its chapter. |
| **keeper** | Core's apply-keep-undo rules, a small state machine with the keep window's deadline (`Keeper`, `core/src/keep.rs`). |
| **pending record** | `pending-apply.json` in the state folder: how to undo the change in flight, written before each command, so a crash is undone at the next start. One that cannot be used is moved to `pending-apply.unrecovered.json`, and applying stays off until the owner has looked. |
| **in flight** | The one change applied and not yet kept or undone. |
| **actor** | Who asked: the owner (logged in on the pages), the agent (MCP token), a schedule the owner approved (the clock), or wickd at boot putting back what the owner kept. |
| **notice** | What people will notice while a step runs ("Wi-Fi devices drop for about 5 s"). |
| **trade-off** | One line per way saying why to pick it over another, cost included. |
| **seen** | What the machine is doing right now, read fresh on every look (reused for a couple of seconds at most). Never stored. |
| **settings** | What the owner wants for one job. Stored as JSON in `<settings folder>/<job-id>.json`, as `{"way": "<way id>", "settings": {...}}`, readable by its owner only (it may hold the Wi-Fi password). Saved only when the owner keeps a change. |
| **parameter** | A number that tunes behaviour, named and explained: its key, plain help, unit, default and allowed range (the keep window, signal cut-offs, size limits, timeouts). Logic reads parameters, never magic numbers. Job parameters are shown under "Advanced details" and changed through the lifecycle; server parameters live in `wickd.json`. |
| **adopt** | Turn what is seen into settings, the first time a job has no settings file, so nothing changes until the owner changes it. The way found running is the one adopted. |
| **problem** | A plain-language reason settings cannot be applied ("the pool's first address is outside the home network"). A plan with problems cannot run. |
| **plan** | The ordered steps that would make the machine match the settings. Shown before anything runs. |
| **step** | One sentence of what will happen, the exact commands that do it, the commands that undo it, what the owner will notice, and its impact. |
| **impact** | How much harm a step could do if it were wrong. **Low**: it cannot cut anyone off or open the router up, whatever its value (dnsmasq re-reading its fixed-address list). **High**: it could (restarting a network, a bridge or the radio, Wi-Fi security, routes, the firewall, the uplink, admin settings). A step's impact is the highest of its commands' (undo included), as the way's declaration rates them; a plan is as risky as its riskiest step; changing an advanced setting (a parameter or a safety switch) is high impact too. |
| **approval** | An agent's (MCP) high-impact plan does not run: it waits for the owner, who approves it on the page, logged in. Only then does it run, and only the owner can keep it. |
| **command** | A program and its list of arguments (argv), or "write this file", or "remove this file". Never a shell line. A secret inside a command is shown as "(hidden)" everywhere, and may only travel in a file, never on a command line. |
| **apply** | Run a plan's steps in order through the machine, keeping a copy of every file first and an undo record on disk. |
| **keep** | The owner confirms an applied plan within the keep window (the `keep_window_seconds` parameter, 90 by default). Without it, the plan is undone. Keep saves the settings and removes the pending record; if either cannot be done, the change is undone instead. |
| **undo** | Put back files that were overwritten, then run each step's undo commands, newest first. Also runs at start for a change a crash left un-kept. |
| **journal** | The append-only record: one line per event (apply, each command, keep, undo, logins, the first refusal of a pause, every agent tool call with its token and address, every scheduled run), with the time, the plan and what happened. Never holds a secret; a line can never become two. Each line ends with ` #` and a hash chaining it to the line before (the **journal chain**). Put aside as `journal.log.1` at its size limit, a few old files kept. |
| **journal chain** | Each journal line's last word: BLAKE2b-256 of the previous line's hash and this line's text, so an edited, removed or moved line breaks every hash after it (docs/standard.md E-10). The newest hash is the chain's **head**; the System page checks the chain and shows the head. |
| **mode** | `observe` (look and plan only; the default) or `apply` (plans may run). |
| **machine** | The seam between jobs and the real computer. Two adapters: `linux` (runs programs, never through a shell) and `simulated` (answers from fixtures, records commands). Both check every request against the asking way's declaration before doing anything. |
| **fixture** | A real command output recorded from the router board (with private values replaced), used by tests and the simulated machine. A few hand-written ones are marked **synthetic** in their first line. |
| **package** | A group of jobs one server hosts. The router is the first package. |
| **page** | A job's view: a `Node` tree the server turns into HTML (and into text for agents). |
| **guide** | Each job's chapter of the manual (`docs/manual/<job-id>.md`), built into the program and shown on the job's page under "Learn". Each field's "?" links to its heading in the guide. |
| **layout** | A JSON file that arranges pages into a menu (tabs like DD-WRT, a side menu like OpenWrt's LuCI, or a simple one). Changes no behaviour. An old menu item we do not plan keeps its place with the reason. |
| **skin** | How a layout's frame looks, named in its JSON (`"skin": "blue-tabs"`): one stylesheet written from scratch (`server/src/skins/`) and the frame pieces that look needs (A145). `blue-tabs` (Tabs layout) is a black page with grey and blue tabs and a help column; `dark-bar` (Side menu layout) is a dark bar with the menu on top and white sections. No skin: wick's own look. A skin changes no behaviour and no words. |
| **glance** | The small box at the top of a skinned frame: the router's name, the time, how long it has been on and the uplink's address, read fresh for each page through the ways that declared those reads (`server/src/look.rs`). |
| **live page** | The page `/live`, first in the bar: the internet (up or down, the uplink, its speed now, the latency), each device at home now by name with its speed, the router itself and what waits for you, updated every `look_cache_seconds` by `/live.js` from `/api/live`; without JavaScript, a snapshot that says so (`server/src/live.rs`). |
| **help column** | In the `blue-tabs` skin, each basic setting's help beside the form, in the page's order, instead of under a "?". |
| **theme** | Colour and size tokens; the renderer reads them and nothing else for style. |
| **health check** | A repeated test (ping, TCP connect, HTTP status, DNS lookup) of a link or any local service, with an up/down rule ("down after 3 failures in a row, up after 2 successes"). |
| **MCP** | Model Context Protocol: the endpoint where an AI agent uses the same lifecycle as a person, with an **agent token**; the autonomy is set in `wickd.json`. Seven tools, each allowed from one scope up: `read` may call `look` and `check` (the **auto check**: read-only, but it sends one ping and one name lookup, and writes the journal); `plan` also `propose` and `import_dd_wrt` (DD-WRT settings as plans, nothing run); `apply` also `apply`, `keep` and `undo`. The one list is `scope_needed` in `server/src/mcp.rs`; a test keeps this row equal to it. |
| **agent token** | A bearer token for MCP: 256 random bits, shown once, stored only as an Argon2id hash with its name, first characters (to tell tokens apart), **scope** (`read` by default, `plan`, `apply`) and when it was made (`mcp_tokens` in `wickd.json`). Listed, made and revoked on the Admin access page. |
| **re-authentication** | The password asked again: always for a new password or a new token, and before a high-impact Apply or Approve from a page unless the login is **fresh** (given within `reauth_window_minutes`). Counted like a login attempt. |
| **listen rule** | Where the admin pages and MCP may answer: loopback, a private address on a home interface, Tailscale's range on `tailscale0`; never an uplink (architecture A7). One function, used at start and shown on Admin access. |
| **probe** | A small network test the machine does itself, without starting a program: TCP connect, HTTP status, a DNS question (`Look::Probe`, declared as `Allow::Probe`). Health checks ask them, with one time limit for the whole test (architecture A52). |
| **armed** | Put on the machine by a plan for a background tick to follow: the health checks' armed list, the schedules' timetable. Settings say what the owner wants; the armed file is what runs. |
| **health tick** | wickd's background task that sleeps until an armed health check is due, asks its probes, counts them with the up/down rule (the job's monitor, with a ring of results per check), and writes the results file `/var/lib/wick/health/state.json` that other jobs read. |
| **timetable** | The schedules job's list of timed changes, one line each (`night-hide daily 23:00-07:00 wireless-network hidden=on/off`); armed in `/var/lib/wick/schedules/timetable.json`. A line with a start and an end time is a **window**: the end puts back the end values. |
| **due note** | The empty file a systemd timer leaves in `/var/lib/wick/schedules/due/`; wickd picks it up, removes it, and runs the approved line. |
| **schedule approval** | What a timetable line was approved to run: its start's (and end's) plan commands and impact, worked out when the owner kept the timetable. At its time a line runs only within it, with the clock synced, as the **clock** actor; otherwise nothing runs and the owner is told. |
| **sealed backup** | A backup encrypted with the owner's passphrase (`gpg --symmetric --cipher-algo AES256 --armor`, the passphrase in a 0600 file, never on a command line), written as text (`.json.asc`) so the page can show it, download it and take it back pasted or as a file. A **plain backup** leaves every secret out and says so. Neither ever holds `wickd.json`. |
| **opened backup** | A backup unsealed or copied into the 0700 staging folder and checked (size, format, known jobs only, each file loaded by its own job) before it can be restored. |
| **restored settings** (waiting room) | Staged configuration import: a restore's settings of one job, in `<settings>/restored/<job id>.json`, shown on the Backup page against what is kept; used only when that job's own plan is applied and kept; never read at boot (architecture A50). |
| **battery clock** | The RTC. The board has none: its clock reads 1970 at boot and is right only after NTP sync, which matters for schedules, certificates and token times (docs/standard.md L-08). |
| **background unit** | A transient systemd unit (`systemd-run --no-block`) that runs past wickd's command time limit: the software job's upgrade, which must never be stopped half way. |
| **own table** | One nftables table a firewall job keeps, `table inet wick_<job>`, as one file under `/etc/wick/nftables/`: checked with `nft -c -f`, then loaded with one `nft -f` transaction that replaces only that table (`programs/nft.rs`, architecture A22). Every rule in it carries a comment saying why it is there. |
| **foreign table** | A firewall table another program keeps (NetworkManager's `nm-shared-*`, Docker's and Tailscale's iptables tables). Read and shown, never changed; its drops still apply. |
| **lock-out check** | Before a gatekeeper plan: who is talking to an admin door right now (`ss`), and through which connection. A plan that would turn away their next knock is refused (standard E-07). |
| **drift** | A wick table that runs differently from its file (a rule added or removed by hand). Shown on the page; applying again puts the file's rules back. |
| **home interfaces** | The interfaces of the home network (`home_interfaces` in `wickd.json`, `br-wick` by default). wickd listens only on loopback, their private addresses and Tailscale's. |
| **section** | A part of a job's page an old menu item points at (`/c/<job>#section-<id>`): the page draws `Node::Anchor` there, and a test checks every layout link lands on one. |
| **not here** | A card on a job's page for parts the old menus have and this page does not do (yet), each with its anchor and one sentence saying why, so a menu link never lands nowhere. |
| **put back at boot** | `wickd apply-kept`, run at boot before wickd, as the user `wick` through the root helper: **before the network** (`--stage before-network`, `Before=network-pre.target`) the firewall tables from their kept files, the guard first; once the network is up (`--stage after-network`) the rest a restart wipes (queues, road rules), planned from kept settings, as "wickd at boot" (architecture A29, A63). |
| **request** | A form switch that asks for one action in this plan and is never stored (fetch the lists now, send an update now, restart): a kept settings file never holds one, so nothing repeats it by itself. |

## Words added in round 2 (2026-12-01)

| Plain word | Expert term | Meaning |
|---|---|---|
| **way parameter** | way-level tuning (`Way::PARAMETERS`) | A number only one way is tuned by (how many devices hostapd lets join); shown under "Advanced details" while that way is in use, kept in `way_settings` (A30). |
| **way note** | — | The sentence a job's page shows first when something about its way needs the owner: the settings file names a way that is not the one running, two ways say they run, or the named way cannot run here. |
| **wildcard list** | wildcard blocklist (OISD `domainswild2`, Hagezi `wildcard`) | A blocklist whose every name blocks itself and every name under it; written as `local=/name/` in a dnsmasq drop-in, so changing it restarts the home network (A35). |
| **day clock** | the kernel's weekday clock (`sys_tz`) | The clock the kernel judges a time rule's day on: UTC, unless the battery clock keeps local time (A34). |
| **radar channel** | DFS channel (802.11h) | A 5 GHz channel shared with radar (52 to 144): the access point must listen first and leave when it hears radar, which only some radios can do. |
| **stand-in** | sanitized fixture value | A harmless value put in a recording in place of a private one (`02:00:00:00:00:NN`, `example.ts.net`, `wick-board`) (A36). |
| **fail-closed table** | fail-closed default ruleset (B-02) | Replaced in round 3 by the **first guard** and its **fallback guard** (A102): the install's tables root loads at boot before the network; the kept rules replace them (A37). |
| **before the network** | `Before=network-pre.target` | The first boot stage of `wickd apply-kept`: wick's firewall tables are loaded from their kept files before any connection is up. |
| **road out** | default route (any routing table) | A connection a road to the internet leaves by now; the gatekeeper and address sharing follow these, so a spare uplink is guarded and shared (A41). |
| **road back** | source-based policy routing (per-WAN table and `ip rule from`) | An uplink's own table and rule, so replies from its address leave through it. |
| **admin tunnels** | admin access over VPN interfaces | The tunnel connections whose devices may reach SSH and wickd's pages (Tailscale at first) (A40). |
| **kernel switches** | sysctl hardening (I-06) | Redirects, source routing, martian logging, SYN cookies and the reverse-path check, kept by the gatekeeper. |
| **wickd's part** | `About::wickd` (`FromWickd`) | What a job asks of the server beyond the lifecycle: put back at boot, a card of wickd's facts, an action after Keep (A39). |
| **root helper** | privileged helper, privilege separation | `wickd helper`: the only part that runs as root; it runs only what the ways declared, for wickd, over a Unix socket (A44). |
| **who may connect** | source address allow-list | Loopback, the home networks wickd listens on, Tailscale's ranges; anything else is closed as it connects (A7). |
| **journal key** | keyed hash chain (BLAKE2b keyed mode, a MAC) | The secret that makes the journal's hashes; without it a forged line cannot be given a hash that fits (O7). |
| **self-signed certificate** | self-signed X.509 certificate | The certificate wickd makes for itself; the browser warns once, and the owner compares its fingerprint (A25). |
| **fingerprint** | SHA-256 certificate fingerprint | The certificate's SHA-256, as `AB:CD:...`, to tell the router's certificate from another. |
| **HTTPS only** | HSTS (`Strict-Transport-Security`) | Tells the browser to use HTTPS for this router for a year. |
| **body deadline** | request body timeout (slowloris defence) | A request's body must arrive whole within `body_timeout_seconds`. |
| **content hash** | content binding | What a schedule approval keeps for each file: a hash of exactly what it will write (A49). |
| **gates** | CI quality gates | `scripts/check.sh`: the compiler's version, format, lints, tests, board build and size, supply chain (A48). |
| **place** | old page; a DD-WRT/LuCI page that held several jobs | One old menu item drawn as one page with each job's part in the old page's order (`/old/<layout>/<n>`) (A55). |
| **part** | section of an old page | One job on a place, under the old page's words for it, with its form or its state. |
| **status page** | dashboard, overview | The first page: what waits for the owner, the "now" card of the layout's home jobs, every page, the journal. |
| **now card** | status card | The first card of a job's page: what the job is doing right now (A57). |
| **what changes** | diff | The top of a plan page (and of an agent's proposal): each setting old to new, each written file's lines taken out and added, secrets hidden (A59). |
| **suggested line** | prefill | A line another page writes into a job's form (Pause, Fixed address); nothing changes until the owner applies the plan (A58). |
| **old name** | legacy label | The old product's name for a setting, shown beside the plain label in the DD-WRT and OpenWrt layouts. |
| **showcase board** | simulated machine with synthetic extras | The recorded board plus a fixed address and answers to the diagnostics tools, for showing every page's paths from outside; what `--machine simulated` serves. |
| **test board** | test double over the machine seam | A test's board (`simulated::test_board::Board`): the recorded board with a few answers and files said by name, and a job on it probed, adopted and looked at in one line (ARCH-4). |
| **gatekeeper banner** | — | The line every page shows in apply mode while wick's gatekeeper is not running: other high-impact changes wait for it (A38). |
| **left out at boot** | — | A job whose settings file `wickd apply-kept` cannot read or load: it alone is skipped, journaled, and the rest go on; if it is the guard, the first guard stays (A64, A102). |
| **backup file** | configuration export and import | A kept copy downloaded from `/backups/<name>`, or brought back from a file on `/backups`, which only proposes the backup job's plan (A66). |

## Words added in batch 5 (parity, 2026-12-01)

| Plain word | Expert term | Meaning |
|---|---|---|
| **handover** | way switch with a joint plan (A67) | One plan that moves a job from the way in use to another: the old way's **stop** steps, then the new way's **start**; undone whole without Keep. Offered only between ways that both take part (`Way::HANDOVER`); the address pool's carries fixed addresses and leases across. |
| **old way / new way** | — | The two ways of a handover; each step says which, and runs with that way's declaration. |
| **watched** | reconciled while running (`AtRestart::PlannedAgain { watched: true }`) | A job whose work can vanish without a restart (traffic shaping on a `ppp0` a PPPoE login made again); wickd puts back what was kept within a minute (A101). |
| **forced DNS** | DNS redirect (DNAT to :53) | Home devices' name questions to other servers are answered by the router. |
| **trust anchor** | DNSSEC trust anchor (DS of the root KSK) | The root zone's keys every signature chains up to: 20326 and 38696. |
| **pre-shared key** | WireGuard PresharedKey | A 32-byte secret one pair of tunnel ends share, mixed into the handshake. |
| **new end** | router-generated peer | A tunnel end whose keys the router makes; its config is shown once. |
| **one-time config** | ephemeral peer config | A new end's config, kept in memory until shown once after the password. |
| **other home network** | additional LAN bridge and subnet (NetworkManager shared mode) | A second (third...) street at home: its own bridge `br-<name>`, addresses and address pool; the guest network is one. |
| **VLAN port** | 802.1Q VLAN interface as a bridge port | Frames tagged with one number on one cable port, joined to a home network, so one cable to a managed switch carries several networks apart. |
| **DHCP option** | DHCP option (RFC 2132) | Something the address pool tells a device with its address: the gateway, name servers, time servers, a boot server. |
| **kept name** | reverse-DNS (PTR) answer cache, 60 s TTL, 256 entries | The name the home name server gave an address (or that it had none), kept a minute by the devices job so the live page does not ask again every 2 s; asked again sooner when another hardware address answers for that address. |
| **no-pool drop-in** | `dhcp-ignore=tag:<bridge>` in NetworkManager's dnsmasq folder | Tells NetworkManager's dnsmasq not to lend addresses on one bridge, because the pool's own dnsmasq does. |
| **guest Wi-Fi** | second BSS (multiple BSSID), guest SSID | A second network name on the same radio, in the guest bridge, on the air only behind the guest wall. |
| **survey** | site survey, AP scan (`scan ap-force`) | The access point listens to the networks around, only when asked. |
| **transmit power** | tx power, mBm | How loud the radio may send; capped within the channel's legal limit. |
| **busy time** | channel survey: busy / active time (`iw dev <radio> survey dump`, nl80211 GET_SURVEY) | How much of the time the radio listened on a channel the air was in use; read without disturbing anyone. |
| **best channel** | channel planner (co-channel and adjacent-channel interference, DFS, PSD) | The Wi-Fi page's ranking of every channel and width the radio may use, by named weights, for speed, stability or a balance; it recommends, the owner applies. |
| **same channel / overlapping** | co-channel / overlapping BSS | Networks whose main channel is ours take turns with us; networks whose block shares a 20 MHz part (2.4 GHz: channels within 4) talk over us. |
| **block** | bonded channel (HT40, VHT80, VHT160) | The 20 MHz channels a network uses together, with its main (primary) one. |
| **channel map** | spectrum occupancy chart (SVG) | Every network heard drawn as a bar over the frequencies it uses, as tall as it is loud; drawn, not yet on a page. |
| **fast handover** | 802.11r fast BSS transition (FT-PSK) | Moving between access points without the full login. |
| **RADIUS server** | 802.1X authentication server | Checks each person's login with Enterprise security. |
| **login on the cable** | PPPoE (RFC 2516) | The router logs in with the provider's name and password before anything passes; packets are 8 bytes smaller (1492). |
| **provider VLAN** | 802.1Q-tagged WAN | A number the provider wants on every frame; the uplink then runs on `<port>.<id>`. |
| **borrowed hardware address** | MAC clone (`cloned-mac-address`) | The port shows the provider another device's hardware address. |
| **largest packet** | MTU | The biggest packet a link carries: 1500 on Ethernet, 1492 with PPPoE, at least 1280 for IPv6. |
| **phone over USB** | USB tethering (`rndis_host`, `ipheth`) | A phone sharing its internet over USB; it is one more Ethernet port. |
| **public prefix from the uplink** | DHCPv6 prefix delegation (IA_PD) via NM `ipv6.method shared` | The router asks the provider for a block of public IPv6 addresses and hands a piece to the home; its announcements name the router as the only name server. |
| **IPv6 door** | pinhole (RFC 6092 section 2) | New connections from the internet to one device's own IPv6 address and door may come in; nothing is rewritten. |
| **door for chosen senders** | source-restricted port forward (`ip saddr` before `dnat`) | A door that passes knocks from one address or network only; anyone else's knock is not passed on. |
| **counted per sender** | dynamic set with a per-element `limit` or `ct count` (nft(8), "Set statement") | A limit kept for each sender on its own, so one sender over it is slowed and nobody else. |
| **door mark** | `ct mark` bit `PINHOLE_MARK` (`0x08000000`) | The bit door forwarding puts on a connection it lets in, which the gatekeeper accepts. |
| **road mark** | firewall mark (`meta mark`, `ip rule fwmark`) in wick's bits `0x07000000` | A road number 1 to 7 the gatekeeper puts on traffic by its kind; a road rule picks its road map. |
| **roads by port or protocol** | fwmark-based policy routing (pbr, mwan3 rules) | The gatekeeper's list that marks traffic for a road, with an optional kill switch. |
| **rules for traffic passing through** | forward (traffic) rules | Small accept, drop or reject rules on top of the zones, by zone, address or list, protocol and door. |
| **other zones** | named firewall zones by interface | Zones the owner adds (a network's bridge), behaving like home, like guests, or isolated. |
| **isolated zone** | IoT / camera zone (guest-like policy) | A zone for cameras and smart plugs: the internet yes, the other networks no, from the router only an address, names and the ICMP IP needs. |
| **address list** | named set (nftables interval set, LuCI IP Sets) | Addresses and networks by name, typed or downloaded. |
| **downloaded address list** | IP feed (banIP model) | An address list fetched from an HTTPS address the owner names, checked line by line. |
| **lists to turn away** | blocklisted sets, dropped both ways | Lists whose addresses the router never talks to through the uplink. |
| **known address list** | IP reputation feed (Spamhaus DROP, DROPv6) | A well-known list of stolen or criminal networks the gatekeeper can turn away with one switch, downloaded and checked like the owner's own lists, never fetched more often than its keeper allows (`jobs/gatekeeper/known.rs`). |
| **hardening preset** | egress/ingress filtering preset (CIS Controls v8 4.8, 9.2; RFC 7123) | A well-known safety rule kept as data (why, what might break, risk, references, rules) that the owner turns on one by one; each rule counts what it turns away (`jobs/gatekeeper/presets.rs`). |
| **the Shield** | DNS filtering and threat-list overview | The card at the top of the Blocklist page: what is on, what it blocks, what it costs, when the lists were fetched, whether forced DNS runs, and the gatekeeper's lists and presets beside it. |
| **exempt device** | per-device DNS filtering exemption (`dnat` of port 53, `table inet wick_blocklist`) | A device, by hardware address, whose name questions to the router are sent on to a server the owner names, so the blocklist does not apply to it. |
| **counting** (what is turned away) | dnsmasq `log-queries`, read with `journalctl -t dnsmasq` | Counting the questions the blocklist answered today; off by default, because dnsmasq's diary says which device asked for which name. |
| **catalogue** (of lists) | curated blocklist sources | The lists the Blocklist page offers, as data: keeper, address, format, usual size and licence (`jobs/blocklist/catalogue.rs`). |
| **list of your own** | custom adlist | A list the owner adds to the Blocklist by its HTTPS address, read like the catalogue's and blocked exactly; only the owner may add one (`OwnList`, round-4 F-31). |
| **joined lists** | deduplicated blocklist union (wildcard-covered children pruned) | The chosen lists of one kind read as one set before they are counted or written: a name on two lists is one name, and a name under a wildcard parent is left out; the plan and the page say names from the lists, shared, covered by a wildcard and unique (`build::Joined`, `build::Counts`). |
| **blocklist build** | out-of-process list compilation | `wickd blocklist-build`, the plan step that reads the downloaded lists and writes the files dnsmasq reads, in a process of its own, so wickd never holds a list (`jobs/blocklist/build.rs`, round-4 S-1). |
| **turned away lately** | logged drops (kernel `nf_log` lines) | The newest packets the rules turned away, from the journal. |
| **sites kept from one device** | per-device DNS-based blocking (dnsmasq `nftset`) | Sites whose looked-up addresses one device may not reach. |
| **rewriting rule** | static SNAT | A home network's traffic leaves with an outside address the owner names. |
| **one-to-one address** | 1:1 NAT | An outside address that belongs to one home device, both ways. |
| **not known** | unread source (A83) | What a page says instead of a conclusion when it could not read the source (BD-05). |
| **time server** | NTP server (chrony `allow`) | The router answers home devices' time questions; the address pool then tells devices to ask it (DHCP option 42). |
| **wake-up packet** | Wake-on-LAN magic packet | Six bytes `FF` and a device's hardware address sixteen times, sent to the home network so a sleeping computer starts. |
| **snapshot** | counter sample | The connections' byte counters written down once, so a month's traffic can be added up later. |
| **connection table** | conntrack table | The kernel's list of conversations passing the router; full means new ones are refused. |
| **device limit** | per-host policer | A speed cap for one device; what is over is dropped. |
| **priority rule** | DSCP marking rule | A label (voice, video, bulk) on some traffic, which CAKE's classes read. |
| **priority classes** | CAKE tins (`diffserv4`) | The queues CAKE sorts traffic into by its label. |
| **log server** | remote syslog target | Another computer that keeps a copy of every log line. |
| **factory reset** | restore of defaults | Every job's defaults offered as proposals, one plan each; nothing wiped blindly. |
| **live graph** | realtime bandwidth graph | wickd's page that draws each connection's speed and reloads itself. |

## Words added in round 3 (2026-12-01)

| Plain word | Expert term | Meaning |
|---|---|---|
| **first guard** | default-deny boot ruleset | The firewall table the install ships and root loads before the network at every boot; the gatekeeper's kept rules replace it (A102). |
| **spoofing guards** | anti-spoofing and flood protection (invalid-state drop, SYN-flood limit, bogon filter, BCP 38 reverse-path check) | The gatekeeper's card of rules that are always on, not presets: broken packets dropped, floods of new connections from the uplink slowed, addresses that cannot come from the internet turned away, and each network's devices sending only from its own addresses. Its anchor stays `#shields`. |
| **network behind a home device** | downstream routed network: a static route (`proto static`, main table) through an inside interface (RFC 1812; BCP 38 / RFC 3704) | A network reached through a device at home (a lab router), named by a road the owner added on the Road map. Only such a road makes it inside: the gatekeeper lets its sources out and wick's sharing table shares them; any other source from home is still dropped. |
| **fallback guard** | minimal default-deny ruleset | An even smaller table loaded just before the first guard; it stays only when the first guard will not load, so the board is guarded and still reachable over Tailscale (A102). |
| **waits for, never needs** | systemd `After=` + `Wants=` (not `Requires=`) | NetworkManager starts after the first guard has had its go, but starts even if it failed, so nobody is locked out (A102). |
| **secret setting** | credential field | A setting whose name says it holds a password, passphrase, secret, pre-shared or private key or token; its value is never shown, old or new (A107). |
| **the helper's limits** | privileged helper configuration | The root helper's time, size, journal and concurrency limits, set on its own command line, never in `wickd.json` (A104). |
| **reset** | factory reset (erase) | `wickd reset`: removes wick's own stores so the next start is a first start (A112). |
| **a link someone else made** | untrusted symlink (CWE-59) | A link wick will not follow: any link but one root made in a folder only root can change (A105). |
| **owner-only folder** | mode-0600 configuration directory | A folder whose program reads only files its owner alone may read; every file wick writes there is 0600 (A138). |
| **way beside** | handover target | A way the active one may hand the job to; the form shows its own fields, marked "Only for ..." (A115). |
| **not offered here** | handover not available | An installed way the active one cannot hand the job to; the page says why (A114). |
| **routed home network** | LAN bridge with `ipv4.method manual` | The home bridge with its address and nothing of NetworkManager's on top: wick's pool lends, wick's table shares (A118). |
| **parked tunnel** | WireGuard profile kept with `autoconnect=false` | A WireGuard profile kept only for its keys after a handover to Tailscale; its first line says so (A122). |
| **arrival mark** | per-WAN connection mark (`ct mark`, mwan3-style) | The number of the uplink a conversation arrived by, kept with the conversation so its replies leave the same way (A119). |
| **wick's mark bits** | packet-mark mask `0xff000000` | The bits of a packet's mark wick may use, holding its road, door and arrival marks, clear of Tailscale's (A120). |
| **tunnel's own road map** | WireGuard `route-table` with `never-default` | A road map only the tunnel's routes are in, used only by traffic a road rule sends there (A121). |
| **can run here** | way availability (`Way::runs_here`) | A way that is installed but cannot do the job on this machine (no kernel module) is not adopted on a first start while another can (A117). |
| **shared folder** | NetworkManager's `dnsmasq-shared.d` (`--conf-dir`) | The one folder every network NetworkManager shares hands to its dnsmasq: the home's, the guest's and each other network's read every file there (A125). |
| **other network** | additional shared bridge (`wick-net-<name>` on `br-<name>`) | A network the home network job made beside the home one (the guest's, a VLAN network's). |
| **rebinding protection** | DNS rebinding protection (`stop-dns-rebind`) | Drops answers from the internet that point a name at an address inside a home; on by default (A128). |
| **second RADIUS server** | RADIUS failover | Asked when the first does not answer; same port and secret. |
| **accounting** | RADIUS accounting (RFC 2866) | The servers are told who joined, when they left and how much they sent. |
| **hidden (in a layout)** | menu exclusion | A job a layout leaves out of its menu on purpose; its page still opens, and the status page lists it (A132). |
| **On this page** | in-page table of contents | The row of links under a job's title, one per part of the page. |
| **does nothing yet** | inactive rule (dependency not running) | A saved setting that has no effect until something it needs runs: the gatekeeper's rules, and road rules by mark, while its table is not loaded (A135). |
| **layout mistake** | dangling reference | A section, field or word in a layout file that names nothing the job has; listed on the status page and in the log (A132). |
| **pace** | refresh interval | How often the live graphs page reads again (`graphs_reload_seconds`), or paused (A136). |
| **turn it down** | decline (approval workflow) | The owner's no to an agent's waiting plan: dropped, journaled, nothing runs (A137). |
| **drift** | configuration drift | A wick table as it runs differs from its file: a rule added, removed, moved, or changed by hand under its own comment (A140). |

## Networking concepts

| Plain word | Expert term | One line |
|---|---|---|
| **wireless network** | Wi-Fi access point (hostapd, SSID, WPA2/WPA3) | The radio network phones and laptops join. |
| **guest network** | isolated SSID on its own subnet and zone | Visitors get the internet, but not the family's computers or the router's settings. |
| **home network** | LAN, Linux bridge | The private network behind the router; every home device is on it. |
| **uplink** | WAN | The connection from the router to the internet (a cable, or another Wi-Fi). |
| **address pool** | DHCP server, leases | Hands each device a free address when it joins, for a while. |
| **fixed address** | static lease / DHCP reservation | A device always gets the same address. |
| **next-generation addresses** | IPv6: router advertisements, SLAAC, DHCPv6, prefix delegation, ULA | The newer, longer addresses, handed out to each home network and guarded like the old ones. |
| **name lookup** | DNS forwarder/cache (dnsmasq) | Turns names like example.com into addresses, and remembers answers. |
| **blocklist** | DNS sinkhole ad blocking | Names on a list get "no such place", so ads and trackers don't load. |
| **road map** | routing table, routes | For each destination, which way out a packet goes. |
| **road rules** | policy routing (`ip rule`, tables, fwmark) | Pick a different road map by who is sending or what kind of traffic it is. |
| **gatekeeper** | firewall (zones, nftables) | Decides which traffic may come in, go out, or pass through. |
| **zone** | firewall zone | A group of networks treated alike (home, uplink, tunnel). |
| **address sharing** | NAT, masquerade | Many home devices share the uplink's one address. |
| **admin doors** | SSH and wickd's listening ports | The doors where the owner changes the router (TCP 22, and whatever sshd and wickd listen on); never open to the uplink. |
| **door** | TCP/UDP port | A numbered way into a machine. Door forwarding puts up a sign that sends knocks on one door to a home device. |
| **DMZ device** | DMZ host (catch-all DNAT) | The one home device that gets every knock no door takes; it faces the internet unguarded. |
| **hairpin** | NAT loopback (RFC 4787 REQ-9) | Reaching a forwarded door from home by the router's outside address. |
| **double NAT** | NAT behind NAT, carrier-grade NAT (a private RFC 1918 or shared RFC 6598 `100.64.0.0/10` uplink address) | Another router in front shares one internet address: the internet works, but knocks on doors from outside never arrive. |
| **time window** | nftables `meta day` / `meta hour` | The days and the time span an access rule holds: `sun-thu 21:00-07:00`. |
| **guest wall** | guest zone isolation table | The guest network's own table: guests reach DHCP, DNS and the internet, nothing else. |
| **door forwarding** | port forwarding, DNAT, DMZ | A knock on one of the router's doors from outside is passed to one home device. |
| **tunnel** | VPN (WireGuard, Tailscale) | A private, encrypted road between two places over the internet. |
| **traffic shaping** | QoS, SQM, CAKE/fq_codel | Keeps the line from clogging so calls and games stay smooth while big downloads run. |
| **load balancing** | multi-WAN, failover (mwan3) | Spread traffic over several uplinks, and stop using one that fails. |
| **health checks** | ping/TCP/HTTP/DNS probes with up/down rules | Repeated small tests that say whether a link or a service is up. |
| **hosting** | local services, reverse proxy, dynamic DNS | Give a service at home a name and a way to reach it. |
| **devices** | clients: DHCP leases, neighbour table, Wi-Fi stations | Who is connected, how, and how well. |
| **usage** | bandwidth accounting | How much each device or link sent and received. |
| **schedules** | cron, access-restriction times | Do something at set times (Wi-Fi off at night, a device off the internet at bedtime). |
| **access rules** | per-device internet access (MAC/IP rules) | Which devices may use the internet, and when. |
| **diagnostics** | ping, traceroute, DNS lookup | Tools to find out where a connection breaks. |
| **system** | hostname, time/NTP, status, logs, reboot | The router's own housekeeping: its name, the time, how it is feeling, what happened. |
| **software and updates** | OS package updates (apt, signed), missing programs | Which programs have fixes waiting, and installing them, signed, when you say so. An upgrade cannot be undone. |
| **backup** | save, restore | Keep a copy of the settings, take it off the router, and put it back one job at a time. (Wiping is not built.) |
| **admin access** | admin login, listen addresses, HTTPS, SSH, MCP tokens | Only the owner may change the router: a strong password, and a page that answers only at home. |
| **shared dnsmasq folders** | `hostsdir=` and `dhcp-hostsdir=` in NetworkManager's shared dnsmasq (architecture A24) | Two folders, `/etc/wick/dnsmasq/hosts.d` (names) and `/etc/wick/dnsmasq/dhcp-hosts.d` (fixed addresses), turned on once by `/etc/NetworkManager/dnsmasq-shared.d/wick.conf`; each job writes one file there, which dnsmasq re-reads by itself (`programs/dnsmasq.rs`). |
| **local domain** | local DNS zone, `home.arpa` (RFC 8375) | The domain home names live under (`printer.home.arpa`); the router answers it itself and never asks the internet. |
| **rebinding protection** | DNS rebinding protection (dnsmasq `stop-dns-rebind`, `rebind-domain-ok`) | The router drops answers from the internet that point at a home address, so a web page cannot use a name to reach the router or a printer. |
| **sinkhole** | DNS sinkhole (answers `0.0.0.0` and `::`) | How the blocklist blocks: a listed name is answered with "nothing here". |
| **ingress device** | IFB (`wick-ifb`), with an `ingress` qdisc and a `mirred` redirect | Linux can only queue what leaves, so traffic shaping sends what arrives through this device to slow it down there. |
| **network doctor** | connectivity checks (access point, default route, resolver, connectivity check, double NAT) | The diagnostics page's own checks, each explained in plain words. |
| **public name** | dynamic DNS (DDNS) host name | A name on the internet (`myhome.duckdns.org`) that a provider keeps pointing at the home's changing internet address. |
| **dyndns2** | the dyndns2 dynamic DNS update protocol (`/nic/update`, HTTP Basic, return codes) | The one way many public-name providers (No-IP, Dynu, Hurricane Electric) take an update; hosting reads its answers into sentences and stops after one that says stop. |
| **update address** | custom dynamic DNS update URL | The owner's own HTTPS address a public name is updated at, with `{name}` where the name goes; never a secret in it (the token is sent as the password). |
| **security fixes by themselves** | unattended upgrades (unattended-upgrades, `APT::Periodic::Unattended-Upgrade`) | Ubuntu installing security fixes once a day without asking; the Software and updates page shows it and switches it, adopted as found at first start. |
| **address plan** | overlap detection between connected prefixes (standard N-04) | Which address blocks the router already uses; every job asks it before it claims another (`packages/router/src/address_plan.rs`). |
| **internet check** | connectivity and captive-portal probe (HTTP 204) | One request through one uplink that tells "works", "a sign-in page is in the way" or "no answer". Off until the owner turns it on. |
| **sign-in page** | captive portal (RFC 8952, 8910, 8908) | A page a hotel or café puts in front of the internet until someone accepts it. |
| **make before break** | failover ordering | A second uplink carries the internet while the first is changed, so nothing drops. |
| **cost** | route metric | Between two roads to the same place, the cheaper one is used. |
| **shared road** | weighted multipath (ECMP) default route, per-flow hash | One road over several uplinks; each new conversation goes one way, by weight, and stays there. |
| **rule number** | `ip rule` priority | Road rules are read in number order; wick's use only their own range (10000 to 19999). |
| **else block** | kill switch (`unreachable` rule after a lookup) | A road rule's "stop it" when its road map has no road, so traffic never slips out another way. |
| **local prefix** | ULA, unique local IPv6 prefix (RFC 4193) | The home's private IPv6 street name: `fd` and 40 random bits, made once and kept. |
| **router announcement** | router advertisement (RFC 4861) | The router telling a network its IPv6 prefix, so devices make their own addresses (SLAAC). |
| **other end** | peer (WireGuard) | One device at the far end of a tunnel, with its public key and the addresses it may use. |
| **full tunnel** | AllowedIPs `0.0.0.0/0` / `::/0`, or an exit node | A tunnel that carries all the router's internet traffic; it needs its own switch. |
| **exit node** | Tailscale exit node | Another Tailscale device the router's whole internet goes out through. |

## Words added by the networking course (`docs/learn/`, 2026-12-01)

The basic networking words the course for young learners uses, each explained in the lesson named in the last column (`docs/learn/NN-*.md`).

| Plain word | Expert term | Meaning | Lesson |
|---|---|---|---|
| **device** | host | Anything that sends or receives messages on a network: a phone, a laptop, a printer, the router itself. | 1 |
| **link** | link (physical or radio) | A road between devices: a cable, or radio waves. | 1 |
| **network** | network | Devices joined by links, all able to send messages to each other. | 1 |
| **router** | router (RFC 1812) | The box that passes messages from one network to another; at home, the edge between the home network and the uplink. | 1 |
| **protocol** | protocol | The agreed rules for how messages look and what each part means (Wi-Fi, IP, DNS, DHCP). | 1 |
| **internet** | the Internet | A network of networks, joined by routers. | 1 |
| **bit** | binary digit | One 0 or 1. | 2 |
| **byte** | octet | Eight bits: a number from 0 to 255. | 2 |
| **hex** | hexadecimal | Writing numbers with 16 digits, 0 to 9 and a to f; one byte is two hex digits (`ff` is 255). | 2 |
| **packet** | IP packet | One piece of a message, with its own label (header) in front of the piece itself (payload). | 2 |
| **header** | header | The label at the front of a packet: where it goes, where it came from, how long it is. | 2 |
| **frame** | Ethernet or 802.11 frame | The envelope one link carries a packet in, with the hardware addresses of the two ends of that link. | 2 |
| **port (on the box)** | network interface, Ethernet port | Where one cable plugs in; Linux names each one (`end0`, `wlp3s0`). Not the same as a door (a TCP or UDP port number). | 3 |
| **switch** | Ethernet switch, learning bridge | A box with many ports that passes each frame only to the port its receiver is behind. | 3 |
| **bridge** | Linux bridge | A switch made of software inside the router; the home network's is `br-wick`, and the router's own address lives on it. | 3 |
| **spanning tree** | STP (IEEE 802.1D, in 802.1Q) | Switches off one path when cables make a loop; a port then waits about 30 s before it carries anything. | 3 |
| **VLAN** | 802.1Q VLAN tag | A four-byte label with a number from 1 to 4094 on every frame of one network, so one cable carries several networks apart. | 3 |
| **frequency** | frequency (Hz) | How many times a radio wave waves each second; Wi-Fi uses 2.4 GHz and 5 GHz. | 4 |
| **channel** | 802.11 channel | A numbered slice of a band; its centre is 2407 + 5 x n MHz on 2.4 GHz and 5000 + 5 x n MHz on 5 GHz. | 4 |
| **channel overlap** | adjacent-channel interference | 2.4 GHz channels are 5 MHz apart but 20 MHz wide, so only 1, 6 and 11 never touch. | 4 |
| **channel width** | 20, 40 or 80 MHz (HT40, VHT80) | How wide a slice a network uses: wider carries more at once but meets more neighbours. | 4 |
| **network name** | SSID | The name a Wi-Fi network calls out, 1 to 32 bytes. | 4 |
| **name call** | beacon | The Wi-Fi network's regular announcement of its name, every 100 time units of 1.024 ms unless changed. | 4 |
| **signal strength** | received signal strength (RSSI), dBm | How loud a radio sounds when it arrives; closer to zero is stronger (wick: strong from -60, weak below -70). | 4 |
| **dBm** | decibels relative to 1 mW | 0 dBm is 1 mW and every 10 dBm more is ten times as much (20 dBm is 100 mW). | 4 |
| **noise** | noise floor | The hiss of everything else in the air, often around -90 dBm or lower; wick does not read it yet. | 4 |
| **signal-to-noise ratio** | SNR (dB) | The gap between signal and noise; the bigger, the faster and steadier the link. | 4 |
| **Wi-Fi lock** | WPA2-PSK, WPA3-SAE | How joining a Wi-Fi is protected; WPA3 makes a recorded join useless for guessing the password. | 4 |
| **hardware address** | MAC address | A device's six-byte name on a link; when the second-lowest bit of the first byte is set, the device made it up (a private address). | 5 |
| **IP address** | IPv4 address | A device's 32-bit house number on a network, written as four numbers from 0 to 255 (`10.77.0.203`). | 5 |
| **subnet** | prefix, CIDR | A block of addresses sharing their first bits, written with a slash: `10.77.0.0/24`. | 5 |
| **mask** | subnet mask | The same as the slash, written as an address: /24 is `255.255.255.0`. | 5 |
| **network address** | network address | A subnet's first address: the street itself, never a device. | 5 |
| **broadcast address** | directed broadcast | A subnet's last address: everyone on the street (`10.77.0.255`), never one device. | 5 |
| **private address** | RFC 1918 address | An address from `10.0.0.0/8`, `172.16.0.0/12` or `192.168.0.0/16`, used inside homes and never on the internet. | 5 |
| **lease** | DHCP lease | An address lent to a device for a time; renewed at half the lease, from any server at seven eighths. | 6 |
| **DHCP client** | DHCP client | A device (or the router, on its uplink) that asks for an address. | 6 |
| **cache** | DNS cache, TTL | The router's memory of answers, each kept for its time to live. | 7 |
| **DNSSEC** | DNS Security Extensions (RFC 4033) | Signatures on answers that chain up to the root's trust anchor, so a forged answer is refused. | 7 |
| **DNS over TLS** | DoT (RFC 7858) | Name questions sent encrypted on TCP port 853. | 7 |
| **DNS over HTTPS** | DoH (RFC 8484) | Name questions hidden in ordinary web traffic on port 443; designed in wick, not built. | 7 |
| **longest-prefix match** | longest-prefix match | The most exact road that fits a packet wins: a /24 before a /22 before the default. | 8 |
| **default route** | default route (0.0.0.0/0, ::/0) | The road to everywhere else, usually out to the internet. | 8 |
| **packet-size fix** | TCP MSS clamping | New TCP conversations are told the largest piece the route carries, so pages do not stall behind a smaller uplink. | 9 |
| **carrier-grade NAT** | CGN (RFC 6888), shared address space `100.64.0.0/10` (RFC 6598) | The internet company shares one address among many homes; doors from outside cannot reach them. | 9 |
| **in and through** | input and forward hooks | Traffic for the router itself (in), and traffic it passes between connections (through). | 10 |
| **default deny** | drop policy | Whatever no rule accepts is dropped. | 10 |
| **conversation state** | conntrack state (new, established, related, invalid) | How the gatekeeper remembers: replies pass because they belong to a conversation already allowed. | 10 |
| **link-local address** | `fe80::/10` (IPv6), `169.254.0.0/16` (IPv4) | An address used only on one link, never routed. | 11 |
| **router lifetime 0** | RA router lifetime 0 | A router announcement that says "do not use me as the road to the internet". | 11 |
| **split tunnel** | split tunnel | A tunnel that carries only the listed ranges. | 12 |
| **allowed addresses** | WireGuard AllowedIPs (cryptokey routing) | Where the router sends traffic for a tunnel's other end, and the only sender addresses it accepts from it. | 12 |
| **kill switch** | kill switch | Traffic meant for a tunnel stops when the tunnel is down instead of leaving the normal way (the road rules' else block). | 12 |
| **failover** | failover | One uplink carries everything; the next cheapest takes over when it goes. | 13 |
| **conversation** | flow | All the packets of one exchange; it stays on one uplink, never split packet by packet. | 13 |
| **speed** | bandwidth, throughput (bit/s) | How many bits pass each second. | 14 |
| **delay** | latency (ms) | How long one packet takes to arrive; calls and games need it small. | 14 |
| **waiting line** | queue, buffer, qdisc | Where packets wait their turn to leave. | 14 |
| **bufferbloat** | bufferbloat | A waiting line so long that delay soars whenever the line is busy. | 14 |
| **fair queueing** | FQ-CoDel, CAKE, active queue management | One short queue per conversation, served in turn; packets that waited too long are dropped or marked. | 14 |
| **line overhead** | link-layer overhead | Bytes a line adds to every packet (38 on Ethernet as CAKE is told); a shaper must count them. | 14 |
| **allow list** | allowlist | Names the blocklist never blocks, with every name under them. | 15 |
| **scrambled copy** | password hash (Argon2id) | How the admin password is kept: a copy that cannot be turned back into the password. | 16 |
| **interface counters** | rx and tx bytes (stats64) | Each connection's byte meter, which starts again at zero when the router starts. | 17 |
| **keep window** | rollback timeout (`keep_window_seconds`) | The time after Apply to press Keep (90 s unless changed, 30 to 600); without Keep everything is undone. | 18 |

## Words added by the drop-in plan (2026-12-01)

| Plain word | Expert term | Meaning |
|---|---|---|
| **drop-in** | drop-in replacement firmware | wick flashed onto a router that ran DD-WRT, keeping its jobs and the owner's settings; only the hardware layer changes per model (A146, `docs/dropin/dd-wrt.md`). |
| **flashing** | firmware flashing | Writing a whole firmware image into the router's own flash memory, through its upgrade page or its bootloader's recovery (TFTP). |
| **hardware layer** | board support: kernel, device tree, flash layout, switch, radio calibration, image format, recovery | What changes per router model under the jobs and ways. |
| **nvram** | DD-WRT nvram (name=value store) | Where DD-WRT keeps every setting as `name=value`; `nvram show` prints them, Administration › Backup saves them as `nvrambak.bin`. |
| **settings from DD-WRT** | settings import | DD-WRT's nvram read into each job's form and shown as one plan per job, never applied unseen (`/import/dd-wrt`, the MCP tool `import_dd_wrt`, `packages/router/src/dropin/`). |
| **left out** | not imported, with a reason | A DD-WRT setting that did not come across, listed by name with why; its value is never shown. |

## Words added by the monitor (A148, 2026-12-01)

| Word | Meaning |
|---|---|
| **history** (ring buffer) | The last readings of one number, each with its time, at most as many as it was made with; the oldest is dropped when it is full. 24 bytes a reading (`core::history::History`). |
| **p50, p95, p99** (percentiles, nearest rank) | The usual value (half the readings are at or below it), the value 1 in 20 readings reach or pass, and 1 in 100: the bad moments. Read only with `core::history` (`Summary::of`, `percentile`). On pages: "usually 12 ms; 1 in 100 takes 380 ms or more". |
| **the monitor** | The health checks' running tally in wickd's memory: verdicts, every answer time for the last hour, each minute's p99 for the last day, the watched numbers and the drops (`health_checks::Monitor`). It only watches (O19). |
| **drop** (outage, slowdown, speed drop) | A stretch when the network was worse, with a start and an end: an **outage** (a check was down), a **slowdown** (most of the last few minutes' p99s well above usual, or more tests lost than "Lossy when tests lost": see **lost lately**), a **speed drop** (the uplink's Wi-Fi signal or link rate well below usual; never traffic). Journaled and drawn on the Status page's timeline (`health_checks::drops`). |
| **usual value** (baseline) | The middle (p50) of what was read before the last few minutes, over the day the monitor keeps; nothing is judged before "Learn what is usual for". |
| **watched number** | A job's number the drop rules read (`drops::WATCHED`: the uplink's `uplink_signal` and `uplink_rate`), taken from the job's own look every "Read the watched numbers every". |
| **lost lately** (round-trip packet loss, RFC 2681, RFC 7680) | The share of a check's tests that got no good answer over the last "A drop lasts at least" minutes, counted on the tests it sends anyway (`drops::Loss`). Over "Lossy when tests lost" (10 %, and at least 2 tests) while the check is up, it is a **slowdown** too: its words say how many tests were lost, how slow the answers were, or both, so a lossy link cannot hide a slow one (NET-3). |
| **jitter** (IP packet delay variation, RFC 3393, RFC 5481) | How much one answer time differs from the one before, on average: the mean of the change between neighbouring tests that both got an answer, over the hour kept (`drops::jitter`). A call feels it more than a slow but steady answer. Read from the answer times already kept: no test and no memory of its own (NET-17). |
| **HTTPS check** (HTTPS probe, TLS certificate verification, RFC 8446, RFC 6125) | A web check over HTTPS (`<name> https <address>:<port> <host> [<path>] [expect <status>]`), asked of curl because the build carries no TLS library. It passes by the web check's rule (A166), and only when the server shows a certificate for the line's host that the system's certificates vouch for. The address is pinned (`--resolve`); no cookie, password, header, body or curl settings file is sent or read (F-53). |
| **link rate** (PHY rate, `rx bitrate`) | The speed two radios agreed to talk at, from `iw dev <if> link`; not how much traffic flows. The uplink's number `uplink_rate`. |
| **auto check** | One fixed list of read-only checks of the whole router (road out, next router, names, internet, uplink signal and rate, addresses lent, Wi-Fi, wickd itself), started by the monitor on a drop, by the owner's button, by `wickd check` and by the MCP tool `check`. Changes nothing (`wick_router::monitoring`, `server/src/auto_check.rs`). |
| **picture** (server-drawn SVG) | A drawing wickd makes itself with no script, coloured by theme classes: a history with its p50/p95/p99 beside it, or the drops timeline. A page leaves an anchor (`picture-...`) and the server draws after it (`server/src/pictures.rs`, `monitor::with_pictures`). |

## Words added by the board member (2026-12-01)

| Word | Expert term | Meaning |
|---|---|---|
| **this board** | hardware inventory (the `board` job) | The router's identity card and parts list: its name, Wi-Fi radios and antennas, cable ports, lights and heat sensors (`/c/board`; read by `packages/router/src/board/`, which any job may use). |
| **board facts** | `board::Board` | What wick knows about the machine it runs on; each part that could not be read carries the reason, never an empty list. |
| **known board** | board profile (`board/profiles.rs`) | A board in wick's short table, found by its device tree name, with the facts no chip reports (the antenna, the port's top speed) and the papers they came from. |
| **device tree** | flattened device tree, `/proc/device-tree` (`model`, `compatible`) | The description an ARM board hands to Linux at start: its model in words and its short names, most exact first. |
| **short names** | device tree `compatible` | `raspberrypi,4-model-b`, then the chip (`brcm,bcm2711`): what wick matches known boards by. |
| **antenna mask** | `Available Antennas` / `Configured Antennas` (nl80211) | A radio's antennas as bits, one per antenna (`0x3` is two), as `iw phy` prints them; some drivers (brcmfmac) report none. |
| **antenna choice** | `dtparam=ant1` / `ant2` / `noant` in `config.txt` | Which antenna a Compute Module uses, chosen when it starts; wick reads it, never writes it. |
| **heat sensor** | thermal zone (`/sys/class/thermal/thermal_zone*`) | A sensor that says how warm a part of the board is, in thousandths of a degree Celsius. |
| **little light** | LED class device (`/sys/class/leds`) | A board's small lamp (power, activity), with what makes it light up (its trigger). |
| **temperature** (a reading) | `Reading::MilliCelsius` | A number's unit when it is a temperature: thousandths of a degree Celsius, as Linux counts, shown as "48.3 °C". |

## Words of the engineer's manual (`docs/engineering/`, 2026-12-01)

The Rust words `docs/engineering/ownership.md` is built on, and two of MCP's.

| Word | Expert term | Meaning |
|---|---|---|
| **owner** (of a value) | ownership (Rust) | The one variable or field that holds a value; when the owner goes away, the value is dropped. Every value has exactly one owner at a time. Not the router's owner, the person. |
| **borrow** | reference, `&T` / `&mut T` | Using a value without owning it. Many may read at once (`&T`), or one may change it (`&mut T`), never both; the compiler checks this. |
| **move** | move semantics | Handing a value to a new owner; the old name may not use it any more. Nothing is copied. |
| **drop** | `Drop`, end of scope | What happens when a value's owner goes away: its memory is given back, and a lock or file it held is released. |
| **temporary** | temporary value | A value made in the middle of an expression with no name; it is dropped at the end of the statement, so a borrow of it may not outlive that line. |
| **lifetime** | lifetime (`'a`) | How long a borrow may be used: never longer than its owner lives. The compiler proves it before the program runs. |
| **shared owner** | `Arc<T>` (atomically reference counted) | A value with several owners, across threads; it is dropped when the last one goes. |
| **lock** | `Mutex<T>` (mutual exclusion) | A value only one thread may use at a time; the others wait. wickd keeps its lifecycle behind one. |
| **monomorphised** | monomorphisation | Generic code (`Concept` over each job's own types) copied by the compiler once per type it is used with, so each copy runs at full speed. |
| **scope** (of an agent token) | authorization scope | What an MCP token may call: `read`, `plan` or `apply` (the **MCP** row lists the tools of each). |
| **autonomy** | `mcp_autonomy` | Which plans an agent may apply without the owner: `low` (low-impact only, the default) or `none`. |

## Words added by the documents builder (wave 1, 2026-12-01)

Rows the ux, compare and web members proposed (board K-8), and words the docs use now.

| Word | Expert term | Meaning |
|---|---|---|
| **the air** (of a page) | backdrop | The lit background every page floats over, in wick's own look. |
| **glass** | material, `backdrop-filter` | A see-through layer that blurs what is behind it. |
| **lens** | selected state indicator | The raised pill that marks what is chosen. |
| **style hook** | CSS custom property | A named style a skin may change (`--bar-filter`). Not a firewall hook. |
| **hook** (firewall) | netfilter hook (`prerouting`, `input`, `forward`, `output`, `postrouting`) | A moment in a packet's trip through the router where a chain of rules runs. |
| **program start** | process spawn (fork/exec or `posix_spawn`, then wait) | Running one program for one look or command. What A144 weighs a library call against. |
| **revision build** | a DD-WRT beta named by its Subversion revision (r66850) | How DD-WRT publishes firmware; it has no newer "stable" release than 2008. |
| **head-to-head** | same-machine benchmark | wick and another firmware run on the same machine shape with the same workload (`docs/comparison/dd-wrt.md` 6). |
| **answer time** | server-side latency | From a request reaching wickd to its answer ready; the network's time is not in it. Shown as **p50, p95, p99**. |
| **a bug caught** | panic caught (unwound) | A page's bug answered with 500 while wickd goes on (`catch_unwind`). |
| **slow client** | Slowloris | A sender of a request one byte at a time, cut off at `request_timeout_seconds`. |
| **answer not taken** | write timeout, slow reader | An answer the asker stops reading. wickd closes that connection `answer_send_seconds` after the answer was ready, so a slow reader cannot hold a worker (`steady.rs`, `Sent`). |
| **waiting before wickd turns to a request** | event-loop lag | How late a worker turns to its work, sampled every second (`steady::watch_worker`). A request that arrives then waits that long before its answer time starts, so the Status page shows it beside the answer times. |
| **soak** | soak test | Hours of steady load, watching memory for growth. |
| **kept for a year** | `Cache-Control: immutable` | A static file at a versioned address, never asked for again (`server/src/steady.rs`). |
| **default** (of a setting) | default value | The value in a fresh settings file, the same on every machine. The concept index's Default column (`docs/manual/00-how-to-read.md`). |
| **first start** | adoption | wickd's first start with no settings file: each job looks at the machine and adopts the way that runs, with its settings, which may differ from the defaults. |
| **drop-in file** | drop-in (configuration fragment) | A small extra settings file put in a folder a program reads (`/etc/NetworkManager/dnsmasq-shared.d`), so nobody edits the program's main file. Not a **drop-in** router. |
| **shared mode** | NetworkManager `ipv4.method shared` | NetworkManager lends addresses on a network and shares the uplink's address with it, with its own firewall table (`nm-shared-<bridge>`). |
| **flashing** | writing firmware | Replacing the software a router starts from with another, through its upgrade page or its recovery (`docs/learn/flashing.md`). |

## Words added by the door builder (wave 1, 2026-12-01)

| Word | Expert term | Meaning |
|---|---|---|
| **who is at home** | personal data (D-10) | The device list and each device's usage. An agent's token sees them only when the owner said so as it was made (`people_tokens` in `wickd.json`); each such read is journaled. |
| **talk, door, change** (a journal line's kind) | log severity classes | What a journal line records: talk (an agent looked, a plan was proposed, a check ran), the door (logins, wrong passwords, tokens), a change (apply, step, keep, undo). When the journal is full, talk is only counted, the door uses half a file more, changes a whole file more (`journal::Kind`). |
| **token proof** | keyed hash (BLAKE2b MAC) of a verified secret | What wickd keeps after a token's first right call, so the next one needs no Argon2 run; useless to anyone who reads it, gone when the token is revoked. |
| **auto check spacing** | rate limit (debounce) | `auto_check_spacing_seconds`: a check asked for this soon after the last one answers with its report; nothing runs again. |

## Words added by the wifi builder (wave 1, 2026-12-01)

| Word | Expert term | Meaning |
|---|---|---|
| **country** (the Wi-Fi's) | regulatory domain, ISO 3166-1 alpha-2 (`country_code`) | The country whose radio rules apply where the router stands: which channels, how loud, where to listen for radar and for how long. wick keeps no list: the radio reports them for the country it follows (`iw phy`, `iw reg get`). |
| **radar wait** | DFS channel availability check (CAC) | How long a radio listens on a radar channel before it may send: at least 60 s, ten minutes on some channels in some countries; `iw phy` prints it as "DFS CAC time" where it can. |
| **self-managed radio** | self-managed regulatory (`iw reg get`: `phy#0 (self-managed)`) | A radio whose own firmware or driver decides its country; a country asked from outside may not change it. |
| **the usual three** (2.4 GHz) | non-overlapping channels 1, 6, 11 | The only three 2.4 GHz channels that do not overlap each other; the planner ranks only these, and a setting on another channel is warned about. |
| **WPA3 on this radio** | SAE in hostapd (`NL80211_FEATURE_SAE`) or in firmware (`SAE_OFFLOAD_AP`) | Whether the radio lets WPA3's handshake run, read from `iw phy`; "not known" when iw does not list the radio's extended features. |
| **join code** | Wi-Fi QR code (`WIFI:T:WPA;S:...;P:...;;`) | A square code a phone's camera reads to join the Wi-Fi; it holds the password, so wickd draws it only in the logged-in owner's page, never in a plan, the journal or an agent's answer. |
| **channel map** | spectrum occupancy chart | The networks around drawn over the band's frequencies, each as tall as it is loud, with this network's block and the planner's best marked. |
| **chosen at start** (the channel) | automatic channel selection, hostapd ACS (`channel=acs_survey`, `acs_exclude_dfs=1`) | The radio listens to every channel without radar each time it starts and sends on the quietest; the page shows the one it chose. |
| **transition disable** (join code) | WPA3 Wi-Fi URI `R:` field | `R:1` in a WPA3-only network's join code: a phone joins with WPA3 and never falls back to WPA2 for that name. |

## Words added by the install builder (wave 1, 2026-12-01)

| Word | Expert term | Meaning |
|---|---|---|
| **install** (`wickd install`) | idempotent installer (plan, then apply) | Puts wick on a Linux machine with systemd in one step: the account, the folders, the program, the first guard's files, NetworkManager's drop-in and the five units, enabled and started (`server/src/install.rs`). Alone it shows the plan and changes nothing; `--apply`, as root, takes the steps. Run again, it skips what is already true; with a newer binary it is the **upgrade**. |
| **held** (an install step) | skipped by policy | A step install leaves out on purpose and says why: the first guard and its drop-in on a machine with no `br-wick` (they would cut off SSH), or with no `nft`. `wickd install --apply --first-guard-on` turns the first on all the same, and `--first-guard-off` holds it again; a held guard is not loaded at boot by anything. |
| **held** (the first guard) | boot firewall disabled at the init system | Nothing starts the first guard at boot: neither its unit's link (`sysinit.target.wants/wick-first-guard.service`) nor NetworkManager's drop-in is there, so `wickd apply-kept` does not load it either and its journal says so. Root's state only. `wickd install --apply --first-guard-on` ends it, `--first-guard-off` begins it; holding unloads nothing already loaded but a first guard that runs, which `--first-guard-off` takes out. |
| **uninstall** (`wickd uninstall`) | idempotent uninstaller (plan, then apply) | Takes wick off a machine again: install backwards (`server/src/install/uninstall.rs`). Keeps wick's settings, journal, backups and root's record unless `--erase` and the typed word `erase`; what runs in the kernel stays until the next boot. |

## Words added by the state view's first story (ST-1, 2026-12-01)

| Word | Expert term | Meaning |
|---|---|---|
| **the state** | runtime state, persistent state, kernel and daemon state | Everything wick keeps or reads to do its work: what wickd holds in memory, what it keeps on disk, and what the machine holds that wick reads or changes (`wick_core::state::Held`). |
| **table** (of the state) | a collection; a kernel table; a file of records | One kind of thing wick keeps many of, with one meaning per row, declared once as data by the part that owns it: its plain and expert names, what a row is, its columns, its cap, and the steps that write and read it (`wick_core::state::Table`). |
| **state view** | introspection endpoint | The page `/state`, `GET /api/state` and the agent tool `state` (being built: stories ST-6 to ST-8), all drawn by one renderer from the tables' declarations (`wick_core::state::list` and `table`). They read and never change; they name no table themselves. |
| **cap** (of a table) | limit, bound, quota | The named number that bounds a table: a parameter, a named constant, or the machine's own (`wick_core::state::Cap`). |
| **open, personal, secret** | data classification | How a column's values may be shown, said by each column with no default: to anyone who may read the state; to the owner only, because it says something about a person or a device; to nobody, on any door, where the owner reads "kept secret" (`wick_core::state::Shown`). |
| **counted** (a table) | cardinality and size report | What the part that owns a table says about it, under its own lock: rows now, bytes now, bytes at its cap; the state view's list is drawn from these numbers alone (`wick_core::state::Counted`). |
| **comes after** (an imported part) | ordered import, dependency | A part of an import that was read against another job's imported value (the address pool against the old router's home network) waits while that job's plan would change something, and is proposed when the file is brought again after that plan is kept (`dropin::After`, `JobImport::fit_after`). A setting that **changes on its own** (the Wi-Fi's country) is proposed alone first, and the rest of its job waits the same way (`Setting::on_its_own`). |
| **uci text** | `uci export`, `/etc/config` | OpenWrt's settings as text: `package`, `config <kind> <name>`, `option` and `list` lines, the words the OpenWrt importer reads (`dropin::uci`). |

## Words added by the documents builder (third round, 2026-12-01)

| Word | Expert term | Meaning |
|---|---|---|
| **lab mark** | doc test annotation | The hidden line `<!-- lab: job \| setting=value -->` at the end of a lab step: a test builds that job on the pretend router, types the values, and looks for each quoted phrase of the step in the job's page and plan. A step that tries two things has two marks (K-39). |
| **what the machine said** | shared read cache, one entry per question | The answers wickd keeps once per question, with when each was read and which jobs asked it, so twenty jobs that ask for the addresses read them once (`Said`, `server/src/lifecycle/said.rs`). Held under `answers_kept_most_kib`, let go by the tick, forgotten after any change. |

## Words added by the small security builder (b5-small, 2026-12-01)

| Word | Expert term | Meaning |
|---|---|---|
| **masked** (a unit) | systemd unit masking (`systemctl mask`, a link to `/dev/null`) | The owner's plain word that systemd never start a unit. `wickd install` leaves a mask as it is, says "masked by you: left as it is", and holds that unit: no write, enable, start or restart. Only `--first-guard-on` takes the first guard's mask away, first. |
| **pin** (a fetch) | resolve-check-pin (curl `--resolve host:port:address`) | The address a site's name had when the router looked, checked to be on the internet and not near the router, then given to curl, so the fetch goes there and nowhere else however the name answers later. A list of your own and the public name's update are pinned (`programs/fetch_pin.rs`). |

## Words added by the state view's page (ST-2, ST-5, ST-6, 2026-12-01)

| Word | Expert term | Meaning here |
|---|---|---|
| **machine table** | kernel or daemon table, read on demand | A table of the state the machine holds and wick only reads (the road map, the firewall, the devices on the Wi-Fi), declared beside the program's reader with the read a way must declare to ask it (`wick_router::programs::TABLES`). The state view asks its one question only when its page is opened, as an active way that declared it. |
| **written files** | managed configuration files | The files the ways declare they may write for the programs wick drives (dnsmasq's, hostapd's, NetworkManager's), one row a way and file on `/state/written-files`; their text is never shown. |

## Words added with the decisions of round 5 (the architect, 2026-12-01)

| Word | Expert term | Meaning |
|---|---|---|
| **talk share** | a bounded file of its own for lines that record no change (`journal.log.talk`) | Where the journal's lines about looking and asking go while the journal is full: a file of its own, never larger than one journal file, its newest lines kept, shown among the journal's lines by their time. A flood of such lines pushes out only older ones of their kind; logins and changes keep their own room (architecture A192). |
