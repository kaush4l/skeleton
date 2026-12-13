//! Theme tokens: every colour, size, shadow and movement a renderer may use.
//!
//! Renderers read style from here and nowhere else, so one token changed
//! here changes every page. There are two palettes, light and dark; sizes,
//! type and motion are shared.
//!
//! In plain words, a page is built in layers, like sheets of frosted glass
//! held in front of a lit wall:
//!
//! 1. **The air** ([`Theme::background`] and three soft [`Theme::glows`]):
//!    the lit wall at the back. Nothing is written straight on it except a
//!    page's title and a few quiet lines.
//! 2. **Cards** ([`Theme::card`]): the content, on a see-through tint (not
//!    glass: only what floats over content blurs it).
//! 3. **Wells** ([`Theme::well`]): inside a card, the calm boxes you type
//!    in, and code.
//! 4. **Bars** ([`Theme::bar`]): what floats above the content: the top
//!    bar, the menu, the side menu, the banners that wait for you. Thicker
//!    glass, a deeper shadow.
//!
//! Because the glass lets the air through, a colour's contrast depends on
//! what is behind it. Every glass layer is a [`Material`] (a tint and how
//! much of it covers what is behind), so the tests below can lay each layer
//! over the brightest and darkest parts of the air and measure the text on
//! the result: WCAG 2.2 AA everywhere, in both palettes.
//!
//! The status colours (ok, warning, problem) are the colours of badges:
//! green for "working", amber for "look at this", red for "broken".
//!
//! Movement is a spring ([`Spring`]): Apple's two numbers, how much it
//! bounces (damping) and how quickly it arrives (response). The stylesheet
//! gets each spring as a CSS `linear()` curve sampled from the spring's own
//! motion, and the time it takes to settle.

/// A colour token, sRGB.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rgb(pub u8, pub u8, pub u8);

impl Rgb {
    /// `#rrggbb`, for CSS.
    pub fn hex(self) -> String {
        format!("#{:02x}{:02x}{:02x}", self.0, self.1, self.2)
    }

    /// `r g b`, for CSS's `rgb(var(--x) / 50%)`: one token, any strength.
    pub fn channels(self) -> String {
        format!("{} {} {}", self.0, self.1, self.2)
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

    /// What the eye sees when this colour covers `alpha` (0 to 1) of
    /// `behind`: the browser's "source over" mixing, channel by channel.
    pub fn over(self, alpha: f64, behind: Rgb) -> Rgb {
        let mix = |front: u8, back: u8| (alpha * f64::from(front) + (1.0 - alpha) * f64::from(back)).round().clamp(0.0, 255.0) as u8;
        Rgb(mix(self.0, behind.0), mix(self.1, behind.1), mix(self.2, behind.2))
    }

    /// The colour with its saturation scaled by `amount` (1 keeps it):
    /// CSS's `saturate()` filter, which glass applies to what is behind it.
    pub fn saturate(self, amount: f64) -> Rgb {
        let s = amount;
        let (r, g, b) = (f64::from(self.0), f64::from(self.1), f64::from(self.2));
        let row = |a: f64, b2: f64, c: f64| (a * r + b2 * g + c * b).round().clamp(0.0, 255.0) as u8;
        Rgb(
            row(0.213 + 0.787 * s, 0.715 - 0.715 * s, 0.072 - 0.072 * s),
            row(0.213 - 0.213 * s, 0.715 + 0.285 * s, 0.072 - 0.072 * s),
            row(0.213 - 0.213 * s, 0.715 - 0.715 * s, 0.072 + 0.928 * s),
        )
    }
}

/// WCAG 2.2 AA: body text against its background (1.4.3).
pub const TEXT_CONTRAST: f64 = 4.5;

/// WCAG 2.2 AA: the outline of a control against what is around it (1.4.11).
pub const CONTROL_CONTRAST: f64 = 3.0;

/// A see-through layer: a tint covering part of what is behind it, which
/// is blurred and made more colourful first (CSS `backdrop-filter`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Material {
    pub tint: Rgb,
    /// How much of the layer is tint, from 0 (clear) to 1 (solid).
    pub alpha: f64,
    /// How far the glass smears what is behind it, in pixels.
    pub blur: f32,
    /// How much more colourful what is behind looks through the glass.
    pub saturate: f64,
}

impl Material {
    /// The colour this layer shows in front of `behind`.
    pub fn over(&self, behind: Rgb) -> Rgb {
        self.tint.over(self.alpha, behind.saturate(self.saturate))
    }
}

