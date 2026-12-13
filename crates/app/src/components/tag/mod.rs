//! The component `tag`, drawn through the shared template
//! (`components/template.rs`).

use gpui::{AnyElement, App, ParentElement, Styled, Window, div};
use schemars::JsonSchema;
use serde::Deserialize;

use super::template::{Template, arrive, plate};
use super::{Component, Kept};

/// A short label that marks something.
#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Tag {
    /// The words on it.
    text: String,
}

impl Component for Tag {
    fn draw(self, id: &str, _kept: &mut Kept, _window: &mut Window, cx: &mut App) -> AnyElement {
        let template = Template::current(cx);
        // A label does nothing under the pointer, so it does not answer it.
        let tag = plate(id, &template)
            .rounded(template.radius_small)
            .px(template.padding_small)
            .py(template.gap)
            .child(div().text_xs().text_color(template.primary_text).child(self.text));
        arrive(tag, id)
    }
}

component!(Tag);
