//! The command line: what `wickd` was asked to do.
//!
//! ```text
//! wickd [--settings DIR] [--listen ADDR:PORT]... [--machine linux|simulated]
//!       [--mode observe|apply] [--dev]
//! wickd password [--settings DIR]     set the admin password (asked, not echoed)
//! wickd token [--settings DIR] [--name NAME] [--scope read|plan|apply]
//!                                     make a new named MCP token (shown once)
//! wickd --help
//! ```
//!
//! Plain `std::env::args`, no parsing library: the list is short. Anything
//! unknown is an error with a sentence, never ignored. `--dev` skips the
//! login and the MCP token, so it is refused with the real machine.

use std::path::PathBuf;

/// Which machine to drive.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MachineKind {
    Linux,
    Simulated,
}

/// What to do.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Command {
    Serve(Serve),
    Password { settings: Option<PathBuf> },
    Token { settings: Option<PathBuf>, scope: String, name: String },
    Help,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Serve {
    pub settings: Option<PathBuf>,
    pub listen: Vec<String>,
    pub machine: MachineKind,
    pub mode: Option<String>,
    pub dev: bool,
}

pub const HELP: &str = "\
wickd: router software you can read.

  wickd [--settings DIR] [--listen ADDR:PORT]... [--machine linux|simulated]
        [--mode observe|apply] [--dev]
      Serve the pages, the JSON API and the MCP endpoint.
      --settings  the settings folder (default /etc/wick; with the simulated
                  machine, a folder in the system's temporary folder)
      --listen    an address to listen on; repeat for more. Only loopback,
                  private addresses on the home network's interfaces and
                  Tailscale's are allowed (default 127.0.0.1:8088)
      --machine   linux drives this computer; simulated answers from outputs
                  recorded on the router board (default linux)
      --mode      observe (look and plan only) or apply (overrides wickd.json)
      --dev       no login and no MCP token: only with --machine simulated

  wickd password [--settings DIR]
      Set the admin password (at least 15 characters). It is asked twice and
      not shown; only its Argon2id hash is stored, in wickd.json.

  wickd token [--settings DIR] [--name NAME] [--scope read|plan|apply]
      Make a new named MCP token, show it once, and store only its hash
      (mcp_tokens in wickd.json). The name defaults to \"agent\"; the scope
      is read (look only) unless you say plan or apply. The Admin access
      page lists, makes and revokes tokens too.
";

/// Read the arguments (without the program name).
pub fn parse(args: &[String]) -> Result<Command, String> {
    let mut words = args.iter().peekable();
    let sub = match words.peek().map(|w| w.as_str()) {
        Some("password") | Some("token") => words.next().cloned(),
        Some("--help") | Some("-h") | Some("help") => return Ok(Command::Help),
        _ => None,
    };
    let mut serve = Serve { settings: None, listen: Vec::new(), machine: MachineKind::Linux, mode: None, dev: false };
    let mut scope = "read".to_string();
    let mut name = "agent".to_string();
    while let Some(word) = words.next() {
        let mut value = |name: &str| words.next().cloned().ok_or_else(|| format!("{name} needs a value after it."));
        match word.as_str() {
            "--settings" => serve.settings = Some(PathBuf::from(value("--settings")?)),
            "--listen" if sub.is_none() => serve.listen.push(value("--listen")?),
            "--machine" if sub.is_none() => {
                serve.machine = match value("--machine")?.as_str() {
                    "linux" => MachineKind::Linux,
                    "simulated" => MachineKind::Simulated,
                    other => return Err(format!("--machine is linux or simulated, not \"{other}\".")),
                }
            }
            "--mode" if sub.is_none() => {
                let mode = value("--mode")?;
                if mode != "observe" && mode != "apply" {
                    return Err(format!("--mode is observe or apply, not \"{mode}\"."));
                }
                serve.mode = Some(mode);
            }
            "--dev" if sub.is_none() => serve.dev = true,
            "--scope" if sub.as_deref() == Some("token") => {
                scope = value("--scope")?;
                if !["read", "plan", "apply"].contains(&scope.as_str()) {
                    return Err(format!("--scope is read, plan or apply, not \"{scope}\"."));
                }
            }
            "--name" if sub.as_deref() == Some("token") => name = value("--name")?,
            other => return Err(format!("I do not know \"{other}\". Try wickd --help.")),
        }
    }
    if serve.dev && serve.machine != MachineKind::Simulated {
        return Err("--dev switches off the login, so it only works with --machine simulated.".into());
    }
    Ok(match sub.as_deref() {
        Some("password") => Command::Password { settings: serve.settings },
        Some("token") => Command::Token { settings: serve.settings, scope, name },
        _ => Command::Serve(serve),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn words(line: &str) -> Vec<String> {
        line.split_whitespace().map(String::from).collect()
    }

    #[test]
    fn serving_reads_every_flag() {
        let parsed = parse(&words("--machine simulated --dev --listen 127.0.0.1:8199 --listen 10.77.0.1:8088 --mode apply"));
        let Ok(Command::Serve(serve)) = parsed else { panic!("{parsed:?}") };
        assert_eq!(serve.machine, MachineKind::Simulated);
        assert!(serve.dev);
        assert_eq!(serve.listen, ["127.0.0.1:8199", "10.77.0.1:8088"]);
        assert_eq!(serve.mode.as_deref(), Some("apply"));
    }

    #[test]
    fn dev_without_the_simulated_machine_is_refused() {
        assert!(parse(&words("--dev")).is_err_and(|e| e.contains("only works with --machine simulated")));
    }

    #[test]
    fn unknown_words_are_errors() {
        assert!(parse(&words("--listne 127.0.0.1:1")).is_err());
        assert!(parse(&words("password --listen 127.0.0.1:1")).is_err());
    }

    #[test]
    fn subcommands_take_their_own_flags() {
        assert_eq!(parse(&words("password --settings /etc/wick")), Ok(Command::Password { settings: Some("/etc/wick".into()) }));
        assert_eq!(parse(&words("token --scope plan")), Ok(Command::Token { settings: None, scope: "plan".into(), name: "agent".into() }));
        assert_eq!(
            parse(&words("token")),
            Ok(Command::Token { settings: None, scope: "read".into(), name: "agent".into() }),
            "least power by default"
        );
        assert_eq!(
            parse(&words("token --name desk-agent --scope apply")),
            Ok(Command::Token { settings: None, scope: "apply".into(), name: "desk-agent".into() })
        );
    }
}
