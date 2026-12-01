# Wave 1: firewall builder

Lane: firewall. Worktree `wick-router-s7`, branch `dev/b1-firewall`, from `dev/firmware` `044ec8c`;
`dev/firmware` `2470c52` (the architect's documents) merged in before the gate. Files: `programs/nft.rs`;
`jobs/gatekeeper/`, `jobs/door_forwarding/`; the chapters `gatekeeper.md`, `door-forwarding.md`;
added lines in `GLOSSARY.md`; the concept index rewritten by `WICK_WRITE_DOCS=1`.

Every test below was seen failing first: DOC-1 against the old chapter; RQ-H3 and RQ-M1 with
`Ruleset` copied deep and the read-once list skipped; NET-11, O16, NET-10 and F-21 with their rule
or step put back as it was. Then each passed, with every other test.

## Tickets

| id | state | test | commit | what changed |
|---|---|---|---|---|
| DOC-1 | fixed | `gatekeeper::tests::the_chapter_says_each_switch_the_first_start_stores_as_it_stores_it` | `7c81a43` | The chapter says pings are on and tunnel-to-home is off at the first start; each stored switch has one "Default:" line, read by the test against `first_settings`. |
| RQ-H3 | fixed | `programs::nft::tests::a_copy_of_a_ruleset_shares_its_rules_instead_of_copying_them` | `f110ec5` | `Ruleset` holds its parts behind an `Arc` (read through `Deref`, copy on write for tests); parsing takes values out of its own tree. Public functions and field reads unchanged; no job changed. |
| RQ-M1 | fixed | `programs::nft::tests::reading_the_same_text_again_hands_back_the_ruleset_already_read` | `f110ec5` | The same `nft -j list ruleset` text read again, while anyone holds the first read, hands back that read (a list of texts with weak references, pruned at each read). |
| NET-11 | fixed | `gatekeeper::nftables::tests::the_syn_flood_limit_counts_each_sender_on_its_own` | `025b322` | `update @syn_senders_v4 { ip saddr limit rate over 25/second burst 50 packets } drop`, and IPv6; dynamic sets with `timeout` and `size`. |
| NET-10 | fixed | `gatekeeper::hardening::tests::each_existing_connection_that_still_sends_redirects_is_turned_off_and_undo_puts_it_back` (and the switches plan test) | `9a3f249` | Each connection's own `send_redirects` is read; each one at 1 gets `sysctl -w net/ipv4/conf/<name>/send_redirects=0`, undone to 1. |
| UI-16 | not done | | | Needs `server/src/html.rs` and `core/src/job.rs` (see Needs from others). |
| O16 | fixed | `gatekeeper::nftables::tests::one_home_device_may_hold_only_so_many_connections_to_the_router` | `025b322` | `ct state new add @home_connections_v4 { ip saddr ct count over 256 } reject with tcp reset`, and IPv6, before home is accepted; a parameter. |
| F-21 | fixed | `door_forwarding::nftables::tests::a_door_for_chosen_senders_rewrites_only_their_knocks`; parsing in `door_forwarding::tests::a_badly_written_door_says_what_is_wrong` | `b60f9e5` | A door line may end with an IPv4 address or network; the `dnat` rule (and the hairpin one) matches `ip saddr` first. A checked `Senders` type. |

NET-11 and O16 are one commit: both are a count kept per sender in a dynamic set per family, and share
the "senders counted" parameter.

### The rules' shapes and their sources

- Per-sender rate limit (NET-11): nft(8) "Sets" (`flags dynamic`, `timeout`, `size`) and "Set
  statement" (`update @set { expression stateful_statement }`); the nftables wiki, "Meters". SYN
  cookies as the defence against floods from many senders: RFC 4987 section 3.6.
- Per-device connection count (O16): nft(8) "Set statement" and `ct count`; the nftables wiki,
  "Connlimits".
- Source-restricted forward (F-21): nft(8) payload match `ip saddr` before `dnat ip to`, as the
  existing doors.
- `send_redirects` per connection (NET-10): Linux `Documentation/networking/ip-sysctl.rst`,
  send_redirects ("enabled if at least one of conf/{all,interface}/send_redirects is set to TRUE");
  the `/` separator: sysctl(8).

`nft` is not on this Mac, so `nft -c -f` did not run here; the plan runs it on the board before any
load, as before. The tests compare the planned table text.

### RQ-H3: memory, measured as the report did

macOS `heap`, `malloc_history -callTree -invert`, `footprint` on `wickd --machine simulated --dev`
(release, this Mac), with `MallocStackLogging=1`; the 29 job pages crawled three times (87 pages, all
200), then 5 s idle. Script: `scratchpad/board/firewall/measure.sh`.

| | before (`044ec8c`) | after |
|---|---|---|
| Live heap (`heap`, all zones) | 7,178,000 bytes in 33,890 blocks | 2,277,360 bytes in 8,944 blocks |
| 640-byte blocks (JSON map nodes) | 7,209 | 508 |
| One recursive copy path in the call tree | 4.33 MB | gone (largest path 720 KB) |
| Physical footprint | 17.9 MB | 13.2 MB |

## Decisions to propose

- **P-1.** A parsed machine answer that many jobs keep is shared (`Arc`) and read once per text while
  someone holds it; a parsed JSON tree is never copied out of a tree the parser owns. `nft.rs` is the
  first; `ip -j` answers are the next candidates.
- **P-2.** Limits that protect everyone are counted per sender (a dynamic set per family), never one
  bucket for all: the SYN-flood limit and the per-device connection cap. A full set lets a new sender
  through uncounted, so it never turns anyone away.
- **P-3.** The gatekeeper differs from firewall4 here on purpose: firewall4 counts SYNs for everyone
  together. Worth a line in parity.

## Glossary rows added

- **counted per sender**: dynamic set with a per-element `limit` or `ct count`.
- **door for chosen senders**: source-restricted port forward.

## Needs from others

- **UI-16 (door lane or ui lane: `server/src/html.rs`, `core/src/job.rs`).**
  1. `core/src/job.rs` `Changes::lines`: let a reader name the column it failed on, e.g. a
     `lines_by_column` that takes `read: Fn(&str) -> Result<T, (Option<usize>, String)>` and writes
     "Row 1, device address: ...". Door forwarding's `parse_door` would then return the column of the
     word it could not read (the address is column 4, the protocol 2, the door 3, the senders 5).
  2. `server/src/html.rs` `rows_editor`: mark `aria-invalid` only on the cell a problem names (read
     "row N, <column>"), and accept "Row" in `lines_named` beside "Line".
  3. A row column with a fixed set of words drawn as a `<select>`: `Field::rows` could take
     `(&str, Option<&[&str]>)`, and door forwarding would give `["tcp", "udp", "both"]` for the
     protocol column (both Doors and IPv6 doors).
  The check: a page test that a bad address in row 1 gives one `aria-invalid="true"`.
- **Drop-in lane (`dropin/dd_wrt.rs`).** DD-WRT doors with a source (`forward_spec` with a source
  network) can now be imported as a door with its senders last, instead of being left out (features
  6.6, K-28).
- **Lead (`docs/board/features.md` 6.6).** "missing" becomes "built `door-forwarding › forwards`".
- **DOC-5 (docs lane, `packages/router/tests/every_concept_is_explained.rs`).** The concept test reads
  a switch's default from `Settings::default()`; the gatekeeper's pings are off there and on after the
  first start, so the chapter has to say both. Reading the first-start settings, as the DOC-1 test does,
  would let the chapter say one thing.

## Seen for other lanes or the architect

- `jobs/tunnel/tailscale.rs` needed no change: its `Option<Ruleset>` is now a shared pointer.
- `nft.rs` keeps `Rule::expr` as `serde_json::Value`: still the largest part of one parse (about
  265 KB for the board's 15 KB). Typed statements, or the rule's JSON text kept and read on demand,
  would shrink the one copy; a deeper change, for the architect (RQ-H3 asked for the copies first).
- `firewall.rs` and a gatekeeper test change a parsed ruleset in place; that now copies it first
  (copy on write), which is right for tests and would be a surprise in code. A lint or a review note.
- The gatekeeper's `chains_in` reads every `type ` line inside a chain; a set's `type ipv4_addr` comes
  before the first chain today. If sets are ever written after chains, it must skip set blocks.
- The merge commit `e9b5847` has git's default message, without the Co-Authored-By line: amending it
  was refused by the session's safety hook, so it was left. It holds documents only.

## The gate

- `scripts/check.sh`: exit 0 (fmt, clippy, every test, the board binary; supply chain NOT CHECKED: cargo-deny and cargo-audit are not installed, OW-4).
- Tests: core 116, router 1,375 (1 ignored), concepts 5, server 299: 1,795 (8 new).
- Board binary: before (`044ec8c`) 7,821,352 bytes, after 7,830,288 bytes (+8,936; budget 12,000,000, 65 %).

## Follow-up (after the merge at `9989354`)

The documents builder's needs (`b1-docs.md`, Needs from others), done:

- `gatekeeper.md`: "Answer pings from the internet" and "Let IPsec reach home devices over IPv6"
  say "Default: off (a fresh settings file)" and "First start: on" (b1-docs P-1). The DOC-1 test,
  now `the_chapter_says_each_switchs_default_and_what_the_first_start_stores`, reads "Default:"
  against `Settings::default()` and "First start:" against `first_settings`, so it and the concept
  test agree. It fails on the chapter as merged. DOC-13: the expert key is `known_spamhaus_dropv6`.
- `address-sharing.md`: "First start: on (adopted from what runs)".
- `door-forwarding.md`, `address-sharing.md`, `access-rules.md`: "What this job measures" holds the
  paragraph and the numbers markers `usage.md` has; "Beside them, the page shows these facts".
  `gatekeeper.md` gained the markers too: the test asks for every `preset_drops_<id>` key, which its
  hand table named only as a pattern; the hand table stays, as where each kind is read from.
- The tables between the markers written by `WICK_WRITE_DOCS=1`; `gatekeeper`, `address-sharing`,
  `door-forwarding` and `access-rules` taken out of `FIRST_START_BY_OTHERS_NOW` and
  `NUMBERS_BY_OTHERS_NOW`, so the concept test checks these four chapters key by key.
- Gate after the follow-up: `scripts/check.sh` exit 0; 1,801 tests; board binary 7854096 bytes (budget 12,000,000).
