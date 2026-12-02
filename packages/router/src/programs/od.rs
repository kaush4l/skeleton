//! `od`: reads random bytes from the kernel, for things that must be made
//! once and never guessed (a tunnel's private key, the local IPv6 prefix).
//!
//! Jobs and ways do no input or output, so they cannot ask the operating
//! system for random numbers themselves. Instead a way asks one fixed,
//! read-only question: `od -A n -t x1 -N 32 /dev/urandom`, which prints 32
//! bytes from the kernel's random source (a CSPRNG; on Linux `/dev/urandom`
//! never blocks once seeded) as hex. `od` is part of coreutils, so it is on
//! every Linux machine. The bytes are used only in a plan (and, for the key,
//! only in a file marked secret), never shown.
//!
//! A way asks this only when it needs something new: a way that already has
//! its key or prefix does not ask. A second, longer question gives 64 bytes
//! at once ([`more_random`]): two keys' worth, for a new tunnel end whose
//! private key and pre-shared key the router makes together.

use wick_core::{Allow, Look};

/// How many random bytes one look gives.
pub const RANDOM_BYTES: usize = 32;

pub const READ_RANDOM: Allow = Allow::Program { program: "od", args: &["-A", "n", "-t", "x1", "-N", "32", "/dev/urandom"] };

/// `od -A n -t x1 -N 32 /dev/urandom`
pub fn random() -> Look {
    Look::command("od", &["-A", "n", "-t", "x1", "-N", "32", "/dev/urandom"])
}

/// How many random bytes the longer look gives.
pub const MORE_RANDOM_BYTES: usize = 64;

pub const READ_MORE_RANDOM: Allow = Allow::Program { program: "od", args: &["-A", "n", "-t", "x1", "-N", "64", "/dev/urandom"] };

/// `od -A n -t x1 -N 64 /dev/urandom`
pub fn more_random() -> Look {
    Look::command("od", &["-A", "n", "-t", "x1", "-N", "64", "/dev/urandom"])
}

/// What the board printed for these reads (synthetic bytes, fixtures/README.md), by the look that asks: the
/// simulated machine answers with these (`simulated.rs` gathers every
/// program's through [`super::RECORDINGS`]).
pub const RECORDED: &[super::Recorded] = &[
    super::Recorded { asks: random, said: include_str!("../../fixtures/board/od-random.txt") },
    super::Recorded { asks: more_random, said: include_str!("../../fixtures/board/od-random-64.txt") },
];

/// Read exactly 32 two-digit hex bytes (lines starting with `#` skipped).
/// Anything else is `None`: a way never uses a short or odd answer.
pub fn parse_random(text: &str) -> Option<[u8; RANDOM_BYTES]> {
    parse_bytes(text)
}

/// Read exactly 64 two-digit hex bytes, the answer to [`more_random`].
pub fn parse_more_random(text: &str) -> Option<[u8; MORE_RANDOM_BYTES]> {
    parse_bytes(text)
}

/// Exactly `N` two-digit hex bytes, or `None`.
fn parse_bytes<const N: usize>(text: &str) -> Option<[u8; N]> {
    let words: Vec<&str> = text.lines().filter(|l| !l.starts_with('#')).flat_map(str::split_whitespace).collect();
    if words.len() != N {
        return None;
    }
    let mut bytes = [0u8; N];
    for (byte, word) in bytes.iter_mut().zip(words) {
        if word.len() != 2 {
            return None;
        }
        *byte = u8::from_str_radix(word, 16).ok()?;
    }
    Some(bytes)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::programs::fixture;

    #[test]
    fn thirty_two_hex_bytes_are_read_and_nothing_else() {
        let bytes = parse_random(&fixture("od-random.txt"));
        assert_eq!(bytes.map(|b| (b[0], b[31])), Some((0x4a, 0xe7)));
        assert_eq!(parse_random(" 4a 7f\n"), None, "too few bytes");
        assert_eq!(parse_random(&format!("{} zz", " 00".repeat(31))), None, "not hex");
        assert_eq!(parse_random(&" 000".repeat(32)), None, "not two digits");
        let more = parse_more_random(&fixture("od-random-64.txt"));
        assert_eq!(more.map(|b| (b[0], b[63])), Some((0x19, 0x5c)));
        assert_eq!(parse_more_random(&fixture("od-random.txt")), None, "32 bytes are not 64");
    }
}
