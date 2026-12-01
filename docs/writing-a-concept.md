# Writing a concept (a job and its ways)

This is the standard every job in `packages/router/src/concepts/` follows. Read it with the four
built jobs open beside you: `wireless_network/`, `address_pool/`, `road_map/`, `devices/`. If this
page and those files ever disagree, the files win and this page is wrong: fix it.

Words in **bold** are in [`GLOSSARY.md`](../GLOSSARY.md). A **concept** is a **job**: one issue
the router solves for people. A job is done in one or more **ways**: one program that does the
work, and how to drive it.

## 1. What you write, and what you do not

You write two kinds of thing, both pure Rust with no input or output:

| You write | Trait | It owns |
|---|---|---|
| the **job**, once | `wick_core::Job` (`core/src/concept.rs`) | settings, the form, checks, the page, the guide, parameters |
| each **way** | `wick_core::Way<J>` (same file) | what it needs installed, what it may read and change, how it looks, its plan |

You never write:

- anything that runs a program or touches a file (the **machine** does that, `packages/router/src/machine.rs`);
- apply, keep or undo (the applier and the keeper do that, the same for every job);
- HTML (renderers turn your `Node` tree into HTML or text);
- the glue that holds a job with its ways (`Concept::new`, `packages/router/src/concept.rs`).

The server only ever talks to a `Concept`. That type keeps every rule for you: only declared
looks are asked, typed values are checked before your job sees them, the job's and the way's
checks run before any plan, a plan with an undeclared command or a secret on a command line is
refused, and a plan with problems cannot run.

## 2. The folder

```text
packages/router/src/concepts/<job_id>/   (snake_case of the GLOSSARY id)
    mod.rs          the job: About, parameters, Settings, Seen, impl Job, form, checks, page, concept()
    <way>.rs        one file per way: WayAbout, impl Way<YourJob>, its plan, its tests
docs/manual/<job-id>.md                  its chapter of the manual (built into the program)
```

`mod.rs` ends its non-test code with the one function the registry calls:

```rust
/// The concept: this job with its ways.
pub fn concept() -> crate::concept::Concept {
    crate::concept::Concept::new(AddressPool, vec![Box::new(nm_shared::NmShared)])
}
```

Ways are listed best first. On first start, the first available way that is already running is
adopted; if none is running, the first available one.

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

## 6. Settings and seen state

- `Settings`: what the owner wants. `#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize,
  Deserialize)]` and `#[serde(deny_unknown_fields)]`, so a typo in a hand-edited file is an error.
  It may hold secrets; it is written owner-only (mode 0600) as
  `{"way": "<way id>", "settings": { ... }}` by `Concept`.
