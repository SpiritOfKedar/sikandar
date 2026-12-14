//! Core of Sikandar: find which processes listen on local ports, work out what
//! they are and which project they belong to, and kill them (with their whole
//! process tree) safely.
//!
//! ```no_run
//! # fn main() -> sikandar_core::Result<()> {
//! for entry in sikandar_core::scan(&sikandar_core::ScanOptions::default())? {
//!     println!(":{} {} {}", entry.port, entry.kind.label(), entry.process_name);
//! }
//! # Ok(())
//! # }
//! ```

pub mod error;
pub mod fingerprint;
pub mod format;
pub mod model;
pub mod project;
pub mod scanner;

mod killer;
mod platform;
mod process;

pub use error::{Error, Result};
pub use fingerprint::Kind;
pub use killer::KillOptions;
pub use model::{EntryKey, FailedKill, KillReport, KilledProcess, PortEntry, Protocol, TreeNode};
pub use platform::is_elevated;
pub use project::{Manifest, Project};

use process::ProcessTable;

/// What [`scan`] returns.
#[derive(Debug, Clone, Copy, Default)]
pub struct ScanOptions {
    /// Include OS and system-service listeners (hidden by default).
    pub include_system: bool,
    /// Include bound UDP sockets as well as listening TCP sockets.
    pub include_udp: bool,
}

/// A reusable scanner. Keeps a process table between scans so that CPU usage
/// can be measured and per-process facts (command line, project, kind) are
/// computed only once per process instance.
pub struct Scanner {
    table: ProcessTable,
}

impl Scanner {
    /// Creates a scanner.
    pub fn new() -> Result<Self> {
        Ok(Self {
            table: ProcessTable::new()?,
        })
    }

    /// Lists listening ports with their owning processes, sorted by port.
    pub fn scan(&mut self, opts: &ScanOptions) -> Result<Vec<PortEntry>> {
        let listeners = scanner::list_listeners(opts.include_udp)?;
        self.table.refresh();
        let mut entries = self.table.enrich(listeners);
        entries.retain(|e| opts.include_system || !e.is_system);
        Ok(entries)
    }

    /// Kills the process `pid`, verifying it is still the instance that started
    /// at `expected_start_time`. See [`KillOptions`].
    pub fn kill(
        &mut self,
        pid: u32,
        expected_start_time: u64,
        opts: KillOptions,
    ) -> Result<KillReport> {
        killer::kill_tree(&mut self.table, pid, expected_start_time, opts)
    }

    /// The process tree around `pid`: ancestors, the process, and descendants.
    pub fn process_tree(&mut self, pid: u32) -> Vec<TreeNode> {
        self.table.refresh();
        self.table.tree(pid)
    }
}

/// One-shot scan. Prefer [`Scanner`] when scanning repeatedly.
pub fn scan(opts: &ScanOptions) -> Result<Vec<PortEntry>> {
    Scanner::new()?.scan(opts)
}

/// One-shot kill. See [`Scanner::kill`].
pub fn kill(pid: u32, expected_start_time: u64, opts: KillOptions) -> Result<KillReport> {
    Scanner::new()?.kill(pid, expected_start_time, opts)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scan_hides_system_by_default() -> Result<()> {
        let mut scanner = Scanner::new()?;
        let visible = scanner.scan(&ScanOptions::default())?;
        assert!(visible.iter().all(|e| !e.is_system));
        let all = scanner.scan(&ScanOptions {
            include_system: true,
            include_udp: false,
        })?;
        assert!(all.len() >= visible.len());
        Ok(())
    }

    #[test]
    fn scan_sees_and_classifies_own_listener() -> Result<()> {
        let listener =
            std::net::TcpListener::bind("127.0.0.1:0").map_err(netstat2::error::Error::from)?;
        let port = listener
            .local_addr()
            .map_err(netstat2::error::Error::from)?
            .port();
        let entries = scan(&ScanOptions::default())?;
        let entry = entries.iter().find(|e| e.port == port);
        assert!(entry.is_some_and(|e| e.pid == std::process::id() && e.start_time > 0));
        Ok(())
    }
}
