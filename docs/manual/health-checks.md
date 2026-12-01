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
  passes below 400. A name check sends one DNS question for an A record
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
time limits; they follow the main routing table and HTTPS is not tested (no
TLS library). Ping and service checks start a small program each time.

- Needs: `ping` (`apt install iputils-ping`) and `systemctl`
  (`apt install systemd`).
- Reads, for the page: the armed list `/var/lib/wick/health/checks.json` and
  the results file `/var/lib/wick/health/state.json`. Opening the page sends
  no test.
- Asks, from wickd's health tick: `probe tcp <address>:<port>`,
  `probe http <address>:<port> <host> <path>`, `probe dns <server> <name>`
  (done by wickd itself, no program started), `ping -n -c 1 -w <seconds>
  [-I <interface>] -- <address>`, and `systemctl show -p ActiveState --value
  <unit>.service`.
- Changes: the armed list (high impact), and the results file (low impact,
  written by the tick).

## What this page shows

- **Checks now**: for every armed check, its name, what it tests, a badge
  (up, down, unknown), when the verdict last changed (UTC), the last answer
  (the time it took, or what went wrong), and the newest results as `+` and
  `-` with the share that passed. A warning when the settings are not armed
  yet, or differ from what is armed. When the results were written, where
  they were read from, and anything that could not be read.
- **How up and down are decided**: the rule with your numbers; that these
  checks only watch (recovery actions are not built yet, and a reboot is
  never done because the internet is down); a link to load balancing.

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
bound to (null otherwise). Times are UTC, as the router's clock says them.
Both sides use one typed word (`Verdict` in `core/src/health.rs`): this job
writes it, and a reader such as load balancing refuses a file holding any
other word, so a misspelt verdict can never count as `up`.

## What this job measures

Nothing yet. A metric is one number a job measures now, with its plain name, its expert term and its unit (`Job::metrics`, `core/src/metric.rs`): a count, an amount of data, a speed, a share, a signal strength or a time. This job does not report one in this version; when it does, each one is listed here with its key, what it counts, its unit and where it is read from.

Until then, its page shows these numbers as facts: each check's last answer time in milliseconds, and the share of its newest results that passed.

## Settings

### Checks

One check per line: a name (small letters, digits and `-`, up to 32), the
kind of test, and what to test.

```
internet ping 1.1.1.1
uplink-router ping 192.168.8.1 via wlx020000000a90
ssh tcp 10.77.0.1:22
web http 93.184.215.14:80 example.com /
dns-home dns 10.77.0.1 example.com
wifi service hostapd@wlp3s0
```

- `ping <address> [via <interface>]`: an IP address (never a name, which
  would need a lookup that could itself fail), and optionally the interface
  the test leaves through.
- `tcp <address>:<port>`: IPv6 as `[fd00::1]:22`.
- `http <address>:<port> <host> [<path>]`: the `Host` the request names and
  the path (`/` when left out). Plain HTTP only.
- `dns <server>[:<port>] <name>`: port 53 when left out.
- `service <unit>`: a systemd unit; `.service` is added when left out.

Every part has a strict grammar: an address is parsed as an address, a name
uses only letters, digits, `-` and `.`, a path only visible characters, so
nothing typed here can become a second request header or a program option.
"Every address", group (multicast) and broadcast addresses, and port 0 are
refused. Each name may be used once. Expert note: probes.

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

## Exactly what Apply does on the board

One step, when the armed list differs from the settings: "Arm n health
check(s) for wickd's health tick".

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

- **Watch only.** No check restarts anything. When recovery actions come,
  they will be capped (a few per hour, backing off), and the router will
  never reboot because the internet upstream is down: that is the classic
  watchdog loop.
- **A captive portal can pass a web check.** Hotel Wi-Fi may answer every
  web request with its own login page. Check a path whose status you know.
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
