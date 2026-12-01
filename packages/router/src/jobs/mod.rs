//! The jobs, one folder each: the job in `mod.rs`, one file per way.
//!
//! - [`wireless_network`]: the Wi-Fi (ways: hostapd, NetworkManager hotspot).
//! - [`address_pool`]: handing out addresses (ways: NetworkManager shared
//!   mode, a dnsmasq of its own).
//! - [`road_map`]: the routing tables (way: iproute2).
//! - [`devices`]: who is connected (way: neighbour table, stations, leases).
//!
//! `docs/writing-a-job.md` is the standard every folder here follows.

pub mod address_pool;
pub mod devices;
pub mod road_map;
pub mod wireless_network;
