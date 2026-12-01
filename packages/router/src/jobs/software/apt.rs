//! The apt way of keeping the software up to date: Ubuntu's own packages.
//!
//! apt fetches lists of versions from Ubuntu's package servers, checks each
//! list's signature against the server's key (`Signed-By`), and installs
//! packages whose checksums match the signed list. That is the whole update
//! channel: this way adds no other source and no other check.
//!
//! What it reads (none of it needs root):
//!
//! - `apt list --upgradable`: what has a newer version waiting;
//! - `/etc/apt/apt.conf.d/20auto-upgrades`: whether Ubuntu refreshes the
//!   lists and installs security fixes by itself every day;
//! - `systemctl is-active unattended-upgrades.service`: whether that service
//!   runs;
//! - `systemctl is-active wick-software-upgrade.service` and
//!   `wick-software-refresh.service`: whether an upgrade or a check started
//!   from this page is still running;
//! - `stat --format=%Y /var/lib/apt/lists`: when the lists last changed;
//! - `/etc/apt/sources.list.d/ubuntu.sources`: the servers and their keys.
//!
//! What Apply does. Both changes run **in the background**, as a transient
//! systemd unit (`systemd-run --no-block`), because wickd stops any program
//! that runs longer than its time limit (20 s by default), and stopping dpkg
//! half way through an upgrade would leave packages half installed:
//!
//! - a check: `systemd-run --unit=wick-software-refresh ... apt-get update`
//!   (low impact: it downloads lists and installs nothing);
//! - an upgrade: `systemd-run --unit=wick-software-upgrade ... apt-get
//!   install --only-upgrade -y <package>...` with dpkg told to keep the
//!   router's own edited configuration files (`--force-confold`) and to
//!   ask nothing (`DEBIAN_FRONTEND=noninteractive`). `--only-upgrade` never
//!   installs a package that is not there yet. High impact: programs are
//!   replaced and may restart.
//!
//! Undo: none. wickd cannot put an older version back (apt keeps the old
//! package files in `/var/cache/apt/archives`, and a person can reinstall
//! one by hand); every upgrade step says so in its notice. The page and the
//! journal show when the background unit has finished; its own log is in
//! `journalctl -u wick-software-upgrade`.

use wick_core::{Allow, Answer, Answers, Change, Command, Look, Need, Plan, Problem, Step, Thing, Way, WayAbout};

use super::{to_upgrade, Seen, Settings, Software};
use crate::programs::apt;

/// The background unit an upgrade runs in.
const UPGRADE_UNIT: &str = "wick-software-upgrade";

/// The background unit a check for new versions runs in.
const REFRESH_UNIT: &str = "wick-software-refresh";

/// The folder apt keeps its downloaded lists in.
const LISTS: &str = "/var/lib/apt/lists";

/// Fixed words before the package names of an upgrade (see the file header).
const UPGRADE_WORDS: &[&str] = &[
    "--unit=wick-software-upgrade",
    "--collect",
    "--no-block",
    "--setenv=DEBIAN_FRONTEND=noninteractive",
    "apt-get",
    "-o",
    "Dpkg::Options::=--force-confdef",
    "-o",
    "Dpkg::Options::=--force-confold",
    "install",
    "--only-upgrade",
    "-y",
];

/// The whole check for new versions.
const REFRESH_WORDS: &[&str] = &["--unit=wick-software-refresh", "--collect", "--no-block", "apt-get", "update"];

/// Packages whose upgrade restarts something people notice: Debian
/// maintainer scripts usually restart a package's own service when it is
/// upgraded (`dh_installsystemd`), and Ubuntu 24.04's needrestart restarts
/// services that use an upgraded library. Matched by name, or by name prefix
/// when it ends in `-`.
const NOTICEABLE: &[(&str, &str)] = &[
    ("network-manager", "NetworkManager may restart: the home network and the uplink can drop for a few seconds"),
    ("hostapd", "the access point may restart: Wi-Fi devices can drop for a few seconds"),
    ("dnsmasq-base", "the address pool uses the new version from its next restart"),
    ("openssh-server", "the SSH server may restart; SSH sessions already open stay up"),
    ("tailscale", "Tailscale may restart: the tunnel can drop for a few seconds"),
    ("systemd", "systemd re-executes itself; services keep running"),
    ("libc6", "many services may be restarted to use the new C library"),
    ("linux-image-", "a new kernel is used only after the router restarts"),
];

