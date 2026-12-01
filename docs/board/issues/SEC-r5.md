# SEC: security department, round 5 (commit 16ff8a0)

**Verdict.** Round 4's tickets are mended, and mended well. The quadratic blocklist look now takes
67 ms for 160,000 hostile names (it took 15 s). An agent's new name, allowed name, own list and
SSH key all wait for the owner. A link in a DD-WRT backup comes out as plain text. An agent's
import flood leaves the owner's plan alone. Twenty MCP `check` calls run one check. A token is
hashed once, and memory stays flat after that. A guesser who spends the shared login bucket no
longer keeps the owner out. Logging in over TLS is sound: TLS 1.3 only, `__Host-`/`__Secure-`
cookies, HSTS, an `http://` Origin refused. Only one piece of round 4 is left: an agent may
still turn a catalogue list off at low impact (SEC-10, the rest of SEC-1).

The new code is where the trouble is. Root's `curl` reads its own options from a file in a
folder wickd owns, and nothing checks that file. A compromised wickd can therefore make root
write any file the helper's sandbox allows (the apt and systemd folders among them), or send
any root file out (SEC-9, High, the same class as WB3-05). The helper's sandbox has no write
room for the public name's answer file, so on the board the DDNS update should fail (SEC-11).
`wickd install` runs as root, but:
- it finds `groupadd`, `useradd`, `install`, `chown`, `chmod` and `systemctl` through whatever
  `PATH` it inherits;
- it follows a link planted beside the file it writes;
- on a second run it overwrites a file the owner changed, and the plan does not say so
  (SEC-12 to SEC-14).

**Score: 7.6 / 10.** One High is open, though it needs wickd already compromised. Two Mediums
are open, one of them a feature the helper's sandbox should break on the board. The installer
does not yet keep the project's own rules for running things as root (a clean environment,
fixed paths, no links).

## What I covered

| What | Count |
|---|---|
| Tickets checked again (SEC-1 to SEC-8, K-1, BB-H1, BB-2) | 11 |
| Server runs (simulated, 127.0.0.1:8412 and [::1]:8412; observe off, apply mode; plain, then TLS; never `--dev`) | 6 starts (one refused its settings), each stopped by PID |
| HTTP requests sent (pages, forms, uploads, MCP, API) | about 230 |
| MCP calls (read, plan and apply tokens) | 78 journaled |
| Plans read (pages and MCP) | 31 |
| Logins and wrong passwords (BB-2 at `login_tries` 100) | 22 wrong from [::1], 4 right |
| `wickd install` runs (no `--apply`, no sudo) | 4: plain, `--first-guard-anyway`, `--bogus`, `extra` |
| Source files read in full or in their changed parts | 22 (install.rs whole, new_end.rs whole, structure.rs rule 9, guard.rs login/token/cookie/headers, helper_content.rs, helper.rs, wick-helper.service, hosting/nm_dnsmasq_curl.rs, blocklist mod/dnsmasq_hosts/build, auto_check.rs, linux.rs, apt.rs, admin_access, secrets.rs, cli.rs, b1-door, b3-links, b3-install) |
| Probes built in my scratch folder (`CARGO_TARGET_DIR` there) | 3: the SEC-2 summary timer, a copy of install's write, the round-4 `helper_content` tests run in scratch (12 passed) |
| Release binary checked | SHA-256 `1c01770c…e8c02b` matches UNDER-TEST-3; strings scanned |

## Check again

