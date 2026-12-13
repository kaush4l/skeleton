//! The book's diagrams, safely (Learn add-on only): a ```svg block of a
//! chapter becomes a drawing only when every element and attribute is on a
//! short allowlist (shapes and text, no links, no scripts, no style), and
//! colours come from classes the stylesheet maps to theme tokens. Anything
//! else is refused and the block shows as code, so a mistake is visible.
//!
//! Expert terms: an allowlist sanitizer; the tag is parsed and written
//! again from its parts, so nothing outside the list can pass through.

/// Elements a diagram may use.
const ELEMENTS: &[&str] =
    &["svg", "g", "rect", "circle", "ellipse", "line", "polyline", "polygon", "path", "text", "tspan", "title", "defs", "marker"];

/// Attributes a diagram may use; `fill` and `stroke` only as `none` or
/// `currentColor`, `marker-*` only as `url(#id)`.
const ATTRIBUTES: &[&str] = &[
    "class",
    "viewBox",
    "role",
    "aria-label",
    "x",
    "y",
    "x1",
    "y1",
    "x2",
    "y2",
    "cx",
    "cy",
    "r",
    "rx",
    "ry",
    "width",
    "height",
    "d",
    "points",
    "text-anchor",
    "dominant-baseline",
    "transform",
    "id",
    "marker-end",
    "marker-start",
    "refX",
    "refY",
    "markerWidth",
    "markerHeight",
    "orient",
    "stroke-width",
    "stroke-dasharray",
    "font-size",
    "font-weight",
    "fill",
    "stroke",
];

/// The drawing written again from allowed parts, or `None` when any part
/// is not allowed (the caller then shows the block as code).
pub fn safe_svg(source: &str) -> Option<String> {
    let source = source.trim();
    if !source.starts_with("<svg") || !source.ends_with("</svg>") {
        return None;
    }
    let mut out = String::with_capacity(source.len());
    let mut rest = source;
    while let Some(open) = rest.find('<') {
        out.push_str(&safe_text(&rest[..open])?);
        let close = open + rest[open..].find('>')?;
        out.push_str(&safe_tag(&rest[open + 1..close])?);
        rest = &rest[close + 1..];
    }
    out.push_str(&safe_text(rest)?);
    Some(out)
}

/// Text between tags: no `&` except the three plain entities.
fn safe_text(text: &str) -> Option<String> {
    let mut rest = text;
    while let Some(at) = rest.find('&') {
        let entity = ["&amp;", "&lt;", "&gt;"].iter().find(|e| rest[at..].starts_with(*e))?;
        rest = &rest[at + entity.len()..];
    }
    Some(text.to_string())
}

/// One tag's inside (between `<` and `>`), written again: `/name`, or
/// `name attr="value" ...` with an optional closing `/`.
fn safe_tag(inside: &str) -> Option<String> {
    if let Some(name) = inside.strip_prefix('/') {
        let name = name.trim();
        return ELEMENTS.contains(&name).then(|| format!("</{name}>"));
    }
    let (inside, self_closing) = match inside.trim_end().strip_suffix('/') {
        Some(body) => (body, true),
        None => (inside, false),
    };
    let name_end = inside.find(char::is_whitespace).unwrap_or(inside.len());
    let name = &inside[..name_end];
    if !ELEMENTS.contains(&name) {
        return None;
    }
    let mut out = format!("<{name}");
    let mut rest = inside[name_end..].trim_start();
    while !rest.is_empty() {
        let eq = rest.find("=\"")?;
        let key = rest[..eq].trim();
        let value_end = eq + 2 + rest[eq + 2..].find('"')?;
        let value = &rest[eq + 2..value_end];
        if !safe_attribute(key, value) {
            return None;
        }
        out.push_str(&format!(" {key}=\"{value}\""));
        rest = rest[value_end + 1..].trim_start();
    }
    if name == "svg" {
        out.push_str(" focusable=\"false\"");
    }
    out.push_str(if self_closing { "/>" } else { ">" });
    Some(out)
}

/// Whether one attribute and its value are allowed.
fn safe_attribute(key: &str, value: &str) -> bool {
    if !ATTRIBUTES.contains(&key) || value.contains(['<', '>', '&', '\\']) {
        return false;
    }
    match key {
        "fill" | "stroke" => value == "none" || value == "currentColor",
        "marker-end" | "marker-start" => value
            .strip_prefix("url(#")
            .and_then(|v| v.strip_suffix(')'))
            .is_some_and(|id| id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')),
        "class" => value.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-' || c == ' '),
        "id" => value.chars().all(|c| c.is_ascii_alphanumeric() || c == '-'),
        "aria-label" => !value.to_ascii_lowercase().contains("url("),
        _ => value.chars().all(|c| c.is_ascii_alphanumeric() || " .,-()%".contains(c)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_plain_drawing_passes_and_is_written_again() {
        let drawing = "<svg class=\"diagram\" viewBox=\"0 0 10 10\" role=\"img\" aria-label=\"A box, then a line\"><rect class=\"dg-box\" x=\"1\" y=\"1\" width=\"8\" height=\"8\" rx=\"2\"/><text class=\"dg-text\" x=\"5\" y=\"5\">A &amp; B</text></svg>";
        let out = safe_svg(drawing).unwrap_or_default();
        assert!(out.starts_with("<svg class=\"diagram\"") && out.contains("focusable=\"false\"") && out.contains("A &amp; B"), "{out}");
    }

    #[test]
    fn scripts_links_styles_and_colours_are_refused() {
        for bad in [
            "<svg><script>alert(1)</script></svg>",
            "<svg onload=\"x()\"></svg>",
            "<svg><a href=\"https://example.org\">x</a></svg>",
            "<svg style=\"fill:red\"></svg>",
            "<svg><rect fill=\"red\"/></svg>",
            "<svg><rect fill=\"url(#x)\"/></svg>",
            "<svg><line marker-end=\"url(https://x)\"/></svg>",
            "<svg><!-- a comment --></svg>",
            "<svg><text>&#x3c;</text></svg>",
            "<svg><use x=\"1\"/></svg>",
            "<svg><rect x='1'/></svg>",
            "not a drawing",
        ] {
            assert!(safe_svg(bad).is_none(), "{bad}");
        }
    }
}
