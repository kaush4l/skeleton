# Round 2 fixes: housekeeping (backup, admin access, system, health checks, software)

Fixer: housekeeping. Worktree `wick-router-f3`, branch `dev/fix-3`, started from `7d10f4e`.
Files owned: `packages/router/src/jobs/{backup,admin_access,system,health_checks,software}/`, their
manual pages, the README lines about them. One file outside that list was changed, and why is
said in its row: `packages/router/src/probe.rs` (WB2-19).

## 1. Findings

| ID | Status | Where | Tests |
|---|---|---|---|
| WB2-03 (High) restore hidden and applied unreviewed at boot | **Fixed in the job; two server tests and a dead server branch left for the daemon fixer** (section 4, item 1). A restore never writes a kept settings file: it leaves each differing job's settings in `/etc/wick/restored/<job>.json` (0700 folder; `wickd apply-kept` reads only `/etc/wick/<job>.json`). Kept vs restored is shown place by place (`settings.channel: 149 / 36`), each secret as `(hidden)`; the plan shows each restored file whole with every secret value hidden (raw and JSON-escaped), not the whole file. Each waiting job gets its own form, filled with the restored values, posted to `/c/<job>`: that job's own checks, plan (its own impact), apply and keep. Opened copies are validated: size, format and version, known jobs only (a name can never be a path: `../wickd`, `restored/x` refused), shape, 256 KiB per file, and each file must load into its own job (types, limits); a copy holding `wickd` settings is refused saying the admin password, tokens and listen addresses are never restored. Restore, close and forget are low impact (nothing in use changes). Restoring a secret needs typing it (forms never carry secrets) until item 2 of section 4 lands. | `backup/mod.rs:851` `restore_step`, `:887` `forget_step`, `:781` `see_waiting`, `:1079` `plan_form`; `backup/restored.rs:92` `compare`, `:124` `differences`, `:144` `secret_texts`; `backup/archive.rs:249` `check_opened`, `:290` `open_one`, `:328` `not_a_job`; `docs/manual/backup.md` | `gpg::tests::restoring_leaves_each_differing_job_in_the_waiting_room_and_never_writes_kept_settings`, `after_a_restore_the_settings_a_boot_would_put_back_are_the_ones_kept_before` (the boot case: the kept file is byte-equal after the restore plan ran on the board), `restored_settings_go_through_their_own_jobs_plan` (the page's form, sent to the Wi-Fi job, plans channel 36, high impact, password kept), `the_opened_backup_shows_what_it_would_change_with_secrets_hidden`, `a_second_restore_replaces_what_the_first_one_left_and_forgetting_clears_it`; `plain::tests::restoring_a_plain_backup_leaves_its_settings_waiting_with_todays_password`; `tests::an_opened_backup_with_a_strange_job_way_key_or_path_is_refused`, `a_backup_holding_wickds_own_settings_is_refused_in_plain_words`, `settings_their_own_job_would_refuse_are_refused_when_opened`, `a_settings_file_larger_than_wickd_reads_is_refused`; `restored::tests::*` (6) |
| WB2-17 (Low) backup allowance covers `wickd.json` | **Fixed.** Both ways read `READS`: each job's settings file by its exact name (27), never `/etc/wick/*.json`; they may write no file in `/etc/wick` but `/etc/wick/restored/*.json`. A test ties the list to the registry and checks `reach` refuses reading and writing `wickd.json` and writing any kept settings file. | `backup/mod.rs:167` `READS`; `gpg.rs`, `plain.rs` `WAY` | `tests::the_declaration_names_every_jobs_settings_file_and_never_wickd_json` |
| WB2-19 (Low) DNS and HTTP probes have no total deadline | **Fixed.** One deadline per probe from the first byte sent to the last byte read, the health checks' existing parameter "Wait for an answer" (`wait_for_answer_seconds`, help and guide now say "the whole test"). The DNS loop and the HTTP reads set each wait to the time left; HTTP stops at the end of the status line; a timeout says "no whole answer within the time limit". `probe.rs` is outside my listed files: it is the health checks' own probe code (made in the housekeeping batch), only health checks use it, and no other brief names it. | `probe.rs:91` `time_left`, `:101`, `:110` `http_status`, `:140` `dns_answer`; `health_checks/mod.rs:80` `WAIT_FOR_ANSWER`; `docs/manual/health-checks.md` | `probe::tests::a_web_server_that_answers_a_byte_at_a_time_cannot_stretch_the_time_limit`, `stray_packets_cannot_stretch_a_name_servers_time_limit` (loopback servers) |
| UI-15 (Low) backup and restore stay on the router | **Partly fixed** (a way the page offers; real file routes in section 4, item 3). Sealed copies are now ASCII armour (`gpg --armor`, `<name>.json.asc`); "Show this backup as text" (stored, plan with no steps) shows a kept copy on the page to copy into a file (a plain copy's secrets shown `(hidden)`); "Paste a backup" + "Add the backup pasted below" checks the text (whole armour, base64 only; or this job's JSON format) and keeps it with the others, ready to open. Old `.json.gpg` copies still open. | `backup/carry.rs:54` `Pasted::parse`, `:71` `armoured`; `backup/mod.rs:902` `bring_in_step`, `:802` `see_shown`, `:1097` `shown_card`; `gpg.rs` `save_step` | `gpg::tests::a_pasted_sealed_backup_is_kept_with_the_others`, `a_kept_backup_is_shown_as_text_to_save_it_off_the_router`, `making_a_backup_seals_it_as_text_with_the_passphrase_from_a_file_and_is_low_impact`; `plain::tests::a_shown_plain_backup_never_shows_a_secret_even_one_pasted_in`; `carry::tests::*` (5); `tests::adding_a_pasted_backup_needs_the_text_a_new_name_and_room`, `only_a_backup_written_as_text_can_be_shown`. Checked on the running simulated server (8233): pasted, applied, kept, shown. |
| Brief: software update integrity (WB2 scorecard M-06 Partial) | **Fixed what was open in the job.** Found: apt verifies signed lists (`Signed-By`) and package checksums; upgrades were refused only for `Trusted: yes` in `ubuntu.sources`; no rollback (said plainly); wickd self-update refused on the page (no signing key). Gaps closed: every apt-get the page starts says `-o APT::Get::AllowUnauthenticated=false -o Acquire::AllowInsecureRepositories=false -o Acquire::AllowDowngradeToInsecureRepositories=false` (the command line wins over `/etc/apt/apt.conf.d`); every source is read (`sources.list.d/*.sources`, `*.list`, `sources.list`) and an upgrade is refused while any enabled source says `Trusted: yes` / `[trusted=yes]`, or while a source file cannot be read. Rollback stays "none" (a plain sentence in every upgrade step). | `software/apt.rs:75` `UPGRADE_WORDS`, `:99` `REFRESH_WORDS`, `:276` `check`, `:343` `unchecked_sources`, `:370` `one_line_sources_without_checks`; `software/mod.rs` keys card; `docs/manual/software.md` | `software::apt::tests::a_one_line_source_without_signature_checks_in_any_file_stops_an_upgrade`, `a_source_file_that_cannot_be_read_stops_an_upgrade`, `signed_one_line_sources_and_files_apt_ignores_do_not_stop_an_upgrade`, `every_apt_get_says_on_its_command_line_that_signatures_are_required`, `the_upgrade_commands_words_match_its_declaration` |
| UI-14 (Low) small detours: time zone free text, restart checkbox | **Partly fixed.** The clock card lists the regions and every zone in the router's own region (`ZONES_SHOWN`, 160) from `timedatectl list-timezones`; the field stays text because `Job::fields` gets no seen. The restart toggle inside the settings form is **not fixed**: a one-time request rendered as its own button is a core and renderer change (section 4, item 4). | `system/mod.rs:486` `zone_names`, `:98`; `docs/manual/system.md` | `system::tests::the_clock_card_lists_the_zones_of_the_routers_own_region`, `system::systemd::tests::the_page_lists_the_time_zone_names_it_accepts` |
| UI-16 (Low) words: glossary one-liners for software and backup | **Not fixed here** (GLOSSARY.md is not mine): the pages already say the honest thing; new rows proposed in section 3. | - | - |
| CD-06 (Low) duplicated helpers and bare numbers, in my jobs | **Partly fixed.** `NAME_MOST * 4` became `REASON_SHOWN_MOST`; new limits are named (`VALUE_SHOWN_MOST`, `DIFFERENCES_SHOWN`, `LONGEST_SETTINGS_FILE`, `PASTED_LINES_MOST`, `ZONES_SHOWN`); `DNS_PORT` moved to the constants block. Still open: `DNS_PORT` exists in gatekeeper too, and the "Line {}" loops in health checks and software wait for a core `Changes::lines` (section 4, item 5). | `backup/mod.rs:149`; `health_checks/mod.rs` | - |
| CD-03 (Medium), backup part | **Partly fixed.** Backup no longer reads `registry::PLANNED`. It still asks `registry::built()`: it must load each restored file into a fresh copy of its job to check it and to fill that job's form (`Known::loaded`). `devices::safe_name` in `admin_access/wickd.rs` and `health_checks/mod.rs` is untouched, waiting for the shared helper (section 4, item 5). | `backup/mod.rs` `Known` | - |
| CD-09 (Low), `backup/mod.rs:514` `PLANNED` call site | **Fixed** (removed). | `backup/mod.rs` `Known::now` | - |

Also done for a newcomer (no behaviour change): the backup copy format, secret stripping and
opened-copy checks moved to `backup/archive.rs`, with `check_opened` split so `open_one` reads
top to bottom; the read-back type is `BackupFile` (not `Copy`, which reads like the trait); every
backup file header (`mod.rs`, `gpg.rs`, `plain.rs`, `archive.rs`, `restored.rs`, `carry.rs`) says
what it is for, the expert terms, what is read and what Apply does; health checks' `DNS_PORT`
sits with the other constants.

## 2. Decisions to record

| Title | Decision | Why | Code |
|---|---|---|---|
| A restore is a set of proposals | Restoring a backup never writes a settings file the owner kept. It leaves each job's restored settings in `<settings>/restored/<job id>.json`, which no job reads and `wickd apply-kept` never reads; each job's settings then go through that job's own check, plan, apply and keep. Restore, close and forget are low impact; the job's own plan carries its impact. | WB2-03; A29 must put back only settings an owner kept and saw planned. | `backup/mod.rs` `restore_step`, `backup/restored.rs` |
| A job that touches other jobs' files names each one | A way's allowance for other jobs' settings files lists each path; never a `*` in the settings folder, where it would cover `wickd.json`. A test ties the list to the registry. | WB2-17, D-08 defence in depth. | `backup/mod.rs` `READS` |
| A probe's time limit is one deadline | Every probe has one deadline from the first byte sent to the last byte read (the job's parameter); no read may wait past it. | WB2-19, L-03. | `probe.rs` |
| Signatures are required on apt's command line | Every apt-get wick starts says `AllowUnauthenticated=false`, `AllowInsecureRepositories=false`, `AllowDowngradeToInsecureRepositories=false`; an upgrade is refused while any package source turns signature checks off or cannot be read. | M-06. | `software/apt.rs` |

