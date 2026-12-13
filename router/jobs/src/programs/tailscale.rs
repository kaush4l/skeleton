//! `tailscale`: the mesh VPN's command line.
//!
//! Two questions, both JSON:
//!
//! - `tailscale status --json`: whether Tailscale runs, this router's
//!   Tailscale names and addresses, and every other device (peer) in the
//!   network: its name, addresses, whether it is online, and whether it
//!   offers itself as an exit node (a way out to the internet).
//! - `tailscale debug prefs`: this router's own preferences: which exit node
//!   it uses, whether it accepts other devices' routes, which home networks
//!   it offers. tailscaled removes keys from these before it answers. It is a
//!   "debug" command, so its output may change between versions: the reader
//!   takes only the five fields it needs and the way says so when it cannot
//!   read them.
//!
//! Go writes field names in PascalCase (`TailscaleIPs`); each field here is
//! renamed to match. Unknown fields are ignored; missing ones are empty.

use std::collections::BTreeMap;

use serde::Deserialize;
use wick_core::{Allow, Look};

pub const READ_STATUS: Allow = Allow::Program { program: "tailscale", args: &["status", "--json"] };
pub const READ_PREFS: Allow = Allow::Program { program: "tailscale", args: &["debug", "prefs"] };

/// `tailscale status --json`
pub fn status() -> Look {
    Look::command("tailscale", &["status", "--json"])
}

/// `tailscale debug prefs`
pub fn prefs() -> Look {
    Look::command("tailscale", &["debug", "prefs"])
}

/// What the board printed for these reads, by the look that asks: the
/// simulated machine answers with these (`simulated.rs` gathers every
/// program's through [`super::RECORDINGS`]).
pub const RECORDED: &[super::Recorded] = &[
    super::Recorded { asks: status, said: include_str!("../../fixtures/board/tailscale-status.json") },
    super::Recorded { asks: prefs, said: include_str!("../../fixtures/board/tailscale-prefs.json") },
];

/// What `tailscale status --json` says.
#[derive(Clone, Debug, Default, Deserialize, PartialEq, Eq)]
pub struct Status {
    /// "Running", "Stopped", "NeedsLogin", "Starting"...
    #[serde(rename = "BackendState", default)]
    pub state: String,
    #[serde(rename = "Self", default)]
    pub me: Option<Node>,
    #[serde(rename = "Peer", default)]
    pub peers: BTreeMap<String, Node>,
    #[serde(rename = "MagicDNSSuffix", default)]
    pub suffix: String,
    /// Problems tailscaled itself reports.
    #[serde(rename = "Health", default)]
    pub health: Option<Vec<String>>,
}

/// One device in the Tailscale network (this router, or a peer).
#[derive(Clone, Debug, Default, Deserialize, PartialEq, Eq)]
pub struct Node {
    /// Tailscale's stable id for the device: `n...CNTRL`.
    #[serde(rename = "ID", default)]
    pub id: String,
    #[serde(rename = "HostName", default)]
    pub host_name: String,
    #[serde(rename = "DNSName", default)]
    pub dns_name: String,
    #[serde(rename = "OS", default)]
    pub os: String,
    #[serde(rename = "TailscaleIPs", default)]
    pub addresses: Vec<String>,
    #[serde(rename = "Online", default)]
    pub online: bool,
    /// This peer is the exit node this router uses now.
    #[serde(rename = "ExitNode", default)]
    pub exit_node: bool,
    /// This peer offers to be an exit node.
    #[serde(rename = "ExitNodeOption", default)]
    pub offers_exit: bool,
}

impl Node {
    /// The name people use: the first label of its DNS name, or its host name.
    pub fn name(&self) -> String {
        let first = self.dns_name.split('.').next().unwrap_or_default();
        if first.is_empty() {
            self.host_name.clone()
        } else {
            first.to_string()
        }
    }

    /// Its Tailscale IPv4 address, if it has one.
    pub fn ipv4(&self) -> Option<&str> {
        self.addresses.iter().map(String::as_str).find(|a| !a.contains(':'))
    }
}

/// What `tailscale debug prefs` says, the fields this project uses.
#[derive(Clone, Debug, Default, Deserialize, PartialEq, Eq)]
pub struct Prefs {
    /// `--accept-routes`: use the home networks other devices offer.
    #[serde(rename = "RouteAll", default)]
    pub accept_routes: bool,
    /// The exit node in use, by id ("" for none).
    #[serde(rename = "ExitNodeID", default)]
    pub exit_node_id: String,
    /// The exit node in use, by address ("" for none).
    #[serde(rename = "ExitNodeIP", default)]
    pub exit_node_ip: String,
    /// `--exit-node-allow-lan-access`: reach local networks directly while
    /// an exit node carries the rest.
    #[serde(rename = "ExitNodeAllowLANAccess", default)]
    pub lan_access: bool,
    /// `--advertise-routes`: home networks this router offers.
    #[serde(rename = "AdvertiseRoutes", default)]
    pub advertise_routes: Option<Vec<String>>,
}

pub fn parse_status(text: &str) -> Result<Status, String> {
    serde_json::from_str(text).map_err(|e| format!("Could not read the output of `tailscale status --json`: {e}."))
}

pub fn parse_prefs(text: &str) -> Result<Prefs, String> {
    serde_json::from_str(text).map_err(|e| format!("Could not read the output of `tailscale debug prefs`: {e}."))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::programs::fixture;

    #[test]
    fn the_board_runs_tailscale_with_one_peer_that_offers_an_exit() {
        let status = parse_status(&fixture("tailscale-status.json")).unwrap_or_default();
        assert_eq!(status.state, "Running");
        let me = status.me.clone().unwrap_or_default();
        let board_name = fixture("hostname.txt").trim().to_string();
        assert_eq!((me.name(), me.ipv4()), (board_name, Some("100.64.0.10")), "the board's own name, as /etc/hostname says");
        let peer = status.peers.values().next().cloned().unwrap_or_default();
        assert_eq!((peer.name(), peer.ipv4(), peer.offers_exit, peer.exit_node), ("studio".to_string(), Some("100.71.1.33"), true, false));
    }

    #[test]
    fn the_boards_preferences_use_no_exit_node_and_offer_nothing() {
        let prefs = parse_prefs(&fixture("tailscale-prefs.json")).unwrap_or_default();
        assert!(!prefs.accept_routes && prefs.exit_node_id.is_empty() && prefs.advertise_routes.is_none());
    }

    #[test]
    fn output_that_is_not_json_is_a_sentence() {
        assert!(parse_status("Tailscale is stopped.").is_err_and(|e| e.starts_with("Could not read")));
    }
}
