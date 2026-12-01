//! The pages: what a browser asks for, and the forms it posts.
//!
//! Each handler does three things: read what was asked (after the guard let
//! it in), ask the [`crate::lifecycle::Lifecycle`] (on a blocking thread, so
//! a slow command never stalls the web server), and draw the answer with the
//! HTML renderer inside the chosen layout's frame. No handler changes the
//! machine itself; every POST form must carry its CSRF token.
//!
//! | Route | What it does |
//! |---|---|
//! | `GET /` | the overview: every job in the layout's sections |
//! | `GET /c/{job}` | a job's page (a fresh look), or its honest "not built yet" page |
//! | `POST /c/{job}` | check the settings form and make a plan, then show it |
//! | `GET /plans/{plan}` | a plan: problems, or the steps and commands |
//! | `POST /plans/{plan}/apply` | apply it (refused in observe mode); a high-impact plan asks for the password again unless the login is fresh |
//! | `POST /plans/{plan}/approve` | the owner approves an agent's waiting plan (the password again, the same way) |
//! | `POST /keep`, `POST /undo` | keep or undo the change in flight |
//! | `GET /old/{layout}/{n}` | an old menu item we do not plan, with the reason |
//! | `GET /lifecycle` | how a change happens, and which code does each stage |
//! | `GET/POST /login`, `POST /logout`, `POST /prefs` | login, and the layout and theme picker |
//! | `POST /admin/...` | the owner's password, tokens and logins (`account.rs`) |
//!
//! Three job pages get a card of facts only wickd knows, drawn by the job
//! itself: Admin access (the owner's login, tokens, logins), System (whether
//! the journal's chain is whole), Schedules (what each line was approved to
//! run, and what ran).

use std::net::IpAddr;

use actix_web::http::{header, StatusCode};
use actix_web::{web, HttpMessage, HttpRequest, HttpResponse};
use wick_core::screen::{approval_banner, keep_banner, lifecycle_screen, message_screen, overview_screen};
use wick_core::{Action, Field, FieldKind, Impact, Node, Status, WickdCard};
use wick_router::jobs::system::{self, ChainFacts};
use wick_router::machine::bytes_from_kib;
use wick_router::{journal, registry};

use crate::guard::{clear_cookie, cookie, set_cookie, Guard, Login, Visitor, LOGIN_COOKIE, SESSION_COOKIE};
use crate::html::{self, escape, Frame};
use crate::lifecycle::{Actor, Lifecycle, Outcome};
use crate::{account, schedule, secrets, Wick};

/// This file, for the lifecycle view.
pub const SOURCE: &str = file!();

pub fn routes(config: &mut web::ServiceConfig) {
    config
        .route("/", web::get().to(overview))
        .route("/c/{job}", web::get().to(job_page))
        .route("/c/{job}", web::post().to(propose))
        .route("/plans/{plan}", web::get().to(plan_page))
        .route("/plans/{plan}/apply", web::post().to(apply))
        .route("/plans/{plan}/approve", web::post().to(approve))
        .route("/keep", web::post().to(keep))
        .route("/undo", web::post().to(undo))
        .route("/old/{layout}/{number}", web::get().to(old_item))
        .route("/lifecycle", web::get().to(lifecycle))
        .route("/login", web::get().to(login_page))
        .route("/login", web::post().to(login))
        .route("/logout", web::post().to(logout))
        .route("/prefs", web::post().to(prefs))
        .route("/style.css", web::get().to(style))
        .route("/keep.js", web::get().to(script));
}

type Form = web::Form<Vec<(String, String)>>;

fn visitor(req: &HttpRequest) -> Visitor {
    req.extensions().get::<Visitor>().cloned().unwrap_or(Visitor::Public)
}

