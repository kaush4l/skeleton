//! Refused before a page: the answers wickd makes when it turns a request
//! away, in the shape its asker reads (decision A174): an agent at `/mcp`
//! gets a JSON-RPC error, a program under `/api/` gets `{"error": …}`, and
//! a person gets a small page with the reason and a way to the start. The
//! guard's refusals (`gate.rs`) and the web layer's own (`steady.rs`) are
//! both answered here, so every asker meets one shape.
//!
//! It sits below the doors and above the guard and the page drawing it
//! uses (`guard.rs`, `html.rs`), so both layers can answer without naming a
//! page module (ARCH-13).
//!
//! Expert terms: content negotiation by route, JSON-RPC 2.0 error objects.

use actix_web::http::header::{self, HeaderValue};
use actix_web::http::StatusCode;
use actix_web::HttpResponse;

use crate::guard::{login_then, Refusal, ELSEWHERE_SAYS};
use crate::html::{self, escape};

/// The answer to a refusal of a request to `path`, in the asker's shape (BB-L4):
/// an agent at `/mcp` gets every refusal as a JSON-RPC error (its client
/// reads JSON), the API `{"error"}`, a person a page; and a 429 says
/// when to try again (`Retry-After`, the rate window's minute), as the
/// black-box research found missing.
pub fn answer(refusal: &Refusal, path: &str) -> HttpResponse {
    let mut response = match refusal {
        Refusal::Plain(status, says) => plain_for(Asker::of(path), *status, says),
        Refusal::ToLogin => HttpResponse::SeeOther().insert_header((header::LOCATION, login_then(path))).finish(),
        Refusal::Unauthorised(_) => refusal.response(),
        Refusal::Elsewhere { .. } => match Asker::of(path) {
            Asker::Person => elsewhere_page(path),
            asker => plain_for(asker, StatusCode::FORBIDDEN, ELSEWHERE_SAYS),
        },
    };
    if refusal.status() == StatusCode::TOO_MANY_REQUESTS {
        response.headers_mut().insert(header::RETRY_AFTER, HeaderValue::from_static("60"));
    }
    response
}

/// The page a person sees when the session is refused for its place: why,
/// and the login form one click away, coming back to the page asked for.
fn elsewhere_page(path: &str) -> HttpResponse {
    let head = html::bare_page_start("Log in again", None, "", false);
    let login = login_then(path);
    let body = format!("{head}<div class=\"frame simple login\"><main id=\"main\"><section class=\"card\"><h1>Log in again</h1><p role=\"alert\">{ELSEWHERE_SAYS}</p><p><a class=\"button primary\" href=\"{login}\">Log in</a></p></section></main></div></body></html>");
    HttpResponse::Forbidden().content_type("text/html; charset=utf-8").body(body)
}

/// Who asks, told by the path alone, so every refusal can be answered in
/// the shape its asker reads (A174).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Asker {
    /// An agent at `/mcp`: a JSON-RPC error.
    Agent,
    /// A program under `/api/`: `{"error": …}`.
    Program,
    /// A person in a browser: a page.
    Person,
}

impl Asker {
    pub fn of(path: &str) -> Asker {
        match path {
            "/mcp" => Asker::Agent,
            "/api" => Asker::Program,
            _ if path.starts_with("/api/") => Asker::Program,
            _ => Asker::Person,
        }
    }
}

/// A refusal in plain words, in the asker's shape (A174): what the guard
/// refuses, and what the web layer refuses for its own reasons
/// (`steady.rs`).
pub fn plain_for(asker: Asker, status: StatusCode, says: &str) -> HttpResponse {
    match asker {
        Asker::Agent => {
            HttpResponse::build(status).json(serde_json::json!({"jsonrpc": "2.0", "id": null, "error": {"code": -32000, "message": says}}))
        }
        Asker::Program => HttpResponse::build(status).json(serde_json::json!({ "error": says })),
        Asker::Person => bare_refusal(status, says),
    }
}

/// A refusal for a person before anyone is known (the guard's, BB-L4): a
/// page without the frame, since the asker may not be logged in.
pub fn bare_refusal(code: StatusCode, says: &str) -> HttpResponse {
    bare_message(code, "Refused", says)
}

/// A page with only a title and a sentence, for an answer made before
/// anyone is known (the guard's refusals, the web layer's own): the title
/// on the air, the words in a card, as every simple page has them (UX-24).
pub fn bare_message(code: StatusCode, title: &str, says: &str) -> HttpResponse {
    let head = html::bare_page_start(title, None, "", false);
    let (title, says) = (escape(title), escape(says));
    let body = format!("{head}<div class=\"frame simple\"><main id=\"main\"><div class=\"column\"><h1>{title}</h1></div><section class=\"card\"><p>{says}</p><p><a href=\"/\">Go to the start</a></p></section></main></div></body></html>");
    HttpResponse::build(code).content_type("text/html; charset=utf-8").body(body)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::guard::own_page;

    /// UI-11: the page asked for while logged out goes along to the login
    /// page, and only when it is one of wickd's own.
    #[test]
    fn the_login_redirect_carries_only_wickds_own_page() {
        let location =
            |path: &str| answer(&Refusal::ToLogin, path).headers().get(header::LOCATION).and_then(|v| v.to_str().ok()).map(str::to_string);
        assert_eq!(location("/c/wireless-network").as_deref(), Some("/login?next=/c/wireless-network"));
        for elsewhere in ["/", "//evil.example", "/\\evil", "/c/%2e%2e", "/c/../x", "/login", "https://evil.example", "/c/a?b=c"] {
            assert_eq!(location(elsewhere).as_deref(), Some("/login"), "{elsewhere}");
        }
        assert!(!own_page(&format!("/{}", "a".repeat(200))), "a long path is not carried");
    }
}
