# Builder record: b5-health (the health lane, second round)

Lane: the devices job and the health checks job. Branch `dev/b5-health`, from `dev/firmware` at
`3270f8a`; `dev/firmware` merged once, at `66a000e`. Port 8279, simulated machine only, settings
under `scratchpad/board/health2/`; every server started was stopped by its PID. The first round's
record is `b2-health.md`.

## Tickets

| id | state | the test | commit | what changed, in one line |
|---|---|---|---|---|
| UI-17, F-82 | fixed (the door's last step waits for steady, below) | `devices::tests::each_device_offers_to_skip_the_ad_block_and_a_door_with_its_line_written_in`, `devices::tests::every_line_a_device_suggests_is_one_the_other_page_reads` | `815b22a`, `8ffe53b` | a device's row offers **Skip ad block** (its MAC into the Blocklist's "Devices that skip the blocklist") and, with an IPv4 address, **Open a door** (`<name> tcp ? <address>` into Door forwarding's doors) |
| K-66 (health checks' half) | fixed | `health_checks::tests::a_form_sent_back_unchanged_before_anything_was_armed_plans_nothing` | `f7264db` | unchanged settings that arm no check, with no armed list on the machine, plan nothing; the plan page says "Nothing on the machine needs to change" |
| F-53 | fixed | `native::tests::a_web_check_over_https_asks_curl_at_the_named_address_and_reads_status_and_time`, `…_trusts_the_systems_certificates_and_sends_nothing_of_the_owners`, `…::on_the_showcase_an_https_check_is_answered` | `8364ddc` | `<name> https <address>:<port> <host> [<path>] [expect <status>]`, asked of curl pinned to the line's address, judged by A166 |

How each was seen failing: UI-17's two tests found no "Skip ad block" button and no list to
check; K-66's test got `["Arm 0 health check(s) for wickd's health tick"]`; F-53's tests could not
read an `https` line ("is not a kind of test"), and on the lab server an armed HTTPS check said
"The simulated board has no recording of `curl …`" before the showcase's answer was added.

## UI-17 with F-82: how one page links to another, and the two links

The way already there is the suggested line: `Action::Suggest { job, key, line }` draws a link
`/c/<job>?add=<list>&line=<line>`, and the server (`pages::suggested`) adds the line to that list
in the other job's form, with a card that says so. Nothing is planned until the owner sends the
form, so the other job plans the change as always and this job reads none of its settings (A23,
A33). Pause and Fixed address work this way; the two new buttons do too.

The door's outside number is `?`: which door to open is the owner's choice, and a guessed number
would open a door if the form were sent unchanged. The door page refuses it at that cell
(`Row 1, outside door (or range): "?" is not a door number from 1 to 65535.`).

**Steps** (from the Devices page on; a page opened, a value typed or copied, a button pressed;
walked on the lab server at `3270f8a` and after `815b22a`):

| Task | Before | After |
|---|---|---|
| Let this device skip ad block | 8: open Devices, copy its MAC, open Blocklist, paste it into "Devices that skip the blocklist", type the name server (first time only), Check, Apply, Keep | 6: open Devices, **Skip ad block**, type the name server (first time only), Check, Apply, Keep |
| Open a door to this device | 10: open Devices, copy its address, open Door forwarding, type a name, choose tcp or udp, type the outside door, paste the address, Check, Apply, Keep | 6: open Devices, **Open a door**, type the outside door, Check, Apply, Keep |

Nothing is typed from the device any more (17 characters of MAC, or the address). Skip ad block
was walked to the end (kept: `02:00:00:00:00:0d` in the list). **The door was not:** at Check,
a browser's form is refused, "Doors was changed two ways at once, in its rows and in its typed
lines". Needs from others, 1, says why and the change. Until then the after count for the door
is 6 only once steady's mend is in.

## K-66: what changed

Same shape as name lookup's half (`b5-machine.md`, `f232fed`): the native way's plan returns
empty when the settings are the ones held, they arm no check, and no armed list is on the machine
(`native::nothing_asked`). I added "they arm no check": settings with checks whose list is gone
from the machine are armed again, unchanged or not, since that list is what the tick reads.

## F-53: the web check today, A166, and the HTTPS check

**Today.** A plain web check is wickd's own probe (`probe.rs`): one `GET <path> HTTP/1.1` to the
line's address with its `Host`, reading only the status line, one deadline for the whole test.
**A166** (from the first round's P-3): it passes on 2xx, or on exactly the status its line names
(`expect 204`); a redirect passes only when named. The build has no TLS library, so HTTPS was
not tested.

**The HTTPS check** asks curl (the board has it; the uplink's internet test and the blocklist use
it), with the same rule: `curl --disable --silent --show-error --globoff --output /dev/null
--user-agent wick-router-health-check --write-out '%{http_code} %{time_total}' --proto =https
--max-time <s> --resolve <host>:<port>:<address> https://<host>:<port><path>`. Each switch is in
curl(1), https://curl.se/docs/manpage.html:

- It trusts **the system's certificates**: curl verifies the chain and the name by default
  (`-k, --insecure` is never given, nor `--cacert`/`--capath`); **the host the line names**: the
  certificate's name, the SNI and the `Host`; **the address the line names**: `--resolve`
  ("Provide a custom address for a specific host and port pair"), so no lookup moves the test;
  **the time limit**: `-m, --max-time`, "Wait for an answer".
- It never sends or reads: a curlrc (`-q, --disable`, first); a cookie (`-b`), password (`-u`,
  `-n`), header (`-H`) or body (`-d`); anything in the clear (`--proto =https`); a redirect's
  target (no `-L`); a second URL from globbing (`-g, --globoff`). curl runs with an empty
  environment (`linux.rs` `env_clear`), so no proxy variable reaches it.

A test lists every switch it must never carry. The answer's seconds become milliseconds, so
latency, p99 and jitter work as for every check. Unlike the probe, curl reads the whole page
(within the limit); the chapter says to point it at a small page.

## Decisions to propose

- **P-1** (UI-17, F-82): a row of the Devices page starts another job's change only by a
  suggested line; a value only the owner can choose (a door's number) is written as `?`, which
  that job refuses until replaced. wick never fills it by guess.
- **P-2** (K-66): a way plans nothing for a form sent back unchanged when nothing of its own is on
  the machine and the settings ask for nothing there; settings that ask for something still
  plan it.
- **P-3** (F-53, amends A166): an HTTPS check passes by A166's rule and only over a certificate
  the system's certificates vouch for, for the line's host; the address is pinned with
  `--resolve`; curl reads no curlrc and sends no cookie, password, header or body.

## Glossary rows added

**HTTPS check** (HTTPS probe, TLS certificate verification, RFC 8446, RFC 6125).

## Needs from others

1. **steady** (`server/src/pages.rs` `rows_to_lines`) **and look** (`server/src/html/rows.rs`
   `draw`): a page opened with a suggested line, on a list drawn as rows, refuses any edit of a
   row. The suggestion is in both the rows and the "Type the lines instead" box; the owner edits a
   row; `rows_to_lines` compares each against the *stored* value (`current`), finds both changed
   and different, and `Changes::check` refuses them (BB-L8). Seen: Door forwarding with `?`
   replaced by 9100 in its cell; Address pool after Fixed address with one row's address edited.
   It bites Pause and Fixed address too, whenever the owner changes the suggested row.
   Change: rows.rs writes beside the box `<input type="hidden" name="{name}.drawn"
   value="{the box's text, escaped}">`; `rows_to_lines` takes a typed `<key>.drawn` out of `typed`
   (before `row_part`, which would pass it on as an unknown setting) and uses it, tidied, as
   `current` for that list when present. The box then counts as changed only when the owner
   changed it on this page. Test: open `/c/door-forwarding?add=doors&line=tv%20tcp%20%3F%2010.77.0.150`,
   send the form with `doors.0.2=9100` and everything else as drawn: a plan, not a refusal.
2. **look** (the device table at 390 px): the row's buttons are now five; UI-17 saw the table at
   1,135 px in a 360 px box. Narrow screens may want the actions under the name (swarm-ux item 11).
3. **Lessons** (`docs/learn/`): none changed by these pages; no lab step quotes the device row's
   buttons or the health checks' kinds.

## Seen for other lanes or the architect

- `probe.rs` knocks without a TLS library; with A144 (C libraries the board has), a native HTTPS
  probe could link the board's TLS library in `wick-sys`, with one deadline like the others and
  no whole-page read. Measured gain first, as A144 asks.
- The HTTPS check is not bound to an interface (neither are the probes); curl's `--interface`
  could bind it, as the uplink's internet test does, when the load balancer wants an HTTPS test
  per uplink.
- The Blocklist's "Skip ad block" still needs "Name server for those devices" on first use; one
  link carries one line. A suggestion that carries two values would need `Action::Suggest` to
  take more than one (core).

## The gate

`scripts/check.sh` exit 0 at `91cb249`, the last code commit (the merge of `dev/firmware` at
`66a000e`): fmt, clippy `-D warnings`, 2,208 tests passed, 0 failed (1 ignored), the structure
test and the course's lab steps among them; no `KNOWN` row moved. The concept index made again
after the merge: no change. Board binary (aarch64 musl, release, the gate's own flags): **8,549,416
bytes before** (`dev/firmware` at `66a000e`, built from an export in the scratch folder),
**8,557,344 after** (+7,928). Budget 12,000,000, aim 10,000,000.
