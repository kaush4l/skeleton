# Builder record: b5-machine (the machine, second round)

Branch `dev/b5-machine`, from `dev/firmware` at `ac55108`; `dev/firmware` merged once
(`1222865`: the firewall, steady part 2, door and documents rounds). Port 8271, simulated
machine only, settings under `scratchpad/board/machine2/`; every server started was stopped by
its PID. One test binary, run to show ARCH-22's old hang, was stopped by its PID after three
minutes.

## Tickets

| id | state | the test | commit | what changed |
|---|---|---|---|---|
| UI-21 | fixed | `simulated::tests::on_the_showcase_ad_block_fetches_then_blocks`, `…_a_backup_made_is_listed_and_opens`, `…_a_door_opens_after_the_three_shared_mode_steps`, `…_the_guest_network_can_be_made_to_the_end` (each failed on the old lab) | `b20c675` | the lab keeps a command's `--output` file (curl: a stand-in list; gpg: a sealed copy it can open again), runs wickd's job commands on its own files, keeps NetworkManager profiles (and the bridges and `nm-shared-*` tables they make), hostapd's extra names, and the statements of simple rules |
| NET-24 (the firewall lane's need) | done | `simulated::tests::on_the_showcase_a_road_a_plan_made_is_read_back`, `simulated::roads::tests::*` | `aeacebe` | `ip route replace`/`del` are kept and the next `ip -j -4/-6 route show table all` lists the road first |
| ARCH-22 | fixed | `linux::tests::a_program_the_stop_signal_does_not_end_is_left_to_a_reaper`, `…::no_program_starts_while_too_many_stopped_ones_are_still_there`, `…::a_program_that_ignores_sigterm_is_still_stopped` | `b749dd8` | after the stop signal at most `STOP_GRACE` (2 s); a child still there goes to a reaper thread, counted in `NOT_GONE`; at `MOST_NOT_GONE` (8) no new program starts, with the reason |
| RUN-15 | fixed | `linux::tests::a_program_that_ends_at_once_is_answered_without_a_fixed_wait` | `b749dd8`, `4dce3e2` | the test counts wait steps that ran out (0), on a stand-in; no test in `linux.rs` holds an upper time bound. Seen failing here at 17 ms before |
| UI-18 | fixed | `address_pool::handover_tests::choosing_dnsmasq_with_no_range_takes_the_range_lent_now`, `address_pool::dnsmasq::tests::an_empty_range_is_the_one_networkmanager_lends_in_the_network` | `de31fce` | an empty range with dnsmasq of its own is NetworkManager's own range in the network (10.77.0.10 to 10.77.0.254 on the board), for the move and after |
| BB-17 | fixed | `address_pool::tests::the_lease_field_states_the_longest_lease_the_job_takes` | `e1ae883` | the field's largest is `longest_lease_seconds` (604,800 at first start); its help names the shortest |
| NET-26 | fixed | `name_lookup::records::tests::a_cname_stands_alone_and_mail_and_services_never_point_at_one` | `1a79130` | a CNAME beside another record of its name, a CNAME at the local domain, an MX or SRV at an alias: refused, citing RFC 1034 3.6.2, RFC 2181 10.1 and 10.3, RFC 2782 |
| K-66 (name lookup's half) | fixed | `name_lookup::tests::a_form_sent_back_unchanged_before_wick_wrote_anything_plans_nothing` | `f232fed` | both ways plan nothing when the settings are the ones held and none of the job's files is there |
| K-30 | fixed | `board::ports::tests::a_ports_top_speed_is_its_fastest_supported_link_mode` | `fa3959d` | `ethtool <port>` (read-only) gives the fastest supported link mode; a "top speed" column; without ethtool it says why |
| UI-25's sentence | left alone | | | mended at a merge, as the brief says |

## UI-21: the four tasks, walked

Before (`ac55108`, `--machine simulated --dev --mode apply`, port 8271), as the ticket says:
**ad block** stopped at "Last fetched … not fetched yet" and the same fetch plan again;
**backup** at "Backups kept on this router (0 of at most 10)"; **the door** at "table ip
nm-shared-br-wick turns away every new connection"; **the guest network** at "needs a second
network" and "br-guest is not there yet".

After (`fa3959d`, walked again after the merge): **ad block** "Shield on", fetched 0 s ago;
**backup** "(1 of at most 10)", the copy downloads (an armoured block that says it is
synthetic) and opens with its passphrase; **the door** `game tcp 25565 10.77.0.150` planned and
kept after the three steps (the page then says, truly, that a double NAT stands in front);
**the guest network** all five parts "there" and the guest Wi-Fi kept. All four can be finished.

## What `simulated.rs` answers now (for every lane's tests)

- `curl … --output <f> <url>` writes `<f>`: a first line `# synthetic: …`, then `0.0.0.0
  ads.example.com`, `tracker.example.net`, `banner.example.org`.
- `gpg --symmetric … --output <f> <in>` writes an armoured block that says it is synthetic;
  `--decrypt` with the same passphrase file writes the copy back, another fails with `gpg:
  decryption failed: Bad session key`, a copy the lab did not seal fails.
- `stat --format=%Y <f>` for a file the lab keeps: the lab clock (2026-12-01T00:35:58Z).
  `date -u +%Y-%m-%dT%H:%M:%SZ` is answered from the same constant (no longer a `RECORDED` row).
- `/usr/local/bin/wickd blocklist-summary` and `blocklist-build …` run the blocklist's code on the
  lab's files (`registry::run_job_command_on`); with nothing downloaded the summary is the old
  recorded line. Its `RECORDED` row and `tool_answer` case are gone.
- `nmcli connection modify|add|delete` are kept (`delete`d profiles refuse `up`/`modify`); a
  touched profile's `connection show` is the recording with the set fields in place; the
  profile and device lists change; an added bridge is in `ip -j addr`/`link`;
  `nm-shared-<if>` is dropped when its profile leaves shared mode and made for a new shared
  bridge. Untouched, every answer is byte for byte the recording.
- `systemctl start|restart hostapd@<radio>.service` puts each `bss=` block of
  `/etc/hostapd/<radio>.conf` on the air: `iw dev` and `ip -j addr`/`link` show it in its bridge.
- A loaded table's rule has statements when every word is one the lab reads (interfaces,
  `meta`, addresses, ports, `icmp type`, `ct state`, one verdict); others none, as before.
- `ip [-6] route replace|del` are kept (above).

`WHAT_IT_PRETENDS` now names profiles, roads, the stand-in download and the sealed copy.

## Decisions to propose

- **P-1** (amends A167). The lab also keeps what a command writes to its declared output file,
  runs wickd's own job commands on its own files through `registry::run_job_command_on`, and
  keeps NetworkManager profiles, roads and hostapd's extra names. What it fetches or seals is a
  stand-in that says so, and `WHAT_IT_PRETENDS` names it.
- **P-2** (ARCH-22). A program past its time gets SIGKILL and at most `STOP_GRACE`; one still
  there is reaped on a thread of its own and counted; at `MOST_NOT_GONE` no new program starts.
- **P-3** (UI-18). An empty range means NetworkManager's own range in the network, for both
  ways of the address pool.

## Glossary rows added

None.

## Needs from others

- **road map's owner, `jobs/road_map/mod.rs` `Seen::has`**: a road is compared whole, `out`
  included, and the kernel always names the connection, so a road typed without `out` is
  planned again at every Check (here and on the board). Compare `out` only when the owner gave
  one.
- **`docs/research/hosting.md` line 240**: "a program that will not die … holds one of the
  root helper's 8 places for ever" is closed by ARCH-22 (`b749dd8`).
- **README "Try it on a laptop"**: one line could say the four tasks now walk to the end, and
  that downloads and sealing are stand-ins (`WHAT_IT_PRETENDS` says it on every page).
- **`registry.rs`** (shared, lines added only): `JobFiles` and `run_job_command_on`. The
  blocklist's `build_command` and `summary_command` could call it with `&Disk`, so the words are
  matched once (blocklist's owner).

## Seen for other lanes or the architect

- The lab keeps every file the health tick writes (RUN's note): unchanged here.
- The home network replans when a form with an added network is sent again (seen once while
  walking the guest network; not chased).
- The name lookup now card still says "on with the first plan"; with K-66 that is the first
  plan that changes something.

## The gate

`scripts/check.sh` exit 0 at `4e28495`, the last code commit (after the merge of
`dev/firmware` at `1222865`): fmt, clippy `-D warnings`, 2,158 tests passed, 0 failed, the
structure test among them (no `KNOWN` row moved; lines written twice 356); cargo-deny and
cargo-audit not installed, so not checked. Board binary (aarch64 musl, release): **8,376,192
bytes before** (`ac55108`, built from an export in the scratch folder), **8,496,904 after**
(+120,712; the after includes the merged firewall, steady, door and documents rounds, so this
lane's own share is smaller). Budget 12,000,000, aim 10,000,000.
