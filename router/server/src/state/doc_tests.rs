//! `docs/state.md` is made from the tables' declarations, and this test
//! holds it equal to them (ST-9), the way `docs/lifecycle.md` is held to
//! `places.rs`. With `WICK_WRITE_DOCS=1` it writes the part between the
//! markers instead of comparing.

use std::path::Path;

use wick_core::state::{At, Counted, Held, Table, Viewer};

const DOC: &str = "docs/state.md";
const START: &str = "<!-- made from the code: start -->\n";
const END: &str = "<!-- made from the code: end -->\n";

/// Every table, in the order the page draws them.
fn tables() -> Vec<&'static Table> {
    let (wick, folder) = crate::handler_tests::wick("state-doc");
    let tables = super::page::counts(&wick).into_iter().map(|c| c.table).collect();
    let _ = std::fs::remove_dir_all(folder);
    tables
}

fn cell(text: &str) -> String {
    text.replace('|', "\\|").replace('\n', " ")
}

/// The steps in words: "Look (`Said::remember`, writes)".
fn steps(table: &Table) -> String {
    let at = |at: At| match at {
        At::Stage(stage) => stage.name().to_string(),
        other => other.word().to_string(),
    };
    let said: Vec<String> =
        table.steps.iter().map(|t| format!("{} (`{}`, {})", at(t.at), t.function, if t.writes { "writes" } else { "reads" })).collect();
    said.join("; ")
}

/// The part of `docs/state.md` made from the declarations.
fn markdown(tables: &[&'static Table]) -> String {
    let mut text = String::new();
    for held in Held::ALL {
        text.push_str(&format!("### {}\n\n", held.plain()));
        text.push_str("| Table | Plain name | Expert name | One row is | Columns (who may see) | Cap | Steps | Declared in |\n|---|---|---|---|---|---|---|---|\n");
        for table in tables.iter().filter(|t| t.held == held) {
            let columns: Vec<String> = table.columns.iter().map(|c| format!("`{}` {} ({})", c.key, c.plain, c.shown.word())).collect();
            let cap = wick_core::state::given(&Counted::rows_not_known(table, 0), None, Viewer::Page, 0).cap;
            text.push_str(&format!(
                "| `{}` | {} | {} | {} | {} | {} | {} | `{}` |\n",
                table.id,
                cell(table.plain),
                cell(table.expert),
                cell(table.row),
                cell(&columns.join(", ")),
                cell(&cap),
                cell(&steps(table)),
                table.source
            ));
        }
        text.push('\n');
    }
    text
}

/// ST-9: every table names at least one step, every function it names is
/// in its file, and `docs/state.md` holds exactly what the declarations say.
#[test]
fn the_state_doc_matches_the_code() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let tables = tables();
    assert!(tables.len() >= 31, "{} tables", tables.len());
    for table in &tables {
        assert!(!table.steps.is_empty(), "{} names no step", table.id);
        let text = std::fs::read_to_string(root.join(table.source.strip_prefix("router/").unwrap_or(table.source))).unwrap_or_default();
        let missing = table.functions_not_in(&text);
        assert!(missing.is_empty(), "{} names {missing:?}, not in {}", table.id, table.source);
    }
    let made = markdown(&tables);
    let path = root.join(DOC);
    let doc = std::fs::read_to_string(&path).unwrap_or_default();
    let Some((head, rest)) = doc.split_once(START) else { panic!("{DOC} needs the line {START:?}") };
    let (now, tail) = rest.split_once(END).unwrap_or((rest, ""));
    if std::env::var_os("WICK_WRITE_DOCS").is_some() {
        assert!(std::fs::write(&path, format!("{head}{START}{made}{END}{tail}")).is_ok(), "could not write {DOC}");
        return;
    }
    assert_eq!(now, made, "{DOC} must hold, between its markers, exactly what the declarations say (WICK_WRITE_DOCS=1 writes it)");
}
