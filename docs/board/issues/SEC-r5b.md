# SEC: security department, the short look after round 5 (commit ac55108)

**Verdict.** The fixes hold. Root's curl file now has to match the hosting way's own lines
exactly. Thirty hostile spellings fail that check: `output`, `-o`, `o=`, `insecure`, a CR,
a tab, U+2028, NEL, a BOM, an escaped quote, a second `url`, `config`, `K`, a URL pattern. A
config that passes it makes real curl request only that one HTTPS address. The file now lives
in `/etc/wick-hosting`, which belongs to root, so wickd's user cannot swap it out.

An agent can no longer drop a list that is in use without the owner. That holds for the
ticket's route and for the two-step route: the second step is high in my own scenario test.
A list of your own is now fetched from a pinned address (`--resolve`).

The installer now:
- runs every program by its full path, in a cleared environment;
- refuses a link planted beside the file it writes, which I checked with my own copy of the
  new write;
- keeps a copy of a file someone changed.

K-76 holds too. The helper cannot write to either place that turns the guard on. The
`nft delete` and `rm -r` steps are safe against a planted link.

Two things are left:
- SEC-17 is fixed only for the board build. The program I was given still names the
  builder's home folder.
- One new Low: install writes over a unit the owner masked, and says nothing about it
  (SEC-18).

**Score: 9.3 / 10.** No High or Medium is open. What keeps it under 9.5: SEC-18, a Low a
user can meet, and SEC-16, which is still open in another lane.

## What I covered

| What | Count |
|---|---|
| Tickets checked again | 15 (SEC-9 to SEC-15, SEC-17, K-1, K-27, K-38, K-69, K-76, NET-23, BB-L4) |
| Server runs (release build, SHA-256 `3af51011…4eb61b`, simulated machine, apply mode, 127.0.0.1:8412, never `--dev`) | 3 starts, each stopped by its PID |
| HTTP requests (pages, the login, raw-socket refusals, large bodies, reflected input, redirects) | about 90 |
| MCP calls (read, apply and people tokens), journaled | 34 |
| Source files read in full or in their changed parts | 19 (curl.rs, helper_content.rs, helper.rs, the helper's unit and the four other units, the NetworkManager drop-in, install.rs, install/uninstall.rs, boot.rs, no_links.rs, declare.rs, the hosting way, provider.rs, the blocklist's mod.rs and dnsmasq_hosts.rs, auto_check.rs, steady.rs, guard.rs (the body limits), account.rs, cli.rs, schedule.rs, schedules/systemd_timers.rs) |
| Probes built in my scratch folder | 4: a copy of `ddns_file_problem` against 30 curl files; real curl 8.7.1 run on a file that passes the check; a copy of install's new `write` with a link planted beside the target and at it; my own scenario test of the blocklist in a scratch copy of the checkout (`CARGO_TARGET_DIR` in scratch) |
| `wickd install` / `uninstall` without `--apply` | 9 runs: each refused here, or said "not both", or named the unknown word; exit 1 |

## Check again

