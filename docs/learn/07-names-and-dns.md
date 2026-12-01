# Lesson 7: Names and DNS

You will learn: how a name like `example.com` becomes an address, why the router
remembers answers, how home devices get names of their own, a trick that bad web
pages can play with names and how the router stops it, how answers can be signed
and questions locked, and how a service at home can get a name.

## The story

Computers find each other by number, but people remember names. Nobody wants to
type `9.9.9.9`; everybody can type `example.com`. So every time a phone opens a web
page, it first asks a question: "what is the number for this name?"

The internet keeps a giant phone book for this, split into many pieces held by many
servers all over the world. At home, the phone does not ask the whole world itself.
It asks the router. If the router already knows the answer (because someone asked
a minute ago), it answers at once from its memory. If not, it asks a big name
server on the internet, passes the answer back, and remembers it for a while.

Some names exist only at home: your printer, your photo server. Nobody on the
internet knows them, and nobody should. The router answers those itself, under a
special family name made for homes: `home.arpa`. So the printer can be
`printer.home.arpa`.

Now a trick. A stranger's web page can own a name, say `trick.example`, and make it
answer "my number is 10.77.0.1": that is your router's own number at home. Your
browser trusts the page to talk to its own name... and suddenly the page is talking
to your router. The router can stop this: when an answer from the internet points
a name at an address inside a home, it throws the answer away.

## The real words

- **Name lookup** (expert: **DNS**, the Domain Name System; the router runs a DNS
  **forwarder** and **cache**) turns names into addresses, and remembers answers.
- A name is made of **labels** joined by dots: `printer.home.arpa` has three. Each
  label is letters, digits and `-`, up to 63 characters; a whole name is at most 253.
- The answer for an IPv4 address is an **A record**; for an IPv6 address, an
  **AAAA record**.
- Questions go to **port 53** (UDP, and TCP for big answers).
- The **cache** is the router's memory of answers. Each answer says how long it may
  be kept (its **TTL**, time to live). The router keeps up to 150 names unless you
  change it (0 to 10000).
- The **upstream servers** are the name servers the router asks. On the board,
  dnsmasq asks the router's own resolver (`127.0.0.53`), which asks the hotel's
  server, `192.168.8.1`.
- The **local domain** is the family name home names live under: `home.arpa`
  (RFC 8375). The router answers it itself and never asks the internet.
- **Rebinding protection** (expert: **DNS rebinding protection**, dnsmasq
  `stop-dns-rebind`) drops answers from the internet that point a name at an address
  inside a home (10.x, 172.16 to 172.31, 192.168.x, 100.64/10, 127.x, link-local,
  unique-local IPv6).
- **DNSSEC** (signatures on answers) lets the router check that an answer really
  comes from the name's owner. Signatures chain up to the internet's top, the root.
  The root's keys are the **trust anchor**: key tags 20326 (from 2017) and 38696
  (from 2024).
- **DNS over TLS** (expert: **DoT**, RFC 7858, TCP port 853) locks the questions in
  an encrypted envelope, so nobody between the router and the server can read them.
  **DNS over HTTPS** (DoH, port 443) does too, hidden inside ordinary web traffic.
- **Forced DNS** (expert: a **DNS redirect**): home devices' name questions to any
  other server are answered by the router instead.
- **Hosting** gives a service at home a name and a way to reach it.
- A **public name** (expert: **dynamic DNS**) is a name on the internet, like
  `myhome.duckdns.org`, that a provider keeps pointing at your home's internet
  address, which can change.

## A picture: one question

```text
  phone                router (dnsmasq, 10.77.0.1:53)          the internet
    |                        |                                      |
    | "example.com?" ------> |                                      |
    |                        | in my cache? no.                     |
    |                        | ends in home.arpa? no.               |
    |                        | ---- "example.com?" ---------------> | name servers
    |                        | <--- "93.184.215.14, keep 3600 s" -- |
    |                        | inside a home? no: OK                |
    |                        | (signed? check it, if DNSSEC is on)  |
    | <--- "93.184.215.14" - | remember it for up to 3600 s         |
    |                        |                                      |
    | "printer.home.arpa?" ->| a home name: answer it myself,       |
    | <--- "10.77.0.150" --- | never ask the internet               |
```

