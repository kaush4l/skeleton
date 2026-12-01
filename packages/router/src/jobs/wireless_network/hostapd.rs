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
//! It also asks `iw phy` for the radio's rules (which channels it may start
//! a network on, and whether it can listen for radar as an access point),
//! and `hostapd_cli -v` for hostapd's version.
//!
//! What only this way has: its own settings ([`Own`]): the home bridge
//! hostapd puts the radio in (adopted from the file's `bridge=` line), the
//! key-reinstallation workaround (`wpa_disable_eapol_key_retries`), and the
//! numbers that tune the radio, which are this way's own parameters
//! ([`PARAMETERS`]: how many devices may join, how often the name is
//! announced, how often sleeping devices wake); and its own facts
//! ([`Facts`]): the hostapd file as it is now and hostapd's version. The
//! job never sees any of them.
//!
//! Security, as hostapd's documentation and the Wi-Fi Alliance ask (and
//! docs/standard.md G-02, G-03, G-08): WPA3 needs protected management
//! frames (`ieee80211w=2`) and hash-to-element (`sae_pwe=2`); WPA2 + WPA3
//! (transition mode) offers protection to both (`ieee80211w=1`) and
//! requires it for WPA3 devices (`sae_require_mfp=1`); WPA3 only also
//! tells devices never to fall back to WPA2 for this network
//! (`transition_disable=0x01`). These need hostapd 2.10 or later, so an
//! older hostapd is refused for WPA3 and named on the page. On a radar
//! channel the file turns on radar listening (`ieee80211h=1`, with
//! `ieee80211d=1`).
//!
//! What Apply does: writes the whole hostapd file (the password marked
//! secret: the file is owner-only and every display shows "(hidden)") and
//! restarts `hostapd@<interface>.service`. Undo puts the old file back and
//! restarts again. Both are declared high impact: a radio or security change
//! can cut off every Wi-Fi device, the owner's too. The file's fixed lines (radio capabilities, beacon timing)
//! follow the template that works on the board today; the password reaches
//! hostapd only through that file, never a command line.

use serde::{Deserialize, Serialize};
use wick_core::{
    Allow, Answer, Answers, Change, Changes, Command, Field, FieldKind, Look, Need, Parameter, Plan, Problem, Step, Thing, Tuning, Way,
    WayAbout,
};

use super::{interface, is_radar, notice, radio_rules, Band, OnAir, Security, Seen, Settings, Ssid, WirelessNetwork, WIDTHS_MHZ};
use crate::net::is_interface_name;
use crate::programs::hostapd::{self as cli, Version, FIXED_SINCE};
use crate::programs::iw;
use crate::programs::wpa::Passphrase;

pub const WAY: WayAbout = WayAbout {
    job: "wireless-network",
    id: "hostapd",
    title: "hostapd",
    trade_off: "Full control of the radio (width, WPA2+WPA3 together, every timing) from one file; wickd must write that file as root.",
    reads: &[
        cli::READ_STATUS,
        cli::READ_STATIONS,
        cli::READ_VERSION,
        iw::READ_DEVICES,
        iw::READ_STATIONS,
        iw::READ_RADIOS,
        Allow::File { path: "/etc/hostapd/*.conf" },
    ],
    changes: &[
        Change::high(Allow::File { path: "/etc/hostapd/*.conf" }, "sets the radio, the network name and its security"),
        cli::RESTART,
        cli::STOP,
        cli::START,
    ],
    needs: &[
        Need { thing: Thing::Program("hostapd"), why: "runs the access point", install: "apt install hostapd" },
        Need { thing: Thing::Program("iw"), why: "reads what the radio is doing when hostapd cannot be asked", install: "apt install iw" },
    ],
    source: file!(),
};

/// The numbers only hostapd can tune: this way's own parameters, shown under
/// "Advanced details" while it is the way in use.
pub const PARAMETERS: &[Parameter] = &[MOST_DEVICES, BEACON_INTERVAL, DTIM_PERIOD];

/// hostapd `max_num_sta`.
pub const MOST_DEVICES: Parameter = Parameter {
    key: "most_devices",
    label: "Most devices at once",
    help: "How many devices may be joined at the same time. More are turned away.",
    unit: "devices",
    default: 32,
    min: 1,
    max: 2007,
};

