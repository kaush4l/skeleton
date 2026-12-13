//! The doors the app (the Markdown-described UI in `ui/`, built for the
//! browser into a folder of files) comes through: the app itself, served
//! from a folder on the router's storage, and the JSON it reads and acts
//! with. Every one is the logged-in owner's: the app shows what the
//! Dashboard and Control pages show, and changes nothing they could not.
//!
//! | Route | What |
//! |---|---|
//! | `GET /app/{file}` | a file of the app, from `app_folder` (wickd.json `app`) |
//! | `GET /api/session` | the session's CSRF token, which every POST below carries |
//! | `GET /api/plans` | the changes waiting for the owner, and the one waiting to be kept |
//! | `POST /api/plans/{plan}/apply`, `/decline` | apply or turn down a change |
//! | `POST /api/keep`, `POST /api/undo` | keep or undo the change applied last |
//!
//! A POST's body is JSON, `{"csrf": "..."}`. A high-impact change is not
//! applied from here: the router's own page asks for the password first,
//! and the answer says so.

use std::path::{Component, Path, PathBuf};

use actix_web::http::{header, StatusCode};
use actix_web::{web, HttpMessage, HttpRequest, HttpResponse};
use serde_json::{json, Value};
use wick_core::Impact;

use crate::guard::Visitor;
use crate::steps::{take_step, Done, Step};
use crate::wick::Wick;

/// Where the app's files are when wickd.json names no folder: the router's
/// storage, never inside wickd's binary (the app is several megabytes).
pub const APP_FOLDER: &str = "/usr/share/wick/app";

/// The largest app file sent (the `.wasm` is the largest).
const MOST_APP_BYTES: u64 = 32 * 1024 * 1024;

pub fn routes(config: &mut web::ServiceConfig) {
    config
        .route("/app/", web::get().to(app_file))
        .route("/app/{file:.*}", web::get().to(app_file))
        .route("/api/session", web::get().to(session))
        .route("/api/plans", web::get().to(plans))
        .route("/api/plans/{plan}/apply", web::post().to(apply))
        .route("/api/plans/{plan}/decline", web::post().to(decline))
        .route("/api/keep", web::post().to(keep))
        .route("/api/undo", web::post().to(undo));
}

/// The visitor the guard let in.
fn visitor(req: &HttpRequest) -> Visitor {
    req.extensions().get::<Visitor>().cloned().unwrap_or(Visitor::Public)
}

/// A refusal, as JSON with its sentence.
fn refused(status: StatusCode, why: &str) -> HttpResponse {
    HttpResponse::build(status).json(json!({ "error": why }))
}

/// The owner's session, or the refusal to send.
fn owner(req: &HttpRequest) -> Result<(String, String), Box<HttpResponse>> {
    match visitor(req) {
        Visitor::Owner { session, csrf, .. } => Ok((session, csrf)),
        _ => Err(Box::new(refused(StatusCode::FORBIDDEN, "The app is for the logged-in owner. An agent acts through the MCP endpoint."))),
    }
}

/// `GET /api/session`: the CSRF token the app's POSTs carry. Only a page of
/// this router can read it (the browser keeps other sites out).
async fn session(req: HttpRequest) -> HttpResponse {
    match owner(&req) {
        Ok((_, csrf)) => HttpResponse::Ok().insert_header((header::CACHE_CONTROL, "no-store")).json(json!({ "csrf": csrf })),
        Err(refusal) => *refusal,
    }
}

