//! The state view's first group: what wickd keeps in memory (ST-4).
//!
//! In plain words: wickd keeps a few lists in its memory between requests
//! (the plans waiting, the owner's logins, the newest answer times, the
//! monitor's histories, and so on). Each part of wickd that holds one
//! declares it as a table (`wick_core::state::Table`, in the part's own
//! file) and counts it itself, under its own lock: how many rows, how many
//! bytes, how many at its cap. This file is the one list of those parts
//! ([`memory`]); the page, the API and the agent tool that draw the state
//! (ST-6 to ST-8) read this list and name no table.
//!
//! Three rules hold it (the architect's second record, 1.4): the view names
//! no table; each part counts itself, and no two parts' locks are held
//! together; a table's steps name functions that are in its file. The
//! tests below hold the first and the third, and that every field of
//! `Wick` and of `Lifecycle` is a table or says why it is not one.
//!
//! What it costs: the list asks the machine nothing and copies no row
//! (`rows` 0); a table copies at most the rows asked for.
//!
//! Expert terms: introspection of in-memory state, per-part accounting.

mod disk;
#[cfg(test)]
mod doc_tests;
mod machine;
pub mod page;

use wick_core::state::{Counted, Row};

use crate::wick::{lock, Wick};

pub use page::routes;

/// Every table in wickd's memory, in the order the view draws them, each
/// counted by its own part under its own lock, one lock at a time, with at
/// most `rows` rows copied out (0 for the list).
pub fn memory(wick: &Wick, rows: usize) -> Vec<(Counted, Vec<Row>)> {
    let now = wick.now();
    let mut tables = crate::lifecycle::said::tables(&wick.life(), now, rows);
    tables.push(wick.guard.sessions_state(rows));
    tables.push(wick.steady.answer_times_state(rows));
    tables.push(crate::health::histories_state(&lock(&wick.health), rows));
    tables.push(lock(&wick.checks).state(rows));
    tables.push(lock(&wick.graphs).state(rows));
    tables.push(lock(&wick.wrong_passwords).state(rows));
    tables
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;
    use std::path::Path;

    use super::*;

    /// The field of `Wick` or `Lifecycle` that holds each memory table.
    const TABLE_OF: &[(&str, &str, &str)] = &[
        ("Lifecycle", "said", "answers"),
        ("Lifecycle", "plans", "plans"),
        ("Lifecycle", "ended", "endings"),
        ("Lifecycle", "dropped", "endings"),
        ("Wick", "guard", "sessions"),
        ("Wick", "steady", "answer-times"),
        ("Wick", "health", "monitor-histories"),
        ("Wick", "checks", "auto-check-reports"),
        ("Wick", "graphs", "graph-readings"),
        ("Wick", "wrong_passwords", "wrong-passwords"),
    ];

    /// Every other field, and why it is not a table of its own.
    const NOT_A_TABLE: &[(&str, &str, &str)] = &[
        ("Wick", "life", "the lifecycle: its own fields are counted below"),
        ("Wick", "started", "one instant"),
        ("Wick", "css", "the stylesheet, made once at start: a static file, not rows"),
        ("Wick", "default_layout", "one word"),
        ("Wick", "tuning", "the parameters in use: drawn on the lifecycle page"),
        ("Wick", "settings", "one folder"),
        ("Wick", "app_folder", "one folder: the app's files, sent as they are"),
        ("Wick", "listening", "where wickd listens: fixed at start, one row per listen address, shown on Admin access"),
        ("Wick", "clock", "the schedules runner's last minute: one value"),
        ("Wick", "journal", "a handle to the journal, a disk table (ST-5)"),
        ("Wick", "looking", "the jobs being looked at this moment: gone when each look ends"),
        ("Wick", "look_done", "a wake-up, holds nothing"),
        ("Wick", "layouts", "the layouts, fixed at start from the layout files (a disk table, ST-5)"),
        ("Wick", "pages", "every job's declaration, fixed by the code: the concepts page"),
        ("Wick", "warnings", "the settings files' warnings, fixed at start: on every page"),
        ("Wick", "machine", "the machine: its own tables are the machine group (ST-2)"),
        ("Wick", "cards", "functions, holds nothing"),
        ("Lifecycle", "machine", "the machine: its own tables are the machine group (ST-2)"),
        ("Lifecycle", "concepts", "one per job, fixed by the code: the concepts page"),
        ("Lifecycle", "layouts", "the layouts, fixed at start (a disk table, ST-5)"),
        ("Lifecycle", "looked", "one per job, pointing at the kept answers (`answers`)"),
        ("Lifecycle", "journal", "a handle to the journal, a disk table (ST-5)"),
        ("Lifecycle", "pending", "the undo record, a disk table (ST-5)"),
        ("Lifecycle", "keeper", "the one change in flight: drawn on every page while it waits"),
        ("Lifecycle", "settings_dir", "one folder"),
        ("Lifecycle", "rules", "the rules in use: parameters"),
        ("Lifecycle", "blocked", "one sentence"),
        ("Lifecycle", "agent_last_change", "one instant"),
        ("Lifecycle", "standing", "the timetable approvals, kept in schedule-approvals.json (a disk table, ST-5)"),
        ("Lifecycle", "left_out", "the jobs start left out, fixed at start: on the Status page"),
        ("Lifecycle", "guard_seen", "one fact and when it was seen"),
        ("Lifecycle", "unadopted", "the jobs not yet adopted at a first start: empty once adopting ends"),
        ("Lifecycle", "last_undo", "one value"),
    ];

    fn source(path: &str) -> String {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
        std::fs::read_to_string(root.join(path.strip_prefix("router/").unwrap_or(path))).unwrap_or_default()
    }

    /// The fields of `struct <name>` in `path`, as written there.
    fn fields(path: &str, name: &str) -> Vec<String> {
        let text = source(path);
        let start = text.find(&format!("pub struct {name} {{")).unwrap_or(0);
        let body = text[start..].split("\n}\n").next().unwrap_or_default();
        body.lines()
            .filter_map(|line| {
                line.trim_start()
                    .strip_prefix("pub ")
                    .or_else(|| (line.starts_with("    ") && !line.starts_with("     ")).then(|| line.trim_start()))
            })
            .filter_map(|line| line.split_once(':').map(|(field, _)| field.trim().to_string()))
            .filter(|field| !field.is_empty() && field.chars().all(|c| c.is_ascii_lowercase() || c == '_'))
            .collect()
    }

    /// ST-4: every field of `Wick` and of `Lifecycle` is a table of the
    /// state view, or says why it is not one; a new field must choose.
    #[test]
    fn every_field_of_wick_and_the_lifecycle_is_a_table_or_says_why_not() {
        let (wick, folder) = crate::handler_tests::wick("state-fields");
        let ids: BTreeSet<&str> = memory(&wick, 0).iter().map(|(c, _)| c.table.id).collect();
        let _ = std::fs::remove_dir_all(folder);
        for (owner, path) in [("Wick", "server/src/wick.rs"), ("Lifecycle", "server/src/lifecycle.rs")] {
            let found = fields(path, owner);
            assert!(found.len() > 10, "{owner}'s fields are read: {found:?}");
            for field in found {
                let table = TABLE_OF.iter().find(|(o, f, _)| *o == owner && *f == field).map(|(_, _, t)| *t);
                let reason = NOT_A_TABLE.iter().any(|(o, f, _)| *o == owner && *f == field);
                assert!(
                    table.is_some() || reason,
                    "{owner}::{field} is neither a table of the state view nor on NOT_A_TABLE with a reason"
                );
                if let Some(table) = table {
                    assert!(ids.contains(table), "{owner}::{field}'s table {table} is in the list");
                }
            }
        }
    }

    /// Design rule 3: each table's steps name functions that are in its
    /// file; and each table's id is its own.
    #[test]
    fn every_memory_tables_steps_are_in_its_file_and_its_id_is_its_own() {
        let (wick, folder) = crate::handler_tests::wick("state-steps");
        let tables = memory(&wick, 0);
        let _ = std::fs::remove_dir_all(folder);
        let mut ids = BTreeSet::new();
        for (counted, rows) in &tables {
            let table = counted.table;
            assert!(rows.is_empty(), "the list copies no row: {}", table.id);
            assert!(ids.insert(table.id), "{} is declared twice", table.id);
            assert_eq!(table.held, wick_core::state::Held::Memory, "{}", table.id);
            let missing = table.functions_not_in(&source(table.source));
            assert!(missing.is_empty(), "{} names {missing:?}, not in {}", table.id, table.source);
        }
    }

    /// ST-4: `fullest` moves when its parameter moves.
    #[test]
    fn the_bytes_at_the_cap_move_with_its_parameter() {
        let fullest = |kept: i64| {
            let mut tuning = wick_core::Tuning::default();
            tuning.set(&crate::config::ANSWER_TIMES_KEPT, kept);
            crate::steady::Steady::new(&tuning).answer_times_state(0).0.fullest
        };
        let (small, large) = (fullest(1_000), fullest(4_000));
        assert!(small.is_some_and(|s| large.is_some_and(|l| l == 4 * s)), "{small:?} {large:?}");
    }

    /// A table gives at most the rows asked for, and a Personal column's
    /// value only where the table declares it.
    #[test]
    fn a_table_copies_at_most_the_rows_asked_for() {
        let (wick, folder) = crate::handler_tests::wick("state-rows");
        for _ in 0..3 {
            let _ = wick.guard.start_session([127, 0, 0, 1].into());
        }
        let sessions = memory(&wick, 2).into_iter().find(|(c, _)| c.table.id == "sessions");
        let _ = std::fs::remove_dir_all(folder);
        let Some((counted, rows)) = sessions else { panic!("the sessions table") };
        assert_eq!((counted.rows, rows.len()), (Some(3), 2));
        assert!(counted.fullest.is_some_and(|f| f >= counted.bytes));
    }
    /// A Wick whose journal is a file in `folder/state`, as wickd's is.
    fn wick_with_files(name: &str) -> (Wick, std::path::PathBuf) {
        let (data, folder) = crate::handler_tests::wick(name);
        let Ok(wick) = std::sync::Arc::try_unwrap(data.into_inner()) else { panic!("one Wick") };
        let journal = wick_router::journal::Journal::in_file(folder.join("state/journal.log"), 1 << 20, 2);
        (Wick { journal, ..wick }, folder)
    }

    /// The cells of every row and every drawn tree, as text.
    fn everything_drawn(tables: &[(Counted, Vec<Row>)]) -> String {
        let mut all = String::new();
        for (counted, rows) in tables {
            all.push_str(&serde_json::to_string(&(counted, rows)).unwrap_or_default());
            let drawn: wick_core::Node<()> = wick_core::state::table(counted, rows, wick_core::state::Viewer::Page, 200);
            all.push_str(&drawn.labels().join("\n"));
        }
        all
    }

    /// ST-5: no file's text is in any disk table, whoever wrote it: the
    /// files hold a marker word, and it is drawn nowhere.
    #[test]
    fn no_files_text_is_in_any_disk_table() {
        const MARKER: &str = "MARKER-st5-file-text";
        let (wick, folder) = wick_with_files("state-disk-text");
        let state = folder.join("state");
        let _ = wick.journal.note("-", "wickd started");
        for (path, text) in [
            (state.join("journal.key"), MARKER.to_string()),
            (state.join("pending-apply.json"), format!("{{\"plan\":\"{MARKER}\"}}")),
            (state.join("schedule-approvals.json"), format!("[\"{MARKER}\"]")),
            (state.join("tls/key.pem"), MARKER.to_string()),
            (state.join("tls/certificate.pem"), MARKER.to_string()),
            (folder.join("settings/wickd.json"), format!("{{\"admin_password_hash\":\"{MARKER}\"}}")),
            (folder.join("settings/uplink.json"), format!("{{\"settings\":{{\"password\":\"{MARKER}\"}}}}")),
        ] {
            let _ = std::fs::create_dir_all(path.parent().unwrap_or(&folder));
            assert!(std::fs::write(&path, text).is_ok(), "{}", path.display());
        }
        let tables = disk::disk(&wick, &|_| 200);
        let _ = std::fs::remove_dir_all(&folder);
        let drawn = everything_drawn(&tables);
        assert!(!drawn.contains(MARKER), "a file's text was drawn");
        let found = |id: &str| tables.iter().find(|(c, _)| c.table.id == id).map(|(c, rows)| (c.rows, c.bytes, rows.len()));
        assert_eq!(found("journal-key"), Some((Some(1), MARKER.len(), 1)), "the key is counted, never read");
        assert!(found("undo-record").is_some_and(|(rows, bytes, _)| rows == Some(1) && bytes > MARKER.len()));
        assert!(found("tls").is_some_and(|(rows, _, _)| rows == Some(2)));
        assert!(found("journal").is_some_and(|(rows, bytes, read)| rows.is_none() && read == 1 && bytes > 0));
        assert!(drawn.contains("kept secret"), "the owner is told a secret column exists");
    }

    /// ST-5: every file a way declares it may write is a row of
    /// `written-files`, and the list reads no line of any file.
    #[test]
    fn every_file_a_way_declares_is_a_row_and_the_list_reads_no_line() {
        let (wick, folder) = wick_with_files("state-disk-written");
        let _ = wick.journal.note("-", "MARKER-st5-a-journal-line");
        let declared: BTreeSet<String> = wick_router::registry::built()
            .iter()
            .flat_map(|c| c.ways())
            .flat_map(|w| w.about.changes.iter().filter(|c| matches!(c.allow, wick_core::Allow::File { .. })).map(|c| c.allow.shown()))
            .collect();
        let tables = disk::disk(&wick, &|_| usize::MAX);
        let listed = disk::disk(&wick, &|_| 0);
        let _ = std::fs::remove_dir_all(&folder);
        let written = tables
            .iter()
            .find(|(c, _)| c.table.id == "written-files")
            .map(|(_, rows)| everything_drawn(&[(Counted::new(&disk::WRITTEN_FILES, 0, 0), rows.clone())]));
        let written = written.unwrap_or_default();
        assert!(declared.len() > 20, "the ways declare files: {}", declared.len());
        for path in &declared {
            assert!(written.contains(path.as_str()), "{path} is declared and not a row");
        }
        assert!(listed.iter().all(|(_, rows)| rows.is_empty()), "the list copies no row");
        assert!(!everything_drawn(&listed).contains("MARKER-st5"), "the list reads no journal line");
        for (counted, _) in &tables {
            assert_eq!(counted.table.held, wick_core::state::Held::Disk, "{}", counted.table.id);
            let missing = counted.table.functions_not_in(&source(counted.table.source));
            assert!(missing.is_empty(), "{} names {missing:?}, not in {}", counted.table.id, counted.table.source);
        }
    }
}
