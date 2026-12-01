# Schedules

Some things should happen by the clock. You might want the Wi-Fi network to
hide itself at eleven at night and come back at seven in the morning, or the
router to restart every Sunday at four, while everybody sleeps.

This page is the router's timetable. You write each timed change as one
line: a name, which days, what time (or from when to when), which page, and
which setting to change on that page. For example:

```
night-hide daily 23:00-07:00 wireless-network hidden=on/off
```

says: "every day, from 23:00 until 07:00 the next morning, set *hidden* to
*on* on the Wireless network page, and put it back to *off* at the end".

When you press **Check and show the plan**, the router shows you what each
line would really do on that page, step by step, the same plan you would
see if you changed that setting yourself. You read it and approve it, once.
After that, at the right time, the router makes the change by itself, writes
it in its journal, and you do not have to be there. If, when the time comes,
the plan would be different from the one you approved (because the router
changed in between), it does **not** run: the router leaves it and tells you
instead. A schedule can never do something you did not see.

## How it really works

The timetable is a list of **timed changes**. Each line names a built job
and the same `key=value` pairs that job's settings form takes (the keys are
the form's field keys; the MCP `look` tool and the JSON API list them).

- **One-shot lines** (`sunday-restart sun 04:00 system reboot=on`) propose
  their values to the job at their time.
- **Windows** (`23:00-07:00`) propose the start values at the start and the
  end values (after the `/`) at the end. When the end time is earlier than
  the start time, the window crosses midnight and ends the next day; a
  window's days are the days it **starts** on.

At its time, wickd proposes the values to that job through the one change
path every person and agent uses (look, check, plan, apply), compares the
plan with the one approved when the line was made, and only then applies
it and keeps it at once (nobody is there to press Keep). Every run, and
every line that did not run, is written in the journal (docs/standard.md
E-09). The approval, the comparison and the run are wickd's own part
(`server/src/schedule.rs`); this page writes the timetable and arms it.

**What an approval holds** (architecture A49). For each line, the commands
of its start's and end's plans and their undo (program and words), the
highest impact, and for each file a plan writes, its path and a hash of
exactly what is written (BLAKE2b-256, cut to 128 bits; never the content
itself, which may hold a secret). At run time a plan that would run any
other command, write anything else into a file, or rate higher, does not
run: the machine or the settings changed since you looked, and you are
told. Approvals kept before file contents were bound hold no hash, so their
lines do not run until you keep the timetable again.

**Time.** Lines use the router's **local** time zone (the System page sets
it). This board has **no battery clock** (its hardware clock reads 1970 at
start): its time is only right after it synced with internet time (NTP).
So wickd asks whether the clock is synced
(`timedatectl show`, its `NTPSynchronized` line) before it runs a line, and
runs nothing while it is not (docs/standard.md L-08). Daylight saving makes
some local times special: on the night the clocks go forward, a time between
about 01:00 and 02:59 may not happen at all, and on the night they go back it
may happen twice (N-08). The page marks lines in that hour range; choose
another time if your zone changes its clocks.

Older router software keeps the same idea as a crontab (DD-WRT's
Administration › Management › Cron, OpenWrt's System › Scheduled Tasks),
wifischedule (OpenWrt) and a periodic reboot (DD-WRT's Keep Alive, OpenWrt's
watchcat). wick-router never takes a raw crontab line or a shell command
(docs/standard.md P-01): a line can only change a job's settings through
that job's checks.

## The ways

Two ways arm the timetable. The board uses the first.

One way does the job at a time: the one wickd found running when it
first started (or, when none was running, the first that can run here).
The form offers no way choice. Switching needs a handover plan (stop one
program, start the other, architecture A67), which this job's ways do not
write yet, so it is not offered; a settings file edited by hand to name the
other way is refused, and the page says why (A31).

### systemd timers

Trade-off: systemd keeps the time, so a timer still fires while wickd
restarts and wickd picks up its note when it is back; it writes two unit
files per time into `/etc/systemd/system`, and a time missed while the
router was off is skipped, never caught up.

For each line (and, for a window, its end as well) this way writes a timer
and a service:

- `/etc/systemd/system/wick-schedule-<name>.timer` (and
  `wick-schedule-<name>-end.timer`): `OnCalendar=Sun *-*-* 04:00:00` (local
  time; `*-*-*` alone for every day), `AccuracySec=1s` (on the minute), and
  `Persistent=false`: a time missed while the router was switched off is not
  made up later. "Hide the Wi-Fi at 23:00" must not happen at 09:00 because
  the router was off at 23:00.
- `/etc/systemd/system/wick-schedule-<name>.service`: what ringing does. It
  does **not** change the router: it leaves an empty note,
  `/usr/bin/install -D -m 600 /dev/null /var/lib/wick/schedules/due/<name>`,
  and wickd, on its next tick, reads and removes the note and runs the
  approved line.

The units are named `wick-schedule-*` so this page can never touch another
job's units in the same folder.

- Needs: `systemctl` (`apt install systemd`).
- Reads: the timetable file, the unit files of each line, which timers run
  (`systemctl list-units --all --type=timer --plain --no-legend`), the local
  time (`date "+%u %H:%M"`) and whether the clock is synced.
- Changes: the unit files (high impact), `systemctl daemon-reload` (low),
  `systemctl enable --now`, `disable --now` and `restart` of
  `wick-schedule-*.timer` (high), the timetable file (high), and the notes in
  `/var/lib/wick/schedules/due/` (removed by wickd once picked up; low).

### wickd's own clock

Trade-off: nothing to install and nothing written outside wick's own folder;
but it only runs while wickd runs: a line due while wickd is stopped or
restarting does not happen.

This way writes only the timetable file. wickd checks it once a minute
against the router's local time (`date "+%u %H:%M"`: the weekday, 1 =
Monday, and the time) and runs the lines that are due.

