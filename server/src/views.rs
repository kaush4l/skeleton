//! The five views and who may see each: the one top nav of every page,
//! and the door that keeps a view from a role not allowed it.
//!
//! In plain words: the pages fall into five views, by depth. **Dashboard**
//! is the glance: internet up or down and how fast, devices online,
//! traffic, ads blocked today, health and the mode; nothing to set, each
//! tile links to its control. **Control** is every setting and action,
//! grouped by area (Internet, Home network, Privacy and ad block, Devices,
//! System), the basics first and "Advanced" folded below. **Learn** is the
//! manual: the guide, the concepts, how a change happens, the course and
//! the best setup, with its own nav; the other views keep no explanations,
//! only a "Learn more" link into it. **Home** is what an ordinary member of
//! the household needs: is the internet all right, their own device, pause
//! and wake, asking the owner for access. **Developer** is the raw state
//! and the jobs, read only.
//!
//! A login carries a [`Role`] (`roles.rs`) on its session (`guard.rs`). Today there is
//! one login, the owner's password, and it is [`Role::Admin`], which sees
//! all five views. The other roles are here so the door is written once and
//! fails closed: a role sees only the views [`View::allows`] names, and
//! only an admin may send a form (any POST but logging out and the layout
//! and theme picker). How a household member or a developer logs in is not
//! decided yet (the lead's P-1); until then nobody holds those roles.
//!
//! | View | Its page | Its other addresses | Who |
//! |---|---|---|---|
//! | Dashboard | `GET /live` | `/api/live`, `/live.js`, `/graphs` | admin, developer |
//! | Control | `GET /control` | `/` (status: what waits, the journal), `/admin` (to `/control`), `/c/...`, `/plans/...`, `/keep`, `/undo`, `/backups`, `/import/...`, everything else | admin |
//! | Learn | `GET /learn` | `/guide` (to `/learn`), `/guide/...`, `/concepts`, `/lifecycle` | every login |
//! | Home | `GET /household` | | admin, household |
//! | Developer | `GET /dev` | `/state`, `/api/state`, `/api/jobs`, `/api/wickd` | admin, developer |
//!
//! An agent's token is not a role: it reaches only `/api/` and `/mcp`,
//! by the token's own scope (the guard), and this door leaves it alone.
//!
//! Expert terms: role-based access control, deny by default, a top-level
//! navigation landmark, progressive disclosure.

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

/// The base's own view pages: Control (the Dashboard is `live.rs`).
pub fn routes(config: &mut web::ServiceConfig) {
    config.route("/control", web::get().to(control)).route("/admin", web::get().to(|| async { moved("/control") }));
}

/// The Learn add-on: the manual's page, the guide's pages, the concepts
/// and how a change happens.
#[cfg(feature = "learn")]
pub const LEARN: crate::addons::AddOn = crate::addons::AddOn {
    name: "learn",
    view: Some(crate::roles::View::Learn),
    routes: |config| {
        config
            .route("/learn", web::get().to(learn))
            .route("/guide", web::get().to(|| async { moved("/learn") }))
            .route("/guide/course", web::get().to(|| async { moved("/learn/course") }))
            .route("/guide/glossary", web::get().to(|| async { moved("/learn/glossary") }))
            .route("/guide/{page}", web::get().to(crate::book::guide_page));
        crate::book::routes(config);
        crate::concepts::routes(config);
        crate::places::routes(config);
    },
};

/// The Home add-on: the household's own page.
#[cfg(feature = "household")]
pub const HOUSEHOLD: crate::addons::AddOn = crate::addons::AddOn {
    name: "household",
    view: Some(crate::roles::View::Home),
    routes: |config| {
        config.route("/household", web::get().to(home));
    },
};

/// The Developer add-on: the console, the state page and its API.
#[cfg(feature = "developer")]
pub const DEVELOPER: crate::addons::AddOn = crate::addons::AddOn {
    name: "developer",
    view: Some(crate::roles::View::Developer),
    routes: |config| {
        config.route("/dev", web::get().to(developer));
        crate::api::state_routes(config);
    },
};

/// An old address of a view's page, sent on to its new one (308: a
/// bookmark keeps working).
fn moved(to: &'static str) -> HttpResponse {
    HttpResponse::PermanentRedirect().insert_header((actix_web::http::header::LOCATION, to)).finish()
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
            } else {
                parts.push(Node::muted("To pause this device or wake a computer, ask the owner of the router."));
            }
        }
        None => parts.push(Node::muted("This browser's device is not in the router's list right now (on a cable, or on another network).")),
    }
    parts.push(Node::heading("Need access?"));
    parts.push(Node::body("Ask the owner of the router: say which device and what for."));
    parts.push(crate::roles::learn_more(crate::roles::LEARN_HOME));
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
            ("Learn", "/learn", "the manual, the glossary and the course"),
        ]),
        Node::heading("Plans and logs"),
        Node::body("Plans, the journal and diagnostics are in the Control view."),
    ]);
    crate::pages::show(&wick, &req, "Developer", None, body).await
}

