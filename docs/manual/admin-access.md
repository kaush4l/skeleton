# Admin access

The router's settings pages are like the key to a house. Whoever has the
key can change everything: the Wi-Fi password, who may come in, where the
internet goes. So the key has to be hard to copy, and the door has to be in
the right place.

- **The key** is a long password. Only you know it. The router keeps only a
  scrambled copy that cannot be turned back into the password.
- **The door** is only inside the house: the pages answer on the home
  network, on the router itself, and through your private tunnel
  (Tailscale). They never answer from the internet side.
- **The hallway is closed too.** When you open the pages from another
  computer, everything you send is locked on the way (HTTPS), so a device
  listening on the Wi-Fi cannot read your password.
- **Helpers get their own keys.** An AI agent that helps run the router gets
  a token: a long random key with a name ("desk-agent") and a list of what
  it may do (only look, or also suggest changes, or also make small ones).
  You can take a token back at any time. A helper can never make a big
  change by itself: big changes wait for you.
- **Before anything risky**, the router asks for your password again if you
  did not log in just now, in case someone else is sitting at your computer.
- **Everything is written down**: every login, every token made or taken
  back, and wrong passwords (the first one at once, the rest of that minute
  counted in one line, so a flood of guesses cannot fill the diary).

This page shows where the pages may answer and why, what else listens on the
router (SSH, the remote shell, included), your password, your helpers'
tokens, and who is logged in right now. It can also keep SSH's own lock:
the list of your SSH keys, and whether a password still opens it.

## How it really works

- **Password storage.** The admin password is stored only as an Argon2id hash
  (the PHC string `$argon2id$v=19$m=19456,t=2,p=1$...`) in `wickd.json`,
  which is readable by its owner only. It must be at least 15 characters (NIST
  SP 800-63B for a single factor), up to 256, without composition rules, and
  not a common password. Changing it needs the current password (BSI, and
  docs/standard.md F-02); after a change, every other login ends.
- **Sessions.** A login is a random 256-bit session id in an `HttpOnly`,
  `SameSite=Strict` cookie (over HTTPS it is called `__Host-wick_session`
  and marked `Secure`, so the browser sends it only over HTTPS and only to
  this router). It ends after a while idle and after a longest
  time (server parameters), or on "Sign out everywhere". Every form carries a
  CSRF token, and requests from another site are refused.
- **A login is good only from where it was made.** A browser sends the
  router's cookie to every port of the router's name, so a service answering
  on another port could be handed it (RFC 6265, section 8.5). The same place
  is the same IPv4 address, the same IPv6 /64 (a phone's privacy address
  changes inside it), and every loopback address as one. From anywhere else
  the cookie is refused with a page that says so, "Log in again", and a
  link to the login form; the journal gets one line for that login, however
  often it is tried, and the login itself goes on where it was made. A
  browser that moves to another network, or from IPv4 to IPv6, logs in again.
  Devices behind one address (a relay, a mesh node that shares its address)
  are one place: there the cookie alone tells them apart.
- **Re-authentication** (docs/standard.md C-12). Applying or approving a
  high-impact plan from a page asks for the password again unless the
  session logged in (or confirmed its password) within the
  `reauth_window_minutes` server parameter. Changing the password and making
  a token always ask for it. The password check counts against the same
  login limits as the login page, so it cannot be used to guess.
- **Agent tokens** (MCP, docs/standard.md D-03). A token is 32 random bytes
  from the operating system, written as 64 hex characters, shown once when it
  is made and stored only as an Argon2id hash. Each has a name, a scope
  (`read`, `plan` or `apply`) and the time it was made; its first eight
  characters (not secret: 224 random bits remain) tell tokens apart in lists
  and in the journal. An agent sends it as `Authorization: Bearer <token>`.
  Revoking a token removes its hash at once; the agent's next request is
  refused. Tokens do not expire by themselves: the board has no battery
  clock, so its date is only right after time sync (L-08), and an expiry
  that trusted it could end early or late.
