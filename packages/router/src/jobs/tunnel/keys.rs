//! WireGuard keys: a private key made from random bytes, the public key that
//! belongs to it, and how both are written (base64).
//!
//! In plain words: a tunnel end has two keys. The private one stays on the
//! router, in one file only its owner may read, and is never shown. The
//! public one is worked out from it and given to the other end (a phone),
//! which uses it to know it is really talking to this router.
//!
//! Expert terms: WireGuard uses Curve25519 (X25519, RFC 7748). A private key
//! is 32 random bytes, "clamped" (bits 0, 1, 2 and 255 cleared, bit 254
//! set); the public key is the X25519 function of the private key and the
//! base point 9. Keys are written in base64 (RFC 4648), 44 characters. The
//! router has no `wg` tool (and `wg show ... dump` would print private keys
//! anyway), so the public key is worked out in wickd, by the audited
//! `x25519-dalek` crate (architecture A27: no cryptography written by
//! hand). The tests check it against RFC 7748's own test vectors.
//!
//! A pre-shared key ([`PresharedKey`]) is 32 more random bytes, which both
//! ends of one pair hold. The random bytes come from the kernel
//! (`programs/od.rs`). The private key type never prints itself (`{:?}` shows "(hidden)") and has no way to be
//! stored in a settings file: it lives in the NetworkManager profile file
//! (mode 0600) and nowhere else.

use std::fmt;

use serde::{Deserialize, Serialize};

/// The base64 alphabet (RFC 4648, section 4).
const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

/// A WireGuard key in base64: 32 bytes are 43 characters and one `=`.
const KEY_TEXT: usize = 44;

/// 32 bytes as base64, with its one padding `=`.
pub fn base64(bytes: &[u8; 32]) -> String {
    let mut text = String::with_capacity(KEY_TEXT);
    for chunk in bytes.chunks(3) {
        let b = [chunk[0], chunk.get(1).copied().unwrap_or(0), chunk.get(2).copied().unwrap_or(0)];
        let n = (u32::from(b[0]) << 16) | (u32::from(b[1]) << 8) | u32::from(b[2]);
        let symbols = [n >> 18, n >> 12, n >> 6, n].map(|i| char::from(ALPHABET[(i & 63) as usize]));
        let kept = chunk.len() + 1;
        text.extend(symbols.iter().take(kept));
        text.extend(std::iter::repeat_n('=', 4 - kept));
    }
    text
}

/// Read a base64 WireGuard key strictly: 44 characters of the alphabet
/// ending in one `=`, in its one canonical spelling (the unused low bits of
/// the last symbol are zero).
pub fn from_base64(text: &str) -> Option<[u8; 32]> {
    let body = text.strip_suffix('=')?;
    if text.len() != KEY_TEXT || body.contains('=') {
        return None;
    }
    let mut bits: u64 = 0;
    let mut count = 0;
    let mut bytes = Vec::with_capacity(32);
    for c in body.bytes() {
        let value = ALPHABET.iter().position(|a| *a == c)? as u64;
        bits = (bits << 6) | value;
        count += 6;
        if count >= 8 {
            count -= 8;
            bytes.push((bits >> count) as u8);
            bits &= (1 << count) - 1;
        }
    }
    if bits != 0 {
        return None;
    }
    bytes.try_into().ok()
}

/// A public key someone gave the router (a peer's), checked: valid base64 of
/// exactly 32 bytes, in its canonical spelling.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct PublicKey(String);

