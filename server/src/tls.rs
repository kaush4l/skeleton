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
//! - **A clock that is wrong.** A board with no battery clock starts at 1970
//!   until it learns the time. A certificate made then would be valid from
//!   1970, and one made with a clock that is far ahead would not be valid
//!   yet when the clock is right. So a certificate never starts before
//!   [`BUILD_DATE`] (the day this wickd was built: the clock cannot be
//!   earlier than that), and the one on disk is made again, with a new
//!   fingerprint, when it has expired, when it starts before [`BUILD_DATE`]
//!   (made on a wrong clock), or when it starts more than a day after a
//!   clock that is sane (at or after [`BUILD_DATE`]). A clock that is not
//!   sane never makes the certificate flap: it is judged as [`BUILD_DATE`].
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

use rustls::pki_types::pem::PemObject;
use rustls::pki_types::{CertificateDer, PrivateKeyDer};
use serde::Deserialize;
use wick_router::files::{read_own, write_private};

// The cryptography under rustls, chosen per processor (server/Cargo.toml):
// graviola where it has code (arm64, x86-64), RustCrypto's pure Rust
// elsewhere (the MIPS routers). Each gives the same four things: the
// rustls provider, a P-256 key that signs, SHA-256, and whether this
// processor can run it. rustls, and so TLS itself, is the same on both.
#[cfg(any(target_arch = "x86_64", target_arch = "aarch64"))]
#[path = "tls/graviola.rs"]
mod crypto;
#[cfg(not(any(target_arch = "x86_64", target_arch = "aarch64")))]
#[path = "tls/rustcrypto.rs"]
mod crypto;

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
    if let Some(problem) = crypto::processor_problem() {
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
    let provider = Arc::new(crypto::provider());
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
    let stale = match read_own(&certificate_path, LONGEST_PEM) {
        Ok(Some(text)) if key_path.exists() => pem::parse(text).is_ok_and(|p| needs_new(p.contents(), today())),
        _ => true,
    };
    if stale {
        let (certificate_pem, key_der) = make_self_signed(listen, names, valid_from(today()))?;
        write_private(&key_path, &pem::encode(&pem::Pem::new("PRIVATE KEY", key_der)))?;
        write_private(&certificate_path, &certificate_pem)?;
    }
    let certificate = read_certificates(&certificate_path)?.remove(0);
    let key = PrivateKeyDer::from_pem_file(&key_path).map_err(|e| format!("Could not read {}: {e}.", key_path.display()))?;
    Ok((certificate, key))
}

/// A new P-256 key and a self-signed certificate for these addresses and
/// names: the certificate as PEM, the key as PKCS#8 DER.
fn make_self_signed(listen: &[SocketAddr], names: &[String], from: Date) -> Result<(String, Vec<u8>), String> {
    let key = crypto::KeyPair::generate()?;
    let pkcs8 = key.pkcs8.clone();
    let public = key.public.clone();
    let signer = Signer { key, public };
    let mut subjects: Vec<String> = listen.iter().map(|a| a.ip().to_string()).collect();
    subjects.extend(names.iter().cloned());
    subjects.sort();
    subjects.dedup();
    let mut params = rcgen::CertificateParams::new(subjects).map_err(|e| format!("Could not describe the certificate: {e}."))?;
    params.distinguished_name.push(rcgen::DnType::CommonName, "wick-router");
    params.serial_number = Some(rcgen::SerialNumber::from_slice(&crate::secrets::random_bytes(SERIAL_BYTES)?));
    // A bounded life and the uses of a web server only (black-box BB-12):
    // not a CA, so a copied key cannot sign other certificates; the page
    // can say when to make a new one.
    let (year, month, day) = from;
    params.not_before = rcgen::date_time_ymd(year, month, day);
    params.not_after = rcgen::date_time_ymd(year.saturating_add(CERTIFICATE_YEARS), month, day.min(28));
    params.is_ca = rcgen::IsCa::ExplicitNoCa;
    params.key_usages = vec![rcgen::KeyUsagePurpose::DigitalSignature];
    params.extended_key_usages = vec![rcgen::ExtendedKeyUsagePurpose::ServerAuth];
    let certificate = params.self_signed(&signer).map_err(|e| format!("Could not sign the certificate: {e}."))?;
    Ok((certificate.pem(), pkcs8))
}

/// How many years a certificate wickd makes is valid, from the day it is
/// made.
const CERTIFICATE_YEARS: i32 = 10;

/// A calendar day: year, month, day.
type Date = (i32, u8, u8);

/// The day this wickd was built, as a floor for the clock: a board with no
/// battery clock starts at 1970, and a certificate must not start then.
/// Move it forward with each release (`docs/release-signing.md` names it in
/// the release steps); a test fails when it is later than today.
const BUILD_DATE: Date = (2026, 12, 5);

