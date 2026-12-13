//! The preferences: which theme, which variation and which font the app
//! shows, on top of the defaults (the default theme, in the first
//! variation, in the built-in font). The preferences name only what
//! differs; whatever they leave out stays as built in.
//!
//! Preferences are a plain struct: serde maps a kept tree onto it and back,
//! so its fields are the file's keys (`## look`, `- font: Amarante`).
//!
//! Preferences hold names, as written. Whether a name is a theme, a
//! variation or a font the app has is checked in one place,
//! `Look::with_preferences`, both when the app reads them and when a tool
//! changes them.

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::document::read_struct;
use crate::{DEFAULT_FONT, DEFAULT_NAME, Document, VARIATIONS};

/// What the preferences set.
#[derive(Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Preferences {
    /// What the app shows: the section `view`.
    #[serde(default)]
    pub view: View,
    /// What the app looks like: the section `look`.
    #[serde(default)]
    pub look: Picks,
    /// Which router the app reads: the section `router`, written only when
    /// one is picked.
    #[serde(default, skip_serializing_if = "RouterPick::is_empty")]
    pub router: RouterPick,
    /// What the source held that is not a preference, one line each.
    #[serde(skip)]
    pub notes: Vec<String>,
}

/// The look's picks, by name. `None`: left as built in.
/// What the app shows.
#[derive(Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct View {
    /// The page: one of the app's pages' names, e.g. "showcase".
    #[serde(skip_serializing_if = "Option::is_none")]
    pub page: Option<String>,
}

/// The router the app reads and acts on, by the address its server answers
/// at. `None`: in a browser, the router that served the page; on the
/// desktop, none, so the pages show what ships in `ui/data` (a demo).
#[derive(Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct RouterPick {
    /// E.g. "http://127.0.0.1:8088" or "https://192.168.1.1:8443".
    #[serde(skip_serializing_if = "Option::is_none")]
    pub address: Option<String>,
    /// The router's certificate's SHA-256, as wickd shows it (`AB:CD:...`):
    /// the desktop reads a router over TLS only when it matches.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fingerprint: Option<String>,
}

impl RouterPick {
    /// Whether it picks nothing: no router, so the demo.
    pub fn is_empty(&self) -> bool {
        self.address.is_none() && self.fingerprint.is_none()
    }
}

#[derive(Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Picks {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub theme: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub variation: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub font: Option<String>,
}

impl Document for Preferences {
    fn from_tree(tree: Value) -> Preferences {
        let (mut preferences, notes): (Preferences, _) = read_struct(tree);
        preferences.notes = notes;
        preferences
    }

    fn to_tree(&self) -> Value {
        serde_json::to_value(self).expect("names are text, so preferences are always a tree")
    }

    /// The built-in picks: a file shows each one it leaves unset.
    fn defaults(&self) -> Value {
        json!({ "view": { "page": "home" }, "look": { "theme": DEFAULT_NAME, "variation": VARIATIONS[0], "font": DEFAULT_FONT } })
    }

    fn notes(&mut self) -> &mut Vec<String> {
        &mut self.notes
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_file_sets_only_what_it_names() {
        let preferences = Preferences::from_file("preferences.toml", "[look]\nvariation = \"dark\"\n").unwrap();
        let dark = Picks { variation: Some("dark".to_string()), ..Picks::default() };
        assert_eq!(preferences, Preferences { look: dark, ..Preferences::default() });
        // The same preferences in Markdown.
        assert_eq!(Preferences::from_file("preferences.md", "## look\n- variation: dark\n").unwrap(), preferences);
    }

    #[test]
    fn the_file_notes_what_is_not_a_preference() {
        let preferences = Preferences::from_file(
            "preferences.toml",
            "name = \"Mine\"\n[look]\ntheme = \"Terminal\"\nsize = \"big\"\n[window]\nsize = \"big\"\n",
        )
        .unwrap();
        assert_eq!(preferences.look.theme.as_deref(), Some("Terminal"));
        assert_eq!(preferences.notes, ["name: not used", "[look] size: not used", "[window]: not used"]);
    }

    #[test]
    fn the_router_is_picked_by_its_address() {
        let preferences = Preferences::from_file("preferences.md", "## router\n- address: http://127.0.0.1:8088\n").unwrap();
        assert_eq!(preferences.router.address.as_deref(), Some("http://127.0.0.1:8088"));
        assert!(preferences.notes.is_empty());
    }

    #[test]
    fn written_preferences_read_back_the_same_in_both_formats() {
        let look = Picks { theme: Some("Terminal".to_string()), font: Some("Menlo".to_string()), ..Picks::default() };
        let preferences = Preferences { look, ..Preferences::default() };
        for file_name in crate::format::file_names("preferences") {
            let text = preferences.to_file(&file_name).unwrap();
            assert_eq!(Preferences::from_file(&file_name, &text).unwrap(), preferences, "{file_name}");
        }
        // What it leaves built in is shown as a comment.
        let toml = preferences.to_file("preferences.toml").unwrap();
        assert!(toml.contains("\n[look]\ntheme = \"Terminal\"\n# variation = \"light\"\nfont = \"Menlo\"\n"), "{toml}");
    }
}
