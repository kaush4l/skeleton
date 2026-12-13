//! The elements: what the skeleton is made of, each drawn by the component
//! library. `ui/elements/` says what each one takes; the build makes
//! `Element` from it, so one added there and not drawn here does not
//! compile. Nothing here has a colour or a measure: the library reads them
//! from our theme (bridge.rs), so every button is the same button.
//!
//! What is done to one (a box ticked, a tab picked, words typed) is kept by
//! its id, in `Kept`, from one frame to the next. It is not saved yet: the
//! next start begins as the page says.

use std::sync::Arc;

use gpui::prelude::FluentBuilder;
use gpui::{
    AnyElement, App, AppContext, BoxShadow, Div, Entity, InteractiveElement, IntoElement, Keystroke, ParentElement, Pixels, SharedString,
    StatefulInteractiveElement, Styled, Window, div, point, px,
};
use gpui_component::accordion::Accordion;
use gpui_component::alert::Alert;
use gpui_component::avatar::Avatar;
use gpui_component::badge::Badge;
use gpui_component::breadcrumb::{Breadcrumb, BreadcrumbItem};
use gpui_component::button::{Button, ButtonVariants};
use gpui_component::checkbox::Checkbox;
use gpui_component::clipboard::Clipboard;
use gpui_component::collapsible::Collapsible;
use gpui_component::color_picker::{ColorPicker, ColorPickerState};
use gpui_component::command::{Command, CommandItem, CommandState};
use gpui_component::description_list::DescriptionList;
use gpui_component::empty::{Empty, EmptyContent, EmptyDescription, EmptyHeader, EmptyTitle};
use gpui_component::form::{field, v_form};
use gpui_component::group_box::{GroupBox, GroupBoxVariants};
use gpui_component::hover_card::HoverCard;
use gpui_component::input::{Input, InputState};
use gpui_component::kbd::Kbd;
use gpui_component::label::Label;
use gpui_component::link::Link;
use gpui_component::menu::{DropdownMenu, PopupMenuItem};
use gpui_component::notification::{Notification, NotificationType};
use gpui_component::pagination::Pagination;
use gpui_component::popover::Popover;
use gpui_component::progress::Progress;
use gpui_component::radio::RadioGroup;
use gpui_component::rating::Rating;
use gpui_component::select::{Select, SelectState};
use gpui_component::separator::Separator;
use gpui_component::shimmer::ShimmerText;
use gpui_component::skeleton::Skeleton;
use gpui_component::slider::{Slider, SliderState};
use gpui_component::spinner::Spinner;
use gpui_component::stepper::{Stepper, StepperItem};
use gpui_component::switch::Switch;
use gpui_component::tab::{Tab, TabBar};
use gpui_component::tag::Tag;
use gpui_component::text::TextView;
use gpui_component::tooltip::Tooltip;
use gpui_component::{IndexPath, Sizable, WindowExt, h_flex, v_flex};
use skeleton_core::ui::{
    AlertLook, ButtonLook, Call, CardLook, Element, IconLook, Node, NotificationLook, Part, ProgressLook, Size, TagLook, ThemeParts, Words,
};
use skeleton_core::{Region, id as token};

use crate::bridge::{self, CurrentLook, hsla};
use crate::components::{Kept, arrive};
use crate::glass;
use crate::view::Probe;

// The icons the elements below draw, built into the app. (The library's own
// set is not: a browser would fetch each one from another site.) An icon
// left out of this list is a gap on the screen, which the gallery shows.
gpui_kit_assets::icon_assets!(pub Icons, [
    Check, ChevronDown, ChevronLeft, ChevronRight, ChevronUp, CircleCheck, CircleX, Close, Copy, Ellipsis, Inbox, Info, Loader,
    Minus, Search, Star, StarFill, TriangleAlert,
    // The `icon` element's set (`named_icon`).
    Activity, ArrowDownUp, Ban, Bell, ChartNoAxesColumnIncreasing, CircleQuestionMark, Eye, Gauge, Globe, HeartPulse, ListOrdered,
    MonitorSmartphone, Plug, Shield, Thermometer, Wifi,
]);

/// The `icon` element's picture for a name, as Lucide names it; a name
/// not in the set is a question mark, so a gap shows (STANDARD b2).
fn named_icon(name: &str) -> gpui_kit_assets::IconName {
    use gpui_kit_assets::IconName;
    match name {
        "activity" => IconName::Activity,
        "arrow-down-up" => IconName::ArrowDownUp,
        "ban" => IconName::Ban,
        "bell" => IconName::Bell,
        "chart-no-axes-column-increasing" => IconName::ChartNoAxesColumnIncreasing,
        "eye" => IconName::Eye,
        "gauge" => IconName::Gauge,
        "globe" => IconName::Globe,
        "heart-pulse" => IconName::HeartPulse,
        "list-ordered" => IconName::ListOrdered,
        "monitor-smartphone" => IconName::MonitorSmartphone,
        "plug" => IconName::Plug,
        "shield" => IconName::Shield,
        "thermometer" => IconName::Thermometer,
        "wifi" => IconName::Wifi,
        _ => IconName::CircleQuestionMark,
    }
}

