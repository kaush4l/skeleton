# Board wave 5: ARCH-4 builder (the board in a test becomes a module)

Builder: lane `arch4`, worktree `wick-router-s9`, branch `dev/b5-arch4`, from `dev/firmware`
`e2acc3a`; merged `dev/firmware` `21f0ca8` (the state lane, part 1) after the first commit, and
`41704ef` (part 2) before the gate. Test code and the simulated machine only: no plan's text, no
expected page word and no recording under `packages/router/fixtures/` changed. Nothing ran on the
board; no server was started.

## Tickets

| id | state | the test's name | commit | what changed, in one line |
|---|---|---|---|---|
| ARCH-4 (the module) | fixed | `simulated::test_board::tests::*` (6, written first and seen failing on a stub) | `65b8094` | new `simulated/test_board.rs`: a board said by name, a job on it probed, adopted and looked at in one line |
| ARCH-4 (recordings beside their readers) | fixed | `every_old_recording_is_gathered_the_same` (one-off, removed after it passed) | `65b8094` | each program's `RECORDED`, gathered in `programs::RECORDINGS`; `simulated.rs` keeps no list and names no job |
| ARCH-4 (`fn adopted` gone, boards on the module) | fixed | the whole router suite, unchanged in every expected text | `93d0530`, `321a081`, `45c47a4`, `675bc34` | 24 copies and 7 variants of the helper gone; 54 overlays that fell through to a fresh machine are Boards |
| ARCH-1 left-over (three networks) | fixed | `simulated::test_board::tests::on_three_networks_every_page_that_lists_networks_lists_three` (fails on the two-network board: no `br-iot`) | `93d0530` | `Board::with_three_networks`; `dnsmasq::with_guest_network` moved into the module |
| writing-a-job section 13 | fixed | none (a document) | `69aea3c` | shows the module; sections 8 and 16 say where a recording goes |

