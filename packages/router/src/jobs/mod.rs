//! The jobs, one folder each: the job in `mod.rs`, one file per way.
//!
//! - [`wireless_network`]: the Wi-Fi (ways: hostapd, NetworkManager hotspot).
//! - [`address_pool`]: handing out addresses (ways: NetworkManager shared
//!   mode, a dnsmasq of its own).
//! - [`road_map`]: the routing tables (way: iproute2).
//! - [`devices`]: who is connected (way: neighbour table, stations, leases).
//! - [`software`]: fixes waiting and installing them (way: Ubuntu's apt).
//! - [`system`]: the router's own housekeeping: name, clock, status, logs,
//!   restart (way: systemd's own tools).
//! - [`backup`]: a copy of the settings, and putting it back (ways: sealed
//!   with a passphrase by gpg, plain with every secret left out).
//! - [`schedules`]: timed changes (ways: systemd timers, wickd's own clock).
//! - [`health_checks`]: is it working? (way: native probes, ping, systemd).
//! - [`admin_access`]: who may change the router, and from where (way:
//!   wickd's own login).
//!
//! `docs/writing-a-job.md` is the standard every folder here follows.

pub mod address_pool;
pub mod admin_access;
pub mod backup;
pub mod devices;
pub mod health_checks;
pub mod road_map;
pub mod schedules;
pub mod software;
pub mod system;
pub mod wireless_network;