/// Every colour token, for one palette, plus the shared sizes.
#[derive(Debug, PartialEq)]
pub struct Theme {
    pub name: ThemeName,
    /// The air behind everything.
    pub background: Rgb,
    /// Three soft lights in the air (top left, top right, low down), and
    /// the rings of signal around the first: what the glass catches and
    /// blurs. Each is `glow` strong at its brightest (0 to 1): pale and
    /// strong by day, deep and gentle by night.
    pub glows: [Rgb; 3],
    pub glow: f64,
    /// Content: cards.
    pub card: Material,
    /// Inside a card: text boxes, selects, code. Never blurred (glass on
    /// glass muddies), only tinted.
    pub well: Material,
    /// Floating above content: the top bar, the menus, banners.
    pub bar: Material,
    /// A solid card, for people who ask for less see-through
    /// (`prefers-reduced-transparency`) and for more contrast.
    pub surface: Rgb,
    /// The raised pill on glass: the current tab, the chosen segment, a
    /// switch's knob track, a plain button.
    pub lens: Material,
    /// The light catching the glass edge (the bright rim on top), and how
    /// bright it is, from 0 to 1.
    pub rim: Rgb,
    pub rim_alpha: f64,
    /// How strong the lines between rows are, from 0 to 1 of `text`.
    pub hairline_alpha: f64,
    /// The tint of shadows under glass.
    pub shadow: Rgb,
    pub text: Rgb,
    pub muted: Rgb,
    /// Links, the focus ring, the current menu item.
    pub accent: Rgb,
    /// Primary buttons: a fill from `primary_top` down to `primary`.
    pub primary: Rgb,
    pub primary_top: Rgb,
    /// Text on a primary button.
    pub on_accent: Rgb,
    /// Lines between rows and around cards (decoration only).
    pub border: Rgb,
    /// The outline of things people use: inputs, buttons, the "?" circle.
    /// At least 3:1 against every surface it sits on (WCAG 2.2, 1.4.11),
    /// so a text box can be found without guessing.
    pub control: Rgb,
    /// A switch that is on: its track.
    pub on: Rgb,
    /// The clear amber a warning banner is tinted with (`banner_tint` of it
    /// over the surface: a little more by night, so it stays amber). Not
    /// the warning's text colour: a dark brown tint turns grey.
    pub warning_tint: Rgb,
    pub banner_tint: f64,
    /// How dark the page goes behind a sheet: black at this alpha, more by
    /// night, where the page is dark already.
    pub scrim: f64,
    /// Status colours: text and tint of a badge.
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

/// How dark the edge of a shadow may make the air next to a card or a
/// bar, where a page's own lines sit (0 to 1 of the shadow tint).
pub const SHADOW_SPILL: f64 = 0.07;

/// How strongly a badge's own colour tints its pill.
pub const BADGE_TINT: f64 = 0.14;

/// How solid a sheet over the dimmed page is (the surface at this alpha):
/// thick enough that its words read whatever is under it, black or white,
/// and that the page's own words under it do not read through it: a sheet
/// is not blurred (UX-36), so at .86 they did, sharp (UX-49's picture).
pub const SHEET_ALPHA: f64 = 0.94;

/// Size tokens in logical pixels (CSS `px`).
#[derive(Debug, PartialEq)]
pub struct Sizes {
    /// Corners. Buttons and badges are capsules; the rest are listed here,
    /// each the inner corner plus the padding around it, so nested corners
    /// share a centre (concentric).
    pub radius: Radii,
    pub gap_xs: f32,
    pub gap_sm: f32,
    pub gap_md: f32,
    pub gap_lg: f32,
    /// Inside a card, on a phone and on a wide screen.
    pub padding: Span,
    /// The narrowest a card in a grid may get before the grid wraps.
    pub card_width: f32,
    /// The widest the page's content may get on a large screen.
    pub content_width: f32,
    /// The widest a line of reading text gets, in characters.
    pub measure: f32,
    /// The smallest a thing you press may be (Apple's 44 points).
    pub touch: f32,
    /// The side menu's width.
    pub sidebar: f32,
    pub text: TypeScale,
}

/// The corners, from small to large.
#[derive(Debug, PartialEq)]
pub struct Radii {
    /// The least corner of what sits in a card (a box you type in, a
    /// select, a code block, a tile, a row of a menu): the stylesheet makes
    /// it concentric with its card, the card's corner less its padding,
    /// never under this.
    pub control: f32,
    /// A card.
    pub card: f32,
    /// A floating bar or a sheet opened under it.
    pub bar: f32,
    /// A sheet over a phone's bottom edge, rounder, like the screen's own
    /// corner 8 px out.
    pub sheet: f32,
}

/// A size that grows with the screen: `phone` at a phone's width
/// ([`PHONE_WIDTH`]), `wide` at a laptop's ([`WIDE_WIDTH`]), straight in
/// between, and no further either side.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Span {
    pub phone: f32,
    pub wide: f32,
}

/// The screen width a [`Span`] starts at, in CSS pixels (a phone).
pub const PHONE_WIDTH: f32 = 390.0;
/// The screen width a [`Span`] ends at, in CSS pixels (a laptop).
pub const WIDE_WIDTH: f32 = 1280.0;

impl Span {
    /// CSS `clamp()`, in `rem` so a reader's own text size still counts.
    pub fn clamp(self) -> String {
        if (self.phone - self.wide).abs() < f32::EPSILON {
            return format!("{}rem", rem(self.phone));
        }
        let slope = (self.wide - self.phone) / (WIDE_WIDTH - PHONE_WIDTH);
        let start = self.phone - slope * PHONE_WIDTH;
        let (low, high) = (self.phone.min(self.wide), self.phone.max(self.wide));
        let (sign, slope) = if slope < 0.0 { ('-', -slope) } else { ('+', slope) };
        format!("clamp({}rem, {}rem {sign} {:.3}vw, {}rem)", rem(low), rem(start), slope * 100.0, rem(high))
    }
}

