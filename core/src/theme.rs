//! Theme tokens: every colour and size a renderer may use.
//!
//! Renderers read style from here and nowhere else, so one token changed
//! here changes every page. There are two palettes, light and dark; sizes are
//! shared. The status colours (ok, warning, problem) are the colours of
//! badges: green for "working", amber for "look at this", red for "broken".

/// A colour token, sRGB.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rgb(pub u8, pub u8, pub u8);

impl Rgb {
    /// `#rrggbb`, for CSS.
    pub fn hex(self) -> String {
        format!("#{:02x}{:02x}{:02x}", self.0, self.1, self.2)
    }

    /// How bright the colour looks, from 0 (black) to 1 (white): WCAG 2.2's
    /// relative luminance.
    pub fn luminance(self) -> f64 {
        let channel = |value: u8| {
            let c = f64::from(value) / 255.0;
            if c <= 0.04045 {
                c / 12.92
            } else {
                ((c + 0.055) / 1.055).powf(2.4)
            }
        };
        0.2126 * channel(self.0) + 0.7152 * channel(self.1) + 0.0722 * channel(self.2)
    }

    /// The contrast ratio of two colours, from 1 (the same) to 21 (black on
    /// white): WCAG 2.2's formula.
    pub fn contrast(self, other: Rgb) -> f64 {
        let (a, b) = (self.luminance(), other.luminance());
        (a.max(b) + 0.05) / (a.min(b) + 0.05)
    }
}

/// WCAG 2.2 AA: body text against its background (1.4.3).
pub const TEXT_CONTRAST: f64 = 4.5;

/// WCAG 2.2 AA: the outline of a control against what is around it (1.4.11).
pub const CONTROL_CONTRAST: f64 = 3.0;

/// Every colour token, for one palette, plus the shared sizes.
#[derive(Debug, PartialEq)]
pub struct Theme {
    pub name: ThemeName,
    /// Page behind everything.
    pub background: Rgb,
    /// Card fill.
    pub surface: Rgb,
    pub text: Rgb,
    pub muted: Rgb,
    /// Primary buttons, links, the current menu item.
    pub accent: Rgb,
    /// Text on `accent`.
    pub on_accent: Rgb,
    /// Lines around cards and tables (decoration only).
    pub border: Rgb,
    /// The outline of things people use: inputs, buttons, the "?" circle.
    /// At least 3:1 against the page and the card (WCAG 2.2, 1.4.11), so a
    /// text box can be found without guessing.
    pub control: Rgb,
    /// Status colours: text and border of a badge.
    pub ok: Rgb,
    pub warning: Rgb,
    pub problem: Rgb,
    /// The two lines of a speed graph (`/graphs`): what came in (solid)
    /// and what went out (dashed). Lines are things people must see, so
    /// each stands out at least 3:1 from the card (WCAG 2.2, 1.4.11).
    pub received: Rgb,
    pub sent: Rgb,
    pub size: Sizes,
}

/// Size tokens in logical pixels.
#[derive(Debug, PartialEq)]
pub struct Sizes {
    pub radius: f32,
    pub gap_sm: f32,
    pub gap_md: f32,
    /// Inside a card.
    pub padding: f32,
    /// The narrowest a card in a grid may get before the grid wraps.
    pub card_width: f32,
    /// The widest the page's content may get on a large screen.
    pub content_width: f32,
    pub title: f32,
    pub heading: f32,
    pub body: f32,
    /// Muted text, expert terms, code.
    pub small: f32,
}

pub const SIZES: Sizes = Sizes {
    radius: 12.0,
    gap_sm: 8.0,
    gap_md: 16.0,
    padding: 20.0,
    card_width: 280.0,
    content_width: 1040.0,
    title: 24.0,
    heading: 17.0,
    body: 15.0,
    small: 13.0,
};

pub static LIGHT: Theme = Theme {
    name: ThemeName::Light,
    background: Rgb(0xf4, 0xf4, 0xf5),
    surface: Rgb(0xff, 0xff, 0xff),
    text: Rgb(0x18, 0x18, 0x1b),
    muted: Rgb(0x5f, 0x5f, 0x68),
    accent: Rgb(0x25, 0x63, 0xeb),
    on_accent: Rgb(0xff, 0xff, 0xff),
    border: Rgb(0xd4, 0xd4, 0xd8),
    control: Rgb(0x76, 0x76, 0x7f),
    ok: Rgb(0x15, 0x80, 0x3d),
    warning: Rgb(0xa1, 0x4a, 0x07),
    problem: Rgb(0xb9, 0x1c, 0x1c),
    received: Rgb(0x25, 0x63, 0xeb),
    sent: Rgb(0xc2, 0x41, 0x0c),
    size: SIZES,
};

