//! The internet check's address, as a setting two jobs share.
//!
//! The uplink job asks a check address once through the uplink, and load
//! balancing once through each uplink (curl's [`probe`](super::curl::probe)):
//! does it answer "204, no content", or is a sign-in page in the way? Both
//! keep the address in a setting named `check_address`, and both take a
//! typed one the same way, so that way is written here once (ARCH-18).
//!
//! What is read: the page's changes. What it changes: the one setting.

use wick_core::{Changes, Problem};

use super::curl::ProbeUrl;

/// The setting's name on both pages.
pub const FIELD: &str = "check_address";

/// Takes a typed check address. One that is not a check address leaves the
/// old one in place and says why, under the field.
pub fn take(changes: &Changes, address: &mut ProbeUrl, problems: &mut Vec<Problem>) {
    if let Some(text) = changes.get(FIELD) {
        match ProbeUrl::parse(text.trim()) {
            Ok(url) => *address = url,
            Err(why) => problems.push(Problem::about(FIELD, why)),
        }
    }
}