/// The places of an area that are not a job's page, by the area's
/// anchor: a label and a path. The jobs of each area are the registry's
/// ([`wick_router::registry::CONTROL_AREAS`]): the server keeps no list of
/// job ids of its own.
const PLACES: &[(&str, bool, &str, &str)] = &[
    // (area, basic, label, path)
    ("home", true, "Wired out: a cable port for a computer or an access point", "/c/home-network#section-wired"),
    ("privacy", true, "Tailscale DNS: ad block everywhere", "/c/blocklist#section-tailscale"),
    ("router", true, "What waits for you: plans, keep or undo, the journal", "/"),
    ("router", true, "Bring back a backup", "/backups"),
    #[cfg(feature = "ddwrt-import")]
    ("router", false, "Settings from DD-WRT", "/import/dd-wrt"),
];

/// The Control view's page: the mode and the install, then each area,
/// the basics first and "Advanced" folded, from the jobs this wickd
/// loaded (`pages`: each job's About). A job no area names is listed
/// under System's advanced, so every setting is reachable from here.
pub fn control_screen(pages: &[wick_core::About], mode: &str, installed: &str) -> Node<Action> {
    use wick_router::registry::CONTROL_AREAS;
    let jobs = |ids: &[&str]| -> String {
        ids.iter()
            .filter_map(|id| pages.iter().find(|a| a.id == *id))
            .map(|a| format!("- [{}](/c/{}): {}\n", a.title, a.id, a.summary))
            .collect()
    };
    let places = |area: &str, basic: bool| -> String {
        PLACES.iter().filter(|(a, b, _, _)| *a == area && *b == basic).map(|(_, _, label, path)| format!("- [{label}]({path})\n")).collect()
    };
    let toc = CONTROL_AREAS.iter().map(|a| format!("[{}](#section-{})", a.name, a.anchor)).collect::<Vec<_>>().join(" · ");
    let mut parts = vec![
        Node::title("Control"),
        Node::Markdown { text: format!("{toc}\n") },
        Node::card(vec![Node::heading("Mode"), Node::body(mode), Node::muted(installed)]),
    ];
    let named = |id: &str| CONTROL_AREAS.iter().any(|a| a.basic.contains(&id) || a.advanced.contains(&id));
    let others: Vec<&str> = pages.iter().map(|a| a.id).filter(|id| !named(id)).collect();
    for (n, area) in CONTROL_AREAS.iter().enumerate() {
        let basic = jobs(area.basic) + &places(area.anchor, true);
        let mut advanced = jobs(area.advanced) + &places(area.anchor, false);
        if n + 1 == CONTROL_AREAS.len() {
            advanced.push_str(&jobs(&others));
        }
        let mut card = vec![Node::anchor(area.anchor), Node::heading(area.name), Node::Markdown { text: basic }];
        if !advanced.is_empty() {
            card.push(Node::Fold { summary: "Advanced".into(), children: vec![Node::Markdown { text: advanced }] });
        }
        parts.push(Node::card(card));
    }
    parts.push(crate::roles::learn_more(crate::roles::LEARN_CONTROL));
    Node::column(parts)
}

/// `GET /control`: every setting and action, by area.
async fn control(req: HttpRequest, wick: web::Data<Wick>) -> HttpResponse {
    let shared = wick.clone();
    let mode = match web::block(move || shared.life().mode()).await.ok() {
        Some(crate::config::Mode::Apply) => "Apply: an applied plan changes the machine.",
        Some(crate::config::Mode::Observe) => "Observe: wickd looks and plans; nothing on the machine is changed.",
        None => "Not known.",
    };
    let installed = web::block(install_words).await.unwrap_or_else(|_| "Not known.".into());
    let body = control_screen(&wick.pages, mode, &installed);
    crate::pages::show(&wick, &req, "Control", None, body).await
}

