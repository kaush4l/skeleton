//! A new tunnel end's config, shown once, after the password.
//!
//! In plain words: when the Tunnel page makes a new end for a phone, the
//! router writes that phone's config (its secret key, a shared secret, where
//! to find the router) once, owner-only, into memory
//! (`/run/wick-tunnel/new-end.conf`). This file shows it to the owner a
//! single time, as text and as a QR code the phone's WireGuard app scans,
//! and removes it right after. Nobody can see it twice; an agent never sees
//! it (its token never reaches these routes, and the job's page shows only
//! whose config waits, never the config).
//!
//! | Route | What it does |
//! |---|---|
//! | `GET /tunnel/new-end` | the form: the password again (unless the login is fresh), then "Show it once" |
//! | `POST /tunnel/new-end` | check the form's CSRF token and the password, read the config, draw it with its QR code, remove the file |
//!
//! Who may: the logged-in owner only. Re-authentication: the password is
//! asked again unless it was given within `reauth_window_minutes`, counted
//! like a login (docs/standard.md C-12, J-01). While a change to the tunnel
//! waits for Keep, nothing is shown: an undo would take that end away again.
//!
//! What it changes: it removes the one file, through the root helper, with
//! the WireGuard way's own declaration (the way that wrote it declares it),
//! and journals that the config was shown, never the config.
//!
//! Expert terms: a QR code (ISO/IEC 18004) drawn as an inline SVG element
//! by the router package (`tunnel::new_end::qr_svg`), no script;
//! `Cache-Control: no-store` so no browser keeps a copy.

use std::net::IpAddr;

use actix_web::http::{header, StatusCode};
use actix_web::{web, HttpMessage, HttpRequest, HttpResponse};
use wick_core::{Answer, Command, Look, Node, Status};
use wick_router::jobs::tunnel::{self, new_end, wireguard_nm};

use crate::guard::{Guard, Login, Visitor};
use crate::html::{bare_page_start, escape, theme_of};
use crate::lifecycle::Lifecycle;
use crate::wick::Wick;

/// Where the one-time page lives.
const PATH: &str = "/tunnel/new-end";

type Form = web::Form<Vec<(String, String)>>;

pub fn routes(config: &mut web::ServiceConfig) {
    config.route(PATH, web::get().to(form_page)).route(PATH, web::post().to(show_once));
}

/// The logged-in owner, or `None` for anyone else.
fn owner(req: &HttpRequest) -> Option<Visitor> {
    req.extensions().get::<Visitor>().cloned().filter(|v| matches!(v, Visitor::Owner { .. }))
}

/// Said to anyone but the logged-in owner.
const OWNER_ONLY: &str = "Only the logged-in owner may see a new end's config.";

/// A refusal (403) in the shape its asker reads (black-box L4): JSON for an
/// agent, as every answer to it is; a page that says why for a person.
async fn refused(wick: &web::Data<Wick>, req: &HttpRequest, says: &str) -> HttpResponse {
    if matches!(req.extensions().get::<Visitor>(), Some(Visitor::Agent { .. })) {
        return HttpResponse::Forbidden().json(serde_json::json!({ "error": says }));
    }
    let body = Node::column(vec![wick_core::screen::message_screen("Refused", says, Status::Problem)]);
    let mut response = crate::pages::show(wick, req, "Refused", None, body).await;
    *response.status_mut() = StatusCode::FORBIDDEN;
    response
}

/// The card on the Tunnel page (`About::wickd.card`): whose config waits,
/// and the link to see it once. Only the end's name is read here.
pub fn card(life: &mut Lifecycle, job: &str, now: std::time::Duration) -> Node<wick_core::Action> {
    let waiting = life.look(job, now).and_then(|answers| answers.text(&Look::file(new_end::FILE)).and_then(new_end::waiting_name));
    let text = match waiting {
        Some(name) => format!(
            "The new end **{name}** has a config waiting, with its private key and pre-shared key. [Show it once]({PATH}): you give your password again, the router shows it as text and as a QR code for the WireGuard app, then removes it.\n"
        ),
        None => "No new end's config is waiting. Write an end as name, new and its address (phone new 10.8.0.2/32) under Other ends: the router makes its keys and keeps its config here for one showing.\n".to_string(),
    };
    Node::card(vec![Node::anchor("new-end"), Node::heading("A new end's config"), Node::Markdown { text }])
}

