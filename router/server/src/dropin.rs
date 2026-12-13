//! Bringing a DD-WRT router's settings across (architecture A146): the
//! owner gives wickd what DD-WRT printed or saved, and gets one plan per
//! job to read, apply and keep. Nothing is applied here.
//!
//! | Route | What it does |
//! |---|---|
//! | `GET /import/dd-wrt` | the form: paste `nvram show`, or choose `nvrambak.bin` |
//! | `POST /import/dd-wrt` | read it, fill in each job's form, make each job's plan, show them all |
//!
//! And the MCP tool `import_dd_wrt` (scope `plan`, [`for_agent`]): the same
//! reading and plans for an agent, text form only, each plan the agent's
//! own (it then uses `apply` like any plan it proposed; a high-impact one
//! waits for the owner).
//!
//! Who may: the logged-in owner only, like `/backups`; the guard sends
//! anyone else to the login page, and an agent's token never reaches these
//! routes. The form carries its CSRF token.
//!
//! What happens, step by step ([`import`]):
//!
//! 1. `wick_router::dropin::nvram` reads the pairs (text or backup file).
//! 2. `wick_router::dropin::dd_wrt` turns them into settings for each job's
//!    form, and lists every DD-WRT setting left out, with why.
//! 3. Each job is looked at (outside the lock, as every page does), and
//!    its settings are checked against its form as it is now
//!    (`JobImport::fit`): what the form here does not take is left out with
//!    why, what already has the value is skipped.
//! 4. Each job's settings go through [`Lifecycle::propose`], exactly as if
//!    the owner had typed them on the job's page: the job reads them into
//!    its own settings type, checks them, and its way plans.
//!
//! Secrets: the Wi-Fi password and a provider login go into the plans
//! (that is what plans are for) and are shown as "(hidden)" here, on the
//! plan pages and to an agent. The admin password is never imported.
//!
//! Applying one plan forgets the others (they were made against the router
//! as it was, `lifecycle.rs`), so the page says: apply one, keep it, bring
//! the same file again; what already matches is skipped.

use std::time::Duration;

use actix_web::http::{header, StatusCode};
use actix_web::{web, HttpMessage, HttpRequest, HttpResponse};
use serde_json::{json, Value};
use wick_core::{Action, ColumnName, Impact, Node, Status};
use wick_router::dropin::nvram::{Form, Nvram, LARGEST_INPUT};
use wick_router::dropin::{dd_wrt, LeftOut};

use crate::guard::{Guard, Visitor};
use crate::html::escape;
use crate::lifecycle::{Actor, Lifecycle};
use crate::text::clean;
use crate::wick::Wick;

/// This file, for the lifecycle view.
pub const SOURCE: &str = file!();

/// The address of the form.
pub const PATH: &str = crate::gate::IMPORT_PATH;

/// The most names listed on the page or to an agent in one list of names
/// (hardware facts, names with no rule): a full DD-WRT nvram has a
/// thousand or more.
const MOST_NAMES_SHOWN: usize = 400;

/// The DD-WRT import add-on.
#[cfg(feature = "ddwrt-import")]
pub const ADDON: crate::addons::AddOn = crate::addons::AddOn { name: "ddwrt-import", view: None, routes };

pub fn routes(config: &mut web::ServiceConfig) {
    // The upload's own body limit (K-27): a whole DD-WRT settings file and
    // its form. The guard lets only a logged-in owner's post be this large.
    config.service(
        web::resource(PATH)
            .app_data(web::PayloadConfig::new(crate::gate::IMPORT_MOST))
            .route(web::get().to(form))
            .route(web::post().to(upload)),
    );
}

/// One job's part of an import, as the page and an agent see it.
#[derive(Clone, Debug)]
pub struct Made {
    pub job: String,
    pub title: String,
    /// The plan's id; `None` when nothing needed to change.
    pub plan: Option<String>,
    pub ready: bool,
    pub impact: Impact,
    pub steps: usize,
    pub problems: Vec<String>,
    /// (label, value as shown, DD-WRT names); secrets already "(hidden)".
    pub settings: Vec<(String, String, String)>,
    /// Labels of settings that already had the value.
    pub same: Vec<String>,
}

