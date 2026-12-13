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
exactly what the list makes. A third, `every_function_the_lifecycle_prose_names_is_in_the_code`,
checks that every function the prose around the tables names is a real one. When you move or rename a
function, change `PLACES`, run the tests, and paste the tables the failing test prints (or run
`WICK_WRITE_DOCS=1 cargo test -p wickd` and review the diff).

This page is the map. For the long walk (the order of the calls, which thread runs each, which
lock is held, how a request passes the guard, and who owns each value), read the engineer's
manual: [`docs/engineering/working.md`](engineering/working.md) and
[`docs/engineering/ownership.md`](engineering/ownership.md).

The "each job" and "each way" functions (`Job::fields`, `Job::take`, `Job::check`, `Way::looks`,
`Way::see`, `Way::check`, `Way::plan`) have no default in core: every job and every way writes
them in its own file, even when there is nothing to do (an empty form, an empty plan), so each
row points at real code.

Words in **bold** are in [`GLOSSARY.md`](../GLOSSARY.md).

## The parts

| Part | Folder | Holds |
|---|---|---|
| core | `core/` (`wick-core`) | the `Job` and `Way` traits, the reach rules and impact, plans, the keeper and the stages, screens. No input or output. |
| router package | `jobs/` (`wick-router`) | `Concept` (a job with its ways), the jobs, the machine and its two adapters, the applier, the journal |
| server | `server/` (`wickd`) | the guard, TLS, pages, the JSON API, MCP, backups as files, the server's `Lifecycle`, the list of places, the two ticks, the boot runs (`wickd apply-kept`) and the root helper (`wickd helper`) |

## The layers: what may call what

From the bottom. Each layer names only the layers below it, so a module can be read knowing only
what is below it. Between a job, the programs and the machine there are three sentences: **a job
asks and reads, a program's file says how, the machine does it.** A job builds a `Look` or a
`Command` by calling its program's file; the concept hands the looks to the machine and the
answers back; only the applier hands a plan's commands to the machine.

| Layer | Where | May name | Never |
|---|---|---|---|
| 1. The words | `core/` (`declare.rs` is its lowest file: what a way declares and asks) | nothing above it | a file, a clock, the network, a program |
| 2. Programs | `jobs/src/programs/`: one file a program: what may be asked of it, how its answer is read, how its commands are built | core, and the checked value types `net` and `clock` | a job; a shared module; input or output (`wickd.rs` only, A91) |
| 3. Shared facts | `net`, `address_plan`, `firewall`, `board/` | core, programs | a job |
| 4. A job and its ways | `jobs/src/jobs/<job>/` | core, programs, shared facts, its own folder | another job (A33); the machine, the applier, the journal; the registry; a clock |
| 5. The concept and the registry | `concept.rs`, `registry.rs` | layers 1 to 4 | the machine: a look is handed in |
| 6. The machine, the applier, the journal | `machine.rs`, `linux.rs`, `simulated.rs`, `applier.rs`, `journal.rs` | core, programs | a job |
| 7. The server | `server/` | everything below | a job's own module, except through the registry and the concept; running a command, except through the lifecycle and the root helper; a circle among its own modules |

The test that holds this is `server/src/structure.rs` (the code rule's nine numbers: sizes,
circles, one step a function, nothing written twice, a way's order, the layers, and the
lifecycle driven only from inside `server/src/lifecycle.rs`). What breaks a rule today is a
row of its list `KNOWN`, each with the ticket that will remove it; the list can only shrink.
[`docs/writing-a-job.md`](writing-a-job.md), section 3.1, says the rule as a job's writer
follows it.

## Who runs what on the board

One program, `wickd`, runs as two services (architecture A44, A63):

- **wickd** (`wickd.service`) runs as the user `wick`, with no root powers. It answers the pages,
  the JSON API and MCP, and it holds the `Lifecycle`.
- **The root helper** (`wick-helper.service`, `wickd helper`, in `server/src/helper.rs`) runs as
  root and faces no network. It listens only on a Unix socket, `/run/wick/helper.sock` (mode
  0660, group `wick`).

