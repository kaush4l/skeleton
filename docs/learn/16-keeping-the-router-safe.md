# Lesson 16: Keeping the router itself safe

You will learn: why the router's own settings pages need the best lock in the house,
how a password is kept without keeping the password, where the pages are allowed to
answer, what HTTPS and certificates do, how AI helpers get keys of their own, why
only one tiny part of the router is all-powerful, and how updates and backups keep
the router healthy.

## The story

The router's settings pages are like the key to a house. Whoever has the key can
change everything: the Wi-Fi password, who may come in, where the internet goes. So
the house needs:

- **A key that is hard to copy**: a long password that only you know. The router
  does not even keep the password itself: it keeps a scrambled copy that cannot be
  turned back into the password, and checks your typing against it.
- **A door in the right place**: the pages answer only inside the house (the home
  network, the router itself, and your private tunnel), never from the street.
- **A closed hallway**: what you type on the way to the router is locked (HTTPS),
  so a neighbour listening on the Wi-Fi cannot read your password.
- **Spare keys for helpers**: an AI helper gets its own key, with a name and a list
  of what it may do. You can take it back at any time, and big changes always wait
  for you.
- **A diary nobody can secretly change**: every login and every change is written
  down, and each line is chained to the one before it, so a torn-out page shows.

And like any house, it needs repairs (updates) and a copy of the important papers
kept somewhere safe (backups).

## The real words

- **Admin access** (expert: **admin login, listen addresses, HTTPS, SSH, MCP
  tokens**): only the owner may change the router: a strong password, and a page
  that answers only at home.
- A **scrambled copy** (expert: **password hash**, **Argon2id**): the admin password
  is stored only as an Argon2id hash in `wickd.json`. The password must be at least
  15 characters, up to 256; common ones are refused.
- The **listen rule** (expert: **listen addresses**, architecture A7): where the
  admin pages may answer: loopback (the router itself), a private address on a home
  interface, or Tailscale's range on `tailscale0`; never an uplink.
- The **home interfaces** (`home_interfaces` in `wickd.json`, `br-wick` by default)
  are the interfaces of the home network.
- **Who may connect** (expert: **source address allow-list**): loopback, the home
  networks wickd listens on, and Tailscale's ranges; anything else is closed as it
  connects. The gatekeeper ([lesson 10](10-the-firewall.md)) is the first lock; this
  is the second.
- **Re-authentication**: the password asked again before a high-impact Apply, unless
  you logged in within the last 5 minutes (`reauth_window_minutes`, which goes
  under `"tuning"` in `wickd.json`).
- **HTTPS** (expert: **TLS**) locks the hallway. A **self-signed certificate**
  (expert: **self-signed X.509 certificate**) is the certificate wickd makes for
  itself; the browser warns once. Its **fingerprint** (expert: **SHA-256 certificate
  fingerprint**, written `AB:CD:...`) lets you tell the router's certificate from
  another. **HTTPS only** (expert: **HSTS**) tells the browser to use HTTPS for this
  router for a year.
- The **body deadline** (expert: **request body timeout**): a request's body must
  arrive whole within `body_timeout_seconds` (5 seconds by default), so a sender that
  trickles its body slowly cannot hold the door open.
- **MCP** (Model Context Protocol) is where an AI agent uses the same lifecycle as
  you, through seven tools: look, check, propose, import_dd_wrt, apply, keep, undo.
  An **agent token** is the agent's key: 256 random bits, shown once, stored only as
  a hash, with a name and a **scope**. A `read` token may look and run the auto check
  (which sends a ping and a name lookup, and changes nothing); a `plan` token may
  also propose plans and bring DD-WRT settings across as plans; an `apply` token may
  also apply, keep and undo. The glossary's **MCP** row has the exact list.
- **Approval**: an agent's high-impact plan does not run; it waits until the owner
  approves it on the page. **Turn it down** (expert: **decline**) is the owner's no:
  the plan is dropped, journaled, and nothing runs.