/// `GET /api/plans`: each change waiting for the owner, and the one applied
/// and waiting to be kept, with the seconds left before it undoes itself.
async fn plans(req: HttpRequest, wick: web::Data<Wick>) -> HttpResponse {
    if let Err(refusal) = owner(&req) {
        return *refusal;
    }
    let read = web::block(move || {
        let now = wick.now();
        let life = wick.life();
        let title = |job: &str| wick.about(job).map_or_else(|| job.to_string(), |about| about.title.to_string());
        let mut plans: Vec<Value> = life
            .waiting_for_owner()
            .map(|planned| {
                json!({
                    "id": planned.id,
                    "title": title(&planned.job),
                    "says": format!("A change to {} waits for you", title(&planned.job)),
                    "high": planned.proposal.impact() == Impact::High,
                    "applied": false,
                })
            })
            .collect();
        if let Some((plan, job, seconds_left)) = life.in_flight(now) {
            plans.push(json!({
                "id": plan,
                "title": title(&job),
                "says": format!("The change to {} is running; keep it once the house still works", title(&job)),
                "applied": true,
                "seconds_left": seconds_left,
            }));
        }
        json!({ "plans": plans })
    })
    .await;
    match read {
        Ok(answer) => HttpResponse::Ok().insert_header((header::CACHE_CONTROL, "no-store")).json(answer),
        Err(_) => refused(StatusCode::INTERNAL_SERVER_ERROR, "wickd could not finish the reading."),
    }
}

async fn apply(req: HttpRequest, wick: web::Data<Wick>, plan: web::Path<String>, body: web::Json<Value>) -> HttpResponse {
    act(&req, &wick, &body, Step::Apply(plan.into_inner())).await
}

async fn decline(req: HttpRequest, wick: web::Data<Wick>, plan: web::Path<String>, body: web::Json<Value>) -> HttpResponse {
    act(&req, &wick, &body, Step::Decline(plan.into_inner())).await
}

async fn keep(req: HttpRequest, wick: web::Data<Wick>, body: web::Json<Value>) -> HttpResponse {
    act(&req, &wick, &body, Step::Keep).await
}

async fn undo(req: HttpRequest, wick: web::Data<Wick>, body: web::Json<Value>) -> HttpResponse {
    act(&req, &wick, &body, Step::Undo).await
}

/// One step, for the owner whose CSRF token the body carries. A
/// high-impact apply goes to the router's own page, which asks for the
/// password; nothing runs from here.
async fn act(req: &HttpRequest, wick: &web::Data<Wick>, body: &Value, step: Step) -> HttpResponse {
    let (session, csrf) = match owner(req) {
        Ok(owner) => owner,
        Err(refusal) => return *refusal,
    };
    let given = body.get("csrf").and_then(Value::as_str).unwrap_or_default();
    if csrf.is_empty() || !crate::secrets::same(csrf.as_bytes(), given.as_bytes()) {
        return refused(StatusCode::FORBIDDEN, "This ask did not come from this router's own app (its CSRF token is missing or wrong).");
    }
    if let Step::Apply(plan) = &step {
        let (shared, plan) = (wick.clone(), plan.clone());
        let high = web::block(move || shared.life().plan(&plan).is_some_and(|p| p.proposal.impact() == Impact::High)).await.unwrap_or(true);
        if high && !wick.guard.fresh(&session) {
            return refused(
                StatusCode::CONFLICT,
                "This change has a high impact: confirm it with your password on the router's own page (Control).",
            );
        }
    }
    match take_step(wick, step).await {
        Some(Done::See(plan)) => HttpResponse::Ok().json(json!({ "said": format!("Done: see /plans/{plan}"), "plan": plan })),
        Some(Done::Refused(why)) => refused(StatusCode::CONFLICT, &why),
        None => refused(StatusCode::INTERNAL_SERVER_ERROR, "wickd could not finish that request."),
    }
}

