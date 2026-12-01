//! The HTML renderer: turns a page's view tree into HTML, and draws the
//! frame (header and menu) the chosen layout asks for.
//!
//! Safety rules, all in this one file:
//!
//! - **Every string is escaped** ([`escape`]) before it is written into
//!   HTML, text and attributes alike. Strings from the network (device names,
//!   network names, the guide) are never trusted to be HTML.
//! - **No raw HTML from anyone.** The guide's Markdown is turned into HTML
//!   here ([`markdown`]), from a small subset, escaping everything else; a
//!   link may only go to `https://`, to a path on this server, or to a part
//!   of this page.
//! - **Links and forms come from actions**, never from strings: an
//!   [`Action`] becomes a fixed path built from our own ids, and every form
//!   carries the CSRF token.
//! - **No inline script or style.** The page loads `/style.css`, its
//!   layout's skin (`/skins/<name>.css`, `look.rs`) if it names one, and,
//!   only while a change waits for Keep, `/keep.js` (a countdown); the
//!   content security policy forbids anything else. Without JavaScript
//!   everything still works.
//! - **Every id once.** A page may draw several jobs' forms (an old page
//!   that held several jobs), and two of them may have a field with the
//!   same key. The [`Pen`] remembers every id written on the page and gives
//!   a repeated one a number (`f-address-2`), so each label names its own
//!   field (docs/judging UI3-04, WCAG 1.3.1 and 4.1.2).
//!
//! Colours and sizes come only from the theme tokens (`wick_core::theme`),
//! as CSS variables, for light and dark.
//!
//! The frame follows the chosen layout (`wick_router::layout`): the menu
//! draws only items that lead to a job (old items wick does not do are
//! listed on one page, linked at the end of the menu); the item the page
//! belongs to is marked with `aria-current`; an old page that held several
//! jobs lists its parts under its item. A "Skip to the page" link comes
//! first, for keyboards and screen readers. The page's own title (its h1)
//! comes before the banners (a change waiting for Keep, an agent's plan),
//! so the heading order starts with the page's name.
//!
//! A layout may name a skin (A145, `look.rs`): the old products' looks. The
//! renderer then marks `<html>` with the skin's class, links its
//! stylesheet, draws the router at a glance in the header, draws the menu
//! in the top bar when the skin wants it there (no section open), and the
//! help column after the page when the skin has one. Every form ends with
//! its button in a `div.actions`, the bar the skins draw.

use std::collections::BTreeSet;

use wick_core::{Action, ColumnName, Field, FieldKind, Gap, Level, Node, Status, TextRole, Theme, ThemeName};
use wick_router::layout::{Frame as Shape, Layout, Page, Part};

use crate::config::Mode;
use crate::look::Skin;

/// Escape text for HTML text and quoted attributes.
pub fn escape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            c if c.is_control() && c != '\n' && c != '\t' => out.push('\u{FFFD}'),
            c => out.push(c),
        }
    }
    out
}

/// Keep only the characters our ids use, so an id is always a safe path part.
fn path_part(id: &str) -> String {
    id.chars().filter(|c| c.is_ascii_alphanumeric() || *c == '-').take(80).collect()
}

/// Percent-encode a value for a link's query (`?line=...`): letters,
/// digits and `-._~` stay, every other byte becomes `%XX`.
pub fn query_value(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    for byte in value.bytes() {
        if byte.is_ascii_alphanumeric() || b"-._~".contains(&byte) {
            out.push(char::from(byte));
        } else {
            out.push_str(&format!("%{byte:02X}"));
        }
    }
    out
}

/// Where an action goes: the method and the path.
pub fn target(action: &Action) -> (&'static str, String) {
    match action {
        Action::Open { job } if job.is_empty() => ("GET", "/".into()),
        Action::Open { job } => ("GET", format!("/c/{}", path_part(job))),
        Action::OpenSection { job, section } => ("GET", format!("/c/{}#section-{}", path_part(job), path_part(section))),
        Action::ToSection { section } => ("GET", format!("#section-{}", path_part(section))),
        Action::ToField { key } => ("GET", format!("#f-{}", path_part(key))),
        Action::Suggest { job, key, line } => ("GET", format!("/c/{}?add={}&line={}", path_part(job), query_value(key), query_value(line))),
        Action::Propose { job } => ("POST", format!("/c/{}", path_part(job))),
        Action::OpenPlan { plan } => ("GET", format!("/plans/{}", path_part(plan))),
        Action::Apply { plan } => ("POST", format!("/plans/{}/apply", path_part(plan))),
        Action::Approve { plan } => ("POST", format!("/plans/{}/approve", path_part(plan))),
        Action::Decline { plan } => ("POST", format!("/plans/{}/decline", path_part(plan))),
        Action::Keep => ("POST", "/keep".into()),
        Action::Undo => ("POST", "/undo".into()),
        Action::Admin { act } => ("POST", format!("/admin/{}", path_part(act))),
    }
}

/// A heading's anchor in the guide: `guide-network-name`.
pub fn slug(text: &str) -> String {
    let mut slug = String::from("guide-");
    let mut dash = false;
    for c in text.to_lowercase().chars() {
        if c.is_ascii_alphanumeric() {
            slug.push(c);
            dash = false;
        } else if !dash && !slug.ends_with('-') {
            slug.push('-');
            dash = true;
        }
    }
    slug.trim_end_matches('-').to_string()
}

/// What drawing one page needs to carry along: the CSRF token every form
/// carries, and every id already written, so none is written twice.
pub struct Pen<'a> {
    csrf: &'a str,
    ids: BTreeSet<String>,
}