- Needs: `date` (`apt install coreutils`) and `timedatectl`
  (`apt install systemd`).
- Reads: the timetable file, the local time, whether the clock is synced.
- Changes: the timetable file (high impact).

## What this page shows

- **The router's clock**: the local day and time, and whether it is synced
  with internet time (a warning when it is not: nothing runs then).
- **Timetable**: one row per line: its name, when (in plain words, such as
  "every day from 23:00 to 07:00 the next day"), which page it changes (a
  link), what changes ("hidden: on, then off at the end"), when it next
  starts and ends, and whether it is **armed** (written in the timetable
  file wickd follows) or **not armed yet** (in your settings, not applied).
  Lines in the daylight-saving hours are marked. A line that is armed but no
  longer in your settings is shown too.
- **Approval and last runs**: wickd adds which lines the owner approved, and
  how their last runs went.
- **Wi-Fi at night**, **Restart on a timetable** and **A device off the
  internet at bedtime**: the old menus' places for timed Wi-Fi, scheduled
  reboots and bedtimes, each with the lines that touch that page. Wi-Fi off
  at night is a window on the Wireless network page's own switch
  (`wireless-network on=off/on`); hiding the name is `hidden=on/off`. A
  device's bedtime belongs to the access rules job: a rule with a time
  window, which the kernel follows by itself.
- The settings form, what the active way may read and change on the machine,
  and what was read just now.

## What this job measures

Each number below is read by the same look as the page and drawn in its **Numbers now**
card, on the concepts page and in MCP's `look`. One that could not be read says "not known"
and why, never a zero. The table is made from the code by the concept test
(`every_chapter_names_each_number_its_job_reports`); its unit is the one read on the
recorded board.

<!-- numbers: made by numbers_part() in packages/router/tests/every_concept_is_explained.rs; a test checks this part -->
| Key | Plain name | Expert term | Unit |
|---|---|---|---|
| `timetable_lines` | Lines in the timetable | schedule entries (settings) | count |
| `lines_armed` | Lines armed | entries in the timetable file wickd runs | count |
| `next_start` | Next to start | next scheduled change (local time) | a state, in words |
| `clock_for_schedules` | The clock they run by | system clock synchronised (NTP) | a state, in words |
<!-- end of the numbers -->

Beside them, the page shows these times as facts: the router's local day and time, and when each timetable line next starts and ends.

## Settings

### Timetable

One timed change per line, words separated by spaces:

```
<name> <days> <HH:MM>[-<HH:MM>] <job> <key>=<value>[/<end value>] ...
```

