# Builder record: b2-machine (the machine seam and the jobs nearest it)

Branch `dev/b2-machine`, from `dev/firmware` `2150066`; `dev/firmware` merged in twice (`eb716bf`,
then the structure gate). Port 8361, simulated machine only, settings under
`scratchpad/board/machine/`; the one server started was stopped by its PID.

## Tickets

| id | state | the test | commit | what changed |
|---|---|---|---|---|
| NET-5 | fixed | `name_lookup::tests::an_address_the_router_holds_is_refused_as_a_server`, `…::on_the_recorded_board_the_home_address_is_refused_as_a_server` | `2d26a11` | every address on any interface (`ip -j addr`, already asked) is refused as a server and as a server for one domain |
| UI-4 (a), (b) | fixed | `simulated::tests::a_kept_gatekeeper_runs_on_the_showcase_and_nobody_changed_it_by_hand`, `…::on_the_showcase_the_home_networks_shared_mode_steps_can_be_done` | `54b8a4f` | the simulated machine remembers tables loaded by `nft -f` (shown in the next ruleset: chains with hook, priority, policy; rules by comment; masquerade lines with their statements) and units started or stopped by `systemctl` |
| UI-4 (c), LN-6 (backup half) | fixed in the machine; needs one line in `main.rs` | `simulated::tests::with_a_settings_folder_backup_finds_the_job_files_and_makes_a_plan` | `54b8a4f` | `Simulated::with_settings(folder)`: `/etc/wick` reads (and `ls` lists) wickd's settings folder; plans still write to memory |
| NET-6 | fixed | `tunnel::wireguard_nm::tests::a_port_another_program_listens_on_is_refused_with_its_name` | `e048a70` | the WireGuard way reads `ss` and refuses a UDP port another program holds, naming it (its own running port excepted) |
| PC-1 | fixed | `linux::tests::a_program_that_ends_at_once_is_answered_without_a_fixed_wait`, `…::a_program_that_closes_its_output_and_runs_on_is_still_waited_for` | `0eba93c` | the wait between checks is the stdout reader's "closed" channel, 0.5 ms doubling to 10 ms; measured here (release, 300 runs): `true` 2.0 ms median (was 12.8), `ifconfig -a` 4.2 ms (was 12.8) |
| SEC-3 | fixed | `admin_access::wickd::tests::a_change_to_the_ssh_keys_is_high_impact_even_with_no_step` | `325b418` | `ssh_keys` is advanced, so any change is high impact and an agent's waits for the owner |
| LN-2 | fixed | `home_network::nm_bridge::tests::changing_only_the_size_says_the_network_grows_and_the_router_stays` | `ae59a61` | a size-only change says the network grows (or shrinks: reconnect devices outside it); no "moves", no "cut off" |
| LN-4 | fixed | `name_lookup::tests::before_the_first_plan_the_now_card_says_the_protection_starts_with_it` | `9fe5b07` | "not yet: on with the first plan (wick has written no settings yet)" |
| LN-5 | fixed | `admin_access::tests::on_the_recorded_board_the_ssh_server_is_installed` | `17963df` | synthetic `/etc/ssh/sshd_config` and `/etc/passwd` (root, ubuntu), each saying so |
| LN-6 (shaping half) | fixed | `simulated::tests::on_the_showcase_traffic_shaping_can_be_planned` | `3f7480e` | the showcase answers `modinfo -F filename` for the six queue modules (made-up kernel version `6.8.0-synthetic`) |
| RQ-L1 | fixed | `no_links::tests::read_text_keeps_its_buffer_and_mends_only_bad_bytes` | `127415e`, `0effbcc` | `no_links::text_from` keeps a UTF-8 buffer; linux.rs uses it, journalctl mends its own bytes the same way |
| F-18 | fixed (needs one checker change) | `name_lookup::records::tests::*` (3), `name_lookup::tests::other_records_are_planned_into_the_drop_in_and_kept_at_home` | `acd4e2c` | "Other records": cname, mx, srv, txt lines for names in the local domain, into the drop-in as `cname=`, `mx-host=`, `srv-host=`, `txt-record=` and read back; `Most other records` (64) |
| steady's ask | done | `no_links::tests::a_half_written_file_has_the_named_suffix_and_the_next_write_replaces_it` | `af6aa11` | `no_links::HALF_WRITTEN` |

