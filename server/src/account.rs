//! The owner's account: changing the password, making and revoking agent
//! tokens, signing out everywhere (the Admin access page's forms, posted to
//! `/admin/<act>`), and the facts those cards show.
//!
//! These are wickd's own changes, not a job's plan: they change `wickd.json`
//! and the guard's memory, not the machine. So they keep their own rules,
//! each tested in `guard.rs` and here:
//!
//! - only a logged-in owner, with the form's CSRF token (the guard and
//!   [`Guard::csrf_ok`]); never an agent: no MCP tool and no API route
//!   reaches them;
//! - the password is asked again for a new password and a new token
//!   (docs/standard.md C-12, F-02), counted like a login attempt;
//! - the new password follows the same policy as `wickd password`, is
//!   hashed with Argon2id and a fresh salt, works at once, and ends every
//!   other login;
//! - a token is 256 random bits, shown once, stored as a hash with its name,
//!   first characters, scope and time (D-03); revoking removes it at once;
//! - a token may see who is at home (the device list, each device's usage)
//!   only when the owner said so as it was made (`people` on the form,
//!   `people_tokens` in `wickd.json`; A99, D-10); revoking takes that away;
//! - `wickd.json` is rewritten atomically, owner-only (`config::set_key`);
//! - every one is written in the journal with where it came from.

use std::net::IpAddr;
use std::time::Duration;

use actix_web::http::header;
use actix_web::{web, HttpMessage, HttpRequest, HttpResponse};
use wick_core::{Action, Node, Status};
use wick_router::jobs::admin_access::{self, Account, SessionRow, TokenRow};

use crate::config::{self, token_name_problem, Scope, LOGINS_SHOWN, MOST_TOKENS, REAUTH_WINDOW};
use crate::guard::{clear_cookie, Guard, Login, Token, Visitor, SESSION_COOKIE, TOKEN_ID_LENGTH};
use crate::secrets;
use crate::wick::Wick;

/// Words that mark a journal line as a login line.
const LOGIN_WORDS: &[&str] = &["logged in", "wrong password", "logins from", "login attempts", "password", "MCP token", "signed out"];

pub fn routes(config: &mut web::ServiceConfig) {
    config
        .route("/admin/password", web::post().to(password))
        .route("/admin/token", web::post().to(token))
        .route("/admin/revoke", web::post().to(revoke))
        .route("/admin/sign-out-everywhere", web::post().to(sign_out_everywhere));
}

type Form = web::Form<Vec<(String, String)>>;

fn value(form: &Form, key: &str) -> String {
    form.iter().rev().find(|(k, _)| k == key).map(|(_, v)| v.clone()).unwrap_or_default()
}

fn source(req: &HttpRequest) -> IpAddr {
    req.peer_addr().map(|a| a.ip()).unwrap_or(IpAddr::from([0, 0, 0, 0]))
}

/// The logged-in owner's session id, if the form is theirs (CSRF checked).
fn owner(req: &HttpRequest, form: &Form) -> Option<String> {
    let visitor = req.extensions().get::<Visitor>().cloned()?;
    match &visitor {
        Visitor::Owner { session, .. } if Guard::csrf_ok(&visitor, form) => Some(session.clone()),
        _ => None,
    }
}

/// A short page with a result, inside the usual frame.
async fn said(wick: &web::Data<Wick>, req: &HttpRequest, title: &str, says: &str, status: Status) -> HttpResponse {
    let body = Node::column(vec![
        wick_core::screen::message_screen(title, says, status),
        Node::link("Back to Admin access", Action::open("admin-access")),
    ]);
    crate::pages::show(wick, req, title, Some("admin-access"), body).await
}

async fn refused(wick: &web::Data<Wick>, req: &HttpRequest) -> HttpResponse {
    let mut response = said(wick, req, "Refused", crate::pages::FORGED, Status::Problem).await;
    *response.status_mut() = actix_web::http::StatusCode::FORBIDDEN;
    response
}

/// Check the owner's password again; `Err` is the sentence to show.
fn confirm(wick: &Wick, session: &str, from: IpAddr, password: &str) -> Result<(), String> {
    match wick.guard.confirm(session, from, password) {
        Login::Right => Ok(()),
        Login::Wrong => {
            wick.wrong_password(from, " (asked again on Admin access)");
            Err("That password is not right.".into())
        }
        Login::Paused { seconds, tell } => {
            if tell {
                wick.note(&format!("logins from {from} pause for {seconds} s after wrong passwords (further refusals are not written)"));
            }
            Err(format!("Too many wrong passwords from this address. Try again in {seconds} s."))
        }
        Login::Busy { seconds, .. } => Err(format!("Too many login attempts right now, from anywhere. Try again in {seconds} s.")),
    }
}