Every question a look asks and every command or file write a plan runs goes from the machine
(`jobs/src/linux.rs`) to the helper, one JSON line each way. `helper::answer` finds the
asking way in the helper's own compiled-in list, checks the request against that way's
declaration (the program and the shape of its arguments, or the file's path), and refuses content
that would make root run something, read a file of someone's choosing or let someone in as root
(`helper_content::content_problem`, read the way each program reads its file: a systemd unit,
dnsmasq, sysctl, SSH, rsyslog, hostapd and nftables files; `command_problem`: an upgrade names
packages, never a file). It journals every change first (nothing runs if the line cannot be
written), runs argument lists only, never a shell line, and reads and writes files only through
links root made (`helper_files.rs`). So a bug in the part that faces the network cannot run a
program of its choosing as root. The helper reads no file of wick's to start: its limits are on
its own command line. On a laptop, or with no `helper` set, wickd runs the commands itself.

At boot the order is: wick's first guard (`wick-first-guard.service`, root, `nft -f` of the
smaller fallback guard then of `/usr/lib/wick/first-guard.nft` over it, nothing of wick's read;
NetworkManager waits for it but never needs it, so Tailscale always comes up); the
helper; then `wickd apply-kept --stage before-network` (the gatekeeper's kept table over the
first guard in every mode, then, in apply mode, the other kept firewall tables, before any
connection is up); then `wickd apply-kept --stage after-network` (the rest the kernel forgot,
apply mode only); then wickd. Both stages run as `wick` through the helper (`apply_kept` in the
Apply stage below; `server/src/boot.rs`).

## Before any stage: the guard

**TLS first.** When wickd listens on anything but loopback, it speaks HTTPS only (architecture
A25). At start, `tls::served` (`server/src/tls.rs`) loads the owner's certificate, or makes a
self-signed one the first time and keeps it. TLS 1.3 and 1.2 only.

Then each new connection is checked before any request is read. Its address must be allowed to
connect at all (`Peers::allows`: loopback, the home networks wickd listens on, and Tailscale
when wickd listens there); any other is closed as it opens. It takes one of its address's few
slots (`Slots`); more are closed as they open.

Then every request passes `gate::gate` (`server/src/gate.rs`). Its body must arrive whole
within `body_timeout_seconds` (else 408). The guard refuses a foreign `Host` (421), a foreign or
`null` `Origin` (403), a cross-site POST (403), and anything without a login (pages) or the bearer
token (MCP, and the API without a login). Only `/login`, `/style.css` and `/keep.js` are public.
Logins and tokens have their own limits, per address and overall. Then the handler runs.

Every handler goes through one object: `Lifecycle` (`server/src/lifecycle.rs`), so a person and an
agent meet exactly the same rules. The web server's own thread never waits for it: a handler looks
first and reads the lifecycle on a blocking thread (architecture A45; the Look stage below).

## The stages

<!-- stages: made by markdown() in server/src/places.rs; a test checks this part -->
### 1. Look

Read what the machine is doing now, through the active way. Only the questions the way declared are asked.