## 3. Glossary rows

| Plain word | Expert term | Meaning |
|---|---|---|
| **restored settings** (waiting room) | staged configuration import | A restore's settings of one job, in `<settings>/restored/<job id>.json`, shown on the Backup page against what is kept; used only when that job's own plan is applied and kept; never read at boot. |
| **opened backup** (replace the row) | | A backup unsealed or copied into the 0700 staging folder and checked (size, format, known jobs only, each file loaded by its own job) before it can be restored. |
| **sealed backup** (replace the first sentence) | | A backup encrypted with the owner's passphrase (`gpg --symmetric --cipher-algo AES256 --armor`, the passphrase in a 0600 file, never on a command line), written as text (`.json.asc`) so the page can show it and take it back pasted. |
| **backup** (networking row, UI-16) | save, restore | Keep a copy of the settings, take it off the router, and put it back one job at a time. (Wiping is not built.) |
| **software and updates** (networking row, UI-16) | OS package updates (apt, signed), missing programs | Which programs have fixes waiting, and installing them, signed, when you say so. An upgrade cannot be undone. |
| **probe** (add) | | ... with one time limit for the whole test. |

## 4. Needs from others

1. **`server/src/lifecycle.rs` (daemon).** The `RESTORE_JOB` branch of `finish_keep` and
   `Lifecycle::restored_settings` now never find anything (a restore no longer writes
   `/etc/wick/<job>.json`): remove them, and `"Lifecycle::restored_settings"` from
   `server/src/places.rs:248` and `docs/lifecycle.md` (also CD-01). Two tests there encode the old
   behaviour and **fail on this branch by design**; replace them:
   - `a_kept_restore_loads_the_restored_settings_into_their_jobs` ->
     `a_kept_restore_changes_no_kept_settings`: propose `backup` `task=restore` on the
     `opened_backup(&t, -55)` board; assert ready and `Impact::Low`; apply; keep; assert
     `settings/devices.json` does not contain `-55` and the simulated board holds
     `/etc/wick/restored/devices.json` with `"strong_signal_dbm": -55`.
   - `a_restore_with_settings_a_job_cannot_load_is_undone_at_keep` ->
     `a_restore_with_settings_a_job_cannot_load_is_refused_before_it_runs`: with
     `opened_backup(&t, 50)`, the proposal is not ready and a problem contains
     `devices: its settings cannot be used here`.
   - In `server/src/boot.rs`, a test that documents the boot side:
     `apply_kept_never_reads_the_restored_folder` (write `<settings>/restored/gatekeeper.json`
     with an extra open door, run `apply_kept`, assert the journal has no gatekeeper plan).
