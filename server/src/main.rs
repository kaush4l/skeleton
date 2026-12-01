//! wickd: the program that runs on the router.
//!
//! Start here to follow a run of the program (docs/architecture.md tells the
//! same story in prose):
//!
//! 1. [`cli`] reads the command line; `wickd password` and `wickd token`
//!    set the admin password or make an MCP token, and stop.
//! 2. [`config`] reads `wickd.json` from the settings folder.
//! 3. [`listen`] refuses any listen address the internet could reach.
//! 4. The machine is chosen: the real one (`wick_router::linux`) or the
//!    simulated one (`wick_router::simulated`).
//! 5. [`lifecycle`] starts: it undoes any change a crash left un-kept,
//!    checks what each way needs, and loads (or adopts) every job's
//!    settings.
//! 6. The web server starts with one worker by default. Every request
//!    passes the [`guard`] first; then [`pages`] (HTML, drawn by [`html`]),
//!    [`api`] (JSON) or [`mcp`] (agents; text drawn by [`text`]) answer,
//!    always through the lifecycle.
//! 7. One background task ticks once a second, so a change nobody kept is
//!    undone on time.

mod api;
mod cli;
mod config;
mod guard;
mod html;
mod lifecycle;
mod listen;
mod mcp;
mod pages;
mod secrets;
mod text;

use std::net::SocketAddr;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard};
use std::time::{Duration, Instant};

use actix_web::{middleware, web, App, HttpServer};
use wick_core::screen::{Phase, Place};
use wick_core::{Parameter, KEEP_WINDOW};
use wick_router::applier::Pending;
use wick_router::journal::Journal;
use wick_router::layout::{self, Layout};
use wick_router::linux::Linux;
use wick_router::machine::{bytes_from_kib, Machine, ANSWER_LIMIT, TIME_LIMIT};
use wick_router::simulated::Simulated;
use wick_router::{files, registry};

use cli::{Command, MachineKind, Serve};
use config::{Config, Mode, Scope};
use guard::{Guard, Limits};
use lifecycle::{Lifecycle, Rules};

/// Everything a request handler can reach.
pub struct Wick {
    life: Mutex<Lifecycle>,
    guard: Guard,
    started: Instant,
    css: String,
    default_layout: String,
    agent_scope: Scope,
    tuning: wick_core::Tuning,
}

impl Wick {
    /// Time since wickd started: the clock the keep deadline runs on
    /// (monotonic, so a wall-clock jump cannot cut or stretch it).
    fn now(&self) -> Duration {
        self.started.elapsed()
    }

    fn life(&self) -> MutexGuard<'_, Lifecycle> {
        self.life.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    fn parameter(&self, parameter: &Parameter) -> i64 {
        self.tuning.get(parameter)
    }
}

/// Where the router package and the server do their part of each stage,
/// for the lifecycle page.
pub fn lifecycle_places() -> Vec<Place> {
    vec![
        Place::new(Phase::Look, "router", "Concept::look (asks the active way, in rounds)", wick_router::concept::SOURCE),
        Place::new(Phase::Look, "router", "Machine::look (Linux or simulated; checks the declaration again)", wick_router::machine::SOURCE),
        Place::new(Phase::Choose, "server", "pages::propose, mcp tool propose", pages::SOURCE),
        Place::new(Phase::Plan, "router", "Concept::propose (job and way checks, then the way's plan)", wick_router::concept::SOURCE),
        Place::new(Phase::Plan, "server", "Lifecycle::propose (a random, single-use, short-lived plan id)", lifecycle::SOURCE),
        Place::new(Phase::Apply, "server", "Lifecycle::apply (mode, impact and approval rules)", lifecycle::SOURCE),
        Place::new(
            Phase::Apply,
            "router",
            "applier::apply (copies of files, the pending record, undo on failure)",
            wick_router::applier::SOURCE,
        ),
        Place::new(Phase::Keep, "server", "Lifecycle::keep, undo, tick (the clock ticks once a second)", lifecycle::SOURCE),
        Place::new(Phase::Keep, "router", "applier::undo, applier::recover (after a crash)", wick_router::applier::SOURCE),
    ]
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let outcome = match cli::parse(&args) {
        Ok(Command::Help) => {
            print!("{}", cli::HELP);
            Ok(())
        }
        Ok(Command::Password { settings }) => set_password(&settings_folder(settings, MachineKind::Linux)),
        Ok(Command::Token { settings, scope }) => make_token(&settings_folder(settings, MachineKind::Linux), &scope),
        Ok(Command::Serve(serve)) => serve_forever(serve),
        Err(why) => Err(why),
    };
    if let Err(why) = outcome {
        eprintln!("wickd: {why}");
        std::process::exit(1);
    }
}

