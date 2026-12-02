# Builder record: b6-live (the owner's live dashboard)

Branch `dev/b6-live`, from `dev/firmware` at `5bfb801`. Port 8293, simulated machine with `--dev`
only, settings under `scratchpad/board/b6-live/`; the one server started was stopped by its PID.

The owner's words: "A new simple UI what I need is supposed to be clear for me. Exactly a live
dashboard." Opened on a phone over Tailscale from the board.

## What was asked, and what is done

| ask | state | the test | what changed |
|---|---|---|---|
| one page `/live`, read in two seconds | done | `live::tests::the_page_puts_each_device_name_first_with_its_speed_and_the_house_on_top` | `server/src/live.rs`: Internet (Up / Down / Not checked yet in big type, why, down now, up now, latency, uplink), Devices now (count, house down / up / got / sent, then one row each: name, speed, got / sent, signal, joined, address), Router (1 min load, memory in use, hottest sensor, switched on for, wickd's own memory), one "waits for you" line linked to Status |
| names first, sorted by who uses most now | done | the same; `live::tests::a_speed_written_for_a_person_reads_back_to_sort_by` | busiest now, then most used, then by name; at most 32 rows (`MOST_ROWS`) and "N more" |
| live, every 2 s, from a small JSON endpoint | done | `live::tests::only_the_logged_in_owner_reads_it_and_the_json_carries_no_secret` | `/api/live` (JSON), `/live.js` (served like keep.js); pace = `look_cache_seconds` (default 2), so each update asks each thing once; paused while the tab is hidden; `textContent` only |
| works without JavaScript | done | the first test (`A snapshot read at`) | the server draws the whole page; it says it is a snapshot and to reload |
| reuse the jobs' readings, no new reader | done | `live::tests::one_update_asks_each_question_once_and_a_second_within_the_reuse_asks_none`; `live::tests::a_device_whose_address_is_only_lent_is_not_here_now` | devices: the job measuring `house_down` looks (`Wick::look_first`, as its page does) and its page's device table is read as data by its columns' expert terms (its names, PTR names, speeds); internet up/down and the temperature are the jobs' numbers `internet` and `hottest_temperature`; routes, link counters and `/proc` are asked as ways that declared them, through `Said` |
| no login -> redirect / 401 | done | the handler test | `/live` 303 to login, `/api/live` 401; an agent's token 403 |
| JSON carries no secret | done | the handler test | no setting is sent; checked against the Wi-Fi passphrase, admin password, MCP token, session and CSRF |
| asks per tick counted | done | the ask test; `asks` in every answer | `asked_since`: answers `Said` stamped during the update |
| reachable first | done | `html::tests::every_tab_has_a_sign_and_one_tab_is_current` | Live is the first tool in the bar (all layouts; its sign a dot in a ring) |
| `/` lands on Live after login | **not done** | — | not one line: `after_login`'s fallback is one line in `pages.rs`, but four expectations in `handler_tests.rs` (`a_login_goes_back_to_the_page_asked_for…`, lines 601-604) name `/`. See Needs |
| all three layouts, dark / light | done | screenshots (phone 390 px light and dark, desk 1280 px) | the page keeps wick's own look under every layout, as `/graphs` does (a skin's stylesheet is not loaded on it); colours are the theme tokens that read 4.5:1 on every layer |

How the tests were seen failing: the handler test failed 404 before the routes were added, and
failed again with `connect-src` taken out of the policy; taking out the "not here now" filter
failed `a_device_whose_address_is_only_lent_is_not_here_now`; a wrong factor in `link_rate`
failed its test. Each passed again with the mend back.

## The cost (screenshot-free numbers)

- **Asks per update** on the simulated board: 11 (routes, link counters, three `/proc` files,
  and the devices job's six: neighbours, addresses, radios, one station list, two lease files);
  0 when a second update comes within `look_cache_seconds`; 21 on the first update after a
  start (the uplink job looks once per web worker, then the monitor looks once a minute). On
  the board without the root helper the devices job adds its PTR questions (at most 16, to the
  home name server on the router).
- **Bytes per update**: about 630 bytes of JSON with one device (953 with three in the test),
  well under 100 bytes per further device; the page about 3.5 KB; the script 3.9 KB, cached.
- **Time to render**: about 1.2 ms to read and draw in a debug build on the recorded board; the
  JSON answered in 1.1 to 2.2 ms (curl, debug build, simulated machine).

## Lines touched outside my files

- `server/src/main.rs`: `mod live;` and `.configure(live::routes)`.
- `server/src/html/frame.rs`: `TOOLS` has `("/live", "Live", "live")` first (5 -> 6); the bare
  page's bar marks the tools past a phone's tabs `more`, as the frame does (else six tabs cut
  their words on a phone).
- `server/src/html.rs`: two test expectations follow that (`sign-lifecycle more`,
  `sign-state more`) and one comment.
- `server/src/guard.rs`: `connect-src 'self'` in the content security policy (without it the
  script may not fetch its own router).
- `server/src/pages.rs`: `waiting_lines` is `pub(crate)` (the Status page's own lines, reused).
- `server/src/style.css`: one block appended at the end (Live).
- `docs/engineering/concepts.md`: a row for `live.rs` and its three routes (the test asks).
- `GLOSSARY.md`: the row **live page**.

## Decisions to propose

- **P-1.** The server finds a job by a number it measures (`house_down`, `internet`), never by
  its id, and reads a job's page table as data by the columns' expert terms. A test pins every
  term on the simulated board.
- **P-2.** A live page polls at `look_cache_seconds`: one update asks each thing once.
- **P-3.** `connect-src 'self'` in the policy: same origin only.

## Needs from others

1. **use lane** (`pages.rs` + `handler_tests.rs`): to land on Live after login, in `after_login`
   `"/".to_string()` -> `"/live".to_string()`, and the four `("…", "/")` expectations in
   `handler_tests.rs` 601-604 -> `"/live"`.
2. **devices** (`jobs/devices/neighbours.rs`): a name question (PTR) asked every look costs up to
   16 questions every 2 s while Live is open on the board; keeping names for a minute in the job
   would bring Live to 11 asks there too.
3. **look** (`base.css`): if the skins should draw Live too, a `.skin-*` block; today it keeps
   wick's look.

## Seen for the architect

- `frame.rs`'s bare bar draws no `aria-current`: on `/live` and `/graphs` no tab is lit.

## The gate

`scripts/check.sh` exits 0 (fmt, clippy, every test, the one-minute soak: 0 broken; supply chain not installed, said so). Board binary 8,822,448 bytes (budget 12,000,000); the size before was not built here (one build folder), so the growth is not measured.