/// Draw one element of the skeleton. Every element comes through here, so
/// every one arrives the same way.
pub fn draw(node: &Node, kept: &mut Kept, window: &mut Window, cx: &mut App) -> AnyElement {
    // In a column an element has the column's width to fill; in a row (the
    // header, the footer) it sits beside others, as wide as it makes itself.
    let in_column = !matches!(node.region, Region::Header | Region::Footer);
    // Around it, not on it: arriving moves and fades this box, and the
    // element inside stays the library's own.
    // While the check lays the page out, the box records where it landed.
    let probe = cx.has_global::<Probe>().then(|| {
        let id = probed(node);
        gpui::canvas(move |bounds, _, cx| cx.global_mut::<Probe>().boxes.push((id, bounds)), |_, _, _, _| {}).absolute().inset_0()
    });
    arrive(h_flex().relative().when(in_column, |whole| whole.w_full()).child(library(node, kept, window, cx)).children(probe), &node.id)
}

/// The library's own element for this one. Each is drawn by a function of
/// its own: elements sit inside elements, so this calls itself, and a
/// browser gives the app little room (its stack) to do that in.
fn library(node: &Node, kept: &mut Kept, window: &mut Window, cx: &mut App) -> AnyElement {
    // A copy is cheap: its words and what it holds are shared.
    let id = shown(node.id.clone());
    match node.element.clone() {
        Element::Accordion { holds } => accordion(id, &holds, kept, window, cx),
        Element::Alert { text, title, look } => {
            alert(id, shown(text), title.map(shown), themed(look, AlertLook::THEMES, "alert", AlertLook::named, cx))
        }
        Element::Avatar { name, size } => avatar(shown(name), size),
        Element::Badge { count, holds } => badge(count, &holds, kept, window, cx),
        Element::Breadcrumb { holds } => breadcrumb(&holds),
        Element::Button { label, call, look, size } => {
            button(id, shown(label), call, themed(look, ButtonLook::THEMES, "button", ButtonLook::named, cx), size, kept)
        }
        Element::Card { title, look, holds } => {
            card(title.map(shown), themed(look, CardLook::THEMES, "card", CardLook::named, cx), &holds, kept, window, cx)
        }
        Element::Checkbox { label, on } => checkbox(id, shown(label), on, kept, cx),
        Element::Clipboard { text } => clipboard(id, shown(text)),
        Element::Collapsible { title, open, group, holds } => collapsible(id, shown(title), open, group, &holds, kept, window, cx),
        Element::ColorPicker { label } => color_picker(id, label.map(shown), kept, window, cx),
        Element::Command { placeholder, holds } => command(id, placeholder.map(shown), holds, kept, window, cx),
        Element::DescriptionList { holds } => description_list(&holds, kept, window, cx),
        Element::Dialog { opens, title, holds } => dialog(id, shown(opens), shown(title), holds, kept),
        Element::Empty { title, about, holds } => empty(shown(title), about.map(shown), &holds, kept, window, cx),
        Element::Form { holds } => form(&holds, kept, window, cx),
        Element::HoverCard { text, holds } => hover_card(id, shown(text), holds, kept),
        Element::Icon { name, look } => icon(shown(name), themed(look, IconLook::THEMES, "icon", IconLook::named, cx), cx),
        Element::Input { placeholder, starts, .. } => input(id, placeholder.map(shown), starts.map(shown), kept, window, cx),
        Element::Kbd { keys } => kbd(shown(keys), cx),
        Element::Label { text, secondary } => label(shown(text), secondary.map(shown)),
        Element::Link { text, address } => link(id, shown(text), shown(address)),
        Element::Menu { label, holds } => menu(id, shown(label), holds, kept),
        Element::Notification { label, message, title, look } => notification(
            id,
            shown(label),
            shown(message),
            title.map(shown),
            themed(look, NotificationLook::THEMES, "notification", NotificationLook::named, cx),
        ),
        Element::Pagination { pages } => pagination(id, pages, kept, cx),
        Element::Popover { opens, holds } => popover(id, shown(opens), holds, kept),
        Element::Progress { percent, look } => {
            progress(id, percent, themed(look, ProgressLook::THEMES, "progress", ProgressLook::named, cx), cx)
        }
        Element::Radio { holds } => radio(id, &holds, kept, cx),
        Element::Rating { stars } => rating(id, stars, kept, cx),
        Element::Row { holds } => row(&holds, kept, window, cx),
        Element::Select { holds } => select(id, &holds, kept, window, cx),
        Element::Separator => separator(),
        Element::Sheet { opens, title, holds } => sheet(id, shown(opens), shown(title), holds, kept),
        Element::Shimmer { text } => shimmer(id, shown(text)),
        Element::Skeleton => skeleton(),
        Element::Slider { start } => slider(id, start, kept, cx),
        Element::Spinner { size } => spinner(size),
        Element::Stepper { holds } => stepper(id, &holds, kept, cx),
        Element::Switch { label, on } => switch(id, shown(label), on, kept, cx),
        Element::Tab { holds } => tab(id, &holds, kept, window, cx),
        Element::Markdown { words, opens } => markdown(id, shown(words), opens),
        Element::Tag { text, call, look, size } => {
            tag(id, shown(text), call, themed(look, TagLook::THEMES, "tag", TagLook::named, cx), size, kept)
        }
        Element::Tooltip { text, holds } => tooltip(id, shown(text), &holds, kept, window, cx),
    }
}

