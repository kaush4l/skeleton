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

Three more switches help. The router can check that an answer really comes
from the owner of a name, by its signature, so nobody on the way can forge
it. It can catch devices that ask some other phone book behind its back, and
answer them itself. And it can send its own questions out in a locked
envelope, so the hotel cannot read them.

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
- **DNS over HTTPS** (RFC 8484) hides them too, inside ordinary web traffic on
  port 443. Neither dnsmasq nor systemd-resolved speaks it (see "DNS over
  HTTPS: designed, not built" below).
- **Per-domain servers** ("split DNS"): `server=/corp.example/10.8.0.53` sends
  names in one domain to one server, for example a company's over a tunnel
  (dnsmasq(8), `--server`).
- **DNSSEC** (RFC 4033, RFC 4034, RFC 4035): signed domains carry signatures
  that chain up to the root zone's keys. A validating resolver refuses an
  answer whose signature does not check out ("bogus"), and proves that an
  unsigned answer is allowed to be unsigned. The chain starts at **trust
  anchors**: the root's key-signing keys as IANA publishes them, key tag 20326
  (KSK-2017) and key tag 38696 (KSK-2024, the key the root rolled to).
  Signatures are valid only for a time window, so the clock must be right.
- **Forced DNS**: a destination NAT rule (`redirect to :53`) turns home
  devices' questions to other servers around to the router. Encrypted DNS on
  port 853 (DNS over TLS, RFC 7858; DNS over QUIC, RFC 9250) can be refused by
  port. DNS over HTTPS cannot: it looks like any web page. Firefox looks up
  `use-application-dns.net` and leaves its own DNS over HTTPS off when the
  network's name server says that name does not exist, unless the person
  turned it on (Mozilla's support article "Canary domain -
  use-application-dns.net").

## The ways

Two ways do this job. Both keep NetworkManager's dnsmasq answering the home
network; they differ in how questions leave the router. The board runs the
first.

One way does the job at a time: the one wickd found running when it first
started (or, when none was running, the first that can run here). The two
ways hand the job to each other: choose the other under **Way** (Advanced
details) and the page makes one plan that takes the old way's work off and
puts the new way's on. Your settings come along; the new way checks them
(DNS over TLS needs each server's name). The plan is high impact, and if you
do not press Keep in time, all of it is undone and the old way is back. On
the board, where the plain way runs, this is how DNS over TLS is turned on.

Both ways write the same dnsmasq drop-in, the same forced-DNS table and the
same time servers by address; each way has its own way of checking
signatures (below).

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
- Checks signatures itself: with DNSSEC on, the drop-in gets `dnssec` and one
  `trust-anchor=.,<key tag>,8,2,<digest>` line per root key. Only with servers
  you choose: with none, dnsmasq's answers come through the router's own
  resolver, which this way does not set up to pass signatures on. Only when
  `dnsmasq --version` lists DNSSEC (2.90 on the board does): a dnsmasq built
  without it would refuse to start.
- Handing over to DNS over TLS: nothing of its own to take off (its lines are
  in the drop-in both ways write, which the new way rewrites).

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
- Checks signatures through resolved: with DNSSEC on, its file gets
  `DNSSEC=yes`, and `/etc/dnssec-trust-anchors.d/wick.positive` holds the
  root's two keys as DS records (`. IN DS 20326 8 2 E06D...`). A positive
  anchor for the root replaces resolved's built-in one
  (dnssec-trust-anchors.d(5)), which in systemd 255 predates the 2024 key.
- Handing back to plain DNS: its stop removes resolved's file and the trust
  anchors and restarts resolved, run with this way's own declaration; then
  the plain way writes its servers.
- Not run on the board yet; tested with hand-written answers and through the
  handover from the recorded board.

### The clock's way out (both ways)

After a long power-off the board's clock starts from the last time it saved,
which can be days behind. Then a server's certificate seems not to have begun
yet, or a signature's time window seems not to have opened: TLS fails, or
every signed answer is refused, and the clock service cannot look up its own
time servers' names either. So while DNS over TLS or DNSSEC is on, the way
in use also writes `/etc/systemd/timesyncd.conf.d/wick-name-lookup.conf` with
time servers by address (`NTP=216.239.35.0 216.239.35.4 162.159.200.1
162.159.200.123`: the anycast addresses Google and Cloudflare publish for
time.google.com and time.cloudflare.com) and restarts `systemd-timesyncd`
(low impact: the clock keeps running). The clock can then always be set, and
names work again. When neither is on, the file is taken away again. Both
switches also wait to be planned until `timedatectl` says the clock was set
from the network.

### DNS over HTTPS: designed, not built

Neither dnsmasq nor systemd-resolved speaks DNS over HTTPS (RFC 8484). A third
way would run a small proxy on the router: dnscrypt-proxy (`apt install
dnscrypt-proxy`; it speaks DNS over HTTPS to servers named by DNS stamps)
listening on the router's loopback, with dnsmasq asking only it
(`no-resolv`, `server=127.0.2.1`). Its need would be the `dnscrypt-proxy`
program, and its plan would write the proxy's file and restart it. It is not
built: the board has no proxy, and DNS over TLS already hides the questions
from everyone on the way with what the board has. DNS over HTTPS helps only
where port 853 is blocked.

## What this page shows

- **Name lookup now**: where the home network's name server answers, which
  servers it asks (the ones you chose, or what the router's resolver asks
  now), whether questions leave the router encrypted, whether rebinding
  protection is on (before wick has written its file: "not yet: on with the
  first plan", since it is on by default), how many names are remembered,
  and the local domain.
  "Read from" says where these facts came from, and anything that could not
  be read is listed.
- A note when protection is on and the router sends some domains to their
  own servers on purpose (on the board: Tailscale's `ts.net`, whose answers
  are 100.64.0.0/10 addresses the protection would drop).
- **Name lookup now** also says whether signatures are checked, and whether
  devices that ask their own name server are answered by the router (or the
  rules are written but not loaded), and any drift of the forced-DNS table.
- **Local names**: each name with its domain, and its address.
- **Servers for one domain**: each domain and its server, and a note when
  rebinding protection would drop the private addresses it answers with.
- **Signatures (DNSSEC)** and **Every question to the router (forced DNS)**:
  what each switch does now, and what it cannot do.
- **Other records**: each record's name, its kind and its answer.
- "Not here": DNS over HTTPS (designed above), a query log.
- The settings form, what this way may read and change, and what was read.

## What this job measures

Numbers (`Job::metrics`), all read by the same look as the page; one that
could not be read is "not known" with the reason, never a zero.

| Key | Plain name | Expert term | Unit | Read from |
|---|---|---|---|---|
| `forced_dns` | Devices kept from skipping the router | forced DNS (dstnat redirect of port 53) | a state: on (good), written but not loaded, off | the forced-DNS table in the running rules (root) and its file; not known when the rules cannot be read |
| `encrypted_upstream` | Questions leave the router encrypted | DNS over TLS to the upstream resolvers | a state | `resolvectl status` |
| `dnssec` | Answers checked for forgery | DNSSEC validation | a state | wick's drop-in; not known before wick wrote one |
| `networks_answered` | Networks it answers | shared networks whose dnsmasq reads wick's files | count | the home profile and NetworkManager's list |
| `servers_asked` | Name servers chosen | upstream resolvers set (0: the uplink's own) | count | the settings |
| `local_names` | Local names | local A/AAAA records | count | the settings |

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
same address twice. So is any address the router itself holds (its home
address 10.77.0.1, the guest network's, the uplink's, the tunnel's, as
`ip -j addr` lists them): dnsmasq would skip it or ask itself in a loop, and
no internet name would resolve at home. Choosing a server is a trust decision: it sees every name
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

On: answers from the internet that point at a private address (10.x,
172.16 to 172.31, 192.168.x, 100.64/10, 127.x, link-local, unique-local
IPv6) are dropped, so a web page cannot use a name of its own to reach the
router, the printer or a camera at home. Default: off in a fresh settings
file, but **the first start sets it on**: a router whose name lookup wick has
never written starts with it on, and with the domains
the router's own resolver sends to servers of their own (Tailscale's
`ts.net`) already let through; nothing changes until you apply a plan, and
the first plan carries it. The local domain (`home.arpa`) is always let
through by name; its names are answered here anyway. Keep it on unless
something you use needs otherwise; then add its domain below instead of
switching the protection off. Expert note: DNS rebinding protection (dnsmasq
`stop-dns-rebind`, with `rebind-domain-ok=/<local domain>/...`; standard
H-02).

### Domains allowed to point inside

One domain per line, like `ts.net` or `corp.example`: names in it may answer
with private addresses (a company VPN, Tailscale). A whole top-level domain
(`com`) is refused. Expert note: `rebind-domain-ok`.

### Servers for one domain

One per line: a domain and the server that answers for it, like
`corp.example 10.8.0.53` for a company's names over a tunnel. Questions in
that domain go to that server only, in plain DNS, even with DNS over TLS on.
dnsmasq does not check signatures for such a domain (dnsmasq(8), `--server`:
validation is off for a domain with its own server unless it has its own
trust anchor). A whole top-level domain (`com`) is refused, except names
under `internal`; so is the local domain, which the router answers itself,
an address the router holds, and the same domain twice. With rebinding protection on, private addresses
in its answers are dropped unless the domain is also under "Domains allowed
to point inside". Expert note: per-domain servers, split DNS (dnsmasq
`server=/domain/address`).

### Other records

One per line, each about a name in the local domain:

```
cname print.home.arpa printer.home.arpa
mx home.arpa mail.home.arpa 10
srv _ldap._tcp.home.arpa nas.home.arpa 389 0 5
txt home.arpa the family network
```

- `cname`: the first name is another name for the second, which must be one
  of the local names (dnsmasq answers a CNAME only for a name it holds). A
  local name cannot also be another name, and a name has one CNAME. A name
  with a CNAME has no other record (RFC 1034 section 3.6.2, RFC 2181
  section 10.1), so no `mx`, `srv` or `txt` line for it, and the local
  domain itself (`home.arpa`) never gets one.
- `mx`: mail for the domain goes to that host, the lower preference first
  (1 when left out, as dnsmasq does). The host may be outside the home, and
  is never a name with a CNAME (RFC 2181 section 10.3).
- `srv`: a service (`_name._tcp` or `_name._udp`, then the domain) runs on
  that computer and door, with a priority and a weight (both 0 when left
  out). The computer is never a name with a CNAME (RFC 2782).
- `txt`: a note on a name, up to 255 bytes, without quotes, backslashes,
  commas or `#`.

A record for a name outside the local domain is refused: it would hide the
real one on the internet from everyone at home. Default: none. Expert note:
CNAME (RFC 1034), MX (RFC 5321), SRV (RFC 2782), TXT (RFC 1035), written as
dnsmasq's `cname=`, `mx-host=`, `srv-host=` and `txt-record=` lines in the
drop-in.

### Check signatures (DNSSEC)

On: answers from signed domains must carry a valid signature, or the name
fails, so nobody on the way can forge them. It needs the clock to be right
(the plan waits until it was set from the network, and the clock's way out
is written), servers that pass signatures on (most public ones do; some
hotel and provider servers do not, and then every name fails), and, with the
plain way, servers you choose and a dnsmasq built with DNSSEC. High impact:
a wrong setting breaks every name at home. Expert note: DNSSEC validation
(RFC 4033 to 4035) with the root's trust anchors 20326 and 38696; dnsmasq
`dnssec` and `trust-anchor=`, or resolved `DNSSEC=yes`.

Default: off.

### Send every name question to the router

On: a device's name question (port 53) to any other server is answered by
the router instead, so local names, the blocklist and encrypted DNS apply to
it too. It covers every home network: the home bridge and each other network
wick made (the guest's, each VLAN network's, `br-<name>`, read from the
profile list), each answered by its own network's name server. Over IPv4 the
question is turned around; over IPv6 it is refused (a turned-around IPv6
question would go to whichever address the kernel picks first on the bridge,
where the name server is not known to answer), so the device asks again over
IPv4. The router also tells Firefox to leave its own DNS over HTTPS off.

What it cannot catch, plainly: DNS over HTTPS (port 443, like every web
page); DNS over TLS or QUIC on port 853 unless the next switch is on; a VPN on
the device. High impact: a wrong rule breaks every name at home. Expert note:
forced DNS, an nftables `redirect to :53` (IPv4) in `table inet wick_names`,
`prerouting` at priority `dstnat`, and `reject` for IPv6 port 53 in its
`forward` chain.

Default: off.

### Refuse encrypted DNS on port 853

On: home devices' DNS over TLS (TCP 853) and DNS over QUIC (UDP 853) to any
outside server is refused, so they fall back to plain questions, which forced
DNS then answers. DNS over HTTPS uses port 443 like every web page and cannot
be refused this way. Expert note: `reject` for TCP and UDP port 853 in the
`forward` chain of `table inet wick_names`.

Default: off.

### Way

Which program does this job: NetworkManager's dnsmasq asking plain servers,
or systemd-resolved asking over TLS. Choosing the other makes one handover
plan (see "The ways"): the old way's work comes off, the new way's goes on,
and without Keep it all goes back. Always high impact. Expert note: a
handover plan between two ways of one job (architecture O6).

Default: `upstream` (NetworkManager's dnsmasq, plain DNS upstream), the way the board runs.

### Local domain

The domain your local names live under. `home.arpa` (the default) is made
for this. Only `home.arpa`, a name under it, or a name under `internal` is
taken: any other name could belong to someone on the internet, and answering
for it at home would hide theirs. Expert note: local zone (`domain=` and
`local=/…/`).

### Names remembered

How many answers the router keeps. 0 remembers nothing. Unit: names.
Default 150, range 0 to 10000 (dnsmasq's hard limit). With "Check
signatures" on in the plain-DNS way, at least 150: dnsmasq keeps the keys it
checks with in this cache and refuses to start with less ("cannot reduce
cache size from default when DNSSEC enabled"), a check `dnsmasq --test` does
not make, so the page refuses it first.

### Most servers

How many servers the list may hold. Unit: servers. Default 4, range 1 to 16.

### Most local names

How many local names the list may hold. Unit: names. Default 256, range 1 to
4096.

### Most rebinding exceptions

How many domains may be let through the rebinding protection. Unit: domains.
Default 32, range 1 to 1024.

### Most servers for one domain

How many lines the list of servers for one domain may hold. Unit: lines.
Default 16, range 1 to 256.

### Most other records

How many lines the list of other records (CNAME, MX, SRV, TXT) may hold.
Unit: records. Default 64, range 1 to 1024.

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
rebind-domain-ok=/home.arpa/ts.net/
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

**Every shared network restarts, not only the home one.** NetworkManager
gives every shared network's dnsmasq the same folder, so the guest network's
and each VLAN network's dnsmasq read this drop-in too, and only when they
start. A change brings the home profile and every other active `wick-net-*`
profile up again, then restarts each radio once (after every bridge is back),
so guests never keep the old servers or the old protection. The step's
sentence and notice name every network that drops.

**Guests see the local names too.** For the same reason, the guest network's
name server reads the local names file: a guest can learn that
`printer.home.arpa` is 10.77.0.50, though the guest wall drops every
connection to it. Nothing in dnsmasq limits a name to one network; keeping
the names from guests needs a name server of the guest network's own (not
built). The Local names card says so whenever another network is shared.

With DNS over TLS, a change of servers is its own step: write
`/etc/systemd/resolved.conf.d/wick.conf` (and, with DNSSEC,
`/etc/dnssec-trust-anchors.d/wick.positive`), then
`systemctl restart systemd-resolved.service`; undo puts the files back and
restarts it again.

With DNSSEC on and the plain way, the drop-in ends:

```
no-resolv
server=9.9.9.9
dnssec
trust-anchor=.,20326,8,2,E06D44B80B8F1D39A95C0B0D7C65D08458E880409BBC683457104237C7F8EC8D
trust-anchor=.,38696,8,2,683D2D0ACB8C9B712A1948B27F741219298D0A450D612C483AF444A4C0FB2B16
```

Forced DNS is its own two steps, as every wick firewall table is: write a
scratch copy and check it (`nft -c -f /etc/wick/nftables/wick_names.check`),
then write `/etc/wick/nftables/wick_names.nft` and load it
(`nft -f /etc/wick/nftables/wick_names.nft`, one transaction that replaces
only this table). Undo loads the old file again, or removes a new table
(`nft destroy table inet wick_names`). At boot it is loaded again before the
network comes up. The table, with both switches on and a guest network
beside the home one (alone, the home bridge is named by itself,
`iifname "br-wick"`):

```
table inet wick_names {
	chain prerouting {
		type nat hook prerouting priority dstnat; policy accept;
		iifname { "br-wick", "br-guest" } meta nfproto ipv4 udp dport 53 fib daddr type != local redirect to :53 comment "..."
		iifname { "br-wick", "br-guest" } meta nfproto ipv4 tcp dport 53 fib daddr type != local redirect to :53 comment "..."
	}
	chain forward {
		type filter hook forward priority filter; policy accept;
		iifname { "br-wick", "br-guest" } meta nfproto ipv6 tcp dport 53 reject with tcp reset comment "..."
		iifname { "br-wick", "br-guest" } meta nfproto ipv6 udp dport 53 reject comment "..."
		iifname { "br-wick", "br-guest" } tcp dport 853 reject with tcp reset comment "..."
		iifname { "br-wick", "br-guest" } udp dport 853 reject comment "..."
	}
}
```

Forced DNS also adds `local=/use-application-dns.net/` to the drop-in (the
home network restarts once).

The clock's way out, when DNS over TLS or DNSSEC is turned on: write
`/etc/systemd/timesyncd.conf.d/wick-name-lookup.conf`, then
`systemctl restart systemd-timesyncd.service` (low impact). When both are
off again, the file is removed and timesyncd restarted.

### Handing over between the ways

From plain DNS to DNS over TLS (Way: systemd-resolved): the plain way has
nothing of its own to stop, so the plan is the new way's start, each step
named "New way (...)": resolved's file and a restart, the drop-in without
servers (the home network restarts), the time servers by address. From DNS
over TLS back to plain DNS: first "Old way (...)": remove resolved's file
(and the trust anchors) and restart resolved, run with the DNS-over-TLS
way's own declaration; then the plain way's drop-in with its servers, and
the time servers taken away when nothing needs them. Undo runs newest first,
so the old way comes back last and whole.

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
  at home, and the home network restarts. DNSSEC and forced DNS are high
  impact too: either can break every name at home. A handover is always high
  impact. Every device drops for a few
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
  its local names and blocklist) entirely. Forced DNS catches plain questions
  and can refuse port 853; DNS over HTTPS on port 443 still gets through
  (Firefox is asked to leave it off; other apps are not).
- **Signatures need time and honest servers.** With DNSSEC on and a clock
  that is wrong, or servers that drop signatures, every signed name fails;
  the plan waits for the clock, and the clock's way out keeps the clock
  settable.
- **Rebinding exceptions open a door.** Add only domains you trust to answer
  with home addresses.
- **To verify on the board** (NetworkManager 1.46, dnsmasq 2.90): that the
  shared dnsmasq reads both drop-ins and the hosts folder, before apply mode
  is used.

## Sources

- RFC 1034, RFC 1035 (DNS), RFC 9499 (terms), RFC 8375 (`home.arpa`),
  RFC 6303 (locally served zones), RFC 7858 and RFC 8310 (DNS over TLS),
  RFC 8484 (DNS over HTTPS), RFC 9250 (DNS over QUIC, UDP port 853),
  RFC 4033, RFC 4034 and RFC 4035 (DNSSEC; RFC 4035 section 5 on validation).
- [IANA root zone trust anchors](https://data.iana.org/root-anchors/root-anchors.xml)
  (read 2026-12-01): key tags 20326 and 38696, algorithm 8, digest type 2.
- [dnssec-trust-anchors.d(5) on Ubuntu 24.04](https://manpages.ubuntu.com/manpages/noble/man5/dnssec-trust-anchors.d.5.html):
  positive anchors for the root replace the built-in one.
- nft(8): `redirect`, `fib`, the `nat` hook at priority `dstnat`.
- Mozilla's support article "Canary domain - use-application-dns.net" (the
  page could not be fetched automatically on 2026-12-01; the behaviour is
  described from it as published).
- [dnsmasq(8) on Ubuntu 24.04](https://manpages.ubuntu.com/manpages/noble/man8/dnsmasq.8.html):
  `--hostsdir`, `--stop-dns-rebind`, `--rebind-domain-ok`, `--cache-size`,
  `--test`, `--dnssec`, `--trust-anchor`, `--server` (a domain with its own
  server is not validated unless it has its own trust anchor), `--local`.
- [resolved.conf(5) on Ubuntu 24.04](https://manpages.ubuntu.com/manpages/noble/man5/resolved.conf.5.html):
  `DNS=`, `DNSOverTLS=`, `Domains=`, `DNSSEC=`.
- Jackson, Barth, Bortz, Shao and Boneh, "Protecting Browsers from DNS
  Rebinding Attacks", ACM CCS 2007.
- `docs/research/networking-sources.md`, section 6.
