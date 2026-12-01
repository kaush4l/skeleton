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
//! It remembers what plans did to it, well enough that a change can be
//! walked to the end on a laptop (round-4 UI-4): files written and removed
//! (and `ls -1 -- <folder>` lists them, as the real `ls` would); tables
//! loaded with `nft -f` and dropped with `nft destroy table`, which the next
//! `nft -j list ruleset` shows beside the recorded ones; and units started
//! or stopped with `systemctl`, which `systemctl show -p ActiveState`
//! answers next. Since round-5 UI-21 it also keeps what a command writes
//! to its `--output` file (a stand-in download, a sealed backup it can open
//! again: `simulated/outputs.rs`), runs wickd's own job commands on the files it keeps,
//! remembers the NetworkManager profiles plans change, add or remove, with
//! the bridges and shared-mode tables they make (`simulated/network_manager.rs`), and
//! the extra Wi-Fi names hostapd puts on the air (`simulated/access_points.rs`)
//! and the roads `ip route replace` and `del` make or remove
//! (`simulated/roads.rs`).
//! [`WHAT_IT_PRETENDS`] says, in a few sentences for the pages, what it
//! pretends and what it still does not do. The pages say "simulated" so
//! nobody mistakes it for the board.
//!
//! Given wickd's settings folder ([`Simulated::with_settings`]), a look at
//! a file under `/etc/wick` reads that folder on the laptop, and listing
//! `/etc/wick` lists it: the jobs that read wickd's own files (backup,
//! admin access) then see what wickd really keeps. Nothing is ever written
//! there by a plan; writes stay in memory.
//!
//! Two pretend boards: [`Simulated::new`] is the recorded board exactly,
//! for tests; [`Simulated::showcase`] adds a little synthetic state so every
//! page can show a plan from outside (the server's `--machine simulated`
//! should use it): one fixed address (the printer), answers to the
//! diagnostics tools (ping, tracepath, a name lookup) for any place, each
//! saying it is synthetic in its first line, and `modinfo`'s answer for the
//! queue modules traffic shaping needs (a made-up kernel version).
//!
//! It checks every request against the asking way's declaration, like
//! the real machine (see `machine.rs`), so a plan that would be refused on
//! the board is refused here too. Every program counts as installed, unless a
//! test says otherwise ([`Simulated::without`]).

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard};

use serde_json::{json, Value};
use wick_core::{Answer, Command, Look, Thing, WayAbout};

use crate::machine::{admit_command, admit_look, bytes_from_kib, Machine, ANSWER_LIMIT, SETTINGS_FOLDER};
use crate::programs::{curl, nft, nmcli, stat, wickd};
use crate::registry::{run_job_command_on, JobFiles};

mod access_points;
mod network_manager;
mod outputs;
mod roads;

use network_manager::NetworkManager;
use outputs::Sealed;

/// What the simulated machine still only pretends, for the pages beside
/// the "simulated machine" badge.
pub const WHAT_IT_PRETENDS: &str = "The simulated machine remembers the files plans write, the firewall tables they load (their chains, and each rule by its comment, with no counters), the services they start or stop, the roads they make or remove, and the NetworkManager profiles they change, add or remove (with a new bridge's address). It fetches and seals nothing: a download is a stand-in of three documentation names, and a sealed backup opens only here. Everything else answers as recorded on the board: a Wi-Fi setting, or an address or a route set any other way, reads back as it was.";

/// The board's clock when the recordings were made (the time in
/// timedatectl.txt), as `date -u` prints it. Synthetic. A file a plan
/// writes on the simulated machine was written at this time (`stat`).
const LAB_CLOCK: &str = "2026-12-01T00:35:58Z";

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
    // Synthetic: the kernel's default for skipping a road whose link is
    // down (fixtures/README.md).
    ("/proc/sys/net/ipv4/conf/all/ignore_routes_with_linkdown", "0\n"),
    // Synthetic: rsyslog is installed on the board (recorded in
    // board-tools.txt, 2026-12-01); its main file, cut to the line wick
    // relies on.
    ("/etc/rsyslog.conf", "# synthetic: Ubuntu 24.04's /etc/rsyslog.conf, cut to the include line\n$IncludeConfig /etc/rsyslog.d/*.conf\n"),
    // Synthetic (round-4 LN-5): sshd listens on port 22 in the recorded
    // `ss` answer, so openssh-server is installed; its main file was not
    // recorded. Ubuntu 24.04's, cut to the include line wick relies on.
    ("/etc/ssh/sshd_config", "# synthetic: Ubuntu 24.04's /etc/ssh/sshd_config, cut to the include line\nInclude /etc/ssh/sshd_config.d/*.conf\n"),
    // Synthetic: the accounts of an Ubuntu 24.04 install, cut to root and
    // the first user (`ubuntu`, as its images name it), so the lab can plan
    // SSH keys. Not the board's.
    ("/etc/passwd", "# synthetic: an Ubuntu 24.04 account list, cut to root and the first user\nroot:x:0:0:root:/root:/bin/bash\nubuntu:x:1000:1000:Ubuntu:/home/ubuntu:/bin/bash\n"),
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

