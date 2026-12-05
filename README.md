# wick-router

Router software in Rust that does the job DD-WRT and OpenWrt do (Wi-Fi, handing out
addresses, routes, who is connected, and the rest), written so a person can read the
code like a book. It starts in **observe mode**: it looks and plans, and changes
nothing. When it may change things, every change is first shown as a **plan**: a
sentence per step and the exact commands under it. After Apply, the owner has the
keep window (90 seconds unless changed) to press Keep; without it, everything is
undone. An AI agent can drive it too, through MCP, with the same plans and one more
rule: anything that could cut someone off waits for the owner's approval.

## What it does

Every job (the count is in [concepts.md](docs/engineering/concepts.md), made from the code)
is a page with its settings form, plan, keep window and guide, in three
layouts (DD-WRT's tabs, OpenWrt's side menu, a simple one):

- **The links**: uplink (a cable, PPPoE, or public Wi-Fi; a provider's VLAN, MTU,
  a borrowed hardware address), home network (other networks and VLAN ports), wireless
  network (a guest Wi-Fi name, roaming help, transmit power, a survey, Enterprise),
  guest network, next-generation addresses (IPv6, with a prefix from the uplink and
  DHCPv6), tunnel (WireGuard with pre-shared keys and a phone's config shown once,
  Tailscale).
- **Addresses and names**: address pool (DHCP options), name lookup (plain or DNS over
  TLS, DNSSEC, forced DNS, servers per domain), blocklist, hosting (local names, a public
  name), time server.
- **Roads and queues**: road map, road rules, load balancing (taking out an uplink its
  health checks find dead), traffic shaping (CAKE or HTB with fq_codel).
- **The firewall family**, each with its own nftables table: gatekeeper, door
  forwarding, address sharing, access rules.
- **Watching**: devices, usage, diagnostics (with a network doctor), health checks.
- **Housekeeping**: system, software and updates, backup, schedules, admin access.

Every old menu item of DD-WRT and OpenWrt lands on the part of a page it means; a part
that is not built says so there ("Not here"), with why. `docs/parity.md` maps every item.

## Try it on a laptop

The simulated machine answers from outputs recorded on the real router board, so the
laptop shows the board's world. `--dev` switches off the login and the MCP token; it
only works with the simulated machine.

```sh
cargo run -p wickd -- --machine simulated --dev --listen 127.0.0.1:8199
```

Then open http://127.0.0.1:8199/: the status page. Pick a layout (DD-WRT tabs, OpenWrt
side menu, or simple) in the header; an old page that held several jobs (DD-WRT's Basic
Setup) opens as one page with each job's part in the old order, and the old items wick
does not do are on one list at the end of the menu. "Guide" has how to read the guide
and the glossary; "Lifecycle" opens "How a change happens": the whole lifecycle and the
code behind each stage. Agents talk to http://127.0.0.1:8199/mcp.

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

A token sees only the tools its scope allows: `read` sees `look` and `check` (the auto
check); `plan` also `propose` and `import_dd_wrt`; `apply` all seven, with `apply`,
`keep` and `undo` (GLOSSARY, **MCP**). Older clients that open with `initialize` (revision 2025-11-25)
send none of these headers and work too.

The settings and the journal of a simulated run go to a folder in the system's
temporary folder (`wickd-simulated`); delete it to start afresh.

## Run it on the board

The board is an arm64 Linux machine with no Rust toolchain. One command makes a
static, stripped binary for it, linked with `rust-lld` (see `.cargo/config.toml`). It
is 7,749,736 bytes for the base router image and 8,995,384 with every add-on (measured
2026-12-04 by the gate, which prints today's sizes; [docs/addons.md](docs/addons.md) has
the split), with every job, TLS and the root helper included, at `opt-level = "z"`; the
simulated machine and `--dev` are left out of this build. The binary has a **budget**: `scripts/check.sh`
refuses one larger than 12,000,000 bytes (`BOARD_BINARY_MOST`; it says so above
10,000,000, `BOARD_BINARY_AIM`; A153), so growing it is a decision someone writes
down, not an accident. The same budget holds for the MIPS base (`mipsel-unknown-linux-musl`,
for MT7621 and MT7628 routers, linked by zig): 11,164,892 bytes, above the aim and under
the budget. It builds and links; it has not been run on a router or an emulator. Build it as `scripts/check.sh` does (its step 4): the script adds
three `--remap-path-prefix` entries to the board target's rustflags, because a published
binary must not name whoever built it, and the gate counts the strings that do (SEC-17).

```sh
rustup target add aarch64-unknown-linux-musl
scripts/check.sh      # every gate; step 4 builds the board binary
scp target/aarch64-unknown-linux-musl/release/wickd board:   # then wickd install, below
```