/// A plain page, drawn as HTML here (like the login form), in the theme
/// the visitor chose: `body` is already escaped.
fn page(req: &HttpRequest, title: &str, body: &str) -> HttpResponse {
    let mut html = bare_page_start(title, theme_of(req).as_deref(), "", crate::guard::role(req));
    html.push_str(&format!(
        "<div class=\"frame simple\"><main id=\"main\"><section class=\"card\"><h1>{}</h1>{body}<p><a href=\"/c/{}#section-new-end\">Back to Tunnel</a></p></section></main></div></body></html>",
        escape(title),
        tunnel::ABOUT.id
    ));
    HttpResponse::Ok().content_type("text/html; charset=utf-8").insert_header((header::CACHE_CONTROL, "no-store")).body(html)
}

/// The form: the password again unless the login is fresh, then one button.
fn form_html(csrf: &str, ask_password: bool, problem: Option<&str>) -> String {
    let problem = problem.map(|p| format!("<p class=\"problem\">{}</p>", escape(p))).unwrap_or_default();
    let password = if ask_password {
        "<div class=\"field\"><label for=\"password\">Your password, again</label><input type=\"password\" id=\"password\" name=\"password\" required autocomplete=\"current-password\"></div>"
    } else {
        ""
    };
    format!(
        "<p>The config holds the new end's private key and the pre-shared key. It is shown once: after this page it is removed from the router. Have the phone's WireGuard app ready to scan it.</p>{problem}<form method=\"post\" action=\"{PATH}\" class=\"settings\"><input type=\"hidden\" name=\"csrf\" value=\"{}\">{password}<button class=\"primary\" type=\"submit\">Show it once</button></form>",
        escape(csrf)
    )
}

async fn form_page(req: HttpRequest, wick: web::Data<Wick>) -> HttpResponse {
    let Some(Visitor::Owner { session, csrf, .. }) = owner(&req) else {
        return refused(&wick, &req, OWNER_ONLY).await;
    };
    page(&req, "A new end's config", &form_html(&csrf, !wick.guard.fresh(&session), None))
}

async fn show_once(req: HttpRequest, wick: web::Data<Wick>, form: Form) -> HttpResponse {
    let Some(visitor) = owner(&req) else { return refused(&wick, &req, OWNER_ONLY).await };
    if !Guard::csrf_ok(&visitor, &form) {
        return refused(&wick, &req, crate::pages::FORGED).await;
    }
    let Visitor::Owner { session, csrf, .. } = visitor else { return refused(&wick, &req, OWNER_ONLY).await };
    if !wick.guard.fresh(&session) {
        let password = form.iter().rev().find(|(k, _)| k == "password").map(|(_, v)| v.clone()).unwrap_or_default();
        let source = req.peer_addr().map(|a| a.ip()).unwrap_or(IpAddr::from([0, 0, 0, 0]));
        let (shared, asked) = (wick.clone(), session.clone());
        let tried = web::block(move || shared.guard.confirm(&asked, source, &password)).await.unwrap_or(Login::Wrong);
        let problem = match tried {
            Login::Right => None,
            Login::Wrong => {
                crate::wick::wrong_password_off(&wick, source, " (asked again before a new tunnel end's config was shown)").await;
                Some("That password is not right.".to_string())
            }
            Login::Paused { seconds, .. } | Login::Busy { seconds, .. } => {
                Some(format!("Too many wrong passwords. Try again in {seconds} s."))
            }
        };
        if let Some(problem) = problem {
            return page(&req, "A new end's config", &form_html(&csrf, true, Some(&problem)));
        }
    }
    let shared = wick.clone();
    let shown = web::block(move || {
        let life = shared.life();
        if life.in_flight(shared.now()).is_some_and(|(_, job, _)| job == tunnel::ABOUT.id) {
            return Err("The change that made this end waits for Keep. Keep it first: an undo would take the end away again.".to_string());
        }
        let machine = life.machine();
        drop(life);
        let way = wireguard_nm::WAY;
        let text = match machine.look(&way, &Look::file(new_end::FILE)) {
            Answer::Text(text) => text,
            Answer::NoSuchFile => {
                return Err("No new end's config is waiting: it was shown already, or the router restarted since.".to_string())
            }
            Answer::Failed(why) => return Err(format!("The config could not be read: {why}")),
        };
        let name = new_end::waiting_name(&text).unwrap_or_else(|| "(unnamed)".into());
        let removed = crate::lifecycle::outside_a_plan(
            &*machine,
            crate::lifecycle::OutsideAPlan::ShownTunnelEnd,
            &way,
            &Command::remove_file(new_end::FILE),
        );
        shared.note(&format!(
            "the owner was shown the new tunnel end {name}'s config once; {}",
            match &removed {
                Ok(_) => "its file was removed".to_string(),
                Err(why) => format!("its file could not be removed ({why})"),
            }
        ));
        Ok((name, new_end::qr_svg(&text), text, removed.err()))
    })
    .await
    .unwrap_or_else(|_| Err("wickd could not finish that request.".into()));
    match shown {
        Ok((name, qr, text, not_removed)) => {
            let qr = qr
                .map(|svg| format!("<div class=\"qr\" role=\"img\" aria-label=\"QR code of the new end's config\">{svg}</div>"))
                .unwrap_or_else(|| "<p>This config is too long for a QR code; copy the text.</p>".into());
            let warning = match not_removed {
                None => {
                    "This is the only time it is shown: the router has removed it. Scan it now, or copy the text into the WireGuard app."
                        .to_string()
                }
                Some(why) => {
                    format!("It could not be removed from the router ({}); it may be shown again until the router restarts.", escape(&why))
                }
            };
            let body = format!("<p>{warning}</p>{qr}<pre><code>{}</code></pre>", escape(&text));
            page(&req, &format!("The new end {name}'s config"), &body)
        }
        Err(why) => page(&req, "A new end's config", &format!("<p class=\"problem\">{}</p>", escape(&why))),
    }
}

