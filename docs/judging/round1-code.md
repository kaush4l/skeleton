# Round 1 judging: Code, and Self-documented project

Judged on branch `dev/firmware` at `f896a38` (2026-11-30), read-only. The judge did not write this
code. Vocabulary: **module**, **interface**, **implementation**, **depth**, **seam**, **adapter**,
**leverage**, **locality**; the deletion test; "the interface is the test surface"; "one adapter =
hypothetical seam, two = real".

What was done: read every file's first doc comment in order (52 Rust files), read fully
`core/src/concept.rs`, `core/src/keep.rs`, `packages/router/src/applier.rs`,
`packages/router/src/concept.rs`, `concepts/address_pool/{mod,nm_shared}.rs`,
`concepts/wireless_network/{mod,hostapd,nm_hotspot}.rs`, `server/src/lifecycle.rs`,
`core/src/{screen,node,parameter}.rs`, `registry.rs`, `machine.rs`, `server/src/main.rs`; skimmed
the rest; grepped every numeric literal outside tests; ran `cargo test --workspace` (243 passed);
ran `wickd --machine simulated --dev --listen 127.0.0.1:8198`, fetched `/` and `/lifecycle` with
curl, then stopped it; read `GLOSSARY.md`, `README.md`, `docs/lifecycle.md`,
`docs/writing-a-concept.md`, `docs/manual/{00-how-to-read,address-pool,wireless-network}.md`.

## Verdicts

| Department | Verdict | Why, in one paragraph |
|---|---|---|
| **Code** | **acceptable** (upper end) | Readable well above the norm: plain names, a header on every file that explains *why*, a pure core with the clock and the machine passed in, argv-only commands, secrets that cannot be printed, sentence-named tests. The safety design (declared reach checked three times, apply → keep → undo with a crash record) is careful. It stops short of strong on the owner's own bar: the job/way seam leaks (way-private fields live in the job's types, so a new way edits the job), switching ways is refused so the seam only works at first start, a configurable parameter (`keep_window_seconds`) is contradicted by three hard-coded "90 seconds", agent rules are spread over three files, and two size limits that must agree are set apart (crash recovery can fail to read its own record). |
| **Self-documented project** | **strong** (with one must-fix) | A newcomer reading only the file headers in order can rebuild the system: core rules, the router package, the machine seam with two adapters, the applier, the server's one door. The glossary, the per-job manual chapters (checked against the code: accurate apart from one rule), the "what this page reads and changes" card and the contributor standard are unusually good. The must-fix: the lifecycle view is **not** exact. `docs/lifecycle.md` says the in-app view "cannot drift from the code", but the function names are hand-typed strings in three files, several rows name the wrong file, and the doc and the app disagree on which stage some functions belong to. "concept" also means three things. A contributor could not add the blocklist job from `docs/writing-a-concept.md` alone (14 gaps below). |

## Ranked findings

Severity: H = breaks a stated promise of the project; M = a reader or a future job will trip on
it; L = polish.

