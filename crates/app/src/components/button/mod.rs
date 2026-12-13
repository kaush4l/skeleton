//! The component `button`, drawn through the shared template
//! (`components/template.rs`). A click does nothing yet.

use gpui::{
    AnyElement, App, ElementId, FontWeight, InteractiveElement, ParentElement, StatefulInteractiveElement, Styled,
    Window, div,
};
use schemars::JsonSchema;
use serde::Deserialize;

use super::template::{Template, answer, arrive, plate};
use super::{Component, Kept};

/// How faint a button goes while it is pressed. It answers on the press
/// itself, not the release, so the hand feels it at once.
const PRESSED: f32 = 0.7;

/// Runs one action when clicked.
#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Button {
    /// The words on it.
    label: String,
}

impl Component for Button {
    fn draw(self, id: &str, _kept: &mut Kept, window: &mut Window, cx: &mut App) -> AnyElement {
        let template = Template::current(cx);
        // The focus handle is the element's own state, kept by GPUI while it
        // is drawn. It is a tab stop, so the keyboard can reach the button.
        let focus = window.use_keyed_state(ElementId::from(format!("{id}-focus")), cx, |_, cx| {
            cx.focus_handle().tab_stop(true)
        });
        let focus = focus.read(cx).clone();

        let button = answer(plate(id, &template), id, &template, template.radius, window, cx)
            .py(template.padding_small)
            .px(template.padding)
            .cursor_pointer()
            .active(|style| style.opacity(PRESSED))
            .track_focus(&focus)
            .focus_visible(|style| style.border_color(template.focus))
            .child(div().font_weight(FontWeight::MEDIUM).text_color(template.primary_text).child(self.label));
        arrive(button, id)
    }
}

component!(Button);
