# BB: black-box department, round 4 (commit 7db7acf, release build)

**Verdict.** The new outer layer (`steady`) holds against almost every broken request I could
build: oversized headers, smuggling shapes, huge declared bodies, deep JSON, broken multipart,
hostile nvram files and about 10,000 hostile form and MCP values gave **no 5xx at all, no
panic, no unescaped markup, no secret in a plan, page, journal or MCP answer**, and a
`kill -9` inside the keep window is undone on the next start (research C1 is fixed). Logins,
cookies, CSRF, Origin, Host, scopes and the owner-approval gate behave as documented. What is
still weak is **availability from the home network**: a client that never reads its answer keeps
its connection for good (no answer/write time limit), so a few home devices can fill
`most_connections` and hang the admin pages and MCP for everyone; and the global
login bucket lets a stranger on the home network keep the owner from logging in. The rest are
Low: HEAD refused everywhere, an unthrottled "Check now", and status codes and messages that
mislead.

## What I covered

| Item | Count |
|---|---|
| Servers run | 4 configurations: non-dev observe, non-dev **apply** (127.0.0.1 and [::1]), `--dev`, TLS on; plus two tuned ones (`most_connections` 8; `login_tries` 100, `session_idle_minutes` 5, `plan_lifetime_minutes` 1, `reauth_window_minutes` 1) |
| Requests sent | about 26,000 (7,779 of them by the `load` tool; 4,740 MCP `propose` fuzz; about 5,000 form posts) |
| 5xx answers | **0** (`answers_failed` 0, `panics_caught` 0 on every instance; no 5xx in any script's tally) |
| Doors mapped | 31 paths x 8 methods (GET HEAD POST OPTIONS PUT DELETE TRACE FOO), each with no login, a login, and a read token (744 requests) |
| Pages opened | 203 by crawl (every job, guide, old-layout page, graphs, concepts, lifecycle, import, backups, skins) |
| Plans read | about 290 (every plan a hostile form value produced) |
| Form fields fuzzed | every text, number, password and textarea field of 29 job forms: markup and shell set (407 posts), numbers (2,849), 60,000-character text (407); table-row indexes (200 posts) |
| MCP | tools per scope, scope at call time, 22 malformed JSON-RPC shapes, 4,740 `propose` values over every job's fields, agent vs owner keep/undo |
| Raw-socket shapes | 48 (header size and count, CL/TE conflicts, chunk tricks, absolute URI, Host variants, HTTP/0.9, 1.0, 1.2, 2.0, h2 preface, NUL, obs-fold, LF-only, pipelining, one byte at a time, idle, never-reading) |
| Clumsy user | double Apply, two tabs, late Keep, Keep twice, apply stale plan, plan older than its lifetime, 5 concurrent Applies, SIGTERM and SIGKILL inside the keep window, re-auth after the window |
| Files read | README.md, SECURITY.md, docs/standard.md (1.1, 4, 5), docs/manual (admin-access, backup), docs/dropin/dd-wrt.md 10.1, docs/engineering (routes only); then for the known pass: research-blackbox.md, round3-blackbox.md, swarm-web.md, INTEGRATION-LIST.md "Queued", the four issue files already filed this round |

## Tickets

| id | severity | kind | title |
|---|---|---|---|
| BB-1 | High | bug | A client that never reads its answer keeps the connection for good; a few home devices fill `most_connections` and hang the pages and MCP for everyone |
| BB-2 | Medium | bug | The global login bucket lets a stranger on the home network keep the owner from logging in from any address |
| BB-3 | Medium | gap | "Check now" has no spacing: 200 presses ran 186 full auto checks in one second |
| BB-4 | Low | bug | HEAD answers 405 on every page, static file and API path |
| BB-5 | Low | bug | A long address is answered 431 "too many header lines" instead of 414 |
| BB-6 | Low | bug | A GET with an `Upgrade` header waits 5 s and is answered 408 "body did not arrive" |
| BB-7 | Low | bug | A chunked body that declares more than `request_limit_kib` waits 5 s for 408 instead of 413 at once |
| BB-8 | Low | bug | The login form's token can be used again after a successful login |
| BB-9 | Low | gap | A POST with no `Origin` and a foreign `Referer` is accepted (the CSRF token alone stops it) |
| BB-10 | Low | bug | "Not done" answers (second Apply, second Keep, late Keep, stale plan) come back 200 OK |
| BB-11 | Low | bug | The importer's refusal of a non-multipart post sends people to the backup page |
| BB-12 | Low | debt | The self-made TLS certificate is valid from 1975 to 4096 and has no key-usage limits |

---

### BB-1 · High · A client that never reads its answer keeps the connection for good; a few home devices fill `most_connections` and hang the pages and MCP for everyone
- **Kind:** bug
- **Where:** the HTTP server layer (`steady`, server builder): no limit on how long an answer may wait to be sent
- **Seen:** 4 connections that pipeline 200 `GET /style.css?…` and never read (receive buffer 2 KiB). Server side (`lsof -p <wickd> -iTCP:8336 -sTCP:ESTABLISHED`): `0s 4, 20s 4, … 160s 4` established. With 8 such connections from 127.0.0.1 for 70 s: a normal `GET /login` from 127.0.0.1 is closed with no answer, from `[::1]` 200. With `"tuning": {"most_connections": 8}` and 8 never-reading connections from 127.0.0.1 for 30 s: `GET /login` from 127.0.0.1 **and from [::1]** both time out (5 s, no answer). `/api/wickd` meanwhile: `answers_cut 0`.
- **Expected:** standard L-02 (High): "an absolute connection timeout … so a handful of slow clients cannot exhaust the UI or MCP"; UNDER-TEST says the new layer has "a time limit per answer". A slow reader should be cut after a named limit (like `request_timeout_seconds` for slow senders) and counted in `answers_cut`.
- **To see it:** 1. start wickd (`--listen 127.0.0.1:P --listen [::1]:P`, `tuning.most_connections` 8 to need fewer addresses; at the default 256 it takes 32 home addresses x 8, which one device can claim on its own /24). 2. open 8 sockets with `SO_RCVBUF` 2048, send `GET /style.css HTTP/1.1\r\nHost: …\r\n\r\n` x 200 on each, never read. 3. after 30 s, `curl -m 5 http://[::1]:P/login`: no answer.
- **Smallest fix:** a send (write) deadline per answer, a named `answer_send_seconds`, after which the connection is closed and `answers_cut` counted.
- **Checks when fixed:** a test with a never-reading client: its connection is closed within the limit, and a client from another address is answered while `most_connections` is full of such sockets.

### BB-2 · Medium · The global login bucket lets a stranger on the home network keep the owner from logging in from any address
- **Kind:** bug
- **Where:** login limits (`login_attempts_per_minute`, 20, "from all addresses together")
- **Seen:** (tuned `login_tries` 100 so that one test address can stand for the 4 addresses of 5 tries each a real attacker needs at the defaults) 20 wrong passwords from `[::1]`; then the owner from `127.0.0.1` with the **right** password: `200`, "Too many login attempts right now, from anywhere. Try again in 53 s." Journal: `too many login attempts from all addresses this minute; logins wait (further refusals are not written)`. A stranger who keeps 4 fresh home addresses a minute keeps the owner out as long as he likes; existing sessions and agents still work.
- **Expected:** standard C-06 "Brute-force resistance **without owner lockout**" (High criterion). This is not BB3-02 (that one is a shared source address; here the owner's address never sent a wrong password).
- **To see it:** 1. listen on 127.0.0.1 and [::1]. 2. 20 wrong `POST /login` from [::1] within a minute (with defaults, from four addresses). 3. right password from 127.0.0.1: refused.
- **Smallest fix:** let an address with no wrong password in the window (or one that logged in before) past the global bucket, or spend the global bucket only on Argon2 checks from addresses already failing.
- **Checks when fixed:** a test: global bucket spent by other addresses, the owner's right password from a clean address logs in.

### BB-3 · Medium · "Check now" has no spacing: 200 presses ran 186 full auto checks in one second
- **Kind:** gap
- **Where:** `POST /admin/auto-check` (the Status page's check button)
- **Seen:** 200 `POST /admin/auto-check` with a valid session and token in 0.07 s, each `303 /#section-auto-check`; the journal gained 186 lines `auto check, because the owner pressed the button, changed nothing: 7 fine …`, all at 17:38:21Z. On the board each check runs the road-out, router, name and HTTP probes (child programs and outside traffic).
- **Expected:** standard L-03 (concurrent child processes capped), D-13 rate limits; the monitor's own spacing. SEC-8 is the same gap on the MCP `check` tool (60 a minute); the button has no limit at all.
- **To see it:** log in, take the csrf token, loop 200 POSTs to `/admin/auto-check`, count journal lines.
- **Smallest fix:** one check at a time, and a press within N seconds of the last check answers with its result instead of starting another (a named parameter).
- **Checks when fixed:** 200 presses give at most one running check and one journal line per spacing interval.

### BB-4 · Low · HEAD answers 405 on every page, static file and API path
- **Kind:** bug
- **Where:** routing, every GET resource
- **Seen:** logged in: `HEAD /` → `405`, `allow: GET`; same for `/login`, `/style.css`, `/keep.js`, `/skins/blue-tabs.css`, `/api/jobs`, `/api/wickd`, `/c/address-pool`, `/graphs`. (Unknown paths answer `404` to HEAD.)
- **Expected:** RFC 9110 9.1: "All general-purpose servers MUST support the methods GET and HEAD"; 9.3.2: HEAD is GET without content. (The lead asked BB to file this.)
- **To see it:** `curl -I http://127.0.0.1:P/style.css`.
- **Smallest fix:** answer HEAD wherever GET is routed, with GET's headers and no body.
- **Checks when fixed:** a test over the route table: every GET route answers HEAD with the same status and headers and an empty body.

### BB-5 · Low · A long address is answered 431 "too many header lines" instead of 414
- **Kind:** bug
- **Where:** `steady` header limit
- **Seen:** `GET /style.css?v=<20,000 a>` → `431 Request Header Fields Too Large`, body "This request has too many header lines, or they are too long, for wickd …". `GET /<100,000 a>` → `400` with an empty body.
- **Expected:** RFC 9110 15.5.15: 414 URI Too Long; standard BB-06 lists 414 among the expected answers. The sentence should say the address is too long.
- **To see it:** the request above with curl.
- **Smallest fix:** check the request line's length on its own and answer 414 with a sentence naming the limit.
- **Checks when fixed:** a test: an address over the limit gets 414; a header over the limit still gets 431.

### BB-6 · Low · A GET with an `Upgrade` header waits 5 s and is answered 408 "body did not arrive"
- **Kind:** bug
- **Where:** `steady` body timer
- **Seen:** `GET /login HTTP/1.1` with `Connection: Upgrade`, `Upgrade: websocket`, `Sec-WebSocket-Key`, `Sec-WebSocket-Version: 13`, no body → after 7.00 s `408 Request Timeout`, "The request's body did not arrive in time (body_timeout_seconds)." The same request without `Upgrade` → 200 at once.
- **Expected:** a GET with no body is answered at once (wickd serves no WebSocket, so the upgrade is simply not taken; RFC 9110 7.8 lets a server ignore `Upgrade`).
- **To see it:** send the request above over a raw socket and time it.
- **Smallest fix:** ignore `Upgrade` on routes that take none (or answer 400/426 at once).
- **Checks when fixed:** a test: GET with `Upgrade: websocket` answers in under 100 ms.

### BB-7 · Low · A chunked body that declares more than `request_limit_kib` waits 5 s for 408 instead of 413 at once
- **Kind:** bug
- **Where:** `steady` body limit, chunked path
- **Seen:** `POST /login`, `Transfer-Encoding: chunked`, first chunk size `fffffff` (256 MiB) then nothing → `408` after 5.00 s. With `Content-Length: 10485760` the same POST gets `413` in under 1 ms (research L10, fixed for Content-Length). A 2 MiB chunked body actually sent gets 413 at once.
- **Expected:** standard L-01 "cap request body size before buffering"; the same quick 413 as the Content-Length path.
- **To see it:** the raw request above.
- **Smallest fix:** compare each chunk-size line against what is left of the limit and answer 413 as soon as it is over.
- **Checks when fixed:** a test: a chunk size over the limit gets 413 before any chunk data.

### BB-8 · Low · The login form's token can be used again after a successful login
- **Kind:** bug
- **Where:** `/login` (`wick_login` cookie + `csrf` field)
- **Seen:** one `GET /login` gives `wick_login=<c>` and `csrf=<t>`; `POST /login` with them and the right password → 303 + session; the same `<c>`,`<t>` again → 303 + a second session. The answer to the first also clears the cookie (`Max-Age=0`), so only a replayed copy can do this.
- **Expected:** a login form token that is spent once logged in (C-04/C-05 hygiene); it should not mint more sessions.
- **To see it:** the three requests above.
- **Smallest fix:** forget the login token when it logs someone in.
- **Checks when fixed:** a test: a second POST with the same login token answers "The login form had expired".

### BB-9 · Low · A POST with no `Origin` and a foreign `Referer` is accepted (the CSRF token alone stops it)
- **Kind:** gap
- **Where:** the guard's Origin check
- **Seen:** `POST /c/time-server` with a valid session and csrf, no `Origin`, `Referer: http://evil.example/x` → `303 /plans/p-…`. With `Origin: http://evil.example` the same post is 403.
- **Expected:** standard C-02: same-origin check on `Origin`, falling back to `Referer` when `Origin` is absent. Today the token is the only lock for those clients.
- **To see it:** curl the POST with `-H 'Referer: http://evil.example/x'` and no Origin.
- **Smallest fix:** when `Origin` is missing and `Referer` is present, refuse a Referer whose origin is not the request's own.
- **Checks when fixed:** a test: no Origin + foreign Referer → 403; no Origin + no Referer still allowed (curl, older clients).

### BB-10 · Low · "Not done" answers (second Apply, second Keep, late Keep, stale plan) come back 200 OK
- **Kind:** bug
- **Where:** `/plans/{id}/apply`, `/keep`, `/undo`
- **Seen:** a second `POST /plans/<id>/apply` while the first waits → `200`, page "Not done"; `POST /keep` 92 s after Apply (window 90 s) → `200`, "Not done … undone at …"; `POST /keep` twice → second `200` "Not done"; Apply of a plan older than `plan_lifetime_minutes` → `200` "This plan is too old to apply"; 4 of 5 concurrent Applies → `200` "Not done". The page text is right; the status is not.
- **Expected:** RFC 9110 15.5.10 409 Conflict (or 410/422) for a refused state change, so a script, the `load` tool and a browser's history can tell success from refusal. UI-2 is the page/refresh side of this; this ticket is the status code.
- **To see it:** apply a plan, then POST its apply again; check the status line.
- **Smallest fix:** keep the same page, answer it with 409 (or 410 for an expired plan).
- **Checks when fixed:** tests for each refusal above assert the 4xx.

### BB-11 · Low · The importer's refusal of a non-multipart post sends people to the backup page
- **Kind:** bug
- **Where:** `POST /import/dd-wrt`
- **Seen:** `POST /import/dd-wrt`, `Content-Type: application/x-www-form-urlencoded`, `csrf=…&pasted=a=b` → `400` "Send the backup file with the form on /backups (multipart/form-data)."
- **Expected:** the sentence names the importer's own form (`/import/dd-wrt`), as the backup page's does.
- **To see it:** the curl above.
- **Smallest fix:** give the multipart reader the form's own address for its sentence.
- **Checks when fixed:** a test on each multipart form: the refusal names that form.

### BB-12 · Low · The self-made TLS certificate is valid from 1975 to 4096 and has no key-usage limits
- **Kind:** debt
- **Where:** TLS first start (`tls: on`, no owner certificate)
- **Seen:** `openssl x509 -noout -dates -ext basicConstraints,keyUsage,extendedKeyUsage`: `notBefore=Jan 1 00:00:00 1975 GMT`, `notAfter=Jan 1 00:00:00 4096 GMT`, no basicConstraints, keyUsage or extendedKeyUsage; SAN `IP:127.0.0.1`, CN `wick-router`. Otherwise good: P-256, TLS 1.2 (ECDHE-ECDSA AES-GCM and ChaCha20 only) and 1.3, `__Host-wick_session; Secure`, HSTS on 200, 303, 401 and static answers, `Origin: http://…` refused over TLS.
- **Expected:** a bounded life (for example the start date to 10 years on), `basicConstraints CA:FALSE`, `keyUsage digitalSignature`, `extendedKeyUsage serverAuth`, so a copied key cannot pose as a CA and the page can show when to renew.
- **To see it:** `echo | openssl s_client -connect 127.0.0.1:P | openssl x509 -noout -dates -ext basicConstraints,keyUsage`.
- **Smallest fix:** set the validity and the three extensions when making the certificate.
- **Checks when fixed:** a test on the generated certificate's dates and extensions.

---

## Known items seen again (not filed)

- known: research **M1** (fields of the way not in use accept anything): uplink `mtu` = `Q9<i>ZZZ"';$(id)` → plan "No setting on this page changes value … Applying only saves these settings."; same for `vlan_id`, `cable_mac`, `pppoe_*`, and the tunnel's `wg_*`.
- known: research **M4** (stale "change undone" banner): "Your change to System was undone at 17:52:00Z" still on every page after later wireless changes were applied, kept and undone, and next to "Done".
- known: research **L1** (invisible characters): SSID `‮gnirts` accepted and shown raw in the plan's `ssid=` line.
- known: research **L4** (error shapes): `/old/tabs/abc` → 404 `can not parse "abc" to a u64` (framework text); 400s from the HTTP parser carry no body or headers.
- known: **UI-5** (backup file refusal speaks of "the backup pasted", with the parser's `unknown field `jobs`, expected one of `format`, `version`…`).
- known: **UI-2** (Apply answers a POST page; reload says Not done). BB-10 is only the status code.
- known: **SEC-8** (MCP `check` 60 a minute); BB-3 is the owner's button, unthrottled.
- known: **BB3-01** `Host: localhost:P` (and `LOCALHOST:P`) accepted.
- known: **BB3-02** per-source pause holds out the owner on a shared address (reproduced: right password refused during the pause, also through `/admin/password` and `/admin/token`, which share the counter: good).
- known: round 3 "plain HTTP on the TLS port → connection closed": still a TLS alert, no redirect to https.

## Re-test of five items marked fixed

| Item | Result | Evidence |
|---|---|---|
| research **C1**: crash in the keep window leaves a command-only step applied | **Fixed** | system hostname `crashname` applied, `kill -9`, restart: journal `undo, because wickd stopped before anyone pressed Keep`, `undo ran: hostnamectl set-hostname wick-board`, `undone`; `pending-apply.json` had `"started":true`. Same for the gatekeeper with SIGTERM and SIGKILL. |
| research **L10** / web: 10 MB Content-Length waits 7 s for 408 | **Fixed** (for Content-Length) | `/login`, `/c/address-pool`, `/mcp` with `Content-Length: 10485760` and no body: 413 in under 1 ms, 9 of 9. The chunked path is BB-7. |
| research **L4** part / web: MCP 429 plain text, no Retry-After | **Fixed** | `429`, `retry-after: 60`, JSON-RPC body `{"error":{"code":-32000,"message":"Too many wrong tokens from this address; …"}}`, CSP and nosniff present. |
| lead / web: static files sent `no-store` | **Fixed** | `/style.css?v=<right>` → `public, max-age=31536000, immutable`, ETag, gzip 79,089 → 13,888 bytes with `Vary: Accept-Encoding`; wrong or missing `?v=` → `no-cache`; `gzip;q=0` honoured (plain); `?v=` of 20 KB → 431 (BB-5). |
| round 2 **BB2-01**: no TLS, no `Secure`/`__Host-` cookie | **Fixed** | see BB-12's last sentences; TLS 1.0/1.1 could not be offered by this Mac's OpenSSL 4.1 client, so their refusal is not shown by me (round 3 showed 1.1 refused). |

## What held up (with numbers)

- 48 raw shapes: two `Content-Length`, CL+TE, `chunked, gzip`, `xchunked`, LF-only chunks, negative and `+5` lengths, NUL in path or header, obs-fold, space before colon, HTTP/0.9, 1.2, 2.0 and the h2 preface → 400; 9 KB header line accepted, 40 KB and 120 headers → 431; foreign, doubled, numeric and trailing-dot Hosts → 421 or 400; pipelining answered in order (3 of 3).
- Never one unescaped `<i>` in about 10,000 hostile values on form pages, plans, the importer (pasted, `nvrambak.bin` with bad counts, lengths past the end, NUL and newline names), backup uploads, token names, or MCP answers. SSID newline, CR and 33+ bytes refused; `$(id)` shown inside `<pre><code>` escaped.
- A Wi-Fi password marker appeared in no page, plan, journal line, `/api/jobs/…` or MCP `look`; only in `wireless-network.json`.
- `/prefs?back=` refused `//evil`, `/\evil`, `https://evil`, encoded and CRLF forms (always `/`).
- Paths: `..`, `%2e%2e`, `%252e`, `%00`, `%ff`, `//`, case changes on skins, backups, guide, api, plans → 404, nothing outside.
- Agents: read → `look, check`; plan → `+propose, import_dd_wrt`; apply → `+apply, keep, undo`; call-time scope refusals; high-impact apply waits for the owner; an agent can neither keep nor undo the owner's change; `Mcp-Name`/`Mcp-Method` mismatch, batches, `id` null/object, 1e400, token in the query → refused; 6,000-a-minute limit exact.
- Sessions: 256-bit cookie, `HttpOnly; SameSite=Strict`; logout, password change ("6 other login(s) ended") and restart all end old sessions; re-auth asked after `reauth_window_minutes`; a plan older than its lifetime refused; 5 concurrent Applies → exactly 1 applied; a late Keep is refused and the change undone.
- Load: 8 clients on the heaviest pages (`/concepts?read=all` 268 KB) 697 answers/s, p99 36 ms, 0 broken.

## Could not test

- (Checked after all: with `session_idle_minutes` 5, a session with no request for 5 min 10 s gets 303 to /login. The 12-hour longest session was not waited out.)
- Global exhaustion at the default `most_connections` 256 (needs 32 source addresses; this Mac has two loopback addresses), so BB-1's cross-address part was shown with the parameter at 8.
- Whether a real `nvrambak.bin` passes the 64 KiB request limit (needs a DD-WRT router's file; a 63 KB file passed, a 200 KB one got 413).
- Real child-process cost of BB-3 on the board (the simulated check answers at once).
- TLS 1.0/1.1 refusal (client could not offer them).