/// Write the tokens the guard holds into `wickd.json`: the named ones as
/// `mcp_tokens`, and the older unnamed one kept or cleared.
fn save_tokens(wick: &Wick) -> Result<(), String> {
    let tokens = wick.guard.tokens();
    let named: Vec<config::TokenEntry> = tokens.iter().filter(|t| !t.id.is_empty()).map(Token::entry).collect();
    let value = serde_json::to_value(&named).map_err(|e| format!("Could not write the tokens: {e}."))?;
    config::set_key(&wick.settings, "mcp_tokens", value)?;
    if !tokens.iter().any(|t| t.id.is_empty()) {
        config::set_key(&wick.settings, "mcp_token_hash", serde_json::Value::Null)?;
    }
    Ok(())
}

/// Let the token `name` see who is at home, or not (`people_tokens` in
/// `wickd.json`; decision A99, docs/standard.md D-10). A revoked token's
/// name leaves the list, so a new token by the same name starts without.
fn let_see_people(wick: &Wick, name: &str, people: bool) -> Result<(), String> {
    let mut granted = config::people_tokens(&wick.settings);
    let had = granted.iter().any(|n| n == name);
    if had == people {
        return Ok(());
    }
    granted.retain(|n| n != name);
    if people {
        granted.push(name.to_string());
    }
    config::set_key(&wick.settings, "people_tokens", serde_json::json!(granted)).map(|_| ())
}

async fn password(req: HttpRequest, wick: web::Data<Wick>, form: Form) -> HttpResponse {
    let Some(session) = owner(&req, &form) else { return refused(&wick, &req).await };
    let from = source(&req);
    let (current, new, again) = (value(&form, "current"), value(&form, "new"), value(&form, "again"));
    let shared = wick.clone();
    let done = web::block(move || -> Result<String, String> {
        if shared.guard.dev() {
            return Err("There is no password in development mode.".into());
        }
        confirm(&shared, &session, from, &current)?;
        if let Some(problem) = secrets::password_problem(&new) {
            return Err(problem);
        }
        if new != again {
            return Err("The two new passwords were not the same; nothing was changed.".into());
        }
        if new == current {
            return Err("The new password is the same as the current one.".into());
        }
        let hash = secrets::hash(&new)?;
        config::set_key(&shared.settings, "admin_password_hash", serde_json::Value::String(hash.clone()))?;
        shared.guard.set_password_hash(hash);
        let ended = shared.guard.end_other_sessions(&session);
        shared.note(&format!("the owner changed the admin password from {from}; {ended} other login(s) ended"));
        Ok(format!("The password is changed and in use now. {ended} other login(s) ended."))
    })
    .await
    .unwrap_or_else(|_| Err("wickd could not finish that request.".into()));
    match done {
        Ok(says) => said(&wick, &req, "Password changed", &says, Status::Ok).await,
        Err(why) => said(&wick, &req, "Password not changed", &why, Status::Problem).await,
    }
}

async fn token(req: HttpRequest, wick: web::Data<Wick>, form: Form) -> HttpResponse {
    let Some(session) = owner(&req, &form) else { return refused(&wick, &req).await };
    let from = source(&req);
    let (name, scope, password) = (value(&form, "name"), value(&form, "scope"), value(&form, "password"));
    let people = value(&form, "people") == "on";
    let shared = wick.clone();
    let done = web::block(move || -> Result<(String, String), String> {
        confirm(&shared, &session, from, &password)?;
        if let Some(problem) = token_name_problem(&name) {
            return Err(problem);
        }
        let scope = Scope::from_word(&scope).ok_or("Choose what the token may do: read, plan or apply.")?;
        let tokens = shared.guard.tokens();
        if tokens.iter().any(|t| t.name == name) {
            return Err(format!("There is already a token called {name}."));
        }
        let most = usize::try_from(shared.parameter(&MOST_TOKENS)).unwrap_or(0);
        if tokens.len() >= most {
            return Err(tokens_full(most));
        }
        let secret = secrets::token()?;
        let id = secret.get(..TOKEN_ID_LENGTH).unwrap_or_default().to_string();
        let created = wick_router::journal::utc_timestamp(std::time::SystemTime::now());
        shared.guard.add_token(Token { name: name.clone(), id: id.clone(), hash: secrets::hash(&secret)?, scope, created });
        if let Err(why) = save_tokens(&shared).and_then(|()| let_see_people(&shared, &name, people)) {
            shared.guard.revoke_token(&name);
            return Err(why);
        }
        let sees = if people { "; it may see who is at home" } else { "" };
        shared.note(&format!("the owner made MCP token {name} ({id}, scope {}{sees}) from {from}", scope.word()));
        Ok((name, secret))
    })
    .await
    .unwrap_or_else(|_| Err("wickd could not finish that request.".into()));
    match done {
        Ok((name, secret)) => {
            let body = Node::column(vec![
                wick_core::screen::message_screen(
                    "Token made",
                    &format!("This is the token {name}. It is shown only now: copy it into the agent. Only its hash is kept. Agents send it as: Authorization: Bearer <token>"),
                    Status::Ok,
                ),
                Node::card(vec![Node::code(secret)]),
                Node::link("Back to Admin access", Action::open("admin-access")),
            ]);
            crate::pages::show(&wick, &req, "Token made", Some("admin-access"), body).await
        }
        Err(why) => said(&wick, &req, "No token made", &why, Status::Problem).await,
    }
}

