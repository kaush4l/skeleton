//! The component `card`: a box of words on the work canvas. It is drawn
//! through the shared template (`components/template.rs`), which holds the
//! rules every component follows: the tint, the corners, the arrival and
//! the answer to the pointer.

use gpui::prelude::FluentBuilder;
use gpui::{AnyElement, App, FontWeight, ParentElement, Styled, Window, div};
use schemars::JsonSchema;
use serde::Deserialize;

use super::template::{Template, answer, arrive, plate};
use super::{Component, Kept};

/// A box with rounded corners holding text, under a title if it has one.
#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Card {
    /// The heading at its top. Left out, it has none.
    #[serde(default)]
    title: Option<String>,
    /// The words in it.
    text: String,
}

impl Component for Card {
    fn draw(self, id: &str, _kept: &mut Kept, window: &mut Window, cx: &mut App) -> AnyElement {
        let template = Template::current(cx);
        let card = answer(plate(id, &template), id, &template, template.radius, window, cx)
            .when_some(self.title, |card, title| {
                card.child(div().font_weight(FontWeight::SEMIBOLD).text_color(template.primary_text).child(title))
            })
            .child(div().text_sm().text_color(template.secondary_text).child(self.text));
        arrive(card, id)
    }
}

component!(Card);
