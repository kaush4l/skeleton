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

Lists are not only for ads. Others keep out sites that steal passwords
(phishing), scams and fake shops, adult sites, gambling, and the servers some
devices use to get around the router's name server. You pick what your home
wants.

None of the lists is on until you choose one. The page shows each list's
keeper, its usual size and its licence, because their authors set different
rules for them.

Every network at home is covered at once, the guest network too. A device
that must see everything (a work laptop) can skip the blocklist: you list it
by its hardware address.

## How it really works

This is a DNS sinkhole. The router's name server (dnsmasq, see Name lookup)
reads two more hosts files in wick's shared folder,
`/etc/wick/dnsmasq/hosts.d/blocklist` and `blocklist-ipv6` beside it, and
answers each name in them with the unspecified addresses: `0.0.0.0` for
IPv4 (the first file) and `::` for IPv6 (the second). Both are needed, or a
device would reach the tracker over IPv6. `0.0.0.0` rather than
`127.0.0.1` fails at once and reaches no web server on the device itself
(StevenBlack's README gives this reason).

- **No list text in wickd.** wickd itself (the program that draws these
  pages and keeps the plans) never reads a list or the files built from
  it. A look asks `wickd blocklist-summary`, which prints a few hundred
  bytes: each download's size, names, refused lines and fingerprint, the
  same for the files dnsmasq reads, and the names the router keeps
  reachable. A plan writes a small recipe
  (`/var/lib/wick-blocklist/recipe.json`: which downloads, with the
  fingerprints the plan saw, your own names, the router's needs) and runs
  `wickd blocklist-build`, which reads the downloads and writes the files.
  Each runs in a process of its own (through the root helper on the board)
  that ends when it is done, so its memory goes back at once. A download
  that changed after the plan was shown is refused: what runs is what you
  saw.
- **Lists** come in two formats this page reads: hosts lines
  (`0.0.0.0 ads.example.com`) and plain domains (one name per line). `#` and
  `!` comments are ignored. Every name must be a whole DNS name (letters,
  digits and `-` in labels joined by dots; at least two labels). Anything
  else (`localhost`, `*.example.com`, a web address, adblock rules) is
  refused and counted, never guessed at. A hosts list's own header, which
  maps the machine's names to loopback and group addresses
  (`127.0.0.1 localhost.localdomain`, `ff02::1 ip6-allnodes`), is refused
  too: those names are not on the list. It is the name that marks a header
  line, not its address: a list that sends its names to `127.0.0.1` or `::1`
  (Peter Lowe's and Dan Pollock's hosts files do) is read whole, and only
  `localhost`, the names under it, `localhost.localdomain` and
  `localhost6.localdomain6` are refused. Every name on a broadcast or group
  line (`255.255.255.255`, `ff02::1`) is refused.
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

- **Every home network** is covered: NetworkManager gives every shared
  network's dnsmasq the same folder, so the guest network and every other
  network wick made read the same lists.
- **Exempt devices** skip it. A device listed by its hardware address has
  its name questions to the router (UDP and TCP port 53) sent on to a
  server you name, by a firewall table of this job's own,
  `table inet wick_blocklist` (`dnat ip to <server>`, only for questions to
  the router itself: `fib daddr type local`). Name lookup's forced DNS turns
  around questions to *other* servers only, so the two never meet; the
  gatekeeper's preset "Devices ask only the router for names" lets these
  through, because they were asked of the router. With IPv6 on, the router
  names itself as the IPv6 name server too (RDNSS, DHCPv6): name an IPv6
  server as well (`dnat ip6 to <server>`) and those questions skip the
  lists too; without one they still get the lists, and the plan says so.
  The server must be outside the home: one on a home network would answer
  the device from its own address, which the device did not ask, so it is
  refused. Its local names (`printer.home.arpa`) do not answer while it
  skips them.

What it cannot stop: devices that use their own encrypted DNS, apps that
connect to fixed addresses, and ads served from the same name as the page
itself.

**Forced DNS and its limit.** A device that asks its own name server (a
television asking 8.8.8.8) skips the lists, unless name lookup's "Send every
name question to the router" is on: then the router answers it anyway. DNS
over HTTPS (DoH) travels on port 443 like every web page, so no rule by port
can tell it apart. Two things help: the "Encrypted DNS servers" list below
blocks the names devices look up to find their DoH server, and forced DNS
answers Firefox's canary name (`use-application-dns.net`) with "no such
place", which makes Firefox leave its own DoH off unless someone turned it
on. A device with a DoH server's address built in still skips the lists, and
the page says so.

## The ways

### the home network's dnsmasq, a hosts file of blocked names

Whichever dnsmasq answers names on the home network does the work:
NetworkManager's while the home network is shared, the address pool's own
once it is routed. The plan names it the same way in both.

Trade-off: every device at home is covered at once and nothing extra runs;
it cannot see devices that use their own encrypted DNS or fixed addresses,
a change to a wildcard list restarts the home network, and lists are
fetched again only when the owner, or a schedule the owner approved, asks.

- With the home network out of shared mode (its routed way, which a door
  needs), the address pool's own dnsmasq answers names on the bridge and
  reads wick's names folder, so the exact lists (hosts and plain names)
  keep blocking there, with no restart. The lists that block a name with
  everything under it, and counting turned-away names, are lines of
  NetworkManager's drop-in, which that dnsmasq does not read: they are
  refused, with the reason, until the home network is shared again.
- Needs: `curl` (`apt install curl`), `nmcli` and `dnsmasq`.
- Reads: the home profile, `ip -j addr` and `iw dev` (to restart the bridge
  and its access points the first time), wick's shared drop-in, the summary
  of the downloads in `/var/lib/wick-blocklist/` and of the files built from
  them (`/usr/local/bin/wickd blocklist-summary`), the wildcard drop-in
  (`/etc/NetworkManager/dnsmasq-shared.d/wick-blocklist.conf`) only while
  counting is on, name lookup's DNS over TLS file, when each download was made
  (`stat --format=%Y`) and the router's clock (`date -u`), the running
  firewall rules (`nft -j list ruleset`, root: this job's exemption table,
  whether forced DNS runs, the gatekeeper's presets), the exemption table's
  file, and, while counting is on, dnsmasq's lines today (`journalctl -t
  dnsmasq`).
- Its own setting: the home profile's name (`wick-lan`), in
  `blocklist.json` under `way_settings`.

The lists this page offers (checked 2026-12-01: each list's header, its
project page, and the size of its download):

| List | Blocks | Kept by | Address | Format | Usual size | Licence |
|---|---|---|---|---|---|---|
| StevenBlack unified hosts (ads and malware) | ads and trackers | Steven Black ([github.com/StevenBlack/hosts](https://github.com/StevenBlack/hosts)) | `https://raw.githubusercontent.com/StevenBlack/hosts/master/hosts` | hosts | 80,616 names, 2,403 KiB | MIT for the repository; it merges lists that keep their own terms, some for non-commercial use only |
| OISD small | ads and trackers | Stephan van Ruth ([oisd.nl](https://oisd.nl/)) | `https://small.oisd.nl/domainswild2` | wildcard domains | 63,734 names, 1,220 KiB | GPL-3.0 (linked from the list's header; the web site states no other terms) |
| Hagezi Light | ads and trackers | HaGeZi ([github.com/hagezi/dns-blocklists](https://github.com/hagezi/dns-blocklists)) | `https://cdn.jsdelivr.net/gh/hagezi/dns-blocklists@latest/wildcard/light-onlydomains.txt` | wildcard domains | 80,907 names, about 1,600 KiB | GPL-3.0 |
| Phishing Army (phishing sites) | phishing and malware | Phishing Army, a community project ([phishing.army](https://phishing.army/)) | `https://phishing.army/download/phishing-army-domains.txt` | plain domains, every name written out | 146,966 names, 3,123 KiB | free to use with no added restriction for people or organisations (its "Usage & licensing" page); built from PhishTank, OpenPhish, CERT.PL and others, whose own terms may differ for commercial use; generator GPL-3.0 |
| Hagezi Fake (scams and fake shops) | scams and fake shops | HaGeZi | `https://cdn.jsdelivr.net/gh/hagezi/dns-blocklists@latest/wildcard/fake-onlydomains.txt` | wildcard domains | 10,717 names, 184 KiB | GPL-3.0 |
| OISD NSFW small (adult sites) | adult sites | Stephan van Ruth (oisd.nl) | `https://nsfw-small.oisd.nl/domainswild2` | wildcard domains | 17,343 names, 243 KiB | GPL-3.0 (the list's header links its LICENSE) |
| Hagezi Gambling mini | gambling | HaGeZi | `https://cdn.jsdelivr.net/gh/hagezi/dns-blocklists@latest/wildcard/gambling.mini-onlydomains.txt` | wildcard domains | 54,164 names, 931 KiB | GPL-3.0 |
| Hagezi Encrypted DNS servers (DoH bypass) | encrypted DNS servers | HaGeZi | `https://cdn.jsdelivr.net/gh/hagezi/dns-blocklists@latest/wildcard/doh-onlydomains.txt` | wildcard domains | 3,609 names, about 70 KiB | GPL-3.0 |

Every list here can be chosen, all eight together, with the limits as they
ship: together they hold about 457,000 names before joining, under "Most
blocked names" (500,000), and about 9,800 KiB of text, under "Most list text
held" (12,288 KiB). The lists are joined before they are counted or written:
a name on two lists is one name, and a name a wildcard list already covers
with its parent (an OISD or Hagezi name and everything under it) is left out,
since dnsmasq's wildcard answers for it. The page shows, for each kind, the
names from the lists, those on more than one list, those covered by a
wildcard, and the unique names written; the plan's steps say the same. The lists are
never part of the program: they are fetched when you choose them.

**Looked at and left out** (2026-12-01), so nobody adds them by mistake:

- abuse.ch URLhaus and ThreatFox host files: downloads now need a personal
  key (Auth-Key), which a fixed list address cannot hold.
- Hagezi's newly registered domains (NRD) lists: 2.4 to 2.9 million names
  each, far beyond what the board's name server and wickd's memory budget
  (20 MB) are for; the same for Hagezi's Threat Intelligence Feeds (170,887
  names in "mini", over a million in full).
- Hagezi NSFW (103,788 names) and OISD NSFW (full): OISD NSFW small keeps
  the most visited ones within the default limit.
- Lists in adblock syntax only (EasyList, EasyPrivacy, AdGuard): most of
  their lines are page rules a name server cannot use.

## What this page shows

- **Shield**, at the top: whether the blocklist is on, what is on (the
  chosen lists by what they block), when each list was last fetched, what it
  costs (the size of the files the name server reads, the downloads kept,
  that each download tells the list's site the router's address, that a
  wildcard list's change restarts the home network, and the privacy cost of
  counting), the names turned away most (if you asked),
  whether forced DNS runs (read from the running firewall rules), the DoH
  limit said plainly, and the gatekeeper's known address lists and hardening
  presets that run beside it, with links to Name lookup and the Gatekeeper.
- **Numbers now** (the job's metrics, drawn as the page's grid, the same on
  the concepts page and over MCP): names answered with nothing; lists chosen; questions turned
  away today (or "not known" with why: counting is off, the diary is not on
  yet, the journal could not be read); the space the blocked names take; the
  names you allowed; the devices that skip it; and each chosen list's age
  (from its download's time, `stat --format=%Y`, and the router's clock,
  `date -u`; "not known" when either cannot be read). Never a zero for a
  number that could not be read.
- **Blocking now**: how many names the router answers with nothing, or
  "off". "Read from" says where this came from. When the blocklist's own
  files cannot be read, it says "not known", never "off", and nothing is
  planned (round-2 board run, BD-05); a download that cannot be read is
  "not known" too, never "not fetched".
- **Lists**: each list, what it blocks, whether you chose it, its download
  (names, lines refused, size, how long ago) or "not fetched yet", its usual
  size, its licence and keeper.
- **Devices that skip the blocklist**: the devices listed, where their
  questions go (over IPv4, and over IPv6 when an IPv6 server is named), and
  whether the rules that send them on are loaded.
- How to fetch the lists again on a timer: two Schedules lines (below).
- The names the lists held that were kept reachable because the router
  needs them (the first 20, then how many more), and how many names are on
  your own two lists.
- When the chosen lists are downloaded but nothing is blocked yet, the
  Shield says so and what to press next: "Check and show the plan" once
  more, then Apply.

## What this job measures

Numbers (`Job::metrics`), all read by the same look as the page and drawn
in its "Numbers now" grid; one that could not be read is "not known" with
the reason, never a zero.

| Key | Plain name | Expert term | Unit | Read from |
|---|---|---|---|---|
| `names_blocked` | Names answered with nothing | sinkholed domains (hosts entries and local= domains) | count | the blocklist file and its wildcard drop-in; not known when they cannot be read |
| `lists_in_use` | Lists chosen | enabled blocklist feeds | count | the settings |
| `turned_away_today` | Questions turned away today | answers from the blocklist since local midnight (dnsmasq log-queries) | count | `journalctl -t dnsmasq --since today` while counting is on; not known (with why) while it is off, before the diary runs, or when the journal cannot be read |
| `blocklist_bytes` | Space the blocked names take | bytes of the hosts file and the local= drop-in | bytes | the two files |
| `allowed_names` | Names you allowed | allowlist entries | count | the settings |
| `exempt_devices` | Devices that skip the blocklist | exempt clients (by MAC) | count | the settings |
| `list_age_<id>` | Age of each chosen list | seconds since the download (file mtime) | seconds | `stat --format=%Y` of its download and `date -u`; not known before a download or without the clock |

## Settings

### Ads, trackers and malware (large list)

The list: StevenBlack unified hosts (ads and malware).

On: fetch this list and block its names. Licence: MIT for the repository;
some of the lists it merges are for non-commercial use only. Expert note:
hosts format.

Default: off.

### Ads and trackers (small list)

The list: OISD small.

On: fetch this list and block its names, each with every name under it.
A change to its names restarts the home network. Licence: GPL-3.0. Expert
note: wildcard domains (`domainswild2`), written as `local=/<name>/`.

Default: off.

### Ads and trackers (light list)

The list: Hagezi Light.

On: fetch this list and block its names, each with every name under it.
A change to its names restarts the home network. Licence: GPL-3.0. Expert
note: wildcard domains, written as `local=/<name>/`.

Default: off.

### Phishing sites

The list: Phishing Army (phishing sites).

On: fetch this list of sites that steal passwords and block each name on it
exactly (the list writes out every name). About 147,000 names, the biggest
list here: it fits the limits as they ship, on its own. Licence: free to use
(its "Usage & licensing" page); its sources keep their own terms. Expert
note: plain domains, written into the hosts file.

Default: off.

### Scams and fake shops

The list: Hagezi Fake (scams and fake shops).

On: fetch this list and block its names, each with every name under it.
Licence: GPL-3.0. Expert note: wildcard domains, `local=/<name>/`.

Default: off.

### Adult sites

The list: OISD NSFW small (adult sites).

On: fetch this list of adult sites (the most visited ones) and block its
names, each with every name under it. Licence: GPL-3.0. Expert note:
wildcard domains, `local=/<name>/`.

Default: off.

### Gambling sites

The list: Hagezi Gambling mini.

On: fetch this list of gambling sites and block its names, each with every
name under it. Licence: GPL-3.0. Expert note: wildcard domains.

Default: off.

### Ways around this filter (encrypted DNS servers)

The list: Hagezi Encrypted DNS servers (DoH bypass).

On: fetch this list of the names of encrypted DNS servers (DNS over HTTPS
and TLS) and block them, so a device that looks one up to skip the router
does not find it. A device with a server's address built in still gets
through. Licence: GPL-3.0. Expert note: wildcard domains; pairs with name
lookup's forced DNS and the gatekeeper's "Devices ask only the router for
names".

Default: off.

### Lists of your own (by address)

One address per line, like `https://lists.example.org/ads.txt`: a list in
hosts format (`0.0.0.0 ads.example.com`) or one name per line, which this
page does not offer. It is fetched like the others (HTTPS only, the same
size and time caps, into `/var/lib/wick-blocklist/own-<id>.download`,
where the id is the address's fingerprint, never the address itself), read
with the same strict rules, and its names are blocked exactly. Its site is
never blocked, so it can be fetched again. Only an address of a name on the
internet is taken: no `http://`, no bare address, port or user, no name
inside the home (`home.arpa`, `.local`, `.lan`, `.internal`, `ts.net`).
A name can still point anywhere (`127.0.0.1.nip.io`), so the router looks
the name up first (`resolvectl query`) and fetches only when every address
it got is on the internet: never loopback, a private or shared
(`100.64.0.0/10`) address, link-local, a ULA, an address of the router's
own, or one on a network the router is on (a home network, or the
uplink's own, where the modem is). curl is then pinned to that address
(`--resolve <name>:443:<address>`), so the check and the fetch see the same
address however the name answers later. A list added just now is looked up
at the next look: the Apply that adds it saves it, and the next Check and
Apply fetches it. A name that points at home is refused at this field and
says where it points. A name with no answer is not fetched, and the page
says so. What the router cannot know: its own public address when it is
not on one of its interfaces (a modem or another router in front, or the
provider's shared address, CGNAT), and so a public address that such a
router forwards to a device at home. Seeing it would mean asking a site
outside, which wick does not do for this. It sits under Advanced details: a change is high impact, so an AI agent's
change waits for your approval (the router fetches from the site named, and
that site learns its address). Taking an address off removes its download.
Its terms are its site's: read them before you add it. Expert note: custom
adlist; `curl ... --resolve <name>:443:<address> --output /var/lib/wick-blocklist/own-*.download <address>`.

Default: empty.

### Names to allow

One name per line, like `example.com`. It and every name under it are never
blocked, whatever the lists say. It sits under Advanced details: a change is
high impact, so an AI agent's change waits for your approval (a name let
through is a protection turned off). Expert note: allowlist.

Default: empty.

### Names to block

One name per line, like `ads.example.com`, blocked exactly (not the names
under it), unless it is also allowed. A single name or a top-level domain is
refused, and so is a name the router needs. It sits under Advanced details:
a change is high impact, so an AI agent's change waits for your approval
(blocking a name, an account's login say, cuts everyone at home off it).
Expert note: own blocklist.

Default: empty.

### Devices that skip the blocklist

One device per line, by its hardware address (`02:00:00:00:00:0d`). Its name
questions to the router are sent on to the servers below, so nothing is
blocked for it. Its questions over IPv6 skip the lists only when an IPv6
server is named too; its local names (`printer.home.arpa`) do not answer
while it skips. Applying loads the job's own firewall table (high impact),
and wickd loads it again at every restart. Expert note: `dnat ip to
<server>` (and `dnat ip6 to <server>`) for `ether saddr <device>`, UDP and
TCP 53, `fib daddr type local`, in `table inet wick_blocklist`
(prerouting, priority dstnat).

### Name server for those devices

The IPv4 address the exempt devices' questions go to (`9.9.9.9` is Quad9).
Needed when a device is listed; the unspecified address, loopback, a group
address and a link-local one are refused, and so is an address on a home
network (it would answer the device from its own address, and the device
drops an answer from an address it did not ask).

Default: empty.

### IPv6 name server for those devices

The IPv6 address the exempt devices' questions over IPv6 go to
(`2620:fe::fe` is Quad9). When the router hands out IPv6 it names itself as
the IPv6 name server, so devices ask it over IPv6 too. Empty: those
questions still get the lists, and the plan's notice says so. The same
addresses are refused as above (`::`, `::1`, a group address, `fe80::/10`,
an address on a home network). It is also refused while the home networks
have no IPv6 address from your internet provider (global, `2000::/3`), only
private ones (`fd00::/8`, a ULA) or none: the rule changes only where a
question goes, so it would reach the server from a private address that
nobody routes back (RFC 4193 section 4.1), and the gatekeeper drops such a
packet on its way out. Expert note: `dnat ip6 to <server>`, `meta
nfproto ipv6`; no source rewrite (masquerade) is planned.

Default: empty.

### Count what is turned away

On: dnsmasq writes every name question into the router's system journal
(`log-queries`), and this page counts the ones the blocklist answered today.
**Privacy:** that diary says which device asked for which name. Anyone who
can read the journal (root, the `adm` and `systemd-journal` groups) can see
it until the journal rotates. wick reads only the blocklist's own answers and
keeps no device address. Turning it on or off restarts the home network
(the switch lives in the wildcard drop-in, which dnsmasq reads when it
starts). Off at first. Expert note: `journalctl -t dnsmasq --since today -o
cat --no-pager -n <lines>`; answers from the blocklist's hosts file and
`config <name> is NXDOMAIN` under its wildcard names are counted.

Default: off.

### Ad block everywhere through Tailscale

On: the router's name server also answers on its Tailscale address (the
board's `100.x` address on `tailscale0`), never on the uplink. Then, in the
Tailscale admin console, **DNS**, **Nameservers**, **Add nameserver**,
**Custom**, enter that address (the page shows it) and turn on **Override
local DNS**. Every phone and laptop on your tailnet then gets the blocklist
on any network: at work, on mobile data, in a café. Only their name
questions come to the router; the rest of their traffic goes its own way
(no exit node, nothing routed through the board). Turning it on or off
restarts the home network (every device drops for a few seconds).

Refused while another network (a guest network) is shared: each shared
network's dnsmasq reads the same folder, and the second one would try the
same address and stop. Refused while Tailscale has no tailnet address on the
router (log it in first, Tunnel page), and while the address pool's own
dnsmasq answers the home's names. Expert note: the drop-in
`/etc/NetworkManager/dnsmasq-shared.d/wick-tailscale.conf` holds
`interface=tailscale0` and `no-dhcp-interface=tailscale0`. NetworkManager
runs dnsmasq with `--bind-interfaces --except-interface=lo
--listen-address=10.77.0.1`, so dnsmasq binds only the addresses it is given
(10.77.0.1, and those on `tailscale0`), never the wildcard address and never
the uplink (`wlx…`). Only tailnet devices reach `tailscale0`
(100.64.0.0/10, fd7a:115c:a1e0::/48), so only they are answered.
`interface=` rather than `listen-address=<100.x>`: a listen address not yet
on the machine at boot (Tailscale still starting) would stop dnsmasq, and
the home network's addresses with it; an interface not there yet is only a
warning, and names on Tailscale then wait for the next restart.

Default: off.

### Show the names turned away most

On (with counting on): the Shield card lists the ten names turned away most
today, never which device asked. Expert note: top sinkholed names.

Default: off.

### Pause blocking

Lets every name through for a while, when a list breaks a site you need
now: 5, 30 or 60 minutes, or "Block again now" to end a pause sooner. While
paused, every device's name questions to the router go to the server under
"Name server for those devices" (so it must be set), unblocked, and local
names (`printer.home.arpa`) do not answer. Blocking comes back by itself at
the pause's end: the rules match only while the router's clock is before
it, so nothing has to run then, and a restart in between changes nothing.
The Shield says "paused" and until when. High impact (this job's firewall
table), so an AI agent's pause waits for you. It is a request, never
stored: the pause's end lives in the rules. Expert note: `iifname <home
bridges> meta nfproto ipv4 udp dport 53 fib daddr type local meta time <
<seconds since 1970> dnat ip to <server>` (and TCP, and IPv6 with an IPv6
server), in `table inet wick_blocklist`; to verify on the board, that
nft 1.0.9 takes `meta time` with seconds since 1970.

Default: As it is (a request, never stored).

### Fetch the chosen lists again now

On: this plan downloads every chosen list again. The new copies are used
with the next Apply, after they were read and checked. It is a request, not
a setting: it is never stored. Expert note: refresh, download again.

Default: off (a request, never stored, so it is off again after Keep).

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

Default: off (a request, never stored, so it is off again after Keep).

### Largest list download

A list bigger than this is not downloaded: curl stops at this size, even in
the middle of a download. Unit: KiB. Default 4096, range 64 to 65536.

### Most list text held

The most the chosen lists may come to together, as downloaded (before a
download, as the catalogue says they usually are). The default, 12,288 KiB,
fits every list this page offers chosen together (about 9,800 KiB; the
biggest, Phishing Army, is about 3,100 KiB). wickd itself never
holds the lists: the summary and the build read them, each in a process of
its own that ends when it is done, and this limit bounds what they read.
Measured (release build, synthetic lists of the usual sizes), what wickd's
look, a page and a plan cost: about 1.6 MB whatever lists are chosen; before
the lists were held by reference, StevenBlack cost about 15 MB and
StevenBlack with Hagezi Light about 21 MB. Choosing more than this is refused
at this field, which opens Advanced details. A list you turn off has its
download removed (low impact), so it is not read again. Unit: KiB. Default
12288, range 256 to 65536.

### Longest a download may take

A download still running after this long is stopped, and the list in use
stays as it was. wickd's own command time limit (20 seconds unless changed)
also applies. Unit: seconds. Default 15, range 5 to 300.

### Most blocked names

The most names the blocklist may hold, counted after the chosen lists are
joined: a name on two lists counts once, and a name a wildcard list already
covers with its parent is left out. dnsmasq keeps every name in its own
memory, each about 24 bytes in each of its two files (one answers IPv4
questions, one IPv6; eight names to a line): 500,000 names take about 24 MB
of dnsmasq's memory, 2,000,000 about 96 MB. The default fits every list
above chosen together (about 457,000 names before joining). The plan counts
the joined names and your own before anything runs (until the next look
has joined a list just downloaded, it counts that list's names as they
are, the most they could be), and the build refuses more than this. The
build itself joins the names in about 30 bytes each (one text of names and
an 8-byte place per name), in a process of its own that ends when it is
done: measured in release, joining two lists of 300,000 synthetic names
that share 100,000 held about 27 MB beyond the files it wrote, in about a
quarter of a second. Unit: names. Default 500000, range 1000 to 2000000.

### Most names in your own lists

How many names your allow list and your block list may each hold (and how
many devices may skip it). The whole form is at most request_limit_kib (64
KiB unless changed), about three thousand names. Unit: names. Default 500, range 1 to 2000.

### Most lists of your own

How many lists you may add by their address. Unit: lists. Default 4, range
1 to 16.

### Diary lines read for the count

With counting on, how many of today's newest dnsmasq lines the page reads
(each question writes two or three). More lines count further back into the
day; when the count reads this many, the page says it stopped short of
midnight. Unit: lines. Default 20000, range 1000 to 50000.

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

Nothing is blocked yet: the Shield says "fetched, not in use yet" and what
to press next. The next Apply (when every chosen list is downloaded) writes
the recipe and runs the build, one low-impact step:

```
write /var/lib/wick-blocklist/recipe.json
  { "exact": { "lists": [ { "id": "stevenblack", "hash": ... } ], "allow": [...], "block": [...], "needed": [...], ... }, "wildcard": { ... } }
/usr/local/bin/wickd blocklist-build exact
```

The build reads each download, checks every line, leaves out your allowed
names and the router's needs, and writes the two files:

```
/etc/wick/dnsmasq/hosts.d/blocklist
  # Written by wick-router (blocklist) from recipe 1c0f.... Each name is answered with nothing; ...
  0.0.0.0 ads.example.com mine.example.com tracker.example.net
/etc/wick/dnsmasq/hosts.d/blocklist-ipv6
  :: ads.example.com mine.example.com tracker.example.net
```

The first line names the recipe, so the next look can tell the files are
what this plan would write, and nothing runs again. dnsmasq reads the
folder by itself, so nobody drops. With no list and no own name left, the
files are removed. Undo runs `wickd blocklist-build restore-exact`, which
puts back the files the build replaced (it keeps them in
`/var/lib/wick-blocklist/previous/`).

The first time a list is used, wick's shared dnsmasq folders are turned on:
one high-impact step that writes `/etc/NetworkManager/dnsmasq-shared.d/wick.conf`
(and an empty file in each folder), then runs `nmcli connection up wick-lan`
and `systemctl restart hostapd@wlp3s0.service`. Every device drops for a few
seconds, once.

With a wildcard list chosen, its names (less the router's needs and your
allowed names) go in one high-impact step that writes the drop-in and
restarts the home network, so its dnsmasq reads them:

```
write /var/lib/wick-blocklist/recipe.json
/usr/local/bin/wickd blocklist-build wildcard
  (writes /etc/NetworkManager/dnsmasq-shared.d/wick-blocklist.conf:
   local=/ads.example.org/tracker.example/)
nmcli connection up wick-lan
systemctl restart hostapd@wlp3s0.service
```

Undo runs `wickd blocklist-build restore-wildcard` (the old drop-in back,
or none) and restarts the home network again. Turning every wildcard list off removes the drop-in, with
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

With counting on, the same drop-in holds one more line, `log-queries`,
with a sentence in the step's notice that the journal now keeps every
question and who asked it.

With a device listed under "Devices that skip the blocklist", two more
steps write, check and load this job's own table:

```
write /etc/wick/nftables/wick_blocklist.check
nft -c -f /etc/wick/nftables/wick_blocklist.check
write /etc/wick/nftables/wick_blocklist.nft
  table inet wick_blocklist {
    chain prerouting {
      type nat hook prerouting priority dstnat; policy accept;
      iifname "br-wick" ether saddr 02:00:00:00:00:0d meta nfproto ipv4 udp dport 53 fib daddr type local dnat ip to 9.9.9.9 comment "..."
      iifname "br-wick" ether saddr 02:00:00:00:00:0d meta nfproto ipv4 tcp dport 53 fib daddr type local dnat ip to 9.9.9.9 comment "..."
    }
  }
nft -f /etc/wick/nftables/wick_blocklist.nft
```

(with every other network's bridge beside `br-wick`, and two more rules
with `meta nfproto ipv6 ... dnat ip6 to <server>` when an IPv6 server is
named). The kernel forgets the table at a restart; wickd's first boot stage
(`wickd apply-kept --stage before-network`) loads it again from its file
before the network comes up. If it cannot, the exempt devices get the lists
like everyone else (the safe side), and the page says the rules are not
loaded. With no device listed, the table and its file are removed. Undo
puts the old table back, or removes the new one.

A pause (5 minutes, here at 00:35:58 UTC) writes, checks and loads the
same table with rules for every device on the home bridges, which stop
matching at the pause's end:

```
iifname "br-wick" meta nfproto ipv4 udp dport 53 fib daddr type local meta time < 1796085658 dnat ip to 9.9.9.9 comment "the blocklist is paused until 1796085658: ..."
iifname "br-wick" meta nfproto ipv4 tcp dport 53 fib daddr type local meta time < 1796085658 dnat ip to 9.9.9.9 comment "..."
```

"Block again now" loads the table without them, or removes it when no
device is listed. A later, unrelated plan leaves a pause's rules as they
are.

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
- Turning counting on or off is **high impact** (the home network
  restarts) and has a privacy cost (above).
- Listing or removing an exempt device is **high impact** (a firewall
  table).
- Pausing, and ending a pause, is **high impact** (a firewall table).
- Changing your own names to allow or to block is **high impact**: a name
  blocked cuts everyone at home off it, and a name allowed lets it through,
  so an agent's change waits for you. A list's refresh stays low.
- Turning off a list in use is **high impact**: the names only that list
  held answer again, so an agent's change waits for you. The plan's build
  then runs `/usr/local/bin/wickd blocklist-build exact-fewer` (the same
  build; the word is what the declaration rates high). Which lists are in
  use is read from the recipe the last build used
  (`/var/lib/wick-blocklist/recipe.json`), so turning a list off while
  another is fetched still waits at the build that leaves it out.
  Removing the exact names altogether is high impact too. Turning a list
  on, and a refresh of the same lists, stay low.
- Changing a parameter is high impact for an agent too.

## Safety notes

- **Last known good.** A failed or cut-short download changes nothing in
  use; a download with no readable names is refused before it is used.
- **Strict reading.** Every name passes the same grammar as the rest of
  wick; a list line can never become a dnsmasq option.
- **Licences.** The lists are fetched on your choice and never bundled.
  StevenBlack's merged sources include non-commercial terms; OISD and Hagezi
  are GPL-3.0.
- **Privacy.** wick keeps no record of who looked up what. Counting asks
  dnsmasq to write such a record into the system journal, so it is off until
  you turn it on, and the page says what it costs.
- **To verify on the board** (dnsmasq 2.90): that hosts files in the folder
  are read with eight names to a line, before apply mode is used.

## Sources

- [dnsmasq(8) on Ubuntu 24.04](https://manpages.ubuntu.com/manpages/noble/man8/dnsmasq.8.html): `--hostsdir`.
- [curl(1) on Ubuntu 24.04](https://manpages.ubuntu.com/manpages/noble/man1/curl.1.html):
  `--disable`, `--proto`, `--max-filesize`.
- [StevenBlack/hosts](https://github.com/StevenBlack/hosts),
  [Hagezi dns-blocklists](https://github.com/hagezi/dns-blocklists),
  [OISD](https://oisd.nl/).
- [Phishing Army](https://phishing.army/) and its "Usage & licensing" page.
- [dnsmasq(8)](https://manpages.ubuntu.com/manpages/noble/man8/dnsmasq.8.html):
  `--log-queries`, `--local`; journalctl(1): `-t`, `--since`, `-o cat`.
- nft(8): `dnat`, `fib daddr type local`, `ether saddr`.
- CIS Controls v8, safeguard 9.2 ("Use DNS filtering services").
- Mozilla, "Canary domain - use-application-dns.net".
- `docs/research/networking-sources.md`, section 7; docs/standard.md H-06.
