//! Writes the reference: every key and value a file in `ui/` may use, in one
//! Markdown document (`docs/ui/reference.md`). The build writes it from the
//! same files it checks, so it says exactly what the build takes; nobody
//! edits it by hand.
//!
//! In order: how a line reads, the root (tokens and the frame), then each
//! element, object, component and page. Each element's example is its first
//! use in the gallery, which the build has checked.

use std::fmt::Write as _;

use super::check::{Component, Contract, Holds, Inside, Kind, Object, Placed};
use super::layout::Area;

/// One token of the default theme: its name, what it is for, and its value
/// in the first variation.
pub type Token = (String, String, String);

/// Everything the reference covers.
pub struct Parts<'a> {
    pub tokens: &'a [Token],
    pub areas: &'a [Area],
    pub contracts: &'a [Contract],
    pub objects: &'a [Object],
    pub components: &'a [Component],
    pub pages: &'a [(String, Vec<Placed>)],
    /// The gallery page's text: where the examples come from.
    pub gallery: &'a str,
}

const GRAMMAR: &str = "\
| Written | Means |
|---|---|
| `- button: Save` | an element, its first value given on its own line |
| `- button.quiet.small: Save` | the element, its look, its size (path = name) |
| indented `- call: save-data` | the element's other values, by name |
| indented `- label: Hi` under one that holds | what it holds: elements, or its parts |
| `- project-card: {data.projects}` | on a page: one component per record kept in `projects` |
| indented `- only: group internet` under it | only the records whose `group` is `internet` |
| `- progress: {level}` | in a component: a number taken from the record's words (0 when they are not one) |
| `{title}` | in a component: the record's value; left out when blank |
| `{typed.title}` | in a press: what is typed in the input `called: title` |
| `{id}` | in a component's press: the record's id |

A file never sets a colour, a size or a corner: those are the root's (tokens,
frame). A difference needs a name: a new look in the element's file, which
every page then has.
";

/// The reference document.
pub fn reference(parts: &Parts) -> String {
    let mut out = String::from(
        "# The UI reference\n\n\
         Written by `crates/core/build.rs` from `themes/default/theme.toml` and the\n\
         files in `ui/`, at every build. Edit those, not this.\n\n\
         The four layers, each using only the one above it:\n\n\
         | Layer | Where | Says |\n|---|---|---|\n\
         | Root | `themes/`, `ui/layout.md` | values for the whole app: colours, sizes, type; the frame |\n\
         | Elements | `ui/elements/` | what exists, the keys it takes, its looks and sizes |\n\
         | Objects + components | `ui/objects/`, `ui/components/` | what the server keeps; which elements show one |\n\
         | Pages | `ui/pages/` | what goes in which region, in order |\n\n\
         ## How a line reads\n\n",
    );
    out.push_str(GRAMMAR);
    root(&mut out, parts);
    elements(&mut out, parts);
    objects(&mut out, parts);
    components(&mut out, parts);
    pages(&mut out, parts);
    out
}

fn root(out: &mut String, parts: &Parts) {
    out.push_str("\n## Root: tokens\n\nIn `themes/default/theme.toml`; every theme sets only what it changes. The\napp applies them to everything at once (`bridge.rs`). The font family is a\npreference (`set-preferences`, `font`), not a token: it is the person's.\n\n| Token | For | Default (light) |\n|---|---|---|\n");
    for (name, about, value) in parts.tokens {
        writeln!(out, "| `{name}` | {about} | `{value}` |").unwrap();
    }
    out.push_str("\n## Root: the frame (`ui/layout.md`)\n\nOne section per region. Rows say `height`; columns say `width`, and may say\n`min`, `max` (px; left out, the width), `resizable` and `overlay` (`yes` or\n`no`: floats over the content at its edge, instead of beside it); the\ncontent may say `min`. Any region but the content may say `shows`: what of\nthe app's own it shows before what a page puts there (`pages`: the list of\npages, a click opens one; `themes`: a dropdown of the themes; `variations`:\nthe shown theme's variations, one picked), or `nothing`; and `pages`: which\npages its list names, in order (`home as Dashboard, status`; left out, every\npage, by its name).\n\nA narrow window needs no rule of its own: the content keeps its `min`; the\nend column narrows towards its `min`, then the start; still short, the end\nfolds into the content (after it), then the start (before it). Inside, each\nelement fills the width it is given, and a row wraps what does not fit. A\nrow's `height` is its least: when what it holds wraps, it grows.\n\n| Region | Size | Min | Max | Resizable | Overlay | Shows |\n|---|---|---|---|---|---|---|\n");
    for area in parts.areas {
        let yes = |on: bool| if on { "yes" } else { "no" };
        let row = match area.region.as_str() {
            // A row is only as tall as it says; the content takes the rest.
            "header" | "footer" => format!("{} | — | — | — | —", area.size),
            "content" => format!("the rest | {} | — | — | —", area.min),
            _ => format!("{} | {} | {} | {} | {}", area.size, area.min, area.max, yes(area.resizable), yes(area.overlay)),
        };
        let shows = if area.shows.is_empty() { "—".to_string() } else { area.shows.join(", ") };
        writeln!(out, "| `{}` | {row} | {shows} |", area.region).unwrap();
    }
}

