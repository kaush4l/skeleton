//! Release signatures: is this file really from the owner, and is it newer?
//!
//! In plain words: wick never installs a program it cannot check. A release
//! (a package or a tarball another script made; here it is only bytes) comes
//! with a small signature file made by the owner's private key, which never
//! leaves the owner. wickd carries the matching public key and refuses the
//! release unless every check below passes, in this order:
//!
//! 1. the signature file is there, whole, and says it is for this scheme;
//! 2. it names the key wickd trusts (the **key id**), not another key;
//! 3. the file's signature is good, so the file is the one that was signed
//!    (a file cut short or changed by one byte fails here);
//! 4. the signed note ("trusted comment") is good, so its version and target
//!    are the owner's words, not an attacker's;
//! 5. the note is for this board (when the caller says which target);
//! 6. the version is not older than the one installed, unless the owner said
//!    so out loud (the anti-rollback check: an old release was signed too,
//!    and replaying it would bring back a bug that was fixed);
//! 7. the version is not below [`MIN_VERSION`], the floor, which nothing
//!    overrides (not even `--allow-older`): a release the owner has
//!    withdrawn stays withdrawn.
//!
//! The file is opened **once**, without following a symlink, and must be a
//! regular file (a FIFO or a device is refused, never waited on). The bytes
//! that were checked are the bytes of that one open file, and the answer
//! carries their BLAKE2b-512 digest ([`Verified::digest`]): the installer
//! installs the file whose digest matches, so a swap between the check and
//! the install (a TOCTOU, time-of-check to time-of-use gap) is caught.
//!
//! Nothing is installed here: this module only says yes (with what it
//! verified) or no (with a sentence). The package installer calls
//! [`verify_file`] first and installs only on `Ok` (docs/release-signing.md,
//! "Where the installer calls it").
//!
//! Format: minisign's (<https://jedisct1.github.io/minisign/>), so the owner
//! signs with the ordinary `minisign` program and nobody trusts a format of
//! ours. Ed25519 (RFC 8032) over the BLAKE2b-512 hash of the file (minisign's
//! "ED" scheme, its default), then a second signature over the first and a
//! note, so the note cannot be swapped. Signature file, four lines:
//!
//! ```text
//! untrusted comment: <anything; never read>
//! <base64 of: "ED", key id (8 bytes), signature (64 bytes)>
//! trusted comment: wick-release version=0.2.0 target=mipsel-unknown-linux-musl
//! <base64 of: signature (64 bytes) over the first signature and the note>
//! ```
//!
//! Public key file, two lines: a comment, then base64 of `"Ed"`, key id
//! (8 bytes), public key (32 bytes). The old "Ed" file scheme (no hashing)
//! is refused: one scheme, so one path to check.
//!
//! Expert terms: Ed25519 is verified with `verify_strict` (it refuses the
//! small-order points and non-canonical encodings that plain verification
//! accepts), by `ed25519-dalek`, the dalek project's audited pure-Rust
//! crate, the same project as the WireGuard key code (A27); no C, so it
//! builds for MIPS. BLAKE2b is the `blake2` crate the server already has.
//!
//! What this file does on the machine: [`verify_file`] and [`read_key_file`]
//! read the files they are given and nothing else; nothing is written.

use std::fmt;
use std::fs::File;
use std::io::{Read, Seek};
use std::os::unix::fs::{MetadataExt, OpenOptionsExt};
use std::path::Path;

use blake2::{Blake2b512, Digest};
use ed25519_dalek::{Signature, VerifyingKey};

/// The note's first word, so a minisign signature of something else is not
/// taken for a release signature.
pub const NOTE_TAG: &str = "wick-release";

/// The most bytes of a release this checks (the board binary's budget is
/// 12 MB, `scripts/check.sh`; a bundle with add-ons is larger, a runaway is
/// not).
pub const MOST_RELEASE_BYTES: u64 = 256 * 1024 * 1024;

/// The oldest release wickd will ever install, whatever `--allow-older` says
/// (the floor). The owner raises it, in the same change that ships a fix for
/// something dangerous, so the releases before the fix can never be put back.
/// Releases are compared as numbers, like the installed version.
pub const MIN_VERSION: &str = "0.1.0";

/// The most keys a key file may list (the current one, the next one while a
/// rotation is under way, and a little room).
pub const MOST_KEYS: usize = 4;

/// A signature file is four short lines; anything larger is not one.
const MOST_SIGNATURE_BYTES: usize = 2048;

/// Where an owner puts the public key when it is not built in: root's, and
/// no one else may write it ([`read_key_file`] checks).
pub const KEY_FILE: &str = "/etc/wick/release.pub";

const FILE_ALGORITHM: &[u8; 2] = b"ED";
const KEY_ALGORITHM: &[u8; 2] = b"Ed";
const NOTE_PREFIX: &str = "trusted comment: ";

/// Why a release was refused. `Display` is the sentence for the owner.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Refusal {
    /// There is no signature, or no key to check it against.
    Unsigned(String),
    /// The signature file or key file is not in the format.
    Malformed(String),
    /// The signature names a key that is not among the trusted ones.
    WrongKey { signed_with: String, trusted: String },
    /// The file's signature does not match the bytes: changed or cut short.
    BadFile,
    /// The signed note's own signature does not match.
    BadNote,
    /// The note is signed but is not a release note, or lacks a word.
    BadNoteWords(String),
    /// The note's target is not this board's.
    WrongTarget { release: String, board: String },
    /// The release is older than what is installed.
    Older { release: String, installed: String },
    /// The release is below the floor, [`MIN_VERSION`]; nothing allows it.
    BelowFloor { release: String, floor: String },
    /// The file could not be read, or is too large.
    Unreadable(String),
}

