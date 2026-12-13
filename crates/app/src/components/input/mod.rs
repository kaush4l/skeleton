//! The component `input`, drawn through the shared template
//! (`components/template.rs`). What is typed lives in the view, not in a
//! file.

use gpui::{
    AnimationExt, AnyElement, App, AppContext, ElementId, Focusable, InteractiveElement, MouseButton, ParentElement,
    SpringAnimation, Styled, Window, div, px,
};
use gpui_component::input::InputState;
use schemars::JsonSchema;
use serde::Deserialize;

use super::template::{Template, arrive, plate};
use super::{Component, Kept};
use crate::motion;

/// A text box: one line, typed into.
#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Input {
    /// Shown while the box is empty. Left out, nothing is.
    #[serde(default)]
    placeholder: Option<String>,
}

impl Component for Input {
    fn draw(self, id: &str, kept: &mut Kept, window: &mut Window, cx: &mut App) -> AnyElement {
        // The text, cursor and selection live between frames, so they are
        // kept by id: made once, then the same state every frame.
        let state = kept.get_or_make(id, || {
            cx.new(|cx| {
                let state = InputState::new(window, cx);
                match self.placeholder {
                    Some(placeholder) => state.placeholder(placeholder),
                    None => state,
                }
            })
        });
        let template = Template::current(cx);
        let focused = state.read(cx).focus_handle(cx).is_focused(window);
        // The plate is the field's surface, so the box draws none of its own.
        // The ring lies over the plate's rim and springs in while the field
        // has focus, so focus is seen to arrive and leave, not to flip.
        let ring = div()
            .absolute()
            .inset_0()
            .rounded(template.radius)
            .border_1()
            .border_color(template.focus)
            .with_spring(
                ElementId::from(format!("{id}-focus")),
                SpringAnimation::new(motion::ANSWER).to(focused),
                |ring, shown| ring.opacity(shown.interpolate_clamped(0., 1.)),
            );
        // The plate's padding is the field too: a press there focuses the
        // text, as a press on the text does, so the keys typed next reach
        // it. A press on the text the text handles itself; focusing it
        // again then changes nothing.
        let focus_on_press = state.clone();
        // One width, so it does not shrink to nothing.
        let field = plate(id, &template)
            .w(px(360.))
            .p(template.padding_small)
            .on_mouse_down(MouseButton::Left, move |_, window, cx| {
                focus_on_press.update(cx, |state, cx| state.focus(window, cx));
            })
            .child(gpui_component::input::Input::new(&state).appearance(false))
            .child(ring);
        arrive(field, id)
    }
}

component!(Input);