/// The look an element takes: the one its page named, or, when the page
/// named its first (the theme's), the one the shown theme's
/// `components.md` picks for it, if it picks one.
fn themed<L: Copy + PartialEq>(look: L, themes: L, element: &str, named: fn(&str) -> Option<L>, cx: &App) -> L {
    if look != themes {
        return look;
    }
    let theme = &cx.global::<bridge::CurrentLook>().0.current().name;
    ThemeParts::look(theme, element).and_then(named).unwrap_or(look)
}

/// Words, as GPUI draws them: the one place the two meet.
fn shown(words: Words) -> SharedString {
    SharedString::new(words)
}

/// Elements held by another, drawn.
fn inside(nodes: &[Node], kept: &mut Kept, window: &mut Window, cx: &mut App) -> Vec<AnyElement> {
    nodes.iter().map(|node| library(node, kept, window, cx)).collect()
}

/// Elements held by another, one under the next, each as wide as it makes
/// itself.
fn stack(nodes: &[Node], kept: &mut Kept, window: &mut Window, cx: &mut App) -> Div {
    let drawn = inside(nodes, kept, window, cx);
    let rows = drawn.into_iter().zip(nodes).map(|(drawn, node)| measured(h_flex().w_full().child(drawn), std::slice::from_ref(node), cx));
    v_flex().w_full().gap(gap(cx)).children(rows)
}

/// How the check names a node: its id, and which element it is.
fn probed(node: &Node) -> String {
    let element = format!("{:?}", node.element);
    let kind = element.split([' ', '(', '{']).next().unwrap_or_default().to_lowercase();
    format!("{} ({kind})", node.id)
}

/// `holder`, whose children are `nodes` drawn, in order. While the check
/// lays the page out (`Probe`), each child's box is recorded under its
/// node's id; otherwise `holder` is as it was. Held elements are drawn
/// with no box of their own around them, so their holder reports them.
fn measured(holder: Div, nodes: &[Node], cx: &App) -> Div {
    if !cx.has_global::<Probe>() {
        return holder;
    }
    let ids: Vec<String> = nodes.iter().map(probed).collect();
    holder.on_children_prepainted(move |bounds, _, cx| {
        let probe = &mut cx.global_mut::<Probe>().boxes;
        probe.extend(ids.iter().cloned().zip(bounds));
    })
}

/// The space between elements held by another.
fn gap(cx: &App) -> Pixels {
    px(cx.global::<CurrentLook>().0.size(token::SPACE_GAP_MD))
}

/// The words of each part.
fn words(parts: &[Part]) -> Vec<SharedString> {
    parts.iter().map(|part| shown(part.words.clone())).collect()
}

/// What is remembered for `id`; `start`, the first time.
fn remember<T: 'static>(kept: &mut Kept, id: &str, cx: &mut App, start: impl FnOnce() -> T) -> Entity<T> {
    kept.get_or_make(id, || cx.new(|_| start()))
}

/// Remember `now` instead, and draw the window again to show it.
fn set<T: 'static>(remembered: &Entity<T>, now: T, window: &mut Window, cx: &mut App) {
    remembered.update(cx, |value, _| *value = now);
    window.refresh();
}

/// Our size as the library's: the one place the two meet.
fn library_size(size: Size) -> gpui_component::Size {
    match size {
        Size::Small => gpui_component::Size::Small,
        Size::Medium => gpui_component::Size::Medium,
        Size::Large => gpui_component::Size::Large,
    }
}

// The elements, in name order.