impl<'a> Pen<'a> {
    pub fn new(csrf: &'a str) -> Pen<'a> {
        Pen { csrf, ids: BTreeSet::new() }
    }

    /// An id not yet written on this page: `wanted` itself, or `wanted-2`,
    /// `wanted-3`... The ids made from it by adding each of `also` (a
    /// field's `-note`, `-problem`, `-name`) must be free too, and are kept.
    fn unique(&mut self, wanted: &str, also: &[&str]) -> String {
        let free = |ids: &BTreeSet<String>, id: &str| !ids.contains(id) && also.iter().all(|end| !ids.contains(&format!("{id}{end}")));
        let mut id = wanted.to_string();
        let mut number = 2;
        while !free(&self.ids, &id) {
            id = format!("{wanted}-{number}");
            number += 1;
        }
        self.ids.insert(id.clone());
        for end in also {
            self.ids.insert(format!("{id}{end}"));
        }
        id
    }
}

/// The endings added to a field's id for the elements tied to it.
const FIELD_ID_ENDS: &[&str] = &["-note", "-problem", "-name", "-lines"];

/// Draw a view tree on its own. `csrf` goes into every form.
#[cfg(test)]
pub fn node(n: &Node<Action>, csrf: &str, out: &mut String) {
    draw(n, &mut Pen::new(csrf), out);
}

/// Draw a view tree with a pen shared by the whole page.
pub fn draw(n: &Node<Action>, pen: &mut Pen, out: &mut String) {
    match n {
        Node::Column { gap, children } => children_in(&format!("column {}", gap_class(*gap)), children, pen, out),
        Node::Row { gap, children } => children_in(&format!("row {}", gap_class(*gap)), children, pen, out),
        Node::Card { children } => {
            out.push_str("<section class=\"card\">");
            for child in children {
                draw(child, pen, out);
            }
            out.push_str("</section>");
        }
        Node::Text { text, role } => {
            let (open, close) = match role {
                TextRole::Title => ("<h1>", "</h1>"),
                TextRole::Heading => ("<h2>", "</h2>"),
                TextRole::Body => ("<p>", "</p>"),
                TextRole::Muted => ("<p class=\"muted\">", "</p>"),
            };
            out.push_str(open);
            out.push_str(&escape(text));
            out.push_str(close);
        }
        Node::Button { label, on_press, primary } => button(label, on_press, *primary, pen.csrf, out),
        Node::Link { label, to } => {
            let (_, path) = target(to);
            out.push_str(&format!("<a href=\"{}\">{}</a>", escape(&path), escape(label)));
        }
        Node::Badge { text, status } => out.push_str(&format!("<span class=\"badge {}\">{}</span>", status_class(*status), escape(text))),
        Node::Code { text } => out.push_str(&format!("<pre><code>{}</code></pre>", escape(text))),
        Node::Table { columns, rows } => table(columns, rows, pen, out),
        Node::Form { on_submit, fields, submit } => form(on_submit, fields, submit, pen, out),
        Node::Markdown { text } => out.push_str(&markdown(text)),
        Node::Anchor { id } => {
            let id = pen.unique(&format!("section-{}", path_part(id)), &[]);
            out.push_str(&format!("<span id=\"{id}\"></span>"));
        }
        Node::Metrics { items } => metrics(items, out),
        Node::Fold { summary, children } => {
            out.push_str(&format!("<details class=\"fold\"><summary>{}</summary>", escape(summary)));
            for child in children {
                draw(child, pen, out);
            }
            out.push_str("</details>");
        }
    }
}

/// A job's numbers as a description list, one group per number: its plain
/// name with the expert term beside it (small print, and on hover), then
/// its value with the unit. Good or bad news is a class on the group
/// (`ok`, `problem`, `warning` for a number nobody could read); the value's
/// own words say it too ("up", "not known: ..."), so colour is never the
/// only sign.
fn metrics(items: &[wick_core::Metric], out: &mut String) {
    out.push_str("<dl class=\"metrics\">");
    for metric in items {
        out.push_str(&format!(
            "<div class=\"metric {}\"><dt title=\"{}\">{} <small>{}</small></dt><dd>{}</dd></div>",
            status_class(metric.status()),
            escape(&metric.term),
            escape(&metric.plain),
            escape(&metric.term),
            escape(&metric.reading.text())
        ));
    }
    out.push_str("</dl>");
}

fn children_in(class: &str, children: &[Node<Action>], pen: &mut Pen, out: &mut String) {
    out.push_str(&format!("<div class=\"{class}\">"));
    for child in children {
        draw(child, pen, out);
    }
    out.push_str("</div>");
}

fn gap_class(gap: Gap) -> &'static str {
    match gap {
        Gap::Sm => "gap-sm",
        Gap::Md => "gap-md",
    }
}

fn status_class(status: Status) -> &'static str {
    match status {
        Status::Ok => "ok",
        Status::Warning => "warning",
        Status::Problem => "problem",
        Status::Neutral => "neutral",
    }
}

fn csrf_field(csrf: &str) -> String {
    format!("<input type=\"hidden\" name=\"csrf\" value=\"{}\">", escape(csrf))
}

fn button(label: &str, action: &Action, primary: bool, csrf: &str, out: &mut String) {
    let (method, path) = target(action);
    let class = if primary { "primary" } else { "secondary" };
    if method == "GET" {
        out.push_str(&format!("<a class=\"button {class}\" href=\"{}\">{}</a>", escape(&path), escape(label)));
    } else {
        out.push_str(&format!(
            "<form method=\"post\" action=\"{}\" class=\"inline\">{}<button class=\"{class}\" type=\"submit\">{}</button></form>",
            escape(&path),
            csrf_field(csrf),
            escape(label)
        ));
    }
}

fn table(columns: &[ColumnName], rows: &[Vec<Node<Action>>], pen: &mut Pen, out: &mut String) {
    out.push_str("<div class=\"table-wrap\"><table><thead><tr>");
    for column in columns {
        out.push_str(&format!("<th scope=\"col\">{}<small>{}</small></th>", escape(&column.plain), escape(&column.expert)));
    }
    out.push_str("</tr></thead><tbody>");
    for row in rows {
        out.push_str("<tr>");
        for (index, cell) in row.iter().enumerate() {
            // The first cell names the row: a header for screen readers.
            let (open, close) = if index == 0 { ("<th scope=\"row\">", "</th>") } else { ("<td>", "</td>") };
            out.push_str(open);
            draw(cell, pen, out);
            out.push_str(close);
        }
        out.push_str("</tr>");
    }
    out.push_str("</tbody></table></div>");
}

fn form(action: &Action, fields: &[Field], submit: &str, pen: &mut Pen, out: &mut String) {
    let (_, path) = target(action);
    out.push_str(&format!("<form method=\"post\" action=\"{}\" class=\"settings\">{}", escape(&path), csrf_field(pen.csrf)));
    for f in fields.iter().filter(|f| f.level == Level::Basic) {
        field(f, pen, out);
    }
    let advanced: Vec<&Field> = fields.iter().filter(|f| f.level == Level::Advanced).collect();
    if !advanced.is_empty() {
        // A problem must be seen where it is (docs/judging UI3-05): the
        // section opens when a field inside it has one.
        let open = if advanced.iter().any(|f| f.problem.is_some()) { " open" } else { "" };
        out.push_str(&format!("<details class=\"advanced\"{open}><summary>Advanced details</summary>"));
        for f in advanced {
            field(f, pen, out);
        }
        out.push_str("</details>");
    }
    // The button bar under a form (a wrapper the skins draw as a bar).
    out.push_str(&format!("<div class=\"actions\"><button class=\"primary\" type=\"submit\">{}</button></div></form>", escape(submit)));
}