| ID | Sev | Where | Problem | Concrete fix |
|---|---|---|---|---|
| CD-01 | H | `core/src/concept.rs:54-58` vs `concepts/wireless_network/mod.rs:101,174-177`, `concepts/address_pool/mod.rs:73-74,115-116`; endorsed in `docs/writing-a-concept.md:125-126` | The core promises "a second way is a new file, not a change to the job". But the job's shared types carry each way's private state: wireless `Seen.hostapd_file: hostapd::FileState` and `Seen.hotspot: Option<nm_hotspot::Profile>`, wireless `Settings.bridge` "(hostapd way)", address pool `Settings.profile` "(nm-shared way)" and `Seen.fixed_file`. The job module imports its ways' types, so the dependency points the wrong way, and a third way must edit `mod.rs`. | Pass the raw `&Answers` to `Way::check` and `Way::plan` (the concept already holds them) so a way re-reads its own file/profile from the answers; delete the per-way `Seen` slots. Move way-only settings to a per-way section of the settings file (`{"way": "...", "settings": {...}, "way_settings": {...}}`) that `Concept` hands only to that way. Then "new way = new file + one line in `concept()`" is true. |
| CD-02 | H | `docs/lifecycle.md:14-15`; place lists in `core/src/screen.rs:215-228`, `server/src/main.rs:84-101`, `server/src/pages.rs:292-302` | The lifecycle view is claimed to be built from `file!()` "so it cannot drift". Only the file paths come from `file!()`; every function name is a hand-typed string, kept in three files, and they have drifted (see the table in section 5): `Field::accept` attributed to `core/src/concept.rs` (it is in `field.rs`); `Proposal::from_way` attributed to `core/src/reach.rs` (it is in `concept.rs:379`); `Way::check` shown in `iproute2.rs` and `Way::check`/`Way::plan` in `neighbours.rs`, which implement neither (they use the defaults at `core/src/concept.rs:142-149`); `Job::take` is in Choose in the app but in Check in the doc; the app has `Concept::propose` and the doc never mentions it; the doc lists `Lifecycle::look/screen`, `screen::concept_screen`, `Keeper::handle(Event::Apply)`, `Machine::run`/`admit_command`, `Journal::note`, `pages::act`, the tick task, none of which the app shows. | Keep one list of `Place` rows in one module (the server's `lifecycle.rs` is the natural home). Make each row carry whether the function is the trait default ("default in core") by asking the concept which methods a way overrides (a `WayAbout` flag set, or a `const OVERRIDES: &[&str]`). Add a test that, for each row, the named `fn` text appears in the named file. Generate the tables in `docs/lifecycle.md` from the same list (a `cargo run --example lifecycle-md`), or add a test that the doc's rows equal the list. Drop "cannot drift" until the test exists. |
| CD-03 | H | `core/src/keep.rs:65,73`; `core/src/screen.rs:325`; asserted in `server/src/lifecycle.rs:564` | `keep_window_seconds` is a parameter (30 to 600), but `UndoReason::says` journals "nobody pressed Keep within 90 seconds" and the Apply card says "90 seconds unless the owner changed it". Set 120 in `wickd.json` and the journal and the plan page state a falsehood. The test pins the wrong text. | `UndoReason::NoKeepInTime { window: Duration }` (or `Keeper::undo_reason_says(&self)`), and `proposal_screen(..., keep_seconds: u64)`. Add a lifecycle test with `keep_window: 120` that checks the journal line says 120. |
| CD-04 | M | `GLOSSARY.md:11-12`; `core/src/concept.rs` (defines `Job`, `Way`, not `Concept`); `packages/router/src/concept.rs` (`Concept`); `packages/router/src/concepts/` (jobs); `docs/writing-a-concept.md` (writing a job) | One word, three referents. The glossary defines **concept** twice ("the same thing as a job" and "a job together with its ways, its current settings and its latest look"). Core's `concept.rs` header documents a type that lives in another crate. A 10-year-old reading `concepts/address_pool/mod.rs` ("This file is the **job**") and then `concept.rs` cannot tell whether a concept is the job or the box around it. | Pick one meaning per word. Recommended: **job** = the domain idea and the folder (`concepts/` → `jobs/`, `core/src/concept.rs` → `core/src/job.rs`, `writing-a-concept.md` → `writing-a-job.md`); **concept** = only the `Concept` holder (or rename the holder `HeldJob`/`JobDesk` and retire "concept"). One glossary row per word. |
| CD-05 | M | `packages/router/src/concept.rs:228-243,257-260`; `docs/manual/wireless-network.md:97-100`; `docs/writing-a-concept.md:50-51,373-374` | The Way seam is real at compile time (two wireless adapters, both tested) but not at run time: the form offers a "Way" choice that is always refused ("handover plan ... not written yet"). The seam is only exercised by `adopt` on first start. The contributor doc requires a `### Way` guide heading and never says switching is refused (only `docs/architecture.md:254` O6 does). | Either hide the Way field until handover exists (show the ways card only), or add `Way::stop(seen) -> Plan` and `Way::start(settings) -> Plan` and let `Concept` compose "stop old, start new" with undo. Say the current state in `writing-a-concept.md` section 2. |
| CD-06 | M | `server/src/mcp.rs:270-276`, `server/src/lifecycle.rs:303-324,380`; claim at `server/src/guard.rs:2`; scope held twice at `server/src/main.rs:62` and `lifecycle.rs:77` | "Who may do what" for agents lives in three places: per-tool scope in `mcp.rs`, apply rules in `Lifecycle::apply`, keep rule in `Lifecycle::keep`. The guard's header says "Every rule about who may ask what is in this file". `Scope` comparison relies on enum declaration order (`config.rs:174-184`, `lifecycle.rs:304`) with no comment saying so. | A pure `core` (or server) module `policy` shaped like `Keeper`: `decide(actor, act, plan_by, impact, scope, autonomy) -> Allow / WaitForOwner / Refuse(sentence)`, tested with a table of plain values. `mcp.rs` and `lifecycle.rs` call it; `Wick.agent_scope` goes. Fix the guard header to point at it. |
| CD-07 | M | `packages/router/src/applier.rs:151,252`; `packages/router/src/machine.rs:32-40`; `files.rs` `write_private` (no limit) | The pending record is written without a limit but read back with `LONGEST_RECORD` = 16 MiB. It holds the old content of every file a plan overwrote, and a file may be as large as `answer_limit_kib` (configurable to 65 536 KiB). Raise the answer limit, apply a plan that rewrites a large file, crash: `recover` refuses its own record and the change is **not** undone, breaking "a change nobody kept never outlives the program". | Derive the record limit from the answer limit (record limit = answer limit × files per plan, or refuse at `Pending::save` when the record exceeds what `recover` will read, so the step fails *before* it runs). Add a test with a small answer limit. |
| CD-08 | M | `server/src/lifecycle.rs:384-391` | On Keep: settings are saved, then `let _ = self.pending.clear();` discards a failure, then the journal says "kept by ..." even when the settings save failed. If the record cannot be removed, the next start undoes a change the owner was told is kept, while the settings file says the new values. | Journal and return both failures. Make "kept" a state of the record (atomically rewrite it with `kept: true`, which `recover` skips) rather than relying on deletion; write "kept" to the journal only after both writes succeed. Test with an unwritable state folder. |
| CD-09 | M | every job: `wireless_network/mod.rs:204,218,364`, `address_pool/mod.rs:168,192,201`, `road_map/mod.rs:187,205,214`, `devices/mod.rs:126,130,142`; `usize::try_from(...).unwrap_or(0)` at `address_pool/mod.rs:133`, `road_map/mod.rs:166,322`, `devices/mod.rs:165` | Parameter plumbing is copy-pasted into each job: add the fields, apply the changes, check the hand-edited file. Forget `check_file` and an out-of-range hand edit is silently accepted; nothing tests that every job wires all three. | Let `Concept` do it: add `fn tuning(settings: &mut Self::Settings) -> &mut Tuning` to `Job` (default: none). `Concept::fields`, `propose` and `load` then add, apply and check parameters for every job. Add `Tuning::count(&P) -> usize`. Delete 12 lines from jobs and one way to get it wrong. |
| CD-10 | M | `address_pool/nm_shared.rs:26,194-200`; `wireless_network/mod.rs:101`; `wireless_network/hostapd.rs:156`; `devices/neighbours.rs` header | The **home network** (bridge `br-wick`, profile `wick-lan`) is a planned job with no code, so its facts are smeared across three jobs: the address pool hard-codes `wick-lan` and knows the wireless job's systemd unit name `hostapd@{ap}.service` to repair the bridge; the wireless job stores the bridge; devices rediscovers "homes". One networking concept, four places. | Until the job is built, a small shared module (`programs/home.rs` or `concepts/home_network/facts.rs`) that reads the bridge, its profile and its access-point ports, and owns `restart_home_network(profile, aps) -> Vec<Command>`. Jobs import it; the unit-name format lives once. |
| CD-11 | M | tests: `server/src/pages.rs`, `server/src/api.rs` (0 tests); `server/src/mcp.rs` tests (schema and headers only); `server/src/lifecycle.rs:487-497` | No test reaches a page handler or the API (CSRF refusal at handler level, the observe-mode message, the approve route). MCP tools are never called through `Lifecycle`. Untested rules: scope `read`/`plan` refusals, "an agent may only apply plans it proposed itself" (`lifecycle.rs:307-309`), a non-default keep window (would have caught CD-03), a failing pending clear (CD-08), the lifecycle places (CD-02). | Add `actix_web::test` tests for `POST /c/{job}` without CSRF, `POST /plans/{id}/apply` in observe mode, and `POST /mcp tools/call apply` for each scope; one lifecycle test per agent rule. |
| CD-12 | M | `core/src/keep.rs:49` (`Stage`), `core/src/screen.rs:157` (`Phase`); `docs/lifecycle.md:3`, `screen.rs:236`, `main.rs:82` | The docs call look/choose/check/plan/apply/keep "stages"; in code those are `Phase`, and `Stage` is the keeper's state (Quiet/Applying/Waiting/Undoing). `Phase` lives in `screen.rs` although it is a domain idea, not a screen. | Rename `Stage` → `KeepState` (or `InFlight`), keep "stage" for the six lifecycle stages (`Phase` → `Stage`) and move it next to the lifecycle rules (`core/src/lifecycle.rs` or `keep.rs`). |
| CD-13 | M | see section 3 | Numbers outside `Parameter` that are policy, not fact: HTTP timeouts, the login pause cap, the password minimum, render caps; and server fallbacks that retype parameter defaults (`main.rs:178-208`). `docs/manual/00-how-to-read.md:36` says no parameter "is hidden in the code". | Make the policy ones parameters (list below), name the facts as `const` with their source, and replace `unwrap_or(32)` etc. with `MOST_PLANS.default`. |
| CD-14 | L | `wireless_network/hostapd.rs:255-282,329`; `nm_hotspot.rs:177-229,202`; `secrets.rs:87` | Clever code a newcomer cannot follow: `((channel - 149) / 4).is_multiple_of(2)`, `first..first + 16` and `first + 6` for 80 MHz centres, `unwrap_or(5000) < 3000` for the band; six parallel `[String; 6]` arrays whose order must match the allowance; `band_label(s.band) == "2.4"` instead of a `match`; `lower.contains("wick") && length < 20`. | Replace the channel arithmetic with a table of blocks (`const BLOCKS: &[(first, last, centre_40s, centre_80)]`) from the regulatory source; one `const FIELDS: &[(nmcli_key, fn(&Settings)->String, fn(&Profile)->String)]` drives the allowance, the before/after values and `modify`; name `BAND_EDGE_MHZ`. |
| CD-15 | L | `GLOSSARY.md` | Words the code and pages use with no glossary row: **look** (the question type, `Look`), **answers**, **proposal**, **tuning**, **keeper**, **pending record**, **in flight**, **actor**, **reach** (the module behind "allowance"), **trade-off**, **notice**, **about** (the type name behind "declaration"). | Add rows; say in the **declaration** row that the code type is `About`/`WayAbout` and the module is `reach`. Or rename `About` → `Declaration`. |
| CD-16 | L | `core/src/node.rs:18,171-186`; `core/src/health.rs` (re-exported at `lib.rs:43`, no caller); `packages/router/src/machine.rs:74-76` | Speculative or shallow modules: `Node<M>` and `Node::map` have one message type in production (`Action`), so the generic is a hypothetical seam used only by a test; `health.rs` has no caller (the health-checks job is planned); `admit_look` is a one-line pass-through to `check_look`. | Drop `M` (use `Action`) until a second message type exists; keep `health.rs` but say "ahead of need: no caller until health-checks" in its header; inline `admit_look`. |
| CD-17 | L | `server/src/lifecycle.rs:261-270`; `server/src/pages.rs:305-330` | The server edits finished view trees by position: `children.insert(1, ...)` to add an approval card (a second, different approval UI next to `screen::approval_banner`), and pushing a parameters card into `lifecycle_screen`'s output. A change to the screen's order silently moves or breaks these. | Give `proposal_screen` an `approval: Option<...>` argument and `lifecycle_screen` a `parameters: &[(Parameter, i64)]` argument, so core builds the whole page. |
| CD-18 | L | `address_pool/mod.rs:127/281, 196/221`; `wireless_network/mod.rs:202/233, 213/372` | A trait method and a free function with the same name in the same file (`page`/`page`, `check`/`check`, `fields`/`fields`). A reader searching `fn check` lands on two. | Inline the free functions into the `impl Job`, or name them `check_settings`, `draw_page`. |
| CD-19 | L | `docs/writing-a-concept.md:336-337` vs `address_pool/mod.rs:221-279` and `docs/manual/address-pool.md:31-32`; `docs/lifecycle.md:93-95`; `packages/router/src/machine.rs:19-21` | Small doc/code drift: the "agreed" rule "the pool must exclude ... every fixed address" is not checked, and the manual says a fixed address "may be outside the dynamic range" (so may be inside); the worked example says hostapd's questions come in "round two", but with adopted settings the interface is known in round one; the machine header says "a program, a first argument or a file" is checked, but the whole argument pattern is. | Either check fixed-in-range or soften the rule; fix the two sentences. |

## 1. Readability

**Headers only, in order.** It works. From the 52 headers alone a reader learns: core holds the
shapes and rules and never does input/output (`core/src/lib.rs:25-27`); a job is written once and
each way supplies only what differs (`core/src/concept.rs:3-9`); allowances are a tiny pattern
language checked by core and again by both machines (`reach.rs`, `machine.rs:17-22`); the
applier's five numbered steps and its undo order, with the reason for that order
(`applier.rs:3-31`); the keeper as a state machine with an ASCII diagram (`keep.rs:18-23`); the
server's run order as a numbered list (`server/src/main.rs:1-17`); and the guard's numbered checks.
The headers state *why* far more often than *what* ("That order is what 'restart the service'
undo commands need", `applier.rs:23-25`; "Only fixed addresses changing cannot cut anyone off",
`nm_shared.rs:184-186`). This is the best part of the project.

**Where a newcomer (or a bright 10-year-old) gets lost.**

- `core/src/concept.rs:14-20` describes `Concept`, which is not in that file or crate (CD-04).
- `Held` / `Holding` (`packages/router/src/concept.rs:117-139`) are not plain words; "a job with
  its ways, type-erased" is what they are. The header does explain the reason (one list of jobs
  with different settings types), which helps.
