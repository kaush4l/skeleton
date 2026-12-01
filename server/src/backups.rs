//! Backups as files: taking a kept copy off the router, and bringing one
//! back from a file (docs/judging UI-15).
//!
//! | Route | What it does |
//! |---|---|
//! | `GET /backups/{name}` | download a kept copy (sealed as text, or plain) as a file |
//! | `GET /backups` | the form to choose a backup file on this computer |
//! | `POST /backups` | read that file and make the backup job's "add the pasted backup" plan |
//!
//! Who may: the logged-in owner only, like the `/admin/...` forms. The
//! guard sends anyone else to the login page, and an agent's token never
//! reaches these routes (tokens are taken only on `/mcp` and `/api/`). The
//! upload carries the form's CSRF token.
//!
//! What they change: nothing on the machine. A download only reads a kept
//! copy through the backup job's own way, so only a file its declaration
//! lets it read; a sealed copy stays sealed (the passphrase never leaves
//! the router) and a plain one holds no secret. An upload only makes the
//! backup job's plan to keep the text with the other copies, which the
//! owner then reads and applies like any change; every check of the text
//! (its shape, its size against "Largest backup", the name) is the job's.
//!
//! Size: the guard reads at most `request_limit_kib` of any request body
//! (64 KiB unless the owner raised it), within its time limit, before this
//! code sees it.
//!
//! Expert terms: `Content-Disposition: attachment`, `multipart/form-data`
//! (RFC 7578), read here by [`form_parts`] for the two small fields and the
//! one text file the form sends.

use actix_web::http::header;
use actix_web::{web, HttpMessage, HttpRequest, HttpResponse};
use wick_core::{Answer, Look, Node, Status};
use wick_router::jobs::backup::{self, BackupName, Kept, Kind};

use crate::guard::{Guard, Visitor};
use crate::html::escape;
use crate::lifecycle::{Actor, Lifecycle};
use crate::Wick;

/// This file, for the lifecycle view.
pub const SOURCE: &str = file!();

/// The longest boundary a multipart body may name (RFC 2046, 5.1.1).
const LONGEST_BOUNDARY: usize = 70;

pub fn routes(config: &mut web::ServiceConfig) {
    config
        .route("/backups", web::get().to(upload_form))
        .route("/backups", web::post().to(upload))
        .route("/backups/{name}", web::get().to(download));
}

/// The logged-in owner, or `None` for anyone else.
fn owner(req: &HttpRequest) -> Option<Visitor> {
    req.extensions().get::<Visitor>().cloned().filter(|v| matches!(v, Visitor::Owner { .. }))
}

fn refused(says: &'static str) -> HttpResponse {
    HttpResponse::Forbidden().content_type("text/plain; charset=utf-8").body(says)
}

/// The card on the Backup page (`About::wickd.card`): a download link for
/// each kept copy that can be shown as a file, and the way to bring one
/// back from a file. The copies are read from the job's own last look.
pub fn card(life: &mut Lifecycle, job: &str, now: std::time::Duration) -> Node<wick_core::Action> {
    let listing = life.look(job, now).and_then(|answers| answers.text(&backup::list_backups()).map(str::to_string));
    let copies: Vec<Kept> = listing.map(|text| backup::kept_in(&text)).unwrap_or_default();
    let mut lines = String::new();
    for copy in copies.iter().filter(|c| c.kind != Kind::Sealed) {
        lines.push_str(&format!("- [Download {}](/backups/{})\n", copy.file(), copy.name));
    }
    if lines.is_empty() {
        lines.push_str("- No kept copy can be downloaded yet: make one above first.\n");
    }
    lines.push_str("- [Bring back a backup from a file on this computer](/backups)\n");
    lines.push_str("- [Bring your settings across from DD-WRT](/import/dd-wrt)\n");
    Node::card(vec![
        Node::heading("Backup files"),
        Node::muted("A sealed copy stays sealed in the file; a plain one holds no secret. A copy sealed before copies were written as text can be opened here, not downloaded."),
        Node::Markdown { text: lines },
    ])
}

