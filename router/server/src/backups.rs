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

use actix_web::http::{header, StatusCode};
use actix_web::{web, HttpMessage, HttpRequest, HttpResponse};
use wick_core::{Answer, Look, Node};
use wick_router::jobs::backup::{self, BackupName, Kept, Kind};

use crate::guard::{Guard, Visitor};
use crate::html::escape;
use crate::lifecycle::{Actor, Lifecycle};
use crate::wick::Wick;

/// This file, for the lifecycle view.
pub const SOURCE: &str = file!();

/// The address of the form that brings a backup back.
const FORM: &str = "/backups";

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

/// A refusal, on a page like every other (BB-L4): never a bare line.
async fn refused(wick: &web::Data<Wick>, req: &HttpRequest, code: StatusCode, says: &str) -> HttpResponse {
    let title = if code == StatusCode::NOT_FOUND { "Not found" } else { "Refused" };
    crate::pages::message_with(wick, req, code, title, says).await
}

const ONLY_THE_OWNER: &str = "Only the logged-in owner may bring back a backup.";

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
    if crate::addons::has("ddwrt-import") {
        lines.push_str("- [Bring your settings across from DD-WRT](/import/dd-wrt)\n");
    }
    Node::card(vec![
        Node::heading("Backup files"),
        Node::muted("A sealed copy stays sealed in the file; a plain one holds no secret. A copy sealed before copies were written as text can be opened here, not downloaded."),
        Node::Markdown { text: lines },
    ])
}

async fn download(req: HttpRequest, wick: web::Data<Wick>, name: web::Path<String>) -> HttpResponse {
    if owner(&req).is_none() {
        return refused(&wick, &req, StatusCode::FORBIDDEN, "Only the logged-in owner may download backups.").await;
    }
    let Ok(name) = BackupName::parse(&name) else {
        return refused(&wick, &req, StatusCode::NOT_FOUND, "There is no backup with that name.").await;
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
        None => {
            let says = "There is no kept copy with that name that can be downloaded (a copy sealed before copies were text cannot).";
            refused(&wick, &req, StatusCode::NOT_FOUND, says).await
        }
    }
}

/// What was wrong with a file brought back, by the field it is about.
#[derive(Default)]
struct Problems {
    name: Vec<String>,
    file: Vec<String>,
    other: Vec<String>,
}

impl Problems {
    fn any(&self) -> bool {
        !(self.name.is_empty() && self.file.is_empty() && self.other.is_empty())
    }
}

/// Said when the chosen file is not a backup at all: in the words of what
/// the person did (chose a file), with no parser's message (docs/board UI-5).
const NOT_A_BACKUP_FILE: &str = "This file is not a wick-router backup, or not all of it. A sealed backup is a .json.asc file that starts with -----BEGIN PGP MESSAGE-----; a plain one is the .json file the Backup page downloads. Choose the file again.";

async fn upload_form(req: HttpRequest, wick: web::Data<Wick>) -> HttpResponse {
    let Some(owner) = owner(&req) else { return refused(&wick, &req, StatusCode::FORBIDDEN, ONLY_THE_OWNER).await };
    form_page(&req, &owner, "", &Problems::default())
}

/// The form: a name, and a file. Drawn as plain HTML (a file input is not
/// one of the fields jobs declare), like the login form. Drawn again with
/// each problem under its field and the name kept (a browser never fills a
/// file field in again), answered with 422.
fn form_page(req: &HttpRequest, owner: &Visitor, name: &str, problems: &Problems) -> HttpResponse {
    let head = crate::html::bare_page_start("Bring back a backup", crate::html::theme_of(req).as_deref(), "", crate::guard::role(req));
    let csrf = escape(owner.csrf());
    let said = |id: &str, list: &[String]| -> (String, String) {
        if list.is_empty() {
            return (String::new(), String::new());
        }
        let text: Vec<String> = list.iter().map(|p| escape(p)).collect();
        (
            format!(" aria-invalid=\"true\" aria-describedby=\"{id}-problem\""),
            format!(
                "<p class=\"problem\" id=\"{id}-problem\" role=\"alert\"><span class=\"badge problem\">problem</span> {}</p>",
                text.join(" ")
            ),
        )
    };
    let (name_tied, name_problem) = said("name", &problems.name);
    let (file_tied, file_problem) = said("file", &problems.file);
    let other: String = problems
        .other
        .iter()
        .map(|p| format!("<p role=\"alert\"><span class=\"badge problem\">not checked</span> {}</p>", escape(p)))
        .collect();
    let name = escape(name);
    let body = format!(
        "{head}<div class=\"frame simple\"><main id=\"main\"><div class=\"column\"><h1>Bring back a backup from a file</h1></div><section class=\"card\"><p>Choose a backup file you kept off the router (<code>.json.asc</code> sealed, or <code>.json</code> plain) and give it a name. wick-router then shows the plan to keep it with the other copies; nothing is restored until you open it on the Backup page.</p>{other}<form method=\"post\" action=\"/backups\" enctype=\"multipart/form-data\" class=\"settings\"><input type=\"hidden\" name=\"csrf\" value=\"{csrf}\"><div class=\"field\"><label for=\"name\">Backup name</label><input type=\"text\" id=\"name\" name=\"name\" value=\"{name}\" required maxlength=\"48\" pattern=\"[a-z0-9][a-z0-9-]*\"{name_tied}>{name_problem}<p class=\"muted\" id=\"name-note\">Small letters, digits and -, starting with a letter or digit; at most 48.</p></div><div class=\"field\"><label for=\"file\">Backup file</label><input type=\"file\" id=\"file\" name=\"backup\" required accept=\".asc,.json,text/plain,application/json\"{file_tied}>{file_problem}</div><button class=\"primary\" type=\"submit\">Check and show the plan</button></form><p><a href=\"/c/backup\">Back to Backup</a></p></section></main></div></body></html>"
    );
    let mut response = if problems.any() { HttpResponse::UnprocessableEntity() } else { HttpResponse::Ok() };
    response.content_type("text/html; charset=utf-8").body(body)
}

