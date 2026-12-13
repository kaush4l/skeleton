//! Checks `ui/layout.md`, the frame every page sits in, and writes it as
//! Rust. The build runs this (build.rs) beside `check`: text in, Rust or a
//! list of problems out.
//!
//! The file has one section per region, in any order, each once. A row
//! (`header`, `footer`) says how tall it is; a column (`start`, `end`) how
//! wide, how narrow and wide the person may make it, whether they may, and
//! whether it floats over the content instead of taking room beside it;
//! the content, how narrow it may get. Sizes are px, as in a theme: the
//! frame is the app's, like its colours, so pages never say them.
//!
//! ```markdown
//! ## start
//! - width: 240
//! - pages: home as Dashboard, status, learn
//! - min: 160
//! - max: 420
//! - resizable: yes
//! ```

use std::fmt::Write as _;

use super::check::REGIONS;
use super::outline::{self, Line};

/// How one region is laid out.
#[derive(Clone, Debug, PartialEq)]
pub struct Area {
    pub region: String,
    /// A row's height or a column's width; the content's is 0 (the rest).
    pub size: f32,
    pub min: f32,
    pub max: f32,
    pub resizable: bool,
    pub overlay: bool,
    /// What of the app's own the region shows, before what a page puts
    /// there: `pages`, `themes`, `variations` (`SHOWS`).
    pub shows: Vec<String>,
    /// Which pages its list of pages names, in order, each with the words
    /// it shows (`- pages: home as Dashboard, status`); empty: every page,
    /// by its name. A page left out is still a page, only not listed.
    pub pages: Vec<(String, String)>,
}

/// What a region may show of the app's own: the list of pages, a dropdown
/// of the themes, the shown theme's variations.
pub const SHOWS: [&str; 3] = ["pages", "themes", "variations"];

/// What each kind of region may say, and what it must.
fn keys(region: &str) -> (&'static [&'static str], &'static str) {
    match region {
        "header" | "footer" => (&["height", "shows", "pages"], "height"),
        "content" => (&["min"], ""),
        _ => (&["width", "min", "max", "resizable", "overlay", "shows", "pages"], "width"),
    }
}

/// Read the frame from `ui/layout.md`: one area per region, in the order
/// `REGIONS` lists them.
pub fn layout(file: &str, text: &str) -> Result<Vec<Area>, Vec<String>> {
    let outline = outline::read(text);
    let mut problems: Vec<String> = outline.problems.iter().map(|(number, problem)| format!("{file}, line {number}: {problem}")).collect();
    let mut add = |number: usize, problem: String| problems.push(format!("{file}, line {number}: {problem}"));
    if outline.about.is_empty() {
        add(1, "say what it is, in words, first".to_string());
    }
    let mut areas: Vec<Area> = Vec::new();
    for section in &outline.sections {
        let region = section.name.as_str();
        if !REGIONS.contains(&region) {
            add(section.number, format!("`## {region}`: not a region ({})", REGIONS.join(", ")));
            continue;
        }
        if areas.iter().any(|area| area.region == region) {
            add(section.number, format!("`## {region}` is here twice"));
            continue;
        }
        let (allowed, needed) = keys(region);
        let mut area = Area {
            region: region.to_string(),
            size: 0.,
            min: 0.,
            max: 0.,
            resizable: false,
            overlay: false,
            shows: Vec::new(),
            pages: Vec::new(),
        };
        let (mut min, mut max) = (None, None);
        let mut seen: Vec<&str> = Vec::new();
        for line in &section.lines {
            if !allowed.contains(&line.key.as_str()) {
                add(line.number, format!("`{}`: {region} says only {}", line.key, allowed.join(", ")));
                continue;
            }
            if seen.contains(&line.key.as_str()) {
                add(line.number, format!("`{}` is here twice", line.key));
            }
            seen.push(&line.key);
            if let Some(inner) = line.inside.first() {
                add(inner.number, "nothing sits inside a line here".to_string());
            }
            match line.key.as_str() {
                "resizable" | "overlay" => match yes_or_no(line) {
                    Ok(yes) if line.key == "resizable" => area.resizable = yes,
                    Ok(yes) => area.overlay = yes,
                    Err(problem) => add(line.number, problem),
                },
                "shows" => match shows(line) {
                    Ok(shown) => area.shows = shown,
                    Err(problem) => add(line.number, problem),
                },
                "pages" => match pages(line) {
                    Ok(listed) => area.pages = listed,
                    Err(problem) => add(line.number, problem),
                },
                key => match px(line) {
                    Ok(size) if key == "min" => min = Some(size),
                    Ok(size) if key == "max" => max = Some(size),
                    Ok(size) => area.size = size,
                    Err(problem) => add(line.number, problem),
                },
            }
        }
        if !needed.is_empty() && !seen.contains(&needed) {
            add(section.number, format!("`## {region}` needs `- {needed}: ...`"));
        }
        // Left out, a column keeps its width: min and max are the width.
        area.min = min.unwrap_or(if region == "content" { 0. } else { area.size });
        area.max = max.unwrap_or(area.size);
        for problem in bounds(&area) {
            add(section.number, problem);
        }
        areas.push(area);
    }
    for region in REGIONS {
        if !areas.iter().any(|area| area.region == region) && problems.is_empty() {
            problems.push(format!("{file}: `## {region}` is missing; every region is laid out"));
        }
    }
    areas.sort_by_key(|area| REGIONS.iter().position(|region| *region == area.region));
    if problems.is_empty() { Ok(areas) } else { Err(problems) }
}

