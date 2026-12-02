# Health checks

How do you know the internet is working? You try something, and see whether
it answers. The router does the same, again and again, all day: it knocks on
a few doors and listens for an answer.

- It can **ping** a far computer: "are you there?"
- It can **knock on a door** (open a connection to a port): "is anyone
  home?"
- It can **ask a web page** for its first line: "does the shop open?"
- It can **ask a name server** for a name: "does the phone book answer?"
- It can **ask the router itself** whether one of its own programs is
  running: the Wi-Fi's hostapd, NetworkManager, Tailscale.

One missed answer is no reason to panic: a knock can get lost. So a check is
only called **down** after a few misses in a row (three, unless you change
it), and **up** again after a few good answers in a row (two). That way the
light does not flicker on and off.

This page lists your checks, whether each is up or down, since when, its
last answer and its newest results. Load balancing reads the same results to
stop using an uplink that is down.

## How it really works

- **Probes.** Ping is one ICMP echo request (RFC 792; ICMPv6, RFC 4443). A
  TCP check opens a connection (SYN, SYN/ACK) and closes it: the port is
  open, which does not prove the program behind it is healthy. A web check
  sends `GET <path> HTTP/1.1` and reads only the status line (RFC 9110); it
  passes on a success (2xx), or on exactly the status its line expects
  (`expect 204`). A redirect (3xx) is "go elsewhere", not success (RFC
  9110 section 15.4), and it is what a captive portal answers to every
  plain web request (RFC 8952 section 2), so it is down unless named. The
  uplink job's own internet test is the same rule at its strictest: only
  204 counts. A web check over HTTPS asks curl the same question and passes
  by the same rule; on top, the server must show a certificate for the name
  the line gives that the system's certificates vouch for (TLS, RFC 8446;
  the name's check, RFC 6125), or the check fails and says why. A name check sends one DNS question for an A record
  over UDP (RFC 1035), with a random id, and passes when the reply code is
  NOERROR. A service check asks systemd whether a unit is `active`.
- **Up and down with hysteresis.** The verdict changes only after a run of
  the same result: down after "Down after failures in a row", up after "Up
  after successes in a row" (OpenWrt's mwan3track uses the same idea, with
  `up` and `down` counts; BFD, RFC 5880, is the formal version). The rule is
  core code (`core/src/health.rs`), tested with plain numbers. A new check is
  "unknown" until enough results came in.
- **Timing.** Every check runs every "Test every" seconds and waits "Wait
  for an answer" seconds (mwan3track's defaults are 10 and 4). The tick
  sleeps between rounds; nothing polls.
- **History.** Each check remembers its newest results (a ring of "Results
  remembered per check"), in memory: the page shows them as `+` (passed) and
  `-` (failed), and the share that passed. A restart of wickd starts afresh.
- **Leaving through the right road.** A test from the router follows the
  main routing table unless it is bound to an interface. Ping checks can be
  bound with `via <interface>` (`ping -I`), so "is the hotel uplink working?"
  is asked of that uplink. TCP, web and name checks are not bound: that needs
  a system call (`SO_BINDTODEVICE`) the Rust standard library does not offer
  without `unsafe` code.
- **Third parties.** The places you test learn your router's address and how
  often it knocks. Keep the list short and the interval calm.

## The ways

### Native probes

Trade-off: TCP, HTTP and DNS tests need no helper program and have exact
time limits; they follow the main routing table. HTTPS, ping and service
checks start a small program each time (curl, ping, systemctl): the build
carries no TLS library.

- Needs: `ping` (`apt install iputils-ping`) and `systemctl`
  (`apt install systemd`).
- Reads, for the page: the armed list `/var/lib/wick/health/checks.json` and
  the results file `/var/lib/wick/health/state.json`. Opening the page sends
  no test.
- Asks, from wickd's health tick: `probe tcp <address>:<port>`,
  `probe http <address>:<port> <host> <path>`, `probe dns <server> <name>`
  (done by wickd itself, no program started), `ping -n -c 1 -w <seconds>
  [-I <interface>] -- <address>`, `systemctl show -p ActiveState --value
  <unit>.service`, and for HTTPS `curl --disable --silent --show-error
  --globoff --output /dev/null --user-agent wick-router-health-check
  --write-out '%{http_code} %{time_starttransfer}%{stderr}\nwick-status
  %{http_code} %{time_starttransfer} %{exitcode}\n' --proto =https
  --max-filesize <bytes> --max-time <seconds> --resolve
  <host>:<port>:<address> https://<host>:<port><path>`.
- Changes: the armed list (high impact), and the results file (low impact,
  written by the tick).

## What this page shows

- **Checks now**: for every armed check, its name, what it tests, a badge
  (up, down, unknown), when the verdict last changed (UTC), the last answer
  (the time it took, or what went wrong), and the newest results as `+` and
  `-` with the share that passed. A warning when the settings are not armed
  yet, or differ from what is armed. When the results were written, where
  they were read from, and anything that could not be read.
- **How it has been**: for every check with answer times, the last hour's
  usual answer (p50), the time 1 in 20 answers take or more (p95), the time
  1 in 100 take or more (p99), the slowest, and how many tests got no good
  answer; the share of tests lost lately (over the last "A drop lasts at
  least" minutes); the jitter (how much one answer time differs from the
  one before, on average, over the last hour); and the last day as the p99
  of each minute's answers. In plain words first:
  "usually 12 ms; 1 in 100 takes 380 ms or more". Under it wickd draws
  each check's history (every answer, and each minute's p99 for the day,
  with the p50 and p99 as flat lines) and the uplink's signal and link
  rate. The rules for a slowdown and a speed drop, with your numbers.
