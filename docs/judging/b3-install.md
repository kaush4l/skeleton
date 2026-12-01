# Board wave 1, third part: the install builder's record

Lane: install (one step to a running service). Branch `dev/b3-install`, from `dev/firmware`
`eb716bf`, `dev/firmware` merged at `c81df48` (early, for the structure test) and again at
`b8ffb9f`. Port 8251 (not used: install serves nothing), scratch folder `scratchpad/board/install/`.

| id | state | the test's name | commit | what changed, in one line |
|---|---|---|---|---|
| F-55 | fixed (built; not run on Linux, see "Could not test") | `install::tests::a_fresh_machine_gets_every_step_in_the_readmes_order`; `an_installed_machine_has_nothing_to_do`; `a_newer_binary_writes_only_the_binary_and_starts_only_the_programs_again`; `a_changed_unit_is_written_and_only_its_service_starts_again`; `a_running_first_guard_is_never_loaded_again_over_kept_rules`; `without_the_home_bridge_the_first_guard_is_not_enabled_and_the_words_say_why`; `the_anyway_word_enables_the_guard_after_the_warning`; `without_nft_the_guard_is_held_even_with_the_anyway_word`; `without_root_applying_is_refused_before_any_step`; `without_systemd_install_is_refused_even_to_show_the_plan`; `a_failing_step_stops_the_run_and_names_done_failed_and_not_tried`; `the_last_words_name_the_password_command_and_never_a_secret`; `the_built_in_files_are_byte_equal_to_server_systemd_and_cover_it`; `cli::tests::install_alone_only_shows_the_plan_and_apply_takes_the_steps` | `43222a7` (code), `c665611` (docs) | `wickd install` shows the README's steps as a plan; `--apply` (root) takes them, skips what is true, stops at the first failure; run again to upgrade |

How it was seen failing: the tests were written against a `plan`, `refusal` and `run` that
returned nothing: 10 of the 14 failed (the parse test, the byte-equal test, the last words and
"nothing to do" passed against empty answers, as they should: an empty plan has nothing to
do). Then the code; all 14 pass.

## What is built

- `server/src/install.rs` (new, a leaf: it uses no server module and only `main.rs` calls it).
  - **Facts** (`Facts`): root or not (from `/proc/self/status`, no unsafe code), systemd
    (`/run/systemd/system`), `br-wick` (`/sys/class/net/br-wick`), `/usr/sbin/nft`, the
    group and user `wick` (`/etc/group`, `/etc/passwd`), each folder's and shipped file's
    mode, owner and text, whether `/usr/local/bin/wickd` holds the running program's bytes,
    which units are enabled and active (`systemctl is-enabled`, `is-active`: read-only),
    and whether `/etc/wick/wickd.json` exists (never read).
  - **Plan** (`plan(&Facts, Wish) -> Plan`): pure. Every step is `Already`, `Held(why)` or
    `Do(actions)`. Order: group, user, `/etc/wick`, `/var/lib/wick`, the program,
    `/usr/lib/wick`, the two guard files, `nft -c -f` of both, the drop-in, the five units,
    `daemon-reload`, `enable`, `start`, `restart`.
  - **Hands** (`trait Hands`: `run(program, args)`, `write(path, contents, mode, owner)`):
    `RealHands` runs argument lists (never a shell) and writes each file beside its place,
    flushed, chmod and chown, then renamed over it (a running wickd keeps its old file); the
    tests' `Recorder` writes down what it was asked.
  - **Run** (`run(&Plan, &mut dyn Hands) -> Report`): done, the one failed step with the
    program's own words, not tried. Exit 1 when one failed.
- `server/src/cli.rs`: `Command::Install(Wish)`, `install [--apply] [--first-guard-anyway]`,
  its help, a parse test. `main.rs`: `mod install;` and one arm.
- Units and guard files built in with `include_str!` from `server/systemd/`; the test keeps
  them byte-equal and fails when a new file lands in `server/systemd/` without being installed.
- No unit was changed.