impl fmt::Display for Refusal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Refusal::Unsigned(why) => write!(f, "Refused: not signed. {why}"),
            Refusal::Malformed(why) => write!(f, "Refused: the signature or key is not in minisign's format. {why}"),
            Refusal::WrongKey { signed_with, trusted } => {
                write!(f, "Refused: signed with key {signed_with}, but this wickd trusts only {trusted}.")
            }
            Refusal::BadFile => f.write_str(
                "Refused: the signature does not match the file. The file was changed or cut short after it was signed, or it is not the file this signature is for.",
            ),
            Refusal::BadNote => f.write_str("Refused: the signed note (version and target) does not match its signature; the signature file was edited."),
            Refusal::BadNoteWords(why) => write!(f, "Refused: the signed note is not a wick release note. {why}"),
            Refusal::WrongTarget { release, board } => write!(f, "Refused: this release is for {release}, and this board is {board}."),
            Refusal::Older { release, installed } => write!(
                f,
                "Refused: version {release} is older than the installed {installed}. An old release is signed too, so installing it would bring back what was fixed. If you really mean it, say so with --allow-older."
            ),
            Refusal::BelowFloor { release, floor } => write!(
                f,
                "Refused: version {release} is below {floor}, the oldest release this wickd will install. --allow-older does not lift this floor."
            ),
            Refusal::Unreadable(why) => write!(f, "Refused: {why}"),
        }
    }
}

/// The key a release must be signed with: minisign's key id and the
/// Ed25519 public key.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PublicKey {
    id: [u8; 8],
    key: VerifyingKey,
}

impl PublicKey {
    /// Read a key from the text of minisign's public key file (comment line,
    /// then the key line) or from the key line alone, as pinned in the
    /// program.
    pub fn parse(text: &str) -> Result<PublicKey, Refusal> {
        let line = text.lines().map(str::trim).rfind(|l| !l.is_empty() && !l.starts_with("untrusted comment:")).unwrap_or("");
        if line.is_empty() {
            return Err(Refusal::Unsigned("There is no public key to check against.".into()));
        }
        PublicKey::parse_line(line)
    }

    /// Read every key in a key file: one key line each (comment lines and
    /// blank lines are skipped), at most [`MOST_KEYS`], no id twice. More
    /// than one is for a rotation: the file lists the old and the new key
    /// until every router has the release signed by the new one; removing a
    /// line revokes that key (docs/release-signing.md, "Rotation and
    /// revocation").
    pub fn parse_all(text: &str) -> Result<Vec<PublicKey>, Refusal> {
        let lines: Vec<&str> = text.lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with("untrusted comment:")).collect();
        if lines.is_empty() {
            return Err(Refusal::Unsigned("There is no public key to check against.".into()));
        }
        if lines.len() > MOST_KEYS {
            return Err(Refusal::Malformed(format!("A key file lists at most {MOST_KEYS} keys; this lists {}.", lines.len())));
        }
        let keys = lines.into_iter().map(PublicKey::parse_line).collect::<Result<Vec<_>, _>>()?;
        if keys.iter().enumerate().any(|(i, k)| keys[..i].iter().any(|earlier| earlier.id == k.id)) {
            return Err(Refusal::Malformed("Two keys in the file have the same key id.".into()));
        }
        Ok(keys)
    }

    fn parse_line(line: &str) -> Result<PublicKey, Refusal> {
        let bytes = decode_base64(line).ok_or_else(|| Refusal::Malformed("The key line is not base64.".into()))?;
        if bytes.len() != 42 {
            return Err(Refusal::Malformed(format!("A public key is 42 bytes; this one is {}.", bytes.len())));
        }
        if bytes[..2] != *KEY_ALGORITHM {
            return Err(Refusal::Malformed("A public key starts with the two letters Ed.".into()));
        }
        let id: [u8; 8] = bytes[2..10].try_into().map_err(|_| Refusal::Malformed("The key id is not 8 bytes.".into()))?;
        let raw: [u8; 32] = bytes[10..].try_into().map_err(|_| Refusal::Malformed("The key is not 32 bytes.".into()))?;
        let key = VerifyingKey::from_bytes(&raw).map_err(|_| Refusal::Malformed("The key is not a point on the curve.".into()))?;
        Ok(PublicKey { id, key })
    }

    /// The key id as minisign prints it (16 capital hex digits).
    pub fn id_text(&self) -> String {
        id_text(&self.id)
    }
}

/// minisign prints the id's bytes last first.
fn id_text(id: &[u8; 8]) -> String {
    id.iter().rev().map(|b| format!("{b:02X}")).collect()
}

/// What the caller knows about the board and what is installed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Expect<'a> {
    /// The installed version, `major.minor.patch`.
    pub installed: &'a str,
    /// The owner said an older release is fine (`--allow-older`).
    pub allow_older: bool,
    /// The board's target triple, when the caller knows it; the note's must
    /// be the same.
    pub target: Option<&'a str>,
}

/// What was verified. Only ever made by a verification that passed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Verified {
    pub version: String,
    pub target: String,
    pub key_id: String,
    pub bytes: u64,
    /// BLAKE2b-512 of the bytes that were checked. The installer installs
    /// only a file with this same digest ([`digest_of`]).
    pub digest: [u8; 64],
    /// The release is older than installed and was allowed.
    pub older_allowed: bool,
}

