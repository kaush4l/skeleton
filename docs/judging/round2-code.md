# Round 2 judging: Code, and Self-documented project

Judge: `code`. Bench: the deep-module vocabulary (module, interface, implementation, depth,
seam, adapter, leverage, locality; the deletion test; "the interface is the test surface";
"one adapter = hypothetical seam, two = real") and the project's own words from `GLOSSARY.md`
(job, way, concept, look, plan, keep, undo...).

## Verdict

| Department | Verdict |
|---|---|
| **Code** | **strong** |
| **Self-documented project** | **strong** |

**Code: strong.** The core shape is right and it held through the 4-batch merge. `Concept`
(`packages/router/src/concept.rs`) is a genuinely deep module: eleven methods hide declared-look
checking, typed-value checking, way-own settings, plan rating, the advanced-setting rule and the
settings file shape, and every sampled job is tested through it. The `Way` seam is real in 10 of
27 jobs (two adapters each), and the `Machine` seam has two adapters (`linux`, `simulated`).
There is no `unsafe`, and a clippy run with restriction lints found zero `unwrap`, `expect` or
`panic!` outside tests. Dependencies match the rule exactly. 889 tests pass, almost all named as
sentences. It is not exemplary because locality leaks at the edges: the server keeps per-job facts
keyed by job id (a new firewall job must edit `server/src/boot.rs`, and the guide says the server
never changes); jobs import other jobs' code at nine production sites; jobs hard-code `/etc/wick`
and `/var/lib/wick` while the server lets the owner move both; and a third way to an existing job
still edits the job's file (no way-level parameters, way-shaped job types). Helpers such as
"strip control characters and cap length" exist in 24 copies with six bare numbers.

**Self-documented project: strong.** All 132 source files open with a `//!` header; job files
follow the guide's order (plain story, expert terms, what is read, what Apply does), and a
newcomer can rebuild the program from headers alone. The glossary is complete for every word I
met. The lifecycle tables in `docs/lifecycle.md` and the `/lifecycle` page come from one list and
a test keeps them equal; the running page even marks where a plan in flight is. It is not
exemplary because the prose around the checked tables drifted after the merge (a function that no
longer exists, "nothing else in the background", "the four built jobs", a crate description that
names a "Concept trait" core no longer has), and the job guide omits two things a contributor will
hit (the boot list and way-only parameters).

## Build and environment

| Field | Value |
|---|---|
| Repo, branch, commit | `wick-router`, `dev/firmware`, `7738fa9401ab758c5532351d4664366c83bfdcd9` (`git rev-parse HEAD`) |
| Binary | prebuilt `wickd` (macOS arm64, release), SHA-256 `a29091a77b8ba67f6afe247872e56966fb8e0b7de3c28f7bcc320edbb0fe7bcd` (checked with `shasum -a 256`) |
| Judge role | `code` (departments: Code, Self-documented project) |
| Date (UTC) | 2026-12-01, about 04:50 to 05:20 |
| Ports | 127.0.0.1:8211 only |
| Machine | `--machine simulated` only; settings folder under `scratchpad/judge-r2/code/settings` |
| What ran | `cargo test --workspace` (once); `cargo tree -e normal --depth 1`; `cargo clippy --workspace --lib --bins -- -W clippy::unwrap_used -W clippy::expect_used -W clippy::indexing_slicing -W clippy::panic -W clippy::arithmetic_side_effects` with `CARGO_TARGET_DIR` in the scratch folder; `wickd --machine simulated --dev` in observe mode, then apply mode (one hostname change proposed, applied and undone on the simulated board), then observe mode with a hand-edited copy of `name-lookup.json`; `curl` of `/lifecycle`, `/api/jobs/name-lookup` and MCP `look`/`propose`. Every server I started is stopped; port 8211 is free. |
| Repo changes | none, except this report |

## Findings, ranked

Counts: Critical 0, High 0, Medium 4, Low 8.

### CD-01 (Medium): the server keeps per-job facts by job id; the job guide says it never changes

- **What happened.** Four lists of job ids, each a fact about one job, live away from that job:
  `REAPPLIED_AT_BOOT` in `server/src/boot.rs:47-59` (which jobs the kernel forgets at a restart),
  `RESTORE_JOB = "backup"` and the `schedule::JOB` branch in `Lifecycle::finish_keep`
  (`server/src/lifecycle.rs:80`, `:645`, `:662`), the `match job { "admin-access" | "system" |
  "schedules" }` in `wickds_own_card` (`server/src/pages.rs:199-226`), and `NOT_SCHEDULABLE` in
  the schedules job (`packages/router/src/jobs/schedules/mod.rs:97-102`). The server names six jobs
  in production code (`admin_access`, `devices`, `system`, `backup`, `schedules`, `health_checks`).
