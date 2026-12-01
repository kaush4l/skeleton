//! The jobs, one folder each: the job in `mod.rs`, one file per way.
//! Every job, grouped here by what they look after (the registry counts
//! them; its test says how many).
//!
//! The links: how the router reaches the internet and the home.
//!
//! - [`uplink`]: the road to the internet (ways: a cable, a login on the
//!   cable (PPPoE), someone else's Wi-Fi; they hand over).
//! - [`home_network`]: the home bridge and its address (ways: NetworkManager
//!   bridge in shared mode, or a plain routed bridge; they hand over).
//! - [`wireless_network`]: the Wi-Fi (ways: hostapd, NetworkManager hotspot).
//! - [`guest_network`]: visitors get the internet only (way: its own
//!   firewall table).
//! - [`ipv6`]: IPv6 at home (way: NetworkManager address, dnsmasq
//!   announcements).
//! - [`tunnel`]: a private road over the internet (ways: WireGuard through
//!   NetworkManager, Tailscale).
//!
//! Addresses and names:
//!
//! - [`address_pool`]: handing out addresses (ways: NetworkManager shared
//!   mode, a dnsmasq of its own).
//! - [`name_lookup`]: turning names into addresses (ways: NetworkManager's
//!   dnsmasq with plain DNS upstream, or with DNS over TLS through
//!   systemd-resolved).
//! - [`blocklist`]: ad and tracker names answered with nothing (way: a
//!   hosts file in wick's shared dnsmasq folder).
//! - [`hosting`]: names for services at home and a public name (way:
//!   NetworkManager's dnsmasq and curl).
//!
//! Roads and queues:
//!
//! - [`road_map`]: the routing tables (way: iproute2).
//! - [`road_rules`]: which road map some traffic uses (way: `ip rule`).
//! - [`load_balancing`]: more than one uplink, failover or sharing (way:
//!   route costs through NetworkManager).
//! - [`traffic_shaping`]: keeping the line from clogging (ways: CAKE, or
//!   HTB with fq_codel).
//!
//! The firewall family; each keeps one nftables table of its own,
//! `table inet wick_<job>` (machinery in `programs/nft.rs`, checked words
//! in `firewall.rs`):
//!
//! - [`gatekeeper`]: zones, doors and the default policy.
//! - [`door_forwarding`]: doors from the internet to one home device.
//! - [`address_sharing`]: many devices share the uplink's address (ways:
//!   NetworkManager shared mode, its own table).
//! - [`access_rules`]: which devices may use the internet, and when.
//!
//! Watching:
//!
//! - [`devices`]: who is connected (way: neighbour table, stations, leases).
//! - [`usage`]: how much each connection and device used (ways: per-device
//!   counters in its own table, connection counters).
//! - [`diagnostics`]: finding where a connection breaks (way: ping,
//!   tracepath, resolvectl and the network doctor's looks).
//! - [`health_checks`]: is it working? (way: native probes, ping, systemd).
//!
//! Housekeeping:
//!
//! - [`system`]: the router's own name, clock, status, logs and restart
//!   (way: systemd's own tools).
//! - [`board`]: what machine this is and the parts it was built with:
//!   radios and antennas, cable ports, lights, heat sensors (way: the
//!   kernel's own files, `iw` and `ip`; it changes nothing).
//! - [`time_server`]: home devices set their clocks from the router (way:
//!   chrony, which must be installed first).
//! - [`software`]: fixes waiting and installing them (way: Ubuntu's apt).
//! - [`backup`]: a copy of the settings, and putting it back (ways: sealed
//!   with a passphrase by gpg, plain with every secret left out).
//! - [`schedules`]: timed changes (ways: systemd timers, wickd's own clock).
//! - [`admin_access`]: who may change the router, and from where (way:
//!   wickd's own login).
//!
//! `docs/writing-a-job.md` is the standard every folder here follows.

pub mod access_rules;
pub mod address_pool;
pub mod address_sharing;
pub mod admin_access;
pub mod backup;
pub mod blocklist;
pub mod board;
pub mod devices;
pub mod diagnostics;
pub mod door_forwarding;
pub mod gatekeeper;
pub mod guest_network;
pub mod health_checks;
pub mod home_network;
pub mod hosting;
pub mod ipv6;
pub mod load_balancing;
pub mod name_lookup;
pub mod road_map;
pub mod road_rules;
pub mod schedules;
pub mod software;
pub mod system;
pub mod time_server;
pub mod traffic_shaping;
pub mod tunnel;
pub mod uplink;
pub mod usage;
pub mod wireless_network;