impl Verified {
    /// The digest as lowercase hex, to print and to compare.
    pub fn digest_text(&self) -> String {
        self.digest.iter().map(|b| format!("{b:02x}")).collect()
    }
}

impl fmt::Display for Verified {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "Verified: signed with key {}, version {}, target {}, {} bytes, blake2b-512 {}.",
            self.key_id,
            self.version,
            self.target,
            self.bytes,
            self.digest_text()
        )?;
        if self.older_allowed {
            f.write_str(" Older than installed: allowed because you said --allow-older.")?;
        }
        Ok(())
    }
}

/// The parsed signature file, before any check.
struct Parsed {
    key_id: [u8; 8],
    file_signature: [u8; 64],
    note: String,
    note_signature: [u8; 64],
}

fn parse_signature(text: &str) -> Result<Parsed, Refusal> {
    if text.trim().is_empty() {
        return Err(Refusal::Unsigned("The signature file is empty.".into()));
    }
    if text.len() > MOST_SIGNATURE_BYTES {
        return Err(Refusal::Malformed("A signature file is four short lines; this one is far larger.".into()));
    }
    let lines: Vec<&str> = text.lines().map(|l| l.trim_end_matches('\r')).collect();
    let [comment, signature, note, note_signature] = lines.as_slice() else {
        return Err(Refusal::Malformed(format!("It has four lines; this has {} (cut short, or not a signature).", lines.len())));
    };
    if !comment.starts_with("untrusted comment:") {
        return Err(Refusal::Malformed("The first line should start with \"untrusted comment:\".".into()));
    }
    let note = note
        .strip_prefix(NOTE_PREFIX)
        .ok_or_else(|| Refusal::Malformed("The third line should start with \"trusted comment: \".".into()))?;
    let bytes = decode_base64(signature).ok_or_else(|| Refusal::Malformed("The second line is not base64.".into()))?;
    if bytes.len() != 74 {
        return Err(Refusal::Malformed(format!("The signature line is 74 bytes; this one is {}.", bytes.len())));
    }
    if bytes[..2] == *KEY_ALGORITHM {
        return Err(Refusal::Malformed(
            "This is minisign's old unhashed scheme (Ed); sign with the default (ED), as minisign -S does.".into(),
        ));
    }
    if bytes[..2] != *FILE_ALGORITHM {
        return Err(Refusal::Malformed("The signature does not start with the two letters ED.".into()));
    }
    let note_signature = decode_base64(note_signature).ok_or_else(|| Refusal::Malformed("The fourth line is not base64.".into()))?;
    Ok(Parsed {
        key_id: bytes[2..10].try_into().map_err(|_| Refusal::Malformed("The key id is not 8 bytes.".into()))?,
        file_signature: bytes[10..].try_into().map_err(|_| Refusal::Malformed("The signature is not 64 bytes.".into()))?,
        note: note.to_string(),
        note_signature: note_signature
            .as_slice()
            .try_into()
            .map_err(|_| Refusal::Malformed("The note's signature is not 64 bytes.".into()))?,
    })
}

/// BLAKE2b-512 of everything `file` yields, and how many bytes that was.
/// The installer calls this on the file it is about to install and compares
/// it with [`Verified::digest`].
pub fn digest_of(file: &mut dyn Read) -> Result<([u8; 64], u64), Refusal> {
    let mut hash = Blake2b512::new();
    let mut buffer = [0u8; 16 * 1024];
    let mut total = 0u64;
    loop {
        let n = file.read(&mut buffer).map_err(|e| Refusal::Unreadable(format!("Could not read the file: {e}.")))?;
        if n == 0 {
            break;
        }
        total += n as u64;
        if total > MOST_RELEASE_BYTES {
            return Err(Refusal::Unreadable(format!("The file is larger than the {MOST_RELEASE_BYTES} bytes a release may have.")));
        }
        hash.update(&buffer[..n]);
    }
    Ok((hash.finalize().into(), total))
}

/// The note's `name=value` words after the tag.
fn note_word<'a>(words: &[&'a str], name: &str) -> Option<&'a str> {
    words.iter().find_map(|w| w.strip_prefix(name).and_then(|rest| rest.strip_prefix('=')))
}

/// `major.minor.patch`, three whole numbers, nothing else.
pub fn parse_version(text: &str) -> Option<(u32, u32, u32)> {
    let mut parts = text.split('.');
    let mut next = || {
        let part = parts.next()?;
        (!part.is_empty() && part.len() <= 9 && part.bytes().all(|b| b.is_ascii_digit())).then(|| part.parse::<u32>().ok()).flatten()
    };
    let version = (next()?, next()?, next()?);
    parts.next().is_none().then_some(version)
}

