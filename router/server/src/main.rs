//! wickd: the program that runs on the router.
//!
//! Start here to follow a run of the program (docs/architecture.md tells the
//! same story in prose):
//!
//! 1. [`cli`] reads the command line; `wickd password` and `wickd token`
//!    set the admin password or make an MCP token, and stop.
//! 2. [`config`] reads `wickd.json` from the settings folder.
//! 3. The state folder (journal, undo record) must be writable for apply
//!    mode; in observe mode wickd says so and goes on.
//! 4. The machine is chosen: the real one (`wick_router::linux`) or the
//!    simulated one (`wick_router::simulated`).
//! 5. [`listen`] refuses any listen address the internet could reach,
//!    asking the machine which connection holds each address.
//! 6. [`lifecycle`] starts: it undoes any change a crash left un-kept,
//!    checks what each way needs, and loads (or adopts) every job's
//!    settings.
//! 7. The web server starts with one worker by default ([`web_server`]:
//!    every limit on it is a named parameter, A147). Each new connection
//!    must come from an address that may connect at all and takes one of
//!    its address's few slots (the [`guard`]'s `Peers` and `Slots`); every
//!    request passes [`steady`] first (head limits, a time limit, a panic
//!    caught, the answer timed), then the guard, which also reads its whole
//!    body within a time limit; then [`pages`] (HTML, drawn by [`html`]), [`api`] (JSON)
//!    or [`mcp`] (agents; text drawn by [`text`]) answer, always through
//!    the lifecycle. A job's page, the API and MCP look at the job first,
//!    without holding the lifecycle ([`Wick::look_first`]), so a slow look
//!    never stops other pages. [`places`] lists where each stage of a
//!    change happens in the code, for the lifecycle page.
//! 8. Two background tasks, each asleep between its ticks: the keep tick,
//!    once a second ([`tick_forever`]), so a change nobody kept is undone
//!    on time and a due timetable line runs ([`schedule`]); and the
//!    [`health`] tick, when an armed health check or the monitor's next
//!    reading is due; when the monitor sees a drop, it has the
//!    [`auto_check`] run ([`monitor`] and [`pictures`] show both).
//!
//! The owner's own forms (password, agent tokens, signing out everywhere)
//! are in [`account`].

// A build without every add-on (the base router image) leaves the add-ons'
// code unreached, and the linker drops it: that is the point. The
// dead-code and unused-import lints are therefore judged on the `full`
// build, which the gate lints too (scripts/check.sh), where nothing may be
// unused.
#![cfg_attr(
    not(all(
        feature = "learn",
        feature = "developer",
        feature = "household",
        feature = "skins",
        feature = "ddwrt-import",
        feature = "mcp"
    )),
    allow(dead_code, unused_imports)
)]

mod account;
mod addons;
mod api;
mod app_api;
mod assets;
mod auto_check;
mod backups;
mod book;
mod boot;
mod cli;
mod concepts;
mod config;
mod dropin;
mod escape;
mod gate;
mod graphs;
mod guard;
#[cfg(test)]
mod handler_tests;
mod health;
mod helper;
mod helper_content;
mod helper_files;
mod html;
mod install;
mod lifecycle;
mod listen;
mod live;
#[cfg(test)]
mod load;
mod look;
mod mcp;
mod monitor;
mod new_end;
mod pages;
mod pictures;
mod places;
mod reading;
mod refused;
mod reset;
mod roles;
mod schedule;
mod secrets;
mod state;
mod steady;
mod steps;
#[cfg(test)]
mod structure;
mod text;
mod tls;
mod verdict;
mod views;
#[cfg(test)]
mod web_tests;
mod wick;

use std::collections::BTreeSet;
use std::net::SocketAddr;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Condvar, Mutex};

use std::time::{Duration, Instant};

use actix_web::body::MessageBody;
use actix_web::dev::{ServiceFactory, ServiceRequest, ServiceResponse};
use actix_web::{middleware, web, App, Error};
use wick_core::{Parameter, KEEP_WINDOW};
use wick_router::applier::Pending;
use wick_router::journal::{Journal, JOURNAL_KEEP_DAYS, JOURNAL_KEPT, JOURNAL_MOST, NO_PLAN};
use wick_router::layout::{self, Layout};
use wick_router::linux::{Linux, Powers};
use wick_router::machine::{bytes_from_kib, Machine, ANSWER_LIMIT, SETTINGS_FOLDER, STATE_FOLDER, TIME_LIMIT};
use wick_router::monitoring;
use wick_router::programs::wickd as wickd_program;
use wick_router::{files, registry};

use cli::{Command, MachineKind, Serve};
use config::{Config, Mode, Scope, TokenEntry};
use guard::{Guard, Limits, Slots, Token, FIRST_TOKEN, TOKEN_ID_LENGTH};
use lifecycle::{Lifecycle, Rules};
use wick::Wick;

// The lifecycle's own defaults (`lifecycle/said.rs`, which its tests use)
// are these parameters' defaults: checked when wickd is built.
const _: () = assert!(
    config::ANSWERS_KEPT_MOST.default * 1024 == crate::lifecycle::ANSWERS_KEPT_MOST as i64
        && config::SURVEY_KEPT.default * 60 == crate::lifecycle::SURVEY_KEPT.as_secs() as i64
);

/// The cards each part of wickd draws on a page that is not its own,
/// listed once (ARCH-9): the pages ask `Wick::cards`, never the part.
pub(crate) fn cards() -> wick::Cards {
    wick::Cards {
        status: |wick| {
            let mut cards = monitor::status_cards(wick);
            cards.push(steady::card(&wick.steady));
            cards
        },
        own: |wick, life, card, job, session, recent| match card {
            wick_core::WickdCard::Logins => Some(account::cards(wick, session, recent)),
            wick_core::WickdCard::BackupFiles => Some(backups::card(life, job, wick.now())),
            wick_core::WickdCard::NewTunnelEnd => Some(new_end::card(life, job, wick.now())),
            _ => None,
        },
    }
}

/// Where wickd listens when nothing else is said.
const DEFAULT_LISTEN: &str = "127.0.0.1:8088";

/// How often the keep deadline is checked: its resolution.
const TICK: Duration = Duration::from_secs(1);

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let outcome = match cli::parse(&args) {
        Ok(Command::Help) => {
            print!("{}", cli::HELP);
            Ok(())
        }
        Ok(Command::Password { settings }) => set_password(&settings_folder(settings, MachineKind::Linux)),
        // `false` until `cli.rs` reads `wickd token --people` (K-1).
        Ok(Command::Token { settings, scope, name, people }) => {
            make_token(&settings_folder(settings, MachineKind::Linux), &scope, &name, people)
        }
        Ok(Command::Serve(serve)) => serve_forever(serve),
        Ok(Command::ApplyKept(serve, stage)) => apply_kept_once(serve, stage),
        Ok(Command::Check(serve)) => std::process::exit(check_once(&serve)),
        Ok(Command::Helper(options)) => helper::serve(&options),
        Ok(Command::Reset { settings, state }) => reset_everything(settings, state),
        Ok(Command::Install(wish)) => install::main(wish),
        Ok(Command::Version) => {
            println!("wickd {}", wickd_program::version());
            Ok(())
        }
        Ok(Command::Wake { mac, broadcast }) => wickd_program::wake_words(&mac, &broadcast)
            .and_then(|(mac, broadcast)| wickd_program::send_wake(mac, broadcast))
            .map(|said| print!("{said}")),
        Ok(Command::UsageSnapshot { months }) => {
            let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
            wickd_program::take_snapshot(months, now).map(|said| print!("{said}"))
        }
        Ok(Command::VerifyRelease(wish)) => verify_release(&wish),
        Ok(Command::OwnerCheckRelease(wish)) => owner_check_release(&wish),
        Ok(Command::ForAJob(words)) => wick_router::registry::run_job_command(&words).map(|said| print!("{said}")),
        Err(why) => Err(why),
    };
    if let Err(why) = outcome {
        eprintln!("wickd: {why}");
        // `wickd check` promises 2 for "could not run" to its scripts.
        std::process::exit(if args.first().is_some_and(|a| a == "check") { 2 } else { 1 });
    }
}

