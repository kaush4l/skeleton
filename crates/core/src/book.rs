//! The book: a folder of Markdown files linked to each other
//! (`router/docs/learn`). The Learn page is that folder: its files listed in
//! order, the one being read shown, and a link in it opening the file it
//! names. Here is only how files and links are read; the app compiles the
//! files in (its build.rs) and draws them.
//!
//! A file is read in passages, in order: its words, and the answers to its
//! questions (a section headed `## Answers`), which the page keeps folded
//! until asked for.

use crate::Record;

/// The heading that starts a file's answers.
const ANSWERS: &str = "## Answers";

/// A file's title: its first `# ` heading, else its name.
pub fn title(path: &str, text: &str) -> String {
    let heading = text.lines().find_map(|line| line.strip_prefix("# ")).map(str::trim);
    heading.filter(|heading| !heading.is_empty()).map_or_else(|| path.trim_end_matches(".md").to_string(), str::to_string)
}

/// The book's files as the list beside it: each file's title, and over the
/// first file of each folder the folder's heading. `paths` are in the
/// book's order, each from the book's folder (`book/02-wi-fi.md`).
pub fn listing(files: &[(&str, &str)], heading: fn(&str) -> &'static str) -> Vec<Record> {
    let mut seen: Vec<&str> = Vec::new();
    let mut records = Vec::new();
    for (path, text) in files {
        let folder = path.rsplit_once('/').map_or("", |(folder, _)| folder);
        let mut values = vec![("title".to_string(), title(path, text))];
        if !seen.contains(&folder) {
            seen.push(folder);
            values.push(("heading".to_string(), heading(folder).to_string()));
        }
        // From the book's folder, so a link's own `/` reads it the same.
        records.push(Record { id: format!("/{path}"), values });
    }
    records
}

/// The file a link in `from` opens: its address read from `from`'s folder
/// (from the book's own when it starts with `/`), the part after `#` left
/// out. `None` when it leaves the book's folder or
/// names no Markdown file.
pub fn resolve(from: &str, link: &str) -> Option<String> {
    let file = link.split('#').next().filter(|file| file.ends_with(".md"))?;
    let mut parts: Vec<&str> = match from.rsplit_once('/') {
        Some((folder, _)) if !file.starts_with('/') => folder.split('/').collect(),
        _ => Vec::new(),
    };
    for part in file.trim_start_matches('/').split('/') {
        match part {
            "" | "." => {}
            // Above the book's own folder is outside the book.
            ".." => {
                parts.pop()?;
            }
            name => parts.push(name),
        }
    }
    Some(parts.join("/"))
}

/// A file as the passages the page shows, in order: its words, then its
/// answers (folded), each a record of the object `passage`.
pub fn passages(path: &str, text: &str) -> Vec<Record> {
    let (words, answers) = match text.find(&format!("\n{ANSWERS}\n")) {
        Some(at) => (&text[..at], Some(text[at + 1 + ANSWERS.len()..].trim())),
        None => (text, None),
    };
    let mut records = vec![Record { id: format!("{path}#words"), values: vec![("words".to_string(), words.trim().to_string())] }];
    if let Some(answers) = answers.filter(|answers| !answers.is_empty()) {
        let values = vec![("fold".to_string(), "Answers".to_string()), ("answers".to_string(), answers.to_string())];
        records.push(Record { id: format!("{path}#answers"), values });
    }
    records
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_link_opens_the_file_it_names_inside_the_book() {
        assert_eq!(resolve("05-addresses.md", "06-dhcp.md#leases").as_deref(), Some("06-dhcp.md"));
        assert_eq!(resolve("05-addresses.md", "book/03-addresses.md").as_deref(), Some("book/03-addresses.md"));
        assert_eq!(resolve("book/03-addresses.md", "../05-addresses.md").as_deref(), Some("05-addresses.md"));
        assert_eq!(resolve("book/03-addresses.md", "./glossary.md").as_deref(), Some("book/glossary.md"));
        assert_eq!(resolve("05-addresses.md", "../../jobs/src/lib.rs"), None, "not Markdown");
        assert_eq!(resolve("05-addresses.md", "../manual/dhcp.md"), None, "outside the book");
    }

    #[test]
    fn answers_are_a_passage_of_their_own() {
        let text = "# Addresses\n\nWhat is a /24?\n\n## Answers\n\n1. 256 addresses.\n";
        let read = passages("05-addresses.md", text);
        assert_eq!(read.len(), 2);
        assert_eq!(read[0].values, [("words".to_string(), "# Addresses\n\nWhat is a /24?".to_string())]);
        assert_eq!(read[1].values[1], ("answers".to_string(), "1. 256 addresses.".to_string()));
        assert_eq!(passages("a.md", "# A\n").len(), 1);
    }

    #[test]
    fn the_listing_heads_each_folder_once() {
        let files = [("README.md", "# The course\n"), ("01-a.md", "# One\n"), ("book/01-b.md", "no title")];
        let heading = |folder: &str| if folder.is_empty() { "Course" } else { "Book" };
        let listed = listing(&files, heading);
        let heading_of = |record: &Record| record.values.iter().find(|(name, _)| name == "heading").map(|(_, words)| words.clone());
        assert_eq!(listed.iter().map(heading_of).collect::<Vec<_>>(), [Some("Course".to_string()), None, Some("Book".to_string())]);
        assert_eq!(listed[2].values[0].1, "book/01-b");
        assert_eq!(listed[2].id, "/book/01-b.md");
        assert_eq!(resolve("book/01-b.md", &listed[1].id).as_deref(), Some("01-a.md"));
        assert_eq!(title("x.md", "# The course\n"), "The course");
    }
}
