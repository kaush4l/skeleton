//! What Linux programs print, turned into Rust values.
//!
//! One file per program the ways read from. Each file holds three things
//! for every question it can answer: the allowance a way puts in its
//! declaration (`Allow`), the question itself (`Look`), and a strict parser
//! for the answer, tested against the outputs recorded on the board.
//!
//! - [`apt`]: Ubuntu's package tool: waiting updates, automatic updates,
//!   package servers. Text.
//! - [`ip`]: iproute2 (`ip -j ...`): addresses, routes, neighbours. JSON.
//! - [`iw`]: the Wi-Fi tool: radios and the devices joined to them. Text.
//! - [`nmcli`]: NetworkManager's command line: connection profiles. Text.
//! - [`dnsmasq`]: the lease file of the address pool, the folders wick's
//!   jobs share with NetworkManager's dnsmasq (A24), and the files one job
//!   leaves there for others to read (the fixed addresses, name lookup's
//!   names). Text.
//! - [`hostname`]: the router's own name (`/etc/hostname`), which no job
//!   may give a device.
//! - [`wpa`]: not a reader: the Wi-Fi password (WPA passphrase) type every
//!   job that hands one to a Wi-Fi program uses.
//! - [`resolvectl`]: systemd-resolved, the router's own resolver. Text.
//! - [`timedatectl`]: systemd's clock, time zone and time sync. `Key=Value` text.
//! - [`tc`]: the queues in front of each interface (JSON), and `modinfo`.
//! - [`hostapd`]: `hostapd_cli`, hostapd's own control interface. Text.
//! - [`nft`]: nftables: every firewall table (JSON), and the steps that put
//!   one wick table in place atomically.
//! - [`ss`]: the doors the router listens on and who talks to them. Text.
//! - [`iputils`]: `ping` and `tracepath`, for diagnostics and health checks. Text.
//! - [`tailscale`]: the mesh VPN's status and preferences. JSON.
//! - [`curl`]: the internet check through one uplink (the one look that
//!   leaves the machine, asked only when the owner turns it on).
//! - [`od`]: random bytes from the kernel, for keys and prefixes made once.
//! - [`keyfile`]: not a reader: NetworkManager's profile files, written only
//!   from checked values (for profiles that hold a secret).
//! - [`date`]: the clock as text: UTC now, and the local weekday and time.
//! - [`journalctl`]: the newest lines of the system log. JSON lines.
//! - [`proc`]: the kernel's `/proc/uptime`, `/proc/loadavg`, `/proc/meminfo`.
//! - [`systemctl`]: one unit's state, and the loaded timers. Text.
//!
//! Parsers never panic and never guess: a line they do not understand is
//! skipped, a whole answer they cannot read is an error sentence.

pub mod apt;
pub mod curl;
pub mod date;
pub mod dnsmasq;
pub mod hostapd;
pub mod hostname;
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
pub mod ss;
pub mod systemctl;
pub mod tailscale;
pub mod tc;
pub mod timedatectl;
pub mod wpa;

/// The text of a fixture recorded on the board, for parser tests.
#[cfg(test)]
pub fn fixture(name: &str) -> String {
    let path = format!("{}/fixtures/board/{name}", env!("CARGO_MANIFEST_DIR"));
    std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("fixture {path}: {e}"))
}
