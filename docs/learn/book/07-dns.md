# Names: DNS

People remember names like example.org; computers move packets to numbers like 192.0.2.10 or 2001:db8::10. The system that turns one into the other is the **Domain Name System (DNS)**, defined in RFC 1034 (the ideas) and RFC 1035 (the details). Almost every connection your devices make starts with a DNS question, so the router answers it for the whole home. This chapter climbs from the shape of the namespace to encrypted lookups and reaching your own home by name.

## A tree of names

A name is read from right to left. In `www.example.org.` the last, usually invisible dot is the **root**. Under the root sit the **top-level domains (TLDs)**: `org`, `com`, `uk`, `arpa` and over a thousand more. Under `org` sits `example`, and under that `www`. Each piece between dots is a **label** (at most 63 bytes; a whole name at most 255 bytes, RFC 1035 section 2.3.4).

The tree is cut into **zones**, and each zone is run by whoever owns it. The root zone knows only where the TLD servers are. The `org` servers know only where each `org` domain's servers are. The servers for `example.org` actually hold the answer: they are **authoritative** for that zone. Handing a question down to the next level is called a **delegation**, written as **NS records** (name server records).

There are 13 root server names, `a.root-servers.net` to `m.root-servers.net`, run by 12 organisations. Each name is served by many machines around the world sharing one address (**anycast**), so there are well over a thousand root server instances.

```svg
<svg class="diagram" viewBox="0 0 640 260" role="img" aria-label="The DNS namespace tree: the root, then top-level domains, then example.org and www under it">
<defs><marker id="a-tree" viewBox="0 0 10 10" refX="9" refY="5" markerWidth="7" markerHeight="7" orient="auto"><path d="M0 0L10 5L0 10z" class="dg-fill"/></marker></defs>
<rect class="dg-box" x="270" y="15" width="100" height="36" rx="6"/>
<text class="dg-text" x="320" y="38" text-anchor="middle" font-size="14">root  .</text>
<rect class="dg-box" x="60" y="100" width="100" height="36" rx="6"/>
<text class="dg-text" x="110" y="123" text-anchor="middle" font-size="14">com</text>
<rect class="dg-box" x="270" y="100" width="100" height="36" rx="6"/>
<text class="dg-text" x="320" y="123" text-anchor="middle" font-size="14">org</text>
<rect class="dg-box" x="480" y="100" width="100" height="36" rx="6"/>
<text class="dg-text" x="530" y="123" text-anchor="middle" font-size="14">arpa</text>
<rect class="dg-box" x="250" y="185" width="140" height="36" rx="6"/>
<text class="dg-text" x="320" y="208" text-anchor="middle" font-size="14">example.org</text>
<rect class="dg-box" x="450" y="185" width="160" height="36" rx="6"/>
<text class="dg-text" x="530" y="208" text-anchor="middle" font-size="14">home.arpa</text>
<line class="dg-line" x1="300" y1="51" x2="120" y2="100" marker-end="url(#a-tree)"/>
<line class="dg-line" x1="320" y1="51" x2="320" y2="100" marker-end="url(#a-tree)"/>
<line class="dg-line" x1="340" y1="51" x2="520" y2="100" marker-end="url(#a-tree)"/>
<line class="dg-line" x1="320" y1="136" x2="320" y2="185" marker-end="url(#a-tree)"/>
<line class="dg-line" x1="530" y1="136" x2="530" y2="185" marker-end="url(#a-tree)"/>
<text class="dg-small" x="20" y="250" font-size="12">Each arrow is a delegation (NS records): the parent says who answers for the child.</text>
</svg>
```

## Asking a question: resolvers and forwarders

::: concept name-lookup

Your phone does not walk the tree itself. It holds a tiny **stub resolver** that sends one question to one server and waits. The server that does the walking is a **recursive resolver**: it asks a root server, follows the referral to the TLD servers, follows that to the authoritative servers, and returns the final answer. A **forwarder** is a middle step: it does not walk the tree, it passes questions on to a recursive resolver further up and keeps the answers.

A home router is almost always a **caching forwarder**: devices ask it (it handed out its own address as the name server when they joined; see [/learn/dhcp](/learn/dhcp)), it answers from its memory when it can, and otherwise asks an upstream resolver, usually the provider's or one you choose. Questions travel on **port 53**, normally over UDP, falling back to TCP for large answers (classic UDP answers stopped at 512 bytes; the EDNS(0) extension, RFC 6891, lets them grow).