fn elements(out: &mut String, parts: &Parts) {
    writeln!(out, "\n## Elements ({})\n\nEach is one file in `ui/elements/`, drawn by the library. The first value is\nthe words on the element's own line; the rest go inside it, by name. The\nfirst look and size are the ones it has when none is asked for.", parts.contracts.len()).unwrap();
    for contract in parts.contracts {
        writeln!(out, "\n### {}\n\n{}\n", contract.name, contract.about).unwrap();
        if !contract.data.is_empty() {
            out.push_str("| Key | Takes |\n|---|---|\n");
            for (index, datum) in contract.data.iter().enumerate() {
                let own = if index == 0 { " (on its own line)" } else { "" };
                writeln!(out, "| `{}` | {}{own} |", datum.name, kind(datum.kind)).unwrap();
            }
            out.push('\n');
        }
        let listed = |names: &[String]| {
            names
                .iter()
                .enumerate()
                .map(|(index, name)| if index == 0 { format!("`{name}` (default)") } else { format!("`{name}`") })
                .collect::<Vec<_>>()
                .join(", ")
        };
        let mut facts = Vec::new();
        if !contract.looks.is_empty() {
            facts.push(format!("Looks: {}", listed(&contract.looks)));
        }
        if !contract.sizes.is_empty() {
            facts.push(format!("Sizes: {}", listed(&contract.sizes)));
        }
        facts.push(format!("Holds: {}", holds(&contract.holds)));
        writeln!(out, "{}", facts.join(" · ")).unwrap();
        if let Some(example) = example(parts.gallery, &contract.name) {
            writeln!(out, "\n```markdown\n{example}```").unwrap();
        }
    }
}

fn objects(out: &mut String, parts: &Parts) {
    out.push_str("\n## Objects\n\nWhat the server keeps, one file each in `ui/objects/`: `## values` (each\n`text`, `text, optional` or `list`, commas between), then `## place`, where\nthey are kept. Every record also has an `id`. A place marked `- live: yes`\nis filled by the app while it runs (`live.rs`) and never saved; the rest\nship from `ui/data/<place>/` and are saved by `save-data`. A place may say\n`- from: <route> <part>`: where a running app fills it from when another\nprogram keeps it (the router's server, `store/remote.rs`); then what ships\nis what shows when the app is not connected.\n");
    for object in parts.objects {
        let live = if object.live { ", live" } else { "" };
        let from = object.from.as_deref().map(|from| format!(", from `{from}`")).unwrap_or_default();
        writeln!(out, "\n### {} (place `{}`{live}{from})\n\n{}\n\n| Value | Kind |\n|---|---|", object.name, object.place, object.about)
            .unwrap();
        for (name, value) in &object.values {
            writeln!(out, "| `{name}` | {} |", value.written()).unwrap();
        }
    }
}

fn components(out: &mut String, parts: &Parts) {
    out.push_str("\n## Components\n\nElements that show one object, one file each in `ui/components/`:\n`## object`, then `## elements`, which use the object's values in braces.\nA page shows one per record: `- some-card: {data.place}`.\n\n| Component | Shows |\n|---|---|\n");
    for component in parts.components {
        writeln!(out, "| `{}` | `{}` |", component.name, component.object).unwrap();
    }
}