/// hostapd `beacon_int`, in time units of 1.024 ms.
pub const BEACON_INTERVAL: Parameter = Parameter {
    key: "beacon_interval",
    label: "Time between name announcements",
    help: "How often the radio announces the network name. 100 is the usual value; longer saves a little power but devices find the network more slowly.",
    unit: "time units (1.024 ms)",
    default: 100,
    min: 15,
    max: 65_535,
};

/// hostapd `dtim_period`.
pub const DTIM_PERIOD: Parameter = Parameter {
    key: "dtim_period",
    label: "Wake-up interval for sleeping devices",
    help: "Every how many announcements sleeping phones wake to collect messages. Higher saves their battery but can delay messages.",
    unit: "announcements",
    default: 2,
    min: 1,
    max: 255,
};

/// The form key of the key-reinstallation workaround.
const KEY_RETRIES_OFF: &str = "resist_key_reinstallation";

/// The radio's capabilities, as hostapd wants them. Facts about the board's
/// radio (`iw phy` lists them), not choices, so not parameters. The 40 MHz
/// direction flag is added in front when needed. They are the board's
/// working template, not read from `iw phy`: that answer has not been
/// recorded on the board yet, and a wrong guess here would stop the radio.
const HT_FLAGS: &str = "[LDPC][SHORT-GI-20][SHORT-GI-40][TX-STBC][RX-STBC1][MAX-AMSDU-7935]";
const VHT_FLAGS: &str = "[MAX-MPDU-11454][RXLDPC][SHORT-GI-80][RX-STBC-1][MAX-A-MPDU-LEN-EXP7]";

/// Frequencies below this are the 2.4 GHz band (2400 to 2500 MHz); 5 GHz
/// channels start at 5150 MHz.
const BAND_EDGE_MHZ: u32 = 3000;

/// The first channel of each 80 MHz block of four 20 MHz channels.
const BLOCKS_80: &[u32] = &[36, 52, 100, 116, 132, 149];

/// This way's own settings, kept in `wireless-network.json` under
/// `way_settings`.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Own {
    /// The home bridge hostapd puts the radio in (`bridge=` in its file),
    /// e.g. `br-wick`. Changed by editing the settings file.
    pub bridge: String,
    /// hostapd's key-reinstallation workaround (KRACK, 2017):
    /// `wpa_disable_eapol_key_retries=1`. Off by default, as in OpenWrt:
    /// patched devices do not need it, and a few join less reliably with it.
    #[serde(default)]
    pub resist_key_reinstallation: bool,
    /// The values of this way's parameters ([`PARAMETERS`]).
    #[serde(default)]
    pub tuning: Tuning,
}

/// What only this way knows from the machine.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Facts {
    /// The hostapd file, as far as it could be read.
    pub file: FileState,
    /// hostapd's version, if `hostapd_cli -v` could be read.
    pub version: Option<Version>,
}

