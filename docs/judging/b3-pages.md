# The pages builder's record, first half (BB-M2, BB-L6, K-20, K-12; BB-L4 and BB-L7 in new_end.rs)

Lane: `dev/b3-pages`, from `dev/firmware` at `c81df48`, with `dev/firmware` at `b8ffb9f`
and then at `c74dc8f`, merged in. Files: `core/src/field.rs`, `core/src/parameter.rs`, `server/src/new_end.rs`, one
item of `packages/router/layouts/tabs.json`, and two new test files under
`packages/router/tests/`. `server/src/text.rs` did not need a change.

| id | state | the test's name | commit | what changed, in one line |
|---|---|---|---|---|
| BB-M2 | fixed | `field::tests::a_list_takes_every_line_its_field_states`, `field::tests::a_list_line_over_its_limit_is_refused_by_a_sentence_that_names_the_limit` | 64231f2 | the hidden `LONGEST_VALUE` (16 KiB) is gone; a value is bounded by its own field: a text by `max_len`, a list by `max_lines` lines of at most `LONGEST_LIST_LINE` (4,096) bytes; every refusal names the limit |
| BB-L6 | fixed | `every_range_names_its_unit_where_a_person_would_say_it` (`packages/router/tests/every_range_reads_plainly.rs`), `field::tests::a_range_reads_as_a_person_says_it`, `parameter::tests::a_unit_that_names_the_number_comes_before_its_range` | d991369 | `field::range_words` and `field::number_words` make every range sentence in core: "a priority from 1 to 32765", "a whole number from 1 to 60 seconds" |
| K-20 | fixed | `new_end::tests::the_new_end_page_is_drawn_in_the_chosen_theme` | f5128e5 | the one-time config page starts with `html::bare_page_start` and `html::theme_of`, like the login page |
| BB-L4, BB-L7 (their rest in `new_end.rs`) | fixed | `new_end::tests::a_person_who_may_not_see_it_gets_a_page_that_says_why`, `new_end::tests::a_form_without_its_token_gets_the_forged_page`, `new_end::tests::an_agent_gets_its_refusal_as_json` | 1a4f27a | a refusal is wickd's own page (403) for a person, `{"error": ...}` for an agent; a missing or wrong token says `pages::FORGED` (the rest lane's needs, item 4) |
| K-12 | fixed | `tabs_security_firewall_shows_the_gatekeepers_settings_not_its_whole_page` (`packages/router/tests/old_menus_open_what_they_held.rs`) | 8e5bdd8 | Tabs › Security › Firewall is a place page: the Gatekeeper's Firewall Protection (`on`) and Block WAN Requests (`answer_pings`, `knocks`) |

## BB-M2: how the field's limit and the web server's limit relate

Two limits, one inside the other, both named, both refused with a sentence:

1. **The field's own** (`core/src/field.rs`, `Field::accept`): a text or secret at most its
   `max_len` bytes; a list at most its `max_lines` lines, each at most `LONGEST_LIST_LINE`
   (4,096) bytes, the longest line any list takes (an SSH key; `programs::sshd::KEY_LINE_MOST`
   is the same 4,096). The whole list value is bounded by the same two numbers
   (`max_lines` x 4,097 bytes), so blank lines cannot grow it either. Refusals: "<Label> can
   have at most N lines, each at most 4096 bytes long." and "Line 2 of <Label> is longer
   than 4096 bytes." There is no other cap.
2. **The web server's** (`server/src/steady.rs`, merged; parameter `request_limit_kib`,
   64 KiB unless changed, 4 to 1,024): a whole form post or MCP request, every value in it
   together, is refused (413) before it is read, with "This request says it is larger than
   wickd reads (request_limit_kib)". `header_limit_kib` and `most_headers` bound the head.
   Neither was changed.

So the request limit is the outer bound and holds as before; a field's limit is now never
lower than what the field says. A list reaches its stated count when its lines fit in the
request: on a fresh copy, at the default `request_limit_kib`, every list field does, measured with its own example line, except
`backup.pasted` (below). The research case, 900 local names (17,465 bytes), is now taken.

**Seen, not mine:** `backup.pasted` states 50,000 lines (`PASTED_LINES_MOST`), but 50,000
armoured lines are about 3.2 MiB as a form post, above `request_limit_kib`'s maximum of
1,024 KiB, so that stated limit cannot be reached at any setting (Needs, below).

**BB-M3 still holds.** `text::tests::a_long_text_is_cut_at_a_whole_word_and_says_so_and_wicks_own_sentences_are_not`
and the other five tests of `server/src/text.rs` pass after the change. A list line may now
be longer than 300 characters; the MCP text renderer cuts it at a whole word with "…" as
before (`text::LONGEST_LINE`), and wick's own refusal sentences go whole
(`LONGEST_SENTENCE`).

## BB-L6: the rule