fn pages(out: &mut String, parts: &Parts) {
    out.push_str("\n## Pages\n\nOne file each in `ui/pages/`: a section per region (`header`, `start`,\n`content`, `end`, `footer`), its lines in order. `home` opens first;\n`skeleton --page <name>` opens another.\n\n| Page | Regions |\n|---|---|\n");
    for (name, placed) in parts.pages {
        let mut regions: Vec<&str> = Vec::new();
        for one in placed {
            if !regions.contains(&one.region.as_str()) {
                regions.push(&one.region);
            }
        }
        writeln!(out, "| `{name}` | {} |", regions.join(", ")).unwrap();
    }
}

fn kind(kind: Kind) -> &'static str {
    match kind {
        Kind::Text => "text",
        Kind::OptionalText => "text, optional",
        Kind::Number => "number",
        Kind::YesNo => "yes or no",
        Kind::Tool => "tool: the lines inside are what it is called with",
    }
}

fn holds(holds: &Holds) -> String {
    match holds {
        Holds::Nothing => "nothing".to_string(),
        Holds::Elements => "any elements".to_string(),
        Holds::Parts { part, inside } => {
            let inside = match inside {
                Inside::Nothing => "its words",
                Inside::Elements => "its words, then elements inside",
                Inside::Tool => "its words, then a `call` inside",
            };
            format!("`{part}` parts: {inside}")
        }
    }
}

/// The first line in `gallery` that uses the element `name`, with what is
/// inside it, moved to the left edge.
fn example(gallery: &str, name: &str) -> Option<String> {
    let lines: Vec<&str> = gallery.lines().collect();
    let uses = |line: &str| {
        let Some(key) = line.trim_start().strip_prefix("- ") else { return false };
        let path = key.split(':').next().unwrap_or_default();
        path.split('.').next() == Some(name)
    };
    let start = lines.iter().position(|line| uses(line))?;
    let indent = |line: &str| line.len() - line.trim_start().len();
    let first = indent(lines[start]);
    let mut example = String::new();
    for line in std::iter::once(lines[start])
        .chain(lines[start + 1..].iter().copied().take_while(|line| !line.trim().is_empty() && indent(line) > first))
    {
        writeln!(example, "{}", &line[first..]).unwrap();
    }
    Some(example)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_example_is_the_first_use_with_what_it_holds() {
        let gallery = "## content\n- card: x\n  - button.quiet: Go\n    - call: save\n  - tag: T\n- button: Later\n";
        assert_eq!(example(gallery, "button").unwrap(), "- button.quiet: Go\n  - call: save\n");
        assert_eq!(example(gallery, "card").unwrap(), "- card: x\n  - button.quiet: Go\n    - call: save\n  - tag: T\n");
        assert_eq!(example(gallery, "dialog"), None);
    }

    #[test]
    fn the_reference_lists_every_part() {
        let button = super::super::check::contract(
            "button.md",
            "button",
            "Does one thing.\n## data\n- label: text\n- call: tool\n## looks\n- primary\n- quiet\n## sizes\n- medium\n- small\n",
        )
        .unwrap();
        let tokens = [("color-accent".to_string(), "Primary buttons".to_string(), "#0A84FF".to_string())];
        let areas = [Area {
            region: "start".into(),
            size: 240.,
            min: 160.,
            max: 400.,
            resizable: true,
            overlay: false,
            shows: Vec::new(),
            pages: Vec::new(),
        }];
        let text = reference(&Parts {
            tokens: &tokens,
            areas: &areas,
            contracts: &[button],
            objects: &[],
            components: &[],
            pages: &[],
            gallery: "- button: Go\n",
        });
        for expected in [
            "| `color-accent` | Primary buttons | `#0A84FF` |",
            "| `start` | 240 | 160 | 400 | yes | no |",
            "### button\n\nDoes one thing.\n\n| Key | Takes |\n|---|---|\n| `label` | text (on its own line) |\n| `call` | tool: the lines inside are what it is called with |",
            "Looks: `primary` (default), `quiet` · Sizes: `medium` (default), `small` · Holds: nothing",
            "```markdown\n- button: Go\n```",
        ] {
            assert!(text.contains(expected), "{expected}\nnot in\n{text}");
        }
    }
}