**Run again, upgrade.** A step whose file has the same text, mode and owner, a folder with
the right mode and owner, an enabled unit, an active service: already, not run. A second
run after a good one: every step already (tested). A newer binary: the copy, a
daemon-reload, `systemctl restart wick-helper.service wickd.service` (tested). A changed
`wickd.service`: that file, the reload, `restart wickd.service` only (tested).

**Never locks the owner out (DOC-2).** No `br-wick` and no `--first-guard-anyway`: the
guard files are written and checked, the guard unit file is written, but it is neither
enabled nor started, and the plan says why and the command that enables it later. **The
drop-in is held too:** it says `Wants=wick-first-guard.service`, and `Wants=` starts the
wanted unit whenever NetworkManager starts, enabled or not, so with the drop-in installed the
guard would load at every boot. A running first guard is never started or restarted by
install (it is `RemainAfterExit`; starting it again would load it over the owner's kept
gatekeeper rules); a changed guard file says "takes effect at the next boot". Once the guard
is enabled (by an earlier run or the owner) it is never held again.

**No secrets.** What wickd does with no password (read in `main.rs` and `config.rs`): it
starts with defaults (observe mode, `127.0.0.1:8088`, plain HTTP on loopback), prints "no
admin password is set, so nobody can log in", and the two boot stages skip
(`ConditionPathExists=/etc/wick/wickd.json`). `wickd password` writes `wickd.json` and says
"Restart wickd to use it". So the last words are: the password command as `wick`, the
restart, and where the pages answer (loopback 8088, or what `listen` says when `wickd.json`
already exists).

**Where it cannot work.** Run on this Mac with the built binary:

```text
$ wickd install
wickd: wickd install works only on a Linux machine that runs systemd, and this one does not, so nothing was changed.
exit 1
$ wickd install --apply            (the same sentence, exit 1)
$ wickd install yes
wickd: I do not know "yes" for wickd install. Try wickd --help.
exit 1
```

## Decisions to propose

- **P-1. The word is `--apply`.** `wickd install` is the plan; `wickd install --apply` takes
  the steps. It is the glossary's word for running a plan's steps and the same word as
  `--mode observe|apply`: observe looks and plans, apply changes. Every other wickd command
  takes `--flags`, so it is a flag, not a bare word. (Install keeps no undo record, unlike a
  job's apply; it is made safe by being re-runnable instead.)
- **P-2. `--first-guard-anyway`** enables the first guard with no `br-wick`, after the
  warning; it does not override a missing `nft` (the unit would only fail).
- **P-3. The drop-in goes in only with the guard** (above). Without the guard, NetworkManager
  does not wait for a firewall at boot: that is the state of the machine before install, and
  the plan says so.
- **P-4. Install never starts a running first guard again**; new guard files take effect at
  the next boot.
- **P-5. Install never reads `wickd.json`**; it only asks whether it exists, to word the end.

## Proposed ticket: uninstall (out of scope here)

`F-? · Medium · gap · wickd uninstall`: the same plan-then-`--apply` shape, the reverse
order. **Removes:** `systemctl disable --now` the five units (the first guard last, after
saying it opens the uplink side again), then `nft delete table inet wick_gatekeeper` only if
the owner says so; the five unit files, the drop-in, `daemon-reload`; `/usr/lib/wick` and
its two files; `/usr/local/bin/wickd`. **Keeps** unless a second word asks and the owner types
a word like `reset`'s: `/etc/wick` (settings, the password's hash, tokens, kept tables),
`/var/lib/wick` (the journal and its key, backups, usage history, TLS key), the root helper's
journal `/var/lib/wick-helper` (root's record of what root did: never removed), the user and
group `wick` (files may still name them), and everything other programs keep (NetworkManager
profiles, dnsmasq leases). Its plan must say that the rules wick's jobs loaded stay in the
kernel until the next boot.

## Structure test

`server/src/structure.rs`, rule 9: `"server/src/install.rs"` is added to `MAY_RUN_COMMANDS`
beside the root helper's two files (one list line, with a two-line comment). Reason: install
runs programs as root by hand, before the helper or any plan exists, so it cannot go through
the applier. Rule 9's words (`machine.run(` and the like) do not match install's
`hands.run(` today, so the gate passed without the line; it is there so the standing is
written down, not hidden by a variable's name. For the architect to confirm or remove. The
lifecycle test `only_a_plan_changes_the_machine_except_the_places_named_here` does not see
install either (same words), so it is not named there. `cargo test -p wickd structure`: 20
passed; no NEW, GREW or DONE. The longest function in `install.rs` is under 40 lines.

## Glossary rows added

**install** (`wickd install`), **held** (an install step).

## Needs from others

- **The lead: `GLOSSARY.md` on `dev/firmware` holds conflict markers** (`<<<<<<< HEAD`,
  `=======`, `>>>>>>> dev/firmware`, lines 452 to 473 at `b8ffb9f`; from the merge
  `788b14b`). Delete the three marker lines; both sides' rows look meant to stay. My rows are
  added after them.
- **The docs lane:** `docs/engineering/` (if it describes installing) and the course may
  want one line pointing at `wickd install`; I did not edit them (not my files).
- **CHANGELOG (the lead):** under Unreleased: "`wickd install`: put wick on a Linux machine
  in one step; `--apply` to take the steps; run again to upgrade (F-55)."

## Seen for other lanes or the architect

- The unit comments in `server/systemd/` (`wick-first-guard.service`, `wick-helper.service`,
  `wickd.service`, the drop-in) still list the hand install commands. They are true but now a
  second place that says how to install; a later pass could point them at `wickd install`.
  Not changed here: changing a unit changes the installed bytes, so every installed board
  would see an "upgrade" for a comment.
- If the gatekeeper's kept rules are already loaded and the first guard was held (no
  `br-wick`) and later enabled, starting the guard loads it over those rules once, until the
  next boot puts the kept rules back. Rare (the guard is held only before a home network
  exists); worth one line on the gatekeeper's page.