## Try it in the lab

1. Open **Name lookup** (<http://127.0.0.1:8199/c/name-lookup>). **Name lookup now**
   says it **Answers on** `10.77.0.1 on br-wick` (the home network only, never the
   uplink), it **Asks** "the router's own resolver (127.0.0.53), which asks
   192.168.8.1", **Questions leave the router** "readable on the way", **Names
   remembered** `150`, **Local domain** `home.arpa`, **Checks signatures** off.
   <!-- lab: name-lookup -->
2. Read the card **Names that point inside the home (rebinding protection)**: "On (on
   by default)". The table above says "not yet: on with the first plan (wick has written
   no settings yet)": wick has not written its own settings on this router yet, and the
   first plan you apply carries the protection with it.
   <!-- lab: name-lookup -->
3. Turn on **Check signatures (DNSSEC)** and press **Check and show the plan**.
   Nothing is planned: with this way, signatures are checked only on answers from
   servers you choose. Go back, type `9.9.9.9` under **Name servers to ask**, and
   check again. Now the plan writes `dnssec` and two lines,
   `trust-anchor=.,20326,8,2,E06D...` and `trust-anchor=.,38696,8,2,683D...`: the
   root's two keys. Step 2, "Give the clock time servers by address, so it can be set
   without a name lookup", is there because signatures are only valid for a time
   window, so the clock must be right, and the clock must not need a name lookup to
   get right.
   <!-- lab: name-lookup | dnssec=on -->
   <!-- lab: name-lookup | dnssec=on | servers=9.9.9.9 -->
4. Back on the form, type `printer 10.77.0.150` under **Local names**. The plan writes
   `10.77.0.150 printer.home.arpa printer`: one line, two names for the printer.
   <!-- lab: name-lookup | local_names=printer 10.77.0.150 -->
5. Turn on **Send every name question to the router** (forced DNS). The plan adds
   `local=/use-application-dns.net/` (this tells Firefox to leave its own DNS over
   HTTPS off) and a firewall table `wick_names` with rules like `udp dport 53 ...
   redirect to :53`, each with a comment saying why: "a home device's name question
   (udp) to any other server is answered by the router". Over IPv6 such questions
   are refused instead, so the device asks again over IPv4.
   <!-- lab: name-lookup | forced_dns=on -->
