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
use wick_core::{Action, Field, FieldKind, Node, Status};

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
    config
        .route("/control", web::get().to(control))
        .route("/admin", web::get().to(|| async { moved("/control") }))
        .route("/admin/apply-mode", web::post().to(apply_mode))
        .route("/admin/observe-mode", web::post().to(observe_mode));
}

type Form = web::Form<Vec<(String, String)>>;

/// `POST /admin/apply-mode`: the owner switches to apply mode.
async fn apply_mode(req: HttpRequest, wick: web::Data<Wick>, form: Form) -> HttpResponse {
    switch_mode(req, wick, form, crate::config::Mode::Apply).await
}

/// `POST /admin/observe-mode`: the owner switches back to look-only.
async fn observe_mode(req: HttpRequest, wick: web::Data<Wick>, form: Form) -> HttpResponse {
    switch_mode(req, wick, form, crate::config::Mode::Observe).await
}

/// Switch the mode: only the logged-in owner, with the form's CSRF token
/// and the box ticked. Written to wickd.json (so a restart keeps it, the
/// existing `config::set_key`), then used at once, and journaled. Back to
/// the page the form was on (a plan, to press Apply), else Control.
async fn switch_mode(req: HttpRequest, wick: web::Data<Wick>, form: Form, mode: crate::config::Mode) -> HttpResponse {
    // Only an admin's login reaches a POST here (the door); the form
    // must also carry its CSRF token.
    let visitor = req.extensions().get::<Visitor>().cloned();
    let refused = match &visitor {
        Some(v @ Visitor::Owner { .. }) if crate::guard::Guard::csrf_ok(v, &form) => None,
        Some(Visitor::Owner { .. }) => Some(crate::pages::FORGED),
        _ => Some("Only the logged-in owner may change the mode."),
    };
    if let Some(says) = refused {
        return crate::pages::message_with(&wick, &req, StatusCode::FORBIDDEN, "Refused", says).await;
    }
    if !form.iter().any(|(k, v)| k == "confirm" && v == "on") {
        return crate::pages::message_with(
            &wick,
            &req,
            StatusCode::BAD_REQUEST,
            "Not switched",
            "Tick the box to say you understand, then press the button again.",
        )
        .await;
    }
    let word = match mode {
        crate::config::Mode::Apply => "apply",
        crate::config::Mode::Observe => "observe",
    };
    let shared = wick.clone();
    let written = web::block(move || {
        crate::config::set_key(&shared.settings, "mode", serde_json::json!(word))?;
        shared.life().set_mode(mode);
        let _ = shared.journal.note(wick_router::journal::NO_PLAN, &format!("the owner switched to {word} mode from a page"));
        Ok::<(), String>(())
    })
    .await;
    if let Err(why) = written.map_err(|e| e.to_string()).and_then(|r| r) {
        return crate::pages::message_with(&wick, &req, StatusCode::INTERNAL_SERVER_ERROR, "Not switched", &why).await;
    }
    HttpResponse::SeeOther().insert_header((actix_web::http::header::LOCATION, same_site_back(&req))).finish()
}

/// Where to go back to after a form: the page it was sent from when that
/// is a path on this server, else the Control page's Mode.
fn same_site_back(req: &HttpRequest) -> String {
    let referer = req.headers().get(actix_web::http::header::REFERER).and_then(|v| v.to_str().ok()).unwrap_or_default();
    let host = req.connection_info().host().to_string();
    let path = referer.split_once("://").and_then(|(_, rest)| rest.strip_prefix(host.as_str())).unwrap_or_default();
    if path.starts_with('/') && !path.starts_with("//") {
        path.to_string()
    } else {
        "/control#section-mode".to_string()
    }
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
    ("home", true, "Wired ports (LAN): a cable port for a computer or an access point", "/c/home-network#section-wired"),
    ("privacy", false, "Ad block away from home (on your own devices, over a private tunnel)", "/c/blocklist#section-tailscale"),
    ("router", true, "Status: what waits for you, and how the network has been", "/"),
    ("router", true, "Bring back a backup", "/backups"),
    #[cfg(feature = "ddwrt-import")]
    ("router", false, "Settings from DD-WRT", "/import/dd-wrt"),
];

/// What the Control page's Appearance form starts from: the visitor's
/// choices now, and the layouts there are (only when the skins add-on is
/// built: without it every layout looks the same).
pub struct Appearance<'a> {
    pub theme: String,
    pub glass: bool,
    pub layout: String,
    pub layouts: &'a [wick_router::layout::Layout],
}

