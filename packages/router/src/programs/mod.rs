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
pub mod ss;
pub mod sshd;
pub mod stat;
pub mod systemctl;
pub mod tailscale;
pub mod tc;
pub mod timedatectl;
pub mod wickd;
pub mod wpa;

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
    pub asks: fn() -> wick_core::Look,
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