The `--remap-path-prefix` keeps your home folder (and so your account name) out of the
binary: the libraries' panic messages name their source files by full path. Cargo's
`trim-paths` would do it by itself but is not stable yet, and a config file cannot name
`$HOME`; `scripts/check.sh` builds this way and fails if a home folder is left in it.

### Who runs as what

One binary and five services (`server/systemd/`; docs/judging WB2-04, architecture O15): the
first guard, loaded before the others; the root helper; wickd; and the two boot stages that
put back what the owner kept (`wick-apply-kept` and `wick-apply-kept-network`, below):

- **`wick-first-guard.service`** loads **wick's first guard** as root, before the
  network, at every boot, in observe mode too (round-3 judging WB3-01, WB3-02): first
  the smaller **fallback guard** (`nft -f /usr/lib/wick/first-guard-fallback.nft`), then
  the first guard over it (`nft -f /usr/lib/wick/first-guard.nft`); a first guard that
  will not load leaves the fallback. It reads nothing of wick's (no `wickd.json`, no
  settings, no helper), so a typo, a missing file or a helper that does not start can
  never leave the router open. NetworkManager waits for it but never needs it, so even
  if both fail the network comes up and Tailscale still reaches the board. The first guard turns away every new knock from the uplink; only loopback, the
  home bridge `br-wick` and Tailscale reach the router (plus replies, the router's own
  DHCP and DHCPv6 replies, the ICMP and ICMPv6 messages RFC 4890 lists, and Tailscale's
  door). The gatekeeper's own rules, once you apply and keep them, replace it at boot.
- **`wick-helper.service`** runs `wickd helper` as root. It is the only part of
  wick-router with root's powers, and it faces no network: it listens on the Unix
  socket `/run/wick/helper.sock` (mode 0660, group `wick`). For each request it finds
  the asking way in its own compiled-in list, checks the program and its arguments (or
  the file's path) against that way's declaration, refuses content that would make root
  run something, read a file of someone's choosing or let someone in as root (systemd
  units, dnsmasq, sysctl, SSH, rsyslog, hostapd and nftables files, read the way each
  program reads them; an upgrade that names a file instead of a package), reads and
  writes files only through links root made, runs argument lists only (never a shell),
  and journals every change in `/var/lib/wick-helper/journal.log` before it runs it
  (nothing runs if that line cannot be written). It reads no file of wick's to start:
  its limits are on its own command line (below).
- **`wickd.service`** runs the pages, the API and MCP as the unprivileged user `wick`,
  with no capabilities and a systemd sandbox. Everything that needs root it asks the
  helper for.

Once, on the board, with the binary copied anywhere (here, the home folder):
`wickd install` puts it in place in one step (F-55, `server/src/install.rs`). Alone it
looks at the machine and shows the plan, and changes nothing; `--apply`, as root, takes
the steps:

```sh
sudo ./wickd install              # the plan: every step, already true or to do; nothing changes
sudo ./wickd install --apply      # take the steps
sudo -u wick wickd password --settings /etc/wick    # at least 15 characters; asked twice, not shown
sudo systemctl restart wickd.service                # so wickd reads the password
sudo -u wick wickd token --settings /etc/wick --name desk-agent   # optional: a named MCP token, shown once
```

