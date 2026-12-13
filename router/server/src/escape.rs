//! Escaping text for HTML: what every page drawn by wickd (`html.rs`, a
//! skin's glance in `look.rs`, the pages' own sentences) writes a value
//! through. Below both the renderer and the skins, so neither reaches the
//! other for it (ARCH-13).

/// Escape text for HTML text and quoted attributes.
pub fn escape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            // A control or invisible format character (BB-L1) is shown as
            // a mark: it can neither break nor hide nor reorder the words.
            c if (c.is_control() && c != '\n' && c != '\t') || wick_core::field::is_invisible(c) => out.push('\u{FFFD}'),
            c => out.push(c),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// BB-L1: an invisible character from the machine (a device's name)
    /// is shown as a mark, as a control character is, so it can neither
    /// hide nor reorder the words around it.
    #[test]
    fn an_invisible_character_is_shown_not_obeyed() {
        assert_eq!(escape("a\u{202E}b\u{200B}c\u{FEFF}"), "a\u{FFFD}b\u{FFFD}c\u{FFFD}");
        assert_eq!(escape("Café 家"), "Café 家");
    }
}
