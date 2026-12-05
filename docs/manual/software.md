# Software and updates

The router is a small computer, and it runs many programs: one runs the
Wi-Fi, one hands out addresses, one is wickd, the program showing you this
page. People all over the world write those programs, and they keep finding
and fixing mistakes. Some mistakes are only annoying. Others would let a
stranger sneak in, like a window that does not close properly. A fixed
version of a program is called an update.

Updates come from Ubuntu, the system the router runs. Ubuntu keeps a big
shop of programs, and every list in the shop carries a seal (a signature).
The router knows what the real seal looks like, so a fake list from someone
pretending to be the shop is thrown away.

This page shows the programs that have a newer version waiting, and marks
the ones that close a security hole. It says whether the router already
takes security fixes by itself every night. And it lets you pick programs
and install their new versions, after you have seen the plan.

One thing is different from every other page: an update cannot be taken
back here. When a program is replaced by its new version, wickd cannot put
the old one back. That is why nothing on this page happens by itself.

## How it really works

Ubuntu packages are installed and upgraded by **apt** (and, underneath it,
**dpkg**).

- **Package lists.** `apt-get update` downloads, from each configured
  package server, a signed list of every package and its newest version, per
  **suite**: `noble` (the release), `noble-updates` (fixes), `noble-security`
  (security fixes) and `noble-backports`. apt checks each list's OpenPGP
  signature against the key named in the source's `Signed-By:` field, and
  refuses a list whose signature does not match. Each package file's
  checksum must match the signed list before it is installed.
- **What is waiting.** `apt list --upgradable` compares the installed
  versions with the downloaded lists. It reads only local files: the list is
  only as new as the last `apt-get update`.
- **Security fixes by themselves.** Ubuntu's **unattended-upgrades** package
  installs updates from the security suite every day when
  `/etc/apt/apt.conf.d/20auto-upgrades` says
  `APT::Periodic::Update-Package-Lists "1";` and
  `APT::Periodic::Unattended-Upgrade "1";`.
- **Upgrading.** `apt-get install --only-upgrade <package>` installs the
  newer version of a package that is already installed, and never installs
  a new one. When a package that runs a service is upgraded, its maintainer
  scripts usually restart that service, and on Ubuntu 24.04 `needrestart`
  restarts services that use an upgraded library.
- **Versions** look like `2:2.10-21ubuntu0.5`: an epoch (`2:`), the upstream
  version (`2.10`) and Ubuntu's revision (`-21ubuntu0.5`).

The standard this project is judged by asks for updates that are checked
before they are installed (M-06), and for the installed version to be shown
(M-07).

## The ways

### Ubuntu packages (apt)

Trade-off: Ubuntu's own signed channel, with nothing extra to install; an
upgrade cannot be undone by wickd, and a program being replaced may restart.

- Needs: `apt-get`, `systemd-run` and `systemctl` (all part of Ubuntu).
- Reads:
  - `apt list --upgradable`: what is waiting;
  - `/etc/apt/apt.conf.d/20auto-upgrades`: the automatic-update switches;
  - `systemctl show -p ActiveState --value unattended-upgrades.service`;
  - `dpkg-query --show --showformat=${db:Status-Abbrev} unattended-upgrades`:
    whether the package that installs security fixes by itself is there
    (`ii` means installed);
  - `systemctl show -p ActiveState --value wick-software-upgrade.service` and
    `wick-software-refresh.service`: whether an upgrade or a check started
    from this page still runs;
  - `stat --format=%Y /var/lib/apt/lists`: when the lists last changed;
  - `/etc/apt/sources.list.d/ubuntu.sources`: the package servers and their
    keys;
  - every other package source: `ls -1 -- /etc/apt/sources.list.d`, then
    each `*.sources` and `*.list` file apt reads there, and
    `/etc/apt/sources.list`, only to find a source that turns the signature
    check off.
- Changes: it starts `apt-get update` or `apt-get install --only-upgrade` in
  the background (see below), each saying on its command line that nothing
  unsigned may be fetched or installed. The one file it writes is Ubuntu's
  switch, `/etc/apt/apt.conf.d/20auto-upgrades`, when you change "Security
  fixes install by themselves".
- Cannot: undo an upgrade; update wickd itself (wickd is not an Ubuntu
  package).

wickd stops any program that runs longer than its time limit (20 seconds by
default). Stopping dpkg half way through an upgrade would leave programs
half installed, so this way never runs apt in a plan step directly: it asks
systemd to run it as a background unit (`systemd-run --no-block`), and the
step finishes at once. This page then shows "running" until the unit is
done.

## What this page shows

