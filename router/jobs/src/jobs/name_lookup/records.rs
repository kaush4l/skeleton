//! Other kinds of name records the router answers at home, besides a name
//! and its address (round-4 F-18, features 5.15).
//!
//! In plain words: a local name says "the printer is at 10.77.0.50". Some
//! programs ask other questions about a name: "what is this name another
//! name for?" (a nickname), "which computer takes the mail for this
//! domain?", "which computer offers this service, on which door?", or "what
//! note is pinned to this name?". These records answer them, for names in
//! the home's own domain only, so no record can pretend to be a name on the
//! internet.
//!
//! Expert terms: CNAME (RFC 1034), MX (RFC 5321), SRV (RFC 2782), TXT
//! (RFC 1035), as dnsmasq's `cname=`, `mx-host=`, `srv-host=` and
//! `txt-record=` lines (dnsmasq(8)).
//!
//! What is read: the lines in the job's drop-in, read back by
//! `dnsmasq_common::read_drop_in`. What Apply does: they are written into
//! that drop-in with the rest of the job's settings; nothing of their own.

use serde::{Deserialize, Serialize};

use crate::net::DomainName;

/// The longest note a TXT record may hold: one character-string of a TXT
/// record holds at most 255 bytes (RFC 1035, 3.3).
pub const LONGEST_NOTE: usize = 255;

/// dnsmasq's own preference when an MX line gives none (dnsmasq(8),
/// `--mx-host`): 1.
const MX_PREFERENCE_DEFAULT: u16 = 1;

/// One record, as typed on the page and kept in the settings.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "lowercase", deny_unknown_fields)]
pub enum Record {
    /// `cname nas.home.arpa printer.home.arpa`: the first name is another
    /// name for the second, which must be a local name.
    Cname { alias: DomainName, target: DomainName },
    /// `mx home.arpa mail.home.arpa 10`: mail for the domain goes to that
    /// host; the lower preference is tried first.
    Mx { domain: DomainName, host: DomainName, preference: u16 },
    /// `srv _ldap._tcp.home.arpa nas.home.arpa 389 0 0`: the service runs
    /// on that host and door, with a priority and a weight.
    Srv { service: String, target: DomainName, port: u16, priority: u16, weight: u16 },
    /// `txt home.arpa some note`: a note pinned to the name.
    Txt { name: DomainName, note: String },
}

impl Record {
    /// The line as typed on the page.
    pub fn line(&self) -> String {
        match self {
            Record::Cname { alias, target } => format!("cname {alias} {target}"),
            Record::Mx { domain, host, preference } => format!("mx {domain} {host} {preference}"),
            Record::Srv { service, target, port, priority, weight } => format!("srv {service} {target} {port} {priority} {weight}"),
            Record::Txt { name, note } => format!("txt {name} {note}"),
        }
    }

    /// The line in dnsmasq's drop-in. Every part is a checked name, a
    /// number, or a note with no quote, backslash, comma or `#` in it.
    pub fn dnsmasq_line(&self) -> String {
        match self {
            Record::Cname { alias, target } => format!("cname={alias},{target}"),
            Record::Mx { domain, host, preference } => format!("mx-host={domain},{host},{preference}"),
            Record::Srv { service, target, port, priority, weight } => {
                format!("srv-host={service},{target},{port},{priority},{weight}")
            }
            Record::Txt { name, note } => format!("txt-record={name},\"{note}\""),
        }
    }

    /// The name the record is about: it must be in the local domain.
    pub fn owner(&self) -> String {
        match self {
            Record::Cname { alias, .. } => alias.to_string(),
            Record::Mx { domain, .. } => domain.to_string(),
            Record::Srv { service, .. } => service.clone(),
            Record::Txt { name, .. } => name.to_string(),
        }
    }

    /// What kind it is, in the expert's word.
    pub fn kind(&self) -> &'static str {
        match self {
            Record::Cname { .. } => "CNAME",
            Record::Mx { .. } => "MX",
            Record::Srv { .. } => "SRV",
            Record::Txt { .. } => "TXT",
        }
    }
}

