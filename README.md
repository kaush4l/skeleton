# wick-router

Router software in Rust that does the job DD-WRT and OpenWrt do (Wi-Fi, handing out
addresses, routes, who is connected, and the rest), written so a person can read the
code like a book. It starts in **observe mode**: it looks and plans, and changes
nothing. When it may change things, every change is first shown as a **plan**: a
sentence per step and the exact commands under it. After Apply, the owner has the
keep window (90 seconds unless changed) to press Keep; without it, everything is
undone. An AI agent can drive it too, through MCP, with the same plans and one more
rule: anything that could cut someone off waits for the owner's approval.

## Try it on a laptop

The simulated machine answers from outputs recorded on the real router board, so the
laptop shows the board's world. `--dev` switches off the login and the MCP token; it
only works with the simulated machine.

```sh
cargo run -p wickd -- --machine simulated --dev --listen 127.0.0.1:8199
```

Then open http://127.0.0.1:8199/. Pick a layout (DD-WRT tabs, OpenWrt side menu, or
simple) in the header; "How a change happens" shows the whole lifecycle and the code
behind each stage. Agents talk to http://127.0.0.1:8199/mcp.

### Talking to MCP with curl

Revision 2026-07-28 of MCP has no handshake: every request carries its protocol
version twice, in the `MCP-Protocol-Version` header and in
`params._meta["io.modelcontextprotocol/protocolVersion"]`, and says its method in the
`Mcp-Method` header (and, for `tools/call`, the tool's name in `Mcp-Name`). If one of
them is missing or different, the error names it and says what it must be. On the
board, add `-H "Authorization: Bearer $TOKEN"` (a token made on the Admin access page, or
printed by `wickd token`); with
`--dev` no token is needed. List the tools:

```sh
curl -s -X POST http://127.0.0.1:8199/mcp -H 'Content-Type: application/json' \
  -H 'MCP-Protocol-Version: 2026-07-28' -H 'Mcp-Method: tools/list' \
  -d '{"jsonrpc":"2.0","id":1,"method":"tools/list","params":{"_meta":{"io.modelcontextprotocol/protocolVersion":"2026-07-28"}}}'
```

Look at one job:

```sh
curl -s -X POST http://127.0.0.1:8199/mcp -H 'Content-Type: application/json' \
  -H 'MCP-Protocol-Version: 2026-07-28' -H 'Mcp-Method: tools/call' -H 'Mcp-Name: look' \
  -d '{"jsonrpc":"2.0","id":2,"method":"tools/call","params":{"name":"look","arguments":{"job":"address-pool"},"_meta":{"io.modelcontextprotocol/protocolVersion":"2026-07-28"}}}'
```

A token sees only the tools its scope allows (`read`: look; `plan`: look and propose;
`apply`: all five). Older clients that open with `initialize` (revision 2025-11-25)
send none of these headers and work too.

The settings and the journal of a simulated run go to a folder in the system's
temporary folder (`wickd-simulated`); delete it to start afresh.

## Run it on the board

The board is an arm64 Linux machine with no Rust toolchain. One command makes a
static, stripped binary for it (2,454,232 bytes when last measured), linked with
`rust-lld` (see `.cargo/config.toml`):

```sh
rustup target add aarch64-unknown-linux-musl
cargo build --release -p wickd --target aarch64-unknown-linux-musl
scp target/aarch64-unknown-linux-musl/release/wickd board:/usr/local/bin/wickd
```

On the board:

```sh
sudo mkdir -p /etc/wick /var/lib/wick
sudo wickd password --settings /etc/wick     # at least 15 characters; asked twice, not shown
sudo wickd token --settings /etc/wick --name desk-agent   # optional: a named MCP token, shown once (scope read; --scope plan|apply for more)
sudo chmod 600 /etc/wick/wickd.json          # wickd refuses to start if others can read it
sudo wickd --settings /etc/wick --listen 10.77.0.1:8088
```

`--listen` takes loopback, a private (RFC 1918) address on one of the home network's
interfaces (`home_interfaces`, `br-wick` by default), and a Tailscale address
(100.64.0.0/10) on `tailscale0`; wickd asks the machine which interface holds each
address. An address on the uplink (the interface with the default route) is refused
even when it is private, and when the address list cannot be read only loopback is
allowed. Without a password nobody can log in: there is no default password.

The journal and the undo record live in the state folder (`/var/lib/wick` unless
`state` says otherwise). If wickd cannot write there, it says so at start: observe
mode still runs, and apply mode refuses to start.

wickd needs to change network settings. Either give it a fixed privilege prefix in
`wickd.json` (`"privilege": ["sudo", "-n"]`, with a sudoers rule for exactly the
programs the ways declare), or run it as a service with only the powers it needs.
This unit is **a starting point, not yet tested on the board**:

```ini
[Unit]
Description=wick-router
After=network-online.target

[Service]
ExecStart=/usr/local/bin/wickd --settings /etc/wick --listen 10.77.0.1:8088
Restart=on-failure
NoNewPrivileges=yes
ProtectSystem=strict
ReadWritePaths=/etc/wick /var/lib/wick /etc/hostapd /etc/NetworkManager/dnsmasq-shared.d /etc/wick-dnsmasq
ProtectHome=yes
PrivateTmp=yes
CapabilityBoundingSet=CAP_NET_ADMIN CAP_NET_BIND_SERVICE
AmbientCapabilities=CAP_NET_ADMIN CAP_NET_BIND_SERVICE

[Install]
WantedBy=multi-user.target
```

### wickd.json

Every key is optional; an unknown key is an error. `wickd password` and `wickd token`
write the hashes, and so do the Admin access page's forms (password asked again); edit
the rest by hand (and keep the file `chmod 600`).

```json
{
  "listen": ["10.77.0.1:8088", "100.64.0.10:8088"],
  "home_interfaces": ["br-wick"],
  "mode": "observe",
  "hostnames": ["router.lan"],
  "admin_password_hash": "$argon2id$v=19$m=19456,t=2,p=1$...",
  "mcp_tokens": [
    { "name": "desk-agent", "id": "3fa9c2d1", "hash": "$argon2id$v=19$m=19456,t=2,p=1$...",
      "scope": "plan", "created": "2026-12-01T00:35:58Z" }
  ],
  "mcp_autonomy": "low",
  "privilege": ["sudo", "-n"],
  "state": "/var/lib/wick",
  "layout": "tabs",
  "tuning": { "keep_window_seconds": 120 }
}
```

| Key | Meaning |
|---|---|
| `listen` | Addresses to serve on (also `--listen`). Default `127.0.0.1:8088`. |
| `home_interfaces` | The home network's interfaces; wickd may listen on their private addresses. Default `["br-wick"]`. |
| `mode` | `observe` (default: look and plan only) or `apply` (also `--mode`). |
| `hostnames` | Names browsers may use for the router; any other Host is refused. |
| `admin_password_hash` | Written by `wickd password`. |
| `mcp_tokens` | Named agent tokens (the Admin access page lists, makes and revokes them; `wickd token --name` adds one): each its name, first characters, Argon2id hash, scope and when it was made. The scope is what it may do: `read` (look; the default), `plan` (look, propose), `apply` (also apply, keep and undo its own changes). |
| `mcp_token_hash`, `mcp_scope` | The one unnamed token older versions wrote, with its scope; it keeps working, listed as `first-token`, until revoked. |
| `mcp_autonomy` | Plans the token may apply without the owner: `low` (default: low-impact only) or `none`. |
| `privilege` | Put before every changing command, e.g. `["sudo", "-n"]`. Empty: none. |
| `state` | Folder for the journal and the pending-apply record. Default `/var/lib/wick`. |
| `layout` | The layout pages start in: `tabs`, `sidebar` or `simple`. |
| `tuning` | Server parameters that differ from their defaults (below). |

Server parameters (`tuning`), each shown with its help on the "How a change happens"
page:

| Key | Default | Range | What it does |
|---|---|---|---|
| `keep_window_seconds` | 90 | 30 to 600 | Time to press Keep after Apply. |
| `command_time_limit_seconds` | 20 | 1 to 300 | A program still running after this is stopped. |
| `answer_limit_kib` | 4096 | 64 to 65536 | Most output read from one program or file. |
| `request_limit_kib` | 64 | 4 to 1024 | Largest form post or MCP request. |
| `session_idle_minutes` | 30 | 5 to 1440 | A login ends after this long idle. |
| `session_longest_hours` | 12 | 1 to 168 | A login ends after this long, however busy. |
| `most_sessions` | 16 | 1 to 256 | Logins open at once. |
| `login_tries` | 5 | 3 to 100 | Wrong passwords from one address before a pause. |
| `login_pause_seconds` | 60 | 10 to 3600 | First pause; doubles each time, up to the longest pause. |
| `login_pause_most_seconds` | 3600 | 60 to 86400 | The longest login pause. |
| `login_attempts_per_minute` | 20 | 3 to 600 | Password checks per minute from all addresses together. |
| `plan_lifetime_minutes` | 15 | 1 to 1440 | How long a shown plan may still be applied. |
| `most_plans` | 32 | 4 to 256 | Shown plans kept for Apply. |
| `mcp_calls_per_minute` | 60 | 1 to 6000 | Agent requests per minute, for the token and for each address. |
| `agent_apply_pause_seconds` | 300 | 0 to 86400 | After an agent's change ends, the wait before it may apply another. |
| `most_connections` | 256 | 8 to 4096 | Connections served at once (per worker). |
| `connections_per_address` | 8 | 1 to 256 | Connections one address may hold open; more are closed at once. |
| `request_timeout_seconds` | 3 | 1 to 60 | A connection that has not sent a whole request by then is closed. |
| `disconnect_timeout_seconds` | 2 | 1 to 60 | How long a closing connection may take. |
| `keep_alive_seconds` | 5 | 1 to 300 | How long an idle connection is kept. |
| `workers` | 1 | 1 to 16 | Threads answering requests. |
| `look_cache_seconds` | 2 | 0 to 60 | How long a look is reused. |
| `journal_most_kib` | 1024 | 64 to 65536 | The journal is put aside as `journal.log.1` at this size. |
| `journal_files_kept` | 4 | 1 to 32 | Put-aside journal files kept. |
| `recent_changes_shown` | 10 | 0 to 200 | Journal lines on the overview. |
| `reauth_window_minutes` | 5 | 1 to 60 | A high-impact Apply from a page asks for the password again after this. |
| `most_tokens` | 8 | 1 to 32 | Agent tokens that may exist at once. |
| `login_lines_shown` | 10 | 0 to 100 | Login lines on the Admin access page. |

The journal (`journal.log` in the state folder) chains every line to the one before
it with a BLAKE2b-256 hash (the ` #<64 hex>` at the end of each line); the System page
says whether the chain is whole and shows its newest hash. wickd also keeps
`schedule-approvals.json` there: what each timetable line was approved to run.

## The lifecycle in five lines

1. **Look**: the active way reads what the machine is doing (only what it declared).
2. **Choose**: the owner, or an agent, changes settings; every value is checked for shape.
3. **Check and plan**: problems in plain words, or steps with the exact commands and their undo.
4. **Apply**: the steps run, with a copy of every file and an undo record on disk.
5. **Keep or undo**: keep within the window, or everything goes back, even after a crash.

## Folder map

```
core/                 wick-core: the shapes and rules every job follows (serde only)
packages/router/      wick-router: the router package
  src/jobs/             one folder per job: the job in mod.rs, one file per way
  src/programs/         readers for what ip, iw, nmcli, hostapd_cli and dnsmasq print
  layouts/              tabs.json (DD-WRT), sidebar.json (OpenWrt LuCI), simple.json
  fixtures/             outputs recorded on the router board (and a few marked synthetic)
  examples/             using the package without the server
server/               wickd: the program (guard, pages, JSON API, MCP, lifecycle, places, renderers)
docs/
  architecture.md       how the program runs; what is decided and what is open
  lifecycle.md          every stage of a change, and the code that does it
  writing-a-job.md      the standard every job and way follows
  manual/               the guide: one chapter per job (also shown in the app)
  parity.md             every DD-WRT and OpenWrt menu item, mapped to our jobs
  standard.md           the written standard the work is judged against
  research/             the sources behind the manual and the parity list
GLOSSARY.md           the words, plain first and expert beside them
```

## What is verified, and what is not

Verified on macOS (Apple Silicon), 2026-11-30, after the round 1 fixes
(`docs/judging/`):

- `cargo test`: 321 tests, all green (parsers against the board's recordings, the
  apply-keep-undo paths with the simulated machine, crash and panic recovery, impact
  from declarations, HTML escaping, the listen rule against the board's own address
  list, login and token limits, CSRF, Host and Origin checks, the MCP tools and
  headers, the lifecycle view against the code and `docs/lifecycle.md`).
- `cargo clippy --all-targets -- -D warnings`: clean. `cargo fmt`: applied.
- `cargo build --release -p wickd --target aarch64-unknown-linux-musl`: a static,
  stripped binary of 2,454,232 bytes.
- Running with the simulated machine: the pages, the JSON API and MCP answer (the
  `curl` examples above); idle memory about 4.4 MB (release build).

Not done yet (see the Open table in [docs/architecture.md](docs/architecture.md)):

- It has run on the real board in observe mode only (round 1); apply mode is not
  yet tried there, and the address pool's dnsmasq way has not run on a machine.
- Privilege separation (a small root executor behind an unprivileged front end).
- Switching a job from one way to another (handover plans).
- A hash-chained journal; TLS on the home network; re-authentication before
  high-impact actions on the page; a password-change page and token revocation.
- 23 of the 27 jobs are planned, not built; their pages say so, and where DD-WRT
  and OpenWrt keep the same thing.

## Licence

MIT OR Apache-2.0.
