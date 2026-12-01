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
`/lifecycle`, built from `file!()` constants in each file (`SOURCE`), so it cannot drift from the
code; while a plan is in flight it marks the stage that plan has reached.

Words in **bold** are in [`GLOSSARY.md`](../GLOSSARY.md).

## The parts

| Part | Folder | Holds |
|---|---|---|
| core | `core/` (`wick-core`) | the `Job` and `Way` traits, the reach rules, plans, the keeper, screens. No input or output. |
| router package | `packages/router/` (`wick-router`) | `Concept` (a job with its ways), the jobs, the machine and its two adapters, the applier, the journal |
| server | `server/` (`wickd`) | the guard, pages, the JSON API, MCP, the server's `Lifecycle`, the tick |

## Before any stage: the guard

Every request passes `guard::gate` (`server/src/guard.rs`) first. It refuses a foreign `Host`
(421), a foreign or `null` `Origin` (403), a cross-site POST (403), and anything without a login
(pages) or the bearer token (MCP, and the API without a login). Only `/login`, `/style.css` and
`/keep.js` are public. Then the handler runs, and every handler goes through one object:
`Lifecycle` (`server/src/lifecycle.rs`), so a person and an agent meet exactly the same rules.

## The stages

### 1. Look

| Who | Function | File |
|---|---|---|
| server | `Lifecycle::look` (reuses a look younger than the `look_cache_seconds` parameter), `Lifecycle::screen` | `server/src/lifecycle.rs` |
| router | `Concept::look` → `Holding::look_with`: ask the active way's questions in rounds (at most `LOOK_ROUNDS`) | `packages/router/src/concept.rs` |
| core | `reach::check_look`: a question the way did not declare is never asked | `core/src/reach.rs` |
| way | `Way::looks`, `Way::see` | the way's file, e.g. `concepts/wireless_network/hostapd.rs` |
| router | `Machine::look` → `admit_look` (the declaration, checked again), then `Linux` runs the program (argv, clean environment, time and size limits) or reads the file; `Simulated` answers from fixtures | `packages/router/src/machine.rs`, `linux.rs`, `simulated.rs` |
| core | `screen::concept_screen`: ways, facts, form, declaration, what was read, guide | `core/src/screen.rs` |

### 2. Choose

| Who | Function | File |
|---|---|---|
| server | `pages::propose` (`POST /c/{job}`, CSRF checked) or the MCP tool `propose` (`mcp::propose`) | `server/src/pages.rs`, `server/src/mcp.rs` |
| job | `Job::fields`: what the form shows | the job's `mod.rs` |
| core | `Changes::check`, `Field::accept`: known keys, right shape, bounded length | `core/src/concept.rs`, `core/src/field.rs` |

### 3. Check

| Who | Function | File |
|---|---|---|
| job | `Job::take` (values into a copy of the settings), `Job::check` | the job's `mod.rs` |
| way | `Way::check`: what this way cannot do | the way's file |
| core | `Proposal::new`: a proposal with problems carries no plan and no settings | `core/src/concept.rs` |

### 4. Plan

| Who | Function | File |
|---|---|---|
| way | `Way::plan(old, new, seen)`: steps with a sentence, argv commands, undo commands, a notice, an impact | the way's file |
| core | `Proposal::from_way` → `reach::refused_commands`: undeclared commands, or a secret on a command line, are problems | `core/src/concept.rs`, `core/src/reach.rs` |
| server | `Lifecycle::propose`: stores the plan under a random, single-use id; `Lifecycle::plan_screen` → `screen::proposal_screen` | `server/src/lifecycle.rs`, `core/src/screen.rs` |

### 5. Apply

| Who | Function | File |
|---|---|---|
| server | `pages::act` (`POST /plans/{id}/apply`) or MCP `apply` → `Lifecycle::apply`: observe mode refuses; too-old plans refuse; another change in flight refuses; an agent's high-impact plan waits for the owner | `server/src/pages.rs`, `server/src/mcp.rs`, `server/src/lifecycle.rs` |
| core | `Keeper::handle(Event::Apply)` → `Order::RunSteps` | `core/src/keep.rs` |
| router | `applier::apply`: journal first; before each command, the pending record on disk; a copy of every file it writes or removes; on a failure, undo at once | `packages/router/src/applier.rs` |
| router | `Machine::run` → `admit_command`, then the command | `packages/router/src/machine.rs`, `linux.rs` |
| router | `Journal::note`: one line per event, secrets hidden, control characters removed | `packages/router/src/journal.rs` |

