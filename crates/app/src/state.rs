//! Panel state: scan results, filter, selection, kill confirmation and row
//! animations. Pure logic with no egui or OS calls, so it is unit-tested.

use std::collections::{HashMap, HashSet};
use std::path::Path;
use std::time::{Duration, Instant};

use sikandar_core::{EntryKey, KillReport, Kind, PortEntry};

use crate::query::Query;
use crate::theme::motion;
use crate::worker::KillFailure;

/// Shown when Stop is pressed on Docker's engine rather than a container.
pub const DOCKER_ENGINE: &str = "Docker's engine — stop a container or quit Docker";

/// What pressing Kill on a row should do now.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KillStep {
    /// Nothing to stop here (Docker's engine); an explanation is shown.
    Refused,
    /// First press: show the confirmation pill.
    Armed,
    /// Second press within the window: kill the tree.
    Execute,
    /// Second press on a row that needs elevation: restart Sikandar as admin.
    RelaunchAsAdmin,
}

/// Rows sharing a project (or none).
#[derive(Debug)]
pub struct Group<'a> {
    /// Project root, if any.
    pub root: Option<&'a Path>,
    /// Rows in port order.
    pub rows: Vec<&'a PortEntry>,
}

/// All mutable state of the panel.
#[derive(Debug, Default)]
pub struct State {
    entries: Vec<PortEntry>,
    leaving: Vec<(PortEntry, Instant)>,
    filter: String,
    query: Query,
    selected: Option<EntryKey>,
    confirm: Option<(EntryKey, Instant)>,
    pending: HashSet<EntryKey>,
    errors: HashMap<EntryKey, String>,
    scan_error: Option<String>,
    has_scanned: bool,
    flash: Option<(String, Instant)>,
    /// Whether system processes are shown.
    pub include_system: bool,
}

/// How long footer feedback such as `Copied` stays visible.
const FLASH: Duration = Duration::from_millis(1200);

impl State {
    /// Replaces the entries with a fresh scan, keeping selection by key.
    pub fn apply_scan(&mut self, result: Result<Vec<PortEntry>, String>) {
        self.has_scanned = true;
        match result {
            Ok(entries) => {
                self.scan_error = None;
                let live: HashSet<EntryKey> = entries.iter().map(PortEntry::key).collect();
                self.errors.retain(|k, _| live.contains(k));
                self.entries = entries;
            }
            Err(message) => self.scan_error = Some(message),
        }
        self.ensure_selection();
    }

    /// Records the outcome of a kill.
    pub fn kill_finished(
        &mut self,
        key: EntryKey,
        result: Result<KillReport, KillFailure>,
        now: Instant,
    ) {
        self.pending.remove(&key);
        match result {
            Ok(_) | Err(KillFailure::Gone) => {
                self.errors.remove(&key);
                let leaving: Vec<PortEntry> = self
                    .entries
                    .iter()
                    .filter(|e| e.pid == key.pid && e.start_time == key.start_time)
                    .cloned()
                    .collect();
                self.entries
                    .retain(|e| !(e.pid == key.pid && e.start_time == key.start_time));
                self.leaving.extend(leaving.into_iter().map(|e| (e, now)));
                if self.selected.is_some_and(|s| s.pid == key.pid) {
                    self.selected = self.next_key_after(key);
                }
            }
            Err(KillFailure::AccessDenied) => {
                self.errors
                    .insert(key, "Access denied — needs admin".to_owned());
            }
            Err(KillFailure::DockerEngine) => {
                self.errors.insert(key, DOCKER_ENGINE.to_owned());
            }
            Err(KillFailure::Other(message)) => {
                self.errors.insert(key, format!("Kill failed: {message}"));
            }
        }
    }

    /// Drops finished animations and expired confirmations.
    pub fn tick(&mut self, now: Instant) {
        let total = Duration::from_secs_f32(motion::FADE + motion::COLLAPSE);
        self.leaving
            .retain(|(_, since)| now.duration_since(*since) < total);
        let confirm = Duration::from_secs_f32(motion::CONFIRM_SECS);
        if self
            .confirm
            .is_some_and(|(_, at)| now.duration_since(at) >= confirm)
        {
            self.confirm = None;
        }
        if self
            .flash
            .as_ref()
            .is_some_and(|(_, at)| now.duration_since(*at) >= FLASH)
        {
            self.flash = None;
        }
    }

