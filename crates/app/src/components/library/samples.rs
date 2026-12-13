//! A sample of each library component the library page can draw: one entry
//! each, the library's module name and a function that draws it. Rust has
//! no way to call a component by its name while the app runs, and every
//! component is built its own way, so each needs these few lines; a
//! component with no entry is still listed by name.

use gpui::{AnyElement, App, AppContext, IntoElement, Keystroke, ParentElement, Styled, Window, div, px};
use gpui_component::accordion::Accordion;
use gpui_component::alert::Alert;
use gpui_component::avatar::Avatar;
use gpui_component::badge::Badge;
use gpui_component::breadcrumb::{Breadcrumb, BreadcrumbItem};
use gpui_component::button::{Button, ButtonVariants};
use gpui_component::checkbox::Checkbox;
use gpui_component::clipboard::Clipboard;
use gpui_component::description_list::DescriptionList;
use gpui_component::group_box::GroupBox;
use gpui_component::input::{Input, InputState};
use gpui_component::kbd::Kbd;
use gpui_component::label::Label;
use gpui_component::link::Link;
use gpui_component::pagination::Pagination;
use gpui_component::progress::Progress;
use gpui_component::radio::Radio;
use gpui_component::rating::Rating;
use gpui_component::separator::Separator;
use gpui_component::shimmer::ShimmerText;
use gpui_component::skeleton::Skeleton;
use gpui_component::slider::{Slider, SliderState};
use gpui_component::spinner::Spinner;
use gpui_component::stepper::{Stepper, StepperItem};
use gpui_component::switch::Switch;
use gpui_component::tab::{Tab, TabBar};
use gpui_component::tag::Tag;
use gpui_component::{h_flex, v_flex};

use crate::components::Kept;

/// Draws one sample. `kept` holds what a sample keeps between frames.
type Draw = fn(&mut Kept, &mut Window, &mut App) -> AnyElement;