/// What must hold of an area however it was written: a column starts
/// inside its bounds, an overlay is not resizable, a resizable one can move.
fn bounds(area: &Area) -> Vec<String> {
    let region = &area.region;
    let mut problems = Vec::new();
    if region != "content" && !(area.min <= area.size && area.size <= area.max) {
        problems.push(format!("`## {region}`: min {} ≤ width {} ≤ max {}, so it starts inside its bounds", area.min, area.size, area.max));
    }
    if area.resizable && area.overlay {
        problems.push(format!("`## {region}`: an overlay floats at its width, so it is not also resizable"));
    }
    if area.resizable && area.min == area.max {
        problems.push(format!("`## {region}`: resizable, so give a `min` and a `max` apart"));
    }
    problems
}

/// A theme's frame (`themes/<name>/layout.md`): `base` (`ui/layout.md`'s),
/// changed only where the file says. Every section is optional, and every
/// key in it. A column the theme makes not resizable, and whose `min` and
/// `max` it leaves out, is fixed at its width. The result is checked as
/// `ui/layout.md` is.
pub fn over(file: &str, text: &str, base: &[Area]) -> Result<Vec<Area>, Vec<String>> {
    let outline = outline::read(text);
    let mut problems: Vec<String> = outline.problems.iter().map(|(number, problem)| format!("{file}, line {number}: {problem}")).collect();
    let mut add = |number: usize, problem: String| problems.push(format!("{file}, line {number}: {problem}"));
    if outline.about.is_empty() {
        add(1, "say what it is, in words, first".to_string());
    }
    let mut areas = base.to_vec();
    let mut seen_regions: Vec<&str> = Vec::new();
    for section in &outline.sections {
        let region = section.name.as_str();
        let Some(area) = areas.iter_mut().find(|area| area.region == region) else {
            add(section.number, format!("`## {region}`: not a region ({})", REGIONS.join(", ")));
            continue;
        };
        if seen_regions.contains(&region) {
            add(section.number, format!("`## {region}` is here twice"));
            continue;
        }
        seen_regions.push(region);
        let (allowed, _) = keys(region);
        let mut seen: Vec<&str> = Vec::new();
        for line in &section.lines {
            if !allowed.contains(&line.key.as_str()) {
                add(line.number, format!("`{}`: {region} says only {}", line.key, allowed.join(", ")));
                continue;
            }
            if seen.contains(&line.key.as_str()) {
                add(line.number, format!("`{}` is here twice", line.key));
            }
            seen.push(&line.key);
            match line.key.as_str() {
                "resizable" | "overlay" => match yes_or_no(line) {
                    Ok(yes) if line.key == "resizable" => area.resizable = yes,
                    Ok(yes) => area.overlay = yes,
                    Err(problem) => add(line.number, problem),
                },
                "shows" => match shows(line) {
                    Ok(shown) => area.shows = shown,
                    Err(problem) => add(line.number, problem),
                },
                "pages" => match pages(line) {
                    Ok(listed) => area.pages = listed,
                    Err(problem) => add(line.number, problem),
                },
                key => match px(line) {
                    Ok(size) if key == "min" => area.min = size,
                    Ok(size) if key == "max" => area.max = size,
                    Ok(size) => area.size = size,
                    Err(problem) => add(line.number, problem),
                },
            }
        }
        let bounded = seen.contains(&"min") || seen.contains(&"max");
        if region != "content" && !area.resizable && !bounded {
            (area.min, area.max) = (area.size, area.size);
        }
        for problem in bounds(area) {
            add(section.number, problem);
        }
    }
    if problems.is_empty() { Ok(areas) } else { Err(problems) }
}

