# Round 5, documents builder, third round (`dev/b5-docs`)

Branch `dev/b5-docs`, from `dev/firmware` `ac55108`; `dev/firmware` merged in once (`375b322`,
at `e86d931`: the lifecycle lane's part 2 and the pages lane's part 1). Port 8273, simulated
machine only, settings in the scratch folder (`scratchpad/board/docs3/`). The server was started
twice (`wickd --machine simulated --dev`, before and after the merge) and stopped by its PID.

Every lab step was done on the lab first: `scratchpad/board/docs3/labcheck.py` gets each
marked step's page, or posts its form with the mark's typing as the page would, and lists each
quote and code span the answer does not hold. Then the test was run. Each new test was seen
failing on the old text.

## Tickets

| id | state | the test | commit | what changed |
|---|---|---|---|---|
| K-39 (the rest) | fixed: 124 of 137 steps marked; 13 cannot be | `every_marked_lab_step_quotes_what_the_lab_says` | `44c588e` | 105 steps marked in all 18 lessons (19 were); the test reads the page's labels in order, the job's title and summary and each way's trade-off; a step may carry a mark per try; a quote cut with "..." holds each piece; `\n` in a mark is a new line; the server's own words a step quotes are listed and must still be in `screen.rs` or `pages.rs`; the least count is 124 |
| K-81 | fixed | `every_function_the_engineering_manual_names_is_in_the_code` (holds the new names) | `cee2909` | ownership.md: the tree (`looked`, a new `said`), a row for the answers themselves, the two closures, the memory table; working.md 4.1: `order_look`, `LookOrder::run` asks `Said` first, `take_look` |
| ticket 3 (round 5's merges) and K-87 | fixed | `the_pages_turn_the_first_guard_on_and_off_with_installs_commands` (failed on the gatekeeper chapter as it was) | `8e57815` | gatekeeper chapter: a held first guard is not loaded at boot, and `--first-guard-on`; working.md: the unended body (BB-13) and `wickd uninstall`; software, DD-WRT and Pi pages: `wickd uninstall`; wireless chapter: `survey_kept_minutes` |
| SEC-17 (the coordinator's line) | fixed | `every_board_build_a_page_gives_keeps_the_home_folder_out` (failed on `writing-a-job.md` step 4) | `0e57a65` | step 4 says what the script adds (three `--remap-path-prefix`), why, and sends the reader to `scripts/check.sh` |

The planner's two items already done at merges (the gatekeeper's "Spoofing guards", lesson 16's
`"tuning"`) were left alone.

## The 137 lab steps

`docs/learn/[0-9]*.md`, "Try it in the lab", lines starting `N. `: 137 (the board's "about 123"
was a guess). 124 are marked. The 13 left, and why a job's page cannot show them:

| lesson, step | what it shows |
|---|---|
| 1.1 | the status page's header ("observe mode", "simulated machine", "Waiting for you") |
| 1.4, 1.5 | layouts and the old menu's place and old names (`/old/tabs/0`) |
| 1.7, 1.8 | the menu's "Not in wick-router" and the Guide |
| 2.3, 6.3 | a suggested line ("One line was added to ...", `pages.rs`) |
| 16.3 | the Admin password card in development mode (the job draws it only under `--dev`) |
| 17.5 | the live graph page `/graphs` |
| 18.1 | "How a change happens" (`/lifecycle`) |
| 18.2 | what was read just now (the server draws the look's answers) |
| 18.8 | the status page's "Waiting for you" and "Recent changes" |
| 18.9 | MCP's `tools/list` (held by `the_engineers_mcp_table_lists_every_tool_with_its_scope`) |

Each was still done on the lab: all hold, but 18.2 said "not recorded" where the lab says "The
simulated board has no recording of"; mended.

## Lessons mended because the lab says something else

- **8.7**: the road rules refusal ends "(wick's range; else block also takes the next number)".
- **9.1**: "The road to the internet leaves through" (a capital).
- **11.3**: S-1 reads "Refuse unasked knocks ... before any device ...".
- **12.4**: the lab quotes the switch with double quotes; the lesson names it in bold.
- **12.6**: a WireGuard field's help is "Only for "WireGuard through NetworkManager": used when you
  choose it under Way".
- **16.4**: the listeners table's column is "from every network?"; the SSH card no longer says
  "not installed" (the sentence is gone).
- **16.7**: the backup page no longer says "No job settings files were found": the lab reads
  wickd's settings folder as `/etc/wick` and counts 29 "job settings files found" after the
  first start. The lesson now teaches what a backup copies with that number.
- **17.2**: the plan says "nothing to run", then "Nothing on the machine needs to change. ...".
- **17.8**: the log line is `sshd`, "Invalid user admin from 192.0.2.44" (columns, not one line).
- **18.2, 18.3**: "no recording of"; **What changes** is a row, off now and on after Apply.

## Where the numbers came from

- **137 steps, 124 marked**: `scratchpad/board/docs3/count.py`, over
  `docs/learn/[0-9]*.md`; the test counts marked steps, a step with two marks once.
- **139,002 bytes** (ownership.md's memory table): `cargo test -p wickd
  a_full_refresh_runs_each_program_once -- --nocapture` prints "83 program runs, 83 different;
  139002 bytes kept". The lifecycle record's 137,761 is older.
- **`survey_kept_minutes` 5, 0 to 30; `answers_kept_most_kib` 2048**: `server/src/config.rs`.
- **The held guard**: `boot::first_guard_held`, `install::GUARD_STARTERS`, `install::TURN_ON` and
  `TURN_OFF` (`server/src/boot.rs`, `server/src/install.rs`).
- **The unended body**: `server/src/steady.rs`, `sends_a_body` and the `unread` answer;
  `goodbye` is `disconnect_timeout_seconds`.
- **Uninstall**: `server/src/install/uninstall.rs`, its header and `plan`.
- **The board build**: `scripts/check.sh`, the `remap=` line.

## Decisions to propose

- **P-1.** A lab step that tries two things carries one mark per try; a lesson's new step comes
  with its marks, or with a line in this record's table of steps that cannot be marked.
- **P-2.** Words the server draws around a job, when a lesson quotes them, are listed in the
  test (`SERVER_WORDS`) and must still be in the file that draws them.

## Glossary rows added

**lab mark**; **what the machine said** (`Said`). Added lines only.

## Needs from others

1. **Wi-Fi job (`packages/router/src/jobs/wireless_network/mod.rs`, free; code).** `:1891`
   "no networks heard (no survey in the last 30 s)" and `:1930` "no survey in the last 30 s (the
   kernel forgets what it heard)": a page now keeps the last survey up to `survey_kept_minutes`,
   so "30 s" is true only for a plan. Say "no survey the router still knows of" in both; the
   lifecycle record's part-2 need 3 (the survey's age on the page) is the fuller fix.
2. ~~README.md:101~~: mended in the merge with `dev/firmware` (the coordinator gave the line
   to this lane): the build points at `scripts/check.sh` and says why.
3. **Lead (`GLOSSARY.md:484`)** is mended already; `cli.rs:359-370` may now drop
   `--first-guard-anyway`: no current page gives it, and the new test keeps it so.

## Seen for other lanes or the architect

- The lab's backup page counts 29 settings files because the simulated machine reads wickd's
  settings folder as `/etc/wick`; a lesson about restoring could use that.
- `docs/dropin/dd-wrt.md:69` cites a past size as "measured: `cargo build --release ...`"
  without the remap: a record of that build, left as it was (the test skips "measured:").

## The merge with ARCH-13

`dev/firmware` at `454ab73` moved `Wick` to `server/src/wick.rs` and the guard's middleware
to `gate.rs`. In `working.md` both sides kept: the BB-13 sentences now name
`gate::BodyRead` and `gate::gate`, and `gate::IMPORT_MOST` (all read in `gate.rs`).
`ownership.md`: `Wick`, `lock` and `look_first` are in `server/src/wick.rs`. The test's server
words are looked for in every file under `core/src` and `server/src` outside its tests.

## The gate

After the ARCH-13 merge: `scripts/check.sh` exit 0 on `58f3646`, 2,126 tests passed, 0 failed,
1 ignored; the board binary 8,463,600 bytes, no string naming a home folder. Before it:

`scripts/check.sh` exit 0 on `0e57a65` (the last change to code or pages; this record only adds
a file under `docs/judging/`), after the `dev/firmware` merge: formatting, `clippy -D
warnings`, 2,121 tests passed, 0 failed, 1 ignored; the board binary 8,452,280 bytes (budget
12,000,000, aim 10,000,000), no string naming a home folder. Supply chain not checked
(cargo-deny and cargo-audit are not installed). The binary before was not built: this lane
changes no code, only a test and pages.
