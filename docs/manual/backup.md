# Backup

Getting a router just right takes time: the Wi-Fi name and password, the
devices that always get the same address, the roads. A backup is a copy of
every one of those choices, kept on the router in a folder of its own. You
can also take a copy home: download it as a file to your own computer, and
bring it back later by choosing the file (or pasting its text). A copy that comes back is only put with the
others; nothing is restored until you open it and say so.

If a change goes wrong, or you move to a new router, you take out the copy
and put it back. Before anything goes back, the page opens it and shows
you, job by job, what it would change ("Channel: 149 now, 36 in the
backup"), like reading a letter before you post it. Then each job's
settings go back one job at a time, each through that job's own plan.

Some choices are secrets, like the Wi-Fi password. There are two ways to
keep them safe. Either the copy is locked with a passphrase that only you
know (like a diary with a lock: everything is inside, and nobody can read it
without the key), or the secrets are simply left out of the copy, and when
the copy goes back the router keeps the secrets it has at that moment.

Putting a copy back never changes a setting by itself. Restoring leaves
the backup's settings of each job in a waiting room on this page. From
there you send each job's settings to that job: you see its plan, you
apply it, and you have a short time to press Keep, like every other change
on this router. Nothing in the waiting room is used until then, not even
when the router starts again.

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
  (the list of jobs in the program). Each of those files is named one by one
  in what this job may read, so `/etc/wick/wickd.json` is outside it: never
  in a copy, never read by this job, never written by a restore. That file
  holds the admin password's hash, the agents' tokens, how much each token
  may do and where the pages answer; a restore that wrote it could give an
  agent more power than you gave it (docs/standard.md F-08, D-08). A copy
  that holds settings under the name `wickd` is refused, and says why.
- **Sealing** (the gpg way) uses OpenPGP symmetric encryption, made by the
  GnuPG program: `gpg --symmetric --cipher-algo AES256 --armor`. A key is
  made from the passphrase (iterated and salted, so guessing is slow) and
  the copy is encrypted with AES-256 in an integrity-protected packet: if one
  byte of the copy is changed, opening it fails instead of giving changed
  settings. `--armor` writes it as letters and digits (ASCII armour,
  `<name>.json.asc`), so the page can show it and you can paste it back.
  Copies sealed before that (`<name>.json.gpg`, raw bytes) still open.
  RFC 9580 describes the current OpenPGP format.
- **Leaving secrets out** (the plain way). A key is secret if it is the key
  of one of the job's password fields (the Wi-Fi job's `password`), or, as a
  second net, if its value is text and its name contains `password`,
  `passphrase`, `secret`, `psk`, `private_key` or `token`. Each one is
  removed, at any depth under `settings` and `way_settings`, and its place
  is written under `left_out`.
- **Opening.** First the copy is **opened** into a private staging folder,
  `/var/lib/wick/backup-staging/` (unsealed with the passphrase, or copied
  if it is plain). The page then reads it and checks it strictly: not
  larger than "Largest backup"; the right format and version; every file
  belongs to a job this router knows (so a name can never be a path such as
  `../wickd`) and names one of that job's ways; nothing but `way`,
  `settings` and `way_settings` inside; no settings file larger than wickd
  reads (256 KiB); and each file loads into its own job, which checks it as
  it would a settings file of its own (its types, its limits). A plain
  copy's left-out secrets are filled in from the router's settings files as
  they are now; if the router has none for one of them, that file is
  refused (the secret would come back empty).
- **What it would change.** For every job in the opened copy, the page
  compares the backup's settings with the settings kept now, place by
  place (`settings.channel`: 149 kept now, 36 in the backup). A secret is
  compared too, but both values are shown as `(hidden)`. A job whose
  settings are for another way than the one this router uses gets that
  job's way choice on its form when the two ways hand the job to each other
  (its plan is then a handover, A67); otherwise it is marked "cannot be
  planned here".
