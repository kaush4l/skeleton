# Name lookup

People remember names, like example.com. Computers need numbers, like
93.184.215.14. So every time a phone at home opens a web page, it first asks:
"what is the number for this name?"

The router answers that question for every device at home. When it does not
know a name yet, it asks a big phone book on the internet (a name server),
then remembers the answer for a while, so the next device that asks gets it
at once. For names that only exist at home, like your printer, the router
answers by itself and never asks anyone outside.

There is one trick the router watches for. A stranger's web page can own a
name that suddenly says "my number is 10.77.0.1": that is your router's own
number at home. Your browser would then let that page talk to your router or
your printer. The router can refuse answers like that from the internet. That
protection is a switch on this page.

## How it really works

The router runs a caching DNS forwarder (DNS: RFC 1034 and RFC 1035; the words
come from RFC 9499). On the board it is the dnsmasq that NetworkManager starts
for the home bridge in "shared" mode. It answers on 10.77.0.1, port 53, on
`br-wick` only: never on the uplink, so it is not an open resolver anyone on
the internet could use.

- **Forwarding and the cache.** A question dnsmasq cannot answer from its
  cache or its own files goes upstream, and the answer is kept for as long as
  its time to live allows, up to a number of names (dnsmasq's default is 150,
  its hard limit 10000).
- **Upstream.** Without settings of ours, dnsmasq reads `/etc/resolv.conf`,
  which points at systemd-resolved's stub on 127.0.0.53. resolved then asks
  the uplink's servers (on the board, the hotel's 192.168.8.1) and, for
  `ts.net`, Tailscale's 100.100.100.100. With servers chosen, dnsmasq asks
  them directly (`no-resolv` and `server=`).
- **Local names.** `home.arpa` is the special-use domain for home networks
  (RFC 8375). dnsmasq answers it itself and never forwards it
  (`local=/home.arpa/`), hands the domain to devices that ask for an address
  (`domain=home.arpa`), never forwards a name without a dot
  (`domain-needed`), and answers reverse lookups of private ranges locally
  (`bogus-priv`; RFC 6303).
- **DNS rebinding** (Jackson and others, ACM CCS 2007): a public name that
  answers with a private address lets a web page reach devices inside.
  dnsmasq's `stop-dns-rebind` drops such answers from upstream (IPv4 private
  ranges, and IPv6 link-local and ULA), except for the domains in
  `rebind-domain-ok=/a/b/`. The admin page also checks the `Host` header, a
  second layer.
- **DNS over TLS** (RFC 7858; usage profiles in RFC 8310) hides the questions
  from everyone between the router and the server, on TCP port 853. dnsmasq
  cannot speak it; systemd-resolved can.

## The ways

Two ways do this job. Both keep NetworkManager's dnsmasq answering the home
network; they differ in how questions leave the router. The board runs the
first.

One way does the job at a time: the one wickd found running when it
first started (or, when none was running, the first that can run here).
The form offers no way choice. Switching needs a handover plan (stop one
program, start the other), which is not written yet, so it is not
offered; a settings file edited by hand to name the other way is
refused, and the page says why (architecture A31).

### NetworkManager's dnsmasq, plain DNS upstream

Trade-off: nothing extra to install and the board already runs it; questions
to the servers travel unencrypted, so the hotel or the provider can read them,
and a change to anything but local names restarts the home network for a few
seconds.

- Needs: `nmcli` (`apt install network-manager`) and `dnsmasq`
  (`apt install dnsmasq-base`).
- Reads: the home profile
  (`nmcli -t -f connection.interface-name,ipv4.method,ipv4.addresses connection show wick-lan`),
  `ip -j addr` and `iw dev` (to find the access points in the bridge), wick's
  shared drop-in, this job's two files, `resolvectl status` and
  `/etc/hostname`.
- Its own setting: the home profile's name (`wick-lan`), in
  `name-lookup.json` under `way_settings`.

### systemd-resolved, DNS over TLS upstream

Trade-off: nobody between the router and the servers can read or change the
questions; the servers you choose see them all, the clock must be set before
anything resolves, a server without TLS breaks every lookup, and changes
restart the resolver.

dnsmasq keeps answering the home network and passes every question to
resolved's stub; resolved asks your servers over TLS. Its file,
`/etc/systemd/resolved.conf.d/wick.conf`:

```
[Resolve]
DNS=9.9.9.9#dns.quad9.net 149.112.112.112#dns.quad9.net
DNSOverTLS=yes
Domains=~.
```