/// The queue modules a stock Ubuntu 24.04 kernel ships (linux-modules),
/// which the showcase's `modinfo -F filename` answers for (round-4 LN-6:
/// `modinfo` was not recorded on the board).
const SHOWCASE_MODULES: &[&str] = &["sch_cake", "sch_htb", "sch_fq_codel", "ifb", "act_mirred", "cls_matchall"];

/// Where the showcase says a module's file is: a made-up kernel version.
const SHOWCASE_MODULE_FOLDER: &str = "/lib/modules/6.8.0-synthetic/kernel/net/sched";

/// The round trip the showcase's ping reports, in milliseconds (made up).
const SHOWCASE_PING_MS: &str = "12.4";

/// What the showcase's sites answer an HTTPS health check: a success, in
/// curl's seconds (made up, F-53).
const SHOWCASE_HTTPS_ANSWER: &str = "200 0.0124";

/// The address the showcase's name lookup answers with: TEST-NET-1, a
/// documentation address (RFC 5737), so nobody mistakes it for a real one.
const SHOWCASE_ANSWER: &str = "192.0.2.10";

/// The pretend board.
pub struct Simulated {
    files: Mutex<BTreeMap<String, String>>,
    /// wick's tables loaded by `nft -f`, by name, each with its text from
    /// the file it was loaded from.
    tables: Mutex<BTreeMap<String, String>>,
    /// Units a plan started or stopped, with the state systemd would
    /// report now (`active`, `inactive`).
    units: Mutex<BTreeMap<String, &'static str>>,
    /// The NetworkManager profiles plans changed, added or removed.
    network: Mutex<NetworkManager>,
    /// The backups `gpg` sealed, by file, so one can be opened again.
    sealed: Mutex<BTreeMap<String, Sealed>>,
    /// The extra Wi-Fi names hostapd put on the air, by radio.
    access_points: Mutex<BTreeMap<String, Vec<access_points::Bss>>>,
    /// The roads plans made or removed (`ip route replace`, `del`).
    roads: Mutex<roads::Roads>,
    ran: Mutex<Vec<Command>>,
    fail_when: Mutex<Vec<String>>,
    missing: Vec<Thing>,
    /// Answer the diagnostics tools for any place (the showcase).
    tools_answer: bool,
    /// wickd's settings folder on the laptop, read for `/etc/wick`.
    settings: Option<PathBuf>,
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
            tables: Mutex::new(BTreeMap::new()),
            units: Mutex::new(BTreeMap::new()),
            network: Mutex::new(NetworkManager::default()),
            sealed: Mutex::new(BTreeMap::new()),
            access_points: Mutex::new(BTreeMap::new()),
            roads: Mutex::new(roads::Roads::default()),
            ran: Mutex::new(Vec::new()),
            fail_when: Mutex::new(Vec::new()),
            missing: Vec::new(),
            tools_answer: false,
            settings: None,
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

    /// Read `/etc/wick` from wickd's own settings folder (`--settings`), so
    /// the jobs that read wickd's files see the ones it keeps (UI-4).
    pub fn with_settings(self, folder: &Path) -> Simulated {
        Simulated { settings: Some(folder.to_path_buf()), ..self }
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
        let mut names: Vec<String> =
            files.keys().filter_map(|path| path.strip_prefix(&inside)).filter(|name| !name.contains('/')).map(String::from).collect();
        names.extend(self.on_laptop(folder).map(|folder| files_in(&folder)).unwrap_or_default());
        names.sort();
        names.dedup();
        Some(if names.is_empty() {
            Answer::Failed(format!("`ls -1 -- {folder}` failed (exit 2): ls: cannot access '{folder}': No such file or directory"))
        } else {
            Answer::Text(names.join("\n") + "\n")
        })
    }