- `wickd.service` with no `wickd.json` starts and serves loopback only: good for install, but
  the start line "nobody can log in" goes to the journal, not to the person who installed;
  install's last words cover it.

## Could not test

No Linux here and never the board. So `look()` on a real machine, `RealHands`, GNU
`install -d`, `groupadd`/`useradd`, `systemctl` and `nft -c` were not run. The owner's first
run on the board, in a safe order (console or Tailscale at hand; one SSH session kept open,
and a second one opened to check before closing it):

```sh
# on the laptop
cargo build --release --locked -p wickd --target aarch64-unknown-linux-musl
scp target/aarch64-unknown-linux-musl/release/wickd board:
# on the board
./wickd --version
sudo ./wickd install                         # read the plan: nothing changes
sudo ./wickd install --apply                 # if no br-wick: the guard and drop-in are held
sudo ./wickd install                         # a second look: every step "already"
systemctl status wick-helper.service wickd.service wick-first-guard.service
sudo -u wick wickd password --settings /etc/wick
sudo systemctl restart wickd.service
curl -sI http://127.0.0.1:8088/              # the login page answers
# only with br-wick up, or over Tailscale/console with --first-guard-anyway:
sudo wickd install --apply
ssh board true                               # from a new session, before closing the old one
# the way back, at the console, if locked out:
#   sudo systemctl disable --now wick-first-guard.service && sudo nft delete table inet wick_gatekeeper
```

Then the upgrade: copy a newer build, `sudo ./wickd install` (expect: the program,
daemon-reload, restart of the helper and wickd only), `sudo ./wickd install --apply`.

## The gate

`scripts/check.sh` exit 0 at the merge of `dev/firmware` `b8ffb9f` into this branch: fmt,
clippy `-D warnings`, 1,924 tests passed (core 116, router 1,421 with 1 ignored, the docs
test 11, wickd 376, of which 14 are this lane's), the structure test included. Supply chain
not checked here (cargo-deny and cargo-audit are not installed). The board binary: 8,101,352
bytes at `eb716bf`, **8,155,648** after (+54,296; this includes what `dev/firmware` gained
between `eb716bf` and `b8ffb9f`, so install's own share is smaller: about 20 KB of built-in
unit and guard text plus its code). Budget 12,000,000, aim 10,000,000.
