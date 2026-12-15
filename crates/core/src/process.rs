//! Process enrichment on top of `sysinfo`, with a per-instance cache of the
//! expensive, immutable facts (command line, project, classification).

use std::collections::{HashMap, HashSet};
use std::path::PathBuf;

use sysinfo::{Pid, ProcessRefreshKind, ProcessesToUpdate, System, UpdateKind};

use crate::error::Result;
use crate::fingerprint::{self, Kind, ProcessFacts};
use crate::model::{PortEntry, RawListener, TreeNode};
use crate::platform;
use crate::project::{self, Project};

/// Facts about a process instance that never change while it runs.
#[derive(Debug, Clone)]
struct StaticInfo {
    process_name: String,
    exe: Option<PathBuf>,
    cmdline: Vec<String>,
    cwd: Option<PathBuf>,
    kind: Kind,
    project: Option<Project>,
    needs_elevation: bool,
    is_system: bool,
}

/// A live view of the process table plus a cache keyed by `(pid, start_time)`.
pub(crate) struct ProcessTable {
    sys: System,
    cache: HashMap<(u32, u64), StaticInfo>,
    cpu_count: f32,
}

impl ProcessTable {
    pub(crate) fn new() -> Result<Self> {
        let cpu_count = std::thread::available_parallelism().map_or(1, |n| n.get()) as f32;
        Ok(Self {
            sys: System::new()?,
            cache: HashMap::new(),
            cpu_count,
        })
    }

    /// Refreshes pid/parent/start-time for every process, plus memory and CPU.
    pub(crate) fn refresh(&mut self) {
        self.sys.refresh_processes_specifics(
            ProcessesToUpdate::All,
            true,
            ProcessRefreshKind::nothing().with_memory().with_cpu(),
        );
    }

    /// Builds a [`PortEntry`] for every listener, reading command lines only for
    /// process instances not seen before. Call [`ProcessTable::refresh`] first.
    pub(crate) fn enrich(&mut self, listeners: Vec<RawListener>) -> Vec<PortEntry> {
        let unseen: Vec<Pid> = listeners
            .iter()
            .map(|l| Pid::from_u32(l.pid))
            .filter(|pid| {
                self.sys
                    .process(*pid)
                    .is_some_and(|p| !self.cache.contains_key(&(pid.as_u32(), p.start_time())))
            })
            .collect::<HashSet<_>>()
            .into_iter()
            .collect();
        if !unseen.is_empty() {
            self.sys.refresh_processes_specifics(
                ProcessesToUpdate::Some(&unseen),
                false,
                ProcessRefreshKind::nothing()
                    .with_exe(UpdateKind::OnlyIfNotSet)
                    .with_cmd(UpdateKind::OnlyIfNotSet)
                    .with_cwd(UpdateKind::OnlyIfNotSet),
            );
        }

        let mut live = HashSet::new();
        let entries = listeners
            .into_iter()
            .map(|listener| {
                let pid = listener.pid;
                let (start_time, memory_bytes, cpu_percent) =
                    match self.sys.process(Pid::from_u32(pid)) {
                        Some(p) => (p.start_time(), p.memory(), p.cpu_usage() / self.cpu_count),
                        None => (0, 0, 0.0),
                    };
                live.insert((pid, start_time));
                let info = self
                    .cache
                    .entry((pid, start_time))
                    .or_insert_with(|| describe(&self.sys, pid))
                    .clone();
                PortEntry {
                    port: listener.port,
                    protocol: listener.protocol,
                    addresses: listener.addresses,
                    pid,
                    start_time,
                    process_name: info.process_name,
                    exe: info.exe,
                    cmdline: info.cmdline,
                    cwd: info.cwd,
                    is_system: info.is_system,
                    kind: info.kind,
                    project: info.project,
                    container: None,
                    needs_elevation: info.needs_elevation,
                    memory_bytes,
                    cpu_percent,
                }
            })
            .collect();
        self.cache.retain(|key, _| live.contains(key));
        entries
    }

    /// Start time of a running process, or `None` if it has exited.
    pub(crate) fn start_time(&self, pid: u32) -> Option<u64> {
        self.sys.process(Pid::from_u32(pid)).map(|p| p.start_time())
    }

    /// Executable name of a running process.
    pub(crate) fn name(&self, pid: u32) -> String {
        self.sys.process(Pid::from_u32(pid)).map_or_else(
            || "?".to_owned(),
            |p| p.name().to_string_lossy().into_owned(),
        )
    }

    /// Descendants of `pid` in post-order (deepest first), excluding `pid`.
    pub(crate) fn descendants_post_order(&self, pid: u32) -> Vec<u32> {
        let children = self.children_map();
        let mut out = Vec::new();
        let mut visited = HashSet::from([pid]);
        post_order(&children, pid, &mut visited, &mut out);
        out
    }

