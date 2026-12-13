//! What Linux programs print, turned into Rust values.
//!
//! One file per program the ways read from. Each file holds three things
//! for every question it can answer: the allowance a way puts in its
//! declaration (`Allow`), the question itself (`Look`), and a strict parser
//! for the answer, tested against the outputs recorded on the board.
//!
//! - [`apt`]: Ubuntu's package tool: waiting updates, automatic updates,
//!   package servers. Text.
//! - [`conntrack`]: the kernel's connection tracking table: how full it is,
//!   and the conversations in it (`/proc`). Text.
//! - [`ip`]: iproute2 (`ip -j ...`): addresses, routes, neighbours. JSON.
//! - [`iw`]: the Wi-Fi tool: radios and the devices joined to them. Text.
//! - [`nmcli`]: NetworkManager's command line: connection profiles. Text.
//! - [`dnsmasq`]: the lease file of the address pool, the folders wick's
//!   jobs share with NetworkManager's dnsmasq (A24), and the files one job
//!   leaves there for others to read (the fixed addresses, name lookup's
//!   names). Text.
//! - [`dnsmasq_build`]: `dnsmasq --version`: its version and what it was
//!   built with (DNSSEC). Text.
//! - [`dnsmasq_log`]: dnsmasq's own lines in the journal (`log-queries`):
//!   how many questions the blocklist turned away today. Text.
//! - [`dnsmasq_conf`]: not a reader: the checker the tests run over every
//!   file wick writes for NetworkManager's dnsmasq, one network at a time.
//! - [`hostname`]: the router's own name (`/etc/hostname`), which no job
//!   may give a device.
//! - [`wpa`]: not a reader: the Wi-Fi password (WPA passphrase) type every
//!   job that hands one to a Wi-Fi program uses.
//! - [`resolvectl`]: systemd-resolved, the router's own resolver. Text.
//! - [`rsyslog`]: not a reader: the one drop-in that sends a copy of the
//!   system log elsewhere, built from a checked log server.
//! - [`timedatectl`]: systemd's clock, time zone and time sync. `Key=Value` text.
//! - [`tc`]: the queues in front of each interface (JSON), and `modinfo`.
//! - [`hostapd`]: `hostapd_cli`, hostapd's own control interface. Text.
//! - [`nft`]: nftables: every firewall table (JSON), and the steps that put
//!   one wick table in place atomically.
//! - [`ss`]: the doors the router listens on and who talks to them. Text.
//! - [`sshd`]: OpenSSH's server: wick's one drop-in and key file, and the
//!   checked account names and key lines written into them.
//! - [`iputils`]: `ping` and `tracepath`, for diagnostics and health checks. Text.
//! - [`tailscale`]: the mesh VPN's status and preferences. JSON.
//! - [`curl`]: the internet check through one uplink (the one look that
//!   leaves the machine, asked only when the owner turns it on).
//! - [`fetch_pin`]: not a reader: where a fetch the router makes may go,
//!   the address a site's name had at the look, checked and pinned.
//! - [`internet_check`]: not a reader: the check address setting the uplink
//!   and load balancing both take from their page.
//! - [`od`]: random bytes from the kernel, for keys and prefixes made once.
//! - [`keyfile`]: not a reader: NetworkManager's profile files, written only
//!   from checked values (for profiles that hold a secret).
//! - [`stat`]: when a file last changed (a downloaded list's age). Text.
//! - [`date`]: the clock as text: UTC now, and the local weekday and time.
//! - [`journalctl`]: the newest lines of the system log. JSON lines.
//! - [`proc`]: the kernel's `/proc/uptime`, `/proc/loadavg`, `/proc/meminfo`.
//! - [`service_manager`]: not a reader: how a named service is started,
//!   stopped and switched on at boot under systemd, OpenWrt's procd or DD-WRT
//!   (the one seam, A33), and which of the three a router has.
//! - [`systemctl`]: one unit's state, and the loaded timers. Text.
//! - [`wickd`]: wickd itself as a program a plan runs: its version, a
//!   Wake-on-LAN packet, the daily snapshot of the link counters.
//!
//! Parsers never panic and never guess: a line they do not understand is
//! skipped, a whole answer they cannot read is an error sentence.

