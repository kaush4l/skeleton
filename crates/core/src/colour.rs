//! Colours as theme files write them: `#RRGGBB`, or `#RRGGBBAA` when not
//! fully opaque. Read and written here, both ways. The build script compiles
//! this file too (a build script cannot use the crate it builds), so the
//! default theme's colours are checked with the same code.

/// A colour as `0xRRGGBBAA`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rgba(pub u32);

impl Rgba {
    /// `#RRGGBB` or `#RRGGBBAA`; `None` for anything else. No alpha means
    /// opaque.
    pub fn parse(text: &str) -> Option<Rgba> {
        let digits = text.strip_prefix('#')?;
        if !digits.chars().all(|c| c.is_ascii_hexdigit()) {
            return None;
        }
        let value = u32::from_str_radix(digits, 16).ok()?;
        match digits.len() {
            6 => Some(Rgba(value << 8 | 0xFF)),
            8 => Some(Rgba(value)),
            _ => None,
        }
    }

    /// As theme files write it: `#RRGGBB`, plus `AA` when not fully opaque.
    pub fn to_text(self) -> String {
        if self.0 & 0xFF == 0xFF {
            format!("#{:06X}", self.0 >> 8)
        } else {
            format!("#{:08X}", self.0)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn colours_read_and_write_as_text() {
        assert_eq!(Rgba::parse("#0A84FF"), Some(Rgba(0x0A84FFFF)));
        assert_eq!(Rgba::parse("#0A84FF26"), Some(Rgba(0x0A84FF26)));
        assert_eq!(Rgba::parse("0A84FF"), None);
        assert_eq!(Rgba::parse("#+A84FF"), None);
        assert_eq!(Rgba(0x0A84FFFF).to_text(), "#0A84FF");
        assert_eq!(Rgba(0x0A84FF26).to_text(), "#0A84FF26");
    }
}
