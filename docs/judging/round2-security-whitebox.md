# Round 2: security white-box review (Standards department)

Judge: `security-whitebox`. Standard: `docs/standard.md` version 1.0 (151 criteria). Findings prefix: `WB2-`.

## Verdict

**Standards (security): Not acceptable for deployment.**

The gate fails. Five Critical criteria are not Pass: A-01 and A-05 are Partial; B-01, B-02 and B-08 Fail. Three High criteria are Fail or Unverified (C-11, M-02, P-05), which is within the limit of 3, but the score is 72.0%, below the 75% bar. Coverage is 98.7% (two NB: UPnP and a reverse proxy, both left out on purpose).

The admin surface itself is now strong. The guard, CSRF, Host and Origin checks, the MCP gate, the agent approval rule, the argv-only command model with per-way allowances and every config renderer held up against every probe I sent. No value I could reach from the UI, MCP, a settings file or a restored backup injected a line, rule or argument. What keeps the verdict down is the network layer around it: the product ships with no firewall of its own in the default state, the boot path is not fail-closed, and a restored backup is applied at the next boot without the plan the owner was promised. Privilege separation (O15) and TLS are still open.

## Build and environment

| Field | Value |
|---|---|
| Product commit | `7738fa9401ab758c5532351d4664366c83bfdcd9` (branch `dev/firmware`) |
| Binary | `judge-r2/bin/wickd`, SHA-256 `a29091a77b8ba67f6afe247872e56966fb8e0b7de3c28f7bcc320edbb0fe7bcd` (checked) |
| Judge role | security-whitebox, Standards department |
| Dates (UTC) | 2026-12-01, about 05:10 to 05:45 |
| Environment | E1 only: macOS arm64, `--machine simulated`, `--mode apply` |
| Servers | `127.0.0.1:8213` (settings `security-whitebox/settings`), `127.0.0.1:8214` (copy, `settings2`); both stopped at the end |
| Credentials | Password set with `wickd password`; tokens `t-read`, `t-plan`, `t-apply` made with `wickd token`. Values stay in the scratch folder. |
| Default state tested | Yes, as adopted by the simulated board (`gatekeeper.json` holds `"on": false`) |
| Also run | `cargo test --workspace` (71 + 710 + 108 = 889 pass); `cargo clippy` with `unwrap_used`, `expect_used`, `indexing_slicing`, `arithmetic_side_effects`; `cargo tree`; `strings` on the binary; `wickd apply-kept` on a scratch settings folder |
| Not available | `cargo audit` / `cargo deny` and an advisory database (offline, no installs) |

Probe log (summary, all on loopback):

- Unauthenticated sweep of 23 routes: only `/login`, `/style.css`, `/keep.js` give 200; pages 303 to `/login`; `/api/*`, POSTs and `/mcp` 401.
- Host: `evil.example` 421, absolute-form `http://evil.example/` 421, duplicate Host 400, missing Host 400, `LOCALHOST:8213` 200, `localhost.:8213` 421.
- CSRF on `POST /c/diagnostics` with a valid session: no token 403, other session's token 403, `Origin: http://evil.example` 403, `Origin: null` 403, `Sec-Fetch-Site: cross-site` 403, `text/plain` 415, multipart 415, same origin 303.
- Methods: TRACE, OPTIONS, PUT, DELETE, PATCH on `/` all 405; `X-HTTP-Method-Override` ignored; CL+TE and two Content-Length 400.
- MCP: no token 401, empty bearer 401, then the address paused (429) after five wrong or missing tokens; `?access_token=` 400; `Origin: evil` and `Origin: null` 403; foreign Host 421. Lower-case `bearer` accepted (RFC 9110).
- Scopes: `t-read` sees only `look`; `propose` and `apply` refused with an audit line. `t-apply` HIC plan (gatekeeper on): `waiting for the owner`; `keep` refused; `confirm`/`force` extra arguments refused by schema.
- BB-11: every malformed body gave a JSON-RPC or HTTP error; a notification `tools/call` gave 202 and did nothing; 10 MB body and chunked 413 in 0.02 s; 500 headers 431; 100 kB URL 400. Server RSS 31 MB after the battery.
- BB-12: 16 hostile values (`-h`, `--help`, `a;id`, `$(id)`, newline, CRLF + `wps_state=2`, NUL, `"; accept; #`, a `chain ... policy accept` block, `../../x`, U+2010, 4096 characters, U+202E, `<svg onload=...>`) into 47 fields of 20 jobs through the owner's form. Every value that could break a format was refused. Accepted values (SSID text, Wi-Fi password text) appeared once, on one line, in the rendered file.
- Slow clients: 12 header-trickling connections: 8 got 408 at 2.6 s, 4 were closed at once (per-address cap). A body trickled at 1 byte/s stayed open for 25 s and more.

## Findings, ranked

### Critical

**WB2-01 (Critical): no firewall of the product's own in the default state, and the boot path is not fail-closed** (B-01, B-02, B-08, A-05, E-08)

- What happened: the gatekeeper job exists now, but on a fresh install it adopts what is running, and nothing is running, so it stays off. Until the owner turns it on, the router has no input or forward policy from this product, for IPv4 or IPv6. Once it is on, the boot order does not protect it: `wick-apply-kept` loads the tables only after the network is up, nothing is loaded before, and any unreadable settings file stops the whole put-back.
- Evidence:
  - `packages/router/src/jobs/gatekeeper/mod.rs:626` (`on: running` in `first_settings`); the adopted `gatekeeper.json` on the simulated board holds `"on": false`.
  - `server/systemd/wick-apply-kept.service:9-11`: `After=nftables.service NetworkManager.service network-online.target`.
  - The boot include for `/etc/wick/nftables/*.nft` is a manual step; the page only shows a warning badge (`gatekeeper/mod.rs:677-681`, `programs/nft.rs` `BOOT_LINE`).
  - IP forwarding, `rp_filter`, `accept_ra` and `tcp_syncookies` are never written (search `ip_forward|sysctl` finds only `fib_multipath_hash_policy`).
  - `server/src/lifecycle.rs:237-238`: one settings file that cannot be read makes `Lifecycle::start` fail, so `apply-kept` puts back nothing, the firewall included.
  - The IPv6 job can hand out global addresses with no firewall; it only shows a checklist line (`ipv6/mod.rs:388`).
- Why it matters: BSI §4.3 and the standard's own Critical definition: a router that "fails open under a normal event such as boot". During the window, sshd and other base-OS listeners answer the uplink, and inbound IPv6 reaches LAN hosts if IPv6 is on.
- Smallest fix: ship a static drop ruleset that loads before `network-pre.target` (`Before=network-pre.target`, `Wants=network-pre.target`) and enable the gatekeeper by default at first apply; make `apply-kept` load the gatekeeper first and on its own (skip unreadable files of other jobs); refuse the IPv6 job's plan while the gatekeeper is off.

### High

**WB2-02 (High): a home-address listener answers from the uplink while the gatekeeper is off** (A-01, A-08, A-10)