/// The first day a certificate made today is valid: today, but never before
/// [`BUILD_DATE`].
fn valid_from(today: Date) -> Date {
    today.max(BUILD_DATE)
}

/// Days since 1970-01-01 of a calendar day (proleptic Gregorian).
fn day_number((year, month, day): Date) -> i64 {
    let y = i64::from(year) - i64::from(month <= 2);
    let era = y.div_euclid(400);
    let year_of_era = y - era * 400;
    let m = i64::from(month);
    let day_of_year = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + i64::from(day) - 1;
    era * 146_097 + year_of_era * 365 + year_of_era / 4 - year_of_era / 100 + day_of_year - 719_468
}

/// Must the certificate on disk be made again? Yes when it has expired, when
/// it starts before [`BUILD_DATE`], or when the clock is sane and the
/// certificate starts more than a day ahead of it. A certificate whose dates
/// cannot be read is left alone: wickd only replaces on evidence.
fn needs_new(der: &[u8], today: Date) -> bool {
    let Some((from, until)) = validity(der) else { return false };
    let now = valid_from(today);
    let clock_is_sane = today >= BUILD_DATE;
    until < now || from < BUILD_DATE || (clock_is_sane && day_number(from) > day_number(today) + 1)
}

/// The first and last day of a certificate's validity, read from its DER:
/// Certificate, TBSCertificate, then (optional version), serial, signature
/// algorithm and issuer are skipped, and the Validity is two times.
fn validity(der: &[u8]) -> Option<(Date, Date)> {
    // One DER element: its tag, its content, and what follows it.
    fn element(bytes: &[u8]) -> Option<(u8, &[u8], &[u8])> {
        let (&tag, rest) = bytes.split_first()?;
        let (&first, rest) = rest.split_first()?;
        let (length, rest) = if first < 0x80 {
            (usize::from(first), rest)
        } else {
            let count = usize::from(first & 0x7f);
            if count == 0 || count > 3 || rest.len() < count {
                return None;
            }
            (rest[..count].iter().fold(0usize, |n, b| n << 8 | usize::from(*b)), &rest[count..])
        };
        (rest.len() >= length).then(|| (tag, &rest[..length], &rest[length..]))
    }
    // YYMMDDhhmmssZ (UTCTime, 0x17; 00-49 is 20xx, 50-99 is 19xx) or
    // YYYYMMDDhhmmssZ (GeneralizedTime, 0x18).
    fn date(tag: u8, text: &[u8]) -> Option<Date> {
        let digits = |from: usize, to: usize| std::str::from_utf8(text.get(from..to)?).ok()?.parse::<u32>().ok();
        let (year, rest) = match (tag, text.len()) {
            (0x17, 13) => (digits(0, 2)?, 2),
            (0x18, 15) => (digits(0, 4)?, 4),
            _ => return None,
        };
        let year =
            if tag == 0x17 { i32::try_from(if year < 50 { 2000 + year } else { 1900 + year }).ok()? } else { i32::try_from(year).ok()? };
        Some((year, u8::try_from(digits(rest, rest + 2)?).ok()?, u8::try_from(digits(rest + 2, rest + 4)?).ok()?))
    }
    let (_, certificate, _) = element(der)?;
    let (_, tbs, _) = element(certificate)?;
    let (tag, _, after) = element(tbs)?;
    let rest = if tag == 0xA0 { element(after)?.2 } else { after }; // past the version, then the serial
    let (_, _, rest) = element(rest)?; // the signature algorithm
    let (_, _, rest) = element(rest)?; // the issuer
    let (_, validity, _) = element(rest)?;
    let (first_tag, first, rest) = element(validity)?;
    let (last_tag, last, _) = element(rest)?;
    Some((date(first_tag, first)?, date(last_tag, last)?))
}

/// Today's date (UTC) as year, month and day, from the journal's clock
/// arithmetic (`2026-12-01T…`).
fn today() -> Date {
    let stamp = wick_router::journal::utc_timestamp(std::time::SystemTime::now());
    let part = |from: usize, to: usize| stamp.get(from..to);
    match (part(0, 4).and_then(|p| p.parse().ok()), part(5, 7).and_then(|p| p.parse().ok()), part(8, 10).and_then(|p| p.parse().ok())) {
        (Some(year), Some(month), Some(day)) => (year, month, day),
        _ => (1970, 1, 1),
    }
}

/// Random bytes in a certificate's serial number (RFC 5280: at most 20).
const SERIAL_BYTES: usize = 16;

