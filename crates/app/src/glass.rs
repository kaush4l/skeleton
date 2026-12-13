//! Glass: the work canvas's surface. It shows the frosted piece of the
//! background lying under it, then a tint and a rim. Only the work canvas
//! is glass. What sits on it is a tint (`color-card`), never glass again:
//! our frost shows the background, never the canvas, so glass on glass
//! would read as a hole through the canvas.

use skeleton_core::{Look, id};
use gpui::{BorderStyle, Bounds, Corners, Hsla, Pixels, Window, fill, px, quad};

use crate::background::Background;

/// What glass paints, read from the look before painting, so painting
/// keeps nothing of its own.
#[derive(Clone)]
pub struct Glass {
    /// The picture behind, whose frosted copy is the base; `None` when the
    /// look has no picture.
    pub background: Option<Background>,
    /// The base when there is no picture: the body colour.
    pub body: Hsla,
    /// `color-glass`: its alpha is how clear the glass looks.
    pub tint: Hsla,
    /// `color-glass-edge`: the rim, where light catches the glass.
    pub edge: Hsla,
    pub radius: Pixels,
}

impl Glass {
    /// Paint the glass into `bounds`: the base, then the tint with its rim.
    /// The frosted copy is cover-fitted to the whole window, as the picture
    /// behind is, so the piece under the glass lies exactly over it.
    pub fn paint(&self, bounds: Bounds<Pixels>, window: &mut Window) {
        let corners = Corners::all(self.radius);
        match &self.background {
            Some(background) => {
                let fitted = background.bounds(window.viewport_size());
                if let Err(problem) = window.paint_image(bounds, fitted, corners, background.frosted.clone(), 0, false) {
                    crate::report(&format!("picture {}: glass not drawn: {problem}", background.picture));
                }
            }
            None => window.paint_quad(fill(bounds, self.body).corner_radii(corners)),
        }
        window.paint_quad(quad(bounds, corners, self.tint, px(1.), self.edge, BorderStyle::Solid));
    }
}

/// A card's corners. A card sits in the work canvas's content,
/// `space-inset-lg` in from the canvas's `radius-lg` corners (view.rs), so
/// its own are concentric with them.
pub fn card_radius(look: &Look) -> f32 {
    inner_radius(look.size(id::RADIUS_LG), look.size(id::SPACE_INSET_LG), look.size(id::RADIUS_SM))
}

/// The corners of a surface inside another: concentric with the outer
/// ones (the outer radius less the space between them), and never sharper
/// than `smallest`.
pub fn inner_radius(outer: f32, inset: f32, smallest: f32) -> f32 {
    (outer - inset).max(smallest)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_inner_corner_follows_the_outer_one() {
        assert_eq!(inner_radius(18.0, 4.0, 6.0), 14.0);
        // Deep inside, the curve would be nearly square: the smallest holds.
        assert_eq!(inner_radius(18.0, 16.0, 6.0), 6.0);
    }
}