/// `GET /app/{file}`: one file of the app, from the app's folder; the
/// folder itself gives its `index.html`. A name that leaves the folder, or
/// is not there, is 404.
async fn app_file(req: HttpRequest, wick: web::Data<Wick>) -> HttpResponse {
    if let Err(refusal) = owner(&req) {
        return *refusal;
    }
    let asked = req.match_info().get("file").unwrap_or_default().to_string();
    let Some(path) = inside(&wick.app_folder, &asked) else {
        return refused(StatusCode::NOT_FOUND, "No such file in the app.");
    };
    let read = web::block(move || read_small(&path).map(|bytes| (bytes, path))).await;
    match read {
        Ok(Ok((bytes, path))) => {
            let policy = app_policy(&String::from_utf8_lossy(&bytes));
            HttpResponse::Ok()
                .content_type(content_type(&path))
                .insert_header((header::CACHE_CONTROL, "no-cache"))
                .insert_header((header::CONTENT_SECURITY_POLICY, policy))
                .body(bytes)
        }
        _ => refused(StatusCode::NOT_FOUND, "The app is not installed on this router (its folder is empty or missing)."),
    }
}

/// `asked` as a file inside `folder`, or `None` when it would leave it.
/// The folder itself, or a name ending in `/`, is its `index.html`.
fn inside(folder: &Path, asked: &str) -> Option<PathBuf> {
    let mut path = folder.to_path_buf();
    for part in Path::new(asked).components() {
        match part {
            Component::Normal(name) => path.push(name),
            _ => return None,
        }
    }
    if asked.is_empty() || asked.ends_with('/') {
        path.push("index.html");
    }
    Some(path)
}

/// A file's bytes, refused past [`MOST_APP_BYTES`] or when it is not a
/// plain file.
fn read_small(path: &Path) -> std::io::Result<Vec<u8>> {
    let about = std::fs::symlink_metadata(path)?;
    if !about.is_file() || about.len() > MOST_APP_BYTES {
        return Err(std::io::Error::other("not a plain file of a sendable size"));
    }
    std::fs::read(path)
}

/// The app's own policy: the router's pages run no script of their own
/// inline and compile no WebAssembly, the app's page does both (Trunk's
/// loader is two inline module scripts, the app is a .wasm). So only the
/// inline scripts and styles of this very page run, each named by its
/// SHA-256, and the browser may compile WebAssembly; the rest is the
/// router's policy (`guard::harden`), which keeps this one under `/app/`.
pub fn app_policy(page: &str) -> String {
    let hashes = |tag: &str| -> String {
        inline_blocks(page, tag)
            .iter()
            .map(|block| format!(" 'sha256-{}'", base64(&<sha2::Sha256 as sha2::Digest>::digest(block.as_bytes()))))
            .collect()
    };
    format!(
        "default-src 'none'; script-src 'self' 'wasm-unsafe-eval'{}; style-src 'self'{}; connect-src 'self'; img-src 'self' data: blob:; font-src 'self' data:; worker-src 'self' blob:; form-action 'self'; frame-ancestors 'none'; base-uri 'none'; object-src 'none'",
        hashes("script"),
        hashes("style")
    )
}

/// The words inside each `<tag>…</tag>` of `page` that has no `src`: the
/// inline blocks a policy must name.
fn inline_blocks<'a>(page: &'a str, tag: &str) -> Vec<&'a str> {
    let (open, close) = (format!("<{tag}"), format!("</{tag}>"));
    let mut found = Vec::new();
    let mut rest = page;
    while let Some(start) = rest.find(&open) {
        let after = &rest[start..];
        let Some(head_end) = after.find('>') else { break };
        let Some(end) = after.find(&close) else { break };
        if !after[..head_end].contains("src=") && head_end < end {
            found.push(&after[head_end + 1..end]);
        }
        rest = &after[end + close.len()..];
    }
    found
}

/// `bytes` in standard Base64, as a policy's hash is written.
fn base64(bytes: &[u8]) -> String {
    const LETTERS: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::new();
    for chunk in bytes.chunks(3) {
        let joined = chunk.iter().enumerate().fold(0u32, |sum, (i, byte)| sum | u32::from(*byte) << (16 - 8 * i));
        for i in 0..4 {
            let letter = if i <= chunk.len() { LETTERS[(joined >> (18 - 6 * i) & 63) as usize] as char } else { '=' };
            out.push(letter);
        }
    }
    out
}

