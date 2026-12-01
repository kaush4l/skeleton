//! The jobs, one folder each: the job in `mod.rs`, one file per way.
//!
//! - [`wireless_network`]: the Wi-Fi (ways: hostapd, NetworkManager hotspot).
//! - [`address_pool`]: handing out addresses (ways: NetworkManager shared
//!   mode, a dnsmasq of its own).
//! - [`road_map`]: the routing tables (way: iproute2).
//! - [`traffic_shaping`]: keeping the line from clogging (ways: CAKE, or
//!   HTB with fq_codel).
//! - [`hosting`]: names for services at home and a public name (way:
//!   NetworkManager's dnsmasq and curl).
//! - [`devices`]: who is connected (way: neighbour table, stations, leases).
//! - [`diagnostics`]: finding where a connection breaks (way: ping,
//!   tracepath, resolvectl and the network doctor's looks).
//! - [`blocklist`]: ad and tracker names answered with nothing (way: a
//!   hosts file in wick's shared dnsmasq folder).
//! - [`name_lookup`]: turning names into addresses (ways: NetworkManager's
//!   dnsmasq with plain DNS upstream, or with DNS over TLS through
//!   systemd-resolved).
//!
//! `docs/writing-a-job.md` is the standard every folder here follows.

pub mod address_pool;
pub mod blocklist;
pub mod devices;
pub mod diagnostics;
pub mod hosting;
pub mod name_lookup;
pub mod road_map;
pub mod traffic_shaping;
pub mod wireless_network;
