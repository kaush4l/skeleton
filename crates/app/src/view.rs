//! The window's view: the main page. Back to front:
//! - the **background**: the body colour, and the theme's picture over it
//!   (later a camera feed, a moving wallpaper, a wider view);
//! - the **work canvas**: one glass card, `space-margin` in from the
//!   window's edges, so the background shows all round it. It is the one
//!   surface we design, and the only glass;
//! - inside it, the page, in the frame's five regions: a header row (room
//!   for the window's buttons), then the start, content and end columns
//!   side by side, then a footer row. Each component sits in the region it
//!   names, in order; a region with none takes no room. Each column scrolls
//!   on its own. A component sits on the glass as a tint, never glass again.
//!   How tall the rows are, how wide the columns, how far the person may
//!   drag them and which float over the content: `ui/layout.md` (`LAYOUT`), or
//!   the shown theme's own `layout.md` (`frame`).
//!
//! Two things make the page. The **skeleton** (a file in `ui/pages/`; `home`
//! unless the app was started on another) is built into the app, with the
//! records kept for it put in, and shows at once. After it, in each region, come the
//! components of `state/page.md`: the tool `place_component` writes it, and
//! the app reads it at every start (state.rs).

use std::rc::Rc;

use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, App, AppContext as _, Axis, Bounds, BoxShadow, Context, Corners, Div, DragMoveEvent, Global, InteractiveElement,
    IntoElement, ParentElement, Pixels, Render, Stateful, StatefulInteractiveElement, Styled, Window, div, point, px,
};
use gpui_component::resizable::{HandleEdge, resize_handle};
use gpui_component::{h_flex, v_flex};
use skeleton_core::ui::{Fit, Layout, Skeleton, Source, ThemeParts};
use skeleton_core::{Look, Page, Region, id};

use crate::background::CurrentBackground;
use crate::bridge::{self, hsla};
use crate::components::{self, Kept};
use crate::elements;
use crate::glass::Glass;

/// How tall the start, content and end columns are in a window `viewport`
/// tall, while the rows keep their least height (one that wraps takes more): the canvas (the window less a margin above and below), less the
/// header, the footer when the skeleton or the page has one, and the columns' bottom inset.
/// Never below zero.
pub fn column_height(viewport: Pixels, look: &Look, skeleton: &Skeleton, page: &Page) -> Pixels {
    let margin = px(look.size(id::SPACE_MARGIN));
    let inset = px(look.size(id::SPACE_INSET_LG));
    let layout = ThemeParts::layout(&look.current().name);
    let footer = if skeleton.in_region(Region::Footer).next().is_some() || page.in_region(Region::Footer).next().is_some() {
        px(layout.footer.size)
    } else {
        px(0.)
    };
    (viewport - margin * 2. - px(layout.header.size) - footer - inset).max(px(0.))
}

/// The frame the shown theme lays pages in: its own `layout.md`, or
/// `ui/layout.md`.
pub fn frame(cx: &App) -> &'static Layout {
    ThemeParts::layout(&cx.global::<bridge::CurrentLook>().0.current().name)
}

/// One column of the page, named `name`: its components, each in a row of
/// its own as wide as it makes itself, scrolling on its own.
/// While the check lays the page out, it records the column's box as a
/// holder: what is drawn in it must stay inside it.
fn column(name: &'static str, gap: Pixels, drawn: Vec<AnyElement>, cx: &App) -> Stateful<Div> {
    v_flex()
        .id(name)
        .relative()
        .min_h_0()
        .overflow_y_scroll()
        .gap(gap)
        .children(drawn.into_iter().map(|drawn| h_flex().w_full().min_w_0().child(drawn)))
        .children(holder(cx))
}

/// While `skeleton --check` runs (`Probe`), a layer recording its parent's box
/// as one that holds elements; nothing otherwise.
fn holder(cx: &App) -> Option<impl IntoElement> {
    cx.has_global::<Probe>()
        .then(|| gpui::canvas(|bounds, _, cx| cx.global_mut::<Probe>().holders.push(bounds), |_, _, _, _| {}).absolute().inset_0())
}

/// A row of the page, at least `height` tall: its components side by side,
/// at its end, wrapping onto more lines when the window is too narrow for
/// them; it grows to hold them, and the columns take what is left. The
/// header's start holds the window's buttons.
fn row(height: f32, inset: Pixels, gap: Pixels, drawn: Vec<AnyElement>, cx: &App) -> Div {
    h_flex().relative().flex_none().flex_wrap().min_h(px(height)).px(inset).gap(gap).justify_end().children(drawn).children(holder(cx))
}

