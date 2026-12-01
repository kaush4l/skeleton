# Round 1: security white-box judgement

Judged against `docs/standard.md` v1.0 (2026-11-30). Independent judge; white-box review of every Rust file in `core/`, `packages/router/`, `server/`, plus black-box probes of the running server (simulated machine) on loopback.

| Field | Value |
|---|---|
| Product version / commit | wickd 0.1.0, `f896a3893e4827b0b6bec9416d17bc0cc433f396` (branch `dev/firmware`) |
| Binary SHA-256 (host release build, aarch64-apple-darwin, rustc 1.100.0) | `e5ce0599987585d96aa33c3cb34730ff7e395f9b651a9924199f43e4df7776aa` |
| Judge | independent white-box security judge (round 1) |
| Dates (UTC) | 2026-12-01T02:00Z to 02:20Z |
| Environments used | E1 only, on macOS (not Linux): `--machine simulated` on 127.0.0.1:8191 (scope `apply`) and :8192 (scope `read`), both stopped afterwards. No E2/E3, so network-layer results come from the plan oracle and code review |
| Default-state tested | Partly: a fresh settings folder with password and token set, `--mode apply` |

## Verdict

**Not acceptable for deployment.**

- The gate fails. Five Critical criteria are Partial: A-01, E-04, E-05, G-04 and P-03.
- Twelve High criteria fail and one more is Unverified. The limit is 3.
- The score is 67.0%, below the 75% bar. Coverage is 67.5%.

No finding here lets a T1 to T3 attacker take the router over. The core design (declared command allowlists, no shell, escape-everything HTML, guard ordering, crash-safe undo record) is sound. What fails is everything around it:

- An unauthenticated LAN client can deny service, through connection exhaustion, the agent rate limit and journal flooding.
- The login limiter can be raced and evicted.
- An agent alone can restart the whole home network, and register `wpad` or other reserved names, because those plans are labelled "low impact".
- The listen-address rule accepts the board's own WAN address.
- The process holds root-equivalent power with no privilege separation.

## Findings, ranked

Counts: Critical 0, High 8, Medium 11, Low 4. EV-nn references point to the evidence log at the end. Line numbers are per file at the commit above.

### High

**WB-01: an agent can restart the whole LAN and Wi-Fi with no human, and keep the change itself** (D-04, E-07, LLM06; D-07 note)
- Evidence: `packages/router/src/concepts/address_pool/nm_shared.rs:167-190` builds a step that runs `nmcli connection up <profile>` and `systemctl restart hostapd@<ap>.service` (`restart_commands`, :194-200). Its own notice (:182) says "every device drops for a few seconds, and Wi-Fi devices too".
- That step is still marked `low_impact()` when only fixed addresses change (:187-189). The plan text says "low impact: cannot cut anyone off or open the router up".
- `server/src/lifecycle.rs:310` (default autonomy `low`) lets the agent run it. `lifecycle.rs:380` lets the agent keep it. EV-10: propose, apply and keep all happened by the agent in the same second (journal 02:06:47Z).
- Attacker: a prompt-injected agent with the default apply-scope token alternates two fixed-address lists. Each cycle bounces every wired and Wi-Fi client, about 15-20 outages a minute within the 60 calls/min limit, with no owner approval.
- The same path can also cut a device off: it can give a fixed address that another device currently holds, since there is no check against live leases.
- Fix:
  - Mark any step that restarts a shared service (`nmcli connection up`, `systemctl restart hostapd@*`) as `Impact::High`. That covers every nm-shared plan.
  - Derive impact from the commands a step runs, through a core table of "disruptive" allowances, rather than from a hand-written call.
  - Add a per-token apply budget, for example 1 apply per 10 minutes.

**WB-02: DHCP static-lease names can hijack reserved names; reserved MACs accepted** (H-08, H-07, N-06)
- Evidence: `packages/router/src/concepts/address_pool/mod.rs:206-219` accepts any RFC 1123 label (`is_host_name`, `net.rs:124`).
  - It has no denylist for `wpad`, `isatap`, `localhost`, the router's own `hostnames`, or existing static names.
  - `parse_mac` (`net.rs:89-99`) accepts `ff:ff:ff:ff:ff:ff`, `01:00:5e:00:00:01` and `00:00:00:00:00:00` (EV-11, EV-19).
  - `fixed_file` (`nm_shared.rs:205-215`) writes `dhcp-host=<mac>,<ip>,<name>` into NetworkManager's dnsmasq, which publishes the name in DNS.
- EV-10: the agent registered `wpad` and kept it without approval (WB-01 path).
- Attacker: T4 (or T2 through an agent) points `wpad` at a LAN host it controls, so Windows proxy auto-discovery sends clients' web traffic through the attacker. A name equal to the router's own name can phish the plaintext login page (see WB-07 and C-11).
- The client-supplied hostname path is left to NetworkManager's dnsmasq defaults, with no `dhcp-ignore-names` for `wpad`.
- Fix:
  - Refuse reserved names, the router's names and duplicates of static names.
  - Refuse multicast, broadcast and all-zero MACs.
  - Write `dhcp-name-match=set:wpad-ignore,wpad` and `dhcp-ignore-names=tag:wpad-ignore` into the snippet.
  - Make adding a named lease `Impact::High`.

**WB-03: the login limiter can be raced and evicted, and has no global limit** (C-06, L-05, L-06)
- Evidence: `server/src/pages.rs:367` checks `paused()` before hashing. The failure is counted only after Argon2 finishes (`pages.rs:373` calling `guard.rs:302-318`), so concurrent attempts all pass the check.
- EV-07: 60 concurrent wrong passwords from one address with `login_tries=5` gave 23 Argon2 verifications. RSS went from 4.5 MiB to 102 MiB (19 MiB per hash; about 1.2 GiB with all 64 connections).
- The table holds 256 addresses and evicts the oldest (`guard.rs:141`, :308-312). An attacker cycling through 257 LAN addresses gets unlimited tries.
- There is no global limiter, and attempts are recorded without MAC.
- Fix:
  - Reserve the attempt (increment the count and an in-flight counter) under the lock before hashing.
  - Allow at most 1-2 concurrent hashes through a semaphore, with a global token bucket.
  - Never evict a source that is still paused; key IPv6 sources by /64.
  - Record the MAC when the client is on-link.

**WB-04: an unauthenticated client can fill the disk and bury the audit trail through the journal** (E-10, O-04, L-05)
- Evidence: every refused or wrong login writes a journal line (`server/src/pages.rs:368`, :375). The journal is append-only with no size cap, rotation or chain (`packages/router/src/journal.rs:94-105`). The overview shows only the last 10 lines (`pages.rs:148`).
- EV-08: 3,000 paused `POST /login` requests in 0.35 s added 246,000 bytes, about 700 KB/s, or tens of GB a day on a fast host.
- Attacker: a T2 client fills `/var/lib/wick`. The settings and pending-record writes then fail (apply fails closed, but Keep can no longer save settings), and real security events are pushed out of view.
- Fix:
  - Aggregate refusal lines (one per source per pause window).
  - Cap and rotate the journal while keeping a minimum history.
  - Hash-chain the entries (O7).

**WB-05: one LAN host can exhaust the admin connections** (L-02)
- Evidence: `server/src/main.rs:232-236` sets 1 worker (default, `config.rs:125-133`), `max_connections` 64, a 5 s header timeout and no per-source cap.
- EV-09: 200 slow-header sockets from a single host made 11 of 12 legitimate `GET /login` requests time out (8 s) over 20 s. With 70 sockets, latency reached 4.5 s.
- Attacker: any unauthenticated LAN or Wi-Fi client locks the owner out of the UI, including Undo, and out of MCP.
- Fix:
  - Cap connections per source address (for example 8).
  - Raise the global cap with fair accept.
  - Use a shorter head timeout for unauthenticated connections, and keep a few slots for existing sessions.

**WB-06: an unauthenticated client can lock out the agent; the token is checked with Argon2 on the async worker** (D-13, L-02)
- Evidence: `server/src/guard.rs:255` counts every `/mcp` and `/api` request against one global 60-per-minute window (`within_rate`, :272-279) before the token is verified (:264-266).
- EV-06: 61 unauthenticated POSTs made the real token get `429` on both `/mcp` and `/api/concepts`.
- Each check also runs Argon2 (19 MiB, about 20 ms on this host and several times longer on the board) inline in the middleware, on the only async worker.
- Fix:
  - Count failures per source in a separate bucket, and limit per token after authentication.
  - Verify the 256-bit random token with SHA-256 and a constant-time compare; Argon2 adds nothing for a high-entropy token. Run any slow check in `web::block`.

