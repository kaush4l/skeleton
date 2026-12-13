//! The init scripts kept in `init/` for OpenWrt (procd) and DD-WRT, and the
//! systemd units they mirror (`server/systemd/`).
//!
//! No script is run: each is only read by `sh -n` (parse, do nothing), and by
//! shellcheck when it is installed (WICK_REQUIRE_SHELLCHECK=1 makes a missing
//! shellcheck a failure). What a script does on a router is
//! untried until the owner runs it there (docs/dropin/dd-wrt.md, 6.6).

use std::path::{Path, PathBuf};
use std::process::Command;

/// Every script: (file under `init/`, the unit in `server/systemd/` it mirrors).
const SCRIPTS: &[(&str, &str)] = &[
    ("openwrt/wick-helper", "wick-helper.service"),
    ("openwrt/wickd", "wickd.service"),
    ("openwrt/wick-apply-kept", "wick-apply-kept.service"),
    ("openwrt/wick-apply-kept-network", "wick-apply-kept-network.service"),
    ("openwrt/hotplug-iface-wick-apply-kept-network", "wick-apply-kept-network.service"),
    ("dd-wrt/wick-helper.startup", "wick-helper.service"),
    ("dd-wrt/wickd.startup", "wickd.service"),
    ("dd-wrt/wick-apply-kept.firewall", "wick-apply-kept.service"),
    ("dd-wrt/wick-apply-kept-network.wanup", "wick-apply-kept-network.service"),
];

fn repo() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("..")
}

