//! The stylesheet wickd serves (`/style.css`): the theme tokens, the plain
//! base a skin is drawn on, and wick's own look, each kept to the pages it
//! is for, then minified. Built once when wickd starts.

use wick_core::ThemeName;

/// The stylesheet: the theme tokens as CSS custom properties (light, dark,
/// and the system's choice); then the plain base a skin is drawn on
/// (`base.css`), kept to pages a skin draws (`html[data-skin]`); then
/// wick's own look (`style.css`), whose rules read only the tokens, kept
/// to every other page. So a skin (A145) is never touched by wick's glass,
/// and wick's look never by the base. Built once when wickd starts;
/// comments and runs of spaces are taken out, so a phone downloads less.
pub fn stylesheet() -> String {
    let light = ThemeName::Light.tokens();
    let dark = ThemeName::Dark.tokens();
    format!(
        ":root{{{}{}color-scheme:light}}\n\
@media (prefers-color-scheme: dark){{:root:not([data-theme=light]){{{}color-scheme:dark}}}}\n\
:root[data-theme=dark]{{{}color-scheme:dark}}\n{}\n{}{}",
        light.size.css(),
        light.css(),
        dark.css(),
        dark.css(),
        scoped(&minify(BASE), SKINNED),
        scoped(&minify(STYLE), UNSKINNED),
        learn_style()
    )
}

/// The book's diagram colours (`learn.css`), for pages a skin draws and
/// for wick's own; empty without the Learn add-on, so the base image
/// carries none of it.
fn learn_style() -> String {
    #[cfg(feature = "learn")]
    {
        let learn = minify(include_str!("../learn.css"));
        format!("\n{}\n{}", scoped(&learn, SKINNED), scoped(&learn, UNSKINNED))
    }
    #[cfg(not(feature = "learn"))]
    String::new()
}

/// The Dashboard's own look (`/dash.css`, on `/live` only), scoped and
/// minified like wick's look, so it weighs nothing on the other pages.
pub fn dash_stylesheet() -> String {
    scoped(&minify(DASH), UNSKINNED)
}

/// The Dashboard's look, written to be read: `server/src/dash.css`.
pub(super) const DASH: &str = include_str!("../dash.css");

/// wick's own look, written to be read: `server/src/style.css`.
pub(super) const STYLE: &str = include_str!("../style.css");

/// The plain base the skins were drawn on: `server/src/base.css`.
pub(super) const BASE: &str = include_str!("../base.css");

/// A page a skin draws, and a page it does not (`page` writes `data-skin`,
/// or the class `wick`). Every rule of wick's look starts with the second,
/// so it is short (`.wick`): it comes after the theme's `:root` tokens,
/// so as much weight wins, and it sets none of the night tokens' names.
pub(super) const SKINNED: &str = ":root[data-skin]";
pub(super) const UNSKINNED: &str = ".wick";

/// Every rule of (minified) `css`, kept to pages where `root` holds.
/// `html` and `:root` become `root` itself, and a view transition's parts
/// hang on it; every other selector is looked for inside it. Inside a
/// skin's root through `:where()`, so no rule gets stronger than the skin's
/// files were written against; inside wick's own (`.wick`) plainly: every
/// rule of the look gains the same one class, so their order is as written,
/// and it saves 8 bytes on each of some 800 selectors. `@media`,
/// `@supports` and `@starting-style` are walked into; any other at-rule
/// (`@keyframes`, `@view-transition`) is kept as it is.
pub(super) fn scoped(css: &str, root: &str) -> String {
    let mut out = String::with_capacity(css.len() + css.len() / 2);
    scope_rules(css, root, &mut out);
    out
}

fn scope_rules(css: &str, root: &str, out: &mut String) {
    let mut rest = css;
    while let Some(open) = rest.find('{') {
        let prelude = rest[..open].trim();
        let close = closing(rest, open);
        let body = &rest[open + 1..close];
        if ["@media", "@supports", "@starting-style", "@container"].iter().any(|at| prelude.starts_with(at)) {
            out.push_str(prelude);
            out.push('{');
            scope_rules(body, root, out);
            out.push('}');
        } else if prelude.starts_with('@') {
            out.push_str(&rest[..=close]);
        } else {
            let selectors: Vec<String> = top_level(prelude, ',').into_iter().map(|s| scope_selector(s.trim(), root)).collect();
            out.push_str(&selectors.join(","));
            out.push('{');
            out.push_str(body);
            out.push('}');
        }
        rest = &rest[(close + 1).min(rest.len())..];
    }
}

/// Where the block opened at `open` closes (the end, if it never does).
pub(super) fn closing(css: &str, open: usize) -> usize {
    let mut depth = 0;
    for (index, c) in css[open..].char_indices() {
        match c {
            '{' => depth += 1,
            '}' => {
                depth -= 1;
                if depth == 0 {
                    return open + index;
                }
            }
            _ => {}
        }
    }
    css.len().saturating_sub(1)
}

/// `text` cut at each `cut` that is not inside brackets.
pub(super) fn top_level(text: &str, cut: char) -> Vec<&str> {
    let (mut parts, mut depth, mut start) = (Vec::new(), 0i32, 0);
    for (index, c) in text.char_indices() {
        match c {
            '(' | '[' => depth += 1,
            ')' | ']' => depth -= 1,
            c if c == cut && depth == 0 => {
                parts.push(&text[start..index]);
                start = index + c.len_utf8();
            }
            _ => {}
        }
    }
    parts.push(&text[start..]);
    parts
}

pub(super) fn scope_selector(selector: &str, root: &str) -> String {
    let is_word_end = |rest: &str| rest.chars().next().is_none_or(|c| !(c.is_ascii_alphanumeric() || c == '-' || c == '_'));
    if let Some(rest) = selector.strip_prefix(":root").filter(|rest| is_word_end(rest)) {
        format!("{root}{rest}")
    } else if let Some(rest) = selector.strip_prefix("html").filter(|rest| is_word_end(rest)) {
        format!("{root}{rest}")
    } else if selector.starts_with("::view-transition") {
        format!("{root}{selector}")
    } else if root == UNSKINNED {
        format!("{root} {selector}")
    } else {
        format!(":where({root}) {selector}")
    }
}

/// Take out comments and runs of white space. Strings in the stylesheet
/// hold no `/*` and no run of spaces that matters.
pub(super) fn minify(css: &str) -> String {
    let mut out = String::with_capacity(css.len());
    let mut rest = css;
    while let Some(start) = rest.find("/*") {
        out.push_str(&rest[..start]);
        rest = rest[start + 2..].find("*/").map_or("", |end| &rest[start + 2 + end + 2..]);
    }
    out.push_str(rest);
    let mut tight = String::with_capacity(out.len());
    let mut space = false;
    for c in out.chars() {
        if c.is_whitespace() {
            space = true;
            continue;
        }
        if space && !tight.is_empty() && !"{};,>".contains(c) && !tight.ends_with(['{', '}', ';', ',', '>']) {
            tight.push(' ');
        }
        space = false;
        tight.push(c);
    }
    tight
}