async fn upload(req: HttpRequest, wick: web::Data<Wick>, body: web::Bytes) -> HttpResponse {
    let Some(owner) = owner(&req) else { return refused(&wick, &req, StatusCode::FORBIDDEN, ONLY_THE_OWNER).await };
    let content_type = req.headers().get(header::CONTENT_TYPE).and_then(|v| v.to_str().ok()).unwrap_or_default();
    let parts = boundary_of(content_type, FORM).and_then(|boundary| form_parts(&body, &boundary));
    let parts = match parts {
        Ok(parts) => parts,
        Err(why) => return refused(&wick, &req, StatusCode::BAD_REQUEST, &why).await,
    };
    if !Guard::csrf_ok(&owner, &parts) {
        return refused(&wick, &req, StatusCode::FORBIDDEN, crate::pages::FORGED).await;
    }
    let field = |key: &str| parts.iter().rev().find(|(k, _)| k == key).map(|(_, v)| v.clone()).unwrap_or_default();
    let name = field("name");
    let file = field("backup");
    if backup::carry::Pasted::parse(&file).is_err() {
        let problems = Problems { file: vec![NOT_A_BACKUP_FILE.into()], ..Problems::default() };
        return form_page(&req, &owner, &name, &problems);
    }
    let typed = vec![("task".to_string(), "add-pasted".to_string()), ("name".to_string(), name.clone()), ("pasted".to_string(), file)];
    let shared = wick.clone();
    let made = web::block(move || {
        let mut life = shared.life();
        let plan = life.propose(backup::ABOUT.id, &typed, Actor::Owner, shared.now())?;
        let problems = life.plan(&plan).map(|p| p.proposal.problems().to_vec()).unwrap_or_default();
        Ok::<_, String>((plan, problems))
    })
    .await;
    match made {
        Ok(Ok((plan, found))) if found.is_empty() => {
            HttpResponse::SeeOther().insert_header((header::LOCATION, format!("/plans/{plan}"))).finish()
        }
        Ok(Ok((_, found))) => {
            let mut problems = Problems::default();
            for problem in found {
                match problem.setting.as_deref() {
                    Some("name") => problems.name.push(problem.says),
                    Some("pasted") => problems.file.push(problem.says),
                    _ => problems.other.push(problem.says),
                }
            }
            form_page(&req, &owner, &name, &problems)
        }
        Ok(Err(why)) => form_page(&req, &owner, &name, &Problems { other: vec![why], ..Problems::default() }),
        Err(_) => refused(&wick, &req, StatusCode::INTERNAL_SERVER_ERROR, "wickd could not finish that request.").await,
    }
}

/// The boundary a `multipart/form-data` content type names. `form` is the
/// address of the form that sends it, for the sentence when it is not
/// (docs/board BB-11).
pub(crate) fn boundary_of(content_type: &str, form: &str) -> Result<String, String> {
    let mut words = content_type.split(';').map(str::trim);
    if !words.next().is_some_and(|kind| kind.eq_ignore_ascii_case("multipart/form-data")) {
        return Err(format!("Send it with the form on {form} (multipart/form-data)."));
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
        let boundary = boundary_of("multipart/form-data; boundary=XyZ", FORM).unwrap_or_default();
        let parts = form_parts(BODY.as_bytes(), &boundary).unwrap_or_default();
        let names: Vec<&str> = parts.iter().map(|(n, _)| n.as_str()).collect();
        assert_eq!(names, ["csrf", "name", "backup"]);
        assert_eq!(parts[2].1, "-----BEGIN PGP MESSAGE-----\r\nline\r\n-----END PGP MESSAGE-----\r\n", "the file's text, whole");
    }

    #[test]
    fn only_a_text_file_in_a_multipart_form_is_taken() {
        assert!(boundary_of("application/x-www-form-urlencoded", FORM).is_err_and(|e| e.contains("/backups")));
        assert!(boundary_of("multipart/form-data", FORM).is_err(), "no boundary");
        assert!(boundary_of(&format!("multipart/form-data; boundary={}", "b".repeat(71)), FORM).is_err());
        assert_eq!(boundary_of("multipart/form-data; boundary=\"q\"", FORM).as_deref(), Ok("q"));
        let binary = [b"--q\r\nContent-Disposition: form-data; name=\"backup\"\r\n\r\n".as_slice(), &[0xff, 0xfe], b"\r\n--q--"].concat();
        assert!(form_parts(&binary, "q").is_err_and(|e| e.contains("not text")));
        assert!(form_parts(b"--q\r\nno blank line--q--", "q").is_err());
    }
}