/// The type a browser needs for a file of the app, by its extension.
fn content_type(path: &Path) -> &'static str {
    match path.extension().and_then(|extension| extension.to_str()).unwrap_or_default() {
        "html" => "text/html; charset=utf-8",
        "js" => "text/javascript; charset=utf-8",
        "wasm" => "application/wasm",
        "css" => "text/css; charset=utf-8",
        "json" => "application/json",
        "svg" => "image/svg+xml",
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "woff2" => "font/woff2",
        "ttf" => "font/ttf",
        _ => "application/octet-stream",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::handler_tests::{get as asked, owner as log_in, post as sent, wick as test_wick};
    use actix_web::test::{call_service, init_service, read_body_json};

    #[test]
    fn an_asked_file_never_leaves_the_apps_folder() {
        let folder = Path::new("/srv/app");
        assert_eq!(inside(folder, ""), Some(PathBuf::from("/srv/app/index.html")));
        assert_eq!(inside(folder, "skeleton_bg.wasm"), Some(PathBuf::from("/srv/app/skeleton_bg.wasm")));
        assert_eq!(inside(folder, "../etc/shadow"), None);
        assert_eq!(inside(folder, "/etc/shadow"), None);
        assert_eq!(content_type(Path::new("a.wasm")), "application/wasm");
    }

    #[test]
    fn the_apps_policy_names_only_its_own_inline_blocks() {
        assert_eq!(base64(b"Man"), "TWFu");
        assert_eq!(base64(b"Ma"), "TWE=");
        assert_eq!(base64(b"M"), "TQ==");
        let page = "<style>a{}</style><script type=\"module\">go()</script><script src=\"/app/x.js\"></script>";
        assert_eq!(inline_blocks(page, "script"), vec!["go()"]);
        let policy = app_policy(page);
        assert!(policy.contains("'wasm-unsafe-eval'") && !policy.contains("unsafe-inline"), "{policy}");
        assert_eq!(policy.matches("'sha256-").count(), 2, "one script, one style: {policy}");
    }

    #[test]
    fn the_app_reads_plans_and_asks_with_its_csrf_token() {
        actix_web::rt::System::new().block_on(reads_plans_and_asks());
    }

    async fn reads_plans_and_asks() {
        let (wick, folder) = test_wick("app-api");
        let (cookie, csrf) = log_in(&wick);
        std::fs::create_dir_all(&wick.app_folder).unwrap_or_default();
        std::fs::write(wick.app_folder.join("index.html"), "<!doctype html>app").unwrap_or_default();
        let app = init_service(crate::app(wick.clone(), 64 * 1024)).await;
        let get = |path: &str| asked(path).insert_header(("cookie", cookie.as_str())).to_request();

        let nobody = call_service(&app, asked("/api/plans").to_request()).await;
        assert_ne!(nobody.status(), StatusCode::OK);
        let session: Value = read_body_json(call_service(&app, get("/api/session")).await).await;
        assert_eq!(session["csrf"], csrf);
        let plans: Value = read_body_json(call_service(&app, get("/api/plans")).await).await;
        assert!(plans["plans"].is_array(), "{plans}");
        let page = call_service(&app, get("/app/")).await;
        assert_eq!(page.status(), StatusCode::OK);

        let post = |path: &str, body: Value| sent(path).insert_header(("cookie", cookie.as_str())).set_json(body).to_request();
        let forged = call_service(&app, post("/api/keep", json!({ "csrf": "wrong" }))).await;
        assert_eq!(forged.status(), StatusCode::FORBIDDEN);
        let nothing = call_service(&app, post("/api/keep", json!({ "csrf": csrf }))).await;
        assert_eq!(nothing.status(), StatusCode::CONFLICT, "no change waits to be kept");
        let said: Value = read_body_json(nothing).await;
        assert!(said["error"].as_str().is_some_and(|why| why.contains("no change")), "{said}");
        let _ = std::fs::remove_dir_all(folder);
    }
}