/// `wickd verify-release`: the check, one line when it passes. Installs
/// nothing; the package installer calls the same check first. The key is
/// always the pinned one, and the installed version and target are given.
fn verify_release(wish: &cli::VerifyRelease) -> Result<(), String> {
    use wick_router::release;
    let keys = release::trusted_keys().map_err(|why| why.to_string())?;
    let expect = release::Expect { installed: &wish.installed, allow_older: wish.allow_older, target: Some(&wish.target) };
    let said = release::verify_file(&wish.file, &wish.signature, &keys, &expect).map_err(|why| why.to_string())?;
    println!("{said}");
    Ok(())
}

/// `wickd owner-check-release`: the owner's check against a key file they
/// hold. It is not a trust decision, so it says so before and after, and it
/// exits 3 even when the signature is good: a script that tests for success
/// can never take it for a pass.
fn owner_check_release(wish: &cli::OwnerCheckRelease) -> Result<(), String> {
    use wick_router::release;
    println!("NOT A TRUST DECISION: checking against {}, not against the key this wickd trusts.", wish.key.display());
    let keys = release::read_key_file(&wish.key, false).map_err(|why| why.to_string())?;
    let expect =
        release::Expect { installed: wish.installed.as_deref().unwrap_or("0.0.0"), allow_older: false, target: wish.target.as_deref() };
    let said = release::verify_file(&wish.file, &wish.signature, &keys, &expect).map_err(|why| why.to_string())?;
    println!("{said}");
    println!("NOT A TRUST DECISION: the signature matches that key file. Nothing was installed or approved.");
    std::process::exit(3);
}

fn settings_folder(given: Option<PathBuf>, machine: MachineKind) -> PathBuf {
    match (given, machine) {
        (Some(folder), _) => folder,
        (None, MachineKind::Linux) => PathBuf::from(SETTINGS_FOLDER),
        (None, MachineKind::Simulated) => std::env::temp_dir().join("wickd-simulated"),
    }
}

fn set_password(folder: &Path) -> Result<(), String> {
    let password = secrets::ask("New admin password (at least 15 characters): ")?;
    if let Some(problem) = secrets::password_problem(&password) {
        return Err(problem);
    }
    if secrets::ask("The same password again: ")? != password {
        return Err("The two passwords were not the same; nothing was changed.".into());
    }
    let path = config::set_key(folder, "admin_password_hash", serde_json::Value::String(secrets::hash(&password)?))?;
    println!("The admin password's hash is saved in {}. Restart wickd to use it.", path.display());
    Ok(())
}

/// `wickd reset`: say what will be erased, ask for the word, erase
/// (`reset.rs`, round-3 judging WB3-12).
fn reset_everything(settings: Option<PathBuf>, state: Option<PathBuf>) -> Result<(), String> {
    let settings = settings_folder(settings, MachineKind::Linux);
    let state = state.or_else(|| Config::load(&settings).ok().and_then(|c| c.state)).unwrap_or_else(|| PathBuf::from(STATE_FOLDER));
    eprintln!(
        "This erases wick's own stores in {} and {}: the admin password, the agents' tokens, every job's settings, the kept firewall tables, the journal and its key, the backups, the usage history and the TLS key. Stop wickd first.\n{}",
        settings.display(),
        state.display(),
        reset::STAYS
    );
    eprint!("Type {} to go on: ", reset::SAY_YES);
    let mut answer = String::new();
    std::io::stdin().read_line(&mut answer).map_err(|e| format!("Could not read the answer: {e}."))?;
    if answer.trim() != reset::SAY_YES {
        return Err("Nothing was erased.".into());
    }
    for line in reset::erase(&settings, &state)? {
        println!("{line}");
    }
    println!("Done. The next start of wickd is a first start: set the password again with wickd password.");
    Ok(())
}

/// Add a named token to `wickd.json` (the Admin access page does the same
/// while wickd runs). `people`: the token may see who is at home, the
/// device list and each device's usage (`people_tokens`; A99, D-10).
fn make_token(folder: &Path, scope: &str, name: &str, people: bool) -> Result<(), String> {
    if let Some(problem) = config::token_name_problem(name) {
        return Err(problem);
    }
    let scope = Scope::from_word(scope).ok_or("The scope is read, plan or apply.")?;
    let mut tokens = Config::load(folder)?.mcp_tokens;
    if tokens.iter().any(|t| t.name == name) {
        return Err(format!("There is already a token called {name}; revoke it on the Admin access page, or choose another name."));
    }
    let token = secrets::token()?;
    let id = token.get(..TOKEN_ID_LENGTH).unwrap_or_default().to_string();
    let created = wick_router::journal::utc_timestamp(std::time::SystemTime::now());
    tokens.push(TokenEntry { name: name.to_string(), id, hash: secrets::hash(&token)?, scope, created });
    let value = serde_json::to_value(&tokens).map_err(|e| format!("Could not write the tokens: {e}."))?;
    let path = config::set_key(folder, "mcp_tokens", value)?;
    if people {
        let mut granted = Config::load(folder)?.people_tokens;
        granted.retain(|n| n != name);
        granted.push(name.to_string());
        config::set_key(folder, "people_tokens", serde_json::json!(granted))?;
        println!("It may see who is at home: the device list and each device's usage.");
    }
    println!("New MCP token {name} (scope {}; shown only now; only its hash is kept in {}):\n{token}", scope.word(), path.display());
    println!("Agents send it as: Authorization: Bearer <token>. Restart wickd to use it.");
    Ok(())
}

/// What both `wickd` and `wickd apply-kept` start from: the settings
/// folder, wickd.json, and the lifecycle (which undoes an un-kept change
/// from before a stop, and adopts settings for jobs that have none).
struct Started {
    settings: PathBuf,
    state: PathBuf,
    mode: Mode,
    config: Config,
    life: Lifecycle,
    /// What every page tells the owner about the settings files: a
    /// skipped layout file, a tuning key in the wrong place. (badge, words)
    warnings: Vec<(String, String)>,
}

/// How the lifecycle starts: to serve (a settings file that cannot be read
/// stops wickd), or at boot (that job alone is left out).
#[derive(Clone, Copy, PartialEq, Eq)]
enum For {
    Serving,
    Boot,
}

/// What start-up reads before the slow part: the settings folder,
/// `wickd.json`, the mode, the state folder and the machine. Cheap: no job
/// looks yet, so `wickd` can open its listeners right after it (BD-06).
struct Prepared {
    settings: PathBuf,
    state: PathBuf,
    mode: Mode,
    config: Config,
    machine: Box<dyn Machine>,
}

fn prepare(serve: &Serve, purpose: For) -> Result<Prepared, String> {
    let settings = settings_folder(serve.settings.clone(), serve.machine);
    let config = Config::load(&settings)?;
    let mode = match serve.mode.as_deref() {
        Some("apply") => Mode::Apply,
        Some(_) => Mode::Observe,
        None => config.mode,
    };
    let state = config.state.clone().unwrap_or_else(|| match serve.machine {
        MachineKind::Linux => PathBuf::from(STATE_FOLDER),
        MachineKind::Simulated => settings.join("state"),
    });
    let only_looking = matches!(purpose, For::Serving) && mode == Mode::Observe;
    if let Some(notice) = folders_problem(serve.machine, only_looking, &settings, &state)? {
        eprintln!("wickd: {notice}");
    }
    if let Some(warning) = state_folder_problem(mode, &state)? {
        eprintln!("wickd: {warning}");
    }
    let seconds = |p: &Parameter| Duration::from_secs(config.get(p).unsigned_abs());
    let machine: Box<dyn Machine> = match serve.machine {
        MachineKind::Linux => {
            let powers = serve.helper.clone().or_else(|| config.helper.clone()).map_or(Powers::Own, Powers::Helper);
            Box::new(Linux::new(powers, seconds(&TIME_LIMIT), bytes_from_kib(config.get(&ANSWER_LIMIT))))
        }
        MachineKind::Simulated => simulated_machine(&settings)?,
    };
    Ok(Prepared { settings, state, mode, config, machine })
}

