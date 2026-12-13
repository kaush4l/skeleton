//! A new tunnel end the router makes: its config, shown once, and drawn as
//! a QR code.
//!
//! In plain words: a phone joins the tunnel with a small config: its own
//! secret key, the router's public key, a shared extra secret, where to
//! find the router, and which addresses go through the tunnel. When the
//! owner writes a new end with the key word `new` (`phone new
//! 10.8.0.2/32`), the router makes the phone's keys itself, from the
//! kernel's random bytes, and writes this config once, owner-only, into
//! [`FILE`] (in `/run`, kept in memory only: a restart forgets it). The
//! Tunnel page then offers to show it, once, after the owner gives the
//! password again (wickd's own card, `WickdCard::NewTunnelEnd`), as text
//! and as a QR code the phone's WireGuard app scans; right after, wickd
//! removes the file. The router keeps only the phone's public key and the
//! pre-shared key, in its own owner-only profile.
//!
//! Expert terms: a wg-quick format config (`[Interface]` with `PrivateKey`
//! and `Address`; `[Peer]` with `PublicKey`, `PresharedKey`, `Endpoint`,
//! `AllowedIPs`, `PersistentKeepalive`), as the WireGuard apps import it
//! from a QR code (ISO/IEC 18004, error correction level M), drawn as SVG
//! by the `qrcode` crate with no script on the page. docs/standard.md J-01:
//! "peer configs or QR codes that contain a peer private key are shown
//! once, behind re-authentication, and not stored".

use qrcode::render::svg;
use qrcode::{EcLevel, QrCode};
use wick_core::{Allow, Change};

use super::keys::{PresharedKey, PrivateKey, PublicKey};
use crate::address_plan::Prefix;
use crate::net::Cidr;

/// Where the one-time config waits: in memory (`/run` is a tmpfs), owner-only
/// because it holds secrets.
pub const FILE: &str = "/run/wick-tunnel/new-end.conf";

/// Writing (or removing) the one-time config. Low: it changes nothing any
/// program reads; it only waits for the owner to look at it once.
pub const WRITE: Change = Change::low(
    Allow::File { path: FILE },
    "writes (or removes) the new end's one-time config, which waits in memory for the owner to see it once; nothing reads it",
);

/// How often the new end says hello to keep a home router's NAT open, in
/// seconds: the interval wg(8) calls sensible for most firewalls.
pub const KEEPALIVE_SECONDS: u16 = 25;

/// The first line of the file, which names the end, so the page can say
/// whose config waits without reading the secrets.
const NAME_LINE: &str = "# new end: ";

/// The keys the router makes for a new end: its private key and the
/// pre-shared key of the pair.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EndKeys {
    pub private: PrivateKey,
    pub shared: PresharedKey,
}

impl EndKeys {
    /// From 64 random bytes: the first 32 for the private key, the next 32
    /// for the pre-shared key.
    pub fn from_random(bytes: [u8; 64]) -> EndKeys {
        let mut private = [0u8; 32];
        let mut shared = [0u8; 32];
        private.copy_from_slice(&bytes[..32]);
        shared.copy_from_slice(&bytes[32..]);
        EndKeys { private: PrivateKey::from_random(private), shared: PresharedKey::from_random(shared) }
    }

    pub fn public(&self) -> PublicKey {
        self.private.public()
    }
}

/// What goes in a new end's config besides its keys.
pub struct EndConfig<'a> {
    pub name: &'a str,
    /// The end's own address in the tunnel (`10.8.0.2/32`).
    pub address: Prefix,
    /// The router's public key.
    pub router: &'a PublicKey,
    /// Where the end finds the router (`myhome.example.org:51820`).
    pub endpoint: &'a str,
    /// What the end sends through the tunnel: the tunnel's network and the
    /// home networks.
    pub reaches: &'a [Cidr],
}