- **How up and down are decided**: the rule with your numbers; that these
  checks only watch (recovery actions are not built yet, and a reboot is
  never done because the internet is down); a link to load balancing.

The Status page shows the same monitor from above: a timeline of the last
day's outages, slowdowns and speed drops, each listed in words beside it,
and the auto check's newest findings with a button to run it now.

## The monitor: how it has been, and drops

A number on its own says little: "the internet answered in 12 ms" is good
news until you learn that one answer in a hundred takes two seconds. So
wickd's health tick keeps, in memory, every answer time of every check for
the last hour ("Full detail kept for"), and for the last day ("Day history
covers") one number a minute ("Day history step"): the p99 of that
minute's answers, or a miss when no test in it got one. The p50, p95 and
p99 are read from those with nearest rank (`core::history`, the one
percentile reader in wick). A test with no good answer is counted as
missed, never as zero, and lost tests are judged on their own: a link
that loses one test in four and answers the rest slowly is both lossy and
slow, and neither may hide the other.

From them it notices three kinds of trouble, each with a start and an end:

| Drop | When | Starts | Ends |
|---|---|---|---|
| outage | a check turns down (the up/down rule above) | at the first failed test of the run | at the first passed test of the run that brought it up |
| slowdown (slow or lossy) | for most of the last "A drop lasts at least" minutes, the p99 of each minute's answers is "Slow when answers take" of its usual value or more, and longer by "Slow only if longer by"; or, while the check is up, "Lossy when tests lost" of its tests or more (and at least 2) got no answer in those minutes | at the first slow minute or the first lost test, whichever is earlier | when most of those minutes are not slow and the share lost is under the limit |
| speed drop | for most of those minutes, the uplink's Wi-Fi signal is "Signal drop" weaker than usual, or its link rate is "Link rate drop" of usual or below | at the first such reading | when most readings are back |

"Usual" is the middle (p50) of what was read before those last minutes,
over the day; nothing is judged slow before "Learn what is usual for"
minutes have been read, and a restart of wickd learns again. The link rate
is the speed the two radios agreed (`rx bitrate` of `iw dev <uplink>
link`), never the traffic: a quiet evening is not a drop. The signal and
the rate are the uplink job's own numbers, read every "Read the watched
numbers every" by the same look its page uses, even when no check is
armed; with a cable uplink there is no signal and nothing is judged.

Loss needs no learning: it is measured against your limit, not against
usual, because a healthy link's usual loss is none. It is counted on the
tests the checks send anyway (round-trip loss, RFC 2681 and RFC 7680),
over the full detail kept (all of it, when "Full detail kept for" is
shorter than "A drop lasts at least"), and only on tests after the last
outage ended: a check that is down is an outage, and its failed tests are
not called loss as well. The words of a slowdown say which it is: "25 % of
the tests got no answer (8 of 30, limit 10 %)", "most of the last 5 min, 1
in 100 answers took 400 ms or more; usually 20 ms", or both.

Jitter is read from the answer times already kept, so it costs no test
and no memory (one pass over the hour's readings each time the results
are written):
the mean of how much each answer time differs from the one before, over
neighbouring tests that both got an answer (IP packet delay variation, RFC
3393; RFC 5481 explains why neighbours suit a round trip). A call or a
game feels it more than a slow but steady answer. Delay under load (how
much longer answers take while the uplink is busy, which is what the
shaper is there to keep low) is not measured yet: it needs the uplink's
traffic beside each answer, and it is designed for the monitor's own
module.

Every drop is written in the journal when it starts and when it ends
(`health monitor: slowdown of internet started at ...`). Nothing acts on
it (O19): it is shown, and it starts the auto check.

Memory: each reading is 24 bytes. With the defaults, one check costs
(361 + 1440) x 24 + 7 x 8 = 43,280 bytes when full (an hour every 10 s, a
day by the minute, one minute's answers), the two watched numbers 2 x 1440
x 24 = 69,120 bytes, and the list of the last 100 drops 27,200 bytes: about
0.8 MB (788,800 bytes) for 16 checks. The default budget (2048 KiB) holds
46 checks at the default numbers. Settings that would need more than "History memory
at most" are refused.

## The auto check

One fixed list of read-only checks of the whole router, in this order: the
road out (the default route, and whether another router is in front), the
uplink's router (one ping of the next router), names (does a name turn
into an address), the internet (NetworkManager's connectivity check), the
uplink's signal and link rate (against "Weak signal below" and, inside
wickd, the usual values), addresses handed out (the address pool's own
numbers; a full pool is a problem), the Wi-Fi (is the access point on), and
wickd itself (its memory against "wickd's memory is high above", how long
it has run, and whether the health tick writes its results on time). Most
answers come from the diagnostics job's network doctor, asked the same
way.

- **The monitor** runs it when a drop starts, at most once per "Auto check
  at most once per".
- **You** run it with the button on the Status page.
- **`wickd check`** runs it from a script or a timer: one line per check,
  a word first (`fine`, `look`, `problem`, `unknown`), and the exit status
  0 (nothing wrong found), 1 (a problem found) or 2 (it could not run).
- **An agent** runs it with the MCP tool `check` (read scope).

Inside wickd one check runs at a time, and a check asked for within
`auto_check_spacing_seconds` (60 s; 5 to 3600) of the last one's end, by
any of the first, second or fourth, answers with that one's report: nothing
runs again and no journal line is written. So pressing the button 200 times
runs one check.

It sends one ping to the next router and one name lookup, and changes
nothing. Inside wickd, what it found goes to the journal (one line: the
summary and every finding that is not fine) and to the Status page (the
newest five are kept in memory). `wickd check` prints only: the running
wickd stays the journal's one writer.

### The results file, for other jobs

`/var/lib/wick/health/state.json` is written after every round. Other jobs
read it with a look of their own (load balancing does). Its shape:

```
{
  "format": "wick-health", "version": 1, "updated": "2026-12-01T00:36:08Z",
  "checks": [
    { "name": "uplink-router", "kind": "ping", "target": "192.168.8.1 via wlx020000000a90",
      "via": "wlx020000000a90", "verdict": "up", "since": "2026-12-01T00:35:58Z",
      "last": { "at": "2026-12-01T00:36:08Z", "passed": true, "ms": 3, "says": "3 ms" },
      "passed_percent": 100, "marks": "++" }
  ]
}
```

`verdict` is `up`, `down` or `unknown`; `via` names the interface a ping is
bound to (null otherwise). A check with answer times also carries `hour`
and `day` (their p50, p95, p99 and missed), `slow` (a slowdown is going
on), `lost_lately` (tests lost over the drop window, per mille) and
`jitter_ms` (the mean change between neighbouring answers, last hour). Times are UTC, as the router's clock says them.
Both sides use one typed word (`Verdict` in `core/src/health.rs`): this job
writes it, and a reader such as load balancing refuses a file holding any
other word, so a misspelt verdict can never count as `up`.

## What this job measures

Each number below is read by the same look as the page and drawn in its **Numbers now**
card, on the concepts page and in MCP's `look`. One that could not be read says "not known"
and why, never a zero. The table is made from the code by the concept test
(`every_chapter_names_each_number_its_job_reports`); its unit is the one read on the
recorded board.

<!-- numbers: made by numbers_part() in packages/router/tests/every_concept_is_explained.rs; a test checks this part -->
| Key | Plain name | Expert term | Unit |
|---|---|---|---|
| `checks_armed` | Checks armed | health probes configured | count |
| `checks_up` | Checks up | probes with verdict up | not known on the recorded board: the health tick has written no results yet |
| `checks_down` | Checks down | probes with verdict down | not known on the recorded board: the health tick has written no results yet |
| `checks_undecided` | Checks not decided yet | probes with too few results | not known on the recorded board: the health tick has written no results yet |
| `slowest_last_answer` | Slowest last answer | highest latency of the newest results | not known on the recorded board: the health tick has written no results yet |
| `most_lost_lately` | Most tests lost lately | highest round-trip packet loss ratio over the drop window (RFC 7680, RFC 2681) | not known on the recorded board: the health tick has written no results yet |
| `most_jitter` | Most jitter | highest mean delay variation between neighbouring answers (RFC 3393) | not known on the recorded board: the health tick has written no results yet |
| `results_written` | Results written at | state file timestamp (UTC) | not known on the recorded board: the health tick has written no results yet |
<!-- end of the numbers -->

Beside them, the page shows these facts: each check's last answer time in milliseconds, and the share of its newest results that passed.

## Settings

### Checks

One check per line: a name (small letters, digits and `-`, up to 32), the
kind of test, and what to test.

```
internet ping 1.1.1.1
uplink-router ping 192.168.8.1 via wlx020000000a90
ssh tcp 10.77.0.1:22
web http 93.184.215.14:80 example.com /
portal http 172.217.0.0:80 connectivitycheck.gstatic.com /generate_204 expect 204
site https 93.184.215.14:443 example.com /
dns-home dns 10.77.0.1 example.com
wifi service hostapd@wlp3s0
```

- `ping <address> [via <interface>]`: an IP address (never a name, which
  would need a lookup that could itself fail), and optionally the interface
  the test leaves through.
- `tcp <address>:<port>`: IPv6 as `[fd00::1]:22`.
- `http <address>[:<port>] <host> [<path>] [expect <status>]`: port 80 when left out; the `Host`
  the request names and the path (`/` when left out). Plain HTTP only. It
  is up on any 2xx status; with `expect 204` (three digits, 100 to 599)
  only on that one. A page made to answer "no content", such as
  `/generate_204`, should say `expect 204`: a portal that answers it with
  its own page (200) is then caught too. A site that always redirects
  (`http` to `https`) needs `expect 301` to count as up.
- `https <address>[:<port>] <host> [<path>] [expect <status>]`: the same,
  over HTTPS, asked by curl (see below); port 443 when left out. The line
  names the site's address as well as its name, so no name lookup can move
  the test: find the address with the name lookup on the Diagnostics page.
- `dns <server>[:<port>] <name>`: port 53 when left out.
- `service <unit>`: a systemd unit; `.service` is added when left out.

Every part has a strict grammar: an address is parsed as an address, a name
uses only letters, digits, `-` and `.`, a path only visible characters, so
nothing typed here can become a second request header or a program option.
"Every address", group (multicast) and broadcast addresses, and port 0 are
refused. Each name may be used once. Expert note: probes: ping, tcp, http, https (curl), dns, service.

### A check over HTTPS: what it trusts and what it never sends

Each switch is curl's own (the curl manual page, curl(1),
https://curl.se/docs/manpage.html).

What it trusts:

- **The system's certificates.** curl checks the server's certificate chain
  and the name in it by default; no switch here turns that off (never
  `-k, --insecure`, never `--cacert` or `--capath`). A certificate that has
  run out, is for another name or is signed by nobody the system trusts
  fails the check, and the result says curl's reason.
- **The name the line gives.** It is the name the certificate must carry,
  the name sent in the TLS hello (SNI) and the `Host` the request names.
- **The address the line gives.** `--resolve <host>:<port>:<address>` uses
  that address for that name instead of a lookup, so no name server can
  send the test elsewhere, and a failed lookup does not read as a failed site.
- **The time limit.** `-m, --max-time <seconds>` is "Wait for an answer",
  for the whole test.

What it never sends or reads:

- No curl settings file: `-q, --disable` comes first, so curl reads no
  `.curlrc`. curl also starts with an empty environment, so no proxy
  setting reaches it.
- No cookie (`-b`), no password (`-u`, `-n` for `.netrc`), no extra header
  (`-H`), no body (`-d`): one plain `GET`, with the user agent
  `wick-router-health-check` (`-A, --user-agent`).
- Nothing in the clear: `--proto =https` allows HTTPS only.
- No redirect is followed (no `-L, --location`): a 3xx is the answer and is
  judged as above.
- One request: `-g, --globoff` keeps `[ ] { }` in a path from becoming curl's
  lists of addresses.

The page itself is thrown away (`-o /dev/null`); `-s, --silent` with
`-S, --show-error` leaves only a failure's one line, and `-w, --write-out`
prints the status and the seconds to the first byte of the answer
(`%{time_starttransfer}`), so a large page or a slow line after the head
does not read as a slower server. curl reads at most "Most of a page an
HTTPS check reads" (`--max-filesize`): it does not start a page that says
it is larger, and from curl 8.4.0 it stops one that grows past the cap
(an older curl stops only a page that states its length; Ubuntu 24.04 has
8.5). A page over the cap ends curl with exit 63, and the check is judged by
the status that came with the head: curl prints the status, the time and
its exit code again on its error output, after `wick-status`
(`%{stderr}`, curl 7.63 on; `%{exitcode}`, 7.75 on), because a failed
program's answer is its error lines. Any other failure stays a failure.

### Test every

How often each check knocks. Shorter notices trouble sooner but sends more
tests to the places you check. Unit: seconds. Default 10, range 5 to 3600.

### Wait for an answer

How long one whole test may take, from the first byte sent to the last
byte read, before it counts as no answer. It is one deadline for the whole
test: a web server that answers a byte at a time, or stray packets that are
not the name server's answer, cannot make a test last longer (ping's own
`-w` is the same kind of deadline). It must be shorter than "Test every".
Unit: seconds. Default 4, range 1 to 30.

