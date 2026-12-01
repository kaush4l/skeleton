//! A pretend router board, for laptops and tests.
//!
//! It answers questions with outputs recorded on the real board (the
//! fixtures in `packages/router/fixtures/board/`, built into the program), so
//! a laptop shows the board's real world. It keeps written files in memory,
//! so a plan that writes a file and an undo that puts it back can be checked.
//! It writes down every command it was asked to run, so a test can say
//! "Apply ran exactly these commands". And a test can tell it to fail a
//! command, to check that undo works.
//!
//! What it does not pretend: running `ip route replace` does not change what
//! `ip -j route` answers next. Only files change. The pages say "simulated"
//! so nobody mistakes it for the board.
//!
//! It checks every request against the asking way's declaration, like
//! the real machine (see `machine.rs`), so a plan that would be refused on
//! the board is refused here too. Every program counts as installed, unless a
//! test says otherwise ([`Simulated::without`]).

use std::collections::BTreeMap;
use std::sync::{Mutex, MutexGuard};

use wick_core::{Answer, Command, Look, Thing, WayAbout};

use crate::machine::{admit_command, admit_look, bytes_from_kib, Machine, ANSWER_LIMIT};

/// The recorded outputs, by the exact command that printed them.
const RECORDED: &[(&[&str], &str)] = &[
    (&["ip", "-j", "addr"], include_str!("../fixtures/board/ip-addr.json")),
    (&["ip", "-j", "link"], include_str!("../fixtures/board/ip-link.json")),
    (&["ip", "-j", "neigh"], include_str!("../fixtures/board/ip-neigh.json")),
    (&["ip", "-j", "-4", "route", "show", "table", "all"], include_str!("../fixtures/board/ip4-route-all.json")),
    (&["ip", "-j", "-6", "route", "show", "table", "all"], include_str!("../fixtures/board/ip6-route-all.json")),
    (&["ip", "-j", "rule"], include_str!("../fixtures/board/ip-rule.json")),
    (&["iw", "dev"], include_str!("../fixtures/board/iw-dev.txt")),
    (&["iw", "dev", "wlp3s0", "info"], include_str!("../fixtures/board/iw-wlp3s0-info.txt")),
    (&["iw", "dev", "wlp3s0", "station", "dump"], include_str!("../fixtures/board/iw-wlp3s0-station-dump.txt")),
    (&["iw", "reg", "get"], include_str!("../fixtures/board/iw-reg.txt")),
    (
        &["nmcli", "-t", "-f", "connection.interface-name,ipv4.method,ipv4.addresses", "connection", "show", "wick-lan"],
        include_str!("../fixtures/board/nmcli-wick-lan.txt"),
    ),
    (&["nmcli", "--version"], include_str!("../fixtures/board/nmcli-version.txt")),
    (&["nft", "-j", "list", "ruleset"], include_str!("../fixtures/board/nft-ruleset.json")),
    (&["ss", "-H", "-t", "-u", "-a", "-n", "-p"], include_str!("../fixtures/board/ss-tuanp.txt")),
    (&["ip", "-j", "-s", "link"], include_str!("../fixtures/board/ip-link-stats.json")),
    (&["timedatectl", "show"], include_str!("../fixtures/board/timedatectl.txt")),
    (&["resolvectl", "status"], include_str!("../fixtures/board/resolvectl.txt")),
    (&["tc", "-j", "qdisc", "show"], include_str!("../fixtures/board/tc-qdisc.json")),
];

/// Files the pretend board starts with.
const STARTING_FILES: &[(&str, &str)] = &[
    ("/etc/hostapd/wlp3s0.conf", include_str!("../fixtures/board/hostapd-wlp3s0.conf")),
    ("/var/lib/NetworkManager/dnsmasq-br-wick.leases", include_str!("../fixtures/board/dnsmasq-br-wick.leases")),
    ("/etc/hostname", include_str!("../fixtures/board/hostname.txt")),
];

/// The pretend board.
pub struct Simulated {
    files: Mutex<BTreeMap<String, String>>,
    ran: Mutex<Vec<Command>>,
    fail_when: Mutex<Vec<String>>,
    missing: Vec<Thing>,
}

impl Default for Simulated {
    fn default() -> Self {
        Simulated::new()
    }
}

impl Simulated {
    pub fn new() -> Simulated {
        let files = STARTING_FILES.iter().map(|(path, text)| (path.to_string(), text.to_string())).collect();
        Simulated { files: Mutex::new(files), ran: Mutex::new(Vec::new()), fail_when: Mutex::new(Vec::new()), missing: Vec::new() }
    }

    /// A pretend board where this thing is not installed.
    pub fn without(mut self, thing: Thing) -> Simulated {
        self.missing.push(thing);
        self
    }

    /// Every command run so far, oldest first.
    pub fn ran(&self) -> Vec<Command> {
        lock(&self.ran).clone()
    }

    /// The current content of a file, if it exists.
    pub fn file(&self, path: &str) -> Option<String> {
        lock(&self.files).get(path).cloned()
    }

    /// From now on, fail any command whose shown text contains `text`.
    pub fn fail_when(&self, text: &str) {
        lock(&self.fail_when).push(text.to_string());
    }

    fn recorded(program: &str, args: &[String]) -> Option<&'static str> {
        RECORDED.iter().find(|(argv, _)| argv[0] == program && argv[1..] == *args).map(|(_, text)| *text)
    }
}

