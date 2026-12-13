//! wick-router: the router package. Every router job, and how each is done
//! on a Linux machine.
//!
//! Read it in this order:
//!
//! - [`jobs`]: one folder per job (the Wi-Fi, the address pool, the road
//!   map, the devices list), each with the job in `mod.rs` and one file per
//!   way of doing it.
//! - [`concept`]: [`Concept`], a job held with its ways, its settings and its
//!   latest look; the one door the server uses. ("Concept" means only this
//!   holder; the idea itself is a job.)
//! - [`registry`]: the closed list of jobs, built and planned.
//! - [`machine`]: the seam to the computer, with two adapters,
//!   [`linux::Linux`] (the real board) and [`simulated::Simulated`]
//!   (recorded outputs, for laptops and tests).
//! - [`applier`]: runs a plan's steps, keeps copies of files, undoes on
//!   failure, keeps a record on disk so a crash is undone at the next start.
//! - [`journal`]: one line per thing that changed.
//! - [`programs`]: readers for what `ip`, `iw`, `nmcli`, `hostapd_cli` and
//!   dnsmasq print, tested against outputs recorded on the board.
//! - [`layout`]: menus as data (DD-WRT tabs, OpenWrt side menu, simple).
//! - [`probe`]: the small network tests health checks ask the machine to
//!   do itself (TCP connect, HTTP status, DNS question).
//! - [`net`], [`files`]: small helpers (address ranges, MAC addresses,
//!   interface names; writing files atomically).
//! - [`firewall`]: the checked words every firewall job writes into its
//!   nftables file (connection names, doors, protocols).
//! - [`clock`]: a time of day and days of the week, for every timed job.
//! - [`address_plan`]: which address blocks the router already uses, and
//!   the one overlap check every job calls before it claims another.
//! - [`networks`]: the inside networks as read from the machine, the
//!   same for every job: their names, the other networks, what restarts
//!   with each.
//! - [`board`]: what machine this is and the parts it was built with
//!   (radios and antennas, cable ports, lights, heat sensors), for every
//!   page and plan that must know the board's limits.
//! - [`release`]: checks a release's signature, key id, target and version
//!   before anything is installed (docs/release-signing.md).
//! - [`dropin`]: reads a DD-WRT router's settings into each job's form, for
//!   plans the owner reviews (architecture A146).
//!
//! The package works without the server: `examples/look.rs` looks at the
//! simulated board and proposes a change, in a few lines.

pub mod address_plan;
pub mod applier;
pub mod board;
pub mod clock;
pub mod concept;
pub mod dropin;
pub mod files;
pub mod firewall;
pub mod jobs;
pub mod journal;
pub mod layout;
pub mod linux;
pub mod machine;
pub mod monitoring;
pub mod net;
pub mod networks;
pub mod no_links;
pub mod probe;
pub mod programs;
pub mod registry;
pub mod release;
pub mod simulated;

pub use concept::Concept;