```svg
<svg class="diagram" viewBox="0 0 640 300" role="img" aria-label="A lookup: the phone asks the router, the router asks a recursive resolver, which asks the root, the org servers and the example.org servers in turn">
<defs><marker id="a-walk" viewBox="0 0 10 10" refX="9" refY="5" markerWidth="7" markerHeight="7" orient="auto"><path d="M0 0L10 5L0 10z" class="dg-fill"/></marker></defs>
<rect class="dg-box" x="10" y="120" width="90" height="44" rx="6"/>
<text class="dg-text" x="55" y="147" text-anchor="middle" font-size="13">phone</text>
<rect class="dg-box" x="140" y="120" width="100" height="44" rx="6"/>
<text class="dg-text" x="190" y="140" text-anchor="middle" font-size="13">router</text>
<text class="dg-small" x="190" y="157" text-anchor="middle" font-size="12">forwarder</text>
<rect class="dg-box" x="290" y="120" width="120" height="44" rx="6"/>
<text class="dg-text" x="350" y="140" text-anchor="middle" font-size="13">recursive</text>
<text class="dg-small" x="350" y="157" text-anchor="middle" font-size="12">resolver</text>
<rect class="dg-box" x="480" y="20" width="150" height="40" rx="6"/>
<text class="dg-text" x="555" y="45" text-anchor="middle" font-size="13">root server</text>
<rect class="dg-box" x="480" y="122" width="150" height="40" rx="6"/>
<text class="dg-text" x="555" y="147" text-anchor="middle" font-size="13">org servers</text>
<rect class="dg-box" x="480" y="224" width="150" height="40" rx="6"/>
<text class="dg-text" x="555" y="249" text-anchor="middle" font-size="13">example.org servers</text>
<line class="dg-accent" x1="100" y1="135" x2="140" y2="135" marker-end="url(#a-walk)"/>
<line class="dg-accent" x1="240" y1="135" x2="290" y2="135" marker-end="url(#a-walk)"/>
<line class="dg-line" x1="410" y1="125" x2="480" y2="45" marker-end="url(#a-walk)"/>
<line class="dg-line" x1="410" y1="142" x2="480" y2="142" marker-end="url(#a-walk)"/>
<line class="dg-line" x1="410" y1="158" x2="480" y2="240" marker-end="url(#a-walk)"/>
<text class="dg-small" x="425" y="75" font-size="12">1 "ask org"</text>
<text class="dg-small" x="418" y="135" font-size="12">2</text>
<text class="dg-small" x="400" y="215" font-size="12">3 the answer</text>
<line class="dg-ok" x1="290" y1="152" x2="240" y2="152" marker-end="url(#a-walk)"/>
<line class="dg-ok" x1="140" y1="152" x2="100" y2="152" marker-end="url(#a-walk)"/>
<text class="dg-small" x="20" y="290" font-size="12">Accent: the question goes up. Green: the answer comes back and is cached on the way.</text>
</svg>
```

How this router does it: it answers names for every home network on its home address, port 53, and never on the uplink, so it is not an **open resolver** that strangers could abuse. It keeps answers in a cache for as long as their time to live allows. You choose the upstream servers, or it uses the ones the uplink offered. It can send names in one domain to a different server (**split DNS**), for example a company's names into a tunnel. It can also turn around devices that try to ask some other server directly (forced DNS; see [/learn/blocklists](/learn/blocklists)).

::: try
On your own computer, run `nslookup example.org`. The first lines name the server that answered: at home, that is usually the router's home address. Then open `/c/name-lookup` and read which upstream servers the router uses.
:::

::: quiz
? Which server actually holds the answer for www.example.org?
- A root server
- The router
+ An authoritative server for example.org
= The root and the TLD servers only refer you onward; the zone's own authoritative servers hold its records.
? What does a home router usually do with a name it has not seen?
+ Forward it to an upstream recursive resolver and cache the reply
- Ask every root server at once
- Answer "no such place"
= A home router is a caching forwarder: it passes new questions up and remembers the answers.
:::

## Records, time to live and caching

An answer is a set of **resource records**. Each has a name, a type, a class (nearly always IN), a time to live and data. The types you meet most:

| Type | Holds | Example |
|---|---|---|
| A | an IPv4 address | `example.org A 192.0.2.10` |
| AAAA | an IPv6 address | `example.org AAAA 2001:db8::10` |
| CNAME | "this name is an alias of that one" | `www CNAME example.org` |
| MX | the mail server, with a preference (lower is tried first) | `MX 10 mail.example.org` |
| TXT | free text, used for mail checks and ownership proofs | `"v=spf1 ..."` |
| PTR | the name for an address (reverse lookup) | `10.2.0.192.in-addr.arpa PTR example.org` |
| NS | which servers answer for a zone | `example.org NS ns1.example.net` |

Reverse lookups live under `in-addr.arpa` (IPv4, digits reversed) and `ip6.arpa` (IPv6, one label per hex digit, reversed). A CNAME may not sit beside other records at the same name (RFC 1034 section 3.6.2), which is why a bare domain usually cannot be a CNAME.

The **time to live (TTL)** is a number of seconds the zone owner chooses (RFC 1035 allows up to 2^31 - 1). A cache may reuse a record until its TTL runs out, then must ask again. Short TTLs (60 s) let an owner move fast; long ones (86,400 s, a day) cut traffic. Caches also remember failures: under **negative caching** (RFC 2308) an answer of "no such name" (**NXDOMAIN**) or "name exists but has no record of this type" (**NODATA**) is kept for a time taken from the zone's SOA record, so a typo is not re-asked a thousand times.

