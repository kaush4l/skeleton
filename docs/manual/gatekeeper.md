# Gatekeeper

Think of the router as a house with many doors. Some doors face the street
(the internet), some face the family's rooms (the home network), and one is
a secret tunnel to a friend's house far away.

All day, strangers walk down the street and knock on every door, just to see
whether one opens. The gatekeeper stands at the doors. It remembers every
conversation someone inside started ("I asked that website for a picture"),
so when the website answers, the answer is let in. A stranger who knocks
without being asked is turned away. Family members may come and go, and may
talk to the house itself, for example to this page.

The gatekeeper puts every door into a group called a **zone**: home, uplink
(the street), tunnel, guest, and containers (small boxes of programs, like
Docker's). Each zone has its own rules. A door that is in no zone is kept
shut, so a new door nobody thought about can never be a way in.

Some doors are special: the **admin doors**, where the owner changes the
router (SSH, and this page). They open only to the family's rooms, to the
owner's own tunnel (Tailscale) and to the house itself; never to the
street, a guest room, a container, or a tunnel the owner did not choose. On
the board they do open to the street today, because the SSH server answers
on every address, the hotel's side included. Turning the gatekeeper on
closes that.

On a new router the gatekeeper starts **off**, because nothing of wick's
runs yet and wick changes nothing until you do: the page says in red that
wick has no firewall of its own yet. Turn it on first. Its starting settings
are safe: nothing new comes in from the street, the admin doors answer only
home, Tailscale and the router itself, and the lock-out check refuses a plan
that would shut you out. Once the router may change things (apply mode),
every other big change waits until the gatekeeper runs, and every page says
so at the top.

## How it really works

The gatekeeper is a stateful firewall built on Linux netfilter, written as
one nftables table in the `inet` family, so IPv4 and IPv6 always get the same
rules (`docs/standard.md` A-05).

- **Connection tracking.** The kernel remembers every flow. A packet is
  `new` (the first of a flow), `established` (part of one already allowed),
  `related` (an error message or helper flow belonging to one), or `invalid`
  (belongs to nothing). Replies pass because their flow is `established`;
  `invalid` packets are dropped first.
- **Hooks.** The `input` chain judges packets for the router itself; the
  `forward` chain judges packets passing through it. Both have the policy
  `drop`: whatever no rule accepts is dropped, including everything from a
  connection in no zone (B-10).
- **Zones and policies** follow OpenWrt's firewall4 defaults (B-01): home
  input accept and forward to the uplink; uplink input reject, forward drop;
  nothing new from the uplink passes through.
- **Admin doors.** The first rule after replies drops the admin doors (SSH,
  and every door sshd and wickd listen on) from every connection except
  loopback, the home connections and the tunnels chosen for them:
  `tcp dport { 22, 8088 } iifname != { "lo", "br-wick", "tailscale0" } drop`.
  It matches the connection a knock arrives on, not the address it is for:
  Linux answers a packet for any of its addresses on any connection (the
  weak host model), so a neighbour on the hotel network who sends a knock
  for `10.77.0.1` to the router's hotel address would otherwise reach a page
  that listens on the home address (A-01).
- **Uplinks follow the roads.** The uplink zone in the table is your list
  plus every connection a road to the internet leaves through when the plan
  is made, in any routing table: a second uplink waiting with a higher cost,
  or one with a table of its own, is guarded and shared like the first, so
  failover is not dropped (O-02). The page says which it added. Plan again
  when an uplink appears later.
- **What the uplink may still bring in**: the router's own DHCP replies (UDP
  67 to 68, RFC 2131 §4.1) and DHCPv6 replies (UDP 547 to 546 from a
  link-local address, RFC 9915 §7.2); ICMP errors (destination unreachable, time exceeded,
  parameter problem: path MTU discovery needs "fragmentation needed"); the
  ICMPv6 messages RFC 4890 §4.4.1 says must not be dropped (destination unreachable,
  packet too big, time exceeded, parameter problem); neighbour discovery
  (router and neighbour solicitations and advertisements, only with hop limit
  255, as RFC 4861 §6.1 and §7.1 require, so they come from the link itself); multicast
  listener discovery from link-local addresses; pings if you want them; the
  tunnel's UDP door (Tailscale listens on 41641 by default); the UDP door of
  every WireGuard tunnel NetworkManager runs whose connection is in the
  tunnel zone (its profile's `wireguard.listen-port`, read with `nmcli`);
  and doors you opened. Errors
  and pings are rate-limited. Everything else from the uplink, IPv4 and IPv6
  alike, is turned away: one `inet` table, so the two families cannot
  drift apart, and nothing new is forwarded from the uplink (RFC 6092).
- **Spoofing guards.** `ct state invalid drop`; a SYN-flood limit on new TCP
  connections from the uplink (firewall4's 25 per second, burst 50),
  counted for each sender on its own in a dynamic set per family
  (`update @syn_senders_v4 { ip saddr limit rate over 25/second burst 50
  packets } drop`), so one sender past the limit is slowed and nobody
  else; firewall4 counts every sender together. An IPv6 sender is its
  whole /64 (`ip6 saddr and ffff:ffff:ffff:ffff::`): a host may send from
  any address of its /64 (an interface identifier is 64 bits, RFC 4291
  section 2.5.1; temporary addresses, RFC 8981), so keyed on the address
  each new one would get a fresh count (networking NET-27). A flood from many senders
  meets the kernel's SYN cookies (below; RFC 4987, section 3.6). Each home
  device may hold at most 256 TCP connections to the router itself at once
  (`ct count`, counted per device in a dynamic set); more are reset.
  New knocks from the uplink whose source cannot be on the internet (the
  RFC 6890 ranges: private, shared, loopback, link-local, multicast,
  reserved; for IPv6 loopback, IPv4-mapped, unique local, multicast and the
  home's own prefix) are dropped, except from the uplink's own network (a
  hotel's router has a private address) and except ICMP (a router on the
  way with a private address may say "too big"); replies are not touched,
  so a hotel's private name server still answers (RFC 6092 §3.1 REC-3, REC-6;
  B-09). Home devices may send to the internet only from the home
  network's own addresses (BCP 38, RFC 6092 REC-5), or from a network
  behind a home device that a road you added on the Road map names (a lab
  router, a second router in router mode: `ip route` with `proto static`
  in the main table, out through a home connection, no wider than a /8 or
  an IPv6 /16). Such a network is inside only because you said so: a road
  DHCP, the kernel or a VPN made never counts, and any other source is
  still dropped (networking NET-24). With no IPv6 prefix of its own from
  the uplink and no such road, no IPv6 from home leaves at all. A network
  behind a home device also counts as inside for the road marks, and the
  uplink turns its IPv6 away like the home's own prefix. Unique local
  IPv6 (`fc00::/7`) never crosses the uplink, in or out (REC-7). A
  `prerouting` chain drops a packet from a home or guest connection whose
  source address that connection does not route back to
  (`fib saddr . iif oif missing drop`, strict, IPv4 and IPv6 alike; the
  kernel's `rp_filter` covers IPv4 only and is loose on the board).
- **Kernel switches.** While the gatekeeper is on, its plan also keeps the
  kernel's safety switches (I-06): ICMP redirects neither accepted nor sent,
  source routing off, impossible addresses noted (`log_martians`, the kernel
  rate-limits it), SYN cookies on, reverse-path filtering loose (2) because a
  second uplink or a road rule can bring a reply in on another connection.
  They are set with `sysctl -w` (only the ones that differ, each undone to
  the value read) and kept in `/etc/sysctl.d/90-wick-gatekeeper.conf` for
  every boot. If `sysctl -n` cannot read them, they are left alone and the
  page says so. Turning the gatekeeper off leaves them as they are: they
  only stop tricks. Whether NetworkManager turning forwarding on resets
  some of them (Linux resets some per-connection values when forwarding
  changes) is to be verified on the board.
- **Door forwarding.** Forwarded doors are DNAT rules in another table
  (`wick_doors`). The gatekeeper accepts `ct status dnat` in forward only
  from the uplink to home, guest and your own zones
  (`iifname <uplink> oifname <those> ct status dnat accept`), so those
  knocks pass, while another program's address rewriting (ports Docker
  publishes, a tunnel's) does not open a way in from the uplink or between
  zones (round-3 judging WB3-09). Nothing else new from the uplink passes,
  except IPv6 pings to home devices when pings are answered (rate-limited;
  RFC 4890 §4.3.1 says transit echo requests must not be dropped) and IPsec
  to home devices' IPv6 addresses unless you turn it off (below).
- **REC-3 in full.** Besides loopback, IPv4-mapped, unique local and
  multicast addresses, IPv6 sources from the uplink in `::/96`,
  `2001:db8::/32` (documentation), `2001:10::/28` (ORCHID) and `fec0::/10`
  (site-local) are dropped too (round-3 judging NW3-13).
- **Other tables.** Every base chain on a hook runs. An `accept` in one table
  does not stop a `drop` in another: a packet must get past all of them.
  NetworkManager's shared mode, Docker and Tailscale keep tables of their own
  on the board; the gatekeeper reads and shows them, and never changes them.

### The owner's lists

The zones say who may go where in big strokes. Six lists say the small
things, each line read into a checked value (a name, a zone, an address, a
door), so no typed word can become a rule of its own:

- **Other zones.** More networks, by connection name (a VLAN's bridge, a
  second guest network), each behaving like home (the router's services but
  never the admin doors, the internet, the tunnel) or like guests (an
  address and names, then the internet only). They get the same source
  check as home and guests (`fib saddr . iif oif missing drop`).
- **Rules for traffic passing through.** `from to protocol doors decision`,
  read in order in `forward`, after the spoofing guards and before the zones: the
  first that fits decides. A rule may turn traffic from the uplink away but
  never let it in: doors in are Door forwarding's (IPv4 doors, and IPv6
  pinholes that pass by their connection mark `ct mark & 0x08000000`).
  Traffic between two devices on one bridge never reaches `forward`.
- **Roads by port or protocol.** A chain `marks` at `prerouting`, priority
  `mangle` (-150, before the routing decision), sets a road mark 1 to 7 in
  the bits `0x07000000` (`meta mark set meta mark & 0xf8ffffff | 0x02000000`
  for road 2), leaving every other bit (Tailscale's `0x00ff0000`) alone.
  Traffic for the router's own networks is never marked; with Tailscale
  inside, that is the whole tailnet (`100.64.0.0/10`,
  `fd7a:115c:a1e0::/48`), not only the router's own address in it (round-3
  judging NW3-18). On the Road rules
  page, `mark road 2` picks the road map (architecture O17). `only wg0` adds
  a kill switch in `forward`, before replies:
  `meta mark & 0x07000000 == 0x02000000 oifname != "wg0" drop`.
- **Address lists**, typed or downloaded, become interval sets
  (`list_<name>_v4`, `list_<name>_v6`, `flags interval; auto-merge`).
  **Lists to turn away** are dropped through the uplink both ways, before
  replies, so a conversation already open stops too.
- **Logging.** With "Log what is turned away" on, a rule
  `limit rate 10/minute log prefix "wick-drop in: "` comes before the
  uplink's last word in `input`, one with `wick-drop through: ` at the end
  of `forward`, and one with the rule's name before each rule that drops or
  rejects. The kernel writes the lines; journald keeps them; the page reads
  `journalctl -k -o json` and shows the newest.

### Known address lists

Well-known lists of networks no home should talk to, one switch each. A list
that is on becomes a downloaded address list under its own name (its id),
fetched by the same pipeline as yours (HTTPS only, `curl --proto =https`,
the size and time caps, a staging file nothing reads, every line checked,
the last good copy kept), and turned away through the uplink both ways, for
devices and for the router itself. Your own lists cannot take its name.
Its keeper's limit on how often it may be fetched is kept: a download asked
for sooner is refused, and the page says how long ago the last one was.

| List | Kept by | Address | Format | Usual size (2026-12-01) | Terms |
|---|---|---|---|---|---|
| Spamhaus DROP (IPv4) | The Spamhaus Project | `https://www.spamhaus.org/drop/drop.txt` | one IPv4 network per line, `; SBL...` after it, `;` comment lines | 1,756 networks, 46 KiB | free for everyone, any size or kind of user, with credit to The Spamhaus Project; keep its copyright line with the data; at most one download a day, never two within an hour (its DROP page and FAQ) |
| Spamhaus DROPv6 (IPv6) | The Spamhaus Project | `https://www.spamhaus.org/drop/dropv6.txt` | the same, IPv6 | 90 networks, 3 KiB | the same |

DROP is "Don't Route Or Peer": networks stolen from their owners or handed
to criminals. Nothing a home does should reach them. The download keeps
Spamhaus's copyright line (it is a comment, read and kept in the file).

Looked at and left out (2026-12-01): FireHOL level 1 (it holds the private
ranges a home itself uses, 10.0.0.0/8 among them, so the check that keeps
the router's own networks off any turned-away list refuses it); abuse.ch's
Feodo Tracker and URLhaus (downloads now need a personal key, and Feodo's
list was empty that day, which this reader refuses as "holds no address");
DShield's block list (start, end and mask columns, not one network per line;
non-commercial terms); Emerging Threats' compromised list (no licence stated
for the list itself). Any of them can still be named as your own downloaded
list, at your own judgement of its terms.

### Hardening presets

Well-known safety rules, kept as data in `jobs/gatekeeper/presets.rs` (name,
why, what might break, risk, references, rules), turned on one by one. None
is on until you turn it on. Each rule counts what it turns away (`counter`),
and the page and the metrics show the count since the table last loaded.

| Preset | What it does | Why | What might break | Risk | References |
|---|---|---|---|---|---|
| Windows file sharing stays at home | refuses TCP 139, 445 and UDP 137, 138 from home devices to the internet | SMB to the internet hands a login fingerprint (NTLM hash) to whoever answers; WannaCry spread over 445 | a file share across the internet without the tunnel | low | CISA TA17-132A; Microsoft Learn, "Secure SMB traffic in Windows Server"; RFC 1001, RFC 1002 |
| No telnet logins to the internet | refuses TCP 23 and 2323 out | passwords in plain text; Mirai spread over them | managing old equipment over telnet | low | RFC 854; US-CERT TA16-288A; CIS Controls v8 4.8 |
| Devices do not send mail straight out (door 25) | refuses TCP 25 out | mail programs submit on 587 or 465; door 25 from a home is a spam robot | a home mail server, an old mail program set to 25 (one device can be let through by a rule) | medium | RFC 6409; RFC 8314; M3AAWG, "Managing Port 25 for Residential or Dynamic IP Space" |
| Nobody on the internet answers the devices' "who is there?" | drops UDP 1900, 5350, 5351, 5353, 5355 and TCP 2869 from the uplink, in `input` and `forward`, before any door | SSDP amplification; CallStranger (CVE-2020-12695) | nothing at home; a door you open on these stays shut (the check says so) | low | US-CERT TA14-017A; CERT/CC VU#339275; RFC 6886, 6887, 6762, 4795; UPnP Device Architecture |
| Devices ask only the router for names | refuses TCP and UDP 53 and 853 from home devices to the internet, except a question first asked of the router (`ct original ip daddr != <router>`) | the blocklist and name lookup then apply to every device | without forced DNS, a device with a fixed name server finds no names; DoH on 443 is not stopped | high | RFC 7858, RFC 9250; CIS Controls v8 9.2 |
| No IPv6 tunnels around the gate | refuses IP protocol 41 (6to4, 6in4) and UDP 3544 (Teredo) out | what comes back through such a tunnel reaches the device past the IPv6 rules | a tunnel broker; Teredo party chat on older Xbox consoles | medium | RFC 7123; RFC 4380; RFC 3056 |

Where their rules go, so the zones and the lock-out check stay in charge:

- **Out** rules (home devices to the internet: home, guest and your own
  zones' connections, out through the uplink) sit in `forward` after
  replies, the spoofing guards and your own rules for traffic passing through (so a
  rule of yours can let one device through:
  `mail 10.77.0.9 uplink tcp 25 accept`), and before door forwarding and the
  zones. They answer `reject with icmpx admin-prohibited`, so a program fails
  at once.
- **In** rules (from the internet) sit in `input` after the admin doors,
  replies and the spoofing guards and before any door you opened, and in `forward`
  before door forwarding. They drop without a word.
- The admin doors' rule comes before every preset, and no preset names an
  admin door or the tunnel's door: the tests check both, and that with every
  preset on the board's own sessions (the phone on `br-wick`, SSH over
  Tailscale) are still let in. The lock-out check knows which doors an In
  preset closes.

Always on, not a preset: addresses that cannot come from the internet
(bogons and reserved ranges, RFC 6890, RFC 6092 REC-3) are turned away on
the uplink, and home devices may send only from their own addresses (BCP
38). Turning those off would only weaken the router, so they are guards,
not switches.

Every base chain of this table, as the tests check it:

| chain | hook | priority | policy |
|---|---|---|---|
| `input` | input | filter (0) | drop |
| `forward` | forward | filter (0) | drop |
| `prerouting` | prerouting | filter (0) | accept (only drops) |
| `marks` | prerouting | mangle (-150) | accept (only marks) |

Another table's base chain at the same hook still runs: an accept here does
not save a packet from a drop there, and a drop anywhere is final.

## The ways

One way does this job.

### nftables: wick's own table

Trade-off: one table holds IPv4 and IPv6 alike and loads in one step, and
every rule says why it is there; other programs' tables (NetworkManager,
Docker, Tailscale) still apply beside it, and reading the live rules needs
root.