/// One field: its label (with the old product's name or the expert term
/// beside it, when the layout asks), the "?" help, the input, then the
/// notes under it (format, unit, default) and any problem with what was
/// typed. Notes and the problem are tied to the input with
/// `aria-describedby`, so a screen reader reads them with the field.
///
/// A list drawn as rows has no single input to label: its name names the
/// rows table and the plain-lines box (`aria-labelledby`), and a problem is
/// tied to every row's inputs, marking the rows it names ("Line 2: ...")
/// as wrong, not to the folded-away box (docs/judging UI3-05).
fn field(f: &Field, pen: &mut Pen, out: &mut String) {
    let id = pen.unique(&format!("f-{}", path_part(&f.key)), FIELD_ID_ENDS);
    let name = escape(&f.key);
    let mut notes: Vec<String> = Vec::new();
    match &f.kind {
        FieldKind::Lines { example, max_lines } => {
            notes.push(format!("One per line, at most {max_lines}. For example: <code>{}</code>", escape(example)));
        }
        FieldKind::Number { min, max, unit } => notes.push(format!("A whole number from {min} to {max} {}.", escape(unit))),
        _ => {}
    }
    if let Some(default) = &f.default {
        notes.push(format!("Default: {}", escape(default)));
    }
    let mut described = Vec::new();
    if !notes.is_empty() {
        described.push(format!("{id}-note"));
    }
    if f.problem.is_some() {
        described.push(format!("{id}-problem"));
    }
    let mut extra = String::new();
    if !described.is_empty() {
        extra.push_str(&format!(" aria-describedby=\"{}\"", described.join(" ")));
    }
    if f.problem.is_some() {
        extra.push_str(" aria-invalid=\"true\"");
    }
    let as_rows = matches!(f.kind, FieldKind::Lines { .. }) && !f.columns.is_empty();
    let class = if f.problem.is_some() { "field has-problem" } else { "field" };
    out.push_str(&format!("<div class=\"{class}\">"));
    if as_rows {
        out.push_str(&format!("<span class=\"field-name\" id=\"{id}-name\">{}", escape(&f.label)));
    } else {
        out.push_str(&format!("<label for=\"{id}\">{}", escape(&f.label)));
    }
    if let Some(beside) = &f.beside {
        out.push_str(&format!(" <small class=\"beside\">{}</small>", escape(beside)));
    }
    out.push_str(if as_rows { "</span>" } else { "</label>" });
    let guide_link = if f.in_guide { format!("<a href=\"#{}\">More in the guide</a>", slug(&f.label)) } else { String::new() };
    out.push_str(&format!(
        "<details class=\"help\"><summary aria-label=\"Help for {}\">?</summary><p>{}</p><p class=\"muted\">{}</p>{guide_link}</details>",
        escape(&f.label),
        escape(&f.help),
        escape(&f.expert),
    ));
    match &f.kind {
        FieldKind::Text { max_len } => {
            out.push_str(&format!(
                "<input type=\"text\" id=\"{id}\" name=\"{name}\" value=\"{}\" maxlength=\"{max_len}\"{extra}>",
                escape(&f.value)
            ));
        }
        FieldKind::Secret { max_len } if f.asks_current => out.push_str(&format!(
            "<input type=\"password\" id=\"{id}\" name=\"{name}\" value=\"\" maxlength=\"{max_len}\" autocomplete=\"current-password\"{extra}>"
        )),
        FieldKind::Secret { max_len } => out.push_str(&format!(
            "<input type=\"password\" id=\"{id}\" name=\"{name}\" value=\"\" maxlength=\"{max_len}\" autocomplete=\"new-password\" placeholder=\"(unchanged)\"{extra}>"
        )),
        FieldKind::Number { min, max, unit } => {
            out.push_str(&format!(
                "<span class=\"number\"><input type=\"number\" id=\"{id}\" name=\"{name}\" value=\"{}\" min=\"{min}\" max=\"{max}\"{extra}> {}</span>",
                escape(&f.value),
                escape(unit)
            ));
        }
        FieldKind::Choice { options } => {
            out.push_str(&format!("<select id=\"{id}\" name=\"{name}\"{extra}>"));
            for option in options {
                let selected = if option.value == f.value { " selected" } else { "" };
                out.push_str(&format!("<option value=\"{}\"{selected}>{}</option>", escape(&option.value), escape(&option.label)));
            }
            out.push_str("</select>");
        }
        FieldKind::Toggle => {
            let checked = if f.value == "on" { " checked" } else { "" };
            out.push_str(&format!(
                "<input type=\"hidden\" name=\"{name}\" value=\"off\"><input type=\"checkbox\" id=\"{id}\" name=\"{name}\" value=\"on\"{checked}{extra}>"
            ));
        }
        FieldKind::Lines { max_lines, .. } if as_rows => {
            rows_editor(f, &id, &described, *max_lines, out);
            out.push_str(&format!(
                "<details class=\"lines\"><summary>Type the lines instead</summary><textarea id=\"{id}-lines\" name=\"{name}\" rows=\"5\" spellcheck=\"false\" aria-labelledby=\"{id}-name\"{extra}>{}</textarea></details>",
                escape(&f.value)
            ));
        }
        FieldKind::Lines { .. } => {
            out.push_str(&format!(
                "<textarea id=\"{id}\" name=\"{name}\" rows=\"5\" spellcheck=\"false\"{extra}>{}</textarea>",
                escape(&f.value)
            ));
        }
    }
    if !notes.is_empty() {
        out.push_str(&format!("<p class=\"muted\" id=\"{id}-note\">{}</p>", notes.join(" ")));
    }
    if let Some(problem) = &f.problem {
        out.push_str(&format!(
            "<p class=\"problem\" id=\"{id}-problem\"><span class=\"badge problem\">problem</span> {}</p>",
            escape(problem)
        ));
    }
    out.push_str("</div>");
}

/// How many blank rows a list drawn as rows offers for new lines.
pub const BLANK_ROWS: usize = 3;

