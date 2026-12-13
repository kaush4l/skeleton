//! The components: what a page can show. Each is one folder here, named
//! after it (`tag/` is the component `tag`), holding its data and how it
//! is drawn. Nothing else names a component: the list, the page and the
//! tools read the index this module keeps.
//!
//! A component's data is a struct, each field with its `///` doc, read by
//! serde and described by schemars, the same way a tool's arguments are. So
//! a component is described as the MCP standard describes a tool: a name,
//! a description and a JSON Schema of its data. A model reads both alike.
//!
//! To add one: a folder with a struct, its `Component` impl and
//! `component!(Type)`, and one `mod` line below (Rust compiles only the
//! files it is told about).

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use skeleton_core::{Page, Placed};
use gpui::{AnyElement, AnyEntity, App, Entity, Window};
use schemars::{JsonSchema, Schema};
use serde::de::DeserializeOwned;
use serde_json::Value;

use crate::describe::{self, Description};

/// Register a component (Java: a ServiceLoader entry, made by the compiler).
/// Written last in the component's own file, so its name is its folder's.
macro_rules! component {
    ($type:ty) => {
        inventory::submit! {
            $crate::components::Entry {
                module: module_path!(),
                schema: $crate::describe::schema::<$type>,
                check: $crate::components::check::<$type>,
                draw: $crate::components::draw::<$type>,
            }
        }
    };
}

mod button;
mod card;
mod input;
mod library;
mod tag;
// The shared template the components draw through; not a component, so it
// has no `component!`.
mod template;

// How a component arrives; the skeleton's elements arrive the same way.
pub use template::arrive;

/// What every component does (Java: an interface). The struct that
/// implements it is the component's data.
pub trait Component: DeserializeOwned + JsonSchema {
    /// Draw it from its data. `kept` holds what lives between frames, by
    /// the component's id on the page.
    fn draw(self, id: &str, kept: &mut Kept, window: &mut Window, cx: &mut App) -> AnyElement;
}

/// One component in the index. `component!` makes one per component.
pub struct Entry {
    /// The module path of the component's folder, e.g. `skeleton::components::tag`.
    module: &'static str,
    schema: fn() -> Schema,
    check: fn(Value) -> Result<(), String>,
    draw: fn(&Placed, &mut Kept, &mut Window, &mut App) -> Result<AnyElement, String>,
}

// The one index of components, filled before `main` runs.
inventory::collect!(Entry);

impl Entry {
    /// The component's name: its folder's name.
    pub fn name(&self) -> &'static str {
        self.module.rsplit("::").next().unwrap_or(self.module)
    }

    /// The component as MCP describes a tool: its struct's doc is the
    /// description, each field's doc its data's.
    pub fn describe(&self) -> Description {
        describe::describe(self.name(), (self.schema)())
    }

    /// Whether `data` is data this component takes: refused here, with the
    /// reason, before anything is written.
    pub fn check(&self, data: &[(String, String)]) -> Result<(), String> {
        (self.check)(as_json(data)).map_err(|problem| format!("{}: {problem}", self.name()))
    }

    /// Draw one placed component; its data was checked when the page was read.
    pub fn draw(&self, placed: &Placed, kept: &mut Kept, window: &mut Window, cx: &mut App) -> Result<AnyElement, String> {
        (self.draw)(placed, kept, window, cx)
    }
}

/// Every component, in name order.
pub fn all() -> Vec<&'static Entry> {
    let mut all: Vec<&'static Entry> = inventory::iter::<Entry>.into_iter().collect();
    all.sort_by_key(|entry| entry.name());
    all
}

/// The component with this name, or why there is none.
pub fn find(name: &str) -> Result<&'static Entry, String> {
    inventory::iter::<Entry>.into_iter().find(|entry| entry.name() == name).ok_or_else(|| {
        let names: Vec<&str> = all().iter().map(|entry| entry.name()).collect();
        format!("{name}: not a component this app has ({})", names.join(", "))
    })
}

/// What on the page the app cannot show, one line each: a component it
/// does not have, or data its component does not take.
pub fn problems(page: &Page) -> Vec<String> {
    page.components
        .iter()
        .filter_map(|placed| {
            let problem = find(&placed.component).and_then(|entry| entry.check(&placed.data)).err()?;
            Some(format!("[{}] {problem}", placed.id))
        })
        .collect()
}

