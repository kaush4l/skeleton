# Round 3: security white-box review (Standards department)

Judge: `security-whitebox`. Standard: `docs/standard.md` version 1.0 (151 criteria). Findings prefix: `WB3-`.

## Verdict

**Standards (security): Not acceptable for deployment.**

The gate fails. Six Critical criteria are not Pass:

- B-01 and B-02 Fail: there is still no product firewall in the default state, and the boot path still fails open in common cases.
- A-01 and A-05 are Partial.
- D-10 and F-06 Fail. Both were raised from High to Critical under section 1.1: an agent token reads credentials.

One High criterion is Unverified (M-02), within the limit of 3. The score is **78.1 %**, above the 75 % bar. Without the two escalations it would be 79.3 %, with the same verdict. Coverage is **98.7 %**: two NB, UPnP and the reverse proxy, both left out on purpose.

Much has improved since round 2. TLS is in place, a root helper exists, the boot unit loads the firewall before the network, plans are bound to tokens, the journal is keyed, and restores arrive as proposals.

The front door is now strong: the guard, CSRF, Host and Origin checks, MCP authentication and scopes, and the argv-only command model. Every configuration renderer resisted injection.

Four problems keep the verdict down:

- The router still ships with no firewall of its own until the owner turns the gatekeeper on.
- The new boot ordering does not fail closed when the kept file is missing, in observe mode, or when the helper cannot start. A typo or a `chmod 640` on `wickd.json` is enough to stop the helper.
- An MCP token of plan scope reads the current Wi-Fi password, and a waiting WireGuard end's private key, in a plan's "What changes" diff. An apply-scope token can export every secret in a backup sealed with its own passphrase, with no approval.
- The root helper meant to contain a compromised wickd can be talked into giving root:
  - a plain SSH key for `root`;
  - a dnsmasq option written with a space before `=`;
  - reading any file through a symlink in a folder wick owns.

## Build and environment

| Field | Value |
|---|---|
| Product version / commit | `wickd 0.1.0 (commit 1f297f88aab8)`; repo HEAD `1f297f88aab81b241d826a6aa357a69f20ca8d97`, branch `dev/firmware` |
| Binary SHA-256 | `eeca9798fbc72bbee8336584453b5fbf2af25137745d296063866ebc9f024482` (checked with `shasum -a 256`) |
| Judge | security-whitebox, Standards department (security) |
| Dates (UTC) | 2026-12-01, 10:05 to 10:45 |
| Environments used | E1 only: macOS arm64 (Darwin 27.2), `--machine simulated`, loopback. No E2 lab, no E3 board. |
| Default state tested | Yes, as adopted by the simulated board: the gatekeeper adopts `"on": "off"` (EV-15) |
| Servers | `127.0.0.1:8272` (plain HTTP, `"mode": "apply"`, settings `security-whitebox/settings`) and `127.0.0.1:8273` (`"tls": "on"`, observe, `settings2`). Both stopped at 10:30 UTC; ports checked free. |
| Credentials | Password set with `wickd password` (stdin); tokens `judge-read`, `judge-plan`, `judge-apply` made with `wickd token --scope`. Values stay in the scratch folder. |
| Also run | `cargo test --workspace --locked`: 83 + 1,052 + 202 = 1,337 pass, exit 0 (EV-14). `cargo clippy` with `indexing_slicing`, `arithmetic_side_effects`, `unwrap_used` and `expect_used` into a scratch `CARGO_TARGET_DIR` (EV-14). Secret scan over 171 commits and `strings` on the binary (EV-17). |
| Not available | `cargo deny`, `cargo audit` and any RustSec advisory database (offline; no installs allowed). |
| Help | Three read-only sub-reviews ran in parallel: config generators; nftables policy; tunnel, backup, privacy and helper subcommands. I re-read every claim used below at the cited lines. Claims I could only reason about are marked "suspected". |

### Evidence log (E1, 127.0.0.1, 2026-12-01 UTC)

- **EV-01 (10:14, BB-02).** `curl -s -o /dev/null -w '%{http_code}' $U$p`, plus the same with `-X POST -H 'Content-Type: application/json' -d '{}'`, over 19 paths.
  - Answering 200 without login: only `/login`, `/style.css` and `/keep.js` (GET).
  - Every page answers 303 to `/login`, including `/metrics`, `/debug`, `/health`, `/version`, `/.git/HEAD`, `/openapi.json`, `/static/../../etc/passwd` and `/%2e%2e/%2e%2e/etc/passwd`.
  - `/api/*` answers 401.
  - `/mcp`: GET 401; POST 429 after 5 tokenless tries from one address.
  - `HEAD /login` gets 405, with the full hardening header set.
- **EV-02 (10:16, BB-10 and BB-05).** Standard `INIT` body, `MCP-Protocol-Version: 2025-11-25`.
  - Token checks: no credential 401; `Bearer ` (empty) 401; one character changed 401; `bearer` (lower case) with a valid token 200; `?access_token=` 400; `Cookie: token=` 401; `GET /mcp` 401; `DELETE /mcp` 401.
  - Host and Origin with a valid token: `Host: evil.example` 421; `Origin: http://evil.example` 403; `Origin: null` 403; own origin 200.
  - The UI: `Host: evil.example` 421, `evil.example:8272` 421, `localhost:8272` from loopback 200, absolute-form request 421, duplicate Host 400.
  - `tools/list` returns `[look]` for read, `[look, propose]` for plan, and all five tools for apply.
- **EV-03 (10:16, BB-11 and BB-06).** Plan token.
  - Malformed requests: `{` 400/-32700; `null` and `[]` 400/-32600; a batch 400; `jsonrpc 1.0` 400; missing method 400; object id 400; `id: 1e400` 400; duplicate `id` (last wins) 200; `../../tools/call` -32601; `params: "s"` 400; an unknown tool -32602.
  - A notification for `tools/call apply` gets 202 and does nothing.
  - Schema and encoding: `look` with `force:true` gets a schema error, with the detail journaled only. Invalid UTF-8 400. BOM 400. `text/plain` 415. Protocol version `1999-01-01` gets 400/-32022.
  - Size: 200,000-deep nesting, a 10 MB body and a 10 MB chunked body all get 413. The server still answers afterwards.
- **EV-04 (10:22, BB-04 and BB-18).** Logged-in cookie, `POST /c/system`.
  - CSRF: no token 403; foreign Origin 403; `Origin: null` 403; `Sec-Fetch-Site: cross-site` 403; `text/plain` 415; multipart 415; valid token 303.
  - Methods: `TRACE`, `OPTIONS`, `PUT`, `DELETE` and `PATCH /` 405. `X-HTTP-Method-Override` is ignored.
  - Framing: CL+TE, two Content-Length headers and `TE: chunked, identity` each get 400.
- **EV-05 (10:18, BB-16).** TLS instance on 8273.
  - `openssl s_client -tls1_1 -cipher DEFAULT@SECLEVEL=0` gets server alert 40.
  - TLS 1.2 negotiates `ECDHE-ECDSA-AES256-GCM-SHA384`; TLS 1.3 negotiates `TLS_AES_256_GCM_SHA384`.
  - Cookie: `__Secure-wick_login=…; HttpOnly; SameSite=Strict; Path=/login; Secure`.
  - `strict-transport-security: max-age=31536000`.
  - Certificate: P-256, ecdsa-with-SHA256, SAN 127.0.0.1, valid until year 4096.
  - `state2/tls/key.pem` is mode `-rw-------`.
- **EV-06 (10:19, BB-15).** Eight wrong passwords over TLS. Tries 1-5 get "not right" (0.06 s each). Tries 6-8 get "Try again in 59 s".
- **EV-07 (10:28, BB-07).** Python socket against 8272.
  - Headers sent whole, then a body (`Content-Length: 1000`) trickled at 2 bytes/s: `408` at 5.0 s.
  - Header bytes trickled: `408` at 3.0 s.
- **EV-08 (10:17, BB-01).** `wickd --listen …`.
  - Refused: `0.0.0.0:8273` and `[::]:8273` ("every address"); `localhost:8273` ("names are not allowed"); `192.168.1.1:8273` (not an address of this machine); `8.8.8.8:8273` (not allowed).
  - `[::1]:8273` starts.
- **EV-09 (10:16, white-box claim checked black-box).** Plan-scope token: `tools/call propose` on `wireless-network` with `{"security":"enterprise","radius_server":"10.77.0.5","radius_secret":"…"}`. `structuredContent.what_changes.files[0].lines_taken_out` contains the line `wpa_passphrase=<fixture passphrase>` in clear. The text content shows the same line as `- wpa_passphrase=…`. The new RADIUS secret is shown `(hidden)`.
- **EV-10 (10:20).** Apply token: `propose usage {"list_connections":"on"}` gives `ready true, impact Low, steps 0`. Then `apply` gives `"Saved; nothing on the machine needed to change."`. Journal line `p-c023d921… the agent (MCP token) saved settings for usage`. A read-token `look usage` then shows `list_connections: on`.
- **EV-11 (10:20).** Apply token.
  - `name-lookup servers=9.9.9.9` is high impact. Its `apply` is refused: "wick's gatekeeper is not running".
  - `name-lookup rebinding_protection=on` is high impact.
  - `name-lookup local_names "accounts.google.com …"` is refused (single-label names only).
  - `door-forwarding dmz=…` is refused by a check.
  - `blocklist allow=example.com` is low impact.
  - The `name-lookup` look shows `rebinding_protection: off` by default.
