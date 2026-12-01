# Backup

Getting a router just right takes time: the Wi-Fi name and password, the
devices that always get the same address, the roads. A backup is a copy of
every one of those choices, kept on the router in a folder of its own.

If a change goes wrong, or you move to a new router, you take out the copy
and put it back. Before it goes back, the page opens it and shows you what
it holds and what it would change, like reading a letter before you post
it.

Some choices are secrets, like the Wi-Fi password. There are two ways to
keep them safe. Either the copy is locked with a passphrase that only you
know (like a diary with a lock: everything is inside, and nobody can read it
without the key), or the secrets are simply left out of the copy, and when
the copy goes back the router keeps the secrets it has at that moment.

Putting a copy back is a big change, so it works like every other big
change on this router: you see the plan, you apply it, and you have a short
time to press Keep. If you don't, everything goes back to how it was.

## How it really works

Each job keeps its settings in one file in the settings folder,
`/etc/wick/<job id>.json` (for example `/etc/wick/wireless-network.json`).
A backup is one JSON document that holds every one of those files:

```
{
  "format": "wick-backup",
  "version": 1,
  "made": "2026-12-01T00:35:58Z",
  "files": { "wireless-network": { "way": "hostapd", "settings": { ... } }, ... },
  "left_out": { "wireless-network": [["settings", "password"]] }
}
```

`made` is the router's clock (UTC) when the copy was made; on a board with
no battery clock it is only right after the clock was set from the network.
`left_out` is only in plain copies: where each secret was taken out.

- **Which files.** Only the settings files of the jobs this router knows
  (the list of jobs in the program). The paths are built from those job ids
  and nothing else, so `/etc/wick/wickd.json` is never in a copy and never
  written by a restore. That file holds the admin password's hash, the
  agents' tokens and how much each token may do; a restore that wrote it
  could give an agent more power than you gave it (docs/standard.md F-08,
  D-08).
- **Sealing** (the gpg way) uses OpenPGP symmetric encryption, made by the
  GnuPG program: `gpg --symmetric --cipher-algo AES256`. A key is made from
  the passphrase (iterated and salted, so guessing is slow) and the copy is
  encrypted with AES-256 in an integrity-protected packet: if one byte of
  the copy is changed, opening it fails instead of giving changed settings.
  RFC 9580 describes the current OpenPGP format.
- **Leaving secrets out** (the plain way). A key is secret if it is the key
  of one of the job's password fields (the Wi-Fi job's `password`), or, as a
  second net, if its value is text and its name contains `password`,
  `passphrase`, `secret`, `psk`, `private_key` or `token`. Each one is
  removed, at any depth under `settings` and `way_settings`, and its place
  is written under `left_out`.
- **Restoring** happens in two plans. First the copy is **opened** into a
  private staging folder, `/var/lib/wick/backup-staging/` (unsealed with
  the passphrase, or copied if it is plain). The page then reads it and
  checks it strictly: the right format and version; every file belongs to
  a job this router knows and names one of that job's ways; nothing but
  `way`, `settings` and `way_settings` inside; not larger than "Largest
  backup". A plain copy's left-out secrets are filled in from the router's
  settings files as they are now; if the router has none for one of them,
  that file is refused (the secret would come back empty). Only when the
  opened copy passes can the second plan, **restore**, run.
- **After a restore.** Restore writes the settings files and nothing else.
  When you press Keep, wickd loads every job's settings from
  `/etc/wick` again. Each job's page then shows the plan that would make
  the machine match its restored settings; nothing on the machine changes
  until you apply and keep that plan there, job by job. This job's own
  settings (its parameters) are copied but not restored: Keep saves them at
  the same moment.

## The ways

Two ways do this job. The first that can run is used: the gpg way when
`gpg` is installed, else the plain way.

### Sealed with a passphrase (gpg)

Trade-off: every secret is in the copy, sealed with a passphrase
(AES-256), so a restore brings everything back; forget the passphrase and
the copy cannot be opened by anyone, and it needs the gpg program.

- Needs: `gpg` (`apt install gpg`) and `install` (`apt install coreutils`).
- Reads: every job's settings file in `/etc/wick`, the list of copies
  (`ls -1 -- /var/lib/wick/backups`), the clock
  (`date -u +%Y-%m-%dT%H:%M:%SZ`) and an opened copy
  (`/var/lib/wick/backup-staging/restore.json`).
- Its own settings: the passphrase, typed twice, for one plan. It is never
  stored: not in `backup.json`, not in the journal, not on the plan page.
