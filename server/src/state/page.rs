//! The state view's page (ST-6): `/state` lists every table wick keeps or
//! reads, `/state/<table>` shows one, for the logged-in owner.
//!
//! In plain words: the page an engineer opens to see what wick holds now.
//! Each table says, in the plain word and the expert's, what one row is,
//! where it is held (wickd's memory, the disk, the machine), the number
//! that bounds it, and which step of the lifecycle writes and reads it.
//! Everything is drawn by core's one renderer (`wick_core::state::list`
//! and `table`) from the tables' declarations: this file names no table.
//!
//! What it costs, which the page says too: the list asks the machine
//! nothing and copies no row; a table in memory or on disk copies at most
//! `state_rows_shown` rows; a table on the machine asks at most its one
//! question (the devices on the Wi-Fi: one per access point), and none
//! when an answer younger than `look_cache_seconds` is kept. Nothing
//! reloads by itself.
//!
//! Expert terms: read-only introspection view, server-rendered.

use actix_web::http::StatusCode;
use actix_web::{web, HttpRequest, HttpResponse};
use wick_core::state::{At, Counted, Held, Row, Table, Viewer};
use wick_core::{Action, ColumnName, Node};
use wick_router::programs::TABLES;

use super::{disk, machine, memory};
use crate::config::STATE_ROWS_SHOWN;
use crate::pages;
use crate::wick::Wick;

pub const SOURCE: &str = file!();

/// What the list says before the tables, so it can be read with no code.
const ABOUT: &str = "Everything wick keeps or reads to do its work, as tables: what wickd keeps in its memory, what wick keeps on disk, and what the machine holds that wick reads or changes. Each table says what one row is, the number that bounds it (its cap) and the steps of a change that write and read it (look, choose, check, plan, apply, keep). Open a table for what each column means, who reads and changes it, and its rows.";

/// What the list costs, said on it.
const COST: &str = "This list asks the machine nothing and copies no row: memory tables are counted by the parts that hold them, disk tables from their files' sizes, machine tables from what the machine said lately, while it is fresh (else their rows are not counted: open the table to read them). A personal column is shown to you, the owner, only; a secret one to nobody.";

pub fn routes(config: &mut web::ServiceConfig) {
    config.route("/state", web::get().to(list_page)).route("/state/{table}", web::get().to(table_page));
}

async fn list_page(req: HttpRequest, wick: web::Data<Wick>) -> HttpResponse {
    let shared = wick.clone();
    match web::block(move || list_screen(&shared)).await {
        Ok(body) => pages::show(&wick, &req, "The state", None, body).await,
        Err(_) => not_shown(&wick, &req).await,
    }
}

async fn table_page(req: HttpRequest, table: web::Path<String>, wick: web::Data<Wick>) -> HttpResponse {
    let (shared, id) = (wick.clone(), table.into_inner());
    match web::block(move || table_screen(&shared, &id)).await {
        Ok(Some(body)) => pages::show(&wick, &req, "The state", None, body).await,
        Ok(None) => {
            pages::message_with(&wick, &req, StatusCode::NOT_FOUND, "Not found", "There is no table of the state by that name.").await
        }
        Err(_) => not_shown(&wick, &req).await,
    }
}

async fn not_shown(wick: &web::Data<Wick>, req: &HttpRequest) -> HttpResponse {
    pages::message_with(wick, req, StatusCode::INTERNAL_SERVER_ERROR, "Not shown", "wickd could not finish that request.").await
}

/// Every table's count, memory first, then disk, then the machine; one
/// lock at a time, and nothing asked of the machine.
pub fn counts(wick: &Wick) -> Vec<Counted> {
    let mut counts: Vec<Counted> = memory(wick, 0).into_iter().map(|(c, _)| c).collect();
    counts.extend(disk::disk(wick, &|_| 0).into_iter().map(|(c, _)| c));
    let (said, asking) = wick.life().said_for_a_page(wick.now());
    counts.extend(machine::counts(&said, asking));
    counts
}