**WB-07: the listen rule accepts WAN-side addresses, including this board's uplink** (A-02, A-01, A-10, C-11)
- Evidence: `server/src/listen.rs:22` allows any address in 10/8, 172.16/12, 192.168/16 and 100.64/10, by address class only. Nothing checks which interface holds the address, and nothing re-checks when addresses change.
- The board's own recording (EV-20, `packages/router/fixtures/board/ip-addr.json`, `ip-route-all.json`) has the uplink `wlx020000000a90` at `192.168.10.212/22`, with the default route via `192.168.8.1`. `--listen 192.168.10.212:8088` is accepted silently.
- That serves the plaintext admin UI and MCP to the upstream hotspot network. ISP CGNAT WAN addresses also fall in 100.64/10.
- There is no firewall rule behind the bind (O12), so a single configuration line exposes admin on WAN.
- Fix:
  - Resolve each listen address to its interface at start and on netlink address events.
  - Accept only interfaces in the LAN zone (the home bridge) or `tailscale0` by name.
  - Refuse the interface that holds the default route, and show remote-access state on every page.

**WB-08: no privilege separation; the network-facing process has root-equivalent power** (P-05, P-06)
- Evidence: one process parses HTTP and MCP and runs commands (`packages/router/src/linux.rs:81-110`).
- Both documented deployments are root-equivalent:
  - The README unit runs as UID 0 (no `User=`) with `/etc/NetworkManager/dnsmasq-shared.d` writable; `dhcp-script=` there runs as root.
  - The sudo option needs `install -D -m … -- <src> <dst>`, `cat -- <any>` and `rm -f -- <any>` (`linux.rs:121, 140, 148`), which amounts to arbitrary root file write, read and delete.
- The unit also has no `Restart=`.
- Attacker: any logic bug in the web tier becomes root on the router.
- Fix:
  - Run an unprivileged front end under its own user.
  - Add a small root executor on a Unix socket that accepts only typed plan steps, re-applies the `reach` allowlists, and writes files itself (with `O_NOFOLLOW`, no generic `install`/`cat`/`rm`).
  - Ship and test the unit with `User=`, `Restart=on-failure` and `SystemCallFilter=`.

### Medium

**WB-09: secret redaction can mask arbitrary plan content from the approver** (E-02, F-06, D-07)
- Evidence: `core/src/plan.rs:229-231` replaces every occurrence of the secret string across the whole rendered file. `hostapd.rs:160` marks the new password as that secret.
- EV-14: password `ignore_broadcast_ssid=1` together with `hidden=true` displays that config line as `(hidden)`, so an agent seeking approval can hide any one line it changes.
- It is also an equality oracle (SSID = guess shows `(hidden)` when the guess is the current passphrase).
- Fix: redact by position (the value of `wpa_passphrase=` only), or refuse a passphrase that occurs anywhere else in the rendered file.

**WB-10: a read-scoped token can undo any change in flight** (D-04)
- Evidence: `server/src/mcp.rs:275` maps `undo` to `Scope::Read`; `lifecycle.rs:401-409` lets anyone undo.
- EV-13: the owner applied a channel change, and the `read` token's `undo` reverted it and restarted hostapd.
- A "read-only" agent under prompt injection can veto every owner change and bounce Wi-Fi.
- The default scope is also `apply`; see WB-22.
- Fix: undo needs the `apply` scope, and an agent may undo only changes it applied itself.

**WB-11: road map checks miss default-route equivalents, bad next hops and connected-prefix overlaps** (I-04, N-02, N-04, E-07)
- Evidence: `packages/router/src/concepts/road_map/mod.rs:291` guards only the literal `default`, and `Cidr` is not canonicalised (:230). EV-12: `0.0.0.0/0 via 10.77.0.5` produces a ready plan `ip route replace 0.0.0.0/0 … metric 0`, which overrides the DHCP default route (metric 100) with the guard off.
- `reachable` (:313-319) accepts as next hop the router itself (`10.77.0.1`), the network and broadcast addresses, a missing `out` interface, and a multicast destination.
- A route to the home prefix with a lower metric is accepted on purpose (test at :454, "another cost is another road"). That sends all LAN traffic to one host.
- Fix:
  - Canonicalise `/0` to `default`.
  - Reject local, network and broadcast next hops and unknown interfaces.
  - Refuse prefixes that overlap connected or home networks unless explicitly flagged, with a lock-out warning in the plan.

**WB-12: failures on the crash-recovery path are silent and can make an un-kept change permanent** (E-05, E-08, P-08)
- Evidence: an unreadable, corrupt or unknown-way pending record returns a report (`packages/router/src/applier.rs:251-264`) that `server/src/lifecycle.rs:155-158` only prints to stderr. Start continues, nothing reaches the journal or UI, and the next apply overwrites the record (`applier.rs:282`).
- `lifecycle.rs:388` ignores a failure of `pending.clear()` on Keep, so a kept change would be undone at the next start.
- Fix:
  - Enter observe mode with a banner while an unrecoverable record exists.
  - Move the record aside instead of overwriting it.
  - Make Keep fail if the clear fails, and ship `Restart=on-failure`.

**WB-13: a panic during apply leaves the change half-applied, with no timer** (E-04, L-06)
- Evidence: `lifecycle.rs:354-358` moves the keeper to `Applying`, then calls the applier. A panic unwinds out of `web::block`, and the mutex is recovered (`main.rs:74`), but no undo runs.
- `Tick` ignores the `Applying` stage, and every later apply is refused until a restart.
- No panic reachable from input was found in the applier, so this is the panic half of "failure handling covers panics and timeouts".
- Fix: `catch_unwind` around `applier::apply` and undo on panic.

**WB-14: the single async worker blocks on the lifecycle mutex** (L-02, L-06)
- Evidence: async handlers lock `wick.life()` directly at `server/src/pages.rs:69`, :130, :190, :263, :368, :375, :379, and `api.rs:24`.
- Blocking work holds that same mutex for up to `command_time_limit × commands` (20 s per command). With the default single worker, the whole HTTP server, including the Undo button and MCP, freezes during a slow look or apply.
- Fix: never lock the lifecycle on the async thread. Read a snapshot (`RwLock`/arc-swap) for rendering, and put all lifecycle calls in `web::block` with a timeout.

**WB-15: plaintext admin, no re-authentication for high-impact actions** (C-11, C-12)
- Evidence: there is no TLS anywhere (`Cargo.toml` turns actix TLS off), and remote use through Tailscale/100.64 is allowed (WB-07).
- `approve` and `apply` (`pages.rs:203-248`) accept a session with CSRF only. Both are documented as open (O8, O9).
- Fix: a per-device self-signed certificate (or a documented trust mechanism), plus password re-entry for approve and apply of high-impact plans.

**WB-16: renderers write raw strings; safety rests only on `check()`** (G-04, P-03, P-07, F-06)
- Evidence: `hostapd.rs:231` writes `ssid={}` and :240 writes `wpa_passphrase={}`; `nm_shared.rs:205-215` writes `dhcp-host=`. None of them escape or re-validate.
- The settings are plain `String`s. The Wi-Fi password sits in a struct that derives `Debug` and `Serialize` (`wireless_network/mod.rs:94`, :108). `Concept::load` (`concept.rs:297-309`) checks only the tuning.
- No exploit was found. Every plan path runs `Job::check`, and black-box SSIDs with `\n` or 33 bytes were refused (EV-17). The criteria still require type-level validation and format escaping.
- Fix:
  - Use `Ssid` and `Passphrase` newtypes with validating `TryFrom`, and write the SSID as `ssid2=<hex>`.
  - Use a `Secret` wrapper with a redacting `Debug` and serialisation only by the settings-file writer.
  - Re-validate the full settings on load.

**WB-17: audit records are incomplete** (D-14, E-09)
- Evidence: `mcp.rs:283-290` writes "agent called X: done/refused" with no arguments and no plan id. Calls whose arguments fail the schema return at `?` before the journal line, and unknown tool names are never journaled (:276).
- Plan actions carry no source address. Each MCP `look` is journaled only as "agent called look", without saying which personal-data job was read.
- Fix: write the audit record in `endpoint()` before dispatch and after the outcome. Include the tool, redacted arguments, plan id, source, and why a call was refused.

