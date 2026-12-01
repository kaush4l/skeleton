# Research: black-box testing (swarm, 2026-12-01)

A black-box review of wickd at `af11ea6` by the research partner, judging code quality and
standards from behaviour alone. No source was read: only `README.md`, `wickd --help` and what
the servers answered. One release build; servers on 127.0.0.1 (ports 8314–8319) with
`--machine simulated`; every server stopped by PID afterwards. Generators, raw results
(`fuzz2.jsonl`, `proto.jsonl`, `raw.jsonl`, `crawl.json`, `fields.json`, `tools.json`), the C1
reproduction script and the RSS samples stayed in the reviewer's scratch folder, not in the
repository.

## Verdict: acceptable (not yet strong)

Input handling is near exemplary. Sent:

- 9,919 generated field inputs across all 28 jobs, through both the page and MCP;
- 773 MCP-envelope, URL and random-JSON cases;
- 25 raw-HTTP shapes.

None produced a 5xx, a panic, a hang, an unescaped reflection, or an injected line in a plan.
The page and MCP refuse the same inputs with the same sentence in 5,760 of 5,947 cases. The
HTML limits equal the MCP schema for all 247 fields. The session, CSRF, Origin, Host, cookie and
token checks held against every malformed shape tried.

Two behaviours keep it from "strong":

- **C1:** after a crash or stop in the keep window, the last step of a plan is not undone if
  that step wrote no file, while the journal and every page say it was undone.
- **H1:** the 20 MB idle-RSS budget is broken by normal use, and the memory never comes back.

Fix those two and everything left is Medium or Low.

## Findings

### Critical

**C1. A crash or stop in the keep window leaves the last step applied (when it wrote no file),
and the journal says "undone".**

After Apply, `pending-apply.json` marks the last command-only step `"started": false`, although
the journal already says "ran:" and "applied; waiting for keep". On restart that step's undo is
skipped. 6 of 6 tries:

| Plan | After `kill -9` or `kill -TERM`, then restart |
|---|---|
| system hostname `crashname` | Journal: `undo, because wickd stopped…` then `undone`; no `undo ran: hostnamectl set-hostname wick-board`. |
| system time zone `Europe/Berlin` (step 2) | Only step 1 is undone; `timedatectl set-timezone Etc/UTC` never runs. |
| road-map `10.20.0.0/24 via 10.77.0.5 out br-wick cost 10` | `ip route replace …` stays; `ip route del` never runs. The graceful `kill -TERM` path behaves the same. |
| road-rules `10010 from 10.77.0.50/32 use 100 else block` | Rule `10011 … unreachable` stays, so that device stays cut off. |

Where it breaks: the timed undo of the same plans does journal the undo command; and a step
that saved a file is undone after a crash (time-server `serve on` records `"started":true`,
then `undo ran: remove /etc/chrony/conf.d/wick-serve.conf`). After restart wickd prints
`plan p-… was applied but never kept; it was undone.` and every page says "The machine is back
to how it was before".

### High

**H1. The 20 MB idle-RSS budget breaks under normal use and does not come back.**

- One token-authenticated MCP call (Argon2id, `m=19456` KiB) took RSS from 7.4 MB to 27.0 MB;
  still 27.0 MB after idling.
- The field fuzz: RSS 23 MB, 40 MB when the System form was fuzzed, 42 MB after 20 minutes
  idle.
- The System page with a full journal re-verifies all 20,882 chained lines on every view:
  58–110 ms per view (1.3 ms on a fresh journal); RSS 11 MB to 34.9 MB after 111 views.
- A wrong token costs 0.5 ms and no memory, which is good.

Measured on macOS, whose allocator keeps freed memory; the board's musl allocator returns large
blocks, so the board numbers need their own measurement.

### Medium

**M1. Fields of the way not in use accept anything, silently.** With the uplink on someone
else's Wi-Fi, `propose uplink {"mtu":"-1"}` returns `ready:true`, no problem, no change; so do
`2147483648`, `NaN`, `1.5` and `5;id`. The page answers "No setting on this page changes value
… Applying only saves these settings." Same for `vlan_id`, `cable_mac`, the `pppoe_*` fields
(including NUL, `a\nWKINJ=1` and 60,000 characters) and the tunnel's `wg_port` (`0`, `65536`),
`wg_table`, `wg_address`, `wg_peers`: 554 cases. When the field is in use, the same `-1` is
refused, so the same mistake gets different answers.