fn rem(px: f32) -> String {
    let value = (px / 16.0 * 10_000.0).round() / 10_000.0;
    format!("{value}")
}

/// One step of the type scale.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TypeStep {
    pub size: Span,
    /// Line height, as a multiple of the size: tighter as text grows.
    pub leading: f32,
    /// Letter spacing, in `em`: big text closer, small text a little apart.
    pub tracking: f32,
    pub weight: u16,
}

/// The type scale, named as Apple names its text styles.
#[derive(Debug, PartialEq)]
pub struct TypeScale {
    /// A page's title (h1).
    pub large_title: TypeStep,
    /// A card's name (its h2, or the link to its job), a chapter in the
    /// guide, a number in a tile.
    pub title: TypeStep,
    /// A heading inside a card, under its name.
    pub headline: TypeStep,
    /// Reading text. A little larger on a phone, so a phone never zooms
    /// into a text box (it does below 16 px).
    pub body: TypeStep,
    /// Muted text, expert terms, notes.
    pub footnote: TypeStep,
    /// Badges and column notes.
    pub caption: TypeStep,
}

pub const SIZES: Sizes = Sizes {
    radius: Radii { control: 10.0, card: 22.0, bar: 26.0, sheet: 30.0 },
    gap_xs: 4.0,
    gap_sm: 8.0,
    gap_md: 16.0,
    gap_lg: 24.0,
    padding: Span { phone: 16.0, wide: 22.0 },
    card_width: 280.0,
    content_width: 1080.0,
    measure: 68.0,
    touch: 44.0,
    sidebar: 248.0,
    text: TypeScale {
        large_title: TypeStep { size: Span { phone: 28.0, wide: 34.0 }, leading: 1.12, tracking: -0.022, weight: 700 },
        title: TypeStep { size: Span { phone: 20.0, wide: 22.0 }, leading: 1.25, tracking: -0.016, weight: 600 },
        headline: TypeStep { size: Span { phone: 17.0, wide: 17.0 }, leading: 1.3, tracking: -0.012, weight: 600 },
        body: TypeStep { size: Span { phone: 16.0, wide: 15.0 }, leading: 1.5, tracking: -0.006, weight: 400 },
        footnote: TypeStep { size: Span { phone: 13.5, wide: 13.0 }, leading: 1.45, tracking: 0.0, weight: 400 },
        caption: TypeStep { size: Span { phone: 12.0, wide: 12.0 }, leading: 1.3, tracking: 0.012, weight: 500 },
    },
};

/// One shadow: how far down it falls, how soft it is, how much it grows
/// or shrinks, and how dark (0 to 1) in the theme's shadow tint.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shadow {
    pub y: f32,
    pub blur: f32,
    pub spread: f32,
    pub alpha: f64,
}

/// How high each layer floats: higher is a softer, deeper shadow.
#[derive(Debug, PartialEq)]
pub struct Elevation {
    pub card: [Shadow; 2],
    pub bar: [Shadow; 2],
    /// Banners and popovers, above everything.
    pub float: [Shadow; 2],
}

pub const ELEVATION: Elevation = Elevation {
    card: [Shadow { y: 1.0, blur: 2.0, spread: 0.0, alpha: 0.05 }, Shadow { y: 8.0, blur: 24.0, spread: -12.0, alpha: 0.18 }],
    bar: [Shadow { y: 2.0, blur: 6.0, spread: 0.0, alpha: 0.06 }, Shadow { y: 12.0, blur: 32.0, spread: -14.0, alpha: 0.22 }],
    float: [Shadow { y: 4.0, blur: 12.0, spread: 0.0, alpha: 0.07 }, Shadow { y: 18.0, blur: 44.0, spread: -16.0, alpha: 0.26 }],
};

impl Shadow {
    /// CSS `box-shadow` for one shadow, tinted by the `--shadow` channels.
    pub fn css(&self) -> String {
        format!("0 {}px {}px {}px rgb(var(--shadow) / {})", self.y, self.blur, self.spread, self.alpha)
    }
}

/// A spring, in Apple's two numbers. It has no fixed length: it arrives
/// when it arrives, and the curve below says how.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Spring {
    /// 1 arrives without passing the target; less than 1 passes it a
    /// little and settles back (a bounce).
    pub damping: f64,
    /// Roughly how long it takes to get there, in seconds.
    pub response: f64,
}

/// Most movement: a panel opening, the page changing. No bounce.
pub const SPRING: Spring = Spring { damping: 1.0, response: 0.3 };

/// Things that carry a little momentum: a switch's knob, the current tab's
/// pill sliding to a new tab. A small bounce.
pub const SPRING_BOUNCE: Spring = Spring { damping: 0.75, response: 0.32 };

/// How close to its target a spring must stay to count as settled.
const SETTLED: f64 = 0.002;

