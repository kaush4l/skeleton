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
                                 registry.rs: the closed list of 28 jobs, all built.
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
                                 recorded on the board. Depends on serde, serde_json,
                                 x25519-dalek (A27), qrcode (a tunnel end's QR code) and
                                 libc (three open flags only, no unsafe code; A105).
server/            wickd         The program that runs. guard.rs: Host, Origin, login, token,
                                 headers, sessions, CSRF, who may connect, and how often
                                 (connection slots, login and token limits, the body deadline).
                                 pages.rs, api.rs, mcp.rs: the three ways in. backups.rs: a
                                 backup as a file, down and up, through the backup job's plan
                                 (A66). lifecycle.rs: the one place all three go through (mode,
                                 plan ids, impact and approval, the agent's rules, the wait for
                                 the guard, keep timer, saving settings, recovery). places.rs:
                                 where each stage happens, for the lifecycle page and
                                 docs/lifecycle.md. html.rs and text.rs: the two renderers of the
                                 view tree. account.rs: the owner's password, tokens and logins.
                                 health.rs and schedule.rs: the health tick and the timetable
                                 runner. boot.rs: `wickd apply-kept`, at boot, in two stages
                                 (A29). helper.rs: the root helper, `wickd helper` (A44). tls.rs:
                                 HTTPS and the self-signed certificate (A25). config.rs, cli.rs,
                                 listen.rs, secrets.rs. handler_tests.rs: the pages, the API and
                                 MCP tested through the real app. systemd/: the four units (the
                                 helper, the two boot stages, wickd). Adds actix-web, argon2,
                                 blake2 and subtle, and for TLS rustls, rustls-graviola (with
                                 graviola) and rcgen (A13).
docs/manual/                     The networking manual: one chapter per job, built into the program.
docs/research/                   Sources behind the manual and the parity list.
docs/parity.md                   Every DD-WRT and OpenWrt menu item, mapped to our job pages.
docs/standard.md                 The written standard independent judges score the work against.
docs/judging/                    The independent judges' reports and the records of their fixes.
scripts/                         check.sh: every gate in one script (A48); sanitize-fixtures.py (A36).
```

A **package** is a group of jobs that one server can host. The router is the first
package. Later packages (a media server, a home-automation hub) plug into the same
server and the same layouts without touching core.

## One run, step by step

### 1. Start

`wickd --settings /etc/wick --helper /run/wick/helper.sock --listen 10.77.0.1:8088`,
as the user `wick` (on a laptop:
`cargo run -p wickd -- --machine simulated --dev --listen 127.0.0.1:8199`).

- Reads `wickd.json` from the settings folder: listen addresses, **mode**
  (`observe` or `apply`), extra host names, the admin password's hash, the MCP
  tokens with their scopes and autonomy, the root helper's socket, TLS, whether
  another firewall guards the router (`without_wicks_firewall`), the state folder,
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
- At boot, before wickd starts: the root helper (A44), then `wickd apply-kept
  --stage before-network` loads the firewall the owner kept, before any connection
  is up, then `--stage after-network` puts back the rest the kernel forgot (queues,
  road rules, the shared road, the access point), from kept settings only, in apply
  mode only, journaled (A29, A63).
- Publishes the names its pages answer to in `/run/wick/admin-names`, for name
  lookup (A43); serves HTTPS on every listener that is not loopback (A25).
- Probes what each way **needs** (is `hostapd` installed?). A way with a need missing
  cannot be active; its job's page says what to install instead of breaking.
- Opens its listeners first, then loads every job's kept settings. On a first start a
  job with no settings file is adopted from what runs the first time it is looked at,
  or in the background once wickd listens, so nothing is asked of the machine before
  it serves (A92). Once a minute while it runs, a watched job's lost work is put back
  from its kept settings (A101: traffic shaping on a new `ppp0`).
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

A look never holds the lifecycle's lock while it waits for the machine (A45). (The
server's `Lifecycle` is the one place every page, API call and agent goes through,
and only one of them may use it at a time.) The lifecycle hands out a
copy of the job (`Lifecycle::order_look`); the copy asks its questions while nothing
is locked; its answers are handed back (`Lifecycle::take_look`). One look of a job
runs at a time: a second page that wants the same job waits for that look and uses
its answers (`Wick::look_first` in `server/src/main.rs`). So a slow command can slow
one page, never every page.

Seen state is never stored. The latest look is the truth; a page reuses a look for
at most two seconds (`look_cache_seconds`, a parameter), so one page does not run
the same command twice. After settings are saved with a plan that had no steps, the
next page looks again.

### 3. Settings

Each job's settings live in their own file: `/etc/wick/<job-id>.json`, as
`{"way": "<way id>", "settings": {...}, "way_settings": {...}}`, owner-only (the Wi-Fi
password is in one). The job reads only `settings`; `way_settings` belongs to the
active way (the hostapd way's bridge, say, or the way's own numbers, A30) and is left
out when the way has none. Values that end up in a configuration file are checked
types (a network name, a MAC, a host name), so a hand-edited file with a bad one does
not load. One file per job keeps a change to one job in one place.

On first start, when a job has no file, it **adopts** what it sees through the way
that is running, so the first page shows what is running and nothing changes until
the owner changes it. A way says it is running only from what its own program shows,
never from "the other way is not running" (A32). One way does a job: while wickd runs,
a settings file that names another way is refused; at start, if another way is
running, the page says so and every proposal for that job is refused until the file
names the way that runs (A31). A settings file that cannot be read stops the start:
wickd does not guess. At boot it is different: `wickd apply-kept` leaves that one job
out, journals why, and puts back the rest (A64).

The backup job reads each job's settings file by its exact name, never the whole
folder, so it never reads `wickd.json` (A51). A restore never writes a settings file
the owner kept: it leaves each job's restored settings in
`/etc/wick/restored/<job-id>.json`, and each one then goes through that job's own
check, plan, apply and keep (A50). Boot never reads the restored folder.

### 4. Pages

Every job draws its own facts as a `Node` tree (from the skeleton: the view is data,
the renderer only translates). The page starts with the job's "now" card: what the
job is doing right now (A57). Around the job's cards the shared screen adds the ways
(which is in use, what each needs, its trade-off; where the active way can hand the job
to another, Way under Advanced details chooses it, and every other way is named with why
it is not offered, A67, A114), the
settings form (basic fields first, advanced fields and parameters under "Advanced
details", each with a "?" that links into the guide; the lists people edit most are
drawn as rows and stay lines underneath, A60), the active way's declaration ("What
this page may read and change on the machine"), what was read just now, and the
job's chapter of the manual ("Learn"). A page may suggest one line for another job's
list; the line only fills that job's form, and nothing is checked or planned until
the owner sends it (A58). The server turns the tree into HTML, escaping every string,
with colours and sizes from the **theme tokens** as CSS variables, and no inline
script. Every page is drawn on a blocking thread, so the web server's own thread never
waits for the lifecycle (A45). In apply mode, while wick's gatekeeper is not running,
every page carries a banner that says so (A38). `/guide` holds how to read the guide
and the glossary; `/lifecycle` shows every stage and the code that does it.

Layouts ship as JSON files in `packages/router/layouts/`:
- `tabs.json`: DD-WRT's tab tree in DD-WRT's order (Setup, Wireless, Services,
  Security, Access Restrictions, NAT / QoS, Administration, Status), 68 items (61 before
  batch 5 added the items its features answer).
- `sidebar.json`: OpenWrt LuCI's menu tree in LuCI's order (Status, System, Services,
  Network, VPN, Statistics), 144 items (135 at round 2; counted again after batch 5,
  2026-12-01, `docs/parity.md` 3.1).
- `simple.json`: the few pages most people need.

Every old menu item lands on our job page, at the anchor of the part it means
(`#section-<id>`, which a test checks the page draws), or on a "Not here" card on that
page when the part is not built. An old page that held several jobs (DD-WRT's Basic
Setup) is one **place**, `/old/<layout>/<n>`: each job's part in the old order, and
each part's form makes its own plan, never one across jobs (A55). An item with no job
is not drawn in the menu; each layout has one list, "Not in wick-router", with every
such item and why (`/old/<layout>`, A56). Switching layout changes nothing but the
frame. A new layout is a new JSON file (built in, or in `<settings>/layouts/`), no
Rust; a bad one is skipped, with a warning on every page (A54).

### 5. Change

A form post (or an MCP `propose` call) carries `key = value` pairs for one job. The
job takes them into a copy of its settings, then: check -> plan. The page shows the
problems, or the plan: "What changes" (each setting old to new, and each written
file's lines taken out and added, secrets hidden; A59), each step's sentence, its
impact, and under it the exact commands and how each is undone. The plan gets a
random, single-use id and is valid for 15 minutes (a parameter). It belongs to whoever
proposed it: an agent may apply only a plan its own token proposed (A46). Nothing has
run yet.

### 6. Apply, keep, undo

First wickd checks that the plan may run: apply mode is on, no other change is in
flight, the plan is not too old, and, for a high-impact plan of any job but the
gatekeeper, wick's gatekeeper table is running on the machine, unless `wickd.json`
says another firewall guards the router (`without_wicks_firewall`; A38,
`Lifecycle::may_run`). Apply runs the steps through the machine in order. On the
board, wickd runs as the user `wick` with no special powers, so the machine sends
each command to the **root helper** (`wickd helper`), which finds the way in its own
compiled-in list, checks the command against that way's declaration again, and only
then runs it as root (A44). Before each command, the applier
writes a pending-apply record (owner-only) saying how to undo everything so far;
before a step overwrites or removes a file, it keeps the old content. If a step
fails, the steps already done are undone at once. When all steps succeed, the keep
timer starts and every page shows a banner: "Changes applied. Keep them? 87 s".
Keep saves the new settings and clears the record; if either cannot be done, the
change is undone instead, so the machine and the settings never disagree. No answer:
undo in reverse order. If wickd stops before Keep (or the apply panics), the change is
undone from the record; a record that cannot be used is moved aside and applying stays
off until the owner has looked. Every apply, step, keep and undo is written to the
**journal** (`/var/lib/wick/journal.log`), one line each, with no secret in it. Each
line ends with a hash that chains it to the line before, keyed with a secret only
wickd can read (`journal.key`), so a line changed or added by someone without the key
does not verify (O7). The journal is put aside at its size limit, a few old files
kept; the root helper keeps a journal of its own.

Commands are always a program plus a list of arguments, never a shell line, so a
value typed on a page can never become a second command. A free argument may not
start with `-`, so it can never become an option. A secret may only travel in a
file, never on a command line.

### 7. Health checks

A background tick runs each armed **health check** (TCP connect, HTTP status and DNS
question done by the machine itself as **probes**; `ping`, bound to an uplink with
`-I`; `systemctl show -p ActiveState` for local services) when it is due, and sleeps in
between (`server/src/health.rs` `health_forever`). With nothing armed it wakes every
10 seconds, reads the one small file that lists the armed checks, and does nothing
else. It never holds the lifecycle while a probe waits, and each probe has one
deadline for the whole test (A52). The rule that turns results into up/down is pure
core code: "down after 3 failures in a row, up after 2 successes" (the same idea as
OpenWrt's mwan3 and watchcat), with the thresholds as parameters. The results go to
`/var/lib/wick/health/state.json` through the machine, each check's verdict a typed
word (`up`, `down` or `unknown`: core's `Verdict`), and load balancing reads them with
the same type (A23): an uplink whose bound checks all say down is put after the uplinks
that work, and left out of a shared road, in the next plan the owner keeps (O19). The
checks only watch; recovery actions are later.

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

Beyond loopback, MCP is served over HTTPS only, like the pages (A25). It needs a
bearer token in the `Authorization` header (stored only as a hash). A token sees only
the tools its scope allows (`read`, the default: look; `plan`: also propose; `apply`:
all five). An agent goes through the same checks, plans and keep timer as a person,
and more rules: a high-impact plan (a step rated high, or a change to an advanced
setting) does not run when the agent applies it. It waits for the owner, who reads it
and approves it on the page; only the owner can keep it. An agent applies only plans
its own token proposed, and keeps or undoes only changes its own token applied (A46).
In apply mode its high-impact plans wait for the gatekeeper too (A38). A proposal's
reply says "What changes" in text and JSON (A59). No tool can change `wickd.json`, so
an agent cannot widen its own powers. Requests count against their address and, with
the right token, against the token, so a stranger's flood cannot use up the agent's
calls.

## Decided

| # | Decision | Code | Date | Source |
|---|---|---|---|---|
| A1 | Rust, from the skeleton: view tree (`Node`) + theme tokens in core, renderers only translate | `core/src/node.rs` `Node`; `core/src/theme.rs` `Theme` | 2026-11-30 | owner 2026-11-30, "from the skeleton we had" |
| A2 | actix-web is the server for this program | `server/src/main.rs` `app` | 2026-11-30 | owner 2026-11-30, "here is exactly where actix web works" (dry itself dropped actix on 11-17; this is a separate program) |
| A3 | Every router job has the same lifecycle | `core/src/keep.rs` `Stage`; `server/src/lifecycle.rs` | 2026-11-30 | owner 2026-11-30, "core objects ... their features and life cycles" |
| A4 | Every UI is a layout over job pages; DD-WRT and OpenWrt arrangements are layouts | `packages/router/src/layout.rs` `Layout`; `packages/router/layouts/` | 2026-11-30 | owner 2026-11-30 |
| A5 | MCP endpoint for changes | `server/src/mcp.rs` `endpoint` | 2026-11-30 | owner 2026-11-30, "expose mcp to run any changes" |
| A6 | Observe mode by default, apply is opt-in | `server/src/config.rs` `Mode`; `server/src/lifecycle.rs` `may_run` | 2026-11-30 | dry rule: dry run until promoted |
| A7 | Listen only on loopback, home network, Tailscale, decided by the interface that holds the address (never the uplink), failing closed. **Amended 2026-12-01 (who may connect):** besides where wickd listens, the peer must be loopback, inside the network of a home address wickd listens on, or (when it listens on Tailscale) in Tailscale's ranges; any other is closed as it connects, plain or TLS (`server/src/guard.rs` `Peers::allows`, `server/src/listen.rs` `peers`) | `server/src/listen.rs`; `server/src/guard.rs` `Peers::allows` | 2026-11-30, amended 2026-12-01 | owner's standing rule for the board; round 1 judging (WB-07); round 2 WB2-02 (41cd31d) |
| A8 | Apply-keep-undo with a keep window (a parameter, 90 s by default, 30 to 600 s) | `core/src/keep.rs` `Keeper`; `server/src/lifecycle.rs` | 2026-11-30 | OpenWrt LuCI's safety net; owner: "trust once is lost" |
| A9 | Commands are argv lists, never shell lines | `core/src/plan.rs` `Command` | 2026-11-30 | safety |
| A10 | Machine seam with two adapters: Linux and simulated (fixtures recorded from the board). **Amended 2026-12-01:** the simulated machine and `--dev` are left out of the board's musl build unless `--features simulated` (`server/src/main.rs` `simulated_machine`); `--machine simulated` serves the showcase board (the recordings plus marked synthetic extras, `Simulated::showcase`) | `packages/router/src/machine.rs` `Machine`; `packages/router/src/linux.rs`; `packages/router/src/simulated.rs` | 2026-11-30, amended 2026-12-01 | testability; two adapters make the seam real; round 2 WB2-16 (fa7e1de), BB2-04 (f71302d) |
| A11 | Code reads like a book: each file opens with what it does in plain words; plain names with the expert term beside them | none: the opening comment of every file | 2026-11-30 | owner 2026-11-30, "even a 10 year old reading the code should be able to make out what the file is doing" |
| A12 | Pure-Rust dependencies only, so one `cargo build --target aarch64-unknown-linux-musl` makes a static binary for the board, under the dependency rule of A13 | `.cargo/config.toml`; `Cargo.toml` | 2026-11-30 | the board has no Rust toolchain; owner 2026-11-30 |
| A13 | "0 dependencies apart from serde": core depends on serde alone; the router package adds serde_json (serde's own JSON crate, to read `ip -j`); the server adds actix-web (every default feature off: no C code, no TLS, no macros) argon2, and names blake2 (argon2's own hash, for the journal chain: no new crate) and subtle (constant-time comparison, already in the build). The router package also adds x25519-dalek for WireGuard public keys (A27). Reputable community crates are allowed when each is justified. Settings, layouts and `wickd.json` are JSON, so no TOML crate. Measured with `cargo tree -e normal` (2026-11-30, after integration): wick-core 8 crates, wick-router 18, wickd 120, the same for the board's target. **Amended 2026-12-01:** the server adds TLS, pure Rust: `rustls` (default features off), `rustls-graviola` and `graviola` (the cryptography, Rust and Rust assembly), `rcgen` (the self-signed certificate, no crypto feature); actix-web's `rustls-0_23` feature is on; `pem` and `actix-tls` were already in the build. `ring` and aws-lc-rs need a C cross compiler and are not used. wickd: 134 crates on the board's target (daemon record) **Amended 2026-12-01 (batch 5, A67's builder):** the router package adds `qrcode =0.15.0` (kennytm/qrcode-rust, MIT OR Apache-2.0, the most used Rust QR encoder; default features off, `svg` only, no further crate) to draw a new tunnel end's config as an inline SVG once (A71); 33,608 bytes of the board binary. No other batch-5 crate. | `Cargo.toml` (each crate with why); `deny.toml` | 2026-11-30, amended 2026-12-01 | owner 2026-11-30, "This project I think will be 0 dependencies apart from serde, giving the ability to be the lightest and fastest"; then "they are the core ... there are reputable ones" |
| A14 | Job vs way: a job (settings, checks, page, guide) is written once; each way (needs, allowances, look, plan) is one file, with its own settings and facts in its own types (`Way::Own`, `Way::Facts`), so the job's types never name a way and a new way is a new file plus one `.way(...)`. The wireless network and the address pool have two ways each, so the seam is real | `core/src/job.rs` `Job`, `Way`; `packages/router/src/concept.rs` `Concept` | 2026-11-30 | owner 2026-11-30, "features are the jobs, are to solve an issue. And the solution also have alternative implementations"; round 1 judging (CD-01) |
| A15 | No magic numbers: every tunable is a named parameter with plain help, unit, default and range, shown under "Advanced details" and changed through the lifecycle (job parameters) or `wickd.json` (server parameters) | `core/src/parameter.rs` `Parameter`, `Tuning` | 2026-11-30 | owner 2026-11-30, "code is a trust machine. So everyone should be able to read it. And we make it customizable" |
| A16 | Each way declares, as data, the programs (with the exact shape of their arguments) and files it may read and change, and what it needs installed. Core and both machines refuse anything undeclared; needs are probed at start; each page prints the declaration | `core/src/reach.rs` `Allow`, `check_look`, `check_command`; `packages/router/src/machine.rs` `admit_command` | 2026-11-30 | owner 2026-11-30 |
| A17 | Every change a way may make is rated in its declaration (`Change::high` / `Change::low`); a step's impact is the highest of its commands', a plan's the highest of its steps', and a change to an advanced setting is high. An agent's high-impact plan waits for the owner's approval on the page; the token's default autonomy is low-impact only (`mcp_autonomy`), its default scope `read`; agents apply one change at a time with a pause between, and keep or undo only low-impact changes they applied. **Amended 2026-12-01:** a plan belongs to the token that proposed it: an agent applies only plans its own token proposed, and keeps or undoes only changes its own token applied (`Actor::Agent(scope, TokenName)`, `server/src/lifecycle.rs` `same_token_as`; A46) | `core/src/reach.rs` `Change`, `impact_of`; `server/src/lifecycle.rs` `approve` | 2026-11-30, amended 2026-12-01 | docs/standard.md D-04, D-07; round 1 judging (WB-01, BB-14-1); round 2 WB2-09 (41cd31d) |
| A18 | Crash-safe undo: the applier writes `pending-apply.json` (owner-only) before each command; the next start undoes any applied-but-not-kept plan and journals it | `packages/router/src/applier.rs` `recover` | 2026-11-30 | networking research (docs/research/networking-sources.md); docs/standard.md E-05 |
| A19 | The guide is built into the program and shown on each job's page ("Learn"), rendered from a safe Markdown subset; a lifecycle view (`/lifecycle`, `docs/lifecycle.md`) shows every stage and the code that does it, both made from one list (`server/src/places.rs`) that tests check against the code and the doc | `server/src/places.rs` `PLACES`; `server/src/html.rs` `markdown` | 2026-11-30 | owner 2026-11-30, "documentation and guide baked into the GUI ... Maintain a lifecycle view to help every developer follow the complete code"; round 1 judging (CD-02) |
| A20 | Resource budget for small routers: one worker by default, looks reused for 2 s, two background ticks, each asleep between its turns (corrected 2026-12-01, DP-08: the first text said "one keep tick a second and nothing else in the background". The keep tick runs once a second: it undoes a change nobody kept, runs a due timetable line and sums the wrong passwords of the minute, `server/src/main.rs` `tick_forever`. The health tick tests only when an armed check is due; with nothing armed it reads one small file every 10 s, `server/src/health.rs` `health_forever`), every command time-limited (20 s) and size-limited (4 MiB), idle memory under 20 MB (measured on macOS, release, simulated machine, all 27 jobs: about 8.9 MB after start, 11.9 MB idle after every job page was drawn in every layout), release profile `opt-level = "s"`, `lto`, `codegen-units = 1`, `strip`. `panic` stays "unwind", so one bad request cannot take down the keep timer (docs/standard.md L-06); the pending record covers a real crash. The board binary measured 4,572,368 bytes with all 27 jobs (2,454,232 with four); idle connections are capped per address (`connections_per_address`), and each must send a whole request within `request_timeout_seconds`. **Amended 2026-12-01:** a request's body must arrive whole within `body_timeout_seconds` (5 s) before any handler (`guard.rs` `whole_body_in_time`); looks run outside the lifecycle lock and the web server's thread never waits for it (A45). Measured after round 2 (integration record, `docs/judging/round2-integration.md` section 6): the board binary is 6,712,240 bytes with TLS and the root helper, against a budget of 7,000,000 in `scripts/check.sh`; idle memory about 10.5 MB after start and 13.9 MB after every page was drawn **Amended 2026-12-01 (batch 5 integration):** `opt-level = "z"` replaces "s": on the same commit the board binary is 6,640,392 bytes at "z" and 7,787,312 at "s"; every page in three layouts took about 0.2 ms more each (host, simulated machine) and the Argon2id hash the same time; idle memory was lower. `scripts/check.sh` `BOARD_BINARY_MOST` is 8,000,000 (parity batch; the board has gigabytes of storage; memory is the budget that matters). Measured after batch 5: see `docs/judging/batch5-integration.md`. | `Cargo.toml` `[profile.release]`; `server/src/main.rs` `tick_forever`; `server/src/health.rs` `health_forever` | 2026-11-30, amended and corrected 2026-12-01 | owner 2026-11-30, "firmware runs on very efficient hardware ... let's focus on router, and services"; round 2 WB2-07, WB2-08 |
| A21 | Admin surface: the Host header must name the router (DNS-rebinding defence); a foreign or `null` Origin is refused for pages and MCP; every form carries a CSRF token; the session cookie is HttpOnly and SameSite=Strict; the content security policy allows no inline script; the MCP token is only accepted in the `Authorization` header | `server/src/guard.rs` `Guard::admit`, `Guard::csrf_ok`, `set_cookie_for` | 2026-11-30 | docs/standard.md C-02, C-08, C-09, D-01, D-02 |
| A22 | **One nftables table per job**, `table inet wick_<job>` (for example `wick_gatekeeper`, `wick_doors`). A job's plan writes its whole table to one file and loads it with `nft -c -f` (check) then `nft -f` (one atomic transaction that deletes and re-creates only that table). A drop in any table wins, so the gatekeeper accepts `ct status dnat` to let door forwarding through. Tables wick does not own (NetworkManager's `nm-shared-*`, Docker's, Tailscale's) are read, shown and never changed **Amended 2026-12-01 (batch 5, A82):** an accept in one table cannot overrule another table's drop, so a job that opens something through the gatekeeper marks the connection in its own table at a priority before the gatekeeper's chain (`firewall::PINHOLE_MARK`, door forwarding's `pinholes` at `filter - 10`) and the gatekeeper has one rule that accepts the mark; whether it does is read from the running rules. Name lookup (`wick_names`, A69) and traffic shaping (`wick_shaping`, A95) keep their own tables too. | `packages/router/src/programs/nft.rs` `OWN_PREFIX`, `OwnTable` | 2026-11-30, amended 2026-12-01 (batch 5) | parity.md 4.1 question 1; docs/standard.md B-02, B-11 |
| A23 | **A job never reads another job's settings.** Jobs meet on the machine: a job looks at what another job left there (an interface, a table, a file) and names it by convention. When the job it depends on is not built or not in use, the dependent part shows "needs <job>" instead of guessing | none: a rule each job follows (shared files are named in `programs/`, A33) | 2026-11-30 | parity.md 4.1 question 2; keeps each job its own module |
| A24 | **dnsmasq on the board stays NetworkManager's** (shared mode). One wick drop-in, `/etc/NetworkManager/dnsmasq-shared.d/wick.conf`, turns on `hostsdir=/etc/wick/dnsmasq/hosts.d` and `dhcp-hostsdir=/etc/wick/dnsmasq/dhcp-hosts.d`, which dnsmasq re-reads by itself when a file in them changes. Writing that drop-in is one high-impact step (the home network is re-activated, Wi-Fi drops for a few seconds); every job that needs it includes the same idempotent step until it exists. After that, fixed addresses (address pool), local names (name lookup, hosting) and blocked names (blocklist) are each one file per job in those folders: low impact, nobody drops. The files are world-readable because NetworkManager's dnsmasq does not run as root; they hold no secrets. **To verify on the board (NetworkManager 1.46, dnsmasq 2.90) before apply mode is used.** The standalone `dnsmasq` way remains for machines without shared mode | `packages/router/src/programs/dnsmasq.rs` `DROP_IN` | 2026-11-30 | parity.md 4.1 question 3; amended 2026-12-01 by A125 (one folder for every shared dnsmasq) |
| A25 | **TLS on every non-loopback listener** (replaces "admin over Tailscale needs no extra TLS", 2026-12-01). Every listener that is not loopback speaks HTTPS only (`tls: auto`), Tailscale's included: the Tailscale path is encrypted already, but TLS also makes the session cookie `__Host-`/`Secure` and keeps one rule for every non-loopback address. The certificate is the owner's (e.g. `tailscale cert`) or a self-signed P-256 one wickd makes once, shown by its SHA-256 fingerprint; `tls: off` is the owner's explicit choice. The cryptography is rustls with rustls-graviola (pure Rust and Rust assembly), because ring and aws-lc-rs need a C cross compiler; it needs AES/PMULL/SHA-2, checked at start (`server/src/tls.rs`) | `server/src/tls.rs` | 2026-11-30, replaced 2026-12-01 | parity.md 4.1 question 4; docs/standard.md C-11; round 2 WB2-05, BB2-01 (a8046b7) |
| A26 | **Jobs written in parallel are joined at integration.** A cross-job dependency in parity.md section 4 is written against what the other job leaves on the machine (A23); the integration pass after each build round completes them and runs the whole test suite | none: the build process (`docs/judging/round2-integration.md`) | 2026-11-30 | build process, 2026-11-30 |
| A27 | **No cryptography written by hand; randomness only from the operating system.** Where wick needs a cryptographic function it uses a reputable, audited, pure-Rust crate, each named in `Cargo.toml` with why: `argon2` (Argon2id hashes of the admin password and the MCP tokens), `blake2` (BLAKE2b-256, the journal's hash chain; argon2's own hash, so no new code), `x25519-dalek` (X25519, RFC 7748: the WireGuard public key from the router's private key; it replaced a hand-written Montgomery ladder at integration, and RFC 7748's test vectors stay as tests), `subtle` (constant-time comparison of CSRF tokens; already in the build through x25519-dalek). Random bytes come only from the kernel's `/dev/urandom`: the server's `secrets::random_bytes` (tokens, salts, plan ids, CSRF), the `od -A n -t x1 -N 32 /dev/urandom` look (WireGuard keys, the IPv6 local prefix) and the health checks' DNS query id. When it cannot be read the action fails; nothing ever falls back to the clock. Encodings (base64) and change checks that prove nothing (FNV-1a: "would the blocklist file change?") are not cryptography and stay plain code. **Amended 2026-12-01:** `graviola` (through `rustls-graviola`) does TLS, the certificate's ECDSA P-256 signature and its SHA-256 fingerprint; the journal's chain is BLAKE2b-256 in keyed mode (O7) | `server/src/secrets.rs` `random_bytes` | 2026-11-30, amended 2026-12-01 | owner 2026-11-30, "there are reputable ones"; integration 2026-11-30; round 2 (a8046b7) |
| A28 | **Observe mode refuses what would run, not what would only be saved.** In observe mode a proposal whose plan has no steps (choosing a diagnostics tool, a page's own limits, a request that is never stored) may be kept: it saves that job's settings and is journaled ("saved settings for <job>; nothing on the machine changed"); any plan with a step is refused, as before. Applying stays blocked after an unusable pending record, and one change at a time still holds | `server/src/lifecycle.rs` `may_run` | 2026-11-30 | integration 2026-11-30 (observe mode made the diagnostics page unusable) |
| A29 | **What the kernel forgets at a restart is put back once at boot, from kept settings only.** **Amended 2026-12-01 (firewall before the network):** `wickd apply-kept --stage` runs in two stages, each from its own unit in `server/systemd/`, after the root helper (A44, A63): `--stage before-network` (`wick-apply-kept.service`: `Before=network-pre.target`, `Wants=network-pre.target`, `DefaultDependencies=no`) loads the guard's kept table file first, then every other wick table, each with one `nft -f` from the kept file, never re-planned (a door forwarding's "router's own doors" list stays as kept); `--stage after-network` (`wick-apply-kept-network.service`: `After=network-online.target`, `Before=wickd.service`) plans the other jobs a restart wipes from kept settings, with no change typed, and applies and keeps a plan that is not empty, as the actor "wickd at boot", journaled. Without `--stage`: both, firewall first (a run by hand). Which job goes in which stage is its own declaration (`About::wickd.at_restart`, A39). One table that will not load does not stop the others; while applying is blocked only the guard is put back; a job whose settings file cannot be used is left out (A64). Only in apply mode; never adopts; requests (restart, download, upgrade) are never stored, so it cannot repeat one | `server/src/boot.rs` `apply_kept`; `server/systemd/` | 2026-11-30, amended 2026-12-01 | integration 2026-11-30; docs/standard.md B-02, startup ordering; round 2 WB2-01, WB2-21 (c1e5cc9, d5db051) |
| A30 | **A way may have numbers of its own** (2026-12-01). `Way::PARAMETERS` (data, like the rest of the declaration) and `Way::tuning` (where its `Own` keeps the values); the concept draws them under "Advanced details" after the job's, takes and checks them, refuses a hand-edited file with one out of range, and rates a change to one as high impact. Stored in `way_settings`. Extends A14, A15 (`core/src/job.rs` `Way::PARAMETERS`; `packages/router/src/concept.rs`; first user `jobs/wireless_network/hostapd.rs`) | `core/src/job.rs` `Way::PARAMETERS`; `packages/router/src/concept.rs` | 2026-12-01 | round 2 CD-04 (151a3e8, 53c79ce) |
| A31 | **One way does a job; switching is not offered** until handover plans exist (O6). The form has no way choice; a typed `way` naming another way is refused; a settings file naming another way is refused when loaded while wickd runs; at start, if another way is running, the page says so and every proposal is refused until the file names the running way (`concept.rs` `NO_SWITCH`, `Standing`, `check_standing`, `way_note`) **Amended 2026-12-01 by A67:** ways that both take part in handovers move the job in one plan (name lookup, tunnel, address pool); for every other job this decision stands as written. | `packages/router/src/concept.rs` `NO_SWITCH`, `check_standing` | 2026-12-01, amended 2026-12-01 (batch 5) | round 2 CD-05, UI-09 (151a3e8, 940531f); amended 2026-12-01 by A114 (every job with two ways hands over or says why) |
| A32 | **`Way::in_use` is a positive claim, and at most one way claims a job.** A way says yes only for what its own program shows it is doing, never "the other way is not running"; adoption looks through every available way; when several claim, the first listed is used and the page says so; a test checks the recorded board (`core/src/job.rs` contract, `concept.rs` `adopt`, `Standing::Crowded`; name lookup's plain way, `jobs/name_lookup/upstream.rs`) | `packages/router/src/concept.rs` `adopt`; `packages/router/src/jobs/name_lookup/upstream.rs` | 2026-12-01 | round 2 CD-04 (151a3e8, 7a3108d); amended 2026-12-01 by A117 (`Way::runs_here`) |
| A33 | **What one job leaves on the machine for another is named once, in `programs/`**, beside the program that reads it (`programs/dnsmasq.rs`: the pool's fixed-address files and `fixed_addresses`, name lookup's files and `home.arpa`; `programs/nft.rs` `DOORS`; `programs/hostname.rs`; `programs/wpa.rs`, `programs/nmcli.rs`). Jobs never import jobs. Extends A23 **Amended 2026-12-01 (batch 5):** the guest network's names (`programs::hostapd::GUEST_BRIDGE`, `GUEST_SUFFIX`, `programs::nft::GUEST`), the address pool's own dnsmasq unit and no-pool drop-in (`programs::dnsmasq`), and chrony's drop-in the time server writes and the address pool reads (`programs::chrony`) are named the same way. | `packages/router/src/programs/dnsmasq.rs`; `packages/router/src/programs/nft.rs` `DOORS` | 2026-12-01, amended 2026-12-01 (batch 5) | round 2 NW-04, CD-03 (960c01e, 7a3108d); amended 2026-12-01 by A139 (a test reads every job; the registry readers pinned, O26) |
| A34 | **Time windows are written for the clocks the kernel uses.** nftables' `meta day` is judged on the kernel's day clock (UTC unless the battery clock keeps local time), `meta hour` in UTC; access rules ask `date +%z` when the zone is not UTC and cut each window at every midnight of the three clocks (`packages/router/src/clock.rs` `week_spans`, `jobs/access_rules`). After a daylight-saving change the rules are an hour off until applied again (said in the plan) | `packages/router/src/clock.rs` `week_spans` | 2026-12-01 | round 2 NW-03 (11a4085) |
| A35 | **Wildcard blocklists use a dnsmasq drop-in with a restart** (amends A24's list of files): a list whose names cover everything under them is written as `local=/<name>/` in `/etc/NetworkManager/dnsmasq-shared.d/wick-blocklist.conf`; a change restarts the home network (high impact); exact-name lists stay in the hosts folder (low impact) (`jobs/blocklist/dnsmasq_hosts.rs`). To verify on the board with A24 | `packages/router/src/jobs/blocklist/dnsmasq_hosts.rs` | 2026-12-01 | round 2 NW-13 (80ee29a) |
| A36 | **Fixtures are cleaned by a script and checked by shape.** `scripts/sanitize-fixtures.py` (standard library, report first, run with `python3 -I`; the owner's private pairs, kept outside the repository, are applied first) and the test `programs::private_values`, which never needs a private value written down | `scripts/sanitize-fixtures.py`; `packages/router/src/programs/mod.rs` `private_values` | 2026-12-01 | round 2 WB2-20, DP-11 (2e81215, 6da6de5, dcadf95) |
| A37 | **Fail-closed guard.** If the guard's kept table file is there but cannot be read or will not load, or the guard's own settings file cannot be used, a built-in fail-closed table of the same name goes up instead (loopback, `br-wick`, Tailscale and its door, DHCP and DHCPv6 replies, RFC 4890 ICMPv6; home keeps the internet; nothing new comes in), journaled (`jobs/gatekeeper/nftables.rs` `FAIL_CLOSED`, `server/src/boot.rs` `put_back_guard`) | `packages/router/src/jobs/gatekeeper/nftables.rs` `FAIL_CLOSED`; `server/src/boot.rs` `put_back_guard` | 2026-12-01 | docs/standard.md B-02; round 2 WB2-01 (c1e5cc9, d5db051); amended 2026-12-01 by A102 (the install's first guard and its fallback replace the fail-closed table; NetworkManager never needs them) |
| A38 | **Apply mode waits for the guard.** In apply mode a high-impact plan of any job but the guard waits (Apply is off, with the reason and a link) while `table inet wick_gatekeeper` is not running with its drop policy, read as a machine fact (`boot::guard_on_machine`), unless `wickd.json` says `"without_wicks_firewall": true` (owner-only; no agent writes that file). It holds for the owner, agents, schedules and boot alike (`lifecycle.rs` `waits_for_the_guard`). In apply mode every page says so while the guard is not running (`Lifecycle::guard_banner`); observe mode leaves it to the gatekeeper's page. Adoption still never turns the gatekeeper on | `server/src/lifecycle.rs` `waits_for_the_guard`, `guard_banner` | 2026-12-01 | round 2 WB2-01, NW-06, D-08 (d5db051, eeccba6) |
| A39 | **Job facts on the declaration.** What a restart does to a job's work, which card of wickd's own facts its page shows, and what wickd does after its plan is kept are fields of `About` (`wickd: FromWickd { at_restart, card, after_keep }`); the server matches on them and never on job ids, and a test fails if a job id comes back as a string in `boot.rs`, `lifecycle.rs` or `pages.rs` (`core/src/job.rs`) | `core/src/job.rs` `FromWickd` | 2026-12-01 | round 2 CD-01 (c1e5cc9) |
| A40 | **Admin doors by connection.** The admin doors answer only loopback, the home connections and the tunnels named for them, by input interface, whatever address is knocked on; Tailscale is named at first, WireGuard only by the owner's choice (`jobs/gatekeeper/nftables.rs` `input`) | `packages/router/src/jobs/gatekeeper/nftables.rs` `input` | 2026-12-01 | round 2 WB2-02, WB2-11, J-03 (2b60002) |
| A41 | **Zones by name, uplinks by machine fact.** Every connection is zoned by name (no wildcard); the uplink zone in the table is the owner's list plus every connection a default route leaves by in any table now; NAT follows the same fact (`firewall::roads_out`, `gatekeeper::uplink_connections`) | `packages/router/src/firewall.rs` `roads_out`; `packages/router/src/jobs/gatekeeper/mod.rs` `uplink_connections` | 2026-12-01 | round 2 NW-02, B-10 (2b60002, e2efbc6) |
| A42 | **The guard is a machine fact.** A job that must know whether the router is guarded reads `nft -j list ruleset` and asks `firewall::guards_inbound` (table `inet wick_gatekeeper`, input and forward policy drop), never the gatekeeper's settings | `packages/router/src/firewall.rs` `guards_inbound` | 2026-12-01 | A23; round 2 WB2-01 (e2efbc6) |
| A43 | **Local names are high impact, and never wickd's.** Writing the local names file is rated high (a redirect for the whole home); wickd publishes the names its pages answer to (`hostnames`) in `/run/wick/admin-names` at start, through its own declaration (`server/src/listen.rs` `PUBLISH`), and name lookup refuses a local name equal to one | `server/src/listen.rs` `PUBLISH` | 2026-12-01 | round 2 WB2-13, D-07 (53fd963, f71302d) |
| A44 | **Privilege separation.** wickd, which faces the network, runs as the user `wick` with no capabilities; a small root helper (`wickd helper`, same binary, its own unit) runs each declared program and changes each declared file for it over `/run/wick/helper.sock` (0660, group `wick`). It trusts no declaration it is sent: it looks the way up in its compiled-in list and re-checks; refuses unit, dnsmasq and sysctl content that would make root run something; runs argv only; journals every change in its own root-only keyed journal. The `privilege` prefix is gone. Closes O2, O15 (`server/src/helper.rs`, `packages/router/src/linux.rs` `Powers`) **Amended 2026-12-01 (batch 5, A94):** the helper also guards SSH's and rsyslog's files: an sshd drop-in may set only `AuthorizedKeysFile`, `PasswordAuthentication`, `KbdInteractiveAuthentication`; a wick key file only plain keys (no `command=` or other options); an rsyslog file only `omfwd` lines (`server/src/helper.rs` `services_problem`). Its unit's writable folders are one sorted list per line, derived from the declarations by a test. | `server/src/helper.rs`; `packages/router/src/linux.rs` `Powers` | 2026-12-01, amended 2026-12-01 (batch 5) | round 2 WB2-04 (378e60d, d5db051) |
| A45 | **Looks run outside the lifecycle lock, and the web server's thread never waits for it.** A look runs on a copy of the job with nothing locked and its answers are replayed into the job, one look per job at a time; every page reads the lifecycle on a blocking thread, the layouts and every job's declaration are kept on `Wick` from start, and journal lines go through `Wick::note` (amends A20; `lifecycle.rs` `order_look`/`take_look`, `main.rs` `look_first`, `pages.rs` `render`) | `server/src/lifecycle.rs` `order_look`, `take_look`; `server/src/main.rs` `look_first` | 2026-12-01 | round 2 WB2-07 (41cd31d, eeccba6) |
| A46 | **A plan belongs to the token that proposed it** (amends A17) | `server/src/lifecycle.rs` `same_token_as` | 2026-12-01 | round 2 WB2-09, E-03 (41cd31d) |
| A47 | **The router's folders are fixed.** On the real machine the settings folder is `/etc/wick` and the state folder `/var/lib/wick` (`machine::SETTINGS_FOLDER`, `STATE_FOLDER`); other folders are refused at start; the simulated machine takes any. **Amended 2026-12-01 (5110af8):** observe mode, which writes no job file, may use a test folder on the router, with a notice that the jobs still read their own folders (a read-only try-out as a normal user, `docs/judging/round2-board.md`); apply mode and the boot put-back still refuse it (`server/src/main.rs` `folders_problem`). Declarations spell the paths (a static pattern cannot be built from a constant), so a test ties every file the jobs keep for wickd, the backup job's 27 settings files and its restored folder among them, to the two constants **Amended 2026-12-01 (batch 5):** the usage job's monthly history lives in the state folder, `/var/lib/wick/usage` (owner-only), made by the helper's unit. | `packages/router/src/machine.rs` `SETTINGS_FOLDER`, `STATE_FOLDER` | 2026-12-01, amended 2026-12-01 (batch 5) | round 2 CD-02 (fa7e1de, 8d52574) |
| A48 | **One gate script, a compiler check, a supply-chain policy** (process). `scripts/check.sh` (the compiler, format, lints, tests, the board build with a size budget and a fixture check, `cargo deny`/`cargo audit` when installed), CI running it, `[workspace.lints]` (no unsafe, no unwrap/expect), `deny.toml`. `rust-toolchain.toml` says channel `stable` and the script refuses any rustc but `RUST_VERSION` (1.100.0): an exact channel would be a rustup toolchain of its own without the board's target | `scripts/check.sh`; `rust-toolchain.toml`; `deny.toml` | 2026-12-01 | round 2 DP-01, M-02, M-04, CD-11 (fa7e1de, e534172) |
| A49 | **A schedule approval binds file content.** A file write is kept as `write <path> (content <BLAKE2b-256, 128 bits>)`; other content does not run and the owner is told; old approvals without a hash wait for the owner (`server/src/schedule.rs`) | `server/src/schedule.rs` | 2026-12-01 | round 2 WB2-14 (26eee26) |
| A50 | **A restore is a set of proposals.** Restoring never writes a settings file the owner kept: it leaves each job's restored settings in `/etc/wick/restored/<job>.json`, which no job reads and `wickd apply-kept` never reads; each job's settings then go through that job's own check, plan, apply and keep. Restore, close and forget are low impact (`jobs/backup/mod.rs` `restore_step`, `jobs/backup/restored.rs`) **Extended 2026-12-01 (batch 5, A96):** a factory reset is the same: each other job's defaults left in the waiting room as proposals, never a wipe. | `packages/router/src/jobs/backup/mod.rs` `restore_step`; `packages/router/src/jobs/backup/restored.rs` | 2026-12-01, amended 2026-12-01 (batch 5) | A29; round 2 WB2-03 (5ce0488, 2377f6a) |
| A51 | **A job that touches other jobs' files names each one**: never a `*` in the settings folder, where it would cover `wickd.json`; a test ties the list to the registry (`jobs/backup/mod.rs` `READS`) | `packages/router/src/jobs/backup/mod.rs` `READS` | 2026-12-01 | round 2 WB2-17, D-08 (5ce0488) |
| A52 | **A probe's time limit is one deadline**, from the first byte sent to the last byte read (the job's parameter); no read may wait past it (`packages/router/src/probe.rs`) | `packages/router/src/probe.rs` `time_left` | 2026-12-01 | round 2 WB2-19, L-03 (00ccdfe) |
| A53 | **Signatures are required on apt's command line**: every apt-get wick starts says `AllowUnauthenticated=false`, `AllowInsecureRepositories=false`, `AllowDowngradeToInsecureRepositories=false`; an upgrade is refused while any package source turns signature checks off or cannot be read (`jobs/software/apt.rs`) | `packages/router/src/jobs/software/apt.rs` `UPGRADE_WORDS` | 2026-12-01 | round 2 M-06 (9cfb5ef) |
| A54 | **How far a layout goes.** A layout chooses the menu (sections, items, order, labels in the old product's words), which jobs an old page held and in what order (`also` parts, with the old words, the section and the fields it showed), settings or state per place (`shows`), the first page's jobs (`home`) and old names for fields (`words`). It does not change what a job's page draws, how a change is checked or planned, the frame shapes or the theme tokens. An owner's bad layout file is skipped with a warning shown on every page, never stops the admin pages (`packages/router/src/layout.rs`, `server/src/main.rs` `load_layouts`) | `packages/router/src/layout.rs`; `server/src/main.rs` `load_layouts` | 2026-12-01 | round 2 UI-11 (4320746, f71302d) |
| A55 | **Places.** An old menu item that held several jobs is one page (`/old/<layout>/<n>`): each part under the old page's words, with its job's form or "now" card and a link to the job's whole page; each part's form makes its own plan, never one across jobs (`server/src/pages.rs` `place_page`) | `server/src/pages.rs` `place_page` | 2026-12-01 | round 2 UI-01, UI-02 (e9d99b6) |
| A56 | **Menus show what exists.** Items with no job are not drawn; each layout has one list, "Not in wick-router (n)", with every such item and its reason (`/old/<layout>`); a sub-page item folds under its parent until it or a sibling is open (`server/src/html.rs` `menu`, `folded`) | `server/src/html.rs` `menu`, `folded` | 2026-12-01 | round 2 UI-10 (e9d99b6) |
| A57 | **A job's page starts with its "now" card**; the status page and state places show each job's first card (`core/src/node.rs` `first_card`) | `core/src/node.rs` `first_card` | 2026-12-01 | round 2 UI-08 (e9d99b6) |
| A58 | **Suggestions across jobs.** A job's page may link to another job's page with one line suggested for one of its list settings (`Action::Suggest`, `GET /c/<job>?add=<key>&line=<line>`); the line is only written into the form, nothing is checked or planned until the owner sends it (`core/src/action.rs`, `pages.rs` `suggested`) | `core/src/action.rs` `Action::Suggest`; `server/src/pages.rs` `suggested` | 2026-12-01 | round 2 UI-07, A23 (7f96619) |
| A59 | **"What changes" on every ready plan.** Settings old to new (a fresh copy of the job loaded with the plan's settings) and each written file's lines taken out and added, secrets hidden on both sides; on the plan page and in an agent's propose reply (`core/src/screen.rs` `changed_fields`, `file_changes`; `server/src/mcp.rs` `what_changes`) | `core/src/screen.rs` `changed_fields`, `file_changes`; `server/src/mcp.rs` `what_changes` | 2026-12-01 | round 2 UI-05, E-02 (e9d99b6, 9e628be) |
| A60 | **Lists drawn as rows stay lines underneath.** A job opts in with `Field::rows(&[...])`; the server joins rows back into lines before the job sees them; the plain-lines box wins when changed. Door forwarding, the address pool's fixed addresses, access rules and the timetable use it (`pages.rs` `rows_to_lines`) | `server/src/pages.rs` `rows_to_lines` | 2026-12-01 | round 2 UI-07 (dee2d13, 9e628be) |
| A61 | **The undo notice comes from the journal**: the newest `undo, because …` line the owner did not ask for, with its plan's `apply <job>` line, shown once per browser within 24 hours; the lifecycle keeps no new state (`pages.rs` `last_undo_by_itself`) | `server/src/pages.rs` `last_undo_by_itself` | 2026-12-01 | round 2 UI-04 (e9d99b6) |
| A62 | **The parity list in the app is the layouts' lists**: `docs/parity.md` is not built in; each layout's "Not in wick-router" list is the in-app answer, with reasons; the glossary and the intro chapter are built in | `server/src/pages.rs` `GUIDE_PAGES` | 2026-12-01 | round 2 UI-16, DP-06 (e9d99b6) |
| A63 | **Boot and privilege separation are one design.** The root helper starts first, before `network-pre.target`, with no default dependencies, `Type=notify` (ready once its socket listens) and every missing declared folder made before its sandbox (existing folders untouched); both `wickd apply-kept` stages and wickd run as `User=wick` through it, so the settings boot saves are wickd's to read, each with wickd's sandbox; the stage and the helper's socket are command-line arguments in the units (`--stage`, `--helper`), not an environment variable or a `wickd.json` key someone may forget. A test checks the order and the hardening of all four units (`server/systemd/`, `server/src/cli.rs`, `boot.rs`) | `server/systemd/`; `server/src/cli.rs`; `server/src/boot.rs` | 2026-12-01 | round 2 integration (d5db051, f71302d) |
| A64 | **A start at boot leaves out what it cannot read.** `Lifecycle::start_at_boot` leaves out a job whose settings file cannot be read or loaded, journaled, and the rest go on; it adopts and writes nothing before the network. Serving still stops on such a file: wickd does not guess (`lifecycle.rs` `Loading`) | `server/src/lifecycle.rs` `start_at_boot` | 2026-12-01 | round 2 WB2-01 (d5db051) |
| A65 | **Wrong passwords are journaled once a minute per address**: the first as it happens, the rest counted in one line when the minute is over (`pages.rs` `WrongPasswords`) | `server/src/pages.rs` `WrongPasswords` | 2026-12-01 | round 2 WB2-10 (eeccba6) |
| A66 | **Backups as files, through the backup job's plan.** `GET /backups/{name}` downloads a kept copy (sealed as text, or plain) through the backup job's own way; `POST /backups` takes a text file (multipart, within the request limit, CSRF) and only proposes the backup job's "add the pasted backup", so every check is the job's and nothing changes until the owner applies it; the owner's alone (`server/src/backups.rs`) | `server/src/backups.rs` | 2026-12-01 | round 2 UI-15 (8d52574) |
| A67 | **Handover plans** (closes O6 for jobs whose ways take part; amends A31). `Way::HANDOVER`, `Way::stop`, `Way::start`: one plan, the old way's stop steps (each marked `Step::way`, run, undone and recovered with the old way's declaration) then the new way's start; always high impact (the way choice is an advanced field); the concept looks beside the active way, asking each question once; a kept handover's file loads and the next look checks the machine. `Way::start` may refuse with reasons, so a move that cannot be made is never an empty plan that only renames the way (integration). Used by name lookup (plain DNS and DNS over TLS), the tunnel (WireGuard and Tailscale: Tailscale's stop is empty, and a test fails if any handover step stops, changes or logs it out) and the address pool (NetworkManager's pool and dnsmasq of its own: both stops empty, each start one step changing both sides, run with the joining way's declaration). The backup job offers the handover for restored settings naming another way | `core/src/job.rs` `Way::HANDOVER`, `Proposal::handover`; `packages/router/src/concept.rs` `take_over`; `packages/router/src/applier.rs`; `packages/router/src/jobs/address_pool/handover.rs`; `packages/router/src/jobs/tunnel/way_in_tests.rs` | 2026-12-01 | batch 5: names builder (2ae1640, 91cdbb6); integration; amended 2026-12-01 by A114, A115, A116 (each half under its own declaration; the pool's joint step is gone) |
| A68 | **`Way::make`**: a way fills in what it makes for the owner's new entries from what it read (a new tunnel end's public key from fresh random bytes), after `take` and before the checks; the secret half never enters settings and the plan makes it again from the same facts | `core/src/job.rs` `Way::make`; `packages/router/src/jobs/tunnel/wireguard_nm.rs` `make` | 2026-12-01 | batch 5: names builder (c7a1b2a) |
| A69 | **Forced DNS is name lookup's own table**, `inet wick_names`: home devices' name questions to other servers are redirected to the router (IPv4, UDP/TCP 53), DNS over TLS and QUIC (853) refused on request, loaded before the network at boot; IPv4 only until the board shows its name server answering a redirect's IPv6 address; DNS over HTTPS cannot be caught by port (said on the page) | `packages/router/src/jobs/name_lookup/forced.rs` | 2026-12-01 | batch 5: names builder (db6eb4b) |
| A70 | **DNSSEC by the way's own validator; wick writes the root's trust anchors** (IANA's KSK-2017 20326 and KSK-2024 38696, kept beside each other until IANA ends one): dnsmasq `dnssec` when `dnsmasq --version` lists DNSSEC, or resolved `DNSSEC=yes` with `/etc/dnssec-trust-anchors.d/wick.positive`; only with a set clock and the clock's time servers by address (NW-14) | `packages/router/src/jobs/name_lookup/dnsmasq_common.rs` `ROOT_ANCHORS`, `dnssec_lines` | 2026-12-01 | batch 5: names builder (db6eb4b) |
| A71 | **One-time secrets are wickd's to show** (`WickdCard::NewTunnelEnd`): written by a plan, 0600, under `/run`; shown once by wickd after re-authentication, never before Keep, never to an agent (no token reaches the route), with `Cache-Control: no-store`; removed through the root helper with the writing way's declaration; journaled without the secret | `server/src/new_end.rs`; `packages/router/src/jobs/tunnel/new_end.rs` | 2026-12-01 | batch 5: names builder (c7a1b2a) |
| A72 | **More home networks are NetworkManager bridges in shared mode**: each `wick-net-<name>` on `br-<name>` (`ipv4.method shared`, IPv6 off, spanning tree off) with NetworkManager's own pool, name server and NAT; each VLAN port a profile `wick-vlan-<id>` (`vlan<id>`) made a port of a network's bridge. The allowances delete only `wick-net-*` and `wick-vlan-*`, so `wick-lan` and the uplink's profile can never be deleted. Bonding is not planned on this board (one built-in and one USB cable port; IEEE 802.1AX needs an LACP switch); on a router with more ports it would be another way of the home network | `packages/router/src/jobs/home_network/nm_bridge.rs`; `packages/router/src/programs/nmcli.rs` `ADD_NETWORK`, `ADD_VLAN` | 2026-12-01 | batch 5: lan builder (08523c7); amended 2026-12-01 by A118 (the routed way) |
| A73 | **DHCP options are named, checked and per network**: only `router`, `dns`, `domain`, `ntp`, `tftp-server`, `boot`, never by number (252 WPAD, 121 classless routes / TunnelVision); one drop-in for every shared dnsmasq, each line limited by the bridge's tag; checked with `dnsmasq --test` on a copy; a change restarts only the networks whose lines changed; high impact. Lines wick adds from machine facts (option 42 while the time server runs, A98) go after a mark and are never read back as the owner's | `packages/router/src/jobs/address_pool/options.rs` | 2026-12-01 | batch 5: lan builder (e40af3d); integration (05eef76) |
| A74 | **The address pool's handover keeps NetworkManager for everything but lending**: to dnsmasq of its own, NetworkManager keeps the bridge, NAT, names and IPv6 announcements; `dhcp-ignore=tag:<bridge>` in `wick-no-pool-<bridge>.conf` silences its DHCP there; `wick-dnsmasq@<bridge>` runs `port=0` and names the router as name server; fixed addresses and NetworkManager's leases are carried across; one high-impact step, undone whole. Offered only for `wick-lan` on `br-wick` (A33); to verify on the board first (two dnsmasq on port 67) | `packages/router/src/jobs/address_pool/handover.rs` | 2026-12-01 | batch 5: lan builder (e40af3d); integration (c7ea7a5); amended 2026-12-01 by A116 (two halves, each its own way's) |
| A75 | **A plan that rebuilds a home bridge restarts what was bound to it**: hostapd for each access point in it (a guest Wi-Fi name's interface restarts its radio's unit, `hostapd::unit_interface`) and the address pool's own dnsmasq when it runs there; every job that brings the home profile up does it (`SharedHome::restart_commands`, IPv6, the home network) | `packages/router/src/programs/dnsmasq.rs` `SharedHome::restart_commands`; `packages/router/src/programs/hostapd.rs` `restart` | 2026-12-01 | batch 5: lan builder; integration (85c63bb) |
| A76 | **The radio's capability flags come from `iw phy`** (closes O21): `ht_capab`, `vht_capab` and the HE lines write each flag of the board's working template only when the radio reports its bit, never a flag beyond the template; on the board's radio the result equals the template (tested), so nothing changes there | `packages/router/src/jobs/wireless_network/hostapd.rs` `ht_flags`, `vht_flags`; `packages/router/src/programs/iw.rs` `BandAbilities` | 2026-12-01 | batch 5: wifi builder (79e6ad9) |
| A77 | **The guest Wi-Fi goes on the air only behind its wall**: the wireless job reads two machine facts (the guest bridge exists; `table inet wick_guest` is loaded) and the guest job refuses to take its wall down while an access point is in the guest bridge; fail closed both ways. The guest BSSID is named by wick (inside the radio's address mask, or locally administered), never left to hostapd | `packages/router/src/jobs/wireless_network/hostapd.rs` `check_guest_parts`, `guest_bssid`; `packages/router/src/jobs/guest_network/mod.rs` | 2026-12-01 | batch 5: wifi builder (79e6ad9, a1f69a6) |
| A78 | **802.11r is FT-PSK with `ft_psk_generate_local` only**; FT-SAE and FT-EAP need key-holder lists between access points and are refused with that reason until a second one exists. 802.11k and v are plain switches | `packages/router/src/jobs/wireless_network/mod.rs` `check_roaming` | 2026-12-01 | batch 5: wifi builder (79e6ad9) |
| A79 | **A transient request field for an action with no undo** (the Wi-Fi survey, Wake-on-LAN, a usage snapshot, like System's reboot): never stored, a change of its own, rated by its declaration; part of the answer to O20 for these actions | `packages/router/src/jobs/wireless_network/mod.rs` `survey`; `packages/router/src/jobs/devices/mod.rs` | 2026-12-01 | batch 5: wifi and services builders |
| A80 | **A provider VLAN is a way parameter, not a way** (`vlan_id` on the cable and PPPoE ways): one wick-written profile `wick-uplink-vlan`, the port's own profile keeping only the link. **PPPoE is a way of the uplink** (`pppoe`), adopted where a PPPoE profile runs; its secrets live only in a 0600 keyfile and the job's file. MAC clone and MTU are way fields and parameters | `packages/router/src/jobs/uplink/port.rs`; `packages/router/src/jobs/uplink/pppoe.rs` | 2026-12-01 | batch 5: uplink builder (1db59dd) |
| A81 | **Prefix delegation is a mode of the one IPv6 way** (`delegated`: `ipv6.method shared`), and one network has one announcer: dnsmasq stops announcing when NetworkManager does. NetworkManager's announcements then name the router as the only name server (`ipv6.dns` = the router's local address, `ipv6.ignore-auto-dns yes`), because for shared IPv6 it copies the uplink's (NetworkManager 1.46 `nm_device_copy_ip6_dns_config`) and home lookups would pass the router's name server and blocklist | `packages/router/src/jobs/ipv6/nm_dnsmasq.rs` `dns_wanted` | 2026-12-01 | batch 5: uplink builder (f3fbf2c); integration (f771dbf) |
| A82 | **IPv6 doors mark, the gatekeeper accepts** (amends A22): door forwarding's `pinholes` chain at `filter - 10` sets `ct mark | PINHOLE_MARK` on an allowed new connection; the gatekeeper's forward chain at `filter`, after replies and the unique-local drops, accepts the mark; a test builds both tables from their plans and checks value, hook and order | `packages/router/src/jobs/door_forwarding/nftables.rs`; `packages/router/src/jobs/gatekeeper/nftables.rs` `forward` | 2026-12-01 | batch 5: uplink and firewall builders (0f7a711, 6c91fe6); integration (f771dbf) |
| A83 | **No conclusion from an unread source** (BD-05): a page never states a fact drawn from a source it could not read; it says "not known" and why, and a plan that would be built from it is refused. A missing file is a fact; a failed read is not | the six firewall jobs; `packages/router/src/jobs/address_sharing/mod.rs` | 2026-12-01 | batch 5: firewall builder (e97e523 and on) |
| A84 | **Road marks** (closes O17): the gatekeeper's `marks` chain (`prerouting`, priority `mangle`, policy accept) sets only `ROAD_MARK_MASK` bits (`meta mark set meta mark & 0xf8ffffff \| <road>`), only on inside connections' traffic, never for the router's own networks; road rules match `mark road N` as `fwmark RoadMark::with_mask()`; a road may carry one kill switch ("only <connection>"); stateless, no `ct mark` save and restore | `packages/router/src/jobs/gatekeeper/nftables.rs` marks chain; `packages/router/src/jobs/road_rules/iproute2_rules.rs` | 2026-12-01 | batch 5: firewall builder (6c91fe6, eee5595); amended 2026-12-01 by A120 (one mask for every mark) and A141 (marks by hardware address) |
| A85 | **Sites for one device** (closes O18): the access rules job writes its own dnsmasq drop-in (`wick-access.conf`, `nftset=` lines) filling timeout sets in `wick_access`, and a reject for that device only; the sets forget after a parameter (a day); limits said on the page (encrypted DNS on the device, shared CDN addresses, only after a lookup) | `packages/router/src/jobs/access_rules/nftables.rs` | 2026-12-01 | batch 5: firewall builder (94de35f) |
| A86 | **One owner of the way in**: a forward rule may never accept from the uplink (or `any`); an accept whose from is not a zone is held to the inside connections. Doors in, IPv4 and IPv6 pinholes, are door forwarding's | `packages/router/src/jobs/gatekeeper/rules.rs` `check_lists` | 2026-12-01 | batch 5: firewall builder (6c91fe6) |
| A87 | **Owner zones by interface name**, behaving like home, like guests, or isolated (cameras, smart plugs: the guests' rules under their own word); a home-like owner zone never reaches the admin doors. The gatekeeper's first start puts `br-wick` in home, `br-guest` in guest, and each other shared bridge in an isolated zone of its own (never in home by its NetworkManager table alone); a new network is turned away until named (fail closed) | `packages/router/src/jobs/gatekeeper/rules.rs` `NamedZone`, `ZoneKind`; `packages/router/src/jobs/gatekeeper/mod.rs` `first_settings` | 2026-12-01 | batch 5: firewall builder (6c91fe6); integration (85c63bb) |
| A88 | **Downloaded address lists** only from an `https://` address the owner names (no built-in country source), fetched by a low-impact plan of their own into `/var/lib/wick-gatekeeper/<name>.download`, used only after the next plan has read every line (one bad line refuses the list); size and time caps are parameters | `packages/router/src/jobs/gatekeeper/rules.rs` `Feed`, `read_download` | 2026-12-01 | batch 5: firewall builder (6c91fe6, 44e341b) |
| A89 | **Lines kept as written**: the owner's list settings (zones, rules, roads, address lists, sites, rewriting rules, one-to-one; network and VLAN lines) are stored as the line the owner wrote and read back through the same parser (`try_from = "String"`): one parser for the form and a hand-edited file, and about 30 KB less binary than struct serde | `packages/router/src/jobs/gatekeeper/rules.rs`; `packages/router/src/jobs/home_network/mod.rs` | 2026-12-01 | batch 5: firewall and lan builders (2d3677d, 3aca5cd) |
| A90 | **Logged drops**: `log prefix "wick-drop <tag>: "` behind a `limit rate`, read back from `journalctl -k -o json` (kernel lines, this boot); an unreadable journal is "not known"; the journal rotates, so no disk fill | `packages/router/src/programs/nft.rs` `drop_log` | 2026-12-01 | batch 5: firewall builder (6c91fe6) |
| A91 | **wickd is a declared program for small jobs no board program does**: `/usr/local/bin/wickd wake <MAC> <broadcast>` and `wickd usage-snapshot <months>`, an allowance in the way's declaration, run through the root helper like any program; a snapshot's words never change, so a schedule's approval (A49) fits every night | `packages/router/src/programs/wickd.rs` | 2026-12-01 | batch 5: services builder (6672fd9, 2a50348) |
| A92 | **Listen first, adopt later** (BD-06): wickd binds its checked listeners before the lifecycle starts; a first start adopts nothing before it serves: each job with no settings file is adopted the first time it is looked at, or in the background once wickd listens, one job per turn of the lock. Measured on the simulated board: 0 looks before serving (it was 359), 463 looks after, in about 0.3 s | `server/src/main.rs` `serve_forever`, `adopt_in_background`; `server/src/lifecycle.rs` `adopt_one` | 2026-12-01 | batch 5: services builder (f92edad); integration (ad013fb) |
| A93 | **One version text** (BD-07): the crate version plus the commit `packages/router/build.rs` records, for `wickd --version`, the System and Software pages and MCP's `serverInfo` | `packages/router/src/programs/wickd.rs` `version`; `packages/router/build.rs` | 2026-12-01 | batch 5: services builder (f92edad) |
| A94 | **The helper guards SSH's and rsyslog's files** (amends A44): sshd and rsyslog run as root and can be told to run programs, so only the few lines wick writes pass | `server/src/helper.rs` `services_problem` | 2026-12-01 | batch 5: services builder (693fcad, 0b2e96f) |
| A95 | **Traffic shaping's own table, `wick_shaping`** (A22): per-device policers and DSCP rules, never a packet mark; priority classes are the CAKE way's own setting (A30), CAKE's own default kept for older files | `packages/router/src/jobs/traffic_shaping/table.rs` | 2026-12-01 | batch 5: services builder (859fe26) |
| A96 | **Factory reset is a restore of defaults** (extends A50): each other job's defaults as proposals in the waiting room, only where the kept settings differ; never a wipe; low impact itself | `packages/router/src/jobs/backup/mod.rs` | 2026-12-01 | batch 5: services builder (fffae6a) |
| A97 | **wickd's self-update needs a pinned Ed25519 key** and is refused while there is none (design in `programs::wickd::RELEASE_SIGNING_KEY`'s comment and the Software guide) | `packages/router/src/programs/wickd.rs` `RELEASE_SIGNING_KEY` | 2026-12-01 | batch 5: services builder (0c4413d) |
| A98 | **The time server is its own job** (the 28th): chrony's `allow` per named home subnet, never chrony's `local` (a board with no battery clock must not serve 1970). While it serves, the address pool tells devices to ask the router for the time (DHCP option 42, read from the machine, A73); the gatekeeper's home zones already reach UDP 123, guests and isolated zones do not | `packages/router/src/jobs/time_server/chrony.rs`; `packages/router/src/programs/chrony.rs` | 2026-12-01 | batch 5: services builder (f162464); integration (05eef76) |
| A99 | **Personal data stays opt-in**: the connection list is off until the owner turns it on; the monthly history is per connection, never per device | `packages/router/src/jobs/usage/mod.rs` | 2026-12-01 | batch 5: services builder (2a50348) |
| A100 | **Live graphs are wickd's page** (`/graphs`, owner only): readings kept in memory only while someone watches, inline SVG, a meta refresh, no JavaScript | `server/src/graphs.rs` | 2026-12-01 | batch 5: services builder (7cb3889) |
| A101 | **Watched put-back while running**: a job whose work can vanish without a restart declares `AtRestart::PlannedAgain { watched: true }` (traffic shaping: a PPPoE login makes `ppp0` again); once a minute wickd looks at it and, only when the plan from its kept settings is not empty, applies and keeps it as at boot. Never in observe mode, while blocked or while a change waits for Keep; nothing is journaled or stored as a plan otherwise. Not O19: it puts back what the owner kept, it decides nothing new | `server/src/boot.rs` `put_back_watched`; `server/src/main.rs` `tick_forever` | 2026-12-01 | integration (b83b5f3) |
| A102 | **wick's first guard, with a fallback under it** (amends A37; round 3 WB3-01, WB3-02; lock-out safety at integration). The install ships two static default-deny tables, root's, in `/usr/lib/wick/`: the first guard (`FIRST_GUARD`) and the even smaller fallback guard (`FALLBACK_GUARD`: loopback, replies, `br-wick`, `tailscale0` and its UDP door, DHCP and DHCPv6 client replies, ICMP and ICMPv6 essentials, the plainest nft syntax). `wick-first-guard.service` loads the fallback, then the first guard over it (each `nft -f` is all or nothing), as root, before the network, in every mode, reading nothing of wick's. **NetworkManager waits for it but never needs it** (`After=` + `Wants=`, never `Requires=`, `BindsTo=` or `Requisite=`; a test reads every unit): if a guard will not load, the board still comes up guarded, and if neither does it still comes up reachable over Tailscale, never only from the console. The gatekeeper adopts either as on and says which runs; the kept rules replace it in one step; boot leaves it whenever the kept guard is missing, unreadable, will not load or its settings cannot be used; only `"without_wicks_firewall": true` with no kept table takes it down. Both files must pass `nft -c -f` on the board (nft 1.0.9) before the units are enabled | `packages/router/src/jobs/gatekeeper/nftables.rs` `FIRST_GUARD`, `FALLBACK_GUARD`; `server/systemd/wick-first-guard.service`, `NetworkManager.service.d/wick-first-guard.conf`; `server/src/boot.rs` `put_back_guard` | 2026-12-01 | round 3 trust (13a1d53); integration (ec7f6e6) |
| A103 | **The guard is put back in every mode**: observe mode changes nothing at run time, but at boot the kept guard is loaded (the owner kept it); everything else waits for apply mode | `server/src/boot.rs` `apply_kept` | 2026-12-01 | round 3 trust D-T2 (13a1d53) |
| A104 | **The root helper reads no file of wick's to start**: its limits are `--set key=value` on its root-owned unit's command line (`helper::PARAMETERS`); a typo in a file wick can change never stops root, and wickd cannot loosen root's limits | `server/src/helper.rs` | 2026-12-01 | round 3 trust D-T3, WB3-02, WB3-07 (13a1d53) |
| A105 | **No link someone else made, for wickd and root alike** (extends D-T4): every read, write and removal (`linux.rs`, the helper, wickd's own `files.rs`) looks along the path with `lstat` and follows a link only when root made it in a folder only root can change; a file read is a plain file with one name, opened `O_NOFOLLOW`, checked by `/proc/self/fd`; a write or removal holds its folder open and names the file through `/proc/self/fd/<n>/` on Linux, so a folder swapped for a link mid-write cannot send it elsewhere. The helper journals each change (plan word `root`) before running it and refuses when it cannot | `packages/router/src/no_links.rs`; `server/src/helper_files.rs`; `server/src/helper.rs` | 2026-12-01 | round 3 trust D-T4, WB3-06 (13a1d53); integration (0f535bc) |
| A106 | **Content checks read a file the way its program does** (spaces around `=`, case, quotes, leading `-`, continuation lines); SSH keys only for a person's account (id 1000 or more) | `server/src/helper_content.rs` | 2026-12-01 | round 3 trust D-T5, WB3-05 (13a1d53) |
| A107 | **"What changes" hides secrets at the source**: every secret a command marks, the job's secret settings before and after (kept with the plan, never shown), every setting named like a secret, and in a file holding a secret every setting the new file drops; pages and MCP both show `Lifecycle::file_changes` | `core/src/screen.rs` `file_changes_hiding`; `core/src/plan.rs`; `server/src/lifecycle.rs` `file_changes` | 2026-12-01 | round 3 trust D-T6, WB3-03, NW3-02 (3156bbb); integration (2a37947) |
| A108 | **No page holds a backup's text; sealing a copy is high impact**: a page is also what an agent's look reads | `packages/router/src/jobs/backup/gpg.rs`, `mod.rs` `shown_card` | 2026-12-01 | round 3 trust D-T7, WB3-04 (474d7cb) |
| A109 | **Turning on a personal-data view is high impact** (the connection list, an advanced field) | `packages/router/src/jobs/usage/mod.rs` | 2026-12-01 | round 3 trust D-T8, WB3-08 (058238c) |
| A110 | **The per-source login pause stays for passwords** (BB3-02): it is temporary, counted before hashing, and the owner can log in from another address; a token naming a known token's id is still checked during a pause | `server/src/guard.rs` | 2026-12-01 | round 3 trust D-T9 |
| A111 | **No MAC in the login record; the self-signed certificate keeps its long life** (WB3-19): a MAC means nothing over Tailscale or behind a router; a pinned fingerprint does not age | `server/src/main.rs` | 2026-12-01 | round 3 trust D-T10 |
| A112 | **`wickd reset` erases wick's own stores by name** after the owner types `erase` (never following links, keeping the folders) and says what it cannot erase | `server/src/reset.rs` | 2026-12-01 | round 3 trust D-T11, WB3-12 (8128eef) |
| A113 | **The gatekeeper's round-3 rules**: forwarded doors only from the uplink to home, guest and the owner's zones; IPsec to home IPv6 on by default (RFC 6092 REC-21 to REC-24); turned-away lists also in an `output` chain; REC-3 in full; the whole tailnet left unmarked; drift includes chain hooks, policies and which chain a rule is in | `packages/router/src/jobs/gatekeeper/nftables.rs` | 2026-12-01 | round 3 trust D-T12 (1eae09a, f6be542) |
| A114 | **Every job with two ways hands over, or says why** (amends A31, A67): a way that cannot be moved to safely gives `Way::WHY_NO_HANDOVER`, and the page names every way that could run but is not offered, with its reason; the ways card badges such a way "not offered here" (`WayStatus::offered`). Round 3 hands over: uplink (3 ways), home network (routed), address pool, address sharing, traffic shaping, tunnel, name lookup, usage; wireless network, schedules and backup say why | `core/src/job.rs` `WHY_NO_HANDOVER`, `WayStatus::offered`; `packages/router/src/concept.rs` `not_offered_notes` | 2026-12-01 | round 3 ways (1045b3f); integration (4a28ec6, af2460a) |
| A115 | **The form carries the new way's fields; a move that runs nothing is refused**: each way beside draws its own fields (Advanced details, "Only for <way>"), read only with a handover; a value left as drawn is not the owner's choice; a handover whose stop and start run no command is refused unless the new way already does the job | `packages/router/src/concept.rs` `beside_fields`, `propose` | 2026-12-01 | round 3 ways, UI3-01 (1045b3f, 2d8d2a4) |
| A116 | **Each half of a handover changes only its own way's things** (amends A67, A74): the old way's stop and the new way's start each run, undo and recover under their own declaration; no way's `changes` hold another way's commands; a move that needs both sides is two steps with the gap said (the address pool's private seam is gone) | `packages/router/src/jobs/address_pool/nm_shared.rs`, `dnsmasq.rs` | 2026-12-01 | round 3 ways, CD3-03 (0ffcbb5) |
| A117 | **`Way::runs_here`: availability beyond needs** (amends A32): a way may say it cannot do the job on this machine from what it saw (a kernel module); a first start adopts the first available way that can; `in_use` stays a positive claim | `core/src/job.rs` `runs_here`; `packages/router/src/concept.rs` `adopt` | 2026-12-01 | round 3 ways, CD3-09 (c900878) |
| A118 | **The way out of shared mode** (amends A72): the home network's routed way (`ipv4.method manual` on `wick-lan`), reached after the address pool lends with its own dnsmasq and address sharing runs wick's table, each its own handover checked by machine facts; it keeps IPv4 forwarding at boot (`/etc/sysctl.d/90-wick-home-routed.conf`). Name lookup's settings and IPv6 announcements on a routed bridge are open (O25) | `packages/router/src/jobs/home_network/routed.rs` | 2026-12-01 | round 3 ways, NW3-01 (cfaffe7) |
| A119 | **Arrival marks** (amends A22, A84): load balancing's own table `inet wick_balance` marks each conversation with the uplink it arrived by (`ct mark`, bits `0xf0000000`) and copies it to the packet on replies; `fwmark` rules at the source rules' number + 8 | `packages/router/src/jobs/load_balancing/roads_back.rs` | 2026-12-01 | round 3 ways, NW3-10 (f7608e3) |
| A120 | **One mask for every mark wick uses** (amends A84, O17): `WICK_MARK_MASK = 0xff000000` holds road (`0x07000000`), pinhole (`0x08000000`) and arrival (`0xf0000000`), named once in `WICK_MARKS`, clear of Tailscale's `0x00ff0000`; a test reads every job's code and fails on a mark of its own, a mark outside the mask, a number in a mark rule, or overlapping marks; road rules refuse an owner's mark in any of these bits | `packages/router/src/firewall.rs` `WICK_MARKS`, `WICK_MARK_MASK` | 2026-12-01 | integration (dbccfbc) |
| A121 | **A tunnel in a road map of its own**: WireGuard's `route_table` 1 to 252 (not 52): its routes only there, never the default road, so a provider end with `0.0.0.0/0` carries only what road rules send | `packages/router/src/jobs/tunnel/wireguard_nm.rs` | 2026-12-01 | round 3 ways, NW3-08 (69b625f) |
| A122 | **WireGuard claims the tunnel job by its own profile**: up, or wick's file there and not parked; a handover away parks it (first line), so a Tailscale that keeps running never takes the job back | `packages/router/src/jobs/tunnel/wireguard_nm.rs` `in_use`, `PARKED` | 2026-12-01 | round 3 ways, UI3-01 (6c7b8cb) |
| A123 | **One-to-one NAT guards**: never the router's own uplink address, only a fixed (lent-for-good) address inside, never an outside address door forwarding forwards on | `packages/router/src/jobs/address_sharing/mod.rs` `check_rewrites` | 2026-12-01 | round 3 ways, WB3-10 (fd521d1) |
| A124 | **CAKE's Ethernet overhead**: 0 on an Ethernet line means CAKE's own 38 bytes, never `overhead 0` | `packages/router/src/jobs/traffic_shaping/cake.rs` `ETHERNET_OVERHEAD` | 2026-12-01 | round 3 ways, NW3-17 (c900878) |
| A125 | **One folder for every shared dnsmasq** (amends A24, A73): NetworkManager gives each shared network's dnsmasq the same `--conf-dir`, so a line wick writes there is either right for every network or names its network (`tag:`, `constructor:`, `ra-param=<bridge>`); a line that cannot (`listen-address`) is written only while no other shared network exists, refused otherwise both ways (the IPv6 job, and the home network job while IPv6 listens); a change to a file every network reads restarts every active shared network | `packages/router/src/programs/dnsmasq.rs` `OtherNetwork`, `restart_networks`, `IPV6_DROP_IN`; `packages/router/src/jobs/home_network/nm_bridge.rs` | 2026-12-01 | round 3 names 1, NW3-03, NW3-11 (66e59d2, c62bbf4); integration (252c2de) |
| A126 | **Every daemon file wick writes is checked line for line and read back in tests**: dnsmasq (`programs/dnsmasq_conf.rs`, per network, the address pool's files included), hostapd and chrony (`file_problems`): comments only on their own lines, each line one the daemon takes, read back into the same settings | `packages/router/src/programs/dnsmasq_conf.rs`, `hostapd.rs`, `chrony.rs` | 2026-12-01 | round 3 names 2 (2d31bd5); integration (26fb622) |
| A127 | **Forced DNS covers every inside network and IPv6**: IPv4 turned around to the network's own dnsmasq; IPv6 port 53 to other servers refused, so devices ask again over IPv4 | `packages/router/src/jobs/name_lookup/forced.rs` | 2026-12-01 | round 3 names 4, NW3-09 (c62bbf4) |
| A128 | **Rebinding protection on by default**: adopted on for a router wick never wrote for, the resolver's routed domains (`ts.net`) let through, the local domain always let through by name | `packages/router/src/jobs/name_lookup/mod.rs` `Settings::first` | 2026-12-01 | round 3 names 5, WB3-11 (d22f507) |
| A129 | **A Wi-Fi power cap is the radio's**: `iw phy <phy> set txpower limit`, so every BSS of the radio is covered, the guest's too | `packages/router/src/programs/iw.rs` `set_radio_power` | 2026-12-01 | round 3 names 6, NW3-16 (4e39f4d) |
| A130 | **Every id once per page**: the HTML renderer draws a page with one `Pen` that remembers every id; a repeated id gets a number, and the ids made from a field's id stay free with it | `server/src/html.rs` `Pen` | 2026-12-01 | round 3 ui, UI3-04 (5b72404) |
| A131 | **The page's title comes before the banners**: the banners' `<aside>` goes right after the body's first `</h1>` | `server/src/html.rs` `page` | 2026-12-01 | round 3 ui, UI3-06 (5b72404) |
| A132 | **A layout may hide jobs, and its references are checked against the loaded jobs**: `"hidden": [jobs]` leaves them out of the menu (they stay on the status page and open by address); `layout::mistakes` checks sections, fields and words against what each loaded job draws; owner files get sentences on the status page and in the log at start, built-in files a test | `packages/router/src/layout.rs` `check`, `mistakes`; `server/src/pages.rs` `layout_mistakes_found`; `server/src/main.rs` | 2026-12-01 | round 3 ui, UI3-08 (dd599d4); integration (7b2cdf6) |
| A133 | **A place part may show one section** (`"shows": "section"`): only the card holding the part's anchor, no form | `packages/router/src/layout.rs` `Shows::Section`; `core/src/node.rs` `card_with_anchor` | 2026-12-01 | round 3 ui, UI3-13 (dd599d4) |
| A134 | **The guide's counts and "not built" list are drawn, not typed**: `/guide` counts jobs from the registry and lists every "Not here" card's sentence from the job pages; the intro chapter states neither (a test keeps it so) | `server/src/pages.rs` `built_now` | 2026-12-01 | round 3 ui, CD3-04 (dd599d4) |
| A135 | **A setting that needs a switch says so**: while the gatekeeper's table is not loaded (a machine fact), its own page and plans, and every job whose declaration names rules that need it (`FromWickd::needs_guard`; road rules' mark rules), say "does nothing yet" with a link to turn it on | `core/src/screen.rs` `does_nothing_yet`; `core/src/job.rs` `FromWickd::needs_guard`; `server/src/pages.rs` `guard_not_running` | 2026-12-01 | round 3 ui, UI3-03 (dd599d4); integration (9bc5c8d) |
| A136 | **The live graphs' pace is a parameter**: `graphs_reload_seconds` (2 to 20 s, default 10) in `wickd.json`, chosen per visit (`?every=`) and pausable; the lines' colours are theme tokens tested for 3:1 | `server/src/graphs.rs` `RELOAD`; `server/src/config.rs` `PARAMETERS` | 2026-12-01 | round 3 ui, UI3-09 (5b72404); integration (3a970e2) |
| A137 | **Turning down an agent's plan**: the owner may decline a plan that waits for approval; it is dropped and journaled with the token's name, nothing runs, no password is asked (saying no changes nothing) | `server/src/lifecycle.rs` `decline`; `server/src/pages.rs` `POST /plans/{plan}/decline`; `core/src/screen.rs` | 2026-12-01 | integration, UI3-06 (e0db60a) |
| A138 | **Owner-only folders**: every file wick writes in a folder whose program reads only owner-only files (`/etc/NetworkManager/system-connections/`) is mode 0600, secret or not | `packages/router/src/linux.rs` `OWNER_ONLY_FOLDERS`, `mode_for` | 2026-12-01 | integration, NW3-04, WB3-17 (0f535bc) |
| A139 | **Jobs never import jobs, tested** (amends A33): what one job leaves for another is named once in `programs/` or a shared module (`net::safe_name`, `programs::wickd::HEALTH_RESULTS`); a test reads every job's code and fails on `crate::jobs::<other>` or `super::super::<other>`; the three jobs that read the job list from the registry (backup, schedules, software) are pinned with why (O26) | `packages/router/src/registry.rs` `no_job_imports_another_job_in_its_production_code` | 2026-12-01 | integration, CD3-02 (4b3b698) |
| A140 | **Drift by statements**: a rule changed by hand under its own comment is drift when its verdict, or a quoted name, number or address of its line in the file, is not in the running rule (prefixes as networks, hex as numbers, counters and limit defaults ignored) | `packages/router/src/programs/nft.rs` `body_agrees` | 2026-12-01 | integration, WB3-13 (270e29d) |
| A141 | **A road mark may name a device by hardware address** (`ether saddr`, from inside only), holding its IPv4 and IPv6 alike; a forward rule may use one only as where traffic comes from | `packages/router/src/jobs/gatekeeper/rules.rs` `Endpoint::Device`; `nftables.rs` `end_words` | 2026-12-01 | integration, NW3-08 (c61a3a4) |
| A142 | **One SSID type** in `net.rs` with two constructors: any name a radio may send (`Ssid::parse`, how a kept file is read) and one a keyfile keeps exactly (`Ssid::parse_for_keyfile`, checked again before a keyfile is written) | `packages/router/src/net.rs` `Ssid` | 2026-12-01 | integration, CD3-13 (826d542) |
| A143 | **The uplink asks for addresses without the router's name**: the profiles wick writes whole (VLAN, client Wi-Fi, PPPoE) say `dhcp-send-hostname=false` for IPv4 (automatic) and IPv6; the cable way's modified profile does not yet (O27) | `packages/router/src/jobs/uplink/mod.rs` `SEND_NO_HOSTNAME` | 2026-12-01 | integration, WB3-18 (7148f46) |

### Closed questions

Questions that began in the Open table and have an answer now. They keep their
numbers, because other pages cite them. Where part of a question is still open, that
part stays in the Open table below as "(rest)".

| # | Question | Closed | How it was closed |
|---|---|---|---|
| O2 | How wickd gets root powers on the board | 2026-12-01 | Privilege separation (A44): wickd runs as `wick` with no capabilities and asks the root helper; the sudo prefix is gone (378e60d; boot stages as `wick` through the helper, d5db051). Not yet tried on the board (O22) |
| O7 | Tamper evidence for the journal | built 2026-11-30, keyed 2026-12-01 | Every line ends with a BLAKE2b-256 hash chaining it to the one before (`packages/router/src/journal.rs` takes the hash function; the server supplies it from `blake2`, which argon2 already brings in, so no new crate); the System page checks the chain over every kept file and shows its head. Since 2026-12-01 the chain is keyed (`journal.key`, 0600, made once; unkeyed history kept as `journal.before-key.log*`), so a forged line cannot be given a hash that fits; a put-aside file younger than `journal_keep_days` (30) is never removed, and while the journal is full only lines that record a change are written; wrong passwords are summed once a minute per address (A65); the root helper keeps its own keyed journal (41cd31d, eeccba6). The rest is open: O7 (rest) |
| O8 | TLS for the admin page on the home network | 2026-12-01 | A25: TLS on every non-loopback listener (a8046b7). Not yet tried on the board's processor (O22) |
| O9 | Re-authentication before high-impact actions on the page | built 2026-11-30 | Apply or Approve of a high-impact plan from a page asks for the password again unless the login is within `reauth_window_minutes` (5); a new password and a new token always ask (`server/src/guard.rs` `Guard::fresh`, `Guard::confirm`). A second factor is open: O9 (rest) |
| O10 | A password-change page, and listing and revoking MCP tokens | built 2026-11-30 | Admin access: password change with the current password, named tokens with a scope each, listed and revocable at once, sign-out-everywhere (`server/src/account.rs`). Token expiry is open: O10 (rest) |
| O11 | A settings file that cannot be saved after Keep | 2026-11-30 | Round 1, CD-08: Keep undoes the change instead, and the old settings stay (8c3cfef) |
| O12 | Firewall input rules for the admin ports | 2026-12-01 | The gatekeeper: its table answers the admin doors only on loopback, the home connections and the tunnels named for them, by input interface, whatever address is knocked on (A40); the listen rule and the peer check (A7) stay as the second guard: the table, not the listen address, is the boundary. The table starts off (adopted as found); in apply mode every other high-impact plan waits for it (A38) |
| O15 | Privilege separation: an unprivileged front end and a small root executor that accepts only typed plan steps | 2026-12-01 | A44 (378e60d, d5db051): the root helper finds the asking way in its own compiled-in list and re-checks every request against that way's declaration. Residual, said plainly: a compromised wickd can still ask for any change a way declares, but cannot run a program of its choosing as root |

## Open

Each open question has an owner (who decides or does it) and the next step. Today the
project owner is the owner of every one; "board access" marks the ones only someone
at the board can do.

| # | Question | Leaning | Owner | Next step |
|---|---|---|---|---|
| O1 | Who owns the radios on the board: NetworkManager or wickd? | Now a per-job choice: each job's ways drive the program that owns the work (hostapd for the access point today; NetworkManager for the home network and uplink) | owner | Settle per job when its second way is tried on the board (O14) |
| O3 | Name of the project | "wick-router" for now | owner (only the owner can name it) | Pick the name before the first public release |
| O4 | Bandwidth per device: nft counters vs conntrack accounting | nft counters per address (no new package) | owner | Write the usage job's history part with nft counters per address |
| O5 | Final look and interaction | after parity, a design pass using Google's web design guidance (owner 2026-11-30) | owner (a design decision) | A design pass once parity is done |
| O7 (rest) | Anchoring the journal's head off the box | A chain cannot show lines cut off its end; only a copy of the head kept elsewhere can | owner | Choose where the journal's head is sent off the box, then write it |
| O9 (rest) | A second factor for the owner's login | Not written; the password and the re-authentication window are what guard high-impact actions today | owner | Choose a second factor, then write it on the Admin access page |
| O10 (rest) | Expiry for agent tokens | Not written: it would trust a clock the board only has after NTP sync | owner | Add expiry once the board's clock is trusted after NTP sync (O22 checks timesyncd) |
| O13 | Ideas from the owner's reference `bidhata/untangled` (ideas only; its GPL code is not copied) | a "network doctor" check page, and a network map | owner | The network doctor is built (diagnostics); a network map is not started |
| O14 | The first run on the real board | round 1 ran the release binary on the board in observe mode (docs/judging/round1-board.md); its four bugs are fixed; apply mode is not yet tried there | owner (board access) | Run apply mode on the board, with the O22 list |
| O16 | A per-source connection limit before the web server accepts (nftables `ct count`) | today each address gets a few connection slots and over-limit connections are closed as they open; a flood of new connections still costs an accept each. The gatekeeper limits new connections from the uplink (a SYN-flood limit) and drops admin doors there; a per-source `ct count` limit on the home side is not written | owner | Write a per-source `ct count` limit for the home side in the gatekeeper's table |
| O19 | Taking a dead upstream out without the owner (NW-10) | **Left open, decided 2026-12-01.** Today a dead upstream leaves the shared road only by a plan the owner keeps (the kernel drops a route only on link down). A health tick that applies load balancing's plan by itself would be the first change wick makes on its own in reaction to the network; it would need a standing approval bound to the plan's shape, as schedule approvals are (A49), and a decision with the owner. Until then health checks say it and the owner applies | owner (only the owner can grant wick this power) | The owner decides on a standing approval bound to the plan's shape. Batch 5 built everything before it (failover by cost, IPv6 costs too; the watchdog designed in the health checks guide); the watched put-back (A101) is not this: it only puts back what was kept |
| O20 | One-time requests outside the settings form (run a diagnostics tool now, restart, refresh the package lists) | Not built. A job is stateless between looks (each look starts from defaults), so "run once" needs a field kind for a one-time request that core and the renderers know (UI-14) or state wickd holds. Until then the diagnostics tool runs on each look of its page while a tool and place are saved (WB2-07's last part), and the restart is a toggle in the System form | owner | A one-time-request field kind that core and both renderers know |
| O22 | Board-only checks of the round-2 changes | the boot order (helper, firewall before `network-pre.target`, `Type=notify`), the helper's sandbox with its folders made before it, TLS on the board's processor, the anti-spoofing rules with real neighbours, timesyncd by address without DNS, two real uplinks' roads back, NetworkManager's dnsmasq (running as nobody) reading files under `/etc/wick` (0700, owned by `wick`) | owner (board access) | Run each check on the board, observe mode first. **Batch 5 adds:** PPPoE with `pppoe.parent` and `pppd`; the provider VLAN; `ipv6.method shared` receiving a prefix and announcing only the router as name server; dnsmasq `slaac` and `ra-stateless` on 2.90; nft 1.0.9 taking the marks, `ct mark` accept, interval and timeout sets and `log` behind `limit`; dnsmasq `nftset` filling `wick_access` and `dnssec` in shared mode; resolved `DNSSEC=yes` over TLS; `journalctl -k` readable by `wick`; the pool handover (`dhcp-ignore=tag:`, two dnsmasq on port 67, unicast renewals); NetworkManager reading `preshared-key-flags=0`; the helper making `/run/wick-tunnel`; `/sys/class/ieee80211/phy0/address_mask` and a real `iw scan dump`; the radio flags derived from `iw phy` (A76) **Round 3 adds** (docs/judging/round3-integration.md, "Board checks"): `nft -c -f` of `first-guard-fallback.nft` and `first-guard.nft` on nft 1.0.9 **before the units are enabled**, then the boot order with NetworkManager only waiting; the helper's `O_NOFOLLOW` and `/proc/self/fd/<n>/` writes as root; uplink handovers on NetworkManager 1.46; the routed home network; arrival marks on nft 1.0.9; WireGuard's `route-table`; CAKE `overhead 38`; dnsmasq 2.90 taking every shared file, refusing `dnssec` below cache 150, and `listen-address` stopping a second network; chrony's comment line; `iw phy set txpower limit` covering the guest; hostapd's RADIUS lines; nft JSON of wick's own tables listing without false drift (A140) |
| O23 | NAT66 for an uplink with an IPv6 address but no prefix (D-5) | Refused today: masquerading the home's unique local addresses out would cross the gatekeeper's ULA boundary (RFC 6092 REC-7, NW-05) on purpose. Options: keep refusing, or an owner switch in the gatekeeper that lifts the boundary for a masquerade table of its own | owner | The owner decides; until then ipv6 › nptv6 says why |
| O24 | `/etc/wick` root-owned, wickd writing its settings through the helper | Considered for WB3-05 and WB3-06 and not done: it moves every settings write (wickd, `wickd password`, `wickd token`) behind the helper. With links refused on every read and write (A105), what is left is that whoever is `wick` can change wick's own settings | owner | Decide whether wick's own settings must survive a compromised wickd; if so, move the writes behind the helper |
| O25 | A dnsmasq of each network's own for names (NW3-01 rest, NW3-03, NW3-11, NW3-20) | Not built. NetworkManager gives every shared dnsmasq one folder, so guests can look up home names, IPv6 cannot run beside another network, a blocked site restarts its network, and on a routed home bridge (A118) names come from the address pool's dnsmasq without name lookup's settings (servers, DNSSEC, rebinding, local names) and IPv6 announcements stop. The address pool's `wick-dnsmasq@<bridge>` unit (A74) is the natural home: `port=53` and a conf folder of its own per network | owner | Decide, then give name lookup and IPv6 a way for it (round 3 names decision 3) |
| O26 | The job catalogue handed in, not read from the registry | backup (every job's settings, secrets and defaults), schedules (a line names its job) and software (every way's packages) call `crate::registry`, which builds them: a cycle a test pins (A139) | owner | Hand the catalogue in through the job (a seam change), then drop the three pins |
| O27 | The cable uplink's DHCP host name (WB3-18 rest) | The cable way modifies a profile it did not write and undoes it value by value; `dhcp-send-hostname` needs its old value read for an exact undo | owner | Read `ipv4.dhcp-send-hostname` and `ipv6.dhcp-send-hostname` with the profile's fields, then add them to the modify and its undo |
| O28 | Handover plans for the wireless network and schedules (CD3-01 rest) | Said, not built (A114): one program per radio and an undo that must bring the Wi-Fi back for devices that lost it; one timetable with no minute run twice or missed | owner | Write each when it can be tried on the board |

## Deviations from the first draft of this page

- Settings, layouts and `wickd.json` are JSON, not TOML (A13).
- A job is done by one or more ways (A14); "concept" now means only the `Concept` that holds a job.
- Every tunable is a named parameter (A15); every way declares what it may touch (A16).
- MCP follows revision 2026-07-28, and also serves legacy `initialize` clients (step 8).
- Steps carry an impact level, and agents' high-impact plans wait for approval (A17).
- There are 28 jobs, not 22 (27 at round 2; the time server came in batch 5): guest network, next-generation addresses (IPv6),
  software and updates, backup and admin access came from `docs/parity.md`; the
  system job no longer holds backup and admin.
- Layout items may be `not_planned`, keeping an old menu item in place with its reason.
- Round 2 (2026-12-01): every listener that is not loopback speaks HTTPS, Tailscale's
  too (A25; the first draft trusted Tailscale's own encryption); wickd runs as its own
  user and a small root helper does what needs root (A44; before round 2 a `sudo`
  prefix gave wickd root's power); a restore is a set of proposals, one job at a time
  (A50; before round 2 it wrote the kept settings files back); what the kernel forgets is put back at boot,
  the firewall before the network (A29, A63); one way does a job, with no switching
  until handover plans exist (A31). Batch 5 added handover plans (A67); round 3 made
  every job with two ways hand over or say why (A114), and replaced the fail-closed
  table with the install's first guard and its fallback, which NetworkManager waits for
  but never needs (A102).