| Who | Function | File |
|---|---|---|
| server | `Lifecycle::look`, `Lifecycle::screen_with`: reuse a look younger than look_cache_seconds, or look again; draw the page | `router/server/src/lifecycle.rs` |
| core | `Way::in_use`, `Way::runs_here`, `Way::adopt`: at a first start: the way whose own work runs is adopted (a positive claim), else the first that can run here; its settings are read back from the machine | `router/core/src/job.rs` |
| server | `Lifecycle::adopt_one`: on a first start, a job with no settings file is adopted from what runs when it is first looked at, or by the next call once wickd listens: nothing is asked of the machine before it serves (BD-06) | `router/server/src/lifecycle.rs` |
| server | `adopt_in_background`: once wickd listens, adopt the jobs a first start left, one job per turn of the lock | `server/src/main.rs` |
| server | `look_first`: before a page or a tool takes the lifecycle, look first, off the web server's thread, one look per job at a time | `router/server/src/wick.rs` |
| server | `Lifecycle::order_look`, `Lifecycle::take_look`: a copy of the job looks with nothing locked; its answers are handed back to the job (dropped if the settings changed meanwhile) | `router/server/src/lifecycle.rs` |
| router | `Concept::look`: ask the active way's questions, in rounds (at most LOOK_ROUNDS) | `router/jobs/src/concept.rs` |
| server | `health::round`: the health tick: ask the armed checks' probes through the machine when due, count them with the up/down rule, write the results file | `router/server/src/health.rs` |
| core | `reach::check_look`: a question the way did not declare is never asked | `router/core/src/reach.rs` |
| each way | `Way::looks`, `Way::see`: what to read; what the answers mean for the job, and for the way alone | the way's file |
| server | `table_screen`, `list_screen`: the state view (/state): every table wick keeps or reads; the list asks the machine nothing, a machine table asks its question as an active way that declared it, or takes what a look read lately | `router/server/src/state/page.rs` |
| router | `Machine::look`, `machine::admit_look`: the declaration checked again, then Linux runs the program or reads the file (simulated: the recordings) | `router/jobs/src/machine.rs` |
| server | `backups::download`: GET /backups/{name}: a kept backup as a file, read through the backup job's own way; the owner's only | `router/server/src/backups.rs` |
| core | `screen::job_screen`: ways, facts, form, declaration with each change's impact, what was read, guide | `router/core/src/screen.rs` |

### 2. Choose

The owner (on a page) or an agent (through MCP) changes the settings. Every typed value is checked for shape first.

| Who | Function | File |
|---|---|---|
| server | `pages::propose`: POST /c/{job}, with its CSRF token | `router/server/src/pages.rs` |
| server | `mcp::propose`: the MCP tool propose | `router/server/src/mcp.rs` |
| server | `backups::upload`: POST /backups: a backup file from this computer, only proposed as the backup job's "add the pasted backup"; the owner's only, with its CSRF token | `router/server/src/backups.rs` |
| server | `dropin::upload`, `dropin::import`, `dropin::for_agent`: POST /import/dd-wrt and the MCP tool import_dd_wrt: DD-WRT's settings read into each job's form, then each job proposed as if typed on its page; the owner's only (with its CSRF token), or an agent's plans | `router/server/src/dropin.rs` |
| each job | `Job::fields`, `Job::take`: what the form shows; put the typed values into a copy of the settings | the job's `mod.rs` |
| core | `Changes::check`: known keys only, the last value of a repeated key | `router/core/src/field.rs` |
| core | `Field::accept`: the right shape and a bounded length, one spelling per kind | `router/core/src/field.rs` |

### 3. Check

The job and the way list problems in plain words. A plan with problems cannot run.

| Who | Function | File |
|---|---|---|
| router | `Concept::propose`: the job's and the way's checks, then the way's plan; choosing another way is a handover plan (old way's stop, new way's start) | `router/jobs/src/concept.rs` |
| router | `Concept::handover_targets`, `Concept::not_offered_notes`: the ways the active one may hand the job to (both take part in handovers and can run here), and every other way named with why it is not offered | `router/jobs/src/concept.rs` |
| each job | `Job::check`: rules for every way | the job's `mod.rs` |
| each way | `Way::check`: what this way cannot do | the way's file |
| core | `Proposal::new`: a proposal with problems carries no plan and no settings | `router/core/src/job.rs` |

### 4. Plan

The way writes the steps: a sentence, the exact commands and how to undo them. Core rates each step's impact from the way's declaration.