- `Seen`: what the machine is doing, as the job sees it. Every way fills the same facts from its
  own source. Add a `source: String` ("Read from: ...") and `notes: Vec<String>` (what could not be
  read) and show both on the page. A way that needs private facts for planning gets its own slot
  (the wireless job's `hostapd_file` and `hotspot`). Seen state is never stored.

## 7. The way's declaration: `WayAbout`

```rust
pub const WAY: WayAbout = WayAbout {
    job: "address-pool",
    id: "nm-shared",
    title: "NetworkManager shared mode (dnsmasq)",
    trade_off:
        "Nothing extra to install and it follows the home network's profile; every change restarts the home network for a few seconds.",
    reads: &[nmcli::READ_PROFILE, ip::READ_ADDRESSES, iw::READ_DEVICES, dnsmasq::READ_LEASES, Allow::File { path: FIXED_FILE }],
    changes: &[
        Allow::File { path: FIXED_FILE },
        Allow::Program {
            program: "nmcli",
            args: &["connection", "modify", "*", "ipv4.shared-dhcp-range", "?", "ipv4.shared-dhcp-lease-time", "?"],
        },
        Allow::Program { program: "nmcli", args: &["connection", "up", "*"] },
        Allow::Program { program: "systemctl", args: &["restart", "hostapd@*.service"] },
    ],
    needs: &[
        Need { thing: Thing::Program("nmcli"), why: "drives NetworkManager, which runs the pool", install: "apt install network-manager" },
        Need { thing: Thing::Program("dnsmasq"), why: "is the pool NetworkManager starts", install: "apt install dnsmasq-base" },
    ],
    source: file!(),
};
```

### 7.1 Allowances: the whole reach of a way, as data

There is no global list of programs or folders. A way may read and change exactly what its
`reads` and `changes` say, and nothing else. An allowance is a pattern written the way the command
reads (`core/src/reach.rs`):

| Pattern | Means | Example |
|---|---|---|
| a word | exactly that word | `connection`, `-j` |
| `*` (alone or inside a word) | exactly one **name**: letters, digits, `.`, `_`, `-`, `@`; never a path | `hostapd@*.service`, `iw dev * station dump` |
| `?` | one **value**: any text, even empty, that does not start with `-` | `ipv4.shared-dhcp-range ?` |
| `…` as the last word | any further values, none starting with `-` | `ip route replace …` |
| a file path with `*` | one name in that one folder | `/etc/hostapd/*.conf` |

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
   problem that cannot run (`core/src/concept.rs`, `core/src/reach.rs`).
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
fn looks(&self, settings: &Settings, seen: &Seen) -> Vec<Look>;
fn see(&self, settings: &Settings, answers: &Answers) -> Seen;
```

- `looks` gets what was seen so far. Round one asks what you can know at once; after `see`, ask
  for more (the devices way first finds the access points and bridges, then asks for their station
  lists and lease files). At most `LOOK_ROUNDS` (3) rounds.
- `see` turns every answer so far into a fresh `Seen`. A failed look must not crash anything:
  record what could not be read in `notes` and show it.
- `in_use(seen)` says whether this way is the one running now; `adopt(seen)` turns what is running
  into settings, so the first start changes nothing.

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
| reading | `Job::take(&self, settings, changes) -> Vec<Problem>` | put values into settings; a list line that cannot be read is a problem naming its line |
| meaning | `Job::check(&self, settings, seen)` | rules for every way (channel valid for the band, pool inside the home network) |
| this way's limits | `Way::check(&self, old, new, seen)` | what this way cannot do ("this way cannot set the width") |
| hand-edited file | `Job::check_file` | parameters in range; any problem refuses the file |

Problems are plain sentences a person can act on, attached to their setting when they have one:
`Problem::about("first", format!("The pool must be inside the home network {home}."))`.

## 10. The plan: safety rules

```rust
fn plan(&self, old: &Settings, new: &Settings, seen: &Seen) -> Plan;
```

1. **Argv only, never a shell.** `Command::program("systemctl", &["restart", &service])` or
   `Command::program_with(program, args)`. There is no way to run a shell line, and there must not be.
2. **Secrets go into files, never onto command lines.** Mark them:
   `Command::write_file(&path, file).hiding(&new.password)`. Every display (`shown`, `short`, `{:?}`,
   the plan page, the journal, MCP, the API) prints `(hidden)`, and a file that holds a secret is
   written owner-only. A `Command::Run` that holds a secret is refused automatically. If a program
   only takes the secret as an argument, that way cannot change it: say so as a `Way::check`
   problem (see `nm_hotspot.rs`).
3. **Render configuration files only from checked values.** A value written into a config file
   must not be able to start a new line or option: reject newline, NUL and other control characters
   in `check` (the hostapd file relies on checked names; `dhcp-host=` lines are built from a parsed
   MAC, a parsed address and a checked host name).
4. **Write whole files.** The applier reads the old content before a write or removal and puts it
   back on undo. Undo runs in this order for each step: put back every file, then run the step's
   undo commands. So "write file, restart service" undoes as "put the old file back, restart".
5. **Undo commands put the old state back from what was seen**, not from old settings, when they
   can (the address pool's undo uses the range it read from the profile).
6. **One step per thing that can fail on its own.** A step's commands run in order; a failure
   undoes that step and every step before it.
7. **Say what people will notice**: `.notice("Wi-Fi devices drop for about 5 s while the access point restarts.")`.
   Warn when the owner could be cut off and must reconnect before Keep.
8. **Impact.** A step is high impact unless you say otherwise. Call `.low_impact()` only for a step
   that cannot cut anyone off or open the router up, and put a comment above the call saying why:

   ```rust
   // Only fixed addresses changing cannot cut anyone off or open
   // anything up (the restart recovers by itself): low impact. A new
   // range or lease time changes what every device gets: high impact.
   if !profile_changes {
       step = step.low_impact();
   }
   ```

   An agent may apply low-impact plans itself; high-impact ones wait for the owner's approval.
9. **Idempotent.** If nothing on the machine needs to change, return `Plan::empty()`. Compare what
   matters (the hostapd way compares the file's meaningful lines).
10. **Know the board's side effects.** A step that re-activates the home bridge must also restart
    hostapd on the bridge's access points, because hostapd adds the radio to the bridge itself
    (`address_pool/nm_shared.rs`).

## 11. Rules for later jobs (from `docs/research/networking-sources.md`)

These are agreed; follow them when you write these jobs.

- **Gatekeeper (firewall).** Generate one nftables file; validate it with `nft -c -f <file>`; load
  it atomically with `nft -f <file>`. Use the `inet` family so IPv4 and IPv6 cannot diverge:
  default-deny inbound on the uplink for **both**. Keep `ct state established,related accept`
  first and an explicit allow for the admin's current source to the admin port. Keep the essential
  ICMPv6 types and the DHCP/DHCPv6 client replies on the uplink open. Show foreign nft tables
  (Docker, ufw). Every firewall step is high impact.
- **Address pool and IPv6.** DHCPv6 is **RFC 9915** (January 2026), which obsoletes RFC 8415. The
  pool must exclude the router, the network and broadcast addresses and every fixed address. Never
  send router advertisements with a non-zero router lifetime while there is no IPv6 upstream.
  Never run a DHCP or DHCPv6 server on the uplink.
- **Tunnel (WireGuard).** `wg show <if> dump` prints private keys: never show, log, journal or
  return it through MCP; parse only the public fields. Key files are mode 0600. AllowedIPs must not
  overlap between peers. A full tunnel keeps the endpoint route outside the tunnel.
- **Name lookup.** Never answer DNS on the uplink. Keep IPv4 and IPv6 DNS settings in step. The
  local domain defaults to `home.arpa`.
- **Blocklist.** Only ever answer "no such name" or the null address; ignore the IP column of
  hosts-format lists. Lists are fetched at runtime by the owner's choice over HTTPS, size-capped,
  strictly parsed, last-known-good kept. Never block the router's own needs (NTP, updates, list
  sources, the configured upstream).
- **Road map and road rules.** Reject a gateway that is not on a connected network and routes for
  the router's own addresses; warn when a route is more specific than a connected home route.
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

The registry tests (`packages/router/src/registry.rs`) check every built job for you:
`every_built_job_has_its_guide_and_its_source_file` (guide longer than 200 bytes, `source` files
exist, each way names its job) and `every_field_has_a_heading_in_its_guide_so_its_help_can_link_there`.

## 14. Registering the job

1. Add `pub mod <job_id>;` to `packages/router/src/concepts/mod.rs` (and a line in its header list).
2. Move the job from `registry::PLANNED` to `registry::built()` in
   `packages/router/src/registry.rs`.
3. Programs and files: add them to your way's `reads` / `changes` (there is no global list). New
   readers go in `programs/`; new recordings in the simulated machine's `RECORDED`.
4. Layouts: every layout already lists all 27 job ids (`packages/router/layouts/*.json`); check
   your id lands on the right menu items and add a `section` where the old menus point at one.
   A layout that misses or invents a job is refused at start.
5. If the job is new to `GLOSSARY.md`, add its row (plain word, expert term, one line).

## 15. Checklist before you say it is done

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
