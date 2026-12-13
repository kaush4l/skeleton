//! Every concept is explained: the docs name every job, way and option the
//! code has, and say what each one is.
//!
//! In plain words: the owner asked for a manual that "explains every
//! concept present". A list typed by hand goes stale the day someone adds a
//! setting. So the list of jobs, ways, options and parameters in
//! `docs/engineering/concepts.md` is made from the code (the registry and
//! every `Parameter` declared in the three crates), and these tests fail
//! when the docs and the code part ways:
//!
//! - `the_concepts_index_matches_the_code`: the two made parts of
//!   `concepts.md` (between their markers) are exactly what this file makes
//!   from the code. When it fails it prints what to paste in; or run
//!   `WICK_WRITE_DOCS=1 cargo test -p wick-router --test every_concept_is_explained`
//!   and review the diff.
//! - `every_job_way_and_option_is_explained`: every built job has its
//!   manual chapter (`docs/manual/<job id>.md`); every way of it has a
//!   heading there; every option (the job's fields and parameters, and every
//!   way's own, not only the way in use) has its `### <label>` heading with
//!   at least a sentence of what it does; the heading states the option's
//!   default (when it has one: not a secret, a list or an empty text); and
//!   under a number's heading the chapter gives its unit and range.
//! - `every_chapter_says_what_its_job_measures`: every chapter has a
//!   `## What this job measures` section (the job's metrics, or a plain
//!   sentence that it measures nothing yet).
//! - `every_concept_is_taught_in_the_book`: every built job is taught in
//!   exactly one section of the book (`docs/learn/book/`, served at
//!   `/learn`): the section opens with `::: concept <job id>` (the server
//!   draws the job's live numbers there, with a link to its panel), and
//!   holds a `::: try` step and a `::: quiz` of 2 or 3 questions. The
//!   book's glossary lists networking terms before the router's own words.
//! - `every_function_the_engineering_manual_names_is_in_the_code`: each
//!   `Type::function` or `module::function` written in `docs/engineering/`
//!   is a real `fn` (or field) of that type or module, so the end-to-end walk through
//!   the code cannot drift from the code.
//!
//! An id, a key or a label counts as explained when its row in the made
//! index (with the code's own plain help) and its heading in the job's
//! chapter both exist; `GLOSSARY.md` holds the words shared by every job.
//!
//! Expert terms: documentation drift; a golden-file test (the made parts);
//! a doc-coverage gate.

use std::path::Path;

use serde_json::Value;
use wick_core::{Field, FieldKind, Level};
use wick_router::concept::Concept;
use wick_router::registry;

/// The repository's root, from this package's folder.
const ROOT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/..");

/// The concept index.
const INDEX: &str = "docs/engineering/concepts.md";

/// The markers around the jobs part of the index.
const JOBS_START: &str = "<!-- jobs: made by jobs_part() in jobs/tests/every_concept_is_explained.rs; a test checks this part -->\n";
const JOBS_END: &str = "<!-- end of the jobs -->";

/// The markers around the coverage line of the index: how many jobs, ways,
/// options and parameters the code has (DOC-6), so no count in its header
/// is typed by hand.
const COVERAGE_START: &str =
    "<!-- coverage: made by coverage_part() in jobs/tests/every_concept_is_explained.rs; a test checks this part -->\n";
const COVERAGE_END: &str = "<!-- end of the coverage -->";

/// The markers around the shared parameters part of the index.
const SHARED_START: &str =
    "<!-- shared parameters: made by shared_part() in jobs/tests/every_concept_is_explained.rs; a test checks this part -->\n";
const SHARED_END: &str = "<!-- end of the shared parameters -->";

/// The heading every chapter gives its metrics.
const MEASURES: &str = "## What this job measures";

/// The markers around a chapter's table of the numbers its job reports
/// (DOC-21): made by `numbers_part()`, so a chapter cannot say its job
/// measures nothing while the page shows numbers.
const NUMBERS_START: &str =
    "<!-- numbers: made by numbers_part() in jobs/tests/every_concept_is_explained.rs; a test checks this part -->\n";
const NUMBERS_END: &str = "<!-- end of the numbers -->";

/// Chapters another lane changes this wave whose "What this job measures"
/// part does not yet name every number (door forwarding, address sharing,
/// access rules say "Nothing yet"); the three others already do and are
/// checked the same way once they leave this list. Listed in `docs/judging/b1-docs.md` under "Needs from others";
/// this list can only shrink.
const NUMBERS_BY_OTHERS_NOW: &[&str] = &[];

/// How many choices of a choice field the index names before it says how
/// many there are in all.
const CHOICES_NAMED: usize = 6;

/// How much of a default value the index shows.
const DEFAULT_SHOWN: usize = 48;

/// Chapters another member of this round changes now (their jobs are
/// theirs: the wireless scan, the ad block, the security rules, name
/// lookup). Their gaps are listed in `docs/judging/swarm-engineer.md`
/// under "Needs from others"; this list can only shrink.
const CHANGED_BY_OTHERS_NOW: &[&str] = &[];

/// Chapters whose "first start: ..." sentences another lane writes this
/// wave (DOC-5): their gaps are listed under "Needs from others" in
/// `docs/judging/b1-docs.md`. This list can only shrink.
const FIRST_START_BY_OTHERS_NOW: &[&str] = &[];

fn read(path: &str) -> String {
    std::fs::read_to_string(Path::new(ROOT).join(path)).unwrap_or_default()
}

/// One option as the index lists it: the field, and where it comes from.
struct Option_ {
    field: Field,
    from: Vec<&'static str>,
}

/// A fresh copy of one job, with the way `way` doing it: the settings file
/// of a fresh copy, with that way named, loaded back in.
fn with_way(job: &str, way: &str) -> Option<Concept> {
    let mut concept = registry::built().into_iter().find(|c| c.about().id == job)?;
    let mut file: Value = serde_json::from_str(&concept.settings()).ok()?;
    let object = file.as_object_mut()?;
    object.insert("way".into(), Value::String(way.to_string()));
    object.remove("way_settings");
    concept.load(&file.to_string()).ok()?;
    Some(concept)
}

/// Every option of a job: its own fields first (parameters included), then
/// each way's own, each listed once with every way that has it.
fn options(concept: &Concept) -> Vec<Option_> {
    let about = concept.about();
    let mut found: Vec<Option_> = job_fields(about.id).into_iter().map(|field| Option_ { field, from: vec!["job"] }).collect();
    let job_keys: Vec<String> = found.iter().map(|o| o.field.key.clone()).collect();
    for way in concept.ways() {
        let Some(c) = with_way(about.id, way.about.id) else { continue };
        for field in c.fields() {
            if job_keys.contains(&field.key) {
                continue;
            }
            let from = if field.key == "way" { "every way (handover)" } else { way.about.id };
            match found.iter_mut().find(|o| o.field.key == field.key) {
                Some(known) if !known.from.contains(&from) => known.from.push(from),
                Some(_) => {}
                None => found.push(Option_ { field, from: vec![from] }),
            }
        }
    }
    found
}

/// The job's own fields (its parameters included), without any way's: a
/// fresh copy on a machine where nothing is installed has no way that can
/// run, so its form is the job's alone. (A way that needs nothing could
/// still run; then the fields every way's form shares are the job's.)
fn job_fields(job: &str) -> Vec<Field> {
    let Some(mut bare) = registry::built().into_iter().find(|c| c.about().id == job) else { return Vec::new() };
    bare.probe(&|_| false);
    if bare.way().is_none() {
        return bare.fields();
    }
    let mut common: Option<Vec<Field>> = None;
    for way in bare.ways() {
        let Some(c) = with_way(job, way.about.id) else { continue };
        let fields: Vec<Field> = c.fields().into_iter().filter(|f| f.key != "way").collect();
        common = Some(match common {
            None => fields,
            Some(known) => known.into_iter().filter(|k| fields.iter().any(|f| f.key == k.key)).collect(),
        });
    }
    common.unwrap_or_default()
}

/// A table cell: one line, no pipe that would split the cell.
fn cell(text: &str) -> String {
    text.replace('\n', " / ").replace('|', "\\|")
}

/// The kind of a field, as the index says it.
fn kind(field: &Field) -> String {
    match &field.kind {
        FieldKind::Text { max_len } => format!("text, up to {max_len} bytes"),
        FieldKind::Secret { max_len } => format!("secret, up to {max_len} bytes, never shown"),
        FieldKind::Number { min, max, unit } => format!("number, {}", wick_core::field::range_words(*min, *max, unit)),
        FieldKind::Choice { options } => {
            let named: Vec<String> = options.iter().take(CHOICES_NAMED).map(|o| format!("`{}`", o.value)).collect();
            if options.len() > CHOICES_NAMED {
                format!("choice: {}, ... ({} in all)", named.join(", "), options.len())
            } else {
                format!("choice: {}", named.join(", "))
            }
        }
        FieldKind::Toggle => "on or off".to_string(),
        FieldKind::Lines { max_lines, .. } => format!("list, up to {max_lines} lines"),
    }
}