/// What a column floating over the content sits on: a surface of its own,
/// raised, so the content under it stays apart.
struct Floating {
    fill: gpui::Hsla,
    radius: Pixels,
    shadow: BoxShadow,
}

/// A column's edge being dragged: which column. Also what shows under the
/// pointer while it is: nothing, the column itself moves.
#[derive(Clone, Copy)]
struct Dragging(Region);

impl Render for Dragging {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
    }
}

impl Main {
    /// The start, content and end columns, between the rows, as `frame`
    /// says, in the `room` the canvas gives them across. An empty start or
    /// end takes no room. One that floats sits over the content at its edge,
    /// never wider than the room; the rest sit side by side, as wide as
    /// `Layout::fit` leaves them: narrower, or folded into the content, when
    /// the window is too narrow for all three. One that is resizable has a
    /// handle on its inner edge, and keeps the width the person drags it to,
    /// within its bounds, until the app closes.
    fn columns(
        &self,
        drawn: [Vec<AnyElement>; 3],
        room: f32,
        inset: Pixels,
        gap: Pixels,
        floating: &Floating,
        cx: &mut Context<Self>,
    ) -> Div {
        let [start, mut content, end] = drawn;
        let layout = frame(cx);
        let hairline = hsla(cx.global::<bridge::CurrentLook>().0.color(id::COLOR_BORDER));
        let middle = h_flex().relative().flex_1().min_h_0().items_stretch().px(inset).pb(inset).gap(gap);
        let beside =
            |region: Region, drawn: &[AnyElement]| (!drawn.is_empty() && !layout.area(region).overlay).then(|| self.width(layout, region));
        let (start_fit, end_fit) = layout.fit(room, f32::from(gap), beside(Region::Start, &start), beside(Region::End, &end));
        let mut floats = Vec::new();
        let mut side = |region: Region, drawn: Vec<AnyElement>, fit: Option<Fit>, cx: &mut Context<Self>| -> Option<Div> {
            let area = layout.area(region);
            if drawn.is_empty() {
                return None;
            }
            let name = region.name();
            if area.overlay {
                floats.push(
                    div()
                        .absolute()
                        .top_0()
                        .bottom(inset)
                        .when(region == Region::Start, |this| this.left(inset))
                        .when(region == Region::End, |this| this.right(inset))
                        .w(px(self.width(layout, region).min(room)))
                        .p(inset)
                        .bg(floating.fill)
                        .rounded(floating.radius)
                        .shadow(vec![floating.shadow.clone()])
                        .child(column(name, gap, drawn, cx).size_full()),
                );
                return None;
            }
            let Some(Fit::Beside(width)) = fit else { return None };
            let edge = if region == Region::Start { HandleEdge::Trailing } else { HandleEdge::Leading };
            let handle = area.resizable.then(|| {
                resize_handle::<Dragging, Dragging>((name, 1usize), Axis::Horizontal)
                    .inside(edge)
                    .on_drag(Dragging(region), |dragging, _, _, cx| cx.new(|_| *dragging))
            });
            Some(
                div()
                    .relative()
                    .flex_none()
                    .w(px(width))
                    // The start column, like the header, sits on the canvas;
                    // a hairline on its inner edge sets it apart.
                    .when(region == Region::Start, |column| column.pr(gap).border_r_1().border_color(hairline))
                    .when(region == Region::End, |column| column.pl(gap).border_l_1().border_color(hairline))
                    .child(column(name, gap, drawn, cx).size_full())
                    .children(handle)
                    .on_drag_move(cx.listener(move |this: &mut Main, moved: &DragMoveEvent<Dragging>, _, cx| {
                        let Dragging(dragged) = *moved.drag(cx);
                        if dragged != region {
                            return;
                        }
                        let (x, bounds) = (moved.event.position.x, moved.bounds);
                        let wanted = if region == Region::Start { x - bounds.left() } else { bounds.right() - x };
                        this.resize(frame(cx), region, f32::from(wanted));
                        cx.notify();
                    })),
            )
        };
        // A folded column's components join the content's: the start's
        // before them, the end's after.
        let start = match start_fit {
            Some(Fit::Folded) => {
                content.splice(0..0, start);
                None
            }
            fit => side(Region::Start, start, fit, cx),
        };
        let end = match end_fit {
            Some(Fit::Folded) => {
                content.extend(end);
                None
            }
            fit => side(Region::End, end, fit, cx),
        };
        middle.children(start).child(column("content", gap, content, cx).flex_1().min_w_0()).children(end).children(floats)
    }

