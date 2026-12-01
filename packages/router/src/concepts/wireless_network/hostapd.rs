//! The hostapd way of running the wireless network.
//!
//! hostapd is the program that turns a Wi-Fi card into an access point. One
//! copy runs per radio, as `hostapd@<interface>.service`, reading
//! `/etc/hostapd/<interface>.conf`; it puts the radio into the home bridge
//! itself (`bridge=br-wick`). This is what the board runs today.
//!
//! What it reads: hostapd's own control interface (`hostapd_cli status` and
//! `all_sta`), which is the documented way to ask hostapd; when that is not
//! allowed (the socket belongs to root), it falls back to `iw`, and the page
//! says which one it used. It also reads the hostapd file.
//!
//! What Apply does: writes the whole hostapd file (the password marked
//! secret: the file is owner-only and every display shows "(hidden)") and
//! restarts `hostapd@<interface>.service`. Undo puts the old file back and
//! restarts again. The file's fixed lines (radio capabilities, beacon timing)
//! follow the template that works on the board today; the password reaches
//! hostapd only through that file, never a command line.

use wick_core::{Allow, Answer, Answers, Command, Look, Need, Plan, Problem, Step, Thing, Way, WayAbout};

use super::{interface, notice, Band, OnAir, Security, Seen, Settings, WirelessNetwork, BEACON_INTERVAL, DTIM_PERIOD, MOST_DEVICES};
use crate::programs::{hostapd as cli, iw};

pub const WAY: WayAbout = WayAbout {
    job: "wireless-network",
    id: "hostapd",
    title: "hostapd",
    trade_off: "Full control of the radio (width, WPA2+WPA3 together, every timing) from one file; wickd must write that file as root.",
    reads: &[cli::READ_STATUS, cli::READ_STATIONS, iw::READ_DEVICES, iw::READ_STATIONS, Allow::File { path: "/etc/hostapd/*.conf" }],
    changes: &[
        Allow::File { path: "/etc/hostapd/*.conf" },
        Allow::Program { program: "systemctl", args: &["restart", "hostapd@*.service"] },
    ],
    needs: &[
        Need { thing: Thing::Program("hostapd"), why: "runs the access point", install: "apt install hostapd" },
        Need { thing: Thing::Program("iw"), why: "reads what the radio is doing when hostapd cannot be asked", install: "apt install iw" },
    ],
    source: file!(),
};

/// The radio's capabilities, as hostapd wants them. Facts about the board's
/// radio (`iw phy` lists them), not choices, so not parameters. The 40 MHz
/// direction flag is added in front when needed.
const HT_FLAGS: &str = "[LDPC][SHORT-GI-20][SHORT-GI-40][TX-STBC][RX-STBC1][MAX-AMSDU-7935]";
const VHT_FLAGS: &str = "[MAX-MPDU-11454][RXLDPC][SHORT-GI-80][RX-STBC-1][MAX-A-MPDU-LEN-EXP7]";

/// The first channel of each 80 MHz block of four 20 MHz channels.
const BLOCKS_80: &[u32] = &[36, 52, 100, 116, 132, 149];

/// The hostapd file, as far as it could be read.
#[derive(Clone, Debug, Default, PartialEq)]
pub enum FileState {
    #[default]
    NotRead,
    Missing,
    Unreadable(String),
    Text(String),
}

pub struct Hostapd;

fn file_path(interface: &str) -> String {
    format!("/etc/hostapd/{interface}.conf")
}

impl Way<WirelessNetwork> for Hostapd {
    fn about(&self) -> WayAbout {
        WAY
    }

    fn looks(&self, settings: &Settings, seen: &Seen) -> Vec<Look> {
        let mut looks = vec![iw::devices()];
        if let Some(interface) = interface(settings, seen) {
            looks.push(cli::status(&interface));
            looks.push(cli::stations(&interface));
            looks.push(iw::stations(&interface));
            looks.push(Look::file(&file_path(&interface)));
        }
        looks
    }