fn accordion(id: SharedString, holds: &[Part], kept: &mut Kept, window: &mut Window, cx: &mut App) -> AnyElement {
    let open = remember(kept, &id, cx, || Some(0));
    let now = *open.read(cx);
    let mut accordion = Accordion::new(id);
    for (index, part) in holds.iter().enumerate() {
        let inside = stack(&part.holds, kept, window, cx);
        accordion = accordion.item(|item| item.title(shown(part.words.clone())).open(now == Some(index)).child(inside));
    }
    accordion.on_toggle_click(move |opened, window, cx| set(&open, opened.first().copied(), window, cx)).into_any_element()
}

fn alert(id: SharedString, text: SharedString, title: Option<SharedString>, look: AlertLook) -> AnyElement {
    let alert = match look {
        AlertLook::Info => Alert::info(id, text),
        AlertLook::Success => Alert::success(id, text),
        AlertLook::Warning => Alert::warning(id, text),
        AlertLook::Error => Alert::error(id, text),
    };
    alert.when_some(title, |alert, title| alert.title(title)).into_any_element()
}

fn avatar(name: SharedString, size: Size) -> AnyElement {
    Avatar::new().name(name).with_size(library_size(size)).into_any_element()
}

fn badge(count: f32, holds: &[Node], kept: &mut Kept, window: &mut Window, cx: &mut App) -> AnyElement {
    Badge::new().count(count as usize).children(inside(holds, kept, window, cx)).into_any_element()
}

fn breadcrumb(holds: &[Part]) -> AnyElement {
    Breadcrumb::new().children(holds.iter().map(|crumb| BreadcrumbItem::new(shown(crumb.words.clone())))).into_any_element()
}

/// A press calls the tool the page gives it; with none, it does nothing.
fn button(id: SharedString, label: SharedString, call: Option<Call>, look: ButtonLook, size: Size, kept: &Kept) -> AnyElement {
    let kept = kept.clone();
    let button = Button::new(id)
        .label(label)
        .with_size(library_size(size))
        .when_some(call, |button, call| button.on_click(move |_, window, cx| crate::press(call.clone(), &kept, window, cx)));
    match look {
        ButtonLook::Primary => button.primary(),
        ButtonLook::Quiet => button.ghost(),
        ButtonLook::Danger => button.danger(),
    }
    .into_any_element()
}

fn card(title: Option<SharedString>, look: CardLook, holds: &[Node], kept: &mut Kept, window: &mut Window, cx: &mut App) -> AnyElement {
    // Glass, or glass tinted with how the thing it holds stands.
    let stands = match look {
        CardLook::Glass => Some(None),
        CardLook::Success => Some(Some(token::COLOR_SUCCESS)),
        CardLook::Warning => Some(Some(token::COLOR_WARNING)),
        CardLook::Danger => Some(Some(token::COLOR_ERROR)),
        CardLook::Quiet => Some(Some(token::COLOR_TEXT_SECONDARY)),
        CardLook::Filled | CardLook::Outlined | CardLook::Plain => None,
    };
    if let Some(stands) = stands {
        return glass_card(title, stands, holds, kept, window, cx);
    }
    // Alone, it fills its place; beside others in a row, they share it.
    let card = GroupBox::new().flex_1().when_some(title, |card, title| card.title(title));
    match look {
        CardLook::Glass | CardLook::Success | CardLook::Warning | CardLook::Danger | CardLook::Quiet => unreachable!("drawn above"),
        CardLook::Filled => card.fill(),
        CardLook::Outlined => card.outline(),
        CardLook::Plain => card.normal(),
    }
    .child(stack(holds, kept, window, cx))
    .into_any_element()
}

