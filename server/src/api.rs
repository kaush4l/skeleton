//! The JSON API: the same facts as the pages, for scripts.
//!
//! - `GET /api/jobs`: every job, built or planned, with its ways.
//! - `GET /api/jobs/{id}`: one job: its declaration, ways (each change with
//!   its impact), settings
//!   form (secrets never filled in), its page as text, and what was read.
//!
//! Read-only. It needs a login (the session cookie) or the MCP token; the
//! device list and usage need, for a token, the owner's word that it may
//! see who is at home (`people_tokens`, as through MCP). Text
//! that came from the network is cleaned (control characters removed,
//! length capped) before it is sent.

use actix_web::{web, HttpMessage, HttpRequest, HttpResponse};
use serde_json::{json, Value};
use wick_core::Answer;
use wick_router::journal::{Kind, NO_PLAN};
use wick_router::registry;

use crate::guard::Visitor;
use crate::text::{clean, render};
use crate::wick::Wick;

pub fn routes(config: &mut web::ServiceConfig) {
    config.route("/api/jobs", web::get().to(list)).route("/api/jobs/{id}", web::get().to(one));
    // The state view's page and its API, both drawn by `state.rs` (ST-6, ST-7).
    config.configure(crate::state::routes);
}

async fn list(wick: web::Data<Wick>) -> HttpResponse {
    let shared = wick.clone();
    let built = web::block(move || {
        let life = shared.life();
        life
            .concepts()
            .iter()
            .map(|c| {
                let about = c.about();
                let ways: Vec<Value> = c
                    .ways()
                    .iter()
                    .map(|w| json!({ "id": w.about.id, "title": w.about.title, "active": w.active, "available": w.missing.is_empty() }))
                    .collect();
                json!({ "id": about.id, "title": about.title, "expert": about.expert, "summary": about.summary, "built": true, "ways": ways })
            })
            .collect::<Vec<Value>>()
    })
    .await;
    let Ok(mut jobs) = built else {
        return HttpResponse::InternalServerError().json(json!({ "error": "wickd could not finish that request." }));
    };
    jobs.extend(
        registry::PLANNED
            .iter()
            .map(|a| json!({ "id": a.id, "title": a.title, "expert": a.expert, "summary": a.summary, "built": false, "ways": [] })),
    );
    HttpResponse::Ok().json(json!({ "jobs": jobs }))
}

async fn one(req: HttpRequest, wick: web::Data<Wick>, id: web::Path<String>) -> HttpResponse {
    let id = id.into_inner();
    // An agent's token sees who is at home only with the owner's word,
    // as through MCP (K-1, decision A99, docs/standard.md D-10).
    let agent = match req.extensions().get::<Visitor>() {
        Some(Visitor::Agent { token, .. }) => Some(token.clone()),
        _ => None,
    };
    if let Some(token) = agent.filter(|_| crate::mcp::is_personal(&id)) {
        let (shared, job) = (wick.clone(), id.clone());
        let granted = web::block(move || {
            let granted = shared.guard.dev() || crate::config::people_tokens(&shared.settings).contains(&token);
            let said = if granted {
                "allowed: personal data, the owner let this token see who is at home"
            } else {
                "refused: the owner has not let this token see who is at home"
            };
            let _ = shared.journal.note_as(Kind::Door, NO_PLAN, &format!("agent (token {token}) read /api/jobs/{job}: {said}"));
            granted
        })
        .await
        .unwrap_or(false);
        if !granted {
            return HttpResponse::Forbidden().json(json!({ "error": crate::mcp::PEOPLE_REFUSED }));
        }
    }
    let shared = wick.clone();
    let answer = web::block(move || {
        shared.look_first(&id);
        let now = shared.now();
        let mut life = shared.life();
        let answers = life.look(&id, now)?;
        let concept = life.concept(&id)?;
        let about = concept.about();
        let fields: Vec<Value> = concept
            .fields()
            .iter()
            .map(|f| json!({ "key": f.key, "label": f.label, "expert": f.expert, "help": f.help, "kind": f.kind, "level": f.level, "value": if f.is_secret() { String::new() } else { clean(&f.value) }, "default": f.default }))
            .collect();
        let ways: Vec<Value> = concept
            .ways()
            .iter()
            .map(|w| json!({ "id": w.about.id, "title": w.about.title, "trade_off": w.about.trade_off, "active": w.active, "missing": w.missing, "reads": w.about.reads, "changes": w.about.changes }))
            .collect();
        let looks: Vec<Value> = answers
            .iter()
            .map(|(look, answer)| match answer {
                Answer::Text(_) => json!({ "read": look.shown(), "status": "read" }),
                Answer::NoSuchFile => json!({ "read": look.shown(), "status": "no such file" }),
                Answer::Failed(why) => json!({ "read": look.shown(), "status": "failed", "why": clean(why) }),
            })
            .collect();
        Some(json!({ "about": about, "ways": ways, "fields": fields, "page": render(&concept.page()), "looks": looks }))
    })
    .await
    .ok()
    .flatten();
    match answer {
        Some(body) => HttpResponse::Ok().json(body),
        None => HttpResponse::NotFound().json(json!({ "error": "There is no built job with that id." })),
    }
}

#[cfg(test)]
mod tests {
    use actix_web::http::StatusCode;
    use actix_web::test::{call_service, init_service, TestRequest};

    /// The reader token of `handler_tests::wick` (a made-up value).
    const TOKEN: &str = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";

    /// K-1: the API is a second door to the same pages, so it asks the
    /// owner's word for the device list too.
    #[test]
    fn a_token_reads_the_device_list_only_with_the_owners_word() {
        let (wick, folder) = crate::handler_tests::wick("api-people");
        let settings = wick.settings.clone();
        let status = actix_web::rt::System::new().block_on(async move {
            let app = init_service(crate::app(wick, 64 * 1024)).await;
            let ask = |path: &str| {
                TestRequest::get()
                    .uri(path)
                    .peer_addr(std::net::SocketAddr::from(([127, 0, 0, 1], 50_000)))
                    .insert_header(("host", "127.0.0.1:8088"))
                    .insert_header(("authorization", format!("Bearer {TOKEN}")))
                    .to_request()
            };
            let before = call_service(&app, ask("/api/jobs/devices")).await.status();
            let other = call_service(&app, ask("/api/jobs/system")).await.status();
            let granted = crate::config::set_key(&settings, "people_tokens", serde_json::json!(["reader"])).is_ok();
            let after = call_service(&app, ask("/api/jobs/usage")).await.status();
            (before, other, granted, after)
        });
        assert_eq!(status, (StatusCode::FORBIDDEN, StatusCode::OK, true, StatusCode::OK));
        let _ = std::fs::remove_dir_all(folder);
    }
}
