# TLS and the admin page: security by default

Whoever controls the router's settings controls the whole home network: the Wi-Fi password, which doors are open, where traffic goes. This chapter is about protecting that control. It explains what TLS gives a web page, how certificates create trust, why a home router's certificate is a special case, and how passwords, sessions, updates and backups fit together. It also explains a design choice of this router: encryption is on in every build and is never sold or offered as an extra.

## What TLS gives you

When you open a page, your browser and the server exchange messages across many machines you do not control: the Wi-Fi, the router, the provider's equipment. **TLS** (Transport Layer Security; version 1.3 is RFC 8446) wraps that conversation so that three promises hold:

- **Confidentiality.** A listener sees only scrambled bytes, not your password or the page.
- **Integrity.** Any change to a message in flight is detected, and the connection is dropped.
- **Server authentication.** The browser checks that it is talking to the server it meant to reach, not an impostor in the middle.

A web page over TLS is **HTTPS**, and the browser shows a padlock. TLS does not hide everything: a listener still sees which address you talk to, roughly when, and how many bytes flow. It protects the content, not the fact of the conversation.

### The TLS 1.3 handshake

TLS 1.3 needs one round trip before data flows. The browser's first message (**ClientHello**) already carries its half of an elliptic-curve Diffie-Hellman exchange (the **key share**). The server answers with its own key share in the **ServerHello**; from the two halves both sides compute the same secret, which no listener can. Everything after that is encrypted: the server sends its **certificate**, a **CertificateVerify** signature proving it holds the certificate's private key, and a **Finished** check over the whole conversation. The browser checks all three, sends its own Finished, and the page request follows. Because each connection uses fresh Diffie-Hellman values, stealing the server's key later does not unlock recordings of old sessions (**forward secrecy**). TLS 1.3 also removed old, weak options: no RSA key transport, no RC4, no CBC-mode ciphers; only authenticated encryption such as AES-GCM and ChaCha20-Poly1305.

```svg
<svg class="diagram" viewBox="0 0 640 280" role="img" aria-label="TLS 1.3 handshake: one round trip, key shares in the first two messages, then the certificate and Finished messages travel encrypted">
<defs><marker id="a-tls" viewBox="0 0 10 10" refX="9" refY="5" markerWidth="7" markerHeight="7" orient="auto"><path d="M0 0L10 5L0 10z" class="dg-fill"/></marker></defs>
<rect class="dg-box" x="30" y="15" width="130" height="36" rx="6"/>
<text class="dg-text" x="95" y="38" text-anchor="middle" font-size="14">Browser</text>
<rect class="dg-box" x="480" y="15" width="130" height="36" rx="6"/>
<text class="dg-text" x="545" y="38" text-anchor="middle" font-size="14">Router</text>
<line class="dg-muted" x1="95" y1="51" x2="95" y2="265" stroke-width="1"/>
<line class="dg-muted" x1="545" y1="51" x2="545" y2="265" stroke-width="1"/>
<line class="dg-accent" x1="95" y1="80" x2="543" y2="80" stroke-width="2" marker-end="url(#a-tls)"/>
<text class="dg-small" x="320" y="74" text-anchor="middle" font-size="12">ClientHello + key share</text>
<line class="dg-accent" x1="545" y1="120" x2="97" y2="120" stroke-width="2" marker-end="url(#a-tls)"/>
<text class="dg-small" x="320" y="114" text-anchor="middle" font-size="12">ServerHello + key share</text>
<line class="dg-ok" x1="545" y1="160" x2="97" y2="160" stroke-width="2" marker-end="url(#a-tls)"/>
<text class="dg-small" x="320" y="154" text-anchor="middle" font-size="12">encrypted: Certificate, CertificateVerify, Finished</text>
<line class="dg-ok" x1="95" y1="200" x2="543" y2="200" stroke-width="2" marker-end="url(#a-tls)"/>
<text class="dg-small" x="320" y="194" text-anchor="middle" font-size="12">encrypted: Finished, then the page request</text>
<line class="dg-ok" x1="545" y1="240" x2="97" y2="240" stroke-width="2" marker-end="url(#a-tls)"/>
<text class="dg-small" x="320" y="234" text-anchor="middle" font-size="12">encrypted: the page</text>
<text class="dg-small" x="20" y="140" font-size="12">1 round trip</text>
</svg>
```