/// A card as a layer of glass on the work canvas (glass.rs): a tint of
/// `color-card` the canvas's frost shows through (never a second frost),
/// a rim of `color-glass-edge`, a `color-highlight` line along its top
/// where light catches it, a small soft shadow under it (it is a thin
/// layer, nearer than the canvas), and corners concentric with the
/// canvas's. Colour sits on what it holds; only a card of how a thing
/// stands (`stands`: success, warning, error or quiet's colour) mixes a
/// little of that colour into the tint, and draws its rim in it.
fn glass_card(
    title: Option<SharedString>,
    stands: Option<skeleton_core::ColourToken>,
    holds: &[Node],
    kept: &mut Kept,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let look = &cx.global::<bridge::CurrentLook>().0;
    let radius = px(glass::card_radius(look));
    let inset = px(look.size(token::SPACE_INSET_MD));
    let stood = stands.map(|colour| hsla(look.color(colour)));
    let tint = stood.map_or(hsla(look.color(token::COLOR_CARD)), |colour| colour.opacity(STATE_TINT));
    let edge = stood.map_or(hsla(look.color(token::COLOR_GLASS_EDGE)), |colour| colour.opacity(STATE_EDGE));
    let highlight = hsla(look.color(token::COLOR_HIGHLIGHT));
    let shadow = BoxShadow {
        color: hsla(look.color(token::COLOR_SHADOW)),
        offset: point(px(0.), px(2.)),
        blur_radius: px(8.),
        spread_radius: px(0.),
        inset: false,
    };
    let heading = hsla(look.color(token::COLOR_TEXT_SECONDARY));
    // The highlight runs between the corners' curves, so it never crosses the rim.
    let shine = div().absolute().top_0().left(radius).right(radius).h(px(1.)).bg(highlight);
    v_flex()
        .relative()
        .flex_1()
        .min_w_0()
        .gap(inset)
        .p(inset)
        .rounded(radius)
        .bg(tint)
        .border_1()
        .border_color(edge)
        .shadow(vec![shadow])
        .child(shine)
        .when_some(title, |card, title| {
            card.child(div().text_sm().font_weight(gpui::FontWeight::SEMIBOLD).text_color(heading).child(title))
        })
        .child(stack(holds, kept, window, cx))
        .into_any_element()
}

/// How much of a state's colour a card of how a thing stands shows: its
/// tint over the canvas, and its rim.
const STATE_TINT: f32 = 0.14;
const STATE_EDGE: f32 = 0.55;

fn checkbox(id: SharedString, label: SharedString, on: bool, kept: &mut Kept, cx: &mut App) -> AnyElement {
    let ticked = remember(kept, &id, cx, || on);
    Checkbox::new(id)
        .label(label)
        .checked(*ticked.read(cx))
        .on_click(move |&now, window, cx| set(&ticked, now, window, cx))
        .into_any_element()
}

fn clipboard(id: SharedString, text: SharedString) -> AnyElement {
    Clipboard::new(id).value(text).into_any_element()
}

/// Alone, it remembers whether it is open. In a group, the group
/// remembers which one of it is open (`group:<group>/open`), so opening one
/// closes the one open before.
fn collapsible(
    id: SharedString,
    title: SharedString,
    open: bool,
    group: Option<Words>,
    holds: &[Node],
    kept: &mut Kept,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let (now, press) = match group {
        None => {
            let opened = remember(kept, &id, cx, || open);
            let now = *opened.read(cx);
            (now, Button::new(id).label(title).ghost().on_click(move |_, window, cx| set(&opened, !now, window, cx)))
        }
        Some(group) => {
            let first = open.then(|| id.clone());
            // Its key holds a `/`, as the skeleton's do, so it is kept from one
            // page to the next (`Kept::keep_only`).
            let opened = remember(kept, &format!("group:{group}/open"), cx, || first);
            let now = opened.read(cx).as_ref() == Some(&id);
            let me = id.clone();
            (now, Button::new(id).label(title).ghost().on_click(move |_, window, cx| set(&opened, (!now).then(|| me.clone()), window, cx)))
        }
    };
    Collapsible::new().w_full().open(now).child(h_flex().child(press)).content(stack(holds, kept, window, cx)).into_any_element()
}

fn color_picker(id: SharedString, label: Option<SharedString>, kept: &mut Kept, window: &mut Window, cx: &mut App) -> AnyElement {
    let state = kept.get_or_make(&id, || cx.new(|cx| ColorPickerState::new(window, cx)));
    ColorPicker::new(&state).when_some(label, |picker, label| picker.label(label)).into_any_element()
}

fn command(
    id: SharedString,
    placeholder: Option<SharedString>,
    holds: Arc<[Part]>,
    kept: &mut Kept,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let state = kept.get_or_make(&id, || cx.new(|cx| CommandState::new(window, cx)));
    let kept = kept.clone();
    Command::new(&state)
        .items(holds.iter().map(|part| CommandItem::new().label(shown(part.words.clone()))))
        .when_some(placeholder, |command, words| command.placeholder(words))
        .on_confirm(move |picked, window, cx| {
            if let Some(call) = holds.get(picked.row).and_then(|part| part.call.clone()) {
                crate::press(call, &kept, window, cx);
            }
        })
        .into_any_element()
}

fn description_list(holds: &[Part], kept: &mut Kept, window: &mut Window, cx: &mut App) -> AnyElement {
    // The names take a share of the list's own width, not a fixed one, so
    // what they stand for keeps room in a narrow column.
    // Large: its cells are padded 12 across and 6 down, room for values in
    // the body size (the names are smaller), so no word meets a cell's edge.
    let mut list = DescriptionList::new().columns(1).label_width(gpui::relative(0.4)).large();
    for part in holds {
        list = list.item(shown(part.words.clone()), stack(&part.holds, kept, window, cx).into_any_element(), 1);
    }
    // It fills the width it is given: the names' share is of that.
    div().w_full().child(list).into_any_element()
}

