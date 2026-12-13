//! The view tree: what a page looks like, as data.
//!
//! A job never writes HTML. It returns a tree of [`Node`]s (a column of
//! cards, a table, a badge), and a renderer translates the tree: the server
//! turns it into HTML for browsers and into plain text for MCP agents. The
//! tree is the whole contract with renderers, so it stays small: every kind
//! added here is one more `match` arm in every renderer (the compiler lists
//! them).
//!
//! `M` is what a link, button or form does when used; pages use
//! [`crate::Action`].

use serde::Serialize;

use crate::field::Field;
use crate::metric::{Metric, Reading};

/// One element of a page.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub enum Node<M> {
    /// Children top to bottom.
    Column {
        gap: Gap,
        children: Vec<Node<M>>,
    },
    /// Children left to right, wrapping when the screen is narrow.
    Row {
        gap: Gap,
        children: Vec<Node<M>>,
    },
    /// A surface with a border and padding; children top to bottom.
    Card {
        children: Vec<Node<M>>,
    },
    Text {
        text: String,
        role: TextRole,
    },
    /// A button that does one thing when pressed.
    Button {
        label: String,
        on_press: M,
        primary: bool,
    },
    /// A link to somewhere else in the app.
    Link {
        label: String,
        to: M,
    },
    /// A short coloured label: "up", "weak", "not built yet".
    Badge {
        text: String,
        status: Status,
    },
    /// Text shown exactly as written, in a fixed-width font: commands, files.
    Code {
        text: String,
    },
    /// Rows of cells under named columns. Each column has a plain name and
    /// the expert name shown beside it ("cost" / "metric").
    Table {
        columns: Vec<ColumnName>,
        rows: Vec<Vec<Node<M>>>,
    },
    /// A settings form: one input per field and a submit button.
    Form {
        on_submit: M,
        fields: Vec<Field>,
        submit: String,
    },
    /// A chapter of the built-in guide, written in a small Markdown subset
    /// (headings, paragraphs, lists, code, links, tables). Renderers escape
    /// everything and turn only that subset into structure.
    Markdown {
        text: String,
    },
    /// A named place on the page that a menu item can link to (the old
    /// menus' sections: `password`, `logs`). Renderers that cannot link
    /// within a page (plain text) skip it. The id is a fixed word from the
    /// job's code, never from the network.
    Anchor {
        id: String,
    },
    /// The numbers a job measures now, as a compact grid: each with its
    /// plain name, its value and unit, its expert term (on hover and in
    /// small print) and whether it is good news ([`Metric::status`]). A
    /// number that could not be read says so, with the reason, never a
    /// zero (BD-05).
    Metrics {
        items: Vec<Metric>,
    },
    /// Children folded away under a one-line summary that opens them (a
    /// long reference table, every option of a job). Opens with a click,
    /// with no script; renderers that cannot fold (plain text) show the
    /// summary and then the children.
    Fold {
        summary: String,
        children: Vec<Node<M>>,
    },
}

impl Metric {
    /// What a reading means, for its colour and its words: good news (a
    /// state the job calls good), bad news, a number nobody could read
    /// (a warning: the page cannot tell), or plain information.
    pub fn status(&self) -> Status {
        match &self.reading {
            Reading::State { good: Some(true), .. } => Status::Ok,
            Reading::State { good: Some(false), .. } => Status::Problem,
            Reading::Unknown(_) => Status::Warning,
            _ => Status::Neutral,
        }
    }
}

/// The heading of a [`Node::not_here`] card.
pub const NOT_HERE: &str = "Not here";

/// Spacing between children, resolved from the theme by each renderer.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub enum Gap {
    Sm,
    Md,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub enum TextRole {
    /// The page's name; one per page.
    Title,
    /// A section's name, usually the first line of a card.
    Heading,
    Body,
    /// Quieter text: expert terms, hints, timestamps.
    Muted,
    /// Words for a screen reader only, beside what the eye reads: "not
    /// counted" after a dash that stands alone on the page.
    Spoken,
}

/// What a badge means. Each has its own colour in every theme.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub enum Status {
    Ok,
    Warning,
    Problem,
    /// Plain information, no judgement.
    Neutral,
}