impl Spring {
    /// Where the spring is at `seconds`, from 0 (start) to 1 (target).
    pub fn at(&self, seconds: f64) -> f64 {
        let omega = 2.0 * std::f64::consts::PI / self.response;
        if self.damping >= 1.0 {
            1.0 - (-omega * seconds).exp() * (1.0 + omega * seconds)
        } else {
            let zeta = self.damping;
            let damped = omega * (1.0 - zeta * zeta).sqrt();
            let decay = (-zeta * omega * seconds).exp();
            1.0 - decay * ((damped * seconds).cos() + zeta * omega / damped * (damped * seconds).sin())
        }
    }

    /// How long until it stays within [`SETTLED`] of its target, in whole
    /// milliseconds.
    pub fn settle_ms(&self) -> u32 {
        let mut last_away = 0;
        for ms in 0..3000 {
            if (1.0 - self.at(f64::from(ms) / 1000.0)).abs() >= SETTLED {
                last_away = ms;
            }
        }
        last_away + 1
    }

    /// CSS `linear()`: the spring sampled at `points` even moments from
    /// start to settled. Played over [`Spring::settle_ms`], a CSS
    /// transition moves exactly as the spring would.
    pub fn css_linear(&self, points: usize) -> String {
        let total = f64::from(self.settle_ms()) / 1000.0;
        let last = points.max(2) - 1;
        let values: Vec<String> = (0..=last)
            .map(|i| match i {
                0 => "0".to_string(),
                i if i == last => "1".to_string(),
                i => trim(self.at(total * i as f64 / last as f64)),
            })
            .collect();
        format!("linear({})", values.join(", "))
    }
}

fn trim(value: f64) -> String {
    let text = format!("{value:.4}");
    text.trim_end_matches('0').trim_end_matches('.').to_string()
}

/// How long short movements take, in milliseconds. Springs set their own.
#[derive(Debug, PartialEq)]
pub struct Durations {
    /// A press: the button sinks the moment it is pressed.
    pub press: u32,
    /// A hover or a colour change.
    pub hover: u32,
    /// Something leaving: quicker and quieter than arriving.
    pub exit: u32,
}

pub const DURATIONS: Durations = Durations { press: 110, hover: 160, exit: 150 };

/// The curve for hovers and fades: quick to answer, gentle to finish.
pub const EASE_OUT: &str = "cubic-bezier(0.23, 1, 0.32, 1)";

/// The system's own fonts, so nothing is downloaded: San Francisco on
/// Apple devices, Segoe on Windows, Roboto on Android.
pub const FONT: &str = "-apple-system, BlinkMacSystemFont, system-ui, \"SF Pro Text\", \"Segoe UI Variable Text\", \"Segoe UI\", Roboto, \"Helvetica Neue\", sans-serif";
pub const FONT_ROUNDED: &str = "ui-rounded, \"SF Pro Rounded\", -apple-system, BlinkMacSystemFont, system-ui, sans-serif";
pub const FONT_MONO: &str = "ui-monospace, \"SF Mono\", SFMono-Regular, Menlo, Consolas, \"Liberation Mono\", monospace";

pub static LIGHT: Theme = Theme {
    name: ThemeName::Light,
    background: Rgb(0xee, 0xf1, 0xf6),
    glows: [Rgb(0xc4, 0xe2, 0xff), Rgb(0xe4, 0xdc, 0xff), Rgb(0xc6, 0xf2, 0xe3)],
    glow: 0.9,
    card: Material { tint: Rgb(0xff, 0xff, 0xff), alpha: 0.62, blur: 0.0, saturate: 1.0 },
    well: Material { tint: Rgb(0xff, 0xff, 0xff), alpha: 0.7, blur: 0.0, saturate: 1.0 },
    bar: Material { tint: Rgb(0xf8, 0xf9, 0xfc), alpha: 0.58, blur: 28.0, saturate: 1.8 },
    surface: Rgb(0xff, 0xff, 0xff),
    lens: Material { tint: Rgb(0xff, 0xff, 0xff), alpha: 0.92, blur: 0.0, saturate: 1.0 },
    rim: Rgb(0xff, 0xff, 0xff),
    rim_alpha: 0.75,
    hairline_alpha: 0.1,
    shadow: Rgb(0x1a, 0x24, 0x3a),
    text: Rgb(0x0e, 0x11, 0x16),
    muted: Rgb(0x4b, 0x52, 0x60),
    accent: Rgb(0x0a, 0x54, 0xbc),
    primary: Rgb(0x0a, 0x58, 0xc2),
    primary_top: Rgb(0x1b, 0x6f, 0xe0),
    on_accent: Rgb(0xff, 0xff, 0xff),
    border: Rgb(0xd5, 0xd9, 0xe2),
    control: Rgb(0x6c, 0x73, 0x80),
    on: Rgb(0x15, 0x80, 0x3d),
    warning_tint: Rgb(245, 158, 11),
    banner_tint: 0.14,
    scrim: 0.32,
    ok: Rgb(0x0d, 0x6a, 0x33),
    warning: Rgb(0x8a, 0x43, 0x00),
    problem: Rgb(0xa8, 0x20, 0x1a),
    received: Rgb(0x0a, 0x58, 0xc2),
    sent: Rgb(0xb8, 0x3c, 0x0a),
    size: SIZES,
};

