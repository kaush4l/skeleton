//! The guide's Markdown, safely (`/guide`, every job's chapter): a small
//! subset drawn as HTML, everything else as text, and no link that could
//! run a script. Part of the renderer (`html.rs`); `markdown` is its one door.

use super::{escape, slug};

/// A small Markdown subset, safely: `#`-`###` headings (with anchors),
/// paragraphs, `-` and `1.` lists (an item may run over several lines, a
/// list may hold a list, and a numbered list keeps counting across blank
/// lines), fenced code, pipe tables, and inline `code`, `**bold**` and
/// `[links](https://...)`. Everything else is text.
pub fn markdown(text: &str) -> String {
    let mut out = String::from("<div class=\"guide\">");
    let mut paragraph: Vec<&str> = Vec::new();
    let mut lists = Lists::default();
    let mut table_rows: Vec<Vec<String>> = Vec::new();
    let mut code: Option<String> = None;
    // A ```svg block is one of the book's diagrams (Learn add-on only).
    #[cfg(feature = "learn")]
    let mut drawing = false;
    for line in text.lines() {
        if let Some(block) = &mut code {
            if line.trim_start().starts_with("```") {
                #[cfg(feature = "learn")]
                out.push_str(&code_block(block, drawing));
                #[cfg(not(feature = "learn"))]
                out.push_str(&format!("<pre><code>{}</code></pre>", escape(block)));
                code = None;
            } else {
                block.push_str(line);
                block.push('\n');
            }
            continue;
        }
        let trimmed = line.trim();
        let indent = line.len() - line.trim_start().len();
        if trimmed.is_empty() {
            close_paragraph(&mut paragraph, &mut out);
            close_table(&mut table_rows, &mut out);
            lists.blank();
            continue;
        }
        if let Some(item) = list_item(line) {
            close_paragraph(&mut paragraph, &mut out);
            close_table(&mut table_rows, &mut out);
            lists.item(item, &mut out);
            continue;
        }
        let block_start = trimmed.starts_with('#') || trimmed.starts_with("```") || trimmed.starts_with('|');
        if !block_start && lists.continues(indent) {
            lists.more(trimmed);
            continue;
        }
        lists.close_all(&mut out);
        if trimmed.starts_with('|') {
            close_paragraph(&mut paragraph, &mut out);
            let cells: Vec<String> = trimmed.trim_matches('|').split('|').map(|c| c.trim().to_string()).collect();
            if !cells.iter().all(|c| !c.is_empty() && c.chars().all(|ch| ch == '-' || ch == ':')) {
                table_rows.push(cells);
            }
            continue;
        }
        close_table(&mut table_rows, &mut out);
        if trimmed.starts_with("```") {
            close_paragraph(&mut paragraph, &mut out);
            #[cfg(feature = "learn")]
            {
                drawing = trimmed == "```svg";
            }
            code = Some(String::new());
        } else if let Some((level, title)) = heading(trimmed) {
            close_paragraph(&mut paragraph, &mut out);
            out.push_str(&format!("<h{level} id=\"{}\">{}</h{level}>", slug(title), inline(title)));
        } else {
            paragraph.push(trimmed);
        }
    }
    if let Some(block) = code {
        out.push_str(&format!("<pre><code>{}</code></pre>", escape(&block)));
    }
    close_paragraph(&mut paragraph, &mut out);
    lists.close_all(&mut out);
    close_table(&mut table_rows, &mut out);
    out.push_str("</div>");
    out
}

/// A fenced block: a diagram when it is one and passes the allowlist
/// (`svg.rs`, Learn add-on only), else the text as code.
#[cfg(feature = "learn")]
fn code_block(block: &str, drawing: bool) -> String {
    if drawing {
        if let Some(svg) = super::svg::safe_svg(block) {
            return format!("<figure class=\"diagram-wrap\">{svg}</figure>");
        }
    }
    format!("<pre><code>{}</code></pre>", escape(block))
}

/// `# Title` is drawn one level below the page's own headings.
fn heading(line: &str) -> Option<(u8, &str)> {
    for (marks, level) in [("### ", 5), ("## ", 4), ("# ", 3)] {
        if let Some(title) = line.strip_prefix(marks) {
            return Some((level, title.trim()));
        }
    }
    None
}