- **Evidence.** `docs/writing-a-job.md:28-29` ("anything in the server ... find a new job through
  the registry ..., with no change of their own") and `:527` ("Nothing else"). `REAPPLIED_AT_BOOT`
  appears nowhere in `docs/writing-a-job.md` (`grep -n REAPPLIED docs/writing-a-job.md`: no hit).
- **Why it matters.** Locality: whether a job's work survives a reboot is a property of the job,
  but it is decided in the server. A contributor who follows the guide to add a firewall-family
  job (its own nftables table, A22) gets a table that is gone after a reboot and never put back,
  silently. That is the B-02 "fail-closed at boot" property, for future jobs.
- **Smallest fix.** Make the facts part of the declaration: `About { lost_at_restart: Option<&str>,
  schedulable: Result<(), &str>, .. }`, read by `boot.rs` and the schedules job instead of the two
  lists. Until then, add a "Does a restart wipe your work?" step to section 14 of the guide that
  names `REAPPLIED_AT_BOOT`.

### CD-02 (Medium): jobs hard-code `/etc/wick` and `/var/lib/wick`; the server lets the owner move both

- **What happened.** The server takes the settings folder from `--settings` (`server/src/main.rs:133-139`)
  and the state folder from `state` in `wickd.json` (`main.rs:196-199`; README "`state` Folder for
  the journal and the pending-apply record"). Jobs assume the defaults:
  `backup/mod.rs:109` `SETTINGS_FOLDER = "/etc/wick"` (and `settings_path`, `:519-521`),
  `admin_access/wickd.rs:27` `WICKD_JSON = "/etc/wick/wickd.json"`,
  `system/mod.rs:79` `CHANGE_JOURNAL = "/var/lib/wick/journal.log"` (it even says so at `:528`:
  "wickd may keep it in another state folder"), `health_checks/mod.rs:111,115`,
  `schedules/mod.rs:92`, `backup/mod.rs:112-119`.
- **Evidence.** `Lifecycle::restored_settings` reads each restored file at
  `wick_router::jobs::backup::settings_path(id)` (`server/src/lifecycle.rs:713`), that is
  `/etc/wick/<id>.json`, then saves it into the real settings folder (`save`, `:786-797`). With
  `--settings /x` on a real machine, backup copies `/etc/wick` (not `/x`) and a restore writes into
  `/etc/wick`. Not run on a real machine (rule 3); read from the code.
- **Why it matters.** Two truths for one fact. Moving `state` splits wickd's state: the journal and
  undo record move, the health results, timetable and backups do not. Customizability claimed at
  the server is not honoured by the jobs.
- **Smallest fix.** Hand the folders to the jobs instead of retyping them: one `Folders` fact the
  server puts in front of every look (or a `Machine::folders()`), used by these seven constants.
  Or, smaller: refuse a non-default `--settings`/`state` on the linux machine and say why.

### CD-03 (Medium): jobs import other jobs' code; copies of other jobs' paths are not tied to them

- **What happened.** A23 forbids reading another job's settings, and no job does. But nine
  production sites import another job's module, and one job imports another job's *way*:
  - `load_balancing/route_metric.rs:36,55,116,129-130,262` use `health_checks::{STATE, read_state, CheckState}`;
  - `load_balancing/route_metric.rs:143` calls `crate::jobs::uplink::cable::wifi_safe_name` (a helper inside another job's way file);
  - `hosting/nm_dnsmasq_curl.rs:197,316` use `name_lookup::HOME_ARPA`; `:205` and `name_lookup/mod.rs:575` use `address_pool::router_names`;
  - `uplink/wifi_client.rs:46` uses `wireless_network::Passphrase`;
  - `admin_access/wickd.rs:89`, `health_checks/mod.rs:749` and `server/src/account.rs:209` use `devices::safe_name`;
  - `backup/mod.rs:506,514` call `crate::registry::built()` and `PLANNED` (a job depends on the list of all jobs, which depends on it).
  Meanwhile `hosting/nm_dnsmasq_curl.rs:49,50,62` retype name lookup's and door forwarding's file
  paths as literals; nothing tests that they still equal `name_lookup::HOSTS_FILE`,
  `name_lookup::DROP_IN` or `door_forwarding::nftables::TABLE.file`
  (`grep -rn "name_lookup::HOSTS_FILE" packages/router/src`: no hit).
- **Why it matters.** The deletion test fails at the job level: delete `devices` and
  `admin_access`, `health_checks` and the server break; rename name lookup's hosts file and the
  hosting page silently reads "no such file". The guide already says the right thing
  (`docs/writing-a-job.md:562-566`: shared builders go in `programs/`, not in one job imported by
  another); the code does not follow it everywhere.
- **Smallest fix.** Move the shared words to the shared layer: `safe_name` and `router_names` to
  `net.rs`; the WPA `Passphrase` and a `ProfileName` (replacing `wifi_safe_name`) to `net.rs`;
  the health results file format and its reader to `programs/` (beside the other readers); the
  paths one job leaves for another as `pub const` in `programs/dnsmasq.rs` and `programs/nft.rs`.
  Give backup the job ids by argument instead of calling the registry.

### CD-04 (Medium): a third way to an existing job still edits the job

- **What happened.** The promise is "a new way is a new file plus one `.way(...)`"
  (`docs/writing-a-job.md:57`, A14). Four things break it for the jobs added since round 1
  (dry run below):
  1. `WayAbout` has no `parameters` (`core/src/job.rs:212-231`), so a way-only tunable lives in
     the job: `tunnel/mod.rs:55-63` `MOST_PEERS`, "how many other ends ... one WireGuard tunnel may
     list", sits on the job that also has a Tailscale way.
  2. Job types and words are shaped by today's way. `name_lookup/mod.rs:420-430` holds `Forward`,
     one variant per way, and `drop_in_text`/`dnsmasq_steps` (`:440`, `:583`) branch on it.
     `load_balancing/mod.rs:164,169` put NetworkManager's `profile` and `configured` cost in the
     job's `Seen`; its form help, a problem and a column name say "NetworkManager" (`:274`, `:363`,
     `:421`).
  3. Which way is running is decided by each way's `in_use`, with no rule that only one may say
     yes: `upstream.rs:117-119` is `facts.home.shared && !seen.encrypted` (it claims anything that
     is not the other way), `route_metric.rs:194-196` is "any uplink exists". Adoption takes the
     first way that says yes (`concept.rs:416-427`), so a third way must be listed first or an
     existing way's file must change.
  4. Way-shared logic that is not way-specific is private to one way: `upstream_of`
     (`route_metric.rs:262`) turns health results into the job's `Upstream`; a second
     load-balancing way would copy it.
- **Why it matters.** Dynamism is the owner's stated bar. The seam is real, but its interface is
  not yet small enough for a third adapter to plug in without touching the first two.
- **Smallest fix.** Add `parameters: &'static [Parameter]` to `WayAbout`, stored in
  `way_settings`; move each job's "both ways do it" machinery into a shared file the ways import
  (`name_lookup/dnsmasq_common.rs`), not the job; add a `Concept` test that on every recorded
  board at most one way of each job is `in_use`.

### CD-05 (Low): switching ways is refused on the form but happens on a hand edit, with no handover

- **What happened.** `Concept::propose` refuses a way change ("needs a handover plan ... not
  written yet", `concept.rs:395-398`), and the guide says "The active way is the one adopted at
  first start" (`docs/writing-a-job.md:575-578`). But `Concept::load` makes whatever way the file
  names active (`concept.rs:451-457`), and the glossary's "way" row says "The owner's settings say
  which way is active". `load` also accepts a way whose needs are missing, after which every
  propose is refused even if another way could run (`concept.rs:386-388`).
- **Evidence.** Changed `"way": "upstream"` to `"resolved-dot"` in the scratch copy of
  `name-lookup.json`, restarted, MCP `propose {"servers":"9.9.9.9 dns.quad9.net"}`: the DNS-over-TLS
  way planned "Give the router's resolver the servers to ask over TLS, and restart it" plus the
  dnsmasq step. No step stops what the old way runs. (File restored afterwards.)
- **Smallest fix.** Pick one story. Either `load` refuses a way that differs from the adopted one
  until handover plans exist, or the guide and the Way field say "edit `way` in the file to switch;
  the next plan does not stop the old program".

### CD-06 (Low): duplicated helpers and bare numbers that A15 says do not exist

- **What happened.**
  - "Read a list field line by line, a problem names its line": 16 copies in 15 job files
    (`grep -rn 'format!("Line {}: {' packages/router/src/jobs`), plus one generic helper,
    `read_lines`, private to `name_lookup/mod.rs:310`. Six copies also re-skip blank lines that
    `Field::accept` already removed (`core/src/field.rs:154`).
  - "Strip control characters and cap the length": 24 copies; 14 use bare numbers 20, 32, 40, 50,
    60, 80 (`core/src/job.rs:434`, `net.rs:159,207,355`, `address_plan.rs:184`, `clock.rs:42`,
    `server/src/html.rs:48`...).
  - One fact, several constants: `"wick-lan"` (`programs/dnsmasq.rs:72`,
    `home_network/nm_bridge.rs:37`, `ipv6/nm_dnsmasq.rs:47`); `DNS_PORT = 53`
    (`gatekeeper/mod.rs:272`, `health_checks/mod.rs:468`); `server/src/health.rs:35`
    `IDLE_SECONDS = 10` retypes `health_checks::TEST_EVERY.default`; the password policy
    `15`/`256`/`"wick"` `< 20` inline in `server/src/secrets.rs:103,106,113`, and `256` again in
    `server/src/pages.rs:358`.
  - The board's bridge names as literals in four jobs' adoption (`gatekeeper/mod.rs:615-616`,
    `address_sharing/wick_table.rs:104`, `usage/link_counters.rs:88`, `address_pool/dnsmasq.rs:50`)
    while `home_interfaces` already holds the home bridge for the server (`config.rs:425`).
- **Smallest fix.** `Changes::lines(key, read) -> Result<Vec<T>, Vec<Problem>>` in core; one
  `shown(text, most)` with two named caps; one constant per fact. (Literal table below.)

### CD-07 (Low): the health verdict crosses the job boundary as a string

- **What happened.** Core has `Verdict` (`core/src/health.rs:53`). The results file stores it as a
  word (`health_checks/mod.rs:351`, `verdict_word` at `:667`), and load balancing compares strings:
  `Upstream.verdicts: Vec<String>`, `*v != "unknown"`, `*v == "down"`
  (`load_balancing/mod.rs:181,188-189`). `CheckState.kind` is a `String` too.
- **Why it matters.** One idea, two representations; a typo in either word is a silent "up".
- **Smallest fix.** Derive `Serialize`/`Deserialize` on `Verdict` and use it in the results file
  and in `Upstream`.

### CD-08 (Low): load balancing's hash-policy change is not undone when it could not be read

- **What happened.** `route_metric.rs:320-332`: when `seen.hash_policy` is `None` (the `/proc`
  file unreadable), the step still runs `sysctl -w net.ipv4.fib_multipath_hash_policy=1` but adds
  no undo for it. The same way refuses a cost change it cannot undo exactly (`:218`).
- **Why it matters.** The guide's rule 10.5 ("undo puts back exactly what was seen"); a kept or
  undone plan may leave the hash policy changed until reboot.
- **Smallest fix.** In `check`, refuse sharing when the hash policy was not read, as for costs.

### CD-09 (Low): docs that drifted in the 4-batch merge

- `docs/architecture.md:287` (A20) says "one keep tick a second and nothing else in the
  background"; `server/src/main.rs:24-27` and `server/src/health.rs:1` say there are two ticks
  (keep plus schedules, and health).
- `docs/lifecycle.md:138`: "`Lifecycle::screen` looks through the active way"; there is no
  `fn screen` in `server/src/lifecycle.rs` (it is `screen_with`, `:383`). The prose outside the
  checked markers is not tested.
- `docs/writing-a-job.md:3-4`: "Read it with the four built jobs open"; 27 are built.
- `docs/writing-a-job.md:610`: "Look at `/lifecycle`: your job and way files appear in it"; only
  the active way appears (`server/src/places.rs:276-282`).
- `packages/router/src/registry.rs:3-8` tells you to "move its line from `PLANNED` to `built`";
  `PLANNED` is empty (`:54`) but still has six call sites (`server/src/api.rs:40`,
  `lifecycle.rs:392`, `pages.rs:163`, `mcp.rs:430`, `schedules/mod.rs:522`, `backup/mod.rs:514`).
- `core/Cargo.toml:6` describes "the Concept trait" (core has `Job` and `Way`; `Concept` is a
  struct in the router package); `packages/router/Cargo.toml:6` says "one file per router job
  (concept)" (it is one folder per job).
- `README.md:136` (suggested `ReadWritePaths`) misses folders ways now write: `/etc/systemd`
  (schedules timers, the resolved drop-in, the dnsmasq unit), `/var/lib/wick-hosting`,
  `/var/lib/wick-name-lookup`, `/var/lib/wick-traffic-shaping`, `/var/lib/wick-dnsmasq`.
- **Smallest fix.** Edit the sentences; extend the places test to check every `` `Type::fn` ``
  named in `docs/lifecycle.md` prose exists.

### CD-10 (Low): a tracked file holds a private machine path

- `.cargo/config.toml.backup-drive` is tracked (`git ls-files .cargo`) and line 4 names a folder
  on one person's external drive. Nothing reads the file. **Fix:** remove it from the repo.

### CD-11 (Low): the safety properties hold but nothing enforces them

- No crate has `#![forbid(unsafe_code)]` (`grep -n '^#!\[' core/src/lib.rs packages/router/src/lib.rs server/src/main.rs`: no hit) and there is no `[workspace.lints]`.
  In fact there is no `unsafe` anywhere, and the restriction-lint run reported 0 `unwrap_used`,
  0 `expect_used`, 0 `panic` outside tests (log: `scratchpad/judge-r2/code/clippy-restrict.log`).
  It flagged 50 indexing and 21 slicing sites; every one I opened in input-parsing code is guarded
  by a length check first (`programs/nmcli.rs:225,240`, `programs/date.rs:37`, `probe.rs:158`).
  Two `unreachable!` on constant input remain (`guest_network/mod.rs:124`, `name_lookup/mod.rs:187`).
- **Why it matters.** M-03 and P-04 are met today by discipline; the next contributor gets no
  warning. **Fix:** `#![forbid(unsafe_code)]` in the three crate roots and
  `[workspace.lints.clippy] unwrap_used = "deny"`, `expect_used = "deny"` (tests allowed).

### CD-12 (Low): test gaps at the handler level and in the places test

- `server/src/pages.rs` and `server/src/api.rs` have 0 tests; no `actix_web::test` exists
  (round-1 CD-11, still open). The guard is tested as a pure function (`decide`), so CSRF and
  Origin rules are covered there, not through the routes.
- `has_function` (`server/src/places.rs:322-325`) passes when `fn <name>(` appears anywhere in the
  file, so `Job::check` is satisfied by any free `fn check(`; 15 job files now have both a trait
  method and a free function of the same name (see re-check CD-18).
- Nothing tests that each job wires its parameters into fields, changes and `check_file`; all 25
  jobs with parameters do today (checked by grep), by hand.

## Readability

I read every file's first doc comment across `core/src`, `packages/router/src` and `server/src`
(132 files; all 132 start with `//!`). From name and header alone I could tell what every file
does. 48 headers have an explicit "In plain words" paragraph; the rest are plain anyway. Job
headers follow the guide's order. Examples a 10-year-old can follow:
`load_balancing/mod.rs:3-8` (two roads, a spare, "each conversation stays on the road it started
on"); `schedules/wickd_clock.rs:3-7` ("wickd looks at its watch once a minute"); `tunnel/mod.rs:4-7`
("a pipe through the public internet that only its two ends can open"). Experts get RFCs and
standard terms beside them (`name_lookup/mod.rs:12-18`, `road_rules/mod.rs:16-24`).

Jobs sampled in full or nearly (non-test code): load balancing (`mod.rs`, `route_metric.rs` with
tests), name lookup (`mod.rs`, `upstream.rs`), tunnel (`mod.rs`), schedules (`wickd_clock.rs`, the
job header and constants), backup (`plain.rs`, the job header and constants), health checks
(`native.rs`), road rules (header and outline), gatekeeper (parameters and the uplink chain). Six of
the eight were added since round 1.

Where a newcomer slows down:

- `concept.rs` uses five near-synonyms for its private parts: `Building`, `Held`, `HeldWay`,
  `Kept`, `Holding` (`:47`, `:150`, `:165`, `:188`, `:274`). The comments explain them, but the
  names do not tell "the job's box" from "one way's box".
- Long `see` and `plan` functions with nested closures: `route_metric.rs` `sharing` (`:271-345`),
  `name_lookup/mod.rs` `see_dnsmasq` (`:530-578`).
- The trait-method/free-function same name (`fn check` in `impl Job` and a free `fn check`) is now
  in 15 job files (round 1 had it in two).
- Board names in logic (`"br-wick"`, `"br-guest"`) read as magic to someone not on this board.

## Domain mapping

Every job maps to one real networking idea, and every way to one real program. The jobs folder
header (`jobs/mod.rs:1-69`) and the GLOSSARY networking table say the same thing.

| Job | Networking idea | Ways (adapters) | Clean? |
|---|---|---|---|
| uplink | WAN | cable, Wi-Fi client | yes |
| home network | LAN bridge | NM bridge | yes |
| wireless network | access point | hostapd, NM hotspot | yes |
| guest network | isolated zone | its own nft table | yes |
| ipv6 | RA, ULA | NM + dnsmasq | yes |
| tunnel | VPN | WireGuard via NM, Tailscale | yes; one WireGuard-only parameter on the job (CD-04) |
| address pool | DHCPv4 | NM shared, own dnsmasq | yes |
| name lookup | DNS forwarder | plain upstream, DoT via resolved | yes; job holds a per-way `Forward` (CD-04) |
| blocklist | DNS sinkhole | hosts file | yes |
| hosting | local names, DDNS | dnsmasq + curl | yes; retypes other jobs' paths (CD-03) |
| road map / road rules | routes / RPDB | iproute2 | yes |
| load balancing | multi-WAN | route metrics via NM | yes; job words name NM (CD-04) |
| traffic shaping | SQM | CAKE, HTB+fq_codel | yes |
| gatekeeper, door forwarding, address sharing, access rules | firewall, DNAT, NAT, per-device rules | own nft table each (sharing also NM) | yes |
| devices, usage, diagnostics, health checks | clients, accounting, tools, probes | one or two each | yes |
| system, software, backup, schedules, admin access | housekeeping | systemd, apt, gpg/plain, timers/wickd clock, wickd | yes |

**One type per idea.** Mostly yes: `IfName`, `Mac`, `HostName`, `DomainName`, `Cidr` (`net.rs`),
`Prefix` (`address_plan.rs`, a checked block built on `Cidr`), `Days`/`TimeOfDay` (`clock.rs`),
`Ports`/`Protocol`/`Label` (`firewall.rs`). Duplicates and misplacements:

| Idea | Where | Problem |
|---|---|---|
| SSID | `wireless_network/mod.rs:122` `Ssid`; `uplink/wifi_client.rs:142` `NetworkName` | two types, two rule sets (the second is narrower for NM's keyfile); both inside jobs |
| WPA passphrase | `wireless_network/mod.rs:159`, imported by `uplink/wifi_client.rs:46` | shared type lives in one job |
| NM profile name | no type; `uplink/cable.rs:301` `wifi_safe_name` (a bool) used by load balancing | missing checked type |
| health verdict | `core/src/health.rs:53` enum vs strings in the results file and load balancing | CD-07 |
| DNS port, home profile | `DNS_PORT` twice, `"wick-lan"` three times | CD-06 |
| interface in seen state | `String` in many `Seen` structs (`load_balancing/mod.rs:157`, `tunnel/mod.rs:96`) | acceptable: raw machine text, not settings |

**One reader per program output.** `programs/` has one file per program (21 files), each with the
allowance, the look and the parser. Exceptions: `nm_hotspot.rs:101` builds its own `nmcli` look;
`software/apt.rs:142` runs `stat` and `backup/mod.rs:525` runs `ls` with no `programs/` reader; the
health results file reader lives in the health-checks job and is imported by load balancing.

## Customizability (literal table)

Job tunables are in good shape: 25 of 27 jobs declare `Parameter`s (the other two have nothing to
tune), and every one of those 25 wires fields, changes and `check_file`. The gatekeeper's flood
limits are parameters with firewall4's numbers cited (`gatekeeper/mod.rs:88-117`). What remains:

| File:line | Literal | What it is | Suggested |
|---|---|---|---|
| `server/src/secrets.rs:103,106,113`; `server/src/pages.rs:358` | `15`, `256`, `"wick"` and `< 20`; `256` | admin password policy (round-1 residual) | named consts with NIST SP 800-63B as source, or a server parameter for the minimum |
| `backup/mod.rs:109,112,116,119`; `admin_access/wickd.rs:27`; `system/mod.rs:79`; `health_checks/mod.rs:111,115`; `schedules/mod.rs:92` | `/etc/wick`, `/var/lib/wick/...` | folders the server lets the owner move | hand them in (CD-02) |
| `gatekeeper/mod.rs:615-616`; `address_sharing/wick_table.rs:104`; `usage/link_counters.rs:88`; `address_pool/dnsmasq.rs:50`; `admin_access/mod.rs:76` | `"br-wick"`, `"br-guest"` | the board's bridge names as adoption defaults | one constant, ideally from `home_interfaces` |
| `programs/dnsmasq.rs:72`; `home_network/nm_bridge.rs:37`; `ipv6/nm_dnsmasq.rs:47` | `"wick-lan"` | one fact, three constants | one constant |
| `server/src/health.rs:35` | `IDLE_SECONDS = 10` | retypes `TEST_EVERY.default` | use the parameter's default |
| 14 sites, e.g. `core/src/job.rs:434` (40), `net.rs:159` (40), `net.rs:207` (20), `net.rs:355` (80), `address_plan.rs:184` (50), `clock.rs:42` (20), `server/src/html.rs:48` (80) | echo caps | how much of a bad value is shown back | one `ECHO_MOST` (CD-06) |
| `load_balancing/mod.rs:98`; `gatekeeper/mod.rs:119,122` | `MOST_UPLINKS = 8`; `NAMES_TEXT_MOST = 256`, `MOST_OPEN_DOORS = 64` | list limits as consts, while siblings make them parameters (`MOST_SERVERS`, `MOST_DOORS`) | parameters, or say "form cap, not policy" |
| `tunnel/mod.rs:55` | `MOST_PEERS` | a WireGuard-only limit on the job | way-level parameter (CD-04) |
| `server/src/html.rs:640` | `1500` ms | reload delay after the keep countdown | named const |
| `hosting/nm_dnsmasq_curl.rs:49,50,62` | other jobs' file paths | retyped facts | reference the owner's const (CD-03) |
| `route_metric.rs:41` | `/proc/sys/net/ipv4/fib_multipath_hash_policy` | a kernel fact, named | fine |

## Jobs and ways (deletion test)

| Module | Interface | Delete it and ... | Verdict |
|---|---|---|---|
| `Job` trait (`core/src/job.rs:88-118`) | 2 associated types, 6 methods (1 defaulted) | the server needs a `match` over 27 settings types; form, check and page logic spread into pages, MCP and the schedules runner | deep; earns its keep |
| `Way<J>` trait (`:125-180`) | 2 associated types, 9 methods (5 defaulted) | 10 jobs with two programs fork into 20 jobs or if-chains | **real seam**: 10 jobs have two adapters; 17 have one (a hypothetical seam per job, but the trait is proven) |
| `Concept` with `Held`/`HeldWay`/`Kept` (`concept.rs`) | 11 public methods | every rule (declared looks only, typed values first, way-own settings, `Proposal::from_way` rating, advanced = high, way-switch refusal, the settings file shape) reappears in `pages.rs`, `mcp.rs`, `schedule.rs`, `boot.rs`, `lifecycle.rs` | **the deepest module in the repo**; tests cross it |
| registry (`registry.rs`) | `built()`, `find_way`, `all_ids`, `PLANNED` | each caller lists jobs itself | shallow but needed; the `PLANNED` branch is a pass-through today (empty list, six call sites) |
| applier (`applier.rs`) | `apply`, `undo`, `recover`, `Applied`, `Failure` | journal-first, the pending record, file copies and undo order reappear in the lifecycle and boot | deep; strong |
| `Machine` (`machine.rs`) with `linux.rs` and `simulated.rs` | 4 methods | jobs could not be tested without the board; every caller re-checks declarations | **real seam** (two adapters); `admit_look` (`:74-76`) is a one-line pass-through |
| `Keeper` (`core/src/keep.rs`) | `handle(Event) -> Order` and 4 getters | keep timing moves into the server | deep, pure, tested with plain numbers |
| `PLACES` (`server/src/places.rs`) | a const list and `all()` | the doc and the page go back to hand-typed rows (round 1) | earns its keep; its test is name-only (CD-12) |

**Is a third way easy?** The trait seam, `Concept`, registry, applier and machine need no change.
The job does (CD-04). Dry run, using only `docs/writing-a-job.md` and the code.

**Dry run: a third name-lookup way, "dnsmasq to a local DNS-over-HTTPS proxy".**

1. New file `packages/router/src/jobs/name_lookup/doh_proxy.rs` (guide sections 2, 3, 7, 8, 10):
   header (plain story, expert terms, what is read, what Apply does); `pub const WAY: WayAbout`
   with `job: "name-lookup"`, `id: "doh-proxy"`, `trade_off`, `reads` (the six upstream reads
   copied from `upstream.rs:42-49` plus the proxy's config file and its unit state), `changes` (the
   nine dnsmasq/nmcli/hostapd changes copied from `upstream.rs:50-69`, each already rated, plus the
   proxy's config file and restart, rated high), `needs` (nmcli, dnsmasq, the proxy), `source: file!()`.
2. `pub struct DohProxy;` and `type Own` with `profile: String` (the third copy of the same
   `Own`, after `upstream.rs:83-99` and `resolved_dot.rs:108`); `impl Way<NameLookup>`: `looks` =
   `super::dnsmasq_looks(profile)` plus its own; `see` = `super::see_dnsmasq` plus its own facts;
   `in_use`; `adopt`; `check`; `plan` = its own steps plus `super::dnsmasq_steps(new, Forward::?, facts)`.
3. **Edit the job's `mod.rs`** (the guide says this is not needed): `pub mod doh_proxy;`, one
   `.way(...)` in `concept()` (`:689-691`), and a new `Forward` variant (`:420`) with a branch in
   `drop_in_text` (`:440-451`) so dnsmasq writes `no-resolv` and `server=127.0.0.1#<port>`. If the
   proxy's port should be tunable, it must go into the job's `ABOUT.parameters`
   (`WayAbout` has none), or into `Own` with no range, help or unit.
4. **Edit `upstream.rs:117-119`**: its `in_use` (`shared && !encrypted`) also says yes for a
   running DoH proxy setup, so either list the new way first in `concept()` or narrow upstream's
   `in_use`. `Seen.encrypted` means "resolved does DoT"; a DoH way needs another job field.
5. New program output: a reader in `programs/<proxy>.rs`, the recording in `simulated.rs`
   `RECORDED`, a fixture (marked synthetic, listed in `fixtures/README.md`) (guide 8.1).
6. `docs/manual/name-lookup.md`: an entry under "## The ways" (the `### Way` heading already exists).
7. Tests in the way file: exact commands, exact undo, impact, idempotence, through `Concept` with
   a closure board (guide 13).
8. Not in the guide, but stale otherwise: the "(ways: ...)" line in `jobs/mod.rs:22-24` and "Two
   ways do it" in `name_lookup/mod.rs:20`.
9. Not in the guide: if the proxy's state is runtime-only, add `("name-lookup", why)` to
   `server/src/boot.rs:47` (CD-01).
10. The guide's last check, "your job and way files appear in `/lifecycle`" (`:610`), will fail
    unless the new way is the active one (`places.rs:276-282`).
11. Existing routers cannot move to it from the form (`concept.rs:395-398`); only by editing
    `"way"` in `name-lookup.json` by hand (CD-05).

Result: one new file and a manual entry, as promised, **plus** two edits to existing job files
(`mod.rs`, `upstream.rs`), maybe one to the server, and two header lines. For load balancing the
same dry run adds: the job's form help, a problem and a column say "NetworkManager"
(`load_balancing/mod.rs:274,363,421`); `Seen` carries NM-only `profile`/`configured` (`:164,169`);
`upstream_of` is private to `route_metric.rs:262` and would be copied; `route_metric`'s `in_use` is
"any uplink" (`:194-196`), so the new way must be listed first.

Where the doc and the code disagree: `writing-a-job.md:57` (new way = one file and one line) vs
items 3-4; `:28-29,527` (no server change) vs item 9; `:575-578` (way = adopted one) vs
`concept.rs:451-457`; `:610` vs item 10; `:3-4` ("four built jobs").

## Coupling and safety

- **A23 (no job reads another job's settings):** holds. No job looks at another job's
  `<id>.json` except backup, which reads them as files by design and says so
  (`backup/mod.rs:31-33`). Jobs meet on the machine (load balancing reads the health results file;
  hosting reads name lookup's hosts file and the doors table) as A23 intends.
- **Cross-job reach-through in code:** nine production sites (CD-03); one into another job's way
  (`route_metric.rs:143`). The server names six jobs (CD-01).
- **Agent rules** are still split between `mcp.rs:241-243` (scope per tool) and
  `Lifecycle::apply`/`keep`/`undo` (`lifecycle.rs:501-517,615-623,748`); the new `Clock` and `Boot`
  actors added more rules in `apply` and `keep` (`:494-497`, `:618-623`).
- **unwrap / expect / panic!:** 0 outside tests (grep and clippy restriction lints agree). Two
  `unreachable!` on constants. Indexing sites sampled are length-guarded.
- **unsafe:** none in first-party code; not forbidden (CD-11).

## Dependencies

| Crate | Direct normal dependencies (`cargo tree -e normal --depth 1`) | Rule | Result |
|---|---|---|---|
| wick-core | serde 1.0.229 | serde only | matches |
| wick-router | serde, serde_json 1.0.154, wick-core, x25519-dalek 3.0.0 | serde, serde_json, approved crates | matches (x25519-dalek approved, A27) |
| wickd | actix-web 4.20.0, argon2 0.6.0, blake2 0.11.0, serde, serde_json, subtle 2.6.1, wick-core, wick-router | actix-web and its stack | argon2, blake2, subtle are outside actix's stack but each is named and justified in `Cargo.toml:10-45` and A13/A27 (blake2 and subtle are already in the tree through argon2 and x25519-dalek); no creep |

Exact pins (`=`) in the workspace manifest; `actix-web` with default features off. Unique crates
per tree measured now: wick-core 8, wick-router 18, wickd 120, exactly the README's numbers. No
dev-dependencies, no build scripts in first-party crates.

## Tests

- `cargo test --workspace`: **889 passed, 0 failed** (core 71, router package 710, wickd 108; doc
  tests 0). wickd's suite took 6.1 s.
- Names read as sentences: of 889 names, only three have fewer than four words
  (`thresholds_are_data`, `nothing_ever_runs`, `sessions_are_capped`). Examples:
  `an_uplink_whose_health_checks_say_down_goes_after_the_one_that_works`,
  `a_change_left_unkept_by_a_crash_is_undone_at_the_next_start`.
- **The interface is the test surface.** Every way file I opened has the same `adopted()` helper
  and tests through `Concept::propose`/`page` with the simulated board
  (`route_metric.rs:353-361`, seven of its eight tests); server behaviour is tested through
  `Lifecycle` (`lifecycle.rs:910-1270`). Parsers are tested in `programs/` against fixtures. Some
  tests use internal seams (`load_balancing/mod.rs` tests call the private `check`), which is fine.
- Gaps: CD-12.

## Lifecycle view

I followed one change through the code and the running app (apply mode, simulated):

1. **Look**: `Lifecycle::screen_with` -> `Concept::look` (`concept.rs:346-354`) ->
   `HeldWay::look` rounds with `reach::check_look` (`:209-229`) -> `Machine::look`.
2. **Choose**: `POST /c/system` with `hostname=judge-test` -> `pages::propose` -> `Lifecycle::propose`
   -> `Concept::propose` -> `Changes::check` (`job.rs:429`) -> `Job::take`.
3. **Check**: `Job::check`, then the way's `take`/`check` (`concept.rs:252-257`).
4. **Plan**: `Way::plan` -> `Proposal::from_way` (`job.rs:506-517`) rated the step low; the plan
   page showed `hostnamectl set-hostname judge-test` and its undo.
5. **Apply**: `POST /plans/<id>/apply` -> `applier::apply`; the journal got "apply", "step 1 of 1",
   "ran: ...", "applied; waiting for keep".
6. **Undo**: `POST /undo` -> "undo, because the owner asked", "undo ran: hostnamectl set-hostname
   <old>", "undone".

`docs/lifecycle.md` names exactly these functions in its tables, and the `/lifecycle` page showed
the same six stage cards, a row per job (27) and per active way (27), and the server parameter
table. While the change was in flight the page showed "plan p-9c98... is here now" on stage 6.
So the stage tables are one accurate picture, kept by `the_lifecycle_doc_matches_the_code`.
Where the picture is not whole: the doc's guard section, crash recovery and agent path are prose
only and not on the page; the prose is not checked (`lifecycle.md:138` names a missing
`Lifecycle::screen`); the page lists only active ways.

## Self-documentation

Can a newcomer rebuild the mental model from the repo alone? Yes. Path: `README.md` (what, try it,
folder map) -> `GLOSSARY.md` (every program word and every networking word, plain first) ->
`docs/architecture.md` (one run, step by step; A1-A29 decided with sources; O1-O18 open with a
leaning) -> `docs/lifecycle.md` (stage by stage, function and file) -> `docs/writing-a-job.md`
(the contributor standard, with 14 answered questions) -> file headers. The glossary defines every
word I met in code (job, way, concept, way settings, way facts, look, answers, proposal, tuning,
keeper, pending record, in flight, actor, notice, armed, health tick, timetable, due note, put back
at boot, request...). Code types are named in the glossary rows, so a reader can jump to them.

Stale after the merge: CD-09 (seven items) and CD-10. The architecture's Decided and Open tables
are otherwise current: O6 (switching), O15 (privilege split), O17/O18 (marks, sites) match the
code and the README's "Not done yet".

## Top 5 deepening candidates

| # | Files | Problem | Solution | Benefit | Strength |
|---|---|---|---|---|---|
| 1 | `server/src/boot.rs:47`, `server/src/lifecycle.rs:80,645,662`, `server/src/pages.rs:199-226`, `jobs/schedules/mod.rs:97` | Per-job facts (lost at restart, schedulable, keep-time effects, wickd-only cards) are lists keyed by job id, away from the job. | Put the data facts in `About` (`lost_at_restart`, `schedulable`); give the two keep-time effects one seam (`after_keep`), with backup and schedules as its two adapters. | Locality: a new job states its boot and schedule facts in its own file; the guide's "no server change" becomes true. Leverage: boot, schedules and the docs read one field. | Strong |
| 2 | 15 job `mod.rs` files (the `Line {}:` loop), `name_lookup/mod.rs:310` | List fields are read by 16 hand copies with slightly different rules. | `Changes::lines(key, read)` in core, returning the items or problems that name their line. | Locality of numbering and blank-line rules; one test instead of sixteen; shorter `take` functions. | Strong |
| 3 | 24 sites of `filter(|c| !c.is_control()).take(N)`, `jobs/devices/mod.rs:160` `safe_name` | "Show untrusted text safely" is written 24 times with six bare caps, and three modules import it from the devices job. | One `wick_core` function `shown(text, most)` with two named caps (echo, name). | A15's "no magic numbers" holds; a fix to escaping or caps lands once; devices stops being a dependency of admin access, health checks and the server. | Strong |
| 4 | `load_balancing/route_metric.rs:36,143,262`, `hosting/nm_dnsmasq_curl.rs:49-62,197-205`, `uplink/wifi_client.rs:46`, `jobs/health_checks/mod.rs:341-380` | Jobs import other jobs (results reader, profile-name check, passphrase, local domain) and retype each other's paths. | A shared layer for what jobs leave on the machine for each other: the health results format (typed `Verdict`) and the cross-job paths in `programs/`; `WpaPassphrase`, `ProfileName`, `router_names` in `net.rs`. | Jobs never import jobs (deletion test passes per job); paths cannot drift; the verdict is typed (CD-07). | Worth exploring |
| 5 | `core/src/job.rs:212-231`, `tunnel/mod.rs:55`, `name_lookup/mod.rs:420-600`, `load_balancing/mod.rs:157-170` | The Way interface has no way-level parameters, and "what both ways share" lives in the job, shaped by today's ways; `in_use` exclusivity is implicit. | `WayAbout.parameters` stored in `way_settings`; shared way machinery in a file the ways import; a `Concept` test that at most one way is `in_use` per recorded board. | A third adapter really is one file and one line, which is the dynamism the owner asked for. | Worth exploring |

## Round-1 re-check

| Round-1 ID | Status | Evidence |
|---|---|---|
| CD-01 (way state in job types) | Fixed | `Way::Own`/`Way::Facts` (`core/src/job.rs:130,133`); wireless and address-pool `Settings`/`Seen` hold no way state (`wireless_network/mod.rs` has no bridge or hostapd file; `address_pool/mod.rs:91-100`). A milder form recurs in newer jobs (CD-04). |
| CD-02 (lifecycle places drift) | Fixed | One `PLACES` list (`server/src/places.rs:84`); `every_function_named_is_in_its_file` and `the_lifecycle_doc_matches_the_code` pass; page and doc tables equal. Residual: prose unchecked (CD-09), name-only match (CD-12). |
| CD-03 ("90 seconds" text) | Fixed | `UndoReason::NoKeepInTime { window_seconds }` (`core/src/keep.rs:112,119,210`); no "90 seconds" in code text (grep). |
| CD-04 (concept, three meanings) | Fixed | `jobs/`, `core/src/job.rs`, `docs/writing-a-job.md`; one glossary row for **concept**. Residual: `core/Cargo.toml:6` still says "the Concept trait", `packages/router/Cargo.toml:6` "(concept)" (CD-09). |
| CD-05 (Way field decorative) | Partly fixed (unchanged) | Field help and guide say switching is not written (`concept.rs:373,396`); no handover plans. New: a hand edit of `"way"` switches with no handover (CD-05). |
| CD-06 (agent rules in three places) | Not fixed | Still in `mcp.rs:241-243` and `lifecycle.rs:501-517,615-623,748`; grew with the `Clock` and `Boot` actors (`lifecycle.rs:494-497,618-623`). |
| CD-07 (pending record limit) | Fixed | `RECORD_ANSWERS` (`applier.rs:157,185`); test `a_record_too_big_to_read_back_stops_the_apply_before_the_next_command` (`:540`). |
| CD-08 (keep after failed clear) | Fixed | `finish_keep` undoes on a failed save or clear (`lifecycle.rs:653-661`); test `keep_with_an_undo_record_that_cannot_be_removed_undoes_the_change_instead`. |
| CD-09 (parameter plumbing per job) | Not fixed | Still three hand lines per job in 25 jobs; none forgotten today (grep audit), nothing enforces it (CD-12). |
| CD-10 (home network smeared) | Partly fixed | The home-network job exists (`jobs/home_network/`); the restart step lives once (`programs/nmcli.rs:154` `bring_up_bridge`, `programs/dnsmasq.rs:183`). Residual: `"wick-lan"` in three constants and `"br-wick"` in four jobs' adoption (CD-06). |
| CD-11 (no handler/API tests) | Partly fixed (unchanged) | Lifecycle tests cover agent rules; `pages.rs` and `api.rs` still have 0 tests; no `actix_web::test`. |
| CD-12 (Stage vs Phase) | Fixed | `Stage` = the six stages, `KeepState` = the keeper's state (`core/src/keep.rs:52,95`). |
| CD-13 (policy numbers outside parameters) | Partly fixed | Server timeouts, login pause, overview lines are parameters (README table). Still literal: password policy (`secrets.rs:103,106,113`), `html.rs:48,640`; new ones (CD-06). |
| CD-14 (clever channel code) | Partly fixed (unchanged) | `BLOCKS_80` named (`hostapd.rs:66`) but `((channel - 149) / 4).is_multiple_of(2)` and `first + 6` remain (`:319-320,333`); `[String; 6]` arrays remain (`nm_hotspot.rs:234,250`). |
| CD-15 (glossary gaps) | Fixed | Rows for look, answers, proposal, tuning, keeper, pending record, in flight, actor, notice, trade-off, stage, keep state, way settings/facts, rated change; declaration names `About`/`WayAbout`, allowance names `reach`. |
| CD-16 (speculative/shallow modules) | Partly fixed | `core/src/health.rs` now has callers (`health_checks/native.rs:127-128`, `server/src/health.rs`). `Node<M>` still generic (`core/src/node.rs:19`); `admit_look` still a one-line pass-through (`machine.rs:74-76`). |
| CD-17 (server edits view trees by position) | Fixed | No `children.insert` in `server/src` (grep); `proposal_screen` takes an `Offer`. |
| CD-18 (same-name trait and free functions) | Regressed (in breadth) | Address pool renamed (`check_settings`, `draw_page`), but 15 job `mod.rs` files now have a free `fn page`/`fn check`/`fn fields` beside the trait method (grep), e.g. `wireless_network/mod.rs:346,505,584`, `load_balancing/mod.rs:352,383`. |
| CD-19 (small doc/code drift) | Fixed | Machine header says "an argument that does not fit its pattern" (`machine.rs:19-20`); fixed-in-range rule reworded. New drift found: CD-09. |

## Could not test, and why

- The real board and the `linux` machine (rule 3): CD-02's effect on a real `/etc/wick` is read
  from code, not observed.
- A compiled third way: the dry run is on paper (the repo is read-only for me).
- A hand-edited way switch for the wireless job (hostapd to NM hotspot), to see whether the old
  program keeps running: only the name-lookup switch was run, and only to the plan.
- Handler-level CSRF and Origin behaviour through actix routes: covered by other judges' roles;
  I checked only that no such tests exist.

## What is genuinely good

- `Concept` is a deep module with a small interface; job writers cannot skip its rules, and tests
  cross the same seam callers use.
- Two real seams: `Way` (10 jobs with two adapters) and `Machine` (`linux`, `simulated`); the
  simulated board made the whole lifecycle runnable on a laptop in seconds.
- No `unsafe`; no `unwrap`, `expect` or `panic!` outside tests, confirmed with restriction lints.
- Dependencies exactly as the rule says, pinned, justified line by line in `Cargo.toml`; tree
  sizes match the README.
- 889 tests, nearly all sentences, through the interface.
- Every file has a plain header; the glossary is complete; the lifecycle tables are generated and
  tested, and the live page shows where a plan in flight is.
- Job parameters are thorough and sourced (firewall4's flood limits, dnsmasq's cache limits).
