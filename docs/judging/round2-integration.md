# Round 2 integration

Integrator: one pass on `dev/firmware` (from `7d10f4e`), 2026-12-01. The five round-2 fix
branches were merged one at a time, with the gates after each; then every "Needs from others"
item of the five fixes records was done or left open with its reason; then the decisions and
words were written into `docs/architecture.md` and `GLOSSARY.md`. Nothing ran on the board;
every server ran with `--machine simulated` on 127.0.0.1:8240 and was stopped by its PID. No
private value is repeated here.

## 1. Merges

| Order | Branch (fixer) | Merge commit | Conflicts, and how both intents were kept |
|---|---|---|---|
| 1 | `dev/fix-5` (jobs) | `8db5d68` | none |
| 2 | `dev/fix-1` (firewall) | `a7af64e` | README tree: both the `scripts/` row and the three systemd units |
| 3 | `dev/fix-2` (daemon) | `c05b373` | `lifecycle.rs`: the firewall fixer's `AfterKeep` (`RESTORE_JOB` stays gone) with the daemon fixer's `TokenName`; `wickd.service`: after both boot stages, requires the helper; README: the two services and TLS sections with the two boot stages, the sudo prefix text dropped (privilege separation is the safer of the two); `wick-helper.service`: `ReadWritePaths=` gained `/etc/sysctl.d` and `/etc/systemd/timesyncd.conf.d`, which the firewall fixer's ways now declare (the helper's own test caught it) |
| 4 | `dev/fix-3` (housekeeping) | `4f0696a` | none in text; the helper's folders follow the declarations again: the backup ways no longer write `/etc/wick/*.json`, so root lost `/etc/wick` itself (it can no longer write `wickd.json`). Two restore tests failed by design; fixed in the next commit (`2377f6a`) |
| 5 | `dev/fix-4` (UI) | `2e8794f` | `pages.rs`: the UI fixer's imports and `suggested()` with the firewall fixer's `WickdCard` (`wickds_own_card` matches the declaration, never a job id); README: `journal_keep_days`, `helper_requests_at_once` and the status page's `recent_changes_shown` |

Gates after each merge: `cargo test --workspace` (and clippy, fmt) passed, except the two
restore tests after merge 4, which the housekeeping record said fail by design until the old
branch is removed (done in `2377f6a`, before merge 5).

## 2. Cross items from the brief

