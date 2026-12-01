//! Secrets: random tokens, comparing them safely, and hashing passwords.
//!
//! - **Random values** (session ids, CSRF tokens, plan ids, the MCP token,
//!   password salts) come from the operating system's random source,
//!   `/dev/urandom` (a CSPRNG; on Linux it never blocks once seeded). If it
//!   cannot be read, wickd fails rather than make weak tokens.
//! - **Comparing a secret** with what a client sent takes the same time
//!   whether the first byte or the last one differs ([`same`]), so timing
//!   cannot reveal how much of a guess was right.
//! - **Passwords and the MCP token are stored only as Argon2id hashes**
//!   (the PHC string `$argon2id$v=19$m=...`), never as themselves.
//! - **The journal's chain**: [`chain`] hashes the previous line's hash and
//!   one line's text with BLAKE2b-256 (RFC 7693), so an edited or removed
//!   journal line shows (docs/standard.md E-10).
//! - **Typing a password**: [`ask`] turns the terminal's echo off with the
//!   system's `stty` program (run with its argument list, never a shell)
//!   and back on afterwards, so the password is not shown or kept in the
//!   terminal's scrollback.

use std::fs::File;
use std::io::{BufRead, Read, Write};
use std::process::{Command, Stdio};

use argon2::password_hash::{PasswordHasher, PasswordVerifier};
use argon2::Argon2;
use blake2::{Blake2b256, Digest};
use subtle::ConstantTimeEq;

/// `count` random bytes from the operating system.
pub fn random_bytes(count: usize) -> Result<Vec<u8>, String> {
    let mut bytes = vec![0u8; count];
    File::open("/dev/urandom")
        .and_then(|mut source| source.read_exact(&mut bytes))
        .map_err(|e| format!("Could not read random bytes from /dev/urandom: {e}."))?;
    Ok(bytes)
}

/// How many bytes of randomness a token holds (256 bits).
const TOKEN_BYTES: usize = 32;

/// A random token: 32 bytes (256 bits), written as 64 hex characters.
pub fn token() -> Result<String, String> {
    Ok(random_bytes(TOKEN_BYTES)?.iter().map(|b| format!("{b:02x}")).collect())
}

/// Could this be a token [`token`] made (64 lower-case hex characters)?
/// Anything else is wrong without hashing it.
pub fn looks_like_token(text: &str) -> bool {
    text.len() == TOKEN_BYTES * 2 && text.chars().all(|c| c.is_ascii_hexdigit() && !c.is_ascii_uppercase())
}

/// The next head of the journal's chain: BLAKE2b-256 of the previous head,
/// a line break, and this line's text, as 64 lower-case hex digits. (A
/// line's text never holds a line break, so the two parts cannot be shifted
/// into each other.)
pub fn chain(previous: &str, text: &str) -> String {
    let mut hash = Blake2b256::new();
    hash.update(previous.as_bytes());
    hash.update(b"\n");
    hash.update(text.as_bytes());
    hash.finalize().iter().map(|b| format!("{b:02x}")).collect()
}

/// Do two secrets match? Every byte is compared, whatever the first
/// difference; only the length (which is not secret) can end it early.
/// The comparison is the `subtle` crate's, not a loop of our own: a
/// compiler may turn a hand-written loop back into an early exit, and
/// `subtle` is written so it cannot (architecture A27).
pub fn same(expected: &[u8], given: &[u8]) -> bool {
    bool::from(expected.ct_eq(given))
}

/// Hash a password (or token) with Argon2id and a fresh random salt.
pub fn hash(secret: &str) -> Result<String, String> {
    let salt = random_bytes(16)?;
    Argon2::default()
        .hash_password_with_salt(secret.as_bytes(), &salt)
        .map(|hash| hash.to_string())
        .map_err(|e| format!("Could not hash the secret: {e}."))
}

/// Does this secret match the stored hash? A malformed hash never matches.
pub fn verify(secret: &str, stored: &str) -> bool {
    Argon2::default().verify_password(secret.as_bytes(), stored).is_ok()
}

