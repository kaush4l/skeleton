# Blocklists: saying "no such place"

Many ads, trackers and scam sites are fetched from a fairly small set of names. If the router answers those names with "nowhere", the device gives up before it ever connects. This trick is a **DNS sinkhole**. It covers every phone, laptop and television at home at once with nothing installed on them, and it costs almost nothing to run. It also has clear limits, and knowing them is half of using it well. This chapter builds on [/learn/dns](/learn/dns).

## The sinkhole idea

::: concept blocklist

Normally a device asks the router "what is the address of `ads.example.com`?" and the router passes the question up and returns the real address. With a blocklist, the router checks the name first. If the name is on a list, the router answers by itself and never asks upstream. It can answer in two ways:

- The **unspecified address**: `0.0.0.0` for an A question, `::` for an AAAA question. The device tries to connect to "no address" and fails at once. Both families are needed, or the device simply reaches the tracker over IPv6.
- **NXDOMAIN**, "no such name". Clean and honest, though some apps then retry more often.

Why `0.0.0.0` and not `127.0.0.1`? The loopback address points at the device itself; if the device happens to run a small web server, the request lands there and may hang. The unspecified address fails immediately.

```svg
<svg class="diagram" viewBox="0 0 640 250" role="img" aria-label="A sinkhole: a question for a listed name is answered 0.0.0.0 by the router, while a normal name is forwarded upstream">
<defs><marker id="a-sink" viewBox="0 0 10 10" refX="9" refY="5" markerWidth="7" markerHeight="7" orient="auto"><path d="M0 0L10 5L0 10z" class="dg-fill"/></marker></defs>
<rect class="dg-box" x="10" y="95" width="110" height="50" rx="6"/>
<text class="dg-text" x="65" y="125" text-anchor="middle" font-size="14">phone</text>
<rect class="dg-box" x="240" y="85" width="150" height="70" rx="6"/>
<text class="dg-text" x="315" y="113" text-anchor="middle" font-size="14">router</text>
<text class="dg-small" x="315" y="133" text-anchor="middle" font-size="12">is it on a list?</text>
<rect class="dg-box" x="490" y="20" width="140" height="50" rx="6"/>
<text class="dg-text" x="560" y="50" text-anchor="middle" font-size="13">upstream</text>
<line class="dg-line" x1="120" y1="105" x2="240" y2="105" marker-end="url(#a-sink)"/>
<text class="dg-small" x="130" y="95" font-size="12">ads.example.com?</text>
<line class="dg-bad" x1="240" y1="140" x2="120" y2="140" marker-end="url(#a-sink)"/>
<text class="dg-small" x="128" y="165" font-size="12">0.0.0.0 and ::</text>
<line class="dg-ok" x1="390" y1="100" x2="490" y2="50" marker-end="url(#a-sink)"/>
<text class="dg-small" x="400" y="110" font-size="12">not listed: ask</text>
<text class="dg-small" x="10" y="215" font-size="12">Listed names never leave the house; the device fails to connect at once.</text>
<text class="dg-small" x="10" y="235" font-size="12">Names not on a list are forwarded and cached as usual.</text>
</svg>
```

How this router does it: no list is on until you choose one. Each list shows its keeper, its usual size and its licence. The router reads two formats (hosts lines such as `0.0.0.0 ads.example.com`, and plain one-name-per-line lists), refuses anything that is not a whole DNS name and counts what it refused, and ignores the address column of a hosts list, so a list can never send a name to a stranger's address: listed names are only ever answered with `0.0.0.0` and `::`. Some lists mean "this name and everything under it"; the router honours that, so `tracker.example` also blocks `x.tracker.example`. It also refuses to let any list cut the router off the names it needs itself (its time and update servers, its encrypted DNS servers). Every home network reads the same lists, the guest network included.

::: try
Look at the Ad block and Blocked today tiles on the dashboard (`/live`), then open `/c/blocklist` and read how many names are answered with nothing and which lists are chosen.
:::

::: quiz
? Why must a sinkhole answer both 0.0.0.0 and ::?
+ Otherwise a device could reach the tracker over IPv6
- Because 0.0.0.0 is not a valid answer
- To make the page load faster
= Devices ask for both A and AAAA records; blocking one family leaves the other open.
? A hosts list says `203.0.113.7 bank.example`. What does this router answer?
- 203.0.113.7
+ 0.0.0.0 and ::, because the address column is ignored
- It forwards the question unchanged
= Only the names are used; a list can never redirect a name to an address of its choosing.
? Why is 0.0.0.0 preferred to 127.0.0.1?
- It is shorter
+ It fails at once instead of reaching a server on the device itself
- 127.0.0.1 is IPv6 only
= Loopback points at the device; something may be listening there.
:::

## Lists and the people who keep them

Blocklists are kept by volunteers and small projects. Some focus on ads and trackers, others on phishing, malware, scams, adult content, gambling, or the servers that devices use to get around the home name server. They differ in size (from a few thousand names to over a million), in how often they change (daily for threat lists), in how aggressive they are, and in licence: some allow any use, some only personal use.

Bigger is not better. A huge, aggressive list breaks more things (a shop's tracking link that is actually the checkout, an app's login) and uses more router memory. A good start is one well-kept general list, then a threat list. Lists are fetched again only when you, or a schedule you approved, asks, and the router refuses a download that changed after you saw the plan: what runs is what you looked at.