/// One line that starts a list item: `- text` or `12. text`, maybe
/// indented (an item inside an item).
struct ListItem<'a> {
    /// How many spaces come before the mark.
    indent: usize,
    /// "ul" for `-`, "ol" for a number.
    kind: &'static str,
    /// The number of a numbered item.
    number: usize,
    /// The words after the mark.
    text: &'a str,
}

fn list_item(line: &str) -> Option<ListItem<'_>> {
    let trimmed = line.trim_start();
    let indent = line.len() - trimmed.len();
    if let Some(text) = trimmed.strip_prefix("- ") {
        return Some(ListItem { indent, kind: "ul", number: 0, text: text.trim() });
    }
    let (number, rest) = trimmed.split_once(". ")?;
    let digits = !number.is_empty() && number.len() <= 3 && number.chars().all(|c| c.is_ascii_digit());
    digits.then(|| ListItem { indent, kind: "ol", number: number.parse().unwrap_or(1), text: rest.trim() })
}

/// The lists open right now, outermost first. Each level remembers the
/// words of its open item until the item ends, so an item written over
/// several lines becomes one `<li>`.
#[derive(Default)]
struct Lists {
    open: Vec<ListLevel>,
    /// A blank line came after the last item: the next line must be an
    /// item, or indented under one, for the list to go on.
    after_blank: bool,
}

struct ListLevel {
    kind: &'static str,
    indent: usize,
    /// The words of the open item not yet written out.
    words: Vec<String>,
}

impl Lists {
    /// A new item: it closes deeper lists, continues a list of its kind at
    /// its depth, or opens a list (inside the open item when it is indented
    /// further). A numbered list that does not start at 1 says where it
    /// starts.
    fn item(&mut self, item: ListItem, out: &mut String) {
        while self.open.last().is_some_and(|level| level.indent > item.indent) {
            self.close_one(out);
        }
        let same = self.open.last().is_some_and(|level| level.indent == item.indent && level.kind == item.kind);
        if same {
            self.end_item(out);
        } else {
            if self.open.last().is_some_and(|level| level.indent == item.indent) {
                self.close_one(out);
            }
            self.flush_words(out);
            match item.kind {
                "ol" if item.number != 1 => out.push_str(&format!("<ol start=\"{}\">", item.number)),
                kind => out.push_str(&format!("<{kind}>")),
            }
            self.open.push(ListLevel { kind: item.kind, indent: item.indent, words: Vec::new() });
        }
        out.push_str("<li>");
        if let Some(level) = self.open.last_mut() {
            level.words.push(item.text.to_string());
        }
        self.after_blank = false;
    }

    /// Does a plain line of text belong to the open item? Right after an
    /// item it does (Markdown's "lazy" line); after a blank line only when
    /// it is indented under the item.
    fn continues(&self, indent: usize) -> bool {
        match self.open.last() {
            None => false,
            Some(level) => !self.after_blank || indent > level.indent,
        }
    }

    /// More words for the open item.
    fn more(&mut self, words: &str) {
        if let Some(level) = self.open.last_mut() {
            level.words.push(words.to_string());
        }
        self.after_blank = false;
    }

    fn blank(&mut self) {
        if !self.open.is_empty() {
            self.after_blank = true;
        }
    }

    /// Write the open item's words (before a list inside it, or its end).
    fn flush_words(&mut self, out: &mut String) {
        if let Some(level) = self.open.last_mut() {
            if !level.words.is_empty() {
                out.push_str(&inline(&level.words.join(" ")));
                level.words.clear();
            }
        }
    }

    fn end_item(&mut self, out: &mut String) {
        self.flush_words(out);
        out.push_str("</li>");
    }

    fn close_one(&mut self, out: &mut String) {
        self.end_item(out);
        if let Some(level) = self.open.pop() {
            out.push_str(&format!("</{}>", level.kind));
        }
    }

    fn close_all(&mut self, out: &mut String) {
        while !self.open.is_empty() {
            self.close_one(out);
        }
        self.after_blank = false;
    }
}

