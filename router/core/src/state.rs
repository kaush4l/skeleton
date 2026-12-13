//! The state: every table wick keeps or reads, declared as data, and the
//! one renderer that draws them.
//!
//! wick's **state** is three groups of tables ([`Held`]): what wickd keeps
//! in memory, what it keeps on disk, and what the machine holds that wick
//! reads or changes. A **table** is one kind of thing wick keeps many of,
//! with one meaning per row: the plans waiting for Apply, the journal's
//! lines, the kernel's road map.
//!
//! # How a table is declared
//!
//! Once, as a `static` [`Table`], in the file of the part that owns it (the
//! program's file for a machine table, the module that holds it for one of
//! wickd's own). The declaration says what a row is, each [`Column`] and
//! how it may be [`Shown`], the [`Cap`] that bounds the table, and the
//! steps ([`Touch`]) that write and read it. Every field must be given:
//! there are no defaults, so a column cannot forget to say who may see it.
//!
//! # What a caller gives the renderer
//!
//! - For the list ([`list`]): one [`Counted`] per table, the numbers the
//!   owning part reported about itself (rows, bytes now, bytes at its cap).
//!   The list needs no rows and never asks for any.
//! - For one table ([`table`]): its [`Counted`], the rows the part copied
//!   out (at most `most`, each a [`Row`] of cells keyed by column), who is
//!   looking ([`Viewer`]), and `most`, the server's `state_rows_shown`.
//!
//! # What the renderer promises
//!
//! - **Order.** Groups in the order memory, disk, machine; tables in the
//!   order given; columns in the order declared; rows in the order given.
//!   It never sorts.
//! - **Empty.** A group with no table says "None declared yet."; a table
//!   with no rows says "No rows now."
//! - **The bound.** At most `most` rows are drawn. When the table holds
//!   more (by the part's own count, or because more rows were handed in),
//!   the first `most` are drawn and a line under them says
//!   "Showing the first N of M rows."
//! - **Who sees what** ([`Viewer`], P-23). A cell is drawn only under a
//!   column its table declares; a cell whose key no column names is never
//!   drawn. A Secret value is never drawn, for anyone: the owner sees
//!   "kept secret" in its place, so the column is known to exist; an agent
//!   is not even told of the column. A table with a Personal column gives an
//!   agent its count and no rows.
//!
//! # What it never does
//!
//! It reads no file, runs no program, looks at no clock and holds no lock:
//! it draws only the values it is handed. It names no table: a new table is
//! one declaration, and the page, the API and the agent tool draw it with
//! no change of their own (design rule 1, `docs/judging/swarm-architect-2.md`
//! 1.4). It changes nothing anywhere: the state view only reads.

use std::time::Duration;

use serde::Serialize;

use crate::keep::Stage;
use crate::metric::Reading;
use crate::node::{ColumnName, Node, Status};
use crate::parameter::Parameter;

/// What the owner reads in place of a Secret value.
pub const KEPT_SECRET: &str = "kept secret";

/// What is drawn where a part gave no value for a declared column.
pub const NOT_GIVEN: &str = "not given";

/// One kind of thing wick keeps or reads many of, declared once by the part
/// that owns it. Every field must be given.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct Table {
    /// A short fixed word, unique among tables: `"addresses"`. The table's
    /// own page is `/state/<id>`.
    pub id: &'static str,
    /// The plain name: "Interfaces and their addresses".
    pub plain: &'static str,
    /// The expert name, often the question that reads it: "ip -j addr".
    pub expert: &'static str,
    /// What one row is: "one network interface".
    pub row: &'static str,
    /// The columns, in the order they are drawn.
    pub columns: &'static [Column],
    /// Where the table lives: wickd's memory, the disk, or the machine.
    pub held: Held,
    /// The named number that bounds it.
    pub cap: Cap,
    /// The steps that write and read it, each with the function that does
    /// it. Checked like the lifecycle's places ([`Table::functions_not_in`]).
    pub steps: &'static [Touch],
    /// The owner's file, as `file!()` there.
    pub source: &'static str,
}