/// Check `file` against its signature file's text and the trusted `key`.
/// `Ok` only when every check in the module's list passed.
pub fn verify(file: &mut dyn Read, signature_text: &str, keys: &[PublicKey], expect: &Expect) -> Result<Verified, Refusal> {
    let parsed = parse_signature(signature_text)?;
    let Some(key) = keys.iter().find(|k| k.id == parsed.key_id) else {
        let trusted: Vec<String> = keys.iter().map(PublicKey::id_text).collect();
        let trusted = if trusted.is_empty() { "no key".to_string() } else { format!("key {}", trusted.join(" or ")) };
        return Err(Refusal::WrongKey { signed_with: id_text(&parsed.key_id), trusted });
    };
    let (digest, bytes) = digest_of(file)?;
    key.key.verify_strict(&digest, &Signature::from_bytes(&parsed.file_signature)).map_err(|_| Refusal::BadFile)?;
    let mut signed_note = parsed.file_signature.to_vec();
    signed_note.extend_from_slice(parsed.note.as_bytes());
    key.key.verify_strict(&signed_note, &Signature::from_bytes(&parsed.note_signature)).map_err(|_| Refusal::BadNote)?;
    // From here the note is the owner's own words.
    let words: Vec<&str> = parsed.note.split(' ').collect();
    if words.first() != Some(&NOTE_TAG) {
        return Err(Refusal::BadNoteWords(format!("It should start with {NOTE_TAG}.")));
    }
    let version = note_word(&words, "version").ok_or_else(|| Refusal::BadNoteWords("It has no version=.".into()))?;
    let target = note_word(&words, "target").ok_or_else(|| Refusal::BadNoteWords("It has no target=.".into()))?;
    let release = parse_version(version).ok_or_else(|| Refusal::BadNoteWords(format!("\"{version}\" is not a version like 0.2.0.")))?;
    if let Some(board) = expect.target {
        if board != target {
            return Err(Refusal::WrongTarget { release: target.into(), board: board.into() });
        }
    }
    let installed = parse_version(expect.installed)
        .ok_or_else(|| Refusal::Unreadable(format!("The installed version \"{}\" is not a version like 0.2.0.", expect.installed)))?;
    let floor = parse_version(MIN_VERSION).unwrap_or((u32::MAX, 0, 0));
    if release < floor {
        return Err(Refusal::BelowFloor { release: version.into(), floor: MIN_VERSION.into() });
    }
    let older = release < installed;
    if older && !expect.allow_older {
        return Err(Refusal::Older { release: version.into(), installed: expect.installed.into() });
    }
    Ok(Verified { version: version.into(), target: target.into(), key_id: key.id_text(), bytes, digest, older_allowed: older })
}

/// Open `path` once for reading: a symlink is refused (`O_NOFOLLOW`), it must
/// be a regular file (asked of the open handle with fstat, so it cannot
/// change between the question and the read), and the open does not wait on
/// a FIFO (`O_NONBLOCK`; a FIFO is then refused by the fstat). Everything
/// later is read through this handle.
fn open_regular(path: &Path, what: &str) -> Result<(File, std::fs::Metadata), Refusal> {
    let opened = std::fs::OpenOptions::new().read(true).custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK | libc::O_NOCTTY).open(path);
    let file = opened.map_err(|e| match e.raw_os_error() {
        Some(libc::ELOOP) => Refusal::Unreadable(format!("{} is a symbolic link; the {what} must be the file itself.", path.display())),
        _ if e.kind() == std::io::ErrorKind::NotFound => Refusal::Unreadable(format!("There is no {what} at {}.", path.display())),
        _ => Refusal::Unreadable(format!("Could not open {}: {e}.", path.display())),
    })?;
    let meta = file.metadata().map_err(|e| Refusal::Unreadable(format!("Could not look at {}: {e}.", path.display())))?;
    if !meta.is_file() {
        return Err(Refusal::Unreadable(format!("{} is not a regular file (a pipe, a device or a folder is never read).", path.display())));
    }
    Ok((file, meta))
}

/// [`verify`] for files on disk, and the open file it checked: the release
/// is opened once ([`open_regular`]) and the checked bytes are that file's.
/// The handle is rewound to the start, so the installer may copy from it
/// instead of going back to the path; either way it should compare
/// [`digest_of`] what it installs with [`Verified::digest`].
pub fn verify_open(file: &Path, signature: &Path, keys: &[PublicKey], expect: &Expect) -> Result<(Verified, File), Refusal> {
    let signature_text = read_small(signature)?;
    let (mut opened, meta) = open_regular(file, "release file")?;
    if meta.len() > MOST_RELEASE_BYTES {
        return Err(Refusal::Unreadable(format!("The file is larger than the {MOST_RELEASE_BYTES} bytes a release may have.")));
    }
    let verified = verify(&mut opened, &signature_text, keys, expect)?;
    opened.rewind().map_err(|e| Refusal::Unreadable(format!("Could not rewind {}: {e}.", file.display())))?;
    Ok((verified, opened))
}

/// [`verify_open`] without the handle: the answer's [`Verified::digest`]
/// is what the installer must install.
pub fn verify_file(file: &Path, signature: &Path, keys: &[PublicKey], expect: &Expect) -> Result<Verified, Refusal> {
    verify_open(file, signature, keys, expect).map(|(verified, _)| verified)
}

/// A signature file's text, read with a cap, so a huge file is never held.
fn read_small(path: &Path) -> Result<String, Refusal> {
    let (file, _) = match open_regular(path, "signature file") {
        Err(Refusal::Unreadable(why)) if why.starts_with("There is no") => return Err(Refusal::Unsigned(why)),
        other => other?,
    };
    let mut text = String::new();
    file.take(MOST_SIGNATURE_BYTES as u64 + 1)
        .read_to_string(&mut text)
        .map(|_| text)
        .map_err(|e| Refusal::Unreadable(format!("Could not read {}: {e}.", path.display())))
}

/// The keys wickd trusts: the one built into the program
/// ([`crate::programs::wickd::RELEASE_SIGNING_KEY`]), else the keys in the
/// file at [`KEY_FILE`], which only root may own and write. The built-in key
/// wins: a file never overrides it.
pub fn trusted_keys() -> Result<Vec<PublicKey>, Refusal> {
    match crate::programs::wickd::RELEASE_SIGNING_KEY {
        Some(line) => PublicKey::parse(line).map(|k| vec![k]),
        None => read_key_file(Path::new(KEY_FILE), true),
    }
}

