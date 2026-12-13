//! The component `library`: every ready-made component the GPUI component
//! library (gpui-component) has, by name, in a list; the one picked is drawn
//! beside it. The list is the library's own: the build reads its module
//! list (build.rs), so nothing here names a component. What each one draws
//! is a sample in `samples.rs`; one without a sample is still listed.

mod samples;

use gpui::prelude::FluentBuilder;
use gpui::{
    AnyElement, App, AppContext, Context, InteractiveElement, IntoElement, ParentElement, Render, StatefulInteractiveElement, Styled,
    Window, div, px,
};
use gpui_component::{h_flex, v_flex};
use schemars::JsonSchema;
use serde::Deserialize;
use skeleton_core::id;

use super::template::{Template, answer, arrive, plate};
use super::{Component, Kept};
use crate::{bridge, view};

// MODULES: written by build.rs from gpui-component's src/lib.rs.
include!(concat!(env!("OUT_DIR"), "/library.rs"));

/// Every ready-made component the GPUI component library has, listed by
/// name: pick one to see it drawn beside the list.
#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Library {}

impl Component for Library {
    fn draw(self, id: &str, kept: &mut Kept, window: &mut Window, cx: &mut App) -> AnyElement {
        // The list and the pick live between frames, in a view of their own.
        let shelf = kept.get_or_make(id, || cx.new(|_| Shelf::new(id)));
        // As tall as the canvas leaves its column, so the list scrolls inside it.
        let look = &cx.global::<bridge::CurrentLook>().0;
        let height = view::column_height(
            window.viewport_size().height,
            look,
            &cx.global::<view::CurrentSkeleton>().0,
            &cx.global::<view::CurrentPage>().0,
        );
        div().w_full().h(height).child(shelf).into_any_element()
    }
}

/// The list and what is drawn beside it. It keeps which one is picked, and
/// what the samples keep between frames (a slider's place, typed text).
pub struct Shelf {
    /// The page id: it names the shelf's parts (rows, pane) for the template.
    id: String,
    picked: usize,
    kept: Kept,
}

impl Shelf {
    /// The first component with a sample, picked.
    fn new(id: &str) -> Shelf {
        let picked = MODULES.iter().position(|&(name, _)| samples::has(name)).unwrap_or(0);
        Shelf { id: id.to_string(), picked, kept: Kept::default() }
    }
}

impl Render for Shelf {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        // Every look value is read first, so what the rows hold is this frame's.
        let t = Template::current(cx);
        let picked_bg = bridge::hsla(cx.global::<bridge::CurrentLook>().0.color(id::COLOR_ACCENT_MUTED));
        let id = self.id.clone();

        let names: Vec<_> = MODULES
            .iter()
            .enumerate()
            .map(|(index, &(name, _))| {
                let row = div()
                    .id(index)
                    .relative()
                    .rounded(t.radius_small)
                    .px(t.padding_small)
                    .py(t.gap)
                    .cursor_pointer()
                    // A name with a sample is in the primary text; one without, secondary.
                    .text_color(if samples::has(name) { t.primary_text } else { t.secondary_text })
                    .when(index == self.picked, |row| row.bg(picked_bg))
                    .on_click(cx.listener(move |shelf, _, _, cx| {
                        shelf.picked = index;
                        cx.notify();
                    }));
                answer(row, &format!("{id}-row-{index}"), &t, t.radius_small, window, cx).child(name)
            })
            .collect();

        let (name, about) = MODULES[self.picked];
        let drawn = samples::draw(name, &mut self.kept, window, cx).unwrap_or_else(|| {
            div().text_color(t.secondary_text).child("No sample yet: one entry in samples.rs draws it.").into_any_element()
        });

        let pane = plate(&format!("{id}-pane"), &t)
            .flex_1()
            .min_w_0()
            .h_full()
            .text_color(t.primary_text)
            .child(div().text_xl().child(name))
            .when(!about.is_empty(), |pane| pane.child(div().text_color(t.secondary_text).child(about)))
            .child(div().pt_4().child(drawn));

        let shelf = h_flex()
            .size_full()
            .gap(t.padding)
            .items_start()
            .child(
                v_flex()
                    .id(format!("{id}-names"))
                    .w(gpui::relative(0.4))
                    .max_w(px(200.))
                    .flex_none()
                    .h_full()
                    .gap(t.gap)
                    .overflow_y_scroll()
                    .children(names),
            )
            .child(pane);
        arrive(shelf, &id)
    }
}

component!(Library);