| Who | Function | File |
|---|---|---|
| core | `Way::stop`, `Way::start`, `Proposal::handover`: a handover: the old way's stop steps (its own work off the machine), then the new way's start plan, each under its own declaration, as one plan undone newest step first | `router/core/src/job.rs` |
| each way | `Way::plan`: steps: a sentence, argv commands, undo commands, a notice | the way's file |
| core | `Proposal::from_way`, `Proposal::changing_advanced`: rate each step from the declaration; a changed advanced setting is high impact | `router/core/src/job.rs` |
| core | `reach::refused_commands`, `reach::impact_of`: undeclared commands and secrets on command lines are problems; a command's impact is its declared change's | `router/core/src/reach.rs` |
| server | `Lifecycle::propose`, `Lifecycle::plan_screen`: a random, single-use, short-lived plan id; the plan page | `router/server/src/lifecycle.rs` |
| core | `screen::proposal_screen`: every step, its impact, its commands and its undo; Apply, Approve or why not | `router/core/src/screen.rs` |
| server | `schedule::lines`, `schedule::preview`: a schedules plan: what each timetable line would run, shown for the owner to approve by keeping it | `router/server/src/schedule.rs` |

### 5. Apply

The steps run through the machine, in order. A copy of every file is kept first; a failure undoes everything at once.

| Who | Function | File |
|---|---|---|
| server | `pages::apply`, `pages::act`: POST /plans/{id}/apply (and /approve), with its CSRF token | `router/server/src/pages.rs` |
| server | `confirm::confirm_page`: a high-impact plan from a page asks for the password again unless the login is fresh (reauth_window_minutes) | `router/server/src/pages/confirm.rs` |
| server | `Guard::fresh`, `Guard::confirm`: is the login fresh; check the password again, counted like a login attempt | `router/server/src/guard.rs` |
| server | `mcp::apply`: the MCP tool apply | `router/server/src/mcp.rs` |
| server | `schedule::tick`, `schedule::run`: a due timetable line: approved, clock synced, its plan within what was approved; then applied and kept as the clock | `router/server/src/schedule.rs` |
| server | `apply_kept`, `put_back_guard`, `put_back_table`, `put_back`: at boot, as the user wick through the root helper, after wick-first-guard.service loaded the first guard as root: before the network, load the guard's kept table over it in every mode (the first guard stays when there is none, it will not load, or its settings cannot be used; only without_wicks_firewall takes it down), then, in apply mode, each other kept firewall table; after the network, in apply mode, plan the rest from kept settings and apply and keep what differs, as wickd at boot; a job whose settings file cannot be used is left out | `router/server/src/boot.rs` |
| server | `Lifecycle::apply`, `Lifecycle::may_run`, `Lifecycle::run`: mode, blocking problems, age, one change at a time, the agent's rules (its own token's plans only); in apply mode a high-impact plan waits until the gatekeeper's table runs, unless without_wicks_firewall; a panic is undone from the record | `router/server/src/lifecycle.rs` |
| core | `Keeper::handle`: Apply, then Applied or ApplyFailed | `router/core/src/keep.rs` |
| router | `applier::apply`: journal first; the undo record before each command; a copy of each file; undo at once on a failure | `router/jobs/src/applier.rs` |
| router | `Machine::run`, `machine::admit_command`: the declaration checked again, then the command | `router/jobs/src/machine.rs` |
| server | `helper::answer`: on the board, the root helper (wick-helper.service) runs it: it finds the asking way in its own compiled-in list, checks the command or file against that way's declaration, journals each change first (nothing runs if it cannot), runs argument lists only | `router/server/src/helper.rs` |
| server | `content_problem`, `command_problem`: the root helper refuses content that would make root run something, read a file of someone's choosing or let someone in as root, read the way the program reads it, and an upgrade that names a file | `router/server/src/helper_content.rs` |
| router | `read_without_links`, `write_without_links`, `remove_without_links`, `untrusted_link_on_the_way`: wickd and the root helper read, write and remove files only through links root made in folders only root can change; a write holds its folder open, so a folder swapped for a link cannot send it elsewhere | `router/jobs/src/no_links.rs` |
| router | `Journal::note`: one line per event, secrets hidden, each line chained to the one before by its hash, the file rotated at its size limit | `router/jobs/src/journal.rs` |

