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
//! The firewall family; each keeps one nftables table of its own,
//! `table inet wick_<job>` (machinery in `programs/nft.rs`):
//!
//! - [`gatekeeper`]: zones, doors and the default policy (way: its own
//!   table).
//! - [`door_forwarding`]: doors from the internet to one home device (way:
//!   its own table).
//! - [`address_sharing`]: many devices share the uplink's address (ways:
//!   NetworkManager shared mode, its own table).
//! - [`access_rules`]: which devices may use the internet, and when (way:
//!   its own table).
//! - [`usage`]: how much each connection and device used (ways: per-device
//!   counters in its own table, connection counters).
//! - [`guest_network`]: visitors get the internet only (way: its own table).
//!
//! `docs/writing-a-job.md` is the standard every folder here follows.

pub mod access_rules;
pub mod address_pool;
pub mod address_sharing;
pub mod blocklist;
pub mod devices;
pub mod diagnostics;
pub mod door_forwarding;
pub mod gatekeeper;
pub mod guest_network;
pub mod home_network;
pub mod hosting;
pub mod ipv6;
pub mod load_balancing;
pub mod name_lookup;
pub mod road_map;
pub mod road_rules;
pub mod traffic_shaping;
pub mod tunnel;
pub mod uplink;
pub mod usage;
pub mod wireless_network;
