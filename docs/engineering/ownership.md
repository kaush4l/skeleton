# Ownership and memory

Rust has no garbage collector. Every value has exactly one **owner**; when the owner goes
away, the value is freed at once, at a point you can see in the code. Other code may
**borrow** a value for a while (`&T` to read, `&mut T` to change), and the compiler checks
that no borrow outlives its owner and that nobody reads a value while someone else changes
it. This page shows where each important value of wick-router lives, who owns it, how long it
lives and who may change it, and how that keeps the program inside its memory budget (idle
RSS 20 MB at most on the board, architecture A20). The Rust ideas are explained as they
appear, with code from this repository.

Contents:

1. [The ideas, in one paragraph each](#1-the-ideas-in-one-paragraph-each)
2. [Who owns what](#2-who-owns-what)
3. [One change, followed by its owners](#3-one-change-followed-by-its-owners)
4. [Borrowing, and where the code clones](#4-borrowing-and-where-the-code-clones)
5. [Shared state: `Arc`, `Mutex` and the lock scopes](#5-shared-state-arc-mutex-and-the-lock-scopes)
6. [Traits, trait objects, `Send`, `Sync` and `'static`](#6-traits-trait-objects-send-sync-and-static)
7. [Lifetimes in the core traits](#7-lifetimes-in-the-core-traits)
8. [The memory budget, measured](#8-the-memory-budget-measured)
9. [What a contributor must not do](#9-what-a-contributor-must-not-do)

## 1. The ideas, in one paragraph each

- **Ownership.** A value has one owner: a variable, a field of a struct, an element of a
  `Vec`. When the owner goes out of scope the value is **dropped** (freed). A `Vec<Planned>`
  owns its plans; removing one hands its ownership to whoever took it out.
- **Moves.** Assigning or passing a value by value **moves** it: the old name can no longer
  be used. `applier::undo` takes the `Applied` record by value, so once a change is undone the
  record is gone, and the compiler refuses a second undo of the same record.
- **Borrowing.** `&T` lends a value to read; many may read at once. `&mut T` lends it to
  change; only one may hold it, and nobody may read meanwhile. Most functions in core take
  `&` only: `Job::check(&self, settings: &Self::Settings, seen: &Self::Seen)` reads settings
  and seen state without copying either.
- **`Clone` and `Copy`.** `clone()` makes a second, independent value (for a `String`, a
  second heap buffer). `Copy` types are copied bit for bit when used; only small values with
  no heap memory can be `Copy`. wick's declarations (`About`, `WayAbout`, `Parameter`) are
  `Copy`: they hold only numbers and `&'static str`.
- **`Drop`.** Code that runs when a value is dropped. wick uses it to give things back even
  when a function returns early or panics: `Drop for LookTurn` ends a job's turn to look,
  `Drop for Slot` gives a connection's place back.
- **`Send` and `Sync`.** `Send`: a value may move to another thread. `Sync`: a `&T` may be
  used from several threads at once. The compiler works these out for each type and refuses
  to share what is not safe to share.
- **Trait objects.** `Box<dyn Trait>` or `&dyn Trait` hold "some type that implements this
  trait", chosen at run time; calls go through a small table of function pointers. That is
  how one `Vec<Concept>` holds every job, though their settings types all differ.
- **`'static`.** As a bound (`T: 'static`) it means "holds no borrowed reference that could
  expire", so the value may be stored anywhere for as long as needed. As a lifetime
  (`&'static str`) it means "lives for the whole run": text compiled into the binary.

## 2. Who owns what

The tree of owners, from the top. A `Box`, a `Vec` or a `BTreeMap` owns what it holds; an
`Arc` shares ownership between several owners (section 5).

```text
serve_forever (stack frame, lives until wickd stops)
├─ config: Config                       wickd.json, read once (server/src/config.rs)
├─ listeners, peers, TLS ServerConfig
└─ wick: web::Data<Wick>                = Arc<Wick>, one clone per task and per app instance
   └─ Wick (server/src/wick.rs)
      ├─ life: Mutex<Lifecycle>         THE lock: every job, every plan, the change in flight
      │  └─ Lifecycle (server/src/lifecycle.rs)
      │     ├─ machine: Arc<dyn Machine>             Linux or Simulated, shared with looks
      │     ├─ concepts: Vec<Concept>                one per job, made once by registry::built
      │     │  └─ Concept { held: Box<dyn Held> }    = Holding<J> for one job J
      │     │     ├─ job: J                          the job (a unit struct: no data)
      │     │     ├─ settings: J::Settings           what the owner kept
      │     │     ├─ seen: J::Seen                   the last look, replaced on each look
      │     │     └─ ways: Vec<Box<dyn HeldWay<J>>>  = Kept<J, W> per way
      │     │        └─ Kept { way: W, own: W::Own, facts: W::Facts, beside: Option<J::Seen> }
      │     ├─ looked: BTreeMap<String, Cached>      each job's last look: Arc<Answers>, pointers to the
      │     │                                        answers Said keeps once per question, and its first card
      │     ├─ said: Arc<Said>                       what the machine said, one answer per question, shared with looks
      │     ├─ plans: Vec<Planned>                   shown, not yet applied: one per job and asker
      │     ├─ ended, dropped: Vec<Ended>            how the newest 64 plans of each kind ended
      │     ├─ in_flight: Option<InFlight>           the one change applied, not yet kept
      │     │  └─ applied: Applied                   how to undo it (also on disk: Pending)
      │     ├─ keeper: Keeper                        the keep window's state machine
      │     ├─ journal: Journal                      a handle (Arc<Mutex<Inner>>)
      │     ├─ pending: Pending                      the record's path and size limit
      │     └─ layouts, approvals, rules, blocked, ...
      ├─ guard: Guard                   sessions, tokens, counters, each in its own Mutex
      ├─ journal: Journal               another handle to the same journal
      ├─ looking: Mutex<BTreeSet<String>> + look_done: Condvar   one look per job
      ├─ health: Mutex<Monitor>         the health tick's tally
      ├─ clock: Mutex<schedule::Runner> the schedules runner's memory
      ├─ checks: Mutex<auto_check::Reports>  the auto check's newest reports, and whether one runs
      ├─ wrong_passwords, graphs: Mutex<...>   the wrong-password minutes, the live graphs' readings
      ├─ machine: Arc<dyn Machine>      the same machine the lifecycle holds, for reads without it
      ├─ steady: Arc<Steady>            the web server's limits and answer times (steady.rs)
      └─ css, layouts, pages: Vec<About>, settings path, listening: fixed at start, read-only
```

| Value | Type, file | Owner | Made | Freed or replaced | Who may change it |
|---|---|---|---|---|---|
| server settings | `Config`, `server/src/config.rs` | `serve_forever`'s stack | `Config::load` at start | when wickd stops | nobody while running; the owner's forms rewrite `wickd.json` (`config::set_key`) for the next start |
| the lifecycle's numbers | `Rules`, `server/src/lifecycle.rs` | `Lifecycle` | `start_prepared`, copied out of `Config` | never | nobody |
| a job's settings | `J::Settings` inside `Holding<J>` | its `Concept` | `Concept::load` of `<job>.json`, or `Concept::adopt` | `Lifecycle::save` on Keep (`Concept::load` of the new text) | only `Lifecycle::save`, under the lifecycle lock |
| a way's own settings | `W::Own` inside `Kept<J, W>` | its way's `Kept` | with the settings file (`way_settings`) | as above | as above |
| what was seen | `J::Seen` (`Holding::seen`), `W::Facts` (`Kept::facts`) | the concept | every look (`Kept::look` returns it, `Holding::look` stores it) | the next look overwrites it; the old one is dropped | the look, under the lock (or in the look's copy) |
| the answers of a look | `Answers`, `core/src/job.rs`: one `Arc<Answer>` per question, pointing at the answer `Said` keeps | `Lifecycle::looked` (`Cached`), as `Arc<Answers>` shared with every page drawn from it | `Concept::look_shared` | the next look of that job; by the tick once older than `look_cache_seconds` (a handed look after `HANDED_LOOK_WAIT`); all of them after any change (`Lifecycle::forget_looks`) | the lifecycle |
| the answers themselves | `Said`, `server/src/lifecycle/said.rs`: one answer per question, with when it was read and which jobs asked it | `Lifecycle::said`, an `Arc<Said>` shared with every `LookOrder` | `Said::ask`, the first time a question is asked, or when its answer is older than the look may take | by the tick once no look may take it (`Said::let_go`); all of them after any change (`Said::forget`); the oldest first past `answers_kept_most_kib` (2048 KiB) | `Said`'s own `Mutex`, never held while the machine answers |
| a home job's first card | `Node<Action>` in `Cached::first_card` | the look it was drawn from | `Lifecycle::first_card`, once per look, for the Status page | with its look | nobody |
| a proposal | `Proposal`, `core/src/job.rs` | first `Concept::propose`'s caller, then a `Planned` in `plans` | `Lifecycle::propose` | applied (moved out by `Lifecycle::run`), or let go unrun (`Lifecycle::drop_plans`): a newer plan for the same job and asker, past `most_plans` per asker (that asker's oldest), older than `plan_lifetime_minutes` (the tick), or another change applied | nobody: a proposal is never changed, only made again |
| how a plan ended | `Ended`, `How`, `server/src/lifecycle.rs` | `Lifecycle::ended` (kept, saved, undone, failed, turned down) or `Lifecycle::dropped` (let go unrun) | `Lifecycle::end` | past the newest `ENDINGS_KEPT` (64) of its list; at a stop | nobody |
| a plan | `Plan`, `Step`, `Command`, `core/src/plan.rs` | inside its `Proposal` | `Way::plan` | with its proposal | nobody |
| the change in flight | `InFlight`, `Applied` (`packages/router/src/applier.rs`) | `Lifecycle::in_flight` | `Lifecycle::run` after `applier::apply` | moved out by `Option::take` in `Lifecycle::keep` or `Lifecycle::undo_now` | the lifecycle |
| the pending record | `pending-apply.json` (file); `Pending` (path and limit) | the disk; `Lifecycle::pending` | `Pending::save` before each command | `Pending::clear` on Keep or full undo | the applier |
| the journal | `Journal { shared: Arc<Mutex<Inner>> }`, `packages/router/src/journal.rs` | shared: `Lifecycle`, `Wick`, `Guard` each hold a handle | `open_journal` | when the last handle is dropped | `Journal::note`, under the journal's own lock |
| the keep window | `Keeper`, `core/src/keep.rs` | `Lifecycle` | `Lifecycle::begin` | never (it goes back to quiet) | `Keeper::handle`, under the lifecycle lock |
| a request's data | `web::Path<String>`, `Form`, `HttpRequest` | the handler's stack frame | by actix for this request | when the handler returns | the handler |

## 3. One change, followed by its owners

The same change as [working.md](working.md) section 4, but watching who owns each value:

1. **The form arrives.** actix parses the body into `Form`, a `Vec<(String, String)>` owned
   by `pages::propose`. The handler takes it apart and **moves** what it needs into a
   closure for the blocking pool:

   ```rust
   // server/src/pages.rs, pages::propose
   let typed: Vec<(String, String)> = form.into_inner().into_iter().filter(|(k, _)| k != "csrf").collect();
   let shared = wick.clone();
   let id = job.into_inner();
   let made = blocking(move || -> Result<Sent, String> {
       let now = shared.now();
       let mut life = shared.life();
       ...
   ```

   `into_inner()` takes the `Vec` out of the `Form` wrapper without copying it; `move`
   makes the closure own `typed`, `shared` and `id`, because the closure will run on another
   thread after this stack frame may be gone (`web::block` asks for `'static`).
2. **Checking works on copies.** `Holding::propose` borrows the typed pairs (`&[(String,
   String)]`), makes `Changes` (an owned, checked map), then `let mut wanted =
   self.settings.clone();`: the job changes a copy, so a proposal never touches the kept
   settings. Problems are owned `Vec<Problem>`s, returned by value.
3. **The proposal is moved, not copied.** `Proposal::from_way(about, text, plan)` takes
   the plan by value and returns the `Proposal` that now owns it. `Lifecycle::propose`
   moves it into a `Planned` and pushes that onto `plans`. Nothing is cloned on the way.
4. **Apply moves it out.** `Lifecycle::run` does `let planned = self.plans.remove(index);`:
   the `Planned` now belongs to this call. The applier only **borrows** the plan
   (`applier::apply(machine, &self.journal, &self.pending, plan_id, &way, planned.proposal.plan())`)
   and returns a new owned `Applied`. The settings text is copied once (`to_string()`) into
   `InFlight`, because `planned` is dropped at the end of `run`.
5. **Keep or undo moves it out again.** `let Some(flight) = self.in_flight.take()` leaves
   `None` behind and gives this call the `InFlight`. `applier::undo(..., flight.applied, ...)`
   consumes the `Applied`. After either, nothing of the change is left in memory but one
   journal line on disk.

So a plan exists once in memory from proposal to keep, and the type system, not a
convention, guarantees that a change in flight is kept or undone once.

## 4. Borrowing, and where the code clones

**Where borrowing keeps copies away:**

- Core passes everything by reference: `Way::looks`, `Way::see`, `Way::check`,
  `Way::plan` and `Job::page` take `&J::Settings`, `&J::Seen`, `&Self::Own`,
  `&Self::Facts`. A way reads 100 KB of answers without copying a byte.
- `Answers::text` returns `Option<&str>`, a borrow into the answers map:

  ```rust
  // core/src/job.rs
  pub fn text(&self, look: &Look) -> Option<&str> {
      match self.answers.get(look) {
          Some(Answer::Text(text)) => Some(text),
          _ => None,
      }
  }
  ```

  The returned `&str` cannot outlive the `Answers` it points into; the compiler checks it.
- Getters return borrows: `Proposal::plan` gives `&Plan`, `Proposal::settings` gives `&str`,
  `Lifecycle::concepts` gives `&[Concept]`, `Lifecycle::plan` gives `Option<&Planned>`.
- `self.machine.as_ref()` lends the machine as `&dyn Machine` to the applier for one call.
- The declarations are `Copy` and made of `&'static str`: `let way = *planned.proposal.way()...`
  copies a few pointers, never text. `Wick::pages` keeps every job's `About` (copies of
  pointers) so a page can name jobs without taking the lifecycle lock.
- `Actor` is `Copy`: an agent's token name lives in a fixed array (`TokenName`), so an
  actor is a plain value that is copied, never shared or cloned.

**Where the code clones, and why:**

| Clone | Where | Why | Cost |
|---|---|---|---|
| `self.settings.clone()` | `Holding::propose` | proposing works on a copy, never on kept settings (core rule 5) | one job's settings, a few KB |
| `wick.clone()` | every handler before `web::block` | the closure must own an `Arc` to `Wick` on the blocking pool | one counter increment |
| `Arc::clone(&self.machine)` | `Lifecycle::order_look`, `Lifecycle::machine` | the look's copy and the health tick use the machine with no lifecycle lock | one counter increment |
| `self.journal.clone()` | `Lifecycle::journal`, the guard | lines written without the lifecycle lock | one counter increment |
| a fresh `Concept` | `Lifecycle::order_look` | the look outside the lock needs its own job to write `Seen` into | builds every job's concept (`registry::built`) and keeps one: small, but wasteful (see section 8) |
| `cached.answers.clone()` | `Lifecycle::look` | the caller gets owned `Answers` while the cache keeps its own | a copy of all the job's answers on every page view, freed when the page is drawn (see section 8) |
| `concept.settings()` | `Lifecycle::take_look`, `Lifecycle::save` | serialises the settings to compare or keep them | a few KB of JSON per call |
| `to_string()` of the settings text | `Lifecycle::run` | `InFlight` must own it after the `Planned` is dropped | one settings file |

## 5. Shared state: `Arc`, `Mutex` and the lock scopes

**`Arc<T>`** ("atomically reference counted") lets several owners share one value; it is
freed when the last owner drops its `Arc`. `web::Data<Wick>` is an `Arc<Wick>`: the web
server's app, the background tasks and every blocking closure each hold one.
`Arc<dyn Machine>` is shared between the lifecycle, a look's copy and the health tick. An
`Arc` gives shared, read-only access; to change what is inside, wick puts it in a
**`Mutex`**.

**`Mutex<T>`** lets one thread at a time reach the value: `lock()` returns a `MutexGuard`,
a borrow that unlocks when it is dropped. wick never calls `unwrap` on `lock()`; it takes
the value back from a poisoned lock (a lock whose holder panicked) with the same small
function everywhere:

```rust
// server/src/wick.rs
pub(crate) fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}
```

That is safe here because the one thing that may panic while holding the lifecycle lock,
an apply, is caught (`catch_unwind` in `Lifecycle::run`) and undone from the record before
the lock is released. There is no `RwLock` in the three crates: every value shared between
threads is behind a `Mutex` (or an atomic counter: the TLS switch in the guard, the helper's
count of requests at once, `Steady`'s counts of cut, refused and failed answers). `Rc` and
`Cell` appear in one place, `steady.rs`'s `Connection`: it belongs to one connection on
one worker thread, so it is never shared between threads, and its send watcher holds it by
a weak link (`Rc::downgrade`), so the watcher ends when the connection does. (A test's
pretend files in the blocklist's `build.rs` use a `RefCell` too.)

**The locks, and how long each is held:**

| Lock | Guards | Held for | Held across a command? |
|---|---|---|---|
| `Wick::life` | the whole `Lifecycle` | one stage: drawing a page, a propose, an apply with its commands, a keep, an undo, one tick | **yes, on purpose, and only on these paths**: an apply, keep or undo (one change at a time is the rule this lock keeps); `Lifecycle::look` when the caller did not look first; `boot::guard_on_machine` (one `nft` read before a high-impact apply, at most every 15 s for the banner); a due timetable line; one adoption per turn (`Lifecycle::adopt_one`) |
| `Wick::looking` + `look_done` | which jobs are being looked at | a few instructions; `Condvar::wait_timeout` releases it while waiting | no |
| `Journal`'s `Inner` | the journal file and the chain's head | one line written | no |
| `Wick::health` | the health checks' tally | one call (`monitor(wick).due(...)`: the guard is a temporary dropped at the end of the statement) | no: probes run between the calls |
| `Wick::clock` | the schedules runner | one tick, inside the lifecycle lock (order: lifecycle, then clock) | with the lifecycle's |
| the guard's (`sessions`, `tokens`, `passwords`, `per_address`, `per_token`, ...) | logins, tokens, counters | one check | no |
| `Guard::hashing` | nothing: it makes Argon2 hashes run one at a time | one hash (19 MiB each, the argon2 crate's default parameters) | no |
| `Slots::held` | open connections per address | one count | no |
| `Wick::checks` | the auto check's reports, and whether one runs | starting and ending a run (`Reports::begin`, `Reports::finish`); the checks run between, with no lock | no |
| `Steady`'s `times`, `waits` and `journaled` | answer times by kind, each worker's lateness, the places that panicked | one record | no |

**Looks run outside the lifecycle lock** (architecture A45, judging WB2-07). A look may run
commands for many seconds (a diagnostics ping), and every page needs the lock, so a look
must not hold it. The pattern, in `Wick::look_first`:

```rust
// server/src/wick.rs
pub(crate) fn look_first(&self, job: &str) {
    let Some(_turn) = self.turn_to_look(job) else { return };
    let order = self.life().order_look(job, self.now());
    if let Some(order) = order {
        let looked = order.run();
        self.life().take_look(looked, self.now());
    }
}
```

`self.life()` returns a `MutexGuard` that is a **temporary**: it is dropped at the end of
the statement `let order = ...;`, so the lock is held only while `order_look` builds the
copy. `order.run()` then runs every command with no lock held, and the second `self.life()`
takes the lock again only to hand the answers back. `_turn` is a named variable (not `_`),
so it lives to the end of the function; its `Drop` ends the job's turn.

**Copy a little to let go of a lock before slow work.** `Guard::check_token` must check a
token against its Argon2id hash, which takes tens of milliseconds and 19 MiB. It does not
hold the token list's lock for that: it clones the one or two matching entries inside a
block, so the lock is released at the block's end, and only then hashes, one at a time:

```rust
// server/src/guard.rs, Guard::check_token
let candidates: Vec<Token> = {
    let tokens = lock(&self.tokens);
    let named: Vec<Token> = tokens.iter().filter(|t| !t.id.is_empty() && token.starts_with(&t.id)).cloned().collect();
    ...
};
let found = candidates.into_iter().find(|candidate| {
    let _one_at_a_time = lock(&self.hashing);
    secrets::verify(token, &candidate.hash)
});
```

**A rule of thumb for temporaries.** `let x = self.life().something();` holds the lock for
that one statement. `let mut life = self.life();` holds it until `life` goes out of scope or
is `drop(life)`ped, as `tick_forever` does before it writes the wrong-password lines.

**Lock order.** When two locks are held together, the lifecycle comes first: `tick_forever`
takes `life`, then `clock`. The journal's lock is taken inside the lifecycle's (every
`Journal::note` from the lifecycle). No code takes the lifecycle lock while holding any other
lock, which is what keeps two threads from each waiting for the other's lock forever (a
deadlock).

## 6. Traits, trait objects, `Send`, `Sync` and `'static`

**Why there are two hidden traits.** Each job has its own settings type (`Settings` of the
uplink is not `Settings` of the address pool), but the server keeps every job in one
`Vec`. A `Vec` holds one type. So `Concept` (`packages/router/src/concept.rs`) hides the job
behind a private trait object:

```rust
// packages/router/src/concept.rs
pub struct Concept {
    held: Box<dyn Held>,
}
```

`Holding<J>` implements `Held` for each job type `J`; the compiler writes one copy of the
holding code per job (generics are **monomorphised**), and `Box<dyn Held>` lets the server
call it without knowing `J`. Each way is hidden the same way, as `Box<dyn HeldWay<J>>`
inside its job. The server only ever sees `Concept`'s methods, and those keep every rule for
every job.

**Other trait objects:** `Box<dyn Machine>` (the Linux or the simulated machine, chosen by
`--machine` at run time), turned into `Arc<dyn Machine>` by `Lifecycle::begin`
(`Arc::from(machine)`) so it can be shared; `&dyn Fn(&Thing) -> bool` for `Concept::probe`;
`&mut dyn FnMut(&WayAbout, &Look) -> Answer` for `Concept::look`, which is how a look is
answered by the real machine or by a test, with the same job code; `&mut Ask`
(`dyn FnMut(&WayAbout, &Look) -> Arc<Answer>`) for `Concept::look_shared`, which is how
`LookOrder::run` answers from `Said`, so a question several jobs ask is read once; and the journal's `Chain`, an `Arc<dyn Fn(&str, &str) -> String +
Send + Sync>`.

**`Send` and `Sync` are asked for where values cross threads:**

```rust
// core/src/job.rs
pub trait Job: Send + Sync + 'static {
    type Settings: Clone + Default + PartialEq + Serialize + DeserializeOwned + Send + Sync + 'static;
    type Seen: Default + Send + Sync + 'static;
    ...
}
// packages/router/src/machine.rs
pub trait Machine: Send + Sync { ... }
```

`Wick` lives in an `Arc` and is used by the worker thread and the blocking pool at once,
so it must be `Sync`; it is, because every part that changes is inside a `Mutex`.
`web::block` asks for a closure that is `Send + 'static`. actix's `HttpRequest` is not
`Send` (it holds an `Rc`), so a handler never moves the request into a blocking closure:
it copies out what it needs first (the session id, the peer's address), as `pages::act`
does.

**`'static` on the associated types** means a job's settings and seen state hold no
borrowed references: they can be stored in the concept for the whole run and moved to the
look's copy on another thread. `DeserializeOwned` (rather than `Deserialize<'de>`) asks for
the same thing from serde: a settings value owns its strings and does not borrow from the
file text, so the text can be dropped as soon as it is read.

## 7. Lifetimes in the core traits

A **lifetime** is the stretch of code during which a borrow is valid. Most are elided
(written by the compiler); the ones you will meet:

- **`&'static str` in declarations.** `About { id: &'static str, title: &'static str,
  parameters: &'static [Parameter], guide: &'static str, ... }`: every declaration is a
  `const` in the job's file, compiled into the binary (the guide is
  `include_str!("../../../../../docs/manual/<job>.md")`). Nothing is allocated to hold them
  and they can be copied freely. This is why the manual chapters count toward the board
  binary's size budget, not toward its memory budget.
- **Elided output lifetimes.** `fn text(&self, look: &Look) -> Option<&str>` means the
  returned `&str` borrows from `self` (the rule: with one `&self`, an output borrow comes from
  it). Same for `Proposal::problems(&self) -> &[Problem]`.
- **Borrows into `&mut`.** `Way::tuning(own: &mut Self::Own) -> Option<&mut Tuning>` lends
  the `Tuning` inside the way's own settings; the concept changes it in place.
- **A struct that borrows.** `struct LookTurn<'a> { wick: &'a Wick, job: String }`: a turn
  cannot outlive the `Wick` it will unlock. `MutexGuard<'_, Lifecycle>` borrows the mutex
  the same way.
- **Closures borrowed for one call.** `Concept::look(&mut self, answer: &mut dyn FnMut(&WayAbout, &Look) -> Answer)`:
  the concept uses the closure during the call and cannot keep it, so the closure may borrow
  local variables (`LookOrder::run` passes one to `Concept::look_shared` that borrows the
  machine and the `Said`, and moves the oldest answer's time into a local).
- **`PhantomData<fn() -> J>`** in `Kept<J, W>`: `Kept` must name the job type `J` (its way
  is a `Way<J>`) without owning a `J`. `fn() -> J` says "produces a J" without "contains a
  J", so `Kept` stays `Send` and `Sync` and the compiler does not think dropping a `Kept`
  drops a `J`.

## 8. The memory budget, measured

The budget is idle RSS (resident set size: the memory pages a process holds in RAM) at most
20 MB on the board (architecture A20). Measured on 2026-12-01, when there were 28 jobs (the
table keeps the numbers as measured), on the
development Mac (macOS 27.2, arm64), with the release build (`opt-level = "z"`, stripped),
`--machine simulated --dev`, observe mode, one worker thread, on 127.0.0.1. RSS with
`ps -o rss=`; the live heap with `heap` (the bytes malloc holds for live allocations);
"footprint" is macOS's count of dirty memory (`vmmap -summary`). The board runs Linux with
musl's allocator, so its numbers differ (round 2 measured about 10.5 MB after start and
13.9 MB after every page on this Mac); the shape is the same.

| Moment | RSS | Live heap | Footprint |
|---|---|---|---|
| first start (no settings: all 28 jobs adopted in the background), idle | 13.1 MB | | |
| start with settings, idle, before any page | 7.3 MB | 0.54 MB (4,021 allocations) | 3.2 MB |
| after every page once (overview, lifecycle, guide, graphs, the JSON API, the three layouts' menus, all 28 job pages, their guide pages and their API pages) | 16.3 MB | 6.25 MB | 11.3 MB |
| after 10 more rounds of all 28 job pages | 18.6 MB | 6.25 MB (the same: nothing grows per request) | 13.5 MB |
| after an MCP `look` of every job | 18.8 MB | 6.25 MB | 13.7 MB |
| after 31 MCP `propose` calls (32 plans kept at most) | 18.9 MB | 6.42 MB (about 5.4 KB a plan) | 13.8 MB |
| the most over the whole run (`/usr/bin/time -l`) | 19.4 MB | | 14.5 MB |

Threads: 6. Their stacks reserve 2 MiB each but hold about 160 KB in RAM together.

**The live heap does not grow with requests**: it was 6,245,904 bytes after every page and
6,245,888 bytes after ten more rounds. RSS and footprint still rise slowly, because the
allocator keeps freed pages for reuse (11.2 MB of "Malloc Small" regions held for 6.4 MB of
live data) and because RSS also counts the program's code pages once they have been read
(about 10 MB of `__TEXT`, shared libraries included, on macOS).

**The biggest holders.** A build with symbols, run with `MallocStackLogging=1` and read with
`malloc_history -allBySize`, gives the allocation site of every live block. After every page
once:

| Holder | Live heap | Share |
|---|---|---|
| the nftables ruleset as JSON trees: `programs::nft::parse_ruleset` keeps each rule's statements as `serde_json::Value` (`Rule::expr: Vec<Value>`), and every job whose look reads `nft -j list ruleset` keeps its own parsed copy in its `Seen` (11 job files call it, at 2026-12-01). Measured before RQ-H3: since then `Ruleset` holds its parts behind an `Arc` (`programs/nft.rs`), so a clone shares them; not measured again | 3.8 MB | 59 % |
| the look cache's answers (`Lifecycle::looked`), one copy per job looked at. Measured before ARCH-17: now each answer is kept once per question (`Said`), 139,002 bytes after a full refresh of the recorded board (`a_full_refresh_runs_each_program_once_and_keeps_each_answer_once` prints it); not measured again | 0.87 MB | 14 % |
| other JSON parsing (settings files, `ip -j` outputs) | 0.67 MB | 10 % |
| the web server and the async runtime | 0.16 MB | 3 % |
| everything else (concepts, layouts, the guard, CSS) | 0.2 MB | 3 % |

The ruleset is the clear first: the board's recorded ruleset is 15.9 KB of text
(`packages/router/fixtures/board/nft-ruleset.json`), but each parse holds about 0.75 MB,
almost all of it `BTreeMap<String, Value>` nodes of 640 bytes (one per JSON object, of which
a ruleset has hundreds). A router with a few hundred rules multiplies that by every job that
reads them. Two ways to shrink it, both in `programs/nft.rs` (not this member's file; written
in the record as a proposal): keep only the fields the jobs read (the rule's text, its
comment, the few matches they compare) as plain `String`s, or parse `expr` into a small enum.
Either keeps the same behaviour and would take this part from megabytes to tens of
kilobytes.

Two smaller costs found while reading the code, both per request, are fixed: `Cached::answers`
is an `Arc<Answers>`, so a page view takes a counter increment, not a copy of its job's
answers; and `Lifecycle::order_look` builds only the one job it looks with (`registry::one`).

**The other memory in the budget:**

- **A login, and every agent request.** Checking a password, and checking the bearer token
  of every MCP or API request (`Guard::check_token` verifies the token against its stored
  hash each time), runs Argon2id with the argon2 crate's default parameters: 19 MiB of memory
  for a moment. `Guard::hashing` makes hashes run one at a time, so the peak is one hash,
  never one per visitor. It is not idle memory, and it is the largest short-lived cost wickd
  has. (The measurements above ran with `--dev`, which has no token, so they do not include
  it.)
- **Command outputs.** Each answer is at most `answer_limit_kib` (4 MiB); a look asks a few
  questions in at most 3 rounds, and one look per job runs at a time (`Wick::turn_to_look`).
- **Bounded lists.** Plans: `most_plans` (32) per asker, one per job and asker. How plans
  ended: 64 of each list (`ENDINGS_KEPT`). Sessions: `most_sessions` (16). Tokens:
  `most_tokens` (8). Live graph readings: a ring (`graphs.rs`, `READINGS_KEPT`), cleared
  after a gap. Health results: `history_kept` per check. Request bodies: `request_limit_kib`
  (64 KiB). Every input has a bound (`core/src/field.rs`: a text's `max_len`, a list's
  `max_lines` lines of at most `LONGEST_LIST_LINE` bytes).
- **The binary.** The board binary's size is measured by the gate (`scripts/check.sh`, under
  12,000,000 bytes, A153; the last measured size is in the README, "Run it on the board"); the
  manual chapters, layouts and CSS are in it as `&'static str` (code pages, read from flash
  when used), not on the heap.

## 9. What a contributor must not do

- **Hold a lock across a command**, except the lifecycle lock on the paths listed in
  section 5. Never hold the journal's, the guard's, the health monitor's or the `looking`
  lock while a program runs or a file is read through the machine, and never take the
  lifecycle lock while holding any of them.
- **Run a look or a command on the web server's thread.** Wrap it in `web::block`
  (`pages::blocking`). An `async fn` handler that locks the lifecycle directly stops every
  other page while it waits.
- **Look under the lifecycle lock when you could look first.** A new page or tool that shows
  a job calls `Wick::look_first` before it takes the lifecycle (as `look_before_job_pages`
  and `mcp::look` do).
- **Clone large values per request.** Answers, rulesets and settings files are large; pass
  `&` borrows, or share with `Arc` when a value must outlive the borrow. Clone a value only
  when the code needs a second, independent copy, and say why in a comment.
- **Keep parsed machine output you do not use.** A way's `Seen` and `Facts` live until the
  next look: keep the few fields the job reads, not the whole parsed document (section 8).
- **Grow a buffer without a bound.** Every list that grows with outside input (requests,
  lines, readings, plans, sessions, journal lines in memory) has a named limit, a parameter
  where an owner might want to change it, and a test that the limit holds. Read program
  output with the machine's answer limit, never with `read_to_string` on an unbounded pipe.
- **Store a borrowed value in a long-lived structure.** Settings, seen state and facts are
  `'static`: own your strings (`String`, not `&str`), and let serde give you owned values
  (`DeserializeOwned`).
- **Call `unwrap` or `expect`.** The workspace denies both (`Cargo.toml`, `[workspace.lints]`);
  a panic in a request ends only that request, but a panic while a lock is held poisons it.
  Return an error sentence instead.
- **Write `unsafe`.** The workspace forbids it; nothing here needs it.

To measure a change yourself: build with `cargo build --release -p wickd`, start
`target/release/wickd --machine simulated --dev --listen 127.0.0.1:<port> --settings <folder>`
(an absolute folder), read `ps -o rss= -p <pid>` and `heap <pid> | grep "All zones"` before
and after loading every page, and stop it by its pid. For allocation sites, build a copy
with `CARGO_PROFILE_RELEASE_STRIP=false CARGO_PROFILE_RELEASE_DEBUG=1` into another target
folder, start it with `MallocStackLogging=1`, and read `malloc_history <pid> -allBySize`. On
Linux, `/usr/bin/time -v` gives the maximum RSS and `heaptrack` the allocation sites.
