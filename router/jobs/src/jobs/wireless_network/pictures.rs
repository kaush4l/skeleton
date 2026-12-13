//! The Wireless network page's pictures, drawn by wickd after the page.
//!
//! In plain words: a page is a tree of words, tables and forms, with no
//! pictures in it. Where this job's page wants one, it leaves a named mark
//! (`picture-wifi-channel-map`, `picture-wifi-join-code`), and wickd draws
//! the picture there once the page is made, for the logged-in owner's
//! browser only (architecture A151; `server/src/monitor.rs` asks [`draw`]
//! for any mark whose name starts with [`PREFIX`]). Two pictures:
//!
//! - **The channel map** ([`super::channel_map`]): the networks around,
//!   over the frequencies of the band in use (W-1).
//! - **The join code**: a square code a phone's camera reads to join the
//!   Wi-Fi without typing the password (F-12), and one for the guest
//!   network when it is on. It holds the password, so it is never part of
//!   the page's tree: a plan, the journal, the API and an agent's (MCP)
//!   answer are all made from that tree, and none of them ever holds it.
//!   Only the owner's HTML page does, which only a logged-in owner gets.
//!
//! Both are made from the job's settings (the text of its file, as the
//! lifecycle holds it) and what the radio reports, asked through `ask`:
//! wickd answers from what the machine said lately (P-24, ARCH-17), so a
//! page and its pictures run `iw` once between them. This file reads no
//! file and never names the machine (K-55).
//!
//! Expert terms: Wi-Fi network config QR code, the `WIFI:` URI
//! (`WIFI:T:WPA;S:<ssid>;P:<password>;H:true;;`, with `\`, `;`, `,`, `"`
//! and `:` escaped by a backslash, as ZXing's "Barcode Contents" describes
//! it), ISO/IEC 18004 at error correction level M, drawn as SVG by the
//! `qrcode` crate (no script, no `style` attribute).

use qrcode::render::svg;
use qrcode::{EcLevel, QrCode};
use wick_core::{Answers, Look, WayAbout};

use super::{air_looks, channel_map, GuestSecurity, Security, Settings, Ssid};
use crate::concept::Ask;
use crate::programs::iw;
use crate::programs::wpa::Passphrase;

/// Every picture mark of this page starts with this.
pub const PREFIX: &str = "wifi-";

/// The channel map's mark (`picture-wifi-channel-map` on the page).
pub const CHANNEL_MAP: &str = "wifi-channel-map";

/// The join code's mark.
pub const JOIN_CODE: &str = "wifi-join-code";

/// The guest network's join code's mark.
pub const GUEST_JOIN_CODE: &str = "wifi-guest-join-code";

/// The join code's transition disable field for WPA3-Personal only: bit
/// 0x01 of the WPA3 specification's bitmap, written in hex (2 is SAE-PK, 4
/// WPA3-Enterprise, 8 Enhanced Open; none of them is offered by this job).
const TRANSITION_DISABLE_WPA3_PERSONAL: &str = "R:1;";

/// The smallest the join code is drawn, in pixels: big enough for a phone
/// held at arm's length.
const CODE_PIXELS: u32 = 256;

/// The picture for a mark, as an `<svg>` element, or `None` when there is
/// nothing to draw (no radio, no password, a network joined by a personal
/// login): the mark then stays empty. `settings` is the text of the job's
/// settings file; `way` the way doing the job, which every question is
/// asked as.
pub fn draw(name: &str, settings: &str, way: &WayAbout, ask: &mut Ask) -> Option<String> {
    match name {
        CHANNEL_MAP => channel_map_from(settings, way, ask),
        JOIN_CODE => code_svg(&join_text(&settings_of(settings)?)?),
        GUEST_JOIN_CODE => code_svg(&guest_join_text(&settings_of(settings)?)?),
        _ => None,
    }
}

/// The job's settings in its file (`{"way": ..., "settings": {...}}`).
fn settings_of(file: &str) -> Option<Settings> {
    let value: serde_json::Value = serde_json::from_str(file).ok()?;
    serde_json::from_value(value.get("settings")?.clone()).ok()
}

