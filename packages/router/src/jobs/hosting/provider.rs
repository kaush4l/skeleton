//! Who keeps the public name, and how to read what it answered.
//!
//! In plain words: a public name is kept by a provider. Each provider is
//! told the home's address in its own way: DuckDNS and deSEC have their own
//! addresses; many others (No-IP, Dynu, Hurricane Electric) speak one shared
//! protocol, "dyndns2", on a server of their own; and any other can be
//! given as an HTTPS update address of the owner's. After each update the
//! provider answers a word (`good`, `nochg`, `badauth` ...). This file turns
//! that word into a sentence, and says when the answer means "stop": then
//! the same request is never sent again until the owner changes it, or,
//! for the provider's own trouble, until a while has passed.
//!
//! Expert terms: the dyndns2 update protocol (`/nic/update?hostname=`,
//! HTTP Basic authentication, return codes), as No-IP's and Dynu's public
//! pages describe it; deSEC's dynDNS API; DuckDNS's HTTP API. Every rule
//! here is written from those pages (the hosting chapter names them); no
//! client's code or text is copied.
//!
//! Nothing here is read from the machine: these are the owner's checked
//! values and the reading of an answer the way looked at.

use serde::{Deserialize, Serialize};

use crate::net::DomainName;

/// Who keeps the public name.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Provider {
    /// No public name.
    #[default]
    None,
    /// DuckDNS: `<name>.duckdns.org`, updated with
    /// `https://www.duckdns.org/update?domains=<name>&token=<token>`; it
    /// answers `OK` or `KO`.
    DuckDns,
    /// deSEC: any name it serves (`<name>.dedyn.io` is free), updated with
    /// `https://update.dedyn.io/?hostname=<name>` and the token as the
    /// password; it answers `good`.
    Desec,
    /// A server that speaks dyndns2: `https://<server>/nic/update?hostname=<name>`,
    /// with a user name and the token as the password.
    Dyndns2,
    /// The owner's own HTTPS update address, with `{name}` where the name
    /// goes; a user name and the token as the password.
    Custom,
}

impl Provider {
    pub const ALL: [Provider; 5] = [Provider::None, Provider::DuckDns, Provider::Desec, Provider::Dyndns2, Provider::Custom];

    pub fn word(self) -> &'static str {
        match self {
            Provider::None => "none",
            Provider::DuckDns => "duckdns",
            Provider::Desec => "desec",
            Provider::Dyndns2 => "dyndns2",
            Provider::Custom => "custom",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Provider::None => "No public name",
            Provider::DuckDns => "DuckDNS (name.duckdns.org)",
            Provider::Desec => "deSEC (name.dedyn.io, or your own domain there)",
            Provider::Dyndns2 => "A dyndns2 server (No-IP, Dynu, Hurricane Electric and others)",
            Provider::Custom => "My own update address (HTTPS)",
        }
    }

    /// Does the update need the owner's user name (HTTP Basic)?
    pub fn needs_user_name(self) -> bool {
        matches!(self, Provider::Dyndns2 | Provider::Custom)
    }

    /// Why this provider cannot keep an IPv6 record here, if it cannot.
    pub fn why_no_ipv6(self) -> Option<&'static str> {
        match self {
            Provider::DuckDns => Some(
                "DuckDNS takes an IPv6 address only when it is written into the request (it does not read it from the connection), and a scheduled update must send the same request every time. Use deSEC or a dyndns2 server for an IPv6 record.",
            ),
            Provider::None => Some("Choose a public name provider first."),
            _ => None,
        }
    }
}

/// The address family one update request goes over: the provider sets the
/// record of that family to the address the request came from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Family {
    V4,
    V6,
}

impl Family {
    pub fn record(self) -> &'static str {
        match self {
            Family::V4 => "IPv4 record (A)",
            Family::V6 => "IPv6 record (AAAA)",
        }
    }
}

/// The longest user name this page takes.
const USER_NAME_MOST: usize = 128;

/// A user name for HTTP Basic: letters, digits and `. _ @ + -` (an e-mail
/// address fits, as No-IP asks), never `:`, quotes, spaces or new lines,
/// so it cannot break the curl file it is written into.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct UserName(String);

