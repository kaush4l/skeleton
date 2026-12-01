//! `skeleton [--ui desktop|gpui|tui] [--dump WxH]`
//!
//! One entry point for every target. Which front ends exist is decided at
//! build time by cargo features; when a native build has several, `--ui`
//! (or `SKELETON_UI`) picks one at runtime. Web and mobile builds have
//! exactly one front end and take no arguments.

// Release GUI builds on Windows get no console window; a terminal build
// keeps it.
#![cfg_attr(all(windows, not(debug_assertions), not(feature = "tui")), windows_subsystem = "windows")]

// ---- Build-time checks: invalid combinations stop here, with the reason. ----
// `tui` (the default) is inert on wasm, iOS and Android: those targets have
// no terminal, and its dependency is target-gated in Cargo.toml.

#[cfg(not(any(feature = "web", feature = "desktop", feature = "mobile", feature = "gpui", feature = "tui")))]
compile_error!("no front end: enable one of the features web, desktop, mobile, gpui, tui (see docs/features.md)");

#[cfg(all(feature = "web", not(target_arch = "wasm32")))]
compile_error!("`web` needs --target wasm32-unknown-unknown (dx serve --platform web sets it)");

#[cfg(all(target_arch = "wasm32", not(feature = "web")))]
compile_error!("wasm32 has only the `web` front end: add --features web");

#[cfg(all(any(target_os = "ios", target_os = "android"), not(feature = "mobile")))]
compile_error!("iOS and Android have only the `mobile` front end: add --features mobile");

#[cfg(all(feature = "web", any(feature = "desktop", feature = "mobile", feature = "gpui")))]
compile_error!("`web` is the wasm bundle and runs alone: drop desktop, mobile and gpui");

#[cfg(all(feature = "desktop", feature = "mobile"))]
compile_error!("Dioxus launches one platform per binary: pick `desktop` or `mobile`, not both");

#[cfg(all(feature = "mobile", feature = "gpui"))]
compile_error!("`mobile` is the phone app and runs alone: drop `gpui`");

#[cfg(all(feature = "gpui", any(target_os = "ios", target_os = "android", target_arch = "wasm32")))]
compile_error!("`gpui` is wired for macOS, Windows and Linux only: GPUI has no Android backend, and its iOS and web backends are experimental and not wired into this skeleton (docs/features.md)");

#[cfg(all(feature = "desktop", any(target_os = "ios", target_os = "android", target_arch = "wasm32")))]
compile_error!("`desktop` is for macOS, Windows and Linux: use `mobile` on iOS and Android, `web` on wasm");

// ---- Entry points ----

#[cfg(any(feature = "web", feature = "mobile"))]
fn main() {
    skeleton_dioxus::launch();
}

#[cfg(not(any(feature = "web", feature = "mobile")))]
fn main() {
    native::main();
}

#[cfg(not(any(feature = "web", feature = "mobile")))]
mod native {
    /// The native front ends compiled into this binary, in default order.
    const BUILT: &[&str] = &[
        #[cfg(feature = "desktop")]
        "desktop",
        #[cfg(feature = "gpui")]
        "gpui",
        #[cfg(feature = "tui")]
        "tui",
    ];

    pub fn main() {
        let mut ui = std::env::var("SKELETON_UI").ok();
        let mut args = std::env::args().skip(1);
        while let Some(a) = args.next() {
            match a.as_str() {
                "--ui" => ui = Some(args.next().unwrap_or_else(|| die("--ui needs a value"))),
                #[cfg(feature = "tui")]
                "--dump" => {
                    let size = args.next().unwrap_or_else(|| "60x16".into());
                    let (w, h) = size.split_once('x').unwrap_or_else(|| die("--dump WxH"));
                    let parse = |v: &str| v.parse().unwrap_or_else(|_| die("--dump WxH"));
                    println!("{}", skeleton_tui::dump(parse(w), parse(h)));
                    return;
                }
                "-h" | "--help" => {
                    println!("skeleton [--ui {}]{}", BUILT.join("|"), if cfg!(feature = "tui") { " [--dump WxH]" } else { "" });
                    return;
                }
                other => die(&format!("unknown argument `{other}`")),
            }
        }
        let ui = ui.unwrap_or_else(|| BUILT[0].to_string());
        match ui.as_str() {
            #[cfg(feature = "desktop")]
            "desktop" => skeleton_dioxus::launch(),
            #[cfg(feature = "gpui")]
            "gpui" => skeleton_gpui::run(),
            #[cfg(feature = "tui")]
            "tui" => {
                if let Err(e) = skeleton_tui::run() {
                    die(&format!("terminal: {e}"));
                }
            }
            other => die(&format!("`{other}` is not in this build (built: {}); rebuild with --features {other}", BUILT.join(", "))),
        }
    }

    fn die(msg: &str) -> ! {
        eprintln!("skeleton: {msg}");
        std::process::exit(2)
    }
}