6. Open **Hosting** (<http://127.0.0.1:8199/c/hosting>). Type `photos 10.77.0.150
   8080` under **Services at home**. The plan's second step writes
   `10.77.0.150 photos.home.arpa photos`.
   <!-- lab: hosting | services=photos 10.77.0.150 8080 -->
7. Still on Hosting, choose **Public name provider** DuckDNS and type the
   **Public name** `myhome.duckdns.org`. Nothing is planned: "The provider's token is
   needed to update the name." The token is a secret, so the page never shows it
   again once saved. Read the card **Reach from outside**: a public name alone does
   not let anyone in; lesson 9 explains doors, lesson 12 tunnels.
   <!-- lab: hosting | provider=duckdns | public_name=myhome.duckdns.org -->
   <!-- lab: hosting -->
8. Open **Diagnostics** (<http://127.0.0.1:8199/c/diagnostics>). The network
   doctor's **Names** row says "Names answer: connectivity-check.ubuntu.com was
   found."
   <!-- lab: diagnostics -->

## Look at the code

The name server's settings file is built in
[`packages/router/src/jobs/name_lookup/dnsmasq_common.rs`](../../packages/router/src/jobs/name_lookup/dnsmasq_common.rs):

```rust
    let mut lines: Vec<String> = vec![
        "# Written by wick-router (name lookup). wickd rewrites it; change it on the Name lookup page.".to_string(),
        "domain-needed".into(),
        "bogus-priv".into(),
        format!("local=/{domain}/"),
        format!("domain={domain}"),
        format!("cache-size={}", s.tuning.get(&NAMES_REMEMBERED)),
    ];
    if s.rebinding_protection {
        lines.push("stop-dns-rebind".into());
```

- The file is a list of lines (`Vec<String>`). The first line says who wrote it.
- `domain-needed`: never send a name without a dot (like `printer`) to the internet.
- `bogus-priv`: answer questions about private addresses at home.
- `local=/home.arpa/`: names in the local domain are answered here and never
  forwarded. `format!` puts the domain's name into the line.
- `cache-size=` comes from a **parameter** (`NAMES_REMEMBERED`): 150 unless you
  change it.
- `if s.rebinding_protection { ... }`: only when the switch is on, the line
  `stop-dns-rebind` is added.

The trust anchors are written into the same file as a constant:

```rust
pub const ROOT_ANCHORS: &[(u16, &str)] = &[
    (20326, "E06D44B80B8F1D39A95C0B0D7C65D08458E880409BBC683457104237C7F8EC8D"),
    (38696, "683D2D0ACB8C9B712A1948B27F741219298D0A450D612C483AF444A4C0FB2B16"),
];
```

Each pair is a key tag (a short number naming the key) and the key's fingerprint (a
SHA-256 digest, written in hex). The comment above it in the file says where the
numbers come from: IANA's published list of root keys.

## What wick cannot do

- DNS over HTTPS is designed but not built: neither dnsmasq nor systemd-resolved
  speaks it. DNS over TLS is offered instead (the "systemd-resolved, DNS over TLS
  upstream" way).
- Forced DNS cannot catch DNS over HTTPS (it looks like any web page), or a VPN on
  the device. Encrypted DNS on port 853 can be refused with its own switch.
- A public name is updated when you apply (or a schedule asks), not by itself. The
  standard way (DNS UPDATE with TSIG) is not offered yet: only DuckDNS and deSEC.
- Behind another router (double NAT, lesson 9), the provider sees that router's
  address, not yours.
- One front door that passes web requests to services at home by their names (a
  **reverse proxy**, like caddy or nginx) is for later: neither program is on the
  board. Certificates for a service at home (ACME, Let's Encrypt) are later too.

## Quiz

1. What does the router do when it already remembers the answer to a question?
2. Why does the router answer `printer.home.arpa` itself instead of asking the
   internet?
3. What does rebinding protection throw away, and why?
4. Why must the clock be right before DNSSEC can work?
5. A device uses DNS over HTTPS in its browser. Can forced DNS catch it? Why or why
   not?

## For grown-ups

- DNS: RFC 1034 (concepts, section 3) and RFC 1035 (message format; A records,
  section 3.4.1; UDP and TCP on port 53, section 4.2); AAAA: RFC 3596; terminology:
  RFC 9499. Label and name limits: RFC 1035, section 2.3.4.
- `home.arpa`: RFC 8375. Locally served reverse zones (`bogus-priv`): RFC 6303.
- DNS rebinding: Jackson and others, "Protecting Browsers from DNS Rebinding
  Attacks", ACM CCS 2007; dnsmasq(8) `--stop-dns-rebind`, `--rebind-domain-ok`.
- DNSSEC: RFC 4033, 4034, 4035; root trust anchors as IANA publishes them
  (`root-anchors.xml`), KSK-2017 (20326) and KSK-2024 (38696).
- DNS over TLS: RFC 7858 (port 853), usage profiles RFC 8310. DNS over HTTPS: RFC
  8484. DNS over QUIC: RFC 9250. Firefox's canary domain `use-application-dns.net`:
  Mozilla's support article "Canary domain - use-application-dns.net".
- Dynamic DNS by the standard: DNS UPDATE, RFC 2136, signed with TSIG, RFC 8945 (not
  offered in wick).
- In wick: `docs/manual/name-lookup.md` (both ways, the clock's way out, every
  setting), `docs/manual/hosting.md`, `packages/router/src/jobs/name_lookup/` and
  `docs/research/networking-sources.md` section 6.

## Answers

1. It answers at once from its cache, without asking the internet, for as long as
   the answer's time to live allows.
2. Because only the home knows that name: it lives under the local domain
   `home.arpa`, which is never forwarded, so the question never leaves the house.
3. Answers from the internet that point a name at an address inside a home. Without
   it, a stranger's web page could use a name of its own to reach the router, a
   printer or a camera at home.
4. Signatures are valid only for a time window. With a wrong clock (the board starts
   in 1970 without a battery clock), every signed answer looks too new or too old
   and would be refused.
5. No. DNS over HTTPS travels on port 443 inside ordinary web traffic, so the router
   cannot tell it apart from any other web page.