### 6. Keep or undo

The owner has a short time to press Keep. Without it, every step is undone, newest first.

| Who | Function | File |
|---|---|---|
| server | `Lifecycle::keep`, `Lifecycle::undo`, `Lifecycle::tick`: Keep saves the settings and removes the record, or undoes the change if it cannot; Undo; the deadline | `router/server/src/lifecycle.rs` |
| server | `Lifecycle::finish_keep`: save the settings; a kept schedules plan becomes the lines' approvals (a kept restore changes no kept settings: each job's own plan uses its restored file) | `router/server/src/lifecycle.rs` |
| server | `tick_forever`: tell the lifecycle the time once a second, then run any due timetable line and sum the wrong passwords of a minute that is over; once a minute, put back what a watched job kept and the kernel lost (boot::put_back_watched: traffic shaping's queues on a new ppp0) | `server/src/main.rs` |
| core | `Keeper::handle`: Keep in time, Undo, or Tick past the keep window's deadline | `router/core/src/keep.rs` |
| router | `applier::undo`, `applier::recover`: newest step first, files back before undo commands; after a crash or a panic, from the record | `router/jobs/src/applier.rs` |

<!-- end of the stages -->

## Each job, step by step

Every job does every step in a function of its own, in the same order. A way's look is its
`Way::looks` and `Way::see`, and its plan is its `Way::plan`, in each way's file; the job's
form, check and page are its `Job::fields`, `Job::take`, `Job::check` and `Job::page`, which
either do the work in place or hand it to one function, named here. "Where it departs" names
what does not yet follow the names and the order of
[`docs/writing-a-job.md`](writing-a-job.md), section 3.1; sizes over the limits are in
`KNOWN` in `server/src/structure.rs`. The table is made from the jobs' own files by
`the_job_steps_table_matches_the_code` in `server/src/places.rs`, which fails when the two part
ways (`WICK_WRITE_DOCS=1 cargo test -p wickd` writes it afresh).

<!-- jobs: made by job_steps() in server/src/places.rs; a test checks this part -->
| Job | Ways | Choose (`Job::fields`, `Job::take`) | Check (`Job::check`) | Show (`Job::page`) | Where it departs |
|---|---|---|---|---|---|
| access-rules | `nftables` | in place, in place | in place | `page` | nothing |
| address-pool | `dnsmasq`, `nm_shared` | in place, in place | `check_settings` | `draw_page` | the page is `draw_page`; the check is `check_settings`; `dnsmasq.rs`: `start`, `stop` out of the trait's order; `nm_shared.rs`: `plan` out of the trait's order |
| address-sharing | `nm_shared`, `wick_table` | in place, in place | in place | `page` | `nm_shared.rs`: `plan` out of the trait's order; `wick_table.rs`: `plan` out of the trait's order |
| admin-access | `wickd` | in place, in place | `check_ssh` | `draw_page` | the page is `draw_page`; the check is `check_ssh`; `wickd.rs`: `in_use` out of the trait's order |
| backup | `gpg`, `plain` | in place, in place | `check_settings` | `draw_page` | the page is `draw_page`; the check is `check_settings` |
| blocklist | `dnsmasq_hosts` | in place, in place | in place | `draw_page` | the page is `draw_page` |
| board | `kernel` | in place, in place | in place | `page` | nothing |
| devices | `neighbours` | in place, in place | in place | `page` | nothing |
| diagnostics | `tools` | in place, in place | in place | `draw_page` | the page is `draw_page` |
| door-forwarding | `nftables` | in place, in place | `check` | `page` | nothing |
| gatekeeper | `nftables` | in place, in place | in place | `page` | nothing |
| guest-network | `nftables` | in place, in place | in place | `page` | nothing |
| health-checks | `native` | in place, in place | `check_settings` | `draw_page` | the page is `draw_page`; the check is `check_settings` |
| home-network | `nm_bridge`, `routed` | in place, in place | `check` | `page` | nothing |
| hosting | `nm_dnsmasq_curl` | in place, in place | `check_settings` | `draw_page` | the page is `draw_page`; the check is `check_settings` |
| ipv6 | `nm_dnsmasq` | in place, in place | `check` | `page` | nothing |
| load-balancing | `route_metric` | in place, in place | `check` | `page` | nothing |
| name-lookup | `resolved_dot`, `upstream` | in place, in place | `check_settings` | `draw_page` | the page is `draw_page`; the check is `check_settings` |
| road-map | `iproute2` | in place, in place | `check` | `page` | nothing |
| road-rules | `iproute2_rules` | in place, in place | `check` | `page` | nothing |
| schedules | `systemd_timers`, `wickd_clock` | in place, in place | in place | `draw_page` | the page is `draw_page` |
| software | `apt` | in place, in place | in place | `draw_page` | the page is `draw_page` |
| system | `systemd` | in place, in place | `check_settings` | `draw_page` | the page is `draw_page`; the check is `check_settings` |
| time-server | `chrony` | in place, in place | in place | `page` | nothing |
| traffic-shaping | `cake`, `htb_fq_codel` | in place, in place | `check_settings` | `draw_page` | the page is `draw_page`; the check is `check_settings` |
| tunnel | `tailscale`, `wireguard_nm` | in place, in place | in place | `page` | `tailscale.rs`: `stop` out of the trait's order |
| uplink | `cable`, `pppoe`, `wifi_client` | in place, in place | `check` | `page` | nothing |
| usage | `link_counters`, `nft_counters` | in place, in place | in place | `page` | `nft_counters.rs`: `plan` out of the trait's order |
| wireless-network | `hostapd`, `nm_hotspot` | `fields`, `take_changes` | in place | `page` | `hostapd.rs`: `tuning` out of the trait's order |
<!-- end of the jobs -->

## A worked example: a new Wi-Fi channel

1. The owner opens `/c/wireless-network`. The page looks first (`look_first`): a copy of the job,
   made by `Lifecycle::order_look`, looks through the active way with nothing locked, and
   `Lifecycle::take_look` hands the answers back. Then `Lifecycle::screen_with` draws the page from
   them. The look asks the way `hostapd`: `iw dev` first; then, once the radio `wlp3s0` is known (from the settings, or from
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
6. In apply mode the owner presses Apply. The plan is high impact, so it runs only while the
   gatekeeper's table runs on the machine (or `wickd.json` says `without_wicks_firewall`); until
   then its Apply is off, with the reason (`Lifecycle::may_run`, architecture A38). The applier
   journals, writes the pending record, keeps a copy of the old file, writes the new one, restarts
   hostapd, and the keeper starts the keep window (90 seconds unless `keep_window_seconds` says
   otherwise). Every page now shows "Keep them? 87 s left".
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
2. `apply` of a **low-impact** plan its own token proposed (a plan belongs to the token that
   proposed it, architecture A46), with a token whose scope is `apply`, while `wickd.json`'s `mcp_autonomy` is `low` (the default; `none` makes every plan wait for the owner): it runs, and the agent may `keep` (or `undo`) it. Only one
   change is in flight at a time, and after an agent's change ends it must wait
   `agent_apply_pause_seconds` (300 by default) before applying another.
3. `apply` of a **high-impact** plan (any step whose commands the way's declaration rates high,
   such as restarting the home network or the radio, or any change to an advanced setting):
   nothing runs. `Lifecycle::apply` marks the plan "waiting for the owner", journals it, and
   returns `WaitingForOwner`. Every page shows a banner, "An agent asks to change ...".
4. The owner reads the plan and presses "Approve and apply" (`POST /plans/{id}/approve`, login and
   CSRF required; the MCP token cannot reach it). `Lifecycle::approve` runs it as the owner's.
5. Only the owner can keep it, and an agent may keep or undo only the low-impact changes its own
   token applied. Every MCP tool call is
   in the journal, with the caller's address, the job or plan it names, and what happened.