- **Restoring** leaves the backup's settings of every job that differs in a
  waiting room, `/etc/wick/restored/<job id>.json` (a folder readable by
  wickd's user only), and closes the opened copy. That is all: no job uses
  the waiting room, and `wickd apply-kept`, which puts back at boot what
  the kernel forgets, reads only the settings you kept,
  `/etc/wick/<job id>.json`. A restore nobody reviewed can therefore never
  be applied by a restart.
- **Each job's own plan.** The page shows, for every job waiting, what
  differs and that job's own form, filled in with the backup's values.
  Sending it is exactly as if you had typed them on that job's page: the
  job checks them, shows its plan with its impact, and you apply and keep
  it there. Forms never show a secret: when a secret differs, type it to
  restore it, or leave it empty to keep the one in use. When a job's plan
  is kept, its differences leave the list; one that stays has no field on
  any page and changes only by a hand edit of that job's settings file.
  This job's own settings (its parameters) are copied but never restored.

## The ways

Two ways do this job. The first that can run is used: the gpg way when
`gpg` is installed, else the plain way.

One way does the job at a time: the one wickd found running when it
first started (or, when none was running, the first that can run here).
The form offers no way choice. Switching needs a handover plan (stop one
program, start the other, architecture A67), which this job's ways do not
write yet, so it is not offered; a settings file edited by hand to name the
other way is refused, and the page says why (A31).

### Sealed with a passphrase (gpg)

Trade-off: every secret is in the copy, sealed with a passphrase
(AES-256), so a restore can bring everything back; forget the passphrase
and the copy cannot be opened by anyone, and it needs the gpg program.

- Needs: `gpg` (`apt install gpg`) and `install` (`apt install coreutils`).
- Reads: each job's settings file in `/etc/wick`, named one by one, the
  list of copies (`ls -1 -- /var/lib/wick/backups`), the clock
  (`date -u +%Y-%m-%dT%H:%M:%SZ`), an opened copy
  (`/var/lib/wick/backup-staging/restore.json`), the restored settings
  waiting in `/etc/wick/restored/`, and the copy you asked to see.
- Its own settings: the passphrase, typed twice, for one plan. It is never
  stored: not in `backup.json`, not in the journal, not on the plan page.
- Copies are called `/var/lib/wick/backups/<name>.json.asc`. It can open
  plain copies, and sealed ones made as raw bytes (`<name>.json.gpg`), too.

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
  whether its settings are the same as kept, or what differs (each place,
  the value kept now and the value in the backup, secrets as `(hidden)`),
  and how many secrets would be kept from the router. If the copy failed a
  check, the reasons, and that it cannot be restored.
- **Restored settings waiting for their plans**: every job waiting, what
  still differs, and that job's own form filled in with the backup's
  values, to check its plan.
- **A backup to keep off the router**: the copy named in "Point to this
  backup", with its download link. Its text is never on this page: the page
  is also what an agent's look reads, and a copy sealed with a passphrase an
  agent knew would hand it every secret (round-3 judging WB3-04). The link
  works only for you, logged in (`/backups/<name>`).
- **Backup files**: a "Download" link for each kept copy written as text
  (sealed `.json.asc`, or plain `.json`), and the link "Bring back a backup
  from a file on this computer". That form takes a name and the file; a
  file that is not a backup (or a name already taken) is answered on the
  same form, the problem under its field and the name kept, before any plan
  is made. A copy sealed as raw bytes (`.json.gpg`)
  can be opened here, not downloaded. wickd draws this card itself (the
  backup job's `About::wickd` card; `server/src/backups.rs`).
- **Factory reset**: which jobs' settings differ from their defaults, and
  what a reset leaves alone.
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
| `copies_kept` | Copies kept on the router | backup archives in the backups folder | count |
| `settings_files` | Settings files a copy holds | job settings files found | count |
| `settings_unreadable` | Settings files that cannot be read | settings files that are not a JSON object | a state, in words |
| `restores_waiting` | Restored settings waiting | restored job settings awaiting a plan | count |
| `copies_sealed` | Copies are sealed | encrypted with a passphrase (gpg) | a state, in words |
<!-- end of the numbers -->

Beside them, the page shows these facts: how many copies are kept out of "Most backups kept", how many other files are in the folder, and how many secrets a restore would keep from the router.

## Settings

The action, the name, a pasted backup and the passphrase are for one plan
only and are never stored. Only the copy shown and the three numbers under
Advanced details are kept, in `backup.json`.

### What to do

One action per plan:

- **Nothing**: only save the copy shown and the numbers under Advanced
  details.
- **Make a backup now**: needs a new name (and, with the gpg way, the
  passphrase twice).
- **Add the backup pasted below to the kept ones**: needs a new name and
  the whole text in "Paste a backup".
- **Open a backup to check it before restoring**: needs the name of a kept
  copy (and, for a sealed one, its passphrase). Only one copy can be open
  at a time.
- **Restore the opened backup**: leaves its settings of each job that
  differs waiting on this page, for that job's own plan (low impact: no
  setting in use changes).
- **Close the opened backup without restoring**: removes the opened copy.
- **Forget the restored settings waiting on this page**: removes them;
  the kept settings stay as they are.
- **Factory reset** (row 98): leaves every other job's defaults waiting on
  this page, for each job whose kept settings differ from them, exactly as
  a restore leaves a backup's: each default names the way the job runs
  now, and each job's own plan (with its own impact) puts it in place
  when you apply and keep it, one job at a time. Nothing is wiped. What
  stays: `wickd.json` (the admin password, the agents' tokens, where the
  pages answer), the journal, the kept backups, the usage history, the TLS
  certificate, this job's own settings, and Ubuntu with its programs. A
  backup must not be open and nothing may be waiting, since it uses the
  same waiting room. To erase those too (to give the router away), stop
  wickd and run `sudo wickd reset` on the router (round-3 judging WB3-12):
  it asks you to type `erase`, then removes `wickd.json` (the admin
  password's hash, the agents' tokens), every job's settings, the kept
  firewall tables, settings waiting from a restore, the journal and its
  key, the backups, the usage history and the TLS key, by name only, so a
  folder named by mistake loses nothing that is not wick's. It says what
  it cannot erase: Ubuntu, NetworkManager's profiles (Wi-Fi passwords,
  WireGuard keys), dnsmasq's leases, hostapd's files, and the root
  helper's own journal. The next start is a first start; at the next boot
  only wick's first guard runs.