/// The default of a field: the value in a fresh settings file, the same on
/// every machine (the meaning `docs/manual/00-how-to-read.md` gives the word).
fn default_value(field: &Field) -> String {
    field.default.clone().unwrap_or_else(|| field.value.clone())
}

/// A value as the index shows it: cut short, in code quotes.
fn shown(field: &Field, value: &str) -> String {
    if field.is_secret() {
        return "(none)".to_string();
    }
    if value.is_empty() {
        return "(empty)".to_string();
    }
    let cut: String = value.chars().take(DEFAULT_SHOWN).collect();
    let more = if value.chars().count() > DEFAULT_SHOWN { " ..." } else { "" };
    format!("`{}`{more}", cut.replace('`', "'"))
}

/// The default of a field, as the index shows it.
fn default_of(field: &Field) -> String {
    shown(field, &default_value(field))
}

/// What the first start gives each option of a job on the recorded board:
/// the job's ways probed, the way that runs adopted with the settings it
/// runs with (as wickd does with no settings file), then its form read.
/// Only the way in use has values; the other ways' own options are absent.
fn first_start(job: &str) -> Vec<Field> {
    use wick_router::machine::Machine;
    let board = wick_router::simulated::Simulated::new();
    let Some(mut concept) = registry::built().into_iter().find(|c| c.about().id == job) else { return Vec::new() };
    concept.probe(&|thing| board.has(thing));
    concept.adopt(&mut |way, look| board.look(way, look));
    concept.fields()
}

/// The first start's value of one option, as the index shows it: "as
/// default" when it is the same, so a difference stands out.
fn first_start_of(field: &Field, adopted: &[Field]) -> String {
    match adopted.iter().find(|f| f.key == field.key) {
        None => "(way not in use)".to_string(),
        Some(_) if field.is_secret() => "(none)".to_string(),
        Some(f) if f.value == default_value(field) => "as default".to_string(),
        Some(f) => shown(field, &f.value),
    }
}

/// What wickd does for a job beyond the lifecycle, in a few words.
fn from_wickd(concept: &Concept) -> String {
    let wickd = concept.about().wickd;
    let restart = match wickd.at_restart {
        wick_core::AtRestart::Kept => "kept by the machine across a restart".to_string(),
        wick_core::AtRestart::Guard { table_file, .. } => format!("the router's guard: `{table_file}` loaded over the first guard at boot"),
        wick_core::AtRestart::FirewallTable { table_file } => format!("firewall table `{table_file}` loaded again at boot"),
        wick_core::AtRestart::PlannedAgain { why, watched } => {
            format!("planned again after the network is up ({why}){}", if watched { "; watched once a minute" } else { "" })
        }
    };
    let mut said = vec![format!("at restart: {restart}")];
    if let Some(card) = wickd.card {
        said.push(format!("card from wickd: {card:?}"));
    }
    if wickd.after_keep != wick_core::AfterKeep::SaveSettings {
        said.push(format!("after Keep: {:?}", wickd.after_keep));
    }
    if let Some(needs) = wickd.needs_guard {
        said.push(format!("needs the guard for: {needs}"));
    }
    said.join("; ")
}

/// The jobs part of the index: every built job, its ways and its options,
/// made from the registry.
fn jobs_part() -> String {
    let mut out = String::new();
    for concept in registry::built() {
        let about = concept.about();
        out.push_str(&format!("### {} (`{}`)\n\n", about.title, about.id));
        out.push_str(&format!("- **Expert term:** {}\n", cell(about.expert)));
        out.push_str(&format!("- **Issue it solves:** {}\n", cell(about.summary)));
        out.push_str(&format!("- **Code:** `{}`; **chapter:** [{id}.md](../manual/{id}.md)\n", from_router(about.source), id = about.id));
        out.push_str(&format!("- **From wickd:** {}\n", from_wickd(&concept)));
        let keys: Vec<String> = numbers_on_board(about.id).iter().map(|m| format!("`{}`", m.id)).collect();
        out.push_str(&format!("- **Numbers it reports:** {}\n\n", if keys.is_empty() { "none".to_string() } else { keys.join(", ") }));
        out.push_str("| Way | Id | Trade-off | Hands over | File |\n|---|---|---|---|---|\n");
        for way in concept.ways() {
            out.push_str(&format!(
                "| {} | `{}` | {} | {} | `{}` |\n",
                cell(way.about.title),
                way.about.id,
                cell(way.about.trade_off),
                if way.hands_over { "yes" } else { "no" },
                from_router(way.about.source)
            ));
        }
        let options = options(&concept);
        if options.is_empty() {
            out.push_str("\nNo options: this job has nothing to set.\n\n");
            continue;
        }
        let adopted = first_start(about.id);
        out.push_str("\n| Key | Label | Kind | Default | First start (recorded board) | Level | From | What it does |\n|---|---|---|---|---|---|---|---|\n");
        for o in options {
            let level = if o.field.level == Level::Advanced { "advanced" } else { "basic" };
            out.push_str(&format!(
                "| `{}` | {} | {} | {} | {} | {level} | {} | {} |\n",
                o.field.key,
                cell(&o.field.label),
                cell(&kind(&o.field)),
                default_of(&o.field),
                first_start_of(&o.field, &adopted),
                o.from.join(", "),
                cell(&o.field.help)
            ));
        }
        out.push('\n');
    }
    out
}

/// A job as its page first shows it on the recorded board: its ways
/// probed, the running way adopted, one look; then the numbers it reports.
fn numbers_on_board(job: &str) -> Vec<wick_core::Metric> {
    use wick_router::machine::Machine;
    let board = wick_router::simulated::Simulated::new();
    let Some(mut concept) = registry::built().into_iter().find(|c| c.about().id == job) else { return Vec::new() };
    concept.probe(&|thing| board.has(thing));
    concept.adopt(&mut |way, look| board.look(way, look));
    concept.look(&mut |way, look| board.look(way, look));
    concept.metrics()
}

/// A reading's unit in words, from its own name (`bits_per_second`), or
/// why it could not be read on the recorded board.
fn unit_of(reading: &wick_core::Reading) -> String {
    if let wick_core::Reading::Unknown(why) = reading {
        return format!("not known on the recorded board: {}", cell(why));
    }
    let tagged = serde_json::to_value(reading).unwrap_or(Value::Null);
    match tagged["unit"].as_str().unwrap_or("?") {
        "per_mille" => "a share, in tenths of a percent".to_string(),
        "state" => "a state, in words".to_string(),
        "dbm" => "dBm".to_string(),
        "megahertz" => "MHz".to_string(),
        "milli_celsius" => "degrees Celsius (in thousandths)".to_string(),
        other => other.replace('_', " "),
    }
}

/// The table of numbers a job reports, for its chapter.
fn numbers_part(job: &str) -> String {
    let numbers = numbers_on_board(job);
    if numbers.is_empty() {
        return "This job reports no number.\n".to_string();
    }
    let mut out = String::from("| Key | Plain name | Expert term | Unit |\n|---|---|---|---|\n");
    for m in numbers {
        out.push_str(&format!("| `{}` | {} | {} | {} |\n", m.id, cell(&m.plain), cell(&m.term), unit_of(&m.reading)));
    }
    out
}

/// The coverage line of the index: every count made from the code.
fn coverage_part() -> String {
    let concepts = registry::built();
    let ways: usize = concepts.iter().map(|c| c.ways().len()).sum();
    let mut options_count = 0;
    let mut numbers = 0;
    let mut one_way = 0;
    for concept in &concepts {
        for o in options(concept) {
            options_count += 1;
            if matches!(o.field.kind, FieldKind::Number { .. }) {
                numbers += 1;
            }
            if o.from != ["job"] {
                one_way += 1;
            }
        }
    }
    format!(
        "**Coverage, made from the code:** {} jobs, {ways} ways, {options_count} options on the job pages ({numbers} of them\nnumbers; {one_way} belong to a way, not to the job), {} shared parameters. Every one has a row\nhere with the code's own explanation; every job has its chapter, every way a heading, every\noption a heading with its default and, for a number, its unit and range.\n",
        concepts.len(),
        shared_parameters().len()
    )
}

/// One `Parameter { ... }` declared in the code, read from its text.
#[derive(Debug, Clone)]
struct Declared {
    key: String,
    label: String,
    help: String,
    unit: String,
    default: String,
    min: String,
    max: String,
    file: String,
}

