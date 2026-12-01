//! The JSON API: the same facts as the pages, for scripts.
//!
//! - `GET /api/jobs`: every job, built or planned, with its ways.
//! - `GET /api/jobs/{id}`: one job: its declaration, ways (each change with
//!   its impact), settings
//!   form (secrets never filled in), its page as text, and what was read.
//!
//! Read-only. It needs a login (the session cookie) or the MCP token. Text
//! that came from the network is cleaned (control characters removed,
//! length capped) before it is sent.

use actix_web::{web, HttpResponse};
use serde_json::{json, Value};
use wick_core::Answer;
use wick_router::registry;

use crate::text::{clean, render};
use crate::Wick;

pub fn routes(config: &mut web::ServiceConfig) {
    config.route("/api/jobs", web::get().to(list)).route("/api/jobs/{id}", web::get().to(one));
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

async fn one(wick: web::Data<Wick>, id: web::Path<String>) -> HttpResponse {
    let shared = wick.clone();
    let id = id.into_inner();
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
