# Swarm: ux builder (wick's own look)

Member: ux builder. Worktree `wick-router-s6`, branch `dev/swarm-ux`, from `dev/firmware` at
`af11ea6`; `dev/firmware` at `97529b1` merged in (the lead asked), so the concepts page, metrics,
folds and the channel map are drawn with this look.
Goal (the owner): "glassmorphic, liquid glass, iOS 27 UX … mastered the elements and components …
Since we are drawing everything, they expect UI to be fluid and follow user experience."
Scope after decision A145: wick's own design system (tokens, components, glass, motion) and the
Simple layout's look, which is also the default for Tabs and Side menu until the look member's
DD-WRT and LuCI skins land. Only how things look and move changed; no page says or does
anything different.

## Round 1

### What was built

| Part | Where | What |
|---|---|---|
| Tokens | `core/src/theme.rs` | Day and night palettes; the **air** (background, three glows and how strong they are); glass **materials** (card, well, bar, lens: tint, alpha, blur, saturation) with `Material::over` so a test can lay glass over the air; type steps (`TypeStep`: size from phone to laptop as `clamp()` in rem, leading, tracking, weight, named as Apple's text styles); spacing; concentric radii; touch size 44; elevation (`Shadow`); springs in Apple's two numbers (`Spring { damping, response }`) that become CSS `linear()` curves sampled from the spring's own motion, with their settle time; durations; the system font stacks (nothing downloaded). |
| Stylesheet | `server/src/style.css` (new) | The rules, written to be read, minified once at start (`html::minify`). Three layers: tokens (written by `html::stylesheet` from theme.rs), **hooks** (component custom properties), rules that read only hooks and tokens. Phone first. 47,915 bytes as served (about 10.6 KB if it were compressed; wickd sends it plain). |
| Markup | `server/src/html.rs` | `data-layout` on `<html>`; the top bar (brand mark, mode badges, tools with the current one marked, "Layout and theme" folded under one button, Log out); switches from toggles (`class="switch" role="switch"`); segments from short choices (2 to 4 options, each at most 16 characters, only when one is chosen now, so the form always sends an answer: a radio group labelled by the field's name); a number's unit inside its field; red undo, turn down, revoke and sign-out-everywhere buttons; numeric table columns right-aligned (a column whose every filled cell is one number with a short unit; a dash counts as empty); a plan's "What changes" table marked `diff` with `was` and `will` cells; the help body wrapped in `.help-body`. |
| Live graphs | `server/src/graphs.rs` | A card per connection, gridlines at a quarter, half and three quarters, a soft fill under the received line, lines that keep their width (`non-scaling-stroke`), the pace links as a segmented control. |

### The look, in short

- **Glass over lit air.** The page is a lit wall (pale sky, lilac and mint glows by day; deep
  blue, violet and teal by night, and faint rings of signal from the top left corner, where the
  router's mark sits). It is fixed, so the glass slides over it while you scroll.
- **Layers** (Apple's hierarchy): cards are the content layer (blur 20, saturate 160 %); the top
  bar, the tab bar, the side menu, banners and sheets float above (blur 28, saturate 180 %,
  deeper shadow); wells inside a card (inputs, code) are tinted, never blurred (glass on glass
  muddies); the **lens** is the raised pill: the current tab, a chosen segment, a plain button.
  Every glass surface has a bright rim on top (a masked gradient border) and a sheen.
- **Type**: the system font (San Francisco on Apple devices), sizes as `clamp()` in rem, tighter
  tracking as text grows, `tabular-nums` for numbers, balanced headings.
- **Motion**: springs, not durations. The default spring (damping 1, response 0.3 s) folds
  details open (`::details-content` with `interpolate-size`); a switch's knob springs across with
  a small bounce (damping 0.75). Cross-document view transitions keep the bar, the menu and the
  title still while the content changes; the current tab's lens, the side menu's current item and
  the current tool slide to their new place. Press feedback on pointer-down (scale 0.97). Hover
  only where a pointer hovers. Nothing blocks input.
- **Layouts**: Tabs: a glass segmented bar, the open tab's pages on a quieter strip below. Side
  menu: a sticky glass panel of folding sections. Simple: each section a small glass card of
  rows with chevrons, packed in columns. On a phone the tools float at the bottom as a tab bar.
- **Phone**: a three-column table (what, expert term, now) reads as a settings list (name and
  term left, value right; column names kept for screen readers); wider tables scroll inside
  their card, edge to edge, each column at least 6.5em; no page is wider than the screen at 375
  or 390 px (measured on `/`, Wi-Fi, Devices, Concepts, a place page, Guide, Lifecycle,
  Gatekeeper).

### Hooks for skins (decisions to propose)

For the look member's DD-WRT and LuCI skins (A145). Propose as a decision: **a skin is a separate
stylesheet keyed on `html[data-layout=tabs|sidebar|simple]` that sets hooks and may add rules;
it never edits wick's rules.**

- The key: `<html data-layout="tabs|sidebar|simple">` on every framed page (from the layout's
  frame shape, so a new layout of the same shape gets the same skin). The live graphs page says
  `simple`.
- Hooks (custom properties on `:root`, every rule reads them):
  - air: `--air-color`, `--air` (the glows), `--air-rings`, `--ring`;
  - corners: `--corner` (`squircle`; `round` for plain), `--card-radius`, `--bar-radius`,
    `--field-radius`, `--btn-radius`, `--panel-radius`;
  - cards: `--card-fill`, `--card-filter` (`none` = solid), `--card-edge`, `--card-rim` (`none`
    = no light edge), `--card-sheen`, `--card-shadow`, `--card-pad`;
  - floating bars and sheets: `--bar-fill`, `--bar-filter`, `--bar-edge`, `--bar-rim`,
    `--bar-sheen`, `--bar-shadow`, `--float-shadow`, `--sheet-fill`;
  - pills: `--lens`, `--lens-shadow`, `--track`, `--chip-fill`, `--current`;
  - fields and buttons: `--field-fill`, `--field-edge`, `--field-height`, `--field-width`,
    `--btn-height`, `--btn-fill`, `--btn-edge`, `--btn-primary-fill`, `--btn-primary-glow`;
  - inner surfaces: `--panel-fill`, `--panel-edge`, `--tile-fill`, `--code-fill`, `--hairline`;
  - geometry: `--gutter`, `--sticky-top`.
- Stable class hooks: `header.top`, `.brand`, `.brand .mark`, `.modes`, `nav.tools`, `.account`,
  `details.display` (the layout and theme sheet), `.frame.tabs|.sidebar|.simple`,
  `nav.menu.tabs|.sidebar|.simple`, `ul.tabbar`, `ul.subtabs`, `ul.parts`, `li.current`,
  `li.not-here`, `main`, `aside.banners`, `.card` (and `.card .card`, a panel), `.row`,
  `.column`, `.badge.ok|warning|problem|neutral`, `button.primary|secondary|destructive`,
  `form.settings`, `.field` (`.is-toggle`, `.is-choice`, `.has-problem`), `input.switch`,
  `.segmented`, `.number` with `.unit`, `details.help` with `.help-body`, `details.advanced`,
  `details.lines`, `details.fold`, `.table-wrap`, `table.rows`, `table.diff` with `td.was` and
  `td.will`, `td.num`, `dl.metrics .metric`, `.guide`, `svg.graph`, `svg.graph.channel-map`,
  `.pace`, `.qr`, `.tiles`/`.tile` (for numbers drawn as cards).
- Proposed: **numbers on a card** use `dl.metrics` (the ui member's) or `.tiles`/`.tile` with
  `.value`, `.unit`, `.label`, so a new kind of number gets the look without a new rule.
- Proposed: **a glass rule never sits on a structural selector alone**: blur, fill, rim and
  shadow come from hooks, so `--card-filter: none` turns every card solid in one line.

### Contrast (WCAG 2.2 AA), measured

Two ways. **The token model** (`theme.rs` tests, run by `cargo test`): every text colour (text,
muted, accent, ok, warning, problem) against the bare air at its plainest and at each glow's
brightest, the air at a shadow's edge, a card over each, a well in each card, a bar over each, a
lens on each card and bar, and the solid surface; badge text on its own tinted pill; button text
on both ends of the primary fill; control outlines, the switch track and the focus ring at 3:1;
the graph lines at 3:1. All pass.

**On the rendered glass** (`measure.js` below): every run of text on 9 pages, in 4 views, against
the darkest and lightest pixel actually behind it (a screenshot with all text made transparent);
large text needs 3, the rest 4.5. Text inside a closed disclosure is not counted.

| View | Pages | Runs of text | Below AA | Lowest |
|---|---|---|---|---|
| desktop, light | status, job, plan, guide, side menu place, simple, graphs, lifecycle, concepts | 2,790 | 0 | 4.92 (a "nothing" badge) |
| desktop, dark | the same | 2,790 | 0 | 4.90 (the primary button) |
| phone, light | the same | 2,017 | 0 | 4.86 (a "nothing" badge) |
| phone, dark | the same | 2,017 | 1* | 4.91 (the primary button) |

\* One run at 4.10 lies under the floating tab bar in a 6,000-px-tall capture (y 5,913): the
measured "background" is the bar, not what the text sits on when scrolled to. Three such runs
were seen across the rounds of measuring, all at the bottom of tall captures.

Changes the measuring forced: the day glows were made paler and the accent a little deeper
(`#0a54bc`); shadows were made gentler (a banner's shadow darkened the air under it); the night
muted text and accent were made lighter; the night lens thinner (11 %); chips and the open tab's
pages sit on glass or a lens, not on bare air; at night the "On this page" chips are thick glass
(`light-dark()`), and the current menu item is white.

### Screenshots

All under `/private/tmp/claude-501/-Users-kaush-Downloads-Dev-dry/79b47f11-c5db-4950-92e2-1e570bd5b73e/scratchpad/swarm-ux/`:

- `shots/round1-final/`: `<page>-<view>.png` for status, job (Wi-Fi), plan, guide, place-tabs,
  place-sidebar, job-sidebar, simple, graphs, lifecycle, concepts; views desk-light, desk-dark,
  phone-light, phone-dark (tall windows, not stitched); close-ups `job-form-*.png` (the settings
  form) and `plan-diff-*.png` (What changes).
- `shots/round1-final/states/`: the layout and theme sheet open (`sheet-*.png`), an open select's
  list and an open help (`picker-help-*.png`), a focus ring (`focus-*.png`), more contrast
  (`contrast-more.png`), forced colours (`forced-colors.png`).
- `shots/round1-final/contrast.json`: the measurement above. `shots/r0-before/`: before.
- Scripts: `shoot.js`, `states.js`, `measure.js`, `width.js` (page width at 375 and 390).

### Tests

- `core/src/theme.rs` (13): mixing and saturating like the browser; every text colour on every
  layer of glass; badge text on its tinted pill; control, switch and focus outlines; graph lines;
  bars thicker than cards and wells never blurred; a still spring never passes its target and a
  bouncy one passes a little; a spring as a CSS curve from 0 to 1; type sizes as `clamp()` in rem
  (a phone's body text at least 16 px); concentric corners and 44-px targets; CSS-ready colours.
- `server/src/html.rs` (7 new): the stylesheet is small, minified and fetches nothing; it honours
  reduced motion, reduced transparency, more contrast and forced colours, and has view
  transitions and the token springs; `minify`; every layout's page carries `data-layout`, marks
  the tool in use and the theme in use; short choices as segments and the rest as lists (and a
  value no segment holds stays a list); a toggle is a switch and an undo is red; numeric columns
  and a plan's changes.

### Gates

`scripts/check.sh`: fmt, clippy `-D warnings`, 1,493 tests on the round-1 commit, board build.
Supply-chain tools are not installed (the script says so). Board binary: about 6.95 MB at
`af11ea6` (the rules' figure); **7,021,768 bytes** with round 1 (budget 8,000,000).
After merging dev/firmware at `aa847bf` (the concepts page, metrics, the wifi, engineer and
compare work): all gates pass, **1,599 tests**, board binary **7,228,872 bytes**. The first
merge (at `97529b1`) failed `the_concepts_index_matches_the_code`; that came with dev/firmware at
that commit (its docs and code disagreed) and was fixed there by the next commits.

### Needs from others

- **guard (`server/src/guard.rs`)**: every response carries `cache-control: no-store`, the
  stylesheet too, so a phone downloads its 48 KB on every page. Ask: let `/style.css` and
  `/keep.js` be cached (`cache-control: public, max-age=31536000, immutable` with a versioned
  path such as `/style.css?v=<hash of the sheet>`; the hash is known at start). The
  `cross-origin-resource-policy: same-origin` header is right and stays.
- **look member**: key skins on `html[data-layout]` and set the hooks above; tell me any hook
  that is missing rather than overriding a rule.
- **look member**: on the Side menu place page (`/old/sidebar/1`), the dark-bar skin's grey notes
  (`#808080`) measure 3.95:1 on white and 3.75:1 under the table headings (AA wants 4.5 for
  small text): faithful to the old product, but below AA. The Tabs skin was not measured.
- **guard / main**: compress text responses (the stylesheet is mostly a repeated prefix).
- **ui member**: a table kind would be cleaner than finding a plan's diff by its expert column
  names ("old value", "new value"): propose `Node::Table` gaining an optional purpose, or a
  `Node::Changes`.

### Glossary rows (proposed, not added)

| Word | Means | Expert term |
|---|---|---|
| the air | the lit background every page floats over | backdrop |
| glass | a see-through layer that blurs what is behind it | material, `backdrop-filter` |
| lens | the raised pill that marks what is chosen | selected state indicator |
| hook | a named style a skin may change | CSS custom property |

### After the skins landed (dev/firmware at `d7e3f0f`, A145, A149)

The look member's skins draw Tabs (blue-tabs, DD-WRT) and Side menu (dark-bar, LuCI); Simple
and the pages with no frame (live graphs, login, backups) keep wick's own look. Merged into
this branch, with these choices:

- **Neither look reaches the other.** `<html>` on a skinned page carries the skin's class and
  `data-skin="<name>"`. `html::stylesheet` now writes the tokens, then the plain base the skins
  were drawn on (`server/src/base.css`: wick's first rules with its first palette and sizes,
  kept as they were) only for `html[data-skin]`, then wick's look (`style.css`) only for every
  other page. `html::scoped` does this by selector, through `:where()`, so no rule gets stronger
  than it was written (tests: `the_skins_base_and_wicks_look_never_reach_each_other` walks every
  selector of both; `scoping_keeps_each_rule_as_strong_as_it_was_written`).
- **A skin's markup is what it was drawn for.** A skinned page gets the old top bar
  (`skin_header`: badges and tools straight in the bar, the picker inline, the menu inside it for
  dark-bar) and plain controls (a list, not segments; a checkbox, not a switch:
  `Pen::plain_controls`). `div.actions`, `.glance` and `.help-column` get no rule from wick's look
  (the test checks the look's rules never name them).
- **Checked:** five skinned pages (Tabs: status, Wi-Fi, a place page; Side menu: a place page,
  Address pool) in three views (desktop light and dark, phone) are pixel for pixel the same as
  dev/firmware drew them (`skins.js`, `compare.js`: 0.00 % of pixels differ on all 15).
- **Cost:** the scoping repeats a prefix on every selector: the stylesheet is 71 KB as served
  (about 12 KB compressed). wickd sends it neither compressed nor cached (see needs).
- **Gates after this merge:** `scripts/check.sh` passes, 1,614 tests, board binary 7,291,864
  bytes (budget 8,000,000).

So the **hooks** above are wick's look's own; a skin needs none of them. Propose as a decision:
**`html[data-skin]` is the line between a skin and wick's look; `base.css` belongs with the
skins** (the look member may change it; wick's look never reads it).

Contrast on wick's look after the merge (Simple layout and frameless pages; same method):
desktop light 0 below AA (lowest 4.96), desktop dark 0 (4.90), phone light 0 (5.05), phone dark 0
real (two runs under the floating tab bar in a 6,000-px capture, as before). Screenshots:
`shots/round1-simple/` (same names as above, every page in the Simple layout) and
`shots/skins-firmware/`, `shots/skins-ux/` (the pixel check).

### Open issues (for round 2)

- The "?" moves down one row when its help opens (the help spans the field's width under the
  name). A popover would not move, but it would cover the input it explains, and without script
  it cannot close by clicking elsewhere.
- Column names do not stay in sight on long tables: a sticky header needs the table out of its
  scroll box, which a wide table needs. Possible with scroll-state container queries later.
- View transitions and the spring motions are not visible in still screenshots; the critic
  needs a live browser (Chrome 126+ for cross-document transitions).
- Progressive parts: the drawn select list (`appearance: base-select`) and continuous corners
  (`corner-shape`) are Chrome only; other browsers show the native list and round corners.
- The keep-countdown and agent-waiting banners were styled from their markup (sticky on wide
  screens when they hold a button) but not seen live: they need apply mode or an agent's plan.
- The live graphs page has no top bar (as before); in the simulated machine every line is 0.
- The concepts page is long; the area cards could fold, but folding changes what is open,
  which is the ui member's call.
- New words on a page: "Layout and theme" (the button that opens the picker).

## Round 2

From the critic's round-1 notes (`scratchpad/ux-critic/round1/notes.md`, score 5/10), in the
lead's order. dev/firmware merged twice (`ec0a52b` the monitor; `6f37dab` its `tail` class).
Screenshots: `shots/r2a/`, `r2b/`, `r2c/`, `r2d/` (pages and `states/` in each), measured on the
headless shell.

| # | Note | Before | After |
|---|---|---|---|
| 1 | Simple's menu heads every page | title at y 673 (d1280), ~3 screens of menu on a phone | the page comes first on every Simple page; the menu follows it (DOM order, so focus order matches); only the section holding the page is open, all of them on the status page; title at y ≈ 145 (`r2a/job-desk-light.png`, `r2b/states/menu-after-*.png`) |
| 2 | Phone sheet off the left edge | "ut", "mple (what…" cut | a fixed bottom sheet 12 px from each side, above the tab bar, opaque (`--sheet-fill: var(--surface)`) (`r2a/states/sheet-phone-*.png`) |
| 3 | Glass that does not blur | tab bar and menu cards sharp-through (`view-transition-name` on ancestors) | names only on leaves (a link, the title) and on the top bar from 720 px, where nothing inside it is glass; arrival a plain fade; test `view_transition_names_sit_only_on_leaves` (`r2a/states/tabbar-phone-light.png`: the row under the bar is blurred) |
| 4 | Double edge at corners | rim 1 px inside, round in a squircle | rim `inset: -1px`, `corner-shape: var(--corner)`: on the border, the same curve |
| 5 | Tablet bar cuts the tools | "How a" at 768 | the sheet button is its sign alone below 1024; the mark stands for the name below 800 (name still read out); all four tools at 720 and 768 (`r2b/states/bar-720-*.png`, `r2a/states/bar-768-*.png`) |
| 6 | Numbers break from units; moments mid-token | "-111 / dBm", "2026-12- / 01T…" | in a table a number and its short unit are joined by a no-break space (`html::keep_together`, cells only); a column of ISO moments is `td.time`; `num` and `time` cells and their paragraphs never wrap (`text-wrap: pretty` had re-enabled wrapping inside them) (`r2b/states/devices-*.png`) |
| 7 | Row actions drawn as chips | Wake/Pause 32 px chips, wrapping | the chip rule skips `.button`; a cell's buttons stay on one line |
| 8 | Menu rows | blue hover above the current lens; curled separators; 36 px | hover `text / 5 %`; straight inset hairlines (`::before`), none around the current row; 44 px rows and headings on touch |
| 9 | Frameless pages ignore the theme | `/graphs` light in a dark session | one head, `html::bare_page_start` (theme cookie, `data-layout`, `viewport-fit`), used by live graphs, a backup to bring back, settings from DD-WRT and logging in |
| 10 | Forms ≥ 720: two edges, far "?", jumping "?" | text left at 34rem, switches far right, "?" on its own row when open | one row per field: name (9–15rem), control (to 34rem, one left edge), "?"; open help is `display: contents` so the "?" stays and its words take the row under the control (fallback for browsers without `::details-content` included); the "?" is quieter; a hovered open "?" keeps its fill (`r2a/states/form-help-*.png`) |

Also from the notes: 11 not done (see open issues); 12 live graphs: no box, a base line, the top
line's value at its top left, received and sent figures in their lines' colours (same words); 13
login: a 420 px card centred, the mark, the chosen theme (`r2c/login-*.png`); 14 reading lines at
most 75 characters; 15 card `h2` a step above body (1.18 × headline), a panel's `h2` and a card's
`h3` below it, large-title tracking -0.01em; 16 three-column tables share one column grid
(fixed layout, 34 % / 30 %); 17 metric tiles 150 px, state as a dot before the name (no bent
stripe); 18 at 1440 the content is 1240 px and the bar matches it; 19 a scroll edge above the
floating bar (only where there is a bar); 21 dark chosen segment brighter, group transitions at
the spring's own length, the title morph keeps its letters' shape, commands scroll instead of
breaking a path, disabled controls styled.

**The monitor's block** (`pictures.rs`): history plot as a quiet field without a box, lines that
keep their width, `p50` dashed, `.tail` dotted amber, misses red, caption with tabular numbers;
the drops timeline with caption-size lane names and time marks; a drop's sentence sits beside its
badge from 560 px and under it on a phone (`r2d/status-*.png`, `r2d/history-*.png`).

**Phone widths:** no page is wider than the screen at 375 or 390 px in Simple, Tabs or Side menu
(`/`, Blocklist, Wi-Fi, Devices, Concepts, Health checks, Gatekeeper, Usage, System;
`width2.js`).

**Contrast** (rendered glass, Simple layout and frameless pages): no run of text below AA in any
view (lowest: desktop light 4.93, desktop dark 4.85, phone light 4.86, phone dark 4.57); one run
measured 3.28 lies under the floating tab bar in a 6,000-px capture (y 5,925), as in round 1
(`r2d/contrast.json`).

**Size:** `style.css` source 61,338 bytes (54,704 at round 1; about 1.6 KB of it the monitor
member's rules); served 79,089 bytes, 14,043 compressed.

### Open issues after round 2

- 11, wide tables on a phone: they scroll inside their card with no sign that they do; scroll
  shadows or stacked rows (`data-label`) next.
- 12, the live graphs page still has no top bar (it is drawn outside the frame) and no time axis;
  drawing it through the frame needs the page built as nodes, with the pictures added after.
- 20, the phone tab bar's "How a change happens" is three short lines; a shorter tab name is the
  ui member's call.
- The concepts page's two-column job panels still leave holes beside a short panel.
- `new_end.rs` (a tunnel's new end) still writes its own head without the chosen theme.
- Lifecycle as a timeline, the 404 page, the guide's chapter list as rows: not started.

**Gates after round 2** (dev/firmware `6f37dab` merged): `scripts/check.sh` passes, 1,717 tests,
board binary 7,641,608 bytes (budget 8,000,000; dev/firmware was 7,631,184).
