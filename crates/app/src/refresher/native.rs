//! The desktop's request to the router: HTTP/1.1, one connection each,
//! closed after the answer. Plain only to the machine's own loopback (a
//! router run here, `wickd --dev`); to any other address, TLS (rustls, its
//! cryptography graviola's, as wickd's own), and the certificate must be
//! the one pinned in the preferences (`router.fingerprint`, the SHA-256
//! wickd shows): a router's certificate is its own, signed by no authority,
//! so the pin is what says it is this router.

use std::io::{Read, Write};
use std::net::{TcpStream, ToSocketAddrs};
use std::sync::Arc;
use std::time::Duration;

use rustls::client::danger::{HandshakeSignatureValid, ServerCertVerified, ServerCertVerifier};
use rustls::crypto::{CryptoProvider, verify_tls12_signature, verify_tls13_signature};
use rustls::pki_types::{CertificateDer, ServerName, UnixTime};
use rustls::{ClientConfig, ClientConnection, DigitallySignedStruct, SignatureScheme, StreamOwned};

/// How long a connection, a read or a write may take.
const WAIT: Duration = Duration::from_secs(5);

/// The largest answer read (the live reading is a few kB).
const MOST_BYTES: u64 = 4 * 1024 * 1024;

/// Where a request goes, read from its URL.
#[derive(Debug, PartialEq)]
struct Address {
    tls: bool,
    host: String,
    port: u16,
    path: String,
}

/// One request: its status and its body as text.
pub fn request(method: &str, url: &str, pins: Option<&str>, body: Option<&str>) -> Result<(u16, String), String> {
    let address = read_url(url)?;
    let socket = (address.host.as_str(), address.port)
        .to_socket_addrs()
        .map_err(|e| format!("{url}: {e}"))?
        .next()
        .ok_or(format!("{url}: no address"))?;
    if !address.tls && !socket.ip().is_loopback() {
        return Err(format!("{url}: only this machine's own router is read without TLS; use https://"));
    }
    let stream = TcpStream::connect_timeout(&socket, WAIT).map_err(|e| format!("{url}: {e}"))?;
    stream.set_read_timeout(Some(WAIT)).map_err(|e| e.to_string())?;
    stream.set_write_timeout(Some(WAIT)).map_err(|e| e.to_string())?;
    let asked = asked(method, &address, body);
    let answer = match address.tls {
        false => exchange(stream, &asked)?,
        true => {
            let pins = pins.ok_or(format!("{url}: pin the router's certificate first (preferences, router, fingerprint)"))?;
            let connection = tls(&address.host, pins)?;
            exchange(StreamOwned::new(connection, stream), &asked)?
        }
    };
    read_answer(&answer)
}

/// The request as bytes.
fn asked(method: &str, address: &Address, body: Option<&str>) -> Vec<u8> {
    let body = body.unwrap_or_default();
    let typed = if body.is_empty() { String::new() } else { "content-type: application/json\r\n".to_string() };
    format!(
        "{method} {} HTTP/1.1\r\nhost: {}:{}\r\naccept: application/json\r\n{typed}content-length: {}\r\nconnection: close\r\n\r\n{body}",
        address.path,
        address.host,
        address.port,
        body.len()
    )
    .into_bytes()
}

/// Write the request, then read until the router closes.
fn exchange(mut stream: impl Read + Write, asked: &[u8]) -> Result<Vec<u8>, String> {
    stream.write_all(asked).map_err(|e| e.to_string())?;
    stream.flush().map_err(|e| e.to_string())?;
    let mut answer = Vec::new();
    match stream.take(MOST_BYTES).read_to_end(&mut answer) {
        Ok(_) => Ok(answer),
        // A TLS close without its alert still leaves a whole answer.
        Err(_) if !answer.is_empty() => Ok(answer),
        Err(e) => Err(e.to_string()),
    }
}

/// `http://host:port/path` read, the port defaulted by the scheme.
fn read_url(url: &str) -> Result<Address, String> {
    let (tls, rest) = match url.split_once("://") {
        Some(("http", rest)) => (false, rest),
        Some(("https", rest)) => (true, rest),
        _ => return Err(format!("{url}: starts with http:// or https://")),
    };
    let (authority, path) = rest.split_once('/').map_or((rest, "/".to_string()), |(authority, path)| (authority, format!("/{path}")));
    let (host, port) = match authority.rsplit_once(':') {
        Some((host, port)) => (host, port.parse::<u16>().map_err(|_| format!("{url}: the port is a number"))?),
        None => (authority, if tls { 443 } else { 80 }),
    };
    Ok(Address { tls, host: host.trim_matches(['[', ']']).to_string(), port, path })
}