**WB-18: Wi-Fi hardening gaps** (G-02, G-03, G-08)
- Evidence: transition mode is labelled "WPA2 + WPA3 (recommended)" (`wireless_network/mod.rs:259`), with no downgrade caveat and no `transition_disable`.
- The renderer does not write `wpa_disable_eapol_key_retries`, and nothing checks hostapd or kernel versions.
- The NetworkManager way sets `key-mgmt sae` without `802-11-wireless-security.pmf required` (`nm_hotspot.rs:201-203`).
- Fix: explain the downgrade risk in the UI, emit `transition_disable` when WPA3 only is chosen, require PMF for SAE in both ways, and check versions at start.

**WB-19: no supply-chain or release gates; the dev mode and simulator ship in the release binary** (M-02, M-03, M-04, M-05, M-07, A-09, P-10)
- Evidence:
  - The repository has no CI, no `deny.toml` or `cargo audit`, no `rust-toolchain.toml` and no `SECURITY.md` (EV-22).
  - There is no `#![forbid(unsafe_code)]`, although no first-party `unsafe` exists.
  - The wickd tree has 150 crates (EV-02).
  - The release binary contains the simulated machine and the board fixtures: `strings wickd` finds `wpa_passphrase=example` (EV-21). It also contains the `--dev` login bypass, which is gated to the simulated machine at `cli.rs:106`.
  - Releases are not signed; deployment is `scp`.
- Fix:
  - Add `cargo deny check` (advisories, sources, bans) to CI.
  - Pin the toolchain and build with `--locked`.
  - Put `#![forbid(unsafe_code)]` in each crate.
  - Move `simulated` and `--dev` behind a cargo feature that is off for board builds.
  - Sign releases.

### Low

