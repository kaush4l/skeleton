//! Theme tokens. Front ends read colours and sizes from here and nowhere
//! else: a token changed here changes every target.

/// A colour token, sRGB.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rgb(pub u8, pub u8, pub u8);

impl Rgb {
    /// `#rrggbb`, for CSS.
    pub fn hex(self) -> String {
        format!("#{:02x}{:02x}{:02x}", self.0, self.1, self.2)
    }

    /// `0xRRGGBB`, for GPUI's `rgb()`.
    pub fn to_u32(self) -> u32 {
        (self.0 as u32) << 16 | (self.1 as u32) << 8 | self.2 as u32
    }
}

/// Every token a front end may read. Colours differ per palette; sizes are
/// shared ([`SIZES`]).
#[derive(Debug, PartialEq)]
pub struct Theme {
    pub name: ThemeName,
    /// Page behind everything.
    pub background: Rgb,
    /// Card fill.
    pub surface: Rgb,
    pub text: Rgb,
    pub muted: Rgb,
    /// Primary button fill.
    pub accent: Rgb,
    /// Text on `accent`.
    pub on_accent: Rgb,
    pub border: Rgb,
    pub size: Sizes,
}

/// Size tokens in logical pixels. The terminal has no pixels: it uses the
/// colours and maps gaps and padding to cells (see the tui crate).
#[derive(Debug, PartialEq)]
pub struct Sizes {
    pub radius: f32,
    pub gap_sm: f32,
    pub gap_md: f32,
    /// Inside a card.
    pub padding: f32,
    pub card_width: f32,
    pub title: f32,
    pub body: f32,
}

pub const SIZES: Sizes = Sizes { radius: 12.0, gap_sm: 8.0, gap_md: 16.0, padding: 24.0, card_width: 320.0, title: 22.0, body: 15.0 };

pub static LIGHT: Theme = Theme {
    name: ThemeName::Light,
    background: Rgb(0xf4, 0xf4, 0xf5),
    surface: Rgb(0xff, 0xff, 0xff),
    text: Rgb(0x18, 0x18, 0x1b),
    muted: Rgb(0x71, 0x71, 0x7a),
    accent: Rgb(0x25, 0x63, 0xeb),
    on_accent: Rgb(0xff, 0xff, 0xff),
    border: Rgb(0xd4, 0xd4, 0xd8),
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
    size: SIZES,
};

/// Which palette is active: the theme token the app's state holds.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ThemeName {
    #[default]
    Light,
    Dark,
}

impl ThemeName {
    pub fn toggled(self) -> Self {
        match self {
            ThemeName::Light => ThemeName::Dark,
            ThemeName::Dark => ThemeName::Light,
        }
    }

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
