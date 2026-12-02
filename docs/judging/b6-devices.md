# Builder record: b6-devices (the owner's request from the real board)

Branch `dev/b6-devices`, from `dev/firmware` at `f7fddf5`. Port 8289, simulated machine only,
settings under `scratchpad/board/devices6/`; the one server started was stopped by its PID.

What the owner saw: wickd runs unprivileged in observe mode on the board (no root helper yet), and
Devices shows no names. The cause, checked by the coordinator: NetworkManager's shared dnsmasq keeps
its leases at `/var/lib/NetworkManager/dnsmasq-br-wick.leases`, in a root-only (0700) folder.

## What was asked, and what is done

| ask | state | the test | commit | what changed |
|---|---|---|---|---|
| 1. say why names are missing, and what gives them | done | `neighbours::tests::when_the_lease_file_needs_root_the_page_says_why_names_are_missing_and_what_gives_them` | `730976a` | when no lease file can be read, a yellow **Names are missing** line at the top of the card: the lease file is root's own, wickd runs without its root helper, and `sudo wickd install` then `--apply` brings the helper; the old "could not read" note is not repeated |
| 1. a name source readable without root | done (not yet seen on the board) | `neighbours::tests::without_the_lease_file_a_name_comes_from_the_home_name_server`; `probe::tests::the_name_of_an_address_is_asked_backwards_and_read_through_a_pointer` | `5662faa`, `730976a` | the home network's own dnsmasq is asked the name of each unnamed IPv4 address (one PTR question to `<home address>:53`, sent by wickd itself: `Probe::Name`); at most 16 a look, 300 ms each; the line says how many came from there |
| 2. per-device stats and a house total | done for Wi-Fi devices | `neighbours::tests::a_wifi_device_shows_what_it_got_and_sent_how_long_it_has_been_joined_and_when_it_was_last_heard`; `…::the_rate_is_the_bytes_between_two_station_dumps_over_the_seconds_between`; `iw::tests::one_phone_is_joined_with_a_strong_signal` (now with `inactive time`) | `5662faa`, `730976a` | four columns: got / sent, now (down / up), joined for, last heard; a house line under the table; four numbers `house_down`, `house_up`, `house_down_rate`, `house_up_rate` |
| 3. the chapter says the same | done | `every_concept_is_explained` (the numbers table made again) | `730976a` | `docs/manual/devices.md`: the missing-names line, the name server, the speed, the four columns, the house line, the numbers |

How each was seen failing: the four new device tests were written first, then each mend was taken
out on its own (the missing-names line, the name questions, the cells, `carry`) and the four tests
failed, one for each, and passed again with the mend back in.

## How each part works

- **Names.** Without the helper the read of NetworkManager's lease file answers "Could not look
  at /var/lib/NetworkManager: Permission denied"; the address pool's own lease file
  (`/var/lib/wick-dnsmasq/br-wick.leases`) is asked too and is read when it exists and may be
  read. When neither is read, `Seen::leases_unreadable` holds why, and a third look round asks
  the home name server. dnsmasq puts the names DHCP clients give into its DNS, PTR included, so
  the server that lends the addresses can say whose each is. **Not checked on the board**: the
  board's NetworkManager runs its shared dnsmasq without `--domain`; if it does not answer PTR
  questions there, the line says "The home name server did not know them either", and the
  answer stays the root helper. Nothing else readable without root holds the names: the
  neighbour table and the station list have none, the journal's DHCP lines need the
  `systemd-journal` group, and NetworkManager does not publish a shared network's leases.
- **Traffic.** `iw dev <ap> station dump` (already read for the signal; no root) gives each
  station's `tx bytes` (the device's download), `rx bytes` (its upload), `connected time` and
  `inactive time`. No second reader: the page asks nothing new for them.
- **Speed now.** A speed is two counts apart. `Job::carry` (new, core) hands the job the facts
  of its look before, after each look; the devices job takes the bytes between the two counts
  over the station's own joined seconds between them. The router's clock is not asked (K-60
  stays as it is). The same answer read twice (a reused answer) keeps the speed it had; a device
  that joined again (its seconds went back) has none until the next look; the first look has
  none and says so ("the speed shows from the next look", and the two rate numbers are "not
  known" with why).
- **The usage job.** It counts every device, on a cable too, but only with its counting table
  loaded and its ruleset read, both of which need root; and its reader of the table is in the
  usage job's own file, which a job may not import (A33). So the page reads the station list it
  already asks, and points cable devices at the Usage page. One look per page (ARCH-17): the new
  name questions are asked only when the leases could not be read.

## Decisions to propose

- **P-1.** `Job::carry(before, now)`: the one way a reading spans two looks. Nothing else is kept
  between looks; a speed uses the source's own clock where it has one (here the station's
  `connected time`), never the router's.
- **P-2.** `Probe::Name` (PTR) beside the A probe: a name lookup wickd sends itself, declared as
  `probe name`, so a page without root can still say who an address is.
- **P-3.** When a source needs root and wickd runs without its helper, the page says so in a
  line at the top, names what was not read and what brings it back, and never shows blanks
  alone.

## Files outside the devices job

Each change is added lines or one call: `core/src/declare.rs` (`Probe::Name`, `ProbeKind::Name`,
its words), `core/src/job.rs` (`Job::carry`, default nothing), `packages/router/src/concept.rs`
(one call after each look), `packages/router/src/probe.rs` (the PTR question and reader; the lab's
name server answers `NXDOMAIN`), `packages/router/src/programs/iw.rs` (`inactive time`).

## Needs from others

1. **look** (the device table at phone width): the table has four more columns. The cells are
   short ("106.8 MB / 3.2 MB", "10 s ago"); on a phone they may want to sit under the name.
2. **The machine's lab** (`simulated.rs`): its station dump never changes, so the showcase never
   shows a speed. A second dump with larger counts and `connected time` ten seconds on, given on
   every other look, would show one.
3. **To check on the board** (no ssh from here): `dig -x <phone address> @10.77.0.1` (or the
   page) answers with the phone's name from NetworkManager's shared dnsmasq.

## Seen for other lanes or the architect

- Without the helper, the Usage page's per-device counts are not known for the same reason (the
  ruleset needs root); its page could say so the same way.
- `Job::carry` could take the health tick's job of keeping a previous counter for other speeds
  (a port's rate, the uplink's) without a history.

## The gate

`scripts/check.sh` exit 0 at `730976a`, the last code commit (`dev/firmware` has not moved from
`f7fddf5`): fmt, clippy `-D warnings`, 2,291 tests passed, 0 failed (2 ignored, the soak among
them, which the gate then runs): the soak (K-40) 8 clients, 0 broken, statuses 200 and 303 only,
p99 42.85 then 44.78 ms; the structure gate green; supply chain NOT CHECKED (cargo-deny and
cargo-audit are not installed). Board binary: **8,754,864 bytes before** (b6-steady's record at
`581dcff`, the same code as `f7fddf5`), **8,772,112 after** (+17,248). Budget 12,000,000, aim
10,000,000.