A unit is said after its number when the word naming what is counted is a word for many
("seconds", "lines", "VLAN ports") or a symbol ("dBm", "KiB", "MB", "%", "°C", "kbit/s").
Otherwise the unit names the number itself and comes first, with "a" or "an": "a priority
from 1 to 32765", "a UDP port from 0 to 65535", "a table number from 100 to 240", "a metric
from 1 to 30000", "a rule number from 5300 to 9900". In core the three sentences that say a
range use it: a field's out-of-range problem (`Field::accept`), a parameter's expert note
(`Parameter::field`), and a hand-edited value's problem (`Tuning::check`). The test reads the
first two for every number field of every job with each way in use (more than 100 ranges)
and has its own copy of the rule, so it does not trust the code it checks. Three more places
outside my files still glue the unit on; their lines are under Needs.

## Decisions to propose

- **P-1.** No hidden cap on a value. Every value is bounded only by what its field states (a
  text's `max_len`; a list's `max_lines` lines of at most `LONGEST_LIST_LINE` bytes), and the
  web server's `request_limit_kib` bounds the whole request. A field must not state a limit
  that `request_limit_kib` at its maximum cannot carry.
- **P-2.** One place says a range: `wick_core::field::range_words` / `number_words`. A
  renderer or a test that writes `{min} to {max} {unit}` itself is a bug.

## Glossary rows added

None (no new word a person reads).

## Needs from others

1. **ux lane, `core/src/screen.rs:218`** (`may_be`):
   `FieldKind::Number { min, max, unit } => crate::field::number_words(*min, *max, unit),`
   and at `:223`, the list: `format!("one per line, at most {max_lines} lines of at most {} bytes, like: {example}", crate::field::LONGEST_LIST_LINE)`.
2. **ux lane, `server/src/html.rs:448`** (the field's note):
   `FieldKind::Number { min, max, unit } => notes.push(format!("Takes {}.", escape(&wick_core::field::number_words(*min, *max, unit)))),`
   and at `:446`: `"One per line, at most {max_lines}, each at most {} bytes. For example: ..."` with `wick_core::field::LONGEST_LIST_LINE`.
3. **`server/src/helper.rs:115`**:
   `return Err(format!("{} must be {}.", parameter.key, wick_core::field::range_words(parameter.min, parameter.max, parameter.unit)));`
4. **docs lane, `packages/router/tests/every_concept_is_explained.rs:180`**:
   `FieldKind::Number { min, max, unit } => format!("number, {}", wick_core::field::range_words(*min, *max, unit)),`
   then `WICK_WRITE_DOCS=1 cargo test -p wick-router --test every_concept_is_explained` and
   commit the index.
5. **blocklist lane, `packages/router/src/jobs/blocklist/mod.rs:154`** (help of
   `most_own_names`) and **`docs/manual/blocklist.md:479`**: replace "A form field also takes
   at most 16 KiB, about a thousand names." with "The whole form is at most
   request_limit_kib (64 KiB unless changed), about three thousand names." Then make the
   index again (it carries the help, `docs/engineering/concepts.md:580`).
6. **engineer lane, `docs/engineering/concepts.md:94`**: the row becomes
   `` | `LONGEST_LIST_LINE` | the longest one line of a list may be; every value is bounded by its own field | 4,096 bytes | `core/src/field.rs` | ``.
   **`docs/engineering/ownership.md:436`**: "Every input has a bound (`core/src/field.rs`:
   a text's `max_len`, a list's `max_lines` lines of at most `LONGEST_LIST_LINE` bytes)."
7. **lead, `docs/writing-a-job.md` section 9.1**, the `Lines` row: "line count, each line at
   most 4,096 bytes (`LONGEST_LIST_LINE`), no control characters".
8. **backup lane, `packages/router/src/jobs/backup/carry.rs:35`**: `PASTED_LINES_MOST` to
   `15_000` (1,024 KiB at about 67 bytes per encoded armoured line), or the field says that
   the request limit comes first.

## Seen for the architect

- The range rule reads the unit's words. A unit that is a single word in capitals is taken
  as a symbol ("MB"), so a future "MTU" unit would read "from 576 to 9000 MTU". If units grow,
  a `Unit` type (`counted` or `named`) on `FieldKind::Number` and `Parameter` would say it
  outright; that touches every job's declarations, so it is not done here.

## The gate

`scripts/check.sh` exit 0 at `1a4f27a` (the last code commit, with `dev/firmware` `c74dc8f`
merged in): formatting, clippy `-D warnings`, 1,963 tests passed and none failed (the
structure gate, `cargo test -p wickd structure`, among them, with no new or grown row), the
concept index equal to the code (no field's words changed, so nothing to write again).
cargo-deny and cargo-audit are not installed here, so not checked. This record is the only
later commit (documents only).

Board binary (`aarch64-unknown-linux-musl`, release): 8,102,376 bytes before (`c81df48`, the
structure lane's gate); 8,104,656 at `eca98e5` (this lane's four tickets on `dev/firmware`
`b8ffb9f`: +2,280 bytes); 8,232,792 at `1a4f27a`, which also carries the machine, rest and
install lanes merged on `dev/firmware` `c74dc8f` (that tip was not built alone, to save
disk). Budget 12,000,000.