async fn revoke(req: HttpRequest, wick: web::Data<Wick>, form: Form) -> HttpResponse {
    if owner(&req, &form).is_none() {
        return refused(&wick, &req).await;
    }
    let from = source(&req);
    let name = value(&form, "token");
    let shared = wick.clone();
    let done = web::block(move || -> Result<String, String> {
        if !shared.guard.revoke_token(&name) {
            return Err(format!("There is no token called {}.", wick_router::net::safe_name(&name)));
        }
        save_tokens(&shared)?;
        let_see_people(&shared, &name, false)?;
        shared.note(&format!("the owner revoked MCP token {name} from {from}"));
        Ok(format!("The token {name} is revoked: its next request is refused."))
    })
    .await
    .unwrap_or_else(|_| Err("wickd could not finish that request.".into()));
    match done {
        Ok(says) => said(&wick, &req, "Token revoked", &says, Status::Ok).await,
        Err(why) => said(&wick, &req, "Not revoked", &why, Status::Problem).await,
    }
}

async fn sign_out_everywhere(req: HttpRequest, wick: web::Data<Wick>, form: Form) -> HttpResponse {
    if owner(&req, &form).is_none() {
        return refused(&wick, &req).await;
    }
    let ended = wick.guard.end_all_sessions();
    crate::wick::note_off(&wick, format!("the owner signed out everywhere from {} ({ended} login(s) ended)", source(&req))).await;
    HttpResponse::SeeOther()
        .insert_header((header::LOCATION, "/login"))
        .append_header((header::SET_COOKIE, clear_cookie(SESSION_COOKIE, "/")))
        .finish()
}

/// The facts the Admin access page's owner cards show.
pub fn account(wick: &Wick, session: &str, recent: &[String]) -> Account {
    let minutes = |d: Duration| d.as_secs() / 60;
    let shown = usize::try_from(wick.parameter(&LOGINS_SHOWN)).unwrap_or(0);
    let mut logins: Vec<String> = recent.iter().filter(|l| LOGIN_WORDS.iter().any(|w| l.contains(w))).cloned().collect();
    let skip = logins.len().saturating_sub(shown);
    logins.drain(..skip);
    let people = config::people_tokens(&wick.settings);
    // The row says what the token may do, and whether it may see who is at
    // home: the one grant the scope does not show (K-1).
    let may = |t: &Token| {
        if people.contains(&t.name) {
            format!("{}; sees who is at home (devices, usage)", t.scope.word())
        } else {
            t.scope.word().to_string()
        }
    };
    Account {
        password_set: wick.guard.has_password(),
        tokens: wick
            .guard
            .tokens()
            .iter()
            .map(|t| TokenRow {
                name: t.name.clone(),
                id: if t.id.is_empty() { "(older token)".into() } else { t.id.clone() },
                scope: may(t),
                created: if t.created.is_empty() { "-".into() } else { t.created.clone() },
            })
            .collect(),
        sessions: wick
            .guard
            .logins(session)
            .iter()
            .map(|l| SessionRow {
                from: l.from.to_string(),
                started_minutes_ago: minutes(l.age),
                idle_minutes: minutes(l.idle),
                this_one: l.this_one,
                fresh: l.fresh,
            })
            .collect(),
        logins: logins.into_iter().map(|l| wick_router::jobs::system::change_line(&l)).collect(),
        listening: wick.listening.clone(),
        fresh_minutes: u64::try_from(wick.parameter(&REAUTH_WINDOW)).unwrap_or(0),
        dev: wick.guard.dev(),
    }
}

/// The owner's cards, drawn by the admin-access job from these facts.
pub fn cards(wick: &Wick, session: &str, recent: &[String]) -> Node<Action> {
    admin_access::account_page(&account(wick, session, recent))
}

/// What making a token says when there are `most` already, with where
/// that number is set.
pub fn tokens_full(most: usize) -> String {
    let advice = config::tuning_advice(&MOST_TOKENS, i64::try_from(most).unwrap_or(i64::MAX));
    format!("There are {most} tokens already (raise it with {advice} in wickd.json); revoke one first.")
}