/// Everything an import made and left out.
#[derive(Clone, Debug, Default)]
pub struct Imported {
    pub pairs: usize,
    pub form: Option<Form>,
    pub made: Vec<Made>,
    pub left_out: Vec<LeftOut>,
    pub understood: Vec<LeftOut>,
    pub hardware: Vec<String>,
    pub not_read: Vec<String>,
    pub notes: Vec<String>,
}

/// Read DD-WRT's settings and make each job's plan, by `by`. Blocking (it
/// looks at each job): call it off the web server's thread.
pub fn import(wick: &Wick, nvram: &Nvram, by: Actor) -> Imported {
    let found = dd_wrt::import(nvram);
    for job in &found.jobs {
        wick.look_first(job.job);
    }
    let now = wick.now();
    let mut life = wick.life();
    let mut imported = Imported {
        pairs: nvram.len(),
        form: Some(nvram.form()),
        understood: found.understood.clone(),
        hardware: found.hardware.clone(),
        not_read: found.not_read.clone(),
        notes: found.notes.clone(),
        left_out: found.left_out.clone(),
        made: Vec::new(),
    };
    // A part that comes after another job's plan (the pool and the doors,
    // after the Home network's) waits, with why, while that plan is not kept
    // (NET-25).
    let mut changed = std::collections::BTreeSet::new();
    for job in &found.jobs {
        let Some(concept) = life.concept(job.job) else {
            imported.left_out.push(LeftOut::new(job.job, "this job is not built on this router."));
            continue;
        };
        let (title, fields) = (concept.about().title.to_string(), concept.fields());
        let fit = job.fit_after(&fields, &mut changed);
        imported.left_out.extend(fit.refused.iter().cloned());
        let label = |key: &str| fields.iter().find(|f| f.key == key).map_or_else(|| key.to_string(), |f| f.label.clone());
        let settings = job
            .settings
            .iter()
            .filter(|s| fit.typed.iter().any(|(k, _)| k == s.key()))
            .map(|s| (label(s.key()), s.shown(), s.from().join(", ")))
            .collect();
        let mut made = Made {
            job: job.job.to_string(),
            title,
            plan: None,
            ready: true,
            impact: Impact::Low,
            steps: 0,
            problems: Vec::new(),
            settings,
            same: fit.same.clone(),
        };
        if !fit.typed.is_empty() {
            match propose(&mut life, job.job, &fit.typed, by, now) {
                Ok((plan, ready, impact, steps, problems)) => {
                    (made.plan, made.ready, made.impact, made.steps, made.problems) = (Some(plan), ready, impact, steps, problems);
                }
                Err(why) => (made.ready, made.problems) = (false, vec![why]),
            }
        }
        imported.made.push(made);
    }
    // More plans than "Most plans kept" forgets the oldest: say so.
    for made in &mut imported.made {
        if made.plan.as_deref().is_some_and(|p| life.plan(p).is_none()) {
            made.plan = None;
            made.ready = false;
            made.problems.push("This plan was forgotten: more plans were made than \"Most plans kept\" holds. Apply the ones above, then bring the file again.".into());
        }
    }
    drop(life);
    let plans = imported.made.iter().filter(|m| m.plan.is_some()).count();
    wick.note(&format!("{} brought DD-WRT settings across ({} read): {plans} plan(s) made, nothing applied", by.says(), imported.pairs));
    imported
}

type Proposed = (String, bool, Impact, usize, Vec<String>);

fn propose(life: &mut Lifecycle, job: &str, typed: &[(String, String)], by: Actor, now: Duration) -> Result<Proposed, String> {
    let plan = life.propose(job, typed, by, now)?;
    let planned = life.plan(&plan).ok_or("The plan disappeared.")?;
    let proposal = &planned.proposal;
    let problems = proposal.problems().iter().map(|p| p.says.clone()).collect();
    let impact = proposal.impact();
    Ok((plan.clone(), proposal.is_ready(), impact, proposal.plan().steps.len(), problems))
}

/// The logged-in owner, or `None` for anyone else.
fn owner(req: &HttpRequest) -> Option<Visitor> {
    req.extensions().get::<Visitor>().cloned().filter(|v| matches!(v, Visitor::Owner { .. }))
}

