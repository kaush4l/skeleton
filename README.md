# skeleton

A desktop and browser app whose interface is written in Markdown. The build
reads `ui/` and `themes/`, checks every file strictly (a mistake stops the
build with its file and line), and compiles them into a Rust app drawn with
[GPUI](https://www.gpui.rs) and
[gpui-component](https://github.com/longbridge/gpui-component). One code base
runs as a native window and, compiled to WebAssembly, in a browser.

**Live demo:** https://kaush4l.github.io/skeleton/

## What is in it

| Folder | What it holds |
|---|---|
| `ui/layout.md` | The frame: header, start, content, end and footer, how wide each is, how they narrow and fold in a small window, and what of the app's own each shows (the page list, the theme dropdown, the variation switch). |
| `ui/elements/` | The standard elements (button, card, select, tab, …): the data each takes, its looks and sizes. |
| `ui/objects/` | The records the app shows, and where they are kept. |
| `ui/components/` | Small compositions of elements bound to one object. |
| `ui/pages/` | The pages: which elements and components sit in which region. |
| `ui/data/` | Records that ship with the app. |
| `themes/` | Themes. `default/theme.toml` lists every token in every variation; every other theme is a folder whose `theme.md` sets only what it changes, and may carry its own `layout.md`, `components.md` (looks) and `data/`. |
| `crates/core` | The core: themes, tokens, the Markdown checks and the code the build writes. No GUI; it compiles to WebAssembly. |
| `crates/app` | The app: the window, the elements drawn, state, and the tools. |
| `docs/ui/reference.md` | Every key and value `ui/` takes. The build writes it. |

## Run it

Needs Rust (stable).

```bash
cargo run -p skeleton
```

Pick a page from the list on the left, a theme from the dropdown in the
header, and a variation (Light, Dark, and any of the theme's own) beside it.
The choice is kept in `state/` and shown again at the next start.

```bash
cargo run -p skeleton -- --check
```

Lays out every page in every theme and variation at 1280, 1024, 768, 600 and
375 px wide, and fails if any element leaves the window.

```bash
cargo test --workspace
```

## In a browser

Needs [Trunk](https://trunkrs.dev) and the `wasm32-unknown-unknown` target.

```bash
rustup target add wasm32-unknown-unknown
```

```bash
trunk serve
```

Then open http://localhost:8095. The browser keeps its own state in its
storage.

## Tools

The app's actions are tools an agent can call, described as MCP describes
them:

```bash
cargo run -p skeleton -- --tools
```

```bash
cargo run -p skeleton -- --call set_preferences '{"theme": "Abyss", "variation": "dark"}'
```

## Credits

- The Amarante font, under the SIL Open Font License (`fonts/amarante/OFL.txt`).
- The Admin, Corporate and Cosmic themes take their colours from
  [ngx-admin](https://github.com/akveo/ngx-admin) (MIT).
