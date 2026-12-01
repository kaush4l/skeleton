//! What Linux programs print, turned into Rust values.
//!
//! One file per program the ways read from. Each file holds three things
//! for every question it can answer: the allowance a way puts in its
//! declaration (`Allow`), the question itself (`Look`), and a strict parser
//! for the answer, tested against the outputs recorded on the board.
//!
//! - [`ip`]: iproute2 (`ip -j ...`): addresses, routes, neighbours. JSON.
//! - [`iw`]: the Wi-Fi tool: radios and the devices joined to them. Text.
//! - [`nmcli`]: NetworkManager's command line: connection profiles. Text.
//! - [`dnsmasq`]: the lease file of the address pool, and the folders
//!   wick's jobs share with NetworkManager's dnsmasq (A24). Text.
//! - [`resolvectl`]: systemd-resolved, the router's own resolver. Text.
//! - [`timedatectl`]: whether the clock was set from the network. Text.
//! - [`tc`]: the queues in front of each interface (JSON), and `modinfo`.
//! - [`hostapd`]: `hostapd_cli`, hostapd's own control interface. Text.
//! - [`nft`]: nftables: every firewall table (JSON), and the steps that put
//!   one wick table in place atomically.
//! - [`ss`]: the doors the router listens on and who talks to them. Text.
//! - [`iputils`]: `ping` and `tracepath`, for diagnostics. Text.
//!
//! Parsers never panic and never guess: a line they do not understand is
//! skipped, a whole answer they cannot read is an error sentence.

pub mod dnsmasq;
pub mod hostapd;
pub mod ip;
pub mod iputils;
pub mod iw;
pub mod nft;
pub mod nmcli;
pub mod resolvectl;
pub mod ss;
pub mod tc;
pub mod timedatectl;

/// The text of a fixture recorded on the board, for parser tests.
#[cfg(test)]
pub fn fixture(name: &str) -> String {
    let path = format!("{}/fixtures/board/{name}", env!("CARGO_MANIFEST_DIR"));
    std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("fixture {path}: {e}"))
}