impl PublicKey {
    pub fn parse(text: &str) -> Result<PublicKey, String> {
        match from_base64(text) {
            Some(bytes) if bytes != [0; 32] => Ok(PublicKey(text.to_string())),
            _ => Err(format!(
                "\"{}\" is not a WireGuard public key (44 characters of base64 ending in =, like the one wg pubkey prints).",
                text.chars().filter(|c| !c.is_control()).take(50).collect::<String>()
            )),
        }
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for PublicKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl TryFrom<String> for PublicKey {
    type Error = String;
    fn try_from(text: String) -> Result<PublicKey, String> {
        PublicKey::parse(&text)
    }
}

impl From<PublicKey> for String {
    fn from(key: PublicKey) -> String {
        key.0
    }
}

/// The router's own private key. Never printed, never serialized.
#[derive(Clone, PartialEq, Eq)]
pub struct PrivateKey([u8; 32]);

impl PrivateKey {
    /// A key from 32 random bytes, clamped as X25519 (and `wg genkey`) do.
    pub fn from_random(bytes: [u8; 32]) -> PrivateKey {
        PrivateKey(clamp(bytes))
    }

    /// Read back a key from the profile file wick wrote.
    pub fn from_base64(text: &str) -> Option<PrivateKey> {
        from_base64(text).map(PrivateKey)
    }

    /// The key as base64: only for the owner-only profile file, where the
    /// command that writes it marks it secret.
    pub fn expose(&self) -> String {
        base64(&self.0)
    }

    /// The public key that belongs to it.
    pub fn public(&self) -> PublicKey {
        PublicKey(base64(&x25519(self.0, BASE_POINT)))
    }
}

impl fmt::Debug for PrivateKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("PrivateKey((hidden))")
    }
}

/// A pre-shared key: 32 random bytes that both ends of one pair hold, mixed
/// into WireGuard's handshake as an extra symmetric layer (the WireGuard
/// paper, section 5.2: against a future quantum computer breaking
/// Curve25519). Made on the router from the kernel's random bytes, written
/// only into the owner-only profile file and the one-time config of the new
/// end. Never printed, never serialized.
#[derive(Clone, PartialEq, Eq)]
pub struct PresharedKey([u8; 32]);

impl PresharedKey {
    /// A key from 32 random bytes, as they are (`wg genpsk` clamps nothing).
    pub fn from_random(bytes: [u8; 32]) -> PresharedKey {
        PresharedKey(bytes)
    }

    /// Read back a key from the profile file wick wrote.
    pub fn from_base64(text: &str) -> Option<PresharedKey> {
        from_base64(text).map(PresharedKey)
    }

    /// The key as base64: only for the owner-only files, where the command
    /// that writes it marks it secret.
    pub fn expose(&self) -> String {
        base64(&self.0)
    }
}

impl fmt::Debug for PresharedKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("PresharedKey((hidden))")
    }
}

/// The u-coordinate of Curve25519's base point: 9 (RFC 7748, section 4.1).
const BASE_POINT: [u8; 32] = x25519_dalek::X25519_BASEPOINT_BYTES;

/// Clear bits 0, 1, 2 and 255, set bit 254 (RFC 7748, decodeScalar25519),
/// as `wg genkey` does before it stores a private key. This is the key's
/// format, not arithmetic: the X25519 function below clamps again by itself.
fn clamp(mut k: [u8; 32]) -> [u8; 32] {
    k[0] &= 248;
    k[31] &= 127;
    k[31] |= 64;
    k
}

