//! The Dashboard's icon set: one hand-drawn line icon per thing it shows,
//! each on a 24 x 24 grid, drawn with round caps and joins in the text's
//! own colour (`currentColor`), so a theme or a card's state colours it.
//! Inline SVG, so the page fetches nothing more and the content security
//! policy holds. Every icon is decoration: the words beside it say the
//! same (`aria-hidden`).

/// One icon: what it shows is its name; its drawing is [`Icon::paths`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Icon {
    /// A globe: the internet, the way in.
    Globe,
    /// Two arrows, down and up: speed now.
    Arrows,
    /// A heartbeat line: how long an answer takes (ping).
    Pulse,
    /// Four rising bars: the uplink's signal.
    Bars,
    /// Three arcs over a dot: the Wi-Fi the router gives out.
    Wifi,
    /// A plug on a cable: the wired ports.
    Plug,
    /// A phone beside a laptop: devices online.
    Devices,
    /// A shield: ad block.
    Shield,
    /// A circle crossed out: what was turned away.
    Blocked,
    /// A ranked list: the names blocked most.
    Ranked,
    /// A heart with a tick: the health checks.
    Heart,
    /// A bell: what waits for the owner.
    Bell,
    /// A gauge with its needle: the load.
    Gauge,
    /// A thermometer: the temperature.
    Thermometer,
    /// An eye: observe or apply mode.
    Eye,
    /// A chevron pointing right: open the controls.
    Chevron,
    /// Four squares: the Dashboard view.
    Grid,
    /// Three sliders: the Control view.
    Sliders,
    /// An open book: the Learn view.
    Book,
    /// A house: the Home view.
    House,
    /// Angle brackets: the Developer view.
    Code,
}

