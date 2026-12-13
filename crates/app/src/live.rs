//! Live objects: places the app fills from what it holds now, instead of
//! what is saved (`- live: yes` in an object's file in `ui/objects/`). They
//! are filled every time the state is read, so a page showing one changes
//! when the app does: a new theme, a project saved.
//!
//! Each live object's values are named in its file; here is only where each
//! comes from. A live place this file does not fill fails the test below,
//! so a new live object cannot ship empty by mistake.

use serde_json::Value;
use skeleton_core::ui::{Data, Place};
use skeleton_core::{Look, Record, book};

use crate::book::{BOOK, heading};
use crate::store::Store;
use crate::store::remote::LINK;

/// The document that says which file of the book is being read: its
/// section `book`, `- path: 06-dhcp.md`.
pub const READING: &str = "reading";

/// A record that holds only its name, its id made from it.
fn named(name: &str) -> Record {
    Record { id: skeleton_core::plain(name), values: vec![("name".to_string(), name.to_string())] }
}

/// What the live place `place` holds now, from `look`, the rest of `data`
/// and what `store` keeps (the file being read, the router's link).
pub fn records(place: &Place, look: &Look, data: &Data, store: &dyn Store) -> Vec<Record> {
    let values = |pairs: &[(&str, String)]| pairs.iter().map(|(name, words)| (name.to_string(), words.clone())).collect();
    match place.name {
        "app" => vec![Record {
            id: "app".to_string(),
            values: values(&[
                ("theme", look.current().name.clone()),
                ("variation", look.variation_name().to_string()),
                ("font", look.font.clone()),
                ("projects", data.records("projects").len().to_string()),
            ]),
        }],
        // One record each, by name: a theme's name is unique among the
        // themes (state.rs), a variation's within its theme.
        "themes" => look.themes.iter().map(|theme| named(&theme.name)).collect(),
        "variations" => look.current().variations().into_iter().map(named).collect(),
        "book" => book::listing(BOOK, heading),
        "reading" => {
            let path = reading(store);
            let text = BOOK.iter().find(|(file, _)| *file == path).map_or("", |(_, text)| *text);
            book::passages(&path, text)
        }
        "link" => vec![link(store)],
        _ => Vec::new(),
    }
}

/// The file of the book being read: the one `open-document` kept, else the
/// book's first (its README).
pub fn reading(store: &dyn Store) -> String {
    let kept = store.read(READING).and_then(|found| found.tree.pointer("/book/path").and_then(Value::as_str).map(str::to_string));
    kept.filter(|path| BOOK.iter().any(|(file, _)| file == path))
        .unwrap_or_else(|| BOOK.first().map_or_else(String::new, |(file, _)| file.to_string()))
}

/// The router's link as the object `link` shows it: which router, and
/// whether its last reading came through.
fn link(store: &dyn Store) -> Record {
    let tree = store.read(LINK).map(|found| found.tree).unwrap_or(Value::Null);
    let words = |key: &str| tree.get(key).and_then(Value::as_str).unwrap_or_default().to_string();
    let router = if words("address").is_empty() { "No router: the demo".to_string() } else { words("address") };
    let state = if words("state").is_empty() { "not connected: the pages show the demo".to_string() } else { words("state") };
    let mut values = vec![("router".to_string(), router), ("state".to_string(), state)];
    match (words("address").is_empty(), words("trouble")) {
        (true, _) => {}
        (false, trouble) if !trouble.is_empty() => values.push(("trouble".to_string(), trouble)),
        (false, _) => values.push(("good".to_string(), if words("said").is_empty() { "Connected".to_string() } else { words("said") })),
    }
    Record { id: "link".to_string(), values }
}

#[cfg(test)]
mod tests {
    use super::*;
    use skeleton_core::Theme;
    use skeleton_core::ui::PLACES;

    /// Every live place is filled, and with only the values its object names.
    #[test]
    fn every_live_place_is_filled_with_its_objects_values() {
        let look = Look::new(vec![Theme::default_theme()]);
        let data = Data::default();
        let store = crate::store::Sqlite::in_memory();
        for place in PLACES.iter().filter(|place| place.live) {
            let records = records(place, &look, &data, &store);
            assert!(!records.is_empty(), "{}: live, and nothing fills it (live.rs)", place.name);
            for record in records {
                assert_eq!(place.check(&record.values), Ok(()), "{}", place.name);
            }
        }
    }
}