    /// The showcase's answer to a diagnostics tool, for any place:
    /// `ping -n -c <n> -w <s> [-I <if>] -- <place>`, `tracepath -n -m <hops>
    /// -- <place>`, `resolvectl query --legend=no -- <name>`; and to
    /// `modinfo -F filename <module>` for the queue modules.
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
            // modinfo prints only the path; the kernel version in it says
            // it is synthetic.
            ("modinfo", ["-F", "filename", module]) if SHOWCASE_MODULES.contains(module) => {
                Some(format!("{SHOWCASE_MODULE_FOLDER}/{module}.ko.zst\n"))
            }
            // An HTTPS health check (F-53): every site answers, as every
            // place answers a ping.
            ("curl", ["--disable", .., url]) if url.starts_with("https://") => Some(SHOWCASE_HTTPS_ANSWER.to_string()),
            _ => None,
        }
    }

    fn recorded(program: &str, args: &[String]) -> Option<&'static str> {
        RECORDED.iter().find(|(argv, _)| argv[0] == program && argv[1..] == *args).map(|(_, text)| *text)
    }

    /// Where a path under `/etc/wick` is on the laptop, when wickd's
    /// settings folder was given. A path that climbs out (`..`) has none.
    fn on_laptop(&self, path: &str) -> Option<PathBuf> {
        let folder = self.settings.as_ref()?;
        let rest = path.strip_prefix(SETTINGS_FOLDER)?;
        if !(rest.is_empty() || rest.starts_with('/')) || rest.split('/').any(|part| part == "..") {
            return None;
        }
        Some(folder.join(rest.trim_start_matches('/')))
    }

    /// A file: the one a plan wrote, else wickd's own on the laptop.
    fn file_answer(&self, path: &str) -> Answer {
        if let Some(text) = lock(&self.files).get(path) {
            return Answer::Text(text.clone());
        }
        let Some(file) = self.on_laptop(path) else { return Answer::NoSuchFile };
        match std::fs::metadata(&file) {
            Ok(meta) if meta.len() as usize > bytes_from_kib(ANSWER_LIMIT.default) => {
                Answer::Failed(format!("{path} is larger than wickd reads."))
            }
            Ok(meta) if meta.is_file() => match std::fs::read_to_string(&file) {
                Ok(text) => Answer::Text(text),
                Err(e) => Answer::Failed(format!("{path} could not be read: {e}")),
            },
            _ => Answer::NoSuchFile,
        }
    }

    /// `nft -j list ruleset`: the recorded rules, with the tables plans
    /// loaded since in place of any recorded table of the same name.
    fn ruleset(&self) -> String {
        let recorded = include_str!("../fixtures/board/nft-ruleset.json");
        let tables = lock(&self.tables);
        let network = lock(&self.network);
        let gone: Vec<String> = network.no_longer_shared(&|name| self.interface_of(name)).iter().map(|i| shared_table(i)).collect();
        if tables.is_empty() && gone.is_empty() && network.shared_tables(&[]).is_empty() {
            return recorded.to_string();
        }
        let Ok(mut root) = serde_json::from_str::<Value>(recorded) else { return recorded.to_string() };
        let Some(Value::Array(items)) = root.get_mut("nftables") else { return recorded.to_string() };
        let shared = |item: &Value, name: &str| belongs_to_family(item, SHARED_FAMILY, name);
        let template: Vec<Value> = items.iter().filter(|item| shared(item, &shared_table(nmcli::HOME_BRIDGE))).cloned().collect();
        items.retain(|item| !tables.keys().any(|name| belongs_to(item, name)) && !gone.iter().any(|name| shared(item, name)));
        items.extend(network.shared_tables(&template));
        for (name, text) in tables.iter() {
            items.extend(table_as_json(name, text));
        }
        root.to_string()
    }

    /// The recorded roads of one family (`ip -j -4|-6 route show table all`).
    fn recorded_roads(ipv6: bool) -> Option<&'static str> {
        let family = if ipv6 { "-6" } else { "-4" };
        Simulated::recorded("ip", &["-j", family, "route", "show", "table", "all"].map(String::from))
    }

    /// A recorded NetworkManager profile, by name, from the recorded list.
    fn recorded_profile(name: &str) -> Option<nmcli::Profile> {
        nmcli::parse_list(include_str!("../fixtures/board/nmcli-connections-files.txt")).into_iter().find(|p| p.name == name)
    }

    /// The interface a recorded NetworkManager profile is active on.
    fn interface_of(&self, profile: &str) -> Option<String> {
        Simulated::recorded_profile(profile)?.device
    }

    /// Remember what a command does to what this board keeps (UI-4,
    /// UI-21): tables, units, NetworkManager profiles, the file a command
    /// writes and what wickd's own job commands write. Files a plan writes
    /// itself are kept by [`Machine::run`]. An `Err` is the program's own
    /// failure.
    fn remember(&self, program: &str, args: &[String]) -> Result<(), String> {
        let words: Vec<&str> = args.iter().map(String::as_str).collect();
        match (program, words.as_slice()) {
            ("curl", _) => {
                lock(&self.files).extend(outputs::download(&words));
            }
            ("ip", _) => lock(&self.roads).run(&words, &Simulated::recorded_roads),
            ("gpg", _) => outputs::gpg(&words, &mut lock(&self.files), &mut lock(&self.sealed))?,
            ("nmcli", _) => {
                lock(&self.network).run(&words)?;
            }
            (wickd::PATH, _) => {
                run_job_command_on(args, &Kept(&self.files)).transpose()?;
            }
            ("nft", ["-f", path]) => {
                let text = lock(&self.files).get(*path).cloned().unwrap_or_default();
                lock(&self.tables).extend(tables_in(&text));
            }
            ("nft", ["destroy" | "delete", "table", family, name]) if *family == nft::FAMILY => {
                lock(&self.tables).remove(*name);
            }
            ("systemctl", [verb, rest @ ..]) => {
                let units = rest.iter().filter(|word| !word.starts_with('-'));
                let state = match (*verb, rest.contains(&"--now")) {
                    ("start" | "restart" | "reload", _) | ("enable", true) => "active",
                    ("stop", _) | ("disable", true) => "inactive",
                    _ => return Ok(()),
                };
                for unit in units {
                    self.on_the_air(unit, state == "active");
                    lock(&self.units).insert(unit.to_string(), state);
                }
            }
            _ => {}
        }
        Ok(())
    }

    /// hostapd's extra Wi-Fi names come on the air from its file when its
    /// unit starts, and go when it stops.
    fn on_the_air(&self, unit: &str, started: bool) {
        let Some(radio) = unit.strip_prefix("hostapd@").and_then(|rest| rest.strip_suffix(".service")) else { return };
        let file = lock(&self.files).get(&format!("/etc/hostapd/{radio}.conf")).cloned().unwrap_or_default();
        let names = if started { access_points::in_file(&file) } else { Vec::new() };
        lock(&self.access_points).insert(radio.to_string(), names);
    }

    /// Every extra Wi-Fi name on the air now.
    fn extra_names(&self) -> Vec<access_points::Bss> {
        lock(&self.access_points).values().flatten().cloned().collect()
    }

    /// The answer to a look at what this board keeps, read back as plans
    /// left it (UI-4, UI-21): a unit's state, a file's time, wickd's own
    /// job commands on the files kept here, a NetworkManager profile or
    /// list, the interfaces with the bridges plans added, and the clock.
    /// `None`: the board answers as recorded.
    fn kept_answer(&self, program: &str, args: &[String]) -> Option<Answer> {
        let words: Vec<&str> = args.iter().map(String::as_str).collect();
        let text = match (program, words.as_slice()) {
            ("systemctl", ["show", "-p", "ActiveState", "--value", unit]) => format!("{}\n", lock(&self.units).get(*unit)?),
            ("stat", ["--format=%Y", path]) if lock(&self.files).contains_key(*path) => {
                format!("{}\n", stat::seconds_since_1970(LAB_CLOCK)?)
            }
            ("date", ["-u", "+%Y-%m-%dT%H:%M:%SZ"]) => format!("{LAB_CLOCK}\n"),
            (wickd::PATH, _) => {
                return run_job_command_on(args, &Kept(&self.files)).map(|done| done.map_or_else(Answer::Failed, Answer::Text))
            }
            ("nmcli", _) => return self.profiles_answer(program, args),
            ("ip", ["-j", "addr" | "link"]) => {
                let recorded = Simulated::recorded(program, args)?;
                let network = lock(&self.network);
                let gone = network.deleted_interfaces(&|name| self.interface_of(name));
                let with_addresses = words[1] == "addr";
                let interfaces = network.interfaces(recorded, with_addresses, &|interface| gone.iter().any(|g| g == interface));
                access_points::with_interfaces(&interfaces, &self.extra_names(), with_addresses)
            }
            ("ip", ["-j", family @ ("-4" | "-6"), "route", "show", "table", "all"]) => {
                let ipv6 = *family == "-6";
                lock(&self.roads).answer(Simulated::recorded_roads(ipv6)?, ipv6)
            }
            ("iw", ["dev"]) => access_points::iw_devices(Simulated::recorded(program, args)?, &self.extra_names()),
            _ => return None,
        };
        Some(Answer::Text(text))
    }

    /// nmcli's answer for the profiles and devices, with what plans changed.
    fn profiles_answer(&self, program: &str, args: &[String]) -> Option<Answer> {
        let words: Vec<&str> = args.iter().map(String::as_str).collect();
        let network = lock(&self.network);
        let recorded = Simulated::recorded(program, args);
        match words.as_slice() {
            ["-t", "-f", nmcli::LIST_FIELDS, "connection", "show"] => Some(Answer::Text(network.list(recorded?))),
            ["-t", "-f", nmcli::DEVICE_LIST_FIELDS, "device"] => Some(Answer::Text(network.devices(recorded?))),
            ["-t", "-f", fields, "connection", "show", name] if network.touched(name) => {
                Some(network.show(fields, name, recorded)?.map_or_else(Answer::Failed, Answer::Text))
            }
            _ => None,
        }
    }
}

