# How wick-router runs

wick-router is router software in Rust: the job DD-WRT and OpenWrt do, written so a
person can read the code like a book. This page follows one run of the program from
start to finish, names every part, and says which choices are **Decided** (with
where the decision came from) and which are still **Open**.

Words in **bold** are defined in [`GLOSSARY.md`](../GLOSSARY.md).

## The one idea

A router does a few dozen jobs: hand out addresses, look up names, forward doors,
keep strangers out, share one internet connection. Each job is a **concept**. Every
concept goes through the same **lifecycle**:

```
 look ──> choose ──> check ──> plan ──> apply ──> keep
  ^                                       │
  │                                       └──(no keep in 90 s)──> undo
  └──────────────────── look again ───────────────────────────────────┘
```

1. **Look**: read what the machine is doing right now (the **seen** state).
2. **Choose**: the owner (on a page, or through MCP) changes the **settings**.
3. **Check**: the concept lists **problems** in plain words ("the address pool is
   outside the home network"). A plan with problems cannot be applied.
4. **Plan**: the concept compares settings with what it saw and writes a **plan**: a
   list of **steps**. Each step has one plain sentence and the exact commands it
   will run, plus the commands that undo it. Nothing runs that is not in the plan.
5. **Apply**: the steps run, in order, through the **machine**.
6. **Keep**: the owner has 90 seconds to press "Keep". If they don't (because the
   change cut them off, or they changed their mind), every applied step is undone in
   reverse order. This is the same safety net OpenWrt's web UI uses.

Because every concept is the same shape, every screen is just a **layout**: a menu
that arranges concept pages. A DD-WRT-style tab bar and an OpenWrt-style side menu
are two layout files over the same pages.

## Parts

```
core/              wick-core     The shape every concept shares: view tree (Node), theme tokens,
                                 the Concept trait, Plan/Step/Problem, the apply-keep-undo rules.
                                 Plain Rust, no input/output, no dependencies beyond serde.
packages/router/   wick-router   The router package: one file per concept (wireless network,
                                 address pool, road map, gatekeeper, ...), the Machine seam with
                                 its two adapters (Linux, simulated), layouts as data.
server/            wickd         The program that runs: actix-web pages (Node -> HTML), a JSON API,
                                 an MCP endpoint, login, the keep timer, health-check ticks.
docs/manual/                     The networking manual: one chapter per concept.
docs/research/                   Sources behind the manual and the parity list.
docs/parity.md                   Every DD-WRT and OpenWrt menu item, mapped to our concept pages.
```

A **package** is a group of concepts that one server can host. The router is the
first package. Later packages (a media server, a home-automation hub) plug into the
same server and the same layouts without touching core.

## One run, step by step

### 1. Start

`wickd --settings /etc/wick --listen 127.0.0.1:8088` (on a laptop:
`cargo run -p wickd -- --machine simulated`).

- Reads `wickd.toml` from the settings folder: listen addresses, **mode**
  (`observe` or `apply`), the admin password hash, the MCP token, the chosen layout
  and theme.
- **Refuses to listen** on any address that is not loopback (127.0.0.0/8, ::1), a
  private home-network address (RFC 1918), or the Tailscale range (100.64.0.0/10).
  The admin page is never offered to the uplink. *Decided: owner's standing rule for
  this board ("bind only to 127.0.0.1, the hotspot, or Tailscale").*
- Picks the **machine**: `linux` on the router, `simulated` on a laptop or in tests.
- Default mode is `observe`: pages, plans and MCP all work, but Apply is switched
  off and says why. The owner turns on `apply` in `wickd.toml` when they trust it.
  *Decided: dry's rule "a new trigger starts in dry run until the owner promotes it".*

### 2. Look

For each concept the server asks the machine for the facts it needs. The Linux
adapter runs read-only commands with JSON output where the tool has it
(`ip -j addr`, `ip -j route show table all`, `ip -j rule`, `iw dev <if> station dump`,
`nft -j list ruleset`, `tc -j qdisc`) and reads files (`/proc/net/dev`, lease files).
Parsing those outputs is plain Rust inside the concept's file, tested against
**fixtures**: real outputs recorded from the board, stored in
`packages/router/fixtures/`. The simulated machine answers from the same fixtures,
so the laptop shows the board's real world.

Seen state is never stored. The latest look is the truth. *Decided: dry's rule
"the latest snapshot is the truth".*

### 3. Settings

Each concept's settings live in their own file: `/etc/wick/<concept-id>.toml`.
One file per concept keeps a change to one job in one place; backup is a copy of the
folder. On first start, when a concept has no file, it **adopts** what it sees, so the
first page shows what is running and nothing changes until the owner changes it.

### 4. Pages