/// The key that signs the self-signed certificate, as rcgen asks for it:
/// graviola signs (ECDSA P-256 with SHA-256), rcgen writes the
/// certificate around the signature.
struct Signer {
    key: crypto::KeyPair,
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

impl rcgen::SigningKey for Signer {
    fn sign(&self, message: &[u8]) -> Result<Vec<u8>, rcgen::Error> {
        self.key.sign(message).map_err(|_| rcgen::Error::RemoteKeyError)
    }
}

/// SHA-256 of a certificate, as `AB:CD:...` (what browsers show).
pub fn fingerprint(der: &[u8]) -> String {
    crypto::sha256(der).iter().map(|b| format!("{b:02X}")).collect::<Vec<_>>().join(":")
}

/// Where the owner's certificate and key are, when both are given.
pub fn given<'a>(certificate: &'a Option<PathBuf>, key: &'a Option<PathBuf>) -> Result<Option<(&'a Path, &'a Path)>, String> {
    match (certificate, key) {
        (Some(certificate), Some(key)) => Ok(Some((certificate.as_path(), key.as_path()))),
        (None, None) => Ok(None),
        _ => Err("wickd.json must give both tls_certificate and tls_key, or neither.".into()),
    }
}

// ------------------------------------------------ the state view (ST-5)

/// The certificate and key wickd made, in the state folder. The key is
/// never shown.
pub static TLS_FILES: wick_core::state::Table = wick_core::state::Table {
    id: "tls",
    plain: "The certificate and its key",
    expert: "tls/certificate.pem and tls/key.pem (self-signed, P-256)",
    row: "one file: the certificate anyone may compare, or the key that is never shown",
    columns: &[
        wick_core::state::Column { key: "file", plain: "File", expert: "path", shown: wick_core::state::Shown::Open },
        wick_core::state::Column { key: "bytes", plain: "Size", expert: "bytes", shown: wick_core::state::Shown::Open },
        wick_core::state::Column { key: "contents", plain: "Contents", expert: "PEM", shown: wick_core::state::Shown::Secret },
    ],
    held: wick_core::state::Held::Disk,
    cap: wick_core::state::Cap::Constant("one certificate and one key", 2),
    steps: &[
        wick_core::state::Touch { at: wick_core::state::At::Start, writes: true, function: "own_certificate" },
        wick_core::state::Touch { at: wick_core::state::At::Start, writes: false, function: "served" },
    ],
    source: file!(),
};

/// The certificate and key as a table: which are there and their sizes,
/// never what they hold; at most `rows` rows copied out (0 for the list).
pub fn state(state_folder: Option<&Path>, rows: usize) -> (wick_core::state::Counted, Vec<wick_core::state::Row>) {
    let folder = state_folder.map(|s| s.join("tls"));
    let found: Vec<(PathBuf, u64)> = ["certificate.pem", "key.pem"]
        .iter()
        .filter_map(|name| folder.as_ref().map(|f| f.join(name)))
        .filter_map(|path| std::fs::metadata(&path).ok().map(|m| (path, m.len())))
        .collect();
    let bytes = found.iter().map(|(_, size)| usize::try_from(*size).unwrap_or(usize::MAX)).sum();
    let counted = wick_core::state::Counted::new(&TLS_FILES, found.len(), bytes);
    let row = |(path, size): (PathBuf, u64)| {
        wick_core::state::Row::new().cell("file", path.display().to_string()).cell("bytes", size.to_string())
    };
    (counted, found.into_iter().take(rows).map(row).collect())
}