/// This way's own fact: the hostapd file, as far as it could be read.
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
    type Own = Own;
    type Facts = Facts;
    const PARAMETERS: &'static [Parameter] = PARAMETERS;

    fn tuning(own: &mut Own) -> Option<&mut Tuning> {
        Some(&mut own.tuning)
    }

    fn about(&self) -> WayAbout {
        WAY
    }

    fn looks(&self, settings: &Settings, _own: &Own, seen: &Seen, _facts: &Facts) -> Vec<Look> {
        let mut looks = vec![iw::devices(), iw::radios(), cli::version()];
        if let Some(interface) = interface(settings, seen) {
            looks.push(cli::status(&interface));
            looks.push(cli::stations(&interface));
            looks.push(iw::stations(&interface));
            looks.push(Look::file(&file_path(&interface)));
        }
        looks
    }

    fn see(&self, settings: &Settings, _own: &Own, answers: &Answers) -> (Seen, Facts) {
        let radios = answers.text(&iw::devices()).map(iw::parse_devices).unwrap_or_default();
        let access_points: Vec<String> = radios.iter().filter(|r| r.is_access_point()).map(|r| r.interface.clone()).collect();
        let mut seen = Seen { access_points, ..Seen::default() };
        let version = see_version(answers, &mut seen);
        let Some(interface) = interface(settings, &seen) else {
            seen.source = "iw (no access point found)".into();
            return (seen, Facts { file: FileState::NotRead, version });
        };
        seen.radio = radio_rules(settings, &seen, answers.text(&iw::devices()), answers.text(&iw::radios()));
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
        let file = match answers.get(&Look::file(&file_path(&interface))) {
            None => FileState::NotRead,
            Some(Answer::Text(text)) => FileState::Text(text.clone()),
            Some(Answer::NoSuchFile) => FileState::Missing,
            Some(Answer::Failed(why)) => {
                seen.notes.push(format!("The hostapd file could not be read ({why}); the settings may not match it."));
                FileState::Unreadable(why.clone())
            }
        };
        (seen, Facts { file, version })
    }

    fn in_use(&self, seen: &Seen, facts: &Facts) -> bool {
        matches!(facts.file, FileState::Text(_)) && seen.on_air.is_some()
    }

    fn adopt(&self, seen: &Seen, facts: &Facts) -> (Settings, Own) {
        let interface =
            seen.on_air.as_ref().map(|a| a.interface.clone()).or_else(|| seen.access_points.first().cloned()).unwrap_or_default();
        let (mut settings, own) = match &facts.file {
            FileState::Text(text) => from_file(text, &interface),
            _ => (from_radio(seen.on_air.as_ref(), &interface), Own::default()),
        };
        // Adopt what runs: a stopped access point stays off.
        settings.on = seen.on_air.is_some();
        (settings, own)
    }

    fn fields(&self, own: &Own) -> Vec<Field> {
        let field = Field::new(
            KEY_RETRIES_OFF,
            "Resist key reinstallation",
            "wpa_disable_eapol_key_retries (KRACK workaround)",
            "Protects devices that never got the 2017 fix for the KRACK attack, by never resending the key messages. Most devices are fixed; a few join less reliably with it on.",
            FieldKind::Toggle,
            if own.resist_key_reinstallation { "on" } else { "off" },
        );
        vec![field.advanced()]
    }

    fn take(&self, own: &mut Own, changes: &Changes) -> Vec<Problem> {
        if let Some(on) = changes.get(KEY_RETRIES_OFF) {
            own.resist_key_reinstallation = on == "on";
        }
        Vec::new()
    }

    fn check(&self, _old: &Settings, new: &Settings, own: &Own, _seen: &Seen, facts: &Facts) -> Vec<Problem> {
        if let Some(version) = facts.version.filter(|v| *v < FIXED_SINCE && new.security != Security::Wpa2) {
            let says = format!(
                "hostapd {version} is older than {FIXED_SINCE}: it does not know the WPA3 lines wick writes (sae_pwe, transition_disable) and would not start, and it lacks the Dragonblood and FragAttacks fixes. Update hostapd (Software page), or choose WPA2 only until then."
            );
            return vec![Problem::about("security", says)];
        }
        if new.password.is_empty() {
            return vec![Problem::about("password", "Set a password: without one, anyone nearby could join.")];
        }
        if !is_interface_name(&own.bridge) {
            let says =
                "The hostapd way needs the home bridge's name, like br-wick (\"bridge\" under \"way_settings\" in wireless-network.json).";
            return vec![Problem::general(says)];
        }
        // The plan page hides the password wherever it appears in the file;
        // anywhere but its own line, that would hide a setting too.
        if hostapd_file(new, own).matches(new.password.expose()).count() > 1 {
            let says = "The password must not appear anywhere else in the Wi-Fi settings (inside the network name, say), or the plan could not show that part.";
            return vec![Problem::about("password", says)];
        }
        Vec::new()
    }

    fn plan(&self, old: &Settings, new: &Settings, own: &Own, seen: &Seen, facts: &Facts) -> Plan {
        let current = &facts.file;
        let sending = seen.on_air.is_some();
        if !new.on {
            // Off: stop the access point if it sends; its file waits for on.
            if !sending {
                return Plan::empty();
            }
            let step = Step::new(format!("Switch the Wi-Fi off ({})", new.interface))
                .run(cli::stop(&new.interface))
                .undo(cli::start(&new.interface))
                .notice("Every Wi-Fi device drops until the Wi-Fi is switched on again. If you are on this Wi-Fi, you lose this page: without Keep, it comes back by itself.");
            return Plan::new(vec![step]);
        }
        let file = hostapd_file(new, own);
        let unchanged = matches!(current, FileState::Text(current) if meaningful(current) == meaningful(&file));
        if unchanged {
            if sending {
                return Plan::empty();
            }
            let step = Step::new(format!("Switch the Wi-Fi on ({})", new.interface))
                .run(cli::start(&new.interface))
                .undo(cli::stop(&new.interface))
                .notice("The access point starts sending; devices join again by themselves.");
            return Plan::new(vec![step]);
        }
        let path = file_path(&new.interface);
        let service = format!("hostapd@{}.service", new.interface);
        let step = Step::new(format!("Write the new Wi-Fi settings to {path} and restart the access point"))
            .run(Command::write_file(&path, file).hiding(new.password.expose()))
            .run(Command::program("systemctl", &["restart", &service]))
            .undo(Command::program("systemctl", &["restart", &service]))
            .notice(notice(old, new));
        Plan::new(vec![step])
    }
}

