# The UI reference

Written by `crates/core/build.rs` from `themes/default/theme.toml` and the
files in `ui/`, at every build. Edit those, not this.

The four layers, each using only the one above it:

| Layer | Where | Says |
|---|---|---|
| Root | `themes/`, `ui/layout.md` | values for the whole app: colours, sizes, type; the frame |
| Elements | `ui/elements/` | what exists, the keys it takes, its looks and sizes |
| Objects + components | `ui/objects/`, `ui/components/` | what the server keeps; which elements show one |
| Pages | `ui/pages/` | what goes in which region, in order |

## How a line reads

| Written | Means |
|---|---|
| `- button: Save` | an element, its first value given on its own line |
| `- button.quiet.small: Save` | the element, its look, its size (path = name) |
| indented `- call: save-data` | the element's other values, by name |
| indented `- label: Hi` under one that holds | what it holds: elements, or its parts |
| `- project-card: {data.projects}` | on a page: one component per record kept in `projects` |
| indented `- only: group internet` under it | only the records whose `group` is `internet` |
| `- progress: {level}` | in a component: a number taken from the record's words (0 when they are not one) |
| `{title}` | in a component: the record's value; left out when blank |
| `{typed.title}` | in a press: what is typed in the input `called: title` |
| `{id}` | in a component's press: the record's id |

A file never sets a colour, a size or a corner: those are the root's (tokens,
frame). A difference needs a name: a new look in the element's file, which
every page then has.

## Root: tokens

In `themes/default/theme.toml`; every theme sets only what it changes. The
app applies them to everything at once (`bridge.rs`). The font family is a
preference (`set-preferences`, `font`), not a token: it is the person's.

| Token | For | Default (light) |
|---|---|---|
| `color-background-body` | Window behind everything | `#F1F4F7` |
| `color-background-surface` | Cards, panels and inputs | `#FFFFFF` |
| `color-background-muted` | Quiet fills: table headers, idle chips | `#E8ECF0` |
| `color-text-primary` | Body text | `#1D1D1F` |
| `color-text-secondary` | Hints and labels | `#6E6E73` |
| `color-text-disabled` | Disabled text | `#A4B0BC` |
| `color-text-accent` | Links and active navigation text | `#0066CC` |
| `color-accent` | Primary buttons and the focus ring | `#0A84FF` |
| `color-accent-hover` | Primary buttons under the pointer | `#0077ED` |
| `color-accent-muted` | Selection and active fills | `#0A84FF26` |
| `color-on-accent` | Text and icons on the accent | `#FFFFFF` |
| `color-border` | Hairlines between parts | `#0000001A` |
| `color-border-control` | Edges of inputs and controls | `#7D8894` |
| `color-overlay-hover` | Wash over anything under the pointer | `#0000000A` |
| `color-success` | Done, passed, saved | `#1E9E4A` |
| `color-warning` | Needs attention | `#C77700` |
| `color-error` | Failed or not allowed | `#E3193B` |
| `color-shadow` | Shadows under raised panes | `#0A1E3C14` |
| `color-glass` | Glass tint; its alpha is how clear the glass is | `#FFFFFF8C` |
| `color-glass-edge` | The rim of glass, where light catches it | `#FFFFFFB3` |
| `color-card` | A card on the work canvas: a lighter tint over its glass, with no blur of its own | `#FFFFFF66` |
| `color-highlight` | The bright line along a glass surface's top edge, where light catches it | `#FFFFFFF2` |
| `space-margin` | Space around the work canvas, between it and the window's edge (px) | `12` |
| `space-inset-sm` | Padding inside a small surface (px) | `8` |
| `space-inset-md` | Padding inside a medium surface (px) | `12` |
| `space-inset-lg` | Padding inside a large surface (px) | `16` |
| `space-gap-sm` | Space between children of a small surface (px) | `4` |
| `space-gap-md` | Space between children of a medium surface (px) | `8` |
| `space-gap-lg` | Space between children of a large surface (px) | `12` |
| `radius-sm` | Corners of a small surface (px) | `6` |
| `radius-md` | Corners of a medium surface (px) | `12` |
| `radius-lg` | Corners of a large surface (px) | `18` |
| `font-size-body` | Size of all text the app writes, unless an element sizes it (px) | `16` |
| `font-size-code` | Size of code and other fixed-width text (px) | `13` |
| `glass-blur` | How soft glass is: the blur, in hundredths of the picture's width | `2.5` |
| `picture-background` | The picture behind everything: a picture's name, or none | `none` |