### Most of a page an HTTPS check reads

An HTTPS check stops reading a page larger than this and judges its status
alone. Its time is to the first byte of the answer, so a large page does not
read as a slow server. Unit: KiB. Default 64, range 1 to 4096. Expert note:
curl `--max-filesize` (in bytes: this times 1024), ARCH-27.

### Down after failures in a row

How many failed tests in a row mean the thing is down. Higher is calmer but
slower to notice. Unit: failures. Default 3, range 1 to 100.

### Up after successes in a row

How many passed tests in a row mean the thing is working again. Unit:
successes. Default 2, range 1 to 100.

### Results remembered per check

How many of each check's latest results are kept (in memory) and shown.
Older ones are forgotten. Unit: results. Default 60, range 10 to 1000.

### Most checks

How many checks the list may hold. Every check sends a test every interval,
so keep it modest. Unit: checks. Default 16, range 1 to 64.

### Full detail kept for

How far back every single answer time is kept (in memory). The page's p50,
p95 and p99 for the last hour are read from these. Unit: minutes. Default
60, range 10 to 120.

### Day history covers

How far back the coarser history reaches: one number per step (below) for
each check, and the uplink's signal and link rate. Unit: hours. Default 24,
range 1 to 48.

### Day history step

The day history keeps one number per step: the p99 of the step's answers
(the answer time 99 in 100 answers beat), or a miss when no test in it got
a good answer. Tests lost in a step are judged on their own ("Lossy when
tests lost"). Unit: seconds. Default 60, range 60 to 900.

### A drop lasts at least

A slowdown or a speed drop is only called one when it holds for most of
this many minutes, so one slow answer or one weak reading is not. Unit:
minutes. Default 5, range 2 to 60.

### Learn what is usual for

Nothing is called slow or dropped until the monitor has read this long: it
first learns what is usual. A restart of wickd starts learning again. Unit:
minutes. Default 30, range 10 to 1440.

### Slow when answers take

A check is slow when its recent p99 is this share of its usual p99 or more:
300 % means three times as long as usual. Unit: % of usual. Default 300,
range 150 to 2000.

### Slow only if longer by

And it must be longer than usual by at least this much, so a 1 ms answer
that becomes 3 ms on the home network is not called slow. Unit: ms.
Default 50, range 5 to 5000.

### Lossy when tests lost

A check that is up counts as slow too when, over the last "A drop lasts
at least" minutes, this share of its tests or more got no good answer. 10 %
is 3 tests in 30 (a test every 10 s for 5 minutes): a healthy link almost
never loses that many by chance, a bad one does. At least 2 tests must be
lost, whatever the share: one lost test is chance. Unit: % of tests.
Default 10, range 1 to 90. Why 10: a link that loses 1 % of its packets
(already poor for a call) loses 3 or more of 30 tests about once in 300
windows, while the usual complaint, "the internet is bad", is 10 to 30 %.

### Signal drop

The uplink's Wi-Fi signal has dropped when it is this many decibels below
its usual strength. Every 3 dB is half the power; 10 dB is a tenth. Unit:
dB. Default 10, range 3 to 40.

### Link rate drop

The uplink's link rate (the speed the two radios agreed, not the traffic)
has dropped when it falls to this share of its usual value or below. Little
traffic is never a drop. Unit: % of usual. Default 50, range 10 to 90.

### Read the watched numbers every

How often wickd reads the numbers a speed drop is judged on (the uplink's
Wi-Fi signal and link rate) by looking at the job that measures them, the
same look its page uses. It runs even when no check is armed. Unit:
seconds. Default 60, range 10 to 900.

### Weak signal below

The auto check calls the uplink's signal weak below this. -50 dBm is very
strong, -67 good, -75 weak, -85 barely usable. Unit: dBm. Default -75,
range -95 to -40.

### Auto check at most once per

When the monitor sees a drop start, it runs the auto check, but not again
within this many minutes. The button and `wickd check` are not limited by
it. Unit: minutes. Default 15, range 1 to 1440.

### wickd's memory is high above

The auto check warns when wickd itself uses more memory than this (its
resident set). wickd is built to stay under 20 MB when idle. Unit: MB.
Default 20, range 8 to 512.

### History memory at most

The most memory the monitor's histories may take when they are full.
Settings that would need more are refused: keep fewer checks, less detail
or a shorter day. Unit: KiB. Default 2048, range 256 to 8192.

## Exactly what Apply does on the board

One step, when the armed list differs from the settings: "Arm n health
check(s) for wickd's health tick". On a router where nothing is armed yet,
a form sent back with no check and nothing changed plans nothing, and the
plan page says there is nothing to do: the first check you add writes the
list.

```
write /var/lib/wick/health/checks.json
```

The file holds the format name, the numbers (every, wait, down after, up
after, history) and the check lines. Undo: the old file is put back (or
removed, if there was none). From the next tick, the router sends these tests
every interval; nothing else changes.

The tick then, every round: reads the armed list, asks the machine the tests
that are due, counts each result with the up/down rule, writes the results
file (`write /var/lib/wick/health/state.json`, low impact), and writes a
journal line when a verdict changes ("health check uplink-router: down, ...").
These lines, and the monitor's lines about drops, are talk, not changes:
while the journal is full they go to talk's own share (`journal.log.talk`,
where the newest push out the oldest), so a link that goes up and down all
night cannot use the room the journal keeps for logins and changes, and an
agent's flood of proposals cannot silence the monitor. The Journal shows
them among the other lines, by their time.

