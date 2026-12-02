//! The four views and who may see each: the one top nav of every page,
//! and the door that keeps a view from a role not allowed it.
//!
//! In plain words: the pages fall into four views. **Dashboard** is the
//! live glance (internet up or down, devices, traffic, blocked names,
//! health). **Home** is what an ordinary member of the household needs:
//! is the internet all right, their own device, pause and wake, asking the
//! owner for access; no setting that could break the network. **Developer**
//! is the raw state, the jobs, the plans' lifecycle, the concepts and the
//! guide, read only. **Admin** is every setting, the blocklist's lists, the
//! mode, the password and tokens, and how wickd is installed.
//!
//! A login carries a [`Role`] (`roles.rs`) on its session (`guard.rs`). Today there is
//! one login, the owner's password, and it is [`Role::Admin`], which sees
//! all four views. The other roles are here so the door is written once and
//! fails closed: a role sees only the views [`View::allows`] names, and
//! only an admin may send a form (any POST but logging out and the layout
//! and theme picker). How a household member or a developer logs in is not
//! decided yet (the lead's P-1); until then nobody holds those roles.
//!
//! | View | Its page | Its other addresses | Who |
//! |---|---|---|---|
//! | Dashboard | `GET /live` | `/api/live`, `/live.js`, `/graphs` | admin, developer |
//! | Home | `GET /home` | | admin, household |
//! | Developer | `GET /dev` | `/state`, `/concepts`, `/lifecycle`, `/guide`, `/api/state`, `/api/jobs`, `/api/wickd` | admin, developer |
//! | Admin | `GET /` | `/admin`, `/c/...`, `/plans/...`, `/backups`, `/import/...`, everything else | admin |
//!
//! An agent's token is not a role: it reaches only `/api/` and `/mcp`,
//! by the token's own scope (the guard), and this door leaves it alone.
//!
//! Expert terms: role-based access control, deny by default, a top-level
//! navigation landmark.

use actix_web::body::{EitherBody, MessageBody};
use actix_web::dev::{ServiceRequest, ServiceResponse};
use actix_web::http::StatusCode;
use actix_web::middleware::Next;
use actix_web::{web, Error, HttpMessage, HttpRequest, HttpResponse};
use wick_core::{Action, Node, Status};

use crate::guard::{role, Visitor};
use crate::roles::{may, Role};
use crate::wick::Wick;

/// The middleware, inside the gate: a login whose role may not have what
/// it asked for is answered 403 and nothing runs. Agents and the public are
/// the guard's; it already decided for them.
pub async fn door(req: ServiceRequest, next: Next<impl MessageBody>) -> Result<ServiceResponse<EitherBody<impl MessageBody>>, Error> {
    let refused = match req.extensions().get::<Visitor>().and_then(Visitor::role) {
        Some(role) => !may(role, req.method(), req.path()),
        None => false,
    };
    if refused {
        let answer = HttpResponse::build(StatusCode::FORBIDDEN)
            .content_type("text/plain; charset=utf-8")
            .body("This view is not open to your login. Ask the owner.");
        return Ok(req.into_response(answer).map_into_right_body());
    }
    Ok(next.call(req).await?.map_into_left_body())
}

pub fn routes(config: &mut web::ServiceConfig) {
    config.route("/household", web::get().to(home)).route("/dev", web::get().to(developer)).route("/admin", web::get().to(admin));
}

/// A list of wickd's own pages, each with a line about it, as the guide's
/// Markdown (a link there may only go to a path on this server).
fn places(list: &[(&str, &str, &str)]) -> Node<Action> {
    let text = list.iter().map(|(label, path, says)| format!("- [{label}]({path}): {says}\n")).collect::<String>();
    Node::Markdown { text }
}

/// `GET /home`: is the internet all right, this device, and what to do.
async fn home(req: HttpRequest, wick: web::Data<Wick>, memory: web::Data<std::sync::Mutex<crate::live::Memory>>) -> HttpResponse {
    let source = req.peer_addr().map(|a| a.ip().to_string());
    let shared = wick.clone();
    let Ok(live) = web::block(move || crate::live::gather(&shared, &memory)).await else {
        return HttpResponse::InternalServerError().content_type("text/plain; charset=utf-8").body("wickd could not finish the reading.");
    };
    let admin = role(&req) == Some(Role::Admin);
    crate::pages::show(&wick, &req, "Home", None, home_screen(&live, source.as_deref(), admin)).await
}