/// A size in px: a number, 0 or more, at most 4000.
fn px(line: &Line) -> Result<f32, String> {
    let written = line.value.as_deref().unwrap_or_default();
    match written.parse::<f32>() {
        Ok(size) if (0. ..=4000.).contains(&size) => Ok(size),
        _ => Err(format!("`{}: {written}`: a size in px, a number from 0 to 4000", line.key)),
    }
}

/// What a region shows of the app's own: some of `SHOWS`, each once, in
/// the order written; `nothing` for none.
fn shows(line: &Line) -> Result<Vec<String>, String> {
    let written = line.value.as_deref().unwrap_or_default();
    if written == "nothing" {
        return Ok(Vec::new());
    }
    let mut shown: Vec<String> = Vec::new();
    for one in written.split(',').map(str::trim) {
        if !SHOWS.contains(&one) {
            return Err(format!("`shows: {written}`: `{one}` is not something the app shows ({}, or nothing)", SHOWS.join(", ")));
        }
        if shown.iter().any(|known| known == one) {
            return Err(format!("`shows: {written}`: `{one}` twice"));
        }
        shown.push(one.to_string());
    }
    Ok(shown)
}

/// The pages a list of pages names, in order: `home as Dashboard` shows
/// the page `home` as "Dashboard"; `status` alone shows it as "Status".
/// Whether each is a page the build checks, once it has read the pages.
fn pages(line: &Line) -> Result<Vec<(String, String)>, String> {
    let written = line.value.as_deref().unwrap_or_default();
    let mut listed: Vec<(String, String)> = Vec::new();
    for one in written.split(',').map(str::trim) {
        let (name, words) = match one.split_once(" as ") {
            Some((name, words)) => (name.trim(), words.trim().to_string()),
            None => (one, capital(one)),
        };
        if name.is_empty() || name.contains(' ') || words.is_empty() {
            return Err(format!("`pages: {written}`: `{one}` is a page's name, or `name as Its Words`"));
        }
        if listed.iter().any(|(known, _)| known == name) {
            return Err(format!("`pages: {written}`: `{name}` twice"));
        }
        listed.push((name.to_string(), words));
    }
    Ok(listed)
}

/// A name as the person reads it: `status` is Status.
fn capital(name: &str) -> String {
    let mut letters = name.chars();
    letters.next().map(|first| first.to_uppercase().chain(letters).collect()).unwrap_or_default()
}

fn yes_or_no(line: &Line) -> Result<bool, String> {
    match line.value.as_deref() {
        Some("yes") => Ok(true),
        Some("no") => Ok(false),
        other => Err(format!("`{}: {}`: write yes or no", line.key, other.unwrap_or_default())),
    }
}

/// The frame as Rust: `LAYOUT`, which the app's view reads.
pub fn code(areas: &[Area]) -> String {
    format!("/// How the window's frame lays out each region (`ui/layout.md`).\npub const LAYOUT: Layout = {};\n", expression(areas))
}

