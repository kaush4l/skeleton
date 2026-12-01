# System

This page is about the router itself, not the network it makes.

A router is a small computer that never sleeps. Like any computer it has a
name, it keeps the time, it gets busy or stays calm, and its programs write
short notes in a diary when something happens: "a phone joined the Wi-Fi",
"someone tried a wrong password". This page shows all of that, in one place.

- **How it is doing**: how long it has been switched on, how busy it is, and
  how much memory is still free.
- **Its name**: the name devices at home may call it by.
- **The clock**: what time it is, which time zone the router lives in, and
  whether it asked a time server on the internet for the right time.
- **The diary** (the system log), newest lines first, and wickd's own list
  of every change it made.
- **Restart**: switch it off and on again, the oldest trick for a computer
  that behaves oddly.

There is one thing about this particular board you should know. Most
computers have a tiny battery that keeps a clock running while they are
switched off. This board has none. Every time it starts, its clock thinks it
is the year 1970, until it reaches a time server on the internet and learns
the real time. The page warns you about it, because anything that depends on
the time (a schedule that turns the Wi-Fi off at night, a check that a
website's certificate has not expired) can be wrong until then.

## How it really works

- **Host name.** The router's static host name is kept in `/etc/hostname`
  and changed with `hostnamectl set-hostname` (systemd-hostnamed). It is one
  DNS label: letters, digits and `-`, up to 63 characters, not starting or
  ending with `-` (RFC 952, RFC 1123). Names with a meaning of their own on a
  home network (`wpad`, `localhost`, `isatap`, ...) are refused, as on the
  address pool's page.
- **Time zone.** Time zones are named as in the IANA time zone database
  (`Europe/Berlin`, `America/New_York`, `Etc/UTC`). The clock itself always
  counts in UTC; the time zone only says how to show it and which local hour
  a schedule means. `timedatectl set-timezone` points `/etc/localtime` at the
  zone's file. The page accepts only a name the router itself lists with
  `timedatectl list-timezones`.
- **Time sync.** systemd-timesyncd is a simple NTP client (SNTP; NTP is RFC
  5905). With time sync on, it asks a time server (Ubuntu's, `ntp.ubuntu.com`,
  by default) and sets the clock; `NTPSynchronized=yes` means it has done so
  since the start. It does not serve the time to other devices.
- **The battery clock** is the real-time clock (RTC). `timedatectl show`
  reports it as `RTCTimeUSec`. On the board it reads `1970-01-01`: there is
  no battery, so it is not a clock at all. That is why the time is only
  right after time sync (docs/standard.md L-08). wickd's own timers (the time
  to press Keep, login pauses) count with a monotonic clock, so a jump of the
  wall clock cannot stretch or cut them.
- **Load average** (`/proc/loadavg`) is the average number of tasks running
  or waiting for a processor over 1, 5 and 15 minutes. A load near the
  number of processor cores means the router is fully busy.
- **Memory** (`/proc/meminfo`): `MemAvailable` is what programs could still
  get without the system having to swap, which is a better "free" than
  `MemFree`.
- **The system log** is systemd's journal. `journalctl -o json` prints each
  entry as one JSON object with fields such as `MESSAGE`, `PRIORITY` (the
  syslog levels of RFC 5424, 0 emergency to 7 debug), `SYSLOG_IDENTIFIER`
  and `__REALTIME_TIMESTAMP` (microseconds since 1970). Kernel messages are in
  it too.
- **wickd's journal** (`/var/lib/wick/journal.log`) is wickd's own record:
  one line for every apply, step, keep and undo, every login and every agent
  call. Each line ends with a link in a chain of hashes, so a line removed or
  changed later breaks the chain.
- **A copy of the log elsewhere** (remote syslog, row 94). rsyslog is
  installed on the board; on Ubuntu, journald hands it every message.
  wick writes one file, `/etc/rsyslog.d/60-wick-remote.conf`, with one
  line: `*.* action(type="omfwd" target="<address>" port="<port>"
  protocol="udp|tcp" action.resumeRetryCount="-1" queue.type="LinkedList"
  queue.size="10000")`. `omfwd` forwards each message as syslog (RFC 5424)
  over UDP (RFC 5426) or TCP (RFC 6587); the queue keeps up to 10000 lines
  in memory while the log server is away and retries without end, so a
  missing server never stops rsyslog or fills the router. Not encrypted:
  send it to a computer at home, or over a tunnel. The root helper refuses
  an rsyslog file holding anything but such lines, because rsyslog runs as
  root and could otherwise be told to run a program (`omprog`).

## The ways

### systemd's own tools

Trade-off: uses what Ubuntu already runs (hostnamectl, timedatectl, the
journal, systemctl, rsyslog), so nothing to install; it does not serve the
time to home devices (the Time server page does, with chrony), and a
restart cannot be undone.

- Needs: `hostnamectl`, `timedatectl`, `journalctl` and `systemctl`, all in
  `apt install systemd` (Ubuntu has them already).