/// `GET /learn`: the Learn view's page (it was the guide's, at `/guide`).
pub async fn learn(req: HttpRequest, wick: web::Data<Wick>) -> HttpResponse {
    let mut index = String::from(crate::pages::GUIDE_INDEX);
    for layout in wick.layouts.iter().filter(|l| l.follows.is_some() && l.not_planned_count() > 0) {
        let product = layout.follows.clone().unwrap_or_default();
        index.push_str(&format!("- [{product} menu items wick-router does not do, and why](/old/{})\n", layout.id));
    }
    let shared = wick.clone();
    let not_here = web::block(move || {
        let life = shared.life();
        let mut parts = Vec::new();
        for concept in life.concepts() {
            let title = concept.about().title;
            parts.extend(concept.page().not_here_parts().into_iter().map(|says| (title.to_string(), says.to_string())));
        }
        parts
    })
    .await
    .unwrap_or_default();
    crate::pages::show(&wick, &req, "Learn", None, learn_screen(&wick.pages, index, &not_here)).await
}

/// The sections of the Learn page, in order: the anchor and the heading.
pub const LEARN_SECTIONS: &[(&str, &str)] = &[
    ("book", "The book: home networks, and how this router does it"),
    ("start", "Where to read"),
    ("best-setup", "Best setup"),
    ("dashboard", "The Dashboard"),
    ("control", "Control: plans, keep and undo, the mode"),
    ("home", "Home: for the household"),
    ("chapters", "The chapters, one per job"),
    ("built", "What is built, as the program says now"),
    ("how-to-read", "How to read this guide"),
];

/// What the Dashboard is and how it reads (moved here from the page).
const ABOUT_DASHBOARD: &str = "One way in (the internet: a cable or public Wi-Fi), one way out (the home Wi-Fi), with a privacy guard and ad block between them. The Dashboard shows the numbers that matter at a glance and changes nothing; each tile opens its control.\n\nThe page is drawn whole by the server, so without JavaScript it is a snapshot. With it, the page reads again every few seconds (the setting `look_cache_seconds`); an answer the router gave within that time is reused, so the page never asks the router the same thing twice in one go. It says at the bottom how many questions one reading asked.\n";

/// How a change is made from the Control view (moved here from its page).
const ABOUT_CONTROL: &str = "Every setting is on its job's page, under Control. Changing one never changes the router at once: it makes a **plan** that says what changes, old to new, and the commands. **Apply** runs it; then the change waits for **Keep**, and is **undone** by itself if nobody keeps it in time (so a change that cuts you off comes back). An agent's plan waits for you to approve it. [How a change happens](/lifecycle) shows every stage.\n\nThe **mode** is set in wickd.json (`\"mode\": \"observe\"` or `\"apply\"`) and read at start, so a page cannot flip it: in observe mode wickd looks and plans, and nothing on the machine is changed.\n\nEach area of Control puts its basics first; \"Advanced\" holds the rest, folded.\n";

/// What a household member may do (moved here from the Home page).
const ABOUT_HOME: &str = "Home shows whether the internet is working and this device's speed. Pause and Wake write a plan; nothing changes until the owner applies it. If a site or a device is blocked and you need it, ask the owner of the router: say which device and what for; they open it from Control.\n";

/// One section of a chapter, by its `## ` heading, without the heading.
fn chapter_section<'a>(chapter: &'a str, heading: &str) -> Option<&'a str> {
    let start = chapter.find(&format!("## {heading}\n"))?;
    let rest = &chapter[start..];
    let body = &rest[rest.find('\n')? + 1..];
    Some(body.find("\n## ").map_or(body, |end| &body[..end]).trim())
}

/// The Learn view's page: a table of contents, then each section.
fn learn_screen(pages: &[wick_core::About], index: String, not_here: &[(String, String)]) -> Node<Action> {
    let (_, how_to_read) = crate::pages::GUIDE_PAGES[0];
    // The best setup is the Home network chapter's own section, read
    // from it, so it is written once.
    let best = pages.iter().find_map(|a| chapter_section(a.guide, "Best setup")).unwrap_or("Not in this build.");
    let text = |t: &str| vec![Node::Markdown { text: t.to_string() }];
    let bodies: Vec<Vec<Node<Action>>> = vec![
        text(&crate::book::contents()),
        text(&index),
        text(best),
        text(ABOUT_DASHBOARD),
        text(ABOUT_CONTROL),
        text(ABOUT_HOME),
        text(&crate::pages::chapters(pages)),
        text(&crate::pages::built_now(pages, not_here)),
        text(how_to_read),
    ];
    let toc = LEARN_SECTIONS.iter().map(|(id, heading)| format!("- [{heading}](#section-{id})\n")).collect::<String>();
    let mut parts = vec![Node::title("Learn"), Node::card(vec![Node::heading("On this page"), Node::Markdown { text: toc }])];
    for ((id, heading), body) in LEARN_SECTIONS.iter().zip(bodies) {
        let mut card = vec![Node::anchor(id), Node::heading(*heading)];
        card.extend(body);
        parts.push(Node::card(card));
    }
    Node::column(parts)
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
