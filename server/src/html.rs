//! The HTML renderer: turns a page's view tree into HTML. Its parts, each
//! a file of its own (ARCH-10):
//!
//! - this file: the tree drawn as HTML (cards, tables, forms, fields), and
//!   the addresses an [`Action`] becomes;
//! - [`frame`]: the frame around a page (head, skip link, bar, menu,
//!   banners) the chosen layout asks for;
//! - [`markdown`]: the guide's Markdown, safely;
//! - `rows`: a list drawn as rows; `stylesheet`: the one stylesheet;
//! - escaping is `crate::escape`, below both this and the skins.
//!
//! Safety rules, kept by all of them:
//!
//! - **Every string is escaped** ([`escape`]) before it is written into
//!   HTML, text and attributes alike. Strings from the network (device names,
//!   network names, the guide) are never trusted to be HTML.
//! - **No raw HTML from anyone.** The guide's Markdown is made from a small
//!   subset, escaping everything else; a link may only go to `https://`, to
//!   a path on this server, or to a part of this page.
//! - **Links and forms come from actions**, never from strings: an
//!   [`Action`] becomes a fixed path built from our own ids, and every form
//!   carries the CSRF token.
//! - **No inline script or style.** The page loads `/style.css`, its
//!   layout's skin if it names one, and, only while a change waits for
//!   Keep, `/keep.js`; the content security policy forbids anything else.
//!   Without JavaScript everything still works.
//! - **Every id once.** The [`Pen`] remembers every id written on a page and
//!   gives a repeated one a number (`f-address-2`), so each label names its
//!   own field (docs/judging UI3-04, WCAG 1.3.1 and 4.1.2).
//!
//! Colours and sizes come only from the theme tokens (`wick_core::theme`).
//! A column says what it holds (`ColumnKind`), so the renderer reads no
//! column's words (ARCH-8). In a skin every control stays the plain one its
//! stylesheet was written for, and a skin may ask for an on and off pair
//! (K-13). The tests of a whole page (frame, tree and stylesheet together)
//! stay here, beside the tree they draw.

use std::collections::BTreeSet;

use wick_core::field::{number_words, LONGEST_LIST_LINE};
use wick_core::{Action, ColumnKind, ColumnName, Field, FieldKind, Gap, Level, Node, Status, TextRole};
use wick_router::layout::{Frame as Shape, Layout, Page, Part};

use crate::config::Mode;
use crate::look::Skin;

mod frame;
pub mod icons;
mod markdown;
mod rows;
mod stylesheet;
#[cfg(feature = "learn")]
mod svg;

#[cfg(test)]
use frame::shape_class;
pub use frame::*;
pub use markdown::markdown;

#[cfg(test)]
use stylesheet::{closing, minify, scope_selector, scoped, top_level, BASE, SKINNED, STYLE, UNSKINNED};
pub use stylesheet::{dash_stylesheet, stylesheet};

pub use crate::escape::escape;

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
        // A field's own control is named by its id; any other part of the
        // page by its anchor.
        Action::ToSection { section } if section.starts_with(wick_core::screen::FIELD_ID_START) => {
            ("GET", format!("#{}", path_part(section)))
        }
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
    /// A skin draws this page (A145): every control stays the plain one
    /// its stylesheet was written for (a list, not segments; a checkbox,
    /// not a switch).
    plain_controls: bool,
    /// Drawing inside a table cell: a number keeps its unit on its line.
    in_cell: bool,
    /// The skin draws on and off as a pair of choices (K-13, `Skin::toggle_as_pair`).
    toggle_pair: bool,
}

impl<'a> Pen<'a> {
    pub fn new(csrf: &'a str) -> Pen<'a> {
        Pen { csrf, ids: BTreeSet::new(), plain_controls: false, in_cell: false, toggle_pair: false }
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
            // A short value in a table's cell ("-46 dBm", "Wi-Fi (wlp3s0)")
            // stays on one line, so a column never sets it letter by letter.
            let short = pen.in_cell && text.chars().count() <= SHORT_VALUE;
            let (open, close) = match (role, short) {
                (TextRole::Title, _) => ("<h1>", "</h1>"),
                (TextRole::Heading, _) => ("<h2>", "</h2>"),
                (TextRole::Body, false) => ("<p>", "</p>"),
                (TextRole::Body, true) => ("<p class=\"nowrap\">", "</p>"),
                (TextRole::Muted, false) => ("<p class=\"muted\">", "</p>"),
                (TextRole::Muted, true) => ("<p class=\"muted nowrap\">", "</p>"),
                // Inline, so it is read with the words it stands beside.
                (TextRole::Spoken, _) => ("<span class=\"spoken\">", "</span>"),
            };
            out.push_str(open);
            if pen.in_cell {
                out.push_str(&escape(&keep_together(text)));
            } else {
                out.push_str(&escape(text));
            }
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
            // One child after the summary, so every engine can fold it (UX-28).
            out.push_str(&format!("<details class=\"fold\"><summary>{}</summary><div class=\"folded\">", escape(summary)));
            for child in children {
                draw(child, pen, out);
            }
            out.push_str("</div></details>");
        }
    }
}

