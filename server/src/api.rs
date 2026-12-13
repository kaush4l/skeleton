//! The JSON API: the same facts as the pages, for scripts.
//!
//! - `GET /api/jobs`: every job, built or planned, with its ways.
//! - `GET /api/jobs/{id}`: one job: its declaration, ways (each change with
//!   its impact), settings
//!   form (secrets never filled in), its page as text, and what was read.
//!
//! - `GET /api/state`: every table of the state (ST-7), counts only.
//! - `GET /api/state/{table}`: one table, with its rows as the caller may
//!   have them: an owner's session sees what `/state` shows; a token sees
//!   what an agent may (no secret column named, a personal table's count
//!   only: OW-23's option (a), until the owner chooses).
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
}

/// The state view, part of the Developer add-on: its page (`state.rs`,
/// ST-6) and its API here (ST-7).
pub fn state_routes(config: &mut web::ServiceConfig) {
    config.configure(crate::state::routes);
    config.route("/api/state", web::get().to(state_list)).route("/api/state/{table}", web::get().to(state_one));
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

/// Who is asking, for the state's rules: an owner's session, or a token.
fn state_viewer(req: &HttpRequest) -> wick_core::state::Viewer {
    match req.extensions().get::<Visitor>() {
        Some(Visitor::Owner { .. }) => wick_core::state::Viewer::Api,
        _ => wick_core::state::Viewer::Agent,
    }
}

/// `GET /api/state`: every table's count; asks the machine nothing.
async fn state_list(req: HttpRequest, wick: web::Data<Wick>) -> HttpResponse {
    let viewer = state_viewer(&req);
    let shared = wick.clone();
    let tables = web::block(move || {
        let counts = crate::state::page::counts(&shared);
        counts.iter().map(|c| wick_core::state::given(c, None, viewer, 0)).collect::<Vec<_>>()
    })
    .await;
    match tables {
        Ok(tables) => HttpResponse::Ok().json(json!({ "tables": tables })),
        Err(_) => HttpResponse::InternalServerError().json(json!({ "error": "wickd could not finish that request." })),
    }
}

/// `GET /api/state/{table}`: one table, with at most `state_rows_shown`
/// rows as this caller may have them; a machine table asks at most its
/// question, as on its page.
async fn state_one(req: HttpRequest, wick: web::Data<Wick>, table: web::Path<String>) -> HttpResponse {
    let (viewer, id, shared) = (state_viewer(&req), table.into_inner(), wick.clone());
    let given = web::block(move || {
        let most = crate::state::page::rows_shown(&shared);
        let one = crate::state::page::one(&shared, &id, most)?;
        Some(wick_core::state::given(&one.counted, Some(&one.rows), viewer, most))
    })
    .await;
    match given {
        Ok(Some(table)) => HttpResponse::Ok().json(table),
        Ok(None) => HttpResponse::NotFound().json(json!({ "error": "There is no table of the state by that name." })),
        Err(_) => HttpResponse::InternalServerError().json(json!({ "error": "wickd could not finish that request." })),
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
    /// ST-7: through the API the list asks the machine nothing and a machine
    /// table at most its question (the devices on the Wi-Fi: one an access
    /// point, and the radios'); with no session and no token, no answer.
    #[cfg(feature = "developer")]
    #[test]
    fn the_state_api_asks_what_the_page_asks_and_nothing_without_a_login() {
        use std::sync::atomic::Ordering;
        let (wick, asked, folder) = crate::state::page::tests::counted_wick("api-state-count");
        let (cookie, _) = crate::handler_tests::owner(&wick);
        let ids: Vec<&str> = crate::state::page::counts(&wick).iter().map(|c| c.table.id).collect();
        actix_web::rt::System::new().block_on(async {
            let app = init_service(crate::app(wick.clone(), 64 * 1024)).await;
            let ask = |path: &str, cookie: &str| {
                TestRequest::get()
                    .uri(path)
                    .peer_addr(std::net::SocketAddr::from(([127, 0, 0, 1], 50_000)))
                    .insert_header(("host", "127.0.0.1:8088"))
                    .insert_header(("cookie", cookie.to_string()))
                    .to_request()
            };
            asked.store(0, Ordering::SeqCst);
            let list = call_service(&app, ask("/api/state", &cookie)).await;
            assert_eq!(list.status(), StatusCode::OK);
            assert_eq!(asked.load(Ordering::SeqCst), 0, "the list asked the machine");
            for id in &ids {
                asked.store(0, Ordering::SeqCst);
                let one = call_service(&app, ask(&format!("/api/state/{id}"), &cookie)).await;
                assert_eq!(one.status(), StatusCode::OK, "{id}");
                let machine = wick_router::programs::TABLES.iter().any(|t| t.table.id == *id);
                let most = if *id == "stations" { 2 } else { usize::from(machine) };
                assert!(asked.load(Ordering::SeqCst) <= most, "{id} asked {}", asked.load(Ordering::SeqCst));
            }
            assert_eq!(call_service(&app, ask("/api/state/no-such-table", &cookie)).await.status(), StatusCode::NOT_FOUND);
            for path in ["/api/state", "/api/state/addresses"] {
                asked.store(0, Ordering::SeqCst);
                let stranger = call_service(&app, ask(path, "")).await;
                assert_eq!(stranger.status(), StatusCode::UNAUTHORIZED, "{path}");
                assert_eq!(asked.load(Ordering::SeqCst), 0, "{path}: nothing is asked for a stranger");
            }
        });
        let _ = std::fs::remove_dir_all(folder);
    }

    /// ST-7: a secret is in no answer; a device's address is in the
    /// owner's answer and not in a token's (a personal table's count only,
    /// a secret column not named); neither is in the journal.
    #[cfg(feature = "developer")]
    #[test]
    fn the_state_api_gives_a_token_less_than_the_owner_and_nobody_a_secret() {
        use crate::state::page::tests::{counted_wick, PERSONAL, SECRET};
        let (wick, _, folder) = counted_wick("api-state-markers");
        let (cookie, _) = crate::handler_tests::owner(&wick);
        let ids: Vec<&str> = crate::state::page::counts(&wick).iter().map(|c| c.table.id).collect();
        let (mut owner, mut token) = (String::new(), String::new());
        let mut neighbours_for_token = serde_json::Value::Null;
        actix_web::rt::System::new().block_on(async {
            let app = init_service(crate::app(wick.clone(), 64 * 1024)).await;
            let ask = |path: &str, header: (&str, String)| {
                TestRequest::get()
                    .uri(path)
                    .peer_addr(std::net::SocketAddr::from(([127, 0, 0, 1], 50_000)))
                    .insert_header(("host", "127.0.0.1:8088"))
                    .insert_header(header)
                    .to_request()
            };
            for path in std::iter::once("/api/state".to_string()).chain(ids.iter().map(|id| format!("/api/state/{id}"))) {
                let mine = call_service(&app, ask(&path, ("cookie", cookie.clone()))).await;
                owner.push_str(&String::from_utf8_lossy(&actix_web::test::read_body(mine).await));
                let theirs = call_service(&app, ask(&path, ("authorization", format!("Bearer {TOKEN}")))).await;
                assert_eq!(theirs.status(), StatusCode::OK, "{path} for a token");
                let body = actix_web::test::read_body(theirs).await;
                if path.ends_with("/neighbours") {
                    neighbours_for_token = serde_json::from_slice(&body).unwrap_or_default();
                }
                token.push_str(&String::from_utf8_lossy(&body));
            }
        });
        let journal = wick.journal.recent(10_000).join("\n");
        let _ = std::fs::remove_dir_all(folder);
        assert!(!owner.contains(SECRET) && !token.contains(SECRET), "a secret was given");
        assert!(owner.contains(PERSONAL), "the owner is given a device's address");
        assert!(!token.contains(PERSONAL), "a token was given a device's address");
        assert!(neighbours_for_token["cells"].is_null() && neighbours_for_token["rows"].is_number(), "{neighbours_for_token}");
        assert!(owner.contains("\"hash\"") && !token.contains("\"hash\""), "a token is not told a secret column exists");
        assert!(!journal.contains(SECRET) && !journal.contains(PERSONAL), "the journal holds neither");
    }
    /// SEC-19: a road or a road rule may name one device (a Tailscale
    /// peer's /32, a fixed address's rule), so a token gets the road maps'
    /// and the road rules' counts only, as for `neighbours`; the owner gets
    /// the rows.
    #[cfg(feature = "developer")]
    #[test]
    fn a_token_gets_the_road_tables_by_count_and_no_devices_address() {
        let (wick, folder) = crate::handler_tests::wick("api-state-roads");
        let (cookie, _) = crate::handler_tests::owner(&wick);
        let answers = actix_web::rt::System::new().block_on(async {
            let app = init_service(crate::app(wick.clone(), 64 * 1024)).await;
            let mut answers = Vec::new();
            for id in ["roads", "roads-v6", "road-rules", "road-rules-v6"] {
                for header in [("authorization", format!("Bearer {TOKEN}")), ("cookie", cookie.clone())] {
                    let request = TestRequest::get()
                        .uri(&format!("/api/state/{id}"))
                        .peer_addr(std::net::SocketAddr::from(([127, 0, 0, 1], 50_000)))
                        .insert_header(("host", "127.0.0.1:8088"))
                        .insert_header(header.clone())
                        .to_request();
                    let body = actix_web::test::read_body(call_service(&app, request).await).await;
                    answers.push((id, header.0, serde_json::from_slice::<serde_json::Value>(&body).unwrap_or_default()));
                }
            }
            answers
        });
        let _ = std::fs::remove_dir_all(folder);
        for (id, who, answer) in answers {
            if who == "authorization" {
                assert!(answer["cells"].is_null() && answer["rows"].is_number(), "{id} for a token: {answer}");
                assert!(!answer.to_string().contains("100.71.1.33"), "{id}: a peer's address for a token");
            } else {
                assert!(answer["cells"].as_array().is_some_and(|c| !c.is_empty()), "{id} for the owner: {answer}");
            }
        }
    }
}