    /// True while something is animating or waiting to expire.
    pub fn is_animating(&self) -> bool {
        !self.leaving.is_empty() || self.confirm.is_some() || self.flash.is_some()
    }

    /// The current filter text.
    pub fn filter(&self) -> &str {
        &self.filter
    }

    /// Sets the filter (see [`crate::query`]). A query that is exactly one port
    /// number selects that port's row.
    pub fn set_filter(&mut self, text: String) {
        self.query = Query::parse(&text);
        self.filter = text;
        let wanted = self.query.exact_port();
        let exact = wanted.and_then(|port| self.ordered().into_iter().find(|e| e.port == port));
        if let Some(entry) = exact {
            self.selected = Some(entry.key());
        }
        self.ensure_selection();
    }

    /// Clears the filter and any armed confirmation (used when the panel hides).
    pub fn reset_transient(&mut self) {
        self.filter.clear();
        self.query = Query::default();
        self.confirm = None;
        self.ensure_selection();
    }

    /// Groups of visible rows, in display order: projects by name, then rows without a project.
    pub fn groups(&self) -> Vec<Group<'_>> {
        let mut rows = self.visible_rows();
        rows.sort_by(|a, b| {
            group_sort_key(a)
                .cmp(&group_sort_key(b))
                .then(a.port.cmp(&b.port))
                .then(a.pid.cmp(&b.pid))
        });
        let mut groups: Vec<Group<'_>> = Vec::new();
        for entry in rows {
            let root = entry.project.as_ref().map(|p| p.root.as_path());
            match groups.last_mut() {
                Some(g) if g.root == root => g.rows.push(entry),
                _ => groups.push(Group {
                    root,
                    rows: vec![entry],
                }),
            }
        }
        groups
    }

    /// Visible rows flattened in display order.
    fn ordered(&self) -> Vec<&PortEntry> {
        self.groups().into_iter().flat_map(|g| g.rows).collect()
    }

    fn visible_rows(&self) -> Vec<&PortEntry> {
        let live: HashSet<EntryKey> = self.entries.iter().map(PortEntry::key).collect();
        self.entries
            .iter()
            .chain(
                self.leaving
                    .iter()
                    .map(|(e, _)| e)
                    .filter(|e| !live.contains(&e.key())),
            )
            .filter(|e| self.query.matches(e))
            .collect()
    }

    /// Number of live entries that match the filter.
    pub fn shown(&self) -> usize {
        self.entries
            .iter()
            .filter(|e| self.query.matches(e))
            .count()
    }

    /// Number of live entries (the footer and tray count).
    pub fn listening(&self) -> usize {
        self.entries.len()
    }

    /// True once at least one scan has completed.
    pub fn has_scanned(&self) -> bool {
        self.has_scanned
    }

    /// The last scan error, if the last scan failed.
    pub fn scan_error(&self) -> Option<&str> {
        self.scan_error.as_deref()
    }

    /// The selected row key.
    pub fn selected(&self) -> Option<EntryKey> {
        self.selected
    }

    /// The selected entry, if it is visible and not leaving.
    pub fn selected_entry(&self) -> Option<&PortEntry> {
        let key = self.selected?;
        self.entries.iter().find(|e| e.key() == key)
    }

    /// Selects a row by key.
    pub fn select(&mut self, key: EntryKey) {
        self.selected = Some(key);
    }

    /// Moves the selection by `delta` rows, clamped to the list.
    pub fn move_selection(&mut self, delta: isize) {
        let keys: Vec<EntryKey> = self.ordered().iter().map(|e| e.key()).collect();
        if keys.is_empty() {
            self.selected = None;
            return;
        }
        let current = self
            .selected
            .and_then(|k| keys.iter().position(|&x| x == k));
        let next = match current {
            Some(i) => i.saturating_add_signed(delta).min(keys.len() - 1),
            None => 0,
        };
        self.selected = Some(keys[next]);
    }

    fn ensure_selection(&mut self) {
        let keys: Vec<EntryKey> = self.ordered().iter().map(|e| e.key()).collect();
        if !self.selected.is_some_and(|k| keys.contains(&k)) {
            self.selected = keys.first().copied();
        }
    }

    fn next_key_after(&self, removed: EntryKey) -> Option<EntryKey> {
        let keys: Vec<EntryKey> = self.ordered().iter().map(|e| e.key()).collect();
        keys.iter()
            .find(|k| (k.port, k.pid) > (removed.port, removed.pid))
            .or_else(|| keys.last())
            .copied()
    }

    /// Handles a Kill press on `entry`.
    pub fn press_kill(&mut self, entry: &PortEntry, now: Instant) -> KillStep {
        let key = entry.key();
        if entry.kind == Kind::Docker && entry.container.is_none() {
            // Docker's engine serves every container: explain instead of arming.
            self.confirm = None;
            self.errors.insert(key, DOCKER_ENGINE.to_owned());
            return KillStep::Refused;
        }
        let window = Duration::from_secs_f32(motion::CONFIRM_SECS);
        let armed = self
            .confirm
            .is_some_and(|(k, at)| k == key && now.duration_since(at) < window);
        if !armed {
            self.confirm = Some((key, now));
            self.errors.remove(&key);
            return KillStep::Armed;
        }
        self.confirm = None;
        if entry.needs_elevation {
            return KillStep::RelaunchAsAdmin;
        }
        self.pending.insert(key);
        KillStep::Execute
    }

    /// Whether the kill confirmation is showing for `key`.
    pub fn is_confirming(&self, key: EntryKey) -> bool {
        self.confirm.is_some_and(|(k, _)| k == key)
    }

    /// Whether a kill for `key` is in flight.
    pub fn is_pending(&self, key: EntryKey) -> bool {
        self.pending.contains(&key)
    }

    /// Inline error for `key`.
    pub fn error(&self, key: EntryKey) -> Option<&str> {
        self.errors.get(&key).map(String::as_str)
    }

    /// Seconds since `key` started leaving, if it is animating out.
    pub fn leaving_for(&self, key: EntryKey, now: Instant) -> Option<f32> {
        self.leaving
            .iter()
            .find(|(e, _)| e.key() == key)
            .map(|(_, since)| now.duration_since(*since).as_secs_f32())
    }

    /// Shows short feedback in the footer.
    pub fn flash(&mut self, text: String, now: Instant) {
        self.flash = Some((text, now));
    }

    /// Current footer feedback.
    pub fn flash_text(&self) -> Option<&str> {
        self.flash.as_ref().map(|(t, _)| t.as_str())
    }
}