## Root: the frame (`ui/layout.md`)

One section per region. Rows say `height`; columns say `width`, and may say
`min`, `max` (px; left out, the width), `resizable` and `overlay` (`yes` or
`no`: floats over the content at its edge, instead of beside it); the
content may say `min`. Any region but the content may say `shows`: what of
the app's own it shows before what a page puts there (`pages`: the list of
pages, a click opens one; `themes`: a dropdown of the themes; `variations`:
the shown theme's variations, one picked), or `nothing`; and `pages`: which
pages its list names, in order (`home as Dashboard, status`; left out, every
page, by its name).

A narrow window needs no rule of its own: the content keeps its `min`; the
end column narrows towards its `min`, then the start; still short, the end
folds into the content (after it), then the start (before it). Inside, each
element fills the width it is given, and a row wraps what does not fit. A
row's `height` is its least: when what it holds wraps, it grows.

| Region | Size | Min | Max | Resizable | Overlay | Shows |
|---|---|---|---|---|---|---|
| `header` | 44 | — | — | — | — | themes, variations |
| `start` | 240 | 160 | 420 | yes | no | pages |
| `content` | the rest | 320 | — | — | — | — |
| `end` | 280 | 200 | 480 | yes | no | — |
| `footer` | 44 | — | — | — | — | — |

## Elements (43)

Each is one file in `ui/elements/`, drawn by the library. The first value is
the words on the element's own line; the rest go inside it, by name. The
first look and size are the ones it has when none is asked for.

### accordion

Sections that open and close, one at a time.

Holds: `section` parts: its words, then elements inside

```markdown
- accordion
  - section: What is a theme?
    - label: A name, and the colors it sets.
  - section: What is a variation?
    - label: Light or dark.
```

### alert

Tells the person something they should know.

| Key | Takes |
|---|---|
| `text` | text (on its own line) |
| `title` | text, optional |

Looks: `info` (default), `success`, `warning`, `error` · Holds: nothing

```markdown
- alert: The theme is kept.
  - title: Saved
```

### avatar

Stands for a person, by the first letters of their name.

| Key | Takes |
|---|---|
| `name` | text (on its own line) |

Sizes: `medium` (default), `small`, `large` · Holds: nothing

```markdown
- avatar.small: Ada Lovelace
```

### badge

A count, on the corner of what it holds.

| Key | Takes |
|---|---|
| `count` | number (on its own line) |

Holds: any elements

```markdown
- badge: 3
  - avatar: Ada Lovelace
```

### breadcrumb

The way here, from the top.

Holds: `crumb` parts: its words

```markdown
- breadcrumb
  - crumb: State
  - crumb: Themes
  - crumb: Terminal
```

### button

Does one thing when pressed.

| Key | Takes |
|---|---|
| `label` | text (on its own line) |
| `call` | tool: the lines inside are what it is called with |

Looks: `primary` (default), `quiet`, `danger` · Sizes: `medium` (default), `small` · Holds: nothing

```markdown
- button: Primary
```

### card

A box with a title, around things that belong together. Its first look, glass, is the theme's: a theme's `components.md` may pick another. Success, warning, danger and quiet are glass tinted with the colour of how the thing it holds stands.

| Key | Takes |
|---|---|
| `title` | text, optional (on its own line) |

Looks: `glass` (default), `filled`, `outlined`, `plain`, `success`, `warning`, `danger`, `quiet` · Holds: any elements

```markdown
- card: button
  - row
    - button: Primary
    - button.quiet: Quiet
    - button.danger: Danger
    - button.small: Small
```