- Copies are called `/var/lib/wick/backups/<name>.json.gpg`. It can open
  plain copies too.

### Plain, secrets left out

Trade-off: needs no extra program and no passphrase to remember, and you
can read the copy; every secret (the Wi-Fi password, keys) is left out, so
a restore keeps the router's secrets of that moment and cannot bring back
lost ones.

- Needs: `install` (`apt install coreutils`).
- Reads: the same as the gpg way.
- Copies are called `/var/lib/wick/backups/<name>.json`. It cannot open a
  sealed copy (it has no passphrase).

## What this page shows

- **Make a backup**: whether this way seals copies or leaves secrets out
  (and then, job by job, which keys it leaves out), which jobs' settings a
  copy made now would hold, the reminder that `wickd.json` is never in a
  copy, where the facts were read from, and anything that could not be
  read.
- **Backups kept on this router**: each copy's name, whether it is sealed
  or plain, and its file, with how many are kept out of "Most backups
  kept". Other files in the folder are counted, not listed.
- **Restore**: when a copy is open, when it was made and, job by job,
  whether restoring would replace that job's settings or find them already
  the same, and how many secrets would be kept from the router. If the copy
  failed a check, the reasons, and that it cannot be restored.
- **Factory reset**: not built yet, and why.
- The settings form, what this way may read and change on the machine, and
  what was read just now.

## Settings

The action, the name and the passphrase are for one plan only and are
never stored. Only the three numbers under Advanced details are kept, in
`backup.json`.

### Way

Which way does the job: sealed with a passphrase (gpg), or plain with the
secrets left out. Each way's trade-off is listed at the top of the page.
Switching ways is not written yet: the way is the one wickd chose when it
first started (gpg when it is installed). Expert note: implementation.

### What to do

One action per plan:

- **Nothing**: only save the numbers under Advanced details.
- **Make a backup now**: needs a new name (and, with the gpg way, the
  passphrase twice).
- **Open a backup to check it before restoring**: needs the name of a kept
  copy (and, for a sealed one, its passphrase). Only one copy can be open
  at a time.
- **Restore the opened backup**: puts its settings back (high impact).
- **Close the opened backup without restoring**: removes the opened copy.

Expert note: backup action (not stored).

### Backup name

The name of a new copy, or of the copy to open, as listed on this page:
lower-case letters, digits and `-`, 1 to 48, starting with a letter or a
digit, like `2026-12-01` or `before-new-wifi`. It becomes part of a file
name and a command argument, so nothing else is allowed in it: no `/`, no
`.`, never a leading `-`. A new name must not be one a copy already has.
Expert note: archive name (not stored).

### Passphrase

Only with the gpg way. It seals a new copy, or opens a sealed one. Choose a
few unrelated words (at least "Shortest passphrase" characters) and keep
them somewhere safe: without the passphrase nobody can open the copy, not
even you. It is written only into a file in the private staging folder,
readable by wickd's user alone, for the one `gpg` run that needs it, and
removed in the same step; it is never on a command line, where other users
of the router could read it. Expert note: OpenPGP symmetric passphrase
(never stored).

### Passphrase again

Only with the gpg way, when making a copy: the same passphrase once more,
so a typing mistake cannot lock the copy for ever. Expert note:
confirmation (never stored).

### Most backups kept

How many copies may be kept on the router. A new one is refused when there
are this many; remove an old one from `/var/lib/wick/backups` first.
Unit: backups. Default 10, range 1 to 100.

### Largest backup

The biggest copy this page makes or opens. A bigger one is refused, so a
broken or hostile file cannot fill the router's memory. Unit: KiB.
Default 2048, range 64 to 10240.

### Shortest passphrase

The fewest characters a passphrase that seals a copy may have. A few
unrelated words make a long one that is easy to remember. Unit:
characters. Default 15, range 8 to 128.

## Exactly what Apply does on the board

### Make a backup, gpg way (low impact)

One step, "Seal a copy of the settings of N jobs as `<name>.json.gpg`":

```
install -d -m 700 /var/lib/wick/backups
install -d -m 700 /var/lib/wick/backup-staging
write /var/lib/wick/backup-staging/passphrase       (owner-only; shown as (hidden))
write /var/lib/wick/backup-staging/settings.json    (owner-only; shown as (hidden))
gpg --batch --yes --pinentry-mode loopback --passphrase-file /var/lib/wick/backup-staging/passphrase --symmetric --cipher-algo AES256 --output /var/lib/wick/backups/<name>.json.gpg /var/lib/wick/backup-staging/settings.json
remove /var/lib/wick/backup-staging/settings.json
remove /var/lib/wick/backup-staging/passphrase
```

