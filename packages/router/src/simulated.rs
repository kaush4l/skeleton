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
//! `ip -j route` answers next. Only files change, and `ls -1 -- <folder>`
//! lists the files it keeps in that folder, as the real `ls` would. The
//! pages say "simulated" so nobody mistakes it for the board.
//!
//! Two pretend boards: [`Simulated::new`] is the recorded board exactly,
//! for tests; [`Simulated::showcase`] adds a little synthetic state so every
//! page can show a plan from outside (the server's `--machine simulated`
//! should use it): one fixed address (the printer), and answers to the
//! diagnostics tools (ping, tracepath, a name lookup) for any place, each
//! saying it is synthetic in its first line.
//!
//! It checks every request against the asking way's declaration, like
//! the real machine (see `machine.rs`), so a plan that would be refused on
//! the board is refused here too. Every program counts as installed, unless a
//! test says otherwise ([`Simulated::without`]).

use std::collections::BTreeMap;
use std::sync::{Mutex, MutexGuard};

use wick_core::{Answer, Command, Look, Thing, WayAbout};

use crate::machine::{admit_command, admit_look, bytes_from_kib, Machine, ANSWER_LIMIT};
use crate::programs::{curl, nmcli};

/// The recorded outputs, by the exact command that printed them.
const RECORDED: &[(&[&str], &str)] = &[
    (&["ip", "-j", "addr"], include_str!("../fixtures/board/ip-addr.json")),
    (&["journalctl", "-k", "-o", "json", "--no-pager", "-n", "200"], include_str!("../fixtures/board/journalctl-kernel-drops.txt")),
    (&["ip", "-j", "link"], include_str!("../fixtures/board/ip-link.json")),
    (&["ip", "-j", "neigh"], include_str!("../fixtures/board/ip-neigh.json")),
    (&["ip", "-j", "-4", "route", "show", "table", "all"], include_str!("../fixtures/board/ip4-route-all.json")),
    (&["ip", "-j", "-6", "route", "show", "table", "all"], include_str!("../fixtures/board/ip6-route-all.json")),
    (&["ip", "-j", "rule"], include_str!("../fixtures/board/ip-rule.json")),
    (&["iw", "dev"], include_str!("../fixtures/board/iw-dev.txt")),
    (&["iw", "dev", "wlp3s0", "info"], include_str!("../fixtures/board/iw-wlp3s0-info.txt")),
    (&["iw", "dev", "wlp3s0", "station", "dump"], include_str!("../fixtures/board/iw-wlp3s0-station-dump.txt")),
    (&["iw", "reg", "get"], include_str!("../fixtures/board/iw-reg.txt")),
    (&["iw", "phy"], include_str!("../fixtures/board/iw-phy.txt")),
    (&["iw", "dev", "wlp3s0", "scan", "dump"], include_str!("../fixtures/board/iw-wlp3s0-scan-dump.txt")),
    (&["iw", "dev", "wlp3s0", "survey", "dump"], include_str!("../fixtures/board/iw-wlp3s0-survey-dump.txt")),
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
    (&["dnsmasq", "--version"], include_str!("../fixtures/board/dnsmasq-version.txt")),
    (&["tc", "-j", "qdisc", "show"], include_str!("../fixtures/board/tc-qdisc.json")),
    // The synthetic ones say so in their first line, or in
    // fixtures/README.md when the format has no comments (JSON).
    (&["nmcli", "-t", "-f", nmcli::LIST_FIELDS, "connection", "show"], include_str!("../fixtures/board/nmcli-connections-files.txt")),
    (&["nmcli", "-t", "-f", nmcli::DEVICE_LIST_FIELDS, "device"], include_str!("../fixtures/board/nmcli-devices.txt")),
    (
        &["nmcli", "-t", "-f", nmcli::DEVICE_FIELDS, "device", "show", "wlx020000000a90"],
        include_str!("../fixtures/board/nmcli-device-wlx020000000a90.txt"),
    ),
    (
        &["nmcli", "-t", "-f", crate::jobs::uplink::PROFILE_FIELDS, "connection", "show", "guest-a9000"],
        include_str!("../fixtures/board/nmcli-guest-a9000.txt"),
    ),
    (&["iw", "dev", "wlx020000000a90", "link"], include_str!("../fixtures/board/iw-a9000-link.txt")),
    (
        &["nmcli", "-t", "-f", nmcli::HOME_FIELDS, "connection", "show", "wick-lan"],
        include_str!("../fixtures/board/nmcli-wick-lan-more.txt"),
    ),
    (
        &["nmcli", "-t", "-f", nmcli::METRIC_FIELDS, "connection", "show", "guest-a9000"],
        include_str!("../fixtures/board/nmcli-guest-a9000-metric.txt"),
    ),
    (&["od", "-A", "n", "-t", "x1", "-N", "32", "/dev/urandom"], include_str!("../fixtures/board/od-random.txt")),
    (&["od", "-A", "n", "-t", "x1", "-N", "64", "/dev/urandom"], include_str!("../fixtures/board/od-random-64.txt")),
    (&["hostapd_cli", "-v"], include_str!("../fixtures/board/hostapd-cli-v.txt")),
    (&["tailscale", "status", "--json"], include_str!("../fixtures/board/tailscale-status.json")),
    (&["tailscale", "debug", "prefs"], include_str!("../fixtures/board/tailscale-prefs.json")),
    (&["ip", "-j", "-6", "rule"], include_str!("../fixtures/board/ip-6-rule.json")),
    (
        &[
            "curl",
            "--silent",
            "--show-error",
            "--output",
            "/dev/null",
            "--write-out",
            curl::WRITE_OUT,
            "--max-redirs",
            "0",
            "--proto",
            "=http,https",
            "--max-time",
            "5",
            "--interface",
            "wlx020000000a90",
            curl::DEFAULT_URL,
        ],
        include_str!("../fixtures/board/curl-generate-204.txt"),
    ),
    // Synthetic: the board's clock when the recordings were made (the time
    // in timedatectl.txt), as `date -u` prints it.
    (&["date", "-u", "+%Y-%m-%dT%H:%M:%SZ"], "2026-12-01T00:35:58Z\n"),
    // Synthetic: the blocklist's summary on a board with no list
    // downloaded and nothing built (`wickd blocklist-summary`, round-4 S-1).
    (&["/usr/local/bin/wickd", "blocklist-summary"], "built exact none\nbuilt exact6 none\nbuilt wildcard none\nkept 0\n"),
    (&["apt", "list", "--upgradable"], include_str!("../fixtures/board/apt-list-upgradable.txt")),
    (
        &["systemctl", "show", "-p", "ActiveState", "--value", "unattended-upgrades.service"],
        include_str!("../fixtures/board/systemctl-activestate-unattended-upgrades.txt"),
    ),
    (
        &["systemctl", "show", "-p", "ActiveState", "--value", "wick-software-upgrade.service"],
        include_str!("../fixtures/board/systemctl-activestate-inactive.txt"),
    ),
    (
        &["systemctl", "show", "-p", "ActiveState", "--value", "wick-software-refresh.service"],
        include_str!("../fixtures/board/systemctl-activestate-inactive.txt"),
    ),
    (&["stat", "--format=%Y", "/var/lib/apt/lists"], include_str!("../fixtures/board/stat-apt-lists.txt")),
    (
        &["dpkg-query", "--show", "--showformat=${db:Status-Abbrev}", "unattended-upgrades"],
        include_str!("../fixtures/board/dpkg-query-unattended-upgrades.txt"),
    ),
    (&["timedatectl", "list-timezones"], include_str!("../fixtures/board/timedatectl-list-timezones.txt")),
    (&["journalctl", "-o", "json", "--no-pager", "-n", "200"], include_str!("../fixtures/board/journalctl-json.txt")),
    (&["date", "+%u %H:%M"], include_str!("../fixtures/board/date-weekday-time.txt")),
    // Health checks ask one unit at a time; services.txt recorded the three
    // units together (`systemctl is-active hostapd@wlp3s0 NetworkManager
    // tailscaled`), each "active". One line each, from it.
    (&["systemctl", "show", "-p", "ActiveState", "--value", "hostapd@wlp3s0.service"], "active\n"),
    (&["systemctl", "show", "-p", "ActiveState", "--value", "NetworkManager.service"], "active\n"),
    (&["systemctl", "show", "-p", "ActiveState", "--value", "tailscaled.service"], "active\n"),
    // Synthetic: the address pool's own dnsmasq does not run on the board
    // (NetworkManager's shared mode lends its addresses); systemd says
    // "inactive" for a unit it does not run, installed or not.
    (&["systemctl", "show", "-p", "ActiveState", "--value", "wick-dnsmasq@br-wick.service"], "inactive\n"),
    // chrony is not installed on the board (board-tools.txt, 2026-12-01);
    // systemd says "inactive" for a unit it does not know.
    (&["systemctl", "show", "-p", "ActiveState", "--value", "chrony.service"], "inactive\n"),
    (&["ping", "-n", "-c", "1", "-w", "4", "--", "192.168.8.1"], include_str!("../fixtures/board/ping-uplink-router.txt")),
];