/// A list drawn as rows: one row per line, one text input per word
/// (`<key>.<row>.<word>`), a remove box per row (`<key>.<row>.remove`), and
/// blank rows to add new lines; no JavaScript. The server joins the rows
/// back into lines (`pages::rows_to_lines`). Every input is described by
/// the field's notes and problem (`described`); the rows a problem names
/// are marked wrong.
fn rows_editor(f: &Field, id: &str, described: &[String], max_lines: usize, out: &mut String) {
    let key = escape(&f.key);
    let lines: Vec<&str> = f.value.lines().map(str::trim).filter(|l| !l.is_empty()).collect();
    let blank = BLANK_ROWS.min(max_lines.saturating_sub(lines.len()));
    let wrong = f.problem.as_deref().map(lines_named).unwrap_or_default();
    let tied = if described.is_empty() { String::new() } else { format!(" aria-describedby=\"{}\"", described.join(" ")) };
    // The table holds the field's id, so a link to the field ("at <setting>"
    // beside a problem) lands on the rows, not on the folded-away box.
    out.push_str(&format!("<div class=\"table-wrap\"><table class=\"rows\" id=\"{id}\" aria-labelledby=\"{id}-name\"><thead><tr>"));
    for column in &f.columns {
        out.push_str(&format!("<th scope=\"col\">{}</th>", escape(column)));
    }
    out.push_str("<th scope=\"col\">remove</th></tr></thead><tbody>");
    for (row, line) in lines.iter().copied().chain(std::iter::repeat_n("", blank)).enumerate() {
        let words = split_words(line, f.columns.len());
        let invalid = if wrong.contains(&(row + 1)) { " aria-invalid=\"true\"" } else { "" };
        out.push_str("<tr>");
        for (word, column) in f.columns.iter().enumerate() {
            out.push_str(&format!(
                "<td><input type=\"text\" name=\"{key}.{row}.{word}\" value=\"{}\" aria-label=\"{}, row {}\"{tied}{invalid}></td>",
                escape(words.get(word).map(String::as_str).unwrap_or("")),
                escape(column),
                row + 1
            ));
        }
        let remove = if line.is_empty() {
            String::new()
        } else {
            format!("<input type=\"checkbox\" name=\"{key}.{row}.remove\" value=\"on\" aria-label=\"Remove row {}\">", row + 1)
        };
        out.push_str(&format!("<td>{remove}</td></tr>"));
    }
    out.push_str("</tbody></table></div>");
}

/// The line numbers a problem names: "Line 2: ..." or "line 12 is ...",
/// counted from 1, as the jobs write them.
fn lines_named(problem: &str) -> Vec<usize> {
    let words: Vec<&str> = problem.split_whitespace().collect();
    words
        .windows(2)
        .filter(|pair| pair[0].eq_ignore_ascii_case("line"))
        .filter_map(|pair| pair[1].trim_end_matches([':', ',', '.', ';']).parse().ok())
        .collect()
}