fn dialog(id: SharedString, opens: SharedString, title: SharedString, holds: Arc<[Node]>, kept: &Kept) -> AnyElement {
    let kept = kept.clone();
    Button::new(id.clone())
        .label(opens)
        .on_click(move |_, window, cx| {
            let (title, holds, kept) = (title.clone(), holds.clone(), kept.clone());
            // It opens as the page says, whatever was done in it before.
            kept.forget_inside(&id);
            window
                .open_dialog(cx, move |dialog, window, cx| dialog.title(title.clone()).child(stack(&holds, &mut kept.clone(), window, cx)));
        })
        .into_any_element()
}

fn empty(
    title: SharedString,
    about: Option<SharedString>,
    holds: &[Node],
    kept: &mut Kept,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let header = EmptyHeader::new()
        .title(EmptyTitle::new().child(title))
        .when_some(about, |header, about| header.description(EmptyDescription::new().child(about)));
    Empty::new().header(header).content(EmptyContent::new().children(inside(holds, kept, window, cx))).into_any_element()
}

fn form(holds: &[Part], kept: &mut Kept, window: &mut Window, cx: &mut App) -> AnyElement {
    let mut form = v_form();
    for part in holds {
        form = form.child(field().label(shown(part.words.clone())).child(stack(&part.holds, kept, window, cx)));
    }
    div().w_full().child(form).into_any_element()
}

fn hover_card(id: SharedString, text: SharedString, holds: Arc<[Node]>, kept: &Kept) -> AnyElement {
    let kept = kept.clone();
    HoverCard::new(id)
        .trigger(Label::new(text))
        .content(move |_, window, cx| stack(&holds, &mut kept.clone(), window, cx))
        .into_any_element()
}

fn input(
    id: SharedString,
    placeholder: Option<SharedString>,
    starts: Option<SharedString>,
    kept: &mut Kept,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let state = kept.get_or_make(&id, || {
        cx.new(|cx| InputState::new(window, cx).placeholder(placeholder.unwrap_or_default()).default_value(starts.unwrap_or_default()))
    });
    Input::new(&state).into_any_element()
}

fn kbd(keys: SharedString, cx: &App) -> AnyElement {
    // Not such keys: what was written shows, as words.
    Keystroke::parse_with_os(&keys, cx.platform_info().os)
        .map_or_else(|_| div().child(keys.clone()).into_any_element(), |keystroke| Kbd::new(keystroke).into_any_element())
}

/// An icon, in the colour its look names: the theme's, like every colour.
fn icon(name: SharedString, look: IconLook, cx: &App) -> AnyElement {
    let theme = &cx.global::<CurrentLook>().0;
    let colour = match look {
        IconLook::Quiet => token::COLOR_TEXT_SECONDARY,
        IconLook::Primary => token::COLOR_ACCENT,
        IconLook::Success => token::COLOR_SUCCESS,
        IconLook::Warning => token::COLOR_WARNING,
        IconLook::Danger => token::COLOR_ERROR,
    };
    gpui_component::Icon::new(named_icon(&name)).text_color(hsla(theme.color(colour))).size_5().into_any_element()
}

fn label(text: SharedString, secondary: Option<SharedString>) -> AnyElement {
    // Free to narrow below its words' width, so long words wrap in the room
    // it is given instead of pushing past it.
    Label::new(text).min_w_0().when_some(secondary, |label, secondary| label.secondary(secondary)).into_any_element()
}

/// Markdown, drawn as a document. A link to a Markdown file calls `opens`
/// with the link's address as `path` (what it is relative to is the tool's
/// to know); a web address opens in the browser; any other link says why
/// it opens nothing.
fn markdown(id: SharedString, words: SharedString, opens: Option<Call>) -> AnyElement {
    // As wide as its column and no wider: a long line wraps inside it.
    let view = TextView::markdown(id, words).on_link_click(move |address, _, window, cx| {
        let address = address.to_string();
        if address.starts_with("https://") || address.starts_with("http://") {
            cx.open_url(&address);
            return;
        }
        let Some(call) = opens.clone().filter(|_| is_markdown_link(&address)) else {
            window.push_notification(Notification::warning(format!("{address}: not a page this app can open")), cx);
            return;
        };
        // The link's address goes with what the page gave the call. A
        // link sends nothing typed, so nothing kept is looked in.
        let mut with = call.with.to_vec();
        with.push(("path", skeleton_core::ui::Given::Words(address.as_str().into())));
        crate::press(Call { tool: call.tool, with: with.into() }, &Kept::default(), window, cx);
    });
    div().w_full().min_w_0().overflow_hidden().child(view).into_any_element()
}