/// Files the pretend board starts with.
const STARTING_FILES: &[(&str, &str)] = &[
    ("/etc/hostapd/wlp3s0.conf", include_str!("../fixtures/board/hostapd-wlp3s0.conf")),
    ("/var/lib/NetworkManager/dnsmasq-br-wick.leases", include_str!("../fixtures/board/dnsmasq-br-wick.leases")),
    ("/etc/hostname", include_str!("../fixtures/board/hostname.txt")),
    ("/proc/sys/net/ipv4/conf/all/rp_filter", include_str!("../fixtures/board/proc-rp-filter-all.txt")),
    ("/proc/sys/net/ipv4/fib_multipath_hash_policy", include_str!("../fixtures/board/proc-fib-multipath-hash-policy.txt")),
    ("/etc/apt/apt.conf.d/20auto-upgrades", include_str!("../fixtures/board/apt-20auto-upgrades.txt")),
    ("/etc/apt/sources.list.d/ubuntu.sources", include_str!("../fixtures/board/apt-ubuntu.sources")),
    ("/proc/uptime", include_str!("../fixtures/board/proc-uptime.txt")),
    ("/proc/loadavg", include_str!("../fixtures/board/proc-loadavg.txt")),
    ("/proc/meminfo", include_str!("../fixtures/board/proc-meminfo.txt")),
    ("/proc/net/nf_conntrack", include_str!("../fixtures/board/proc-net-nf-conntrack.txt")),
    // Synthetic: the connection table's fill and limit, matching the list
    // above (fixtures/README.md).
    ("/proc/sys/net/netfilter/nf_conntrack_count", "4\n"),
    ("/proc/sys/net/netfilter/nf_conntrack_max", "262144\n"),
    // Synthetic: rsyslog is installed on the board (recorded in
    // board-tools.txt, 2026-12-01); its main file, cut to the line wick
    // relies on.
    ("/etc/rsyslog.conf", "# synthetic: Ubuntu 24.04's /etc/rsyslog.conf, cut to the include line\n$IncludeConfig /etc/rsyslog.d/*.conf\n"),
];

