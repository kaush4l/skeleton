//! The core: what the app knows, with no GPUI and no file access in it.
//! Today that is the tokens, known at build time from the default theme;
//! the other themes the app ships, compiled in; themes, the preferences and
//! the page, each a document kept as a tree (read from a file's text in any
//! format, or from wherever else keeps it); the look they make together; and
//! the skeleton the app draws first (`ui`).

pub mod book;
mod colour;
mod document;
mod format;
mod look;
mod page;
mod preferences;
mod records;
pub mod router;
mod setting;
mod theme;
pub mod ui;

pub use colour::Rgba;
pub use document::{Document, read_struct};
pub use format::{file_names, from_text, readable, to_text};
pub use look::Look;
pub use page::{Page, Placed, Region};
pub use preferences::{Picks, Preferences, RouterPick, View};
pub use records::{Record, Records};
pub use setting::{MOST_PICTURE_BYTES, PictureName, Setting};
pub use theme::{Change, Row, Theme, Value};

/// The font the app draws with unless the preferences pick another. The
/// app carries its file, so it is there on every machine.
pub const DEFAULT_FONT: &str = "Amarante";

/// One token: its name, what it is for, and its default in each variation
/// (in the order of `VARIATIONS`). Every default is of one kind, the
/// token's: a colour, a size or a picture.
#[derive(Debug)]
pub struct Token {
    pub name: &'static str,
    pub about: &'static str,
    pub defaults: &'static [Setting],
}

/// A token's place in `TOKENS`, whatever its kind.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TokenId(pub usize);

/// A colour token's place in `TOKENS`. The build writes one id per token
/// in `id`, typed by the token's kind, so code that draws with a token
/// names it, and a misspelt name, or a size asked for with a colour token,
/// does not compile.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ColourToken(pub TokenId);

/// A size token's place in `TOKENS` (see `ColourToken`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SizeToken(pub TokenId);

/// A picture token's place in `TOKENS` (see `ColourToken`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PictureToken(pub TokenId);

/// A name in lower-case letters a-z and digits, `-` between the runs of
/// them ("Deep Ocean" → `deep-ocean`). Two names are the same name when
/// this gives the same text: so names are compared, and give a theme's
/// folder and a component's id, with one rule.
pub fn plain(name: &str) -> String {
    let mut plain = String::new();
    for c in name.chars() {
        if c.is_ascii_alphanumeric() {
            plain.push(c.to_ascii_lowercase());
        } else if !plain.is_empty() && !plain.ends_with('-') {
            plain.push('-');
        }
    }
    plain.trim_end_matches('-').to_string()
}

/// A variation's place in `VARIATIONS`, by its name, or why it has none.
/// The one place a variation is found by name.
pub fn variation(name: &str) -> Result<usize, String> {
    VARIATIONS
        .iter()
        .position(|&known| known == name)
        .ok_or_else(|| format!("{name}: not a variation this app has ({})", VARIATIONS.join(", ")))
}

/// A theme the app ships besides the default: its theme file, and the
/// pictures its folder holds. All compiled in, so they are there on every
/// target, the browser included.
#[derive(Clone, Copy, Debug)]
pub struct Shipped {
    /// The theme's name: what its file says.
    pub name: &'static str,
    /// The theme file's name, which gives its format.
    pub file_name: &'static str,
    /// The theme file's text, as it is.
    pub text: &'static str,
    /// Each picture in the theme's folder: its file name, its bytes, in file
    /// name order. The app decodes them.
    pub pictures: &'static [(&'static str, &'static [u8])],
}

/// The pictures of the shipped theme named `theme` (compared with `plain`):
/// each one's file name and bytes. Empty for the default theme, which ships
/// none, and for any name the app does not ship.
pub fn shipped_pictures(theme: &str) -> &'static [(&'static str, &'static [u8])] {
    let wanted = plain(theme);
    SHIPPED.iter().find(|shipped| plain(shipped.name) == wanted).map_or(&[], |shipped| shipped.pictures)
}

// DEFAULT_NAME, VARIATIONS, TOKENS and `id` (from themes/default/theme.toml),
// and SHIPPED (every other theme in themes/, with the pictures in its
// folder): written by build.rs before this crate compiles.
include!(concat!(env!("OUT_DIR"), "/defaults.rs"));

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_shipped_theme_carries_exactly_the_pictures_it_names() {
        for theme in Theme::built_in() {
            let mut carried: Vec<String> = shipped_pictures(&theme.name)
                .iter()
                .map(|&(file, bytes)| {
                    assert!(!bytes.is_empty() && bytes.len() as u64 <= MOST_PICTURE_BYTES, "{file}");
                    PictureName::from_file(file).unwrap().to_string()
                })
                .collect();
            carried.sort();
            let named: Vec<String> = theme.pictures().iter().map(|name| name.to_string()).collect();
            assert_eq!(carried, named, "{}", theme.name);
        }
        let files: Vec<&str> = shipped_pictures("cat").iter().map(|&(file, _)| file).collect();
        assert_eq!(files, ["pebbles-dark.jpg", "pebbles-light.jpg"]);
        assert!(shipped_pictures("Nowhere").is_empty());
    }
}
