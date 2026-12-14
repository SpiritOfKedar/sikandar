//! Command-line arguments.

use clap::{Parser, Subcommand};

/// Find and kill the dev servers holding your ports.
#[derive(Debug, Parser)]
#[command(name = "sikandar", version, about, propagate_version = true)]
pub struct Cli {
    /// What to do. Defaults to `ls`.
    #[command(subcommand)]
    pub command: Option<Command>,
}

/// Subcommands.
#[derive(Debug, Subcommand)]
pub enum Command {
    /// List listening ports and the processes that own them.
    #[command(visible_alias = "list")]
    Ls(ListArgs),
    /// Show everything known about the process on a port.
    Info {
        /// Port to inspect.
        port: u16,
        /// Print JSON instead of text.
        #[arg(long)]
        json: bool,
    },
    /// Kill the process (and its children) holding each port.
    Kill {
        /// One or more ports.
        #[arg(required = true, num_args = 1..)]
        ports: Vec<u16>,
        /// Do not ask for confirmation.
        #[arg(short, long)]
        yes: bool,
        /// Kill only the listening process, not its child processes.
        #[arg(long)]
        no_tree: bool,
    },
    /// Re-list ports every two seconds until interrupted.
    Watch(ListArgs),
}

/// Options shared by `ls` and `watch`.
#[derive(Debug, Default, Clone, Copy, clap::Args)]
pub struct ListArgs {
    /// Include system processes and services.
    #[arg(short, long)]
    pub all: bool,
    /// Print JSON instead of a table.
    #[arg(long)]
    pub json: bool,
    /// Include bound UDP sockets.
    #[arg(long)]
    pub udp: bool,
}

#[cfg(test)]
mod tests {
    use super::*;
    use clap::CommandFactory;

    #[test]
    fn cli_definition_is_valid() {
        Cli::command().debug_assert();
    }

    #[test]
    fn kill_accepts_several_ports() -> Result<(), clap::Error> {
        let cli = Cli::try_parse_from(["sikandar", "kill", "3000", "5173", "--yes"])?;
        assert!(matches!(
            cli.command,
            Some(Command::Kill { ref ports, yes: true, no_tree: false }) if ports == &[3000, 5173]
        ));
        Ok(())
    }

    #[test]
    fn no_subcommand_means_ls() -> Result<(), clap::Error> {
        assert!(Cli::try_parse_from(["skd"])?.command.is_none());
        Ok(())
    }
}