fn close_paragraph(paragraph: &mut Vec<&str>, out: &mut String) {
    if !paragraph.is_empty() {
        out.push_str(&format!("<p>{}</p>", inline(&paragraph.join(" "))));
        paragraph.clear();
    }
}

fn close_table(rows: &mut Vec<Vec<String>>, out: &mut String) {
    if rows.is_empty() {
        return;
    }
    out.push_str("<div class=\"table-wrap\"><table>");
    for (index, row) in rows.iter().enumerate() {
        let cell = if index == 0 { "th" } else { "td" };
        out.push_str("<tr>");
        for text in row {
            out.push_str(&format!("<{cell}>{}</{cell}>", inline(text)));
        }
        out.push_str("</tr>");
    }
    out.push_str("</table></div>");
    rows.clear();
}

/// Inline marks: `code`, **bold**, [text](link). Everything is escaped.
fn inline(text: &str) -> String {
    let mut out = String::new();
    for (index, part) in text.split('`').enumerate() {
        if index % 2 == 1 {
            out.push_str(&format!("<code>{}</code>", escape(part)));
        } else {
            out.push_str(&links_and_bold(part));
        }
    }
    out
}

fn links_and_bold(text: &str) -> String {
    let mut out = String::new();
    let mut rest = text;
    while let Some(open) = rest.find('[') {
        let Some((label, after)) = rest[open + 1..].split_once("](") else { break };
        let Some((url, tail)) = after.split_once(')') else { break };
        out.push_str(&bold(&rest[..open]));
        if safe_link(url) {
            out.push_str(&format!("<a href=\"{}\">{}</a>", escape(url), bold(label)));
        } else {
            out.push_str(&bold(label));
        }
        rest = tail;
    }
    out.push_str(&bold(rest));
    out
}

fn bold(text: &str) -> String {
    text.split("**")
        .enumerate()
        .map(|(i, part)| if i % 2 == 1 { format!("<strong>{}</strong>", escape(part)) } else { escape(part) })
        .collect()
}

