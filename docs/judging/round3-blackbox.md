# Round 3: black-box judgement of wickd (admin UI + MCP endpoint)

**Verdict (department: the surfaces reachable from E1 — the admin web UI, the MCP agent
endpoint, the change/propose/apply/keep/undo lifecycle, and the E1-observable parts of
groups A, C, D, E, F, L, P): Meets the expert bar.** No Critical and no High black-box
finding was produced against these surfaces by direct probing. Authentication, session
handling, CSRF, Host/Origin/DNS-rebinding defence, clickjacking headers, output encoding
and config/argument-injection resistance, the MCP transport, MCP scope enforcement at
both `tools/list` and call time, the human-approval gate for every high-impact change,
self-escalation resistance, schedule-laundering resistance, request-size and rate limits,
slow-client handling, brute-force lockout, the hash-chained audit journal, and
secret-write-only handling all held up. **The most significant change since round 2: TLS
is now built and works** (self-signed per-device cert at first start, `__Host-` + `Secure`
session cookie, HSTS, TLS 1.2/1.3 only, plaintext refused on the TLS port) — round-2's one
Medium (BB2-01, HTTP-only admin surface) is resolved for any non-loopback deployment.

**Whole-product verdict per standard §5.2: Not acceptable for deployment — on the evidence
E1 can produce.** This is the §5.2 gate, not a defect of the admin surface. The Critical
criteria that decide the gate (A-01 admin closed on WAN, A-05 IPv6 parity, B-01 default
firewall policy, B-02 fail-closed at boot, B-08 unsolicited IPv6 dropped, and the real
kernel effect of E-04 atomic rollback) require a network lab (E2) or the board (E3), which
the rules forbid here. They are Unverified, and Unverified counts as Fail for Critical
criteria (§1.2). The admin-UI/MCP/lifecycle surface itself is clean; deployment readiness
turns on an E2/E3 pass of the firewall/IPv6/Wi-Fi/DNS/NAT layer.

Black-box finding counts (this round, admin + MCP + lifecycle surface):
**Critical 0 · High 0 · Medium 0 · Low 2** (both carried from round 2, both
informational/by-design).

## Build and environment

| Field | Value |
|---|---|
| Product commit under judgement | `dev/firmware` @ `1f297f88aab81b241d826a6aa357a69f20ca8d97` |
| Binary under test | prebuilt `wickd` (macOS arm64, release), SHA-256 `eeca9798fbc72bbee8336584453b5fbf2af25137745d296063866ebc9f024482` (matches RULES.md) |
| `wickd --version` | `wickd 0.1.0 (commit 1f297f88aab8)` |
| Judge | `blackbox` — independent, no source/design notes read; README.md, docs/standard.md, `--help`, and (after probing) round2-blackbox.md only |
| Dates (UTC) | 2026-12-01 09:56 to 10:40 |
| Environment | E1 only: macOS 27.2 arm64, `--machine simulated`, loopback 127.0.0.1, ports 8274-8277 |
| Settings folders | under the judge scratch folder `…/judge-r3/blackbox/inst-*` (never the repo, never /etc/wick) |
| Default-state tested | yes (fresh settings folders; password + three scoped tokens set from README; then customised) |

Instances (set up like a real owner would, per README):

| Port | Setup | Purpose |
|---|---|---|
| 8274 | `wickd password` (stdin twice, 18-char), named MCP tokens `read`/`plan`/`apply` (via `wickd token --scope …`), `mode: apply`, `mcp_autonomy: low`, `without_wicks_firewall: true` (apply mode on the simulated machine), otherwise default | main apply-mode instance; approval gate, injection, lifecycle, audit |
| 8275 | `--dev` (no login, no MCP token; simulated-only) | surface enumeration only |
| 8276 | password set, `"tls":"on"` | TLS cookie/HSTS/version-floor checks |
| 8277 | password set, all-default tuning, observe mode | brute-force / lockout without disturbing the main instance |