- Needs: `nft` (`apt install nftables`; the board has 1.0.9). Removing the
  table uses `nft destroy table`, which needs nftables 1.0.8 or later and
  Linux 6.3 or later.
- Reads: `nft -j list ruleset` (every table; it needs `CAP_NET_ADMIN`, which
  wickd does not have: the root helper runs it for wickd, after checking it
  against this way's declaration), `ip -j addr`, `ip -j -4 route
  show table all` and `-6` (where the roads to the internet leave),
  `ss -H -t -u -a -n -p` (who listens, and who is talking to the admin doors
  now), its own file `/etc/wick/nftables/wick_gatekeeper.nft`,
  `/etc/nftables.conf` (does it also load wick's tables, and flush every
  table first?), the kernel's safety switches (`sysctl -n ...`) and their
  drop-in.
- Writes: `/etc/wick/nftables/wick_gatekeeper.check` (a scratch copy),
  `/etc/wick/nftables/wick_gatekeeper.nft`, and
  `/etc/sysctl.d/90-wick-gatekeeper.conf`. It never writes the first guard
  (`/usr/lib/wick/first-guard.nft`, root's, put there at install): it only
  loads it again (`nft -f`), at boot when the kept rules cannot be used and
  as the undo of a step that replaced or removed it.
- Also reads: `journalctl -k -o json --no-pager -n 200` (the kernel's
  lines, for the logged drops; it needs the `systemd-journal` or `adm`
  group) and each downloaded list's file.
- Also writes: `/var/lib/wick-gatekeeper/<name>.download`, with `curl
  --disable --proto =https --tlsv1.2 --fail --resolve <site>:443:<address>
  --create-dirs --max-filesize ... --max-time ... --output <file> <address>`
  (needs `apt install curl`).
- Also reads: `resolvectl query --legend=no -- <site>` for each list's site.
- Cannot: take raw rule text (every rule comes from the settings; P-03),
  or manage tables it does not own.

### At boot

The kernel forgets every table at a restart, so wick puts its own back
before anything can reach the router. Five units start in this order
(README, "Run it on the board"; `server/systemd/`):

1. `wick-first-guard.service`: **wick's first guard**, the firewall every
   boot starts with. As root, `nft -f /usr/lib/wick/first-guard-fallback.nft`
   (the smaller **fallback guard**) then `nft -f /usr/lib/wick/first-guard.nft`
   over it, before the network, in every mode (observe mode too), reading
   nothing of wick's: no `wickd.json`, no settings, no helper. Each load is
   all of a file or none of it, so a first guard that will not load leaves
   the fallback. NetworkManager waits for this unit but never needs it
   (`NetworkManager.service.d/wick-first-guard.conf`, `After=` and `Wants=`):
   if even the fallback will not load, the network still comes up, so you
   can still reach the board over Tailscale and fix it.
2. `wick-helper.service`: the root helper (`wickd helper`), the only part of
   wick-router with root's powers. It starts before the network
   (`Before=network-pre.target`, no default dependencies) and tells systemd
   it is ready once its socket `/run/wick/helper.sock` listens
   (`Type=notify`).
3. `wick-apply-kept.service`:
   `wickd apply-kept --stage before-network --helper /run/wick/helper.sock`,
   as the user `wick`, before the network comes up
   (`Before=network-pre.target`, `Wants=network-pre.target`). It loads this
   table first, from the file you kept, over the first guard (one step, the
   same table), in every mode; then, in apply mode, every other wick table,
   each from its own kept file with one `nft -f`, never planned again. One
   table that will not load does not stop the others.
4. `wick-apply-kept-network.service`: `--stage after-network`, once the
   network is up, puts back the rest the kernel forgot (roads, road rules,
   queues, the access point), planned from the settings you kept, in apply
   mode.
5. `wickd.service`: the pages, the API and MCP, as `wick`.

**The first guard** is this table under its own name, `table inet
wick_gatekeeper`, with input and forward dropping what no rule lets in:
only loopback, the home bridge `br-wick` and Tailscale (`tailscale0`, and
its door 41641 on any connection) reach the router; the router still gets
its own DHCP and DHCPv6 replies, the ICMP and ICMPv6 messages RFC 4890 says
must pass, and pings (rate-limited, as this page's default); home devices
keep the internet; nothing new comes in from the uplink, so **sshd stops
answering there**. It knows none of your zones: guests, other home
networks and open doors get nothing until you apply this page.

**The fallback guard** is the same idea in the plainest rules nftables
has (no rate limits, no hop-limit match, numeric priorities): loopback,
replies, `br-wick`, `tailscale0` and Tailscale's door 41641, the router's
DHCP and DHCPv6 replies, and the ICMP and ICMPv6 messages the internet
needs. It stays only when the first guard would not load; this page then
says "wick's fallback guard runs" and points to `journalctl -u
wick-first-guard`. Before enabling the unit, check both files on the board
with `nft -c -f` (README, "Run it on the board").

It stays (and is loaded again, to be sure) when this table has no kept file,
its kept file will not load, or the gatekeeper's own settings file
(`/etc/wick/gatekeeper.json`) cannot be read; the journal says why. A typo
in `wickd.json`, or a helper that does not start, stops step 3 before it
runs anything: the first guard is already up. Only `"without_wicks_firewall":
true` in `wickd.json`, with no kept file for this table, takes the first
guard down at boot.

**A held first guard** is not loaded at boot, by step 1 or by step 3. It is
held when nothing in systemd starts it: neither its unit's link
(`sysinit.target.wants/wick-first-guard.service`) nor NetworkManager's
drop-in is there (`install::GUARD_STARTERS`). Install holds it on a machine
with no `br-wick`, and `sudo wickd install --apply --first-guard-off` holds
it again. Step 3 reads the same two places (`boot::first_guard_held`), so it
never loads a held guard in systemd's place, even when this table has no
kept file. The journal then says "the first guard is held", that nothing of
wick's guards the router's own doors at this boot, and the command that
turns it on. Only root writes those two places, so a wickd that was taken
over cannot hold the guard.

On this page the first guard shows as "wick's first guard runs", the
gatekeeper's settings start on, and the plan "Load the gatekeeper's rules
in place of the first guard" loads your rules; its undo puts the first
guard back, never no table at all. Apply and keep it, and your rules come
back at every boot instead. Turning the gatekeeper off removes whichever
table runs, until the next boot, when the first guard goes up again (unless
`without_wicks_firewall`).

**A first guard turned on later.** `wickd install` holds the first guard on
a machine with no `br-wick`, and a later run of install (an upgrade
included) leaves it held. When you turn it on (`sudo wickd install --apply
--first-guard-on`), install starts it at once, and it loads
over this table's kept rules: the same table, replaced in one step. Your
rules come back at the next boot, when step 3 loads them over the first
guard, or sooner if you apply and keep this page's plan again.

**Apply mode waits for this table.** In apply mode, a high-impact plan of
any other job (and of an agent, a schedule or the boot stage alike) waits
while `table inet wick_gatekeeper` is not running with its drop policy for
input and forward: its Apply is off, with the reason and a link here, and
every page shows a banner saying wick's gatekeeper is not running. wickd
reads that from the running rules (`nft -j list ruleset`), never from this
page's settings (architecture A38, A42). If another firewall guards the
router, say so with `"without_wicks_firewall": true` in `wickd.json`; only
the owner can write that file, so no agent can set it. Observe mode changes
nothing, so it only says so here.

You do not need `nftables.service` or an include line in
`/etc/nftables.conf` for wick's tables. Do not add one to a file that starts
with `flush ruleset` (Ubuntu's does): that is harmless at boot, but any
later `systemctl reload nftables` (by you or a package) flushes every table,
NetworkManager's sharing table among them, and the home loses the internet
until NetworkManager starts sharing again. The page warns when it finds
both lines.

## What this page shows

- **Is the gatekeeper on?** On or off, whether its table is loaded, how it
  comes back at boot (and a warning when `/etc/nftables.conf` flushes every
  table), whether the kernel's safety switches are as they should be, and
  whether someone changed the running table by hand (every rule wick writes
  carries a comment; a rule without one, or a missing one, shows up here).
  While it is off, the page says plainly that wick has no firewall of its
  own yet, and lists every door the uplink can knock on right now: programs
  listening on every address, or on the uplink's own.
- **Zones.** Each zone, its connections, what it may reach on the router
  (input) and where it may go on to (forward). Connections in no zone are
  listed: they are turned away. The uplink row shows the connections the
  table follows (your list and the roads out now). A warning appears when
  the road to the internet leaves through a connection in another zone, and
  when "Tunnel devices may reach home devices" is on but another program's
  table turns away new connections into a home connection.
- **Doors.** Doors open to the internet, the tunnel's door, the admin doors,
  and who is talking to an admin door right now, from where and through
  which zone.
- **Other firewalls on this router.** Every table wick does not own, who
  made it, where it runs, how many rules turn traffic away, and every rule,
  as nft prints it.
- **Rules for traffic passing through**, under the doors, in order.
- **Address lists**: each typed list's size, each download's state (its
  networks, not downloaded yet, refused with the line, or not known), and
  what is turned away; then the **known address lists**, each on or off,
  its networks and age now, its usual size, terms and keeper.
- **Hardening presets**: each preset, on or off, why, what might break, its
  risk, where the advice comes from, and how many packets it turned away
  since the rules last loaded ("not known" when the running rules cannot be
  read). With "Devices ask only the router for names" on, whether name
  lookup's forced DNS runs, with a link to it.
- **Its numbers** (the job's metrics): networks turned away through the
  uplink, presets on, each downloaded list's size and age, and each
  preset's count (or "off", or not known with why).
- **Roads by port or protocol**: each road with its mark, and its kill
  switch.
- **Turned away lately**: the newest logged drops (UTC time, which rule,
  the connections, the addresses, protocol and door).
- **Spoofing guards**, in one place.
- **The gatekeeper's own rules, as they run**, each with its reason.

Nothing is concluded from what could not be read (round-2 board run,
BD-05): with the rules unreadable the page says whether the table is loaded
is **not known**, never "off"; an unreadable journal is "not known", never
"nothing turned away"; and with the routes, the connections or (with a
WireGuard tunnel listed) NetworkManager's list unreadable, nothing is
planned.

## What this job measures

Numbers (`Job::metrics`), all read by the same look as the page; one that
could not be read is "not known" with the reason, never a zero. Every key
on the recorded board, made from the code by the concept test
(`every_chapter_names_each_number_its_job_reports`):

<!-- numbers: made by numbers_part() in packages/router/tests/every_concept_is_explained.rs; a test checks this part -->
| Key | Plain name | Expert term | Unit |
|---|---|---|---|
| `addresses_turned_away` | Networks turned away through the uplink | elements in the turned-away sets (both ways) | count |
| `presets_on` | Hardening presets on | enabled hardening presets | count |
| `preset_drops_smb_stays_home` | Turned away by "Windows file sharing stays at home" | packets matched by the preset's rules since the table loaded (nft counter) | a state, in words |
| `preset_drops_no_telnet_out` | Turned away by "No telnet logins to the internet" | packets matched by the preset's rules since the table loaded (nft counter) | a state, in words |
| `preset_drops_no_mail_from_devices` | Turned away by "Devices do not send mail straight out (door 25)" | packets matched by the preset's rules since the table loaded (nft counter) | a state, in words |
| `preset_drops_discovery_stays_home` | Turned away by "Nobody on the internet answers the devices' "who is there?"" | packets matched by the preset's rules since the table loaded (nft counter) | a state, in words |
| `preset_drops_names_only_through_router` | Turned away by "Devices ask only the router for names" | packets matched by the preset's rules since the table loaded (nft counter) | a state, in words |
| `preset_drops_no_ipv6_tunnels_out` | Turned away by "No IPv6 tunnels around the gate" | packets matched by the preset's rules since the table loaded (nft counter) | a state, in words |
<!-- end of the numbers -->

Where each kind is read from (`<list>` and `<id>` stand for a list's or a
preset's name):

| Key | Plain name | Expert term | Unit | Read from |
|---|---|---|---|---|
| `addresses_turned_away` | Networks turned away through the uplink | elements in the turned-away sets (both ways) | count | the address lists that are turned away (typed, downloaded and known) |
| `presets_on` | Hardening presets on | enabled hardening presets | count | the settings |
| `set_size_<list>` | Networks on each downloaded list | set elements (IPv4 and IPv6) | count | its checked download; not known when missing, refused or unreadable |
| `list_age_<list>` | Age of each downloaded list | seconds since the download (file mtime) | seconds | `stat --format=%Y` of its download and `date -u` |
| `preset_drops_<id>` | Turned away by each preset | packets matched by the preset's rules since the table loaded (nft counter) | count, or "off" | the running rules' counters (`nft -j list ruleset`, root); not known without root or before Apply |

## Settings

### Gatekeeper on

On loads `table inet wick_gatekeeper`; off removes it (the first guard
too, until the next boot). On a router installed with the first guard, on
is how the job starts: the first guard runs under this table's name, and
the first plan loads this page's rules in its place. Without the first
guard installed, nothing of wick's runs, and the job starts off.

Default: off on a router where nothing of wick's runs; where wick's first guard runs at boot, the first start adopts it on.

### Home connections

The family's networks, by connection (interface) name, separated by spaces:
`br-wick` (the first start lists `br-wick` only: another bridge
NetworkManager shares gets an isolated zone, under Other zones). Devices here may reach the router (every door) and go on to the
uplink, the tunnel and other home networks. Expert: zone home, input accept.
List a bridge, not its ports: the firewall sees a bridge's traffic as the
bridge's.

### Uplink connections

The connections to the internet: the board's hotel Wi-Fi adapter
`wlx020000000a90`, or a cable such as `end0`. Strangers are turned away here.
Expert: zone uplink (WAN), input reject or drop, forward drop. The first
start puts here the connections the default routes leave by.

### Tunnel connections

Private roads from far away, such as `tailscale0` and the Tunnel page's
WireGuard `wg0`. Devices on them may reach the router's services (names,
pings, a page you host), but the admin doors only through a tunnel named in
the next setting. WireGuard connections are listed by name like any other:
the first start puts the ones it finds here, and one made later is in no
zone, so it is turned away until you list it (B-10, J-03). A WireGuard
name may not be listed in another zone. Expert: zone tunnel (VPN).

### Tunnels that may reach the admin doors

Tunnel connections whose devices may reach SSH and this page, separated by
spaces. The first start lists Tailscale's (`tailscale0`): its devices are
yours, and Tailscale already encrypts and authenticates the path (A25). A
WireGuard peer is a key on a phone or a friend's laptop; if one is lost, it
should not get your admin page, so list a WireGuard connection here only if
you mean it (J-03: admin access through a tunnel is an explicit choice).
Each must also be in the tunnel connections. Expert: admin doors accepted
from these interfaces only.

### Guest connections

Visitors' networks, such as `br-guest` (see Guest network). Guests may ask
the router for an address (DHCP, DHCPv6), look up names (DNS on 53) and send
the ICMP messages IPv4 and IPv6 need, and nothing else on the router; they
may go on to the uplink only. Expert: zone guest (A-06).

### Container connections

Docker's networks: `docker0` and its `br-` bridges. Containers may reach the
internet and each other, never the router or the home. Docker's own tables
decide the rest; doors Docker publishes do not pass from the uplink (open a
door with door forwarding instead). The first start puts here the
connections Docker's tables name.

### Doors open to the internet

Doors on the router itself that strangers may knock on, one per line:
`tcp 443`, `udp 51820`, `both 3478-3479` (TCP and UDP). The admin doors
(SSH, this page), DNS (53), DHCP (67) and DHCPv6 (547) are refused here: the
router never offers them to the internet (A-01, A-08). Two lines that overlap
are refused. Expert: input accept on the uplink zone.

### Answer pings from the internet

On: the router answers echo requests (ping) on the uplink, rate-limited. It
helps tell whether the line works and costs nothing. Expert: ICMP and ICMPv6
echo-request accept.

Default: off (a fresh settings file).

First start: on, as firewall4 does; it is stored, so it stays as you set
it.

### Let IPsec reach home devices over IPv6

On (as the first start sets it): a home device with its own IPv6 address can take an IPsec
VPN connection from outside: ESP and AH, and the key exchange (IKE, UDP 500
and 4500), pass from the uplink to the home zone over IPv6, as RFC 6092 asks
of a home router (REC-21 to REC-24; OpenWrt ships the same rules). Off: only
the doors you open pass. IPv4 needs a forwarded door, as always. Expert:
`iifname <uplink> oifname <home> meta l4proto { esp, ah } meta nfproto ipv6
accept`, and `udp dport { 500, 4500 }`.

Default: off (a fresh settings file).

First start: on.

### Tunnel devices may reach home devices

On: from far away over the tunnel you may reach devices at home (a printer, a
camera), not only the router. Off at first: a tunnel peer reaches only what
you grant (J-03). Expert: forward tunnel to home. On the board,
NetworkManager's shared table (`ip nm-shared-br-wick`) turns away every new
connection into `br-wick` that did not start there, and an accept in this
table cannot undo a refusal in another, so tunnel devices still reach no
home device; the page says so in the Zones card while this is on. Sharing
the home network with wick's own table instead (Address sharing) has no
such refusal.

Default: off.

### Tunnel devices may use the uplink

On: a tunnel device may send its internet traffic out through this router
(a Tailscale exit node). Expert: forward tunnel to uplink.

Default: off.

### Strangers' knocks

What happens to a knock from the uplink that is not let in: answer "closed"
(reject: a TCP reset, or ICMP port unreachable; honest mistakes fail fast) or
say nothing (drop: scanners learn less). Nobody gets in either way. Default:
reject, like firewall4. Advanced: changing it is high impact.

### The tunnel's own door

The UDP door Tailscale listens on (41641 unless tailscaled is told
otherwise), opened on the uplink so other tunnel devices can reach this
router directly. 0 keeps it closed; the tunnel then goes through Tailscale's
relays. Unit: UDP port. Default 41641, from 0 to 65535.

### Most error and ping answers per second

How many ICMP and ICMPv6 errors and pings from the uplink the router takes
in each second; more are dropped (B-07). Unit: packets per second. Default
1000 (firewall4's limit), from 1 to 100000.

### Most new connections per second from the uplink

New TCP connections from the uplink per second, before the rest are dropped:
the SYN-flood shield (B-03). It matters for doors you opened. Unit:
connections per second. Default 25 (firewall4), from 1 to 100000.
Each sender is counted on its own: one sender over the limit is slowed,
everyone else still gets in.

### Burst of new connections allowed

How many new connections may arrive at once before the per-second limit
starts, for each sender. Unit: connections. Default 50 (firewall4), from
1 to 100000.

### Most senders counted at once

How many senders each per-sender count keeps at once: the new-connection
limit from the uplink (the sets `syn_senders_v4` and `syn_senders_v6`) and
the open-connection limit for home devices (`home_connections_v4` and
`home_connections_v6`); it is each set's `size`. When a set is full, a new
sender is let through uncounted until an old one leaves, so a full set
never turns anyone away. Unit: senders. Default 65535, from 1024 to
1000000.

### Most connections one home device may hold to the router

How many TCP connections one home device may have open to the router
itself at once: its pages, names looked up over TCP. A new one past that
is refused at once with a reset, so one device cannot use up the room the
router has for everyone (architecture O16). Traffic to the internet passes
through and is not counted; a browser opens about six connections to a
site. Expert: `ct state new add @home_connections_v4 { ip saddr ct count
over 256 } reject with tcp reset`, and the same for IPv6. Unit:
connections. Default 256, from 16 to 65535.

### Seconds before a quiet sender is forgotten

A sender that opens no new connection for this long leaves the list (the
sets' `timeout`), so it never fills with old senders. Unit: seconds.
Default 60, from 1 to 3600.

### Other zones

One zone per line: a name, how it behaves, then its connections:
`iot isolated br-iot`. How it behaves is one of three words:

- `home`: like the home connections (the router's services, the internet,
  the tunnel), but never the admin doors: only the home connections reach
  those;
- `guest`: like the guest connections (an address and names from the
  router, then the internet only);
- `isolated`: for cameras, smart plugs and other things that should never
  see the family's computers. The same rules as guests: the internet yes,
  the other networks no, from the router only an address, names and the
  ICMP messages IP needs. Expert: the guest zone's input and forward
  chains, under the word an owner reads for it.

A connection is in one zone at most; a bridge's port, loopback and
WireGuard tunnels cannot be listed. Rules name the zone by its name. At
most 64.

The first start puts each other home network the Home network page made
(each a bridge `br-<name>` NetworkManager shares) in an isolated zone of its
own, named after it (`iot isolated br-iot`): the safest kind, until you say
otherwise. `br-wick` is the home connection and `br-guest` the guest
connection; a bridge whose name is one of the gatekeeper's own words
(`br-home`) is left in no zone and turned away until you name it. A network
made later is in no zone, so it is turned away until you list it; its row on
the Home network page has buttons that suggest the line.

### Rules for traffic passing through

One rule per line: a name, from, to, `tcp`, `udp`, `both` or `any`, the
doors (`443`, `3074-3076`, or `-` for all), then `accept`, `drop` or
`reject`: `camera-nvr 10.77.0.20 10.77.0.30 tcp 554 accept`. From and to are
a zone (`home`, `uplink`, `tunnel`, `guest`, `containers`, or one of yours),
an address or network, `@` and a list's name, or `any`. Read in order; the
first that fits decides. An accept whose from is not a zone is held to the
inside connections. A rule from the uplink (or `any`) may not accept. At
most 64. Expert: firewall4's traffic rules in `forward`.

### Roads by port or protocol

One road per line: a name, from, protocol, doors, `road` and 1 to 7, and
`only <connection>` for a kill switch: `games home udp 3074-3076 road 2`,
`tv 10.77.0.50 any - road 1 only wg0`. The mark is `0x0N000000/0x07000000`;
the Road rules page picks the road map for `mark road N`. One road has one
kill switch. At most 64. Expert: `meta mark set` in `prerouting` at
`mangle`, `ip rule fwmark` (architecture O17).

### Address lists

One list per line: a name, then addresses and networks (IPv4 and IPv6, no
host bits): `nvr 10.77.0.30 10.77.0.31`. Rules use it as `@nvr`. At most 64.

### Downloaded address lists

One list per line: a name and the `https://` address you choose:
`cn https://example.org/zones/cn.zone`. The router never makes up a
country's list: it downloads from the source you name, HTTPS only (and only
HTTPS on a redirect), size- and time-capped, into a file nothing reads.
A name can point anywhere (`127.0.0.1.nip.io` points at the router itself),
so the router looks the site's name up first (`resolvectl query`) and
downloads only when every address it got is on the internet: never the
router's own, one on a network the router is on (a home network, or the
uplink's own, where the modem is), or one not on the internet. curl is then
pinned to that address (`--resolve <site>:443:<address>`), so the check and
the download see the same address however the name answers later. A list
named just now is looked up at the next look: the Apply that adds it saves
it, and the next Apply downloads it. A site that points near the router is
refused at this field; a site with no answer is not downloaded, and the
page says so. The site must be written in small letters, as the pin names
it. What the router cannot know: its own public address when a modem or
another router stands in front, and so a public address that one forwards
to a device at home.
The next plan reads every line: each must be an address or network, or a
`#` comment; one other line refuses the whole list (the page says which).
A country's list says where an address was handed out, not who uses it.
At most 64.