- `About` and `WayAbout` are the code names for what every doc calls a **declaration**; `reach`
  is the module for what the glossary calls an **allowance** (CD-15).
- `Stage` vs `Phase` (CD-12).
- The allowance mini-language uses `*`, `?` and the Unicode `…` (`reach.rs:179-192`). Typing three
  ASCII dots gives a literal word, not "any further values"; nothing says so.
- hostapd channel arithmetic and the positional nmcli arrays (CD-14).
- `civil_from_days` (`journal.rs:139-150`) is opaque arithmetic, but its doc comment names
  Howard Hinnant's algorithm, which is the right "why".
- Duplicate names for trait method and free function (CD-18).

**The six files read fully.** `core/src/concept.rs`: deep and well explained; the six numbered
"why the interfaces have this shape" points (`:48-76`) are exemplary, except point 1's claim
(CD-01). `core/src/keep.rs`: a model module, pure and table-testable, one defect (CD-03).
`applier.rs`: clear and careful; the order-of-undo reasoning is written down; record size (CD-07).
`address_pool/mod.rs` + `nm_shared.rs`: plain story, plain checks, the board side effect (restart
hostapd after bringing the bridge up) explained where it is done; way-private fields in job types
(CD-01), home network smeared (CD-10). `server/src/lifecycle.rs`: readable, but 650 lines doing
six jobs at once (plan store, look cache, agent policy, settings persistence, start/recovery/adopt,
screen assembly); CD-06, CD-08, CD-17.

