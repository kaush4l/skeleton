//! The service manager: how a named service is started, stopped,
//! restarted and switched on at boot, on each kind of router.
//!
//! In plain words: wick used to say `systemctl restart <name>` everywhere.
//! A router running OpenWrt has no systemd; it starts services with a
//! script, `/etc/init.d/<name> restart`. A router running DD-WRT has a third
//! way again. This file is the one place that knows all three, so a way
//! says "restart this service" and the manager decides the words
//! (docs/dropin/dd-wrt.md section 6, A33).
//!
//! The three managers:
//!
//! - [`Manager::Systemd`]: `systemctl <verb> <unit>`. The board today.
//! - [`Manager::Procd`]: OpenWrt's init scripts, `/etc/init.d/<name> <verb>`
//!   (procd is the process supervisor those scripts hand a service to).
//! - [`Manager::DdWrt`]: DD-WRT's `startservice <name>`, `stopservice <name>`
//!   and `service <name> restart`. DD-WRT has no command that switches a
//!   service on at boot: its startup scripts in `/jffs/etc/config/` run at
//!   boot, so that part is a file, not a command, and [`Manager::commands`]
//!   says so instead of guessing.
//!
//! Which one a router has is found by looking for files ([`probe`]); the
//! looking is passed in, so a test hands it a made-up list and
//! `linux::service_manager` hands it a real root folder.
//!
//! What a service is called differs by manager: a systemd unit is
//! `hostapd@wlp3s0.service`, an OpenWrt script is `hostapd`. This file never
//! renames; the way that asks gives the name its manager knows. A name that
//! would become part of a path or a program's argument is checked first
//! ([`check_name`]): `../../bin/sh` is refused, not run.
//!
//! One question is read through the seam: whether a service runs
//! ([`Manager::state`], [`Manager::running`]). systemd answers
//! `active`/`inactive` and exits 0 either way; procd's `/etc/init.d/<name>
//! status` exits 3 for a stopped service, which the machine reports as a
//! failure ("stopped" and "could not ask" would look alike), so procd is
//! asked through `ubus call service list`, which exits 0 and says `{}` for a
//! service procd does not hold.
//!
//! Callers not yet moved onto this file are listed in
//! docs/dropin/dd-wrt.md (section 6a).

use wick_core::plan::shown as echo;
use wick_core::{Answer, Command, Look};

use crate::programs::systemctl;

/// Which init system the router has.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Manager {
    Systemd,
    Procd,
    DdWrt,
}

/// What a way asks of a service. The "now" pair is the one-line
/// `systemctl enable --now`: switch on at boot and start at once.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    Start,
    Stop,
    Restart,
    /// Re-read the service's settings without stopping it.
    Reload,
    /// Start at boot (not now).
    Enable,
    /// Do not start at boot (not now).
    Disable,
    EnableNow,
    DisableNow,
}

/// OpenWrt's marker files: procd itself, and the release file.
const PROCD_MARKERS: &[&str] = &["/sbin/procd", "/etc/openwrt_release"];
/// DD-WRT has `nvram` (OpenWrt has it only as a rarely-installed extra) plus
/// one of its own marker files. Which files DD-WRT really has is
/// [estimated]: not yet looked at on a router.
const DDWRT_TOOL: &str = "/usr/sbin/nvram";
const DDWRT_MARKERS: &[&str] = &["/etc/dd-wrt_version", "/tmp/loginprompt"];
/// Where OpenWrt keeps a service's script.
const INIT_FOLDER: &str = "/etc/init.d";

/// Work out the init system from which files exist. `present` says whether
/// a path is there. OpenWrt is checked first (a router can have both
/// markers only by mistake, and procd is the one that runs services);
/// anything else is systemd, the board.
pub fn probe(present: impl Fn(&str) -> bool) -> Manager {
    if PROCD_MARKERS.iter().any(|p| present(p)) {
        Manager::Procd
    } else if present(DDWRT_TOOL) && DDWRT_MARKERS.iter().any(|p| present(p)) {
        Manager::DdWrt
    } else {
        Manager::Systemd
    }
}

/// The program a refused name turns into. No such program exists and no
/// way declares it, so the plan is refused where it is checked, and a person
/// reading the plan sees the refusal in words instead of a bad `systemctl`
/// line (a name starting with `-` would otherwise be read as an option).
pub const REFUSED: &str = "wick-refused-service-name";