::: quiz
? A record has a TTL of 300. What may a cache do?
+ Reuse it for up to 5 minutes, then ask again
- Keep it forever
- Ask again on every question
= TTL is seconds of reuse; 300 seconds is five minutes.
:::

## Local names and rebinding protection

::: concept hosting

Devices at home need names too: the printer, a photo server, a game server. RFC 8375 sets aside **home.arpa** for exactly this. Names under it are answered by the home's own router and are never sent to the internet, so `photos.home.arpa` can mean your photo server and the same name means something else in your neighbour's house without conflict. Older homes used made-up endings like `.local` or `.lan`; `.local` actually belongs to multicast DNS (RFC 6762), and invented endings may one day become real TLDs.

How this router does it: on the Hosting page (local names, dynamic DNS) you give a home device a name; the router then answers A and AAAA records for it under the local domain, `home.arpa` unless you chose another. It never forwards those names upstream, never forwards a name with no dot in it, and answers reverse lookups of private ranges itself (RFC 6303), so your home's layout does not leak to the provider.

A related danger is **DNS rebinding**. A stranger's web page can own a public name and make it answer, a moment later, with a private address such as your router's own. Your browser thinks it is still talking to the same site, so the page's script can now reach the router or a camera inside your home. The defence is simple: refuse public answers that point at private addresses (the RFC 1918 ranges, IPv6 link-local and unique local). The router does this, with exceptions only for domains you list, and its own admin pages also check which name they were asked for.

### Reaching home by name: dynamic DNS

Your provider may change your home's public address from time to time. **Dynamic DNS** keeps a public name, such as one under a provider's domain, pointing at it: the router sends an update request, usually one HTTPS request carrying a secret token, and the provider sets the A record to the address the request came from (an update sent over IPv6 sets the AAAA record). The standard way is a signed DNS UPDATE (RFC 2136 with TSIG, RFC 8945). A name only helps if the address is truly yours: behind another router or carrier-grade NAT, the name points at someone else's door (see [/learn/port-forwarding](/learn/port-forwarding)). The Hosting page compares opening a door with using a tunnel and never opens one by itself.

::: try
Open `/c/hosting` and read which local domain the router uses and whether a public name is kept. On your own computer, `nslookup` a home name you set up, for example `printer.home.arpa`, and see that the router answers it.
:::

::: quiz
? Why use home.arpa rather than an invented ending such as .home?
+ It is reserved for home networks and will never be a public TLD
- It makes names resolve faster on the internet
- It encrypts the lookups
= RFC 8375 reserves home.arpa for local use; an invented ending could later be delegated publicly.
? What does rebinding protection refuse?
- All answers with IPv6 addresses
+ Answers from the internet that point at private addresses
- Names longer than 63 bytes
= A public name answering with a home address is how a web page reaches inside; those answers are dropped.
? Your public address changes. What keeps a name pointing at it?
- NXDOMAIN
- A PTR record
+ Dynamic DNS updates
= The router tells the name provider the new address each time it changes.
:::

## Trust and privacy: DNSSEC and encrypted DNS

Plain DNS has two weaknesses: anyone on the path can read the questions, and anyone who can answer first can lie.

**DNSSEC** (RFC 4033, with RFC 4034 and RFC 4035) fixes the lying. Each signed zone publishes its keys (**DNSKEY**) and signs its records (**RRSIG**); the parent zone publishes a fingerprint of the child's key (**DS**). A validating resolver follows that chain from the root's own key, the **trust anchor**, down to the answer and rejects anything whose signature fails ("bogus"). Signatures are valid only within a time window, so the clock must be right. DNSSEC proves an answer is genuine; it hides nothing.

**Encrypted DNS** fixes the reading. **DNS over TLS (DoT)**, RFC 7858, wraps DNS in TLS on TCP port 853. **DNS over HTTPS (DoH)**, RFC 8484, carries it inside ordinary HTTPS on port 443. Both hide your questions from everyone between you and the resolver you chose: the café Wi-Fi, the hotel, your provider. They do not hide them from that resolver, which now sees everything, and they do not hide which sites you then visit: the destination address is still visible, and so, often, is the site name in the TLS handshake (see [/learn/tls-and-admin](/learn/tls-and-admin)). DoT is easy to spot and block by its port; DoH looks like any web page, which matters for the next chapter.

::: quiz
? What does DNSSEC give you?
+ Proof that an answer came unchanged from the zone owner
- Privacy of your questions
- Faster lookups
= DNSSEC signs; it does not encrypt.
:::

## Check yourself

::: quiz
? Which record type maps a name to an IPv6 address?
- A
+ AAAA
- PTR
= A is IPv4, AAAA is IPv6, PTR goes from address to name.
? Under RFC 2308, what is cached when a name does not exist?
+ The NXDOMAIN answer, for a time from the zone's SOA record
- Nothing; failures are never cached
- The root server's address only
= Negative caching keeps "no such name" so repeated typos do not reach the servers again.
? With DNS over HTTPS to a public resolver, who can still see your questions?
- The hotel Wi-Fi
- Your internet provider
+ The resolver you send them to
= Encryption protects the path; the resolver at the end reads every question.
:::
