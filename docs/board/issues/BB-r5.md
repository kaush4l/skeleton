# BB: black-box department, round 5 (commit 16ff8a0, release build)

**Verdict.** Round 4's list is almost all mended, checked by its own steps: a never-reading
client is now cut at `answer_send_seconds` (30 s) and one address may hold only 8 connections;
the owner gets in past a stranger's spent login bucket; 200 "Check now" presses run one check;
HEAD, 414, Upgrade, the spent login token, the foreign Referer, the 409s, the importer's
sentence and the ten-year certificate all behave; the older H1, M3, M4, M5, L2, L6, L7, L9, L10
and C1 are fixed. The new doors hold too: `wickd install` refuses on this Mac and names every
odd argument, the new tunnel end is shown once (four presses at once: one config, three "No
config waiting") and never while its change waits for Keep, imports up to 1 MiB, name records
and the public name's kinds refused every hostile shape I sent, and 386 markup posts after the
look's rewrite gave no unescaped tag and no 5xx. What keeps the area down is one **new High**: a
request with a chunked body that never ends is answered (401 at once or 408 at 5 s) and then
its connection is **kept open for good** (10 minutes seen, never cut). Eight such one-line
requests, sent once, take one address's 8 places; with `most_connections` 8 they hang the
pages for every address. Next comes what is left of BB-1 (a client that reopens every 30 s
keeps others out 11 times in 13), then Lows.

**Score: 7.4 / 10.** One High open (BB-13) and one Medium (BB-14); everything else is Low.

## What I covered

| Item | Count |
|---|---|
| Tickets checked again | 30 (BB-1 to BB-12; BB-H1; BB-M1 to BB-M5; BB-L2 to BB-L7, BB-L9, BB-L10; C1) |
| Servers run | 17 starts on 127.0.0.1 and [::1]:8415, apply mode, without `--dev`: defaults; `most_connections` 8; TLS on; `request_limit_kib` 1024; journal 64 KiB x 1 file; `keep_window_seconds` 30 with `plan_lifetime_minutes` 1; `login_tries` 100; five with a shifted clock (below) |
| Requests sent | about 7,500: 1,500 MCP proposals at, under and over every stated limit of 306 fields (two runs; the first hit the 60-a-minute limit); 386 markup posts over every text, list, number and choice field; 3,000 `look` calls into a full journal; 200 "Check now"; 25 login attempts; 30 imports (60 KB to 5 MiB, 16,385 and 150,000 pairs); about 120 raw HTTP shapes; about 400 connections from the slow-client scripts |
| Pages opened | about 900 (plan pages, refusals, 14 error addresses, the new end page, `/lifecycle`, the status page) |
| Plans read | about 120 by hand (block lists, name records, public name, tunnel, roads, hostname) |
| 5xx answers | **0** |
| Hours of load | none in this round (RUN's area); the longest held connection test ran 10 minutes |
| Clock shifted | a small library loaded with `DYLD_INSERT_LIBRARIES` moves every `clock_gettime` forward by a number of seconds read from a file, so 1 h and 12 h of session life passed in seconds. A big jump can cut a request in flight (two 408s seen, mine) |
| Files read | `README.md` (tuning table), the round-5 records `b1-steady`, `b1-door`, `b1-flow`, `b1-lifecycle`, `b2-rest`, `b3-pages`; `docs/judging/research-blackbox.md`; `docs/board/README.md`; for the known pass `SEC-r5.md`. Code only to explain findings already had: `server/src/cli.rs` (install words), `guard.rs` (sessions, `Slots`, `source_key`), `main.rs` (limits), `new_end.rs` (head), `packages/router/src/dropin/nvram.rs` (file layout) |

## The check-again table

| id | verdict | evidence, in one line |
|---|---|---|
| BB-1 | fixed in part | 8 never-reading clients (`most_connections` 8): [::1] gets no answer at 2, 12, 22 s, then 200 from 32 s on; the cut works. A client that reopens keeps others out: **BB-14** |
| BB-2 | fixed | 21 wrong passwords and 4 "Too many … from anywhere" from [::1]; the owner's right password from 127.0.0.1 → `303` and a session |
| BB-3 | fixed | 200 `POST /admin/auto-check` in 0.04 s, all 303; the journal gained **1** auto-check line; 3 MCP `check` calls returned that same report |
| BB-4 | fixed | `HEAD` on `/`, `/style.css`, `/api/wickd`, `/c/address-pool`, `/graphs`, `/nope`: GET's status and Content-Length, empty body (the status page's length moves with its live numbers) |
| BB-5 | fixed in part | `?v=` of 16,384 to 60,000 bytes → `414` "This request's address is longer than wickd reads (header_limit_kib)"; from 65,536 bytes → `400` with an empty body: **BB-15** |
| BB-6 | fixed | GET `/login` with `Upgrade: websocket`: first byte at 0.000 s, `200`, `connection: close` (5 of 5) |
| BB-7 | not done (owner) | still `408` at 5.0 s for a chunk size `fffffff`. It still matters: it is the same chunked path as **BB-13**, now the worse half. P-2's (a), refusing chunked bodies with 411, would also end BB-13, but it would also end the import's only way past 64 KiB today (K-27), so the import's limit must come first |
| BB-8 | fixed | the same `wick_login` cookie and token posted again after a login → `200` "The login form had expired. Try again." and no session cookie |
| BB-9 | fixed | no Origin, `Referer: http://evil.example/x` → `403` "Requests from other sites are refused."; also for `…:8416`, `127.0.0.1.evil.example`, `null`; own Referer and no Referer → 303 |
| BB-10 | fixed | second Keep, Undo after Keep, Apply while another waits, Apply after a newer plan was kept, Keep 33 s after Apply (window 30), Apply of a plan 62 s old (lifetime 1 min): all `409 Conflict` with their sentence |
| BB-11 | fixed | urlencoded post to `/import/dd-wrt` → `400` "Send it with the form on /import/dd-wrt (multipart/form-data)." |
| BB-12 | fixed | `notBefore=Dec 1 00:00:00 2026`, `notAfter=Dec 1 00:00:00 2036`, `Basic Constraints: critical CA:FALSE`, `Key Usage: critical Digital Signature`, `Extended Key Usage: TLS Web Server Authentication`, SAN 127.0.0.1 and ::1 |
| BB-H1 | fixed | first token call 36 ms, the next 0.3 to 0.7 ms; 200 more token calls RSS 28.8 → 29.3 MB. RSS 9.0 → 28.8 MB after the first call stays, but `vmmap` shows it as `Malloc Large (empty) 19.0M`: freed memory macOS keeps; the board's musl number is for the board |
| BB-M1 | fixed in part | `mtu`, `vlan_id`, `pppoe_*`, `wg_port`, `wg_table` of a way not in use are now refused with their range; `cable_mac=zz`, `wg_address=not an address`, `wg_peers=garbage line` still pass as "Saved": **BB-16** |
| BB-M2 | fixed | every list took its stated line count with its own example line and refused one more ("can have at most N lines, each at most 4096 bytes long"); 4,096-byte lines taken, 4,097 refused ("Line 1 of … is longer than 4096 bytes."); every text at `max_len` taken, one over refused naming the limit. The one field whose stated range is not what is taken: **BB-17** |
| BB-M3 | fixed | `ts_offer` problem comes whole (432 characters, ending "…then the home network's routed way).") |
| BB-M4 | fixed | after a timed undo the banner shows on every page; after a later change is kept it is gone from `/`, `/c/system`, `/c/time-server` |
| BB-M5 | fixed | `journal_most_kib` 64, 1 file: 3,000 `look` calls → "2575 line(s) about looking and asking … were not written"; then a wrong password → `wrong password from 127.0.0.1` written |
| BB-L2 | fixed | `true` → "send … as text, not true or false"; 2^64, `100.0`, `1.5` → "a number is sent as a whole number like 100"; null, list, object → "send text or a whole number". Its words are wrong for most fields: **BB-18** |
| BB-L3 | fixed in part | 70 changes → "At most 64 changes in one propose call."; a 500-character job → the pattern's sentence. No tool has `outputSchema`: that rest stays the board's BB-L3 row |
| BB-L4 | fixed in part | 404 is wickd's page for a person (`/old/tabs/abc`, `/c/nope`, `/plans/nope`) and `{"error"}` under `/api/`; a forged form is a 403 page. Plain text or empty bodies are left: **BB-15** |
| BB-L5 | fixed in part | `what_changes.settings[].label`, `"impact": "low"`. A field's `kind` is still sometimes a string, sometimes a one-key object: **BB-19** |
| BB-L6 | fixed | every range sentence of the 484 number cases in the sweep read: "a VLAN id from 0 to 4094", "a UDP port from 1 to 65535", "a prefix length from 8 to 24", "from 1 to 15 seconds"; none glued |
| BB-L7 | fixed | `"hello"`, `42`, `null` → "The body must be one JSON-RPC object"; id 10^30 → "a whole number that fits in 64 bits"; an older plan after a newer was kept → "A newer plan for the same job, from the same …"; a wrong form token → "missing, or is not this login's" |
| BB-L9 | fixed | `grep -c 'refused: *$'` = 0; refused lines carry the reason ("refused: 1 problem(s): The router's name can be at most 63 bytes long.") |
| BB-L10 | fixed | Apply → `303` to `GET /plans/{id}`; reloading that page re-posts nothing |
| C1 | fixed | hostname `crashname5` applied, `kill -9`, restart → `undo ran: hostnamectl set-hostname wick-board`; road `10.20.0.0/24` applied, `kill -TERM` → `undo ran: ip route del 10.20.0.0/24 …`; `pending-apply.json` had `"started":true` |

## New tickets

| id | severity | kind | title |
|---|---|---|---|
| BB-13 | High | bug | A request whose chunked body never ends is answered, and then its connection is kept for good; eight of them hang the pages for everyone |
| BB-14 | Medium | bug | (rest of BB-1) A never-reading client that reopens each time it is cut keeps other addresses out most of the time |
| BB-15 | Low | bug | (rest of BB-5 and BB-L4) Six refusals still come as plain text, an empty body or 200 |
| BB-16 | Low | bug | (rest of BB-M1) For a way not in use, a borrowed MAC, a tunnel address and peer lines are not checked for shape |
| BB-17 | Low | bug | The lease field states 0 to 31,536,000 seconds; the job refuses 1 to 119 and anything over 604,800 |
| BB-18 | Low | bug | An agent's `true` or `false` is answered "send on or off" for every field, names and numbers too |
| BB-19 | Low | debt | (rest of BB-L5) A field's `kind` is a string for some kinds and a one-key object for others |

---

### BB-13 · High · A request whose chunked body never ends is answered, and then its connection is kept for good; eight of them hang the pages for everyone
- **Kind:** bug
- **Where:** the web server layer, chunked request bodies (`steady`; the same path as BB-7)
- **Seen:** `POST /login HTTP/1.1`, `Transfer-Encoding: chunked`, then `fffffff\r\n` and nothing more → `408 Request Timeout` at 5.0 s (no `connection: close`), and the connection **stays open**: 4 such connections were still open at 60, 120 … 600 s (client and `lsof` on wickd agree). Same for `10\r\nabc` (408 at 5 s), for `GET /login` with a chunked body, and for `POST /c/system` or `POST /mcp` with a chunked head and no data (`401` at once, still open at 90 s). A `Content-Length: 50` body with 2 bytes is closed at 7.0 s, as it should be. With `most_connections` 8: 8 such requests from 127.0.0.1, sent once → `GET /login` from **[::1]** gets no answer at 15, 40, 65 and 90 s. Unlike BB-1, nothing ever cuts them and the sender does nothing after the first 150 bytes.
- **Expected:** standard L-02 (High): "an absolute connection timeout … so a handful of slow clients cannot exhaust the UI or MCP"; README: `body_timeout_seconds` "a request whose body has not arrived whole by then is refused", and RFC 9112 9.6: a server that answers before reading the whole body should close the connection. At the defaults it takes 32 home IPv4 addresses (8 each), which one device can give itself.
- **To see it:** 1. start wickd on 127.0.0.1 and [::1] with `"tuning": {"most_connections": 8}`. 2. open 8 sockets from 127.0.0.1, send `POST /login HTTP/1.1\r\nHost: 127.0.0.1:P\r\nTransfer-Encoding: chunked\r\n\r\nfffffff\r\n` on each, read nothing more. 3. after 15 s, `curl -m 5 'http://[::1]:P/login'`: no answer; again after 10 minutes: still none.
- **Smallest fix:** after any answer to a request whose body was not read to its end, close the connection (send `Connection: close` and shut it), as the Content-Length path already does.
- **Checks when fixed:** a test: a chunked request with an unfinished body gets its answer and the connection is closed within `disconnect_timeout_seconds`; with `most_connections` full of them for 10 s, a client from another address is answered.

### BB-14 · Medium · (rest of BB-1) A never-reading client that reopens each time it is cut keeps other addresses out most of the time
- **Kind:** bug
- **Where:** the web server layer (`answer_send_seconds`, `connections_per_address`, `most_connections`)
- **Seen:** `most_connections` 8; 8 threads from 127.0.0.1 each pipeline 200 `GET /style.css` with a 2 KiB receive buffer, never read, and open a new connection as soon as one is closed (32 opened in 125 s). `GET /login` from [::1] every 5 to 10 s: **11 of 13 got no answer** (5 s timeout); the two that got through came right after a cut. The 30-s cut alone frees a place for under a second.
- **Expected:** standard L-02 as in BB-13: a handful of slow clients should not keep the UI or MCP from other addresses. At the defaults it needs 32 IPv4 addresses on the home network (8 each; IPv6 is counted per /64, which is good).
- **To see it:** BB-1's steps with a client that reconnects when its socket is reset, and probe from [::1] every 5 s for 2 minutes.
- **Smallest fix:** keep a few places free for addresses that hold none (for example, refuse a new connection from an address once `most_connections` minus a named reserve is in use and that address already holds one), or pause an address whose answers were not taken.
- **Checks when fixed:** a test: an address that keeps reopening never-reading connections cannot keep a fresh address from being answered.

### BB-15 · Low · (rest of BB-5 and BB-L4) Six refusals still come as plain text, an empty body or 200
- **Kind:** bug
- **Where:** `steady` and actix's parser (413, 400), the guard (foreign Origin), `backups.rs`, the skins route, the importer
- **Seen:** (1) `GET /style.css?v=<65,536 a>` → `400` with an empty body (16,384 to 60,000 get 414 with a sentence). (2) a page form over `request_limit_kib` → `413` `text/plain` "This request says it is larger than wickd reads…"; the same at `/mcp`, where an agent expects JSON-RPC. (3) `Origin: http://evil.example` → `403 text/plain` "Requests from other sites are refused." (4) `/backups/nope` → `404 text/plain`; `/skins/nope.css` → `404 text/plain` "There is no such skin." (5) `/backups` urlencoded → `400 text/plain`. (6) a 5 MiB chunked import → `413` naming `request_limit_kib`, though the importer's limit is 1 MiB; a 1,048,577-byte file → `200 OK` with "That is 1048577 bytes; … at most 1048576."
- **Expected:** BB-L4's goal (one shape: a page for a person, JSON or JSON-RPC for an agent); RFC 9110 15.5.15 (414) for the long address; a refusal is not 200 (BB-10).
- **To see it:** the requests above with curl, reading `Content-Type` and the body.
- **Smallest fix:** route these refusals through the same refusal page / JSON writer the 404s now use; answer 414 before actix's own limit; 413 or 422 for the too-large file.
- **Checks when fixed:** a test over these six: a person gets an HTML page, `/mcp` gets JSON-RPC, none is empty or 200.

### BB-16 · Low · (rest of BB-M1) For a way not in use, a borrowed MAC, a tunnel address and peer lines are not checked for shape
- **Kind:** bug
- **Where:** uplink (`cable_mac`), tunnel (`wg_address`, `wg_peers`) when another way is drawn
- **Seen:** MCP `propose uplink {"cable_mac":"zz"}`, `tunnel {"wg_address":"not an address"}`, `tunnel {"wg_peers":"garbage line"}` → `ready: true`, "no setting changes value … apply only saves the settings"; applying the first → "Saved". The page form says the same. In the same state `mtu=-1`, `vlan_id=5000`, `wg_port=0` are refused with their range, and `a\0b` with "cannot contain control characters".
- **Expected:** the lifecycle lane's fix: "a value for a way-beside field that is not the drawn one is checked for shape; a wrong one is a problem".
- **To see it:** the three proposals above on a fresh simulated copy (uplink on Wi-Fi, tunnel on Tailscale).
- **Smallest fix:** run each way's own shape check (MAC, address with size, peer line) on its fields whether or not the way is drawn.
- **Checks when fixed:** a test: each of the three values gives a problem naming its shape while the way is not in use.

### BB-17 · Low · The lease field states 0 to 31,536,000 seconds; the job refuses 1 to 119 and anything over 604,800
- **Kind:** bug
- **Where:** address pool, `lease_seconds` (field limit vs the job's own check)
- **Seen:** `/api/jobs/address-pool` field `lease_seconds`: `{"Number": {"min": 0, "max": 31536000, "unit": "seconds"}}`. MCP `propose` with `31536000` and `604801` and `119` → "A lease must be 0 (the default) or from 120 to 604800 seconds."; `604800` and `0` pass that check. The only one of 121 number fields whose stated end is refused for its range.
- **Expected:** BB-M2's rule: a value is bounded by its own field; the form's `max` and the schema an agent reads should be what is taken.
- **To see it:** the proposals above; or type 1000000 into the form (its `max` allows it).
- **Smallest fix:** give the field the job's range (and say "0 or" in its help), or let the job take what the field states.
- **Checks when fixed:** the boundary sweep: min and max of every number field are taken, one past is refused.

### BB-18 · Low · An agent's `true` or `false` is answered "send on or off" for every field, names and numbers too
- **Kind:** bug
- **Where:** MCP `propose`, the type check of `changes`
- **Seen:** `{"hostname": true}` → `hostname: send "on" or "off" as text, not true or false.`; the same sentence for `log_lines_shown`, `time_zone`, `wifi_password`, `records`. For a name, "on" would be taken as the router's name.
- **Expected:** the refusal tells what that field takes (BB-L2's own aim: "refused with what to send"): "on" or "off" for a toggle, text for a text field, a whole number for a number.
- **To see it:** MCP `propose system {"hostname": true}`.
- **Smallest fix:** look up the field's kind before choosing the sentence.
- **Checks when fixed:** a test: `true` for a text, a number and a toggle field gives three different sentences.

### BB-19 · Low · (rest of BB-L5) A field's `kind` is a string for some kinds and a one-key object for others
- **Kind:** debt
- **Where:** `/api/jobs/{id}` and MCP `look` (`fields[].kind`)
- **Seen:** `"kind": "Toggle"` next to `"kind": {"Text": {"max_len": 18}}` and `{"Number": {"max": 15, "min": 1, "unit": "seconds"}}`: an agent must test the type before reading it; the names are Rust's enum variants.
- **Expected:** BB-L5's aim: one name, one meaning, one shape (for example `{"kind": "text", "max_len": 18}`).
- **To see it:** `curl -H 'Authorization: Bearer …' /api/jobs/uplink`.
- **Smallest fix:** serialize `kind` with an internal tag (`"type"`) and lower-case names.
- **Checks when fixed:** every field's `kind` is an object with the same key for its name.

---

## Known items seen again (not filed)

- known: **SEC-15** (a block list that names a site resolving to the router). New: the public name takes the same: dyndns2 `update_server = 127.0.0.1.nip.io` and custom `update_address = https://127.0.0.1.nip.io/u?h={name}` are planned (`url = "https://127.0.0.1.nip.io/nic/update?…"`), so the provider token would go to a name that answers with the router's own address.
- known: **K-27** (the import past 64 KiB, joins lane). New: with `Content-Length` (every browser) a 200 KB `nvrambak.bin` gets `413`; with chunked it is read. Even at `request_limit_kib` 1024 (its maximum), a file of exactly 1 MiB, which the page promises ("Up to 1 MiB of settings is read"), is 413, because the form's own parts add 312 bytes.
- known: **K-37** (an empty hostname shown as a change "bb5-new → (empty)"; N identical lines give N identical problems: 8 lines `guest 10.78.0.1/24` give "The name guest is listed twice." seven times).
- known: **BB-L1** (U+202E taken raw): also in a name record (`txt-record=nas.home.arpa,"‮evil"` planned).
- known: **BB-7** (above).

## What held up (with numbers)

- `wickd install` on macOS: alone and with `--first-guard-anyway` (twice too) → "works only on a Linux machine that runs systemd … nothing was changed", exit 1; `--bogus`, `extra`, `--apply=no`, `--settings`, `--`, `--APPLY`, `--help`, `""`, 300 `A` → "I do not know "…" for wickd install", exit 1; nothing under `/usr/local/bin` or `/etc/wick`.
- The new end page: no login → `303 /login?next=/tunnel/new-end` (GET) and `401` (POST); an apply token → the login page; forged token, foreign Origin → 403; a wrong password → "That password is not right." and journaled as a wrong password; 60,000-character password → handled, 70,000 → 413; while the change waits for Keep → "Keep it first"; four presses at once → one config with its QR code (`no-store`), three "No new end's config is waiting"; journal: "shown … once; its file was removed", no key in the journal.
- Block lists by address: `http://`, `file://`, IP literals (v4, v6, hex, decimal), `localhost`, `.home.arpa`, user:pass, a port, spaces, quotes, `#`, over 300 characters → refused; plans fetch with `curl --proto =https --tlsv1.2 --max-filesize 4194304 --max-time 15`, no redirects; high impact.
- Name records: quotes, backslash, comma, `#`, tab, 256-byte notes (255 taken, multibyte counted in bytes), unknown kinds (`ptr`, `caa`), out-of-range preference and door, bad service names, names outside the local domain → refused with a line number; `$(id)` written as quoted dnsmasq data.
- Public name: the token never appears on a plan (`(hidden)`); `http://`, IP literals, user:pass in the address, `"`, `#`, a name with `$(`, a server with a port or a path → refused; tokens with a newline or over 128 bytes → refused.
- Limits: a form body of 65,536 bytes is read, 65,537 is 413; MCP the same; a header of 16,000 bytes is taken, 16,384 is 431. Imports: 16,384 pairs read, 16,385 and 100,000 refused in 0.02 s; RSS 39.7 MB after.
- Sessions by shifted clock: with `session_longest_hours` 1 and a request every 10 minutes, the login works at +3,590 s and ends at +3,610 s; at the defaults (idle raised to 1,440) it works at +43,170 s and ends by +43,250 s (12 h); idle 30 min works (a 1,780 s gap kept it, 1,800 s ended it).
- 386 posts of `"'><wk5 x=1>&amp;` plus U+202E into every text, list, number and choice field of 28 job forms: no `<wk5` in any refusal or plan page, no 5xx.

## The list to 9.5

1. **BB-13** (High): close a connection whose chunked body was not read to its end.
2. **BB-14** (Medium): a reserve so one address that reopens cannot keep everyone out.
3. Then the Lows BB-15 to BB-19, BB-7 (the owner's choice), and the rest of BB-L3 (`outputSchema`).

**What no ticket covers yet:** a gate test that holds `most_connections` full with each slow shape (never-reading, reopening, unfinished chunked) and checks another address is answered (K-40 asks for the never-reading one only).

**Could not test:** BB-13 and BB-14 at the default 256 connections (they need 32 source addresses; this Mac has 127.0.0.1 and ::1, so 16 at most); whether fresh addresses can spend the clean-address login bucket (needs more than 20 addresses); TLS 1.0 and 1.1 refusal (this Mac's client cannot offer them); `wickd install` on Linux (and never with `--apply` here); the 12-hour limit except with a shifted clock.

**Only the board can show:** BB-H1's memory after the first token call under musl (on macOS it stays as freed memory); BB-13 and BB-14 from real home devices; the real cost of a "Check now" (the simulated check answers at once); the kept WireGuard tunnel after a restart (the simulated machine forgets it, so the Tunnel page says the settings and the machine disagree).