    /// Ancestors (outermost first), the process itself, then its descendants.
    pub(crate) fn tree(&self, pid: u32) -> Vec<TreeNode> {
        let mut ancestors = Vec::new();
        let mut current = Pid::from_u32(pid);
        while let Some(parent) = self.live_parent(current) {
            if ancestors.contains(&parent.as_u32()) || parent.as_u32() == pid {
                break;
            }
            ancestors.push(parent.as_u32());
            current = parent;
        }
        ancestors.reverse();

        let mut nodes: Vec<TreeNode> = ancestors
            .iter()
            .enumerate()
            .map(|(depth, &p)| self.node(p, depth, false))
            .collect();
        let base = nodes.len();
        nodes.push(self.node(pid, base, true));

        let children = self.children_map();
        let mut stack: Vec<(u32, usize)> = children
            .get(&pid)
            .into_iter()
            .flatten()
            .rev()
            .map(|&c| (c, base + 1))
            .collect();
        let mut visited = HashSet::from([pid]);
        while let Some((p, depth)) = stack.pop() {
            if !visited.insert(p) {
                continue;
            }
            nodes.push(self.node(p, depth, false));
            stack.extend(
                children
                    .get(&p)
                    .into_iter()
                    .flatten()
                    .rev()
                    .map(|&c| (c, depth + 1)),
            );
        }
        nodes
    }

    fn node(&self, pid: u32, depth: usize, is_target: bool) -> TreeNode {
        TreeNode {
            pid,
            name: self.name(pid),
            depth,
            is_target,
        }
    }

    /// The parent of `pid`, if it is still the process that spawned it.
    ///
    /// Windows never updates a child's parent PID, so a parent that exited may
    /// have had its PID reused; a "parent" that started after the child is
    /// therefore rejected.
    fn live_parent(&self, pid: Pid) -> Option<Pid> {
        let child = self.sys.process(pid)?;
        let parent_pid = child.parent()?;
        let parent = self.sys.process(parent_pid)?;
        (parent.start_time() <= child.start_time()).then_some(parent_pid)
    }

    fn children_map(&self) -> HashMap<u32, Vec<u32>> {
        let mut map: HashMap<u32, Vec<u32>> = HashMap::new();
        for &pid in self.sys.processes().keys() {
            if let Some(parent) = self.live_parent(pid) {
                map.entry(parent.as_u32()).or_default().push(pid.as_u32());
            }
        }
        for children in map.values_mut() {
            children.sort_unstable();
        }
        map
    }
}

fn post_order(
    children: &HashMap<u32, Vec<u32>>,
    pid: u32,
    visited: &mut HashSet<u32>,
    out: &mut Vec<u32>,
) {
    for &child in children.get(&pid).into_iter().flatten() {
        if visited.insert(child) {
            post_order(children, child, visited, out);
            out.push(child);
        }
    }
}

fn describe(sys: &System, pid: u32) -> StaticInfo {
    let Some(process) = sys.process(Pid::from_u32(pid)) else {
        let kind = fingerprint::classify(&ProcessFacts {
            pid,
            name: "",
            cmdline: "",
        });
        return StaticInfo {
            process_name: if kind == Kind::System { "System" } else { "?" }.to_owned(),
            exe: None,
            cmdline: Vec::new(),
            cwd: None,
            kind,
            project: None,
            needs_elevation: true,
            is_system: true,
        };
    };
    let process_name = process.name().to_string_lossy().into_owned();
    let exe = process.exe().map(PathBuf::from);
    let cmdline: Vec<String> = process
        .cmd()
        .iter()
        .map(|a| a.to_string_lossy().into_owned())
        .collect();
    let cwd = process
        .cwd()
        .filter(|p| !p.as_os_str().is_empty())
        .map(PathBuf::from);
    let joined = cmdline.join(" ");
    let mut kind = fingerprint::classify(&ProcessFacts {
        pid,
        name: &process_name,
        cmdline: &joined,
    });
    if let (Kind::Unknown, Some(exe)) = (kind, &exe) {
        kind = fingerprint::classify_build_output(exe);
    }
    // Unrecognised processes in the services session (or whose session cannot even
    // be read) are OS or vendor services, not something the user started.
    let is_system = kind == Kind::System
        || (kind == Kind::Unknown
            && platform::session_id(pid).is_none_or(|s| s == platform::SERVICE_SESSION));
    let project = if is_system {
        None
    } else {
        project::detect(cwd.as_deref(), &cmdline)
    };
    if let (Kind::Unknown, Some(exe), Some(project)) = (kind, &exe, &project) {
        kind = fingerprint::classify_in_project(exe, &project.root);
    }
    StaticInfo {
        process_name,
        exe,
        cmdline,
        cwd,
        kind,
        project,
        needs_elevation: !platform::can_terminate(pid),
        is_system,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn post_order_visits_leaves_first_and_survives_cycles() {
        let children = HashMap::from([(1, vec![2, 3]), (2, vec![4]), (4, vec![1])]);
        let mut out = Vec::new();
        post_order(&children, 1, &mut HashSet::from([1]), &mut out);
        assert_eq!(out, vec![4, 2, 3]);
    }

    #[test]
    fn current_process_tree_contains_itself() -> Result<()> {
        let mut table = ProcessTable::new()?;
        table.refresh();
        let me = std::process::id();
        let tree = table.tree(me);
        assert!(tree.iter().any(|n| n.pid == me && n.is_target));
        Ok(())
    }
}
