//! `curl`: the internet check, the one look that leaves the machine.
//!
//! In plain words: to know whether the internet really works through an
//! uplink, the router asks a web address whose answer is known in advance:
//! "nothing, on purpose" (HTTP status 204, "No Content"). If that comes back,
//! the road is open. If a page comes back instead, or the router is sent
//! somewhere else, a sign-in page (a captive portal, as in hotels) is in the
//! way. If nothing comes back, the road is closed.
//!
//! Expert terms: the legacy captive-portal probe (Android's
//! `http://connectivitycheck.gstatic.com/generate_204`); RFC 8952 describes
//! the portal architecture, RFC 8910 how a network names its portal in DHCP
//! (option 114) and RFC 8908 the portal's own API. The probe is plain HTTP
//! and follows no redirect, so a portal's redirect is seen, not obeyed. It is
//! bound to one interface (`--interface`), so it tests that uplink and no
//! other.
//!
//! Every other look stays on the machine; this one sends one request to the
//! check address, which learns the router's public address. So it is asked
//! only when the owner turns the check on, the address is the owner's
//! choice ([`ProbeUrl`]), and the page says where it goes (docs/standard.md
//! K-03). Its shape is fixed: the only free parts are the time limit (a
//! parameter), the interface and the checked address.

use std::fmt;
use std::net::Ipv4Addr;

use serde::{Deserialize, Serialize};
use wick_core::{Allow, Answer, Look};

/// The check address unless the owner chooses another: Android's, which
/// answers 204 with an empty body (checked live on 2026-11-30,
/// docs/research/networking-sources.md section 4).
pub const DEFAULT_URL: &str = "http://connectivitycheck.gstatic.com/generate_204";

/// The longest check address this page accepts.
pub const URL_MOST: usize = 200;

/// What curl prints: the status code, a space, and where a redirect pointed.
pub const WRITE_OUT: &str = "%{http_code} %{redirect_url}";

pub const READ_PROBE: Allow = Allow::Program {
    program: "curl",
    args: &[
        "--silent",
        "--show-error",
        "--output",
        "/dev/null",
        "--write-out",
        WRITE_OUT,
        "--max-redirs",
        "0",
        "--proto",
        "=http,https",
        "--max-time",
        "*",
        "--interface",
        "*",
        "?",
    ],
};

/// The check through one interface, waiting at most `seconds`.
pub fn probe(interface: &str, url: &ProbeUrl, seconds: i64) -> Look {
    let seconds = seconds.to_string();
    let args = [
        "--silent",
        "--show-error",
        "--output",
        "/dev/null",
        "--write-out",
        WRITE_OUT,
        "--max-redirs",
        "0",
        "--proto",
        "=http,https",
        "--max-time",
        &seconds,
        "--interface",
        interface,
        url.as_str(),
    ];
    Look::command("curl", &args)
}

/// A check address: `http://` or `https://`, a host name or IPv4 address,
/// an optional port, and a plain path. Nothing else (no user name, no query,
/// no spaces), so it can only ever be one argument that names one page.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct ProbeUrl(String);

impl Default for ProbeUrl {
    fn default() -> ProbeUrl {
        ProbeUrl(DEFAULT_URL.to_string())
    }
}

