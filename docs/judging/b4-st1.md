# Board wave 2: ST-1 builder (the state view's first story)

Builder: st1, worktree `wick-router-s12`, branch `dev/b4-st1`, from `dev/firmware` `cdd89bc`
(it had not moved at the gate). Design: `docs/judging/swarm-architect-2.md` 1.4 and 1.7, P-21
and P-23. Nothing ran on the board and no server was started: core only.

## Tickets

| id | state | the test's name | commit | what changed, in one line |
|---|---|---|---|---|
| ST-1 | fixed | `a_secret_value_is_in_no_drawn_tree_for_any_viewer`, the three rule tests below, the bound tests, and a `compile_fail` doctest on `Column` | `5518874` | new `core/src/state.rs`: the declaration (`Table`, `Column`, `Shown`, `Held`, `Cap`, `At`, `Touch`), what a part reports (`Counted`, `Row`), who looks (`Viewer`), and the one renderer (`list`, `table`) |

Each test was seen failing by breaking the line it holds (copies kept in `scratchpad/board/st1/`):

| What it holds | Test | Broken by |
|---|---|---|
| Rule 1: the view names no table; groups memory, disk, machine; tables in the order given | `the_view_draws_any_declaration_it_is_given_in_order` (tables declared only in the test) | drawing the groups in another order |
| Rule 2: each part counts itself; the list is drawn from `Counted` alone, and the cut says the part's count, not the rows handed in | `the_numbers_drawn_are_the_parts_own` | counting the rows handed in |
| Rule 3: a table's steps are checked like the lifecycle's places | `a_step_naming_a_function_not_in_its_file_is_found` (`Table::functions_not_in`) | finding nothing |
| P-23: a Secret value is drawn for no viewer (page, API, agent) | `a_secret_value_is_in_no_drawn_tree_for_any_viewer`, `the_owner_is_told_a_secret_column_exists_and_an_agent_is_not` | drawing a Secret cell's value |
| An agent gets a Personal table's count only | `an_agent_gets_only_the_count_of_a_table_with_a_personal_column` | giving the agent rows |
| A cell under a key no column declares is never drawn | `a_cell_no_column_declares_is_never_drawn` | (by construction: cells are looked up by declared key) |
| Empty, at the bound, over it | `an_empty_table_says_so`, `a_table_at_its_bound_is_drawn_whole_and_over_it_is_cut_and_says_so` | drawing every row |
| A column must say `shown` | doctest on `Column` (`compile_fail`), with its passing twin | - |

## Choices where the design was open (the smaller one, each)

1. **`At` instead of `Stage` in `Touch`.** The sketch has `stage: Stage`, but design 1.2 says
   many tables are written at start, on a tick, or on a request (a login), which are not stages
   ("stage" means only the six). `At` is `Stage(Stage)`, `Start`, `Tick` or `Request`.
2. **`Counted` gains `cap_in_use: Option<i64>`**, so the list can show "the parameter's name
   with its value in use" (1.5); `None` draws the default and says it is the default.
3. **Cells are keyed by column, not by position** (`Row::cell(key, value)`): a part cannot shift
   a Secret value under an Open column by miscounting, and an undeclared key is never drawn.
4. **No `state_rows_shown` parameter in core.** The renderer takes `most: usize`; the server
   declares the parameter with its others (P-T1 below). A parameter in core would land in the
   concepts index with no place to be set.
5. **No trait for "a part".** ST-4 owns the list of parts; core gives only `Counted` and `Row`.
   The lock half of rule 2 ("no two locks together") is ST-4's to test.
6. **The list is the same for every viewer** (names and numbers only); `Viewer` applies to one
   table's rows. Per-row filters (an agent's own token, its own plans' content, 1.5) are the
   owning part's: it hands the renderer only the rows that viewer may have.
7. **An agent never gets a Personal table's rows**, also for a token with `people_tokens`; the
   owner's call (section 7, item 6) can widen it later in `Viewer::gets_rows`.
8. **The list links with a caller's function** (`open: &dyn Fn(&'static Table) -> M`): `Action`
   has no variant for a state table and is not this lane's file.

## Decisions to propose

- **P-T1**: `state_rows_shown` (default 200, rows) is declared in `server/src/config.rs`
  `PARAMETERS` by ST-6, and passed as `most`.
- **P-T2**: `At` (stage, start, tick, request) is the word for "when a table is touched".

## Glossary rows added

A new section "Words added by the state view's first story": the state; table (of the state);
state view; cap (of a table); open, personal, secret; counted.

## Needs from others

None.

## Seen for other lanes or the architect

- ST-2 and ST-4 can now declare a `static Table` beside their owner, report `Counted` and copy
  out `Row`s; their tests can call `Table::functions_not_in(&source_text)` for rule 3.
- ST-6 to ST-8 draw with `state::list` and `state::table`; the API can serialise `Table` and
  `Counted` (both `Serialize`).

## The gate

`scripts/check.sh` exits 0 on this branch (`dev/firmware` had not moved): 2,048 tests pass, 1
ignored, 0 failed; the structure test passes, with no new block written twice. The board binary
was 8,316,072 bytes at `cdd89bc` and is 8,317,768 now (+1,696, which is the glossary's new rows:
the page embeds `GLOSSARY.md`; core's new module is not linked yet, because nothing calls it).
Supply chain: not checked (cargo-deny and cargo-audit are not installed).

The first run failed one test that is not in this lane's files:
`blocklist::dnsmasq_hosts::tests::a_list_full_of_names_the_router_needs_is_read_quickly_and_keeps_only_a_few`
took 10.1 s against its 10 s bound, at a load average of 130 (the other lanes were building).
Run alone, it passes in 4 s, and the second full run passed. For the shield lane: the bound is
close to the edge when every lane builds at once.