fn start(serve: &Serve, purpose: For) -> Result<Started, String> {
    start_prepared(prepare(serve, purpose)?, purpose)
}

/// The slow part of start-up: the lifecycle undoes an un-kept change, probes
/// every way's needs, and loads every job's settings, or, for a job with
/// no settings file yet (the first start), looks at the machine to adopt
/// what runs. Those adopting looks are what took 5.9 s on the board (BD-06).
fn start_prepared(prepared: Prepared, purpose: For) -> Result<Started, String> {
    let Prepared { settings, state, mode, config, machine } = prepared;
    let get = |p: &Parameter| config.get(p);
    let seconds = |p: &Parameter| Duration::from_secs(get(p).unsigned_abs());
    let count = |p: &Parameter| usize::try_from(get(p)).unwrap_or(usize::MAX);
    let answer_limit = bytes_from_kib(get(&ANSWER_LIMIT));
    let (layouts, layout_warnings) = load_layouts(&settings)?;
    for warning in &layout_warnings {
        eprintln!("wickd: {}", warning.says());
    }
    let rules = Rules {
        mode,
        keep_window: seconds(&KEEP_WINDOW),
        plan_lifetime: seconds(&config::PLAN_LIFETIME) * 60,
        most_plans: count(&config::MOST_PLANS),
        look_cache: seconds(&config::LOOK_CACHE),
        agent_autonomy: config.mcp_autonomy,
        agent_pause: seconds(&config::AGENT_PAUSE),
        without_wicks_firewall: config.without_wicks_firewall,
        answers_kept_most: bytes_from_kib(get(&config::ANSWERS_KEPT_MOST)),
        survey_kept: seconds(&config::SURVEY_KEPT) * 60,
    };
    let journal = open_journal(&state, &get)?;
    let half_written = remove_half_written(&[&settings, &state]);
    let pending = Pending::in_file(state.join("pending-apply.json"), answer_limit);
    let mut life = match purpose {
        For::Serving => Lifecycle::start(machine, settings.clone(), journal, pending, layouts, rules)?,
        For::Boot => Lifecycle::start_at_boot(machine, settings.clone(), journal, pending, layouts, rules)?,
    };
    life.keep_approvals_in(state.join("schedule-approvals.json"), crate::schedule::lines);
    for said in &half_written {
        life.note(said);
    }
    for warning in layout_warnings.iter().map(layout::FileNote::says).chain(config.misplaced.iter().map(String::as_str)) {
        life.note(warning);
    }
    // The badge is the note's kind, never its words (RQ-M5, RUN-20).
    let badge = |note: &layout::FileNote| match note {
        layout::FileNote::Skipped(_) => "layout skipped",
        layout::FileNote::Replaces(_) => "layout file",
    };
    let warnings = layout_warnings.iter().map(|w| (badge(w).to_string(), w.says().to_string()));
    let warnings = warnings.chain(config.misplaced.iter().map(|w| ("settings file".to_string(), w.clone()))).collect();
    Ok(Started { settings, state, mode, config, life, warnings })
}

/// What a write that was cut short (a power cut between writing a file and
/// renaming it into place, `no_links::write_without_links`) leaves behind.
use wick_router::no_links::HALF_WRITTEN;

/// Remove the half-written files in `folders` (not their subfolders): the
/// finished file beside each is what wickd uses, and nothing else would
/// ever remove them (RUN-11). A sentence for the journal about each.
fn remove_half_written(folders: &[&Path]) -> Vec<String> {
    let mut said = Vec::new();
    for folder in folders {
        let Ok(entries) = std::fs::read_dir(folder) else { continue };
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().into_owned();
            if !name.ends_with(HALF_WRITTEN) || !entry.file_type().is_ok_and(|t| t.is_file()) {
                continue;
            }
            said.push(match std::fs::remove_file(entry.path()) {
                Ok(()) => format!("removed {name}, a file a write cut short left behind (the finished file beside it is the one in use)"),
                Err(why) => format!("could not remove {name}, a file a write cut short left behind ({why})"),
            });
        }
    }
    said
}

/// The journal in the state folder, its lines chained with the journal's
/// key (`secrets::journal_key`). When the key is new, lines written before
/// it (chained without a key) are put aside as `journal.before-key.log*`
/// and kept, and a fresh chain starts: the System page checks the keyed
/// chain only. If the key cannot be kept (a state folder wickd cannot
/// write, observe mode only), this run uses a key of its own.
fn open_journal(state: &Path, get: &dyn Fn(&Parameter) -> i64) -> Result<Journal, String> {
    let path = state.join("journal.log");
    let key = match secrets::journal_key(state) {
        Ok((key, made_now)) => {
            if made_now {
                put_aside_unkeyed(&path);
            }
            key
        }
        Err(why) => {
            eprintln!("wickd: the journal's key cannot be kept ({why}); this run chains its lines with a key of its own.");
            let mut key = [0u8; 32];
            key.copy_from_slice(&secrets::random_bytes(32)?);
            key
        }
    };
    let most = u64::try_from(bytes_from_kib(get(&JOURNAL_MOST))).unwrap_or(u64::MAX);
    let kept = u32::try_from(get(&JOURNAL_KEPT)).unwrap_or(1);
    Ok(Journal::in_file(path, most, kept).keeping_files_for(get(&JOURNAL_KEEP_DAYS).unsigned_abs()).with_chain(secrets::keyed_chain(key)))
}

/// Rename `journal.log` and its put-aside files to `journal.before-key.log*`.
fn put_aside_unkeyed(path: &Path) {
    let Some(folder) = path.parent() else { return };
    let Ok(entries) = std::fs::read_dir(folder) else { return };
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        if let Some(rest) = name.strip_prefix("journal.log") {
            let _ = std::fs::rename(entry.path(), folder.join(format!("journal.before-key.log{rest}")));
        }
    }
}

/// The simulated machine, when this wickd was built with it: everywhere
/// but the board's static build (`aarch64-unknown-linux-musl`), unless
/// that build asks for it with `--features simulated` (docs/judging
/// WB2-16). The board binary then holds no recorded fixtures and cannot
/// start without a login (`--dev` needs the simulated machine).
#[cfg(any(feature = "simulated", not(target_env = "musl")))]
fn simulated_machine(settings: &Path) -> Result<Box<dyn Machine>, String> {
    // The showcase: the recorded board plus a little synthetic state (a
    // fixed address, answers to the diagnostics tools), each piece saying
    // so, so every page's path to a command shows from outside (BB2-04).
    // It reads `/etc/wick` from wickd's own settings folder, so a job that
    // reads wickd's files (Backup) finds the ones this wickd keeps (UI-4).
    Ok(Box::new(wick_router::simulated::Simulated::showcase().with_settings(settings)))
}

#[cfg(not(any(feature = "simulated", not(target_env = "musl"))))]
fn simulated_machine(_settings: &Path) -> Result<Box<dyn Machine>, String> {
    Err("This wickd was built for the router: it has no simulated machine (and so no --dev). Build with --features simulated for one."
        .into())
}

/// `wickd apply-kept --stage ...`: put back what the owner kept, once,
/// then exit (`boot.rs`). The kept jobs are the ones with a settings file;
/// a start at boot adopts nothing and leaves out a job whose file cannot
/// be used, so one bad file never stops the others.
fn apply_kept_once(serve: Serve, stage: boot::Stage) -> Result<(), String> {
    let kept = boot::kept_jobs(&settings_folder(serve.settings.clone(), serve.machine));
    let mut started = start(&serve, For::Boot)?;
    // The start itself may undo a change the stop left un-kept: that is
    // not a job that failed to come back.
    let undone_at_start = started.life.last_undo().cloned();
    let said = boot::apply_kept(&mut started.life, &kept, Duration::ZERO, stage);
    for line in said.lines() {
        println!("{line}");
    }
    // A change undone while putting back is read from the lifecycle's own
    // record (RQ-M5), not from the words of a line.
    let undone = started.life.last_undo().is_some_and(|last| Some(last) != undone_at_start.as_ref());
    let failed = said.not_back();
    if undone || failed > 0 {
        let undone = if undone { "a change was undone while putting back; " } else { "" };
        return Err(format!("{undone}{failed} job(s) were not put back; the journal says why."));
    }
    Ok(())
}