/// One column of a table. `shown` has no default: leaving it out does not
/// compile.
///
/// ```compile_fail
/// use wick_core::state::Column;
/// let _ = Column { key: "address", plain: "Address", expert: "inet" };
/// ```
///
/// ```
/// use wick_core::state::{Column, Shown};
/// let _ = Column { key: "address", plain: "Address", expert: "inet", shown: Shown::Open };
/// ```
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub struct Column {
    /// The key a [`Row`]'s cell is given under: `"address"`.
    pub key: &'static str,
    pub plain: &'static str,
    pub expert: &'static str,
    /// Who may see this column's values.
    pub shown: Shown,
}

/// How a column's values may be shown (A99, A107).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub enum Shown {
    /// To anyone who may read the state.
    Open,
    /// To the owner only: it says something about a person or a device.
    Personal,
    /// To nobody, on any door.
    Secret,
}

impl Shown {
    /// The plain word, as the page marks a table: "personal".
    pub fn word(self) -> &'static str {
        match self {
            Shown::Open => "open",
            Shown::Personal => "personal",
            Shown::Secret => "secret",
        }
    }
}

/// Where a table lives. The list draws one group each, in this order.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub enum Held {
    /// In wickd's memory, owned by one of its parts.
    Memory,
    /// In a file wick keeps or writes.
    Disk,
    /// In the machine (the kernel or a program); wick keeps none of it.
    Machine,
}

impl Held {
    pub const ALL: [Held; 3] = [Held::Memory, Held::Disk, Held::Machine];

    /// The group's heading.
    pub fn plain(self) -> &'static str {
        match self {
            Held::Memory => "What wickd keeps in memory",
            Held::Disk => "What wick keeps on disk",
            Held::Machine => "What the machine holds, that wick reads or changes",
        }
    }
}

/// The named number that bounds a table (P-27: no table is without one).
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub enum Cap {
    /// A parameter the owner may change.
    Parameter(&'static Parameter),
    /// A named constant in the code, with its value: `("EVENTS_KEPT", 100)`.
    Constant(&'static str, u64),
    /// The machine's own: the kernel or the program bounds it, not wick.
    Machine,
}

/// When a table is touched: one of the lifecycle's stages, or wickd's own
/// work outside any change.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub enum At {
    Stage(Stage),
    /// When wickd starts.
    Start,
    /// On one of wickd's ticks (the clock, the keep window, the monitor).
    Tick,
    /// On a request at a door (a login, an agent's call).
    Request,
}

impl At {
    pub fn word(self) -> &'static str {
        match self {
            At::Stage(stage) => stage.name(),
            At::Start => "Start",
            At::Tick => "A tick",
            At::Request => "A request",
        }
    }
}

/// One step that writes or reads a table, and the function that does it,
/// as `Type::method` or `function`: it must be in the table's `source`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub struct Touch {
    pub at: At,
    pub writes: bool,
    pub function: &'static str,
}

impl Table {
    /// Whether any column is shown as `shown`.
    pub fn holds(&self, shown: Shown) -> bool {
        self.columns.iter().any(|c| c.shown == shown)
    }

    /// Design rule 3: the functions this table's steps name that are not
    /// in `text`, the text of its `source` (core reads no file, so the
    /// caller's test reads it). Found as `fn <name>(` or `fn <name><`, the
    /// way `server/src/places.rs` finds the lifecycle's functions. Empty
    /// means every one is there.
    pub fn functions_not_in(&self, text: &str) -> Vec<&'static str> {
        let present = |function: &str| {
            let name = function.rsplit("::").next().unwrap_or(function);
            text.contains(&format!("fn {name}(")) || text.contains(&format!("fn {name}<"))
        };
        self.steps.iter().map(|t| t.function).filter(|f| !present(f)).collect()
    }
}

/// What a part reports about one of its own tables, counted under its own
/// lock (design rule 2). Numbers only: the list is drawn from these alone.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct Counted {
    pub table: &'static Table,
    /// Rows held now; None when the part cannot say without reading what
    /// it would not read for a count (a file's lines, the machine's
    /// answer). Drawn as [`NOT_COUNTED`], never as 0.
    pub rows: Option<usize>,
    /// Bytes held now.
    pub bytes: usize,
    /// Bytes when every cap is full, when the part can say.
    pub fullest: Option<usize>,
    /// For a machine table: how old the kept answer is.
    pub age: Option<Duration>,
    /// For a [`Cap::Parameter`]: the value in use. None draws the default,
    /// marked as the default.
    pub cap_in_use: Option<i64>,
}

