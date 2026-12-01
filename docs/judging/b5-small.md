# Board wave 5: the small security builder (shield and links, small)

Lane `small`. Branch `dev/b5-small`, from `dev/firmware` `1222865`; `dev/firmware` merged at
`f117cbb` (the machine lane, `3270f8a`) before the gate. Port 8278 (not used: every change is in
a plan, its checks or install's plan, which the tests drive as the server does). Scratch folder
`scratchpad/board/small/` (the failing runs are kept there: `sec18-failing.txt`,
`k85-failing.txt`, `sec15-failing.txt`, `k82-failing.txt`, `run15-failing.txt`).

| id | state | the test's name | commit | what changed, in one line |
|---|---|---|---|---|
| SEC-18 | fixed (recorder; not run on Linux) | `install::links::tests::a_masked_unit_is_left_as_it_is_and_named_unless_the_owner_names_it`; `a_linked_unit_is_said_to_differ_and_the_text_it_points_at_is_kept`; `a_link_is_read_with_where_it_points` | `68a5267` | a masked unit is held ("masked by you: left as it is"): no write, enable, start or restart; only `--first-guard-on` unmasks the guard, first; any other link is said to differ and its target's text kept as `.wick-old` |
| K-85 | fixed | `hosting::nm_dnsmasq_curl::tests::the_token_goes_only_to_an_update_server_on_the_internet_pinned_there`; `programs::fetch_pin::tests::*` (2) | `7755515` | the update server's name is looked up, refused at its field when near the router, and curl is pinned with `--resolve <server>:<port>:<address>` |
| SEC-15's rest | fixed in part (what wick can know); the rest said in both chapters | `blocklist::dnsmasq_hosts::tests::a_list_on_the_uplinks_network_is_refused_and_a_name_with_no_answer_is_said`; `fetch_pin::tests::every_place_near_the_router_is_refused_and_says_why` | `7755515` | every network on the router's interfaces counts as near (the modem's); hosting also refuses the home's own public address; a name with no answer is said on the page |
| K-82 | fixed | `hosting::nm_dnsmasq_curl::tests::the_command_at_the_head_of_this_file_is_the_one_the_plan_runs` | `eca2c66` | the head comment says every provider but DuckDNS writes `user = "<user>:<token>"` and shows the IPv4 request word for word; a test holds it to `CURL_V4` |
| RUN-15 (blocklist half) | fixed | `blocklist::dnsmasq_hosts::tests::a_list_full_of_names_the_router_needs_is_read_quickly_and_keeps_only_a_few` (same name, new proof) | `f3f58a0` | counts comparisons between kept names: twice the names cost at most 2.5 times the work; no wall clock |

K-85 and SEC-15's rest are one change (the shared check), so one commit.

## SEC-18

Seen on the recorder before the mend (an upgrade, the guard's unit a link to `/dev/null`, the
drop-in there, the gatekeeper's kept rules running):

```text
write /usr/local/bin/wickd 755
/usr/sbin/nft -c -f /usr/lib/wick/first-guard-fallback.nft
/usr/sbin/nft -c -f /usr/lib/wick/first-guard.nft
write /etc/systemd/system/wick-first-guard.service 644
/usr/bin/systemctl daemon-reload
/usr/bin/systemctl enable wick-first-guard.service
/usr/bin/systemctl start wick-first-guard.service
/usr/bin/systemctl restart wick-helper.service wickd.service
```

After, the plan's lines that changed:

```text
  to do      /etc/systemd/system/NetworkManager.service.d/wick-first-guard.conf: taken away, since NetworkManager's drop-in wants the first guard (Wants=), ...
  held       /etc/systemd/system/wick-first-guard.service: masked by you: left as it is (sudo systemctl unmask wick-first-guard.service takes the mask away)
  to do      /etc/systemd/system/sysinit.target.wants/wick-first-guard.service: taken away, since the first guard is masked and held, and wickd apply-kept reads this link as a starter
  to do      the services that changed start again: wick-helper.service, wickd.service

The first guard is held: wick-first-guard.service is masked by you, and install leaves a mask as it is: it does not write, enable or start the unit. To turn the first guard on all the same (the mask goes first): sudo wickd install --apply --first-guard-on.
```

- `look()` now records each link at a shipped path (`Facts::links`: where it points, and the
  text there when it is a plain file of at most 1 MiB; a device or pipe is never opened) and
  each unit `systemctl is-enabled` calls `masked` or `masked-runtime` (`Facts::masked`).
- A masked guard is held like any held guard (the drop-in goes, nothing is enabled or
  started). The old `[Install]` link goes too: `systemctl disable` is not asked of a masked
  unit, and `boot::first_guard_held` counts that link as a starter, so `wickd apply-kept`
  would otherwise load `first-guard.nft` at a boot with no kept table.
- `--first-guard-on` names it: `systemctl unmask [--runtime] wick-first-guard.service` comes
  before the write. A masked `wickd.service` (or any other unit) is never written, enabled,
  started or restarted, and a note says `sudo systemctl unmask <unit>`.
- Any other link (`systemctl link`) is said to differ; the text it points at is kept as
  `<path>.wick-old` (0600), then the write renames over the link itself, never through it.
- The code is in `server/src/install/links.rs`: `install.rs` would have passed the 1,500-line
  limit. `cli.rs` needed no change: `--first-guard-on` already names the guard.

## K-85 and SEC-15's rest: what wick can know, and what it cannot

The check moved from the blocklist to `packages/router/src/programs/fetch_pin.rs` (below the
jobs: A33), and both jobs use it. A fetch is refused when any answer is:

| place | can wick know it? | how |
|---|---|---|
| the router's own address | yes | `ip -j addr` |
| a network the router is on: each home network, **and the uplink's own** (where the modem lives, e.g. a business line's public /29) | yes (new) | every interface address with its prefix |
| not on the internet (private, shared, loopback, link-local, ULA, IPv4-mapped ...) | yes | the address itself |
| the home's own public address | **hosting: yes** (new): what the public name points at now; **blocklist: no** | `resolvectl query <public name>`; the blocklist may not read hosting's settings (A23) |
| the router's public address when it is not on its own interface (a modem or another router in front, CGNAT) | no | seeing it means asking a site outside, which wick does not do for this |
| a public address that a router in front forwards to a device at home | no, unless it is the home's public address hosting knows | same |
| a name with no answer | yes: it is not fetched or sent, and the page now says so (new) | the look's empty answer |

The plain sentence is in `docs/manual/blocklist.md` (Lists of your own) and
`docs/manual/hosting.md` (Exactly what Apply does).

The plan line, before (DuckDNS; the same for every provider):

```text
curl --disable --config /etc/wick-hosting/ddns.curl --proto =https --tlsv1.2 --ipv4 --fail-with-body --silent --show-error --max-time 15 --create-dirs --output /var/lib/wick-hosting/ddns-answer.txt --write-out '%output{/var/lib/wick-hosting/ddns-status.txt}%{http_code}'
```

after:

```text
curl --disable --config /etc/wick-hosting/ddns.curl --proto =https --tlsv1.2 --ipv4 --resolve www.duckdns.org:443:192.0.2.11 --fail-with-body --silent --show-error --max-time 15 --create-dirs --output /var/lib/wick-hosting/ddns-answer.txt --write-out '%output{/var/lib/wick-hosting/ddns-status.txt}%{http_code}'
```

and a dyndns2 server of `127.0.0.1.nip.io` is refused at "Update server": "The update server
127.0.0.1.nip.io points at 127.0.0.1 (not on the internet): the provider's token is sent only
to an address on the internet, never to the router or a device at home." The blocklist's refusal
for a home network now reads "(on a network the router is on, 10.77.0.1/24)" instead of "(a home
network, ...)".

- Each request is pinned to an address of its own family (`--ipv4` with an A answer, `--ipv6`
  with an AAAA), and to the port the owner's own address names (443 otherwise).
- Nothing is written or sent before the server's name was looked up: the look runs with the
  saved settings, so a provider set now is updated at the next Apply (as a list of your own is
  fetched). The "Send an update now" help and the chapter say so.
- An own update address's server must be in small letters (a problem at the field): the pin
  names the server as written and must match what curl asks.

## K-82

Before (`nm_dnsmasq_curl.rs:18-22`): "holding the address (and, for deSEC, the user and token)"
and `... --tlsv1.2 --fail --silent ...`. After: "holding the address and, for every provider but
DuckDNS, `user = "<user>:<token>"`", and the command as `CURL_V4` runs it (`--ipv4 --resolve
<server>:<port>:<address> --fail-with-body`), the IPv6 one named in a line. The folder
(`/etc/wick-hosting`) was already right after the security lane's move.

## RUN-15, the blocklist's half

The summary's kept names are a `KeptName` whose comparisons (order and equality) bump a
thread-local counter compiled only in tests. The test reads 100,000 then 200,000 names under
`tailscale.com`: 4,067,850 then 8,828,344 comparisons (n log n, 2.17 times), bounded at 2.5
times. The square (a kept list searched again for every name), planted through `KeptName` to see
the test fail: 1,999,000 then 7,998,000 at 2,000 names (4 times). What it cannot see: work done
outside `KeptName` (a new scan over raw strings would not be counted). No test of this lane holds
a wall-clock bound.

## Decisions to propose

- **P-1. One check for every fetch root makes to a name** (`programs::fetch_pin::Near`): the
  router's addresses, every network it is on, the home's public address when known, and not on
  the internet; then `--resolve`. The gatekeeper's and any later fetch take it too.
- **P-2. A public name's update waits one look after its server is set**, as a list of your own
  does: nothing is written or sent before the name was checked.
- **P-3. A masked unit is the owner's word.** Install holds it and says so; only
  `--first-guard-on` unmasks, and only the guard. Amends A170 with b4-install's P-1.
- **P-4. A machine fact for the home's public address**: hosting could write what its public
  name points at (or the dyndns2 `good <address>` answer) to `/var/lib/wick-hosting/`, a file the
  blocklist may read (A23: jobs meet on the machine), so the blocklist refuses it too.

## Glossary rows added

**masked** (a unit), **pin** (a fetch): a new section at the end of `GLOSSARY.md`.

## Needs from others

1. **Lifecycle (`server/src/boot.rs`, `first_guard_held`).** Count the guard held when its unit
   is masked, too: `|| std::fs::read_link(install::UNITS[0].path).is_ok_and(|t| t == Path::new("/dev/null"))`
   (on the machine seam: a `Thing` for it, or a look). Install now removes the stale enable link,
   but an owner who masks after install and never runs it again still has `apply-kept` loading
   `first-guard.nft` at a boot with no kept table.
2. **README.md:173-176** (install, upgrade): after "...before it is replaced, and the plan says so
   first." add: "A unit you masked (`systemctl mask`) is left as it is and said so: install never
   writes, enables or starts it; `--first-guard-on` unmasks the first guard. Any other link there
   is said to differ, and the text it points at is kept as `.wick-old`."
3. **`docs/engineering/working.md`** (section 11, install): the same sentence.
4. **Schedules / the owner**: a schedule approved for the hosting update before this change no
   longer matches its command (`--resolve` and a pin, two more words) and must be approved again.
5. **`docs/engineering/concepts.md`** (free file): I added the row for `server/src/install/links.rs`
   the documents test requires.

## Seen for the architect

- `install.rs` is 1,440 lines with its tests; `look()`, the hands and the plan could follow
  `uninstall.rs` and `links.rs` into `install/`.
- `on_the_internet` lets 192.0.2/24, 198.51.100/24, 203.0.113/24 and 198.18/15 through (SEC's
  note); one rule for every fetch now lives in `fetch_pin`, so changing it is one place.

## What security should check again

- SEC-18 from the code: `look()` reads a link with `read_link`, opens its target only when it is
  a plain file of at most 1 MiB, and writes only through `RealHands::write` (rename over the link).
- K-85: `127.0.0.1.nip.io`, a name pointing into the uplink's network, and a dyndns2 server that
  answers with the public name's address, each refused at the field; the curl line holds
  `--resolve`. And whether `schedule::fits` takes the pinned command (the pin word is `?`).
- That the counter in `KeptName` is compiled only in tests (`#[cfg(test)]`).

## What the owner must try on Linux (SEC-18; nothing here ran with `--apply`)

```sh
# an installed board with the gatekeeper's rules applied and kept, reached at its console
sudo systemctl mask wick-first-guard.service   # if it says the file exists: sudo rm the unit first
sudo ./wickd install        # says "held ... masked by you: left as it is"; no start of the guard
sudo ./wickd install --apply
sudo nft list table inet wick_gatekeeper | head   # still your kept rules
ls -l /etc/systemd/system/wick-first-guard.service   # still -> /dev/null
ls /etc/systemd/system/sysinit.target.wants/          # no wick-first-guard.service
sudo systemctl link /opt/mine/wickd.service && sudo ./wickd install   # "a link to /opt/mine/wickd.service ... differs"
sudo ./wickd install --apply --first-guard-on   # unmask, then write, enable, start
```

## The gate

`scripts/check.sh` exit 0 at `f117cbb` (the last code commit, after merging `dev/firmware`
`3270f8a`): rustc 1.100.0, no local paths, fmt, clippy `-D warnings`, **2,170 tests passed**,
0 failed (1 ignored measurement), the structure test with no NEW, GREW or DONE; 0 strings naming
a home folder. Supply chain: NOT CHECKED (cargo-deny and cargo-audit are not installed).

Board binary (aarch64-unknown-linux-musl, the gate's flags): **8,484,800 bytes before**
(`1222865`), **8,518,448 after** (`f117cbb`, which also holds the machine lane's merge, so the
+33,648 is not all this lane's). Budget 12,000,000, under the 10,000,000 aim.
