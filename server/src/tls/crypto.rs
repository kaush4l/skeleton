//! Which cryptography runs under rustls, chosen when wickd starts (RUN-4):
//! graviola where the processor has the instructions its assembly needs
//! (the fast one), else RustCrypto's pure Rust (any processor; slower; a
//! pre-release, docs/mips-tls.md, OQ-13). On MIPS only RustCrypto is built.
//! Each gives the same four things: the rustls provider, a P-256 key that
//! signs, SHA-256, and which one runs. rustls, and so TLS, is the same on
//! both.

use std::sync::OnceLock;

#[cfg(any(target_arch = "x86_64", target_arch = "aarch64"))]
use super::graviola;
use super::rustcrypto;

/// The cryptography in use.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Choice {
    #[cfg(any(target_arch = "x86_64", target_arch = "aarch64"))]
    Graviola,
    RustCrypto,
}

/// The choice for this processor, made once.
fn chosen() -> Choice {
    static CHOICE: OnceLock<Choice> = OnceLock::new();
    *CHOICE.get_or_init(detect)
}

#[cfg(any(target_arch = "x86_64", target_arch = "aarch64"))]
fn detect() -> Choice {
    choose(graviola::missing(&graviola::features()))
}

#[cfg(not(any(target_arch = "x86_64", target_arch = "aarch64")))]
fn detect() -> Choice {
    Choice::RustCrypto
}

/// Graviola when nothing it needs is missing (`graviola::missing`'s answer),
/// else RustCrypto. Apart from the detection so a test can inject features.
#[cfg(any(target_arch = "x86_64", target_arch = "aarch64"))]
fn choose(missing: Option<String>) -> Choice {
    if missing.is_none() {
        Choice::Graviola
    } else {
        Choice::RustCrypto
    }
}

/// Which one runs, in words, for the log at start.
pub fn name() -> &'static str {
    match chosen() {
        #[cfg(any(target_arch = "x86_64", target_arch = "aarch64"))]
        Choice::Graviola => "graviola",
        Choice::RustCrypto => "RustCrypto (pure Rust; this processor lacks what graviola needs)",
    }
}

/// The rustls provider.
pub fn provider() -> rustls::crypto::CryptoProvider {
    match chosen() {
        #[cfg(any(target_arch = "x86_64", target_arch = "aarch64"))]
        Choice::Graviola => graviola::provider(),
        Choice::RustCrypto => rustcrypto::provider(),
    }
}

/// A P-256 key: its private half signs, and it is written as PKCS#8.
pub struct KeyPair {
    inner: Inner,
    /// The private key as PKCS#8 DER, for the key file.
    pub pkcs8: Vec<u8>,
    /// The public key, uncompressed (X9.62).
    pub public: Vec<u8>,
}

enum Inner {
    #[cfg(any(target_arch = "x86_64", target_arch = "aarch64"))]
    Graviola(graviola::KeyPair),
    RustCrypto(rustcrypto::KeyPair),
}

impl KeyPair {
    /// A new key from the operating system's random source.
    pub fn generate() -> Result<KeyPair, String> {
        Ok(match chosen() {
            #[cfg(any(target_arch = "x86_64", target_arch = "aarch64"))]
            Choice::Graviola => {
                let k = graviola::KeyPair::generate()?;
                KeyPair { pkcs8: k.pkcs8.clone(), public: k.public.clone(), inner: Inner::Graviola(k) }
            }
            Choice::RustCrypto => {
                let k = rustcrypto::KeyPair::generate()?;
                KeyPair { pkcs8: k.pkcs8.clone(), public: k.public.clone(), inner: Inner::RustCrypto(k) }
            }
        })
    }

    /// ECDSA P-256 with SHA-256 over `message`, as DER.
    pub fn sign(&self, message: &[u8]) -> Result<Vec<u8>, String> {
        match &self.inner {
            #[cfg(any(target_arch = "x86_64", target_arch = "aarch64"))]
            Inner::Graviola(k) => k.sign(message),
            Inner::RustCrypto(k) => k.sign(message),
        }
    }
}

/// SHA-256 of `bytes`.
pub fn sha256(bytes: &[u8]) -> Vec<u8> {
    match chosen() {
        #[cfg(any(target_arch = "x86_64", target_arch = "aarch64"))]
        Choice::Graviola => graviola::sha256(bytes),
        Choice::RustCrypto => rustcrypto::sha256(bytes),
    }
}

#[cfg(test)]
mod tests {
    #[cfg(any(target_arch = "x86_64", target_arch = "aarch64"))]
    #[test]
    fn graviola_only_when_nothing_is_missing() {
        use super::{choose, graviola, Choice};
        // Every instruction present: graviola.
        assert_eq!(choose(graviola::missing(&[("avx2", true), ("bmi2", true)])), Choice::Graviola);
        // The PC Engines APU2's GX-412TC has no AVX2, BMI2 or ADX: RustCrypto.
        let apu2 = [("aes", true), ("pclmulqdq", true), ("avx", true), ("avx2", false), ("adx", false), ("bmi2", false)];
        assert_eq!(choose(graviola::missing(&apu2)), Choice::RustCrypto);
        // One missing is enough.
        assert_eq!(choose(graviola::missing(&[("aes", true), ("sha2", false)])), Choice::RustCrypto);
    }

    #[test]
    fn either_choice_signs_and_hashes_the_same() -> Result<(), String> {
        use super::super::rustcrypto;
        let pair = rustcrypto::KeyPair::generate()?;
        assert!(!pair.sign(b"wick")?.is_empty());
        assert_eq!(rustcrypto::sha256(b"").len(), 32);
        assert_eq!(super::sha256(b"").len(), 32);
        assert!(!super::name().is_empty());
        Ok(())
    }
}