pub mod apt;
pub mod chrony;
pub mod conntrack;
pub mod curl;
pub mod date;
pub mod dnsmasq;
pub mod dnsmasq_build;
pub mod dnsmasq_conf;
pub mod dnsmasq_log;
pub mod fetch_pin;
pub mod hostapd;
pub mod hostname;
pub mod internet_check;
pub mod ip;
pub mod iputils;
pub mod iw;
pub mod journalctl;
pub mod keyfile;
pub mod nft;
pub mod nmcli;
pub mod od;
pub mod proc;
pub mod resolvectl;
pub mod rsyslog;
pub mod service_manager;
pub mod ss;
pub mod sshd;
pub mod stat;
pub mod systemctl;
pub mod tailscale;
pub mod tc;
pub mod timedatectl;
pub mod wickd;
pub mod wpa;

use wick_core::state;
use wick_core::{Allow, Look};

/// One way's allowances (what it reads, or what it changes) made of parts
/// another way shares, in order: two ways that read or change the same
/// things name the shared part once (ARCH-18). `N` is the whole length; a
/// wrong one stops the build, as an index out of range in a constant does.
pub const fn join<T: Copy, const N: usize>(parts: &[&[T]]) -> [T; N] {
    // Any item fills the array first; every place is then written in order.
    let mut first = 0;
    while parts[first].is_empty() {
        first += 1;
    }
    let mut joined = [parts[first][0]; N];
    let (mut at, mut part) = (0, 0);
    while part < parts.len() {
        let mut item = 0;
        while item < parts[part].len() {
            joined[at] = parts[part][item];
            at += 1;
            item += 1;
        }
        part += 1;
    }
    assert!(at == N, "the parts are not N items long");
    joined
}

/// One recording of the board: what it printed for one look, or the text
/// of one file it had. Each program's file lists its own, beside the
/// reader that asks (`RECORDED`), so a new reader brings its recording in
/// its own file; the simulated machine answers with them (ARCH-4).
pub struct Recorded {
    /// The look, built by the program's own reader.
    pub asks: fn() -> Look,
    /// What the board printed, or the file's text: a fixture from
    /// `fixtures/board/`, or a short synthetic answer that says so.
    pub said: &'static str,
}

/// Every program's recordings, gathered for the simulated machine. A
/// constant: it reaches the board's binary only through the simulated
/// machine, which the board's build leaves out (A10).
pub const RECORDINGS: &[&[Recorded]] = &[
    apt::RECORDED,
    conntrack::RECORDED,
    curl::RECORDED,
    date::RECORDED,
    dnsmasq::RECORDED,
    dnsmasq_build::RECORDED,
    hostapd::RECORDED,
    hostname::RECORDED,
    ip::RECORDED,
    iputils::RECORDED,
    iw::RECORDED,
    journalctl::RECORDED,
    nft::RECORDED,
    nmcli::RECORDED,
    od::RECORDED,
    proc::RECORDED,
    resolvectl::RECORDED,
    rsyslog::RECORDED,
    ss::RECORDED,
    sshd::RECORDED,
    stat::RECORDED,
    systemctl::RECORDED,
    tailscale::RECORDED,
    tc::RECORDED,
    timedatectl::RECORDED,
];

// ------------------------------------------- the state view's machine tables

/// One table the machine holds, that wick reads (the state view's third
/// group, ST-2): its declaration, the read a way must declare for wick to
/// ask it, the question, and its rows read from the answer. The question
/// and the parser are the ones the ways already use, in the same file.
pub struct MachineTable {
    pub table: &'static state::Table,
    /// The allowance: the state view asks as an active way that holds it
    /// in its `reads`, and asks nothing when no active way does.
    pub read: Allow,
    pub question: Question,
    /// The rows, read from the answer's text; a sentence when it cannot be read.
    pub rows: fn(&str) -> Result<Vec<state::Row>, String>,
}

