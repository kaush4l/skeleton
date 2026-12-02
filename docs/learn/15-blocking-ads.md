# Lesson 15: Blocking ads and bad sites

You will learn: how a router can stop ads and trackers on every device at home at
once, just by answering one question differently; what a blocklist is; why some
lists block whole families of names; how the allow list rescues what you need; and,
honestly, what blocking by name can never stop.

## The story

Remember the phone book from [lesson 7](07-names-and-dns.md)? Before a phone can
load anything from `ads.example.com`, it must first ask the router: "what is the
number for `ads.example.com`?"

Now imagine the router keeps a list of names it does not like: names that only ever
serve adverts, follow you from page to page, or are known to spread nasty programs.
Kind people around the world collect such names and share their lists. When a device
asks for a name on the list, the router simply answers: "nothing here". The phone
cannot load what it cannot find. The advert never appears.

The clever part: this works for every phone, tablet, laptop and television at home
at once, and nothing has to be installed on any of them. The trick happens in the
one place every device asks: the router's phone book.

Sometimes a list blocks something you need, like a shop's link or an app's login.
Then you write that name on your own **allow** list, and the allow list always wins.

## The real words

- The **blocklist** (expert: **DNS sinkhole ad blocking**): names on a list get
  "no such place", so ads and trackers don't load.
- The **sinkhole** (expert: **DNS sinkhole**, answers `0.0.0.0` and `::`): how the
  blocklist blocks. A listed name is answered with "nothing here": `0.0.0.0` for the
  old addresses (IPv4) and `::` for the new ones (IPv6). Both are needed, or a device
  would reach the tracker over IPv6.
- A **hosts list** (expert: **hosts format**) has lines like
  `0.0.0.0 ads.example.com`: each name blocks exactly that name.
- A **wildcard list** (expert: **wildcard blocklist**, OISD `domainswild2`, Hagezi
  `wildcard`) is a list whose every name blocks itself and every name under it:
  `tracker.example` blocks `x.tracker.example` too.
- The **allow list** (expert: **allowlist**) is your own list of names that are
  never blocked, whatever the lists say; it covers every name under them too.
- **Sites kept from one device** (expert: **per-device DNS-based blocking**,
  dnsmasq `nftset`) are sites whose looked-up addresses one device may not reach.
  They live on the Access rules page.
- A **licence** says what you may do with a list. The page shows each one, because
  the authors set different rules.

## A picture

```text
   tablet: "number for ads.example.com?"
      |
      v
   router's name server (dnsmasq)
      |  is the name in /etc/wick/dnsmasq/hosts.d/blocklist ?
      |
      +-- yes --> answer 0.0.0.0 and ::   ("nothing here")
      |             the tablet gives up at once; no advert
      |
      +-- no  --> ask the internet's name servers as usual
                    and pass the real number back

   allow list:  if the name (or a name above it) is allowed, it is never blocked
```

## How it really works

- The router's name server (dnsmasq, the same one as in
  [lesson 7](07-names-and-dns.md)) reads one more file in wick's shared folder,
  `/etc/wick/dnsmasq/hosts.d/blocklist`, and answers each name in it with `0.0.0.0`
  and `::`. `0.0.0.0` rather than `127.0.0.1` fails at once and reaches no web server
  on the device itself.
- Eight lists are offered, and **none is on until you choose one**. Three are for ads:
  StevenBlack unified hosts (ads and malware; hosts format; MIT for the repository,
  but it merges lists with their own terms, some for non-commercial use only), OISD
  small and Hagezi Light (both wildcard lists, GPL-3.0). The other five block
  phishing, scams and fake shops, adult sites, gambling, and encrypted name servers
  (a way around the blocklist).
- **Reading strictly.** Every name must be a whole DNS name with at least two labels.
  Anything else (`localhost`, `*.example.com`, a web address, adblock rules) is
  refused and counted, never guessed at. The address in a hosts line is ignored: a
  list could map `bank.example` to a stranger's address, but wick only ever answers
  `0.0.0.0` and `::`.
- **Wildcard names** cannot go in a hosts file, so they go in a dnsmasq drop-in as
  `local=/<name>/` lines. dnsmasq reads drop-ins only when it starts, so a change to
  the wildcard names **restarts the home network** (high impact: every device drops
  for a few seconds).
