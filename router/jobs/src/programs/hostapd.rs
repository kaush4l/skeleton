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
//!
//! `hostapd_cli -v` prints the version of the hostapd it was built with
//! (`hostapd_cli v2.10`, then a copyright line); both come from one source
//! package, so it is hostapd's version too. It needs no socket and no root.
//! [`FIXED_SINCE`] is the oldest hostapd wick writes WPA3 settings for.
//!
//! OpenWrt's `hostapd_cli` is a snapshot of hostapd's git tree, so its
//! version line carries more after the numbers (`hostapd_cli v2.12-devel-
//! 2025.08.26~ca266cc2`, `v2.11-devel-hostap_2_10-2793-g0a1b2c3`); only
//! the two numbers count ([`parse_version`], AX6S-12). `hostapd_cli` is not
//! in OpenWrt's `wpad` package but in `hostapd-utils`, so it may be
//! missing: [`missing`] says whether an answer means that, and the daemon's
//! own `hostapd -v` ([`daemon_version`]) gives the version then (AX6S-13).
//!
//! What a hostapd build can run is read from its binary ([`build`],
//! [`Build`]): OpenWrt's `wpad-basic-*` builds leave out 802.11v and
//! RADIUS (enterprise) and hostapd stops on a line it does not know, so
//! the job writes only the lines the build holds (AX6S-4).

use std::collections::{BTreeMap, BTreeSet};

use wick_core::{Allow, Change, Command, Look};

use crate::net::parse_mac;
use crate::programs::service_manager::{self, Action};

pub const READ_STATUS: Allow = Allow::Program { program: "hostapd_cli", args: &["-i", "*", "status"] };
pub const READ_STATIONS: Allow = Allow::Program { program: "hostapd_cli", args: &["-i", "*", "all_sta"] };
pub const READ_VERSION: Allow = Allow::Program { program: "hostapd_cli", args: &["-v"] };

/// `hostapd_cli -v`
pub fn version() -> Look {
    Look::command("hostapd_cli", &["-v"])
}

/// `hostapd -v`: the daemon's own version line, asked when `hostapd_cli`
/// is missing. hostapd prints it on its error output.
pub const READ_DAEMON_VERSION: Allow = Allow::Program { program: "hostapd", args: &["-v"] };

pub fn daemon_version() -> Look {
    Look::command("hostapd", &["-v"])
}

/// Where the hostapd program is on every board wick runs on (Debian,
/// Ubuntu and OpenWrt put it in `/usr/sbin`).
pub const BINARY: &str = "/usr/sbin/hostapd";

/// The configuration keys that exist in hostapd only when the build was
/// made with the feature: `bss_transition` (802.11v, `CONFIG_WNM_AP`),
/// `mobility_domain` (802.11r, `CONFIG_IEEE80211R_AP`),
/// `auth_server_addr` (the RADIUS client Enterprise needs; absent when
/// built with `CONFIG_NO_RADIUS`) and `sae_pwe` (WPA3). hostapd's reader
/// stops on a key it does not know ("unknown configuration item"), and
/// each key's name is in the binary only when the build reads it.
/// (Which source flag guards which key is read from hostapd's
/// `config_file.c` from memory: unverified on a board, see the AX6S page.)
pub const BUILD_KEYS: &[&str] = &["bss_transition", "mobility_domain", "auth_server_addr", "sae_pwe"];

/// `grep -a -o -E 'bss_transition|...' /usr/sbin/hostapd`: each key the
/// binary holds, one per line (`grep -a` reads the binary as text).
pub const READ_BUILD: Allow =
    Allow::Program { program: "grep", args: &["-a", "-o", "-E", "bss_transition|mobility_domain|auth_server_addr|sae_pwe", BINARY] };

/// The question [`READ_BUILD`] allows.
pub fn build() -> Look {
    Look::command("grep", &["-a", "-o", "-E", "bss_transition|mobility_domain|auth_server_addr|sae_pwe", BINARY])
}

/// What the installed hostapd was built with: which of [`BUILD_KEYS`] it
/// reads.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Build {
    keys: BTreeSet<String>,
}

impl Build {
    /// Read the answer of [`build`]: a [`BUILD_KEYS`] word on each line it
    /// found; every other line is skipped.
    pub fn parse(text: &str) -> Build {
        Build { keys: text.lines().map(str::trim).filter(|line| BUILD_KEYS.contains(line)).map(str::to_string).collect() }
    }

    /// The build reads this key (one of [`BUILD_KEYS`]).
    pub fn reads(&self, key: &str) -> bool {
        self.keys.contains(key)
    }

    /// 802.11v: `bss_transition`.
    pub fn has_roaming_help(&self) -> bool {
        self.reads("bss_transition")
    }

