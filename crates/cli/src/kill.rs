//! `sikandar kill <port>...`.

use std::collections::BTreeSet;
use std::io::{BufRead, IsTerminal, Write};

use anyhow::{bail, Result};
use sikandar_core::{Error, KillOptions, PortEntry, ScanOptions, Scanner};

use crate::style::{Stream, Style};
use crate::{find_port, Outcome};

/// Kills whatever holds each of `ports`. Returns the outcome of the first failure.
pub fn run(ports: &[u16], yes: bool, no_tree: bool) -> Result<Outcome> {
    if !yes && !std::io::stdin().is_terminal() {
        bail!("refusing to kill without confirmation; pass --yes when stdin is not a terminal");
    }
    let mut scanner = Scanner::new()?;
    let entries = scanner.scan(&ScanOptions {
        include_system: true,
        include_udp: true,
    })?;
    let out_style = Style::detect(Stream::Stdout);
    let err_style = Style::detect(Stream::Stderr);
    let opts = KillOptions { tree: !no_tree };

    let mut outcome = Outcome::Ok;
    let mut done = BTreeSet::new();
    for &port in ports {
        let targets = find_port(&entries, port);
        if targets.is_empty() {
            outcome = outcome.or(crate::not_listening(port));
            continue;
        }
        for entry in targets {
            // Containers share Docker's backend process: dedupe by container.
            let target = match &entry.container {
                Some(c) => c.id.clone(),
                None => format!("{}/{}", entry.pid, entry.start_time),
            };
            if !done.insert(target) {
                continue;
            }
            if !yes && !confirm(&mut scanner, entry, opts, out_style)? {
                println!("{}", out_style.dim("Skipped."));
                continue;
            }
            let result = kill_one(&mut scanner, entry, opts, out_style, err_style);
            outcome = outcome.or(result);
        }
    }
    Ok(outcome)
}

fn kill_one(
    scanner: &mut Scanner,
    e: &PortEntry,
    opts: KillOptions,
    out: Style,
    err: Style,
) -> Outcome {
    match scanner.kill_entry(e, opts) {
        Ok(report) if report.container.is_some() => {
            let name = report.container.as_ref().map_or("", |c| c.name.as_str());
            let state = if report.ports_still_open.is_empty() {
                "port free"
            } else {
                "port still bound"
            };
            println!(
                "Stopped container {name} :{} {}",
                e.port,
                out.dim(&format!("· docker stop · {state}"))
            );
            if report.ports_still_open.is_empty() {
                Outcome::Ok
            } else {
                Outcome::Error
            }
        }
        Ok(report) => {
            let count = report.killed.len();
            let plural = if count == 1 { "process" } else { "processes" };
            let state = if report.ports_still_open.is_empty() {
                "port free".to_owned()
            } else {
                let open: Vec<String> = report
                    .ports_still_open
                    .iter()
                    .map(|p| format!(":{p}"))
                    .collect();
                format!("still bound: {}", open.join(", "))
            };
            println!(
                "Killed :{} {} {}",
                e.port,
                out.dim(&format!(
                    "{} · {} · {count} {plural} ·",
                    e.process_name, e.pid
                )),
                out.dim(&state)
            );
            for failed in &report.failed {
                eprintln!(
                    "{} could not kill child {} ({}): {}",
                    err.error("warning:"),
                    failed.name,
                    failed.pid,
                    failed.reason
                );
            }
            if report.ports_still_open.is_empty() {
                Outcome::Ok
            } else {
                Outcome::Error
            }
        }
        Err(error @ Error::AccessDenied { .. }) => {
            eprintln!("{} {error}", err.error("error:"));
            eprintln!(
                "{}",
                err.dim("Re-run from an elevated terminal (Run as administrator).")
            );
            Outcome::AccessDenied
        }
        Err(error @ (Error::ProcessGone { .. } | Error::PidReused { .. })) => {
            eprintln!("{} {error}", err.error("error:"));
            Outcome::NotFound
        }
        Err(error) => {
            eprintln!("{} {error}", err.error("error:"));
            Outcome::Error
        }
    }
}

fn confirm(scanner: &mut Scanner, e: &PortEntry, opts: KillOptions, style: Style) -> Result<bool> {
    if let Some(c) = &e.container {
        print!(
            "Stop container {} {} (docker stop)? [y/N] ",
            c.name,
            style.dim(&format!("{} · :{}", c.image, e.port))
        );
        return read_yes();
    }
    let children = if opts.tree {
        let tree = scanner.process_tree(e.pid);
        let target_depth = tree.iter().find(|n| n.is_target).map_or(0, |n| n.depth);
        tree.iter().filter(|n| n.depth > target_depth).count()
    } else {
        0
    };
    let what = match &e.project {
        Some(p) => format!("{} ({})", p.name, e.process_name),
        None => e.process_name.clone(),
    };
    let extra = match children {
        0 => String::new(),
        1 => " and 1 child process".to_owned(),
        n => format!(" and {n} child processes"),
    };
    let system = if e.is_system {
        style.error(" [system]")
    } else {
        String::new()
    };
    print!(
        "Kill :{} {what} {}{extra}{system}? [y/N] ",
        e.port,
        style.dim(&format!("pid {}", e.pid))
    );
    read_yes()
}

/// Reads a y/N answer from stdin after flushing the prompt.
fn read_yes() -> Result<bool> {
    std::io::stdout().flush()?;
    let mut answer = String::new();
    std::io::stdin().lock().read_line(&mut answer)?;
    Ok(matches!(answer.trim(), "y" | "Y" | "yes" | "YES" | "Yes"))
}
