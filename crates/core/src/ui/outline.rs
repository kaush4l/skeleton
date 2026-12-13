//! Reads an outline: a Markdown file in `ui/`, whose list lines may sit
//! inside one another. The build reads every file there with this, so a
//! mistake names its line.
//!
//! ```markdown
//! The main page.
//!
//! ## content
//! - button.quiet: Open
//!   - hint: Opens the project
//! ```
//!
//! The words that describe it, `## section`, and `- key` or `- key: value`,
//! two spaces in to sit inside the line above. A dot in a key goes one level
//! in: `button.quiet` is the `quiet` of `button`. The file's own name is its
//! name, so nothing inside repeats it.
//! Comments (`<!-- -->`, on one line) and blank lines are skipped.

/// A file read.
#[derive(Debug, Default)]
pub struct Outline {
    /// The words above every section, as one line.
    pub about: String,
    pub sections: Vec<Section>,
    /// What could not be read: the line's number, and why.
    pub problems: Vec<(usize, String)>,
}

/// One `## section` and the lines in it.
#[derive(Debug)]
pub struct Section {
    pub name: String,
    pub number: usize,
    pub lines: Vec<Line>,
}

/// One `- key: value` line, and the lines inside it.
#[derive(Clone, Debug, PartialEq)]
pub struct Line {
    pub key: String,
    pub value: Option<String>,
    pub number: usize,
    pub inside: Vec<Line>,
}

/// Read a file's text. Never fails: what cannot be read is a problem, and
/// the rest still reads, so one build shows every mistake.
pub fn read(text: &str) -> Outline {
    let mut outline = Outline::default();
    for (index, raw) in text.lines().enumerate() {
        let number = index + 1;
        let line = raw.trim();
        if line.is_empty() || (line.starts_with("<!--") && line.ends_with("-->")) {
            continue;
        }
        if let Err(problem) = read_line(&mut outline, raw, line, number) {
            outline.problems.push((number, problem));
        }
    }
    outline
}

/// Add one line to the outline, or say why it cannot be.
fn read_line(outline: &mut Outline, raw: &str, line: &str, number: usize) -> Result<(), String> {
    if let Some(name) = raw.strip_prefix("## ") {
        let name = name.trim().to_string();
        if outline.sections.iter().any(|section| section.name == name) {
            return Err(format!("`## {name}` is here twice"));
        }
        outline.sections.push(Section { name, number, lines: Vec::new() });
        return Ok(());
    }
    if let Some(name) = raw.strip_prefix("# ") {
        return Err(format!("`# {}`: the file's name is its name already", name.trim()));
    }
    let item = line.strip_prefix("- ");
    let Some(section) = outline.sections.last_mut() else {
        // Above every section: the words that describe the file.
        if item.is_some() {
            return Err(format!("`{line}` comes before any `## section`"));
        }
        if !outline.about.is_empty() {
            outline.about.push(' ');
        }
        outline.about.push_str(line);
        return Ok(());
    };
    let item = item.ok_or_else(|| format!("`{line}` is not `- key` or `- key: value`"))?;
    let (key, value) = match item.split_once(':') {
        Some((key, value)) => (key.trim(), Some(value.trim()).filter(|value| !value.is_empty())),
        None => (item.trim(), None),
    };
    if !key.split('.').all(is_name) {
        return Err(format!("`{key}`: a name is lower-case letters, digits and dashes"));
    }
    // How far in it is: every two spaces is one line deeper.
    let before = &raw[..raw.len() - raw.trim_start().len()];
    if before.contains('\t') || !before.len().is_multiple_of(2) {
        return Err("put two spaces before a line for each line it sits inside".to_string());
    }
    let lines = inside(&mut section.lines, before.len() / 2).ok_or("there is no line above for it to sit inside")?;
    lines.push(Line { key: key.to_string(), value: value.map(str::to_string), number, inside: Vec::new() });
    Ok(())
}

/// The list `depth` lines deep, under the last line at each depth.
fn inside(lines: &mut Vec<Line>, depth: usize) -> Option<&mut Vec<Line>> {
    let mut lines = lines;
    for _ in 0..depth {
        lines = &mut lines.last_mut()?.inside;
    }
    Some(lines)
}

/// Lower-case letters and digits, starting with a letter, with one dash
/// between words.
pub fn is_name(name: &str) -> bool {
    name.starts_with(|c: char| c.is_ascii_lowercase())
        && name.split('-').all(|word| !word.is_empty() && word.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lines_sit_inside_the_line_they_are_indented_under() {
        let outline = read("The main\npage.\n\n\n## content\n- grid: 2\n  - button.quiet\n    - label: Open: now\n  - text: Hi\n- text\n");
        assert_eq!(outline.problems, []);
        assert_eq!(outline.about, "The main page.");
        let content = &outline.sections[0];
        assert_eq!((content.name.as_str(), content.number), ("content", 5));
        let keys = |lines: &[Line]| lines.iter().map(|line| line.key.clone()).collect::<Vec<_>>();
        assert_eq!(keys(&content.lines), ["grid", "text"]);
        assert_eq!(keys(&content.lines[0].inside), ["button.quiet", "text"]);
        // Only the first `:` splits a line, so words may hold one.
        let label = &content.lines[0].inside[0].inside[0];
        assert_eq!((label.value.as_deref(), label.number), (Some("Open: now"), 8));
    }

    #[test]
    fn each_mistake_names_its_line_and_the_rest_reads() {
        let outline = read(
            "- early\nWords.\n# home\n## content\n- button\n   - label: x\n      - deep: y\nwords\n- Bad\n\t- tab\n- text\n## content\n",
        );
        let numbers: Vec<usize> = outline.problems.iter().map(|(number, _)| *number).collect();
        assert_eq!(numbers, [1, 3, 6, 7, 8, 9, 10, 12]);
        assert_eq!(outline.sections[0].lines.len(), 2);
    }
}
