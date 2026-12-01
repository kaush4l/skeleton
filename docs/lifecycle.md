# How a change happens: the lifecycle, through the code

Every job follows the same six stages:

```text
 look ──> choose ──> check ──> plan ──> apply ──> keep
  ^                                       │
  │                                       └── no keep in time, or undo pressed ──> undo
  └───────────────────────────── look again ─────────────────────────────────────────┘
```

This page says, for each stage, what happens, which function does it and in which file, so a new
developer can follow one change through the whole program. The running app shows the same view at
`/lifecycle`, with the job and way rows filled in for every built job and its active way, and the
stage a plan in flight has reached.

**How this page is kept true.** The stage tables below are not typed by hand: they are made from
one list in the code, `PLACES` in [`server/src/places.rs`](../server/src/places.rs), which the
`/lifecycle` page is drawn from too. Two tests in that file fail when the code and this page part
ways: `every_function_named_is_in_its_file` finds `fn <name>` in the named file for every function
listed (and in every built job's and way's own file for the "each job" and "each way" rows), and
`the_lifecycle_doc_matches_the_code` checks that the part of this page between the two markers is
exactly what the list makes. When you move or rename a function, change `PLACES`, run the tests,
and paste the tables the failing test prints.

The "each job" and "each way" functions (`Job::fields`, `Job::take`, `Job::check`, `Way::looks`,
`Way::see`, `Way::check`, `Way::plan`) have no default in core: every job and every way writes
them in its own file, even when there is nothing to do (an empty form, an empty plan), so each
row points at real code.

Words in **bold** are in [`GLOSSARY.md`](../GLOSSARY.md).

## The parts

| Part | Folder | Holds |
|---|---|---|
| core | `core/` (`wick-core`) | the `Job` and `Way` traits, the reach rules and impact, plans, the keeper and the stages, screens. No input or output. |
| router package | `packages/router/` (`wick-router`) | `Concept` (a job with its ways), the jobs, the machine and its two adapters, the applier, the journal |
| server | `server/` (`wickd`) | the guard, pages, the JSON API, MCP, the server's `Lifecycle`, the list of places, the tick |

## Before any stage: the guard

Every request passes `guard::gate` (`server/src/guard.rs`) first. Each new connection first takes
one of its address's few slots (`Slots`); more are closed as they open. Then the guard refuses a
foreign `Host` (421), a foreign or `null` `Origin` (403), a cross-site POST (403), and anything
without a login (pages) or the bearer token (MCP, and the API without a login). Only `/login`,
`/style.css` and `/keep.js` are public. Logins and tokens have their own limits, per address and
overall. Then the handler runs, and every handler goes through one object: `Lifecycle`
(`server/src/lifecycle.rs`), so a person and an agent meet exactly the same rules.

## The stages

<!-- stages: made by markdown() in server/src/places.rs; a test checks this part -->
### 1. Look

Read what the machine is doing now, through the active way. Only the questions the way declared are asked.

| Who | Function | File |
|---|---|---|
| server | `Lifecycle::look`, `Lifecycle::screen_with`: reuse a look younger than look_cache_seconds, or look again; draw the page | `server/src/lifecycle.rs` |
| router | `Concept::look`: ask the active way's questions, in rounds (at most LOOK_ROUNDS) | `packages/router/src/concept.rs` |
| server | `health::round`: the health tick: ask the armed checks' probes through the machine when due, count them with the up/down rule, write the results file | `server/src/health.rs` |
| core | `reach::check_look`: a question the way did not declare is never asked | `core/src/reach.rs` |
| each way | `Way::looks`, `Way::see`: what to read; what the answers mean for the job, and for the way alone | the way's file |
| router | `Machine::look`, `machine::admit_look`: the declaration checked again, then Linux runs the program or reads the file (simulated: the recordings) | `packages/router/src/machine.rs` |
| core | `screen::job_screen`: ways, facts, form, declaration with each change's impact, what was read, guide | `core/src/screen.rs` |

### 2. Choose

The owner (on a page) or an agent (through MCP) changes the settings. Every typed value is checked for shape first.

| Who | Function | File |
|---|---|---|
| server | `pages::propose`: POST /c/{job}, with its CSRF token | `server/src/pages.rs` |
| server | `mcp::propose`: the MCP tool propose | `server/src/mcp.rs` |
| each job | `Job::fields`, `Job::take`: what the form shows; put the typed values into a copy of the settings | the job's `mod.rs` |
| core | `Changes::check`: known keys only, the last value of a repeated key | `core/src/job.rs` |
| core | `Field::accept`: the right shape and a bounded length, one spelling per kind | `core/src/field.rs` |