pub static DARK: Theme = Theme {
    name: ThemeName::Dark,
    background: Rgb(0x09, 0x09, 0x0b),
    surface: Rgb(0x18, 0x18, 0x1b),
    text: Rgb(0xf4, 0xf4, 0xf5),
    muted: Rgb(0xa1, 0xa1, 0xaa),
    accent: Rgb(0x60, 0xa5, 0xfa),
    on_accent: Rgb(0x09, 0x09, 0x0b),
    border: Rgb(0x3f, 0x3f, 0x46),
    control: Rgb(0x75, 0x75, 0x7e),
    ok: Rgb(0x4a, 0xde, 0x80),
    warning: Rgb(0xfb, 0xbf, 0x24),
    problem: Rgb(0xf8, 0x71, 0x71),
    received: Rgb(0x60, 0xa5, 0xfa),
    sent: Rgb(0xfb, 0x92, 0x3c),
    size: SIZES,
};

/// Which palette a page uses.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ThemeName {
    #[default]
    Light,
    Dark,
}

impl ThemeName {
    pub fn label(self) -> &'static str {
        match self {
            ThemeName::Light => "light",
            ThemeName::Dark => "dark",
        }
    }

    pub fn tokens(self) -> &'static Theme {
        match self {
            ThemeName::Light => &LIGHT,
            ThemeName::Dark => &DARK,
        }
    }
}

impl Sizes {
    /// The pixel value of a view-tree gap.
    pub fn gap(&self, gap: crate::node::Gap) -> f32 {
        match gap {
            crate::node::Gap::Sm => self.gap_sm,
            crate::node::Gap::Md => self.gap_md,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn both_palettes_share_sizes_but_not_colours() {
        assert_eq!(LIGHT.size, DARK.size);
        assert_ne!(LIGHT.background, DARK.background);
        assert_ne!(LIGHT.ok, DARK.ok);
    }

    #[test]
    fn status_colours_differ_from_each_other() {
        for theme in [&LIGHT, &DARK] {
            assert_ne!(theme.ok, theme.warning);
            assert_ne!(theme.warning, theme.problem);
        }
    }

    #[test]
    fn every_text_colour_reads_on_the_page_and_on_a_card() {
        for theme in [&LIGHT, &DARK] {
            for behind in [theme.background, theme.surface] {
                for (name, colour) in [
                    ("text", theme.text),
                    ("muted", theme.muted),
                    ("accent", theme.accent),
                    ("ok", theme.ok),
                    ("warning", theme.warning),
                    ("problem", theme.problem),
                ] {
                    let ratio = colour.contrast(behind);
                    assert!(ratio >= TEXT_CONTRAST, "{} {name} on {}: {ratio:.2}", theme.name.label(), behind.hex());
                }
            }
            assert!(theme.on_accent.contrast(theme.accent) >= TEXT_CONTRAST);
        }
    }

    #[test]
    fn every_control_outline_stands_out_from_the_page_and_the_card() {
        for theme in [&LIGHT, &DARK] {
            for behind in [theme.background, theme.surface] {
                let ratio = theme.control.contrast(behind);
                assert!(ratio >= CONTROL_CONTRAST, "{} control on {}: {ratio:.2}", theme.name.label(), behind.hex());
            }
        }
    }

    #[test]
    fn both_graph_lines_stand_out_from_the_page_and_the_card() {
        for theme in [&LIGHT, &DARK] {
            for behind in [theme.background, theme.surface] {
                for (name, line) in [("received", theme.received), ("sent", theme.sent)] {
                    let ratio = line.contrast(behind);
                    assert!(ratio >= CONTROL_CONTRAST, "{} {name} line on {}: {ratio:.2}", theme.name.label(), behind.hex());
                }
            }
            assert_ne!(theme.received, theme.sent);
        }
    }

    #[test]
    fn hex_is_css_ready() {
        assert_eq!(Rgb(0x25, 0x63, 0xeb).hex(), "#2563eb");
    }
}