/// What a machine table asks the machine.
#[derive(Clone, Copy)]
pub enum Question {
    /// One question, the same every time: `ip -j addr`.
    Once(fn() -> Look),
    /// One question for each Wi-Fi access point the radios table names:
    /// `iw dev <interface> station dump`.
    EachAccessPoint(fn(&str) -> Look),
}

/// Every machine table, in the order the state view draws them: the twelve
/// questions the ways ask most (ST-2), with the IPv6 road map and road
/// rules beside their IPv4 twins, because each table asks one question.
pub static TABLES: &[MachineTable] = &[
    MachineTable { table: &ip::ADDRESSES, read: ip::READ_ADDRESSES, question: Question::Once(ip::addresses), rows: ip::addresses_rows },
    MachineTable { table: &ip::ROADS, read: ip::READ_ROUTES_V4, question: Question::Once(ip::routes_v4), rows: ip::roads_rows },
    MachineTable { table: &ip::ROADS_V6, read: ip::READ_ROUTES_V6, question: Question::Once(ip::routes_v6), rows: ip::roads_v6_rows },
    MachineTable { table: &ip::ROAD_RULES, read: ip::READ_RULES_V4, question: Question::Once(ip::rules_v4), rows: ip::road_rules_rows },
    MachineTable {
        table: &ip::ROAD_RULES_V6,
        read: ip::READ_RULES_V6,
        question: Question::Once(ip::rules_v6),
        rows: ip::road_rules_v6_rows,
    },
    MachineTable { table: &ip::NEIGHBOURS, read: ip::READ_NEIGHBOURS, question: Question::Once(ip::neighbours), rows: ip::neighbours_rows },
    MachineTable { table: &nft::FIREWALL, read: nft::READ_RULESET, question: Question::Once(nft::ruleset), rows: nft::firewall_rows },
    MachineTable { table: &nmcli::PROFILES, read: nmcli::READ_LIST, question: Question::Once(nmcli::list), rows: nmcli::profiles_rows },
    MachineTable {
        table: &nmcli::NM_DEVICES,
        read: nmcli::READ_DEVICE_LIST,
        question: Question::Once(nmcli::device_list),
        rows: nmcli::nm_devices_rows,
    },
    MachineTable { table: &iw::RADIOS, read: iw::READ_DEVICES, question: Question::Once(iw::devices), rows: iw::radios_rows },
    MachineTable {
        table: &iw::STATIONS,
        read: iw::READ_STATIONS,
        question: Question::EachAccessPoint(iw::stations),
        rows: iw::stations_rows,
    },
    MachineTable { table: &ss::DOORS, read: ss::READ_SOCKETS, question: Question::Once(ss::sockets), rows: ss::doors_rows },
    MachineTable {
        table: &resolvectl::NAME_SERVERS,
        read: resolvectl::READ_STATUS,
        question: Question::Once(resolvectl::status),
        rows: resolvectl::name_servers_rows,
    },
    MachineTable { table: &tc::QUEUES, read: tc::READ_QDISCS, question: Question::Once(tc::qdiscs), rows: tc::queues_rows },
];

