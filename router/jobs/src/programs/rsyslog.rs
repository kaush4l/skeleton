//! rsyslog, the system log's postman: wick's one drop-in that sends a copy
//! of every log line to another computer.
//!
//! In plain words: the router writes a diary (the system log), and it lives
//! on the router. If the router breaks, or someone breaks in and tidies up,
//! the diary is gone. A copy sent as it is written to another computer at
//! home (a NAS, a log server) survives. rsyslog is already installed on the
//! board (8.2312, recorded 2026-12-01); wick writes one small file that
//! tells it where to send the copy.
//!
//! Expert terms: syslog (RFC 5424, the message; RFC 5426, over UDP; RFC
//! 6587, over TCP), rsyslog's `omfwd` forwarding action
//! (`action(type="omfwd" target= port= protocol=)`), with a disk-free
//! in-memory queue (`queue.type="LinkedList"`, bounded by `queue.size`) and
//! endless retries (`action.resumeRetryCount="-1"`), so a log server that is
//! down never stops rsyslog or fills the router's memory. On Ubuntu,
//! journald hands every message to rsyslog, and rsyslog reads
//! `/etc/rsyslog.d/*.conf`. `rsyslogd -N1` checks the whole configuration
//! without starting anything.
//!
//! The file holds one line, built only from a checked [`LogServer`], so
//! nothing typed on a page can become a second action. The root helper
//! refuses an rsyslog file with anything but forwarding in it
//! (`server/src/helper.rs`, `content_problem`): rsyslog can also run
//! programs (`omprog`), and a file written as root must never do that.

use std::fmt;
use std::net::IpAddr;

use serde::{Deserialize, Serialize};
use wick_core::{Allow, Change, Command, Look};

use crate::net::DomainName;
use crate::programs::service_manager::{self, Action};

/// wick's drop-in ("60" sorts after Ubuntu's `50-default.conf`).
pub const DROP_IN: &str = "/etc/rsyslog.d/60-wick-remote.conf";

/// rsyslog's main file: it is there when rsyslog is installed.
pub const MAIN_CONFIG: &str = "/etc/rsyslog.conf";

/// The port syslog uses by default, over UDP (RFC 5426 section 3.3) and,
/// by long practice, over TCP.
pub const SYSLOG_PORT: u16 = 514;

/// How many messages rsyslog keeps while the log server does not answer.
pub const QUEUE_MESSAGES: u32 = 10_000;

pub const READ_MAIN: Allow = Allow::File { path: MAIN_CONFIG };

pub const WRITE_DROP_IN: Change = Change::high(
    Allow::File { path: DROP_IN },
    "sends a copy of every log line to another computer: a wrong address would hand the router's diary to a stranger",
);
pub const CHECK: Change =
    Change::low(Allow::Program { program: "rsyslogd", args: &["-N1"] }, "checks rsyslog's whole configuration and changes nothing");
pub const RESTART: Change = Change::low(
    Allow::Program { program: "systemctl", args: &["restart", "rsyslog.service"] },
    "restarts the system log's postman; lines written meanwhile wait in the journal",
);

pub fn drop_in() -> Look {
    Look::file(DROP_IN)
}

pub fn main_config() -> Look {
    Look::file(MAIN_CONFIG)
}

/// The board's file, for the simulated machine (`simulated.rs` gathers
/// every program's through [`super::RECORDINGS`]). Synthetic: rsyslog is
/// installed on the board (recorded in board-tools.txt, 2026-12-01); its
/// main file, cut to the line wick relies on.
pub const RECORDED: &[super::Recorded] = &[super::Recorded {
    asks: main_config,
    said: "# synthetic: Ubuntu 24.04's /etc/rsyslog.conf, cut to the include line\n$IncludeConfig /etc/rsyslog.d/*.conf\n",
}];

pub fn check() -> Command {
    Command::program("rsyslogd", &["-N1"])
}

pub fn restart() -> Command {
    service_manager::systemd(Action::Restart, "rsyslog.service")
}

/// Where the copy goes: an address or a name, a port, UDP or TCP.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct LogServer {
    host: String,
    port: u16,
    tcp: bool,
}

impl LogServer {
    /// Read `<address or name>[:port]` and the protocol. An IPv6 address
    /// with a port is written in brackets: `[2001:db8::5]:514`.
    pub fn parse(target: &str, tcp: bool) -> Result<LogServer, String> {
        let target = target.trim();
        let (host, port) = split_port(target)?;
        let plain = match host.parse::<IpAddr>() {
            Ok(ip) if ip.is_unspecified() || ip.is_multicast() => return Err(format!("{ip} is not one computer's address.")),
            Ok(ip) => ip.to_string(),
            Err(_) => DomainName::parse(host)
                .map_err(|_| {
                    format!(
                        "\"{}\" is not an address or a name like logs.home.arpa.",
                        wick_core::plan::shown(host, wick_core::plan::ECHO_MOST)
                    )
                })?
                .as_str()
                .to_string(),
        };
        Ok(LogServer { host: plain, port, tcp })
    }

