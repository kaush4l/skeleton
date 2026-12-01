# Board wave 1, fourth part: the security builder's record

Lane: security. Branch `dev/b4-security`, from `dev/firmware` `b42f1a0`, `dev/firmware`
merged at `5132b4d`, then three times more before the gate (last at `cdd89bc`). Port 8261 (not used: nothing here needed the
server), scratch folder `scratchpad/board/security/`.

The lane's cut changed mid-round (the coordinator): SEC-10, SEC-15 (blocklist), K-38
(auto check) and SEC-16 (structure rule 9) left this lane; NET-23 and K-69 joined it.

| id | state | the test's name | commit | what changed, in one line |
|---|---|---|---|---|
| SEC-9 | fixed | `helper_content::tests::a_curl_file_holds_only_the_lines_the_hosting_way_writes`; `nm_dnsmasq_curl::tests::every_providers_curl_file_passes_the_helpers_check_in_roots_folder` (the check is `programs::curl::ddns_file_problem`, below the job and the server, so neither names the other: structure rule and `boot.rs`'s list); `install::tests::an_upgrade_removes_the_old_curl_files_and_keeps_roots_folder_for_them` | `6e5f456` | the curl file holds exactly the hosting way's lines; the files live in root's `/etc/wick-hosting` (0700), made by the unit and install; an upgrade removes the old ones |
| SEC-11 | fixed (the board must confirm the update) | `helper::tests::the_helpers_unit_lets_root_write_exactly_the_declared_folders` (now collects `--output`/`-o` of declared programs) | `28c77b1` | `/var/lib/wick-hosting` is made and writable in the helper's sandbox |
| NET-23 | fixed (refused with the reason) | `nm_dnsmasq_curl::tests::an_ipv6_record_is_refused_while_the_guard_opens_no_door_on_the_router` | `60a92e6` | while wick's guard runs with no door opened on the router, the IPv6 record (the router's own address) is refused, saying why |
| SEC-12 | fixed | `install::tests::every_program_install_runs_is_named_by_its_full_path`; `a_program_install_starts_gets_a_clean_environment` | `b13ea01` | every program by full path; `env_clear`, `PATH` of system folders, `LC_ALL=C` |
| SEC-13 | fixed | `install::tests::a_link_planted_beside_the_target_is_never_written_through` | `b13ea01` | beside file removed if present, made `create_new` + `O_NOFOLLOW`, mode and owner set through the handle |
| SEC-14 | fixed | `install::tests::a_changed_file_is_kept_as_a_copy_and_the_plan_says_it_differs` | `259d644` | a shipped file found with other text is kept as `<file>.wick-old` (0600) first; the plan says it differs |
| K-69 | fixed | `nm_dnsmasq_curl::tests::a_refusal_by_status_alone_is_not_sent_again` | `ec60341` | curl writes the HTTP status (`--write-out %output{…}%{http_code}`); a 4xx without a known word is stop, 408/429/5xx wait |
| SEC-17 | fixed | the gate's step 4 (strings naming `/Users/` or `/home/`: 0) | `3e929c8` | the board build adds `--remap-path-prefix` via `--config`; the gate fails above zero |
| SEC-10 | moved to the shield lane (merged there, `cdd89bc`) | | none | my draft was never committed (`scratchpad/board/security/sec10-uncommitted.patch`) |
| SEC-15, K-38, SEC-16 | not done: moved to other lanes | | none | not started |

How each was seen failing: SEC-9's helper test passed every hostile file before the arm (0 of
17 refused); SEC-11's unit test failed naming only `/var/lib/wick-hosting`; NET-23's found no
problem; SEC-12's named `groupadd`, and `/usr/bin/env` printed the test's whole environment;
SEC-13's link target held "NEW PROGRAM BYTES"; SEC-14's plan had no `.wick-old`; K-69's
constants did not exist (the test did not build).

## SEC-9: what curl takes from outside its command line