## 2. Domain mapping

| Concept | One obvious place? | Notes |
|---|---|---|
| wireless network | yes: `concepts/wireless_network/` | way types leak into the job (CD-01) |
| address pool, fixed address | yes: `concepts/address_pool/` | `profile` is a way setting in the job |
| road map | yes: `concepts/road_map/` | clean; "road", "cost", "out" map to route, metric, dev with both names shown |
| devices | yes: `concepts/devices/` | reads the lease file through the shared `programs/dnsmasq.rs` (good) |
| home network | **no**: 4 places | CD-10 |
| allowance / declaration | `core/src/reach.rs` + `About`/`WayAbout` in `concept.rs` | names differ from the glossary (CD-15) |
| plan, step, command, impact, problem | yes: `core/src/plan.rs` | |
| keep, undo | `core/src/keep.rs` (rules) + `applier.rs` (doing) + `lifecycle.rs` (wiring) | split is deliberate and stated in each header |
| parameter | `core/src/parameter.rs` | plumbing repeated per job (CD-09) |
| look / answers / seen | `concept.rs` | no glossary rows for look and answers |
| agent rules | **no**: `mcp.rs`, `lifecycle.rs` ×2 | CD-06 |

Word drift between glossary, code and pages: **concept** (three meanings, CD-04); **stage**
(CD-12); **declaration** vs `About` and **allowance** vs `reach` (CD-15). **job**, **way**,
**plan**, **step**, **keep**, **parameter**, **seen**, **adopt**, **impact**, **journal** are used
the same way in the glossary, the code and the pages.

## 3. Customizability: numeric literals in logic

