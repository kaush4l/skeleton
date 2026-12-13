//! The bridge from our look to GPUI: the look kept as one GPUI global, our
//! colours as GPUI's, and the table that copies our tokens into
//! gpui-component's theme, so the library's components follow them too, as
//! they follow its font: the library's root draws every window in it.
//! (The look is read from state in state.rs.)

use gpui::{App, Global, Hsla, px};
use gpui_component::{Theme as LibraryTheme, ThemeColor, ThemeMode};
use skeleton_core::{ColourToken, Look, Rgba, id};

/// Our look as a GPUI global. (A wrapper, because Rust lets a crate add
/// another crate's trait only to a type of its own.)
pub struct CurrentLook(pub Look);

impl Global for CurrentLook {}

/// Copy the picked look into the library's theme; every window repaints.
pub fn apply(cx: &mut App) {
    let look = &cx.global::<CurrentLook>().0;
    // The library and macOS know only light and dark, and so far those are
    // the only variations.
    let mode = if look.base_variation() == "dark" { ThemeMode::Dark } else { ThemeMode::Light };
    let colors: Vec<(Setter, Hsla)> = BRIDGE.iter().map(|&(set, token)| (set, hsla(look.color(token)))).collect();
    // The library's controls follow our corners; their padding stays the library's.
    let (radius, radius_lg) = (px(look.size(id::RADIUS_SM)), px(look.size(id::RADIUS_MD)));
    let font = look.font.clone();
    // Every text's size, app-wide: the library sizes its elements from these.
    let (text, code) = (px(look.size(id::FONT_SIZE_BODY)), px(look.size(id::FONT_SIZE_CODE)));

    // The library loads its own colours for the mode, then ours go on top.
    LibraryTheme::change(mode, None, cx);
    LibraryTheme::update(cx, |theme| {
        for (set, color) in colors {
            set(&mut theme.colors, color);
        }
        theme.radius = radius;
        theme.radius_lg = radius_lg;
        // A browser lists no installed font, so the library's fixed-width
        // pick finds none and asks for one the page cannot load, which
        // stops the app (the Learn page's code spans): there, code is drawn
        // in the app's own font.
        if cfg!(target_family = "wasm") {
            theme.mono_font_family = font.clone().into();
        }
        theme.font_family = font.into();
        theme.font_size = text;
        theme.mono_font_size = code;
    });
}

/// The variation the system shows (`dark` or `light`), which the app
/// takes while the preferences pick none: GPUI reads it, from the
/// desktop's appearance or the browser's `prefers-color-scheme`.
pub fn system_variation(cx: &App) -> Option<&'static str> {
    use gpui::WindowAppearance;
    match cx.window_appearance() {
        WindowAppearance::Dark | WindowAppearance::VibrantDark => Some("dark"),
        WindowAppearance::Light | WindowAppearance::VibrantLight => Some("light"),
    }
}

/// Our colour as GPUI's.
pub fn hsla(color: Rgba) -> Hsla {
    gpui::rgba(color.0).into()
}

/// Writes one of the library's colours.
type Setter = fn(&mut ThemeColor, Hsla);

