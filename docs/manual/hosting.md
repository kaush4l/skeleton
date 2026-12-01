# Hosting

Maybe you run something at home that other devices use: a photo server, a
game server, a music library. It lives on one device, at an address like
10.77.0.20, behind a door (a port) like 8080. Nobody remembers
"10.77.0.20:8080".

This page gives it a name the whole home can use, like
`photos.home.arpa`, and shows the address to type into a browser.

It can also keep a **public name**, like `myhome.duckdns.org`, pointing at
your home's internet address. Your internet provider changes that address
from time to time; a public name that follows it is called dynamic DNS.

Reaching the service **from outside** the home is a different, bigger choice.
You can open a door that everyone on the internet can knock on, or dig a
private tunnel that only your own devices can use. This page compares the two
and says what each needs. It never opens a door by itself, and it never
publishes the router's own settings page.

## How it really works

- **Names at home** are A and AAAA records the router's name server
  (dnsmasq) answers from a hosts file in wick's shared folder, under the
  local domain (`home.arpa`, RFC 8375, unless name lookup chose another).
  They work only at home.
- **Dynamic DNS**: most providers take an update as one HTTPS request
  carrying a secret token; the provider sets the name to the address the
  request came from. Many providers speak one shared protocol, **dyndns2**:
  `https://<server>/nic/update?hostname=<name>`, with a user name and a
  password (HTTP Basic), answered with one word (`good`, `nochg`,
  `badauth` ...). A request goes over one address family, so the provider
  sets the A record (IPv4) from a request over IPv4, and the AAAA record
  (IPv6) from a request over IPv6. The standard way is DNS UPDATE (RFC 2136) signed with
  TSIG (RFC 8945); it is not offered yet. Behind another router, the provider
  sees that router's address.
- **Reach from outside**: a door (port forwarding, DNAT) needs a public
  address and is found by scanners within hours; a tunnel (WireGuard, or a
  mesh VPN such as Tailscale) lets only your own authenticated devices in.
  If the uplink's own address is private (RFC 1918) or shared (RFC 6598,
  100.64.0.0/10), another router is in front and a door cannot work at all
  (double NAT).

## The ways

### NetworkManager's dnsmasq for names, curl for the public name

Trade-off: names work at home with nothing extra running, and the public name
needs only curl; the update runs when you apply (not by itself yet), and the
provider learns your address.

- Needs: `nmcli`, `dnsmasq` and `curl` (`apt install curl`).
- Reads: the home profile, `ip -j addr`, `ip -j -4 route show table all`,
  `iw dev`, wick's shared drop-in, its own hosts file and curl file, name
  lookup's hosts file and drop-in (to use its domain and never take a name it
  gives; jobs meet on the machine, never in each other's settings), the
  provider's last answer, `/etc/hostname`, the names the router's own pages
  answer to (`/run/wick/admin-names`), and door forwarding's table file
  `/etc/wick/nftables/wick_doors.nft` (which doors are open).
- Its own setting: the home profile's name (`wick-lan`), in `hosting.json`
  under `way_settings`.

Providers (each request also says `user-agent = "wick-router-hosting/1"`,
because No-IP asks every client to name itself; it is fixed, so a new wickd
never changes a request a schedule approved):

| Provider | Public name | Update (IPv4 request) | IPv6 record | Answer |
|---|---|---|---|---|
| DuckDNS | `<name>.duckdns.org` | `https://www.duckdns.org/update?domains=<name>&token=<token>` | not offered: DuckDNS takes an IPv6 address only written into the request, and a scheduled update must send the same request every time | `OK` or `KO` |
| deSEC | `<name>.dedyn.io`, or your own domain there | `https://update.dedyn.io/?hostname=<name>&myipv6=` (or `myipv6=preserve` with an IPv6 record), the token as the password | `https://update6.dedyn.io/?hostname=<name>&myipv4=preserve` | `good` |
| dyndns2 server | any name the server keeps | `https://<update server>/nic/update?hostname=<name>`, the user name and the token as the password | the same request over IPv6 | `good`, `nochg`, `badauth`, `nohost`, `abuse`, `911` ... |
| your own address | any | your update address with the name in place of `{name}`, the user name and the token as the password | the same request over IPv6 | read when it is a dyndns2 word; shown as it came otherwise |

deSEC sets a family it is not told about from the request's own address, or
deletes it, so each request names the other family (`preserve` keeps it,
empty deletes it), as deSEC's page advises. dyndns2 servers known to speak
it: No-IP (`dynupdate.no-ip.com`), Dynu (`api.dynu.com`) and Hurricane
Electric (`dyn.dns.he.net`). For an IPv6 record the server must answer over
IPv6 and take the address from the request: Dynu and Hurricane Electric say
they do; No-IP says it uses the address the request came from.