/// A job's numbers as a description list, one group per number: its plain
/// name with the expert term beside it (small print, and on hover), then
/// its value with the unit. Good or bad news is a class on the group
/// (`ok`, `problem`, `warning` for a number nobody could read); the value's
/// own words say it too ("up", "not known: ..."), so colour is never the
/// only sign. A number nobody could read shows a dash (its words stay for
/// screen readers), and why is said once under the tiles, with their names.
fn metrics(items: &[wick_core::Metric], out: &mut String) {
    out.push_str("<dl class=\"metrics\">");
    let mut unknown: Vec<(&str, Vec<&str>)> = Vec::new();
    // A value that is a sentence is said under the tiles, in the card's
    // words; its tile says so (UX-45: a tile holds a figure).
    let mut said: Vec<(&str, String)> = Vec::new();
    for metric in items {
        if let wick_core::metric::Reading::Unknown(why) = &metric.reading {
            match unknown.iter_mut().find(|(reason, _)| reason == why) {
                Some((_, names)) => names.push(&metric.plain),
                None => unknown.push((why, vec![&metric.plain])),
            }
        }
        let (status, term, plain, value) =
            (status_class(metric.status()), escape(&metric.term), escape(&metric.plain), escape(&metric.reading.text()));
        let sentence = matches!(&metric.reading, wick_core::metric::Reading::State { words, .. } if words.chars().count() > SHORT_VALUE);
        if sentence {
            said.push((&metric.plain, metric.reading.text()));
        }
        let status = if sentence { format!("{status} said") } else { status.to_string() };
        out.push_str(&format!(
            "<div class=\"metric {status}\"><dt title=\"{plain}: {term}\"><span class=\"name\">{plain}</span> <small>{term}</small></dt><dd>{value}</dd></div>"
        ));
    }
    out.push_str("</dl>");
    for (name, words) in said {
        out.push_str(&format!("<p>{}: {}</p>", escape(name), escape(&words)));
    }
    for (why, names) in unknown {
        out.push_str(&format!("<p class=\"muted\">— {}: not known: {}</p>", escape(&names.join(", ")), escape(why)));
    }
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

/// Does pressing this undo or take something away? Then it is drawn red,
/// so it is never mistaken for the way forward.
fn destructive(action: &Action) -> bool {
    match action {
        Action::Undo | Action::Decline { .. } => true,
        Action::Admin { act } => matches!(act.as_str(), "revoke" | "sign-out-everywhere"),
        _ => false,
    }
}

fn button(label: &str, action: &Action, primary: bool, csrf: &str, out: &mut String) {
    let (method, path) = target(action);
    let class = match (primary, destructive(action)) {
        (true, _) => "primary",
        (false, true) => "secondary destructive",
        (false, false) => "secondary",
    };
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
    // How each column is drawn: numbers right-aligned, digit under digit;
    // a plan's "now" and "after Apply" tinted as what goes and what comes.
    let looks: Vec<&str> = (0..columns.len())
        .map(|index| match columns[index].kind {
            ColumnKind::Before => "was",
            ColumnKind::After => "will",
            _ if index > 0 && numeric_column(rows, index) => "num",
            _ if index > 0 && column_all(rows, index, timestamp) => "time",
            _ => "",
        })
        .collect();
    // Names and their values (what, expert term, now) are drawn as a list:
    // the name with its expert term under it, the value beside it.
    let pairs = columns.len() == 3 && columns[1].kind == ColumnKind::Term;
    // A table of records (many columns, most of them words: devices, every
    // option) reads as a list of records where its card is narrow
    // (style.css); each cell then says its column's name (UX-27).
    let numbers = looks.iter().filter(|look| **look == "num").count();
    let words = numbers * 2 < columns.len();
    let records = words && columns.len() >= FEWEST_RECORD_COLUMNS;
    // In a list of records a column that holds a sentence in any row is
    // wide in every row, so each fact sits in one place in every record
    // (UX-53).
    let wide: Vec<bool> = (0..columns.len()).map(|index| records && rows.iter().any(|row| row.get(index).is_some_and(sentence))).collect();
    // A table of three columns reads as a list on a phone (style.css).
    let class = if looks.contains(&"was") && looks.contains(&"will") {
        " class=\"diff\""
    } else if pairs {
        " class=\"pairs three\""
    } else if columns.len() == 3 {
        " class=\"three\""
    } else if records && columns.len() < RECORD_COLUMNS {
        " class=\"records few\""
    } else if records {
        " class=\"records\""
    } else {
        ""
    };
    out.push_str(&format!("<div class=\"table-wrap\"><table{class}><thead><tr>"));
    for (column, look) in columns.iter().zip(&looks) {
        let class = if look.is_empty() { String::new() } else { format!(" class=\"{look}\"") };
        // The expert word under the plain one, unless the plain one already
        // says it ("driver / driver", "expert term / term": K-36).
        let twice = column.plain.to_lowercase().contains(&column.expert.to_lowercase());
        let expert = if twice { String::new() } else { format!("<small>{}</small>", escape(&column.expert)) };
        out.push_str(&format!("<th scope=\"col\"{class}>{}{expert}</th>", escape(&column.plain)));
    }
    out.push_str("</tr></thead><tbody>");
    let was_in_cell = std::mem::replace(&mut pen.in_cell, true);
    for row in rows {
        out.push_str("<tr>");
        for (index, cell) in row.iter().enumerate() {
            // The first cell names the row: a header for screen readers.
            let look = looks.get(index).copied().unwrap_or("");
            let look = if wide.get(index).copied().unwrap_or(false) { format!("{look} wide").trim().to_string() } else { look.to_string() };
            let mut class = if look.is_empty() { String::new() } else { format!(" class=\"{look}\"") };
            if let Some(column) = columns.get(index).filter(|_| records) {
                class.push_str(&format!(" data-label=\"{}\"", escape(&column.plain)));
            }
            if index == 0 {
                out.push_str("<th scope=\"row\">");
                draw(cell, pen, out);
                out.push_str("</th>");
            } else {
                out.push_str(&format!("<td{class}>"));
                draw(cell, pen, out);
                out.push_str("</td>");
            }
        }
        out.push_str("</tr>");
    }
    pen.in_cell = was_in_cell;
    out.push_str("</tbody></table></div>");
}

/// Does this cell hold words longer than a short value (a sentence, or a
/// column of them)?
fn sentence(cell: &Node<Action>) -> bool {
    match cell {
        Node::Text { text, .. } => text.chars().count() > SHORT_VALUE,
        Node::Column { children, .. } => children.iter().any(sentence),
        _ => false,
    }
}

/// Is every filled cell of this column a moment written as ISO 8601
/// ("2026-12-01T01:03:20Z")? Such a column never breaks a moment in two.
fn column_all(rows: &[Vec<Node<Action>>], index: usize, test: fn(&str) -> bool) -> bool {
    let texts: Vec<&str> = rows
        .iter()
        .filter_map(|row| match row.get(index) {
            Some(Node::Text { text, .. } | Node::Code { text }) => Some(text.trim()),
            _ => None,
        })
        .filter(|text| !matches!(*text, "" | "-"))
        .collect();
    !texts.is_empty() && texts.iter().all(|text| test(text))
}

fn timestamp(text: &str) -> bool {
    let bytes = text.as_bytes();
    bytes.len() >= 16 && bytes[..4].iter().all(u8::is_ascii_digit) && bytes[4] == b'-' && bytes[7] == b'-' && bytes[10] == b'T'
}

/// The longest text a table's cell keeps on one line, in characters.
const SHORT_VALUE: usize = 16;

/// From this many columns, a table whose columns are mostly words is a
/// table of records: a list of them where its card is narrow (UX-27).
const RECORD_COLUMNS: usize = 6;

/// From this many such columns it is a list where its card is a phone's
/// (`few`: four or five columns fit a desk's card as a table).
const FEWEST_RECORD_COLUMNS: usize = 4;

/// A number and the short word after it ("-111 dBm", "3600 s", "2 more")
/// joined by a space that never breaks, so a narrow column cannot leave a
/// unit on a line of its own.
fn keep_together(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut previous = ' ';
    for (index, c) in text.char_indices() {
        if c == ' ' && previous.is_ascii_digit() {
            let word: String = text[index + 1..].chars().take_while(|w| !w.is_whitespace()).collect();
            let word = word.trim_end_matches([',', '.', ';', ':', ')']);
            let unit = !word.is_empty() && word.chars().count() <= 8 && word.chars().all(|w| w.is_alphabetic() || "%/µ".contains(w));
            out.push(if unit { '\u{a0}' } else { ' ' });
        } else {
            out.push(c);
        }
        previous = c;
    }
    out
}

/// Is every filled cell of this column one number, maybe with a short
/// unit ("15 dBm", "-63", "8.0 Mbit/s")? Addresses, ranges and words are not.
fn numeric_column(rows: &[Vec<Node<Action>>], index: usize) -> bool {
    let texts: Vec<&str> = rows
        .iter()
        .filter_map(|row| match row.get(index) {
            Some(Node::Text { text, .. } | Node::Code { text }) => Some(text.trim()),
            _ => None,
        })
        .collect();
    // An empty cell, or a dash for "none", is no word against the column.
    let filled: Vec<&str> = texts.iter().copied().filter(|text| !matches!(*text, "" | "-" | "\u{2013}" | "\u{2014}")).collect();
    !filled.is_empty() && texts.len() == rows.len() && filled.iter().all(|text| numeric(text))
}

fn numeric(text: &str) -> bool {
    let body = text.strip_prefix(['-', '+', '\u{2212}']).unwrap_or(text);
    let end = body.find(|c: char| !(c.is_ascii_digit() || c == '.' || c == ',')).unwrap_or(body.len());
    let (number, unit) = body.split_at(end);
    let unit_ok = unit.is_empty()
        || (unit.starts_with(' ') && unit.len() <= 10 && !unit.contains(|c: char| c.is_ascii_digit() || "()[]:".contains(c)));
    number.contains(|c: char| c.is_ascii_digit()) && number.matches('.').count() <= 1 && unit_ok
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
        // section opens when a field inside it has one, and when the form
        // has nothing else (the form is the reason to come, P-4).
        let alone = advanced.len() == fields.len();
        let open = if alone || advanced.iter().any(|f| f.problem.is_some()) { " open" } else { "" };
        out.push_str(&format!("<details class=\"advanced\"{open}><summary>Advanced details</summary><div class=\"folded\">"));
        for f in advanced {
            field(f, pen, out);
        }
        out.push_str("</div></details>");
    }
    // The button bar under a form (a wrapper the skins draw as a bar).
    let class = if destructive(action) { "primary destructive" } else { "primary" };
    out.push_str(&format!("<div class=\"actions\"><button class=\"{class}\" type=\"submit\">{}</button></div></form>", escape(submit)));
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
    let id = pen.unique(&format!("{}{}", wick_core::screen::FIELD_ID_START, path_part(&f.key)), FIELD_ID_ENDS);
    let name = escape(&f.key);
    let mut notes: Vec<String> = match &f.kind {
        FieldKind::Lines { example, max_lines } => {
            vec![format!(
                "One per line, at most {max_lines}, each at most {LONGEST_LIST_LINE} bytes. For example: <code>{}</code>",
                escape(example)
            )]
        }
        FieldKind::Number { min, max, unit } => vec![format!("Takes {}.", escape(&number_words(*min, *max, unit)))],
        _ => Vec::new(),
    };
    if let Some(default) = &f.default {
        notes.push(format!("Default: {}", escape(default)));
    }
    // What describes the control: its note and its problem, when it has them.
    let described: Vec<String> = [(!notes.is_empty(), "note"), (f.problem.is_some(), "problem")]
        .iter()
        .filter(|(has, _)| *has)
        .map(|(_, part)| format!("{id}-{part}"))
        .collect();
    let invalid = if f.problem.is_some() { " aria-invalid=\"true\"" } else { "" };
    // Rows put the focus on their own first cell to fill (`rows::draw`).
    let focus = if f.autofocus && f.columns.is_empty() { " autofocus" } else { "" };
    let tied = if described.is_empty() { String::new() } else { format!(" aria-describedby=\"{}\"", described.join(" ")) };
    let extra = format!("{tied}{invalid}{focus}");
    let as_rows = matches!(f.kind, FieldKind::Lines { .. }) && !f.columns.is_empty();
    let as_segments = !pen.plain_controls && segmented(f);
    // A group of rows or of segments has no single input to label: its
    // name names the group (`aria-labelledby`).
    let named = as_rows || as_segments || (pen.toggle_pair && f.kind == FieldKind::Toggle);
    let kind = match f.kind {
        FieldKind::Toggle => " is-toggle",
        _ if as_segments => " is-choice",
        _ => "",
    };
    let problem = if f.problem.is_some() { " has-problem" } else { "" };
    out.push_str(&format!("<div class=\"field{kind}{problem}\">"));
    if named {
        out.push_str(&format!("<span class=\"field-name\" id=\"{id}-name\">{}", escape(&f.label)));
    } else {
        out.push_str(&format!("<label for=\"{id}\">{}", escape(&f.label)));
    }
    if let Some(beside) = &f.beside {
        out.push_str(&format!(" <small class=\"beside\">{}</small>", escape(beside)));
    }
    out.push_str(if named { "</span>" } else { "</label>" });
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
                "<span class=\"number\"><input type=\"number\" id=\"{id}\" name=\"{name}\" value=\"{}\" min=\"{min}\" max=\"{max}\" inputmode=\"numeric\"{extra}> <span class=\"unit\">{}</span></span>",
                escape(&f.value),
                escape(unit)
            ));
        }
        FieldKind::Choice { options } if as_segments => {
            out.push_str(&format!("<div class=\"segmented\" role=\"radiogroup\" id=\"{id}\" aria-labelledby=\"{id}-name\"{extra}>"));
            for option in options {
                let checked = if option.value == f.value { " checked" } else { "" };
                out.push_str(&format!(
                    "<label><input type=\"radio\" name=\"{name}\" value=\"{}\"{checked}><span>{}</span></label>",
                    escape(&option.value),
                    escape(&option.label)
                ));
            }
            out.push_str("</div>");
        }
        FieldKind::Choice { options } => {
            out.push_str(&format!("<select id=\"{id}\" name=\"{name}\"{extra}><button type=\"button\"><selectedcontent></selectedcontent></button>"));
            for option in options {
                let selected = if option.value == f.value { " selected" } else { "" };
                out.push_str(&format!("<option value=\"{}\"{selected}>{}</option>", escape(&option.value), escape(&option.label)));
            }
            out.push_str("</select>");
        }
        FieldKind::Toggle => toggle(f, &id, &name, &extra, pen, out),
        FieldKind::Lines { max_lines, .. } if as_rows => {
            rows::draw(f, &id, &described, *max_lines, out);
            out.push_str(&format!(
                "<details class=\"lines\"><summary>Type the lines instead</summary><div class=\"folded\"><textarea id=\"{id}-lines\" name=\"{name}\" rows=\"5\" spellcheck=\"false\" aria-labelledby=\"{id}-name\"{tied}>{}</textarea></div></details>",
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
    // The "?" after its control, as it is drawn: the Tab key goes name,
    // control, help.
    let guide_link = if f.in_guide { format!("<a href=\"#{}\">More in the guide</a>", slug(&f.label)) } else { String::new() };
    out.push_str(&format!(
        "<details class=\"help\"><summary aria-label=\"Help for {}\">?</summary><div class=\"help-body\"><p>{}</p><p class=\"muted\">{}</p>{guide_link}</div></details>",
        escape(&f.label),
        escape(&f.help),
        escape(&f.expert),
    ));
    if !notes.is_empty() {
        out.push_str(&format!("<p class=\"muted\" id=\"{id}-note\">{}</p>", notes.join(" ")));
    }
    // A dot and red words; the field says it is invalid to a screen reader.
    if let Some(problem) = &f.problem {
        out.push_str(&format!("<p class=\"problem\" id=\"{id}-problem\">{}</p>", escape(problem)));
    }
    out.push_str("</div>");
}

/// The most options, and the longest option, drawn as a row of segments
/// (radio buttons side by side) instead of a drop-down list.
const MOST_SEGMENTS: usize = 4;
const LONGEST_SEGMENT: usize = 16;

/// Is this choice short enough to show every option at once, as segments?
/// Only when one option is chosen now: a drop-down list always sends an
/// answer, and a row of segments must too.
/// An on and off setting: a switch in wick's look, a checkbox in a skin,
/// or a pair of choices where the skin asks for it (K-13: DD-WRT's Enable
/// and Disable). The checkbox sends "off" from a hidden input when it is
/// not ticked; a pair always sends one of its two.
fn toggle(f: &Field, id: &str, name: &str, extra: &str, pen: &Pen, out: &mut String) {
    let on = f.value == "on";
    let checked = |yes: bool| if yes { " checked" } else { "" };
    if pen.toggle_pair {
        out.push_str(&format!(
            "<span class=\"pair\" role=\"radiogroup\" aria-labelledby=\"{id}-name\"><label><input type=\"radio\" id=\"{id}\" name=\"{name}\" value=\"on\"{}{extra}> Enable</label><label><input type=\"radio\" name=\"{name}\" value=\"off\"{}{extra}> Disable</label></span>",
            checked(on),
            checked(!on)
        ));
        return;
    }
    let switch = if pen.plain_controls { "" } else { " class=\"switch\" role=\"switch\"" };
    out.push_str(&format!(
        "<input type=\"hidden\" name=\"{name}\" value=\"off\"><input type=\"checkbox\"{switch} id=\"{id}\" name=\"{name}\" value=\"on\"{}{extra}>",
        checked(on)
    ));
}

fn segmented(f: &Field) -> bool {
    match &f.kind {
        FieldKind::Choice { options } => {
            (2..=MOST_SEGMENTS).contains(&options.len())
                && options.iter().all(|o| o.label.chars().count() <= LONGEST_SEGMENT)
                && options.iter().any(|o| o.value == f.value)
        }
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use wick_core::{theme, ThemeName};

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

    /// UI-26: a field a page asks for first (the password asked again) takes
    /// the focus when the page opens; no other field does.
    #[test]
    fn a_field_asked_for_first_takes_the_focus() {
        let asked = Field::new("password", "Password", "p", "help", FieldKind::Secret { max_len: 63 }, "").current_password().autofocus();
        let out = draw(&Node::Form { on_submit: Action::Keep, fields: vec![asked], submit: "Go".into() });
        assert!(out.contains("autocomplete=\"current-password\" autofocus>"), "{out}");
        let plain = Field::new("name", "Name", "SSID", "help", FieldKind::Text { max_len: 32 }, "");
        assert!(!draw(&Node::Form { on_submit: Action::Keep, fields: vec![plain], submit: "Go".into() }).contains("autofocus"));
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
        assert!(out.contains(&format!("name=\"doors.{}.0\" value=\"\"", rows::BLANK_ROWS)), "blank rows to add");
        assert!(out.contains("Type the lines instead") && out.contains("<textarea id=\"f-doors-lines\" name=\"doors\""));
        assert!(out.contains("<table class=\"rows\" id=\"f-doors\" aria-labelledby=\"f-doors-name\">"));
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
        let basic = field("name", "Name");
        let mut quiet = field("most", "Most devices").advanced();
        let closed = draw(&Node::Form { on_submit: Action::Keep, fields: vec![basic.clone(), quiet.clone()], submit: "Go".into() });
        assert!(closed.contains("<details class=\"advanced\"><summary>"));
        quiet.problem = Some("Most devices must be at least 1.".into());
        let open = draw(&Node::Form { on_submit: Action::Keep, fields: vec![basic, quiet], submit: "Go".into() });
        assert!(open.contains("<details class=\"advanced\" open><summary>"), "{open}");
    }

    #[test]
    fn an_unfilled_cell_is_empty_with_its_mark_and_a_suggested_row_takes_the_focus() {
        let lines = FieldKind::Lines { example: "game tcp 25565 10.77.0.50".into(), max_lines: 9 };
        let doors = Field::new("doors", "Doors", "", "help", lines, "web tcp 80 10.77.0.2\nprinter tcp ? 10.77.0.150")
            .rows(&["name", "tcp, udp or both", "outside door", "device address"])
            .autofocus();
        let out = draw(&Node::Form { on_submit: Action::Keep, fields: vec![doors], submit: "Go".into() });
        assert!(
            out.contains("<input type=\"text\" name=\"doors.1.2\" value=\"\" placeholder=\"?\" aria-label=\"outside door, row 2\""),
            "{out}"
        );
        assert_eq!(out.matches("autofocus").count(), 1, "{out}");
        assert!(out.contains("aria-label=\"outside door, row 2\" aria-describedby=\"f-doors-note\" autofocus>"), "{out}");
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
        assert_eq!(rows::cells_named("Line 2: x Line 12: y; line 3 is bad", &[]), [(2, None), (12, None), (3, None)]);
        // UI-16: a problem that names a row's column marks that cell only,
        // and a column of fixed words is a choice.
        let lines = FieldKind::Lines { example: "game tcp 25565 10.77.0.50".into(), max_lines: 9 };
        let mut doors = Field::new("doors", "Doors", "", "help", lines, "game tcp 25565 10.77.0.999")
            .rows(&["name", "tcp, udp or both", "outside door", "device address"])
            .column_choices(1, &["tcp", "udp", "both"]);
        doors.problem = Some("Row 1, device address: \"10.77.0.999\" is not an IPv4 address.".into());
        let out = draw(&Node::Form { on_submit: Action::Keep, fields: vec![doors], submit: "Go".into() });
        let table = out.split("</table>").next().unwrap_or("");
        assert_eq!(table.matches("aria-invalid=\"true\"").count(), 1, "one cell of the rows: {out}");
        // UI-33: the folded box of lines is not marked too; the cell says it.
        let folded = out.split("<textarea").nth(1).and_then(|t| t.split('>').next()).unwrap_or("");
        assert!(!folded.contains("aria-invalid"), "{folded}");
        assert!(out.contains("name=\"doors.0.3\" value=\"10.77.0.999\" aria-label=\"device address, row 1\" aria-describedby=\"f-doors-note f-doors-problem\" aria-invalid=\"true\""), "{out}");
        assert!(out.contains("<select name=\"doors.0.1\" aria-label=\"tcp, udp or both, row 1\" aria-describedby=\"f-doors-note f-doors-problem\"><option value=\"\"></option><option value=\"tcp\" selected>tcp</option><option value=\"udp\">udp</option><option value=\"both\">both</option></select>"), "{out}");
        assert_eq!(
            rows::cells_named("Rows 1 and 3, device address: x. Row 4: y", &["name", "device address"]),
            [(1, Some(1)), (3, Some(1)), (4, None)]
        );
        // K-37: one problem on several lines names them all.
        assert_eq!(rows::cells_named("Lines 1, 3 and 4: bad. Line 7: worse", &[]), [(1, None), (3, None), (4, None), (7, None)]);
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
            role: Some(crate::roles::Role::Admin),
            theme: "auto",
            glass: true,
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
        let scope = ".wick ";
        let selectors: Vec<String> = ["h1", "h2", "h3", "h4", "h5", "p", "li", "code", "label", "summary", ".field-name"]
            .iter()
            .map(|s| format!("{scope}{s}"))
            .collect();
        assert!(
            stylesheet().contains(&format!("{}{{overflow-wrap:break-word}}", selectors.join(","))),
            "a long word breaks where it would overflow, never inside a column's words (UX-3)"
        );
        assert!(rules_for(".row > p:not(.nowrap)").contains("min-width: 0"), "a paragraph in a row may shrink, so its long word wraps");
        assert!(stylesheet().contains(":where(:root[data-skin]) h1,:where(:root[data-skin]) h2"), "and on a skinned page, from the base");
    }

    #[test]
    fn the_stylesheet_has_both_palettes_from_the_tokens() {
        let css = stylesheet();
        assert!(css.contains(&format!("--background:{}", ThemeName::Light.tokens().background.hex())));
        assert!(css.contains(&format!("--background:{}", ThemeName::Dark.tokens().background.hex())));
        assert!(css.contains("prefers-color-scheme: dark"));
        assert!(css.contains(&format!("--sent:{}", ThemeName::Light.tokens().sent.hex())), "the graph lines come from the tokens");
    }

    #[test]
    fn the_stylesheet_is_small_and_asks_for_nothing_from_elsewhere() {
        let css = stylesheet();
        assert!(!css.contains("/*"), "comments are taken out");
        assert!(!css.contains("  "), "runs of spaces are taken out");
        assert!(!css.contains("url(") && !css.contains("@import") && !css.contains("@font-face"), "no picture, font or sheet is fetched");
        assert!(css.len() < 96 * 1024, "{} bytes (about 12 KB compressed; the scoping prefix repeats)", css.len());
        assert_eq!(css.matches('{').count(), css.matches('}').count(), "every rule is closed");
        // The Dashboard's look is its own file, loaded on /live only.
        let dash = dash_stylesheet();
        assert!(!css.contains("--d-ink") && dash.contains("--d-ink"), "the dash rules are only in /dash.css");
        assert!(!dash.contains("/*") && dash.starts_with(".wick"), "minified and scoped like the look");
    }

    #[test]
    fn the_stylesheet_honours_what_the_reader_asks_for() {
        let css = stylesheet();
        for asked in
            ["prefers-reduced-motion: reduce", "prefers-reduced-transparency: reduce", "prefers-contrast: more", "forced-colors: active"]
        {
            assert!(css.contains(asked), "{asked}");
        }
        assert!(css.contains("@view-transition{navigation: auto}"), "pages change smoothly");
        assert!(css.contains(&format!("--spring:{}", theme::SPRING.css_linear(theme::SPRING_POINTS))), "springs come from the tokens");
    }

    #[test]
    fn minify_keeps_the_rules_and_drops_the_rest() {
        assert_eq!(minify("/* note */\na  b {\n  color: red;\n}\n\n.c > d, e { x: 1 }"), "a b{color: red;}.c>d,e{x: 1}");
    }

    #[cfg(feature = "skins")]
    #[test]
    fn a_page_names_its_layout_for_a_skin_to_hang_on() {
        let layouts = wick_router::layout::built_in(&wick_router::registry::all_ids()).unwrap_or_default();
        for layout in &layouts {
            let frame = Frame {
                layout,
                layouts: &layouts,
                current: None,
                machine: "simulated",
                mode: Mode::Observe,
                csrf: "t",
                logged_in: true,
                role: Some(crate::roles::Role::Admin),
                theme: "dark",
                glass: true,
                banners: Vec::new(),
                countdown: false,
                path: "/guide",
                glance: None,
            };
            let out = page("Guide", &frame, &Node::column(vec![Node::title("Guide")]));
            let skin = Skin::of(layout)
                .map_or_else(|| " class=\"wick\"".to_string(), |s| format!(" class=\"{}\" data-skin=\"{}\"", s.class(), s.name()));
            let opening = format!("<html lang=\"en\"{skin} data-layout=\"{}\" data-theme=\"dark\">", shape_class(layout.frame));
            assert!(out.contains(&opening), "{opening}\n{out}");
            let marked = if Skin::of(layout).is_some() {
                "<a href=\"/learn\" aria-current=\"page\">Learn</a>"
            } else {
                "<a href=\"/learn\" class=\"sign-guide\" aria-current=\"page\"><span>Learn</span></a>"
            };
            assert!(out.contains(marked), "the view in use is marked");
            if Skin::of(layout).is_some() {
                assert!(out.contains("<option value=\"dark\" selected>dark</option>"), "a skin keeps the plain list");
                assert!(!out.contains("class=\"modes\""), "a skin keeps the top bar it was drawn for");
            } else {
                assert!(out.contains("<input type=\"radio\" name=\"theme\" value=\"dark\" checked>"), "the theme in use is chosen");
            }
        }
    }

    #[test]
    fn a_skinned_page_draws_plain_controls() {
        use wick_core::Choice;
        let band = Field::new(
            "band",
            "Band",
            "",
            "help",
            FieldKind::Choice { options: vec![Choice::new("5", "5 GHz"), Choice::new("2.4", "2.4 GHz")] },
            "5",
        );
        let on = Field::new("on", "Wi-Fi on", "", "help", FieldKind::Toggle, "on");
        let mut pen = Pen::new("t");
        pen.plain_controls = true;
        let mut out = String::new();
        super::draw(&Node::Form { on_submit: Action::Keep, fields: vec![band, on], submit: "Go".into() }, &mut pen, &mut out);
        assert!(out.contains("<select id=\"f-band\"") && !out.contains("segmented"), "{out}");
        assert!(out.contains("<input type=\"checkbox\" id=\"f-on\"") && !out.contains("role=\"switch\""), "{out}");
        assert!(out.contains("<div class=\"actions\"><button class=\"primary\" type=\"submit\">Go</button></div>"));
        // K-13: a skin that asks for it draws on and off as a pair of
        // choices, as DD-WRT's Enable and Disable; Tabs asks, Side menu not.
        let on = Field::new("on", "Wi-Fi on", "", "help", FieldKind::Toggle, "on");
        let mut pen = Pen::new("t");
        pen.plain_controls = true;
        pen.toggle_pair = true;
        let mut out = String::new();
        super::draw(&Node::Form { on_submit: Action::Keep, fields: vec![on], submit: "Go".into() }, &mut pen, &mut out);
        assert!(
            out.contains("<span class=\"pair\" role=\"radiogroup\" aria-labelledby=\"f-on-name\"><label><input type=\"radio\" id=\"f-on\" name=\"on\" value=\"on\" checked> Enable</label><label><input type=\"radio\" name=\"on\" value=\"off\"> Disable</label></span>"),
            "{out}"
        );
        assert!(!out.contains("type=\"checkbox\"") && !out.contains("value=\"off\"><input"), "no checkbox and no hidden off: {out}");
        assert!(Skin::BlueTabs.toggle_as_pair() && !Skin::DarkBar.toggle_as_pair());
        let narrow = Skin::BlueTabs.css().split("@media (max-width: 720px) {").nth(1).unwrap_or("");
        assert!(
            narrow.contains(".skin-blue-tabs main .pair label { display: inline-flex; align-items: center; min-block-size: 44px;"),
            "a finger's room on a phone"
        );
    }

    #[test]
    fn the_skins_base_and_wicks_look_never_reach_each_other() {
        let css = stylesheet();
        assert!(css.contains(":where(:root[data-skin]) .card{"), "the base reaches skinned pages only");
        assert!(css.contains(".wick .card{"), "the glass reaches the other pages only");
        let look = scoped(&minify(STYLE), UNSKINNED);
        for kept_out in [".glance", ".help-column", "skin-"] {
            assert!(!look.contains(kept_out), "wick's look leaves {kept_out} to the skins");
        }
        let base = scoped(&minify(BASE), SKINNED);
        for (css, scope) in [(&look, UNSKINNED), (&base, SKINNED)] {
            let mut unscoped = Vec::new();
            every_selector(css, &mut unscoped, scope);
            assert!(unscoped.is_empty(), "unscoped: {unscoped:?}");
        }
    }

    /// Every selector of every rule (inside `@media` and the like too) that
    /// does not name `scope`.
    fn every_selector(css: &str, unscoped: &mut Vec<String>, scope: &str) {
        let mut rest = css;
        while let Some(open) = rest.find('{') {
            let prelude = rest[..open].trim();
            let close = closing(rest, open);
            if prelude.starts_with("@media") || prelude.starts_with("@supports") || prelude.starts_with("@starting-style") {
                every_selector(&rest[open + 1..close], unscoped, scope);
            } else if !prelude.starts_with('@') {
                unscoped.extend(top_level(prelude, ',').into_iter().filter(|s| !s.contains(scope)).map(str::to_string));
            }
            rest = &rest[close + 1..];
        }
    }

    /// An element with a view-transition name stops the glass inside it
    /// from blurring what is behind (it becomes a backdrop root), so names
    /// go only on leaves: a link, the page's title; the top bar only where
    /// nothing inside it is glass (720 px and wider).
    #[test]
    fn view_transition_names_sit_only_on_leaves() {
        fn walk(css: &str, media: &str, named: &mut Vec<(String, String)>) {
            let mut rest = css;
            while let Some(open) = rest.find('{') {
                let prelude = rest[..open].trim();
                let close = closing(rest, open);
                let body = &rest[open + 1..close];
                if prelude.starts_with("@media") || prelude.starts_with("@supports") {
                    walk(body, &format!("{media}{prelude}"), named);
                } else if !prelude.starts_with('@')
                    && body.contains("view-transition-name:")
                    && !body.contains("view-transition-name: none")
                {
                    named.extend(top_level(prelude, ',').into_iter().map(|s| (s.trim().to_string(), media.to_string())));
                }
                rest = &rest[close + 1..];
            }
        }
        let mut named = Vec::new();
        walk(&minify(STYLE), "", &mut named);
        assert!(!named.is_empty());
        for (selector, media) in named {
            let last = selector.rsplit([' ', '>']).next().unwrap_or("");
            let leaf = last.starts_with('a') || last.starts_with("h1");
            let wide_bar = selector == "header.top" && media.contains("min-width: 720px");
            assert!(leaf || wide_bar, "a view-transition name on a possible ancestor of glass: {selector} {media}");
        }
    }

    #[test]
    fn a_number_keeps_its_unit_and_a_moment_stays_whole_in_a_table() {
        assert_eq!(keep_together("-111 dBm, 160 MHz"), "-111\u{a0}dBm, 160\u{a0}MHz");
        assert_eq!(keep_together("149 (this network)"), "149 (this network)");
        let out = draw(&Node::Table {
            columns: vec![ColumnName::new("name", "n"), ColumnName::new("until", "lease expiry")],
            rows: vec![vec![Node::body("tv 2"), Node::muted("2026-12-01T01:03:20Z")]],
        });
        assert!(out.contains("<td class=\"time\">") && !out.contains("tv\u{a0}2"), "{out}");
    }

    /// Every declaration wick's look gives a selector written exactly so
    /// (in any rule whose selector list holds it, at any media), joined.
    #[test]
    fn the_tab_key_goes_name_control_help_and_notes_sit_under_the_control() {
        // The "?" comes after its control, where it is drawn, and an error
        // is small red words after a dot (UX-11).
        let mut name = field("ssid", "Network name");
        name.problem = Some("At most 32 letters.".into());
        let out = draw(&Node::Form { on_submit: Action::Keep, fields: vec![name], submit: "Go".into() });
        let control = out.find("<input type=\"text\"").unwrap_or(usize::MAX);
        let help = out.find("<details class=\"help\">").unwrap_or(0);
        assert!(control < help, "{out}");
        assert!(out.contains("<p class=\"problem\" id=\"f-ssid-problem\">At most 32 letters.</p>"), "{out}");
        // From 720 px: name, control and "?" in three columns, the "?" 12 px
        // from a text field; notes and errors only under the control.
        let columns = rules_for(".field.is-toggle").replace(' ', "");
        for part in ["grid-template-columns:minmax(9rem,15rem)minmax(0,34rem)28px", "justify-content:start", "column-gap:12px"] {
            assert!(columns.contains(part), "{part} in {columns}");
        }
        assert!(rules_for(".field > :is(p, .problem, details.lines)").replace(' ', "").contains("grid-column:2/3"));
        let error = rules_for(".field .problem").replace(' ', "");
        assert!(error.contains("font-size:var(--small)") && error.contains("color:var(--problem)"), "{error}");
        assert!(rules_for(".field .problem::before").replace(' ', "").contains("width:6px"));
        let marked = rules_for(".field.has-problem :is(input, select, textarea)").replace(' ', "");
        assert!(
            marked.contains("border:1.5pxsolidvar(--problem)") && marked.contains("box-shadow:0003pxrgb(var(--problem-rgb)/.14)"),
            "{marked}"
        );
    }

    #[test]
    fn a_button_is_as_wide_as_its_words_and_a_rows_actions_are_quiet() {
        // A row's actions are the accent's words, 28 px tall, no fill; a
        // coarse finger still gets 44 px (UX-19).
        let row = rules_for("td :is(button, .button)").replace(' ', "");
        for part in
            ["min-height:28px", "font-size:var(--small)", "font-weight:500", "color:var(--accent)", "background:none", "box-shadow:none"]
        {
            assert!(row.contains(part), "{part} in {row}");
        }
        assert!(rules_for("td .row:has(> :is(button, .button, form.inline))").replace(' ', "").contains("gap:12px"));
        assert!(rules_for("td :is(button, .button)::after").replace(' ', "").contains("inset:-8px0"));
        // From 720 px a button is as wide as its words, never its card's.
        for parent in ["form > button", ".card > .button"] {
            assert!(rules_for(parent).replace(' ', "").contains("align-self:flex-start"), "{parent}");
        }
        // The primary is one flat colour with a highlight and a small
        // shadow: no glow under it.
        assert!(!STYLE.contains("--btn-primary-glow"));
        assert!(minify(STYLE).replace(' ', "").contains("--btn-primary-fill:var(--primary);"));
        let primary = rules_for(".primary").replace(' ', "");
        assert!(primary.contains("box-shadow:inset01px0rgb(255255255/.28),01px2pxrgb(var(--shadow)/.18)"), "{primary}");
    }

    /// UX-51: a fold's slot has one column no wider than its card, so a
    /// wide table or code well scrolls inside its wrap, never the page.
    #[test]
    fn an_open_fold_never_widens_the_page() {
        assert!(rules_for("details::details-content").contains("grid-template-columns: minmax(0,1fr)"));
        assert!(rules_for("details > :not(summary)").contains("min-width: 0"));
    }

    /// UX-53: in a list of records a column that holds a sentence in any
    /// row is wide in every row, so each fact sits in one place.
    #[test]
    fn a_records_facts_line_up_from_record_to_record() {
        let names = ["name", "address", "how", "signal", "hardware address", "until"];
        let columns: Vec<ColumnName> = names.iter().map(|n| ColumnName::new(n, n)).collect();
        let row = |how: &str| vec![Node::body("a"), Node::body("b"), Node::body(how), Node::body("d"), Node::body("e"), Node::body("f")];
        let out = draw(&Node::Table { columns, rows: vec![row("not seen now (address still lent)"), row("Wi-Fi")] });
        assert_eq!(out.matches("<td class=\"wide\" data-label=\"how\">").count(), 2, "{out}");
        assert!(
            rules_for(".records tr > td.wide").contains("grid-column: span 2")
                || minify(STYLE).contains(".records tr>td.wide{grid-column: span 2}")
        );
    }

    /// UX-54: the Keep line has one inset all round and a corner concentric
    /// with its buttons'.
    #[test]
    fn the_keep_line_has_even_insets_and_concentric_corners() {
        let card = rules_for("aside.keep > .card");
        assert!(
            card.contains("padding: var(--keep-inset)") && card.contains("--keep-radius: calc(var(--btn-height) / 2 + var(--keep-inset))"),
            "{card}"
        );
        assert!(!card.contains("6px 6px 6px 22px"));
    }

    /// UX-45: a tile holds a figure; a value that is a sentence is said
    /// under the tiles, its tile saying so (its words kept for a screen
    /// reader).
    #[test]
    fn a_sentence_is_said_under_the_tiles_not_in_one() {
        use wick_core::metric::Reading;
        let items = vec![
            wick_core::Metric::new(
                "best",
                "A better channel",
                "advice",
                Reading::State { words: "stay on channel 149 at 80 MHz".into(), good: Some(true) },
            ),
            wick_core::Metric::new("on", "Wi-Fi", "state", Reading::State { words: "on".into(), good: Some(true) }),
        ];
        let out = draw(&Node::Metrics { items });
        assert!(out.contains("<div class=\"metric ok said\">"), "{out}");
        assert!(out.contains("</dl><p>A better channel: stay on channel 149 at 80 MHz</p>"), "{out}");
        assert!(out.contains("<div class=\"metric ok\"><dt title=\"Wi-Fi: state\">"), "a short value stays a figure: {out}");
        assert!(rules_for("dl.metrics .said dd").contains("font-size: 0"));
    }

    /// UX-50's rest: a sheet's outline flows out of its button (a clip from
    /// the button's capsule to the whole sheet, opening and closing); the
    /// light caught at a floating layer's edge is drawn still, and is none
    /// in every calm mode.
    #[test]
    fn a_sheet_flows_out_of_its_button_and_the_glass_catches_light() {
        let css = minify(STYLE);
        assert!(
            css.contains("form.prefs[popover]{clip-path: inset(0 0 calc(100% - var(--btn-height)) calc(100% - 11rem) round 999px)}"),
            "the desk sheet starts as its button"
        );
        assert!(css.contains("form.prefs:popover-open{clip-path: inset(0 round var(--radius-card))}"));
        assert!(
            css.contains("nav.menu.simple[popover]{clip-path: inset(calc(100% - 56px) 0 0 calc(100% - 72px) round 999px)}"),
            "the menu starts as its tab"
        );
        assert!(rules_for("header.top::before").contains("background: var(--glint),var(--bar-rim)"));
        assert!(!css.contains("glint-slides"), "the light does not travel: it would repaint the glass every frame");
        for calm in ["@media (prefers-reduced-transparency: reduce)", "@media (prefers-contrast: more)", ":root[data-glass=off]"] {
            let at = css.find(calm);
            assert!(at.is_some_and(|at| css[at..].contains("--glint: none;--glint-in: none")), "{calm}");
        }
    }

    /// A switch and a select answer the pointer, as a button does.
    #[test]
    fn a_switch_and_a_select_answer_the_pointer() {
        let css = minify(STYLE);
        let hover = &css[css.find("@media (hover: hover) and (pointer: fine)").unwrap_or(0)..];
        assert!(hover.contains("input.switch:not(:disabled):not(:checked):hover{background:"), "{hover}");
        assert!(hover.contains("select:not(:disabled):hover{background-color:"));
    }

    fn rules_for(selector: &str) -> String {
        fn walk(css: &str, selector: &str, out: &mut String) {
            let mut rest = css;
            while let Some(open) = rest.find('{') {
                let prelude = rest[..open].trim();
                let close = closing(rest, open);
                let body = &rest[open + 1..close];
                if prelude.starts_with('@') {
                    if prelude.starts_with("@media") || prelude.starts_with("@supports") {
                        walk(body, selector, out);
                    }
                } else if top_level(prelude, ',').iter().any(|s| s.trim() == selector) {
                    out.push_str(body);
                    out.push(';');
                }
                rest = &rest[close + 1..];
            }
        }
        let mut out = String::new();
        walk(&minify(STYLE), &minify(selector), &mut out);
        out
    }

    fn simple_frame<'a>(layouts: &'a [Layout], path: &'a str) -> Frame<'a> {
        let layout = layouts.iter().find(|l| l.frame == Shape::Simple).unwrap_or(&layouts[0]);
        Frame {
            layout,
            layouts,
            current: Some(1),
            machine: "simulated",
            mode: Mode::Observe,
            csrf: "t",
            logged_in: true,
            role: Some(crate::roles::Role::Admin),
            theme: "auto",
            glass: true,
            banners: Vec::new(),
            countdown: false,
            path,
            glance: None,
        }
    }

    /// UX-2: wherever you are, the bar says which page this is and a tab
    /// opens the menu (a popover: Escape and a tap outside close it, with no
    /// script); from 1024 px the menu is a sticky rail at the left.
    #[test]
    fn every_screen_says_where_you_are_and_opens_the_menu() {
        let layouts = wick_router::layout::built_in(&wick_router::registry::all_ids()).unwrap_or_default();
        let frame = simple_frame(&layouts, "/c/wireless-network");
        let out = page("Wireless network", &frame, &Node::column(vec![Node::title("Wireless network")]));
        assert!(out.contains("<a class=\"page-title\" href=\"#main\" tabindex=\"-1\" aria-hidden=\"true\">Wireless network</a>"), "{out}");
        assert!(out.contains("popovertarget=\"menu\""), "a tab opens the menu: {out}");
        assert!(out.contains("<nav class=\"menu simple\" aria-label=\"Menu\" id=\"menu\" popover>"), "{out}");
        let rail = rules_for(".frame.simple > nav.menu.simple");
        for wanted in ["position: sticky", "top: var(--sticky-top)", "display: block"] {
            assert!(rail.contains(wanted), "the menu rail has {wanted}: {rail}");
        }
        // The rail's column only where there is a rail (a page with no
        // menu, such as the live speeds, keeps the whole width: UX-24).
        assert!(rules_for(".frame.simple:has(> nav.menu.simple)").contains("grid-template-columns: var(--sidebar) minmax(0,1fr)"));
    }

    /// UX-26, UX-39: a change waiting for Keep is one line of its own,
    /// first in the page (so it can float in sight for the whole page),
    /// fixed over the tab bar on a phone and stuck under the bar from
    /// 720 px; the other banners stay under the title and never stick; the
    /// line lifts its shadow only once the page moves under it.
    #[test]
    fn a_change_waiting_for_keep_stays_in_sight() {
        let layouts = wick_router::layout::built_in(&wick_router::registry::all_ids()).unwrap_or_default();
        let mut frame = simple_frame(&layouts, "/c/wireless-network");
        frame.banners =
            vec![Node::card(vec![Node::body("development mode")]), wick_core::screen::keep_banner(89, 90, "Gatekeeper", "gatekeeper")];
        let out = page("Wireless network", &frame, &Node::column(vec![Node::title("Wireless network")]));
        assert!(out.contains("<main id=\"main\"><aside class=\"banners keep\" aria-label=\"Waiting for Keep\" data-of=\"90\"><section class=\"card\"><div class=\"row gap-sm\"><p>Keep the change to Gatekeeper? 89 s left</p>"), "{out}");
        assert!(out.contains("</h1><aside class=\"banners\" aria-label=\"Waiting for you\"><section class=\"card\"><p>development mode</p></section></aside>"), "{out}");
        let line = rules_for("aside.keep");
        assert!(
            line.contains("position: fixed") && line.contains("position: sticky") && line.contains("top: calc(var(--bar-bottom) + 8px)"),
            "{line}"
        );
        assert!(!minify(STYLE).contains("aside.banners:has(form){position: sticky"), "no other banner sticks");
        assert!(rules_for("aside.keep > .card").contains("animation-timeline: scroll(root)"), "the float shadow only while it floats");
        assert!(rules_for("aside.keep .row > p").contains("font-variant-numeric: tabular-nums"));
    }

    /// UX-39: the keep window drains as a 2 px bar: the aside says the
    /// window's length, the script sets what is left through the CSSOM (no
    /// inline style), the bar shows only while the script runs it, and never
    /// under reduced motion.
    #[test]
    fn the_keep_window_drains_as_a_bar() {
        let layouts = wick_router::layout::built_in(&wick_router::registry::all_ids()).unwrap_or_default();
        let mut frame = simple_frame(&layouts, "/");
        frame.banners = vec![wick_core::screen::keep_banner(70, 90, "Gatekeeper", "gatekeeper")];
        let out = page("Status", &frame, &Node::column(vec![Node::title("Status")]));
        assert!(out.contains("<aside class=\"banners keep\" aria-label=\"Waiting for Keep\" data-of=\"90\">"), "{out}");
        assert!(KEEP_SCRIPT.contains("aside.style.setProperty('--keep-left'"), "the CSSOM, which the policy allows");
        assert!(!out.contains("style=\""), "no inline style");
        let bar = rules_for("aside.keep > .card::after");
        assert!(bar.contains("scale: var(--keep-left,1) 1") && bar.contains("opacity: 0"), "{bar}");
        assert!(rules_for("aside.keep[data-running] > .card::after").contains("opacity: .9"));
        let css = minify(STYLE);
        let still = &css[css.find("@media (prefers-reduced-motion: reduce)").unwrap_or(0)..];
        assert!(still.contains("aside.keep>.card::after{display: none}"), "no moving bar");
    }

    /// UI-30 (WCAG 2.2.1): the countdown is quiet, but once, near its end,
    /// a polite live region says how long is left; at zero the page comes
    /// back at its title, not at the top of the bar.
    #[test]
    fn the_keep_countdown_warns_once_before_it_ends() {
        let layouts = wick_router::layout::built_in(&wick_router::registry::all_ids()).unwrap_or_default();
        let mut frame = simple_frame(&layouts, "/");
        frame.countdown = true;
        frame.banners = vec![wick_core::screen::keep_banner(89, 90, "Gatekeeper", "gatekeeper")];
        let out = page("Status", &frame, &Node::column(vec![Node::title("Status")]));
        let region = format!(
            "<p class=\"spoken\" id=\"keep-warning\" aria-live=\"polite\" data-at=\"{KEEP_WARNING_SECONDS}\" data-say=\"{KEEP_WARNING_SECONDS} seconds left to keep the change. Press Keep, or it is undone.\"></p>"
        );
        assert!(out.contains(&format!("<aside class=\"banners keep\" aria-label=\"Waiting for Keep\" data-of=\"90\">{region}")), "{out}");
        frame.countdown = false;
        assert!(!page("Status", &frame, &Node::column(vec![Node::title("Status")])).contains("keep-warning"), "no countdown, no warning");
        for part in ["getElementById('keep-warning')", "w.dataset.say", "history.replaceState(null, '', '#main')"] {
            assert!(KEEP_SCRIPT.contains(part), "the script has {part}");
        }
        for css in [STYLE, BASE] {
            assert!(css.contains(
                ".spoken { position: absolute; width: 1px; height: 1px; overflow: hidden; clip-path: inset(50%); white-space: nowrap }"
            ));
        }
    }

    /// UI-14: one thing, one name. The gatekeeper's presets are "Hardening
    /// presets" on their page, so Simple's menu says the same.
    #[test]
    fn simples_menu_calls_the_presets_what_their_page_does() {
        let layouts = wick_router::layout::built_in(&wick_router::registry::all_ids()).unwrap_or_default();
        let out = page("Status", &simple_frame(&layouts, "/"), &Node::column(vec![Node::title("Status")]));
        assert!(out.contains(">Hardening presets</a>") && !out.contains("Safety rules ("), "{out}");
    }

    /// UI-22: the keyboard meets things in the order the eye does. At a
    /// desk Simple's rail is left of the page, so it comes before `main` in
    /// the page, right after the bar; the skip link is the first stop.
    #[test]
    fn the_menu_comes_before_the_page_it_sits_beside() {
        let layouts = wick_router::layout::built_in(&wick_router::registry::all_ids()).unwrap_or_default();
        let out =
            page("Wireless network", &simple_frame(&layouts, "/c/wireless-network"), &Node::column(vec![Node::title("Wireless network")]));
        let (Some(skip), Some(menu), Some(main)) = (out.find("class=\"skip\""), out.find("<nav class=\"menu simple\""), out.find("<main"))
        else {
            panic!("a skip link, a menu and a page: {out}");
        };
        assert!(skip < menu && menu < main, "skip link, then the menu, then the page: {out}");
        // A narrow browser with no popovers draws the sheet in place: under the page, as before.
        assert!(rules_for(".frame.simple > nav.menu.simple").contains("order: 1"), "the in-place menu stays last");
    }

    /// UX-14, UI-15: layout and theme is a sheet in the top layer (a
    /// popover: Escape and a tap outside close it, focus goes back to its
    /// button, no script), dimming the page; on a phone it rises over the
    /// tab bar with a handle.
    #[test]
    fn the_layout_and_theme_sheet_is_a_popover_that_dims_the_page() {
        let layouts = wick_router::layout::built_in(&wick_router::registry::all_ids()).unwrap_or_default();
        let out = page("Status", &simple_frame(&layouts, "/"), &Node::column(vec![Node::title("Status")]));
        assert!(
            out.contains("<button type=\"button\" class=\"secondary display-tab\" popovertarget=\"layout-theme\"><span>Layout and theme</span></button>"),
            "{out}"
        );
        assert!(
            out.contains(
                "<form method=\"post\" action=\"/prefs\" class=\"prefs\" id=\"layout-theme\" popover aria-label=\"Layout and theme\">"
            ),
            "{out}"
        );
        assert!(!out.contains("<details class=\"display\">"));
        assert!(rules_for("form.prefs::backdrop").contains("var(--scrim"));
        let sheet = rules_for("form.prefs[popover]").replace(' ', "");
        for part in [
            "position:fixed",
            "inset:auto8pxcalc(8px+env(safe-area-inset-bottom))",
            "border-radius:var(--radius-sheet)",
            "var(--sheet-fill)",
        ] {
            assert!(sheet.contains(part), "{part} in {sheet}");
        }
        let handle = rules_for("form.prefs[popover]::after").replace(' ', "");
        assert!(handle.contains("width:36px") && handle.contains("height:5px"), "{handle}");
        assert!(theme::LIGHT.css().contains("--scrim:0.32;") && theme::DARK.css().contains("--scrim:0.5;"));
        assert!(rules_for(":root").replace(' ', "").contains("--sheet-fill:rgb(var(--surface-rgb)/var(--sheet-alpha))"));
        assert!(rules_for("nav.menu.simple[popover]").contains("var(--sheet-fill)"), "the menu's sheet is the same sheet");
    }

    /// UX-13: a sheet leaves by the way it came (150 ms, kept in the top
    /// layer until it is gone); on a phone it rises from below with the
    /// bouncy spring; a select's list drops below its button when it fits
    /// and grows from its centre.
    #[test]
    fn sheets_come_and_go_by_the_same_path() {
        for sheet in ["form.prefs[popover]", "nav.menu.simple[popover]"] {
            let rules = rules_for(sheet);
            for part in ["display var(--exit-ms) allow-discrete", "overlay var(--exit-ms) allow-discrete", "opacity: 0"] {
                assert!(rules.contains(part), "{sheet} has {part}: {rules}");
            }
            assert!(rules.contains("translate: 0 24px"), "{sheet} leaves downwards on a phone: {rules}");
        }
        for open in ["form.prefs:popover-open", "nav.menu.simple:popover-open"] {
            assert!(
                rules_for(open).contains("translate var(--spring-bounce-ms) var(--spring-bounce)"),
                "{open} rises with the bouncy spring"
            );
        }
        let list = rules_for("::picker(select)");
        for part in ["position-try-order: normal", "transform-origin: center", "scale: .98"] {
            assert!(list.contains(part), "{part}: {list}");
        }
    }

    /// UX-15: on a phone every tab is a sign over a word, 56 px, and a
    /// page no tool owns lights the Menu tab: one tab is always current.
    #[cfg(all(feature = "learn", feature = "household", feature = "developer"))]
    #[test]
    fn every_tab_has_a_sign_and_one_tab_is_current() {
        let layouts = wick_router::layout::built_in(&wick_router::registry::all_ids()).unwrap_or_default();
        let tools = |path: &str| {
            let out = page("A page", &simple_frame(&layouts, path), &Node::column(vec![Node::title("A page")]));
            out.split("<nav class=\"tools\"").nth(1).and_then(|t| t.split("</nav>").next()).unwrap_or("").to_string()
        };
        let job = tools("/c/wireless-network");
        assert!(job.contains("<button type=\"button\" class=\"menu-tab sign-menu\" popovertarget=\"menu\" aria-current=\"true\"><span>Menu</span></button>"), "{job}");
        assert_eq!(job.matches("aria-current").count(), 1, "{job}");
        let status = tools("/");
        assert!(status.contains("<a href=\"/control\" class=\"sign-status\" aria-current=\"page\"><span>Control</span></a>"), "{status}");
        assert_eq!(status.matches("aria-current").count(), 1, "{status}");
        let tab = rules_for("nav.tools :is(a, .menu-tab)").replace(' ', "");
        for part in ["min-height:56px", "flex-direction:column", "font-size:var(--caption)", "font-weight:500", "white-space:nowrap"] {
            assert!(tab.contains(part), "{part} in {tab}");
        }
        let sign = rules_for("nav.tools :is(a, .menu-tab)::before").replace(' ', "");
        assert!(sign.contains("width:24px") && sign.contains("height:24px") && sign.contains("mask:var(--sign)"), "{sign}");
        for name in ["status", "live", "guide", "home", "state", "menu"] {
            assert!(rules_for(&format!("nav.tools .sign-{name}")).contains("--sign:"), "a sign for {name}");
        }
        assert!(rules_for("nav.tools .menu-tab[aria-current]").contains("var(--lens)"));
        // K-73: a view's word fits a phone's tab under its sign whole: nine
        // letters at most (views.rs checks each), and all four fit.
        assert!(status.contains("<a href=\"/dev\" class=\"sign-state\"><span>Developer</span></a>"), "{status}");
        assert!(
            rules_for("nav.tools :is(a, .menu-tab)").contains("flex-basis: auto"),
            "on the narrowest phones a tab is as wide as its word"
        );
    }

    /// UX-16: names and their values (what, expert term, now) read as a
    /// list at every width, at most 44rem wide, so a value sits beside its
    /// name; a plan's changes are as narrow; a table of numbers stays a
    /// table.
    #[test]
    fn a_name_and_its_value_sit_together() {
        let pairs = Node::Table {
            columns: vec![ColumnName::new("what", "setting"), ColumnName::term(), ColumnName::new("now", "value")],
            rows: vec![vec![Node::body("Network name"), Node::muted("SSID"), Node::body("home")]],
        };
        assert!(draw_page(&pairs).contains("<table class=\"pairs three\">"), "{}", draw_page(&pairs));
        let numbers = Node::Table {
            columns: vec![
                ColumnName::new("connection", "interface"),
                ColumnName::new("received", "rx bytes"),
                ColumnName::new("sent", "tx bytes"),
            ],
            rows: Vec::new(),
        };
        assert!(!draw_page(&numbers).contains("pairs"), "a table of numbers stays a table");
        for table in ["table.pairs", "table.diff"] {
            assert!(rules_for(table).replace(' ', "").contains("max-width:44rem"), "{table}");
        }
        let row = rules_for("table.pairs > tbody > tr").replace(' ', "");
        assert!(row.contains("grid-template-columns:min(40%,16rem)minmax(0,1fr)"), "{row}");
        assert!(rules_for("table.pairs > tbody > tr > :nth-child(2)").replace(' ', "").contains("font-size:var(--caption)"));
    }

    /// UX-8: every size on the page is a step of the scale (no size worked
    /// out from another), every weight one of four; a card's name is the
    /// 22 / 20 step and a heading under a card's name 17; small text sets
    /// its own tracking instead of inheriting the body's.
    #[test]
    fn one_type_scale_is_used() {
        let css = minify(STYLE);
        for off in [
            "font-weight: 650",
            "font-weight: 550",
            "calc(var(--heading) *",
            "calc(var(--title) *",
            "calc(var(--body) *",
            "1.06em",
            ".95em",
            "14px/1",
            "font-size: 14px",
        ] {
            assert!(!css.contains(off), "{off}");
        }
        assert!(rules_for("h2").contains("font-size: var(--heading-lg)"));
        assert!(rules_for(".card > .row:first-child > a:first-child:not(.button)").contains("font-size: var(--heading-lg)"));
        assert!(rules_for(".card:has(> .row:first-child > a:first-child:not(.button)) > h2").contains("font-size: var(--heading)"));
        for small in ["thead th", "dl.metrics dt", ".guide table"] {
            assert!(rules_for(small).contains("letter-spacing: var(--small-tracking)"), "{small}");
        }
        assert!(rules_for("samp").contains("font-size: max(12px,.92em)"), "mono at .92 of its line, never under 12 (UX-42)");
    }

    /// UI-7: every word a skin draws reads at 4.5:1 on what it sits on, by
    /// day and by night: the side menu's grey notes, its badges' and its
    /// buttons' white words, the tabs' names. The skins keep their look.
    #[test]
    fn a_skins_words_read() {
        use theme::Rgb;
        let hex = |s: &str| u32::from_str_radix(s.get(..6).unwrap_or(""), 16).ok().map(|v| Rgb((v >> 16) as u8, (v >> 8) as u8, v as u8));
        // A token's values in a skin's stylesheet, in order: by day, then
        // by night (the dark block is written twice).
        let values = |css: &str, name: &str| -> Vec<Rgb> {
            let key = format!("--{name}: #");
            css.match_indices(&key).filter_map(|(at, _)| hex(&css[at + key.len()..])).collect()
        };
        let read = |words: Rgb, on: Rgb, what: &str| assert!(words.contrast(on) >= 4.5, "{what}: {:.2}", words.contrast(on));
        let side = Skin::DarkBar.css();
        let white = Rgb(255, 255, 255);
        for (night, soft) in values(side, "db-soft").into_iter().enumerate() {
            for ground in ["db-page", "db-zebra", "db-panel", "db-faint"] {
                if let Some(on) = values(side, ground).get(night) {
                    read(soft, *on, &format!("side menu notes on {ground} ({night})"));
                }
            }
        }
        for token in ["db-green-low", "db-red-low", "db-button-top", "db-button-low"] {
            let all = values(side, token);
            assert_eq!(all.len(), 3, "{token} by day and by night");
            for on in all {
                read(white, on, token);
            }
        }
        // UI-23: what a banner asks a decision with: its links on the pale
        // note, "Undo now" on its light button, Keep's white on its green.
        for (night, link) in values(side, "db-note-link").into_iter().enumerate() {
            for ground in ["db-note-top", "db-note-bottom"] {
                if let Some(on) = values(side, ground).get(night) {
                    read(link, *on, &format!("a banner's link on {ground} ({night})"));
                }
            }
        }
        // UI-36: a banner's quiet line is the banner's ink, not the page's grey.
        for (night, ink) in values(side, "db-ink").into_iter().enumerate() {
            for ground in ["db-note-top", "db-note-bottom"] {
                if let Some(on) = values(side, ground).get(night) {
                    read(ink, *on, &format!("a banner's quiet line on {ground} ({night})"));
                }
            }
        }
        assert!(
            side.contains("aside.banners .card p.muted { color: var(--db-ink); }"),
            "the side menu's banners read their quiet line in ink"
        );
        for (night, undo) in values(side, "db-undo").into_iter().enumerate() {
            for ground in ["db-page", "db-panel"] {
                if let Some(on) = values(side, ground).get(night) {
                    read(undo, *on, &format!("Undo now on {ground} ({night})"));
                }
            }
        }
        for token in ["db-keep-top", "db-keep-low", "db-note-link", "db-undo"] {
            assert_eq!(values(side, token).len(), 3, "{token} by day and by night");
        }
        for on in values(side, "db-keep-top").into_iter().chain(values(side, "db-keep-low")) {
            read(white, on, "Keep");
        }
        for rule in [
            "aside.banners .card a:not(.button) { color: var(--db-note-link)",
            "form[action=\"/keep\"] button { background: linear-gradient(var(--db-keep-top), var(--db-keep-low))",
            "form[action=\"/undo\"] button { border-color: var(--db-undo); color: var(--db-undo)",
        ] {
            assert!(side.contains(rule), "the side menu skin has {rule}");
        }
        for badge in [".badge.ok { background: var(--db-green-low)", ".badge.problem { background: var(--db-red-low)"] {
            assert_eq!(side.matches(badge).count(), 2, "{badge}, in the bar and on the page");
        }
        let tabs = Skin::BlueTabs.css();
        for (ink, tab) in values(tabs, "bt-tab-ink").into_iter().zip(values(tabs, "bt-tab")) {
            read(ink, tab, "a tab's name");
        }
    }

    /// UI-24 (WCAG 2.5.8): on a phone a skin's content controls a finger
    /// presses alone, "On this page" chips, folds, the parts and sub-tabs,
    /// a card's own links, are 44 px tall, and a "?" note is 24 by 24.
    #[test]
    fn a_skins_content_controls_fit_a_finger_on_a_phone() {
        for skin in [Skin::BlueTabs, Skin::DarkBar] {
            let class = skin.class();
            let narrow = skin.css().split("@media (max-width: 720px) {").nth(1).unwrap_or("");
            for rule in [
                format!(
                    ".{class} main .row > a, .{class} main .card > a, .{class} main .help-head a, .{class} nav.menu ul.parts a, .{class} .subtabs > li > a {{ display: flex; align-items: center; min-block-size: 44px; }}"
                ),
                format!(".{class} main details > summary {{ min-block-size: 44px; padding-block: 12px; box-sizing: border-box; }}"),
                format!(
                    ".{class} main details.help > summary {{ width: 24px; height: 24px; min-block-size: 0; padding: 0; box-sizing: border-box; line-height: 22px; text-align: center; }}"
                ),
            ] {
                assert!(narrow.contains(&rule), "{rule}");
            }
        }
    }

    /// UI-41 (WCAG 2.5.8): at a desk too, the Side menu's bar tools, a
    /// banner's or card's own links, the parts and the "?" are 24 px.
    #[test]
    fn the_side_menus_targets_are_24_px_at_every_width() {
        let wide = Skin::DarkBar.css().split("@media (max-width: 720px) {").next().unwrap_or("");
        for rule in [
            ".skin-dark-bar header.top nav.tools a, .skin-dark-bar main .row > a, .skin-dark-bar main .card > a, .skin-dark-bar nav.menu ul.parts a { display: inline-flex; align-items: center; min-block-size: 24px; }",
            ".skin-dark-bar main details.help > summary { width: 24px; height: 24px; line-height: 22px; box-sizing: border-box; }",
        ] {
            assert!(wide.contains(rule), "{rule}");
        }
    }

    /// UI-8: on a phone every control in a skin's bar is at least 44 px
    /// tall (the desk look stays as it is).
    #[test]
    fn a_skins_bar_controls_fit_a_finger_on_a_phone() {
        for skin in [Skin::BlueTabs, Skin::DarkBar] {
            let class = skin.class();
            let narrow = skin.css().split("@media (max-width: 720px) {").nth(1).unwrap_or("");
            for rule in [
                format!(".{class} header.top nav.tools a {{ display: inline-flex; align-items: center; justify-content: center; min-block-size: 44px; min-inline-size: 44px; }}"),
                format!(
                    ".{class} header.top select, .{class} header.top button, .{class} header.top nav.menu summary, .{class} header.top nav.menu ul.after a {{ min-block-size: 44px; }}"
                ),
            ] {
                assert!(narrow.contains(&rule), "{rule}");
            }
        }
    }

    /// UX-20: on the timeline the three kinds of drop differ in hue: an
    /// outage red, a slowdown amber, a signal or rate drop the blue of
    /// what comes in (not the orange of what goes out, an amber's
    /// neighbour).
    #[test]
    fn each_kind_of_drop_has_a_hue_of_its_own() {
        assert!(rules_for("svg.timeline .signal-drop").contains("fill: var(--received)"));
        assert!(rules_for("svg.timeline .slowdown").contains("fill: var(--warning)"));
        assert!(rules_for("svg.timeline .outage").contains("fill: var(--problem)"));
        // UX-20's rest: the swatch at the start of each drop in the monitor's
        // list is its lane's colour, in wick's look and in the skins' base.
        assert!(rules_for(".swatch").contains("width: 8px"));
        assert!(rules_for(".swatch.signal-drop").contains("background: var(--received)"));
        assert!(rules_for(".swatch.slowdown").contains("background: var(--warning)"));
        assert!(rules_for(".swatch.outage").contains("background: var(--problem)"));
        for rule in [
            ".swatch.outage{background:var(--problem)}",
            ".swatch.slowdown{background:var(--warning)}",
            ".swatch.signal-drop,.swatch.rate-drop{background:var(--sent)}",
        ] {
            assert!(BASE.contains(rule), "the skins' base has {rule}");
        }
    }

    /// UX-21: every state of a control is finished: a disabled row of
    /// segments looks and acts disabled, a disabled primary is flat, a
    /// disclosure's focus ring hugs its words with round corners (the
    /// brand's too), and a select keeps to one line.
    #[test]
    fn every_state_of_a_control_is_finished() {
        assert!(rules_for(".segmented:has(input:disabled)").contains("opacity: .45"));
        let label = rules_for(".segmented:has(input:disabled) label");
        assert!(label.contains("cursor: not-allowed") && label.contains("pointer-events: none"), "{label}");
        let primary = rules_for(".primary:disabled");
        assert!(primary.contains("box-shadow: none") && primary.contains("filter: none"), "{primary}");
        let disclosure = rules_for("details.advanced > summary");
        for part in ["border-radius: 10px", "width: fit-content", "padding-inline: 8px", "margin-inline: -8px"] {
            assert!(disclosure.contains(part), "{part}: {disclosure}");
        }
        assert!(rules_for(".brand").contains("border-radius: 10px"));
        let select = rules_for("select");
        for part in ["white-space: nowrap", "overflow: hidden", "text-overflow: ellipsis"] {
            assert!(select.contains(part), "{part}: {select}");
        }
    }

    /// UX-22: one set of corners (6 for code, 10 for rows, the inner one
    /// for what sits in a card, the card's, the bar's, a capsule), the
    /// inner one concentric with its card; and one left edge for every
    /// line of words on a page, the card text's.
    #[test]
    fn one_set_of_corners_and_one_left_edge() {
        let css = minify(STYLE);
        for value in css.split("border-radius:").skip(1).filter_map(|v| v.split([';', '}']).next()).map(str::trim) {
            assert!(
                ["0", "6px", "10px", "14px", "999px", "50%", "inherit"].contains(&value) || value.starts_with("var(--"),
                "a corner of {value}"
            );
        }
        assert!(rules_for(":root")
            .replace(' ', "")
            .contains("--field-radius:max(var(--radius-control),calc(var(--card-radius)-var(--card-pad)))"));
        let words = rules_for("main .column:not(.card *) > :is(h1, p)").replace(' ', "");
        assert!(words.contains("margin-inline:calc(var(--card-pad)+1px)"), "{words}");
        assert!(rules_for("main .column:not(.card *) > .row").replace(' ', "").contains("padding-inline:calc(var(--card-pad)+1px)"));
    }

    /// UX-23: a tile is one size and holds one figure: a number nobody
    /// could read is a dash (its words stay for screen readers), and why
    /// is said once under the tiles, with the tiles it is about.
    #[test]
    fn a_tile_holds_one_figure_and_says_why_under_the_tiles() {
        use wick_core::metric::{Metric, Reading};
        let root = |name: &str| Metric::new(name, name, "term", Reading::Unknown("it needs root".into()));
        let tiles = Node::Metrics { items: vec![root("Channel"), root("Width"), Metric::new("up", "Up", "link state", Reading::Count(3))] };
        let out = draw_page(&tiles);
        assert!(out.contains("<dd>not known: it needs root</dd>"), "{out}");
        assert!(out.ends_with("</dl><p class=\"muted\">— Channel, Width: not known: it needs root</p>"), "{out}");
        let unknown = rules_for("dl.metrics .warning dd");
        assert!(unknown.contains("font-size: 0"), "{unknown}");
        assert!(rules_for("dl.metrics .warning dd::before").contains("content: \"—\" / \"\""));
        assert!(rules_for("dl.metrics").contains("grid-auto-rows: 1fr"));
        assert!(rules_for("dl.metrics .metric").contains("min-block-size: 104px"));
        let term = rules_for("dl.metrics dt small");
        assert!(term.contains("white-space: nowrap") && term.contains("text-overflow: ellipsis"), "{term}");
        // UX-23: a tile's name is at most two lines; the whole name stays in
        // the page for a screen reader and in the tile's title.
        assert!(out.contains("<dt title=\"Up: link state\"><span class=\"name\">Up</span> <small>link state</small></dt>"), "{out}");
        let name = rules_for("dl.metrics dt .name");
        for part in ["-webkit-line-clamp: 2", "line-clamp: 2", "-webkit-box-orient: vertical", "overflow: hidden"] {
            assert!(name.contains(part), "{part} in {name}");
        }
    }

    /// UX-24: the live speeds' pace is one track of equal segments that
    /// scrolls rather than wrapping.
    #[test]
    fn the_pace_stays_one_line() {
        let pace = rules_for(".pace").replace(' ', "");
        for part in ["grid-auto-flow:column", "grid-auto-columns:1fr", "overflow-x:auto"] {
            assert!(pace.contains(part), "{part}: {pace}");
        }
    }

    /// UX-25: with a finger, everything that stands alone answers within
    /// 44 px (a card's name, a link on its own line, the brand, a switch, a
    /// segment, "Type the lines instead"); the links move nothing for it.
    #[test]
    fn a_finger_reaches_everything_that_stands_alone() {
        let alone = rules_for(".card > .row:not(:has(> a ~ a ~ a)) > a:not(.button)").replace(' ', "");
        assert!(alone.contains("padding-block:10px") && alone.contains("margin-block:-10px"), "{alone}");
        assert!(rules_for(".brand").replace(' ', "").contains("min-height:44px;margin-block:-4px"));
        let switch = rules_for("input.switch::after").replace(' ', "");
        assert!(switch.contains("position:absolute") && switch.contains("inset:-7px0"), "{switch}");
        assert!(rules_for(".segmented label").contains("min-height: 44px"));
        assert!(rules_for("details.lines > summary").contains("min-height: 44px"));
    }

    /// The machine lane's ask: on the simulated machine (as with --dev) a
    /// page says, in one muted line under its banners, what the lab
    /// remembers and what it answers as recorded; a real machine's never.
    #[test]
    fn the_simulated_machine_says_what_it_remembers() {
        let layouts = wick_router::layout::built_in(&wick_router::registry::all_ids()).unwrap_or_default();
        let mut frame = simple_frame(&layouts, "/c/wireless-network");
        let body = Node::column(vec![Node::title("Wireless network")]);
        let line = format!("<p class=\"muted\">{}</p>", escape(wick_router::simulated::WHAT_IT_PRETENDS));
        assert!(page("Wireless network", &frame, &body).contains(&format!("</h1>{line}")));
        frame.machine = "local";
        assert!(!page("Wireless network", &frame, &body).contains("The simulated machine remembers"));
    }

    /// UX-5: the bar floats with the same gap all round, its ends on the
    /// cards' edges, and never cuts a tool: where room is short a mode badge
    /// is one word, its sentence kept for screen readers and in its title.
    #[test]
    fn the_bar_floats_and_never_cuts_a_tool() {
        let layouts = wick_router::layout::built_in(&wick_router::registry::all_ids()).unwrap_or_default();
        let out = page("Status", &simple_frame(&layouts, "/"), &Node::column(vec![Node::title("Status")]));
        assert!(
            out.contains("<span class=\"badge neutral\" title=\"observe mode: nothing on the machine is changed\"><span class=\"short\" aria-hidden=\"true\">Observe</span><span class=\"long\">observe mode: nothing on the machine is changed</span></span>"),
            "{out}"
        );
        assert!(out.contains("<span class=\"short\" aria-hidden=\"true\">Simulated</span>"));
        let bar = rules_for("header.top");
        for wanted in ["width: min(calc(100% - 20px),calc(var(--content) + 28px))", "padding-inline: 13px", "margin: 10px auto 0"] {
            assert!(bar.contains(wanted), "the bar has {wanted}: {bar}");
        }
        assert!(rules_for("nav.tools").contains("overflow: visible"), "the tools never scroll");
    }

    /// UX-29, UX-30: the bar's title is as wide as its words (24 characters
    /// at most), never boxed to the brand's width; it takes over as the
    /// large title leaves; the bar is one row from 1024 px; and whatever
    /// sticks stops 16 px under the bar's end at every width.
    #[test]
    fn the_bars_title_is_whole_and_nothing_sticks_under_the_bar() {
        let title = rules_for("header.top .page-title");
        assert!(!title.contains("contain: inline-size"), "the title is not boxed to the brand: {title}");
        assert!(title.contains("max-width: min(24ch,calc(100% - 38px))"), "{title}");
        assert!(rules_for("main h1").contains("view-timeline: --page-title block"));
        assert!(title.contains("animation-timeline: --page-title"), "{title}");
        let root = rules_for(":root");
        for (bottom, top) in [("53px", "12px"), ("102px", "118px"), ("72px", "88px")] {
            assert!(root.contains(&format!("--bar-bottom: {bottom}")), "{root}");
            assert!(root.contains(&format!("--sticky-top: {top}")), "{root}");
        }
        let bar = rules_for("header.top");
        assert!(bar.contains("grid-template-areas: \"brand modes tools account\""), "{bar}");
        assert!(!minify(STYLE).contains("@media (min-width: 1440px){:root{--content: 1240px}header.top"), "one row from 1024, not 1440");
        assert!(minify(STYLE).contains("@media (max-width: 719px),(min-width: 1024px){.modes .badge .short"), "a mode is a word from 1024");
    }

    /// UX-6: no card, menu card or banner blurs what is behind it (there is
    /// nothing behind them to bend); a banner is glass only while it sticks.
    #[test]
    fn content_is_not_glass() {
        assert!(rules_for(":root").contains("--card-filter: none"), "{}", rules_for(":root"));
        let banner = rules_for("aside.banners > .card");
        assert!(!banner.contains("--card-filter: var(--bar-filter)"), "a banner in the flow is not glass: {banner}");
        assert!(!banner.contains("--card-shadow: var(--float-shadow)"), "nor does it cast a floating shadow: {banner}");
    }

    /// UX-3: a word, a number with its unit, or an identifier never breaks
    /// inside itself: reading text breaks only between words (break-word,
    /// which does not let a column shrink to one letter), and a short value
    /// in a cell (a badge and "-46 dBm") stays on one line.
    #[test]
    fn a_table_never_breaks_a_word_a_number_or_a_name() {
        let out = draw(&Node::Table {
            columns: vec![ColumnName::new("name", "n"), ColumnName::new("signal", "RSSI")],
            rows: vec![vec![Node::body("pixel-9"), Node::row(vec![Node::badge("strong", Status::Ok), Node::muted("-46 dBm")])]],
        });
        assert!(out.contains("<p class=\"muted nowrap\">-46\u{a0}dBm</p>"), "{out}");
        let words = rules_for(".field-name");
        assert!(words.replace(' ', "").contains("overflow-wrap:break-word") && !words.contains("anywhere"), "{words}");
        assert!(rules_for(":is(td, th) :is(pre, code)").contains("white-space: nowrap"));
        assert!(rules_for(".nowrap").contains("white-space: nowrap"));
    }

    /// UX-27, K-15: a table of records (devices, every option) is a list of
    /// records where its card is narrow, each cell naming its column, its
    /// actions never out of sight; a table of numbers keeps its columns,
    /// and where it must scroll it fades on the side where it goes on. In
    /// the skins, an address or a moment is never set on two lines.
    #[test]
    fn a_wide_table_fits_its_card_or_shows_that_it_goes_on() {
        let names = ["name", "address", "how", "signal", "hardware address", "until", "on other pages"];
        let columns: Vec<ColumnName> = names.iter().map(|n| ColumnName::new(n, n)).collect();
        let row: Vec<Node<Action>> = names.iter().map(|n| Node::body(*n)).collect();
        let out = draw(&Node::Table { columns, rows: vec![row] });
        assert!(out.contains("<table class=\"records\">"), "{out}");
        assert!(out.contains("<td data-label=\"hardware address\"><p class=\"nowrap\">hardware address</p></td>"), "{out}");
        let numbers: Vec<ColumnName> = names.iter().map(|n| ColumnName::new(n, n)).collect();
        let figures: Vec<Node<Action>> = (0..names.len()).map(|n| Node::body(format!("{n} ms"))).collect();
        assert!(!draw(&Node::Table { columns: numbers, rows: vec![figures] }).contains("records"), "numbers keep their columns");
        let four: Vec<ColumnName> = names[..4].iter().map(|n| ColumnName::new(n, n)).collect();
        let row4: Vec<Node<Action>> = names[..4].iter().map(|n| Node::body(*n)).collect();
        assert!(
            draw(&Node::Table { columns: four, rows: vec![row4] }).contains("<table class=\"records few\">"),
            "four word columns list on a phone"
        );
        assert!(minify(STYLE).contains("@container (max-width: 1099px){.records:not(.few){display: block;width: 100%;--list: 1}}"));
        assert!(minify(STYLE).contains("@container (max-width: 719px){.records.few{display: block;width: 100%;--list: 1}}"));
        assert!(minify(STYLE).contains("@container style(--list: 1){.records>tbody{display: block"), "the list's rules are written once");
        assert!(rules_for(".table-wrap:has(> table.records)").contains("container-type: inline-size"));
        assert!(minify(STYLE).contains(".records tr>td::before{content: attr(data-label) / \"\";"), "each cell names its column");
        assert!(rules_for(".table-wrap").contains("animation-timeline: scroll(self inline)"), "a table that scrolls fades on its cut side");
        assert!(rules_for("td .row:has(> .button ~ .button ~ .button)").contains("mask: none"), "a row's actions are not a strip of chips");
        assert!(
            !rules_for(":is(td.num, th.num, td.time), :is(td.num, td.time) > *").contains("nowrap"),
            "a column's name may take two lines"
        );
        assert!(minify(BASE).contains(".nowrap,td.time>*,:is(td,th) :is(pre,code){white-space:nowrap"), "the skins keep an address whole");
    }

    /// UX-4: a help note folds in place: its words always take the row
    /// under the field (shut or open), so neither opening nor closing moves
    /// the label, the control or the "?"; the space above the words folds
    /// with them.
    #[test]
    fn a_help_note_folds_in_place() {
        let help = rules_for("details.help");
        assert!(help.contains("display: contents"), "shut or open, the note is laid out by the field: {help}");
        let words = rules_for("details.help::details-content");
        assert!(words.contains("grid-column: 1 / -1") && words.contains("grid-row: 2"), "{words}");
        assert!(rules_for(".field").contains("row-gap: 0"), "no row gap arrives when the note opens");
        assert!(rules_for(".help-body").contains("margin-top: 8px"), "the space above the words folds with them");
        assert!(rules_for("details.help[open]").is_empty(), "nothing about the layout changes when it opens");
    }

    /// UX-7: the scroll edge above the floating bar shows only once
    /// content is under it: at rest the glow and rings reach the top.
    #[test]
    fn the_scroll_edge_waits_for_scrolling() {
        let edge = rules_for("header.top ~ .frame::before");
        for wanted in ["opacity: 0", "animation-timeline: scroll(root)", "animation-range: 0 40px"] {
            assert!(edge.contains(wanted), "the edge has {wanted}: {edge}");
        }
    }

    /// UX-28: a fold moves in Safari's engine too: each fold has one child
    /// after its summary, in one grid row that grows from 0fr to 1fr (which
    /// WebKit animates); where `interpolate-size` is missing the slot stays
    /// drawn and the shut child is hidden after the motion, and the help
    /// note folds by a height cap.
    #[test]
    fn a_fold_moves_in_every_engine() {
        let fold = draw(&Node::Fold { summary: "More".into(), children: vec![Node::body("a"), Node::body("b")] });
        assert_eq!(fold, "<details class=\"fold\"><summary>More</summary><div class=\"folded\"><p>a</p><p>b</p></div></details>");
        let slot = rules_for("details::details-content");
        assert!(slot.contains("grid-template-rows: 0fr") && slot.contains("transition: grid-template-rows"), "{slot}");
        assert!(slot.contains("content-visibility: visible"), "Safari's engine keeps the slot drawn: {slot}");
        assert!(rules_for("details[open]::details-content").contains("grid-template-rows: 1fr"));
        assert!(rules_for("details > :not(summary)").contains("min-height: 0"));
        assert!(rules_for("details:not([open]) > :not(summary)").contains("visibility: hidden"), "shut, nothing in it takes focus");
        assert!(rules_for("details.help:not([open]) > .help-body").contains("max-height: 0"));
        assert!(minify(STYLE)
            .contains("@supports not (interpolate-size: allow-keywords){details::details-content{content-visibility: visible}"));
    }

    /// UX-32, UX-33: an open list reads over anything (a sheet's fill) and
    /// stays 12 px clear of the screen's edge, its rows 44 px on touch; a
    /// select's chosen words are drawn in its own button, which ends them in
    /// an ellipsis and always leaves the chevron its room.
    #[test]
    fn a_select_and_its_list_read_whole() {
        use wick_core::Choice;
        let words = "WPA2 + WPA3 (old and new devices; WPA3 where they can)";
        let options = vec![Choice::new("a", words), Choice::new("b", "WPA3 only"), Choice::new("c", "WPA2 only"), Choice::new("d", "none")];
        let security = Field::new("security", "Security", "", "help", FieldKind::Choice { options }, "a");
        let mut pen = Pen::new("t");
        let mut out = String::new();
        super::draw(&Node::Form { on_submit: Action::Keep, fields: vec![security], submit: "Go".into() }, &mut pen, &mut out);
        // UI-34: a select's own button is no submit button, so Enter in a field sends the form by its Check.
        assert!(out.contains("name=\"security\"><button type=\"button\"><selectedcontent></selectedcontent></button><option"), "{out}");
        let list = rules_for("::picker(select)");
        for wanted in [
            "var(--sheet-fill)",
            "margin-bottom: 12px",
            "max-block-size: max(min(440px,calc(100% - 18px)),16rem)",
            "position-try-fallbacks: flip-block",
        ] {
            assert!(list.contains(wanted), "the list has {wanted}: {list}");
        }
        assert!(minify(STYLE).contains("@media (pointer: coarse){select option{min-height: 44px}}"));
        assert!(rules_for("select::picker-icon").contains("flex: none"));
        assert!(rules_for("select selectedcontent").contains("text-overflow: ellipsis"));
    }

    /// UX-34: the sheet's segments are the form's segments: only the names
    /// of its two choices (a label right in the form, a legend) are small
    /// and quiet, never the words of a choice.
    #[test]
    fn the_sheets_segments_are_the_forms() {
        assert!(rules_for("form.prefs label").is_empty(), "a choice's words are not muted");
        assert!(rules_for("form.prefs > label").contains("color: var(--muted)"));
    }

    /// UX-36: glass only where something passes under it: the bars blur;
    /// the rail (nothing passes under it) and the two sheets (86 % solid)
    /// do not.
    #[test]
    fn only_a_layer_with_something_under_it_blurs() {
        assert!(!rules_for(".frame.simple > nav.menu.simple").contains("backdrop-filter"), "the rail has no blur");
        // A sheet is blurred: at 94 % the page's words under it still read
        // through it sharp without one, and it is open only a moment.
        for sheet in ["form.prefs[popover]", "nav.menu.simple[popover]"] {
            assert!(rules_for(sheet).contains("backdrop-filter: var(--bar-filter)"), "{sheet}: {}", rules_for(sheet));
        }
        assert!(stylesheet().contains("--sheet-alpha:0.94;"));
        assert!(rules_for("nav.tools").contains("backdrop-filter: var(--bar-filter)"), "the tab bar keeps its glass");
    }

    /// UX-37: with a finger, a link that stands alone answers across its
    /// whole 44 px (above the sentence its row wraps under it), and the
    /// pace and a file to send are 44 px tall.
    #[test]
    fn a_finger_reaches_a_links_whole_height() {
        let css = minify(STYLE);
        let coarse = &css[css.find("@media (pointer: coarse){").unwrap_or(0)..];
        assert!(coarse.contains("margin-block: -10px;position: relative;z-index: 1}"), "{coarse}");
        assert!(coarse.contains(".pace a,input[type=file],td .row>:is(.button,button){min-height: 44px}"));
    }

    /// UX-27, part 2: a record's actions are a row of their own that wraps,
    /// never a strip that scrolls; the skins list records in a narrow card
    /// too; and a container query is kept to its own pages like a media
    /// query, so wick's records never reach a skin's page.
    #[test]
    fn every_action_of_a_record_is_in_sight() {
        let css = stylesheet();
        assert!(css.contains("@container style(--list: 1){.wick .records>tbody"), "wick's records are wick's");
        assert!(
            css.contains("@container (max-width:719px){:where(:root[data-skin]) table.records,"),
            "the skins list a narrow table of records"
        );
        assert!(minify(STYLE).contains(".records td>.row:has(>:is(button,.button)){flex-wrap: wrap;"), "actions wrap");
        assert!(!minify(STYLE).contains("grid-column: -3 / -1;grid-row: 1"), "no actions squeezed beside the name");
        assert!(minify(STYLE).contains(".pace a,input[type=file],td .row>:is(.button,button){min-height: 44px}"));
    }

    /// P-4 (UX-38): a link to a field's control goes to its id (a browser
    /// focuses it there), lands clear of the bar, and a form with nothing
    /// but advanced fields shows them.
    #[test]
    fn a_link_to_the_form_lands_on_its_first_control() {
        assert_eq!(target(&Action::to_section("f-name")).1, "#f-name");
        assert_eq!(target(&Action::to_section("page-settings")).1, "#section-page-settings");
        assert!(rules_for("html").contains("scroll-padding-top: calc(var(--bar-bottom) + 16px)"));
        let deep = Field::new("deep", "Deep", "", "help", FieldKind::Text { max_len: 8 }, "x").advanced();
        let mut out = String::new();
        super::draw(&Node::Form { on_submit: Action::Keep, fields: vec![deep], submit: "Go".into() }, &mut Pen::new("t"), &mut out);
        assert!(out.contains("<details class=\"advanced\" open>"), "{out}");
        assert!(out.contains("id=\"f-deep\""), "{out}");
    }

    /// The views are the one top nav: four tabs, all on a phone's bar;
    /// the state's own tables' pages light Developer, the view they are in.
    #[cfg(feature = "developer")]
    #[test]
    fn the_state_lights_the_developer_view() {
        let layouts = wick_router::layout::built_in(&wick_router::registry::all_ids()).unwrap_or_default();
        let out = page("Address leases", &simple_frame(&layouts, "/state/leases"), &Node::column(vec![Node::title("Address leases")]));
        assert!(out.contains("<a href=\"/dev\" class=\"sign-state\" aria-current=\"page\"><span>Developer</span></a>"), "{out}");
        assert!(out.contains("class=\"menu-tab sign-menu\" popovertarget=\"menu\"><span>Menu</span>"), "Menu is not lit: {out}");
        assert!(!out.contains("class=\"more"), "no view is pushed into the menu");
    }

    /// A word for a screen reader only stands beside what the eye reads,
    /// inline and hidden from sight (the state view's "not counted").
    #[test]
    fn spoken_words_are_read_and_not_shown() {
        let out = draw(&Node::row(vec![Node::muted("-"), Node::spoken("not counted")]));
        assert!(
            out.contains("<p class=\"muted nowrap\">-</p><span class=\"spoken\">not counted</span>")
                || out.contains("<p class=\"muted\">-</p><span class=\"spoken\">not counted</span>"),
            "{out}"
        );
        assert!(rules_for(".spoken").contains("clip-path: inset(50%)"));
    }

    /// UX-40, UX-41, UX-47, UX-48, UX-50: the scroll edge repaints the air;
    /// a chip and a fold's row answer hover and press; a code well that
    /// scrolls fades; the calm preferences reach the sheets and the bars; a
    /// sheet grows from its button and the phone's tab bar thins on scroll.
    #[test]
    fn the_lows_of_the_look_hold() {
        let css = minify(STYLE);
        assert!(rules_for("header.top ~ .frame::before").contains("background: var(--air),var(--air-color);background-attachment: fixed"));
        assert!(rules_for("details.fold > summary:active").contains("rgb(var(--text-rgb) / .08)"));
        assert!(css.contains(".table-wrap,pre{-webkit-mask:"), "a well that scrolls fades");
        assert!(
            css.contains(":is(form.prefs,nav.menu.simple)[popover]{transition: opacity 120ms linear"),
            "a sheet fades, nothing travels"
        );
        for block in ["@media (prefers-reduced-transparency: reduce)", "@media (prefers-contrast: more)"] {
            let at = css.find(block).unwrap_or(0);
            assert!(css[at..].contains("--sheet-fill: var(--surface)"), "{block}");
        }
        assert!(css.contains("@media (forced-colors: active){:root{--bar-filter: none;"), "no blur under forced colours");
        assert!(css.contains("form.prefs:popover-open{opacity: 0;scale: .6;"), "a sheet grows from its button");
        assert!(css.contains("animation: tab-thins linear both;animation-timeline: scroll(root)"));
    }

    /// UX-49: on a phone Log out is the sheet's last row, sending the bar's
    /// own log-out form; the bar keeps one button.
    #[test]
    fn a_phone_logs_out_from_the_sheet() {
        let layouts = wick_router::layout::built_in(&wick_router::registry::all_ids()).unwrap_or_default();
        let out = page("Status", &simple_frame(&layouts, "/"), &Node::column(vec![Node::title("Status")]));
        assert!(
            out.contains("<button type=\"submit\" form=\"log-out\" class=\"secondary destructive log-out\">Log out</button></form>"),
            "{out}"
        );
        assert!(out.contains("<form method=\"post\" action=\"/logout\" class=\"inline\" id=\"log-out\">"), "{out}");
        assert!(minify(STYLE).contains("@media (max-width: 719px){.account>form#log-out{display: none}}"));
        assert!(minify(STYLE).contains("@media (min-width: 720px){form.prefs button.log-out{display: none}}"));
    }

    /// K-36: a column's expert word is left out when its plain name already
    /// says it; a word of its own stays.
    #[test]
    fn a_column_head_says_a_thing_once() {
        let columns = vec![ColumnName::new("driver", "driver"), ColumnName::term(), ColumnName::new("address", "IP address")];
        let out = draw(&Node::Table { columns, rows: vec![vec![Node::body("a"), Node::body("b"), Node::body("c")]] });
        assert!(
            out.contains(
                "<th scope=\"col\">driver</th><th scope=\"col\">expert term</th><th scope=\"col\">address<small>IP address</small></th>"
            ),
            "{out}"
        );
    }

    /// UX-46, K-17: an owner's page drawn without the frame (live speed, a
    /// backup to bring back, the import) has the bar's brand and tools; the
    /// login and a refusal do not.
    #[cfg(all(feature = "learn", feature = "developer"))]
    #[test]
    fn a_frameless_owners_page_has_the_bar() {
        let owners = bare_page_start("Live speed", None, "", Some(crate::roles::Role::Admin));
        assert!(owners.contains("<header class=\"top bare\"><a class=\"brand\" href=\"/live\">"), "{owners}");
        assert!(owners.contains("<a href=\"/learn\" class=\"sign-guide\"><span>Learn</span></a>"), "{owners}");
        assert!(owners.contains("<a href=\"/dev\" class=\"sign-state\"><span>Developer</span></a></nav></header>"), "{owners}");
        assert!(!bare_page_start("Log in", None, "", None).contains("<header"), "the login has no bar");
    }

    /// UX-12: under reduced motion a fold and a list change in place: the
    /// rule names the parts `*` does not reach.
    #[test]
    fn reduced_motion_stills_folds_and_lists() {
        let css = minify(STYLE);
        let at = css.find("@media (prefers-reduced-motion: reduce)").unwrap_or(0);
        let block = &css[at..at + closing(&css[at..], css[at..].find('{').unwrap_or(0)).max(1)];
        assert!(block.contains("::details-content") && block.contains("::picker(select)"), "{block}");
    }

    /// UX-18: a value in a table never looks like a text field, in a row's
    /// name cell (th) as in any other.
    #[test]
    fn a_name_in_a_table_is_not_drawn_as_a_field() {
        let cell = rules_for(":is(td, th) pre");
        for wanted in ["padding: 0", "background: none", "box-shadow: none"] {
            assert!(cell.contains(wanted), "a cell's code has {wanted}: {cell}");
        }
        assert!(rules_for("tbody th pre").contains("font-weight: 600"), "a row's name reads as a name");
    }

    /// UX-17: a warning banner is tinted with a clear amber over the solid
    /// surface (not the dark warning text colour, which turns grey), with a
    /// card's shadow while it sits in the page.
    #[test]
    fn a_warning_banner_keeps_its_hue() {
        assert!(rules_for("aside.banners > .card:has(.badge.warning)").contains("--tint: var(--warning-tint-rgb)"));
        assert!(rules_for("aside.banners > .card").contains("var(--banner-tint)"));
        assert!(stylesheet().contains(&format!("--warning-tint-rgb:{};", ThemeName::Light.tokens().warning_tint.channels())));
    }

    /// UX-10: "On this page" is one quiet line that scrolls sideways, never
    /// a wall of blue pills.
    #[test]
    fn on_this_page_is_one_quiet_line() {
        let row = rules_for(".row:has(> a ~ a ~ a)");
        for wanted in ["flex-wrap: nowrap", "overflow-x: auto", "scroll-snap-type: x proximity"] {
            assert!(row.contains(wanted), "the row has {wanted}: {row}");
        }
        let chip = rules_for(".row:has(> a ~ a ~ a) > a:not(.button)");
        for wanted in
            ["white-space: nowrap", "color: var(--text)", "font-size: var(--small)", "font-weight: 500", "text-overflow: ellipsis"]
        {
            assert!(chip.contains(wanted), "a chip has {wanted}: {chip}");
        }
    }

    #[test]
    fn scoping_keeps_each_rule_as_strong_as_it_was_written() {
        let css = scoped(
            "html{a:1}:root{--x:1}.a,.b>c{b:2}@media (x){p{c:3}}@keyframes k{from{o:0}}::view-transition-old(root){d:4}",
            ":root:not([s])",
        );
        assert_eq!(
            css,
            ":root:not([s]){a:1}:root:not([s]){--x:1}:where(:root:not([s])) .a,:where(:root:not([s])) .b>c{b:2}@media (x){:where(:root:not([s])) p{c:3}}@keyframes k{from{o:0}}:root:not([s])::view-transition-old(root){d:4}"
        );
        assert_eq!(scope_selector(":root:not([data-theme=light])", ":root[s]"), ":root[s]:not([data-theme=light])");
        assert_eq!(scope_selector("header.top", ":root[s]"), ":where(:root[s]) header.top", "html is not a prefix of header");
    }

    #[test]
    fn a_short_choice_is_drawn_as_segments_and_a_long_one_as_a_list() {
        use wick_core::Choice;
        let band = Field::new(
            "band",
            "Band",
            "",
            "help",
            FieldKind::Choice { options: vec![Choice::new("5", "5 GHz"), Choice::new("2.4", "2.4 GHz")] },
            "5",
        );
        let out = draw(&Node::Form { on_submit: Action::Keep, fields: vec![band.clone()], submit: "Go".into() });
        assert!(out.contains("<div class=\"segmented\" role=\"radiogroup\" id=\"f-band\" aria-labelledby=\"f-band-name\">"), "{out}");
        assert!(out.contains("<input type=\"radio\" name=\"band\" value=\"5\" checked>"));
        assert!(!out.contains("<select"));
        let mut unknown = band.clone();
        unknown.value = "6".into();
        let out = draw(&Node::Form { on_submit: Action::Keep, fields: vec![unknown], submit: "Go".into() });
        assert!(out.contains("<select id=\"f-band\""), "a value no segment holds stays a list, which always sends an answer");
        let long: Vec<Choice> = (1..=6).map(|n| Choice::new(&n.to_string(), &format!("option {n}"))).collect();
        let out = draw(&Node::Form {
            on_submit: Action::Keep,
            fields: vec![Field::new("many", "Many", "", "help", FieldKind::Choice { options: long }, "1")],
            submit: "Go".into(),
        });
        assert!(out.contains("<select id=\"f-many\""));
    }

    #[test]
    fn a_toggle_is_a_switch_and_an_undo_is_red() {
        let on = Field::new("on", "Wi-Fi on", "", "help", FieldKind::Toggle, "on");
        let out = draw(&Node::column(vec![
            Node::Form { on_submit: Action::Keep, fields: vec![on], submit: "Go".into() },
            Node::button("Undo now", Action::Undo, false),
            Node::button("Keep", Action::Keep, true),
        ]));
        assert!(
            out.contains("<input type=\"checkbox\" class=\"switch\" role=\"switch\" id=\"f-on\" name=\"on\" value=\"on\" checked>"),
            "{out}"
        );
        assert!(out.contains("<div class=\"field is-toggle\">"));
        assert!(out.contains("<button class=\"secondary destructive\" type=\"submit\">Undo now</button>"));
        assert!(out.contains("<button class=\"primary\" type=\"submit\">Keep</button>"));
    }

    #[test]
    fn numbers_line_up_and_a_plans_changes_are_marked() {
        let num = |rows: Vec<Vec<&str>>| {
            let rows: Vec<Vec<Node<Action>>> = rows.into_iter().map(|r| r.into_iter().map(Node::body).collect()).collect();
            draw(&Node::Table { columns: vec![ColumnName::new("name", "n"), ColumnName::new("signal", "RSSI")], rows })
        };
        assert!(num(vec![vec!["tv", "-63 dBm"], vec!["phone", "-"]]).contains("<td class=\"num\">"), "a dash is no word against a number");
        assert!(!num(vec![vec!["tv", "10.77.0.150"]]).contains("class=\"num\""), "an address is not a number");
        assert!(!num(vec![vec!["tv", "149 (5745 MHz)"]]).contains("class=\"num\""));
        let plan = draw(&Node::Table {
            columns: vec![
                ColumnName::new("setting", "field"),
                ColumnName::new("now", "value before").before(),
                ColumnName::new("after Apply", "value after").after(),
            ],
            rows: vec![vec![Node::body("Serve"), Node::code("off"), Node::code("on")]],
        });
        assert!(
            plan.contains("<table class=\"diff\">") && plan.contains("<td class=\"was\">") && plan.contains("<td class=\"will\">"),
            "{plan}"
        );
        // ARCH-8, K-23: a column's kind says it, not its words: the same
        // words with no kind are plain columns.
        let words = draw(&Node::Table {
            columns: vec![ColumnName::new("a", "b"), ColumnName::new("now", "old value"), ColumnName::new("later", "term")],
            rows: vec![vec![Node::body("x"), Node::body("y"), Node::body("z")]],
        });
        assert!(!words.contains("diff") && !words.contains("pairs") && !words.contains("was"), "{words}");
    }
}