- Reads: `/etc/hostname`, `/proc/uptime`, `/proc/loadavg`, `/proc/meminfo`,
  `timedatectl show`, `timedatectl list-timezones`,
  `journalctl -o json --no-pager -n 200` (the count is the "System log lines
  shown" parameter), `/var/lib/wick/journal.log`, `/etc/rsyslog.conf` (is
  rsyslog installed) and wick's rsyslog file.
- Changes: `hostnamectl set-hostname <name>` (low impact),
  `timedatectl set-timezone <zone>`, `timedatectl set-ntp true` or `false`,
  `systemctl reboot` and wick's rsyslog file (all high impact),
  `rsyslogd -N1` and `systemctl restart rsyslog.service` (low).
- Cannot: serve the time to the home network (the Time server page), or
  show the list of running programs (later).

Reading the whole system journal needs root (or the `adm` group). wickd runs
as the user `wick`, so on the board the root helper reads it for wickd,
after checking the request against this way's declaration. When it cannot
be read, the page says so instead of showing an empty log.

## What this page shows

- **How the router is doing**: switched on for (uptime), how busy (the
  three load averages, and how many tasks are running out of how many
  exist), memory (free of total, and the share in use). "Read from" says
  where the facts came from, and anything that could not be read is listed.
- **Its name**: the name in `/etc/hostname`. If your settings ask for
  another, it says so.
- **The clock**: the time now, the time zone, whether time sync is on,
  whether it has set the clock since the start, and the battery clock. A
  **no battery clock** warning appears when the battery clock reads a year
  before 2000 or is missing, and a **not synchronized** one while time sync
  has not worked. Below, the regions every time zone name starts with, and
  every zone this router knows in its own region (up to 160), so "Time
  zone" never needs guessing.
- **System log, newest first**: when (UTC), how important (error, warning,
  info...), which program wrote it, and what it said. Every message is shown
  as plain text, cleaned of control characters and cut to 300 characters.
- Below the log: whether a copy goes to another computer, and where.
- **Changes wickd made, newest first**: the newest lines of wickd's journal,
  with each chain hash shortened to its first 8 characters.
- **Restart** and **How these pages look**: where to find the restart
  setting, and where the layout and colours are picked (at the top of every
  page; your browser keeps the choice).
- The settings form, what this way may read and change on the machine, and
  what was read just now.

## What this job measures

Each number below is read by the same look as the page and drawn in its **Numbers now**
card, on the concepts page and in MCP's `look`. One that could not be read says "not known"
and why, never a zero. The table is made from the code by the concept test
(`every_chapter_names_each_number_its_job_reports`); its unit is the one read on the
recorded board.

<!-- numbers: made by numbers_part() in packages/router/tests/every_concept_is_explained.rs; a test checks this part -->
| Key | Plain name | Expert term | Unit |
|---|---|---|---|
| `uptime` | Running for | uptime | seconds |
| `busy` | How busy (1, 5 and 15 minutes) | load average | a state, in words |
| `tasks` | Tasks | processes and threads | count |
| `memory_free` | Memory programs can still get | MemAvailable | bytes |
| `memory_used` | Memory in use | 1 - MemAvailable / MemTotal | a share, in tenths of a percent |
| `log_problems` | Problems in the recent log | journal entries at priority err or worse | count |
| `clock_set` | Clock | system clock synchronised (NTP) | a state, in words |
<!-- end of the numbers -->

Beside them, the page shows these facts: how long the router has been on (uptime), the three load averages, and memory free of total with the share in use.

## Settings

### The router's name

One label of letters, digits and `-`, up to 63 characters, not only digits,
and not starting or ending with `-`. Capital letters are turned into small
ones. Reserved names (`wpad`, `localhost`, `isatap`, `local`, ...) are
refused. Leave it empty to keep the name the router has. Expert note: static
host name (`hostnamectl set-hostname`).

### Time zone

Where the router lives, written as in the time zone database:
`Europe/Berlin`, `America/New_York`, `Asia/Kolkata`, or `Etc/UTC` for world
time. It must be a name this router lists (`timedatectl list-timezones`);
the clock card above lists the regions, and the zones in the router's own
region.
It decides which local hour a schedule means and how pages show the time.
Leave it empty to keep the zone the router has. Expert note: IANA time zone
(`timedatectl set-timezone`).

### Set the clock from the internet

Keep this on. This board has no battery clock, so without time sync its time
is wrong after every start. Default: on. Expert note: NTP time sync through
systemd-timesyncd (`timedatectl set-ntp`).

### Restart the router now

Switches the router off and on again. Everyone is cut off for about a minute.
Default: off. It is never stored: after the restart the form shows it off
again. Restart
as a change of its own; mixed with other changes it is refused, because
nobody could press Keep while the router restarts and the other changes
would be undone when it comes back. Expert note: `systemctl reboot`.

### Send the system log to

Another computer at home that keeps a copy of every log line: an address
or a name, with a port if it is not 514 (`192.168.1.20`,
`nas.home.arpa:514`, `[2001:db8::5]:514`). Empty: the log stays on the
router only.

### Log server protocol

UDP (RFC 5426), what most log servers take, or TCP (RFC 6587), which does
not lose lines when the network is busy. Either way rsyslog keeps up to
10000 lines while the server is away. Default: UDP.