Expert note: backup action (not stored).

### Backup name

The name of a new copy, or of the copy to open, as listed on this page:
lower-case letters, digits and `-`, 1 to 48, starting with a letter or a
digit, like `2026-12-01` or `before-new-wifi`. It becomes part of a file
name and a command argument, so nothing else is allowed in it: no `/`, no
`.`, never a leading `-`. A new name must not be one a copy already has.
Expert note: archive name (not stored).

### Paste a backup

To bring back a copy you kept off the router: paste its whole text here,
give it a name in "Backup name", and choose "Add the backup pasted below to
the kept ones". A sealed copy starts with `-----BEGIN PGP MESSAGE-----`, a
plain one with `{`. The page checks it is whole (only base64 lines between
the first and last line of a sealed one; this job's format for a plain
one) and writes it into the backups folder, where you open it like any
other. A pasted plain copy is shown on the plan page with every secret as
`(hidden)`. Its size is limited by "Largest backup" and by the server's
"Largest request" (`request_limit_kib`, 64 KiB unless raised in
`wickd.json`), which cuts first: a bigger copy needs it raised, for the form
and for a file alike. Expert note: backup text: ASCII-armoured OpenPGP or
plain JSON (not stored).

### Point to this backup

The name of a kept copy to point to at the bottom of this page, with the
link that downloads it as a file of the same name to your own computer
(`nightly.json.asc`). Only you, logged in, can follow the link; no agent's
token reaches it, and the copy's text is never on the page. A sealed copy
is unreadable without its passphrase; a plain one has no secrets. Copies
sealed as raw bytes (`.json.gpg`) cannot be downloaded: open one and make
a new backup. Choosing it runs nothing. Expert note: export (stored).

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

The biggest copy this page makes, takes in or opens. A bigger one is refused, so a
broken or hostile file cannot fill the router's memory. Unit: KiB.
Default 2048, range 64 to 10240.

### Shortest passphrase

The fewest characters a passphrase that seals a copy may have. A few
unrelated words make a long one that is easy to remember. Unit:
characters. Default 15, range 8 to 128.

