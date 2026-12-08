# Wick bench, step 1: core and static checks — Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Running `wick-bench check <build>` on Wick's real parts prints the connection and power problems that the 26 Nov – 7 Dec kit build hit, so scenarios D1, D2 and D3 pass.

**Architecture:**
- A new Cargo workspace at `~/Downloads/Dev/wick-bench` with two crates.
- `bench-core` turns text into parts and builds, joins them into a resolved bench, and runs pure check functions that return a plain-data report. It touches no disk.
- `bench-cli` reads the files, calls the core, prints the report, and sets the exit code.
- Parts and example builds are TOML data in the repo.

**Tech Stack:** Rust edition 2024; `serde` 1.0.229 (derive), `toml` 1.2.3 (preserve_order), `serde_json` 1.0.156 (preserve_order, CLI only). These are the same pins as dry, already in the local cargo cache. No other dependency.

**Spec:** `docs/design.md` (moved here in Task 1 from `dry/docs/wick-body/2026-12-07-bench-design.md`). This plan covers the spec's "Order of building", step 1.

**This is plan 1 of 8.** Each later build step gets its own plan, written after this one runs, because each depends on what the step before it learns.

**Not in this step (comes with step 2's currents):**
- wire checks;
- circuit checks (shorts, reverse polarity, back-feed, missing ground);
- per-port load budgets, bus sharing, run time;
- cable and connector current ratings.

## Global Constraints

- Rust, edition 2024, `rust-version = "1.100"` (as dry).
- The owner's code standard `~/Downloads/Dev/leetcode-export/STANDARD.md` applies in full:
  - state is plain data, `#[derive(Debug, Clone, Serialize)]`;
  - guard clauses and early returns;
  - helper names say what they do;
  - tests are written with each behaviour;
  - never panic on bad input: errors come back as values, the CLI prints them, and exits 2.
- Explain idioms a Java reader won't know in one-line comments (STANDARD rule 5).
- `bench-core` does no file, network or clock I/O. Text goes in, data comes out.
- Every number in a part file has `fidelity` (`verified` | `measured` | `derived` | `estimated`) and a `source` that names one of that part's `[[sources]]`. A part citing an undeclared source is an error.
- **Build offline:** `cargo build --offline`. If a crate is missing from the cache, stop and ask the owner before any download (name, source, size).
- **No commits unless the owner says so.** Each task ends with its tests passing and the work left in the tree for the owner's read-back.
- Nothing of iynk's look, names or layout.
- Message text uses an en dash for ranges (`9–20 V`) and prints numbers with no trailing zeros (`9`, `3.3`, `2.5`).

## Review Focus

1. **A typo in a part file** (`fidelity = "verifed"`, a missing `source`) must give an error naming the part file and the field, never a panic or a silent default. Task 3, `parse_part_rejects_unknown_fidelity` and `parse_part_rejects_missing_source`. Task 7, `bad_part_file_exits_2_and_names_file`.
2. **The owner will type whole numbers** (`min_volts = 9`). They must read as 9.0, because TOML treats `9` and `9.0` as different types. Task 3, `parse_part_accepts_integer_numbers`.
3. **A number citing a source the part never declared** must be refused: that is a number without a source. Task 3, `parse_part_rejects_undeclared_source`.
4. **A build naming a part, pin or link that doesn't exist** must give an error naming the build line's value. The same goes for a connection that joins a pin to itself, or joins the same two pins twice. Task 4, `resolve_rejects_*`.
5. **A missing build folder, missing library folder or unreadable file** must exit 2 with `ERROR <path>: <what>`. Task 7, `missing_build_dir_exits_2`.

## Drawings for the owner to confirm (STANDARD module routine: Draw → Confirm)

The design doc is the Explain step (owner, 2026-12-08). Step 1 holds two core modules. **Approving this plan confirms these two drawings.** The owner reads back each module's worked example at the end of Task 4 and Task 6.

### Module 1: parts and the build

```
  parts/<id>/part.toml ──parse_part(text)──▶ Part ─┐
                                                   ├─▶ Library { parts: id → Part }
  examples/<b>/build.toml ──parse_build(text)──▶ Build ─┤
                                                   ▼
                              resolve(&build, &library) ──▶ Bench
                                                             placed: [Placed { name, part, trust }]
                                                             joins:  [Join { a: PinAt, b: PinAt, link: Part }]
```

**State it holds:** `Library`, `Build`, `Bench`. All are plain data; each can be dumped as JSON at any point (`--dump`).

**One change, followed through:** a new `[[connect]] a = "driver.m1_enc_vcc", b = "m1.hall_vcc", link = "jumper-wire"` line in `build.toml`.
1. `parse_build` adds a `Connect` with those three strings.
2. `resolve` finds placement `driver`, then its pin `m1_enc_vcc` (say placement 0, pin 2), then placement `m1` and its pin `hall_vcc`, then link part `jumper-wire`.
3. `Bench.joins` gains one `Join { a: PinAt{placed:0,pin:2}, b: PinAt{placed:1,pin:2}, link }`.

### Module 2: checks

```
  Bench ──▶ connections::pin_kind_fit ─┐
        ──▶ connections::plug_fit      │
        ──▶ connections::socket_taken  ├──▶ Report { findings: [Finding] } ──▶ CLI prints, exit 0/1
        ──▶ connections::usb_c_roles   │        Finding { severity, family, check, message, evidence }
        ──▶ connections::level_mismatch│
        ──▶ power::pd_contract ────────┘
```

**State it holds:** only the `Report` it returns. Each check is a pure function `fn(&Bench) -> Vec<Finding>`.

**One change, followed through:** a third plug added to `ventuno.usb_c`.
1. `socket_taken` counts 3 joins on a pin whose `socket = "usb-c"`.
2. It emits one `Finding`: severity Problem, family Connections, check `socket-taken`, message `ventuno.usb_c is one socket; 3 plugs connect to it: anker.usb_c1, screen.usb_c, hub.upstream`.
3. The CLI prints it and exits 1.

## Data format (shared by the tests and the data files)

**Part file** `parts/<id>/part.toml`. Every value is a float in Rust. Integers in the file are accepted (Review Focus 2).

```toml
id = "anker-a1340"                       # must equal the folder name
name = "Anker Prime Power Bank 27,650mAh 250W (A1340)"
kind = "pd-source"                       # PartKind, kebab-case
why = "one of two identical packs (owner 12-07)"   # optional

[[sources]]
id = "anker-com"
url = "https://www.anker.com/products/a1340-250w-power-bank"
read = "2026-12-07"
[[sources]]
id = "anker-jp"
url = "https://www.ankerjapan.com/products/a1340"
read = "2026-12-07"

[[pins]]
name = "usb_c1"
kind = "usb-c"           # PinKind
socket = "usb-c"         # optional: physical receptacle; one plug per socket
power = "source"         # PowerRole: none | sink | source   (default none)
data = "none"            # DataRole: none | host | device | display-sink (default none)
[pins.pd_offers]
offers = [{ volts = 5.0, amps = 3.0 }, { volts = 9.0, amps = 3.0 }, { volts = 12.0, amps = 3.0 },
          { volts = 15.0, amps = 3.0 }, { volts = 20.0, amps = 5.0 }, { volts = 28.0, amps = 5.0 }]
fidelity = "verified"
source = "anker-com"
[[pins.pd_offers.others]]
offers = [{ volts = 5.0, amps = 3.0 }, { volts = 9.0, amps = 3.0 }, { volts = 12.0, amps = 1.5 },
          { volts = 15.0, amps = 3.0 }, { volts = 20.0, amps = 5.0 }, { volts = 28.0, amps = 5.0 }]
fidelity = "verified"
source = "anker-jp"
note = "Anker Japan lists 12 V at 1.5 A"
```

**Claim fields a pin may carry.** Each one is a `Claim<T>`: the value's fields, plus `fidelity`, `source`, optional `note`, and optional `others` (more claims of the same shape):

| Field | Value fields | Used on |
|---|---|---|
| `accepts` | `min_volts`, `max_volts` | power-in, logic-in, usb-c sink |
| `gives` | `volts` | power-out, logic-out |
| `max_amps` | `amps` | usb-c sink |
| `needs` | `watts` | usb-c sink |
| `pd_offers` | `offers = [{volts, amps}]` | usb-c source |

**A link part** (`kind = "link"`) has no pins and has `ends = [{ plug = "usb-c" }, { plug = "usb-c" }]`. `plug = "bare"` fits a pin with no `socket`.

**Build file** `examples/<name>/build.toml`:

```toml
name = "boot-5v"
what = "VENTUNO Q fed 5 V only over USB-C (D1)"
library = "../../parts"             # relative to this build folder

[[place]]
name = "supply"
part = "usb-c-5v-supply"
[[place]]
name = "ventuno"
part = "ventuno-q"
# trust = "<source id>"             # optional: the source this placement trusts

[[connect]]
a = "supply.usb_c"                  # <placement>.<pin>; link end 0 goes on a, end 1 on b
b = "ventuno.usb_c"
link = "usb-c-cable-3a"
```

**CLI output**, one block per finding, then a summary line:

```
PROBLEM power/pd-contract: ventuno.usb_c accepts 9–20 V over USB-C PD; supply.usb_c offers 5 V. No contract.
    ventuno.usb_c accepts 9–20 V — verified, arduino-manual https://raw.githubusercontent.com/… — 5 V alone causes a fault
    supply.usb_c offers 5 V at 3 A — derived, usb-type-c — a USB-C source without PD offers 5 V only
1 problem, 0 warnings, 0 notes
```

- Severity words: `PROBLEM`, `WARNING`, `NOTE`.
- An evidence line is `    {what} — {fidelity}, {source id}[ {url}][ — {note}]`.
- Summary: `{n} problem(s), {n} warning(s), {n} note(s)`. The word is singular for exactly 1.
- Exit codes: 0 = no problems, 1 = at least one problem, 2 = bad input or bad arguments.

---

### Task 1: Make the project

**Files:**
- Create: `~/Downloads/Dev/wick-bench/Cargo.toml`, `.gitignore` (`/target`), `crates/bench-core/Cargo.toml`, `crates/bench-core/src/lib.rs`, `crates/bench-cli/Cargo.toml`, `crates/bench-cli/src/main.rs`
- Move: `~/Downloads/Dev/dry/docs/wick-body/2026-12-07-bench-design.md` → `docs/design.md`
- Move: `~/Downloads/Dev/dry/docs/wick-body/2026-12-08-bench-step-1-plan.md` → `docs/plans/2026-12-08-step-1-core-checks.md`
- Modify: `~/Downloads/Dev/dry/docs/wick-body/questions.md`. Add one line under "Practice before buying": `The bench itself: ~/Downloads/Dev/wick-bench (design in docs/design.md, approved 2026-12-08).`

**Interfaces:**
- Produces:
  - a workspace with members `crates/bench-core` (lib `bench_core`) and `crates/bench-cli` (bin `wick-bench`);
  - workspace dependencies `serde`, `toml` and `serde_json` at the pins in Tech Stack.

- [ ] **Step 1:** `mkdir -p ~/Downloads/Dev/wick-bench && cd ~/Downloads/Dev/wick-bench && git init`. Expected: "Initialized empty Git repository".
- [ ] **Step 2:** Write the workspace and both crate manifests.
  - `[workspace] resolver = "3"`; `[workspace.package] edition = "2024"`, `rust-version = "1.100"`, `version = "0.1.0"`.
  - Pin the three dependencies once, in `[workspace.dependencies]`.
  - `bench-core` uses `serde` and `toml`. `bench-cli` uses `bench-core`, `serde`, `serde_json` and `toml`.
  - Each manifest line gets a one-line comment saying why it is there (dry's style).
- [ ] **Step 3:** `lib.rs` holds only a module doc comment (what the core is, and that it does no I/O). `main.rs` prints usage and exits 2.
- [ ] **Step 4:** Run `cargo build --offline && cargo test --offline`. Expected: both finish; "0 passed". If a crate is not cached, stop and ask the owner.
- [ ] **Step 5:** Move the two docs; add the pointer line in `questions.md`. Run `ls docs docs/plans`. Expected: `design.md` and `2026-12-08-step-1-core-checks.md` are present.

### Task 2: Sources and claims

**Files:**
- Create: `crates/bench-core/src/source.rs` (with `#[cfg(test)] mod tests`)
- Modify: `crates/bench-core/src/lib.rs` (`pub mod source;`)

**Interfaces:**
- Produces:
  - `pub enum Fidelity { Verified, Measured, Derived, Estimated }`. Serde lowercase. `pub fn describe(self) -> &'static str` returns:
    - Verified: "read on the maker's or a measuring lab's page"
    - Measured: "measured by us on the real part"
    - Derived: "worked out from other numbers"
    - Estimated: "a guess with a stated reason"
  - `pub struct SourceRef { pub id: String, pub url: Option<String>, pub read: Option<String>, pub what: Option<String> }`
  - `pub struct Claim<T> { #[serde(flatten)] pub value: T, pub fidelity: Fidelity, pub source: String, pub note: Option<String>, pub others: Vec<Other<T>> }`. `others` defaults to empty.
  - `pub struct Other<T> { #[serde(flatten)] pub value: T, pub fidelity: Fidelity, pub source: String, pub note: Option<String> }`
  - Value types:
    - `VoltRange { min_volts: f64, max_volts: f64 }`
    - `Volts { volts: f64 }`
    - `Amps { amps: f64 }`
    - `Watts { watts: f64 }`
    - `PdOffers { offers: Vec<PdOffer> }`, with `PdOffer { volts: f64, amps: f64 }`
    - All derive `Debug, Clone, PartialEq, Serialize, Deserialize`.
  - `pub struct Picked<'a, T> { pub value: &'a T, pub fidelity: Fidelity, pub source: &'a str, pub note: Option<&'a str>, pub trusted: bool, pub disagree: Vec<&'a str> }`
  - `impl<T: PartialEq> Claim<T> { pub fn pick(&self, trust: Option<&str>, worse: fn(&T, &T) -> bool) -> Picked<'_, T> }`
    - If `trust` names this claim's source or one of `others`' sources, return that one with `trusted = true`.
    - Otherwise return the worst: `worse(a, b)` is true when a is worse than b.
    - `disagree` lists the source ids whose value differs from the picked one.
  - Comparators:
    - `pub fn range_stricter(a: &VoltRange, b: &VoltRange) -> bool`: higher `min_volts` wins; on a tie, lower `max_volts`.
    - `pub fn offers_poorer(a: &PdOffers, b: &PdOffers) -> bool`: lower sum of volts×amps.
  - `pub fn fmt_num(x: f64) -> String`: no trailing zeros (`9.0`→`"9"`, `3.30`→`"3.3"`).

- [ ] **Step 1: Write failing tests.**
  - `pick_without_trust_takes_worst`: a claim of 3.3–5 V (source `src-a`) with other 3.5–5 V (`src-b`), `pick(None, range_stricter)`. Asserts: value 3.5–5, source `src-b`, `trusted == false`, `disagree == ["src-a"]`.
  - `pick_with_trust_takes_named_source`: same claim, `pick(Some("src-a"), range_stricter)`. Asserts: value 3.3–5, `trusted == true`, `disagree == ["src-b"]`.
  - `pick_ignores_unknown_trust`: `pick(Some("nope"), …)` gives the worst, `trusted == false`.
  - `offers_poorer_prefers_lower_watts`: the Anker JP list (12 V at 1.5 A) is poorer than the anker.com list.
  - `fmt_num_trims`: `fmt_num(9.0) == "9"`, `fmt_num(3.3) == "3.3"`, `fmt_num(2.50) == "2.5"`.
- [ ] **Step 2:** `cargo test --offline -p bench-core source`. Expected: FAIL (items not defined).
- [ ] **Step 3:** Implement `source.rs` to the Interfaces above.
- [ ] **Step 4:** `cargo test --offline -p bench-core source`. Expected: 5 passed.

### Task 3: Parts and the library

**Files:**
- Create: `crates/bench-core/src/part.rs`, `crates/bench-core/src/library.rs`, `crates/bench-core/src/error.rs`
- Modify: `lib.rs`

**Interfaces:**
- Consumes: Task 2 types.
- Produces:
  - `pub struct DataError { pub what: String }`. It implements `Display`. Messages name the field or value at fault.
  - `pub enum PartKind`, kebab-case: `PdSource`, `BatteryPack`, `Converter`, `Link`, `Protection`, `BoardLinux`, `DeviceByProtocol`, `McuEmulated`, `MotorDcBrushed`, `MotorBldcEsc`, `Prop`, `Body`, `Device`. `describe()` gives one line each; `Device` = "pins and power needs only; no behaviour over time yet" (used for the screen and the hub).
  - `pub enum PinKind`, kebab-case: `PowerIn`, `PowerOut`, `Ground`, `LogicIn`, `LogicOut`, `UartTx`, `UartRx`, `I2c`, `UsbC`, `MotorTerminal`.
  - `pub enum PowerRole { None, Sink, Source }`, default `None`.
  - `pub enum DataRole { None, Host, Device, DisplaySink }`, default `None`.
  - `pub struct Pin { pub name: String, pub kind: PinKind, pub socket: Option<String>, pub power: PowerRole, pub data: DataRole, pub accepts: Option<Claim<VoltRange>>, pub gives: Option<Claim<Volts>>, pub max_amps: Option<Claim<Amps>>, pub needs: Option<Claim<Watts>>, pub pd_offers: Option<Claim<PdOffers>> }`
  - `pub struct Plug { pub plug: String }`
  - `pub struct Part { pub id: String, pub name: String, pub kind: PartKind, pub why: Option<String>, pub sources: Vec<SourceRef>, pub pins: Vec<Pin>, pub ends: Vec<Plug> }`
  - `impl Part { pub fn pin(&self, name: &str) -> Option<(usize, &Pin)>; pub fn source(&self, id: &str) -> Option<&SourceRef> }`
  - `pub fn parse_part(text: &str) -> Result<Part, DataError>`. After deserialising it checks:
    - every claim's `source` (and every `others[].source`) is declared in `sources`;
    - pin names are unique;
    - a `Link` part has exactly 2 `ends`.
  - `pub struct Library { pub parts: BTreeMap<String, Part> }`
  - `impl Library { pub fn new(parts: Vec<Part>) -> Result<Library, DataError>; pub fn get(&self, id: &str) -> Option<&Part> }`. A duplicate id is an error.

- [ ] **Step 1: Write failing tests** (inline TOML strings):
  - `parse_part_reads_anker_offers`: the Anker sample from "Data format". Asserts:
    - `pins[0].pd_offers.value.offers.len() == 6`;
    - `others[0].source == "anker-jp"`;
    - the JP list's 12 V entry has `amps == 1.5`.
  - `parse_part_accepts_integer_numbers`: `min_volts = 9`, `max_volts = 20` parse to `9.0` and `20.0`.
  - `parse_part_rejects_unknown_fidelity`: `fidelity = "verifed"` gives `Err` whose `what` contains `verifed`.
  - `parse_part_rejects_missing_source`: a claim with no `source` gives `Err` containing `source`.
  - `parse_part_rejects_undeclared_source`: `source = "ghost"` with no `[[sources]] id = "ghost"` gives `Err` containing `ghost`.
  - `parse_part_rejects_duplicate_pin`: two pins named `usb_c` give `Err` containing `usb_c`.
  - `link_needs_two_ends`: a `kind = "link"` part with 1 end gives `Err`.
  - `library_rejects_duplicate_id`.
- [ ] **Step 2:** `cargo test --offline -p bench-core part library`. Expected: FAIL.
- [ ] **Step 3:** Implement `error.rs`, `part.rs` and `library.rs`. Map `toml::de::Error` into `DataError` keeping its message, which names the key.
- [ ] **Step 4:** Run the same command. Expected: 8 passed.

### Task 4: The build, resolved into a bench (closes module 1)

**Files:**
- Create: `crates/bench-core/src/build.rs`, `crates/bench-core/src/bench.rs`, `crates/bench-core/examples/walk_parts.rs`
- Modify: `lib.rs`

**Interfaces:**
- Consumes: `Part`, `Library`, `DataError`.
- Produces:
  - `pub struct Place { pub name: String, pub part: String, pub trust: Option<String> }`
  - `pub struct Connect { pub a: String, pub b: String, pub link: String }`
  - `pub struct Build { pub name: String, pub what: Option<String>, pub library: String, pub place: Vec<Place>, pub connect: Vec<Connect> }`
  - `pub fn parse_build(text: &str) -> Result<Build, DataError>`
  - `pub struct PinAt { pub placed: usize, pub pin: usize }` (`Copy`)
  - `pub struct Placed { pub name: String, pub part: Part, pub trust: Option<String> }`
  - `pub struct Join { pub a: PinAt, pub b: PinAt, pub link: Part }`
  - `pub struct Bench { pub name: String, pub placed: Vec<Placed>, pub joins: Vec<Join> }`
  - `pub fn resolve(build: &Build, library: &Library) -> Result<Bench, DataError>`
  - `impl Bench`:
    - `pub fn pin(&self, at: PinAt) -> &Pin`
    - `pub fn label(&self, at: PinAt) -> String` gives `"ventuno.usb_c"`
    - `pub fn trust(&self, at: PinAt) -> Option<&str>`
    - `pub fn part_at(&self, at: PinAt) -> &Part`
    - `pub fn joins_at(&self, at: PinAt) -> Vec<(usize, PinAt)>` gives (join index, the other end), in join order
  - Everything here derives `Debug, Clone, Serialize`.

- [ ] **Step 1: Write failing tests:**
  - `resolve_joins_two_pins`: a two-part library and build; one join; `bench.label(join.a) == "supply.usb_c"`.
  - `resolve_rejects_unknown_part`: the error contains the part id.
  - `resolve_rejects_unknown_pin`: the error contains `ventuno.usb_x`.
  - `resolve_rejects_unknown_link`.
  - `resolve_rejects_bad_pin_address`: `"ventuno"` with no dot gives an error containing `ventuno`.
  - `resolve_rejects_self_connection`: a = b.
  - `resolve_rejects_repeated_pair`: the same two pins joined twice, in either order.
  - `resolve_rejects_duplicate_placement_name`.
  - `resolve_rejects_link_kind`: `link` naming a part whose kind isn't `Link`.
- [ ] **Step 2:** Run them. Expected: FAIL.
- [ ] **Step 3:** Implement `build.rs` and `bench.rs`. Use guard clauses, one per refusal.
- [ ] **Step 4:** Run them. Expected: 9 passed.
- [ ] **Step 5: Worked example `walk_parts.rs`.**
  - It holds its data inline as TOML strings: the `usb-c-5v-supply`, `ventuno-q` and `usb-c-cable-3a` parts from Task 8's table, plus the `boot-5v` build.
  - It prints the state at each point: each parsed `Part` (`{:#?}`), the `Library` ids, the `Build`, then the `Bench` with each join's labels.
  - Run `cargo run --offline -p bench-core --example walk_parts`. Expected: four labelled sections, ending `join 0: supply.usb_c — ventuno.usb_c via usb-c-cable-3a`.
- [ ] **Step 6: Owner read-back of module 1.** Show the owner the example's output; corrections go in before Task 5.

### Task 5: Findings and connection checks

**Files:**
- Create: `crates/bench-core/src/check/mod.rs`, `crates/bench-core/src/check/connections.rs`
- Modify: `lib.rs`

**Interfaces:**
- Consumes: `Bench` and its helpers, `Claim::pick`, `range_stricter`, `fmt_num`.
- Produces:
  - `pub enum Severity { Problem, Warning, Note }`
  - `pub enum Family { Connections, Power, Wire, Circuits }`, kebab-case names.
  - `pub struct Evidence { pub what: String, pub fidelity: Fidelity, pub source: String, pub url: Option<String>, pub note: Option<String> }`
  - `pub struct Finding { pub severity: Severity, pub family: Family, pub check: String, pub message: String, pub evidence: Vec<Evidence> }`
  - `pub struct Report { pub findings: Vec<Finding> }` with `pub fn count(&self, s: Severity) -> usize`
  - `pub fn check(bench: &Bench) -> Report`. It runs every check in the order of the module 2 drawing and concatenates the findings.
  - `pub fn evidence_for<T>(bench: &Bench, at: PinAt, what: String, picked: &Picked<T>) -> Evidence`. It fills `url` from the part's `SourceRef`, and appends "other sources disagree: {ids}" to `note` when `disagree` is not empty.
  - In `connections`, each `pub fn …(bench: &Bench) -> Vec<Finding>`. Message texts are exact:
    - `pin_kind_fit`, check `pin-kind`. Allowed pairs, either order:
      - power-out↔power-in
      - ground↔ground
      - logic-out↔logic-in
      - uart-tx↔uart-rx
      - i2c↔i2c
      - usb-c↔usb-c
      - motor-terminal↔motor-terminal

      Anything else is a Problem: `"{a} ({kind a}) can't join {b} ({kind b})"`.
    - `plug_fit`, check `plug-fit`. Link end 0 against pin a, end 1 against pin b. If the pin has a `socket`, the end's `plug` must equal it. If the pin has none, the plug must be `bare`. Problem: `"{link id} end {i} is a {plug} plug; {pin} takes {socket, or "bare wire"}"`.
    - `socket_taken`, check `socket-taken`, for pins with a `socket` and ≥2 joins. Problem: `"{pin} is one socket; {n} plugs connect to it: {other ends, comma-separated, in join order}"`.
    - `usb_c_roles`, check `usb-c-shared-roles`. A usb-c pin with ≥2 joins, where one other end has `power = source` and a different other end has `data ≠ none`, is a Problem: `"{pin} would take power from {source end} and data from {data ends, comma-separated} through one port"`.
    - `level_mismatch`, check `level-mismatch`, for each join pairing a `gives` with an `accepts`.
      - It picks both with each placement's trust. Givers use `|a, b| a.volts < b.volts` (lower is worse); acceptors use `range_stricter`.
      - Problem when the given volts fall outside the range: `"{giver} gives {v} V; {taker} accepts {min}–{max} V"`. Evidence covers both.
      - When it is in range but either side has `disagree`, it is a Note with the same wording plus `"; sources disagree"`.

- [ ] **Step 1: Write failing tests**, one per check, built from tiny inline parts:
  - `pin_kind_fit_flags_power_to_ground` (message exact).
  - `plug_fit_flags_bare_into_usb_c`.
  - `socket_taken_counts_three` (message lists the three ends in join order).
  - `usb_c_roles_flags_power_and_data_from_different_parts`.
  - `usb_c_roles_ignores_single_join`.
  - `level_mismatch_flags_3v3_into_3v5_min` (message `driver.m1_enc_vcc gives 3.3 V; m1.hall_vcc accepts 3.5–5 V`; both evidence fidelities `estimated`).
  - `level_mismatch_passes_3v3_into_3v3_min`.
  - `level_mismatch_note_when_sources_disagree_but_fit` (the trusted source fits, another doesn't: one Note, no Problem).
- [ ] **Step 2:** Run them. Expected: FAIL.
- [ ] **Step 3:** Implement `check/mod.rs` and `check/connections.rs`.
- [ ] **Step 4:** Run them. Expected: 8 passed.

### Task 6: PD contract check (closes module 2)

**Files:**
- Create: `crates/bench-core/src/check/power.rs`, `crates/bench-core/examples/walk_checks.rs`
- Modify: `check/mod.rs` (add `power::pd_contract` to `check`)

**Interfaces:**
- Consumes: Task 5 types, `offers_poorer`, `range_stricter`.
- Produces: `pub fn pd_contract(bench: &Bench) -> Vec<Finding>`, check `pd-contract`, family Power. It applies to each join between a usb-c pin with `power = source` and a `pd_offers` claim, and a usb-c pin with `power = sink` and an `accepts` claim.
  - Pick the offers (source's trust, `offers_poorer`) and the range (sink's trust, `range_stricter`).
  - **No offer within the range** is a Problem: `"{sink} accepts {min}–{max} V over USB-C PD; {source} offers {offered volts, joined by ", "} V. No contract."`. The sink's `accepts.note` rides in its evidence.
  - **Otherwise** take the highest offered volts in range. Contract amps = min(offer amps, the sink's `max_amps` if present). Watts = volts × amps.
    - If the sink has `needs` and watts < needs, it is a Problem: `"{source} gives {sink} {v} V at up to {a} A ({w} W); it needs {n} W"`.
    - Otherwise a Note: `"PD contract {source} → {sink}: {v} V at up to {a} A ({w} W). Sink's request rule is estimated: highest offered voltage in range."`

- [ ] **Step 1: Write failing tests:**
  - `pd_contract_fails_on_5v_only`: VENTUNO-like sink (9–20 V, note "5 V alone causes a fault") with a 5 V-only source. One Problem; message `ventuno.usb_c accepts 9–20 V over USB-C PD; supply.usb_c offers 5 V. No contract.`; the evidence note contains `5 V alone causes a fault`.
  - `pd_contract_picks_highest_in_range`: Anker offers with a sink of 9–20 V, max 3 A, needs 25 W. Note contains `20 V at up to 3 A (60 W)`.
  - `pd_contract_worst_case_uses_anker_jp`: Anker with a 12–12 V sink needing 24 W, no trust. Problem: `anker.usb_c1 gives trigger.usb_c 12 V at up to 1.5 A (18 W); it needs 24 W`. Evidence source `anker-jp`, and its note contains `other sources disagree: anker-com`.
  - `pd_contract_trusted_anker_com_passes`: the same with `trust = "anker-com"` on the anker placement. A Note with `12 V at up to 3 A (36 W)`, no Problem.
  - `pd_contract_skips_non_pd_joins`: usb-c to usb-c with no source role gives no findings.
- [ ] **Step 2:** Run them. Expected: FAIL.
- [ ] **Step 3:** Implement `power.rs` and wire it into `check`.
- [ ] **Step 4:** `cargo test --offline -p bench-core`. Expected: all core tests pass (35).
- [ ] **Step 5: Worked example `walk_checks.rs`.**
  - Inline TOML: the `one-port` build and its five parts from Task 8's table.
  - It prints the `Bench` joins, then each check's findings under that check's name (including checks with none), then the `Report` counts.
  - Run `cargo run --offline -p bench-core --example walk_checks`. Expected: six check sections; `socket-taken` and `usb-c-shared-roles` each show one Problem, and `pd-contract` shows one Note.
- [ ] **Step 6: Owner read-back of module 2.**

### Task 7: The command line

**Files:**
- Modify: `crates/bench-cli/src/main.rs`
- Create: `crates/bench-cli/src/print.rs`, `crates/bench-cli/src/load.rs`, `crates/bench-cli/tests/cli.rs`

**Interfaces:**
- Consumes: `parse_part`, `Library::new`, `parse_build`, `resolve`, `check`, `Report`, `Severity`.
- Produces:
  - `wick-bench check <build-dir> [--dump]`.
    - `load::load_bench(build_dir: &Path) -> Result<Bench, LoadError>` reads `build.toml`. It resolves `library` relative to `build_dir`, then reads `<library>/<id>/part.toml` for every folder. A part whose `id` differs from its folder name is an error.
    - `LoadError { path: PathBuf, what: String }` prints as `ERROR {path}: {what}`.
  - `print::render(report: &Report) -> String` produces the exact format in "Data format".
  - `--dump` prints `{"bench": …, "report": …}` as pretty JSON after the report (STANDARD rule 4: state on demand).
  - Exit codes: 0, 1 or 2 as in "Data format".
  - Unknown command or arguments print usage to stderr and exit 2.

- [ ] **Step 1: Write failing tests in `tests/cli.rs`.** They run `env!("CARGO_BIN_EXE_wick-bench")` against a temporary folder made in the test: a tiny library plus build written with `std::fs` under `std::env::temp_dir()`.
  - `clean_build_exits_0`: a valid fitting build gives exit 0, stdout ends `0 problems, 0 warnings, 0 notes`.
  - `problem_build_exits_1`.
  - `missing_build_dir_exits_2`: stderr starts `ERROR ` and contains the path.
  - `bad_part_file_exits_2_and_names_file`: a part with `fidelity = "verifed"` gives stderr containing `part.toml` and `verifed`.
  - `part_id_must_match_folder`.
  - `no_args_prints_usage_exits_2`.
  - `dump_prints_json_with_bench_and_report`: parse stdout's JSON section; keys `bench` and `report` exist.
  - `render_singular_plural`: unit test in `print.rs`. One problem renders as `1 problem, 0 warnings, 0 notes`.
- [ ] **Step 2:** `cargo test --offline -p bench-cli`. Expected: FAIL.
- [ ] **Step 3:** Implement `load.rs`, `print.rs` and `main.rs`. `main` catches every error at the boundary (STANDARD rule 6), prints it, and returns the exit code via `std::process::ExitCode`.
- [ ] **Step 4:** Run it again. Expected: 8 passed.

### Task 8: Wick's parts and the D1–D3 examples

**Files:**
- Create: `parts/{ventuno-q, usb-c-5v-supply, anker-a1340, espresso-touch-15, usb-hub-c, usb-c-cable-3a, yahboom-4ch-driver, mc400-motor, yahboom-md520z30-12v, jumper-wire}/part.toml`
- Create: `examples/{boot-5v, one-port, encoder-level, encoder-level-md520}/build.toml`
- Create: `crates/bench-cli/tests/examples.rs`

**Interfaces:**
- Consumes: the file formats above and the `wick-bench` binary.
- Produces: the first part library and the three scenarios.

**Part data.** Values and sources are exactly these. A part lists only the pins step 1 uses; its `why` line says pins are added as builds need them.

| Part | Sources (`id`: url or what) | Pins and claims |
|---|---|---|
| `ventuno-q` (board-linux) | `arduino-manual`: https://raw.githubusercontent.com/arduino/docs-content/main/content/hardware/ventuno/boards/ventuno-q/tutorials/first-steps/user-manual/user-manual.md · `arduino-docs`: https://docs.arduino.cc/hardware/ventuno-q | `usb_c`: usb-c, socket `usb-c`, power sink, data host. `accepts` 9–20 V verified arduino-manual, note "5 V alone causes a fault". `max_amps` 3 verified arduino-manual. `needs` 25 W verified arduino-manual, note "about 25 W at full power" |
| `usb-c-5v-supply` (pd-source) | `usb-type-c`: what "USB Type-C specification (usb.org): a source without PD offers 5 V only" | `usb_c`: usb-c, socket `usb-c`, power source. `pd_offers` [5 V 3 A] derived usb-type-c, note "a USB-C source without PD offers 5 V only" |
| `anker-a1340` (pd-source) | `anker-com`, `anker-jp` as in "Data format" | `usb_c1`, `usb_c2`: as in "Data format" |
| `espresso-touch-15` (device) | `espresso-guide`: https://us.espres.so/blog/posts/the-essential-guide-cables-power-and-your-espresso-display, read 2026-12-01 | `usb_c`: usb-c, socket `usb-c`, power sink, data display-sink. No number claims in step 1 |
| `usb-hub-c` (device) | `owner-bench`: what "the owner's bench hub; model not recorded" | `upstream`: usb-c, socket `usb-c`, data device. No number claims in step 1 |
| `usb-c-cable-3a` (link) | `usb-type-c` as above | ends `usb-c`, `usb-c`; no pins. Its 3 A rating comes with step 2's wire checks |
| `yahboom-4ch-driver` (device-by-protocol) | `yahboom-13988`: https://www.yahboom.net/study/Quad-MD-Module/13988 · `wick-notes`: what "Wick question map, 2026-12-01: encoder header gives 3.3 V" | `vin`: power-in, `accepts` 5–12 V verified yahboom-13988. For N in 1..4: `mN_enc_vcc` power-out, `gives` 3.3 V estimated wick-notes, note "not stated on Yahboom's pages (checked 12-08); measure when the board arrives Dec 17"; `mN_enc_gnd` ground; `mN_enc_a`, `mN_enc_b` logic-in |
| `mc400-motor` (motor-dc-brushed) | `mc400-listing`: https://www.amazon.com/dp/B09KL37P43, read 2026-12-01 | `plus`, `minus` motor-terminal. `hall_vcc` power-in, `accepts` 3.5–5 V estimated mc400-listing, note "listing text 'Encoder Voltage: 3.5-5V' read 12-01; page unreachable 12-08; confirm on the order page". `hall_gnd` ground. `a`, `b` logic-out |
| `yahboom-md520z30-12v` (motor-dc-brushed) | `yahboom-13991`: https://www.yahboom.net/study/Quad-MD-Module/13991 | as `mc400-motor`, with `accepts` 3.3–5 V verified yahboom-13991 |
| `jumper-wire` (link) | `generic`: what "female-to-female jumper wire" | ends `bare`, `bare`; no pins |

**Builds:**
- `boot-5v`: `supply` (usb-c-5v-supply) joined to `ventuno` (ventuno-q) on `usb_c`, link `usb-c-cable-3a`.
- `one-port`: `anker` (anker-a1340), `ventuno`, `screen` (espresso-touch-15), `hub` (usb-hub-c). Joins, in order, all with `usb-c-cable-3a`:
  1. `anker.usb_c1`–`ventuno.usb_c`
  2. `screen.usb_c`–`ventuno.usb_c`
  3. `hub.upstream`–`ventuno.usb_c`
- `encoder-level`: `driver` (yahboom-4ch-driver) and `m1` (mc400-motor). Joins with `jumper-wire`:
  1. `driver.m1_enc_vcc`–`m1.hall_vcc`
  2. `driver.m1_enc_gnd`–`m1.hall_gnd`
  3. `m1.a`–`driver.m1_enc_a`
  4. `m1.b`–`driver.m1_enc_b`
- `encoder-level-md520`: the same, with `m1` = `yahboom-md520z30-12v`.

- [ ] **Step 1: Write failing tests in `tests/examples.rs`.** Each runs the binary on `../../examples/<name>`, relative to `CARGO_MANIFEST_DIR`.
  - `d1_boot_5v`: exit 1. Stdout contains:
    - `PROBLEM power/pd-contract: ventuno.usb_c accepts 9–20 V over USB-C PD; supply.usb_c offers 5 V. No contract.`
    - `5 V alone causes a fault`
  - `d2_one_port`: exit 1. Stdout contains:
    - `PROBLEM connections/socket-taken: ventuno.usb_c is one socket; 3 plugs connect to it: anker.usb_c1, screen.usb_c, hub.upstream`
    - `PROBLEM connections/usb-c-shared-roles`
    - `NOTE power/pd-contract: PD contract anker.usb_c1 → ventuno.usb_c: 20 V at up to 3 A (60 W)`
  - `d3_encoder_level_kit_motor`: exit 1. Stdout contains:
    - `PROBLEM connections/level-mismatch: driver.m1_enc_vcc gives 3.3 V; m1.hall_vcc accepts 3.5–5 V`
    - `estimated, mc400-listing`
  - `d3_encoder_level_md520`: exit 0; stdout ends `0 problems, 0 warnings, 0 notes`.
- [ ] **Step 2:** `cargo test --offline -p bench-cli --test examples`. Expected: FAIL (no data files yet).
- [ ] **Step 3:** Write the 10 part files and 4 builds from the tables.
- [ ] **Step 4:** Run the same command. Expected: 4 passed.
- [ ] **Step 5: Owner run-through** (the stranger check). Run these and show the full output:
  - `cargo run --offline -q -p bench-cli -- check examples/boot-5v`
  - `cargo run --offline -q -p bench-cli -- check examples/one-port`
  - `cargo run --offline -q -p bench-cli -- check examples/encoder-level`
  - `cargo run --offline -q -p bench-cli -- check examples/encoder-level-md520`
  - `cargo test --offline` (expected: every test passes, 47 in all)
- [ ] **Step 6:** Ask the owner whether to commit. On yes: `git add -A && git commit` with message `bench: core, static checks and Wick's first parts (step 1)` and the attribution line.

## Changes from the design, for the owner to see

- **D2's "port budget"** is shown as the agreed PD contract note: 20 V at up to 3 A, 60 W, against the board's ~25 W need. A per-port load budget needs currents, so it comes in step 2.
- **A new part kind, `device`,** covers the screen and the hub: pins and power needs, no behaviour yet. The design's kind list had no fit for them.
- **Static checks in step 1:** five connections checks plus the PD contract. The wire family, the circuits family, budgets, run time and cable ratings move to step 2, because they need currents.
- **D3 corrected:** see "Corrections" at the top of `docs/design.md`.

## Open after step 1 (owner's call)

- **Worst case is picked per claim, not per pair.**
  - A giver whose other source says 5.5 V, going into a 3.3–5 V pin, keeps 3.3 V, so the result is only a Note.
  - An acceptor's wider other range can hide a fault.
  - `offers_poorer` compares total watts, not watts at the sink's voltage.
  - No current data hits this.
  - Proposed for step 2: with no trust set, try every source pairing and report the worst result.
- **pd_contract skips, without saying so, a USB-C sink with no `accepts`.**
  - A PD source joined straight to the screen reports nothing.
  - Proposed for step 2: a "not checked" Note (STANDARD rule 6: degrade visibly).
- **`usb-c-cable-3a` cites `usb-type-c`.**
  - That source's `what` is about sources without PD, not about cables.
  - Find the cable's own source when step 2 adds wire checks.