/// Draw a page in the visitor's layout and theme, with the banners for a
/// change in flight and for agents' plans waiting for the owner.
pub fn show(wick: &Wick, req: &HttpRequest, title: &str, current: Option<&str>, body: &Node<Action>) -> HttpResponse {
    let visitor = visitor(req);
    let logged_in = matches!(visitor, Visitor::Owner { .. });
    let life = wick.life();
    let layouts = life.layouts();
    let chosen = cookie(req.headers(), "wick_layout").unwrap_or_else(|| wick.default_layout.clone());
    let Some(layout) = layouts.iter().find(|l| l.id == chosen).or_else(|| layouts.first()) else {
        return HttpResponse::InternalServerError().body("No layout is available.");
    };
    let theme =
        cookie(req.headers(), "wick_theme").filter(|t| ["auto", "light", "dark"].contains(&t.as_str())).unwrap_or_else(|| "auto".into());
    let mut banners = Vec::new();
    if wick.guard.dev() {
        banners.push(Node::card(vec![Node::row(vec![
            Node::badge("development mode", Status::Warning),
            Node::body("Login and the MCP token are switched off (--dev). This only works with the simulated machine."),
        ])]));
    }
    let flight = life.in_flight(wick.now());
    if let (true, Some(blocked)) = (logged_in, life.blocked()) {
        banners.push(Node::card(vec![Node::row(vec![Node::badge("apply is off", Status::Problem), Node::body(blocked)])]));
    }
    if logged_in {
        if let Some((_, _, seconds)) = &flight {
            banners.push(keep_banner(*seconds));
        }
        for waiting in life.waiting_for_owner() {
            let title = life.concept(&waiting.job).map(|c| c.about().title).unwrap_or("a job");
            banners.push(approval_banner(&waiting.id, title, "An agent"));
        }
        if let Some(note) = life.schedule_note() {
            banners.push(Node::card(vec![Node::row(vec![
                Node::badge("a schedule did not run", Status::Warning),
                Node::body(note.to_string()),
                Node::link("Schedules", Action::open("schedules")),
            ])]));
        }
    }
    let frame = Frame {
        layout,
        layouts,
        current,
        machine: life.machine_name(),
        mode: life.mode(),
        csrf: visitor.csrf(),
        logged_in,
        theme: &theme,
        banners,
        countdown: flight.is_some() && logged_in,
    };
    HttpResponse::Ok().content_type("text/html; charset=utf-8").body(html::page(title, &frame, body))
}

fn message(wick: &Wick, req: &HttpRequest, title: &str, says: &str, status: Status) -> HttpResponse {
    let body = Node::column(vec![message_screen(title, says, status), Node::link("Back to the overview", Action::open(""))]);
    show(wick, req, title, None, &body)
}

/// A message page with an HTTP status other than 200 (404 for "not found").
fn message_with(wick: &Wick, req: &HttpRequest, code: StatusCode, title: &str, says: &str) -> HttpResponse {
    let mut response = message(wick, req, title, says, Status::Problem);
    *response.status_mut() = code;
    response
}

/// A form without its CSRF token: refused with 403, and a page that says so.
fn forged(wick: &Wick, req: &HttpRequest) -> HttpResponse {
    message_with(wick, req, StatusCode::FORBIDDEN, "Refused", "The form was missing its security token. Reload the page and try again.")
}

/// Run blocking work (anything that may run a command) off the async
/// workers.
async fn blocking<T: Send + 'static>(work: impl FnOnce() -> T + Send + 'static) -> Option<T> {
    web::block(work).await.ok()
}

async fn overview(req: HttpRequest, wick: web::Data<Wick>) -> HttpResponse {
    let body = {
        let life = wick.life();
        let chosen = cookie(req.headers(), "wick_layout").unwrap_or_else(|| wick.default_layout.clone());
        let layout = life.layouts().iter().find(|l| l.id == chosen).or_else(|| life.layouts().first()).cloned();
        let mut sections = Vec::new();
        for section in layout.iter().flat_map(|l| &l.sections) {
            let mut jobs = Vec::new();
            for page in &section.pages {
                let Some(id) = &page.job else { continue };
                let about = life
                    .concept(id)
                    .map(|c| (c.about(), true))
                    .or_else(|| registry::PLANNED.iter().find(|a| a.id == id).map(|a| (*a, false)));
                if let Some(entry) = about.filter(|(a, _)| !jobs.iter().any(|(b, _): &(wick_core::About, bool)| b.id == a.id)) {
                    jobs.push(entry);
                }
            }
            sections.push((section.label.clone(), jobs));
        }
        let shown = usize::try_from(wick.parameter(&crate::config::RECENT_SHOWN)).unwrap_or(0);
        overview_screen(&sections, &life.recent(shown))
    };
    show(&wick, &req, "Overview", None, &body)
}