/// The one `systemctl` command for an action, built the way every caller
/// always built it. For callers that do not know their manager yet: when
/// one learns it, it swaps this call for [`Manager::commands`]. The name is
/// checked like on every other path ([`check_name`]); a name that fails
/// becomes a [`REFUSED`] command that says why.
pub fn systemd(action: Action, unit: &str) -> Command {
    if let Err(why) = check_name(unit) {
        return Command::program_with(REFUSED, vec![why]);
    }
    systemd_checked(action, unit)
}

fn systemd_checked(action: Action, unit: &str) -> Command {
    let words: &[&str] = match action {
        Action::Start => &["start"],
        Action::Stop => &["stop"],
        Action::Restart => &["restart"],
        Action::Reload => &["reload"],
        Action::Enable => &["enable"],
        Action::Disable => &["disable"],
        Action::EnableNow => &["enable", "--now"],
        Action::DisableNow => &["disable", "--now"],
    };
    let mut args: Vec<String> = words.iter().map(|w| w.to_string()).collect();
    args.push(unit.to_string());
    Command::program_with("systemctl", args)
}

/// A service name safe to put in a path or an argument: letters, digits and
/// `- _ . @`, not empty, not starting with `-` (an option) or `.` (a hidden
/// file or `..`).
pub fn check_name(name: &str) -> Result<&str, String> {
    let fine = name.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.' | '@'));
    if name.is_empty() || !fine || name.starts_with(['-', '.']) {
        return Err(format!(
            "`{}` is not a service name wick will run: letters, digits and - _ . @ only, not starting with - or .",
            echo(name, 40)
        ));
    }
    Ok(name)
}

impl Manager {
    /// The commands that do this to the service, in order. One for systemd;
    /// procd's "switch on now" is two scripts calls; DD-WRT says why when it
    /// has no command for it.
    pub fn commands(self, action: Action, name: &str) -> Result<Vec<Command>, String> {
        match self {
            Manager::Systemd => Ok(vec![systemd_checked(action, check_name(name)?)]),
            Manager::Procd => {
                let script = format!("{INIT_FOLDER}/{}", check_name(name)?);
                let run = |verb: &str| Command::program_with(&script, vec![verb.to_string()]);
                Ok(match action {
                    Action::Start => vec![run("start")],
                    Action::Stop => vec![run("stop")],
                    Action::Restart => vec![run("restart")],
                    Action::Reload => vec![run("reload")],
                    Action::Enable => vec![run("enable")],
                    Action::Disable => vec![run("disable")],
                    Action::EnableNow => vec![run("enable"), run("start")],
                    Action::DisableNow => vec![run("disable"), run("stop")],
                })
            }
            Manager::DdWrt => {
                let name = check_name(name)?;
                match action {
                    Action::Start => Ok(vec![Command::program("startservice", &[name])]),
                    Action::Stop => Ok(vec![Command::program("stopservice", &[name])]),
                    Action::Restart => Ok(vec![Command::program("service", &[name, "restart"])]),
                    Action::Reload => Err("DD-WRT services have no reload: restart the service instead.".into()),
                    Action::Enable | Action::Disable | Action::EnableNow | Action::DisableNow => Err(
                        "DD-WRT has no command that switches a service on or off at boot: its startup scripts in /jffs/etc/config run at boot, so the service is switched on by putting its script there."
                            .into(),
                    ),
                }
            }
        }
    }

    /// The question that says whether the service runs. `None` when this
    /// manager has no way to ask (DD-WRT: "cannot tell", never "no").
    pub fn state(self, name: &str) -> Option<Look> {
        match self {
            Manager::Systemd => Some(systemctl::active_state(check_name(name).ok()?)),
            Manager::Procd => {
                let name = check_name(name).ok()?;
                let ask = format!("{{\"name\":\"{name}\"}}");
                Some(Look::command("ubus", &["call", "service", "list", &ask]))
            }
            Manager::DdWrt => None,
        }
    }

    /// Does the answer to [`Manager::state`] say the service runs? `None`
    /// when it cannot be read: "cannot tell" is never "no".
    pub fn running(self, name: &str, answer: Option<&Answer>) -> Option<bool> {
        match self {
            Manager::Systemd => systemctl::running(answer),
            Manager::Procd => match answer? {
                Answer::Text(text) => procd_running(text, name),
                _ => None,
            },
            Manager::DdWrt => None,
        }
    }
}