/// The files this board keeps, as a job's own command reads and writes
/// them (`wickd blocklist-build`): the same memory plans write into.
struct Kept<'a>(&'a Mutex<BTreeMap<String, String>>);

impl JobFiles for Kept<'_> {
    fn read(&self, path: &str) -> Result<Option<String>, String> {
        Ok(lock(self.0).get(path).cloned())
    }

    fn write(&self, path: &str, text: &str) -> Result<(), String> {
        lock(self.0).insert(path.to_string(), text.to_string());
        Ok(())
    }

    fn remove(&self, path: &str) -> Result<(), String> {
        lock(self.0).remove(path);
        Ok(())
    }
}

/// The family of NetworkManager's shared-mode tables.
const SHARED_FAMILY: &str = "ip";

/// NetworkManager's shared-mode table for one interface.
fn shared_table(interface: &str) -> String {
    format!("nm-shared-{interface}")
}

/// The plain files in a folder on the laptop, by name.
fn files_in(folder: &Path) -> Vec<String> {
    let Ok(entries) = std::fs::read_dir(folder) else { return Vec::new() };
    entries
        .flatten()
        .filter(|entry| entry.file_type().is_ok_and(|kind| kind.is_file()))
        .filter_map(|entry| entry.file_name().into_string().ok())
        .collect()
}

// ---- Tables a plan loaded, as `nft -j list ruleset` shows them -------------

/// Is this item of the ruleset (a table, chain, rule or set) part of wick's
/// table with this name?
fn belongs_to(item: &Value, name: &str) -> bool {
    belongs_to_family(item, nft::FAMILY, name)
}

/// [`belongs_to`] for a table of any family (NetworkManager's are `ip`).
fn belongs_to_family(item: &Value, family: &str, name: &str) -> bool {
    item.as_object().and_then(|object| object.values().next()).is_some_and(|inner| {
        let field = |key: &str| inner.get(key).and_then(Value::as_str);
        field("family") == Some(family) && (field("table") == Some(name) || (item.get("table").is_some() && field("name") == Some(name)))
    })
}