Cloudflare is not offered: its API needs the record's id from a first
request and the address written into the second, so it is not one request
a schedule can repeat (proposed as its own ticket).

## What this page shows

- **Services at home**: each service's address to open at home
  (`http://photos.home.arpa:8080/`) and its device and door. (There is no
  outside link here: the address works only at home.)
- **Public name**: the name, who keeps it (the token is never shown), which
  records it keeps, what is kept where (the token: `hosting.json` and the
  0600 curl files; the rest is not secret), the provider's last answer to
  each request in words (marked **stopped** after an answer that says
  stop, **waiting** after the provider's own trouble), and how to keep it up to date by itself: a
  Schedules line such as `ddns daily 06:00 hosting update_now=on` (each run
  sends one update; the plan has the same shape every time, so you approve
  it once).
- **Reach from outside**: the uplink's own address (on the board,
  192.168.10.212, a private one: the hotel's router is in front, so a door
  cannot work), and a comparison read from the machine (architecture A23):
  a door open to everyone, from the doors door forwarding has open (the
  comments in its table file, `/etc/wick/nftables/wick_doors.nft`), said
  "cannot work here" behind another router; and a private tunnel, from the
  interfaces the Tunnel page runs (`tailscale0` on the board, and any
  WireGuard `wg*`). When doors cannot work or none is open and a tunnel
  runs, the page says the tunnel is the way in.

## What this job measures

Each number below is read by the same look as the page and drawn in its **Numbers now**
card, on the concepts page and in MCP's `look`. One that could not be read says "not known"
and why, never a zero. The table is made from the code by the concept test
(`every_chapter_names_each_number_its_job_reports`); its unit is the one read on the
recorded board.

