//! Where each stage of the lifecycle happens in the code: the one list the
//! `/lifecycle` page and `docs/lifecycle.md` are both made from.
//!
//! Every row names a stage, a part of the program, the functions that do
//! the work, and their file (taken from `file!()` in that file, through its
//! `SOURCE` constant). Rows for "each job" and "each way" are filled in per
//! job and per active way when the page is drawn; those functions have no
//! default in core (`Job::fields`, `Way::plan`...), so every job and way has
//! them in its own file.
//!
//! Two tests keep this list true:
//!
//! - `every_function_named_is_in_its_file` reads each file and finds
//!   `fn <name>` for every function a row names, for every built job and
//!   every way too;
//! - `the_lifecycle_doc_matches_the_code` checks that `docs/lifecycle.md`
//!   holds exactly the tables [`markdown`] makes from this list. When it
//!   fails it prints the tables to paste in.

use wick_core::screen::Place;
use wick_core::Stage;

use crate::lifecycle::Lifecycle;

/// Which part of the program a row is in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    Core,
    Router,
    Server,
    /// Each job, in its own `mod.rs`.
    Job,
    /// Each way, in its own file.
    Way,
}

impl Part {
    fn word(self) -> &'static str {
        match self {
            Part::Core => "core",
            Part::Router => "router",
            Part::Server => "server",
            Part::Job => "each job",
            Part::Way => "each way",
        }
    }
}

/// One place in the code where a stage happens.
pub struct Spot {
    pub stage: Stage,
    pub part: Part,
    /// The functions, as `Type::method` or `module::function`.
    pub functions: &'static [&'static str],
    /// What they do there, in one plain phrase.
    pub does: &'static str,
    /// The file (`SOURCE`), or "" for each job's or each way's own file.
    pub file: &'static str,
}

const fn spot(stage: Stage, part: Part, functions: &'static [&'static str], does: &'static str, file: &'static str) -> Spot {
    Spot { stage, part, functions, does, file }
}

const CORE_JOB: &str = wick_core::job::SOURCE;
const CORE_REACH: &str = wick_core::reach::SOURCE;
const CORE_KEEP: &str = wick_core::keep::SOURCE;
const CORE_FIELD: &str = wick_core::field::SOURCE;
const CORE_SCREEN: &str = wick_core::screen::SOURCE;
const ROUTER_CONCEPT: &str = wick_router::concept::SOURCE;
const ROUTER_MACHINE: &str = wick_router::machine::SOURCE;
const ROUTER_APPLIER: &str = wick_router::applier::SOURCE;
const ROUTER_JOURNAL: &str = wick_router::journal::SOURCE;
const SERVER_LIFECYCLE: &str = crate::lifecycle::SOURCE;
const SERVER_PAGES: &str = crate::pages::SOURCE;
const SERVER_MCP: &str = crate::mcp::SOURCE;
const SERVER_MAIN: &str = crate::SOURCE;
const SERVER_GUARD: &str = crate::guard::SOURCE;
const SERVER_HEALTH: &str = crate::health::SOURCE;
const SERVER_SCHEDULE: &str = crate::schedule::SOURCE;
const SERVER_BOOT: &str = crate::boot::SOURCE;