### 6. Keep, or undo

| Who | Function | File |
|---|---|---|
| server | `Lifecycle::keep`: `Keeper` says `SaveSettings`; the job's settings file is written (owner-only) and loaded; the pending record is cleared | `server/src/lifecycle.rs` |
| server | `Lifecycle::undo` (anyone may undo), `Lifecycle::tick` (once a second from the task in `server/src/main.rs`) | `server/src/lifecycle.rs`, `server/src/main.rs` |
| core | `Keeper::handle(Event::Keep { now })`, `Event::Tick { now }`: the deadline (`keep_window_seconds`, 90 s by default) | `core/src/keep.rs` |
| router | `applier::undo`: newest step first; files put back first, then undo commands; keeps going on a failure and reports it | `packages/router/src/applier.rs` |

## A worked example: a new Wi-Fi channel

1. The owner opens `/c/wireless-network`. `Lifecycle::screen` looks through the active way,
   `hostapd`: `iw dev`, then (round two, now that the radio `wlp3s0` is known) `hostapd_cli -i
   wlp3s0 status`, `hostapd_cli -i wlp3s0 all_sta`, `iw dev wlp3s0 station dump` and
   `/etc/hostapd/wlp3s0.conf`. As a normal user `hostapd_cli` fails, so the page says it read from
   `iw` instead.
2. The owner picks channel 36 and presses "Check and show the plan". The form posts to
   `POST /c/wireless-network` with its CSRF token.
3. `Changes::check` accepts `channel=36` (one of the offered choices). `WirelessNetwork::take` puts
   it into a copy of the settings; `check` finds nothing wrong (36 is a 5 GHz channel, 80 MHz
   fits its block); `Hostapd::check` finds a password and a bridge.
4. `Hostapd::plan` renders the whole hostapd file (`channel=36`,
   `vht_oper_centr_freq_seg0_idx=42`, the same for `he_`) and returns one high-impact step:
   write `/etc/hostapd/wlp3s0.conf` (password marked secret), then
   `systemctl restart hostapd@wlp3s0.service`; undo: `systemctl restart hostapd@wlp3s0.service`
   after the old file is put back. `refused_commands` finds both commands declared.
5. The browser lands on `/plans/p-...`: the sentence, the notice ("Wi-Fi devices drop for about
   5 s ..."), the file with `wpa_passphrase=(hidden)`, the restart, the undo.
6. In apply mode the owner presses Apply. The applier journals, writes the pending record, keeps
   a copy of the old file, writes the new one, restarts hostapd, and the keeper starts its 90 s.
   Every page now shows "Keep them? 87 s left".
7. The owner rejoins the Wi-Fi and presses Keep within the time. `Lifecycle::keep` saves
   `wireless-network.json` (mode 0600), loads it into the job, clears the pending record and
   journals "kept by the owner". If nobody presses Keep, `tick` undoes it: the old file goes back
   and hostapd restarts.

## When wickd stops before Keep (a crash or a power cut)

The applier wrote `pending-apply.json` (owner-only, in the state folder, by default
`/var/lib/wick/`) before every command: the plan id, the job and way ids, each step's undo
commands and the old content of every file it changed. On the next start, `Lifecycle::start`
calls `applier::recover` before anything else; it finds the way again with
`registry::find_way`, undoes every step (the machine still checks each command against the way's
declaration), journals "undo, because wickd stopped before anyone pressed Keep", and removes the
record. A change nobody kept never outlives the program that was waiting for Keep.

## When an agent asks (MCP)

1. `propose` (`mcp::propose` → `Lifecycle::propose` with `Actor::Agent`): the same checks and the
   same plan as a person; the reply lists each step's impact and exact commands.
2. `apply` of a **low-impact** plan the agent proposed itself, with a token whose scope is
   `apply` and whose autonomy is `low` (the defaults in `wickd.json`): it runs, and the agent may
   `keep` it.
3. `apply` of a **high-impact** plan (any step without `.low_impact()`): nothing runs.
   `Lifecycle::apply` marks the plan "waiting for the owner", journals it, and returns
   `WaitingForOwner`. Every page shows a banner, "An agent asks to change ...".
4. The owner reads the plan and presses "Approve and apply" (`POST /plans/{id}/approve`, login and
   CSRF required; the MCP token cannot reach it). `Lifecycle::approve` runs it as the owner's.
5. Only the owner can keep it: the agent's `keep` is refused. Anyone, the agent included, may
   `undo`. Every MCP call is in the journal.