/// The Control view's page: the mode (with its switch), then each area,
/// the basics first and "Advanced" folded, from the jobs this wickd
/// loaded (`pages`: each job's About), then Appearance. A job no area
/// names is listed under System's advanced, so every setting is
/// reachable from here.
pub fn control_screen(pages: &[wick_core::About], apply: Option<bool>, installed: &str, look: &Appearance) -> Node<Action> {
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
    let toc = CONTROL_AREAS
        .iter()
        .map(|a| (a.name, a.anchor))
        .chain([("Mode", "mode"), ("Appearance", "appearance")])
        .map(|(name, anchor)| format!("[{name}](#section-{anchor})"))
        .collect::<Vec<_>>()
        .join(" · ");
    let mut parts = vec![Node::title("Control"), Node::Markdown { text: format!("{toc}\n") }, mode_card(apply, installed)];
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
            card.push(Node::Fold {
                summary: format!("Advanced: more {} settings", area.name.to_lowercase()),
                children: vec![Node::Markdown { text: advanced }],
            });
        }
        parts.push(Node::card(card));
    }
    parts.push(appearance_card(look));
    parts.push(crate::roles::learn_more(crate::roles::LEARN_CONTROL));
    Node::column(parts)
}

/// The mode in plain words, and the one switch: look-only to apply, or
/// back. How wickd is installed is a developer's fact, folded.
fn mode_card(apply: Option<bool>, installed: &str) -> Node<Action> {
    let mut card = vec![Node::anchor("mode"), Node::heading("Mode")];
    match apply {
        Some(true) => {
            card.push(Node::row(vec![
                Node::badge("apply", Status::Ok),
                Node::body("Applied plans change the router. Each change waits for Keep and is undone if nobody keeps it."),
            ]));
            card.push(Node::Fold {
                summary: "Switch back to look-only".into(),
                children: vec![wick_core::screen::mode_switch_form(false)],
            });
        }
        Some(false) => {
            card.push(Node::row(vec![
                Node::badge("look-only", Status::Warning),
                Node::body("Look-only (observe mode): plans are made and shown, but nothing on the router changes."),
            ]));
            card.push(wick_core::screen::mode_switch_form(true));
        }
        None => card.push(Node::body("The mode could not be read just now; reload the page.")),
    }
    card.push(Node::Fold { summary: "Advanced: how this router program is installed".into(), children: vec![Node::muted(installed)] });
    Node::card(card)
}

/// Appearance: the theme and glass for this browser, and (with the skins
/// add-on) the layout of the settings pages, the old products' look.
fn appearance_card(look: &Appearance) -> Node<Action> {
    use wick_core::field::Choice;
    let choice =
        |key: &str, label: &str, options: Vec<Choice>, value: &str| Field::new(key, label, "", "", FieldKind::Choice { options }, value);
    let mut fields = vec![
        choice("theme", "Theme", ["auto", "light", "dark"].map(|t| Choice::new(t, t)).to_vec(), &look.theme),
        choice(
            "glass",
            "Glass (see-through panels)",
            vec![Choice::new("on", "on"), Choice::new("off", "off")],
            if look.glass { "on" } else { "off" },
        ),
    ];
    if cfg!(feature = "skins") {
        let options = look.layouts.iter().map(|l| Choice::new(&l.id, &l.title)).collect();
        fields.push(choice("layout", "Look of the settings pages", options, &look.layout));
    }
    Node::card(vec![
        Node::anchor("appearance"),
        Node::heading("Appearance"),
        Node::muted("For this browser only."),
        Node::Form { on_submit: Action::Admin { act: "appearance".into() }, fields, submit: "Use".into() },
    ])
}

/// `GET /control`: every setting and action, by area.
async fn control(req: HttpRequest, wick: web::Data<Wick>) -> HttpResponse {
    let shared = wick.clone();
    let apply = web::block(move || shared.life().mode() == crate::config::Mode::Apply).await.ok();
    let installed = web::block(install_words).await.unwrap_or_else(|_| "Not known.".into());
    let cookie = |name: &str| crate::guard::cookie(req.headers(), name);
    let look = Appearance {
        theme: cookie("wick_theme").unwrap_or_else(|| "auto".into()),
        glass: cookie("wick_glass").as_deref() != Some("off"),
        layout: cookie("wick_layout").unwrap_or_else(|| wick.default_layout.clone()),
        layouts: &wick.layouts,
    };
    let body = control_screen(&wick.pages, apply, &installed, &look);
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