/// `wickd check`: run the auto check once from the command line (a script
/// or a timer), print one line per check, and exit 0 (nothing wrong
/// found), 1 (a problem found) or 2 (it could not run). It only looks: no
/// lifecycle starts, so nothing un-kept is undone and no job adopts
/// anything; each job's numbers come from a look made now
/// ([`monitoring::numbers_now`]). The running wickd's journal is not
/// written from here (one writer keeps its chain whole).
fn check_once(serve: &Serve) -> i32 {
    let prepared = match prepare(serve, For::Serving) {
        Ok(prepared) => prepared,
        Err(why) => {
            eprintln!("wickd: the auto check could not run: {why}");
            return 2;
        }
    };
    let machine = prepared.machine.as_ref();
    let numbers = |job: &str| monitoring::numbers_now(machine, &prepared.settings, job);
    let usual = |_: &str, _: &str| None;
    let inputs =
        monitoring::Inputs { machine, numbers: &numbers, usual: &usual, itself: monitoring::Itself::Outside, unix: auto_check::unix_now() };
    let report = monitoring::report(&inputs, "wickd check was run from the command line");
    println!("wick auto check, {} (UTC), on the {} machine: {}", report.at, machine.name(), report.summary());
    for line in report.lines() {
        println!("{line}");
    }
    println!("Nothing was changed.");
    report.exit_code()
}

/// `--dev` only (the simulated machine): a made-up bad stretch in the
/// monitor, so its timeline and pictures can be seen (`health.rs`). The
/// board's build has neither.
#[cfg(any(feature = "simulated", not(target_env = "musl")))]
fn pretend_for_dev(wick: &Wick) {
    health::pretend_bad_stretch(wick);
}

/// The places for connections: per address, and the last few kept for an
/// address that holds none (BB-14).
fn connection_slots(count: &dyn Fn(&wick_core::Parameter) -> usize, peers: guard::Peers) -> std::sync::Arc<Slots> {
    let (most, free) = (count(&config::MOST_CONNECTIONS), count(&config::CONNECTIONS_KEPT_FREE));
    Slots::keeping_free(count(&config::CONNECTIONS_PER_ADDRESS), peers, most, free)
}

#[cfg(not(any(feature = "simulated", not(target_env = "musl"))))]
fn pretend_for_dev(_wick: &Wick) {}

fn serve_forever(serve: Serve) -> Result<(), String> {
    // Listen first, then do the slow part of start-up (BD-06): the listen
    // rule needs only the machine's addresses, so the doors are open within
    // a moment; a browser that knocks meanwhile waits in the kernel's queue
    // and is answered (through the guard, as always) once the jobs are
    // loaded. Each step's time is said once wickd answers.
    let mut steps = StartSteps::new();
    let prepared = prepare(&serve, For::Serving)?;
    steps.done("settings and machine");
    let connections = listen::read(prepared.machine.as_ref());
    let listen = listen_addresses(&serve, &prepared.config, connections.as_ref())?;
    steps.done("addresses checked");
    let listeners = open_listeners(&listen)?;
    steps.done("doors opened (web)");
    let Started { settings, state, mode, config, mut life, warnings } = start_prepared(prepared, For::Serving)?;
    steps.done("jobs loaded");
    if let Err(why) = listen::publish_names(life.machine().as_ref(), &config.hostnames) {
        let says = format!("the names wickd answers to could not be published for name lookup ({why}); name lookup then cannot refuse a local name that takes one");
        eprintln!("wickd: {says}");
        life.note(&says);
    }
    steps.done("names published");
    let get = |p: &Parameter| config.get(p);
    let seconds = |p: &Parameter| Duration::from_secs(get(p).unsigned_abs());
    let count = |p: &Parameter| usize::try_from(get(p)).unwrap_or(usize::MAX);
    let listening =
        listen.iter().map(|a| (a.to_string(), listen::why_allowed(a.ip(), &config.home_interfaces, connections.as_ref()))).collect();
    let default_layout = config.layout.clone().filter(|id| life.layouts().iter().any(|l| &l.id == id)).unwrap_or_else(|| "simple".into());
    let (layouts, pages) = (life.layouts().to_vec(), life.concepts().iter().map(|c| c.about()).collect());
    let limits = Limits {
        idle: seconds(&config::SESSION_IDLE) * 60,
        longest: seconds(&config::SESSION_LONGEST) * 3600,
        fresh: seconds(&config::REAUTH_WINDOW) * 60,
        most_sessions: count(&config::MOST_SESSIONS),
        tries: u32::try_from(get(&config::LOGIN_TRIES)).unwrap_or(u32::MAX),
        pause: seconds(&config::LOGIN_PAUSE),
        longest_pause: seconds(&config::LOGIN_PAUSE_MOST),
        attempts_per_minute: u32::try_from(get(&config::LOGIN_ATTEMPTS_ALL)).unwrap_or(u32::MAX),
        mcp_per_minute: u32::try_from(get(&config::MCP_CALLS)).unwrap_or(u32::MAX),
        body_time: seconds(&config::BODY_TIMEOUT),
        body_most: bytes_from_kib(get(&config::REQUEST_LIMIT)),
    };
    let journal = life.journal();
    let peers = listen::peers(life.machine().as_ref(), &listen);
    let served = if config.tls.wanted(&listen) {
        let given = tls::given(&config.tls_certificate, &config.tls_key)?;
        let served = tls::served(&state, given, &listen, &config.hostnames)?;
        guard::serve_over_tls();
        let _ = journal.note(NO_PLAN, &format!("wickd serves over TLS with {}, SHA-256 fingerprint {}", served.source, served.fingerprint));
        Some(served)
    } else {
        None
    };
    steps.done("TLS (web)");
    let guard = Guard::new(&listen, &config.hostnames, config.admin_password_hash.clone(), tokens(&config), serve.dev, limits)?
        .over_tls(served.is_some())
        .with_journal(journal.clone());
    let steady = Arc::new(steady::Steady::new(&config.tuning));
    steady::watch_panics(Some((journal.clone(), Arc::clone(&steady))));
    let machine = life.machine();
    let wick = web::Data::new(Wick {
        life: Mutex::new(life),
        guard: Arc::new(guard),
        started: Instant::now(),
        css: html::stylesheet(),
        default_layout,
        tuning: config.tuning.clone(),
        settings: settings.clone(),
        app_folder: config.app.clone().unwrap_or_else(|| PathBuf::from(app_api::APP_FOLDER)),
        listening,
        health: health::new_monitor(),
        checks: Mutex::new(auto_check::Reports::default()),
        clock: Mutex::new(schedule::Runner::default()),
        journal,
        looking: Mutex::new(BTreeSet::new()),
        look_done: Condvar::new(),
        layouts,
        pages,
        wrong_passwords: Mutex::new(wick::logins::WrongPasswords::default()),
        warnings,
        graphs: Mutex::new(wick::speeds::Readings::default()),
        machine,
        steady,
        cards: cards(),
    });
    serve.dev.then(|| pretend_for_dev(&wick));
    steps.done("guard, stylesheet, panic watch (web)");
    // The owner's layout files checked against the jobs as loaded: in the
    // log once, as well as on the status page (round-3 UI3-08).
    {
        let mut life = wick.life();
        for mistake in pages::layout_mistakes_found(&wick, &mut life) {
            eprintln!("wickd: layout: {mistake}");
            life.note(&format!("layout: {mistake}"));
        }
    }
    steps.done("layout files checked");
    let web = WebLimits::from(&config.tuning);
    let slots = connection_slots(&count, peers);
    let tls = served.as_ref().map(|s| s.config.clone());
    actix_web::rt::System::new().block_on(async move {
        actix_web::rt::spawn(tick_forever(wick.clone()));
        actix_web::rt::spawn(health::health_forever(wick.clone()));
        actix_web::rt::spawn(adopt_in_background(wick.clone()));
        let server = match web_server(wick.clone(), &web, slots, listen.iter().copied().zip(listeners).collect(), tls) {
            Ok(server) => server,
            Err(why) => {
                wick.note(&format!("wickd stopped: {why}"));
                return Err(why);
            }
        };
        steps.done("web server started (web)");
        announce(&serve, &settings, &state, &listen, mode, &config, served.as_ref());
        let said = steps.said();
        eprintln!("wickd: started in {said}");
        wick.note(&format!("wickd started in {said}"));
        server.await.map_err(|e| format!("The web server stopped: {e}."))
    })
}

