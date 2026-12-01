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
//! anyway), so the public key is worked out here: a Montgomery ladder over
//! the field of integers modulo 2^255 - 19, as RFC 7748 section 5 writes it,
//! with five 51-bit limbs per number and a constant-time swap. It is tested
//! against RFC 7748's own test vectors.
//!
//! The random bytes come from the kernel (`programs/od.rs`). The private key
//! type never prints itself (`{:?}` shows "(hidden)") and has no way to be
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

/// The u-coordinate of Curve25519's base point: 9.
const BASE_POINT: [u8; 32] = {
    let mut point = [0u8; 32];
    point[0] = 9;
    point
};

/// Clear bits 0, 1, 2 and 255, set bit 254 (RFC 7748, decodeScalar25519).
fn clamp(mut k: [u8; 32]) -> [u8; 32] {
    k[0] &= 248;
    k[31] &= 127;
    k[31] |= 64;
    k
}

/// A number modulo p = 2^255 - 19, as five 51-bit limbs, lowest first.
type Field = [u64; 5];

const LIMB: u64 = (1 << 51) - 1;

/// The X25519 function of RFC 7748, section 5.
pub fn x25519(scalar: [u8; 32], u: [u8; 32]) -> [u8; 32] {
    let k = clamp(scalar);
    let x1 = decode(&u);
    let (mut x2, mut z2, mut x3, mut z3) = ([1, 0, 0, 0, 0], [0; 5], x1, [1, 0, 0, 0, 0]);
    let mut swap = 0u64;
    for t in (0..255).rev() {
        let bit = u64::from((k[t / 8] >> (t % 8)) & 1);
        swap ^= bit;
        conditional_swap(&mut x2, &mut x3, swap);
        conditional_swap(&mut z2, &mut z3, swap);
        swap = bit;
        let a = add(x2, z2);
        let aa = square(a);
        let b = sub(x2, z2);
        let bb = square(b);
        let e = sub(aa, bb);
        let c = add(x3, z3);
        let d = sub(x3, z3);
        let da = mul(d, a);
        let cb = mul(c, b);
        x3 = square(add(da, cb));
        z3 = mul(x1, square(sub(da, cb)));
        x2 = mul(aa, bb);
        z2 = mul(e, add(aa, mul_small(e, 121_665)));
    }
    conditional_swap(&mut x2, &mut x3, swap);
    conditional_swap(&mut z2, &mut z3, swap);
    encode(mul(x2, invert(z2)))
}

/// Little-endian bytes to limbs; the top bit is ignored (RFC 7748).
fn decode(bytes: &[u8; 32]) -> Field {
    let load = |at: usize| -> u64 {
        let mut word = [0u8; 8];
        word.copy_from_slice(&bytes[at..at + 8]);
        u64::from_le_bytes(word)
    };
    [load(0) & LIMB, (load(6) >> 3) & LIMB, (load(12) >> 6) & LIMB, (load(19) >> 1) & LIMB, (load(24) >> 12) & LIMB]
}

/// Limbs to little-endian bytes, fully reduced modulo p.
fn encode(h: Field) -> [u8; 32] {
    let mut h = carry(h);
    let mut q = (h[0] + 19) >> 51;
    for limb in &h[1..] {
        q = (limb + q) >> 51;
    }
    h[0] += 19 * q;
    for i in 0..4 {
        h[i + 1] += h[i] >> 51;
        h[i] &= LIMB;
    }
    h[4] &= LIMB;
    let words = [h[0] | (h[1] << 51), (h[1] >> 13) | (h[2] << 38), (h[2] >> 26) | (h[3] << 25), (h[3] >> 39) | (h[4] << 12)];
    let mut out = [0u8; 32];
    for (i, word) in words.iter().enumerate() {
        out[i * 8..i * 8 + 8].copy_from_slice(&word.to_le_bytes());
    }
    out
}