The name after `#` is what the server's certificate must carry.
`DNSOverTLS=yes` is strict: a server without TLS fails every lookup rather
than falling back to plain DNS. `Domains=~.` makes these servers the ones
asked for every name; links with their own domains (Tailscale's `ts.net`)
keep them.

- Needs: `resolvectl` (`apt install systemd-resolved`), `nmcli` and `dnsmasq`.
- Reads: everything the plain way reads, plus resolved's file and
  `timedatectl show` (the clock must have been set from the network: the
  board has no battery clock and starts in 1970, and certificates cannot be
  checked before).
- Refuses to plan without servers, without a name for each, without a set
  clock, or when `/etc/resolv.conf` does not point at resolved's stub.
- Gives the clock a way out. After a long power-off the board's clock
  starts from the last time it saved, which can be before a server's
  certificate began; then TLS fails, every name fails, and the clock service
  cannot look up its own time servers either. So this way also writes
  `/etc/systemd/timesyncd.conf.d/wick-dns-over-tls.conf` with time servers
  by address (`NTP=216.239.35.0 216.239.35.4 162.159.200.1 162.159.200.123`:
  the anycast addresses Google and Cloudflare publish for time.google.com and
  time.cloudflare.com) and restarts `systemd-timesyncd` (low impact: the
  clock keeps running). The clock can then always be set, and TLS works
  again.
- Not run on the board yet; tested with hand-written answers.

## What this page shows

- **Name lookup now**: where the home network's name server answers, which
  servers it asks (the ones you chose, or what the router's resolver asks
  now), whether questions leave the router encrypted, whether rebinding
  protection is on, how many names are remembered, and the local domain.
  "Read from" says where these facts came from, and anything that could not
  be read is listed.
- A note when protection is on and the router sends some domains to their
  own servers on purpose (on the board: Tailscale's `ts.net`, whose answers
  are 100.64.0.0/10 addresses the protection would drop).
- **Local names**: each name with its domain, and its address.
- The settings form, what this way may read and change, and what was read.

## Settings

### Name servers to ask

One server per line: its address, and its name if you like:

```
9.9.9.9 dns.quad9.net
2620:fe::fe dns.quad9.net
```

Leave the list empty to use the servers of your internet connection. The
DNS over TLS way needs the name of each (its certificate is checked against
it). A loopback, group, broadcast or "any" address is refused, and so is the
same address twice. Choosing a server is a trust decision: it sees every name
anyone at home looks up. Expert note: upstream resolvers (dnsmasq `server=`,
or resolved `DNS=`).

### Local names

One per line: a name and the address it stands for, like `printer 10.77.0.50`.
Each answers as the bare name and as `printer.home.arpa`. A name uses letters,
digits and `-` (RFC 952, and RFC 1123 §2.1, which lets a name start with a
digit); reserved names such as `wpad` and
`localhost`, the router's own name and a name listed twice are refused.
Expert note: local A and AAAA records (a hosts file).

### Refuse names that point inside the home

On: answers from the internet that point at a private address are dropped.
Keep it on unless something you use needs otherwise; then add its domain
below instead of switching the protection off. Expert note: DNS rebinding
protection (dnsmasq `stop-dns-rebind`).

### Domains allowed to point inside

One domain per line, like `ts.net` or `corp.example`: names in it may answer
with private addresses (a company VPN, Tailscale). A whole top-level domain
(`com`) is refused. Expert note: `rebind-domain-ok`.

### Local domain

The domain your local names live under. `home.arpa` (the default) is made
for this. Only `home.arpa`, a name under it, or a name under `internal` is
taken: any other name could belong to someone on the internet, and answering
for it at home would hide theirs. Expert note: local zone (`domain=` and
`local=/…/`).

### Names remembered

How many answers the router keeps. 0 remembers nothing. Unit: names.
Default 150, range 0 to 10000 (dnsmasq's hard limit).

### Most servers

How many servers the list may hold. Unit: servers. Default 4, range 1 to 16.

### Most local names

How many local names the list may hold. Unit: names. Default 256, range 1 to
4096.

### Most rebinding exceptions

How many domains may be let through the rebinding protection. Unit: domains.
Default 32, range 1 to 1024.

## Exactly what Apply does on the board

Local names alone are one step, high impact (see below), that nobody notices: write
`/etc/wick/dnsmasq/hosts.d/name-lookup`:

```
# Written by wick-router (name lookup). Local names; change them on the Name lookup page.
10.77.0.50 printer.home.arpa printer
```

dnsmasq reads files in that folder by itself (dnsmasq(8), `--hostsdir`: new
or changed files are read, and records of changed or removed ones dropped).
Nobody drops. Undo puts the old file back.

Anything else (servers, the protection, the cache, the domain) changes
`/etc/NetworkManager/dnsmasq-shared.d/wick-name-lookup.conf`, which dnsmasq
reads only when it starts. One high-impact step:

```
write /var/lib/wick-name-lookup/check.conf      (the new file, to check)
dnsmasq --test --conf-file=/var/lib/wick-name-lookup/check.conf
write /etc/NetworkManager/dnsmasq-shared.d/wick-name-lookup.conf
nmcli connection up wick-lan
systemctl restart hostapd@wlp3s0.service
```

The file, for servers chosen and the protection on:

```
# Written by wick-router (name lookup). wickd rewrites it; change it on the Name lookup page.
domain-needed
bogus-priv
local=/home.arpa/
domain=home.arpa
cache-size=150
stop-dns-rebind
rebind-domain-ok=/ts.net/
no-resolv
server=9.9.9.9
```

If `dnsmasq --test` refuses the file, the step fails before the live file is
touched. The first time anything here is applied, the same step also turns
on wick's shared dnsmasq folders (an empty file in each, and
`/etc/NetworkManager/dnsmasq-shared.d/wick.conf` with `hostsdir=` and
`dhcp-hostsdir=`), so the home network restarts only once. Undo puts the old
files back (or removes new ones), then brings the profile up and restarts
hostapd again.

With DNS over TLS, a change of servers is its own step: write
`/etc/systemd/resolved.conf.d/wick.conf`, then
`systemctl restart systemd-resolved.service`; undo puts the file back and
restarts it again.

If nothing differs from what the machine has, nothing runs.

### Impact and what you will notice

- A local name is **high impact** although nobody drops (dnsmasq re-reads
  its file by itself): a name pointed somewhere else sends everyone at home
  there, so an AI agent's change waits for you to approve it on the page.
  A name you use for the router's own pages (the `hostnames` in
  `wickd.json`, which wickd publishes in `/run/wick/admin-names`) is refused
  outright, with or without the local domain: a look-alike page there could
  collect your password.
