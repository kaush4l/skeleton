# Changelog

Every change a user of the router would notice is written here, newest first. The
format follows [Keep a Changelog 1.1.0](https://keepachangelog.com/en/1.1.0/); version
numbers will follow [Semantic Versioning 2.0.0](https://semver.org/spec/v2.0.0.html)
once releases begin. Each line names the decision (`A<n>`, in
[docs/architecture.md](docs/architecture.md)) or the judging finding (in
[docs/judging/](docs/judging/)) behind it, so an expert can check it.

## [Unreleased]

Version 0.1.0, not yet released or tagged. It has run on the real board in observe mode
only (read-only), and apply mode is not yet tried there.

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
  budget for the board binary (7,000,000 bytes); `deny.toml`; a fixture sanitizer and a
  test that fails on private values (A36, A48).

#### Changed

- **One way does a job; switching is not offered** until handover plans exist (A31). The
  Way field is gone from every form.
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