/// The channel map, from the settings and the radio's answers, asked as
/// the way doing the job (both ways declare these reads).
fn channel_map_from(file: &str, way: &WayAbout, ask: &mut Ask) -> Option<String> {
    let interface = settings_of(file)?.interface;
    if !crate::net::is_interface_name(&interface) {
        return None;
    }
    let mut answers = Answers::new();
    let looks: Vec<Look> = [iw::devices(), iw::radios()].into_iter().chain(air_looks(&interface)).collect();
    for look in looks {
        let answer = ask(way, &look);
        answers.insert_shared(look, answer);
    }
    channel_map::from_look(file, &answers).map(|(picture, _, _)| picture)
}

/// What the home network's join code says, or `None` when it has no
/// password to give (Enterprise, or a password wickd does not know).
pub fn join_text(s: &Settings) -> Option<String> {
    if s.security == Security::Enterprise || s.password.is_empty() || !s.on {
        return None;
    }
    Some(wifi_text(&s.name, Some((&s.password, s.security)), s.hidden))
}

/// What the guest network's join code says, when the guest network is on.
pub fn guest_join_text(s: &Settings) -> Option<String> {
    let g = &s.guest;
    if !g.on || !s.on || g.name.as_str().is_empty() {
        return None;
    }
    match g.security {
        _ if g.password.is_empty() && g.security != GuestSecurity::Open => None,
        security => Some(wifi_text(&g.name, security.as_security().map(|it| (&g.password, it)), false)),
    }
}

/// `WIFI:T:WPA;S:<name>;P:<password>;;`. `T:WPA` covers WPA2 and WPA3:
/// the network itself says which it offers. WPA3 only adds `R:1` (NET-29):
/// the WPA3 specification's Wi-Fi URI carries the transition disable
/// bitmap there, and its first bit (1) is WPA3-Personal, the one hostapd is told
/// (`transition_disable=0x01`), so a phone joins with SAE and never falls
/// back to WPA2 for this name. WPA2 + WPA3 says nothing: a phone told
/// `R:1` would refuse the WPA2 the network also offers. An open network
/// is `T:nopass` with no password.
fn wifi_text(name: &Ssid, password: Option<(&Passphrase, Security)>, hidden: bool) -> String {
    let mut text = match password {
        Some((password, security)) => {
            let only_wpa3 = if security == Security::Wpa3 { TRANSITION_DISABLE_WPA3_PERSONAL } else { "" };
            format!("WIFI:T:WPA;{only_wpa3}S:{};P:{};", escaped(name.as_str()), escaped(password.expose()))
        }
        None => format!("WIFI:T:nopass;S:{};", escaped(name.as_str())),
    };
    if hidden {
        text.push_str("H:true;");
    }
    text.push(';');
    text
}

/// A value inside the `WIFI:` text: `\`, `;`, `,`, `"` and `:` get a
/// backslash in front, so a name or password holding one cannot end the
/// field early.
fn escaped(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    for c in value.chars() {
        if matches!(c, '\\' | ';' | ',' | '"' | ':') {
            out.push('\\');
        }
        out.push(c);
    }
    out
}