The steps are the ones this section used to list by hand: the group and user `wick`;
`/etc/wick` and `/var/lib/wick` (mode 0700, `wick`'s); `/etc/wick-hosting` (mode 0700,
root's: the public name's curl files); the program copied to
`/usr/local/bin/wickd`, the path every unit names (unless it already is that file);
`/usr/lib/wick` with the two first-guard files, both checked with `nft -c -f` before the
guard is enabled; NetworkManager's drop-in
(`/etc/systemd/system/NetworkManager.service.d/wick-first-guard.conf`); the five units in
`/etc/systemd/system/`; `systemctl daemon-reload`, `enable` and `start` (the first guard,
the helper, wickd). The units and the guard files are built into the binary from
`server/systemd/`, and a test keeps them byte-equal. A step that is already true is said
so and skipped, so running it again is safe; the first step that fails stops the run, and
the words say what was done, what failed (in the program's own words) and what was not
tried; run it again once mended and it goes on from there. **To upgrade**, run `sudo
./wickd install --apply` with the newer binary: it writes only what changed and starts
again only the helper and wickd (never a running first guard: it would load over the
rules you kept; a changed guard file takes effect at the next boot). A unit, guard file or
drop-in whose text differs from what the new binary ships (your own edit, or an older
wick's) is kept beside it as `<file>.wick-old` (mode 0600) before it is replaced, and the
plan says so first. A unit you masked (`systemctl mask`) is left as it is and said so: install never writes, enables or starts it, `--first-guard-on` unmasks the first guard, and the boot never loads a masked first guard. Any other link there is said to differ, and the text it points at is kept as `.wick-old`. Install runs every program by its full path with a clean environment,
and never writes through a link. It never asks for,
reads or prints the admin password or a token. Until the password is set nobody can log
in; the pages answer on `http://127.0.0.1:8088/` (this machine only) until you put a
`listen` address in `/etc/wick/wickd.json` (it must stay `chmod 600` and belong to
`wick`). The units give the helper's socket on the command line (`--helper
/run/wick/helper.sock`), so nothing on the board depends on a key in `wickd.json`.

**With no home bridge `br-wick`, install holds the first guard** (DOC-2): it puts its
files in place but neither enables nor starts it, and leaves out NetworkManager's
drop-in too (its `Wants=` would start the guard at every boot, enabled or not). **Held**
means nothing starts it at boot: neither its unit's link
(`/etc/systemd/system/sysinit.target.wants/wick-first-guard.service`) nor the drop-in is
there, and `wickd apply-kept`, which reads the same two places, loads no first guard
either and says "the first guard is held" in its journal at every boot. Only root
writes those places, so wickd cannot hold the guard by itself. Holding unloads nothing:
rules already in the kernel stay until the next boot. One command each way, and the
plan says which it will do and why:

```sh
sudo wickd install --apply --first-guard-on    # on at every boot, and now (after the warning)
sudo wickd install --apply --first-guard-off   # held; a first guard that runs now is taken out
```

`--first-guard-off` disables the unit, removes the drop-in, reloads systemd and, last,
deletes `inet wick_gatekeeper` only when what runs is exactly the first guard (never the
gatekeeper's own rules, which you kept); it never stops the unit (that unloads nothing).
Only a first install turns the guard on by itself, when it finds `br-wick`; every later
run, an upgrade included, leaves a held guard held and names `--first-guard-on`. Not on
Linux with systemd (a Mac, a Linux without systemd), it says so in one sentence and
changes nothing. Not yet tried on the board.

**Read this before you start the first guard.** From that moment, and at every boot
after, nothing new comes in from the uplink: **sshd stops answering on the uplink's
side**, and so does anything else listening there. Reach the board from the home
network (`br-wick`), over Tailscale, or from its console. The first guard does not
know a home network under another name: if the board's home side is not `br-wick` yet,
set the home network up first, or keep a console at hand. If the first guard cannot
load, the smaller fallback guard loaded just before it stays (the gatekeeper's page says
"wick's fallback guard runs"); if neither loads (no `nft`, a kernel without nftables),
the unit shows as failed but NetworkManager still starts, so Tailscale still reaches the
board (`systemctl status wick-first-guard`). Another firewall guards the router instead? Say so with
`"without_wicks_firewall": true` in `wickd.json`: then, at boot, the first guard is
taken down whenever the gatekeeper has no kept rules (it still goes up first, so a
`wickd.json` wick cannot read keeps it up).

**To take wick off again**, `sudo wickd uninstall` shows the plan and `sudo wickd
uninstall --apply` takes it (F-87): wickd, its helper and the boot stages are stopped
and disabled, the first guard is disabled (never stopped: that unloads nothing), and
the units, NetworkManager's drop-in, the guard's files and `/usr/local/bin/wickd` are
removed. It keeps `/etc/wick` (settings, the password's hash, tokens, kept tables),
`/var/lib/wick` (the journal and its key, the backups), `/etc/wick-hosting` and root's
own record `/var/lib/wick-helper`, unless you add `--erase` and then type `erase`; it
always keeps the user `wick`, any `.wick-old` copy and what other programs keep. What
runs in the kernel now (wick's tables, roads, queues) stays until the next boot, and
the plan says so.

To give the router away or start over, `sudo systemctl stop wickd` and `sudo wickd
reset`: after you type `erase`, it removes wick's own stores (`wickd.json` with the
password and tokens, every job's settings, the kept tables, the journal and its key,
the backups, the usage history, the TLS key) and says what it cannot erase; the next
start is a first start (`server/src/reset.rs`).

**The units are a starting point, not yet tried on the board.** The helper's
`ReadWritePaths=` is worked out from the ways' declarations, and a test keeps the
unit equal to them. Run `wickd password` and `wickd token` as `wick` (as above): a
`wickd.json` written by root is one `wick` cannot read. The old `"privilege":
["sudo", "-n"]` is gone (it gave wickd root's power over any file); a `wickd.json` that
still has it is refused at start with a sentence saying what replaced it.

At boot the order is: wick's first guard; the root helper; then `wickd apply-kept`, as
the user `wick` through the helper (so the settings it saves are ones wickd can read),
in two stages; then wickd.

- `wick-first-guard.service`: root, `nft -f` of the fallback guard then of the first
  guard over it, before the network (`Before=network-pre.target`, no default
  dependencies), nothing of wick's read. NetworkManager waits for it (the drop-in above:
  `After=` and `Wants=`, never `Requires=`), so no connection comes up before the router
  has a firewall (docs/standard.md B-02), and a guard that will not load never keeps the
  network, and Tailscale, down.
- `wick-helper.service`: before the network, like a firewall's own unit (no default
  dependencies); it tells systemd it is ready once its socket listens (`Type=notify`),
  and first makes any missing folder the ways declare (`mkdir -p`, existing folders
  untouched).
- `wick-apply-kept.service` (`--stage before-network`): **before the network comes up**,
  it loads the firewall you kept: the gatekeeper's table first, over the first guard
  (one step, the same table), in every mode; then, in apply mode, every other wick
  table, each from its kept file in `/etc/wick/nftables/`. When the gatekeeper has no
  kept file, its file will not load, or its settings file cannot be used, the first
  guard stays and the journal says why. One table that will not load does not stop the
  others. A job whose settings file cannot be read is left out (journaled) and the rest
  go on. If this stage cannot run at all (a typo in `wickd.json`, the helper does not
  start), the first guard already guards the router.
- `wick-apply-kept-network.service` (`--stage after-network`): once the network is up,
  before wickd, it puts back the rest the kernel forgot (road rules, roads, the shared
  road, queues, the access point), planned from the settings you kept.

Both put back only what you kept, journaled as "wickd at boot"
(`server/src/boot.rs`); everything but the guard only in apply mode. Which job goes in which stage is the job's own declaration
(`About::wickd`). Run both stages by hand to see what they would do:
`sudo -u wick wickd apply-kept --settings /etc/wick --helper /run/wick/helper.sock`. wick's tables need neither
`nftables.service` nor an include line in `/etc/nftables.conf` (and an
`/etc/nftables.conf` that starts with `flush ruleset` wipes NetworkManager's sharing table
whenever it is reloaded: see the gatekeeper's guide, "At boot").

**From the first boot, wick guards the router**, unless the first guard is held (above):
then nothing of wick's guards it until you turn the guard on or apply and keep the
gatekeeper, and the boot's journal says so. The first guard runs the
gatekeeper's table under its own name, so the gatekeeper adopts it as on, its page
says "wick's first guard runs", and its plan loads the gatekeeper's own rules (your
zones, guests, doors, tunnels) in the first guard's place: apply and keep it, and those
rules come back at every boot instead. If the gatekeeper's table is ever not running
in apply mode (you turned it off, say), every page says so in a banner, and every other
high-impact plan waits (its Apply is off, with the reason) until it runs again, read
from the machine. Turning the gatekeeper off lasts until the next boot, when the first
guard goes up again, unless `"without_wicks_firewall": true` is in `wickd.json`. The
gatekeeper's settings, once on, turn away every new knock from the uplink except what
the router needs (replies, DHCP, the ICMP and ICMPv6 messages RFC 4890 lists,
Tailscale's door), and answer the admin doors only from home, Tailscale and loopback.

### Listen addresses

`--listen` (or `listen` in `wickd.json`) takes loopback, a private (RFC 1918) address on
one of the home network's interfaces (`home_interfaces`, `br-wick` by default), and a
Tailscale address (100.64.0.0/10) on `tailscale0`; wickd asks the machine which
interface holds each address. An address on the uplink (the interface with the default
route) is refused even when it is private, and when the address list cannot be read only
loopback is allowed. Without a password nobody can log in: there is no default password.

Who may connect is narrower still: only loopback, the network of each home address
wickd listens on (`10.77.0.0/24` for `10.77.0.1`), and Tailscale's ranges when wickd
listens on a Tailscale address. Any other address (a host on the uplink that routed a
packet to the home address, say) is closed as it connects. The gatekeeper's firewall
table is the first lock on the uplink; this is the second.

On the router the settings folder is `/etc/wick` and the state folder (journal, undo
record, backups, health results, the timetable) is `/var/lib/wick`; the jobs keep their
files there, so on the real machine apply mode (and the boot put-back) refuses to start
with other folders. Observe mode, which writes no job file, may use a test folder (a
read-only try-out as a normal user): it starts with a notice that the jobs still read
their own files in `/etc/wick` and `/var/lib/wick`. With the simulated machine any
folders work. If wickd cannot write the state folder, it says
so at start: observe mode still runs, and apply mode refuses to start.

### TLS

Whenever wickd listens on anything but loopback, it speaks HTTPS only (`"tls": "auto"`,
the default; `"on"` and `"off"` also work). It uses the owner's certificate when
`tls_certificate` and `tls_key` name PEM files (for example from `tailscale cert`);
otherwise, at its first start, it makes a P-256 key and a self-signed certificate for
the listen addresses and `hostnames`, in `/var/lib/wick/tls/` (`key.pem` owner-only),
and uses them from then on. The certificate is valid for ten years from that day, for a
web server only (not a CA). Remove both files to have a new one made. The browser
warns about a self-signed certificate the first time: compare the SHA-256 fingerprint it
shows with the one wickd prints at start (and writes in the journal). Over TLS the
session cookie is `__Host-wick_session` (`Secure`), the Origin must be `https://`, and
every answer carries `Strict-Transport-Security`. TLS 1.3 and 1.2 only.

The TLS code is `rustls` with `rustls-graviola` (pure Rust and Rust assembly, no C
compiler; `ring` cannot build for the board without a C cross compiler). It needs a
processor with the AES, PMULL and SHA-2 instructions (most arm64 chips since about
2016, not a Raspberry Pi 4): wickd checks at start and, without them, refuses to serve
TLS and says to set `"tls": "off"` (plain HTTP, the passwords then cross the home
network in clear) or listen on loopback only.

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
  "helper": "/run/wick/helper.sock",
  "without_wicks_firewall": false,
  "tls": "auto",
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
| `mcp_tokens` | Named agent tokens (the Admin access page lists, makes and revokes them; `wickd token --name` adds one): each its name, first characters, Argon2id hash, scope and when it was made. The scope is what it may do: `read` (look, and the read-only auto check `check`; the default), `plan` (look, propose), `apply` (also apply, keep and undo its own changes). |
| `people_tokens` | The tokens the owner let see who is at home: only these are shown the Devices and Usage pages (MCP `look`, `/api/jobs/…`); every such read is journaled. Set when a token is made with "May see who is at home" (or `wickd token --people`), gone when it is revoked. Default: none. |
| `mcp_token_hash`, `mcp_scope` | The one unnamed token older versions wrote, with its scope; it keeps working, listed as `first-token`, until revoked. |
| `mcp_autonomy` | Plans the token may apply without the owner: `low` (default: low-impact only) or `none`. |
| `helper` | The root helper's socket (`/run/wick/helper.sock`): wickd runs unprivileged and asks the helper for everything that needs root. `--helper` (which the units pass) wins over it. Unset: wickd does it itself (a laptop, tests). |
| `without_wicks_firewall` | `true` only if another firewall guards this router: then apply mode runs high-impact plans while wick's gatekeeper is not running, and at boot wick's first guard is taken down when the gatekeeper has no kept rules. Default `false` (they wait, every page says why, and the first guard stays). No agent can set it. |
| `tls` | `auto` (default: HTTPS whenever wickd listens beyond loopback), `on` or `off`. |
| `tls_certificate`, `tls_key` | The owner's certificate and key (PEM), both or neither; otherwise wickd makes a self-signed one. |
| `state` | Folder for the journal and the pending-apply record. Default `/var/lib/wick`, which on the router cannot move. |
| `layout` | The layout pages start in: `tabs`, `sidebar` or `simple`. |
| `tuning` | Server parameters that differ from their defaults (below). One written at the top of the file instead is still used, unless `tuning` sets it too; wickd journals it and every page tells the owner to move it. A key wickd does not know stops the start. |

Your own layouts: copy one of `packages/router/layouts/*.json` into `<settings>/layouts/`,
give it a new `id` and change it; wickd reads that folder when it starts and adds each file
to the layout picker. A layout must reach every job, or name the ones it leaves out on
purpose in `"hidden": [...]` (a kiosk or a kids' layout; hidden jobs stay on the status
page's "Every page" list). A file that breaks a rule is skipped, and every page says which
rule and every job it missed; a file whose `id` is a built-in one replaces it, and every
page says so; a section, field or word that names nothing a job has is listed on the status
page. `words` show beside the labels after `follows` (the old product) or, without it, the
layout's title. `skin` picks the look (A145): `blue-tabs` (the Tabs layout: a black page,
grey and blue tabs, a help column) or `dark-bar` (the Side menu layout: a dark bar with
the menu on top, white sections); without one, pages keep wick's own look.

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
| `login_attempts_per_minute` | 20 | 3 to 600 | Password checks per minute from all addresses that guessed wrong together, and as many again from addresses that have not; an address the right password came from is not held. |
| `plan_lifetime_minutes` | 15 | 1 to 1440 | How long a shown plan may still be applied. |
| `most_plans` | 32 | 4 to 256 | Shown plans kept for Apply, per asker. |
| `mcp_calls_per_minute` | 60 | 1 to 6000 | Agent requests per minute, for the token and for each address. |
| `agent_apply_pause_seconds` | 300 | 0 to 86400 | After an agent's change ends, the wait before it may apply another. |
| `most_connections` | 256 | 8 to 4096 | Connections served at once (per worker). |
| `connections_per_address` | 8 | 1 to 256 | Connections one address may hold open; more are closed at once. |
| `connections_kept_free` | 4 | 1 to 64 | The last places under `most_connections`, kept for addresses that hold no connection yet: an address that already holds one gets no more there. It must be at most `most_connections` less 2, or wickd does not start. |
| `request_timeout_seconds` | 3 | 1 to 60 | A connection that has not sent its first line and headers by then is closed. |
| `body_timeout_seconds` | 5 | 1 to 60 | A request whose body has not arrived whole by then is refused (408). |
| `disconnect_timeout_seconds` | 2 | 1 to 60 | How long a closing connection may take. |
| `answer_send_seconds` | 30 | 5 to 600 | An answer not taken this long after it was ready (a client that stopped reading) has its connection closed. |
| `answer_send_crowded_seconds` | 2 | 1 to 30 | While all but `connections_kept_free` of `most_connections` are open, an answer not taken this long after it was ready has its connection closed. |
| `answers_held_most_mib` | 16 | 4 to 512 | While answers not yet taken by their clients hold more than this, the connections whose answers have stalled longest are closed, and they count as nearly full for `answer_send_crowded_seconds`; beyond twice this, the oldest untaken answers are cut however lately they moved, and a new page, API or MCP request is answered 503 only if that cannot bring them under it. |
| `keep_alive_seconds` | 5 | 1 to 300 | How long an idle connection is kept. |
| `workers` | 1 | 1 to 16 | Threads answering requests. |
| `look_cache_seconds` | 2 | 0 to 60 | How long a look is reused. |
| `answers_kept_most_kib` | 2048 | 64 to 65536 | What wickd keeps of the machine's answers, one per question; past it the oldest go first. |
| `survey_kept_minutes` | 5 | 0 to 30 | How long a page still shows a radio's last survey after the kernel forgot it. |
| `journal_most_kib` | 1024 | 64 to 65536 | The journal is put aside as `journal.log.1` at this size. |
| `journal_files_kept` | 4 | 1 to 32 | Put-aside journal files kept. |
| `journal_keep_days` | 30 | 0 to 3650 | A put-aside journal file is removed only once this old; until then, when the journal is full, lines about looking and asking (agent calls, proposals, checks, the monitor's drops) go to a share of their own (`journal.log.talk`, two files of half `journal_most_kib`, the newest kept), lines about logins and tokens may use half a file more, and changes a whole file more. |
| `recent_changes_shown` | 10 | 0 to 200 | Journal lines on the status page. |
| `reauth_window_minutes` | 5 | 1 to 60 | A high-impact Apply from a page asks for the password again after this. |
| `most_tokens` | 8 | 1 to 32 | Agent tokens that may exist at once. |
| `login_lines_shown` | 10 | 0 to 100 | Login lines on the Admin access page. |
| `auto_check_spacing_seconds` | 60 | 5 to 3600 | An auto check asked for (button, agent, monitor) this soon after the last one answers with its report; nothing runs again. |
| `graphs_reload_seconds` | 10 | 2 to 20 | How often the live speed page (`/graphs`) reads again; the page also offers 3, 5, 10, 20 s and a pause. |

The root helper's own limits are not in `wickd.json` (wick could change that file, and a
typo in it must never stop the helper): they are on its command line, in its root-owned
unit, as `--set key=value`, each with the same help, default and range as above:
`command_time_limit_seconds`, `answer_limit_kib`, `request_timeout_seconds`,
`journal_most_kib`, `journal_files_kept`, `journal_keep_days`, and
`helper_requests_at_once` (default 8, 1 to 64: requests it serves at the same time).
For example `ExecStart=/usr/local/bin/wickd helper ... --set helper_requests_at_once=4`.

The journal (`journal.log` in the state folder) chains every line to the one before
it with a BLAKE2b-256 hash keyed with `journal.key` (owner-only, made at the first
start; the ` #<64 hex>` at the end of each line), so a copy edited by someone who never
read the key does not verify; the System page says whether the chain is whole and shows
its newest hash. Lines written before the key existed are kept as
`journal.before-key.log`. A flood of lines that record no change (wrong passwords, agent
calls) cannot push out what changed, and the journal never grows past twice its files and
one file of talk: see `journal_keep_days`. wickd also keeps
`schedule-approvals.json` there: what each timetable line was approved to run.

## The gates

One script runs every gate, in order, the same on a laptop and in CI
(`.github/workflows/check.yml`). Exit code 0 means every gate that ran passed:

```sh
scripts/check.sh
```

0. the compiler: `rustc` must be exactly the version the gates last passed with
   (`RUST_VERSION` in the script, 1.100.0); any other stops here and says how to get it
   0b. no tracked file holds a path under someone's home folder (it names their account)
   0c. no tracked file still holds the markers of a merge conflict
1. `cargo fmt --all --check`
2. `cargo clippy --workspace --all-targets -- -D warnings` (the workspace also forbids
   `unsafe` code and denies `unwrap` and `expect`)
3. `cargo test --workspace --locked`
   3b. a one-minute soak of mixed clients against wickd (`WICK_SOAK_SECONDS`, 60; a test
   marked ignored, run in release): no answer breaks and memory settles (K-40)
4. `cargo build --release --locked -p wickd --target aarch64-unknown-linux-musl`, its
   size against the budget (12,000,000 bytes), no home folder named in it (built with
   `--remap-path-prefix`), and no simulated-machine fixture inside it; the full build
   (every add-on) and the base router image both
   4b. the MIPS base, linked by zig, under the same budget (runs when zig is installed)
5. `cargo deny check` (`deny.toml`: advisories, licences, no C or OpenSSL crates,
   crates.io only) and `cargo audit`; both pass today. The script says plainly
   "NOT CHECKED" when one is not installed (CI installs them and requires them)

**The pinned toolchain.** `rust-toolchain.toml` asks rustup for the `stable` channel with
rustfmt and clippy, and the script's step 0 refuses any compiler but 1.100.0, so a newer
compiler's new lints change nothing until someone moves `RUST_VERSION` on purpose (the
file says why the channel is not the exact version). CI installs exactly 1.100.0. Add
the board's target once per machine: `rustup target add aarch64-unknown-linux-musl`.

New to the code? Read [CONTRIBUTING.md](CONTRIBUTING.md) first.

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
  src/programs/         one reader per program (ip, iw, nmcli, nft, ss, tc, dnsmasq, systemctl...)
  src/net.rs, address_plan.rs, clock.rs, firewall.rs
                        the checked words every job shares (names, doors, address blocks, days)
  layouts/              tabs.json (DD-WRT), sidebar.json (OpenWrt LuCI), simple.json
  fixtures/             outputs recorded on the router board (and a few marked synthetic),
                        cleaned of private values by scripts/sanitize-fixtures.py
  examples/             using the package without the server
server/               wickd: the program (guard, pages, JSON API, MCP, lifecycle, places, renderers)
  systemd/              wick-first-guard.service (the firewall every boot starts with),
                        wick-helper.service (root helper), wickd.service (unprivileged),
                        wick-apply-kept.service (firewall, before the network),
                        wick-apply-kept-network.service (the rest, after it);
                        the first guard's two .nft files and NetworkManager's drop-in
scripts/              check.sh: every gate in one script (also run by .github/workflows/check.yml);
                      sanitize-fixtures.py: cleans new board recordings of private values
docs/
  architecture.md       how the program runs; what is decided and what is open
  plan.md               what runs now, what waits, and where every feature stands
  lifecycle.md          every stage of a change, and the code that does it
  writing-a-job.md      the standard every job and way follows
  manual/               the guide: one chapter per job (also shown in the app)
  engineering/          the engineer's manual: the whole working, who owns what, every concept
  learn/                the networking course for children, one lesson at a time
  parity.md             every DD-WRT and OpenWrt menu item, mapped to our jobs
  comparison/dd-wrt.md  wick against a DD-WRT full build: efficiency, parity, stability,
                        C libraries (A144), and the plan to measure both head to head
  standard.md           the written standard the work is judged against
  research/             the sources behind the manual and the parity list
GLOSSARY.md           the words, plain first and expert beside them
```

## What is verified, and what is not

These numbers go stale at every merge. The true ones are always the gate's own output:
run `scripts/check.sh` (it counts the tests and measures the board binary), and the
concept index's coverage line ([docs/engineering/concepts.md](docs/engineering/concepts.md))
counts the jobs, ways and options from the code.

Last measured on macOS (Apple Silicon), 2026-12-04, on the hygiene branch
(`dev/hygiene`, from `dev/firmware` `10fed92`):

- `scripts/check.sh`, whole: exit 0. Tests: 2,386 passed and 2 ignored, none failed
  (`cargo test --workspace --locked --features wickd/full`: core 148, router package
  1,652, wickd 584, doc tests 2; the gate also runs wickd's tests on the base build):
  parsers against the board's recordings, every job's checks, plans, exact undo and impact,
  handover plans, both firewall tables of the IPv6 door contract, RFC 7748's X25519
  vectors, every layout link against an anchor its page draws, the apply-keep-undo paths
  with the simulated machine, crash and panic recovery, the first guard and the two boot
  stages, the root helper's refusals, TLS, the peer check, observe mode, HTML escaping,
  the listen rule, login and token limits, CSRF, Host and Origin checks, the MCP tools and
  headers, fixtures free of private values, the lifecycle view against the code and
  `docs/lifecycle.md`, and the docs' counts and names against the code.
- Formatting and `clippy -D warnings`: clean.
- The board binary: static and stripped, base 7,749,736 bytes and full 8,995,384 at
  `opt-level = "z"`, within its budget (under 12,000,000, with a note above 10,000,000:
  A153); the MIPS base is 11,164,892 bytes (built, linked, never run). It holds the manual
  and the glossary, so a docs change moves it by a few bytes.
- Earlier, at the batch-5 integration (28 jobs then; `docs/judging/batch5-integration.md`):
  every job page, the status page, the guide, the glossary, the lifecycle page, the "Not in
  wick-router" list and `/graphs` in all three layouts (102 pages) and every old menu
  item's page answered 200 with no panic, and idle memory was 12.0 MB after start and
  14.9 MB after that walk (budget 20 MB).
- Feature parity: one statement, with its row set, in `docs/parity.md` 3.3. After round 3
  the integration counts 80 % against DD-WRT (95 rows) and 80 % against OpenWrt (102 rows)
  of the 109-row checklist; the round-3 judge counted 77 % and 78 % on the same rows, and
  73 % and 72 % on the judge's own 145 rows.
- Supply chain: `cargo deny check` (advisories, bans, licences, sources) and `cargo audit`
  ran in the gate and passed.
- Signed releases: `wickd verify-release` and `scripts/sign-release.sh` exist and are tested
  with a test key ([docs/release-signing.md](docs/release-signing.md)). No real key is
  pinned yet, so every release is refused until the owner makes one (OQ-4).
- Init scripts for OpenWrt (`init/openwrt/`) and DD-WRT (`init/dd-wrt/`) exist; tests only
  parse them (`sh -n`) and match them to the systemd units. None has run on a router.

Not done yet (see the Open table in [docs/architecture.md](docs/architecture.md)):

- It has run on the real board in observe mode only: round 1, and after round 2 as a
  normal user with a test folder, read-only (`docs/judging/round2-board.md`). Apply mode,
  the boot order, the root helper and its sandbox, TLS on the board's processor, the
  shared dnsmasq folders (A24) and every batch-5 feature (PPPoE, prefix delegation,
  DNSSEC, nftset, marks, the pool's handover...) are not yet tried there (O22).
- Moving a job between its ways works for the uplink (cable, PPPoE, someone else's
  Wi-Fi), the home network (shared or routed), the address pool, address sharing, traffic
  shaping, name lookup and the tunnel (handover plans, A67); the wireless network, usage,
  schedules and backup do not switch yet, and their pages say so.
- One-time requests outside the form for the rest: "run this diagnostics tool now" and a
  restart button (O20); a dead upstream taken out without the owner (O19); NAT66 against
  the ULA boundary (O23, the owner's call).
- A second factor; token expiry; signed updates of wickd itself (the check is built;
  refused until the owner pins a key, OQ-4); several admin users (designed).
- Open questions that only the owner can answer are in one list:
  [docs/owner-questions.md](docs/owner-questions.md).
- Parts of jobs, each said on its page: recovery actions for health checks, a modem
  uplink, DNS over HTTPS, 6in4 and 6rd, NPTv6, restored settings offered whole on each
  job's page (today the Backup page fills each job's form, and secrets are typed again).

## Licence, security, contributing

wick-router is licensed under either of the [MIT licence](LICENSE-MIT) or the [Apache
License, Version 2.0](LICENSE-APACHE), at your option. Unless you say otherwise, any
contribution you submit for inclusion is licensed the same way, with no additional
terms.

- Found a security problem? Do not open a public issue: see [SECURITY.md](SECURITY.md).
- Want to help? [CONTRIBUTING.md](CONTRIBUTING.md) says where to start.
- What changed, release by release: [CHANGELOG.md](CHANGELOG.md).