pub const WAY: WayAbout = WayAbout {
    job: "software",
    id: "apt",
    title: "Ubuntu packages (apt)",
    trade_off: "Ubuntu's own signed channel, with nothing extra to install; an upgrade cannot be undone by wickd, and a program being replaced may restart.",
    reads: &[
        apt::READ_UPGRADABLE,
        apt::READ_AUTO_UPGRADES,
        apt::READ_SOURCES,
        Allow::Program { program: "systemctl", args: &["is-active", "unattended-upgrades.service"] },
        Allow::Program { program: "systemctl", args: &["is-active", "wick-software-*.service"] },
        Allow::Program { program: "stat", args: &["--format=%Y", LISTS] },
    ],
    changes: &[
        Change::high(
            Allow::Program { program: "systemd-run", args: &[
                "--unit=wick-software-upgrade",
                "--collect",
                "--no-block",
                "--setenv=DEBIAN_FRONTEND=noninteractive",
                "apt-get",
                "-o",
                "Dpkg::Options::=--force-confdef",
                "-o",
                "Dpkg::Options::=--force-confold",
                "install",
                "--only-upgrade",
                "-y",
                "…",
            ] },
            "replaces programs with newer versions in the background; a program being replaced may restart, and wickd cannot put the old version back",
        ),
        Change::low(
            Allow::Program { program: "systemd-run", args: REFRESH_WORDS },
            "downloads the newest lists of versions from Ubuntu's servers in the background; installs nothing",
        ),
    ],
    needs: &[
        Need { thing: Thing::Program("apt-get"), why: "installs the new versions", install: "apt is part of Ubuntu (apt install apt)" },
        Need { thing: Thing::Program("systemd-run"), why: "runs an upgrade in the background, past wickd's time limit", install: "apt install systemd" },
        Need { thing: Thing::Program("systemctl"), why: "says whether a background upgrade is still running", install: "apt install systemd" },
    ],
    source: file!(),
};

pub struct Apt;

fn unit_state(unit: &str) -> Look {
    Look::command("systemctl", &["is-active", &format!("{unit}.service")])
}

fn lists_changed() -> Look {
    Look::command("stat", &["--format=%Y", LISTS])
}

/// Is a unit running? `systemctl is-active` prints one word; it exits 3
/// (which the machine reports as a failure) when the unit is not running,
/// which is a plain "no". Any other failure is "cannot tell".
fn running(answer: Option<&Answer>) -> Option<bool> {
    match answer? {
        Answer::Text(text) => {
            let word = text.lines().map(str::trim).find(|l| !l.is_empty() && !l.starts_with('#'))?;
            Some(matches!(word, "active" | "activating" | "reloading" | "deactivating"))
        }
        Answer::Failed(why) if why.contains("(exit 3)") => Some(false),
        _ => None,
    }
}

impl Way<Software> for Apt {
    type Own = ();
    type Facts = ();

    fn about(&self) -> WayAbout {
        WAY
    }

    fn looks(&self, _settings: &Settings, _own: &(), _seen: &Seen, _facts: &()) -> Vec<Look> {
        vec![
            apt::upgradable(),
            Look::file(apt::AUTO_UPGRADES),
            unit_state("unattended-upgrades"),
            unit_state(UPGRADE_UNIT),
            unit_state(REFRESH_UNIT),
            lists_changed(),
            Look::file(apt::UBUNTU_SOURCES),
        ]
    }