### checkbox

Ticked or not.

| Key | Takes |
|---|---|
| `label` | text (on its own line) |
| `on` | yes or no |

Holds: nothing

```markdown
- checkbox: Ticked
  - on: yes
```

### clipboard

Copies its words when pressed.

| Key | Takes |
|---|---|
| `text` | text (on its own line) |

Holds: nothing

```markdown
- clipboard: Copied from skeleton
```

### collapsible

Words that show or hide what is under them. Collapsibles of one group on a page open one at a time: opening one closes the others.

| Key | Takes |
|---|---|
| `title` | text (on its own line) |
| `open` | yes or no |
| `group` | text, optional |

Holds: any elements

```markdown
- collapsible: More about it
  - open: yes
  - label: It was hidden.
```

### color-picker

Picks a color.

| Key | Takes |
|---|---|
| `label` | text, optional (on its own line) |

Holds: nothing

```markdown
- color-picker: Accent
```

### command

A list to search, and pick from.

| Key | Takes |
|---|---|
| `placeholder` | text, optional (on its own line) |

Holds: `item` parts: its words, then a `call` inside

```markdown
- command: Find a command
  - item: Light
    - call: set-preferences
      - variation: light
  - item: Dark
    - call: set-preferences
      - variation: dark
```

### description-list

Names, each with what it stands for.

Holds: `entry` parts: its words, then elements inside

```markdown
- description-list
  - entry: Theme
    - label: Cat
  - entry: Variation
    - tag: dark
```

### dialog

A box over the page, open until it is closed. Its words open it.

| Key | Takes |
|---|---|
| `opens` | text (on its own line) |
| `title` | text |

Holds: any elements

```markdown
- dialog: Dialog
  - title: A dialog
  - label: It stays until it is closed.
  - input: Type here
```

### empty

Says that there is nothing here yet, and what to do about it.

| Key | Takes |
|---|---|
| `title` | text (on its own line) |
| `about` | text, optional |

Holds: any elements

```markdown
- empty: No projects yet
  - about: A project you add shows here.
  - button: Add one
```

### form

Named fields, one under another.

Holds: `field` parts: its words, then elements inside

```markdown
- form
  - field: Name
    - input: Your name
  - field: Variation
    - select
      - option: Light
      - option: Dark
```

### hover-card

More about some words, shown while the pointer rests on them.

| Key | Takes |
|---|---|
| `text` | text (on its own line) |

Holds: any elements

```markdown
- hover-card: Or on these words
  - label: More about them.
```

### icon

A small picture that says what something is, by its name in the app's set (`globe`, `wifi`, `shield`...). A name the set lacks shows a question mark, so the gap is seen, never a blank.

| Key | Takes |
|---|---|
| `name` | text (on its own line) |

Looks: `quiet` (default), `primary`, `success`, `warning`, `danger` · Holds: nothing

```markdown
- icon: globe
```

### input

A box to type one line in.

| Key | Takes |
|---|---|
| `placeholder` | text, optional (on its own line) |
| `called` | text, optional |
| `starts` | text, optional |

Holds: nothing

```markdown
- input: Your name
```

### kbd

A key, or keys pressed together: `cmd-k`.

| Key | Takes |
|---|---|
| `keys` | text (on its own line) |

Holds: nothing

```markdown
- kbd: cmd-k
```

### label

Words, with quieter words after them.

| Key | Takes |
|---|---|
| `text` | text (on its own line) |
| `secondary` | text, optional |

Holds: nothing

```markdown
- label: Gallery
  - secondary: every element, in every look and size
```

### link

Words that open a web page.

| Key | Takes |
|---|---|
| `text` | text (on its own line) |
| `address` | text |

Holds: nothing

```markdown
- link: The component library
  - address: https://github.com/longbridge/gpui-component
```

### markdown

Words written in Markdown, drawn as a document: headings, lists, tables and code. A link to another Markdown file calls `opens`, with the link's address as `path`; a link to a web page opens it.

| Key | Takes |
|---|---|
| `words` | text (on its own line) |
| `opens` | tool: the lines inside are what it is called with |