/// Which library colour each of our tokens paints. Apart from the default
/// theme, this is the one place token names appear; `id::…` is written by
/// the build, so a misspelt name does not compile.
const BRIDGE: &[(Setter, ColourToken)] = &[
    (|c, v| c.background = v, id::COLOR_BACKGROUND_BODY),
    (|c, v| c.foreground = v, id::COLOR_TEXT_PRIMARY),
    (|c, v| c.caret = v, id::COLOR_TEXT_PRIMARY),
    (|c, v| c.border = v, id::COLOR_BORDER),
    (|c, v| c.input = v, id::COLOR_BORDER_CONTROL),
    (|c, v| c.ring = v, id::COLOR_ACCENT),
    (|c, v| c.selection = v, id::COLOR_ACCENT_MUTED),
    (|c, v| c.link = v, id::COLOR_TEXT_ACCENT),
    (|c, v| c.primary = v, id::COLOR_ACCENT),
    (|c, v| c.primary_hover = v, id::COLOR_ACCENT_HOVER),
    (|c, v| c.primary_active = v, id::COLOR_ACCENT_HOVER),
    (|c, v| c.primary_foreground = v, id::COLOR_ON_ACCENT),
    (|c, v| c.button_primary = v, id::COLOR_ACCENT),
    (|c, v| c.button_primary_hover = v, id::COLOR_ACCENT_HOVER),
    (|c, v| c.button_primary_active = v, id::COLOR_ACCENT_HOVER),
    (|c, v| c.button_primary_foreground = v, id::COLOR_ON_ACCENT),
    (|c, v| c.secondary = v, id::COLOR_BACKGROUND_MUTED),
    (|c, v| c.secondary_hover = v, id::COLOR_OVERLAY_HOVER),
    (|c, v| c.secondary_active = v, id::COLOR_ACCENT_MUTED),
    (|c, v| c.secondary_foreground = v, id::COLOR_TEXT_PRIMARY),
    (|c, v| c.muted = v, id::COLOR_BACKGROUND_MUTED),
    (|c, v| c.muted_foreground = v, id::COLOR_TEXT_SECONDARY),
    (|c, v| c.accent = v, id::COLOR_OVERLAY_HOVER),
    (|c, v| c.accent_foreground = v, id::COLOR_TEXT_PRIMARY),
    (|c, v| c.popover = v, id::COLOR_BACKGROUND_SURFACE),
    (|c, v| c.popover_foreground = v, id::COLOR_TEXT_PRIMARY),
    (|c, v| c.success = v, id::COLOR_SUCCESS),
    (|c, v| c.success_foreground = v, id::COLOR_ON_ACCENT),
    (|c, v| c.warning = v, id::COLOR_WARNING),
    (|c, v| c.warning_foreground = v, id::COLOR_ON_ACCENT),
    (|c, v| c.danger = v, id::COLOR_ERROR),
    (|c, v| c.danger_foreground = v, id::COLOR_ON_ACCENT),
    // No token of ours for plain news: it takes the accent.
    (|c, v| c.info = v, id::COLOR_ACCENT),
    (|c, v| c.info_foreground = v, id::COLOR_ON_ACCENT),
    (|c, v| c.progress_bar = v, id::COLOR_ACCENT),
    (|c, v| c.skeleton = v, id::COLOR_BACKGROUND_MUTED),
    (|c, v| c.group_box = v, id::COLOR_CARD),
    (|c, v| c.accordion = v, id::COLOR_CARD),
    (|c, v| c.description_list_label = v, id::COLOR_BACKGROUND_MUTED),
    (|c, v| c.description_list_label_foreground = v, id::COLOR_TEXT_SECONDARY),
    (|c, v| c.tab = v, id::COLOR_CARD),
    (|c, v| c.tab_bar = v, id::COLOR_CARD),
    (|c, v| c.tab_active = v, id::COLOR_ACCENT_MUTED),
    (|c, v| c.tab_foreground = v, id::COLOR_TEXT_SECONDARY),
    (|c, v| c.tab_active_foreground = v, id::COLOR_TEXT_PRIMARY),
    (|c, v| c.slider_bar = v, id::COLOR_ACCENT),
    (|c, v| c.slider_thumb = v, id::COLOR_TEXT_PRIMARY),
    // Off, a switch's track is the colour of what is not in use, never one
    // that could pass for the accent; its knob is what sits on the accent,
    // so it shows on the track on and off.
    (|c, v| c.switch = v, id::COLOR_TEXT_DISABLED),
    (|c, v| c.switch_thumb = v, id::COLOR_ON_ACCENT),
    (|c, v| c.group_box_foreground = v, id::COLOR_TEXT_PRIMARY),
    // No token of ours for a danger button under the pointer: it stays as it is.
    (|c, v| c.button_danger = v, id::COLOR_ERROR),
    (|c, v| c.button_danger_hover = v, id::COLOR_ERROR),
    (|c, v| c.button_danger_active = v, id::COLOR_ERROR),
    (|c, v| c.button_danger_foreground = v, id::COLOR_ON_ACCENT),
];