- **Updates waiting (n)**: a table of every package with a newer version:
  its name, the version installed now, the new version, where the new one
  comes from (the suites), and a **security** badge when one of those is a
  security suite. Above it, how many are security fixes. Below it, when the
  package lists last changed (in UTC), and a **running** badge while an
  upgrade or a check started from this page still runs.
- **Security fixes by themselves**: on, off, or unknown, with each
  automatic-update switch and whether its service runs. When the
  unattended-upgrades package is missing, a **needs something** badge says
  so, with the command that installs it (`apt install unattended-upgrades`).
- **wickd, this program**: its version, the processor it was built for, and
  whether it is a release or a development build. wickd cannot update
  itself yet: a release must be signed and checked before it is installed,
  and there is no signing key yet.
- **What each way needs**: for every job that is built, every way, and every
  program or file it needs, with the command that installs it. This is read
  from the ways' declarations, not tested on this machine: each job's own
  page says what is missing here, because wickd checks every need when it
  starts.
- **Where programs come from, and who signs them**: each of Ubuntu's package
  servers, its suites and parts, and the key file that signs it. A server
  marked `Trusted: yes` (signatures not checked) is shown in red. Below,
  whether every package source in every file keeps the signature check on,
  or which ones (file and server) turn it off, in red.
- **Choosing what to upgrade**: a reminder that nothing happens by itself,
  and that an upgrade cannot be undone.
- The settings form, what this way may read and change on the machine, and
  what was read just now.

## What this job measures

Each number below is read by the same look as the page and drawn in its **Numbers now**
card, on the concepts page and in MCP's `look`. One that could not be read says "not known"
and why, never a zero. The table is made from the code by the concept test
(`every_chapter_names_each_number_its_job_reports`); its unit is the one read on the
recorded board.

<!-- numbers: made by numbers_part() in packages/router/tests/every_concept_is_explained.rs; a test checks this part -->
| Key | Plain name | Expert term | Unit |
|---|---|---|---|
| `fixes_waiting` | Fixes waiting | upgradable packages | count |
| `security_fixes_waiting` | Security fixes waiting | upgradable packages from a -security suite | count |
| `security_by_itself` | Security fixes install by themselves | unattended-upgrades | a state, in words |
| `sources_unchecked` | Sources nobody checks | apt sources with the signature check off | a state, in words |
<!-- end of the numbers -->

Beside them, the page shows these facts: how many packages have a newer version waiting, how many of them are security fixes, and when the package lists last changed.

## Settings

None of the first three settings is stored. Each asks for one plan; after
it, the form is empty again.

### Security fixes install by themselves

On: once a day Ubuntu refreshes the package lists and installs security
fixes by itself, without asking (unattended-upgrades, run by
`apt-daily-upgrade.timer`); a program being replaced may restart then. Off:
only what you upgrade on this page is installed. "As the router has it"
changes nothing. Default: as-found ("As the router has it (not read)"): the
first start sets it to what the router already does (on, on the board), so
the first start changes nothing; it stays "as found" only when the switch
file could not be read. Turning it on is refused while the unattended-upgrades
package is not installed (`apt install unattended-upgrades`; wick never
installs it), or while dpkg cannot be asked. A change is refused while
`20auto-upgrades` cannot be read, because the file is written whole. Stored
in `software.json`. Expert note: `APT::Periodic::Unattended-Upgrade` (and
`APT::Periodic::Update-Package-Lists`, which it needs) in
`/etc/apt/apt.conf.d/20auto-upgrades`.

### Check for new versions now