    fn see(&self, settings: &Settings, answers: &Answers) -> Seen {
        let radios = answers.text(&iw::devices()).map(iw::parse_devices).unwrap_or_default();
        let access_points: Vec<String> = radios.iter().filter(|r| r.is_access_point()).map(|r| r.interface.clone()).collect();
        let mut seen = Seen { access_points, ..Seen::default() };
        let Some(interface) = interface(settings, &seen) else {
            seen.source = "iw (no access point found)".into();
            return seen;
        };
        let from_iw = radios.iter().find(|r| r.interface == interface && r.is_access_point()).map(|r| OnAir {
            interface: r.interface.clone(),
            name: r.ssid.clone(),
            channel: r.channel,
            frequency_mhz: r.frequency_mhz,
            width_mhz: r.width_mhz,
        });
        match answers.get(&cli::status(&interface)) {
            Some(Answer::Text(text)) => {
                seen.on_air = on_air_from_status(&interface, text);
                seen.devices = answers.text(&cli::stations(&interface)).map(cli::count_stations);
                seen.source = "hostapd's control interface (hostapd_cli)".into();
            }
            other => {
                seen.on_air = from_iw;
                seen.devices = answers.text(&iw::stations(&interface)).map(|t| iw::parse_stations(t).len());
                let why = match other {
                    Some(Answer::Failed(why)) => why.clone(),
                    _ => "it was not asked".into(),
                };
                seen.source = format!("iw, because hostapd's control interface could not be asked ({why})");
            }
        }
        seen.hostapd_file = match answers.get(&Look::file(&file_path(&interface))) {
            None => FileState::NotRead,
            Some(Answer::Text(text)) => FileState::Text(text.clone()),
            Some(Answer::NoSuchFile) => FileState::Missing,
            Some(Answer::Failed(why)) => {
                seen.notes.push(format!("The hostapd file could not be read ({why}); the settings may not match it."));
                FileState::Unreadable(why.clone())
            }
        };
        seen
    }

    fn in_use(&self, seen: &Seen) -> bool {
        matches!(seen.hostapd_file, FileState::Text(_)) && seen.on_air.is_some()
    }

    fn adopt(&self, seen: &Seen) -> Settings {
        let interface =
            seen.on_air.as_ref().map(|a| a.interface.clone()).or_else(|| seen.access_points.first().cloned()).unwrap_or_default();
        match &seen.hostapd_file {
            FileState::Text(text) => from_file(text, &interface),
            _ => from_radio(seen.on_air.as_ref(), &interface),
        }
    }

    fn check(&self, _old: &Settings, new: &Settings, _seen: &Seen) -> Vec<Problem> {
        if new.password.is_empty() {
            return vec![Problem::about("password", "Set a password: without one, anyone nearby could join.")];
        }
        if new.bridge.is_empty() {
            return vec![Problem::general("The hostapd way needs the home bridge's name (bridge in wireless-network.json).")];
        }
        Vec::new()
    }

    fn plan(&self, old: &Settings, new: &Settings, seen: &Seen) -> Plan {
        let file = hostapd_file(new);
        let unchanged = matches!(&seen.hostapd_file, FileState::Text(current) if meaningful(current) == meaningful(&file));
        if unchanged {
            return Plan::empty();
        }
        let path = file_path(&new.interface);
        let service = format!("hostapd@{}.service", new.interface);
        // High impact (the default): a radio or security change can cut off
        // every Wi-Fi device, including the owner's.
        let step = Step::new(format!("Write the new Wi-Fi settings to {path} and restart the access point"))
            .run(Command::write_file(&path, file).hiding(&new.password))
            .run(Command::program("systemctl", &["restart", &service]))
            .undo(Command::program("systemctl", &["restart", &service]))
            .notice(notice(old, new));
        Plan::new(vec![step])
    }
}

/// What `hostapd_cli status` says the radio is sending.
fn on_air_from_status(interface: &str, text: &str) -> Option<OnAir> {
    let status = cli::parse_status(text);
    if status.get("state").map(String::as_str) != Some("ENABLED") {
        return None;
    }
    let number = |key: &str| status.get(key).and_then(|v| v.parse::<u32>().ok());
    let width = match (status.get("vht_oper_chwidth").map(String::as_str), status.get("secondary_channel").map(String::as_str)) {
        (Some("1"), _) => 80,
        (_, Some("1")) | (_, Some("-1")) => 40,
        _ => 20,
    };
    Some(OnAir {
        interface: interface.to_string(),
        name: status.get("ssid[0]").cloned(),
        channel: number("channel"),
        frequency_mhz: number("freq"),
        width_mhz: Some(width),
    })
}

