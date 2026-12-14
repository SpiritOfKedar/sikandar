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

pub mod docker;
pub mod error;
pub mod fingerprint;
pub mod format;
pub mod model;
pub mod project;
pub mod scanner;

mod killer;
mod platform;
mod process;

pub use docker::Container;
pub use error::{Error, Result};
pub use fingerprint::Kind;
pub use killer::KillOptions;
pub use model::{EntryKey, FailedKill, KillReport, KilledProcess, PortEntry, Protocol, TreeNode};
pub use platform::is_elevated;
pub use project::{Manifest, Project};

use std::time::{Duration, Instant};

use process::ProcessTable;

/// How long a `docker ps` answer is reused before asking again.
const DOCKER_TTL: Duration = Duration::from_secs(5);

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
    /// The last `docker ps` answer and when it was taken.
    docker: Option<(Instant, Option<docker::PublishedPorts>)>,
}

impl Scanner {
    /// Creates a scanner.
    pub fn new() -> Result<Self> {
        Ok(Self {
            table: ProcessTable::new()?,
            docker: None,
        })
    }

    /// Lists listening ports with their owning processes, sorted by port.
    pub fn scan(&mut self, opts: &ScanOptions) -> Result<Vec<PortEntry>> {
        let listeners = scanner::list_listeners(opts.include_udp)?;
        self.table.refresh();
        let mut entries = self.table.enrich(listeners);
        self.attach_containers(&mut entries);
        entries.retain(|e| opts.include_system || !e.is_system);
        Ok(entries)
    }

    /// Names the container behind each port that Docker (or the WSL relay it
    /// uses) holds. Docker is only asked when such a port exists, at most once
    /// per [`DOCKER_TTL`].
    fn attach_containers(&mut self, entries: &mut Vec<PortEntry>) {
        let held_by_docker = |e: &PortEntry| matches!(e.kind, Kind::Docker | Kind::Wsl);
        if !entries.iter().any(held_by_docker) {
            return;
        }
        let fresh = self
            .docker
            .as_ref()
            .is_some_and(|(at, _)| at.elapsed() < DOCKER_TTL);
        if !fresh {
            self.docker = Some((Instant::now(), docker::published_ports()));
        }
        let Some((_, Some(published))) = &self.docker else {
            return;
        };
        for entry in entries.iter_mut().filter(|e| held_by_docker(e)) {
            if let Some(container) = published.get(&(entry.port, entry.protocol)) {
                entry.container = Some(container.clone());
                // `docker stop` needs no elevation, whoever owns the backend.
                entry.needs_elevation = false;
                entry.is_system = false;
            }
        }
        merge_relay_rows(entries);
    }

    /// Stops whatever serves `entry`: its container with `docker stop` when
    /// Docker published the port, otherwise the process (tree) behind it, as
    /// [`Scanner::kill`] does. Docker's own engine is never killed.
    pub fn kill_entry(&mut self, entry: &PortEntry, opts: KillOptions) -> Result<KillReport> {
        match &entry.container {
            Some(container) => {
                let report = killer::stop_container(entry, container);
                // The container list changed; ask Docker again on the next scan.
                self.docker = None;
                report
            }
            None => self.kill(entry.pid, entry.start_time, opts),
        }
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

/// Docker Desktop publishes a container port twice: through its backend (all
/// interfaces) and through the WSL relay (`::1`). Both rows are the same
/// container, so the relay row is folded into the backend row.
fn merge_relay_rows(entries: &mut Vec<PortEntry>) {
    let is_relay = |e: &PortEntry| e.kind == Kind::Wsl && e.container.is_some();
    let relayed: Vec<(u16, Protocol, Vec<std::net::IpAddr>)> = entries
        .iter()
        .filter(|e| is_relay(e))
        .map(|e| (e.port, e.protocol, e.addresses.clone()))
        .collect();
    let mut merged = std::collections::HashSet::new();
    for (port, protocol, addresses) in relayed {
        let backend = entries.iter_mut().find(|e| {
            e.kind == Kind::Docker
                && e.container.is_some()
                && e.port == port
                && e.protocol == protocol
        });
        if let Some(backend) = backend {
            for address in addresses {
                if !backend.addresses.contains(&address) {
                    backend.addresses.push(address);
                }
            }
            backend.addresses.sort();
            merged.insert((port, protocol));
        }
    }
    entries.retain(|e| !(is_relay(e) && merged.contains(&(e.port, e.protocol))));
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

    fn docker_row(kind: Kind, pid: u32, address: std::net::IpAddr) -> PortEntry {
        PortEntry {
            port: 5432,
            protocol: Protocol::Tcp,
            addresses: vec![address],
            pid,
            start_time: 1,
            process_name: String::new(),
            exe: None,
            cmdline: Vec::new(),
            cwd: None,
            kind,
            project: None,
            container: Some(Container {
                id: "abc".to_owned(),
                name: "db".to_owned(),
                image: "postgres".to_owned(),
            }),
            is_system: false,
            needs_elevation: false,
            memory_bytes: 0,
            cpu_percent: 0.0,
        }
    }

    #[test]
    fn relay_rows_fold_into_the_docker_backend_row() {
        use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};
        let any = IpAddr::V4(Ipv4Addr::UNSPECIFIED);
        let loopback = IpAddr::V6(Ipv6Addr::LOCALHOST);
        let mut entries = vec![
            docker_row(Kind::Docker, 10, any),
            docker_row(Kind::Wsl, 20, loopback),
        ];
        merge_relay_rows(&mut entries);
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].pid, 10);
        assert_eq!(entries[0].addresses, vec![any, loopback]);

        // A relay row with no backend row is kept: it is the only way in.
        let mut alone = vec![docker_row(Kind::Wsl, 20, loopback)];
        merge_relay_rows(&mut alone);
        assert_eq!(alone.len(), 1);
    }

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