impl Machine for Simulated {
    fn name(&self) -> &'static str {
        "simulated"
    }

    fn look(&self, asking: &WayAbout, look: &Look) -> Answer {
        if let Err(refused) = admit_look(asking, look) {
            return Answer::Failed(refused);
        }
        match look {
            Look::Command { program, args } => match Simulated::recorded(program, args) {
                Some(text) => Answer::Text(text.to_string()),
                None => Answer::Failed(format!("The simulated board has no recording of `{}`.", look.shown())),
            },
            Look::File { path } => match lock(&self.files).get(path) {
                Some(text) => Answer::Text(text.clone()),
                None => Answer::NoSuchFile,
            },
        }
    }

    fn run(&self, asking: &WayAbout, command: &Command) -> Result<String, String> {
        admit_command(asking, command, bytes_from_kib(ANSWER_LIMIT.default))?;
        lock(&self.ran).push(command.clone());
        let shown = command.shown();
        if lock(&self.fail_when).iter().any(|text| shown.contains(text.as_str())) {
            return Err(format!("`{}` failed (the test asked the simulated board to fail it).", command.short()));
        }
        match command {
            Command::Run { .. } => {}
            Command::WriteFile { path, content, .. } => {
                lock(&self.files).insert(path.clone(), content.clone());
            }
            Command::RemoveFile { path } => {
                lock(&self.files).remove(path);
            }
        }
        Ok(String::new())
    }

    fn has(&self, thing: &Thing) -> bool {
        !self.missing.contains(thing)
    }
}

/// A poisoned lock only means another thread panicked while holding it; the
/// data is still whole, so carry on with it.
fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

#[cfg(test)]
mod tests {
    use super::*;
    use wick_core::{Allow, Change};

    const TEST: WayAbout = WayAbout {
        job: "test",
        id: "test",
        title: "test",
        trade_off: "",
        needs: &[],
        source: "",
        reads: &[Allow::Program { program: "iw", args: &["dev"] }, Allow::Program { program: "ip", args: &["-j", "…"] }],
        changes: &[
            Change::high(Allow::Program { program: "systemctl", args: &["restart", "hostapd@*.service"] }, "restarts the access point"),
            Change::low(Allow::File { path: "/etc/NetworkManager/dnsmasq-shared.d/*.conf" }, "writes a list"),
        ],
    };

    #[test]
    fn the_simulated_road_map_lists_each_route_once() {
        let way = WayAbout { reads: &[crate::programs::ip::READ_ROUTES_V4, crate::programs::ip::READ_ROUTES_V6], ..TEST };
        let routes = |args: &[&str]| match Simulated::new().look(&way, &Look::command("ip", args)) {
            Answer::Text(text) => crate::programs::ip::parse_routes(&text, args.contains(&"-6")).unwrap_or_default(),
            _ => Vec::new(),
        };
        let mut all = routes(&["-j", "-4", "route", "show", "table", "all"]);
        all.extend(routes(&["-j", "-6", "route", "show", "table", "all"]));
        assert!(all.len() > 20);
        let key = |r: &crate::programs::ip::Route| format!("{} {} {} {:?} {:?} {:?}", r.ipv6, r.kind(), r.dst, r.table, r.dev, r.metric);
        let mut keys: Vec<String> = all.iter().map(key).collect();
        let count = keys.len();
        keys.sort();
        keys.dedup();
        assert_eq!(keys.len(), count, "no route appears twice");
    }

    #[test]
    fn it_answers_with_the_board_recordings() {
        let board = Simulated::new();
        let answer = board.look(&TEST, &Look::command("iw", &["dev"]));
        assert!(matches!(answer, Answer::Text(text) if text.contains("Interface wlp3s0")));
    }

    #[test]
    fn an_unrecorded_command_fails_in_plain_words() {
        let answer = Simulated::new().look(&TEST, &Look::command("ip", &["-j", "maddr"]));
        assert!(matches!(answer, Answer::Failed(why) if why.contains("no recording of `ip -j maddr`")));
    }

    #[test]
    fn written_files_are_kept_and_removed_in_memory() {
        let board = Simulated::new();
        let path = "/etc/NetworkManager/dnsmasq-shared.d/wick-fixed-addresses.conf";
        assert_eq!(board.look(&TEST, &Look::file(path)), Answer::NoSuchFile);
        assert!(board.run(&TEST, &Command::write_file(path, "dhcp-host=x\n")).is_ok());
        assert_eq!(board.file(path).as_deref(), Some("dhcp-host=x\n"));
        assert!(board.run(&TEST, &Command::remove_file(path)).is_ok());
        assert_eq!(board.file(path), None);
    }

    #[test]
    fn it_records_every_command_even_the_failing_ones() {
        let board = Simulated::new();
        board.fail_when("restart");
        let failed = board.run(&TEST, &Command::program("systemctl", &["restart", "hostapd@wlp3s0.service"]));
        assert!(failed.is_err());
        assert_eq!(board.ran().len(), 1);
    }

    #[test]
    fn a_thing_a_test_removed_is_not_installed() {
        let board = Simulated::new().without(Thing::Program("hostapd"));
        assert!(!board.has(&Thing::Program("hostapd")));
        assert!(board.has(&Thing::Program("iw")));
    }

    #[test]
    fn it_refuses_what_the_real_board_refuses() {
        let board = Simulated::new();
        assert!(board.run(&TEST, &Command::write_file("/etc/passwd", "x")).is_err());
        assert!(board.ran().is_empty(), "a refused command never counts as run");
    }
}