/// Read one line typed on the page.
pub fn parse(line: &str) -> Result<Record, String> {
    let line = line.trim();
    let (kind, rest) = line.split_once(char::is_whitespace).unwrap_or((line, ""));
    let words: Vec<&str> = rest.split_whitespace().collect();
    let name = |text: &str| DomainName::parse(text);
    let number = |text: &str, what: &str| text.parse::<u16>().map_err(|_| format!("\"{text}\" is not a {what} from 0 to 65535."));
    match (kind.to_ascii_lowercase().as_str(), words.as_slice()) {
        ("cname", [alias, target]) => Ok(Record::Cname { alias: name(alias)?, target: name(target)? }),
        ("mx", [domain, host]) => Ok(Record::Mx { domain: name(domain)?, host: name(host)?, preference: MX_PREFERENCE_DEFAULT }),
        ("mx", [domain, host, preference]) => {
            Ok(Record::Mx { domain: name(domain)?, host: name(host)?, preference: number(preference, "preference")? })
        }
        ("srv", [service, target, port, more @ ..]) if more.is_empty() || more.len() == 2 => {
            let (priority, weight) = match more {
                [priority, weight] => (number(priority, "priority")?, number(weight, "weight")?),
                _ => (0, 0),
            };
            Ok(Record::Srv { service: service_name(service)?, target: name(target)?, port: number(port, "door number")?, priority, weight })
        }
        ("txt", [owner, ..]) => {
            let note = rest.trim_start().strip_prefix(owner).unwrap_or_default().trim();
            Ok(Record::Txt { name: name(owner)?, note: note_text(note)? })
        }
        ("cname" | "mx" | "srv" | "txt", _) => Err(format!("\"{line}\" does not fit its kind: {}", EXAMPLES)),
        _ => Err(format!("a record starts with cname, mx, srv or txt: {EXAMPLES}")),
    }
}

/// One example of each kind, for the field's help and its problems.
pub const EXAMPLES: &str = "cname nas.home.arpa printer.home.arpa, mx home.arpa mail.home.arpa 10, srv _ldap._tcp.home.arpa nas.home.arpa 389, txt home.arpa a note";

/// A service name: `_service._protocol.` then a domain name (RFC 2782).
fn service_name(text: &str) -> Result<String, String> {
    let bad = || format!("\"{text}\" is not a service name like _ldap._tcp.home.arpa.");
    let lower = text.to_ascii_lowercase();
    let mut labels = lower.splitn(3, '.');
    let (Some(service), Some(protocol), Some(domain)) = (labels.next(), labels.next(), labels.next()) else { return Err(bad()) };
    let service_ok = service.strip_prefix('_').is_some_and(|s| !s.is_empty() && s.chars().all(|c| c.is_ascii_alphanumeric() || c == '-'));
    if !service_ok || !matches!(protocol, "_tcp" | "_udp") {
        return Err(bad());
    }
    DomainName::parse(domain).map_err(|_| bad())?;
    Ok(lower)
}

/// A TXT note: printable text that ends a dnsmasq line safely, at most
/// [`LONGEST_NOTE`] bytes.
fn note_text(note: &str) -> Result<String, String> {
    if note.is_empty() {
        return Err("a txt record needs a note after its name.".into());
    }
    if note.len() > LONGEST_NOTE {
        return Err(format!("a txt note holds at most {LONGEST_NOTE} bytes."));
    }
    if note.chars().any(|c| c.is_control() || matches!(c, '"' | '\\' | ',' | '#')) {
        return Err("a txt note may not hold quotes, backslashes, commas, # or control characters.".into());
    }
    Ok(note.to_string())
}

/// Read a drop-in line this job wrote back into a record, if it is one.
pub fn read_line(line: &str) -> Option<Record> {
    let (option, value) = line.split_once('=')?;
    let parts: Vec<&str> = value.splitn(if option == "txt-record" { 2 } else { 5 }, ',').collect();
    let name = |text: &str| DomainName::parse(text).ok();
    match (option, parts.as_slice()) {
        ("cname", [alias, target]) => Some(Record::Cname { alias: name(alias)?, target: name(target)? }),
        ("mx-host", [domain, host, preference]) => {
            Some(Record::Mx { domain: name(domain)?, host: name(host)?, preference: preference.parse().ok()? })
        }
        ("srv-host", [service, target, port, priority, weight]) => Some(Record::Srv {
            service: service_name(service).ok()?,
            target: name(target)?,
            port: port.parse().ok()?,
            priority: priority.parse().ok()?,
            weight: weight.parse().ok()?,
        }),
        ("txt-record", [owner, note]) => {
            Some(Record::Txt { name: name(owner)?, note: note.strip_prefix('"')?.strip_suffix('"')?.to_string() })
        }
        _ => None,
    }
}