/// hostapd's version from `hostapd_cli -v`, and what the page should say
/// about it: nothing when it is new enough, a note when it is older than
/// [`FIXED_SINCE`] or could not be read.
fn see_version(answers: &Answers, seen: &mut Seen) -> Option<Version> {
    let version = answers.text(&cli::version()).and_then(cli::parse_version);
    match (version, answers.get(&cli::version())) {
        (Some(v), _) if v < FIXED_SINCE => seen.warnings.push(format!(
            "hostapd {v} is older than {FIXED_SINCE}: it lacks the fixes for the Dragonblood (WPA3) and FragAttacks weaknesses. Update it on the Software page."
        )),
        (Some(_), _) => {}
        (None, Some(Answer::Failed(why))) => seen.notes.push(format!(
            "hostapd's version could not be read ({why}), so wick cannot say whether it has the WPA3 and FragAttacks fixes ({FIXED_SINCE} or later)."
        )),
        (None, _) => seen.notes.push(format!("hostapd's version could not be read, so wick cannot say whether it is {FIXED_SINCE} or later.")),
    }
    version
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
/// that works on the board. Every value here comes in a checked type: an
/// [`Ssid`] has no control characters (so it cannot start a second line), a
/// [`Passphrase`] is printable ASCII, interface names are strict, the rest
/// are numbers and fixed words.
pub fn hostapd_file(s: &Settings, own: &Own) -> String {
    let five = s.band == Band::Five;
    let center = center_channel(s.band, s.channel, s.width);
    let wide = if s.width == 80 { 1 } else { 0 };
    let mut lines = vec![
        format!("interface={}", s.interface),
        format!("bridge={}", own.bridge),
        "driver=nl80211".into(),
        "ctrl_interface=/run/hostapd".into(),
        "ctrl_interface_group=0".into(),
        format!("country_code={}", s.country),
        "ieee80211d=1".into(),
    ];
    if is_radar(s.band, s.channel) {
        // Listen for radar first, and leave the channel when it is heard
        // (DFS): hostapd does this only with 802.11h on, which needs 802.11d.
        lines.push("ieee80211h=1".into());
    }
    lines.extend([
        format!("hw_mode={}", if five { "a" } else { "g" }),
        format!("channel={}", s.channel),
        format!("beacon_int={}", own.tuning.get(&BEACON_INTERVAL)),
        format!("dtim_period={}", own.tuning.get(&DTIM_PERIOD)),
        "wmm_enabled=1".into(),
        "uapsd_advertisement_enabled=1".into(),
        "ieee80211n=1".into(),
        format!("ht_capab={}{HT_FLAGS}", ht40_flag(s.band, s.channel, s.width)),
    ]);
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
        format!("ssid={}", s.name.as_str()),
        "utf8_ssid=1".into(),
        format!("ignore_broadcast_ssid={}", u8::from(s.hidden)),
        format!("max_num_sta={}", own.tuning.get(&MOST_DEVICES)),
        format!("ap_isolate={}", u8::from(s.isolation)),
        "auth_algs=1".into(),
        "wpa=2".into(),
    ]);
    lines.extend(security_lines(s.security));
    if own.resist_key_reinstallation {
        lines.push("wpa_disable_eapol_key_retries=1".into());
    }
    lines.push(format!("wpa_passphrase={}", s.password.expose()));
    lines.join("\n") + "\n"
}

