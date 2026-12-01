# Board wave 1, fourth part: the install builder's record (second round)

Lane: install. Branch `dev/b4-install`, from `dev/firmware` `a241d6c`, `dev/firmware` merged at
`ee02c86` (before any work) and `7c66ae7` (before the gate). Port 8269 (not used: nothing here
needed the server), scratch folder `scratchpad/board/install2/`.

| id | state | the test's name | commit | what changed, in one line |
|---|---|---|---|---|
| the guard's hold (b4-docs need 1) | fixed (shown on the recorder and the simulated machine; not run on Linux) | `install::tests::a_boot_where_install_held_the_first_guard_never_loads_it`; `first_guard_off_takes_away_both_starters_and_then_the_first_guard_that_runs`; `a_held_guard_stays_held_on_an_upgrade_and_the_words_say_how_to_turn_it_on`; `first_guard_on_turns_a_held_guard_on_with_both_starters`; `the_guards_starters_are_its_units_link_and_the_drop_in_that_wants_it`; `the_first_guard_and_its_fallback_are_told_apart_from_the_gatekeepers_own_rules`; `cli::tests::install_alone_only_shows_the_plan_and_apply_takes_the_steps`; the documents test `the_pi_pages_way_back_undoes_everything_that_loads_the_guard_at_boot` (changed) | `c946b85` | a held first guard is loaded by nothing at boot, `put_back_guard` included; `--first-guard-on` / `--first-guard-off` switch it |
| F-87 | fixed (not run on Linux) | `install::uninstall::tests::an_installed_machine_loses_the_program_the_units_and_the_guard_and_keeps_the_stores`; `the_second_word_removes_the_stores_and_roots_record_and_only_those`; `a_machine_without_wick_has_nothing_to_do_and_a_second_run_finds_nothing`; the cli test above | `704f876` | `wickd uninstall` shows its plan, `--apply` takes it; the stores stay unless `--erase` and the typed word |
| K-67 (its rest) | fixed | `install::tests::the_built_in_files_are_byte_equal_to_server_systemd_and_cover_it` (unchanged; it keeps the new text built in) | `1b6c711` | the five unit comments say "Installed by `wickd install` (server/src/install.rs)" |

## The lock-out was real

Read from the code, then seen: install held the guard (unit not enabled, no drop-in) but enabled
`wick-apply-kept.service`; with `wickd.json` present (after `wickd password`), every boot ran
`put_back_guard`, and with no kept gatekeeper table it ran `nft -f /usr/lib/wick/first-guard.nft`
through the helper. The test above, before the fix, on a simulated board without the unit's
link and without the drop-in, failed with the journal line
``apply-kept ran `nft -f /usr/lib/wick/first-guard.nft` for gatekeeper: done``. The first
guard lets in only loopback, `br-wick` and `tailscale0`: on a fresh Pi, SSH from the home LAN
(the Pi's uplink) stops at the first reboot.

Other loaders checked and not a lock-out: the gatekeeper's undo loads the first guard only
when the first guard was what ran before (`undo_to_the_first_guard`,
`gatekeeper/nftables.rs:607-613`); a held guard is never running, so its undo is not that.

## How "held" is kept, and why that way

**Held = nothing in systemd starts the first guard at boot**: neither the unit's `[Install]`
link `/etc/systemd/system/sysinit.target.wants/wick-first-guard.service` nor NetworkManager's
drop-in `/etc/systemd/system/NetworkManager.service.d/wick-first-guard.conf` is there
(`install::GUARD_STARTERS`). `boot::first_guard_held` asks the machine `has(Thing::File(…))`
for each (on Linux a plain `exists()` by the user `wick`, which may read `/etc/systemd/system`;
on the simulated machine every file is there unless `without`, so the showcase and every
older test are not held). When held, `put_back_guard` loads nothing and journals:
"gatekeeper: the first guard is held, so it is not loaded although <why>: … Turn it on with:
sudo wickd install --apply --first-guard-on". A kept gatekeeper table still loads: those are
the owner's rules, applied under keep-or-undo.

Why the unit's own state and not a mark file (b): the starters are the very state systemd obeys,
so there is no second switch that could disagree with it (a mark beside the guard's files could
say "held" while the drop-in still starts the guard, or the reverse). Both places are root's
(0755 root folders); the user `wick` cannot write them, so a wickd that was taken over cannot
hold the guard by writing a file of its own. Its failure direction is the safe one for access:
a missing link means systemd does not start the guard either, so boot matches systemd.

## The switch (c), and what held means for loaded rules

- `sudo wickd install --apply --first-guard-on`: the nft check of both files, the drop-in, the
  unit enabled, and started (after the warning; never with no `nft`). The old spelling
  `--first-guard-anyway` still parses as it.
- `sudo wickd install --apply --first-guard-off`: the drop-in removed (never through a link),
  `systemctl daemon-reload`, `systemctl disable wick-first-guard.service`, and last, only when
  what runs under `inet wick_gatekeeper` is exactly the first guard or its fallback (comment for
  comment against the two shipped files), `nft delete table inet wick_gatekeeper`. The
  gatekeeper's own rules are never deleted, and the unit is never stopped.
- No word: a guard that starts at boot stays on; a held one stays held. **Only a first install**
  (the guard's unit file not yet in place) turns it on by itself, when it finds `br-wick`; every
  later run, an upgrade included, names `--first-guard-on` instead. Before, a later `--apply`
  turned it on (and started it) as soon as `br-wick` existed, which cuts off an owner who reaches
  the board over its uplink.
- The plan says it plainly whenever the guard is held: "Held means nothing loads the first guard
  at boot: not its unit, not NetworkManager's drop-in, not wickd apply-kept (the journal says
  so at each boot). Holding it unloads nothing:" then what runs now (the first guard: stays
  until the next boot, or is taken out by `--first-guard-off`; the gatekeeper's own rules: stay
  and load at every boot; none; or could not be read without sudo).