/// The questions the ways ask that are no table, and why (ST-2's rule:
/// every program a way reads belongs to a table or is named here), each
/// by the start of the read as the way declares it.
pub const NOT_A_TABLE: &[(&str, &str)] = &[
    ("dnsmasq --version", "a program's version: one fact about the program"),
    ("nmcli --version", "a program's version: one fact about the program"),
    ("hostapd -v", "a program's version: one fact about the program"),
    ("hostapd_cli -v", "a program's version: one fact about the program"),
    ("grep -a -o -E bss_transition", "which features the installed hostapd was built with: one fact about a program"),
    ("od ", "random bytes for a new key: never kept, never shown"),
    ("modinfo ", "whether a kernel module is built: one fact about the kernel"),
    ("ping ", "a test sent through the network now, not something the machine keeps"),
    ("tracepath ", "a test sent through the network now, not something the machine keeps"),
    ("curl ", "the internet check: a test sent through one uplink now"),
    ("resolvectl query ", "one name asked of the resolver, not a table"),
    ("nmcli -t networking connectivity", "one word: whether NetworkManager reaches the internet"),
    ("dpkg-query ", "whether one package is installed: one fact"),
    ("stat ", "when one file last changed: one fact about a file"),
    ("timedatectl list-timezones", "the zones the system knows: fixed with the system, not state"),
    ("/usr/local/bin/wickd blocklist-summary", "wickd's own count of a list it downloaded: the blocklist job's number"),
];

/// A machine table's declaration: every one is held by the machine and
/// bounded by it, and is read at look by the question and the parser its
/// `steps` name.
pub const fn machine_table(
    words: [&'static str; 4],
    columns: &'static [state::Column],
    steps: &'static [state::Touch],
    source: &'static str,
) -> state::Table {
    let [id, plain, expert, row] = words;
    state::Table { id, plain, expert, row, columns, held: state::Held::Machine, cap: state::Cap::Machine, steps, source }
}

/// A look by `question`, then a read by `parser`: a machine table's steps.
pub const fn read_at_look(question: &'static str, parser: &'static str) -> [state::Touch; 2] {
    let look = wick_core::state::At::Stage(wick_core::Stage::Look);
    [state::Touch { at: look, writes: false, function: question }, state::Touch { at: look, writes: false, function: parser }]
}

/// A value a row may lack, as a cell: the value, or "-".
pub fn or_dash(value: Option<impl ToString>) -> String {
    value.map_or_else(|| "-".to_string(), |v| v.to_string())
}

/// The text of a fixture recorded on the board, for parser tests.
#[cfg(test)]
pub fn fixture(name: &str) -> String {
    let path = format!("{}/fixtures/board/{name}", env!("CARGO_MANIFEST_DIR"));
    std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("fixture {path}: {e}"))
}

/// The recordings hold no private value: what `scripts/sanitize-fixtures.py`
/// replaces must never come back (docs/judging, WB2-20 and DP-11). Every
/// file in `fixtures/board/` is read and checked by shape, so a new
/// recording that was not cleaned fails here, and no private value has to be
/// written down to be looked for.
#[cfg(test)]
mod private_values {
    use std::net::{Ipv4Addr, Ipv6Addr};

    /// Public services the board talked to, which say nothing about the
    /// owner: (address, what it is).
    const PUBLIC_SERVICES: &[(&str, &str)] = &[
        ("140.82.112.3", "GitHub: a Tailscale connection in ss-tuanp.txt"),
        ("185.125.190.56", "ntp.ubuntu.com: the time server in the system log"),
    ];

    /// The stand-in for the board's host name (fixtures/README.md).
    const HOST_STAND_IN: &str = "wick-board";

    fn every_fixture() -> Vec<(String, String)> {
        let folder = format!("{}/fixtures/board", env!("CARGO_MANIFEST_DIR"));
        let entries = std::fs::read_dir(&folder).unwrap_or_else(|e| panic!("{folder}: {e}"));
        let mut files: Vec<(String, String)> = entries
            .filter_map(Result::ok)
            .map(|e| (e.file_name().to_string_lossy().into_owned(), std::fs::read_to_string(e.path()).unwrap_or_default()))
            .collect();
        files.sort();
        assert!(files.len() > 40, "the board's recordings are there");
        files
    }

    /// The words of a text made of these characters only.
    fn words(text: &str, keep: impl Fn(char) -> bool) -> Vec<&str> {
        text.split(|c: char| !keep(c)).filter(|w| !w.is_empty()).collect()
    }