async fn job_page(req: HttpRequest, wick: web::Data<Wick>, job: web::Path<String>) -> HttpResponse {
    let id = job.into_inner();
    let shared = wick.clone();
    let lookup = id.clone();
    let session = match visitor(&req) {
        Visitor::Owner { session, .. } => session,
        _ => String::new(),
    };
    let body = blocking(move || {
        let now = shared.now();
        let mut life = shared.life();
        let extra = wickds_own_card(&shared, &mut life, &lookup, &session);
        life.screen_with(&lookup, now, extra)
    })
    .await
    .flatten();
    match body {
        Some(body) => show(&wick, &req, &id, Some(&id), &body),
        None => message_with(&wick, &req, StatusCode::NOT_FOUND, "Not found", "There is no job with that name."),
    }
}

/// The card of facts only wickd knows, for a job whose declaration asks for
/// one (`About::wickd.card`): the server names no job itself.
fn wickds_own_card(wick: &Wick, life: &mut Lifecycle, job: &str, session: &str) -> Option<Node<Action>> {
    match life.concept(job)?.about().wickd.card? {
        WickdCard::Logins => Some(account::cards(wick, session, &life.recent(JOURNAL_LINES_SEARCHED))),
        WickdCard::JournalChain => {
            let limit = u64::try_from(bytes_from_kib(wick.parameter(&journal::JOURNAL_MOST))).unwrap_or(u64::MAX);
            let facts = life.journal_chain(limit).map(|(found, files)| ChainFacts {
                checked: found.checked,
                unchained: found.unchained,
                broken: found.broken,
                head: found.head,
                files,
            });
            Some(system::chain_card(facts.as_ref()))
        }
        WickdCard::TimetableApprovals => {
            let recent: Vec<String> = life
                .recent(JOURNAL_LINES_SEARCHED)
                .into_iter()
                .filter(|l| l.contains("schedule"))
                .map(|l| system::change_line(&l))
                .collect();
            let card = schedule::status(life.approvals(), &recent, life.schedule_note());
            life.clear_schedule_note();
            Some(card)
        }
    }
}

/// How many of the journal's newest lines the own-facts cards search.
const JOURNAL_LINES_SEARCHED: usize = 200;

async fn propose(req: HttpRequest, wick: web::Data<Wick>, job: web::Path<String>, form: Form) -> HttpResponse {
    let visitor = visitor(&req);
    if !Guard::csrf_ok(&visitor, &form) {
        return forged(&wick, &req);
    }
    let typed: Vec<(String, String)> = form.into_inner().into_iter().filter(|(k, _)| k != "csrf").collect();
    let shared = wick.clone();
    let id = job.into_inner();
    let made = blocking(move || {
        let now = shared.now();
        shared.life().propose(&id, &typed, Actor::Owner, now)
    })
    .await;
    match made {
        Some(Ok(plan)) => HttpResponse::SeeOther().insert_header((header::LOCATION, format!("/plans/{plan}"))).finish(),
        Some(Err(why)) => message(&wick, &req, "Not checked", &why, Status::Problem),
        None => message(&wick, &req, "Not checked", "wickd could not finish that request.", Status::Problem),
    }
}

async fn plan_page(req: HttpRequest, wick: web::Data<Wick>, plan: web::Path<String>) -> HttpResponse {
    let screen = {
        let life = wick.life();
        life.plan_screen(&plan, wick.now()).map(|screen| match life.plan(&plan) {
            Some(planned) if planned.job == schedule::JOB && planned.proposal.is_ready() => {
                Node::column(vec![screen, schedule::preview(&planned.approvals)])
            }
            _ => screen,
        })
    };
    match screen {
        Some(screen) => show(&wick, &req, "Plan", None, &screen),
        None => message_with(
            &wick,
            &req,
            StatusCode::NOT_FOUND,
            "No such plan",
            "That plan was applied, replaced by a newer change, or is too old. Check the settings again.",
        ),
    }
}

async fn apply(req: HttpRequest, wick: web::Data<Wick>, plan: web::Path<String>, form: Form) -> HttpResponse {
    act(&req, &wick, &form, Step::Apply(plan.into_inner())).await
}