/// Every `table inet <name> { ... }` block in a file `nft -f` loads, by
/// name. wick writes each block with its closing brace alone at the start
/// of a line (`nft::table_text`).
fn tables_in(text: &str) -> Vec<(String, String)> {
    let mut found = Vec::new();
    let mut open: Option<(String, String)> = None;
    for line in text.lines() {
        if let Some((name, body)) = open.as_mut() {
            if line == "}" {
                found.push((std::mem::take(name), std::mem::take(body)));
                open = None;
            } else {
                body.push_str(line);
                body.push('\n');
            }
        } else if let Some(name) = line.strip_prefix(&format!("table {} ", nft::FAMILY)).and_then(|rest| rest.strip_suffix(" {")) {
            open = Some((name.trim().to_string(), String::new()));
        }
    }
    found
}

/// One loaded table as nftables' JSON: the table, each chain with its
/// hook, priority and policy, each set with the elements written on one
/// line, and each rule with its comment. A rule's statements are written
/// out only for the masquerade lines address sharing writes
/// ([`statements`]); every other rule has none, which the drift check
/// does not judge (`nft::body_agrees`).
fn table_as_json(name: &str, text: &str) -> Vec<Value> {
    let family = nft::FAMILY;
    let mut items = vec![json!({"table": {"family": family, "name": name, "handle": 1}})];
    let mut chain: Option<String> = None;
    for line in text.lines().map(str::trim) {
        if let Some(opened) = line.strip_prefix("chain ").and_then(|rest| rest.strip_suffix(" {")) {
            chain = Some(opened.to_string());
            items.push(json!({"chain": {"family": family, "table": name, "name": opened, "handle": items.len()}}));
        } else if let Some(set) = line.strip_prefix("set ").and_then(|rest| rest.strip_suffix(" {")) {
            chain = None;
            items.push(json!({"set": {"family": family, "table": name, "name": set, "handle": items.len()}}));
        } else if line == "}" {
            chain = None;
        } else if let Some(elements) = line.strip_prefix("elements = {").and_then(|rest| rest.strip_suffix('}')) {
            let values: Vec<Value> = elements.split(',').map(str::trim).filter(|v| !v.is_empty()).map(|v| json!(v)).collect();
            if let Some(Value::Object(set)) = items.last_mut().and_then(|item| item.get_mut("set")) {
                set.insert("elem".into(), Value::Array(values));
            }
        } else if line.starts_with("type ") && line.contains(" hook ") {
            if let Some(Value::Object(head)) = items.last_mut().and_then(|item| item.get_mut("chain")) {
                head.extend(chain_head(line));
            }
        } else if let (Some(chain), false) = (&chain, line.is_empty() || line.starts_with('#') || line.starts_with("policy ")) {
            let (statements, comment) = match line.split_once("comment \"") {
                Some((statements, rest)) => (statements.trim(), rest.split_once('"').map(|(c, _)| c.to_string())),
                None => (line, None),
            };
            let mut rule =
                json!({"family": family, "table": name, "chain": chain, "handle": items.len(), "expr": statements_of(statements)});
            if let (Some(comment), Value::Object(fields)) = (comment, &mut rule) {
                fields.insert("comment".into(), json!(comment));
            }
            items.push(json!({ "rule": rule }));
        }
    }
    items
}

/// A chain's head line (`type filter hook input priority filter; policy
/// drop;`) as the JSON fields nftables lists it with.
fn chain_head(line: &str) -> serde_json::Map<String, Value> {
    let words: Vec<&str> = line.split(|c: char| c.is_whitespace() || c == ';').filter(|w| !w.is_empty()).collect();
    let after = |key: &str| words.iter().position(|w| *w == key).and_then(|at| words.get(at + 1)).copied();
    let mut head = serde_json::Map::new();
    for (key, field) in [("type", "type"), ("hook", "hook"), ("policy", "policy")] {
        if let Some(value) = after(key) {
            head.insert(field.into(), json!(value));
        }
    }
    head.insert("prio".into(), json!(after("priority").map_or(0, priority_number)));
    head
}

/// nftables' named priorities (nft(8), "CHAIN PRIORITIES"), as numbers.
fn priority_number(word: &str) -> i64 {
    match word {
        "raw" => -300,
        "mangle" => -150,
        "dstnat" => -100,
        "filter" => 0,
        "security" => 50,
        "srcnat" => 100,
        other => other.parse().unwrap_or(0),
    }
}