/// A plan's impact in one word, as the MCP tools say it (black-box L5):
/// `low` or `high`.
fn impact_word(impact: Impact) -> &'static str {
    match impact {
        Impact::Low => "low",
        Impact::High => "high",
    }
}

/// A refused upload: a page that says why, with the status code that says
/// the kind (black-box L4: a person's form is answered with a page).
async fn refused(wick: &web::Data<Wick>, req: &HttpRequest, code: StatusCode, says: &str) -> HttpResponse {
    let body = Node::column(vec![wick_core::screen::message_screen("Refused", says, Status::Problem)]);
    let mut response = crate::pages::show(wick, req, "Refused", None, body).await;
    *response.status_mut() = code;
    response
}

/// The form: a box to paste `nvram show` into, or a file. Plain HTML (a
/// file input is not one of the fields jobs declare), like `/backups`.
async fn form(req: HttpRequest, wick: web::Data<Wick>) -> HttpResponse {
    let head = crate::html::bare_page_start("Settings from DD-WRT", crate::html::theme_of(&req).as_deref(), "", crate::guard::role(&req));
    let Some(owner) = owner(&req) else {
        return refused(&wick, &req, StatusCode::FORBIDDEN, "Only the logged-in owner may bring settings across.").await;
    };
    let csrf = escape(owner.csrf());
    let body = format!(
        "{head}<div class=\"frame simple\"><main id=\"main\"><div class=\"column\"><h1>Bring your settings across from DD-WRT</h1></div><section class=\"card\"><p>DD-WRT keeps every setting as a name and a value. Give wick-router those, and it fills in each job's form the way DD-WRT had it, then shows you one plan per job. <strong>Nothing changes until you open a plan and apply it.</strong> Your admin password is never brought across; the Wi-Fi password is, and is shown as (hidden) everywhere.</p><p>Two ways to get them from DD-WRT: <em>Administration › Commands</em>, run <code>nvram show</code> and copy what it prints; or <em>Administration › Backup</em>, Backup, which saves <code>nvrambak.bin</code>. The backup file is the surer of the two: in the text, a setting that runs over several lines (a script) cannot always be told apart from the next one.</p><form method=\"post\" action=\"{PATH}\" enctype=\"multipart/form-data\" class=\"settings\"><input type=\"hidden\" name=\"csrf\" value=\"{csrf}\"><div class=\"field\"><label for=\"pasted\">What nvram show printed</label><textarea id=\"pasted\" name=\"pasted\" rows=\"10\" spellcheck=\"false\" aria-describedby=\"pasted-note\"></textarea><p class=\"muted\" id=\"pasted-note\">Or leave this empty and choose the file below.</p></div><div class=\"field\"><label for=\"file\">Or the backup file</label><input type=\"file\" id=\"file\" name=\"file\" accept=\".bin,.txt,text/plain,application/octet-stream\"></div><p class=\"muted\">Up to 1 MiB of settings is read.</p><button class=\"primary\" type=\"submit\">Read and show the plans</button></form><p><a href=\"/c/backup\">Back to Backup</a></p></section></main></div></body></html>"
    );
    HttpResponse::Ok().content_type("text/html; charset=utf-8").insert_header((header::CACHE_CONTROL, "no-store")).body(body)
}