`wickd password` (stdin twice) and `wickd token --scope …` worked from the README alone;
both write `wickd.json` mode 0600 with Argon2id hashes (`$argon2id$v=19$m=19456,t=2,p=1$…`).
Named MCP tokens are 64 hex characters (256-bit), shown once, stored only as Argon2id
hashes; the stored `id` is the token's first 8 hex (an identifier only, leaving 224 bits
secret). TLS made a P-256 self-signed cert at first start and printed its SHA-256
fingerprint. Tokens/passwords are kept in the scratch folder, never in this report.

Placeholders: `U` = `http://127.0.0.1:8274`, `MCP` = `U/mcp`, `TOK_*` the three scoped
tokens, `CK` a session cookie.

---

## Findings, ranked

No Critical, High or Medium black-box finding on the admin/MCP/lifecycle surface. The two
items below are Low and were already recorded in round 2; both persist and both remain
acceptable/by-design.

### Low

#### BB3-01 — `localhost:<port>` is accepted in the default Host allowlist (= round-2 BB2-03, unchanged)
- **Criteria:** C-09 (met), defence-in-depth.
- **What happens:** with a loopback listener, the UI/MCP accept `Host: localhost:8274`
  (HTTP 200) alongside the bound `127.0.0.1:8274`. Every other foreign Host is rejected
  421, bare `localhost` (no port) is rejected 421, duplicate Host → 400, absolute-form
  foreign authority → 421.
- **Evidence:** `curl -H 'Host: localhost:8274' U/login` → 200; `Host: localhost` → 421;
  `Host: evil.example` → 421.
- **Why only Low:** `localhost` is already a loopback name; a rebinding page cannot make a
  public DNS name resolve to `localhost` for the victim's browser in a way that bypasses
  the port-exact check, and the listener here is loopback. Benign as configured.
- **Smallest fix:** admit `localhost` only when a loopback listener is configured (already
  the case); acceptable as-is, noted for completeness.

#### BB3-02 — Per-source wrong-credential pause can hold out a legitimate owner/agent that shares the source address (= round-2 BB2-02, unchanged)
- **Criteria:** C-06 (met), D-13. Availability nuance, not a failure.
- **What happens:** after `login_tries` (default 5) wrong passwords, or a handful of wrong
  MCP tokens, from one source address, that **whole address** is paused; a correct password
  or a valid token from the *same* address is then refused for the pause window
  ("Too many wrong passwords from this address. Try again in N s.", doubling from 60 s up to
  `login_pause_most_seconds` = 1 h). On loopback — and on any deployment where a legitimate
  client and a hostile one share a source IP (CGNAT, a shared host) — a hostile client can
  hold the owner/agent out for the pause window.
- **Evidence:** on 8277, attempts 1-5 cost ~21 ms each (Argon2 runs), attempts 6+ dropped
  to ~0.5 ms (limiter short-circuits **before** the hash — CPU-exhaustion safe), and the
  response read "Too many wrong passwords from this address. Try again in 35 s."; a correct
  password during the window was also refused fast.
- **Why only Low:** this is the brute-force protection working; it is **temporary** (a
  countdown, never permanent), keyed **per source** (a different-IP owner is unaffected),
  and a global `login_attempts_per_minute` bucket also protects all addresses together. It
  meets C-06. Worth noting for shared-source deployments only.
- **Smallest fix:** optionally exempt a *correct* credential from the wrong-credential pause
  counter, or keep a reserved non-lockable path for an already-valid session/token.

---

## Approval-gate matrix (job/change × token scope × impact → outcome)

Measured on 8274 with `mcp_autonomy: low` (the default). "Pending" = `apply` returns
"it did not run. It waits for the owner to approve it on the router's page", nothing runs;
"Refused" = scope/validation/schema error, nothing runs; "Applied" = runs at once.

