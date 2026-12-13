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
const SERVER_MAIN: &str = "server/src/main.rs";
const SERVER_GUARD: &str = crate::guard::SOURCE;
const SERVER_HEALTH: &str = crate::health::SOURCE;
const SERVER_SCHEDULE: &str = crate::schedule::SOURCE;
const SERVER_BOOT: &str = crate::boot::SOURCE;
const SERVER_HELPER: &str = crate::helper::SOURCE;
const SERVER_HELPER_CONTENT: &str = crate::helper_content::SOURCE;
const ROUTER_NO_LINKS: &str = wick_router::no_links::SOURCE;
const SERVER_BACKUPS: &str = crate::backups::SOURCE;
const SERVER_DROPIN: &str = crate::dropin::SOURCE;

/// Every place, stage by stage, in the order a change goes through them.
pub const PLACES: &[Spot] = &[
    spot(
        Stage::Look,
        Part::Server,
        &["Lifecycle::look", "Lifecycle::screen_with"],
        "reuse a look younger than look_cache_seconds, or look again; draw the page",
        SERVER_LIFECYCLE,
    ),
    spot(
        Stage::Look,
        Part::Core,
        &["Way::in_use", "Way::runs_here", "Way::adopt"],
        "at a first start: the way whose own work runs is adopted (a positive claim), else the first that can run here; its settings are read back from the machine",
        CORE_JOB,
    ),
    spot(
        Stage::Look,
        Part::Server,
        &["Lifecycle::adopt_one"],
        "on a first start, a job with no settings file is adopted from what runs when it is first looked at, or by the next call once wickd listens: nothing is asked of the machine before it serves (BD-06)",
        SERVER_LIFECYCLE,
    ),
    spot(
        Stage::Look,
        Part::Server,
        &["adopt_in_background"],
        "once wickd listens, adopt the jobs a first start left, one job per turn of the lock",
        SERVER_MAIN,
    ),
    spot(
        Stage::Look,
        Part::Server,
        &["look_first"],
        "before a page or a tool takes the lifecycle, look first, off the web server's thread, one look per job at a time",
        crate::wick::SOURCE,
    ),
    spot(
        Stage::Look,
        Part::Server,
        &["Lifecycle::order_look", "Lifecycle::take_look"],
        "a copy of the job looks with nothing locked; its answers are handed back to the job (dropped if the settings changed meanwhile)",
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
    spot(Stage::Look, Part::Server, &["table_screen", "list_screen"], "the state view (/state): every table wick keeps or reads; the list asks the machine nothing, a machine table asks its question as an active way that declared it, or takes what a look read lately", crate::state::page::SOURCE),
    spot(
        Stage::Look,
        Part::Router,
        &["Machine::look", "machine::admit_look"],
        "the declaration checked again, then Linux runs the program or reads the file (simulated: the recordings)",
        ROUTER_MACHINE,
    ),
    spot(
        Stage::Look,
        Part::Server,
        &["backups::download"],
        "GET /backups/{name}: a kept backup as a file, read through the backup job's own way; the owner's only",
        SERVER_BACKUPS,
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
        Part::Server,
        &["backups::upload"],
        "POST /backups: a backup file from this computer, only proposed as the backup job's \"add the pasted backup\"; the owner's only, with its CSRF token",
        SERVER_BACKUPS,
    ),
    spot(
        Stage::Choose,
        Part::Server,
        &["dropin::upload", "dropin::import", "dropin::for_agent"],
        "POST /import/dd-wrt and the MCP tool import_dd_wrt: DD-WRT's settings read into each job's form, then each job proposed as if typed on its page; the owner's only (with its CSRF token), or an agent's plans",
        SERVER_DROPIN,
    ),
    spot(
        Stage::Choose,
        Part::Job,
        &["Job::fields", "Job::take"],
        "what the form shows; put the typed values into a copy of the settings",
        "",
    ),
    spot(Stage::Choose, Part::Core, &["Changes::check"], "known keys only, the last value of a repeated key", CORE_FIELD),
    spot(Stage::Choose, Part::Core, &["Field::accept"], "the right shape and a bounded length, one spelling per kind", CORE_FIELD),
    spot(
        Stage::Check,
        Part::Router,
        &["Concept::propose"],
        "the job's and the way's checks, then the way's plan; choosing another way is a handover plan (old way's stop, new way's start)",
        ROUTER_CONCEPT,
    ),
    spot(
        Stage::Check,
        Part::Router,
        &["Concept::handover_targets", "Concept::not_offered_notes"],
        "the ways the active one may hand the job to (both take part in handovers and can run here), and every other way named with why it is not offered",
        ROUTER_CONCEPT,
    ),
    spot(Stage::Check, Part::Job, &["Job::check"], "rules for every way", ""),
    spot(
        Stage::Plan,
        Part::Core,
        &["Way::stop", "Way::start", "Proposal::handover"],
        "a handover: the old way's stop steps (its own work off the machine), then the new way's start plan, each under its own declaration, as one plan undone newest step first",
        CORE_JOB,
    ),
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
        &["schedule::lines", "schedule::preview"],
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
        &["confirm::confirm_page"],
        "a high-impact plan from a page asks for the password again unless the login is fresh (reauth_window_minutes)",
        crate::pages::confirm::SOURCE,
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
        &["schedule::tick", "schedule::run"],
        "a due timetable line: approved, clock synced, its plan within what was approved; then applied and kept as the clock",
        SERVER_SCHEDULE,
    ),
    spot(
        Stage::Apply,
        Part::Server,
        &["apply_kept", "put_back_guard", "put_back_table", "put_back"],
        "at boot, as the user wick through the root helper, after wick-first-guard.service loaded the first guard as root: before the network, load the guard's kept table over it in every mode (the first guard stays when there is none, it will not load, or its settings cannot be used; only without_wicks_firewall takes it down), then, in apply mode, each other kept firewall table; after the network, in apply mode, plan the rest from kept settings and apply and keep what differs, as wickd at boot; a job whose settings file cannot be used is left out",
        SERVER_BOOT,
    ),
    spot(
        Stage::Apply,
        Part::Server,
        &["Lifecycle::apply", "Lifecycle::may_run", "Lifecycle::run"],
        "mode, blocking problems, age, one change at a time, the agent's rules (its own token's plans only); in apply mode a high-impact plan waits until the gatekeeper's table runs, unless without_wicks_firewall; a panic is undone from the record",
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
        Part::Server,
        &["helper::answer"],
        "on the board, the root helper (wick-helper.service) runs it: it finds the asking way in its own compiled-in list, checks the command or file against that way's declaration, journals each change first (nothing runs if it cannot), runs argument lists only",
        SERVER_HELPER,
    ),
    spot(
        Stage::Apply,
        Part::Server,
        &["content_problem", "command_problem"],
        "the root helper refuses content that would make root run something, read a file of someone's choosing or let someone in as root, read the way the program reads it, and an upgrade that names a file",
        SERVER_HELPER_CONTENT,
    ),
    spot(
        Stage::Apply,
        Part::Router,
        &["read_without_links", "write_without_links", "remove_without_links", "untrusted_link_on_the_way"],
        "wickd and the root helper read, write and remove files only through links root made in folders only root can change; a write holds its folder open, so a folder swapped for a link cannot send it elsewhere",
        ROUTER_NO_LINKS,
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
    spot(Stage::Keep, Part::Server, &["tick_forever"], "tell the lifecycle the time once a second, then run any due timetable line and sum the wrong passwords of a minute that is over; once a minute, put back what a watched job kept and the kernel lost (boot::put_back_watched: traffic shaping's queues on a new ppp0)", SERVER_MAIN),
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
/// `GET /lifecycle`: "How a change happens", every stage of a change with
/// the code that does it, drawn from [`all`] beside the parameters in use.
pub fn routes(config: &mut actix_web::web::ServiceConfig) {
    config.route("/lifecycle", actix_web::web::get().to(lifecycle_page));
}

async fn lifecycle_page(req: actix_web::HttpRequest, wick: actix_web::web::Data<crate::wick::Wick>) -> actix_web::HttpResponse {
    let shared = wick.clone();
    let body = actix_web::web::block(move || {
        let state = crate::state::page::by_stage(&shared);
        let life = shared.life();
        let parameters: Vec<_> = crate::config::PARAMETERS.iter().map(|p| (*p, shared.parameter(p))).collect();
        let screen = wick_core::screen::lifecycle_screen(&all(&life), life.stage(), &parameters);
        wick_core::Node::column(vec![screen, state])
    })
    .await;
    match body {
        Ok(body) => crate::pages::show(&wick, &req, "How a change happens", None, body).await,
        Err(_) => {
            let says = "wickd could not finish that request.";
            crate::pages::message_with(&wick, &req, actix_web::http::StatusCode::INTERNAL_SERVER_ERROR, "Not shown", says).await
        }
    }
}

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
    use crate::structure;
    use std::path::Path;

    const ROOT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/..");

    /// A file by its path: from the workspace root when `file!()` gave it
    /// (`router/server/src/…`), else from `router/` (`docs/lifecycle.md`).
    fn source(file: &str) -> String {
        let file = file.strip_prefix("router/").unwrap_or(file);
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

    /// The markers around the part of `docs/lifecycle.md` made from [`PLACES`].
    const START: &str = "<!-- stages: made by markdown() in server/src/places.rs; a test checks this part -->\n";
    const END: &str = "<!-- end of the stages -->";

    #[test]
    fn the_lifecycle_doc_matches_the_code() {
        doc_part_matches("docs/lifecycle.md", START, END, &markdown());
    }

    /// The part of a doc between two markers must be exactly `made`.
    /// `WICK_WRITE_DOCS=1 cargo test -p wickd` writes the part afresh
    /// (after a stage, a function, a file or a job's names moved); review
    /// the diff.
    fn doc_part_matches(file: &str, start: &str, end: &str, made: &str) {
        let doc = source(file);
        if std::env::var_os("WICK_WRITE_DOCS").is_some() {
            if let Some((head, rest)) = doc.split_once(start) {
                let tail = rest.split_once(end).map_or("", |(_, tail)| tail);
                let path = Path::new(ROOT).join(file);
                assert!(std::fs::write(&path, format!("{head}{start}{made}{end}{tail}")).is_ok(), "could not write {file}");
                return;
            }
        }
        let part = doc.split_once(start).and_then(|(_, rest)| rest.split_once(end)).map(|(part, _)| part.to_string());
        assert_eq!(part.as_deref(), Some(made), "{file} must hold, between its two markers, exactly:\n\n{made}");
    }

    /// The markers around the part of `docs/lifecycle.md` made from the
    /// jobs' own files.
    const JOBS_START: &str = "<!-- jobs: made by job_steps() in server/src/places.rs; a test checks this part -->\n";
    const JOBS_END: &str = "<!-- end of the jobs -->";

    /// The job-by-step table of `docs/lifecycle.md`: for each job, its ways
    /// and which function does each step, read from its own files (the
    /// second architect's record, 3.3; story CR-2), so the table cannot
    /// drift from the code.
    #[test]
    fn the_job_steps_table_matches_the_code() {
        doc_part_matches("docs/lifecycle.md", JOBS_START, JOBS_END, &job_steps());
    }

    fn job_steps() -> String {
        let sources = structure::every_source();
        let order = sources.iter().find(|s| s.path == "core/src/job.rs").map(structure::way_trait_order).unwrap_or_default();
        let mut jobs: Vec<&str> = sources.iter().filter_map(|s| s.path.strip_prefix(structure::JOBS)?.strip_suffix("/mod.rs")).collect();
        jobs.retain(|job| !job.contains('/'));
        let mut table = String::from(
            "| Job | Ways | Choose (`Job::fields`, `Job::take`) | Check (`Job::check`) | Show (`Job::page`) | Where it departs |\n|---|---|---|---|---|---|\n",
        );
        for job in jobs {
            let folder = format!("{}{job}/", structure::JOBS);
            let files: Vec<&structure::Source> = sources.iter().filter(|s| s.path.starts_with(&folder) && !s.whole_test).collect();
            table.push_str(&job_row(job, &files, &order));
        }
        table
    }

    /// Who does a step of `impl Job`: the function it hands to, or "in place".
    fn done_by(methods: &[structure::Function], name: &str) -> Option<String> {
        methods.iter().find(|f| f.name == name).map(|f| structure::hands_to(f).unwrap_or_else(|| "in place".to_string()))
    }

    fn shown(who: &Option<String>) -> String {
        match who.as_deref() {
            None => "the default".to_string(),
            Some("in place") => "in place".to_string(),
            Some(name) => format!("`{name}`"),
        }
    }

    fn job_row(job: &str, files: &[&structure::Source], order: &[String]) -> String {
        let job_methods =
            files.iter().filter(|f| f.path.ends_with("/mod.rs")).flat_map(|f| structure::impl_methods(f, "Job")).next().unwrap_or_default();
        let (fields, take, check, page) =
            (done_by(&job_methods, "fields"), done_by(&job_methods, "take"), done_by(&job_methods, "check"), done_by(&job_methods, "page"));
        let mut departs = Vec::new();
        if let Some(name) = page.as_deref().filter(|n| *n != "page" && *n != "in place") {
            departs.push(format!("the page is `{name}`"));
        }
        if let Some(name) = check.as_deref().filter(|n| *n != "check" && *n != "in place") {
            departs.push(format!("the check is `{name}`"));
        }
        let mut ways = Vec::new();
        for file in files {
            for methods in structure::impl_methods(file, "Way<").iter().filter(|m| !m.is_empty() && !m[0].test) {
                let way = file.path.rsplit('/').next().unwrap_or_default();
                ways.push(format!("`{}`", way.trim_end_matches(".rs")));
                let written: Vec<&str> = methods.iter().map(|f| f.name.as_str()).collect();
                let moved = structure::out_of_order(&written, order);
                if !moved.is_empty() {
                    departs.push(format!("`{way}`: `{}` out of the trait's order", moved.join("`, `")));
                }
            }
        }
        let departs = if departs.is_empty() { "nothing".to_string() } else { departs.join("; ") };
        let choose = format!("{}, {}", shown(&fields), shown(&take));
        format!("| {} | {} | {choose} | {} | {} | {departs} |\n", job.replace('_', "-"), ways.join(", "), shown(&check), shown(&page))
    }

    /// Every Rust file of the three parts, with its path from the root.
    fn every_source_file() -> Vec<(String, String)> {
        fn walk(folder: &Path, found: &mut Vec<(String, String)>) {
            let Ok(entries) = std::fs::read_dir(folder) else { return };
            for entry in entries.flatten() {
                let path = entry.path();
                if path.is_dir() {
                    walk(&path, found);
                } else if path.extension().is_some_and(|e| e == "rs") {
                    let name = path.strip_prefix(ROOT).unwrap_or(&path).to_string_lossy().into_owned();
                    found.push((name, std::fs::read_to_string(&path).unwrap_or_default()));
                }
            }
        }
        let mut found = Vec::new();
        for part in ["core/src", "jobs/src", "server/src"] {
            walk(&Path::new(ROOT).join(part), &mut found);
        }
        found
    }

    /// `module::function` or `Type::function`, split in two, or `None` for
    /// any other code word (a variant like `Actor::Agent`, a path, a key).
    fn named_function(code: &str) -> Option<(&str, &str)> {
        let (owner, name) = code.split_once("::")?;
        let word = |w: &str| !w.is_empty() && w.chars().all(|c| c.is_ascii_alphanumeric() || c == '_');
        let starts_small = name.chars().next().is_some_and(|c| c.is_ascii_lowercase() || c == '_');
        (word(owner) && word(name) && starts_small).then_some((owner, name))
    }

    /// Is `owner` this file's module (`guard` for `guard.rs` or
    /// `guard/mod.rs`) or a type the file defines or implements?
    fn file_has_owner(path: &str, text: &str, owner: &str) -> bool {
        if owner.starts_with(|c: char| c.is_ascii_lowercase()) {
            return path.ends_with(&format!("/{owner}.rs")) || path.ends_with(&format!("/{owner}/mod.rs"));
        }
        ["struct ", "enum ", "trait ", "impl "]
            .iter()
            .any(|kind| text.contains(&format!("{kind}{owner} ")) || text.contains(&format!("{kind}{owner}<")))
            || text.contains(&format!("for {owner} "))
    }

    /// The prose of `docs/lifecycle.md` (outside the made tables) names
    /// functions too; each must be a real function of the module or type it
    /// is written with (docs/judging CD-09: the prose once named a
    /// `Lifecycle::screen` that did not exist).
    #[test]
    fn every_function_the_lifecycle_prose_names_is_in_the_code() {
        let doc = source("docs/lifecycle.md");
        let (head, rest) = doc.split_once(START).unwrap_or((doc.as_str(), ""));
        let tail = rest.split_once(END).map_or("", |(_, tail)| tail);
        let files = every_source_file();
        let mut checked = 0;
        for prose in [head, tail] {
            for code in prose.split('`').skip(1).step_by(2) {
                let Some((owner, name)) = named_function(code.trim()) else { continue };
                let found = files.iter().any(|(path, text)| file_has_owner(path, text, owner) && has_function(text, name));
                assert!(found, "docs/lifecycle.md names `{owner}::{name}`, but no file of {owner} has fn {name}");
                checked += 1;
            }
        }
        assert!(checked >= 10, "the prose names functions; found only {checked}");
    }

    #[test]
    fn every_stage_has_a_place() {
        for stage in Stage::ALL {
            assert!(PLACES.iter().any(|s| s.stage == stage), "{stage:?}");
        }
    }
}
