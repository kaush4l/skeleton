//! TLS for the admin pages and MCP (docs/judging WB2-05, BB2-01;
//! docs/standard.md C-11).
//!
//! Without it, the admin password and the session cookie cross the home
//! network in clear, readable by any device that can listen there. With
//! it, every listener speaks HTTPS only.
//!
//! - **When.** `"tls"` in wickd.json: `auto` (the default) turns TLS on
//!   whenever wickd listens on anything but loopback; `on` always; `off`
//!   never (plain HTTP, as before, the owner's explicit choice).
//! - **Which certificate.** The owner's own (`tls_certificate` and
//!   `tls_key`, PEM files, for example from `tailscale cert`), or else one
//!   wickd makes once, at its first start with TLS: a P-256 key from the
//!   operating system's random source, and a self-signed certificate for
//!   the listen addresses and `hostnames`, kept in `<state>/tls/`
//!   (`certificate.pem`, and `key.pem` owner-only). A browser warns about a self-signed certificate the first
//!   time; the certificate's SHA-256 fingerprint is printed at start and
//!   written in the journal, so the owner can check it is the router's.
//! - **What it costs.** Nothing written by hand: `rustls` (the TLS
//!   protocol) with `rustls-graviola` and `graviola` (the cryptography:
//!   pure Rust and Rust assembly, no C compiler, by rustls's author; it
//!   needs a processor with AES and SHA-2 instructions, checked here at
//!   start, never discovered by a crash), and `rcgen` (writes the
//!   certificate). TLS 1.3 and 1.2 only.
//! - **What changes on the pages** (`guard.rs`): the session cookie is
//!   `__Host-wick_session` with `Secure`, the Origin must be `https://`,
//!   and every answer carries `Strict-Transport-Security`.

use std::net::SocketAddr;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use graviola::hashing::{Hash, Sha256};
use graviola::signing::ecdsa::{SigningKey, P256};
use rustls::pki_types::pem::PemObject;
use rustls::pki_types::{CertificateDer, PrivateKeyDer};
use serde::Deserialize;
use wick_router::files::{read_own, write_private};

/// When TLS is on (`"tls"` in wickd.json).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Tls {
    /// On whenever wickd listens on anything but loopback.
    #[default]
    Auto,
    On,
    Off,
}

impl Tls {
    /// Is TLS on for these listen addresses?
    pub fn wanted(self, listen: &[SocketAddr]) -> bool {
        match self {
            Tls::On => true,
            Tls::Off => false,
            Tls::Auto => listen.iter().any(|a| !a.ip().is_loopback()),
        }
    }
}

/// What the listeners serve with, and what the owner is told about it.
pub struct Served {
    pub config: rustls::ServerConfig,
    /// The certificate's SHA-256 fingerprint, `AB:CD:...`.
    pub fingerprint: String,
    /// Where the certificate came from, in words.
    pub source: String,
}

/// The most a certificate or key file may be.
const LONGEST_PEM: u64 = 64 * 1024;

/// The TLS setup for these listen addresses and names: the owner's
/// certificate when given, else the one wickd made (made now the first
/// time). Refuses, with why, on a processor the cryptography cannot use.
pub fn served(state: &Path, given: Option<(&Path, &Path)>, listen: &[SocketAddr], names: &[String]) -> Result<Served, String> {
    if let Some(problem) = processor_problem() {
        return Err(format!(
            "TLS cannot run here: {problem} Set \"tls\": \"off\" in wickd.json to serve plain HTTP on the home network instead (passwords then cross it in clear), or listen on loopback only."
        ));
    }
    let (chain, key, source) = match given {
        Some((certificate, key)) => {
            let chain = read_certificates(certificate)?;
            let key = PrivateKeyDer::from_pem_file(key).map_err(|e| format!("Could not read the TLS key {}: {e}.", key.display()))?;
            (chain, key, format!("the owner's certificate {}", certificate.display()))
        }
        None => {
            let folder = state.join("tls");
            let (certificate, key) = own_certificate(&folder, listen, names)?;
            (vec![certificate], key, format!("a self-signed certificate wickd made ({})", folder.display()))
        }
    };
    let fingerprint = chain.first().map(|c| fingerprint(c.as_ref())).unwrap_or_default();
    let provider = Arc::new(rustls_graviola::default_provider());
    let config = rustls::ServerConfig::builder_with_provider(provider)
        .with_protocol_versions(&[&rustls::version::TLS13, &rustls::version::TLS12])
        .map_err(|e| format!("TLS could not be set up: {e}."))?
        .with_no_client_auth()
        .with_single_cert(chain, key)
        .map_err(|e| format!("The TLS certificate and key do not make a pair wickd can use: {e}."))?;
    Ok(Served { config, fingerprint, source })
}