- **EV-12 (10:23, BB-09).** Owner POST to `/c/blocklist` with `block="><svg onload=alert(1)>` and `allow=</textarea><script>alert(1)</script>`. Every echo comes back escaped (`&lt;svg`, `&lt;/textarea&gt;&lt;script&gt;`). The CSP has no inline script.
- **EV-13 (10:24).** `wickd --dev --listen 127.0.0.1:8273` with the default (Linux) machine is refused: "--dev switches off the login, so it only works with --machine simulated."
- **EV-14 (10:25).**
  - `cargo test --workspace --locked`: 1,337 passed, 0 failed.
  - Extra clippy lints: 176 `arithmetic_side_effects`, 63 `indexing_slicing` and 44 slicing warnings, mostly behind length guards (for example `probe.rs:193` after `reply.len() < 12`).
- **EV-15 (10:16).** Read token: `look gatekeeper` shows `on: off`, `knocks: reject`, `answer_pings: on`. `look wireless-network` shows the hostapd way active, `security: wpa2-wpa3` and an empty password field.
- **EV-16.** `state/journal.log` lines, for example `agent (token judge-plan, 127.0.0.1) called propose (job wireless-network; changes radius_secret, radius_server, security): done #<64 hex>`. Each line ends in the keyed BLAKE2b chain hash.
- **EV-17.**
  - `git grep -E 'BEGIN [A-Z ]*PRIVATE KEY'` over all 171 commits: nothing.
  - `strings wickd | grep -c 'BEGIN .*PRIVATE KEY'`: 0.
  - Fixture MACs are documentation ranges only.
  - The two public IPs in the fixtures are public servers' (a code host's and Canonical's), not private values.

## Findings, ranked

Severity counts: **Critical 4, High 2, Medium 7, Low 6.**

### Critical

**WB3-01 (Critical): still no firewall of the product's own in the default state** (B-01, A-01, A-05, A-08; WB2-01 unfixed part)

- **What happened.** On a fresh install the gatekeeper adopts what runs, nothing runs, so it stays off. Until the owner turns it on, nothing in wick filters input from the uplink, over IPv4 or IPv6. Apply mode only makes other high-impact plans wait, and every page shows a banner. Base-OS listeners answer the uplink: sshd, which the Admin access page manages, plus anything else on `0.0.0.0`.
- **Evidence.**
  - `packages/router/src/jobs/gatekeeper/mod.rs:936-980` (`first_settings … on: running`).
  - EV-15 (`on: off` after adoption).
  - `server/systemd/wick-apply-kept.service:26` (`ConditionPathExists=/etc/wick/gatekeeper.json`).
  - `server/src/boot.rs:250-253` ("no kept table (it was never turned on)").
  - README, "Before apply mode, turn the gatekeeper on".
- **Why it matters.** The standard's default state is after the mandatory first-run steps, and turning the gatekeeper on is not one of them. BSI §4.3 and FW4 both have input REJECT on WAN out of the box. wickd's own listener is closed by its peer check, but SSH is not.
- **Smallest fix.** Make "gatekeeper on, default zones" part of first start in apply mode: load a minimal default table before anything else is offered. Or ship and load a static default-drop input table for the uplink at boot until the owner's table replaces it.

**WB3-02 (Critical): the boot path still fails open in common cases** (B-02, E-08, L-06, L-07)

- **What happened.** The fail-closed table goes up only when the kept file exists but cannot be read or loaded, or when `gatekeeper.json` cannot be parsed. In these cases the network comes up with no wick table:
  - The kept file is missing (deleted, lost, or a restore of the settings without the file). `boot.rs:250-253` returns at once.
  - wickd.json says observe mode. `boot.rs:144-148` returns before the guard, even when a kept file exists.
  - The root helper does not start. `helper::serve` begins with `Config::load(&options.settings)?` (`server/src/helper.rs:294`), and that load fails on:
    - invalid JSON;
    - any unknown key (`#[serde(deny_unknown_fields)]`, `config.rs:394`);
    - a tuning value out of range;
    - group or other permission bits on the file (`config.rs:495-501`; for example the `chmod 640` an admin might use).

    `wick-apply-kept.service` has `Requires=wick-helper.service` (`:20`), so it never runs.
  - The stage takes longer than `TimeoutStartSec=60` (`:34`). The ordering is `Before=network-pre.target` with `Wants=network-pre.target` (`:22-23`). NetworkManager does not require this unit, so a failed or skipped unit still lets the network start.
- **Evidence.** The lines above. The helper restarts every 2 s (`wick-helper.service:48-49`) until systemd's start limit gives up. The helper reads the same wick-owned `wickd.json` that the owner edits by hand (README, "edit the rest by hand").
- **Why it matters.** This is the standard's own Critical example: fails open under a normal event, a boot after a typo. A router that once had its gatekeeper on boots unguarded.
- **Smallest fix.**
  - Load a static fail-closed table from a unit with no dependency on wick's config or the helper. `nftables.service` with a root-owned file works, as does a tiny `ExecStart=/usr/sbin/nft -f /usr/lib/wick/fail-closed.nft` unit ordered `Before=network-pre.target` and `RequiredBy=NetworkManager.service`. The owner's table then replaces it.
  - Treat "gatekeeper on in settings but kept file missing" as fail-closed.
  - Do not let the helper's start depend on wickd.json; give it its own root-owned config, or defaults.

**WB3-03 (Critical by §1.1: a T4 agent reads credentials): plan diffs show old secrets to plan-scope tokens and on pages** (D-10, F-06, E-02, J-01, O-07)

- **What happened.** `file_changes` hides two kinds of value:
  - the secrets the *new* write marks;
  - old lines whose setting key also holds a hidden value in the new file.

  Any other old secret line goes into "lines taken out" in clear. `setting_of` gives up on lines with a space before `=` (`PrivateKey = …`, DDNS `url = "…token=…"`), so those are never matched at all.
- **Evidence.**
  - `core/src/screen.rs:288-322` (masking) and `:326-332` (`setting_of`).
  - Served raw in `server/src/mcp.rs:524-527` (`lines_taken_out`) and as text in `:566-571`. Also on the plan page (`server/src/pages.rs:778`).
  - EV-09, black-box: a **plan-scope** token proposing Enterprise security receives the current `wpa_passphrase=` line in clear. Nothing is applied and no approval is needed.
  - Same mechanism, code-verified: a second "new end" while one waits shows the waiting end's `PrivateKey = …` and `PresharedKey = …` (`jobs/tunnel/new_end.rs:99,104`). That bypasses J-01's "shown once, after the password". The same goes for an old DDNS token or a removed WireGuard PSK.
- **Why it matters.** Plan scope is meant to "look and propose". It now reads the Wi-Fi password and, at times, a WireGuard peer's private key. With that key it can join the tunnel as that peer and reach what the tunnel zone allows. The chain with J-01 is a LAN-access outcome.
- **Smallest fix.**
  - In `file_changes`, hide every old line whose key is a secret key of that file format. Better, take the list of secret keys from the way, or hide old lines by the *old* content's secret values (keep them in the look).
  - Make `setting_of` handle `key = value`.
  - Never put a file diff into MCP output for files a way marks secret.

**WB3-04 (Critical by §1.1): an apply-scope agent exports every secret in a backup sealed with its own passphrase, with no owner approval** (D-10, F-08, C-12, D-07 spirit)

- **What happened.** An agent with an apply token can:
  1. Propose `backup task=save, name=x, passphrase=<its own>, passphrase_again=<same>`. Every gpg step is declared `Change::low` (`jobs/backup/gpg.rs:71-99`). The default autonomy runs low-impact plans at once (`server/src/config.rs:377-392`, `lifecycle.rs:830-840`), and the agent keeps its own low-impact change (`lifecycle.rs:929-935`).
  2. Propose `shown=x`. This plan is empty, so it is saved at once (`lifecycle.rs:863-878`).
  3. Call `look backup`. `see_shown` returns the whole armoured copy (`jobs/backup/mod.rs:836-846`), and the MCP look renders the page (`mcp.rs:451-453`).

  The copy holds every secret field: Wi-Fi and guest passphrases, the RADIUS secret, the PPPoE password, the uplink Wi-Fi password and the DDNS token (the gpg way keeps them, `gpg.rs` trade-off text). The agent decrypts offline. `look` blanks secret fields elsewhere (`mcp.rs:451`); this goes around it.
- **Evidence.** Code path above. Black-box, the save was refused on the simulated machine only because it reads the fixed `/etc/wick` (EV-11 neighbour; "No job settings files were found in /etc/wick"). The render's 200-line and 32 KiB caps could cut a very large copy; a typical copy fits.
- **Why it matters.** The secrets-never-to-agents rule (D-10) has a three-call bypass, with no human in the loop.
- **Smallest fix.**
  - Rate "save a sealed backup" and "show a backup" high (owner approval, re-auth), or make them owner-only like the new-end config.
  - Never render backup text into MCP output.

### High