/// Every place, stage by stage, in the order a change goes through them.
pub const PLACES: &[Spot] = &[
    spot(
        Stage::Look,
        Part::Server,
        &["Lifecycle::look", "Lifecycle::screen_with"],
        "reuse a look younger than look_cache_seconds, or look again; draw the page",
        SERVER_LIFECYCLE,
    ),
    spot(Stage::Look, Part::Router, &["Concept::look"], "ask the active way's questions, in rounds (at most LOOK_ROUNDS)", ROUTER_CONCEPT),
    spot(
        Stage::Look,
        Part::Server,
        &["health::round"],
        "the health tick: ask the armed checks' probes through the machine when due, count them with the up/down rule, write the results file",
        SERVER_HEALTH,
    ),
    spot(Stage::Look, Part::Core, &["reach::check_look"], "a question the way did not declare is never asked", CORE_REACH),
    spot(Stage::Look, Part::Way, &["Way::looks", "Way::see"], "what to read; what the answers mean for the job, and for the way alone", ""),
    spot(
        Stage::Look,
        Part::Router,
        &["Machine::look", "machine::admit_look"],
        "the declaration checked again, then Linux runs the program or reads the file (simulated: the recordings)",
        ROUTER_MACHINE,
    ),
    spot(
        Stage::Look,
        Part::Core,
        &["screen::job_screen"],
        "ways, facts, form, declaration with each change's impact, what was read, guide",
        CORE_SCREEN,
    ),
    spot(Stage::Choose, Part::Server, &["pages::propose"], "POST /c/{job}, with its CSRF token", SERVER_PAGES),
    spot(Stage::Choose, Part::Server, &["mcp::propose"], "the MCP tool propose", SERVER_MCP),
    spot(
        Stage::Choose,
        Part::Job,
        &["Job::fields", "Job::take"],
        "what the form shows; put the typed values into a copy of the settings",
        "",
    ),
    spot(Stage::Choose, Part::Core, &["Changes::check"], "known keys only, the last value of a repeated key", CORE_JOB),
    spot(Stage::Choose, Part::Core, &["Field::accept"], "the right shape and a bounded length, one spelling per kind", CORE_FIELD),
    spot(
        Stage::Check,
        Part::Router,
        &["Concept::propose"],
        "the job's and the way's checks, then the way's plan; a way switch is refused",
        ROUTER_CONCEPT,
    ),
    spot(Stage::Check, Part::Job, &["Job::check"], "rules for every way", ""),
    spot(Stage::Check, Part::Way, &["Way::check"], "what this way cannot do", ""),
    spot(Stage::Check, Part::Core, &["Proposal::new"], "a proposal with problems carries no plan and no settings", CORE_JOB),
    spot(Stage::Plan, Part::Way, &["Way::plan"], "steps: a sentence, argv commands, undo commands, a notice", ""),
    spot(
        Stage::Plan,
        Part::Core,
        &["Proposal::from_way", "Proposal::changing_advanced"],
        "rate each step from the declaration; a changed advanced setting is high impact",
        CORE_JOB,
    ),
    spot(
        Stage::Plan,
        Part::Core,
        &["reach::refused_commands", "reach::impact_of"],
        "undeclared commands and secrets on command lines are problems; a command's impact is its declared change's",
        CORE_REACH,
    ),
    spot(
        Stage::Plan,
        Part::Server,
        &["Lifecycle::propose", "Lifecycle::plan_screen"],
        "a random, single-use, short-lived plan id; the plan page",
        SERVER_LIFECYCLE,
    ),
    spot(
        Stage::Plan,
        Part::Core,
        &["screen::proposal_screen"],
        "every step, its impact, its commands and its undo; Apply, Approve or why not",
        CORE_SCREEN,
    ),
    spot(
        Stage::Plan,
        Part::Server,
        &["schedule::approvals", "schedule::preview"],
        "a schedules plan: what each timetable line would run, shown for the owner to approve by keeping it",
        SERVER_SCHEDULE,
    ),
    spot(
        Stage::Apply,
        Part::Server,
        &["pages::apply", "pages::act"],
        "POST /plans/{id}/apply (and /approve), with its CSRF token",
        SERVER_PAGES,
    ),
    spot(
        Stage::Apply,
        Part::Server,
        &["pages::confirm_page"],
        "a high-impact plan from a page asks for the password again unless the login is fresh (reauth_window_minutes)",
        SERVER_PAGES,
    ),
    spot(
        Stage::Apply,
        Part::Server,
        &["Guard::fresh", "Guard::confirm"],
        "is the login fresh; check the password again, counted like a login attempt",
        SERVER_GUARD,
    ),
    spot(Stage::Apply, Part::Server, &["mcp::apply"], "the MCP tool apply", SERVER_MCP),
    spot(
        Stage::Apply,
        Part::Server,
        &["schedule::tick", "schedule::fits"],
        "a due timetable line: approved, clock synced, its plan within what was approved; then applied and kept as the clock",
        SERVER_SCHEDULE,
    ),
    spot(
        Stage::Apply,
        Part::Server,
        &["apply_kept", "put_back_guard", "put_back_table", "put_back"],
        "at boot, apply mode only, as the user wick through the root helper: before the network, load each kept firewall table, the guard first (fail-closed if it will not load or its settings cannot be used); after the network, plan the rest from kept settings and apply and keep what differs, as wickd at boot; a job whose settings file cannot be used is left out",
        SERVER_BOOT,
    ),
    spot(
        Stage::Apply,
        Part::Server,
        &["Lifecycle::apply", "Lifecycle::run"],
        "mode, blocking problems, age, one change at a time, the agent's rules; a panic is undone from the record",
        SERVER_LIFECYCLE,
    ),
    spot(Stage::Apply, Part::Core, &["Keeper::handle"], "Apply, then Applied or ApplyFailed", CORE_KEEP),
    spot(
        Stage::Apply,
        Part::Router,
        &["applier::apply"],
        "journal first; the undo record before each command; a copy of each file; undo at once on a failure",
        ROUTER_APPLIER,
    ),
    spot(
        Stage::Apply,
        Part::Router,
        &["Machine::run", "machine::admit_command"],
        "the declaration checked again, then the command",
        ROUTER_MACHINE,
    ),
    spot(
        Stage::Apply,
        Part::Router,
        &["Journal::note"],
        "one line per event, secrets hidden, each line chained to the one before by its hash, the file rotated at its size limit",
        ROUTER_JOURNAL,
    ),
    spot(
        Stage::Keep,
        Part::Server,
        &["Lifecycle::keep", "Lifecycle::undo", "Lifecycle::tick"],
        "Keep saves the settings and removes the record, or undoes the change if it cannot; Undo; the deadline",
        SERVER_LIFECYCLE,
    ),
    spot(
        Stage::Keep,
        Part::Server,
        &["Lifecycle::finish_keep"],
        "save the settings; a kept schedules plan becomes the lines' approvals (a kept restore changes no kept settings: each job's own plan uses its restored file)",
        SERVER_LIFECYCLE,
    ),
    spot(Stage::Keep, Part::Server, &["tick_forever"], "tell the lifecycle the time once a second, then run any due timetable line", SERVER_MAIN),
    spot(Stage::Keep, Part::Core, &["Keeper::handle"], "Keep in time, Undo, or Tick past the keep window's deadline", CORE_KEEP),
    spot(
        Stage::Keep,
        Part::Router,
        &["applier::undo", "applier::recover"],
        "newest step first, files back before undo commands; after a crash or a panic, from the record",
        ROUTER_APPLIER,
    ),
];