impl Icon {
    /// The icon's strokes, in the 24 x 24 grid.
    pub fn paths(self) -> &'static str {
        match self {
			Icon::Globe => "<circle cx=\"12\" cy=\"12\" r=\"9\"/><path d=\"M3 12h18M12 3c2.6 2.8 3.8 5.8 3.8 9s-1.2 6.2-3.8 9c-2.6-2.8-3.8-5.8-3.8-9S9.4 5.8 12 3z\"/>",
			Icon::Arrows => "<path d=\"M8 4v15M4.5 15.5 8 19l3.5-3.5M16 20V5M12.5 8.5 16 5l3.5 3.5\"/>",
			Icon::Pulse => "<path d=\"M3 12h4l2.5-6 4 12 2.5-6H21\"/>",
			Icon::Bars => "<path d=\"M5 19v-3M10 19v-7M15 19V8M20 19V4\"/>",
			Icon::Wifi => "<path d=\"M3 9.5a13 13 0 0 1 18 0M6.2 13a8.4 8.4 0 0 1 11.6 0M9.4 16.4a3.8 3.8 0 0 1 5.2 0\"/><circle cx=\"12\" cy=\"19.5\" r=\".6\"/>",
			Icon::Plug => "<path d=\"M9 3v4M15 3v4M7 7h10v4a5 5 0 0 1-10 0zM12 16v5\"/>",
			Icon::Devices => "<rect x=\"3\" y=\"5\" width=\"13\" height=\"9\" rx=\"1.5\"/><path d=\"M2 17h15\"/><rect x=\"17.5\" y=\"8\" width=\"4.5\" height=\"11\" rx=\"1.2\"/>",
			Icon::Shield => "<path d=\"M12 3 4.5 6v5.5c0 4.4 3.1 8 7.5 9.5 4.4-1.5 7.5-5.1 7.5-9.5V6z\"/><path d=\"m8.8 12 2.2 2.2 4.2-4.4\"/>",
			Icon::Blocked => "<circle cx=\"12\" cy=\"12\" r=\"8.5\"/><path d=\"M6 18 18 6\"/>",
			Icon::Ranked => "<path d=\"M9 6h11M9 12h8M9 18h5M4 5v2M3.5 11h1.5l-1.5 2h1.5M3.5 17.2h1.5v1.6h-1.5\"/>",
			Icon::Heart => "<path d=\"M12 20s-7.5-4.6-7.5-10A4.3 4.3 0 0 1 12 7.4 4.3 4.3 0 0 1 19.5 10c0 5.4-7.5 10-7.5 10z\"/><path d=\"M8 12.5h2.2l1.2-2 1.6 4 1.2-2H16\"/>",
			Icon::Bell => "<path d=\"M6 16.5V11a6 6 0 0 1 12 0v5.5l1.5 1.5h-15zM10 20.5a2.2 2.2 0 0 0 4 0\"/>",
			Icon::Gauge => "<path d=\"M4 17a8 8 0 1 1 16 0\"/><path d=\"m12 17 3.5-5\"/><circle cx=\"12\" cy=\"17\" r=\"1\"/>",
			Icon::Thermometer => "<path d=\"M10 14.5V5a2 2 0 0 1 4 0v9.5a4 4 0 1 1-4 0z\"/><path d=\"M12 9v7.5\"/>",
			Icon::Eye => "<path d=\"M2.5 12S6 5.5 12 5.5 21.5 12 21.5 12 18 18.5 12 18.5 2.5 12 2.5 12z\"/><circle cx=\"12\" cy=\"12\" r=\"3\"/>",
			Icon::Chevron => "<path d=\"m9.5 6 6 6-6 6\"/>",
			Icon::Grid => "<rect x=\"4\" y=\"4\" width=\"6.5\" height=\"6.5\" rx=\"1.8\"/><rect x=\"13.5\" y=\"4\" width=\"6.5\" height=\"6.5\" rx=\"1.8\"/><rect x=\"4\" y=\"13.5\" width=\"6.5\" height=\"6.5\" rx=\"1.8\"/><rect x=\"13.5\" y=\"13.5\" width=\"6.5\" height=\"6.5\" rx=\"1.8\"/>",
			Icon::Sliders => "<path d=\"M4 7h9M17 7h3M4 17h3M11 17h9M4 12h13\"/><circle cx=\"15\" cy=\"7\" r=\"2\"/><circle cx=\"9\" cy=\"17\" r=\"2\"/><circle cx=\"19\" cy=\"12\" r=\"2\"/>",
			Icon::Book => "<path d=\"M12 6.5C10 5 7 4.5 3.5 5v13c3.5-.5 6.5 0 8.5 1.5 2-1.5 5-2 8.5-1.5V5C17 4.5 14 5 12 6.5zM12 6.5v13\"/>",
			Icon::House => "<path d=\"M3.5 11 12 4l8.5 7M6 9.5V20h12V9.5M10 20v-5h4v5\"/>",
			Icon::Code => "<path d=\"m8.5 7-5 5 5 5M15.5 7l5 5-5 5M13.5 5l-3 14\"/>",
		}
    }

    /// The whole `<svg>`, sized by the stylesheet (24 px unless a rule says
    /// otherwise), hidden from screen readers.
    pub fn svg(self) -> String {
        format!(
			"<svg class=\"icon\" viewBox=\"0 0 24 24\" width=\"24\" height=\"24\" fill=\"none\" stroke=\"currentColor\" stroke-width=\"1.8\" stroke-linecap=\"round\" stroke-linejoin=\"round\" aria-hidden=\"true\" focusable=\"false\">{}</svg>",
			self.paths()
		)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ALL: [Icon; 21] = [
        Icon::Globe,
        Icon::Arrows,
        Icon::Pulse,
        Icon::Bars,
        Icon::Wifi,
        Icon::Plug,
        Icon::Devices,
        Icon::Shield,
        Icon::Blocked,
        Icon::Ranked,
        Icon::Heart,
        Icon::Bell,
        Icon::Gauge,
        Icon::Thermometer,
        Icon::Eye,
        Icon::Chevron,
        Icon::Grid,
        Icon::Sliders,
        Icon::Book,
        Icon::House,
        Icon::Code,
    ];

    #[test]
    fn every_icon_is_a_quiet_line_drawing_in_the_text_colour() {
        for icon in ALL {
            let svg = icon.svg();
            assert!(svg.contains("aria-hidden=\"true\"") && svg.contains("stroke=\"currentColor\""), "{icon:?}");
            assert!(!icon.paths().contains("fill=") && !icon.paths().contains("style"), "{icon:?}: strokes only, no inline style");
        }
    }
}