#[cfg(test)]
mod tests {
    use actix_web::test::TestRequest;

    use super::*;

    /// The page as drawn for a visitor whose `wick_theme` cookie is `theme`.
    fn drawn(theme: Option<&str>) -> String {
        let mut req = TestRequest::get().uri(PATH);
        if let Some(theme) = theme {
            req = req.insert_header((header::COOKIE, format!("wick_theme={theme}")));
        }
        let answer = page(&req.to_http_request(), "A new end's config", "<p>body</p>");
        let body = actix_web::rt::System::new().block_on(actix_web::body::to_bytes(answer.into_body()));
        body.map(|b| String::from_utf8_lossy(&b).into_owned()).unwrap_or_default()
    }

    /// The body and status of an answer, as text.
    fn read(answer: HttpResponse) -> (u16, String) {
        let code = answer.status().as_u16();
        let body = actix_web::rt::System::new().block_on(actix_web::body::to_bytes(answer.into_body()));
        (code, body.map(|b| String::from_utf8_lossy(&b).into_owned()).unwrap_or_default())
    }

    /// Black-box L4 and L7 (the rest lane's needs): a person who may not
    /// see the config is answered with a page that says why, in words.
    #[test]
    fn a_person_who_may_not_see_it_gets_a_page_that_says_why() {
        let (wick, folder) = crate::handler_tests::wick("new-end-person");
        let req = TestRequest::get().uri(PATH).to_http_request();
        let (code, body) = read(actix_web::rt::System::new().block_on(form_page(req, wick)));
        assert_eq!(code, 403);
        assert!(body.starts_with("<!doctype html>") && body.contains("Only the logged-in owner may see a new end&#39;s config."), "{body}");
        let _ = std::fs::remove_dir_all(folder);
    }

    /// A form without this login's token is told so in the words every
    /// other form uses (`pages::FORGED`), on a page.
    #[test]
    fn a_form_without_its_token_gets_the_forged_page() {
        let (wick, folder) = crate::handler_tests::wick("new-end-forged");
        let req = TestRequest::post().uri(PATH).to_http_request();
        req.extensions_mut().insert(Visitor::Owner { session: "s".into(), csrf: "right".into(), role: crate::roles::Role::Admin });
        let form = web::Form(vec![("csrf".to_string(), "wrong".to_string())]);
        let (code, body) = read(actix_web::rt::System::new().block_on(show_once(req, wick, form)));
        assert_eq!(code, 403);
        assert!(body.starts_with("<!doctype html>") && body.contains(&escape(crate::pages::FORGED)), "{body}");
        let _ = std::fs::remove_dir_all(folder);
    }

    /// An agent is answered in JSON, the shape every answer to it has.
    #[test]
    fn an_agent_gets_its_refusal_as_json() {
        let (wick, folder) = crate::handler_tests::wick("new-end-agent");
        let req = TestRequest::get().uri(PATH).to_http_request();
        req.extensions_mut().insert(Visitor::Agent { token: "reader".into(), scope: crate::config::Scope::Read });
        let (code, body) = read(actix_web::rt::System::new().block_on(form_page(req, wick)));
        assert_eq!(code, 403);
        let said: serde_json::Value = serde_json::from_str(&body).unwrap_or_default();
        assert_eq!(said["error"], "Only the logged-in owner may see a new end's config.", "{body}");
        let _ = std::fs::remove_dir_all(folder);
    }

    /// The ux record's open list (K-20): the login page and the other pages
    /// drawn without the frame follow the theme the visitor chose; this one
    /// was always in the machine's own.
    #[test]
    fn the_new_end_page_is_drawn_in_the_chosen_theme() {
        assert!(drawn(Some("dark")).contains("data-theme=\"dark\""));
        assert!(drawn(Some("light")).contains("data-theme=\"light\""));
        assert!(!drawn(None).contains("data-theme="), "no choice: the machine's own theme");
    }
}