/// The text of a quoted value after `name: "` in `block`, with `\"` read
/// as a quote.
fn quoted(block: &str, name: &str) -> String {
    let Some((_, rest)) = block.split_once(&format!("{name}:")) else { return String::new() };
    let Some(rest) = rest.trim_start().strip_prefix('"') else { return String::new() };
    let mut out = String::new();
    let mut chars = rest.chars();
    while let Some(c) = chars.next() {
        match c {
            '\\' => {
                if let Some(next) = chars.next() {
                    out.push(next);
                }
            }
            '"' => break,
            _ => out.push(c),
        }
    }
    out
}

/// The whole number after `name: ` in `block`, without its `_`.
fn number(block: &str, name: &str) -> String {
    let Some((_, rest)) = block.split_once(&format!("{name}:")) else { return String::new() };
    rest.trim_start().chars().take_while(|c| c.is_ascii_digit() || *c == '-' || *c == '_').filter(|c| *c != '_').collect()
}

/// Every Rust file under `folder`, with its path from the root.
fn rust_files(folder: &Path, found: &mut Vec<(String, String)>) {
    let Ok(entries) = std::fs::read_dir(folder) else { return };
    let mut paths: Vec<_> = entries.flatten().map(|e| e.path()).collect();
    paths.sort();
    for path in paths {
        if path.is_dir() {
            rust_files(&path, found);
        } else if path.extension().is_some_and(|e| e == "rs") {
            let root = Path::new(ROOT);
            let name = path.strip_prefix(root).unwrap_or(&path).to_string_lossy().into_owned();
            let name = name.trim_start_matches("./").to_string();
            found.push((name, std::fs::read_to_string(&path).unwrap_or_default()));
        }
    }
}

/// Every Rust file of the three crates.
fn every_source_file() -> Vec<(String, String)> {
    let mut found = Vec::new();
    for part in ["core/src", "jobs/src", "server/src"] {
        rust_files(&Path::new(ROOT).join(part), &mut found);
    }
    found
}

/// Every parameter declared in the code outside the jobs (those are in the
/// jobs part) and outside tests.
fn shared_parameters() -> Vec<Declared> {
    let mut found = Vec::new();
    for (path, text) in every_source_file() {
        if path.contains("/jobs/") || path.ends_with("tests.rs") {
            continue;
        }
        let code = text.split("#[cfg(test)]").next().unwrap_or_default();
        for block in code.split("Parameter {").skip(1) {
            let block = block.split("\n}").next().unwrap_or_default();
            let key = quoted(block, "key");
            if key.is_empty() {
                continue;
            }
            found.push(Declared {
                key,
                label: quoted(block, "label"),
                help: quoted(block, "help"),
                unit: quoted(block, "unit"),
                default: number(block, "default"),
                min: number(block, "min"),
                max: number(block, "max"),
                file: tidy_path(&path),
            });
        }
    }
    found
}

/// A path from the repository's root, whatever folder the worktree has.
fn tidy_path(path: &str) -> String {
    for part in ["core/src", "jobs/src", "server/src"] {
        if let Some((_, rest)) = path.split_once(part) {
            return format!("{part}{rest}");
        }
    }
    path.to_string()
}

/// The shared parameters part of the index.
fn shared_part() -> String {
    let mut out = String::from("| Key | Plain name | Unit | Default | Range | What it changes | File |\n|---|---|---|---|---|---|---|\n");
    for p in shared_parameters() {
        out.push_str(&format!(
            "| `{}` | {} | {} | {} | {} to {} | {} | `{}` |\n",
            p.key,
            cell(&p.label),
            cell(&p.unit),
            p.default,
            p.min,
            p.max,
            cell(&p.help),
            p.file
        ));
    }
    out
}

/// The part of `doc` between two markers.
fn between<'a>(doc: &'a str, start: &str, end: &str) -> Option<&'a str> {
    doc.split_once(start).and_then(|(_, rest)| rest.split_once(end)).map(|(part, _)| part)
}

#[test]
fn the_concepts_index_matches_the_code() {
    let mut doc = read(INDEX);
    let parts =
        [(COVERAGE_START, COVERAGE_END, coverage_part()), (JOBS_START, JOBS_END, jobs_part()), (SHARED_START, SHARED_END, shared_part())];
    if std::env::var_os("WICK_WRITE_DOCS").is_some() {
        for (start, end, made) in &parts {
            if let Some((head, rest)) = doc.split_once(start) {
                let tail = rest.split_once(end).map_or("", |(_, tail)| tail);
                doc = format!("{head}{start}{made}{end}{tail}");
            }
        }
        let path = Path::new(ROOT).join(INDEX);
        assert!(std::fs::write(&path, &doc).is_ok(), "could not write {}", path.display());
        for concept in registry::built() {
            let id = concept.about().id;
            let chapter = format!("docs/manual/{id}.md");
            let text = read(&chapter);
            if let Some((head, rest)) = text.split_once(NUMBERS_START) {
                let tail = rest.split_once(NUMBERS_END).map_or("", |(_, tail)| tail);
                let made = format!("{head}{NUMBERS_START}{}{NUMBERS_END}{tail}", numbers_part(id));
                let path = Path::new(ROOT).join(&chapter);
                assert!(std::fs::write(&path, made).is_ok(), "could not write {}", path.display());
            }
        }
        return;
    }
    for (start, end, made) in &parts {
        assert_eq!(between(&doc, start, end), Some(made.as_str()), "{INDEX} must hold, between {start:?} and {end:?}, exactly:\n\n{made}");
    }
}

/// The text under a `### <heading>` line of a chapter, up to the next
/// heading; `None` when the chapter has no such heading.
fn section<'a>(chapter: &'a str, heading: &str) -> Option<&'a str> {
    let marker = format!("\n### {heading}\n");
    let (_, rest) = chapter.split_once(&marker)?;
    let end = rest.find("\n#").unwrap_or(rest.len());
    rest.get(..end)
}

/// Does `text` hold `number` as a whole number (not part of a longer one)?
/// Thousands separators (`65,536`) count.
fn holds_number(text: &str, number: &str) -> bool {
    let plain: String = text.replace(',', "").replace('\u{2212}', "-");
    plain.match_indices(number).any(|(at, _)| {
        let before = plain.get(..at).and_then(|b| b.chars().last());
        let after = plain.get(at + number.len()..).and_then(|a| a.chars().next());
        !before.is_some_and(|c| c.is_ascii_digit() || (c == '-' && !number.starts_with('-'))) && !after.is_some_and(|c| c.is_ascii_digit())
    })
}

/// The fewest characters a setting's part of the chapter has: one plain
/// sentence of what it does.
const EFFECT_LEAST: usize = 40;

/// The words that say an option's default, any one of which the chapter
/// must use under its heading together with the word "default": a number's
/// value, a toggle's on or off, a choice's value or its label, a text's
/// value when it is not empty. `None` for an option whose default is empty
/// or secret (nothing to state).
fn stated_default(field: &Field) -> Option<Vec<String>> {
    let value = field.default.clone().unwrap_or_else(|| field.value.clone());
    match &field.kind {
        FieldKind::Secret { .. } | FieldKind::Lines { .. } => None,
        _ if value.is_empty() => None,
        FieldKind::Choice { options } => {
            let mut words = vec![value.clone()];
            words.extend(options.iter().filter(|o| o.value == value).map(|o| o.label.clone()));
            Some(words)
        }
        _ => Some(vec![value]),
    }
}

/// Does `text` hold one of `words` (a number as a whole number; other
/// words as written, ignoring case)?
fn mentions(text: &str, words: &[String]) -> bool {
    let lower = text.to_lowercase();
    words.iter().any(|w| if w.parse::<i64>().is_ok() { holds_number(text, w) } else { lower.contains(&w.to_lowercase()) })
}