::: quiz
? Which of these does TLS not hide from a listener on the Wi-Fi?
- The password you type into the page
+ Which server address you are talking to
- The text of the page
= TLS encrypts content; addresses and traffic volume stay visible.
? In TLS 1.3, when does the server's certificate travel?
- Before any key exchange, in the clear
+ After the key shares, already encrypted
- Only when the browser asks twice
= The key shares in the first two messages create a secret, and the certificate is sent under it.
:::

## Certificates and the home-router problem

A **certificate** binds a name (such as a website's domain) to a public key, and is signed by a **certificate authority** (CA). Your device ships with a list of trusted CAs; if a chain of signatures leads from the site's certificate to one of them, and the name matches, and the dates are valid, the browser trusts it. Public CAs only sign names they can verify on the public internet.

A home router has no public name. It answers at a private address such as 192.168.1.1, which thousands of other homes also use, so no public CA will vouch for it. There are three honest choices:

1. **No encryption.** Your admin password crosses the Wi-Fi in the clear. Anyone who joined the network, a guest or a compromised gadget, can read it.
2. **A self-signed certificate** made by the router for itself. The browser warns the first time, because nobody vouched for it. You check its **fingerprint** (a SHA-256 hash of the certificate) once against the one the router shows you by another route, and from then on the browser remembers it. This is **trust on first use**: the first visit is the moment of risk, every later visit is protected.
3. **Your own certificate**, if you have a name and a CA that will sign it.

This router does option 2 unless you give it option 3. At first start it makes a P-256 key from the system's random source and a certificate for its own addresses and names, valid for ten years and usable only for a web server: it cannot sign other certificates, so a copied key cannot be used to impersonate other sites. It records the fingerprint in its journal so you can compare. It speaks only TLS 1.3 and 1.2, and every answer tells the browser to use only HTTPS for this router for a year (**HSTS**, HTTP Strict Transport Security).

### Why encryption is never an add-on

Many router products treat HTTPS as an option, off by default, or reserve it for a paid tier. This router does not, in any build, for any customer. The reasoning is simple: the admin page is the most valuable target on the network, and an option that is off by default is off almost everywhere. A browser warning once is a smaller cost than a password readable by every device in the house. By default, whenever the admin pages answer on anything other than the router's own loopback address (which never leaves the machine), they answer only over HTTPS.

::: quiz
? Why can a home router not get a certificate from a public CA for 192.168.1.1?
+ Private addresses are shared by many homes, so no CA can verify who owns one
- Certificates only work on port 80
- TLS does not support numeric addresses
= Public CAs sign only names they can verify on the public internet.
? What does trust on first use require you to do once?
- Install a new browser
+ Compare the certificate fingerprint with one obtained another way
- Turn off the browser warning permanently
= After that first check, the browser remembers the certificate and later visits are protected.
:::

## Passwords, sessions and where the door is

::: concept admin-access

Encryption protects the hallway; the lock is the password and the door's position.

- **The password** is at least 15 characters (the length NIST SP 800-63B asks for a single-factor secret), with no forced mix of symbols but no common passwords. The router never stores it, only an **Argon2id hash**: a slow, memory-hungry one-way scramble, so a stolen settings file cannot be turned back into the password quickly. Changing it requires the current one and ends every other login.
- **A session** is a random 256-bit identifier in a cookie the page's scripts cannot read (`HttpOnly`), that other sites cannot make the browser send (`SameSite=Strict`), and that travels only over HTTPS (`Secure`). A session is valid only from where it was made: the same IPv4 address or the same IPv6 /64 network. From anywhere else it is refused and you log in again.
- **The door is inside.** The admin pages answer on the home network, on the router itself and through your private tunnel. They never answer from the uplink (WAN) side; the gatekeeper (firewall) closes those doors first, and the page itself refuses them second.
- **Re-authentication.** Before a high-impact change, the router asks for the password again unless you logged in recently, in case someone else is at your unlocked computer. Making a helper token or changing the password always asks.
- **Helpers get tokens**, each named and limited to looking, suggesting, or small changes; a big change always waits for you.
- **Wrong passwords** are written to the journal and rate-limited, so guessing online is slow and visible.

::: try
Open [/c/admin-access](/c/admin-access) and read where the admin pages may answer, and how many sessions are open right now. Then, in your browser, click the padlock and look at the certificate's fingerprint.
:::

::: quiz
? Why does the router store an Argon2id hash instead of the password?
- So it can show the password back if you forget it
+ So a stolen settings file does not reveal the password quickly
- Because hashes are shorter
= A slow one-way hash makes each guess against the file expensive and never gives the password back.
? A session cookie was made on the home network. Someone copies it to a laptop on a different network. What happens?
+ It is refused, because a session is valid only from where it was made
- It works for 90 seconds
- It works if the laptop uses HTTPS
= Sessions are tied to the address (or IPv6 /64) they were made from.
? From which side do the admin pages never answer?
- The home network
+ The uplink (internet) side
- The router itself
= Two locks keep the uplink side out: the firewall and the page's own check.
:::

## Updates are security too

::: concept software

The router is a small computer running many programs, and people keep finding mistakes in them. Some mistakes let a stranger in. An **update** replaces a program with a fixed version. Updates come from the router's operating system's package source, and every package list carries a **digital signature**: the router knows the source's public key, so a forged list from an impostor is thrown away, and every package must match the checksum in the signed list.

The router can install security fixes by itself every night, and its Software and updates page shows which programs have newer versions waiting and which of those close a security hole. Everything else waits for you: you see the plan, then apply it.

One thing is different here from every other page. An update cannot be undone by the router: once a program is replaced, the old version is gone. So this page never acts by itself, and it tells you before you apply that there is no going back. The usual safety net of this router (apply, then keep, or be undone by itself) cannot cover a replaced program.

::: try
Open [/c/software](/c/software) and read how many updates are waiting and whether nightly security fixes are on.
:::

::: quiz
? How does the router tell a real package list from a forged one?
+ It checks the list's digital signature against a key it already trusts
- It downloads the list twice and compares
- It asks the user to look at it
= A signature can only be made with the source's private key.
? Why does the updates page never act by itself?
- Updates are always optional
+ A replaced program cannot be put back by the router, so the usual undo cannot protect you
- Updates need the internet to be off
= Every other change can be undone if not kept; an update cannot.
:::

## Backups: sealed or without secrets

::: concept backup

A **backup** is a copy of every choice you made: one JSON document holding each job's settings. Some of those choices are secrets, like the Wi-Fi passphrase. A copy that leaves the router, downloaded to a laptop or emailed to yourself, must not spill them. There are two honest ways:

- **Sealed.** The whole copy is encrypted with a passphrase only you know: a key is derived from it with a salted, iterated function (so guessing is slow), and the copy is encrypted with AES-256 in a packet that also detects tampering. Everything is inside; nobody can read it without the passphrase.
- **Plain, without secrets.** The secrets are taken out and the copy records where each one was removed. When such a copy comes back, the router keeps the secrets it has at that moment.

The admin settings themselves (the password hash, the helper tokens, where the pages answer) are never in a backup, so restoring a copy can never give anyone more power than you gave.

Restoring never changes anything by itself. The page opens the copy and shows, job by job, what would change. The restored settings wait in a holding area; you send each job's settings to that job, see its plan, apply it, and keep it, as with every other change.

::: try
Open [/c/backup](/c/backup) and read how many copies the router holds, and whether each is sealed or plain.
:::

::: quiz
? A plain backup is restored on a router that already has a Wi-Fi passphrase. What happens to the passphrase?
+ The router keeps the passphrase it already has
- It is set to empty
- It is copied from the backup
= Plain copies carry no secrets; the current ones stay.
? Why are the admin password hash and helper tokens never in a backup?
- They are too large
+ A restore must never be able to give anyone more power than the owner gave
- They change every day
= Keeping admin settings out of backups means a tampered or old copy cannot grant access.
:::

## Check yourself

::: quiz
? Which three promises does TLS make?
+ Confidentiality, integrity and server authentication
- Speed, compression and caching
- Anonymity, integrity and availability
= TLS hides content, detects tampering, and proves the server's identity.
? What does HSTS tell the browser?
- To trust any certificate from this router
+ To use only HTTPS for this router for a set time
- To store the admin password
= Strict-Transport-Security makes the browser refuse plain HTTP to that name.
? Which change on this router cannot be undone by the router itself?
- A new Wi-Fi channel
- A restored backup's settings
+ An installed software update
= Every settings change can be undone; a replaced program cannot.
:::