fn script(name: &str) -> String {
    let path = repo().join("init").join(name);
    std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

#[test]
fn every_script_is_listed_and_every_listed_script_is_there() {
    let mut on_disk = Vec::new();
    for folder in ["openwrt", "dd-wrt"] {
        for entry in std::fs::read_dir(repo().join("init").join(folder)).unwrap_or_else(|e| panic!("init folder: {e}")) {
            on_disk.push(format!("{folder}/{}", entry.unwrap_or_else(|e| panic!("entry: {e}")).file_name().to_string_lossy()));
        }
    }
    on_disk.sort();
    let mut listed: Vec<String> = SCRIPTS.iter().map(|(name, _)| name.to_string()).collect();
    listed.sort();
    assert_eq!(on_disk, listed, "a script in init/ not in SCRIPTS (or the other way round)");
}

#[test]
fn every_script_parses_under_sh() {
    for (name, _) in SCRIPTS {
        let path = repo().join("init").join(name);
        let out = Command::new("sh").arg("-n").arg(&path).output().unwrap_or_else(|e| panic!("sh runs: {e}"));
        assert!(out.status.success(), "sh -n {name}: {}", String::from_utf8_lossy(&out.stderr));
    }
}

#[test]
fn every_script_passes_shellcheck_when_it_is_installed() {
    let Ok(probe) = Command::new("shellcheck").arg("--version").output() else {
        assert!(
            std::env::var("WICK_REQUIRE_SHELLCHECK").as_deref() != Ok("1"),
            "shellcheck is not installed and WICK_REQUIRE_SHELLCHECK=1"
        );
        eprintln!("shellcheck is not installed: the scripts were parsed with sh -n only");
        return;
    };
    assert!(probe.status.success());
    for (name, _) in SCRIPTS {
        let path = repo().join("init").join(name);
        let out = Command::new("shellcheck").args(["-s", "sh"]).arg(&path).output().unwrap_or_else(|e| panic!("shellcheck runs: {e}"));
        assert!(out.status.success(), "shellcheck {name}:\n{}", String::from_utf8_lossy(&out.stdout));
    }
}

#[test]
fn every_script_names_the_unit_it_mirrors_and_that_unit_is_there() {
    for (name, unit) in SCRIPTS {
        assert!(script(name).contains(&format!("server/systemd/{unit}")), "{name} does not say it mirrors {unit}");
        assert!(repo().join("server/systemd").join(unit).exists(), "{unit} is not in server/systemd");
    }
}

/// The words after `word` on the unit's `ExecStart=` line.
fn word_after(unit: &str, word: &str) -> String {
    let text = std::fs::read_to_string(repo().join("server/systemd").join(unit)).unwrap_or_else(|e| panic!("unit: {e}"));
    let line = text.lines().find(|l| l.starts_with("ExecStart=")).unwrap_or_else(|| panic!("ExecStart"));
    let mut words = line.split_whitespace().skip_while(|w| *w != word);
    words.nth(1).unwrap_or_else(|| panic!("{unit}: nothing after {word}")).to_string()
}

#[test]
fn the_boot_stage_scripts_run_the_same_stage_as_their_unit() {
    // The hotplug hook only calls the stage's init script; it names no stage itself.
    for (name, unit) in SCRIPTS.iter().filter(|(name, unit)| unit.starts_with("wick-apply-kept") && !name.contains("hotplug")) {
        let stage = word_after(unit, "--stage");
        assert!(script(name).contains(&format!("--stage {stage} ")), "{name} does not run stage {stage}");
    }
}

#[test]
fn the_helper_and_wickd_scripts_use_the_units_sockets_and_folders() {
    let helper_socket = word_after("wick-helper.service", "--socket");
    let state = word_after("wick-helper.service", "--state");
    for name in ["openwrt/wick-helper", "dd-wrt/wick-helper.startup"] {
        let text = script(name);
        assert!(text.contains("--group wick"), "{name}: the socket's group");
        assert!(text.contains(&state), "{name}: the helper's state folder {state}");
        assert!(text.contains("/run/wick") && helper_socket.starts_with("/run/wick/"), "{name}: the socket folder");
    }
    let settings = word_after("wickd.service", "--settings");
    for name in ["openwrt/wickd", "dd-wrt/wickd.startup"] {
        let text = script(name);
        assert!(text.contains(&settings), "{name}: the settings folder {settings}");
        assert!(text.contains("--helper"), "{name}: the helper's socket is handed to wickd");
    }
}

#[test]
fn the_openwrt_daemons_are_procd_instances_that_respawn() {
    for name in ["openwrt/wick-helper", "openwrt/wickd"] {
        let text = script(name);
        for needed in ["USE_PROCD=1", "procd_open_instance", "procd_set_param respawn", "procd_close_instance"] {
            assert!(text.contains(needed), "{name} lacks {needed}");
        }
    }
}

/// The number after `KEY=` at the start of a line.
fn number(name: &str, key: &str) -> u32 {
    let text = script(name);
    let line = text.lines().find(|l| l.starts_with(&format!("{key}="))).unwrap_or_else(|| panic!("{name}: no {key}="));
    line[key.len() + 1..].trim().parse().unwrap_or_else(|e| panic!("{name}: {key}: {e}"))
}

#[test]
fn the_openwrt_boot_order_is_the_units_order() {
    let helper = number("openwrt/wick-helper", "START");
    let first = number("openwrt/wick-apply-kept", "START");
    let second = number("openwrt/wick-apply-kept-network", "START");
    let wickd = number("openwrt/wickd", "START");
    // The helper, then the firewall guard's stage (before the network script's 20), then the
    // network stage, then wickd.
    assert!(helper < first && first < 20 && 20 < second && second < wickd, "START: {helper} {first} {second} {wickd}");
}

#[test]
fn wickd_stops_before_the_helper_so_its_drain_ends_first() {
    // On OpenWrt a lower STOP runs first.
    let wickd = number("openwrt/wickd", "STOP");
    let helper = number("openwrt/wick-helper", "STOP");
    assert!(wickd < helper, "wickd STOP {wickd} must be below the helper's {helper}");
    assert!(script("openwrt/wickd").contains("term_timeout 75"), "wickd's drain is the unit's 75 seconds");
    assert!(script("dd-wrt/wickd.startup").contains("STOP_WAIT=75"));
}

#[test]
fn what_faces_the_network_runs_with_the_units_umask() {
    let unit = std::fs::read_to_string(repo().join("server/systemd/wickd.service")).unwrap_or_else(|e| panic!("unit: {e}"));
    assert!(unit.contains("UMask=0077"), "the unit's umask moved: change the scripts with it");
    for name in [
        "openwrt/wickd",
        "openwrt/wick-apply-kept",
        "openwrt/wick-apply-kept-network",
        "dd-wrt/wickd.startup",
        "dd-wrt/wick-apply-kept.firewall",
        "dd-wrt/wick-apply-kept-network.wanup",
    ] {
        assert!(script(name).contains("umask 077"), "{name}: no umask 077 before the program runs as wick");
    }
}

#[test]
fn no_script_sends_the_owner_to_the_systemd_only_installer() {
    for (name, _) in SCRIPTS {
        assert!(!script(name).contains("wickd install"), "{name} names `wickd install`, which only knows systemd (docs/install.md)");
    }
}

#[test]
fn the_helper_makes_wicks_folders_owned_by_wick_and_closed() {
    for name in ["openwrt/wick-helper", "dd-wrt/wick-helper.startup"] {
        let text = script(name);
        assert!(
            text.contains("chown wick:wick") && text.contains("chmod 0700"),
            "{name}: owner and mode of the settings and state folders"
        );
        assert!(text.contains("/var/lib/wick"), "{name}: /var/lib/wick is memory and has to be made at every boot");
    }
}

#[test]
fn the_dd_wrt_stages_wait_for_the_helper_in_the_background_for_long() {
    for name in ["dd-wrt/wick-apply-kept.firewall", "dd-wrt/wick-apply-kept-network.wanup"] {
        let text = script(name);
        let long = text.lines().find(|l| l.starts_with("WAIT_LONG=")).unwrap_or_else(|| panic!("{name}: WAIT_LONG"));
        let seconds: u32 = long["WAIT_LONG=".len()..].trim().parse().unwrap_or_else(|e| panic!("{name}: {e}"));
        assert!(seconds >= 120, "{name}: waits only {seconds} seconds for the helper");
        assert!(text.contains(") >/dev/null 2>&1 &"), "{name}: the wait is not in the background");
    }
}

#[test]
fn the_dd_wrt_helper_gives_up_loudly_on_a_broken_program() {
    for name in ["dd-wrt/wick-helper.startup", "dd-wrt/wickd.startup"] {
        let text = script(name);
        assert!(text.contains("GIVE_UP=") && text.contains(": giving up"), "{name}: the restart loop never stops");
        assert!(text.contains("rm -f \"$CHILD_PID\""), "{name}: the process id is not cleared after the program ends");
        assert!(text.contains("failed:"), "{name}: status does not say it failed");
    }
}
