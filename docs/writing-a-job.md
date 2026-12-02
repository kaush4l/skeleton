# Writing a job (and its ways)

This is the standard every job in `packages/router/src/jobs/` follows. Every job in `registry.rs` is built.
Read this page with a few of them open beside you: `wireless_network/` (two ways, and a way with
numbers of its own), `address_pool/` (two ways), `road_map/` and `devices/` (one way each). If
this page and those files ever disagree, the files win and this page is wrong: fix it.

Words in **bold** are in [`GLOSSARY.md`](../GLOSSARY.md). A **job** is one issue the router solves
for people. A job is done in one or more **ways**: one program that does the work, and how to
drive it. The server holds each job, with its ways and settings, in a **concept** (`Concept`);
you never write that part.

For what happens around your job (who calls each of your functions, on which thread, under
which lock, and who owns the values you return), read the engineer's manual:
[`docs/engineering/working.md`](engineering/working.md) and
[`docs/engineering/ownership.md`](engineering/ownership.md).

## 1. What you write, and what you do not

You write two kinds of thing, both pure Rust with no input or output:

| You write | Trait | It owns |
|---|---|---|
| the **job**, once | `wick_core::Job` (`core/src/job.rs`) | settings, the form, checks, the page, the guide, parameters, the numbers it measures (metrics) |
| each **way** | `wick_core::Way<J>` (same file) | what it needs installed, what it may read and change (each change rated), how it looks, its plan, and anything only it needs: its own settings (`type Own`) and facts (`type Facts`) |

You never write:

- anything that runs a program or touches a file (the **machine** does that, `packages/router/src/machine.rs`);
- apply, keep or undo (the applier and the keeper do that, the same for every job);
- HTML (renderers turn your `Node` tree into HTML or text);
- the glue that holds a job with its ways (`Concept`, `packages/router/src/concept.rs`);
- the impact of a step (core works it out from your way's declaration);
- anything in the server: pages, the JSON API, MCP, the lifecycle view and the layouts find a new
  job through the registry (section 14), with no change of their own. When a job needs one more
  thing from the server (putting its work back at boot, a card of facts only wickd knows,
  something after Keep), it says so in its own declaration, `About::wickd` (section 4), and the
  server reads it there. The server keeps no list of job ids (a test checks, section 13).

The server only ever talks to a `Concept`. That type keeps every rule for you: only declared
looks are asked, typed values are checked before your job sees them, the job's and the way's
checks run before any plan, a plan with an undeclared command or a secret on a command line is
refused, each step is rated from the declaration, a change to an advanced setting makes the plan
high impact, and a plan with problems cannot run.

## 2. The folder

```text
packages/router/src/jobs/<job_id>/   (snake_case of the GLOSSARY id)
    mod.rs          the job: About, parameters, Settings, Seen, impl Job, form, checks, page, concept()
    <way>.rs        one file per way: WayAbout, its Own and Facts, impl Way<YourJob>, its plan, its tests
    <shared>.rs     only if two ways of this job share code: the ways import it, no other job does
                    (name_lookup/dnsmasq_common.rs)
docs/manual/<job-id>.md                  its chapter of the manual (built into the program)
```

`mod.rs` ends its non-test code with the one function the registry calls:

```rust
/// The concept: this job with its ways, best first.
pub fn concept() -> crate::concept::Concept {
    crate::concept::Concept::new(AddressPool).way(nm_shared::NmShared).way(dnsmasq::Dnsmasq).build()
}
```

Ways are listed best first. On first start, every available way looks, and the one that says it
is running (`Way::in_use`, section 8) is adopted. If several say so, the first listed is used and
the page says so; if none does, the first available one that can do the job here
(`Way::runs_here`: a kernel module, a program's version, judged from what it saw) is adopted with
whatever it saw (section 15.10). After that the job keeps that one way, until the owner hands it
to another way (section 15.9): every job with two ways or more should let the owner move between
them.
**A new way is a new file and one more `.way(...)` here.** The job's types never name a way: if
your way needs something the job's `Settings` or `Seen` do not hold, it goes in the way's own
types (section 6).

## 3. Names and the file header

- Plain names for types and functions (`AddressPool`, `road_map`, `Step::says`, `parse_road`); the
  expert term goes in the doc comment beside it.
- Every file starts with a `//!` header that a reader who reads only headers can follow, in this
  order: **the plain story** (what the job is for, in words a ten-year-old follows), **the expert
  terms** (standard names; RFC numbers only where you are sure), **what is read**, **what Apply
  does** (and what undo does).
- Comments say why, not what. Short functions. No macros of your own, no trait gymnastics.

The order of a job's `mod.rs`: header; `pub mod` for each way; `use`; `ABOUT`; its parameters;
named constants (with their source, like the US channel lists); the job struct; `Settings`;
`Seen`; `impl Job`; the form and reading it back; checks; the page; `pub fn concept()`; tests.

### 3.1 The rule: the concept follows the lifecycle

**In one sentence.** A job's code is laid out in the order of the lifecycle (declare, look,
choose, check, plan, show), one function does one step, and each layer calls only the layer
below it; only the machine touches the computer and only the applier runs a plan.

As you write it:

- **The order.** `mod.rs` as above, with `impl Job` in the trait's order: `about`, `page`,
  `fields`, `take`, `check`, `check_file`, `metrics`. A way's `impl Way` in the order of core's
  `trait Way` (`core/src/job.rs`), which is the lifecycle's: `about`, `looks`, `see`, `tuning`,
  `in_use`, `runs_here`, `adopt`, `fields`, `take`, `make`, `check`, `plan`, `stop`, `start`.
  Leave out what you do not need; keep the rest in that order.
- **The names.** The function that does a step is named for it: `looks`, `see`, `fields`,
  `take`, `check`, `plan`, `page`. When `Job::page` or `Job::check` hands the work on, it hands
  it to a function called `page` or `check`. A helper starts with its step's word
  (`see_country`, `check_channel`) or ends in what it draws (`survey_card`). A function in
  `programs/` that builds a command is named for the command (`hostapd::restart`), never for a
  step.
- **One function, one step.** A function's lines hold the words of one step only: a look
  (`Look::`, `answers.get`), a choice (`Field::new`, `changes.get`), a check (`Problem::`), a
  plan (`Command::`, `Step::new`, `Plan::new`) or a page (`Node::`). Reading the form may
  say a problem (`take`, section 9.2). A form's fields and its drawing are two functions.
- **The layers.** Your job names core, `programs/`, the shared facts (`net`, `address_plan`,
  `firewall`, `board/`) and its own folder; never another job, the machine, the applier, the
  journal, the registry or a clock (the table is in
  [`docs/lifecycle.md`](lifecycle.md), "The layers"). A program's file names core and the
  checked value types (`net`, `clock`) only. The registry's test of this reads every job file
  to its end, past a test module declared above the code.
- **Commands and programs.** A command is a step of a plan or a look; the applier hands it to
  the machine, and the machine starts the program. No other file of the server or the router
  package hands a command to the machine (`machine.run(`) or starts a program
  (`std::process::Command`, by any path or `use`). The few that must are listed by name, each
  with why, in `structure.rs`: `MAY_RUN_COMMANDS` (the applier, the lifecycle, the root
  helper) and `MAY_START_PROGRAMS` (the Linux machine, `wickd install`, the password prompt's
  `stty`). A file on a list that no longer does it fails too.
- **The sizes.** A function at most 100 lines, a file at most 1,500 lines outside its tests,
  nesting at most 6 levels. Split by step first, then by section of the form or card of the
  page. Nothing of 8 lines or more is written twice: move it below both copies.

`server/src/structure.rs` holds this in the gate, as nine numbers with named limits (`LIMITS`).
What is over a limit today is a row of its list `KNOWN`, each with the ticket that removes
it. It fails when something new is over a limit (`NEW`), when a known row grew (`GREW`), or
when a known row is no longer over its limit (`DONE`): your fix then deletes its row, so the
list only shrinks. Each failure names the file and line, the rule, and what to do.
`WICK_PRINT_STRUCTURE=1 cargo test -p wickd structure -- --nocapture` prints every number
over its limit. [`docs/lifecycle.md`](lifecycle.md), "Each job, step by step", shows for
every job which function does each step, made from the code by a test.

## 4. The job's declaration: `About`

```rust
pub const ABOUT: wick_core::About = wick_core::About {
    id: "address-pool",
    title: "Address pool",
    expert: "DHCP server (DHCPv4, RFC 2131): range, leases, static leases",
    summary: "Hands each device a free address when it joins, for a while.",
    parameters: &[SHORTEST_LEASE, LONGEST_LEASE, MOST_FIXED, MOST_OPTIONS],
    guide: include_str!("../../../../../docs/manual/address-pool.md"),
    source: file!(),
    wickd: wick_core::FromWickd::NOTHING,
};
```

- `id` is the GLOSSARY id and the layouts' id. It is also the settings file name
  (`/etc/wick/<id>.json` on the router); the backup job must name that file (section 14).
- `title` and `summary` are plain; `expert` holds the expert terms. Other pages and problems
  name your page by its `title` ("the Address pool page", section 9.2).
- `guide` embeds the manual chapter: the page shows it under "Learn".
- `source: file!()` feeds the lifecycle view (`/lifecycle`); a registry test checks the file exists.
- `wickd` says what the job asks of wickd beyond the lifecycle every job shares
  (`wick_core::FromWickd`, `core/src/job.rs`). Most jobs ask nothing more:
  `FromWickd::NOTHING`. Otherwise change only the part you need and keep the rest, as in
  `FromWickd { card: Some(WickdCard::Logins), ..FromWickd::NOTHING }`. It has four parts
  (quoted from `core/src/job.rs`; when the struct changes, change this list with it):
  - `at_restart` (`AtRestart`): what a restart does to the job's work, and so what
    `wickd apply-kept` does at boot (`server/src/boot.rs`, architecture A29):
    - `Kept`: the work lives in files programs read by themselves (a NetworkManager profile, a
      dnsmasq drop-in, a systemd timer); nothing needs putting back. Most jobs.
    - `Guard { table_file, first_guard_file, first_guard }`: the router's own guard. Only the
      gatekeeper has it. Every boot starts with the install's first guard (root loads it before
      the network, a smaller fallback guard under it); its kept table is then loaded over it,
      and if there is none or it will not load, the first guard stays (architecture A37, A102).
    - `FirewallTable { table_file }`: one firewall table of its own, loaded from its kept file
      before the network comes up, after the guard (door forwarding, address sharing, access
      rules, guest network, usage, name lookup's forced DNS, load balancing's arrival marks).
    - `PlannedAgain { why, watched }`: other work the kernel forgets (roads, rules, queues,
      whether the access point is on): once the network is up, wickd plans the job from its
      kept settings and applies what differs. `why` says what a restart wipes, in a few words;
      `watched: true` also puts it back once a minute while wickd runs, for work that can
      vanish without a restart (traffic shaping: a PPPoE login makes `ppp0` again; A101).
      Most jobs: `watched: false`.
  - `card` (`Option<WickdCard>`): a card of facts only wickd knows, drawn after the job's own
    page (`Logins`, `JournalChain`, `TimetableApprovals`, `BackupFiles`, `NewTunnelEnd`). The job draws
    nothing of it; `server/src/pages.rs` `wickds_own_card` hands it in. A new kind of card is
    a new `WickdCard` variant and one arm there: the only server change a job can need.
  - `after_keep` (`AfterKeep`): what wickd does once the job's plan is kept, besides saving
    its settings. `SaveSettings` for every job but the schedules job
    (`StoreTimetableApprovals`).
  - `needs_guard` (`Option<&'static str>`): which of the job's rules work only while the
    router's guard (the gatekeeper's table) runs, in a few words, or `None`. While that table
    is not loaded, the job's page and plans say those rules do nothing yet (A135). Road rules
    set it for their `mark road N` rules.

