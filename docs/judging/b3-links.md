# Builder record: links (names for services, and updates)

Lane: links. Branch `dev/b3-links`, cut from `dev/firmware` at `eb716bf`, `dev/firmware`
merged in at `c81df48` (the structure gate) before any code was written. Tickets, in order:
K-4, F-35, F-20.

| id | state | the test's name | commit | what changed |
|---|---|---|---|---|
| K-4 | fixed | `jobs::hosting::tests::a_service_may_not_take_a_name_the_owner_uses_for_the_routers_pages`, `jobs::hosting::nm_dnsmasq_curl::tests::a_name_wickds_pages_answer_to_is_refused` | `3070ba1` | hosting reads `/run/wick/admin-names` and refuses a service name equal to one, alone or under the local domain, with name lookup's sentence (A43) |
| F-35 | fixed | `jobs::software::apt::tests::the_switch_is_adopted_from_the_machine_and_nothing_changes_at_first_start`, `turning_security_fixes_off_writes_ubuntus_switch_file_and_undo_puts_it_back`, `turning_them_on_without_the_package_says_how_to_install_it`, `a_switch_file_nobody_could_read_is_not_changed`; `programs::apt::tests::the_switch_file_keeps_the_other_periodic_settings_and_nothing_else`, `the_package_is_installed_only_when_dpkg_says_ii`; `helper_content::tests::an_apt_file_holds_only_periodic_switches` | `6af0cd6`, `c3e0b14`, the heading fix after the merge | "Security fixes install by themselves": adopted at first start, written as Ubuntu's own `20auto-upgrades` through the helper (high impact, undo puts the file back), never an upgrade; a missing unattended-upgrades package is said with its install command |
| F-20 | fixed in part (IPv6 record, own update address, dyndns2; Cloudflare not done) | `jobs::hosting::nm_dnsmasq_curl::tests::an_ipv6_record_is_a_second_request_over_ipv6`, `duckdns_keeps_no_ipv6_record_and_says_why`, `a_dyndns2_server_is_asked_at_nic_update_with_the_token_as_the_password`, `an_own_update_address_carries_the_name_and_never_the_secret`, `after_an_answer_that_says_stop_the_same_request_is_not_sent_again`, `after_the_providers_trouble_wick_waits_before_it_asks_again`; `jobs::hosting::provider::tests::*` (5) | `669506c` | two more provider kinds (a dyndns2 server with a server field; the owner's own HTTPS update address with `{name}`), an IPv6 record as a second request over IPv6, every answer read into a sentence, no repeat after a stop answer, a wait after the provider's own trouble |

How each was seen failing: K-4 and F-35, the tests were written first and failed (K-4: the
check said nothing; F-35: five tests failed on the missing field). F-20, the tests were written
with the code; each was then seen failing by taking the code out (the stop check removed and
the IPv6 request turned off: seven tests failed), and passing with it.

## What each ticket does, briefly

- **K-4.** The rule lives in hosting's `is_an_admin_name` (two lines) until it moves beside
  `net::admin_names` (needs from others, 1). Hosting copies no more than that comparison.
- **F-35.** Settings gain `security_by_itself: Option<bool>` (stored; `None` = "as the router
  has it", only when the switch file could not be read at first start). The apt way adopts it
  from `20auto-upgrades`, so the first start changes nothing. A change writes the file whole
  (`programs::apt::auto_upgrades_text`: every other `APT::Periodic` number kept, anything else
  left out), only when the wanted state differs and the old file was read. On: both switches
  "1"; off: the security switch "0", the lists' switch as it was. Nothing is run: apt's daily
  timers read the file. `dpkg-query --show --showformat=${db:Status-Abbrev}
  unattended-upgrades` says whether the package is there; when it is not, the page draws a
  "needs something" row with `apt install unattended-upgrades` and turning the switch on is
  refused. The layouts need no new line: no layout lists software's fields, so every place that
  reaches the Software page (Tabs "Firmware Upgrade", Side menu "Attended Sysupgrade", Simple
  "Software and updates") draws the whole form with the switch.
- **F-20.** Provider kinds moved to `jobs/hosting/provider.rs` with the answer reader. Every
  kind shares one plan step (`update_step`) and one stop check (`stop_problems`); only
  `config_text` differs per kind. The IPv4 request now forces `--ipv4` and uses
  `--fail-with-body`; deSEC is told what to do with the other family each time (it deletes the
  AAAA record otherwise, and an IPv6 connection would have deleted the A record). The token is
  sent as the HTTP Basic password for every kind but DuckDNS (whose API takes it only in the
  address; the page says DuckDNS's logs may keep it).

## Not done, and why

- **Cloudflare** (F-20's last item): not small. Its API needs the record's id from one request,
  then the address written into a second (it does not read it from the connection), so it is
  neither one program call a step nor a request a schedule can repeat unchanged. Proposed
  ticket below (P-3).
- **Address places in the own update address** (`{ipv4}`, `{ipv6}`): not offered. A schedule's
  approval binds the curl file's content, so an address written into the request would stop
  the scheduled update each time the address changes. Only `{name}`; the provider takes the
  address from the request (`--ipv4` / `--ipv6`). Said in the chapter; P-2 would lift it.
- **An HTTP error without a dyndns2 word** (deSEC's 401 for a wrong token) fails the step and is
  journalled, but is not read as "stop": the status code is not kept. P-4.
- **IPv6 for DuckDNS**: refused with a sentence (DuckDNS needs the address written in).
- **parity.md** still says hosting does not refuse wickd's names (K-4) and lists two providers
  (F-20): not my file (needs from others, 2).

## Decisions to propose

- **P-1.** A job's switch for a setting the machine already has is adopted at first start and
  stored as `Option<bool>`; `None` (could not be read) shows "as the router has it" and is never
  written. (F-35; the same shape fits other OS switches.)
- **P-2.** A schedule approval may bind a written file by its shape with named places (an
  address) instead of its whole hash, so dynamic DNS can write the address into a request
  (would allow `{ipv4}`/`{ipv6}`, DuckDNS's IPv6, Cloudflare).
- **P-3.** Ticket: Cloudflare as a public-name provider (zone id and record id as settings, a
  token as a Bearer header in the 0600 curl file, one `PUT` a record), after P-2.
- **P-4.** Keep curl's HTTP status beside the answer (`--write-out "%output{<file>}%{http_code}"`,
  curl 8.3 or newer) so a 401 or 429 without a body word also stops repeats.
- **P-5.** The IPv4 request of every provider goes over IPv4 (`--ipv4`): a provider sets the
  record of the family the request came over, so an unforced request could set the wrong one.

## Glossary rows added

- **security fixes by themselves** (F-35), **dyndns2**, **update address** (F-20).

## Needs from others

1. **Name lookup lane** (`packages/router/src/net.rs`, `jobs/name_lookup/mod.rs`): add beside
   `admin_names` in `net.rs`:

   ```rust
   /// Is `name` (alone, or under the local `domain`) one of the names wickd's
   /// own pages answer to (architecture A43)?
   pub fn is_an_admin_name(admin_names: &[String], name: &str, domain: &str) -> bool {
       let with_domain = format!("{name}.{domain}").to_ascii_lowercase();
       admin_names.iter().any(|admin| admin.eq_ignore_ascii_case(name) || *admin == with_domain)
   }
   ```

   and in `jobs/name_lookup/mod.rs` replace the two lines before the problem (`let with_domain
   = ...; if seen.admin_names.iter().any(...)`) with `if crate::net::is_an_admin_name(&seen.admin_names,
   local.name.as_str(), &domain.to_string())`. Then hosting deletes its own copy and calls the
   same function (one line in `jobs/hosting/mod.rs`).
2. **Lead** (`docs/parity.md`, hosting "Status"): drop "A service name equal to a name wickd's
   pages answer to is not refused yet (open; name lookup refuses it, A43)"; say "public name over
   HTTPS (DuckDNS, deSEC, any dyndns2 server, an own HTTPS update address; an IPv6 record over
   IPv6)". `docs/board/features.md` 5.18 and 8.23 and `docs/dropin/dd-wrt.md` 8.2 #81 to match.
3. **Lead** (`CHANGELOG.md`, Unreleased): the switch for security fixes; the new public-name
   providers and the IPv6 record; a service name the admin pages answer to is refused.

## For security to check again

- `server/src/helper_content.rs`: new arm `path.starts_with("/etc/apt/")` → `apt_problem`: an apt
  file may hold only `//` comments and `APT::Periodic::<letters, digits, ->` `"<1 to 6 digits>";`
  lines (`programs::apt::is_periodic`); `#` lines are refused (apt reads `#include`, `#clear`).
  Test `an_apt_file_holds_only_periodic_switches`.
- `server/systemd/wick-helper.service`: `/etc/apt/apt.conf.d` added to `ReadWritePaths=` and the
  `mkdir -p` line. The only file declared there is `/etc/apt/apt.conf.d/20auto-upgrades`
  (software's apt way, rated high).
- New reads: `dpkg-query --show --showformat=${db:Status-Abbrev} unattended-upgrades` (software);
  `/run/wick/admin-names`, `/var/lib/wick-hosting/ddns6-answer.txt`, `stat --format=%Y` of the
  two answer files, `date -u` (hosting).
- New writes and runs (hosting): `/etc/wick/hosting/ddns6.curl` (0600, holds the token); `curl`
  allowances now `--ipv4` / `--ipv6` and `--fail-with-body` (was `--fail`). The update address
  and user name are checked types that cannot hold a quote, backslash, space, `#`, `[ ] { }`
  (beyond the one `{name}`), `user:pw@`, or a secret-named query key; the token in the address
  is refused without repeating it.

## Seen for other lanes or the architect

- `jobs/software/mod.rs` still names the registry (a known row, "pinned: O26").
- `jobs/hosting/mod.rs` `draw_page` was a known row (112 lines, ARCH-15); the public-name card
  is now its own function, so the row is deleted from `KNOWN` (the gate asks it).

## The gate

`dev/firmware` merged in twice (`c81df48`, then `c74dc8f`; `docs/engineering/concepts.md` made
again on the merge, and `docs/lifecycle.md`'s job-by-step table made again because software's
check now sits in `Job::check`). `scripts/check.sh` exits 0 on the last code commit: format,
clippy, 1,972 tests passed and none failed, the structure test (lines written twice: 500, at the
limit; hosting's `draw_page` row deleted), the board binary 8,266,520 bytes (before: 8,101,352
at `eb716bf`; the difference includes what the two merges of `dev/firmware` brought).
`cargo deny` and `cargo audit` NOT CHECKED (not installed here).