impl Counted {
    /// A count with nothing more to say than rows and bytes.
    pub fn new(table: &'static Table, rows: usize, bytes: usize) -> Counted {
        Counted { table, rows: Some(rows), bytes, fullest: None, age: None, cap_in_use: None }
    }

    /// A count whose rows are not known: only its bytes.
    pub fn rows_not_known(table: &'static Table, bytes: usize) -> Counted {
        Counted { rows: None, ..Counted::new(table, 0, bytes) }
    }
}

/// How a row count that is not known is drawn: a dash, then the word a
/// screen reader says (and a reader sees) in place of a number.
pub const NOT_COUNTED: &str = "- (not counted)";

/// One row a part copied out of its table: values keyed by column. Only a
/// key the table declares is ever drawn.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
pub struct Row {
    cells: Vec<(&'static str, String)>,
}

impl Row {
    pub fn new() -> Row {
        Row::default()
    }

    /// The row with one more cell: `Row::new().cell("address", "10.0.0.1")`.
    pub fn cell(mut self, key: &'static str, value: impl Into<String>) -> Row {
        self.cells.push((key, value.into()));
        self
    }

    fn value(&self, key: &str) -> Option<&str> {
        self.cells.iter().find(|(k, _)| *k == key).map(|(_, v)| v.as_str())
    }
}

/// Who is looking, by door. The owner's page and the owner's API see the
/// same; an agent sees less (design 1.5).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub enum Viewer {
    /// The logged-in owner, on the page `/state`.
    Page,
    /// The logged-in owner, through `GET /api/state`.
    Api,
    /// An agent, through the `state` tool.
    Agent,
}

impl Viewer {
    pub const ALL: [Viewer; 3] = [Viewer::Page, Viewer::Api, Viewer::Agent];

    /// Whether this viewer is told the column exists.
    fn lists(self, column: &Column) -> bool {
        !(self == Viewer::Agent && column.shown == Shown::Secret)
    }

    /// Whether this viewer is given the table's rows, or only its count.
    fn gets_rows(self, table: &Table) -> bool {
        self != Viewer::Agent || !table.holds(Shown::Personal)
    }
}