async fn upload(req: HttpRequest, wick: web::Data<Wick>, body: web::Bytes) -> HttpResponse {
    let Some(owner) = owner(&req) else {
        return refused(&wick, &req, StatusCode::FORBIDDEN, "Only the logged-in owner may bring settings across.").await;
    };
    let content_type = req.headers().get(header::CONTENT_TYPE).and_then(|v| v.to_str().ok()).unwrap_or_default();
    let parts = crate::backups::boundary_of(content_type, PATH).and_then(|boundary| parts(&body, &boundary));
    let parts = match parts {
        Ok(parts) => parts,
        Err(why) => return refused(&wick, &req, StatusCode::BAD_REQUEST, &why).await,
    };
    let csrf: Vec<(String, String)> =
        parts.iter().filter(|(k, _)| k == "csrf").map(|(k, v)| (k.clone(), String::from_utf8_lossy(v).into_owned())).collect();
    if !Guard::csrf_ok(&owner, &csrf) {
        return refused(&wick, &req, StatusCode::FORBIDDEN, crate::pages::FORGED).await;
    }
    let part = |key: &str| parts.iter().rev().find(|(k, _)| k == key).map(|(_, v)| v.as_slice()).unwrap_or_default();
    let given = if part("pasted").iter().all(u8::is_ascii_whitespace) { part("file") } else { part("pasted") };
    let nvram = match Nvram::read(given) {
        Ok(nvram) => nvram,
        Err(why) => {
            // A refusal is not 200 (BB-10, BB-15): too large is 413, anything
            // else that cannot be read is 422.
            let code = if given.len() > LARGEST_INPUT { StatusCode::PAYLOAD_TOO_LARGE } else { StatusCode::UNPROCESSABLE_ENTITY };
            return crate::pages::message_with(&wick, &req, code, "Not read", &why).await;
        }
    };
    let shared = wick.clone();
    let made = web::block(move || import(&shared, &nvram, Actor::Owner)).await;
    match made {
        Ok(imported) => crate::pages::show(&wick, &req, "Settings from DD-WRT", None, page(&imported)).await,
        Err(_) => {
            let says = "wickd could not finish that request.";
            crate::pages::message_with(&wick, &req, StatusCode::INTERNAL_SERVER_ERROR, "Not done", says).await
        }
    }
}

/// Each part of a `multipart/form-data` body (RFC 7578) as `(name, bytes)`:
/// like `backups::form_parts`, but bytes, because a backup file is binary.
fn parts(body: &[u8], boundary: &str) -> Result<Vec<(String, Vec<u8>)>, String> {
    let delimiter = format!("\r\n--{boundary}");
    let mut rest = body.strip_prefix(format!("--{boundary}").as_bytes()).ok_or("The form does not start with its boundary.")?;
    let mut parts = Vec::new();
    while !rest.starts_with(b"--") {
        rest = rest.strip_prefix(b"\r\n").ok_or("A part of the form does not start on its own line.")?;
        let head_end = find(rest, b"\r\n\r\n").ok_or("A part of the form has no blank line after its headers.")?;
        let head = std::str::from_utf8(&rest[..head_end]).map_err(|_| "A part's headers are not text.")?;
        let content = &rest[head_end + 4..];
        let end = find(content, delimiter.as_bytes()).ok_or("A part of the form has no end.")?;
        let name = head
            .lines()
            .filter(|line| line.to_ascii_lowercase().starts_with("content-disposition:"))
            .find_map(crate::backups::part_name)
            .ok_or("A part of the form has no name.")?;
        parts.push((name, content[..end].to_vec()));
        rest = &content[end + delimiter.len()..];
    }
    Ok(parts)
}

fn find(haystack: &[u8], needle: &[u8]) -> Option<usize> {
    haystack.windows(needle.len()).position(|w| w == needle)
}

fn form_words(form: Option<Form>) -> &'static str {
    match form {
        Some(Form::Backup) => "the backup file",
        _ => "the text from nvram show",
    }
}