### Impact and what you will notice

High impact: arming decides what the router tests and where it sends tests
every few seconds. Those places learn the router's address, and an agent's
list could be used to map the home network (which doors answer), so an
agent's change waits for you. Changing a number under Advanced details is
high impact too. Nothing is cut off and no connection drops.

## A watchdog (designed, waiting for your decision)

DD-WRT's "Connection Watchdog" and OpenWrt's watchcat reboot the router,
or restart a connection, when a test fails for a while (row 88). Here the
watching is built; acting is not, because it would be the first change wick
makes without you in answer to the network, and that is yours to allow
(architecture O19). The design, for when you do:

- A watchdog line names a check, how long it must be down (at least
  "Down after" tests), and one change of one job's form, like a timetable
  line (`uplink-kick when wan-ping down 5min uplink restart=on`).
- When you keep it, its plan is worked out and kept as its approval, bound
  to the plan's commands and each written file's content, as a schedule's
  is (A49). At its moment wick proposes the same change through the same
  lifecycle and runs it only if the plan still fits; otherwise nothing runs
  and you are told.
- Capped and backing off: at most a few runs an hour, each wait twice the
  last, reset after an hour up; never a reboot because a test of something
  upstream fails (restarting cannot fix the provider, and a reboot loop
  takes the router away from you).