- **name**: small letters, digits and `-`, up to 32, starting with a letter
  or a digit, not ending in `-end` (kept for a window's end). Each line needs
  its own name.
- **days**: `daily`, `weekdays` (Monday to Friday), `weekends`, or days and
  ranges like `mon,wed,fri` or `sun-thu`: the same words the access rules
  page reads. For a window, the days it starts on.
- **time**: 24-hour `HH:MM`, like `04:00`; or a window, `23:00-07:00`. A
  window may not end at the moment it starts.
- **job**: the page's id, like `wireless-network` or `system`. It must be a
  built job. Four can never be scheduled: `schedules` (a schedule cannot
  change the schedules), `backup` (a restore replaces every setting),
  `admin-access` (who may change the router) and `software` (an upgrade is
  never automatic).
- **settings**: one or more `key=value`, with that page's form keys. Values
  are letters, digits and `. _ : -` only, up to 64: no spaces, quotes or
  other signs, so a value can never become anything else. A window needs the
  value to put back at its end after a `/` (`hidden=on/off`); a one-shot line
  has none. A key may appear once per line.

Examples:

```
wifi-off daily 23:00-07:00 wireless-network on=off/on
night-hide daily 23:00-07:00 wireless-network hidden=on/off
sunday-restart sun 04:00 system reboot=on
```

The first switches the Wi-Fi off at night with the Wireless network page's
own "Wi-Fi on" switch; the second only hides its name.

Expert note: timed changes, in systemd calendar terms `OnCalendar=`.

### Most timetable entries

How many lines the timetable may hold. Each line is a change that runs
when nobody watches, so keep the list short enough to read. Unit: entries.
Default 32, range 1 to 256.

### Most settings per entry

How many `key=value` pairs one line may change at once. Unit: settings.
Default 8, range 1 to 32.

## Exactly what Apply does on the board

### With systemd timers

Up to four steps, each **high impact** (they arm changes that run when
nobody watches, so an agent's change here always waits for the owner):

1. **Stop the timers of lines you removed**:
   `systemctl disable --now wick-schedule-<name>.timer`. Undo:
   `systemctl enable --now` again.
2. **Write the timer files (and remove those of lines you removed), then
   have systemd read them**: write or remove
   `/etc/systemd/system/wick-schedule-<name>.timer` and `.service`, then
   `systemctl daemon-reload`. Undo: the old files are put back (new ones
   removed), `systemctl daemon-reload`, and
   `systemctl restart wick-schedule-<name>.timer` for timers whose time
   changed, so they follow the old time again.
3. **Start the timers**: `systemctl enable --now` for new timers (and for
   timers whose files are right but which do not run),
   `systemctl restart` for changed ones. Undo:
   `systemctl disable --now` for the ones it started.
4. **Write the timetable wickd follows**: `/var/lib/wick/schedules/timetable.json`,
   `{"entries": ["<line>", ...]}`. Undo: the old file is put back.

For the window above, the files are:

```
# Written by wick-router (schedules, systemd timers way). wickd rewrites it; change the timetable on the Schedules page.
[Unit]
Description=wick-router schedule night-hide (start)

[Timer]
OnCalendar=*-*-* 23:00:00
AccuracySec=1s
Persistent=false
Unit=wick-schedule-night-hide.service

[Install]
WantedBy=timers.target
```

```
# Written by wick-router (schedules, systemd timers way). wickd rewrites it; change the timetable on the Schedules page.
[Unit]
Description=wick-router schedule night-hide (start): tell wickd it is time

[Service]
Type=oneshot
ExecStart=/usr/bin/install -D -m 600 /dev/null /var/lib/wick/schedules/due/night-hide
```

and the same pair named `night-hide-end` for 07:00.

### With wickd's own clock

One step, **high impact**: write `/var/lib/wick/schedules/timetable.json`.
Undo puts the old file back. wickd reads it on its next tick.

### When a line runs

Nothing on this page runs a line. At its time wickd proposes the line's
values to its job, checks that the plan is the one approved, applies it and
keeps it, all written in the journal. What you notice is what that job's
plan says (hiding the network: Wi-Fi devices drop for a few seconds while
the access point restarts).

If nothing differs from what the machine has, nothing runs when you apply
this page.

## Safety notes

- **Approved once, never widened.** A line runs only the plan that was
  approved when it was made; if the plan at its time differs, it does not
  run and the journal and this page say so (docs/standard.md D-07). Arming
  a timetable is high impact, so an agent can propose a line but never arm
  it: the owner reads and approves it first.
- **No shell, no crontab.** A line is not a command. Every word has a strict
  grammar, values cannot hold spaces, quotes, `$` or `;`, and the timer's
  service only leaves an empty note (P-01).
- **The clock.** Nothing runs before the clock is synced (L-08); lines in the
  daylight-saving hours are marked (N-08). A time missed while the router was
  off is skipped, not caught up.
- **What it can reach.** Schedules, backup, admin access and software can
  never be scheduled. Everything else still goes through its own job's
  checks at run time, so a schedule cannot do what its page would refuse.
- **Enforcement for a device's bedtime** (docs/standard.md O-09: in the
  forwarding path, for IPv4 and IPv6, surviving a reboot) belongs to the
  access rules job, not to this one.

## Sources

- systemd.timer(5) and systemd.time(7), systemd 255: `OnCalendar=`,
  `AccuracySec=`, `Persistent=`, calendar events in local time:
  [systemd.timer](https://www.freedesktop.org/software/systemd/man/255/systemd.timer.html),
  [systemd.time](https://www.freedesktop.org/software/systemd/man/255/systemd.time.html).
- date(1) (GNU coreutils): `%u` is the day of the week, 1 = Monday (ISO
  8601).
- timedatectl(1), systemd 255: `show` (`NTPSynchronized=yes`).
- OpenWrt wifischedule and watchcat, DD-WRT Cron and Keep Alive: the old
  menus this page replaces (docs/parity.md, schedules).
