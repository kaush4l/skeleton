//! The channel and width against the band's plan and the radio's own rules
//! (`iw phy`): what every country allows, what this radio lists, and what
//! it can do at each width.

use super::*;

/// What the radio itself allows (`iw phy`, for the country it follows): a
/// channel it lists as disabled or "no IR" cannot carry a network it
/// starts; a radar channel needs a radio that can listen for radar as an
/// access point at this width. Without the list, only what every country
/// allows.
pub(super) fn check_radio(s: &Settings, radio: Option<&RadioRules>, country: Option<&Regulatory>) -> Vec<Problem> {
    let problem = |says: String| vec![Problem::about("channel", says)];
    let radar = is_radar(radio, s.band, s.channel, s.width);
    let Some(radio) = radio else {
        if radar {
            return problem(format!(
                "The radio's channel rules (iw phy) could not be read, so nothing says this radio can listen for radar as an access point. Pick a channel outside {} to {}.",
                RADAR_CHANNELS.start(),
                RADAR_CHANNELS.end()
            ));
        }
        if s.band == Band::TwoPointFour && !CHANNELS_2_4_EVERYWHERE.contains(&s.channel) {
            return problem(format!(
                "The radio's channel rules (iw phy) could not be read, and channel {} is not allowed in every country. Pick {} to {}.",
                s.channel,
                CHANNELS_2_4_EVERYWHERE.start(),
                CHANNELS_2_4_EVERYWHERE.end()
            ));
        }
        return Vec::new();
    };
    let rules = whose_rules(country);
    let five = s.band == Band::Five;
    let parts = channel_plan::Block { band: s.band, channel: s.channel, width: s.width }.parts().unwrap_or_else(|| vec![s.channel]);
    for part in parts {
        let Some(rule) = radio.channel(part, five) else {
            return problem(format!("The radio ({}) does not list channel {part} at all.", radio.phy));
        };
        if rule.disabled {
            let block =
                if part == s.channel { String::new() } else { format!(", part of the {} MHz block of channel {}", s.width, s.channel) };
            return problem(format!("Channel {part}{block} is not allowed under {rules} (the radio's list, iw phy)."));
        }
    }
    if radar && !radio.radar_widths_mhz.contains(&s.width) {
        return problem(format!(
            "Channel {} is shared with radar under {rules}, and this radio ({}) cannot listen for radar as an access point at {} MHz. Pick a channel without radar.",
            s.channel, radio.phy, s.width
        ));
    }
    if radio.channel(s.channel, five).is_some_and(|rule| rule.no_ir) && !radar {
        return problem(format!(
            "The radio ({}) may not start a network on channel {} under {rules} (no initiating radiation there).",
            radio.phy, s.channel
        ));
    }
    Vec::new()
}