**WB3-05 (High): the root helper can be made to run code as root by a compromised wickd** (P-05, P-06; SECURITY.md's own scope line)

- **What happened.** The helper checks the path and the program shape, plus a content deny-list for a few file kinds. A compromised wickd (user `wick`) can name any compiled-in way. These paths give root:
  1. **SSH key for root (verified in code).**
     - `/etc/ssh/wick-keys/*` (`programs/sshd.rs:52-55`) matches `root`, because `*` is any name (`core/src/reach.rs:267-274`).
     - The refusal of `root` lives only in wickd's `UserName` type (`sshd.rs:157-159`).
     - The helper accepts a plain key line (`server/src/helper.rs:198-202`). wick's own drop-in is `AuthorizedKeysFile .ssh/authorized_keys /etc/ssh/wick-keys/%u` (`sshd.rs:104`), and `systemctl try-reload-or-restart ssh.service` is declared.
     - With Ubuntu's default `PermitRootLogin prohibit-password` (base-OS default, not checked on the board), that key logs in as root. wickd may open `AF_INET` to 127.0.0.1:22.
  2. **sshd drop-in can point anywhere (verified in code).** The drop-in check allows `AuthorizedKeysFile` with any path that has no `%` other than `%u` (`helper.rs:192-197`). That includes root-owned files whose content the helper writes unchecked, for example `/etc/hostapd/*.conf` or `/var/lib/wick-gatekeeper/*.download`.
  3. **dnsmasq deny-list bypass (verified in code; parser behaviour from dnsmasq's `option.c`, suspected until tried).** The check is `line.split('=').next() == Some(key)` (`helper.rs:166`). dnsmasq's config reader allows spaces around `=`, so `dhcp-script =/var/lib/wick/x` passes. NetworkManager's shared dnsmasq reads `/etc/NetworkManager/dnsmasq-shared.d/*.conf`, and dnsmasq runs the lease script as root. The deny-list also leaves out `user=`, `log-facility=<path>`, `pid-file=` and `dhcp-optsfile=`.
  4. **apt local package (suspected).** `systemd-run … apt-get … install --only-upgrade -y …` (`jobs/software/apt.rs:147-170`) lets `…` be a path. `apt-get install /var/lib/wick/x.deb`, carrying an installed package's name at a higher version, upgrades from an unsigned local file. Its maintainer scripts run as root in a transient unit outside the helper's sandbox.
  5. **Schedule timers (verified).** `Unit=` in a timer is accepted with any value (`helper.rs:220-246` checks only `ExecStart` and `Type`). A timer can start any existing unit (`reboot.target`, or a service the owner disabled).
- **Why it matters.** The helper's own header promises that a compromised wickd "cannot run a program of its choosing as root" (`helper.rs:30-33`), and SECURITY.md puts exactly that in scope. Severity is High because a wickd compromise is needed first.
- **Smallest fix.**
  - Re-check owner-level rules in the helper: refuse `root` and system accounts under `wick-keys`. Pin the drop-in to wick's exact text, keeping only the `PasswordAuthentication` / `KbdInteractiveAuthentication` lines as variables.
  - Parse dnsmasq keys the way dnsmasq does (trim around `=`, strip quotes) and use an *allow*-list of the options wick writes.
  - Refuse paths and `=` in the apt `…` words.
  - Pin timer `Unit=` to the matching `wick-schedule-*.service`.

**WB3-06 (High): the root helper reads any root-readable file for wickd** (P-05, F-04, E-10)

- **What happened.**
  - `check_look` checks only the path string (`core/src/reach.rs:169-182`). The helper's `Linux::read_file` then calls `fs::File::open(path)`, which follows symlinks (`packages/router/src/linux.rs:236-249`).
  - Declared reads sit in folders `wick` owns, such as `/etc/wick/usage.json` (`jobs/backup/mod.rs:177-205`) and `/etc/wick/wickd.json` (`admin_access/wickd.rs:36,48`). `/etc/wick` is `install -d -o wick` (README; `wickd.service:7`).
  - So `ln -sf /etc/shadow /etc/wick/usage.json` plus a `ReadFile` request returns the target's whole text. `ProtectSystem=strict` does not limit reads, and the bounding set has `CAP_DAC_READ_SEARCH` (`wick-helper.service`).
  - A second route: a declared check-file write (`/etc/wick/nftables/*.check`, `nft -c -f …`) holding `include "/path"` makes nft quote the file's first line in its error. wickd receives three stderr lines (`linux.rs:226-229`).
- **Why it matters.** This exposes SSH host keys, Tailscale's node key (`/var/lib/tailscale`), every NetworkManager profile, and the helper journal's own chain key in `/var/lib/wick-helper` (see WB3-07). That defeats the point of a separate root.
- **Smallest fix.**
  - Open declared files with `O_NOFOLLOW` on every component (`openat2` with `RESOLVE_NO_SYMLINKS`, or walk with `O_NOFOLLOW|O_DIRECTORY`), and refuse non-regular files.
  - Never have root read in a folder an unprivileged user owns.
  - Refuse `include` in nft files the helper loads or checks.

### Medium

**WB3-07 (Medium): the helper's audit can be emptied of root's actions, and wick sets its limits** (E-10, O-04)

- **Evidence.**
  - Every helper line, `ran:` included, is written with plan `"-"` (`server/src/helper.rs:125,129,136`). A full journal drops `"-"` lines (`packages/router/src/journal.rs:240-246`), and each refused request writes one line.
  - The helper takes `journal_most_kib`, `journal_files_kept`, `journal_keep_days`, the time limit and the answer limit from wick-owned `wickd.json` (`helper.rs:294-303,397-406`).
- **Why it matters.** A compromised wickd can fill the helper journal with refusals within minutes, then act as root unrecorded (WB3-05), or shrink retention at the next restart.
- **Smallest fix.** Journal the helper's changes with a non-`"-"` marker so they are never dropped. Give the helper its own root-owned limits.

**WB3-08 (Medium): an agent can turn on the connection list alone, and read scope then sees who talks to whom** (D-10, K-02)

- **Evidence.** EV-10. `jobs/usage/mod.rs:208-215` is a plain toggle with an empty plan; low impact, so it is saved for the agent. The `usage` look then lists up to 500 conntrack rows to any read token.
- **Smallest fix.** Rate turning personal-data collection on as high (owner approval). Give personal-data views their own scope.

**WB3-09 (Medium): `ct status dnat accept` in the gatekeeper's forward chain is unscoped** (B-05, B-01)

- **Evidence.** `jobs/gatekeeper/nftables.rs:878`.
- **Why it matters.** Any DNAT'd flow is accepted from any zone to any zone, not only door forwarding's uplink-to-home DNAT. Docker or k3s published ports, and other programs' DNAT, pass from the uplink or from isolated zones.
- **Smallest fix.** `iifname <uplink> oifname <inside> ct status dnat accept`, or a ct mark set by `wick_doors`, as the pinholes already do.

**WB3-10 (Medium): one-to-one NAT can take the router's own uplink address and every door** (N-04, A-04)

- **Evidence.**
  - `jobs/address_sharing/mod.rs:370-381` refuses only home addresses as `outside`. `networks_now` leaves out the uplink.
  - `wick_table.rs:170-171` then writes `iifname <uplink> ip daddr <WAN> dnat ip to <inside>`. Every new inbound connection to the router goes to the device, Tailscale's 41641 and WireGuard included.
  - `inside` is not required to be a fixed address. There is no clash check against door forwarding.
- **Mitigation.** High impact with a warning.
- **Smallest fix.** Refuse the router's own uplink addresses as `outside`, require a fixed lease for `inside`, and check against doors.

**WB3-11 (Medium): DNS rebinding protection is off by default** (H-02)

- **Evidence.** EV-11 (`rebinding_protection: off`). The option exists (`name_lookup/dnsmasq_common.rs`, `stop-dns-rebind`).
- **Why it matters.** wickd's own Host check covers its pages, but every other home device (printers, NAS, cameras) is open to rebinding.
- **Smallest fix.** Default it on, with the local domain allowed.

**WB3-12 (Medium): factory reset erases nothing** (F-10)

- **Evidence.** `jobs/backup/mod.rs:62-70`: it stages each job's defaults in the waiting room. `wickd.json` (password hash, tokens), the journal, backups, usage history, the TLS key, WireGuard keys and leases all stay. This is honest on the page, but not a reset.
- **Smallest fix.** A documented owner-only `wickd reset` that removes the listed stores and returns to first-run.

**WB3-13 (Medium): drift detection compares rule comments only** (B-11, E-11)

- **Evidence.** `programs/nft.rs:700-716` compares sorted comments plus a count. `plan_load` (`:789`) then returns an empty plan.
- **Why it matters.** A changed chain policy or rule body under an unchanged comment is not seen, and Apply cannot put the table back without a settings change.
- **Smallest fix.** Compare the normalised rule bodies (or the `nft -j` structure) of wick's own tables.

### Low

- **WB3-14 (Low): turning the gatekeeper off says nothing about public IPv6 at home** (B-08 note). `gatekeeper/nftables.rs:340-343`: the notice names only the router's doors. NetworkManager's sharing table is `ip` family only, so delegated-prefix devices become reachable.
  - Fix: refuse, or warn, while the IPv6 job hands out public addresses.
- **WB3-15 (Low): the WireGuard port opens for any tunnel-zoned profile, even with no peers or the tunnel down** (J-04, A-04). Subagent-verified at `gatekeeper/nftables.rs:799-804`.
- **WB3-16 (Low): MCP `structuredContent` is not fenced** (D-09). `mcp.rs:493-497,524-527` returns step texts, settings and file lines raw. Only the text content goes through `clean`.
- **WB3-17 (Low, suspected): NetworkManager keyfiles with no secret are written 0644** (`linux.rs:252-254`). Examples: the VLAN profile (`uplink/port.rs`) and an open Wi-Fi uplink (`uplink/wifi_client.rs:427`). NetworkManager's keyfile plugin refuses group- or world-accessible files, so the step fails and is undone (availability, fails safe).
  - Confirm on the board; write keyfiles 0600 always.
- **WB3-18 (Low): the WAN DHCP client keeps NetworkManager's default of sending the host name** (K-03). `rg 'send-hostname'` finds nothing.
  - Fix: set `ipv4.dhcp-send-hostname no` (and the IPv6 equivalent) on uplink profiles wick writes, or let the owner choose.
- **WB3-19 (Low): the login record has time and address but no MAC** (C-06). `server/src/main.rs:171-176`. The self-signed certificate is valid until the year 4096 (EV-05). That is harmless for a pinned fingerprint, but unusual.

## Scorecard

### Build under test

| Field | Value |
|---|---|
| Product version / commit | wickd 0.1.0, `1f297f88aab81b241d826a6aa357a69f20ca8d97` |
| Binary SHA-256 | `eeca9798fbc72bbee8336584453b5fbf2af25137745d296063866ebc9f024482` |
| Judge | security-whitebox |
| Dates (UTC) | 2026-12-01 |
| Environments used | E1 (plus white-box). Network-layer rows are judged from the plan oracle and the code, as section 1.4 allows. |
| Default state tested | yes (simulated board's adopted state) |

### Section 5.2 computation

- **Results:**

  | Pass | Partial | Fail | Unverified | NB | N/A |
  |---|---|---|---|---|---|
  | 84 | 53 | 5 | 6 | 2 (A-07, O-08) | 1 (H-10) |

- **Escalation (section 1.1).** WB3-03 and WB3-04 each let a T4 agent read credentials, which is the Critical outcome. D-10 and F-06 are therefore weighted Critical, not High.
- **Score.** 531.0 of 680 weighted points: **78.1 %**. Without the escalation it is 79.3 %.
- **Coverage.** 148 scored out of 150 (scored plus NB): **98.7 %**.
- **Gate.** Failed: A-01 Partial, A-05 Partial, B-01 Fail, B-02 Fail, D-10 Fail, F-06 Fail.
- **High rows that are Fail or Unverified.** One: M-02 Unverified. That is within the limit of 3.
- **Verdict.** Not acceptable for deployment, because of the gate.

### Per group

| Group | Score | Coverage | Note |
|---|---|---|---|
| A Exposure | 61.5 % | 90 % (A-07 NB) | failed (A-01, A-05 Critical Partial) |
| B Firewall and NAT | 56.0 % | 100 % | failed (B-01, B-02) |
| C Admin UI | 94.8 % | 100 % | |
| D MCP | 84.5 % | 100 % | failed (D-10, escalated) |
| E Change safety | 77.1 % | 100 % | |
| F Secrets | 74.2 % | 100 % | failed (F-06, escalated) |
| G Wi-Fi | 100 % | 100 % | |
| H DNS and DHCP | 89.1 % | 100 % (H-10 N/A) | |
| I Routing and IPv6 | 61.5 % | 100 % | two Unverified (need E2) |
| J WireGuard | 76.3 % | 100 % | |
| K Privacy | 57.7 % | 100 % | |
| L Robustness | 76.7 % | 100 % | |
| M Supply chain | 38.6 % | 100 % | M-02 Unverified offline |
| N Networking correctness | 81.7 % | 100 % | |
| O Operability | 78.6 % | 88.9 % (O-08 NB) | |
| P Code quality | 86.5 % | 100 % | |

### All 151 criteria

Evidence IDs `EV-nn` are in the evidence log above. File paths are under `packages/router/src/jobs/` unless they start with `server/`, `core/`, `packages/` or `scripts/`. Every line reference is `@ 1f297f8`.

| ID | Criterion | Severity | Result | Evidence | Notes |
|---|---|---|---|---|---|
| A-01 | Admin surfaces closed on WAN by default | Critical | Partial | EV-08, EV-15; `server/src/listen.rs:95-133`, `server/src/guard.rs:380-433`, `gatekeeper/mod.rs:980` | wickd itself: bind rule + peer check close WAN sources (white-box, E1). No ruleset rejects WAN input in the default state (gatekeeper off), so SSH that Admin access manages answers the uplink. Partial on Critical (WB3-01). |
| A-02 | Explicit listen addresses for UI and MCP | High | Partial | EV-08; `listen.rs:95-112` | Wildcard, names, foreign and public addresses refused. The allowed set and the peer list are worked out once at start (`main.rs:502-532`); not re-evaluated when addresses change. |
| A-03 | Complete, minimal, documented service inventory | High | Partial | `admin_access/wickd.rs:5-19` (ss listing), gatekeeper page | Applied as High: the Admin access page lists every listener (ss) and the gatekeeper page the doors the uplink reaches, so no listener is undocumented to the owner. No static per-zone inventory; base-OS sshd reachable from WAN in the default state. |
| A-04 | Disabled function means closed port | High | Partial | subagent-verified `gatekeeper/nftables.rs:799-804` | Daemon stop and table removal ride in the same plan for wick's own services; the WireGuard port stays open for any tunnel-zoned profile even without peers (WB3-15). |
| A-05 | IPv6 parity for every exposure rule | Critical | Partial | `name_lookup/forced.rs:76-82`, `guest_network/nftables.rs:207`; every table `inet` | With the gatekeeper on, input/forward/pinholes are inet. Forced DNS is IPv4 only (documented); the guest wall's source check is IPv4 only. Default state has no wick filter for either family. Partial on Critical. |
| A-06 | Guest and community networks isolated | High | Pass | `guest_network/nftables.rs:180-221`; gatekeeper guest zone | Input limited to DHCP/DHCPv6/DNS/needed ICMP, forward to uplink only, private/ULA/link-local dropped, both families (white-box). |
| A-07 | UPnP IGD, PCP and NAT-PMP constrained | Critical* | NB | `door_forwarding/mod.rs:20-22,596` | Not built on purpose; `rg -i 'upnp\|miniupnp\|natpmp'` finds only the 'not planned' text. No listener. |
| A-08 | DNS, DHCP and DHCPv6 never served to WAN | High | Partial | gatekeeper uplink drops 53/67/547; resolver binds the home address | With the gatekeeper on, WAN 53/67/547 refused by the ruleset. In the default state only the bind address protects them (weak host model; white-box). |
| A-09 | No unauthenticated disclosure; debug features off | Medium | Pass | EV-01; `mcp.rs:216-227` behind the guard | Only /login, /style.css, /keep.js answer; no version, no debug routes; MCP initialize needs a token. |
| A-10 | Remote administration opt-in, encrypted, visible | High | Pass | EV-05, EV-08; `tls.rs:77-104` | No WAN listener possible; remote use only via a Tailscale address set in wickd.json by the owner; TLS by default off loopback; Admin access page shows each listen address and why it is allowed. |
| B-01 | Default zone policy baseline | Critical | Fail | EV-15; `gatekeeper/mod.rs:936-980` | Policy itself is good when on (drop policies, invalid drop, scoped accepts), but in the default state the gatekeeper is off and no product ruleset filters WAN input (WB3-01). |
| B-02 | Fail-closed at boot and on load failure | Critical | Fail | `server/src/boot.rs:144-148,250-253`; `helper.rs:294`; `config.rs:495-503`; `wick-apply-kept.service:20-34` | Fail-closed table only when the kept file is unreadable/unloadable. Open boot when: kept file missing, observe mode, helper does not start (wickd.json bad JSON, unknown key, out-of-range tuning, or mode 0640), apply-kept times out; NetworkManager does not require the unit (WB3-02). |
| B-03 | Stateful filtering, invalid-state drop, flood limits | High | Pass | subagent-verified `gatekeeper/nftables.rs` input chain; `hardening.rs` syncookies | ct invalid drop first, established early, SYN limit 25/s burst 50, log limit 10/minute, tcp_syncookies=1 (white-box; applies when on). |
| B-04 | No inbound exposure without an explicit rule; DMZ guarded | High | Pass | EV-11 (DMZ proposal); `door_forwarding/nftables.rs` | No doors by default; DMZ excludes the router's own doors seen at plan time and is high impact. |
| B-05 | Port-forward semantics are correct | Medium | Partial | `gatekeeper/nftables.rs:878` | Validation of ports, protocol, target, overlaps and hairpin is good; the forward accept is an unscoped `ct status dnat accept` (WB3-09). |
| B-06 | NAT behaviour per BCP 127 and BCP 142 | Medium | Partial | `address_sharing/mod.rs:70-82` | Masquerade without random flags; helpers left at kernel default; conntrack timeouts are read and shown, never set (kernel default unreplied UDP 30 s). |
| B-07 | ICMP and ICMPv6 policy, PMTU, MSS | Medium | Partial | `address_sharing/wick_table.rs:203-207` | RFC 4890 types, 1000/s limits (white-box). MSS clamp only in the wick_nat way, not with NetworkManager's sharing way. |
| B-08 | Unsolicited inbound IPv6 dropped | Critical | Pass | subagent-verified pinhole mark and v6 forward rules; IPv6 job needs the guard for public addresses | v6 forward mirrors v4 when on; public IPv6 at home is refused while the guard does not run. Turning the gatekeeper off later is an explicit high-impact change, but its notice omits IPv6 (WB3-14). |
| B-09 | Anti-spoofing and special-purpose addresses | Medium | Pass | `gatekeeper/nftables.rs:737`, `hardening.rs` | RFC 6890 bogon set minus the uplink's own network, IPv6 equivalents, BCP 38 on the way out, fib rp check; rp_filter loose on purpose. |
| B-10 | Every interface in exactly one zone; unknown interfaces restricted | High | Pass | `gatekeeper/mod.rs:28-31,818-821` | Named interface sets; an unlisted interface gets nothing; wg* only in the tunnel zone. |
| B-11 | Atomic, owned, drift-checked ruleset | High | Partial | `programs/nft.rs:627-635,700-716` | One `nft -f` per owned table, no `flush ruleset`. Drift check compares rule comments and a count only; a changed body or policy is missed and the plan is empty. |
| C-01 | Authentication on every non-public endpoint | Critical | Pass | EV-01; `guard.rs:540-588` | Allowlist of three public paths in the guard, before routing. |
| C-02 | CSRF defence on every state-changing request | Critical | Pass | EV-04; `guard.rs:557-565,763-768`; `pages.rs:1176-1182` | Per-session token checked in every POST handler (grep of `csrf_ok`), plus Origin and Sec-Fetch-Site in the guard; login form has its own token. |
| C-03 | Method and content-type discipline | High | Pass | EV-04 | TRACE/OPTIONS/PUT/DELETE/PATCH 405; override header ignored; text/plain and multipart 415; GET `?add=` only pre-fills. |
| C-04 | Session token quality and cookie attributes | High | Pass | EV-05; `guard.rs:801-811,1087-1093` | 256-bit urandom ids, fresh at login; HttpOnly, SameSite=Strict, Path=/; over TLS `__Host-` and Secure. |
| C-05 | Session lifetime, logout and invalidation | High | Pass | `guard.rs:575-588,813-834`; `account.rs:117-148` | Idle 30 min, absolute 12 h, server-side logout, other sessions end on password change, sign out everywhere. |
| C-06 | Brute-force resistance without owner lockout; login attempt record | High | Partial | EV-06; `guard.rs:770-812` | Per-address pause after 5, doubling; global 20/min; counted before hashing; one hash at a time. The login record has time and address but no MAC. |
| C-07 | Context-correct output encoding | Critical | Pass | EV-12; `html.rs:37-50,608-650`; CSP | One escaping renderer, markdown escapes text and drops unsafe schemes, strict CSP without inline script. |
| C-08 | Browser hardening headers | Medium | Pass | EV-01, EV-05; `guard.rs:1035-1054` | CSP (no unsafe-inline, object-src/base-uri/frame-ancestors none), nosniff, no-referrer, XFO DENY, HSTS on TLS; on refusals too. |
| C-09 | Host header allowlist against DNS rebinding | High | Pass | EV-02 | Foreign Host 421 on both surfaces, absolute-form 421, duplicate Host 400, `localhost` only from loopback. |
| C-10 | Cross-origin policy: CORS, WebSocket and SSE | High | Pass | EV-02 | No CORS headers; no WebSocket or SSE; GET /mcp refused. |
| C-11 | Transport security for admin | High* | Pass | EV-05; `tls.rs` | Applied as High (remote use over Tailscale exists). TLS on by default off loopback, TLS 1.2/1.3 only (1.1 refused), per-device P-256 key 0600, fingerprint printed; CPU feature check refuses TLS rather than crashing. |
| C-12 | Re-authentication for high-impact actions | Medium | Partial | `pages.rs:836-870`; `account.rs:117-200`; `new_end.rs:106` | Password re-asked for password change, token creation, high-impact apply/approve and the new-end config. Not for backup save/restore or factory reset (low impact). |
| C-13 | No hidden accounts or alternate authentication paths | Critical | Pass | EV-13; `guard.rs:540-588` | One password, named tokens; `--dev` refused with the Linux machine and left out of the board build. |
| C-14 | File and path handling | High | Pass | EV-01; `backups.rs`, BackupName | Static files compiled in; file names built from validated ids; traversal probes 303/401. |
| C-15 | Errors without internals | Medium | Partial | `linux.rs:226-230`; MCP look `why` | No stack traces; MCP schema errors go to the journal only. Failure sentences shown to the owner and to agents include file paths and the first stderr lines. |
| D-01 | Authentication on every MCP request; token only in a header | Critical | Pass | EV-02 | 401 for missing/empty/wrong/cookie; 400 for query token; GET/DELETE refused. |
| D-02 | Origin validation on the MCP endpoint | Critical | Pass | EV-02 | Foreign and null Origin 403 before dispatch; own origin allowed. |
| D-03 | Token and session-identifier properties | High | Partial | `secrets.rs:48-56`; `guard.rs:690-724`; `account.rs:151-221` | 256-bit, Argon2id hashed, verified by the library, scoped, listed, revocable, shown once; no sessions. No optional expiry. |
| D-04 | Least agency: minimal tools, scoped grants, honest annotations | High | Pass | EV-02 tools/list per scope; `mcp.rs:240-257,375-379` | Five tools, three scopes enforced server-side, audited refusals. |
| D-05 | Strict tool input schemas with validation parity | High | Pass | EV-03; `mcp.rs:313-333` | additionalProperties false and deny_unknown_fields; values go through the same form validators. |
| D-06 | One change pipeline, no MCP-only path | Critical | Pass | `mcp.rs:462-618` calls `Lifecycle::propose/apply/keep/undo` | No command or file write in MCP handlers. |
| D-07 | Human approval for high-impact changes | Critical | Pass | EV-11; `lifecycle.rs:799-845,929-935` | High-impact plans wait for the owner's approval (with re-auth); agents keep only their own low-impact changes. Restore and factory reset only stage proposals. See WB3-04/05 for disclosure, which D-07 does not cover. |
| D-08 | No self-escalation | Critical | Pass | `config.rs:377-392`; `account.rs:10-20` | Tokens, scopes, autonomy, keep window and audit settings live in wickd.json, which no tool or restore writes. |
| D-09 | Untrusted data in tool output is fenced | High | Partial | `text.rs`; `mcp.rs:493-497,524-527` | Text output cleaned and capped; structuredContent of propose (steps, settings, file lines) is raw. |
| D-10 | No disclosure of secrets or personal data beyond scope | Critical (escalated) | Fail | EV-09, EV-10; `screen.rs:288-322`; `backup/gpg.rs:71-99`, `backup/mod.rs:836-846` | Escalated from High by the chain WB3-03 + WB3-04 (a T4 agent reads credentials). Plan scope sees the old Wi-Fi passphrase in clear; apply scope exports every secret sealed with its own passphrase; read scope sees devices and, once an agent turns it on, connections. |
| D-11 | No SSRF, no token passthrough, bounded diagnostics | High | Pass | `programs/iputils.rs:30-45`; `gatekeeper/rules.rs:415-440` | Diagnostics use `--` and bounded counts; list URLs are https host names only; no token forwarding. |
| D-12 | JSON-RPC and transport robustness | High | Pass | EV-03 | All malformed bodies give JSON-RPC/HTTP errors; depth limited; 413 before buffering; notifications do nothing. |
| D-13 | Rate limits, timeouts and cancellation | Medium | Pass | `guard.rs:662-688,700-724`; `lifecycle.rs:799-845` | Per-address and per-token budgets, command time limit, one change in flight, web::block runs to completion. |
| D-14 | Per-call audit with identity | High | Pass | EV-16; `mcp.rs:367-418` | Every tools/call (refusals and schema errors too) journaled with token name, address, job/plan, keys and outcome, before the reply. |
| E-01 | Check is side-effect free and complete | High | Pass | `lifecycle.rs:641-676` | Propose reads only; problems block plans. |
| E-02 | The plan is exact and complete; secrets redacted | High | Partial | EV-09; `screen.rs:288-322` | Commands are exact and the executor runs the stored plan; the 'What changes' diff shows old secret lines (WB3-03). |
| E-03 | Plan binding and concurrency | High | Pass | `lifecycle.rs:87,652,799-830` | 128-bit ids, bound to the proposing token, 15-min lifetime, other plans dropped after any apply, one change in flight. |
| E-04 | Atomic apply with ordered, compensating rollback | Critical | Pass | `applier.rs:1-48`; `lifecycle.rs:880-925` | Undo record before each command, stop at first failure, newest-first undo, panic recovery from the record; handover steps undone under their own way. |
| E-05 | Confirm-or-rollback semantics | Critical | Pass | `lifecycle.rs:929-1060`; `applier.rs` recover; monotonic `main.rs:152-154` | Keep window 30-600 s, monotonic clock, separate keep request, pending record survives crash and is undone at start. |
| E-06 | Rollback fidelity and drift detection | High | Partial | `applier.rs:1-30` | Files and undo commands restored (private files back 0600, WB2-06 fixed); no post-undo comparison against a snapshot. |
| E-07 | Lock-out detection in the plan | High | Partial | `rg -il 'lock_out'` hits gatekeeper and home bridge only | Gatekeeper and bridge plans warn; nothing maps the requesting client's path to the change set. |
| E-08 | Atomic persistence and power-loss safety | High | Partial | `files.rs:20-39`; `config.rs:492-503` | Write-fsync-rename-fsync dir; an unreadable job file is left out. A bad or 0640 wickd.json stops the helper and so the boot firewall (WB3-02). |
| E-09 | Audit record content | Medium | Pass | EV-16 | UTC, actor, address, plan id, outcome, refusals. |
| E-10 | Audit integrity and permanence | High | Partial | `journal.rs:240-254`; `helper.rs:125-137` | Keyed chain, no control to clear, flood cannot push out change lines in wickd's journal. The helper journals every root action as a no-change line, so a flood drops them; the key sits beside the journal in a wick-owned folder (WB3-07). |
| E-11 | Idempotent apply and reconciliation | Medium | Partial | `programs/nft.rs:700-716,789` | Empty plan when running equals kept, but 'equal' is judged by rule comments. |
| F-01 | No universal default credentials; first-run credentialing | Critical | Pass | `config.rs:489-494`; EV-01 | No default password; login impossible and MCP refused until set. |
| F-02 | Admin password policy | High | Partial | `secrets.rs:146-174` | 15-256 chars, no composition rules, change needs the current one; blocklist of nine words; no context words (SSID, host name), no strength indicator. |
| F-03 | Password storage | High | Pass | `secrets.rs:130-142` | Argon2id (m=19456, t=2, p=1), 16-byte salt, PHC string, library verify. |
| F-04 | Secrets at rest: location, ownership, permissions | High | Pass | `linux.rs:252-254`; `files.rs:20`; `tls.rs:126` | Marked secrets 0600 (hostapd, keyfiles with keys, DDNS, PPPoE), wickd.json 0600 enforced, TLS key and journal key 0600 (white-box). |
| F-05 | No hard-coded secrets; unique per-device keys | Critical | Pass | EV-17 | No PEM keys in tree or history (171 commits); TLS key made on first start from the OS random source. |
| F-06 | Secrets write-only through every output channel | Critical (escalated) | Fail | EV-09; `screen.rs:288-322`; `mcp.rs:524-527,566-571` | Escalated with D-10. Old Wi-Fi/RADIUS/PSK/DDNS/new-end secrets appear in plan diffs on pages and MCP. |
| F-07 | Secrets never on command lines or in child environments | High | Pass | `core/src/reach.rs:211-227`; `gpg.rs` passphrase-file | Plans with a secret on argv are refused; env cleared. |
| F-08 | Backup confidentiality and safe restore | High | Partial | `gpg.rs:62-99`; `archive.rs`; `backup/mod.rs:40-70` | AES-256 sealed or secrets stripped; strict archive parser; restore only stages. An agent may seal a copy with its own passphrase and read it (WB3-04); S2K not pinned; no re-auth. |
| F-09 | Randomness and constant-time comparison | High | Pass | `secrets.rs:39-56,125-127` | urandom for every security value; subtle ct_eq for CSRF; Argon2 verify for tokens and password. |
| F-10 | Factory reset and credential rotation | Medium | Partial | `backup/mod.rs:62-70` | Credentials can each be rotated; factory reset only stages defaults and erases nothing (documented on the page). |
| G-01 | No WEP, TKIP or open private networks | Critical | Pass | subagent-verified `hostapd.rs:865-882` | No such choice in the Security enum; always wpa=2 + CCMP; only the guest may be open. |
| G-02 | WPA3-SAE with PMF and hash-to-element | High | Pass | `hostapd.rs:874-876` | ieee80211w 1/2, sae_pwe=2, sae_require_mfp=1 in transition. |
| G-03 | Transition mode handled honestly | Medium | Pass | `wireless_network/mod.rs:532-533`; `hostapd.rs:876` | Choice text says WPA2 can be forced; WPA3-only sets transition_disable. |
| G-04 | SSID and passphrase validation; no configuration injection | Critical | Pass | subagent-verified `wireless_network/mod.rs:134-142`, `wpa.rs:74-86` | SSID 1-32 bytes, no control chars; passphrase 8-63 printable; RADIUS secret 16-128 printable. |
| G-05 | Default SSID and passphrase | Medium | Pass | EV-15 (wireless look) | No Wi-Fi is configured by wick before the owner; an empty name or password is refused. |
| G-06 | WPS | High | Pass | `rg wps_ hostapd.rs` | No wps_* line is ever written (hostapd default off). |
| G-07 | Client isolation on guest networks | High | Pass | `hostapd.rs:821` | Guest ap_isolate on by default; bridge wall. |
| G-08 | Wireless stack patch posture | Medium | Pass | `hostapd.rs:382-402` | hostapd version checked against a fixed minimum; KRACK workaround offered. |
| H-01 | Spoofing resistance of the DNS forwarder | High | Pass | `rg query-port` finds nothing | dnsmasq (external) with random ports; no port pinned. |
| H-02 | DNS rebinding protection | High | Partial | EV-11 (name-lookup look) | `stop-dns-rebind` exists (`name_lookup/dnsmasq_common.rs`) but is off by default. |
| H-03 | DNSSEC and EDNS transparency | Medium | Pass | `name_lookup/dnsmasq_common.rs` | dnsmasq forwards DNSSEC; validation optional. |
| H-04 | Local names stay local | Medium | Partial | `name_lookup/upstream.rs` | domain-needed and bogus-priv only with wick's name-lookup dnsmasq; NetworkManager's default instance lacks them. |
| H-05 | DNS message parsing robustness | High | Pass | `probe.rs:190-210` | Parsing is dnsmasq's; the product's own probe parser checks length first. |
| H-06 | Ad-block list pipeline | Medium | Pass | subagent-verified `blocklist/dnsmasq_hosts.rs:460,498` | HTTPS, size cap, DomainName parse, atomic write, allowlist first. |
| H-07 | DHCP input handling and lease validation | High | Pass | `devices/mod.rs:216-217`; `dnsmasq.rs:533` | Names stripped and capped; static leases typed and checked. |
| H-08 | Name registration cannot hijack names | High | Pass | `name_lookup/mod.rs:524`; `dnsmasq.rs` wpad ignore | Admin names refused as local names; wpad ignored; local names single-label. |
| H-09 | DNS settings delivered to clients | Low | Pass | `address_pool/options.rs` | Router or owner-set DNS in option 6 and RDNSS. |
| H-10 | Captive portal signalling | Low* | N/A | `rg -il captive` (curl probe, diagnostics and guest text only) | No guest portal exists, so the condition does not occur. |
| I-01 | IPv6 CE forwarding gates | Medium | Unverified | needs E2 | Not judged from code alone. |
| I-02 | Delegated prefix handling and renumbering | Medium | Unverified | needs E2 | Not judged from code alone. |
| I-03 | WAN-side routing protocol and RA hygiene | Medium | Partial | `hardening.rs` | Redirects off; accept_ra left to NetworkManager. |
| I-04 | Static route validation | Medium | Partial | `road_map/mod.rs`, Cidr::parse | Canonical prefixes enforced; on-link next-hop and default-route override warning not verified. |
| I-05 | Policy routing hygiene | Medium | Pass | subagent-verified road_rules mask checks | Priorities and marks masked away from wick's and other programs' bits. |
| I-06 | Kernel network hardening | Medium | Partial | `hardening.rs` | Redirects, source route, martians, syncookies set; rp_filter loose everywhere, never strict on single-homed links. |
| I-07 | MTU and fragmentation handling | Low | Pass | uplink MTU parameter; MSS clamp | Bounded MTU; clamp follows route MTU. |
| J-01 | Key generation, storage and export | High | Partial | `programs/od.rs`; `wireguard_nm.rs:745-748`; `new_end.rs:99-178` | urandom keys, 0600 keyfile, never on argv, phone config once behind re-auth; but plan diffs can show a waiting end's keys (WB3-03). |
| J-02 | AllowedIPs correctness | High | Pass | subagent-verified `wireguard_nm.rs:886-934` | Canonical, no overlaps, reserved ranges refused, wide ranges need the owner's switch. |
| J-03 | Tunnel interface zoning | High | Pass | `gatekeeper/mod.rs:28-31` | wg* only in tunnel zone; admin over tunnel a separate list. |
| J-04 | Listener exposure | Medium | Partial | `gatekeeper/nftables.rs:799-804` | Port opened per tunnel-zoned profile regardless of peers. |
| J-05 | No leaks when a tunnel is down | Medium* | Unverified | needs E2 | Tailscale exit-node failure behaviour not tested. |
| K-01 | Data inventory and retention | Medium | Partial | usage history 13 months, journal 30 days | Retention exists per store; no single data inventory. |
| K-02 | DNS and traffic history minimised | Medium | Partial | EV-10 | No DNS query log; the connection list is off by default but an agent can turn it on alone (WB3-08). |
| K-03 | No undisclosed outbound traffic | High | Partial | `rg send-hostname` finds nothing | Outbound probes, lists, DDNS and apt only when the owner turns them on; the WAN DHCP client keeps NetworkManager's default of sending the host name. |
| K-04 | MAC randomisation awareness | Medium | Pass | `devices/mod.rs:132`; `access_rules/mod.rs:504` | Locally administered MACs marked; bypass written on the page. |
| K-05 | User-initiated deletion | Medium | Partial | subagent-verified | No erase control for the usage history. |
| L-01 | Body, header and JSON limits | High | Pass | EV-03 | 413 for 10 MB plain and chunked, serde depth limit, 64 KiB default. |
| L-02 | Slow clients and connection caps | High | Pass | EV-07 | Header 408 at 3 s, body 408 at 5 s, per-address cap, CL+TE refused. |
| L-03 | Child-process bounds and timeouts | Medium | Pass | `linux.rs:209-232` | Time limit with kill, output cap, helper concurrency cap. |
| L-04 | Diagnostics bounded | Medium | Partial | `programs/iputils.rs` | Counts and time bounded; broadcast and multicast targets not shown to be refused. |
| L-05 | Bounded in-memory state | Medium | Pass | `guard.rs:129,662-688`; `lifecycle.rs:668-672` | Sessions, plans, tokens and rate buckets capped. |
| L-06 | Fail closed and survive handler failure | High | Partial | Cargo.toml `panic = unwind`; `lifecycle.rs:893-920` | Panics end one request or are undone; but the firewall's boot path fails open when the helper cannot start (WB3-02). |
| L-07 | Restart and supervision without disruption | High | Partial | units `Restart=on-failure` | wickd restart leaves tables; supervision of hostapd/dnsmasq not shown; helper restart limit can give up. |
| L-08 | Clock without RTC; monotonic timers; time sync | Medium | Partial | `main.rs:152-154`; `schedule.rs:16-23` | Monotonic timers; schedules wait for a synced clock; no NTS. |
| L-09 | WAN outage resilience | Medium | Pass | white-box | No admin path waits on WAN. |
| M-01 | Dependency inventory and provenance | Medium | Partial | Cargo.lock (164 packages), `deny.toml` sources | crates.io only, each direct dependency explained; no SBOM; CI action and tool installs not version-pinned. |
| M-02 | Vulnerable dependency gate | High | Unverified | `cargo deny`/`cargo audit` absent, no advisory DB | Gate exists in CI (`deny.toml`, `check.yml`) but could not be run offline. |
| M-03 | Unsafe code and FFI inventory | Medium | Pass | `Cargo.toml` lints; `rg unsafe` | forbid(unsafe_code); graviola's assembly named; no C. |
| M-04 | Reproducible build and pinned toolchain | Medium | Partial | `scripts/check.sh` RUST_VERSION; `--locked` | Pinned and locked; two builds not compared. |
| M-05 | Signed artefacts and build provenance | Medium | Fail | no release pipeline | No signing, no provenance. |
| M-06 | Update authenticity and rollback | High | Partial | `software/apt.rs:147-170` | apt with signatures forced; wickd itself is copied by hand with no verification or rollback. |
| M-07 | Vulnerability disclosure and support policy | Medium | Partial | `SECURITY.md`; System page version | Policy with owner TODOs; no out-of-date notice. |
| M-08 | External tool resolution and versions | Medium | Partial | `linux.rs:60,213` | Fixed PATH; hostapd version checked; others not. |
| N-01 | IP address parsing | High | Pass | std::net types | std parser rejects octal-looking and short forms. |
| N-02 | CIDR arithmetic | High | Pass | `net.rs` Cidr::parse / is_network | Host bits refused; bounds checked. |
| N-03 | Longest-prefix match | Medium | Unverified | not reviewed | No product explanation of route choice found to compare. |
| N-04 | Overlap and conflict detection | High | Partial | `address_sharing/mod.rs:370-381` | Doors, WireGuard and subnets checked; 1:1 NAT not against the WAN address or doors (WB3-10). |
| N-05 | Port and protocol ranges | Medium | Pass | `parse_port`, Protocol | 1-65535, fixed protocol set. |
| N-06 | Identifier validation | Medium | Pass | DomainName, HostName, Mac | Label and length limits typed. |
| N-07 | Interface names cannot traverse paths | High | Pass | `core/src/reach.rs:267-274`; `net.rs` is_interface_name | One name, no `/`, `.`, `..` or leading `-`. |
| N-08 | Time and schedule arithmetic | Medium | Unverified | needs E2 | DST behaviour not tested. |
| N-09 | Property tests and fuzzing | Medium | Partial | `rg proptest\|fuzz` finds nothing | Golden and hostile-value tests; no fuzz or property tests. |
| O-01 | Health checks | Medium | Pass | `health_checks/mod.rs:9-20,720` | Uplink-bound probes with up/down hysteresis. |
| O-02 | Failover behaviour | Medium | Partial | `rg conntrack load_balancing` finds nothing | No conntrack flush for the failed uplink. |
| O-03 | Load balancing | Medium | Pass | `load_balancing/route_metric.rs:77` | Per-flow multipath; masquerade per egress; rp_filter loose. |
| O-04 | Logs and security events | Medium | Partial | journal; `nft::READ_DROP_LOG` | UTC, injection-safe, rotation; no rebinding events, no notifications. |
| O-05 | Status information for the owner | Low | Pass | System page shows `wickd 0.1.0 (commit 1f297f88aab8)` | Version, firewall, listeners, logins, devices. |
| O-06 | SQM and CAKE | Low | Pass | `traffic_shaping/cake.rs` | Typed rates, ingress via ifb, cake needed. |
| O-07 | Dynamic DNS | Medium | Partial | `hosting/nm_dnsmasq_curl.rs` | https only, token 0600; old token shown in diffs (WB3-03). |
| O-08 | Reverse proxy and local hosting | High | NB | `hosting/mod.rs:483-484` | Not built (caddy/nginx 'later'); no proxy listener. |
| O-09 | Schedules and access restrictions enforcement | Medium | Pass | `access_rules/mod.rs:21-25,504-506` | inet table, bypasses written on the page. |
| P-01 | No shell | Critical | Pass | `rg 'Command::new\|Process::new'` -> `linux.rs:212` only | argv only; build.rs runs git. |
| P-02 | No argument injection | Critical | Pass | `core/src/reach.rs:229-274` | Free words never start with '-'; `--` before targets. |
| P-03 | Generated configuration rendered safely | Critical | Pass | subagents A and B; `nft.rs:603-607`; `keyfile.rs:78-108` | Typed values; no injection path found in any renderer. |
| P-04 | No panics or overflow on external input | High | Partial | EV-14 (clippy: 176 arithmetic, 63 indexing, 44 slicing) | unwrap/expect denied; overflow-checks off in release; indexing mostly length-guarded. |
| P-05 | Privilege separation and least privilege | High | Partial | `server/src/helper.rs`; units | wickd unprivileged and sandboxed; but the root helper can be made to give root (WB3-05) and to read any file (WB3-06). |
| P-06 | Service and OS hardening | Medium | Partial | `server/systemd/*.service` | wickd and boot units strongly sandboxed; the helper has no SystemCallFilter, PrivateDevices or ProtectKernelTunables, holds DAC_OVERRIDE and DAC_READ_SEARCH, and may write /etc/systemd/system, sshd_config.d and rsyslog.d. |
| P-07 | Typed domain model | Medium | Pass | net.rs, sshd.rs, keyfile.rs | Validated newtypes feed renderers; the helper re-checks shapes. |
| P-08 | Command failures are never silent | High | Pass | `linux.rs:226-230`; applier | Exit status and stderr checked; failure undoes. |
| P-09 | Test evidence for the dangerous paths | Medium | Partial | EV-14 (1,337 pass) | Auth, CSRF, MCP, validators, renderers, rollback tested; no namespace network tests, no fuzzing. |
| P-10 | Auditability and minimal code | Low | Pass | guard.rs, mcp.rs, lifecycle.rs, helper.rs, reach.rs, linux.rs, applier.rs | Security code in few named files; --dev left out of the board build. |

## New attack surface review

Each item below was read in the code at `1f297f8`. Where a sub-review supplied the first pass, I re-read the lines cited.

### The root helper (`server/src/helper.rs`, `packages/router/src/linux.rs`, `core/src/reach.rs`, `server/systemd/wick-helper.service`)

**What holds:**

- The helper never takes a declaration from wickd. It finds the way in its compiled-in list (`helper.rs:89-101`).
- It re-checks every look and command against that way (`machine.rs:94-106`).
- It runs argv only, with `env_clear`, a fixed `PATH` and a time and size limit (`linux.rs:209-232`).
- `*` matches one name of `[A-Za-z0-9._@-]` and never `.` or `..` (`reach.rs:267-274`). `?` and `…` words can never start with `-` (`reach.rs:248-252`).
- Files are written to `<path>.wick-new` with `create_new`, then renamed, so a symlink planted at the final name is replaced, not followed (`linux.rs:404-428`).
- The socket is 0660, group `wick`, in a root-owned 0755 runtime folder. A non-socket file at the path is never replaced (`helper.rs:342-361`).
- Concurrency is capped (`helper.rs:308-314`). Requests are one JSON line with `deny_unknown_fields` (`linux.rs:74-101`).

**What does not hold:**

- **The declaring way is self-named.** wickd may ask as any compiled-in way, so the effective allow-list is the union of every way's declarations. That union includes root's SSH key folder, sshd and rsyslog drop-ins, `/etc/systemd/system/wick-schedule-*`, NetworkManager's dnsmasq folder, every NetworkManager keyfile, and `apt-get install … …`. The content checks are deny-lists or prefix checks, and they leave gaps: WB3-05.
- **Reads follow symlinks** in wick-owned folders, and nft `include` echoes files: WB3-06.
- **The helper's own journal** can be emptied of root's actions, and wick sets its limits: WB3-07.
- **Unit hardening.** The helper unit has `ProtectSystem=strict` with an exact `ReadWritePaths=` list (tested equal to the declarations), `NoNewPrivileges`, `PrivateTmp`, `ProtectHome` and a six-capability bounding set. It has no `SystemCallFilter`, `PrivateDevices`, `ProtectKernelTunables` or `MemoryDenyWriteExecute`, and its writable list includes `/etc/systemd/system`, `/etc/ssh/sshd_config.d`, `/etc/ssh/wick-keys` and `/etc/rsyslog.d`. `wickd.service` and both boot units are well sandboxed: no capabilities, a syscall filter, `MemoryDenyWriteExecute`, `ProtectKernel*`, and `RestrictAddressFamilies` (boot units `AF_UNIX` only).

### The handover seam (`jobs/address_pool/handover.rs`, `packages/router/src/applier.rs:40-48,260-363`)

- A handover is one high-impact step. It runs under the joining way's declaration, which names both sides' files and commands. Steps that name the leaving way run and are undone with that way's declaration (`applier.rs:271-279,363`).
- The pending record keeps the way id per step, and `recover` finds both ways again through `registry::find_way` (`applier.rs:326-340`). A record naming an unknown way is set aside and apply is blocked.
- The helper re-checks each recovered command again, so a tampered record (it lives in wick-owned `/var/lib/wick`) cannot widen what runs.
- **Tailscale.**
  - The only Tailscale change is `tailscale set …`, rated high (`tunnel/tailscale.rs:60-64`).
  - Its way's `stop` is empty (`:265-267`).
  - No `down`, `logout` or `systemctl` on `tailscaled` exists in any declaration (`rg 'tailscale.*(down|logout)|tailscaled'` over the `changes` lists).
  - The README names a test that fails if a handover touches Tailscale.

  **Verdict on the seam: sound.**

### New generators and inputs (sub-review A, lines re-read)

- **hostapd.**
  - SSID: 1 to 32 bytes, no control characters, written as `ssid=`. Passphrase: 8 to 63 printable characters. RADIUS secret: 16 to 128 printable characters.
  - Second BSS: guest open only when chosen, `ap_isolate` on.
  - 802.11r is FT-PSK with `ft_psk_generate_local=1`, no r0kh/r1kh lists, and refused with WPA3-only or Enterprise.
  - No `wps_*` lines. Secrets are marked, so the file is 0600. Version gate for the WPA3 lines.
  - **No injection.**
- **NetworkManager keyfiles.**
  - The renderer refuses control characters, `[`/`]` in groups and `=` in keys. Values are escaped.
  - The PPPoE password is printable, at most 128 characters, and the file is marked secret (0600). VLAN ids are 0 to 4094.
  - WireGuard keys live only in the keyfile, marked secret.
  - Keyfiles with no secret are written 0644 (WB3-17).
- **dnsmasq drop-ins.**
  - DHCP options come from a fixed set (router, dns, domain, ntp, tftp, boot); no numeric options.
  - `nftset=` and per-domain `server=` lines are built from `DomainName` and address types. DNSSEC anchors are constants. Fixed leases are `Mac,Ipv4,HostName`.
  - **No generator emits a line from free text.** The weakness is in the helper's check (WB3-05).
- **nftables (sub-review B, lines re-read).**
  - Every value is typed: `IfName` (always quoted), `Label`, `Ports`, `Cidr`, `Mac`. Comments lose `"`, `\` and control characters (`programs/nft.rs:603-607`).
  - Downloaded IP lists from an owner-named `https://` host (no IP literal, port, query or userinfo; `gatekeeper/rules.rs:415-440`) are fetched with `--disable --proto =https --tlsv1.2 --fail` and a size and time cap. One bad line refuses the whole list (`rules.rs:521-538`).
  - Forward rules, the marks chain (`meta mark & 0xf8ffffff`, clear of Tailscale's `0x00ff0000`), forced DNS (IPv4 home only) and IPv6 pinholes (a ct mark) are all typed.
  - Weak points: 1:1 NAT (WB3-10) and the unscoped `ct status dnat accept` (WB3-09).
- **rsyslog and sshd drop-ins.**
  - rsyslog: only `*.* action(type="omfwd" …)` lines with exactly two of `()$\``. I found no way to load a module or run `omprog`.
  - sshd: the key list and drop-in are typed and refuse `root` in wickd. The helper lets `root` and any `AuthorizedKeysFile` path through: WB3-05.
- **WireGuard phone config.**
  - Generated from `/dev/urandom` (`programs/od.rs`), written root 0600 to `/run/wick-tunnel/new-end.conf`.
  - Shown once on an owner-only route with re-auth, CSRF and `no-store`. The QR SVG is drawn fresh per request, and the file is removed after showing (`server/src/new_end.rs:99-178`).
  - Not in the journal or in backups.
  - **But** plan diffs can show it to a plan-scope agent (WB3-03).
- **WoL and usage snapshot through the helper.** `wickd wake ? ?` and `wickd usage-snapshot ?` run as root.
  - Both dispatch before any settings load (`server/src/main.rs:258-264`).
  - Wake takes a parsed MAC and an IPv4 address, and sends one fixed 102-byte UDP packet to port 9. Any unicast IPv4 with an odd last octet is accepted, which is minor.
  - The snapshot writes `/var/lib/wick/usage/history` with create-new plus rename.
  - **No escalation found.**
- **Conntrack list.** Read live, never stored, capped at 500 rows, off by default. An agent can turn it on (WB3-08).
- **Factory reset.** Only stages defaults (WB3-12).
- **TLS.**
  - rustls with the graviola provider, TLS 1.2 and 1.3 only (EV-05).
  - A per-device P-256 key from the OS source, written 0600 with `write_private` (`tls.rs:120-131`). Fingerprint printed and journaled.
  - Cookies `__Host-`/`__Secure-` with Secure, HttpOnly and SameSite=Strict. HSTS one year on every answer, refusals included.
  - The CPU-feature check (`tls.rs:201-235`) refuses TLS with a clear sentence rather than crashing.
  - Note: `tls: off` is allowed on any listener. It is the owner's explicit choice, so this is acceptable.

## Round-2 re-check (WB2-01 to WB2-21)

| ID | Round-2 finding | Status | Evidence |
|---|---|---|---|
| WB2-01 | No firewall in default state; boot not fail-closed | Partly fixed | Boot stage 1 now runs `Before=network-pre.target` and loads a fail-closed table when the kept file will not load (`boot.rs:244-275`). Still open: default state (WB3-01); missing file, observe mode, helper failure (WB3-02). |
| WB2-02 | Home-address listener answers from the uplink | Fixed | Peer check closes non-home, non-Tailscale sources at accept (`guard.rs:380-433`, `listen.rs:115-133`). A spoofed home source cannot complete a handshake. |
| WB2-03 | Restore hides content and next boot applies it | Fixed | Restore writes only `/etc/wick/restored/` (the waiting room), which boot never reads; each job goes through its own plan (`backup/mod.rs:40-70`). |
| WB2-04 | No privilege separation | Partly fixed | Root helper plus unprivileged sandboxed wickd. The helper can still be made to give root and read any file (WB3-05, WB3-06). |
| WB2-05 | No TLS | Fixed | EV-05; `tls.rs`. |
| WB2-06 | Undo restores a removed secret world-readable | Fixed | The applier keeps owner-only for private files and removals of unknown mode (`applier.rs:13-17`; `machine.rs:83-90` `is_private`). |
| WB2-07 | Look holds the lifecycle lock | Fixed (white-box) | Looks run outside the lock and are handed in (`main.rs:137-224` (`LookTurn`, `look_first`), `mcp.rs:425-428`, `lifecycle.rs:645-649`). |
| WB2-08 | Request bodies never timed out | Fixed | EV-07 (408 at 5 s); `guard.rs:1002-1016`. |
| WB2-09 | Plans not bound to the proposing token | Fixed | `lifecycle.rs:817` (`same_token_as`), keep and undo too (`:931`, `:1009`). |
| WB2-10 | Audit can be rolled away; unkeyed chain | Fixed for wickd's journal | Keyed BLAKE2b, retention floor, change lines never dropped (`journal.rs:27-50,234-254`). New gap in the helper journal: WB3-07. |
| WB2-11 | Every wg* interface trusted | Fixed | wg* only in the tunnel zone, unlisted ones shut out, admin over tunnel a separate list (`gatekeeper/mod.rs:28-31,818-821`); EV-15 `admin_tunnels: tailscale0`. |
| WB2-12 | No anti-spoofing or kernel hardening | Fixed | Bogon sets, BCP 38, fib check, sysctl drop-in (`gatekeeper/hardening.rs`, `nftables.rs:737`). rp_filter is loose on purpose. |
| WB2-13 | Local names shadow admin names | Fixed | `name_lookup/mod.rs:524` against `/run/wick/admin-names`; local names single-label (EV-11). |
| WB2-14 | Schedule approvals bind shapes, not content | Fixed | Approvals keep a hash of written content (`server/src/schedule.rs:30-37`). |
| WB2-15 | Wi-Fi hardening gaps | Fixed | `transition_disable`, PMF in both ways, version gate, KRACK option (`hostapd.rs:382-402,874-876`; `nm_hotspot.rs:16`). |
| WB2-16 | No supply-chain gates; simulator in the board build | Partly fixed | CI, `deny.toml`, pinned toolchain, SECURITY.md, `simulated` feature left out of the board build. No signing; advisory check not runnable offline (M-02 Unverified, M-05 Fail). |
| WB2-17 | Backup allowance covers wickd.json | Fixed | Reads list job files by name (`backup/mod.rs:177-205`); the `/etc/wick/*.json` pattern is test-only (`:1253`). |
| WB2-18 | Wrong-token pauses not journaled; one token budget | Fixed | `guard.rs:645-648` (journaled when a pause starts); `per_token` map keyed by name (`:700-724`). |
| WB2-19 | Probes have no total deadline | Fixed | `probe.rs:50-56` (one deadline per probe). |
| WB2-20 | Real host name in fixtures | Fixed | Commit `6da6de5` replaced it; `fixtures/board/hostname.txt` is now a neutral stand-in (value not repeated). |
| WB2-21 | DMZ "own doors" read before services listen | Fixed | Boot loads the kept table file worked out while wickd listened (`boot.rs:12-16`), not a new plan. |

## Could not test, and why

- **E2 and E3 (lab namespaces, the board).** Nothing is applied for real here, so the following are judged from code and the plan oracle only, or left Unverified:
  - packet-level firewall behaviour, NAT timeouts, rogue RAs, IPv6 forwarding gates (I-01, I-02), tunnel leak behaviour (J-05) and DST behaviour of schedules (N-08);
  - boot ordering with systemd;
  - NetworkManager's keyfile permission check (WB3-17);
  - the base OS's `PermitRootLogin` default and whether sshd is installed (WB3-05 path 1).
- **dnsmasq's handling of `key = value`** (WB3-05 path 3) and **apt's handling of a local `.deb` with `--only-upgrade`** (path 4). Neither program is on this Mac, and installs are not allowed. These are reasoned from the programs' documented behaviour and marked suspected. Paths 1, 2 and 5 do not depend on them.
- **The helper as root.** Running `wickd helper` needs root and a `wick` group. The rules forbid touching the real machine, so the symlink read (WB3-06) is verified in code only. `std::fs::File::open` follows symlinks by definition.
- **The backup export end to end** (WB3-04). The simulated machine's backup way reads the fixed `/etc/wick`, which the rules forbid creating, so the sealed copy could not be made. The path is code-verified.
- **Supply chain.** No `cargo-audit`, no `cargo-deny`, and no RustSec database offline, so M-02 is Unverified.
- **Reproducible builds** (M-04). Two clean builds were not compared, to stay out of the repo's `target/`.

## What is genuinely good

- **The front door held against every probe.** The guard checks Host, then Origin and Sec-Fetch-Site, then identity, before any route (EV-01, EV-02, EV-04). Sessions are 256-bit and HttpOnly/Strict, and `__Host-` plus HSTS under TLS (EV-05). Login is counted before hashing, with per-address pauses and a global cap (EV-06). Slow headers and bodies get 408 (EV-07).
- **MCP is a model for the standard.** Header-only bearer tokens are Argon2id-hashed. There are three scopes, enforced in the server, and `tools/list` is filtered by scope. Input schemas are closed. Every call is journaled with the token name. Plans are bound to the proposing token, and high-impact plans wait for the owner with re-auth (EV-02, EV-03, EV-11, EV-16).
- **Argv-only execution with per-way patterns.** No shell anywhere: one `Process::new` (`linux.rs:212`). Free words can never become options.
- **The renderers.** Every config renderer is fed typed values. Neither sub-review nor my own probes (EV-12) found an injection path.
- **Change safety.** The undo record is written before each command, there is crash and panic recovery from disk, the keep window uses a monotonic clock, and a handover is undone under each way's own declaration.
- **Process.** wickd and the boot units run unprivileged in a tight systemd sandbox. TLS is on by default off loopback, using a pure-Rust stack, with a CPU check that fails clearly. The suite of 1,337 tests is green (EV-14). The round-2 issues are largely closed: fifteen of twenty-one are Fixed.