impl ProbeUrl {
    pub fn parse(text: &str) -> Result<ProbeUrl, String> {
        let bad = || format!("\"{}\" is not a check address like {DEFAULT_URL}.", shorten(text));
        if text.len() > URL_MOST {
            return Err(format!("A check address can be at most {URL_MOST} characters."));
        }
        let rest = text.strip_prefix("http://").or_else(|| text.strip_prefix("https://")).ok_or_else(bad)?;
        let (place, path) = match rest.find('/') {
            Some(at) => rest.split_at(at),
            None => (rest, ""),
        };
        let (host, port) = match place.split_once(':') {
            Some((host, port)) => (host, Some(port)),
            None => (place, None),
        };
        let port_ok = port.is_none_or(|p| {
            !p.is_empty() && p.len() <= 5 && p.chars().all(|c| c.is_ascii_digit()) && p.parse::<u16>().is_ok_and(|n| n > 0)
        });
        let path_ok = path.chars().all(|c| c.is_ascii_alphanumeric() || "-._~/%".contains(c));
        if !is_host(host) || !port_ok || !path_ok {
            return Err(bad());
        }
        Ok(ProbeUrl(text.to_ascii_lowercase()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// The host the check goes to, for the page ("asks connectivitycheck...").
    pub fn host(&self) -> &str {
        let rest = self.0.split_once("://").map_or(self.0.as_str(), |(_, rest)| rest);
        rest.split(['/', ':']).next().unwrap_or(rest)
    }
}

/// A DNS name (letters, digits, `-`, dots between labels of 1 to 63) or a
/// dotted IPv4 address.
fn is_host(host: &str) -> bool {
    if host.parse::<Ipv4Addr>().is_ok() {
        return true;
    }
    let label = |l: &str| {
        (1..=63).contains(&l.len()) && !l.starts_with('-') && !l.ends_with('-') && l.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')
    };
    !host.is_empty()
        && host.len() <= 253
        && host.split('.').all(label)
        && host.contains('.')
        && !host.chars().all(|c| c.is_ascii_digit() || c == '.')
}

impl fmt::Display for ProbeUrl {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl TryFrom<String> for ProbeUrl {
    type Error = String;
    fn try_from(text: String) -> Result<ProbeUrl, String> {
        ProbeUrl::parse(&text)
    }
}

impl From<ProbeUrl> for String {
    fn from(url: ProbeUrl) -> String {
        url.0
    }
}

/// What the check found.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Internet {
    /// Not asked: the check is off, or it could not run (and why).
    NotChecked(String),
    /// The check address answered 204: the road is open.
    Works,
    /// Something else answered: a sign-in page is in the way. `page` is
    /// where it pointed, if it said (network-sourced: shown as plain text,
    /// cut short, never as a link).
    SignIn { status: u16, page: Option<String> },
    /// Nothing answered in time, and curl's reason.
    NoAnswer(String),
}

impl Default for Internet {
    fn default() -> Internet {
        Internet::NotChecked("the check is off.".to_string())
    }
}

impl Internet {
    /// One plain sentence for the page.
    pub fn says(&self) -> String {
        match self {
            Internet::NotChecked(why) => format!("Not checked: {why}"),
            Internet::Works => "Works: the check address answered as expected (204, no content).".to_string(),
            Internet::SignIn { status, page: Some(page) } => {
                format!("A sign-in page is in the way (the network answered {status} and points to {page}). Open that page from a device on the home network and accept it; every device behind this router then shares the sign-in.")
            }
            Internet::SignIn { status, page: None } => format!(
                "A sign-in page is probably in the way: the check address answered {status} instead of 204. Open any plain http:// web page from a device on the home network to reach it."
            ),
            Internet::NoAnswer(why) => format!("No answer: the internet cannot be reached through this uplink ({why})."),
        }
    }
}

/// What the check's answer means.
pub fn verdict(answer: Option<&Answer>) -> Internet {
    match answer {
        None => Internet::NotChecked("the check is off.".to_string()),
        Some(Answer::NoSuchFile) => Internet::NotChecked("curl gave no answer.".to_string()),
        Some(Answer::Failed(why)) if why.starts_with("Could not start curl") => {
            Internet::NotChecked("curl is not installed here (apt install curl).".to_string())
        }
        Some(Answer::Failed(why)) if why.starts_with("Refused") => Internet::NotChecked(why.clone()),
        Some(Answer::Failed(why)) => Internet::NoAnswer(shorten(why)),
        Some(Answer::Text(text)) => read(text),
    }
}

/// `204 ` or `302 http://portal.example/login` (lines starting with `#`
/// skipped).
fn read(text: &str) -> Internet {
    let line = text.lines().find(|l| !l.starts_with('#')).unwrap_or_default();
    let (code, place) = line.split_once(' ').unwrap_or((line, ""));
    match code.trim().parse::<u16>() {
        Ok(204) => Internet::Works,
        Ok(0) | Err(_) => Internet::NoAnswer("curl printed no status".to_string()),
        Ok(status) => {
            let page = Some(shorten(place.trim())).filter(|p| !p.is_empty());
            Internet::SignIn { status, page }
        }
    }
}

/// Network-sourced or long text, made safe to show: no control characters,
/// at most [`URL_MOST`] characters.
fn shorten(text: &str) -> String {
    text.chars().filter(|c| !c.is_control()).take(URL_MOST).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::programs::fixture;

    fn url(text: &str) -> ProbeUrl {
        ProbeUrl::parse(text).unwrap_or_else(|e| panic!("{e}"))
    }

    #[test]
    fn a_204_means_the_internet_works() {
        assert_eq!(verdict(Some(&Answer::Text(fixture("curl-generate-204.txt")))), Internet::Works);
    }

    #[test]
    fn a_redirect_is_a_sign_in_page_and_its_address_is_shown_as_text() {
        let found = verdict(Some(&Answer::Text("302 http://portal.example/login?mac=02:00\u{7}".into())));
        assert_eq!(found, Internet::SignIn { status: 302, page: Some("http://portal.example/login?mac=02:00".into()) });
        let found = verdict(Some(&Answer::Text("200 ".into())));
        assert_eq!(found, Internet::SignIn { status: 200, page: None });
        assert!(found.says().contains("instead of 204"));
    }

    #[test]
    fn no_answer_and_no_curl_are_told_apart() {
        let timeout = Answer::Failed("`curl ...` failed (exit 28): curl: (28) Connection timed out".into());
        assert!(matches!(verdict(Some(&timeout)), Internet::NoAnswer(why) if why.contains("timed out")));
        let missing = Answer::Failed("Could not start curl: No such file or directory.".into());
        assert!(matches!(verdict(Some(&missing)), Internet::NotChecked(why) if why.contains("apt install curl")));
        assert!(matches!(verdict(None), Internet::NotChecked(why) if why.contains("off")));
    }

    #[test]
    fn check_addresses_are_plain_web_addresses_only() {
        assert_eq!(url("http://connectivitycheck.gstatic.com/generate_204").host(), "connectivitycheck.gstatic.com");
        assert_eq!(url("https://check.example.org:8443/ok").host(), "check.example.org");
        assert_eq!(url("http://192.0.2.10/generate_204").host(), "192.0.2.10");
        for bad in [
            "ftp://example.org/x",
            "http://user:pw@example.org/",
            "http://example.org/a b",
            "http://example.org/?q=1",
            "http://-x.example.org/",
            "http://example.org:0/",
            "http://example.org:99999/",
            "http://localhost/",
            "file:///etc/passwd",
            "--output=/etc/passwd",
            "http://999.1.1.1/",
        ] {
            assert!(ProbeUrl::parse(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn the_check_is_bound_to_one_interface_and_follows_no_redirect() {
        let look = probe("wlx020000000a90", &ProbeUrl::default(), 5);
        let shown = look.shown();
        assert!(shown.contains("--max-redirs 0") && shown.contains("--interface wlx020000000a90") && shown.ends_with("generate_204"));
        let way = wick_core::WayAbout {
            job: "t",
            id: "t",
            title: "t",
            trade_off: "",
            reads: &[READ_PROBE],
            changes: &[],
            needs: &[],
            source: "",
        };
        assert!(wick_core::reach::check_look(&way, &look).is_ok(), "the look fits its allowance");
    }
}
