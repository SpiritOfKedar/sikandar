//! Background thread that owns the [`Scanner`]: scans on a timer (fast while
//! the panel is visible, slow while hidden) and executes kills. The UI talks to
//! it through channels and never blocks.

use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::thread;
use std::time::Duration;

use sikandar_core::{EntryKey, Error, KillOptions, KillReport, PortEntry, ScanOptions, Scanner};

/// Refresh interval while the panel is visible.
const VISIBLE_INTERVAL: Duration = Duration::from_secs(2);
/// Refresh interval while hidden (keeps the tray tooltip count current).
const HIDDEN_INTERVAL: Duration = Duration::from_secs(10);

/// A request to the worker.
#[derive(Debug)]
pub enum Command {
    /// Scan now.
    Refresh,
    /// The panel was shown or hidden; adjusts the refresh interval. Showing
    /// also triggers an immediate scan.
    SetVisible(bool),
    /// Include or hide system processes; triggers a scan.
    SetIncludeSystem(bool),
    /// Stop what serves this row: its container, or its process tree.
    Kill(Box<PortEntry>),
}

/// A result from the worker.
#[derive(Debug)]
pub enum Update {
    /// A completed scan.
    Scanned(Result<Vec<PortEntry>, String>),
    /// A completed kill.
    Killed {
        /// The row that was killed.
        key: EntryKey,
        /// The outcome.
        result: Result<KillReport, KillFailure>,
    },
}

/// Why a kill failed, reduced to what the UI shows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum KillFailure {
    /// Elevation is required.
    AccessDenied,
    /// The row is Docker's engine itself, which is never killed.
    DockerEngine,
    /// The process exited or was replaced already.
    Gone,
    /// Anything else, with a short message.
    Other(String),
}

impl From<Error> for KillFailure {
    fn from(err: Error) -> Self {
        match err {
            Error::AccessDenied { .. } => Self::AccessDenied,
            Error::DockerEngine { .. } => Self::DockerEngine,
            Error::Docker { reason, .. } => Self::Other(reason),
            Error::ProcessGone { .. } | Error::PidReused { .. } => Self::Gone,
            other => Self::Other(other.to_string()),
        }
    }
}

/// Handle to the worker thread.
pub struct Worker {
    commands: Sender<Command>,
    updates: Receiver<Update>,
}

impl Worker {
    /// Spawns the worker. `notify` is called after every update is queued, so
    /// the UI can wake up (it must be cheap and thread-safe).
    pub fn spawn(notify: impl Fn() + Send + 'static) -> std::io::Result<Self> {
        let (commands, command_rx) = mpsc::channel();
        let (update_tx, updates) = mpsc::channel();
        thread::Builder::new()
            .name("sikandar-worker".into())
            .spawn(move || run(&command_rx, &update_tx, &notify))?;
        Ok(Self { commands, updates })
    }

    /// Sends a command. Silently ignored if the worker has stopped.
    pub fn send(&self, command: Command) {
        let _ = self.commands.send(command);
    }

    /// Drains all pending updates without blocking.
    pub fn poll(&self) -> impl Iterator<Item = Update> + '_ {
        self.updates.try_iter()
    }
}

fn run(commands: &Receiver<Command>, updates: &Sender<Update>, notify: &dyn Fn()) {
    let mut scanner = match Scanner::new() {
        Ok(s) => s,
        Err(err) => {
            let _ = updates.send(Update::Scanned(Err(err.to_string())));
            notify();
            return;
        }
    };
    let mut opts = ScanOptions::default();
    let mut visible = false;
    let send = |update: Update| {
        let ok = updates.send(update).is_ok();
        notify();
        ok
    };

    loop {
        let interval = if visible {
            VISIBLE_INTERVAL
        } else {
            HIDDEN_INTERVAL
        };
        let scan_now = match commands.recv_timeout(interval) {
            Err(RecvTimeoutError::Disconnected) => return,
            Err(RecvTimeoutError::Timeout) | Ok(Command::Refresh) => true,
            Ok(Command::SetVisible(v)) => {
                visible = v;
                v
            }
            Ok(Command::SetIncludeSystem(include)) => {
                opts.include_system = include;
                true
            }
            Ok(Command::Kill(entry)) => {
                let key = entry.key();
                let result = scanner
                    .kill_entry(&entry, KillOptions::default())
                    .map_err(KillFailure::from);
                if !send(Update::Killed { key, result }) {
                    return;
                }
                true
            }
        };
        if scan_now
            && !send(Update::Scanned(
                scanner.scan(&opts).map_err(|e| e.to_string()),
            ))
        {
            return;
        }
    }
}
