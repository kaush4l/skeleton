//! The Wi-Fi password (WPA passphrase): one checked type for every job that
//! hands one to a Wi-Fi program.
//!
//! In plain words: the wireless network gives its password to hostapd (or
//! NetworkManager's hotspot), and the uplink gives the password of someone
//! else's Wi-Fi to NetworkManager. Both are the same kind of word with the
//! same rules, so both jobs use this one type rather than one job's.
//!
//! Expert terms: a WPA2 passphrase (IEEE 802.11i: 8 to 63 printable ASCII
//! characters; hostapd's `wpa_passphrase=`, NetworkManager's
//! `802-11-wireless-security.psk`), also the SAE password for WPA3. It is
//! never shown: `{:?}` says "(hidden)", and [`Passphrase::expose`] gives it
//! only to the file a program reads.

use std::fmt;

use serde::{Deserialize, Serialize};
use wick_core::Problem;

/// How long a WPA passphrase may be, in characters (IEEE 802.11i: 8 to 63
/// printable ASCII characters).
pub const PASSPHRASE_CHARS: std::ops::RangeInclusive<usize> = 8..=63;

/// The Wi-Fi password (WPA passphrase): empty when wickd does not know it,
/// otherwise 8 to 63 printable ASCII characters, not starting or ending with
/// a space. `{:?}` never shows it; [`Passphrase::expose`] gives it to the one
/// place that needs it, the access point's own file.
#[derive(Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct Passphrase(String);

impl Passphrase {
    pub fn parse(text: &str) -> Result<Passphrase, String> {
        if text.is_empty() {
            return Ok(Passphrase::default());
        }
        match check_password(text) {
            Some(problem) => Err(problem.says),
            None => Ok(Passphrase(text.to_string())),
        }
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// The password itself: only for the file the access point reads (and
    /// marked secret there, so every display shows "(hidden)").
    pub fn expose(&self) -> &str {
        &self.0
    }
}

impl fmt::Debug for Passphrase {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(if self.0.is_empty() { "Passphrase(not known)" } else { "Passphrase((hidden))" })
    }
}

impl TryFrom<String> for Passphrase {
    type Error = String;
    fn try_from(text: String) -> Result<Passphrase, String> {
        Passphrase::parse(&text)
    }
}

impl From<Passphrase> for String {
    fn from(passphrase: Passphrase) -> String {
        passphrase.0
    }
}

/// WPA passphrase rules (IEEE 802.11i: 8 to 63 printable ASCII characters).
pub fn check_password(password: &str) -> Option<Problem> {
    let problem = |says: &str| Some(Problem::about("password", says));
    if !PASSPHRASE_CHARS.contains(&password.chars().count()) {
        return problem("The password must be 8 to 63 characters long.");
    }
    if !password.chars().all(|c| c.is_ascii() && !c.is_ascii_control()) {
        return problem("The password may use only plain letters, digits, spaces and the symbols on a US keyboard.");
    }
    if password.starts_with(' ') || password.ends_with(' ') {
        return problem("The password cannot start or end with a space (devices often drop it).");
    }
    None
}