/// The code as an SVG element (no XML declaration, so it sits inside a
/// page): dark squares on white with the quiet zone the standard asks for.
fn code_svg(text: &str) -> Option<String> {
    let code = QrCode::with_error_correction_level(text.as_bytes(), EcLevel::M).ok()?;
    let drawn = code
        .render::<svg::Color>()
        .min_dimensions(CODE_PIXELS, CODE_PIXELS)
        .dark_color(svg::Color("#000000"))
        .light_color(svg::Color("#ffffff"))
        .build();
    let start = drawn.find("<svg")?;
    Some(drawn[start..].to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::jobs::wireless_network::Guest;
    use crate::simulated::Simulated;

    fn home() -> Settings {
        Settings {
            interface: "wlp3s0".into(),
            name: Ssid::parse("Wick").unwrap_or_default(),
            password: Passphrase::parse("correct horse;battery").unwrap_or_default(),
            ..Settings::default()
        }
    }

    #[test]
    fn the_join_code_says_the_name_and_password_with_the_marks_escaped() {
        assert_eq!(join_text(&home()).as_deref(), Some("WIFI:T:WPA;S:Wick;P:correct horse\\;battery;;"));
        let hidden = Settings { hidden: true, ..home() };
        assert_eq!(join_text(&hidden).as_deref(), Some("WIFI:T:WPA;S:Wick;P:correct horse\\;battery;H:true;;"));
        assert_eq!(escaped("a\\b,c\"d:e"), "a\\\\b\\,c\\\"d\\:e");
        assert_eq!(join_text(&Settings { security: Security::Enterprise, ..home() }), None, "a personal login has no code");
        assert_eq!(join_text(&Settings { password: Passphrase::default(), ..home() }), None);
        let svg = code_svg(&join_text(&home()).unwrap_or_default()).unwrap_or_default();
        assert!(svg.starts_with("<svg") && !svg.contains("style=") && !svg.contains("<script"));
    }

    /// The WPA3 specification's Wi-Fi URI (section 7) gives `R:` the
    /// transition disable bitmap in hex: 1 WPA3-Personal only, 2 SAE-PK, 4
    /// WPA3-Enterprise, 8 Enhanced Open. Only WPA3 only says `R:1`, the
    /// same bit hostapd is told (`transition_disable=0x01`); WPA2 + WPA3
    /// must not, or a phone would refuse the WPA2 the network also offers.
    #[test]
    fn only_a_wpa3_only_join_code_says_transition_disable() {
        let code = |security| join_text(&Settings { security, ..home() });
        assert_eq!(code(Security::Wpa2).as_deref(), Some("WIFI:T:WPA;S:Wick;P:correct horse\\;battery;;"));
        assert_eq!(code(Security::Wpa2Wpa3).as_deref(), Some("WIFI:T:WPA;S:Wick;P:correct horse\\;battery;;"));
        assert_eq!(code(Security::Wpa3).as_deref(), Some("WIFI:T:WPA;R:1;S:Wick;P:correct horse\\;battery;;"));
        assert_eq!(code(Security::Enterprise), None);
        let mut s = home();
        s.guest.on = true;
        s.guest.name = Ssid::parse("Guests").unwrap_or_default();
        s.guest.password = Passphrase::parse("guests only").unwrap_or_default();
        let guest = |security| guest_join_text(&Settings { guest: Guest { security, ..s.guest.clone() }, ..s.clone() });
        assert_eq!(guest(GuestSecurity::Wpa3).as_deref(), Some("WIFI:T:WPA;R:1;S:Guests;P:guests only;;"));
        assert_eq!(guest(GuestSecurity::Wpa2Wpa3).as_deref(), Some("WIFI:T:WPA;S:Guests;P:guests only;;"));
        assert_eq!(guest(GuestSecurity::Wpa2).as_deref(), Some("WIFI:T:WPA;S:Guests;P:guests only;;"));
        assert_eq!(guest(GuestSecurity::Open).as_deref(), Some("WIFI:T:nopass;S:Guests;;"), "open, not Enhanced Open: no R:8");
    }

    #[test]
    fn the_guest_code_is_drawn_only_while_the_guest_network_is_on() {
        let mut s = home();
        assert_eq!(guest_join_text(&s), None);
        s.guest.on = true;
        s.guest.name = Ssid::parse("Wick guests").unwrap_or_default();
        s.guest.security = GuestSecurity::Open;
        assert_eq!(guest_join_text(&s).as_deref(), Some("WIFI:T:nopass;S:Wick guests;;"));
    }

    #[test]
    fn the_pictures_come_from_the_settings_and_the_answers_they_are_handed() {
        let board = Simulated::new();
        let mut asked = Vec::new();
        let mut ask = |way: &WayAbout, look: &Look| {
            asked.push(look.shown());
            std::sync::Arc::new(crate::machine::Machine::look(&board, way, look))
        };
        let file = serde_json::json!({ "way": "hostapd", "settings": home() }).to_string();
        let way = super::super::hostapd::WAY;
        assert_eq!(draw(CHANNEL_MAP, "not a settings file", &way, &mut ask), None, "no settings: nothing drawn");
        let map = draw(CHANNEL_MAP, &file, &way, &mut ask).unwrap_or_default();
        assert!(map.contains("Channel map, 5 GHz") && map.contains("Hotel-Staff"), "{map}");
        assert!(draw(JOIN_CODE, &file, &way, &mut ask).is_some_and(|svg| svg.starts_with("<svg")));
        assert_eq!(draw(GUEST_JOIN_CODE, &file, &way, &mut ask), None, "the guest network is off");
        assert_eq!(draw("wifi-other", &file, &way, &mut ask), None);
        assert_eq!(asked.len(), 5, "the map asks its five questions through the asker, the codes none: {asked:?}");
    }
}