/// A table column: the plain name people read first, the expert name
/// beside it so experts find their way ("out through" / "interface"), and
/// what kind of column it is, so a renderer never reads its words (ARCH-8).
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct ColumnName {
    pub plain: String,
    pub expert: String,
    pub kind: ColumnKind,
}

/// What a column holds, for how it is drawn (K-23, ARCH-8).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
pub enum ColumnKind {
    /// Anything: words, numbers or moments, as its cells show.
    #[default]
    Plain,
    /// The expert term of the name in the column before it: a table of
    /// names, terms and values reads as a list of names and values.
    Term,
    /// A setting's value before a plan (what goes).
    Before,
    /// A setting's value after a plan (what comes).
    After,
}

impl ColumnName {
    pub fn new(plain: &str, expert: &str) -> ColumnName {
        ColumnName { plain: plain.to_string(), expert: expert.to_string(), kind: ColumnKind::Plain }
    }

    /// The middle column of a names-and-values table: each name's expert term.
    pub fn term() -> ColumnName {
        ColumnName { kind: ColumnKind::Term, ..ColumnName::new("expert term", "term") }
    }

    /// This column holds the values before a change.
    pub fn before(self) -> ColumnName {
        ColumnName { kind: ColumnKind::Before, ..self }
    }

    /// This column holds the values after a change.
    pub fn after(self) -> ColumnName {
        ColumnName { kind: ColumnKind::After, ..self }
    }
}

impl<M> Node<M> {
    pub fn text(text: impl Into<String>, role: TextRole) -> Self {
        Node::Text { text: text.into(), role }
    }

    pub fn title(text: impl Into<String>) -> Self {
        Node::text(text, TextRole::Title)
    }

    pub fn heading(text: impl Into<String>) -> Self {
        Node::text(text, TextRole::Heading)
    }

    pub fn body(text: impl Into<String>) -> Self {
        Node::text(text, TextRole::Body)
    }

    pub fn muted(text: impl Into<String>) -> Self {
        Node::text(text, TextRole::Muted)
    }

    /// Words a screen reader says and the page does not show ([`TextRole::Spoken`]).
    pub fn spoken(text: impl Into<String>) -> Self {
        Node::text(text, TextRole::Spoken)
    }

    pub fn badge(text: impl Into<String>, status: Status) -> Self {
        Node::Badge { text: text.into(), status }
    }

    pub fn code(text: impl Into<String>) -> Self {
        Node::Code { text: text.into() }
    }

    pub fn button(label: impl Into<String>, on_press: M, primary: bool) -> Self {
        Node::Button { label: label.into(), on_press, primary }
    }

    pub fn link(label: impl Into<String>, to: M) -> Self {
        Node::Link { label: label.into(), to }
    }

    pub fn card(children: Vec<Node<M>>) -> Self {
        Node::Card { children }
    }

    pub fn column(children: Vec<Node<M>>) -> Self {
        Node::Column { gap: Gap::Md, children }
    }

    pub fn row(children: Vec<Node<M>>) -> Self {
        Node::Row { gap: Gap::Sm, children }
    }

    /// A card for parts of the job that the old menus have and this page
    /// does not do, each with its anchor, so a menu link to it lands on an
    /// honest sentence instead of nowhere: `[("roaming", "Roaming: ...")]`.
    pub fn not_here(parts: &[(&str, &str)]) -> Self {
        let mut children = vec![Node::heading(NOT_HERE)];
        for (anchor, says) in parts {
            children.push(Node::anchor(anchor));
            children.push(Node::body(*says));
        }
        Node::card(children)
    }

    /// A place a menu item can link to: `Node::anchor("logs")`.
    pub fn anchor(id: &str) -> Self {
        Node::Anchor { id: id.to_string() }
    }