    pub fn protocol(&self) -> &'static str {
        if self.tcp {
            "tcp"
        } else {
            "udp"
        }
    }

    /// `192.0.2.10:514`, as the form shows it.
    pub fn target(&self) -> String {
        if self.host.contains(':') {
            format!("[{}]:{}", self.host, self.port)
        } else {
            format!("{}:{}", self.host, self.port)
        }
    }

    pub fn is_tcp(&self) -> bool {
        self.tcp
    }
}

fn split_port(target: &str) -> Result<(&str, u16), String> {
    let (host, port) = if let Some(rest) = target.strip_prefix('[') {
        let (host, after) = rest.split_once(']').ok_or("An IPv6 address with a port is written [2001:db8::5]:514.")?;
        (host, after.strip_prefix(':'))
    } else if target.matches(':').count() == 1 {
        let (host, port) = target.split_once(':').unwrap_or((target, ""));
        (host, Some(port))
    } else {
        (target, None)
    };
    let port = match port {
        None => SYSLOG_PORT,
        Some(text) => crate::net::parse_port(text)?,
    };
    Ok((host, port))
}

/// `udp 192.0.2.10:514`: one word for the protocol, then the target.
impl fmt::Display for LogServer {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} {}", self.protocol(), self.target())
    }
}

impl TryFrom<String> for LogServer {
    type Error = String;
    fn try_from(text: String) -> Result<LogServer, String> {
        let (protocol, target) = text.split_once(' ').ok_or("A log server is written \"udp 192.0.2.10:514\".")?;
        match protocol {
            "udp" => LogServer::parse(target, false),
            "tcp" => LogServer::parse(target, true),
            _ => Err(format!("\"{protocol}\" is not udp or tcp.")),
        }
    }
}

impl From<LogServer> for String {
    fn from(server: LogServer) -> String {
        server.to_string()
    }
}

/// The drop-in for one log server. Every value is checked.
pub fn drop_in_text(server: &LogServer) -> String {
    format!(
        "# Written by wick-router (system): a copy of every log line to {server}. wickd rewrites it; change it on the System page.\n\
         *.* action(type=\"omfwd\" target=\"{}\" port=\"{}\" protocol=\"{}\" action.resumeRetryCount=\"-1\" queue.type=\"LinkedList\" queue.size=\"{QUEUE_MESSAGES}\")\n",
        server.host,
        server.port,
        server.protocol()
    )
}

/// The log server wick's drop-in names, read back.
pub fn parse_drop_in(text: &str) -> Option<LogServer> {
    let line = text.lines().find(|l| l.starts_with("*.* action(type=\"omfwd\""))?;
    let value = |key: &str| line.split(&format!(" {key}=\"")).nth(1).and_then(|rest| rest.split('"').next());
    let (host, port, protocol) = (value("target")?, value("port")?, value("protocol")?);
    let target = if host.contains(':') { format!("[{host}]:{port}") } else { format!("{host}:{port}") };
    LogServer::parse(&target, protocol == "tcp").ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_log_server_is_an_address_or_a_name_with_an_optional_port() {
        assert_eq!(LogServer::parse("192.0.2.10", false).map(|s| s.to_string()), Ok("udp 192.0.2.10:514".into()));
        assert_eq!(LogServer::parse("logs.home.arpa:6514", true).map(|s| s.to_string()), Ok("tcp logs.home.arpa:6514".into()));
        assert_eq!(LogServer::parse("[2001:db8::5]:601", true).map(|s| s.target()), Ok("[2001:db8::5]:601".into()));
        assert_eq!(LogServer::parse("2001:db8::5", false).map(|s| s.target()), Ok("[2001:db8::5]:514".into()));
        for bad in ["0.0.0.0", "224.0.0.1", "x\" protocol=\"tcp", "a b", "192.0.2.10:0", "192.0.2.10:70000", ""] {
            assert!(LogServer::parse(bad, false).is_err(), "{bad}");
        }
    }

    #[test]
    fn the_drop_in_is_one_forwarding_line_and_reads_back() {
        let server = LogServer::parse("192.0.2.10", true).unwrap_or_else(|e| panic!("{e}"));
        let text = drop_in_text(&server);
        assert_eq!(text.lines().filter(|l| !l.starts_with('#')).count(), 1);
        assert!(text.contains("target=\"192.0.2.10\" port=\"514\" protocol=\"tcp\""));
        assert!(text.contains("queue.type=\"LinkedList\" queue.size=\"10000\""));
        assert_eq!(parse_drop_in(&text), Some(server));
        let v6 = LogServer::parse("[2001:db8::5]:514", false).unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(parse_drop_in(&drop_in_text(&v6)), Some(v6));
    }
}