**M2. A hidden 16 KiB cap per value makes advertised limits unreachable.** Any value over
16,384 bytes gets "<Label> is far too long." With `most_local_names` at 4096 (schema says
`max_lines: 4096`), 840 names pass but 900 (17,465 bytes) fail. Unreachable:
`most_fixed_addresses` 4096, `most_peers` 1024, `most_roads` 1024, `most_list_addresses`
150000, and `backup.pasted` 50,000 lines (which also hits the 64 KiB request limit, 413). The
cap has no name and no parameter, against the rule that every tunable is a named parameter.

**M3. MCP cuts problem sentences at 300 characters, mid-word, with no ellipsis.** Example
ending: "…take that network out of shared mode first: the Home ne". The page shows the full
sentence, and the cut part is the instruction an agent needs. Five messages across tunnel
`ts_offer`, address-sharing, door-forwarding and address-pool.

**M4. A stale "change undone" banner stays on every page.** "Your change to System was undone
at 15:34:37Z … Try again on System" stayed after three later System changes were kept, even on
the page that says "Kept." A second Keep press shows it next to "There is no change waiting to
be kept", which reads as if the change was lost.

**M5. A read-only agent can stop wrong passwords from being journaled.** With
`journal_most_kib: 64` and `journal_files_kept: 1` (both in range): a read token made 1,200
`look` calls, then 3 wrong passwords and a lockout; the journal held 1 password line before and
1 after, last line "the journal is full … lines that record no change are not written until
its oldest file may be removed". At defaults this takes about 6 hours of `look` calls at 60 a
minute, and lasts for `journal_keep_days` (30 days).

### Low

- **L1. Invisible characters are echoed two ways.** The page echoes U+202E, U+200B and BOM raw,
  with no bidi isolation; MCP strips them, then says `"abc" is not a host name`, which is wrong
  about `abc` (the 187 page/MCP differences). SSIDs are silently written as `ssid=abc`.
- **L2. Wrong JSON types are coerced instead of refused** (94 cases): `{"hostname": true}`
  plans "on", `{"log_server": true}` plans "on:514", 2^64 is echoed as
  `1.8446744073709552e+19`, while integral `100.0` and `1e2` are refused as "not a whole
  number".
- **L3. The schema promises more than is enforced.** `pattern`, `maxLength` and
  `maxProperties` (65 keys) are not checked; no `outputSchema` although `structuredContent` is
  returned.
- **L4. Errors come in five shapes.** 404 as an HTML page, an empty body, JSON, or the
  framework's own text (`can not parse "abc" to a u64` on `/old/tabs/abc`); 403 plain text for
  a foreign Origin but a full page for a bad CSRF token; MCP 429 plain text with no
  `Retry-After` and no JSON-RPC body; unknown method HTTP 404 but unknown tool HTTP 200;
  `refused` (a string) next to `problems` (a list).
- **L5. Field names mean different things.** `problems[].setting` holds the key,
  `what_changes.settings[].setting` the label; kinds, levels and impact use Rust enum names
  (`"Number"`, `"High"`).
- **L6. Units are glued on mechanically:** "from 1 to 32765 priority", "from 100 to 240 table
  number", "0 to 65535 UDP port".
- **L7. Some reasons mislead.** A plan dropped because another was applied says "it was
  applied, replaced by a newer change, or is too old"; a wrong CSRF token says "missing its
  security token"; `"hello"`, `42` or `null` as the body get "batches are not supported"; an id
  of 10^30 gets "must be a string or a whole number".
- **L8. The textarea silently beats the rows** on list forms when both differ from the saved
  value. `tA` is lowercased in fixed names, while access-rules keep case.
- **L9.** 6,816 journal lines end "refused: " with no reason.
- **L10. Smaller items.** The empty-hostname plan shows "wick-board -> (empty)" although the
  help says empty keeps the name; a declared Content-Length of 10 MB with no body waits about
  7 s for a 408 instead of an immediate 413; bogus layout or theme values are ignored without a
  word; N identical lines give N identical problems; Apply answers the POST directly (no
  redirect), so a refresh re-posts.

## What held up

- **No server errors.** Across every surface and race: 0 5xx, panics or hangs. MCP propose:
  median 1.8 ms, p99 50 ms. Form post: median 2.9 ms, p99 114 ms.