    /// Lift a tree into another kind of message, so a parent can place a
    /// child's page and route the child's links back to itself.
    pub fn map<N>(self, f: &impl Fn(M) -> N) -> Node<N> {
        let all = |c: Vec<Node<M>>| c.into_iter().map(|n| n.map(f)).collect();
        match self {
            Node::Column { gap, children } => Node::Column { gap, children: all(children) },
            Node::Row { gap, children } => Node::Row { gap, children: all(children) },
            Node::Card { children } => Node::Card { children: all(children) },
            Node::Text { text, role } => Node::Text { text, role },
            Node::Button { label, on_press, primary } => Node::Button { label, on_press: f(on_press), primary },
            Node::Link { label, to } => Node::Link { label, to: f(to) },
            Node::Badge { text, status } => Node::Badge { text, status },
            Node::Code { text } => Node::Code { text },
            Node::Table { columns, rows } => Node::Table { columns, rows: rows.into_iter().map(all).collect() },
            Node::Form { on_submit, fields, submit } => Node::Form { on_submit: f(on_submit), fields, submit },
            Node::Markdown { text } => Node::Markdown { text },
            Node::Anchor { id } => Node::Anchor { id },
            Node::Metrics { items } => Node::Metrics { items },
            Node::Fold { summary, children } => Node::Fold { summary, children: all(children) },
        }
    }

    /// Every piece of text a person would read, depth first: texts, labels,
    /// badges, code, column names and field labels. Handy in tests.
    pub fn labels(&self) -> Vec<&str> {
        match self {
            Node::Column { children, .. } | Node::Row { children, .. } | Node::Card { children } => {
                children.iter().flat_map(Node::labels).collect()
            }
            Node::Text { text, .. } | Node::Badge { text, .. } | Node::Code { text } | Node::Markdown { text } => vec![text.as_str()],
            Node::Button { label, .. } | Node::Link { label, .. } => vec![label.as_str()],
            Node::Table { columns, rows } => {
                let names = columns.iter().map(|c| c.plain.as_str());
                names.chain(rows.iter().flatten().flat_map(Node::labels)).collect()
            }
            Node::Form { fields, submit, .. } => fields.iter().map(|f| f.label.as_str()).chain([submit.as_str()]).collect(),
            Node::Anchor { .. } => Vec::new(),
            Node::Metrics { items } => items.iter().map(|m| m.plain.as_str()).collect(),
            Node::Fold { summary, children } => std::iter::once(summary.as_str()).chain(children.iter().flat_map(Node::labels)).collect(),
        }
    }

    /// Change every settings form in the tree, depth first: `change` gets
    /// what the form does when sent and its fields. The server uses it to
    /// put back what the owner typed, with each problem under its field,
    /// and to show the old product's names beside the labels.
    pub fn each_form(&mut self, change: &mut dyn FnMut(&M, &mut Vec<Field>)) {
        match self {
            Node::Column { children, .. } | Node::Row { children, .. } | Node::Card { children } | Node::Fold { children, .. } => {
                children.iter_mut().for_each(|c| c.each_form(change));
            }
            Node::Table { rows, .. } => rows.iter_mut().flatten().for_each(|c| c.each_form(change)),
            Node::Form { on_submit, fields, .. } => change(on_submit, fields),
            _ => {}
        }
    }

    /// The first card in the tree, depth first. A job's page starts with
    /// its "now" card (what the job is doing right now), so this is the
    /// job's state in one card, for the first page.
    pub fn first_card(&self) -> Option<&Node<M>> {
        match self {
            Node::Card { .. } => Some(self),
            Node::Column { children, .. } | Node::Row { children, .. } => children.iter().find_map(Node::first_card),
            _ => None,
        }
    }

    /// The named sections of the tree, depth first: each anchor that is
    /// followed in its card by a heading, as (anchor id, heading). The
    /// "On this page" links under a job's title are made from these.
    /// A folded card (a shut part of a job's page) is named by its fold:
    /// its first anchor with the fold's line; anchors further in keep their
    /// own headings.
    pub fn sections(&self) -> Vec<(&str, &str)> {
        match self {
            Node::Card { children } => card_sections(children),
            Node::Fold { summary, children } => {
                let mut found = Vec::new();
                for child in children {
                    match child {
                        Node::Card { children: inner } => {
                            let leading = inner.iter().take_while(|c| matches!(c, Node::Anchor { .. })).count();
                            if let (true, Some(Node::Anchor { id })) = (found.is_empty(), inner.first()) {
                                found.push((id.as_str(), summary.as_str()));
                            }
                            found.extend(card_sections(&inner[leading..]));
                        }
                        other => found.extend(other.sections()),
                    }
                }
                found
            }
            Node::Column { children, .. } | Node::Row { children, .. } => children.iter().flat_map(Node::sections).collect(),
            _ => Vec::new(),
        }
    }