- What happened: the listen rule refuses uplink addresses, but Linux accepts a packet for any local address on any interface (weak host model). A host on the uplink segment (the board's uplink is a hotel Wi-Fi) adds a route to `10.77.0.0/24` via the router's uplink address and reaches `10.77.0.1:8088`. Only the gatekeeper's `iifname <uplink> tcp dport {admin doors} drop` closes that, and it is off by default (WB2-01).
- Evidence: `server/src/listen.rs:62-76` and `admin_access/mod.rs:154-197` check only which interface holds the address; `gatekeeper/nftables.rs:207-209` is the only drop; README "Run it on the board" tells the owner to start `wickd --listen 10.77.0.1:8088` with no word about the gatekeeper. White-box only (no E2 lab).
- Why it matters: the login page, the MCP endpoint and the Argon2 hashing are exposed to strangers on the uplink network. The standard asks for the ruleset, not the bind address, to be the WAN boundary (A-01 WB).
- Smallest fix: refuse a non-loopback listen address unless the gatekeeper table is loaded with the admin-door drop (wickd can read it with `nft -j list ruleset`), or bind with `SO_BINDTODEVICE` through a capability-holding helper.

**WB2-03 (High): a restore hides what it restores, and the next boot applies it without the promised review** (F-08, E-02, D-07 note)

- What happened: the restore step writes each job's settings file with the whole text marked secret, so the plan shows only `write /etc/wick/<job>.json: (hidden)`. Its notice says "nothing runs until you apply and keep it there". After Keep, wickd loads the restored settings, but the machine still runs the old ones. At the next boot, `wickd apply-kept` plans and keeps every restored setting of the 11 boot jobs (gatekeeper, door forwarding, guest wall, access rules, road rules, the access point...) with no person looking.
- Evidence: `packages/router/src/jobs/backup/mod.rs:838-845` (`.hiding(&job.text.0)` and the notice); `server/src/lifecycle.rs:670-685` (restored settings saved); `server/src/boot.rs:47-59,92-114`. Reproduced: a `gatekeeper.json` written into a fresh settings folder (as a restore would) with an extra open door `tcp 2222` and `tunnel_to_uplink: true` was planned, applied and `kept by wickd at boot` with only file lines in the journal (`settings4/state/journal.log`, 05:22:09Z).
- Why it matters: restoring an older backup can turn the firewall off, open a DMZ or doors, or weaken Wi-Fi, and the owner never sees those plans, against the text on the page. The approver also cannot see any restored value, not only the secrets (the round-1 masking issue WB-09 in a new place).
- Smallest fix: hide only the secret fields when showing restored files; after a restore is kept, mark the restored jobs "not yet applied" and make `apply-kept` skip them until their own plan is kept; or say on the restore plan that the next boot applies them.

**WB2-04 (High): no privilege separation; the network-facing daemon is root, and the sudo prefix is root-equivalent** (P-05, P-06; architecture O15, round-1 WB-08)

- Evidence: `server/systemd/wickd.service` runs as root with no sandboxing directives. With `"privilege": ["sudo","-n"]`, every file write is `sudo install -D -m <mode> -- <staging> <any path>` and every protected read `sudo cat -- <path>` (`packages/router/src/linux.rs:120-163`), so the sudoers rule must allow `install`, `cat` and `rm` on any path. README lists privilege separation as not done.
- Why it matters: any memory-safety-free logic bug in the HTTP, MCP or parsing code runs with root's power. The per-way allowances are a strong second lock, but they live in the same process.
- Smallest fix: split a small root executor that takes typed plan steps over a Unix socket and re-checks them against the way declarations; run the front end as an unprivileged user; ship the README's hardening directives in the unit.

**WB2-05 (High under C-11): no TLS for the admin pages or MCP, including remote use through Tailscale** (C-11, A-10)

- Evidence: actix-web is built with every default feature off, TLS included (`Cargo.toml`); the listen rule allows Tailscale addresses (`admin_access/mod.rs:182-189`); README "Not done yet: TLS on the home network".
- Why it matters: on the home LAN, passwords and session cookies travel in clear to anyone who can sniff (a shared Wi-Fi, a compromised device on the bridge). Remote use is encrypted by Tailscale's WireGuard, which is a reasonable compensating control, but the criterion asks for TLS on non-LAN access.
- Smallest fix: a per-device self-signed certificate made at first start with a documented fingerprint, and TLS 1.2/1.3 only, through a pure-Rust TLS crate.

### Medium

**WB2-06 (Medium): undo puts a removed secret file back world-readable** (F-04, E-06, O-07)

- What happened: before a command, the applier saves the old file with `secret: command.holds_a_secret()`. A `RemoveFile` command never holds a secret, so the saved copy is marked not secret, and undo writes it back with mode 0644.
- Evidence: `packages/router/src/applier.rs:340` and `:359-362`; `linux.rs:139-142` (mode 0644 when not secret). Example: "Forget the public name" removes `/etc/wick/hosting/ddns.curl`, which holds the DDNS token (`hosting/nm_dnsmasq_curl.rs:273`). Letting the keep window run out (the normal T7 path) restores the token file as 0644 in a 0755 folder.
- Why it matters: any local user (T5) can then read the DDNS token and take over the public name.
- Smallest fix: save `secret: true` for every `RemoveFile` and for any old content written by a way that declares secrets; or keep the old file's mode with the copy.

**WB2-07 (Medium): a look holds the lifecycle lock while commands run, and async handlers wait on that lock** (L-04, D-13, E-05, L-02; round-1 WB-14)

- What happened: `Lifecycle::look` runs the job's commands while the caller holds the one lifecycle mutex. The diagnostics job runs the saved tool (ping up to 15 s, tracepath up to the 20 s command limit) on every look. Several async handlers lock the same mutex on the single actix worker thread (`mcp.rs:117` `wick.life().keep_seconds()`, `pages.rs:77` in `show`, `pages.rs:306`). While one look runs, the whole HTTP server stops answering, login page included, and the keep tick waits.
- Evidence: `server/src/lifecycle.rs:365-376`; `server/src/mcp.rs:117,377-415`; `server/src/pages.rs:77,152,253,306`; `packages/router/src/jobs/diagnostics/tools.rs:96-104`; default `workers = 1` (`server/src/config.rs:238-246`). An apply-scoped agent can save a diagnostics target (no steps, low impact); any read token can then call `look` on diagnostics 60 times a minute. White-box only (the simulated machine answers at once).
- Why it matters: a read-scoped token can freeze the owner's UI, including the Undo button, for as long as it keeps calling.
- Smallest fix: run looks outside the lifecycle lock (take a snapshot of what is needed, release, run, then store); never lock the lifecycle on the async thread; run diagnostics only on an explicit owner action.

**WB2-08 (Medium): request bodies are never timed out** (L-02, round-1 WB-05)

- Evidence: `client_request_timeout` covers only the head (`server/src/main.rs:307`). Probe: `POST /login` with `Content-Length: 60000`, one byte a second, still open after 25 s. Each address holds 8 slots, the server 256 per worker.
- Why it matters: 32 LAN addresses can hold every connection and lock the owner out of the UI.
- Smallest fix: a body read deadline (or a minimum rate) in the form and payload extractors, and a global cap below `most_connections` for connections that have not finished a request.

**WB2-09 (Medium): plans are not bound to the token that proposed them** (E-03, D-04)

- Evidence: `server/src/lifecycle.rs:500-506` checks only `planned.by.is_agent()`; `keep` and `undo` check only `flight.by.is_agent()` (`:613-617`, `:747-750`); `Actor::Agent` carries a scope, not a token name. Probe on 8214: `t-plan` proposed `system hostname=judge-host`; `t-apply` applied and kept it (journal 05:14:54Z).
- Why it matters: one compromised agent token can apply, keep or undo changes another agent made; the standard asks to refuse "a plan identifier issued to another token".
- Smallest fix: carry the token name in `Actor::Agent` and require it to match on apply, keep and undo.

**WB2-10 (Medium): the audit history can be rolled away, and its chain is unkeyed** (E-10, O-04; round-1 WB-04)

- Evidence: rotation by size only, `journal_most_kib` 1024 and 4 files kept (`packages/router/src/journal.rs:263-275`); each wrong password writes one line (`pages.rs:458`) within the global 20 per minute (`config.rs:98-106`), about 2 KB a minute, so roughly 40 hours of unauthenticated attempts push every older line out. The chain is plain BLAKE2b (`server/src/secrets.rs:56-62`): anyone who can write the file can recompute it (the page shows the head so the owner can note it).
- Why it matters: an attacker can erase the record of what happened before the attack.
- Smallest fix: write repeated wrong-password lines as one summary per minute per address, keep a minimum age before rotation deletes, and key the chain with a secret held in the state folder.

**WB2-11 (Medium): every `wg*` interface is trusted to reach the router and the home** (J-03, B-10)

- Evidence: `gatekeeper/nftables.rs:192-198` adds `"wg*"` to the tunnel zone; `:214-216` accepts the tunnel zone on input (admin pages, SSH, everything); `gatekeeper/mod.rs:634` defaults `tunnel_to_home: true`.
- Why it matters: a WireGuard peer (a phone that is lost, a friend's laptop) gets the admin surface and the whole home by default; the standard wants admin access through a tunnel to be an explicit HIC.
- Smallest fix: zone WireGuard interfaces by name like the others, and give the tunnel zone only the services the owner grants, with admin access a separate switch.

**WB2-12 (Medium): no anti-spoofing and no kernel network hardening** (B-09, I-06, B-03)

- Evidence: the uplink rules have no bogon or internal-source drop (`gatekeeper/nftables.rs:244-303`); `rp_filter` is only read (`road_rules/iproute2_rules.rs:32`); no sysctl is written for `rp_filter`, `accept_source_route`, `accept_redirects`, `send_redirects`, `log_martians` or `tcp_syncookies`. The guest wall's BCP 38 rule is IPv4 only (`guest_network/nftables.rs:195`).
- Smallest fix: an `iifname <uplink> ip saddr { RFC 6890 set minus the uplink's own network } drop` (and the IPv6 equivalent), and a sysctl drop-in written and checked by the gatekeeper.

**WB2-13 (Medium): local names can shadow the names the owner uses for the admin pages, and an agent can do it alone** (H-08, D-07 residual; round-1 WB-02)

- Evidence: name lookup and hosting refuse reserved names and the router's `/etc/hostname` (`name_lookup/mod.rs:398,575`; `hosting/mod.rs:341`), but not the `hostnames` in `wickd.json`. The local-names file write is low impact (`name_lookup/upstream.rs:51-54`), so once wick's dnsmasq folders are on, an apply-scoped agent can apply and keep `router 10.77.0.66` itself. Probe: the value was accepted (that first plan was high only because the folders were still off).
- Why it matters: the owner types the admin password into a look-alike page on the agent-chosen host (a T4 chain to credential theft).
- Smallest fix: refuse local names (with and without the local domain) that equal any `hostnames` entry or listen name, and rate local-name changes high when they shadow an existing name.

**WB2-14 (Medium): schedule approvals bind command shapes, not file content** (D-07 residual, E-02)

- What happened: an approval keeps each command's program and arguments, but for a file only `write <path>`. At run time the line is proposed against the job's current settings and machine state; a plan that writes the same paths with different content still fits.
- Evidence: `server/src/schedule.rs:101-107` (`shape_of`), `:162-177` (`fits`); the test `a_plan_that_uses_the_approved_commands_fits` writes "different content each time" (`:390-397`). For the gatekeeper, the file content also follows the machine (WireGuard doors from NetworkManager profiles, `gatekeeper/nftables.rs:167-179`).
- Answer to the brief: no agent can launder a high-impact change through a schedule (a schedules plan is always high and its preview is on the approval page; `schedules`, `backup`, `admin-access` and `software` cannot be scheduled, `schedules/mod.rs:96-101`). But an approved line can later write a firewall or Wi-Fi file the owner never saw.
- Smallest fix: keep a hash of each file's content in the approval and refuse a run whose content differs, or show the difference to the owner and wait.

**WB2-15 (Medium): Wi-Fi hardening gaps remain** (G-02, G-03, G-08; round-1 WB-18 unchanged)

- Evidence: transition mode is "WPA2 + WPA3 (recommended)" with no downgrade caveat (`wireless_network/mod.rs:380`); no `transition_disable`; the NetworkManager way sets `key-mgmt sae` with no PMF (`nm_hotspot.rs:239`); no hostapd or kernel version check and no `wpa_disable_eapol_key_retries` (search).
- Smallest fix: as round 1 said.

**WB2-16 (Medium): no supply-chain gates; the simulator and `--dev` ship in the board binary** (M-02, M-04, M-05, M-07, P-10; round-1 WB-19)

- Evidence: no CI, no `deny.toml`, no `rust-toolchain.toml`, no `SECURITY.md` (search); `strings wickd` finds the fixture passphrase `example-passphrase` (1 hit). `cargo tree` counts 120 crates for wickd, all from crates.io (no git sources in `Cargo.lock`).
- Smallest fix: as round 1 said, plus a cargo feature that leaves the simulated machine out of board builds.

### Low

**WB2-17 (Low): the backup way's declared allowance also covers `wickd.json`** (D-08 defence in depth)

- Evidence: `RESTORE_SETTINGS` allows writing `/etc/wick/*.json` (`backup/mod.rs:162-165`) and `READ_SETTINGS` reads `/etc/wick/*.json` (`backup/mod.rs:138`); `*` matches `wickd`. The code builds paths only from job ids, so no exploit, but the "second lock" (`core/src/reach.rs`) would not stop a restore bug from writing the admin hash or token scopes.
- Smallest fix: a deny pattern for `wickd.json`, or keep `wickd.json` in another folder.

**WB2-18 (Low): some wrong-token pauses are not journaled; one budget for all tokens** (C-06, D-13)

- Evidence: missing or malformed tokens are counted with `let _ = self.count_wrong(...)` (`server/src/guard.rs:515`), so a pause they start is never written. Probe: five missing or empty tokens paused 127.0.0.1 with no journal line. `per_token` is one window for every token (`guard.rs:317-318,546`).
- Smallest fix: journal when that count reaches the limit; keep one window per token.

**WB2-19 (Low): the DNS and HTTP health probes have no total deadline** (L-03)

- Evidence: the DNS probe loops on `recv_from` and each stray packet restarts the read timeout (`packages/router/src/probe.rs:110-121`); the HTTP probe reads up to 1024 bytes with a per-read timeout only (`:83-92`).
- Smallest fix: one deadline for the whole probe.

**WB2-20 (Low): a real board host name is still in the fixtures** (privacy, rule 7)

- Evidence: `packages/router/fixtures/board/hostname.txt:1` and the host labels in `packages/router/fixtures/board/tailscale-status.json:8,22` (the tailnet itself was replaced). The fixtures README lists the replaced values but not the host name. The value is not repeated here.
- Smallest fix: replace it with a neutral name, as was done for MACs and the tailnet.

**WB2-21 (Low): at boot, the DMZ's "router's own doors" list is read before the router's services listen** (B-04 note)

- Evidence: the DMZ rule leaves out the ports `ss` shows at plan time (`door_forwarding/nftables.rs:257-272`); `wick-apply-kept` runs `Before=wickd.service`. Doors of services that start later (wickd, sometimes tailscaled) are sent to the DMZ host after a reboot. This fails safe for the router but breaks those services from outside and differs from the plan the owner kept.
- Smallest fix: keep the excluded ports in the settings, or re-plan the DMZ when wickd starts.

Severity counts: Critical 1, High 4, Medium 11, Low 5.

## Scorecard

Results use section 1.2 and section 5.2 of the standard. Environment E1 for every row; network-layer rows are judged from the plan oracle and white-box review, as section 1.4 allows. Severity is the one applied (C-11 raised to High because remote admin exists; A-03 High because the listeners are shown on a page; H-01 High because the forwarder is dnsmasq).

| ID | Criterion | Severity | Result | Evidence and notes |
|---|---|---|---|---|
| A-01 | Admin surfaces closed on WAN by default | Critical | Partial | Default bind `127.0.0.1:8088` (`server/src/main.rs:75`); listen rule refuses the uplink (`packages/router/src/jobs/admin_access/mod.rs:154-197`). Second layer missing in the default state: gatekeeper is off (`gatekeeper/mod.rs:626`), so a home-address listener answers the uplink segment (WB2-02). E1 + white-box. |
| A-02 | Explicit listen addresses for UI and MCP | High | Partial | Wildcards, names, port 0, uplink and foreign addresses refused (`server/src/listen.rs:62-76`, tests :132-144). Checked once at start (`main.rs:252-255`), never when addresses change. |
| A-03 | Complete, minimal, documented service inventory | High | Partial | Admin access page lists every listening socket and its exposure (`admin_access/mod.rs:199-260`); no written per-zone inventory of the minimal set. High applied: listeners are shown on the page. E1 only. |
| A-04 | Disabled function means closed port | High | Partial | Firewall openings are computed at gatekeeper plan time from NetworkManager WireGuard profiles (`gatekeeper/nftables.rs:167-179,288-292`) and the Tailscale port parameter (`gatekeeper/mod.rs:78-86`); turning a tunnel off does not close its door in the same apply. |
| A-05 | IPv6 parity for every exposure rule | Critical | Partial | Every wick table is `inet` (`programs/nft.rs` FAMILY). Gaps: guest wall's source check is IPv4 only (`guest_network/nftables.rs:195`); the IPv6 job can hand out global addresses with no firewall (only a checklist note, `ipv6/mod.rs:388`). |
| A-06 | Guest and community networks isolated | High | Pass | Guest input limited to DHCP, DNS, ICMP; forward internet-only; final drop (`guest_network/nftables.rs:165-205`); admin never bound on guest (listen rule). |
| A-07 | UPnP IGD, PCP and NAT-PMP constrained | Critical | NB | Not built on purpose (`door_forwarding/mod.rs:20-22,446`); no listener or code path (search `upnp|pcp|natpmp`). |
| A-08 | DNS, DHCP and DHCPv6 never served to WAN | High | Partial | With the gatekeeper on, the uplink accepts no 53/67 (`gatekeeper/nftables.rs:244-303`); dnsmasq binds the LAN address (`address_pool/dnsmasq.rs:256-268`). Default state has no firewall and Linux accepts packets for the LAN address on the uplink. Not testable in E1. |
| A-09 | No unauthenticated disclosure; debug features off | Medium | Pass | Unauthenticated sweep: only `/login`, `/style.css`, `/keep.js` answer 200; MCP `initialize` without token 401 (probe log). `--dev` refused with the real machine (`server/src/cli.rs:127-129`). |
| A-10 | Remote administration opt-in, encrypted, visible | High | Partial | WAN listener impossible; remote only through Tailscale (100.64/10 on `tailscale0`), set in `wickd.json`, shown on Admin access. Encrypted by Tailscale, not TLS; not an HIC through the UI. |
| B-01 | Default zone policy baseline | Critical | Fail | Default state has no wick firewall: the adopted `gatekeeper.json` holds `"on": false` (`gatekeeper/mod.rs:626`, `first_settings` `on: running`). When on, the baseline is right: `policy drop` input and forward, `ct state invalid drop`, established first, zones by `iifname` (`gatekeeper/nftables.rs:201-330`). |
| B-02 | Fail-closed at boot and on load failure | Critical | Fail | `wick-apply-kept.service` runs `After=... network-online.target` (`server/systemd/wick-apply-kept.service:9-11`); no static drop ruleset; boot include is a manual step (`programs/nft.rs` BOOT_LINE); IP forwarding never managed (search `ip_forward`); a corrupt settings file of any job stops apply-kept entirely (`lifecycle.rs:237-238`). WB2-01. |
| B-03 | Stateful filtering, invalid-state drop, flood limits | High | Partial | Invalid drop and SYN limit on the uplink (`gatekeeper/nftables.rs:204-205,246-253`). No `tcp_syncookies` or conntrack sizing (no sysctl written anywhere); no logging at all, so no drop summaries. |
| B-04 | No inbound exposure without an explicit rule; DMZ guarded | High | Pass | No doors by default; DMZ is high impact, needs a fixed address, excludes the router's listening doors (`door_forwarding/nftables.rs:257-272`); probe: DMZ to a non-fixed address refused. |
| B-05 | Port-forward semantics are correct | Medium | Pass | Ports 1-65535, ordered ranges, protocol enum (`firewall.rs:139-246`); overlap refused (`door_forwarding/mod.rs:277-278`); target must be on a home network and not the router (:310-316); hairpin chain (:273-279). IPv6 pinholes not built. |
| B-06 | NAT behaviour per BCP 127 and BCP 142 | Medium | Unverified | Masquerade without `random` (`address_sharing/wick_table.rs:151-156`); timeouts and helpers left to the kernel. Needs E2. |
| B-07 | ICMP and ICMPv6 policy, PMTU, MSS | Medium | Pass | IPv4 and IPv6 error types and ND (hop limit 255) accepted and rate-limited on the uplink (`gatekeeper/nftables.rs:256-279`); related errors pass in forward; MSS clamp offered (`address_sharing/wick_table.rs:158-165`). |
| B-08 | Unsolicited inbound IPv6 dropped | Critical | Fail | Only the gatekeeper drops it, and it is off by default; the IPv6 job does not require it (`ipv6/mod.rs:388` is a note, not a check). WB2-01. |
| B-09 | Anti-spoofing and special-purpose addresses | Medium | Fail | No bogon or internal-source drop on uplink input or forward (`gatekeeper/nftables.rs:244-330`); `rp_filter` only read (`road_rules/iproute2_rules.rs:32`); guest BCP 38 IPv4 only. |
| B-10 | Every interface in exactly one zone; unknown interfaces restricted | High | Partial | Policy drop, zones by explicit names, unzoned interfaces dropped. Exception: every `wg*` interface is in the tunnel zone by wildcard, with router input and home access (`gatekeeper/nftables.rs:192-198`, `gatekeeper/mod.rs:252-257,634`). |
| B-11 | Atomic, owned, drift-checked ruleset | High | Pass | One `nft -f` transaction per `inet wick_<job>` table (`programs/nft.rs:553-584`); foreign tables only read; drift by rule comments (`nft.rs:617-660`). |
| C-01 | Authentication on every non-public endpoint | Critical | Pass | Middleware with an allowlist of three public paths (`server/src/guard.rs:437-458`); sweep: every other route 303/401. |
| C-02 | CSRF defence on every state-changing request | Critical | Pass | Per-session token compared with `subtle` (`guard.rs:577-581`, `secrets.rs:69-71`), Origin and Sec-Fetch-Site checks (`guard.rs:427-436`), login double-submit (`pages.rs:445-450`). Probes: no token, other session's token, `Origin: evil`, `Origin: null`, `Sec-Fetch-Site: cross-site` all 403; text/plain and multipart 415. |
| C-03 | Method and content-type discipline | High | Pass | TRACE/OPTIONS/PUT/DELETE/PATCH 405; method-override ignored; forms and MCP refuse other content types (415). GET routes change nothing. |
| C-04 | Session token quality and cookie attributes | High | Pass | 256-bit from `/dev/urandom` (`secrets.rs:30-44`), new id at login (`guard.rs:633-645`); `HttpOnly; SameSite=Strict; Path=/` seen in probe. No TLS, so no Secure/__Host- required. |
| C-05 | Session lifetime, logout and invalidation | High | Pass | Idle 30 min, absolute 12 h (`guard.rs:469-472`); logout removes server-side (`pages.rs:484-490`); password change ends other sessions (`account.rs:139`). |
| C-06 | Brute-force resistance without owner lockout; login attempt record | High | Partial | Counted before hashing under one lock, per address and /64, global budget, one Argon2 at a time (`guard.rs:586-629`). Login lines on Admin access show time and IP, no MAC; a many-address attacker can keep the global budget (shared with re-auth) full; pauses caused by missing or malformed tokens are not journaled (`guard.rs:515`). |
| C-07 | Context-correct output encoding, including network-sourced strings | Critical | Pass | One escaping renderer (`server/src/html.rs:30-44`); Markdown only from compiled guides; probe: SSID `<svg onload=...>` shown escaped in plan pages. |
| C-08 | Browser hardening headers | Medium | Pass | CSP without inline script, `object-src`/`base-uri`/`frame-ancestors 'none'`, nosniff, no-referrer, XFO DENY on every response incl. refusals (`guard.rs:820-845`). |
| C-09 | Host header allowlist against DNS rebinding | High | Pass | Checked first (`guard.rs:419-426`); probes: foreign Host 421, absolute-form 421, duplicate Host 400, missing Host 400. |
| C-10 | Cross-origin policy: CORS, WebSocket and SSE | High | Pass | No CORS headers, no WebSocket or SSE; GET `/mcp` refused. |
| C-11 | Transport security for admin | High | Fail | No TLS at all (actix default features off, `Cargo.toml`; README 'Not done yet'). High applied because remote admin through Tailscale is allowed (`admin_access/mod.rs:182-189`). |
| C-12 | Re-authentication for high-impact actions | Medium | Pass | High-impact Apply and Approve ask for the password after 5 min (`pages.rs:298-330`); password and token forms ask always (`account.rs:126,157`). |
| C-13 | No hidden accounts or alternate authentication paths | Critical | Pass | No default credentials; `--dev` only with the simulated machine (`cli.rs:127-129`, probe refused with linux). |
| C-14 | File and path handling | High | Pass | No file-serving route; ids from the registry; backup names typed (`backup/mod.rs:262-277`); paths checked by `plain_path` (`core/src/reach.rs:254-257`). |
| C-15 | Errors without internals | Medium | Partial | No stack traces; panics caught. Command lines and stderr excerpts reach the owner and read-scoped agents (`linux.rs:106-116`, `mcp.rs:441`). |
| D-01 | Authentication on every MCP request; token only in a header | Critical | Pass | Probes: none/empty/wrong 401 (then 429 pause), query token 400, cookie ignored, GET/DELETE refused; check runs in the guard before dispatch (`guard.rs:440-448`). |
| D-02 | Origin validation on the MCP endpoint | Critical | Pass | Foreign and `null` Origin 403 before the token is looked at (probe; `guard.rs:427-432`). |
| D-03 | Token and session-identifier properties | High | Partial | 256-bit, Argon2id-hashed, scoped, listed, revocable, shown once (`main.rs:157-175`, `account.rs:151-221`); stateless (no session ids). No expiry (README 'token expiry' not done). |
| D-04 | Least agency: minimal tools, scoped grants, honest annotations | High | Pass | Five tools; scope enforced per tool in the server (`mcp.rs:239-255,376-383`); default scope read (`config.rs:304-307`); probe: read token refused propose/apply. |
| D-05 | Strict tool input schemas with validation parity | High | Partial | Closed schemas and `deny_unknown_fields` (`mcp.rs:308-331`); probe: `confirm`/`force` refused; same validators as the page. Change values have no `maxLength` in the schema. |
| D-06 | One change pipeline, no MCP-only path | Critical | Pass | Tools call only `Lifecycle` (`mcp.rs:419-560`); no process or file access in `mcp.rs`. |
| D-07 | Human approval for high-impact changes | Critical | Pass | Probe: apply-token HIC plan waits; agent keep refused (`lifecycle.rs:500-528,613-617`); approve needs a session, CSRF and fresh password (`pages.rs:298-330`); schedules plans high (probe). Residuals WB2-13, WB2-14. |
| D-08 | No self-escalation | Critical | Pass | `wickd.json` not writable by any tool, restore or schedule (`backup/mod.rs:24-29`, `schedules/mod.rs:96-101`). Defence-in-depth gap WB2-17. |
| D-09 | Untrusted data in tool output is fenced | High | Pass | Control and format characters removed, lengths capped, cells quoted and escaped (`server/src/text.rs:1-70`). |
| D-10 | No disclosure of secrets or personal data beyond scope | High | Partial | Secrets never returned (`api.rs:59`, `mcp.rs:447`). Personal data (devices, usage, journal) readable with the base read scope; token reads through `/api` are not audited (`api.rs:24-83`). |
| D-11 | No SSRF, no token passthrough, bounded diagnostics | High | Pass | Targets typed, multicast/broadcast/any refused (`diagnostics/mod.rs:138-155`), `--` before the target (`programs/iputils.rs:30-45`), bounds by parameters; blocklist URLs fixed; internet-check URL is an advanced (high) setting (probe). |
| D-12 | JSON-RPC and transport robustness | High | Pass | BB-11 battery: correct JSON-RPC/HTTP errors, 202 for notifications with no effect, 400 for bad protocol version, 413 for 10 MB, nesting refused. Duplicate keys accepted (last wins). |
| D-13 | Rate limits, timeouts and cancellation | Medium | Partial | Per-address and token budgets (`guard.rs:479-492,546`), applies serialised and detached from the client. One budget shared by all tokens (`guard.rs:317-318`); a look holds the lifecycle lock while commands run (WB2-07). |
| D-14 | Per-call audit with identity | High | Partial | Every `tools/call` journaled in the dispatcher with token, source, tool, job or plan, keys, outcome, incl. schema refusals (`mcp.rs:366-417`). `/api` reads by tokens and `tools/list` not journaled. |
| E-01 | Check is side-effect free and complete | High | Pass | Checks are pure over settings and looks (`core/src/job.rs`); BB-12 battery refused every hostile value. |
| E-02 | The plan is exact and complete; secrets redacted | High | Partial | The executed object is the shown one (`lifecycle.rs:567-569`). A restore shows every settings file as `(hidden)` (`backup/mod.rs:840`); schedule runs use content the owner never saw (WB2-14). |
| E-03 | Plan binding and concurrency | High | Partial | 128-bit single-use ids, lifetime, one in flight (`lifecycle.rs:396-482`). Not bound to the proposing token: a plan-scope token's plan was applied and kept by another token (probe, WB2-09). |
| E-04 | Atomic apply with ordered, compensating rollback | Critical | Pass | Undo record before each command, reverse undo on failure, `catch_unwind` with recovery (`lifecycle.rs:567-607`, `applier.rs:1-40,330-372`). |
| E-05 | Confirm-or-rollback semantics | Critical | Pass | Monotonic deadline (`main.rs:100-104`), persisted record, recovery at start and at boot, apply blocked on an unrecoverable record (`lifecycle.rs:216-275`); window bounded 30-600 s. Tick can be delayed by WB2-07. |
| E-06 | Rollback fidelity and drift detection | High | Partial | Files put back from copies, then undo commands. No verification against a snapshot after rollback; secret files removed by a plan come back world-readable (WB2-06). |
| E-07 | Lock-out detection in the plan | High | Partial | Gatekeeper checks live admin conversations (`gatekeeper/mod.rs:554`); other jobs give notices only. |
| E-08 | Atomic persistence and power-loss safety | High | Partial | Temp file, fsync, rename, fsync dir (`files.rs:20-39`). A corrupt settings file stops start, so at boot nothing (firewall included) is put back (`lifecycle.rs:237-238`). |
| E-09 | Audit record content | Medium | Partial | UTC, plan id, actor, outcome; source address on logins and agent calls; owner plan actions lack source and a diff summary. |
| E-10 | Audit integrity and permanence | High | Partial | No control can clear it; BLAKE2b chain verified on the System page (`secrets.rs:56-62`, `lifecycle.rs:331-339`). Unkeyed chain; size-only rotation lets unauthenticated wrong-password lines roll away history (WB2-10). |
| E-11 | Idempotent apply and reconciliation | Medium | Pass | Plans are differences; boot says `already as kept` (`server/src/boot.rs:102-104`). |
| F-01 | No universal default credentials; first-run credentialing | Critical | Pass | No password: nobody logs in; no token: MCP 401 (`pages.rs:431-433`, `guard.rs:499-503`). |
| F-02 | Admin password policy | High | Partial | 15-256, no composition (`secrets.rs:90-117`); nine-entry blocklist, no breached list, no SSID or hostname check, no strength shown; change needs the current one. |
| F-03 | Password storage | High | Pass | Argon2id m=19456 t=2 p=1, 16-byte salt, PHC string (`secrets.rs:74-85`). |
| F-04 | Secrets at rest: location, ownership, permissions | High | Partial | 0600 for settings, journal, record, hostapd, keyfiles, curl config; refuses readable `wickd.json` (`config.rs:454-461`). Undo writes a removed secret file back as 0644 (WB2-06). |
| F-05 | No hard-coded secrets; unique per-device keys | Critical | Pass | No key material in source, history or binary (`strings` 0 PEM headers; `git log -S 'PRIVATE KEY'` only the standard's text). Simulated fixtures carry an `example-passphrase` test value. |
| F-06 | Secrets write-only through every output channel | High | Pass | Hidden in plans, journal, API, MCP (`core/src/plan.rs:184-235`, `api.rs:59`); private key type never prints (`tunnel/keys.rs:115-146`). |
| F-07 | Secrets never on command lines or in child environments | High | Pass | Secrets on argv refused by core (`core/src/reach.rs:211-227`); gpg passphrase file, curl config, keyfiles; environment cleared (`linux.rs:99`). |
| F-08 | Backup confidentiality and safe restore | High | Partial | gpg AES-256 or secrets left out; shape, version, ids, ways, size checked (`backup/mod.rs:750-818`); restore high impact. Content hidden from the approver and applied unreviewed at next boot (WB2-03). |
| F-09 | Randomness and constant-time comparison | High | Pass | `/dev/urandom` for tokens, ids, salts, DNS ids; `od /dev/urandom` for keys; `subtle` and Argon2 verify for comparisons. |
| F-10 | Factory reset and credential rotation | Medium | Partial | Password, tokens, Wi-Fi rotate; factory reset not built (README). |
| G-01 | No WEP, TKIP or open private networks | Critical | Pass | Security enum is WPA2, WPA2+WPA3, WPA3; `wpa=2`, `rsn_pairwise=CCMP` (`hostapd.rs:295-306`). |
| G-02 | WPA3-SAE with PMF and hash-to-element | High | Partial | hostapd: `ieee80211w=2`, `sae_pwe=2`, `sae_require_mfp=1` (`hostapd.rs:304-306`). NetworkManager way sets `sae` without PMF (`nm_hotspot.rs:239`). |
| G-03 | Transition mode handled honestly | Medium | Partial | Transition mode labelled 'recommended' with no downgrade caveat (`wireless_network/mod.rs:380`); no `transition_disable`. |
| G-04 | SSID and passphrase validation; no configuration injection | Critical | Pass | `Ssid` and `Passphrase` checked at type level (`wireless_network/mod.rs:125-180`); BB-12 newline payloads refused; accepted values render on one line (probe). |
| G-05 | Default SSID and passphrase | Medium | Pass | No default SSID or passphrase is shipped; the radio is adopted as found. |
| G-06 | WPS | High | Pass | Renderers write no WPS keys (hostapd default off). |
| G-07 | Client isolation on guest networks | High | Partial | `ap_isolate` is an owner switch (`hostapd.rs:293`); guest SSID not built; no bridge filtering inside the guest bridge. |
| G-08 | Wireless stack patch posture | Medium | Fail | No version checks, no `wpa_disable_eapol_key_retries` (search). |
| H-01 | Spoofing resistance of the DNS forwarder | High | Pass | Forwarder is dnsmasq; generated config pins no query port (`name_lookup/mod.rs:440-461`). |
| H-02 | DNS rebinding protection | High | Partial | `stop-dns-rebind` with exceptions available (`name_lookup/mod.rs:450-456`), off in the adopted default (probe plan). |
| H-03 | DNSSEC and EDNS transparency | Medium | Unverified | dnsmasq behaviour; needs E2. |
| H-04 | Local names stay local | Medium | Pass | `domain-needed`, `bogus-priv`, `local=/<domain>/` (`name_lookup/mod.rs:442-447`). |
| H-05 | DNS message parsing robustness | High | Pass | Own parser only reads the header after a length check (`probe.rs:155-175`); messages otherwise parsed by dnsmasq. |
| H-06 | Ad-block list pipeline | Medium | Pass | Fixed HTTPS catalogue, size and time caps, no redirects, lines parsed as names, last good kept, allowlist, both families answered (`blocklist/dnsmasq_hosts.rs:1-60`). |
| H-07 | DHCP input handling and lease validation | High | Partial | Names cleaned and capped for display (`devices/mod.rs:160-162`); static leases typed (`net.rs`). DHCP-registered names are left to dnsmasq. |
| H-08 | Name registration cannot hijack names | High | Partial | Reserved names and `/etc/hostname` refused (`net.rs:233-234`, `name_lookup/mod.rs:398`); `wpad` ignored by the dnsmasq way only (`address_pool/dnsmasq.rs:266-267`). The admin names in `wickd.json` are not protected (WB2-13). |
| H-09 | DNS settings delivered to clients | Low | Unverified | Left to NetworkManager/dnsmasq; needs E2. |
| H-10 | Captive portal signalling | Low | N/A | Conditional criterion: no guest portal exists (search `captive` finds only the uplink probe). |
| I-01 | IPv6 CE forwarding gates | Medium | Unverified | RA left to dnsmasq through NetworkManager; needs E2. |
| I-02 | Delegated prefix handling and renumbering | Medium | Unverified | Local prefix from `od` stored once; PD not inspected; needs E2. |
| I-03 | WAN-side routing protocol and RA hygiene | Medium | Unverified | No `accept_ra`/`accept_redirects` written; behaviour depends on kernel and NetworkManager defaults; needs E3. |
| I-04 | Static route validation | Medium | Pass | Host bits refused (`road_map/mod.rs:320`), default-route equivalents guarded (round-1 WB-11 fix). |
| I-05 | Policy routing hygiene | Medium | Partial | Priorities checked; packet marks not built (README). |
| I-06 | Kernel network hardening | Medium | Fail | No sysctl is set (search `sysctl` finds only `fib_multipath_hash_policy`). |
| I-07 | MTU and fragmentation handling | Low | Partial | MSS clamp offered; MTU not configurable here. |
| J-01 | Key generation, storage and export | High | Pass | Kernel randomness via `od`, clamped, public key by `x25519-dalek` (`tunnel/keys.rs`), only in a 0600 keyfile, never shown (`wireguard_nm.rs:553-569`, test :780). |
| J-02 | AllowedIPs correctness | High | Pass | Overlap with home, uplink, Docker, Tailscale and peers refused; full tunnel needs a switch (`tunnel/mod.rs:26-30,173-182`). |
| J-03 | Tunnel interface zoning | High | Partial | Every `wg*` interface may reach the router (admin pages, SSH) and home by default (`gatekeeper/nftables.rs:214-216,320-322`, `gatekeeper/mod.rs:634`). |
| J-04 | Listener exposure | Medium | Partial | WireGuard door opened while a profile has a port, peers or not; Tailscale 41641 opened by default (`gatekeeper/mod.rs:78-86`). |
| J-05 | No leaks when a tunnel is down | Medium | Unverified | Needs E2. |
| K-01 | Data inventory and retention | Medium | Partial | Usage chapter names personal data (`docs/manual/usage.md:52,133`); no full inventory; journal kept by size only. |
| K-02 | DNS and traffic history minimised | Medium | Pass | No query log; per-device counters off by default and kernel-only. |
| K-03 | No undisclosed outbound traffic | High | Partial | Every product request is owner-started (`programs/curl.rs:1-22`). The WAN DHCP client (NetworkManager) is left to send the hostname. |
| K-04 | MAC randomisation awareness | Medium | Partial | Private MACs marked (`devices/neighbours.rs:145`); MAC-based access rules do not say they can be bypassed. |
| K-05 | User-initiated deletion | Medium | Partial | Usage off forgets counts; no delete for the journal or device history. |
| L-01 | Body, header and JSON limits | High | Pass | 64 KiB limit (`main.rs:281-295`); probes 413 / 431 / 400; JSON depth refused. |
| L-02 | Slow clients and connection caps | High | Partial | Header timeout (408 at 2.6 s) and 8 per address enforced (probe). A body trickled at 1 byte/s stayed open 25 s+ (WB2-08). |
| L-03 | Child-process bounds and timeouts | Medium | Partial | Time limit and output cap per command (`linux.rs:88-118`). DNS probe restarts its timeout on stray packets (`probe.rs:110-121`). |
| L-04 | Diagnostics bounded | Medium | Partial | Counts, time and hops bounded. A saved target re-runs on every look by any reader, holding the lifecycle lock (WB2-07). |
| L-05 | Bounded in-memory state | Medium | Pass | Sessions, sources (1024), plans, per-address maps and journal all capped (`guard.rs:85-95`, config parameters). |
| L-06 | Fail closed and survive handler failure | High | Pass | `panic=unwind`, poisoned mutex recovered, apply panic undone (`lifecycle.rs:587-607`); bad `wickd.json` stops start. |
| L-07 | Restart and supervision without disruption | High | Partial | Restart keeps tables and recovers the record; boot unit untested on the board (README); helper status partly shown. |
| L-08 | Clock without RTC; monotonic timers; time sync | Medium | Partial | Monotonic timers; schedules wait for a synced clock (`schedule.rs:337-346`); no NTS. |
| L-09 | WAN outage resilience | Medium | Unverified | Needs E2. |
| M-01 | Dependency inventory and provenance | Medium | Partial | Lockfile, crates.io only, 120 crates for wickd, purposes in `Cargo.toml`; no SBOM; duplicates (`syn` 2 and 3) untracked. |
| M-02 | Vulnerable dependency gate | High | Unverified | No `cargo audit`/`cargo deny` on the machine and no advisory database offline; no gate in the repository either. |
| M-03 | Unsafe code and FFI inventory | Medium | Partial | No first-party `unsafe` (search); no `#![forbid(unsafe_code)]`; dependency `unsafe` not inventoried. |
| M-04 | Reproducible build and pinned toolchain | Medium | Fail | No `rust-toolchain.toml`, no `--locked` in the build steps. |
| M-05 | Signed artefacts and build provenance | Medium | Fail | Deployment is `scp` (README); nothing signed. |
| M-06 | Update authenticity and rollback | High | Partial | OS packages through apt's signed channel, high impact (`software/apt.rs:1-40`); no signed path for wickd itself; no rollback. |
| M-07 | Vulnerability disclosure and support policy | Medium | Fail | No `SECURITY.md` or support period. |
| M-08 | External tool resolution and versions | Medium | Partial | Fixed system `PATH` (`linux.rs:55,99`), needs probed at start; no version minimums checked. |
| N-01 | IP address parsing | High | Pass | `std::net` parsers only; IPv4-mapped handled (`admin_access/mod.rs:155-158`, `firewall.rs:249-254`). |
| N-02 | CIDR arithmetic | High | Pass | Prefix bounds and host bits (`net.rs:43-90`). |
| N-03 | Longest-prefix match | Medium | Unverified | Not inspected this round. |
| N-04 | Overlap and conflict detection | High | Partial | Address plan overlaps (`address_plan.rs:83-160`), doors, AllowedIPs. A WAN address learned later is not re-checked until the next plan. |
| N-05 | Port and protocol ranges | Medium | Pass | `Ports` and `Protocol` (`firewall.rs:139-246`). |
| N-06 | Identifier validation: hostnames, domains, MAC addresses | Medium | Pass | `HostName`, `DomainName`, `Mac` (`net.rs`). |
| N-07 | Interface names cannot traverse paths | High | Pass | `is_interface_name` (`net.rs:135-140`), `*` is one name (`reach.rs:266-274`). |
| N-08 | Time and schedule arithmetic | Medium | Partial | Overnight windows, DST warning (`schedules/mod.rs:631-650`); DST behaviour only warned. |
| N-09 | Property tests and fuzzing for parsers and generators | Medium | Partial | 889 tests incl. hostile values; no property or fuzz tests (search). |
| O-01 | Health checks | Medium | Partial | Up/down rule with a result ring; native probes follow the main table (`probe.rs:16-21`). |
| O-02 | Failover behaviour | Medium | Partial | Kernel metric failover; conntrack not cleared; dead-but-up uplinks only by the next plan. |
| O-03 | Load balancing | Medium | Partial | Per-flow hash policy; rp_filter left as found. |
| O-04 | Logs and security events | Medium | Partial | UTC, line-safe, rotated; no severity, no drop or rebinding events. |
| O-05 | Status information for the owner | Low | Partial | Firewall, remote access, logins, listeners, devices shown; wickd version not on the pages (MCP only). |
| O-06 | SQM and CAKE | Low | Pass | Typed rates; `sch_cake` checked with `modinfo` (`programs/tc.rs:25`). |
| O-07 | Dynamic DNS | Medium | Partial | Fixed providers, typed token, 0600 curl config, HTTPS only (`hosting/nm_dnsmasq_curl.rs:1-30,338-349`); updates only on apply; token file 0644 after an undo (WB2-06). |
| O-08 | Reverse proxy and local hosting | High | NB | No reverse proxy exists (hosting = local names and DDNS). |
| O-09 | Schedules and access restrictions enforcement | Medium | Partial | Access rules by MAC in `inet` forward (`access_rules/nftables.rs:160-170`); bypasses not documented. |
| P-01 | No shell | Critical | Pass | Only `linux.rs:98` (argv) and `secrets.rs:139` (`stty`); search for `"sh"|"bash"|"-c"|/bin/sh|popen|system(` finds only a refusal test. |
| P-02 | No argument injection | Critical | Pass | Declared patterns refuse leading `-` (`core/src/reach.rs:229-274`); `--` before targets; BB-12 battery over 47 fields refused every hostile value. |
| P-03 | Generated configuration and scripts are rendered safely | Critical | Pass | Typed values; nft comments stripped (`nft.rs:529-533`); keyfile render refuses control characters (`keyfile.rs:78-96`); systemd units typed (`systemd_timers.rs:147-186`); probe found no extra line or rule. |
| P-04 | No panics or overflow on external input | High | Partial | No `unwrap`/`expect` outside tests; restriction lints report ~40 indexing/arithmetic sites (sampled ones guarded); `overflow-checks` off in release. |
| P-05 | Privilege separation and least privilege | High | Fail | Runs as root (`server/systemd/wickd.service`); the `sudo` prefix allows `install`/`cat`/`rm` of any path, root-equivalent (`linux.rs:139-163`). O15 open (WB2-04). |
| P-06 | Service and OS hardening | Medium | Fail | Shipped units have no sandboxing directives (`server/systemd/*.service`); README offers a snippet, untested. |
| P-07 | Typed domain model | Medium | Partial | Most values typed; way settings (`profile`, `interface`, `country`) are `String`s checked in `check()` and by the reach patterns. |
| P-08 | Command failures are never silent | High | Pass | Exit status and stderr checked, failure undoes (`linux.rs:105-117`, `applier.rs`). |
| P-09 | Test evidence for the dangerous paths | Medium | Partial | 889 tests pass (`cargo test --workspace`); no namespace network tests; no CI. |
| P-10 | Auditability and minimal code | Low | Partial | Security code in few named files; simulated machine and `--dev` ship in the release binary. |

| Group | Score | Scored | NB | Critical failure |
|---|---|---|---|---|
| A Exposure | 57% | 9 | 1 | yes (failed) |
| B Firewall and NAT | 34% | 11 | 0 | yes (failed) |
| C Admin web UI | 90% | 15 | 0 | no |
| D Agent (MCP) | 88% | 14 | 0 | no |
| E Change safety | 73% | 11 | 0 | no |
| F Secrets | 85% | 10 | 0 | no |
| G Wi-Fi | 80% | 8 | 0 | no |
| H DNS and DHCP | 72% | 9 | 0 | no |
| I Routing and IPv6 | 50% | 7 | 0 | no |
| J VPN | 76% | 5 | 0 | no |
| K Privacy | 58% | 5 | 0 | no |
| L Robustness | 70% | 9 | 0 | no |
| M Supply chain | 25% | 8 | 0 | no |
| N Networking code | 82% | 9 | 0 | no |
| O Operability | 54% | 8 | 1 | no |
| P Code quality | 77% | 10 | 0 | no |

Totals: 148 scored, 2 NB (A-07, O-08), 1 N/A (H-10). Results: 62 Pass, 64 Partial, 12 Fail, 10 Unverified. Score 72.0%. Coverage 98.7%.

- Gate: failed. Critical not Pass: A-01 (Partial), A-05 (Partial), B-01 (Fail), B-02 (Fail), B-08 (Fail).
- High Fail or Unverified: C-11, M-02 (Unverified: no advisory database offline), P-05. Three, at the limit.
- Score below 75%.
- Verdict: **Not acceptable for deployment.**

## New attack surface review

### Generated nftables scripts, dnsmasq, hostapd, WireGuard keyfiles, systemd units, tc

- Every generator I read builds its text from checked types: `IfName`, `Ports`, `Protocol`, `Label`, `Cidr`, `Ipv4Addr`, `Mac`, `HostName`, `DomainName`, `Ssid`, `Passphrase`, `EntryName`, `Days`, `TimeOfDay`, `PublicKey`. Free text reaches a file only in three places, each safe: nft rule comments lose `"`, `\` and control characters and are cut at 120 (`packages/router/src/programs/nft.rs:529-533`); the hostapd SSID and passphrase refuse control characters at the type (`wireless_network/mod.rs:125-180`) and the passphrase must not occur elsewhere in the file (round-1 WB-09 fix); keyfile values are GLib-escaped and `render` returns nothing if any part holds a control character (`programs/keyfile.rs:78-110`).
- Way settings that are still plain `String` (`profile`, `interface`, `country`) are checked in `check()` and again by the reach patterns: a `*` is one name of `[A-Za-z0-9._-@]`, never starting with `-` (`core/src/reach.rs:266-274`), and paths may not hold `..` (`:254-257`). A crafted `address-pool.json` with a newline in `interface` would be refused twice (`address_pool/dnsmasq.rs:209`, and the `/etc/wick-dnsmasq/*.conf` pattern).
- Commands are argv only. Free words (`?`, `…`) may not start with `-` or hold control characters (`reach.rs:248-252`). No allowance passes a free word to a program that parses a script (`nft` only ever gets `-f <fixed file>`; `tc`, `ip`, `nmcli` get typed words). The full list of program allowances was extracted and read (about 110 patterns).
- systemd units for schedules hold only a name, a calendar line from typed days and times, and a fixed `ExecStart=/usr/bin/install -D -m 600 /dev/null <due file>` (`schedules/systemd_timers.rs:147-186`); no `%` specifier can appear.
- Black box: the BB-12 battery through 47 fields found no extra line, rule or argument (probe log above).
- Verdict: P-01, P-02, P-03 and G-04 Pass. The one weak spot is defence in depth: the backup allowance (WB2-17).

### Tunnel: x25519-dalek, private-key storage, modes, keys in pages, journal and backups

- The private key is 32 bytes from `od -A n -t x1 -N 32 /dev/urandom`, parsed strictly (`programs/od.rs:29-42`), clamped, and turned into the public key by `x25519_dalek::x25519` (`tunnel/keys.rs:148-170`), with RFC 7748 vectors in tests. Base64 is hand-written but is encoding, not cryptography, and is strict and canonical (`keys.rs:34-72`).
- The key lives only in `/etc/NetworkManager/system-connections/wick-wg*.nmconnection`, written as a secret (mode 0600) through `Command::write_file(...).hiding(&secret)` (`wireguard_nm.rs:568-569`). `PrivateKey` has no `Serialize` and a redacting `Debug` (`keys.rs:115-146`); tunnel settings do not hold it, so backups never carry it. Plans and the journal show `private-key=(hidden)` (test at `wireguard_nm.rs:780`). The `od` answer and the keyfile text sit only in the in-memory look cache; MCP and the API return the status of each look, never its text (`mcp.rs:436-443`, `api.rs:66-73`).
- The old keyfile, if overwritten, is copied into `pending-apply.json` (0600) until Keep. Acceptable.
- Gaps: the tunnel zone wildcard (WB2-11) and the WireGuard door opened whenever a profile has a port (J-04).

### Backup and restore

- Secrets: the gpg way seals with AES-256 and a passphrase file in a 0700 staging folder (`backup/gpg.rs:64-110`); the plain way leaves out secret fields and any text value under a secret-sounding key (`backup/mod.rs:132`). `wickd.json` is never in a copy and never written (`backup/mod.rs:24-29`).
- Restore validation: size cap, format and version, known job ids, known ways, no unknown keys, left-out secrets that fit (`backup/mod.rs:750-818`); then every file is loaded into a fresh copy of its job before Keep (`server/src/lifecycle.rs:703-729`). The copy is JSON, not an archive, so there are no paths, symlinks or traversal.
- Problems: the approver sees no restored value, and the next boot applies restored security settings without review (WB2-03). A restore can downgrade the gatekeeper, the DMZ or Wi-Fi security that way.

### Software update

- The only channel is apt (`software/apt.rs`), whose lists are signed (`Signed-By`). Package names are `[a-z0-9][a-z0-9+.-]{1,}` with no `/`, `=` or `:` (`programs/apt.rs:55-61`), so no local `.deb` path or version pin can be passed, and each must be in `apt list --upgradable` (`software/mod.rs:286-297`). The upgrade is high impact, runs in a transient unit, and cannot be scheduled (`schedules/mod.rs:100`).
- Gaps: no signed update path for wickd itself (it is copied with `scp`), and no rollback (said plainly in the plan notice). M-06 Partial.

### Admin access: scopes, sessions, CSRF, Host and Origin, listen rule

- Scopes: `read` (look), `plan` (+ propose), `apply` (+ apply, keep, undo), enforced per tool in the server (`mcp.rs:239-255,376-383`); the default is `read` (`config.rs:304-307`). Probes confirmed. Plans are not bound to the token (WB2-09).
- Sessions: 256-bit ids, new at login, idle and absolute limits, server-side logout, other sessions end on password change; cookies `HttpOnly; SameSite=Strict; Path=/`.
- CSRF: synchronizer token per session, compared with `subtle::ConstantTimeEq` (`secrets.rs:69-71`); the login form uses a double-submit cookie also compared with `subtle` (`pages.rs:445-450`). Origin must equal `http://<Host>`; `null` and `Sec-Fetch-Site: cross-site` refused for changes.
- Host: an allowlist built from the listen addresses, `localhost:<port>` for loopback, and `hostnames`, checked before anything else.
- Listen rule: loopback, RFC 1918 on `home_interfaces`, 100.64/10 on `tailscale0`; never the uplink, never a wildcard, never a name; when addresses cannot be read, loopback only. Sound, but the bind address is not a WAN boundary on Linux (WB2-02), and it is checked only at start.

### Schedules

- See WB2-14. A schedules plan is always high impact, so an agent's waits for the owner, and the owner sees what each line would run before approving. Lines cannot name `schedules`, `backup`, `admin-access` or `software`. A line runs only with an approval, with a synced clock, through the normal pipeline as its own actor, and is refused if its plan uses another command or a higher impact. Due files live in `/var/lib/wick/schedules/due` (root). No laundering past D-07 was found; the residual risk is content drift.

### Diagnostics and health checks

- `ping -n -c <n> -w <s> -- <target>`, `tracepath -n -m <hops> -- <target>`, `resolvectl query --legend=no -- <target>` (`programs/iputils.rs:30-45`, `programs/resolvectl.rs:29`). The target is an address (not any, multicast or broadcast) or a `DomainName`, and it always follows `--`. Counts, seconds and hops are bounded parameters. No `dig`. No injection path.
- Health checks use in-process probes (TCP connect, HTTP GET with a checked host and path, DNS A query) with a 1024-byte read cap; arming them is high impact, so an agent cannot point them at internal hosts on its own. Blocklists come only from three fixed HTTPS URLs with `--proto =https`, size and time caps and no redirects; there is no SSRF from blocklist URLs. The internet-check URL is an advanced setting (probe: high impact).
- Gaps: WB2-07 (diagnostics on every look under the lock) and WB2-19 (probe deadlines).

### Boot path: `wickd apply-kept`

- It runs as root, only in apply mode, only when no earlier change is stuck, and only for 11 jobs whose work lives in the kernel. It trusts every `/etc/wick/<job>.json` it finds (read without an owner or mode check, `packages/router/src/files.rs:59-67`) and the machine's answers at that moment. Each plan is journaled with the actor "wickd at boot" and kept at once.
- Problems: it runs after the network is up (WB2-01); one unreadable file of any job stops it (WB2-01); it applies settings a restore wrote and nobody reviewed (WB2-03); it reads `ss` before the router's services listen (WB2-21). The unit is marked "not yet tested on the board" in the README.

### Gatekeeper and the other nftables tables

- The gatekeeper's base chains use `policy drop` on input and forward, for IPv4 and IPv6 in one `inet` table. The guest wall, access rules, door forwarding, address sharing and usage each own an `inet wick_<job>` table with `policy accept` chains and only drops, rejects, NAT or counters of their own.
- I looked for a job that assumes its `accept` wins over another base chain. None depends on it for safety. The guest wall says its wall "stands alone ... a drop in any table wins" (`guest_network/nftables.rs:24-25`), which is true for its drops. Its accepts for DHCP and DNS do not override the gatekeeper's policy drop; if the gatekeeper is on and does not list the guest bridge, guests get nothing (fail-closed, a usability trap). Door forwarding relies on the gatekeeper's own `ct status dnat accept` (`gatekeeper/nftables.rs:309`) and checks for NetworkManager's shared table that would reject the knocks (probe: "table ip nm-shared-br-wick turns away every new connection into ...").
- `ct status dnat accept` also lets through connections DNAT-ed by other tables (Docker's published ports). That matches the standard's B-05 wording, but the page could say so.
- IPv6: ICMPv6 errors, ND with hop limit 255 and MLD from link-local are allowed on the uplink, rate-limited (`gatekeeper/nftables.rs:262-279`). Default deny holds only while the gatekeeper is on (WB2-01).

### Privilege separation (O15, round-1 WB-08)

- Not done. See WB2-04. Current state: one root process for the web server, MCP, parsing and command execution; an optional `sudo` prefix whose `install`, `cat` and `rm` must cover any path; no sandboxing in the shipped units. The per-way allowance check (core, then the machine adapter) is a real mitigation inside the process.

### Randomness, cryptography, constant time

- Randomness: `/dev/urandom` for session ids, CSRF tokens, plan ids, MCP tokens, salts and DNS probe ids (`server/src/secrets.rs:29-44`, `packages/router/src/probe.rs:129-136`); keys and the ULA prefix from `od /dev/urandom`. Failure to read means failure, never a weaker value. The simulated machine's `od` fixture is fixed, as documented.
- No hand-written cryptography: Argon2id (`argon2`), BLAKE2b (`blake2`), X25519 (`x25519-dalek`), constant-time comparison (`subtle`); TLS absent.
- Constant time: CSRF and login tokens through `subtle`; passwords and MCP tokens through Argon2 `verify_password`. The 8-character token id that picks the hash is not secret by design.

## Round-1 re-check

| Round-1 ID | Status | Evidence |
|---|---|---|
| WB-01 agent restarts LAN and keeps it | Fixed | Impact now comes from the way's declaration, highest of all commands and undo (`core/src/reach.rs:20-26,201-206`); probes: plans with `nmcli connection up` or a hostapd restart are High and wait for the owner. |
| WB-02 static-lease names hijack reserved names | Partly fixed | `Mac` and `HostName` types refuse group MACs and `RESERVED_NAMES` (`net.rs:233-234`); router's own name refused. Admin `hostnames` not protected (WB2-13). |
| WB-03 login limiter race, eviction, no global limit | Fixed | Counted before hashing under one lock, /64 keying, global budget, paused sources never evicted (`guard.rs:586-629`). |
| WB-04 journal fills disk, buries audit | Partly fixed | Rotation caps disk (`journal.rs:263-275`); history can still be rolled away (WB2-10). |
| WB-05 one host exhausts connections | Partly fixed | Per-address slots and header timeout work (probe); slow bodies do not time out (WB2-08). |
| WB-06 unauthenticated lockout of the agent; Argon2 on async worker | Fixed | Only right-token requests use the token budget (`guard.rs:546`); Argon2 runs in `web::block` (`guard.rs:798-800`). |
| WB-07 listen rule accepts WAN addresses | Fixed | Interface-aware rule, uplink refused (`listen.rs:62-76`, tests). The weak-host gap is new and separate (WB2-02). |
| WB-08 no privilege separation | Not fixed | O15 open (WB2-04). |
| WB-09 redaction masks plan content | Partly fixed | hostapd refuses a password found elsewhere in the file; the restore step hides whole settings files (WB2-03). |
| WB-10 read token can undo | Fixed | `undo` needs `apply`; an agent undoes only an agent's change (`mcp.rs:243`, `lifecycle.rs:747-750`). Token binding still missing (WB2-09). |
| WB-11 road-map checks | Fixed (white-box spot check) | Host bits refused (`road_map/mod.rs:320`); not re-probed. |
| WB-12 silent crash-recovery failures | Fixed | Unusable record moved aside, apply blocked with the reason (`lifecycle.rs:216-275`); Keep fails if the record cannot be cleared (`:657-662`). |
| WB-13 panic during apply | Fixed | `catch_unwind` and recovery from the record (`lifecycle.rs:567-607`). |
| WB-14 async worker blocks on the lifecycle mutex | Partly fixed | Heavy work moved to `web::block`, but async handlers still lock the mutex while looks run commands under it (WB2-07). |
| WB-15 plaintext admin, no re-authentication | Partly fixed | Re-authentication added (`pages.rs:298-330`, `account.rs:126,157`); no TLS (WB2-05). |
| WB-16 renderers write raw strings | Fixed | Checked types at the serde layer; keyfile and nft comment sanitising; BB-12 found nothing. |
| WB-17 audit records incomplete | Partly fixed | MCP calls journaled with token, source, job or plan, keys, outcome, schema refusals; `/api` token reads and owner source addresses not journaled. |
| WB-18 Wi-Fi hardening gaps | Not fixed | WB2-15. |
| WB-19 no supply-chain gates; dev mode in release | Not fixed | WB2-16. |
| WB-20 text fence for agents | Fixed | Cf and bidi removed, cells quoted with `"` and `\` escaped (`text.rs:1-70`). |
| WB-21 smaller correctness items | Partly fixed | `*` can no longer start with `-` (`reach.rs:269`); lease time uses `checked_add` (`devices/mod.rs:227`); the keep deadline still starts from the time taken before apply (fails safe). |
| WB-22 least privilege not default | Fixed | Default scope `read` (`config.rs:304-307`); `wickd token` defaults to read (help text). |
| WB-23 no retention or delete for personal data | Not fixed | Size-only rotation; no delete control (K-01, K-05 Partial). |

## Could not test, and why

- Everything that needs E2 or E3: WAN and LAN scans, real nftables behaviour, NAT timeouts, IPv6 RA and PD, DNSSEC passthrough, DHCP floods, Wi-Fi association, boot order and power loss. Judged from the plan oracle and code; rows marked Unverified where code alone cannot settle them (B-06, H-03, H-09, I-01, I-02, I-03, J-05, L-09, N-03).
- WB2-02 (weak host) and WB2-07 (lock held by slow looks) are white-box only: the simulated machine has no network and answers instantly.
- RustSec advisories (M-02): no `cargo audit` or `cargo deny` and no advisory database on the machine, and installs are not allowed.
- Timing probe BB-13: not run; decided by white-box review of `subtle` and Argon2 (section BB-13 says white-box decides).
- Reproducible builds (M-04): building twice would need a second target folder and toolchain pin; not run.

## What is genuinely good

- The command model: every look and command is matched against a per-way declaration twice (core, then the machine), argv only, no shell, fixed `PATH`, clean environment, time and size limits. Secrets on a command line are refused by core.
- The guard: Host, then Origin, then identity, before any handler; every probe in BB-02, BB-04, BB-05, BB-10, BB-11 and BB-18 got the right answer.
- The agent rules: closed schemas, scopes enforced in the server, high-impact plans wait for a re-authenticated owner, every tool call audited with the token and source, network strings fenced for the model.
- The renderers: checked types end to end; 47 fields of hostile input produced no extra line, rule or argument.
- The pipeline: an undo record before each command, reverse undo on failure or panic, a monotonic keep deadline, recovery at start, atomic owner-only file writes, a hash-chained journal with a verifier on the System page.
- Each firewall job owns one `inet` table and replaces it in one transaction; drift is detected by rule comments; foreign tables are only read.
- 889 tests pass, including hostile-value, CSRF, Host, Origin and crash-recovery tests.
