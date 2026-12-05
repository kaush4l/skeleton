//! TLS cryptography on arm64 and x86-64: graviola (pure Rust and Rust
//! assembly, formally verified s2n-bignum routines, by rustls's author).

use graviola::hashing::{Hash, Sha256};
use graviola::signing::ecdsa::{SigningKey, P256};

/// The rustls provider.
pub fn provider() -> rustls::crypto::CryptoProvider {
    rustls_graviola::default_provider()
}

/// The longest PKCS#8 a P-256 key takes (138 bytes).
const PKCS8_MOST: usize = 256;

/// The most an ECDSA P-256 signature takes in DER (72 bytes).
const SIGNATURE_MOST: usize = 128;

/// A P-256 key: its private half signs, and it is written as PKCS#8.
pub struct KeyPair {
    key: SigningKey<P256>,
    /// The private key as PKCS#8 DER, for the key file.
    pub pkcs8: Vec<u8>,
    /// The public key, uncompressed (X9.62).
    pub public: Vec<u8>,
}

impl KeyPair {
    /// A new key from the operating system's random source.
    pub fn generate() -> Result<KeyPair, String> {
        let key = SigningKey::<P256>::generate().map_err(|e| format!("Could not make a TLS key: {e:?}."))?;
        let mut buffer = [0u8; PKCS8_MOST];
        let pkcs8 = key.to_pkcs8_der(&mut buffer).map_err(|e| format!("Could not write the TLS key: {e:?}."))?.to_vec();
        let public = key.private_key.public_key_uncompressed().to_vec();
        Ok(KeyPair { key, pkcs8, public })
    }

    /// ECDSA P-256 with SHA-256 over `message`, as DER.
    pub fn sign(&self, message: &[u8]) -> Result<Vec<u8>, String> {
        let mut signature = [0u8; SIGNATURE_MOST];
        self.key.sign_asn1::<Sha256>(&[message], &mut signature).map(<[u8]>::to_vec).map_err(|e| format!("{e:?}"))
    }
}

/// SHA-256 of `bytes`.
pub fn sha256(bytes: &[u8]) -> Vec<u8> {
    Sha256::hash(bytes).as_ref().to_vec()
}

/// The instructions graviola's assembly needs, each with whether this
/// processor has it (arm64: AES, carry-less multiply and SHA-2, most since
/// about 2016, not a Raspberry Pi 4; x86-64: AES, PCLMULQDQ, AVX2, BMI2 and
/// ADX, most since about 2014 to 2015, not the APU2's Jaguar cores). A
/// missing one would stop wickd at the first TLS connection, so `crypto.rs`
/// looks here at start and uses RustCrypto instead.
#[cfg(target_arch = "aarch64")]
pub fn features() -> Vec<(&'static str, bool)> {
    vec![
        ("neon", std::arch::is_aarch64_feature_detected!("neon")),
        ("aes", std::arch::is_aarch64_feature_detected!("aes")),
        ("pmull", std::arch::is_aarch64_feature_detected!("pmull")),
        ("sha2", std::arch::is_aarch64_feature_detected!("sha2")),
    ]
}

#[cfg(target_arch = "x86_64")]
pub fn features() -> Vec<(&'static str, bool)> {
    vec![
        ("aes", std::arch::is_x86_feature_detected!("aes")),
        ("pclmulqdq", std::arch::is_x86_feature_detected!("pclmulqdq")),
        ("ssse3", std::arch::is_x86_feature_detected!("ssse3")),
        ("avx", std::arch::is_x86_feature_detected!("avx")),
        ("avx2", std::arch::is_x86_feature_detected!("avx2")),
        ("adx", std::arch::is_x86_feature_detected!("adx")),
        ("bmi2", std::arch::is_x86_feature_detected!("bmi2")),
    ]
}

/// The instructions in `have` that this processor lacks, in words.
pub fn missing(have: &[(&str, bool)]) -> Option<String> {
    let missing: Vec<&str> = have.iter().filter(|(_, present)| !present).map(|(name, _)| *name).collect();
    (!missing.is_empty()).then(|| format!("this processor lacks the {} instructions its cryptography needs.", missing.join(", ")))
}