async fn approve(req: HttpRequest, wick: web::Data<Wick>, plan: web::Path<String>, form: Form) -> HttpResponse {
    act(&req, &wick, &form, Step::Approve(plan.into_inner())).await
}

async fn keep(req: HttpRequest, wick: web::Data<Wick>, form: Form) -> HttpResponse {
    act(&req, &wick, &form, Step::Keep).await
}

async fn undo(req: HttpRequest, wick: web::Data<Wick>, form: Form) -> HttpResponse {
    act(&req, &wick, &form, Step::Undo).await
}

enum Step {
    Apply(String),
    Approve(String),
    Keep,
    Undo,
}

/// Apply, approve, keep or undo, for the logged-in owner. Applying or
/// approving a high-impact plan asks for the password again unless the
/// login (or the last confirmation) is within the re-authentication window
/// (docs/standard.md C-12).
async fn act(req: &HttpRequest, wick: &web::Data<Wick>, form: &Form, step: Step) -> HttpResponse {
    let who = visitor(req);
    if !Guard::csrf_ok(&who, form) {
        return forged(wick, req);
    }
    if let (Step::Apply(plan) | Step::Approve(plan), Visitor::Owner { session, .. }) = (&step, &who) {
        let high = wick.life().plan(plan).is_some_and(|p| p.proposal.impact() == Impact::High);
        if high && !wick.guard.fresh(session) {
            let password = form.iter().rev().find(|(k, _)| k == "password").map(|(_, v)| v.clone()).unwrap_or_default();
            if password.is_empty() {
                return confirm_page(wick, req, &step, None);
            }
            let source = req.peer_addr().map(|a| a.ip()).unwrap_or(IpAddr::from([0, 0, 0, 0]));
            let (shared, session) = (wick.clone(), session.clone());
            let tried = blocking(move || shared.guard.confirm(&session, source, &password)).await.unwrap_or(Login::Wrong);
            match tried {
                Login::Right => wick.life().note(&format!("the owner confirmed the password from {source} before a high-impact change")),
                Login::Wrong => {
                    wick.life().note(&format!("wrong password from {source} (asked again before a high-impact change)"));
                    return confirm_page(wick, req, &step, Some("That password is not right."));
                }
                Login::Paused { seconds, .. } | Login::Busy { seconds, .. } => {
                    return confirm_page(wick, req, &step, Some(&format!("Too many wrong passwords. Try again in {seconds} s.")));
                }
            }
        }
    }
    let shared = wick.clone();
    let done = blocking(move || {
        let now = shared.now();
        let mut life = shared.life();
        match step {
            Step::Apply(plan) => life.apply(&plan, Actor::Owner, now).map(outcome_says),
            Step::Approve(plan) => life.approve(&plan, now).map(outcome_says),
            Step::Keep => life.keep(Actor::Owner, now),
            Step::Undo => life.undo(Actor::Owner, now),
        }
    })
    .await;
    match done {
        Some(Ok(says)) => message(wick, req, "Done", &says, Status::Ok),
        Some(Err(why)) => message(wick, req, "Not done", &why, Status::Problem),
        None => message(wick, req, "Not done", "wickd could not finish that request.", Status::Problem),
    }
}

/// "Is it you?": the password again before a high-impact change runs.
fn confirm_page(wick: &Wick, req: &HttpRequest, step: &Step, problem: Option<&str>) -> HttpResponse {
    let on_submit = match step {
        Step::Apply(plan) => Action::Apply { plan: plan.clone() },
        Step::Approve(plan) => Action::Approve { plan: plan.clone() },
        _ => Action::open(""),
    };
    let field = Field::new(
        "password",
        "Your password",
        "re-authentication (docs/standard.md C-12)",
        "This change is high impact and your login is not fresh, so the password is asked again.",
        FieldKind::Secret { max_len: 256 },
        "",
    );
    let mut card = vec![
        Node::heading("Is it you?"),
        Node::body("This plan is high impact: it could cut someone off or open the router up. Type your password to apply it."),
    ];
    if let Some(problem) = problem {
        card.push(Node::row(vec![Node::badge("not applied", Status::Problem), Node::body(problem.to_string())]));
    }
    card.push(Node::Form { on_submit, fields: vec![field], submit: "Confirm and apply".into() });
    show(wick, req, "Confirm", None, &Node::column(vec![Node::title("Confirm with your password"), Node::card(card)]))
}