/// The whole hostapd file for these settings, in the order of the template
/// that works on the board. Every value here was checked: names have no
/// control characters (so no value can start a second line), the password is
/// printable ASCII, interface names are strict.
pub fn hostapd_file(s: &Settings) -> String {
    let five = s.band == Band::Five;
    let center = center_channel(s.band, s.channel, s.width);
    let wide = if s.width == 80 { 1 } else { 0 };
    let mut lines = vec![
        format!("interface={}", s.interface),
        format!("bridge={}", s.bridge),
        "driver=nl80211".into(),
        "ctrl_interface=/run/hostapd".into(),
        "ctrl_interface_group=0".into(),
        format!("country_code={}", s.country),
        "ieee80211d=1".into(),
        format!("hw_mode={}", if five { "a" } else { "g" }),
        format!("channel={}", s.channel),
        format!("beacon_int={}", s.tuning.get(&BEACON_INTERVAL)),
        format!("dtim_period={}", s.tuning.get(&DTIM_PERIOD)),
        "wmm_enabled=1".into(),
        "uapsd_advertisement_enabled=1".into(),
        "ieee80211n=1".into(),
        format!("ht_capab={}{HT_FLAGS}", ht40_flag(s.band, s.channel, s.width)),
    ];
    if five {
        lines.extend([
            "ieee80211ac=1".into(),
            format!("vht_oper_chwidth={wide}"),
            format!("vht_oper_centr_freq_seg0_idx={center}"),
            format!("vht_capab={VHT_FLAGS}"),
        ]);
    }
    lines.push("ieee80211ax=1".into());
    if five {
        lines.extend([format!("he_oper_chwidth={wide}"), format!("he_oper_centr_freq_seg0_idx={center}")]);
    }
    lines.extend([
        "he_su_beamformer=1".into(),
        "he_su_beamformee=1".into(),
        "he_default_pe_duration=4".into(),
        "he_rts_threshold=1023".into(),
        format!("ssid={}", s.name),
        "utf8_ssid=1".into(),
        format!("ignore_broadcast_ssid={}", u8::from(s.hidden)),
        format!("max_num_sta={}", s.tuning.get(&MOST_DEVICES)),
        format!("ap_isolate={}", u8::from(s.isolation)),
        "auth_algs=1".into(),
        "wpa=2".into(),
    ]);
    lines.extend(security_lines(s.security));
    lines.push(format!("wpa_passphrase={}", s.password));
    lines.join("\n") + "\n"
}

fn security_lines(security: Security) -> Vec<String> {
    let lines: &[&str] = match security {
        Security::Wpa2 => &["wpa_key_mgmt=WPA-PSK", "rsn_pairwise=CCMP", "ieee80211w=1"],
        Security::Wpa2Wpa3 => &["wpa_key_mgmt=WPA-PSK SAE", "rsn_pairwise=CCMP", "ieee80211w=1", "sae_require_mfp=1", "sae_pwe=2"],
        Security::Wpa3 => &["wpa_key_mgmt=SAE", "rsn_pairwise=CCMP", "ieee80211w=2", "sae_pwe=2"],
    };
    lines.iter().map(|l| l.to_string()).collect()
}

/// `[HT40+]` when the second 20 MHz channel is above, `[HT40-]` when below,
/// nothing at 20 MHz.
fn ht40_flag(band: Band, channel: u32, width: u32) -> &'static str {
    if width < 40 {
        return "";
    }
    let above = match band {
        Band::TwoPointFour => channel <= 7,
        Band::Five if channel >= 149 => ((channel - 149) / 4).is_multiple_of(2),
        Band::Five => (channel.saturating_sub(36) / 4).is_multiple_of(2),
    };
    if above {
        "[HT40+]"
    } else {
        "[HT40-]"
    }
}

/// The centre channel of the block in use: the channel itself at 20 MHz,
/// the middle of the pair at 40 MHz, the middle of the block of four at 80.
fn center_channel(band: Band, channel: u32, width: u32) -> u32 {
    match (band, width) {
        (Band::Five, 80) => BLOCKS_80.iter().find(|&&first| (first..first + 16).contains(&channel)).map_or(channel, |first| first + 6),
        (Band::Five, 40) => {
            let pair_start = if ht40_flag(band, channel, 40) == "[HT40+]" { channel } else { channel.saturating_sub(4) };
            pair_start + 2
        }
        _ => channel,
    }
}

/// The lines that mean something: no blanks, no comments.
fn meaningful(text: &str) -> Vec<&str> {
    text.lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with('#')).collect()
}