/// What one chapter lacks: ways without a heading, options without one, and
/// numbers whose heading does not give their unit, range or default.
fn gaps_of(concept: &Concept) -> Vec<String> {
    let about = concept.about();
    let chapter = read(&format!("docs/manual/{}.md", about.id));
    if chapter.is_empty() {
        return vec![format!("{}: no chapter docs/manual/{}.md", about.id, about.id)];
    }
    let mut gaps = Vec::new();
    let adopted = first_start(about.id);
    let headings: Vec<&str> = chapter.lines().filter(|l| l.starts_with('#')).collect();
    for way in concept.ways() {
        let named = headings.iter().any(|h| h.contains(way.about.title) || h.contains(&format!("`{}`", way.about.id)));
        if !named {
            gaps.push(format!("{}: the way \"{}\" ({}) has no heading", about.id, way.about.title, way.about.id));
        }
    }
    for o in options(concept) {
        let label = &o.field.label;
        let Some(text) = section(&chapter, label) else {
            gaps.push(format!(
                "{}: the option {} (\"{label}\", from {}) has no \"### {label}\" heading",
                about.id,
                o.field.key,
                o.from.join(", ")
            ));
            continue;
        };
        if let Some(default) = stated_default(&o.field) {
            if !text.to_lowercase().contains("default") || !mentions(text, &default) {
                gaps.push(format!("{}: \"### {label}\" does not say its default ({})", about.id, default.join(" or ")));
            }
        }
        // A first start that sets another value than the default is said
        // beside the default, so a reader of the chapter is not surprised by
        // the page (DOC-5).
        let first = adopted.iter().find(|f| f.key == o.field.key);
        if let (Some(_), Some(first)) = (stated_default(&o.field), first) {
            let differs = first.value != default_value(&o.field) && !first.value.is_empty();
            if differs && !FIRST_START_BY_OTHERS_NOW.contains(&about.id) && !text.to_lowercase().contains("first start") {
                gaps.push(format!(
                    "{}: \"### {label}\" does not say that the first start sets it to {} (its default is {})",
                    about.id,
                    first.value,
                    default_value(&o.field)
                ));
            }
        }
        if text.trim().len() < EFFECT_LEAST {
            gaps.push(format!("{}: \"### {label}\" does not say what it does", about.id));
        }
        if let FieldKind::Number { min, max, unit } = &o.field.kind {
            let mut lacks = Vec::new();
            if !text.to_lowercase().contains(&unit.to_lowercase()) {
                lacks.push(format!("unit ({unit})"));
            }
            if !holds_number(text, &min.to_string()) || !holds_number(text, &max.to_string()) {
                lacks.push(format!("range ({min} to {max})"));
            }
            if !lacks.is_empty() {
                gaps.push(format!("{}: \"### {label}\" does not give its {}", about.id, lacks.join(", ")));
            }
        }
    }
    gaps
}

/// The book's chapters (`docs/learn/book/NN-*.md`), each as (file, text).
fn book_chapters() -> Vec<(String, String)> {
    let folder = Path::new(ROOT).join("docs/learn/book");
    let mut found: Vec<(String, String)> = std::fs::read_dir(folder)
        .map(|entries| entries.filter_map(Result::ok).map(|e| e.file_name().to_string_lossy().into_owned()).collect())
        .unwrap_or_else(|_| Vec::new())
        .into_iter()
        .filter(|name: &String| name.ends_with(".md") && name.starts_with(|c: char| c.is_ascii_digit()))
        .map(|name| {
            let text = read(&format!("docs/learn/book/{name}"));
            (name, text)
        })
        .collect();
    found.sort();
    found
}

/// The section (from its `## ` heading to the next) whose first line is
/// `::: concept <id>`, in every chapter that has one.
fn book_sections<'a>(chapters: &'a [(String, String)], id: &str) -> Vec<(&'a str, &'a str)> {
    let marker = format!("::: concept {id}");
    chapters
        .iter()
        .flat_map(|(file, text)| text.split("\n## ").map(move |section| (file.as_str(), section)))
        .filter(|(_, section)| section.lines().skip(1).find(|l| !l.trim().is_empty()).map(str::trim) == Some(marker.as_str()))
        .collect()
}

#[test]
fn every_concept_is_taught_in_the_book() {
    let chapters = book_chapters();
    assert!(chapters.len() >= 7, "the book has its chapters");
    let mut gaps = Vec::new();
    for concept in registry::built() {
        let id = concept.about().id;
        let sections = book_sections(&chapters, id);
        let [(file, section)] = sections.as_slice() else {
            gaps.push(format!("{id}: taught in {} sections of the book, not one", sections.len()));
            continue;
        };
        if !section.contains("\n::: try\n") {
            gaps.push(format!("{id} ({file}): no `::: try` step"));
        }
        let quiz = section.split("\n::: quiz\n").nth(1).and_then(|q| q.split("\n:::").next()).unwrap_or("");
        let questions = quiz.lines().filter(|l| l.starts_with("? ")).count();
        if !(2..=3).contains(&questions) {
            gaps.push(format!("{id} ({file}): {questions} quiz questions, not 2 or 3"));
        }
    }
    let glossary = read("docs/learn/book/glossary.md");
    let terms = glossary.find("## Networking terms").unwrap_or(usize::MAX);
    if terms > glossary.find("## Words this router uses").unwrap_or(0) {
        gaps.push("the glossary must list networking terms before the router's own words".into());
    }
    assert!(gaps.is_empty(), "The book does not teach every concept:\n{}", gaps.join("\n"));
}

#[test]
fn every_job_way_and_option_is_explained() {
    let mut gaps = Vec::new();
    for concept in registry::built() {
        if CHANGED_BY_OTHERS_NOW.contains(&concept.about().id) {
            continue;
        }
        gaps.extend(gaps_of(&concept));
    }
    assert!(gaps.is_empty(), "{} gap(s) in the manual:\n{}", gaps.len(), gaps.join("\n"));
}

/// Every chapter names each number its job reports (DOC-21). A chapter
/// with the numbers markers holds exactly the made table; any other names
/// every number's key in its "What this job measures" part (board and name
/// lookup keep richer lists by hand, with where each is read from).
#[test]
fn every_chapter_names_each_number_its_job_reports() {
    let mut wrong = Vec::new();
    for concept in registry::built() {
        let id = concept.about().id;
        let chapter = read(&format!("docs/manual/{id}.md"));
        let measures = part_of(&chapter, MEASURES).unwrap_or_default();
        if measures.contains(NUMBERS_START) {
            let made = numbers_part(id);
            if between(measures, NUMBERS_START, NUMBERS_END) != Some(made.as_str()) {
                wrong.push(format!("{id}: \"{MEASURES}\" must hold, between the numbers markers, exactly:\n{made}"));
            }
            continue;
        }
        if NUMBERS_BY_OTHERS_NOW.contains(&id) {
            continue;
        }
        for m in numbers_on_board(id) {
            if !measures.contains(&format!("`{}`", m.id)) {
                wrong.push(format!("{id}: \"{MEASURES}\" does not name `{}` ({})", m.id, m.plain));
            }
        }
    }
    assert!(wrong.is_empty(), "{}\n(run with WICK_WRITE_DOCS=1 to write the made tables)", wrong.join("\n"));
}

#[test]
fn every_chapter_says_what_its_job_measures() {
    let mut missing = Vec::new();
    for concept in registry::built() {
        let id = concept.about().id;
        if CHANGED_BY_OTHERS_NOW.contains(&id) {
            continue;
        }
        if !read(&format!("docs/manual/{id}.md")).contains(&format!("\n{MEASURES}\n")) {
            missing.push(id);
        }
    }
    assert!(missing.is_empty(), "these chapters need a \"{MEASURES}\" section: {missing:?}");
}

/// Every chapter changed by another member now is still a built job, so
/// the list of exceptions cannot hide a job that is gone.
#[test]
fn the_exceptions_name_real_jobs() {
    let ids = registry::all_ids();
    for id in CHANGED_BY_OTHERS_NOW.iter().chain(FIRST_START_BY_OTHERS_NOW).chain(NUMBERS_BY_OTHERS_NOW) {
        assert!(ids.contains(id), "{id} is not a job");
    }
}

/// `module::function`, `Type::function` or `Type::field`, split in two, or `None` for any
/// other code word (a variant like `Actor::Agent`, a path, a key).
fn named_function(code: &str) -> Option<(&str, &str)> {
    let (owner, name) = code.trim_end_matches("()").split_once("::")?;
    let word = |w: &str| !w.is_empty() && w.chars().all(|c| c.is_ascii_alphanumeric() || c == '_');
    let starts_small = name.chars().next().is_some_and(|c| c.is_ascii_lowercase() || c == '_');
    (word(owner) && word(name) && starts_small).then_some((owner, name))
}

/// Is `owner` this file's module (`guard` for `guard.rs` or `guard/mod.rs`)
/// or a type the file defines or implements?
fn file_has_owner(path: &str, text: &str, owner: &str) -> bool {
    if owner.starts_with(|c: char| c.is_ascii_lowercase()) {
        return path.ends_with(&format!("/{owner}.rs")) || path.ends_with(&format!("/{owner}/mod.rs"));
    }
    ["struct ", "enum ", "trait ", "impl "]
        .iter()
        .any(|kind| [" ", "<", ":"].iter().any(|after| text.contains(&format!("{kind}{owner}{after}"))))
        || text.contains(&format!("for {owner} "))
}

