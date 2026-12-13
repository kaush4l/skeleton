//! A token's value, of one of three kinds: a colour, a size or a picture.
//! A token's kind is its default value: the default theme writes `#…` for a
//! colour, a number for a size, and a picture's name (or `none`) for a
//! picture. The build script compiles this file too (a build script cannot
//! use the crate it builds), so every theme the app ships is checked with
//! the same code that reads a theme at runtime.

use crate::colour::Rgba;

/// The most a picture may weigh, in bytes. A shipped picture is compiled in,
/// and a browser downloads each one before the app starts; a saved one is
/// kept in the theme's folder. The build and a save check the same limit.
pub const MOST_PICTURE_BYTES: u64 = 1_000_000;

/// The most bytes a picture's name holds.
const MOST_NAME_BYTES: usize = 32;

/// What is wrong with a name that is not a picture's.
const NOT_A_NAME: &str = "not a picture's name (lower-case letters, digits and dashes, at most 32)";

/// A picture's name: its file's name without the extension. Lower-case
/// letters, digits and dashes, starting with a letter, at most 32. It is
/// checked once, here, so a name that exists is a name a file can have: no
/// `/`, no `..`, no leading dot. It lives inline (a fixed array and its
/// length), so it is `Copy` and a setting never needs a heap or a leak.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct PictureName {
    bytes: [u8; MOST_NAME_BYTES],
    len: u8,
}

impl PictureName {
    /// The name `text` writes, or why it is not one.
    pub fn new(text: &str) -> Result<PictureName, String> {
        let valid = text.len() <= MOST_NAME_BYTES
            && text.starts_with(|c: char| c.is_ascii_lowercase())
            && text.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-');
        if !valid {
            return Err(NOT_A_NAME.to_string());
        }
        let mut bytes = [0; MOST_NAME_BYTES];
        bytes[..text.len()].copy_from_slice(text.as_bytes());
        Ok(PictureName { bytes, len: text.len() as u8 })
    }

    /// The name of the picture in the file `file_name`: a `.jpg`, `.jpeg`
    /// or `.png`, whose stem is a picture's name.
    pub fn from_file(file_name: &str) -> Result<PictureName, String> {
        let stem = match file_name.rsplit_once('.') {
            Some((stem, "jpg" | "jpeg" | "png")) => stem,
            _ => return Err(format!("{file_name}: not a picture (.jpg, .jpeg or .png)")),
        };
        PictureName::new(stem).map_err(|problem| format!("{file_name}: {problem}"))
    }

    /// The name as text.
    pub fn as_str(&self) -> &str {
        // Only ASCII went in (`new` checked it), so this never gives "".
        std::str::from_utf8(&self.bytes[..usize::from(self.len)]).unwrap_or_default()
    }
}

impl std::fmt::Display for PictureName {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.as_str())
    }
}

/// One token's value (Java: a sealed interface with one record per kind).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Setting {
    /// `#RRGGBB`, or `#RRGGBBAA` when not fully opaque.
    Colour(Rgba),
    /// A number, never negative: px, unless the token's about text names
    /// another measure.
    Size(f32),
    /// A picture in the theme's own folder, by name; `None` is no picture
    /// (`none`).
    Picture(Option<PictureName>),
}

/// The word a theme writes for "no picture".
const NO_PICTURE: &str = "none";

impl Setting {
    /// A default theme's value: its text says its kind. `#…` is a colour,
    /// a number is a size, anything else a picture (a name, or `none`).
    pub fn read_default(text: &str) -> Result<Setting, String> {
        // The text decides only the kind. Reading it is `read_like`'s, so a
        // default is refused for the same reasons as any other value: "-4"
        // is a size, and refused as one.
        let kind = if text.starts_with('#') {
            Setting::Colour(Rgba(0))
        } else if text.parse::<f32>().is_ok() {
            Setting::Size(0.0)
        } else {
            Setting::Picture(None)
        };
        kind.read_like(text)
    }

    /// Another theme's value, read as the kind of `self` (the default's).
    /// A picture's name is only checked as a name: whether the theme's
    /// folder holds the file is for whoever has the folder to say.
    pub fn read_like(self, text: &str) -> Result<Setting, String> {
        match self {
            Setting::Colour(_) => Rgba::parse(text).map(Setting::Colour).ok_or_else(|| "not a colour".to_string()),
            Setting::Size(_) => read_size(text).map(Setting::Size).ok_or_else(|| "not a size (a number, 0 or more)".to_string()),
            Setting::Picture(_) => read_picture(text).map(Setting::Picture).ok_or_else(|| format!("{NOT_A_NAME}, or {NO_PICTURE}")),
        }
    }

