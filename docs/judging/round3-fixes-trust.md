# Round 3 fixes: trust (boot, root helper, secrets, gatekeeper)

Fixer: trust. Worktree `wick-router-r1`, branch `dev/fix3-1`, from `c9f4f3d`. Findings from
`round3-security-whitebox.md` (WB3-), `round3-networking.md` (NW3-), `round3-code-docs.md`
(CD3-) and `round3-blackbox.md` (BB3-). Line numbers are at this branch's last commit.

## 1. Findings

| ID | Status | Where | Tests |
|---|---|---|---|
| WB3-01 (Critical) | **Fixed** (boot order provable on the board only) | `packages/router/src/jobs/gatekeeper/nftables.rs:122` (`FIRST_GUARD`), `:164` (`is_first_guard`), `:491` (`first_guard_facts`), `:510` (undo to the first guard); `jobs/gatekeeper/mod.rs` (`first_guard` in `Seen`, status card); `server/systemd/first-guard.nft`, `wick-first-guard.service`, `NetworkManager.service.d/wick-first-guard.conf`; README "Who runs as what", install block | `the_first_guard_keeps_home_and_tailscale_in_and_everyone_else_out`, `the_first_guard_is_seen_as_wicks_guard_so_the_settings_start_on`, `applying_over_the_first_guard_loads_the_gatekeepers_rules_and_undo_brings_the_first_guard_back`, `turning_the_gatekeeper_off_takes_the_first_guard_down_and_says_it_comes_back_at_boot`, `the_first_guard_loads_before_the_network_without_anything_of_wicks_and_networkmanager_needs_it` |
| WB3-02 (Critical) | **Fixed** (the fail-closed cases are tested through `apply_kept` and the units; systemd's behaviour only on the board) | `server/src/boot.rs:155` (`apply_kept`: guard in every mode), `:261` (`put_back_guard`: the first guard stays), `:289` (`take_the_first_guard_down`, only `without_wicks_firewall`); `server/src/helper.rs:81` (helper limits on its own command line), `cli.rs` (`--set`); units: `wick-apply-kept*.service` `After=wick-first-guard.service`, `ConditionPathExists=/etc/wick/wickd.json` | `with_no_kept_gatekeeper_file_the_first_guard_stays_and_is_said_plainly`, `a_lost_kept_file_with_the_gatekeeper_on_in_its_settings_leaves_the_first_guard`, `a_kept_gatekeeper_file_that_will_not_load_leaves_the_first_guard_and_is_journaled`, `an_unusable_gatekeeper_settings_file_leaves_the_first_guard`, `observe_mode_puts_back_the_kept_guard_and_nothing_else`, `a_wickd_json_with_a_typo_stops_apply_kept_before_anything_runs`, `only_without_wicks_firewall_and_no_kept_table_take_the_first_guard_down`, `the_helpers_limits_come_from_its_own_command_line_never_from_wickd_json`, `the_helper_takes_its_socket_group_and_state` |
| WB3-03 (Critical) | **Fixed** (the plan page's diff gets the settings-held values once pages.rs makes the one-line change in section 4; the name rules already apply there) | `core/src/screen.rs:306` (`file_changes_hiding`), `:351` (`secrets_of`); `core/src/plan.rs:191-235` (`setting_of` reads `key = value`, `hide_secret_settings` in `Command::shown`); `server/src/lifecycle.rs:710` (`Lifecycle::file_changes`), `:1127` (`secret_values`, kept in `Planned.hidden`); `server/src/mcp.rs` (`what_changes` uses it) | `no_old_or_new_secret_ever_shows_in_a_file_change`, `a_secret_setting_the_way_forgot_to_mark_is_still_hidden`, `no_plan_of_any_job_ever_shows_a_secret_old_or_new` (walks every job with secrets set and kept; with the old code it fails on the Enterprise switch) |
| NW3-02 (High) | **Fixed** | as WB3-03 | as WB3-03 (the walk covers Enterprise with the old passphrase on the board) |
| WB3-04 (Critical) | **Fixed** | `packages/router/src/jobs/backup/gpg.rs:79` (sealing is `Change::high`); `jobs/backup/mod.rs:838` (`see_shown` reads no text), `:1187` (`shown_card`: owner-only download link) | `making_a_backup_seals_it_as_text_with_the_passphrase_from_a_file_and_waits_for_the_owner`, `a_kept_backup_is_pointed_to_by_the_owners_download_link_and_its_text_is_never_on_the_page`, `a_plain_backup_pointed_to_never_shows_its_text_or_a_secret_pasted_in` |
| WB3-05 (High) | **Fixed** (dnsmasq's and sshd's parsers are matched from their documentation; not run here) | `server/src/helper_content.rs:82` (`content_problem`), `:109` (`command_problem`), `:165` (timer `Unit=` pinned), `:229` (dnsmasq, normalised, wider deny-list, file options pinned to wick's folders), `:260` (sshd drop-in exact lines), `:267` (keys only for a person's account), `:308` (hostapd), `:325` (nft `include`) | `a_unit_file_may_only_leave_a_note_file_and_start_its_own_service`, `a_dnsmasq_file_cannot_make_root_run_read_or_write_something_however_it_is_spelled`, `the_ssh_drop_in_holds_exactly_wicks_lines`, `ssh_keys_are_kept_only_for_a_persons_account_and_hold_plain_keys_only`, `an_rsyslog_file_only_forwards_the_log`, `a_hostapd_file_names_no_file_and_keeps_its_socket_for_root`, `an_nftables_file_includes_no_other_file`, `an_upgrade_names_packages_never_a_file`, `content_root_would_run_is_refused_through_the_whole_request` |
| WB3-06 (High) | **Fixed for reads; partly for writes** (a folder swapped for a link between the helper's look and `linux.rs`'s write is not caught: section 4) | `server/src/helper_files.rs:62` (`RootFiles`), `:98` (`read_without_links`: lstat walk, root-made links in root-only folders only, `O_NOFOLLOW`, `O_NONBLOCK`, one name, plain file, `/proc/self/fd` check on Linux), `:153` (`untrusted_link_on_the_way`, also before writes and removals); nft `include` refused (`helper_content.rs:325`) | `a_link_someone_else_made_to_a_secret_file_is_never_followed`, `a_folder_swapped_for_a_link_is_refused_for_reads_and_writes`, `a_second_name_for_a_file_or_a_pipe_is_refused`, `a_relative_path_or_one_that_climbs_is_refused`, `a_file_larger_than_the_limit_is_not_read`, `an_nftables_file_includes_no_other_file` |
| WB3-07 (Medium) | **Fixed** | `server/src/helper.rs:124` (change lines journaled with the plan word `root`, never dropped when full; refusals stay `-`), `:81` (limits not from `wickd.json`) | `a_change_is_journaled_as_a_change_and_nothing_runs_when_the_journal_cannot_be_written`, `the_helpers_limits_come_from_its_own_command_line_never_from_wickd_json` |
| WB3-08 (Medium) | **Fixed** | `packages/router/src/jobs/usage/mod.rs:219` (`list_connections` is advanced, so high impact) | `the_connection_list_is_off_until_the_owner_turns_it_on` |
| WB3-09 (Medium) | **Fixed** | `jobs/gatekeeper/nftables.rs:1091` (`iifname <uplink> oifname <home, guest, owner's zones> ct status dnat accept`) | `only_door_forwarding_from_the_uplink_to_the_inside_passes_as_rewritten`, `inbound_ipv6_from_the_uplink_is_denied_like_ipv4` |
| WB3-10 (Medium) | **Not mine** | address sharing (the ways fixer): section 4 | - |
| WB3-11 (Medium) | **Not mine** | name lookup (the names fixer): section 4 | - |
| WB3-12 (Medium) | **Fixed** | `server/src/reset.rs:54` (`erase`), `main.rs` (`reset_everything`, asks for `erase`), `cli.rs` (`wickd reset`); Backup page and manual, README | `a_reset_erases_the_password_tokens_settings_journal_backups_history_and_keys`, `a_folder_named_by_mistake_loses_nothing_that_is_not_wicks`, `a_folder_that_cannot_be_read_is_an_error`, `the_helper_takes_its_socket_group_and_state` (parse) |
| WB3-13 (Medium) | **Partly fixed** | `jobs/gatekeeper/nftables.rs:420` (`chains_drift`: hooks, policies, chains, each chain's rules); a rule body changed under its own comment needs `programs/nft.rs` (section 4) | `a_chain_policy_or_a_rule_moved_by_hand_is_drift_even_with_the_same_comments`, `a_loaded_gatekeeper_is_adopted_on_and_planning_the_same_again_runs_nothing` |
| WB3-14 (Low) | **Fixed** | `jobs/gatekeeper/nftables.rs:411` (`OFF_NOTICE` names public IPv6 at home and the next boot) | `turning_the_gatekeeper_off_takes_the_first_guard_down_and_says_it_comes_back_at_boot` |
| WB3-15 (Low) | **Not fixed** | needs each WireGuard profile's peers and state read in the gatekeeper's look; WireGuard answers nothing to a packet without a valid key, so the open door shows only that a tunnel exists | - |
| WB3-16 (Low) | **Fixed** | `server/src/mcp.rs:542` (`clean_lines`; steps, notices, commands, file lines and settings in `structuredContent` cleaned) | `an_agents_structured_answer_is_fenced_like_its_text` |
| WB3-17 (Low) | **Not mine** | `packages/router/src/linux.rs:252` (section 4) | - |
| WB3-18 (Low) | **Not mine** | the uplink job's keyfiles (section 4) | - |
| WB3-19 (Low) | **Not fixed, by decision** | a MAC means nothing for a peer over Tailscale or behind a router, and would need a neighbour-table look through the root helper for every login; the self-signed certificate's long life is harmless for a pinned fingerprint (section 2, D-T10) | - |
| NW3-13 (Low) | **Fixed** | `jobs/gatekeeper/nftables.rs:927` (REC-3's other ranges), the `ipsec_to_home` switch (`mod.rs`, on by default; `nftables.rs` forward chain: ESP, AH, UDP 500 and 4500 to home IPv6) | `the_uplink_turns_away_impossible_sources_but_not_its_own_neighbours`, `ipsec_reaches_home_ipv6_by_default_and_the_owner_can_turn_it_off` |
| NW3-18 (Low) | **Fixed** | `jobs/gatekeeper/nftables.rs:652` (`TAILNET_V4`, `TAILNET_V6`, `with_the_tailnet`) | `a_road_mark_is_set_before_routing_in_wicks_bits_only_and_never_for_home` |
| NW3-19 (Low) | **Fixed** | `jobs/gatekeeper/nftables.rs:797` (`output` chain, policy accept, drops only to turned-away lists) | `a_turned_away_list_also_stops_what_the_router_itself_sends` |
| CD3-10 (Low) | **Fixed** | `server/src/helper.rs:170` (no journal line, nothing runs) | `a_change_is_journaled_as_a_change_and_nothing_runs_when_the_journal_cannot_be_written` |
| CD3-11 (Low) | **Partly fixed** | `server/src/boot.rs:937` (the test reads every server file and pins each remaining job mention and job-module import, with why); `server/src/schedule.rs:64` (`timetable_way`: the timetable job found by its declaration). The card interface (`WickdCard` in `core/src/job.rs`) is not this fixer's | `the_server_keeps_no_list_of_job_ids_of_its_own` |
| BB3-01 (Low) | **Fixed** (it already was: `localhost` only with a loopback listener and a loopback peer; now pinned) | `server/src/guard.rs` (`Guard::new`, `admit`) | `localhost_is_refused_when_wickd_listens_only_beyond_loopback`, `localhost_is_a_name_only_this_machine_may_use` |
| BB3-02 (Low) | **Not changed, by decision** (D-T9) | `server/src/guard.rs:654` (a token naming a known token's id is still checked during a pause) | `a_known_token_still_works_from_an_address_paused_by_wrong_ones` |

Counts: **Fixed 19** (WB3-01 to -09 but -06 writes, -12, -14, -16, NW3-02, -13, -18, -19, CD3-10, BB3-01),
**partly fixed 3** (WB3-06 writes, WB3-13, CD3-11), **not fixed 7** (WB3-10, -11, -17, -18: other fixers' files;
WB3-15; WB3-19 and BB3-02 by decision).

### What only the real board can prove

- That systemd orders `wick-first-guard.service` before `network-pre.target` and NetworkManager, that
  NetworkManager does not start when it fails, and that `RemainAfterExit=yes` keeps a later
  NetworkManager restart from loading it over the kept rules.
- That the board's `nft` loads `first-guard.nft` (its syntax is the gatekeeper's own, already used by
  the fail-closed table) and that the first guard keeps the owner in over `br-wick` and Tailscale.
- The helper as root: `O_NOFOLLOW`, the `/proc/self/fd` check (Linux only; the macOS test run does
  not reach it), `/etc/passwd`'s accounts, and the unit's sandbox with no `--settings`.
- dnsmasq's and sshd's own reading of the spellings the content checks refuse (from their
  documentation; neither program is on this Mac).
- The IPsec, scoped-DNAT and output-chain rules on the board's kernel; `wickd reset` as root.

## 2. Decisions to record (proposed)

- **D-T1. wick's first guard.** The install ships a static default-deny table
  (`/usr/lib/wick/first-guard.nft`, root's, the gatekeeper's `FIRST_GUARD`; a test keeps
  `server/systemd/first-guard.nft` equal to it). `wick-first-guard.service` loads it as root with one
  `nft -f` before the network at every boot, in every mode, reading nothing of wick's; NetworkManager
  requires it (drop-in). It is the gatekeeper's table under the same name, so the gatekeeper adopts it
  as on, the server's guard check counts it, and the kept rules replace it in one step. Boot leaves
  it whenever the kept guard is missing, unreadable, will not load or its settings cannot be used;
  only `"without_wicks_firewall": true` with no kept table takes it down. Why: B-01/B-02, a router must
  never come up open after a typo, a lost file or a helper that will not start. Code:
  `jobs/gatekeeper/nftables.rs:122`, `server/src/boot.rs:261`, `server/systemd/wick-first-guard.service`.
- **D-T2. The guard is put back in every mode.** Observe mode still changes nothing at run time, but
  at boot the kept guard is loaded (it is what the owner kept); everything else waits for apply mode.
  Code: `server/src/boot.rs:155`.
- **D-T3. The root helper reads no file of wick's to start.** Its limits are `--set key=value` on its
  root-owned unit's command line (`helper::PARAMETERS`); `helper_requests_at_once` leaves
  `wickd.json`'s tuning. Why: a typo in a file wick can change must not stop root, and wickd must not
  loosen root's limits (WB3-02, WB3-07). Code: `server/src/helper.rs:81`.
- **D-T4. Root follows only links root made, in folders only root can change**, reads plain files
  with one name only, and journals each change (plan word `root`, never dropped) before it runs it,
  refusing when it cannot. Code: `server/src/helper_files.rs`, `server/src/helper.rs:124`.
- **D-T5. Content checks read a file the way its program does** (spaces around `=`, case, quotes,
  leading `-`, continuation lines) and SSH keys are kept only for a person's account (id 1000 or
  more, from `/etc/passwd`). Code: `server/src/helper_content.rs`.
- **D-T6. "What changes" hides secrets at the source**: every secret any command of the plan marks,
  the job's secret settings before and after (read from its settings files' JSON, kept with the plan,
  never shown), every setting named like a secret (password, passphrase, secret, psk, private or
  pre-shared key, token, also in `Command::shown`), and in a file that holds a secret every setting the
  new file no longer has. Pages and MCP use `Lifecycle::file_changes`; MCP's structured content is
  cleaned like its text. Code: `core/src/screen.rs:306`, `core/src/plan.rs:191`,
  `server/src/lifecycle.rs:710`.
- **D-T7. No page holds a backup's text; sealing a copy is high impact.** A page is also what an
  agent's look reads. Code: `jobs/backup/gpg.rs:79`, `jobs/backup/mod.rs:1187`.
- **D-T8. Turning on a personal-data view is high impact** (an advanced field): the connection list.
  Code: `jobs/usage/mod.rs:219`.
- **D-T9. BB3-02: the per-source pause stays for passwords.** It is temporary, counted before
  hashing (so it also stops CPU exhaustion), and the owner can log in from another address (home,
  Tailscale); letting a correct password through during a pause would mean hashing every guess.
  Tokens already pass: one naming a known token's id is checked during its address's pause.
- **D-T10. WB3-19: no MAC in the login record; the self-signed certificate keeps its long life.**
- **D-T11. `wickd reset` erases wick's own stores by name** (never following links, keeping the
  folders), after the owner types `erase`, and says what it cannot erase. Code: `server/src/reset.rs`.
- **D-T12. The gatekeeper: forwarded doors only from the uplink to home, guest and the owner's
  zones; IPsec to home IPv6 on by default (RFC 6092 REC-21 to REC-24); turned-away lists also in an
  `output` chain; REC-3 in full; the whole tailnet left unmarked; drift includes chain hooks,
  policies and which chain a rule is in.** Code: `jobs/gatekeeper/nftables.rs`.
- **Open item proposed: `/etc/wick` root-owned, wickd writing through the helper.** Considered for
  WB3-05/06 and not done: it moves every settings write (wickd, `wickd password`, `wickd token`) behind
  the helper. With links refused on reads, the remaining gap is the write race in section 4.

## 3. Glossary rows (proposed)

| Plain word | Expert term | Meaning |
|---|---|---|
| first guard | default-deny boot ruleset | The firewall table the install ships and root loads before the network at every boot; the gatekeeper's kept rules replace it. |
| secret setting | credential field | A setting whose name says it holds a password, passphrase, secret, pre-shared or private key or token; its value is never shown, old or new. |
| the helper's limits | privileged helper configuration | The root helper's time, size, journal and concurrency limits, set on its own command line, never in `wickd.json`. |
| reset | factory reset (erase) | `wickd reset`: removes wick's own stores so the next start is a first start. |

## 4. Needs from others

- **pages.rs (ui fixer).** `server/src/pages.rs:778` and `:1504`: replace
  `file_changes(proposal.plan(), &|path| answers.text(...))` with `life.file_changes(plan_id, &answers)`,
  so the plan page also hides the job's settings-held secrets (the name rules already apply there).
  `:769`: ask whether the job's declaration is `AfterKeep::StoreTimetableApprovals` instead of
  `job == schedule::JOB`; then `schedule::JOB` can go (CD3-11).
- **core/src/job.rs.** `AtRestart::Guard`'s doc says the `fail_closed` text is written to
  `fail_closed_file` and loaded; it is now the first guard's root-owned file, loaded only. Rename the
  fields `first_guard_file`/`first_guard` when convenient.
- **packages/router/src/linux.rs.** Reads and writes should refuse links themselves (`openat2` with
  `RESOLVE_NO_SYMLINKS | RESOLVE_BENEATH`, e.g. through `rustix`), closing the race a folder swapped
  for a link leaves between the helper's look and the write (WB3-06). Keyfiles always `0600` (WB3-17).
- **packages/router/src/programs/nft.rs.** Drift by statement, not only by comment (WB3-13): compare
  the running rules' `expr` with the file's, or `nft -j` of a checked copy.
- **packages/router/src/firewall.rs.** Optionally fold `ALSO_NEVER_FROM_THE_INTERNET_V6`
  (gatekeeper) into `NEVER_FROM_THE_INTERNET_V6`.
- **Names fixer (name lookup).** WB3-11: rebinding protection on by default, the local domain allowed.
- **Ways fixer (address sharing).** WB3-10: refuse the router's own uplink addresses as a 1:1 NAT's
  outside, require a fixed lease for its inside, check against door forwarding.
- **Uplink job's owner.** WB3-18: `ipv4.dhcp-send-hostname no` (and IPv6) on the uplink profiles wick
  writes, or an owner's choice.
- **Integrator.** The decisions in section 2 into `docs/architecture.md`; the rows in section 3 into
  `GLOSSARY.md`.

## 5. Gates

- `cargo fmt --all --check`: pass.
- `cargo clippy --workspace --all-targets -- -D warnings`: pass.
- `cargo test --workspace`: pass, 85 + 1,059 + 228 = 1,372 tests (was 83 + 1,052 + 202 = 1,337).
- `cargo build --release --locked -p wickd --target aarch64-unknown-linux-musl`: pass. Board binary
  **6,698,488 bytes** (was 6,647,752; +50,736 for the helper's content and link checks, the first
  guard, `wickd reset` and the secret masking), under the 8,000,000 budget.
- New crate: `libc` 0.2.191 (already in the build through tokio and mio) as a direct dependency of
  the server, for the `O_NOFOLLOW` and `O_NONBLOCK` constants only (their values differ by processor);
  no function of it is called, so no unsafe code.
- Idle RSS: not measured on the board. A debug build on macOS served `/login` from
  `--machine simulated` on 127.0.0.1:8291 (stopped afterwards); its RSS is not comparable.
