//! GPUI front end: translates `skeleton_core::Node` into GPUI elements,
//! styled from the theme tokens. A button's click sends the node's message
//! to `App::update` and re-renders. No component logic lives here.

use gpui::{
    div, prelude::*, px, rgb, size, AnyElement, App as Cx, Bounds, Context, FontWeight, Rgba, TitlebarOptions, Window, WindowBounds,
    WindowOptions,
};
use skeleton_core::app::{Msg, TITLE, WINDOW_SIZE};
use skeleton_core::{App, Node, Rgb, TextRole, Theme};

/// Open one window showing the root component; quits when it closes.
pub fn run() {
    gpui_platform::application().run(|cx: &mut Cx| {
        let bounds = Bounds::centered(None, size(px(WINDOW_SIZE.0), px(WINDOW_SIZE.1)), cx);
        let options = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(bounds)),
            titlebar: Some(TitlebarOptions { title: Some(TITLE.into()), ..Default::default() }),
            ..Default::default()
        };
        cx.open_window(options, |_, cx| cx.new(|_| Shell { app: App::default() })).expect("open the GPUI window");
        cx.on_window_closed(|cx, _| cx.quit()).detach();
        cx.activate(true);
    });
}

pub struct Shell {
    app: App,
}

impl Render for Shell {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = self.app.tokens();
        let tree = self.app.view();
        let mut ids = 0;
        div()
            .size_full()
            .flex()
            .items_center()
            .justify_center()
            .bg(c(t.background))
            .text_color(c(t.text))
            .child(element(tree, t, cx, &mut ids))
    }
}

fn c(colour: Rgb) -> Rgba {
    rgb(colour.to_u32())
}

fn all(children: Vec<Node<Msg>>, t: &'static Theme, cx: &mut Context<Shell>, ids: &mut usize) -> Vec<AnyElement> {
    children.into_iter().map(|n| element(n, t, cx, ids)).collect()
}

fn element(node: Node<Msg>, t: &'static Theme, cx: &mut Context<Shell>, ids: &mut usize) -> AnyElement {
    let s = &t.size;
    match node {
        Node::Column { gap, children } => {
            div().flex().flex_col().items_center().gap(px(s.gap(gap))).children(all(children, t, cx, ids)).into_any_element()
        }
        Node::Row { gap, children } => {
            div().flex().flex_row().items_center().gap(px(s.gap(gap))).children(all(children, t, cx, ids)).into_any_element()
        }
        Node::Card { children } => div()
            .flex()
            .flex_col()
            .items_start()
            .gap(px(s.gap_md))
            .min_w(px(s.card_width))
            .p(px(s.padding))
            .bg(c(t.surface))
            .border_1()
            .border_color(c(t.border))
            .rounded(px(s.radius))
            .children(all(children, t, cx, ids))
            .into_any_element(),
        Node::Text { text, role } => {
            let (size, weight, colour) = match role {
                TextRole::Title => (s.title, FontWeight::SEMIBOLD, t.text),
                TextRole::Body => (s.body, FontWeight::NORMAL, t.text),
                TextRole::Muted => (s.body, FontWeight::NORMAL, t.muted),
            };
            div().text_size(px(size)).font_weight(weight).text_color(c(colour)).child(text).into_any_element()
        }
        Node::Button { label, on_press, primary } => {
            let (bg, fg, edge) = if primary { (t.accent, t.on_accent, t.accent) } else { (t.surface, t.text, t.border) };
            *ids += 1;
            div()
                .id(("button", *ids))
                .px(px(14.))
                .py(px(8.))
                .rounded(px(s.radius / 2.0))
                .bg(c(bg))
                .text_color(c(fg))
                .border_1()
                .border_color(c(edge))
                .text_size(px(s.body))
                .cursor_pointer()
                .child(label)
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.app.update(on_press);
                    cx.notify();
                }))
                .into_any_element()
        }
    }
}