/// Owners the engineering manual names that are not this repository's: the
/// standard library's and the web server's types and modules, and the two
/// placeholders the pages use to explain the naming.
const NOT_OURS: &[&str] = &[
    "Type",
    "module",
    "web",
    "HttpServer",
    "Arc",
    "Rc",
    "Mutex",
    "RwLock",
    "Condvar",
    "MutexGuard",
    "Box",
    "String",
    "Vec",
    "Option",
    "Result",
    "std",
    "serde_json",
    "tokio",
    "actix_web",
    "Cell",
    "RefCell",
    "Clone",
    "Drop",
    "Iterator",
    "BTreeMap",
    "HashMap",
];

/// Does the file have `fn <name>`, or a field `<name>:` (the pages name a
/// struct's fields as `Type::field` too: `Lifecycle::looked`)?
fn has_function(text: &str, name: &str) -> bool {
    text.contains(&format!("fn {name}("))
        || text.contains(&format!("fn {name}<"))
        || text.contains(&format!("\n    {name}: "))
        || text.contains(&format!("\n    pub {name}: "))
}

#[test]
fn every_function_the_engineering_manual_names_is_in_the_code() {
    let files = every_source_file();
    let folder = Path::new(ROOT).join("docs/engineering");
    let mut pages: Vec<_> = std::fs::read_dir(&folder).map(|d| d.flatten().map(|e| e.path()).collect()).unwrap_or_default();
    pages.retain(|p| p.extension().is_some_and(|e| e == "md"));
    pages.sort();
    assert!(!pages.is_empty(), "docs/engineering has its pages");
    let mut wrong = Vec::new();
    let mut checked = 0;
    for page in pages {
        let text = std::fs::read_to_string(&page).unwrap_or_default();
        let name = page.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        // Code blocks quote the code; only inline code names a function.
        let prose: String = text.split("```").step_by(2).collect::<Vec<_>>().join("\n");
        for code in prose.split('`').skip(1).step_by(2) {
            for word in code.split([',', ' ', '(', ')']) {
                let Some((owner, function)) = named_function(word.trim()) else { continue };
                if NOT_OURS.contains(&owner) {
                    continue;
                }
                let found = files.iter().any(|(path, text)| file_has_owner(path, text, owner) && has_function(text, function));
                if !found {
                    wrong.push(format!("{name} names `{owner}::{function}`, but no file of {owner} has fn {function}"));
                }
                checked += 1;
            }
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    assert!(checked >= 60, "the engineering manual names the functions it walks through; found only {checked}");
}

/// The part of a page from the heading that starts with `heading` to the
/// next heading of the same level or higher.
fn part_of<'a>(page: &'a str, heading: &str) -> Option<&'a str> {
    let (_, rest) = page.split_once(&format!("\n{heading}"))?;
    Some(rest.split("\n## ").next().unwrap_or(rest))
}

/// The Raspberry Pi page's safe order (DOC-2) keeps up with the first guard:
/// it names every interface the guard lets in, its way back from a lock-out
/// deletes the very table the guard loads, and it says what a Pi 4 does
/// without HTTPS.
#[test]
fn the_pi_pages_safe_order_matches_the_first_guard() {
    let guard = read("server/systemd/first-guard.nft");
    let page = read("docs/boards/raspberry-pi.md");
    let Some(order) = part_of(&page, "## 4a.") else { panic!("docs/boards/raspberry-pi.md needs its section \"## 4a.\" (the safe order)") };
    let table = guard.lines().find_map(|l| l.strip_prefix("table inet ")).map(|t| t.trim_end_matches('{').trim()).unwrap_or_default();
    assert!(!table.is_empty(), "the first guard loads a table");
    assert!(order.contains(&format!("nft delete table inet {table}")), "the safe order's way back deletes `{table}`");
    let let_in = guard.lines().find(|l| l.contains("iifname {")).unwrap_or_default();
    let inside = let_in.split_once('{').and_then(|(_, r)| r.split_once('}')).map(|(names, _)| names).unwrap_or_default();
    let names: Vec<&str> = inside.split('"').skip(1).step_by(2).collect();
    assert!(!names.is_empty(), "the first guard names the interfaces it lets in");
    for name in names {
        let plain = name.trim_end_matches(char::is_numeric);
        assert!(
            order.contains(name) || order.to_lowercase().contains(plain),
            "the safe order names `{name}`, which the first guard lets in"
        );
    }
    for word in ["Pi 4", "\"tls\": \"off\"", "ssh -L"] {
        assert!(order.contains(word), "the safe order says what a Pi 4 does without HTTPS ({word})");
    }
}

/// The Pi page's way back from a lock-out (DOC-22) is one command,
/// `wickd install --apply --first-guard-off`, and that command reaches
/// everything that loads the first guard at a boot, not only the guard's
/// own unit (the guard's hold, b4-install):
/// - the unit's `[Install]` link (`systemctl disable`): install names the
///   link its `WantedBy=` makes among the guard's starters;
/// - every drop-in in `server/systemd/` that `Wants=` the unit, since a
///   disabled unit is still started by another unit's `Wants=`: install
///   names it among the starters too, and takes it away;
/// - `wick-apply-kept.service`, which loads the first guard's file itself
///   when the gatekeeper has no kept rules (`server/src/boot.rs`,
///   `put_back_guard`): it must ask `first_guard_held` first, which reads
///   the same starters.
///
/// The unit tests in `server/src/install.rs` show each on the recorder and
/// on the simulated machine; this test keeps the page and the code naming
/// the same places.
#[test]
fn the_pi_pages_way_back_undoes_everything_that_loads_the_guard_at_boot() {
    const GUARD_UNIT: &str = "wick-first-guard.service";
    const THE_COMMAND: &str = "sudo wickd install --apply --first-guard-off";
    let page = read("docs/boards/raspberry-pi.md");
    let Some(order) = part_of(&page, "## 4a.") else { panic!("docs/boards/raspberry-pi.md needs its section \"## 4a.\" (the safe order)") };
    let Some((_, way_back)) = order.split_once("If you are locked out") else {
        panic!("the safe order needs its step \"If you are locked out\"")
    };
    assert!(way_back.contains(THE_COMMAND), "the Pi page's way back is the one command `{THE_COMMAND}`");
    let install = read("server/src/install.rs");
    let starters =
        install.split_once("pub const GUARD_STARTERS").map(|(_, rest)| rest.lines().next().unwrap_or_default()).unwrap_or_default();
    let unit = read(&format!("server/systemd/{GUARD_UNIT}"));
    let mut loaders = Vec::new();
    if let Some(target) = unit.lines().find_map(|l| l.strip_prefix("WantedBy=")) {
        let link = format!("/etc/systemd/system/{target}.wants/{GUARD_UNIT}");
        assert!(
            install.contains(&format!("\"{link}\"")) && starters.contains("GUARD_LINK"),
            "install's starters name the unit's link {link}"
        );
        assert!(install.contains("\"disable\""), "--first-guard-off disables the unit");
        loaders.push(link);
    }
    let systemd = Path::new(ROOT).join("server/systemd");
    for folder in std::fs::read_dir(&systemd).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| p.is_dir()) {
        for drop_in in std::fs::read_dir(&folder).into_iter().flatten().flatten().map(|e| e.path()) {
            let text = std::fs::read_to_string(&drop_in).unwrap_or_default();
            if text.lines().any(|l| l.starts_with("Wants=") && l.contains(GUARD_UNIT)) {
                let name = drop_in.strip_prefix(&systemd).map(|p| p.display().to_string()).unwrap_or_default();
                let path = format!("/etc/systemd/system/{name}");
                assert!(install.contains(&format!("\"{path}\"")) && starters.contains("DROP_IN.path"), "install's starters name {path}");
                loaders.push(path);
            }
        }
    }
    let boot = read("server/src/boot.rs");
    if boot.contains("load(first_guard_file)") {
        let asks_first = boot.split_once("if first_guard_held(life)").is_some_and(|(_, after)| after.contains("load(first_guard_file)"));
        assert!(
            asks_first && boot.contains("GUARD_STARTERS"),
            "boot asks whether the guard is held, from install's starters, before it loads the first guard"
        );
        loaders.push("wick-apply-kept.service".to_string());
    }
    assert!(loaders.len() >= 3, "the guard's unit, its drop-in and apply-kept were found: {loaders:?}");
    for place in &loaders {
        let named = place.rsplit('/').next().unwrap_or_default();
        assert!(way_back.contains(named), "the Pi page's way back says what `{THE_COMMAND}` does about {place}");
    }
    assert!(way_back.contains("reboot"), "the way back says how to check after a restart");
}

/// Pages that keep history: a number in them was true the day it was
/// written, so it stays (the judging records, the board, the research, the
/// lead's plan and decisions, the changelog).
const HISTORY: &[&str] = &["docs/judging/", "docs/board/", "docs/research/", "docs/architecture.md", "docs/plan.md", "CHANGELOG.md"];