- Every run is journaled as "a watchdog the owner approved".

Until then, when a check is down, open the page it concerns and apply the
change yourself; load balancing already takes a failing uplink out of the
shared road from these results.

## Safety notes

- **Watch only.** No check, drop or auto check restarts anything. When recovery actions come,
  they will be capped (a few per hour, backing off), and the router will
  never reboot because the internet upstream is down: that is the classic
  watchdog loop.
- **A captive portal fails a web check.** Hotel Wi-Fi may answer every
  web request with a redirect to its login page, or with the page itself.
  A redirect never passes unless the line names it, and a check of a
  "no content" path with `expect 204` also catches a portal that answers
  with its page. A check written before this rule that relied on a
  redirect passing now says down: add `expect 301` (or 302) to it.
- **Bounded.** Each test has a time limit and reads at most a kilobyte; the
  list, the interval and the history are capped by parameters.
- **Names from the network are data.** What a failed test said is cleaned of
  control characters and cut short before it reaches the page, the journal
  or an agent.

## Sources

- RFC 792, ICMP: "Echo or Echo Reply Message":
  https://www.rfc-editor.org/rfc/rfc792.html
- RFC 4443, ICMPv6: §4.1 and §4.2 (echo request and reply):
  https://www.rfc-editor.org/rfc/rfc4443.html
