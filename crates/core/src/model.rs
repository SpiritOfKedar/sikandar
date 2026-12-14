//! Plain data types shared by the scanner, the CLI and the tray app.

use std::net::IpAddr;
use std::path::PathBuf;

use serde::Serialize;

use crate::docker::Container;
use crate::fingerprint::Kind;
use crate::project::Project;

/// Transport protocol of a socket.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Protocol {
    /// A listening TCP socket.
    Tcp,
    /// A bound UDP socket.
    Udp,
}

impl Protocol {
    /// Lower-case protocol name, e.g. `"tcp"`.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Tcp => "tcp",
            Self::Udp => "udp",
        }
    }
}

/// One `(port, protocol, pid)` triple as reported by the OS socket tables, with
/// all local addresses (IPv4 and IPv6) the process bound for that port merged.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RawListener {
    /// Local port.
    pub port: u16,
    /// Socket protocol.
    pub protocol: Protocol,
    /// Every local address bound for this port by this process, sorted.
    pub addresses: Vec<IpAddr>,
    /// Owning process id.
    pub pid: u32,
}

/// A listening port enriched with everything known about its owning process.
#[derive(Debug, Clone, Serialize)]
pub struct PortEntry {
    /// Local port.
    pub port: u16,
    /// Socket protocol.
    pub protocol: Protocol,
    /// Local addresses the port is bound on (IPv4 and IPv6 merged).
    pub addresses: Vec<IpAddr>,
    /// Owning process id.
    pub pid: u32,
    /// Process start time in seconds since the Unix epoch. Together with `pid`
    /// this identifies a process instance across PID reuse.
    pub start_time: u64,
    /// Executable file name, e.g. `node.exe`.
    pub process_name: String,
    /// Full path of the executable, when readable.
    pub exe: Option<PathBuf>,
    /// Command line arguments, including `argv[0]`. Empty when unreadable.
    pub cmdline: Vec<String>,
    /// Working directory, when readable.
    pub cwd: Option<PathBuf>,
    /// What kind of server this looks like.
    pub kind: Kind,
    /// The project the process was started from, if one could be found.
    pub project: Option<Project>,
    /// The Docker container that published this port, when Docker's backend
    /// holds it on the container's behalf.
    pub container: Option<Container>,
    /// Whether this belongs to the OS or a system service.
    pub is_system: bool,
    /// Whether terminating the process requires an elevated token.
    pub needs_elevation: bool,
    /// Resident memory in bytes.
    pub memory_bytes: u64,
    /// CPU usage in percent of total machine capacity (0–100).
    pub cpu_percent: f32,
}

impl PortEntry {
    /// Stable identity of this row across refreshes.
    pub fn key(&self) -> EntryKey {
        EntryKey {
            pid: self.pid,
            start_time: self.start_time,
            port: self.port,
            protocol: self.protocol,
        }
    }

    /// Seconds the owning process has been running, relative to `now` (Unix
    /// seconds). `None` when the start time could not be read (protected processes).
    pub fn uptime_secs(&self, now: u64) -> Option<u64> {
        (self.start_time > 0).then(|| now.saturating_sub(self.start_time))
    }

    /// The command line joined with spaces, for display and matching.
    pub fn cmdline_string(&self) -> String {
        self.cmdline.join(" ")
    }

    /// `http://localhost:<port>`.
    pub fn local_url(&self) -> String {
        format!("http://localhost:{}", self.port)
    }
}

/// Identity of a [`PortEntry`] that survives refreshes and PID reuse.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct EntryKey {
    /// Process id.
    pub pid: u32,
    /// Process start time (Unix seconds).
    pub start_time: u64,
    /// Local port.
    pub port: u16,
    /// Socket protocol.
    pub protocol: Protocol,
}

/// A process that was terminated as part of a kill.
#[derive(Debug, Clone, Serialize)]
pub struct KilledProcess {
    /// Process id.
    pub pid: u32,
    /// Executable name.
    pub name: String,
}

/// A process in the tree that could not be terminated.
#[derive(Debug, Clone, Serialize)]
pub struct FailedKill {
    /// Process id.
    pub pid: u32,
    /// Executable name.
    pub name: String,
    /// True when the failure was an access-denied error.
    pub access_denied: bool,
    /// Human-readable reason.
    pub reason: String,
}

/// Outcome of [`crate::kill`].
#[derive(Debug, Clone, Serialize)]
pub struct KillReport {
    /// The process the kill was requested for.
    pub root_pid: u32,
    /// Processes terminated, leaves first, root last.
    pub killed: Vec<KilledProcess>,
    /// Descendants that could not be terminated (the root never appears here:
    /// a root failure is returned as an error instead).
    pub failed: Vec<FailedKill>,
    /// The container that was stopped instead of killing processes, if any.
    pub container: Option<Container>,
    /// Ports held by the tree before the kill that are now free.
    pub ports_released: Vec<u16>,
    /// Ports held by the tree before the kill that are still bound.
    pub ports_still_open: Vec<u16>,
}

impl KillReport {
    /// True when every process was terminated and every port released.
    pub fn is_clean(&self) -> bool {
        self.failed.is_empty() && self.ports_still_open.is_empty()
    }
}

/// One line of a process tree, used by `sikandar info`.
#[derive(Debug, Clone, Serialize)]
pub struct TreeNode {
    /// Process id.
    pub pid: u32,
    /// Executable name.
    pub name: String,
    /// Depth relative to the root of the printed tree (0 = topmost ancestor shown).
    pub depth: usize,
    /// True for the process the tree was requested for.
    pub is_target: bool,
}