/// Every Markdown page that says how things are today: the front pages and
/// everything under `docs/` but the history.
fn current_pages() -> Vec<(String, String)> {
    fn walk(folder: &Path, found: &mut Vec<(String, String)>) {
        let Ok(entries) = std::fs::read_dir(folder) else { return };
        let mut paths: Vec<_> = entries.flatten().map(|e| e.path()).collect();
        paths.sort();
        for path in paths {
            if path.is_dir() {
                walk(&path, found);
            } else if path.extension().is_some_and(|e| e == "md") {
                let text = std::fs::read_to_string(&path).unwrap_or_default();
                let name = path.strip_prefix(Path::new(ROOT)).unwrap_or(&path).to_string_lossy().into_owned();
                found.push((name, text));
            }
        }
    }
    let mut found = Vec::new();
    for page in ["README.md", "CONTRIBUTING.md", "GLOSSARY.md", "SECURITY.md"] {
        found.push((page.to_string(), read(page)));
    }
    walk(&Path::new(ROOT).join("docs"), &mut found);
    found.retain(|(name, _)| !HISTORY.iter().any(|h| name.starts_with(h)));
    found
}

/// Current pages outside the documents lane that still call `wickd install`
/// proposed; each is named, with the exact line to write, in
/// `docs/judging/b4-docs.md`. This list can only shrink.
const INSTALL_PROPOSED_BY_OTHERS_NOW: &[&str] = &[];

/// `wickd install` is built (F-55, `server/src/install.rs`): no current page
/// calls it, or a one-command installer, proposed or not built (DOC-24).
#[test]
fn no_current_page_calls_wickd_install_unbuilt() {
    assert!(read("server/src/install.rs").contains("pub fn main(wish: Wish)"), "install is built; if it is gone, this test goes too");
    let mut stale = Vec::new();
    for (name, text) in current_pages() {
        if INSTALL_PROPOSED_BY_OTHERS_NOW.contains(&name.as_str()) {
            continue;
        }
        for (number, line) in text.lines().enumerate() {
            let lower = line.to_lowercase();
            let names_install = lower.contains("wickd install") || lower.contains("one-command installer");
            if names_install && (lower.contains("proposed") || lower.contains("not built")) {
                stale.push(format!("{name}:{}: {line}", number + 1));
            }
        }
    }
    assert!(stale.is_empty(), "`wickd install` is built; these lines say otherwise:\n{}", stale.join("\n"));
}

/// The pages that tell the owner how to turn a held first guard on and how
/// to hold it again.
const FIRST_GUARD_PAGES: &[&str] = &["README.md", "docs/manual/gatekeeper.md", "docs/boards/raspberry-pi.md"];

/// A command `server/src/install.rs` names as `pub const <name>: &str`.
fn install_command(name: &str) -> String {
    let code = read("server/src/install.rs");
    let start = format!("pub const {name}: &str = \"");
    code.split(&start).nth(1).and_then(|rest| rest.split('"').next()).unwrap_or_default().to_string()
}

