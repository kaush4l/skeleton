//! The gate: the middleware that runs the guard on every request, before
//! any page (architecture A44). It asks the guard whether the request is
//! admitted (`Guard::admit`; a token's hash on a blocking thread), reads the
//! whole body within `body_timeout_seconds` and its limit, answers a
//! refusal in its asker's shape (`refused.rs`), and hardens every answer
//! (`guard::harden`).
//!
//! It reaches the guard as the app's own data (`web::Data<Guard>`), not
//! through `Wick`, so the guard's door sits below everything else wickd
//! keeps (ARCH-13).
//!
//! Expert terms: middleware, request body buffering with a deadline (408)
//! and a size limit (413).

use std::net::IpAddr;
use std::time::Duration;

use actix_web::body::{EitherBody, MessageBody};
use actix_web::dev::{ServiceRequest, ServiceResponse};
use actix_web::http::header::{self, HeaderValue};
use actix_web::http::{Method, StatusCode};
use actix_web::middleware::Next;
use actix_web::{web, Error, HttpMessage};

use crate::guard::{harden, Admit, Guard, Refusal, Visitor};

const BODY_TOO_SLOW: Refusal =
    Refusal::Plain(StatusCode::REQUEST_TIMEOUT, "The request's body did not arrive in time (body_timeout_seconds).");
const BODY_TOO_BIG: Refusal = Refusal::Plain(StatusCode::PAYLOAD_TOO_LARGE, "The request is larger than wickd reads (request_limit_kib).");
/// What a DD-WRT import over its limit is told: the importer's own limit,
/// which is not `request_limit_kib` (BB-15).
pub const IMPORT_TOO_BIG_SAYS: &str =
    "A DD-WRT settings file is read up to 1 MiB, with room for the form around it; this one is larger. Nothing was done.";
const IMPORT_TOO_BIG: Refusal = Refusal::Plain(StatusCode::PAYLOAD_TOO_LARGE, IMPORT_TOO_BIG_SAYS);
const BODY_BROKEN: Refusal = Refusal::Plain(StatusCode::BAD_REQUEST, "The request's body could not be read.");

/// The middleware: admit or refuse, then harden every response.
pub async fn gate(mut req: ServiceRequest, next: Next<impl MessageBody>) -> Result<ServiceResponse<EitherBody<impl MessageBody>>, Error> {
    let source = req.peer_addr().map_or(IpAddr::from([0, 0, 0, 0]), |a| a.ip());
    let verdict = match req.app_data::<web::Data<Guard>>().cloned() {
        Some(guard) => admitted(guard, &req, source).await,
        None => Err(Refusal::Plain(StatusCode::INTERNAL_SERVER_ERROR, "wickd is not set up.")),
    };
    if let (Err(Refusal::Elsewhere { made_from, first: true }), Some(guard)) = (&verdict, req.app_data::<web::Data<Guard>>().cloned()) {
        // One line a session (ARCH-23), off the web server's thread.
        let line = format!(
            "a login made from {made_from} was sent from {source}: refused, as a login is good only from the address it was made from"
        );
        let _ = web::block(move || guard.tell(&line)).await;
    }
    let verdict = match (verdict, req.app_data::<web::Data<Guard>>().map(|guard| guard.body_limits())) {
        (Ok(visitor), Some((time, most))) => {
            let allowed = body_most_for(&visitor, req.method(), req.path(), most);
            let importing = allowed > most;
            let read = whole_body_in_time(&mut req, time, allowed).await;
            read.map(|()| visitor).map_err(|refusal| if importing && refusal == BODY_TOO_BIG { IMPORT_TOO_BIG } else { refusal })
        }
        (verdict, _) => verdict,
    };
    match verdict {
        Ok(visitor) => {
            req.extensions_mut().insert(visitor);
            let kept_for_back = kept_for_back(req.method(), req.path());
            let app = req.path().starts_with("/app/");
            let mut response = next.call(req).await?;
            // The app's files carry their own policy (app_api::app_policy).
            let own_policy = app.then(|| response.headers().get(header::CONTENT_SECURITY_POLICY).cloned()).flatten();
            harden(response.headers_mut());
            if let Some(policy) = own_policy {
                response.headers_mut().insert(header::CONTENT_SECURITY_POLICY, policy);
            }
            if kept_for_back {
                response.headers_mut().insert(header::CACHE_CONTROL, HeaderValue::from_static("private, no-cache"));
            }
            Ok(response.map_into_left_body())
        }
        Err(refusal) => {
            let answer = crate::refused::answer(&refusal, req.path());
            let mut response = req.into_response(answer);
            harden(response.headers_mut());
            Ok(response.map_into_right_body())
        }
    }
}

/// The DD-WRT import's address (`dropin.rs` serves it): the one place a
/// body may be larger than `request_limit_kib`.
pub const IMPORT_PATH: &str = "/import/dd-wrt";

/// Who asks, if the guard admits them: its first look (host, origin,
/// session), then a token's hash and the journal line, if any, on a
/// blocking thread (the line too: research RQ-M4).
async fn admitted(guard: web::Data<Guard>, req: &ServiceRequest, source: IpAddr) -> Result<Visitor, Refusal> {
    let authority = req.uri().authority().map(|a| a.as_str());
    match guard.admit(req.method(), req.path(), req.query_string(), req.headers(), authority, source)? {
        Admit::Visitor(visitor) => Ok(visitor),
        Admit::Token(token) => {
            let checked = web::block(move || {
                let (result, began) = guard.check_token(source, &token);
                if began {
                    guard.tell(&format!("wrong MCP tokens from {source}: it pauses before trying again"));
                }
                result
            })
            .await;
            checked.unwrap_or(Err(Refusal::Plain(StatusCode::INTERNAL_SERVER_ERROR, "wickd could not check the token.")))
        }
    }
}

