# The pages builder's record, second round, step A

Lane: `dev/b5-pages`, from `dev/firmware` at `d13cf98`; `dev/firmware` merged at `50110b2` before
the gate. Files: `server/src/pages.rs` (not the `/prefs` handler), the new `server/src/pages/status.rs`,
`packages/router/src/layout.rs`; in `server/src/html/rows.rs` the one hidden input of step A.1.
Lab server: `--machine simulated --dev --mode apply` on `127.0.0.1:8282`, settings and scripts
under `scratchpad/board/pages2/` (the critic's `r5-ux1.js` copied into `pages2/ux/` with its port
set by `WICK_BASE`). Each test was seen failing first.

| id | state | the test's name | commit | what changed, in one line |
|---|---|---|---|---|
| health's need 1 (blocks UI-17's "Open a door") | fixed | `pages::tests::a_suggested_line_edited_in_its_row_is_one_change`, `pages::tests::a_device_line_suggested_by_another_page_is_added_to_the_form` | 9e27f90 | the rows carry what they were drawn with (`<key>.drawn`); `rows_to_lines` reads an edit as a change from that, the stored value when it is absent |
| UX-29's rest (the look's need 1) | fixed | `layout::tests::a_page_opened_plainly_belongs_to_the_item_for_the_whole_job` | dd3f786 | `place_of` takes an item that opens the whole job first, then any that opens it |
| UX-39 (the look's need 5) | fixed | `handler_tests::apply_keep_and_undo_answer_with_the_changes_own_page_and_a_refusal_is_409` (one added line) | e2fecb9 | the applied page's card says only what to check; the Keep banner says the rest |
| UX-35's rest (the look's need 4) | fixed | `pages::tests::the_status_page_leads_with_four_tiles_and_folds_the_rest` | cde03a6 | four tiles under the title; what waits, how the network has been and a held guard stay open; every other card a shut fold |
| the held first guard on Status (install's need) | already there | `pages::tests` (K-86's, `held_guard_card`) | - | the Status page says the guard is held and the command that turns it on (K-86, `held_guard_card`); it moved with the Status page's shape to `pages/status.rs` |

## Numbers, before and after

