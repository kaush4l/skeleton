# Board wave 2: roads builder (uplink, load balancing, traffic shaping)

Builder: roads, worktree `wick-router-s7`, branch `dev/b4-roads`, from `dev/firmware` `cdd89bc`
(merged `17f8292` before the gate, `d528f9a`; nothing to mend). Every test was written first and
seen failing. Nothing ran on the board. The simulated server was not started: every change is in a
plan, its checks or its page, which the tests drive through the concept as the server does.

## Tickets

| id | state | the test's name | commit | what changed, in one line |
|---|---|---|---|---|
| ARCH-18, pair 3 | fixed | (no test changes; each way's `WayAbout` compared before and after: identical) | `9adff11` | traffic shaping names both ways' reads, shared changes and needs once (`READS`, `CHANGES`, `NEEDS`); each way joins its own queues in front |
| ARCH-18, pair 4 | fixed, in part | (as above) | `323a81d` | `programs::internet_check::take` takes the check address for the uplink and load balancing; 9 lines per file stay counted (see below) |
| NET-20 | fixed (the board must show it) | `sharing_skips_an_uplink_whose_link_is_down_and_undo_puts_the_setting_back`, `the_page_says_a_shared_uplink_whose_link_is_down_is_skipped` | `82b6465`, `84df01f` | the sharing step writes `net.ipv4.conf.all.ignore_routes_with_linkdown=1` before it makes the road; undo writes back the value read; sharing waits while it cannot be read; the page shows a shared uplink whose link is down |
| NET-28 | fixed | `an_overhead_left_at_0_is_the_line_types_usual_and_ethernet_has_its_smallest_packet` | `2898e80` | an overhead of 0 is the line type's usual by tc-cake(8)'s keywords (Ethernet 38, ATM 48, PTM 30); every CAKE queue says `mpu` (84 on Ethernet, 0 otherwise) |
| ARCH-18, the three uplink ways' order | fixed | the structure test (three `KNOWN` rows deleted) | `76519ff` | `tuning` after `see`, `stop` after `plan`, in `cable.rs`, `pppoe.rs`, `wifi_client.rs`; `docs/lifecycle.md`'s table made again (`db7af5c`) |

### ARCH-18's pairs

Where code lives moved; no plan's text and no recording changed. Each way in the three folders
(`htb-fq-codel`, `cake`, `cable`, `pppoe`, `wifi-client`, `route-metric`) was printed with
`{:#?}` before and after the two commits: the same 1,567 lines. CAKE's four queue allowances are
made from one list of words (`QUEUE_WORDS`), which is where NET-28 then added `mpu ?`.

`programs::join` is copied word for word from the arch1 lane's `f51c568` (same text, same place
after `pub mod wpa;`), so the two branches merge without a conflict. If the lead merges arch1
first, the merge of this branch keeps one copy; check with `grep -c "pub const fn join"` (1).

Pair 4, what stays: after `internet_check::take`, the next 8 counted lines (`s.tuning.apply`,
`problems`, and the three forwards `check`, `check_file`, `metrics`) are the same in
`uplink/mod.rs`, `load_balancing/mod.rs` and `home_network/mod.rs`. That is the `Job` trait's
forwarding, written alike in every job built from the newest one; it belongs in core (see "Seen for
the architect"), not in a fourth file.

The structure test's numbers (rows by rule, and their sum), before at `cdd89bc` and after:

| rule | before | after |
|---|---|---|
| function length | 11 rows, 1,415 | 11 rows, 1,412 (`load_balancing` `page` 105 to 102) |
| file length | 3 rows, 5,667 | 3 rows, 5,667 |
| nesting | 9 rows, 65 | 9 rows, 65 |
| modules in a circle | 1 row, 26 | 1 row, 26 |
| two steps in one function | 1 row, 2 | 1 row, 2 |
| way's methods out of order | 11 rows, 13 | 8 rows, 9 |
| layer crossings | 20 rows, 31 | 20 rows, 31 |
| runs a command itself | 5 rows, 5 | 5 rows, 5 |
| drives the lifecycle | 6 rows, 16 | 6 rows, 16 |
| lines in blocks written twice | 500 | 456 |

### NET-20

What the kernel's documentation says (`Documentation/networking/ip-sysctl.rst`, "IP Variables",
the per-interface settings): `ignore_routes_with_linkdown`, a boolean, "Ignore routes whose link
is down when performing a FIB lookup", default 0. It says nothing there of multipath routes, so the
code was read too:

- `include/linux/inetdevice.h`: `IN_DEV_IGNORE_ROUTES_WITH_LINKDOWN` is `IN_DEV_ORCONF`, so the
  value is `conf/all` or the interface's own. Writing `all` is enough; the ticket's "and the
  uplinks' own" is not needed.
- `net/ipv4/fib_semantics.c`: on carrier loss (`NETDEV_CHANGE`) `fib_sync_down_dev` marks the next
  hop `RTNH_F_LINKDOWN`, not dead, and calls `fib_rebalance`. `fib_rebalance` gives a next hop an
  upper bound of -1 only when it is dead, or linkdown with the setting on; `fib_select_multipath`
  skips a -1. So with the default 0 a pulled cable keeps its share of new flows: the bug.
- `net/ipv4/devinet.c`: writing the setting only sends a notification; nothing weighs the next hops
  again. So the step writes it **before** `ip route replace` (a new road is weighed when it is
  made), and the page tells the owner to apply sharing again when it finds the setting off.

Plan text, on purpose. Before: run `sysctl -w net.ipv4.fib_multipath_hash_policy=1`, `ip route
replace default proto static metric 50 nexthop ...`; undo `ip route del default proto static
metric 50`, `sysctl -w net.ipv4.fib_multipath_hash_policy=0`. After: the same, with
`sysctl -w net.ipv4.conf.all.ignore_routes_with_linkdown=1` second in the run (when it is not 1
already) and `sysctl -w net.ipv4.conf.all.ignore_routes_with_linkdown=0` second in the undo (the
value read). The trade-off sentence now says a shared road skips a downed uplink at once. Turning
sharing off leaves the setting as it is, as it leaves the hash setting.

The page reads "link down" from NetworkManager ("unavailable", or a Wi-Fi uplink "disconnected"),
because `programs/ip.rs`'s `Nexthop` does not keep the kernel's `flags`; see "Needs from others".

**Only the board can show it** (two uplinks, sharing on):

1. Plug a cable from a second network into `end0` so it is connected beside the hotel Wi-Fi.
2. Load balancing: uplinks `wlx020000000a90` and `end0 weight 2`, "Share new conversations" on.
   Check: the last step runs `sysctl -w net.ipv4.conf.all.ignore_routes_with_linkdown=1`, then
   `ip route replace default proto static metric 50 nexthop via ... dev wlx020000000a90 weight 1
   nexthop via ... dev end0 weight 2`. Apply and keep.
3. `cat /proc/sys/net/ipv4/conf/all/ignore_routes_with_linkdown` says `1`.
4. Pull `end0`'s cable. `ip -j route show default` shows the end0 next hop with `"flags":["linkdown"]`
   (ip may also print `dead`). The page shows "end0's link is down: new conversations skip it
   until it comes back."
5. From a home device, open ten new connections (for example `for i in $(seq 10); do curl -s -o
   /dev/null https://example.com; done`): all succeed, and `conntrack -L` on the router shows none
   leaving by `end0`. Before this fix about two in three would have hung.
6. Put the cable back: new connections use end0 again. Undo the sharing plan: the setting reads
   `0` again.

### NET-28