/// Read a public key file (one or more keys, [`PublicKey::parse_all`]). The
/// file is opened once and every question (owner, mode, size) is asked of
/// that open handle, so it cannot be swapped between the question and the
/// read. With `root_only`, it must be owned by root and writable by no one
/// else, because whoever can write it can make wickd trust their own
/// releases.
pub fn read_key_file(path: &Path, root_only: bool) -> Result<Vec<PublicKey>, Refusal> {
    let (file, meta) = match open_regular(path, "release key file") {
        Err(Refusal::Unreadable(why)) if why.starts_with("There is no") => {
            return Err(Refusal::Unsigned(format!(
                "No release key is built into this wickd and there is no key file at {}.",
                path.display()
            )));
        }
        other => other?,
    };
    if root_only && (meta.uid() != 0 || meta.mode() & 0o022 != 0) {
        return Err(Refusal::Unsigned(format!(
            "{} is not root's alone (owner and mode must be root and no group or other write), so it is not trusted as the release key.",
            path.display()
        )));
    }
    if meta.len() > 1024 {
        return Err(Refusal::Malformed("A public key file is a few short lines.".into()));
    }
    let mut text = String::new();
    file.take(1025).read_to_string(&mut text).map_err(|e| Refusal::Unreadable(format!("Could not read {}: {e}.", path.display())))?;
    if text.len() > 1024 {
        return Err(Refusal::Malformed("A public key file is a few short lines.".into()));
    }
    PublicKey::parse_all(&text)
}

/// Standard base64 (RFC 4648 section 4) with its padding, nothing else: no
/// spaces, no line breaks, padding only at the end, unused trailing bits zero.
fn decode_base64(text: &str) -> Option<Vec<u8>> {
    let bytes = text.as_bytes();
    if bytes.is_empty() || !bytes.len().is_multiple_of(4) {
        return None;
    }
    let padding = bytes.iter().rev().take_while(|b| **b == b'=').count();
    if padding > 2 {
        return None;
    }
    let body = &bytes[..bytes.len() - padding];
    let mut out = Vec::with_capacity(bytes.len() / 4 * 3);
    let (mut bits, mut have) = (0u32, 0u32);
    for b in body {
        let v = match b {
            b'A'..=b'Z' => b - b'A',
            b'a'..=b'z' => b - b'a' + 26,
            b'0'..=b'9' => b - b'0' + 52,
            b'+' => 62,
            b'/' => 63,
            _ => return None,
        };
        bits = (bits << 6) | u32::from(v);
        have += 6;
        if have >= 8 {
            have -= 8;
            out.push((bits >> have) as u8);
            bits &= (1 << have) - 1;
        }
    }
    // The last character may carry spare bits; a canonical encoding has them
    // zero, so one signature has one text (nothing to smuggle in the tail).
    (bits == 0).then_some(out)
}