/// The statements of a simple line, as `nft -j` lists them: matches on
/// `meta <key>`, `iifname`, `oifname`, `ip`/`ip6 saddr`/`daddr`, a
/// protocol's `dport` or `sport` (`tcp`, `udp`, `th`), `icmp`/`icmpv6
/// type` and `ct state`, then one verdict (`accept`, `drop`, `return`,
/// `masquerade`, `reject` with its reason, `jump` or `goto` a chain). The
/// pages read the masquerade lines and the interfaces each table names
/// (UI-21: the gatekeeper's guest zone) back from these. A line with a word
/// this does not know gives no statements, which the drift check does not
/// judge.
fn statements_of(line: &str) -> Value {
    let words: Vec<&str> = line.split_whitespace().collect();
    let mut statements = Vec::new();
    let mut at = 0;
    while at < words.len() {
        if let Some(verdict) = verdict_of(&words[at..]) {
            statements.push(verdict);
            return Value::Array(statements);
        }
        let Some(&next) = words.get(at + 1) else { return json!([]) };
        let (left, step) = match (words[at], next) {
            ("meta", key) => (json!({"meta": {"key": key}}), 2),
            (key @ ("iifname" | "oifname"), _) => (json!({"meta": {"key": key}}), 1),
            (protocol @ ("ip" | "ip6"), field @ ("saddr" | "daddr")) => (json!({"payload": {"protocol": protocol, "field": field}}), 2),
            (protocol @ ("tcp" | "udp" | "th"), field @ ("dport" | "sport")) => {
                (json!({"payload": {"protocol": protocol, "field": field}}), 2)
            }
            (protocol @ ("icmp" | "icmpv6"), "type") => (json!({"payload": {"protocol": protocol, "field": "type"}}), 2),
            ("ct", "state") => (json!({"ct": {"key": "state"}}), 2),
            _ => return json!([]),
        };
        at += step;
        let op = if words.get(at) == Some(&"!=") {
            at += 1;
            "!="
        } else {
            "=="
        };
        let Some((right, used)) = value_at(&words[at..]) else { return json!([]) };
        at += used;
        statements.push(json!({"match": {"op": op, "left": left, "right": right}}));
    }
    json!([])
}

/// The verdict that ends a line, if `words` are one: the whole rest of it.
fn verdict_of(words: &[&str]) -> Option<Value> {
    Some(match words {
        [word @ ("accept" | "drop" | "return" | "masquerade")] => json!({ *word: null }),
        ["reject"] => json!({"reject": null}),
        ["reject", "with", "tcp", "reset"] => json!({"reject": {"type": "tcp reset"}}),
        ["reject", "with", kind, reason] => json!({"reject": {"type": kind, "expr": reason}}),
        [word @ ("jump" | "goto"), chain] => json!({ *word: {"target": chain} }),
        _ => return None,
    })
}

/// One value of a match and how many words it took: a quoted name, a set
/// of them (`{ "a", "b" }`), an address or a prefix, or a word.
fn value_at(words: &[&str]) -> Option<(Value, usize)> {
    let first = *words.first()?;
    if first == "{" {
        let end = words.iter().position(|w| *w == "}")?;
        let items: Vec<Value> = words[1..end].iter().map(|w| one_value(w.trim_end_matches(','))).collect();
        return Some((json!({"set": items}), end + 1));
    }
    Some((one_value(first), 1))
}