/// Whether a link's address names a Markdown file (`05-dhcp.md`,
/// `book/glossary.md#dns`), the part after `#` aside.
fn is_markdown_link(address: &str) -> bool {
    address.split('#').next().is_some_and(|file| file.ends_with(".md"))
}

fn link(id: SharedString, text: SharedString, address: SharedString) -> AnyElement {
    Link::new(id).href(address).child(text).into_any_element()
}

fn menu(id: SharedString, label: SharedString, holds: Arc<[Part]>, kept: &Kept) -> AnyElement {
    let kept = kept.clone();
    let item = move |part: &Part| {
        let kept = kept.clone();
        PopupMenuItem::new(shown(part.words.clone()))
            .when_some(part.call.clone(), |item, call| item.on_click(move |_, window, cx| crate::press(call.clone(), &kept, window, cx)))
    };
    Button::new(id)
        .label(label)
        .dropdown_menu(move |menu, _, _| holds.iter().fold(menu, |menu, part| menu.item(item(part))))
        .into_any_element()
}

fn notification(
    id: SharedString,
    label: SharedString,
    message: SharedString,
    title: Option<SharedString>,
    look: NotificationLook,
) -> AnyElement {
    let kind = match look {
        NotificationLook::Info => NotificationType::Info,
        NotificationLook::Success => NotificationType::Success,
        NotificationLook::Warning => NotificationType::Warning,
        NotificationLook::Error => NotificationType::Error,
    };
    Button::new(id)
        .label(label)
        .on_click(move |_, window, cx| {
            let note = Notification::new().with_type(kind).message(message.clone());
            window.push_notification(note.when_some(title.clone(), |note, title| note.title(title)), cx);
        })
        .into_any_element()
}

fn pagination(id: SharedString, pages: f32, kept: &mut Kept, cx: &mut App) -> AnyElement {
    let page = remember(kept, &id, cx, || 1);
    // Arrows instead of words, and three numbers at most: it fits a phone's card.
    Pagination::new(id)
        .compact()
        .visible_pages(3)
        .total_pages(pages as usize)
        .current_page(*page.read(cx))
        .on_click(move |&now, window, cx| set(&page, now, window, cx))
        .into_any_element()
}

fn popover(id: SharedString, opens: SharedString, holds: Arc<[Node]>, kept: &Kept) -> AnyElement {
    let kept = kept.clone();
    Popover::new(id.clone())
        .trigger(Button::new(id).label(opens))
        .content(move |_, window, cx| stack(&holds, &mut kept.clone(), window, cx))
        .into_any_element()
}

/// A bar in the accent, or in the colour of how a thing stands.
fn progress(id: SharedString, percent: f32, look: ProgressLook, cx: &App) -> AnyElement {
    let colour = match look {
        ProgressLook::Accent => token::COLOR_ACCENT,
        ProgressLook::Success => token::COLOR_SUCCESS,
        ProgressLook::Warning => token::COLOR_WARNING,
        ProgressLook::Danger => token::COLOR_ERROR,
        ProgressLook::Quiet => token::COLOR_TEXT_SECONDARY,
    };
    Progress::new(id).value(percent).color(hsla(cx.global::<CurrentLook>().0.color(colour))).into_any_element()
}

fn radio(id: SharedString, holds: &[Part], kept: &mut Kept, cx: &mut App) -> AnyElement {
    let picked = remember(kept, &id, cx, || 0);
    RadioGroup::vertical(id)
        .children(words(holds))
        .selected_index(Some(*picked.read(cx)))
        .on_click(move |&now, window, cx| set(&picked, now, window, cx))
        .into_any_element()
}

fn rating(id: SharedString, stars: f32, kept: &mut Kept, cx: &mut App) -> AnyElement {
    let given = remember(kept, &id, cx, || stars as usize);
    Rating::new(id).value(*given.read(cx)).on_click(move |&now, window, cx| set(&given, now, window, cx)).into_any_element()
}

/// The least and the most width of a card beside others in a row (px).
const TILE_LEAST: f32 = 200.;
const TILE_MOST: f32 = 420.;

fn row(holds: &[Node], kept: &mut Kept, window: &mut Window, cx: &mut App) -> AnyElement {
    // Cards side by side share the row and line up at the top, as tiles do,
    // whatever each holds; small things (a name beside its picture) centre.
    let tiles = holds.iter().any(|node| matches!(node.element, Element::Card { .. }));
    let row = h_flex().flex_wrap().w_full().gap(gap(cx)).when(tiles, |row| row.items_stretch());
    let drawn = inside(holds, kept, window, cx).into_iter().zip(holds);
    // A card keeps a tile's least width and wraps to the next line below
    // it, so a narrow window shows one under another, not slivers.
    let placed = drawn.map(|(drawn, node)| match node.element {
        Element::Card { .. } => div().flex().flex_1().min_w(px(TILE_LEAST)).max_w(px(TILE_MOST)).child(drawn).into_any_element(),
        _ => drawn,
    });
    measured(row, holds, cx).children(placed).into_any_element()
}