    fn is_hex(text: &str) -> bool {
        !text.is_empty() && text.chars().all(|c| c.is_ascii_hexdigit())
    }

    /// `aa:bb:cc:dd:ee:ff` exactly (a longer run, like a DHCP client id, is
    /// not a hardware address).
    fn is_mac(word: &str) -> bool {
        let parts: Vec<&str> = word.split(':').collect();
        parts.len() == 6 && parts.iter().all(|p| p.len() == 2 && is_hex(p))
    }

    fn is_uuid(word: &str) -> bool {
        let parts: Vec<&str> = word.split('-').collect();
        parts.iter().map(|p| p.len()).eq([8, 4, 4, 4, 12]) && parts.iter().all(|p| is_hex(p))
    }

    /// An IPv4 address on the internet (not private, shared, loopback,
    /// link-local, documentation, multicast or reserved).
    fn is_global_v4(address: Ipv4Addr) -> bool {
        let [a, b, c, _] = address.octets();
        let documentation = matches!((a, b, c), (192, 0, 2) | (198, 51, 100) | (203, 0, 113));
        let shared = a == 100 && (64..128).contains(&b);
        let benchmarking = a == 198 && (b == 18 || b == 19);
        !(address.is_private()
            || address.is_loopback()
            || address.is_link_local()
            || address.is_unspecified()
            || address.is_broadcast()
            || address.is_multicast()
            || documentation
            || shared
            || benchmarking
            || a == 0
            || a >= 240)
    }

    /// An IPv6 address on the internet (2000::/3), less documentation
    /// (2001:db8::/32).
    fn is_global_v6(address: Ipv6Addr) -> bool {
        let [first, second, ..] = address.segments();
        (first & 0xe000) == 0x2000 && !(first == 0x2001 && second == 0x0db8)
    }

    #[test]
    fn every_hardware_address_is_a_stand_in() {
        for (name, text) in every_fixture() {
            for word in words(&text, |c| c.is_ascii_hexdigit() || c == ':').into_iter().filter(|w| is_mac(w)) {
                let word = word.to_ascii_lowercase();
                let stand_in = word.starts_with("02:00:00:00:00:") || word.starts_with("00:00:5e:00:53:");
                assert!(stand_in || word == "ff:ff:ff:ff:ff:ff" || word == "00:00:00:00:00:00", "{name}: a real hardware address");
            }
            for word in words(&text, |c| c.is_ascii_alphanumeric()) {
                if let Some(hex) = word.strip_prefix("wlx").or_else(|| word.strip_prefix("enx")).filter(|h| h.len() == 12 && is_hex(h)) {
                    assert!(hex.starts_with("020000000"), "{name}: an interface name made from a real hardware address");
                }
            }
        }
    }

    #[test]
    fn every_connection_id_is_a_stand_in() {
        for (name, text) in every_fixture() {
            for word in words(&text, |c| c.is_ascii_hexdigit() || c == '-').into_iter().filter(|w| is_uuid(w)) {
                assert!(word.starts_with("00000000-0000-4000-8000-0000000000"), "{name}: a real UUID");
            }
        }
    }

    #[test]
    fn no_address_on_the_internet_but_public_services() {
        for (name, text) in every_fixture() {
            for word in words(&text, |c| c.is_ascii_digit() || c == '.') {
                if let Ok(address) = word.parse::<Ipv4Addr>() {
                    let public = PUBLIC_SERVICES.iter().any(|(known, _)| *known == word);
                    assert!(!is_global_v4(address) || public, "{name}: {word} is on the internet; replace it, or list the public service");
                }
            }
            for word in words(&text, |c| c.is_ascii_hexdigit() || c == ':') {
                if let Ok(address) = word.parse::<Ipv6Addr>() {
                    assert!(!is_global_v6(address), "{name}: {word} is on the internet; use 2001:db8::/32");
                }
            }
        }
    }