/// Every sample, by the library's module name.
const SAMPLES: &[(&str, Draw)] = &[
    ("accordion", |_, _, _| {
        Accordion::new("accordion")
            .item(|item| item.title("What is a theme?").open(true).child("A name and the colours it sets."))
            .item(|item| item.title("What is a variation?").child("Light or dark."))
            .into_any_element()
    }),
    ("alert", |_, _, _| Alert::info("alert", "Saved: the theme is kept.").into_any_element()),
    ("avatar", |_, _, _| {
        h_flex().gap_2().child(Avatar::new().name("Ada Lovelace")).child(Avatar::new().name("Alan Turing")).into_any_element()
    }),
    ("badge", |_, _, _| Badge::new().count(3).child(Avatar::new().name("Ada Lovelace")).into_any_element()),
    ("breadcrumb", |_, _, _| {
        Breadcrumb::new()
            .child(BreadcrumbItem::new("State"))
            .child(BreadcrumbItem::new("Themes"))
            .child(BreadcrumbItem::new("Terminal"))
            .into_any_element()
    }),
    ("button", |_, _, _| {
        h_flex()
            .gap_2()
            .child(Button::new("primary").label("Primary").primary())
            .child(Button::new("outline").label("Outline").outline())
            .child(Button::new("ghost").label("Ghost").ghost())
            .child(Button::new("danger").label("Danger").danger())
            .into_any_element()
    }),
    ("checkbox", |_, _, _| {
        v_flex()
            .gap_2()
            .child(Checkbox::new("on").label("Checked").checked(true))
            .child(Checkbox::new("off").label("Not checked"))
            .into_any_element()
    }),
    ("clipboard", |_, _, _| Clipboard::new("copy").value("Copied from skeleton").into_any_element()),
    ("description_list", |_, _, _| {
        DescriptionList::new()
            .columns(1)
            .item("Theme", "Terminal", 1)
            .item("Variation", "dark", 1)
            .item("Font", "Amarante", 1)
            .into_any_element()
    }),
    ("group_box", |_, _, _| GroupBox::new().title("Look").child("Theme, variation and font.").into_any_element()),
    ("input", |kept, window, cx| {
        let state = kept.get_or_make("input", || cx.new(|cx| InputState::new(window, cx).placeholder("Type here")));
        div().w_full().max_w(px(320.)).child(Input::new(&state)).into_any_element()
    }),
    ("kbd", |_, _, _| match Keystroke::parse("cmd-k") {
        Ok(keystroke) => Kbd::new(keystroke).into_any_element(),
        Err(e) => div().child(e.to_string()).into_any_element(),
    }),
    ("label", |_, _, _| Label::new("Theme").secondary("Terminal").into_any_element()),
    ("link", |_, _, _| Link::new("link").child("A link").into_any_element()),
    ("pagination", |_, _, _| Pagination::new("pages").current_page(2).total_pages(9).into_any_element()),
    ("progress", |_, _, _| div().w_full().max_w(px(320.)).child(Progress::new("progress").value(60.)).into_any_element()),
    ("radio", |_, _, _| {
        v_flex()
            .gap_2()
            .child(Radio::new("light").label("Light").checked(true))
            .child(Radio::new("dark").label("Dark"))
            .into_any_element()
    }),
    ("rating", |_, _, _| Rating::new("rating").value(3).max(5).into_any_element()),
    ("separator", |_, _, _| {
        v_flex().w_full().max_w(px(320.)).gap_2().child("Above").child(Separator::horizontal()).child("Below").into_any_element()
    }),
    ("shimmer", |_, _, _| ShimmerText::new("Reading the state...").into_any_element()),
    ("skeleton", |_, _, _| {
        v_flex()
            .gap_2()
            .child(Skeleton::new().w_full().max_w(px(320.)).h(px(16.)))
            .child(Skeleton::new().w(gpui::relative(0.75)).max_w(px(240.)).h(px(16.)))
            .into_any_element()
    }),
    ("slider", |kept, _, cx| {
        let state = kept.get_or_make("slider", || cx.new(|_| SliderState::new().min(0.).max(100.)));
        div().w_full().max_w(px(320.)).child(Slider::new(&state)).into_any_element()
    }),
    ("spinner", |_, _, _| Spinner::new().into_any_element()),
    ("stepper", |_, _, _| {
        Stepper::new("steps")
            .selected_index(1)
            .items([StepperItem::new().child("Make"), StepperItem::new().child("Set"), StepperItem::new().child("Share")])
            .into_any_element()
    }),
    ("switch", |_, _, _| Switch::new("switch").label("Dark").checked(true).into_any_element()),
    ("tab", |_, _, _| {
        TabBar::new("tabs")
            .selected_index(0)
            .child(Tab::new().label("Page"))
            .child(Tab::new().label("Themes"))
            .child(Tab::new().label("Preferences"))
            .into_any_element()
    }),
    ("tag", |_, _, _| {
        h_flex()
            .gap_2()
            .child(Tag::primary().child("Primary"))
            .child(Tag::success().child("Success"))
            .child(Tag::warning().child("Warning"))
            .child(Tag::danger().child("Danger"))
            .into_any_element()
    }),
];

/// Whether the library page has a sample of `name`.
pub fn has(name: &str) -> bool {
    SAMPLES.iter().any(|&(sampled, _)| sampled == name)
}

/// The sample of `name`, drawn, or `None` when there is none.
pub fn draw(name: &str, kept: &mut Kept, window: &mut Window, cx: &mut App) -> Option<AnyElement> {
    let &(_, draw) = SAMPLES.iter().find(|&&(sampled, _)| sampled == name)?;
    Some(draw(kept, window, cx))
}

// They use the disk or the OS, so they run on the desktop only.
#[cfg(all(test, not(target_family = "wasm")))]
mod tests {
    use super::*;
    use crate::components::library::MODULES;

    /// A sample is of a component the library has, under its name, once.
    #[test]
    fn every_sample_is_of_a_component_the_library_has() {
        for (index, &(name, _)) in SAMPLES.iter().enumerate() {
            assert!(MODULES.iter().any(|&(module, _)| module == name), "{name}: the library has no such module");
            assert!(!SAMPLES[..index].iter().any(|&(earlier, _)| earlier == name), "{name}: two samples");
        }
    }
}