### Lists to turn away

Names of address lists, separated by spaces: their addresses are dropped
through the uplink both ways, for devices passing through and for the
router itself (an `output` chain, policy accept, that drops only what goes
to these lists; round-3 judging NW3-19). A list that holds one of the
router's own networks, or the address of someone talking to an admin door
now, is refused.

### Turn away Spamhaus DROP (IPv4): stolen and criminal networks

On: download Spamhaus's DROP list and turn its networks away through the
uplink, both ways. Kept by The Spamhaus Project; free for everyone with
credit; fetched at most once an hour (ask for it once a day). Expert note:
IP reputation feed, `list_spamhaus_drop_v4`.

Default: off.

### Turn away Spamhaus DROPv6 (IPv6): stolen and criminal networks

The same for IPv6. Expert note: `known_spamhaus_dropv6`.

Default: off.

### Log what is turned away

On: the kernel writes a line, a few a minute at most, for each knock the
uplink turns away, each packet a rule drops or rejects, and each packet no
rule let through. Off by default.

### Download the address lists again now

A request, never stored: download every list again in this plan, your own
and the known ones. The next Apply uses the new copies. A schedule can drive
it, like the blocklist's (once a day is what Spamhaus asks). A known list
downloaded less than its keeper's hours ago is refused.

Default: off (a request, never stored, so it is off again after Keep).