2. **Each job's page offers its restored settings (daemon or ui, plus `concept.rs`).** When
   `<settings>/restored/<job>.json` exists, the job's page shows a card linking to
   `/c/backup#section-restored`, and a route `POST /c/{job}/restored`
   (`async fn propose_restored(req: HttpRequest, wick: web::Data<Wick>, job: web::Path<String>, form: Form) -> HttpResponse`)
   calls a new `Lifecycle::propose_restored(job, Actor::Owner, now)`, which uses a new
   `Concept::propose_file(&self, text: &str) -> Proposal` (the whole file as the wanted
   settings: secrets and way settings included, the same checks and plan as `propose`), and
   at keep removes the proposal file. Then a sealed backup's secrets come back without typing.
3. **File download and upload of backups (UI-15; daemon).** `GET /backups/{name}`:
   `async fn download_backup(req: HttpRequest, wick: web::Data<Wick>, name: web::Path<String>) -> HttpResponse`,
   owner only; `wick_router::jobs::backup::BackupName::parse(&name)`, then the backup concept's
   active way looks `Look::file(&Kept { name, kind }.path())` for `Kind::SealedText` then
   `Kind::Plain`; reply with `Content-Disposition: attachment; filename="<Kept::file()>"`,
   `Cache-Control: no-store`. Upload: `POST /backups/upload` (multipart, which the guard refuses
   today, capped at "Largest backup"):
   `async fn upload_backup(req: HttpRequest, wick: web::Data<Wick>, form: Multipart) -> HttpResponse`,
   which only calls `Lifecycle::propose("backup", [("task","add-pasted"), ("name", ..), ("pasted", text)], Actor::Owner, now)`;
   every check is the job's (`carry::Pasted::parse`, `check_new_name`).