async fn download(req: HttpRequest, wick: web::Data<Wick>, name: web::Path<String>) -> HttpResponse {
    if owner(&req).is_none() {
        return refused("Only the logged-in owner may download backups.");
    }
    let Ok(name) = BackupName::parse(&name) else {
        return HttpResponse::NotFound().content_type("text/plain; charset=utf-8").body("There is no backup with that name.");
    };
    let source = req.peer_addr().map(|a| a.ip().to_string()).unwrap_or_default();
    let shared = wick.clone();
    let found = web::block(move || {
        let life = shared.life();
        let way = life.concept(backup::ABOUT.id)?.way()?;
        let machine = life.machine();
        drop(life);
        let copy =
            [Kind::SealedText, Kind::Plain].into_iter().map(|kind| Kept { name: name.clone(), kind }).find_map(|kept| {
                match machine.look(&way, &Look::file(&kept.path())) {
                    Answer::Text(text) => Some((kept.file(), text)),
                    _ => None,
                }
            })?;
        shared.note(&format!("the owner downloaded the backup {} from {source}", copy.0));
        Some(copy)
    })
    .await
    .ok()
    .flatten();
    match found {
        Some((file, text)) => HttpResponse::Ok()
            .content_type("application/octet-stream")
            .insert_header((header::CONTENT_DISPOSITION, format!("attachment; filename=\"{file}\"")))
            .insert_header((header::CACHE_CONTROL, "no-store"))
            .body(text),
        None => HttpResponse::NotFound()
            .content_type("text/plain; charset=utf-8")
            .body("There is no kept copy with that name that can be downloaded (a copy sealed before copies were text cannot)."),
    }
}

/// The form: a name, and a file. Drawn as plain HTML (a file input is not
/// one of the fields jobs declare), like the login form.
async fn upload_form(req: HttpRequest) -> HttpResponse {
    let Some(owner) = owner(&req) else { return refused("Only the logged-in owner may bring back a backup.") };
    let csrf = escape(owner.csrf());
    let body = format!(
        "<!doctype html><html lang=\"en\"><head><meta charset=\"utf-8\"><meta name=\"viewport\" content=\"width=device-width, initial-scale=1\"><title>Bring back a backup · wick-router</title><link rel=\"stylesheet\" href=\"/style.css\"></head><body><div class=\"frame simple\"><main id=\"main\"><section class=\"card\"><h1>Bring back a backup from a file</h1><p>Choose a backup file you kept off the router (<code>.json.asc</code> sealed, or <code>.json</code> plain) and give it a name. wick-router then shows the plan to keep it with the other copies; nothing is restored until you open it on the Backup page.</p><form method=\"post\" action=\"/backups\" enctype=\"multipart/form-data\" class=\"settings\"><input type=\"hidden\" name=\"csrf\" value=\"{csrf}\"><div class=\"field\"><label for=\"name\">Backup name</label><input type=\"text\" id=\"name\" name=\"name\" required maxlength=\"48\" pattern=\"[a-z0-9][a-z0-9-]*\" aria-describedby=\"name-note\"><p class=\"muted\" id=\"name-note\">Small letters, digits and -, starting with a letter or digit; at most 48.</p></div><div class=\"field\"><label for=\"backup\">Backup file</label><input type=\"file\" id=\"backup\" name=\"backup\" required accept=\".asc,.json,text/plain,application/json\"></div><button class=\"primary\" type=\"submit\">Check and show the plan</button></form><p><a href=\"/c/backup\">Back to Backup</a></p></section></main></div></body></html>"
    );
    HttpResponse::Ok().content_type("text/html; charset=utf-8").body(body)
}

async fn upload(req: HttpRequest, wick: web::Data<Wick>, body: web::Bytes) -> HttpResponse {
    let Some(owner) = owner(&req) else { return refused("Only the logged-in owner may bring back a backup.") };
    let content_type = req.headers().get(header::CONTENT_TYPE).and_then(|v| v.to_str().ok()).unwrap_or_default();
    let parts = boundary_of(content_type).and_then(|boundary| form_parts(&body, &boundary));
    let parts = match parts {
        Ok(parts) => parts,
        Err(why) => return HttpResponse::BadRequest().content_type("text/plain; charset=utf-8").body(why),
    };
    if !Guard::csrf_ok(&owner, &parts) {
        return refused("The form was missing its security token. Reload the page and try again.");
    }
    let field = |key: &str| parts.iter().rev().find(|(k, _)| k == key).map(|(_, v)| v.clone()).unwrap_or_default();
    let typed =
        vec![("task".to_string(), "add-pasted".to_string()), ("name".to_string(), field("name")), ("pasted".to_string(), field("backup"))];
    let shared = wick.clone();
    let made = web::block(move || shared.life().propose(backup::ABOUT.id, &typed, Actor::Owner, shared.now())).await;
    match made {
        Ok(Ok(plan)) => HttpResponse::SeeOther().insert_header((header::LOCATION, format!("/plans/{plan}"))).finish(),
        Ok(Err(why)) => {
            let body = Node::column(vec![wick_core::screen::message_screen("Not checked", &why, Status::Problem)]);
            crate::pages::show(&wick, &req, "Not checked", Some(backup::ABOUT.id), body).await
        }
        Err(_) => HttpResponse::InternalServerError().body("wickd could not finish that request."),
    }
}