    fn see(&self, _settings: &Settings, _own: &(), answers: &Answers) -> (Seen, ()) {
        let mut seen = Seen {
            source: "apt list --upgradable, Ubuntu's automatic-update settings and its list of package servers".into(),
            ..Seen::default()
        };
        match answers.get(&apt::upgradable()) {
            Some(Answer::Text(text)) => match apt::parse_upgradable(text) {
                Ok(packages) => seen.upgradable = Some(packages),
                Err(why) => seen.notes.push(why),
            },
            Some(Answer::Failed(why)) => seen.notes.push(format!("The waiting updates could not be read: {why}")),
            _ => {}
        }
        match answers.get(&Look::file(apt::AUTO_UPGRADES)) {
            Some(Answer::Text(text)) => {
                let settings = apt::parse_settings(text);
                let on = |name: &str| Some(settings.get(name).is_some_and(|v| apt::switched_on(v)));
                seen.lists_daily = on("APT::Periodic::Update-Package-Lists");
                seen.security_by_itself = on("APT::Periodic::Unattended-Upgrade");
            }
            Some(Answer::NoSuchFile) => {
                seen.lists_daily = Some(false);
                seen.security_by_itself = Some(false);
            }
            Some(Answer::Failed(why)) => seen.notes.push(format!("The automatic-update settings could not be read: {why}")),
            None => {}
        }
        seen.automatic_running = running(answers.get(&unit_state("unattended-upgrades")));
        seen.upgrade_running = running(answers.get(&unit_state(UPGRADE_UNIT)));
        seen.refresh_running = running(answers.get(&unit_state(REFRESH_UNIT)));
        seen.lists_changed = answers
            .text(&lists_changed())
            .and_then(|t| t.lines().map(str::trim).filter(|l| !l.starts_with('#')).find_map(|l| l.parse().ok()));
        match answers.get(&Look::file(apt::UBUNTU_SOURCES)) {
            Some(Answer::Text(text)) => seen.sources = apt::parse_sources(text),
            Some(Answer::Failed(why)) => seen.notes.push(format!("The list of package servers could not be read: {why}")),
            _ => {}
        }
        (seen, ())
    }

    fn in_use(&self, seen: &Seen, _facts: &()) -> bool {
        seen.upgradable.is_some()
    }

    fn check(&self, _old: &Settings, new: &Settings, _own: &(), seen: &Seen, _facts: &()) -> Vec<Problem> {
        // apt installs only what its signed lists vouch for, unless a
        // source turns that check off (`Trusted: yes`): then an upgrade
        // could install anything that server sends (standard M-06).
        let upgrading = new.upgrade_all || !new.upgrade.is_empty();
        match seen.sources.iter().find(|s| s.trusted && s.enabled) {
            Some(unchecked) if upgrading => vec![Problem::general(format!(
                "The package server {} is marked \"Trusted: yes\" in {}, so apt would not check its signatures. Remove that line before upgrading from this page.",
                unchecked.uris,
                apt::UBUNTU_SOURCES
            ))],
            _ => Vec::new(),
        }
    }

    fn plan(&self, _old: &Settings, new: &Settings, _own: &(), seen: &Seen, _facts: &()) -> Plan {
        let mut steps = Vec::new();
        if new.refresh {
            steps.push(
                Step::new("Check Ubuntu's servers for newer versions, in the background (apt-get update)")
                    .run(Command::program("systemd-run", REFRESH_WORDS))
                    .notice("It runs for a minute or so in the background. Nothing is installed. Reload this page afterwards to see what is waiting."),
            );
        }
        let names = to_upgrade(new, seen);
        if !names.is_empty() {
            let mut args: Vec<String> = UPGRADE_WORDS.iter().map(|w| w.to_string()).collect();
            args.extend(names.iter().map(|n| n.to_string()));
            let shown: Vec<&str> = names.iter().map(|n| n.as_str()).collect();
            let mut notice = vec![format!(
                "This cannot be undone by wickd: Keep, Undo and the end of the keep window do nothing to an upgrade. The old package files stay in /var/cache/apt/archives. It runs in the background; its log is in journalctl -u {UPGRADE_UNIT}."
            )];
            notice.extend(names.iter().filter_map(|n| noticeable(n.as_str())).map(|(name, says)| format!("{name}: {says}.")));
            steps.push(
                Step::new(format!("Upgrade {} package(s) in the background: {}", names.len(), shown.join(", ")))
                    .run(Command::program_with("systemd-run", args))
                    .notice(notice.join(" ")),
            );
        }
        Plan::new(steps)
    }
}

