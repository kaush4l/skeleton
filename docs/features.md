# Features and targets

Every front end is a cargo feature of the `skeleton` app crate
(`apps/skeleton`). What a build may combine is decided at build time; what a
native build that has several front ends shows is picked at runtime with
`--ui` (or `SKELETON_UI`).

## Feature → target

| Feature | Renderer | Targets | Runtime selectable with | Notes |
|---|---|---|---|---|
| `tui` (default) | ratatui 0.30 (crossterm) | macOS, Windows, Linux | `--ui tui` | Inert on wasm, iOS and Android: those have no terminal, and its dependency is target-gated, so `dx serve --platform web` or `ios` works without `--no-default-features`. |
| `desktop` | Dioxus 0.7 desktop (system webview: WebKit on macOS, WebView2 on Windows, WebKitGTK on Linux) | macOS, Windows, Linux | `--ui desktop` | Combines with `gpui` and `tui` in one binary. |
| `gpui` | GPUI (gpui-pre 0.3.12) | macOS, Windows, Linux | `--ui gpui` | Windows and Linux backends exist in gpui-pre-platform 0.3.12 but are not built here. |
| `web` | Dioxus 0.7 web | wasm32-unknown-unknown | none: one front end | Built by `dx serve/build/bundle --platform web`. |
| `mobile` | Dioxus 0.7 mobile (system webview) | iOS (device and simulator), Android | none: one front end | Built by `dx build/bundle --platform ios` (or `android`). |

With several native front ends compiled in, the default is the first of
`desktop`, `gpui`, `tui`.

## What is caught at build time

Each row is a `compile_error!` in `apps/skeleton/src/main.rs`; the message
says what to do. `scripts/check.sh` checks that every row is refused.

| Combination | Why it is refused |
|---|---|
| no front-end feature | Nothing to launch. |
| `web` on a native target | The web front end is a wasm bundle. |
| wasm32 without `web` | No other front end runs in a browser. |
| iOS or Android without `mobile` | No other front end is wired for phones here. |
| `web` with `desktop`, `mobile` or `gpui` | The wasm bundle runs one renderer. (On wasm32 the desktop dependencies fail to compile before the guard is reached; on the host the guard reports it.) |
| `desktop` with `mobile` | Dioxus launches one platform per binary. |
| `mobile` with `gpui` | The phone app runs one renderer. |
| `gpui` on iOS, Android or wasm32 | GPUI has no Android backend. Its iOS backend is experimental upstream (Return and hardware shortcuts are not delivered as key events yet) and its web backend is new; neither is wired into this skeleton. |
| `desktop` on iOS, Android or wasm32 | Use `mobile` on phones and `web` in browsers. |

## Commands per target

| Target | Check | Run |
|---|---|---|
| terminal | `cargo check -p skeleton` | `cargo run -p skeleton` |
| macOS desktop (Dioxus) | `cargo check -p skeleton --features desktop` | `cargo run -p skeleton --features desktop -- --ui desktop`, or `dx serve --package skeleton --platform desktop` |
| macOS GPUI | `cargo check -p skeleton --features gpui` | `cargo run -p skeleton --features gpui -- --ui gpui` |
| web (wasm) | `cargo check -p skeleton --features web --target wasm32-unknown-unknown` | `dx serve --package skeleton --platform web --port 8186` |
| iOS | `cargo check -p skeleton --features mobile --target aarch64-apple-ios` | `dx serve --package skeleton --platform ios` (simulator) |
| Windows | see below | on a Windows machine: `cargo run -p skeleton --features desktop,gpui -- --ui gpui` |

## Windows

The Windows rust target is not installed on the machine this skeleton was
made on, so Windows has not been checked. Nothing in the code is
macOS-only: GPUI picks its Windows backend by target, Dioxus desktop uses
WebView2, and `main.rs` gates the one Windows-specific line
(`windows_subsystem = "windows"` for release GUI builds) behind
`cfg(windows)`. To check it from a Mac:

```sh
rustup target add x86_64-pc-windows-msvc
cargo check -p skeleton --features desktop,gpui --target x86_64-pc-windows-msvc
```

`scripts/check.sh` runs that check automatically once the target is
installed. A cross *check* may still fail on crates that compile C or
link Windows SDK libraries in build scripts; if it does, check on Windows
itself or with `cargo install cargo-xwin` and `cargo xwin check ...`.
Linking a Windows binary from macOS needs cargo-xwin (or a Windows
machine).

## Android

`mobile` covers Android too, but this machine has no Android SDK, NDK or
rust target. dry's `docs/targets.md` lists the install steps; then
`rustup target add aarch64-linux-android` and
`dx build --package skeleton --platform android`.