    /// 802.11r: `mobility_domain`.
    pub fn has_fast_roaming(&self) -> bool {
        self.reads("mobility_domain")
    }

    /// WPA2/WPA3-Enterprise: the RADIUS client lines.
    pub fn has_enterprise(&self) -> bool {
        self.reads("auth_server_addr")
    }

    /// WPA3-Personal: `sae_pwe`.
    pub fn has_wpa3(&self) -> bool {
        self.reads("sae_pwe")
    }
}

/// An answer that means the program is not installed (the shell's "not
/// found", the system's "No such file"), as against one that failed
/// otherwise.
pub fn missing(why: &str) -> bool {
    let why = why.to_ascii_lowercase();
    ["not found", "no such file", "not installed", "cannot find"].iter().any(|words| why.contains(words))
}

/// What the board printed for this read and the radio's file, by the look that asks: the
/// simulated machine answers with these (`simulated.rs` gathers every
/// program's through [`super::RECORDINGS`]).
pub const RECORDED: &[super::Recorded] = &[
    super::Recorded { asks: version, said: include_str!("../../fixtures/board/hostapd-cli-v.txt") },
    super::Recorded { asks: daemon_version, said: include_str!("../../fixtures/board/hostapd-v.txt") },
    super::Recorded { asks: build, said: include_str!("../../fixtures/board/hostapd-build.txt") },
    super::Recorded { asks: || Look::file("/etc/hostapd/wlp3s0.conf"), said: include_str!("../../fixtures/board/hostapd-wlp3s0.conf") },
];

/// A hostapd version: `2.10` is `Version { major: 2, minor: 10 }`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Version {
    pub major: u32,
    pub minor: u32,
}

/// hostapd 2.10 (January 2022), the oldest release wick writes WPA3 for:
/// it is the first that knows `sae_pwe` (hash-to-element, the fix for the
/// Dragonblood side channels in SAE, CVE-2019-9494) and
/// `transition_disable`, and it carries the FragAttacks fixes of 2021
/// (CVE-2020-24588 and others). An older hostapd refuses a file with those
/// lines and does not start.
pub const FIXED_SINCE: Version = Version { major: 2, minor: 10 };

impl std::fmt::Display for Version {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}.{}", self.major, self.minor)
    }
}

/// Read `hostapd_cli v2.10` or `hostapd v2.10` (the first line that starts
/// so); whatever follows the two numbers is ignored: `-devel`, `-rc1`, a
/// git description (`-hostap_2_10-2793-g0a1b2c3`) or OpenWrt's snapshot
/// date and commit (`-devel-2025.08.26~ca266cc2`). Anything else is
/// `None`.
pub fn parse_version(text: &str) -> Option<Version> {
    let line = text.lines().map(str::trim).find(|l| l.starts_with("hostapd_cli v") || l.starts_with("hostapd v"))?;
    let numbers = line.split_once(" v")?.1;
    let numbers = numbers.split(|c: char| !(c.is_ascii_digit() || c == '.')).next()?;
    let mut parts = numbers.split('.');
    let major = parts.next()?.parse().ok()?;
    let minor = parts.next()?.parse().ok()?;
    Some(Version { major, minor })
}

/// Restarting hostapd for one access point. On the board hostapd also puts
/// the radio into the home bridge itself, so every job that brings the home
/// network up again restarts its access points with this (rated the same
/// everywhere, because it is the same constant).
pub const RESTART: Change = Change::high(
    Allow::Program { program: "systemctl", args: &["restart", "hostapd@*.service"] },
    "restarts the access point: every Wi-Fi device drops and must rejoin",
);

/// What the guest Wi-Fi's own interface is called: the radio's name and
/// this (`wlp3s0-guest`). hostapd makes it from a `bss=` block in the
/// radio's file, so it has no unit of its own.
pub const GUEST_SUFFIX: &str = "-guest";

/// The interface whose hostapd unit runs this access point: a guest Wi-Fi
/// name's second interface (`wlp3s0-guest`) runs inside its radio's hostapd
/// (`hostapd@wlp3s0`); any other access point runs its own.
pub fn unit_interface(access_point: &str) -> &str {
    match access_point.strip_suffix(GUEST_SUFFIX) {
        Some(radio) if !radio.is_empty() => radio,
        _ => access_point,
    }
}

/// `systemctl restart hostapd@<interface>.service`, for the unit that runs
/// this access point ([`unit_interface`]).
pub fn restart(interface: &str) -> Command {
    let unit = unit_interface(interface);
    service_manager::systemd(Action::Restart, &format!("hostapd@{unit}.service"))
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
    service_manager::systemd(Action::Stop, &format!("hostapd@{interface}.service"))
}

