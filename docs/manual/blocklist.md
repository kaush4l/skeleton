# Blocklist

Many ads and trackers on web pages and in apps come from a few thousand
names, like `ads.example.com`. Kind people around the world keep lists of
those names.

When a device at home asks the router for the number of a name on such a
list, the router answers "nothing here". The ad never loads, on every phone,
tablet and television at home at once, with nothing to install on them.

Sometimes a list blocks something you need, like a shop's link or an app's
login. Then you write that name on your own **allow** list, and the allow
list always wins. You can also write names to block yourself.

None of the lists is on until you choose one. The page shows each list's
licence, because their authors set different rules for them.

## How it really works

This is a DNS sinkhole. The router's name server (dnsmasq, see Name lookup)
reads one more hosts file in wick's shared folder,
`/etc/wick/dnsmasq/hosts.d/blocklist`, and answers each name in it with the
unspecified addresses: `0.0.0.0` for IPv4 and `::` for IPv6. Both are
needed, or a device would reach the tracker over IPv6. `0.0.0.0` rather than
`127.0.0.1` fails at once and reaches no web server on the device itself
(StevenBlack's README gives this reason).

- **Lists** come in two formats this page reads: hosts lines
  (`0.0.0.0 ads.example.com`) and plain domains (one name per line). `#` and
  `!` comments are ignored. Every name must be a whole DNS name (letters,
  digits and `-` in labels joined by dots; at least two labels). Anything
  else (`localhost`, `*.example.com`, a web address, adblock rules) is
  refused and counted, never guessed at.
- **The address column of a hosts list is ignored.** A list could map
  `bank.example` to a stranger's address; this page only ever answers
  `0.0.0.0` and `::`.
- **A name means what its list says.** On StevenBlack's hosts list a name
  is that name only, and a hosts file matches exactly that. OISD's and
  Hagezi's lists here are wildcard lists: a name stands for itself and
  every name under it (`tracker.example` blocks `x.tracker.example` too).
  A hosts file cannot say that, so their names go in a dnsmasq drop-in of
  their own as `local=/<name>/` lines, which dnsmasq answers, for the name
  and everything under it, from local data only ("no such place").
  dnsmasq reads drop-ins only when it starts, so **a change to the wildcard
  names restarts the home network** (high impact: every device drops for a
  few seconds). A wildcard name that would cover something the router
  needs (`ubuntu.com` covers its time and update servers) or a name you
  allowed (above it or below it) is left out: the page lists it with the
  names kept reachable.
- **The allow list wins**, for a name and every name under it. So do the
  router's own needs: its time servers, Ubuntu's update servers, the
  connectivity check, Tailscale (the board's admin path), the list sources,
  and the DNS over TLS servers name lookup set (read from its file). A list
  can never cut the router off them.

What it cannot stop: devices that use their own encrypted DNS, apps that
connect to fixed addresses, and ads served from the same name as the page
itself.

## The ways

### NetworkManager's dnsmasq, a hosts file of blocked names

Trade-off: every device at home is covered at once and nothing extra runs;
it cannot see devices that use their own encrypted DNS or fixed addresses,
a change to a wildcard list restarts the home network, and lists are
fetched again only when the owner, or a schedule the owner approved, asks.

- Needs: `curl` (`apt install curl`), `nmcli` and `dnsmasq`.
- Reads: the home profile, `ip -j addr` and `iw dev` (to restart the bridge
  and its access points the first time), wick's shared drop-in, each list's
  download in `/var/lib/wick-blocklist/`, the blocklist file, its wildcard
  drop-in (`/etc/NetworkManager/dnsmasq-shared.d/wick-blocklist.conf`), and
  name lookup's DNS over TLS file.
- Its own setting: the home profile's name (`wick-lan`), in
  `blocklist.json` under `way_settings`.

The lists this page offers (checked 2026-11-30):

| List | Address | Format | Licence |
|---|---|---|---|
| StevenBlack unified hosts (ads and malware) | `https://raw.githubusercontent.com/StevenBlack/hosts/master/hosts` | hosts | MIT for the repository; it merges lists that keep their own terms, some for non-commercial use only |
| OISD small | `https://small.oisd.nl/domainswild2` | wildcard domains (a name and everything under it) | GPL-3.0 (linked from the list's header; the web site states no other terms) |
| Hagezi Light | `https://cdn.jsdelivr.net/gh/hagezi/dns-blocklists@latest/wildcard/light-onlydomains.txt` | wildcard domains (a name and everything under it) | GPL-3.0 |

On that day StevenBlack's list held 80,616 names (2.4 MB), OISD small
63,734 and Hagezi Light 80,118. The lists are never part of the program:
they are fetched when you choose them.

## What this page shows

- **Blocking now**: how many names the router answers with nothing, or
  "off". "Read from" says where this came from. When the blocklist's own
  files cannot be read, it says "not known", never "off", and nothing is
  planned (round-2 board run, BD-05); a download that cannot be read is
  "not known" too, never "not fetched".
- **Lists**: each list, whether you chose it, its download (names, lines
  refused, size) or "not fetched yet", and its licence.
- How to fetch the lists again on a timer: two Schedules lines (below).
- The names the lists held that were kept reachable because the router
  needs them, and how many names are on your own two lists.

## Settings

### Use StevenBlack unified hosts (ads and malware)

On: fetch this list and block its names. Licence: MIT for the repository;
some of the lists it merges are for non-commercial use only. Expert note:
hosts format.

### Use OISD small

On: fetch this list and block its names, each with every name under it.
A change to its names restarts the home network. Licence: GPL-3.0. Expert
note: wildcard domains (`domainswild2`), written as `local=/<name>/`.

### Use Hagezi Light

On: fetch this list and block its names, each with every name under it.
A change to its names restarts the home network. Licence: GPL-3.0. Expert
note: wildcard domains, written as `local=/<name>/`.

### Names to allow

One name per line, like `example.com`. It and every name under it are never
blocked, whatever the lists say. Expert note: allowlist.

### Names to block

One name per line, like `ads.example.com`, blocked exactly (not the names
under it), unless it is also allowed. A single name or a top-level domain is
refused, and so is a name the router needs. Expert note: own blocklist.

### Fetch the chosen lists again now

On: this plan downloads every chosen list again. The new copies are used
with the next Apply, after they were read and checked. It is a request, not
a setting: it is never stored. Expert note: refresh, download again.

### Use the downloaded lists now

On: this plan writes the blocked names from the lists downloaded last, even
when the file looks the same. With the switch above it makes a refresh the
Schedules page can drive, in two lines (each plan has the same shape every
time, so you approve it once when you keep the timetable):

```
lists-fetch sun 04:00 blocklist fetch_now=on
lists-use sun 04:15 blocklist use_downloaded=on
```

A failed download leaves the last good copy in use. It is a request, never
stored, low impact (dnsmasq re-reads the file; nobody drops). It never
restarts the home network for wildcard names already in place; when a
wildcard list's names did change, that plan restarts it (high impact), and
a schedule approved without that restart is not run, and you are told.
Expert note: rebuild the blocklist from the last download.

### Largest list download

A list bigger than this is not downloaded: curl stops at this size, even in
the middle of a download. wickd also reads at most its `answer_limit_kib`
(4096 KiB unless changed) of a download back. Unit: KiB. Default 4096, range
64 to 65536.

### Longest a download may take

A download still running after this long is stopped, and the list in use
stays as it was. wickd's own command time limit (20 seconds unless changed)
also applies. Unit: seconds. Default 15, range 5 to 300.

### Most blocked names

The most names the blocklist file may hold. Each name costs about 47 bytes in
the file (one IPv4 and one IPv6 answer, eight names to a line), and wickd
writes at most `answer_limit_kib` (4096 KiB unless changed) per file, so about
85,000 names fit. One of the lists above fits; two together usually do not.
To use more, raise this and `answer_limit_kib` in `wickd.json` together. Unit:
names. Default 85000, range 1000 to 2000000.

### Most names in your own lists

How many names your allow list and your block list may each hold. A form
field also takes at most 16 KiB, about a thousand names. Unit: names. Default
500, range 1 to 2000.

## Exactly what Apply does on the board

Choosing a list fetches it first. One low-impact step per list:

```
curl --disable --proto =https --tlsv1.2 --fail --silent --show-error --create-dirs --max-filesize 4194304 --max-time 15 --output /var/lib/wick-blocklist/stevenblack.download https://raw.githubusercontent.com/StevenBlack/hosts/master/hosts
```

`--disable` (first) reads no curl configuration file; `--proto =https`
allows HTTPS and nothing else, with the certificate checked; `--fail` makes
an HTTP error a failed step; `--max-filesize` stops at the size cap even while
downloading (curl 8.4.0 and later; Ubuntu 24.04 has 8.5.0). Each list's whole
command is written in this way's declaration, so no other address can be
fetched. Undo removes the download. Nothing reads the download yet: the list
in use stays as it was.

The next Apply (when every chosen list is downloaded) reads each download,
checks every line, and writes one low-impact step:

```
# Written by wick-router (blocklist). Each name is answered with nothing; change the lists on the Blocklist page.
0.0.0.0 ads.example.com mine.example.com tracker.example.net
:: ads.example.com mine.example.com tracker.example.net
```

dnsmasq reads the folder by itself, so nobody drops. With no list and no own
name left, the file is removed. Undo puts the old file back.

The first time a list is used, wick's shared dnsmasq folders are turned on:
one high-impact step that writes `/etc/NetworkManager/dnsmasq-shared.d/wick.conf`
(and an empty file in each folder), then runs `nmcli connection up wick-lan`
and `systemctl restart hostapd@wlp3s0.service`. Every device drops for a few
seconds, once.

With a wildcard list chosen, its names (less the router's needs and your
allowed names) go in one high-impact step that writes the drop-in and
restarts the home network, so its dnsmasq reads them:

```
write /etc/NetworkManager/dnsmasq-shared.d/wick-blocklist.conf
  # Written by wick-router (blocklist). Each name and every name under it gets no answer; ...
  local=/ads.example.org/tracker.example/
nmcli connection up wick-lan
systemctl restart hostapd@wlp3s0.service
```

Undo puts the old drop-in back (or removes it) and restarts the home
network again. Turning every wildcard list off removes the drop-in, with
the same restart.

With a guest network (or any other network wick made) beside the home one,
its dnsmasq reads the same folder (NetworkManager gives every shared
network's dnsmasq one folder), so the step brings every active network's
profile up, then restarts the radio once, and its sentence names them:

```
nmcli connection up wick-lan
nmcli connection up wick-net-guest
systemctl restart hostapd@wlp3s0.service
```

Guests are then kept from the same names as everyone at home.

If nothing differs from what the machine has, nothing runs.

### Impact and what you will notice

- Fetching and using a list are **low impact**: nothing anyone uses changes
  while fetching, the file is re-read without dropping anyone, and the
  router's own needs and your allowed names are never in it. An AI agent may
  do them itself.
- Turning on the shared folders, once, is **high impact**.
- Changing the wildcard names (choosing OISD or Hagezi, a new download of
  them, turning them off) is **high impact**: the home network restarts.
- Fetching tells the list's site the router's internet address.
- Changing a parameter is high impact for an agent too.

## Safety notes

- **Last known good.** A failed or cut-short download changes nothing in
  use; a download with no readable names is refused before it is used.
- **Strict reading.** Every name passes the same grammar as the rest of
  wick; a list line can never become a dnsmasq option.
- **Licences.** The lists are fetched on your choice and never bundled.
  StevenBlack's merged sources include non-commercial terms; OISD and Hagezi
  are GPL-3.0.
- **Privacy.** This page keeps no record of who looked up what.
- **To verify on the board** (dnsmasq 2.90): that hosts files in the folder
  are read with eight names to a line, before apply mode is used.

## Sources

- [dnsmasq(8) on Ubuntu 24.04](https://manpages.ubuntu.com/manpages/noble/man8/dnsmasq.8.html): `--hostsdir`.
- [curl(1) on Ubuntu 24.04](https://manpages.ubuntu.com/manpages/noble/man1/curl.1.html):
  `--disable`, `--proto`, `--max-filesize`.
- [StevenBlack/hosts](https://github.com/StevenBlack/hosts),
  [Hagezi dns-blocklists](https://github.com/hagezi/dns-blocklists),
  [OISD](https://oisd.nl/).
- `docs/research/networking-sources.md`, section 7; docs/standard.md H-06.