| id | verdict | evidence, in one line |
|---|---|---|
| SEC-9 | fixed | I ran my copy of `ddns_file_problem` on 30 files. It refused every option line and every spelling of one: `output = …`, `output: …`, `-o`, `--output`, `o=`, `insecure`, `-k`, `config`, `K`, a CR, a tab, NEL, U+2028 after a `url`, a BOM before the header, an escaped quote, a value with a space, `[1-9]`, two `url`s. It passed only the way's own lines. Real curl reads such a file as one HTTPS request, with nothing written outside `--output`. `/etc/wick-hosting` is outside `/etc/wick`, made 0700 by root (install) or 0755 (the unit), and the file is 0600. `--disable` comes first and the environment is cleared. |
| SEC-10 | fixed | Apply token on the simulated machine: `list_phishing_army: off` with nothing built gives "only saves the settings" (low), as it should. My scenario test, with a list in use: turning it off alone is **High** ("Stop blocking the exact names" plus `exact-fewer`). The two-step route: step 1, a low download and removal, then the refresh, which is **High**. Turning the last list off after step 1 is also **High**. Tuning that would shrink a list (`most_blocked_names` 1000, `largest_download_kib` 64) is High for an agent. A schedule line approved with `exact` cannot run `exact-fewer` (`schedule::fits`). |
| SEC-11 | fixed (code; the board must show the update) | `/var/lib/wick-hosting` is in the unit's `mkdir -p` and in `ReadWritePaths=`, and `writable_folders` now collects `--output`/`-o`. The `%output{…}` status file is in the same folder. |
| SEC-12 | fixed | Every program is named by its full path. `clean_command` clears the environment and sets `PATH` to the system folders and `LC_ALL=C`; it is also used by `look()`'s `systemctl is-enabled`/`is-active` and `nft -j list ruleset`. The only other `Command::new` calls in the server are `stty` (secrets.rs, run as the person typing) and `ps` (load.rs). |
| SEC-13 | fixed | My copy of the new `RealHands::write`, with a link planted at `wickd.wick-install` and another test with a link at `wickd` itself: the link's target was unchanged ("private", 0644), and `bin/wickd` became a plain 0755 file. If a link is re-planted between the remove and the open, `create_new` fails, so the run stops safely. |
| SEC-14 | fixed | `file_step` keeps a changed file as `<path>.wick-old` (0600, root's), and the plan says "differs from what this wick ships". Neither systemd nor dnsmasq reads a `.wick-old` file (it is not a unit or a `.conf`). Install cannot run here, so this is from the code. The mask case is a gap of its own: SEC-18. |
| SEC-15 | fixed | The owner kept `https://lists.example.org/x.txt`. The agent's next plan fetched it with `--resolve lists.example.org:443:192.0.2.10`. `pinned` refuses loopback, private, shared (100.64/10), link-local, multicast, the router's own addresses, and every address on an inside bridge (global IPv6 included); outside `2000::/3` it refuses IPv6 entirely, so `::ffff:127.0.0.1` and `64:ff9b::/96` are refused. The host must be a lower-case name, so the pin always matches the URL. **Still open:** a public address that a NAT in front of the router forwards home, or the modem's own address. The reserved ranges 192.0.2/24, 198.51.100/24, 203.0.113/24 and 198.18/15 count as "on the internet" (the simulated answer 192.0.2.10 passed). The hosting and gatekeeper fetches name fixed providers, so they need no pin. |
| SEC-17 | fixed in part | The board build is fixed: the gate builds with `--remap-path-prefix` and fails on any string naming a home folder (README's build line has it too). **The program I was given (a macOS release build) still carries 289 strings under `/Users/<builder>/`** (251 in the cargo registry, 38 in rustup). `docs/writing-a-job.md` step 4 gives the board build command without the remap. Any build that is not the gate's still names its builder. The one `/home/` string is a simulated passwd fixture line, not a leak. |
| K-1 | fixed | A token made with `--people` reads `look devices`, `/api/jobs/devices` and `/api/jobs/usage` (200), and each read is journaled "allowed: personal data…". A read token gets 403 and a refusal line. The grant is by name, a second token by the same name is refused ("There is already a token called…"), a revoke takes the grant away, and no backup or job writes `people_tokens`. |
| K-27 | fixed | Anonymous, 1.1 MB, `Content-Length` sent first, nothing more: **401 at once, before any body**, then the connection closed. Smuggled `GET /login` bodies get no second answer (anonymous, forged cookie, `/c/system`). Apply token, 1 MB to `/import/dd-wrt`: 401. To `/import/dd-wrt/`: 413. Chunked, 1 MB to `/mcp`: 413. Only `Visitor::Owner` gets `IMPORT_MOST`. |
| K-38 | fixed | `Turn` gives the turn back in `Drop` (`auto_check.rs:128-139`), so a panic in `make` still clears `running`. The profile keeps `panic = "unwind"`, so the guard runs. |
| K-69 | fixed (security: fine) | The status comes from root's own file in root's folder, parsed as a `u16`. A provider can only make wick stop or wait its own updates. The answer is shown through `plan::shown`. |
| NET-23 | fixed (security: fine) | Hosting reads the running ruleset (a fact about the machine). It refuses the AAAA record only when the guard runs and no "a door you opened" rule exists. If the rules cannot be read it allows the record: the record is only a name for an address. |
| K-76 | fixed | (1) No path the helper may write reaches `sysinit.target.wants/wick-first-guard.service` or `NetworkManager.service.d/wick-first-guard.conf`. Each declared pattern under `/etc/systemd/system` (`wick-schedule-*.timer`/`.service`, `wick-dnsmasq@.service`) has a fixed prefix, and its `*` is one name of `[A-Za-z0-9._-@]`, with no `/` and no `..`. `systemctl enable` is allowed only for `wick-schedule-*.timer` and `wick-dnsmasq@*.service`, which make links in their own names only. Units may hold no `Alias=` or `Also=`. No shipped unit `Wants=` or `Requires=` the guard apart from the drop-in. (2) `nft delete table inet wick_gatekeeper` names a table, not a path, and runs only when root's `nft -j` read showed a shipped guard's comments. `rm -r --one-file-system --preserve-root=all --` runs on four fixed folders whose parents (`/etc`, `/var/lib`) only root can change, after the typed word. GNU rm removes a planted link and does not follow it. Shipped files go through `remove_without_links`. |
| BB-L4 | fixed | A `<script>` in the path of `/`, `/c/`, `/plans/`, `/old/`, `/guide/`, `/skins/` and `/api/jobs/` comes back escaped or not echoed, for an anonymous visitor, the owner and a token (24 requests, 0 raw). `next=` of `//evil.example`, `https://evil.example/`, `/\evil.example` or `/%2F%2Fevil.example` goes to `/`. |

## New tickets

| id | severity | kind | title |
|---|---|---|---|
| SEC-18 | Low | gap | Install writes over a unit the owner masked (a link) without a word or a kept copy; an upgrade can then start a first guard the owner had masked, over the owner's kept rules |

### SEC-18 · Low · Install writes over a unit the owner masked, silently
- **Kind:** gap (the rest of SEC-14: "a second run over a file somebody changed")
- **Where:** `server/src/install.rs`. `found_at` (`:791-800`) counts a link as missing. `file_step` (`:445-460`) then plans a plain "write" with no "differs" and no `.wick-old`. `RealHands::write` renames over the link. `systemctl_steps` (`:494-523`): `is-enabled` says `masked`, not `enabled`, so the unit counts as not enabled and not active, and it is enabled and started. `first-guard.nft:5` is `delete table inet wick_gatekeeper`.
- **Seen (code; install cannot run here):** say the owner ran `systemctl mask wick-first-guard.service` (a link to `/dev/null`, the usual way to stop a unit for good), and the drop-in is still there. Then `wickd install --apply` (an upgrade) plans `write /etc/systemd/system/wick-first-guard.service`, `enable` and `start wick-first-guard.service`. The plan does not say a mask is being undone. Starting the guard loads `first-guard.nft`, which deletes and rebuilds `inet wick_gatekeeper`. That replaces, now, the gatekeeper rules the owner applied and kept. If those rules let SSH in from the uplink, that SSH session ends. The same holds for any unit the owner replaced with a link (`systemctl link`, a mask of `wickd.service`).
- **Expected:** SEC-14's check ("a hand-changed unit's plan names the difference"). Also round 5's promise that an upgrade never cuts off SSH, and `a_running_first_guard_is_never_loaded_again_over_kept_rules`, which covers only a guard that is active.
- **To see it:** on a Linux test machine, after an install with kept gatekeeper rules: `sudo systemctl mask wick-first-guard.service`, then `sudo wickd install` and read the plan. It says "write … wick-first-guard.service" and "start wick-first-guard.service", with no word about the mask. Do not `--apply` over SSH from the uplink.
- **Smallest fix:** in `look()`, record a link found at a shipped path (and `is-enabled` = `masked`). In the plan, say "masked by you: left as it is" and hold that unit (no write, enable or start) unless `--first-guard-on` names it. For any other link, say it differs and keep the link's target text as `.wick-old`.
- **Checks when fixed:** a plan test where the guard unit's path is a link (masked) leaves it unwritten, unstarted and named in the notes; and a test where a linked `wickd.service` is said to differ.

## Known (not filed again)

- known: SEC-16 (structure rule 9 counts only `machine.run(`). It was moved to another lane and is still open at ac55108: `RUN_WORDS` is unchanged (`structure.rs:1305`), and `secrets.rs:220` (`stty`) and `load.rs:317` (`ps`) are still unmeasured.
- known: the K-76 note that the helper's sandbox allows all of `/etc/systemd/system` (`ReadWritePaths=`), so only the declarations stand between a helper bug and the guard's two places. Nothing reaches them today (K-76 above). It is hardening, not a ticket.

## Could not check

- SEC-9 and SEC-11 end to end: root's curl under `ProtectSystem=strict` writing to `/var/lib/wick-hosting`, and a planted file refused by the helper on Linux. That needs the board or a Linux machine with systemd.
- SEC-10 on the simulated machine itself: it downloads nothing, so no list is ever "in use" there. I checked it with my own scenario test in a scratch copy, with downloads put on a memory board.
- SEC-15 with a name that really resolves to 127.0.0.1: the simulated `resolvectl` answers 192.0.2.10 for every name. I checked it from the code.
- SEC-12, SEC-13, SEC-14, SEC-18 and K-76 under a real `wickd install --apply` / `uninstall --apply --erase`: Linux only, and forbidden here.

## The list to 9.5

1. **SEC-18** (a masked or linked unit is named and held, not written over).
2. **SEC-16** (rule 9 sees `std::process::Command`; already on another lane).
3. **SEC-17's rest:** say plainly that only the gate's build is clean (or put the remap in
   `.cargo/config.toml` for every target, with `trim-paths` when it is stable), and add the
   remap to `docs/writing-a-job.md` step 4.

**What no ticket covers yet:** supply chain (`cargo deny` and `cargo audit` are still not
installed); a review of the reserved IPv4 ranges `on_the_internet` lets through (192.0.2/24,
198.18/15 and the like) for every fetch wick makes, if the owner wants one rule for all of
them.
