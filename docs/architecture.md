# How wick-router runs

wick-router is router software in Rust: the job DD-WRT and OpenWrt do, written so a
person can read the code like a book. This page follows one run of the program from
start to finish, names every part, and says which choices are **Decided** (with
where the decision came from) and which are still **Open**.

Words in **bold** are defined in [`GLOSSARY.md`](../GLOSSARY.md). The same flow, stage
by stage with the function and file for each, is in [`lifecycle.md`](lifecycle.md)
and on the program's own `/lifecycle` page.

## The one idea

A router does a few dozen jobs: hand out addresses, look up names, forward doors,
keep strangers out, share one internet connection. Each is a **job**: one issue it
solves for people. A job can be done in more than one **way**: the Wi-Fi can be run
by hostapd or by NetworkManager's hotspot. The job is written once (settings, checks,
page, guide); each way supplies only what differs (what it needs installed, what it
reads and changes, how it looks, its plan), and keeps whatever only it needs (its own
settings and facts) in its own types, so the job never names a way. The server holds
each job with its ways, settings and latest look in a **concept** (`Concept`).

Every job, done any way, goes through the same **lifecycle**:

```
 look ──> choose ──> check ──> plan ──> apply ──> keep
  ^                                       │
  │                                       └──(no keep in time)──> undo
  └──────────────────── look again ───────────────────────────────────┘
```

1. **Look**: read what the machine is doing right now (the **seen** state), through
   the active way, asking only what that way declared.
2. **Choose**: the owner (on a page, or through MCP) changes the **settings**. Every
   typed value is checked for shape (known field, bounded length, right kind) before
   the job sees it.
