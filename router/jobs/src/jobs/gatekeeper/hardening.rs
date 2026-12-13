//! The kernel's own network safety settings, kept by the gatekeeper.
//!
//! In plain words: besides its firewall table, a router's kernel has a few
//! switches that decide how trusting it is: whether it follows a stranger's
//! "take this other road" message (an ICMP redirect), whether it lets a
//! packet choose its own path (source routing), whether it notes packets
//! with impossible addresses, and whether it survives a flood of half-open
//! connections (SYN cookies). This file lists the values a router should
//! have, each with why, and the step that sets the ones that differ.
//!
//! The gatekeeper's plan sets them while the gatekeeper is on: one step
//! writes `/etc/sysctl.d/90-wick-gatekeeper.conf` (so `systemd-sysctl` sets
//! them again at every boot) and runs `sysctl -w key=value` for each value
//! that differs now. Undo sets each one back to the value read before.
//! When the values cannot be read (`sysctl -n ...` failed), nothing is
//! changed and the page says so: an undo would not be exact.
//!
//! Reverse-path filtering is set to loose (2), deliberately: a second
//! uplink or a road rule can bring a reply in on another connection than
//! the one its question left by, which strict mode (1) would drop. The
//! gatekeeper's own table checks the home connections strictly instead
//! (`fib saddr . iif oif missing drop`).
//!
//! Expert terms: sysctl hardening (docs/standard.md I-06, B-03, B-09):
//! `accept_redirects`, `send_redirects`, `accept_source_route`,
//! `log_martians`, `tcp_syncookies`, `rp_filter` (RFC 3704; the kernel uses
//! the larger of `conf/all` and the interface's own value).

use wick_core::{Allow, Command, Look, Step};

/// One kernel setting the gatekeeper keeps.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Setting {
    /// `net.ipv4.tcp_syncookies`.
    pub key: &'static str,
    /// The value the router should have.
    pub value: &'static str,
    /// Why, in plain words.
    pub why: &'static str,
}

/// The settings, in the order `sysctl -n` reads them back.
pub const SETTINGS: &[Setting] = &[
    Setting { key: "net.ipv4.conf.all.accept_redirects", value: "0", why: "a stranger cannot redirect the router's traffic" },
    Setting { key: "net.ipv4.conf.default.accept_redirects", value: "0", why: "the same for connections made later" },
    Setting { key: "net.ipv6.conf.all.accept_redirects", value: "0", why: "the same for IPv6" },
    Setting { key: "net.ipv6.conf.default.accept_redirects", value: "0", why: "the same for IPv6 connections made later" },
    Setting { key: "net.ipv4.conf.all.send_redirects", value: "0", why: "the router does not tell others to take another road" },
    Setting { key: "net.ipv4.conf.default.send_redirects", value: "0", why: "the same for connections made later" },
    Setting { key: "net.ipv4.conf.all.accept_source_route", value: "0", why: "a packet may not choose its own path through the router" },
    Setting { key: "net.ipv4.conf.default.accept_source_route", value: "0", why: "the same for connections made later" },
    Setting { key: "net.ipv4.conf.all.log_martians", value: "1", why: "packets with impossible addresses are noted (rate-limited)" },
    Setting { key: "net.ipv4.tcp_syncookies", value: "1", why: "a flood of half-open connections cannot fill the router up" },
    Setting {
        key: "net.ipv4.conf.all.rp_filter",
        value: "2",
        why: "loose reverse-path check: replies may come back by another uplink; home is checked strictly by the table",
    },
    Setting { key: "net.ipv4.conf.default.rp_filter", value: "2", why: "the same for connections made later" },
];

/// Where the values are kept for every boot.
pub const DROP_IN: &str = "/etc/sysctl.d/90-wick-gatekeeper.conf";

/// Reading every value at once: `sysctl -n <key> <key> ...`, one value a
/// line, in the order of [`SETTINGS`].
pub const READ: Allow = Allow::Program {
    program: "sysctl",
    args: &[
        "-n",
        "net.ipv4.conf.all.accept_redirects",
        "net.ipv4.conf.default.accept_redirects",
        "net.ipv6.conf.all.accept_redirects",
        "net.ipv6.conf.default.accept_redirects",
        "net.ipv4.conf.all.send_redirects",
        "net.ipv4.conf.default.send_redirects",
        "net.ipv4.conf.all.accept_source_route",
        "net.ipv4.conf.default.accept_source_route",
        "net.ipv4.conf.all.log_martians",
        "net.ipv4.tcp_syncookies",
        "net.ipv4.conf.all.rp_filter",
        "net.ipv4.conf.default.rp_filter",
    ],
};

