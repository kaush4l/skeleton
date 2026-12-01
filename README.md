# wick-router

Router software in Rust that does the job DD-WRT and OpenWrt do (Wi-Fi, handing out
addresses, routes, who is connected, and the rest), written so a person can read the
code like a book. It starts in **observe mode**: it looks and plans, and changes
nothing. When it may change things, every change is first shown as a **plan**: a
sentence per step and the exact commands under it. After Apply, the owner has 90
seconds to press Keep; without it, everything is undone. An AI agent can drive it
too, through MCP, with the same plans and one more rule: anything that could cut
someone off waits for the owner's approval.

## Try it on a laptop

The simulated machine answers from outputs recorded on the real router board, so the
laptop shows the board's world. `--dev` switches off the login and the MCP token; it
only works with the simulated machine.

```sh
cargo run -p wickd -- --machine simulated --dev --listen 127.0.0.1:8199
```

Then open http://127.0.0.1:8199/. Pick a layout (DD-WRT tabs, OpenWrt side menu, or
simple) in the header; "How a change happens" shows the whole lifecycle and the code
behind each stage. Agents talk to http://127.0.0.1:8199/mcp, for example:

```sh
curl -s -X POST http://127.0.0.1:8199/mcp -H 'Content-Type: application/json' \
  -H 'MCP-Protocol-Version: 2026-07-28' -H 'Mcp-Method: tools/list' \
  -d '{"jsonrpc":"2.0","id":1,"method":"tools/list","params":{"_meta":{"io.modelcontextprotocol/protocolVersion":"2026-07-28"}}}'
```

The settings and the journal of a simulated run go to a folder in the system's
temporary folder (`wickd-simulated`); delete it to start afresh.

## Run it on the board

The board is an arm64 Linux machine with no Rust toolchain. One command makes a
static, stripped binary for it (2,343,072 bytes when measured), linked with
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
sudo wickd token --settings /etc/wick        # optional: an MCP token, shown once
sudo chmod 600 /etc/wick/wickd.json          # wickd refuses to start if others can read it
sudo wickd --settings /etc/wick --listen 10.77.0.1:8088
```

`--listen` takes loopback, private home-network (RFC 1918) and Tailscale
(100.64.0.0/10) addresses only; anything else is refused at start. Without a password
nobody can log in: there is no default password.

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
NoNewPrivileges=yes
ProtectSystem=strict
ReadWritePaths=/etc/wick /var/lib/wick /etc/hostapd /etc/NetworkManager/dnsmasq-shared.d
ProtectHome=yes
PrivateTmp=yes
CapabilityBoundingSet=CAP_NET_ADMIN CAP_NET_BIND_SERVICE
AmbientCapabilities=CAP_NET_ADMIN CAP_NET_BIND_SERVICE

[Install]
WantedBy=multi-user.target
```

### wickd.json

Every key is optional; an unknown key is an error. `wickd password` and `wickd token`
write the hashes; edit the rest by hand (and keep the file `chmod 600`).

```json
{
  "listen": ["10.77.0.1:8088", "100.64.0.10:8088"],
  "mode": "observe",
  "hostnames": ["router.lan"],
  "admin_password_hash": "$argon2id$v=19$m=19456,t=2,p=1$...",
  "mcp_token_hash": "$argon2id$v=19$m=19456,t=2,p=1$...",
  "mcp_scope": "apply",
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
| `mode` | `observe` (default: look and plan only) or `apply` (also `--mode`). |
| `hostnames` | Names browsers may use for the router; any other Host is refused. |
| `admin_password_hash` | Written by `wickd password`. |
| `mcp_token_hash` | Written by `wickd token`. |
| `mcp_scope` | What the token may do: `read` (look), `plan` (look, propose), `apply` (also apply, keep). Undo is always allowed. |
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
| `login_pause_seconds` | 60 | 10 to 3600 | First pause; doubles each time, up to an hour. |
| `plan_lifetime_minutes` | 15 | 1 to 1440 | How long a shown plan may still be applied. |
| `most_plans` | 32 | 4 to 256 | Shown plans kept for Apply. |
| `mcp_calls_per_minute` | 60 | 1 to 6000 | Agent requests per minute. |
| `most_connections` | 64 | 8 to 4096 | Connections served at once (per worker). |
| `workers` | 1 | 1 to 16 | Threads answering requests. |
| `look_cache_seconds` | 2 | 0 to 60 | How long a look is reused. |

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
  src/concepts/         one folder per job: the job in mod.rs, one file per way
  src/programs/         readers for what ip, iw, nmcli, hostapd_cli and dnsmasq print
  layouts/              tabs.json (DD-WRT), sidebar.json (OpenWrt LuCI), simple.json
  fixtures/             outputs recorded on the router board (and a few marked synthetic)
  examples/             using the package without the server
server/               wickd: the program (guard, pages, JSON API, MCP, lifecycle, renderers)
docs/
  architecture.md       how the program runs; what is decided and what is open
  lifecycle.md          every stage of a change, and the code that does it
  writing-a-concept.md  the standard every job and way follows
  manual/               the guide: one chapter per job (also shown in the app)
  parity.md             every DD-WRT and OpenWrt menu item, mapped to our jobs
  standard.md           the written standard the work is judged against
  research/             the sources behind the manual and the parity list
GLOSSARY.md           the words, plain first and expert beside them
```

## What is verified, and what is not

Verified on macOS (Apple Silicon), 2026-11-30:

- `cargo test --workspace`: 243 tests or more, all green (parsers against the
  board's recordings, the apply-keep-undo paths with the simulated machine, crash
  recovery, HTML escaping, the listen-address rule, CSRF, Host and Origin checks,
  the MCP tools and headers).
- `cargo clippy --all-targets -- -D warnings`: clean. `cargo fmt`: applied.
- `cargo build --release -p wickd --target aarch64-unknown-linux-musl`: a static,
  stripped binary of 2.2 MiB.
- Running with the simulated machine: the pages, the JSON API and MCP answer;
  idle memory about 5 MB (release build) and 9.4 MB (debug).

Not done yet (see the Open table in [docs/architecture.md](docs/architecture.md)):

- It has not run on the real board.
- Switching a job from one way to another (handover plans).
- A hash-chained journal; TLS on the home network; re-authentication before
  high-impact actions on the page; a password-change page and token revocation.
- 23 of the 27 jobs are planned, not built; their pages say so, and where DD-WRT
  and OpenWrt keep the same thing.

## Licence

MIT OR Apache-2.0.