### 3. Check

The job and the way list problems in plain words. A plan with problems cannot run.

| Who | Function | File |
|---|---|---|
| router | `Concept::propose`: the job's and the way's checks, then the way's plan; a way switch is refused | `packages/router/src/concept.rs` |
| each job | `Job::check`: rules for every way | the job's `mod.rs` |
| each way | `Way::check`: what this way cannot do | the way's file |
| core | `Proposal::new`: a proposal with problems carries no plan and no settings | `core/src/job.rs` |

### 4. Plan

The way writes the steps: a sentence, the exact commands and how to undo them. Core rates each step's impact from the way's declaration.

| Who | Function | File |
|---|---|---|
| each way | `Way::plan`: steps: a sentence, argv commands, undo commands, a notice | the way's file |
| core | `Proposal::from_way`, `Proposal::changing_advanced`: rate each step from the declaration; a changed advanced setting is high impact | `core/src/job.rs` |
| core | `reach::refused_commands`, `reach::impact_of`: undeclared commands and secrets on command lines are problems; a command's impact is its declared change's | `core/src/reach.rs` |
| server | `Lifecycle::propose`, `Lifecycle::plan_screen`: a random, single-use, short-lived plan id; the plan page | `server/src/lifecycle.rs` |
| core | `screen::proposal_screen`: every step, its impact, its commands and its undo; Apply, Approve or why not | `core/src/screen.rs` |
| server | `schedule::approvals`, `schedule::preview`: a schedules plan: what each timetable line would run, shown for the owner to approve by keeping it | `server/src/schedule.rs` |

### 5. Apply

The steps run through the machine, in order. A copy of every file is kept first; a failure undoes everything at once.

| Who | Function | File |
|---|---|---|
| server | `pages::apply`, `pages::act`: POST /plans/{id}/apply (and /approve), with its CSRF token | `server/src/pages.rs` |
| server | `pages::confirm_page`: a high-impact plan from a page asks for the password again unless the login is fresh (reauth_window_minutes) | `server/src/pages.rs` |
| server | `Guard::fresh`, `Guard::confirm`: is the login fresh; check the password again, counted like a login attempt | `server/src/guard.rs` |
| server | `mcp::apply`: the MCP tool apply | `server/src/mcp.rs` |
| server | `schedule::tick`, `schedule::fits`: a due timetable line: approved, clock synced, its plan within what was approved; then applied and kept as the clock | `server/src/schedule.rs` |
| server | `apply_kept`, `put_back_guard`, `put_back_table`, `put_back`: at boot, apply mode only, as the user wick through the root helper: before the network, load each kept firewall table, the guard first (fail-closed if it will not load or its settings cannot be used); after the network, plan the rest from kept settings and apply and keep what differs, as wickd at boot; a job whose settings file cannot be used is left out | `server/src/boot.rs` |
| server | `Lifecycle::apply`, `Lifecycle::run`: mode, blocking problems, age, one change at a time, the agent's rules; a panic is undone from the record | `server/src/lifecycle.rs` |
| core | `Keeper::handle`: Apply, then Applied or ApplyFailed | `core/src/keep.rs` |
| router | `applier::apply`: journal first; the undo record before each command; a copy of each file; undo at once on a failure | `packages/router/src/applier.rs` |
| router | `Machine::run`, `machine::admit_command`: the declaration checked again, then the command | `packages/router/src/machine.rs` |
| router | `Journal::note`: one line per event, secrets hidden, each line chained to the one before by its hash, the file rotated at its size limit | `packages/router/src/journal.rs` |

### 6. Keep or undo

The owner has a short time to press Keep. Without it, every step is undone, newest first.

| Who | Function | File |
|---|---|---|
| server | `Lifecycle::keep`, `Lifecycle::undo`, `Lifecycle::tick`: Keep saves the settings and removes the record, or undoes the change if it cannot; Undo; the deadline | `server/src/lifecycle.rs` |
| server | `Lifecycle::finish_keep`: save the settings; a kept schedules plan becomes the lines' approvals (a kept restore changes no kept settings: each job's own plan uses its restored file) | `server/src/lifecycle.rs` |
| server | `tick_forever`: tell the lifecycle the time once a second, then run any due timetable line | `server/src/main.rs` |
| core | `Keeper::handle`: Keep in time, Undo, or Tick past the keep window's deadline | `core/src/keep.rs` |
| router | `applier::undo`, `applier::recover`: newest step first, files back before undo commands; after a crash or a panic, from the record | `packages/router/src/applier.rs` |

<!-- end of the stages -->

## A worked example: a new Wi-Fi channel