- **The file.** curl(1), `--config`: an option with or without dashes, short (`-o`),
  separated by space, `:` or `=`, quoted or not, `\n` and other escapes inside quotes, `#`
  comments only as the first non-blank. So the check reads no line for its meaning: each
  must be one of the way's lines exactly (header, `url = "https://…"`, at most one
  `user = "…:…"`, `user-agent = "wick-router-hosting/1"`); values are plain visible
  characters without `"`, `\`, `{}`, `[]`; no control character but `\n` (no `\r`, tab, NUL).
- **The environment.** The helper starts curl through `wick_router::linux` with
  `env_clear()`, `PATH=/usr/sbin:/usr/bin:/sbin:/bin`, `LC_ALL=C`: no `HOME`, `CURL_HOME`,
  `XDG_CONFIG_HOME`, `http(s)_proxy`/`ALL_PROXY`/`NO_PROXY`, `SSL_CERT_FILE`/`CURL_CA_BUNDLE`,
  `SSLKEYLOGFILE` reach it. `--disable` is the first word, so no `.curlrc` is read even by
  the `getpwuid` home. No `--netrc`. The CA bundle is curl's compiled-in system one.
- **The folder.** `/etc/wick` is the user wick's (0700), so wickd could rename
  `/etc/wick/hosting` and put its own folder there. `/etc/wick-hosting` is root's.

## Decisions to propose

- **P-1.** Root reads its curl files only from `/etc/wick-hosting` (root's, 0700; install
  makes it, the helper's unit makes it 0755 when install did not). An upgrade with
  `wickd install --apply` removes `/etc/wick/hosting/ddns.curl` and `ddns6.curl` (through
  `no_links`); the empty folder stays. The next apply of Hosting finds no curl file, so it
  writes it anew and sends one update. That one update ignores an earlier "stop" answer (the
  file it compares with is gone): one more request at worst.
- **P-2.** Install keeps any shipped file whose text differs as `<file>.wick-old` (it cannot
  tell an owner's edit from an older wick's text). Every upgrade that changes a unit leaves
  one; a newer copy replaces an older one.
- **P-3.** The IPv6 record stays "the router's own address" until P-2 of b3-links lets a
  schedule bind a file by shape; then `myipv6=<device address>` can name a home device.

## Needs from others

- **firewall.rs / gatekeeper (owner of `gatekeeper/nftables.rs`):** the comment prefix
  `"a door you opened"` is now read by hosting (`ROUTER_DOOR` in `nm_dnsmasq_curl.rs`). Name
  it once in `crate::firewall` (`pub const ROUTER_DOOR_COMMENT`) and use it in both.
- **Schedules:** K-69 adds two words to the hosting curl command, so a schedule approved for
  the update before this change no longer matches and must be approved again.

## Seen for the architect

- `install.rs` is 1,100 lines with its tests; the plan, the hands and `look()` could be three
  files. Not reshaped here.
- DOC-22 (a way back for the Raspberry Pi page): a small safe switch inside `install.rs` would
  be `wickd install --without-first-guard`: `systemctl disable wick-first-guard.service`, and
  the drop-in removed (it `Wants=` the guard) plus `daemon-reload`, never `stop` (stopping it
  would not unload a ruleset already applied over it, and starting nothing is the safe
  direction). Not built: it needs a flag in `cli.rs`, which is not mine.

## What the owner must try on Linux (nothing of install was run with `--apply` here)

```sh
# a fresh Raspberry Pi OS or Ubuntu 24.04 board, the binary in the home folder
sudo ./wickd install                       # plan only: full paths (/usr/sbin/groupadd ...)
sudo env PATH=/tmp/evil:$PATH ./wickd install --apply   # with /tmp/evil/chown a script that touches /tmp/pwned
test -e /tmp/pwned && echo BAD || echo good
ls -ld /etc/wick-hosting                   # drwx------ root root
sudo ln -s /etc/hostname /usr/local/bin/wickd.wick-install
sudo cp ./wickd ./wickd2 && sudo ./wickd2 install --apply   # writes the program again
cat /etc/hostname; ls -l /usr/local/bin/wickd   # hostname unchanged; wickd a plain file
echo '# mine' | sudo tee -a /etc/systemd/system/wickd.service
sudo ./wickd install                       # says the file differs and names wickd.service.wick-old
sudo ./wickd install --apply && ls -l /etc/systemd/system/wickd.service.wick-old
# SEC-9 and SEC-11, with a DuckDNS or deSEC name set on the Hosting page and applied:
sudo ls -l /etc/wick-hosting /var/lib/wick-hosting   # ddns.curl 0600; answer and status written
journalctl -u wick-helper | grep -i curl              # no "Failure writing output" (exit 23)
```

## Glossary rows added

None.

## The gate

`scripts/check.sh` exit 0 at `48f3e08` (after merging `dev/firmware` `cdd89bc`): fmt, clippy
`-D warnings`, 2,045 tests passed, 0 failed, 1 ignored; board binary 8,321,280 bytes (budget
12,000,000), 0 strings naming a home folder. Supply chain: NOT CHECKED (cargo-deny and
cargo-audit are not installed here).

Board binary: 8,314,544 bytes before SEC-17 (this branch at `ec60341`, 291 strings naming a
home folder), 8,310,704 bytes after it (0 such strings); 8,321,280 bytes after the last merge
(the other lanes' work).