- The **root helper** (expert: **privileged helper**, **privilege separation**):
  wickd runs as the ordinary user `wick`; the only part with root's power is `wickd
  helper`, which faces no network and runs only what the ways declared.
  **The helper's limits** (its time, size, journal and concurrency limits) are on its
  own command line, never in `wickd.json`.
- **A link someone else made** (expert: **untrusted symlink**, CWE-59) is a link wick
  will not follow: any link but one root made in a folder only root can change.
- An **owner-only folder** (expert: **mode-0600 configuration directory**): every
  file wick writes there can be read by its owner only.
- A **secret setting** (expert: **credential field**): a setting whose name says it
  holds a password, passphrase, secret, pre-shared or private key or token. Its value
  is never shown, old or new: you see `(hidden)`.
- The **journal chain**: each journal line ends with a hash of the line before's hash
  and this line's text (BLAKE2b-256), so an edited, removed or moved line breaks every
  hash after it. The **journal key** is the secret that makes those hashes, so a
  forged line cannot be given a hash that fits.
- **Software and updates** (expert: **OS package updates**, apt): which programs have
  fixes waiting, and installing them, signed, when you say so. An upgrade runs as a
  **background unit** (expert: **transient systemd unit**, `systemd-run
  --no-block`), so it is never stopped half way. An upgrade cannot be undone.
- A **backup** is a copy of every job's settings. A **sealed backup** is encrypted
  with your passphrase (`gpg --symmetric --cipher-algo AES256 --armor`); a plain one
  leaves every secret out. An **opened backup** is one unsealed into a private
  staging folder and checked. **Restored settings** wait in a waiting room until each
  job's own plan uses them. A **backup file** is a copy you download, or bring back.
- A **factory reset** offers every job's defaults as proposals, one plan each;
  nothing is wiped blindly. A **reset** (`wickd reset`) removes wick's own stores, so
  the next start is a first start.
- The **gates** (expert: **CI quality gates**) are `scripts/check.sh`: the
  compiler's version, format, lints, tests, the board build and its size, and the
  supply chain.

## A picture

```text
  someone knocks on the admin pages
     |
  1  the gatekeeper's table: admin doors only from lo, br-wick, tailscale0
     |
  2  the listen rule and "who may connect": home, the router, Tailscale only
     |
  3  HTTPS: the hallway is locked (TLS 1.3 or 1.2)
     |
  4  the password (Argon2id hash), asked again before a big change
     |
  5  a plan you can read; agents' big plans wait for your approval
     |
  6  the root helper: runs only what that page's way declared
     |
  7  the journal: every step written down, each line chained to the last
```

## Try it in the lab

1. Open **Admin access** (<http://127.0.0.1:8199/c/admin-access>). **Where the admin
   pages may answer** lists every address of the machine:
   - `127.0.0.1` on `lo`: "yes this machine only (loopback)";
   - `10.77.0.1` on `br-wick`: "yes the home network (br-wick)";
   - `100.64.0.10` on `tailscale0`: "yes Tailscale's private tunnel";
   - `192.168.10.212` on `wlx020000000a90 (uplink)`: "no", because it "holds the
     road to the internet (the uplink); a private address there belongs to the
     network upstream, not to the home network";
   - `172.17.0.1` on `docker0`: "no", it is "not one of the home network's
     interfaces".
   <!-- lab: admin-access -->
2. Read the **HTTPS** card: "Every listener that is not loopback speaks HTTPS only
   ... compare the SHA-256 fingerprint it shows with the one wickd printed at start."
   <!-- lab: admin-access -->
3. Read the **Admin password** card. In the lab it says "There is no login in
   development mode, so these forms change nothing": that is `--dev`. On the real
   router you set the password with `wickd password`. The card also says wickd asks
   for the password again "unless you logged in within 5 minutes".
4. Look at **What listens on this machine now**: `tcp port 22 (every address)`,
   `sshd`, and in the column "from every network?" a yes. The SSH card warns: "It
   answers on every address, so also on the uplink" and "Keeping SSH off the uplink
   is the gatekeeper's work".
   <!-- lab: admin-access -->
5. Open **Software and updates**. "Updates waiting (7)", "4 security fixes": for
   example `hostapd` from `2:2.10-21ubuntu0.4` to `2:2.10-21ubuntu0.5`, from
   `noble-updates, noble-security`. The card "Security fixes by themselves" says on,
   and "Security fixes installed daily: yes": Ubuntu's
   **unattended-upgrades** installs security fixes every day by itself. And
   "wickd, this program": "self-update refused: releases are not signed yet".
   So a newer wickd is put on by hand: the owner copies it to the router and runs
   `sudo ./wickd install --apply`, which replaces the program and starts it again.
   <!-- lab: software -->
6. In **Packages to upgrade** type `openssl` and, on the next line, `libssl3t64`, and
   check the plan. Step 1: "Upgrade 2 package(s) in the background: openssl,
   libssl3t64", high impact. You will notice: "This cannot be undone by wickd". The
   command starts `systemd-run --unit=wick-software-upgrade --collect --no-block`
   (the background unit), and under "Undo, if needed" it says "(nothing to undo)".
   <!-- lab: software | upgrade=openssl\nlibssl3t64 -->
7. Open **Backup**. The way in use is "Sealed with a passphrase (gpg)". The page
   says "Never in a backup and never restored: wickd.json (the admin password, the
   agents' tokens, where the pages answer)". Under **Numbers now** it counts the
   "job settings files found": one for each job whose settings wickd has kept, 29 in
   the lab after its first start. A backup copies those files. Read the **Factory reset** card: "Nothing is wiped blindly."
   <!-- lab: backup -->

## Look at the code

The password rules, in
[`server/src/secrets.rs`](../../server/src/secrets.rs) (`password_problem`):

```rust
    let length = password.chars().count();
    if length < 15 {
        return Some("The password must be at least 15 characters long. A few unrelated words make a good one.".into());
    }
    if length > 256 {
        return Some("The password can be at most 256 characters long.".into());
    }