/// A line's words for `columns` inputs: one each, the last taking the rest.
fn split_words(line: &str, columns: usize) -> Vec<String> {
    let words: Vec<&str> = line.split_whitespace().collect();
    if columns == 0 || words.len() <= columns {
        return words.into_iter().map(str::to_string).collect();
    }
    let mut cut: Vec<String> = words[..columns - 1].iter().map(|w| w.to_string()).collect();
    cut.push(words[columns - 1..].join(" "));
    cut
}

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
    for line in text.lines() {
        if let Some(block) = &mut code {
            if line.trim_start().starts_with("```") {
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
/// `javascript:` or any other scheme.
fn safe_link(url: &str) -> bool {
    if url.starts_with("//") || url.contains('\\') {
        return false;
    }
    url.starts_with("https://") || url.starts_with('#') || url.starts_with('/') || !url.contains(':')
}

/// Everything the frame around a page needs.
pub struct Frame<'a> {
    pub layout: &'a Layout,
    pub layouts: &'a [Layout],
    /// The menu item this page belongs to, if any (its number in the
    /// layout): it is marked current, and its section is open.
    pub current: Option<usize>,
    pub machine: &'a str,
    pub mode: Mode,
    pub csrf: &'a str,
    pub logged_in: bool,
    /// "auto", "light" or "dark".
    pub theme: &'a str,
    /// Shown above the page: keep, approval, an undo by the timer.
    pub banners: Vec<Node<Action>>,
    /// Load the countdown script (a change waits for Keep).
    pub countdown: bool,
    /// This page's own path, so the layout and theme picker comes back here.
    pub path: &'a str,
    /// The router at a glance, for a skin's box at the top (`look.rs`).
    pub glance: Option<crate::look::Glance>,
}

/// A whole page: head, a skip link, header, menu, banners and body.
pub fn page(title: &str, frame: &Frame, body: &Node<Action>) -> String {
    let mut out = String::with_capacity(16 * 1024);
    let theme = match frame.theme {
        "light" | "dark" => format!(" data-theme=\"{}\"", frame.theme),
        _ => String::new(),
    };
    // The layout's skin (A145, `look.rs`): a class every rule of its
    // stylesheet starts with, and the stylesheet after wick's own.
    let skin = Skin::of(frame.layout);
    let skin_class = skin.map(|s| format!(" class=\"{}\"", s.class())).unwrap_or_default();
    out.push_str(&format!(
        "<!doctype html><html lang=\"en\"{skin_class}{theme}><head><meta charset=\"utf-8\"><meta name=\"viewport\" content=\"width=device-width, initial-scale=1\"><title>{} · wick-router</title><link rel=\"stylesheet\" href=\"/style.css\">",
        escape(title)
    ));
    if let Some(skin) = skin {
        out.push_str(&format!("<link rel=\"stylesheet\" href=\"{}\">", skin.href()));
    }
    if frame.countdown {
        out.push_str("<script src=\"/keep.js\" defer></script>");
    }
    out.push_str("</head><body><a class=\"skip\" href=\"#main\">Skip to the page</a>");
    header(frame, &mut out);
    let shape = frame.layout.frame;
    out.push_str(&format!("<div class=\"frame {}\">", shape_class(shape)));
    if !skin.is_some_and(Skin::menu_on_top) {
        menu(frame, &mut out);
    }
    out.push_str("<main id=\"main\">");
    let mut pen = Pen::new(frame.csrf);
    pen.ids.insert("main".into());
    let mut drawn = String::new();
    draw(body, &mut pen, &mut drawn);
    if !frame.banners.is_empty() {
        let mut aside = String::from("<aside class=\"banners\" aria-label=\"Waiting for you\">");
        for banner in &frame.banners {
            draw(banner, &mut pen, &mut aside);
        }
        aside.push_str("</aside>");
        // The page's own title first, then what waits for the owner.
        let at = drawn.find("</h1>").map_or(0, |end| end + "</h1>".len());
        drawn.insert_str(at, &aside);
    }
    out.push_str(&drawn);
    if skin.is_some_and(Skin::has_help_column) {
        crate::look::help_column(body, &mut out);
    }
    out.push_str("</main></div></body></html>");
    out
}

fn shape_class(shape: Shape) -> &'static str {
    match shape {
        Shape::Tabs => "tabs",
        Shape::Sidebar => "sidebar",
        Shape::Simple => "simple",
    }
}

fn header(frame: &Frame, out: &mut String) {
    let mode = match frame.mode {
        Mode::Observe => "<span class=\"badge neutral\">observe mode: nothing on the machine is changed</span>",
        Mode::Apply => "<span class=\"badge warning\">apply mode</span>",
    };
    let machine = if frame.machine == "simulated" { "<span class=\"badge warning\">simulated machine</span>" } else { "" };
    out.push_str("<header class=\"top\"><a class=\"brand\" href=\"/\">wick-router</a>");
    if let Some(glance) = &frame.glance {
        crate::look::draw_glance(glance, out);
    }
    if Skin::of(frame.layout).is_some_and(Skin::menu_on_top) {
        menu(frame, out);
    }
    out.push_str(&format!("{mode}{machine}<nav class=\"tools\" aria-label=\"Tools\"><a href=\"/\">Status</a><a href=\"/guide\">Guide</a><a href=\"/concepts\">Concepts</a><a href=\"/lifecycle\">How a change happens</a>"));
    if frame.logged_in {
        out.push_str(&format!(
            "<form method=\"post\" action=\"/prefs\" class=\"inline prefs\">{}<input type=\"hidden\" name=\"back\" value=\"{}\"><label>Layout <select name=\"layout\">",
            csrf_field(frame.csrf),
            escape(frame.path)
        ));
        for layout in frame.layouts {
            let selected = if layout.id == frame.layout.id { " selected" } else { "" };
            out.push_str(&format!("<option value=\"{}\"{selected}>{}</option>", escape(&layout.id), escape(&layout.title)));
        }
        out.push_str("</select></label><label>Theme <select name=\"theme\">");
        for theme in ["auto", "light", "dark"] {
            let selected = if theme == frame.theme { " selected" } else { "" };
            out.push_str(&format!("<option value=\"{theme}\"{selected}>{theme}</option>"));
        }
        out.push_str("</select></label><button type=\"submit\" class=\"secondary\">Use</button></form>");
        out.push_str(&format!(
            "<form method=\"post\" action=\"/logout\" class=\"inline\">{}<button type=\"submit\" class=\"secondary\">Log out</button></form>",
            csrf_field(frame.csrf)
        ));
    }
    out.push_str("</nav></header>");
}

/// Where a menu item goes: an old page that held several jobs opens its
/// place page; one that holds one job opens that job's page (and section),
/// carrying the item's number so the page knows where it was opened from;
/// one we do not plan opens its honest page.
pub fn href(layout: &Layout, number: usize, page: &Page) -> String {
    match (&page.job, &page.section) {
        _ if page.is_place() => format!("/old/{}/{number}", path_part(&layout.id)),
        (Some(job), Some(section)) => format!("/c/{}?at={number}#section-{}", path_part(job), path_part(section)),
        (Some(job), None) => format!("/c/{}?at={number}", path_part(job)),
        (None, _) => format!("/old/{}/{number}", path_part(&layout.id)),
    }
}

/// Where one part of a place page is: its anchor on that page.
pub fn part_href(layout: &Layout, number: usize, index: usize) -> String {
    format!("/old/{}/{number}#section-part-{index}", path_part(&layout.id))
}

/// The words a part is listed under: the old page's own, or the job id.
fn part_label(part: &Part) -> &str {
    part.label.as_deref().unwrap_or(&part.job)
}

fn menu(frame: &Frame, out: &mut String) {
    if !frame.logged_in {
        return;
    }
    let layout = frame.layout;
    let items: Vec<_> = layout.items().collect();
    let current_item = frame.current.and_then(|n| layout.item(n));
    let open_section = current_item.and_then(|(section, _)| layout.sections.iter().position(|s| std::ptr::eq(s, section)));
    let on_list = current_item.is_some_and(|(_, page)| page.not_planned.is_some());
    let current_label = current_item.map(|(_, page)| page.label.as_str()).unwrap_or("");
    let shown = |section: &wick_router::layout::Section| -> Vec<(usize, &Page)> {
        items
            .iter()
            .filter(|(_, s, p)| std::ptr::eq(*s, section) && p.job.is_some())
            .filter(|(_, _, p)| !folded(section, &p.label, current_label))
            .map(|(n, _, p)| (*n, *p))
            .collect()
    };
    match layout.frame {
        Shape::Tabs => {
            out.push_str("<nav class=\"menu tabs\" aria-label=\"Menu\"><ul class=\"tabbar\">");
            for (index, section) in layout.sections.iter().enumerate() {
                let Some((first, page)) = shown(section).first().copied() else { continue };
                let current = if Some(index) == open_section { " class=\"current\"" } else { "" };
                out.push_str(&format!(
                    "<li{current}><a href=\"{}\">{}</a></li>",
                    escape(&href(layout, first, page)),
                    escape(&section.label)
                ));
            }
            not_here_link(frame, on_list, out);
            out.push_str("</ul>");
            if let Some(section) = open_section.and_then(|i| layout.sections.get(i)) {
                out.push_str("<ul class=\"subtabs\">");
                for (number, page) in shown(section) {
                    menu_item(frame, number, page, false, out);
                }
                out.push_str("</ul>");
                if let Some((number, page)) = frame.current.zip(current_item.map(|(_, p)| p)).filter(|(_, p)| p.is_place()) {
                    parts_list(layout, number, page, out);
                }
            }
            out.push_str("</nav>");
        }
        Shape::Sidebar | Shape::Simple => {
            let class = if layout.frame == Shape::Sidebar { "sidebar" } else { "simple" };
            out.push_str(&format!("<nav class=\"menu {class}\" aria-label=\"Menu\">"));
            for (index, section) in layout.sections.iter().enumerate() {
                let pages = shown(section);
                if pages.is_empty() {
                    continue;
                }
                // A menu drawn in a skin's top bar opens no section by itself
                // (it would cover the page); each opens when chosen.
                let on_top = Skin::of(layout).is_some_and(Skin::menu_on_top);
                let open = if (Some(index) == open_section && !on_top) || layout.frame == Shape::Simple { " open" } else { "" };
                out.push_str(&format!("<details{open}><summary>{}</summary><ul>", escape(&section.label)));
                for (number, page) in pages {
                    menu_item(frame, number, page, true, out);
                }
                out.push_str("</ul></details>");
            }
            out.push_str("<ul class=\"after\">");
            not_here_link(frame, on_list, out);
            out.push_str("</ul></nav>");
        }
    }
}

/// Is this item a sub-page ("Adblock › Overview") of another item in its
/// section ("Adblock") that is not open now? Then the menu folds it under
/// that item, as the old product shows sub-pages only on their parent's
/// page; it is drawn once the parent or a sibling is the current page.
fn folded(section: &wick_router::layout::Section, label: &str, current: &str) -> bool {
    let Some((parent, _)) = label.split_once(" › ") else { return false };
    let has_parent = section.pages.iter().any(|p| p.label == parent && p.job.is_some());
    let open = current == parent || current.starts_with(&format!("{parent} › "));
    has_parent && !open
}

/// One menu item, marked current when the page belongs to it. In a side
/// menu, the current item that held several jobs lists them under it.
fn menu_item(frame: &Frame, number: usize, page: &Page, with_parts: bool, out: &mut String) {
    let current = frame.current == Some(number);
    let (class, aria) = if current { (" class=\"current\"", " aria-current=\"page\"") } else { ("", "") };
    out.push_str(&format!("<li{class}><a href=\"{}\"{aria}>{}</a>", escape(&href(frame.layout, number, page)), escape(&page.label)));
    if current && with_parts && page.is_place() {
        parts_list(frame.layout, number, page, out);
    }
    out.push_str("</li>");
}

/// The jobs an old page held, each a link to its part of the place page.
fn parts_list(layout: &Layout, number: usize, page: &Page, out: &mut String) {
    out.push_str("<ul class=\"parts\" aria-label=\"On this page\">");
    for (index, part) in page.parts().iter().enumerate() {
        out.push_str(&format!("<li><a href=\"{}\">{}</a></li>", escape(&part_href(layout, number, index)), escape(part_label(part))));
    }
    out.push_str("</ul>");
}

/// The last menu entry: the one list of old items wick-router does not do.
fn not_here_link(frame: &Frame, current: bool, out: &mut String) {
    let count = frame.layout.not_planned_count();
    if count == 0 {
        return;
    }
    let aria = if current { " aria-current=\"page\"" } else { "" };
    let class = if current { " class=\"current not-here\"" } else { " class=\"not-here\"" };
    out.push_str(&format!("<li{class}><a href=\"/old/{}\"{aria}>Not in wick-router ({count})</a></li>", path_part(&frame.layout.id)));
}

/// The stylesheet: theme tokens as CSS variables (light, dark, and the
/// system's choice), then plain rules that read only those variables.
pub fn stylesheet() -> String {
    let vars = |t: &Theme| {
        format!(
            "--background:{};--surface:{};--text:{};--muted:{};--accent:{};--on-accent:{};--border:{};--control:{};--ok:{};--warning:{};--problem:{};--received:{};--sent:{};",
            t.background.hex(),
            t.surface.hex(),
            t.text.hex(),
            t.muted.hex(),
            t.accent.hex(),
            t.on_accent.hex(),
            t.border.hex(),
            t.control.hex(),
            t.ok.hex(),
            t.warning.hex(),
            t.problem.hex(),
            t.received.hex(),
            t.sent.hex()
        )
    };
    let light = ThemeName::Light.tokens();
    let dark = ThemeName::Dark.tokens();
    let s = &light.size;
    format!(
        ":root{{{}--radius:{}px;--gap-sm:{}px;--gap-md:{}px;--padding:{}px;--card:{}px;--content:{}px;--title:{}px;--heading:{}px;--body:{}px;--small:{}px;color-scheme:light}}\n\
@media (prefers-color-scheme: dark){{:root:not([data-theme=light]){{{}color-scheme:dark}}}}\n\
:root[data-theme=dark]{{{}color-scheme:dark}}\n{}",
        vars(light),
        s.radius,
        s.gap_sm,
        s.gap_md,
        s.padding,
        s.card_width,
        s.content_width,
        s.title,
        s.heading,
        s.body,
        s.small,
        vars(dark),
        vars(dark),
        RULES
    )
}

const RULES: &str = "\
*{box-sizing:border-box}\
body{margin:0;background:var(--background);color:var(--text);font:var(--body)/1.5 system-ui,-apple-system,'Segoe UI',sans-serif}\
a{color:var(--accent)}\
h1{font-size:var(--title);margin:0 0 4px}h2{font-size:var(--heading);margin:0 0 8px}\
h3,h4,h5{margin:16px 0 6px}p{margin:4px 0}.muted,small{color:var(--muted);font-size:var(--small)}\
h1,h2,h3,h4,h5,p,li,code,label,summary,.field-name{overflow-wrap:anywhere}\
th small{display:block;font-weight:normal}\
header.top{display:flex;flex-wrap:wrap;gap:var(--gap-sm);align-items:center;padding:10px 16px;border-bottom:1px solid var(--border);background:var(--surface)}\
.brand{font-weight:700;text-decoration:none;color:var(--text);margin-right:8px}\
nav.tools{display:flex;flex-wrap:wrap;gap:var(--gap-sm);align-items:center;margin-left:auto}\
.frame{max-width:var(--content);margin:0 auto;padding:16px;display:grid;gap:var(--gap-md)}\
.frame.sidebar{grid-template-columns:240px minmax(0,1fr)}\
main{display:grid;gap:var(--gap-md);min-width:0}\
.column{display:flex;flex-direction:column}.row{display:flex;flex-wrap:wrap;align-items:center}\
.gap-sm{gap:var(--gap-sm)}.gap-md{gap:var(--gap-md)}\
.card{background:var(--surface);border:1px solid var(--border);border-radius:var(--radius);padding:var(--padding);display:flex;flex-direction:column;gap:var(--gap-sm);min-width:0}\
.badge{display:inline-block;padding:1px 8px;border-radius:999px;border:1px solid currentColor;font-size:var(--small);white-space:nowrap}\
.badge.ok{color:var(--ok)}.badge.warning{color:var(--warning)}.badge.problem{color:var(--problem)}.badge.neutral{color:var(--muted)}\
pre{margin:0;padding:10px;border:1px solid var(--border);border-radius:8px;overflow-x:auto;font-size:var(--small);white-space:pre-wrap;word-break:break-word}\
.table-wrap{overflow-x:auto;max-width:100%}table{border-collapse:collapse;width:100%}\
th,td{text-align:left;vertical-align:top;padding:6px 8px;border-bottom:1px solid var(--border)}\
button,.button{font:inherit;padding:6px 14px;border-radius:8px;border:1px solid var(--control);cursor:pointer;text-decoration:none;display:inline-block}\
.primary{background:var(--accent);color:var(--on-accent);border-color:var(--accent)}.secondary{background:var(--surface);color:var(--text)}\
form.inline{display:inline}form.prefs{display:inline-flex;flex-wrap:wrap;gap:6px;align-items:center}\
form.settings{display:flex;flex-direction:column;gap:var(--gap-md)}\
.field{display:grid;grid-template-columns:minmax(0,1fr) auto;gap:4px 8px;align-items:start}\
.field label,.field .field-name{font-weight:600}.field input,.field select,.field textarea,.field .number,.field>p{grid-column:1/-1}\
input,select,textarea{font:inherit;padding:6px 8px;border-radius:8px;border:1px solid var(--control);background:var(--background);color:var(--text);max-width:100%}\
textarea{width:100%;font-family:ui-monospace,monospace}\
details.help summary{cursor:pointer;width:24px;height:24px;border-radius:50%;border:1px solid var(--control);text-align:center;list-style:none}\
details.help[open]{grid-column:1/-1}details.advanced summary{cursor:pointer;font-weight:600}\
nav.menu ul{list-style:none;margin:0;padding:0}nav.menu a{text-decoration:none}\
nav.menu li.current>a{font-weight:700;color:var(--text)}nav.menu ul.parts{margin:2px 0 4px 12px;font-size:var(--small)}\
.tabs ul.parts{display:flex;flex-wrap:wrap;gap:4px 14px;padding:6px 0;margin:0;border-top:1px solid var(--border)}\
.skip{position:absolute;left:-9999px;top:0}.skip:focus{left:8px;top:8px;z-index:9;background:var(--surface);padding:6px 10px}\
.field small.beside{font-weight:normal}.field .problem{color:var(--problem);grid-column:1/-1}.field.has-problem input,.field.has-problem textarea,.field.has-problem select{border-color:var(--problem)}\
aside.banners{display:grid;gap:var(--gap-md)}\
.field .table-wrap,.field details.lines{grid-column:1/-1}table.rows input[type=text]{width:100%;min-width:6em}details.lines summary{cursor:pointer}\
.tabbar,.subtabs{display:flex;flex-wrap:wrap;gap:4px 14px;padding:6px 0}.subtabs{border-top:1px solid var(--border)}\
nav.sidebar details,nav.simple details{margin-bottom:8px}nav.sidebar li{padding:2px 0 2px 10px}\
nav.simple{display:flex;flex-wrap:wrap;gap:var(--gap-md)}nav.simple li{display:inline-block;margin-right:10px}\
.guide h3{font-size:var(--heading)}.guide table{font-size:var(--small)}\
svg.graph{display:block;max-width:100%}svg.graph .frame-line{stroke:var(--control)}svg.graph .received{stroke:var(--received)}svg.graph .sent{stroke:var(--sent)}\
dl.metrics{display:grid;grid-template-columns:repeat(auto-fill,minmax(170px,1fr));gap:var(--gap-sm);margin:0}dl.metrics .metric{border:1px solid var(--border);border-radius:var(--radius);padding:8px 10px}dl.metrics dt small{display:block;color:var(--muted);font-size:var(--small)}dl.metrics dd{margin:4px 0 0;font-size:var(--heading);font-weight:600;overflow-wrap:anywhere}dl.metrics .ok dd{color:var(--ok)}dl.metrics .problem dd{color:var(--problem)}dl.metrics .warning dd{color:var(--warning);font-size:var(--small);font-weight:400}details.fold>summary{cursor:pointer}\
@media (max-width:720px){.frame.sidebar{grid-template-columns:minmax(0,1fr)}header.top{padding:10px}nav.tools{margin-left:0}.frame{padding:12px}}\
";

/// The countdown on the keep banner. Without it the page still shows the
/// seconds left when it was drawn; with it, the number counts down and the
/// page reloads at zero to show the undo. The banner sits in a labelled
/// `<aside>` with no live region, so a screen reader is not told the number
/// every second.
pub const KEEP_SCRIPT: &str = "\
document.addEventListener('DOMContentLoaded',function(){\
var p=[].slice.call(document.querySelectorAll('aside.banners p')).filter(function(e){return /\\? \\d+ s left$/.test(e.textContent)})[0];\
if(!p){return}var n=parseInt(p.textContent.match(/(\\d+) s left$/)[1],10);\
setInterval(function(){n=Math.max(0,n-1);p.textContent=p.textContent.replace(/\\d+ s left$/,n+' s left');if(n===0){setTimeout(function(){location.reload()},1500)}},1000);});";

#[cfg(test)]
mod tests {
    use super::*;

    fn draw(n: &Node<Action>) -> String {
        let mut out = String::new();
        node(n, "token123", &mut out);
        out
    }

    #[test]
    fn every_string_is_escaped() {
        let hostile = "<svg onload=alert(1)>\"'&";
        let out = draw(&Node::column(vec![Node::body(hostile), Node::badge(hostile, Status::Ok), Node::code(hostile)]));
        assert!(!out.contains("<svg"));
        assert!(out.contains("&lt;svg onload=alert(1)&gt;&quot;&#39;&amp;"));
    }

    #[test]
    fn a_hostile_device_name_in_a_table_cell_stays_text() {
        let table =
            Node::Table { columns: vec![ColumnName::new("name", "<b>")], rows: vec![vec![Node::body("\"><img src=x onerror=alert(1)>")]] };
        let out = draw(&table);
        assert!(!out.contains("<img") && !out.contains("<b>"));
    }

    #[test]
    fn every_form_and_button_carries_the_csrf_token() {
        let fields = vec![Field::new("name", "Name", "SSID", "help", FieldKind::Text { max_len: 32 }, "Wick")];
        let out = draw(&Node::column(vec![
            Node::Form { on_submit: Action::Propose { job: "wireless-network".into() }, fields, submit: "Check".into() },
            Node::button("Keep", Action::Keep, true),
        ]));
        assert_eq!(out.matches("name=\"csrf\" value=\"token123\"").count(), 2);
        assert!(out.contains("action=\"/c/wireless-network\"") && out.contains("action=\"/keep\""));
    }

    #[test]
    fn a_secret_field_is_never_filled_in() {
        let fields = vec![Field::new("password", "Password", "p", "help", FieldKind::Secret { max_len: 63 }, "hunter2hunter2")];
        let out = draw(&Node::Form { on_submit: Action::Keep, fields, submit: "Go".into() });
        assert!(!out.contains("hunter2") && out.contains("type=\"password\""));
    }

    #[test]
    fn each_fields_help_links_to_its_heading_in_the_guide() {
        let fields = vec![Field::new("name", "Network name", "SSID", "help", FieldKind::Text { max_len: 32 }, "")];
        let out = draw(&Node::Form { on_submit: Action::Keep, fields, submit: "Go".into() });
        assert!(out.contains("href=\"#guide-network-name\""));
        assert!(markdown("### Network name\n").contains("id=\"guide-network-name\""));
    }

    #[test]
    fn a_list_with_named_words_is_drawn_as_rows_with_blank_rows_to_add() {
        let lines = FieldKind::Lines { example: "game tcp 3074 10.77.0.20".into(), max_lines: 64 };
        let doors = Field::new("doors", "Doors", "port forwards", "help", lines, "game tcp 3074 10.77.0.20:3075 extra").rows(&[
            "name",
            "tcp, udp or both",
            "outside door",
            "device address",
        ]);
        let out = draw(&Node::Form { on_submit: Action::Keep, fields: vec![doors], submit: "Go".into() });
        assert!(out.contains("name=\"doors.0.0\" value=\"game\""));
        assert!(out.contains("name=\"doors.0.3\" value=\"10.77.0.20:3075 extra\""), "the last word takes the rest");
        assert!(out.contains("name=\"doors.0.remove\""));
        assert!(out.contains(&format!("name=\"doors.{BLANK_ROWS}.0\" value=\"\"")), "blank rows to add");
        assert!(out.contains("Type the lines instead") && out.contains("<textarea id=\"f-doors-lines\" name=\"doors\""));
        assert!(out.contains("<table class=\"rows\" id=\"f-doors\" aria-labelledby=\"f-doors-name\">"));
    }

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
    }

    fn field(key: &str, label: &str) -> Field {
        Field::new(key, label, "", "help", FieldKind::Text { max_len: 18 }, "")
    }

    #[test]
    fn two_forms_with_the_same_field_key_get_different_ids_and_each_label_names_its_own() {
        let form = |job: &str, label: &str| Node::Form {
            on_submit: Action::Propose { job: job.into() },
            fields: vec![field("address", label)],
            submit: "Check".into(),
        };
        let out = draw_page(&Node::column(vec![form("uplink", "Fixed address"), form("home-network", "Router address")]));
        assert!(out.contains("<label for=\"f-address\">Fixed address</label>"), "{out}");
        assert!(out.contains("<label for=\"f-address-2\">Router address</label>"), "{out}");
        assert!(out.contains("<input type=\"text\" id=\"f-address-2\" name=\"address\""));
    }

    #[test]
    fn a_repeated_anchor_is_numbered_too() {
        let out = draw_page(&Node::column(vec![Node::anchor("status"), Node::anchor("status")]));
        assert!(out.contains("id=\"section-status\"") && out.contains("id=\"section-status-2\""));
    }

    /// Draw a tree with one pen, as a page does.
    fn draw_page(n: &Node<Action>) -> String {
        let mut out = String::new();
        super::draw(n, &mut Pen::new("token123"), &mut out);
        out
    }

    #[test]
    fn advanced_details_open_when_a_field_inside_has_a_problem() {
        let mut quiet = field("most", "Most devices").advanced();
        let closed = draw(&Node::Form { on_submit: Action::Keep, fields: vec![quiet.clone()], submit: "Go".into() });
        assert!(closed.contains("<details class=\"advanced\"><summary>"));
        quiet.problem = Some("Most devices must be at least 1.".into());
        let open = draw(&Node::Form { on_submit: Action::Keep, fields: vec![quiet], submit: "Go".into() });
        assert!(open.contains("<details class=\"advanced\" open><summary>"), "{open}");
    }

    #[test]
    fn a_problem_in_a_list_drawn_as_rows_is_tied_to_the_rows_and_marks_the_line_it_names() {
        let lines = FieldKind::Lines { example: "tv 02:00:00:00:00:01".into(), max_lines: 9 };
        let mut fixed =
            Field::new("fixed", "Fixed addresses", "", "help", lines, "tv 02:00:00:00:00:01\nzz zz:00").rows(&["name", "hardware address"]);
        fixed.problem = Some("Line 2: zz:00 is not a hardware address.".into());
        let out = draw(&Node::Form { on_submit: Action::Keep, fields: vec![fixed], submit: "Go".into() });
        assert!(out.contains("name=\"fixed.1.1\" value=\"zz:00\" aria-label=\"hardware address, row 2\" aria-describedby=\"f-fixed-note f-fixed-problem\" aria-invalid=\"true\""), "{out}");
        assert!(out.contains("name=\"fixed.0.1\" value=\"02:00:00:00:00:01\" aria-label=\"hardware address, row 1\" aria-describedby=\"f-fixed-note f-fixed-problem\">"));
        assert!(
            out.contains("<span class=\"field-name\" id=\"f-fixed-name\">Fixed addresses"),
            "the name labels the rows, not a hidden box"
        );
        assert!(!out.contains("<label for=\"f-fixed\""));
        assert_eq!(lines_named("Line 2: x Line 12: y; line 3 is bad"), [2, 12, 3]);
    }

    #[test]
    fn links_within_the_page_go_to_a_section_or_a_field() {
        assert_eq!(target(&Action::to_section("learn")), ("GET", "#section-learn".to_string()));
        assert_eq!(
            target(&Action::ToField { key: "lease_seconds".into() }),
            ("GET", "#f-leaseseconds".to_string()),
            "the same id the field is drawn with"
        );
    }

    #[test]
    fn the_pages_title_comes_before_the_banners() {
        let layouts = wick_router::layout::built_in(&wick_router::registry::all_ids()).unwrap_or_default();
        let frame = Frame {
            layout: &layouts[0],
            layouts: &layouts,
            current: None,
            machine: "simulated",
            mode: Mode::Observe,
            csrf: "t",
            logged_in: true,
            theme: "auto",
            banners: vec![Node::card(vec![Node::body("An agent asks")])],
            countdown: false,
            path: "/",
            glance: None,
        };
        let out = page("Status", &frame, &Node::column(vec![Node::title("Status"), Node::body("now")]));
        let (h1, aside) = (out.find("<h1>Status</h1>"), out.find("<aside class=\"banners\""));
        assert!(h1.is_some() && aside.is_some() && h1 < aside, "{out}");
    }

    #[test]
    fn long_words_wrap_instead_of_pushing_the_page_sideways() {
        assert!(stylesheet().contains("h1,h2,h3,h4,h5,p,li,code,label,summary,.field-name{overflow-wrap:anywhere}"));
    }

    #[test]
    fn the_stylesheet_has_both_palettes_from_the_tokens() {
        let css = stylesheet();
        assert!(css.contains(&format!("--background:{}", ThemeName::Light.tokens().background.hex())));
        assert!(css.contains(&format!("--background:{}", ThemeName::Dark.tokens().background.hex())));
        assert!(css.contains("prefers-color-scheme: dark"));
        assert!(css.contains(&format!("--sent:{}", ThemeName::Light.tokens().sent.hex())), "the graph lines come from the tokens");
    }
}