/// `ubus call service list '{"name":"wickd"}'` prints
/// `{"wickd":{"instances":{"instance1":{"running":true,...}}}}`, or `{}` when procd
/// holds no such service. Running when any instance says `running: true`.
fn procd_running(text: &str, name: &str) -> Option<bool> {
    let all: serde_json::Value = serde_json::from_str(text).ok()?;
    let held = all.as_object()?;
    let Some(service) = held.get(name) else { return Some(false) };
    let instances = service.get("instances").and_then(serde_json::Value::as_object);
    Some(instances.is_some_and(|all| all.values().any(|i| i.get("running").and_then(serde_json::Value::as_bool) == Some(true))))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn shown(manager: Manager, action: Action, name: &str) -> Vec<String> {
        manager.commands(action, name).unwrap_or_else(|why| panic!("{why}")).iter().map(Command::shown).collect()
    }

    fn files(list: &'static [&'static str]) -> impl Fn(&str) -> bool {
        move |path| list.contains(&path)
    }

    #[test]
    fn systemd_says_what_every_caller_always_said() {
        assert_eq!(shown(Manager::Systemd, Action::Restart, "hostapd@wlp3s0.service"), ["systemctl restart hostapd@wlp3s0.service"]);
        assert_eq!(shown(Manager::Systemd, Action::Start, "wickd.service"), ["systemctl start wickd.service"]);
        assert_eq!(shown(Manager::Systemd, Action::Stop, "wickd.service"), ["systemctl stop wickd.service"]);
        assert_eq!(
            shown(Manager::Systemd, Action::Reload, "wick-dnsmasq@br-wick.service"),
            ["systemctl reload wick-dnsmasq@br-wick.service"]
        );
        assert_eq!(shown(Manager::Systemd, Action::Enable, "x.service"), ["systemctl enable x.service"]);
        assert_eq!(shown(Manager::Systemd, Action::Disable, "x.service"), ["systemctl disable x.service"]);
        assert_eq!(shown(Manager::Systemd, Action::EnableNow, "x.service"), ["systemctl enable --now x.service"]);
        assert_eq!(shown(Manager::Systemd, Action::DisableNow, "x.service"), ["systemctl disable --now x.service"]);
    }

    #[test]
    fn procd_runs_the_services_own_script() {
        assert_eq!(shown(Manager::Procd, Action::Restart, "wickd"), ["/etc/init.d/wickd restart"]);
        assert_eq!(shown(Manager::Procd, Action::Start, "wickd"), ["/etc/init.d/wickd start"]);
        assert_eq!(shown(Manager::Procd, Action::Stop, "wickd"), ["/etc/init.d/wickd stop"]);
        assert_eq!(shown(Manager::Procd, Action::Reload, "dnsmasq"), ["/etc/init.d/dnsmasq reload"]);
        assert_eq!(shown(Manager::Procd, Action::Enable, "wickd"), ["/etc/init.d/wickd enable"]);
        assert_eq!(shown(Manager::Procd, Action::Disable, "wickd"), ["/etc/init.d/wickd disable"]);
    }

    #[test]
    fn procd_enable_now_is_two_calls_in_order() {
        assert_eq!(shown(Manager::Procd, Action::EnableNow, "wickd"), ["/etc/init.d/wickd enable", "/etc/init.d/wickd start"]);
        assert_eq!(shown(Manager::Procd, Action::DisableNow, "wickd"), ["/etc/init.d/wickd disable", "/etc/init.d/wickd stop"]);
    }

    #[test]
    fn ddwrt_starts_and_stops_by_name_and_has_no_boot_switch() {
        assert_eq!(shown(Manager::DdWrt, Action::Start, "dnsmasq"), ["startservice dnsmasq"]);
        assert_eq!(shown(Manager::DdWrt, Action::Stop, "dnsmasq"), ["stopservice dnsmasq"]);
        assert_eq!(shown(Manager::DdWrt, Action::Restart, "dnsmasq"), ["service dnsmasq restart"]);
        for action in [Action::Enable, Action::Disable, Action::EnableNow, Action::DisableNow] {
            let Err(why) = Manager::DdWrt.commands(action, "dnsmasq") else { panic!("{action:?} was taken") };
            assert!(why.contains("/jffs/etc/config"), "{why}");
        }
        assert!(Manager::DdWrt.commands(Action::Reload, "dnsmasq").is_err());
    }

    #[test]
    fn a_name_that_could_climb_out_of_the_folder_is_refused_not_run() {
        for bad in ["", "../../bin/sh", "a/b", "-x", ".hidden", "a b", "a;b", "wick\nd"] {
            assert!(Manager::Procd.commands(Action::Restart, bad).is_err(), "procd took {bad:?}");
            assert!(Manager::DdWrt.commands(Action::Restart, bad).is_err(), "ddwrt took {bad:?}");
            assert!(Manager::Procd.state(bad).is_none(), "procd asked about {bad:?}");
            assert!(Manager::Systemd.commands(Action::Restart, bad).is_err(), "systemd took {bad:?}");
            assert!(Manager::Systemd.state(bad).is_none(), "systemd asked about {bad:?}");
            let refused = systemd(Action::Restart, bad);
            assert!(refused.shown().starts_with(REFUSED), "{bad:?} became {}", refused.shown());
            assert!(!refused.shown().contains("systemctl"), "{bad:?} reached systemctl");
        }
        assert!(check_name("hostapd@wlp3s0.service").is_ok());
    }

    #[test]
    fn the_probe_tells_the_three_apart_by_their_files() {
        assert_eq!(probe(files(&["/sbin/procd"])), Manager::Procd);
        assert_eq!(probe(files(&["/etc/openwrt_release"])), Manager::Procd);
        assert_eq!(probe(files(&["/usr/sbin/nvram", "/etc/dd-wrt_version"])), Manager::DdWrt);
        assert_eq!(probe(files(&["/usr/sbin/nvram", "/tmp/loginprompt"])), Manager::DdWrt);
        assert_eq!(probe(files(&["/usr/lib/systemd/systemd", "/usr/bin/systemctl"])), Manager::Systemd);
        assert_eq!(probe(files(&[])), Manager::Systemd, "nothing known is the board");
    }

    #[test]
    fn nvram_alone_is_not_ddwrt_and_openwrt_wins_a_tie() {
        assert_eq!(probe(files(&["/usr/sbin/nvram"])), Manager::Systemd);
        assert_eq!(probe(files(&["/etc/dd-wrt_version"])), Manager::Systemd);
        assert_eq!(probe(files(&["/sbin/procd", "/usr/sbin/nvram", "/etc/dd-wrt_version"])), Manager::Procd);
    }

    #[test]
    fn systemd_state_is_the_one_word_the_programs_file_reads() {
        let look = Manager::Systemd.state("wickd.service").unwrap_or_else(|| panic!("no look"));
        assert_eq!(look.shown(), "systemctl show -p ActiveState --value wickd.service");
        assert_eq!(Manager::Systemd.running("wickd.service", Some(&Answer::Text("active\n".into()))), Some(true));
        assert_eq!(Manager::Systemd.running("wickd.service", Some(&Answer::Failed("no bus".into()))), None);
    }

    #[test]
    fn procd_state_reads_the_service_list() {
        let look = Manager::Procd.state("wickd").unwrap_or_else(|| panic!("no look"));
        assert_eq!(look.shown(), "ubus call service list {\"name\":\"wickd\"}");
        let running = r#"{"wickd":{"instances":{"instance1":{"running":true,"pid":812}}}}"#;
        let exited = r#"{"wickd":{"instances":{"instance1":{"running":false,"exit_code":1}}}}"#;
        let say = |text: &str| Manager::Procd.running("wickd", Some(&Answer::Text(text.into())));
        assert_eq!(say(running), Some(true));
        assert_eq!(say(exited), Some(false));
        assert_eq!(say("{}"), Some(false), "procd holds no such service: not running");
        assert_eq!(say(r#"{"wickd":{}}"#), Some(false));
        assert_eq!(say("not json"), None, "cannot tell is not no");
        assert_eq!(Manager::Procd.running("wickd", Some(&Answer::Failed("ubus: not found".into()))), None);
        assert_eq!(Manager::Procd.running("wickd", None), None);
    }

    #[test]
    fn ddwrt_cannot_say_and_so_says_nothing() {
        assert!(Manager::DdWrt.state("dnsmasq").is_none());
        assert_eq!(Manager::DdWrt.running("dnsmasq", Some(&Answer::Text("running".into()))), None);
    }
}