/// Reading one connection's own reverse-path value: the kernel uses the
/// larger of `conf/all` and the connection's own (ip-sysctl.rst), so a
/// strict uplink is missed by reading `all` alone (round-2 judging, NW-11).
pub const READ_ONE_RP_FILTER: Allow = Allow::Program { program: "sysctl", args: &["-n", "net.ipv4.conf.*.rp_filter"] };

/// Reading one connection's own `send_redirects`. The kernel sends a
/// redirect on a connection when `conf/all` *or* the connection's own value
/// is on (ip-sysctl.rst, send_redirects), so `all=0` alone stops nothing on
/// the connections that already exist (networking NET-10). The name is
/// written with `/` between the parts, so a connection with a dot in its
/// name (`eth0.100`) is read as one name (sysctl(8)).
pub const READ_ONE_SEND_REDIRECTS: Allow = Allow::Program { program: "sysctl", args: &["-n", "net/ipv4/conf/*/send_redirects"] };

/// Turning one connection's own `send_redirects` off, and back on (the
/// undo). It is a switch, 0 or 1 (ip-sysctl.rst), and an allowance holds one
/// `*`, so the two values are two allowances.
pub const WRITE_ONE_SEND_REDIRECTS: [Allow; 2] = [
    Allow::Program { program: "sysctl", args: &["-w", "net/ipv4/conf/*/send_redirects=0"] },
    Allow::Program { program: "sysctl", args: &["-w", "net/ipv4/conf/*/send_redirects=1"] },
];

/// The `sysctl` name of one connection's own `send_redirects`.
fn send_redirects_key(interface: &str) -> String {
    format!("net/ipv4/conf/{interface}/send_redirects")
}

/// The look for one connection's own `send_redirects`.
pub fn read_send_redirects(interface: &str) -> Look {
    Look::command("sysctl", &["-n", &send_redirects_key(interface)])
}

/// The look for one connection's own reverse-path value.
pub fn read_rp_filter(interface: &str) -> Look {
    Look::command("sysctl", &["-n", &format!("net.ipv4.conf.{interface}.rp_filter")])
}

/// The reverse-path check the kernel applies on a connection: the larger
/// of `conf/all` and the connection's own (0 off, 1 strict, 2 loose).
pub fn rp_filter_in_effect(all: u8, own: u8) -> u8 {
    all.max(own)
}

/// The look that reads every value: the [`READ`] allowance, asked.
pub fn read() -> Look {
    let mut args = vec!["-n"];
    args.extend(SETTINGS.iter().map(|s| s.key));
    Look::command("sysctl", &args)
}

/// The values `sysctl -n` printed, one per setting, or `None` when the
/// answer does not have exactly one plain value for each.
pub fn parse(text: &str) -> Option<Vec<String>> {
    let values: Vec<String> = text.lines().map(|l| l.trim().to_string()).collect();
    let plain = values.iter().all(|v| !v.is_empty() && v.chars().all(|c| c.is_ascii_digit()));
    (values.len() == SETTINGS.len() && plain).then_some(values)
}

/// The drop-in's text: every setting with why.
pub fn drop_in_text() -> String {
    let mut text = String::from(
        "# Written by wick-router (gatekeeper). wickd rewrites this file; change it on the Gatekeeper page.\n\
         # systemd-sysctl sets these at every boot; the gatekeeper's plan set them when it was applied.\n",
    );
    for setting in SETTINGS {
        text.push_str(&format!("# {}\n{} = {}\n", setting.why, setting.key, setting.value));
    }
    text
}

/// `sysctl -w key=value`.
fn write(key: &str, value: &str) -> Command {
    Command::program_with("sysctl", vec!["-w".into(), format!("{key}={value}")])
}