## 5. Parameters: no magic numbers

Every number that tunes behaviour is a `Parameter`, declared once with its help, unit, default and
range. Logic reads the parameter, never a literal.

```rust
pub const SHORTEST_LEASE: Parameter = Parameter {
    key: "shortest_lease_seconds",
    label: "Shortest lease allowed",
    help: "The shortest time this page accepts for lending an address. Very short leases make devices ask again and again.",
    unit: "seconds",
    default: 120,
    min: 120,
    max: 86_400,
};
```

- Keep the chosen values in your settings as `#[serde(default)] pub tuning: Tuning`. Only values
  that differ from the default are stored.
- Read a value with `settings.tuning.get(&SHORTEST_LEASE)`.
- Show them on the form: `fields.extend(s.tuning.fields(ABOUT.parameters));` (they appear under
  "Advanced details").
- Take them from changes: `s.tuning.apply(changes, ABOUT.parameters);`.
- Refuse hand-edited files out of range: `fn check_file(&self, s: &Settings) -> Vec<Problem> {
  s.tuning.check(ABOUT.parameters) }`.
- A number that is a fact, not a choice (a radio's capability flags, a country's channel list) is
  a named `const` with a comment saying where it comes from, not a parameter.
- Server-level numbers (keep window, timeouts, size limits, session limits) are not yours: they
  are in `server/src/config.rs` `PARAMETERS` and `wickd.json`.

**A way may have numbers of its own** (architecture A30). A number that only one way is tuned by
(the hostapd way's "Most devices at once", hostapd's `max_num_sta`) is not the job's: another way
of the same job may have other numbers, or none. Declare it as a `Parameter` like any other, list
it in the way's `const PARAMETERS`, keep a `Tuning` in the way's `Own`, and say where it is:

```rust
impl Way<WirelessNetwork> for Hostapd {
    type Own = Own;   // pub struct Own { ..., #[serde(default)] pub tuning: Tuning }
    type Facts = Facts;
    const PARAMETERS: &'static [Parameter] = PARAMETERS;
    fn tuning(own: &mut Own) -> Option<&mut Tuning> {
        Some(&mut own.tuning)
    }
    ...
}
```

The concept does the rest: it draws them under "Advanced details" after the job's own, takes and
checks them, refuses a hand-edited file with one out of range, and rates a change to one as high
impact. Their values are stored in the settings file under `"way_settings"`. Their keys must not
reuse the job's (a registry test checks), and each needs its `### <label>` heading in the guide
like every field (section 12). Most ways have none: the default `PARAMETERS` is empty and the
default `tuning` returns `None`.

## 6. Settings and seen state, the job's and each way's

- `Settings`: what the owner wants. `#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize,
  Deserialize)]` and `#[serde(deny_unknown_fields)]`, so a typo in a hand-edited file is an error.
  It may hold secrets; it is written owner-only (mode 0600) as
  `{"way": "<way id>", "settings": { ... }, "way_settings": { ... }}` by `Concept`.