/// What else the radio's rules (`iw phy`) decide: the width its abilities
/// allow, the most power on this channel, a second network, a survey.
pub(super) fn check_radio_more(s: &Settings, radio: Option<&RadioRules>) -> Vec<Problem> {
    let mut problems = Vec::new();
    let Some(radio) = radio else {
        if s.guest.on {
            problems.push(Problem::about(
                "guest_on",
                "The radio's rules (iw phy) could not be read, so nothing says it can send a second network name.",
            ));
        }
        if s.survey {
            problems.push(Problem::about("survey", "The radio's rules (iw phy) could not be read, so nothing says it can listen to other networks while it is the access point."));
        }
        return problems;
    };
    let five = s.band == Band::Five;
    if let Some(abilities) = radio.abilities(five) {
        // The one width rule (K-5): `iw::BandAbilities::widths_mhz`.
        let widths = abilities.widths_mhz();
        if s.width >= 40 && !widths.contains(&40) {
            problems
                .push(Problem::about("width", format!("This radio ({}) cannot use 40 MHz on this band (iw phy); use 20 MHz.", radio.phy)));
        } else if s.width >= 80 && !widths.contains(&80) {
            problems.push(Problem::about(
                "width",
                format!("This radio ({}) has no 802.11ac (VHT) on 5 GHz, so it cannot use {} MHz (iw phy).", radio.phy, s.width),
            ));
        } else if s.width == 160 && !widths.contains(&160) {
            problems.push(Problem::about(
                "width",
                format!(
                    "This radio ({}) does not list 160 MHz on this band (iw phy, VHT supported channel width set); use 80 MHz or less.",
                    radio.phy
                ),
            ));
        }
    }
    let limit = radio.channel(s.channel, five).and_then(|c| c.most_power_mbm);
    if let (Some(dbm), Some(limit)) = (s.most_power_dbm, limit) {
        if i64::from(dbm) * 100 > i64::from(limit) {
            let most = f64::from(limit) / 100.0;
            problems.push(Problem::about(
                "transmit_power",
                format!("On channel {} this radio may send at most {most} dBm (iw phy); choose that or less.", s.channel),
            ));
        }
    }
    if s.guest.on && radio.most_access_points.unwrap_or(0) < 2 {
        problems.push(Problem::about(
            "guest_on",
            format!("This radio ({}) does not list two access points at once among its interface combinations (iw phy), so it cannot send a second network name.", radio.phy),
        ));
    }
    if !radio.modes.iter().any(|mode| mode == "AP") {
        problems.push(Problem::about(
            "on",
            format!("This radio ({}) cannot be an access point: iw phy lists no \"AP\" among the kinds of interface it can be.", radio.phy),
        ));
    }
    let wpa3_asked = matches!(s.security, Security::Wpa2Wpa3 | Security::Wpa3)
        || (s.guest.on && matches!(s.guest.security, GuestSecurity::Wpa2Wpa3 | GuestSecurity::Wpa3));
    if wpa3_asked && radio.sae() == crate::programs::iw::Sae::No {
        let key = if matches!(s.security, Security::Wpa2Wpa3 | Security::Wpa3) { "security" } else { "guest_security" };
        problems.push(Problem::about(
            key,
            format!("This radio ({}) cannot run WPA3's handshake (SAE) as an access point: iw phy lists neither \"SAE with AUTHENTICATE command\" (hostapd runs it) nor SAE_OFFLOAD_AP (the firmware runs it). Choose WPA2 only.", radio.phy),
        ));
    }
    if s.survey && !radio.scans_as_access_point {
        problems.push(Problem::about(
            "survey",
            format!("This radio ({}) cannot listen to other networks while it is the access point (iw phy does not say \"AP scan\"). A survey would need the Wi-Fi off; it is not offered.", radio.phy),
        ));
    }
    problems
}

/// Is this a channel number of the band (whatever the country allows)?
pub(super) fn in_band(band: Band, channel: u32) -> bool {
    match band {
        Band::TwoPointFour => CHANNELS_2_4.contains(&channel),
        Band::Five => CHANNELS_5.contains(&channel),
    }
}

pub(super) fn check_channel(band: Band, channel: u32, width: u32) -> Vec<Problem> {
    let problem = |says: String| vec![Problem::about("channel", says)];
    if !WIDTHS_MHZ.contains(&width) {
        return vec![Problem::about("width", "The channel width must be 20, 40, 80 or 160 MHz.")];
    }
    match band {
        Band::TwoPointFour => {
            if !CHANNELS_2_4.contains(&channel) {
                return problem(format!("Channel {channel} is not a 2.4 GHz channel here; use 1 to 11."));
            }
            if width >= 80 {
                return vec![Problem::about("width", format!("{width} MHz only exists on 5 GHz; use 20 or 40 MHz on 2.4 GHz."))];
            }
        }
        Band::Five => {
            if !CHANNELS_5.contains(&channel) {
                return problem(format!("Channel {channel} is not a 5 GHz channel here."));
            }
            if channel == LONE_CHANNEL && width > 20 {
                return problem(format!("Channel {LONE_CHANNEL} has no neighbour to pair with; it can only be 20 MHz wide."));
            }
            if width == 160 && (channel_plan::Block { band, channel, width }).parts().is_none() {
                return problem(format!(
                    "Channel {channel} is in no 160 MHz block: the two blocks are 36 to 64 (centre 50) and 100 to 128 (centre 114)."
                ));
            }
        }
    }
    Vec::new()
}