fn group_sort_key(entry: &PortEntry) -> (bool, String) {
    match &entry.project {
        Some(p) => (false, p.name.to_lowercase()),
        None => (true, String::new()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    use sikandar_core::{Kind, Manifest, Project, Protocol};

    fn entry(port: u16, pid: u32, kind: Kind, project: Option<&str>) -> PortEntry {
        PortEntry {
            port,
            protocol: Protocol::Tcp,
            addresses: Vec::new(),
            pid,
            start_time: 1_000,
            process_name: "node.exe".to_owned(),
            exe: None,
            cmdline: Vec::new(),
            cwd: None,
            kind,
            project: project.map(|name| Project {
                name: name.to_owned(),
                root: PathBuf::from(format!(r"C:\src\{name}")),
                manifest: Manifest::PackageJson,
            }),
            container: None,
            is_system: false,
            needs_elevation: false,
            memory_bytes: 0,
            cpu_percent: 0.0,
        }
    }

    fn state_with(entries: Vec<PortEntry>) -> State {
        let mut state = State::default();
        state.apply_scan(Ok(entries));
        state
    }

    fn sample() -> State {
        state_with(vec![
            entry(8080, 3, Kind::SpringBoot, Some("billing")),
            entry(5173, 1, Kind::Vite, Some("roomies-web")),
            entry(5432, 2, Kind::Postgres, None),
            entry(3000, 4, Kind::NextJs, Some("roomies-web")),
        ])
    }

    #[test]
    fn groups_are_sorted_by_project_with_other_last() {
        let state = sample();
        let groups = state.groups();
        let names: Vec<Option<&str>> = groups
            .iter()
            .map(|g| g.rows[0].project.as_ref().map(|p| p.name.as_str()))
            .collect();
        assert_eq!(names, vec![Some("billing"), Some("roomies-web"), None]);
        let ports: Vec<u16> = groups[1].rows.iter().map(|e| e.port).collect();
        assert_eq!(ports, vec![3000, 5173]);
    }

    #[test]
    fn first_row_is_selected_and_selection_survives_rescan() {
        let mut state = sample();
        assert_eq!(state.selected().map(|k| k.port), Some(8080));
        state.move_selection(2);
        assert_eq!(state.selected().map(|k| k.port), Some(5173));
        state.apply_scan(Ok(vec![
            entry(5173, 1, Kind::Vite, Some("roomies-web")),
            entry(8080, 3, Kind::SpringBoot, Some("billing")),
        ]));
        assert_eq!(state.selected().map(|k| k.port), Some(5173));
        state.move_selection(10);
        assert_eq!(state.selected().map(|k| k.port), Some(5173));
        state.move_selection(-10);
        assert_eq!(state.selected().map(|k| k.port), Some(8080));
    }

    #[test]
    fn typing_an_exact_port_selects_it() {
        let mut state = sample();
        state.set_filter("5432".to_owned());
        assert_eq!(state.selected().map(|k| k.port), Some(5432));
        state.set_filter("roomies".to_owned());
        assert_eq!(state.groups().len(), 1);
        assert_eq!(state.selected().map(|k| k.port), Some(3000));
    }

    #[test]
    fn kill_needs_two_presses_within_the_window() {
        let mut state = sample();
        let e = entry(5173, 1, Kind::Vite, Some("roomies-web"));
        let t0 = Instant::now();
        assert_eq!(state.press_kill(&e, t0), KillStep::Armed);
        assert!(state.is_confirming(e.key()));
        assert_eq!(
            state.press_kill(&e, t0 + Duration::from_secs(1)),
            KillStep::Execute
        );
        assert!(state.is_pending(e.key()));

        assert_eq!(state.press_kill(&e, t0), KillStep::Armed);
        let late = t0 + Duration::from_secs_f32(motion::CONFIRM_SECS + 0.1);
        state.tick(late);
        assert!(!state.is_confirming(e.key()));
        assert_eq!(state.press_kill(&e, late), KillStep::Armed);
    }

    #[test]
    fn docker_engine_rows_are_refused_but_containers_arm() {
        let mut state = sample();
        let engine = entry(2375, 9, Kind::Docker, None);
        let t0 = Instant::now();
        assert_eq!(state.press_kill(&engine, t0), KillStep::Refused);
        assert!(!state.is_confirming(engine.key()));
        assert_eq!(state.error(engine.key()), Some(DOCKER_ENGINE));

        let mut container = entry(5432, 9, Kind::Docker, None);
        container.container = Some(sikandar_core::Container {
            id: "0123456789abcdef".to_owned(),
            name: "db".to_owned(),
            image: "postgres:16".to_owned(),
        });
        assert_eq!(state.press_kill(&container, t0), KillStep::Armed);
        assert_eq!(state.press_kill(&container, t0), KillStep::Execute);
    }

    #[test]
    fn elevated_rows_offer_relaunch() {
        let mut state = sample();
        let mut e = entry(5432, 2, Kind::Postgres, None);
        e.needs_elevation = true;
        let t0 = Instant::now();
        state.press_kill(&e, t0);
        assert_eq!(state.press_kill(&e, t0), KillStep::RelaunchAsAdmin);
    }

    #[test]
    fn killed_rows_leave_then_disappear_and_failures_stay_with_error() {
        let mut state = sample();
        let t0 = Instant::now();
        let vite = entry(5173, 1, Kind::Vite, Some("roomies-web"));
        let report = KillReport {
            root_pid: 1,
            killed: Vec::new(),
            failed: Vec::new(),
            container: None,
            ports_released: vec![5173],
            ports_still_open: Vec::new(),
        };
        state.kill_finished(vite.key(), Ok(report), t0);
        assert_eq!(state.listening(), 3);
        assert!(state.leaving_for(vite.key(), t0).is_some());
        assert_eq!(
            state.groups().iter().map(|g| g.rows.len()).sum::<usize>(),
            4
        );
        state.tick(t0 + Duration::from_secs(1));
        assert_eq!(
            state.groups().iter().map(|g| g.rows.len()).sum::<usize>(),
            3
        );

        let pg = entry(5432, 2, Kind::Postgres, None);
        state.kill_finished(pg.key(), Err(KillFailure::AccessDenied), t0);
        assert_eq!(state.error(pg.key()), Some("Access denied — needs admin"));
        assert_eq!(state.listening(), 3);
    }
}