impl UserName {
    pub fn parse(text: &str) -> Result<UserName, String> {
        let allowed = |c: char| c.is_ascii_alphanumeric() || "._@+-".contains(c);
        if text.is_empty() || text.len() > USER_NAME_MOST || !text.chars().all(allowed) || text.starts_with('-') {
            return Err(format!("A user name is 1 to {USER_NAME_MOST} letters, digits, ., _, @, + or -, as the provider gave it."));
        }
        Ok(UserName(text.to_string()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl TryFrom<String> for UserName {
    type Error = String;
    fn try_from(text: String) -> Result<UserName, String> {
        UserName::parse(&text)
    }
}

impl From<UserName> for String {
    fn from(name: UserName) -> String {
        name.0
    }
}

/// The place in an update address where the public name goes.
pub const NAME_PLACE: &str = "{name}";

/// The longest update address this page takes.
pub const ADDRESS_MOST: usize = 200;

/// Query keys that carry a secret: an address holding one would leave the
/// secret in the provider's logs (deSEC's page warns of exactly that).
const SECRET_KEYS: &[&str] = &["password", "pass", "passwd", "pwd", "token", "key", "apikey", "api_key", "secret", "auth"];

/// The owner's update address: `https://`, a name of two labels or more, an
/// optional port, then a path and query of plain characters, with
/// `{name}` where the public name goes. No user name or password in it, no
/// key that carries a secret, nothing curl would read as a pattern
/// (`[ ] { }` other than the one place), no quote, backslash, `#` or space.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct UpdateAddress(String);

impl UpdateAddress {
    pub fn parse(text: &str) -> Result<UpdateAddress, String> {
        if text.len() > ADDRESS_MOST {
            return Err(format!("An update address can be at most {ADDRESS_MOST} characters."));
        }
        let Some(rest) = text.strip_prefix("https://") else {
            return Err("The update address must start with https://: the provider's answer and your name travel over HTTPS only.".into());
        };
        let (place, tail) = rest.split_at(rest.find(['/', '?']).unwrap_or(rest.len()));
        if place.contains('@') {
            return Err("No user name or password in the address: write them in \"Provider user name\" and \"Provider token\".".into());
        }
        let host = place.split_once(':').map_or(place, |(host, port)| if crate::net::parse_port(port).is_ok() { host } else { "" });
        let plain = |c: char| c.is_ascii_alphanumeric() || "-._~/%?&=+,:".contains(c);
        if !DomainName::parse(host).is_ok_and(|name| name.labels() >= 2) || !tail.replace(NAME_PLACE, "").chars().all(plain) {
            return Err(format!(
                "That is not an update address like https://dyn.example.net/update?host={NAME_PLACE}: a host name, then plain letters, digits and / ? & = - . _ ~ % + , : with {NAME_PLACE} where the name goes."
            ));
        }
        if let Some(key) = secret_key(tail) {
            return Err(format!(
                "The address may not carry a secret (\"{key}=\"): the provider's logs would keep it. Write the secret in \"Provider token\": it is sent as the password, never in the address."
            ));
        }
        Ok(UpdateAddress(text.to_string()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// The address with the public name in its place.
    pub fn for_name(&self, name: &DomainName) -> String {
        self.0.replace(NAME_PLACE, name.as_str())
    }
}

/// The first query key that names a secret, lower case.
fn secret_key(tail: &str) -> Option<String> {
    let query = tail.split_once('?')?.1;
    query.split('&').filter_map(|pair| pair.split('=').next()).map(str::to_ascii_lowercase).find(|k| SECRET_KEYS.contains(&k.as_str()))
}

impl TryFrom<String> for UpdateAddress {
    type Error = String;
    fn try_from(text: String) -> Result<UpdateAddress, String> {
        UpdateAddress::parse(&text)
    }
}

impl From<UpdateAddress> for String {
    fn from(address: UpdateAddress) -> String {
        address.0
    }
}

/// What an answer asks of the next update.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Next {
    /// Send again when it is time.
    Fine,
    /// Never send the same request again: the owner must change something.
    Stop,
    /// The provider's own trouble: wait a while before the next request.
    Wait,
}

/// One answer read: the sentence for the page, and what it asks of the next
/// update.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Said {
    pub words: String,
    pub next: Next,
}

/// The answers this page knows, by their first word: the dyndns2 codes as
/// No-IP's "Interpret Response" page and Dynu's "IP Update Protocol" page
/// list them, deSEC's `good` and DuckDNS's `OK` and `KO`.
const KNOWN: &[(&str, Next, &str)] = &[
    ("good", Next::Fine, "the provider took the address"),
    ("ok", Next::Fine, "the provider took the address"),
    ("nochg", Next::Fine, "the address was already the same; nothing changed (too many of these can get a client blocked, so update at most a few times a day)"),
    ("ko", Next::Stop, "the provider refused the update: check the name and the token"),
    ("badauth", Next::Stop, "the user name or the token is wrong"),
    ("nohost", Next::Stop, "this name is not in your account"),
    ("notfqdn", Next::Stop, "the name is not a whole name, like myhome.example.net"),
    ("numhost", Next::Stop, "too many names in one request"),
    ("badagent", Next::Stop, "the provider has blocked this client"),
    ("!donator", Next::Stop, "the request asked for something your account does not have"),
    ("abuse", Next::Stop, "the provider has blocked your account for abuse"),
    ("unknown", Next::Stop, "the provider could not read the request"),
    ("911", Next::Wait, "the provider has trouble of its own"),
    ("dnserr", Next::Wait, "the provider has trouble of its own (a DNS error)"),
    ("servererror", Next::Wait, "the provider has trouble of its own (a server error)"),
];

/// HTTP statuses that ask to wait rather than stop: too many requests,
/// and a request that timed out at the provider (RFC 9110, 6585). Any
/// other 4xx is the provider refusing this request.
const STATUS_WAIT: [u16; 2] = [408, 429];

/// What the HTTP status alone says, when the body holds no word this page
/// knows: a 4xx refuses the request (stop), but a 408 or 429, or any 5xx,
/// is the provider's own trouble (wait). `None`: nothing to read from it.
fn by_status(status: Option<u16>) -> Option<(Next, &'static str)> {
    match status? {
        code if STATUS_WAIT.contains(&code) || (500..600).contains(&code) => Some((Next::Wait, "the provider has trouble of its own")),
        400..=499 => Some((Next::Stop, "the provider refused the request (check the name and the token)")),
        _ => None,
    }
}

/// Read the first line of a provider's answer, and its HTTP status when
/// curl kept it (round-5 K-69). A word this page knows decides; else a
/// refusing or troubled status does; else the answer is shown as it came
/// (cleaned and cut short) and asks nothing.
pub fn read_answer(first_line: &str, status: Option<u16>, shown_most: usize) -> Said {
    let line = wick_core::plan::shown(first_line.trim(), shown_most);
    let word = line.split_whitespace().next().unwrap_or_default().to_ascii_lowercase();
    let known = KNOWN.iter().find(|(known, _, _)| *known == word).map(|(_, next, says)| (*next, *says));
    let status_says = by_status(status);
    let line = match (known, status_says, status) {
        (None, Some(_), Some(code)) => format!("HTTP {code}{}{line}", if line.is_empty() { "" } else { " " }),
        _ => line,
    };
    match known.or(status_says) {
        Some((Next::Fine, says)) => Said { words: format!("{line}: {says}."), next: Next::Fine },
        Some((Next::Stop, says)) => {
            Said { words: format!("{line}: {says}. wick sends no update until you change the provider's settings."), next: Next::Stop }
        }
        Some((Next::Wait, says)) => Said {
            words: format!("{line}: {says}. wick waits before it asks again (Wait after the provider's trouble)."),
            next: Next::Wait,
        },
        None if line.is_empty() => Said { words: "an empty answer".into(), next: Next::Fine },
        None => Said { words: format!("\"{line}\" (an answer this page does not know)"), next: Next::Fine },
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::programs::fixture;

    #[test]
    fn a_dyndns2_answer_that_says_stop_is_read_as_stop() {
        for text in ["badauth", "nohost", "abuse", "badagent", "!donator", "KO"] {
            assert_eq!(read_answer(text, None, 80).next, Next::Stop, "{text}");
        }
        assert!(read_answer("badauth", None, 80).words.contains("user name or the token is wrong"));
    }

    #[test]
    fn the_providers_own_trouble_asks_to_wait_and_success_asks_nothing() {
        assert_eq!(read_answer("911", None, 80).next, Next::Wait);
        assert_eq!(read_answer(fixture("ddns-answer-good.txt").lines().nth(1).unwrap_or_default(), None, 80).next, Next::Fine);
        assert!(read_answer("nochg 192.0.2.25", None, 80).words.starts_with("nochg 192.0.2.25: the address was already the same"));
        assert!(read_answer("hello\u{7}", None, 80).words.contains("\"hello\" (an answer this page does not know)"));
    }

    #[test]
    fn the_answers_written_from_the_providers_pages_are_read() {
        let text = fixture("ddns-answers-dyndns2.txt");
        let read: Vec<Next> = text.lines().filter(|l| !l.starts_with('#')).map(|l| read_answer(l, None, 80).next).collect();
        assert_eq!(read, [Next::Fine, Next::Fine, Next::Stop, Next::Stop, Next::Stop, Next::Stop, Next::Wait, Next::Wait]);
    }

    #[test]
    fn an_update_address_is_https_with_no_secret_in_it() {
        let ok = UpdateAddress::parse("https://dyn.example.net/nic/update?hostname={name}&system=dyndns").unwrap_or_else(|e| panic!("{e}"));
        let name = DomainName::parse("home.example.net").unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(ok.for_name(&name), "https://dyn.example.net/nic/update?hostname=home.example.net&system=dyndns");
        assert!(UpdateAddress::parse("http://dyn.example.net/update").is_err_and(|e| e.contains("https://")));
        assert!(UpdateAddress::parse("https://me:pw@dyn.example.net/update").is_err_and(|e| e.contains("No user name or password")));
        assert!(UpdateAddress::parse("https://dyn.example.net/update?host={name}&Token=x").is_err_and(|e| e.contains("\"token=\"")));
        for bad in [
            "https://dyn.example.net/a b",
            "https://dyn.example.net/a\"b",
            "https://dyn.example.net/[1-9]",
            "https://dyn.example.net/{other}",
            "https://dyn.example.net/a#b",
            "https://localhost/update",
            "https://dyn.example.net:0/update",
            "https://dyn.example.net/a\\b",
        ] {
            assert!(UpdateAddress::parse(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn a_user_name_cannot_break_the_curl_file() {
        assert!(UserName::parse("me@example.net").is_ok());
        for bad in ["", "a:b", "a\"b", "a b", "-x", "a\\b", &"x".repeat(129)] {
            assert!(UserName::parse(bad).is_err(), "{bad:?}");
        }
    }
}