| id | verdict | evidence, in one line |
|---|---|---|
| SEC-1 | fixed in part | An apply-token `propose` of `block` (adds `accounts.google.com`), of `block` emptied, of `allow` and of `own_lists` is now `high` and `apply` answers "waits for the owner". **Left:** turning a catalogue list off is still a low step (`list_phishing_army: off` plans "Answer 1 blocked names…" at `impact: low`; the router's own test at `dnsmasq_hosts.rs:1205` keeps list toggles `Impact::Low`). Filed as **SEC-10**. |
| SEC-2 | fixed | My probe against `build::summary` (release): 20,000 names under `tailscale.com` 8 ms; 80,000 34 ms; 160,000 **67 ms** (was 15.0 s); 200,000 82 ms. Kept names shown: 20, count 200,000 (`build.rs:293` is a `BTreeSet`). |
| SEC-3 | fixed | MCP `import_dd_wrt` with `sshd_authorized_keys=… evil@x` → `admin-access: plan …, 0 step(s), high impact`; `apply` → "is high impact, so it did not run"; `grep -c evil@x settings/admin-access.json` = 0. |
| SEC-4 | fixed | The same hostile `nvrambak.bin` uploaded: "While reading" shows `[Your_import_is_unfinished…](https://evil.example/login): its value is not text` as text; `<a href="https://evil` count 0. |
| SEC-5 | fixed | `helper_content.rs:233`: dnsmasq files only in `/etc/wick/dnsmasq`, `/etc/wick-dnsmasq` and `/var/lib/wick-dnsmasq`, matched by whole path parts, with no `..`. My two lines (`dhcp-leasefile=/var/lib/wick-helper/journal.log`, `addn-hosts=…/journal.key`) are refused in `a_dnsmasq_file_cannot_name_the_helpers_journal_or_wickds_settings`, which I ran in scratch: ok. |
| SEC-6 | fixed | hostapd is now an allow-list (`HOSTAPD_KEYS`, `helper_content.rs:332-388`). `ap_settings`, `extra_cred`, `ocsp_stapling_response`, `hs20_icon` and `eap_sim_db` are not on it, and `ctrl_interface` is pinned to `/run/hostapd`. Test `a_hostapd_file_names_no_file_and_keeps_its_socket_for_root`: ok. |
| SEC-7 | fixed | Owner plan `hostname=ownerplan` → `/plans/p-c9c6…` 200. A plan token then ran `import_dd_wrt` 10 times (50 plans), and the owner's plan was still 200. An apply agent's waiting high plan also survived the other agent's 10 imports (200). |
| SEC-8 | fixed | 20 MCP `check` calls with a read token took 0.58 s in all, and **1** auto check report went into the journal (round 4: about 340 ms and one run per call). Within the spacing the last report answers. |
| K-1 | fixed (the door's part) | Read token: `look devices`, `look usage` and `GET /api/jobs/devices` are refused with "That page shows who is at home … The owner has not let this token see it". Address pool and wireless show no lease or station list. The owner's checkbox and the token's row are the joins lane's (not in this build). |
| BB-H1 | fixed | 6 `tools/list` calls with one token: the first took 21.8 ms, the next five 0.51–0.61 ms. RSS was 30,480 kB before 30 more calls and 30,480 kB after. |
| BB-2 | fixed | (`login_tries` 100) 21 wrong passwords from [::1], then "Too many login attempts right now, from anywhere". The owner's right password from 127.0.0.1 got 303, and `/c/system` 200. Journal: the busy line, then "the owner logged in from 127.0.0.1". Left, by design (P-6): a stranger with many home IPv4 addresses (about 254 on a /24) can spend the clean bucket too, for about 13 minutes. In that time only a new device of the owner's is kept out; an address that logged in before is never held. |

## New tickets

| id | severity | kind | title |
|---|---|---|---|
| SEC-9 | High | bug | Root's `curl` reads its options from a file wickd controls, unchecked: a compromised wickd gets root writes and reads past every content check |
| SEC-10 | Medium | bug | (rest of SEC-1) An apply-scope agent can still turn off the phishing or malware list with no owner approval |
| SEC-11 | Medium | bug | The public name's update writes its answer into `/var/lib/wick-hosting`, which the helper's sandbox keeps read-only |
| SEC-12 | Low | bug | `wickd install` runs its root programs by bare name through the `PATH` and environment it was started with |
| SEC-13 | Low | bug | `wickd install` writes through a link planted beside the target, and gives the linked file the program's mode |
| SEC-14 | Low | gap | A second `wickd install --apply` overwrites a unit or guard file the owner changed, with no copy and no word that it differs |
| SEC-15 | Low | bug | A list "of your own" may name a site that resolves to the router itself or a home device |
| SEC-16 | Low | debt | Structure rule 9 counts only `machine.run(`: `std::process::Command` in server files is never measured, so install.rs's place on the list does nothing |
| SEC-17 | Low | bug | The release binary carries the builder's home folder and user name in 289 strings |

### SEC-9 · High · Root's `curl` reads its options from a file wickd controls, unchecked
- **Kind:** bug (the helper's own threat model: a compromised wickd must not get root; WB3-05 was High for the same class)
- **Where:** `packages/router/src/jobs/hosting/nm_dnsmasq_curl.rs:54-104` (curl run with `--config /etc/wick/hosting/ddns.curl` / `ddns6.curl`, declared `Change::high`), `:358` (the file written through the helper). `server/src/helper_content.rs:83-104`: `content_problem` has no arm for `/etc/wick/hosting/`, so any content passes. `server/src/install.rs:41,246`: `/etc/wick` is the user `wick`'s, mode 0700. `server/systemd/wick-helper.service`: `/etc/wick/hosting` is made by root inside it, and `ReadWritePaths=` includes `/etc/apt/apt.conf.d`, `/etc/systemd/system`, `/etc/ssh/sshd_config.d`.
- **Seen:** I ran the exact declared command line in my scratch folder against my own TLS wickd, with a curl file holding `url`, `output = "<scratch>/landed-elsewhere.txt"` and `insecure`: `curl --disable --config ddns.curl --proto =https --tlsv1.2 --ipv4 --fail-with-body --silent --show-error --max-time 15 --create-dirs --output <scratch>/answer/ddns-answer.txt`. It exited 0. The page landed in `landed-elsewhere.txt`, and the `--output` folder on the command line was never made. The file's `output`, `insecure` (and so `upload-file`, more `url` lines, `proxy`…) win over the declared words. A compromised wickd can get that file in two ways. It can ask the helper to write it (a declared path, no content check). Or it can do without the helper: `/etc/wick` is its own folder, so it can move `hosting` aside and put its own file there. Then it asks for the declared curl run. As root, curl writes an HTTPS answer of wickd's choosing to `/etc/apt/apt.conf.d/99x` (a `DPkg::Pre-Invoke` hook, so code runs as root at the next apt run, which bypasses `apt_problem`), to `/etc/systemd/system/` or to `sshd_config.d`. Or it uploads `/var/lib/wick-helper/journal.key` anywhere.
- **Expected:** `helper_content.rs`'s rule: root never runs, reads or writes something wick never writes. Every other file root programs read (dnsmasq, hostapd, sshd, apt, units) has a content check. SECURITY.md lists "a compromised wickd" in scope.
- **To see it:** 1. Write a curl file with `url = "https://127.0.0.1:<port>/login"`, `output = "<scratch>/x.txt"` and `insecure` (scratch/board/sec/r5/curldemo/ddns.curl). 2. Run the declared words above with `--config` pointing at it. 3. `x.txt` holds the answer; the declared `--output` is unused. 4. Read `content_problem`: `/etc/wick/hosting/ddns.curl` returns `None` for any text.
- **Smallest fix:** add a `curl_problem` arm for `/etc/wick/hosting/`: exactly the lines `config_text` writes (`url = "https://…"`, `user = "…"`, `user-agent = "wick-router-hosting/1"`, the header comment), refusing every other option. Keep the curl files in a root-owned folder outside `/etc/wick` (for example `/etc/wick-hosting`, 0700 root), so wickd cannot replace them by moving its own folder.
- **Checks when fixed:** a helper test where a curl file with `output =`, `upload-file =`, `insecure`, `proxy =` or a second `url` is refused and `config_text`'s output passes; and the declared `--config` path is not inside a folder the user `wick` owns.

### SEC-10 · Medium · (rest of SEC-1) An apply-scope agent can still turn off the phishing or malware list
- **Kind:** bug
- **Where:** `packages/router/src/jobs/blocklist/mod.rs` (the `list_*` fields are not `.advanced()`); `dnsmasq_hosts.rs:1205` asserts list toggles are `Impact::Low`
- **Seen:** owner turned Phishing Army on and kept it. Apply token: `propose {"job":"blocklist","changes":{"list_phishing_army":"off"}}`. The list's own step, "Answer 1 blocked names with nothing", has `impact: low`. On the simulated machine the plan as a whole is high only because it also writes the dnsmasq folders again, which a real board with the folders on does not need (the same simulated-machine effect hid round 4's first try).
- **Expected:** as SEC-1: a protection turned off by an agent waits for the owner. The board row already says what is missing: "a field kind in core that is drawn with the basic fields and rated advanced".
- **To see it:** SEC-1's steps 1–2, then the propose above; read the step's `impact`.
- **Smallest fix:** rate a list going from on to off as high when an agent asks (or the field kind the board names); keep "on" and same-shape refreshes low.
- **Checks when fixed:** a test where `list_phishing_army: off` from a board with it on is `Impact::High` and `use_downloaded` alone stays low.

### SEC-11 · Medium · The public name's update writes its answer where the helper's sandbox is read-only
- **Kind:** bug (needs the board to confirm)
- **Where:** `nm_dnsmasq_curl.rs:59-60,66-102`: curl `--create-dirs --output /var/lib/wick-hosting/ddns-answer.txt` (and `ddns6-answer.txt`), run by the root helper. `server/systemd/wick-helper.service`: `ProtectSystem=strict`, and neither `ReadWritePaths=` nor the `mkdir -p` line names `/var/lib/wick-hosting`. `server/src/helper.rs:194-218` (`writable_folders`) works the list out from declared file changes only, so an output path given as a program argument is never counted.
- **Seen (code):** the answer file is only declared as a read (`Allow::File { path: ANSWER }` under `reads`). Under `ProtectSystem=strict`, `/var` is read-only for the helper and its children, except the listed folders. So curl's `--create-dirs` and its write fail ("Failure writing output", curl exit 23). The update the owner approved does not happen, and the page reads no answer.
- **Expected:** the unit's own comment says it lists "every folder a way declares a file in". A file a declared program writes is such a file.
- **To see it:** `grep -c wick-hosting server/systemd/wick-helper.service` → 0; `grep -n "wick-hosting" packages/router/src/jobs/hosting/nm_dnsmasq_curl.rs` → the two answers. On the board: apply a DuckDNS name and read `journalctl -u wick-helper`.
- **Smallest fix:** declare the two answer files as changes (so `writable_folders` and the test pick the folder up), or move them under an already writable folder; have the unit test also collect `--output` arguments of declared programs.
- **Checks when fixed:** the helper unit test fails when any declared program's `--output` folder is missing from `ReadWritePaths=`.

### SEC-12 · Low · `wickd install` runs its root programs by bare name through the inherited `PATH`
- **Kind:** bug
- **Where:** `server/src/install.rs:287-311,385-400` (`groupadd`, `useradd`, `install`, `chown`, `chmod`, `systemctl` as bare names), `:633` (`systemctl is-enabled`/`is-active` in `look()`, which runs before the root check and also without `--apply`), `:641` (`Command::new(program)` with the environment untouched). Compare `packages/router/src/linux.rs:11,94,247`: wick's own rule is `env_clear()` and `PATH=/usr/sbin:/usr/bin:/sbin:/bin`.
- **Seen (code):** only `nft` has a full path (`/usr/sbin/nft`). Run as root from a shell whose `PATH` holds a folder another user can write (`su` without `-`, a root shell with `.` or an empty `PATH` part, a container's odd `PATH`), install starts that user's `chown` or `systemctl` as root. `sudo` with `secure_path`, the Debian and Raspberry Pi OS default, prevents it; nothing in install does.
- **Expected:** the project's own "a clean environment" rule for every program wick runs; a root installer should not trust its caller's environment.
- **To see it:** read the lines above; `grep -n 'Command::new' server/src/install.rs` shows no `env_clear`.
- **Smallest fix:** give every program its full path (as `NFT` is) and run them with `env_clear().env("PATH", SYSTEM_FOLDERS).env("LC_ALL","C")`, as `linux.rs` does.
- **Checks when fixed:** a test that every `Action::Run` program starts with `/`, and that `RealHands` clears the environment.

### SEC-13 · Low · `wickd install` writes through a link planted beside the target
- **Kind:** bug
- **Where:** `server/src/install.rs:651-665` (`RealHands::write`): `OpenOptions::new().write(true).create(true).truncate(true)` on `<path>.wick-install` with no `O_NOFOLLOW`/`create_new`; then `set_permissions` and `chown` also follow the link; then `rename` puts the link itself at the target. The project has `no_links::write_without_links` for this, and install does not use it.
- **Seen:** I copied the body of `write` into a scratch program (scratch/board/sec/r5/linkdemo). I planted `bin/wickd.wick-install` as a link to `other/private.txt` (mode 0644). After `write(bin/wickd, …, 0755)`, `other/private.txt` held "NEW PROGRAM BYTES" with mode **0755**, and `bin/wickd` was now a **link** to it. As root, a user who can write in `/usr/local/bin` (or any target folder) can have install overwrite and re-own any file, and leave `/usr/local/bin/wickd` pointing at a file that user controls.
- **Expected:** brief: "Is each write safe against a link planted beside the target?" The rest of wick writes through `no_links`.
- **To see it:** the scratch demo's three commands (`ln -s other/private.txt bin/wickd.wick-install`; `./demo bin/wickd <uid> <gid>`; `ls -l other/private.txt bin/`).
- **Smallest fix:** open the beside file with `create_new(true)` plus `O_NOFOLLOW` (remove a stale one first with `symlink_metadata` checked), set mode and owner through the open handle (`fchmod`/`fchown`), then rename; or call `no_links::write_without_links`.
- **Checks when fixed:** a test where a link at `<path>.wick-install` makes the write fail and leaves the link's target untouched.

### SEC-14 · Low · A second install run overwrites an owner-changed unit or guard file silently
- **Kind:** gap
- **Where:** `server/src/install.rs:327-334` (`file_step`: any difference means "to do write"), `:461-489` (`show` says `write <path> (mode 0644, root's)` with no word that the file there differs), `:376-380` (a changed unit's service is restarted).
- **Seen (code and tests):** `a_changed_unit_is_written_and_only_its_service_starts_again` writes over a `wickd.service` whose text is "older". Install cannot tell a file from an older wick apart from one the owner hardened by hand (a tighter `first-guard.nft`, a unit edited in place). Both are replaced with no copy kept. The plan the owner reads before `--apply` says only "to do write".
- **Expected:** brief: "What does a second run do to a file somebody changed?" A root installer that replaces a security file should at least say so, and keep the old one.
- **To see it:** run the test above; read `show` for that plan.
- **Smallest fix:** when a found file differs from every text wick ever shipped, keep it as `<path>.wick-old` and say "differs from what wick shipped: kept as …" in the plan.
- **Checks when fixed:** a test where a hand-changed unit's plan names the difference and the run keeps a copy.

### SEC-15 · Low · A list "of your own" may name a site that resolves to the router or a home device
- **Kind:** bug
- **Where:** `packages/router/src/jobs/blocklist/mod.rs:304-336` (`OwnList::parse`): a name of 2 or more labels, not under `INSIDE_NAMES` (`:177`). The field's help promises "Only addresses on the internet, by name".
- **Seen:** apply-token proposals of `https://127.0.0.1.nip.io/admin` and `https://192-168-1-1.sslip.io/cgi-bin/x?a=b` were `ready: true` (no problem). `https://router.home.arpa/x`, `https://10.0.0.1/x` and `https://a.b@evil.example/x` were refused. Public names that answer with a loopback or home address are common (nip.io, sslip.io, the owner's own DDNS name). After the owner's approval, root's curl would send a GET to port 443 on the router or a home device, with a path the list's author chose (no redirects: `FETCH` has no `--location`).
- **Expected:** the help's promise; the hosting and gatekeeper fetches have the same shape.
- **To see it:** the propose above with an apply token; read `ready` and `problems`.
- **Smallest fix:** pin the fetch to public addresses: resolve the name in the plan's look and add `--resolve host:443:<address>` only when every answer is a public address, else refuse. Or say plainly in the help that the name is not checked.
- **Checks when fixed:** a test where a list whose name resolves to 127.0.0.1 or an RFC 1918 address is refused with a reason.

### SEC-16 · Low · Structure rule 9 never sees `std::process::Command`
- **Kind:** debt
- **Where:** `server/src/structure.rs:1306-1336`: `RUN_WORDS` are `machine.run(`, `machine().run(`, `board.run(` only; `MAY_RUN_COMMANDS` lists `install.rs`.
- **Seen:** `grep -rn 'Command::new' server/src` finds `install.rs:633,641` (`systemctl`, every root program), `secrets.rs:220` (`stty`, by bare name) and `load.rs:317` (`ps`). None of them matches a `RUN_WORDS` entry, so rule 9 counts 0 for each. install.rs's place on the list changes nothing, and a new `std::process::Command` in any server file would pass the gate.
- **Expected:** rule 9's sentence, "only the applier runs commands (and the root helper…)". The brief asks whether install.rs is rightly on the list and what is missing from it.
- **To see it:** the grep above; read `driven_from_outside`.
- **Smallest fix:** add `process::Command` and `Command::new(` to `RUN_WORDS`, and list `secrets.rs` (stty) and `load.rs` (a test tool) with their reasons.
- **Checks when fixed:** the structure test names `secrets.rs` and `load.rs` until they are listed, and install.rs's listing is needed.

### SEC-17 · Low · The release binary carries the builder's home folder and user name
- **Kind:** bug (privacy)
- **Where:** the release profile (`Cargo.toml:114`) and `.cargo/config.toml`: no `--remap-path-prefix` and no `trim-paths`
- **Seen:** `strings -a bin-release-5/wickd | grep -c /Users/` → **289**, all of the form `/Users/<builder>/.cargo/registry/src/…` and `/Users/<builder>/.rustup/toolchains/…` (panic locations of dependencies and std). The board build is made the same way, so a published firmware names whoever built it.
- **Expected:** a firmware meant to be published and flashed by others should not carry the builder's account name and folder layout.
- **To see it:** the command above on any release build.
- **Smallest fix:** `rustflags = ["--remap-path-prefix", "<home>=~"]` in the build script, or Cargo's `trim-paths` when it is stable; check it in `scripts/check.sh` on the board build.
- **Checks when fixed:** `strings` of the board binary holds no `/Users/` or `/home/`.

## Known (not filed again)

- known: K-38 (the auto check's turn is not given back after a panic). Still so at `16ff8a0`: `auto_check.rs:123-151` sets `running` in `begin` and clears it only in `finish`, with no guard around `monitoring::report`. The release profile keeps `panic = "unwind"` (`Cargo.toml:99-100`), so a panic there ends that request but leaves `running` true. From then on, every check (the button, MCP `check`, the monitor) answers `None` until wickd restarts. Not reachable from outside in my tests.
- known: research M5 (a read agent fills the journal). New: 20 `check` calls still add about 3.4 KB of call lines, though now only one run.
- known: BB-M1 (fields of a way not in use). SEC-3's side is fixed.

## Checked and fine (no ticket)

- **New end page** (`/tunnel/new-end`): anonymous GET → 303 to login with `next=/tunnel/new-end`; anonymous POST 401; an apply token gets 303/401 (tokens never reach pages); no CSRF 403; foreign Origin 403. Four simultaneous "Show it once" posts for one waiting config showed it **once**; the other three said "No new end's config is waiting", and the journal has one "shown" line. `Cache-Control: no-store`, and the title and config are escaped.
- **TLS** (`"tls": "on"`): TLS 1.1 refused ("no protocols available"); TLS 1.3 `TLS_AES_256_GCM_SHA384`; P-256 key; `key.pem` and `certificate.pem` 0600; plain HTTP on the same port gets no answer; `__Secure-wick_login`, `__Host-wick_session; Secure`; HSTS one year; a login with `Origin: http://…` over TLS 403.
- **Login:** a fresh session id on login, and the login-form cookie cleared. Re-authentication before the new-end page counts like a login (`guard.rs:937-946`).
- **The `/etc/apt/` check** (`helper_content.rs:271-279`): only `APT::Periodic::<letters, digits, ->` with 1–6 digits, plus `//` comments. `#include`, `#clear`, hooks and several statements on one line (`"1"; DPkg::Pre-Invoke …`) all fail `is_periodic`. The test passed in scratch. (SEC-9 is how apt can still be reached.)
- **The helper's new writable folder** `/etc/apt/apt.conf.d`: only `20auto-upgrades` is declared, rated high.
- **`ddns6.curl` 0600 and curl's new words:** the token is checked (8–128 of `A-Za-z0-9-._~`), the user name and update address are typed with no quote, space or newline, and the file is written owner-only. Injection from the owner's or an agent's input is not possible. Only a compromised wickd can do it (SEC-9).
- **`wickd install` on this Mac:** plain, `--first-guard-anyway`: "works only on a Linux machine that runs systemd … nothing was changed", exit 1; `--bogus` and `extra`: "I do not know …", exit 1. It never asks for or prints a secret; it only checks that `wickd.json` exists, never reads it.
- **The door lane's `guard.rs`:** token proof is a keyed BLAKE2b with a random key, made at start and never written; compared in constant time; dropped on revoke (`guard.rs:751-795`). Clean and failing login buckets are separate; paused addresses are never forgotten.

## The list to 9.5

1. **SEC-9** (the curl file: a content check, and a root-owned folder).
2. **SEC-10** (list off by an agent waits for the owner).
3. **SEC-11** (the hosting answer folder in the sandbox, and the unit test that would have caught it).
4. **SEC-12 and SEC-13** together (install: full paths, clean environment, no links). They are Low, but they are the only root code a person runs by hand.
5. **K-38** (give the auto check's turn back on a panic).

SEC-14 to SEC-17 are Low and matters of hygiene; with the five above done the area is 9.5.

**What no ticket covers yet:** the people checkbox and the token row for K-1 (joins lane); a
review of every file root programs read from wick-owned folders (`/etc/wick/dnsmasq/*` is read
by root's dnsmasq; wickd owns the parent folder and can swap it, though dnsmasq only parses
hosts lines there); supply chain (`cargo deny`, `cargo audit` not installed).

**Could not test:** `wickd install --apply` (forbidden here; Linux only); SEC-11 and SEC-9 end
to end (they need the helper running under systemd on Linux); whether `/usr/local/bin` is
writable by a non-root group on Raspberry Pi OS (SEC-13's reach); a login brute force from
hundreds of addresses (one Mac has two loopback addresses).

**Only the board can show:** the DDNS update failing under `ProtectSystem=strict` (SEC-11); root
curl honouring a planted config inside the helper's sandbox (SEC-9); the real dnsmasq and
hostapd refusing what the helper now refuses (SEC-5, SEC-6).