Every test was seen failing before its fix, except F-18's (a new feature: its tests do not
compile without it) and HALF_WRITTEN's (does not compile without the constant).

Walked on the running server (simulated, `--mode apply`, port 8361): Gatekeeper on, Apply, Keep:
the page says "on, and its rules are loaded", no "changed by hand"; a Wi-Fi plan then offers
Apply (no "gatekeeper is not running").

## Structure test

After the merge: GREW `name_lookup/mod.rs` `draw_page` (109 → 114, through LN-4 and F-18): the
rebinding badge and the routed-domains note are functions of their own, so it is under 100 and
its KNOWN row is deleted (DONE). NEW `programs/journalctl.rs` named `no_links` (a layer above
programs): it mends its bytes itself. `jobs/admin_access/mod.rs` now takes
`crate::programs::ss::SSH_PORT`: the `pub use` in `firewall.rs` can go.

## Decisions to propose

- **P-1.** The simulated machine remembers what plans do (files, tables loaded by `nft -f`,
  units by `systemctl`), and says in `simulated::WHAT_IT_PRETENDS` what it still does not
  (addresses, routes, NetworkManager profiles, Wi-Fi read back as recorded). The recorded board
  (`Simulated::new`) answers exactly as recorded until a plan runs.
- **P-2.** Records of name lookup are only for names in the local domain; a CNAME only to a local
  name.

## Glossary rows added

None.

## Needs from others

- **`server/src/main.rs`** (UI-4 (c), LN-6 backup half): `simulated_machine()` takes the
  settings folder and returns `Simulated::showcase().with_settings(&settings)`; `prepare` calls
  `simulated_machine(&settings)`. Then Backup finds the job files on a laptop. Also `HALF_WRITTEN`
  can be `wick_router::no_links::HALF_WRITTEN`.
- **`server/src/html.rs`**: beside the "simulated machine" badge, show
  `wick_router::simulated::WHAT_IT_PRETENDS` (a `title`, or one muted line under the dev banner).
- **A server test** (UI-4's check): on `Simulated::showcase()` in apply mode, keep the gatekeeper,
  then a Wi-Fi plan offers Apply (no `NO_GUARD`); with `with_settings` on a temp folder, Backup
  "Make a backup now" plans.
- **Shield lane, `programs/dnsmasq_conf.rs` `KNOWN`** (F-18), under "Name lookup":
  `("cname", Kind::Many), ("mx-host", Kind::Many), ("srv-host", Kind::Many), ("txt-record", Kind::Many),`
- **`docs/manual/tunnel.md` "### Listen port"** (NET-6): add "A port another program already
  holds (`ss`: Tailscale's 41641, the name server's 53) is refused, with its name."
- **`docs/learn/07-names-and-dns.md` line 92** (LN-4): the table now says "not yet: on with the
  first plan (wick has written no settings yet)", not "off (wick has written no settings yet)".
- **`packages/router/fixtures/README.md` line 105** (shared, I only added lines): "not answered
  by the simulated board, which keeps no unit state" is no longer true; units a plan started or
  stopped are remembered (row added under "Synthetic answers").
- **`docs/comparison/dd-wrt.md` 2 and 5.1, `docs/judging/swarm-compare.md`**: `wait_within` no
  longer polls every 10 ms (PC-1 numbers above).
- **Lead, `docs/board/features.md` 5.15**: built, `name-lookup › records`.

## Seen for other lanes or the architect

- `no_links::text_from` would sit better in `machine.rs` (one place for "bytes from the machine
  to text"); `no_links` is about links.
- The simulated ruleset gives each rule only its comment (and masquerade lines their
  statements); counters and sets spread over lines are not shown. A real nft-text-to-JSON
  translator is out of this lane's size.

## The gate

`scripts/check.sh` exit 0 at the commit before this record (`525d41f`): 1,929 tests passed, the
structure test among them. Board binary (aarch64 musl, release): **8,052,696 bytes before**
(`2150066`, built from an export of that commit in the scratch folder), **8,153,648 after**
(+100,952, budget 12,000,000, aim 10,000,000). The after includes the two `dev/firmware` merges
(the health and structure lanes), so this lane's own share is smaller than the difference.
