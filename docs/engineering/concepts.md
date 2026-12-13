# Every concept present

An index of everything wick-router has: the words of its design, the types in its code, the
parts of the server, every number that tunes it, and every job with its ways and every option
on its page. Each row says what the thing is in plain words, its expert name or type, and
where it lives, so you can go from a word on a page to the line of code, and back.

**How this page is kept true.** Sections 7 and 8 are not typed by hand: they are made from
the code by `packages/router/tests/every_concept_is_explained.rs` (the jobs, ways and options
from `registry::built`, each way loaded in turn so every way's own options are listed, not only
the way in use; the shared parameters read from every `Parameter { ... }` declared outside the
jobs). The test `the_concepts_index_matches_the_code` fails when the code and these sections
part ways, and prints what to paste; or run
`WICK_WRITE_DOCS=1 cargo test -p wick-router --test every_concept_is_explained` and review the
diff. The test `every_job_way_and_option_is_explained` fails when a job has no manual chapter,
a way has no heading in it, an option has no `### <label>` heading, or a heading does not give
the option's default (and, for a number, its unit and range), or does not say that the first
start sets another value. In section 8, **Default** is the value in a fresh settings file, the
same on every machine; **First start (recorded board)** is what wickd's first start adopts on
the recorded board (`docs/manual/00-how-to-read.md` says both once). The coverage line below
is made from the code too.

<!-- coverage: made by coverage_part() in packages/router/tests/every_concept_is_explained.rs; a test checks this part -->
**Coverage, made from the code:** 29 jobs, 41 ways, 318 options on the job pages (123 of them
numbers; 34 belong to a way, not to the job), 48 shared parameters. Every one has a row
here with the code's own explanation; every job has its chapter, every way a heading, every
option a heading with its default and, for a number, its unit and range.
<!-- end of the coverage -->

Words in **bold** are in [`GLOSSARY.md`](../../GLOSSARY.md). For how these parts work
together, read [working.md](working.md); for who owns each value, [ownership.md](ownership.md).

Contents:

1. [The design in eight words](#1-the-design-in-eight-words)
2. [Core types (`wick-core`)](#2-core-types-wick-core)
3. [The router package (`wick-router`)](#3-the-router-package-wick-router)
4. [The server (`wickd`)](#4-the-server-wickd)
5. [Metrics](#5-metrics)
6. [Pages as data, and the theme](#6-pages-as-data-and-the-theme)
7. [Shared parameters](#7-shared-parameters)
8. [Every job, its ways and its options](#8-every-job-its-ways-and-its-options)

## 1. The design in eight words

| Word | Plain meaning | In the code |
|---|---|---|
| **job** | one issue the router solves for people (hand out addresses, keep strangers out) | `wick_core::Job`, one folder per job in `packages/router/src/jobs/` |
| **way** | one program that can do a job, and how to drive it | `wick_core::Way<J>`, one file per way |
| **concept** | the server's holder for one job: the job, its ways, its settings, its last look | `wick_router::Concept` |
| **declaration** | what a job or way says about itself, as data: what it reads and changes, each change's impact, what it needs | `About`, `WayAbout`, `Allow`, `Change`, `Need` |
| **lifecycle** | look, choose, check, plan, apply, keep (or undo): the same for every job | `wick_core::Stage`, `server/src/lifecycle.rs` |
| **parameter** | a named number that tunes behaviour, with a unit, a default and a range | `wick_core::Parameter`, `Tuning` |
| **impact** | how much harm a step could do if it were wrong: low or high | `wick_core::Impact`, rated from the declaration |
| **machine** | the seam between jobs and the real computer: Linux, or the simulated board | `wick_router::machine::Machine` |

## 2. Core types (`wick-core`)

`core/` depends on serde alone and does no input or output: no file, no program, no clock.
Every value here is passed in by the caller and returned by value or by borrow.

### Jobs and ways

| Type | Plain meaning | Expert note | File |
|---|---|---|---|
| `Job` | what a job writer implements: settings, form, checks, page, metrics | trait; `Settings` and `Seen` are its own types (`Send + Sync + 'static`) | `core/src/job.rs` |
| `Way<J>` | what a way writer implements for one job: looks, plan, own settings and facts | trait; `Own`, `Facts`, `PARAMETERS`, `HANDOVER`, `stop`, `start` | `core/src/job.rs` |
| `About` | a job's declaration: id, title, expert term, summary, parameters, guide, source file, what it asks of wickd | `Copy`, all `&'static`; a `const` in the job's `mod.rs` | `core/src/job.rs` |
| `WayAbout` | a way's declaration: id, title, trade-off, reads, changes, needs, source | `Copy`; core checks every look and command against it | `core/src/job.rs` |
| `FromWickd` | what a job asks of the server beyond the lifecycle | `at_restart: AtRestart`, `card: Option<WickdCard>`, `after_keep: AfterKeep`, `needs_guard` | `core/src/job.rs` |
| `AtRestart` | what a restart does to the job's work, so what boot puts back | `Kept`, `Guard { table_file, first_guard_file, first_guard }`, `FirewallTable { table_file }`, `PlannedAgain { why, watched }` | `core/src/job.rs` |
| `WickdCard` | a card of facts only wickd knows, drawn on the job's page | `Logins`, `JournalChain`, `TimetableApprovals`, `BackupFiles`, `NewTunnelEnd` | `core/src/job.rs` |
| `AfterKeep` | what wickd does once a plan is kept | `SaveSettings`, `StoreTimetableApprovals` | `core/src/job.rs` |
| `WayStatus` | a way as the page shows it: missing needs, active, hands over, offered | made by `Concept::ways` | `core/src/job.rs` |
| `LOOK_ROUNDS` | how many times a way may ask for more after seeing answers | 3 | `core/src/job.rs` |

### Looking

| Type | Plain meaning | Expert note | File |
|---|---|---|---|
| `Look` | one read-only question for the machine | `Command { program, args }`, `File { path }`, `Probe(Probe)`; `Ord`, so it keys a map | `core/src/job.rs` |
| `Probe`, `ProbeKind` | a small network test the machine does itself, with a time limit | `Tcp`, `Http`, `Dns`; `Probe::well_formed` refuses a target that could become a second header or question | `core/src/job.rs` |
| `Answer` | what the machine said to one look | `Text(String)`, `NoSuchFile`, `Failed(why)`; `Debug` shows only the size (answers may hold secrets) | `core/src/job.rs` |
| `Answers` | every answer of one look, by question | `BTreeMap<Look, Answer>`; `text` borrows into it | `core/src/job.rs` |

### Choosing, checking, planning

| Type | Plain meaning | Expert note | File |
|---|---|---|---|
| `Field` | one line of a settings form | key, label, expert note, help, kind, level, value, default, columns | `core/src/field.rs` |
| `FieldKind` | what may be typed | `Text`, `Secret`, `Number { min, max, unit }`, `Choice`, `Toggle`, `Lines` | `core/src/field.rs` |
| `Level` | where a field sits | `Basic`, `Advanced` (a change to an advanced field is high impact) | `core/src/field.rs` |
| `Choice` | one option of a choice field | value and label | `core/src/field.rs` |
| `LONGEST_LIST_LINE` | the longest one line of a list may be; every value is bounded by its own field | 4,096 bytes | `core/src/field.rs` |
| `Changes` | the typed values, each checked against its field | `Changes::check`; `Debug` shows only the keys | `core/src/job.rs` |
| `Parameter` | a named number that tunes behaviour | key, label, help, unit, default, min, max; `const` | `core/src/parameter.rs` |
| `Tuning` | the values chosen for parameters; only those that differ from the default are stored | `BTreeMap<String, i64>`, `serde(transparent)` | `core/src/parameter.rs` |
| `Problem` | a plain sentence why settings cannot be applied, tied to a setting when it has one | `Problem::about`, `Problem::general` | `core/src/plan.rs` |
| `Proposal` | the reply to changes: problems, or a plan with the settings it leads to and its way | a proposal with problems has no plan and no settings, by construction | `core/src/job.rs` |
| `Plan` | the ordered steps that would make the machine match the settings | `Plan::impact` is its riskiest step's | `core/src/plan.rs` |
| `Step` | one sentence, its commands, its undo commands, a notice, its impact, and (in a handover) the way it runs as | `Step::new(...).run(...).undo(...).notice(...)` | `core/src/plan.rs` |
| `Command` | a program with its argument list, or write a file, or remove a file; never a shell line | `Run`, `WriteFile`, `RemoveFile`; secrets marked with `hiding`, shown `(hidden)` | `core/src/plan.rs` |
| `Impact` | how much harm a step could do | `Low`, `High`; `Ord`, so the highest wins | `core/src/plan.rs` |

### What a way may touch (`reach`)

| Type | Plain meaning | Expert note | File |
|---|---|---|---|
| `Allow` | one allowance: a program with the shape of its arguments, a file path, or a probe kind | `*` one name, `?` one value, `…` any further values | `core/src/reach.rs` |
| `Change` | an allowance a plan may use, with its impact and what it does to people | `Change::high`, `Change::low` | `core/src/reach.rs` |
| `Need`, `Thing` | something a way needs installed, and how to install it | `Thing::Program`, `Thing::File`; probed once at start | `core/src/reach.rs` |
| `reach::check_look`, `reach::check_command` | is this question or command declared? | the machine checks again | `core/src/reach.rs` |
| `reach::impact_of`, `reach::refused_commands` | a command's impact; the commands a plan may not run | undeclared, or a secret on a command line | `core/src/reach.rs` |

### Keep or undo

| Type | Plain meaning | Expert note | File |
|---|---|---|---|
| `Stage` | one of the six stages | `Look`, `Choose`, `Check`, `Plan`, `Apply`, `Keep`; `Stage::ALL` | `core/src/keep.rs` |
| `Keeper` | the apply, keep and undo rules with the keep window's deadline | a state machine; `Keeper::handle(Event) -> Result<Order, String>` | `core/src/keep.rs` |
| `KeepState` | where the change in flight stands | `Quiet`, `Applying`, `Waiting { deadline }`, `Undoing` | `core/src/keep.rs` |
| `Event`, `Order` | what happened; what the caller must do next | `Apply`, `Applied`, `ApplyFailed`, `Keep`, `Undo`, `Tick`, `Undone`; `RunSteps`, `SaveSettings`, `UndoSteps`, `Nothing` | `core/src/keep.rs` |
| `UndoReason` | why a change is undone | `Asked { who }`, `NoKeepInTime { window_seconds }` | `core/src/keep.rs` |
| `KEEP_WINDOW` | the time to press Keep | parameter `keep_window_seconds`, 90 s | `core/src/keep.rs` |

### Health

| Type | Plain meaning | Expert note | File |
|---|---|---|---|
| `UpDownRule` | how many failures in a row mean "down", successes "up" | `down_after`, `up_after` | `core/src/health.rs` |
| `Health`, `Verdict` | a running tally and its verdict | `Unknown`, `Up`, `Down` | `core/src/health.rs` |

## 3. The router package (`wick-router`)

| Part | Plain meaning | Expert note | File |
|---|---|---|---|
| `Concept` | the server's holder for one job: the job, its ways, its settings, its last look; the only door into a job | `Box<dyn Held>`; built with `Concept::new(job).way(a).way(b).build()` | `packages/router/src/concept.rs` |
| `Holding<J>`, `Kept<J, W>` | the job and each way behind the concept | private; `Held` and `HeldWay<J>` trait objects | `packages/router/src/concept.rs` |
| settings file | `<job id>.json`: `{"way": ..., "settings": {...}, "way_settings": {...}}` | `SettingsFile`, `deny_unknown_fields`, owner-only | `packages/router/src/concept.rs` |
| handover | moving a job to another way in one plan: the old way's stop, the new way's start | `Way::HANDOVER`, `Proposal::handover` | `packages/router/src/concept.rs` |
| registry | the closed list of jobs | `registry::built`, `registry::find_way`, `registry::PLANNED` (empty: every job is built) | `packages/router/src/registry.rs` |
| `Machine` | the seam to the real computer: look, run, has, is private | trait, `Send + Sync`; `machine::admit_look`, `machine::admit_command` check the declaration again | `packages/router/src/machine.rs` |
| `Linux` | the real machine: programs as argument lists, never a shell; through the root helper when one is set | `Powers::Own`, `Powers::Helper(socket)`; `HelperRequest`, `HelperAsk`, `HelperAnswer` | `packages/router/src/linux.rs` |
| `Simulated` | the board recorded: answers from fixtures, records commands | `Simulated::showcase`; left out of the board's build | `packages/router/src/simulated.rs` |
| fixtures | real outputs recorded on the board, private values replaced | `packages/router/fixtures/board/` | `packages/router/fixtures/` |
| applier | runs a plan's steps, keeps a copy of each file, writes the undo record first, undoes newest first | `applier::apply`, `applier::undo`, `applier::recover`; `Applied`, `Failure`, `UndoReport`, `Recovery` | `packages/router/src/applier.rs` |
| pending record | how to undo the change in flight, on disk before each command | `Pending`, `pending-apply.json`, `RECORD_ANSWERS` | `packages/router/src/applier.rs` |
| journal | one line per event, hash-chained, rotated at its size | `Journal`, `Chain`, `Verified`, `journal::verify` | `packages/router/src/journal.rs` |
| own files | settings files written owner-only, read with a size limit | `files::write_private`, `files::read_own` | `packages/router/src/files.rs` |
| no links | files read and written only through links root made, in folders only root can change | `no_links::read_without_links`, `no_links::write_without_links` | `packages/router/src/no_links.rs` |
| programs | one reader (and writer) per program a job uses, shared by every job that reads it | `packages/router/src/programs/*.rs` (`nft`, `nmcli`, `ip`, `iw`, `dnsmasq`, `systemctl`, ...) | `packages/router/src/programs/` |
| network facts | addresses, prefixes, interfaces read the same way by every job | `net.rs` | `packages/router/src/net.rs` |
| firewall | what every firewall job shares: wick's tables, the mark mask jobs may use | `firewall::WICK_MARK_MASK`, `firewall::guards_inbound` | `packages/router/src/firewall.rs` |
| address plan | which home addresses each network uses | `address_plan.rs` | `packages/router/src/address_plan.rs` |
| layouts | menus that arrange pages (tabs like DD-WRT, a side menu like OpenWrt's LuCI, a simple one); change no behaviour | `Layout`; `packages/router/layouts/tabs.json`, `sidebar.json`, `simple.json` | `packages/router/src/layout.rs` |
| probes | the machine's own small tests (TCP, HTTP, DNS) | `probe.rs` | `packages/router/src/probe.rs` |
| clock | wall-clock text for files and journal lines | `clock.rs`, `journal::utc_timestamp` | `packages/router/src/clock.rs` |

## 4. The server (`wickd`)

| Part | Plain meaning | Expert note | File |
|---|---|---|---|
| `main` | starts everything: reads the settings, starts the lifecycle, builds `Wick`, opens the listeners, starts the ticks | `serve_forever`, `apply_kept_once`, `tick_forever`, `adopt_in_background`, `app` | `server/src/main.rs` |
| `Wick` | everything a handler can reach: each part of wickd that keeps something between requests, under its own lock; it names no door (ARCH-13) | `web::Data<Wick>` (an `Arc`); `Wick::look_first`, `Wick::run_auto_check`, `wick::note_off`, `look_before_job_pages` | `server/src/wick.rs` |
| what parts keep | the wrong passwords of a minute, the live graphs' readings | `WrongPasswords`, `Readings` | `server/src/wick/logins.rs`, `server/src/wick/speeds.rs` |
| the state in memory | the one list of wickd's parts that keep tables in memory, each counting its own (ST-4): plans, endings, the answers kept, logins, answer times, the monitor's histories, the auto check's reports, the graphs' readings, wrong passwords | `state::memory`; each part's table beside it (`said::tables`, `Guard::sessions_state`, `Steady::answer_times_state`, `health::histories_state`) | `server/src/state.rs` |
| the state on disk | the one list of wick's files as tables, each counted by the module that writes it from the file's size, never its text (ST-5): the journal and its key, the undo record, wickd.json, the certificate and key, the standing approvals, each job's settings file, every file a way declares it writes | `disk::disk`, `SETTINGS_FILES`, `WRITTEN_FILES`; beside their owners `Journal::state`, `Pending::state`, `config::settings_state`, `tls::state`, `schedule::approvals_state` | `server/src/state/disk.rs` |
| the state on the machine | the machine tables of `programs::TABLES` for the state view: the list's sizes and ages from what the machine said lately (no question), one table's rows read by asking its one question as an active way that declared it (the devices on the Wi-Fi: one an access point), and the ways that read and change each | `machine::counts`, `machine::read`, `machine::touched_by`, `ASKER` | `server/src/state/machine.rs` |
| state page | `/state` lists every table wick keeps or reads (memory, disk, machine) with its cap and steps; `/state/{table}` one table's columns, who reads and changes it, how it was read and its rows, at most `state_rows_shown` (ST-6) | `page::list_screen`, `page::table_screen`, `page::counts`, `page::one`, `page::by_stage` (each stage's tables on `/lifecycle`); `docs/state.md` is made from the same declarations (`state/doc_tests.rs`) | `server/src/state/page.rs` |
| command line | `wickd`, `wickd` `password`, `token`, `helper`, `apply-kept`, `check`, `install`, `uninstall`, `reset`, `version`, `wake`, `usage-snapshot`, `verify-release` (checks a release's signature before an install, `release.rs`), `owner-check-release` (the owner's check against a key file, never a trust decision); and the commands a job adds (`registry::JOB_COMMANDS`): `blocklist-summary`, `blocklist-build` | `cli::parse`, `Command`, `Serve`, `MachineKind` | `server/src/cli.rs` |
| `wickd.json` | the server's own settings: mode, tokens' hashes, listen addresses, parameters | `Config`, `Mode` (`Observe`, `Apply`), `Scope` (`Read`, `Plan`, `Apply`), `Autonomy`, `TokenEntry` | `server/src/config.rs` |
| guard | the rules every connection and request is judged by: who may connect, connection slots, Host, Origin, CSRF, login, token, rate limits | `Guard`, `Peers`, `Slots`, `Slot`, `Visitor`, `Token`, `Limits`, `Refusal` | `server/src/guard.rs` |
| gate | the middleware that runs the guard on every request, reads the body in time, and hardens every answer | `gate::gate`, `IMPORT_MOST`, `BodyRead` | `server/src/gate.rs` |
| refusals | every refusal in its asker's shape: a page, `{"error"}`, or JSON-RPC (A174) | `refused::answer`, `Asker`, `refused::plain_for`, `refused::bare_message` | `server/src/refused.rs` |
| static files' version | the version in the stylesheet's and the scripts' addresses, kept at start | `assets::asset_url`, `assets::keep_version` | `server/src/assets.rs` |
| TLS | HTTPS on every listener but loopback; the owner's certificate or a self-signed one kept | `tls::given`, `tls::served`; rustls with graviola | `server/src/tls.rs` |
| TLS cryptography, chosen at start | the rustls provider, the certificate key and SHA-256: graviola on arm64 and x86-64 when the processor has the instructions it needs, else RustCrypto's pure Rust (also all of MIPS); TLS is the same on both | `provider`, `KeyPair::generate`, `sha256` | `server/src/tls/crypto.rs`, `server/src/tls/graviola.rs`, `server/src/tls/rustcrypto.rs` |
| listen rule | where wickd may answer: loopback, a private address on a home interface, Tailscale; never an uplink | `listen::read`, `listen::peers`, `listen::why_allowed` | `server/src/listen.rs` |
| lifecycle | the one object every page and tool goes through; one change at a time | `Lifecycle`, `Actor` (`Owner`, `Agent`, `Clock`, `Boot`), `TokenName`, `Rules`, `Planned`, `Outcome` | `server/src/lifecycle.rs` |
| what the machine said | one answer per question, with when it was read and which jobs asked, counted under a cap, forgotten after a change; a page takes an answer younger than `look_cache_seconds`, a plan only what it read itself (P-24); the last survey kept for pages; a look made without the lifecycle | `Said`, `Fresh`, `Asking`, `ANSWERS_KEPT_MOST`, `SURVEY_KEPT`, `LookOrder`, `Looked` | `server/src/lifecycle/said.rs` |
| what changes, secrets hidden | the form a plan leads to, one row per secret it changes with the value hidden, every secret value of a job's settings files, and the row that says why a line shows "(hidden)" | `hidden::secrets_changed`, `hidden::secret_values`, `hidden::fields_after`, `HIDDEN_WHY` | `server/src/lifecycle/hidden.rs` |
| standing approvals | what wickd may run by itself because the owner approved it in advance (a timetable's lines): worked out when the job's plan is made, kept on Keep, checked at run time; the runner hands in how its settings say the orders (ARCH-12) | `Standing`, `Approval`, `Shape`, `Line`, `LinesOf`, `standing::fits` | `server/src/lifecycle/standing.rs` |
| how a change ended | the last undo and its cause, and how each plan ended: values kept in memory, never journal sentences read back (A169) | `Ended`, `LastUndo`, `UndoCause`, `endings::by_itself` | `server/src/lifecycle/endings.rs` |
| places | where each stage happens in the code, for `/lifecycle` and `docs/lifecycle.md` | `PLACES`, `Spot`, `Part`, `places::markdown` | `server/src/places.rs` |
| pages | the HTML routes: overview, job pages, plans, guide, lifecycle, old menus, login | `pages::routes`, `pages::job_page`, `pages::propose`, `pages::act` | `server/src/pages.rs` |
| password again | "Is it you?" before a high-impact Apply or approval, by GET after the POST (UI-38), with the change's own reasons (A199) | `confirm::confirm`, `confirm::to_confirm` | `server/src/pages/confirm.rs` |
| status page's shape | four tiles under the title, what waits and how the network has been open, every other card a shut fold (UX-35) | `status::status_tiles`, `status::status_tree` | `server/src/pages/status.rs` |
| HTML renderer | draws a `Node` tree as HTML, every value escaped | `html::node`, `html::draw` | `server/src/html.rs` |
| escaping | every value written into a page goes through it; below both the renderer and the skins (ARCH-13) | `escape::escape` | `server/src/escape.rs` |
| page frame | the head, skip link, top bar and its tools, the layout's menu, the banners, the keep countdown's script, the Dashboard's side nav of pills (ARCH-10) | `frame::page`, `frame::bare_page_start`, `frame::side_nav` | `server/src/html/frame.rs` |
| Dashboard icons | the Dashboard's one hand-drawn line icon set: 24 px grid, round caps, the text's own colour, inline SVG hidden from screen readers | `icons::Icon`, `Icon::svg` | `server/src/html/icons.rs` |
| guide Markdown | a small Markdown subset drawn safely for the guide and the chapters (ARCH-10) | `markdown::markdown` | `server/src/html/markdown.rs` |
| book diagrams | a chapter's ```svg block drawn only when every element and attribute is on an allowlist, colours from token classes (Learn add-on only) | `svg::safe_svg` | `server/src/html/svg.rs` |
| rows editor | a list drawn as rows: an input per word (a choice for a column of fixed words), a remove box per row, blank rows to add; marks the cells a problem names (UI-16) | `rows::draw`, `rows::cells_named` | `server/src/html/rows.rs` |
| stylesheet | the stylesheet wickd serves: the theme tokens, the skins' plain base kept to skinned pages, wick's own look kept to the rest (`.wick`), minified, built once at start | `stylesheet`, `scoped`, `minify` | `server/src/html/stylesheet.rs` |
| text renderer | draws a `Node` tree as text for agents, values cleaned | `text::render`, `text::clean` | `server/src/text.rs` |
| JSON API | read-only: the jobs and one job | `/api/jobs`, `/api/jobs/{id}` | `server/src/api.rs` |
| MCP | the agent's endpoint: seven tools through the same lifecycle (GLOSSARY, **MCP**) | `mcp::endpoint`, `mcp::call`, `mcp::tools`; protocol revision 2026-07-28 (and 2025-11-25) | `server/src/mcp.rs` |
| backups as files | download a kept backup, upload one to restore | `/backups`, `backups::download`, `backups::upload` | `server/src/backups.rs` |
| a new tunnel end | a new tunnel end's config and QR code, shown once after the password | `/tunnel/new-end` | `server/src/new_end.rs` |
| the owner's forms | password, agent tokens, signing out everywhere | `/admin/password`, `/admin/token`, `/admin/revoke` | `server/src/account.rs` |
| add-ons | which UIs this build has (Cargo features: learn, developer, household, skins, ddwrt-import, mcp; `docs/addons.md`); each registers its own routes | (each add-on's own) | `server/src/addons.rs` |
| schedules runner | runs a due timetable line the owner approved, as the clock | `schedule::tick`, `schedule::lines`, `Runner` | `server/src/schedule.rs` |
| health tick | asks the armed health checks' probes when due, counts them, writes the results file | `health::health_forever`, `health::round`, `Monitor` | `server/src/health.rs` |
| live graphs | the speed page, read only while someone watches | `/graphs`, `graphs::rate` | `server/src/graphs.rs` |
| live page | the Dashboard view read in two seconds: the verdict line, internet, devices now, the router, blocked names and health checks, what waits; JSON for its script; the shell's stylesheet and the tab icon | `/live`, `/api/live`, `/live.js`, `/dash.css` (the shell's stylesheet), `/favicon.svg`, `live::gather` | `server/src/live.rs` |
| verdict | the Dashboard's one line (internet OK, slow or down; ad block; who is online) and its recent problems, from the same monitor list the Status page draws | `verdict::verdict`, `verdict::incidents` | `server/src/verdict.rs` |
| roles | a login's role (admin, developer, household) and the four views: which view an address belongs to, which role may see it, deny by default | `roles::view_of`, `roles::may`, `View::allows` | `server/src/roles.rs` |
| views | the one nav's own pages (Control, Home, Developer; Dashboard is `live`, Learn is `pages`), the Learn nav, the owner's mode switch, and the door that answers 403 to a role a view is not open to | `/control`, `/household`, `/dev`, `/admin` (to `/control`), `/admin/apply-mode`, `/admin/observe-mode`, `views::door`, `views::home_screen`, `views::control_screen` | `server/src/views.rs` |
| pacing a connection's reads | each accepted connection is read through a pacer: a step of 4 KiB while it waits for a request, a body's length while the guard reads it, nothing while a request is answered or its answer not yet taken, so pipelined requests are not read ahead (RUN-21) | `Paced`, `Pace`, `READ_STEP`, `reading::stream_of` | `server/src/reading.rs` |
| steady answers | the outermost layer around every request: refuses too big a head, cuts a late answer (503), turns a panic into a 500, times each answer by kind; `/api/wickd` gives those times (A147) | `steady::steady`, `Steady`, `steady::watch_worker`, `steady::on_connect`, `steady::watch_panics` | `server/src/steady.rs` |
| auto check | runs the fixed list of read-only checks for the owner, an agent or the health tick; keeps the newest reports | `Wick::run_auto_check`, `auto_check::Reports` | `server/src/auto_check.rs` |
| monitor | the Status page's cards of how the network has been, and the owner's "run the auto check" button | `monitor::status_cards`, `/admin/auto-check` | `server/src/monitor.rs` |
| pictures | a history with its p50, p95 and p99, and a timeline of drops, drawn as SVG with no JavaScript, put on a page after it is drawn | `pictures::history_svg`, `pictures::timeline_svg`, `pictures::on_the_page` | `server/src/pictures.rs` |
| concepts page | every job on one page, with its ways, options and numbers | `concepts::concepts_screen`, `/concepts` | `server/src/concepts.rs` |
| the book | Learn's textbook (`docs/learn/book/`): parts, chapters, sections with each job's live numbers, try-it steps and quizzes; the glossary; the course; `lesson_for` and `panel_for` map a job to its lesson and its panel | `book::chapter_screen`, `book::lesson_for`, `book::panel_for`, `/learn/{chapter}` | `server/src/book.rs` |
| skins | the old products' looks drawn over the same pages (A145) | `look::Skin`, `look::stylesheet`, `/skins/{name}` | `server/src/look.rs` |
| DD-WRT import | a DD-WRT router's settings made into one plan per job; nothing applied here (A146) | `dropin::import`, `dropin::for_agent`, `/import/dd-wrt` | `server/src/dropin.rs` |
| install | `wickd install`: the README's dozen commands as one plan, taken with `--apply` (F-55) | `install::plan`, `install::run`, `install::look` | `server/src/install.rs` |
| uninstall | `wickd uninstall`: install backwards, as one plan taken with `--apply`; keeps wick's stores unless `--erase` and a typed word (F-87) | `uninstall::plan`, `uninstall::main` | `server/src/install/uninstall.rs` |
| links at install's places | a link where install puts a file: a mask (`systemctl mask`) is the owner's word and is left as it is, with its unit held; any other link is said to differ and the text it points at is kept as `.wick-old` (SEC-18) | `links::unit_step`, `links::link_at` | `server/src/install/links.rs` |
| load generator (tests only) | many clients, and slow ones, against wickd's own web server | `load::hammer`, `load::trickle` | `server/src/load.rs` |
| structure test (tests only) | "no spaghetti" as numbers the gate holds (F-85) | `LONGEST_FUNCTION`, `LONGEST_FILE`, `DEEPEST_NESTING` | `server/src/structure.rs` |
| boot runs | `wickd apply-kept`: the guard and firewall tables before the network, the rest after | `boot::apply_kept`, `boot::Stage`, `boot::guard_on_machine`, `boot::put_back_watched` | `server/src/boot.rs` |
| root helper | the small root service that runs what a way declared, faces no network | `helper::serve`, `helper::answer`, `helper::known_ways` | `server/src/helper.rs` |
| what the helper refuses | the content checks: no file or command that would give away root | `helper_content::content_problem`, `helper_content::command_problem` | `server/src/helper_content.rs` |
| how the helper touches files | never through a link someone else made | `RootFiles` | `server/src/helper_files.rs` |
| reset | erases wick's own stores after the owner types the word | `reset::erase` | `server/src/reset.rs` |
| secrets | random bytes, tokens, Argon2id hashes, the journal's key and chain | `secrets::token`, `secrets::hash`, `secrets::verify`, `secrets::journal_key`, `secrets::keyed_chain` | `server/src/secrets.rs` |

**The MCP tools.** A token's scope lets it call its own tools and those of the scopes
below it (`mcp::scope_needed`). So a `read` token may also run the auto check, which
sends a ping and a name lookup: `read` means "changes nothing", not "sends nothing".

| Tool | Scope needed | Does | Lifecycle call |
|---|---|---|---|
| `look` | read | lists the jobs, or one job's page as text, its form keys, its ways and what was read | `Wick::look_first`, `Lifecycle::look` |
| `check` | read | runs the auto check once: read-only tests, one ping to the next router and one name lookup; journaled; one run at a time | `Wick::run_auto_check` |
| `propose` | plan | the same checks and plan as a person; the reply lists each step's impact and commands | `Lifecycle::propose` |
| `import_dd_wrt` | plan | reads DD-WRT's `nvram show` text and makes one plan per job, as if `propose` were called for each; nothing runs | `dropin::for_agent` |
| `apply` | apply | runs a low-impact plan the same token proposed; a high-impact one waits for the owner | `Lifecycle::apply` |
| `keep` | apply | keeps a low-impact change the same token applied | `Lifecycle::keep` |
| `undo` | apply | undoes a change the same token applied | `Lifecycle::undo` |

**The routes.** `/` overview: what waits, the journal (the Control view); `/control` every setting and action by area, `/admin` sends there, `/household` the Home view, `/dev` the Developer console (`views.rs`); `/c/{job}` a job (GET draws, POST proposes); `/plans/{plan}`
and `/plans/{plan}/apply`, `/plans/{plan}/confirm` (the password again, by GET), `/plans/{plan}/approve`, `/plans/{plan}/decline`; `/keep`,
`/undo`; `/old/{layout}` and `/old/{layout}/{number}` an old product's menu and its pages;
`/learn` the Learn view (`/guide` sends there) and `/guide/{page}` the manual; `/learn/{chapter}` a chapter of the book, `/learn/glossary` its glossary (`/guide/glossary` sends there), `/learn/course` and `/learn/course/{lesson}` the course (`/guide/course` sends there), `/learn/about/{concept}` on to the section that teaches a job (`book.rs`); `/concepts` every job on one page; `/lifecycle` the
stages; `/state` and `/state/{table}` the state view; `/graphs`; `/live`, its numbers `/api/live` its script `/live.js` and the shell's stylesheet `/dash.css`; `/favicon.svg` the tab's icon; `/backups` and `/backups/{name}`; `/import/dd-wrt` the DD-WRT import;
`/tunnel/new-end` a new tunnel end; `/admin/password`, `/admin/token`, `/admin/revoke`,
`/admin/sign-out-everywhere`, `/admin/auto-check`, `/admin/appearance` (Control's Appearance form), `/admin/apply-mode` and `/admin/observe-mode`; `/api/jobs`, `/api/jobs/{id}` and
`/api/wickd` (the web server's own answer times); `/api/state` and `/api/state/{table}` the
state view as JSON (an owner's session sees the page's, a token an agent's); `/mcp`; `/login`, `/logout`, `/prefs`,
`/style.css`, `/skins/{name}` (a skin's stylesheet), `/keep.js`.

## 5. Metrics

A **metric** is one number a job measures now: devices joined, bytes sent, names turned away,
a radio's noise. Each is named twice (plain words, and the expert term) and carries its unit.

| Type | Plain meaning | Expert note | File |
|---|---|---|---|
| `Metric` | one number a job measures now | `id` (stable key), `plain`, `term`, `reading` | `core/src/metric.rs` |
| `Reading` | the value with its unit; whole numbers only | `Count`, `Bytes`, `BitsPerSecond`, `PerMille` (tenths of a percent), `Dbm`, `Microseconds` (shown in ms with decimals), `Milliseconds`, `Seconds`, `Megahertz`, `State { words, good }`, `Unknown(why)` | `core/src/metric.rs` |
| `Job::metrics` | the numbers a job measures, from its settings and what it saw | default: none; a number it could not read is `Reading::Unknown` with the reason, never a zero | `core/src/job.rs` |

`Reading::text` writes a value the way a person says it ("12.3 MB", "-41 dBm", "42.5 %"),
with SI prefixes (k = 1000). Every job reports numbers now (`Concept::metrics` hands them to the
server): each job's page draws them in its **Numbers now** card, MCP's `look` returns them, and
section 8 lists each job's keys under "Numbers it reports". Each chapter's "What this job
measures" names every one; for most chapters the table is made from the code
(`every_chapter_names_each_number_its_job_reports`).

## 6. Pages as data, and the theme

A page is a tree of plain values, `Node<Action>`, that a renderer turns into HTML (`html.rs`)
or text (`text.rs`). Jobs draw nodes; they never write HTML.

| Type | Plain meaning | Expert note | File |
|---|---|---|---|
| `Node<M>` | one part of a page | `Column`, `Row`, `Card`, `Text`, `Button`, `Link`, `Badge`, `Code`, `Table`, `Form`, `Markdown`, `Anchor` | `core/src/node.rs` |
| `TextRole`, `Status`, `Gap`, `ColumnName` | a text's role, a badge's colour, a space's size, a table column | `Title`, `Heading`, `Body`, `Muted`; `Ok`, `Warning`, `Problem`, `Neutral` | `core/src/node.rs` |
| `Action` | what a button or link does | `Open`, `OpenSection`, `ToSection`, `ToField`, `Propose`, `OpenPlan`, `Apply`, `Approve`, `Decline`, `Keep`, `Undo`, `Admin`, `Suggest` | `core/src/action.rs` |
| screens | the parts every job page and plan page share | `screen::job_screen`, `screen::proposal_screen`, `Offer`, `Place`, `FileChange` | `core/src/screen.rs` |
| `Theme` | the colours a renderer reads, nothing else | `ThemeName` (`Light`, `Dark`); background, surface, text, muted, accent, border, control, ok, warning, problem, received | `core/src/theme.rs` |
| `Sizes` | the sizes a renderer reads | radius, gaps, padding, card and content width, title, heading, body and small text | `core/src/theme.rs` |
| `Rgb` | one colour | three bytes | `core/src/theme.rs` |

## 7. Shared parameters

The numbers that tune the server and the parts every job shares: the keep window, the
journal, the machine's limits, logins, connections, MCP. Most are set in `wickd.json` (read
at start; a value out of range stops wickd with the reason); the root helper's are on its own
command line. The job pages' parameters are in section 8, with their job.

<!-- shared parameters: made by shared_part() in packages/router/tests/every_concept_is_explained.rs; a test checks this part -->
| Key | Plain name | Unit | Default | Range | What it changes | File |
|---|---|---|---|---|---|---|
| `down_after_failures` | Down after failures in a row | failures | 3 | 1 to 100 | How many failed tests in a row mean the thing is down. Higher is calmer but slower to notice. | `core/src/health.rs` |
| `up_after_successes` | Up after successes in a row | successes | 2 | 1 to 100 | How many passed tests in a row mean the thing is working again. | `core/src/health.rs` |
| `keep_window_seconds` | Time to press Keep | seconds | 90 | 30 to 600 | After Apply, how long the owner has to press Keep before every step is undone. Long enough to rejoin a Wi-Fi network that just changed. | `core/src/keep.rs` |
| `journal_most_kib` | Largest journal file | KiB | 1024 | 64 to 65536 | When the journal reaches this size it is put aside as journal.log.1 and a new one starts, so a flood of lines can never fill the disk. | `packages/router/src/journal.rs` |
| `journal_files_kept` | Old journal files kept | files | 4 | 1 to 32 | How many put-aside journal files (journal.log.1, .2, ...) are kept; the oldest beyond this is removed. | `packages/router/src/journal.rs` |
| `journal_keep_days` | Keep journal files at least | days | 30 | 0 to 3650 | An old journal file is removed only once it is at least this old. Until then, when the journal is full, lines about looking and asking (agent calls, proposals, checks, the monitor's drops) go to a share of their own, where the newest push out the oldest; lines about logins and tokens may use half a file more, and changes a whole file more. So a flood can never push out what changed, and the journal never grows past twice its files and one file of talk. | `packages/router/src/journal.rs` |
| `answer_limit_kib` | Largest answer read from the machine | KiB | 4096 | 64 to 65536 | The most output wickd reads from one program, or from one file. Anything larger is refused, not cut. | `packages/router/src/machine.rs` |
| `command_time_limit_seconds` | Longest a program may run | seconds | 20 | 1 to 300 | A program still running after this long is stopped and counts as failed. Restarting a network can take a while, so not too short. | `packages/router/src/machine.rs` |
| `request_limit_kib` | Largest request | KiB | 64 | 4 to 1024 | The most a form post or an MCP request may carry. Larger ones are refused before they are read. | `server/src/config.rs` |
| `body_timeout_seconds` | Time to send a request's body | seconds | 5 | 1 to 60 | A form post or an MCP request whose body has not arrived whole this long after its headers did is refused, so a sender that trickles its body cannot hold a connection. | `server/src/config.rs` |
| `session_idle_minutes` | Log out after idle | minutes | 30 | 5 to 1440 | A login ends after this long without a request. | `server/src/config.rs` |
| `session_longest_hours` | Longest login | hours | 12 | 1 to 168 | A login ends after this long, however busy. | `server/src/config.rs` |
| `most_sessions` | Most logins at once | logins | 16 | 1 to 256 | How many logins may be open at the same time; the oldest ends when a new one starts. | `server/src/config.rs` |
| `login_tries` | Wrong passwords before a pause | tries | 5 | 3 to 100 | After this many wrong passwords in a row, logins pause; each further wrong one doubles the pause. | `server/src/config.rs` |
| `login_pause_seconds` | First login pause | seconds | 60 | 10 to 3600 | How long logins pause after too many wrong passwords. It doubles each time, up to the longest pause, and the right password works again after it. | `server/src/config.rs` |
| `login_pause_most_seconds` | Longest login pause | seconds | 3600 | 60 to 86400 | The doubling login pause stops growing here, so nobody can lock the owner out for longer. | `server/src/config.rs` |
| `login_attempts_per_minute` | Login attempts per minute, from everywhere | attempts | 20 | 3 to 600 | How many password checks wickd does in a minute for all addresses that guessed wrong, together, and as many again for addresses that have not. More wait for the next minute, so a crowd of addresses cannot guess faster than one, and a guesser cannot keep the owner out: an address the right password came from is not held by either. | `server/src/config.rs` |
| `plan_lifetime_minutes` | How long a plan stays valid | minutes | 15 | 1 to 1440 | A plan shown longer ago than this cannot be applied: the machine may have changed. Check again to make a fresh one. | `server/src/config.rs` |
| `most_plans` | Most plans kept | plans | 32 | 4 to 256 | How many shown plans each asker (the owner, each agent token) keeps for Apply. A newer plan for the same job replaces that asker's older one; past this number the asker's own oldest is forgotten first. | `server/src/config.rs` |
| `mcp_calls_per_minute` | Most agent calls per minute | calls | 60 | 1 to 6000 | How many MCP and API requests the token may make in a minute, and how many any one address may send; more are refused until the minute is over. Requests without the right token count only against their own address. | `server/src/config.rs` |
| `agent_apply_pause_seconds` | Pause between an agent's changes | seconds | 300 | 0 to 86400 | After an agent's change ends (kept or undone), how long before the agent may apply another. One change at a time, and never a quick loop of them. | `server/src/config.rs` |
| `most_connections` | Most connections at once | connections | 256 | 8 to 4096 | How many browser or agent connections wickd serves at the same time (per worker). | `server/src/config.rs` |
| `connections_per_address` | Most connections from one address | connections | 8 | 1 to 256 | How many connections one address may hold open at once. More are closed as soon as they open, so one device cannot use up every connection. | `server/src/config.rs` |
| `connections_kept_free` | Connections kept for newcomers | connections | 4 | 1 to 64 | The last places under Most connections at once, kept for addresses that hold no connection yet. One device that keeps reopening connections it never reads then cannot keep every other device off the pages. It must leave at least two places under Most connections at once; wickd does not start otherwise. | `server/src/config.rs` |
| `request_timeout_seconds` | Time to send a request | seconds | 3 | 1 to 60 | A connection that has not sent a whole request (its first line and headers) this long after it opened is closed. | `server/src/config.rs` |
| `disconnect_timeout_seconds` | Time to say goodbye | seconds | 2 | 1 to 60 | How long a closing connection may take to finish before it is cut. | `server/src/config.rs` |
| `keep_alive_seconds` | Idle connection kept for | seconds | 5 | 1 to 300 | How long an idle connection is kept open for the next request. | `server/src/config.rs` |
| `reauth_window_minutes` | Password asked again after | minutes | 5 | 1 to 60 | Applying a high-impact change from a page asks for the password again unless the login (or the last time the password was given) is at most this old (docs/standard.md C-12). | `server/src/config.rs` |
| `most_tokens` | Most agent tokens | tokens | 8 | 1 to 32 | How many MCP tokens may exist at once. Each is checked against its hash, so fewer is faster and safer. | `server/src/config.rs` |
| `login_lines_shown` | Login lines on Admin access | lines | 10 | 0 to 100 | How many of the newest login lines (logins, wrong passwords, pauses) the Admin access page shows. | `server/src/config.rs` |
| `recent_changes_shown` | Journal lines on the overview | lines | 10 | 0 to 200 | How many of the newest journal lines the overview shows. | `server/src/config.rs` |
| `workers` | Worker threads | threads | 1 | 1 to 16 | How many threads answer requests. One is plenty for a home router and keeps memory small. | `server/src/config.rs` |
| `look_cache_seconds` | Reuse a look for | seconds | 2 | 0 to 60 | A page, the API and MCP reuse what was read from the machine this recently, so one page does not run the same command twice. 0 reads fresh every time. | `server/src/config.rs` |
| `answers_kept_most_kib` | Keep what the machine said up to | KiB | 2048 | 64 to 65536 | What wickd keeps of the machine's answers, one per question, for the pages to reuse. Past it the oldest are let go first. | `server/src/config.rs` |
| `survey_kept_minutes` | Show the last survey for | minutes | 5 | 0 to 30 | How long a page still shows the networks a radio's last survey heard, after the kernel has forgotten them. 0 shows only what the kernel still knows. | `server/src/config.rs` |
| `graphs_reload_seconds` | Live graphs reload every | seconds | 10 | 2 to 20 | How often the live speed page (/graphs) reads the counters and draws again. Faster shows more detail; slower is calmer for screen readers. The page can also be paused. | `server/src/config.rs` |
| `answer_send_seconds` | Longest time to send one answer | seconds | 30 | 5 to 600 | An answer its browser or agent has not taken this long after it was ready (a client that stopped reading) has its connection closed, so a few such clients cannot hold every connection, and each holds at most one answer meanwhile. A page of 300 KB over a link of 10 KB a second takes 30 seconds. | `server/src/config.rs` |
| `answer_send_crowded_seconds` | Longest time to send one answer when nearly full | seconds | 2 | 1 to 30 | While all but Connections kept for newcomers of Most connections at once are open, an answer its client has not taken this long after it was ready has its connection closed, so clients that never read cannot keep a reading one waiting for Longest time to send one answer. | `server/src/config.rs` |
| `answers_held_most_mib` | Most answers waiting to be taken | MiB | 16 | 4 to 512 | While answers that their clients have not taken yet hold more than this, the connections whose answers have stalled longest are closed, and an answer not taken is cut at Longest time to send one answer when nearly full, so clients that never read cannot fill wickd's memory or keep others waiting. Beyond twice this, the oldest untaken answers are cut however lately they moved, and a page, the API or MCP is answered 503 (try again in a moment) only if that cannot bring them under it. | `server/src/config.rs` |
| `state_rows_shown` | Rows shown of a state table | rows | 200 | 10 to 5000 | The page /state/<table> shows at most this many rows of a table, and copies no more out of the part that holds it; a line under them says how many there are. The list of tables copies none. | `server/src/config.rs` |
| `most_headers` | Most header lines in a request | lines | 48 | 16 to 96 | A request with more header lines than this is refused (431) before any page runs. A browser sends about 10 to 20. | `server/src/config.rs` |
| `header_limit_kib` | Largest request head | KiB | 16 | 4 to 64 | The most a request's first line and headers may be together (cookies count); a larger one is refused (431) before any page runs. | `server/src/config.rs` |
| `answer_time_seconds` | Longest time for one answer | seconds | 120 | 30 to 900 | An answer not ready this long after its request arrived is cut with 503 (try again). Work already started, such as a change being applied, goes on, and the journal says how it ended. Keep it above 4 times the longest a program may run, so a look at a job is never cut. | `server/src/config.rs` |
| `stop_wait_seconds` | Time to finish answers when stopping | seconds | 10 | 1 to 60 | When wickd is asked to stop (systemctl stop or restart, an update), it takes no new connections and gives the answers already started this long to finish; then it stops anyway. | `server/src/config.rs` |
| `blocking_threads` | Threads for slow work | threads | 8 | 2 to 64 | How many threads may do a page's slow work (reading the machine, hashing a password) at once, per worker. More wait their turn, so a crowd of requests cannot start a crowd of threads that only wait for each other. | `server/src/config.rs` |
| `answer_times_kept` | Answer times kept per kind | answers | 1000 | 100 to 10000 | How many of the newest answer times wickd keeps for each kind of answer (pages, API, MCP, files, logging in), to show the usual and the slowest on the Status page. Each costs 24 bytes: 1000 is 24 KB per kind. | `server/src/config.rs` |
| `auto_check_spacing_seconds` | Auto checks at least this far apart | seconds | 60 | 5 to 3600 | An auto check asked for (the Status page's button, an agent's check, the monitor) within this many seconds of the last one's end answers with that one's report: nothing runs again and no journal line is written. Only one runs at a time. | `server/src/config.rs` |
| `helper_requests_at_once` | Root helper requests at once | requests | 8 | 1 to 64 | How many requests the root helper serves at the same time; more are refused until one ends. Looks of different jobs may run side by side. | `server/src/helper.rs` |
<!-- end of the shared parameters -->

## 8. Every job, its ways and its options

For each job: its expert term, the issue it solves, its code and its chapter, what it asks of
wickd beyond the lifecycle, its ways (with each one's trade-off and whether it takes part in
handovers), and every option on its page: the job's own, then each way's own (a way's options
appear on the page only while that way does the job, or under Advanced details when the job
can be handed to it). "Default" is the value on a fresh machine with nothing adopted; the
chapter says what each option does in full.

<!-- jobs: made by jobs_part() in packages/router/tests/every_concept_is_explained.rs; a test checks this part -->
### Uplink (`uplink`)

- **Expert term:** WAN: DHCP client or fixed address, PPPoE (RFC 2516), provider VLAN (802.1Q), MAC clone, MTU, public Wi-Fi, USB tethering; IPv6 SLAAC/DHCPv6 client; captive-portal check (RFC 8952, 8910, 8908)
- **Issue it solves:** The router's own road to the internet: a cable (with a login, or a phone on USB), or public Wi-Fi.
- **Code:** `packages/router/src/jobs/uplink/mod.rs`; **chapter:** [uplink.md](../manual/uplink.md)
- **From wickd:** at restart: kept by the machine across a restart
- **Numbers it reports:** `uplink_connected`, `internet`, `uplink_addresses`, `uplink_ipv6_addresses`, `other_uplinks`, `lease_seconds`, `uplink_signal`, `uplink_rate`

| Way | Id | Trade-off | Hands over | File |
|---|---|---|---|---|
| Cable | `cable` | The steadiest road: a cable from the provider's box (or a phone shared over USB) into an Ethernet port, nothing to join and no password, with the port's hardware address, packet size and VLAN tag; it needs a cable, and each change brings the port up again (a few seconds without internet). | yes | `packages/router/src/jobs/uplink/cable.rs` |
| Login on the cable (PPPoE) | `pppoe` | The usual way onto DSL and many fibre lines: the router logs in with the provider's name and password (and its VLAN, if it has one); packets are 8 bytes smaller, each change rewrites the whole profile file and logs in again, and it needs pppd installed. | yes | `packages/router/src/jobs/uplink/pppoe.rs` |
| Public Wi-Fi | `wifi-client` | No cable needed: join a hotel's or a phone's Wi-Fi on a second radio; it is slower and less steady than a cable, often behind a sign-in page and someone else's address sharing, and each change rewrites the whole profile file and joins again. | yes | `packages/router/src/jobs/uplink/wifi_client.rs` |

| Key | Label | Kind | Default | First start (recorded board) | Level | From | What it does |
|---|---|---|---|---|---|---|---|
| `addressing` | How the uplink gets its address | choice: `automatic`, `fixed` | `automatic` | as default | basic | job | Automatic suits almost every provider and every hotel. Choose fixed only when your provider gave you an address to type in. |
| `address` | Fixed address | text, up to 18 bytes | (empty) | as default | basic | job | Only for a fixed address: the router's address on the uplink with the size of its network, like 192.168.1.20/24. |
| `gateway` | Next router | text, up to 15 bytes | (empty) | as default | basic | job | Only for a fixed address: the provider's router that leads to the internet, like 192.168.1.1. It must be inside the fixed address's network. |
| `name_servers` | Name servers | text, up to 50 bytes | (empty) | as default | basic | job | Only for a fixed address: who the router asks to turn names into addresses, separated by spaces. Your provider tells you which. |
| `check_internet` | Check the internet | on or off | `off` | as default | basic | job | When on, each time this page is looked at the router asks the check address once through the uplink, to tell whether the internet works or a sign-in page is in the way. That address learns the router's public address. |
| `check_address` | Check address | text, up to 200 bytes | `http://connectivitycheck.gstatic.com/generate_20` ... | as default | advanced | job | The web address the check asks. It must answer "204, no content". The default is the one Android phones use. Use one you run yourself if you prefer. |
| `check_seconds` | Longest the internet check waits | number, from 1 to 15 seconds | `5` | as default | advanced | job | How long the internet check waits for an answer before it says there is none. |
| `join_seconds` | Longest the uplink may take to come up | number, from 5 to 90 seconds | `15` | as default | advanced | job | After a change, the uplink must be up (joined and with an address) within this time, or the change counts as failed and is undone. Keep it below wickd's own time limit for one command (20 s unless wickd.json says otherwise). |
| `way` | Way | choice: `cable`, `pppoe`, `wifi-client` | `cable` | `wifi-client` | advanced | every way (handover) | Which program does this job. Choosing another makes one plan: the work of the way in use comes off, the new way's goes on, and if you do not press Keep in time, all of it goes back. |
| `cable_mac` | Borrowed hardware address | text, up to 17 bytes | (empty) | (way not in use) | basic | cable | Empty: the port's own hardware address. Type another device's (the old router's, like 02:00:00:00:00:1a) only when the provider serves just the device it knew. |
| `mtu` | Largest packet (MTU) | number, from 0 to 9000 bytes | `0` | (way not in use) | advanced | cable, pppoe | The largest packet the uplink sends, in bytes. 0 leaves it to the port (1500 on almost every Ethernet port). Lower it only when the provider says so; from 1280, the least IPv6 allows. |
| `vlan_id` | Provider VLAN (802.1Q) | number, a VLAN id from 0 to 4094 | `0` | (way not in use) | advanced | cable, pppoe | Some providers only answer packets that carry their VLAN number (7, 10, 101...). 0 means none: leave it unless the provider gave you a number. |
| `pppoe_port` | Cable port of the line | text, up to 15 bytes | (empty) | (way not in use) | basic | pppoe | The router's Ethernet port the provider's box (DSL modem or fibre box) is plugged into, like end0. |
| `pppoe_user` | Login name | text, up to 128 bytes | (empty) | (way not in use) | basic | pppoe | The name the provider gave you for the line, exactly as written, often like name@provider.example. |
| `pppoe_password` | Login password | secret, up to 128 bytes, never shown | (none) | (way not in use) | basic | pppoe | The line's password from the provider. Leave empty to keep the current one. It is kept only in this router's own files, readable by their owner alone. |
| `wifi_network` | Wi-Fi network to join | text, up to 32 bytes | (empty) | `Hotel-Guest` | basic | wifi-client | The name of the other Wi-Fi network, exactly as a phone shows it: the hotel's, the café's, your phone's hotspot. |
| `wifi_security` | Its security | choice: `wpa2`, `wpa3`, `open` | `wpa2` | as default | basic | wifi-client | How that network is protected. Most ask for a password with WPA2. Open networks have no password and usually a sign-in page. |
| `wifi_password` | Its password | secret, up to 63 bytes, never shown | (none) | (none) | basic | wifi-client | The other network's password. Leave empty to keep the current one. It is kept only in this router's own files, readable by their owner alone. |

### Home network (`home-network`)

- **Expert term:** LAN: Linux bridges with the router's address, private IPv4 subnets (RFC 1918), spanning tree, 802.1Q VLANs
- **Issue it solves:** The private networks behind the router; every home device is on one of them.
- **Code:** `packages/router/src/jobs/home_network/mod.rs`; **chapter:** [home-network.md](../manual/home-network.md)
- **From wickd:** at restart: kept by the machine across a restart
- **Numbers it reports:** `home_networks`, `home_networks_up`, `bridge_ports`, `bridge_ports_up`, `cables_plugged_in`, `home_vlans`, `home_room`

| Way | Id | Trade-off | Hands over | File |
|---|---|---|---|---|
| NetworkManager bridges, shared mode | `nm-bridge` | One setting gives each network its bridge, address pool, local names and a share of the uplink, with nothing extra to install, and VLAN ports are NetworkManager profiles too; NetworkManager chooses dnsmasq's options and its own NAT rules, and every change to a network brings its whole bridge down and up (its devices drop for a few seconds). | yes | `packages/router/src/jobs/home_network/nm_bridge.rs` |
| NetworkManager bridges, routed (wick lends and shares) | `nm-routed` | The main home network is a plain routed bridge, so doors, the DMZ, one-to-one addresses and tunnels to home devices work, and wick's own pool and table do what NetworkManager did; it needs both of them running first, names wait for the pool's next plan, and Name lookup's own settings do not reach this bridge until Name lookup has a way for it. | yes | `packages/router/src/jobs/home_network/routed.rs` |

| Key | Label | Kind | Default | First start (recorded board) | Level | From | What it does |
|---|---|---|---|---|---|---|---|
| `address` | Router address and network size | text, up to 18 bytes | (empty) | `10.77.0.1/24` | basic | job | The router's own address at home with the size of the home network, like 10.77.0.1/24 (room for 253 devices besides the router). Changing it drops every device. |
| `spanning_tree` | Protect against cable loops | on or off | `off` | `on` | basic | job | When on, the router switches off one path if cables make a loop. It makes every port wait about 30 s before it carries anything, which can make devices give up asking for an address. Leave off unless you plug switches into each other. |
| `networks` | Other networks | list, up to 8 lines | (empty) | as default | basic | job | One network per line: a short name and the router's address on it with its size, like guest 10.78.0.1/24. Each gets its own bridge (br-guest), its own addresses and its own address pool. The guest network is the one called guest. |
| `vlans` | VLAN ports | list, up to 16 lines | (empty) | as default | basic | job | One per line: the VLAN number, the cable port, and the network it joins (home, or another network's name), like 20 end0 cameras. A switch that understands VLANs must tag the same number. |
| `wired_ports` | Wired out: plug a computer or a Wi-Fi access point in here | list, up to 4 lines | (empty) | as default | basic | job | One cable port per line, like end0. Whatever is plugged in there joins the home network: it gets a home address and the blocklist's names over a cable, with no Wi-Fi hop on the router. Best for the main computer, or for a Wi-Fi access point or mesh (set it to access point or bridge mode, not router mode). |
| `widest_home_prefix` | Widest home network | number, a prefix length from 8 to 24 | `16` | as default | advanced | job | The largest home network this page accepts, as a prefix length: 16 allows up to 65,534 devices. Wider networks overlap other networks easily and slow every broadcast. |
| `most_other_networks` | Most other networks | number, from 1 to 32 networks | `8` | as default | advanced | job | How many networks this page makes besides the main one. Each is a bridge with its own address pool and name server, which costs memory on a small router. |
| `most_vlans` | Most VLAN ports | number, from 1 to 64 VLAN ports | `16` | as default | advanced | job | How many VLAN ports (a VLAN id on a cable port) the list may hold. |
| `way` | Way | choice: `nm-bridge`, `nm-routed` | `nm-bridge` | as default | advanced | every way (handover) | Which program does this job. Choosing another makes one plan: the work of the way in use comes off, the new way's goes on, and if you do not press Keep in time, all of it goes back. |

### Wireless network (`wireless-network`)

- **Expert term:** Wi-Fi access point (IEEE 802.11, WPA2/WPA3)
- **Issue it solves:** The radio network phones and laptops join.
- **Code:** `packages/router/src/jobs/wireless_network/mod.rs`; **chapter:** [wireless-network.md](../manual/wireless-network.md)
- **From wickd:** at restart: planned again after the network is up (whether the access point is on: hostapd's unit may not start by itself)
- **Numbers it reports:** `channel`, `channel_width`, `frequency`, `devices_joined`, `busy_share`, `noise_floor`, `best_signal`, `networks_on_our_channel`, `better_channel`

| Way | Id | Trade-off | Hands over | File |
|---|---|---|---|---|
| hostapd | `hostapd` | Full control of the radio (width, WPA2+WPA3 together, every timing) from one file; wickd must write that file as root. | no | `packages/router/src/jobs/wireless_network/hostapd.rs` |
| NetworkManager hotspot | `nm-hotspot` | Managed by NetworkManager with the rest of the network and no extra program; cannot set the width, mix WPA2 with WPA3, or change the password safely from here. | no | `packages/router/src/jobs/wireless_network/nm_hotspot.rs` |

| Key | Label | Kind | Default | First start (recorded board) | Level | From | What it does |
|---|---|---|---|---|---|---|---|
| `on` | Wi-Fi on | on or off | `on` | as default | basic | job | Off stops the Wi-Fi: every Wi-Fi device drops, and the other settings are kept for when it is on again. Schedules can switch it at set times (Wi-Fi off at night). |
| `name` | Network name | text, up to 32 bytes | (empty) | `Wick` | basic | job | The name devices show in their Wi-Fi list. |
| `password` | Password | secret, up to 63 bytes, never shown | (none) | (none) | basic | job | What people type to join. Leave empty to keep the current one. At least 8 characters; longer is safer. |
| `security` | Security | choice: `wpa2-wpa3`, `wpa3`, `wpa2`, `enterprise` | `wpa2-wpa3` | as default | basic | job | How joining is protected. WPA2 + WPA3 lets new devices use the stronger WPA3 while old ones still join, but an attacker nearby can make a device fall back to WPA2 and try passwords against it. WPA3 only closes that door and tells devices never to fall back for this network again; choose it once every device has WPA3. |
| `band` | Band | choice: `5`, `2.4` | `5` | as default | basic | job | 5 GHz is faster but reaches less far through walls. 2.4 GHz reaches further but is slower and busier. |
| `channel` | Channel | choice: `auto`, `36`, `40`, `44`, `48`, `52`, ... (39 in all) | `36` | `149` | basic | job | Which slice of the air to use. Pick one your neighbours use less (a survey shows them). Channels marked radar wait at least a minute before sending. The country decides which channels may be used; one it does not allow is refused, saying why. "Chosen at start" lets the radio listen to every channel without radar each time it starts and take the quietest (hostapd's automatic channel selection, channel=acs_survey). |
| `width` | Channel width | choice: `160`, `80`, `40`, `20` | `80` | as default | basic | job | Wider is faster, but uses more of the air and needs a 5 GHz channel inside one block. 160 MHz only where the radio lists it, on a channel you pick yourself. |
| `hidden` | Hide the network name | on or off | `off` | as default | basic | job | Devices must type the name to join. This hides nothing from anyone who looks, and some devices struggle with it. |
| `isolation` | Keep devices apart | on or off | `off` | as default | basic | job | Devices on this Wi-Fi can reach the internet but not each other. Good for guests; breaks casting to a TV. |
| `survey` | Survey the air now | on or off | `off` | as default | basic | job | Listen to the other Wi-Fi networks around, to pick a quieter channel. The radio leaves its channel for a moment on each channel it listens to: devices may pause, and a few drivers drop them. Only when you ask, and as a change of its own. |
| `goal` | Channel goal | choice: `balanced`, `speed`, `stability` | `balanced` | as default | basic | job | What Best channel aims for when it compares channels. Speed picks the widest clean block, a radar channel too if it is clean. Stability picks a narrow channel without radar, with the least overlap and busy air. Balanced weighs both. It only recommends: nothing moves until you apply a plan. |
| `channel_check` | Check for a better channel | on or off | `off` | as default | basic | job | For a schedule: reads again how busy each channel is (nobody's Wi-Fi pauses) and stops with a note when a better channel exists for the channel goal, which then shows on every page. It never moves the channel: you apply the move yourself. |
| `guest_on` | Guest Wi-Fi on | on or off | `off` | as default | basic | job | A second Wi-Fi name on the same radio for visitors. It joins the guest network (the Guest network page), which reaches the internet and nothing else. It goes on only once that network and its wall are there. |
| `guest_name` | Guest network name | text, up to 32 bytes | (empty) | as default | basic | job | The name visitors see in their Wi-Fi list. It must differ from the home network's name. |
| `guest_password` | Guest password | secret, up to 63 bytes, never shown | (none) | (none) | basic | job | What visitors type to join. Leave empty to keep the current one. It must differ from the home password. |
| `guest_security` | Guest security | choice: `wpa2-wpa3`, `wpa3`, `wpa2`, `open` | `wpa2-wpa3` | as default | basic | job | How joining the guest Wi-Fi is protected. Open needs no password: anyone nearby can join it, and anyone nearby can read what a guest sends that is not itself encrypted (most websites are). |
| `guest_isolation` | Keep guests apart | on or off | `on` | as default | basic | job | Guests reach the internet but not each other's phones. On unless you choose otherwise. |
| `neighbour_report` | Tell devices about access points near | on or off | `off` | as default | advanced | job | A phone may ask which access points of this network are near, to move faster when the signal fades. With one access point the answer names only this one. |
| `transition_help` | Suggest a better access point | on or off | `off` | as default | advanced | job | Lets the router suggest to a phone that another access point would serve it better. With one access point there is no other to suggest; it does no harm. |
| `fast_roaming` | Fast handover between access points | on or off | `off` | as default | advanced | job | Lets a phone move between access points of this network without logging in again. Off unless you choose it: it helps only with a second access point of the same name and password, and some older devices cannot join a network that offers it. |
| `radius_server` | RADIUS server | text, up to 45 bytes | (empty) | as default | basic | job | With Enterprise security: the address of the server that checks each person's login. It is not on the router. |
| `radius_secret` | RADIUS secret | secret, up to 128 bytes, never shown | (none) | (none) | basic | job | With Enterprise security: the secret the router and the RADIUS server share. Leave empty to keep the current one. Never shown. |
| `radius_port` | RADIUS port | number, a port from 1 to 65535 | `1812` | as default | advanced | job | With Enterprise security: the server's port for logins. 1812 unless the server says otherwise. |
| `radius_backup_server` | Second RADIUS server | text, up to 45 bytes | (empty) | as default | advanced | job | With Enterprise security: a second server, asked when the first does not answer. Same port and secret. Leave empty for none. |
| `radius_accounting` | Tell the RADIUS servers who joined | on or off | `off` | as default | advanced | job | With Enterprise security: the servers are told when each person joins and leaves, and how much they sent, on port 1813 with the same secret. |
| `country` | Country | text, up to 2 bytes | `US` | as default | advanced | job | The two letters of the country the router is in (US, DE, JP). Each country allows its own channels, power and radar waits. Change it on its own: the radio learns the new country's channels when the Wi-Fi restarts, and this page then offers them. |
| `transmit_power` | Transmit power | choice: `auto`, `30`, `29`, `28`, `27`, `26`, ... (31 in all) | `auto` | as default | advanced | job | How loud the radio may send. As the radio decides is the most its legal limit allows on this channel. Lower reaches less far: fewer neighbours hear it, and devices at the far end may lose the Wi-Fi. |
| `planner_faint_dbm` | Networks count from | number, from -100 to -40 dBm | `-90` | as default | advanced | job | A network heard this faintly or fainter counts for nothing when channels are compared; louder ones count more, up to "Networks count fully from". |
| `planner_loud_dbm` | Networks count fully from | number, from -90 to -20 dBm | `-60` | as default | advanced | job | A network heard this loudly or louder counts fully when channels are compared (from -62 dBm a radio waits for any signal, IEEE 802.11 CCA). |
| `planner_same_channel_points` | Points per network on the same channel | number, from 0 to 100 points | `10` | as default | advanced | job | Points against a channel for each loud network whose main channel it is: the two take turns, so each gets less of the air. |
| `planner_overlap_points` | Points per overlapping network | number, from 0 to 100 points | `15` | as default | advanced | job | Points against a channel for each loud network that overlaps it without sharing its main channel. They do not take turns: each hears the other as noise, which is worse than sharing, so this is higher. |
| `planner_busy_points` | Points for air that is always busy | number, from 0 to 200 points | `40` | as default | advanced | job | Points against a channel whose air the radio found busy all the time it listened; half busy is half of this. |
| `planner_quiet_noise_dbm` | Noise counts from | number, from -120 to -50 dBm | `-95` | as default | advanced | job | Noise at or below this level costs nothing; each dB above it costs "Points per dB of noise". |
| `planner_noise_points` | Points per dB of noise | number, from 0 to 20 points per dB | `2` | as default | advanced | job | Points against a channel for each dB its noise is above "Noise counts from": more noise means slower rates. |
| `planner_range_points` | Points per dB of range lost | number, from 0 to 20 points per dB | `1` | as default | advanced | job | Points for each dB a channel reaches less far: the rules allow less power there than on the band's strongest channels, or a wider block spreads the same power thinner (3 dB each time the width doubles). |
| `planner_2_4_ghz_points` | Points for the 2.4 GHz band | number, from 0 to 200 points | `20` | as default | advanced | job | Points against every 2.4 GHz channel: only three do not overlap, older and slower devices share it, and so do Bluetooth and microwave ovens. It reaches further through walls. |
| `planner_speed_width_points` | Speed: points won per doubling of width | number, from 0 to 100 points | `15` | as default | advanced | job | With the speed goal: points taken off a channel each time its width doubles (40 MHz once, 80 twice, 160 three times), since twice as wide carries about twice as much. Stability gets none; balanced half. |
| `planner_speed_radar_points` | Speed: points for a radar channel | number, from 0 to 200 points | `5` | as default | advanced | job | With the speed goal: points against a channel shared with radar. Small: a clean wide radar channel is often the fastest. Balanced takes the middle of this and the stability one. |
| `planner_stability_radar_points` | Stability: points for a radar channel | number, from 0 to 200 points | `30` | as default | advanced | job | With the stability goal: points against a channel shared with radar. After every start the Wi-Fi waits at least 60 s, and when radar is heard it must leave within 10 s and stay off that channel for 30 minutes. |
| `planner_better_by_points` | Suggest a move from | number, from 0 to 100 points | `10` | as default | advanced | job | A move to another channel is suggested only when it is at least this many points better than the channel in use: every device must join again after a move, so a small gain is not worth it. |
| `resist_key_reinstallation` | Resist key reinstallation | on or off | `off` | as default | advanced | hostapd | Protects devices that never got the 2017 fix for the KRACK attack, by never resending the key messages. Most devices are fixed; a few join less reliably with it on. |
| `also_other_radio` | Same network on the other radio | on or off | `off` | as default | advanced | hostapd | On a router with a 2.4 GHz and a 5 GHz radio: send this network's name, password and security on the other radio too, on a channel of its own (1 at 20 MHz on 2.4 GHz, 36 at 80 MHz on 5 GHz; change them in the settings file). The other radio must be an access point already. Turning this off leaves that radio's access point as it is: stop it yourself. |
| `most_devices` | Most devices at once | number, from 1 to 2007 devices | `32` | as default | advanced | hostapd | How many devices may be joined at the same time. More are turned away. |
| `beacon_interval` | Time between name announcements | number, from 15 to 10000 time units (1.024 ms) | `100` | as default | advanced | hostapd | How often the radio announces the network name. 100 is the usual value; longer saves a little power but devices find the network more slowly. The kernel takes at most 10000. |
| `dtim_period` | Wake-up interval for sleeping devices | number, from 1 to 255 announcements | `2` | as default | advanced | hostapd | Every how many announcements sleeping phones wake to collect messages. Higher saves their battery but can delay messages. |

### Guest network (`guest-network`)

- **Expert term:** Isolated guest zone: own bridge and subnet, internet only (nftables)
- **Issue it solves:** Visitors get the internet, but not the family's computers or the router's settings.
- **Code:** `packages/router/src/jobs/guest_network/mod.rs`; **chapter:** [guest-network.md](../manual/guest-network.md)
- **From wickd:** at restart: firewall table `/etc/wick/nftables/wick_guest.nft` loaded again at boot
- **Numbers it reports:** `guest_wall`, `guest_room`, `guest_pool`, `guest_wifi`

| Way | Id | Trade-off | Hands over | File |
|---|---|---|---|---|
| nftables: wick's own table | `nftables` | A wall of its own that keeps guests in whether or not the gatekeeper is on, for IPv4 and IPv6, ready before the guest network exists; the guest network itself and its Wi-Fi name come from other jobs. | no | `packages/router/src/jobs/guest_network/nftables.rs` |

| Key | Label | Kind | Default | First start (recorded board) | Level | From | What it does |
|---|---|---|---|---|---|---|---|
| `on` | Guest wall on | on or off | `off` | as default | basic | job | On: guests on the guest network reach the internet and nothing else. It may go on before the guest network exists; then it is walled in from its first moment. |
| `bridge` | Guest network connection | text, up to 15 bytes | `br-guest` | as default | basic | job | The name of the guest network's bridge (br-guest). The home network job makes it. |
| `address` | Guest addresses | text, up to 18 bytes | `10.78.0.1/24` | as default | basic | job | The router's address on the guest network, with its range: 10.78.0.1/24 gives guests 10.78.0.2 to 10.78.0.254. It must not overlap any other network of the router. |

### Next-generation addresses (`ipv6`)

- **Expert term:** IPv6: unique local prefix (RFC 4193), router advertisements and SLAAC (RFC 4861, 4862), DHCPv6 server, prefix delegation (RFC 9915), RFC 7084 home-router rules
- **Issue it solves:** The newer, longer addresses, handed out to each home network and guarded like the old ones.
- **Code:** `packages/router/src/jobs/ipv6/mod.rs`; **chapter:** [ipv6.md](../manual/ipv6.md)
- **From wickd:** at restart: kept by the machine across a restart
- **Numbers it reports:** `ipv6_home_addresses`, `ipv6_announcing`, `ipv6_public_addresses`, `ipv6_road`, `ipv6_inbound_guarded`

| Way | Id | Trade-off | Hands over | File |
|---|---|---|---|---|
| NetworkManager address, dnsmasq announcements | `nm-dnsmasq` | Uses the dnsmasq NetworkManager already runs for the home network, with nothing to install, and announces exactly what this page shows (a public prefix from the uplink through NetworkManager's own announcements); it needs the home network in shared mode, and every change restarts the home network. | no | `packages/router/src/jobs/ipv6/nm_dnsmasq.rs` |

| Key | Label | Kind | Default | First start (recorded board) | Level | From | What it does |
|---|---|---|---|---|---|---|---|
| `enabled` | Use IPv6 at home | on or off | `off` | as default | basic | job | When on, home devices also get IPv6 addresses from the router's local prefix, so they reach each other and the router over IPv6. Without IPv6 from the uplink, they still use the old addresses for the internet. |
| `local_prefix` | Local prefix | text, up to 43 bytes | (empty) | `fd4a:7f13:c290::/48` | basic | job | The home's private IPv6 street name, made once at random. Keep it: devices, names and rules remember it. Type another only to keep the one an old router used. |
| `delegated` | Public prefix from the uplink | on or off | `off` | as default | basic | job | When on, the router asks the uplink for a public IPv6 prefix and hands it to the home network, so devices reach the internet over IPv6. Only while the gatekeeper runs: public addresses can be reached from the whole internet. |
| `dhcpv6` | Also answer DHCPv6 | choice: `off`, `stateless`, `addresses` | `off` | as default | basic | job | Every device makes its own IPv6 address from the announcement. Some also ask for one, or for the name server, over DHCPv6: say what the router answers them. |
| `announce_every_seconds` | Time between announcements | number, from 4 to 1800 seconds | `600` | as default | advanced | job | How often the router tells the home network its IPv6 street name. Devices that join ask at once anyway. |
| `address_lifetime_seconds` | Address lifetime in announcements | number, from 600 to 2700 seconds | `2700` | as default | advanced | job | How long devices may keep an address made from the local prefix without hearing from the router again. Short lifetimes let a changed prefix fade out sooner. |

### Tunnel (`tunnel`)

- **Expert term:** VPN: WireGuard through NetworkManager, or Tailscale (exit node, subnet routes); split or full tunnel
- **Issue it solves:** A private, encrypted road between two places over the internet.
- **Code:** `packages/router/src/jobs/tunnel/mod.rs`; **chapter:** [tunnel.md](../manual/tunnel.md)
- **From wickd:** at restart: kept by the machine across a restart; card from wickd: NewTunnelEnd
- **Numbers it reports:** `tunnel_up`, `tunnel_peers`, `tunnel_addresses`, `tunnel_carries`

| Way | Id | Trade-off | Hands over | File |
|---|---|---|---|---|
| WireGuard through NetworkManager | `wireguard-nm` | Small, fast and standard, with nothing to install (the kernel has WireGuard and NetworkManager drives it); you hand each other end its keys yourself, and the last handshake time is not shown, because the only tool that prints it also prints the private key. | yes | `packages/router/src/jobs/tunnel/wireguard_nm.rs` |
| Tailscale (mesh VPN) | `tailscale` | No port to open and every device finds every other, even behind hotel networks; a company's coordination server decides which devices' keys the router trusts, and the tailscale program must be installed and logged in. | yes | `packages/router/src/jobs/tunnel/tailscale.rs` |

| Key | Label | Kind | Default | First start (recorded board) | Level | From | What it does |
|---|---|---|---|---|---|---|---|
| `full_tunnel_allowed` | Allow carrying all internet traffic | on or off | `off` | as default | advanced | job | Off keeps a typo from sending everything through the tunnel. Turn it on only if you mean the router's whole internet to go out the other end. |
| `most_peers` | Most other ends | number, from 1 to 1024 peers | `64` | as default | advanced | job | How many other ends (phones, laptops, other routers) one WireGuard tunnel may list. |
| `way` | Way | choice: `wireguard-nm`, `tailscale` | `wireguard-nm` | `tailscale` | advanced | every way (handover) | Which program does this job. Choosing another makes one plan: the work of the way in use comes off, the new way's goes on, and if you do not press Keep in time, all of it goes back. |
| `wg_on` | Tunnel on | on or off | `off` | (way not in use) | basic | wireguard-nm | On brings the tunnel up now and whenever the router starts. |
| `wg_address` | Tunnel address | text, up to 43 bytes | (empty) | (way not in use) | basic | wireguard-nm | This end's address inside the tunnel with the tunnel network's size, like 10.8.0.1/24. A private range no other network on the router uses. |
| `wg_port` | Listen port | number, a UDP port from 1 to 65535 | `51820` | (way not in use) | basic | wireguard-nm | The port other ends knock on. 51820 is the usual one. |
| `wg_peers` | Other ends | list, up to 1024 lines | (empty) | (way not in use) | basic | wireguard-nm | One per line: a name, the other end's public key, the addresses it may use (comma-separated, like 10.8.0.2/32), and where to find it and how often to say hello, if the router calls it; psk at the end if it shares a pre-shared key. For a phone, write its name, new and its address (phone new 10.8.0.2/32): the router makes its keys and shows its config once. |
| `wg_table` | Road map for the tunnel | number, a road map from 0 to 252 | `0` | (way not in use) | advanced | wireguard-nm | 0 puts the tunnel's routes in the main road map: an end that may use 0.0.0.0/0 then carries all of the router's internet. A number from 1 to 252 puts them in a road map of their own: only traffic a road rule sends there uses the tunnel (the TV, say), and nothing else ever does. |
| `wg_reached_at` | Reached at | text, up to 259 bytes | (empty) | (way not in use) | basic | wireguard-nm | Where other ends find this router from the internet, as name:port or address:port, like myhome.duckdns.org:51820 (a public name from the Hosting page). Needed to make a new end's config. |
| `ts_exit_node` | Exit node | text, up to 63 bytes | (empty) | as default | basic | tailscale | Another Tailscale device to send the router's whole internet through, by its name or address. Empty: the router's own uplink. Local networks stay reachable directly. |
| `ts_accept_routes` | Use networks other devices offer | on or off | `off` | as default | basic | tailscale | When on, the router can reach home networks other Tailscale devices offer (a friend's or an office's), through them. |
| `ts_offer` | Networks to offer | list, up to 32 lines | (empty) | as default | basic | tailscale | This router's own networks other Tailscale devices may reach through it, one per line, like 10.77.0.0/24. Each needs approval in Tailscale's admin page too. |

### Address pool (`address-pool`)

- **Expert term:** DHCP server (DHCPv4, RFC 2131): range, leases, static leases
- **Issue it solves:** Hands each device a free address when it joins, for a while.
- **Code:** `packages/router/src/jobs/address_pool/mod.rs`; **chapter:** [address-pool.md](../manual/address-pool.md)
- **From wickd:** at restart: kept by the machine across a restart
- **Numbers it reports:** `leases_in_use`, `pool_size`, `pool_full`, `fixed_addresses`, `lease_seconds`, `other_pools`

| Way | Id | Trade-off | Hands over | File |
|---|---|---|---|---|
| NetworkManager shared mode (dnsmasq) | `nm-shared` | Nothing extra to install and it follows the home network's profile; a new fixed address needs no restart, but changing or removing one restarts the home network for a few seconds, and before NetworkManager 1.52 the range and lease are NetworkManager's own. | yes | `packages/router/src/jobs/address_pool/nm_shared.rs` |
| dnsmasq of its own | `dnsmasq` | You choose the range and the lease time, and a new fixed address needs only a reload (nobody drops); it needs its own systemd unit installed, and the home network must not also be a NetworkManager shared profile. | yes | `packages/router/src/jobs/address_pool/dnsmasq.rs` |

| Key | Label | Kind | Default | First start (recorded board) | Level | From | What it does |
|---|---|---|---|---|---|---|---|
| `first` | First address to lend | text, up to 15 bytes | (empty) | as default | basic | job | Leave both empty for the range NetworkManager lends in the network (10.77.0.10 to 10.77.0.254 for 10.77.0.1/24), whichever way lends. |
| `last` | Last address to lend | text, up to 15 bytes | (empty) | as default | basic | job | Must not be lower than the first, and must leave out the router's own address. |
| `lease_seconds` | How long an address is lent | number, from 0 to 604800 seconds | `0` | as default | basic | job | 0 means the program's own default; any other time is from 120 to 604800 seconds (the two lease limits under Advanced details). One hour (3600) suits most homes. |
| `fixed` | Fixed addresses | list, up to 256 lines | (empty) | as default | basic | job | One device per line: its hardware (MAC) address, the address it should always get, and a name if you like. |
| `options` | DHCP options | list, up to 32 lines | (empty) | as default | advanced | job | What the pool tells devices besides their address, one per line: the network's bridge, the option and its value, like br-wick ntp 10.77.0.5. Options: router, dns, domain, ntp, tftp-server, boot (file, server name, server address). Leave empty and the router names itself. |
| `shortest_lease_seconds` | Shortest lease allowed | number, from 120 to 86400 seconds | `120` | as default | advanced | job | The shortest time this page accepts for lending an address. Very short leases make devices ask again and again. |
| `longest_lease_seconds` | Longest lease allowed | number, from 3600 to 31536000 seconds | `604800` | as default | advanced | job | The longest time this page accepts for lending an address. Long leases keep addresses taken by devices that left. |
| `most_fixed_addresses` | Most fixed addresses | number, from 1 to 4096 addresses | `256` | as default | advanced | job | How many fixed addresses the list may hold. |
| `most_dhcp_options` | Most DHCP options | number, from 1 to 256 options | `32` | as default | advanced | job | How many lines the DHCP options list may hold. |
| `way` | Way | choice: `nm-shared`, `dnsmasq` | `nm-shared` | as default | advanced | every way (handover) | Which program does this job. Choosing another makes one plan: the work of the way in use comes off, the new way's goes on, and if you do not press Keep in time, all of it goes back. |

### Name lookup (`name-lookup`)

- **Expert term:** DNS forwarder and cache (dnsmasq): upstream servers, per-domain servers, local names (home.arpa, RFC 8375), rebinding protection, DNSSEC, forced DNS, DNS over TLS (RFC 7858)
- **Issue it solves:** Turns names like example.com into addresses, and remembers answers.
- **Code:** `packages/router/src/jobs/name_lookup/mod.rs`; **chapter:** [name-lookup.md](../manual/name-lookup.md)
- **From wickd:** at restart: firewall table `/etc/wick/nftables/wick_names.nft` loaded again at boot
- **Numbers it reports:** `forced_dns`, `encrypted_upstream`, `dnssec`, `networks_answered`, `servers_asked`, `local_names`

| Way | Id | Trade-off | Hands over | File |
|---|---|---|---|---|
| NetworkManager's dnsmasq, plain DNS upstream | `upstream` | Nothing extra to install and the board already runs it; questions to the servers travel unencrypted, so the hotel or the provider can read them, and a change to anything but local names restarts the home network for a few seconds. | yes | `packages/router/src/jobs/name_lookup/upstream.rs` |
| systemd-resolved, DNS over TLS upstream | `resolved-dot` | Nobody between the router and the servers can read or change the questions; the servers you choose see them all, the clock must be set before anything resolves, a server without TLS breaks every lookup, and changes restart the resolver. | yes | `packages/router/src/jobs/name_lookup/resolved_dot.rs` |

| Key | Label | Kind | Default | First start (recorded board) | Level | From | What it does |
|---|---|---|---|---|---|---|---|
| `servers` | Name servers to ask | list, up to 4 lines | (empty) | as default | basic | job | One per line: the server's address, and its name if you like (DNS over TLS needs the name). Leave empty to use the servers of your internet connection. |
| `local_names` | Local names | list, up to 256 lines | (empty) | as default | basic | job | One per line: a name and the address it stands for. Each also answers as name.home.arpa. |
| `rebinding_protection` | Refuse names that point inside the home | on or off | `off` | `on` | basic | job | Drops answers from the internet that point at a private address, so a web page cannot use a name to reach the router or your devices. |
| `rebinding_exceptions` | Domains allowed to point inside | list, up to 32 lines | (empty) | `ts.net` | advanced | job | One domain per line whose answers may point at private addresses on purpose (a company VPN, Tailscale's ts.net). |
| `domain_servers` | Servers for one domain | list, up to 16 lines | (empty) | as default | basic | job | One per line: a domain and the server that answers for it, like a company's over a tunnel. Questions for it go to that server in plain DNS, never to the servers above. |
| `records` | Other records | list, up to 64 lines | (empty) | as default | basic | job | One per line, for names in the local domain: cname, another name for a local name; mx, where mail for a domain goes; srv, which computer and door offer a service; txt, a note on a name. |
| `dnssec` | Check signatures (DNSSEC) | on or off | `off` | as default | basic | job | Answers from signed domains must carry a valid signature, or they are refused, so nobody on the way can forge them. It needs the right time and servers that pass signatures on; if they do not, every name fails. |
| `forced_dns` | Send every name question to the router | on or off | `off` | as default | basic | job | A device on any home network (the guest network too) that asks its own name server (a television asking 8.8.8.8) gets the router's answer instead, so local names, the blocklist and encrypted DNS apply to it too. Over IPv6 such a question is refused, so the device asks again over IPv4. |
| `refuse_dns_over_tls` | Refuse encrypted DNS on port 853 | on or off | `off` | as default | advanced | job | Devices that try encrypted DNS of their own on port 853 are refused and fall back to the router. Encrypted DNS over HTTPS uses port 443 like every web page and cannot be refused this way. |
| `local_domain` | Local domain | text, up to 253 bytes | `home.arpa` | as default | advanced | job | The domain your local names live under. home.arpa is made for this (RFC 8375). |
| `names_remembered` | Names remembered | number, from 0 to 10000 names | `150` | as default | advanced | job | How many answers the router keeps, so the next device asking gets them at once. 0 remembers nothing. dnsmasq's own default is 150 and its hard limit 10000; with its own signature checks (DNSSEC) on, at least 150. |
| `most_servers` | Most servers | number, from 1 to 16 servers | `4` | as default | advanced | job | How many name servers the server list may hold. |
| `most_local_names` | Most local names | number, from 1 to 4096 names | `256` | as default | advanced | job | How many local names the list may hold. |
| `most_rebinding_exceptions` | Most rebinding exceptions | number, from 1 to 1024 domains | `32` | as default | advanced | job | How many domains may be let through the rebinding protection. |
| `most_domain_servers` | Most servers for one domain | number, from 1 to 256 lines | `16` | as default | advanced | job | How many lines the list of servers for one domain may hold. |
| `most_records` | Most other records | number, from 1 to 1024 records | `64` | as default | advanced | job | How many lines the list of other records (CNAME, MX, SRV, TXT) may hold. |
| `way` | Way | choice: `upstream`, `resolved-dot` | `upstream` | as default | advanced | every way (handover) | Which program does this job. Choosing another makes one plan: the work of the way in use comes off, the new way's goes on, and if you do not press Keep in time, all of it goes back. |

### Blocklist (`blocklist`)

- **Expert term:** DNS sinkhole (dnsmasq hosts files answering 0.0.0.0 and ::), fetched lists, allowlist, per-device exemptions
- **Issue it solves:** Names on a list get "no such place", so ads, trackers and dangerous sites don't load.
- **Code:** `packages/router/src/jobs/blocklist/mod.rs`; **chapter:** [blocklist.md](../manual/blocklist.md)
- **From wickd:** at restart: firewall table `/etc/wick/nftables/wick_blocklist.nft` loaded again at boot
- **Numbers it reports:** `names_blocked`, `lists_in_use`, `turned_away_today`, `blocklist_bytes`, `allowed_names`, `exempt_devices`

| Way | Id | Trade-off | Hands over | File |
|---|---|---|---|---|
| the home network's dnsmasq, a hosts file of blocked names | `dnsmasq-hosts` | Every device at home is covered at once and nothing extra runs; it cannot see devices that use their own encrypted DNS or fixed addresses, a change to a wildcard list restarts the home network, and lists are fetched again only when the owner, or a schedule the owner approved, asks. | no | `packages/router/src/jobs/blocklist/dnsmasq_hosts.rs` |

| Key | Label | Kind | Default | First start (recorded board) | Level | From | What it does |
|---|---|---|---|---|---|---|---|
| `list_stevenblack` | Ads, trackers and malware (large list) | on or off | `off` | as default | basic | job | Blocks ads and trackers. Kept by Steven Black (github.com/StevenBlack/hosts). Usually about 80616 names (2403 KiB). Licence: MIT for the repository; it merges lists that keep their own terms, some of them for non-commercial use only. Fetched from raw.githubusercontent.com when you apply. |
| `list_oisd_small` | Ads and trackers (small list) | on or off | `off` | as default | basic | job | Blocks ads and trackers. Kept by Stephan van Ruth (oisd.nl). Usually about 63734 names (1220 KiB). Licence: GPL-3.0 (linked from the list's own header; the web site states no other terms). Fetched from small.oisd.nl when you apply. |
| `list_hagezi_light` | Ads and trackers (light list) | on or off | `off` | as default | basic | job | Blocks ads and trackers. Kept by HaGeZi (github.com/hagezi/dns-blocklists). Usually about 80907 names (1600 KiB). Licence: GPL-3.0 (the repository's LICENSE, linked from every list's header). Fetched from cdn.jsdelivr.net when you apply. |
| `list_phishing_army` | Phishing sites | on or off | `off` | as default | basic | job | Blocks phishing and malware. Kept by Phishing Army, a community project (phishing.army). Usually about 146966 names (3123 KiB). Licence: free to use, with no added restriction for people or organisations (its Usage and licensing page); it is built from PhishTank, OpenPhish, CERT.PL and others, whose own terms may differ for commercial use; its generator is GPL-3.0. Fetched from phishing.army when you apply. |
| `list_hagezi_fake` | Scams and fake shops | on or off | `off` | as default | basic | job | Blocks scams and fake shops. Kept by HaGeZi (github.com/hagezi/dns-blocklists). Usually about 10717 names (184 KiB). Licence: GPL-3.0 (the repository's LICENSE, linked from every list's header). Fetched from cdn.jsdelivr.net when you apply. |
| `list_oisd_nsfw_small` | Adult sites | on or off | `off` | as default | basic | job | Blocks adult sites. Kept by Stephan van Ruth (oisd.nl). Usually about 17343 names (243 KiB). Licence: GPL-3.0 (linked from the list's own header; the web site states no other terms). Fetched from nsfw-small.oisd.nl when you apply. |
| `list_hagezi_gambling_mini` | Gambling sites | on or off | `off` | as default | basic | job | Blocks gambling. Kept by HaGeZi (github.com/hagezi/dns-blocklists). Usually about 54164 names (931 KiB). Licence: GPL-3.0 (the repository's LICENSE, linked from every list's header). Fetched from cdn.jsdelivr.net when you apply. |
| `list_hagezi_doh` | Ways around this filter (encrypted DNS servers) | on or off | `off` | as default | basic | job | Blocks encrypted DNS servers (a way around the blocklist). Kept by HaGeZi (github.com/hagezi/dns-blocklists). Usually about 3609 names (70 KiB). Licence: GPL-3.0 (the repository's LICENSE, linked from every list's header). Fetched from cdn.jsdelivr.net when you apply. |
| `own_lists` | Lists of your own (by address) | list, up to 4 lines | (empty) | as default | advanced | job | One address per line, like https://lists.example.org/ads.txt: a list in hosts format (0.0.0.0 name) or one name per line, fetched over HTTPS when you apply, its names blocked exactly. Only addresses on the internet, by name: the name is looked up first, and the list is fetched only from an address on the internet (never the router or a device at home), so a list added now is fetched at the next Apply. Changing it is high impact, so an agent's change waits for your approval: the router fetches from the site you name, which learns its address. |
| `allow` | Names to allow | list, up to 500 lines | (empty) | as default | advanced | job | One name per line. It, and every name under it, is never blocked. Changing it is high impact, so an agent's change waits for your approval. |
| `block` | Names to block | list, up to 500 lines | (empty) | as default | advanced | job | One name per line, blocked whatever the lists say (unless it is also allowed). Changing it is high impact, so an agent's change waits for your approval. |
| `exempt` | Devices that skip the blocklist | list, up to 500 lines | (empty) | as default | basic | job | One device per line, by its hardware address (02:00:00:00:00:0d). Its name questions to the router go to the servers below instead, so nothing is blocked for it. Its IPv6 questions skip the lists only when an IPv6 server is named too; its local names (printer.home.arpa) then do not answer. |
| `exempt_server` | Name server for those devices | text, up to 15 bytes | (empty) | as default | basic | job | Where a device that skips the blocklist gets its answers (9.9.9.9 is Quad9). Needed when a device is listed above. |
| `exempt_server_ipv6` | IPv6 name server for those devices | text, up to 39 bytes | (empty) | as default | basic | job | When the router hands out IPv6, devices ask it for names over IPv6 too. Name an IPv6 server (2620:fe::fe is Quad9) and those questions skip the lists as well; leave it empty and they still get the lists. Only when the home has IPv6 addresses from your internet provider: from private ones (fd00::/8) the server could not answer. |
| `count_turned_away` | Count what is turned away | on or off | `off` | as default | basic | job | On: dnsmasq writes every name question every device asks into the router's system journal, and this page counts the ones the blocklist turned away today. That diary says who asked for what: anyone who can read the journal (root, the adm group) can see it until the journal rotates. Turning it on or off restarts the home network. |
| `answer_on_tailscale` | Ad block everywhere through Tailscale | on or off | `off` | as default | basic | job | On: the router's name server also answers on its Tailscale address, never on the uplink. Then, in the Tailscale admin console (DNS), add that address as a name server and turn on Override local DNS: every phone and laptop on your tailnet gets the blocklist on any network. Only name questions reach the router; their other traffic does not. Turning it on or off restarts the home network. Only while the home network is the only one. |
| `top_names` | Show the names turned away most | on or off | `off` | as default | basic | job | On (with counting on): the page lists the ten names turned away most today. Never which device asked. |
| `pause` | Pause blocking | choice: `keep`, `5`, `30`, `60`, `resume` | `keep` | as default | basic | job | Lets every name through for a while, for a site the lists break. Every device's name questions go to the name server below instead of the router, so it must be set; local names (printer.home.arpa) do not answer meanwhile. Blocking comes back by itself. Changing it is high impact. |
| `fetch_now` | Fetch the chosen lists again now | on or off | `off` | as default | basic | job | Downloads every chosen list again in this plan. Use the new copies with the next Apply, or with "Use the downloaded lists now". |
| `use_downloaded` | Use the downloaded lists now | on or off | `off` | as default | basic | job | Writes the blocked names from the lists downloaded last, even if nothing seems to have changed. A schedule can fetch with one line and use what it fetched with a later one. |
| `largest_download_kib` | Largest list download | number, from 64 to 65536 KiB | `4096` | as default | advanced | job | A list bigger than this is not downloaded (curl stops at this size). |
| `most_list_text_kib` | Most list text held | number, from 256 to 65536 KiB | `12288` | as default | advanced | job | The most the chosen lists may come to together, as downloaded (before a download, as the catalogue says they usually are). The default fits every list this page offers chosen together (about 9,800 KiB; the biggest, Phishing Army, is about 3,100 KiB). wickd itself never holds the lists: a short summary and the build read them, each in a process of its own that ends when it is done, and this limit bounds what those read at once. A list you turn off has its download removed. |
| `fetch_seconds` | Longest a download may take | number, from 5 to 300 seconds | `15` | as default | advanced | job | A download still running after this long is stopped and the old list stays in use. wickd's own command time limit (20 s unless changed) also applies. |
| `most_blocked_names` | Most blocked names | number, from 1000 to 2000000 names | `500000` | as default | advanced | job | The most names the blocklist may hold, counted after the chosen lists are joined: a name on two lists counts once, and a name a wildcard list already covers with its parent is left out. dnsmasq keeps every name in its own memory, about 24 bytes in each of the two files it reads (one for IPv4 answers, one for IPv6): 500,000 names take about 24 MB of dnsmasq's memory, 2,000,000 about 96 MB. The default fits every list this page offers chosen together (about 457,000 names before joining). |
| `most_own_names` | Most names in your own lists | number, from 1 to 2000 names | `500` | as default | advanced | job | How many names your allow list and your block list may each hold. The whole form is at most request_limit_kib (64 KiB unless changed), about three thousand names. |
| `most_own_lists` | Most lists of your own | number, from 1 to 16 lists | `4` | as default | advanced | job | How many lists you may add by their address. Each is fetched from its site like the others, and adds its names to the blocked list. |
| `query_lines_read` | Diary lines read for the count | number, from 1000 to 50000 lines | `20000` | as default | advanced | job | With counting on, how many of today's newest dnsmasq lines the page reads (each question writes two or three). More lines count further back into the day; the page says when the count stops short of midnight. |

### Hosting (`hosting`)

- **Expert term:** local service names (home.arpa A/AAAA records), dynamic DNS over HTTPS (DuckDNS, deSEC), reach from outside compared
- **Issue it solves:** Give a service at home a name and a way to reach it.
- **Code:** `packages/router/src/jobs/hosting/mod.rs`; **chapter:** [hosting.md](../manual/hosting.md)
- **From wickd:** at restart: kept by the machine across a restart
- **Numbers it reports:** `services_named`, `names_taken`, `doors_open`, `behind_another_router`, `private_roads_in`

| Way | Id | Trade-off | Hands over | File |
|---|---|---|---|---|
| NetworkManager's dnsmasq for names, curl for the public name | `nm-dnsmasq-curl` | Names work at home with nothing extra running, and the public name needs only curl; the update runs when you apply (not by itself yet), and the provider learns your address. | no | `packages/router/src/jobs/hosting/nm_dnsmasq_curl.rs` |

| Key | Label | Kind | Default | First start (recorded board) | Level | From | What it does |
|---|---|---|---|---|---|---|---|
| `services` | Services at home | list, up to 64 lines | (empty) | as default | basic | job | One per line: a name, the device's address and the service's door (port). The name works at home only. |
| `provider` | Public name provider | choice: `none`, `duckdns`, `desec`, `dyndns2`, `custom` | `none` | as default | basic | job | Who keeps a public name pointing at your home's internet address. The provider learns your address each time it is updated. |
| `public_name` | Public name | text, up to 253 bytes | (empty) | as default | basic | job | The whole name, like myhome.duckdns.org or myhome.dedyn.io. |
| `user_name` | Provider user name | text, up to 128 bytes | (empty) | as default | basic | job | The user name the provider gave you (No-IP: your account's e-mail; Hurricane Electric: the name itself). Only for a dyndns2 server or your own update address. |
| `update_server` | Update server | text, up to 253 bytes | (empty) | as default | basic | job | Only for a dyndns2 server: its name, like dynupdate.no-ip.com, api.dynu.com or dyn.dns.he.net. |
| `update_address` | Update address | text, up to 200 bytes | (empty) | as default | basic | job | Only for your own update address: https://, then the provider's address with {name} where the public name goes. Never a secret in it: the token is sent as the password. |
| `ipv6_record` | IPv6 record | on or off | `off` | as default | basic | job | Also point the name at the router's own IPv6 address: a second request goes over IPv6, and the provider takes the address it came from. Only for a service the router itself runs, behind a door you opened on the gatekeeper: home devices are reached through IPv4 doors. |
| `token` | Provider token | secret, up to 128 bytes, never shown | (none) | (none) | basic | job | The token the provider gave you. Leave empty to keep the one saved. |
| `update_now` | Send an update now | on or off | `off` | as default | basic | job | Tells the provider your home's address in this plan. The update server's name is looked up first, so a provider set just now is updated at the next Apply. |
| `most_services` | Most services | number, from 1 to 1024 services | `64` | as default | advanced | job | How many named services the list may hold. |
| `update_seconds` | Longest an update may take | number, from 5 to 120 seconds | `15` | as default | advanced | job | A public-name update still running after this long is stopped. wickd's own command time limit (20 s unless changed) also applies. |
| `wait_after_trouble_seconds` | Wait after the provider's trouble | number, from 600 to 86400 seconds | `1800` | as default | advanced | job | After the provider answers that it has trouble of its own (911, dnserr), no update is sent until this long has passed. No-IP asks for 30 minutes, Dynu for 10. |

### Road map (`road-map`)

- **Expert term:** Routing tables and static routes (ip route; RFC 1812 forwarding)
- **Issue it solves:** For each destination, which way out a packet goes.
- **Code:** `packages/router/src/jobs/road_map/mod.rs`; **chapter:** [road-map.md](../manual/road-map.md)
- **From wickd:** at restart: planned again after the network is up (roads added with ip route live in the kernel)
- **Numbers it reports:** `roads`, `roads_out`, `road_maps`

| Way | Id | Trade-off | Hands over | File |
|---|---|---|---|---|
| iproute2 (ip route) | `iproute2` | Takes effect at once with nothing extra installed; the kernel forgets added roads when the router restarts. | no | `packages/router/src/jobs/road_map/iproute2.rs` |

| Key | Label | Kind | Default | First start (recorded board) | Level | From | What it does |
|---|---|---|---|---|---|---|---|
| `roads` | Roads you added | list, up to 64 lines | (empty) | as default | basic | job | One road per line. Where it goes, then (if needed) via which next router, out through which connection, its cost and its table. The expert words dev and metric work too. |
| `may_change_internet_road` | Allow changing the road to the internet | on or off | `off` | as default | advanced | job | Off keeps the road to the internet (the default road the uplink made) safe from a typo. Turn it on only if you mean to change it. |
| `most_roads` | Most roads you can add | number, from 1 to 1024 roads | `64` | as default | advanced | job | How many roads the list of added roads may hold. |
| `rows_shown` | Roads shown per table | number, from 10 to 5000 roads | `200` | as default | advanced | job | A router with a very large table (a full internet table) would make the page huge; show at most this many roads per table. |

### Road rules (`road-rules`)

- **Expert term:** Policy routing: ip rule priorities, selectors (from, to, iif, fwmark) and tables (RPDB)
- **Issue it solves:** Pick a different road map by who is sending or what kind of traffic it is.
- **Code:** `packages/router/src/jobs/road_rules/mod.rs`; **chapter:** [road-rules.md](../manual/road-rules.md)
- **From wickd:** at restart: planned again after the network is up (ip rules live in the kernel); needs the guard for: rules that match mark road 1 to 7 (the gatekeeper marks that traffic)
- **Numbers it reports:** `rules_on_machine`, `rules_owned`, `road_maps_with_roads`, `roads_marked`, `source_check`

| Way | Id | Trade-off | Hands over | File |
|---|---|---|---|---|
| iproute2 (ip rule) | `iproute2-rules` | Takes effect at once with nothing extra installed, and matches by sender, destination, arriving interface or firewall mark; the kernel forgets the rules when the router restarts. | no | `packages/router/src/jobs/road_rules/iproute2_rules.rs` |

| Key | Label | Kind | Default | First start (recorded board) | Level | From | What it does |
|---|---|---|---|---|---|---|---|
| `rules` | Your road rules | list, up to 64 lines | (empty) | as default | basic | job | One rule per line: its number (lower is read first), what it matches (from, to, in, mark), which road map to use, and "else block" to stop the traffic when that map has no road. |
| `first_rule_number` | First rule number wick may use | number, a priority from 1 to 32765 | `10000` | as default | advanced | job | wick's road rules use numbers from here to the last one below, and never any other: the kernel's own rules (0, 32766, 32767) and other programs' (Tailscale: 5210 to 5270) stay theirs. |
| `last_rule_number` | Last rule number wick may use | number, a priority from 1 to 32765 | `19999` | as default | advanced | job | The end of wick's own range of rule numbers. |
| `most_rules` | Most road rules | number, from 1 to 1024 rules | `64` | as default | advanced | job | How many rules the list may hold. |

### Load balancing (`load-balancing`)

- **Expert term:** Multi-WAN: failover by route metric; per-flow sharing over weighted ECMP next hops, never per packet
- **Issue it solves:** Spread traffic over several uplinks, and stop using one that fails.
- **Code:** `packages/router/src/jobs/load_balancing/mod.rs`; **chapter:** [load-balancing.md](../manual/load-balancing.md)
- **From wickd:** at restart: planned again after the network is up (the shared road, each uplink's road back and the multipath hash setting live in the kernel)
- **Numbers it reports:** `possible_uplinks`, `uplinks_connected`, `uplinks_with_road`, `road_in_use`

| Way | Id | Trade-off | Hands over | File |
|---|---|---|---|---|
| Route costs through NetworkManager | `route-metric` | Simple and built from what is there: failover happens in the kernel the moment a link goes down, and a shared road skips that uplink at once (sharing turns on the kernel's ignore_routes_with_linkdown), with nothing to install; an uplink whose link stays up while its internet is dead is taken out by the next plan its health checks lead to, not by the kernel, and a shared road must be planned again when an uplink's next router changes. | no | `packages/router/src/jobs/load_balancing/route_metric.rs` |

| Key | Label | Kind | Default | First start (recorded board) | Level | From | What it does |
|---|---|---|---|---|---|---|---|
| `uplinks` | Uplinks, preferred first | list, up to 8 lines | (empty) | as default | basic | job | One uplink per line, the one you prefer first, like wlx020000000a90 then end0. With sharing on, "weight 3" gives an uplink three shares of the new conversations. Empty leaves the order as NetworkManager chose it. |
| `share` | Share new conversations | on or off | `off` | as default | advanced | job | Off: the first uplink carries everything and the next ones wait as spares. On: new conversations are spread over every uplink by weight; each one stays on its road. Needs two uplinks that work now. |
| `check_uplinks` | Check each uplink's internet | on or off | `off` | as default | basic | job | When on, each time this page is looked at the router asks the check address once through each uplink, to show which ones really reach the internet. That address learns the router's public addresses. |
| `check_address` | Uplink check address | text, up to 200 bytes | `http://connectivitycheck.gstatic.com/generate_20` ... | as default | advanced | job | The web address each check asks; it must answer "204, no content". |
| `first_uplink_cost` | Cost of the first uplink | number, a metric from 1 to 30000 | `100` | as default | advanced | job | The route cost (metric) the uplink you prefer gets. The kernel uses the road with the lowest cost. |
| `uplink_cost_step` | Cost added for each next uplink | number, a metric from 1 to 10000 | `100` | as default | advanced | job | The second uplink costs this much more than the first, the third twice as much more, and so on. |
| `shared_road_cost` | Cost of the shared road | number, a metric from 1 to 30000 | `50` | as default | advanced | job | When sharing is on, the one road over every uplink gets this cost. It must be lower than every uplink's own, so it is used first while it exists. |
| `uplink_check_seconds` | Longest each uplink check waits | number, from 1 to 15 seconds | `5` | as default | advanced | job | How long the internet check through each uplink waits for an answer. |
| `first_uplink_table` | Table of the first uplink | number, a table number from 100 to 240 | `201` | as default | advanced | job | With two or more uplinks, each gets a routing table of its own holding only its road out: the first uplink's has this number, the next one more. Pick numbers no other program uses (Tailscale uses 52; 253 to 255 are the kernel's own). |
| `first_source_rule` | Rule number of the first uplink's road back | number, a rule number from 5300 to 9900 | `9001` | as default | advanced | job | Each uplink's road rule (from its own address, use its own table) has this number, the next uplink one more. It must come after Tailscale's rules (5210 to 5270) and before the road rules page's own (10000 and up). |

### Traffic shaping (`traffic-shaping`)

- **Expert term:** SQM: CAKE or HTB + fq_codel on the uplink, ingress through IFB (RFC 8289, RFC 8290)
- **Issue it solves:** Keeps the line from clogging so calls and games stay smooth while big downloads run.
- **Code:** `packages/router/src/jobs/traffic_shaping/mod.rs`; **chapter:** [traffic-shaping.md](../manual/traffic-shaping.md)
- **From wickd:** at restart: planned again after the network is up (tc queues live in the kernel); watched once a minute
- **Numbers it reports:** `uplink_queue`, `shaping`, `upload_shaped_to`, `download_shaped_to`, `device_caps`, `kernel_parts_missing`

| Way | Id | Trade-off | Hands over | File |
|---|---|---|---|---|
| CAKE | `cake` | The best result with the fewest knobs: fair between home devices, and it counts each line type's overhead itself; it needs the kernel's sch_cake module. | yes | `packages/router/src/jobs/traffic_shaping/cake.rs` |
| HTB with fq_codel | `htb-fq-codel` | Works on any kernel with the long-standing HTB and fq_codel modules; fair between connections rather than between home devices, and it cannot count VDSL's PTM overhead exactly. | yes | `packages/router/src/jobs/traffic_shaping/htb_fq_codel.rs` |

| Key | Label | Kind | Default | First start (recorded board) | Level | From | What it does |
|---|---|---|---|---|---|---|---|
| `download_kbit` | Download speed | number, from 0 to 10000000 kbit/s | `0` | as default | basic | job | A little below the download speed you measured, about nine tenths of it. 0 leaves downloads alone. |
| `upload_kbit` | Upload speed | number, from 0 to 10000000 kbit/s | `0` | as default | basic | job | A little below the upload speed you measured, about nine tenths of it. 0 leaves uploads alone. |
| `link` | Line type | choice: `ethernet`, `atm`, `ptm` | `ethernet` | as default | advanced | job | Ethernet for cable, fibre and Wi-Fi uplinks; ATM for ADSL; PTM for VDSL. |
| `limits` | Device speed limits | list, up to 64 lines | (empty) | as default | basic | job | One device a line: its address, then its download and upload limit in kbit/s (0: none), like 10.77.0.50 20000 5000. Give the device a fixed address first. |
| `priorities` | Priority rules | list, up to 64 lines | (empty) | as default | basic | job | One rule a line: voice, video or bulk, then a device's address or a door (udp 3478-3481). Voice and video go first; bulk waits. They sort uploads only: downloads are queued as they arrive, before the router labels them. |
| `overhead_bytes` | Bytes added per packet | number, from 0 to 256 bytes | `0` | as default | advanced | job | What the line adds to every packet on the way (PPPoE, VLAN tags, ATM cells). 0: the line type's usual, as CAKE names it: Ethernet 38 (header, preamble, gap and checksum), ATM 48 (more than any ADSL line adds), PTM 30 (PPPoE over VDSL). Set it when you know the line's own (DOCSIS 18, PPPoA 10). A value too small shapes small packets too late. |
| `slowest_kbit` | Slowest speed allowed | number, from 64 to 100000 kbit/s | `256` | as default | advanced | job | The lowest speed this page accepts, so a typo cannot make the internet unusable. |
| `way` | Way | choice: `cake`, `htb-fq-codel` | `cake` | as default | advanced | every way (handover) | Which program does this job. Choosing another makes one plan: the work of the way in use comes off, the new way's goes on, and if you do not press Keep in time, all of it goes back. |
| `priority_classes` | Priority classes | choice: `four`, `three`, `one` | `three` | `four` | basic | cake | How many queues CAKE sorts traffic into by its priority label: four puts calls and video before downloads and bulk last. |

### Gatekeeper (`gatekeeper`)

- **Expert term:** Stateful zone firewall (nftables, inet family; RFC 6092, RFC 4890)
- **Issue it solves:** Decides which traffic may come in, go out, or pass through.
- **Code:** `packages/router/src/jobs/gatekeeper/mod.rs`; **chapter:** [gatekeeper.md](../manual/gatekeeper.md)
- **From wickd:** at restart: the router's guard: `/etc/wick/nftables/wick_gatekeeper.nft` loaded over the first guard at boot
- **Numbers it reports:** `addresses_turned_away`, `presets_on`, `preset_drops_smb_stays_home`, `preset_drops_no_telnet_out`, `preset_drops_no_mail_from_devices`, `preset_drops_discovery_stays_home`, `preset_drops_names_only_through_router`, `preset_drops_no_ipv6_tunnels_out`

| Way | Id | Trade-off | Hands over | File |
|---|---|---|---|---|
| nftables: wick's own table | `nftables` | One table holds IPv4 and IPv6 alike and loads in one step, and every rule says why it is there; other programs' tables (NetworkManager, Docker, Tailscale) still apply beside it, and reading the live rules needs root. | no | `packages/router/src/jobs/gatekeeper/nftables.rs` |

| Key | Label | Kind | Default | First start (recorded board) | Level | From | What it does |
|---|---|---|---|---|---|---|---|
| `on` | Gatekeeper on | on or off | `off` | as default | basic | job | On: the router guards its own doors with the zones below. Off: wick loads no firewall of its own. |
| `home` | Home connections | text, up to 256 bytes | (empty) | `br-wick` | basic | job | The family's networks, by connection name, separated by spaces (br-wick). Devices here may reach the router and the internet. |
| `uplink` | Uplink connections | text, up to 256 bytes | (empty) | `wlx020000000a90` | basic | job | The connections to the internet (the hotel Wi-Fi adapter, a cable). Strangers knocking here are turned away. |
| `tunnel` | Tunnel connections | text, up to 256 bytes | (empty) | `tailscale0` | basic | job | Private roads from far away (tailscale0, wg0). Devices on them may reach the router's services, but not SSH or this page unless the next list names them. |
| `admin_tunnels` | Tunnels that may reach the admin doors | text, up to 256 bytes | (empty) | `tailscale0` | basic | job | Tunnel connections whose devices may reach SSH and this page (tailscale0). A WireGuard phone that is lost should not get your admin page, so list a tunnel here only if you mean it. |
| `guest` | Guest connections | text, up to 256 bytes | (empty) | as default | basic | job | Visitors' networks (br-guest). Guests get an address, names and the internet, nothing else. |
| `containers` | Container connections | text, up to 256 bytes | (empty) | `docker0 br-a64306831755 br-aee2f3cc9290` | basic | job | Docker's networks (docker0, br-...). Containers reach the internet, never the router or the home. |
| `open_doors` | Doors open to the internet | list, up to 64 lines | (empty) | as default | basic | job | Doors on the router itself that strangers may knock on, one per line. The admin doors (SSH, this page) never open. |
| `answer_pings` | Answer pings from the internet | on or off | `off` | `on` | basic | job | On: the router says "I am here" when someone pings it, which helps tell whether the line works. |
| `ipsec_to_home` | Let IPsec reach home devices over IPv6 | on or off | `off` | `on` | basic | job | On: a home device with its own IPv6 address can take a VPN (IPsec) connection from outside, as RFC 6092 asks of a home router. Off: only the doors you open below get through. |
| `tunnel_to_home` | Tunnel devices may reach home devices | on or off | `off` | as default | basic | job | On: from far away over the tunnel you can reach the printer or a camera at home, not only the router. |
| `tunnel_to_uplink` | Tunnel devices may use the uplink | on or off | `off` | as default | basic | job | On: a tunnel device may send its internet traffic out through this router's uplink (a Tailscale exit node). |
| `knocks` | Strangers' knocks | choice: `reject`, `drop` | `reject` | as default | advanced | job | Answer "closed" (quick for honest mistakes) or say nothing (gives scanners less to learn). Either way nobody gets in. |
| `zones` | Other zones | list, up to 64 lines | (empty) | as default | basic | job | More networks, each a zone of its own (a VLAN's bridge, a second guest network, cameras): a name, how it behaves (home; guest; or isolated, for cameras and smart plugs: the internet only, never the other networks, from the router only an address and names), then its connections. Rules below can name it. |
| `forward_rules` | Rules for traffic passing through | list, up to 64 lines | (empty) | as default | basic | job | Small rules on top of the zones, read in order; the first that fits decides. From and to are a zone, an address or network, @ and a list's name, or any; from may also be a device's hardware address (both its IPv4 and IPv6). |
| `mark_rules` | Roads by port or protocol | list, up to 64 lines | (empty) | as default | basic | job | Send some traffic down another road: this puts road mark 1 to 7 on it, and a rule on the Road rules page (mark road 2) picks the road map. "only wg0" drops it if it would leave any other way (a kill switch). From may be a device's hardware address (02:00:00:00:00:0d), which marks its IPv4 and IPv6 alike. |
| `address_lists` | Address lists | list, up to 64 lines | (empty) | as default | basic | job | Lists of addresses and networks, by name, for the rules above (@name) and for turning away. |
| `feeds` | Downloaded address lists | list, up to 64 lines | (empty) | as default | basic | job | Lists the router downloads from an address you name (a country's networks, a list of known attackers), one address or network per line. Checked line by line before use. The site's name is looked up first and the list fetched only from an address on the internet, so a list named now is downloaded at the next Apply. |
| `blocked_lists` | Lists to turn away | text, up to 256 bytes | (empty) | as default | basic | job | Address lists, by name and separated by spaces, whose addresses the router never talks to through the uplink, either way. |
| `known_spamhaus_drop` | Turn away Spamhaus DROP (IPv4): stolen and criminal networks | on or off | `off` | as default | basic | job | Kept by The Spamhaus Project (spamhaus.org). Usually about 1756 networks (46 KiB). Licence: free for everyone, any size or kind of user, with credit to The Spamhaus Project; keep its copyright line with the data; download at most once a day, never twice within an hour (its DROP page and FAQ). Downloaded and checked like your own lists; the router never fetches it more often than once every 1 hour(s). |
| `known_spamhaus_dropv6` | Turn away Spamhaus DROPv6 (IPv6): stolen and criminal networks | on or off | `off` | as default | basic | job | Kept by The Spamhaus Project (spamhaus.org). Usually about 90 networks (3 KiB). Licence: free for everyone, any size or kind of user, with credit to The Spamhaus Project; keep its copyright line with the data; download at most once a day, never twice within an hour (its DROP page and FAQ). Downloaded and checked like your own lists; the router never fetches it more often than once every 1 hour(s). |
| `preset_smb_stays_home` | Preset: Windows file sharing stays at home | on or off | `off` | as default | basic | job | File sharing (SMB) and its old name service (NetBIOS) are for the home only. Sent to the internet they hand the device's login fingerprint (an NTLM hash) to whoever answers, and worms like WannaCry (2017) spread over door 445. What might break: Opening a file share on a server across the internet without a tunnel (an office server, cloud file shares on door 445). Use the tunnel instead. |
| `preset_no_telnet_out` | Preset: No telnet logins to the internet | on or off | `off` | as default | basic | job | Telnet sends names and passwords as plain text anyone on the way can read, and worms like Mirai (2016) spread between cameras and routers over doors 23 and 2323. Nothing at home should log in to the internet that way. What might break: Looking after old equipment far away over telnet. Use SSH, or the tunnel. |
| `preset_no_mail_from_devices` | Preset: Devices do not send mail straight out (door 25) | on or off | `off` | as default | basic | job | Mail programs hand mail to their provider on door 587 or 465. A home device sending straight to door 25 is almost always a spam robot, and its mail would get the home's address listed as a spammer's. What might break: A mail server you run at home, or an old mail program set to door 25 (set it to 587). One device can be let through with a rule above: mail <its address> uplink tcp 25 accept. |
| `preset_discovery_stays_home` | Preset: Nobody on the internet answers the devices' "who is there?" | on or off | `off` | as default | basic | job | Devices find each other at home by calling out on the local network (SSDP and UPnP, NAT-PMP and PCP, mDNS, LLMNR). None of it should come from the internet: SSDP answers are used to multiply attacks (amplification), and the CallStranger flaw (CVE-2020-12695) lets a stranger misuse a device that answers. The uplink already turns new knocks away; this drops these first, quietly, even before a door you opened. What might break: Nothing at home should notice. A door you open on one of these doors stays shut while this is on (the check says so). |
| `preset_names_only_through_router` | Preset: Devices ask only the router for names | on or off | `off` | as default | basic | job | Then the blocklist and name lookup's choices apply to every device. With forced DNS on (Name lookup), plain questions to another server are already answered by the router; this refuses what is left: encrypted DNS on door 853 and IPv6 questions to other servers. A question a device asked of the router, which the router sent on (the blocklist's exempt devices), still passes. What might break: Without forced DNS, a device with a fixed name server (some televisions and streaming sticks ask 8.8.8.8) finds no names until it falls back to the router. DNS over HTTPS (door 443) is not stopped: no rule by door can tell it from a web page. |
| `preset_no_ipv6_tunnels_out` | Preset: No IPv6 tunnels around the gate | on or off | `off` | as default | basic | job | Some devices wrap IPv6 inside IPv4 (6to4 and 6in4 as protocol 41, Teredo on door 3544) to get an internet address of their own. What comes back through such a tunnel reaches the device past the gatekeeper's IPv6 rules. RFC 7123 asks networks that do not use these tunnels to filter them. What might break: An IPv6 tunnel you set up on purpose (a tunnel broker), and party chat on older Xbox consoles, which uses Teredo. |
| `log_drops` | Log what is turned away | on or off | `off` | as default | basic | job | On: the kernel writes a line, a few a minute at most, for each knock from the uplink and each packet a rule or the zones turn away; this page shows the newest. |
| `fetch_lists` | Download the address lists again now | on or off | `off` | as default | basic | job | Downloads every downloaded list again in this plan; the next Apply uses the new copies. |
| `tunnel_port` | The tunnel's own door | number, a UDP port from 0 to 65535 | `41641` | as default | advanced | job | The UDP door Tailscale listens on, opened on the uplink so other tunnel devices can reach this router directly. 0 keeps it closed; the tunnel then goes through Tailscale's relays, which is slower. |
| `icmp_per_second` | Most error and ping answers per second | number, from 1 to 100000 packets per second | `1000` | as default | advanced | job | How many error messages and pings from the uplink the router takes in each second; more are dropped, so nobody can flood it with them. firewall4 uses 1000. |
| `new_connections_per_second` | Most new connections per second from the uplink | number, from 1 to 100000 connections per second | `25` | as default | advanced | job | New connections from the internet to doors you opened, per second, before the rest are dropped (a SYN-flood shield). firewall4 uses 25. |
| `new_connections_burst` | Burst of new connections allowed | number, from 1 to 100000 connections | `50` | as default | advanced | job | How many new connections may arrive at once before the per-second limit starts. firewall4 uses 50. |
| `senders_counted` | Most senders counted at once | number, from 1024 to 1000000 senders | `65535` | as default | advanced | job | The new-connection limit from the uplink, and the open-connection limit for home devices, count each sender on its own, so one sender cannot use up everyone's share. This is how many senders each keeps count of at once; a sender past this many is let through uncounted. |
| `flood_sender_forgotten_after` | Seconds before a quiet sender is forgotten | number, from 1 to 3600 seconds | `60` | as default | advanced | job | A sender that opens no new connection for this long leaves the list of senders being counted, so the list never fills with old ones. |
| `most_connections_per_home_device` | Most connections one home device may hold to the router | number, from 16 to 65535 connections | `256` | as default | advanced | job | How many TCP connections one home device may have open to the router itself at once (its pages, names over TCP). More are refused at once, so one device cannot use up the router's room for everyone. A browser opens about six; traffic to the internet is not counted. |
| `logged_drops_per_minute` | Most logged drops per minute | number, from 1 to 600 lines per minute | `10` | as default | advanced | job | With logging on, at most this many lines a minute for each kind of drop; the rest are dropped without a line, so a flood cannot fill the log. The nftables wiki's example uses 10. |
| `log_lines_read` | Kernel log lines read | number, from 20 to 2000 lines | `200` | as default | advanced | job | How many of the newest kernel lines the page reads to find the logged drops. |
| `most_list_addresses` | Most addresses in all lists | number, from 100 to 150000 addresses | `20000` | as default | advanced | job | The most addresses and networks all address lists may hold together, typed and downloaded. Each costs about 20 bytes in the rules' file, which wickd writes at most answer_limit_kib (4096 KiB unless changed) of. |
| `largest_list_download_kib` | Largest address list download | number, from 16 to 4096 KiB | `1024` | as default | advanced | job | A downloaded list bigger than this is not downloaded (curl stops at this size). |
| `list_download_seconds` | Longest an address list download may take | number, from 5 to 120 seconds | `15` | as default | advanced | job | A download still running after this long is stopped, and the list in use stays as it was. |

### Door forwarding (`door-forwarding`)

- **Expert term:** Port forwarding (DNAT), DMZ host, NAT loopback (RFC 4787 REQ-9), IPv6 pinholes (RFC 6092)
- **Issue it solves:** A knock on one of the router's doors from outside is passed to one home device.
- **Code:** `packages/router/src/jobs/door_forwarding/mod.rs`; **chapter:** [door-forwarding.md](../manual/door-forwarding.md)
- **From wickd:** at restart: firewall table `/etc/wick/nftables/wick_doors.nft` loaded again at boot
- **Numbers it reports:** `doors_table`, `doors_open`, `ipv6_doors_open`, `every_other_knock`, `router_doors`

| Way | Id | Trade-off | Hands over | File |
|---|---|---|---|---|
| nftables: wick's own table | `nftables` | Exact and visible: every door is one rule with its name, in one table that loads in one step; every IPv4 door must point at a fixed address, and IPv6 doors open only once the gatekeeper honours their mark. | no | `packages/router/src/jobs/door_forwarding/nftables.rs` |

| Key | Label | Kind | Default | First start (recorded board) | Level | From | What it does |
|---|---|---|---|---|---|---|---|
| `doors` | Doors | list, up to 64 lines | (empty) | as default | basic | job | One door per line: a name, tcp, udp or both, the door number outside (or a range), the device's fixed address (with its own door number if it differs), and, if the door is only for some senders, their address or network. |
| `dmz` | Everything else to one device | text, up to 15 bytes | (empty) | as default | basic | job | The fixed address of one device that gets every knock no door takes. It then faces the whole internet: leave empty unless you must. |
| `hairpin` | Reach doors from home by the outside address | on or off | `off` | as default | advanced | job | On: a home device may use a door by the router's outside address too, as a friend outside would. Off: use the device's own address at home. |
| `pinholes` | IPv6 doors | list, up to 64 lines | (empty) | as default | basic | job | One door per line: a name, tcp, udp or both, the door number (or a range), and the device's own internet IPv6 address. Nothing is rewritten: the device answers on its own address. |
| `most_doors` | Most doors | number, from 1 to 1024 doors | `64` | as default | advanced | job | How many doors the list may hold. Every door is one more way in from the internet. |

### Address sharing (`address-sharing`)

- **Expert term:** Source NAT, masquerade (NAPT, RFC 3022); MSS clamping
- **Issue it solves:** Many home devices share the uplink's one address.
- **Code:** `packages/router/src/jobs/address_sharing/mod.rs`; **chapter:** [address-sharing.md](../manual/address-sharing.md)
- **From wickd:** at restart: firewall table `/etc/wick/nftables/wick_nat.nft` loaded again at boot
- **Numbers it reports:** `sharing_tables`, `uplinks_now`, `home_networks_now`, `tcp_remembered_for`

| Way | Id | Trade-off | Hands over | File |
|---|---|---|---|---|
| NetworkManager shared mode | `nm-shared` | Nothing to write: NetworkManager shares each network it runs in shared mode, by itself; nothing here can change it, and it never fixes the packet size. | yes | `packages/router/src/jobs/address_sharing/nm_shared.rs` |
| nftables: wick's own table | `wick-table` | You choose which networks share and can fix the packet size, in one table that loads in one step; it follows the uplink the roads use now, and the home network must not also be in NetworkManager's shared mode (both would share it). | yes | `packages/router/src/jobs/address_sharing/wick_table.rs` |

| Key | Label | Kind | Default | First start (recorded board) | Level | From | What it does |
|---|---|---|---|---|---|---|---|
| `share` | Share the uplink's address | on or off | `off` | `on` | basic | job | On: home devices reach the internet through the router's one outside address. Off cuts the whole home off the internet. |
| `networks` | Shared networks | text, up to 256 bytes | (empty) | `br-wick` | basic | job | The home networks whose devices share the address, by connection name, separated by spaces (br-wick). |
| `fix_packet_size` | Fix the packet size | on or off | `off` | as default | basic | job | On: the router tells each new connection the largest packet the uplink carries, so pages do not stall on lines with smaller packets (some DSL, tunnels). |
| `snat` | Rewriting rules | list, up to 32 lines | (empty) | as default | basic | job | For owners with more than one outside address: traffic from a home network leaves with the address you name instead of the uplink's own. One per line. |
| `one_to_one` | One-to-one addresses | list, up to 32 lines | (empty) | as default | basic | job | A whole outside address for one home device, both ways. Every door of that device is then open to the internet on that address. One per line. |
| `way` | Way | choice: `nm-shared`, `wick-table` | `nm-shared` | as default | advanced | every way (handover) | Which program does this job. Choosing another makes one plan: the work of the way in use comes off, the new way's goes on, and if you do not press Keep in time, all of it goes back. |

### Access rules (`access-rules`)

- **Expert term:** Per-device internet access by MAC address, with time windows (nftables meta day / meta hour)
- **Issue it solves:** Which devices may use the internet, and when.
- **Code:** `packages/router/src/jobs/access_rules/mod.rs`; **chapter:** [access-rules.md](../manual/access-rules.md)
- **From wickd:** at restart: firewall table `/etc/wick/nftables/wick_access.nft` loaded again at boot
- **Numbers it reports:** `rules_table`, `access_rules`, `sites_kept`, `devices_heard`, `at_an_admin_door`, `clock_for_rules`

| Way | Id | Trade-off | Hands over | File |
|---|---|---|---|---|
| nftables: wick's own table | `nftables` | The kernel enforces the rules by itself, even while wickd is stopped, for IPv4 and IPv6 alike; a device that changes its hardware address escapes its rule, and times follow the router's clock and time zone. | no | `packages/router/src/jobs/access_rules/nftables.rs` |

| Key | Label | Kind | Default | First start (recorded board) | Level | From | What it does |
|---|---|---|---|---|---|---|---|
| `rules` | Devices off the internet | list, up to 64 lines | (empty) | as default | basic | job | One rule per line: a name, the device's hardware (MAC) address, then always, or the days (daily, weekdays, mon-fri, sat,sun) and the time span. 21:00-07:00 runs past midnight. |
| `sites` | Sites kept from one device | list, up to 32 lines | (empty) | as default | basic | job | One line per device: a name, its hardware (MAC) address, then sites (example.com covers every name under it). Caught once the device looks the site up through the router. |
| `most_rules` | Most rules | number, from 1 to 1024 rules | `64` | as default | advanced | job | How many rules the list may hold. |
| `site_address_seconds` | How long a site's address is kept | number, from 600 to 604800 seconds | `86400` | as default | advanced | job | After a site is looked up, its addresses stay in the device's blocked set this long, then are forgotten until the next lookup. |

### Devices (`devices`)

- **Expert term:** Clients: neighbour table (ARP/NDP), Wi-Fi stations, DHCP leases; Wake-on-LAN
- **Issue it solves:** Who is connected, how, and how well.
- **Code:** `packages/router/src/jobs/devices/mod.rs`; **chapter:** [devices.md](../manual/devices.md)
- **From wickd:** at restart: kept by the machine across a restart
- **Numbers it reports:** `devices`, `devices_on_wifi`, `devices_on_cable`, `devices_private_address`, `devices_named`, `weakest_signal`, `neighbours_elsewhere`, `house_down`, `house_up`, `house_down_rate`, `house_up_rate`

| Way | Id | Trade-off | Hands over | File |
|---|---|---|---|---|
| Neighbour table, station list and leases | `neighbours` | Needs nothing extra and changes nothing but a wake-up packet when asked; a device that is asleep may be missing until it talks again. | no | `packages/router/src/jobs/devices/neighbours.rs` |

| Key | Label | Kind | Default | First start (recorded board) | Level | From | What it does |
|---|---|---|---|---|---|---|---|
| `wake` | Wake these devices now | list, up to 16 lines | (empty) | as default | basic | job | One hardware address a line. Apply sends each a wake-up packet on the home network; the device wakes if its network card is set to listen for one. Not remembered: it runs once. |
| `strong_signal_dbm` | Strong signal from | number, from -100 to 0 dBm | `-60` | as default | advanced | job | A Wi-Fi signal at or above this is called strong. Signals are negative numbers; closer to zero is stronger. |
| `weak_signal_dbm` | Weak signal below | number, from -100 to 0 dBm | `-70` | as default | advanced | job | A Wi-Fi signal below this is called weak: the device is far away or behind walls, and will be slow. |
| `most_devices_shown` | Most devices listed | number, from 16 to 10000 devices | `512` | as default | advanced | job | A flood of made-up devices must not make this page endless; list at most this many. |

### Usage (`usage`)

- **Expert term:** Bandwidth accounting: interface counters, per-device nftables set counters
- **Issue it solves:** How much each device or link sent and received.
- **Code:** `packages/router/src/jobs/usage/mod.rs`; **chapter:** [usage.md](../manual/usage.md)
- **From wickd:** at restart: firewall table `/etc/wick/nftables/wick_usage.nft` loaded again at boot
- **Numbers it reports:** `uplink_received`, `uplink_sent`, `devices_counted`, `most_by_one_device`, `conversations`, `conversation_table_full`

| Way | Id | Trade-off | Hands over | File |
|---|---|---|---|---|
| Per-device counters (nftables) | `nft-counters` | Counts each device as well as each connection, with nothing new to install; the counts live only in memory, start again at every load or restart, and are personal data. | yes | `packages/router/src/jobs/usage/nft_counters.rs` |
| Connection counters (ip -s link) | `link-counters` | Free and always there, and changes nothing; counts per connection only, never per device. | yes | `packages/router/src/jobs/usage/link_counters.rs` |

| Key | Label | Kind | Default | First start (recorded board) | Level | From | What it does |
|---|---|---|---|---|---|---|---|
| `count_devices` | Count each device | on or off | `off` | as default | basic | job | On: the router keeps one counter per device address, in its memory only. Who used how much is personal: turn it on only if the household agrees. |
| `networks` | Counted networks | text, up to 256 bytes | (empty) | `br-wick` | basic | job | The home networks whose devices are counted, by connection name, separated by spaces (br-wick). |
| `list_connections` | Show the connection list | on or off | `off` | as default | advanced | job | On: this page lists every conversation passing the router now: which device talks to which address. It is personal, so it is off until you turn it on; nothing is stored. Changing it is high impact, so an agent's change waits for your approval. |
| `snapshot` | Add the counters to the history now | on or off | `off` | as default | basic | job | Adds every connection's counters to the monthly history once. A timetable line on the Schedules page can do it each night. |
| `most_devices_counted` | Most device addresses counted | number, from 16 to 65536 addresses | `1024` | as default | advanced | job | How many device addresses the per-device table holds (IPv4 and IPv6 each). A device with several addresses takes several places; once full, new addresses are not counted (the page says so) and nobody's traffic is stopped. |
| `ipv6_forgotten_after_hours` | Forget a silent IPv6 address after | number, from 1 to 720 hours | `24` | as default | advanced | job | Phones and laptops make a new private IPv6 address every day. An IPv6 address that has sent and received nothing for this long leaves the per-device table, and its count with it, so new addresses always find a place. IPv4 addresses are kept. |
| `history_months` | Months of history kept | number, from 1 to 120 months | `13` | as default | advanced | job | How many months of the connections' counters the history keeps; each snapshot forgets what is older. |
| `most_connections_listed` | Most connections listed | number, from 10 to 5000 connections | `200` | as default | advanced | job | The connection list shows at most this many conversations, so a busy router still shows a short page. |
| `way` | Way | choice: `nft-counters`, `link-counters` | `nft-counters` | as default | advanced | every way (handover) | Which program does this job. Choosing another makes one plan: the work of the way in use comes off, the new way's goes on, and if you do not press Keep in time, all of it goes back. |

### Diagnostics (`diagnostics`)

- **Expert term:** ping (ICMP echo), tracepath (TTL, path MTU), DNS lookup, network doctor (default route, resolver, connectivity check, access point)
- **Issue it solves:** Tools to find out where a connection breaks.
- **Code:** `packages/router/src/jobs/diagnostics/mod.rs`; **chapter:** [diagnostics.md](../manual/diagnostics.md)
- **From wickd:** at restart: kept by the machine across a restart
- **Numbers it reports:** `checks_fine`, `checks_to_watch`, `checks_failing`, `last_tool_run`

| Way | Id | Trade-off | Hands over | File |
|---|---|---|---|---|
| ping, tracepath, resolvectl and the doctor's looks | `tools` | Uses the tools Ubuntu already has and changes nothing; it tests from the router, which may see the internet differently from a phone behind it. | no | `packages/router/src/jobs/diagnostics/tools.rs` |

| Key | Label | Kind | Default | First start (recorded board) | Level | From | What it does |
|---|---|---|---|---|---|---|---|
| `tool` | Tool | choice: `none`, `ping`, `trace`, `lookup` | `none` | as default | basic | job | What to run besides the network doctor. It runs each time this page is opened. |
| `target` | Place to test | text, up to 253 bytes | (empty) | as default | basic | job | A name like example.com or an address like 9.9.9.9. |
| `pings` | Pings sent | number, from 1 to 10 pings | `3` | as default | advanced | job | How many pings one run sends, one a second. |
| `ping_seconds` | Longest a ping run may take | number, from 1 to 15 seconds | `5` | as default | advanced | job | ping stops after this long, answered or not. wickd's own command time limit (20 s unless changed) also applies. |
| `most_hops` | Most hops traced | number, from 1 to 30 hops | `15` | as default | advanced | job | How far down the road a trace goes. Each silent hop costs time; wickd stops a trace after its command time limit. |

### Health checks (`health-checks`)

- **Expert term:** connectivity and service monitoring with up/down hysteresis (ping, TCP, HTTP, DNS, systemd units)
- **Issue it solves:** Repeated small tests that say whether a link or a service is up.
- **Code:** `packages/router/src/jobs/health_checks/mod.rs`; **chapter:** [health-checks.md](../manual/health-checks.md)
- **From wickd:** at restart: kept by the machine across a restart
- **Numbers it reports:** `checks_armed`, `checks_up`, `checks_down`, `checks_undecided`, `slowest_last_answer`, `most_lost_lately`, `most_jitter`, `results_written`

| Way | Id | Trade-off | Hands over | File |
|---|---|---|---|---|
| Native probes | `native-probes` | TCP, HTTP and DNS tests need no helper program and have exact time limits; they follow the main routing table. HTTPS, ping and service checks start a small program each time (curl, ping, systemctl): the build carries no TLS library. | no | `packages/router/src/jobs/health_checks/native.rs` |

| Key | Label | Kind | Default | First start (recorded board) | Level | From | What it does |
|---|---|---|---|---|---|---|---|
| `checks` | Checks | list, up to 16 lines | (empty) | as default | basic | job | One check per line: a name, what kind of test, and what to test. For example: internet ping 1.1.1.1, or wifi service hostapd@wlp3s0. |
| `test_every_seconds` | Test every | number, from 5 to 3600 seconds | `10` | as default | advanced | job | How often each check knocks. Shorter notices trouble sooner but sends more tests to the places you check. |
| `wait_for_answer_seconds` | Wait for an answer | number, from 1 to 30 seconds | `4` | as default | advanced | job | How long one whole test may take, from the first byte sent to the last byte read, before it counts as no answer. It must be shorter than "Test every". |
| `https_page_most_kib` | Most of a page an HTTPS check reads | number, from 1 to 4096 KiB | `64` | as default | advanced | job | An HTTPS check stops reading a page larger than this and judges its status alone. Its time is to the first byte of the answer, so a large page does not read as a slow server. |
| `down_after_failures` | Down after failures in a row | number, from 1 to 100 failures | `3` | as default | advanced | job | How many failed tests in a row mean the thing is down. Higher is calmer but slower to notice. |
| `up_after_successes` | Up after successes in a row | number, from 1 to 100 successes | `2` | as default | advanced | job | How many passed tests in a row mean the thing is working again. |
| `history_kept` | Results remembered per check | number, from 10 to 1000 results | `60` | as default | advanced | job | How many of each check's latest results are kept (in memory) and shown. Older ones are forgotten. |
| `most_checks` | Most checks | number, from 1 to 64 checks | `16` | as default | advanced | job | How many checks the list may hold. Every check sends a test every interval, so keep it modest. |
| `detail_minutes` | Full detail kept for | number, from 10 to 120 minutes | `60` | as default | advanced | job | How far back every single answer time is kept (in memory). The page's p50, p95 and p99 for the last hour are read from these. |
| `day_history_hours` | Day history covers | number, from 1 to 48 hours | `24` | as default | advanced | job | How far back the coarser history reaches: one number per step (below) for each check, and the uplink's signal and link rate. |
| `day_pace_seconds` | Day history step | number, from 60 to 900 seconds | `60` | as default | advanced | job | The day history keeps one number per step: the p99 of the step's answers (the answer time 99 in 100 answers beat), or a miss when no test in it got a good answer. Tests lost in a step are judged on their own ("Lossy when tests lost"). |
| `drop_minutes` | A drop lasts at least | number, from 2 to 60 minutes | `5` | as default | advanced | job | A slowdown or a speed drop is only called one when it holds for most of this many minutes, so one slow answer or one weak reading is not. |
| `learn_minutes` | Learn what is usual for | number, from 10 to 1440 minutes | `30` | as default | advanced | job | Nothing is called slow or dropped until the monitor has read this long: it first learns what is usual. A restart of wickd starts learning again. |
| `slower_percent` | Slow when answers take | number, from 150 to 2000 % of usual | `300` | as default | advanced | job | A check is slow when its recent p99 is this share of its usual p99 or more: 300 % means three times as long as usual. |
| `slower_by_ms` | Slow only if longer by | number, from 5 to 5000 ms | `50` | as default | advanced | job | And it must be longer than usual by at least this much, so a 1 ms answer that becomes 3 ms on the home network is not called slow. |
| `lossy_percent` | Lossy when tests lost | number, from 1 to 90 % of tests | `10` | as default | advanced | job | A check that is up counts as slow too when, over the last "A drop lasts at least" minutes, this share of its tests or more got no good answer. 10 % is 3 tests in 30 (a test every 10 s for 5 minutes): a healthy link almost never loses that many by chance, a bad one does. |
| `signal_drop_db` | Signal drop | number, from 3 to 40 dB | `10` | as default | advanced | job | The uplink's Wi-Fi signal has dropped when it is this many decibels below its usual strength. Every 3 dB is half the power; 10 dB is a tenth. |
| `rate_drop_percent` | Link rate drop | number, from 10 to 90 % of usual | `50` | as default | advanced | job | The uplink's link rate (the speed the two radios agreed, not the traffic) has dropped when it falls to this share of its usual value or below. Little traffic is never a drop. |
| `sample_every_seconds` | Read the watched numbers every | number, from 10 to 900 seconds | `60` | as default | advanced | job | How often wickd reads the numbers a speed drop is judged on (the uplink's Wi-Fi signal and link rate) by looking at the job that measures them, the same look its page uses. It runs even when no check is armed. |
| `weak_signal_dbm` | Weak signal below | number, from -95 to -40 dBm | `-75` | as default | advanced | job | The auto check calls the uplink's signal weak below this. -50 dBm is very strong, -67 good, -75 weak, -85 barely usable. |
| `auto_check_gap_minutes` | Auto check at most once per | number, from 1 to 1440 minutes | `15` | as default | advanced | job | When the monitor sees a drop start, it runs the auto check (read-only tests of the whole router), but not again within this many minutes. The button and wickd check are not limited by it. |
| `wickd_memory_most_mb` | wickd's memory is high above | number, from 8 to 512 MB | `20` | as default | advanced | job | The auto check warns when wickd itself uses more memory than this (its resident set). wickd is built to stay under 20 MB when idle. |
| `history_memory_most_kib` | History memory at most | number, from 256 to 8192 KiB | `2048` | as default | advanced | job | The most memory the monitor's histories may take when they are full. Settings that would need more are refused: keep fewer checks, less detail or a shorter day. |

### System (`system`)

- **Expert term:** hostname, time zone and NTP, status, system log, remote syslog, reboot
- **Issue it solves:** The router's own housekeeping: its name, the time, how it is feeling, what happened.
- **Code:** `packages/router/src/jobs/system/mod.rs`; **chapter:** [system.md](../manual/system.md)
- **From wickd:** at restart: kept by the machine across a restart; card from wickd: JournalChain
- **Numbers it reports:** `uptime`, `busy`, `tasks`, `memory_free`, `memory_used`, `log_problems`, `clock_set`

| Way | Id | Trade-off | Hands over | File |
|---|---|---|---|---|
| systemd's own tools | `systemd` | Uses what Ubuntu already runs (hostnamectl, timedatectl, the journal, systemctl, rsyslog), so nothing to install; it does not serve the time to home devices (the Time server page does, with chrony), and a restart cannot be undone. | no | `packages/router/src/jobs/system/systemd.rs` |

| Key | Label | Kind | Default | First start (recorded board) | Level | From | What it does |
|---|---|---|---|---|---|---|---|
| `hostname` | The router's name | text, up to 63 bytes | (empty) | `wick-board` | basic | job | Letters, digits and -, like home-router. Leave it empty to keep the name the router has. |
| `time_zone` | Time zone | text, up to 64 bytes | (empty) | `Etc/UTC` | basic | job | Where the router lives, like Europe/Berlin or America/New_York, so schedules run at your local hour. Etc/UTC is world time. |
| `ntp` | Set the clock from the internet | on or off | `on` | as default | basic | job | Keep this on. The router has no battery clock, so without it the time is wrong after every start. |
| `log_server` | Send the system log to | text, up to 261 bytes | (empty) | as default | basic | job | Another computer at home that keeps a copy of every log line, like 192.168.1.20 or nas.home.arpa:514. Empty: the log stays on the router only. |
| `log_protocol` | Log server protocol | choice: `udp`, `tcp` | `udp` | as default | basic | job | UDP is what most log servers take; TCP does not lose lines when the network is busy, and rsyslog keeps up to 10000 lines while the server is away. |
| `reboot` | Restart the router now | on or off | `off` | as default | basic | job | Switches the router off and on again. Everyone is cut off for about a minute. It is not remembered: after the restart this is off again. |
| `log_lines_shown` | System log lines shown | number, from 10 to 1000 lines | `200` | as default | advanced | job | How many of the newest system log lines the page reads and shows. More is slower to read and longer to scroll. |
| `change_lines_shown` | Change journal lines shown | number, from 1 to 200 lines | `20` | as default | advanced | job | How many of the newest lines of wickd's own journal of changes the page shows. |

### This board (`board`)

- **Expert term:** Hardware inventory: device tree or DMI identity, Wi-Fi radios (nl80211: bands, widths, antennas, interface combinations), Ethernet ports, LEDs, thermal zones
- **Issue it solves:** What machine this is and the parts it was built with: radios and antennas, cable ports, lights and heat sensors.
- **Code:** `packages/router/src/jobs/board/mod.rs`; **chapter:** [board.md](../manual/board.md)
- **From wickd:** at restart: kept by the machine across a restart
- **Numbers it reports:** `board_name`, `radios`, `radios_able_to_serve`, `most_access_points`, `antennas`, `ethernet_ports`, `ethernet_ports_with_cable`, `fastest_link`, `leds`, `temperature_sensors`, `hottest_temperature`

| Way | Id | Trade-off | Hands over | File |
|---|---|---|---|---|
| The kernel's own files, iw and ip | `kernel-files` | Needs nothing installed and changes nothing; without iw the radios are not known, without ethtool a port's top speed is known only for boards in wick's list, and an antenna's kind is known only for those. | no | `packages/router/src/jobs/board/kernel.rs` |

| Key | Label | Kind | Default | First start (recorded board) | Level | From | What it does |
|---|---|---|---|---|---|---|---|
| `hot_celsius` | Hot from | number, from 40 to 120 °C | `80` | as default | advanced | job | A heat sensor at or above this is marked hot on this page. A Raspberry Pi starts to slow itself down at 80 °C. It changes nothing on the router. |

### Time server (`time-server`)

- **Expert term:** NTP server for the home network (chrony; RFC 5905)
- **Issue it solves:** Home devices set their clocks from the router, and nobody's question leaves the house.
- **Code:** `packages/router/src/jobs/time_server/mod.rs`; **chapter:** [time-server.md](../manual/time-server.md)
- **From wickd:** at restart: kept by the machine across a restart
- **Numbers it reports:** `serving_time`, `clock_right`, `networks_served`

| Way | Id | Trade-off | Hands over | File |
|---|---|---|---|---|
| chrony | `chrony` | A full NTP server and client in one, the time servers' own choice; it replaces systemd-timesyncd, and must be installed first. | no | `packages/router/src/jobs/time_server/chrony.rs` |

| Key | Label | Kind | Default | First start (recorded board) | Level | From | What it does |
|---|---|---|---|---|---|---|---|
| `serve` | Serve the time to home devices | on or off | `off` | as default | basic | job | On: devices at home may ask the router for the time (UDP port 123) instead of a server on the internet. |
| `networks` | Networks that may ask | text, up to 256 bytes | (empty) | `br-wick` | basic | job | The home networks whose devices may ask, by connection name, separated by spaces (br-wick). Never the uplink. |

### Software and updates (`software`)

- **Expert term:** OS package updates (apt, unattended-upgrades), what each way needs, wickd's version
- **Issue it solves:** Which programs have fixes waiting, and installing them when you say so.
- **Code:** `packages/router/src/jobs/software/mod.rs`; **chapter:** [software.md](../manual/software.md)
- **From wickd:** at restart: kept by the machine across a restart
- **Numbers it reports:** `fixes_waiting`, `security_fixes_waiting`, `security_by_itself`, `sources_unchecked`

| Way | Id | Trade-off | Hands over | File |
|---|---|---|---|---|
| Ubuntu packages (apt) | `apt` | Ubuntu's own signed channel, with nothing extra to install; an upgrade cannot be undone by wickd, and a program being replaced may restart. | no | `packages/router/src/jobs/software/apt.rs` |

| Key | Label | Kind | Default | First start (recorded board) | Level | From | What it does |
|---|---|---|---|---|---|---|---|
| `refresh` | Check for new versions now | on or off | `off` | as default | basic | job | Download the newest lists of versions from Ubuntu's servers. Nothing is installed. Do this before choosing what to upgrade. |
| `upgrade_all` | Upgrade everything listed | on or off | `off` | as default | basic | job | Install the newer version of every package in the list above. Programs being replaced may restart. |
| `upgrade` | Packages to upgrade | list, up to 64 lines | (empty) | as default | basic | job | One package name per line, from the list above. Only packages that already have a newer version waiting can be chosen. |
| `security_by_itself` | Security fixes install by themselves | choice: `as-found`, `on`, `off` | `as-found` | `on` | basic | job | Once a day, Ubuntu fetches the lists and installs security fixes by itself, without asking. A program being replaced may restart then. Off: only what you upgrade here is installed. |
| `update_wickd` | Update wickd itself | on or off | `off` | as default | basic | job | Fetch the newest wickd release, check its signature against the key built into this wickd, and install it with the old one kept. Refused until releases are signed. |
| `most_packages_per_upgrade` | Most packages in one upgrade | number, from 1 to 2000 packages | `64` | as default | advanced | job | How many packages one upgrade may replace. Fewer at a time make it easier to see which one caused a problem. |
| `most_upgradable_shown` | Most waiting packages listed | number, from 10 to 5000 packages | `200` | as default | advanced | job | The page lists at most this many packages with a newer version; the rest are counted. |

### Backup (`backup`)

- **Expert term:** configuration backup and restore (sealed with OpenPGP, or plain without secrets)
- **Issue it solves:** Keep a copy of the settings, and put it back.
- **Code:** `packages/router/src/jobs/backup/mod.rs`; **chapter:** [backup.md](../manual/backup.md)
- **From wickd:** at restart: kept by the machine across a restart; card from wickd: BackupFiles
- **Numbers it reports:** `copies_kept`, `settings_files`, `settings_unreadable`, `restores_waiting`, `copies_sealed`

| Way | Id | Trade-off | Hands over | File |
|---|---|---|---|---|
| Sealed with a passphrase (gpg) | `gpg` | Every secret is in the copy, sealed with a passphrase (AES-256), so a restore can bring everything back; forget the passphrase and the copy cannot be opened by anyone, and it needs the gpg program. | no | `packages/router/src/jobs/backup/gpg.rs` |
| Plain, secrets left out | `plain` | Needs no extra program and no passphrase to remember, and you can read the copy; every secret (the Wi-Fi password, keys) is left out, so a restore keeps the router's secrets of that moment and cannot bring back lost ones. | no | `packages/router/src/jobs/backup/plain.rs` |

| Key | Label | Kind | Default | First start (recorded board) | Level | From | What it does |
|---|---|---|---|---|---|---|---|
| `task` | What to do | choice: `nothing`, `save`, `add-pasted`, `open`, `restore`, `close`, ... (8 in all) | `nothing` | as default | basic | job | Make a copy of the settings, add one you pasted, open one to check it, restore the opened one, close it, or forget restored settings. Nothing runs until you see the plan. |
| `name` | Backup name | text, up to 48 bytes | (empty) | as default | basic | job | The name of a new or pasted copy, or of the copy to open, as listed on this page: lower-case letters, digits and -, like 2026-12-01. |
| `pasted` | Paste a backup | list, up to 50000 lines | (empty) | as default | basic | job | To bring back a copy you kept off the router: paste its whole text here, give it a name above, and choose "Add the backup pasted below". It is then kept with the others, ready to open. The whole form must fit in the server's request_limit_kib first (64 KiB unless raised with "tuning": {"request_limit_kib": …} in wickd.json); that cuts before the line count or Largest backup does. |
| `shown` | Point to this backup | text, up to 48 bytes | (empty) | as default | basic | job | The name of a kept copy to point to at the bottom of this page, with the link that downloads it as a file to your own computer (only you, logged in, can follow it). Leave it empty to point to none. |
| `most_backups` | Most backups kept | number, from 1 to 100 backups | `10` | as default | advanced | job | How many copies may be kept on the router. A new one is refused when there are this many; remove an old one first. |
| `largest_backup_kib` | Largest backup | number, from 64 to 10240 KiB | `2048` | as default | advanced | job | The biggest copy this page makes, takes in or opens. A bigger one is refused, so a broken or hostile file cannot fill the router's memory. |
| `shortest_passphrase` | Shortest passphrase | number, from 8 to 128 characters | `15` | as default | advanced | job | The fewest characters a passphrase that seals a backup may have. A few unrelated words make a long one that is easy to remember. |
| `passphrase` | Passphrase | secret, up to 256 bytes, never shown | (none) | (none) | basic | gpg | Seals a new backup, or opens a sealed one. Choose a few unrelated words and keep them somewhere safe: without it, nobody can open the backup. |
| `passphrase_again` | Passphrase again | secret, up to 256 bytes, never shown | (none) | (none) | basic | gpg | The same passphrase once more, when making a backup, so a typing mistake cannot lock the backup for ever. |

### Schedules (`schedules`)

- **Expert term:** timed changes: systemd calendar timers or wickd's own clock (cron, wifischedule, periodic reboot)
- **Issue it solves:** Do something at set times (Wi-Fi hidden at night, a restart on Sunday at 4), as a change you approved once.
- **Code:** `packages/router/src/jobs/schedules/mod.rs`; **chapter:** [schedules.md](../manual/schedules.md)
- **From wickd:** at restart: kept by the machine across a restart; card from wickd: TimetableApprovals; after Keep: StoreTimetableApprovals
- **Numbers it reports:** `timetable_lines`, `lines_armed`, `next_start`, `clock_for_schedules`

| Way | Id | Trade-off | Hands over | File |
|---|---|---|---|---|
| systemd timers | `systemd-timers` | systemd keeps the time, so a timer still fires while wickd restarts and wickd picks up its note when it is back; it writes two unit files per time into /etc/systemd/system, and a time missed while the router was off is skipped, never caught up. | no | `packages/router/src/jobs/schedules/systemd_timers.rs` |
| wickd's own clock | `wickd-clock` | Nothing to install and nothing written outside wick's own folder; but it only runs while wickd runs: a line due while wickd is stopped or restarting does not happen. | no | `packages/router/src/jobs/schedules/wickd_clock.rs` |

| Key | Label | Kind | Default | First start (recorded board) | Level | From | What it does |
|---|---|---|---|---|---|---|---|
| `entries` | Timetable | list, up to 32 lines | (empty) | as default | basic | job | One change per line: a name, the days (daily, weekdays, weekends or mon,tue,...), a time or a window like 23:00-07:00, the page's job id, and the settings to change, as that page's form keys. A window needs the value to put back at its end after a /. |
| `most_entries` | Most timetable entries | number, from 1 to 256 entries | `32` | as default | advanced | job | How many lines the timetable may hold. Each line is a change that runs when nobody watches, so keep the list short enough to read. |
| `most_settings_per_entry` | Most settings per entry | number, from 1 to 32 settings | `8` | as default | advanced | job | How many key=value pairs one line may change at once. |

### Admin access (`admin-access`)

- **Expert term:** admin login, listen addresses, HTTPS, re-authentication, SSH server and keys, MCP tokens
- **Issue it solves:** Only the owner may change the router: a strong password, and a page that answers only at home.
- **Code:** `packages/router/src/jobs/admin_access/mod.rs`; **chapter:** [admin-access.md](../manual/admin-access.md)
- **From wickd:** at restart: kept by the machine across a restart; card from wickd: Logins
- **Numbers it reports:** `doors_listening`, `doors_on_uplink_side`, `remote_shell`, `pages_over_https`

| Way | Id | Trade-off | Hands over | File |
|---|---|---|---|---|
| wickd's own login | `wickd` | One place for the pages, the API and MCP: one password, named agent tokens, logins in the journal, HTTPS on every listener but loopback; SSH's login rules when you let it keep them. One owner: more admins with roles are not built. | no | `packages/router/src/jobs/admin_access/wickd.rs` |

| Key | Label | Kind | Default | First start (recorded board) | Level | From | What it does |
|---|---|---|---|---|---|---|---|
| `ssh_kept` | Let wick keep SSH's login rules | on or off | `off` | as default | basic | job | On: wick writes the key list below for SSH and may switch password logins off. Off: wick leaves SSH as Ubuntu set it up (and removes its two files if they are there). |
| `ssh_user` | SSH account | text, up to 32 bytes | (empty) | as default | basic | job | The account you log in to the router's shell with, like ubuntu. Not root: log in as yourself and use sudo. |
| `ssh_keys` | SSH keys | list, up to 32 lines | (empty) | as default | advanced | job | One public key a line: the whole line of a .pub file from your computer, like ssh-ed25519 AAAA... you@laptop. Never the private key. |
| `ssh_passwords` | SSH password login | on or off | `on` | as default | advanced | job | Off: only the keys above may log in, so guessing a password is useless. It can only be turned off while a key is in the list. |
| `most_listeners_shown` | Most listening programs listed | number, from 8 to 1024 sockets | `64` | as default | advanced | job | The page lists at most this many listening sockets, so a machine running many services still shows a short page. |

<!-- end of the jobs -->