3. **Check**: the job and the way list **problems** in plain words ("the address
   pool is outside the home network"). A plan with problems cannot be applied.
4. **Plan**: the way compares settings with what it saw and writes a **plan**: a list
   of **steps**. Each step has one plain sentence, the exact commands it will run, the
   commands that undo it, what the owner will notice, and its **impact** (low or
   high), which core works out from the way's declaration: every command a way may
   run is rated there. Nothing runs that is not in the plan, and nothing is in a plan
   that the way did not declare.
5. **Apply**: the steps run, in order, through the **machine**.
6. **Keep**: the owner has the keep window (90 seconds by default, a **parameter**)
   to press "Keep". If they
   don't (because the change cut them off, or they changed their mind), every applied
   step is undone in reverse order. This is the same safety net OpenWrt's web UI uses.

Because every job is the same shape, every screen is just a **layout**: a menu that
arranges job pages. A DD-WRT-style tab bar and an OpenWrt-style side menu are two
layout files over the same pages.

## Parts

```
core/              wick-core     The shapes and the rules every job follows: the Job and Way traits
                                 (job.rs), declarations, allowances and rated changes (reach),
                                 fields and parameters, Plan/Step/Command/Problem and impact, the
                                 stages and the apply-keep-undo rules (keep), the health up/down
                                 rule, the view tree (Node) and theme tokens, the shared screens.
                                 Plain Rust, no input or output. Depends on serde only.
packages/router/   wick-router   The router package. jobs/: one folder per job, the job in
                                 mod.rs and one file per way. concept.rs: Concept, a job held with
                                 its ways (each with its own settings and facts), settings and
                                 latest look (the one door the server uses).
                                 registry.rs: the closed list of 27 jobs, all built.
                                 machine.rs with linux.rs and simulated.rs: the machine seam and its
                                 two adapters. applier.rs: runs plans, keeps file copies and the
                                 pending-apply record, undoes. journal.rs. programs/: one reader
                                 per program (ip, iw, nmcli, hostapd_cli, dnsmasq, nft, ss, tc,
                                 iputils, systemctl, timedatectl, date...), each holding the
                                 allowance, the question and the parser. The shared checked words:
                                 net.rs (interface and domain names, MACs, door numbers),
                                 address_plan.rs (address blocks, the one overlap check, private
                                 and shared ranges), clock.rs (days and times), firewall.rs
                                 (nftables words). probe.rs: the machine's own TCP, HTTP and DNS
                                 probes. layout.rs and layouts/*.json. fixtures/: outputs
                                 recorded on the board. Depends on serde, serde_json and
                                 x25519-dalek (A27).
server/            wickd         The program that runs. guard.rs: Host, Origin, login, token,
                                 headers, sessions, CSRF, and how often (connection slots, login
                                 and token limits). pages.rs, api.rs, mcp.rs: the three ways in.
                                 lifecycle.rs: the one place all three go through (mode, plan ids,
                                 impact and approval, the agent's rules, keep timer, saving
                                 settings, recovery). places.rs: where each stage happens, for the
                                 lifecycle page and docs/lifecycle.md. html.rs and text.rs: the
                                 two renderers of the view tree. account.rs: the owner's
                                 password, tokens and logins. health.rs and schedule.rs: the
                                 health tick and the timetable runner. boot.rs: `wickd
                                 apply-kept`, once at boot (A29). config.rs, cli.rs, listen.rs,
                                 secrets.rs. systemd/: the two units. Adds actix-web, argon2,
                                 blake2 and subtle.
docs/manual/                     The networking manual: one chapter per job, built into the program.
docs/research/                   Sources behind the manual and the parity list.
docs/parity.md                   Every DD-WRT and OpenWrt menu item, mapped to our job pages.
docs/standard.md                 The written standard independent judges score the work against.
```

A **package** is a group of jobs that one server can host. The router is the first
package. Later packages (a media server, a home-automation hub) plug into the same
server and the same layouts without touching core.

## One run, step by step

### 1. Start

`wickd --settings /etc/wick --listen 10.77.0.1:8088` (on a laptop:
`cargo run -p wickd -- --machine simulated --dev --listen 127.0.0.1:8199`).

- Reads `wickd.json` from the settings folder: listen addresses, **mode**
  (`observe` or `apply`), extra host names, the admin password's hash, the MCP
  token's hash with its scope and autonomy, the privilege prefix, the state folder,
  the starting layout, and the server **parameters**. An unknown key is an error. If
  other users could read the file, wickd refuses to start.
- Checks that the state folder (journal, undo record) is writable: apply mode
  refuses to start without it; observe mode says so and starts.
- **Refuses to listen** on any address that is not loopback (127.0.0.0/8, ::1), a
  private address (RFC 1918) on one of the home network's interfaces
  (`home_interfaces`, `br-wick` by default), or a Tailscale address (100.64.0.0/10)
  on `tailscale0`. It asks the machine which interface holds each address; an address
  on the uplink (the interface with the default route) is refused even when it is
  private, and if the addresses cannot be read, only loopback is allowed. Wildcards
  and names are refused too. The admin page is never offered to the uplink.
- Picks the **machine**: `linux` on the router, `simulated` on a laptop or in tests.
- If a plan was applied and never kept before wickd last stopped, it is undone now
  (the pending-apply record, step 6), and the journal says so.
- At boot, before wickd starts, `wickd apply-kept` (run by `wick-apply-kept.service`)
  puts back what the kernel forgot at the restart (firewall tables, queues, road
  rules, the shared road, the access point), from kept settings only, in apply mode
  only, journaled (A29).
- Probes what each way **needs** (is `hostapd` installed?). A way with a need missing
  cannot be active; its job's page says what to install instead of breaking.
- Default mode is `observe`: pages, plans and MCP all work, but Apply is switched
  off and says why. The owner turns on `apply` in `wickd.json` when they trust it.

### 2. Look

For each job, the active way says what it wants to read: read-only commands with
JSON output where the tool has it (`ip -j addr`, `ip -j -4 route show table all` and
`-6`, one family each, `ip -j neigh`), hostapd's control interface (`hostapd_cli status`), and files (the
hostapd file, the lease file). Core refuses any question the way did not declare,
and the machine refuses it again. A way may ask again once it knows more (first
`iw dev` to find the access point, then its station list), at most three rounds.
Parsing is plain Rust in `programs/`, tested against **fixtures**: real outputs
recorded from the board. The simulated machine answers from the same fixtures, so
the laptop shows the board's real world.

Seen state is never stored. The latest look is the truth; a page reuses a look for
at most two seconds (a parameter), so one page does not run the same command twice.

### 3. Settings

