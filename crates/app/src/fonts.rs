//! The fonts the app draws with: Amarante, which the app carries in itself
//! (so it is there on every machine), and every font installed on the
//! machine. Which one the text is drawn in is a preference, `font`, checked
//! against `installed` (core's `Look::with_preferences`).

use std::borrow::Cow;

use gpui::App;
use skeleton_core::DEFAULT_FONT;

/// The built-in font's file, compiled into the app. SIL Open Font License
/// 1.1: fonts/amarante/OFL.txt travels with it.
const BUILT_IN: &[u8] = include_bytes!("../../../fonts/amarante/Amarante-Regular.ttf");

/// Give GPUI the built-in font, so it draws with it as with one installed.
pub fn load(cx: &mut App) {
    if let Err(e) = cx.text_system().add_fonts(vec![Cow::Borrowed(BUILT_IN)]) {
        eprintln!("{DEFAULT_FONT}: not loaded, so not shown: {e}");
    }
}

/// Every font family the app can draw with, by name: each one installed
/// now, and the built-in one. Asked of the OS each time (about 10 ms, for
/// 180 families), so a font installed while the app runs is there at the
/// next reload.
pub fn installed() -> Vec<String> {
    let mut families = listed();
    families.push(DEFAULT_FONT.to_string());
    families
}

/// The font families installed on the machine, as the OS lists them.
#[cfg(not(target_family = "wasm"))]
fn listed() -> Vec<String> {
    font_kit::source::SystemSource::new().all_families().unwrap_or_else(|e| {
        eprintln!("the installed fonts could not be listed, so only {DEFAULT_FONT} is known: {e:?}");
        Vec::new()
    })
}

/// A browser lets a page list no installed fonts, so there none are known.
#[cfg(target_family = "wasm")]
fn listed() -> Vec<String> {
    Vec::new()
}

// They use the disk or the OS, so they run on the desktop only.
#[cfg(all(test, not(target_family = "wasm")))]
mod tests {
    use super::*;

    #[test]
    fn the_file_the_app_carries_is_the_built_in_font() {
        let font = font_kit::font::Font::from_bytes(std::sync::Arc::new(BUILT_IN.to_vec()), 0).unwrap();
        assert_eq!(font.family_name(), DEFAULT_FONT);
        assert!(installed().iter().any(|family| family == DEFAULT_FONT));
    }
}