/// The list of every table, drawn from the parts' own counts. The same for
/// every viewer: it holds names and numbers, never a row. `open` makes the
/// link to a table's own page.
pub fn list<M>(counts: &[Counted], open: &dyn Fn(&'static Table) -> M) -> Node<M> {
    let mut children = vec![Node::title("The state"), Node::body(summary(counts))];
    for held in Held::ALL {
        let group: Vec<&Counted> = counts.iter().filter(|c| c.table.held == held).collect();
        let mut card = vec![Node::heading(held.plain())];
        if group.is_empty() {
            card.push(Node::body("None declared yet."));
        } else {
            let columns = [
                ("Table", "id"),
                ("One row is", "row"),
                ("Rows", "count"),
                ("Size", "bytes"),
                ("Cap", "bound"),
                ("Steps", "writers and readers"),
                ("Age", "of the kept answer"),
                ("Who may see", "classification"),
            ];
            let rows = group.into_iter().map(|c| list_row(c, open)).collect();
            card.push(Node::Table { columns: columns.iter().map(|(p, e)| ColumnName::new(p, e)).collect(), rows });
        }
        children.push(Node::card(card));
    }
    Node::column(children)
}

/// The line at the top: how many tables in each group, and the bytes in
/// memory now and at the fullest the caps allow.
fn summary(counts: &[Counted]) -> String {
    let held = |h| counts.iter().filter(|c| c.table.held == h).count();
    let memory: Vec<&Counted> = counts.iter().filter(|c| c.table.held == Held::Memory).collect();
    let now: usize = memory.iter().map(|c| c.bytes).sum();
    let fullest: usize = memory.iter().filter_map(|c| c.fullest).sum();
    let unsaid = memory.iter().filter(|c| c.fullest.is_none()).count();
    let mut line = format!(
        "{} tables: {} in memory, {} on disk, {} on the machine. In memory now: {}; at the fullest the caps allow: {}",
        counts.len(),
        held(Held::Memory),
        held(Held::Disk),
        held(Held::Machine),
        bytes(now),
        bytes(fullest),
    );
    if unsaid > 0 {
        line.push_str(&format!(" ({unsaid} of them do not say)"));
    }
    line.push('.');
    line
}

fn list_row<M>(counted: &Counted, open: &dyn Fn(&'static Table) -> M) -> Vec<Node<M>> {
    let table = counted.table;
    let marks: Vec<&str> = [Shown::Personal, Shown::Secret].into_iter().filter(|s| table.holds(*s)).map(Shown::word).collect();
    let who = if marks.is_empty() { Node::muted("open") } else { Node::badge(marks.join(", "), Status::Warning) };
    vec![
        Node::column(vec![Node::link(table.plain, open(table)), Node::muted(table.expert)]),
        Node::body(table.row),
        match counted.rows {
            Some(n) => Node::body(n.to_string()),
            None => Node::muted(NOT_COUNTED),
        },
        Node::body(bytes(counted.bytes)),
        Node::body(cap(counted)),
        Node::body(steps(table)),
        Node::body(counted.age.map_or_else(|| "-".to_string(), |a| Reading::Seconds(a.as_secs()).text())),
        who,
    ]
}

/// One table's own page for `viewer`: what a row is, each column it may
/// know of, the cap and the steps, then at most `most` rows.
pub fn table<M>(counted: &Counted, rows: &[Row], viewer: Viewer, most: usize) -> Node<M> {
    let table = counted.table;
    let columns: Vec<&Column> = table.columns.iter().filter(|c| viewer.lists(c)).collect();
    let meanings =
        columns.iter().map(|c| vec![Node::body(c.plain), Node::muted(c.expert), Node::muted(c.key), Node::body(c.shown.word())]).collect();
    let about = Node::card(vec![
        Node::heading("What it holds"),
        Node::body(format!("One row is {}.", table.row)),
        Node::Table {
            columns: vec![
                ColumnName::new("Column", "plain"),
                ColumnName::new("Expert name", "expert"),
                ColumnName::new("Key", "key"),
                ColumnName::new("Who may see", "classification"),
            ],
            rows: meanings,
        },
        Node::body(format!("Cap: {}.", cap(counted))),
        Node::body(format!("Steps: {}.", steps(table))),
        Node::muted(format!("Declared in {}", table.source)),
    ]);
    Node::column(vec![Node::title(table.plain), Node::muted(table.expert), about, rows_card(counted, rows, viewer, most, &columns)])
}

/// The rows, cut at `most`, with each value drawn only as its column allows.
fn rows_card<M>(counted: &Counted, rows: &[Row], viewer: Viewer, most: usize, columns: &[&Column]) -> Node<M> {
    let total = counted.rows.map(|n| n.max(rows.len()));
    let mut card = vec![Node::heading("Rows")];
    if !viewer.gets_rows(counted.table) {
        card.push(Node::body(format!(
            "{}. A row here says something about a person or a device, so an agent is told only how many there are.",
            total.map_or_else(|| format!("Rows: {NOT_COUNTED}"), |n| format!("{n} rows"))
        )));
        return Node::card(card);
    }
    match (total, rows.is_empty()) {
        (Some(0), _) => {
            card.push(Node::body("No rows now."));
            return Node::card(card);
        }
        (None, true) => {
            card.push(Node::body(format!("Rows: {NOT_COUNTED}; none were read for this page.")));
            return Node::card(card);
        }
        _ => {}
    }
    let drawn: Vec<Vec<Node<M>>> =
        rows.iter().take(most).map(|row| columns.iter().map(|column| Node::body(cell(row, column))).collect()).collect();
    let names = columns.iter().map(|c| ColumnName::new(c.plain, c.expert)).collect();
    let shown = drawn.len();
    card.push(Node::Table { columns: names, rows: drawn });
    match total {
        Some(total) if shown < total => card.push(Node::muted(format!("Showing the first {shown} of {total} rows."))),
        None if shown < rows.len() => {
            card.push(Node::muted(format!("Showing the first {shown} rows read; how many there are is not counted.")))
        }
        _ => {}
    }
    Node::card(card)
}

/// What one viewer is given of a table, as data, for the API (ST-7): the
/// same rules as the drawn page, decided here and nowhere else. Columns the
/// viewer may not know of are left out; a Secret cell is [`KEPT_SECRET`];
/// `cells` is None for the list, and for a viewer given the count only.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Given {
    pub id: &'static str,
    pub plain: &'static str,
    pub expert: &'static str,
    pub held: Held,
    pub row: &'static str,
    pub columns: Vec<Column>,
    /// Rows held now; None when not counted.
    pub rows: Option<usize>,
    pub bytes: usize,
    pub fullest: Option<usize>,
    /// For a machine table: how old the kept answer is, in seconds.
    pub age_seconds: Option<u64>,
    /// The cap in words, as the page says it.
    pub cap: String,
    pub steps: &'static [Touch],
    pub source: &'static str,
    /// Each row given, as (key, value) in the order of `columns`.
    pub cells: Option<Vec<Vec<(&'static str, String)>>>,
    /// Whether rows were left out at `most`.
    pub cut: bool,
}

/// One table for `viewer`: its declaration and count, and when `rows` is
/// Some, at most `most` of them as that viewer may have them.
pub fn given(counted: &Counted, rows: Option<&[Row]>, viewer: Viewer, most: usize) -> Given {
    let table = counted.table;
    let columns: Vec<Column> = table.columns.iter().filter(|c| viewer.lists(c)).copied().collect();
    let cells = rows
        .filter(|_| viewer.gets_rows(table))
        .map(|rows| rows.iter().take(most).map(|row| columns.iter().map(|c| (c.key, cell(row, c))).collect()).collect::<Vec<Vec<_>>>());
    let given_rows = rows.map_or(0, <[Row]>::len);
    let cut = cells.as_ref().is_some_and(|c| c.len() < counted.rows.unwrap_or(given_rows).max(given_rows));
    Given {
        id: table.id,
        plain: table.plain,
        expert: table.expert,
        held: table.held,
        row: table.row,
        columns,
        rows: counted.rows,
        bytes: counted.bytes,
        fullest: counted.fullest,
        age_seconds: counted.age.map(|a| a.as_secs()),
        cap: cap(counted),
        steps: table.steps,
        source: table.source,
        cells,
        cut,
    }
}

/// One value as its column allows: a Secret one never, whoever looks. A
/// Secret column with no value in this row says so, not "kept secret".
fn cell(row: &Row, column: &Column) -> String {
    match (column.shown, row.value(column.key)) {
        (Shown::Secret, Some(_)) => KEPT_SECRET.to_string(),
        (_, Some(value)) => value.to_string(),
        (_, None) => NOT_GIVEN.to_string(),
    }
}

/// The cap in words: the parameter's key and its value, or the constant's
/// name and value, or "the machine's own".
fn cap(counted: &Counted) -> String {
    match counted.table.cap {
        Cap::Parameter(p) => match counted.cap_in_use {
            Some(value) => format!("{} = {value} {}", p.key, p.unit),
            None => format!("{} = {} {} (the default)", p.key, p.default, p.unit),
        },
        Cap::Constant(name, value) => format!("{name} = {value}"),
        Cap::Machine => "the machine's own".to_string(),
    }
}

/// The steps in words: "written at Look (see); read at Plan (plan)".
fn steps(table: &Table) -> String {
    let part = |writes: bool| {
        let named: Vec<String> =
            table.steps.iter().filter(|t| t.writes == writes).map(|t| format!("{} ({})", t.at.word(), t.function)).collect();
        (!named.is_empty()).then(|| format!("{} at {}", if writes { "written" } else { "read" }, named.join(", ")))
    };
    let said: Vec<String> = [part(true), part(false)].into_iter().flatten().collect();
    if said.is_empty() {
        "none named".to_string()
    } else {
        said.join("; ")
    }
}

fn bytes(n: usize) -> String {
    Reading::Bytes(u64::try_from(n).unwrap_or(u64::MAX)).text()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A word that must never be drawn: it is only ever a Secret value.
    const MARKER: &str = "MARKER-st1-never-drawn";

    const MOST_THINGS: Parameter =
        Parameter { key: "most_things", label: "Most things", help: "A cap for the tests.", unit: "things", default: 32, min: 1, max: 64 };

    const OPEN_COLUMN: Column = Column { key: "name", plain: "Name", expert: "id", shown: Shown::Open };
    const SECRET_COLUMN: Column = Column { key: "hash", plain: "Hash", expert: "argon2id", shown: Shown::Secret };
    const PERSONAL_COLUMN: Column = Column { key: "address", plain: "Address", expert: "peer", shown: Shown::Personal };

    /// A table no code outside this test knows of.
    static TOKENS: Table = Table {
        id: "made-up-tokens",
        plain: "Made-up tokens",
        expert: "Guard::made_up",
        row: "one made-up token",
        columns: &[OPEN_COLUMN, SECRET_COLUMN],
        held: Held::Memory,
        cap: Cap::Parameter(&MOST_THINGS),
        steps: &[
            Touch { at: At::Request, writes: true, function: "Guard::add_token" },
            Touch { at: At::Stage(Stage::Look), writes: false, function: "see" },
        ],
        source: file!(),
    };

    static NEIGHBOURS: Table = Table {
        id: "made-up-neighbours",
        plain: "Made-up neighbours",
        expert: "ip -j neigh",
        row: "one device",
        columns: &[OPEN_COLUMN, PERSONAL_COLUMN, SECRET_COLUMN],
        held: Held::Machine,
        cap: Cap::Machine,
        steps: &[],
        source: file!(),
    };

    static LINES: Table = Table {
        id: "made-up-lines",
        plain: "Made-up lines",
        expert: "lines.log",
        row: "one line",
        columns: &[OPEN_COLUMN],
        held: Held::Disk,
        cap: Cap::Constant("LINES_KEPT", 3),
        steps: &[],
        source: file!(),
    };

    fn secret_row(name: &str) -> Row {
        Row::new().cell("name", name).cell("hash", MARKER).cell("address", "10.0.0.9")
    }

    fn rows(n: usize) -> Vec<Row> {
        (0..n).map(|i| secret_row(&format!("row-{i}"))).collect()
    }

    /// Everything in a tree, every value and name, as one text.
    fn drawn<M: std::fmt::Debug>(node: &Node<M>) -> String {
        format!("{node:?}")
    }

    fn open(table: &'static Table) -> &'static str {
        table.id
    }

    #[test]
    fn a_secret_value_is_in_no_drawn_tree_for_any_viewer() {
        for table in [&TOKENS, &NEIGHBOURS] {
            let counted = Counted::new(table, 2, 100);
            for viewer in Viewer::ALL {
                let page = drawn(&super::table::<()>(&counted, &rows(2), viewer, 10));
                assert!(!page.contains(MARKER), "{} drew a secret for {viewer:?}", table.id);
            }
            assert!(!drawn(&list(&[counted], &open)).contains(MARKER));
        }
    }

    #[test]
    fn the_owner_is_told_a_secret_column_exists_and_an_agent_is_not() {
        let counted = Counted::new(&TOKENS, 1, 10);
        for viewer in [Viewer::Page, Viewer::Api] {
            let page = super::table::<()>(&counted, &rows(1), viewer, 10);
            assert!(page.labels().contains(&KEPT_SECRET), "{viewer:?}");
            assert!(page.labels().contains(&"Hash"));
        }
        let agent = super::table::<()>(&counted, &rows(1), Viewer::Agent, 10);
        assert!(!agent.labels().contains(&KEPT_SECRET));
        assert!(!agent.labels().contains(&"Hash"));
        assert!(agent.labels().contains(&"row-0"));
    }

    #[test]
    fn an_agent_gets_only_the_count_of_a_table_with_a_personal_column() {
        let counted = Counted::new(&NEIGHBOURS, 2, 100);
        let agent = drawn(&super::table::<()>(&counted, &rows(2), Viewer::Agent, 10));
        assert!(!agent.contains("10.0.0.9") && !agent.contains("row-0"));
        assert!(agent.contains("2 rows."));
        let owner = drawn(&super::table::<()>(&counted, &rows(2), Viewer::Page, 10));
        assert!(owner.contains("10.0.0.9") && owner.contains("row-1"));
    }

    #[test]
    fn a_cell_no_column_declares_is_never_drawn() {
        let row = Row::new().cell("name", "kept").cell("not-a-column", "stray value");
        let page = drawn(&super::table::<()>(&Counted::new(&LINES, 1, 5), &[row], Viewer::Page, 10));
        assert!(page.contains("kept"));
        assert!(!page.contains("stray value"));
        let missing = drawn(&super::table::<()>(&Counted::new(&LINES, 1, 5), &[Row::new()], Viewer::Page, 10));
        assert!(missing.contains(NOT_GIVEN));
    }

    /// Design rule 1: the view names no table. Tables declared only in
    /// this test are drawn, each in its group and in the order given.
    #[test]
    fn the_view_draws_any_declaration_it_is_given_in_order() {
        let counts = [Counted::new(&NEIGHBOURS, 0, 0), Counted::new(&LINES, 0, 0), Counted::new(&TOKENS, 0, 0)];
        let page = list(&counts, &open);
        let labels = page.labels();
        let at = |word: &str| labels.iter().position(|l| *l == word);
        let order = [at(Held::Memory.plain()), at("Made-up tokens"), at(Held::Disk.plain()), at("Made-up lines")];
        let order: Vec<usize> = order.into_iter().flatten().chain(at(Held::Machine.plain())).chain(at("Made-up neighbours")).collect();
        assert_eq!(order.len(), 6, "every group and table is drawn: {labels:?}");
        assert!(order.windows(2).all(|w| w[0] < w[1]), "memory, disk, machine, each with its tables: {labels:?}");
        assert!(drawn(&page).contains("made-up-neighbours"), "each links to its own page");
        let empty = list::<()>(&[], &|_| ());
        assert_eq!(empty.labels().iter().filter(|l| **l == "None declared yet.").count(), 3);
    }

    /// Design rule 2: each part counts itself. The list shows the numbers
    /// the part gave, and a table's page says the part's count, not the
    /// number of rows it was handed.
    #[test]
    fn the_numbers_drawn_are_the_parts_own() {
        let counted = Counted { fullest: Some(4_000), cap_in_use: Some(16), ..Counted::new(&TOKENS, 7, 1_234) };
        let page = list(&[counted], &open);
        let labels = page.labels();
        assert!(labels.contains(&"7") && labels.contains(&"1.2 kB"), "{labels:?}");
        assert!(labels.contains(&"most_things = 16 things"));
        assert!(labels.iter().any(|l| l.contains("In memory now: 1.2 kB; at the fullest the caps allow: 4.0 kB")), "{labels:?}");
        let cut = drawn(&super::table::<()>(&Counted::new(&LINES, 950, 0), &rows(3), Viewer::Page, 200));
        assert!(cut.contains("Showing the first 3 of 950 rows."));
    }

    /// Design rule 3: a table's steps are checked like the lifecycle's
    /// places; a function named but not in its file is found.
    #[test]
    fn a_step_naming_a_function_not_in_its_file_is_found() {
        let text = "impl Guard {\n    pub fn add_token(&mut self) {}\n}\nfn see<T>() {}\n";
        assert!(TOKENS.functions_not_in(text).is_empty());
        assert_eq!(TOKENS.functions_not_in("fn add_tokens() {}"), ["Guard::add_token", "see"]);
    }

    #[test]
    fn an_empty_table_says_so() {
        let page = super::table::<()>(&Counted::new(&LINES, 0, 0), &[], Viewer::Page, 200);
        assert!(page.labels().contains(&"No rows now."));
    }

    #[test]
    fn a_table_at_its_bound_is_drawn_whole_and_over_it_is_cut_and_says_so() {
        let row_count = |node: &Node<()>| match node {
            Node::Column { children, .. } => children.iter().find_map(|c| match c {
                Node::Card { children } => children.iter().find_map(|n| match n {
                    Node::Table { rows, columns } if columns.first().is_some_and(|c| c.plain == "Name") => Some(rows.len()),
                    _ => None,
                }),
                _ => None,
            }),
            _ => None,
        };
        let at = super::table::<()>(&Counted::new(&LINES, 5, 0), &rows(5), Viewer::Page, 5);
        assert_eq!(row_count(&at), Some(5));
        assert!(!at.labels().iter().any(|l| l.starts_with("Showing")));
        let over = super::table::<()>(&Counted::new(&LINES, 6, 0), &rows(6), Viewer::Page, 5);
        assert_eq!(row_count(&over), Some(5));
        assert!(over.labels().contains(&"Showing the first 5 of 6 rows."));
        assert!(!drawn(&over).contains("row-5"), "the sixth row is not drawn");
    }

    #[test]
    fn a_cap_says_its_name_and_value() {
        assert_eq!(cap(&Counted::new(&TOKENS, 0, 0)), "most_things = 32 things (the default)");
        assert_eq!(cap(&Counted::new(&LINES, 0, 0)), "LINES_KEPT = 3");
        assert_eq!(cap(&Counted::new(&NEIGHBOURS, 0, 0)), "the machine's own");
        assert_eq!(steps(&TOKENS), "written at A request (Guard::add_token); read at Look (see)");
        assert_eq!(steps(&LINES), "none named");
    }
    /// A row count that is not known is said as not known, on the list and
    /// on the table's page, for every viewer; never as 0.
    #[test]
    fn a_row_count_not_known_is_said_so_and_never_drawn_as_zero() {
        let unknown = Counted::rows_not_known(&LINES, 640);
        let list = super::list::<()>(&[unknown], &|_| ());
        let row = match &list {
            Node::Column { children, .. } => children.iter().find_map(|c| match c {
                Node::Card { children } => children.iter().find_map(|n| match n {
                    Node::Table { rows, .. } => rows.first().cloned(),
                    _ => None,
                }),
                _ => None,
            }),
            _ => None,
        };
        let rows_cell = row.and_then(|r| r.get(2).cloned()).map(|cell| cell.labels().join(""));
        assert_eq!(rows_cell.as_deref(), Some(NOT_COUNTED), "the list's Rows cell");
        for viewer in Viewer::ALL {
            let page = super::table::<()>(&unknown, &[], viewer, 200);
            let said = page.labels().join("\n");
            assert!(said.contains(NOT_COUNTED), "{viewer:?}: {said}");
            assert!(!said.contains("No rows now") && !said.contains("0 rows"), "{viewer:?} drew a 0: {said}");
        }
        let read = super::table::<()>(&unknown, &[Row::new().cell("name", "one")], Viewer::Page, 200);
        assert!(read.labels().contains(&"one"), "rows read are drawn even when the total is not known");
    }
    /// ST-7: what the API is given follows the page's rules: a secret value
    /// for nobody, a secret column not even named to an agent, a personal
    /// table's count only to an agent, and every column to the owner.
    #[test]
    fn what_the_api_is_given_follows_the_pages_rules() {
        let rows = vec![secret_row("one"), secret_row("two"), secret_row("three")];
        let (tokens, neighbours) = (Counted::new(&TOKENS, 3, 300), Counted::new(&NEIGHBOURS, 3, 300));
        for viewer in Viewer::ALL {
            let given = super::given(&tokens, Some(&rows), viewer, 2);
            let said = format!("{given:?}");
            assert!(!said.contains(MARKER), "{viewer:?} was given a secret value");
            let cells = given.cells.clone().unwrap_or_default();
            assert!(cells.len() == 2 && given.cut, "{viewer:?}: {said}");
            let hash = given.columns.iter().any(|c| c.key == "hash");
            if viewer == Viewer::Agent {
                assert!(!hash && !said.contains("hash"), "an agent is not told a secret column exists");
            } else {
                assert!(hash && cells[0].contains(&("hash", KEPT_SECRET.to_string())), "{said}");
            }
            let personal = super::given(&neighbours, Some(&rows), viewer, 200);
            assert_eq!(personal.cells.is_none(), viewer == Viewer::Agent, "{viewer:?}: a personal table's rows");
            assert_eq!(personal.rows, Some(3));
        }
        let list = super::given(&tokens, None, Viewer::Api, 200);
        assert!(list.cells.is_none() && !list.cut, "the list is given no row");
    }
}