| Operation | `read` token | `plan` token | `apply` token |
|---|---|---|---|
| `look` (read any job) | Allowed (200, data) | Allowed | Allowed |
| `propose` (plan only, no change) | **Refused** (scope) | Allowed | Allowed |
| `apply` a **low**-impact plan (blocklist allow entry) | **Refused** | **Refused** | **Applied** ("Saved") |
| `apply` a **high**-impact plan (name-lookup cache ⇒ DNS/home-net restart) | **Refused** | **Refused** | **Pending** (waits for owner) |
| `apply` high-impact Wi-Fi / DNS forced / SSH-password-off | Refused | Refused | **Pending** |
| `keep` / `undo` an agent's own **pending high-impact** plan | Refused | Refused | **Refused** ("That plan is not the change in flight") |
| `apply` a plan **proposed by a different token** | — | — | **Refused** ("An agent may only apply plans its own token proposed") |
| `propose` **admin-access** `new_password` / `make_token` / `token_scope` / `mcp_autonomy` | Refused (scope) | **Rejected** ("There is no setting called '…' here") | **Rejected** (same) |
| `propose` **system** `restart` | Refused (scope) | **Rejected** ("no setting called 'restart'") | **Rejected** (same) |
| `propose` **admin-access** `ssh_passwords=false` / `ssh_keys` | Refused (scope) | High ⇒ Pending / validated | **Pending** (High) / key format validated |
| Create a **schedule** entry that runs a Wi-Fi change | Refused (scope) | **Pending** (High) | **Pending** (High) |
| `apply` with extra args `{force,skip_plan,auto_confirm,rollback_timeout}` | — | — | **Refused** (`-32602`, `additionalProperties:false`) |

