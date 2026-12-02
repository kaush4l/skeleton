//! The kernel's own status files in `/proc`: how long the router has been
//! up, how busy it is, and how much memory is free.
//!
//! These are not programs but files the Linux kernel writes on the fly
//! (`proc(5)`); reading them starts no process. Each has a fixed, documented
//! shape:
//!
//! ```text
//! /proc/uptime    75816.91 554862.06          seconds up, seconds idle (all cores)
//! /proc/loadavg   4.65 4.36 4.32 5/775 187202  load over 1, 5, 15 minutes; running/all tasks; newest pid
//! /proc/meminfo   MemTotal:  15651824 kB      one "Name: number kB" per line
//! ```
//!
//! The readers take only what the page shows and never guess: a file that is
//! not in that shape reads as `None`.

use wick_core::{Allow, Look};

pub const READ_UPTIME: Allow = Allow::File { path: "/proc/uptime" };
pub const READ_LOAD: Allow = Allow::File { path: "/proc/loadavg" };
pub const READ_MEMORY: Allow = Allow::File { path: "/proc/meminfo" };

pub fn uptime() -> Look {
    Look::file("/proc/uptime")
}

pub fn load() -> Look {
    Look::file("/proc/loadavg")
}

pub fn memory() -> Look {
    Look::file("/proc/meminfo")
}

/// What the board printed for these files (the last is synthetic: the kernel's default for skipping a road whose link is down, fixtures/README.md), by the look that asks: the
/// simulated machine answers with these (`simulated.rs` gathers every
/// program's through [`super::RECORDINGS`]).
pub const RECORDED: &[super::Recorded] = &[
    super::Recorded { asks: uptime, said: include_str!("../../fixtures/board/proc-uptime.txt") },
    super::Recorded { asks: load, said: include_str!("../../fixtures/board/proc-loadavg.txt") },
    super::Recorded { asks: memory, said: include_str!("../../fixtures/board/proc-meminfo.txt") },
    super::Recorded {
        asks: || Look::file("/proc/sys/net/ipv4/conf/all/rp_filter"),
        said: include_str!("../../fixtures/board/proc-rp-filter-all.txt"),
    },
    super::Recorded {
        asks: || Look::file("/proc/sys/net/ipv4/fib_multipath_hash_policy"),
        said: include_str!("../../fixtures/board/proc-fib-multipath-hash-policy.txt"),
    },
    super::Recorded { asks: || Look::file("/proc/sys/net/ipv4/conf/all/ignore_routes_with_linkdown"), said: "0\n" },
];

/// How busy the router is: the load averages and the task counts.
#[derive(Clone, Debug, PartialEq)]
pub struct Load {
    /// Average number of tasks running or waiting over 1, 5 and 15 minutes.
    pub averages: [f64; 3],
    /// Tasks running right now.
    pub running: u64,
    /// Every task (process or thread) that exists.
    pub tasks: u64,
}

/// Memory, in KiB (the kernel's "kB" means 1024 bytes).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Memory {
    pub total_kib: u64,
    /// What programs could still get without the system swapping
    /// (`MemAvailable`, Linux 3.14 and later).
    pub available_kib: u64,
}

/// Whole seconds since the router started.
pub fn parse_uptime(text: &str) -> Option<u64> {
    let first = text.split_whitespace().next()?;
    let whole = first.split('.').next()?;
    if whole.is_empty() || !whole.chars().all(|c| c.is_ascii_digit()) {
        return None;
    }
    whole.parse().ok()
}

/// `4.65 4.36 4.32 5/775 187202`.
pub fn parse_load(text: &str) -> Option<Load> {
    let words: Vec<&str> = text.split_whitespace().collect();
    let [one, five, fifteen, tasks, ..] = words.as_slice() else { return None };
    let average = |word: &str| word.parse::<f64>().ok().filter(|v| v.is_finite() && *v >= 0.0);
    let (running, all) = tasks.split_once('/')?;
    Some(Load { averages: [average(one)?, average(five)?, average(fifteen)?], running: running.parse().ok()?, tasks: all.parse().ok()? })
}

/// `MemTotal` and `MemAvailable` from `/proc/meminfo`.
pub fn parse_memory(text: &str) -> Option<Memory> {
    let value = |name: &str| {
        text.lines().find_map(|line| {
            let (key, rest) = line.split_once(':')?;
            if key.trim() != name {
                return None;
            }
            let mut words = rest.split_whitespace();
            let number = words.next()?.parse::<u64>().ok()?;
            (words.next() == Some("kB")).then_some(number)
        })
    };
    Some(Memory { total_kib: value("MemTotal")?, available_kib: value("MemAvailable")? })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::programs::fixture;

    #[test]
    fn the_boards_uptime_is_about_21_hours() {
        assert_eq!(parse_uptime(&fixture("proc-uptime.txt")), Some(75_816));
        assert_eq!(parse_uptime("abc 1"), None);
        assert_eq!(parse_uptime(""), None);
    }

    #[test]
    fn the_boards_load_and_task_counts_are_read() {
        let load = parse_load(&fixture("proc-loadavg.txt"));
        assert_eq!(load, Some(Load { averages: [4.65, 4.36, 4.32], running: 5, tasks: 775 }));
        assert_eq!(parse_load("1.0 2.0"), None);
        assert_eq!(parse_load("NaN 1 1 1/2 3"), None, "not a number is not a load");
    }

    #[test]
    fn the_boards_memory_is_its_total_and_what_is_still_available() {
        let memory = parse_memory(&fixture("proc-meminfo.txt"));
        assert_eq!(memory, Some(Memory { total_kib: 15_651_824, available_kib: 9_926_400 }));
        assert_eq!(parse_memory("MemTotal: 10 kB\n"), None, "both lines are needed");
    }
}