/// How long each step of start-up took, said once wickd answers (BD-06).
/// The steps marked "(web)" are the web layer's.
struct StartSteps {
    began: Instant,
    last: Instant,
    steps: Vec<(&'static str, Duration)>,
}

impl StartSteps {
    fn new() -> StartSteps {
        let now = Instant::now();
        StartSteps { began: now, last: now, steps: Vec::new() }
    }

    /// The step called `name` ended now.
    fn done(&mut self, name: &'static str) {
        let now = Instant::now();
        self.steps.push((name, now.duration_since(self.last)));
        self.last = now;
    }

    /// "123.4 ms (settings and machine 1.2 ms, ...)".
    fn said(&self) -> String {
        let ms = |d: Duration| format!("{:.1} ms", d.as_secs_f64() * 1000.0);
        let each: Vec<String> = self.steps.iter().map(|(name, took)| format!("{name} {}", ms(*took))).collect();
        format!("{} ({})", ms(self.last.duration_since(self.began)), each.join(", "))
    }
}

/// The web server's own limits, each a named parameter (`config.rs`, A147).
#[derive(Clone, Copy, Debug)]
struct WebLimits {
    /// The largest form post or MCP request (`request_limit_kib`).
    request_limit: usize,
    /// Threads answering requests (`workers`).
    workers: usize,
    /// Connections each worker serves at once (`most_connections`).
    most_connections: usize,
    /// Time to send a request's first line and headers (`request_timeout_seconds`).
    request_timeout: Duration,
    /// Time a closing connection may take (`disconnect_timeout_seconds`).
    disconnect_timeout: Duration,
    /// How long an idle connection is kept (`keep_alive_seconds`).
    keep_alive: Duration,
    /// How long answers in flight may take to finish when wickd stops
    /// (`stop_wait_seconds`).
    stop_wait: Duration,
    /// Threads for slow work, per worker (`blocking_threads`).
    blocking_threads: usize,
}

impl WebLimits {
    fn from(tuning: &wick_core::Tuning) -> WebLimits {
        let seconds = |p: &Parameter| Duration::from_secs(tuning.get(p).unsigned_abs());
        let count = |p: &Parameter| usize::try_from(tuning.get(p)).unwrap_or(1).max(1);
        WebLimits {
            request_limit: bytes_from_kib(tuning.get(&config::REQUEST_LIMIT)),
            workers: count(&config::WORKERS),
            most_connections: count(&config::MOST_CONNECTIONS),
            request_timeout: seconds(&config::REQUEST_TIMEOUT),
            disconnect_timeout: seconds(&config::DISCONNECT_TIMEOUT),
            keep_alive: seconds(&config::KEEP_ALIVE),
            stop_wait: seconds(&config::STOP_WAIT),
            blocking_threads: count(&config::BLOCKING_THREADS),
        }
    }
}

/// Build one listener's HTTP service: wickd's app, the connection limits,
/// and `on_connect` (the slots and the web layer's watch), over connections
/// of the type `$io`. A macro, since the two kinds of connection (plain and
/// TLS) give the service two types.
macro_rules! http_service {
    ($io:ty, $shared:expr, $limits:expr, $slots:expr, $counted:expr, $address:expr) => {{
        let (slots, counted, request_limit) = (Arc::clone(&$slots), Arc::clone(&$counted), $limits.request_limit);
        steady::watch_worker(&$shared.steady);
        actix_http::HttpService::<$io, _, _, _, _>::build()
            .keep_alive($limits.keep_alive)
            .client_request_timeout($limits.request_timeout)
            .client_disconnect_timeout($limits.disconnect_timeout)
            .local_addr($address)
            .on_connect_ext(move |io: &$io, extensions: &mut actix_web::dev::Extensions| connected(io, extensions, &slots, &counted))
            .finish(actix_service::map_config(
                actix_service::IntoServiceFactory::into_factory(app($shared.clone(), request_limit))
                    .map_err(|error: Error| error.error_response()),
                |_| actix_web::dev::AppConfig::default(),
            ))
    }};
}

/// A new connection: its place among the slots, or closed at once; then the
/// web layer's watch of it.
fn connected(io: &dyn std::any::Any, extensions: &mut actix_web::dev::Extensions, slots: &Arc<Slots>, counted: &Arc<steady::Steady>) {
    slots.on_connect(io, extensions);
    if extensions.contains::<guard::Slot>() {
        steady::on_connect(io, extensions, counted);
    } else {
        counted.closed_at_once();
    }
}

/// The web server, built with every limit, on listeners already open:
/// running once awaited, stopped through its handle (SIGTERM stops it
/// gracefully: no new connections, answers in flight get `stop_wait`).
/// A connection is closed as it opens when its address may not connect or
/// holds too many already (`Slots`), and counted. Every connection is read
/// through a pacer of its own (`reading.rs`, RUN-21), plain or under TLS.
/// The tests build the very same server (`web_tests.rs`).
fn web_server(
    wick: web::Data<Wick>,
    limits: &WebLimits,
    slots: Arc<Slots>,
    listeners: Vec<(SocketAddr, std::net::TcpListener)>,
    tls: Option<rustls::ServerConfig>,
) -> Result<actix_web::dev::Server, String> {
    use actix_service::ServiceFactoryExt as _;
    use actix_web::rt::net::TcpStream;
    use reading::Paced;
    let counted = Arc::clone(&wick.steady);
    let mut builder = actix_web::dev::Server::build()
        .workers(limits.workers)
        .max_concurrent_connections(limits.most_connections)
        .shutdown_timeout(limits.stop_wait.as_secs())
        .worker_max_blocking_threads(limits.blocking_threads);
    for (address, listener) in listeners {
        let (shared, limits, slots, counted) = (wick.clone(), *limits, Arc::clone(&slots), Arc::clone(&counted));
        let name = format!("wickd-{address}");
        builder = match &tls {
            None => builder.listen(name, listener, move || {
                let peer = |io: TcpStream| async move {
                    let from = io.peer_addr().ok();
                    Ok::<_, actix_http::error::DispatchError>((Paced::new(io), actix_http::Protocol::Http1, from))
                };
                actix_service::fn_service(peer).and_then(http_service!(Paced<TcpStream>, shared, limits, slots, counted, address))
            }),
            Some(config) => {
                let mut config = config.clone();
                config.alpn_protocols.insert(0, b"http/1.1".to_vec());
                builder.listen(name, listener, move || {
                    // The pacer reads above TLS (B6): it counts what the web
                    // server is handed, not TLS records, whose framing would
                    // eat a body's allowance and leave its record half read.
                    type Tls = Paced<actix_tls::accept::rustls_0_23::TlsStream<TcpStream>>;
                    type Failed = actix_tls::accept::TlsError<std::io::Error, actix_http::error::DispatchError>;
                    let accept = actix_tls::accept::rustls_0_23::Acceptor::new(config.clone()).map_err(|e| e.into_service_error());
                    let peer = |io: actix_tls::accept::rustls_0_23::TlsStream<TcpStream>| async move {
                        let from = (*io).get_ref().0.peer_addr().ok();
                        Ok::<_, Failed>((Paced::new(io), actix_http::Protocol::Http1, from))
                    };
                    let service = http_service!(Tls, shared, limits, slots, counted, address).map_err(actix_tls::accept::TlsError::Service);
                    accept.and_then(actix_service::fn_service(peer)).and_then(service)
                })
            }
        }
        .map_err(|e| format!("Could not listen on {address}: {e}."))?;
    }
    Ok(builder.run())
}

/// The add-ons built into this binary (`addons.rs`), in the nav's order.
const ADDONS: &[addons::AddOn] = &[
    #[cfg(feature = "learn")]
    views::LEARN,
    #[cfg(feature = "household")]
    views::HOUSEHOLD,
    #[cfg(feature = "developer")]
    views::DEVELOPER,
    #[cfg(feature = "skins")]
    look::SKINS_ADDON,
    #[cfg(feature = "ddwrt-import")]
    dropin::ADDON,
    #[cfg(feature = "mcp")]
    mcp::ADDON,
];

/// Every route, behind the guard (and, for a job's page, a look outside the
/// lifecycle first), all inside [`steady::steady`]: the web server serves
/// this app, and the handler tests (`handler_tests.rs`) call the very same
/// one.
fn app(
    wick: web::Data<Wick>,
    request_limit: usize,
) -> App<impl ServiceFactory<ServiceRequest, Config = (), Response = ServiceResponse<impl MessageBody>, Error = Error, InitError = ()>> {
    assets::keep_version(steady::files_version);
    App::new()
        // The guard, the web layer and the journal handle, as the app's own
        // data: the gate and the web layer reach them without `Wick`.
        .app_data(web::Data::from(Arc::clone(&wick.guard)))
        .app_data(web::Data::from(Arc::clone(&wick.steady)))
        .app_data(web::Data::new(wick.journal.clone()))
        .app_data(wick)
        .app_data(web::FormConfig::default().limit(request_limit))
        .app_data(web::PayloadConfig::new(request_limit))
        .wrap(middleware::from_fn(wick::look_before_job_pages))
        .wrap(middleware::from_fn(views::door))
        .wrap(middleware::from_fn(gate::gate))
        .wrap(middleware::from_fn(steady::steady))
        .configure(app_api::routes)
        .configure(pages::routes)
        .configure(account::routes)
        .configure(backups::routes)
        .configure(new_end::routes)
        .configure(graphs::routes)
        .configure(live::routes)
        .configure(views::routes)
        .configure(monitor::routes)
        .configure(api::routes)
        .configure(steady::routes)
        .configure(|config| addons::routes(config, ADDONS))
        .default_service(web::to(pages::nothing_here))
}

/// On a first start, adopt every job that has no settings file yet, one
/// job per turn of the lock, once wickd listens (BD-06): a page asked for
/// meanwhile adopts its own job at once and waits for one other at most.
async fn adopt_in_background(wick: web::Data<Wick>) {
    let started = std::time::Instant::now();
    let mut adopted = 0;
    loop {
        let wick = wick.clone();
        match web::block(move || wick.life().adopt_one()).await {
            Ok(true) => adopted += 1,
            _ => break,
        }
    }
    if adopted > 0 {
        wick.note(&format!("first start: {adopted} jobs adopted from the machine in the background in {:?}", started.elapsed()));
    }
}

/// Tell the lifecycle the time once a second, so a change nobody kept is
/// undone on time, then let the schedules runner act on a due line. It runs
/// on the blocking pool: an undo or a scheduled change runs commands.
async fn tick_forever(wick: web::Data<Wick>) {
    let mut clock = actix_web::rt::time::interval(TICK);
    let mut next_watch = boot::WATCH_EVERY;
    loop {
        clock.tick().await;
        let wick = wick.clone();
        let due = next_watch;
        let watched = web::block(move || {
            let now = wick.now();
            let mut life = wick.life();
            life.tick(now);
            let mut runner = wick.clock.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
            schedule::tick(&mut life, &mut runner, now);
            drop(runner);
            // Once a minute: put back what a watched job kept and the
            // kernel lost (boot::put_back_watched).
            let watch = now >= due;
            if watch {
                boot::put_back_watched(&mut life, now);
            }
            drop(life);
            wick.wrong_password_minutes_over();
            watch.then_some(now)
        })
        .await;
        if let Ok(Some(at)) = watched {
            next_watch = at + boot::WATCH_EVERY;
        }
    }
}

/// The tokens the guard accepts: the named ones, and the one unnamed token
/// of older versions (with `mcp_scope`), listed as "first-token".
fn tokens(config: &Config) -> Vec<Token> {
    let mut tokens: Vec<Token> = config.mcp_tokens.iter().map(Token::from_entry).collect();
    if let Some(hash) = &config.mcp_token_hash {
        tokens.push(Token {
            name: FIRST_TOKEN.into(),
            id: String::new(),
            hash: hash.clone(),
            scope: config.mcp_scope,
            created: String::new(),
        });
    }
    tokens
}

/// On the router, the settings and state folders are the ones the jobs
/// keep their files in (`machine::SETTINGS_FOLDER`, `STATE_FOLDER`):
/// backups copy the settings folder, the health results and the timetable
/// live in the state folder. Moving either would split wickd's state in two
/// (docs/judging CD-02), so on the real machine apply mode and the boot
/// put-back refuse it, with why. Observe mode only looks and writes no job
/// file, so a test folder is allowed there (a read-only try-out as a normal
/// user); the returned sentence says the jobs still read their own folders.
/// The simulated machine keeps its files in memory, so any folder works.
fn folders_problem(machine: MachineKind, only_looking: bool, settings: &Path, state: &Path) -> Result<Option<String>, String> {
    if machine == MachineKind::Simulated {
        return Ok(None);
    }
    let moved = [(settings, SETTINGS_FOLDER, "settings"), (state, STATE_FOLDER, "state")];
    let Some((given, wanted, which)) = moved.iter().find(|(given, wanted, _)| *given != Path::new(wanted)) else {
        return Ok(None);
    };
    if only_looking {
        return Ok(Some(format!(
            "Observe mode with the {which} folder at {}: nothing is applied, and the jobs still read their own files in {SETTINGS_FOLDER} and {STATE_FOLDER}. Apply mode would be refused with this folder.",
            given.display()
        )));
    }
    Err(format!(
        "On the router the {which} folder is {wanted}, not {}: the jobs keep their files there (backups, health results, the timetable), so moving it would split wickd's state. Use {wanted}, observe mode, or the simulated machine.",
        given.display()
    ))
}

/// Can wickd write its journal and undo record in `state`? Apply mode needs
/// both, so it refuses to start without them; observe mode starts and the
/// returned sentence says what is missing.
fn state_folder_problem(mode: Mode, state: &Path) -> Result<Option<String>, String> {
    match (files::writable_folder(state), mode) {
        (Ok(()), _) => Ok(None),
        (Err(why), Mode::Apply) => Err(format!(
            "Apply mode needs a state folder wickd can write, for the journal and the undo record: {why} Make it writable (or set \"state\" in wickd.json), or start in observe mode."
        )),
        (Err(why), Mode::Observe) => Ok(Some(format!(
            "The journal and the undo record cannot be written: {why} Observe mode works; apply mode would be refused until the folder is writable."
        ))),
    }
}

/// Open every checked address before start-up looks at the jobs (BD-06).
/// Each socket listens at once; the web server takes them over when it
/// runs. The same address rules as before: only what `listen::check`
/// allowed.
fn open_listeners(listen: &[SocketAddr]) -> Result<Vec<std::net::TcpListener>, String> {
    listen.iter().map(|address| std::net::TcpListener::bind(address).map_err(|e| format!("Could not listen on {address}: {e}."))).collect()
}

fn listen_addresses(serve: &Serve, config: &Config, connections: Option<&listen::Connections>) -> Result<Vec<SocketAddr>, String> {
    let wanted = if !serve.listen.is_empty() {
        serve.listen.clone()
    } else if !config.listen.is_empty() {
        config.listen.clone()
    } else {
        vec![DEFAULT_LISTEN.to_string()]
    };
    wanted.iter().map(|text| listen::check(text, &config.home_interfaces, connections)).collect()
}

/// The built-in layouts, plus any `*.json` in `<settings>/layouts/`
/// (docs/judging UI-11). A file that cannot be read or does not pass the
/// layout check is skipped, with a sentence saying why: one bad file never
/// stops the admin pages. A broken built-in layout still stops wickd (that
/// is a bug in this program, not the owner's file).
fn load_layouts(settings: &Path) -> Result<(Vec<Layout>, Vec<layout::FileNote>), String> {
    let known = registry::all_ids();
    let built_in = layout::built_in(&known)?;
    let folder = settings.join("layouts");
    let mut owners = Vec::new();
    let mut unreadable = Vec::new();
    if let Ok(entries) = std::fs::read_dir(&folder) {
        let mut paths: Vec<PathBuf> = entries.flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|e| e == "json")).collect();
        paths.sort();
        for path in paths {
            let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
            match files::read_own(&path, layout::LONGEST_LAYOUT) {
                Ok(text) => owners.push((name, text.unwrap_or_default())),
                Err(why) => unreadable.push(layout::FileNote::Skipped(format!("The layout file {name} was skipped: {why}"))),
            }
        }
    }
    let (layouts, mut warnings) = layout::with_extra(built_in, &owners, &known);
    warnings.extend(unreadable);
    Ok((layouts, warnings))
}

