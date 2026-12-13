# BB: black-box department, the short look after round 5 (commit ac55108, release build)

**Verdict.** Round 5's High is mended. A request whose chunked body never ends now gets its
answer (408 at 5 s, or 401 at once) and its connection is closed 2 s later, every time. I
repeated my own steps and held them for ten minutes at `most_connections` 8 and at the
default: the pages answered both addresses 41 times in 41. I tried 368 more method, path and
login shapes, the trickle, the short `Content-Length`, `Expect: 100-continue`, the pipelined
second request and TLS with two workers: no connection outlived 7 s. BB-14 is mended for the
case it named: a never-reading client that reopens each time it is cut (313 connections in
150 s) no longer keeps another address out (30 answers in 30; round 5 got 2 in 13). K-37's
layout and theme, K-27 and K-1 hold by their own steps. `install` and `uninstall` refuse on
this Mac whatever they are given. What is left is Low. Some of the web server's own refusals
still come empty or as plain text (BB-21), and with a token a malformed chunk gets no answer
at all. Two pairs of setting values are taken that should not be: `connections_kept_free` at
or above `most_connections` less one leaves every device one connection (BB-20), and a
wrong-type value in `wickd.json` gets an error that does not name its key (BB-22).

**Score: 9.0 / 10.** No High or Medium of mine is open. The Lows left are bugs a careful
user rarely meets.

## What I covered