/// The whole config, in wg-quick format. It holds the end's private key and
/// the pre-shared key: write it only with both hidden.
pub fn config_text(config: &EndConfig, keys: &EndKeys) -> String {
    let reaches: Vec<String> = config.reaches.iter().map(Cidr::to_string).collect();
    [
        format!("{NAME_LINE}{}", config.name),
        "# Written by wick-router (tunnel). Shown once on the Tunnel page, then removed; import it into the WireGuard app on that device."
            .to_string(),
        "[Interface]".to_string(),
        format!("PrivateKey = {}", keys.private.expose()),
        format!("Address = {}", config.address),
        String::new(),
        "[Peer]".to_string(),
        format!("PublicKey = {}", config.router),
        format!("PresharedKey = {}", keys.shared.expose()),
        format!("Endpoint = {}", config.endpoint),
        format!("AllowedIPs = {}", reaches.join(", ")),
        format!("PersistentKeepalive = {KEEPALIVE_SECONDS}"),
    ]
    .join("\n")
        + "\n"
}

/// Whose config waits, from the file's first line (the secrets below it
/// are never read into anything but the one-time page).
pub fn waiting_name(text: &str) -> Option<String> {
    let name = text.lines().next()?.strip_prefix(NAME_LINE)?;
    let plain = !name.is_empty() && name.len() <= 32 && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '-');
    plain.then(|| name.to_string())
}

/// The config as a QR code, drawn as an SVG element (no XML declaration, so
/// it can sit inside a page), dark modules on white with the quiet zone
/// the standard asks for. `None` if the text is too long for any QR code.
pub fn qr_svg(text: &str) -> Option<String> {
    let code = QrCode::with_error_correction_level(text.as_bytes(), EcLevel::M).ok()?;
    let drawn =
        code.render::<svg::Color>().min_dimensions(256, 256).dark_color(svg::Color("#000000")).light_color(svg::Color("#ffffff")).build();
    let start = drawn.find("<svg")?;
    Some(drawn[start..].to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn keys() -> EndKeys {
        let mut bytes = [0u8; 64];
        for (i, b) in bytes.iter_mut().enumerate() {
            *b = u8::try_from(i).unwrap_or(0);
        }
        EndKeys::from_random(bytes)
    }

    fn config() -> String {
        let router = PrivateKey::from_random([9u8; 32]).public();
        let reaches = [Cidr::parse("10.8.0.0/24"), Cidr::parse("10.77.0.0/24")].into_iter().flatten().collect::<Vec<_>>();
        let address = Prefix::parse("10.8.0.2/32").unwrap_or_else(|e| panic!("{e}"));
        config_text(&EndConfig { name: "phone", address, router: &router, endpoint: "vpn.example.org:51820", reaches: &reaches }, &keys())
    }

    #[test]
    fn the_config_is_wg_quick_format_with_both_secrets_and_names_its_end_first() {
        let text = config();
        assert!(text.starts_with("# new end: phone\n"));
        assert!(text.contains("\n[Interface]\nPrivateKey = ") && text.contains("\nAddress = 10.8.0.2/32\n\n[Peer]\nPublicKey = "));
        assert!(text.contains(&format!("PresharedKey = {}", keys().shared.expose())));
        assert!(text.ends_with("Endpoint = vpn.example.org:51820\nAllowedIPs = 10.8.0.0/24, 10.77.0.0/24\nPersistentKeepalive = 25\n"));
        assert_eq!(waiting_name(&text).as_deref(), Some("phone"));
        assert_eq!(waiting_name("# new end: a\"b\n"), None, "a name that is not plain is not read");
    }

    #[test]
    fn the_qr_code_is_an_svg_element_that_can_sit_inside_a_page() {
        let svg = qr_svg(&config()).unwrap_or_default();
        assert!(svg.starts_with("<svg") && svg.trim_end().ends_with("</svg>"), "{}", &svg[..svg.len().min(80)]);
        assert!(!svg.contains("<script") && !svg.contains("<?xml"));
        assert_eq!(qr_svg(&"x".repeat(4000)), None, "too long for any QR code");
    }

    #[test]
    fn the_two_keys_come_from_different_halves_and_print_nothing() {
        let made = keys();
        assert_ne!(made.private.expose(), made.shared.expose());
        assert_eq!(format!("{made:?}"), "EndKeys { private: PrivateKey((hidden)), shared: PresharedKey((hidden)) }");
    }
}
