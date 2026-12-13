//! TLS cryptography where graviola has no code (the MIPS routers) or the
//! processor cannot run it (an x86-64 without AVX2, BMI2 and ADX, an arm64
//! without the crypto extension; `crypto.rs` chooses at start):
//! RustCrypto's pure-Rust provider for rustls, and its p256 and sha2 for
//! the self-signed certificate. No C compiler; slower than graviola's
//! assembly, the same TLS.

use p256::ecdsa::signature::Signer as _;
use p256::ecdsa::{Signature, SigningKey};
use p256::pkcs8::EncodePrivateKey as _;
use sha2::Digest as _;

/// The rustls provider.
pub fn provider() -> rustls::crypto::CryptoProvider {
    rustls_rustcrypto::provider()
}

/// How many 32-byte draws a new key may take: a draw that is not a valid
/// P-256 scalar (about one in 2^32) is drawn again.
const KEY_TRIES: usize = 4;

/// A P-256 key: its private half signs, and it is written as PKCS#8.
pub struct KeyPair {
    key: SigningKey,
    /// The private key as PKCS#8 DER, for the key file.
    pub pkcs8: Vec<u8>,
    /// The public key, uncompressed (X9.62).
    pub public: Vec<u8>,
}

impl KeyPair {
    /// A new key from the operating system's random source (the same
    /// `/dev/urandom` read as every other secret, `secrets.rs`).
    pub fn generate() -> Result<KeyPair, String> {
        for _ in 0..KEY_TRIES {
            let bytes = crate::secrets::random_bytes(32)?;
            let Ok(key) = SigningKey::from_slice(&bytes) else { continue };
            let pkcs8 = key.to_pkcs8_der().map_err(|e| format!("Could not write the TLS key: {e}."))?.as_bytes().to_vec();
            let public = key.verifying_key().to_sec1_point(false).as_bytes().to_vec();
            return Ok(KeyPair { key, pkcs8, public });
        }
        Err("Could not make a TLS key: the random source gave no valid P-256 key.".into())
    }

    /// ECDSA P-256 with SHA-256 over `message`, as DER.
    pub fn sign(&self, message: &[u8]) -> Result<Vec<u8>, String> {
        let signature: Signature = self.key.try_sign(message).map_err(|e| e.to_string())?;
        Ok(signature.to_der().as_bytes().to_vec())
    }
}

/// SHA-256 of `bytes`.
pub fn sha256(bytes: &[u8]) -> Vec<u8> {
    sha2::Sha256::digest(bytes).to_vec()
}