- **The listen rule** (architecture A7). wickd listens only on loopback
  (`127.0.0.0/8`, `::1`), a private RFC 1918 address held by a home interface
  (`home_interfaces` in `wickd.json`, `br-wick` by default), or a
  `100.64.0.0/10` address held by `tailscale0` (RFC 6598; internet providers
  use the same range for carrier-grade NAT, so anywhere else it is the
  internet side). An address on the uplink (an interface holding a default
  road in the main table) is refused even when it is private: behind a hotel
  or another router, that private network is someone else's. The rule is
  checked when wickd starts; this page shows it for every address of the
  machine. Who may connect is narrower still (A7): only loopback, the
  network of each home address wickd listens on (`10.77.0.0/24` for
  `10.77.0.1`), and Tailscale's ranges when wickd listens on a Tailscale
  address. Any other peer is closed as it connects. The gatekeeper's table
  is the first lock on the uplink; this is the second.
- **HTTPS** (TLS, architecture A25; docs/standard.md C-11). Whenever wickd
  listens on anything but loopback, it speaks HTTPS only (`"tls": "auto"`
  in `wickd.json`, the default; `"on"` and `"off"` also work). It uses your
  own certificate when `tls_certificate` and `tls_key` name PEM files (for
  example from `tailscale cert`). Otherwise, at its first start with TLS,
  it makes a P-256 key from the operating system's random source and a
  self-signed certificate for the listen addresses and `hostnames`, kept in
  `/var/lib/wick/tls/` (`key.pem` readable by wickd's user only), valid
  for ten years from that day and for a web server only (not a CA: a
  copied key cannot sign other certificates). A browser
  warns about a self-signed certificate the first time: compare the
  SHA-256 fingerprint it shows with the one wickd prints at start and
  writes in the journal. Over TLS the Origin must be `https://`, and every
  answer carries `Strict-Transport-Security: max-age=31536000` (a year:
  for that long the browser uses only HTTPS for this router). TLS 1.3 and 1.2
  only. The code is `rustls` with `rustls-graviola` (pure Rust, no C); it
  needs a processor with the AES, PMULL and SHA-2 instructions, which wickd
  checks at start: without them it refuses to serve TLS and says to set
  `"tls": "off"` or listen on loopback only.
- **Who runs as what** (A44). wickd, the part that faces the network, runs
  as the user `wick` with no special powers. A small root helper
  (`wickd helper`, its own service, no network) does for it what needs
  root, after checking each request against the asking way's declaration,
  and journals every change in its own journal. Nothing on this page needs
  it: the password, the tokens and the logins are wickd's own.
- **Wrong passwords in the journal** (A65). The first wrong password from
  an address in a minute is written at once; the rest of that minute are
  counted and written as one line when the minute is over. Pauses still
  start after `login_tries` wrong ones, as before.
- **SSH** (the owner's remote shell, RFC 4253, port 22). Ubuntu's OpenSSH
  listens on every address by default (`0.0.0.0:22` and `[::]:22`), the
  uplink included. Keeping it off the uplink is a firewall rule, so it is the
  gatekeeper job's work (docs/standard.md A-01, A-03).
- **SSH's login rules** (row 100). When you let wick keep them, it writes
  two files. Your public keys go to `/etc/ssh/wick-keys/<account>`, one
  `authorized_keys` line each, without options (sshd(8), "AUTHORIZED_KEYS
  FILE FORMAT"): an option such as `command=` would change what a key may
  do, so a line is only a key type, its base64 blob and a comment, and the
  blob must start the way its type says (RFC 4253 section 6.6). The rule
  file is `/etc/ssh/sshd_config.d/01-wick.conf`. Ubuntu's `sshd_config`
  reads that folder first, and for each keyword sshd keeps the **first**
  value it reads (sshd_config(5)), so "01" comes before cloud-init's
  `50-cloud-init.conf`, which turns passwords on. It says
  `AuthorizedKeysFile .ssh/authorized_keys /etc/ssh/wick-keys/%u` (keys in
  your home folder keep working) and, with password login off,
  `PasswordAuthentication no` and `KbdInteractiveAuthentication no` (both:
  PAM's keyboard prompt would ask for the password otherwise). `sshd -t`
  checks the whole configuration before SSH reads it. Root is never the
  account: log in as yourself and use sudo.
- **More than one admin** (designed, not built; row 102). Today there is one
  owner; agents already have their own named tokens with a scope. More
  people would each need a name, an Argon2id hash and a role in `wickd.json`
  (`owner`, or `viewer`: sees every page, proposes nothing), their own
  sessions, and their name on every journal line; only an owner keeps a
  change, approves an agent's plan or manages users, and the last owner can
  never be removed. That is work in wickd's login (`server/src/account.rs`,
  `guard.rs`), not in this job, and it waits for the owner to want it:
  a home router has one person who answers for it, and a second full owner
  is a second password to steal.

## The ways

### wickd's own login

Trade-off: one place for the pages, the API and MCP: one password, named
agent tokens, logins in the journal, HTTPS on every listener but loopback;
SSH's login rules when you let it keep them. One owner: more admins with
roles are not built.

- Needs: `ss` and `ip` (`apt install iproute2`). Keeping SSH's rules needs
  openssh-server; without it the page says so.
- Reads: `ss -H -t -u -a -n -p` (what listens; conversations are skipped), `ip -j addr`,
  `ip -j -4 route show table all` and `ip -j -6 route show table all` (which
  interface holds which address, and which holds the road to the internet),
  and `/etc/wick/wickd.json`, of which it keeps only `listen`,
  `home_interfaces` and `tls`. The file also holds the password and token
  hashes; they are never kept, shown or sent to an agent. For SSH:
  `/etc/ssh/sshd_config` (is it installed), `/etc/passwd` (account names),
  wick's drop-in and key file.
- Changes: only SSH's two files, `sshd -t` and
  `systemctl try-reload-or-restart ssh.service`, all high impact but the
  check. The password, the tokens and the logins are wickd's own; the forms
  on this page change them directly, with the password asked again (they
  are not plans, because they change wickd and not the router, and an agent
  can never ask for them).

## What this page shows

- **Where the admin pages may answer**: every address of the machine, its
  interface (marked "uplink" when it holds the road to the internet), and
  whether the listen rule allows the pages there, with the reason. Below it,
  the home interfaces and listen addresses from `wickd.json`, and how to
  reach the pages from outside (through Tailscale or another tunnel).
- **SSH**: whose rules it follows now (Ubuntu's, or wick's with how many
  keys and whether passwords work), where it listens, a warning when it
  answers on the uplink, and that blocking it there is the gatekeeper's
  work.
- **What listens on this machine now**: every listening socket, with the
  program when wickd may see it, and whether it answers on every network.
- **HTTPS**: on (every listener but loopback) or off (your `"tls": "off"`),
  whose certificate it is, and where to find its fingerprint: wickd prints
  it at start and writes it in the journal.
- **Admin password**: whether one is set, and the form to change it; where
  wickd listens now and why the rule allowed it; how long a login counts as
  "just now".
- **Agent tokens**: every token's name, first characters, scope and the time
  it was made; a form to revoke one; a form to make one (shown once).
- **Logins now**: every open login, where it came from, when it started,
  how long it has been idle, whether it counts as "just now", and a button
  to sign out everywhere. Below it, the newest login lines from the journal
  (logins, wrong passwords, pauses).

## What this job measures

Each number below is read by the same look as the page and drawn in its **Numbers now**
card, on the concepts page and in MCP's `look`. One that could not be read says "not known"
and why, never a zero. The table is made from the code by the concept test
(`every_chapter_names_each_number_its_job_reports`); its unit is the one read on the
recorded board.

<!-- numbers: made by numbers_part() in packages/router/tests/every_concept_is_explained.rs; a test checks this part -->
| Key | Plain name | Expert term | Unit |
|---|---|---|---|
| `doors_listening` | Doors the router listens on | listening sockets | count |
| `doors_on_uplink_side` | Of them, reachable from the uplink side | sockets on any address or a WAN address | count |
| `remote_shell` | Remote shell | openssh-server | a state, in words |
| `pages_over_https` | Pages over HTTPS | wickd.json tls (auto, on, off) | a state, in words |
<!-- end of the numbers -->

Beside them, the page shows these facts: how many keys wick's SSH rules hold, and how long each open login has been idle.

## Settings

SSH's login rules, and one parameter under Advanced details. The owner's
forms below the facts are described after them.

### Let wick keep SSH's login rules

On: wick writes your key list for SSH and may switch password logins off.
Off (the default): wick leaves SSH as Ubuntu set it up, and removes its two
files if they are there.

### SSH account

The account you log in to the router's shell with, like `ubuntu`: lower-case
letters, digits, `_` and `-`, starting with a letter, at most 32. It must be
an account the router has. Never `root`.

### SSH keys

Under Advanced details: a key is a way in, so any change to the list is high
impact and an agent's change waits for the owner, even while "Let wick keep
SSH's login rules" is off and the plan has no step yet. One public key a line: the whole line of a `.pub` file from your computer
(`ssh-ed25519 AAAA... you@laptop`). Taken: ssh-ed25519, ecdsa-sha2-nistp256,
384 and 521, the `sk-` security-key kinds, and ssh-rsa. Never paste the
private key. At most 32 keys.

### SSH password login

Under Advanced details. Off: only the keys above may log in, so a guessed
password is useless. It can be switched off only while the list holds a key
(the lock-out check). Try a new login with your key before you press Keep.
Default: on.

### Most listening programs listed

The page lists at most this many listening sockets, so a machine running
many services still shows a short page. Unit: sockets. Default 64, range 8
to 1024.

### Current password

The password you log in with now. Asked every time the password changes,
even right after a login (F-02).

### New password

At least 15 characters, up to 256; a few unrelated words make a good one.
Common passwords and ones made of one repeated character are refused.

### New password again

The same new password, to catch a typo. If the two differ nothing changes.

### Token to revoke

The agent using that token can do nothing more from its next request on.
The journal says which token was revoked, and from where.

### Token name

A name to know the token by, like the agent's: small letters, digits and
`-`, up to 32 characters, starting with a letter or digit. Two tokens cannot
share a name.

### What it may do

The token's scope. `read`: `look` at the jobs, and `check` (run the auto
check, which sends one ping and one name lookup and changes nothing).
`plan`: also `propose`, and `import_dd_wrt` (a DD-WRT router's settings
made into plans). `apply`: also `apply` low-impact plans it proposed, and
`keep` or `undo` its own change.
High-impact plans always wait for you, whatever the scope (D-07).

### May see who is at home

Default: off. On: the token may read the Devices and Usage pages (the
device list and each device's usage: names, addresses and how much each
used), and every such read is journaled. Off: the agent never sees them.
Its name goes into `people_tokens` in `wickd.json` (A99, D-10); revoking
the token takes it out.

### Your password

Making a token is a high-impact change: the password is asked again.

## Exactly what Apply does on the board

The parameter is saved in `admin-access.json`; it runs nothing.

When SSH's rules change, one step, high impact:

1. Write `/etc/ssh/wick-keys/<account>` (your keys), if it differs.
2. Write `/etc/ssh/sshd_config.d/01-wick.conf`, if it differs (and remove
   the key file of an account the rules no longer name).
3. `sshd -t`: if the configuration does not pass, the step stops here and
   both files are put back before SSH ever reads them.
4. `systemctl try-reload-or-restart ssh.service`: SSH reads its rules
   again; open sessions stay.

Undo puts both files back and runs the reload again. Switching keeping off
removes both files the same way. What you notice: nothing in an open SSH
session; a new login follows the new rules.

The owner's forms do this, each written in the journal with the address it
came from:

- **Change the password**: check the current password (counted like a
  login attempt), check the new one, hash it with Argon2id and a fresh salt,
  write it as `admin_password_hash` into `wickd.json` (atomically, mode
  0600), use it at once, and end every other login.
- **Make a token**: check your password, make 32 random bytes, hash them,
  add `{"name", "id", "hash", "scope", "created"}` to `mcp_tokens` in
  `wickd.json`, use it at once, and show the token once. When the form says
  the token may see who is at home (`people` on), its name goes into
  `people_tokens` too: only such a token is shown the Devices and Usage
  pages (A99, D-10).
- **Revoke**: remove that token from `mcp_tokens`, `people_tokens` and memory.
- **Sign out everywhere**: end every login, this browser's too.

On the router itself, `wickd password` sets the password and
`wickd token --name <name> --scope <scope> [--people]` makes a token, as
before; `--people` is the form's "May see who is at home".

## Safety notes

- **An agent can never change any of this.** No MCP tool writes
  `wickd.json`; the forms need a logged-in owner, a CSRF token and the
  password.
- **Nothing secret leaves the router through this page.** The page, the
  JSON API and MCP show token names and first characters, never a hash; a
  password field is never filled in; a new token is shown once and only its
  hash is kept.
- **Wrong passwords pause.** The password check on these forms counts like a
  login: after a few wrong ones the address pauses, doubling each time.
- **SSH on the uplink** is the one exposure on the board today; the
  gatekeeper job closes it.
- **The lock-out check.** Password login can be switched off only while a
  key is in the list, the change is high impact (an agent's waits for you),
  and the keep window puts the old rules back if you cannot press Keep.
  Keys in your home folder's `~/.ssh/authorized_keys` keep working too.
- **HTTPS everywhere but loopback.** The password and the session cookie
  never cross the home network in clear unless you set `"tls": "off"`
  yourself. Check the certificate's fingerprint the first time your browser
  warns; a warning on a later visit, with another fingerprint, means
  something else is answering.

## Sources

- NIST SP 800-63B-4, Digital Identity Guidelines: Authentication, §3.1.1.2
  "Password Verifiers" (at least 15 characters as a single factor, no
  composition rules, a blocklist of common passwords):
  https://pages.nist.gov/800-63-4/sp800-63b.html
- RFC 9106, Argon2: §3.1 (the inputs: salt, memory `m` in KiB, passes
  `t`, parallelism `p`, version 0x13, the type Argon2id):
  https://www.rfc-editor.org/rfc/rfc9106.html
- RFC 1918 §3, private addresses; RFC 6598 §7, shared address space
  (100.64.0.0/10): https://www.rfc-editor.org/rfc/rfc6598.html
- RFC 9846, TLS 1.3 (obsoletes RFC 8446): §4.3.1 (Supported Versions: 1.3
  beside 1.2) and §9.1 (P-256, `secp256r1`, which every TLS program must
  support): https://www.rfc-editor.org/rfc/rfc9846.html
- RFC 6797, HTTP Strict Transport Security, §6.1 and §6.1.1 (the header and
  `max-age`): https://www.rfc-editor.org/rfc/rfc6797.html
- Cookie name prefixes (`__Host-`): the HTTP working group's revision of RFC
  6265 (draft-ietf-httpbis-rfc6265bis, "Cookie Name Prefixes").
- OWASP ASVS 5.0, re-authentication (7.5): https://owasp.org/www-project-application-security-verification-standard/
- MCP security best practices (tokens, sessions): "Session Hijacking",
  its "Mitigation" (every request checked, never a session as the login,
  random session ids), and "Scope Minimization" (a token with the least
  scope): https://modelcontextprotocol.io/specification/2025-11-25/basic/security_best_practices
- Tailscale, how it works: "The data plane: WireGuard" (encrypted tunnels
  between your own devices) and "NAT traversal" (they connect behind other
  routers with no open door): https://tailscale.com/blog/how-tailscale-works
- OpenSSH 9.6 manual pages: sshd_config(5) (`Include`, first value wins,
  `AuthorizedKeysFile` and `%u`, `PasswordAuthentication`,
  `KbdInteractiveAuthentication`), sshd(8) ("AUTHORIZED_KEYS FILE FORMAT",
  `-t`): https://man.openbsd.org/sshd_config
- RFC 4253 section 6.6 (public key formats), RFC 5656 section 3.1 (ECDSA),
  RFC 8709 section 4 (Ed25519): https://www.rfc-editor.org/rfc/rfc8709.html
- `tailscale cert` (a certificate for the router's Tailscale name):
  "Provision TLS certificates for your devices":
  https://tailscale.com/kb/1153/enabling-https