/// The rules for the admin password (NIST SP 800-63B for a single factor:
/// at least 15 characters, long ones allowed, no composition rules, not a
/// commonly used password).
pub fn password_problem(password: &str) -> Option<String> {
    const COMMON: &[&str] = &[
        "passwordpassword",
        "password1234567",
        "123456789012345",
        "qwertyuiopasdfg",
        "adminadminadmin",
        "letmeinletmein1",
        "iloveyouiloveyou",
        "wick-router-admin",
        "changemechangeme",
    ];
    let length = password.chars().count();
    if length < 15 {
        return Some("The password must be at least 15 characters long. A few unrelated words make a good one.".into());
    }
    if length > 256 {
        return Some("The password can be at most 256 characters long.".into());
    }
    if password.chars().any(char::is_control) {
        return Some("The password cannot contain control characters.".into());
    }
    let lower = password.to_lowercase();
    if COMMON.contains(&lower.as_str()) || lower.contains("wick") && length < 20 || password.chars().all(|c| password.starts_with(c)) {
        return Some("That password is too easy to guess. Choose something else.".into());
    }
    None
}

/// Ask for a secret on the terminal without showing it. When stdin is not a
/// terminal (a script pipes it in), the line is read as it comes.
pub fn ask(prompt: &str) -> Result<String, String> {
    eprint!("{prompt}");
    let _ = std::io::stderr().flush();
    let hidden = set_echo(false);
    let mut line = String::new();
    let read = std::io::stdin().lock().read_line(&mut line);
    if hidden {
        set_echo(true);
        eprintln!();
    }
    read.map_err(|e| format!("Could not read the answer: {e}."))?;
    Ok(line.trim_end_matches(['\r', '\n']).to_string())
}

/// Turn the terminal's echo off or on; true when it worked (stdin is a
/// terminal and `stty` exists).
fn set_echo(on: bool) -> bool {
    let setting = if on { "echo" } else { "-echo" };
    Command::new("stty")
        .arg(setting)
        .stdin(Stdio::inherit())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .is_ok_and(|s| s.success())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tokens_are_long_random_and_different() {
        let (a, b) = (token(), token());
        assert!(a.as_ref().is_ok_and(|t| t.len() == 64 && t.chars().all(|c| c.is_ascii_hexdigit())));
        assert!(a.as_deref().is_ok_and(looks_like_token));
        assert_ne!(a, b);
        assert!(!looks_like_token("short") && !looks_like_token(&"F".repeat(64)));
    }

    #[test]
    fn comparing_secrets_needs_every_byte() {
        assert!(same(b"abcdef", b"abcdef"));
        assert!(!same(b"abcdef", b"abcdeg"));
        assert!(!same(b"abcdef", b"abcde"));
    }

    #[test]
    fn a_hash_verifies_its_secret_and_nothing_else() {
        let stored = hash("a long and unrelated passphrase");
        assert!(stored.as_ref().is_ok_and(|h| h.starts_with("$argon2id$")));
        let stored = stored.unwrap_or_default();
        assert!(verify("a long and unrelated passphrase", &stored));
        assert!(!verify("a long and unrelated passphras", &stored));
        assert!(!verify("anything", "not a hash"));
    }

    #[test]
    fn the_chain_hash_is_blake2b_256_of_the_head_and_the_line() {
        // BLAKE2b-256 of "\n" alone (an empty head and an empty line), as
        // Python's hashlib.blake2b(b"\n", digest_size=32) gives it.
        assert_eq!(chain("", ""), "5b4b01a4a3892ea3751793da57f072ae08eec694ddcda872239fc8239e4bcd1b");
        assert_eq!(chain("a", "b").len(), 64);
        assert_ne!(chain("a", "b"), chain("a", "c"));
        assert_ne!(chain("ab", ""), chain("a", "b"), "the head and the text cannot be shifted into each other");
    }

    #[test]
    fn short_or_common_passwords_are_refused() {
        assert!(password_problem("short").is_some());
        assert!(password_problem("password1234567").is_some());
        assert!(password_problem("aaaaaaaaaaaaaaaaaaaa").is_some());
        assert!(password_problem("copper kettle river lamp").is_none());
    }
}