- **Escaping.** The marker `"'><wk1>` never came back unescaped, in 0 of 7,449 page and plan
  responses.
- **No injection reached a plan.** LF, CR, CRLF, `;`, `$()`, backticks, `--flag`, `../`, `%00`
  and NUL were refused or written as plain data. Names differing only by `-` and `_` are caught.
- **MCP envelope.** Every missing or mismatched header names itself and the value it must have.
  Bad JSON, 20,000-deep nesting, lone surrogates and batches get clear errors.
- **HTTP hardening.** Wrong Host 421; oversized headers 431; CL+TE together 400; 413 at once up
  to 20 MiB with no RSS change; slow headers cut at 3 s.
- **Auth.** All 14 tampered session-cookie shapes and 10 malformed `Authorization` shapes
  refused; cross-session CSRF refused; token scopes exact; 16 open-redirect shapes on `/prefs`
  refused; sign-out-everywhere works.
- **Lifecycle (C1 aside).** Keep/Undo raced over 15 rounds: exactly one winner each time. 40
  concurrent applies: one ran, the rest got "Another change is still in flight." Agents cannot
  keep or undo the owner's change; high-impact agent plans wait for the owner's approval.
- **Many settings.** With 840 local names the page renders in 32 ms.

## Fields tested (every input through MCP `propose` and through the page form)

| Kind | Fields | Cases | MCP problem | MCP type error | MCP planned | Form refused | Form planned | 413 | 5xx | Unescaped | Injected |
|---|---|---|---|---|---|---|---|---|---|---|---|
| Number | 84 | 3,360 | 2,655 | 252 | 453 | 2,103 | 417 | 0 | 0 | 0 | 0 |
| Text | 42 | 1,974 | 1,447 | 126 | 401 | 1,243 | 311 | 0 | 0 | 0 | 0 |
| Secret | 8 | 376 | 223 | 24 | 129 | 192 | 104 | 0 | 0 | 0 | 0 |
| Lines | 36 | 2,452 | 2,079 | 108 | 263 | 1,836 | 254 | 4 | 0 | 0 | 0 |
| Choice | 24 | 538 | 367 | 72 | 99 | 200 | 98 | 0 | 0 | 0 | 0 |
| Toggle | 53 | 1,219 | 852 | 159 | 208 | 373 | 316 | 0 | 0 | 0 | 0 |
| **Total** | **247** | **9,919** | **7,623** | **741** | **1,553** | **5,947** | **1,500** | **4** | **0** | **0** | **0** |

Other surfaces: 81 MCP envelope cases and 600 random-JSON calls; 62 URLs and 25 raw HTTP
shapes; 17 `back=` values on `/prefs`; 14 session-cookie and 10 `Authorization` shapes; 18
admin-form cases (token and password); 14 form-encoding shapes; 11 CLI argument cases.

## Reproduce (outside the repository)

Start a simulated server (`wickd.json` must be `chmod 600`), then run the generators against
it with `python3 -I`: `crawl.py`, `fuzz.py`, `fuzz_proto.py`, and for the lifecycle
`life.py basic|concurrent|keepundo` against a server with `"mode":"apply"` and
`"without_wicks_firewall":true`.

- M3: MCP `propose` with `{"job":"tunnel","changes":{"ts_offer":"10.77.0.0/24"}}`.
- M1: MCP `propose` with `{"job":"uplink","changes":{"mtu":"-1"}}` returns `ready:true`.

## Resource behaviour

| Time in the field fuzz | RSS |
|---|---|
| Start | 9 MiB |
| 87 s | 23 MiB |
| 97 s (System form) | 40 MiB |
| After 20 min idle | 42 MiB |

Fresh servers idle at 7–13 MB. Growth that never came back: the first token call or login
(+20 MB, Argon2id); System page views on a full journal (+6 to +24 MB). Bounded: the `/graphs`
buffer (60 readings), huge and truncated bodies, journal size (rotation works). The System page
is the only page whose response time grows with use: 1.3 ms fresh, 110 ms with a full journal.

## What happens next

C1 is fixed on `dev/firmware` (the commit after this report): the undo record now says a step
started before its first command runs. H1's System-page part is RQ-H2 in
`research-quality.md` (the web member); the Argon2id part and M1–M5, L1–L10 go to the fix pass
after the swarm is merged.