/// The security lines for each choice (hostapd.conf; docs/standard.md G-02,
/// G-03). Management frame protection (`ieee80211w`): offered with WPA2,
/// required for WPA3 devices in transition mode (`sae_require_mfp`) and for
/// everyone with WPA3 only. Hash-to-element (`sae_pwe=2`: both the old and
/// the new SAE derivation, the new one preferred). WPA3 only also sends
/// "transition disable" for WPA3-Personal (bit 0x01), so a device that
/// joined once never falls back to WPA2 for this network.
fn security_lines(security: Security) -> Vec<String> {
    let lines: &[&str] = match security {
        Security::Wpa2 => &["wpa_key_mgmt=WPA-PSK", "rsn_pairwise=CCMP", "ieee80211w=1"],
        Security::Wpa2Wpa3 => &["wpa_key_mgmt=WPA-PSK SAE", "rsn_pairwise=CCMP", "ieee80211w=1", "sae_require_mfp=1", "sae_pwe=2"],
        Security::Wpa3 => &["wpa_key_mgmt=SAE", "rsn_pairwise=CCMP", "ieee80211w=2", "sae_pwe=2", "transition_disable=0x01"],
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

/// Read the hostapd file into settings (the job's and this way's own).
/// Values it does not set keep their defaults; a name or password the
/// checked types refuse stays empty, so the first plan asks for one.
fn from_file(text: &str, interface: &str) -> (Settings, Own) {
    let pairs: Vec<(&str, &str)> = meaningful(text).into_iter().filter_map(|l| l.split_once('=')).collect();
    let get = |key: &str| pairs.iter().find(|(k, _)| *k == key).map(|(_, v)| *v);
    let mut s = Settings { interface: get("interface").unwrap_or(interface).to_string(), ..Settings::default() };
    let mut own = Own {
        bridge: get("bridge").unwrap_or_default().to_string(),
        resist_key_reinstallation: get("wpa_disable_eapol_key_retries") == Some("1"),
        tuning: Tuning::default(),
    };
    s.country = get("country_code").unwrap_or("US").to_string();
    s.name = Ssid::parse(get("ssid").unwrap_or_default()).unwrap_or_default();
    s.password = Passphrase::parse(get("wpa_passphrase").or_else(|| get("sae_password")).unwrap_or_default()).unwrap_or_default();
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
            own.tuning.set(&parameter, value);
        }
    }
    (s, own)
}

