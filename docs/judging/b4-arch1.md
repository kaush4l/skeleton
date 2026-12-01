# Board wave 2: ARCH-1 builder (one module finds the inside networks)

Builder: lane `arch1`, worktree `wick-router-s9`, branch `dev/b4-arch1`, from `dev/firmware`
`5b75f6d`; merged `dev/firmware` `cdd89bc` (shield's second round, the documents lane, the
planner's board) before the blocklist's file and the gate. Order as the planner's section 2 says:
ARCH-18's two pairs, then ARCH-1 one job folder a commit, then UI-14, then the merge, the
blocklist and the move of the finders' bodies. Nothing ran on the board; the simulated server was
not started (every change is a path, and the tests drive each job as the server does).

## Tickets

| id | state | the test's name | commit | what changed, in one line |
|---|---|---|---|---|
| ARCH-18 (home network pair) | fixed | the structure test (lines written twice) | `f51c568` | routed's reads and changes are nm_bridge's `READS` and `CHANGES` plus forwarding, joined by `programs::join` |
| ARCH-18 (name lookup pair) | fixed | the structure test (lines written twice) | `abbc38b` | `Own` and the eleven dnsmasq changes both ways make live in `dnsmasq_common.rs` |
| ARCH-1 | fixed | `networks::tests::no_job_names_an_inside_network_in_its_production_code` (and four more in `networks.rs`, one in `gatekeeper/nftables.rs`) | `7424567` to `103464f` (16 commits) | new `packages/router/src/networks.rs`; fourteen job folders ask it; the finders left `programs/dnsmasq.rs` and `nmcli.rs`, `GUEST_BRIDGE` left `hostapd.rs` |
| UI-14 (the gatekeeper's two words) | fixed | none (a heading; no test names it) | `da65282` | "Shields" is "Spoofing guards" on the card's heading and in the line that points at it; anchor stays `#shields`; one glossary row |

### ARCH-18

`programs::join` (added lines in `programs/mod.rs`) builds a way's `reads` or `changes` from parts in
order, at compile time; a wrong length stops the build. Every list keeps its items and its order, so
the declarations, the concept index and every plan are the same. **Lines written twice: 500 before,
400 after** (the two pairs). Roads-and-pairs' two pairs are not touched.

### ARCH-1

- **The test**, written first: it reads every job's production code (past a one-line
  `#[cfg(test)] mod x;`, which the registry's test of the same shape stops at: `address_pool`,
  `uplink`, `tunnel` hide production code below one) and fails on `"br-wick"`, `"br-guest"`,
  `"wick-lan"`, `HOME_BRIDGE`, `HOME_PROFILE` or `GUEST_BRIDGE`. **Before: 21 places in 13 files
  (11 of them the ticket's `"br-wick"` or `HOME_BRIDGE`). After: 0.** While the sweep ran, the
  folders not reached were listed in the test (rustfmt put the list on one line, so eight commits
  did not take their name out; `3799c96` mends it; every folder was swept).
- **The module** (the architect's P-2): `MAIN` (`home`, `wick-lan`, `br-wick`) and `GUEST`
  (`guest`, `wick-net-guest`, `br-guest`) as `NetworkNames`; `name_of` (a zone's name from a
  bridge); `OtherNetwork`, `READ_NETWORK_LIST`, `other_networks_look`, `see_other_networks`,
  `network_profiles`, `inside_bridges`, `restart_every_network`, `restart_networks`,
  `networks_words`, `restart_sentence`, `some_networks_words`. `HOME_PROFILE` and `HOME_BRIDGE`
  keep their values in `programs/nmcli.rs`, because programs (nmcli's own allowance, dnsmasq's
  `SharedHome` and the pool's unit) need them and may not name a module above them; `MAIN` reads
  them. `programs/dnsmasq.rs` keeps dnsmasq's own: leases, hosts, the shared folders, `SharedHome`.
- **Two answers to "which bridges are inside"** are one: `name_lookup/forced.rs`'s
  `inside_bridges` is gone, and the blocklist's hands to `networks::inside_bridges` (the same list:
  home first, then each other bridge once). Address sharing's `dev == "br-wick"` asks `MAIN`.
- **The first and fallback guards** are fixed files the install ships, mirrored in
  `server/systemd/`, so `br-wick` stays written in them; a new test ties every bridge they name, and
  the phrase the gatekeeper page repeats, to `networks::MAIN`. The gatekeeper page's three
  sentences that say `br-wick` keep their words: written with `format!` they grow `fields` (205 to
  208) and the file (1,763 to 1,770), which `KNOWN` holds.
- **Plans' text: unchanged.** No recording in `packages/router/fixtures/` changed; the concept index
  and the lifecycle tables came out the same when made again after the last merge (no diff).
- **Not done**: the ticket's second check, "one synthetic board with three networks on which every
  per-network page lists three". The module's tests use two (home and guest, from
  `dnsmasq::with_guest_network`) and three for `inside_bridges`. A three-network board for every
  page waits for ARCH-4 (a module for the board in a test). `with_guest_network` stays in
  `programs/dnsmasq.rs` (test code; the blocklist, access rules, IPv6, name lookup and
  `dnsmasq_conf.rs` call it); it belongs in that module. The four structs of "a network as it runs"
  (`OtherNetwork`, `home_network::NetworkSeen`, `address_pool::OtherPool`, a zone's members) are not
  joined: that is story N4's per-network card, not a move.

### Moved names (rule 3), every line outside the fourteen folders that changed with them

- `packages/router/src/lib.rs`: `pub mod networks;` and its line in the reading order (added).
- `packages/router/src/programs/mod.rs`: `join` (added).
- `packages/router/src/programs/nmcli.rs`: `network_profiles` moved out; its test calls
  `crate::networks::network_profiles`.
- `packages/router/src/programs/dnsmasq.rs`: the finders moved out with their three tests;
  `with_guest_network` asks `nmcli::list()` (it asked `other_networks_look()`).
- `packages/router/src/programs/hostapd.rs`: `GUEST_BRIDGE` moved out.

Left as they are, outside the ticket's check and in other lanes' files: the server's own names for
the bridge (`server/src/config.rs`, `install.rs`, the help text in `cli.rs`), and
`dnsmasq::DEFAULT_PROFILE`, which `jobs/hosting/` (security's) also reads.

## Decisions to propose

- **The architect's P-2** as built: the inside networks are found in `packages/router/src/networks.rs`;
  a job never spells a network's profile or bridge (the test above). The values of the main
  network's names stay in `programs/nmcli.rs` because programs need them.
- **The architect's P-1** is not built here (a network is a row each job keeps): nothing in this
  sweep needed it.
- **P-a** (small): a way's allowances may be joined from shared parts with `programs::join`; the
  shared part lives in the layer below both ways.

## Glossary rows added

- **spoofing guards** (UI-14).

## Needs from others

- **documents lane**, `docs/manual/gatekeeper.md` 85 and 428: "**Shields**" becomes "**Spoofing
  guards**" (UI-14).
- **the lead**, `docs/architecture.md` A33: `programs::hostapd::GUEST_BRIDGE` is now
  `networks::GUEST`; the inside networks' names and finders are named once in
  `packages/router/src/networks.rs` (A33 amended, or a new row for the architect's P-2).
- **the ux lane** (rest of UI-14): `packages/router/layouts/simple.json` 79 and
  `server/src/lifecycle.rs` 1051, as `docs/judging/b1-ux.md` "Needs from others" 6 says; not
  in this lane.

## Seen for other lanes or the architect

- Tickets waiting in these folders: none is made harder. **NET-24** (a network behind a home device)
  is a little easier: the gatekeeper's adoption and the networks it serves now come from one
  module. NET-26, NET-27, NET-29, NET-30, BB-17, K-66, K-50, NET-15, K-54, K-30 are untouched.
- The registry's `no_job_imports_another_job_in_its_production_code` stops at the first
  `#[cfg(test)]`, so three jobs' production code below a `#[cfg(test)] mod x;` is not read;
  `networks.rs`'s `production_lines` reads past it.
- `access_rules/nftables.rs`, `name_lookup/dnsmasq_common.rs`, `blocklist/dnsmasq_hosts.rs` bind a
  local `networks` (the words) beside the module `networks`; it compiles (paths resolve to the
  module), but a reader may stumble: `words` would be the plainer name.

## The gate

`scripts/check.sh` on the last code commit, after merging `dev/firmware` `cdd89bc`: exit 0; every step passed (compiler, no local paths, no merge leftovers, formatting, lints, 2,040 tests passed and 1 ignored, the board binary); step 5, supply chain, NOT CHECKED: cargo-deny and cargo-audit are not installed here.

Structure (the nine numbers, findings per rule, and lines written twice), before (`5b75f6d`) and
after: function length 11 and 11; file length 3 and 3; nesting 9 and 9; modules in a circle 1 (26)
and 1 (26); two steps 1 and 1; **lines written twice 500 and 400**; way order 11 and 11; layer
crossings 20 and 20; driven from outside 11 and 11. No `KNOWN` row was mended (none of them was in
these tickets), none added, no limit changed.

Board binary (aarch64-unknown-linux-musl): **8,316,072 bytes before** (`cdd89bc`, the
`dev/firmware` merged), **8,316,472 after** (+400). Budget 12,000,000, under the 10,000,000 note.