- **Values that end up in a file or on a command line are checked types**, not `String`s: a type
  whose only constructor refuses a bad value, and which serde reads through the same check
  (`#[serde(try_from = "String", into = "String")]`). The address pool's `Fixed` holds a `Mac`
  (one device's own: not group, not zero), an `Ipv4Addr` and an optional `HostName` (RFC 952/1123,
  not a reserved name such as `wpad`); the wireless job holds an `Ssid` (at most 32 bytes, no
  control characters) and a `Passphrase` (8 to 63 printable ASCII, `{:?}` shows "(hidden)"). Then
  a renderer cannot write a bad value, and a hand-edited file with one does not load. **One
  checked type per idea, used by every job; never write a second one:** `net.rs` (`IfName`,
  `Mac`, `HostName`, `DomainName`, `parse_port`), `address_plan.rs` (`Prefix`, the one overlap
  check, private and shared ranges, `is_behind_another_nat`), `clock.rs` (`Days`, `TimeOfDay`),
  `firewall.rs` (`Ports`, `Protocol`, `Label`). A job-specific type builds on them (the guest
  network's address is a `Prefix` with its own rules on top). The same goes for readers: one
  file in `programs/` per program, one question per fact (a unit's state is always
  `systemctl::active_state`, the uplink always `ip::uplinks`).
- `Seen`: what the machine is doing, as the job sees it. Every way fills the same facts from its
  own source. Add a `source: String` ("Read from: ...") and `notes: Vec<String>` (what could not be
  read) and show both on the page. Seen state is never stored.
- **What only one way needs goes in that way's own types**, never in the job's:
  - `type Own` (the way's own settings): the hostapd way's bridge, the NetworkManager way's profile
    name, and the values of the way's own parameters (section 5). `Clone + Default + PartialEq +
    Serialize + Deserialize`, `deny_unknown_fields`. Stored under `"way_settings"`, left out when
    it is the default. It comes from `Way::adopt`; the owner changes it by editing the file, or on
    the form if the way gives `Way::fields` and `Way::take` (their keys must not reuse the job's:
    a registry test checks).
  - `type Facts` (what only the way needs from the machine): the hostapd file as it is now, the
    NetworkManager profile, the version of NetworkManager. Made by `Way::see` on every look, never
    stored.
  - A way with neither writes `type Own = (); type Facts = ();`.

## 7. The way's declaration: `WayAbout`

```rust
pub const WAY: WayAbout = WayAbout {
    job: "address-pool",
    id: "dnsmasq",
    title: "dnsmasq of its own",
    trade_off: "You choose the range and the lease time, and a new fixed address needs only a reload (nobody drops); ...",
    reads: &[ip::READ_ADDRESSES, dnsmasq::READ_OWN_LEASES, Allow::File { path: "/etc/wick-dnsmasq/*.conf" }, ...],
    changes: &[
        Change::high(Allow::File { path: "/etc/wick-dnsmasq/*.conf" }, "sets the range and lease time every device gets"),
        Change::high(
            Allow::Program { program: "systemctl", args: &["restart", "wick-dnsmasq@*.service"] },
            "restarts the address pool: devices asking for an address wait a few seconds",
        ),
        Change::low(Allow::File { path: "/etc/wick-dnsmasq/*.hosts" }, "writes the fixed-address list; nothing reads it until a reload"),
        Change::low(
            Allow::Program { program: "systemctl", args: &["reload", "wick-dnsmasq@*.service"] },
            "makes dnsmasq re-read its fixed-address list; nobody is dropped",
        ),
    ],
    needs: &[
        Need { thing: Thing::Program("dnsmasq"), why: "is the address pool", install: "apt install dnsmasq-base" },
        Need { thing: Thing::File(UNIT_FILE), why: "starts one dnsmasq per home network", install: "copy the unit from the guide ..." },
    ],
    source: file!(),
};
```

Every change is **rated** where it is declared: `Change::high(allow, does)` or
`Change::low(allow, does)`, where `does` finishes "it ..." in plain words and is shown on the page
beside the allowance. A step's impact is the highest rating of every command it runs and every
undo command (core works it out in `Proposal::from_way`; a way cannot set it). So the same command
is rated the same in every job that runs it: restarting hostapd is high in the Wi-Fi job and in
the address pool. How to rate (section 10.8 says more):

- **High**: restarting or bringing up an interface, a profile, a bridge or an access point;
  changing the firewall, the uplink, the radio or Wi-Fi security, routes, admin settings; anything
  that, with a wrong value, could cut someone off or open the router up.
- **Low**: only a change that cannot do that whatever its value: a program re-reading a list
  without dropping anyone, after the job's checks refused the values that could hurt (the address
  pool refuses a fixed address another device holds, and reserved names).

### 7.1 Allowances: the whole reach of a way, as data

There is no global list of programs or folders. A way may read and change exactly what its
`reads` and `changes` say, and nothing else. An allowance is a pattern written the way the command
reads (`core/src/reach.rs`):

| Pattern | Means | Example |
|---|---|---|
| a word | exactly that word | `connection`, `-j` |
| `*` (alone or inside a word) | exactly one **name**: letters, digits, `.`, `_`, `-`, `@`; never a path, never starting with `-` | `hostapd@*.service`, `iw dev * station dump` |
| `?` | one **value**: any text, even empty, that does not start with `-` | `ipv4.shared-dhcp-range ?` |
| `…` as the last word | any further values, none starting with `-` (the one Unicode character `…`, U+2026; three dots are just a word) | `ip route replace …` |
| a file path with `*` | one name in that one folder | `/etc/hostapd/*.conf` |
| `Allow::Probe(kind)` | a small network test the machine does itself, no program started: `Tcp`, `Http` or `Dns` ([`wick_core::Probe`], `packages/router/src/probe.rs`), to a target the job's checked settings name, with its own time limit; reading only, never a change | `probe tcp`, as `Look::Probe(Probe::Tcp { .. })` (the health checks) |

Rules that keep allowances tight:

- **No free word may start with `-`.** A value (a name, an address) can never turn into an option
  of the program it is passed to. Fixed words in the pattern may (`-j`, `-6`).
- Prefer exact patterns (`iw dev * station dump`) over open ones (`…`). Use `…` only where the
  argument list really varies (routes).
- A file a way may change it may also read (the applier keeps a copy before writing).
- Paths are absolute and never contain `.` or `..`.

Where allowances are enforced, three times, so one mistake is not enough:

1. **Core, when looking**: `Concept::look` checks every `Look` with `reach::check_look`; an
   undeclared one is never asked, its answer is the refusal (`packages/router/src/concept.rs`).
2. **Core, when planning**: `Proposal::from_way` runs `reach::refused_commands` over every command
   and every undo command; an undeclared one, or a secret on a command line, makes the plan a
   problem that cannot run. It also rates each step with `reach::impact_of` (`core/src/job.rs`,
   `core/src/reach.rs`).
3. **Both machines, before doing anything**: `admit_look` and `admit_command`
   (`packages/router/src/machine.rs`) in `linux.rs` and `simulated.rs`.

The page prints the active way's declaration ("What this page may read and change on the
machine"), so the code documents itself.

### 7.2 Needs, and the start-up probe

`needs` lists what must be installed: `Thing::Program("hostapd")` (looked up only in `/usr/sbin`,
`/usr/bin`, `/sbin`, `/bin`) or `Thing::File(path)`. Give `why` (finishes the sentence "it ...")
and `install` (the exact command). At start, `Concept::probe` checks every way; a way with a
missing need is never active, and the page shows "needs something" with the install command
instead of breaking. Layouts still list the job.

### 7.3 The trade-off line

One line that tells a person why to pick this way over another. Be honest about the cost. The
NetworkManager hotspot way says it cannot set the width, mix WPA2 with WPA3, or change the
password safely; the hostapd way says its file must be written as root. The ways card shows
every way's trade-off, even though the job keeps the way it found (section 15.9).

### 7.4 The root helper: who runs what you declared

On the router, wickd runs as the user `wick`, with no special powers. Anything that needs root
(running `nmcli`, writing `/etc/hostapd/*.conf`) it asks of the **root helper**: a small part of
the same program that runs as root and faces no network (`wickd helper`,
`server/src/helper.rs`, its own unit `server/systemd/wick-helper.service`; architecture A44).
The helper trusts nothing it is sent. For each request it finds the asking way in its own
compiled-in list, checks the program and its arguments (or the file's path) against that way's
declaration, and only then runs it, as an argument list, never a shell.

What that means for you:

- **The helper's list of ways is your declaration.** `helper::known_ways` is every way of every
  job in `registry::built()`, so a registered way is known with no list of its own. A command
  your way did not declare is refused by the helper too: a fourth lock after the three of
  section 7.1.
- **A new folder you write in must be in the helper's unit.** systemd lets root write only the
  folders the unit names. If your way declares a file change in a folder no way used before,
  add that folder to `ReadWritePaths=` (with a leading `-`, so a missing folder never stops the
  helper at boot) and to the `mkdir -p` list on the `ExecStartPre=` line of
  `server/systemd/wick-helper.service`. The test
  `the_helpers_unit_lets_root_write_exactly_the_declared_folders` (`server/src/helper.rs`)
  works the list out from every declaration and fails until the unit says exactly the same.
- **Some files may not make root run anything** (`helper_content::content_problem`). A systemd unit
  under `/etc/systemd/system/` may hold only the keys the schedules job writes, and its one
  program leaves a note file. A dnsmasq file may not hold an option that runs a program or reads
  more settings (`dhcp-script`, `conf-file`, `conf-dir`, `servers-file` and the rest of
  `DNSMASQ_NEVER` in `server/src/helper_content.rs`). A sysctl file may set network keys (`net.`) only. If your way must write
  something else there, the helper refuses it: change that rule on purpose, with the reason,
  never around it.
- **The router's folders are fixed** (architecture A47): settings in `/etc/wick`, wickd's state
  in `/var/lib/wick`. A file your job keeps for wickd is spelled out with those paths (a
  declaration is a fixed pattern), and the test `every_file_the_jobs_keep_for_wickd_is_in_its_two_folders`
  (`server/src/main.rs`) ties the ones wickd reads to the two constants.

## 8. Looking: questions in rounds

```rust
type Own = Own;       // or ()
type Facts = Facts;   // or ()
fn looks(&self, settings: &Settings, own: &Own, seen: &Seen, facts: &Facts) -> Vec<Look>;
fn see(&self, settings: &Settings, own: &Own, answers: &Answers) -> (Seen, Facts);
```

- `looks` gets what was seen so far. Round one asks what you can know at once; after `see`, ask
  for more (the devices way first finds the access points and bridges, then asks for their station
  lists and lease files; the NetworkManager pool way asks for the pool fields only once
  `nmcli --version` says they exist). At most `LOOK_ROUNDS` (3) rounds.
- **Never ask a question that is sure to fail on some versions.** A program that refuses an unknown
  field fails the whole command (NetworkManager 1.46 and `ipv4.shared-dhcp-range`). Ask the version
  first, or ask only what every version has, and say on the page which version decided what.
- **Ask each family separately** when a program can print both (`ip -j -4 ...` and
  `ip -j -6 ...`), and test that nothing appears twice.
- `see` turns every answer so far into a fresh `Seen` (and the way's own `Facts`). A failed look
  must not crash anything: record what could not be read in `notes` and show it.
- `in_use(seen, facts)` says whether this way is the one running now. **It is a positive claim**
  (architecture A32): say yes only for what your own program shows it is doing ("my profile is
  up", "my drop-in names servers"), never for "the other way is not running". Two ways of one job
  must never both say yes on the same machine, or a third way could not be added without changing
  them. The concept warns on the page when two do, and the test
  `on_the_recorded_board_at_most_one_way_of_each_job_says_it_runs` (`concept.rs`) checks the
  recorded board. The default says no.
- `adopt(seen, facts)` turns what is running into settings, the job's and the way's own, so the
  first start changes nothing.

### 8.1 Readers in `programs/`

Parsers for program output live in `packages/router/src/programs/`, one file per program, each
holding the allowance, the question and the parser together:

```rust
pub const READ_ROUTES: Allow = Allow::Program { program: "ip", args: &["-j", "route", "show", "table", "all"] };

pub fn routes() -> Look {
    Look::command("ip", &["-j", "route", "show", "table", "all"])
}
```

- **Prefer stable interfaces**: JSON output (`ip -j`, `nft -j`, `tc -j`), control interfaces
  (`hostapd_cli`), terse modes (`nmcli -t`). Human text (`iw`) is a fallback; its authors say it
  may change. When a way falls back, its `see` says which source it used (the hostapd way:
  "Read from: iw, because hostapd's control interface could not be asked (...)").
- Parsers are strict and tolerant at once: unknown lines are skipped, missing fields are `None`,
  a whole answer that cannot be read is an error sentence. Never `unwrap` on outside input.
- Test every parser against real output recorded on the board, in
  `packages/router/fixtures/board/`. Before a new recording is committed, clean it with
  `python3 -I scripts/sanitize-fixtures.py packages/router/fixtures/board` (it reports; add
  `--write` to change): hardware addresses, connection ids, the host name and the Tailscale
  network become stand-ins, and `fixtures/README.md` lists what was replaced. The tests in
  `programs::private_values` fail if a private value is left (architecture A36). When a real
  output cannot be recorded (it needs root, or the board does not run that way), write a
  synthetic one: its first line says **synthetic** and why, and `fixtures/README.md` lists it.
- If the simulated machine should answer a new command, add the recording to the `RECORDED`
  list in the reader's own file in `programs/`, keyed by the reader that asks (section 13).

## 9. The form and the checks

### 9.1 Fields

`Field::new(key, label, expert, help, kind, value)`; `.advanced()` moves a field under "Advanced
details". Every field has plain `help` (shown behind its `?`) and an `expert` note. Kinds
(`core/src/field.rs`):

| Kind | For | Shape checked before your job sees it |
|---|---|---|
| `Text { max_len }` | one line | length, no control characters |
| `Secret { max_len }` | passwords | length, no control characters; never filled in; empty means "keep the current one" |
| `Number { min, max, unit }` | whole numbers | in range |
| `Choice { options }` | one of a list | one of the options |
| `Toggle` | on/off | becomes `on` or `off` |
| `Lines { example, max_lines }` | lists, one per line | line count, each line at most 4,096 bytes (`LONGEST_LIST_LINE`), no control characters |

Basic fields are what most people change; advanced ones are fine tuning and parameters. Labels
must match the `### <label>` headings in your guide exactly (section 12).

Two more touches a field may ask for:

- `.rows(&["name", "hardware address (MAC)", "always, or days", "time span (21:00-07:00)"])` on a
  `Lines` field draws the list as rows, one input per word, named in order; the last word takes
  the rest of the line (architecture A60). It stays lines underneath: the server joins the rows
  back into lines before your job sees them, and the plain-lines box wins when it was changed.
  So `Job::take` reads lines either way. Use it for lists people edit often (door forwarding's
  doors, the address pool's fixed addresses, access rules, the timetable).
- `.current_password()` on a `Secret` that asks for the password already in use (to check it is
  the owner), not a new one, so the browser offers the saved password.

### 9.2 Who checks what

| Step | Where | What |
|---|---|---|
| shape | `Changes::check` (core, automatic) | known key, right kind, bounded length |
| reading | `Job::take(&self, settings, changes) -> Vec<Problem>` | put values into settings, through their checked types; a list line that cannot be read is a problem naming its line |
| the way's own | `Way::take(&self, own, changes)` (only with `Way::fields`) | the same, for the way's own settings |
| meaning | `Job::check(&self, settings, seen)` | rules for every way (channel valid for the band, pool inside the home network, a fixed address nobody else holds now) |
| this way's limits | `Way::check(&self, old, new, own, seen, facts)` | what this way cannot do ("NetworkManager 1.46 chooses the range itself; use the dnsmasq way") |
| hand-edited file | `Job::check_file`, and the checked types | parameters in range; a bad value in a checked type refuses the file |

`Job::fields`, `Job::take`, `Job::check`, `Way::check` and `Way::plan` have no default: write
them even when there is nothing to do (an empty form, `Vec::new()`, `Plan::empty()`), with a
comment saying why. The lifecycle view points at each of them in your file, and a test checks
that it is there.

A form value has one spelling: a toggle is `on` or `off`, a number is digits with an optional `-`
(`Field::accept` refuses `yes`, `+7`, ` 7 `); bytes that were not UTF-8 are refused. Fields under
**Advanced details** (`.advanced()`, and every parameter) are limits and safety switches: a change
to one makes the plan high impact, so an agent's change to it waits for the owner. Put a switch
that loosens a check there (the road map's "Allow changing the road to the internet").

Problems are plain sentences a person can act on, attached to their setting when they have one:
`Problem::about("first", format!("The pool must be inside the home network {home}."))`.

When a problem sends the owner to another job, name that page as **"the <Title> page"**, with the
other job's exact `title`: "Give that device a fixed address on the Address pool page first." The
page turns those words into a link (`server/src/pages.rs` `named_pages`, test
`a_problem_that_names_another_page_links_to_it`).

### 9.3 The page

`Job::page` draws the job's facts as a `Node` tree; the concept adds the title, the ways card, the
form, the declaration, what was read and the guide around it.

- **Start with the "now" card**: the first card says what the job is doing right now, in one card
  (architecture A57). The status page and a layout's state pages show only that card
  (`Node::first_card`), so it must make sense alone.
- **Anchors for the old menus.** Draw `Node::anchor("<section>")` at the card each old menu item
  means, and a `Node::not_here(&[("<section>", "why")])` card for a part you do not do yet
  (section 14).
- **A line for another job.** Your page may offer a button that opens another job's page with one
  line added to one of its list settings: `Action::suggest("access-rules", "rules", &line)`
  (the devices page's "Pause"; architecture A58). The line is only written into that form.
  Nothing is checked or planned until the owner sends it, so one job still never changes
  another job's settings.
- **Place pages** (architecture A55). An old page often held several jobs (DD-WRT's Basic Setup).
  A layout lists such an item's other jobs in `also`, each with the old page's words for it and
  the `fields` it showed, by key. wickd draws that item as one page (`/old/<layout>/<n>`): your
  part shows only those fields (all of them when the layout lists none), or only your "now" card
  when the item shows state. Each part's form makes its own job's plan, never one across jobs.
  So keep two promises: `Job::take` changes only the keys it is sent (a field the place did not
  show is not in `changes`), and a field's key, once a layout names it, does not change (test
  `the_built_in_layouts_have_no_mistakes`, `layout.rs`).

### 9.4 Metrics: the numbers the job measures

A **metric** is one number the job measures now: devices on the Wi-Fi, bytes sent today, names
the ad block turned away, a radio's noise. The job lists them in `Job::metrics`, from its
settings and what it saw; the default returns none. Each is a `Metric` (`core/src/metric.rs`):
a stable key, the plain words, the expert term, and a `Reading` that carries its unit.

```rust
fn metrics(&self, _settings: &Settings, seen: &Seen) -> Vec<Metric> {
    let joined = match &seen.stations {
        Ok(list) => Reading::Count(list.len() as u64),
        Err(why) => Reading::Unknown(why.clone()),
    };
    vec![Metric::new("devices_joined", "Devices on the Wi-Fi", "associated stations", joined)]
}
```

- **Pick the unit, not a string.** `Reading` has `Count`, `Bytes`, `BitsPerSecond`, `PerMille`
  (tenths of a percent: `425` is 42.5 %), `Dbm`, `Microseconds`, `Milliseconds`, `Seconds`, `Megahertz`, `State
  { words, good }` and `Unknown(why)`. Whole numbers only, so a reading compares and stores
  exactly; `Reading::text` writes it the way a person says it ("12.3 MB", SI prefixes,
  k = 1000).
- **Never a zero for "not known".** A number the job could not read (the source needs root, the
  program is missing) is `Reading::Unknown` with the reason, so no page draws a conclusion from a
  source it could not read (judging BD-05).
- **From the look only.** Metrics are worked out from `Seen` (and the settings), like the page:
  no extra input or output. A number only the way can read goes into `Seen` from `Way::see`.
- **Keys are for good.** A metric's key, once shipped, does not change: pages, MCP and the
  concept index find it by key.
- **The chapter lists it** under `## What this job measures` (section 12): key, what it counts,
  its unit and where it is read from.

(`Concept` does not yet hand a job's metrics to the server: the member adding the metrics card
adds that method. Until then, test `Job::metrics` through the job itself.)

## 10. The plan: safety rules

```rust
fn plan(&self, old: &Settings, new: &Settings, own: &Own, seen: &Seen, facts: &Facts) -> Plan;
```

1. **Argv only, never a shell.** `Command::program("systemctl", &["restart", &service])` or
   `Command::program_with(program, args)`. There is no way to run a shell line, and there must not be.
2. **Secrets go into files, never onto command lines.** Mark them:
   `Command::write_file(&path, file).hiding(&new.password)`. Every display (`shown`, `short`, `{:?}`,
   the plan page, the journal, MCP, the API) prints `(hidden)`, and a file that holds a secret is
   written owner-only. A `Command::Run` that holds a secret is refused automatically. If a program
   only takes the secret as an argument, that way cannot change it: say so as a `Way::check`
   problem (see `nm_hotspot.rs`).
3. **Render configuration files only from checked types.** A value written into a config file
   must not be able to start a new line or option, and the type is what guarantees it (section 6):
   the hostapd file takes an `Ssid` and a `Passphrase`; `dhcp-host=` lines are built from a `Mac`,
   an `Ipv4Addr` and a `HostName`. A secret that also appears elsewhere in the rendered file would
   hide that part of the plan: refuse it in `Way::check` (the hostapd way does).
4. **Write whole files.** The applier reads the old content before a write or removal and puts it
   back on undo. Undo runs in this order for each step: put back every file, then run the step's
   undo commands. So "write file, restart service" undoes as "put the old file back, restart".
5. **Undo commands put back exactly what was seen**, not what old settings say: the address
   pool's undo uses the range it read from the profile; the road map's undo of a `replace` puts
   back the route that was at that place, as it was read (next router, connection, source, maker),
   and deletes only when there was none. Compare destinations as parsed values, never as text
   (`default`, `0.0.0.0/0` and `0/0`-like spellings are one route).
6. **One step per thing that can fail on its own.** A step's commands run in order; a failure
   undoes that step and every step before it.
7. **Say what people will notice**: `.notice("Wi-Fi devices drop for about 5 s while the access point restarts.")`.
   Warn when the owner could be cut off and must reconnect before Keep.
8. **Impact comes from the declaration.** You do not mark steps; you rate each change in
   `WayAbout.changes` (section 7), and a step is as risky as its riskiest command. To make a gentle
   change possible, give the way a gentle command and rate it low (the dnsmasq way reloads its
   fixed-address list instead of restarting); never rate a restart low. An agent may apply
   low-impact plans itself (one at a time, with a pause between them); high-impact ones wait for
   the owner's approval. Test the impact of your plans (section 13).
9. **Idempotent.** If nothing on the machine needs to change, return `Plan::empty()`. Compare what
   matters (the hostapd way compares the file's meaningful lines).
10. **Know the board's side effects.** A step that re-activates the home bridge must also restart
    hostapd on the bridge's access points, because hostapd adds the radio to the bridge itself
    (`programs/nmcli.rs` `bring_up_bridge`, which every job that does it uses).
11. **Check a generated file with its program before it goes live**, when the program has a
    checker: write a staging copy first, run the checker on it as the step's first command, and only
    then write the live file and restart (`dnsmasq --test --conf-file=<staging>`,
    `nft -c -f <staging>`). Declare the staging path and the checker (rated low: they change
    nothing anyone uses). A failing checker fails the step before the live file is touched.

## 11. Rules the networking jobs follow (from `docs/research/networking-sources.md`)

These were agreed before the jobs were written, and every built job follows them. A new way of
one of these jobs follows them too.

- **Gatekeeper and the other firewall jobs.** One nftables table per job (`table inet
  wick_<job>`, architecture A22). Generate the whole table as one file; validate it with
  `nft -c -f <file>`; load it atomically with `nft -f <file>`. Use the `inet` family so IPv4 and
  IPv6 cannot diverge: default-deny inbound on the uplink for **both**. Keep
  `ct state established,related accept` first. Answer the admin doors only on loopback, the home
  connections and the tunnels named for them, by input interface, whatever address is knocked on
  (A40). Keep the ICMPv6 types RFC 4890 lists and the DHCP/DHCPv6 client replies on the uplink
  open. Show foreign nft tables (NetworkManager's, Docker's, Tailscale's) and never change them.
  Every firewall step is high impact. A table the kernel forgets at a restart is put back at
  boot, before the network (`AtRestart::FirewallTable`, section 4).
- **Address pool and IPv6.** DHCPv6 is **RFC 9915** (January 2026), which obsoletes RFC 8415. The
  pool must exclude the router, the network and broadcast addresses, and must never lend a fixed
  address to another device (dnsmasq skips reserved addresses, so a fixed address may sit inside
  the range). Never send router advertisements with a non-zero router lifetime while there is no
  IPv6 upstream. Never run a DHCP or DHCPv6 server on the uplink.
- **Tunnel (WireGuard).** `wg show <if> dump` prints private keys: never show, log, journal or
  return it through MCP; parse only the public fields. Key files are mode 0600. AllowedIPs must not
  overlap between peers. A full tunnel keeps the endpoint route outside the tunnel.
- **Name lookup.** Never answer DNS on the uplink. Keep IPv4 and IPv6 DNS settings in step. The
  local domain defaults to `home.arpa`. Writing local names is high impact (a wrong name
  redirects the whole home), and a local name may never be one of the names wickd's own pages
  answer to, which wickd publishes in `/run/wick/admin-names` at start (architecture A43).
- **Blocklist.** Only ever answer "no such name" or the null address; ignore the IP column of
  hosts-format lists. Lists are fetched at runtime by the owner's choice over HTTPS, size-capped,
  strictly parsed, last-known-good kept. Never block the router's own needs (NTP, updates, list
  sources, the configured upstream).
- **Road map and road rules.** Reject a gateway that is not another machine on a connected
  network, routes to the router's own addresses, to special ranges, and into connected networks.
  IPv4 and IPv6 are separate tables and rules.
- **Door forwarding.** Targets need a fixed address; never forward the router's own admin or MCP
  ports; detect double NAT (an RFC 1918 or 100.64.0.0/10 uplink address) and say forwarding cannot
  work.
- **Traffic shaping.** Shape the uplink only, below the real line rate, with the right overhead.
- **Health checks.** Probes leave through the interface under test, each with one time limit for
  the whole test (A52). The up/down rule is `wick_core::health` (thresholds are parameters), and
  the results are written as a typed `Verdict` for other jobs to read. Recovery actions are not
  built; when they are, they are capped and back off, and never start a reboot loop because the
  upstream is down.
- **Devices, usage.** Host names and vendor strings come from the network: escape them (the
  renderers do), strip control characters and cap length before they reach text or an agent
  (`devices::safe_name`). Per-device history is personal data.
- **Wireless.** The country code is the owner's real one; never offer WEP or TKIP; a radar channel
  needs a notice about the listening time.

## 12. The manual chapter

`docs/manual/<job-id>.md`, embedded by `guide: include_str!(...)` and shown on the page under
"Learn". It has two readers at once: a ten-year-old learning networking, and an expert who wants
to check every claim. Plain short sentences; define a word before you use it. Sections in this
order:

1. `# <Title>` and a story a ten-year-old can follow.
2. `## How it really works`: standard names; RFC numbers only where you are sure.
3. `## The ways`: every way, its trade-off, what it needs, what it reads, what it cannot do.
4. `## What this page shows`.
5. `## What this job measures`: each metric (`Job::metrics`, section 9.4) with its key, what it
   counts, its unit and where it is read from; or, while the job measures nothing, a sentence
   that says so and names the numbers the page shows as facts.
6. `## Settings`: a `### <exact field label>` heading for **every** field, the job's parameters
   and each way's own parameters included (every way's, not only the one in use). Each field's `?` links to
   `#guide-<slug of the label>`, so the heading text must match the label exactly (the registry
   test `every_field_has_a_heading_in_its_guide_so_its_help_can_link_there` checks). Under a
   number's heading, give its **unit, default and range** as the code declares them:
   "Unit: devices. Default 32, range 1 to 2007." Every other option states its default too
   ("Default: off.", "Default: automatic."), except a secret, a list or an empty text. A job
   whose ways hand over has a `### Way` heading too (section 15.9); its default is the way found
   running at first start, else the first that can run. The test
   `every_job_way_and_option_is_explained` (`packages/router/tests/every_concept_is_explained.rs`)
   checks every heading, default, unit and range, for every way's options.
7. `## Exactly what Apply does on the board`: the exact commands, the undo, the impact, what
   people notice.
8. `## Safety notes`.
9. `## Sources`: the primary sources the chapter leans on (RFCs, the program's own manual or
   source at a named version, the kernel's documentation), each with the section the claim comes
   from: "RFC 4787, section 4.3 (REQ-5)", not only "RFC 4787". A number quoted from a document
   (a timer, a limit) names its section where it is used too.

Only the safe Markdown subset the renderer understands: `#` to `###` headings, paragraphs, `-` and
`1.` lists (an item may run over several lines, indented; a list may hold a list; a numbered list
keeps counting), fenced code, inline `code`, `**bold**`, `[links](https://...)` or relative links,
simple pipe tables. No HTML. The test `no_list_item_in_any_chapter_is_cut` (`server/src/html.rs`)
renders every chapter and checks no list item is cut in two.

## 13. Tests

Tests are named as sentences (`a_pool_outside_the_home_network_is_a_problem`). Each job and way
has, at least:

- **Parser tests** against the board's fixtures (in `programs/`).
- **One test per check**, saying the problem in words.
- **A plan test** that asserts the exact commands and the exact undo commands, and the impact.
- **An idempotence test**: no change means `plan().is_empty()`.
- **A secrets test** when the job has secrets: the secret is in neither the page labels, nor any
  field value, nor any `Command::shown`.
- **An impact test**: assert `step.impact()` and `proposal.impact()` for each kind of plan; the
  rating is part of the way's contract.
- **Tests through `Concept` with the simulated machine**, on a board from the test module
  `simulated::test_board` (ARCH-4). It starts from the board as recorded, takes what differs
  by name, and hands the job back probed, adopted and looked at, in one line:

```rust
use super::super::concept as this_job;
use crate::simulated::test_board::{adopted, Board};

let concept = adopted(this_job()); // the board exactly as recorded
let concept = Board::recorded()
    .answer(ip::rules_v4(), RULES) // this look answers with this text
    .answer_with(nft::ruleset(), Answer::Failed("Operation not permitted".into()))
    .file(DROP_IN, TEXT) // a file on the board, as if a plan wrote it
    .adopted(this_job());
```

Then propose with typed pairs, exactly as a form or an agent would:
`concept.propose(&[("channel".to_string(), "36".to_string())])`.

The rest of the board's interface: `changing(look, |text| ...)` changes the recorded answer
(said again for one look, the changes follow each other); `listing_first(look, items)` puts JSON
items first in a recorded list (`ip -j addr`, a route); `without(thing)` leaves a program out;
`with_guest_network()` and `with_three_networks()` add the guest network and an `iot` one as
the home network job would make them; `look_again(&mut concept)` is the page's next look;
`machine()` is the simulated machine underneath (what it ran, the files it keeps). A `Board` is
a `Machine`, so a plan can run on it (`applier::apply(&board, ...)`). A test that shares one
`Simulated` between jobs uses `adopted_on(&machine, concept)`. Hand-written answers are
**synthetic**: say so in a comment.

A new reader in `programs/` brings its recording in its own file: add it to that program's
`RECORDED` list (`Recorded { asks: reader, said: include_str!(...) }`), and the simulated machine
answers with it; `simulated.rs` does not change.

Tests that check every built job for you, so a new job is held to them with no work of yours:

- the registry's (`packages/router/src/registry.rs`):
  `every_built_job_has_its_guide_and_its_source_file` (guide longer than 200 bytes, `source`
  files exist, each way names its job),
  `every_field_has_a_heading_in_its_guide_so_its_help_can_link_there`,
  `every_forms_keys_are_unique_job_and_way_together`,
  `every_way_rates_every_change_it_declares_with_a_reason`, and
  `every_job_has_exactly_one_entry` (it also counts the jobs: change its count when you add one);
- `on_the_recorded_board_at_most_one_way_of_each_job_says_it_runs` (`concept.rs`, section 8);
- `the_built_in_layouts_have_no_mistakes` (`layout.rs`): every section a layout links to is
  an anchor the job's page draws, and every field and word it names is a real field;
- the concept index's (`packages/router/tests/every_concept_is_explained.rs`):
  `every_job_way_and_option_is_explained` (section 12), `every_chapter_says_what_its_job_measures`,
  and `the_concepts_index_matches_the_code` (your job, ways and options get rows in
  `docs/engineering/concepts.md`: run it with `WICK_WRITE_DOCS=1` and commit the diff);
- `the_declaration_names_every_jobs_settings_file_and_never_wickd_json` (`jobs/backup/mod.rs`,
  section 14);
- `the_helpers_unit_lets_root_write_exactly_the_declared_folders` (`server/src/helper.rs`,
  section 7.4);
- `the_server_keeps_no_list_of_job_ids_of_its_own` (`server/src/boot.rs`, section 4);
- `every_function_named_is_in_its_file` (`server/src/places.rs`): your job file and every way's
  file have the functions the lifecycle view points at;
- `each_fields_help_links_to_its_heading_in_the_guide` and `no_list_item_in_any_chapter_is_cut`
  (`server/src/html.rs`, section 12);
- `programs::private_values` (no private value left in a fixture, section 8.1).

## 14. Registering the job

1. Add `pub mod <job_id>;` to `packages/router/src/jobs/mod.rs` (and a line in its header list).
2. Add `<job_id>::concept()` to `registry::built()` in `packages/router/src/registry.rs`, where
   the overview should list it, and change the count in `every_job_has_exactly_one_entry`.
   (`registry::PLANNED` is empty today: every job is built. A job named before it is written
   goes there as `About::planned(...)`, and its line comes out when it is built.)
   Then put the id in exactly one area of `registry::AREAS` in the same file: the group the
   status page and the concepts page list it under (Internet, Home network, Wi-Fi, Safety,
   Names, Speed, Watching, The router itself). The test `every_built_job_is_in_exactly_one_area`
   fails until it is there ("place <id> in one area of registry::AREAS").
3. Fill in `About::wickd` (section 4): `FromWickd::NOTHING` unless a restart wipes the job's
   work, its page needs a card of wickd's facts, or wickd must do something after Keep.
4. **Backups**: add the job's settings file, `Allow::File { path: "/etc/wick/<id>.json" }`, to
   `READS` in `packages/router/src/jobs/backup/mod.rs`, in alphabetical order. The backup job
   reads every settings file by its exact name, never `/etc/wick/*.json`, because that `*` would
   also cover `wickd.json`, which holds the admin password's hash (architecture A51). The test
   `the_declaration_names_every_jobs_settings_file_and_never_wickd_json` fails until the file is
   there, and says so.
5. Programs and files: add them to your way's `reads` / `changes` (there is no global list). New
   readers go in `programs/`; new recordings in that program's `RECORDED`. A folder no
   way wrote in before goes in the root helper's unit (section 7.4).
6. Layouts: every layout must reach every job (`layout::check` refuses one that misses or
   invents a job). Add your id to `tabs.json`, `sidebar.json` and `simple.json` in
   `packages/router/layouts/`, on the menu items where DD-WRT and OpenWrt keep the same work
   (`docs/parity.md` part 2 lists them), with a `section` where an old item means one part of
   your page, and in an `also` list where an old page held your job with others (section 9.3).
   Every `section` must be drawn on your page as `Node::anchor("<section>")` at the card it means;
   a part you do not do yet gets its anchor on a `Node::not_here(&[("<section>", "why")])` card.
   The test `the_built_in_layouts_have_no_mistakes` (`layout.rs`)
   checks it.
7. Schedules: if the clock must never change your job while nobody watches (as for backup,
   admin access and software), add it to `schedules::NOT_SCHEDULABLE` with the reason. (Moving
   this fact into `About::wickd` is an open item.)
8. If the job is new to `GLOSSARY.md`, add its row (plain word, expert term, one line).

Nothing else: the pages, the JSON API, MCP (its `look` and `propose` tools take any built job's
id), the lifecycle view, the root helper and the overview find the job through
`registry::built()`, and what it asks of wickd through `About::wickd`.

## 15. Questions the first writers hit, answered

These came up when a reviewer tried to write the blocklist job from this page alone. Each answer
is how this project does it today; where a piece is not built yet, it says so and what to do
meanwhile.

1. **Reaching the network (fetching a list).** A look never leaves the machine: it is a local
   program or file. Fetching from the internet changes state, so it is a **plan step**: a declared
   program with fixed options (for example `curl --proto =https --max-filesize ? -o <staging file> ?`
   with the URL from checked settings, HTTPS only), rated low if it writes only a staging file that
   nothing reads yet. The next step checks and moves it into place.
2. **Where a downloaded list lives.** In a file the way declares, under its own folder
   (`/var/lib/wick-<job>/`), never in settings (they are capped at 256 KiB and hold the owner's
   choices) and never in `Seen` (never stored). Keep the last good copy beside it
   (`list.conf` and `list.conf.new`): the plan replaces the good copy only after the new one
   passed its checker, so a failed fetch leaves the old list working (last-known-good).
3. **A refresh on a timer.** Built as the schedules job: a timetable line names a job and the
   `key=value` pairs its form takes ("wifi-off daily 23:00-07:00 wireless-network on=off/on"). When the
   owner keeps the timetable's plan, each line's plan is approved; at its time wickd proposes the
   same pairs to your job through the same lifecycle, and runs the plan only if it uses the
   approved commands at no higher impact (`server/src/schedule.rs`). So give your job a field the
   clock can set (a transient one, never stored, like the system job's `reboot`, works), and do
   not add a timer inside a job. Four jobs can never be scheduled (`schedules::NOT_SCHEDULABLE`,
   section 14 step 7). A schedule's approval binds the content of every file it writes (a hash,
   architecture A49): if the file would differ, the line does not run and the owner is told.
   A plan must have the same shape every time it runs (the same commands; a written file counts
   by its path). When what to write is only known after a download, split it into two requests
   and two lines: the blocklist's `fetch_now` then `use_downloaded`.
4. **Large generated files.** Every file a way writes or reads back is capped by the
   `answer_limit_kib` parameter, and the undo record keeps old files (it may hold
   `RECORD_ANSWERS` = 4 full-size files; a step that would make it bigger fails before it runs).
   The plan page shows a written file whole. So write a small configuration that points at a big
   list file the program reads itself (`addn-hosts=`, or a file in a folder dnsmasq re-reads by
   itself, `hostsdir=`), and produce the big file with a declared program step, not as a
   `WriteFile` command. Not `conf-file=` or `conf-dir=`: the root helper refuses a dnsmasq file
   that reads more settings from elsewhere (section 7.4).
5. **Two jobs touching one program or folder.** Each job writes its own file, named exactly in
   its allowance (`/etc/NetworkManager/dnsmasq-shared.d/wick-blocklist.conf`, not `*.conf`, so one
   job can never overwrite another's). **Jobs never import jobs** (architecture A33, A139; the
   registry test `no_job_imports_another_job_in_its_production_code` fails on
   `crate::jobs::<other>` in a job's code). What one job
   leaves on the machine for another (a file, a folder, a table name) is named once, in
   `programs/<program>.rs` beside the program that reads it: the address pool's fixed-address
   file is `programs::dnsmasq::FIXED_ADDRESSES`, which door forwarding and the home network read
   too (`programs::dnsmasq::fixed_addresses`); door forwarding's table is `programs::nft::DOORS`,
   which hosting reads. A step builder two jobs need (the home network's
   "bring the profile up, then restart its access points", `programs::nmcli::bring_up_bridge`)
   belongs there too. Both jobs then use the same path and run the same command, rated the same.
6. **Reading another job's settings.** Not possible: a job sees only its own settings. Read the
   machine instead, with your own declared looks (the upstream resolver from `/etc/resolv.conf`,
   the router's name from `/etc/hostname`, as the address pool does).
7. **Settings only one way has** (a filter service's address): the way's `type Own`, with
   `Way::fields` and `Way::take` if the owner sets it on the page (section 6).
8. **A secret for a remote service** (an API token): a secret never rides on a command line.
   Write it into a 0600 file with `Command::write_file(path, text).hiding(secret)` and pass the
   file's path (`curl -K <file>`); declare that path. `Command` has no stdin and no environment.
9. **Switching ways: handover plans** (architecture O6). One way does a job at a time: the one
   adopted at first start (section 2). Moving the job to another way is a **handover**: one
   plan in which the old way's work comes off and the new way's goes on. A job offers it only
   between two ways that both take part, and every job with two ways or more should: a way
   chosen only at first start is a dead end for the owner (round-3 judging, CD3-01). Where a
   switch truly cannot be safe, say why in `const WHY_NO_HANDOVER: &str` (the page shows it
   under "Ways not offered here"). The interface is three items on `Way` (`core/src/job.rs`),
   and the concept does the rest:

   | You write | When | What it is |
   |---|---|---|
   | `const HANDOVER: bool = true;` | the way takes part | declared as data; most ways keep the default `false` |
   | `fn stop(&self, settings, own, seen, facts) -> Vec<Step>` | the way is the old one | the steps that take this way's own work off the machine (its own files removed, the programs that read them restarted), built from what it saw, so undo puts back exactly what was there; work both ways share (a file both write) is left to the new way; empty when nothing of its own is there |
   | `fn start(&self, old, new, own, seen, facts) -> Result<Plan, Vec<Problem>>` | the way is the new one | optional: by default `Ok` of its usual `plan`, which compares the wanted settings with what is on the machine and so starts it from whatever the old way left; override only when it must plan as if the old way had already stopped (traffic shaping's `start_steps`, the pool's NetworkManager way planning its bridge restart without the other dnsmasq), or must refuse a move that would leave the job undone (the tunnel's WireGuard way refuses a tunnel left off; address sharing's NetworkManager way refuses while NetworkManager shares nothing). A handover whose stop and start run no command at all is refused by the concept unless the new way already does the job: it would only rename the way in the settings file |

   What the concept does (`packages/router/src/concept.rs`), so you never do it:

   - **Looks beside.** Each look of the job also looks through every way the active one may
     hand the job to (questions the active way already asked are answered from its answers),
     so a handover can be planned at once.
   - **The form.** It adds a `Way` choice (key `way`, under Advanced details) with the active way
     and every way it may hand the job to, then each such way's own fields as it would start
     (under Advanced details, the help starting "Only for <way>"), so the owner fills them in the
     same change; without a handover they are ignored, and a field both ways have keeps the new
     way's value unless the owner changed it. Give the job's guide a `### Way` heading, and a
     heading for each such field (section 12). Ways that do not both hand over get no choice, a
     typed `way` naming one is refused with one sentence (`concept.rs` `NO_SWITCH`), and the
     page names each one that could run here with its reason.
   - **The plan.** For `way=<other>`: the job's changes and checks as for any plan (with what
     the new way saw); the new way's own settings adopted from its look (`Way::adopt`), then the
     owner's changes to its own fields in the same request, then its `Way::check`; then one
     proposal, `Proposal::handover` (`core/src/job.rs`): the old way's `stop` steps, each marked
     with the old way (`Step::way`) and named "Old way (title): ...", then the new way's start,
     named "New way (title): ...". Each half is checked and rated against its own way's
     declaration, so a way never runs a command only the other declared. The plan names the new
     way, its settings file names the new way, and it is always high impact (the way choice is
     an advanced field), so an agent's waits for the owner.
   - **Apply, undo, recovery.** The applier runs each marked step, and undoes it, with that
     step's own way's declaration, and the pending record keeps the way's id beside the step
     (`packages/router/src/applier.rs`), so the root helper checks every command against the
     way that wrote it, after a crash too. Undo runs newest first: the new way's work comes off,
     then the old way's goes back.
   - **Keep.** A kept handover's settings load (the concept accepts a file naming a way the
     active one hands over to) and the next look checks the machine. At start, if the file
     names a way that does not run and another that hands over does, the page says so and
     offers only the handover to the way that runs.

   Write a test through the concept (section 13): propose `way=<other>` on the board fixtures,
   check the steps (`Step::way` on the old way's), the impact and the settings file, then apply
   and undo the plan on the simulated machine with `applier::apply` and `applier::undo`
   (`jobs/uplink/handover_tests.rs`, `jobs/address_pool/handover_tests.rs`,
   `jobs/tunnel/wireguard_nm.rs`). **Each half changes only its own way's things, under its
   own declaration**: never widen a way's `changes` with the other way's commands so one step
   can change both sides (round-3 judging, CD3-03). If the move needs both sides at once, it
   is two steps, the old way's then the new way's, and the gap between them is said in the
   notice. Patterns in use:

   | Job | Old way's stop | New way's start |
   |---|---|---|
   | uplink | a login or a Wi-Fi: its profile kept, `autoconnect no`, taken down (`park_profile`); a cable: its port keeps only the link | its usual plan |
   | address pool | NetworkManager: its no-pool drop-in, its files off, the bridge up again; dnsmasq: its unit off | dnsmasq: its files, leases carried; NetworkManager: its files back, planned without the other dnsmasq |
   | address sharing | NetworkManager: one step that runs nothing and says it keeps sharing; wick's table: unloaded | its usual plan; NetworkManager's refuses while it shares nothing |
   | home network | empty: each way's plan sets the main profile's IPv4 method it runs on | its usual plan; the routed way refuses until the pool's own dnsmasq and a table other than NetworkManager's run (machine facts) |
   | traffic shaping | its queues off, as if both speeds were 0 | its queues on, as if none were there |
   | tunnel | Tailscale: one step that runs nothing (it may carry the owner's own way in; a test fails if any handover of any job names `tailscale`, `tailscaled` or `tailscale0` with a stopping or cutting word); WireGuard: its profile parked | WireGuard: must turn the tunnel on |
   | name lookup | plain DNS: empty (the drop-in both write is rewritten) | its usual plan |

   A way that makes something new for
   the owner's entries from what it read (a new tunnel end's key from fresh random bytes) fills
   it into its own settings in `Way::make`, after `Way::take` and before the checks.
10. **Nothing running at first start.** `adopt` is then called on the first available way with
    whatever it saw: return the defaults (or what little you saw), and let `Job::check` and
    `Way::check` ask for what is missing (the dnsmasq way asks for a range).
11. **The impact of a blocklist step.** Ask "if this list were wrong, could someone be cut off?"
    A list that could block the router's own needs (its time servers, update servers, the list
    sources, the upstream) can: rate the step high, unless `Job::check` refuses those names, in
    which case reloading a checked list can be low.
12. **Checking a generated file first.** Section 10, rule 11: a staging copy, the program's own
    checker as the first command, then the live file.
13. **Test answers that depend on settings or versions.** Section 13: a closure board, or files
    put on the simulated board through `Machine::run`.
14. **The server side.** Nothing to change (section 14). Five jobs have a card of facts only
    wickd knows (admin access: the owner's logins; system: the journal's chain; schedules: the
    timetable's approvals; backup: the download links and the file upload; tunnel: a new end's
    one-time config). Each says so in its
    declaration (`About::wickd.card`, section 4); the job draws the card with a `pub fn` from a
    plain struct, and `server/src/pages.rs` hands the facts in (`wickds_own_card`). A job that must
    work in the background (the health checks) writes what it found to a file under
    `/var/lib/wick/` through the machine, so other jobs read it with a look of their own
    (architecture A23).

## 16. Checklist before you say it is done

One script runs every gate, in order, the same on a laptop and in CI
(`.github/workflows/check.yml`, architecture A48):

```sh
cargo fmt --all      # first, so the format gate has nothing to say
scripts/check.sh
```

0. **The compiler**: `rustc` must be exactly the version the gates last passed with
   (`RUST_VERSION` in the script, 1.100.0; `rust-toolchain.toml` says why). Another version
   stops here, saying how to get the right one.
1. **Formatting**: `cargo fmt --all --check`.
2. **Lints**: `cargo clippy --workspace --all-targets -- -D warnings` (the workspace also forbids
   `unsafe` code and denies `unwrap` and `expect`).
3. **Tests**: `cargo test --workspace --locked`.
4. **The board binary**: the script builds it for `aarch64-unknown-linux-musl` (still pure
   Rust, still builds), with three `--remap-path-prefix` entries added to that target's
   rustflags (`--config`): the home folder, cargo's and rustup's. A published binary must not
   name whoever built it, and the gate counts the strings that do: one that names a home
   folder fails (SEC-17). Read the command in `scripts/check.sh` rather than copy it from
   here. Then its size against the budget
   (`BOARD_BINARY_MOST`, 12,000,000 bytes since A153, with a note above `BOARD_BINARY_AIM`, 10,000,000; the release profile is `opt-level = "z"`) and a check that no simulated-machine fixture is inside
   it. A job that pushes the binary over the budget is a decision: say why, with the size, and
   raise the budget in the same commit, or make the job smaller.
5. **Supply chain**: `cargo deny check` and `cargo audit`, when they are installed; the script
   says "NOT CHECKED" plainly when they are not (CI installs and requires them).

Exit code 0 means every gate that ran passed. Then run the program with the simulated machine:

```sh
cargo run -p wickd -- --machine simulated --dev --listen 127.0.0.1:8199
```

Open `http://127.0.0.1:8199/c/<job-id>` and read the page as a stranger would: the "now" card
first, the ways and their trade-offs, the facts, "Read from:", the form with its `?` help, the
declaration, what was read, the guide. Propose a change and read the plan: every command, every
undo, the impact, the notice, and "What changes". Pick each layout in the header and follow its
menu items that lead to your job, including any old page that holds it with others. Look at
`/lifecycle`: your job's file appears in it, with the file of the way in use now (the page shows
the active way only; `every_function_named_is_in_its_file` checks every way's file).