/// Room for the form around an imported settings file: the multipart
/// boundaries, headers, the CSRF token and an empty text box.
const IMPORT_FORM_ROOM: usize = 64 * 1024;

/// The most a DD-WRT import posted by the owner may be (K-27): the
/// importer's own limit on the settings ([`LARGEST_INPUT`], 1 MiB), with
/// room for the form around them. A full `nvram show` or `nvrambak.bin`
/// can pass `request_limit_kib` (64 KiB by default).
///
/// [`LARGEST_INPUT`]: wick_router::dropin::nvram::LARGEST_INPUT
pub const IMPORT_MOST: usize = wick_router::dropin::nvram::LARGEST_INPUT + IMPORT_FORM_ROOM;

/// How large this request's body may be: `most` (`request_limit_kib`),
/// except a logged-in owner's DD-WRT import, which may be [`IMPORT_MOST`].
/// Only after the guard knows who asks, so a stranger never gets more.
fn body_most_for(visitor: &Visitor, method: &Method, path: &str, most: usize) -> usize {
    match visitor {
        Visitor::Owner { .. } if method == Method::POST && path == IMPORT_PATH => most.max(IMPORT_MOST),
        _ => most,
    }
}

/// May this answer be kept by the browser for Back (`private, no-cache`)
/// instead of `no-store`? Only the DD-WRT import form's own page (UI-12):
/// with `no-store`, Back after a refused import loses the pasted settings.
/// The page holds nothing secret until it is posted (its form token is
/// tied to the owner's session, which this browser holds anyway); it is
/// kept by this browser only (`private`) and asked for again each time
/// (`no-cache`).
fn kept_for_back(method: &Method, path: &str) -> bool {
    method == Method::GET && path == IMPORT_PATH
}

/// Read the request's whole body before any handler sees it: within
/// `time` (else 408) and at most `most` bytes (else 413). The handler then
/// reads it from memory, so a sender that trickles its body one byte a
/// second holds its connection for `time` at most (docs/judging WB2-08).
async fn whole_body_in_time(req: &mut ServiceRequest, time: Duration, most: usize) -> Result<(), Refusal> {
    // The connection reads only what this body may be (RUN-21): its stated
    // length, or for a chunked body the limit and its framing.
    let pace = req.conn_data::<std::rc::Rc<crate::reading::Pace>>().cloned();
    if let Some(pace) = &pace {
        let headers = req.headers();
        let length = headers.get(header::CONTENT_LENGTH).and_then(|v| v.to_str().ok()).and_then(|v| v.trim().parse::<usize>().ok());
        let wanted = match length {
            Some(length) => length.min(most),
            None if headers.contains_key(header::TRANSFER_ENCODING) => most.saturating_add(crate::reading::READ_STEP),
            None => 0,
        };
        pace.body_wanted(wanted);
    }
    let stream = actix_web::body::BodyStream::new(req.take_payload());
    let read = actix_web::rt::time::timeout(time, actix_web::body::to_bytes_limited(stream, most)).await;
    if let Some(pace) = &pace {
        pace.body_read();
    }
    match read {
        Err(_) => Err(BODY_TOO_SLOW),
        Ok(Err(_)) => Err(BODY_TOO_BIG),
        Ok(Ok(Err(_))) => Err(BODY_BROKEN),
        Ok(Ok(Ok(body))) => {
            req.set_payload(actix_web::dev::Payload::from(body));
            req.extensions_mut().insert(BodyRead);
            Ok(())
        }
    }
}

/// Marks a request whose body was read to its end (by
/// [`whole_body_in_time`]): the web layer closes the connection after
/// answering any other request that sent a body (BB-13).
#[derive(Clone, Copy, Debug)]
pub struct BodyRead;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::Scope;

    /// K-27: a full DD-WRT settings file can pass the 64 KiB request
    /// limit; the owner's import gets the importer's own limit, nobody else.
    #[test]
    fn only_the_owners_import_may_be_larger_than_the_request_limit() {
        let owner = Visitor::Owner { session: "s".into(), csrf: "c".into(), role: crate::roles::Role::Admin };
        let agent = Visitor::Agent { token: "t".into(), scope: Scope::Apply };
        let most = 64 * 1024;
        assert_eq!(body_most_for(&owner, &Method::POST, IMPORT_PATH, most), IMPORT_MOST);
        const { assert!(IMPORT_MOST > 1024 * 1024, "a 1 MiB nvram with its form") };
        assert_eq!(body_most_for(&Visitor::Public, &Method::POST, IMPORT_PATH, most), most, "not before a login");
        assert_eq!(body_most_for(&agent, &Method::POST, IMPORT_PATH, most), most);
        assert_eq!(body_most_for(&owner, &Method::POST, "/c/system", most), most);
    }

    #[test]
    fn only_the_import_form_is_kept_for_back() {
        assert!(kept_for_back(&Method::GET, IMPORT_PATH));
        assert!(!kept_for_back(&Method::POST, IMPORT_PATH), "the answer with the plans is not");
        assert!(!kept_for_back(&Method::GET, "/c/system") && !kept_for_back(&Method::GET, "/login"));
    }
}