## Exactly what Apply does on the board

### Make a backup, gpg way (high impact)

One step, "Seal a copy of the settings of N jobs as `<name>.json.asc`":

```
install -d -m 700 /var/lib/wick/backups
install -d -m 700 /var/lib/wick/backup-staging
write /var/lib/wick/backup-staging/passphrase       (owner-only; shown as (hidden))
write /var/lib/wick/backup-staging/settings.json    (owner-only; shown as (hidden))
gpg --batch --yes --pinentry-mode loopback --passphrase-file /var/lib/wick/backup-staging/passphrase --symmetric --cipher-algo AES256 --armor --output /var/lib/wick/backups/<name>.json.asc /var/lib/wick/backup-staging/settings.json
remove /var/lib/wick/backup-staging/settings.json
remove /var/lib/wick/backup-staging/passphrase
```

The plan page shows neither the passphrase nor the plain copy (the copy
holds other jobs' secrets). It is **high impact** (round-3 judging WB3-04):
the copy holds every secret (Wi-Fi passwords, the PPPoE login, tokens),
sealed with the passphrase given, so whoever knows that passphrase reads
them all. An agent may propose one, but it waits for your approval (with
your password asked again), and the approval names the agent: approve only
if you want that agent to be able to read every secret. The step's notice says both halves:
nothing anyone uses changes (no device is cut off), but the copy holds every secret, which is why
it is high impact. The other backup actions are low impact, and an agent may run them by itself:
a plain copy (no secrets), adding a pasted copy, opening, closing, restoring (it only leaves
settings waiting, each for its job's own plan, which that job rates) and forgetting. `install -d -m 700` makes each folder readable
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

### Add a pasted backup (low impact)

One step, "Keep the pasted backup as `<name>.json.asc`" (or `<name>.json`):

```
install -d -m 700 /var/lib/wick/backups
write /var/lib/wick/backups/<name>.json.asc
```

Undo removes it. Text that is not a backup gets one problem under the box, saying what is
wrong with it (a sealed copy starts with `-----BEGIN PGP MESSAGE-----`, a plain one with `{`);
an empty box gets "Paste the whole text of the backup to add."

### Open a backup (low impact)

A sealed copy (gpg way):

```
install -d -m 700 /var/lib/wick/backup-staging
write /var/lib/wick/backup-staging/passphrase       (owner-only; shown as (hidden))
gpg --batch --yes --pinentry-mode loopback --passphrase-file /var/lib/wick/backup-staging/passphrase --decrypt --output /var/lib/wick/backup-staging/restore.json /var/lib/wick/backups/<name>.json.asc
remove /var/lib/wick/backup-staging/passphrase
```

A plain copy (either way):

```
install -d -m 700 /var/lib/wick/backup-staging
cp -- /var/lib/wick/backups/<name>.json /var/lib/wick/backup-staging/restore.json
```

Undo removes the opened copy (and the passphrase file). A wrong passphrase
makes `gpg` fail, the step is undone, and the reply says so.

(A copy sealed as raw bytes, `<name>.json.gpg`, opens with the same
command.)

### Restore the opened backup (low impact)

One step, "Leave the opened backup's settings of ... waiting on the Backup
page, each for its own plan":

```
install -d -m 700 /etc/wick/restored
write /etc/wick/restored/<job id>.json   (one per job whose settings differ; each secret shown as (hidden))
remove /etc/wick/restored/<job id>.json  (only for settings an earlier restore left that this one does not hold)
remove /var/lib/wick/backup-staging/restore.json
```

The plan page shows each restored file whole, except every secret value,
which is `(hidden)`; a file with a secret is written owner-only. Undo: the
applier removes what was written and puts back what was replaced, then
removes the opened copy again. If no job's settings differ and nothing is
waiting, the only step closes the opened copy.

It is low impact because nothing in use changes: not now, and not at the
next start. Each job's settings then go through that job's own plan, which
that job rates: changing the Wi-Fi or the firewall that way is high impact,
so an agent's plan waits for your approval there.

### Forget the restored settings (low impact)

```
remove /etc/wick/restored/<job id>.json   (one per job waiting)
```

Undo puts them back.

### Close the opened backup (low impact)

```
remove /var/lib/wick/backup-staging/restore.json
```

Undo puts it back.

### Download a copy (no plan)

The "Download" link (`GET /backups/<name>`) runs nothing and changes
nothing: wickd reads the kept copy through this job's own way (so only a
file its declaration lets it read), and the browser saves it under its own
name, `<name>.json.asc` or `<name>.json` (`Content-Disposition:
attachment`, never cached). A sealed copy stays sealed in the file: the
passphrase never leaves the router. A plain copy holds no secret. The
journal says who downloaded which copy, from which address. Only the
logged-in owner may download; an agent's token never reaches this link.

### Bring back a copy from a file (low impact)

"Bring back a backup from a file on this computer" (`GET /backups`) asks for
a name and the file. Sending it (`POST /backups`, a `multipart/form-data`
form with the page's CSRF token) only makes this job's plan "Add the backup
pasted below to the kept ones" with the file's text: the same checks as a
pasted backup (its shape, "Largest backup", a new name), and the same one
step as "Add a pasted backup" above, which you read and apply like any
plan. A file that is not text is refused. The whole request must fit in
the server's "Largest request" (`request_limit_kib`, 64 KiB unless you
raise it). Only the logged-in owner may send it.

### What you will notice

Nothing, while backups are made, added, opened or restored. Each job you
then plan from the waiting room changes like any change on its own page,
and its plan says what people will notice.

## Safety notes

- **wickd.json is never in a copy and never restored.** A copy can only
  hold files named after the jobs this router knows; a copy that holds
  anything else is refused when it is opened. The declaration names every
  job's settings file one by one, so even a mistake in this job could not
  read `wickd.json`, and it may write no file in `/etc/wick` but the
  waiting room. Restoring never changes the admin password, the agents'
  tokens or where the pages answer.
- **A restore is reviewed before it is used.** Restoring only fills the
  waiting room. Every job's settings go back through that job's own checks,
  plan, apply and keep, and the next start (`wickd apply-kept`) puts back
  only what you kept.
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
- **Each job's restore goes through the same plan, apply and keep as every
  change.** If you do not press Keep, that job's settings stay as they were.
- **Personal data.** A copy holds your device list (hardware addresses and
  names). Both folders are readable by wickd's user only.
- **Files go through the same plan.** A downloaded copy leaves through this
  job's own declaration, and a file brought back only becomes the plan to
  keep it with the others: no route writes a settings file.
- **Not built yet:** restoring a secret without typing it (forms never carry
  secrets), offering each job's restored settings whole on that job's own
  page, removing old copies from the page, and a wipe of `wickd.json`,
  the journal and the history (no job may touch `wickd.json`; the factory
  reset says what stays instead).

## Sources

- GnuPG manual, options `--symmetric`, `--cipher-algo`, `--passphrase-file`,
  `--pinentry-mode`, `--batch` and `--armor`:
  https://www.gnupg.org/documentation/manuals/gnupg/GPG-Esoteric-Options.html
- RFC 9580, OpenPGP: §3.7.1.3 (iterated and salted string-to-key: the key
  made from the passphrase), §5.3 (the symmetric-key encrypted session key
  packet), §5.13 (the integrity-protected encrypted data packet: a changed
  byte makes opening fail), §6.2 (ASCII armour):
  https://www.rfc-editor.org/rfc/rfc9580.html
- RFC 7578, `multipart/form-data`: §4.1 (the boundary), §4.2 (each part's
  `Content-Disposition` and its `name`): https://www.rfc-editor.org/rfc/rfc7578.html
- RFC 6266, `Content-Disposition` in HTTP: §4.2 (`attachment`), §4.3
  (`filename`): https://www.rfc-editor.org/rfc/rfc6266.html
- GNU coreutils manual, `install` (`-d`, `-m`):
  https://www.gnu.org/software/coreutils/manual/html_node/install-invocation.html
- docs/standard.md F-08 (backup confidentiality and safe restore) and F-10;
  docs/research/networking-sources.md section 18 (backup and restore
  through validate and rollback).
