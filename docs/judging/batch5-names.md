# Batch 5, names builder: the handover seam, name lookup, tunnel

Branch `dev/parity-5` from `a647d4d`, worktree `wick-router-p5`. Owner of `jobs/name_lookup/`,
`jobs/tunnel/`, `concept.rs` and `core/src/job.rs` (the handover seam),
`programs/{resolvectl,tailscale}.rs` and new readers. Nothing was run on the board; every
"built" below is on the code, tested against the board's recordings and the simulated machine.

## 0. The handover seam (open item O6, decision A31)

Before: switching a job from one way to another was refused everywhere (`NO_SWITCH`).

After: a job may move between two ways in **one plan** when both take part.

**Interface** (`core/src/job.rs`, trait `Way`), three items, all with defaults:

| Item | Meaning |
|---|---|
| `const HANDOVER: bool` | the way takes part (default `false`) |
| `fn stop(settings, own, seen, facts) -> Vec<Step>` | the old way's steps that take its own work off the machine (built from what it saw, so undo is exact); work both ways share is left to the new way |
| `fn start(old, new, own, seen, facts) -> Plan` | the new way's steps; default its usual `plan`, which compares the wanted settings with the machine and so starts from whatever the old way left |

Plus one general hook found on the way: `fn make(own, facts)` (fill in what the way makes for
the owner's new entries from what it read, after `take`, before the checks; used by the tunnel
for a new end's public key; default nothing).

**Implementation** (deep, behind that interface):

- `Concept` (`packages/router/src/concept.rs`): looks beside the active way through every way it
  may hand over to (questions already asked are answered from the active way's answers, so the
  board is asked once); draws a `Way` choice (advanced) only when a handover is offered; a
  `way=<other>` proposal takes the job's changes and checks with what the new way saw, adopts
  the new way's own settings from its look, takes the owner's changes to them, runs its checks,
  then `Proposal::handover`; a kept handover's settings load and the next look checks the
  machine; when the file names a way that does not run, only a handover to the way that runs is
  planned. Ways that do not both hand over keep A31's refusal word for word.
- `Proposal::handover` (`core/src/job.rs`): old way's stop steps first, each marked with the old
  way (`Step::way`, `core/src/plan.rs`, set only by core) and named "Old way (…)", then the new
  way's start, "New way (…)"; each half checked and rated against its own declaration. Always
  high impact (the way choice is an advanced field, so an agent's waits for the owner).
- Applier (`packages/router/src/applier.rs`): a marked step runs, is undone and is recovered
  after a crash with its own way's declaration; the pending record keeps the way id beside the
  step (`DoneStep::way`, serde default, so old records still read) and `recover` finds every
  way again or moves the record aside. So the machine and the root helper check every command
  against the way that wrote it; no pseudo-way, no joint declaration.
- Users: name lookup (plain ↔ DNS over TLS) and tunnel (WireGuard ↔ Tailscale).

Tests (through the concept holder and the applier): `concept::tests::`
`ways_that_both_hand_over_offer_a_way_choice_under_advanced_details`,
`choosing_the_other_way_is_one_high_impact_plan_the_old_ways_stop_then_the_new_ways_start`,
`the_new_ways_own_fields_and_checks_apply_to_a_handover`,
`looking_also_looks_through_the_way_the_job_may_be_handed_to_asking_each_question_once`,
`a_kept_handover_loads_and_the_next_look_checks_the_machine`,
`when_the_named_way_does_not_run_only_a_handover_to_the_way_that_runs_is_planned`,
`a_way_the_job_cannot_be_handed_to_is_refused_with_the_reason`; `job::tests::`
`a_handover_runs_the_old_ways_steps_as_the_old_way_and_checks_each_half_against_its_own_declaration`;
`applier::tests::a_handover_runs_and_undoes_each_step_with_its_own_ways_declaration`,
`after_a_crash_a_handover_is_undone_with_both_ways_found_again`.

Documented in `docs/writing-a-job.md` section 15.9 (rewritten), with one sentence each in
sections 2 and 12 that contradicted it.

## 1. Checklist rows

| # | Feature | Before | After | Where | Tests |
|---|---|---|---|---|---|
| 54 | WireGuard server for phones | partial: no pre-shared keys; WireGuard not choosable on the board (Tailscale is adopted, A31) | **built**: `psk` on an end (32 random bytes, only in the 0600 profile, `preshared-key-flags=0`, hidden in every plan); WireGuard taken over from Tailscale by a handover plan (Tailscale's stop is empty: it keeps running, it may carry the owner's way in); handing back takes `wg0` down and keeps its keys. NW-01 (shared mode's table refuses tunnel → home) is the home network's, unchanged and still said | `tunnel/wireguard_nm.rs`, `tunnel/keys.rs` `PresharedKey`, `tunnel/tailscale.rs` `stop` | `a_kept_pre_shared_key_is_read_back_and_written_again_unchanged`, `on_the_recorded_board_wireguard_takes_over_from_tailscale_which_keeps_running`, `handing_back_to_tailscale_takes_the_tunnel_down_as_this_way_and_keeps_its_keys` |
| 58 | Peer config, QR code, pre-shared key | missing | **built**: `phone new 10.8.0.2/32` makes the end's key pair and pre-shared key from 64 fresh random bytes (`od -N 64`); `Way::make` records only its public key; the plan writes its wg-quick config once, 0600, to `/run/wick-tunnel/new-end.conf` (memory only; undo removes it); wickd's own card and `/tunnel/new-end` show it once, owner only, after the password unless the login is fresh (C-12), never before Keep, as text and an inline SVG QR code, `Cache-Control: no-store`, then remove it through the root helper and journal that it was shown (J-01). An agent never sees it (no token reaches the route; the job page names the end only) | `tunnel/new_end.rs`, `tunnel/wireguard_nm.rs` `make`, `check_new_end`, `new_end_config`; `server/src/new_end.rs`; `core/src/job.rs` `WickdCard::NewTunnelEnd` | `a_new_end_gets_its_keys_and_a_pre_shared_key_made_here_and_its_config_once_with_no_secret_shown`, `a_new_end_needs_where_to_find_the_router_one_address_in_the_tunnel_and_comes_one_at_a_time`, `new_end::tests::*`, `handler_tests::a_new_tunnel_ends_config_is_shown_once_to_the_owner_with_its_qr_code_and_then_removed` |
| 61 | DNS over TLS usable on the board | partial (could not be chosen, O6) | **built**: on the board (plain way) choosing systemd-resolved under Way is one handover plan; handing back stops resolved's drop-in and trust anchors as the DoT way, then writes the plain servers | `name_lookup/upstream.rs`, `resolved_dot.rs` `stop` | `on_the_recorded_board_dns_over_tls_is_one_handover_plan_that_applies_and_undoes`, `handing_back_to_plain_dns_stops_dns_over_tls_as_this_way_then_starts_the_plain_way` |
| 62 | DNS over HTTPS | missing | **designed only, with the reason**: neither dnsmasq nor systemd-resolved speaks it; a third way with a declared need (`dnscrypt-proxy`, `apt install dnscrypt-proxy`, loopback, dnsmasq `server=127.0.2.1`) is designed in the guide and the page's "Not here" card; DNS over TLS already hides the questions on the path with what the board has; DoH helps only where 853 is blocked | `docs/manual/name-lookup.md` "DNS over HTTPS: designed, not built"; `name_lookup/mod.rs` `not_here` | (none: not built) |
| 66 | DNSSEC validation | missing | **built**: plain way: dnsmasq `dnssec` + `trust-anchor=` for the root's KSK-2017 (20326) and KSK-2024 (38696), checked on IANA's root-anchors.xml 2026-12-01; only when `dnsmasq --version` lists DNSSEC (2.90 on the board does: new reader and recording) and servers are chosen. DoT way: resolved `DNSSEC=yes` with `/etc/dnssec-trust-anchors.d/wick.positive` (systemd 255's built-in anchor predates 38696). Both wait for a set clock and write NW-14's time servers by address (now shared by both ways, removed when nothing needs them). Per-domain servers are not validated (dnsmasq(8)), said on the page | `name_lookup/dnsmasq_common.rs` `ROOT_ANCHORS`, `dnssec_lines`, `clock_steps`, `dnssec_build_problem`; `programs/dnsmasq_build.rs` | `dnssec_adds_the_root_keys_and_the_clocks_way_out_and_needs_servers_and_a_dnsmasq_built_with_it`, `dnssec_through_resolved_writes_dnssec_yes_and_both_root_keys`, `the_boards_dnsmasq_is_2_90_and_was_built_with_dnssec` |
| 67 | Forced DNS redirect | missing | **built**: name lookup's own `table inet wick_names` (A22): `prerouting` nat at `dstnat`, home bridge, IPv4 UDP/TCP 53 not addressed to the router → `redirect to :53`; optional `forward` reject of TCP 853 (DoT) and UDP 853 (DoQ); checked with `nft -c -f`, loaded with `nft -f`, put back at boot before the network (`AtRestart::FirewallTable`); `local=/use-application-dns.net/` tells Firefox to leave its own DoH off. Honest notes: DoH on 443 cannot be caught; IPv6 is not redirected (the board's name server is not known to answer on a redirect's IPv6 address) | `name_lookup/forced.rs` | `forced_dns_loads_its_own_table_for_the_home_bridge_and_tells_firefox`, `forced::tests::*` |
| 68 | Per-domain servers | missing | **built**: `server=/domain/address` in the drop-in both ways write (plain DNS even with DoT); whole top-level domains (but `internal`), the local domain and repeats refused; a note when rebinding protection would drop its private answers | `name_lookup/mod.rs` `DomainServer`, `check_domain_servers`; `dnsmasq_common.rs` | `a_server_for_one_domain_reads_back_and_never_takes_a_whole_top_level_domain_or_the_local_one`, `servers_for_one_domain_and_the_firefox_signal_are_written_for_both_ways_and_read_back` |

Layouts: DD-WRT "Port Setup: Forced DNS Redirection" → `forced-dns` (fields `forced_dns`,
`refuse_dns_over_tls`), "Split DNS" → `forwards` (`domain_servers`), old names for the new fields;
LuCI "HTTPS DNS Proxy" → `doh` (the "Not here" card), old names "Forwards", "DNSSEC". Guides:
`docs/manual/name-lookup.md`, `docs/manual/tunnel.md` (kid and expert level, sources by section).
`docs/parity.md`: the two status lines, the place rows, and a batch-5 table under 3.3.

## 2. Findings

| ID | State | Where | Tests |
|---|---|---|---|
| O6 (switching ways) | **closed for two jobs**: handover plans written; the seam is generic, other jobs plug in | `concept.rs`, `job.rs`, `applier.rs` | section 0 |
| NW-14 (DoT clock lock-out) | extended: the time servers by address are now shared by both ways and written for DNSSEC too; removed when neither is on; file renamed `wick-name-lookup.conf` (never applied anywhere yet) | `dnsmasq_common.rs` `clock_steps` | `dnssec_adds_…`, `handing_back_to_plain_dns_…` |
| J-01 (keys shown once) | met for router-made ends: shown once, behind re-authentication, not stored | `server/src/new_end.rs` | handler test above |
| NW-01 | not mine (home network's shared mode); still said by plan and page | — | — |

## 3. Decisions to record, glossary rows, needs from others

**Proposed decisions** (for `docs/architecture.md`, which I did not edit):

- **A67 Handover plans** (amends A31, closes O6 for jobs whose ways take part): `Way::HANDOVER`,
  `Way::stop`, `Way::start`; one plan, old way's stop then new way's start, each step run, undone
  and recovered with its own way's declaration (`Step::way`, `DoneStep::way`); always high impact;
  the concept looks beside the active way; a kept handover's file loads and the next look checks
  the machine. Code: `core/src/job.rs` `Proposal::handover`; `concept.rs` `propose_handover`;
  `applier.rs` `run_step`, `recover`.
- **A68 `Way::make`**: a way fills in what it makes for the owner's new entries from what it read
  (a public key), after `take`; the secret half never enters settings and the plan makes it again
  from the same facts.
- **A69 Forced DNS is name lookup's own table**, `inet wick_names`, IPv4 only until the board
  shows its name server on IPv6; DoH cannot be caught by port (said on the page).
- **A70 DNSSEC by the way's own validator, wick writes the root's trust anchors** (IANA's 20326
  and 38696, kept beside each other until IANA ends one), only with a set clock and the clock's
  time servers by address.
- **A71 One-time secrets are wickd's to show** (`WickdCard::NewTunnelEnd`): written by a plan,
  0600, under `/run`; shown once by wickd after re-authentication, never before Keep, never to an
  agent; removed through the root helper with the writing way's declaration; journaled without
  the secret.
- **A13 amendment**: the router package adds `qrcode =0.15.0` (kennytm/qrcode-rust, MIT OR
  Apache-2.0, the most used Rust QR encoder; default features off, `svg` only; no further crate).

**Glossary rows proposed**

| Plain word | Expert term | Meaning |
|---|---|---|
| **handover** | way switch with a joint plan | One plan that moves a job from the way in use to another: the old way's **stop** steps, then the new way's **start**; undone whole without Keep. Offered only between ways that both take part (`Way::HANDOVER`). |
| **old way / new way** | — | The two ways of a handover; each step says which, and runs with that way's declaration. |
| **forced DNS** | DNS redirect (DNAT to :53) | Home devices' name questions to other servers are answered by the router. |
| **trust anchor** | DNSSEC trust anchor (DS of the root KSK) | The root zone's keys every signature chains up to: 20326 and 38696. |
| **pre-shared key** | WireGuard PresharedKey | A 32-byte secret one pair of tunnel ends share, mixed into the handshake. |
| **new end** | router-generated peer | A tunnel end whose keys the router makes; its config is shown once. |
| **one-time config** | ephemeral peer config | A new end's config, kept in memory until shown once after the password. |

The glossary's **way** row ("switching ways is not offered until handover plans exist") needs
the same amendment as A31.

**Needs from others**

- **lan builder**: the address pool's `nm-shared` ↔ `dnsmasq` can plug in now: `HANDOVER = true`
  on both, `stop` on each (nm-shared: the profile out of shared mode; dnsmasq: its unit stopped
  and disabled), `start` only if the dnsmasq way must plan as if NetworkManager's dnsmasq had
  stopped. A `### Way` heading in the guide. `programs/dnsmasq.rs` may absorb
  `programs/dnsmasq_build.rs` (`dnsmasq --version`) later.
- **services builder (backup)**: `jobs/backup/restored.rs` refuses restored settings naming
  another way ("Switching ways is not written yet"); where the job offers a handover, it can now
  fill `way=<restored>` into the form instead.
- **firewall builder**: forced DNS turns home questions into local input on port 53; the
  gatekeeper's input chain must keep accepting DNS from home (it does on this branch's base).
- **integrator**: `server/systemd/wick-helper.service`: two folders added on the two long lines
  (`/etc/dnssec-trust-anchors.d`, `/run/wick-tunnel`); merge them with others' additions (the
  helper test checks). Files outside my list that I changed, each minimally: `core/src/plan.rs`
  (`Step::way`), `core/src/screen.rs` (the ways card's sentence), `packages/router/src/applier.rs`
  (per-step way), `server/src/places.rs` and `docs/lifecycle.md` (one place sentence),
  `server/src/pages.rs` (one card arm), `server/src/main.rs` (module and routes),
  `server/src/handler_tests.rs` (one test), `packages/router/src/programs/od.rs` (the 64-byte
  look, additive). `docs/architecture.md` and `GLOSSARY.md`: the decisions and rows above.
- **board checks** (add to O22): NetworkManager 1.46 reads `preshared-key-flags=0` from the
  keyfile; NetworkManager's dnsmasq (bind-interfaces, 10.77.0.1) answers queries redirected by
  `wick_names`; dnsmasq `dnssec` in shared mode with chosen servers; resolved `DNSSEC=yes` over
  TLS to Quad9 with `wick.positive`; the helper makes `/run/wick-tunnel`.

## 4. Gates, size, memory

`scripts/check.sh` passes (exit 0, 2026-12-01): rustc 1.100.0, format, clippy `-D warnings`,
tests (core 83, router 869, wickd 191), the board build and its fixture check. `cargo deny` and
`cargo audit`: NOT CHECKED (not installed here; CI installs them). New crate: `qrcode =0.15.0`
(MIT OR Apache-2.0; `svg` feature only, no further dependency), named in `Cargo.toml` with why.

**Board binary** (`aarch64-unknown-linux-musl`, release), measured on each commit:

| Commit | Bytes | Change |
|---|---|---|
| `a647d4d` (base) | 6,734,376 | |
| `2ae1640` seam, first cut | 6,970,608 | +236,232 |
| `db6eb4b` + name lookup | 7,012,664 | +42,056 |
| `c7a1b2a`/`faae0fe` + tunnel, QR (`qrcode` alone 33,608) | 7,091,464 | +78,800 |
| `91cdbb6` seam built once per job, not per way | **6,990,264** | −101,200 |

Delta for this branch: **+255,888 bytes**, under the 7,000,000 budget by 9,736 with no feature
dropped. The saving came from code shape only: `Step` keeps its rare way boxed, a way's handover
methods check the constant `Way::HANDOVER` first (ways that take no part compile none of it),
one propose flow serves both kinds of plan, and job-independent pieces are plain functions. The
lead said the integrator will raise the budget at merge; six branches together will need it.

**Idle memory** (macOS, release, `--machine simulated`, all 27 jobs): 7.1 MB after start, 14.0 MB
after every job page was drawn and the two changed pages in all three layouts (round 2: 10.5 and
13.9 MB, A20). The look beside the active way adds one way's answers per handover job (two jobs)
to a look's memory while it runs; nothing is kept between looks but the seen state.

The simulated server on 127.0.0.1:8255 showed the name lookup page (new rows, "Not here" for DoH),
the handover plan for DNS over TLS from the form ("What changes" lists Way old → new, each step
"New way (systemd-resolved, DNS over TLS upstream): …"), and the Tunnel page with the Way choice
and "A new end's config" card; it was stopped by PID.
