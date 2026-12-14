//! Docker containers behind published ports.
//!
//! With Docker Desktop, a port published by a container (`-p 5432:5432`) is
//! held on the Windows side by Docker's own backend process, so the socket
//! tables only ever show `com.docker.backend.exe`. This module asks the Docker
//! CLI which container published which host port, and stops a container with
//! `docker stop` instead of killing the backend (which would take down every
//! container at once).

use std::collections::HashMap;
use std::io::Read;
use std::process::{Command, Stdio};
use std::thread;
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};

use crate::error::{Error, Result};
use crate::model::Protocol;

/// How long `docker ps` may take before the container lookup is skipped.
const PS_TIMEOUT: Duration = Duration::from_secs(3);
/// How long `docker stop` may take (Docker itself waits 10 s before SIGKILL).
const STOP_TIMEOUT: Duration = Duration::from_secs(30);

/// A running container that published a host port.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Container {
    /// Full container id.
    pub id: String,
    /// Container name, e.g. `shop-db-1`.
    pub name: String,
    /// Image, e.g. `postgres:16`.
    pub image: String,
}

impl Container {
    /// The 12-character id Docker shows by default.
    pub fn short_id(&self) -> &str {
        self.id.get(..12).unwrap_or(&self.id)
    }
}

/// Host ports published by running containers.
pub type PublishedPorts = HashMap<(u16, Protocol), Container>;

/// One line of `docker ps --format "{{json .}}"`.
#[derive(Debug, Deserialize)]
struct PsLine {
    #[serde(rename = "ID")]
    id: String,
    #[serde(rename = "Names")]
    names: String,
    #[serde(rename = "Image")]
    image: String,
    #[serde(rename = "Ports")]
    ports: String,
}

/// Asks Docker which containers publish which host ports. `None` when Docker
/// is not installed, not running, or did not answer in time.
pub(crate) fn published_ports() -> Option<PublishedPorts> {
    let output = run(&["ps", "--no-trunc", "--format", "{{json .}}"], PS_TIMEOUT).ok()?;
    Some(parse_ps(&output))
}

/// Parses `docker ps --format "{{json .}}"` output (one JSON object per line).
fn parse_ps(output: &str) -> PublishedPorts {
    let mut map = PublishedPorts::new();
    for line in output.lines().filter(|l| !l.trim().is_empty()) {
        let Ok(ps) = serde_json::from_str::<PsLine>(line) else {
            continue;
        };
        let container = Container {
            id: ps.id,
            // A container has one name; older CLIs list aliases comma-separated.
            name: ps.names.split(',').next().unwrap_or_default().to_owned(),
            image: ps.image,
        };
        for key in parse_ports(&ps.ports) {
            map.entry(key).or_insert_with(|| container.clone());
        }
    }
    map
}

/// Host ports in a `Ports` column such as
/// `0.0.0.0:5432->5432/tcp, [::]:5432->5432/tcp, 0.0.0.0:8000-8001->80-81/tcp, 9000/tcp`.
/// Exposed-only ports (no `->`) are not reachable from the host and are skipped.
fn parse_ports(ports: &str) -> Vec<(u16, Protocol)> {
    let mut out = Vec::new();
    for mapping in ports.split(',').map(str::trim) {
        let Some((host, container)) = mapping.split_once("->") else {
            continue;
        };
        let protocol = match container.rsplit_once('/').map(|(_, p)| p) {
            Some("udp") => Protocol::Udp,
            _ => Protocol::Tcp,
        };
        let Some((_, host_ports)) = host.rsplit_once(':') else {
            continue;
        };
        let range = match host_ports.split_once('-') {
            Some((low, high)) => low.parse::<u16>().ok().zip(high.parse::<u16>().ok()),
            None => host_ports.parse::<u16>().ok().map(|p| (p, p)),
        };
        if let Some((low, high)) = range {
            for port in low..=high {
                if !out.contains(&(port, protocol)) {
                    out.push((port, protocol));
                }
            }
        }
    }
    out
}