tc-cake(8), "OVERHEAD COMPENSATION PARAMETERS": `overhead` adds bytes to each packet (-64 to 256);
`mpu` rounds each packet, overhead included, up to a minimum (0 to 256); `atm` is cell framing,
`ptm` 64b/65b, `noatm` neither. Keywords used: `ethernet` = overhead 38 mpu 84 noatm;
`conservative` = overhead 48 atm; `pppoe-ptm` = overhead 30 ptm (`bridged-ptm` 22); the ADSL
keywords run from `ipoa-vcmux` 8 to `pppoe-llcsnap` 40.

The ticket's ATM 44 is not one of the page's keywords; 48 (`conservative`, which the page offers
for a line nobody described) is, and errs on the side that keeps the queue in the router. PTM takes
the larger of its two keywords for the same reason. `mpu` is written on every line (0 for ATM and
PTM, whose keywords set none) so the allowance has one shape and a queue replaced after the line
type changed keeps no old minimum.

Plan text, on purpose (the board's lab, link Ethernet, overhead 0):

- before: `tc qdisc replace dev wlx020000000a90 root handle 77: cake bandwidth 9000kbit overhead 38 noatm nat dual-srchost diffserv4`
- after: `tc qdisc replace dev wlx020000000a90 root handle 77: cake bandwidth 9000kbit overhead 38 mpu 84 noatm nat dual-srchost diffserv4`
- ATM, 0: `... overhead 0 atm nat ...` became `... overhead 48 mpu 0 atm nat ...`
- PTM, 0: `... overhead 0 ptm nat ...` became `... overhead 30 mpu 0 ptm nat ...`
- ATM, the owner's 44: `... overhead 44 atm nat ...` became `... overhead 44 mpu 0 atm nat ...`

The option's help ("Bytes added per packet"), `docs/manual/traffic-shaping.md`, lesson 14's lab
step and the concept index say the same.

## Decisions to propose

- **P-1.** A `Job` trait default for `check_file` (`settings.tuning.check(ABOUT.parameters)`)
  would remove most of the forwarding written alike in every job, and the last of ARCH-18's pair 4.
  It needs a way for core to reach a job's tuning and parameters; for the architect.

## Glossary rows added

None (no new word for the reader: "link down" is the page's plain words).

## Needs from others

- `packages/router/src/programs/ip.rs` (no lane holds it): in `struct Nexthop`, add
  `#[serde(default)] pub flags: Vec<String>,` (the kernel's `linkdown`, `dead`, `onlink`). Then
  `load_balancing/mod.rs`'s `UplinkNow::link_down` can be replaced by the next hop's own flag, which
  is the kernel's truth; NetworkManager's word is near it but not the same thing.
- Whoever merges arch1 and this lane: one `programs::join` must remain (both add the same text).

## Seen for other lanes or the architect

- The HTB way's size table has the same gap NET-28 closed for CAKE: `stab overhead 0 linklayer
  ethernet` on an Ethernet line counts no overhead at all, and ATM with 0 is `overhead 0 linklayer
  atm`. tc-stab(8) has `mpu` too. Not filed by NET-28; worth a ticket of its own.
- `traffic_shaping/mod.rs` still writes the `wick-ifb` redirect's words twice (the allowance
  `ADD_REDIRECT` and the command that matches it, about 16 lines); joining them is the same move as
  CAKE's `QUEUE_WORDS`.
- `docs/manual/traffic-shaping.md` said "with any overhead word CAKE stops counting the Ethernet
  header itself (tc-cake(8))"; the page does not say that. The paragraph now says only what the
  page says.

## The gate

`scripts/check.sh` exit 0 at `db7af5c` (after merging `dev/firmware` `17f8292` and making
`docs/lifecycle.md`'s steps table again, which the way-order change moved): 2,071 tests passed, 0
failed. The first run failed only on that table; nothing else needed mending. Supply chain not
checked (cargo-deny and cargo-audit are not installed).

Board binary (aarch64-unknown-linux-musl): **8,315,992 bytes before** (`cdd89bc`, built from an
export of that commit), **8,344,656 after** (+28,664; most of it is the merged `dev/firmware`:
security, lifecycle and ST-1). Budget 12,000,000, under the 10,000,000 note.
