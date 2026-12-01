//! The jobs, one folder each: the job in `mod.rs`, one file per way.
//!
//! - [`wireless_network`]: the Wi-Fi (ways: hostapd, NetworkManager hotspot).
//! - [`address_pool`]: handing out addresses (ways: NetworkManager shared
//!   mode, a dnsmasq of its own).
//! - [`road_map`]: the routing tables (way: iproute2).
//! - [`devices`]: who is connected (way: neighbour table, stations, leases).
//! - [`uplink`]: the road to the internet (ways: a cable, someone else's
//!   Wi-Fi).
//! - [`home_network`]: the home bridge and its address (way: NetworkManager
//!   bridge in shared mode).
//! - [`ipv6`]: IPv6 at home (way: NetworkManager address, dnsmasq
//!   announcements).
//! - [`tunnel`]: a private road over the internet (ways: WireGuard through
//!   NetworkManager, Tailscale).
//! - [`road_rules`]: which road map some traffic uses (way: `ip rule`).
//! - [`load_balancing`]: more than one uplink, failover or sharing (way:
//!   route costs through NetworkManager).
//!
//! `docs/writing-a-job.md` is the standard every folder here follows.

pub mod address_pool;
pub mod devices;
pub mod home_network;
pub mod ipv6;
pub mod load_balancing;
pub mod road_map;
pub mod road_rules;
pub mod tunnel;
pub mod uplink;
pub mod wireless_network;