```

- `password.chars().count()` counts the characters you typed.
- Fewer than 15, or more than 256, and the function hands back a sentence saying
  why (`Some(...)`). A password with no problem gets `None`: nothing to complain
  about. There is no "must have a capital and a symbol" rule: length is what makes a
  password hard to guess.

How a random key for an agent is made, in the same file:

```rust
pub fn token() -> Result<String, String> {
    Ok(random_bytes(TOKEN_BYTES)?.iter().map(|b| format!("{b:02x}")).collect())
}
```

`random_bytes(TOKEN_BYTES)` reads 32 bytes (256 bits) from the operating system's
random source, `/dev/urandom`. Each byte is written as two hexadecimal digits
(`{b:02x}`), so a token is 64 characters. If the random source cannot be read, wickd
fails rather than make a weak key (the `?`).

And the journal chain, also in `secrets.rs` (`keyed_chain`):

```rust
            blake2::digest::Update::update(&mut mac, previous.as_bytes());
            blake2::digest::Update::update(&mut mac, b"\n");
            blake2::digest::Update::update(&mut mac, text.as_bytes());
```

The new line's hash is made from the previous line's hash, a line break, and this
line's text, mixed with the journal key. Change one old line, and every hash after
it stops fitting.

## What wick cannot do

- Have more than one admin: there is one owner. More admins with roles are designed,
  not built.
- Update itself: wickd updates itself only from a release signed with its built-in
  key, and no signing key exists yet, so that is refused.
- Undo an upgrade: the old package files stay in `/var/cache/apt/archives`, and a
  person can put one back by hand.
- Erase everything from a page: `wickd reset` runs on the router itself, after you
  type `erase`. It cannot erase Ubuntu, NetworkManager's profiles, dnsmasq's leases,
  hostapd's files or the root helper's own journal, and it says so.

## Quiz

1. Why does the router keep only a scrambled copy (a hash) of the password?
2. The router's uplink address is private (`192.168.10.212`). Why may the admin
   pages still not answer there?
3. An AI agent with an `apply` token proposes a high-impact plan. What happens?
4. What does a certificate's fingerprint help you check?
5. Why can an upgrade not be undone by the keep window?

## For grown-ups

- Passwords: NIST SP 800-63B-4, section 3.1.1.2 (password verifiers: at least 15
  characters as a single factor, no composition rules, a blocklist); Argon2: RFC 9106.
- TLS 1.3: RFC 9846 (obsoletes RFC 8446); HSTS: RFC 6797, sections 6.1 and 6.1.1
  (`max-age=31536000`). Certificates: X.509 profile in RFC 5280.
- Re-authentication: OWASP ASVS 5.0, chapter 7.5. Agent tokens: MCP security best
  practices. Private and shared ranges in the listen rule: RFC 1918; RFC 6598,
  section 7.
- Symlink attacks: CWE-59. Keyed BLAKE2b for the journal: RFC 7693, section 2.5.
- SSH: RFC 4253; sshd_config(5) (`Include`, first value wins, `PasswordAuthentication`).
- apt and signed lists: apt-secure(8); background runs: systemd-run(1). OpenPGP
  symmetric encryption for sealed backups: RFC 9580.
- The chapters: `docs/manual/admin-access.md`, `docs/manual/software.md`,
  `docs/manual/backup.md`; who runs as what: the project's `README.md`, "Run it on
  the board"; the gates: `scripts/check.sh`.

## Answers

1. So that even someone who reads the router's files cannot learn the password: the
   hash cannot be turned back into it, and Argon2id makes guessing slow.
2. The uplink holds the road to the internet; a private address there belongs to the
   network upstream (the hotel's), not to the home, so strangers there could knock.
3. It does not run. It waits on the page until the owner approves it (or turns it
   down); only then does it run, and only the owner can keep it.
4. That the certificate the browser sees is really the router's own, and not another
   machine pretending to be it.
5. Because wickd cannot put an old version of a program back; Keep, Undo and the end
   of the keep window do nothing to an upgrade.