fn outcome_says(outcome: Outcome) -> String {
    match outcome {
        Outcome::Saved => "Saved. Nothing on the machine needed to change.".into(),
        Outcome::Applied { seconds } => {
            format!("Applied. Check that everything works, then press Keep within {seconds} s, or everything goes back.")
        }
        Outcome::WaitingForOwner => "This plan waits for the owner's approval.".into(),
    }
}

async fn old_item(req: HttpRequest, wick: web::Data<Wick>, path: web::Path<(String, usize)>) -> HttpResponse {
    let (layout_id, number) = path.into_inner();
    let found = {
        let life = wick.life();
        life.layouts().iter().find(|l| l.id == layout_id).and_then(|layout| {
            let (_, section, page) = layout.items().find(|(n, _, _)| *n == number)?;
            Some((layout.follows.clone().unwrap_or_else(|| layout.title.clone()), section.label.clone(), page.clone()))
        })
    };
    match found {
        Some((_, _, page)) if page.job.is_some() => {
            HttpResponse::SeeOther().insert_header((header::LOCATION, format!("/c/{}", page.job.unwrap_or_default()))).finish()
        }
        Some((product, section, page)) => {
            let body = Node::column(vec![
                Node::title(format!("{section} › {}", page.label)),
                Node::card(vec![
                    Node::badge("not planned", Status::Neutral),
                    Node::body(format!("{product} has this menu item; wick-router does not plan a job for it.")),
                    Node::body(format!("Why: {}", page.not_planned.unwrap_or_default())),
                    Node::muted("The full list, with sources, is in docs/parity.md."),
                ]),
            ]);
            show(&wick, &req, &page.label, None, &body)
        }
        None => message_with(&wick, &req, StatusCode::NOT_FOUND, "Not found", "There is no such menu item."),
    }
}

async fn lifecycle(req: HttpRequest, wick: web::Data<Wick>) -> HttpResponse {
    let body = {
        let life = wick.life();
        let parameters: Vec<_> = crate::config::PARAMETERS.iter().map(|p| (*p, wick.parameter(p))).collect();
        lifecycle_screen(&crate::places::all(&life), life.stage(), &parameters)
    };
    show(&wick, &req, "How a change happens", None, &body)
}

async fn login_page(req: HttpRequest, wick: web::Data<Wick>) -> HttpResponse {
    if matches!(visitor(&req), Visitor::Owner { .. }) {
        return HttpResponse::SeeOther().insert_header((header::LOCATION, "/")).finish();
    }
    login_form(&wick, None)
}

fn login_form(wick: &Wick, problem: Option<&str>) -> HttpResponse {
    let Ok(token) = secrets::token() else { return HttpResponse::InternalServerError().body("wickd could not make a security token.") };
    let mut body = String::from("<!doctype html><html lang=\"en\"><head><meta charset=\"utf-8\"><meta name=\"viewport\" content=\"width=device-width, initial-scale=1\"><title>Log in · wick-router</title><link rel=\"stylesheet\" href=\"/style.css\"></head><body><div class=\"frame simple\"><main><section class=\"card\"><h1>wick-router</h1>");
    if !wick.guard.has_password() {
        body.push_str("<p>No admin password is set, so nobody can log in yet. On the router, run <code>wickd password</code>, then start wickd again.</p>");
    } else {
        if let Some(problem) = problem {
            body.push_str(&format!("<p><span class=\"badge problem\">not logged in</span> {}</p>", escape(problem)));
        }
        body.push_str(&format!("<form method=\"post\" action=\"/login\" class=\"settings\"><input type=\"hidden\" name=\"csrf\" value=\"{token}\"><div class=\"field\"><label for=\"password\">Password</label><input type=\"password\" id=\"password\" name=\"password\" autocomplete=\"current-password\" required maxlength=\"256\"></div><button class=\"primary\" type=\"submit\">Log in</button></form>"));
    }
    body.push_str("</section></main></div></body></html>");
    HttpResponse::Ok()
        .insert_header((header::SET_COOKIE, set_cookie(LOGIN_COOKIE, &token, "/login")))
        .content_type("text/html; charset=utf-8")
        .body(body)
}