<!-- numbers: made by numbers_part() in packages/router/tests/every_concept_is_explained.rs; a test checks this part -->
| Key | Plain name | Expert term | Unit |
|---|---|---|---|
| `services_named` | Services named at home | local DNS records for home services | count |
| `names_taken` | Names already given | local DNS names (name lookup's file) | count |
| `doors_open` | Doors open from the internet | port forwards (door forwarding's table) | count |
| `behind_another_router` | Another router in front | double NAT | a state, in words |
| `private_roads_in` | Private roads in | mesh VPN and WireGuard interfaces with an address | count |
<!-- end of the numbers -->

Beside them, the page shows these as facts: each service's door (port), the provider's last answer, and the doors door forwarding has open.

## Settings

### Services at home

One per line: a name, the device's address and the service's port:

```
photos 10.77.0.20 8080
```

A name uses letters, digits and `-` (RFC 952, and RFC 1123 §2.1, which
lets a name start with a digit); reserved names
(`wpad`, `localhost`), the router's own name, a name listed twice, a name
name lookup already gives, and a name the router's own pages answer to
(`hostnames` in `wickd.json`, which wickd publishes in `/run/wick/admin-names`
at start; alone or under the local domain) are refused: pointing such a name
at another device could send your password to a look-alike page. Name lookup
refuses it the same way (architecture A43). The port is 1 to 65535. Expert note:
local A and AAAA records (a hosts file), with the service's port.

### Public name provider

Who keeps a public name pointing at your home: none, DuckDNS, deSEC, a
dyndns2 server (No-IP, Dynu, Hurricane Electric and others), or your own
HTTPS update address. The provider learns your home's address every time it is updated. Default: none
(no public name). Expert note: dynamic DNS service (HTTPS update API).

### Public name

The whole name, like `myhome.duckdns.org` (DuckDNS: exactly one name under
`duckdns.org`) or `myhome.dedyn.io`. Expert note: dynamic DNS host name.

### Provider user name

The user name the provider gave you, sent with the token as the password
(HTTP Basic). Needed for a dyndns2 server and your own update address;
deSEC uses the public name itself, DuckDNS none. No-IP: your account's
e-mail; Hurricane Electric: the name itself. 1 to 128 letters, digits, `.`,
`_`, `@`, `+` or `-`. Not a secret: it is shown and kept in `hosting.json`.
Expert note: HTTP Basic user name.

### Update server

Only for a dyndns2 server: its name, like `dynupdate.no-ip.com`,
`api.dynu.com` or `dyn.dns.he.net`. The update goes to
`https://<server>/nic/update?hostname=<name>`. Expert note: dyndns2 server.

### Update address

Only for your own update address: `https://`, a host name, then a path and
query of plain characters, with `{name}` where the public name goes:
`https://dyn.example.net/update?host={name}`. HTTPS only. Refused: a user
name or password in it (`user:pw@`), a query key that carries a secret
(`password=`, `token=`, `key=`, `secret=` and the like: the provider's logs
would keep it), the token itself anywhere in it, and anything curl would
read as a pattern (`[ ] { }`) or that could break the curl file (quotes,
backslashes, spaces, `#`). The token is sent as the password instead. At
most 200 characters. Not a secret: it is shown and kept in `hosting.json`.
Expert note: custom dynamic DNS update URL.

### IPv6 record

On: the name also gets an IPv6 record. A second request goes over IPv6
(`curl --ipv6`), and the provider takes the router's IPv6 address from it,
so the address is never written into the request and a schedule can repeat
it. Not offered with DuckDNS (see the providers above). Default: off.
Expert note: AAAA record, from a second update request over IPv6.

The record is the router's own address, not a home device's: IPv4 doors
lead through the router to a device (NAT), but nothing leads an IPv6
connection on to a device's address. So it helps only a service the router
itself runs. While the gatekeeper is on and opens no door on the router
("Doors open to the internet"), the record is refused with that reason:
nothing would answer there, and clients that try IPv6 first would find the
name worse than with no IPv6 record at all.

### Provider token

The token the provider gave you: 8 to 128 letters, digits, `-`, `.`, `_` or
`~`. It is never shown again; leave the field empty to keep the one saved. A
refusal never repeats what you typed. Expert note: update token (a secret;
kept in a 0600 file, never on a command line).

### Send an update now

On: this plan tells the provider your home's address. It is a request, not a
setting: it is never stored. The update server's name is looked up first,
so a provider set just now is updated at the next Apply. A Schedules line can repeat it. Default: off.
Expert note:
dynamic DNS update (one request; a schedule can repeat it).

### Most services

How many named services the list may hold. Unit: services. Default 64, range
1 to 1024.

### Longest an update may take

An update still running after this long is stopped. wickd's own command time
limit (20 seconds unless changed) also applies. Unit: seconds. Default 15,
range 5 to 120.

### Wait after the provider's trouble

After the provider answers that it has trouble of its own (`911`, `dnserr`,
`servererror`), no update is sent until this long has passed since that
answer (the answer file's time, against the router's clock; when either
cannot be read, none is sent). No-IP asks for 30 minutes, Dynu for 10.
Unit: seconds. Default 1800, range 600 to 86400.

## Exactly what Apply does on the board

Service names are one low-impact step, writing
`/etc/wick/dnsmasq/hosts.d/hosting`:

```
# Written by wick-router (hosting). Service names; change them on the Hosting page.
# photos 10.77.0.20 8080
10.77.0.20 photos.home.arpa photos
```

The comment line keeps the port, so the page reads it back. dnsmasq reads
the folder by itself: nobody drops. Undo puts the old file back. The first
time, wick's shared folders are turned on first: one high-impact step that
restarts the home network once (see Name lookup).

A public name is one high-impact step per record:

```
write /etc/wick-hosting/ddns.curl      (mode 0600: it holds the token)
curl --disable --config /etc/wick-hosting/ddns.curl --proto =https --tlsv1.2 --ipv4 --resolve <server>:443:<address> --fail-with-body --silent --show-error --max-time 15 --create-dirs --output /var/lib/wick-hosting/ddns-answer.txt --write-out '%output{/var/lib/wick-hosting/ddns-status.txt}%{http_code}'
```

and, with an IPv6 record, the same with `/etc/wick-hosting/ddns6.curl`,
`--ipv6`, `/var/lib/wick-hosting/ddns6-answer.txt` and `ddns6-status.txt`.

`--resolve` pins the update server (`www.duckdns.org`, `update.dedyn.io`,
your dyndns2 server or your own address's) to the address its name had
when the router looked (`resolvectl query`), so the token goes there and
nowhere else, however the name answers a moment later (round-6 K-85). A
name can point anywhere (`127.0.0.1.nip.io` points at the router itself),
so the update is refused, at the field, when any answer is the router's
own, on a network the router is on (a home network, or the uplink's, where
the modem is), the home's own public address (what the public name points
at now), or not on the internet. A server set just now is looked up at the
look after you save it, so its first update is sent at the next Apply;
nothing is written or sent before. A name with no answer gets no update,
and the page says so. Your own update address's server must be written in
small letters: the pin names it as written. What the router cannot know: a
public address of another router in front that forwards to a device at
home, unless it is the address your public name points at.

`--write-out` keeps the answer's HTTP status in a file of its own (curl 8.3
or newer; Ubuntu 24.04 has 8.5). A provider that refuses by status alone,
with no word in its answer (deSEC's 401 for a wrong token), is read as
stop too: any 4xx but 408 and 429. A 408, a 429 or a 5xx is the
provider's own trouble, so wick waits. A word in the answer decides over
the status. An older curl writes no status file (it prints the words it
does not know), and only the answer's words are read.

curl runs as root, and an option in its file wins over the command line
(an `output` line would send the answer anywhere root may write). So the
root helper writes a curl file only when it holds exactly these lines: the
header, one `url` over HTTPS, at most one `user`, the user agent; any other
option, however curl could spell it, is refused. The files live in
`/etc/wick-hosting`, root's folder (mode 0700), not inside `/etc/wick`,
which wickd's own user owns. `wickd install` makes that folder, and on an
upgrade removes the curl files an older wick kept in `/etc/wick/hosting`;
the next apply writes them anew and sends one update. The helper runs curl
with an empty environment: no proxy, `CURL_HOME` or certificate variable
reaches it.

The curl file holds the update address (and for every provider but DuckDNS,
`user = "<user>:<token>"`, the token as the password) and the user agent;
the plan page shows it with the token as "(hidden)". `--disable` comes first
so no other curl configuration is read; `--proto =https` allows HTTPS and
nothing else, with the certificate checked; `--ipv4` or `--ipv6` picks the
family the provider reads the address from; `--fail-with-body` fails the
step on an HTTP error but keeps the provider's answer. The answer goes to a
file the page reads, word by word: after an answer that says stop
(`badauth`, `nohost`, `notfqdn`, `numhost`, `badagent`, `!donator`,
`abuse`, `unknown`, DuckDNS's `KO`), the same request is refused until you
change the provider's settings (the curl file would then differ); after the
provider's own trouble, it waits ("Wait after the provider's trouble"). An
HTTP error without one of those words (deSEC answers a wrong token with
HTTP 401) fails the step and is said in the journal, but is not read as
stop yet. The file is written only when the provider, name or
token changed; the request runs then, or when you ask for an update. With no
provider, the curl file (and the token in it) is removed.

Undo puts the old curl file back, but cannot take the update back: the name
keeps pointing at your home until the next update.

### Impact and what you will notice

- Service names are **low impact**: an AI agent may add one itself.
- A public-name update is **high impact**: it publishes your home's internet
  address under your name, and an agent's update waits for you.
- Changing a parameter is high impact for an agent too.

## Safety notes

- **The token never travels on a command line** (other users of the router
  could read it in `/proc`), never in a page, the journal or an MCP answer,
  and its file is readable by its owner only (docs/standard.md F-04, F-06,
  F-07).
- **HTTPS only**, with the certificate checked, and the provider's answer
  is shown cut short and cleaned (it comes from the network).
- **No door is opened here.** The router's own admin page and MCP endpoint
  are never published.
- **Behind another router**, a public name points at that router: it is
  useful only with a tunnel, or once that router forwards a door to you.
- **To verify on the board**: the shared folders (see Name lookup), and a
  real update against each provider, before apply mode is used.

## Sources

- RFC 8375 (`home.arpa`), section 3 (names for the home, answered at home
  only); RFC 2136 (DNS UPDATE), section 2 (the update message); RFC 8945
  (TSIG), section 1.1 (signing DNS update requests with a shared key);
  RFC 1918, section 3 (the private ranges); RFC 6598, section 4 (shared
  space for carrier-grade NAT) and section 7 (`100.64.0.0/10`).
- [curl(1) on Ubuntu 24.04](https://manpages.ubuntu.com/manpages/noble/man1/curl.1.html):
  `--config`, `--disable`, `--proto`.
- [DuckDNS spec](https://www.duckdns.org/spec.jsp), "HTTP API
  Specification" (the update address; `ipv6=` only given, never detected;
  `OK` or `KO`);
  [deSEC dynDNS](https://desec.readthedocs.io/en/latest/dyndns/update-api.html),
  "Update Request" (`update6.dedyn.io`), "IP Update Authentication" (the
  token as the password; the query string discouraged because the address
  is logged), "Determine IP addresses" (`myipv4`, `myipv6`, `preserve`, and
  the advice to name both) and "Update Response" (`good`).
- [No-IP, "Integrate: request"](https://www.noip.com/integrate/request)
  (`/nic/update`, `hostname`, HTTP Basic, the user agent) and
  [No-IP, "Interpret Response"](https://www.noip.com/integrate/response)
  (each code, which ones stop, 911: wait 30 minutes).
- [Dynu, "IP Update Protocol"](https://www.dynu.com/DynamicDNS/IP-Update-Protocol)
  (`api.dynu.com/nic/update`, the source address per family, the codes,
  911: wait 10 minutes).
- [Hurricane Electric, dns.he.net docs](https://dns.he.net/docs.html)
  (`dyn.dns.he.net/nic/update`, the name as the user name and the record's
  key as the password, one request per family).
- curl(1): `--ipv4`, `--ipv6`, `--fail-with-body` (curl 7.76 or newer;
  Ubuntu 24.04 ships 8.5).
- `docs/research/networking-sources.md`, section 15; docs/standard.md O-07,
  O-08, K-03.
