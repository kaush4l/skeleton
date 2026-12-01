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
//! - **No inline script or style.** The page loads `/style.css` and, only
//!   while a change waits for Keep, `/keep.js` (a countdown); the content
//!   security policy forbids anything else. Without JavaScript everything
//!   still works.
//!
//! Colours and sizes come only from the theme tokens (`wick_core::theme`),
//! as CSS variables, for light and dark.

use wick_core::{Action, ColumnName, Field, FieldKind, Gap, Level, Node, Status, TextRole, Theme, ThemeName};
use wick_router::layout::{Frame as Shape, Layout, Page};

use crate::config::Mode;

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

/// Where an action goes: the method and the path.
pub fn target(action: &Action) -> (&'static str, String) {
    match action {
        Action::Open { job } if job.is_empty() => ("GET", "/".into()),
        Action::Open { job } => ("GET", format!("/c/{}", path_part(job))),
        Action::Propose { job } => ("POST", format!("/c/{}", path_part(job))),
        Action::OpenPlan { plan } => ("GET", format!("/plans/{}", path_part(plan))),
        Action::Apply { plan } => ("POST", format!("/plans/{}/apply", path_part(plan))),
        Action::Approve { plan } => ("POST", format!("/plans/{}/approve", path_part(plan))),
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

/// Draw a view tree. `csrf` goes into every form.
pub fn node(n: &Node<Action>, csrf: &str, out: &mut String) {
    match n {
        Node::Column { gap, children } => children_in(&format!("column {}", gap_class(*gap)), children, csrf, out),
        Node::Row { gap, children } => children_in(&format!("row {}", gap_class(*gap)), children, csrf, out),
        Node::Card { children } => {
            out.push_str("<section class=\"card\">");
            for child in children {
                node(child, csrf, out);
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
        Node::Button { label, on_press, primary } => button(label, on_press, *primary, csrf, out),
        Node::Link { label, to } => {
            let (_, path) = target(to);
            out.push_str(&format!("<a href=\"{}\">{}</a>", escape(&path), escape(label)));
        }
        Node::Badge { text, status } => out.push_str(&format!("<span class=\"badge {}\">{}</span>", status_class(*status), escape(text))),
        Node::Code { text } => out.push_str(&format!("<pre><code>{}</code></pre>", escape(text))),
        Node::Table { columns, rows } => table(columns, rows, csrf, out),
        Node::Form { on_submit, fields, submit } => form(on_submit, fields, submit, csrf, out),
        Node::Markdown { text } => out.push_str(&markdown(text)),
        Node::Anchor { id } => out.push_str(&format!("<span id=\"section-{}\"></span>", path_part(id))),
    }
}

fn children_in(class: &str, children: &[Node<Action>], csrf: &str, out: &mut String) {
    out.push_str(&format!("<div class=\"{class}\">"));
    for child in children {
        node(child, csrf, out);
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

fn table(columns: &[ColumnName], rows: &[Vec<Node<Action>>], csrf: &str, out: &mut String) {
    out.push_str("<div class=\"table-wrap\"><table><thead><tr>");
    for column in columns {
        out.push_str(&format!("<th scope=\"col\">{}<small>{}</small></th>", escape(&column.plain), escape(&column.expert)));
    }
    out.push_str("</tr></thead><tbody>");
    for row in rows {
        out.push_str("<tr>");
        for cell in row {
            out.push_str("<td>");
            node(cell, csrf, out);
            out.push_str("</td>");
        }
        out.push_str("</tr>");
    }
    out.push_str("</tbody></table></div>");
}

fn form(action: &Action, fields: &[Field], submit: &str, csrf: &str, out: &mut String) {
    let (_, path) = target(action);
    out.push_str(&format!("<form method=\"post\" action=\"{}\" class=\"settings\">{}", escape(&path), csrf_field(csrf)));
    for f in fields.iter().filter(|f| f.level == Level::Basic) {
        field(f, out);
    }
    if fields.iter().any(|f| f.level == Level::Advanced) {
        out.push_str("<details class=\"advanced\"><summary>Advanced details</summary>");
        for f in fields.iter().filter(|f| f.level == Level::Advanced) {
            field(f, out);
        }
        out.push_str("</details>");
    }
    out.push_str(&format!("<button class=\"primary\" type=\"submit\">{}</button></form>", escape(submit)));
}

fn field(f: &Field, out: &mut String) {
    let id = format!("f-{}", path_part(&f.key));
    let name = escape(&f.key);
    out.push_str("<div class=\"field\">");
    out.push_str(&format!("<label for=\"{id}\">{}</label>", escape(&f.label)));
    out.push_str(&format!(
        "<details class=\"help\"><summary aria-label=\"Help for {}\">?</summary><p>{}</p><p class=\"muted\">{}</p><a href=\"#{}\">More in the guide</a></details>",
        escape(&f.label),
        escape(&f.help),
        escape(&f.expert),
        slug(&f.label)
    ));
    match &f.kind {
        FieldKind::Text { max_len } => {
            out.push_str(&format!("<input type=\"text\" id=\"{id}\" name=\"{name}\" value=\"{}\" maxlength=\"{max_len}\">", escape(&f.value)));
        }
        FieldKind::Secret { max_len } => out.push_str(&format!(
            "<input type=\"password\" id=\"{id}\" name=\"{name}\" value=\"\" maxlength=\"{max_len}\" autocomplete=\"new-password\" placeholder=\"(unchanged)\">"
        )),
        FieldKind::Number { min, max, unit } => {
            out.push_str(&format!(
                "<span class=\"number\"><input type=\"number\" id=\"{id}\" name=\"{name}\" value=\"{}\" min=\"{min}\" max=\"{max}\"> {}</span>",
                escape(&f.value),
                escape(unit)
            ));
        }
        FieldKind::Choice { options } => {
            out.push_str(&format!("<select id=\"{id}\" name=\"{name}\">"));
            for option in options {
                let selected = if option.value == f.value { " selected" } else { "" };
                out.push_str(&format!("<option value=\"{}\"{selected}>{}</option>", escape(&option.value), escape(&option.label)));
            }
            out.push_str("</select>");
        }
        FieldKind::Toggle => {
            let checked = if f.value == "on" { " checked" } else { "" };
            out.push_str(&format!("<input type=\"hidden\" name=\"{name}\" value=\"off\"><input type=\"checkbox\" id=\"{id}\" name=\"{name}\" value=\"on\"{checked}>"));
        }
        FieldKind::Lines { example, max_lines } => {
            out.push_str(&format!(
                "<textarea id=\"{id}\" name=\"{name}\" rows=\"5\" spellcheck=\"false\">{}</textarea><p class=\"muted\">One per line, at most {max_lines}. For example: <code>{}</code></p>",
                escape(&f.value),
                escape(example)
            ));
        }
    }
    if let Some(default) = &f.default {
        out.push_str(&format!("<p class=\"muted\">Default: {}</p>", escape(default)));
    }
    out.push_str("</div>");
}

/// A small Markdown subset, safely: `#`-`###` headings (with anchors),
/// paragraphs, `-` and `1.` lists, fenced code, pipe tables, and inline
/// `code`, `**bold**` and `[links](https://...)`. Everything else is text.
pub fn markdown(text: &str) -> String {
    let mut out = String::from("<div class=\"guide\">");
    let mut paragraph: Vec<&str> = Vec::new();
    let mut list: Option<&'static str> = None;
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
        let is_item = trimmed.starts_with("- ") || numbered(trimmed).is_some();
        let is_row = trimmed.starts_with('|');
        if !trimmed.is_empty() && !is_item && !is_row && !trimmed.starts_with('#') && !trimmed.starts_with("```") {
            close_list(&mut list, &mut out);
            close_table(&mut table_rows, &mut out);
            paragraph.push(trimmed);
            continue;
        }
        close_paragraph(&mut paragraph, &mut out);
        if !is_item {
            close_list(&mut list, &mut out);
        }
        if !is_row {
            close_table(&mut table_rows, &mut out);
        }
        if trimmed.starts_with("```") {
            code = Some(String::new());
        } else if let Some((level, title)) = heading(trimmed) {
            out.push_str(&format!("<h{level} id=\"{}\">{}</h{level}>", slug(title), inline(title)));
        } else if let Some(item) = trimmed.strip_prefix("- ").or_else(|| numbered(trimmed)) {
            let kind = if trimmed.starts_with("- ") { "ul" } else { "ol" };
            if list != Some(kind) {
                close_list(&mut list, &mut out);
                out.push_str(&format!("<{kind}>"));
                list = Some(kind);
            }
            out.push_str(&format!("<li>{}</li>", inline(item)));
        } else if is_row {
            let cells: Vec<String> = trimmed.trim_matches('|').split('|').map(|c| c.trim().to_string()).collect();
            if !cells.iter().all(|c| !c.is_empty() && c.chars().all(|ch| ch == '-' || ch == ':')) {
                table_rows.push(cells);
            }
        }
    }
    if let Some(block) = code {
        out.push_str(&format!("<pre><code>{}</code></pre>", escape(&block)));
    }
    close_paragraph(&mut paragraph, &mut out);
    close_list(&mut list, &mut out);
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

fn numbered(line: &str) -> Option<&str> {
    let (number, rest) = line.split_once(". ")?;
    (!number.is_empty() && number.len() <= 3 && number.chars().all(|c| c.is_ascii_digit())).then_some(rest)
}

fn close_paragraph(paragraph: &mut Vec<&str>, out: &mut String) {
    if !paragraph.is_empty() {
        out.push_str(&format!("<p>{}</p>", inline(&paragraph.join(" "))));
        paragraph.clear();
    }
}

fn close_list(list: &mut Option<&'static str>, out: &mut String) {
    if let Some(kind) = list.take() {
        out.push_str(&format!("</{kind}>"));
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
    /// The job whose page this is, if any.
    pub current: Option<&'a str>,
    pub machine: &'a str,
    pub mode: Mode,
    pub csrf: &'a str,
    pub logged_in: bool,
    /// "auto", "light" or "dark".
    pub theme: &'a str,
    /// Shown above the page: keep, approval.
    pub banners: Vec<Node<Action>>,
    /// Load the countdown script (a change waits for Keep).
    pub countdown: bool,
}

/// A whole page: head, header, menu, banners and body.
pub fn page(title: &str, frame: &Frame, body: &Node<Action>) -> String {
    let mut out = String::with_capacity(16 * 1024);
    let theme = match frame.theme {
        "light" | "dark" => format!(" data-theme=\"{}\"", frame.theme),
        _ => String::new(),
    };
    out.push_str(&format!(
        "<!doctype html><html lang=\"en\"{theme}><head><meta charset=\"utf-8\"><meta name=\"viewport\" content=\"width=device-width, initial-scale=1\"><title>{} · wick-router</title><link rel=\"stylesheet\" href=\"/style.css\">",
        escape(title)
    ));
    if frame.countdown {
        out.push_str("<script src=\"/keep.js\" defer></script>");
    }
    out.push_str("</head><body>");
    header(frame, &mut out);
    let shape = frame.layout.frame;
    out.push_str(&format!("<div class=\"frame {}\">", shape_class(shape)));
    menu(frame, &mut out);
    out.push_str("<main>");
    for banner in &frame.banners {
        node(banner, frame.csrf, &mut out);
    }
    node(body, frame.csrf, &mut out);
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
        Mode::Observe => "<span class=\"badge neutral\">observe mode: nothing is changed</span>",
        Mode::Apply => "<span class=\"badge warning\">apply mode</span>",
    };
    let machine = if frame.machine == "simulated" { "<span class=\"badge warning\">simulated machine</span>" } else { "" };
    out.push_str(&format!("<header class=\"top\"><a class=\"brand\" href=\"/\">wick-router</a>{mode}{machine}<nav class=\"tools\"><a href=\"/\">Overview</a><a href=\"/lifecycle\">How a change happens</a>"));
    if frame.logged_in {
        out.push_str(&format!(
            "<form method=\"post\" action=\"/prefs\" class=\"inline prefs\">{}<label>Layout <select name=\"layout\">",
            csrf_field(frame.csrf)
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

/// Where a menu item goes: its job's page (and section), or the honest
/// "not planned" page, addressed by layout and item number.
fn href(layout: &Layout, number: usize, page: &Page) -> String {
    match (&page.job, &page.section) {
        (Some(job), Some(section)) => format!("/c/{}#section-{}", path_part(job), path_part(section)),
        (Some(job), None) => format!("/c/{}", path_part(job)),
        (None, _) => format!("/old/{}/{number}", path_part(&layout.id)),
    }
}

fn menu(frame: &Frame, out: &mut String) {
    if !frame.logged_in {
        return;
    }
    let layout = frame.layout;
    let is_current = |page: &Page| page.job.as_deref().is_some_and(|c| Some(c) == frame.current);
    let open_section = layout.sections.iter().position(|s| s.pages.iter().any(is_current));
    let items: Vec<_> = layout.items().collect();
    match layout.frame {
        Shape::Tabs => {
            out.push_str("<nav class=\"menu tabs\" aria-label=\"Menu\"><ul class=\"tabbar\">");
            for (index, section) in layout.sections.iter().enumerate() {
                let first = items.iter().find(|(_, s, _)| std::ptr::eq(*s, section));
                let link = first.map(|(n, _, p)| href(layout, *n, p)).unwrap_or_default();
                let current = if Some(index) == open_section { " class=\"current\"" } else { "" };
                out.push_str(&format!("<li{current}><a href=\"{}\">{}</a></li>", escape(&link), escape(&section.label)));
            }
            out.push_str("</ul>");
            if let Some(section) = open_section.and_then(|i| layout.sections.get(i)) {
                out.push_str("<ul class=\"subtabs\">");
                for (number, _, page) in items.iter().filter(|(_, s, _)| std::ptr::eq(*s, section)) {
                    menu_item(&href(layout, *number, page), page, is_current(page), out);
                }
                out.push_str("</ul>");
            }
            out.push_str("</nav>");
        }
        Shape::Sidebar | Shape::Simple => {
            let class = if layout.frame == Shape::Sidebar { "sidebar" } else { "simple" };
            out.push_str(&format!("<nav class=\"menu {class}\" aria-label=\"Menu\">"));
            for (index, section) in layout.sections.iter().enumerate() {
                let open = if Some(index) == open_section || layout.frame == Shape::Simple { " open" } else { "" };
                out.push_str(&format!("<details{open}><summary>{}</summary><ul>", escape(&section.label)));
                for (number, _, page) in items.iter().filter(|(_, s, _)| std::ptr::eq(*s, section)) {
                    menu_item(&href(layout, *number, page), page, is_current(page), out);
                }
                out.push_str("</ul></details>");
            }
            out.push_str("</nav>");
        }
    }
}

fn menu_item(link: &str, page: &Page, current: bool, out: &mut String) {
    let class = match (current, page.not_planned.is_some()) {
        (true, _) => " class=\"current\"",
        (false, true) => " class=\"not-planned\"",
        _ => "",
    };
    out.push_str(&format!("<li{class}><a href=\"{}\">{}</a></li>", escape(link), escape(&page.label)));
}

/// The stylesheet: theme tokens as CSS variables (light, dark, and the
/// system's choice), then plain rules that read only those variables.
pub fn stylesheet() -> String {
    let vars = |t: &Theme| {
        format!(
            "--background:{};--surface:{};--text:{};--muted:{};--accent:{};--on-accent:{};--border:{};--ok:{};--warning:{};--problem:{};",
            t.background.hex(),
            t.surface.hex(),
            t.text.hex(),
            t.muted.hex(),
            t.accent.hex(),
            t.on_accent.hex(),
            t.border.hex(),
            t.ok.hex(),
            t.warning.hex(),
            t.problem.hex()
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
button,.button{font:inherit;padding:6px 14px;border-radius:8px;border:1px solid var(--border);cursor:pointer;text-decoration:none;display:inline-block}\
.primary{background:var(--accent);color:var(--on-accent);border-color:var(--accent)}.secondary{background:var(--surface);color:var(--text)}\
form.inline{display:inline}form.prefs{display:inline-flex;flex-wrap:wrap;gap:6px;align-items:center}\
form.settings{display:flex;flex-direction:column;gap:var(--gap-md)}\
.field{display:grid;grid-template-columns:minmax(0,1fr) auto;gap:4px 8px;align-items:start}\
.field label{font-weight:600}.field input,.field select,.field textarea,.field .number,.field>p{grid-column:1/-1}\
input,select,textarea{font:inherit;padding:6px 8px;border-radius:8px;border:1px solid var(--border);background:var(--background);color:var(--text);max-width:100%}\
textarea{width:100%;font-family:ui-monospace,monospace}\
details.help summary{cursor:pointer;width:24px;height:24px;border-radius:50%;border:1px solid var(--border);text-align:center;list-style:none}\
details.help[open]{grid-column:1/-1}details.advanced summary{cursor:pointer;font-weight:600}\
nav.menu ul{list-style:none;margin:0;padding:0}nav.menu a{text-decoration:none}\
nav.menu li.current>a{font-weight:700;color:var(--text)}nav.menu li.not-planned>a{color:var(--muted)}\
.tabbar,.subtabs{display:flex;flex-wrap:wrap;gap:4px 14px;padding:6px 0}.subtabs{border-top:1px solid var(--border)}\
nav.sidebar details,nav.simple details{margin-bottom:8px}nav.sidebar li{padding:2px 0 2px 10px}\
nav.simple{display:flex;flex-wrap:wrap;gap:var(--gap-md)}nav.simple li{display:inline-block;margin-right:10px}\
.guide h3{font-size:var(--heading)}.guide table{font-size:var(--small)}\
@media (max-width:720px){.frame.sidebar{grid-template-columns:minmax(0,1fr)}header.top{padding:10px}nav.tools{margin-left:0}.frame{padding:12px}}\
";

/// The countdown on the keep banner. Without it the page still shows the
/// seconds left when it was drawn; with it, the number counts down and the
/// page reloads at zero to show the undo.
pub const KEEP_SCRIPT: &str = "\
document.addEventListener('DOMContentLoaded',function(){\
var h=[].slice.call(document.querySelectorAll('h2')).filter(function(e){return /Keep them\\? \\d+ s left/.test(e.textContent)})[0];\
if(!h){return}var n=parseInt(h.textContent.replace(/\\D+/g,' ').trim(),10);\
setInterval(function(){n=Math.max(0,n-1);h.textContent='Keep them? '+n+' s left';if(n===0){setTimeout(function(){location.reload()},1500)}},1000);});";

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
    fn markdown_makes_structure_and_escapes_the_rest() {
        let html = markdown("# Title\n\nSome **bold** and `<code>`.\n\n- one\n- two\n\n| a | b |\n|---|---|\n| 1 | 2 |\n\n```\n<raw>\n```\n<script>alert(1)</script>");
        assert!(html.contains("<h3 id=\"guide-title\">Title</h3>"));
        assert!(html.contains("<strong>bold</strong>") && html.contains("<code>&lt;code&gt;</code>"));
        assert!(html.contains("<ul><li>one</li><li>two</li></ul>"));
        assert!(html.contains("<th>a</th>") && html.contains("<td>2</td>"));
        assert!(html.contains("&lt;raw&gt;") && !html.contains("<script>"));
    }

    #[test]
    fn markdown_links_cannot_run_script() {
        assert!(!markdown("[click](javascript:alert(1))").contains("href"));
        assert!(markdown("[RFC](https://www.rfc-editor.org/rfc/rfc2131)").contains("href=\"https://www.rfc-editor.org/rfc/rfc2131\""));
        assert!(!markdown("[x](//evil.example)").contains("href"));
    }

    #[test]
    fn the_stylesheet_has_both_palettes_from_the_tokens() {
        let css = stylesheet();
        assert!(css.contains(&format!("--background:{}", ThemeName::Light.tokens().background.hex())));
        assert!(css.contains(&format!("--background:{}", ThemeName::Dark.tokens().background.hex())));
        assert!(css.contains("prefers-color-scheme: dark"));
    }
}
