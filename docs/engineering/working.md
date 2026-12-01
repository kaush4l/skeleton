# The whole working, end to end

This page follows the program from its first line to a change that is kept on the router,
and names the function and the file at every step, in the order they run. Read it with the
code open beside you. `Type::method` means a method of that type (it may be private);
`module::function` means a function of that module's file. A test checks that every such
name in this folder is a real `fn` in the file of that type or module.

[`docs/lifecycle.md`](../lifecycle.md) is the short map of the same stages, made from
`PLACES` in `server/src/places.rs`. This page is the long walk: who calls whom, which lock is
held, which thread runs it.

Contents:

1. [Who runs what](#1-who-runs-what)
2. [Start: from `main` to a listening server](#2-start-from-main-to-a-listening-server)
3. [One request through the guard](#3-one-request-through-the-guard)
4. [One owner's change, stage by stage](#4-one-owners-change-stage-by-stage)
5. [A handover: moving a job to another way](#5-a-handover-moving-a-job-to-another-way)
6. [One agent's change, through MCP](#6-one-agents-change-through-mcp)
7. [Crash and panic recovery](#7-crash-and-panic-recovery)
8. [The journal](#8-the-journal)
9. [The background tasks](#9-the-background-tasks)
10. [Boot: putting back what was kept](#10-boot-putting-back-what-was-kept)
11. [Install: `wickd install`](#11-install-wickd-install)

## 1. Who runs what

One binary, `wickd`, is started in four ways on the board (architecture A44, A63):

| Started as | User | What it does | Code |
|---|---|---|---|
| `wick-first-guard.service` | root | `nft -f` of the fallback guard, then of `/usr/lib/wick/first-guard.nft`; reads nothing of wick's | the install's unit, not wickd |
| `wickd helper` (`wick-helper.service`) | root | answers one JSON line per request on `/run/wick/helper.sock`, after checking it against the asking way's declaration | `helper::serve`, `helper::answer` in `server/src/helper.rs` |
| `wickd apply-kept --stage before-network`, then `--stage after-network` | wick | puts back what the owner kept, through the helper, then exits | `apply_kept_once` in `server/src/main.rs`, `boot::apply_kept` |
| `wickd` (`wickd.service`) | wick | the pages, the JSON API, MCP, the lifecycle, the ticks | `serve_forever` in `server/src/main.rs` |

`main` (`server/src/main.rs`) reads the words with `cli::parse` (`server/src/cli.rs`) and
picks one: `Command::Serve` goes to `serve_forever`, `Command::ApplyKept` to `apply_kept_once`,
`Command::Helper` to `helper::serve`; `wickd password`, `wickd token`, `wickd check`,
`wickd install`, `wickd reset`, `wickd version`, `wickd wake` and `wickd usage-snapshot` do
one thing and stop (`set_password`, `make_token`, `reset_everything`; `install::main`,
section 11). A word a job adds (`registry::JOB_COMMANDS`: `blocklist-summary`,
`blocklist-build`) goes to that job's own command. An error is one sentence on standard
error and exit code 1.

On a laptop, with `--machine simulated`, there is no helper and no boot run: the
simulated machine (`Simulated::showcase`, `packages/router/src/simulated.rs`) answers from
outputs recorded on the board and records the commands it is asked to run.

## 2. Start: from `main` to a listening server

`serve_forever` does the start in two parts, cheap first, so the doors open within a moment
even on a first start that must look at every job (judging BD-06).

**The cheap part, `prepare`:**

1. `settings_folder`: `--settings`, else `/etc/wick` (Linux) or a temporary folder (simulated).
2. `Config::load` (`server/src/config.rs`) reads `wickd.json`: the mode, the tokens'
   hashes, the listen addresses, the server's parameters (`Tuning`). A file that cannot be
   read stops wickd with the reason; wickd never guesses a setting.
3. The mode: `--mode`, else `wickd.json`, else **observe** (look and plan, never apply).
4. The state folder (journal, pending record): `folders_problem` and `state_folder_problem`
   say when it is not usable; apply mode needs it, observe mode warns and goes on.
5. The machine, a `Box<dyn Machine>`: `Linux::new` with `Powers::Helper(socket)` when a
   helper is set, else `Powers::Own`; or `simulated_machine`. The board's build has no
   simulated machine at all (it is compiled out, judging WB2-16).

**Listen early:** `listen::read` asks the machine which connection holds each address,
`listen_addresses` refuses any address the internet could reach (the listen rule,
architecture A7), and `open_listeners` binds the sockets. A browser that knocks now waits in
the kernel's queue.

**The slow part, `start_prepared`:**

1. `load_layouts`: the three built-in menus and the owner's own layout files.
2. `Rules`: the lifecycle's numbers (keep window, plan lifetime, look cache, the agent's
   autonomy and pause, `without_wicks_firewall`), read once from `wickd.json`.
3. `open_journal`: `secrets::journal_key` (made on the first start, kept owner-only),
   `Journal::in_file`, `Journal::keeping_files_for`, `Journal::with_chain` with
   `secrets::keyed_chain`.
4. `Pending::in_file`: where the undo record of a change in flight lives
   (`<state>/pending-apply.json`).
5. `Lifecycle::start` (`server/src/lifecycle.rs`), which calls `Lifecycle::begin`:
   - `registry::built` makes one `Concept` per job, each a job with its ways
     (`packages/router/src/registry.rs`);
   - `applier::recover` undoes a change a crash left un-kept (section 7), and
     `Lifecycle::after_recovery` turns applying off when that could not be done fully;
   - for each concept: `Concept::probe` asks `Machine::has` for every need of every way (a
     way with a need missing cannot be active); `read_own` reads `<job id>.json`
     (owner-only, at most 256 KiB) and `Concept::load` checks it (`Job::check_file`, the
     way it names, the way's own settings). A file that cannot be used stops the start: the
     owner fixes it, wickd does not guess. A job with no file yet goes on the `unadopted`
     list: nothing is asked of the machine before wickd listens.
6. `Lifecycle::keep_approvals_in`: the schedules' approvals.

**Then the server's own parts:** `listen::publish_names` (the names wickd answers to, for
name lookup), the `Limits` of the guard, `listen::peers` (who may connect at all), TLS when
any listen address is not loopback (`tls::given` for the owner's certificate, else
`tls::served` makes a self-signed one the first time and keeps it; `guard::serve_over_tls`),
`Guard::new` with the tokens and the password hash, `Guard::with_journal`. Everything a
handler may reach is put in one `Wick` value inside `web::Data` (an `Arc`, see
[ownership.md](ownership.md)). `pages::layout_mistakes_found` checks the owner's layouts once.

**Then the runtime:** `actix_web::rt::System::new().block_on(...)` starts the async
runtime on this thread and spawns three tasks: `tick_forever` (once a second),
`health::health_forever` (when an armed check is due) and `adopt_in_background` (a first
start only). More are spawned later, each small: a lateness sampler per worker, a send
watcher per connection, and an auto check when the health tick asks for one (section 9). `HttpServer::new(move || app(shared.clone(), request_limit))` builds the routes
(`app`), with `on_connect` calling `Slots::on_connect` for every new connection; the
listeners are attached (with rustls when TLS is on), `announce` prints where wickd serves,
and `server.run()` serves until wickd is stopped. One worker thread by default
(`workers`, architecture A20).

```mermaid
sequenceDiagram
    autonumber
    participant M as main (main.rs)
    participant P as prepare
    participant L as listen.rs
    participant S as start_prepared
    participant LC as Lifecycle::begin
    participant A as applier::recover
    participant R as registry::built
    participant RT as actix runtime
    M->>M: cli::parse
    M->>P: serve_forever
    P->>P: Config::load, mode, Linux::new or simulated_machine
    M->>L: listen::read, listen_addresses, open_listeners
    M->>S: start_prepared
    S->>S: load_layouts, Rules, open_journal, Pending::in_file
    S->>LC: Lifecycle::start
    LC->>R: one Concept per job
    LC->>A: undo a change nobody kept
    LC->>LC: Concept::probe, read_own, Concept::load (or unadopted)
    M->>M: tls::served, Guard::new, Wick in web::Data
    M->>RT: spawn tick_forever, health_forever, adopt_in_background
    M->>RT: HttpServer::new(app), on_connect Slots::on_connect, run
```

**A first start** (no settings files): `adopt_in_background` calls `Lifecycle::adopt_one`
on the blocking pool, one job per turn of the lock, until none is left. Each
`Lifecycle::adopt_now` runs `Concept::adopt` (look through the way found running, then
`Way::adopt` turns what it saw into settings, so nothing changes until the owner changes it)
and saves the file with `write_private` (mode 0600). A page asked for meanwhile adopts its
own job at once (`Lifecycle::look` calls `Lifecycle::adopt_now` first).

## 3. One request through the guard

Every connection and every request passes the same doors, in this order, before any
handler runs:

1. **The connection opens.** `Slots::on_connect` (`server/src/guard.rs`) finds the peer's
   address, `Slots::take` checks `Peers::allows` (loopback, the home networks wickd listens
   on, Tailscale when wickd listens there) and the address's free slots
   (`connections_per_address`), and once all but `connections_kept_free` of
   `most_connections` are open, gives an address that already holds one no more (BB-14). Otherwise the socket is shut at once (`close_now`). The
   `Slot` is put in the connection's extensions; when the connection ends, the `Slot` is
   dropped and `Drop for Slot` gives the place back.
2. **TLS** (when on): rustls with the graviola provider, TLS 1.3 and 1.2 only.
3. **The steady layer.** `steady::steady` (`server/src/steady.rs`, A147) is the
   outermost middleware: `app` wraps it last. It refuses too big a head at once (414 or
   431) and a Content-Length over `request_limit_kib` (413), before anyone is known. It
   cuts an answer not ready in `answer_time_seconds` with 503, turns a panic in a handler
   into a 500 with the same headers, and keeps each answer's time by kind (pages, API, MCP,
   files, logging in). `Sent` then closes a connection whose answer is not taken within
   `answer_send_seconds`. A request that said it sends a body (chunked, or a length above
   0) whose body was not read to its end (refused first, or never finished: no
   `gate::BodyRead` in its extensions) is answered with `Connection: close`, and its
   socket is shut `disconnect_timeout_seconds` after the answer was handed over (BB-13,
   A183). The rest of such a body cannot be told from a next request, and a chunked one
   may never end.
4. **The request.** `gate::gate` is the next middleware, inside the steady layer. It calls
   `Guard::admit`:
   a foreign `Host` is 421, a foreign or `null` `Origin` 403, a cross-site POST 403; a page
   needs a login session (cookie), MCP and the API need the bearer token
   (`Guard::check_token`: the token's first characters pick its entry, then the token is verified against that entry's Argon2id hash), counted per address and
   per token. Only `/login`, `/style.css` and `/keep.js` are public. Then
   `gate::whole_body_in_time` reads the body within `body_timeout_seconds` and at most
   `request_limit_kib`, so a slow sender cannot hold a connection; only the logged-in
   owner's DD-WRT import (`POST /import/dd-wrt`) may send up to `gate::IMPORT_MOST` (1 MiB of
   settings and the form around it). `steady.rs`'s head check, which runs before anyone is
   known, lets a Content-Length that large through for that one path and refuses any other
   over `request_limit_kib` at once (413); the guard then says who may send it. A refusal
   comes in the asker's shape (`refused::answer`): JSON-RPC at `/mcp`, `{"error"}` under
   `/api/`, and for a person a page (`refused::bare_refusal`), never a bare line. The visitor
   (`Visitor::Owner` with its session and CSRF token, or the agent) goes into the request's
   extensions, and every response gets the hardening headers.
5. **A job's page looks first.** `look_before_job_pages` (the next middleware) runs only
   for `/c/<job>` and only for the owner: it calls `Wick::look_first` on the blocking pool
   (section 4, Look), so the page's own handler finds a fresh look and runs no command while
   it holds the lifecycle.
6. **The handler**: `pages` (HTML), `api` (JSON, read-only), `mcp` (agents), `account`,
   `backups`, `new_end`, `graphs`, `concepts`, `dropin`, `monitor`, `steady` (`/api/wickd`)
   and `look` (`/skins/{name}`). Every handler that touches a job goes through the one
   `Lifecycle`, so a person and an agent meet exactly the same rules.

A handler is an `async fn`, run by the one worker thread. It must never wait for the
lifecycle's lock or run a command on that thread: that would stop every other page. So all
such work is wrapped in `web::block` (through `pages::blocking`), which runs the closure on
actix's blocking pool and hands back the result (architecture A45).

## 4. One owner's change, stage by stage

The example: the owner opens a job's page, changes one setting, reads the plan, applies it
and presses Keep. The stages are the same for every job (`Stage::ALL` in `core/src/keep.rs`).

### 4.1 Look

```mermaid
sequenceDiagram
    autonumber
    participant B as Browser
    participant MW as look_before_job_pages
    participant W as Wick::look_first (blocking pool)
    participant LC as Lifecycle (Mutex)
    participant C as LookOrder copy (no lock)
    participant MA as Machine
    participant H as root helper
    B->>MW: GET /c/{job}
    MW->>W: web::block
    W->>W: Wick::turn_to_look (one look per job)
    W->>LC: lock, Lifecycle::order_look, unlock
    LC-->>W: LookOrder (a fresh Concept with the same settings, Arc of the machine)
    W->>C: LookOrder::run
    loop at most LOOK_ROUNDS rounds
        C->>C: Way::looks (new questions only)
        C->>C: Said::ask (an answer read lately is taken, not asked again)
        C->>MA: Machine::look (reach::check_look first)
        MA->>H: one JSON line (Linux, Powers::Helper)
        H-->>MA: the answer
        C->>C: Way::see
    end
    W->>LC: lock, Lifecycle::take_look, unlock
    MW->>LC: pages::job_page: lock, Lifecycle::screen_with
    LC->>LC: Lifecycle::look (uses the handed look), Concept::page, screen::job_screen
    LC-->>B: html::node draws the Node tree
```

1. `Wick::look_first` (`server/src/wick.rs`) asks `Wick::turn_to_look` for this job's
   turn. The `looking` set (behind its own small `Mutex`) holds the jobs being looked at; a
   second request for the same job waits on the `look_done` `Condvar` and uses the first
   one's answers. The turn is a `LookTurn` value: when it is dropped, `Drop for LookTurn`
   removes the job from the set and wakes the waiters, even if the look panicked.
2. `Lifecycle::order_look` (under the lifecycle's lock, briefly) returns `None` when a
   look younger than `look_cache_seconds` (2 s), or one handed in and not yet used, can be
   reused. Otherwise it builds a **copy** of the job: a fresh `Concept` from
   `registry::one`, `Concept::probe` with the same missing needs, `Concept::load` with the
   same settings text, an `Arc` clone of the machine and of `Said`, and the look's terms
   (`Said::asking`: answers younger than `look_cache_seconds` will do). The lock is
   released when `order_look` returns.
3. `LookOrder::run` looks with **no lock held**: `Concept::look_shared` → `Holding::look` →
   the active way's `Kept::look`, which asks in rounds (at most `LOOK_ROUNDS`, 3): `Way::looks`
   lists what to read, given what was seen so far. Each question goes to `Said::ask` first
   (`server/src/lifecycle/said.rs`): an answer another job's look read within
   `look_cache_seconds` is handed over as it is (an `Arc`, never a copy), but only to a way
   that declared the question itself; a question no look asked lately reaches the machine. Such a question passes
   `reach::check_look` (only what the way declared) and goes to `Machine::look`, which
   checks it again (`machine::admit_look`). On the board `Linux::look` sends it to the root
   helper (`Linux::ask_helper`, one JSON line); `helper::answer` finds the way in its own
   compiled-in list (`helper::known_ways`), checks the request against that way's
   declaration and runs the argument list (never a shell line), within
   `command_time_limit_seconds` and `answer_limit_kib`. Then `Way::see` turns all the
   answers so far into the job's `Seen` and the way's `Facts`. A failed look never crashes
   a way: it becomes `Answer::Failed` with the reason, and the page says what it could not
   read.
4. `Lifecycle::take_look` (under the lock, briefly) hands the look back: if the job's
   settings changed meanwhile, or a change was applied, kept or undone since it was ordered
   (`Said::generation`), it is dropped; otherwise the copy that looked takes the job's
   place, with what it saw, so nothing is read or worked out again under the lock, and its
   answers are cached as `handed`.
5. The handler, `pages::job_page`, runs on the blocking pool and takes the lock:
   `Lifecycle::screen_with` calls `Lifecycle::look` (it finds the handed look and runs
   nothing), then `Concept::page` (the job's own `Job::page`, with a way note when needed),
   `Concept::fields` (the job's fields, the way choice, the active way's own fields and its
   parameters) and `screen::job_screen` (`core/src/screen.rs`), which puts the title, the
   ways, the facts, the form, the declaration with each change's impact, what was read and
   the guide into one `Node<Action>` tree. Back on the async side, `pages::show` wraps it in
   the page and `html::node` draws it.

### 4.2 Choose

The form posts `POST /c/{job}` with its CSRF token. `pages::propose` checks the token
(`Guard::csrf_ok`), drops it from the pairs, and on the blocking pool, under the lock,
calls `pages::rows_to_lines` (a list drawn as rows goes back to lines) and
`Lifecycle::propose` with `Actor::Owner`.

### 4.3 Check

`Lifecycle::propose` makes sure the plan is made against a fresh look (`Lifecycle::look`),
then calls `Concept::propose` → `Holding::propose` (`packages/router/src/concept.rs`):

1. `Holding::chosen_way`: does the form name another way? (Section 5 if so.)
2. `Changes::check` (`core/src/job.rs`): only known keys, the last value of a repeated
   key, an empty secret means "keep the current one"; each value through `Field::accept`
   (`core/src/field.rs`): the right shape, one spelling per kind, a bounded length.
3. On a **copy** of the settings (`self.settings.clone()`; proposing never changes the
   concept): `Job::take` puts the values in, `Job::check` lists what is wrong for every way.
4. The active way: `Kept::propose` → `Kept::taken`: `Way::take` and `Way::make` on a copy
   of the way's own settings, `Tuning::apply` for its parameters, then `Way::check` (what
   this way cannot do).
5. Any problem ends here: `Proposal::new` with problems carries no plan and no settings,
   so a plan with problems cannot run (the rule is kept by construction).

### 4.4 Plan

1. `Way::plan` returns the steps: a sentence, `Command`s (argument lists, file writes and
   removals), undo commands, a notice.
2. `Proposal::from_way` (`core/src/job.rs`) rates each step: `reach::refused_commands`
   turns an undeclared command or a secret on a command line into a problem, and
   `reach::impact_of` gives each step the highest impact of its commands and its undo, as
   the way's declaration rates them. The way never rates its own steps.
   `Proposal::changing_advanced` makes the whole proposal high impact when an advanced
   setting (a parameter, a safety switch) changes.
3. Back in `Lifecycle::propose`: a plan id of 128 random bits (`secrets::token`), one
   journal line, written as talk (`Journal::note_as(Kind::Talk, …)`: a proposal changes
   nothing, so a flood of them stops at the journal's limit), the job's secret values before
   and after the plan (`secret_values`, so "What changes" can hide them on both sides), and a
   `Planned` pushed on `plans`. One plan per job and asker: a newer plan for the same job
   replaces the asker's older one; past `most_plans` (32) per asker, the asker's own oldest
   goes first. Each plan let go this way is remembered as `How::Dropped` (`Lifecycle::drop_plans`).
4. The browser is sent to `/plans/{id}`: `pages::plan_page` → `Lifecycle::plan_screen`,
   which asks `Lifecycle::may_run` whether Apply can be offered and draws
   `screen::proposal_screen`: what changes, each step, its impact, its commands, its undo.

### 4.5 Apply

```mermaid
sequenceDiagram
    autonumber
    participant B as Browser
    participant A as pages::act
    participant G as Guard
    participant LC as Lifecycle (Mutex)
    participant K as Keeper
    participant AP as applier::apply
    participant MA as Machine
    participant J as Journal
    B->>A: POST /plans/{id}/apply (CSRF)
    A->>LC: blocking: is it high impact?
    A->>G: Guard::fresh, else Guard::confirm (password again)
    A->>LC: blocking: Lifecycle::apply(Actor::Owner)
    LC->>LC: may_apply, may_run (mode, blocked, age, one in flight, the guard)
    LC->>K: Keeper::handle(Event::Apply)
    LC->>AP: catch_unwind(applier::apply)
    AP->>J: Journal::note (nothing runs if it cannot)
    loop each step, each command
        AP->>MA: Machine::look of the file (keep a copy)
        AP->>AP: Pending::save (the undo record, before the command)
        AP->>MA: Machine::run (machine::admit_command)
    end
    AP-->>LC: Applied
    LC->>K: Keeper::handle(Event::Applied) starts the keep window
    LC-->>B: 303 to /plans/{id}: "Applied: waiting for Keep"
```

1. `pages::apply` → `pages::act`. First, on the blocking pool and under the lock, it reads
   whether the plan is high impact (if that cannot be read, the safer answer: yes). A plan
   already applied (a double click, Back) only shows its change (`pages::settled`); a refusal
   is 409, with the reason. A
   high-impact Apply from a page asks for the password again unless the login is fresh
   (`Guard::fresh`, `reauth_window_minutes`); `Guard::confirm` checks it like a login
   (Argon2id in `secrets::verify`, counted against the pause).
2. `Lifecycle::apply` → `Lifecycle::may_apply` → `Lifecycle::may_run`: observe mode refuses
   any plan that runs something; `blocked` (a recovery that failed) refuses everything; a
   plan older than `plan_lifetime_minutes` is refused; only one change may be in flight
   (`Keeper::plan`); in apply mode a high-impact plan of any job but the guard waits until
   the gatekeeper's table runs (`Lifecycle::waits_for_the_guard` → `boot::guard_on_machine`,
   which reads `nft -j list ruleset` from the machine, never the gatekeeper's settings).
   Then the actor's rules: a schedule's plan only by the clock, a boot plan only at boot, an
   agent's rules (section 6).
3. `Lifecycle::run` takes the `Planned` out of `plans` (a plan runs once). A plan with no
   steps only saves the settings (`Lifecycle::save`) and is journaled. Otherwise:
   `Keeper::handle(Event::Apply)` (`core/src/keep.rs`; the keeper is a small state machine:
   quiet, applying, waiting, undoing), `Lifecycle::forget_looks`, then `applier::apply`
   inside `catch_unwind`.
4. `applier::apply` (`packages/router/src/applier.rs`): one journal line first (if the
   journal cannot be written, nothing runs); then for each step `run_step`: for a file it
   will write or remove, a copy of the old content (`Machine::look`) and whether it must go
   back owner-only (`keep_private`); then `Pending::save` writes the whole undo record to
   disk **before** the command runs (a record larger than wickd could read back fails the
   step before its command); then `Machine::run` (`machine::admit_command` checks the
   declaration again; on the board the helper runs it). A failing step undoes everything
   that ran at once (`applier::undo`) and the reason comes back.
5. Success: `Keeper::handle(Event::Applied)` starts the keep window; the `InFlight` change
   holds the `Applied` record, the job, the settings text the plan leads to, the actor and
   the impact. Every other plan is let go (they were made against an older machine), each
   remembered as `How::Dropped(Dropped::Overtaken)`, so its second Apply says why.

### 4.6 Keep or undo

1. **Keep:** `pages::keep` → `pages::act` → `Lifecycle::keep`. `Keeper::handle(Event::Keep)`
   answers `Order::SaveSettings` within the window, or `Order::UndoSteps` when it is too
   late. `Lifecycle::finish_keep` then calls `Lifecycle::save` (`Concept::load` of the new
   text, then `write_private`; if the file cannot be written the concept gets its old
   settings back) and `Pending::clear`. If either fails the change is undone instead
   (`Lifecycle::keep_failed`), so the machine and the settings file never disagree. One
   journal line: "kept by the owner". A kept timetable becomes the schedule approvals
   (`Lifecycle::store_approvals`). Then the job is looked at again with the kept settings,
   and what its page's first card newly warns about (`Lifecycle::attention`, compared with
   the warnings before the apply) is the step still waiting, in the job's own words (UI-10:
   the ad block fetched its lists and uses them only with the next Apply). The ending,
   `How::Kept { next }`, is what the change's page (`pages::change_page`) and the Keep
   answer show.
2. **Undo:** `pages::undo` → `Lifecycle::undo` → `Keeper::handle(Event::Undo)` →
   `Lifecycle::undo_now` → `applier::undo`: newest step first, each step's files put back
   first (`put_back`), then its undo commands (`carry_out`), each through the machine with
   the declaration of the way that ran it; then `Pending::clear`.
3. **Nobody pressed Keep:** `tick_forever` calls `Lifecycle::tick` once a second;
   `Keeper::handle(Event::Tick)` answers `Order::UndoSteps(UndoReason::NoKeepInTime)` once
   the deadline (time since wickd started, a monotonic clock) has passed, and
   `Lifecycle::undo_now` runs.

## 5. A handover: moving a job to another way

When two ways of a job both take part in handovers (`Way::HANDOVER`), the form has a
**Way** choice under Advanced details. Choosing the other way makes one plan
(`Holding::propose`, `packages/router/src/concept.rs`):

1. `Holding::chosen_way` finds the way named; every look of such a job also looked
   through it (`Holding::look_beside`), so it has its own `Seen` (`Kept::seen_beside`).
2. The job's changes and checks run as usual, with what the new way saw.
3. `Kept::take_over` adopts the new way's own settings from its look (`Way::adopt`), takes
   the owner's changes, checks them (`Way::check`) and asks `Way::start` for its plan.
4. The old way's `Way::stop` steps come first. `Proposal::handover` checks and rates each
   half against its own way's declaration and marks each old-way step (`Step::way`), so the
   applier runs and undoes it as the old way (`Applied::way_of`); neither way may run a
   command only the other declared. A handover that would run nothing is refused unless the
   new way already does the job. The way choice is an advanced field, so a handover is
   always high impact.

Undo runs newest first, so it takes the new way's work off before it puts the old way's
back.

## 6. One agent's change, through MCP

An agent speaks JSON-RPC to `POST /mcp` with a bearer token. Its token has a **scope**
(`read`: `look` and `check`; `plan`: also `propose` and `import_dd_wrt`; `apply`: also
`apply`, `keep`, `undo`; the one list is `scope_needed`, GLOSSARY **MCP**), and
`wickd.json` sets its **autonomy** (by default it may apply low-impact plans itself).

```mermaid
sequenceDiagram
    autonumber
    participant AG as Agent
    participant GU as gate::gate
    participant MC as mcp::endpoint / mcp::call
    participant LC as Lifecycle (Mutex)
    participant J as Journal
    participant O as Owner (pages)
    AG->>GU: POST /mcp, Authorization: Bearer
    GU->>GU: Guard::admit, Guard::check_token, per-token and per-address limits
    GU->>MC: Visitor (agent, scope)
    MC->>MC: check_headers, mcp::call, scope_needed
    AG->>MC: tools/call look {job}
    MC->>LC: web::block, Wick::look_first, Lifecycle::look
    AG->>MC: tools/call propose {job, changes}
    MC->>LC: Lifecycle::propose(Actor::Agent)
    AG->>MC: tools/call apply {plan}
    MC->>LC: Lifecycle::apply(Actor::Agent)
    alt low impact, own token, pause over
        LC->>LC: Lifecycle::run (as in 4.5)
        AG->>MC: tools/call keep
        MC->>LC: Lifecycle::keep (own low-impact change only)
    else high impact
        LC->>J: "waits for the owner's approval"
        LC-->>AG: WaitingForOwner
        O->>LC: POST /plans/{id}/approve, Lifecycle::approve, Lifecycle::run
        O->>LC: Keep (only the owner can keep it)
    end
    MC->>J: one line per tool call (token, address, job or plan, outcome)
```

1. **The guard** (`gate::gate`, `Guard::admit`): the bearer token is checked
   (`Guard::check_token`); wrong tokens are counted and paused like wrong passwords; each
   token and each address may make at most `mcp_calls_per_minute` calls.
2. **`mcp::endpoint`** (`server/src/mcp.rs`): one JSON-RPC message per POST, at most
   `request_limit_kib`. `check_headers` checks the protocol version in the header and in
   `params._meta`, the method header and, for `tools/call`, the tool name header; each
   mismatch is a clear error. `tools/list` shows only the tools the scope allows
   (`mcp::tools`).
3. **`mcp::call`**: `scope_needed` refuses a tool the scope does not allow; the actor is
   `Actor::Agent(scope, TokenName::new(token))`, a small `Copy` value. Every input schema is
   closed: an unknown argument is refused, not ignored.
4. **`look`** (`mcp::look`): on the blocking pool, `Wick::look_first` then `Lifecycle::look`;
   the reply lists the page rendered as text (`text::render`), the form's keys, the ways
   and what was read. Values from the network are cleaned (`text::clean`) before they reach
   the agent.
5. **`propose`** (`mcp::propose`): JSON values become form text (`true` is `on`), then
   `Lifecycle::propose` with the agent as actor: the same checks and the same plan as a
   person. The reply lists each step's impact and exact commands, and "What changes"
   (`Lifecycle::file_changes`, secrets hidden).
6. **`apply`** (`mcp::apply` → `Lifecycle::apply`): the scope must be `apply`; the plan must
   be one this token proposed (`Actor::same_token_as`); the agent's last change must have
   ended at least `agent_apply_pause_seconds` ago; then `Autonomy::allows`
   (`server/src/config.rs`). A high-impact plan (any step rated high, or an advanced setting
   changed) does **not** run: it is marked `waiting_for_owner`, journaled, and every page
   shows the owner a banner. The owner reads it and presses "Approve and apply"
   (`pages::approve` → `Lifecycle::approve` → `Lifecycle::run`, as the owner), or turns it
   down (`Lifecycle::decline`). No token can reach those routes.
7. **`keep` / `undo`** (`mcp::keep_or_undo`): an agent may keep only a low-impact change its
   own token applied, and undo only its own; the owner may keep or undo anything.
8. **The journal**: `mcp::call` writes one line per tool call through `Wick::note`, with
   the token's name, the caller's address, the job or plan it names and what happened,
   refusals included, without taking the lifecycle's lock.

## 7. Crash and panic recovery

The pending record (`<state>/pending-apply.json`, owner-only) is written by
`Pending::save` before every command of a plan: the plan id, the job and way ids, each
step's undo commands and the old content of every file it changed. It is removed by
`Pending::clear` on Keep or after a full undo.

- **At the next start**, `Lifecycle::begin` calls `applier::recover` before anything else.
  A record that is there names its way; `registry::find_way` finds that way's declaration
  again, and every step is undone, newest first, through the machine (which checks each
  command against the declaration). The journal says "undo, because wickd stopped before
  anyone pressed Keep".
- **A panic during an apply** is caught by `catch_unwind` in `Lifecycle::run`; the same
  `applier::recover` undoes what ran, from the record on disk.
- **A record that cannot be used** (unreadable, broken, a way this wickd does not have) is
  moved to `pending-apply.unrecovered.json` and nothing is guessed. `Recovery::Unrecoverable`
  (or an undo with failures) makes `Lifecycle::after_recovery` set `blocked`: applying stays
  off, with the reason on every page, until the owner has checked the machine and removed
  the file.

The release profile keeps `panic = "unwind"` on purpose (architecture A20): a panic in one
request ends that request, not the daemon and its keep timer.

## 8. The journal

`Journal` (`packages/router/src/journal.rs`) is a cheap handle: a clone shares the same
`Arc<Mutex<Inner>>`. `Journal::note` takes the lock, and `Inner::write` turns the text into
one line (`one_line`: a line can never become two), hides nothing it was not given (callers
never pass secrets; commands print `(hidden)` through `Command::short`), adds the time
(UTC), the plan id, and the chain hash: BLAKE2b-256 keyed with the journal's key, over the
previous line's hash and this line (`secrets::keyed_chain`). `rotate_if_full` puts the file
aside as `journal.log.1` at `journal_most_kib`, keeps `journal_files_kept` old files, and
never removes one younger than `journal_keep_days`. While the journal is full each line is
weighed by its `Kind`: talk (agent calls, proposals, checks, the monitor's drops) goes to a
share of its own, `journal.log.talk`, put aside at half `journal_most_kib` with the older one
removed at once, unchained, and shown among the other lines by its time (RUN-13); door
lines (logins, wrong passwords, tokens) may grow the newest file by half its size; changes
by a whole size, and past that the oldest file goes early with a line saying so. So a flood
can never push out what changed, and the journal never grows past twice its files and one file of talk. `Journal::check` (`verify`) walks the chain over every kept file for the
System page; a later check goes on from where the last one ended (only new lines are
hashed), and walks every file again when one changed shape and at least once a minute
(`FULL_CHECK_EVERY`, A159).

Lines are written by `applier::apply` (each step and command), `Lifecycle` (proposals,
keeps, undos, approvals), the guard (pauses), `mcp::call` (every tool call) and the root
helper (every change it runs, first: nothing runs if its line cannot be written).

## 9. The background tasks

Three tasks are spawned on the async runtime in `serve_forever`, and three kinds more
later (the last rows). Each sleeps between its turns, and slow work goes to the blocking
pool, so the worker thread is never held for long:

| Task | When | What, and which lock |
|---|---|---|
| `tick_forever` | every second (`TICK`) | `Lifecycle::tick` (the keep deadline), then `schedule::tick` (a due timetable line, as the clock actor, only within its approval), under the lifecycle lock; once a minute `boot::put_back_watched` (traffic shaping's queues on a new `ppp0`); then, after the lifecycle lock is dropped, `Wick::wrong_password_minutes_over` |
| `health::health_forever` | when an armed check is due (10 s when none is) | `health::round`: takes the lifecycle lock only to copy the `Arc` of the machine, reads the armed list, runs the due probes (`Look::Probe`) with no lifecycle lock, counts them with the up/down rule in the `Monitor` (its own `Mutex`), writes the results file |
| `adopt_in_background` | once, at a first start | `Lifecycle::adopt_one` until none is left, one job per turn of the lock |
| the lateness sampler (`steady::watch_worker`) | one per worker, as it builds its app; wakes every `wait_every` | measures how late the worker turned to it, into `Steady`'s `waits` (its own `Mutex`); no lifecycle lock |
| the send watcher (`steady.rs`, `watch`) | one per connection, when its first answer is ready | closes the connection when an answer is not taken within `answer_send_seconds`; it holds the connection by a weak link, so it ends with it |
| the auto check | when `health::round` says one is due | `Wick::run_auto_check` on the blocking pool, while the tick sleeps on (`Wick::checks`, its own `Mutex`) |

## 10. Boot: putting back what was kept

Before wickd starts, systemd runs `wickd apply-kept` twice (`apply_kept_once`):

1. `boot::kept_jobs` lists the jobs with a settings file; `start` with `For::Boot` calls
   `Lifecycle::start_at_boot`, which leaves out (with why) a job whose file cannot be used
   instead of stopping, and adopts nothing.
2. `boot::apply_kept` with `Stage::BeforeNetwork`: the guard's kept table over the first
   guard in every mode (`put_back_guard`; the first guard stays when there is none, it does
   not load, or its settings cannot be used; only `without_wicks_firewall` takes it down),
   then in apply mode each other kept firewall table (`put_back_table`).
3. `boot::apply_kept` with `Stage::AfterNetwork`, in apply mode: for each job whose work a
   restart wipes (`AtRestart::PlannedAgain`), plan from the kept settings and, when the plan
   is not empty, apply and keep it as `Actor::Boot` (`put_back`).

Each job says what a restart does to its work in its own declaration
(`About::wickd.at_restart`); the server keeps no list of job names.

## 11. Install: `wickd install`

`wickd install` (`server/src/install.rs`, F-55) is the README's dozen commands as one
plan. It runs as root, by hand, before wick's own root helper exists, so it runs its
programs itself.

1. `install::look` reads the machine into `Facts`: the account, the folders, the files
   in place and whether each is the same as the one built in, which units are enabled
   and active, whether `nft` and `br-wick` exist. It changes nothing.
2. `install::plan` is a pure function from the facts to the steps: the group and user
   `wick`, `/etc/wick` and `/var/lib/wick` (0700), the binary, the first guard's two files
   (checked with `nft -c -f`), NetworkManager's drop-in, the five units, then
   `systemctl daemon-reload`, `enable`, `start` and `restart`. A step already true is
   `Todo::Already`; the first guard is held (`Todo::Held`, with why) on a machine with no
   `br-wick`, and its drop-in with it, unless `--first-guard-on`; `--first-guard-off` holds it
   again, and `boot::first_guard_held` keeps a held guard from being loaded at boot.
3. `install::run` takes each step's actions through `Hands` (`RealHands` on the machine,
   a recording pair in the tests): a program with its argument list, never a shell, or a
   file written beside its place and moved in. It stops at the first that fails.

Run again with a newer wickd, it writes only what changed and starts again only the
services that changed: that is the upgrade. A unit you masked (`systemctl mask`) is left as it is and said so: `install::links` never writes, enables or starts it, `--first-guard-on` unmasks the first guard, and the boot never loads a masked first guard. Any other link there is said to differ, and the text it points at is kept as `.wick-old`. The units and the guard files are built in
with `include_str!` from `server/systemd/`, and a test keeps them byte for byte equal.
Not yet run on Linux or the board. The way back from the first guard on a Raspberry Pi is
in [docs/boards/raspberry-pi.md](../boards/raspberry-pi.md), section 4a.

`wickd uninstall` (`server/src/install/uninstall.rs`, F-87) is install backwards, with
the same `Facts` and the same `Hands`. `uninstall::plan` is a pure function too: wickd,
its helper and the boot stages are disabled and stopped (`systemctl disable --now`); the
first guard is disabled but never stopped, since stopping it unloads nothing; then the
units, NetworkManager's drop-in, the guard's two files and the binary go. It keeps
`/etc/wick`, `/var/lib/wick`, `/etc/wick-hosting` and root's own record
`/var/lib/wick-helper`, unless `--erase` and the typed word `erase`
(`uninstall::SAY_YES`, the same word as `wickd reset`). It always keeps the user `wick`
and any `.wick-old` copy. What runs in the kernel now stays until the next boot, and
nothing of wick's loads it again. `uninstall::main` shows the plan alone, and takes it
with `--apply`.