- RFC 9110, HTTP semantics: §15 (status codes; 204 is §15.3.5):
  https://www.rfc-editor.org/rfc/rfc9110.html
- RFC 2681, a round-trip delay metric, and RFC 7680, a one-way loss
  metric (what "lost" means: no answer within the time limit):
  https://www.rfc-editor.org/rfc/rfc2681.html,
  https://www.rfc-editor.org/rfc/rfc7680.html
- RFC 3393, IP packet delay variation, and RFC 5481, which variation to
  report (the difference between neighbouring packets):
  https://www.rfc-editor.org/rfc/rfc3393.html,
  https://www.rfc-editor.org/rfc/rfc5481.html
- RFC 8952, captive portal architecture: section 2 (a portal intercepts
  traffic until the user signs in): https://www.rfc-editor.org/rfc/rfc8952.html
- RFC 1035, domain names: §4.1 (the message format a DNS check sends and
  reads): https://www.rfc-editor.org/rfc/rfc1035.html
- ping(8), iputils (`-I`, `-c`, `-W`, `-w`):
  https://man7.org/linux/man-pages/man8/ping.8.html
- RFC 5880, BFD: section 6.8.4 (Detect Mult: the packets missed in a row
  before a session is down): https://www.rfc-editor.org/rfc/rfc5880.html
- mwan3track, `main()` (the `up` and `down` counts, and the defaults
  `interval` 10 and `timeout` 4):
  https://github.com/openwrt/packages/blob/master/net/mwan3/files/usr/sbin/mwan3track
- watchcat, `files/watchcat.sh` (the modes `ping_reboot` and
  `restart_iface`: a reboot, or a connection restarted, after pings fail
  for a while): https://github.com/openwrt/packages/tree/master/utils/watchcat