#[cfg(test)]
// A failed unwrap in a test is the test failing, which is the point.
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use ed25519_dalek::{Signer, SigningKey};

    /// A test-only key: its seed is a hash of this sentence, so it is the
    /// same on every run and secret to no one. It is never a real key.
    fn test_key(label: &str) -> SigningKey {
        let seed: [u8; 32] =
            Blake2b512::digest(format!("wick release test key, not a secret: {label}").as_bytes())[..32].try_into().unwrap_or([0; 32]);
        SigningKey::from_bytes(&seed)
    }

    fn encode_base64(bytes: &[u8]) -> String {
        const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
        let mut out = String::new();
        for chunk in bytes.chunks(3) {
            let n = chunk.iter().enumerate().fold(0u32, |n, (i, b)| n | (u32::from(*b) << (16 - 8 * i)));
            for i in 0..4 {
                if i <= chunk.len() {
                    out.push(ALPHABET[((n >> (18 - 6 * i)) & 63) as usize] as char);
                } else {
                    out.push('=');
                }
            }
        }
        out
    }

    const ID: [u8; 8] = [1, 2, 3, 4, 5, 6, 7, 8];

    fn public_text(key: &SigningKey, id: [u8; 8]) -> String {
        let mut bytes = b"Ed".to_vec();
        bytes.extend_from_slice(&id);
        bytes.extend_from_slice(key.verifying_key().as_bytes());
        format!("untrusted comment: minisign public key: test\n{}\n", encode_base64(&bytes))
    }

    /// What `minisign -S` writes, made here with a test key.
    fn sign(key: &SigningKey, id: [u8; 8], file: &[u8], note: &str) -> String {
        let digest = Blake2b512::digest(file);
        let signature = key.sign(&digest).to_bytes();
        let mut line = b"ED".to_vec();
        line.extend_from_slice(&id);
        line.extend_from_slice(&signature);
        let mut signed = signature.to_vec();
        signed.extend_from_slice(note.as_bytes());
        let note_signature = key.sign(&signed).to_bytes();
        format!(
            "untrusted comment: signature from test key\n{}\ntrusted comment: {note}\n{}\n",
            encode_base64(&line),
            encode_base64(&note_signature)
        )
    }

    const NOTE: &str = "wick-release version=0.2.0 target=mipsel-unknown-linux-musl";
    const RELEASE: &[u8] = b"pretend this is a package, opaque bytes \x00\x01\x02";

    fn expect(installed: &str) -> Expect<'_> {
        Expect { installed, allow_older: false, target: Some("mipsel-unknown-linux-musl") }
    }

    fn check(file: &[u8], sig: &str, key: &PublicKey, expect: &Expect) -> Result<Verified, Refusal> {
        verify(&mut &*file, sig, std::slice::from_ref(key), expect)
    }

    fn trusted() -> (SigningKey, PublicKey) {
        let key = test_key("owner");
        let public = PublicKey::parse(&public_text(&key, ID)).unwrap();
        (key, public)
    }

    #[test]
    fn a_good_release_is_verified_and_says_what_it_is() {
        let (key, public) = trusted();
        let said = check(RELEASE, &sign(&key, ID, RELEASE, NOTE), &public, &expect("0.1.0")).unwrap();
        assert_eq!(said.version, "0.2.0");
        assert_eq!(said.target, "mipsel-unknown-linux-musl");
        assert_eq!(said.key_id, "0807060504030201");
        assert_eq!(said.bytes, RELEASE.len() as u64);
        assert!(!said.older_allowed);
    }

    #[test]
    fn the_same_version_may_be_installed_again() {
        let (key, public) = trusted();
        assert!(check(RELEASE, &sign(&key, ID, RELEASE, NOTE), &public, &expect("0.2.0")).is_ok());
    }

    #[test]
    fn no_signature_is_refused_as_unsigned() {
        let (_, public) = trusted();
        for text in ["", "  \n"] {
            assert!(matches!(check(RELEASE, text, &public, &expect("0.1.0")), Err(Refusal::Unsigned(_))));
        }
    }

    #[test]
    fn a_missing_signature_file_is_refused_as_unsigned() {
        let (_, public) = trusted();
        let file = std::env::temp_dir().join("wick-release-test-no-such-signature");
        let release = std::env::temp_dir().join("wick-release-test-no-such-release");
        assert!(matches!(verify_file(&release, &file, std::slice::from_ref(&public), &expect("0.1.0")), Err(Refusal::Unsigned(_))));
    }

    #[test]
    fn a_signature_cut_short_is_refused() {
        let (key, public) = trusted();
        let full = sign(&key, ID, RELEASE, NOTE);
        let lines: Vec<&str> = full.lines().collect();
        for keep in 1..4 {
            let cut = lines[..keep].join("\n");
            assert!(matches!(check(RELEASE, &cut, &public, &expect("0.1.0")), Err(Refusal::Malformed(_))), "{keep} lines");
        }
        // The last line cut in the middle of its base64: still not 64 bytes.
        let broken = format!("{}\n{}\n{}\n{}\n", lines[0], lines[1], lines[2], &lines[3][..40]);
        assert!(matches!(check(RELEASE, &broken, &public, &expect("0.1.0")), Err(Refusal::Malformed(_))));
    }

    #[test]
    fn a_release_cut_short_or_changed_is_refused() {
        let (key, public) = trusted();
        let sig = sign(&key, ID, RELEASE, NOTE);
        assert_eq!(check(&RELEASE[..RELEASE.len() - 1], &sig, &public, &expect("0.1.0")), Err(Refusal::BadFile));
        assert_eq!(check(b"", &sig, &public, &expect("0.1.0")), Err(Refusal::BadFile));
        let mut changed = RELEASE.to_vec();
        changed[3] ^= 1;
        assert_eq!(check(&changed, &sig, &public, &expect("0.1.0")), Err(Refusal::BadFile));
        let mut longer = RELEASE.to_vec();
        longer.push(0);
        assert_eq!(check(&longer, &sig, &public, &expect("0.1.0")), Err(Refusal::BadFile));
    }

    #[test]
    fn a_signature_from_another_key_is_refused_by_its_id() {
        let (_, public) = trusted();
        let other = test_key("someone else");
        let sig = sign(&other, [9; 8], RELEASE, NOTE);
        assert!(matches!(check(RELEASE, &sig, &public, &expect("0.1.0")), Err(Refusal::WrongKey { .. })));
    }

    #[test]
    fn another_key_that_claims_our_id_still_fails_the_signature() {
        let (_, public) = trusted();
        let forger = test_key("forger");
        let sig = sign(&forger, ID, RELEASE, NOTE);
        assert_eq!(check(RELEASE, &sig, &public, &expect("0.1.0")), Err(Refusal::BadFile));
    }

    #[test]
    fn an_edited_note_is_refused_so_the_version_cannot_be_forged() {
        let (key, public) = trusted();
        let sig = sign(&key, ID, RELEASE, "wick-release version=0.1.5 target=mipsel-unknown-linux-musl");
        let forged = sig.replace("version=0.1.5", "version=9.9.9");
        assert_eq!(check(RELEASE, &forged, &public, &expect("0.1.0")), Err(Refusal::BadNote));
    }

    #[test]
    fn a_note_of_another_kind_or_with_a_missing_word_is_refused() {
        let (key, public) = trusted();
        for note in [
            "something else version=0.2.0 target=x",
            "wick-release target=x",
            "wick-release version=0.2.0",
            "wick-release version=two target=x",
        ] {
            let result = check(RELEASE, &sign(&key, ID, RELEASE, note), &public, &expect("0.1.0"));
            assert!(matches!(result, Err(Refusal::BadNoteWords(_))), "{note}: {result:?}");
        }
    }

    #[test]
    fn a_release_for_another_board_is_refused() {
        let (key, public) = trusted();
        let sig = sign(&key, ID, RELEASE, "wick-release version=0.2.0 target=aarch64-unknown-linux-musl");
        assert!(matches!(check(RELEASE, &sig, &public, &expect("0.1.0")), Err(Refusal::WrongTarget { .. })));
        let anywhere = Expect { target: None, ..expect("0.1.0") };
        assert!(check(RELEASE, &sig, &public, &anywhere).is_ok());
    }

    #[test]
    fn an_older_release_is_refused_unless_the_owner_says_so() {
        let (key, public) = trusted();
        let sig = sign(&key, ID, RELEASE, NOTE);
        for installed in ["0.2.1", "0.10.0", "1.0.0"] {
            assert!(matches!(check(RELEASE, &sig, &public, &expect(installed)), Err(Refusal::Older { .. })), "{installed}");
        }
        let said = check(RELEASE, &sig, &public, &Expect { allow_older: true, ..expect("1.0.0") }).unwrap();
        assert!(said.older_allowed);
        assert!(said.to_string().contains("allow-older"));
    }

    #[test]
    fn versions_compare_by_number_not_by_text() {
        assert!(parse_version("0.10.0") > parse_version("0.9.0"));
        assert_eq!(parse_version("1.2.3"), Some((1, 2, 3)));
        for bad in ["", "1", "1.2", "1.2.3.4", "1.2.x", "1.2.3-rc1", "v1.2.3", "1..3", "-1.2.3", "99999999999.0.0"] {
            assert_eq!(parse_version(bad), None, "{bad}");
        }
    }

    #[test]
    fn an_unreadable_installed_version_is_refused_not_guessed() {
        let (key, public) = trusted();
        let sig = sign(&key, ID, RELEASE, NOTE);
        assert!(matches!(check(RELEASE, &sig, &public, &expect("unknown")), Err(Refusal::Unreadable(_))));
    }

    #[test]
    fn minisigns_old_unhashed_scheme_is_refused() {
        let (key, public) = trusted();
        let sig = sign(&key, ID, RELEASE, NOTE);
        let lines: Vec<&str> = sig.lines().collect();
        let mut line = decode_base64(lines[1]).unwrap();
        line[1] = b'd';
        let old = format!("{}\n{}\n{}\n{}\n", lines[0], encode_base64(&line), lines[2], lines[3]);
        assert!(matches!(check(RELEASE, &old, &public, &expect("0.1.0")), Err(Refusal::Malformed(_))));
    }

    #[test]
    fn a_huge_signature_file_is_refused_unread() {
        let (_, public) = trusted();
        let huge = "untrusted comment: x\n".repeat(500);
        assert!(matches!(check(RELEASE, &huge, &public, &expect("0.1.0")), Err(Refusal::Malformed(_))));
    }

    #[test]
    fn a_public_key_reads_from_its_file_text_or_its_line_and_refuses_junk() {
        let key = test_key("owner");
        let text = public_text(&key, ID);
        let line = text.lines().nth(1).unwrap();
        assert_eq!(PublicKey::parse(&text), PublicKey::parse(line));
        assert_eq!(PublicKey::parse(line).unwrap().id_text(), "0807060504030201");
        assert!(matches!(PublicKey::parse(""), Err(Refusal::Unsigned(_))));
        assert!(matches!(PublicKey::parse("not base64!"), Err(Refusal::Malformed(_))));
        assert!(matches!(PublicKey::parse(&line[..20]), Err(Refusal::Malformed(_))));
        let mut raw = decode_base64(line).unwrap();
        raw[0] = b'X';
        assert!(matches!(PublicKey::parse(&encode_base64(&raw)), Err(Refusal::Malformed(_))));
    }

    #[test]
    fn base64_round_trips_and_is_strict() {
        for len in 0..40usize {
            let bytes: Vec<u8> = (0..len).map(|i| (i * 37 + 11) as u8).collect();
            if len > 0 {
                assert_eq!(decode_base64(&encode_base64(&bytes)), Some(bytes));
            }
        }
        for bad in ["", "abc", "ab=c", "a===", "ab cd", "ab\ncd", "ab-_"] {
            assert_eq!(decode_base64(bad), None, "{bad:?}");
        }
    }

    #[test]
    fn a_key_file_must_be_roots_alone_when_it_is_the_pinned_one() {
        use std::os::unix::fs::PermissionsExt;
        let folder = std::env::temp_dir().join(format!("wick-release-key-test-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let path = folder.join("release.pub");
        std::fs::write(&path, public_text(&test_key("owner"), ID)).unwrap();
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o644)).unwrap();
        // An explicit key file is read as given; the pinned one must be root's.
        assert!(read_key_file(&path, false).is_ok());
        // The key file itself must not be a symlink.
        std::os::unix::fs::symlink(&path, folder.join("link.pub")).unwrap();
        assert!(matches!(read_key_file(&folder.join("link.pub"), false), Err(Refusal::Unreadable(_))));
        assert!(matches!(read_key_file(&path, true), Err(Refusal::Unsigned(_))), "made by a test user, not root");
        assert!(matches!(read_key_file(&folder.join("nothing"), true), Err(Refusal::Unsigned(_))));
        std::fs::remove_dir_all(&folder).unwrap();
    }

    fn scratch(label: &str) -> std::path::PathBuf {
        let folder = std::env::temp_dir().join(format!("wick-release-{label}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        std::fs::create_dir_all(&folder).unwrap();
        folder
    }

    #[test]
    fn the_digest_of_what_was_verified_is_returned_and_the_handle_is_rewound() {
        let (key, public) = trusted();
        let folder = scratch("digest");
        std::fs::write(folder.join("r"), RELEASE).unwrap();
        std::fs::write(folder.join("r.sig"), sign(&key, ID, RELEASE, NOTE)).unwrap();
        let keys = [public];
        let (said, mut handle) = verify_open(&folder.join("r"), &folder.join("r.sig"), &keys, &expect("0.1.0")).unwrap();
        assert_eq!(said.digest, <[u8; 64]>::from(Blake2b512::digest(RELEASE)));
        assert_eq!(said.digest_text().len(), 128);
        assert!(said.to_string().contains(&said.digest_text()));
        let mut again = Vec::new();
        handle.read_to_end(&mut again).unwrap();
        assert_eq!(again, RELEASE, "the handle reads the verified bytes from the start");
        assert_eq!(digest_of(&mut &*again).unwrap().0, said.digest);
        std::fs::remove_dir_all(&folder).unwrap();
    }

    #[test]
    fn a_symlink_a_fifo_and_a_folder_are_refused_without_waiting() {
        let (key, public) = trusted();
        let folder = scratch("kinds");
        std::fs::write(folder.join("real"), RELEASE).unwrap();
        std::fs::write(folder.join("r.sig"), sign(&key, ID, RELEASE, NOTE)).unwrap();
        std::os::unix::fs::symlink(folder.join("real"), folder.join("link")).unwrap();
        // The code forbids unsafe, so the pipe is made by the mkfifo program.
        assert!(std::process::Command::new("mkfifo").arg(folder.join("pipe")).status().unwrap().success());
        let keys = [public];
        for name in ["link", "pipe", ""] {
            let result = verify_file(&folder.join(name), &folder.join("r.sig"), &keys, &expect("0.1.0"));
            assert!(matches!(result, Err(Refusal::Unreadable(_))), "{name:?}: {result:?}");
        }
        assert!(verify_file(&folder.join("real"), &folder.join("r.sig"), &keys, &expect("0.1.0")).is_ok());
        // A signature file that is a symlink is refused as well.
        std::os::unix::fs::symlink(folder.join("r.sig"), folder.join("s.sig")).unwrap();
        assert!(matches!(verify_file(&folder.join("real"), &folder.join("s.sig"), &keys, &expect("0.1.0")), Err(Refusal::Unreadable(_))));
        std::fs::remove_dir_all(&folder).unwrap();
    }

    #[test]
    fn base64_with_stray_trailing_bits_is_refused() {
        // "QQ==" is 0x41; "QR==" decodes to the same byte with a stray bit set.
        assert_eq!(decode_base64("QQ=="), Some(vec![0x41]));
        assert_eq!(decode_base64("QR=="), None);
        assert_eq!(decode_base64("QUJ="), None, "AB then a stray bit");
        assert_eq!(decode_base64("QUI="), Some(vec![0x41, 0x42]));
    }

    #[test]
    fn a_rotation_lists_two_keys_and_removing_one_revokes_it() {
        let (old, new) = (test_key("old"), test_key("new"));
        let (old_id, new_id) = ([1; 8], [2; 8]);
        let both = format!("{}{}", public_text(&old, old_id), public_text(&new, new_id));
        let keys = PublicKey::parse_all(&both).unwrap();
        assert_eq!(keys.len(), 2);
        let by_old = sign(&old, old_id, RELEASE, NOTE);
        let by_new = sign(&new, new_id, RELEASE, NOTE);
        for sig in [&by_old, &by_new] {
            assert!(verify(&mut &*RELEASE, sig, &keys, &expect("0.1.0")).is_ok());
        }
        let only_new = PublicKey::parse_all(&public_text(&new, new_id)).unwrap();
        assert!(matches!(verify(&mut &*RELEASE, &by_old, &only_new, &expect("0.1.0")), Err(Refusal::WrongKey { .. })));
        assert!(verify(&mut &*RELEASE, &by_new, &only_new, &expect("0.1.0")).is_ok());
        assert!(matches!(verify(&mut &*RELEASE, &by_new, &[], &expect("0.1.0")), Err(Refusal::WrongKey { .. })));
    }

    #[test]
    fn a_key_list_is_capped_and_refuses_a_repeated_id() {
        let key = test_key("owner");
        let one = public_text(&key, ID);
        assert!(matches!(PublicKey::parse_all(&format!("{one}{one}")), Err(Refusal::Malformed(_))), "same id twice");
        let many: String = (0..=MOST_KEYS as u8).map(|i| public_text(&test_key(&i.to_string()), [i; 8])).collect();
        assert!(matches!(PublicKey::parse_all(&many), Err(Refusal::Malformed(_))));
        assert!(matches!(PublicKey::parse_all("untrusted comment: only\n"), Err(Refusal::Unsigned(_))));
    }

    #[test]
    fn nothing_below_the_floor_is_installed_not_even_when_allowed() {
        let (key, public) = trusted();
        let sig = sign(&key, ID, RELEASE, "wick-release version=0.0.9 target=mipsel-unknown-linux-musl");
        let allowed = Expect { allow_older: true, ..expect("0.0.9") };
        assert!(matches!(check(RELEASE, &sig, &public, &allowed), Err(Refusal::BelowFloor { .. })));
        let at_floor = sign(&key, ID, RELEASE, &format!("wick-release version={MIN_VERSION} target=mipsel-unknown-linux-musl"));
        assert!(check(RELEASE, &at_floor, &public, &expect(MIN_VERSION)).is_ok());
        assert!(parse_version(MIN_VERSION).is_some());
    }

    #[test]
    fn no_release_key_is_built_in_yet_so_the_pinned_key_comes_from_a_file_or_is_missing() {
        assert!(
            crate::programs::wickd::RELEASE_SIGNING_KEY.is_none()
                || PublicKey::parse(crate::programs::wickd::RELEASE_SIGNING_KEY.unwrap_or("")).is_ok()
        );
    }
}