## Allowlists and devices that skip it

Every list makes mistakes. An **allowlist** is your own list of names that must always resolve; the allow list always wins over every block list. You can also add names to block yourself.

Some devices should see everything: a work laptop whose employer's security tools need the real answers, or a device you are debugging. The router lets you list a device by its **hardware address** (MAC address, see [/learn/layers-and-links](/learn/layers-and-links)) so its name questions are passed to an outside server you name instead. That device then gets no local names such as `printer.home.arpa` while it skips the lists, and if the device uses a randomised private hardware address, it must be listed under the address it actually uses on your network.

::: quiz
? A list blocks the name your bank's app needs to log in. What is the fix?
+ Add the name to your allowlist
- Turn off IPv6
- Restart the phone
= The allowlist always wins over the block lists.
:::

## What a DNS blocklist cannot block

A sinkhole only sees names. Anything that does not ask the router for a name walks past it:

- **Same-name ads.** If a video site serves its ads from the same name as its videos, blocking the name would block the site. A sinkhole cannot tell them apart; only something inside the browser that sees whole web addresses can.
- **Hard-coded addresses.** An app or device that connects to a fixed IP address never asks a name.
- **Its own name server.** A device set to ask a public server directly (a television asking `8.8.8.8`) skips the router.
- **Encrypted DNS.** A browser or app using DoT or DoH (see [/learn/dns](/learn/dns)) sends its questions straight to its own resolver, sealed.
- **Mobile data.** A phone on its cellular connection never touches the router at all.
- **Already cached answers.** A device remembers recent answers until their TTL runs out.

## Forcing DNS through the router

Some of these gaps can be narrowed. The router can catch any plain DNS question (UDP or TCP port 53) that a home device sends to another server and quietly answer it itself, by rewriting the destination (the same mechanism as a port forward, see [/learn/port-forwarding](/learn/port-forwarding)). The device thinks `8.8.8.8` answered.

DNS over TLS uses its own port, 853 (DNS over QUIC, RFC 9250, also uses 853), so it can be refused by port and devices usually fall back to plain DNS. DNS over HTTPS cannot be caught by port: it travels on 443 like every web page. Two things help. A list of known DoH servers' names stops devices from finding their resolver, and the browser convention of a **canary domain**: one widely used browser looks up `use-application-dns.net`, and if the network's name server says it does not exist, leaves its own automatic DoH off (unless the person turned DoH on themselves). A device with a DoH server's address built in still skips the lists, and the router says so rather than pretend.

```svg
<svg class="diagram" viewBox="0 0 640 210" role="img" aria-label="Forced DNS: a question sent to an outside server on port 53 is turned around to the router; port 853 is refused; port 443 cannot be told apart">
<defs><marker id="a-force" viewBox="0 0 10 10" refX="9" refY="5" markerWidth="7" markerHeight="7" orient="auto"><path d="M0 0L10 5L0 10z" class="dg-fill"/></marker></defs>
<rect class="dg-box" x="10" y="75" width="100" height="50" rx="6"/>
<text class="dg-text" x="60" y="105" text-anchor="middle" font-size="14">TV</text>
<rect class="dg-box" x="230" y="65" width="130" height="70" rx="6"/>
<text class="dg-text" x="295" y="105" text-anchor="middle" font-size="14">router</text>
<line class="dg-ok" x1="110" y1="85" x2="230" y2="85" marker-end="url(#a-force)"/>
<text class="dg-small" x="380" y="40" font-size="12">port 53 to 8.8.8.8: answered by the router</text>
<line class="dg-bad" x1="360" y1="100" x2="460" y2="100" marker-end="url(#a-force)"/>
<text class="dg-small" x="470" y="104" font-size="12">port 853: refused</text>
<line class="dg-muted" x1="360" y1="125" x2="460" y2="160" stroke-dasharray="5 4" marker-end="url(#a-force)"/>
<text class="dg-small" x="470" y="165" font-size="12">port 443: looks like any page</text>
<text class="dg-small" x="10" y="200" font-size="12">Plain DNS can be forced; DoT can be refused; DoH can only be discouraged.</text>
</svg>
```

## Measuring what it does

A blocklist is easy to over-trust. Useful numbers: how many names are loaded, how many questions were turned away today, and which names were turned away most. A name that is turned away thousands of times a day is often a single device repeatedly retrying, worth a look. When counting is off, or the log cannot be read, the router says "not known" and why, never a zero.

::: try
Developer view: open `/api/jobs` and find the blocklist entry. Compare the questions turned away today with the Blocked today tile on `/live`.
:::

## Check yourself

::: quiz
? Which of these can a DNS sinkhole block?
+ A tracker served from its own separate name
- An ad served from the same name as the video
- An app that connects to a fixed IP address
= It only sees name lookups; it can act only when the unwanted thing has its own name.
? Why can't the router catch DNS over HTTPS by port?
- It uses port 53
+ It uses port 443, the same as ordinary web traffic
- It uses no port at all
= DoH hides inside HTTPS, so a port rule would block the whole web.
? What happens when a name is on both a block list and your allowlist?
- It is blocked
+ It resolves normally
- It resolves only over IPv6
= The allowlist always wins.
:::