- **Open a door** (Devices, Open a door, the door number in the suggested row, Check): before, the
  Check was refused "Doors was changed two ways at once" (health's record); after, no such refusal.
  The plan is then refused only for the known shared-mode table on the laptop ("table ip
  nm-shared-br-wick turns away every new connection", UI-3 and UI-21), so Apply and Keep could not
  be walked here. Steps to that Check: 4 (open Devices, Open a door, type the door number, Check);
  with Apply and Keep, 6, as health counted.
- `rows_to_lines`: a suggestion edited in its row plans the rows; the plain box edited alone still
  wins; both edited is still two values, refused by `Changes::check` (BB-L8); a post with no
  `.drawn` behaves as before.
- **UX-29**: `/c/gatekeeper` opened plainly in Simple: the rail lit "Hardening presets" before,
  "Gatekeeper (firewall)" after.
- **UX-39**: the applied page said "every step is undone" twice and "press Keep within N s" in its
  card before; once, in the banner, after.
- **UX-35** (the critic's `r5-ux1.js`, Status): **16.6 → 3.8 screens at 390 px, 10.2 → 2.5 at 1280**,
  7.8 → 1.8 at 1728; open cards 14 → 4, shut folds 0 → 10. The critic's target was 4 and 2.5.

## Decisions to propose

- **P-1.** A list drawn as rows carries what it was drawn with (`<key>.drawn`); "changed" means
  changed from what the page showed, so any page may pre-fill a row (a suggestion) safely. A
  `.drawn` value is never a setting.
- **P-2.** The Status page shows the router at a glance as tiles and folds the reference: only
  what waits, how the network has been and a warning stay open. The tiles' jobs and words are the
  layout's (`layout::STATUS_TILES`), so a layout file could name its own later.

## Glossary rows added

None.

## Needs from others

1. **look, `core/src/screen.rs` `overview_screen`** (optional, a cleaner seam): the tiles and the
   folds are made in `pages/status.rs` by reshaping the tree `overview_screen` returns (a card is
   kept open or folded by its first words). If `overview_screen` took the tiles and drew the job
   cards and "Every page" as `Node::Fold` itself, `status_tree` would only place the parts' cards.
   Nothing is broken without it.

## Lines in other lanes' files

- `server/src/handler_tests.rs` (shared): one added assertion line in
  `apply_keep_and_undo_answer_with_the_changes_own_page_and_a_refusal_is_409` (UX-39).
- `docs/engineering/concepts.md` section 4: one added row for `server/src/pages/status.rs`.
- `server/src/html/rows.rs`: the one hidden input (and its comment line) of step A.1.

## For the departments to check again

- Use: Devices, Open a door, the door number, Check (no "two ways"); Pause and Fixed address
  edited in their row.
- Critic: UX-29 (the rail on `/c/gatekeeper`), UX-35 (Status at 390 and 1280), UX-39.

## The gate

`scripts/check.sh` exits 0 on `cde03a6` with `dev/firmware` `50110b2` merged: compiler, no local
paths, no merge leftovers, formatting, clippy, **2,238 tests passed, none failed** (the structure
test among them), the one-minute release soak (8 clients, 0 broken, p99 41.8 ms), the board
binary. cargo-deny and cargo-audit: NOT CHECKED (not installed here).

Board binary (`aarch64-unknown-linux-musl`, release): **8,584,160 bytes** after, of 12,000,000.
Before: not built by this lane at `d13cf98`; the difference from part 1's 8,406,824 carries every
lane merged since.

# Step A2 (after step A merged at `21f0ca8`)

| id | state | the test's name | commit | what changed, in one line |
|---|---|---|---|---|
| the state lane's need 6 | fixed | `pages::tests::the_route_table_names_the_state_views_pages` | af9c0d6 | the table of routes at the top of `pages.rs` has `GET /state`, `GET /state/{table}`; the test reads every route `state/page.rs` adds |
| the bits lane's need | fixed | `lifecycle::tests::a_refused_plan_never_says_a_kept_secret_goes_to_none` | ad48fea, 38001cd, b2560ce | `setting_changes` adds the secrets' rows only for a ready plan; a refused plan no longer says "(hidden) → (none)" |
| A199 (the flow lane's P-2, UI-26) | not built | - | - | needs core (below) |

How each was seen failing: the route test said "the route table names GET /state"; the secret test
(Wi-Fi password kept, then a form with the password left empty and channel 999) found
`[Changed { label: "Password", before: "(hidden)", after: "(none)" }]`. A ready plan that changes
the password still says "(hidden) → changed (hidden)" (UI-9's test). The mend is the one place in
`lifecycle.rs` the coordinator gave; the file stays at its 1,500 lines.

## A199: what it needs

The "Is it you?" card is drawn in `pages.rs` (`confirm_page`), but nothing it can reach says why a
plan is high: core sets each step's impact from the way's declared `Change` (`Proposal::from_way`)
and keeps only the `Impact`, not the declared `does`; matching a command to its declaration
(`Allow::allows_program`, `allows_file`) is `pub(crate)` in core. Needed, in core
(`core/src/plan.rs`, `declare.rs`; the lifecycle lane's or the architect's call):

1. `Step` keeps the `does` of the high declared change it was rated by (`pub(crate) reason:
   Option<&'static str>`, set beside `impact` in `from_way`), with `pub fn reason(&self)`; and
   `Proposal::high_reasons(&self) -> Vec<&'static str>`, each reason once, in step order.
2. Then `pages.rs` `confirm_page` (this lane, a few lines): "The change to {title} is high impact:
   it {reasons joined}. Type your password to apply it.", and the general sentence only when the
   list is empty; `core/src/screen.rs` `approval_banner` and the plan page's waiting card (the
   look's files) the same.

## The gate (step A2)

`scripts/check.sh` exits 0 on `b2560ce` with `dev/firmware` `21f0ca8` merged: **2,247 tests
passed, none failed**, the soak (8 clients, 0 broken, p99 43 ms), the board binary
**8,682,200 bytes** of 12,000,000. cargo-deny and cargo-audit: NOT CHECKED (not installed).
Lines in other lanes' files this step: `server/src/lifecycle.rs`, the one place given (and its test).