/// Read the hostapd file into settings. Values it does not set keep their
/// defaults.
fn from_file(text: &str, interface: &str) -> Settings {
    let pairs: Vec<(&str, &str)> = meaningful(text).into_iter().filter_map(|l| l.split_once('=')).collect();
    let get = |key: &str| pairs.iter().find(|(k, _)| *k == key).map(|(_, v)| *v);
    let mut s = Settings { interface: get("interface").unwrap_or(interface).to_string(), ..Settings::default() };
    s.bridge = get("bridge").unwrap_or_default().to_string();
    s.country = get("country_code").unwrap_or("US").to_string();
    s.name = get("ssid").unwrap_or_default().to_string();
    s.password = get("wpa_passphrase").or_else(|| get("sae_password")).unwrap_or_default().to_string();
    s.band = if get("hw_mode") == Some("g") { Band::TwoPointFour } else { Band::Five };
    s.channel = get("channel").and_then(|c| c.parse().ok()).unwrap_or(s.channel);
    s.width = match (get("vht_oper_chwidth"), get("ht_capab").unwrap_or_default().contains("[HT40")) {
        (Some("1"), _) => 80,
        (_, true) => 40,
        _ => 20,
    };
    s.security = match get("wpa_key_mgmt") {
        Some("WPA-PSK") => Security::Wpa2,
        Some("SAE") => Security::Wpa3,
        _ => Security::Wpa2Wpa3,
    };
    s.hidden = matches!(get("ignore_broadcast_ssid"), Some("1") | Some("2"));
    s.isolation = get("ap_isolate") == Some("1");
    for (parameter, key) in [(MOST_DEVICES, "max_num_sta"), (BEACON_INTERVAL, "beacon_int"), (DTIM_PERIOD, "dtim_period")] {
        if let Some(value) = get(key).and_then(|v| v.parse::<i64>().ok()) {
            s.tuning.set(&parameter, value);
        }
    }
    s
}