### Preset: Windows file sharing stays at home

On: home devices may not reach Windows file sharing (SMB, TCP 445) or its
old NetBIOS doors (TCP 139, UDP 137 and 138) on the internet. Low risk:
only a file share across the internet without the tunnel breaks. Expert
note: egress filter, CISA TA17-132A.

Default: off.

### Preset: No telnet logins to the internet

On: home devices may not open telnet (TCP 23 and 2323) to the internet.
Low risk. Expert note: RFC 854, US-CERT TA16-288A (Mirai).

Default: off.

### Preset: Devices do not send mail straight out (door 25)

On: home devices may not deliver mail straight to the internet on door 25;
mail programs use 587 or 465. Medium risk: a mail server at home stops,
unless a rule lets its address through. Expert note: RFC 6409, M3AAWG port
25 management.

Default: off.

### Preset: Nobody on the internet answers the devices' "who is there?"

On: SSDP, NAT-PMP, PCP, mDNS and LLMNR (UDP 1900, 5350, 5351, 5353, 5355)
and Windows' UPnP host (TCP 2869) from the internet are dropped before any
door. Low risk. Expert note: ingress filter for discovery protocols,
TA14-017A, CVE-2020-12695.

Default: off.

### Preset: Devices ask only the router for names

On: home devices may not ask a name server on the internet (TCP and UDP 53
and 853); a question they asked of the router itself, which the router sent
on, still passes. High risk without name lookup's forced DNS on: a device
with a fixed server finds no names. DNS over HTTPS is not stopped. Expert
note: RFC 7858, RFC 9250, CIS Controls v8 9.2.

