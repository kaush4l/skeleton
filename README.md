# skeleton

A minimal starting template for an app that runs everywhere: one
renderer-neutral component core, drawn by several front ends. The hello
world is one `Greeting` card (a title, a counter, two buttons) plus a theme
switch, and it looks and behaves the same in the terminal, in a Dioxus
desktop window, in a GPUI window, in the browser (wasm) and on iOS.

| web (wasm) | Dioxus desktop | GPUI | iOS simulator |
|---|---|---|---|
| ![web](docs/shots/web.png) | ![desktop](docs/shots/desktop.png) | ![gpui](docs/shots/gpui.png) | ![ios](docs/shots/ios-sim.png) |

After two clicks on "Count +1" and one on "Use dark":
[web](docs/shots/web-dark-after-clicks.png),
[desktop](docs/shots/desktop-dark-after-clicks.png),
[GPUI](docs/shots/gpui-dark-after-clicks.png).
The terminal frame is [docs/shots/tui.txt](docs/shots/tui.txt).

## Structure

```
crates/core       skeleton-core     components as data + behaviour; theme tokens. No dependencies.
crates/dioxus-ui  skeleton-dioxus   Node tree -> Dioxus RSX (web, desktop, mobile features)
crates/gpui-ui    skeleton-gpui     Node tree -> GPUI elements
crates/tui        skeleton-tui      Node tree -> ratatui cells
apps/skeleton     skeleton          the one binary; each front end is a feature
scripts/check.sh                    cargo check of every target, and of every refused combination
docs/features.md                    feature -> target -> what is caught at build time
```

How it fits together:

- **Core is the only source of truth.** A component is a state struct, a
  `Msg` enum, `update(&mut self, Msg)` and `view(&self) -> Node<Msg>`
  (`crates/core/src/greeting.rs`). `App` (`crates/core/src/app.rs`) is the
  root: it holds the theme token and places child components, lifting
  their messages with `Node::map`.
- **`Node` is the contract** (`crates/core/src/node.rs`): `Column`, `Row`,
  `Card`, `Text` (title, body, muted) and `Button` (carries the `Msg` it
  sends). Kept small on purpose.
- **Theme tokens** (`crates/core/src/theme.rs`): colours per palette
  (`LIGHT`, `DARK`) and shared sizes. Front ends read colours and sizes
  only from here. The terminal maps pixels to cells (8 px a column, 16 px
  a row).
- **Front ends only translate.** Each one walks the `Node` tree, styles it
  from the tokens, and on a click calls `app.update(msg)` and redraws.
  None holds component logic.

Versions (exact pins in `Cargo.toml`, checked on crates.io 2026-11-18):
Dioxus 0.7.10 (latest stable), ratatui 0.30.2 (latest), gpui-pre 0.3.12
with gpui-pre-platform 0.3.12. That GPUI pin is one release behind
the latest (0.3.13) on purpose: gpui-component 0.10.0 pins exactly 0.3.12,
so the component library can be added later without type skew, and it is
the version the dry GPUI shell already builds and runs on this Mac.

## Run each target

Build output goes to `/Volumes/Backup/dry-build/skeleton/target`
(`.cargo/config.toml`; change it or set `CARGO_TARGET_DIR` on another
machine).

```sh
# terminal (the default feature): Tab/arrows move, Enter or a click presses, q quits
cargo run -p skeleton
cargo run -p skeleton -- --dump 60x16        # print one frame and exit

# desktop windows: Dioxus webview, GPUI, or both in one binary
cargo run -p skeleton --features desktop -- --ui desktop
cargo run -p skeleton --features gpui -- --ui gpui
cargo run -p skeleton --features desktop,gpui   # defaults to desktop; --ui gpui|tui picks another
dx serve --package skeleton --platform desktop  # with hot reload

# web (wasm). Use a free port; this repo's checks use 8186-8199.
dx serve --package skeleton --platform web --port 8186

# iOS simulator (dx builds for aarch64-apple-ios-sim and launches it)
dx serve --package skeleton --platform ios
```

`dx` keeps default features, which is why `tui` (the default) is inert on
wasm and iOS instead of being an error there. Every valid and invalid
feature combination is listed in [docs/features.md](docs/features.md),
with Windows and Android steps.

Tests and checks:

```sh
cargo test             # core update logic + the terminal frame
scripts/check.sh       # cargo check per target (host, wasm32, iOS) + refused combinations
```

## Add a component once, see it everywhere

1. Write it in core, next to `greeting.rs`: a struct, a `Msg`, `update`,
   and `view` returning a `Node<Msg>` built from the existing kinds.
   Test `update` there (see the tests in `greeting.rs`).
2. Place it in `App` (`crates/core/src/app.rs`): add a field, a
   `Msg::YourThing(your::Msg)` variant routed in `update`, and
   `self.your.view().map(&Msg::YourThing)` in `view`.
3. Run any target. No front-end change is needed.

Only when a component needs something `Node` cannot say (an input field,
an image, a list that scrolls) do you add a `Node` kind. Then the compiler
lists every front-end `match` that must learn it: one arm in
`crates/dioxus-ui`, `crates/gpui-ui` and `crates/tui` each. A new theme
token is the same: add it to `Theme` and read it where it applies.

## What is verified, and what is not

Verified on macOS (Apple Silicon), 2026-11-19:

- `cargo check` passes for the terminal, desktop, GPUI and all three
  together on the host, for `web` on wasm32-unknown-unknown, and for
  `mobile` on aarch64-apple-ios and aarch64-apple-ios-sim; every refused
  combination is refused (`scripts/check.sh`).
- Runs: the terminal (in a real pty, keys press buttons, `q` exits
  cleanly), the Dioxus desktop window, the GPUI window, the web build via
  `dx serve` in headless Chrome, and the iOS simulator build (installed
  and launched). Clicks were checked in web, desktop and GPUI (the shots
  after clicks above).

Not verified:

- Windows and Linux: not built (the Windows rust target is not
  installed; see [docs/features.md](docs/features.md)).
- Android: no SDK or NDK on this machine.
- iOS on a device: needs signing. Taps in the simulator were not checked,
  only the first render.
- Release bundles (`dx bundle`) were not made.