fn select(id: SharedString, holds: &[Part], kept: &mut Kept, window: &mut Window, cx: &mut App) -> AnyElement {
    let state = kept.get_or_make(&id, || cx.new(|cx| SelectState::new(words(holds), Some(IndexPath::default()), window, cx)));
    Select::new(&state).into_any_element()
}

fn separator() -> AnyElement {
    Separator::horizontal().w_full().into_any_element()
}

fn sheet(id: SharedString, opens: SharedString, title: SharedString, holds: Arc<[Node]>, kept: &Kept) -> AnyElement {
    let kept = kept.clone();
    Button::new(id)
        .label(opens)
        .on_click(move |_, window, cx| {
            let (title, holds, kept) = (title.clone(), holds.clone(), kept.clone());
            window.open_sheet(cx, move |sheet, window, cx| sheet.title(title.clone()).child(stack(&holds, &mut kept.clone(), window, cx)));
        })
        .into_any_element()
}

fn shimmer(id: SharedString, text: SharedString) -> AnyElement {
    ShimmerText::new(text).id(id).into_any_element()
}

fn skeleton() -> AnyElement {
    Skeleton::new().w_full().into_any_element()
}

fn slider(id: SharedString, start: f32, kept: &mut Kept, cx: &mut App) -> AnyElement {
    let state = kept.get_or_make(&id, || cx.new(|_| SliderState::new().min(0.).max(100.).default_value(start)));
    div().w_full().child(Slider::new(&state)).into_any_element()
}

fn spinner(size: Size) -> AnyElement {
    Spinner::new().with_size(library_size(size)).into_any_element()
}

fn stepper(id: SharedString, holds: &[Part], kept: &mut Kept, cx: &mut App) -> AnyElement {
    let step = remember(kept, &id, cx, || 0);
    Stepper::new(id)
        .w_full()
        .items(holds.iter().map(|part| StepperItem::new().child(shown(part.words.clone()))))
        .selected_index(*step.read(cx))
        .on_click(move |&now, window, cx| set(&step, now, window, cx))
        .into_any_element()
}

fn switch(id: SharedString, label: SharedString, on: bool, kept: &mut Kept, cx: &mut App) -> AnyElement {
    let turned = remember(kept, &id, cx, || on);
    Switch::new(id)
        .label(label)
        .checked(*turned.read(cx))
        .on_click(move |&now, window, cx| set(&turned, now, window, cx))
        .into_any_element()
}

fn tab(id: SharedString, holds: &[Part], kept: &mut Kept, window: &mut Window, cx: &mut App) -> AnyElement {
    let picked = remember(kept, &id, cx, || 0);
    let now = *picked.read(cx);
    let bar = TabBar::new(id)
        .children(holds.iter().map(|part| Tab::new().label(shown(part.words.clone()))))
        .selected_index(now)
        .on_click(move |&now, window, cx| set(&picked, now, window, cx));
    let shown = holds.get(now).map(|part| stack(&part.holds, kept, window, cx));
    v_flex().w_full().gap(gap(cx)).child(bar).children(shown).into_any_element()
}

/// A tag; given a call, pressing it makes that call (a chip that leads to
/// its page).
fn tag(id: SharedString, text: SharedString, call: Option<Call>, look: TagLook, size: Size, kept: &Kept) -> AnyElement {
    let tag = match look {
        TagLook::Primary => Tag::primary(),
        TagLook::Quiet => Tag::secondary(),
        TagLook::Success => Tag::success(),
        TagLook::Warning => Tag::warning(),
        TagLook::Danger => Tag::danger(),
    };
    let tag = tag.with_size(library_size(size)).child(text);
    let Some(call) = call else { return tag.into_any_element() };
    let kept = kept.clone();
    div().id(id).cursor_pointer().child(tag).on_click(move |_, window, cx| crate::press(call.clone(), &kept, window, cx)).into_any_element()
}

fn tooltip(id: SharedString, text: SharedString, holds: &[Node], kept: &mut Kept, window: &mut Window, cx: &mut App) -> AnyElement {
    h_flex()
        .id(id)
        .tooltip(move |window, cx| Tooltip::new(text.clone()).build(window, cx))
        .children(inside(holds, kept, window, cx))
        .into_any_element()
}