    #[test]
    fn no_e_mail_address_and_no_real_tailscale_network() {
        let units = [".service", ".timer", ".socket", ".target", ".mount", ".path"];
        for (name, text) in every_fixture() {
            for word in text.split(|c: char| c.is_whitespace() || "\"'<>(),;".contains(c)) {
                let Some((user, domain)) = word.split_once('@') else { continue };
                let looks_like_mail = !user.is_empty() && domain.contains('.') && !units.iter().any(|u| domain.ends_with(u));
                assert!(!looks_like_mail, "{name}: an e-mail address");
            }
            for (at, _) in text.match_indices(".ts.net") {
                let label = text[..at].rsplit(|c: char| !(c.is_ascii_alphanumeric() || c == '-')).next().unwrap_or_default();
                assert_eq!(label, "example", "{name}: a real Tailscale network name");
            }
        }
    }

    #[test]
    fn the_boards_host_name_is_a_stand_in() {
        let fixtures = every_fixture();
        let hostname = fixtures.iter().find(|(name, _)| name == "hostname.txt").map(|(_, text)| text.trim().to_string());
        assert_eq!(hostname.as_deref(), Some(HOST_STAND_IN));
        let status = fixtures.iter().find(|(name, _)| name == "tailscale-status.json").map(|(_, text)| text.clone()).unwrap_or_default();
        assert!(status.contains(&format!("\"HostName\": \"{HOST_STAND_IN}\"")));
    }
}

/// ST-2: the machine tables, held to the reads the ways declare.
#[cfg(test)]
mod tables {
    use std::collections::BTreeSet;

    use super::*;

    /// The reads the other twelve machine tables will hold (ST-3, not
    /// built yet), each by the start of the read as a way declares it.
    const LATER: &[(&str, &str)] = &[
        ("ip -j link", "links"),
        ("ip -j -s link", "links"),
        ("ethtool ", "links"),
        ("iw phy", "radios: what each radio can do"),
        ("iw reg get", "radios: the country's rules"),
        ("iw dev * link", "radios: the uplink's Wi-Fi link"),
        ("hostapd_cli -i * status", "radios: hostapd's own view"),
        ("hostapd_cli -i * all_sta", "stations: hostapd's own view"),
        ("iw dev * scan dump", "air"),
        ("iw dev * survey dump", "air"),
        ("nmcli -t -f ", "profiles: one question per profile or device"),
        ("sysctl ", "kernel-settings"),
        ("systemctl ", "services"),
        ("date ", "clock"),
        ("timedatectl show", "clock"),
        ("chronyc ", "clock"),
        ("journalctl ", "system-log"),
        ("apt ", "software"),
        ("ls -1 -- /etc/apt/", "software"),
        ("ls -1 -- /sys/", "board-files"),
        ("ls -1 -- /var/lib/wick/backups", "backups, a disk table"),
        ("tailscale ", "tailnet"),
    ];

    #[test]
    fn every_program_a_way_reads_is_a_table_or_says_why_not() {
        let tables: BTreeSet<String> = TABLES.iter().map(|t| t.read.shown()).collect();
        let mut left = BTreeSet::new();
        for concept in crate::registry::built() {
            for way in concept.ways() {
                for read in way.about.reads.iter().filter(|r| matches!(r, Allow::Program { .. })) {
                    let shown = read.shown();
                    let named = |list: &[(&str, &str)]| list.iter().any(|(start, _)| shown.starts_with(start));
                    if !tables.contains(&shown) && !named(NOT_A_TABLE) && !named(LATER) {
                        left.insert(shown);
                    }
                }
            }
        }
        assert!(left.is_empty(), "reads that are no table and not named:\n{}", left.into_iter().collect::<Vec<_>>().join("\n"));
    }
    /// Each table's question, as the board answered it.
    const RECORDED: &[(&str, &str)] = &[
        ("addresses", "ip-addr.json"),
        ("roads", "ip4-route-all.json"),
        ("roads-v6", "ip6-route-all.json"),
        ("road-rules", "ip-rule.json"),
        ("road-rules-v6", "ip-6-rule.json"),
        ("neighbours", "ip-neigh.json"),
        ("firewall", "nft-ruleset.json"),
        ("profiles", "nmcli-connections-files.txt"),
        ("nm-devices", "nmcli-devices.txt"),
        ("radios", "iw-dev.txt"),
        ("stations", "iw-wlp3s0-station-dump.txt"),
        ("listening", "ss-tuanp.txt"),
        ("name-servers", "resolvectl.txt"),
        ("queues", "tc-qdisc.json"),
    ];