/// The page: what was read, each job's plan in the order to apply them,
/// and every setting left out with why.
pub fn page(imported: &Imported) -> Node<Action> {
    let mut cards = vec![
        Node::title("Settings from DD-WRT"),
        Node::card(vec![
            Node::body(format!(
                "Read {} settings from {}. Nothing has changed on this router. {}",
                imported.pairs,
                form_words(imported.form),
                summary(&imported.made)
            )),
            Node::body("Open a plan, read it, apply it, keep it; then the next. Applying one plan makes the others stale (they were made against the router as it was), so wick forgets them: after you keep one, bring the same settings here again. What already matches is skipped."),
            Node::muted("A list (doors, fixed addresses, roads) is replaced by DD-WRT's, not added to; each plan shows the lines that go. The Wi-Fi password and logins are carried into the plans and shown as (hidden). The admin password is never brought across."),
        ]),
    ];
    for made in &imported.made {
        cards.push(job_card(made));
    }
    if !imported.left_out.is_empty() {
        cards.push(Node::card(vec![
            Node::heading(format!("Left out ({})", imported.left_out.len())),
            Node::muted("Settings that did not come across, and why. Set the ones you want on their pages."),
            reasons(&imported.left_out),
        ]));
    }
    if !imported.understood.is_empty() {
        cards.push(Node::card(vec![
            Node::heading(format!("Read, nothing to bring ({})", imported.understood.len())),
            Node::muted("Off in DD-WRT, or something wick does without a setting."),
            reasons(&imported.understood),
        ]));
    }
    if !imported.hardware.is_empty() {
        cards.push(Node::card(vec![
            Node::heading(format!("Facts about the old router ({})", imported.hardware.len())),
            Node::muted(
                "Its radio calibration, its own hardware addresses, the board and the build: they describe that device, not your settings.",
            ),
            Node::body(names(&imported.hardware)),
        ]));
    }
    if !imported.not_read.is_empty() {
        cards.push(Node::card(vec![
            Node::heading(format!("No rule for these ({})", imported.not_read.len())),
            Node::muted("The importer has no rule for these names; most are DD-WRT's own defaults. Their values are not shown (one could be a password)."),
            Node::body(names(&imported.not_read)),
        ]));
    }
    if !imported.notes.is_empty() {
        // Plain text, never Markdown: a note can hold a setting's name from
        // the file, and a name like `[x](https://...)` must not become a
        // link on an admin page (docs/board SEC-4).
        let mut card = vec![Node::heading("While reading")];
        card.extend(imported.notes.iter().map(|n| Node::body(n.clone())));
        cards.push(Node::card(card));
    }
    Node::column(cards)
}

/// How many jobs have a plan ready, how many need a change first (their
/// plan has problems and cannot run), and how many already match
/// (docs/board UI-12).
fn summary(made: &[Made]) -> String {
    let ready = made.iter().filter(|m| m.plan.is_some() && m.ready).count();
    let problems = made.iter().filter(|m| !m.ready).count();
    let same = made.iter().filter(|m| m.plan.is_none() && m.ready).count();
    let count = |n: usize, one: &str, many: &str| format!("{n} {}", if n == 1 { one } else { many });
    format!(
        "{} to read below, in the order to apply them; {} first; {}.",
        count(ready, "plan ready", "plans ready"),
        count(problems, "job needs a change", "jobs need a change"),
        count(same, "already matches", "already match")
    )
}

fn job_card(made: &Made) -> Node<Action> {
    let badge = match (&made.plan, made.ready) {
        (None, true) => Node::badge("already matches", Status::Ok),
        (Some(_), true) => Node::badge(format!("plan ready: {} step(s), {} impact", made.steps, impact_word(made.impact)), Status::Ok),
        (_, false) => Node::badge("problems", Status::Problem),
    };
    let mut children = vec![Node::heading(made.title.clone()), badge];
    if !made.settings.is_empty() {
        let rows = made
            .settings
            .iter()
            .map(|(label, value, from)| vec![Node::body(label.clone()), Node::code(value.clone()), Node::muted(from.clone())])
            .collect();
        children.push(Node::Table {
            columns: vec![
                ColumnName::new("Setting", "field"),
                ColumnName::new("New value", "value"),
                ColumnName::new("From DD-WRT", "nvram name"),
            ],
            rows,
        });
    }
    if !made.same.is_empty() {
        children.push(Node::muted(format!("Already the same: {}.", made.same.join(", "))));
    }
    for problem in &made.problems {
        children.push(Node::text(problem.clone(), wick_core::TextRole::Body));
    }
    // A plan with problems cannot run: only a ready one is offered; a job
    // with problems is changed on its own page, linked below.
    if let (Some(plan), true) = (&made.plan, made.ready) {
        children.push(Node::link("Open this plan", Action::OpenPlan { plan: plan.clone() }));
    }
    children.push(Node::link(format!("Open the {} page", made.title), Action::open(&made.job)));
    Node::card(children)
}

