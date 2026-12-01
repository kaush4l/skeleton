//! `hostapd_cli`: asks a running hostapd what it is doing, through its
//! control socket (`/run/hostapd/<interface>`).
//!
//! This is the documented, stable way to ask hostapd (its control
//! interface), so the hostapd way prefers it over `iw`, whose text output
//! its authors say may change. On the board the socket belongs to root, so
//! as a normal user the question fails and the way falls back to `iw`, and
//! says which source it used.
//!
//! Both answers are `key=value` lines. `status` describes the radio;
//! `all_sta` lists every joined device as its MAC address on a line of its
//! own, followed by that device's `key=value` lines.

use std::collections::BTreeMap;

use wick_core::{Allow, Change, Command, Look};

use crate::net::parse_mac;

pub const READ_STATUS: Allow = Allow::Program { program: "hostapd_cli", args: &["-i", "*", "status"] };
pub const READ_STATIONS: Allow = Allow::Program { program: "hostapd_cli", args: &["-i", "*", "all_sta"] };

/// Restarting hostapd for one access point. On the board hostapd also puts
/// the radio into the home bridge itself, so every job that brings the home
/// network up again restarts its access points with this (rated the same
/// everywhere, because it is the same constant).
pub const RESTART: Change = Change::high(
    Allow::Program { program: "systemctl", args: &["restart", "hostapd@*.service"] },
    "restarts the access point: every Wi-Fi device drops and must rejoin",
);

/// `systemctl restart hostapd@<interface>.service`
pub fn restart(interface: &str) -> Command {
    Command::program_with("systemctl", vec!["restart".into(), format!("hostapd@{interface}.service")])
}

/// Switching the access point off: the radio stops sending.
pub const STOP: Change = Change::high(
    Allow::Program { program: "systemctl", args: &["stop", "hostapd@*.service"] },
    "switches the Wi-Fi off: every Wi-Fi device drops until it is switched on again",
);

/// Switching the access point on again.
pub const START: Change = Change::high(
    Allow::Program { program: "systemctl", args: &["start", "hostapd@*.service"] },
    "switches the Wi-Fi on: the access point starts sending",
);

/// `systemctl stop hostapd@<interface>.service`
pub fn stop(interface: &str) -> Command {
    Command::program_with("systemctl", vec!["stop".into(), format!("hostapd@{interface}.service")])
}

/// `systemctl start hostapd@<interface>.service`
pub fn start(interface: &str) -> Command {
    Command::program_with("systemctl", vec!["start".into(), format!("hostapd@{interface}.service")])
}

pub fn status(interface: &str) -> Look {
    Look::command("hostapd_cli", &["-i", interface, "status"])
}

pub fn stations(interface: &str) -> Look {
    Look::command("hostapd_cli", &["-i", interface, "all_sta"])
}

/// `key=value` lines into a map; other lines are skipped.
pub fn parse_status(text: &str) -> BTreeMap<String, String> {
    text.lines().filter_map(|l| l.split_once('=')).map(|(k, v)| (k.trim().to_string(), v.trim().to_string())).collect()
}

/// How many devices `all_sta` lists: one per line that is only a MAC address.
pub fn count_stations(text: &str) -> usize {
    text.lines().filter(|l| parse_mac(l.trim()).is_some()).count()
}

#[cfg(test)]
mod tests {
    use super::*;

    // Written by hand in the shape hostapd prints (not recorded: the board's
    // control socket needs root).
    const STATUS: &str = "state=ENABLED\nphy=phy0\nfreq=5765\nchannel=153\nsecondary_channel=-1\nieee80211ac=1\nvht_oper_chwidth=1\nvht_oper_centr_freq_seg0_idx=155\nbss[0]=wlp3s0\nssid[0]=Wick\nnum_sta[0]=1\n";
    const ALL_STA: &str = "02:00:00:00:00:0d\nflags=[AUTH][ASSOC][AUTHORIZED][WMM][MFP][HE]\naid=1\nsignal=-46\nconnected_time=394\n";

    #[test]
    fn status_lines_become_a_map() {
        let status = parse_status(STATUS);
        assert_eq!(status.get("ssid[0]").map(String::as_str), Some("Wick"));
        assert_eq!(status.get("channel").map(String::as_str), Some("153"));
    }

    #[test]
    fn each_mac_line_is_one_device() {
        assert_eq!(count_stations(ALL_STA), 1);
        assert_eq!(count_stations("FAIL\n"), 0);
    }
}