Every concept draws its own page as a `Node` tree (from the skeleton: the view is
data, the renderer only translates). The server turns the tree into HTML, escaping
every string, with colours and sizes from the **theme tokens** (as CSS variables).
The **layout** decides the frame around the page: which menu, in which order, with
which labels.

Layouts ship as data files in `packages/router/layouts/`:
- `tabs.toml`: top tabs with sub-tabs, in DD-WRT's order (Setup, Wireless, Services,
  Security, Access Restrictions, NAT/QoS, Administration, Status).
- `sidebar.toml`: a side menu in OpenWrt LuCI's order (Status, System, Network, ...).
- `simple.toml`: the few pages most people need, on one screen.

Switching layout changes nothing but the frame. A new layout is a new data file, no
Rust. *Decided: owner, 2026-11-30, "every UI is now just a layout".*

### 5. Change

A form post (or an MCP `propose` call) carries `key = value` pairs for one concept.
The concept applies them to a copy of its settings, then: check -> plan. The page
shows the problems, or the plan: each step's sentence, and under it the exact
commands. Nothing has run yet.

### 6. Apply, keep, undo

Apply runs the steps through the machine in order. Before a step writes a file, the
applier saves the old content so undo can put it back. If a step fails, the steps
already done are undone at once. When all steps succeed, a 90-second timer starts and
every page shows a banner: "Changes applied. Keep them? 87 s". Keep stops the timer.
No answer: undo in reverse order. Every apply, keep and undo is written to the
**journal** (`/var/lib/wick/journal.log`), which the System page shows.

Commands are always a program plus a list of arguments, never a shell line, so a
value typed on a page can never become a second command.

### 7. Health checks

A background tick runs each **health check** (ping, TCP connect, HTTP status, DNS
lookup) on its interval. The rule that turns samples into up/down is pure core code:
"down after 3 failures in a row, up after 2 successes" (the same idea as OpenWrt's
mwan3 and watchcat). Load balancing reads the uplink checks to take a failing uplink
out of the mix.

### 8. MCP

`POST /mcp` speaks the Model Context Protocol (JSON-RPC 2.0) so an AI agent can run the
router with the same lifecycle as a person, through five tools:

| Tool | Does |
|---|---|
| `look` | settings + seen state of one concept, or the list of concepts |
| `propose` | change settings of one concept; returns problems or the plan |
| `apply` | apply a plan (only in `apply` mode); returns the keep deadline |
| `keep` | confirm an applied plan |
| `undo` | undo an applied plan now |

It needs a bearer token from `wickd.toml`. An agent goes through the same checks,
plans and 90-second undo as a person. *Decided: few tools, grouped (dry rule "few
tools per engine").*

## Decided

| # | Decision | Source |
|---|---|---|
| A1 | Rust, from the skeleton: view tree (`Node`) + theme tokens in core, renderers only translate | owner 2026-11-30, "from the skeleton we had" |
| A2 | actix-web is the server for this program | owner 2026-11-30, "here is exactly where actix web works" (dry itself dropped actix on 11-17; this is a separate program) |
| A3 | Every router job is a concept with the same lifecycle | owner 2026-11-30, "core objects ... their features and life cycles" |
| A4 | Every UI is a layout over concept pages; DD-WRT and OpenWrt arrangements are layouts | owner 2026-11-30 |
| A5 | MCP endpoint for changes | owner 2026-11-30, "expose mcp to run any changes" |
| A6 | Observe mode by default, apply is opt-in | dry rule: dry run until promoted |
| A7 | Listen only on loopback, home network, Tailscale | owner's standing rule for the board |
| A8 | Apply-keep-undo with a 90 s timer | OpenWrt LuCI's safety net; owner: "trust once is lost" |
| A9 | Commands are argv lists, never shell lines | safety |
| A10 | Machine seam with two adapters: Linux and simulated (fixtures recorded from the board) | testability; two adapters make the seam real |
| A11 | Code reads like a book: each file opens with what it does in plain words; plain names with the expert term beside them | owner 2026-11-30, "even a 10 year old reading the code should be able to make out what the file is doing" |
| A12 | Pure-Rust dependencies only, so one `cargo build --target aarch64-unknown-linux-musl` makes a binary for the board | the board has no Rust toolchain |

## Open

| # | Question | Leaning |
|---|---|---|
| O1 | Who owns the radios on the board: NetworkManager or wickd? Today NetworkManager runs the uplink and the home-network bridge, hostapd runs the access point. | wickd drives NetworkManager (nmcli) for uplinks and bridges and hostapd for access points, rather than replacing them |
| O2 | How wickd gets root powers on the board | a systemd service with `CAP_NET_ADMIN`, set up by the owner |
| O3 | Name of the project | "wick-router" for now |
| O4 | Bandwidth per device: nft counters vs conntrack accounting | nft counters per address (no new package) |
| O5 | Final look and interaction | after parity, a design pass using Google's web design guidance (owner 2026-11-30) |