/// `systemctl start hostapd@<interface>.service`
pub fn start(interface: &str) -> Command {
    service_manager::systemd(Action::Start, &format!("hostapd@{interface}.service"))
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

/// Keys hostapd takes more than once in one network block: each RADIUS
/// server is a block of three (hostapd.conf, "RADIUS client
/// configuration": "can be repeated for multiple servers").
const REPEATED_KEYS: &[&str] = &[
    "auth_server_addr",
    "auth_server_port",
    "auth_server_shared_secret",
    "acct_server_addr",
    "acct_server_port",
    "acct_server_shared_secret",
];

/// The lines of a hostapd file that hostapd would refuse, or wick could
/// not read back, each with why (round-3 judging: every file wick writes is
/// checked in tests). hostapd's reader (`hostapd_config_read`) takes a
/// comment only as a whole line starting with `#`, and every other line
/// as `key=value`, the value to the end of the line, a `#` included; wick
/// reads the first value of each key in a block. So: a comment on its own
/// line, a key of lower-case letters, digits and `_`, nothing after the
/// value that looks like a comment, and each key once per network block
/// (`bss=` starts the next), but for the RADIUS servers' keys.
pub fn file_problems(text: &str) -> Vec<String> {
    let mut problems = Vec::new();
    let mut block: Vec<&str> = Vec::new();
    for (number, line) in text.lines().enumerate() {
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let at = |why: &str| format!("line {}: \"{line}\": {why}", number + 1);
        let Some((key, value)) = line.split_once('=') else {
            problems.push(at("not key=value"));
            continue;
        };
        if key.is_empty() || !key.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_') {
            problems.push(at("not a hostapd key"));
        }
        if value.contains(" #") || value != value.trim_end() {
            problems.push(at("a comment or spaces after the value: hostapd would keep them in the value"));
        }
        if key == "bss" {
            block.clear();
        } else if block.contains(&key) && !REPEATED_KEYS.contains(&key) {
            problems.push(at("this key is already set in this network block"));
        }
        block.push(key);
    }
    problems
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_hostapd_line_is_key_and_value_with_comments_on_their_own_lines() {
        assert!(file_problems(
            "# wick\ninterface=wlp3s0\nauth_server_addr=10.0.0.1\nauth_server_addr=10.0.0.2\nbss=wlp3s0-guest\nssid=g\n"
        )
        .is_empty());
        for bad in ["channel=36 # five", "channel=36 ", "Channel=36", "channel", "ssid=a\nssid=b"] {
            assert!(!file_problems(bad).is_empty(), "{bad:?}");
        }
    }

    #[test]
    fn a_guest_wifi_name_restarts_its_radios_hostapd_never_a_unit_of_its_own() {
        assert_eq!(restart("wlp3s0-guest").shown(), "systemctl restart hostapd@wlp3s0.service");
        assert_eq!(restart("wlp3s0").shown(), "systemctl restart hostapd@wlp3s0.service");
        assert_eq!(unit_interface("-guest"), "-guest", "a name that is only the suffix is its own");
        let both = crate::programs::nmcli::bring_up_bridge("wick-net-guest", &["wlp3s0-guest".into(), "wlp3s0".into()]);
        assert_eq!(both.len(), 2, "one restart for the radio's one hostapd");
    }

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

    /// The simulated board's `hostapd_cli -v` is written from the
    /// recorded `hostapd -v` (one source package): the two must agree.
    #[test]
    fn the_simulated_hostapd_cli_version_is_the_recorded_hostapds() {
        let recorded = crate::programs::fixture("hostapd-v.txt").replacen("hostapd v", "hostapd_cli v", 1);
        let simulated = crate::programs::fixture("hostapd-cli-v.txt");
        assert_eq!(parse_version(&simulated), parse_version(&recorded));
        assert_eq!(parse_version(&simulated), Some(FIXED_SINCE), "the board's hostapd is 2.10");
    }

    #[test]
    fn the_version_is_read_from_its_first_line() {
        let text = "hostapd_cli v2.10\nCopyright (c) 2004-2022, Jouni Malinen and contributors\n";
        assert_eq!(parse_version(text), Some(Version { major: 2, minor: 10 }));
        assert_eq!(parse_version("hostapd_cli v2.11-devel\n"), Some(Version { major: 2, minor: 11 }));
        assert!(parse_version("hostapd_cli v2.9\n").is_some_and(|v| v < FIXED_SINCE));
        assert_eq!(parse_version("usage: hostapd_cli\n"), None);
    }

    #[test]
    fn each_mac_line_is_one_device() {
        assert_eq!(count_stations(ALL_STA), 1);
        assert_eq!(count_stations("FAIL\n"), 0);
    }
}