/// Links may go to https, a path here, or a part of this page. Never
/// `javascript:` or any other scheme. A relative link to a Markdown file
/// (`../boards/raspberry-pi.md`) points into the source tree, which wickd
/// does not serve, so it is not drawn as a link (UI-5: it was a 404); the
/// words stay.
fn safe_link(url: &str) -> bool {
    if url.starts_with("//") || url.contains('\\') {
        return false;
    }
    let file = url.split(['#', '?']).next().unwrap_or_default();
    if !url.starts_with("https://") && !url.starts_with('/') && file.ends_with(".md") {
        return false;
    }
    url.starts_with("https://") || url.starts_with('#') || url.starts_with('/') || !url.contains(':')
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn markdown_makes_structure_and_escapes_the_rest() {
        let html = markdown("# Title\n\nSome **bold** and `<code>`.\n\n- one\n- two\n\n| a | b |\n|---|---|\n| 1 | 2 |\n\n```\n<raw>\n```\n<script>alert(1)</script>");
        assert!(html.contains("<h3 id=\"guide-title\">Title</h3>"));
        assert!(html.contains("<strong>bold</strong>") && html.contains("<code>&lt;code&gt;</code>"));
        assert!(html.contains("<ul><li>one</li><li>two</li></ul>"));
        assert!(html.contains("<th>a</th>") && html.contains("<td>2</td>"));
        assert!(html.contains("&lt;raw&gt;") && !html.contains("<script>"));
    }

    #[test]
    fn a_list_item_written_over_two_lines_stays_one_item() {
        let html = markdown("- **Addressing.** Automatic means\n  a DHCPv4 client.\n- two\n");
        assert!(html.contains("<ul><li><strong>Addressing.</strong> Automatic means a DHCPv4 client.</li><li>two</li></ul>"), "{html}");
        assert!(!html.contains("<p>"), "no stray paragraph: {html}");
    }

    #[test]
    fn numbered_steps_keep_counting_in_one_list() {
        let html = markdown("1. Write the file and run\n   `nft -c`.\n2. Load it.\n\n3. Keep it.\n");
        assert_eq!(html.matches("<ol").count(), 1, "{html}");
        assert!(html.contains("<li>Write the file and run <code>nft -c</code>.</li><li>Load it.</li><li>Keep it.</li></ol>"), "{html}");
    }

    #[test]
    fn a_numbered_list_that_starts_later_says_where() {
        assert!(markdown("4. four\n5. five\n").contains("<ol start=\"4\"><li>four</li>"));
    }

    #[test]
    fn a_list_inside_an_item_stays_inside_it() {
        let html = markdown("- Reads:\n  - one;\n  - two and\n    more.\n- Changes: none.\n");
        assert!(html.contains("<ul><li>Reads:<ul><li>one;</li><li>two and more.</li></ul></li><li>Changes: none.</li></ul>"), "{html}");
    }

    #[test]
    fn a_paragraph_after_a_blank_line_ends_the_list() {
        let html = markdown("- one\n\nAfter the list.\n");
        assert!(html.contains("<ul><li>one</li></ul><p>After the list.</p>"), "{html}");
    }

    /// The items of a chapter, read independently of the renderer: a mark
    /// line and every following line until a blank line or the next mark.
    fn items_in(chapter: &str) -> Vec<String> {
        let mut items: Vec<Vec<String>> = Vec::new();
        let mut open = false;
        let mut fence = false;
        for line in chapter.lines() {
            let trimmed = line.trim();
            if trimmed.starts_with("```") {
                fence = !fence;
                open = false;
                continue;
            }
            if fence {
                continue;
            }
            if let Some(item) = list_item(line) {
                items.push(vec![item.text.to_string()]);
                open = true;
            } else if trimmed.is_empty() || trimmed.starts_with('#') || trimmed.starts_with('|') {
                open = false;
            } else if open {
                if let Some(last) = items.last_mut() {
                    last.push(trimmed.to_string());
                }
            }
        }
        items.into_iter().map(|words| words.join(" ")).collect()
    }

    #[cfg(feature = "learn")]
    /// Every chapter the app shows: no list item is cut, every item is one
    /// `<li>` holding all its words.
    #[test]
    fn no_list_item_in_any_chapter_is_cut() {
        let mut chapters: Vec<(String, String)> =
            wick_router::registry::built().iter().map(|c| (c.about().id.to_string(), c.about().guide.to_string())).collect();
        for (name, text) in crate::pages::GUIDE_PAGES {
            chapters.push((name.to_string(), text.to_string()));
        }
        assert!(chapters.len() >= 29);
        let mut cut = Vec::new();
        let mut total = 0;
        for (name, chapter) in &chapters {
            let html = markdown(chapter);
            let items = items_in(chapter);
            total += items.len();
            if html.matches("<li>").count() != items.len() {
                cut.push(format!("{name}: {} items, {} <li>", items.len(), html.matches("<li>").count()));
            }
            for item in &items {
                if !html.contains(&format!("<li>{}", inline(item))) {
                    cut.push(format!("{name}: {item}"));
                }
            }
        }
        assert!(total > 500, "the chapters hold hundreds of list items; found {total}");
        assert!(cut.is_empty(), "{} items cut:\n{}", cut.len(), cut.join("\n"));
    }

    #[test]
    fn markdown_links_cannot_run_script() {
        assert!(!markdown("[click](javascript:alert(1))").contains("href"));
        assert!(markdown("[RFC](https://www.rfc-editor.org/rfc/rfc2131)").contains("href=\"https://www.rfc-editor.org/rfc/rfc2131\""));
        assert!(!markdown("[x](//evil.example)").contains("href"));
        // A link into the source tree is a 404 here: its words stay, the link goes.
        let tree = markdown("[the Pi page](../boards/raspberry-pi.md) and [part](#a) and [RFC](https://example.org/a.md)");
        assert!(tree.contains("the Pi page") && !tree.contains("raspberry-pi.md"), "{tree}");
        assert!(tree.contains("href=\"#a\"") && tree.contains("href=\"https://example.org/a.md\""), "{tree}");
    }
}