/// What is wrong with the records, against the local domain and the
/// local names (full names, `printer.home.arpa`): each record is about a
/// name in the local domain, a CNAME points at a local name and is not one,
/// no name has two CNAMEs, and a CNAME stands alone ([`alias_problems`]).
pub fn problems(records: &[Record], local: &DomainName, local_names: &[String]) -> Vec<String> {
    let mut problems = Vec::new();
    let aliases: Vec<&DomainName> =
        records.iter().filter_map(|r| if let Record::Cname { alias, .. } = r { Some(alias) } else { None }).collect();
    for (index, record) in records.iter().enumerate() {
        problems.extend(alias_problems(record, &aliases, local));
        let line = record.line();
        let owner_domain = match record {
            Record::Srv { service, .. } => service.splitn(3, '.').nth(2).and_then(|d| DomainName::parse(d).ok()),
            _ => DomainName::parse(&record.owner()).ok(),
        };
        if !owner_domain.is_some_and(|d| d.is_within(local)) {
            problems.push(format!(
                "{line}: {} is not in the local domain {local}; a record for a name on the internet would hide the real one from everyone at home.",
                record.owner()
            ));
        }
        if let Record::Cname { alias, target } = record {
            if !target.is_within(local) || !local_names.iter().any(|n| n == target.as_str()) {
                problems
                    .push(format!("{line}: {target} is not one of the local names; dnsmasq points another name only at a name it holds."));
            }
            if local_names.iter().any(|n| n == alias.as_str()) {
                problems
                    .push(format!("{line}: {alias} is a local name already; a name is either a name of its own or another name for one."));
            }
            if alias == target {
                problems.push(format!("{line}: a name cannot be another name for itself."));
            }
            let earlier = records[..index].iter().any(|r| matches!(r, Record::Cname { alias: a, .. } if a == alias));
            if earlier {
                problems.push(format!("{line}: {alias} already has a cname line."));
            }
        }
        if records[..index].contains(record) {
            problems.push(format!("{line}: listed twice."));
        }
    }
    problems
}

/// A CNAME stands alone (round-5 NET-26): a name that is another name for
/// one has no other record (RFC 1034 section 3.6.2, RFC 2181 section 10.1),
/// so no other record of it, and none at the local domain itself, which
/// holds the domain's own records; and mail and services name a host, never
/// an alias (RFC 2181 section 10.3 for MX, RFC 2782's "Target" for SRV).
fn alias_problems(record: &Record, aliases: &[&DomainName], local: &DomainName) -> Vec<String> {
    let line = record.line();
    let is_alias = |name: &str| aliases.iter().any(|a| a.as_str() == name);
    let mut problems = Vec::new();
    match record {
        Record::Cname { alias, .. } if alias == local => problems.push(format!(
            "{line}: {local} is the local domain itself, which holds the domain's own records; a cname is for a name below it (RFC 1034 section 3.6.2)."
        )),
        Record::Cname { .. } => {}
        _ if is_alias(&record.owner()) => problems.push(format!(
            "{line}: {} has a cname line, and a name that is another name for one has no other records (RFC 1034 section 3.6.2, RFC 2181 section 10.1).",
            record.owner()
        )),
        _ => {}
    }
    match record {
        Record::Mx { host, .. } if is_alias(host.as_str()) => {
            problems.push(format!("{line}: {host} is another name (a cname line); mail must name the host itself (RFC 2181 section 10.3)."))
        }
        Record::Srv { target, .. } if is_alias(target.as_str()) => problems
            .push(format!("{line}: {target} is another name (a cname line); a service must name the host itself (RFC 2782, \"Target\").")),
        _ => {}
    }
    problems
}

#[cfg(test)]
mod tests {
    use super::*;

    fn home() -> DomainName {
        DomainName::parse("home.arpa").unwrap_or_else(|e| panic!("{e}"))
    }

    #[test]
    fn each_kind_is_read_written_for_dnsmasq_and_read_back() {
        for (typed, written) in [
            ("cname nas.home.arpa printer.home.arpa", "cname=nas.home.arpa,printer.home.arpa"),
            ("mx home.arpa mail.home.arpa 10", "mx-host=home.arpa,mail.home.arpa,10"),
            ("MX home.arpa mail.home.arpa", "mx-host=home.arpa,mail.home.arpa,1"),
            ("srv _ldap._tcp.home.arpa nas.home.arpa 389 0 5", "srv-host=_ldap._tcp.home.arpa,nas.home.arpa,389,0,5"),
            ("srv _sip._udp.home.arpa phone.home.arpa 5060", "srv-host=_sip._udp.home.arpa,phone.home.arpa,5060,0,0"),
            ("txt home.arpa the family network", "txt-record=home.arpa,\"the family network\""),
        ] {
            let record = parse(typed).unwrap_or_else(|e| panic!("{typed}: {e}"));
            assert_eq!(record.dnsmasq_line(), written);
            assert_eq!(read_line(written), Some(record), "{written}");
        }
    }

