//! The template every component on the work canvas follows. It is not a
//! component (no `component!`): components draw through it.
//! - **a tint, not glass**: `color-card` over the canvas's glass, with a
//!   1 px rim (`color-glass-edge`); no blur and no shadow of its own;
//! - **concentric corners** (`glass::card_radius`), padding and gap from
//!   the size tokens;
//! - **it arrives**: on first showing it rises `RISE` px into place and
//!   fades in, on a spring (`motion::ARRIVE`);
//! - **it answers the pointer**: a wash (`color-overlay-hover`) springs in
//!   under the pointer and out after it (`motion::ANSWER`). A spring keeps
//!   its speed, so passing over quickly turns it round mid-way, no jump.

use skeleton_core::{Look, id};
use gpui::{
    AnimationExt, AnyElement, App, Div, ElementId, Hsla, InteractiveElement, IntoElement,
    ParentElement, Pixels, SpringAnimation, Stateful, StatefulInteractiveElement, Styled, Window,
    div, px,
};

use crate::bridge::{CurrentLook, hsla};
use crate::{glass, motion};

/// How far below its place a component starts when it arrives.
pub const RISE: f32 = 8.;

/// The template's colours and measures, read from the look on every draw.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Template {
    /// `color-card`: the plate's tint.
    pub tint: Hsla,
    /// `color-glass-edge`: the rim.
    pub edge: Hsla,
    /// `color-overlay-hover`: the wash under the pointer.
    pub wash: Hsla,
    /// `color-accent`: focus.
    pub focus: Hsla,
    /// `color-text-primary`.
    pub primary_text: Hsla,
    /// `color-text-secondary`.
    pub secondary_text: Hsla,
    /// `space-inset-md`.
    pub padding: Pixels,
    /// `space-inset-sm`.
    pub padding_small: Pixels,
    /// `space-gap-sm`.
    pub gap: Pixels,
    /// `glass::card_radius`: concentric with the canvas.
    pub radius: Pixels,
    /// `radius-sm`: for what sits inside a plate.
    pub radius_small: Pixels,
}

impl Template {
    pub fn read(look: &Look) -> Template {
        Template {
            tint: hsla(look.color(id::COLOR_CARD)),
            edge: hsla(look.color(id::COLOR_GLASS_EDGE)),
            wash: hsla(look.color(id::COLOR_OVERLAY_HOVER)),
            focus: hsla(look.color(id::COLOR_ACCENT)),
            primary_text: hsla(look.color(id::COLOR_TEXT_PRIMARY)),
            secondary_text: hsla(look.color(id::COLOR_TEXT_SECONDARY)),
            padding: px(look.size(id::SPACE_INSET_MD)),
            padding_small: px(look.size(id::SPACE_INSET_SM)),
            gap: px(look.size(id::SPACE_GAP_SM)),
            radius: px(glass::card_radius(look)),
            radius_small: px(look.size(id::RADIUS_SM)),
        }
    }

    /// The look the app shows now (`CurrentLook`), read.
    pub fn current(cx: &App) -> Template {
        Template::read(&cx.global::<CurrentLook>().0)
    }
}

/// The template's surface for the component `id`: a column, `relative`,
/// with the tint, the 1 px rim, `radius` corners, `padding` and `gap`.
/// Its element id is `id`.
pub fn plate(id: &str, template: &Template) -> Stateful<Div> {
    div()
        .id(ElementId::from(id.to_string()))
        .relative()
        .flex()
        .flex_col()
        // It may narrow below its words' width: they wrap in the room given.
        .min_w_0()
        .gap(template.gap)
        .p(template.padding)
        .rounded(template.radius)
        .bg(template.tint)
        .border_1()
        .border_color(template.edge)
}

/// Make `element` answer the pointer: a `wash` layer with `radius` corners
/// springs in while the pointer is over it and out after. Adds the layer
/// as `element`'s first child, so call it before adding the component's
/// own children, which then lie over the wash. `key` names the hover
/// state; it is unique per element (a component's page id, a row's index).
pub fn answer(
    element: Stateful<Div>,
    key: &str,
    template: &Template,
    radius: Pixels,
    window: &mut Window,
    cx: &mut App,
) -> Stateful<Div> {
    // Whether the pointer is over it: the element's own state, kept by GPUI
    // while it is drawn, and redrawing the page when it changes. Not `kept`:
    // that is what the page's component keeps.
    let hovered =
        window.use_keyed_state(ElementId::from(format!("{key}-hovered")), cx, |_, _| false);
    let is_hovered = *hovered.read(cx);

    let highlight = div()
        .absolute()
        .inset_0()
        .rounded(radius)
        .bg(template.wash)
        .with_spring(
            ElementId::from(format!("{key}-highlight")),
            SpringAnimation::new(motion::ANSWER).to(is_hovered),
            |highlight, shown| highlight.opacity(shown.interpolate_clamped(0., 1.)),
        );

    element
        .on_hover(move |now, _, cx| {
            hovered.update(cx, |was, cx| {
                *was = *now;
                cx.notify();
            })
        })
        .child(highlight)
}

/// Arrival: `element` rises `RISE` px into place and fades in on the
/// ARRIVE spring, the first time it is drawn under `key`.
pub fn arrive<E: Styled + IntoElement + 'static>(element: E, key: &str) -> AnyElement {
    element
        .with_spring(
            ElementId::from(format!("{key}-arrive")),
            SpringAnimation::new(motion::ARRIVE).to(true).from(false),
            |element, arrived| {
                element
                    .opacity(arrived.interpolate_clamped(0., 1.))
                    .top(arrived.interpolate(px(RISE), px(0.)))
            },
        )
        .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::*;

    use skeleton_core::{Change, Theme};

    /// Each field from its own token. The default theme's two radii are
    /// both 6, so a look with `radius-lg` 30 tells them apart, and its two
    /// text colours differ, so swapping either pair fails here.
    #[test]
    fn a_template_is_read_from_the_look() {
        let mut theme = Theme::default_theme();
        theme.set_values(&[Change::new("light", "radius-lg", "30")]).unwrap();
        let look = Look::new(vec![theme]);
        let template = Template::read(&look);
        assert_eq!(template.tint, hsla(look.color(id::COLOR_CARD)));
        assert_eq!(template.edge, hsla(look.color(id::COLOR_GLASS_EDGE)));
        assert_eq!(template.wash, hsla(look.color(id::COLOR_OVERLAY_HOVER)));
        assert_eq!(template.focus, hsla(look.color(id::COLOR_ACCENT)));
        assert_ne!(look.color(id::COLOR_TEXT_PRIMARY), look.color(id::COLOR_TEXT_SECONDARY));
        assert_eq!(template.primary_text, hsla(look.color(id::COLOR_TEXT_PRIMARY)));
        assert_eq!(template.secondary_text, hsla(look.color(id::COLOR_TEXT_SECONDARY)));
        assert_eq!(
            (template.padding, template.padding_small, template.gap),
            (px(12.), px(8.), px(4.))
        );
        // Concentric with the canvas: radius-lg 30 less space-inset-lg 16;
        // radius-sm stays 6.
        assert_eq!((template.radius, template.radius_small), (px(14.), px(6.)));
    }
}
