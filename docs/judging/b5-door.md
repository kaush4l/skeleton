# Board round 5: the door builder's record (second round)

Lane: who may come in (sessions), the agents' door (MCP and the API), and the journal. Branch
`dev/b5-door`, from `dev/firmware` `ac55108`, with `dev/firmware` `e86d931` merged before the
gate. Port 8272, scratch folder `scratchpad/board/door2/`. The first round's record is
`b1-door.md`.

| id | state | the test's name | commit | what changed, in one line |
|---|---|---|---|---|
| ARCH-23 | fixed | `guard::a_login_is_good_only_from_the_place_it_was_made`; `handler_tests::a_session_cookie_from_another_address_is_told_to_log_in_again_and_journaled_once` | `f4d7cee` | A session is good only from the place its login came from (`guard::place`); from elsewhere a 403 page says why with a "Log in" link, `/login` always shows the form (no loop), one door line a session, the owner's session goes on |
| RUN-13 | fixed (the planner's first way) | `journal::with_the_journal_full_of_an_agents_proposals_an_outage_line_is_still_written`; `journal::the_talk_share_is_shown_among_the_journals_lines_by_their_time` | `dc34361` | While the journal is full, talk goes to a share of its own (`journal.log.talk`, two halves of `journal_most_kib`, the newest kept); door lines and changes keep their reserve; bounded at twice the files plus one file of talk |
| BB-18 | fixed | `mcp::an_agents_call_is_held_to_its_schema_and_every_refusal_says_why` | `3d8d3ab` | `true`/`false` is answered with what the field takes: "on" or "off" for a toggle, text, the number's range, a choice's values |
| K-45 | fixed | (a comment) | `6db46a3` | `helper.rs`: a refusal's `-` is a door line written into half the reserve, not dropped |
| K-35 | not done | | | Needs a look at the first byte before TLS; `HttpServer` has no hook for it (see below) |
| F-65 | not done | | | Waits for the owner (P-3); the design is in `docs/manual/admin-access.md`, "More than one admin" |

How each was seen failing: ARCH-23 the same cookie from `10.0.0.9` was let in (200, expected 403);
RUN-13 after 30,000 proposals the outage line was not among the newest lines (the last line was
"the journal is full … are not written"); BB-18 `hostname: send "on" or "off" as text` for a host
name. K-45 is a comment.

## ARCH-23: what "the same address" means

`guard::place(address)`: an IPv4 address is itself (an IPv4 address carried in IPv6 counts as
it); an IPv6 address counts by its /64, because a phone makes new privacy addresses inside its
/64 through the day (RFC 8981) and must not be logged out for that; every loopback address is
one place (127.0.0.1 and ::1 are one machine). It is the same key the limits already use
(`source_key`), plus loopback. Why not stricter: a /128 would log a phone out several times a
day. Why not looser: a hosted service on the router answers from loopback or a room's address,
never from the owner's /64 or IPv4 address, so it cannot replay the cookie.

- **Many devices behind one address** (a relay, a mesh node that translates): they are one
  place; there the cookie alone tells them apart, as before. Nothing is lost.
- **The owner's own move** (to another network, or between IPv4 and IPv6): the request is
  refused with the page below; the owner logs in again and gets a new session there. The first
  session is not ended (a stranger replaying a cookie must not be able to log the owner out)
  and its idle time is not renewed from elsewhere, so it ends by itself.
- **What a refused session sees**: for a page, `403` with the page "Log in again": "This login
  was made from another address, and a login is good only from the address it was made from.
  Log in again from here." and a "Log in" button to `/login?next=<the page>`. `/login` itself
  always shows the form to a refused cookie, so the browser never goes round in a loop. A form
  post gets the same 403 page; `/api/` falls back to the token check as if no cookie came.
- **The journal**: one door line a session, the first time ("a login made from A was sent from
  B: refused, …"), written off the web server's thread.
- **The list** of logins (Admin access) still shows the address each came from.

### My lines in `server/src/guard.rs` (at `f4d7cee`, before the merge)

All for ARCH-23. The session's code: `Session` (`:392-404`, the comment on `source` and
`told_elsewhere`), `Cookie`, `ELSEWHERE_SAYS`, `place`, `elsewhere_page` (`:406-452`),
`owner_from_cookie` and `refuse_elsewhere` (`:800-824`), `start_session`'s insert (`:1023`), the
test `a_login_is_good_only_from_the_place_it_was_made` (`:1736-1770`). Outside it, where the
session's answer has to go: the module header's "Logins" sentence (`:28-30`); `Refusal::Elsewhere`
and its three match arms (`:238-241`, `:250`, `:263`, `:277-280`); in `admit`, the cookie read
once and its three uses (`:768-772`, `:784-794`); in `gate`, the one journal line (`:1247-1252`).
Nothing else in the file moved.

After steady's ARCH-13 (`454ab73`) moved the middleware and the answers out of `guard.rs`, the
merge carried my lines there: the "Log in again" page (`elsewhere_page`) and the `Elsewhere`
arm of `answer` are in `server/src/refused.rs`; the one journal line is in `server/src/gate.rs`
(`gate`, through `Guard::tell`, on a blocking thread). In `guard.rs` remain the session's code,
`Refusal::Elsewhere` with its two arms (`status`, `response`), `ELSEWHERE_SAYS`, and `admit`'s
cookie lines. The circle of modules stays at 5. Steady's part 2 (ST-4's function at the end, `Wick`'s path) does
not meet these lines.

## RUN-13: the talk share

The planner's first way, in `journal.rs` only. Why a file of its own and not a share of the
same files: only the oldest file may go (the chain runs on across files), and a single door line
in it keeps it for 30 days, so any share inside the same files can be stuck again by one login.
The talk file holds only talk, so its oldest half may always go. Its lines are not chained
(talk records no change to prove); `Journal::recent` shows them among the journal's own lines by
time (in one second the journal's own come first); the chain's head on restart is read from the
journal's own file only. A full journal still never drops a change, and wrong passwords keep
their half reserve, which talk no longer touches. Bound: `(kept + 1) x 2 x most` plus `most`.
The soak's own check ("a drop line at minute 30 is in `journal.log`") now reads "in
`journal.log.talk`, and on the Journal page": a drop line in the chained file is the second way,
steady's (needs, 1). `reset.rs` erases the new files already (`journal.log` prefix).

## K-35: why it is not done

Plain HTTP on the TLS port needs the first byte looked at before TLS starts (`0x16` is a TLS
handshake; anything else gets a short `HTTP/1.1 400` that names the `https://` address, then
close). actix-web's `HttpServer::listen_rustls_0_23` takes the listener and does the TLS accept
itself; there is no hook before it, and `on_connect` runs after. The fix is to build the listener
in `main.rs::web_server` from `actix-server` with a peeking service ahead of
`actix_tls::accept::rustls_0_23::Acceptor` and `actix_http::HttpService`, carrying every limit
`HttpServer` sets today (workers, most connections, timeouts, keep-alive, stop wait,
`on_connect`). That is `main.rs` (not mine) and the web stability promise (A147): it should be a
ticket of its own with a soak, not a Low's side effect.

## Decisions to propose

- **P-1 (a login's place; ARCH-23, closes P-42's second half).** A session is good only from the
  place it was made: the same IPv4 address, the same IPv6 /64, loopback as one. From elsewhere it
  is refused with a page that says why, never ended; one door line a session.
- **P-2 (the talk share; RUN-13, extends b1-door P-1).** While the journal is full, talk goes to
  `journal.log.talk`, two halves of `journal_most_kib`, newest kept, unchained, shown among the
  journal's lines by time. Door lines and changes keep the whole reserve.
- **P-3 (F-65 waits for the owner).** More admins and a look-only account stay designed, not
  built, until the owner asks: a second full owner is a second password to steal. When asked:
  `users` in `wickd.json` with `owner` or `viewer`, one session each, a name on every journal
  line, the last owner never removable.

## Glossary rows added

None. ("talk share" is said in the journal's header and the manual; ask the docs lane if it
needs a row.)

## Needs from others (exact changes)

1. **steady** (`server/src/health.rs`, the test `every_line_the_health_tick_writes_is_talk`):
   its assertion message "with the journal full of talk, a health line is counted, not written"
   is no longer what happens; it passes because `files()` lists the chained files only. Change
   the message to "a health line goes to the talk share, not into the chained files" and add
   `assert!(std::fs::read_to_string(folder.join("journal.log.talk")).unwrap_or_default().contains("health check internet"));`.
   And RUN-13's second way, if the owner wants drops in the chained file: the drop's two lines
   as door lines (`note_as(Kind::Door, …)`).
2. **steady** (`server/src/pages.rs`, `login_page`): optional, a note on the login form when the
   guard sends `?elsewhere=1`; today the guard's own page says why, so nothing is missing.
3. **lead or steady** (`server/src/main.rs`, `web_server`): K-35 as above, as its own ticket.

## Seen for the architect

- `Refusal` now has four shapes; a refusal that carries an address could be the start of one
  `Refusal` per reason with its own words, instead of `&'static str`s spread over the file.
- `journal.rs` is 1,100 lines with three ideas (the file and its rotation, the kinds and their
  room, the chain walk); the chain walk would stand alone as `journal/chain.rs`.

## The gate

`scripts/check.sh` exit 0 at `f828ca2` (this branch with `dev/firmware` `e86d931` merged): fmt,
clippy `-D warnings`, **2,123 tests** (core 142 and 2 doc-tests, router 1,480 with 1 ignored,
concepts 17, the other router suite 2, server 479), no local paths, no home folder in the binary.
Board binary (aarch64 musl): **8,457,608 bytes** of 12,000,000 (aim 10,000,000); before,
**8,376,192** at `ac55108` (built from an archive of that commit under the scratch folder with
the gate's flags); the difference includes the pages lane merged through `dev/firmware`.
Supply chain: NOT CHECKED (cargo-deny and cargo-audit are not installed).
