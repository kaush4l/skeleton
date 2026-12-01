//! Dioxus front end: translates `skeleton_core::Node` into RSX with inline
//! styles taken from the theme tokens. It holds no component logic: a
//! button's click sends the node's message to `App::update`.
//!
//! The same code serves web (wasm), desktop (macOS/Windows/Linux webview)
//! and mobile (iOS/Android webview); the platform is a cargo feature.

use dioxus::prelude::*;
use skeleton_core::app::{Msg, TITLE};
use skeleton_core::{App, Node, TextRole, Theme};

/// Start the Dioxus platform this build was compiled for.
#[cfg(not(feature = "desktop"))]
pub fn launch() {
    dioxus::launch(Root);
}

/// Desktop: open the same window title and size as the GPUI shell.
#[cfg(feature = "desktop")]
pub fn launch() {
    use dioxus::desktop::{Config, LogicalSize, WindowBuilder};
    use skeleton_core::app::WINDOW_SIZE;
    let (w, h) = WINDOW_SIZE;
    let window = WindowBuilder::new().with_title(TITLE).with_inner_size(LogicalSize::new(w, h));
    dioxus::LaunchBuilder::desktop().with_cfg(Config::new().with_window(window)).launch(Root);
}

#[component]
pub fn Root() -> Element {
    let app = use_signal(App::default);
    let t = app.read().tokens();
    let tree = app.read().view();
    let page = format!(
        "position:fixed;inset:0;overflow:auto;display:flex;align-items:center;justify-content:center;\
         margin:0;background:{};color:{};font-family:-apple-system,BlinkMacSystemFont,'Segoe UI',system-ui,sans-serif;",
        t.background.hex(),
        t.text.hex()
    );
    rsx! {
        document::Title { "{TITLE}" }
        div { style: page, {render(tree, t, app)} }
    }
}

fn render(node: Node<Msg>, t: &'static Theme, mut app: Signal<App>) -> Element {
    let s = &t.size;
    match node {
        Node::Column { gap, children } => {
            let style = format!("display:flex;flex-direction:column;align-items:center;gap:{}px;", s.gap(gap));
            rsx! { div { style, for c in children { {render(c, t, app)} } } }
        }
        Node::Row { gap, children } => {
            let style = format!("display:flex;flex-direction:row;align-items:center;gap:{}px;", s.gap(gap));
            rsx! { div { style, for c in children { {render(c, t, app)} } } }
        }
        Node::Card { children } => {
            let style = format!(
                "display:flex;flex-direction:column;align-items:flex-start;gap:{}px;min-width:{}px;padding:{}px;\
                 background:{};border:1px solid {};border-radius:{}px;box-sizing:border-box;",
                s.gap_md,
                s.card_width,
                s.padding,
                t.surface.hex(),
                t.border.hex(),
                s.radius
            );
            rsx! { div { style, for c in children { {render(c, t, app)} } } }
        }
        Node::Text { text, role } => {
            let (size, weight, colour) = match role {
                TextRole::Title => (s.title, 600, t.text),
                TextRole::Body => (s.body, 400, t.text),
                TextRole::Muted => (s.body, 400, t.muted),
            };
            let style = format!("font-size:{size}px;font-weight:{weight};color:{};", colour.hex());
            rsx! { span { style, "{text}" } }
        }
        Node::Button { label, on_press, primary } => {
            let (bg, fg, edge) = if primary { (t.accent, t.on_accent, t.accent) } else { (t.surface, t.text, t.border) };
            let style = format!(
                "font:inherit;font-size:{}px;padding:8px 14px;border-radius:{}px;cursor:pointer;\
                 background:{};color:{};border:1px solid {};",
                s.body,
                s.radius / 2.0,
                bg.hex(),
                fg.hex(),
                edge.hex()
            );
            rsx! {
                button { style, onclick: move |_| app.write().update(on_press), "{label}" }
            }
        }
    }
}