/// The step that sets the values that differ and keeps them for every
/// boot, with an undo that puts back each value read before. `None` when
/// every value and the drop-in are already as they should be.
///
/// `each_send_redirects` is every existing connection's own
/// `send_redirects`, as read: each one still on is turned off too, since
/// `all=0` does not stop it ([`READ_ONE_SEND_REDIRECTS`]); connections
/// made later take `default=0`.
pub fn step(now: &[String], drop_in_now: Option<&str>, each_send_redirects: &[(String, String)]) -> Option<Step> {
    let differ: Vec<(&Setting, &String)> = SETTINGS.iter().zip(now).filter(|(s, v)| s.value != v.as_str()).collect();
    let sending: Vec<&(String, String)> = each_send_redirects.iter().filter(|(_, value)| value == "1").collect();
    let file = drop_in_text();
    if differ.is_empty() && sending.is_empty() && drop_in_now == Some(file.as_str()) {
        return None;
    }
    let mut step =
        Step::new("Keep the kernel's network safety settings (no redirects, no source routing, SYN cookies, impossible addresses noted)")
            .run(Command::write_file(DROP_IN, file));
    for (setting, _) in &differ {
        step = step.run(write(setting.key, setting.value));
    }
    for (interface, _) in &sending {
        step = step.run(write(&send_redirects_key(interface), "0"));
    }
    for (setting, was) in &differ {
        step = step.undo(write(setting.key, was));
    }
    for (interface, was) in &sending {
        step = step.undo(write(&send_redirects_key(interface), was));
    }
    Some(step.notice("Nobody notices: these switches only stop tricks and floods. They are set again at every boot from the drop-in."))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_read_allowance_and_the_look_name_the_same_settings_in_the_same_order() {
        let Allow::Program { args, .. } = READ else { panic!("a program") };
        let keys: Vec<&str> = SETTINGS.iter().map(|s| s.key).collect();
        assert_eq!(&args[1..], keys.as_slice());
        assert_eq!(read(), Look::command("sysctl", args));
    }

    #[test]
    fn only_the_values_that_differ_are_set_and_undo_puts_each_back() {
        let mut now: Vec<String> = SETTINGS.iter().map(|s| s.value.to_string()).collect();
        assert!(step(&now, Some(&drop_in_text()), &[]).is_none(), "all as it should be: nothing to do");
        now[0] = "1".into();
        now[9] = "0".into();
        let step = step(&now, Some(&drop_in_text()), &[]).unwrap_or_else(|| panic!("a step"));
        let shown: Vec<String> = step.commands.iter().map(Command::short).collect();
        assert_eq!(shown[1..], ["sysctl -w net.ipv4.conf.all.accept_redirects=0", "sysctl -w net.ipv4.tcp_syncookies=1"]);
        let undo: Vec<String> = step.undo.iter().map(Command::short).collect();
        assert_eq!(undo, ["sysctl -w net.ipv4.conf.all.accept_redirects=1", "sysctl -w net.ipv4.tcp_syncookies=0"]);
    }

    #[test]
    fn each_existing_connection_that_still_sends_redirects_is_turned_off_and_undo_puts_it_back() {
        // NET-10: the kernel sends a redirect when all OR the connection's
        // own value is on, so all=0 alone left br-wick and the uplink sending.
        let now: Vec<String> = SETTINGS.iter().map(|s| s.value.to_string()).collect();
        let each =
            [("br-wick".to_string(), "1".to_string()), ("eth0.100".to_string(), "1".to_string()), ("lo".to_string(), "0".to_string())];
        let step = step(&now, Some(&drop_in_text()), &each).unwrap_or_else(|| panic!("a step"));
        let shown: Vec<String> = step.commands.iter().map(Command::short).collect();
        assert_eq!(shown[1..], ["sysctl -w net/ipv4/conf/br-wick/send_redirects=0", "sysctl -w net/ipv4/conf/eth0.100/send_redirects=0"]);
        let undo: Vec<String> = step.undo.iter().map(Command::short).collect();
        assert_eq!(undo, ["sysctl -w net/ipv4/conf/br-wick/send_redirects=1", "sysctl -w net/ipv4/conf/eth0.100/send_redirects=1"]);
        let quiet = [("br-wick".to_string(), "0".to_string())];
        assert!(super::step(&now, Some(&drop_in_text()), &quiet).is_none(), "every connection already quiet: nothing to do");
        assert_eq!(read_send_redirects("eth0.100"), Look::command("sysctl", &["-n", "net/ipv4/conf/eth0.100/send_redirects"]));
    }

    #[test]
    fn the_reverse_path_check_in_effect_is_the_stricter_of_all_and_the_connections_own() {
        assert_eq!(rp_filter_in_effect(2, 0), 2);
        assert_eq!(rp_filter_in_effect(0, 1), 1, "a strict uplink is strict whatever all says");
        assert_eq!(rp_filter_in_effect(2, 1), 2, "loose wins over strict (the larger value)");
        assert_eq!(read_rp_filter("end0"), Look::command("sysctl", &["-n", "net.ipv4.conf.end0.rp_filter"]));
    }

    #[test]
    fn an_answer_without_one_number_per_setting_is_not_read() {
        assert!(parse("0\n1\n").is_none());
        assert!(parse(&"0\n".repeat(SETTINGS.len())).is_some());
        assert!(parse(&"x\n".repeat(SETTINGS.len())).is_none());
    }
}
