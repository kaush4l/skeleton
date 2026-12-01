//! The static files' version, in their addresses: `/style.css?v=<version>`.
//! A browser may keep a file asked for by its versioned address for a
//! year; a wickd whose files differ gives them another address, so nothing
//! stale is kept (`steady.rs` serves them so, and answers a matching
//! `If-None-Match` with 304).
//!
//! The version is a hash of the files' bytes (`steady::files_version`),
//! worked out once at start and kept here, at the bottom of the server, so
//! the page drawing (`html.rs`) and the web layer both read it without
//! naming each other (ARCH-13). Until it is kept (a unit test that draws a
//! page alone), the addresses carry [`UNVERSIONED`].
//!
//! Expert terms: cache busting by content hash, `Cache-Control: immutable`.

use std::sync::OnceLock;

/// The version in the addresses before start has worked one out.
pub const UNVERSIONED: &str = "0";

static VERSION: OnceLock<String> = OnceLock::new();

/// Keep the files' version; the first one kept stays (each worker's app
/// offers the same).
pub fn keep_version(version: impl FnOnce() -> String) {
    let _ = VERSION.get_or_init(version);
}

/// The static files' version, as kept at start.
pub fn asset_version() -> &'static str {
    VERSION.get().map_or(UNVERSIONED, String::as_str)
}

/// A static file's address with its version: `/style.css?v=<version>`.
pub fn asset_url(path: &str) -> String {
    format!("{path}?v={}", asset_version())
}