/// Bring every limb back under 2^51 (plus a little in limb 0).
fn carry(mut h: Field) -> Field {
    for i in 0..4 {
        h[i + 1] += h[i] >> 51;
        h[i] &= LIMB;
    }
    h[0] += 19 * (h[4] >> 51);
    h[4] &= LIMB;
    h[1] += h[0] >> 51;
    h[0] &= LIMB;
    h
}

fn add(a: Field, b: Field) -> Field {
    carry([a[0] + b[0], a[1] + b[1], a[2] + b[2], a[3] + b[3], a[4] + b[4]])
}

/// a - b, adding 4p first so no limb goes below zero.
fn sub(a: Field, b: Field) -> Field {
    const FOUR_P: Field = [0x1f_ffff_ffff_ffb4, 0x1f_ffff_ffff_fffc, 0x1f_ffff_ffff_fffc, 0x1f_ffff_ffff_fffc, 0x1f_ffff_ffff_fffc];
    carry([a[0] + FOUR_P[0] - b[0], a[1] + FOUR_P[1] - b[1], a[2] + FOUR_P[2] - b[2], a[3] + FOUR_P[3] - b[3], a[4] + FOUR_P[4] - b[4]])
}

/// Schoolbook multiplication; 2^255 = 19 (mod p) folds the top half down.
fn mul(a: Field, b: Field) -> Field {
    let m = |x: u64, y: u64| u128::from(x) * u128::from(y);
    let b19 = [0, b[1] * 19, b[2] * 19, b[3] * 19, b[4] * 19];
    let r = [
        m(a[0], b[0]) + m(a[1], b19[4]) + m(a[2], b19[3]) + m(a[3], b19[2]) + m(a[4], b19[1]),
        m(a[0], b[1]) + m(a[1], b[0]) + m(a[2], b19[4]) + m(a[3], b19[3]) + m(a[4], b19[2]),
        m(a[0], b[2]) + m(a[1], b[1]) + m(a[2], b[0]) + m(a[3], b19[4]) + m(a[4], b19[3]),
        m(a[0], b[3]) + m(a[1], b[2]) + m(a[2], b[1]) + m(a[3], b[0]) + m(a[4], b19[4]),
        m(a[0], b[4]) + m(a[1], b[3]) + m(a[2], b[2]) + m(a[3], b[1]) + m(a[4], b[0]),
    ];
    fold(r)
}

fn square(a: Field) -> Field {
    mul(a, a)
}

fn mul_small(a: Field, n: u64) -> Field {
    fold(a.map(|limb| u128::from(limb) * u128::from(n)))
}

/// Carry five wide limbs down to a field number.
fn fold(r: [u128; 5]) -> Field {
    let mut out = [0u64; 5];
    let mut over: u128 = 0;
    for (limb, wide) in out.iter_mut().zip(r) {
        let t = wide + over;
        *limb = (t as u64) & LIMB;
        over = t >> 51;
    }
    let low = u128::from(out[0]) + over * 19;
    out[0] = (low as u64) & LIMB;
    out[1] += (low >> 51) as u64;
    carry(out)
}

/// a^(p-2), which is 1/a modulo p (Fermat). p - 2 = 2^255 - 21 is public,
/// so walking its bits leaks nothing.
fn invert(a: Field) -> Field {
    let mut exponent = [0xffu8; 32];
    exponent[0] = 0xeb;
    exponent[31] = 0x7f;
    let mut result: Field = [1, 0, 0, 0, 0];
    for bit in (0..255).rev() {
        result = square(result);
        if (exponent[bit / 8] >> (bit % 8)) & 1 == 1 {
            result = mul(result, a);
        }
    }
    result
}

/// Swap a and b when `swap` is 1, without a branch on it.
fn conditional_swap(a: &mut Field, b: &mut Field, swap: u64) {
    let mask = 0u64.wrapping_sub(swap);
    for (x, y) in a.iter_mut().zip(b.iter_mut()) {
        let t = mask & (*x ^ *y);
        *x ^= t;
        *y ^= t;
    }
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