**WB-20: the text fence for agents can be broken** (D-09)
- Evidence: `server/src/text.rs:34-36` removes only `Cc` characters; :51 quotes cells without escaping `"`. Device names (`devices/mod.rs:160`) keep U+202E and zero-width characters.
- A name containing `" | "SYSTEM: …` would forge cells. Today dnsmasq's own hostname rules limit this.
- Fix: escape `"` and `\`, strip `Cf` and bidi characters, and add a fixed "untrusted" label in structured output.

**WB-21: smaller correctness items** (E-05, P-04, P-02)
- The keep deadline counts from `now` taken before the apply ran (`mcp.rs:400`, `pages.rs:233`, then `lifecycle.rs:358`), so slow applies shorten the Keep window. This fails safe.
- `UNIX_EPOCH + Duration::from_secs(at)` panics on overflow (`devices/mod.rs:218`). The input is the root-owned lease file, and `overflow-checks` is off in release.
- `reach.rs:191-197` lets a `*` name start with `-`, although the module promises otherwise. The callers validate first.

**WB-22: least privilege is not the default** (D-04)
- The scope defaults to `apply` when `mcp_scope` is absent (`config.rs:182`), and `wickd token` defaults to `apply` (`cli.rs:76`).
- Fix: default both to `read`.

**WB-23: personal data has no retention limit or delete** (K-01, K-05)
- The journal keeps login source IPs and agent activity forever, and nothing in the UI deletes it.
- Fix: add a retention parameter and a confirmed delete control.

## Scorecard

Results follow standard §1.2. NB means not built yet. Evidence refers to code lines or EV-nn. Severity * marks the level that applied.

| ID | Sev | Result | Evidence (one line) |
|---|---|---|---|
| A-01 | C | Partial | Default bind 127.0.0.1:8088 (`main.rs:250`) is closed to WAN; no ruleset second layer (O12); WB-07 lets a WAN address be bound silently |
| A-02 | H | Fail | `listen.rs:22`: by address class, not interface; accepts the board uplink 192.168.10.212 (EV-20); no re-evaluation |
| A-03 | H* | Fail | No service inventory document; product drives hostapd and NM dnsmasq; WAN reachability unverified (E1 only), so High applied |
| A-04 | H | NB | No function can be switched off yet |
| A-05 | C | NB | No firewall; the only exposure rule (listen) is consistent for v6: `::1` only, v4-mapped unmapped (`listen.rs:35-38`) |
| A-06 | H | NB | No guest network |
| A-07 | C* | NB | No UPnP/PCP |
| A-08 | H | Unverified | dnsmasq binding is NM's; snippet applies to every shared profile; no E2 |
| A-09 | M | Partial | No version before auth; `--dev` mode and simulator fixtures in release binary (EV-21); "no password/no token set" disclosed pre-auth |
| A-10 | H | Fail | Remote (Tailscale/CGNAT) admin allowed with no TLS, no HIC enablement, no UI indicator |
| B-01 | C | NB | No firewall job |
| B-02 | C | NB | No firewall job |
| B-03 | H | NB | No firewall job |
| B-04 | H | NB | No firewall job |
| B-05 | M | NB | No port forwards |
| B-06 | M | NB | No NAT job |
| B-07 | M | NB | No firewall job |
| B-08 | C | NB | No firewall job |
| B-09 | M | NB | No firewall job |
| B-10 | H | NB | No firewall job |
| B-11 | H | NB | No firewall job |
| C-01 | C | Pass | `guard.rs:188-236` default-deny with explicit public list; EV-04 every non-public route 303/401 |
| C-02 | C | Pass | CSRF token on every POST (`pages.rs:171,228,389,402`), Origin and Sec-Fetch-Site (`guard.rs:204-213`), login double-submit; EV-15 |
| C-03 | H | Pass | Method-specific routes; TRACE 405; JSON content-type enforced (`mcp.rs:53-57`); GET changes nothing (EV-15) |
| C-04 | H | Pass | 256-bit `/dev/urandom` ids (`secrets.rs:34`), fresh per login, HttpOnly, SameSite=Strict, Path=/ (no TLS, so no Secure/`__Host-`) |
| C-05 | H | Pass | Idle and absolute limits (`guard.rs:246`), server-side logout (EV-15), password change needs restart, which clears sessions |
| C-06 | H | Fail | WB-03: race (23 tries vs 5, EV-07), eviction at 256, no global limit, no MAC |
| C-07 | C | Pass | Single escaping renderer (`html.rs:30-44`); no raw-HTML sinks; EV-17 hostile SSIDs inert |
| C-08 | M | Pass | Strict CSP, nosniff, no-referrer, frame-ancestors none, base-uri/object-src none on every response (`guard.rs:364-377`); HSTS n/a (no TLS) |
| C-09 | H | Pass | Host allowlist before auth, absolute-form and duplicate Host refused (`guard.rs:196-203`, EV-05) |
| C-10 | H | Pass | No CORS headers, no WebSocket/SSE, `/mcp` GET is 405 after auth |
| C-11 | H* | Fail | No TLS on LAN or remote paths; remote access exists, so High applied |
| C-12 | M | Fail | No re-authentication for approve/apply (WB-15) |
| C-13 | C | Pass | No default or hidden accounts; `--dev` bypass refused with the real machine (`cli.rs:106`) |
| C-14 | H | Pass | No disk static serving; paths from ids (`html.rs:47`); file allowlist with `plain_path` (`reach.rs:179`) |
| C-15 | M | Partial | Generic for panics; but raw file paths and the full argv with stderr reach pages and agents (`linux.rs:105-110`) |
| D-01 | C | Pass | Token only in `Authorization: Bearer` before dispatch; query token 400, cookie 401 (EV-05) |
| D-02 | C | Pass | Foreign and `null` Origin 403 before auth (EV-05); note: own origin is allowed for MCP, so the allowlist is not empty |
| D-03 | H | Partial | 256-bit CSPRNG token stored as Argon2id, shown once; single token, no expiry, no list or revoke without editing the file and restarting |
| D-04 | H | Fail | Read token can call mutating `undo` (EV-13); "low impact" label wrong (WB-01); default scope apply |
| D-05 | H | Pass | Closed schemas plus `deny_unknown_fields` (`mcp.rs:228-251`); same `Concept::propose` validators; extra `force` refused (EV-16) |
| D-06 | C | Pass | Every tool goes through `Lifecycle` (`mcp.rs:294-439`); no direct command or file write in handlers |
| D-07 | C | Pass | Agent high-impact plan waits; approve needs a session and CSRF, token gets 401 (EV-13 control, `lifecycle.rs:303-323,330-340`); see WB-01 for wrong low-impact labels outside the §0.3 HIC classes |
| D-08 | C | Pass | `wickd.json` (scope, autonomy, keep window) is not writable by any tool (`config.rs`, no tool writes it) |
| D-09 | H | Partial | Control characters stripped and lengths capped (`text.rs`); quotes not escaped, bidi/format characters kept (WB-20) |
| D-10 | H | Partial | Secret fields blanked (`mcp.rs:322`, `api.rs:58`); personal data (MACs, hostnames) open to any read token, no separate scope |
| D-11 | H | Pass | No HTTP client or diagnostics tool in code (EV-22); no token passthrough |
| D-12 | H | Pass | EV-16: batch, bad version, bad id, bad UTF-8/BOM give correct errors; notification 202 with no effect; size limit 64 KiB |
| D-13 | M | Partial | Applies serialised, command timeouts, survives disconnect (`web::block`); rate limit global and before auth (WB-06) |
| D-14 | H | Partial | Journaled, but without arguments or plan id; schema-failure calls not logged (WB-17) |
| E-01 | H | Partial | Pure checks over settings (`concept.rs:248-270`); missing overlap and route checks (WB-11), reserved names (WB-02) |
| E-02 | H | Partial | Executor runs the rendered `Proposal` object (`lifecycle.rs:356`); redaction masking (WB-09); `sudo install` wrapper and whole file (not a diff) shown |
| E-03 | H | Partial | 128-bit single-use plan ids, lifetime, one in flight (`lifecycle.rs:275-291`); no base-version check, and empty-plan saves don't invalidate other plans (`lifecycle.rs:347-352`) |
| E-04 | C | Partial | Per-command undo record and reverse undo (`applier.rs:190-239`); panic mid-apply leaves it half-applied (WB-13) |
| E-05 | C | Partial | Monotonic deadline, persisted record, recovery tested; recovery failure silent and overwritable (WB-12) |
| E-06 | H | Partial | Restores files and runs undo commands; no snapshot or verification of the result, no drift report |
| E-07 | H | Partial | Notices for Wi-Fi rejoin; not tied to the requester's path; default-route override not flagged (WB-11) |
| E-08 | H | Partial | `files.rs:20-39` tmp+fsync+rename+dir fsync; machine writes (`linux.rs:232-254`, `install`) lack dir fsync; corrupt settings stop start (good) |
| E-09 | M | Partial | UTC time, actor and plan id; no source on plan actions, no diff summary |
| E-10 | H | Fail | No chain, no rotation, unauthenticated flooding (WB-04, EV-08) |
| E-11 | M | Partial | Unchanged config gives an empty plan (`hostapd.rs:151`, `nm_shared.rs:158`); no reconciliation after restart (routes lost on reboot) |
| F-01 | C | Pass | No default password; login impossible and MCP 401 until set (`config.rs:242-244`, `guard.rs:261`) |
| F-02 | H | Partial | ≥15 and ≤256 characters, no composition rules; 9-entry blocklist (`secrets.rs:65`), no breached list or context words, no meter, no old-password change |
| F-03 | H | Pass | Argon2id m=19456 t=2 p=1, 16-byte salt, PHC string, library verify (`secrets.rs:48-59`) |
| F-04 | H | Pass | `wickd.json` must be 0600 (`config.rs:245`); settings, pending, journal, hostapd conf 0600; staging 0700 |
| F-05 | C | Pass | No keys or credential literals in source (EV-22); fixture passphrase is synthetic test data |
| F-06 | H | Partial | Hidden in plan, journal, API and MCP; masking (WB-09); password in a type that derives `Debug`/`Serialize` (WB-16) |
| F-07 | H | Pass | `reach.rs:142-148` refuses secrets on argv; passphrase only in a 0600 file; env cleared (`linux.rs:91`) |
| F-08 | H | NB | No backup/restore |
| F-09 | H | Pass | `/dev/urandom` for all ids, salts and tokens; constant-time CSRF (`secrets.rs:40-45`); Argon2 verify for secrets |
| F-10 | M | NB | No factory reset; rotation only by CLI and restart |
| G-01 | C | Pass | Only WPA2/WPA2+3/WPA3 enum; `wpa=2`, `rsn_pairwise=CCMP` (`hostapd.rs:237-251`); empty password refused (:140); NM way `wpa-psk`/`sae` |
| G-02 | H | Partial | hostapd: `ieee80211w=2` for WPA3, `sae_require_mfp=1`, `sae_pwe=2`; NM way does not require PMF (WB-18) |
| G-03 | M | Partial | WPA3-only selectable; transition mode "recommended" with no caveat, no `transition_disable` |
| G-04 | C | Partial | 1-32 bytes, no control characters, 8-63 printable ASCII enforced in `check()`; no format escaping or type-level validation (WB-16); no exploit found |
| G-05 | M | Pass | Adopt-only; no default SSID or passphrase is ever generated |
| G-06 | H | Pass | Renderer writes no `wps_*` keys (hostapd default off) |
| G-07 | H | NB | No guest SSID (an `ap_isolate` toggle exists) |
| G-08 | M | Fail | No version checks or `wpa_disable_eapol_key_retries` |
| H-01 | H* | NB | No DNS forwarder job |
| H-02 | H | NB | No DNS job |
| H-03 | M | NB | No DNS job |
| H-04 | M | NB | No DNS job |
| H-05 | H | NB | No DNS parser |
| H-06 | M | NB | No ad blocking |
| H-07 | H | Partial | MAC, subnet, network/broadcast/router address and uniqueness checked (`address_pool/mod.rs:221-279`); reserved MACs, live-lease conflicts, hostname charset from leases not checked |
| H-08 | H | Fail | WB-02: `wpad`, `localhost`, router names accepted; agent registered `wpad` (EV-10) |
| H-09 | L | NB | DNS options not managed |
| H-10 | L* | NB | No captive portal |
| I-01 | M | NB | No IPv6 RA/PD |
| I-02 | M | NB | No prefix delegation |
| I-03 | M | NB | No RA/sysctl management |
| I-04 | M | Partial | Canonical prefix and `/33` refused; router/network/broadcast next hop, missing interface, `0.0.0.0/0` guard bypass accepted (EV-12) |
| I-05 | M | NB | No policy rules (table ids limited to 1-252) |
| I-06 | M | NB | Sysctls not managed |
| I-07 | L | NB | No MTU control |
| J-01 | H | NB | No WireGuard |
| J-02 | H | NB | No WireGuard |
| J-03 | H | NB | No WireGuard |
| J-04 | M | NB | No WireGuard |
| J-05 | M* | NB | No WireGuard |
| K-01 | M | Partial | `docs/manual/devices.md:117` privacy note; device list is live (not stored); journal IPs kept with no retention |
| K-02 | M | NB | No DNS logging exists |
| K-03 | H | Pass | wickd opens no outbound connections (no client crates or sockets, EV-22) |
| K-04 | M | Pass | Private (locally administered) MACs marked and explained (`devices/mod.rs:187-189`) |
| K-05 | M | Fail | Journal (IPs, activity) cannot be deleted from the UI |
| L-01 | H | Pass | 64 KiB body cap before buffering, 431 headers, 400 URL, serde depth (EV-16) |
| L-02 | H | Fail | WB-05 (EV-09), WB-06, WB-14; framing conflicts rejected (EV-18) |
| L-03 | M | Partial | Timeout and output cap (`linux.rs:96-110`); kills only the direct child (`sudo` grandchild survives), reader threads leak |
| L-04 | M | NB | No diagnostics |
| L-05 | M | Partial | Sessions, plans, failures capped; journal unbounded; device list unbounded in memory up to the 4 MiB answer limit |
| L-06 | H | Partial | `panic=unwind` plus poison recovery; panic mid-apply stuck (WB-13); Argon2 memory spikes (EV-07) |
| L-07 | H | Partial | Start does not flush network state; helpers not supervised; documented unit has no `Restart=` |
| L-08 | M | Pass | `Instant` for sessions, limiter and keep (`main.rs:69-71`); time sync not built |
| L-09 | M | Pass | No WAN dependency in any request path |
| M-01 | M | Partial | `Cargo.lock` committed, exact pins with stated purpose; 150 crates, duplicate `syn` 2/3, no SBOM |
| M-02 | H | Fail | No advisory gate in repo; audit tools absent on this host, so advisory status unverified |
| M-03 | M | Partial | No first-party `unsafe` (EV-22) but no `forbid(unsafe_code)`; dependency `unsafe` not inventoried |
| M-04 | M | Partial | Pinned deps; no `rust-toolchain.toml`, `--locked` or reproducibility check |
| M-05 | M | Fail | No signing or provenance; deploy by `scp` |
| M-06 | H | NB | No updater |
| M-07 | M | Fail | No `SECURITY.md`; UI shows no version |
| M-08 | M | Partial | Fixed `PATH` of system folders, env cleared, needs probed (`linux.rs:91,186-190`); no version checks |
| N-01 | H | Pass | `std::net` parsers reject octal/short/hex/trailing/zone forms (EV-19); typed values downstream |
| N-02 | H | Partial | Prefix bounds and host bits checked; `/0` not canonicalised to default (WB-11); `/024` silently accepted |
| N-03 | M | Partial | `reachable()` uses any connected route, not longest-prefix match (`road_map/mod.rs:313-319`) |
| N-04 | H | Fail | No route vs connected-prefix overlap check (test :454 accepts the LAN prefix via a host); no lease vs live-lease checks |
| N-05 | M | NB | No port fields |
| N-06 | M | Partial | Hostnames RFC 1123; MAC broadcast/multicast/zero accepted (EV-19) |
| N-07 | H | Pass | `is_interface_name` (`net.rs:114-120`) and `is_one_name` path check; no `/proc/sys` path building |
| N-08 | M | NB | No schedules |
| N-09 | M | Partial | Unit tests with hostile values and golden template; no fuzz or property tests |
| O-01 | M | NB | No WAN health job (`core/health.rs` unused) |
| O-02 | M | NB | No multi-WAN |
| O-03 | M | NB | No multi-WAN |
| O-04 | M | Partial | UTC, line-safe journal; no severity, no cap or rotation (WB-04) |
| O-05 | L | Partial | Mode, machine, devices shown; no version, firewall or login-attempt view |
| O-06 | L | NB | No SQM |
| O-07 | M | NB | No DDNS |
| O-08 | H | NB | No reverse proxy |
| O-09 | M | NB | No access schedules |
| P-01 | C | Pass | Only `linux.rs:90` (argv) and `secrets.rs:113` (`stty echo`) spawn processes; no shell (EV-22) |
| P-02 | C | Pass | Every argv value typed or validated, then re-checked against declared patterns with leading-`-` refusal (`reach.rs:153-176`); `--` before paths |
| P-03 | C | Partial | Generated files built from validated values only through `check()`; renderer neither escapes nor rejects (WB-16); no exploit found |
| P-04 | H | Pass | Clippy restriction lints reviewed (EV-03); no panic reachable from attacker input (lease-file overflow only from root-owned file) |
| P-05 | H | Fail | WB-08 |
| P-06 | M | Partial | README unit has `NoNewPrivileges`, `ProtectSystem=strict` and others but is untested and not shipped; no `User=` |
| P-07 | M | Partial | `Cidr`/MAC parsers exist, but settings store `String`s and sinks take `&str` |
| P-08 | H | Partial | Exit status and stderr checked, failure triggers undo (`applier.rs:208-213`); `pending.clear()` failure ignored on Keep (WB-12) |
| P-09 | M | Partial | Tests for guard, escaping, rollback, crash recovery (EV-01); no namespace tests, no CI |
| P-10 | L | Pass | Auth in `guard.rs`, renderers in `html.rs`/`text.rs`, apply in `applier.rs`/`lifecycle.rs`; each critical criterion verifiable in 1-3 files |

### Totals and per-group view

- **Totals:** 151 criteria. 39 Pass, 45 Partial, 17 Fail, 1 Unverified, 49 NB.
- **Gate:** five Critical criteria are Partial: A-01, E-04, E-05, G-04, P-03.
- **High results:** 12 Fail and 1 Unverified (A-08). Both count against the verdict.

| Group | Score | Coverage |
|---|---|---|
| A | 19% (has a Critical Partial, so reported as failed) | 60% |
| B | n/a | 0% |
| C | 85% | 100% |
| D | 83% | 100% |
| E | 46% (Critical Partials, failed) | 100% |
| F | 90% | 80% |
| G | 71% (G-04 Partial, failed) | 88% |
| H | 25% | 20% |
| I | 50% | 14% |
| J | n/a | 0% |
| K | 73% | 80% |
| L | 57% | 89% |
| M | 24% | 88% |
| N | 60% | 78% |
| O | 50% | 22% |
| P | 70% (P-03 Partial, failed) | 100% |

## What is genuinely good

- **Command reach is enforced twice.** Each way declares programs, argument patterns and files as data. Both core (`reach.rs:105-151`) and the machine (`machine.rs:74-86`) refuse anything undeclared. Any free word starting with `-` is refused, and secrets on argv are refused as a plan problem. This is a real barrier against argument injection (P-01, P-02, F-07).
- **External programs are run tightly.** There is no shell anywhere. The environment is cleared, `PATH` is fixed, and every run has a time limit and an output cap.
- **Output encoding is centralised.** One renderer escapes every string, and the CSP allows no inline script. Markdown links are scheme-filtered. Hostile SSIDs rendered inert in practice.
- **The guard runs in the right order.** Host allowlist (including absolute-form and duplicate Host), then Origin and Sec-Fetch-Site, then authentication, then routing, with hardening headers on refusals too.
- **Credentials are handled well.** The MCP token is accepted only in the header. The password and token are stored as Argon2id hashes. Session, CSRF and plan ids are 256/128-bit values from `/dev/urandom`. CSRF tokens are compared in constant time.
- **Undo is crash-safe in the normal case.** The pending record is written atomically before every command, holds the old file contents (0600), and is replayed at start. The keep deadline runs on a monotonic clock.
- **Agent approval holds for high-impact plans.** An agent's high-impact plan waits for the owner, and the approval endpoint cannot be reached with the MCP token. An agent may apply only plans it proposed itself.
- **Defaults are safe.** Observe mode, no default credentials, and a refusal to start when `wickd.json` is readable by others.

## Evidence log (E1, 2026-12-01 UTC, simulated machine, loopback)

- **EV-01:** `cargo test --workspace` passed 60 + 131 + 52 tests, 0 failed (rustc 1.100.0).
- **EV-02:** `cargo tree -e normal --depth 1`:
  - core depends on serde; router on serde and serde_json; wickd adds actix-web 4.20.0 and argon2 0.6.0.
  - 150 unique crates in the wickd tree and 123 crates.io entries in `Cargo.lock`, all from crates.io.
  - `cargo tree -d` shows `syn` 2.0.119 and 3.0.10. `libc` is the only native-binding crate.
- **EV-03:** `cargo clippy -- -W clippy::unwrap_used -W clippy::expect_used -W clippy::indexing_slicing -W clippy::arithmetic_side_effects` gave 35 arithmetic, 9 indexing and 6 slicing hits, no unwrap/expect. All were reviewed and are bounded except `devices/mod.rs:218` (root-owned input).
- **EV-04:** Unauthenticated `GET` returned 303 to /login for `/`, `/c/*`, `/plans/x`, `/lifecycle`, `/metrics`, `/debug`, `/health`, `/version`, `/.git/HEAD`, `/openapi.json` and `/old/tabs/1`. `/api/*` returned 401, and every `POST` returned 401. The only 200s were `/login`, `/style.css` and `/keep.js`.
- **EV-05:** MCP authentication and transport checks:
  - No token, `Bearer `, a wrong token, lowercase `bearer`, a cookie token and GET all returned 401; `?access_token=` returned 400.
  - `Origin: http://evil.example` and `Origin: null` returned 403; the router's own origin returned 200.
  - `Host: rebind.evil.example` returned 421, `GET http://evil.example/login` (absolute form) 421, a duplicate Host 400, and HTTP/1.1 without Host 400.
- **EV-06:** 61 unauthenticated `POST /mcp` requests were made on :8192. Afterwards the valid token got `429 Too many agent requests` on `/mcp` and on `/api/concepts`.
- **EV-07:** 60 concurrent `POST /login` requests with wrong passwords from 127.0.0.1 (`login_tries=5`): 23 got "That password is not right" and 37 got "Too many". Peak RSS was 102 MiB, from 4.5 MiB.
- **EV-08:** 3,000 paused `POST /login` requests in 0.35 s grew `state/journal.log` by 246,000 bytes.
- **EV-09:** 200 slow-header sockets for 20 s made 11 of 12 legitimate `GET /login` requests fail (8 s client timeout). With 70 sockets the worst latency was 4.49 s; the server recovered afterwards.
- **EV-10:** The agent (scope `apply`) proposed `{"fixed":"02:00:00:00:00:66 10.77.0.66 wpad"}`.
  - The plan said "(low impact: cannot cut anyone off …)" and listed the `dhcp-host=…,wpad` file write, `nmcli connection up wick-lan` and `systemctl restart hostapd@wlp3s0.service`.
  - `apply` then `keep` both succeeded. The journal shows "kept by the agent (MCP token)" at the same second as apply.
- **EV-11:** `fixed: "ff:ff:ff:ff:ff:ff 10.77.0.67 localhost\n00:00:00:00:00:00 10.77.0.68 router"` produced a ready low-impact plan.
- **EV-12:** Road map proposals:
  - `default via 10.77.0.5` was refused.
  - `0.0.0.0/0 via 10.77.0.5` was ready, as `ip route replace 0.0.0.0/0 via 10.77.0.5 metric 0 table main proto static`.
  - Next hops `via 10.77.0.1`, `.0` and `.255`, `out nosuchif0` and `224.0.0.4/4` were all ready.
- **EV-13:** On :8192 the owner applied channel 36. The `read`-scoped token then called `undo` and got "Undone: the machine is back to how it was."; its `apply` was refused for scope.
- **EV-14:** Proposing `{"password":"ignore_broadcast_ssid=1","hidden":true,"security":"wpa2"}` showed the file line as `(hidden)` and `wpa_passphrase=(hidden)`.
- **EV-15:** CSRF and session checks with a valid session:
  - No CSRF token or a wrong one returned 403. Evil or `null` Origin with a valid token returned 403, and so did `Sec-Fetch-Site: cross-site`.
  - A `text/plain` body returned 415. GET with query parameters returned 200 and changed nothing. `X-HTTP-Method-Override` returned 403 and TRACE 405.
  - Replaying the session cookie after logout returned 303 to /login.
- **EV-16:** Size and protocol robustness:
  - A 10 MB body (plain or chunked) returned 413 in 20 ms, a 400 KB nested array 413, and 500 headers 431. A 100k-character URL returned 400.
  - A batch, `jsonrpc:"1.0"`, an object id, `1e400`, invalid UTF-8 and a BOM all returned 400.
  - Extra `force` gave -32602 "unknown field". A notification `tools/call undo` returned 202 with no effect.
  - `MCP-Protocol-Version: 1999-01-01` returned 400 with -32022.
- **EV-17:** Owner-form SSIDs `<svg onload=alert(1)>` and `"><img src=x onerror=1>` appeared escaped in the plan page, and the raw tag never appeared. SSIDs with `\n` or 33 bytes were refused. `‮evil` was accepted.
- **EV-18:** Raw requests with both Content-Length and Transfer-Encoding, with two Content-Length headers, or with `Transfer-Encoding: chunked, identity` all returned 400.
- **EV-19:** A throwaway crate in scratch, linking the router crate, showed:
  - `IpAddr` rejects `010.0.0.1`, `10.1`, `0x0a.0.0.1`, a trailing space, `fe80::1%eth0` and `1.2.3.04`.
  - `Cidr::parse("10.0.0.0/024")` gives `10.0.0.0/24`.
  - `parse_mac` accepts `ff:ff:ff:ff:ff:ff`, `01:00:5e:00:00:01` and `00:00:00:00:00:00`.
  - `is_interface_name` rejects `-v`, `a/b`, `..` and a 16-character name.
- **EV-20:** In `packages/router/fixtures/board/ip-addr.json`, `wlx020000000a90` has `192.168.10.212/22`. In `ip-route-all.json` the default route is via `192.168.8.1` dev `wlx020000000a90`. `listen.rs:22` admits `192.168.0.0/16` and `100.64.0.0/10`.
- **EV-21:** `strings target/release/wickd | grep -c 'wpa_passphrase=example'` returned 1: the simulator fixtures are compiled into the release binary.
- **EV-22:** Searches of first-party code (`core/src`, `packages/router/src`, `server/src`):
  - `rg -n '"sh"|"bash"|"-c"|/bin/sh|popen|system\('` matched only a test in `linux.rs`.
  - `Command::new` and `Process::new` appear only at `linux.rs:90` and `secrets.rs:113`.
  - `rg -n unsafe` matched nothing, and nothing declares `forbid(unsafe_code)`.
  - There is no HTTP client or socket crate.
  - The repository has no `.github`, `deny.toml`, `rust-toolchain.toml` or `SECURITY.md`.

## Fixes

Fixed on `dev/firmware` (not committed), 2026-11-30. Test names are the `#[test]` functions; `cargo test`: 321 pass. Paths are after the round's renames (`packages/router/src/concepts/` is now `jobs/`, `core/src/concept.rs` is now `job.rs`).

(Status on 2026-12-01: committed in `8c3cfef`; places, tests and later changes are in "Status on 2026-12-01" at the end of this section.)

### High

| ID | Status | Where | Tests |
|---|---|---|---|
| WB-01 | Fixed. Impact is no longer a label: every allowed change in a way's declaration is rated (`Change::high` / `Change::low`, with what it does to people); a step's impact is the highest of its commands' and undo commands' (`reach::impact_of`), set by core in `Proposal::from_way`; `Step::impact` cannot be set by a way. Every nm-shared plan is now high (`nmcli connection up` is rated high). A change to an advanced setting (parameter, safety switch) is high too. Agents also get one change at a time and a pause between changes (`agent_apply_pause_seconds`, 300 s). A fixed address another device holds now is refused. | `core/src/reach.rs:189`, `core/src/job.rs:417`, `core/src/job.rs:432`, `packages/router/src/concept.rs:318`, `packages/router/src/jobs/address_pool/nm_shared.rs` (WAY), `server/src/lifecycle.rs:389` | `an_address_pool_plan_that_brings_the_bridge_up_is_high_impact_and_waits_for_the_owner`, `a_fixed_address_restarts_the_bridge_so_it_is_high_impact`, `a_steps_impact_is_the_highest_of_its_commands_and_its_undo`, `a_way_cannot_lower_a_steps_impact_itself`, `a_commands_impact_comes_from_the_declaration_that_allows_it`, `an_agent_must_pause_between_its_changes`, `an_agents_change_to_an_advanced_setting_waits_for_the_owner`, `a_fixed_address_another_device_holds_now_is_refused` |
| WB-02 | Fixed. Fixed addresses are checked types: `Mac` refuses group (multicast, broadcast) and all-zero addresses; `HostName` follows RFC 952/1123, refuses only-digit names and `RESERVED_NAMES` (`wpad`, `isatap`, `localhost`, `localdomain`, `local`, `broadcasthost`, ...); hand-edited files go through the same check. The job also refuses the router's own name (`/etc/hostname`), a name another device uses now, and duplicate names. The dnsmasq file carries `dhcp-name-match=set:wpad-ignore,wpad` / `dhcp-ignore-names=tag:wpad-ignore`. | `packages/router/src/net.rs:165`, `:207`, `packages/router/src/jobs/address_pool/mod.rs:314` | `a_fixed_address_needs_one_devices_own_mac`, `reserved_and_badly_shaped_host_names_are_refused`, `a_hand_edited_file_with_a_reserved_name_does_not_load`, `reserved_names_and_group_macs_are_refused_with_the_line_number`, `the_routers_name_and_another_devices_name_are_refused` |
| WB-03 | Fixed. Each attempt is counted per address (IPv6 by /64) and against a global per-minute budget (`login_attempts_per_minute`) under one lock before the hash; one Argon2 hash runs at a time; a paused source is never forgotten (a new source waits instead); the pause cap is a parameter (`login_pause_most_seconds`). MAC recording not done (see below). | `server/src/guard.rs:479` | `attempts_at_the_same_moment_cannot_slip_past_the_count`, `all_addresses_together_get_only_a_few_attempts_a_minute`, `an_ipv6_device_counts_as_its_whole_64`, `wrong_passwords_pause_that_address_only` |
| WB-04 | Fixed. The journal rotates at `journal_most_kib` (default 1024) keeping `journal_files_kept` (default 4) old files; paused logins and token pauses are journaled once per pause, a global flood once per minute. Not hash-chained (O7). | `packages/router/src/journal.rs:138`, `server/src/pages.rs` (login) | `a_flood_of_lines_never_grows_the_journal_past_its_limit` |
| WB-05 | Fixed. Each address holds at most `connections_per_address` (8) connections; over that, a connection is shut down as it opens (before it sends anything), through a copy of its socket handle (safe `std`); `request_timeout_seconds` (3), `disconnect_timeout_seconds`, `keep_alive_seconds` are parameters; `most_connections` default 256. Smoke run: 4 of 12 idle connections from one address closed at once. Left: no minimum body data rate (a body trickle is bounded only by the per-address cap) and no slot reserved for a logged-in session. | `server/src/guard.rs:545`, `:609`, `server/src/main.rs:227`, `server/src/config.rs:166` | `one_address_holds_only_a_few_connections`, `a_connection_over_the_limit_is_closed_before_it_sends_anything` |
| WB-06 | Fixed. Every `/mcp` and token API request counts against its address; only requests with the right token count against the token's budget; a token not shaped like one (64 lower-case hex) is refused without hashing; an address sending wrong tokens pauses like a password guesser; the Argon2 check runs in `web::block`, one hash at a time. Kept Argon2 storage (no new crate). | `server/src/guard.rs:384`, `:427`, `server/src/secrets.rs:43` | `a_stranger_flooding_mcp_cannot_use_up_the_agents_calls`, `a_token_that_is_not_shaped_like_one_is_refused_without_hashing`, `wrong_tokens_from_one_address_pause_it_before_any_hash` |
| WB-07 | Fixed. The listen rule asks the machine (`ip -j addr`, `ip -j -4/-6 route`, through wickd's own declaration) which interface holds each address: loopback always; RFC 1918 only on `home_interfaces` (default `br-wick`); 100.64/10 only on `tailscale0`; never on an interface holding a main-table default route; only loopback when the list cannot be read. Not re-checked on address changes (needs netlink; noted in architecture O16's neighbourhood). | `server/src/listen.rs:96` | `the_boards_uplink_address_is_refused_although_it_is_private` (192.168.10.212 on `wlx020000000a90`), `the_boards_home_bridge_tailscale_and_loopback_are_allowed` (10.77.0.1 on `br-wick`), `a_container_bridge_and_a_foreign_address_are_refused`, `carrier_grade_nat_space_off_tailscale_is_refused`, `when_the_addresses_cannot_be_read_only_loopback_is_allowed` |
| WB-08 | Not fixed. Privilege separation (an unprivileged front end plus a root executor taking typed steps over a Unix socket) is an architecture change that needs a board trial; recorded as Open O15 in `docs/architecture.md`. The README unit now has `Restart=on-failure`. | - | - |

### Critical-criterion Partials

| Criterion | Status |
|---|---|
| A-01 | The listen rule is fixed (WB-07). The second layer (firewall input rules, O12) is still not built, so A-01 stays Partial until the gatekeeper job. |
| E-04 | Fixed (WB-13 below). |
| E-05 | Fixed (WB-12 below). |
| G-04 | Fixed: the SSID and passphrase are checked types (`Ssid`: ≤32 bytes, no control characters; `Passphrase`: empty or 8-63 printable ASCII, redacting `Debug`), also when a settings file is loaded; the renderer only takes those types. `packages/router/src/jobs/wireless_network/mod.rs:122`, `:159`. Tests `a_hostile_network_name_cannot_even_be_held`, `a_password_never_shows_in_debug_output`, `a_hand_edited_file_with_a_bad_network_name_is_refused_on_load`. |
| P-03 | Fixed: every value written into a generated file is a checked type (`Ssid`, `Passphrase`, `Mac`, `Ipv4Addr`, `HostName`, interface names), and `writing-a-job.md` section 10 rule 3 requires it. |

### Medium and Low

| ID | Status |
|---|---|
| WB-09 | Fixed: the hostapd way refuses a password that appears anywhere else in the rendered file (`packages/router/src/jobs/wireless_network/hostapd.rs:181`, test `a_password_that_appears_elsewhere_in_the_file_is_refused`). |
| WB-10 | Fixed: `undo` needs the `apply` scope, and an agent may undo only a change it applied (`server/src/lifecycle.rs:543`, `server/src/mcp.rs` `scope_needed`); the journal names who asked (`UndoReason::Asked`). Tests `the_owner_may_undo_anything_and_an_agent_only_its_own`, `a_read_token_is_shown_only_the_look_tool_and_undo_needs_apply`. |
| WB-11 | Fixed: destinations are parsed prefixes (`0.0.0.0/0` = `default` = the internet road, per family); a road wider than /8 (IPv4) or /16 (IPv6) in `main` needs the switch; loopback, link-local, multicast, broadcast and the router's own addresses are refused as destinations; a road into a connected network is refused; next hops must be another machine on a connected network (not the router, not network/broadcast), link-local needs `out`; `out` must exist; tables another program made are refused (`packages/router/src/jobs/road_map/mod.rs:203`, `:348`, `:379`, `:404`). Tests `every_spelling_of_the_default_road_is_the_same_road`, `a_road_into_a_directly_connected_network_is_refused`, `special_destinations_and_the_routers_own_address_are_refused`, `a_next_router_must_be_another_machine_on_a_known_connection`, `a_table_another_program_made_is_not_the_owners`. |
| WB-12 | Fixed: an unusable record is moved to `pending-apply.unrecovered.json` (never overwritten), journaled, and apply stays off with the reason on every page until the owner removes it; an incomplete undo also turns apply off; Keep fails safe (CD-08) (`packages/router/src/applier.rs:295`, `server/src/lifecycle.rs:215`). Tests `an_unreadable_record_is_moved_aside_and_never_overwritten`, `an_unreadable_undo_record_at_start_turns_apply_off_and_says_why`. |
| WB-13 | Fixed: `catch_unwind` around the apply; a panic undoes from the record, the keeper returns to quiet (`server/src/lifecycle.rs:442`). Test `a_panic_during_apply_is_undone_from_the_record`. |
| WB-14 | Not fixed: async handlers still take the lifecycle lock for short reads (page frame, overview); a slow look or apply holding it stalls them. Needs a published snapshot of what pages read; left for its own change. |
| WB-15 | Not fixed: TLS and re-authentication (O8, O9). |
| WB-16 | Fixed (see G-04, P-03). Settings are still serialised with serde derive (the settings file needs it); `Debug` is redacted. |
| WB-17 | Partly fixed: every `tools/call` is journaled with the caller's address, the job or plan and the change keys (never values), and its outcome, including unknown tools, scope refusals and schema errors (detail to the journal, generic text to the caller) (`server/src/mcp.rs:346`). Wrong-token pauses are journaled once. Not journaled: `initialize`/`tools/list`, each 401 (aggregated only). |
| WB-18 | Partly: the transition-mode help text now states the downgrade risk. Not done: `transition_disable`, `wpa_disable_eapol_key_retries`, PMF required in the NetworkManager way, version checks (each changes the board's hostapd template and needs a board test). |
| WB-19 | Not fixed: CI, `cargo deny`, toolchain pin, signing, feature-gating the simulator. Release engineering, outside this round's code fixes. |
| WB-20 | Fixed: table cells escape `"` and `\`; control and Unicode format characters (bidi overrides, zero-width) are stripped (`server/src/text.rs:28`, `:71`). Tests `a_quote_in_a_value_cannot_forge_another_cell`, `invisible_reordering_characters_are_removed`. |
| WB-21 | Partly: lease time uses `checked_add` (`packages/router/src/jobs/devices/mod.rs:220`); a `*` name may not start with `-` (`core/src/reach.rs:254`, test `a_name_in_a_star_never_starts_with_a_dash`). The keep deadline still counts from the request's `now` (fails safe). |
| WB-22 | Fixed: default scope `read` in `wickd.json` and in `wickd token` (`server/src/config.rs:269`, `server/src/cli.rs:77`). Tests `a_token_may_only_look_unless_the_owner_gives_it_more`, `subcommands_take_their_own_flags`. |
| WB-23 | Partly: rotation bounds how much is kept; no delete control in the UI yet. |

### Status on 2026-12-01

Added in the round-2 docs pass (DP-04 in `round2-docs-process.md`). The text and the tables
above are left as they were. These fixes were committed in `8c3cfef` ("fix round 1: every
High from four judges, the job/way seam, board bugs"; 71 files), so "not committed" above no
longer holds. Line numbers have moved since. Each row below gives the place again, by
function name as well, and says where a later round changed the claim. One named test is
gone (WB-01); every other test named above still exists (`git grep -n "fn <name>"`).

| ID | Now | Test that pins it now | Note |
|---|---|---|---|
| WB-01 | `core/src/reach.rs:204` `impact_of`; `core/src/job.rs:640` `Proposal::from_way`, `:655` `Proposal::changing_advanced`; `packages/router/src/concept.rs:423` `advanced_changes`; the agent's pause in `server/src/lifecycle.rs:754` `Lifecycle::apply` (the message at `:779`) | `a_fixed_address_restarts_the_bridge_so_it_is_high_impact` was removed in batch 3 (`4040e99`). In its place: `once_the_folders_are_on_a_new_fixed_address_is_one_low_impact_write` (`packages/router/src/jobs/address_pool/nm_shared.rs:552`). The other seven still exist. | "Every nm-shared plan is now high" no longer holds. Since A24, once wick's dnsmasq folders are on, a new fixed address is one low-impact file write: dnsmasq re-reads the folder and nobody drops. The step that writes the drop-in and re-activates the bridge stays high, and `an_address_pool_plan_that_brings_the_bridge_up_is_high_impact_and_waits_for_the_owner` still pins it. The change was on purpose: impact still comes from the declaration, and the name checks of WB-02 still hold. Round 2 also binds a plan to the token that proposed it (A46). |
| WB-02 | `packages/router/src/net.rs:257` `Mac`, `:299` `HostName`; `packages/router/src/jobs/address_pool/mod.rs:307` `check_fixed` | as listed | Lines moved only. |
| WB-03 | `server/src/guard.rs:726` `Guard::login` | as listed, and `wrong_passwords_are_written_once_a_minute_per_address` | Round 2: wrong passwords are journaled once a minute per address (A65). MAC recording is still not done. |
| WB-04 | `packages/router/src/journal.rs:401` `rotate_if_full` | as listed, and `chained_lines_end_with_a_hash_that_follows_from_the_line_before`, `the_keyed_chain_needs_the_key`, `a_flood_of_lines_that_change_nothing_cannot_push_out_what_changed` | "Not hash-chained (O7)" no longer holds. Every line is chained with BLAKE2b-256 (O7, built in batch 4, `c2167f0`), keyed since round 2 (`journal.key`, `41cd31d`). A put-aside file younger than `journal_keep_days` is never removed. |
| WB-05 | `server/src/guard.rs:859` `Slots`, `:940` `close_now`; `server/src/main.rs:526` (`on_connect` in `serve_forever`); `server/src/config.rs:178` `REQUEST_TIMEOUT` | as listed | "No minimum body data rate" is now covered by a deadline: a body must arrive whole within `body_timeout_seconds` (5 s), or the answer is 408 (`guard.rs:1002` `whole_body_in_time`, `config.rs:38` `BODY_TIMEOUT`; A20 amended, round 2 WB2-08, `41cd31d`). No test names this deadline; the daemon fixer tried it by hand. |
| WB-06 | `server/src/guard.rs:617` `Guard::agent`, `:663` `Guard::check_token`; `server/src/secrets.rs:57` `looks_like_token` | as listed | Lines moved only. |
| WB-07 | `server/src/listen.rs:95` `check` | as listed, and `only_loopback_the_home_networks_and_tailscale_may_connect`, `the_home_bridge_lets_its_own_network_connect_and_nothing_else` | Round 2 added a check on who connects (A7 amended; `guard.rs:399` `Peers::allows`, `listen.rs:115` `peers`; `41cd31d`). Addresses are still not re-checked when they change. |
| WB-08 | `server/src/helper.rs:98` `answer`, `:161` `content_problem`; `packages/router/src/linux.rs:64` `Powers`; `server/systemd/wick-helper.service`, `wickd.service` | `a_way_the_helper_does_not_know_is_refused_whatever_it_asks`, `a_dnsmasq_or_sysctl_file_cannot_make_root_run_something`, `the_units_start_the_helper_then_the_firewall_before_the_network_then_the_rest_then_wickd` | No longer "not fixed". Privilege separation came in round 2 (A44; O2 and O15 closed; `378e60d`, `d5db051`). wickd runs as the user `wick` with no capabilities; the root helper finds the asking way in its own compiled-in list and re-checks every request. The sudo prefix is gone. Not yet tried on the board (O22). |
| A-01 | `packages/router/src/jobs/gatekeeper/nftables.rs:360` `input`; `server/src/lifecycle.rs:697` `waits_for_the_guard` | `the_table_closes_admin_doors_to_the_uplink_and_lets_the_essentials_in`, `in_apply_mode_a_high_impact_plan_waits_until_wicks_gatekeeper_runs` | The second layer exists: the gatekeeper (batch 1, `9009361`) answers the admin doors only from loopback, the home connections and the tunnels named for them (A40; O12 closed). It starts off, as found. In apply mode every other high-impact plan waits until its table runs (A38). |
| G-04 | `packages/router/src/jobs/wireless_network/mod.rs:96` `Ssid`; `Passphrase` moved to `packages/router/src/programs/wpa.rs:30` (A33, `960c01e`) | as listed | Moved; the checks are the same. |
| WB-09 | `packages/router/src/jobs/wireless_network/hostapd.rs:286` the way's `check` (the refusal at `:304`) | as listed | Line moved only. |
| WB-10 | `server/src/lifecycle.rs:962` `Lifecycle::undo` | as listed, and `a_plan_belongs_to_the_token_that_proposed_it` | Round 2: "a change it applied" now means one its own token applied (A46; `lifecycle.rs:154` `same_token_as`). |
| WB-11 | `packages/router/src/jobs/road_map/mod.rs:207` `destination`, `:340` `check` (wide roads at `:360`), `:391` `check_destination`, `:416` `check_next_router` | as listed | Lines moved only. |
| WB-12 | `packages/router/src/applier.rs:297` `recover`; `server/src/lifecycle.rs:410` `Lifecycle::after_recovery` | as listed | Lines moved only. |
| WB-13 | `server/src/lifecycle.rs:813` `Lifecycle::run` (`catch_unwind` at `:838`) | as listed | Line moved only. |
| WB-14 | `server/src/lifecycle.rs:549` `Lifecycle::order_look`, `:565` `Lifecycle::take_look`; pages read the lifecycle on a blocking thread (`server/src/pages.rs:192` `render`) | `the_web_servers_thread_never_waits_for_the_lifecycle` | No longer "not fixed". Looks run outside the lifecycle lock, and the web server's thread never waits for it (A45; round 2 WB2-07; `41cd31d`, `eeccba6`). |
| WB-15 | TLS: `server/src/tls.rs:77` `served`. Re-authentication: `server/src/guard.rs:811` `Guard::fresh`, `:821` `Guard::confirm` | `tls_is_on_by_default_whenever_wickd_listens_beyond_loopback`, `a_login_is_fresh_until_the_window_passes_and_a_confirmation_counts_like_a_login` | No longer "not fixed". Re-authentication was built in batch 4 (`c2167f0`, O9). TLS on every listener that is not loopback came in round 2 (A25, O8 closed, `a8046b7`). TLS is not yet tried on the board's processor (O22). |
| WB-17 | `server/src/mcp.rs:353` `what_it_names` | - | Line moved only. |
| WB-18 | `packages/router/src/jobs/wireless_network/hostapd.rs:459` `security_lines`; `packages/router/src/jobs/wireless_network/nm_hotspot.rs:43` `PMF_REQUIRED` | `wpa3_only_requires_protected_frames_and_tells_devices_never_to_fall_back`, `the_key_reinstallation_workaround_is_this_ways_own_advanced_switch`, `an_old_hostapd_is_named_on_the_page_and_refused_for_wpa3` | Round 2 did the rest (`53c79ce`). WPA3 alone writes `transition_disable=0x01`. `wpa_disable_eapol_key_retries` is the hostapd way's own advanced switch, off by default as in OpenWrt. The NetworkManager way asks for protected frames with WPA3 (`pmf` 3). A hostapd older than the version that knows these lines is named on the page and refused for any mode with WPA3. No test names the NetworkManager way's `pmf` value. Not tried on the board. |
| WB-19 | `scripts/check.sh`, `rust-toolchain.toml`, `deny.toml`, `.github/workflows/check.yml`; the simulator is left out of the board build (`server/Cargo.toml` `[features]`, `server/src/main.rs:422` `simulated_machine`) | the script, run whole by the integrator (`round2-integration.md`, section 6) | Mostly fixed in round 2 (A48, A10 amended; `fa7e1de`, `e534172`). `cargo deny` and `cargo audit` run only when installed. They were not installed where the gates last ran, so no advisory check has run yet. Signed updates are still not done. |
| WB-21 | `packages/router/src/jobs/devices/mod.rs:229` `row` (`checked_add` at `:249`); `core/src/reach.rs:267` `is_one_name` (the dash check at `:269`) | as listed | Lines moved only. |
| WB-22 | `server/src/config.rs:317` `Scope` (default `Read`); `server/src/cli.rs:127`, in `parse` | as listed | Lines moved only. |

Every other row was checked and still points at its code (WB-20, `server/src/text.rs:28` and
`:71`) or names no line (E-04, E-05, P-03, WB-16, WB-23).

A commit that deletes a test named in a Fixes table updates that table.