/// The list: every table, with what the list costs.
pub fn list_screen(wick: &Wick) -> Node<Action> {
    let drawn = links_as_markdown(rows_as_folds(wick_core::state::list(&counts(wick), &|t| format!("/state/{}", t.id))));
    let about = Node::card(vec![Node::body(ABOUT), Node::muted(COST)]);
    match drawn {
        Node::Column { gap, mut children } => {
            children.insert(1.min(children.len()), about);
            Node::Column { gap, children }
        }
        other => Node::column(vec![about, other]),
    }
}

/// How many rows a table's page or answer copies out (`state_rows_shown`).
pub fn rows_shown(wick: &Wick) -> usize {
    usize::try_from(wick.parameter(&STATE_ROWS_SHOWN)).unwrap_or(usize::MAX)
}

/// One table as read for its page or the API: its count, at most `most`
/// rows, and for a machine table how it was read and who touches it.
pub struct One {
    pub counted: Counted,
    pub rows: Vec<Row>,
    pub machine: Option<(machine::Read, Vec<machine::Toucher>)>,
}

/// Read one table, or None when no table has this id. A machine table asks
/// at most its question; a table in memory or on disk asks nothing.
pub fn one(wick: &Wick, id: &str, most: usize) -> Option<One> {
    if let Some(found) = TABLES.iter().find(|t| t.table.id == id) {
        let reads = machine::asking(wick);
        let mut read = machine::read(found, &reads, wick.machine.as_ref(), most);
        let touched = machine::touched_by(found, wick.life().concepts());
        let (counted, rows) = (read.counted, std::mem::take(&mut read.rows));
        return Some(One { counted, rows, machine: Some((read, touched)) });
    }
    let in_memory = memory(wick, 0).iter().any(|(c, _)| c.table.id == id);
    let (counted, rows) = if in_memory {
        memory(wick, most).into_iter().find(|(c, _)| c.table.id == id)?
    } else {
        disk::disk(wick, &|table| if table == id { most } else { 0 }).into_iter().find(|(c, _)| c.table.id == id)?
    };
    Some(One { counted, rows, machine: None })
}

/// One table's page, or None when no table has this id.
pub fn table_screen(wick: &Wick, id: &str) -> Option<Node<Action>> {
    let most = rows_shown(wick);
    let found = one(wick, id, most)?;
    let more = match found.machine {
        Some((read, touched)) => {
            let mut how = vec![Node::heading("How it was read")];
            how.push(Node::body(format!("Questions asked of the machine for this page: {}.", read.asked)));
            how.extend(read.notes.into_iter().map(Node::muted));
            how.push(Node::heading("Who reads and changes it"));
            if touched.is_empty() {
                how.push(Node::muted("No way declares it."));
            }
            how.extend(touched.into_iter().map(|(job, way, what)| Node::link(format!("{job}, way {way}: {what}"), Action::open(job))));
            Node::card(how)
        }
        None => {
            let held = match found.counted.table.held {
                Held::Memory => "It is held in wickd's memory and counted by the part that holds it, under that part's own lock.",
                Held::Disk => "It is held in a file; the page reads its size from the file system and never shows a file's text.",
                Held::Machine => "It is held by the machine.",
            };
            Node::card(vec![Node::heading("Where it is held"), Node::body(held)])
        }
    };
    Some(screen(&found.counted, &found.rows, most, more))
}

/// For `/lifecycle` (ST-9): under each stage of a change, and wickd's own
/// moments, the tables it writes and reads, each a link to its page. From
/// the declarations alone: nothing is counted or asked.
pub fn by_stage(wick: &Wick) -> Node<Action> {
    let tables: Vec<&'static Table> = counts(wick).into_iter().map(|c| c.table).collect();
    let moments = wick_core::Stage::ALL.into_iter().map(At::Stage).chain([At::Start, At::Tick, At::Request]);
    let mut card = vec![
        Node::heading("What each stage writes and reads"),
        Node::muted("The tables of the state each stage touches, from their declarations; each opens its page on /state."),
    ];
    for at in moments {
        let named = |writes: bool| {
            let found: Vec<String> = tables
                .iter()
                .flat_map(|t| {
                    t.steps
                        .iter()
                        .filter(move |s| s.at == at && s.writes == writes)
                        .map(move |s| format!("[{}](/state/{}) (`{}`)", t.plain, t.id, s.function))
                })
                .collect();
            if found.is_empty() {
                "nothing".to_string()
            } else {
                found.join(", ")
            }
        };
        let name = match at {
            At::Stage(stage) => stage.name(),
            other => other.word(),
        };
        card.push(Node::Markdown { text: format!("**{name}**: writes {}; reads {}.", named(true), named(false)) });
    }
    Node::card(card)
}

