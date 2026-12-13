//! The state view's second group: what wick keeps on disk (ST-5).
//!
//! In plain words: wick keeps a few files of its own (the journal and its
//! key, the undo record, wickd.json, the certificate and its key, the
//! standing approvals, each job's settings) and writes files for the
//! programs it drives. Each file of wickd's own is declared as a table by
//! the module that writes it, which counts it itself: whether it is there
//! and how large, never what it holds. This file is the one list of them
//! ([`disk`]), and declares the two tables no single module owns: the
//! jobs' settings files and the files the ways declare they write.
//!
//! What it costs: sizes from the file system's own records (`stat`), no
//! file's text, and nothing asked of the machine. Only the journal's
//! table reads lines, and only when its own page asks for rows: the tail
//! the System page reads.
//!
//! Expert terms: persistent state inventory, file metadata.

use std::path::{Path, PathBuf};

use wick_core::state::{At, Cap, Column, Counted, Held, Row, Shown, Table, Touch};
use wick_core::{Allow, Stage};
use wick_router::applier::{self, Pending};
use wick_router::journal;
use wick_router::machine::ANSWER_LIMIT;

use crate::wick::Wick;
use crate::{config, schedule, tls};

/// Every table wick keeps on disk, in the order the view draws them, each
/// counted by its owner, with at most `rows_of(id)` rows copied out of the
/// table `id` (0 for the list, which reads no line of any file).
pub fn disk(wick: &Wick, rows_of: &dyn Fn(&str) -> usize) -> Vec<(Counted, Vec<Row>)> {
    let state = state_folder(wick);
    let rows = |table: &Table| rows_of(table.id);
    let mut tables = wick.journal.state(rows(&journal::LINES).max(rows(&journal::KEY)));
    let answer_limit = usize::try_from(wick.parameter(&ANSWER_LIMIT).saturating_mul(1024)).unwrap_or(usize::MAX);
    let pending = state.as_ref().map_or_else(Pending::nowhere, |s| Pending::in_file(s.join("pending-apply.json"), answer_limit));
    tables.push(pending.state(rows(&applier::UNDO_RECORD)));
    tables.push(config::settings_state(
        &wick.settings,
        &wick.tuning,
        [wick.guard.has_password(), !wick.guard.tokens().is_empty()],
        rows(&config::SERVER_SETTINGS),
    ));
    tables.push(tls::state(state.as_deref(), rows(&tls::TLS_FILES)));
    let approvals = state.as_ref().map(|s| s.join("schedule-approvals.json"));
    tables.push(schedule::approvals_state(wick.life().standing(), approvals.as_deref(), rows(&schedule::APPROVALS_FILE)));
    tables.push(settings_files(wick, rows(&SETTINGS_FILES)));
    tables.push(written_files(wick, rows(&WRITTEN_FILES)));
    tables
}

/// The state folder: where the journal is kept. None while the journal is
/// in memory (tests, `--machine simulated` with no state folder).
fn state_folder(wick: &Wick) -> Option<PathBuf> {
    wick.journal.files().last().and_then(|f| f.parent()).map(Path::to_path_buf)
}

/// Each job's settings file in the settings folder.
pub static SETTINGS_FILES: Table = Table {
    id: "settings-files",
    plain: "Each job's settings",
    expert: "<job>.json in the settings folder (owner-only)",
    row: "one job's settings file: which way does the job, the job's settings and the way's own",
    columns: &[
        Column { key: "job", plain: "Job", expert: "concept", shown: Shown::Open },
        Column { key: "file", plain: "File", expert: "path", shown: Shown::Open },
        Column { key: "bytes", plain: "Size", expert: "bytes", shown: Shown::Open },
    ],
    held: Held::Disk,
    cap: Cap::Constant("LONGEST_SETTINGS (bytes a file)", 256 * 1024),
    steps: &[
        Touch { at: At::Start, writes: false, function: "Lifecycle::start" },
        Touch { at: At::Stage(Stage::Look), writes: true, function: "Lifecycle::adopt_now" },
        Touch { at: At::Stage(Stage::Keep), writes: true, function: "Lifecycle::save" },
    ],
    source: crate::lifecycle::SOURCE,
};

/// The settings files as a table: one row a job, with the file's size.
fn settings_files(wick: &Wick, rows: usize) -> (Counted, Vec<Row>) {
    let files: Vec<(&str, PathBuf, Option<u64>)> = wick
        .pages
        .iter()
        .map(|about| {
            let path = wick.settings.join(format!("{}.json", about.id));
            let size = std::fs::metadata(&path).ok().map(|m| m.len());
            (about.id, path, size)
        })
        .collect();
    let bytes = files.iter().filter_map(|(_, _, size)| *size).sum::<u64>();
    let counted = Counted::new(&SETTINGS_FILES, files.iter().filter(|f| f.2.is_some()).count(), to_size(bytes));
    let row = |(job, path, size): (&str, PathBuf, Option<u64>)| {
        let size = size.map_or_else(|| "not written yet".to_string(), |s| s.to_string());
        Row::new().cell("job", job).cell("file", path.display().to_string()).cell("bytes", size)
    };
    (counted, files.into_iter().take(rows).map(row).collect())
}

/// Every file a way declares it may write, for the programs wick drives.
pub static WRITTEN_FILES: Table = Table {
    id: "written-files",
    plain: "Files written for the programs wick drives",
    expert: "each way's declared changes: Allow::File (A23, A33)",
    row: "one file a way may write when its plan is applied: the path, the job and way, and that change's impact",
    columns: &[
        Column { key: "path", plain: "File", expert: "path (a * is one name)", shown: Shown::Open },
        Column { key: "job", plain: "Job", expert: "concept", shown: Shown::Open },
        Column { key: "way", plain: "Way", expert: "way id", shown: Shown::Open },
        Column { key: "active", plain: "Active way", expert: "Concept::way", shown: Shown::Open },
        Column { key: "impact", plain: "Impact", expert: "Change::impact", shown: Shown::Open },
        Column { key: "does", plain: "What it does to people", expert: "Change::does", shown: Shown::Open },
    ],
    held: Held::Disk,
    cap: Cap::Machine,
    steps: &[Touch { at: At::Stage(Stage::Apply), writes: true, function: "apply" }],
    source: wick_router::applier::SOURCE,
};

/// The files the ways declare as a table: one row a way and file, counted
/// from the declarations alone (no file is read or looked at).
fn written_files(wick: &Wick, rows: usize) -> (Counted, Vec<Row>) {
    let life = wick.life();
    let mut found = Vec::new();
    for concept in life.concepts() {
        let active = concept.way().map(|w| w.id);
        for way in concept.ways() {
            for change in way.about.changes {
                if let Allow::File { path } = change.allow {
                    let is_active = if active == Some(way.about.id) { "yes" } else { "no" };
                    found.push((path, way.about.job, way.about.id, is_active, change.impact, change.does));
                }
            }
        }
    }
    drop(life);
    let counted = Counted::new(&WRITTEN_FILES, found.len(), 0);
    let row = |(path, job, way, active, impact, does): (&str, &str, &str, &str, wick_core::Impact, &str)| {
        Row::new()
            .cell("path", path)
            .cell("job", job)
            .cell("way", way)
            .cell("active", active)
            .cell("impact", format!("{impact:?}"))
            .cell("does", does)
    };
    (counted, found.into_iter().take(rows).map(row).collect())
}

fn to_size(bytes: u64) -> usize {
    usize::try_from(bytes).unwrap_or(usize::MAX)
}