- Every other change is **high impact**: a wrong server breaks every lookup
  at home, and the home network restarts. Every device drops for a few
  seconds, and Wi-Fi devices too, because the access point is restarted to
  rejoin the bridge. Names are not answered for those seconds.
- With DNS over TLS, lookups stop for a second or two while the resolver
  restarts.
- Changing a parameter is high impact for an agent too.

## Safety notes

- **Never on the uplink.** Nothing this page writes says where dnsmasq
  listens (`interface=`, `listen-address=`, `port=` are never written), so it
  keeps answering on the home bridge only.
- **Checked before it goes live.** The drop-in is checked with
  `dnsmasq --test` first, and every value in it is a checked address, name or
  number, so no line can carry another option.
- **Keep or undo.** After Apply you have the keep window (90 seconds unless
  changed) to press Keep; if a restart cut you off, everything goes back by
  itself.
- **Encrypted DNS is not invisible DNS.** The servers you choose see every
  name. Apps and browsers with their own encrypted DNS skip the router (and
  its local names and blocklist) entirely.
- **Rebinding exceptions open a door.** Add only domains you trust to answer
  with home addresses.
- **To verify on the board** (NetworkManager 1.46, dnsmasq 2.90): that the
  shared dnsmasq reads both drop-ins and the hosts folder, before apply mode
  is used.

## Sources

- RFC 1034, RFC 1035 (DNS), RFC 9499 (terms), RFC 8375 (`home.arpa`),
  RFC 6303 (locally served zones), RFC 7858 and RFC 8310 (DNS over TLS).
- [dnsmasq(8) on Ubuntu 24.04](https://manpages.ubuntu.com/manpages/noble/man8/dnsmasq.8.html):
  `--hostsdir`, `--stop-dns-rebind`, `--rebind-domain-ok`, `--cache-size`,
  `--test`.
- [resolved.conf(5) on Ubuntu 24.04](https://manpages.ubuntu.com/manpages/noble/man5/resolved.conf.5.html):
  `DNS=`, `DNSOverTLS=`, `Domains=`.
- Jackson, Barth, Bortz, Shao and Boneh, "Protecting Browsers from DNS
  Rebinding Attacks", ACM CCS 2007.
- `docs/research/networking-sources.md`, section 6.