/// The renderer's page for the owner, with what this table adds and the
/// way back to the list.
fn screen(counted: &Counted, rows: &[Row], most: usize, more: Node<Action>) -> Node<Action> {
    let back = Node::Markdown { text: "[Every table of the state](/state)".to_string() };
    match wick_core::state::table(counted, rows, Viewer::Page, most) {
        Node::Column { gap, mut children } => {
            children.insert(children.len().saturating_sub(1), more);
            children.push(back);
            Node::Column { gap, children }
        }
        other => Node::column(vec![other, more, back]),
    }
}

/// Each table of the list as a shut row named by its title, its rows and
/// its size (UX-55: the list was 15.6 phone screens of full records); open,
/// its facts as names and values and the link to its page. A fact nobody
/// has read yet says so ("none yet"), not a bare dash.
fn rows_as_folds(node: Node<String>) -> Node<String> {
    match node {
        Node::Column { gap, children } => Node::Column { gap, children: children.into_iter().map(rows_as_folds).collect() },
        Node::Card { children } => Node::Card {
            children: children
                .into_iter()
                .flat_map(|child| match child {
                    Node::Table { columns, rows } => rows.into_iter().map(|row| table_row_as_fold(&columns, row)).collect(),
                    other => vec![other],
                })
                .collect(),
        },
        other => other,
    }
}

/// One table's row of the list as a fold (`rows_as_folds`).
fn table_row_as_fold(columns: &[ColumnName], row: Vec<Node<String>>) -> Node<String> {
    let words = |cell: Option<&Node<String>>| match cell {
        Some(Node::Text { text, .. }) => text.clone(),
        _ => String::new(),
    };
    let mut cells = row.into_iter();
    let (mut name, mut opens) = (Vec::new(), Vec::new());
    if let Some(Node::Column { children, .. }) = cells.next() {
        for child in children {
            match child {
                Node::Link { label, to } => {
                    name.push(label.clone());
                    opens.push(Node::Link { label: format!("Open {label}"), to });
                }
                other => opens.push(other),
            }
        }
    }
    let facts: Vec<Node<String>> = cells.collect();
    let line = format!("{}: {} rows, {}", name.join(" "), words(facts.get(1)), words(facts.get(2)));
    let said = |cell: Node<String>| match cell {
        Node::Text { text, .. } if text == "-" => Node::muted("none yet"),
        other => other,
    };
    let rows = columns.iter().skip(1).zip(facts).map(|(column, cell)| vec![Node::body(column.plain.clone()), said(cell)]).collect();
    let table = Node::Table { columns: vec![ColumnName::new("Fact", "fact"), ColumnName::new("Now", "now")], rows };
    let mut children = vec![table];
    children.push(Node::Row { gap: wick_core::Gap::Sm, children: opens });
    Node::Fold { summary: line, children }
}