#[cfg(test)]
// A failed unwrap in a test is the test failing, which is the point.
#[allow(clippy::unwrap_used)]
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

    /// Black-box BB-12: the certificate wickd made was valid from 1975 to
    /// 4096, with no basic constraints and no key-usage limits.
    #[test]
    fn the_certificate_wickd_makes_lives_ten_years_and_serves_web_pages_only() {
        let Ok((pem_text, _)) = make_self_signed(&addresses(&["10.77.0.1:8088"]), &[], valid_from(today())) else { return };
        let der = pem::parse(pem_text).map(|p| p.into_contents()).unwrap_or_default();
        let has = |needle: &[u8]| der.windows(needle.len()).any(|w| w == needle);
        let (year, month, day) = valid_from(today());
        let start = format!("{:02}{month:02}{day:02}000000Z", year % 100);
        let end = format!("{:02}{month:02}{:02}000000Z", (year + CERTIFICATE_YEARS) % 100, day.min(28));
        assert!(has(start.as_bytes()) && has(end.as_bytes()), "valid from today for ten years");
        assert!(!has(b"750101000000Z") && !has(b"40960101000000Z"), "not 1975 to 4096");
        assert!(has(&[0x06, 0x03, 0x55, 0x1D, 0x13]), "basicConstraints (2.5.29.19)");
        assert!(has(&[0x06, 0x03, 0x55, 0x1D, 0x0F]), "keyUsage (2.5.29.15)");
        assert!(has(&[0x06, 0x08, 0x2B, 0x06, 0x01, 0x05, 0x05, 0x07, 0x03, 0x01]), "extendedKeyUsage serverAuth (1.3.6.1.5.5.7.3.1)");
    }

    fn made_from(from: Date) -> Vec<u8> {
        let (pem_text, _) = make_self_signed(&addresses(&["10.77.0.1:8088"]), &[], from).unwrap();
        pem::parse(pem_text).map(|p| p.into_contents()).unwrap()
    }

    #[test]
    fn the_build_date_is_a_real_day_and_not_in_the_future() {
        let (year, month, day) = BUILD_DATE;
        assert!((1..=12).contains(&month) && (1..=31).contains(&day) && year >= 2026);
        assert!(today() >= BUILD_DATE, "BUILD_DATE was moved past today");
    }

    #[test]
    fn day_numbers_count_days_from_1970() {
        assert_eq!(day_number((1970, 1, 1)), 0);
        assert_eq!(day_number((1970, 3, 1)), 59);
        assert_eq!(day_number((2000, 3, 1)) - day_number((2000, 2, 28)), 2, "2000 was a leap year");
        assert_eq!(day_number((2026, 12, 5)), 20_792);
    }

    #[test]
    fn a_certificate_made_on_a_1970_clock_starts_at_the_build_date() {
        assert_eq!(valid_from((1970, 1, 1)), BUILD_DATE);
        assert_eq!(valid_from((2040, 6, 7)), (2040, 6, 7));
        let der = made_from(valid_from((1970, 1, 1)));
        let (from, until) = validity(&der).unwrap();
        assert_eq!(from, BUILD_DATE);
        assert_eq!(until, (BUILD_DATE.0 + CERTIFICATE_YEARS, BUILD_DATE.1, BUILD_DATE.2.min(28)));
    }

    #[test]
    fn validity_is_read_from_the_certificate_in_both_time_encodings() {
        assert_eq!(validity(&made_from((2026, 12, 5))).map(|v| v.0), Some((2026, 12, 5)));
        // Years from 2050 are written as GeneralizedTime (four-digit year).
        assert_eq!(validity(&made_from((2045, 1, 2))), Some(((2045, 1, 2), (2055, 1, 2))));
        assert_eq!(validity(b"not a certificate"), None);
        assert_eq!(validity(&[]), None);
    }

    #[test]
    fn a_certificate_from_the_1970_clock_is_made_again_and_a_good_one_is_kept() {
        let sane = (2027, 3, 4);
        assert!(needs_new(&made_from((1970, 1, 1)), sane), "made on the 1970 clock");
        assert!(needs_new(&made_from((1970, 1, 1)), (1970, 1, 2)), "even while the clock is still 1970");
        assert!(!needs_new(&made_from(BUILD_DATE), sane));
        assert!(!needs_new(&made_from(BUILD_DATE), (1970, 1, 1)), "a wrong clock does not make it flap");
    }

    #[test]
    fn a_certificate_that_expired_or_starts_far_ahead_of_a_sane_clock_is_made_again() {
        let der = made_from((2027, 1, 1));
        assert!(!needs_new(&der, (2027, 1, 1)));
        assert!(!needs_new(&der, (2036, 12, 31)), "still valid");
        assert!(needs_new(&der, (2037, 1, 2)), "ten years later it has expired");
        let ahead = made_from((2030, 1, 1));
        assert!(needs_new(&ahead, (2027, 1, 1)), "made on a clock that ran ahead");
        let tomorrow = made_from((2027, 1, 2));
        assert!(!needs_new(&tomorrow, (2027, 1, 1)), "a day of slack for time zones and drift");
        assert!(needs_new(&made_from((2027, 1, 3)), (2027, 1, 1)));
    }

    #[test]
    fn a_stale_certificate_on_disk_is_replaced_at_start_and_a_good_one_is_kept() {
        let folder = std::env::temp_dir().join(format!("wickd-tls-stale-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        let listen = addresses(&["10.77.0.1:8088"]);
        let Ok((old_pem, old_key)) = make_self_signed(&listen, &[], (1970, 1, 1)) else { return };
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::write(folder.join("certificate.pem"), &old_pem).unwrap();
        write_private(&folder.join("key.pem"), &pem::encode(&pem::Pem::new("PRIVATE KEY", old_key))).unwrap();
        let (first, _) = own_certificate(&folder, &listen, &[]).unwrap();
        assert_ne!(pem::encode(&pem::Pem::new("CERTIFICATE", first.as_ref().to_vec())), old_pem.replace("\r\n", "\n"), "replaced");
        let (from, _) = validity(first.as_ref()).unwrap();
        assert!(from >= BUILD_DATE);
        let (second, _) = own_certificate(&folder, &listen, &[]).unwrap();
        assert_eq!(first.as_ref(), second.as_ref(), "the good one is kept");
        let _ = std::fs::remove_dir_all(&folder);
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
