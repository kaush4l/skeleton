# SEC: security department, round 4 (commit 2ee50c7)

**Verdict.** The new surfaces hold up well against an outsider: every new route (`/import/dd-wrt`,
`/admin/auto-check`, `/concepts`, `/graphs`, `/skins/*`) answers only the logged-in owner, every
form checks its CSRF token and the Origin, cookies are `HttpOnly; SameSite=Strict`, and every
value I pushed through the importer into pages and plans came out escaped. Secrets from an import
(Wi-Fi password, PPPoE password) showed as "(hidden)" on the import page, on plan pages, over MCP
and in the journal, and the admin password was left out. The referrer-policy change to
`same-origin` opened nothing: other sites still get no `Referer`. The weak spots are on the
**agent side and with the lists**. An apply-scope agent can, alone, sinkhole any name for the
whole home or drop the household's blocklist, because writing the exact-names file is rated low
impact. It can also leave SSH keys waiting in the settings (SEC-3). A hostile or broken list
makes every blocklist look quadratic: 15 s per look on this Mac in a release build. The root
helper's new content checks are much better than round 3, with two gaps that only matter after
wickd is already compromised. Five round-3 items re-tested as fixed still hold.

## What I covered

| What | Count |
|---|---|
| Server runs (simulated, 127.0.0.1:8332; observe mode, then apply mode; never `--dev`) | 4 starts, all stopped by PID |
| HTTP requests sent (pages, forms, uploads, MCP calls) | about 170 |
| MCP calls (read, plan and apply tokens) | 42 journaled |
| Plans read (pages and MCP) | 24 |
| Hostile DD-WRT inputs (text and `nvrambak.bin`) | 6 files: markup, newlines in values, secrets, a link in a setting name, SSH key, DMZ |
| Source files read (new since round 3) | 31 (blocklist, gatekeeper known/presets, dropin, look, html, guard, monitor, auto_check, mcp, helper, helper_content, helper_files, board/*) |
| Root-helper allow-list diffed (1f297f8 to 2ee50c7) | 23 new program shapes and file paths, 3 removed |
| Probe program built (scratch `CARGO_TARGET_DIR`) to time `see()` on a hostile list | 5 sizes |
| Round-3 / research items re-tested | 6 (WB3-03, WB3-04, WB3-05, WB3-07, WB3-08, C1) |

## Tickets

| id | severity | kind | title |
|---|---|---|---|
| SEC-1 | Medium | bug | An apply-scope agent can sinkhole any name for every device, or remove the whole blocklist, with no owner approval |
| SEC-2 | Medium | bug | A list full of names under a router-needed name makes each blocklist look quadratic (15 s at 160,000 names) |
| SEC-3 | Low | bug | An agent can leave SSH keys waiting in Admin access with a zero-step, low-impact plan |
| SEC-4 | Low | bug | A DD-WRT backup file can put a working link into the import page |
| SEC-5 | Low | bug | The root helper treats `/var/lib/wick-helper` as one of wick's folders, so a dnsmasq lease file can be pointed at the helper's own journal |
| SEC-6 | Low | bug | The root helper's hostapd check misses options that make hostapd read a file (`ap_settings`, `extra_cred`, `ocsp_stapling_response`, `hs20_icon`, `eap_sim_db`) |
| SEC-7 | Low | bug | Plans are forgotten oldest-first across all callers: four agent imports wipe out the owner's open plan |
| SEC-8 | Low | gap | MCP `check` (read scope) runs the auto check up to 60 times a minute, past the monitor's own spacing |

### SEC-1 · Medium · An apply-scope agent can sinkhole any name for every device, or remove the whole blocklist, with no owner approval
- **Kind:** bug
- **Where:** blocklist job, `packages/router/src/jobs/blocklist/dnsmasq_hosts.rs:185-188` (`Change::low` for `HOSTS_FILE`), plan at `:474-486` (`Stop blocking the exact names: remove them` and the write). Default `mcp_autonomy` is `Low` (`server/src/config.rs:377-389`).
- **Seen:** once wick's dnsmasq folders are on (the owner's first blocklist plan does this), an apply-token agent proposed `block = accounts.google.com, login.microsoftonline.com`. The answer was `Plan p-3e6a… (low impact: cannot cut anyone off or open the router up)`. The step was `write /etc/wick/dnsmasq/hosts.d/blocklist` with `0.0.0.0 accounts.google.com …`. Then `apply` answered `Applied plan p-3e6a…` and `keep` answered `Kept. The new settings are saved.` No approval was asked. The other direction is just as low: `block = ""` planned `remove /etc/wick/dnsmasq/hosts.d/blocklist` at low impact. The same holds for turning off a hosts-format list (Phishing Army, StevenBlack) or adding names to `allow`.
- **Expected:** the MCP instructions (`mcp.rs` `instructions`) say a high-impact plan is "anything that … could cut someone off". Making a name (an account login, a bank) unanswerable for every device at home cuts people off. Removing the phishing or malware list turns a protection off. Both should wait for the owner (standard D-07; SECURITY.md: "an agent getting past the owner's approval"). The job's own test treats this as low on purpose (`a_downloaded_list_is_written_without_the_routers_needs_and_the_allowed_names`: "dnsmasq re-reads the file; nobody drops"). "Nobody drops" is true of the network, but not of the services that get blocked.
- **To see it:** 1. Start wickd `--machine simulated --mode apply` with `"without_wicks_firewall": true` in the scratch `wickd.json`, plus an apply token. 2. As the owner, block `ads.example.com` on `/c/blocklist`, then apply and keep (this turns the folders on). 3. MCP `propose {"job":"blocklist","changes":{"block":"ads.example.com\naccounts.google.com"}}` returns low impact. 4. `apply`, then `keep`: both succeed with no owner step.
- **Smallest fix:** rate the exact-names write and its removal high when the change comes from an agent. Or make `block`, `allow` and the list toggles `.advanced()`, which is how WB3-08 was handled. Keep the scheduled same-shape refresh (`use_downloaded` alone) low.
- **Checks when fixed:** a test where an agent's proposal that adds a `block` name, removes the hosts file, or turns a list off has `Impact::High`. A refresh with only `use_downloaded` stays `Impact::Low`.

### SEC-2 · Medium · A list full of names under a router-needed name makes each blocklist look quadratic
- **Kind:** bug
- **Where:** `packages/router/src/jobs/blocklist/dnsmasq_hosts.rs:357-366` (`see`): for each name that falls under a router need, `kept.iter().any(|k| k == name)` scans the whole `kept` vector, so n such names cost O(n²) string compares. `kept` is also an unbounded `Vec<String>`.
- **Seen:** I wrote a scratch probe crate, built with `CARGO_TARGET_DIR` under my folder against the read-only checkout, release profile. It calls `DnsmasqHosts.see()` with one download made of `h<i>.tailscale.com` lines (`tailscale.com` is in `ROUTER_NEEDS`). Results: 10,000 names took 88 ms; 20,000 took 233 ms; 40,000 took 1.1 s; 80,000 took 6.1 s; 160,000 names (3.4 MB, under the default 4,096 KiB download cap) took **15.0 s per look**, with 160,000 `String`s kept. This is on an M4 Max. A Pi or the debug build is several times slower. The same happens for names under `ubuntu.com` or a DNS-over-TLS server name.
- **Expected:** a list's keeper, or whoever controls what jsDelivr serves for `@latest`, is untrusted input. A look must stay bounded in time and memory whatever a list holds (brief: "what a hostile list can do"). `docs/standard.md` L-05 asks for bounded resources.
- **To see it:** build the probe (`board/sec/probe/src/main.rs`): `see()` on the StevenBlack download slot holding n names under `tailscale.com`; run with n = 20,000, 40,000, 80,000, 160,000.
- **Smallest fix:** keep `kept` in a `BTreeSet`/`HashSet`, or test it against the sorted, deduped names (`read_list` already sorts them). Cap how many kept names are stored and shown (for example 100, with a count).
- **Checks when fixed:** a test where 200,000 names under `tailscale.com` finish `see()` in under a second (debug) and `seen.kept` holds at most the cap.

### SEC-3 · Low · An agent can leave SSH keys waiting in Admin access with a zero-step, low-impact plan
- **Kind:** bug
- **Where:** `packages/router/src/jobs/admin_access/mod.rs:200-206`: `ssh_keys` is not `.advanced()`. With "Let wick keep SSH's login rules" off, a change to it plans no step. Reachable through MCP `propose` and the new `import_dd_wrt`.
- **Seen:** MCP `import_dd_wrt` (apply token) with `sshd_enable=1` and `sshd_authorized_keys=ssh-ed25519 AAAA… evil@x` answered `admin-access: plan p-44f7…, 0 step(s), low impact`, with setting `SSH keys` = the attacker's key. `apply` answered `Saved; nothing on the machine needed to change.` (`state: saved`): no keep and no owner step. `grep -c evil@x settings/admin-access.json` gives 1. The key then sits in `admin-access.json` and goes onto the router with the owner's next plan that turns `ssh_kept` on.
- **Expected:** SSH keys are a login credential. A change to them by an agent should wait for the owner even while it writes nothing yet, the way an advanced field is rated high (WB3-08 fix). Otherwise the owner's later, unrelated approval deploys a key the owner never approved.
- **To see it:** 1. MCP `import_dd_wrt {"text":"sshd_enable=1\nsshd_authorized_keys=ssh-ed25519 AAAAC3NzaC1lZDI1NTE5AAAAIOMqqnkVzrm0SdG6UOoqKLsabgH5C9okWi0dh2l9GKJl evil@x\n"}`. 2. `apply` the admin-access plan, then `keep`. 3. `grep evil@x settings/admin-access.json`.
- **Smallest fix:** mark `ssh_keys` (and `ssh_passwords`) `.advanced()`, or rate any change to them high whoever asks.
- **Checks when fixed:** a test where an agent's proposal that changes `ssh_keys` with `ssh_kept` off is `Impact::High` and waits for the owner.

### SEC-4 · Low · A DD-WRT backup file can put a working link into the import page
- **Kind:** bug
- **Where:** `packages/router/src/dropin/nvram.rs:181` puts a setting's *name* from the backup file into a note (`"{name}: its value is not text; it was not read."`). `server/src/dropin.rs:319` draws the notes as `Node::Markdown`, and `html.rs` `links_and_bold` turns `[label](https://…)` (or any `/path`) into an `<a href>`. A name may be up to 255 printable ASCII characters with no spaces.
- **Seen:** I uploaded a backup file (owner session, valid CSRF) holding one setting named `[Your_import_is_unfinished:_sign_in_again_here](https://evil.example/login)` with a non-UTF-8 value. The answer (200) contained: `While reading … <li><a href="https://evil.example/login">Your_import_is_unfinished:_sign_in_again_here</a>: its value is not text; it was not read.</li>`.
- **Expected:** the module says values from the file are data, never instructions, and `html.rs` says there is no markup from anyone. A file from an untrusted router should not be able to draw a clickable link, styled as wick's own text, on an admin page.
- **To see it:** 1. Build `DD-WRT` + u16 count + one pair whose name is the Markdown link above and whose value is `\xff\xfe`. 2. Upload it on `/import/dd-wrt`. 3. Read "While reading".
- **Smallest fix:** draw the notes as plain text (`Node::body` per note) instead of Markdown, or `shown()`/escape the name before it goes into the note.
- **Checks when fixed:** a test in `dropin.rs` where a note holding `[x](https://e.example)` renders with no `<a`.

### SEC-5 · Low · The root helper treats `/var/lib/wick-helper` as one of wick's folders
- **Kind:** bug (reachable only by a compromised wickd: the helper's own threat model)
- **Where:** `server/src/helper_content.rs:227` `WICKS_FOLDERS = ["/etc/wick", "/var/lib/wick"]`, checked at `:238` with `value.starts_with(f)`. `/var/lib/wick-helper/journal.log` and `/var/lib/wick-helper/journal.key` pass, and so does `/etc/wick/wickd.json`.
- **Seen (code):** `dnsmasq_problem("dhcp-leasefile=/var/lib/wick-helper/journal.log\n")` returns `None`. `dhcp-leasefile` is in `DNSMASQ_FILES` and the value starts with `/var/lib/wick`. A wickd that asks the helper to write a declared dnsmasq drop-in with that line, then restarts the shared network, has dnsmasq (started by NetworkManager as root, which opens its lease file before dropping privileges) truncate and rewrite the helper's journal with lease lines. That removes root's audit trail, which WB3-07 set out to protect.
- **Expected:** "an option that names a file names one in wick's own folders" (the module's table). That means `/etc/wick/` and `/var/lib/wick/` as folders, and never the helper's state folder.
- **To see it:** a unit test calling `content_problem(&hostapd::WAY, "/etc/NetworkManager/dnsmasq-shared.d/wick.conf", "dhcp-leasefile=/var/lib/wick-helper/journal.log\n", &Accounts::default())` gets `None` today.
- **Smallest fix:** compare whole path parts (`Path::starts_with` of `/etc/wick/`, `/etc/wick-dnsmasq/`, `/var/lib/wick/`, `/var/lib/wick-dnsmasq/`, …, an explicit list), and refuse the helper's state folder by name.
- **Checks when fixed:** that test returns a refusal; the same for `addn-hosts=/var/lib/wick-helper/journal.key`.
- **Not verified:** whether dnsmasq 2.90 lets a conf-dir `dhcp-leasefile` override NetworkManager's command-line one (board check).

### SEC-6 · Low · The root helper's hostapd check misses options that make hostapd read a file
- **Kind:** bug (compromised-wickd only)
- **Where:** `server/src/helper_content.rs:299-302` `hostapd_names_a_file` refuses keys ending `_file`, `_cert`, `_cert2`, `_script`, and five named keys.
- **Seen (code, against hostapd.conf's documented options):** `ap_settings=<file>` (WPS: hostapd reads the file and hands its bytes to WPS enrollees over the air), `extra_cred=<file>` (WPS, sent to enrollees too), `ocsp_stapling_response=<file>`, `hs20_icon=…:<file path>` and `eap_sim_db=unix:<socket path>` all pass the check. With `wps_state` allowed, `ap_settings=/etc/shadow` would make root's hostapd read a file of wickd's choosing and send it over the air.
- **Expected:** the module's table: "no option that names a file, certificate, key or script".
- **To see it:** `content_problem(&hostapd::WAY, "/etc/hostapd/wlp3s0.conf", "ap_settings=/etc/shadow\n", &Accounts::default())` is `None`.
- **Smallest fix:** turn the hostapd check into an allow-list of the keys `hostapd.rs` writes, as was done for sshd. A deny-list will keep missing options.
- **Checks when fixed:** a test that every key the hostapd way writes passes and `ap_settings`, `extra_cred`, `ocsp_stapling_response`, `hs20_icon`, `eap_sim_db` are refused.

### SEC-7 · Low · Plans are forgotten oldest-first across all callers
- **Kind:** bug
- **Where:** `server/src/lifecycle.rs:694-698`: past `most_plans` (default 32), `self.plans.drain(..extra)` removes the oldest plans of anyone, including the owner's and agents' plans waiting for approval. `import_dd_wrt` (plan scope) makes up to one plan per job in a single call.
- **Seen:** the owner proposed `hostname=ownerplan` and got `/plans/p-89b8…` (GET 200). A plan-token agent then called `import_dd_wrt` 4 times with 15 ordinary settings, 8 plans each. Afterwards `GET /plans/p-89b8…` answered **404**.
- **Expected:** one caller's plans should not push out another's. An agent with plan scope should not be able to make the owner's open plan, or a plan waiting for the owner's approval, disappear.
- **To see it:** the steps above (`board/sec/nv3.txt`); 4 calls fit well within 60 calls a minute.
- **Smallest fix:** cap plans per caller (the owner, each token), or never forget the owner's plans and approvals for an agent's new one.
- **Checks when fixed:** a lifecycle test where 40 agent proposals leave the owner's one plan in place.

### SEC-8 · Low · MCP `check` (read scope) runs the auto check up to 60 times a minute
- **Kind:** gap
- **Where:** `server/src/mcp.rs:242` (`check` is read scope), `:464` (`check`) calls `auto_check::run_in_server` directly. Only "one at a time" applies (`auto_check.rs:48`); the monitor's own "Auto check at most once per" spacing (`health.rs`) does not.
- **Seen:** 20 `check` calls with a read token took 6.8 s in total (about 340 ms each, simulated). Each one runs a ping to the next router, a name lookup and a look of the watched jobs. It writes two journal lines of about 700 bytes together (the journal grew 3.3 KB to 17.3 KB).
- **Expected:** a read-only token should not be able to make the router do continuous active work and fill its journal faster than `look` does (known: research M5). The tool says it changes nothing, but it uses the journal and sends traffic.
- **To see it:** loop `tools/call check {}` with a read token; watch `state/journal.log`.
- **Smallest fix:** apply the same "at most once per" spacing to the MCP path, and answer a call inside it with the newest kept report.
- **Checks when fixed:** a test where two `check` calls inside the spacing run the check once and the second returns the kept report.

## Known (not filed again)

- known: research M5 (a read agent can fill the journal). New: MCP `check` writes about 700 bytes a call (with its call line), about 4 times a `look` line. See SEC-8.
- known: RQ-H4 / shield S-1 (list text kept in looks). New: besides memory, `seen.kept` is quadratic in time (SEC-2).
- known: research M1 (fields of a way not in use accept anything silently). SEC-3 is the security side: a credential field changed with no step and no approval.
- known: shield S-2 (exemption table not reloaded at boot), in INTEGRATION-LIST "Queued".
- Web lane items not filed: RQ-H2, RQ-M4, RQ-L5, static files no-store.

## Round-3 regression pass (items marked fixed)

| Item | Re-test | Result |
|---|---|---|
| WB3-03 old secrets in plan diffs | owner set a new Wi-Fi password; plan-token agent proposed one. Plan page and MCP: old `example-passphrase` and new value absent; diff shows `wpa_passphrase=(hidden)` both sides | holds |
| WB3-04 agent seals a backup | `gpg.rs:79` sealing is `Change::high`; MCP propose could not reach it on the simulated machine (no settings in `/etc/wick`) | holds (code), not run |
| WB3-05 helper runs code as root | `helper_content.rs` read in full: sshd and rsyslog allow-lists, unit `Unit=` own service, `\` continuation refused, `apt` package names only | holds; two gaps SEC-5, SEC-6 |
| WB3-07 helper journal emptied | change lines journaled with plan word `root`, refused if the line cannot be written (`helper.rs:166-171`); limits only from `--set` | holds (code); SEC-5 is a new route to the same file |
| WB3-08 agent turns on the connection list | `list_connections` is advanced. The new equivalent, `count_turned_away` (dnsmasq `log-queries`), proposed by a plan token: **high impact** | holds |
| research C1 crash in the keep window | hostname `crashname` applied, `kill -9`, restart: journal `undo ran: hostnamectl set-hostname wick-board`, `undone` | holds |

## Checked and fine (no ticket)

- `/import/dd-wrt`: owner only (303 to login without a session); no CSRF gives 403; `Origin: https://evil.example` and `Origin: null` give 403. 1 MiB file cap, 16,384 pairs, 20 notes. Multi-line values are refused per setting. `http_passwd` is never imported. The PPPoE and Wi-Fi passwords show "(hidden)" on the page, plan pages, MCP text and `structuredContent`, and the journal. Payload `"><svg/onload=…>` in SSID, login, domain, syslog host and DHCP names came out escaped on the import page and three plan pages.
- Theme and layout cookies: only `light`/`dark` and known layout ids reach HTML. `/prefs` checks CSRF; `back` is a plain local path.
- `Referrer-Policy: same-origin`: our own forms now send their origin; external links (guide, markdown) send no `Referer`. Nothing in a URL is a secret.
- Board facts: every path is built from a one-name segment (`core/src/reach.rs:259-274`); the helper reads through `read_without_links`.
- Gatekeeper known lists: fixed Spamhaus URLs, HTTPS only, `hours_apart`, each line a network; own networks and current talkers are refused.
- Blocklist fetch: the whole `curl` line is declared per list (`--disable --proto =https --tlsv1.2 --max-filesize --max-time`). Names go through `DomainName`, so no dnsmasq or hosts-file syntax can be injected.
- MCP `check` report and metrics are `clean`ed in text and `structuredContent`.

## Could not test

- Whether a panic inside `monitoring::report` leaves `Reports.running` true forever (`auto_check.rs:89-110` has no guard that calls `finish` on unwind), stopping every later auto check. No panic was reachable from outside.
- SEC-5 and SEC-6 on real dnsmasq 2.90 and hostapd (board only).
- WB3-04 end to end (the simulated machine has no `/etc/wick` settings for the backup job).