/// The Home view's page, from one live reading and the asker's address.
/// Pause and Wake open a plan, so only an admin gets them as buttons;
/// anyone else is told to ask the owner.
pub fn home_screen(live: &crate::live::Live, source: Option<&str>, admin: bool) -> Node<Action> {
    let i = &live.internet;
    let (status, words) = match i.good {
        Some(true) => (Status::Ok, "Yes, the internet is working."),
        Some(false) => (Status::Problem, "No, the internet is not answering right now."),
        None => (Status::Neutral, "Not checked yet. Look again in a minute."),
    };
    let mut parts = vec![Node::title("Home"), Node::heading("Is the internet OK?"), Node::badge(words, status)];
    if let Some(says) = &i.says {
        parts.push(Node::muted(says.clone()));
    }
    parts.push(Node::heading("Your device"));
    let mine = source.and_then(|s| live.devices.iter().find(|d| d.address.as_deref() == Some(s)));
    match mine {
        Some(d) => {
            let speed = match (&d.down, &d.up) {
                (Some(down), Some(up)) => format!("Now: down {down}, up {up}."),
                _ => "Its speed shows on the next reading.".into(),
            };
            parts.push(Node::body(format!("{} ({})", d.name, d.address.clone().unwrap_or_default())));
            parts.push(Node::muted(speed));
            if admin && !d.actions.is_empty() {
                // The Devices page's own Pause and Wake: each opens its job
                // with this device's line written in; nothing runs until
                // the owner applies the plan.
                parts.push(Node::row(d.actions.iter().map(|(label, action)| Node::button(label.clone(), action.clone(), false)).collect()));
                parts.push(Node::muted("Pause and Wake write a plan; nothing changes until it is applied."));
            } else {
                parts.push(Node::muted("To pause this device or wake a computer, ask the owner of the router."));
            }
        }
        None => parts.push(Node::muted("This browser's device is not in the router's list right now (on a cable, or on another network).")),
    }
    parts.push(Node::heading("Need access?"));
    parts.push(Node::body(
        "If a site or a device is blocked and you need it, ask the owner of the router. Say which device and what for; they can open it from the Admin view.",
    ));
    Node::column(parts)
}

/// `GET /dev`: the developer console, read only: where each raw view is.
async fn developer(req: HttpRequest, wick: web::Data<Wick>) -> HttpResponse {
    let body = Node::column(vec![
        Node::title("Developer"),
        Node::body("Raw state and how wickd works, read only. Nothing here changes the router."),
        Node::heading("State and jobs"),
        places(&[
            ("State", "/state", "every table wick keeps or reads, and its rows"),
            ("State as JSON", "/api/state", "the same tables, for scripts and agents"),
            ("Jobs as JSON", "/api/jobs", "each job's settings, numbers and way, as an agent reads them"),
            ("wickd's own numbers", "/api/wickd", "answer times, workers and memory"),
        ]),
        Node::heading("How it works"),
        places(&[
            ("Lifecycle", "/lifecycle", "how a change happens: plan, apply, keep or undo, and the code of each stage"),
            ("Concepts", "/concepts", "every job with its ways, options and numbers"),
            ("Guide", "/guide", "the manual, the glossary and the course"),
        ]),
        Node::heading("Plans and logs"),
        Node::body("Plans, the journal and diagnostics run commands or show the change in flight, so they stay in the Admin view."),
    ]);
    crate::pages::show(&wick, &req, "Developer", None, body).await
}

/// `GET /admin`: the owner's settings in one list: the mode, the install,
/// and where each setting lives.
async fn admin(req: HttpRequest, wick: web::Data<Wick>) -> HttpResponse {
    let shared = wick.clone();
    let mode = match web::block(move || shared.life().mode()).await.ok() {
        Some(crate::config::Mode::Apply) => "Apply: an applied plan changes the machine.",
        Some(crate::config::Mode::Observe) => "Observe: wickd looks and plans; nothing on the machine is changed.",
        None => "Not known.",
    };
    let installed = web::block(install_words).await.unwrap_or_else(|_| "Not known.".into());
    let body = Node::column(vec![
        Node::title("Admin"),
        Node::heading("Mode"),
        Node::body(mode),
        Node::muted("The mode is set in wickd.json (\"mode\": \"observe\" or \"apply\") and read at start, so a page cannot flip it."),
        Node::heading("Install"),
        Node::body(installed),
        Node::heading("Settings"),
        places(&[
            ("Every setting", "/", "the status page: every job, what waits for you, the journal"),
            ("Blocklist", "/c/blocklist", "the lists in use, your own names, devices that skip it"),
            ("Passwords and tokens", "/c/admin-access", "the admin password, agents' tokens, the logins"),
            ("Backups", "/backups", "bring back a backup"),
            ("Settings from DD-WRT", "/import/dd-wrt", "read an old router's settings"),
        ]),
    ]);
    crate::pages::show(&wick, &req, "Admin", None, body).await
}

/// How wickd is installed on this machine, in one line (`wickd install`
/// reads the same facts; nothing is changed).
fn install_words() -> String {
    let facts = crate::install::look();
    if !facts.systemd {
        return "Not installed as a service here (no systemd): wickd runs by hand.".into();
    }
    let units = crate::install::UNITS.len();
    let enabled = crate::install::UNITS.iter().filter(|u| facts.enabled.contains(u.source)).count();
    format!(
        "Program at {}: {}. Services enabled: {enabled} of {units}. Settings file: {}.",
        crate::install::BINARY,
        if facts.binary_installed { "this one" } else { "not this one" },
        if facts.settings_file { "there" } else { "missing" }
    )
}