Default: off.

### Preset: No IPv6 tunnels around the gate

On: home devices may not open 6to4 or 6in4 (IP protocol 41) or Teredo (UDP
3544) tunnels to the internet. Medium risk: a tunnel broker and Teredo on
older Xbox consoles stop. Expert note: RFC 7123.

Default: off.

### Most logged drops per minute

At most this many lines a minute for each logging rule; the rest are
dropped without a line. Unit: lines per minute. Default 10, from 1 to 600.

### Kernel log lines read

How many of this boot's newest kernel lines the page reads to find the
logged drops. Unit: lines. Default 200, from 20 to 2000.

### Most addresses in all lists

The most addresses and networks all lists may hold together. Unit:
addresses. Default 20000, from 100 to 150000.

### Largest address list download

A download larger than this is stopped (`curl --max-filesize`). Unit: KiB.
Default 1024, from 16 to 4096.

### Longest an address list download may take

Unit: seconds. Default 15, from 5 to 120 (`curl --max-time`).

## Exactly what Apply does on the board

With a downloaded list that is not downloaded yet (or "Download the address
lists again now"), the plan only downloads: one low-impact step per list,
`curl ... --output /var/lib/wick-gatekeeper/<name>.download <address>`,
undone by removing the file. The rules change with the next Apply.

Turning it on, or changing any setting, is two or three steps:

1. Write `/etc/wick/nftables/wick_gatekeeper.check` and run
   `nft -c -f /etc/wick/nftables/wick_gatekeeper.check`. That checks the
   rules against the running kernel and loads nothing. Low impact. If the
   check fails, the plan stops here and nothing changed.
2. Write `/etc/wick/nftables/wick_gatekeeper.nft` and run
   `nft -f /etc/wick/nftables/wick_gatekeeper.nft`. The file starts with
   `table inet wick_gatekeeper`, `delete table inet wick_gatekeeper` and then
   the whole table, so this one command replaces only the gatekeeper's table,
   in one transaction: either all the new rules are there, or none changed.
   High impact.

3. When the kernel's safety switches differ (or their drop-in does): write
   `/etc/sysctl.d/90-wick-gatekeeper.conf` and run `sysctl -w key=value` for
   each switch that differs. The kernel sends a redirect on a connection
   when `all` or the connection's own `send_redirects` is on, so `all=0`
   alone stops nothing on connections that already exist: each existing
   connection whose own value is still on gets
   `sysctl -w net/ipv4/conf/<name>/send_redirects=0` too (the `/` form keeps a
   name with a dot, such as `eth0.100`, whole; connections made later take
   `default`). High impact (it includes the reverse-path
   check). Undo sets each one back to the value read before, and the applier
   puts the old drop-in back.

Undo puts the old file back and runs `nft -f` on it again, or, if no table
was loaded before, runs `nft destroy table inet wick_gatekeeper`.

Turning it off is one step: `nft destroy table inet wick_gatekeeper`, then
remove the file. Undo puts the file back and loads it.

What you notice: new connections are judged by the new rules at once;
conversations already going on keep going (connection tracking remembers
them). Every plan waits for Keep. If the change shut you out, do nothing:
after the keep window the old rules come back by themselves.

## Safety notes

- **Lock-out check.** Before planning, the gatekeeper reads who is talking
  to an admin door right now (`ss`) and finds the connection they came
  through. If the new settings would turn away the next knock from there,
  the plan is refused and the page says who, which door and which
  connection. If `ss` cannot be read, nothing is planned (E-07).
- **Admin doors are closed to the uplink first**, before any door you open,
  by an explicit rule, not only by the policy (A-01).
- **Fail closed.** Input and forward drop by policy; a connection in no zone
  gets nothing (B-10). A file that does not pass `nft -c` never loads.
- **Never someone else's table.** Tables wick does not own are only read.
  Their drops still apply; the page shows them.
- **Exact undo.** If the table is loaded but its file is missing, nothing is
  planned: an undo could not put the running table back.
- **Root.** Reading the live rules needs `CAP_NET_ADMIN`. wickd runs as the
  user `wick` with no capabilities, and the root helper reads them for it.
  If they cannot be read, the page says so and nothing is planned.
- **Before the network.** At boot this table is loaded before any
  connection comes up, or the first guard stays in its place (see "At
  boot").
- **Presets cannot shut the owner out.** The admin doors' rule comes first
  in `input`, no preset names an admin door or the tunnel's own, a door you
  open that a preset would drop is refused, and the lock-out check knows
  what each In preset drops. Every preset is high impact (it changes this
  table) and waits for Keep.
- **Lists cannot cut the router off.** A list to turn away that holds one
  of the router's own networks, or someone talking to an admin door now, is
  refused before any plan.
- **Logging cannot fill the disk**: every log rule is rate-limited, and the
  journal rotates.
- Not built yet: flow offload.

## Sources

- nftables wiki: Netfilter hooks (priorities: mangle -150, filter 0),
  Atomic rule replacement, Simple ruleset for a home router, Sets (interval
  sets, auto-merge), Logging traffic (`log prefix`, `limit rate`), Setting
  packet metainformation (`meta mark set`): https://wiki.nftables.org/
- Linux `net/netfilter/nf_log_syslog.c` (v6.8): the kernel's line for a
  logged packet (`IN= OUT= SRC= DST= PROTO= SPT= DPT=`).
- OpenWrt firewall4 traffic rules and LuCI's IP Sets; banIP (downloaded
  address feeds in nftables sets): https://github.com/openwrt/packages/tree/master/net/banip
- nft(8) and libnftables-json(5), Ubuntu 24.04 (`destroy`, `fib`, `ct
  status`, `limit rate`, `ct count`; "Sets" and "Set statement" for the
  per-sender counts: `flags dynamic`, `timeout`, `size`, `add @set`,
  `update @set`), and the nftables wiki's "Meters" and "Connlimits":
  https://manpages.ubuntu.com/manpages/noble/man8/nft.8.html
- OpenWrt firewall4 and its default configuration (zone policies, the
  SYN-flood limit of 25 per second with a burst of 50):
  https://github.com/openwrt/firewall4
- RFC 6092, simple security for IPv6 home routers: §3.1 (stateless filters,
  REC-3, REC-5, REC-6, REC-7): https://www.rfc-editor.org/rfc/rfc6092.html
- RFC 4890, recommendations for filtering ICMPv6: §4.3.1 (messages that must
  not be dropped), §4.4 (the same for the router's own address):
  https://www.rfc-editor.org/rfc/rfc4890.html
- RFC 4861, neighbour discovery for IPv6: §6.1.1, §6.1.2, §7.1.1 and §7.1.2
  (a valid solicitation or advertisement has hop limit 255):
  https://www.rfc-editor.org/rfc/rfc4861.html
- RFC 6890, special-purpose address registries (the sources the uplink
  turns away): https://www.rfc-editor.org/rfc/rfc6890.html
- RFC 4987, TCP SYN flooding attacks and common mitigations: section 3.6
  (SYN cookies): https://www.rfc-editor.org/rfc/rfc4987.html
- BCP 38 (RFC 2827), ingress filtering: https://www.rfc-editor.org/rfc/rfc2827.html
- Spamhaus DROP lists and FAQ: https://www.spamhaus.org/blocklists/do-not-route-or-peer/
- Hardening presets: CISA alert TA17-132A (WannaCry), US-CERT TA16-288A
  (Mirai), TA14-017A (UDP amplification), CERT/CC VU#339275 (CallStranger);
  Microsoft Learn, "Secure SMB traffic in Windows Server"; M3AAWG, "Managing
  Port 25 for Residential or Dynamic IP Space"; RFC 854, 1001, 1002, 3056,
  4380, 4795, 6409, 6762, 6886, 6887, 7123, 7858, 8314, 9250; CIS Controls
  v8 safeguards 4.8 and 9.2.
- RFC 2131 §4.1 (DHCP's ports 67 and 68); RFC 9915 §7.2 (DHCPv6's ports 546
  and 547).
- Linux `ip-sysctl` documentation (`rp_filter`, `accept_redirects`,
  `send_redirects`, `accept_source_route`, `log_martians`,
  `tcp_syncookies`): https://docs.kernel.org/networking/ip-sysctl.html
- systemd.unit(5) and systemd.special(7), systemd 255 (`DefaultDependencies=`,
  `network-pre.target`): https://www.freedesktop.org/software/systemd/man/255/systemd.special.html
- NetworkManager's shared-mode rules: `src/core/nm-firewall-utils.c`
  (NetworkManager 1.46).