/// The showcase's extra files: a fixed address for the printer (from the
/// lease fixture, a documentation MAC address, RFC 7042), in the file the
/// address pool's NetworkManager way kept them in, which door forwarding
/// reads. Synthetic.
const SHOWCASE_FILES: &[(&str, &str)] = &[(
    "/etc/NetworkManager/dnsmasq-shared.d/wick-fixed-addresses.conf",
    "# synthetic: one fixed address for the showcase board (the printer in the lease file)\ndhcp-host=00:00:5e:00:53:01,10.77.0.150,printer\n",
)];

/// Folders of the kernel's own the board's recordings never listed (the
/// board's lights and heat sensors): listing one says it was not
/// recorded, instead of "no such folder", which would claim the board has
/// none.
const NOT_RECORDED_FOLDERS: &[&str] = &["/sys/class/leds", "/sys/class/thermal"];

/// The round trip the showcase's ping reports, in milliseconds (made up).
const SHOWCASE_PING_MS: &str = "12.4";

/// The address the showcase's name lookup answers with: TEST-NET-1, a
/// documentation address (RFC 5737), so nobody mistakes it for a real one.
const SHOWCASE_ANSWER: &str = "192.0.2.10";

/// The pretend board.
pub struct Simulated {
    files: Mutex<BTreeMap<String, String>>,
    ran: Mutex<Vec<Command>>,
    fail_when: Mutex<Vec<String>>,
    missing: Vec<Thing>,
    /// Answer the diagnostics tools for any place (the showcase).
    tools_answer: bool,
}

impl Default for Simulated {
    fn default() -> Self {
        Simulated::new()
    }
}

impl Simulated {
    pub fn new() -> Simulated {
        let files = STARTING_FILES.iter().map(|(path, text)| (path.to_string(), text.to_string())).collect();
        Simulated {
            files: Mutex::new(files),
            ran: Mutex::new(Vec::new()),
            fail_when: Mutex::new(Vec::new()),
            missing: Vec::new(),
            tools_answer: false,
        }
    }