    /// How wide the column in `region` is now: as dragged, or as laid out.
    /// A width dragged in another theme's frame is held to this one's bounds.
    fn width(&self, layout: &Layout, region: Region) -> f32 {
        let area = layout.area(region);
        let dragged = if region == Region::Start { self.widths.0 } else { self.widths.1 };
        dragged.map_or(area.size, |width| width.clamp(area.min, area.max))
    }

    /// Make the column in `region` `wanted` wide, within its bounds.
    fn resize(&mut self, layout: &Layout, region: Region, wanted: f32) {
        let area = layout.area(region);
        let width = Some(wanted.clamp(area.min, area.max));
        match region {
            Region::Start => self.widths.0 = width,
            _ => self.widths.1 = width,
        }
    }
}

/// While `skeleton --check` lays a page out at a width: the window is taken to
/// be `width` across, and every element drawn records its box here, so
/// the check can see what leaves the canvas. Absent otherwise.
pub struct Probe {
    pub width: f32,
    /// Each element's id, and its box in the window.
    pub boxes: Vec<(String, Bounds<Pixels>)>,
    /// The boxes of the columns and rows elements are drawn in: each
    /// element must lie inside one of them.
    pub holders: Vec<Bounds<Pixels>>,
}

impl Global for Probe {}

/// The page as one GPUI global, as the look is: every view reads it.
pub struct CurrentPage(pub Page);

impl Global for CurrentPage {}