    #[test]
    fn lines_that_could_break_the_drop_in_are_refused() {
        for bad in [
            "a nas.home.arpa",
            "cname nas.home.arpa",
            "cname nas.home.arpa printer.home.arpa extra",
            "mx home.arpa mail.home.arpa 70000",
            "srv ldap.tcp.home.arpa nas.home.arpa 389",
            "srv _ldap._sctp.home.arpa nas.home.arpa 389",
            "srv _ldap._tcp.home.arpa nas.home.arpa 389 1",
            "txt home.arpa",
            "txt home.arpa a \"quoted\" note",
            "txt home.arpa one, two",
            "txt home.arpa # not a comment",
            "cname nas,x.home.arpa printer.home.arpa",
        ] {
            assert!(parse(bad).is_err(), "{bad}");
        }
        assert!(parse(&format!("txt home.arpa {}", "a".repeat(LONGEST_NOTE + 1))).is_err());
    }

    #[test]
    fn records_stay_in_the_local_domain_and_a_cname_points_at_a_local_name() {
        let names = vec!["printer.home.arpa".to_string()];
        let check = |line: &str| problems(&[parse(line).unwrap_or_else(|e| panic!("{e}"))], &home(), &names).join(" | ");
        assert!(check("cname nas.home.arpa printer.home.arpa").is_empty());
        assert!(check("cname www.example.com printer.home.arpa").contains("not in the local domain"));
        assert!(check("txt example.com a note").contains("not in the local domain"));
        assert!(check("srv _ldap._tcp.example.com nas.home.arpa 389").contains("not in the local domain"));
        assert!(check("cname nas.home.arpa tv.home.arpa").contains("not one of the local names"));
        assert!(check("cname printer.home.arpa printer.home.arpa").contains("local name already"));
        assert!(check("mx home.arpa mail.example.com 10").is_empty(), "mail may go to a host outside");
        let twice = [parse("cname nas.home.arpa printer.home.arpa"), parse("cname nas.home.arpa printer.home.arpa")];
        let twice: Vec<Record> = twice.into_iter().flatten().collect();
        assert!(problems(&twice, &home(), &names).join(" ").contains("listed twice"));
    }

    /// NET-26: what may stand beside a CNAME, and what MX and SRV may point
    /// at. RFC 1034 section 3.6.2 and RFC 2181 section 10.1: a name with a
    /// CNAME has no other data, so no other record of that name, in either
    /// order, and none at the local domain itself (it holds the domain's
    /// own records). RFC 2181 section 10.3: an MX host must not be an
    /// alias. RFC 2782 ("Target"): an SRV target must not be an alias.
    #[test]
    fn a_cname_stands_alone_and_mail_and_services_never_point_at_one() {
        let names = vec!["printer.home.arpa".to_string()];
        let check = |lines: &[&str]| {
            let records: Vec<Record> = lines.iter().map(|l| parse(l).unwrap_or_else(|e| panic!("{l}: {e}"))).collect();
            problems(&records, &home(), &names).join(" | ")
        };
        let nas = "cname nas.home.arpa printer.home.arpa";
        assert!(check(&[nas, "txt nas.home.arpa hello"]).contains("RFC 1034 section 3.6.2"));
        assert!(check(&["txt nas.home.arpa hello", nas]).contains("RFC 1034 section 3.6.2"), "in either order");
        assert!(check(&["cname home.arpa printer.home.arpa"]).contains("the local domain itself"));
        let apex = check(&["cname home.arpa printer.home.arpa", "mx home.arpa printer.home.arpa"]);
        assert!(apex.contains("the local domain itself") && apex.contains("RFC 1034 section 3.6.2"), "{apex}");
        assert!(check(&[nas, "mx home.arpa nas.home.arpa"]).contains("RFC 2181 section 10.3"));
        assert!(check(&[nas, "srv _ldap._tcp.home.arpa nas.home.arpa 389"]).contains("RFC 2782"));
        assert!(check(&[nas, "mx home.arpa printer.home.arpa", "srv _ldap._tcp.home.arpa printer.home.arpa 389"]).is_empty());
    }
}