/// The X25519 function of RFC 7748, section 5.
///
/// Why a crate: cryptography is never written by hand in this project
/// (architecture A27). A home-made curve can be right on every test vector
/// and still leak the key through its timing; `x25519-dalek` is the dalek
/// project's audited, constant-time, pure-Rust implementation, the one most
/// Rust WireGuard code uses.
pub fn x25519(scalar: [u8; 32], u: [u8; 32]) -> [u8; 32] {
    x25519_dalek::x25519(scalar, u)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hex(text: &str) -> [u8; 32] {
        let mut out = [0u8; 32];
        for (i, byte) in out.iter_mut().enumerate() {
            *byte = u8::from_str_radix(&text[i * 2..i * 2 + 2], 16).unwrap_or(0);
        }
        out
    }

    #[test]
    fn x25519_matches_rfc_7748_section_5_2() {
        let scalar = hex("a546e36bf0527c9d3b16154b82465edd62144c0ac1fc5a18506a2244ba449ac4");
        let u = hex("e6db6867583030db3594c1a424b15f7c726624ec26b3353b10a903a6d0ab1c4c");
        assert_eq!(x25519(scalar, u), hex("c3da55379de9c6908e94ea4df28d084f32eccf03491c71f754b4075577a28552"));
    }

    #[test]
    fn x25519_matches_rfc_7748_section_5_2_second_vector_and_one_iteration() {
        let scalar = hex("4b66e9d4d1b4673c5ad22691957d6af5c11b6421e0ea01d42ca4169e7918ba0d");
        let u = hex("e5210f12786811d3f4b7959d0538ae2c31dbe7106fc03c3efc4cd549c715a493");
        assert_eq!(x25519(scalar, u), hex("95cbde9476e8907d7aade45cb4b873f88b595a68799fa152e6f8f7647aac7957"));
        // "After one iteration": k and u both start as the base point.
        assert_eq!(x25519(BASE_POINT, BASE_POINT), hex("422c8e7a6227d7bca1350b3e2bb7279f7897b87bb6854b783c60e80311ae3079"));
    }

    #[test]
    fn public_keys_and_the_shared_secret_match_rfc_7748_section_6_1() {
        let alice = hex("77076d0a7318a57d3c16c17251b26645df4c2f87ebc0992ab177fba51db92c2a");
        let bob = hex("5dab087e624a8a4b79e17f8b83800ee66f3bb1292618b6fd1c2f8b27ff88e0eb");
        let alice_public = x25519(alice, BASE_POINT);
        let bob_public = x25519(bob, BASE_POINT);
        assert_eq!(alice_public, hex("8520f0098930a754748b7ddcb43ef75a0dbf3a0d26381af4eba4a98eaa9b4e6a"));
        assert_eq!(bob_public, hex("de9edb7d7b7dc1b4d35b61c2ece435373f8343c85b78674dadfc7e146f882b4f"));
        let shared = hex("4a5d9d5ba4ce2de1728e3bf480350f25e07e21c947d19e3376f09b3c1e161742");
        assert_eq!((x25519(alice, bob_public), x25519(bob, alice_public)), (shared, shared));
    }

    #[test]
    fn base64_round_trips_and_has_one_spelling() {
        let bytes = hex("8520f0098930a754748b7ddcb43ef75a0dbf3a0d26381af4eba4a98eaa9b4e6a");
        let text = base64(&bytes);
        assert!(text.len() == 44 && text.starts_with("hSDw") && text.ends_with('='), "{text}");
        assert_eq!(from_base64(&text), Some(bytes));
        assert_eq!(base64(&[0u8; 32]), "AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA=");
        assert_eq!(from_base64("AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAB="), None, "the last symbol's unused bits must be zero");
        for bad in ["", "abc=", &text[..43], &format!("{}A", &text[..43]), &text.replacen('h', "-", 1), &format!("{text}\n")] {
            assert_eq!(from_base64(bad), None, "{bad:?}");
        }
    }

    #[test]
    fn a_private_key_never_prints_itself_and_gives_its_public_key() {
        let key = PrivateKey::from_random(hex("77076d0a7318a57d3c16c17251b26645df4c2f87ebc0992ab177fba51db92c2a"));
        assert_eq!(format!("{key:?}"), "PrivateKey((hidden))");
        assert_eq!(key.public().as_str(), base64(&hex("8520f0098930a754748b7ddcb43ef75a0dbf3a0d26381af4eba4a98eaa9b4e6a")));
        assert_eq!(PrivateKey::from_base64(&key.expose()), Some(key));
    }

    #[test]
    fn a_public_key_is_44_characters_of_base64() {
        let good = base64(&hex("8520f0098930a754748b7ddcb43ef75a0dbf3a0d26381af4eba4a98eaa9b4e6a"));
        assert!(PublicKey::parse(&good).is_ok());
        let zero = base64(&[0u8; 32]);
        for bad in [&good[..43], zero.as_str(), "not a key", &format!("{good};rm")] {
            assert!(PublicKey::parse(bad).is_err(), "{bad}");
        }
    }
}