1. The owner opens `/c/wireless-network`. `Lifecycle::screen` looks through the active way,
   `hostapd`: `iw dev` first; then, once the radio `wlp3s0` is known (from the settings, or from
   `iw dev` when the settings name none), `hostapd_cli -i wlp3s0 status`, `hostapd_cli -i wlp3s0
   all_sta`, `iw dev wlp3s0 station dump` and `/etc/hostapd/wlp3s0.conf`. As a normal user
   `hostapd_cli` fails, so the page says it read from `iw` instead. The hostapd file is this way's
   own fact; the bridge it names is this way's own setting (`way_settings` in the settings file).
2. The owner picks channel 36 and presses "Check and show the plan". The form posts to
   `POST /c/wireless-network` with its CSRF token.
3. `Changes::check` accepts `channel=36` (one of the offered choices). `WirelessNetwork::take` puts
   it into a copy of the settings; `check` finds nothing wrong (36 is a 5 GHz channel, 80 MHz
   fits its block); `Hostapd::check` finds a password and a bridge.
4. `Hostapd::plan` renders the whole hostapd file (`channel=36`,
   `vht_oper_centr_freq_seg0_idx=42`, the same for `he_`) and returns one step: write
   `/etc/hostapd/wlp3s0.conf` (password marked secret), then
   `systemctl restart hostapd@wlp3s0.service`; undo: `systemctl restart hostapd@wlp3s0.service`
   after the old file is put back. `Proposal::from_way` finds both commands declared and rates the
   step high impact, because the declaration rates both the file and the restart high.
5. The browser lands on `/plans/p-...`: the sentence, the notice ("Wi-Fi devices drop for about
   5 s ..."), the file with `wpa_passphrase=(hidden)`, the restart, the undo.
6. In apply mode the owner presses Apply. The applier journals, writes the pending record, keeps
   a copy of the old file, writes the new one, restarts hostapd, and the keeper starts the keep
   window (90 seconds unless `keep_window_seconds` says otherwise). Every page now shows
   "Keep them? 87 s left".
7. The owner rejoins the Wi-Fi and presses Keep within the time. `Lifecycle::keep` writes
   `wireless-network.json` (mode 0600), then removes the pending record, and journals "kept by the
   owner". If either cannot be done, the change is undone instead and the old settings stay, so
   the machine and the settings file never disagree. If nobody presses Keep, `tick` undoes it: the
   old file goes back and hostapd restarts.

## When wickd stops before Keep (a crash or a power cut), or an apply panics

The applier wrote `pending-apply.json` (owner-only, in the state folder, by default
`/var/lib/wick/`) before every command: the plan id, the job and way ids, each step's undo
commands and the old content of every file it changed. The record can never be larger than what
can be read back: a step that would make it larger fails before its command runs.

On the next start, `Lifecycle::start` calls `applier::recover` before anything else; it finds the
way again with `registry::find_way`, undoes every step (the machine still checks each command
against the way's declaration), journals "undo, because wickd stopped before anyone pressed Keep",
and removes the record. A change nobody kept never outlives the program that was waiting for Keep.
`Lifecycle::run` does the same, at once, when the apply itself stops on a panic.

When the record cannot be used (unreadable, broken, or naming a way this wickd does not have),
nothing is guessed: it is moved to `pending-apply.unrecovered.json`, the journal says so, and
applying stays off, with the reason on every page, until the owner has checked the machine and
removed that file. The same happens when some undo commands failed.

## When an agent asks (MCP)

1. `propose` (`mcp::propose` → `Lifecycle::propose` with `Actor::Agent`): the same checks and the
   same plan as a person; the reply lists each step's impact and exact commands.
2. `apply` of a **low-impact** plan the agent proposed itself, with a token whose scope is
   `apply` and whose autonomy is `low`: it runs, and the agent may `keep` (or `undo`) it. Only one
   change is in flight at a time, and after an agent's change ends it must wait
   `agent_apply_pause_seconds` (300 by default) before applying another.
3. `apply` of a **high-impact** plan (any step whose commands the way's declaration rates high,
   such as restarting the home network or the radio, or any change to an advanced setting):
   nothing runs. `Lifecycle::apply` marks the plan "waiting for the owner", journals it, and
   returns `WaitingForOwner`. Every page shows a banner, "An agent asks to change ...".
4. The owner reads the plan and presses "Approve and apply" (`POST /plans/{id}/approve`, login and
   CSRF required; the MCP token cannot reach it). `Lifecycle::approve` runs it as the owner's.
5. Only the owner can keep it, and an agent may undo only its own changes. Every MCP tool call is
   in the journal, with the caller's address, the job or plan it names, and what happened.