/// When the hostapd file cannot be read, take what the radio reports. The
/// password stays empty, so any plan will ask for one.
fn from_radio(on_air: Option<&OnAir>, interface: &str) -> Settings {
    let mut s = Settings { interface: interface.to_string(), ..Settings::default() };
    if let Some(on_air) = on_air {
        s.name = on_air.name.clone().unwrap_or_default();
        s.channel = on_air.channel.unwrap_or(s.channel);
        s.width = on_air.width_mhz.filter(|w| [20, 40, 80].contains(w)).unwrap_or(20);
        s.band = if on_air.frequency_mhz.unwrap_or(5000) < 3000 { Band::TwoPointFour } else { Band::Five };
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::concept::Concept;
    use crate::machine::Machine;
    use crate::simulated::Simulated;
    use wick_core::Proposal;

    /// The job after a first start on the simulated board.
    fn adopted() -> Concept {
        let board = Simulated::new();
        let mut concept = super::super::concept();
        concept.probe(&|thing| board.has(thing));
        concept.adopt(&mut |way, look| board.look(way, look));
        concept.look(&mut |way, look| board.look(way, look));
        concept
    }

    fn propose(concept: &Concept, typed: &[(&str, &str)]) -> Proposal {
        let typed: Vec<(String, String)> = typed.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect();
        concept.propose(&typed)
    }

    fn written_file(proposal: &Proposal) -> String {
        match proposal.plan().steps.first().and_then(|s| s.commands.first()) {
            Some(Command::WriteFile { content, .. }) => content.clone(),
            _ => String::new(),
        }
    }

    #[test]
    fn the_board_runs_the_hostapd_way_and_it_is_adopted() {
        let concept = adopted();
        assert_eq!(concept.way().map(|w| w.id), Some("hostapd"));
        let settings = concept.settings();
        for expected in [
            "\"interface\": \"wlp3s0\"",
            "\"bridge\": \"br-wick\"",
            "\"name\": \"Wick\"",
            "\"channel\": 149",
            "\"width\": 80",
            "\"security\": \"wpa2-wpa3\"",
        ] {
            assert!(settings.contains(expected), "{expected} in {settings}");
        }
    }

    #[test]
    fn the_board_template_comes_back_line_for_line() {
        let board_file = crate::programs::fixture("hostapd-wlp3s0.conf");
        let settings = from_file(&board_file, "wlp3s0");
        assert_eq!(meaningful(&hostapd_file(&settings)), meaningful(&board_file));
    }

    #[test]
    fn as_a_normal_user_it_falls_back_to_iw_and_says_so() {
        let text = adopted().page().labels().join("\n");
        assert!(text.contains("Read from: iw, because hostapd's control interface could not be asked"));
        assert!(text.contains("153 (5765 MHz)"));
    }

    #[test]
    fn with_the_control_interface_it_reads_hostapd_itself() {
        let status = "state=ENABLED\nfreq=5765\nchannel=153\nvht_oper_chwidth=1\nssid[0]=Wick\n";
        let on_air = on_air_from_status("wlp3s0", status);
        assert_eq!(on_air.map(|a| (a.channel, a.width_mhz, a.name)), Some((Some(153), Some(80), Some("Wick".into()))));
    }

    #[test]
    fn no_change_means_nothing_to_run() {
        let proposal = propose(&adopted(), &[("name", "Wick")]);
        assert!(proposal.is_ready());
        assert!(proposal.plan().is_empty());
    }

    #[test]
    fn a_new_channel_writes_the_file_and_restarts_the_access_point() {
        let proposal = propose(&adopted(), &[("channel", "36")]);
        let steps = &proposal.plan().steps;
        assert_eq!(steps.len(), 1);
        let shown: Vec<String> = steps[0].commands.iter().map(Command::short).collect();
        assert_eq!(shown, ["write /etc/hostapd/wlp3s0.conf (39 lines)", "systemctl restart hostapd@wlp3s0.service"]);
        let file = written_file(&proposal);
        assert!(file.contains("channel=36\n"));
        assert!(file.contains("vht_oper_centr_freq_seg0_idx=42\n") && file.contains("he_oper_centr_freq_seg0_idx=42\n"));
        assert!(file.contains("ht_capab=[HT40+]"));
        assert_eq!(steps[0].impact, wick_core::Impact::High);
    }

    #[test]
    fn forty_mhz_points_at_the_middle_of_the_pair() {
        let file = written_file(&propose(&adopted(), &[("width", "40"), ("channel", "153")]));
        assert!(file.contains("ht_capab=[HT40-]"));
        assert!(file.contains("vht_oper_chwidth=0\n") && file.contains("he_oper_chwidth=0\n"));
        assert!(file.contains("vht_oper_centr_freq_seg0_idx=151\n"));
    }

    #[test]
    fn twenty_mhz_has_no_forty_flag() {
        let file = written_file(&propose(&adopted(), &[("width", "20"), ("channel", "44")]));
        assert!(file.contains("ht_capab=[LDPC]"));
        assert!(file.contains("vht_oper_centr_freq_seg0_idx=44\n"));
    }

    #[test]
    fn two_point_four_ghz_leaves_out_the_5_ghz_lines() {
        let file = written_file(&propose(&adopted(), &[("band", "2.4"), ("channel", "6"), ("width", "20")]));
        assert!(file.contains("hw_mode=g\n"));
        assert!(!file.contains("vht_") && !file.contains("he_oper_"));
    }

    #[test]
    fn the_password_is_never_shown_in_the_plan() {
        let proposal = propose(&adopted(), &[("password", "correct horse battery")]);
        let step = &proposal.plan().steps[0];
        let shown: String = step.commands.iter().map(Command::shown).collect();
        assert!(shown.contains("wpa_passphrase=(hidden)"));
        assert!(!shown.contains("correct horse battery"));
        assert!(step.notice.as_deref().is_some_and(|n| n.contains("join again")));
    }

    #[test]
    fn the_page_and_the_form_never_show_the_password() {
        let concept = adopted();
        assert!(!concept.page().labels().join(" ").contains("example-passphrase"));
        assert!(concept.fields().iter().all(|f| !f.value.contains("example-passphrase")));
    }

    #[test]
    fn parameters_reach_the_file() {
        let file = written_file(&propose(&adopted(), &[("most_devices", "10")]));
        assert!(file.contains("max_num_sta=10\n"));
    }

    #[test]
    fn a_hand_edited_parameter_out_of_range_is_refused_on_load() {
        let mut concept = adopted();
        let text = concept.settings().replace("\"tuning\": {}", "\"tuning\": {\"most_devices\": 0}");
        assert!(concept.load(&text).is_err_and(|e| e.contains("Most devices at once")));
    }

    #[test]
    fn settings_survive_the_round_trip_through_their_file() {
        let concept = adopted();
        let mut fresh = super::super::concept();
        fresh.probe(&|_| true);
        assert!(fresh.load(&concept.settings()).is_ok());
        assert_eq!(fresh.settings(), concept.settings());
    }
}