    /// What every "Not here" card in the tree says ([`Node::not_here`]),
    /// depth first: the parts of a job the old menus have and this page
    /// does not do, so the guide can list them from the program itself.
    pub fn not_here_parts(&self) -> Vec<&str> {
        match self {
            Node::Card { children } if matches!(children.first(), Some(Node::Text { text, role: TextRole::Heading }) if text == NOT_HERE) => {
                children
                    .iter()
                    .filter_map(|c| if let Node::Text { text, role: TextRole::Body } = c { Some(text.as_str()) } else { None })
                    .collect()
            }
            Node::Card { children } | Node::Column { children, .. } | Node::Row { children, .. } | Node::Fold { children, .. } => {
                children.iter().flat_map(Node::not_here_parts).collect()
            }
            _ => Vec::new(),
        }
    }

    /// The innermost card that holds the anchor `id`, depth first: a part
    /// of an old page that shows only that section of a job's page.
    pub fn card_with_anchor(&self, id: &str) -> Option<&Node<M>> {
        match self {
            Node::Card { children } => {
                let inner = children.iter().find_map(|c| c.card_with_anchor(id));
                let here = children.iter().any(|c| matches!(c, Node::Anchor { id: own } if own == id));
                inner.or(here.then_some(self))
            }
            Node::Column { children, .. } | Node::Row { children, .. } | Node::Fold { children, .. } => {
                children.iter().find_map(|c| c.card_with_anchor(id))
            }
            _ => None,
        }
    }

    /// Every anchor id the tree draws, depth first: the places a menu
    /// item can link to (`#section-<id>`).
    pub fn anchors(&self) -> Vec<&str> {
        match self {
            Node::Column { children, .. } | Node::Row { children, .. } | Node::Card { children } | Node::Fold { children, .. } => {
                children.iter().flat_map(Node::anchors).collect()
            }
            Node::Table { rows, .. } => rows.iter().flatten().flat_map(Node::anchors).collect(),
            Node::Anchor { id } => vec![id.as_str()],
            _ => Vec::new(),
        }
    }
}