/// What components keep between frames, by id: an input's text, cursor and
/// selection. Made the first time it is needed, dropped when its id leaves
/// the page. A clone is the same one: what pops up is drawn later than the
/// page, by the library, and keeps a clone to find its own in.
#[derive(Clone, Default)]
pub struct Kept(Rc<RefCell<HashMap<String, AnyEntity>>>);

impl Kept {
    /// What is kept for `id`, made by `make` the first time (or when the id
    /// was a different component before).
    pub fn get_or_make<T: 'static>(&mut self, id: &str, make: impl FnOnce() -> Entity<T>) -> Entity<T> {
        let found = self.0.borrow().get(id).cloned();
        if let Some(kept) = found.and_then(|any| any.downcast::<T>().ok()) {
            return kept;
        }
        let made = make();
        self.0.borrow_mut().insert(id.to_string(), made.clone().into_any());
        made
    }

    /// What is kept for `id`, when there is a `T`.
    pub fn find<T: 'static>(&self, id: &str) -> Option<Entity<T>> {
        self.0.borrow().get(id).cloned()?.downcast::<T>().ok()
    }

    /// Forget what is kept for everything inside `id`.
    pub fn forget_inside(&self, id: &str) {
        let inside = format!("{id}/");
        self.0.borrow_mut().retain(|id, _| !id.starts_with(&inside));
    }

    /// Keep only what belongs to ids on `page`, and to the skeleton, which
    /// stays: its ids hold a `/`, and the page's cannot.
    pub fn keep_only(&mut self, page: &Page) {
        self.0.borrow_mut().retain(|id, _| id.contains('/') || page.has(id));
    }
}

// What `component!` points each entry at: one copy per component type.

#[doc(hidden)]
pub fn check<C: Component>(data: Value) -> Result<(), String> {
    describe::read_json::<C>(data).map(|_| ())
}

#[doc(hidden)]
pub fn draw<C: Component>(placed: &Placed, kept: &mut Kept, window: &mut Window, cx: &mut App) -> Result<AnyElement, String> {
    let data: C = describe::read_json(as_json(&placed.data))?;
    Ok(data.draw(&placed.id, kept, window, cx))
}

/// Data as the page keeps it (`key, value` text) as a JSON object.
fn as_json(data: &[(String, String)]) -> Value {
    Value::Object(data.iter().map(|(key, value)| (key.clone(), Value::String(value.clone()))).collect())
}

// They use the disk or the OS, so they run on the desktop only.
#[cfg(all(test, not(target_family = "wasm")))]
mod tests {
    use super::*;
    use skeleton_core::Document;

    /// Each component is described as a tool is.
    #[test]
    fn every_component_is_described_as_a_tool_is() {
        let names: Vec<&str> = all().iter().map(|entry| entry.name()).collect();
        assert_eq!(names, ["button", "card", "input", "library", "tag"]);
        for entry in all() {
            let described = entry.describe();
            assert!(!described.description.is_empty(), "{}: no description", entry.name());
            assert_eq!(described.input_schema["type"], "object", "{}", entry.name());
            assert_eq!(described.input_schema["additionalProperties"], false, "{}", entry.name());
            for (key, schema) in described.input_schema["properties"].as_object().into_iter().flatten() {
                assert!(schema["description"].is_string(), "{} {key}: no description", entry.name());
            }
        }
    }

    #[test]
    fn what_the_page_names_but_cannot_show_is_noted() {
        let page = Page::from_file(
            "page.toml",
            "[a]\ncomponent = \"slider\"\n\n[b]\ncomponent = \"tag\"\n\n[c]\ncomponent = \"tag\"\nlabel = \"x\"\n\n[d]\ncomponent = \"input\"\n",
        )
        .unwrap();
        assert_eq!(
            problems(&page),
            [
                "[a] slider: not a component this app has (button, card, input, library, tag)",
                "[b] tag: missing field `text`",
                "[c] tag: unknown field `label`, expected `text`",
            ]
        );
    }

    #[test]
    fn a_card_takes_text_and_maybe_a_title() {
        let card = find("card").unwrap();
        let data = |pairs: &[(&str, &str)]| pairs.iter().map(|&(key, value)| (key.to_string(), value.to_string())).collect::<Vec<_>>();
        assert_eq!(card.check(&data(&[("title", "Look"), ("text", "Theme, variation and font.")])), Ok(()));
        assert_eq!(card.check(&data(&[("text", "Only text.")])), Ok(()));
        assert_eq!(card.check(&data(&[("title", "No text")])), Err("card: missing field `text`".to_string()));
    }
}