fn one_value(word: &str) -> Value {
    if let Ok(number) = word.parse::<u64>() {
        return json!(number);
    }
    let word = word.trim_matches('"');
    match word.split_once('/') {
        Some((addr, len)) => match len.parse::<u8>() {
            Ok(len) => json!({"prefix": {"addr": addr, "len": len}}),
            Err(_) => json!(word),
        },
        None => json!(word),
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
            Look::Command { .. } if *look == nft::ruleset() => Answer::Text(self.ruleset()),
            Look::Command { program, args } => self
                .listing(program, args)
                .or_else(|| self.kept_answer(program, args))
                .or_else(|| Simulated::recorded(program, args).map(|text| Answer::Text(text.to_string())))
                .or_else(|| self.tool_answer(program, args).map(Answer::Text))
                .unwrap_or_else(|| Answer::Failed(format!("The simulated board has no recording of `{}`.", look.shown()))),
            Look::File { path } => self.file_answer(path),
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
            Command::Run { program, args, .. } => self.remember(program, args)?,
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

    /// A job on this board, as wickd holds it: its ways probed, what runs
    /// adopted, one look.
    fn held(board: &Simulated, concept: crate::concept::Concept) -> crate::concept::Concept {
        let mut concept = concept;
        concept.probe(&|thing| board.has(thing));
        concept.adopt(&mut |way, look| board.look(way, look));
        concept.look(&mut |way, look| board.look(way, look));
        concept
    }

    /// Propose, apply on this board, keep: the concept then holds the new
    /// settings and looks again, as wickd does after Keep.
    fn kept(board: &Simulated, concept: crate::concept::Concept, typed: &[(&str, &str)]) -> crate::concept::Concept {
        let mut concept = held(board, concept);
        let typed: Vec<(String, String)> = typed.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect();
        let proposal = concept.propose(&typed);
        assert!(proposal.is_ready(), "{:?}", proposal.problems());
        let way = proposal.way().copied().or(concept.way()).unwrap_or(TEST);
        let (journal, pending) = (crate::journal::Journal::in_memory(), crate::applier::Pending::nowhere());
        crate::applier::apply(board, &journal, &pending, "p-test", &way, proposal.plan()).unwrap_or_else(|f| panic!("{}", f.says));
        assert!(concept.load(proposal.settings()).is_ok());
        concept.look(&mut |way, look| board.look(way, look));
        concept
    }

    fn page_words(concept: &crate::concept::Concept) -> String {
        concept.page().labels().join(" | ")
    }

    /// UI-4 (a): a kept gatekeeper runs on the showcase, so its page does
    /// not say the table was changed by hand, and wickd's guard check (the
    /// one that lets high-impact plans apply) sees it running.
    #[test]
    fn a_kept_gatekeeper_runs_on_the_showcase_and_nobody_changed_it_by_hand() {
        let board = Simulated::showcase();
        let gatekeeper = kept(&board, crate::jobs::gatekeeper::concept(), &[("on", "on")]);
        let words = page_words(&gatekeeper);
        assert!(!words.contains("changed by hand") && !words.contains("not loaded"), "{words}");
        let way = gatekeeper.way().unwrap_or(TEST);
        let Answer::Text(text) = board.look(&way, &crate::programs::nft::ruleset()) else { panic!("no ruleset") };
        let ruleset = crate::programs::nft::parse_ruleset(&text).unwrap_or_default();
        assert!(crate::firewall::guards_inbound(&ruleset), "the guard's drop policies run");
        assert!(ruleset.has_table("ip", "nm-shared-br-wick"), "the recorded tables stay");
    }

    /// UI-4 (b): once the address pool lends with its own dnsmasq and
    /// address sharing shares with wick's table, the home network's two
    /// steps are done and it may leave shared mode.
    #[test]
    fn on_the_showcase_the_home_networks_shared_mode_steps_can_be_done() {
        let board = Simulated::showcase();
        let pool = [("way", "dnsmasq"), ("first", "10.77.0.100"), ("last", "10.77.0.200"), ("lease_seconds", "7200")];
        kept(&board, crate::jobs::address_pool::concept(), &pool);
        let sharing =
            kept(&board, crate::jobs::address_sharing::concept(), &[("way", "wick-table"), ("share", "on"), ("networks", "br-wick")]);
        assert!(!page_words(&sharing).contains("changed by hand"), "{}", page_words(&sharing));
        let home = held(&board, crate::jobs::home_network::concept());
        let words = page_words(&home);
        assert_eq!(words.matches("| done |").count(), 2, "steps 1 and 2 are done: {words}");
        assert!(words.contains("Steps 1 and 2 run: it can be planned now"), "{words}");
        let routed = home.propose(&[("way".to_string(), "nm-routed".to_string())]);
        let says: Vec<&str> = routed.problems().iter().map(|p| p.says.as_str()).collect();
        assert!(says.iter().all(|s| !s.contains("Step 1 first") && !s.contains("Step 2 first")), "{says:?}");
    }

    /// UI-4 (c): with wickd's settings folder given, `/etc/wick` is that
    /// folder, so the backup job finds the job files there.
    #[test]
    fn with_a_settings_folder_backup_finds_the_job_files_and_makes_a_plan() {
        let folder = std::env::temp_dir().join(format!("wick-simulated-settings-{}", std::process::id()));
        let _ = std::fs::create_dir_all(&folder);
        let _ = std::fs::write(folder.join("system.json"), "{}\n");
        let board = Simulated::showcase().with_settings(&folder);
        let backup = held(&board, crate::jobs::backup::concept());
        let typed = [("task", "save"), ("name", "first"), ("passphrase", "a long enough passphrase for a test")];
        let typed: Vec<(String, String)> = typed.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect();
        let proposal = backup.propose(&typed);
        let says: Vec<&str> = proposal.problems().iter().map(|p| p.says.as_str()).collect();
        assert!(says.iter().all(|s| !s.contains("No job settings files")), "{says:?}");
        let files = backup.metrics().into_iter().find(|m| m.id == "settings_files").map(|m| format!("{:?}", m.reading));
        let _ = std::fs::remove_dir_all(&folder);
        assert!(files.is_some_and(|f| f.contains('1')), "one job file found");
    }

    /// LN-6: `modinfo` was not recorded, so traffic shaping could not
    /// tell whether the kernel has its queues; the showcase answers for
    /// the modules a stock Ubuntu 24.04 kernel ships, and a plan is made.
    #[test]
    fn on_the_showcase_traffic_shaping_can_be_planned() {
        let board = Simulated::showcase();
        let shaping = held(&board, crate::jobs::traffic_shaping::concept());
        let proposal = shaping.propose(&[("upload_kbit".to_string(), "20000".to_string())]);
        assert!(proposal.is_ready() && !proposal.plan().is_empty(), "{:?}", proposal.problems());
        assert!(!page_words(&shaping).contains("could not tell"), "{}", page_words(&shaping));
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

    /// UI-21, ad block: the fetch's download is remembered, so the second
    /// plan builds the blocked names from it, and after Keep the page says
    /// the shield is on.
    #[test]
    fn on_the_showcase_ad_block_fetches_then_blocks() {
        let board = Simulated::showcase();
        kept(&board, crate::jobs::blocklist::concept(), &[("list_stevenblack", "on")]);
        let again = held(&board, crate::jobs::blocklist::concept());
        assert!(!page_words(&again).contains("not fetched yet"), "{}", page_words(&again));
        let shield = kept(&board, crate::jobs::blocklist::concept(), &[("list_stevenblack", "on")]);
        let built = board.file(crate::jobs::blocklist::build::HOSTS_FILE).unwrap_or_default();
        assert!(built.contains("ads.example.com"), "{built}");
        let words = page_words(&shield);
        assert!(words.contains("| on |") && !words.contains("not in use yet"), "{words}");
    }

    /// UI-21, backup: the sealed copy gpg writes is remembered, so the
    /// list has it, and it opens with its passphrase only.
    #[test]
    fn on_the_showcase_a_backup_made_is_listed_and_opens() {
        let folder = std::env::temp_dir().join(format!("wick-simulated-backup-{}", std::process::id()));
        let _ = std::fs::create_dir_all(&folder);
        let _ = std::fs::write(folder.join("system.json"), "{}\n");
        let board = Simulated::showcase().with_settings(&folder);
        let phrase = "a long enough passphrase for a test";
        let typed = [("task", "save"), ("name", "first"), ("passphrase", phrase), ("passphrase_again", phrase)];
        kept(&board, crate::jobs::backup::concept(), &typed);
        let words = page_words(&held(&board, crate::jobs::backup::concept()));
        let typed = [("task", "open"), ("name", "first"), ("passphrase", phrase), ("passphrase_again", phrase)];
        kept(&board, crate::jobs::backup::concept(), &typed);
        let opened = board.file(crate::jobs::backup::OPENED);
        let _ = std::fs::remove_dir_all(&folder);
        assert!(words.contains("(1 of at most 10)"), "{words}");
        assert!(opened.is_some_and(|copy| copy.contains("wick-backup")), "the copy opens");
    }

    /// UI-21, a door: once the home network leaves NetworkManager's shared
    /// mode (steps 1 to 3 kept), NetworkManager's table is gone and a door
    /// to a fixed address is planned and kept.
    #[test]
    fn on_the_showcase_a_door_opens_after_the_three_shared_mode_steps() {
        let board = Simulated::showcase();
        let pool = [("way", "dnsmasq"), ("first", "10.77.0.100"), ("last", "10.77.0.200"), ("lease_seconds", "7200")];
        kept(&board, crate::jobs::address_pool::concept(), &pool);
        kept(&board, crate::jobs::address_sharing::concept(), &[("way", "wick-table"), ("share", "on"), ("networks", "br-wick")]);
        kept(&board, crate::jobs::home_network::concept(), &[("way", "nm-routed")]);
        let home = held(&board, crate::jobs::home_network::concept());
        assert_eq!(home.way().map(|w| w.id), Some("nm-routed"), "{}", page_words(&home));
        let doors = kept(&board, crate::jobs::door_forwarding::concept(), &[("doors", "game tcp 25565 10.77.0.150")]);
        assert!(page_words(&doors).contains("game"), "{}", page_words(&doors));
    }

    /// UI-21, the guest network: the bridge a plan adds is there with its
    /// address and NetworkManager's shared table, so the guest page has
    /// every part and the guest Wi-Fi is planned and kept.
    #[test]
    fn on_the_showcase_the_guest_network_can_be_made_to_the_end() {
        let board = Simulated::showcase();
        kept(&board, crate::jobs::guest_network::concept(), &[("on", "on")]);
        kept(&board, crate::jobs::home_network::concept(), &[("networks", "guest 10.78.0.1/24")]);
        kept(&board, crate::jobs::gatekeeper::concept(), &[("on", "on"), ("guest", "br-guest")]);
        let wifi = [("guest_on", "on"), ("guest_name", "wick-guest"), ("guest_password", "a long guest password")];
        kept(&board, crate::jobs::wireless_network::concept(), &wifi);
        let words = page_words(&held(&board, crate::jobs::guest_network::concept()));
        assert_eq!(words.matches("| there |").count(), 5, "every part is there: {words}");
        assert!(words.contains("10.78.0.1/24"), "{words}");
    }

    /// NET-24 on the showcase (the firewall lane's need): a road a kept
    /// plan made is read back, so a network behind a home device is inside
    /// for the jobs that read the roads, and a plan again has nothing to do.
    #[test]
    fn on_the_showcase_a_road_a_plan_made_is_read_back() {
        let board = Simulated::showcase();
        // With its connection named: the kernel always names one, and road
        // map compares the whole road (a road without `out` is planned again
        // on the board too; written down for the road map's owner).
        let road = [("roads", "192.168.50.0/24 via 10.77.0.20 out br-wick")];
        kept(&board, crate::jobs::road_map::concept(), &road);
        let way = crate::jobs::road_map::concept().way().unwrap_or(TEST);
        let Answer::Text(text) = board.look(&way, &crate::programs::ip::routes_v4()) else { panic!("no roads") };
        let roads = crate::programs::ip::parse_routes(&text, false).unwrap_or_default();
        let made = roads.iter().find(|r| r.dst == "192.168.50.0/24");
        assert!(made.is_some_and(|r| r.dev.as_deref() == Some("br-wick") && r.protocol.as_deref() == Some("static")), "{text}");
        let again = held(&board, crate::jobs::road_map::concept());
        let typed: Vec<(String, String)> = road.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect();
        let plan = again.propose(&typed);
        assert!(
            plan.plan().is_empty(),
            "{:?}",
            plan.plan().steps.iter().map(|s| s.commands.iter().map(Command::shown).collect::<Vec<_>>()).collect::<Vec<_>>()
        );
    }
}