/// The page shown: the preferences pick it, and each reload reads it.
pub struct CurrentSource(pub &'static Source);

impl Global for CurrentSource {}

/// The page asked for at the start (`--page`, `?page=`), shown by the first
/// reload instead of the one the preferences pick; `None` after that.
pub struct Asked(pub Option<&'static Source>);

impl Global for Asked {}

/// That page with the records in it, made again whenever state is read.
pub struct CurrentSkeleton(pub Rc<Skeleton>);

impl Global for CurrentSkeleton {}

/// The main page's view. It keeps what components keep between frames (an
/// input's text, cursor and selection), by id.
#[derive(Default)]
pub struct Main {
    kept: Kept,
    /// The start and end columns' widths, once the person drags them.
    widths: (Option<f32>, Option<f32>),
}

impl Render for Main {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let page = cx.global::<CurrentPage>().0.clone();
        let background = cx.try_global::<CurrentBackground>().and_then(|current| current.0.clone());
        let look = &cx.global::<bridge::CurrentLook>().0;
        let body = hsla(look.color(id::COLOR_BACKGROUND_BODY));
        let hairline = hsla(look.color(id::COLOR_BORDER));
        let margin = px(look.size(id::SPACE_MARGIN));
        // The content's inset and the canvas's corners also set a card's
        // corners (`glass::card_radius`), so the two stay concentric.
        let inset = px(look.size(id::SPACE_INSET_LG));
        let gap = px(look.size(id::SPACE_GAP_LG));
        let glass = Glass {
            background: background.clone(),
            body,
            tint: hsla(look.color(id::COLOR_GLASS)),
            edge: hsla(look.color(id::COLOR_GLASS_EDGE)),
            radius: px(look.size(id::RADIUS_LG)),
        };
        // The canvas floats: one soft shadow under it, nothing under what sits on it.
        let shadow = BoxShadow {
            color: hsla(look.color(id::COLOR_SHADOW)),
            offset: point(px(0.), px(8.)),
            blur_radius: px(24.),
            spread_radius: px(0.),
            inset: false,
        };

        // What a column that floats over the content sits on.
        let floating =
            Floating { fill: hsla(look.color(id::COLOR_BACKGROUND_SURFACE)), radius: px(look.size(id::RADIUS_MD)), shadow: shadow.clone() };

        // What the columns have across: the window, less the canvas's
        // margins and the columns' insets. Read every frame, so the frame
        // follows the window as it is resized.
        let across = cx.try_global::<Probe>().map_or(window.viewport_size().width, |probe| px(probe.width));
        let room = f32::from(across - margin * 2. - inset * 2.).max(0.);

        let layout = frame(cx);
        // Whether each column folds into the content decides how what the
        // frame shows there is laid out: down the column, or across.
        let skeleton = cx.global::<CurrentSkeleton>().0.clone();
        let has = |region: Region| {
            !layout.area(region).shows.is_empty() || skeleton.in_region(region).next().is_some() || page.in_region(region).next().is_some()
        };
        let beside = |region: Region| (has(region) && !layout.area(region).overlay).then(|| self.width(layout, region));
        let folded = layout.fit(room, f32::from(gap), beside(Region::Start), beside(Region::End));
        let header = self.draw(&page, Region::Header, true, window, cx);
        let start = self.draw(&page, Region::Start, folded.0 == Some(Fit::Folded), window, cx);
        let content = self.draw(&page, Region::Content, false, window, cx);
        let end = self.draw(&page, Region::End, folded.1 == Some(Fit::Folded), window, cx);
        let footer = self.draw(&page, Region::Footer, true, window, cx);
        self.kept.keep_only(&page);

        // The picture, filling the window. No picture (none made yet, or the
        // look has none): no layer, and the body colour shows.
        let picture = background.map(|background| {
            gpui::canvas(
                |_, _, _| {},
                move |bounds, _, window, _| {
                    let fitted = background.bounds(window.viewport_size());
                    if let Err(problem) = window.paint_image(bounds, fitted, Corners::default(), background.sharp.clone(), 0, false) {
                        crate::report(&format!("picture {}: not drawn: {problem}", background.picture));
                    }
                },
            )
            .absolute()
            .inset_0()
        });

        let work_canvas = v_flex()
            .absolute()
            .top(margin)
            .left(margin)
            .w((across - margin * 2.).max(px(0.)))
            .bottom(margin)
            .rounded(glass.radius)
            .shadow(vec![shadow])
            // The glass first, under everything on the canvas.
            .child(gpui::canvas(|_, _, _| {}, move |bounds, _, window, _| glass.paint(bounds, window)).absolute().inset_0())
            .child(row(layout.header.size, inset, gap, header, cx))
            // The header sits straight on the canvas (no tint: cards are the
            // one tint over the glass); a hairline sets it apart.
            .child(div().flex_none().mx(inset).mb(gap).h(px(1.)).bg(hairline))
            .child(self.columns([start, content, end], room, inset, gap, &floating, cx))
            .children((!footer.is_empty()).then(|| row(layout.footer.size, inset, gap, footer, cx)));

        div().size_full().relative().bg(body).children(picture).child(work_canvas)
    }
}

impl Main {
    /// What sits in `region`, drawn, in order: the skeleton's elements, then
    /// the components placed there. A component the app cannot draw was noted when the page was read, and is left out.
    /// What the frame shows of the app's own there (`frame`) comes first in
    /// a column and last in a row (the header's right end). `across`: it is
    /// laid side by side (a row, or a column folded into the content).
    fn draw(&mut self, page: &Page, region: Region, across: bool, window: &mut Window, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let skeleton = cx.global::<CurrentSkeleton>().0.clone();
        let mut drawn: Vec<AnyElement> = skeleton.in_region(region).map(|node| elements::draw(node, &mut self.kept, window, cx)).collect();
        // A placed component arrives as an element does: in a column it fills
        // the width it is given, and may narrow so its words wrap.
        let in_column = !matches!(region, Region::Header | Region::Footer);
        drawn.extend(page.in_region(region).filter_map(|placed| {
            let component = components::find(&placed.component).ok()?.draw(placed, &mut self.kept, window, cx).ok()?;
            let probe = cx.has_global::<Probe>().then(|| {
                let id = format!("{} ({})", placed.id, placed.component);
                gpui::canvas(move |bounds, _, cx| cx.global_mut::<Probe>().boxes.push((id, bounds)), |_, _, _, _| {}).absolute().inset_0()
            });
            Some(div().relative().when(in_column, |whole| whole.w_full().min_w_0()).child(component).children(probe).into_any_element())
        }));
        let own = crate::frame::draw(&frame(cx).area(region), across, &self.kept, cx);
        match region {
            Region::Header | Region::Footer => drawn.extend(own),
            _ => drop(drawn.splice(0..0, own)),
        }
        drawn
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_columns_are_as_tall_as_the_canvas_leaves() {
        let look = skeleton_core::Look::new(vec![skeleton_core::Theme::default_theme()]);
        let empty = Page::default();
        let bare = Skeleton { name: "bare", nodes: Vec::new() };
        // 860 less 12 above and below, less the 44 header, less 16 at the bottom.
        assert_eq!(column_height(px(860.), &look, &bare, &empty), px(776.));
        // A window shorter than all that: nothing, not a negative height.
        assert_eq!(column_height(px(50.), &look, &bare, &empty), px(0.));
        // A footer takes its row from the columns; an empty one takes none.
        let footed = Page {
            components: vec![skeleton_core::Placed {
                id: "status".to_string(),
                component: "tag".to_string(),
                data: Vec::new(),
                region: skeleton_core::Region::Footer,
            }],
            notes: Vec::new(),
        };
        assert_eq!(column_height(px(860.), &look, &bare, &footed), px(732.));
    }
}