Job tunables are well extracted: 28 `Parameter`s, each with key, label, help, unit, default and
range, shown on the page or the lifecycle page, refused on load when out of range. Facts are
mostly named constants with their source (`CHANNELS_5`, `RADAR_CHANNELS`, `HT_FLAGS` with "facts
about the board's radio, not choices"). What remains in logic:

**Should be parameters (policy the owner could reasonably tune):**

| File:line | Literal | Suggested parameter |
|---|---|---|
| `server/src/main.rs:234` | `client_request_timeout(5 s)` | `request_timeout_seconds` |
| `server/src/main.rs:235` | `client_disconnect_timeout(2 s)` | `disconnect_timeout_seconds` |
| `server/src/main.rs:236` | `keep_alive(5 s)` | `keep_alive_seconds` |
| `server/src/guard.rs:296` | longest login pause `3600 s` (and `.min(8)` doublings at `:295`) | `login_pause_most_seconds` |
| `server/src/secrets.rs:77` (also `main.rs:130`, `cli.rs:60` text) | password minimum `15` | `admin_password_min_length` (default from NIST SP 800-63B) |
| `server/src/secrets.rs:87` | `"wick"` rule `< 20` | fold into the minimum, or name it |
| `server/src/pages.rs:148` | `recent(10)` journal lines on the overview | `recent_changes_shown` |
| `wireless_network/hostapd.rs:230` | `he_rts_threshold=1023` | `rts_threshold` (DD-WRT exposes it) |
| `core/src/keep.rs:73`, `core/src/screen.rs:325` | "90 seconds" in text | read `KEEP_WINDOW`'s value (CD-03) |

**Should be named constants (facts or structure, with their source):**

| File:line | Literal | Name |
|---|---|---|
| `server/src/main.rs:178,189,190,192,207,208` | `unwrap_or(32/16/5/60/1/64)` | use `MOST_PLANS.default` etc. |
| `server/src/main.rs:212` | tick `1 s` | `TICK` (the keep deadline's resolution) |
| `server/src/main.rs:250`, `cli.rs:53` | `127.0.0.1:8088` twice | `DEFAULT_LISTEN` |
| `server/src/guard.rs:274` | `60 s` MCP rate window | `RATE_WINDOW` (tied to "per minute") |
| `server/src/guard.rs:266`, `:388`; `mcp.rs:70,179,180,197` | `256`, `128`, `64` input caps | `LONGEST_TOKEN`, `LONGEST_COOKIE`, `LONGEST_ID`, `LONGEST_JOB_ID` |
| `server/src/text.rs:47,50` | `take(200)` code lines, `take(500)` rows | beside `LONGEST_LINE`, `LONGEST_TEXT` |
| `server/src/html.rs:48,234,638` | id `80`, textarea rows `5`, reload `1500` ms | named |
| `server/src/lifecycle.rs:228`, `core/src/concept.rs:315` | `take(40)` twice | `LONGEST_ECHO` |
| `server/src/lifecycle.rs:233` | plan id `..32` hex | `PLAN_ID_HEX` |
| `packages/router/src/linux.rs:105,220` | stderr `take(3)`, poll `10 ms` | named |
| `core/src/reach.rs:195` | name `<= 64` | `LONGEST_NAME` |
| `packages/router/src/net.rs:115,125` | `1..=15`, `1..=63` | `IFNAMSIZ`, `LABEL_MOST` (RFC 1035) |
| `wireless_network/mod.rs:241,374` | SSID `32` twice | `SSID_MOST_BYTES` |
| `wireless_network/mod.rs:249,395` | passphrase `8..=63` twice | `PASSPHRASE_CHARS` (802.11i) |
| `wireless_network/mod.rs:409`, `hostapd.rs:328`, `nm_hotspot.rs:143` | widths `[20, 40, 80]` three times | `WIDTHS_MHZ` |
| `wireless_network/mod.rs:425` | channel `165` | `LONE_CHANNEL` |
| `wireless_network/mod.rs:444`, `docs/manual/wireless-network.md:224` | radar listen `60 s` | `RADAR_LISTEN_SECONDS` (feed it to the keep window, see deepening D-8) |
| `wireless_network/hostapd.rs:260-262,275-278,329` | `7`, `149`, `36`, `4`, `16`, `6`, `2`, `5000`, `3000` | block table and `BAND_EDGE_MHZ` (CD-14) |
| `address_pool/mod.rs:140,148` | `max_len: 15` | `IPV4_TEXT_MOST` |
| `road_map/mod.rs:262`, `road_map/iproute2.rs:74` | tables `1..=252` twice | `OWNER_TABLES` |
| `packages/router/src/applier.rs:151` | `LONGEST_RECORD` 16 MiB | derive from the answer limit (CD-07) |

## 4. Dynamism: the job/way seam and the deletion test

**Is the seam real?** Yes in code: `Way<WirelessNetwork>` has two adapters, `Hostapd` and
`NmHotspot`, both driven through the same `Concept` and tested (`nm_hotspot.rs:278-319` adopts the
hotspot way when hostapd is missing). The `Machine` seam is also real (Linux, Simulated), and so is
the view-tree seam (HTML and text renderers). But the Way seam only acts at first start: switching
is refused (CD-05).

**What a third wireless way costs today** (say, `iwd` AP mode): one new file (~300 lines: the
declaration, looks, see, adopt, check, plan, tests); **plus** a new slot in the job's `Seen`
(`mod.rs`), possibly a field in `Settings`, one line in `concept()`, a manual section, synthetic
fixtures. With CD-01's fix it would be the file, one line and the manual.

**Deletion test.**

| Module | Delete it, and ... | Verdict |
|---|---|---|
| `Concept` (`packages/router/src/concept.rs`) | type erasure, the order of checks, declared-looks-only, refused commands, the settings file format, adopt and probe would reappear in `lifecycle.rs` and in every test helper | **deep**, earns its place. The public methods are one-line pass-throughs to the private `Held` trait (10 + 10); that is the standard erasure pattern and acceptable. |
| `Job` trait | the job/way split collapses; each way would re-implement form, checks and page | **deep**: 2 required methods, 4 defaults; leaks way state (CD-01) |
| `Way` trait | the two wireless programs could not share a job | **real seam** (two adapters), only used at adopt time (CD-05) |
| applier | pending record, file copies, undo order and crash recovery would move into the server | **deep**: small interface (`apply`, `undo`, `recover`, `Pending`), much behaviour |
| server `lifecycle.rs` | pages, MCP and the API would each re-implement mode, plan store, agent rules, keep wiring | **deep** but not cohesive: six responsibilities; extract agent policy (CD-06) and a plan store |
| `core/src/screen.rs` | both renderers and the server would build page trees | **deep**; holds lifecycle `Phase` and hand-typed places that belong elsewhere (CD-02, CD-12) |
| `core/src/node.rs` | the two renderers lose their shared contract | **real seam** (HTML, text); the generic `M` is hypothetical (CD-16) |
| `machine.rs::admit_look` | callers call `check_look` | **shallow** pass-through (CD-16) |
| `core/src/health.rs` | nothing changes today | **speculative** (CD-16) |

## 5. Lifecycle view: doc vs app vs code

Fetched `GET /lifecycle` from the simulated server on 127.0.0.1:8198 (then stopped it).

| Stage | `docs/lifecycle.md` | In-app `/lifecycle` | Code truth |
|---|---|---|---|
| Look | server `Lifecycle::look`, `Lifecycle::screen`; router `Concept::look → Holding::look_with`; core `reach::check_look`; way `looks`/`see`; `Machine::look → admit_look`; core `screen::concept_screen` | core `check_look`; router `Concept::look`, `Machine::look`; each active way `Way::looks, Way::see` | app omits the server rows and `concept_screen`; doc is right |
| Choose | `pages::propose`, `mcp::propose`; `Job::fields`; `Changes::check`, `Field::accept` in `concept.rs`, `field.rs` | `Changes::check, Field::accept` → **`core/src/concept.rs` only**; `pages::propose, mcp tool propose` → `pages.rs` only; `Job::fields, Job::take` | `Field::accept` is in `field.rs`; `mcp::propose` is in `mcp.rs` |
| Check | `Job::take`, `Job::check`; `Way::check`; `Proposal::new` | `Proposal::new`; `Job::check`; `Way::check` **for every active way, including `iproute2.rs` and `neighbours.rs`** | `iproute2` and `neighbours` do not implement `check`; the trait default in `core/src/concept.rs:142` runs. `Job::take` stage differs between doc and app |
| Plan | `Way::plan`; `Proposal::from_way → refused_commands` in `concept.rs`, `reach.rs`; `Lifecycle::propose`, `plan_screen → proposal_screen` | `Proposal::from_way, reach::refused_commands` → **`core/src/reach.rs` only**; `Concept::propose`; `Lifecycle::propose`; `Way::plan` **including `neighbours.rs`** | `from_way` is `concept.rs:379`; `neighbours` uses the default `plan`; the doc never names `Concept::propose`, which is where choose, check and plan are joined |
| Apply | `pages::act`/MCP → `Lifecycle::apply`; `Keeper::handle(Event::Apply)`; `applier::apply`; `Machine::run → admit_command`; `Journal::note` | `Lifecycle::apply`; `applier::apply` | app omits the keeper, the machine and the journal |
| Keep | `Lifecycle::keep`, `undo`, `tick` (+ `main.rs` task); `Keeper::handle`; `applier::undo` | same, without `main.rs` | doc says the settings file is "written and loaded"; `save` loads then writes (`lifecycle.rs:435-439`) |

Conclusion: the six stages and their order match; the function-to-file mapping is not exact in
either the doc or the app, and the two disagree. Fix per CD-02.

## 6. Self-documentation, and the blocklist dry run

**Manual chapters vs code.** `address-pool.md` was checked line by line against
`address_pool/{mod,nm_shared}.rs`: commands, order, undo, impact split, notice, limits and
parameter ranges all match. `wireless-network.md`'s Apply, impact and safety sections match
`hostapd.rs`/`nm_hotspot.rs` (39-line file, `(hidden)`, refusals). `00-how-to-read.md` matches the
lifecycle. Drift found: CD-19 (fixed addresses vs range) and `00-how-to-read.md:36` ("none is
hidden in the code", see section 3). The registry test that every field has a `### <label>`
heading in its guide (`registry.rs:172-185`) is an excellent self-documentation guard.

**Dry run: a `blocklist` job with two ways, using only `docs/writing-a-concept.md`.**

Outline a contributor would write:

```text
packages/router/src/concepts/blocklist/
  mod.rs
    ABOUT { id: "blocklist", title: "Blocklist", expert: "DNS sinkhole ad blocking", ... ,
            parameters: &[MOST_NAMES, LIST_SIZE_KIB, REFRESH_HOURS], guide, source }
    Settings { lists: Vec<String> (HTTPS URLs), extra: Vec<String> (names to block),
               allowed: Vec<String> (never block), answer: NoSuchName | NullAddress, tuning }
    Seen { blocked_now: Option<usize>, source, notes, (per-way slots?) }
    impl Job: fields (Lines, Lines, Lines, Choice + parameters), take (parse names,
              "Line n: ..."), check (names valid; never block the router's own needs), page
    pub fn concept() -> Concept::new(Blocklist, vec![Box::new(dnsmasq_rules::DnsmasqRules),
                                                     Box::new(filter::ExternalFilter)])
  dnsmasq_rules.rs
    WAY: reads/changes /etc/NetworkManager/dnsmasq-shared.d/wick-blocklist.conf,
         nmcli connection up *, systemctl restart hostapd@*.service
    looks: the file; see: count address=/.../ lines; plan: write `address=/name/` (no such
    name) or `address=/name/0.0.0.0`; bring the home profile up; restart its access points
  filter.rs
    WAY: an external filtering resolver: write `server=<filter address>` (and `no-resolv`)
    into dnsmasq-shared.d, or set the DNS that the pool hands out; looks: the file, a probe query
docs/manual/blocklist.md  (story, how it works, the ways, page, ### per field, Apply, safety)
registry.rs: move "blocklist" from PLANNED to built(); concepts/mod.rs: pub mod blocklist;
programs/dnsmasq.rs: reader for address= lines (and `dnsmasq --test` output)
tests: parser, one per check, plan with exact commands and undo, idempotence, through Concept
```

Gaps hit, in the order they were hit:

1. **Fetching the lists.** Section 11 requires lists "fetched at runtime ... over HTTPS,
   size-capped, strictly parsed, last-known-good kept". A `Look` is only a command or a file;
   nothing says whether fetching is a look (`curl` allowance?), a plan step, or a new machine
   primitive, nor how the network is reached from a look.
2. **Where the downloaded list lives.** Settings are capped at 256 KiB (`LONGEST_SETTINGS`,
   `lifecycle.rs:49`) and `Seen` is never stored. "Last-known-good kept" has no home.
3. **Scheduled refresh.** The lifecycle is owner- or agent-initiated, with a 90 s Keep. Nothing
   covers an unattended plan (who keeps a nightly refresh?). The schedules job is planned.
4. **Large generated files.** `admit_command` refuses a write larger than the answer limit
   (`machine.rs:79-84`); the pending record keeps old content (CD-07); the plan page "shows a file
   whole" (`00-how-to-read.md:76`), so a 100 000-line list lands on the plan page. Not covered.
5. **Shared resources across jobs.** The dnsmasq way writes into the same folder and restarts the
   same profile as the address pool's `nm-shared` way, and needs the access-point restart that is
   private to `nm_shared.rs:194-200`. The doc has no rule for two jobs touching one program or
   folder, no shared restart helper, and allowances may overlap (`dnsmasq-shared.d/*.conf` lets one
   way overwrite the other's file).
6. **Reading another job.** "Never block the router's own needs (NTP, updates, list sources, the
   configured upstream)" needs other jobs' settings or seen state. There is no cross-job read.
7. **Way-only settings.** The external filter needs its address (maybe an API token). Section 6
   gives ways a `Seen` slot but says nothing for `Settings`; the code puts them in the job's
   settings (CD-01).
8. **Secrets for an API.** `Command` has no stdin, environment or secret-file argument, and
   section 10.2 says a way that can only pass a secret as an argument "cannot change it". No
   pattern is given (for example, a 0600 curl config file passed with `-K`).
9. **Switching ways.** Section 2 and the required `### Way` heading imply a choosable way; the doc
   never says switching is refused. With nothing running at first start, the job is stuck on the
   first available way.
10. **Nothing running at first start.** `adopt` with no way `in_use` gives default settings; the
    doc only describes adopting what runs.
11. **Impact.** Blocking names can cut devices off services (and the router off NTP). The doc's
    definition ("cut anyone off or open the router up") and its one low-impact example do not say
    which a blocklist step is.
12. **Validate before going live.** Section 11 gives `nft -c` for the firewall only. No general
    pattern for "check the generated config with the program's own checker (`dnsmasq --test`)
    first", nor where the scratch copy may be written under the allowances.
13. **Test answers that depend on settings.** The `adopted()` helper uses `Simulated`'s static
    `RECORDED` list. The closure pattern that injects custom answers (`nm_hotspot.rs:257-263`) is
    not in the doc.
14. **Server side.** The doc does not say that MCP, the API and the pages need no change for a new
    job (they do not); one sentence would save a newcomer a search.

## 7. Tests as specification

243 tests, all green. Names are sentences that describe behaviour
(`keep_pressed_after_the_deadline_undoes_instead`, `a_crash_before_keep_is_undone_at_the_next_start`,
`an_undeclared_question_is_never_asked`); no test is named after a function. Way tests go through
the interface: `Concept::probe/adopt/look/propose` with the simulated machine, exactly as the
server does, and assert exact commands, undo commands, impact and the absence of secrets. Core
rules (`Keeper`, `Changes`, `reach`) are tested with plain values. Some job tests call private
functions (`address_pool::check`, `parse_fixed`, `wireless_network::check_channel`) instead of
`Concept::propose`; acceptable as unit tests, but the interface is the test surface, so each rule
should also have one test through `propose`. Gaps: CD-11 (no handler, API or MCP-through-lifecycle
tests; untested agent rules; no non-default keep window; no pending-clear failure; no lifecycle
places check) and the record-size limit (CD-07).

## Deepening candidates

| ID | Rating | Before | After |
|---|---|---|---|
| D-1 | **Strong** | Each way's private state is a field in the job's `Seen` and `Settings`; the job imports its ways' types; a third way edits `mod.rs`. | `Way::check`/`plan` receive `&Answers`; way-only settings live in a per-way section handed only to that way. The job knows no way. A new way is one file and one line. (CD-01) |
| D-2 | **Strong** | Every job repeats three lines of parameter plumbing and one forgotten line silently accepts bad files. | `Job::tuning(&mut Settings)`; `Concept` adds the fields, applies changes and checks loaded files for every job, tested once in `concept.rs`. (CD-09) |
| D-3 | **Strong** | Function-to-file rows typed by hand in three files and again in a doc; they drift. | One `Place` list in one module, each row checked by a test that the `fn` is in that file (or marked "default in core"), and the doc generated from it or compared to it. The lifecycle view becomes trustworthy, which is the owner's stated bar. (CD-02) |
| D-4 | **Strong** | The keep window is a parameter but three sentences say 90. | The keeper carries its window into `UndoReason` and the plan page; one test with 120 s. (CD-03) |
| D-5 | Worth exploring | Agent rules in `mcp.rs` and two `Lifecycle` methods; the guard header claims them. | A pure `policy` module shaped like `Keeper`, a table test, two callers. Agents' powers can then be read in one screen. (CD-06) |
| D-6 | Worth exploring | Way switching refused; the Way field is decorative. | `Way::stop`/`Way::start` plans composed by `Concept` into a handover plan with undo; the seam becomes usable at run time and its depth is earned. (CD-05) |
| D-7 | Worth exploring | Home network facts (bridge, profile, access-point ports, restart repair) scattered over three jobs. | One shared reader and one `restart_home_network` step builder, later the body of the home-network job. (CD-10) |
| D-8 | Worth exploring | `Concept` lives in `wick-router` because it uses `serde_json`, so core's `concept.rs` documents a type it does not hold and `concept_screen` takes five loose arguments. | Move `Concept` into core (accept `serde_json`, or a small settings-codec trait); `concept_screen(&Concept, &Answers)`; core's `concept.rs` then contains what its header describes. |
| D-9 | Worth exploring | `nm_hotspot` keeps six parallel positional arrays plus an allowance in the same order. | One field table drives the allowance, the read-back, the comparison and the `modify` command. (CD-14) |
| D-10 | Speculative | A radar channel needs 60 s of listening; the owner then has 30 s of a 90 s window to rejoin and press Keep. | A step may declare a minimum keep time; the keeper's deadline is the larger of the window and the plan's minimum. |
| D-11 | Speculative | `Node<M>` generic and `Node::map` exist for a second message type that does not exist; `health.rs` has no caller. | Drop `M` until needed; mark `health.rs` "ahead of need" or move it into the health-checks job when it is built. (CD-16) |

## Fixes

Fixed on `dev/firmware` (not committed), 2026-11-30. `cargo test`: 321 pass; clippy clean.

(Status on 2026-12-01: committed in `8c3cfef`; places, tests and later changes are in "Status on 2026-12-01" at the end of this section.)

| ID | Status | Where | Tests |
|---|---|---|---|
| CD-01 | Fixed. `Way` has two associated types, `Own` (settings only this way has, stored under `"way_settings"`, left out when default) and `Facts` (what only it needs from the machine, made by `see`), plus optional `Way::fields`/`Way::take` for own settings on the form. `Concept` holds each way with its own state behind a private object-safe trait (`Kept`); `Concept::new(job).way(a).way(b).build()`. The wireless job's types hold nothing of a way (bridge, hostapd file, NM profile moved into the ways); the address pool's too (profile, fixed file, access points). The trait's "why" (point 1) and `docs/architecture.md` A14 say so. A second address-pool way (`dnsmasq`) was added as one file plus one `.way(...)`. | `core/src/job.rs:129`, `packages/router/src/concept.rs:188`, `:293`, `packages/router/src/jobs/wireless_network/hostapd.rs:74` | `a_ways_own_settings_are_kept_apart_from_the_jobs`, `a_way_without_own_settings_writes_no_way_section`, `the_board_runs_the_hostapd_way_and_it_is_adopted` (asserts `way_settings.bridge` and no `settings.bridge`), `without_networkmanager_this_way_is_adopted_with_its_range` |
| CD-02 | Fixed. One list, `PLACES` in `server/src/places.rs`, draws the `/lifecycle` page and `docs/lifecycle.md`. `Job::fields/take/check` and `Way::check/plan` lost their defaults, so per-job and per-way rows always point at real functions. `docs/lifecycle.md` says how it is kept true. | `server/src/places.rs:80`, `docs/lifecycle.md` | `every_function_named_is_in_its_file`, `the_lifecycle_doc_matches_the_code`, `every_stage_has_a_place` |
| CD-03 | Fixed. `UndoReason::NoKeepInTime { window_seconds }`, `Offer::Apply { keep_seconds }`, MCP instructions take the window; no "90 seconds" left in code text. | `core/src/keep.rs:112`, `core/src/screen.rs:70` | `the_undo_reason_says_the_keep_window_in_use_not_the_default`, `the_plan_page_says_the_keep_window_in_use`, `the_journal_and_the_plan_page_name_the_keep_window_in_use`, `the_instructions_name_the_keep_window_in_use` |
| CD-04 | Fixed. **job** = the idea and its folder (`packages/router/src/jobs/`, `core/src/job.rs`, `docs/writing-a-job.md`); **concept** = only the `Concept` holder. `Action { job }`, layouts key `"job"`, `/api/jobs`, MCP argument `job`, `job_screen`. One glossary row each. | `GLOSSARY.md`, renames above | (compiles; layouts parse: `built_in` tests) |
| CD-05 | Partly: the Way field's help and the guide (section 15, item 9) say switching is not written. Handover plans not built. | `packages/router/src/concept.rs` (`fields`) | `switching_ways_is_refused_until_handover_plans_exist` |
| CD-06 | Not fixed (agent rules still in `mcp.rs` per tool and `lifecycle.rs` per plan). The guard's header no longer claims them, and `Scope`'s order is documented. |
| CD-07 | Fixed. One record limit (`RECORD_ANSWERS` × answer limit) for writing and reading; a step that would exceed it fails before its command runs, and a step that never started runs no undo commands. | `packages/router/src/applier.rs:157`, `:210`, `:80` | `a_record_too_big_to_read_back_stops_the_apply_before_the_next_command` |
| CD-08 | Fixed. Keep writes the settings, then removes the record; if either fails, the change is undone, the old settings stay, the journal and the reply say why. `save` restores the job's settings if the file write fails. | `server/src/lifecycle.rs:512` | `keep_with_an_undo_record_that_cannot_be_removed_undoes_the_change_instead` |
| CD-09 | Not fixed (parameter plumbing per job). |
| CD-10 | Not fixed in code; the guide (section 15, item 5) says shared step builders belong in `programs/`. |
| CD-11 | Partly: lifecycle tests for every agent rule (scope, own plans, pause, advanced settings, undo), non-default keep window, failed Keep, panic, unreadable record; MCP header and scope tests. No `actix_web::test` handler tests yet. |
| CD-12 | Fixed: `Stage` = the six lifecycle stages (moved to `core/src/keep.rs:52`), `KeepState` = the keeper's state. |
| CD-13 | Partly: request/disconnect/keep-alive timeouts, longest login pause, overview lines are parameters; named constants for tick, default listen, token, plan id, echo, rate window, interface/label limits, SSID/passphrase, widths, lone channel, radar time, band edge, owner tables, stderr lines, wait step. Not done: password minimum, render caps in `html.rs`. |
| CD-14 | Partly: band edge named; channel arithmetic and the nmcli value arrays unchanged. |
| CD-15 | Fixed: glossary rows for look, answers, proposal, tuning, keeper, pending record, in flight, actor, notice, trade-off, stage, keep state, way settings, way facts, rated change; declaration names `About`/`WayAbout`, allowance names `reach`. |
| CD-16 | Not fixed. |
| CD-17 | Fixed: `proposal_screen` takes an `Offer` (apply, approve, off) and `lifecycle_screen` takes the parameters; the server no longer edits view trees by position. | `core/src/screen.rs:70` | `an_agents_waiting_plan_offers_the_owner_approve`, `the_lifecycle_shows_every_stage_where_a_plan_is_and_the_parameters` |
| CD-18 | Partly: address pool's free functions renamed (`check_settings`, `draw_page`); wireless unchanged. |
| CD-19 | Fixed: the fixed-in-range rule is reworded (dnsmasq never lends a reserved address to another device) in the guide and manual; the machine header says "an argument that does not fit its pattern"; the lifecycle example's look rounds are described correctly. |

**The blocklist dry run's 14 gaps**: all answered in `docs/writing-a-job.md` section 15 ("Questions the first writers hit, answered"), items 1-14, with supporting changes in sections 6 (checked types, way settings and facts), 7 (rated changes), 8 (version-gated looks, one family per question), 9 (required functions, one spelling, advanced fields), 10 (undo exactly what was seen; checker before going live) and 13 (closure boards, seeding the simulated board).

### Status on 2026-12-01

Added in the round-2 docs pass (DP-04 in `round2-docs-process.md`). The text and the table
above are left as they were. These fixes were committed in `8c3cfef`, so "not committed"
above no longer holds. Line numbers have moved since. Each row below gives the place again,
by function name as well, and says where round 2 changed the claim (the round-2 re-check is
in `round2-code.md`, "Round-1 re-check"). Every test named above still exists
(`git grep -n "fn <name>"`).

| ID | Now | Test that pins it now | Note |
|---|---|---|---|
| CD-01 | `core/src/job.rs:131` `Way::Own`; `packages/router/src/concept.rs:230` `Kept`, the struct that holds one way with its state, behind the private traits `Held` (`:188`) and `HeldWay` (`:205`); `concept.rs:385` `SettingsFile` (`way_settings` at `:389`); `packages/router/src/jobs/wireless_network/hostapd.rs:143` `Own` | as listed | Lines moved. The text above calls `Kept` a trait; it is the struct, and the traits are `Held` and `HeldWay`. Round 2 also lets a way have numbers of its own (A30, `Way::PARAMETERS`). |
| CD-02 | `server/src/places.rs:84` `PLACES` | as listed | Line moved only. The prose of `docs/lifecycle.md` outside its two markers is not checked by these tests (round 2 CD-09). |
| CD-03 | `core/src/keep.rs:112` (unchanged); `core/src/screen.rs:78` `Offer` | as listed | `screen.rs` line moved only. |
| CD-05 | `packages/router/src/concept.rs:397` `NO_SWITCH`, `:353` `Standing`, `:446` `check_standing` | `switching_ways_is_refused_until_handover_plans_exist` | The Way field is gone (A31; round 2 CD-05, UI-09; `151a3e8`, `940531f`). The form offers no way choice; a typed `way` naming another way is refused; a settings file naming another way is refused when loaded, or named on the page at start with nothing planned. Handover plans are still not built (O6). |
| CD-07 | `packages/router/src/applier.rs:159` `RECORD_ANSWERS`, `:201` `save` (the refusal at `:212`), `:75` `DoneStep` | as listed | Lines moved only. |
| CD-08 | `server/src/lifecycle.rs:916` `Lifecycle::finish_keep` | as listed | Line moved only. |
| CD-10 | `packages/router/src/programs/nmcli.rs:174` `bring_up_bridge`; the home-network job, `packages/router/src/jobs/home_network/` | - | No longer "not fixed in code": round 2 rates it partly fixed. The home-network job exists and the bridge's restart step lives once. `"wick-lan"` and `"br-wick"` are still spelled in several jobs (round 2 CD-06; open in `round2-integration.md`, section 7). |
| CD-11 | `server/src/handler_tests.rs` (`actix_web::test`, added in `e2feb2c`) | for example `every_form_that_changes_something_is_refused_without_its_csrf_token`, `the_web_servers_thread_never_waits_for_the_lifecycle` | "No `actix_web::test` handler tests yet" no longer holds. |
| CD-16 | `core/src/health.rs` (used by `packages/router/src/jobs/health_checks/` and `server/src/health.rs`) | - | Round 2 rates it partly fixed: the health rule has callers. `Node<M>` is still generic and `admit_look` (`packages/router/src/machine.rs:94`) is still a pass-through. |
| CD-17 | `core/src/screen.rs:78` `Offer` | as listed | Line moved only. |
| CD-18 | - | - | Round 2 rates it regressed in breadth: 15 job `mod.rs` files now have a free `fn page`, `fn check` or `fn fields` beside the trait method. |

Every other row was checked and still points at its code (CD-12, `core/src/keep.rs:52`) or
names no line.

A commit that deletes a test named in a Fixes table updates that table.