Each job's settings live in their own file: `/etc/wick/<job-id>.json`, as
`{"way": "<way id>", "settings": {...}, "way_settings": {...}}`, owner-only (the Wi-Fi
password is in one). The job reads only `settings`; `way_settings` belongs to the
active way (the hostapd way's bridge, say) and is left out when the way has none.
Values that end up in a configuration file are checked types (a network name, a MAC,
a host name), so a hand-edited file with a bad one does not load.
One file per job keeps a change to one job in one place; backup is a copy of the
folder. On first start, when a job has no file, it **adopts** what it sees through
the way that is running, so the first page shows what is running and nothing
changes until the owner changes it. A settings file that cannot be read stops the
start: wickd does not guess.

### 4. Pages

Every job draws its own facts as a `Node` tree (from the skeleton: the view is data,
the renderer only translates). Around them the shared screen adds the ways (which
is in use, what each needs, its trade-off), the settings form (basic fields first,
advanced fields and parameters under "Advanced details", each with a "?" that links
into the guide), the active way's declaration ("What this page may read and change
on the machine"), what was read just now, and the job's chapter of the manual
("Learn"). The server turns the tree into HTML, escaping every string, with colours
and sizes from the **theme tokens** as CSS variables, and no inline script.

Layouts ship as JSON files in `packages/router/layouts/`:
- `tabs.json`: DD-WRT's tab tree in DD-WRT's order (Setup, Wireless, Services,
  Security, Access Restrictions, NAT / QoS, Administration, Status), 61 items.
- `sidebar.json`: OpenWrt LuCI's menu tree in LuCI's order (Status, System, Services,
  Network, VPN, Statistics), 136 items.
- `simple.json`: the few pages most people need.

Every old menu item lands on our job page, at the anchor of the part it means
(`#section-<id>`, which a test checks the page draws), or on a "Not here" card on that
page when the part is not built, or (when we do not plan that item) on an honest page
that says why. Switching layout changes nothing but the frame. A new
layout is a new JSON file (built in, or in `<settings>/layouts/`), no Rust.

### 5. Change

A form post (or an MCP `propose` call) carries `key = value` pairs for one job. The
job takes them into a copy of its settings, then: check -> plan. The page shows the
problems, or the plan: each step's sentence, its impact, and under it the exact
commands and how each is undone. The plan gets a random, single-use id and is valid
for 15 minutes (a parameter). Nothing has run yet.

### 6. Apply, keep, undo

Apply runs the steps through the machine in order. Before each command, the applier
writes a pending-apply record (owner-only) saying how to undo everything so far;
before a step overwrites or removes a file, it keeps the old content. If a step
fails, the steps already done are undone at once. When all steps succeed, the keep
timer starts and every page shows a banner: "Changes applied. Keep them? 87 s".
Keep saves the new settings and clears the record; if either cannot be done, the
change is undone instead, so the machine and the settings never disagree. No answer:
undo in reverse order. If wickd stops before Keep (or the apply panics), the change is
undone from the record; a record that cannot be used is moved aside and applying stays
off until the owner has looked. Every apply, step, keep and undo is written to the
**journal** (`/var/lib/wick/journal.log`), one line each, with no secret in it; the
journal is put aside at its size limit, a few old files kept.

Commands are always a program plus a list of arguments, never a shell line, so a
value typed on a page can never become a second command. A free argument may not
start with `-`, so it can never become an option. A secret may only travel in a
file, never on a command line.

### 7. Health checks

A background tick runs each armed **health check** (TCP connect, HTTP status and DNS
question done by the machine itself as **probes**; `ping`, bound to an uplink with
`-I`; `systemctl show -p ActiveState` for local services) when it is due, and sleeps in between.
The rule that turns results into up/down is pure core code: "down after 3 failures in a
row, up after 2 successes" (the same idea as OpenWrt's mwan3 and watchcat), with the
thresholds as parameters. The results go to `/var/lib/wick/health/state.json` through
the machine, where load balancing reads them (A23): an uplink whose bound checks all
say down is put after the uplinks that work, and left out of a shared road, in the next
plan. The checks only watch; recovery actions are later.

### 8. MCP

`POST /mcp` speaks the Model Context Protocol so an AI agent can run the router with
the same lifecycle as a person, through five tools:

| Tool | Does |
|---|---|
| `look` | settings and seen state of one job, or the list of jobs |
| `propose` | change settings of one job; returns problems or the plan |
| `apply` | apply a plan it proposed (only in `apply` mode); low impact runs, high impact waits for the owner; one change at a time, with a pause between an agent's changes |
| `keep` | confirm a low-impact change it applied itself |
| `undo` | undo a change it applied itself |

Protocol: the current revision is **2026-07-28**. It has no `initialize` handshake
and no sessions: every request carries its version in
`params._meta["io.modelcontextprotocol/protocolVersion"]`, mirrored in the
`MCP-Protocol-Version` header, with the method in `Mcp-Method` and the tool's name in
`Mcp-Name`. A mismatch is refused with 400 and error -32020; an unknown version with
400 and -32022 (naming the supported ones); servers answer `server/discover`. wickd
is "dual-era": it also answers the legacy 2025-11-25 `initialize` and
`notifications/initialized`, because the spec allows a server to serve both and many
clients still use the older handshake. It keeps no session either way.

It needs a bearer token in the `Authorization` header (stored only as a hash). A
token sees only the tools its scope allows (`read`, the default: look; `plan`: also
propose; `apply`: all five). An agent goes through the same checks, plans and keep
timer as a person, and more rules: a high-impact plan (a step rated high, or a change
to an advanced setting) does not run when the agent applies it. It waits for the
owner, who reads it and approves it on the page; only the owner can keep it. No tool
can change `wickd.json`, so an agent cannot widen its own powers. Requests count
against their address and, with the right token, against the token, so a stranger's
flood cannot use up the agent's calls.

## Decided

| # | Decision | Source |
|---|---|---|
| A1 | Rust, from the skeleton: view tree (`Node`) + theme tokens in core, renderers only translate | owner 2026-11-30, "from the skeleton we had" |
| A2 | actix-web is the server for this program | owner 2026-11-30, "here is exactly where actix web works" (dry itself dropped actix on 11-17; this is a separate program) |
| A3 | Every router job has the same lifecycle | owner 2026-11-30, "core objects ... their features and life cycles" |
| A4 | Every UI is a layout over job pages; DD-WRT and OpenWrt arrangements are layouts | owner 2026-11-30 |
| A5 | MCP endpoint for changes | owner 2026-11-30, "expose mcp to run any changes" |
| A6 | Observe mode by default, apply is opt-in | dry rule: dry run until promoted |
| A7 | Listen only on loopback, home network, Tailscale, decided by the interface that holds the address (never the uplink), failing closed | owner's standing rule for the board; round 1 judging (WB-07) |
| A8 | Apply-keep-undo with a keep window (a parameter, 90 s by default, 30 to 600 s) | OpenWrt LuCI's safety net; owner: "trust once is lost" |
| A9 | Commands are argv lists, never shell lines | safety |
| A10 | Machine seam with two adapters: Linux and simulated (fixtures recorded from the board) | testability; two adapters make the seam real |
| A11 | Code reads like a book: each file opens with what it does in plain words; plain names with the expert term beside them | owner 2026-11-30, "even a 10 year old reading the code should be able to make out what the file is doing" |
| A12 | Pure-Rust dependencies only, so one `cargo build --target aarch64-unknown-linux-musl` makes a static binary for the board, under the dependency rule of A13 | the board has no Rust toolchain; owner 2026-11-30 |
| A13 | "0 dependencies apart from serde": core depends on serde alone; the router package adds serde_json (serde's own JSON crate, to read `ip -j`); the server adds actix-web (every default feature off: no C code, no TLS, no macros) argon2, and names blake2 (argon2's own hash, for the journal chain: no new crate) and subtle (constant-time comparison, already in the build). The router package also adds x25519-dalek for WireGuard public keys (A27). Reputable community crates are allowed when each is justified. Settings, layouts and `wickd.json` are JSON, so no TOML crate. Measured with `cargo tree -e normal` (2026-11-30, after integration): wick-core 8 crates, wick-router 18, wickd 120, the same for the board's target | owner 2026-11-30, "This project I think will be 0 dependencies apart from serde, giving the ability to be the lightest and fastest"; then "they are the core ... there are reputable ones" |
| A14 | Job vs way: a job (settings, checks, page, guide) is written once; each way (needs, allowances, look, plan) is one file, with its own settings and facts in its own types (`Way::Own`, `Way::Facts`), so the job's types never name a way and a new way is a new file plus one `.way(...)`. The wireless network and the address pool have two ways each, so the seam is real | owner 2026-11-30, "features are the jobs, are to solve an issue. And the solution also have alternative implementations"; round 1 judging (CD-01) |
| A15 | No magic numbers: every tunable is a named parameter with plain help, unit, default and range, shown under "Advanced details" and changed through the lifecycle (job parameters) or `wickd.json` (server parameters) | owner 2026-11-30, "code is a trust machine. So everyone should be able to read it. And we make it customizable" |
| A16 | Each way declares, as data, the programs (with the exact shape of their arguments) and files it may read and change, and what it needs installed. Core and both machines refuse anything undeclared; needs are probed at start; each page prints the declaration | owner 2026-11-30 |
| A17 | Every change a way may make is rated in its declaration (`Change::high` / `Change::low`); a step's impact is the highest of its commands', a plan's the highest of its steps', and a change to an advanced setting is high. An agent's high-impact plan waits for the owner's approval on the page; the token's default autonomy is low-impact only (`mcp_autonomy`), its default scope `read`; agents apply one change at a time with a pause between, and keep or undo only low-impact changes they applied | docs/standard.md D-04, D-07; round 1 judging (WB-01, BB-14-1) |
| A18 | Crash-safe undo: the applier writes `pending-apply.json` (owner-only) before each command; the next start undoes any applied-but-not-kept plan and journals it | networking research (docs/research/networking-sources.md); docs/standard.md E-05 |
| A19 | The guide is built into the program and shown on each job's page ("Learn"), rendered from a safe Markdown subset; a lifecycle view (`/lifecycle`, `docs/lifecycle.md`) shows every stage and the code that does it, both made from one list (`server/src/places.rs`) that tests check against the code and the doc | owner 2026-11-30, "documentation and guide baked into the GUI ... Maintain a lifecycle view to help every developer follow the complete code"; round 1 judging (CD-02) |
| A20 | Resource budget for small routers: one worker by default, looks reused for 2 s, one keep tick a second and nothing else in the background, every command time-limited (20 s) and size-limited (4 MiB), idle memory under 20 MB (measured on macOS, release, simulated machine, all 27 jobs: about 8.9 MB after start, 11.9 MB idle after every job page was drawn in every layout), release profile `opt-level = "s"`, `lto`, `codegen-units = 1`, `strip`. `panic` stays "unwind", so one bad request cannot take down the keep timer (docs/standard.md L-06); the pending record covers a real crash. The board binary measured 4,572,368 bytes with all 27 jobs (2,454,232 with four); idle connections are capped per address (`connections_per_address`), and each must send a whole request within `request_timeout_seconds` | owner 2026-11-30, "firmware runs on very efficient hardware ... let's focus on router, and services" |
| A21 | Admin surface: the Host header must name the router (DNS-rebinding defence); a foreign or `null` Origin is refused for pages and MCP; every form carries a CSRF token; the session cookie is HttpOnly and SameSite=Strict; the content security policy allows no inline script; the MCP token is only accepted in the `Authorization` header | docs/standard.md C-02, C-08, C-09, D-01, D-02 |
| A22 | **One nftables table per job**, `table inet wick_<job>` (for example `wick_gatekeeper`, `wick_doors`). A job's plan writes its whole table to one file and loads it with `nft -c -f` (check) then `nft -f` (one atomic transaction that deletes and re-creates only that table). A drop in any table wins, so the gatekeeper accepts `ct status dnat` to let door forwarding through. Tables wick does not own (NetworkManager's `nm-shared-*`, Docker's, Tailscale's) are read, shown and never changed | parity.md 4.1 question 1; docs/standard.md B-02, B-11 |
| A23 | **A job never reads another job's settings.** Jobs meet on the machine: a job looks at what another job left there (an interface, a table, a file) and names it by convention. When the job it depends on is not built or not in use, the dependent part shows "needs <job>" instead of guessing | parity.md 4.1 question 2; keeps each job its own module |
| A24 | **dnsmasq on the board stays NetworkManager's** (shared mode). One wick drop-in, `/etc/NetworkManager/dnsmasq-shared.d/wick.conf`, turns on `hostsdir=/etc/wick/dnsmasq/hosts.d` and `dhcp-hostsdir=/etc/wick/dnsmasq/dhcp-hosts.d`, which dnsmasq re-reads by itself when a file in them changes. Writing that drop-in is one high-impact step (the home network is re-activated, Wi-Fi drops for a few seconds); every job that needs it includes the same idempotent step until it exists. After that, fixed addresses (address pool), local names (name lookup, hosting) and blocked names (blocklist) are each one file per job in those folders: low impact, nobody drops. The files are world-readable because NetworkManager's dnsmasq does not run as root; they hold no secrets. **To verify on the board (NetworkManager 1.46, dnsmasq 2.90) before apply mode is used.** The standalone `dnsmasq` way remains for machines without shared mode | parity.md 4.1 question 3 |
| A25 | **Admin over Tailscale needs no extra TLS**: the Tailscale path is already WireGuard-encrypted and authenticates the peer. TLS on the home-network path stays open (O8) | parity.md 4.1 question 4; docs/standard.md C-11 |
| A26 | **Jobs written in parallel are joined at integration.** A cross-job dependency in parity.md section 4 is written against what the other job leaves on the machine (A23); the integration pass after each build round completes them and runs the whole test suite | build process, 2026-11-30 |
| A27 | **No cryptography written by hand; randomness only from the operating system.** Where wick needs a cryptographic function it uses a reputable, audited, pure-Rust crate, each named in `Cargo.toml` with why: `argon2` (Argon2id hashes of the admin password and the MCP tokens), `blake2` (BLAKE2b-256, the journal's hash chain; argon2's own hash, so no new code), `x25519-dalek` (X25519, RFC 7748: the WireGuard public key from the router's private key; it replaced a hand-written Montgomery ladder at integration, and RFC 7748's test vectors stay as tests), `subtle` (constant-time comparison of CSRF tokens; already in the build through x25519-dalek). Random bytes come only from the kernel's `/dev/urandom`: the server's `secrets::random_bytes` (tokens, salts, plan ids, CSRF), the `od -A n -t x1 -N 32 /dev/urandom` look (WireGuard keys, the IPv6 local prefix) and the health checks' DNS query id. When it cannot be read the action fails; nothing ever falls back to the clock. Encodings (base64) and change checks that prove nothing (FNV-1a: "would the blocklist file change?") are not cryptography and stay plain code | owner 2026-11-30, "there are reputable ones"; integration 2026-11-30 |
| A28 | **Observe mode refuses what would run, not what would only be saved.** In observe mode a proposal whose plan has no steps (choosing a diagnostics tool, a page's own limits, a request that is never stored) may be kept: it saves that job's settings and is journaled ("saved settings for <job>; nothing on the machine changed"); any plan with a step is refused, as before. Applying stays blocked after an unusable pending record, and one change at a time still holds | integration 2026-11-30 (observe mode made the diagnostics page unusable) |
| A29 | **What the kernel forgets at a restart is put back once at boot, from kept settings only.** `wickd apply-kept` (`server/src/boot.rs`), run by `wick-apply-kept.service` (`server/systemd/`) after `nftables.service` and the network and before `wickd.service`, goes through the jobs in `REAPPLIED_AT_BOOT` (firewall tables, queues, road rules, the shared road, the access point), firewall first: for each one with a kept settings file it looks, plans with no change typed, and applies and keeps a plan that is not empty, as the actor "wickd at boot", journaled. Only in apply mode; never while an earlier change could not be undone; never adopts; requests (restart, download, upgrade) are never stored, so it cannot repeat one. Jobs whose work lives in files programs read by themselves (NetworkManager profiles, dnsmasq drop-ins, systemd timers) are not in the list | integration 2026-11-30; docs/standard.md startup ordering |

## Open

| # | Question | Leaning |
|---|---|---|
| O1 | Who owns the radios on the board: NetworkManager or wickd? | Now a per-job choice: each job's ways drive the program that owns the work (hostapd for the access point today; NetworkManager for the home network and uplink) |
| O2 | How wickd gets root powers on the board | a systemd service with only the capabilities it needs (`CAP_NET_ADMIN`), or a fixed privilege prefix (`["sudo", "-n"]`) in `wickd.json`, set up by the owner; not yet tried on the board |
| O3 | Name of the project | "wick-router" for now |
| O4 | Bandwidth per device: nft counters vs conntrack accounting | nft counters per address (no new package) |
| O5 | Final look and interaction | after parity, a design pass using Google's web design guidance (owner 2026-11-30) |
| O6 | Switching a job from one way to another | refused today with a plain problem; needs handover plans (stop one program, start the other) |
| O7 | Tamper evidence for the journal | Built: every line ends with a BLAKE2b-256 hash chaining it to the one before (`journal.rs` takes the hash function; the server supplies it from `blake2`, which argon2 already brings in, so no new crate); the System page checks the chain over every kept file and shows its head. Open: anchoring the head off the box (a chain cannot show lines cut off the end) |
| O8 | TLS for the admin page on the home network | docs/standard.md C-11; today plain HTTP on private addresses only |
| O9 | Re-authentication before high-impact actions on the page | Built: Apply or Approve of a high-impact plan from a page asks for the password again unless the login is within `reauth_window_minutes` (5); a new password and a new token always ask. A second factor is open |
| O10 | A password-change page, and listing and revoking MCP tokens | Built (Admin access): password change with the current password, named tokens with a scope each, listed and revocable at once, sign-out-everywhere. Token expiry is open: it would trust a clock the board only has after NTP sync |
| O11 | ~~A settings file that cannot be saved after Keep~~ | Decided (round 1, CD-08): Keep undoes the change instead, and the old settings stay |
| O12 | ~~Firewall input rules for the admin ports~~ | Closed by the gatekeeper: its table drops the admin doors (SSH, and every door sshd and wickd listen on) from the uplink before anything else opens, for IPv4 and IPv6; the listen rule (A7) stays as the second guard. Open only in that the table must be on (it starts off, adopted as found) |
| O13 | Ideas from the owner's reference `bidhata/untangled` (ideas only; its GPL code is not copied) | a "network doctor" check page, and a network map |
| O14 | The first run on the real board | round 1 ran the release binary on the board in observe mode (docs/judging/round1-board.md); its four bugs are fixed; apply mode is not yet tried there |
| O15 | Privilege separation: an unprivileged front end and a small root executor that accepts only typed plan steps | docs/judging/round1-security-whitebox.md WB-08; the machine seam is where a third adapter (talking to the executor) would go |
| O16 | A per-source connection limit before the web server accepts (nftables `ct count`) | today each address gets a few connection slots and over-limit connections are closed as they open; a flood of new connections still costs an accept each. The gatekeeper limits new connections from the uplink (a SYN-flood limit) and drops admin doors there; a per-source `ct count` limit on the home side is not written |
| O17 | Packet marks for road rules (send traffic by port or protocol down another road) | Not written: road rules match a mark (`mark <value/mask>`), but no job sets one. Design: a list of mark rules (protocol, door, mark) in the gatekeeper's own table, in a `prerouting` chain at `mangle` priority, using only bits of a wick-reserved mask (Tailscale uses `0xff0000`), each rule with its why-comment; the road rules page then names the mark it matches |
| O18 | Blocking websites for one device (access rules › sites) | Not written. Design: name lookup's dnsmasq (2.87 or later, `nftset=`) puts the addresses a listed site answers with into a set in `wick_access`, and a rule drops that device's traffic to the set. Limits, said on the page: a device's own encrypted DNS is never seen, shared CDN addresses catch other sites, and a site's addresses are known only once looked up. Needs `dnsmasq --version` to list nftset on the board first |

## Deviations from the first draft of this page

- Settings, layouts and `wickd.json` are JSON, not TOML (A13).
- A job is done by one or more ways (A14); "concept" now means only the `Concept` that holds a job.
- Every tunable is a named parameter (A15); every way declares what it may touch (A16).
- MCP follows revision 2026-07-28, and also serves legacy `initialize` clients (step 8).
- Steps carry an impact level, and agents' high-impact plans wait for approval (A17).
- There are 27 jobs, not 22: guest network, next-generation addresses (IPv6),
  software and updates, backup and admin access came from `docs/parity.md`; the
  system job no longer holds backup and admin.
- Layout items may be `not_planned`, keeping an old menu item in place with its reason.
