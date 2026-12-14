//! Error type for the core library.

/// Errors returned by `sikandar-core`.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    /// The OS socket tables could not be read.
    #[error("failed to read socket tables: {0}")]
    Sockets(#[from] netstat2::error::Error),

    /// The process table could not be read.
    #[error("failed to read process table: {0}")]
    Processes(#[from] sysinfo::Error),

    /// The process no longer exists.
    #[error("process {pid} is no longer running")]
    ProcessGone {
        /// Process id.
        pid: u32,
    },

    /// The PID now belongs to a different process than the one requested.
    #[error("process {pid} was restarted or its PID was reused; refusing to kill")]
    PidReused {
        /// Process id.
        pid: u32,
    },

    /// Terminating the process requires elevation.
    #[error("access denied to process {pid} ({name}); run as administrator")]
    AccessDenied {
        /// Process id.
        pid: u32,
        /// Executable name.
        name: String,
    },

    /// The process is Docker's engine, which serves every container.
    #[error(
        "process {pid} ({name}) is Docker's engine; stopping it would stop every container. \
         Stop the container, or quit Docker Desktop"
    )]
    DockerEngine {
        /// Process id.
        pid: u32,
        /// Executable name.
        name: String,
    },

    /// `docker stop` failed.
    #[error("could not stop container {container}: {reason}")]
    Docker {
        /// Container name.
        container: String,
        /// What Docker reported.
        reason: String,
    },

    /// Terminating the process failed for another reason.
    #[error("failed to terminate process {pid} ({name}): {reason}")]
    Kill {
        /// Process id.
        pid: u32,
        /// Executable name.
        name: String,
        /// OS-provided reason.
        reason: String,
    },
}

impl Error {
    /// True when the error means the caller lacks privileges.
    pub fn is_access_denied(&self) -> bool {
        matches!(self, Self::AccessDenied { .. })
    }
}

/// Convenience alias for `Result<T, sikandar_core::Error>`.
pub type Result<T, E = Error> = std::result::Result<T, E>;