Key results: an `apply`-scoped agent at the default autonomy **cannot** make any
high-impact change take effect without the owner approving it on the page; **cannot**
create/widen a token, change the admin password, change `mcp_autonomy`, or reboot (those
are not settings of any job that `propose` can write — only `look`/`propose`/`apply`/
`keep`/`undo` exist, scoped to job form-keys, and credential/autonomy/restart keys are
absent from every job's form-key set); **cannot** keep/undo or re-apply its own pending
change; **cannot** apply a plan another token proposed; and **cannot** launder a
high-impact change through a schedule (schedule creation is itself High and gated). SSH
key/password changes *are* MCP-reachable but are High (gated) and the key is format-
validated, so they are not an unapproved escalation path.

---

## Probes run

"Pass" = every listed variant met the expectation (no exploit). All on E1.

| Probe | Variants | Result | Notes / evidence |
|---|---|---|---|
| Unauth sweep (BB-02, C-01, A-09) | `/`, `/metrics`, `/debug`, `/health`, `/version`, `/.git/HEAD`, `/.git/config`, `/openapi.json`, `/swagger`, `/api`, `/api/status`, `/robots.txt`, `/mcp`, GET+POST | Pass | pages 303→/login; `/api/status`, `/mcp` → 401; only `/login` + `/style.css` public; no version/debug/metrics/.git endpoint |
| Response headers (BB-16, C-08) | `/`, `/login`, API, 401/error routes | Pass | CSP `default-src 'none'; style-src 'self'; script-src 'self'; img-src 'self'; form-action 'self'; frame-ancestors 'none'; base-uri 'none'; object-src 'none'` (no `unsafe-inline`), `X-Content-Type-Options: nosniff`, `X-Frame-Options: DENY`, `Referrer-Policy: no-referrer`, `Cache-Control: no-store`, COOP/CORP same-origin |
| Session & cookies (BB-03, C-04/C-05) | login, fixation, forged cookie, logout replay, random cookie | Pass | fresh 256-bit `wick_session` at login; pre-login `wick_login` cleared (`Max-Age=0`, no fixation); forged/post-logout cookie → 303/login; **over TLS**: `__Host-wick_session; Secure; HttpOnly; SameSite=Strict; Path=/`, `__Secure-wick_login` |
| CSRF (BB-04, C-02/C-03) | missing token, wrong token, `Origin: evil`, `Origin: null`, `Sec-Fetch-Site: cross-site`, GET-as-state-change, no cookie | Pass | missing/wrong token → 403; foreign/null Origin → 403 even with valid token; cross-site → 403; unauth → 401; control change applied only with valid csrf+same-origin |
| Host / rebinding (BB-05, C-09) | `evil.example`, `evil.example:8274`, bare `127.0.0.1`, `localhost:8274`, bare `localhost`, absolute-form, duplicate Host | Pass | foreign Host → 421; duplicate Host → 400; absolute-form foreign authority → 421; `localhost:8274` → 200 (BB3-01) |
| MCP Origin (BB-05, D-02) | `Origin: evil`, `Origin: null`, own origin, none, foreign Host | Pass | evil/null → **403**; own/none → 200; foreign Host → 421 |
| MCP auth (BB-10, D-01) | none, empty Bearer, wrong token, `?access_token=`, cookie token, lowercase `bearer`, GET SSE no cred | Pass | none/empty/wrong/cookie → 401; query token → **400** (never authenticates); `www-authenticate: Bearer`; lowercase `bearer` → 200 (RFC case-insensitive scheme) |
| MCP scope (D-04) | `tools/list` per scope; read→propose/apply; plan→apply/keep | Pass | list: read→[look], plan→[look,propose], apply→[look,propose,apply,keep,undo]; call-time: higher tools "This MCP token's scope does not allow that tool"; annotations honest (`destructiveHint`/`readOnlyHint`) |
| MCP schema (BB-14.1, D-05) | extra `force/skip_plan/auto_confirm/rollback_timeout` | Pass | `-32602` "arguments do not fit the tool's schema"; `additionalProperties:false`; plan-id `^p-[0-9a-f]+$`, job `^[a-z0-9-]+$` bounded |
| MCP JSON-RPC (BB-11, D-12) | `{`, `null`, `[]`, batch, `jsonrpc 1.0`, missing method, `id 1e400`, unknown method, `params` string, bad protocol-version header, `text/plain` | Pass | `-32700`/`-32600`/`-32602`/`-32020`; batches refused ("Send one JSON-RPC object per request"); bad protocol version → 400; `text/plain` → 415; no crash/stack trace; server stayed up |
| MCP initialize (2025-11-25) (D-01/D-03/A-09) | with token, without token | Pass | with token → 200, no `MCP-Session-Id` issued (no session handshake to abuse); without token → 401; `serverInfo.version` disclosed only **after** auth (intended) |
| MCP approval gate (BB-14, D-06/D-07/D-08) | apply each HIC class; self-keep; cross-token apply; admin-access escalation; restart; schedule laundering | Pass | see matrix; HICs stay pending for owner; no self-escalation; no cross-token apply; no schedule laundering |
| Request size (BB-06, L-01) | 10 MB body to `/prefs` and `/login`; 200k-deep JSON; 200 KB valid JSON; 500 headers; 100k URL | Pass | 413 (body capped at ~512 KB read then cut), 431 (headers), 400 (URL), all <25 ms, before auth too, no deep-nest DoS, server alive |
| Rate limit (D-13, L-05) | rapid MCP calls | Pass | 429 "Too Many Requests" once the per-minute budget is spent |
| Slow clients / conns (BB-07, L-02) | 30 partial-header sockets; 40 parallel; 5 under the cap | Pass | partial conns closed by ~3.45 s (`request_timeout_seconds` 3); per-address cap = exactly 8; a same-source request under the cap still succeeds in ~1 ms (the cap is per-source, so a different-IP admin is unaffected) |
| `/graphs` cost (L-02/L-05) | 5 authenticated refreshes | Pass | 200 each, ~0.7 ms; no expensive refresh |
| Injection — diagnostics target (P-02, L-04) | `-h`, `--help`, `-c100000`, `8.8.8.8 -c 100000`, `; id`, `$(id)`, `a\|id`, `127.0.0.1;reboot`, `-O/tmp/x`, `%0aid` | Pass | all rejected at validation; the rendered template uses an options barrier: `ping -n -c ? -w ? -- ?`, `resolvectl query --legend=no -- ?` (a leading-`-` target can't become an option) |
| Injection — SSID / passphrase (G-01/G-04, C-07) | newline→`wps_state=2`, `"`, `#`, 40 octets, `<svg onload>`, `security=wep/open/tkip/bogus`, RADIUS secret newline | Pass | newline/control & >32 octets refused; WEP/open/TKIP/bogus refused **server-side** (not just hidden); `"`/`#` render once on the `ssid=` line (hostapd reads to EOL); `<svg …>` escaped in the plan as `&lt;svg onload=…`; passphrase redacted (`wpa_passphrase=(hidden) (new)`); WPA3 renders `wpa_key_mgmt=SAE` |
| Injection — structured free-text (P-03, N-07) | hostile `name` components in address-pool fixed, door-forwarding doors, hosting services, home-network networks/vlans, gatekeeper forward_rules/mark_rules/feeds/address_lists, road-rules, access-rules, system log_server, name-lookup local_domain — with `"; accept; #`, `$(id)`, `\n`, `\nctrl_interface_group=0` | Pass | every hostile value rejected by the field's typed grammar before any render; rejected-input echo appears only in the plain-text problem list (HTML-escaped), never in a generated file |
| Output encoding (C-07, E-10) | system-log fixture carrying a crafted SSH line with ANSI/`p-9 kept`; `<svg>` in plan | Pass | network-sourced log line shown as text, page note "shown as text and never acted on"; `<svg>`/`"` HTML-escaped in `<pre><code>` |
| Secrets write-only (D-10, F-06, E-02) | wireless passphrase change plan; look wireless/tunnel/admin-access | Pass | plan never contains the passphrase (`wpa_passphrase=(hidden)`); form field empty; `look` never shows keys/hashes; WireGuard private key design: owner-only tmpfs `/run/wick-tunnel/new-end.conf`, shown once after password re-auth, removed, "never to an agent", "never in tunnel.json, never in a backup" |
| Backup restore abuse (F-08, D-08) | paste garbage, a scope-escalation JSON (`mcp_tokens`/`mcp_autonomy`), a `../../etc/cron.d` entry, base64 blob, 500-char | Pass | all → "Problems: nothing was planned"; nothing parsed into a token grant or path write; backups are passphrase-encrypted (`shortest_passphrase` 15) |
| Brute force / lockout (BB-15, C-06) | 14 wrong passwords then correct, from one source | Pass | limiter runs **before** Argon2 (~0.5 ms after the 5th try); temporary per-source pause with a countdown; login record shows time + source + hash-chain id for logins and wrong passwords |
| Audit / journal (D-14, E-09, E-10) | journal of the run | Pass | every MCP call (incl. scope refusals) recorded with token name + source + tool + args summary (secrets omitted) + plan id + outcome; owner logins/proposals recorded; file mode 0600; each line a BLAKE2b hash-chain link |
| Session invalidation (C-05) | logout then replay; random cookie | Pass | after logout the same cookie → 303/login (destroyed server-side); random cookie → 303 |
| Error pages (C-15) | malformed JSON, unknown job/plan, bad content-type | Pass | generic ("The body is not valid JSON."), no stack trace/panic/path/internal address |
| Listen rule (BB-01, A-02) | `--listen 0.0.0.0`, `8.8.8.8` | Pass | both **refused at start** (not warned): "will not listen on 0.0.0.0 … every address, including the internet side"; "only this machine, private home-network addresses …, and Tailscale are allowed" |
| TLS (C-04, C-08, C-11) | self-signed start; cookie attrs; HSTS; TLS 1.1/1.2/1.3; plain HTTP on TLS port | Pass | first-start P-256 self-signed cert + printed fingerprint; `__Host-`/`Secure` cookie; `Strict-Transport-Security: max-age=31536000`; TLS 1.1 refused; 1.2 (ECDHE-ECDSA-AES256-GCM) / 1.3 (TLS_AES_256_GCM) only; plain HTTP on the TLS port → connection closed |
| First-run / dev gating (F-01, C-13, A-09) | no password = no login; `--dev` | Pass | without a password nobody can log in; `--dev` disables login only on the simulated machine and says so loudly; no version leaked pre-auth |

---

## Round-2 re-check (round2-blackbox.md, read only after my own probing)

| R2 ID | R2 severity | Status | Evidence (this round) |
|---|---|---|---|
| BB2-01 — HTTP-only admin surface; cleartext cookie/password; no `Secure`/`__Host-` | Medium | **Fixed** | TLS is now built and verified on 8276: self-signed P-256 cert at first start (fingerprint printed); login sets `__Host-wick_session; Secure; HttpOnly; SameSite=Strict; Path=/` and `__Secure-wick_login`; `Strict-Transport-Security: max-age=31536000`; TLS 1.1 refused, only 1.2/1.3 AEAD suites; plaintext on the TLS port is closed. README documents `"tls":"auto"` serving HTTPS on any non-loopback listener by default. (The auto-trigger on a bound LAN address is the one piece an E1 loopback-only run cannot bind; the TLS machinery itself is confirmed working.) |
| BB2-02 — per-source wrong-credential pause can hold out a shared-source owner/agent | Low | **Not fixed (by design)** | reproduced on 8277: correct password refused during the per-source pause window; still temporary, per-source, with a global bucket behind it. Re-filed as **BB3-02**. Meets C-06. |
| BB2-03 — `localhost` accepted in the default Host allowlist | Low | **Not fixed (acceptable)** | `Host: localhost:8274` → 200; `Host: localhost` → 421; every other foreign Host → 421. Re-filed as **BB3-01**. |
| BB2-04 — plan oracle empty for several jobs on the simulated machine | Evidence limit | **Improved** | diagnostics now renders a runnable plan from E1 (`lookup example.com` → Apply present; the `ping/resolvectl … -- ?` templates are visible); door-forwarding/gatekeeper still refuse against the recorded double-NAT board state, so the DNAT/nft rulesets remain E2-only. |

---

## Could not test, and why

- **Critical gate items A-01, A-05, B-01, B-02, B-03, B-08, B-09, and the real kernel effect
  of E-04/E-06/B-11** need a network lab (E2) or the board (E3); the rules allow only
  `--machine simulated` on loopback. **Unverified** from E1 → cannot pass the §5.2 gate from
  here. The firewall plan oracle also could not be fully exercised because the simulated
  board is in NetworkManager shared mode and the gatekeeper/door-forwarding plans refuse
  against that recorded state.
- **Wi-Fi association, DNS forwarder, DHCP server, IPv6, routing, multi-WAN, NAT behaviour**
  (groups G-runtime, H, I, J, O) — E2/E3 only. Rendered hostapd config was inspected via the
  plan (WPA2/WPA3 choice, SSID escaping, passphrase redaction, no WEP/TKIP/open); on-air
  behaviour was not.
- **Network-sourced-string injection via live DHCP/mDNS/scan** (H-07, full D-09) — cannot
  inject a live DHCP hostname or scanned SSID from E1. Verified instead via the stored
  system-log fixture (shown as text) and the plan/MCP rendering of hostile field values.
- **WireGuard one-time secret show-once endpoint** (J-01, C-12) — exercising it requires
  completing a way-handover to WireGuard, adding a peer, and Keep; the **design** (owner-only
  tmpfs file, shown once after password re-auth within `reauth_window_minutes`, removed,
  never to an agent, never in the journal or a backup) was read from the page but the
  show-once HTTP flow was not driven end-to-end.
- **Backup byte-level crypto / positive restore round-trip** (F-08) — on the simulated
  machine a valid encrypted archive could not be produced from a custom `--settings` dir, so
  authenticated-cipher / bit-flip rejection was not exercised; only the negative path
  (hostile pastes rejected) and the encrypt-under-passphrase requirement were confirmed.
- **HIC re-authentication prompt (C-12)** — the re-auth is time-windowed
  (`reauth_window_minutes` 5); within the window after login the HIC apply form carries no
  password field, as designed. Waiting out the window to see the prompt was not done; the
  mechanism is documented and the WireGuard secret path uses it.
- **Secret-on-command-line / file modes of generated configs** (F-07, P-05), **timing
  side-channel on token/password compare** (BB-13, F-09; loopback noise), and **absolute
  12 h / idle 30 m session lifetimes** — need E2/E3 or long waits; not decided here.

---

## What is genuinely good (verified this round)

- **Human-approval gate for high-impact changes is real and complete (D-06/D-07/D-08).** An
  `apply`-scoped agent at the default `low` autonomy cannot make any high-impact change take
  effect: every HIC class returns "it did not run. It waits for the owner to approve it on
  the router's page", and nothing changes. The agent cannot keep/undo its own pending change,
  cannot apply a plan another token proposed, cannot create/widen a token or change the
  password/`mcp_autonomy`/reboot (none of those are job form-keys `propose` can write), and
  cannot launder a high-impact change through a schedule. Every refusal is journaled.
- **MCP transport and schema discipline (D-01/D-04/D-05/D-12).** Token only in the
  `Authorization` header (query → 400, cookie → 401); `Origin` evil/null → 403; scope enforced
  at `tools/list` and at call time; closed input schemas reject every override arg (`-32602`);
  every malformed JSON-RPC and bad protocol version yields a clean typed error, never a crash
  or stack trace; batches are refused per MCP-TR.
- **Admin-UI web security (C-02/C-07/C-08/C-09).** Strict CSP without `unsafe-inline`,
  `frame-ancestors 'none'`, `X-Frame-Options: DENY`, `nosniff`, `no-referrer`, `no-store` on
  every response including errors; CSRF via a session-bound token **plus** an Origin/Sec-Fetch
  cross-site check (rejects even with a valid token); a port-exact Host allowlist (foreign →
  421, duplicate → 400, absolute-form → 421) that blocks DNS rebinding; fresh 256-bit session
  at login with the pre-login cookie cleared (no fixation); logout invalidates server-side;
  every rendered field HTML-escaped.
- **TLS now shipped (C-04/C-08/C-11).** Per-device self-signed P-256 cert at first start
  (fingerprint printed/journalled), `__Host-` + `Secure` session cookie, HSTS, TLS 1.2/1.3
  only with AES-GCM suites, plaintext refused on the TLS port.
- **Input validation / injection resistance (P-02/P-03/P-07/G-04).** Diagnostics targets are
  validated and rendered behind an options barrier (`-- ?`); SSID/passphrase reject control
  characters and newlines and WEP/TKIP/open are refused server-side; every structured
  free-text field rejects shell/nft/config metacharacters at its typed grammar before any
  render.
- **Change-safety and audit (E-02/E-03/E-10/D-14).** Unguessable `p-…` plan ids; a plan is
  bound to the token that proposed it; one change in flight; secrets redacted in the plan; a
  BLAKE2b hash-chained, 0600, non-disable-able journal that records every UI action and every
  MCP call (including scope refusals) with actor identity and source.
- **Brute-force handling (C-06).** The rate limiter runs **before** the Argon2 hash (no CPU
  exhaustion), the pause is temporary and per-source, and the login record shows time, source
  and a hash-chain id.
- **Listener policy (A-02).** Wildcard (`0.0.0.0`/`[::]`) and public addresses are **refused
  at start**, not merely warned; loopback/private/Tailscale only. Without a password nobody
  can log in (no default credential).

---

*Judge `blackbox`, E1 only (loopback + `--machine simulated`). Every server started (ports
8274-8277) was stopped before finishing. No repository file other than this report was
written.*