- **The router's own needs always win**, like the allow list: its time servers,
  Ubuntu's update servers, the connectivity check, Tailscale, the list sources, and
  the DNS over TLS servers. A list can never cut the router off them.
- **Fresh lists.** A list is fetched only when you (or a schedule you approved) ask.
  The download uses HTTPS only, at most 4096 KiB and 15 seconds by default; a failed
  download is skipped and the other lists are used.
- About **150,000 names** fit by default ("Most blocked names"); every list fits
  on its own, two big ones together usually do not.

## Try it in the lab

1. Open **Blocklist** (<http://127.0.0.1:8199/c/blocklist>). **Blocking now** says
   "off: no list is in use". The **Lists** table shows the eight lists, each "not
   chosen" and "not fetched", with its usual size and its licence.
   <!-- lab: blocklist -->
2. Turn on **Use StevenBlack unified hosts** and press **Check and show the plan**.
   One plan does it all. Step 1, low impact: "Block the names on StevenBlack unified
   hosts (ads and malware), about 80616 names before joining: download the lists, join
   them without repeats into the hosts file the home network's dnsmasq reads, and
   dnsmasq takes them up by itself, nobody drops". You will notice: "The router
   downloads the list from raw.githubusercontent.com; each site learns the router's
   internet address." Under **Advanced** is the one `curl` with `--proto =https`,
   `--max-filesize 4194304` and `--max-time 15`: HTTPS only, at most 4 MiB, at most
   15 seconds. A download that fails is skipped and the others are used; the
   downloads are a cache, so undo leaves them. The later steps write the recipe and
   run `wickd blocklist-build exact`; their undo puts the old hosts file back.
   <!-- lab: blocklist | list_stevenblack=on -->
3. Go back, clear the list, and in **Names to block** (under **Advanced details**)
   type `ads.example.com`. Check
   the plan. Step 1 (once only) turns on wick's dnsmasq folders and restarts the home
   network: "Every device drops for a few seconds". Step 2, low impact: "Answer 1
   blocked names with nothing (0.0.0.0 and ::)": it writes a small recipe and runs
   `wickd blocklist-build exact`, which writes the lines `0.0.0.0 ads.example.com`
   and `:: ads.example.com`.
   <!-- lab: blocklist | block=ads.example.com -->
4. Now try to block `ntp.ubuntu.com`. Refused: "The router itself needs
   ntp.ubuntu.com (its time, updates, lists or admin path); it cannot be blocked."
   <!-- lab: blocklist | block=ntp.ubuntu.com -->
5. Try to block `com`. Refused: it is "a whole top-level domain or a single name".
   <!-- lab: blocklist | block=com -->
6. Open **Access rules**. In **Sites kept from one device** type
   `homework 02:00:00:00:00:0d video.example` and check. The plan adds rules like
   `ether saddr 02:00:00:00:00:0d ip daddr @site_homework_v4 reject`, and tells the
   name server, with
   `nftset=/video.example/4#inet#wick_access#site_homework_v4,6#inet#wick_access#site_homework_v6`,
   to put every address it finds for `video.example` into that set. Only the phone
   with that hardware address is kept away; everyone else still reaches the site.
   <!-- lab: access-rules | sites=homework 02:00:00:00:00:0d video.example -->

## Look at the code

The router's own needs, in
[`packages/router/src/jobs/blocklist/mod.rs`](../../packages/router/src/jobs/blocklist/mod.rs):

```rust
pub const ROUTER_NEEDS: &[&str] = &[
    "ntp.ubuntu.com",
    "archive.ubuntu.com",
    "security.ubuntu.com",
    "ports.ubuntu.com",
    "changelogs.ubuntu.com",
    "connectivity-check.ubuntu.com",
    "api.snapcraft.io",
    "tailscale.com",
    "tailscale.io",
];
```

A `const` is a value that never changes while the program runs. `&[...]` is a fixed
list. These are the names a blocklist may never take away: the clock's time server,
Ubuntu's shops for updates, the internet check and the tunnel.

How each line of a downloaded list is read, in `read_list` in the same file:

```rust
        let mut words = line.split_whitespace();
        let (Some(first), second) = (words.next(), words.next()) else { continue };
        let address = second.is_some() && first.parse::<std::net::IpAddr>().is_ok();
        if second.is_some() && !address {
            refused += 1;
            continue;
        }
```

- The line is cut into words, and the first two are taken (`first`, `second`).
  `Some(first)` means "there is a first word"; an empty line has none and is
  skipped (`else { continue }`).
- If there are two words and the first is an address (`0.0.0.0 ads.example.com`),
  it is a hosts line: the address is thrown away and only the names after it are
  kept.
- If there is only one word, it is a plain name.
- Two words whose first is not an address is any other shape: it is counted as
  refused (`refused += 1`) and skipped (`continue`), never guessed at.

And how the file dnsmasq reads is written, in
[`packages/router/src/jobs/blocklist/build.rs`](../../packages/router/src/jobs/blocklist/build.rs)
(a small program of its own, `wickd blocklist-build`, so the big lists never sit in
wickd's memory):

```rust
pub const HOSTS_FILES: [(&str, &str); 2] = [(HOSTS_FILE, "0.0.0.0"), (HOSTS6_FILE, "::")];
        if index % NAMES_PER_LINE == 0 {
            text.push_str(address);
```

Every name is written twice, in two files: once after `0.0.0.0`, once after `::`, a
few names to a line. That is the sinkhole in three lines. Before that, every chosen
list's names go into one joined set (`Joined`), so a name on two lists is written
once, and a name a wildcard list already covers with its parent is left out.

## What it cannot stop

The page says it plainly, and so do we:

- **Devices that use their own encrypted name lookups** (DNS over HTTPS in a
  browser, or a VPN app) never ask the router, so the router never gets to say
  "nothing here".
- **Apps that connect to fixed addresses** do not ask for a name at all. Blocking
  whole addresses is the gatekeeper's work: its **address lists** and **lists to
  turn away** ([lesson 10](10-the-firewall.md)).
- **Ads served from the same name as the page itself** cannot be told apart from the
  page by name.
- **Sites kept from one device** are caught only once that device looks the site up
  through the router; an address it learned before still works until it asks again,
  and an address a big hosting company shares between many sites blocks all of them
  for that device.
- The blocklist keeps **no record** of who looked up what.

## Quiz

1. Why does blocking at the router work for every device at home at once?
2. Why does the router answer with both `0.0.0.0` and `::`?
3. A wildcard list contains `tracker.example`. Is `cdn.tracker.example` blocked? And
   with a hosts list?
4. A list blocks your school's login page. What do you do?
5. Name two things a DNS blocklist cannot stop.

## For grown-ups

- DNS itself: RFC 1034 and RFC 1035; the unspecified addresses: RFC 1122,
  section 3.2.1.3 (`0.0.0.0`), RFC 4291, section 2.5.2 (`::`).
- dnsmasq(8): `--hostsdir` (the hosts folder, re-read by itself), `--local`
  (`local=/name/`, answered from local data only), `--nftset`.
- The lists: StevenBlack/hosts, OISD and Hagezi dns-blocklists (their own pages give
  formats and licences).
- curl(1): `--disable`, `--proto`, `--max-filesize`, `--max-time`.
- Why `0.0.0.0` rather than `127.0.0.1`: StevenBlack's README.
- The chapter: `docs/manual/blocklist.md`; the per-device sites:
  `docs/manual/access-rules.md`; research: `docs/research/networking-sources.md`,
  section 7.

## Answers

1. Every device asks the router's name server for names before it can load anything;
   the router answers "nothing here" for listed names, so no device needs anything
   installed.
2. Devices may use either the old (IPv4) or the new (IPv6) addresses; answering only
   one would let a device reach the tracker over the other.
3. With a wildcard list, yes: a name blocks itself and every name under it. With a
   hosts list, no: a hosts line blocks exactly that name.
4. Write its name on **Names to allow**. The allow list always wins, for that name
   and every name under it.
5. Any two of: devices using their own encrypted DNS (DNS over HTTPS or a VPN); apps
   that connect to fixed addresses; ads served from the same name as the page.