fn read_certificates(path: &Path) -> Result<Vec<CertificateDer<'static>>, String> {
    let text = read_own(path, LONGEST_PEM)?.ok_or_else(|| format!("The TLS certificate {} does not exist.", path.display()))?;
    let chain: Vec<CertificateDer<'static>> = CertificateDer::pem_slice_iter(text.as_bytes())
        .collect::<Result<_, _>>()
        .map_err(|e| format!("Could not read the TLS certificate {}: {e}.", path.display()))?;
    if chain.is_empty() {
        return Err(format!("{} holds no certificate.", path.display()));
    }
    Ok(chain)
}

/// The certificate and key wickd made, from `folder`, or made now and kept
/// there: `certificate.pem` (anyone may compare it) and `key.pem`
/// (owner-only).
fn own_certificate(
    folder: &Path,
    listen: &[SocketAddr],
    names: &[String],
) -> Result<(CertificateDer<'static>, PrivateKeyDer<'static>), String> {
    let (certificate_path, key_path) = (folder.join("certificate.pem"), folder.join("key.pem"));
    if !(certificate_path.exists() && key_path.exists()) {
        let (certificate_pem, key_der) = make_self_signed(listen, names)?;
        write_private(&key_path, &pem::encode(&pem::Pem::new("PRIVATE KEY", key_der)))?;
        write_private(&certificate_path, &certificate_pem)?;
    }
    let certificate = read_certificates(&certificate_path)?.remove(0);
    let key = PrivateKeyDer::from_pem_file(&key_path).map_err(|e| format!("Could not read {}: {e}.", key_path.display()))?;
    Ok((certificate, key))
}

/// A new P-256 key and a self-signed certificate for these addresses and
/// names: the certificate as PEM, the key as PKCS#8 DER.
fn make_self_signed(listen: &[SocketAddr], names: &[String]) -> Result<(String, Vec<u8>), String> {
    let key = SigningKey::<P256>::generate().map_err(|e| format!("Could not make a TLS key: {e:?}."))?;
    let mut buffer = [0u8; PKCS8_MOST];
    let pkcs8 = key.to_pkcs8_der(&mut buffer).map_err(|e| format!("Could not write the TLS key: {e:?}."))?.to_vec();
    let public = key.private_key.public_key_uncompressed().to_vec();
    let signer = Signer { key, public };
    let mut subjects: Vec<String> = listen.iter().map(|a| a.ip().to_string()).collect();
    subjects.extend(names.iter().cloned());
    subjects.sort();
    subjects.dedup();
    let mut params = rcgen::CertificateParams::new(subjects).map_err(|e| format!("Could not describe the certificate: {e}."))?;
    params.distinguished_name.push(rcgen::DnType::CommonName, "wick-router");
    params.serial_number = Some(rcgen::SerialNumber::from_slice(&crate::secrets::random_bytes(SERIAL_BYTES)?));
    let certificate = params.self_signed(&signer).map_err(|e| format!("Could not sign the certificate: {e}."))?;
    Ok((certificate.pem(), pkcs8))
}

/// Room for a P-256 key in PKCS#8 DER (it takes about 140 bytes).
const PKCS8_MOST: usize = 256;

/// Random bytes in a certificate's serial number (RFC 5280: at most 20).
const SERIAL_BYTES: usize = 16;

/// The key that signs the self-signed certificate, as rcgen asks for it:
/// graviola signs (ECDSA P-256 with SHA-256), rcgen writes the
/// certificate around the signature.
struct Signer {
    key: SigningKey<P256>,
    /// The public key, uncompressed (X9.62).
    public: Vec<u8>,
}

impl rcgen::PublicKeyData for Signer {
    fn der_bytes(&self) -> &[u8] {
        &self.public
    }

    fn algorithm(&self) -> &'static rcgen::SignatureAlgorithm {
        &rcgen::PKCS_ECDSA_P256_SHA256
    }
}

/// The most an ECDSA P-256 signature takes in DER (72 bytes).
const SIGNATURE_MOST: usize = 128;

impl rcgen::SigningKey for Signer {
    fn sign(&self, message: &[u8]) -> Result<Vec<u8>, rcgen::Error> {
        let mut signature = [0u8; SIGNATURE_MOST];
        self.key.sign_asn1::<Sha256>(&[message], &mut signature).map(<[u8]>::to_vec).map_err(|_| rcgen::Error::RemoteKeyError)
    }
}

/// SHA-256 of a certificate, as `AB:CD:...` (what browsers show).
pub fn fingerprint(der: &[u8]) -> String {
    Sha256::hash(der).as_ref().iter().map(|b| format!("{b:02X}")).collect::<Vec<_>>().join(":")
}