## Decisions to propose

- **P-1. A held first guard is the absence of both its starters** (`install::GUARD_STARTERS`:
  the unit's link and the drop-in), read by install and by `boot::first_guard_held`; no mark
  file. Amends A170.
- **P-2. One command each way:** `wickd install --apply --first-guard-on` and
  `--first-guard-off`. `--first-guard-anyway` stays as the old spelling of `--first-guard-on`
  until the pages that name it change (Needs 2, 3), then goes.
- **P-3. Install turns the first guard on by itself only on a first install that finds
  `br-wick`.** Afterwards only `--first-guard-on` does. Amends A170 ("once `br-wick` exists,
  `sudo wickd install --apply` enables it").
- **P-4. `--first-guard-off` never stops the unit, and takes out only the first guard**
  (or its fallback), last, so the way back from a lock-out is one command; the gatekeeper's
  kept rules stay.
- **P-5. `wickd uninstall`** shows its plan and takes `--apply`; it keeps `/etc/wick`,
  `/var/lib/wick`, `/etc/wick-hosting` and `/var/lib/wick-helper` unless `--erase` and the typed
  word `erase` (reset's word); it always keeps the user and group `wick`, `.wick-old` copies,
  the ways' own folders and other programs' files; it disables the first guard but never stops
  it, and says that what runs stays until the next boot. It is carried by
  `Command::Install(Wish { uninstall: Some(..) })`, so `main.rs` keeps its one arm.

## Lines in `server/src/boot.rs` (the lifecycle lane's file)

Only inside and beside `put_back_guard`, at `d9c9ecb`:

- `:280-284`, inside `put_back_guard`, just before `match run(life, &way, &load(first_guard_file))`:
  `if first_guard_held(life) { return format!("{id}: the first guard is held, …"); }`.
- `:295-306`, a new function right after `put_back_guard`: `pub fn first_guard_held(life:
  &Lifecycle) -> bool` (doc comment and two lines).

Nothing else in the file changed; `apply_kept` is untouched.

## Files outside my list that I wrote

- `packages/router/tests/every_concept_is_explained.rs`: only the test
  `the_pi_pages_way_back_undoes_everything_that_loads_the_guard_at_boot` (as the brief says).
- `docs/engineering/concepts.md` (in no lane's list this round): the command row's word
  `uninstall`, and one row for `server/src/install/uninstall.rs`. The documents test
  `the_engineers_server_table_names_every_module_route_and_command` requires both.
- `GLOSSARY.md` (shared, added lines): **held** (the first guard), **uninstall**.

## Needs from others

1. **(e) The Status page (owner of `server/src/html.rs` banners / `server/src/monitor.rs`).**
   When `crate::boot::first_guard_held(&life)` is true and the gatekeeper's table does not run
   (`crate::boot::guard_on_machine(&life) == Ok(false)`), add a banner under "Waiting for you":
   "The first guard is held: nothing of wick's guards the router at boot. Turn it on with: sudo
   wickd install --apply --first-guard-on" (the command is `crate::install::TURN_ON`). Install's
   own plan and every boot's journal already say it; the banner is what makes it seen once the
   home network exists. The home network's plan cannot tell (no job reads systemd), so the
   banner is the place.
2. **Docs (`docs/engineering/working.md:586`).** "unless `--first-guard-anyway`." → "unless
   `--first-guard-on`; `--first-guard-off` holds it again, and `boot::first_guard_held` reads the
   same two places (`install::GUARD_STARTERS`), so `wick-apply-kept.service` loads no held guard."
   And `docs/manual/gatekeeper.md:370-371`: "(`sudo wickd install --apply`, once `br-wick`
   exists)" → "(`sudo wickd install --apply --first-guard-on`)".
3. **Lead (`GLOSSARY.md:484`, an existing row).** "`--first-guard-anyway` turns the first on all
   the same." → "`--first-guard-on` turns the first on all the same." Then `cli.rs` can drop the
   old spelling. And A170 in `docs/architecture.md` with P-1, P-3.
4. **`server/src/main.rs` owner (optional).** A `Command::Uninstall` arm would read better than
   `install::main` handing on; until then nothing is needed.

## For security to check again

- That no declared `Allow::File` pattern (the schedules way's
  `/etc/systemd/system/wick-schedule-*.service` and `.timer`, in the helper's
  `ReadWritePaths=/etc/systemd/system`) can name `sysinit.target.wants/wick-first-guard.service`
  or `NetworkManager.service.d/wick-first-guard.conf` (a `*` that crosses `/`, or `..`): the
  helper removing either would hold the guard. Creating them is the safe direction.
- `--first-guard-off`'s `nft delete` runs only after `nft -j list ruleset` (read as root, clean
  environment, full path) showed exactly a shipped guard's comments.
- `wickd uninstall --erase` runs `/usr/bin/rm -r --one-file-system --preserve-root=all -- <folder>`
  on four fixed folders only, after the typed word.

## Seen for the architect

- `install.rs` is 1,400 lines with its tests (the file limit is 1,500): uninstall went into
  `install/uninstall.rs`. The plan, the hands and `look()` could follow it into that folder.

## What the owner must try on a Pi (nothing here ran with `--apply`)

```sh
# a fresh Raspberry Pi OS (bookworm), reached over SSH on its home LAN address (its uplink)
sudo ./wickd install                    # plan: the first guard "held" (no br-wick), and why
sudo ./wickd install --apply
ls /etc/systemd/system/sysinit.target.wants/wick-first-guard.service   # No such file
ls /etc/systemd/system/NetworkManager.service.d/                       # no wick-first-guard.conf
sudo -u wick wickd password --settings /etc/wick
sudo systemctl restart wickd.service
sudo systemctl reboot
ssh pi@<home address> true             # still answers: the lock-out is mended
journalctl -b -u wick-apply-kept.service | grep "first guard is held"
sudo nft list tables                    # no inet wick_gatekeeper
sudo ./wickd install                    # held, names --first-guard-on; nothing else to do
# with Tailscale or the console at hand:
sudo wickd install --apply --first-guard-on    # guard on now and at boot
sudo wickd install --apply --first-guard-off   # from the console: SSH answers again at once
sudo wickd uninstall                    # the plan; then: sudo wickd uninstall --apply
```

## The gate

`scripts/check.sh` exit 0 at `d9c9ecb` (after merging `dev/firmware` `7c66ae7`): fmt, clippy
`-D warnings`, 2,081 tests passed, 0 failed, 1 ignored (wickd 450, of which 31 are install's,
uninstall's and the cli's install tests; the documents test 17), the structure test with no
NEW, GREW or DONE; 0 strings naming a home folder. Supply chain: NOT CHECKED (cargo-deny and
cargo-audit are not installed here).

Board binary: **8,354,424 bytes** after (budget 12,000,000). Before: 8,357,224 bytes for
`dev/firmware` `7c66ae7`, built from an exported copy under `scratchpad/board/install2/before/`
with the gate's flags; that copy's folder is outside the home folder, so its source paths are
not shortened to `~` and are longer. The two are not byte-comparable: install's own share is a
few KB of code and words.