    /// A row's cells, as (key, value), read through its JSON (a row keeps
    /// its cells to itself).
    fn cells(row: &state::Row) -> Vec<(String, String)> {
        let json = serde_json::to_value(row).unwrap_or_default();
        let pairs = json.get("cells").and_then(|c| c.as_array()).cloned().unwrap_or_default();
        pairs.iter().filter_map(|p| Some((p.get(0)?.as_str()?.to_string(), p.get(1)?.as_str()?.to_string()))).collect()
    }

    /// ST-2: each rows function reads the board's recorded answer into
    /// rows, each cell under a column its table declares; each table's id
    /// is its own and its steps are in its file.
    #[test]
    fn each_table_reads_the_boards_answer_into_declared_columns() {
        let mut ids = BTreeSet::new();
        for machine in TABLES {
            let table = machine.table;
            assert!(ids.insert(table.id), "{} is declared twice", table.id);
            let Some((_, file)) = RECORDED.iter().find(|(id, _)| *id == table.id) else {
                panic!("{} has no recorded answer here", table.id)
            };
            let rows = (machine.rows)(&fixture(file)).unwrap_or_else(|why| panic!("{}: {why}", table.id));
            assert!(!rows.is_empty(), "{} read no row from {file}", table.id);
            for row in &rows {
                for (key, _) in cells(row) {
                    assert!(table.columns.iter().any(|c| c.key == key), "{}: the cell {key} has no column", table.id);
                }
            }
            let text = std::fs::read_to_string(format!("{}/../../{}", env!("CARGO_MANIFEST_DIR"), table.source));
            let missing = table.functions_not_in(&text.unwrap_or_default());
            assert!(missing.is_empty(), "{} names {missing:?}, not in {}", table.id, table.source);
        }
    }

    #[test]
    fn the_rows_say_what_the_board_holds() {
        let rows = |id: &str, file: &str| {
            let machine = TABLES.iter().find(|t| t.table.id == id);
            machine.map(|m| (m.rows)(&fixture(file)).unwrap_or_default()).unwrap_or_default().iter().map(cells).collect::<Vec<_>>()
        };
        let has =
            |rows: &[Vec<(String, String)>], key: &str, value: &str| rows.iter().any(|r| r.iter().any(|(k, v)| k == key && v == value));
        assert!(has(&rows("addresses", "ip-addr.json"), "addresses", "10.77.0.1/24"));
        assert!(has(&rows("roads", "ip4-route-all.json"), "via", "192.168.8.1"));
        assert!(has(&rows("road-rules", "ip-rule.json"), "mark", "0x80000/0xff0000"));
        assert_eq!(rows("neighbours", "ip-neigh.json").len(), 5);
        assert!(has(&rows("radios", "iw-dev.txt"), "kind", "AP"));
        assert!(has(&rows("listening", "ss-tuanp.txt"), "door", "22"));
        assert!(has(&rows("name-servers", "resolvectl.txt"), "link", "Global"));
        let doors = rows("listening", "ss-tuanp.txt");
        assert!(doors.iter().all(|r| !r.iter().any(|(k, _)| k == "peer")), "who talks to a door is never copied out");
    }
}