/// When the hostapd file cannot be read, take what the radio reports. The
/// password stays empty, so any plan will ask for one.
fn from_radio(on_air: Option<&OnAir>, interface: &str) -> Settings {
    let mut s = Settings { interface: interface.to_string(), ..Settings::default() };
    if let Some(on_air) = on_air {
        s.name = Ssid::parse(&on_air.name.clone().unwrap_or_default()).unwrap_or_default();
        s.channel = on_air.channel.unwrap_or(s.channel);
        s.width = on_air.width_mhz.filter(|w| WIDTHS_MHZ.contains(w)).unwrap_or(20);
        s.band = match on_air.frequency_mhz {
            Some(mhz) if mhz < BAND_EDGE_MHZ => Band::TwoPointFour,
            _ => Band::Five,
        };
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
        adopted_with(&[])
    }

    /// The job after a first start on the simulated board, with some
    /// answers other than the board's recordings.
    fn adopted_with(extra: &[(Look, String)]) -> Concept {
        let answers: Vec<(Look, wick_core::Answer)> = extra.iter().map(|(l, t)| (l.clone(), wick_core::Answer::Text(t.clone()))).collect();
        adopted_answering(&answers)
    }

    /// The same, with any answer (a failed look, say).
    fn adopted_answering(extra: &[(Look, wick_core::Answer)]) -> Concept {
        let board = Simulated::new();
        let mut answer = |way: &WayAbout, look: &Look| match extra.iter().find(|(asked, _)| asked == look) {
            Some((_, said)) => said.clone(),
            None => board.look(way, look),
        };
        let mut concept = super::super::concept();
        concept.probe(&|thing| board.has(thing));
        concept.adopt(&mut answer);
        concept.look(&mut answer);
        concept
    }

    /// `iw phy` as recorded: the access point's radio (phy0) can listen for
    /// radar at 20, 40, 80 and 160 MHz.
    fn radar_ready_radio() -> String {
        crate::programs::fixture("iw-phy.txt")
    }

    /// `iw phy` where the access point's radio is the kind that cannot
    /// listen for radar: the recorded USB radio (phy1) put in its place.
    fn client_type_radio() -> String {
        crate::programs::fixture("iw-phy.txt").replace("Wiphy phy0", "Wiphy phy9").replace("Wiphy phy1", "Wiphy phy0")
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
    fn switching_the_wifi_off_stops_the_access_point_and_undo_starts_it_again() {
        let proposal = adopted().propose(&[("on".to_string(), "off".to_string())]);
        assert!(proposal.is_ready(), "{:?}", proposal.problems());
        let step = &proposal.plan().steps[0];
        assert_eq!(step.commands.iter().map(Command::shown).collect::<Vec<_>>(), ["systemctl stop hostapd@wlp3s0.service"]);
        assert_eq!(step.undo.iter().map(Command::shown).collect::<Vec<_>>(), ["systemctl start hostapd@wlp3s0.service"]);
        assert_eq!(step.impact(), wick_core::Impact::High);
        assert!(adopted().settings().contains("\"on\": true"), "the board's access point sends, so it is adopted on");
    }

    #[test]
    fn the_board_runs_the_hostapd_way_and_it_is_adopted() {
        let concept = adopted();
        assert_eq!(concept.way().map(|w| w.id), Some("hostapd"));
        let settings = concept.settings();
        let file: serde_json::Value = serde_json::from_str(&settings).unwrap_or_default();
        assert_eq!(file["way_settings"]["bridge"], "br-wick", "the bridge is the hostapd way's own setting");
        assert!(file["settings"].get("bridge").is_none(), "the job's settings hold nothing of one way");
        for expected in
            ["\"interface\": \"wlp3s0\"", "\"name\": \"Wick\"", "\"channel\": 149", "\"width\": 80", "\"security\": \"wpa2-wpa3\""]
        {
            assert!(settings.contains(expected), "{expected} in {settings}");
        }
    }

    #[test]
    fn the_board_template_comes_back_line_for_line() {
        let board_file = crate::programs::fixture("hostapd-wlp3s0.conf");
        let (settings, own) = from_file(&board_file, "wlp3s0");
        assert_eq!(meaningful(&hostapd_file(&settings, &own)), meaningful(&board_file));
    }

    #[test]
    fn as_a_normal_user_it_falls_back_to_iw_and_says_so() {
        let text = adopted().page().labels().join("\n");
        assert!(text.contains("Read from: iw, because hostapd's control interface could not be asked"));
        assert!(text.contains("149 (5745 MHz)"));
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
        assert_eq!(steps[0].impact(), wick_core::Impact::High);
    }

    #[test]
    fn a_password_that_appears_elsewhere_in_the_file_is_refused() {
        let proposal = propose(&adopted(), &[("password", "ignore_broadcast_ssid=0")]);
        assert!(proposal.problems().iter().any(|p| p.says.contains("must not appear anywhere else")));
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
    fn the_radios_numbers_are_the_hostapd_ways_own_not_the_jobs() {
        let concept = adopted();
        assert_eq!(concept.way_parameters(), PARAMETERS);
        assert!(super::super::ABOUT.parameters.is_empty(), "the job has no numbers of its own");
        let proposal = propose(&concept, &[("beacon_interval", "200")]);
        assert_eq!(proposal.advanced_changes(), ["Time between name announcements"], "high impact, as for a job's parameter");
        let file: serde_json::Value = serde_json::from_str(proposal.settings()).unwrap_or_default();
        assert_eq!(file["way_settings"]["tuning"]["beacon_interval"], 200);
        assert!(file["settings"].get("tuning").is_none());
        assert!(written_file(&proposal).contains("beacon_int=200\n"));
    }

    #[test]
    fn a_settings_file_from_before_with_the_numbers_in_the_jobs_part_says_where_they_go() {
        let mut concept = adopted();
        let old = concept.settings().replace("\"isolation\": false", "\"isolation\": false,\n    \"tuning\": {\"most_devices\": 10}");
        assert!(concept.load(&old).is_err_and(|e| e.contains("keeps most_devices under") && e.contains("\"way_settings\" -> \"tuning\"")));
        let empty = concept.settings().replace("\"isolation\": false", "\"isolation\": false,\n    \"tuning\": {}");
        assert!(concept.load(&empty).is_ok(), "an empty old section, as every older file has, still loads");
    }

    #[test]
    fn wpa3_only_requires_protected_frames_and_tells_devices_never_to_fall_back() {
        let file = written_file(&propose(&adopted(), &[("security", "wpa3")]));
        for line in ["wpa_key_mgmt=SAE\n", "ieee80211w=2\n", "sae_pwe=2\n", "transition_disable=0x01\n"] {
            assert!(file.contains(line), "{line} in {file}");
        }
        let both = written_file(&propose(&adopted(), &[("security", "wpa2-wpa3"), ("channel", "36")]));
        assert!(both.contains("sae_require_mfp=1\n") && !both.contains("transition_disable"), "transition mode keeps WPA2 open");
    }

    #[test]
    fn the_key_reinstallation_workaround_is_this_ways_own_advanced_switch() {
        let proposal = propose(&adopted(), &[("resist_key_reinstallation", "on")]);
        assert!(written_file(&proposal).contains("wpa_disable_eapol_key_retries=1\n"));
        assert_eq!(proposal.advanced_changes(), ["Resist key reinstallation"]);
        assert!(proposal.settings().contains("\"resist_key_reinstallation\": true"));
        assert!(!written_file(&propose(&adopted(), &[("channel", "36")])).contains("eapol"), "off unless chosen");
    }

    #[test]
    fn a_radar_channel_needs_a_radio_that_can_listen_for_radar() {
        let no_rules = adopted_answering(&[(iw::radios(), wick_core::Answer::Failed("iw is not installed".into()))]);
        let unread = propose(&no_rules, &[("channel", "100")]);
        assert!(unread.problems().iter().any(|p| p.says.contains("could not be read")), "{:?}", unread.problems());
        let client_chip = adopted_with(&[(iw::radios(), client_type_radio())]);
        let refused = propose(&client_chip, &[("channel", "100")]);
        assert!(refused.problems().iter().any(|p| p.says.contains("cannot listen for radar as an access point at 80 MHz")));
        assert!(propose(&client_chip, &[("channel", "36")]).is_ready(), "channels without radar stay open");
        let radar_ready = adopted_with(&[(iw::radios(), radar_ready_radio())]);
        let proposal = propose(&radar_ready, &[("channel", "100")]);
        assert!(proposal.is_ready(), "{:?}", proposal.problems());
        let file = written_file(&proposal);
        assert!(file.contains("ieee80211d=1\nieee80211h=1\n"), "radar listening needs 802.11h, with 802.11d");
        assert!(proposal.plan().steps[0].notice.as_deref().is_some_and(|n| n.contains("shared with radar")));
        assert!(!written_file(&propose(&radar_ready, &[("channel", "36")])).contains("ieee80211h"));
    }

    #[test]
    fn a_channel_the_radio_lists_as_disabled_is_refused() {
        let radio = radar_ready_radio().replace("5180.0 MHz [36] (24.0 dBm)", "5180.0 MHz [36] (disabled)");
        let proposal = propose(&adopted_with(&[(iw::radios(), radio)]), &[("channel", "36")]);
        assert!(proposal.problems().iter().any(|p| p.says.contains("may not use channel 36")));
    }

    #[test]
    fn an_old_hostapd_is_named_on_the_page_and_refused_for_wpa3() {
        let old = adopted_with(&[(cli::version(), "hostapd_cli v2.9\n".into())]);
        assert!(old.page().labels().join(" ").contains("hostapd 2.9 is older than 2.10"));
        let refused = propose(&old, &[("security", "wpa3")]);
        assert!(refused.problems().iter().any(|p| p.says.contains("would not start")));
        assert!(propose(&old, &[("security", "wpa2"), ("channel", "36")]).is_ready(), "WPA2 only still works with it");
        let current = adopted_with(&[(cli::version(), "hostapd_cli v2.10\n".into())]);
        assert!(!current.page().labels().join(" ").contains("hostapd's version"));
        assert!(!adopted().page().labels().join(" ").contains("hostapd's version"), "the board's hostapd, 2.10, is read");
        let unread = adopted_answering(&[(cli::version(), wick_core::Answer::Failed("no hostapd_cli".into()))]);
        assert!(unread.page().labels().join(" ").contains("hostapd's version could not be read"));
    }

    #[test]
    fn a_hand_edited_file_with_a_bad_network_name_is_refused_on_load() {
        let mut concept = adopted();
        let text = concept.settings().replace("\"name\": \"Wick\"", "\"name\": \"Wick\\nwps_state=2\"");
        assert!(concept.load(&text).is_err_and(|e| e.contains("line breaks")));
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
