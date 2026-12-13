//! What the frame shows of the app's own, before what a page puts in a
//! region: `- shows:` in `ui/layout.md` (or the shown theme's own
//! `layout.md`). `pages` is the list of pages, `themes` a dropdown of the
//! themes, `variations` the shown theme's variations as one segmented
//! control. A pick calls `set_preferences`, as a button on a page does, so
//! the choice is kept and every reload shows it: the page list is how a
//! page is opened, with no flag.

use std::sync::Arc;

use gpui::prelude::FluentBuilder as _;
use gpui::{AnyElement, App, IntoElement, ParentElement, SharedString, Styled, div, px};
use gpui_component::Selectable as _;
use gpui_component::button::{Button, ButtonGroup, ButtonVariants as _};
use gpui_component::menu::{DropdownMenu as _, PopupMenuItem};
use gpui_component::{Sizable as _, h_flex, v_flex};
use skeleton_core::ui::{Area, Call, Given, SOURCES};

use crate::bridge::CurrentLook;
use crate::components::Kept;
use crate::view::{CurrentSource, Probe};

/// The page shown first in the list: the main one.
const FIRST: &str = "home";

/// Draw each of `shows`, in order. `across`: the region lays them side by
/// side (the header, the footer, or a column folded into the content).
/// While `skeleton --check` lays the page out, each records its box as
/// `frame/<what>`, so the check sees these too.
pub fn draw(area: &Area, across: bool, kept: &Kept, cx: &App) -> Vec<AnyElement> {
    area.shows
        .iter()
        .map(|shown| {
            let drawn = match *shown {
                "pages" => pages(area.pages, across, kept, cx),
                "themes" => themes(kept, cx),
                _ => variations(kept, cx),
            };
            let probe = cx.has_global::<Probe>().then(|| {
                let id = format!("frame/{shown}");
                gpui::canvas(move |bounds, _, cx| cx.global_mut::<Probe>().boxes.push((id, bounds)), |_, _, _, _| {}).absolute().inset_0()
            });
            div().relative().when(!across, |whole| whole.w_full()).child(drawn).children(probe).into_any_element()
        })
        .collect()
}

/// A name as the person reads it: `showcase` is Showcase.
fn title(name: &str) -> SharedString {
    let mut letters = name.chars();
    letters.next().map(|first| first.to_uppercase().chain(letters).collect::<String>()).unwrap_or_default().into()
}

/// The call that picks `value` for the preference `name`.
fn pick(name: &'static str, value: &str) -> Call {
    Call { tool: "set_preferences", with: Arc::from([(name, Given::Words(value.into()))]) }
}

/// The pages `listed` names, in its order, with its words; with none
/// listed, every page by its name, home first. The shown one marked. Down
/// a column; across, as a row of tabs, when the column is folded into the
/// content.
fn pages(listed: &[(&str, &str)], across: bool, kept: &Kept, cx: &App) -> AnyElement {
    let shown = cx.global::<CurrentSource>().0.name;
    let named: Vec<(&str, SharedString)> = match listed {
        [] => {
            let mut names: Vec<&str> = SOURCES.iter().map(|source| source.name).collect();
            names.sort_by_key(|name| (*name != FIRST, *name));
            names.into_iter().map(|name| (name, title(name))).collect()
        }
        listed => listed.iter().map(|&(name, words)| (name, SharedString::from(words))).collect(),
    };
    let buttons = named.into_iter().map(|(name, words)| {
        let kept = kept.clone();
        let call = pick("page", name);
        Button::new(SharedString::from(format!("page-{name}")))
            .label(words)
            .ghost()
            .selected(name == shown)
            .when(!across, |button| button.w_full().justify_start())
            .on_click(move |_, window, cx| crate::press(call.clone(), &kept, window, cx))
    });
    match across {
        true => h_flex().flex_wrap().gap(px(4.)).children(buttons).into_any_element(),
        false => v_flex().w_full().gap(px(4.)).children(buttons).into_any_element(),
    }
}

/// The shown theme's name; a click drops down every theme, the shown one
/// checked.
fn themes(kept: &Kept, cx: &App) -> AnyElement {
    let look = &cx.global::<CurrentLook>().0;
    let shown = look.current().name.clone();
    let names: Vec<String> = look.themes.iter().map(|theme| theme.name.clone()).collect();
    let kept = kept.clone();
    Button::new("themes")
        .label(shown.clone())
        .dropdown_caret(true)
        .small()
        .dropdown_menu(move |menu, _, _| {
            names.iter().fold(menu, |menu, name| {
                let (kept, call) = (kept.clone(), pick("theme", name));
                menu.item(
                    PopupMenuItem::new(name.clone())
                        .checked(*name == shown)
                        .on_click(move |_, window, cx| crate::press(call.clone(), &kept, window, cx)),
                )
            })
        })
        .into_any_element()
}

/// The shown theme's variations, side by side, the shown one selected:
/// light and dark, then the theme's own.
fn variations(kept: &Kept, cx: &App) -> AnyElement {
    let look = &cx.global::<CurrentLook>().0;
    let names: Vec<String> = look.current().variations().iter().map(|name| name.to_string()).collect();
    let shown = look.variation;
    let buttons = names
        .iter()
        .enumerate()
        .map(|(index, name)| Button::new(SharedString::from(format!("variation-{name}"))).label(title(name)).selected(index == shown));
    let kept = kept.clone();
    ButtonGroup::new("variations")
        .small()
        .outline()
        .children(buttons)
        .on_click(move |picked: &Vec<usize>, window, cx| {
            let Some(name) = picked.first().and_then(|index| names.get(*index)) else { return };
            crate::press(pick("variation", name), &kept, window, cx);
        })
        .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_reads_with_a_capital() {
        assert_eq!(title("showcase"), "Showcase");
        assert_eq!(title("midnight"), "Midnight");
        assert_eq!(title(""), "");
    }

    /// A pick is a call the tool takes: `set_preferences` with one value.
    #[test]
    fn a_pick_calls_set_preferences() {
        let call = pick("page", "gallery");
        assert_eq!(call.tool, "set_preferences");
        assert_eq!(&*call.with, [("page", Given::Words("gallery".into()))]);
    }
}
