# Writing a job (and its ways)

This is the standard every job in `packages/router/src/jobs/` follows. Read it with the four
built jobs open beside you: `wireless_network/`, `address_pool/`, `road_map/`, `devices/`. If this
page and those files ever disagree, the files win and this page is wrong: fix it.

Words in **bold** are in [`GLOSSARY.md`](../GLOSSARY.md). A **job** is one issue the router solves
for people. A job is done in one or more **ways**: one program that does the work, and how to
drive it. The server holds each job, with its ways and settings, in a **concept** (`Concept`);
you never write that part.

## 1. What you write, and what you do not

You write two kinds of thing, both pure Rust with no input or output:

| You write | Trait | It owns |
|---|---|---|
| the **job**, once | `wick_core::Job` (`core/src/job.rs`) | settings, the form, checks, the page, the guide, parameters |
| each **way** | `wick_core::Way<J>` (same file) | what it needs installed, what it may read and change (each change rated), how it looks, its plan, and anything only it needs: its own settings (`type Own`) and facts (`type Facts`) |

You never write:

- anything that runs a program or touches a file (the **machine** does that, `packages/router/src/machine.rs`);
- apply, keep or undo (the applier and the keeper do that, the same for every job);
- HTML (renderers turn your `Node` tree into HTML or text);
- the glue that holds a job with its ways (`Concept`, `packages/router/src/concept.rs`);
- the impact of a step (core works it out from your way's declaration);
- anything in the server: pages, the JSON API, MCP, the lifecycle view and the layouts find a new
  job through the registry (section 14), with no change of their own.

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
docs/manual/<job-id>.md                  its chapter of the manual (built into the program)
```

`mod.rs` ends its non-test code with the one function the registry calls:

```rust
/// The concept: this job with its ways, best first.
pub fn concept() -> crate::concept::Concept {
    crate::concept::Concept::new(AddressPool).way(nm_shared::NmShared).way(dnsmasq::Dnsmasq).build()
}
```

Ways are listed best first. On first start, the first available way that is already running is
adopted; if none is running, the first available one, with whatever it saw (section 15.10).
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

## 4. The job's declaration: `About`

```rust
pub const ABOUT: wick_core::About = wick_core::About {
    id: "address-pool",
    title: "Address pool",
    expert: "DHCP server (DHCPv4, RFC 2131): range, leases, static leases",
    summary: "Hands each device a free address when it joins, for a while.",
    parameters: &[SHORTEST_LEASE, LONGEST_LEASE, MOST_FIXED],
    guide: include_str!("../../../../../docs/manual/address-pool.md"),
    source: file!(),
};
```

- `id` is the GLOSSARY id and the layouts' id. It is also the settings file name
  (`<settings folder>/<id>.json`).
- `title` and `summary` are plain; `expert` holds the expert terms.
- `guide` embeds the manual chapter: the page shows it under "Learn".
- `source: file!()` feeds the lifecycle view (`/lifecycle`); a registry test checks the file exists.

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
    name. `Clone + Default + PartialEq + Serialize + Deserialize`, `deny_unknown_fields`. Stored
    under `"way_settings"`, left out when it is the default. It comes from `Way::adopt`; the owner
    changes it by editing the file, or on the form if the way gives `Way::fields` and `Way::take`
    (their keys must not reuse the job's: a registry test checks).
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
password safely; the hostapd way says wickd must write its file as root.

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
- `in_use(seen, facts)` says whether this way is the one running now; `adopt(seen, facts)` turns
  what is running into settings, the job's and the way's own, so the first start changes
  nothing.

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
  `packages/router/fixtures/board/` (private values replaced as `fixtures/README.md` says). When a
  real output cannot be recorded (it needs root, or the board does not run that way), write a
  synthetic one: its first line says **synthetic** and why, and `fixtures/README.md` lists it.
- If the simulated machine should answer a new command, add the recording to `RECORDED` in
  `packages/router/src/simulated.rs`, by its exact argument list.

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
| `Lines { example, max_lines }` | lists, one per line | line count, no control characters |

Basic fields are what most people change; advanced ones are fine tuning and parameters. Labels
must match the `### <label>` headings in your guide exactly (section 12).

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
    (`address_pool/nm_shared.rs`).
11. **Check a generated file with its program before it goes live**, when the program has a
    checker: write a staging copy first, run the checker on it as the step's first command, and only
    then write the live file and restart (`dnsmasq --test --conf-file=<staging>`,
    `nft -c -f <staging>`). Declare the staging path and the checker (rated low: they change
    nothing anyone uses). A failing checker fails the step before the live file is touched.

## 11. Rules for later jobs (from `docs/research/networking-sources.md`)

These are agreed; follow them when you write these jobs.

- **Gatekeeper (firewall).** Generate one nftables file; validate it with `nft -c -f <file>`; load
  it atomically with `nft -f <file>`. Use the `inet` family so IPv4 and IPv6 cannot diverge:
  default-deny inbound on the uplink for **both**. Keep `ct state established,related accept`
  first and an explicit allow for the admin's current source to the admin port. Keep the essential
  ICMPv6 types and the DHCP/DHCPv6 client replies on the uplink open. Show foreign nft tables
  (Docker, ufw). Every firewall step is high impact.
- **Address pool and IPv6.** DHCPv6 is **RFC 9915** (January 2026), which obsoletes RFC 8415. The
  pool must exclude the router, the network and broadcast addresses, and must never lend a fixed
  address to another device (dnsmasq skips reserved addresses, so a fixed address may sit inside
  the range). Never send router advertisements with a non-zero router lifetime while there is no
  IPv6 upstream. Never run a DHCP or DHCPv6 server on the uplink.
- **Tunnel (WireGuard).** `wg show <if> dump` prints private keys: never show, log, journal or
  return it through MCP; parse only the public fields. Key files are mode 0600. AllowedIPs must not
  overlap between peers. A full tunnel keeps the endpoint route outside the tunnel.
- **Name lookup.** Never answer DNS on the uplink. Keep IPv4 and IPv6 DNS settings in step. The
  local domain defaults to `home.arpa`.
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
- **Health checks.** Probes leave through the interface under test; recovery actions are capped
  and back off; never start a reboot loop because the upstream is down. The up/down rule is
  `wick_core::health` (thresholds are parameters).
- **Devices, usage.** Host names and vendor strings come from the network: escape them (the
  renderers do), strip control characters and cap length before they reach text or an agent
  (`devices::safe_name`). Per-device history is personal data.
- **Wireless.** The country code is the owner's real one; never offer WEP or TKIP; a radar channel
  needs a notice about the listening time.

## 12. The manual chapter

`docs/manual/<job-id>.md`, embedded by `guide: include_str!(...)` and shown on the page under
"Learn". Sections in this order:

1. `# <Title>` and a story a ten-year-old can follow.
2. `## How it really works` — standard names; RFC numbers only where you are sure.
3. `## The ways` — every way, its trade-off, what it needs, what it reads, what it cannot do.
4. `## What this page shows`.
5. `## Settings` — a `### <exact field label>` heading for **every** field, parameters included
   (and `### Way` when the job has more than one way). Each field's `?` links to
   `#guide-<slug of the label>`, so the heading text must match the label exactly.
6. `## Exactly what Apply does on the board` — the exact commands, the undo, the impact, what
   people notice.
7. `## Safety notes`.

Only the safe Markdown subset the renderer understands: `#` to `###` headings, paragraphs, `-` and
`1.` lists (no nesting), fenced code, inline `code`, `**bold**`, `[links](https://...)` or relative
links, simple pipe tables. No HTML.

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
- **Tests through `Concept` with the simulated machine**, using the same helper every way has:

```rust
fn adopted() -> Concept {
    let board = Simulated::new();
    let mut concept = super::super::concept();
    concept.probe(&|thing| board.has(thing));
    concept.adopt(&mut |way, look| board.look(way, look));
    concept.look(&mut |way, look| board.look(way, look));
    concept
}
```

Then propose with typed pairs, exactly as a form or an agent would:
`concept.propose(&[("channel".to_string(), "36".to_string())])`.

When an answer must depend on the test (a way the board does not run, another program version),
hand `look` a closure that answers your looks and passes the rest to the simulated board
(`address_pool/dnsmasq.rs`, `wireless_network/nm_hotspot.rs`):

```rust
fn board(way: &WayAbout, look: &Look) -> Answer {
    match look {
        Look::File { path } if path == "/etc/wick-dnsmasq/br-wick.conf" => Answer::Text(CONF.into()),
        _ if look == &state("br-wick") => Answer::Text("active\n".into()),
        _ => Simulated::new().look(way, look),
    }
}
```

Or put files on the simulated board first, through the machine, with your way's own declaration
(`Machine::run(&board, &dnsmasq::WAY, &Command::write_file(...))`, as `server/src/lifecycle.rs`
tests do). Hand-written answers are **synthetic**: say so in a comment.

The registry tests (`packages/router/src/registry.rs`) check every built job for you:
`every_built_job_has_its_guide_and_its_source_file` (guide longer than 200 bytes, `source` files
exist, each way names its job), `every_field_has_a_heading_in_its_guide_so_its_help_can_link_there`,
`every_forms_keys_are_unique_job_and_way_together` and
`every_way_rates_every_change_it_declares_with_a_reason`. The server's
`every_function_named_is_in_its_file` (`server/src/places.rs`) checks your job and way files have
the functions the lifecycle view points at.

## 14. Registering the job

1. Add `pub mod <job_id>;` to `packages/router/src/jobs/mod.rs` (and a line in its header list).
2. Move the job from `registry::PLANNED` to `registry::built()` in
   `packages/router/src/registry.rs`.
3. Programs and files: add them to your way's `reads` / `changes` (there is no global list). New
   readers go in `programs/`; new recordings in the simulated machine's `RECORDED`.
4. Layouts: every layout already lists all 27 job ids (`packages/router/layouts/*.json`); check
   your id lands on the right menu items and add a `section` where the old menus point at one.
   A layout that misses or invents a job is refused at start. Every `section` must be drawn on
   your page as `Node::anchor("<section>")` at the card it means; a part you do not do yet gets
   its anchor on a `Node::not_here(&[("<section>", "why")])` card. The test
   `every_section_a_layout_links_to_is_an_anchor_its_job_page_draws` (`layout.rs`) checks it.
5. If the job is new to `GLOSSARY.md`, add its row (plain word, expert term, one line).

Nothing else: the pages, the JSON API, MCP (its `look` and `propose` tools take any built job's
id), the lifecycle view and the overview find the job through `registry::built()`.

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
   not add a timer inside a job. Four jobs can never be scheduled (`schedules::NOT_SCHEDULABLE`).
   A plan must have the same shape every time it runs (the same commands; a written file counts
   by its path). When what to write is only known after a download, split it into two requests
   and two lines: the blocklist's `fetch_now` then `use_downloaded`.
4. **Large generated files.** Every file a way writes or reads back is capped by the
   `answer_limit_kib` parameter, and the undo record keeps old files (it may hold
   `RECORD_ANSWERS` = 4 full-size files; a step that would make it bigger fails before it runs).
   The plan page shows a written file whole. So write a small configuration that points at a big
   list file the program reads itself (`addn-hosts=`, `conf-file=`), and produce the big file with
   a declared program step, not as a `WriteFile` command.
5. **Two jobs touching one program or folder.** Each job writes its own file, named exactly in
   its allowance (`/etc/NetworkManager/dnsmasq-shared.d/wick-blocklist.conf`, not `*.conf`, so one
   job can never overwrite another's). A step builder two jobs need (the home network's
   "bring the profile up, then restart its access points") belongs in `programs/<program>.rs`, not
   in one job imported by another. Both jobs then run the same command, rated the same.
6. **Reading another job's settings.** Not possible: a job sees only its own settings. Read the
   machine instead, with your own declared looks (the upstream resolver from `/etc/resolv.conf`,
   the router's name from `/etc/hostname`, as the address pool does).
7. **Settings only one way has** (a filter service's address): the way's `type Own`, with
   `Way::fields` and `Way::take` if the owner sets it on the page (section 6).
8. **A secret for a remote service** (an API token): a secret never rides on a command line.
   Write it into a 0600 file with `Command::write_file(path, text).hiding(secret)` and pass the
   file's path (`curl -K <file>`); declare that path. `Command` has no stdin and no environment.
9. **Switching ways.** Refused today: handover plans (stop one program, start the other) are not
   written. The form shows a "Way" field (and the guide needs a `### Way` heading) when a job has
   more than one way, but choosing another way is a problem that says so. The active way is the one
   adopted at first start.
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
14. **The server side.** Nothing to change (section 14). Three jobs have a card of facts only
    wickd knows (the owner's logins, the journal's chain, the schedules' approvals): the job
    draws it with a `pub fn` from a plain struct, and `server/src/pages.rs` hands the facts in
    (`wickds_own_card`). A job that must work in the background (the health checks) writes what
    it found to a file under `/var/lib/wick/` through the machine, so other jobs read it with a
    look of their own (architecture A23).

## 16. Checklist before you say it is done

```sh
cargo fmt --all
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo build --release -p wickd --target aarch64-unknown-linux-musl   # still pure Rust, still builds
cargo run -p wickd -- --machine simulated --dev --listen 127.0.0.1:8199
```

Then open `http://127.0.0.1:8199/c/<job-id>` and read the page as a stranger would: the ways and
their trade-offs, the facts, "Read from:", the form with its `?` help, the declaration, what was
read, the guide. Propose a change and read the plan: every command, every undo, the impact, the
notice. Look at `/lifecycle`: your job and way files appear in it.