/// The sections in one card's children: each anchor followed, in the
/// card, by a heading (alone or in a row), and the sections of the rest.
fn card_sections<M>(children: &[Node<M>]) -> Vec<(&str, &str)> {
    let mut found = Vec::new();
    for (index, child) in children.iter().enumerate() {
        if let Node::Anchor { id } = child {
            let heading = children[index + 1..].iter().find_map(|next| match next {
                Node::Text { text, role: TextRole::Heading } => Some(text.as_str()),
                Node::Row { children, .. } => children.iter().find_map(|c| match c {
                    Node::Text { text, role: TextRole::Heading } => Some(text.as_str()),
                    _ => None,
                }),
                _ => None,
            });
            if let Some(heading) = heading {
                found.push((id.as_str(), heading));
            }
        } else {
            found.extend(child.sections());
        }
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn map_carries_every_message_into_the_new_kind() {
        let page: Node<u8> = Node::column(vec![
            Node::link("go", 1),
            Node::Table { columns: vec![ColumnName::new("to", "destination")], rows: vec![vec![Node::button("b", 2, false)]] },
        ]);
        let mapped = page.map(&|m| m as u32 * 10);
        let Node::Column { children, .. } = mapped else { panic!("not a column") };
        assert!(matches!(children[0], Node::Link { to: 10, .. }));
        let Node::Table { rows, .. } = &children[1] else { panic!("not a table") };
        assert!(matches!(rows[0][0], Node::Button { on_press: 20, .. }));
    }

    #[test]
    fn each_form_reaches_a_form_inside_a_card() {
        let field = Field::new("name", "Name", "SSID", "", crate::field::FieldKind::Text { max_len: 8 }, "Wick");
        let mut page: Node<u8> =
            Node::column(vec![Node::card(vec![Node::Form { on_submit: 7, fields: vec![field], submit: "Check".into() }])]);
        let mut seen = Vec::new();
        page.each_form(&mut |sent_to, fields| {
            seen.push(*sent_to);
            fields[0].value = "Home".into();
        });
        assert_eq!(seen, [7]);
        assert_eq!(page.labels(), ["Name", "Check"]);
        let Node::Column { children, .. } = &page else { panic!("not a column") };
        let Node::Card { children } = &children[0] else { panic!("not a card") };
        assert!(matches!(&children[0], Node::Form { fields, .. } if fields[0].value == "Home"));
    }

    #[test]
    fn the_first_card_is_the_jobs_now_card() {
        let page: Node<()> =
            Node::column(vec![Node::title("T"), Node::card(vec![Node::heading("Now")]), Node::card(vec![Node::heading("Later")])]);
        assert_eq!(page.first_card().map(Node::labels), Some(vec!["Now"]));
    }

    #[test]
    fn sections_are_anchors_with_the_heading_that_follows_them() {
        let page: Node<()> = Node::column(vec![
            Node::card(vec![Node::anchor("status"), Node::heading("Now")]),
            Node::card(vec![Node::anchor("lonely"), Node::body("no heading")]),
            Node::card(vec![Node::anchor("marks"), Node::row(vec![Node::heading("Roads by mark"), Node::badge("2", Status::Neutral)])]),
        ]);
        assert_eq!(page.sections(), [("status", "Now"), ("marks", "Roads by mark")]);
    }

    #[test]
    fn the_not_here_parts_are_found_anywhere_in_a_page() {
        let page: Node<()> = Node::column(vec![
            Node::card(vec![Node::heading("Now"), Node::body("up")]),
            Node::not_here(&[("openvpn", "OpenVPN: not planned."), ("wps", "WPS: unsafe.")]),
        ]);
        assert_eq!(page.not_here_parts(), ["OpenVPN: not planned.", "WPS: unsafe."]);
    }

    #[test]
    fn the_card_with_an_anchor_is_the_innermost_one_holding_it() {
        let inner = Node::card(vec![Node::anchor("look"), Node::heading("How these pages look")]);
        let page: Node<()> = Node::column(vec![Node::card(vec![Node::heading("System"), inner.clone()])]);
        assert_eq!(page.card_with_anchor("look"), Some(&inner));
        assert_eq!(page.card_with_anchor("nowhere"), None);
    }

    #[test]
    fn labels_include_table_cells_and_badges() {
        let page: Node<()> = Node::card(vec![
            Node::heading("Roads"),
            Node::Table { columns: vec![ColumnName::new("to", "destination")], rows: vec![vec![Node::badge("up", Status::Ok)]] },
        ]);
        assert_eq!(page.labels(), ["Roads", "to", "up"]);
    }
    #[test]
    fn a_fold_is_searched_like_a_column_and_metrics_name_themselves() {
        let metric = Metric::new("devices", "Devices", "hosts", Reading::Count(3));
        let page: Node<u8> = Node::card(vec![
            Node::Metrics { items: vec![metric] },
            Node::Fold { summary: "All options".into(), children: vec![Node::anchor("inside"), Node::link("go", 1)] },
        ]);
        assert_eq!(page.labels(), ["Devices", "All options", "go"]);
        assert_eq!(page.anchors(), ["inside"]);
        let mapped = page.map(&|m| u32::from(m) + 1);
        let Node::Card { children } = mapped else { panic!("a card") };
        assert!(matches!(&children[1], Node::Fold { children, .. } if matches!(children[1], Node::Link { to: 2, .. })));
    }

    #[test]
    fn a_metric_says_good_bad_or_not_known() {
        let state = |good| Metric::new("x", "X", "x", Reading::State { words: "w".into(), good });
        assert_eq!(state(Some(true)).status(), Status::Ok);
        assert_eq!(state(Some(false)).status(), Status::Problem);
        assert_eq!(state(None).status(), Status::Neutral);
        assert_eq!(Metric::new("x", "X", "x", Reading::Unknown("needs root".into())).status(), Status::Warning);
        assert_eq!(Metric::new("x", "X", "x", Reading::Count(0)).status(), Status::Neutral);
    }
}
