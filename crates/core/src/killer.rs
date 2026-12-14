//! Terminates a process (and optionally its whole tree) safely.

use std::collections::HashSet;
use std::thread;
use std::time::{Duration, Instant};

use crate::docker::{self, Container};
use crate::error::{Error, Result};
use crate::fingerprint::{self, Kind, ProcessFacts};
use crate::model::{FailedKill, KillReport, KilledProcess, PortEntry};
use crate::platform::{self, TerminateError};
use crate::process::ProcessTable;
use crate::scanner;

/// How long to wait for the OS to release the ports of killed processes.
const RELEASE_TIMEOUT: Duration = Duration::from_millis(2_000);
const RELEASE_POLL: Duration = Duration::from_millis(100);

/// Options for [`crate::kill`].
#[derive(Debug, Clone, Copy)]
pub struct KillOptions {
    /// Terminate every descendant before the process itself.
    pub tree: bool,
}

impl Default for KillOptions {
    fn default() -> Self {
        Self { tree: true }
    }
}

/// Kills `pid` (and, with `opts.tree`, its descendants leaves-first).
///
/// `expected_start_time` guards against PID reuse: if the PID now belongs to a
/// process started at a different time, nothing is killed and
/// [`Error::PidReused`] is returned. If the root itself cannot be terminated
/// (for example [`Error::AccessDenied`]), the call fails before any descendant
/// is touched.
pub(crate) fn kill_tree(
    table: &mut ProcessTable,
    pid: u32,
    expected_start_time: u64,
    opts: KillOptions,
) -> Result<KillReport> {
    table.refresh();
    match table.start_time(pid) {
        None => return Err(Error::ProcessGone { pid }),
        Some(t) if t != expected_start_time => return Err(Error::PidReused { pid }),
        Some(_) => {}
    }
    let root_name = table.name(pid);
    // Killing Docker's engine would take every container down with it.
    let facts = ProcessFacts {
        pid,
        name: &root_name,
        cmdline: "",
    };
    if fingerprint::classify(&facts) == Kind::Docker {
        return Err(Error::DockerEngine {
            pid,
            name: root_name,
        });
    }
    if !platform::can_terminate(pid) {
        return Err(Error::AccessDenied {
            pid,
            name: root_name,
        });
    }

    let descendants = if opts.tree {
        table.descendants_post_order(pid)
    } else {
        Vec::new()
    };
    let targets: HashSet<u32> = descendants.iter().copied().chain([pid]).collect();
    let ports_before = held_ports(&targets);

    let mut report = KillReport {
        root_pid: pid,
        killed: Vec::new(),
        container: None,
        failed: Vec::new(),
        ports_released: Vec::new(),
        ports_still_open: Vec::new(),
    };
    for child in descendants {
        let name = table.name(child);
        match platform::terminate(child) {
            Ok(()) | Err(TerminateError::Gone) => {
                report.killed.push(KilledProcess { pid: child, name })
            }
            Err(err) => report.failed.push(FailedKill {
                pid: child,
                name,
                access_denied: err == TerminateError::AccessDenied,
                reason: describe(&err),
            }),
        }
    }
    match platform::terminate(pid) {
        Ok(()) | Err(TerminateError::Gone) => report.killed.push(KilledProcess {
            pid,
            name: root_name,
        }),
        Err(TerminateError::AccessDenied) => {
            return Err(Error::AccessDenied {
                pid,
                name: root_name,
            })
        }
        Err(err) => {
            return Err(Error::Kill {
                pid,
                name: root_name,
                reason: describe(&err),
            })
        }
    }

    let still_open = wait_for_release(&targets, &ports_before);
    report.ports_released = ports_before.difference(&still_open).copied().collect();
    report.ports_released.sort_unstable();
    report.ports_still_open = still_open.into_iter().collect();
    report.ports_still_open.sort_unstable();
    Ok(report)
}

/// Stops the container behind `entry` with `docker stop` and waits for Docker
/// to release the published port. Docker's own processes keep running.
pub(crate) fn stop_container(entry: &PortEntry, container: &Container) -> Result<KillReport> {
    docker::stop(container)?;
    let holder: HashSet<u32> = [entry.pid].into();
    let port: HashSet<u16> = [entry.port].into();
    let still_open = wait_for_release(&holder, &port);
    let (ports_released, ports_still_open) = if still_open.is_empty() {
        (vec![entry.port], Vec::new())
    } else {
        (Vec::new(), vec![entry.port])
    };
    Ok(KillReport {
        root_pid: entry.pid,
        killed: Vec::new(),
        failed: Vec::new(),
        container: Some(container.clone()),
        ports_released,
        ports_still_open,
    })
}

fn describe(err: &TerminateError) -> String {
    match err {
        TerminateError::Gone => "process already exited".to_owned(),
        TerminateError::AccessDenied => "access denied".to_owned(),
        TerminateError::Other(msg) => msg.clone(),
    }
}

/// Ports currently bound by any of `pids`. A failed scan yields an empty set.
fn held_ports(pids: &HashSet<u32>) -> HashSet<u16> {
    scanner::list_listeners(true)
        .map(|ls| {
            ls.into_iter()
                .filter(|l| pids.contains(&l.pid))
                .map(|l| l.port)
                .collect()
        })
        .unwrap_or_default()
}

/// Polls until none of `ports` is held by `pids`, or the timeout elapses.
/// Returns the ports that are still held.
fn wait_for_release(pids: &HashSet<u32>, ports: &HashSet<u16>) -> HashSet<u16> {
    let deadline = Instant::now() + RELEASE_TIMEOUT;
    loop {
        let open: HashSet<u16> = held_ports(pids).intersection(ports).copied().collect();
        if open.is_empty() || Instant::now() >= deadline {
            return open;
        }
        thread::sleep(RELEASE_POLL);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::process::{Command, Stdio};

    #[test]
    fn refuses_when_start_time_differs() -> Result<()> {
        let mut table = ProcessTable::new()?;
        table.refresh();
        let me = std::process::id();
        let actual = table.start_time(me).unwrap_or_default();
        let err = kill_tree(&mut table, me, actual + 1, KillOptions::default());
        assert!(matches!(err, Err(Error::PidReused { .. })));
        Ok(())
    }

    #[cfg(windows)]
    #[test]
    fn kills_a_child_process_tree() -> std::result::Result<(), Box<dyn std::error::Error>> {
        // cmd.exe -> ping.exe: a two-level tree that lives long enough to kill.
        let mut child = Command::new("cmd.exe")
            .args(["/C", "ping -n 30 127.0.0.1 >NUL"])
            .stdout(Stdio::null())
            .spawn()?;
        thread::sleep(Duration::from_millis(500));
        let mut table = ProcessTable::new()?;
        table.refresh();
        let pid = child.id();
        let start = table.start_time(pid).ok_or("child not visible")?;
        let report = kill_tree(&mut table, pid, start, KillOptions::default())?;
        assert_eq!(report.killed.last().map(|k| k.pid), Some(pid));
        assert!(
            report.killed.len() >= 2,
            "expected ping.exe to be killed too: {report:?}"
        );
        child.wait()?;
        Ok(())
    }
}