Holds: nothing

```markdown
- markdown: Words in **Markdown**: a heading, a `code` span, and a [link](https://www.gpui.rs).
```

### menu

Choices that open under the words pressed.

| Key | Takes |
|---|---|
| `label` | text (on its own line) |

Holds: `item` parts: its words, then a `call` inside

```markdown
- menu: Menu
  - item: Light
    - call: set-preferences
      - variation: light
  - item: Dark
    - call: set-preferences
      - variation: dark
  - item: Does nothing
```

### notification

A note in the window's corner, there for a moment. Its words show it.

| Key | Takes |
|---|---|
| `label` | text (on its own line) |
| `message` | text |
| `title` | text, optional |

Looks: `info` (default), `success`, `warning`, `error` · Holds: nothing

```markdown
- notification: Info
  - message: The theme is kept.
  - title: Saved
```

### pagination

Goes from page to page.

| Key | Takes |
|---|---|
| `pages` | number (on its own line) |

Holds: nothing

```markdown
- pagination: 9
```

### popover

A small box that opens by the words pressed.

| Key | Takes |
|---|---|
| `opens` | text (on its own line) |

Holds: any elements

```markdown
- popover: Popover
  - label: It opens by its button.
  - checkbox: It remembers
```

### progress

How far something has come, out of 100. Its first look is the accent; the others are the colours of how a thing stands.

| Key | Takes |
|---|---|
| `percent` | number (on its own line) |

Looks: `accent` (default), `success`, `warning`, `danger`, `quiet` · Holds: nothing

```markdown
- progress: 60
```

### radio

Picks one of a few, all in view.

Holds: `option` parts: its words

```markdown
- radio
  - option: Small
  - option: Medium
  - option: Large
```

### rating

Stars, out of five.

| Key | Takes |
|---|---|
| `stars` | number (on its own line) |

Holds: nothing

```markdown
- rating: 3
```

### row

Puts elements side by side.

Holds: any elements

```markdown
- row
  - button: Primary
  - button.quiet: Quiet
  - button.danger: Danger
  - button.small: Small
```

### select

Picks one of many, from a list that drops down.

Holds: `option` parts: its words

```markdown
- select
  - option: Light
  - option: Dark
```

### separator

A line between what is above and what is below.

Holds: nothing

```markdown
- separator
```

### sheet

A panel from the window's side, open until it is closed. Its words open it.

| Key | Takes |
|---|---|
| `opens` | text (on its own line) |
| `title` | text |

Holds: any elements

```markdown
- sheet: Sheet
  - title: A sheet
  - label: It comes from the side.
  - switch: It remembers
```

### shimmer

Words that shine while something is under way.

| Key | Takes |
|---|---|
| `text` | text (on its own line) |

Holds: nothing

```markdown
- shimmer: Reading the state...
```

### skeleton

Holds the place of words not here yet.

Holds: nothing

```markdown
- skeleton
```

### slider

Picks a number from 0 to 100.

| Key | Takes |
|---|---|
| `start` | number (on its own line) |

Holds: nothing

```markdown
- slider: 40
```

### spinner

Turns while something is under way.

Sizes: `medium` (default), `small`, `large` · Holds: nothing

```markdown
- spinner.small
```

### stepper

The steps of something, and the one it has come to.

Holds: `step` parts: its words

```markdown
- stepper
  - step: Make
  - step: Set
  - step: Share
```

### switch

On or off.

| Key | Takes |
|---|---|
| `label` | text (on its own line) |
| `on` | yes or no |

Holds: nothing

```markdown
- switch: Dark
  - on: yes
```

### tab

Several things in one place, one at a time.

Holds: `tab` parts: its words, then elements inside

```markdown
- tab
  - tab: Page
    - label: What the first tab shows.
  - tab: Themes
    - label: What the second tab shows.
```

### tag

A short word that marks what something is. Given a call, pressing it does that (a chip that leads to its page).

| Key | Takes |
|---|---|
| `text` | text (on its own line) |
| `call` | tool: the lines inside are what it is called with |