/// Why graviola cannot run on this processor, if it cannot. It needs the
/// AES, carry-less multiply and SHA-2 instructions (arm64: most since
/// about 2016, not a Raspberry Pi 4; x86-64: most since about 2014); a
/// missing one would stop wickd at the first TLS connection, so it is
/// found at start.
#[cfg(target_arch = "aarch64")]
fn processor_problem() -> Option<String> {
    let have = [
        ("neon", std::arch::is_aarch64_feature_detected!("neon")),
        ("aes", std::arch::is_aarch64_feature_detected!("aes")),
        ("pmull", std::arch::is_aarch64_feature_detected!("pmull")),
        ("sha2", std::arch::is_aarch64_feature_detected!("sha2")),
    ];
    missing(&have)
}

#[cfg(target_arch = "x86_64")]
fn processor_problem() -> Option<String> {
    let have = [
        ("aes", std::arch::is_x86_feature_detected!("aes")),
        ("pclmulqdq", std::arch::is_x86_feature_detected!("pclmulqdq")),
        ("ssse3", std::arch::is_x86_feature_detected!("ssse3")),
        ("avx", std::arch::is_x86_feature_detected!("avx")),
        ("avx2", std::arch::is_x86_feature_detected!("avx2")),
        ("adx", std::arch::is_x86_feature_detected!("adx")),
        ("bmi2", std::arch::is_x86_feature_detected!("bmi2")),
    ];
    missing(&have)
}

#[cfg(not(any(target_arch = "aarch64", target_arch = "x86_64")))]
fn processor_problem() -> Option<String> {
    Some("its cryptography runs on arm64 and x86-64 processors only.".into())
}

#[cfg(any(target_arch = "aarch64", target_arch = "x86_64"))]
fn missing(have: &[(&str, bool)]) -> Option<String> {
    let missing: Vec<&str> = have.iter().filter(|(_, present)| !present).map(|(name, _)| *name).collect();
    (!missing.is_empty()).then(|| format!("this processor lacks the {} instructions its cryptography needs.", missing.join(", ")))
}

/// Where the owner's certificate and key are, when both are given.
pub fn given<'a>(certificate: &'a Option<PathBuf>, key: &'a Option<PathBuf>) -> Result<Option<(&'a Path, &'a Path)>, String> {
    match (certificate, key) {
        (Some(certificate), Some(key)) => Ok(Some((certificate.as_path(), key.as_path()))),
        (None, None) => Ok(None),
        _ => Err("wickd.json must give both tls_certificate and tls_key, or neither.".into()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn addresses(list: &[&str]) -> Vec<SocketAddr> {
        list.iter().filter_map(|a| a.parse().ok()).collect()
    }

    #[test]
    fn tls_is_on_by_default_whenever_wickd_listens_beyond_loopback() {
        assert!(!Tls::Auto.wanted(&addresses(&["127.0.0.1:8088", "[::1]:8088"])));
        assert!(Tls::Auto.wanted(&addresses(&["127.0.0.1:8088", "10.77.0.1:8088"])));
        assert!(Tls::On.wanted(&addresses(&["127.0.0.1:8088"])));
        assert!(!Tls::Off.wanted(&addresses(&["10.77.0.1:8088"])));
    }

    #[test]
    fn wickd_makes_its_certificate_once_and_keeps_its_key_owner_only() {
        use std::os::unix::fs::PermissionsExt;
        let state = std::env::temp_dir().join(format!("wickd-tls-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&state);
        let listen = addresses(&["10.77.0.1:8088"]);
        let first = served(&state, None, &listen, &["router.lan".into()]);
        let Ok(first) = first else { return };
        assert_eq!(first.fingerprint.len(), 32 * 3 - 1, "SHA-256, as AB:CD:...");
        let again = served(&state, None, &listen, &[]);
        assert_eq!(again.map(|s| s.fingerprint).ok(), Some(first.fingerprint.clone()), "the same certificate the second time");
        let mode = std::fs::metadata(state.join("tls/key.pem")).map(|m| m.permissions().mode() & 0o777).unwrap_or(0);
        assert_eq!(mode, 0o600);
        let pem = std::fs::read_to_string(state.join("tls/certificate.pem")).unwrap_or_default();
        assert!(pem.starts_with("-----BEGIN CERTIFICATE-----"));
        let _ = std::fs::remove_dir_all(&state);
    }

    #[test]
    fn a_certificate_without_its_key_is_refused() {
        let certificate = Some(PathBuf::from("/x.pem"));
        assert!(given(&certificate, &None).is_err());
        assert!(given(&None, &None).is_ok_and(|g| g.is_none()));
    }

    #[test]
    fn the_fingerprint_is_sha256_in_capital_hex_pairs() {
        // SHA-256 of nothing (FIPS 180-4 test value).
        assert!(fingerprint(b"").starts_with("E3:B0:C4:42:98:FC:1C:14"));
    }
}
