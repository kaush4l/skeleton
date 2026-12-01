# Board wave 2: shield builder, second round (the blocklist)

Builder: shield, worktree `wick-router-s5`, branch `dev/b4-shield`, from `dev/firmware` `5b75f6d`
(merged `84982be`, documents only, before the gate). Every test was written first and seen
failing, except NET-19's, which fails on the ticket's own evidence (the old `read_list` read a
127.0.0.1 line as refused: `count 0`); NET-19's fix and test went in before the first run.
Nothing ran on the board; no list was downloaded.

## Tickets

| id | state | the test's name | commit | what changed, in one line |
|---|---|---|---|---|
| NET-19 | fixed | `a_list_that_sinks_to_loopback_is_read_whole` (and `a_hosts_lists_own_header_blocks_nothing`, one line more) | `e928958` | the header's names (`localhost`, under it, `localhost.localdomain`, `localhost6.localdomain6`) are refused whatever their address; loopback is a sink like `0.0.0.0`; broadcast and group lines stay refused whole |
| SEC-10 | fixed | `turning_a_list_in_use_off_waits_for_the_owner_and_turning_one_on_does_not` | `282bc7e` | a build that leaves out a list the last build used runs as `blocklist-build exact-fewer`, declared high; removing the exact files is declared high; on and a same-shape refresh stay low |
| NET-18 | fixed (first way) | `an_ipv6_exempt_server_needs_addresses_from_the_provider` | `48094ee` | "IPv6 name server for those devices" is refused while no home bridge has a global IPv6 address (2000::/3), with why and what to do |
| NET-21 | not done | | | needs the board first: see below; the fix the ticket suggests changes exact lists into wildcard ones |
| SEC-15 | fixed | `a_list_of_your_own_is_fetched_only_from_an_address_on_the_internet` (and the F-31 test, now two looks) | `ce25427` | the look resolves each own list's name; refused when any answer is not on the internet, the router's or at home; curl is pinned with `--resolve <name>:443:<address>` |
| F-34 | not started | | | waits until NET-21 is done, as the brief orders |

`7c095a0` is formatting only (`cargo fmt`), after merging `dev/firmware` `84982be` (`7a5ea78`).

### NET-19

Kept from NET-9: `localhost.localdomain` (and `localhost6.localdomain6`, and every name under
`localhost`, RFC 6761 6.3) is never a list entry, now on any line (`0.0.0.0 localhost.localdomain`
too). Changed: the test line `127.0.0.2 ads.example.com` now counts (it is a sink). Names
without a dot were refused already.

### SEC-10

Core rates a step by the commands it runs, and a way cannot set impact. A field level would have
moved the eight list toggles under Advanced details, so the job rates it itself:

- The look reads the recipe the last build used (`/var/lib/wick-blocklist/recipe.json`, a few
  hundred bytes: ids, fingerprints, your names, the router's needs; no list text).
- When the new exact recipe leaves out a list in it, the build runs as `wickd blocklist-build
  exact-fewer`: the same build, declared high ("the names only that list held answer again").
- Comparing with the built recipe, not only the old settings, closes the two-step way round it:
  turn a list off while another is fetched (the download goes, low; nothing is built), then a
  "use the downloads" refresh. That refresh drops the names, and it waits.
- Removing `blocklist` and `blocklist-ipv6` (only ever removed by a plan) is declared high: all
  lists off by an agent waits.
- Wildcard lists were high already (the home network restarts).

### NET-18

Refused while the home has only ULA or no IPv6: the DNAT changes only where a question goes, so it
leaves with a `fd00::/8` source nobody routes back (RFC 4193 4.1), and the gatekeeper's
`ip6 saddr fc00::/7 drop` takes it first. With a delegated prefix the field is taken; the IPv6
job then does not force its ULA as the RDNSS (`nm_dnsmasq.rs`, the `dhcp-option ... dns-server`
line is written only while not delegated), so devices should ask the router at a global address
and pick a global source. That is the board's to show (below). The masquerade way is not taken
(the gatekeeper's and the IPv6 job's folders).

### NET-21: what the manual says, and why there is no code

dnsmasq(8), read 2026-12-01 at thekelleys.org.uk:

- `--address`: "From 2.86, the query is sent upstream" for a type other than A/AAAA. That is
  about `--address=/name/<addr>`, not hosts files.
- `--local`/`--server` with no address: queries in the domain are "answered from /etc/hosts or
  DHCP only" and never forwarded. Matching "is normally done on complete labels": `/name/` matches
  the name **and every name under it**. `/*.name/` matches only names under it. There is no form
  for the name alone, and the non-wildcard form wins over `*`.
- `--filter-rr=<rrtype>[,...]`: "Remove records of the specified type(s) from answers": for
  every name, not only blocked ones.
- `--hostsdir`: files in it are re-read when they change (why the exact names are low impact).
- The manual does not say what dnsmasq answers for a hosts-file name asked of another type
  (NODATA or forwarded). The ticket's reading is by analogy with `--address`.

So the ticket's smallest fix (`local=/<name>/` for each exact name) would block everything under
each of StevenBlack's or Phishing Army's 150,000 names. Those lists are exact on purpose, so this
would block more than they ask. It would also move the names into the drop-in (each change
restarts the home network, high impact), and add 150,000 server entries. `filter-rr=HTTPS` would
take ECH and HTTP/3 hints from every site. Neither is a small honest fix before the board shows
the bug is real. Proposal P-3 below.

**On the board** (a list in use, e.g. Phishing Army; `<n>` = a name in
`/etc/wick/dnsmasq/hosts.d/blocklist`, e.g. `grep -m1 -o ' [a-z0-9.-]*$' …`):

1. `dig @10.77.0.1 A <n> +short` should give `0.0.0.0` (the list works).
2. `dig @10.77.0.1 HTTPS <n>`: the ticket expects an upstream answer (an ANSWER section, or
   NOERROR/NXDOMAIN as the upstream says). NOERROR with no ANSWER section and `aa` in the flags
   means dnsmasq already answers locally (no ticket).
3. While 2 runs: `journalctl -u NetworkManager -f` with `log-queries` on (Count turned away on)
   shows `forwarded <n> to <server>` if it went upstream; a line naming the hosts file or `config`
   and no `forwarded` line if not.
4. `dig @10.77.0.1 TXT <n>` and `dig @10.77.0.1 MX <n>`: the same reading.
5. `dig @10.77.0.1 A www.<n>`: today an upstream answer (exact lists are exact); a `local=` fix
   would make it NXDOMAIN.

## Decisions to propose

- **P-1. Turning a protection off is rated by the job, from what is built** (the recipe), until
  core has the owner's-word field (b1-shield P-1). `exact-fewer` is a word whose only job is
  its rating; when core has that field, the word can go.
- **P-2. A list of your own is fetched from an address checked at the last look and pinned**
  (`--resolve`), one Apply after it is added. The hosting and gatekeeper fetches have the same
  shape and could take the same check (not mine).
- **P-3. NET-21 waits for the board's step 2.** If dnsmasq 2.90 forwards: write exact names that
  are not under another list name as `local=/<name>/` only when the owner turns on a new
  "Answer every question type" switch (high impact, says it blocks the names under them too),
  or `filter-rr=HTTPS,SVCB` behind a switch that names its cost. If it answers NODATA: close as
  not real.

## Glossary rows added

None (no new word).

## Needs from others

- **cli lane** (`server/src/cli.rs:194`, the help line): `exact|wildcard|…` becomes
  `exact|exact-fewer|wildcard|restore-exact|restore-wildcard`. It runs today (the command takes
  any word the job's command takes); only the help leaves it out.
- **ARCH-1**: my changes in `dnsmasq_hosts.rs` add lines in `see`, `check`, `plan`,
  `exempt_problems` and `Facts`. None of the seven lines that call `see_other_networks`,
  `inside_bridges`, `networks_words` changed. The new `router_addresses` in `see` reads
  `ip -j addr` for every interface: it is the router's own addresses, not the inside networks,
  so it stays outside your module.

## Check again (networking, security)

- Networking: NET-19 with Peter Lowe's and Dan Pollock's hosts files; NET-18 on a delegated
  prefix (the device's source address after `dnat ip6`); NET-21 steps 1-5.
- Security: SEC-10 as the ticket says (apply token, `list_phishing_army: off` → `impact: high`),
  plus the two-step way above; SEC-15 with `https://127.0.0.1.nip.io/x` (refused at the field
  after one look) and a public name (the curl line holds `--resolve`).
- Still open in SEC-15: a public address that a NAT in front of the router forwards home, and the
  router's public address when it is not on its own interface (CGNAT, a modem). A name with no
  answer is not fetched and not refused.

## The gate

`scripts/check.sh` exited 0 on `7c095a0` (the last code commit, after merging `dev/firmware`
`84982be`): rustc 1.100.0, fmt, clippy `-D warnings`, tests: core 125, router 1,467 (one ignored
measurement), the explained-concepts tests 11, the two small test files 3, server 424:
**2,030**. Supply chain "NOT CHECKED" (cargo-deny and cargo-audit are not installed). The concept
index was made again for the two changed help texts (`docs/engineering/concepts.md`).

Board binary (aarch64-unknown-linux-musl): **8,305,496 bytes before** (`5b75f6d`; the build began
before NET-19's edit and may hold part of it), **8,313,960 after** (+8,464). Budget 12,000,000,
under the 10,000,000 note.

The simulated server was not started: every change is in the plan and its checks, which the tests
drive through the concept as the server does; the simulated machine answers no `resolvectl query`,
so a list of your own there stays "looked up first".