fn reasons(list: &[LeftOut]) -> Node<Action> {
    let rows = list.iter().map(|l| vec![Node::code(l.key.clone()), Node::body(l.why.clone())]).collect();
    Node::Table { columns: vec![ColumnName::new("DD-WRT setting", "nvram name"), ColumnName::new("Why", "reason")], rows }
}

fn names(list: &[String]) -> String {
    let more = list.len().saturating_sub(MOST_NAMES_SHOWN);
    let mut text = list.iter().take(MOST_NAMES_SHOWN).map(String::as_str).collect::<Vec<_>>().join(" ");
    if more > 0 {
        text.push_str(&format!(" … and {more} more"));
    }
    text
}

/// The MCP tool: read `nvram show` text and make each job's plan as the
/// agent's own. Returns the text for the model, the same facts as data,
/// and whether it is an error. Values from the file are data, never
/// instructions: every string is cleaned like any value from the network.
pub async fn for_agent(wick: &web::Data<Wick>, text: String, agent: Actor) -> (String, Value, bool) {
    let nvram = match Nvram::from_text(&text) {
        Ok(nvram) => nvram,
        Err(why) => return (clean(&why), json!({ "refused": clean(&why) }), true),
    };
    let shared = wick.clone();
    let Ok(imported) = web::block(move || import(&shared, &nvram, agent)).await else {
        let why = "wickd could not finish the import.";
        return (why.into(), json!({ "refused": why }), true);
    };
    let plans: Vec<Value> = imported
        .made
        .iter()
        .map(|m| {
            json!({
                "job": m.job,
                "plan": m.plan,
                "ready": m.ready,
                "impact": impact_word(m.impact),
                "steps": m.steps,
                "problems": m.problems.iter().map(|p| clean(p)).collect::<Vec<_>>(),
                "settings": m.settings.iter().map(|(label, value, from)| json!({ "setting": clean(label), "value": clean(value), "from": clean(from) })).collect::<Vec<_>>(),
                "already_the_same": m.same,
            })
        })
        .collect();
    let reasons = |list: &[LeftOut]| list.iter().map(|l| json!({ "setting": clean(&l.key), "why": clean(&l.why) })).collect::<Vec<_>>();
    let first_names = |list: &[String]| list.iter().take(MOST_NAMES_SHOWN).map(|n| clean(n)).collect::<Vec<_>>();
    let mut lines = vec![format!(
        "Read {} DD-WRT settings. Nothing has run. Plans, in the order to apply them (applying one forgets the others: import again after each keep):",
        imported.pairs
    )];
    for m in &imported.made {
        let state = match (&m.plan, m.ready) {
            (None, true) => "already matches".to_string(),
            (Some(plan), true) => format!("plan {plan}, {} step(s), {} impact", m.steps, impact_word(m.impact)),
            (_, false) => format!("problems: {}", m.problems.iter().map(|p| clean(p)).collect::<Vec<_>>().join(" ")),
        };
        lines.push(format!("- {}: {state}", m.job));
    }
    lines.push(format!(
        "Left out: {}; read with nothing to bring: {}; hardware facts: {}; no rule: {}.",
        imported.left_out.len(),
        imported.understood.len(),
        imported.hardware.len(),
        imported.not_read.len()
    ));
    for l in &imported.left_out {
        lines.push(format!("- left out {}: {}", clean(&l.key), clean(&l.why)));
    }
    let data = json!({
        "read": imported.pairs,
        "plans": plans,
        "left_out": reasons(&imported.left_out),
        "understood": reasons(&imported.understood),
        "hardware": first_names(&imported.hardware),
        "not_read": first_names(&imported.not_read),
        "not_read_count": imported.not_read.len(),
    });
    (lines.join("\n"), data, false)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_form_with_a_binary_file_gives_each_part_as_bytes() {
        let mut body = b"--q\r\nContent-Disposition: form-data; name=\"csrf\"\r\n\r\nabc\r\n--q\r\nContent-Disposition: form-data; name=\"file\"; filename=\"nvrambak.bin\"\r\nContent-Type: application/octet-stream\r\n\r\n".to_vec();
        body.extend_from_slice(b"DD-WRT\x01\x00\x01a\x02\x00\xff\r");
        body.extend_from_slice(b"\r\n--q--\r\n");
        let found = parts(&body, "q").unwrap_or_default();
        assert_eq!(found.len(), 2);
        assert_eq!(found[0], ("csrf".to_string(), b"abc".to_vec()));
        assert_eq!(found[1].1, b"DD-WRT\x01\x00\x01a\x02\x00\xff\r", "bytes kept whole, a lone CR inside too");
        assert!(parts(b"no boundary", "q").is_err());
        assert!(parts(b"--q\r\nContent-Disposition: form-data; name=\"x\"\r\n\r\nno end", "q").is_err());
    }

    fn made(job: &str, plan: Option<&str>, ready: bool) -> Made {
        Made {
            job: job.into(),
            title: job.into(),
            plan: plan.map(str::to_string),
            ready,
            impact: Impact::Low,
            steps: 1,
            problems: if ready { Vec::new() } else { vec!["Write it like Europe/Berlin.".into()] },
            settings: Vec::new(),
            same: Vec::new(),
        }
    }

    #[test]
    fn the_summary_counts_ready_plans_and_problems_apart_and_a_problem_offers_its_page() {
        let mut list = vec![made("wireless-network", Some("p-01"), true), made("dns", None, true)];
        list.extend(["system", "time-server", "uplink", "doors", "devices"].map(|job| made(job, Some("p-02"), false)));
        let imported = Imported { pairs: 13, form: Some(Form::Text), made: list, ..Imported::default() };
        let text = crate::text::render(&page(&imported));
        assert!(
            text.contains("1 plan ready to read below, in the order to apply them; 5 jobs need a change first; 1 already matches."),
            "{text}"
        );
        let mut html = String::new();
        crate::html::node(&page(&imported), "token", &mut html);
        assert_eq!(html.matches("/plans/").count(), 1, "only a ready plan is offered: {html}");
    }

    #[test]
    fn a_note_from_the_file_is_text_never_a_link() {
        let imported = Imported {
            notes: vec!["[Sign_in_again](https://e.example/login): its value is not text; it was not read.".into()],
            ..Imported::default()
        };
        let mut html = String::new();
        crate::html::node(&page(&imported), "token", &mut html);
        assert!(!html.contains("<a") && html.contains("[Sign_in_again](https://e.example/login)"), "{html}");
    }

    #[test]
    fn the_page_shows_secrets_hidden_and_every_left_out_setting_with_why() {
        let imported = Imported {
            pairs: 3,
            form: Some(Form::Text),
            made: vec![Made {
                job: "wireless-network".into(),
                title: "Wireless network".into(),
                plan: Some("p-00".into()),
                ready: true,
                impact: Impact::High,
                steps: 2,
                problems: Vec::new(),
                settings: vec![("Password".into(), wick_router::dropin::HIDDEN.into(), "wlan0_wpa_psk".into())],
                same: vec!["Channel".into()],
            }],
            left_out: vec![LeftOut::new("http_passwd", "never imported")],
            ..Imported::default()
        };
        let text = crate::text::render(&page(&imported));
        assert!(text.contains("(hidden)") && text.contains("http_passwd") && text.contains("never imported"), "{text}");
        assert!(text.contains("Already the same: Channel"));
    }

    /// NET-25's page half: on this router's forms, the address pool from
    /// DD-WRT's own LAN waits for the Home network plan, says why, and
    /// names no wrong network.
    #[test]
    fn the_import_page_says_the_pool_waits_for_the_home_network_plan() {
        let (wick, folder) = crate::handler_tests::wick("dropin-after");
        let nvram = Nvram::from_pairs(&[
            ("lan_ipaddr", "192.168.50.1"),
            ("lan_netmask", "255.255.255.0"),
            ("dhcp_start", "100"),
            ("dhcp_num", "50"),
        ]);
        let imported = import(&wick, &nvram, Actor::Owner);
        let _ = std::fs::remove_dir_all(folder);
        let text = crate::text::render(&page(&imported));
        assert!(text.contains("192.168.50.1/24"), "the pool says it waits for the Home network plan: {text}");
        assert!(!text.contains("10.77.0.1/24"), "and names no wrong network: {text}");
    }
}