/// The boundary a `multipart/form-data` content type names.
pub(crate) fn boundary_of(content_type: &str) -> Result<String, String> {
    let mut words = content_type.split(';').map(str::trim);
    if !words.next().is_some_and(|kind| kind.eq_ignore_ascii_case("multipart/form-data")) {
        return Err("Send the backup file with the form on /backups (multipart/form-data).".into());
    }
    let boundary = words.find_map(|w| w.strip_prefix("boundary=")).map(|b| b.trim_matches('"').to_string()).unwrap_or_default();
    if boundary.is_empty() || boundary.len() > LONGEST_BOUNDARY {
        return Err("The form's boundary is missing or too long.".into());
    }
    Ok(boundary)
}

/// Each part of a `multipart/form-data` body (RFC 7578) as `(name, text)`:
/// the part's `name` from its `Content-Disposition` line, and what follows
/// the blank line after its headers. A backup is text, so a body that is
/// not UTF-8 is refused.
fn form_parts(body: &[u8], boundary: &str) -> Result<Vec<(String, String)>, String> {
    let text = std::str::from_utf8(body).map_err(|_| "The file is not text: a backup is text (sealed as letters and digits, or JSON).")?;
    let delimiter = format!("--{boundary}");
    let mut parts = Vec::new();
    for chunk in text.split(delimiter.as_str()).skip(1) {
        if chunk.starts_with("--") {
            break;
        }
        let chunk = chunk.strip_prefix("\r\n").ok_or("A part of the form does not start on its own line.")?;
        let (head, content) = chunk.split_once("\r\n\r\n").ok_or("A part of the form has no blank line after its headers.")?;
        let content = content.strip_suffix("\r\n").unwrap_or(content);
        let name = head
            .lines()
            .filter(|line| line.to_ascii_lowercase().starts_with("content-disposition:"))
            .find_map(part_name)
            .ok_or("A part of the form has no name.")?;
        parts.push((name, content.to_string()));
    }
    Ok(parts)
}

/// `form-data; name="backup"; filename="x.json.asc"` -> `backup`.
pub(crate) fn part_name(line: &str) -> Option<String> {
    line.split(';').map(str::trim).find_map(|word| word.strip_prefix("name=\"")?.strip_suffix('"').map(str::to_string))
}

#[cfg(test)]
mod tests {
    use super::*;

    const BODY: &str = "--XyZ\r\nContent-Disposition: form-data; name=\"csrf\"\r\n\r\nabc\r\n--XyZ\r\nContent-Disposition: form-data; name=\"name\"\r\n\r\nfrom-laptop\r\n--XyZ\r\nContent-Disposition: form-data; name=\"backup\"; filename=\"nightly.json.asc\"\r\nContent-Type: application/octet-stream\r\n\r\n-----BEGIN PGP MESSAGE-----\r\nline\r\n-----END PGP MESSAGE-----\r\n\r\n--XyZ--\r\n";

    #[test]
    fn an_uploaded_form_gives_each_part_by_its_name() {
        let boundary = boundary_of("multipart/form-data; boundary=XyZ").unwrap_or_default();
        let parts = form_parts(BODY.as_bytes(), &boundary).unwrap_or_default();
        let names: Vec<&str> = parts.iter().map(|(n, _)| n.as_str()).collect();
        assert_eq!(names, ["csrf", "name", "backup"]);
        assert_eq!(parts[2].1, "-----BEGIN PGP MESSAGE-----\r\nline\r\n-----END PGP MESSAGE-----\r\n", "the file's text, whole");
    }

    #[test]
    fn only_a_text_file_in_a_multipart_form_is_taken() {
        assert!(boundary_of("application/x-www-form-urlencoded").is_err());
        assert!(boundary_of("multipart/form-data").is_err(), "no boundary");
        assert!(boundary_of(&format!("multipart/form-data; boundary={}", "b".repeat(71))).is_err());
        assert_eq!(boundary_of("multipart/form-data; boundary=\"q\"").as_deref(), Ok("q"));
        let binary = [b"--q\r\nContent-Disposition: form-data; name=\"backup\"\r\n\r\n".as_slice(), &[0xff, 0xfe], b"\r\n--q--"].concat();
        assert!(form_parts(&binary, "q").is_err_and(|e| e.contains("not text")));
        assert!(form_parts(b"--q\r\nno blank line--q--", "q").is_err());
    }
}