/// The first guard is turned on and held again by install's own two
/// commands (`install::TURN_ON`, `install::TURN_OFF`, K-87): each page that
/// tells how gives them as they are, and no current page gives round 1's
/// `--first-guard-anyway`, which `cli.rs` keeps only for old scripts.
#[test]
fn the_pages_turn_the_first_guard_on_and_off_with_installs_commands() {
    let (on, off) = (install_command("TURN_ON"), install_command("TURN_OFF"));
    assert!(on.contains("--first-guard-on") && off.contains("--first-guard-off"), "install.rs names TURN_ON and TURN_OFF");
    let mut wrong = Vec::new();
    for page in FIRST_GUARD_PAGES {
        let text = squashed(&read(page).replace('`', ""));
        for command in [&on, &off] {
            if !text.contains(command.as_str()) {
                wrong.push(format!("{page} does not give `{command}`"));
            }
        }
    }
    for (name, text) in current_pages() {
        if text.contains("--first-guard-anyway") {
            wrong.push(format!("{name} gives --first-guard-anyway (now `{on}`)"));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// The board build as a page may give it: the command, and what keeps the
/// builder's home folder out of the binary, or the script that does.
const BOARD_BUILD: &str = "cargo build --release";
const BOARD_TARGET: &str = "aarch64-unknown-linux-musl";
const KEEPS_HOME_OUT: &[&str] = &["--remap-path-prefix", "scripts/check.sh"];

/// No current page gives the board build without what keeps the builder's
/// home folder out of it (SEC-17): a published binary must not name whoever
/// built it, and the gate counts the strings that do. Each board build a
/// page gives has `--remap-path-prefix`, or points at `scripts/check.sh`,
/// within the next few lines. A size cited as "measured: <command>" records
/// how a past build was made, and is left as it was.
#[test]
fn every_board_build_a_page_gives_keeps_the_home_folder_out() {
    assert!(read("scripts/check.sh").contains("--remap-path-prefix"), "the gate's board build remaps the home folder");
    let mut bare = Vec::new();
    for (name, text) in current_pages() {
        let text = squashed(&text.replace('`', ""));
        for (at, _) in text.match_indices(BOARD_BUILD) {
            if text[..at].ends_with("measured: ") {
                continue;
            }
            let after: String = text[at..].chars().take(400).collect();
            let near: String = after.chars().take(120).collect();
            if near.contains(BOARD_TARGET) && !KEEPS_HOME_OUT.iter().any(|k| after.contains(k)) {
                bare.push(format!("{name}: {near}"));
            }
        }
    }
    assert!(bare.is_empty(), "the board build given without --remap-path-prefix or scripts/check.sh:\n{}", bare.join("\n"));
}

/// Lines of current pages that report a measurement with the count of its
/// day, and say so.
const COUNTED_THEN: &[&str] = &[
    "when there were 28 jobs",
    "all 27 jobs were looked at",
    "the 28 jobs had 40",
    "first start (no settings: all 28 jobs adopted",
    "the three layouts' menus, all 28 job pages",
    "after 10 more rounds of all 28 job pages",
];

/// The words before a number that make it a claim about every job, not a
/// count of some of them ("13 jobs' form fields" is not one).
const ALL_JOBS: &[&str] = &["all ", "the ", "There are ", "every one of the "];

/// The numbers written right before `word` in `line` ("29 jobs" gives 29).
fn numbers_before(line: &str, word: &str) -> Vec<usize> {
    let mut found = Vec::new();
    for (at, _) in line.match_indices(word) {
        let before = line.get(..at).unwrap_or_default().trim_end_matches(' ');
        let digits: String = before.chars().rev().take_while(char::is_ascii_digit).collect::<Vec<_>>().into_iter().rev().collect();
        let starts_word = before.len() == digits.len()
            || !before
                .get(..before.len() - digits.len())
                .unwrap_or_default()
                .ends_with(|c: char| c.is_ascii_alphanumeric() || c == '.' || c == ',');
        if !digits.is_empty() && starts_word && before.len() < line.len() {
            if let Ok(n) = digits.parse() {
                found.push(n);
            }
        }
    }
    found
}

/// Every "N jobs" a current page writes is the registry's count (DOC-6,
/// K-7): a page that needs the count says it, or points at the coverage
/// line of `concepts.md`.
#[test]
fn every_count_of_jobs_in_the_docs_is_the_registrys() {
    let count = registry::built().len();
    let mut wrong = Vec::new();
    for (name, text) in current_pages() {
        for (number, line) in text.lines().enumerate() {
            if COUNTED_THEN.iter().any(|then| line.contains(then)) {
                continue;
            }
            let said: Vec<usize> = [" jobs", " job pages", " Concepts", ", in six groups"]
                .iter()
                .flat_map(|w| numbers_before(line, w))
                .filter(|n| ALL_JOBS.iter().any(|before| line.contains(&format!("{before}{n}"))))
                .collect();
            for n in said {
                if n != count {
                    wrong.push(format!("{name}:{}: says {n} jobs; the registry has {count}", number + 1));
                }
            }
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// The tools of MCP and the scope each needs, read from `scope_needed` in
/// `server/src/mcp.rs`: (tool, scope).
fn mcp_tools() -> Vec<(String, String)> {
    let code = read("server/src/mcp.rs");
    let body = code.split("fn scope_needed").nth(1).and_then(|b| b.split("\n}").next()).unwrap_or_default();
    let mut found = Vec::new();
    for line in body.lines().filter(|l| l.contains("=> Some(Scope::")) {
        let scope = line.split("Scope::").nth(1).unwrap_or_default().trim_end_matches(['(', ')', ',', ' ']).to_lowercase();
        let (tools, _) = line.split_once("=>").unwrap_or_default();
        for tool in tools.split('"').skip(1).step_by(2) {
            found.push((tool.to_string(), scope.clone()));
        }
    }
    found
}

/// The glossary's MCP row, the one place the tools and scopes are listed
/// (DOC-4), names every tool and scope `scope_needed` knows, with the
/// right count; and no current page counts five or six tools.
#[test]
fn the_glossary_lists_every_mcp_tool_and_scope() {
    let tools = mcp_tools();
    assert!(tools.len() >= 5, "scope_needed in server/src/mcp.rs lists the tools; found {tools:?}");
    let glossary = read("GLOSSARY.md");
    let row = glossary.lines().find(|l| l.starts_with("| **MCP** |")).unwrap_or_default();
    for (tool, scope) in &tools {
        assert!(row.contains(&format!("`{tool}`")), "GLOSSARY.md's MCP row names the tool `{tool}`");
        assert!(row.contains(&format!("`{scope}`")), "GLOSSARY.md's MCP row names the scope `{scope}`");
    }
    let words = ["no", "one", "two", "three", "four", "five", "six", "seven", "eight", "nine", "ten"];
    let said = words.get(tools.len()).copied().unwrap_or("many");
    assert!(row.to_lowercase().contains(&format!("{said} tools")), "GLOSSARY.md's MCP row says \"{said} tools\"");
    let mut stale = Vec::new();
    for (name, text) in current_pages() {
        for wrong in words.iter().filter(|w| **w != said).map(|w| format!("{w} tools")) {
            for line in text.lines() {
                let lower = line.to_lowercase();
                if lower.contains(&wrong) && (line.contains("MCP") || lower.contains("tools/list")) {
                    stale.push(format!("{name} says \"{wrong}\" about MCP, which has {said}: {line}"));
                }
            }
        }
    }
    assert!(stale.is_empty(), "{}", stale.join("\n"));
}

/// The engineer's manual's MCP table (DOC-25) has one row per tool
/// `scope_needed` knows, each with that tool's scope, and nothing more.
#[test]
fn the_engineers_mcp_table_lists_every_tool_with_its_scope() {
    let tools = mcp_tools();
    let page = read(INDEX);
    let Some(table) = between(&page, "**The MCP tools.**", "**The routes.**") else {
        panic!("{INDEX} needs its \"**The MCP tools.**\" table before \"**The routes.**\"")
    };
    let rows: Vec<&str> = table.lines().filter(|l| l.starts_with("| `")).collect();
    for (tool, scope) in &tools {
        let row = rows.iter().find(|r| r.starts_with(&format!("| `{tool}` |"))).copied().unwrap_or_default();
        assert!(
            row.starts_with(&format!("| `{tool}` | {scope} |")),
            "{INDEX}'s MCP table needs a row \"| `{tool}` | {scope} |\"; it has: {row}"
        );
    }
    assert_eq!(rows.len(), tools.len(), "{INDEX}'s MCP table has a row for each of the {} tools and no other", tools.len());
    let chapter = read("docs/manual/admin-access.md");
    let scopes = section(&chapter, "What it may do").unwrap_or_default();
    for (tool, _) in &tools {
        assert!(scopes.contains(&format!("`{tool}`")), "the admin access chapter's \"What it may do\" says which scope may call `{tool}`");
    }
}

/// Each constant the engineering manual names in code marks (an
/// `ALL_CAPS` name of four letters or more) is a `const` or `static` in the
/// code (DOC-26: `LONGEST_VALUE` outlived its constant).
#[test]
fn every_constant_the_engineering_manual_names_is_in_the_code() {
    let code: Vec<String> = every_source_file().into_iter().map(|(_, text)| text).collect();
    let declared = |name: &str| {
        code.iter().any(|text| [format!("const {name}:"), format!("static {name}:")].iter().any(|d| text.contains(d.as_str())))
    };
    let mut gone = Vec::new();
    for page in ["README.md", "concepts.md", "ownership.md", "working.md"] {
        let text = read(&format!("docs/engineering/{page}"));
        for name in text.split('`').skip(1).step_by(2) {
            let constant = name.len() >= 4
                && name.chars().all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || c == '_')
                && name.starts_with(|c: char| c.is_ascii_uppercase());
            if constant && !declared(name) && !gone.contains(&format!("{page}: `{name}`")) {
                gone.push(format!("{page}: `{name}`"));
            }
        }
    }
    assert!(gone.is_empty(), "the engineering manual names constants no code declares:\n{}", gone.join("\n"));
}

/// The code of a server file outside its tests.
fn outside_tests(code: &str) -> &str {
    code.split("#[cfg(test)]").next().unwrap_or(code)
}

/// The engineer's server table (DOC-26) keeps up with `server/src/`: each
/// module (tests apart) has a row naming its file; each route the server
/// serves is in "The routes"; each word `wickd --help` lists is in the
/// command line row.
#[test]
fn the_engineers_server_table_names_every_module_route_and_command() {
    let page = read(INDEX);
    let Some(table) = between(&page, "## 4. The server", "**The MCP tools.**") else { panic!("{INDEX} needs its section 4, the server") };
    let Some(routes) = between(&page, "**The routes.**", "\n## ") else { panic!("{INDEX} needs its \"**The routes.**\"") };
    let mut missing = Vec::new();
    let mut files = Vec::new();
    rust_files(&Path::new(ROOT).join("server/src"), &mut files);
    assert!(files.len() >= 30, "the server's files were found: {}", files.len());
    for (path, code) in &files {
        let name = path.rsplit("server/src/").next().unwrap_or(path);
        if name.ends_with("_tests.rs") {
            continue;
        }
        if !table.contains(&format!("server/src/{name}")) {
            missing.push(format!("a row for `server/src/{name}`"));
        }
        let code = outside_tests(code);
        let literal = code.split(".route(\"").skip(1).chain(code.split("config.route(\"").skip(1));
        let constant = code.split("const PATH: &str = \"").skip(1);
        for route in literal.chain(constant).filter_map(|r| r.split('"').next()) {
            if !routes.contains(&format!("`{route}`")) && !missing.contains(&format!("the route `{route}`")) {
                missing.push(format!("the route `{route}`"));
            }
        }
    }
    let row = table.lines().find(|l| l.starts_with("| command line |")).unwrap_or_default();
    let help = read("server/src/cli.rs");
    for line in help.lines().filter_map(|l| l.strip_prefix("  wickd ")) {
        let word = line.split_whitespace().next().unwrap_or_default();
        if word.starts_with(['[', '-']) || word.is_empty() {
            continue;
        }
        if !row.contains(&format!("`{word}`")) {
            missing.push(format!("the command `wickd {word}` in the command line row"));
        }
    }
    missing.sort();
    missing.dedup();
    assert!(missing.is_empty(), "{INDEX}, section 4, needs:\n{}", missing.join("\n"));
}

/// Every fenced Rust block in the course quotes its file exactly (DOC-12):
/// each of its lines is in the file the lesson last linked to before it.
#[test]
fn every_rust_block_in_the_course_is_in_its_file() {
    let folder = Path::new(ROOT).join("docs/learn");
    let mut lessons: Vec<_> = std::fs::read_dir(&folder).map(|d| d.flatten().map(|e| e.path()).collect()).unwrap_or_default();
    lessons.retain(|p| p.extension().is_some_and(|e| e == "md"));
    lessons.sort();
    let mut wrong = Vec::new();
    let mut checked = 0;
    for lesson in lessons {
        let text = std::fs::read_to_string(&lesson).unwrap_or_default();
        let name = lesson.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        let parts: Vec<&str> = text.split("```").collect();
        for (index, block) in parts.iter().enumerate().skip(1).step_by(2) {
            let Some(code) = block.strip_prefix("rust\n") else { continue };
            // The file: the last `jobs/…`, `core/…` or `server/…` path ending in .rs before the block.
            let before = parts.get(..index).map(|p| p.concat()).unwrap_or_default();
            let file = before
                .split(['`', '(', ')', '[', ']', ' ', '\n'])
                .rfind(|w| w.ends_with(".rs") && (w.contains("jobs/") || w.contains("core/") || w.contains("server/")))
                .map(|w| w.trim_start_matches("../").trim_start_matches("../").to_string());
            let Some(file) = file else {
                wrong.push(format!("{name}: a Rust block names no file before it"));
                continue;
            };
            let source = read(&file);
            if source.is_empty() {
                wrong.push(format!("{name}: the Rust block's file {file} does not exist"));
                continue;
            }
            for line in code.lines().map(str::trim).filter(|l| !l.is_empty() && *l != "...") {
                checked += 1;
                if !source.contains(line) {
                    wrong.push(format!("{name}: `{line}` is not in {file}"));
                }
            }
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    assert!(checked >= 50, "the course quotes the code; found only {checked} lines");
}

/// The road rules chapter counts Tailscale's rules as the board's recording
/// has them (LN-1): the rules Tailscale keeps in its own range, 5200 to 5299.
#[test]
fn the_road_rules_chapter_counts_tailscales_rules_on_the_board() {
    let recording: Value = serde_json::from_str(&read("jobs/fixtures/board/ip-rule.json")).unwrap_or(Value::Null);
    let rules = recording
        .as_array()
        .map(|r| r.iter().filter(|r| r["priority"].as_u64().is_some_and(|p| (5200..5300).contains(&p))).count())
        .unwrap_or(0);
    assert!(rules > 0, "the board's recording has Tailscale's rules");
    let words = ["no", "one", "two", "three", "four", "five", "six", "seven", "eight", "nine"];
    let said = words.get(rules).copied().unwrap_or("many");
    let chapter = read("docs/manual/road-rules.md").replace('\n', " ");
    assert!(
        chapter.contains(&format!("Tailscale has {said} on the board")),
        "docs/manual/road-rules.md says \"Tailscale has {said} on the board\""
    );
}

/// A lab step the course checks (K-39) is marked at its end with
/// `<!-- lab: <job> | key=value | key=value -->`: the job's page on the
/// showcase board, and what the step types into its form (nothing, for a
/// step that only reads the page). `\n` in a value starts a new line.
const LAB_MARK: &str = "<!-- lab: ";

/// Words a lab step may quote that the server's page adds around a job's
/// own text, so a job's page and plan cannot hold them. Each must still be
/// drawn by core or the server: found in a file under `core/src` or
/// `server/src` outside its tests, wherever a move put it.
const SERVER_WORDS: &[&str] = &[
    "you will notice",
    "Runs, in this order",
    "Undo, if needed",
    "(nothing to undo)",
    "nothing to run",
    "Nothing on the machine needs to change. Applying only saves these settings",
    "apply is off",
    "do nothing until it runs",
    "Problems: nothing was planned",
];

/// The fewest marked lab steps. The course has 137 numbered lab steps;
/// the 13 left unmarked show the server's own pages (the status page, the
/// layouts, the live graph, the lifecycle page, MCP), a suggested line, or
/// development mode, which a job's page cannot show (`docs/judging/b5-docs.md`).
/// The count can only grow.
const LAB_STEPS_CHECKED_LEAST: usize = 124;

/// Every text a JSON value holds, one after another.
fn strings_in(value: &Value, out: &mut String) {
    match value {
        Value::String(text) => {
            out.push_str(text);
            out.push(' ');
        }
        Value::Array(items) => items.iter().for_each(|v| strings_in(v, out)),
        Value::Object(map) => map.values().for_each(|v| strings_in(v, out)),
        _ => {}
    }
}

/// Spaces and line ends as one space, so a quote broken over two lines
/// still matches.
fn squashed(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// What a reader sees of one job in the lab, as text: its page on the
/// showcase board (the board `wickd --machine simulated` serves), its title
/// and summary, each way's title and trade-off, its form's
/// labels and help, and the answer to what the step typed (each problem, and
/// each step of the plan with its commands).
fn lab_answer(job: &str, typed: &[(String, String)]) -> Option<String> {
    use wick_router::machine::Machine;
    let board = wick_router::simulated::Simulated::showcase();
    let mut concept = registry::built().into_iter().find(|c| c.about().id == job)?;
    concept.probe(&|thing| board.has(thing));
    concept.adopt(&mut |way, look| board.look(way, look));
    concept.look(&mut |way, look| board.look(way, look));
    let mut text = String::new();
    let about = concept.about();
    text.push_str(&format!(" {} {} {} ", about.title, about.expert, about.summary));
    for way in concept.ways() {
        text.push_str(&format!(" {} {} ", way.about.title, way.about.trade_off));
    }
    // What a person reads, in the page's order; then every string the page
    // holds (a number's value is not among its labels).
    let page = concept.page();
    text.push_str(&format!(" {} ", page.labels().join(" ")));
    strings_in(&serde_json::to_value(&page).ok()?, &mut text);
    for field in concept.fields() {
        text.push_str(&format!(" {} {} ", field.label, field.help));
    }
    let proposal = concept.propose(typed);
    for problem in proposal.problems() {
        text.push_str(&format!(" {} ", problem.says));
    }
    for step in &proposal.plan().steps {
        text.push_str(&format!(" Step: {} {} ", step.says, step.notice.clone().unwrap_or_default()));
        for command in &step.commands {
            text.push_str(&format!(" {} ", command.shown()));
        }
    }
    Some(squashed(&text))
}

/// The phrases a step quotes ("…"), outside its code spans.
fn quotes_in(step: &str) -> Vec<String> {
    let prose: String = step.split('`').step_by(2).collect::<Vec<_>>().join(" ");
    prose.split('"').skip(1).step_by(2).map(squashed).filter(|q| !q.is_empty()).collect()
}

/// The course's lab steps stay true (K-39): each marked step's quotes are
/// what the job's page and plan say on the showcase board, after the step's
/// typing. DOC-3 (a lesson quoting a channel the board no longer chose) and
/// DOC-23 (a lesson quoting "could not tell" after the lab learned
/// `modinfo`) both fail it. It checks the job's own words only: the
/// server's labels, banners and other pages are not in it. A step that
/// tries several things carries one mark for each try, one under another,
/// and its quotes are looked for in all their answers; it counts once.
#[test]
fn every_marked_lab_step_quotes_what_the_lab_says() {
    let mut checked = 0;
    let mut wrong = Vec::new();
    let mut lessons: Vec<String> = std::fs::read_dir(Path::new(ROOT).join("docs/learn"))
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .filter(|name| name.ends_with(".md"))
        .collect();
    lessons.sort();
    for lesson in lessons {
        let text = read(&format!("docs/learn/{lesson}"));
        // Each marked step: its text (up to its first mark) and its tries' answers.
        let mut steps: Vec<(usize, String, String)> = Vec::new();
        let mut step_start = 0;
        let mut at = 0;
        for line in text.split_inclusive('\n') {
            let trimmed = line.trim_start();
            let numbered = line.chars().next().is_some_and(|c| c.is_ascii_digit())
                && line.split_once(". ").is_some_and(|(n, _)| n.chars().all(|c| c.is_ascii_digit()));
            if numbered {
                step_start = at;
            }
            if let Some(mark) = trimmed.strip_prefix(LAB_MARK).and_then(|m| m.trim_end().strip_suffix("-->")) {
                let mut parts = mark.split('|').map(str::trim);
                let job = parts.next().unwrap_or_default();
                let typed: Vec<(String, String)> =
                    parts.filter_map(|p| p.split_once('=')).map(|(k, v)| (k.trim().to_string(), v.trim().replace("\\n", "\n"))).collect();
                let Some(answer) = lab_answer(job, &typed) else {
                    wrong.push(format!("{lesson}: no job `{job}`"));
                    continue;
                };
                match steps.last_mut() {
                    Some((start, _, answers)) if *start == step_start => answers.push_str(&format!(" {answer}")),
                    _ => steps.push((step_start, text[step_start..at].to_string(), answer)),
                }
            }
            at += line.len();
        }
        for (_, step, answers) in steps {
            checked += 1;
            for quote in quotes_in(&step) {
                let quote = quote.trim_end_matches(['.', ',', ':', ';']).trim_end_matches('…').trim();
                // A quote cut short with "..." holds each of its pieces.
                let pieces = quote.split("...").map(str::trim).filter(|p| !p.is_empty());
                if !SERVER_WORDS.contains(&quote) && !pieces.into_iter().all(|piece| answers.contains(piece)) {
                    let first = step.lines().next().unwrap_or_default();
                    wrong.push(format!("{lesson}, step \"{first}\": the lab does not say \"{quote}\""));
                }
            }
        }
    }
    assert!(
        wrong.is_empty(),
        "lab steps the lab no longer bears out (try them on the simulated machine, then mend the lesson):\n{}",
        wrong.join("\n")
    );
    let mut drawers = Vec::new();
    for folder in ["core/src", "server/src"] {
        rust_files(&Path::new(ROOT).join(folder), &mut drawers);
    }
    let drawn: String = drawers.iter().filter(|(name, _)| !name.ends_with("tests.rs")).map(|(_, code)| outside_tests(code)).collect();
    let gone: Vec<&&str> = SERVER_WORDS.iter().filter(|w| !drawn.contains(**w)).collect();
    assert!(gone.is_empty(), "the server no longer draws {gone:?}: mend the lessons that quote them");
    assert!(checked >= LAB_STEPS_CHECKED_LEAST, "{checked} lab steps are marked; at least {LAB_STEPS_CHECKED_LEAST} were");
}

/// A path `file!()` gave (from the workspace root, `router/jobs/src/…`) as
/// the router's own pages write it (from `router/`, `jobs/src/…`).
fn from_router(path: &str) -> &str {
    path.strip_prefix("router/").unwrap_or(path)
}
