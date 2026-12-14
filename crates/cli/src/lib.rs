//! Sikandar command-line interface, shared by the `sikandar` and `skd` binaries.

mod args;
mod info;
mod kill;
mod ls;
mod style;

use std::process::ExitCode;

use clap::Parser;
use sikandar_core::PortEntry;

use args::{Cli, Command};
use style::{Stream, Style};

/// Result of a command, mapped to the process exit code.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Outcome {
    /// Exit 0.
    Ok,
    /// Exit 1: any other failure.
    Error,
    /// Exit 2: nothing is listening on a requested port.
    NotFound,
    /// Exit 3: the operation requires elevation.
    AccessDenied,
}

impl Outcome {
    /// Keeps the first failure.
    pub(crate) fn or(self, next: Outcome) -> Outcome {
        if self == Outcome::Ok {
            next
        } else {
            self
        }
    }

    fn exit_code(self) -> ExitCode {
        ExitCode::from(match self {
            Outcome::Ok => 0,
            Outcome::Error => 1,
            Outcome::NotFound => 2,
            Outcome::AccessDenied => 3,
        })
    }
}

/// Entries bound to `port`, TCP first.
pub(crate) fn find_port(entries: &[PortEntry], port: u16) -> Vec<&PortEntry> {
    let mut found: Vec<&PortEntry> = entries.iter().filter(|e| e.port == port).collect();
    found.sort_by_key(|e| (e.protocol, e.pid));
    found
}

/// Reports that nothing is bound to `port`.
pub(crate) fn not_listening(port: u16) -> Outcome {
    let style = Style::detect(Stream::Stderr);
    eprintln!("{} nothing is listening on :{port}", style.error("error:"));
    Outcome::NotFound
}

/// Parses arguments, runs the command and returns the exit code.
pub fn run() -> ExitCode {
    let cli = Cli::parse();
    let result = match cli.command {
        None => ls::run(Default::default()),
        Some(Command::Ls(args)) => ls::run(args),
        Some(Command::Watch(args)) => ls::watch(args),
        Some(Command::Info { port, json }) => info::run(port, json),
        Some(Command::Kill {
            ports,
            yes,
            no_tree,
        }) => kill::run(&ports, yes, no_tree),
    };
    match result {
        Ok(outcome) => outcome.exit_code(),
        Err(error) => {
            let style = Style::detect(Stream::Stderr);
            eprintln!("{} {error:#}", style.error("error:"));
            let denied = error
                .downcast_ref::<sikandar_core::Error>()
                .is_some_and(sikandar_core::Error::is_access_denied);
            if denied {
                Outcome::AccessDenied
            } else {
                Outcome::Error
            }
            .exit_code()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn first_failure_wins() {
        assert_eq!(Outcome::Ok.or(Outcome::NotFound), Outcome::NotFound);
        assert_eq!(
            Outcome::AccessDenied.or(Outcome::NotFound),
            Outcome::AccessDenied
        );
        assert_eq!(Outcome::Ok.or(Outcome::Ok), Outcome::Ok);
    }
}