The plan page shows neither the passphrase nor the plain copy (the copy
holds other jobs' secrets). `install -d -m 700` makes each folder readable
by wickd's user only (GNU `install` sets the mode whether or not the folder
was there). Undo removes the sealed copy and both staging files again (the
applier first puts back the files the step removed, so undo removes them
once more).

### Make a backup, plain way (low impact)

One step, "Write a plain copy of the settings of N jobs as `<name>.json`,
every secret left out":

```
install -d -m 700 /var/lib/wick/backups
write /var/lib/wick/backups/<name>.json
```

The copy is shown whole on the plan page: it holds no secret, and what you
see is what is kept. Undo removes it.

### Open a backup (low impact)

A sealed copy (gpg way):

```
install -d -m 700 /var/lib/wick/backup-staging
write /var/lib/wick/backup-staging/passphrase       (owner-only; shown as (hidden))
gpg --batch --yes --pinentry-mode loopback --passphrase-file /var/lib/wick/backup-staging/passphrase --decrypt --output /var/lib/wick/backup-staging/restore.json /var/lib/wick/backups/<name>.json.gpg
remove /var/lib/wick/backup-staging/passphrase
```

A plain copy (either way):

```
install -d -m 700 /var/lib/wick/backup-staging
cp -- /var/lib/wick/backups/<name>.json /var/lib/wick/backup-staging/restore.json
```

Undo removes the opened copy (and the passphrase file). A wrong passphrase
makes `gpg` fail, the step is undone, and the reply says so.

### Restore the opened backup (high impact)

One step, "Put back the settings of ... from the opened backup":

```
write /etc/wick/<job id>.json      (one per job whose settings differ; owner-only; shown as (hidden))
remove /var/lib/wick/backup-staging/restore.json
```

Undo: the applier puts every old settings file back (and removes one that
was not there before), then removes the opened copy again. If every job's
settings are already the same, the only step closes the opened copy (low
impact).

Restore is high impact, so an agent cannot restore by itself: its plan
waits for the owner's approval on the page. After Keep, wickd loads the
restored settings; each job's own page then shows its plan, and nothing on
the machine changes until you apply and keep that plan there.

### Close the opened backup (low impact)

```
remove /var/lib/wick/backup-staging/restore.json
```

Undo puts it back.

### What you will notice

Nothing, while backups are made or opened. After a restore is kept, the
other jobs' pages show the settings from the copy, each with a plan
waiting to make the machine match.

## Safety notes

- **wickd.json is never in a copy and never restored.** A copy can only
  hold files named after the jobs this router knows; a copy that holds
  anything else is refused when it is opened. (Its declaration allows
  `/etc/wick/*.json`, a pattern that would also match `wickd.json`; the job
  never builds that path.)
- **Secrets never travel on a command line or onto a page.** The passphrase
  goes into an owner-only file for one `gpg` run and is removed in the same
  step; plain copies of the settings are shown as `(hidden)` and live only
  in the owner-only staging folder. The undo record (`pending-apply.json`,
  owner-only) keeps a copy of the removed staging files until Keep, like
  any file a plan changes.
- **Integrity.** A sealed copy that was changed fails to open. A plain copy
  has no seal: a changed plain copy is checked strictly when opened (format,
  known jobs and ways, nothing extra, size), and what it would write is
  shown before anything runs.
- **Bounded.** Copies larger than "Largest backup" are neither made nor
  opened, and at most "Most backups kept" are kept.
- **Restore goes through the same plan, apply and keep as every change.**
  If you do not press Keep, every settings file goes back.
- **Personal data.** A copy holds your device list (hardware addresses and
  names). Both folders are readable by wickd's user only.
- **Not built yet:** downloading or uploading a copy through the page (copy
  it with `scp` for now), removing old copies from the page, and the
  factory reset (it must also remove the admin password and the agents'
  tokens in `wickd.json`, which no job may touch).

Sources: GnuPG manual, options `--symmetric`, `--cipher-algo`,
`--passphrase-file`, `--pinentry-mode` and `--batch`
([gnupg.org](https://www.gnupg.org/documentation/manuals/gnupg/GPG-Esoteric-Options.html));
RFC 9580, OpenPGP ([rfc-editor.org](https://www.rfc-editor.org/rfc/rfc9580.html));
docs/standard.md F-08 (backup confidentiality and safe restore) and F-10;
docs/research/networking-sources.md section 18 (backup and restore through
validate and rollback).