    /// As theme files write it: what `read_like` reads back.
    pub fn to_text(self) -> String {
        match self {
            Setting::Colour(rgba) => rgba.to_text(),
            // `{}` writes 12.0 as "12" and 2.5 as "2.5".
            Setting::Size(number) => number.to_string(),
            Setting::Picture(name) => name.map_or(NO_PICTURE.to_string(), |name| name.to_string()),
        }
    }
}

/// A number, 0 or more. Rust reads "NaN" and "inf" as numbers too, and
/// neither is a size anything can be drawn at.
fn read_size(text: &str) -> Option<f32> {
    let number: f32 = text.parse().ok()?;
    (number.is_finite() && number >= 0.0).then_some(number)
}

/// `Some(None)` for `none`, `Some(Some(name))` for a picture's name, `None`
/// for anything else.
fn read_picture(text: &str) -> Option<Option<PictureName>> {
    if text == NO_PICTURE {
        return Some(None);
    }
    PictureName::new(text).ok().map(Some)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_picture_name_is_a_small_checked_value() {
        let name = PictureName::new("pebbles-light").unwrap();
        assert_eq!(name.as_str(), "pebbles-light");
        assert!(PictureName::new(&"a".repeat(32)).is_ok());
        let refused = Err("not a picture's name (lower-case letters, digits and dashes, at most 32)".to_string());
        for wrong in [&"a".repeat(33), "", "Beach", "1st", "sea_side", "../x", "a/b", ".hidden"] {
            assert_eq!(PictureName::new(wrong), refused, "{wrong:?}");
        }
        assert_eq!(PictureName::from_file("pebbles-light.jpg"), Ok(name));
        assert_eq!(PictureName::from_file("notes.txt"), Err("notes.txt: not a picture (.jpg, .jpeg or .png)".to_string()));
        assert_eq!(
            PictureName::from_file("../x.jpg"),
            Err("../x.jpg: not a picture's name (lower-case letters, digits and dashes, at most 32)".to_string())
        );
    }

    const NOT_A_PICTURE_OR_NONE: &str = "not a picture's name (lower-case letters, digits and dashes, at most 32), or none";

    #[test]
    fn a_default_value_says_its_kind() {
        assert_eq!(Setting::read_default("#0A84FF"), Ok(Setting::Colour(Rgba(0x0A84FFFF))));
        assert_eq!(Setting::read_default("12"), Ok(Setting::Size(12.0)));
        assert_eq!(Setting::read_default("2.5"), Ok(Setting::Size(2.5)));
        assert_eq!(Setting::read_default("none"), Ok(Setting::Picture(None)));
        assert_eq!(Setting::read_default("pebbles-dark"), Ok(Setting::Picture(Some(PictureName::new("pebbles-dark").unwrap()))));
        assert_eq!(Setting::read_default("#12"), Err("not a colour".to_string()));
        assert_eq!(Setting::read_default("beach"), Ok(Setting::Picture(Some(PictureName::new("beach").unwrap()))));
        assert_eq!(Setting::read_default("Beach"), Err(NOT_A_PICTURE_OR_NONE.to_string()));
    }

    #[test]
    fn a_value_is_read_as_its_defaults_kind() {
        let size = Setting::Size(12.0);
        assert_eq!(size.read_like("20"), Ok(Setting::Size(20.0)));
        for wrong in ["#FFFFFF", "wide", "-4", "NaN", "inf"] {
            assert_eq!(size.read_like(wrong), Err("not a size (a number, 0 or more)".to_string()), "{wrong}");
        }
        assert_eq!(Setting::Colour(Rgba(0xFF)).read_like("12"), Err("not a colour".to_string()));
        assert_eq!(Setting::Picture(None).read_like("12"), Err(NOT_A_PICTURE_OR_NONE.to_string()));
    }

    #[test]
    fn settings_write_as_they_read() {
        for (setting, text) in [
            (Setting::Colour(Rgba(0x0A84FF26)), "#0A84FF26"),
            (Setting::Size(12.0), "12"),
            (Setting::Size(2.5), "2.5"),
            (Setting::Picture(None), "none"),
            (Setting::Picture(Some(PictureName::new("pebbles-dark").unwrap())), "pebbles-dark"),
        ] {
            assert_eq!(setting.to_text(), text);
            assert_eq!(setting.read_like(text), Ok(setting));
        }
    }
}