/// What people may notice when this package is upgraded, if anything.
fn noticeable(name: &str) -> Option<(&str, &'static str)> {
    let found = NOTICEABLE.iter().find(|(known, _)| match known.strip_suffix('-') {
        Some(prefix) => name.starts_with(&format!("{prefix}-")),
        None => name == *known,
    });
    found.map(|(_, says)| (name, *says))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::concept::Concept;
    use crate::machine::Machine;
    use crate::simulated::Simulated;
    use wick_core::{Impact, Proposal};

    fn adopted() -> Concept {
        let board = Simulated::new();
        let mut concept = super::super::concept();
        concept.probe(&|thing| board.has(thing));
        concept.adopt(&mut |way, look| board.look(way, look));
        concept.look(&mut |way, look| board.look(way, look));
        concept
    }

    /// The simulated board, except that answers to these looks are given
    /// by hand (synthetic).
    fn with(changed: Vec<(Look, Answer)>) -> Concept {
        let board = Simulated::new();
        let mut concept = super::super::concept();
        concept.probe(&|thing| board.has(thing));
        let mut answer = |way: &WayAbout, look: &Look| match changed.iter().find(|(l, _)| l == look) {
            Some((_, answer)) => answer.clone(),
            None => board.look(way, look),
        };
        concept.adopt(&mut answer);
        concept.look(&mut answer);
        concept
    }

    fn propose(concept: &Concept, typed: &[(&str, &str)]) -> Proposal {
        let typed: Vec<(String, String)> = typed.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect();
        concept.propose(&typed)
    }

    fn says(proposal: &Proposal) -> String {
        proposal.problems().iter().map(|p| p.says.as_str()).collect::<Vec<_>>().join(" | ")
    }

    #[test]
    fn the_board_is_done_the_apt_way_and_its_page_lists_the_waiting_updates() {
        let concept = adopted();
        assert_eq!(concept.way().map(|w| w.id), Some("apt"));
        let text = concept.page().labels().join("\n");
        assert!(text.contains("Updates waiting (7)"));
        assert!(text.contains("4 security fixes"));
        assert!(text.contains("2:2.10-21ubuntu0.5"));
        assert!(text.contains("2026-11-30T07:00:00Z"));
        assert!(text.contains("Ubuntu checks every day and installs security fixes by itself"));
        assert!(text.contains("/usr/share/keyrings/ubuntu-archive-keyring.gpg"));
    }

    #[test]
    fn the_page_shows_wickds_own_version_and_says_self_update_is_later() {
        let text = adopted().page().labels().join("\n");
        assert!(text.contains(&format!("Version {}", env!("CARGO_PKG_VERSION"))));
        assert!(text.contains("updating it: later"));
    }

    #[test]
    fn the_page_lists_what_every_way_needs_with_how_to_install_it() {
        let text = adopted().page().labels().join("\n");
        assert!(text.contains("apt install hostapd"), "the wireless network's hostapd way needs it");
        assert!(text.contains("the systemd-run program"));
    }

    #[test]
    fn the_settings_file_holds_only_the_parameters() {
        assert_eq!(adopted().settings(), "{\n  \"way\": \"apt\",\n  \"settings\": {\n    \"tuning\": {}\n  }\n}");
    }

    #[test]
    fn an_upgrade_runs_in_the_background_with_exactly_those_packages_and_no_undo() {
        let proposal = propose(&adopted(), &[("upgrade", "openssl\nlibssl3t64")]);
        assert!(proposal.is_ready(), "{}", says(&proposal));
        let step = &proposal.plan().steps[0];
        assert_eq!(
            step.commands.iter().map(Command::shown).collect::<Vec<_>>(),
            ["systemd-run --unit=wick-software-upgrade --collect --no-block --setenv=DEBIAN_FRONTEND=noninteractive apt-get -o Dpkg::Options::=--force-confdef -o Dpkg::Options::=--force-confold install --only-upgrade -y openssl libssl3t64"]
        );
        assert!(step.undo.is_empty(), "an upgrade has no undo");
        assert!(step.notice.as_deref().is_some_and(|n| n.contains("cannot be undone")));
    }

    #[test]
    fn an_upgrade_is_high_impact_so_an_agents_waits_for_the_owner() {
        let proposal = propose(&adopted(), &[("upgrade", "tzdata")]);
        assert_eq!(proposal.plan().steps[0].impact(), Impact::High);
        assert_eq!(proposal.impact(), Impact::High);
    }

    #[test]
    fn a_check_for_new_versions_is_low_impact_and_installs_nothing() {
        let proposal = propose(&adopted(), &[("refresh", "on")]);
        assert!(proposal.is_ready(), "{}", says(&proposal));
        let step = &proposal.plan().steps[0];
        assert_eq!(
            step.commands.iter().map(Command::shown).collect::<Vec<_>>(),
            ["systemd-run --unit=wick-software-refresh --collect --no-block apt-get update"]
        );
        assert_eq!(step.impact(), Impact::Low);
        assert_eq!(proposal.impact(), Impact::Low);
    }

    #[test]
    fn upgrading_everything_lists_every_waiting_package_and_says_what_restarts() {
        let proposal = propose(&adopted(), &[("upgrade_all", "on")]);
        assert!(proposal.is_ready(), "{}", says(&proposal));
        let step = &proposal.plan().steps[0];
        let shown = step.commands[0].shown();
        assert!(shown.ends_with("-y hostapd libnm0 libssl3t64 network-manager openssl systemd tzdata"), "{shown}");
        let notice = step.notice.clone().unwrap_or_default();
        assert!(notice.contains("network-manager: NetworkManager may restart") && notice.contains("hostapd: the access point may restart"));
    }

    #[test]
    fn nothing_asked_means_nothing_to_run() {
        assert!(propose(&adopted(), &[("refresh", "off"), ("upgrade_all", "off"), ("upgrade", "")]).plan().is_empty());
    }

    #[test]
    fn a_name_that_is_not_a_package_never_reaches_the_command_line() {
        let proposal = propose(&adopted(), &[("upgrade", "openssl\n--allow-unauthenticated")]);
        assert!(!proposal.is_ready());
        assert!(says(&proposal).contains("Line 2: \"--allow-unauthenticated\" is not a package name"));
    }

    #[test]
    fn a_package_that_is_not_waiting_is_refused() {
        let proposal = propose(&adopted(), &[("upgrade", "vim")]);
        assert!(says(&proposal).contains("Line 1: vim has no newer version waiting"));
    }

    #[test]
    fn nothing_starts_while_the_last_upgrade_still_runs() {
        let concept = with(vec![(unit_state(UPGRADE_UNIT), Answer::Text("active\n".into()))]);
        assert!(says(&propose(&concept, &[("upgrade", "openssl")])).contains("still running"));
        assert!(concept.page().labels().join("\n").contains("An upgrade started from this page is running"));
    }

    #[test]
    fn a_stopped_unit_on_the_real_board_reads_as_not_running() {
        let stopped = Answer::Failed("`systemctl is-active wick-software-upgrade.service` failed (exit 3): it said nothing".into());
        assert_eq!(running(Some(&stopped)), Some(false));
        assert_eq!(running(Some(&Answer::Failed("Could not start systemctl: not found.".into()))), None);
        assert_eq!(running(Some(&Answer::Text("activating\n".into()))), Some(true));
    }

    #[test]
    fn a_source_without_signature_checks_stops_an_upgrade() {
        let unchecked = "Types: deb\nURIs: http://mirror.example/ubuntu/\nSuites: noble\nComponents: main\nTrusted: yes\n";
        let concept = with(vec![(Look::file(apt::UBUNTU_SOURCES), Answer::Text(unchecked.into()))]);
        assert!(says(&propose(&concept, &[("upgrade", "openssl")])).contains("Trusted: yes"));
        assert!(propose(&concept, &[("refresh", "on")]).is_ready(), "a check installs nothing, so it may still run");
    }

    #[test]
    fn with_automatic_updates_switched_off_the_page_says_so() {
        let concept = with(vec![(Look::file(apt::AUTO_UPGRADES), Answer::NoSuchFile)]);
        assert!(concept.page().labels().join("\n").contains("Security fixes are not installed by themselves"));
    }

    #[test]
    fn a_kernel_package_says_it_takes_effect_after_a_restart() {
        assert_eq!(
            noticeable("linux-image-6.8.0-151-generic").map(|(_, s)| s),
            Some("a new kernel is used only after the router restarts")
        );
        assert_eq!(noticeable("linux-imagex"), None);
        assert_eq!(noticeable("vim"), None);
    }

    #[test]
    fn the_upgrade_commands_words_match_its_declaration() {
        let declared = WAY.changes.iter().find_map(|c| match c.allow {
            Allow::Program { args, .. } if args.first() == Some(&"--unit=wick-software-upgrade") => Some(args),
            _ => None,
        });
        assert_eq!(declared.map(|a| &a[..a.len() - 1]), Some(UPGRADE_WORDS));
    }
}