Download the newest lists of versions from Ubuntu's servers. Nothing is
installed. Do this before choosing what to upgrade: the list on this page is
only as new as the last check. It cannot be asked together with an upgrade
(both need apt's lock, and an upgrade should use lists you have seen).
Default: off. Expert note: `apt-get update`, in the background.

### Upgrade everything listed

Install the newer version of every package in the list on this page.
Programs being replaced may restart. Default: off. Expert note:
`apt-get install --only-upgrade` with every listed package.

### Packages to upgrade

One package name per line, from the list on this page:

```
openssl
libssl3t64
```

A name is lower-case letters, digits, `+`, `-` and `.`, two to 63
characters, starting with a letter or a digit (Debian Policy, section
5.6.1). So a name can never be read as an option like `-y`, and never holds
a second word. A package that has no newer version waiting is refused, with
its line number, and so is a package listed twice. Expert note:
`apt-get install --only-upgrade <package>`.

### Update wickd itself

Fetch the newest wickd release, check its signature against the key built
into this wickd, and install it with the old one kept (row 99). Refused
today: no release signing key exists yet, and wick never installs a
program it cannot check (see "wickd updating itself" below). Never stored.
Default: off.

### Most packages in one upgrade

How many packages one upgrade may replace. Fewer at a time make it easier
to see which one caused a problem. Unit: packages. Default 64, range 1 to
2000.

### Most waiting packages listed

The page lists at most this many packages with a newer version; the rest
are counted. Unit: packages. Default 200, range 10 to 5000.

## Exactly what Apply does on the board

### Check for new versions

One step, "Check Ubuntu's servers for newer versions, in the background
(apt-get update)":

```
systemd-run --unit=wick-software-refresh --collect --no-block apt-get -o APT::Get::AllowUnauthenticated=false -o Acquire::AllowInsecureRepositories=false -o Acquire::AllowDowngradeToInsecureRepositories=false update
```

The three `-o` options say that unsigned lists and packages are refused.
An option on the command line wins over any file in `/etc/apt/apt.conf.d`,
so a file there that allows unsigned ones cannot turn the check off.

Low impact: it downloads lists and installs nothing. There is nothing to
undo. Reload the page after a minute to see what is waiting.

### The switch for security fixes

One step, "Switch on (or off) security fixes that install by themselves",
when the wanted state differs from what the router does:

```
write /etc/apt/apt.conf.d/20auto-upgrades:
// Written by wick-router (software). Switch it on the Software and updates page; the router's own helper refuses any other kind of line here.
APT::Periodic::Unattended-Upgrade "1";
APT::Periodic::Update-Package-Lists "1";
```

Off writes `APT::Periodic::Unattended-Upgrade "0";` and keeps the lists'
switch as it was. Every other `APT::Periodic` setting with a number in the
old file is kept; any other line is left out, and the root helper refuses to
write any line but these (a hook such as `DPkg::Pre-Invoke` would make root
run a program). Nothing restarts and nothing is upgraded now: apt's daily
timers read the file each time they run. High impact: on, programs are later
replaced by themselves. Undo puts the old file back.

### Upgrade

One step, "Upgrade n package(s) in the background: ...":

```
systemd-run --unit=wick-software-upgrade --collect --no-block --setenv=DEBIAN_FRONTEND=noninteractive apt-get -o APT::Get::AllowUnauthenticated=false -o Acquire::AllowInsecureRepositories=false -o Acquire::AllowDowngradeToInsecureRepositories=false -o Dpkg::Options::=--force-confdef -o Dpkg::Options::=--force-confold install --only-upgrade -y openssl libssl3t64
```

- The first three `-o` options: only signed packages, whatever
  `/etc/apt/apt.conf.d` says (see "Check for new versions").

- `--only-upgrade` never installs a package that is not installed yet.
- `-y` and `DEBIAN_FRONTEND=noninteractive`: nobody is there to answer
  questions, so none are asked.
- `--force-confdef --force-confold`: when a new version brings a changed
  configuration file and the router's copy was edited, the router's copy
  is kept.
- `--collect`: the background unit is removed when it finishes, so the next
  upgrade can use the same name. Its log stays in
  `journalctl -u wick-software-upgrade`.

**High impact**, so an agent's upgrade waits for the owner's approval.

**Undo: none.** Keep, Undo and the end of the keep window do nothing to an
upgrade. The old package files stay in `/var/cache/apt/archives`; a person
can put one back by hand on the router with
`apt-get install <package>=<old version>`.

What you may notice, per package (the step's notice lists the ones it
holds):

| Package | What happens |
|---|---|
| `network-manager` | NetworkManager may restart: the home network and the uplink can drop for a few seconds |
| `hostapd` | the access point may restart: Wi-Fi devices can drop for a few seconds |
| `dnsmasq-base` | the address pool uses the new version from its next restart |
| `openssh-server` | the SSH server may restart; SSH sessions already open stay up |
| `tailscale` | Tailscale may restart: the tunnel can drop for a few seconds |
| `systemd` | systemd re-executes itself; services keep running |
| `libc6` | many services may be restarted to use the new C library |
| `linux-image-...` | a new kernel is used only after the router restarts |

If nothing is asked, nothing runs.

## Safety notes

- **Nothing by itself.** This page never upgrades on its own, and an
  agent's upgrade waits for the owner. Ubuntu's own automatic security
  updates, when they are on, are Ubuntu's, set in
  `/etc/apt/apt.conf.d/20auto-upgrades`; this page only shows them.
- **Only signed updates.** apt refuses lists whose signature does not match
  the server's key, and installs only packages whose checksums the signed
  list vouches for. Every apt-get this page starts says so again on its
  command line (`AllowUnauthenticated=false`, `AllowInsecureRepositories=false`,
  `AllowDowngradeToInsecureRepositories=false`), which wins over any
  configuration file. An upgrade is refused while any package source in any
  file is marked as needing no signature (`Trusted: yes`, or
  `[trusted=yes]` in a one-line source), because apt would believe that
  server without a check, and while a source file cannot be read, because
  then nobody can tell.
- **No undo.** Upgrades replace programs. Read the plan, upgrade a few
  packages at a time, and keep a way to reach the router other than the Wi-Fi
  (a cable, or Tailscale) when upgrading the programs that run the networks.
- **One at a time.** Nothing new starts while an upgrade or a check started
  here still runs, or while that cannot be read.
- **Names are checked.** Only package names in the strict form above reach
  the command line, as separate arguments, never through a shell.
- **Outbound traffic.** A check and an upgrade talk to Ubuntu's servers
  (listed on this page), which learn the router's address.
- **wickd itself** is not updated from this page. Copy the newer wickd to
  the router and run `sudo ./wickd install --apply`: it replaces the
  program and starts wickd and its helper again (`server/src/install.rs`;
  built, not yet run on Linux or the board). An upgrade never turns on a
  first guard that install held: that takes `--first-guard-on`. `sudo
  wickd uninstall` shows how wick would be taken off again, and `--apply`
  takes it off; wick's settings, journal and backups stay unless you add
  `--erase` (F-87).

### wickd updating itself (designed; refused until releases are signed)

wickd is not an Ubuntu package, so apt's signatures do not cover it. It
will update itself only like this (docs/standard.md M-05, M-06):

1. **A pinned key.** An Ed25519 public key (RFC 8032) is built into wickd
   (`programs::wickd::RELEASE_SIGNING_KEY`); it is empty today, which is why
   "Update wickd itself" is refused. Changing the key needs a new wickd
   installed by hand. The check is built (`wickd verify-release`, minisign's
   format; docs/release-signing.md); the fetch and the swap are not.
2. **A signed release.** A release is the board binary and a detached
   signature over its SHA-256, its version and its target, so a signature
   cannot be moved to another file, an older version or another board.
3. **Fetched, then checked.** The plan fetches both over HTTPS only
   (`curl --proto =https`, size-capped) into the private staging folder, and
   checks them in wickd itself before anything else: the signature against
   the pinned key, the version newer than the running one (never a
   downgrade), the target this board's.
4. **Kept, swapped, kept again.** The running binary is copied to
   `/usr/local/bin/wickd.previous`, the new one put in place with one
   rename, and wickd restarted. The keep window runs over the restart: when
   nobody presses Keep, the previous binary is put back and restarted. High
   impact, so an agent's request waits for you.

## Sources

- apt-get(8), Ubuntu 24.04 (`update`, `install --only-upgrade`, `-o`):
  https://manpages.ubuntu.com/manpages/noble/man8/apt-get.8.html
- apt(8) (`apt list --upgradable`):
  https://manpages.ubuntu.com/manpages/noble/man8/apt.8.html
- apt.conf(5) (`APT::Get::AllowUnauthenticated`,
  `Acquire::AllowInsecureRepositories`,
  `Acquire::AllowDowngradeToInsecureRepositories`, `APT::Periodic`):
  https://manpages.ubuntu.com/manpages/noble/man5/apt.conf.5.html
- sources.list(5) (`Signed-By:`, `Trusted:`, `[trusted=yes]`, the one-line
  and deb822 forms): https://manpages.ubuntu.com/manpages/noble/man5/sources.list.5.html
- apt-secure(8) (how apt checks the signed lists and each package's
  checksum), "SIGNED REPOSITORIES" (the signed Release file vouches for each
  package's checksum) and "UNSIGNED REPOSITORIES" (unsigned lists refused
  unless `Acquire::AllowInsecureRepositories` says otherwise):
  https://manpages.ubuntu.com/manpages/noble/man8/apt-secure.8.html
- Ubuntu Server documentation, automatic updates (unattended-upgrades and
  `20auto-upgrades`), "Enabling and disabling unattended upgrades" (the two
  `APT::Periodic` switches, daily at "1") and "Where to pick updates from"
  (the security suite by default):
  https://documentation.ubuntu.com/server/how-to/software/automatic-updates/
- dpkg-query(1), `--show` and `--showformat` with `${db:Status-Abbrev}`
  (the two state letters, `ii` installed):
  https://manpages.ubuntu.com/manpages/noble/man1/dpkg-query.1.html
- Debian Policy §5.6.1 (package names) and §5.6.12 (versions: epoch,
  upstream version, revision):
  https://www.debian.org/doc/debian-policy/ch-controlfields.html
- systemd-run(1) (`--unit`, `--collect`, `--no-block`, `--setenv`):
  https://manpages.ubuntu.com/manpages/noble/man1/systemd-run.1.html
- docs/standard.md M-06 (checked updates) and M-07 (the version shown).