/// The rows for the page: the fixed ones, and for each built job (and its
/// active way) the rows that live in their own files.
pub fn all(life: &Lifecycle) -> Vec<Place> {
    let mut places = Vec::new();
    for spot in PLACES {
        let code = format!("{}: {}", spot.functions.join(", "), spot.does);
        match spot.part {
            Part::Job => {
                for concept in life.concepts() {
                    let about = concept.about();
                    places.push(Place::new(spot.stage, &format!("{} (job)", about.id), &code, about.source));
                }
            }
            Part::Way => {
                for concept in life.concepts() {
                    if let Some(way) = concept.way() {
                        let who = format!("{} ({} way)", concept.about().id, way.id);
                        places.push(Place::new(spot.stage, &who, &code, way.source));
                    }
                }
            }
            part => places.push(Place::new(spot.stage, part.word(), &code, spot.file)),
        }
    }
    places
}

/// The tables of `docs/lifecycle.md`, one per stage, made from [`PLACES`]
/// (the doc test compares them, and prints them when they differ).
#[cfg(test)]
pub fn markdown() -> String {
    let mut text = String::new();
    for (number, stage) in Stage::ALL.iter().enumerate() {
        text.push_str(&format!("### {}. {}\n\n{}\n\n| Who | Function | File |\n|---|---|---|\n", number + 1, stage.name(), stage.says()));
        for spot in PLACES.iter().filter(|s| s.stage == *stage) {
            let functions = spot.functions.iter().map(|f| format!("`{f}`")).collect::<Vec<_>>().join(", ");
            let file = match spot.part {
                Part::Job => "the job's `mod.rs`".to_string(),
                Part::Way => "the way's file".to_string(),
                _ => format!("`{}`", spot.file),
            };
            text.push_str(&format!("| {} | {functions}: {} | {file} |\n", spot.part.word(), spot.does));
        }
        text.push('\n');
    }
    text
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    const ROOT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/..");

    fn source(file: &str) -> String {
        std::fs::read_to_string(Path::new(ROOT).join(file)).unwrap_or_else(|e| panic!("{file}: {e}"))
    }

    fn has_function(text: &str, function: &str) -> bool {
        let name = function.rsplit("::").next().unwrap_or(function);
        text.contains(&format!("fn {name}(")) || text.contains(&format!("fn {name}<"))
    }

    #[test]
    fn every_function_named_is_in_its_file() {
        for spot in PLACES {
            let files: Vec<String> = match spot.part {
                Part::Job => wick_router::registry::built().iter().map(|c| c.about().source.to_string()).collect(),
                Part::Way => wick_router::registry::built().iter().flat_map(|c| c.ways()).map(|w| w.about.source.to_string()).collect(),
                _ => vec![spot.file.to_string()],
            };
            assert!(!files.is_empty());
            for file in files {
                let text = source(&file);
                for function in spot.functions {
                    assert!(has_function(&text, function), "{function} is not in {file} ({:?} stage)", spot.stage);
                }
            }
        }
    }

    #[test]
    fn the_lifecycle_doc_matches_the_code() {
        const START: &str = "<!-- stages: made by markdown() in server/src/places.rs; a test checks this part -->\n";
        const END: &str = "<!-- end of the stages -->";
        let doc = source("docs/lifecycle.md");
        let made = markdown();
        // `WICK_WRITE_DOCS=1 cargo test -p wickd` writes the part afresh
        // (after a stage, a function or a file moved); review the diff.
        if std::env::var_os("WICK_WRITE_DOCS").is_some() {
            if let Some((head, rest)) = doc.split_once(START) {
                let tail = rest.split_once(END).map_or("", |(_, tail)| tail);
                let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../docs/lifecycle.md");
                assert!(std::fs::write(path, format!("{head}{START}{made}{END}{tail}")).is_ok(), "could not write {path}");
                return;
            }
        }
        let part = doc.split_once(START).and_then(|(_, rest)| rest.split_once(END)).map(|(part, _)| part.to_string());
        assert_eq!(part.as_deref(), Some(made.as_str()), "docs/lifecycle.md must hold, between its two markers, exactly:\n\n{made}");
    }

    #[test]
    fn every_stage_has_a_place() {
        for stage in Stage::ALL {
            assert!(PLACES.iter().any(|s| s.stage == stage), "{stage:?}");
        }
    }
}