async fn login(req: HttpRequest, wick: web::Data<Wick>, form: Form) -> HttpResponse {
    let source = req.peer_addr().map(|a| a.ip()).unwrap_or(IpAddr::from([0, 0, 0, 0]));
    let sent = form.iter().rev().find(|(k, _)| k == "csrf").map(|(_, v)| v.clone()).unwrap_or_default();
    let expected = cookie(req.headers(), LOGIN_COOKIE).unwrap_or_default();
    if expected.is_empty() || !secrets::same(expected.as_bytes(), sent.as_bytes()) {
        return login_form(&wick, Some("The login form had expired. Try again."));
    }
    let password = form.iter().rev().find(|(k, _)| k == "password").map(|(_, v)| v.clone()).unwrap_or_default();
    let shared = wick.clone();
    let tried = blocking(move || shared.guard.login(source, &password)).await.unwrap_or(Login::Wrong);
    match tried {
        Login::Right => {}
        Login::Wrong => {
            wick.life().note(&format!("wrong password from {source}"));
            return login_form(&wick, Some("That password is not right."));
        }
        Login::Paused { seconds, tell } => {
            if tell {
                wick.life()
                    .note(&format!("logins from {source} pause for {seconds} s after wrong passwords (further refusals are not written)"));
            }
            return login_form(&wick, Some(&format!("Too many wrong passwords from this address. Try again in {seconds} s.")));
        }
        Login::Busy { seconds, tell } => {
            if tell {
                wick.life().note("too many login attempts from all addresses this minute; logins wait (further refusals are not written)");
            }
            return login_form(&wick, Some(&format!("Too many login attempts right now, from anywhere. Try again in {seconds} s.")));
        }
    }
    let Ok(session) = wick.guard.start_session(source) else { return login_form(&wick, Some("wickd could not start a session.")) };
    wick.life().note(&format!("the owner logged in from {source}"));
    HttpResponse::SeeOther()
        .insert_header((header::LOCATION, "/"))
        .append_header((header::SET_COOKIE, set_cookie(SESSION_COOKIE, &session, "/")))
        .append_header((header::SET_COOKIE, clear_cookie(LOGIN_COOKIE, "/login")))
        .finish()
}

async fn logout(req: HttpRequest, wick: web::Data<Wick>, form: Form) -> HttpResponse {
    let visitor = visitor(&req);
    if !Guard::csrf_ok(&visitor, &form) {
        return forged(&wick, &req);
    }
    if let Visitor::Owner { session, .. } = &visitor {
        wick.guard.end_session(session);
    }
    HttpResponse::SeeOther()
        .insert_header((header::LOCATION, "/login"))
        .append_header((header::SET_COOKIE, clear_cookie(SESSION_COOKIE, "/")))
        .finish()
}

async fn prefs(req: HttpRequest, wick: web::Data<Wick>, form: Form) -> HttpResponse {
    if !Guard::csrf_ok(&visitor(&req), &form) {
        return forged(&wick, &req);
    }
    let value = |key: &str| form.iter().rev().find(|(k, _)| k == key).map(|(_, v)| v.clone()).unwrap_or_default();
    let layout = value("layout");
    let theme = value("theme");
    let mut response = HttpResponse::SeeOther();
    response.insert_header((header::LOCATION, "/"));
    if wick.life().layouts().iter().any(|l| l.id == layout) {
        response.append_header((header::SET_COOKIE, set_cookie("wick_layout", &layout, "/")));
    }
    if ["auto", "light", "dark"].contains(&theme.as_str()) {
        response.append_header((header::SET_COOKIE, set_cookie("wick_theme", &theme, "/")));
    }
    response.finish()
}

async fn style(wick: web::Data<Wick>) -> HttpResponse {
    HttpResponse::Ok().content_type("text/css; charset=utf-8").body(wick.css.clone())
}

async fn script() -> HttpResponse {
    HttpResponse::Ok().content_type("text/javascript; charset=utf-8").body(html::KEEP_SCRIPT)
}
