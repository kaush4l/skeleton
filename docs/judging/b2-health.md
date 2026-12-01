# Board wave 1, second part: the health builder's record

Lane: the monitor's judgement (the health checks, what counts as up, slow or lossy, the checks
the router runs by itself). Branch `dev/b2-health`, from `dev/firmware` `2150066`. Port 8362,
scratch folder `scratchpad/board/health/`.

| id | state | the test's name | commit | what changed, in one line |
|---|---|---|---|---|
| NET-3 | fixed | `health_checks::tests::a_lossy_slow_link_is_judged_slow_from_the_answers_that_came`; `a_link_that_loses_tests_but_answers_quickly_is_lossy`; `a_lost_test_now_and_then_or_an_outage_is_not_called_lossy`; `drops::tests::loss_is_a_share_of_the_tests_with_a_floor_of_two_lost` | `10f1a04` | A day step is the p99 of the answers that came (a miss only when none came); the share of tests lost over the drop window (since the last outage ended) is a number of its own (`drops::Loss`, `lost_lately`, `most_lost_lately`), judged against the new `lossy_percent` (10 %, at least 2 tests) while the check is up; slow and lossy open one slowdown whose words say which |
| NET-4 | fixed | `native::tests::a_web_check_passes_on_success_or_the_answer_it_names_and_a_name_check_on_noerror`; `tests::every_kind_of_check_reads_back_what_was_written`; `a_line_with_a_hidden_header_or_option_is_refused` | `bfd2fd6` | A web check is up on 2xx only, or on exactly the status its line names (`... expect 204`, 100 to 599); `302 10` says "status 302, not a success (2xx)" and fails |
| NET-17 | fixed (jitter); the rest a design note below | `drops::tests::jitter_is_the_mean_change_between_neighbouring_answers`; `tests::the_results_say_how_much_answers_jump_from_one_to_the_next` | `cd3bd08` | Each check's jitter (mean change between neighbouring answers, RFC 3393/5481) from the hour already kept: `jitter_ms`, a page column, `most_jitter` |
| door ask (b1-door, needs 7) | fixed | `health::tests::every_line_the_health_tick_writes_is_talk` | `be5b5d7` | Every journal line of the health tick goes through `talk()` as `Kind::Talk`: counted, not written, while the journal is full |

How each was seen failing: NET-3, with 25 % loss and 400 ms answers no drop started (the
ticket's harness numbers, reproduced in the monitor's own test), and with 25 % loss at the usual
20 ms none either; NET-4, `every_kind_of_check_reads_back_what_was_written` refused the line
with `expect 204` and `302 10` passed; the door ask, a health line was written into a journal
full of talk. NET-17's tests name a function and a field that did not exist.

**What each new number costs** (A20, the idle promise): nothing runs that did not run before.
Loss is counted on the tests the checks already send, from the hour already kept, once a minute
when a step closes (one pass over at most 361 readings a check). Jitter is one pass over the
same readings when the results file is written. No new history, so the memory the monitor may
take is unchanged: 43,280 bytes a check at the defaults, as the chapter and the architect's
tables say. With nothing armed none of it runs.

## Decisions to propose