/// The status and body of an HTTP/1.1 answer; a chunked body joined.
fn read_answer(answer: &[u8]) -> Result<(u16, String), String> {
    let text = String::from_utf8_lossy(answer);
    let (head, body) = text.split_once("\r\n\r\n").ok_or("the router's answer has no end to its head")?;
    let status = head.split_whitespace().nth(1).and_then(|code| code.parse::<u16>().ok()).ok_or("the router's answer has no status")?;
    let chunked = head
        .lines()
        .any(|line| line.to_ascii_lowercase().starts_with("transfer-encoding:") && line.to_ascii_lowercase().contains("chunked"));
    Ok((status, if chunked { unchunk(body) } else { body.to_string() }))
}

/// A chunked body's chunks, joined (RFC 9112 7.1).
fn unchunk(body: &str) -> String {
    let mut joined = String::new();
    let mut rest = body;
    while let Some((size, after)) = rest.split_once("\r\n") {
        let size = usize::from_str_radix(size.split(';').next().unwrap_or_default().trim(), 16).unwrap_or(0);
        if size == 0 || after.len() < size {
            break;
        }
        joined.push_str(&after[..size]);
        rest = after[size..].trim_start_matches("\r\n");
    }
    joined
}

/// A TLS client for `host` that takes only the pinned certificate.
fn tls(host: &str, pins: &str) -> Result<ClientConnection, String> {
    let provider = Arc::new(rustls_graviola::default_provider());
    let verifier = Arc::new(Pinned { fingerprint: normal(pins), provider: provider.clone() });
    let config = ClientConfig::builder_with_provider(provider)
        .with_safe_default_protocol_versions()
        .map_err(|e| e.to_string())?
        .dangerous()
        .with_custom_certificate_verifier(verifier)
        .with_no_client_auth();
    let name = ServerName::try_from(host.to_string()).map_err(|e| format!("{host}: {e}"))?;
    ClientConnection::new(Arc::new(config), name).map_err(|e| e.to_string())
}

/// A fingerprint as wickd writes it (`AB:CD:...`), in one spelling.
fn normal(fingerprint: &str) -> String {
    fingerprint.chars().filter(char::is_ascii_hexdigit).collect::<String>().to_ascii_uppercase()
}

/// Takes the one certificate whose SHA-256 is the pin; the handshake's
/// signatures are still checked, so only the key's holder answers.
#[derive(Debug)]
struct Pinned {
    fingerprint: String,
    provider: Arc<CryptoProvider>,
}

impl ServerCertVerifier for Pinned {
    fn verify_server_cert(
        &self,
        end: &CertificateDer<'_>,
        _: &[CertificateDer<'_>],
        _: &ServerName<'_>,
        _: &[u8],
        _: UnixTime,
    ) -> Result<ServerCertVerified, rustls::Error> {
        use graviola::hashing::{Hash, Sha256};
        let seen: String = Sha256::hash(end.as_ref()).as_ref().iter().map(|byte| format!("{byte:02X}")).collect();
        match seen == self.fingerprint {
            true => Ok(ServerCertVerified::assertion()),
            false => Err(rustls::Error::General(format!("the router's certificate is not the one pinned (it is {seen})"))),
        }
    }

    fn verify_tls12_signature(
        &self,
        message: &[u8],
        cert: &CertificateDer<'_>,
        signed: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, rustls::Error> {
        verify_tls12_signature(message, cert, signed, &self.provider.signature_verification_algorithms)
    }

    fn verify_tls13_signature(
        &self,
        message: &[u8],
        cert: &CertificateDer<'_>,
        signed: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, rustls::Error> {
        verify_tls13_signature(message, cert, signed, &self.provider.signature_verification_algorithms)
    }

    fn supported_verify_schemes(&self) -> Vec<SignatureScheme> {
        self.provider.signature_verification_algorithms.supported_schemes()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_url_gives_its_scheme_host_port_and_path() {
        let read = read_url("https://192.168.1.1:8443/api/live").unwrap();
        assert_eq!(read, Address { tls: true, host: "192.168.1.1".to_string(), port: 8443, path: "/api/live".to_string() });
        assert_eq!(read_url("http://localhost").unwrap().port, 80);
        assert!(read_url("ftp://x").is_err());
    }

    #[test]
    fn an_answer_gives_its_status_and_body_chunked_or_not() {
        assert_eq!(read_answer(b"HTTP/1.1 200 OK\r\ncontent-length: 2\r\n\r\n{}").unwrap(), (200, "{}".to_string()));
        let chunked = b"HTTP/1.1 403 Forbidden\r\ntransfer-encoding: chunked\r\n\r\n3\r\n{\"a\r\n4\r\n\":1}\r\n0\r\n\r\n";
        assert_eq!(read_answer(chunked).unwrap(), (403, "{\"a\":1}".to_string()));
        assert_eq!(normal("ab:cd:01"), "ABCD01");
    }

    #[test]
    fn no_plain_request_leaves_the_machine() {
        let refused = request("GET", "http://192.0.2.1:8088/api/live", None, None).unwrap_err();
        assert!(refused.contains("use https://"), "{refused}");
    }
}