fn settings_folder(given: Option<PathBuf>, machine: MachineKind) -> PathBuf {
    match (given, machine) {
        (Some(folder), _) => folder,
        (None, MachineKind::Linux) => PathBuf::from("/etc/wick"),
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

fn make_token(folder: &Path, scope: &str) -> Result<(), String> {
    let token = secrets::token()?;
    config::set_key(folder, "mcp_token_hash", serde_json::Value::String(secrets::hash(&token)?))?;
    let path = config::set_key(folder, "mcp_scope", serde_json::Value::String(scope.to_string()))?;
    println!("New MCP token (shown only now; only its hash is kept in {}):\n{token}", path.display());
    println!("Agents send it as: Authorization: Bearer <token>. Restart wickd to use it.");
    Ok(())
}

fn serve_forever(serve: Serve) -> Result<(), String> {
    let settings = settings_folder(serve.settings.clone(), serve.machine);
    let config = Config::load(&settings)?;
    let listen = listen_addresses(&serve, &config)?;
    let mode = match serve.mode.as_deref() {
        Some("apply") => Mode::Apply,
        Some(_) => Mode::Observe,
        None => config.mode,
    };
    let state = config.state.clone().unwrap_or_else(|| match serve.machine {
        MachineKind::Linux => PathBuf::from("/var/lib/wick"),
        MachineKind::Simulated => settings.join("state"),
    });
    let get = |p: &Parameter| config.get(p);
    let seconds = |p: &Parameter| Duration::from_secs(get(p).unsigned_abs());
    let machine: Box<dyn Machine> = match serve.machine {
        MachineKind::Linux => {
            Box::new(Linux::new(config.privilege.clone(), seconds(&TIME_LIMIT), bytes_from_kib(get(&ANSWER_LIMIT)), state.join("staging"))?)
        }
        MachineKind::Simulated => Box::new(Simulated::new()),
    };
    let layouts = load_layouts(&settings)?;
    let default_layout = config.layout.clone().filter(|id| layouts.iter().any(|l| &l.id == id)).unwrap_or_else(|| "tabs".into());
    let rules = Rules {
        mode,
        keep_window: seconds(&KEEP_WINDOW),
        plan_lifetime: Duration::from_secs(get(&config::PLAN_LIFETIME).unsigned_abs() * 60),
        most_plans: usize::try_from(get(&config::MOST_PLANS)).unwrap_or(32),
        look_cache: seconds(&config::LOOK_CACHE),
        agent_scope: config.mcp_scope,
        agent_autonomy: config.mcp_autonomy,
    };
    let journal = Journal::in_file(state.join("journal.log"));
    let pending = Pending::in_file(state.join("pending-apply.json"));
    let life = Lifecycle::start(machine, settings.clone(), journal, pending, layouts, rules)?;
    let limits = Limits {
        idle: Duration::from_secs(get(&config::SESSION_IDLE).unsigned_abs() * 60),
        longest: Duration::from_secs(get(&config::SESSION_LONGEST).unsigned_abs() * 3600),
        most_sessions: usize::try_from(get(&config::MOST_SESSIONS)).unwrap_or(16),
        tries: u32::try_from(get(&config::LOGIN_TRIES)).unwrap_or(5),
        pause: seconds(&config::LOGIN_PAUSE),
        mcp_per_minute: u32::try_from(get(&config::MCP_CALLS)).unwrap_or(60),
    };
    let guard =
        Guard::new(&listen, &config.hostnames, config.admin_password_hash.clone(), config.mcp_token_hash.clone(), serve.dev, limits)?;
    let wick = web::Data::new(Wick {
        life: Mutex::new(life),
        guard,
        started: Instant::now(),
        css: html::stylesheet(),
        default_layout,
        agent_scope: config.mcp_scope,
        tuning: config.tuning.clone(),
    });
    announce(&serve, &settings, &state, &listen, mode, &config);
    let request_limit = bytes_from_kib(get(&config::REQUEST_LIMIT));
    let workers = usize::try_from(get(&config::WORKERS)).unwrap_or(1);
    let connections = usize::try_from(get(&config::MOST_CONNECTIONS)).unwrap_or(64);
    actix_web::rt::System::new().block_on(async move {
        let ticking = wick.clone();
        actix_web::rt::spawn(async move {
            let mut clock = actix_web::rt::time::interval(Duration::from_secs(1));
            loop {
                clock.tick().await;
                let wick = ticking.clone();
                let _ = web::block(move || wick.life().tick(wick.now())).await;
            }
        });
        let shared = wick.clone();
        let mut server = HttpServer::new(move || {
            App::new()
                .app_data(shared.clone())
                .app_data(web::FormConfig::default().limit(request_limit))
                .app_data(web::PayloadConfig::new(request_limit))
                .wrap(middleware::from_fn(guard::gate))
                .configure(pages::routes)
                .configure(api::routes)
                .route("/mcp", web::post().to(mcp::endpoint))
                .route("/mcp", web::get().to(mcp::not_allowed))
                .route("/mcp", web::delete().to(mcp::not_allowed))
        })
        .workers(workers)
        .max_connections(connections)
        .client_request_timeout(Duration::from_secs(5))
        .client_disconnect_timeout(Duration::from_secs(2))
        .keep_alive(Duration::from_secs(5));
        for address in &listen {
            server = server.bind(address).map_err(|e| format!("Could not listen on {address}: {e}."))?;
        }
        server.run().await.map_err(|e| format!("The web server stopped: {e}."))
    })
}

fn listen_addresses(serve: &Serve, config: &Config) -> Result<Vec<SocketAddr>, String> {
    let wanted = if !serve.listen.is_empty() {
        serve.listen.clone()
    } else if !config.listen.is_empty() {
        config.listen.clone()
    } else {
        vec!["127.0.0.1:8088".to_string()]
    };
    wanted.iter().map(|text| listen::check(text)).collect()
}

/// The built-in layouts, plus any `*.json` in `<settings>/layouts/`.
fn load_layouts(settings: &Path) -> Result<Vec<Layout>, String> {
    let known = registry::all_ids();
    let mut layouts = layout::built_in(&known)?;
    let folder = settings.join("layouts");
    let Ok(entries) = std::fs::read_dir(&folder) else { return Ok(layouts) };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.extension().is_some_and(|e| e == "json") {
            let text = files::read_own(&path, layout::LONGEST_LAYOUT)?.unwrap_or_default();
            let extra = layout::parse(&text, &known).map_err(|e| format!("{}: {e}", path.display()))?;
            layouts.retain(|l| l.id != extra.id);
            layouts.push(extra);
        }
    }
    Ok(layouts)
}

fn announce(serve: &Serve, settings: &Path, state: &Path, listen: &[SocketAddr], mode: Mode, config: &Config) {
    let addresses: Vec<String> = listen.iter().map(|a| format!("http://{a}/")).collect();
    eprintln!("wickd: serving {} ({:?} mode, {:?} machine)", addresses.join(" "), mode, serve.machine);
    eprintln!("wickd: settings in {}, journal and undo record in {}", settings.display(), state.display());
    if serve.dev {
        eprintln!("wickd: DEVELOPMENT MODE: no login and no MCP token. Only with the simulated machine.");
    } else if config.admin_password_hash.is_none() {
        eprintln!("wickd: no admin password is set, so nobody can log in. Run: wickd password");
    }
}