- **P-1** (amends A152's "a step with a miss is a miss"): a day step is the p99 of the answers
  that came, a miss only when none came; lost tests are judged on their own as loss, against a
  named limit (`lossy_percent`, 10 % and at least `LOSSY_FEWEST_LOST` = 2), only while the check
  is up and only on tests after the last outage ended. Loss needs no learning (a healthy
  link's usual loss is none). Why 10: at the defaults the window is 30 tests; a 1 %-loss link
  loses 3 or more by chance in about 1 window in 300 (binomial, 0.33 %), the usual complaint is
  10 to 30 %.
- **P-2**: until the timeline has a lane for it, loss is told as a slowdown ("slow or lossy",
  as mwan3track and the ticket judge them together); its words say which. A kind of its own
  (`Kind::Loss`) is one variant and one row in `Kind::ALL`, but `pictures.rs` matches every
  kind, so it waits for the lane (needs, 1).
- **P-3** (NET-4): a web check passes on 2xx, or on exactly the status its line names
  (`expect <status>`). A redirect passes only when named. The uplink's internet test (204 only)
  is the same rule at its strictest.

## Glossary rows added

**lost lately** (round-trip packet loss, RFC 2681, RFC 7680); **jitter** (IP packet delay
variation, RFC 3393, RFC 5481). The row **drop** still says a slowdown is "most of the last few
minutes' p99s well above usual": shared file, added lines only, so the new row says it covers
loss too; the lead may fold them.

## Needs from others (exact changes)

1. **ux lane** (`server/src/pictures.rs`, `lane`): `Kind::Slowdown => ("slow or lossy",
   "slowdown"),`. For a lane of its own later: the ux lane adds
   `Kind::Loss => ("lossy", "loss"),` and `svg.timeline .loss{fill:var(--warning)}` in the
   same merge in which I add `Kind::Loss` to `drops::Kind` and `Kind::ALL`, and
   `judge_slowdown` opens it for loss (a few lines; the words are already apart).
2. **monitor.rs owner** (`server/src/monitor.rs`, the "How the network has been" card): in
   the muted line, "slowdowns (answers took much longer than usual)" becomes "slowdowns
   (answers took much longer than usual, or many tests got no answer)".
3. **Architect** (A152 and A20 text): P-1 above; A20's amendment needs no change (no new
   program run).
4. **Load balancing** (no change needed, only to know): the results file has two new fields
   with `#[serde(default)]` (`lost_lately`, `jitter_ms`); old files still read.

## Seen for other lanes or the architect

- **NET-17, design note for the monitor module** (`swarm-architect.md` section 4,
  `swarm-architect-2.md`, ARCH-2, P-15). Delay under load is how much longer answers take
  while the uplink is busy, which is what CAKE is there to keep low (RFC 8290; the IETF
  "responsiveness under working conditions" draft, RPM). What it needs, in the order to build:
  1. *The uplink's traffic beside each answer.* Read the uplink's byte counters
     (`/sys/class/net/<uplink>/statistics/{rx,tx}_bytes`, two file reads, no program) at each
     health tick that has an armed check; the rate over the last interval is one subtraction.
     With nothing armed, nothing is read (A20).
  2. *A busy mark per answer.* Busy when that rate is at least `busy_percent` (say 70 %) of the
     shaped rate. The shaped rate must not come from the shaping job's settings (A23): it is a
     number that job reports (`Metric`, a `WATCHED` row, A152), or the cake qdisc's
     `bandwidth` read from the machine. Cost: one bit a reading; a bit set kept beside each
     `History` (45 bytes for an hour at 10 s), not a wider `Sample` (24 bytes already, and
     every history would grow).
  3. *Two summaries, busy and idle,* from the same hour: p99 busy against p99 idle. News when
     the difference passes `bloat_ms` (a named limit; 30 ms is where calls start to suffer)
     with at least `fewest_busy` readings, so a quiet evening says nothing.
  4. *An active test never on a timer.* Filling the line to measure it spends the owner's
     data and slows everyone; it is a button (a request, A79), like `networkQuality`.
  A day of loss per step for the pictures costs one more day history a check (34,560 bytes at
  the defaults, 1,440 x 24); a `u8` per step would be 1,440 bytes. I kept neither: the hour
  shows loss, the timeline shows lossy stretches.
- `Monitor::record` and `add_time` now take the judge's inputs in one place
  (`judge_slowdown`); when the monitor moves to its own module, slow and lossy are two rules
  of one shape (a number, a window, a limit) and could be rows like `WATCHED`.
- An outage still needs "Down after" failures in a row, so a 50 %-loss link may go down and up
  often; the lossy slowdown now covers what lies between, but the flapping itself is the
  up/down rule's (core `health.rs`), and mwan3track's answer is a reliability count over
  several targets, which is the load balancer's (not filed: by design today).

## The gate

`scripts/check.sh` exit 0 at the record's commit (the commit after it changes only this
section): fmt, clippy `-D warnings`, 1,884 tests passed, 0 failed. The supply chain was not
checked (cargo-deny and cargo-audit are not installed). Board binary
(`aarch64-unknown-linux-musl`, release): 8,052,728 bytes before (`2150066`), 8,064,640 after
(+11,912), against a budget of 12,000,000.