### System log lines shown

How many of the newest system log lines the page reads and shows. Unit:
lines. Default 200, range 10 to 1000.

### Change journal lines shown

How many of the newest lines of wickd's journal of changes the page shows.
Unit: lines. Default 20, range 1 to 200.

## Exactly what Apply does on the board

Each change is a step of its own, in this order, and only the ones whose
value differs from what the router has now:

```
hostnamectl set-hostname home-router          undo: hostnamectl set-hostname wick-board
timedatectl set-timezone Europe/Berlin        undo: timedatectl set-timezone Etc/UTC
timedatectl set-ntp false                     undo: timedatectl set-ntp true
systemctl reboot                              undo: none
```

Sending the log elsewhere is one step: write
`/etc/rsyslog.d/60-wick-remote.conf` (or remove it when the field is
emptied), `rsyslogd -N1` (if the configuration does not pass, the step
stops and the old file comes back before rsyslog reads it), then
`systemctl restart rsyslog.service`. Undo puts the old file back and
restarts rsyslog again.

The undo puts back the name, time zone and time sync the router had when the
page read it just before, never what old settings said.

### Impact and what you will notice

- **Renaming** is low impact: devices that find the router by its name use
  the new name; nobody's connection drops. wickd's own login page answers to
  the names in `wickd.json`, which renaming does not change.
- **A new time zone** is high impact: the clock does not move, but the local
  hour does, so a schedule can fire at another time.
- **Switching time sync on or off** is high impact: switching it on can make
  the clock jump once; switching it off leaves the board's clock wrong after
  every start.
- **Sending the log elsewhere** is high impact: the file decides where the
  router's diary goes, and a wrong address hands it to a stranger. rsyslog
  restarts in a moment; nobody's connection changes.
- **Restarting** is high impact: everyone is cut off for about a minute,
  then the Wi-Fi and the internet come back by themselves. There is nothing
  to undo. If nobody presses Keep (nobody can, while it restarts), wickd
  writes in its journal at the next start that the change was never kept,
  and the router simply carries on.

An agent (MCP) can change none of the high-impact ones without the owner: its
plan waits for the owner to approve it on the page. A schedule may restart
the router at a set time only if the owner approved that schedule.

If nothing differs, nothing runs. Changing only a parameter runs nothing and
saves the settings.

## Safety notes

- **The clock may be wrong.** Until time sync has worked after a start, the
  time is not the real time on this board. The page says so in a warning.
  Schedules should not be trusted before it is synchronized.
- **Log lines are untrusted.** A line can hold text that came from the
  network (a user name someone tried over SSH, a device's name). Every line
  is shown as text, with control characters removed, so it can never pretend
  to be two lines or carry a terminal escape, and it is cut to 300
  characters. An agent reading this page gets it as data, never as
  instructions.
- **Bounded.** The page asks only for the newest lines (at most 1000), and
  wickd refuses any answer larger than its answer limit.
- **Values are checked before they reach a command.** The name must be a
  host name and the time zone a zone name of the shape `Area/City`: neither
  can carry a space, start with `-` or contain `.` or `..`, so neither can
  become a second argument, an option or a path. The time zone must also be
  one the router lists.
- **Privacy.** The system log can show who joined the Wi-Fi and when, and
  which addresses tried to log in. The page needs a login, or, for an agent,
  the MCP token.

## Sources

- systemd 255: `hostnamectl(1)`, "Description" (the static host name, at
  most 64 characters) and `hostname [NAME]`; `timedatectl(1)`,
  `set-timezone`, `list-timezones`, `set-ntp` and `show`; `journalctl(1)`,
  `-o json` and `-n`; `systemd.journal-fields(7)`, `MESSAGE=`, `PRIORITY=`
  (0 "emerg" to 7 "debug"), `SYSLOG_IDENTIFIER=` and
  `__REALTIME_TIMESTAMP=` (microseconds); `systemd-timesyncd.service(8)`,
  "Description" (SNTP only).
- RFC 5905, Network Time Protocol Version 4, section 14 (SNTP, the simple
  client).
- RFC 5424, The Syslog Protocol, section 6.2.1 (priority levels, 0
  Emergency to 7 Debug); RFC 5426 (syslog over UDP, section 3.3: port 514);
  RFC 6587 (syslog over TCP), section 3 (TCP gives the reliability).
- rsyslog 8.2312 documentation: `omfwd` (target, port, protocol), action
  queues (`queue.type`, `queue.size`, `action.resumeRetryCount`), and
  `rsyslogd -N1` (check the configuration): https://www.rsyslog.com/doc/
- RFC 952, "ASSUMPTIONS" item 1 (letters, digits and `-`, not ending in
  `-`), and RFC 1123, section 2.1 (a first digit allowed, 63 characters)
  (host names).
- IANA Time Zone Database ([iana.org/time-zones](https://www.iana.org/time-zones)).
- Linux `proc(5)`: `/proc/uptime`, `/proc/loadavg`, `/proc/meminfo`.
- docs/standard.md L-08 (clock without a battery), O-04 (logs), O-05 (status).