Commits, in order: `65b8094` (recordings and module), `aecacaf` (merge, part 1), `93d0530`
(networks' callers), `321a081` (gatekeeper, doors, sharing, pool, home network), `45c47a4`
(uplink, load balancing, roads, tunnel, Wi-Fi), `675bc34` (the rest), `69aea3c` (documents),
`3730805` (merge, part 2), and this record. The router suite was green at every commit.

## The module

`packages/router/src/simulated/test_board.rs`, `#[cfg(test)]`:

- `Board::recorded()`, `Board::on(machine)`: the recorded board, or a given simulated machine (the
  showcase, one with a settings folder).
- Said by name: `answer(look, text)`, `answer_with(look, Answer)` (a failure, no such file),
  `changing(look, |text| ...)` (the recorded answer changed; changes for one look follow each
  other), `listing_first(look, items)` (JSON items first in a recorded list), `file(path, text)`
  (in the machine's memory: read back, listed, given a time, changed by plans), `without(thing)`.
- Boards the next areas need: `with_guest_network()`, `with_three_networks()` (`iot` on
  `br-iot`, 10.79.0.1/24, `wlp3s0-iot`).
- `adopted(concept)`: probed, adopted, one look. `look_again(&mut concept)`. `machine()`.
- Free: `adopted(concept)` (the recorded board), `adopted_on(&machine, concept)` (any machine a
  test shares between jobs and runs plans on), `on_the_board(concept)` (its numbers; was in
  `simulated.rs`).
- A `Board` is a `Machine`: it checks every look against the asking way's declaration before any
  answer it was told (so an overlay cannot answer what the way never declared), and runs plans on
  the simulated machine underneath.

Before (`jobs/road_rules/iproute2_rules.rs`):

```rust
fn with_rules() -> Concept {
    let rules = r#"[...]"#;
    let answer = move |way: &WayAbout, look: &Look| {
        if look == &ip::rules_v4() { Answer::Text(rules.into()) } else { Simulated::new().look(way, look) }
    };
    let mut concept = super::super::concept();
    concept.probe(&|_| true);
    concept.adopt(&mut { answer });
    concept.look(&mut { answer });
    concept
}
```

After:

```rust
fn with_rules() -> Concept {
    let rules = r#"[...]"#;
    Board::recorded().answer(ip::rules_v4(), rules).adopted(this_job())
}
```

## Numbers, before and after

| | before (`e2acc3a`) | after |
|---|---|---|
| `fn adopted()` in the router package | 24 (plus 7 variants: `adopted_in`, `_with`, `_answering`, `_with_first_guard`, `_seen`, `_without_networkmanagers_table`, `adopted(board)`) | 0 (and 0 variants; `gatekeeper/rules.rs` `NamedZone::adopted` is production, not a helper) |
| overlay closures falling through to `Simulated::new().look(way, look)` | 54 in 20 files | 0 |
| closures left (over a Board or a shared machine) | - | 11 in 8 files: the blocklist's summary of files in memory (3), dnsmasq's file checker (1), hosting's answers on a machine plans wrote to (2), any `chronyc` (1) or `curl` (1) question, the pool's two spies on what was asked (2), the pool's handover on a running unit (1) |
| test lines in blocks of 8 written twice (the code rule's count, over test code) | 529 | 325 |
| the code rule's own count (outside tests) | 356 | 356 (unchanged; one `KNOWN` row removed: `simulated.rs` names a job) |
| `simulated.rs` lines | 1,225 | 852 (+ `test_board.rs` 320 with its tests, `showcase_tests.rs` 232 moved out) |
| lines `simulated.rs` must change for a new reader | 1 | 0 (a new program file adds one line to `programs::RECORDINGS`, beside its `pub mod`) |

The test-code count is the code rule's method (8-line blocks, spaces ignored, short lines skipped)
run over test code by a script in `scratchpad/arch4/test_copies.py`; the rule itself leaves tests out.

## Lines outside tests

- `packages/router/src/programs/mod.rs`: `Recorded` and `RECORDINGS` (added lines). They are
  constants: they reach the board's binary only through the simulated machine, which its build
  leaves out (A10).
- `packages/router/src/programs/{apt,conntrack,curl,date,dnsmasq,dnsmasq_build,hostapd,hostname,ip,iputils,iw,journalctl,nft,nmcli,od,proc,resolvectl,rsyslog,ss,sshd,stat,systemctl,tailscale,tc,timedatectl}.rs`:
  one `RECORDED` block each, after the reader it keys on (mid-file, away from the state lane's
  table blocks).
- `packages/router/src/programs/nmcli.rs`: `UPLINK_FIELDS` (added), the uplink profile's fields,
  beside `HOME_FIELDS` and `METRIC_FIELDS`.
- `packages/router/src/jobs/uplink/mod.rs:121`: `PROFILE_FIELDS` is `nmcli::UPLINK_FIELDS` (the
  same text), so the recording that answers it sits in `nmcli.rs` and the simulated machine names
  no job.
- `packages/router/src/programs/dnsmasq.rs`: `with_guest_network` (test code) removed.
- `server/src/structure.rs`: the `KNOWN` row `LayerCrossing simulated.rs ARCH-4` removed (the rule
  said DONE).

## Decisions to propose

- **P-1.** A recording is declared beside the reader that asks it, keyed by the reader's own
  `Look` (`Recorded { asks, said }`), never by a copied argument list; `programs::RECORDINGS`
  gathers them (amends nothing in A10 or A36: both kept).
- **P-2.** A test's board is said with `simulated::test_board`; a test helper that probes, adopts
  and looks by hand is not written again (the code rule could count `concept.adopt(` outside the
  module, in test code, as a later check).

## Glossary rows added

- **test board**.

## Needs from others

- None for this lane. The documents lane may want `docs/engineering/concepts.md`'s `Simulated` row
  to name `test_board` (not mine to change).

## Seen for the architect

- The `propose(concept, typed)` helper (typed pairs to `Vec<(String, String)>`) is still written
  in nearly every way's tests; it is most of the 325 lines left. A `Concept::propose_typed(&[(&str,
  &str)])` in test code, or on the module, would take most of them.
- The blocklist's tests keep a second machine of their own (`Memory` and its summary), because the
  simulated machine runs `wickd blocklist-build` but its summary look is asked with arguments the
  test cannot name. The simulated machine could answer `blocklist-summary` from its kept files as
  it answers the build (`run_job_command_on`), and those closures would go.
- Answers a test says do not change when a plan runs (as the header says of the recordings); a
  test that wants a plan's effect read back puts a file (`file`) instead of an answer. Tables and
  units already follow plans; the said answers could too, if a later area needs it.
- The guest network's own page names only its bridge; whether it should list the other networks
  (as home network, name lookup, gatekeeper and admin access do) is a question for its owner.

## The gate

`scripts/check.sh` on `3730805` (dev/firmware `41704ef` merged): **exit 0**. fmt, clippy
`-D warnings`, every test (2,262 passed, 0 failed, 1 ignored; the router package 1,562 with the
seven new module tests), the one-minute release soak, the board build. cargo-deny and cargo-audit
NOT CHECKED (not installed). Also before the merge, on `69aea3c`: exit 0.

Board binary (`aarch64-unknown-linux-musl`, release, the gate's flags): **8,710,488 bytes**, budget
12,000,000. The state lane's record gives 8,710,152 for `dev/firmware` after its part 2, built in
another folder; on `69aea3c` (base `21f0ca8`) the gate gave 8,682,264 against that record's
8,682,088 for its own base. So +336 (+176) bytes against numbers measured elsewhere, not on this
folder; I did not build the base here (one build folder only, short disk). Only test code and
constants that only the simulated machine reads changed, so the production code should not move;
the small difference is unexplained and not verified: a build of `dev/firmware` in this folder
would settle it.