/// Stops a container with `docker stop`, which lets it shut down cleanly.
pub fn stop(container: &Container) -> Result<()> {
    run(&["stop", &container.id], STOP_TIMEOUT)
        .map(drop)
        .map_err(|reason| Error::Docker {
            container: container.name.clone(),
            reason,
        })
}

/// Runs the Docker CLI with `args`, without a console window, and returns its
/// standard output. Fails with Docker's own message on a non-zero exit, and
/// kills the CLI if it runs past `timeout`.
fn run(args: &[&str], timeout: Duration) -> std::result::Result<String, String> {
    let mut command = Command::new("docker");
    command
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    hide_console(&mut command);
    let mut child = command
        .spawn()
        .map_err(|e| format!("could not run docker: {e}"))?;
    // Drain both pipes on threads so a chatty CLI cannot block on a full pipe.
    let drain = |pipe: Option<Box<dyn Read + Send>>| {
        thread::spawn(move || {
            let mut text = String::new();
            if let Some(mut pipe) = pipe {
                let _ = pipe.read_to_string(&mut text);
            }
            text
        })
    };
    let stdout = drain(
        child
            .stdout
            .take()
            .map(|p| Box::new(p) as Box<dyn Read + Send>),
    );
    let stderr = drain(
        child
            .stderr
            .take()
            .map(|p| Box::new(p) as Box<dyn Read + Send>),
    );
    let deadline = Instant::now() + timeout;
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) if Instant::now() < deadline => thread::sleep(Duration::from_millis(20)),
            Ok(None) => {
                let _ = child.kill();
                let _ = child.wait();
                return Err("docker did not respond in time".to_owned());
            }
            Err(e) => return Err(e.to_string()),
        }
    };
    let stdout = stdout.join().unwrap_or_default();
    let stderr = stderr.join().unwrap_or_default();
    if status.success() {
        Ok(stdout)
    } else {
        let message = stderr.trim();
        Err(if message.is_empty() {
            format!("docker exited with {status}")
        } else {
            message.to_owned()
        })
    }
}

#[cfg(windows)]
fn hide_console(command: &mut Command) {
    use std::os::windows::process::CommandExt;
    /// `CREATE_NO_WINDOW`: the tray app has no console for docker.exe to borrow.
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    command.creation_flags(CREATE_NO_WINDOW);
}

#[cfg(not(windows))]
fn hide_console(_: &mut Command) {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_published_ports_and_skips_exposed_ones() {
        let ports = parse_ports(
            "0.0.0.0:5432->5432/tcp, [::]:5432->5432/tcp, 127.0.0.1:8000-8001->80-81/tcp, \
             9000/tcp, 0.0.0.0:5353->53/udp",
        );
        assert_eq!(
            ports,
            vec![
                (5432, Protocol::Tcp),
                (8000, Protocol::Tcp),
                (8001, Protocol::Tcp),
                (5353, Protocol::Udp),
            ]
        );
        assert!(parse_ports("").is_empty());
    }

    #[test]
    fn parses_docker_ps_json_lines() {
        let output = concat!(
            r#"{"ID":"0123456789abcdef","Image":"postgres:16","Names":"shop-db-1","Ports":"0.0.0.0:5432->5432/tcp"}"#,
            "\n",
            r#"{"ID":"fedcba9876543210","Image":"redis","Names":"cache","Ports":""}"#,
            "\nnot json\n",
        );
        let map = parse_ps(output);
        assert_eq!(map.len(), 1);
        let db = map.get(&(5432, Protocol::Tcp));
        assert_eq!(db.map(|c| c.name.as_str()), Some("shop-db-1"));
        assert_eq!(db.map(|c| c.short_id()), Some("0123456789ab"));
        assert_eq!(db.map(|c| c.image.as_str()), Some("postgres:16"));
    }
}