    /// The recorded board plus the showcase's synthetic state: a fixed
    /// address, and answers to ping, tracepath and a name lookup for any
    /// place. For the server's pages, so every field's path to a command can
    /// be seen from outside.
    pub fn showcase() -> Simulated {
        let board = Simulated { tools_answer: true, ..Simulated::new() };
        lock(&board.files).extend(SHOWCASE_FILES.iter().map(|(path, text)| (path.to_string(), text.to_string())));
        board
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

    /// `ls -1 -- <folder>`: the names of the files kept in that folder (one
    /// level deep, sorted), or the real `ls`'s failure when there are none.
    fn listing(&self, program: &str, args: &[String]) -> Option<Answer> {
        let [one, dashes, folder] = args else { return None };
        if program != "ls" || one != "-1" || dashes != "--" {
            return None;
        }
        if NOT_RECORDED_FOLDERS.contains(&folder.as_str()) {
            return Some(Answer::Failed(format!("The simulated board has no recording of `ls -1 -- {folder}`.")));
        }
        let inside = format!("{}/", folder.trim_end_matches('/'));
        let files = lock(&self.files);
        let names: Vec<&str> = files.keys().filter_map(|path| path.strip_prefix(&inside)).filter(|name| !name.contains('/')).collect();
        Some(if names.is_empty() {
            Answer::Failed(format!("`ls -1 -- {folder}` failed (exit 2): ls: cannot access '{folder}': No such file or directory"))
        } else {
            Answer::Text(names.join("\n") + "\n")
        })
    }

    /// The showcase's answer to a diagnostics tool, for any place:
    /// `ping -n -c <n> -w <s> [-I <if>] -- <place>`, `tracepath -n -m <hops>
    /// -- <place>`, `resolvectl query --legend=no -- <name>`.
    fn tool_answer(&self, program: &str, args: &[String]) -> Option<String> {
        if !self.tools_answer {
            return None;
        }
        let words: Vec<&str> = args.iter().map(String::as_str).collect();
        match (program, words.as_slice()) {
            ("ping", ["-n", "-c", count, "-w", _, .., "--", place]) => {
                let count: u32 = count.parse().ok()?;
                let mut text = format!("synthetic: the showcase board answers every ping\nPING {place} ({place}) 56(84) bytes of data.\n");
                for n in 1..=count {
                    text.push_str(&format!("64 bytes from {place}: icmp_seq={n} ttl=57 time={SHOWCASE_PING_MS} ms\n"));
                }
                text.push_str(&format!("\n--- {place} ping statistics ---\n{count} packets transmitted, {count} received, 0% packet loss, time {}ms\n", count.saturating_sub(1) * 1000));
                text.push_str(&format!("rtt min/avg/max/mdev = {SHOWCASE_PING_MS}/{SHOWCASE_PING_MS}/{SHOWCASE_PING_MS}/0.000 ms\n"));
                Some(text)
            }
            ("tracepath", ["-n", "-m", _, "--", place]) => Some(format!(
                "synthetic: the showcase board's road out\n 1?: [LOCALHOST]                      pmtu 1500\n 1:  192.168.8.1                                           2.345ms\n 2:  no reply\n 3:  {place}                                          {SHOWCASE_PING_MS}ms reached\n     Resume: pmtu 1500 hops 3 back 3\n"
            )),
            ("resolvectl", ["query", "--legend=no", "--", name]) => {
                Some(format!("{name}: {SHOWCASE_ANSWER}                      -- link: wlx020000000a90\n"))
            }
            // The blocklist's summary when lists of the owner's own are
            // named: none downloaded on the showcase board (round-4 F-31).
            ("/usr/local/bin/wickd", ["blocklist-summary", ..]) => {
                Some("built exact none\nbuilt exact6 none\nbuilt wildcard none\nkept 0\n".into())
            }
            _ => None,
        }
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
            Look::Command { program, args } => match (self.listing(program, args), Simulated::recorded(program, args)) {
                (Some(listed), _) => listed,
                (None, Some(text)) => Answer::Text(text.to_string()),
                (None, None) => match self.tool_answer(program, args) {
                    Some(text) => Answer::Text(text),
                    None => Answer::Failed(format!("The simulated board has no recording of `{}`.", look.shown())),
                },
            },
            Look::File { path } => match lock(&self.files).get(path) {
                Some(text) => Answer::Text(text.clone()),
                None => Answer::NoSuchFile,
            },
            Look::Probe(probe) => crate::probe::simulated(probe),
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

/// A job as wickd first meets it on the recorded board: its ways probed,
/// the way that runs adopted (with the settings it runs with), then one
/// look, as the job's page would make. For tests of what a job measures
/// and shows from the board's own answers.
#[cfg(test)]
pub fn looked_at(mut concept: crate::concept::Concept) -> crate::concept::Concept {
    let board = Simulated::new();
    concept.probe(&|thing| board.has(thing));
    concept.adopt(&mut |way, look| board.look(way, look));
    concept.look(&mut |way, look| board.look(way, look));
    concept
}

/// The numbers a job measures on the recorded board ([`looked_at`]), to
/// ask by key: `let on_board = on_the_board(concept()); on_board("internet")`.
#[cfg(test)]
pub fn on_the_board(concept: crate::concept::Concept) -> impl Fn(&str) -> Option<wick_core::Reading> {
    let metrics = looked_at(concept).metrics();
    move |id| metrics.iter().find(|m| m.id == id).map(|m| m.reading.clone())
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
    fn a_folder_lists_the_files_written_into_it() {
        let way =
            WayAbout { reads: &[Allow::Program { program: "ls", args: &["-1", "--", "/etc/NetworkManager/dnsmasq-shared.d"] }], ..TEST };
        let board = Simulated::new();
        let list = Look::command("ls", &["-1", "--", "/etc/NetworkManager/dnsmasq-shared.d"]);
        assert!(matches!(board.look(&way, &list), Answer::Failed(why) if why.contains("No such file")));
        let _ = board.run(&TEST, &Command::write_file("/etc/NetworkManager/dnsmasq-shared.d/b.conf", "x"));
        let _ = board.run(&TEST, &Command::write_file("/etc/NetworkManager/dnsmasq-shared.d/a.conf", "x"));
        assert_eq!(board.look(&way, &list), Answer::Text("a.conf\nb.conf\n".into()));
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

    #[test]
    fn the_showcase_answers_a_ping_to_any_place_and_says_it_is_synthetic() {
        let way = WayAbout { reads: &[crate::programs::iputils::READ_PING, crate::programs::resolvectl::READ_QUERY], ..TEST };
        let board = Simulated::showcase();
        let Answer::Text(text) = board.look(&way, &crate::programs::iputils::ping(3, 5, "9.9.9.9")) else { panic!("no answer") };
        assert!(text.starts_with("synthetic:"));
        let pinged = crate::programs::iputils::parse_ping(&text);
        assert!(pinged.is_some_and(|p| p.sent == 3 && p.answered == 3));
        assert!(
            matches!(board.look(&way, &crate::programs::resolvectl::query("example.com")), Answer::Text(t) if t.contains("192.0.2.10"))
        );
        assert!(
            matches!(Simulated::new().look(&way, &crate::programs::iputils::ping(3, 5, "9.9.9.9")), Answer::Failed(_)),
            "the recorded board stays exact"
        );
    }

    /// BB2-04: from outside, a door's field must lead to the check that
    /// decides it. On the recorded board the home network is in
    /// NetworkManager's shared mode, whose own table turns away every new
    /// connection into it, so no door can open there (on the real board
    /// too); the showcase's fixed address gets the door past "not a fixed
    /// address" to that honest reason. The rule itself is drawn in
    /// door_forwarding's own tests, on a board out of shared mode.
    #[test]
    fn on_the_showcase_a_door_to_the_printer_reaches_the_shared_mode_check() {
        let board = Simulated::showcase();
        let mut doors = crate::jobs::door_forwarding::concept();
        doors.probe(&|thing| board.has(thing));
        doors.adopt(&mut |way, look| board.look(way, look));
        doors.look(&mut |way, look| board.look(way, look));
        let proposal = doors.propose(&[("doors".to_string(), "printer tcp 9100 10.77.0.150".to_string())]);
        let says: Vec<&str> = proposal.problems().iter().map(|p| p.says.as_str()).collect();
        assert!(says.iter().all(|s| !s.contains("not a fixed address")), "{says:?}");
        assert!(says.iter().any(|s| s.contains("shared mode")), "{says:?}");
    }

    #[test]
    fn on_the_showcase_diagnostics_shows_the_tools_answer() {
        let board = Simulated::showcase();
        let mut tools = crate::jobs::diagnostics::concept();
        tools.probe(&|thing| board.has(thing));
        tools.adopt(&mut |way, look| board.look(way, look));
        let proposal = tools.propose(&[("tool".to_string(), "ping".to_string()), ("target".to_string(), "9.9.9.9".to_string())]);
        assert!(proposal.is_ready(), "{:?}", proposal.problems());
        assert!(tools.load(proposal.settings()).is_ok());
        let answers = tools.look(&mut |way, look| board.look(way, look));
        assert!(answers.iter().any(|(look, answer)| look.shown().starts_with("ping -n -c") && matches!(answer, Answer::Text(_))));
        assert!(tools.page().labels().iter().any(|l| l.contains("9.9.9.9")));
    }
}