fn announce(
    serve: &Serve,
    settings: &Path,
    state: &Path,
    listen: &[SocketAddr],
    mode: Mode,
    config: &Config,
    served: Option<&tls::Served>,
) {
    let scheme = if served.is_some() { "https" } else { "http" };
    let addresses: Vec<String> = listen.iter().map(|a| format!("{scheme}://{a}/")).collect();
    eprintln!("wickd: serving {} ({:?} mode, {:?} machine)", addresses.join(" "), mode, serve.machine);
    if let Some(served) = served {
        eprintln!("wickd: TLS with {}; SHA-256 fingerprint {}", served.source, served.fingerprint);
    }
    eprintln!("wickd: settings in {}, journal and undo record in {}", settings.display(), state.display());
    if serve.dev {
        eprintln!("wickd: DEVELOPMENT MODE: no login and no MCP token. Only with the simulated machine.");
    } else if config.admin_password_hash.is_none() {
        eprintln!("wickd: no admin password is set, so nobody can log in. Run: wickd password");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The add-on list, the features and the nav agree: each built add-on
    /// once, `addons::has` says yes to it and no to the rest, and a view is
    /// in the nav exactly when its add-on is built.
    #[test]
    fn the_addon_list_matches_the_features() {
        let names = ["learn", "developer", "household", "skins", "ddwrt-import", "mcp"];
        for name in names {
            assert_eq!(ADDONS.iter().filter(|a| a.name == name).count(), usize::from(addons::has(name)), "{name}");
        }
        assert!(ADDONS.iter().all(|a| names.contains(&a.name)));
        for view in roles::View::ALL {
            let by_list = ADDONS.iter().any(|a| a.view == Some(view));
            assert_eq!(view.built(), by_list || matches!(view, roles::View::Dashboard | roles::View::Control), "{view:?}");
        }
    }

    /// K-1: `wickd token` lets a token see who is at home only when asked.
    #[test]
    fn a_token_made_on_the_command_line_sees_who_is_at_home_only_when_asked() {
        let folder = std::env::temp_dir().join(format!("wickd-token-people-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        assert!(std::fs::create_dir_all(&folder).is_ok());
        assert_eq!(make_token(&folder, "read", "family-helper", true), Ok(()));
        assert_eq!(make_token(&folder, "read", "plain-helper", false), Ok(()));
        assert_eq!(config::people_tokens(&folder), vec!["family-helper".to_string()]);
        let _ = std::fs::remove_dir_all(&folder);
    }

    #[test]
    fn on_the_router_the_settings_and_state_folders_cannot_move() {
        let (etc, var) = (Path::new(SETTINGS_FOLDER), Path::new(STATE_FOLDER));
        assert_eq!(folders_problem(MachineKind::Linux, false, etc, var), Ok(None));
        let moved = folders_problem(MachineKind::Linux, false, Path::new("/srv/wick"), var);
        assert!(moved.is_err_and(|why| why.contains("settings folder is /etc/wick") && why.contains("split")));
        assert!(folders_problem(MachineKind::Linux, false, etc, Path::new("/srv/state")).is_err());
        assert_eq!(folders_problem(MachineKind::Simulated, false, Path::new("/tmp/x"), Path::new("/tmp/y")), Ok(None));
    }

    #[test]
    fn observe_mode_on_the_router_may_use_a_test_folder_and_says_what_that_means() {
        let var = Path::new(STATE_FOLDER);
        let notice = folders_problem(MachineKind::Linux, true, Path::new("/home/someone/wick-test"), var);
        assert!(notice.is_ok_and(|n| n.is_some_and(|n| n.contains("nothing is applied") && n.contains("Apply mode would be refused"))));
        assert_eq!(folders_problem(MachineKind::Linux, true, Path::new(SETTINGS_FOLDER), var), Ok(None));
    }

    #[test]
    fn every_file_the_jobs_keep_for_wickd_is_in_its_two_folders() {
        use wick_router::jobs::{admin_access, backup, health_checks, schedules, system};
        for path in [admin_access::wickd::WICKD_JSON, backup::SETTINGS_FOLDER, backup::RESTORED_FOLDER] {
            assert!(path.starts_with(SETTINGS_FOLDER), "{path}");
        }
        // Declarations are fixed patterns written out in full (a static
        // pattern cannot be built from a constant), so each one the backup
        // job keeps for wickd is tied to the settings folder here: each job's
        // settings file it reads by name, and the restored settings it
        // leaves for each job's own plan (docs/judging CD-02, WB2-03).
        let settings_files = backup::READS.iter().filter_map(|allow| match allow {
            wick_core::Allow::File { path } => Some(*path),
            _ => None,
        });
        for path in settings_files {
            assert!(path.starts_with(&format!("{SETTINGS_FOLDER}/")) && path.ends_with(".json"), "{path}");
        }
        let restored = backup::WRITE_RESTORED.allow;
        assert_eq!(restored, wick_core::Allow::File { path: "/etc/wick/restored/*.json" });
        assert_eq!(format!("{}/*.json", backup::RESTORED_FOLDER), format!("{SETTINGS_FOLDER}/restored/*.json"));
        let state_files = [
            system::CHANGE_JOURNAL,
            health_checks::ARMED,
            health_checks::STATE,
            schedules::TIMETABLE,
            backup::BACKUPS_FOLDER,
            backup::OPENED,
        ];
        for path in state_files {
            assert!(path.starts_with(STATE_FOLDER), "{path}");
        }
        assert_eq!(backup::settings_path("gatekeeper"), format!("{SETTINGS_FOLDER}/gatekeeper.json"));
    }

    #[test]
    fn a_bad_owner_layout_file_is_skipped_with_a_sentence_and_wickd_still_starts() {
        use std::os::unix::fs::PermissionsExt;
        let folder = std::env::temp_dir().join(format!("wickd-layouts-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        let layouts = folder.join("layouts");
        std::fs::create_dir_all(&layouts).unwrap_or_else(|e| panic!("{e}"));
        let bad = layouts.join("broken.json");
        std::fs::write(&bad, "{ not a layout").unwrap_or_else(|e| panic!("{e}"));
        let _ = std::fs::set_permissions(&bad, std::fs::Permissions::from_mode(0o600));
        let (loaded, warnings) = load_layouts(&folder).unwrap_or_else(|e| panic!("{e}"));
        let built_in = layout::built_in(&registry::all_ids()).unwrap_or_default();
        assert_eq!(loaded.len(), built_in.len(), "the built-in layouts are all there");
        assert!(
            warnings.len() == 1 && matches!(&warnings[0], layout::FileNote::Skipped(says) if says.contains("broken.json")),
            "{warnings:?}"
        );
        let _ = std::fs::remove_dir_all(&folder);
    }

    /// The simulated board, counting every look it is asked.
    struct Counting(wick_router::simulated::Simulated, std::sync::Arc<std::sync::atomic::AtomicUsize>);

    impl Machine for Counting {
        fn name(&self) -> &'static str {
            "simulated"
        }
        fn look(&self, asking: &wick_core::WayAbout, look: &wick_core::Look) -> wick_core::Answer {
            self.1.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            self.0.look(asking, look)
        }
        fn run(&self, asking: &wick_core::WayAbout, command: &wick_core::Command) -> Result<String, String> {
            self.0.run(asking, command)
        }
        fn has(&self, thing: &wick_core::Thing) -> bool {
            self.0.has(thing)
        }
    }

    /// BD-06, measured: what start-up asks the machine. The first start
    /// (no settings files) looks at every job to adopt what runs; a later
    /// start loads the files and asks nothing. The listeners open before
    /// either (`serve_forever`: `open_listeners`, then `start_prepared`).
    /// Start wickd on the simulated machine with this `wickd.json`.
    fn start_with_settings(name: &str, file: &str) -> Result<Started, String> {
        let folder = std::env::temp_dir().join(format!("wickd-start-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        std::fs::create_dir_all(&folder).map_err(|e| e.to_string())?;
        wick_router::files::write_private(&folder.join("wickd.json"), file)?;
        let config = Config::load(&folder)?;
        let machine = Box::new(wick_router::simulated::Simulated::new());
        let prepared = Prepared { settings: folder.clone(), state: folder.join("state"), mode: Mode::Observe, config, machine };
        start_prepared(prepared, For::Serving)
    }

    /// The owner's P-1 (UI-25): a known setting put at the top of
    /// wickd.json, where a page's old words said, does not stop wickd. It
    /// is taken, one journal line says so, and every page tells the owner
    /// until the file is mended.
    #[test]
    fn a_known_setting_at_the_top_of_wickd_json_is_taken_journaled_and_shown() {
        let started = start_with_settings("misplaced", "{\"reauth_window_minutes\": 1}").unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(started.config.get(&config::REAUTH_WINDOW), 1, "the value is taken");
        let shown: Vec<&String> = started.warnings.iter().map(|(_, says)| says).collect();
        assert!(shown.len() == 1 && shown[0].contains("\"tuning\""), "the owner is told where it goes: {shown:?}");
        assert!(started.life.recent(20).iter().any(|line| line.contains("reauth_window_minutes")), "and the journal");
    }

    /// When "tuning" sets it too, "tuning" wins, and the warning says so.
    #[test]
    fn a_setting_both_at_the_top_and_under_tuning_takes_tunings() {
        let file = "{\"reauth_window_minutes\": 1, \"tuning\": {\"reauth_window_minutes\": 7}}";
        let started = start_with_settings("both", file).unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(started.config.get(&config::REAUTH_WINDOW), 7);
        assert!(started.warnings.iter().any(|(_, says)| says.contains("7")), "{:?}", started.warnings);
    }

    /// A key wickd does not know still stops the start, with its name.
    #[test]
    fn an_unknown_key_at_the_top_still_stops_the_start() {
        let refused = start_with_settings("unknown", "{\"reauth_window\": 1}").err().unwrap_or_default();
        assert!(refused.contains("reauth_window"), "{refused}");
    }

    #[test]
    fn only_the_first_start_looks_at_the_machine_and_the_listeners_open_before_it() {
        let folder = std::env::temp_dir().join(format!("wickd-start-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        std::fs::create_dir_all(&folder).unwrap_or_else(|e| panic!("{e}"));
        let count = |looks: &std::sync::Arc<std::sync::atomic::AtomicUsize>| looks.load(std::sync::atomic::Ordering::Relaxed);
        // (jobs, looks before serving, its time, looks to adopt the rest in
        // the background, their time)
        let start_once = || {
            let looks = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
            let machine = Box::new(Counting(wick_router::simulated::Simulated::new(), looks.clone()));
            let config = Config::load(&folder).unwrap_or_else(|e| panic!("{e}"));
            let prepared = Prepared { settings: folder.clone(), state: folder.join("state"), mode: Mode::Observe, config, machine };
            let started = std::time::Instant::now();
            let mut life = start_prepared(prepared, For::Serving).map(|s| s.life).unwrap_or_else(|e| panic!("{e}"));
            let (before, took) = (count(&looks), started.elapsed());
            let waiting = life.waiting_to_adopt();
            if waiting > 0 {
                // A page asked for first adopts its own job at once.
                life.look("wireless-network", Duration::ZERO);
                assert_eq!(life.waiting_to_adopt(), waiting - 1);
            }
            let background = std::time::Instant::now();
            while life.adopt_one() {}
            (life.concepts().len(), before, took, count(&looks) - before, background.elapsed())
        };
        let (jobs, first, first_took, adopting, adopting_took) = start_once();
        let (_, later, later_took, again, _) = start_once();
        eprintln!(
            "start-up: first start {first} looks before serving ({first_took:?} on the simulated board), then {adopting} looks to adopt every job ({adopting_took:?}, after listening); later starts {later} looks ({later_took:?})"
        );
        assert_eq!(jobs, registry::built().len());
        assert_eq!(first, 0, "the first start asks the machine nothing before it serves (BD-06)");
        assert!(adopting >= jobs, "every job is adopted once wickd listens: {adopting} looks");
        assert_eq!((later, again), (0, 0), "with every settings file in place, start-up asks the machine nothing");
        let listener = open_listeners(&["127.0.0.1:0".parse().unwrap_or_else(|e| panic!("{e}"))]).unwrap_or_else(|e| panic!("{e}"));
        assert!(listener[0].local_addr().is_ok(), "a listener is open before start_prepared runs");
        let _ = std::fs::remove_dir_all(&folder);
    }

    /// RUN-11: a power cut between a settings write and its rename leaves
    /// `<file>.wick-new`; the next start removes it and says so.
    #[test]
    fn a_start_removes_half_written_files_and_journals_each() {
        let folder = std::env::temp_dir().join(format!("wickd-half-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        let state = folder.join("state");
        std::fs::create_dir_all(&state).unwrap_or_else(|e| panic!("{e}"));
        std::fs::write(folder.join("time-server.json.wick-new"), "{\"way\":\"chr").unwrap_or_else(|e| panic!("{e}"));
        std::fs::write(state.join("pending-apply.json.wick-new"), "{").unwrap_or_else(|e| panic!("{e}"));
        std::fs::write(folder.join("notes.wick-new.txt"), "the owner's own").unwrap_or_else(|e| panic!("{e}"));
        let config = Config::load(&folder).unwrap_or_else(|e| panic!("{e}"));
        let machine = Box::new(wick_router::simulated::Simulated::new());
        let prepared = Prepared { settings: folder.clone(), state: state.clone(), mode: Mode::Observe, config, machine };
        let life = start_prepared(prepared, For::Serving).map(|s| s.life).unwrap_or_else(|e| panic!("{e}"));
        assert!(!folder.join("time-server.json.wick-new").exists() && !state.join("pending-apply.json.wick-new").exists());
        assert!(folder.join("notes.wick-new.txt").exists(), "only wickd's own half-written files");
        let said = life.recent(50).join("\n");
        assert!(said.contains("time-server.json.wick-new") && said.contains("pending-apply.json.wick-new"), "{said}");
        let _ = std::fs::remove_dir_all(&folder);
    }

    #[test]
    fn apply_mode_refuses_to_start_without_a_writable_state_folder() {
        let folder = std::env::temp_dir().join(format!("wickd-state-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        assert_eq!(state_folder_problem(Mode::Apply, &folder), Ok(None));
        let blocked = Path::new("/nonexistent-wick-root/state");
        assert!(state_folder_problem(Mode::Apply, blocked).is_err_and(|e| e.contains("Apply mode needs a state folder")));
        assert!(state_folder_problem(Mode::Observe, blocked).is_ok_and(|w| w.is_some_and(|w| w.contains("Observe mode works"))));
        let _ = std::fs::remove_dir_all(&folder);
    }
}