Looks: `primary` (default), `quiet`, `success`, `warning`, `danger` · Sizes: `medium` (default), `small` · Holds: nothing

```markdown
- tag: Primary
```

### tooltip

A hint about what it holds, shown while the pointer rests on it.

| Key | Takes |
|---|---|
| `text` | text (on its own line) |

Holds: any elements

```markdown
- tooltip: What the button does
  - button: Rest here
```

## Objects

What the server keeps, one file each in `ui/objects/`: `## values` (each
`text`, `text, optional` or `list`, commas between), then `## place`, where
they are kept. Every record also has an `id`. A place marked `- live: yes`
is filled by the app while it runs (`live.rs`) and never saved; the rest
ship from `ui/data/<place>/` and are saved by `save-data`. A place may say
`- from: <route> <part>`: where a running app fills it from when another
program keeps it (the router's server, `store/remote.rs`); then what ships
is what shows when the app is not connected.

### app (place `app`, live)

The app itself, as it runs: the theme it shows, in which variation and font, and how much it keeps. The app fills it from what it holds now, every time it reads its state; nothing is saved here.

| Value | Kind |
|---|---|
| `theme` | text |
| `variation` | text |
| `font` | text |
| `projects` | text |

### blocklist (place `blocklist`, from `GET /api/live shield.top`)

A name the ad block turned away today, and how many times: the ad block's own list of what it stopped most.

| Value | Kind |
|---|---|
| `name` | text |
| `times` | text |

### device (place `devices`, from `GET /api/live devices`)

A phone, laptop or other device in the house that has an address from the router: its name, its address, how it is joined and how much it moved.

| Value | Kind |
|---|---|
| `name` | text |
| `address` | text |
| `joined` | text |
| `signal` | text, optional |
| `usage` | text, optional |

### document (place `book`, live)

One Markdown file of the book: its title and the folder it sits in. The Learn page lists every one, in the book's own order; heading is set on the first file of a folder, so the list reads as the folder tree.

| Value | Kind |
|---|---|
| `title` | text |
| `heading` | text, optional |

### incident (place `incidents`, from `GET /api/live incidents`)

A problem the router's monitor saw in the last day (an outage, a slowdown, a signal drop): what, of what, when (UTC) and what it read. Trouble holds "Going on" while it lasts, attention "Over" once it ended.

| Value | Kind |
|---|---|
| `line` | text |
| `trouble` | text, optional |
| `attention` | text, optional |

### job (place `jobs`, from `GET /api/jobs jobs`)

One job the router does (its uplink, its Wi-Fi, its ad block...) and the way it does it now. The developer page lists every one.

| Value | Kind |
|---|---|
| `title` | text |
| `summary` | text |
| `way` | text, optional |
| `ways` | list |

### link (place `link`, live)

The app's line to the router it shows: which router, whether its last reading came through, and why not. When there is no router to read, the pages show what ships in ui/data, as a demo.

| Value | Kind |
|---|---|
| `router` | text |
| `state` | text |
| `good` | text, optional |
| `trouble` | text, optional |

### mode (place `mode`, from `GET /api/live mode`)

How the router runs: look-only (it plans changes and runs none) or apply (it runs what the owner applies). Set when the router starts.

| Value | Kind |
|---|---|
| `name` | text |
| `line` | text |
| `details` | list |

### passage (place `reading`, live)

One part of the file being read, in order: words in Markdown, or the answers to the questions before them, kept folded until asked for.

| Value | Kind |
|---|---|
| `words` | text, optional |
| `fold` | text, optional |
| `answers` | text, optional |

### plan (place `plans`, from `GET /api/plans plans`)

A change the router has worked out and not finished: one waiting for the owner to apply or turn down, or one applied and waiting to be kept (when nobody keeps it, the router undoes it by itself). Only the buttons for its stage are given words, so only those show.

| Value | Kind |
|---|---|
| `title` | text |
| `says` | text |
| `stage` | text |
| `high` | text, optional |
| `apply` | text, optional |
| `keep` | text, optional |
| `undo` | text, optional |

### project (place `projects`)

One thing built on purpose: what it is called, what it is, and what it is made with. Kept in `projects`; some ship with the app (`ui/data/projects/`), the rest are saved by `save-data`.

| Value | Kind |
|---|---|
| `title` | text |
| `about` | text, optional |
| `uses` | list |

### reading (place `readings`, from `GET /api/live asks`)

How many readings the router made for the update the Dashboard shows, in one line, as its old footer said it.

| Value | Kind |
|---|---|
| `line` | text |

### theme (place `themes`, live)

A theme the app can show: every one it ships, then every one saved. The app lists them from what it holds now; nothing is saved here.

| Value | Kind |
|---|---|
| `name` | text |

### tile (place `tiles`, from `GET /api/live cards`)

One thing the Dashboard watches (the way in, the Wi-Fi, the ad block...), with its state in one line. Exactly one of good, attention, trouble and quiet holds words, the tile's name: which one is its colour. The state says it in words ("OK", "Needs a look", "Problem", "Off or not known"). The group says which part of the Dashboard it sits in (internet, home, privacy, router), the icon what it is, the level how full its bar is (0 to 100), the details what it shows opened, and page the page of this app it opens, with the button's words in opens.

| Value | Kind |
|---|---|
| `name` | text |
| `line` | text |
| `state` | text |
| `good` | text, optional |
| `attention` | text, optional |
| `trouble` | text, optional |
| `quiet` | text, optional |
| `group` | text |
| `icon` | text |
| `level` | text, optional |
| `details` | list |
| `page` | text, optional |
| `opens` | text, optional |

### variation (place `variations`, live)

A variation the shown theme has: light and dark, which every theme has, then any of the theme's own. The app lists them from the theme it shows now; nothing is saved here.

| Value | Kind |
|---|---|
| `name` | text |

### verdict-part (place `verdict-parts`, from `GET /api/live verdict.parts`)

One part of the router's one line (the internet, the ad block, who is online, the problems of the last day), lit on its own: exactly one of good, attention, trouble and quiet holds its words. Page is the page of this app it leads to.

| Value | Kind |
|---|---|
| `words` | text |
| `good` | text, optional |
| `attention` | text, optional |
| `trouble` | text, optional |
| `quiet` | text, optional |
| `page` | text |

### verdict (place `verdict`, from `GET /api/live verdict`)

The router's one line about the house: is the internet up, is the ad block on, who is online, and what went wrong lately. Exactly one of good, attention, trouble and quiet holds the line, so the banner of that colour shows it. Each part of the line, lit on its own, is a verdict-part.

| Value | Kind |
|---|---|
| `line` | text |
| `good` | text, optional |
| `attention` | text, optional |
| `trouble` | text, optional |
| `quiet` | text, optional |

## Components

Elements that show one object, one file each in `ui/components/`:
`## object`, then `## elements`, which use the object's values in braces.
A page shows one per record: `- some-card: {data.place}`.

| Component | Shows |
|---|---|
| `app-card` | `app` |
| `blocklist-row` | `blocklist` |
| `device-row` | `device` |
| `document-link` | `document` |
| `incident-row` | `incident` |
| `job-card` | `job` |
| `link-card` | `link` |
| `mode-card` | `mode` |
| `passage-view` | `passage` |
| `plan-card` | `plan` |
| `project-card` | `project` |
| `reading-line` | `reading` |
| `tile-card` | `tile` |
| `verdict-banner` | `verdict` |
| `verdict-chip` | `verdict-part` |

## Pages

One file each in `ui/pages/`: a section per region (`header`, `start`,
`content`, `end`, `footer`), its lines in order. `home` opens first;
`skeleton --page <name>` opens another.

| Page | Regions |
|---|---|
| `control` | content, end |
| `dev` | content, end |
| `gallery` | content |
| `home` | content, end, footer |
| `household` | content, end |
| `learn` | start, content, end |
| `plans` | content, end |
| `showcase` | content, end |
| `status` | content, end, footer |