| Item | Count |
|---|---|
| Tickets checked again | 6 (BB-13, BB-14, BB-15 with BB-L4's rest, K-37 at `/prefs`, K-27, K-1) |
| Servers run | 12 starts on 127.0.0.1 and [::1]:8415, apply mode, without `--dev`: `most_connections` 8; the defaults; `connections_kept_free` 1, 4, 7, 8 and 64 at `most_connections` 8; TLS on with `workers` 2; `answers_kept_most_kib` 64 and 65,536 with `survey_kept_minutes` 0 and 30; `most_sessions` 1. Plus 41 starts that read a test copy of `wickd.json` with one tuning value changed (values at, under and over each range, wrong types, pairs) |
| Held connections | 10 min 26 s at `most_connections` 8, the same at the default (8 unfinished chunked requests each, sent once); 3 min of 8 reopening chunked senders (1.3 million connections opened, nearly all closed at once); 2.5 min of 8 reopening never-reading clients |
| Requests sent | about 1,000 by hand and by script (368 unfinished-chunk shapes, 20 body shapes, 42 refusal shapes, 14 `/prefs`, 22 large bodies, 120 token reads, 340 page and look calls at the new settings' ends), and the connection floods above |
| Command line | 31 `wickd install` / `uninstall` calls with odd and repeated arguments; never `--apply`, never sudo; nothing appeared under `/etc/wick`, `/var/lib/wick`, `/usr/local/bin`, `/usr/lib/wick` |
| 5xx answers | **0** |
| Code read | `steady.rs` (the end-after-answer path), `guard.rs` (`Slots::keeping_free`, `take`), `config.rs` (the three new parameters), `pages.rs` (`prefs`); README's tuning table, install and token sections |

## The check-again table

| id | verdict | evidence, in one line |
|---|---|---|
| BB-13 | fixed | 8 × `POST /login`, chunked, `fffffff\r\n` and nothing more: each `408` at 5.0 s with `connection: close`, closed at 7.0 s. wickd held 0 established connections; 127.0.0.1 and [::1] answered 41/41 over 626 s at `most_connections` 8, and 41/41 at the default. The 1-byte-a-second trickle, the 1-byte chunks, `Content-Length: 50` with 2 sent, `Expect: 100-continue` never continued (`100` then `408`), the pipelined second request, `/mcp` and `/api/` with and without a token, and TLS with 2 workers: all closed by 7 s. 368 method × path × login shapes: 0 still open at 15 s |
| BB-14 | fixed (its own case) | `most_connections` 8; 8 never-reading clients from 127.0.0.1 that reopen when cut (313 opened in 150 s): `GET /login` from [::1] answered **30/30** (round 5: 2/13). 8 reopening chunked senders: [::1] answered 13/13. Whether an address that holds one connection can starve one that holds none: **could not check** (below) |
| BB-15 (and BB-L4's rest) | fixed in part | 413 is a page at `/c/…`, `{"error"}` at `/api/`, JSON-RPC at `/mcp`; 414 and 431 likewise; the foreign Origin → 403 page; `/backups/nope` → 404 page; the import over 1 MiB → 413 naming 1,048,576. Left: an address of 65,536 bytes or more → `400`, empty; `/skins/nope.css` → `404 text/plain`; and the new ones in **BB-21** |
| K-37 (`/prefs` part) | fixed | `layout=nope` → `400` "There is no layout called nope. The layouts are: tabs, sidebar, simple."; `theme=neon` → `400` "…auto, light or dark."; no cookie set; `<b>x</b>` escaped; `layout=tabs` → `303` with `wick_layout=tabs` |
| K-27 | fixed | import of 1,048,576 bytes (form 1,048,888) → `200`, "1717 settings from the backup file.", by length and chunked; 1,048,577 → `413` "That is 1048577 bytes; a DD-WRT settings file is at most 1048576."; 1 MiB at `/c/system`, `/mcp`, `/api/jobs/system`, `/backups` and `/login` → `413` naming `request_limit_kib`; 1 MiB import with no login → 401, foreign Origin → 403 |
| K-1 | fixed | a token made with `wickd token --people`: `/api/jobs/devices` and `usage` → `200`, MCP `look` → the rows. The `read`, `plan` and `apply` tokens without it → `403` "That page shows who is at home …" and `isError`, each journaled "refused: the owner has not let this token see who is at home" |

## New tickets

| id | severity | kind | title |
|---|---|---|---|
| BB-20 | Low | bug | `connections_kept_free` at or above `most_connections` less one is taken without a word, and then every address gets one connection only |
| BB-21 | Low | bug | (rest of BB-15) Some of the web server's own refusals still come empty or as plain text; with a token, a malformed chunk gets no answer at all |
| BB-22 | Low | bug | A wrong-type value in `wickd.json`'s `tuning` is refused without naming its key |

---

### BB-20 · Low · `connections_kept_free` at or above `most_connections` less one is taken without a word, and then every address gets one connection only
- **Kind:** bug
- **Where:** `wickd.json` `tuning` checks; `guard.rs` `Slots::keeping_free` (`most - free`, at least 1)
- **Seen:** `{"most_connections": 8, "connections_kept_free": 8}` (also 7 and 64) starts with no warning in its output or journal. With no one else connected, one keep-alive connection from 127.0.0.1 gets `GET /login` → `200`. Then each of 5 more connections from the same address for `GET /style.css` → closed with no answer, or reset. With `connections_kept_free` 4 the same 5 → `200 OK` each.
- **Expected:** each value is in its stated range (1 to 64; 8 to 4096), but together they leave no places for an address that already holds one. A browser opens several connections for a page and its stylesheet. Either the pair is refused with a sentence ("must be less than Most connections at once"), or it is said at start.
- **To see it:** 1. set the `tuning` above. 2. Open one connection and leave it open. 3. Open a second connection from the same address: it is closed at once.
- **Smallest fix:** refuse `connections_kept_free` ≥ `most_connections` (or ≥ `most_connections` less one) when `wickd.json` is read, saying both names.
- **Checks when fixed:** a config test: that pair gives an error naming both settings.

### BB-21 · Low · (rest of BB-15) Some of the web server's own refusals still come empty or as plain text; with a token, a malformed chunk gets no answer at all
- **Kind:** bug
- **Where:** the web server layer (actix's parser, before wickd's refusal writer); the skins route
- **Seen:** (1) `POST /mcp` or `/api/jobs/system` with a valid token, `Transfer-Encoding: chunked` and the chunk `zz\r\n` (also `-1\r\n`, `5\r\nabcdeXX`) → **no answer**, the connection is just closed. The same chunk with a cookie at `/c/system` → `400` with a page; with no token → `401` JSON. (2) `?v=` of 65,536 or 70,000 bytes → `400`, empty, no Content-Type, at `/c/`, `/api/`, `/mcp` (20,000 → `414` in the asker's shape). (3) 200,000 bytes → `431` status line, then reset, no body. (4) two `Content-Length` headers, a request line `GARBAGE`, `HTTP/2.0`, no `Host` → `400`, empty. (5) `/skins/nope.css` → `404 text/plain` "There is no such skin." (6) `GET /mcp` → `405`, empty (the MCP transport allows 405 here; a JSON-RPC body would still help an agent).
- **Expected:** A174 and BB-L4: a refusal comes as a page for a person, JSON under `/api/`, and JSON-RPC at `/mcp`, and is never silent. RFC 9112 §7.1 and §6.3: a malformed chunked body is a 400 the server should send before it closes.
- **To see it:** the requests above with a raw socket, reading the status line, `Content-Type` and body.
- **Smallest fix:** answer (1) through the same path as the cookie case, since the token route drops it before any answer is written. Lower actix's own request-head and URI limits below wickd's so wickd answers (2) and (3). Give the skins 404 the refusal writer.
- **Checks when fixed:** one test over these shapes: none is empty, none is silent, each has its asker's Content-Type.

### BB-22 · Low · A wrong-type value in `wickd.json`'s `tuning` is refused without naming its key
- **Kind:** bug
- **Where:** `wickd.json` reading (`config.rs`)
- **Seen:** `"connections_kept_free": "4"` → `wickd: …/wickd.json: invalid type: string "4", expected i64 at line 1 column 1356.`; the same for `4.5`, `null`, `true`, `[]` and 2^63, on all three new keys. A value of the right type out of range gets the good sentence: "Connections kept for newcomers must be from 1 to 64 connections; it is 65."
- **Expected:** the error names the setting (its key and label) and what it takes, as the range check does. The owner edits this file by hand, and `wickd.json` written by wickd is one line, so "column 1356" does not help.
- **To see it:** put `"tuning": {"survey_kept_minutes": "5"}` in a test `wickd.json` and start wickd.
- **Smallest fix:** read `tuning` as JSON values first, then check each by its `Parameter`: "Show the last survey for (survey_kept_minutes) must be a whole number from 0 to 30 minutes; it is the text "5"."
- **Checks when fixed:** a config test with a string, a float, null and a bool for one key: each error names the key.

---

## New doors that held

- `wickd uninstall` (alone, with `--erase`, `--erase --erase`) → "works only on a Linux machine that runs systemd … nothing was changed", exit 1. `uninstall uninstall`, `--first-guard-on`, `--bogus`, `extra`, `--`, `""`, `--help`, `-h`, `--settings`, `--erase=yes`, `--erase` with a newline, and 300 `A` → `I do not know "…" for wickd uninstall`, exit 1.
- `wickd install --first-guard-on`, `--first-guard-off`, each twice, and the old `--first-guard-anyway` → the same one sentence, exit 1. On and off together, in either order (old word too) → "takes --first-guard-on or --first-guard-off, not both." `=yes`, `--first-guard`, `--first-guard-ON`, `--erase`, `extra`, `--`, `""` → "I do not know". Nothing was written anywhere.
- `connections_kept_free`, `answers_kept_most_kib`, `survey_kept_minutes`: each end of each range is taken (the server went on to listen). One past each end, -1 and 10^12 are refused with the parameter's label and range. A key with a trailing space → "There is no parameter called …". At 64 KiB with survey 0, and at 65,536 KiB with survey 30: 99 pages, 87 people looks, all 200, RSS 34 MB.
- `most_sessions` 1: a second login → `303` (the older one gives way). `mcp_calls_per_minute` 1: `429` JSON-RPC with a sentence.

## Known items seen again (not filed)

- known: **OW-23** (what an agent may see). New: a `read` token without "who is at home" still gets the System page's log rows, among them `hostapd … AP-STA-CONNECTED 02:00:00:00:00:0d` (a device's MAC joining the Wi-Fi), at `/api/jobs/system` and MCP `look system`. That is the owner's question (a): the system log, count only.
- known: **BB-7** (refusing chunked bodies with 411). Now that BB-13 is mended, it is only about the 5-s wait.
- known: **BB-16 to BB-19**: not part of this look; not checked again.

## Could not check

- **BB-14's second question**: whether an address that holds one connection can still starve an address that holds none. It needs three addresses wickd accepts, and this Mac gives two: 127.0.0.1 and ::1. `fe80::1%lo0` connects, but wickd closes it at once as a peer it does not take. By the rule as written ("an address that already holds one gets no more there", and any address that holds none may take a kept place), `connections_kept_free` addresses holding one connection each fill the reserve. At the defaults, keeping a fresh address out then takes 36 addresses where it took 32 before. Worth a gate test with a fourth address, or a check on the board.
- What `answers_kept_most_kib` and `survey_kept_minutes` change: the simulated machine answers small and never forgets a survey, so the ends were only shown to be taken and harmless.
- A 503 for an answer over `answer_time_seconds` (at least 30 s; the simulated machine answers at once), and a 500 (no panic found).
- `wickd install` / `uninstall` on Linux, and `--apply` anywhere.

## The list to 9.5

1. **BB-21**: no silent close for a malformed chunk with a token; wickd's own shape for actix's 400 and 431, and for the skins 404.
2. **BB-20** and **BB-22**: refuse the impossible pair; name the key in a type error.
3. A gate test that holds `most_connections` with each slow shape (never-reading, reopening, unfinished chunked) from more than one address. That would also answer BB-14's second question. Then BB-16 to BB-19 and BB-7 (the owner's).