pub static DARK: Theme = Theme {
    name: ThemeName::Dark,
    background: Rgb(0x06, 0x08, 0x0d),
    glows: [Rgb(0x1d, 0x4f, 0x9c), Rgb(0x4b, 0x2a, 0x99), Rgb(0x0f, 0x5f, 0x57)],
    glow: 0.5,
    card: Material { tint: Rgb(0x1b, 0x1e, 0x27), alpha: 0.58, blur: 0.0, saturate: 1.0 },
    well: Material { tint: Rgb(0xff, 0xff, 0xff), alpha: 0.06, blur: 0.0, saturate: 1.0 },
    bar: Material { tint: Rgb(0x15, 0x17, 0x1e), alpha: 0.7, blur: 28.0, saturate: 1.8 },
    surface: Rgb(0x17, 0x19, 0x20),
    lens: Material { tint: Rgb(0xff, 0xff, 0xff), alpha: 0.11, blur: 0.0, saturate: 1.0 },
    rim: Rgb(0xff, 0xff, 0xff),
    rim_alpha: 0.2,
    hairline_alpha: 0.12,
    shadow: Rgb(0x00, 0x00, 0x00),
    text: Rgb(0xf2, 0xf4, 0xf8),
    muted: Rgb(0xb0, 0xb7, 0xc5),
    accent: Rgb(0x78, 0xb6, 0xff),
    primary: Rgb(0x1a, 0x62, 0xcf),
    primary_top: Rgb(0x24, 0x70, 0xe6),
    on_accent: Rgb(0xff, 0xff, 0xff),
    border: Rgb(0x33, 0x37, 0x42),
    control: Rgb(0x7d, 0x84, 0x94),
    on: Rgb(0x30, 0xc1, 0x5c),
    warning_tint: Rgb(251, 191, 36),
    banner_tint: 0.16,
    scrim: 0.5,
    ok: Rgb(0x4a, 0xde, 0x80),
    warning: Rgb(0xfb, 0xbf, 0x24),
    problem: Rgb(0xff, 0xa8, 0xa0),
    received: Rgb(0x78, 0xb6, 0xff),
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

impl Theme {
    /// The air at its plainest and at each glow's brightest: every colour
    /// a glass layer may have behind it.
    pub fn air(&self) -> Vec<Rgb> {
        let mut air = vec![self.background];
        air.extend(self.glows.iter().map(|glow| glow.over(self.glow, self.background)));
        air
    }

    /// Every colour text may sit on: the bare air (a page's title), the air
    /// at a shadow's edge, a card over the air, a well in that card, a bar
    /// over the air, a lens on a card or a bar, and the solid surface.
    pub fn grounds(&self) -> Vec<Rgb> {
        let air = self.air();
        let cards: Vec<Rgb> = air.iter().map(|a| self.card.over(*a)).collect();
        let wells: Vec<Rgb> = cards.iter().map(|c| self.well.over(*c)).collect();
        let bars: Vec<Rgb> = air.iter().map(|a| self.bar.over(*a)).collect();
        let lenses: Vec<Rgb> = cards.iter().chain(&bars).map(|g| self.lens.over(*g)).collect();
        let shaded: Vec<Rgb> = air.iter().map(|a| self.shadow.over(SHADOW_SPILL, *a)).collect();
        let mut all = air;
        all.extend(shaded);
        all.extend(cards);
        all.extend(wells);
        all.extend(bars);
        all.extend(lenses);
        all.push(self.surface);
        all
    }

    /// One palette's colours as CSS custom properties. Each colour once as
    /// `#rrggbb` (`--text`), and the ones drawn at many strengths also as
    /// channels (`--text-rgb: 14 17 22`), for `rgb(var(--text-rgb) / 12%)`.
    pub fn css(&self) -> String {
        let mut css = String::new();
        for (name, colour) in [
            ("background", self.background),
            ("surface", self.surface),
            ("text", self.text),
            ("muted", self.muted),
            ("accent", self.accent),
            ("primary", self.primary),
            ("primary-top", self.primary_top),
            ("on-accent", self.on_accent),
            ("border", self.border),
            ("control", self.control),
            ("on", self.on),
            ("ok", self.ok),
            ("warning", self.warning),
            ("problem", self.problem),
            ("received", self.received),
            ("sent", self.sent),
        ] {
            css.push_str(&format!("--{name}:{};", colour.hex()));
        }
        for (name, colour) in [
            ("surface", self.surface),
            ("text", self.text),
            ("muted", self.muted),
            ("accent", self.accent),
            ("ok", self.ok),
            ("warning", self.warning),
            ("problem", self.problem),
            ("rim", self.rim),
            ("shadow", self.shadow),
            ("glow-1", self.glows[0]),
            ("glow-2", self.glows[1]),
            ("glow-3", self.glows[2]),
            ("warning-tint", self.warning_tint),
        ] {
            let name = if name == "shadow" { "shadow".to_string() } else { format!("{name}-rgb") };
            css.push_str(&format!("--{name}:{};", colour.channels()));
        }
        for (name, m) in [("card", self.card), ("well", self.well), ("bar", self.bar), ("lens", self.lens)] {
            css.push_str(&format!(
                "--{name}-tint:rgb({} / {});--{name}-blur:{}px;--{name}-saturate:{}%;",
                m.tint.channels(),
                m.alpha,
                m.blur,
                (m.saturate * 100.0).round()
            ));
        }
        css.push_str(&format!(
            "--glow:{};--banner-tint:{};--scrim:{};--badge-tint:{}%;--rim-alpha:{};--hairline-alpha:{};",
            self.glow,
            self.banner_tint,
            self.scrim,
            (BADGE_TINT * 100.0).round(),
            self.rim_alpha,
            self.hairline_alpha
        ));
        css
    }

    /// Every colour a control sits on: a card, a well, a bar, the surface.
    pub fn control_grounds(&self) -> Vec<Rgb> {
        let air = self.air();
        let mut all: Vec<Rgb> = air.iter().map(|a| self.card.over(*a)).collect();
        all.extend(all.clone().iter().map(|c| self.well.over(*c)));
        all.extend(air.iter().map(|a| self.bar.over(*a)));
        all.push(self.surface);
        all
    }
}

impl Sizes {
    /// Sizes, type, shadows and motion as CSS custom properties: the same in
    /// both palettes.
    pub fn css(&self) -> String {
        let mut css = format!(
            "--radius:{}px;--radius-control:{}px;--radius-card:{}px;--radius-bar:{}px;--radius-sheet:{}px;\
    --gap-xs:{}px;--gap-sm:{}px;--gap-md:{}px;--gap-lg:{}px;--padding:{};--card:{}px;--content:{}px;--measure:{}ch;--touch:{}px;--sidebar:{}px;\
    --font:{};--font-rounded:{};--font-mono:{};",
            self.radius.card,
            self.radius.control,
            self.radius.card,
            self.radius.bar,
            self.radius.sheet,
            self.gap_xs,
            self.gap_sm,
            self.gap_md,
            self.gap_lg,
            self.padding.clamp(),
            self.card_width,
            self.content_width,
            self.measure,
            self.touch,
            self.sidebar,
            FONT,
            FONT_ROUNDED,
            FONT_MONO,
        );
        css.push_str(&format!("--sheet-alpha:{};", SHEET_ALPHA));
        let text = &self.text;
        for (name, step) in [
            ("title", text.large_title),
            ("heading-lg", text.title),
            ("heading", text.headline),
            ("body", text.body),
            ("small", text.footnote),
            ("caption", text.caption),
        ] {
            css.push_str(&format!(
                "--{name}:{};--{name}-leading:{};--{name}-tracking:{}em;--{name}-weight:{};",
                step.size.clamp(),
                step.leading,
                step.tracking,
                step.weight
            ));
        }
        let shadows = |list: &[Shadow; 2]| list.iter().map(Shadow::css).collect::<Vec<_>>().join(",");
        let e = &ELEVATION;
        css.push_str(&format!("--shadow-card:{};--shadow-bar:{};--shadow-float:{};", shadows(&e.card), shadows(&e.bar), shadows(&e.float)));
        let d = &DURATIONS;
        css.push_str(&format!(
            "--spring:{};--spring-ms:{}ms;--spring-bounce:{};--spring-bounce-ms:{}ms;--ease-out:{};--press-ms:{}ms;--hover-ms:{}ms;--exit-ms:{}ms;",
            SPRING.css_linear(SPRING_POINTS),
            SPRING.settle_ms(),
            SPRING_BOUNCE.css_linear(SPRING_POINTS),
            SPRING_BOUNCE.settle_ms(),
            EASE_OUT,
            d.press,
            d.hover,
            d.exit
        ));
        css
    }

    /// The pixel value of a view-tree gap.
    pub fn gap(&self, gap: crate::node::Gap) -> f32 {
        match gap {
            crate::node::Gap::Sm => self.gap_sm,
            crate::node::Gap::Md => self.gap_md,
        }
    }
}

/// How many points a spring's CSS curve has: enough that the eye cannot
/// see the corners, few enough to stay small.
pub const SPRING_POINTS: usize = 28;

#[cfg(test)]
mod tests {
    use super::*;

    fn worst(colour: Rgb, grounds: &[Rgb]) -> (f64, Rgb) {
        grounds.iter().map(|g| (colour.contrast(*g), *g)).fold((f64::MAX, Rgb(0, 0, 0)), |a, b| if b.0 < a.0 { b } else { a })
    }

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
    fn mixing_and_saturating_behave_like_the_browser() {
        assert_eq!(Rgb(255, 255, 255).over(0.5, Rgb(0, 0, 0)), Rgb(128, 128, 128));
        assert_eq!(Rgb(10, 20, 30).over(1.0, Rgb(200, 200, 200)), Rgb(10, 20, 30));
        assert_eq!(Rgb(90, 140, 200).saturate(1.0), Rgb(90, 140, 200), "1 keeps the colour");
        assert_eq!(Rgb(128, 128, 128).saturate(1.8), Rgb(128, 128, 128), "grey has no colour to add");
    }

    /// Every text colour reads at least 4.5:1 on every ground it can sit
    /// on: the bare air, glass over the air's darkest and brightest parts,
    /// a well in a card, a floating bar, and the solid surface.
    #[test]
    fn every_text_colour_reads_on_every_layer_of_glass() {
        for theme in [&LIGHT, &DARK] {
            let grounds = theme.grounds();
            for (name, colour) in [
                ("text", theme.text),
                ("muted", theme.muted),
                ("accent", theme.accent),
                ("ok", theme.ok),
                ("warning", theme.warning),
                ("problem", theme.problem),
            ] {
                let (ratio, ground) = worst(colour, &grounds);
                assert!(ratio >= TEXT_CONTRAST, "{} {name} on {}: {ratio:.2}", theme.name.label(), ground.hex());
            }
            for fill in [theme.primary, theme.primary_top] {
                let ratio = theme.on_accent.contrast(fill);
                assert!(ratio >= TEXT_CONTRAST, "{} button text on {}: {ratio:.2}", theme.name.label(), fill.hex());
            }
        }
    }

    /// A badge is its colour's text on a pill tinted by that same colour.
    #[test]
    fn badge_text_reads_on_its_own_tinted_pill() {
        for theme in [&LIGHT, &DARK] {
            let air = theme.air();
            let cards: Vec<Rgb> = air.iter().map(|a| theme.card.over(*a)).chain(air.iter().map(|a| theme.bar.over(*a))).collect();
            for (name, colour) in
                [("ok", theme.ok), ("warning", theme.warning), ("problem", theme.problem), ("accent", theme.accent), ("muted", theme.muted)]
            {
                let pills: Vec<Rgb> = cards.iter().map(|c| colour.over(BADGE_TINT, *c)).collect();
                let (ratio, pill) = worst(colour, &pills);
                assert!(ratio >= TEXT_CONTRAST, "{} {name} badge on {}: {ratio:.2}", theme.name.label(), pill.hex());
            }
        }
    }

    /// UX-8: one type scale: six steps, four weights, and letters drawn a
    /// little closer as the size grows.
    #[test]
    fn one_type_scale_with_four_weights_and_tracking_falling_as_size_grows() {
        let t = &LIGHT.size.text;
        let steps = [t.large_title, t.title, t.headline, t.body, t.footnote, t.caption];
        for step in steps {
            assert!([400, 500, 600, 700].contains(&step.weight), "weight {}", step.weight);
        }
        for pair in steps.windows(2) {
            assert!(pair[0].size.wide > pair[1].size.wide && pair[0].tracking < pair[1].tracking, "{pair:?}");
        }
        assert!((t.large_title.tracking + 0.022).abs() < 1e-6 && (t.caption.tracking - 0.012).abs() < 1e-6);
    }

    /// UX-14: a sheet dims the page more by night, is rounder than a bar,
    /// and is thick enough that every word on it reads whatever is under
    /// it, black or white.
    #[test]
    fn a_sheet_dims_the_page_and_its_words_read_over_anything() {
        assert!(LIGHT.scrim > 0.2 && DARK.scrim > LIGHT.scrim && DARK.scrim < 0.7);
        assert!(LIGHT.size.radius.sheet > LIGHT.size.radius.bar);
        for theme in [&LIGHT, &DARK] {
            let fills: Vec<Rgb> = [Rgb(0, 0, 0), Rgb(255, 255, 255)].iter().map(|under| theme.surface.over(SHEET_ALPHA, *under)).collect();
            for (name, colour) in [("text", theme.text), ("muted", theme.muted), ("accent", theme.accent)] {
                let (ratio, fill) = worst(colour, &fills);
                assert!(ratio >= TEXT_CONTRAST, "{} {name} on a sheet over {}: {ratio:.2}", theme.name.label(), fill.hex());
            }
        }
    }

    /// UX-17: a warning banner keeps its hue (an amber, not a grey), and
    /// every text colour reads on it.
    #[test]
    fn a_warning_banner_is_amber_and_its_words_read() {
        for theme in [&LIGHT, &DARK] {
            let fill = theme.warning_tint.over(theme.banner_tint, theme.surface);
            let Rgb(red, _, blue) = fill;
            assert!(i32::from(red) - i32::from(blue) >= 25, "{} banner {} keeps its hue", theme.name.label(), fill.hex());
            for (name, colour) in [("text", theme.text), ("muted", theme.muted), ("accent", theme.accent)] {
                let ratio = colour.contrast(fill);
                assert!(ratio >= TEXT_CONTRAST, "{} {name} on the banner {}: {ratio:.2}", theme.name.label(), fill.hex());
            }
            // UI-23: what a banner asks a decision with reads too: "Undo now"
            // (the problem colour on a button's lens over the banner) and a
            // problem badge ("no firewall of wick's") on its pill there.
            let grounds = [fill, theme.lens.over(fill), theme.problem.over(BADGE_TINT, fill)];
            let (ratio, ground) = worst(theme.problem, &grounds);
            assert!(ratio >= TEXT_CONTRAST, "{} problem words in the banner on {}: {ratio:.2}", theme.name.label(), ground.hex());
        }
    }

    #[test]
    fn every_control_outline_stands_out_from_what_it_sits_on() {
        for theme in [&LIGHT, &DARK] {
            let (ratio, ground) = worst(theme.control, &theme.control_grounds());
            assert!(ratio >= CONTROL_CONTRAST, "{} control on {}: {ratio:.2}", theme.name.label(), ground.hex());
            let (ratio, ground) = worst(theme.on, &theme.control_grounds());
            assert!(ratio >= CONTROL_CONTRAST, "{} switch track on {}: {ratio:.2}", theme.name.label(), ground.hex());
            let (ratio, ground) = worst(theme.accent, &theme.control_grounds());
            assert!(ratio >= CONTROL_CONTRAST, "{} focus ring on {}: {ratio:.2}", theme.name.label(), ground.hex());
        }
    }

    #[test]
    fn both_graph_lines_stand_out_from_the_card() {
        for theme in [&LIGHT, &DARK] {
            let air = theme.air();
            let cards: Vec<Rgb> = air.iter().map(|a| theme.card.over(*a)).chain([theme.surface]).collect();
            for (name, line) in [("received", theme.received), ("sent", theme.sent)] {
                let (ratio, ground) = worst(line, &cards);
                assert!(ratio >= CONTROL_CONTRAST, "{} {name} line on {}: {ratio:.2}", theme.name.label(), ground.hex());
            }
            assert_ne!(theme.received, theme.sent);
        }
    }

    /// UX-6: glass is the layer that floats over content (the bars, the
    /// sheets, the menu rail); content is not glass, and glass never sits
    /// on glass. The bar is thin enough by day to show what it floats over.
    #[test]
    fn only_what_floats_is_glass() {
        for theme in [&LIGHT, &DARK] {
            assert!(theme.bar.blur > 0.0, "{} bars blur", theme.name.label());
            assert_eq!(theme.card.blur, 0.0, "{} cards are content, not glass", theme.name.label());
            assert_eq!(theme.well.blur, 0.0, "glass on glass muddies");
        }
        assert!(LIGHT.bar.alpha <= 0.6, "the day bar shows what is behind it: {}", LIGHT.bar.alpha);
    }

    #[test]
    fn a_still_spring_arrives_without_passing_and_a_bouncy_one_passes_a_little() {
        let peak = |s: Spring| (0..1000).map(|ms| s.at(f64::from(ms) / 1000.0)).fold(0.0, f64::max);
        assert!(peak(SPRING) <= 1.0 + 1e-9, "no bounce");
        let over = peak(SPRING_BOUNCE) - 1.0;
        assert!(over > 0.005 && over < 0.06, "a small bounce: {over:.3}");
        assert!(SPRING.at(0.0).abs() < 1e-9);
        for spring in [SPRING, SPRING_BOUNCE] {
            let settle = spring.settle_ms();
            assert!((250..=700).contains(&settle), "settles in a blink: {settle} ms");
        }
    }

    #[test]
    fn a_spring_becomes_a_css_curve_from_0_to_1() {
        let curve = SPRING.css_linear(24);
        assert!(curve.starts_with("linear(0, ") && curve.ends_with(", 1)"), "{curve}");
        assert_eq!(curve.matches(',').count(), 23);
        let bounce = SPRING_BOUNCE.css_linear(32);
        assert!(
            bounce.split([',', '(', ')']).filter_map(|v| v.trim().parse::<f64>().ok()).any(|v| v > 1.0),
            "the bounce passes 1: {bounce}"
        );
    }

    #[test]
    fn text_sizes_grow_from_a_phone_to_a_laptop_in_rem() {
        assert_eq!(Span { phone: 16.0, wide: 16.0 }.clamp(), "1rem");
        let title = SIZES.text.large_title.size.clamp();
        assert!(title.starts_with("clamp(1.75rem, ") && title.ends_with(", 2.125rem)"), "{title}");
        let body = SIZES.text.body.size.clamp();
        assert!(body.starts_with("clamp(0.9375rem, ") && body.ends_with(", 1rem)"), "a phone reads larger: {body}");
        const { assert!(SIZES.text.body.size.phone >= 16.0, "a phone zooms into text boxes under 16 px") };
    }

    #[test]
    fn nested_corners_share_a_centre_and_things_to_press_are_big_enough() {
        const { assert!(SIZES.radius.card > SIZES.radius.control && SIZES.radius.bar > SIZES.radius.card) };
        const { assert!(SIZES.touch >= 44.0) };
    }

    #[test]
    fn colours_are_css_ready() {
        assert_eq!(Rgb(0x25, 0x63, 0xeb).hex(), "#2563eb");
        assert_eq!(Rgb(1, 2, 3).channels(), "1 2 3");
        assert_eq!(ELEVATION.card[0].css(), "0 1px 2px 0px rgb(var(--shadow) / 0.05)");
    }
}