| # | Item | Status | Commits | Tests |
|---|---|---|---|---|
| 1 | WB2-01 completion: apply mode waits for the guard (`boot::guard_on_machine`) unless `without_wicks_firewall` (new key); boot leaves out an unreadable job and carries on (journaled); banner on every page while the gatekeeper is off | **Done.** The wait is in `may_run`, so owner, agents, schedules and boot all wait, and the plan page says why Apply is off. An unusable guard settings file puts up the fail-closed table even when its kept table file is there (wick cannot tell what the owner kept; closed is safer than open: the firewall fixer's reading, kept). The banner is shown in apply mode only (observe mode changes nothing; the gatekeeper's page says it there), read at most every 15 s and again after every change | `d5db051`, `eeccba6` | `in_apply_mode_a_high_impact_plan_waits_until_wicks_gatekeeper_runs`, `the_gatekeeper_itself_and_low_impact_plans_do_not_wait_for_it`, `with_wicks_guard_running_or_the_owners_word_high_impact_plans_go_ahead`, `a_settings_file_that_cannot_be_used_leaves_only_that_job_out_at_boot`, `an_unusable_gatekeeper_settings_file_puts_up_the_fail_closed_table`, `at_boot_nothing_is_adopted_or_written`, `in_apply_mode_every_page_says_while_wicks_gatekeeper_is_not_running` |
| 2 | Boot + privilege separation as one design; `WICK_BOOT_STAGE` → CLI; hardening on every unit | **Done.** Helper first (before `network-pre.target`, no default dependencies, `Type=notify`: it sends `READY=1` once its socket listens; every missing declared folder made with `mkdir -p` before its sandbox, existing ones untouched; `ReadWritePaths=` entries prefixed `-`, so one missing folder never stops the firewall at boot). Both stages and wickd run as `User=wick` through the helper with wickd's sandbox (the stages `AF_UNIX` only). `wickd apply-kept --stage before-network|after-network` and `--helper` on the command line of every unit | `d5db051`, `f71302d` | `the_units_start_the_helper_then_the_firewall_before_the_network_then_the_rest_then_wickd`, `the_boot_stage_is_an_argument_the_unit_file_gives`, `apply_kept_reads_the_settings_machine_mode_helper_and_stage_only`, `the_helpers_unit_lets_root_write_exactly_the_declared_folders` (now also the `mkdir` list) |
| 3 | Restore: dead branch, the two tests, download/upload routes, `restored` folder through the folders, look cache after a saved empty plan | **Done.** `AfterKeep::LoadRestoredSettings` and `Lifecycle::restored_settings` removed; the record's two tests and `apply_kept_never_reads_the_restored_folder`; `GET /backups/{name}`, `GET`/`POST /backups` (owner only, CSRF, multipart within `request_limit_kib`, text only, it only proposes the backup job's `add-pasted`); the Backup page's card links them; `RESTORED_FOLDER`, the 27 `READS` paths and `WRITE_RESTORED` tied to `SETTINGS_FOLDER`; `looked` cleared after a saved plan | `2377f6a`, `8d52574` | `a_kept_restore_changes_no_kept_settings`, `a_restore_with_settings_a_job_cannot_load_is_refused_before_it_runs`, `apply_kept_never_reads_the_restored_folder`, `after_settings_are_saved_with_no_steps_the_next_page_looks_again`, `a_backup_file_comes_back_only_with_the_owners_token_and_only_as_a_plan`, `an_uploaded_form_gives_each_part_by_its_name`, `only_a_text_file_in_a_multipart_form_is_taken`, `every_file_the_jobs_keep_for_wickd_is_in_its_two_folders` |
| 4 | WB2-07 rest; wrong passwords per minute | **Done.** No page handler reads the lifecycle on the web server's thread: layouts and declarations are kept on `Wick`, the frame is drawn in `blocking`, `act`'s impact check is read there (if it cannot be read, the password is asked: the safer answer); notes go through `Wick::note` (api list and health notes too). Wrong passwords: the first of a minute per address written, the rest summed when the minute ends (the keep tick writes it) | `eeccba6` | `the_web_servers_thread_never_waits_for_the_lifecycle`, `wrong_passwords_are_written_once_a_minute_per_address` |
| 5 | `main.rs`: `/run/wick/admin-names`, `with_extra`, `showcase()` | **Done.** Written at start through wickd's own declaration `listen::PUBLISH`, which the helper knows (root writes it under its `RuntimeDirectory`; `/run/wick` added to the helper's folders); a bad owner layout is skipped, printed, journaled and shown to the owner on every page; `--machine simulated` serves the showcase; the simulator stays out of the board build (`strings` finds no fixture) | `f71302d` | `wickds_names_are_published_where_name_lookup_reads_them`, `a_bad_owner_layout_file_is_skipped_with_a_sentence_and_wickd_still_starts` |
| 6 | Ways and shared code | **Partly done.** Done: name lookup's shared dnsmasq code in `name_lookup/dnsmasq_common.rs`; the `Forward` enum gone (each way hands in its upstream lines); the plain way's `in_use` a positive claim; name lookup uses `programs::dnsmasq` and `programs::hostname`; both thin re-exports removed; load balancing calls `nmcli::is_safe_profile_name`; the ways card says switching is not written. **Open:** tunnel's `MOST_PEERS` and load balancing's table and rule numbers as way parameters, load balancing's `in_use` as a positive claim and NetworkManager words out of its `Seen` (time: each is a settings-file migration like hostapd's, with its `check_file` sentence; left for the next pass) | `7a3108d`, `8b02b43` | `the_plain_way_says_it_runs_only_when_its_own_drop_in_names_servers` |
| 7 | Lists and fields | **Partly done.** Done: `.rows()` on doors, fixed addresses, access rules, the timetable; `.current_password()` on Admin access (both re-auth fields); the System journal was already newest first (housekeeping); MCP proposals carry "What changes" in text and JSON. **Open:** a time-zone *choice* (the field stays text, checked against `timedatectl list-timezones`, with the list on the clock card: `Job::fields` gets no seen, so a choice built from the machine needs core to change); diagnostics' "Run now" (O20: a job is stateless between looks, so run-once needs the one-time-request field kind the housekeeping record also asks for) | `9e628be` | `the_most_used_lists_are_drawn_as_rows`, `an_agents_proposal_says_what_changes_from_what` |
| 8 | Privacy | **Done.** The test lines (system, tunnel, name lookup) and the system guide use `wick-board`; the sanitizer cleaned `hostname.txt` and `tailscale-status.json`; `the_boards_host_name_is_a_stand_in` runs; `.gitignore` names no machine path | `6da6de5`, `06807bf` | `programs::private_values::*` |
| 9 | New board recordings | **Done** (capability flags left open). Cleaned with the script and a private pairs file outside the repository (the script now applies the owner's pairs first, so a radio keeps its stand-in); `iw-phy.txt` replaces the synthetic one, `iw-dev.txt` replaced (wlp3s0 on phy0, channel 149 as the hostapd template says), `hostapd-v.txt` added (copyright line with an e-mail address cut); the simulator answers `iw phy` and `hostapd_cli -v` (from `hostapd-cli-v.txt`, marked synthetic: wick asks `hostapd_cli -v` because `hostapd -v` exits with an error code); README rows. `radio_rules` already picks the radio through `iw dev`. NW-07's `ht_capab`/`vht_capab` are **not** derived (O21): the template runs on the board; a wrong mapping of iw's capability bits would stop the radio | `dcadf95` | `a_radio_lists_its_channels_their_limits_and_its_radar_widths`, `the_board_has_one_access_point_and_one_uplink_radio`, `the_simulated_hostapd_cli_version_is_the_recorded_hostapds`, the radar tests on the real radios |
| 10 | NW-10 | **Left open, with the reason** (O19): a health tick applying load balancing's plan by itself would be wick's first change made on its own in reaction to the network; it needs a standing approval bound to the plan's shape (as A49 does for schedules) and the owner's decision | `6cc28fe` | — |
| 11 | Toolchain pin | **Done.** `channel = "stable"`; `scripts/check.sh` step 0 refuses any rustc but `RUST_VERSION` (1.100.0); CI installs exactly 1.100.0 with the board target and names it. Why: an exact channel is a rustup toolchain of its own, here without the board's target, so the board gate could not run without a download | `e534172` | the script, run whole |

## 3. Every "Needs from others" item of the five records

| Record | Item | Status |
|---|---|---|
| jobs | name lookup: shared file, no `Forward`, positive `in_use`, way-only number | Done (`7a3108d`); name lookup has no way-only number |
| jobs | name lookup uses `programs::dnsmasq`/`hostname`; drop `router_names` re-export and the tie test; test name `wick-board` | Done (`7a3108d`, `6da6de5`) |
| jobs | load balancing: `is_safe_profile_name` (alias goes) | Done (`7a3108d`) |
| jobs | load balancing: positive `in_use`, NetworkManager words out of `Seen`, `upstream_of` shared | Open (item 6) |
| jobs | tunnel `MOST_PEERS` as a way parameter | Open (item 6) |
| jobs | system/tunnel host name lines; sanitizer; un-ignore | Done (`6da6de5`) |
| jobs | `system/mod.rs` literals, `docs/manual/system.md` | Done (`6da6de5`) |
| jobs | `.gitignore` | Done (`6da6de5`) |
| jobs | the remaining "Line {}:" loops → `Changes::lines`; `plan::shown`/`ECHO_MOST` and `safe_name` users; `HOME_PROFILE`/`HOME_BRIDGE` literals (CD-06, CD-03) | Open: mechanical, many files; for the next code pass |
| jobs | simulator answers `iw phy`, `hostapd_cli -v` | Done (`dcadf95`) |
| jobs | `ways_card` sentence | Done (`8b02b43`) |
| jobs | `writing-a-job.md`, manual `### Way` sections | Docs pass (section 5) |
| jobs | architecture decisions 1-7, O6 | Done (A30-A36, O6) |
| firewall | apply-mode guard check (`lifecycle.rs`, `config.rs`) | Done (`d5db051`) |
| firewall | lenient start at boot; fail-closed when the guard is left out | Done (`d5db051`) |
| firewall | publish `/run/wick/admin-names` | Done (`f71302d`) |
| firewall | hosting refuses admin names | Open: hosting's way must declare the file and its check read it; small, not done for time |
| firewall | places/lifecycle boot sentence | Done (`d5db051`) |
| firewall | health checks write `Verdict` | Done (`8b02b43`) |
| firewall | schedules `NOT_SCHEDULABLE` as an `About::wickd` fact | Open |
| firewall | road rules read each interface's `rp_filter` (NW-11) | Open |
| firewall | NW-10 | Left open (O19) |
| firewall | banner while the gatekeeper is off | Done (`eeccba6`) |
| firewall | application-layer peer check (WB2-02) | Done by the daemon fixer (merged) |
| firewall | `writing-a-job.md` for `About::wickd`; architecture and glossary | Docs pass; architecture and glossary done (`6cc28fe`) |
| daemon | async handlers off the lifecycle; notes through `wick.note` | Done (`eeccba6`) |
| daemon | `job_page`/`propose` call `look_first` so the middleware can go | Not done: the middleware works and runs after the guard; removing it gains nothing now |
| daemon | wrong passwords once a minute | Done (`eeccba6`) |
| daemon | TLS fingerprint on Admin access | Open (it is printed at start and journaled) |
| daemon | `apply-kept` as `User=wick` with the helper, same sandbox | Done (`d5db051`) |
| daemon | diagnostics runs its tool only on an owner action | Open (O20) |
| daemon | jobs' other folder constants from `STATE_FOLDER` | Tied by the daemon fixer's test; extended (`8d52574`) |
| daemon | architecture, glossary | Done (`6cc28fe`) |
| daemon | `writing-a-job.md` §16, `SECURITY.md`, `places.rs` for `helper.rs`/`tls.rs`, README "What is verified" | Docs pass (section 5) |
| daemon | toolchain pin | Done (`e534172`) |
| housekeeping | dead restore branch, two tests, boot test | Done (`2377f6a`) |
| housekeeping | each job's page offers its restored settings (`propose_restored`, `Concept::propose_file`) | Open: today the restored values are filled into each job's form from the Backup page and secrets are typed again; whole-file proposals need a new concept function and route |
| housekeeping | backup download and upload | Done (`8d52574`) |
| housekeeping | a one-time request field kind | Open (O20) |
| housekeeping | one `DNS_PORT`, shared `safe_name`, `Changes::lines` in health checks and software | Open (with the CD-06 items above) |
| housekeeping | `programs/apt.rs` gets `apt_reads` and `one_line_sources_without_checks` | Open |
| housekeeping | CD-02 restored folder | Done (`8d52574`) |
| housekeeping | look cache after a saved empty plan | Done (`2377f6a`) |
| housekeeping | `writing-a-job.md` §14 (`backup::READS`) | Docs pass |
| ui | `with_extra` | Done (`f71302d`) |
| ui | `showcase()` | Done (`f71302d`) |
| ui | door forwarding reads the pool's current fixed-address file | Done by the jobs fixer's `programs::dnsmasq::fixed_addresses` (NW-04, merged) |
| ui | rows on four lists | Done (`9e628be`) |
| ui | `current_password()` | Done (`9e628be`) |
| ui | time zone as a choice; restart as its own button | Open (item 7, O20) |
| ui | diagnostics "Run now" | Open (O20) |
| ui | System page journal newest first, no hash | Newest first already; the System page keeps the short hash (it is the page about the chain) |
| ui | MCP "What changes" | Done (`9e628be`) |
| ui | `parity.md`, `writing-a-job.md` | Docs pass |
| ui | applier journal phrasing pinned by a test | Noted: unchanged |

## 4. Decisions numbered

In `docs/architecture.md` (`6cc28fe`), dated 2026-12-01, each with its code and commits:

- jobs record 1-7 → A30 (way parameters), A31 (one way, no switch), A32 (positive `in_use`), A33
  (shared files named in `programs/`), A34 (time windows for the kernel's clocks), A35 (wildcard
  blocklists), A36 (fixtures by script);
- firewall record → A29 amended (two stages), A37 (fail-closed guard), A38 (apply mode waits for
  the guard, now enforced), A39 (`About::wickd`), A40 (admin doors by connection), A41 (zones by
  name, uplinks by fact), A42 (the guard is a machine fact), A43 (local names high impact;
  wickd publishes its names);
- daemon record → A44 (privilege separation; closes O2, O15), A25 replaced (TLS on every
  non-loopback listener; closes O8), A13 and A27 amended (TLS crates, graviola), A45 (looks
  outside the lock; amends A20), A46 (plan bound to its token; amends A17), O7 amended (keyed
  journal), A7 amended (who may connect), A20 amended (body deadline), A47 (fixed folders), A10
  amended (no simulator on the board), A48 (gates, compiler check), A49 (approval binds content);
- housekeeping record → A50 (restore as proposals), A51 (exact allowances), A52 (one probe
  deadline), A53 (apt signatures);
- UI record D-UI-1..9 → A54 to A62;
- integration → A63 (boot and privilege separation as one design), A64 (start at boot leaves out
  what it cannot read), A65 (wrong passwords once a minute), A66 (backups as files).

Closed: O2 and O15 (`378e60d`, `d5db051`), O8 (`a8046b7`). Amended: O6, O7, O12. New: O19
(NW-10), O20 (one-time requests), O21 (radio capability flags), O22 (board-only checks).
Glossary: the fixers' rows in a new section, and seven rows amended (`6cc28fe`).

## 5. Docs known to be stale (for the docs pass that follows)

- `docs/writing-a-job.md`: `About::wickd` (`FromWickd::NOTHING`, `AtRestart`) in the
  declaration step and section 14; a new way may bring `Way::PARAMETERS`/`Way::tuning`;
  `in_use` must be a positive claim; files one job leaves for another are named in `programs/`
  (15.5); section 15.9 (there is no Way field); a job's page starts with its "now" card; a list
  may call `.rows(...)`; a problem naming another page says "the <Title> page"; add the job's
  settings file to `backup::READS`; section 16 should point at `scripts/check.sh`.
- `docs/manual/{name-lookup,tunnel,schedules,backup,address-sharing}.md`: `### Way` sections
  describe a form field that is gone. `docs/manual/backup.md`: the download and file upload now
  exist. `docs/manual/gatekeeper.md` "At boot": the stage arguments and the helper.
- `docs/lifecycle.md`: the generated rows match `places.rs` (tested), but its prose on boot,
  privilege and looks predates the helper and A45; `places.rs` does not list `helper.rs`,
  `tls.rs` or `backups.rs`.
- `docs/parity.md` §2 and §3.1: the parts as `tabs.json` and `sidebar.json` now hold them; DD-WRT
  Administration › Commands → diagnostics; LuCI Realtime Graphs › Connections → not planned;
  the item counts (LuCI 135: 91 to a job, 11 places, 44 not planned; DD-WRT 61: 40, 13, 21).
- README: "What is verified" still holds round-1 numbers; the board binary size line (now
  6,712,240 bytes); the units section is current.
- `SECURITY.md` does not exist (WB2-16); licence texts (MIT, Apache-2.0) are not in the
  repository although the manifests name both.
- `docs/architecture.md` steps 2-8 of "One run, step by step" (step 1 was corrected here) still
  describe looks under the lock and plain HTTP in places.

## 6. Gates, sizes, memory

`scripts/check.sh`, whole, at `0819f16`: exit 0.

| Gate | Result |
|---|---|
| 0. compiler | rustc 1.100.0 (wanted 1.100.0) |
| 1. `cargo fmt --all --check` | pass |
| 2. `cargo clippy --workspace --all-targets -- -D warnings` | pass |
| 3. `cargo test --workspace --locked` | pass: core 82, router 840, wickd 188 (1,110; 0 ignored) |
| 4. `cargo build --release --locked -p wickd --target aarch64-unknown-linux-musl` | pass; no fixture in the binary (`strings`) |
| 5. supply chain | NOT CHECKED: cargo-deny and cargo-audit are not installed here (no installs) |

- Board binary: **4,572,368 bytes** before round 2 → **6,712,240 bytes** now (+2,139,872; TLS
  about 1.55 MB of it). The gate's budget was raised from 6,500,000 to 7,000,000 with why
  (`0819f16`). wickd on the board's target: 134 crates (`cargo tree -e normal`).
- Idle RSS (macOS, release, `--machine simulated --dev`, a fresh settings folder: the first start
  adopts all 27 jobs, observe mode, plain HTTP on loopback): **10.5 MB** after start; **13.9 MB**
  after drawing all 27 job pages, the status page, the guide, the glossary, the lifecycle page,
  the "Not in wick-router" list and the backup form in all three layouts (99 pages, all 200) and
  the 55 place pages (all 200). A second run measured 12.1 MB after start and the status page,
  14.1 MB after the same walk. Before round 2 (A20): 8.9 and 11.9 MB. Within the 20 MB budget;
  not measured on the board (musl returns large blocks to the system).
- Servers started: two, each stopped by its PID (`kill <pid>`), none left running.

## 7. Open, in one place

O19 (NW-10), O20 (one-time requests: diagnostics' run-now, the restart button), O21 (radio
capability flags), O22 (board-only checks of every round-2 change), the item-6 way parameters
(tunnel, load balancing) and load balancing's positive claim, hosting refusing admin names,
`NOT_SCHEDULABLE` as a declaration fact, road rules' per-interface `rp_filter`, the CD-06 and
CD-03 mechanical moves, `programs/apt.rs`, restored settings proposed whole from each job's page,
the time-zone choice, the TLS fingerprint on Admin access, the supply-chain check (tools not
installed), and the docs pass in section 5. The simulated board does not model a table being
loaded, so in apply mode on it every other high-impact plan waits for the gatekeeper unless a
test `wickd.json` says `without_wicks_firewall` (said on every page there).