/// The renderer's links (a path each) as the Markdown links pages draw:
/// `Action` has no kind for a path of the server's own (ST-1, choice 8).
fn links_as_markdown(node: Node<String>) -> Node<Action> {
    let all = |children: Vec<Node<String>>| children.into_iter().map(links_as_markdown).collect();
    match node {
        Node::Link { label, to } => Node::Markdown { text: format!("[{}]({to})", label.replace(['[', ']'], "")) },
        Node::Column { gap, children } => Node::Column { gap, children: all(children) },
        Node::Row { gap, children } => Node::Row { gap, children: all(children) },
        Node::Card { children } => Node::Card { children: all(children) },
        Node::Fold { summary, children } => Node::Fold { summary, children: all(children) },
        Node::Table { columns, rows } => Node::Table { columns, rows: rows.into_iter().map(all).collect() },
        Node::Button { label, .. } => Node::body(label),
        Node::Form { submit, .. } => Node::body(submit),
        Node::Text { text, role } => Node::Text { text, role },
        Node::Badge { text, status } => Node::Badge { text, status },
        Node::Code { text } => Node::Code { text },
        Node::Markdown { text } => Node::Markdown { text },
        Node::Anchor { id } => Node::Anchor { id },
        Node::Metrics { items } => Node::Metrics { items },
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use std::path::PathBuf;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::Arc;

    use actix_web::test::{call_service, init_service, read_body, TestRequest};
    use wick_core::{Answer, Command, Look, Thing, WayAbout};
    use wick_router::machine::Machine;
    use wick_router::simulated::Simulated;

    use super::*;

    /// A personal value the machine says (a device's address), and a
    /// secret one kept in a file: the first is shown to the owner only, the
    /// second to nobody, and neither goes into the journal.
    pub(crate) const PERSONAL: &str = "MARKER-st6-personal";
    pub(crate) const SECRET: &str = "MARKER-st6-secret";

    /// The board, counting every question it is asked, with one device's
    /// address in its answers changed to [`PERSONAL`].
    struct Counting {
        board: Simulated,
        asked: Arc<AtomicUsize>,
    }

    impl Machine for Counting {
        fn name(&self) -> &'static str {
            "simulated"
        }
        fn look(&self, way: &WayAbout, look: &Look) -> Answer {
            self.asked.fetch_add(1, Ordering::SeqCst);
            match self.board.look(way, look) {
                Answer::Text(text) => Answer::Text(text.replace("192.168.11.71", PERSONAL)),
                other => other,
            }
        }
        fn run(&self, way: &WayAbout, command: &Command) -> Result<String, String> {
            self.board.run(way, command)
        }
        fn has(&self, thing: &Thing) -> bool {
            self.board.has(thing)
        }
    }

    /// wickd on the counting board, its journal in a file beside a key
    /// and a certificate key that hold [`SECRET`].
    pub(crate) fn counted_wick(name: &str) -> (web::Data<Wick>, Arc<AtomicUsize>, PathBuf) {
        let (data, folder) = crate::handler_tests::wick(name);
        let Ok(wick) = Arc::try_unwrap(data.into_inner()) else { panic!("one Wick") };
        let asked = Arc::new(AtomicUsize::new(0));
        let machine: Arc<dyn Machine> = Arc::new(Counting { board: Simulated::new(), asked: Arc::clone(&asked) });
        let state = folder.join("state");
        let journal = wick_router::journal::Journal::in_file(state.join("journal.log"), 1 << 20, 2);
        for file in ["journal.key", "tls/key.pem", "pending-apply.json"] {
            let path = state.join(file);
            let _ = std::fs::create_dir_all(path.parent().unwrap_or(&state));
            assert!(std::fs::write(&path, SECRET).is_ok());
        }
        (web::Data::new(Wick { machine, journal, ..wick }), asked, folder)
    }

    /// A request in the Simple layout: the skinned layouts' frame has a
    /// glance (the router's name, its uplink) that reads on every page, the
    /// same on this one as on any other, and is not the state view's.
    fn get(path: &str, cookie: &str) -> actix_web::test::TestRequest {
        let cookie = format!("{cookie}; wick_layout=simple");
        TestRequest::get()
            .uri(path)
            .peer_addr(([127, 0, 0, 1], 50000).into())
            .insert_header(("host", "127.0.0.1:8088"))
            .insert_header(("cookie", cookie))
    }

    /// ST-6: the list asks the machine nothing; a machine table asks at
    /// most its one question (the devices on the Wi-Fi: one an access
    /// point, and the radios'); every table answers 200 for the owner.
    /// UX-55: each table of the list is a shut row named by its title, its
    /// rows and its size; an age nobody has read says "none yet".
    #[test]
    fn each_table_of_the_list_is_a_shut_row() {
        let columns = vec![
            ColumnName::new("Table", "id"),
            ColumnName::new("One row is", "row"),
            ColumnName::new("Rows", "count"),
            ColumnName::new("Size", "bytes"),
            ColumnName::new("Age", "of the kept answer"),
        ];
        let row = vec![
            Node::column(vec![Node::link("Address leases", "/state/leases".to_string()), Node::muted("DHCP leases")]),
            Node::body("one lease"),
            Node::body("3"),
            Node::body("120 B"),
            Node::body("-"),
        ];
        let folded =
            rows_as_folds(Node::column(vec![Node::card(vec![Node::heading("On disk"), Node::Table { columns, rows: vec![row] }])]));
        let mut html = String::new();
        crate::html::node(&links_as_markdown(folded), "t", &mut html);
        assert!(html.contains("<details class=\"fold\"><summary>Address leases: 3 rows, 120 B</summary>"), "{html}");
        assert!(html.contains("<p class=\"muted nowrap\">none yet</p>"), "{html}");
        assert!(html.contains("[Open Address leases]") || html.contains("href=\"/state/leases\">Open Address leases</a>"), "{html}");
    }

    #[cfg(feature = "developer")]
    #[test]
    fn the_list_asks_nothing_and_a_machine_table_at_most_its_question() {
        let (wick, asked, folder) = counted_wick("state-page-count");
        let (cookie, _) = crate::handler_tests::owner(&wick);
        let ids: Vec<&str> = counts(&wick).iter().map(|c| c.table.id).collect();
        actix_web::rt::System::new().block_on(async {
            let app = init_service(crate::app(wick.clone(), 64 * 1024)).await;
            asked.store(0, Ordering::SeqCst);
            let list = call_service(&app, get("/state", &cookie).to_request()).await;
            assert_eq!(list.status(), StatusCode::OK);
            assert_eq!(asked.load(Ordering::SeqCst), 0, "the list asked the machine");
            for id in &ids {
                asked.store(0, Ordering::SeqCst);
                let page = call_service(&app, get(&format!("/state/{id}"), &cookie).to_request()).await;
                assert_eq!(page.status(), StatusCode::OK, "{id}");
                let most = if *id == "stations" {
                    2
                } else if TABLES.iter().any(|t| t.table.id == *id) {
                    1
                } else {
                    0
                };
                assert!(asked.load(Ordering::SeqCst) <= most, "{id} asked {} questions", asked.load(Ordering::SeqCst));
            }
            let none = call_service(&app, get("/state/no-such-table", &cookie).to_request()).await;
            assert_eq!(none.status(), StatusCode::NOT_FOUND);
            let stranger = call_service(&app, get("/state/addresses", "").to_request()).await;
            assert_eq!(stranger.status(), StatusCode::SEE_OTHER, "no login, no state");
        });
        assert!(ids.len() >= 31, "{} tables", ids.len());
        let _ = std::fs::remove_dir_all(folder);
    }

    /// ST-6: a secret value is in no page; a personal one is on the
    /// owner's page; neither is written into the journal.
    #[cfg(feature = "developer")]
    #[test]
    fn a_secret_is_in_no_page_and_a_personal_value_only_on_the_owners() {
        let (wick, _, folder) = counted_wick("state-page-marker");
        let (cookie, _) = crate::handler_tests::owner(&wick);
        let ids: Vec<&str> = counts(&wick).iter().map(|c| c.table.id).collect();
        let mut pages = String::new();
        actix_web::rt::System::new().block_on(async {
            let app = init_service(crate::app(wick.clone(), 64 * 1024)).await;
            for path in std::iter::once("/state".to_string()).chain(ids.iter().map(|id| format!("/state/{id}"))) {
                let answer = call_service(&app, get(&path, &cookie).to_request()).await;
                pages.push_str(&String::from_utf8_lossy(&read_body(answer).await));
            }
        });
        let journal = wick.journal.recent(10_000).join("\n");
        let _ = std::fs::remove_dir_all(folder);
        assert!(!pages.contains(SECRET), "a secret was drawn");
        assert!(pages.contains(PERSONAL), "the owner sees a device's address");
        assert!(!journal.contains(SECRET) && !journal.contains(PERSONAL), "the journal holds neither");
    }
    /// ST-9: /lifecycle says under each stage which tables it writes and
    /// reads, each a link to its page, and asks the machine nothing more
    /// for it.
    #[cfg(all(feature = "developer", feature = "learn"))]
    #[test]
    fn the_lifecycle_page_names_each_stages_tables() {
        let (wick, asked, folder) = counted_wick("state-lifecycle");
        let (cookie, _) = crate::handler_tests::owner(&wick);
        let body = actix_web::rt::System::new().block_on(async {
            let app = init_service(crate::app(wick.clone(), 64 * 1024)).await;
            asked.store(0, Ordering::SeqCst);
            let page = call_service(&app, get("/lifecycle", &cookie).to_request()).await;
            String::from_utf8_lossy(&read_body(page).await).to_string()
        });
        let _ = std::fs::remove_dir_all(folder);
        assert!(body.contains("What each stage writes and reads"), "the card is on the page");
        for (stage, link) in [("Look", "/state/answers"), ("Apply", "/state/journal"), ("Keep", "/state/settings-files")] {
            let part = body.split(&format!("<strong>{stage}")).nth(1).unwrap_or_default();
            let line = part.split("</p>").next().unwrap_or_default();
            assert!(line.contains(&format!("href=\"{link}\"")), "{stage} names {link}: {line}");
        }
        assert_eq!(asked.load(Ordering::SeqCst), 0, "the stages' tables ask the machine nothing");
    }
    /// BB-23: what a table counts is what it draws. For every table whose
    /// count is known and within `state_rows_shown`, the owner is given as
    /// many rows as it counts, and is not told it was cut.
    #[test]
    fn every_table_draws_what_it_counts() {
        let (wick, _, folder) = counted_wick("state-counts-drawn");
        let _ = wick.guard.start_session([127, 0, 0, 1].into());
        let most = rows_shown(&wick);
        let ids: Vec<&str> = counts(&wick).iter().map(|c| c.table.id).collect();
        let mut wrong = Vec::new();
        for id in ids {
            let Some(found) = one(&wick, id, most) else { panic!("{id} is read") };
            let given = wick_core::state::given(&found.counted, Some(&found.rows), Viewer::Api, most);
            let drawn = given.cells.as_ref().map_or(0, Vec::len);
            if given.rows.is_some_and(|n| n <= most && n != drawn) || (given.cut && given.rows.is_some_and(|n| n <= most)) {
                wrong.push(format!("{id}: counts {:?}, draws {drawn}, cut {}", given.rows, given.cut));
            }
        }
        let _ = std::fs::remove_dir_all(folder);
        assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    }
    /// BB-24: wickd's settings say "kept secret" only on the rows that keep
    /// a hash, "not set" for a hash no file holds, and a cap that bounds
    /// this table, not the tokens.
    #[test]
    fn server_settings_say_secret_only_where_a_hash_is_kept() {
        let (wick, _, folder) = counted_wick("state-server-settings");
        let found = one(&wick, "server-settings", 200);
        let _ = std::fs::remove_dir_all(folder);
        let Some(found) = found else { panic!("server-settings is read") };
        let given = wick_core::state::given(&found.counted, Some(&found.rows), Viewer::Api, 200);
        let cells = given.cells.unwrap_or_default();
        let row = |key: &str| cells.iter().find(|r| r.contains(&("key", key.to_string()))).cloned().unwrap_or_default();
        let hash = |key: &str| row(key).into_iter().find(|(k, _)| *k == "hash").map(|(_, v)| v);
        assert_ne!(hash("keep_window_seconds").as_deref(), Some(wick_core::state::KEPT_SECRET), "a number keeps no hash");
        assert_eq!(hash("admin_password_hash").as_deref(), Some(wick_core::state::KEPT_SECRET), "the password's hash is kept");
        assert!(row("mcp_tokens").contains(&("from", "wickd.json".to_string())), "the test wickd has a token");
        assert!(!given.cap.contains("most_tokens"), "the cap: {}", given.cap);
        assert_eq!(cells.iter().filter(|r| r.contains(&("hash", wick_core::state::KEPT_SECRET.to_string()))).count(), 2);
    }
}
