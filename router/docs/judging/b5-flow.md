# Builder record: b5-flow (the backup job and the importers, second round)

Branch `dev/b5-flow`, from `dev/firmware` `73c0ebd`, `dev/firmware` (`55e2cba`) merged in once
before the gate. Port 8276, simulated machine only, settings under `scratchpad/board/flow2/`;
the one server started was stopped by its PID.

## Tickets

| id | state | the test | commit | what changed |
|---|---|---|---|---|
| UI-29 | fixed (by the words, not the rating) | `backup::gpg::tests::a_sealed_backup_says_why_it_is_high_impact_beside_saying_nothing_in_use_changes` | `a8f7a89` | sealing stays high impact; its step's notice now says both halves: nothing in use changes, but the copy holds every secret, which is why it asks for the password again and an agent's waits |
| NET-25 | fixed in the importer; the page's half is a need (below) | `dropin::dd_wrt::tests::a_pool_is_checked_against_dd_wrts_home_network_and_comes_after_its_plan`, `…::on_this_routers_forms_the_pool_waits_for_the_home_network_plan`, `dropin::tests::a_part_after_another_jobs_plan_waits_only_while_that_plan_changes_something` | `da2cb90`, `02af40f` | the pool is checked against DD-WRT's own LAN (before its first host, past its last, over the router: left out with why); the pool and the doors **come after** the Home network plan (`JobImport::after`, `fit_after`): while that plan changes the home network they propose nothing and say "ready after the Home network plan … 192.168.50.1/24", never today's 10.77.0.1/24 |
| K-43 | fixed | `dropin::dd_wrt::tests::doors_come_across_with_their_senders_and_a_switched_off_one_does_not`, `…::the_wifi_country_comes_across_as_two_letters_to_change_on_its_own`, `dropin::tests::a_setting_that_changes_on_its_own_is_proposed_alone_and_the_rest_wait`, `dropin::countries::tests::*` | `da2cb90` | `forward_spec`'s `<senders` become the door's senders column; `wlan0_regdomain` (a country's name) becomes two letters, proposed alone, the rest of the Wi-Fi waiting in one line |
| K-46 | fixed | `backup::tests::a_bad_paste_is_answered_with_one_problem` | `3d64898`, `ac307a5` | a paste that is not a backup gets one problem (what is wrong with it); an empty box still gets its own |
| UI-25's sentence | already done at a merge | - | - | left as it is, as the brief says |
| F-61 | first part built | `dropin::uci::tests::*` (2), `dropin::openwrt::tests::*` (6) | `502fe8b`, `02af40f` | a reader for `uci export` text and a mapping into the same `Import` as DD-WRT's: name and time zone, home network, pool and fixed addresses, the access point (country on its own), DHCP/fixed/PPPoE uplinks, doors with senders. No page yet (need below) |

Every mend was seen failing first: UI-29 and K-46 by their tests on the old code; NET-25 and
K-43 by running the new tests with each production change taken back out (4 of 31 failed, then
the doors-after line alone); the `fit`/`fit_after` tests did not build without the new types.
F-61 is a feature: its tests were written with it.

### UI-29: what each backup act does, and its rating

- **Making a sealed backup (gpg way): high.** It changes nothing anyone uses, but it writes every
  secret (Wi-Fi passwords, the PPPoE login, tokens) into a copy readable by whoever knows a
  passphrase the proposer chose. Rated low, an agent with apply scope could take every secret
  without the owner (round-3 WB3-04, A108, Critical). So the ticket's smallest fix (low) was
  not taken; the words now follow the rating. The generic sentence "could cut someone off or
  open the router up" is core's and the server's (`Impact::says`, `pages.rs:1244`): see P-2.
- **A plain backup: low** (no secret in it). **Adding a pasted copy: low** (a file in the
  backups folder; it runs nothing). **Opening, closing, forgetting: low** (the private staging
  folder and the waiting room only). **Restoring (bringing one back): low** as an act, because it
  only leaves each job's settings waiting; each job's own plan then carries its own rating
  (changing the Wi-Fi or the firewall that way is high).
- **What an agent may do alone:** a plain backup, add a pasted copy, open, close, restore into
  the waiting room, forget. It may not seal a copy, nor put restored settings in place where
  that job's plan is high, without the owner's approval.

### What the importer now reads that it did not

| Name | What it means | Where read |
|---|---|---|
| `forward_spec`, the part after `<` | the source DD-WRT gives the firewall for that door (one address or network) | DD-WRT `services/networking/generic/firewall.c`, `parse_spec_forward` / `create_spec_forward` (seventh field to the source match) |
| `wlan0_regdomain` | the country for every radio, by name in capitals with `_` (default `UNITED_STATES`), turned into two letters for hostapd | DD-WRT `services/networking/wifi/mac80211.c`, `madwifi.c`; the lookup in `libutils/libwireless/country.c` |
| (OpenWrt) `system`, `network.lan`/`wan`, `dhcp`/`host`, `wifi-device`/`wifi-iface`, `redirect` options | as in `docs/dropin/openwrt.md` | OpenWrt `config_generate`, netifd `proto.c`, `dnsmasq.init`, `ipcalc.sh`, the wifi-scripts' schemas and `iface.uc`, `ppp.sh`, firewall4 `fw4.uc`, uci `file.c` |

All read on GitHub's copies (`mirror/dd-wrt`, `openwrt/*`) on 2026-12-01, for facts only;
nothing copied (openwrt.org refused automated reading). The country table is made from the time
zone database's `iso3166.tab` (public domain) plus eleven DD-WRT spellings that differ. Tests
use hand-written `nvram show` lines and `uci` text; no real router's recording was used.

### Checked in the running program (simulated, port 8276, `--dev`, MCP `import_dd_wrt`)

Eleven hand-written lines (LAN 192.168.50.1/24, pool 100+50, a door with senders, a 5 GHz
network with `wlan0_regdomain=GERMANY`): the Wi-Fi plan is the country alone (DE, ready, high
impact) and its other five names are one left-out line "these wait: the country changes first";
the door is `cam tcp 554 192.168.50.52 198.51.100.0/24`. The pool and the door still show
today's-network problems there, because the server calls `fit`, not `fit_after` (need 1). That
run is also why the doors were added to "comes after" (`02af40f`).

## Decisions to propose

- **P-1** An import's parts are ordered: a part read against another job's imported value comes
  after that job's plan (`dropin::After`), and a setting a job takes only on its own is proposed
  alone (`Setting::on_its_own`). Both say "bring the file again after keeping it"; nothing is
  checked against a network the router does not have yet.
- **P-2** A plan's re-auth and approval sentence names the high change's own reason (its
  declared `does`) instead of the one generic "could cut someone off or open the router up":
  sealing a backup is high for disclosure, not for cutting anyone off.

## Glossary rows added

**comes after** (an imported part), **uci text**.

## Needs from others

1. **steady, `server/src/dropin.rs` `import`** (NET-25's page half): before the loop
   `let mut changed = std::collections::BTreeSet::new();`, and `let fit = job.fit(&fields);`
   becomes `let fit = job.fit_after(&fields, &mut changed);`. Nothing else: a waiting part
   comes back with no `typed` (so no plan) and its reason in `refused`, which the page already
   lists. The check: the four nvram lines of NET-25 show the pool as "ready after the Home
   network plan … 192.168.50.1/24" and no problem naming 10.77.0.1/24.
2. **steady, the server** (F-61's page): a route `/import/openwrt` with a text box, reading with
   `wick_router::dropin::openwrt::import(&text)`; `dropin::import` today takes an `&Nvram` and
   calls `dd_wrt::import` itself, so it needs to take an `Import` (and a firmware word for its
   journal line) to serve both; an MCP tool `import_openwrt` beside `import_dd_wrt` (scope
   plan). Then the one line under "Not yet on a page" in `docs/dropin/openwrt.md` goes.
3. **core / steady, `core/src/declare.rs` `Impact::says` and `server/src/pages.rs:1244`**
   (P-2): if agreed, name the step's high change (`Change::does`) in the re-auth sentence.

## Seen for other lanes or the architect

- **A circle in a renumbering import.** On the simulated board the Home network plan is refused
  because today's pool holds a fixed address (10.77.0.150) outside the new network, while the
  pool's new range can be checked only after the Home network plan is kept. A person must first
  clear today's fixed addresses by hand. Moving the home network and its pool together is one
  handover across two jobs; that is the architect's (ARCH-6 touches these folders next).
- `server/src/dropin.rs` would be simpler as "an `Import` in, plans out", firmware-neutral;
  ARCH-6 is the place.

## The gate

`scripts/check.sh` exits 0 on `5483710` (this branch with `dev/firmware` `55e2cba` merged):
formatting, `clippy -D warnings`, tests core 142, router package 1,505 (1 ignored), concepts and
docs 19, wickd 488, the rest 5; the structure gate's copied lines 356 of 500; supply chain NOT
CHECKED (cargo-deny and cargo-audit are not installed).

Board binary: **8,470,976 bytes** at the branch point (`73c0ebd`), **8,498,256 bytes** after
(with `dev/firmware`'s newer lanes merged, so not all of the 27,280 bytes are this lane's; the
country table is about 3.5 KB and the OpenWrt reader the larger part). Budget 12,000,000, aim
10,000,000.
