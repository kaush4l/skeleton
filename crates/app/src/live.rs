//! Live objects: places the app fills from what it holds now, instead of
//! what is saved (`- live: yes` in an object's file in `ui/objects/`). They
//! are filled every time the state is read, so a page showing one changes
//! when the app does: a new theme, a project saved.
//!
//! Each live object's values are named in its file; here is only where each
//! comes from. A live place this file does not fill fails the test below,
//! so a new live object cannot ship empty by mistake.

use skeleton_core::ui::{Data, Place};
use skeleton_core::{Look, Record};

/// A record that holds only its name, its id made from it.
fn named(name: &str) -> Record {
    Record { id: skeleton_core::plain(name), values: vec![("name".to_string(), name.to_string())] }
}

/// What the live place `place` holds now, from `look` and the rest of `data`.
pub fn records(place: &Place, look: &Look, data: &Data) -> Vec<Record> {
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
        _ => Vec::new(),
    }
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
        for place in PLACES.iter().filter(|place| place.live) {
            let records = records(place, &look, &data);
            assert!(!records.is_empty(), "{}: live, and nothing fills it (live.rs)", place.name);
            for record in records {
                assert_eq!(place.check(&record.values), Ok(()), "{}", place.name);
            }
        }
    }
}