/// A frame as a Rust expression: a `Layout`.
pub fn expression(areas: &[Area]) -> String {
    let mut out = String::from("Layout {\n");
    for area in areas {
        writeln!(
            out,
            "    {}: Area {{ size: {:?}, min: {:?}, max: {:?}, resizable: {}, overlay: {}, shows: &{:?}, pages: &{:?} }},",
            area.region, area.size, area.min, area.max, area.resizable, area.overlay, area.shows, area.pages
        )
        .unwrap();
    }
    out.push('}');
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    const ALL: &str = "The frame.\n\n## header\n- height: 44\n\n## start\n- width: 240\n- min: 160\n- max: 400\n- resizable: yes\n\n## content\n- min: 320\n\n## end\n- width: 280\n- overlay: yes\n\n## footer\n- height: 40\n";

    #[test]
    fn every_region_is_laid_out_in_order() {
        let areas = layout("layout.md", ALL).unwrap();
        let regions: Vec<&str> = areas.iter().map(|area| area.region.as_str()).collect();
        assert_eq!(regions, REGIONS);
        assert_eq!(
            areas[1],
            Area {
                region: "start".into(),
                size: 240.,
                min: 160.,
                max: 400.,
                resizable: true,
                overlay: false,
                shows: Vec::new(),
                pages: Vec::new()
            }
        );
        // Left out, min and max are the width.
        assert_eq!((areas[3].min, areas[3].max, areas[3].overlay), (280., 280., true));
        assert_eq!(areas[2].min, 320.);
        assert!(
            code(&areas)
                .contains("start: Area { size: 240.0, min: 160.0, max: 400.0, resizable: true, overlay: false, shows: &[], pages: &[] },")
        );
        let listed = layout("layout.md", &ALL.replace("- width: 240", "- width: 240\n- pages: home as Dashboard, status")).unwrap();
        assert_eq!(listed[1].pages, [("home".to_string(), "Dashboard".to_string()), ("status".to_string(), "Status".to_string())]);
        assert!(code(&listed).contains("pages: &[(\"home\", \"Dashboard\"), (\"status\", \"Status\")]"));
    }

    #[test]
    fn a_mistake_names_its_line() {
        let wrong = |from: &str, to: &str| layout("layout.md", &ALL.replace(from, to)).unwrap_err();
        assert_eq!(
            wrong("- min: 160", "- min: 300"),
            ["layout.md, line 6: `## start`: min 300 ≤ width 240 ≤ max 400, so it starts inside its bounds"]
        );
        assert_eq!(
            wrong("- height: 44", "- width: 44"),
            ["layout.md, line 4: `width`: header says only height, shows, pages", "layout.md, line 3: `## header` needs `- height: ...`"]
        );
        assert_eq!(wrong("- resizable: yes", "- resizable: maybe"), ["layout.md, line 10: `resizable: maybe`: write yes or no"]);
        assert_eq!(
            wrong("- overlay: yes", "- overlay: yes\n- resizable: yes\n- min: 1\n- max: 900"),
            ["layout.md, line 15: `## end`: an overlay floats at its width, so it is not also resizable"]
        );
        assert_eq!(wrong("## footer\n- height: 40\n", ""), ["layout.md: `## footer` is missing; every region is laid out"]);
        assert_eq!(wrong("- height: 40", "- height: -4"), ["layout.md, line 20: `height: -4`: a size in px, a number from 0 to 4000"]);
    }

    /// A theme's frame changes only what it says, and is checked whole.
    #[test]
    fn a_theme_changes_only_what_its_layout_says() {
        let base = layout("layout.md", ALL).unwrap();
        let theme = over("theme/layout.md", "Fixed.\n\n## start\n- width: 200\n- resizable: no\n", &base).unwrap();
        let start = theme.iter().find(|area| area.region == "start").unwrap();
        // Not resizable, no bounds given: fixed at its width.
        assert_eq!((start.size, start.min, start.max, start.resizable), (200., 200., 200., false));
        // The rest as it was.
        assert_eq!(
            theme.iter().filter(|area| area.region != "start").collect::<Vec<_>>(),
            base.iter().filter(|area| area.region != "start").collect::<Vec<_>>()
        );
        assert_eq!(
            over("t.md", "Wrong.\n\n## side\n- width: 1\n\n## start\n- min: 300\n", &base).unwrap_err(),
            [
                "t.md, line 3: `## side`: not a region (header, start, content, end, footer)",
                "t.md, line 6: `## start`: min 300 ≤ width 240 ≤ max 400, so it starts inside its bounds"
            ]
        );
    }
}
