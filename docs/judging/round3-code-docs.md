# Round 3: code, self-documentation, documentation and process

Judge: `code-docs`. Prefix `CD3-`. Commit `1f297f8` on `dev/firmware`.

## Verdict

| Department | Round 2 | Round 3 |
|---|---|---|
| Code | strong | **strong** |
| Self-documented project | strong | **strong** |
| Documentation | strong | **strong** |
| Process | acceptable | **strong** |

**Code: strong.** The safety floor is the best I have seen in this project. There is no `unsafe`, `unwrap` or `expect` anywhere, and the compiler enforces this. Outside tests there are two `unreachable!` calls, both on constants. Every parser I opened checks a length before it indexes. All gates pass with 1,337 tests. `Concept` is a deep module: 13 methods hide every rule for 28 jobs. The handover seam (A67) is built once, in core and the concept, and three jobs use it.

It is not exemplary, for four reasons:

- The owner's "dynamism" bar is met for 3 of the 10 jobs that have two or more ways. The uplink's three ways (cable, PPPoE, someone else's Wi-Fi) cannot be switched (CD3-01).
- The rule "jobs never import jobs" (A33) is broken in production code (CD3-02).
- The address pool hands over through a second, private seam. That seam permanently widens both of its ways' declarations (CD3-03).
- Several modules doubled or tripled in batch 5 (CD3-12).

**Self-documented project: strong.** All 164 Rust files open with a `//!` header that tells a plain story. The lifecycle view is generated from one list. Tests check it against the code, the doc and the doc's prose, and I found the running `/lifecycle` page and `docs/lifecycle.md` name the same functions. The project falls short of exemplary on hand-kept counts and lists. They drifted in eight places, including two code headers ("Twenty-seven jobs", "All 27 are built") and the developer standard itself (CD3-05, CD3-06).

**Documentation: strong.** All 28 job chapters have the seven required sections, in order. The stories are some of the best plain-language networking writing I have read. Most Sources name a version and an option or a section. Of 56 factual claims I checked, 40 are true, 11 are stale, 3 are false and 2 are partly true. The worst is the guide's intro chapter, which the app shows at `/guide`. It says a second Wi-Fi name, Wake-on-LAN and IPv6 doors are "not built". Batch 5 built all three (CD3-04).

**Process: strong (up from acceptable).** Round 2's large gaps are closed:

- one gate script and a CI workflow, with a pinned compiler;
- reports committed before fixes, and fix records that name their tests;
- decision records with dates, code and sources;
- LICENSE, SECURITY, CONTRIBUTING and CHANGELOG files;
- a fixture sanitiser and a test that fails on private values.

Gaps remain:

- The CI workflow has never run: the repository has no remote. So the supply-chain gate has never run anywhere.
- The CHANGELOG has no entry for batch 5, the largest change so far.
- `main` is still the skeleton commit, and there are no tags (CD3-07, CD3-18, CD3-20).

## Build and environment

| Field | Value |
|---|---|
| Commit | `1f297f88aab81b241d826a6aa357a69f20ca8d97` (`dev/firmware`) |
| Binary | prebuilt `wickd`, SHA-256 `eeca9798fbc72bbee8336584453b5fbf2af25137745d296063866ebc9f024482` (checked with `shasum -a 256`) |
| Judge role | code, self-documentation, documentation, process (`code-docs`) |
| Dates | 2026-12-01, about 09:10 to 10:10 UTC |
| Ports | 127.0.0.1:8281 only |
| Server | `wickd --machine simulated --dev --listen 127.0.0.1:8281 --settings <scratch>/settings`, state folder in scratch, PID 83032, stopped with `kill 83032`; log shows no panic |
| Gates | `sh scripts/check.sh` once: exit 0 in 23 s. rustc 1.100.0; fmt clean; clippy `-D warnings` clean; tests core 83, router 1,052, wickd 202 (1,337, 0 ignored); board binary 6,647,752 bytes (budget 8,000,000), reused (`Finished ... in 0.09s`, nothing rebuilt); supply chain "NOT CHECKED" (cargo-deny and cargo-audit not installed) |
| Other tools | `cargo tree` (counts only), `curl` against my server, `python3 -I` for counting, `scripts/sanitize-fixtures.py` in report mode (it writes nothing without `--write`), WebFetch for 12 public citations |
| Repo writes | this report only |

## Findings, ranked

Counts: Critical 0, High 0, Medium 5, Low 15.

### CD3-01 (Medium): seven of the ten jobs with two or more ways cannot change way; the uplink's three ways are fixed at first start

- **What happened.** Ten jobs have two or more ways. Only name lookup, the tunnel and the address pool say `HANDOVER = true` (`grep -rn 'const HANDOVER: bool = true'`: 6 way files in those 3 jobs). The other seven are uplink (3 ways), wireless network, address sharing, traffic shaping, usage, schedules and backup. Each keeps the way it found running at first start.
- **Evidence.**
  - MCP `propose {"job":"uplink","changes":{"way":"pppoe"}}`, and the same with `"cable"`, both answered with the `NO_SWITCH` sentence: "Moving this job to another way needs a handover plan ...".
  - The PPPoE file says it outright: "it is adopted only on a router where a PPPoE profile already runs" (`packages/router/src/jobs/uplink/pppoe.rs:34-39`).
  - The tabs layout puts DD-WRT's "WAN Connection Type" on `uplink › kind` (`tabs.json`, first page).
  - `docs/parity.md` counts PPPoE as built in the WAN row ("33 → 94 %", `docs/judging/batch5-integration.md` section 4).
- **Why it matters.** The owner's bar is that features are jobs, alternatives are ways, and "the code must allow that dynamism". The code allows a new way: a new file and one `.way(...)`. A running router can move to that way only for three jobs. A household that moves from cable to DSL cannot make the change on the page. They have to delete or hand-edit `uplink.json`. The README says this ("the other jobs' ways do not switch yet") and so does the uplink chapter. Parity still counts the feature as built.
- **Smallest fix.** Give the uplink a handover first. Its `stop` is "bring my profile down", built from what was seen. Its `start` is the usual plan. Then do wireless and traffic shaping. Until then, mark rows like PPPoE in `parity.md` as "built, chosen only at first start".

### CD3-02 (Medium): "Jobs never import jobs" (A33) is broken in production code

- **What happened.**
  - `jobs/load_balancing/route_metric.rs:44` has `use crate::jobs::health_checks;`. It uses `health_checks::STATE` in its declaration, its look and its error text (`:63,153,176,407,409`).
  - `jobs/admin_access/wickd.rs:126` calls `crate::jobs::devices::safe_name`.
  - `jobs/health_checks/mod.rs:754` calls `crate::jobs::devices::safe_name`.
  - The backup job calls `crate::registry::built()` (`jobs/backup/mod.rs:688,728,931`). The registry calls the backup job, so this is a cycle.
  - The server also calls `wick_router::jobs::devices::safe_name` (`server/src/account.rs:209`).
- **Evidence.**
  - `docs/architecture.md` A33: "Jobs never import jobs."
  - `docs/writing-a-job.md` 15.5: what one job leaves for another "is named once, in `programs/<program>.rs`".
  - The same file, 15.14, says the health results are a file "other jobs read with a look of their own".
- **Why it matters.** This is a deletion-test failure at the job level. Deleting the devices job breaks admin access, health checks and the server. Deleting health checks breaks load balancing. The rule is stated as settled, and no test guards it. Round 2 counted nine such sites; three job-to-job imports remain, plus the backup-to-registry cycle.
- **Smallest fix.**
  - Move `STATE` and the results reader to `programs/health.rs`.
  - Move `safe_name` to `net.rs`.
  - Give the backup job the job list as an argument.
  - Add a test: no file under `jobs/<a>/` names `crate::jobs::<b>` outside `#[cfg(test)]`.

### CD3-03 (Medium): the address pool's handover goes around the seam and permanently widens both ways' declarations

- **What happened.** Core's handover runs the old way's `stop` under its own declaration, then the new way's `start` under its own (`core/src/job.rs:725-742`). The address pool does not use that split. Both of its `stop`s are empty. Each `start` is one step that changes both sides. It runs under the joining way's declaration, "which names both sides' files and commands" (`jobs/address_pool/handover.rs:53-63`).
  - The pool also has a private seam of its own: `Handover { looks, plan }`, function pointers, `HANDOVERS` (`handover.rs:81-114`).
  - Its `kept_answers` loop retypes the concept's look rounds (`handover.rs:120-133` against `concept.rs:345-365`).
  - So the dnsmasq way's standing declaration now includes NetworkManager's commands: `nmcli::BRING_UP`, `hostapd::RESTART`, and removing NetworkManager's fixed-address list (`jobs/address_pool/dnsmasq.rs:113-124`). The NetworkManager way includes the reverse.
- **Why it matters.**
  - Least reach. Any ordinary plan of the dnsmasq way may now restart the home bridge and the radio, not only a handover plan. The helper and both machines check against that wider declaration.
  - It weakens the claim that "each half is checked and rated against its own way's declaration" (`docs/writing-a-job.md` 15.9).
  - Locality. Handover logic now lives in three places: core, the concept, and a private table in one job.
- **Smallest fix.** Give the seam a joint step, so one job does not need a seam of its own. One way: a `WayAbout::handover_changes` list, allowed only for steps that `Proposal::handover` marks as joint. Then drop the NetworkManager commands from the dnsmasq way's `changes`, and drop `kept_answers` in favour of the concept's look-beside.

### CD3-04 (Medium): the guide in the GUI says three built features are not built

- **What happened.** `docs/manual/00-how-to-read.md:132-134` says: "All 27 jobs have a page. Some old menu items lead to a part of a job that is not built (a second Wi-Fi name, OpenVPN, Wake-on-LAN, IPv6 doors)".
- **Evidence.** `curl -s http://127.0.0.1:8281/guide` contains exactly that text. Three of the four parts were built in batch 5:
  - the guest Wi-Fi name (A77, `wireless_network/hostapd.rs` `guest_bssid`);
  - Wake-on-LAN (A79, the devices job's `wake` field, test `neighbours.rs:239`);
  - IPv6 doors (A82, `door_forwarding/nftables.rs:299` `pinholes`).

  There are 28 jobs, not 27.
- **Why it matters.** This is the first chapter a reader opens in the app. The owner's bar is a guide baked into the GUI. Here it tells the owner something false about what the router does.
- **Smallest fix.** Rewrite the paragraph without a count and without examples that age, or name parts from the layouts' "Not in wick-router" list. Round 2's DP-07 suggested a test against "not built" phrases for built jobs; extend it to the intro chapter.

### CD3-05 (Medium): the developer standard drifted from the code it governs

- **What happened.** `docs/writing-a-job.md` is "the standard every job follows". Batch 5 changed the code it describes, and five parts of it are now wrong:
  - **Section 4.** It gives `PlannedAgain { why }`. The variant now also needs `watched: bool` (`core/src/job.rs:352-362`), so a writer who copies the text gets a compile error.
  - **Section 4, the card list.** It names four cards (`Logins`, `JournalChain`, `TimetableApprovals`, `BackupFiles`) and leaves out `NewTunnelEnd` (`job.rs:380`, `tunnel/mod.rs:67`).
  - **Section 15.14** says "Four jobs have a card"; five do.
  - **Section 4, `FirewallTable`.** Its list of jobs leaves out name lookup's forced DNS (`name_lookup/mod.rs:87`).
  - **Section 13** says "change its 27"; the test asserts 28 (`registry.rs`, `every_job_has_exactly_one_entry`).
- **Why it matters.** This page is the "a new way is a new file" contract. A writer who follows it word for word hits a compile error and misses a card kind.
- **Smallest fix.** Edit the five places. To stop the next drift, quote `FromWickd` from the code (a doc test, or `include_str!` of a marked block) instead of retyping it.

### CD3-06 (Low): counts and lists in code headers, CONTRIBUTING and architecture are stale

- `packages/router/src/jobs/mod.rs:2` says "Twenty-seven jobs". Its uplink line names only "a cable, someone else's Wi-Fi" and misses PPPoE.
- `packages/router/src/registry.rs:6` says "All 27 are built".
- `server/src/main.rs:837` says "the 27 settings files".
- `CONTRIBUTING.md:98` gives the budget as 7,000,000 bytes; it is 8,000,000 (`scripts/check.sh:29`).
- `docs/architecture.md:80-81`: the router package "Depends on serde, serde_json and x25519-dalek". It misses `qrcode` (`packages/router/Cargo.toml`).
- `docs/architecture.md:214` says "there is no way choice, A31". A67 added one (the address pool's form has "Way" under Advanced details).

The integration record names some of this drift as "left" (`batch5-integration.md` section 3, the end). It does not name the code headers or CONTRIBUTING. **Fix:** say "every job" instead of a number, or build the number from `registry::built()`.

### CD3-07 (Low): the CHANGELOG has no batch-5 entry and still says switching is not offered

- `CHANGELOG.md:75` says "One way does a job; switching is not offered until handover plans exist (A31)". The file has only "Round 2" and "Round 1" sections.
- It promises "Every change a user of the router would notice is written here".
- Batch 5 added the 28th job, PPPoE, handover plans, guest Wi-Fi, IPv6 doors and more.
- The integration record admits it ("`CHANGELOG.md` has no batch-5 entry").
- **Fix:** add the entry, naming A67 to A101.

### CD3-08 (Low): `docs/parity.md` 1.29 contradicts parts 1 and 2 after batch 5

- Rows still marked as not built:
  - row 7 "Borrowed MAC: not built" (`parity.md:768`);
  - row 68 "prefix delegation not built" (`:829`);
  - row 69 "Wake a computer: not built (later)" (`:830`).
- The same file says they are built: `:883` and the uplink section for the MAC clone, and the ipv6 section's Status for prefix delegation.
- The code has them: `uplink/mod.rs:651` `Node::anchor("mac-clone")`, `port.rs` `MacChoice`, and the devices job's `wake` field.
- The integration record says 1.29 "was not recounted". This is the same kind of contradiction as round 2's DP-05.

### CD3-09 (Low): traffic shaping's `in_use` encodes "the other way cannot run"

- `jobs/traffic_shaping/htb_fq_codel.rs:105` says yes on a fresh machine when `has_module("sch_cake") == Some(false)`. That is a claim about the other way.
- `cake.rs:168` says yes whenever `sch_cake` is there.
- A32 and `docs/writing-a-job.md` section 8 require a positive claim ("never for 'the other way is not running'").
- **Root cause:** a need cannot name a kernel module. `Thing` has only `Program` and `File` (`core/src/reach.rs:152-157`), so availability leaks into `in_use`.
- A third shaping way would have to edit HTB's `in_use` to become the fallback.
- The test `on_the_recorded_board_at_most_one_way_of_each_job_says_it_runs` checks only the recorded board, where neither fallback fires.

### CD3-10 (Low): the root helper runs a command even when its own journal cannot be written

- `server/src/helper.rs:125` writes `let _ = journal.note(...)` before `machine.run`. Refusals and failures are also written with `let _` (`:129,136`).
- The applier's rule is the opposite: "If the journal cannot be written, nothing runs (a change nobody can trace is not made)" (`packages/router/src/applier.rs` header, step 1).
- The helper's journal is the only root-side record (`helper.rs:23-25`).
- wickd's own journal still records the step, so this is Low.
- **Fix:** refuse the command when the note fails.

### CD3-11 (Low): the server still knows specific jobs

- Server modules import job modules by name:
  - `account.rs` and `listen.rs`: `admin_access`;
  - `backups.rs`: `backup`;
  - `graphs.rs`: `usage`;
  - `health.rs`: `health_checks`;
  - `new_end.rs`: `tunnel`;
  - `pages.rs`: `system`;
  - `schedule.rs`: `schedules`, which also has `const JOB: &str = "schedules"` at `:55`.
- `WickdCard` is a closed enum with one variant per job (`core/src/job.rs:368-381`).
- The test `the_server_keeps_no_list_of_job_ids_of_its_own` (`server/src/boot.rs:778-790`) scans 3 of the 23 server files.
- `schedules::NOT_SCHEDULABLE` is a list of other jobs' ids inside one job (`schedules/mod.rs:102-107`). `writing-a-job.md` section 14 step 7 calls moving it "an open item".
- So "a new job needs no change in the server" holds only for jobs that need no new card. Deleting any of eight jobs breaks the server build.

### CD3-12 (Low): files and functions that grew too large in batch 5

Line counts are total lines at the round-2 commit `7d10f4e`, then total and production lines now (production means before `#[cfg(test)]`):

| File | At `7d10f4e` | Now |
|---|---|---|
| `jobs/wireless_network/mod.rs` | 752 | 1,505 (1,426 production) |
| `jobs/gatekeeper/mod.rs` | 1,014 | 1,651 (1,418) |
| `server/src/pages.rs` | 522 | 1,555 (1,268) |
| `jobs/gatekeeper/nftables.rs` | 567 | 1,705 |
| `jobs/home_network/mod.rs` | 353 | 1,077 |
| `concept.rs` | 769 | 1,524 |

Other sizes:

- The server `Lifecycle` has 45 public methods.
- The longest production functions are form lists: `gatekeeper/mod.rs:541` `fields` is 172 lines; `admin_access/mod.rs:540` `account_page` is 159.
- The logic-heavy one is `gatekeeper/nftables.rs:820` `forward`, at 100 lines.

Each is still readable. Locality suffers: the wireless job file holds the guest SSID, roaming, RADIUS, survey and power together.

### CD3-13 (Low): two types for one idea, and one name for two ideas

- `wireless_network::Ssid` (`mod.rs:131`, any non-control text up to 32 bytes) and `uplink::wifi_client::NetworkName` (`wifi_client.rs:143`, narrower) are both "a Wi-Fi network's name".
- `home_network::NetworkName` (`mod.rs:126`) is a different idea under the same type name.
- `docs/writing-a-job.md` section 6 says: "One checked type per idea, used by every job; never write a second one."
- The narrower client rule has a reason: NetworkManager's file treats `;` and `\` specially. That reason belongs on one shared type with two constructors.

### CD3-14 (Low): forced DNS covers only the main home bridge; the manual says "a home device"

- `jobs/name_lookup/forced.rs:76-83` builds the redirect for one interface, `home`. The caller passes `facts.home.bridge` (`dnsmasq_common.rs:366`).
- Batch 5 added other home networks (`br-<name>`, A72). Their devices are not redirected.
- The manual says: "On: a home device's name question (port 53, IPv4) to any other server is answered by the router" (`docs/manual/name-lookup.md:281-284`).
- The guest and camera networks are where forced DNS matters most.
- This is a cross-builder composition gap. I read it from the code; I did not test it.

### CD3-15 (Low): Sources often lack section pointers

- `docs/writing-a-job.md` section 12 asks each source to name "the section the claim comes from".
- By count, 12 of 28 chapters have zero or one section pointer in their Sources. Three have none: access rules, schedules and usage (script output in "Manual scores").
- Several cite precisely in other ways: kernel function names, man-page options.
- Weak ones: `diagnostics.md` lists bare RFC numbers. `usage.md` points at the nftables wiki's front page.

### CD3-16 (Low): code comments cite "row N" without naming the table

- 21 comments cite "(row 99)", "(rows 91, 92)" and similar (`programs/wickd.rs:55`, `jobs/usage/mod.rs:21,435,474`, `jobs/software/mod.rs:144`...).
- 155 comments cite judging ids (`WB2-04`, `CD-01`...).
- An expert can trace the ids. A row number does not say which table: it is `parity.md` 3.3, but nothing says so.
- For the 10-year-old reader both are noise inside the plain story. `time_server/mod.rs:15-16` even says "the lan builder's part": a name from the build process, not from the product.

### CD3-17 (Low): the lifecycle view does not name the handover functions

- `server/src/places.rs` names no `Way::stop`, `Way::start`, `Proposal::handover`, `Way::make`, `Way::adopt` or `Way::in_use`.
- The batch-5 seam appears only as prose in the `Concept::propose` row (`places.rs:175`).
- So the property "every stage has a function to point at, and a test proves it" does not reach the newest seam.
- `has_function` still matches by name only (`places.rs:373-376`), as in round 2.

### CD3-18 (Low): pins that are not pins

- `Cargo.toml` says "Exact pins", but `pem = { version = "4", ... }` is a range (it resolves to 4.0.0).
- CI installs `cargo-deny` and `cargo-audit` with no version (`.github/workflows/check.yml`, "The supply-chain tools").
- CI uses `actions/checkout@v4` by tag, not by commit SHA.

### CD3-19 (Low): CD-06 residues

- `home_network/mod.rs:130,229` retype the echo cap (`take(40)`, `take(12)`) although `wick_core::plan::shown` exists.
- `format!("Line {}: {` still appears 9 times in `jobs/` beside core's `Changes::lines`.
- `server/src/health.rs:35` `IDLE_SECONDS = 10` retypes the health job's default instead of reading it.
- `boot.rs:317` `WATCH_EVERY = 60 s` and `lifecycle.rs:283` `GUARD_FACT_REUSE = 15 s` are behaviour choices kept as constants, not parameters.

### CD3-20 (Low): the CI gate has never run; `main` was never moved

- `git remote -v` prints nothing, so `.github/workflows/check.yml` has never run. The supply-chain gate (`cargo deny`, `cargo audit`) has never run anywhere.
- The README says so honestly ("no advisory check has run yet").
- `main` is still `aef4eed` ("Import skeleton"), 170 commits behind `dev/firmware`.
- There are no tags (`git tag`: empty).

## Readability

**The first doc comment of every file, in order.** I extracted the opening `//!` block of all 164 `.rs` files. None is missing. In order through core, the router package and the server, each one reads as a table of contents:

- core: `action`, `field`, `health`, `job`, `keep`, `lib`, `node`, `parameter`, `plan`, `reach`, `screen`, `theme`;
- then `address_plan`, `applier`, `clock`, `concept`, `files`, `firewall`, and each job and way;
- `programs/*`;
- the server.

Job headers follow the required order: plain story, expert terms, what is read, what Apply does. Example: `jobs/time_server/mod.rs:1-29`.

The batch-5 files are among the best:

- `uplink/pppoe.rs:1-53` names RFC 2516 section 7 for 1492 and says why the password never reaches a command line.
- `name_lookup/forced.rs:1-36` explains Firefox's canary and what port rules cannot catch.
- `address_pool/handover.rs:1-71` lists the five steps, the undo, and what must still be verified on the board.
- `server/src/helper.rs:1-33` ends with an honest limit: "a compromised wickd can still change what the owner could change".

Weak spots:

- process noise in headers (CD3-16);
- two stale headers (`jobs/mod.rs`, `registry.rs`, CD3-06);
- a few long declarative functions (CD3-12).

**Jobs read fully or nearly fully, in their production part.** I read the handover seam in `core/src/job.rs` (whole file) and `concept.rs` (lines 1-875). I also read:

1. the address-pool handover, `handover.rs`, and the dnsmasq way's declaration;
2. the time server, `mod.rs` and `chrony.rs`;
3. PPPoE, `pppoe.rs` lines 1-420, and `programs/keyfile.rs`;
4. forced DNS, `forced.rs`;
5. the pinholes chain, `door_forwarding/nftables.rs` lines 285-330;
6. the marks chain, `gatekeeper/nftables.rs` lines 600-660, and the mark constants in `firewall.rs`;
7. the traffic shaping ways' declarations and `in_use` (`cake.rs`, `htb_fq_codel.rs`) and `table.rs`;
8. the root helper, `server/src/helper.rs` lines 1-260;
9. the wireless job's outline, including the guest SSID types;
10. the home network's outline and its VLAN parsing;
11. load balancing's `route_metric.rs` imports and `in_use`;
12. the registry and the machine seam in full.

All read like the guide promises: a plain sentence before every type, one idea per function, every literal named.

## Domain mapping

Each glossary word maps to one code type or function:

| Glossary | Code |
|---|---|
| job / way | `Job` / `Way` (`core/src/job.rs`) |
| concept | `Concept` (`concept.rs`) |
| declaration | `About`, `WayAbout` |
| allowance / rated change / need | `Allow` / `Change` / `Need` (`reach.rs`) |
| stage / keep state / keeper | `Stage` / `KeepState` / `Keeper` (`keep.rs`) |
| look / answers / proposal | `Look` / `Answers` / `Proposal` |
| tuning / parameter | `Tuning` / `Parameter` |
| plan, step, command, impact, problem | `Plan`, `Step`, `Command`, `Impact`, `Problem` |
| machine | `Machine`, with `Linux` and `Simulated` |
| way settings / way facts | `Way::Own` / `Way::Facts` |
| wickd's part | `FromWickd` |
| handover | `Way::HANDOVER`, `Proposal::handover` |
| watched | `AtRestart::PlannedAgain { watched }` |
| road mark / door mark | `RoadMark` / `PINHOLE_MARK` |
| address plan | `Prefix`, `Claim` |
| probe | `Probe` |
| now card | `Node::first_card` |
| place | `pages::place_page` |

**One type per idea** mostly holds:

- the shared words are `net.rs` (`IfName`, `Mac`, `HostName`, `DomainName`, `Cidr`), `address_plan.rs` (`Prefix`), `clock.rs` (`Days`, `TimeOfDay`, `UtcOffset`) and `firewall.rs` (`Ports`, `Protocol`, `Label`, `RoadMark`);
- `Prefix` wraps `Cidr` rather than repeating it.

Exceptions:

- the SSID types (CD3-13);
- `safe_name` living in a job (CD3-02);
- "request" (a field that is never stored) is a convention, not a type: a `bool` with `#[serde(skip)]` or a field the job never stores. A `Request` field kind would make it checkable (architecture O20 already says so).

## Customizability

- There are 111 declared `Parameter`s: 77 in jobs and ways, 31 in the server.
- Four ways have parameters of their own (`const PARAMETERS`), among them PPPoE (`MTU`, `VLAN_ID`) and hostapd.
- All 31 README server parameters match the code exactly: key, default, minimum and maximum (a script compared each row of `README.md:276-306` with each `Parameter` definition: 31 of 31).
- A search for literal durations outside tests found only named constants (`Duration::from_secs(` appears only in `const` lines).
- Literals left in logic are rare: CD3-19.
- One structural limit: what a way needs is limited to programs and files (CD3-09). A kernel module, a kernel version or a NetworkManager version cannot be a need, so those checks hide in `in_use` or `check`.

## Jobs and ways

**Deletion test.**

| Module | Delete it, and ... | Verdict |
|---|---|---|
| `Job` trait (6 methods) | settings, form, checks and page reappear in every way (N copies) | earns its keep |
| `Way` trait (15 items, most defaulted) | reading, planning and the per-way declaration merge into the job; the machine's second check loses its subject | earns its keep; its interface grew from 9 to 15 items with the handover |
| `Concept` (13 methods) | every rule (declared looks only, typed checks, rated steps, advanced changes are high, one way at a time, handover) reappears at each server call site | **deep**: the most leverage in the project |
| registry (`built`, `find_way`) | the server would list jobs itself; one place stays one place | shallow but central; the backup job calls it, a cycle (CD3-02) |
| applier (`apply`, `undo`, `recover`) | journal-first, the undo record, file copies and crash recovery reappear in the lifecycle, boot and the schedule runner | deep |
| `Machine` (5 methods) | job code would run programs itself | real seam: two adapters (`Linux`, `Simulated`), plus the helper inside `Linux` through `Powers` |
| handover (`HANDOVER`, `stop`, `start`, `Proposal::handover`) | each job would write its own two-way plan | real seam: `stop` has two non-empty adapters (`wireguard_nm.rs:780`, `resolved_dot.rs:268`) and two empty ones (`tailscale.rs:265`, `upstream.rs:189`). `start` is overridden by one job only, which also keeps a private seam beside it (CD3-03) |
| `WickdCard` variants | each variant has exactly one job as its user | data, not a seam: a hypothetical seam five times over (CD3-11) |

**Paper dry run: a third way for traffic shaping (fq_pie), using only `docs/writing-a-job.md`.**

1. Section 2: create `jobs/traffic_shaping/fq_pie.rs` and add `.way(fq_pie::FqPie)` to `concept()`. Clear.
2. Section 7: write `WayAbout` with `reads`, rated `changes` and `needs`. The way shares the job's table, `wick_shaping`. The guide's `<shared>.rs` rule covers shared code. The existing ways show how to reuse the table's allowances (`cake.rs:121-125`, `table::CHANGES[0..4]`); the guide does not spell it out. Workable by example.
3. Section 7.2: the way needs the `sch_fq_pie` kernel module. `Thing` cannot say so. **Blocked:** the guide has no answer. The existing ways put module checks in `in_use` (CD3-09).
4. Section 8: `in_use` is a positive claim: "the root qdisc is mine". Fine. But on a fresh kernel, CAKE and HTB both claim the job from module availability. To be the fallback, the new way must be listed first or HTB's `in_use` must change, against the guide's promise.
5. Section 15.9: traffic shaping does not hand over. Even written and tested, the new way is reached only where its queue already runs. On a running router, never (CD3-01).
6. Sections 12 and 13: a `### FqPie` heading under "The ways", headings for its fields, a plan test, an impact test, an idempotence test. The registry tests and `every_function_named_is_in_its_file` cover it for free. Clear.
7. Section 7.4: no new folder, so no change to the helper's unit. Section 8.1: add the `tc` recordings to `RECORDED`. Clear.

**Result.** The guide is enough to write and test the way in one file plus one line; I hit no wrong text for ways. It is not enough to make the way reachable: steps 3 to 5. The promise "a new way is a new file and one more `.way(...)`" holds at compile time. It does not hold at run time for 25 of 28 jobs.

## Coupling and safety

**Coupling.**

- A23 holds: no job reads another job's settings file. The only `/etc/wick/*.json` read outside backup is the admin-access way's `wickd.json`.
- A33 does not hold (CD3-02).
- The server is coupled to 8 job modules (CD3-11).
- What jobs leave on the machine for each other is named once in `programs/`, as A33 says: `programs/dnsmasq.rs`, `nft.rs` `DOORS` and `GUEST`, `chrony.rs`, `hostapd.rs` `GUEST_BRIDGE`.
- The simulated machine imports one job constant (`simulated.rs:72`, `uplink::PROFILE_FIELDS`).

**Safety.**

- `unsafe_code = "forbid"`, `unwrap_used = "deny"` and `expect_used = "deny"` are set workspace-wide (`Cargo.toml`, `[workspace.lints]`), and clippy is clean with `-D warnings` across all targets.
- Outside tests:
  - 0 `unwrap` or `expect`;
  - 0 `panic!`;
  - 2 `unreachable!`, both on constants: `guest_network/mod.rs:134`, `name_lookup/mod.rs:249`;
  - 1 `#[allow]`: `concept.rs:89`, `new_ret_no_self`, for the builder.
- I checked every byte or slice index outside tests that my search found. Each is guarded by a length check or by `find`:
  - `programs/nmcli.rs:449,464` (`c.len() >= 6` and `>= 4`);
  - `programs/date.rs:52`;
  - `clock.rs:263`;
  - `programs/wickd.rs:173`;
  - `probe.rs:193`.
- Secrets are well handled:
  - `LoginPassword` and `RadiusSecret` print `(hidden)` in `{:?}`;
  - `programs/keyfile.rs:78-109` refuses control characters and escapes `\` and a leading space;
  - the PPPoE fields read never include the password (`pppoe.rs:86-90`).
- One inconsistency: CD3-10.

## Dependencies

The dependency rule is met: core depends on serde only; the router adds serde_json, x25519-dalek and qrcode; the server adds the actix stack, rustls and graviola. Everything is pure Rust.

| Crate | Direct dependencies (`cargo tree -e normal --depth 1`) | Total crates |
|---|---|---|
| wick-core | serde (with serde_derive, syn, quote, proc-macro2) | 8 |
| wick-router | wick-core, serde, serde_json, x25519-dalek, qrcode | 19 |
| wickd (board target) | actix-tls, actix-web, argon2, blake2, graviola, pem, rcgen, rustls, rustls-graviola, serde, serde_json, subtle, wick-core, wick-router | 135 (matches the README) |

- A search of the board's tree, build dependencies included, finds no `cc`, `cmake`, `ring`, `openssl` or `aws-lc`, and no `*-sys` crate. `libc` is Rust bindings and builds no C.
- `deny.toml` bans the C crates and allows only crates.io.
- Every dependency line in `Cargo.toml` says why it is there.
- Gap: CD3-18 (`pem`).

## Tests

- There are 1,337 `#[test]` functions: core 83, router 1,052, wickd 202. All pass.
- About 22,000 lines are test code, against about 58,600 production lines (comments included).
- Names are sentences, for example:
  - `a_handover_runs_the_old_ways_steps_as_the_old_way_and_checks_each_half_against_its_own_declaration`;
  - `a_way_cannot_lower_a_steps_impact_itself`;
  - `an_uplink_whose_health_checks_say_down_goes_after_the_one_that_works`.
- They read as a specification.
- Every test that `docs/writing-a-job.md` section 13 names exists (10 of 10, found with grep).
- New since round 2:
  - `server/src/handler_tests.rs`: 10 tests through the real app with actix-web's test service;
  - `jobs/tunnel/way_in_tests.rs`: the Tailscale safety contract;
  - the lifecycle prose test (`places.rs:465`).
- Gaps:
  - no test enforces A33 (CD3-02) or one checked type per idea;
  - no registry-wide test that each job wires its parameters into its fields and `check_file`;
  - `has_function` matches by name (CD3-17);
  - the "at most one way says it runs" test covers only the recorded board (CD3-09);
  - the Python sanitiser has no tests of its own; its result is tested (`programs::private_values`).

## Lifecycle view

- `/lifecycle` on my server returned 200 (57 KB). The function names in its stage tables equal those in `docs/lifecycle.md` between the markers: 66 names in the doc, all on the page. The one extra on the page is a parameter's help line.
- The page fills one row per job and active way: 84 rows, 28 jobs times 3 stages.
- Tests keep it true:
  - `every_function_named_is_in_its_file`;
  - `the_lifecycle_doc_matches_the_code`;
  - `every_function_the_lifecycle_prose_names_is_in_the_code`, which finds at least 10.
- The prose claims I checked are true:
  - only `/login`, `/style.css` and `/keep.js` are public (`guard.rs:575`);
  - `Lifecycle::start` recovers before it probes or loads (`lifecycle.rs:366-372`).
- A developer can follow one change from the form to the helper.
- Gap: the handover is invisible as functions (CD3-17).
- I could not check "where a plan in flight is": observe mode only.

## Self-documentation

- README: true on every number I checked (see the truth table). It says plainly what is not verified: the board, apply mode, supply chain.
- GLOSSARY: three tiers (how the program works; round-2 words; batch-5 words), plain word first, expert term beside it. Every new batch-5 idea has a row (handover, watched, door mark, road mark, time server...).
- File headers: all present (Readability).
- `docs/architecture.md`:
  - A1 to A101, each with date, code and source;
  - an Open table with owner and next step (O1, O3, O4, O5, O7 rest, O9 rest, O10 rest, O13, O14, O16, O19, O20, O22, O23);
  - a "Deviations" section.
- Weak spots:
  - A20 has become a paragraph of four inline amendments and is hard to read;
  - the "one run" steps still describe a single way per job in places (CD3-06).
- Drift is honest: the integration record lists what it left. The drift sits only in hand-typed counts and lists. Everything generated or tested is right.

## Manual scores

Scores run from 1 to 5. "Kid" is a 10-year-old following the story. "Expert" is whether every claim is checkable and the exact commands are given. "Sources" is precision: version, section or option. The metrics come from a script; each kid score was then checked by reading the opening story. "Section pointers" counts the words section or § in Sources.

| Chapter | Lines | Kid | Expert | Sources | Note |
|---|---|---|---|---|---|
| 00-how-to-read | 136 | 5 | n/a | n/a | false claim at lines 132-134 (CD3-04) |
| access-rules | 220 | 5 | 5 | 4 | kernel `nft_meta.c` v6.8 cited; 0 section pointers |
| address-pool | 569 | 5 | 5 | 5 | 10 sources, 13 section pointers |
| address-sharing | 201 | 5 | 4 | 4 | |
| admin-access | 338 | 4 | 5 | 5 | long sentences (average 20.5 words) |
| backup | 482 | 4 | 5 | 4 | average sentence 22.6 words |
| blocklist | 272 | 5 | 4 | 3 | 1 section pointer |
| devices | 199 | 5 | 4 | 4 | |
| diagnostics | 136 | 5 | 4 | 3 | bare RFC list |
| door-forwarding | 245 | 5 | 4 | 4 | |
| gatekeeper | 632 | 5 | 5 | 5 | the house-and-doors story is excellent |
| guest-network | 167 | 5 | 4 | 4 | |
| health-checks | 255 | 4 | 4 | 4 | |
| home-network | 317 | 5 | 5 | 4 | cites IEEE 802.1Q-2018 clause 9.6 |
| hosting | 200 | 5 | 4 | 3 | |
| ipv6 | 303 | 5 | 5 | 5 | RFC 7084 items named, each marked met or not |
| load-balancing | 240 | 5 | 4 | 3 | |
| name-lookup | 517 | 5 | 5 | 4 | forced DNS scope (CD3-14) |
| road-map | 205 | 5 | 4 | 4 | |
| road-rules | 183 | 5 | 4 | 3 | |
| schedules | 311 | 4 | 4 | 4 | systemd 255 options named; 0 section pointers |
| software | 308 | 5 | 5 | 4 | |
| system | 276 | 5 | 4 | 4 | |
| time-server | 110 | 4 | 4 | 4 | RFC 5905 sections 7.3 and 9; RFC 2132 section 8.3 |
| traffic-shaping | 275 | 5 | 4 | 4 | the pipe-and-waiting-line story is excellent |
| tunnel | 329 | 5 | 5 | 4 | |
| uplink | 451 | 5 | 5 | 4 | honest about PPPoE adoption |
| usage | 238 | 5 | 4 | 3 | wiki front page; 0 section pointers |
| wireless-network | 612 | 4 | 5 | 5 | 17 sources |

- Kid: 5 in 22 of 28 chapters.
- Expert: 5 in 13.
- Sources: 5 in 5, 4 in 16, 3 in 7.
- Every chapter has all seven required sections, in order.
- The app shows them unchanged: on `/c/time-server` the "Learn" headings equal the chapter's headings, each one level down. A test keeps every field's `?` link landing on a heading.

## Docs truth table

T means true, S stale, F false, P partly true.

| # | Claim (where) | Result | Evidence |
|---|---|---|---|
| 1 | 28 jobs (README:14) | T | registry test asserts 28; 28 `/c/<job>` pages answer 200 |
| 2 | 1,337 tests: 83 / 1,052 / 202 (README:389) | T | check.log |
| 3 | board binary 6,647,752 bytes (README:401) | T | check.log, step 4 |
| 4 | budget 8,000,000 (README:92) | T | `check.sh:29` |
| 5 | workspace forbids `unsafe` and denies `unwrap` / `expect` (README:329) | T | `Cargo.toml` `[workspace.lints]` |
| 6 | wickd: 135 crates on the board's target (README:404) | T | `cargo tree` count: 135 |
| 7 | `--dev` only with the simulated machine (README:39) | T | `cli.rs:196`, test `:309` |
| 8 | scopes: read sees look, plan adds propose, apply sees all five (README:78) | T | `mcp.rs:242-244` |
| 9 | legacy `initialize` clients work (README:79) | T | curl `initialize` returned a result |
| 10 | a missing header is an error (README:55-59) | T | without `Mcp-Method`: 400 |
| 11 | the 31 server parameters (README:276-306) | T | 31 of 31 match the code |
| 12 | TLS 1.3 and 1.2 only (README:217) | T | `tls.rs:98` |
| 13 | journal BLAKE2b-256, keyed (README:309) | T | `secrets.rs:108` `Blake2bMac<U32>` |
| 14 | handover for name lookup, tunnel, address pool (README:424) | T | 6 `HANDOVER = true` way files; MCP handover plan: one high-impact step |
| 15 | all job pages answer 200 (README:405) | T | 28 job pages plus `/`, `/guide`, `/lifecycle`, `/graphs`, `/old/*` |
| 16 | the simulated folder is `wickd-simulated` (README:82) | T | `main.rs:277` |
| 17 | the helper's unit is `Type=notify` (README:149) | T | `wick-helper.service:31` |
| 18 | "Exact pins" (Cargo.toml:15) | F | `pem = "4"` |
| 19 | keep window 90 s (GLOSSARY:45) | T | `KEEP_WINDOW` default |
| 20 | agent token is 256 random bits (GLOSSARY:59) | T | `secrets.rs:48` `TOKEN_BYTES = 32` |
| 21 | road marks 1 to 7 in `0x07000000` (GLOSSARY:150) | T | `firewall.rs:340,355` |
| 22 | door mark `0x08000000` (GLOSSARY:149) | T | `firewall.rs:347` |
| 23 | rule numbers 10000 to 19999 (GLOSSARY:227) | T | `road_rules/mod.rs:75,85` |
| 24 | trust anchors 20326 and 38696 (GLOSSARY:129) | T | IANA `root-anchors.xml` |
| 25 | five MCP tools (GLOSSARY:58) | T | `tools/list`: look, propose, apply, keep, undo |
| 26 | 28 jobs, all built (architecture:68) | T | registry |
| 27 | router package depends on serde, serde_json, x25519-dalek (architecture:80) | S | also `qrcode` |
| 28 | "there is no way choice, A31" (architecture:214) | S | A67; the address pool has a Way field |
| 29 | "Jobs never import jobs" (A33) | F | `route_metric.rs:44` and others (CD3-02) |
| 30 | `wick_names` and `wick_shaping` tables (A22) | T | `forced.rs:44`; `traffic_shaping/table.rs` |
| 31 | tabs 68 items, sidebar 144 (architecture:230-234) | T | layout JSON: 68 (20 without a job), 144 (43), simple 28 |
| 32 | idle health tick every 10 s (architecture, step 7) | T | `health.rs:35` |
| 33 | only `/login`, `/style.css`, `/keep.js` are public (lifecycle.md) | T | `guard.rs:575` |
| 34 | `start` recovers before anything else (lifecycle.md) | T | `lifecycle.rs:366` comes before probe and load |
| 35 | doc tables equal the `/lifecycle` page | T | script compare (66 of 66) |
| 36 | "All 28 jobs are built" (writing-a-job:3) | T | registry |
| 37 | "change its 27" (writing-a-job:680) | S | the test asserts 28 |
| 38 | `PlannedAgain { why }` (writing-a-job:119) | S | `watched` field, `job.rs:361` |
| 39 | four card kinds; "Four jobs have a card" (writing-a-job:122, 849) | S | `NewTunnelEnd` |
| 40 | `FirewallTable` jobs list (writing-a-job:116-118) | S | name lookup, `mod.rs:87` |
| 41 | four jobs can never be scheduled (writing-a-job:753) | T | `schedules/mod.rs:102-107` |
| 42 | needs are looked up in four folders (writing-a-job:302) | T | `linux.rs:60` |
| 43 | `RECORD_ANSWERS` = 4 (writing-a-job:761) | T | `applier.rs:179` |
| 44 | settings capped at 256 KiB (writing-a-job:743) | T | `lifecycle.rs:84` |
| 45 | the ten named guardian tests exist (writing-a-job, section 13) | T | grep: 10 of 10 |
| 46 | "Twenty-seven jobs"; uplink ways list (jobs/mod.rs:2) | S | 28; PPPoE missing |
| 47 | "All 27 are built" (registry.rs:6) | S | 28 |
| 48 | second Wi-Fi name, Wake-on-LAN, IPv6 doors not built (manual 00:132) | F | A77, A79, A82; shown at `/guide` |
| 49 | budget 7,000,000 (CONTRIBUTING:98) | S | 8,000,000 |
| 50 | "switching is not offered" (CHANGELOG:75) | S | A67 |
| 51 | parity 1.29 rows 7, 68, 69 not built (parity:768, 829-830) | S | `uplink/mod.rs:651`, devices `wake`, ipv6 `delegated` |
| 52 | PPPoE counted as built (parity, WAN 94 %) | P | the way exists; it cannot be chosen on a running router (CD3-01) |
| 53 | option 42 is RFC 2132 section 8.3 (time_server/mod.rs:15) | T | rfc-editor.org |
| 54 | 1492 from RFC 2516 section 7 (pppoe.rs:13) | T | rfc-editor.org |
| 55 | forced DNS answers "a home device" (name-lookup.md:281) | P | main bridge only (CD3-14) |
| 56 | cargo deny and cargo audit not run; CI requires them (README:414) | T | true as stated; CI has never run (no remote) |

Totals: 40 true, 11 stale, 3 false, 2 partly true.

## Citations

| # | Citation (where) | Checked against | Result |
|---|---|---|---|
| 1 | RFC 2516 section 7: the MRU must not be negotiated above 1492 (`pppoe.rs:13-14`) | rfc-editor.org | confirmed, word for word |
| 2 | RFC 2132 section 8.3: NTP servers, option 42 (`time_server/mod.rs:15`, manual) | rfc-editor.org | confirmed |
| 3 | RFC 9915, January 2026, obsoletes RFC 8415 (`writing-a-job.md:559`) | rfc-editor.org info page | confirmed |
| 4 | RFC 4787 REQ-9: hairpinning (GLOSSARY:195) | rfc-editor.org | confirmed |
| 5 | RFC 9096: preferred 2700 s, valid 5400 s (parity ipv6; the ipv6 job) | rfc-editor.org, section 4 | confirmed |
| 6 | RFC 8375: `home.arpa` (GLOSSARY:215) | rfc-editor.org | confirmed |
| 7 | RFC 6092 REC-7: unique local addresses not forwarded (architecture O23) | rfc-editor.org | confirmed |
| 8 | RFC 6092 section 2 for "pinhole" (GLOSSARY:148) | rfc-editor.org | partly: section 2 is the "Overview". It describes configured exceptions; the word "pinhole" is not used |
| 9 | IANA root keys 20326 (KSK-2017) and 38696 (KSK-2024) (GLOSSARY:129, A70) | `data.iana.org/root-anchors/root-anchors.xml` | confirmed (valid from 2017-02-02 and 2024-07-18) |
| 10 | RFC 7084 G-4, L-4, WPD-1 (parity ipv6, manual) | rfc-editor.org | confirmed |
| 11 | Mozilla, "Canary domain - use-application-dns.net" (`forced.rs:16-20`) | support.mozilla.org | could not check: the page did not load for an automated reader |
| 12 | netfilter bug 1737, `meta hour` and time zones (`access-rules.md` Sources) | bugzilla.netfilter.org | could not check: bot wall (Anubis) |

## Process

- **Commits since `7d10f4e`:** 141 in total, 11 merges and 130 others.
  - The messages are plain and name what changed and the finding or row behind it, for example "PPPoE: traffic shaping's queues are put back within a minute when ppp0 is made again".
  - Commits are one feature or finding each.
  - The largest non-merge commit is `c7a1b2a` (20 files, +1,020).
- **Reports before fixes.** The round-2 reports are in `7d10f4e` (00:35); the fix merges follow from 01:34. The batch-5 builder records were committed before their merges (`f844249`, `c27f052` ... then `0bf3549` ...).
- **Merge discipline.** One merge commit per branch, tests green after each, and every conflict listed with how it was joined (`batch5-integration.md` section 1). Merged branches were deleted: only `dev/firmware` and `main` remain. But `main` was never moved, and there are no tags (CD3-20).
- **Fix records point to tests.** Each `round2-fixes-*.md` table has a Tests column with test paths (`round2-fixes-jobs.md` section 1). The batch-5 records name their tests too.
- **Gates.** `scripts/check.sh` runs six numbered gates in order: the compiler, fmt, clippy, tests, the board binary with its budget and a fixture check, and the supply chain. It says plainly when a gate did not run. CI calls the same script, but has never run (CD3-20).
- **Decision records.** A1 to A101 carry dates, code and sources; Open has owners and next steps; the integration record lists its own leftover drift. Honest. The drift itself was not fixed before judging (CD3-06 to CD3-08).
- **Open-source files.** MIT and Apache-2.0 licence texts, `SECURITY.md` (private advisory; a TODO for a second contact), `CONTRIBUTING.md` (one stale number), `CHANGELOG.md` (no batch-5 entry, CD3-07).
- **Fixture sanitising.** `scripts/sanitize-fixtures.py` reports first and changes nothing without `--write`. My run: "0 file(s) to clean", and two public addresses listed for review. `programs::private_values` passes. My own scan of every tracked file found no MAC address other than stand-ins, documentation addresses and test patterns, and no personal e-mail address.

## Top 5 deepening candidates

1. **One handover seam.** Fold the address pool's private `Handover` table and `kept_answers` into the concept: a joint step that `Proposal::handover` checks against both ways' declarations, only inside a handover.
   - Locality: handover logic in one place, not three.
   - Leverage: the uplink and wireless handovers (CD3-01) then reuse it.
   - Smaller standing reach: the dnsmasq way loses NetworkManager's commands (CD3-03).
2. **Make wickd's part an interface.** Replace the closed `WickdCard` enum and the server's eight job imports with a card drawer the job provides. It would take a small `WickdFacts` interface the server implements (logins, the journal chain, approvals, kept backups, the one-time file).
   - The server then deletes cleanly with any job.
   - The "no job list" test can scan every server file (CD3-11).
3. **Deepen the server `Lifecycle`.** It has 45 public methods. Keep look, propose, apply, approve, keep, undo and tick behind a small interface. Move layouts, approvals, the journal chain, the guard banner and adoption bookkeeping to a facts module. Stop handing out `machine()`, `concepts()` and `journal()`. The interface is the test surface: fewer methods, fewer cross-cutting tests.
4. **Move the shared words out of jobs.** Put `programs/health.rs` (the results path, file and reader) and `net.rs::safe_name` in place, and give the backup job the list of jobs as an argument. Then A33 can be a test, and the registry cycle goes (CD3-02).
5. **Needs that can name a kernel feature, and big jobs split inside.**
   - Add `Thing::KernelModule` (or a `Way::available(facts)`) so `in_use` goes back to a positive claim and a third way plugs in without edits (CD3-09).
   - Split `wireless_network/mod.rs` and `gatekeeper/mod.rs` into internal modules (guest SSID, roaming, Enterprise, channels; zones, forward rules, marks, lists) behind the same `Job` impl: locality with no change to the interface (CD3-12).

## Round-2 re-check

**Code (`round2-code.md`).**

| ID | Result | Evidence |
|---|---|---|
| CD-01 | Partly fixed | `FromWickd { at_restart, card, after_keep }` (`core/src/job.rs:294-391`) replaced the boot and keep lists; `boot.rs` has no job list. Remaining: `NOT_SCHEDULABLE` (`schedules/mod.rs:102-107`); one `WickdCard` variant per job; the guarding test scans 3 server files (CD3-11) |
| CD-02 | Fixed | `machine::SETTINGS_FOLDER` and `STATE_FOLDER` (`machine.rs`); apply mode refuses other folders on the real machine (A47) |
| CD-03 | Partly fixed | 9 sites down to 3 job-to-job imports, plus backup to registry (3 calls) and `server/account.rs:209` (CD3-02) |
| CD-04 | Partly fixed | `Way::PARAMETERS`, the `in_use` contract and its test are in. `tunnel/mod.rs:62,70` `MOST_PEERS` is still job-level although only WireGuard uses it. `route_metric.rs:276-278` still claims on "any uplink". A new instance in traffic shaping (CD3-09) |
| CD-05 | Fixed | `NO_SWITCH`, `Standing`, `check_standing` (`concept.rs:456-650`); MCP `way=pppoe` refused; handovers where both ways take part |
| CD-06 | Partly fixed | `Changes::lines` and `plan::shown` exist; 9 "Line {}:" copies, `take(40)`/`take(12)` and `IDLE_SECONDS` remain (CD3-19) |
| CD-07 | Fixed | typed `Verdict` in the results file and in load balancing (`route_metric.rs:41`) |
| CD-08 | Fixed | sharing refused while the hash policy is unread (`route_metric.rs:302-305`) |
| CD-09 | Fixed (its items); the same kind of drift recurred | every listed item was corrected; new count and list drift in CD3-05 and CD3-06 |
| CD-10 | Fixed | `git ls-files .cargo` shows only `config.toml` |
| CD-11 | Fixed | `[workspace.lints]` forbids `unsafe` and denies `unwrap` and `expect`; clippy clean |
| CD-12 | Partly fixed | `handler_tests.rs`: 10 tests through the real app. `has_function` is still name-only (`places.rs:373-376`); no registry-wide parameter-wiring test |

**Docs and process (`round2-docs-process.md`).**

| ID | Result | Evidence |
|---|---|---|
| DP-01 | Fixed (has never run in CI) | `scripts/check.sh`, `.github/workflows/check.yml`, `rust-toolchain.toml`, `--locked`; no remote, so CI and the supply-chain gate have never run (CD3-20) |
| DP-02 | Fixed | test `no_list_item_in_any_chapter_is_cut` (`server/src/html.rs`) |
| DP-03 | Partly fixed | licences, SECURITY, CONTRIBUTING, CHANGELOG added. CHANGELOG has no batch 5 (CD3-07); no tags; SECURITY's second contact is a TODO |
| DP-04 | Fixed | dated status notes under the round-1 fixes (`53728c9`) |
| DP-05 | Regressed (new contradictions) | parity 1.29 rows 7, 68, 69 against parts 1 and 2 (CD3-08) |
| DP-06 | Fixed | `/guide` and `/guide/glossary` answer 200; the intro and glossary are built in |
| DP-07 | Regressed (same kind) | the intro chapter calls three built parts not built (CD3-04); the suggested test was not added |
| DP-08 | Fixed | A20 says "corrected 2026-12-01, DP-08" and names both ticks |
| DP-09 | Fixed | Decided has Date, Code and Source; Open has Owner and Next step |
| DP-10 | Partly fixed | all 28 chapters have Sources; section pointers are thin in 12 (CD3-15) |
| DP-11 | Fixed | sanitiser script plus `programs::private_values`; my scan found no private value |
| DP-12 | Partly fixed, then regressed | section 12 has Sources and section 1 is current; new drift in sections 4, 13 and 15.14 (CD3-05) |
| DP-13 | Mostly fixed | commits per feature; merged branches deleted; `main` not fast-forwarded; no tags |

## Could not test, and why

- Apply mode, keep and undo on a machine; where a plan in flight shows on `/lifecycle`. My brief allows the simulated machine in observe mode only, and rule 3 forbids the real machine.
- CI, `cargo deny` and `cargo audit`: there is no remote, and installs are not allowed.
- The board build from scratch. The gate reused the existing artifact (`Finished ... 0.09s`); building elsewhere was not needed.
- Two citations: the Mozilla and netfilter pages did not load for an automated reader.
- Forced DNS on a second home network (CD3-14): read from the code only.
- The full walk of 342 requests in the README: I fetched the 28 job pages and the core pages, not every old menu item.

## What is genuinely good

- Safety enforced by the compiler, not by care: no `unsafe`, `unwrap`, `expect` or `panic!` in production code, and every index guarded.
- `Concept`: a deep module with 13 methods that keeps every rule for 28 jobs. The handover was added once in core and the concept, with tests that check each half against its own declaration (`job.rs:938-951`).
- Declarations as data. Every command a way may run is rated, and the reason is said to people ("restarts the time service; the router's clock keeps running"). A step's impact cannot be lowered by the way (`a_way_cannot_lower_a_steps_impact_itself`).
- The lifecycle view is generated from one list and checked three ways. The running page and the doc agree to the function.
- Headers on all 164 files that a non-programmer can read. The batch-5 ones (PPPoE, forced DNS, the pool's handover, the root helper) are as good as the originals, with honest limits and "to verify on the board" notes.
- The manual: stories a child can follow (the pipe and the waiting line; the house with many doors) and sources an expert can check. Five citations I fetched match word for word (RFC 2516 section 7, RFC 2132 section 8.3, RFC 4787 REQ-9, RFC 6092 REC-7, the IANA key tags).
- The README's numbers are all true: tests, size, crates, and all 31 server parameters.
- Honest records: the integration record lists the drift it left, and the README says what has not run on the board.
