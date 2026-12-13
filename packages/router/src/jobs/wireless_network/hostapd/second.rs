//! The same home network on the machine's other radio (a dual-radio
//! router sends it on 2.4 GHz and 5 GHz at once): working it out, checking
//! it, and the steps that start or stop it.

use super::*;

pub(super) const ALSO: &str = "also_other_radio";

/// The network of the other radio, worked out: its settings (the home
/// network's name, password and security, the band that radio lists
/// opposite to this one, a channel and width of its own), and what its
/// hostapd file needs to know of it.
pub(super) struct SecondNetwork {
    settings: Settings,
    radio: RadioFacts,
}

/// The other radio's network, when the owner asked for it
/// ([`Own::also`]) and the machine has another radio that is an access
/// point ([`Seen::others`]). No guest network and no power cap go there:
/// the guest network is one block on the first radio, and a cap is the
/// radio's own.
pub(super) fn second_network(new: &Settings, own: &Own, seen: &Seen, facts: &Facts) -> Option<SecondNetwork> {
    let wanted = own.also.as_ref()?;
    let other = seen.others.first()?;
    let lists = |five: bool| other.rules.abilities(five).is_some();
    let band = match (new.band, lists(true), lists(false)) {
        (Band::Five, _, true) => Band::TwoPointFour,
        (_, true, _) => Band::Five,
        (_, false, true) => Band::TwoPointFour,
        (_, false, false) => return None,
    };
    let (channel, width) = wanted.place(band, &other.rules);
    let settings = Settings {
        interface: other.interface.clone(),
        band,
        channel,
        channel_auto: false,
        width,
        guest: Guest { on: false, ..new.guest.clone() },
        most_power_dbm: None,
        survey: false,
        channel_check: false,
        ..new.clone()
    };
    let radio = RadioFacts {
        abilities: other.rules.abilities(band == Band::Five).cloned(),
        address: other.address,
        address_mask: None,
        bridge_addresses: facts.bridge_addresses.clone(),
        radar: is_radar(Some(&other.rules), band, channel, width),
        build: facts.build.clone(),
    };
    Some(SecondNetwork { settings, radio })
}

/// What the other radio's network needs that this radio's checks do not
/// see: another radio to be on, and that radio's own rules and abilities
/// for the band, channel and width it gets; each problem names the radio.
pub(super) fn check_second(new: &Settings, own: &Own, seen: &Seen, facts: &Facts) -> Vec<Problem> {
    if own.also.is_none() || !new.on {
        return Vec::new();
    }
    let problem = |says: String| Problem::about(ALSO, says);
    let Some(second) = second_network(new, own, seen, facts) else {
        return vec![problem("This machine has no other radio that is an access point now (iw dev), so the network cannot go on it. Make that radio's access point first, or switch this off.".into())];
    };
    let s = &second.settings;
    let rules = seen.others.first().map(|o| &o.rules);
    let mut found = check_channel(s.band, s.channel, s.width);
    if let Some(rules) = rules {
        found.extend(check_radio(s, Some(rules), seen.regulatory.as_ref()));
        found.extend(check_radio_more(s, Some(rules)));
    }
    found.extend(check_abilities(s, rules));
    found.into_iter().map(|p| problem(format!("The other radio ({}, {} GHz): {}", s.interface, band_label(s.band), p.says))).collect()
}

/// The steps for the other radio's hostapd: its file written and its
/// access point restarted when the file differs, or its access point
/// stopped when the Wi-Fi is switched off.
pub(super) fn second_steps(new: &Settings, own: &Own, seen: &Seen, facts: &Facts) -> Vec<Step> {
    let (Some(other), Some(_)) = (seen.others.first(), own.also.as_ref()) else { return Vec::new() };
    if !new.on {
        let step = Step::new(format!("Switch the other radio's Wi-Fi off ({})", other.interface))
            .run(cli::stop(&other.interface))
            .undo(cli::start(&other.interface))
            .notice("Every device on that radio's network drops until the Wi-Fi is switched on again.");
        return vec![step];
    }
    let Some(second) = second_network(new, own, seen, facts) else { return Vec::new() };
    let file = hostapd_file(&second.settings, own, &second.radio);
    if matches!(&facts.second_file, FileState::Text(current) if meaningful(current) == meaningful(&file)) {
        return Vec::new();
    }
    let (path, service) = (file_path(&other.interface), format!("hostapd@{}.service", other.interface));
    let mut write = Command::write_file(&path, file);
    for (_, secret) in secrets(new) {
        write = write.hiding(secret);
    }
    let s = &second.settings;
    let step =
        Step::new(format!("Write the same network for the other radio ({}) to {path} and restart its access point", other.interface))
            .run(write)
            .run(manager::systemd(Action::Restart, &service))
            .undo(manager::systemd(Action::Restart, &service))
            .notice(format!(
                "The other radio sends this network on {} GHz, {}. Its devices drop for about 5 s while that access point restarts.",
                band_label(s.band),
                super::super::channel_plan::Block { band: s.band, channel: s.channel, width: s.width }.said()
            ));
    vec![step]
}