4. **`core/src/field.rs`, `server/src/html.rs`, `core/src/screen.rs` (UI-14).** A field kind for
   a one-time request (the system job's `reboot`, software's `refresh`) drawn as its own button
   outside the settings form.
5. **`net.rs` / core (jobs fixer, CD-03, CD-06).** One `DNS_PORT` (now in `health_checks/mod.rs`
   and `gatekeeper/mod.rs`), the shared `safe_name` (then `admin_access/wickd.rs` and
   `health_checks/mod.rs` call it there), and `Changes::lines` (then the "Line {}" loops in
   `health_checks/mod.rs` and `software/mod.rs` go). I left those call sites alone so the moves
   merge cleanly.
6. **`programs/apt.rs`.** Move `apt_reads` and `one_line_sources_without_checks` from
   `software/apt.rs` beside `parse_sources` (one reader per program).
7. **CD-02 (daemon).** New folder constant `backup::RESTORED_FOLDER = "/etc/wick/restored"` and
   allowances `/etc/wick/restored/*.json`, `install -d -m 700 /etc/wick/restored`, and the 27
   exact `/etc/wick/<id>.json` paths in `backup::READS`: thread them with the settings folder.
8. **`server/src/lifecycle.rs` look cache (daemon).** After a saved plan with no steps the look is
   reused for up to 2 s, so the page shows the old facts once (seen with "Show this backup as
   text"); clear `looked` there as after Keep.
9. **`docs/writing-a-job.md` section 14 (integrator).** Add: "add your job's settings file to
   `backup::READS`" (the backup test fails with that sentence if you forget).

## 5. Gates

| Gate | Result |
|---|---|
| `cargo fmt --all --check` | pass |
| `cargo clippy --workspace --all-targets -- -D warnings` | pass |
| `cargo test --workspace` | core 71 pass; router package 741 pass (was 710); wickd 106 pass, **2 fail by design**: the two old restore tests in `server/src/lifecycle.rs` (section 4, item 1) |
| `cargo build --release -p wickd --target aarch64-unknown-linux-musl` | pass: 4,642,376 bytes (was 4,572,368; +70,008) |
| Idle RSS (macOS, release, simulated, `--dev`) | 8.9 MB after start, 11.9 MB after every job page (unchanged from A20) |

No new crate. The test server ran only with `--machine simulated` on 127.0.0.1:8233 with
settings under `scratchpad/fix-housekeeping/`, and was stopped by its PID.
