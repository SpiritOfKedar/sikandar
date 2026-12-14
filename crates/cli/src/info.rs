//! `sikandar info <port>`.

use std::io::Write;

use anyhow::Result;
use serde_json::json;
use sikandar_core::{format, PortEntry, ScanOptions, Scanner, TreeNode};

use crate::style::{Stream, Style};
use crate::{find_port, Outcome};

/// Prints every detail about the process(es) bound to `port`.
pub fn run(port: u16, as_json: bool) -> Result<Outcome> {
    let mut scanner = Scanner::new()?;
    let entries = scanner.scan(&ScanOptions {
        include_system: true,
        include_udp: true,
    })?;
    let matches = find_port(&entries, port);
    if matches.is_empty() {
        return Ok(crate::not_listening(port));
    }

    let mut out = std::io::stdout().lock();
    if as_json {
        let items: Vec<_> = matches
            .iter()
            .map(|e| json!({ "entry": e, "tree": scanner.process_tree(e.pid) }))
            .collect();
        serde_json::to_writer_pretty(&mut out, &items)?;
        writeln!(out)?;
        return Ok(Outcome::Ok);
    }

    let style = Style::detect(Stream::Stdout);
    for (i, entry) in matches.iter().enumerate() {
        if i > 0 {
            writeln!(out)?;
        }
        let tree = scanner.process_tree(entry.pid);
        write_entry(&mut out, entry, &tree, style)?;
    }
    Ok(Outcome::Ok)
}

fn write_entry(out: &mut impl Write, e: &PortEntry, tree: &[TreeNode], style: Style) -> Result<()> {
    let tag = e
        .kind
        .tag()
        .map(|t| format!("  {}", style.tag(t)))
        .unwrap_or_default();
    writeln!(
        out,
        "{}{tag}  {}",
        style.bold(&format!(":{}", e.port)),
        e.kind.label()
    )?;

    let field = |out: &mut dyn Write, name: &str, value: &str| -> std::io::Result<()> {
        writeln!(out, "  {}  {value}", style.dim(&format!("{name:<9}")))
    };
    let now = format::unix_now();
    if let Some(c) = &e.container {
        field(
            out,
            "Container",
            &format!(
                "{}  {}",
                c.name,
                style.dim(&format!("{} · {}", c.image, c.short_id()))
            ),
        )?;
    }
    if let Some(p) = &e.project {
        field(
            out,
            "Project",
            &format!("{}  {}", p.name, style.dim(&p.root.display().to_string())),
        )?;
    }
    field(
        out,
        "Process",
        &format!("{} {}", e.process_name, style.dim(&format!("· {}", e.pid))),
    )?;
    if let Some(exe) = &e.exe {
        field(out, "Exe", &exe.display().to_string())?;
    }
    if !e.cmdline.is_empty() {
        field(out, "Command", &e.cmdline_string())?;
    }
    if let Some(cwd) = &e.cwd {
        field(out, "Cwd", &cwd.display().to_string())?;
    }
    let addresses: Vec<String> = e
        .addresses
        .iter()
        .map(|a| {
            if a.is_ipv6() {
                format!("[{a}]")
            } else {
                a.to_string()
            }
        })
        .collect();
    field(
        out,
        "Bound",
        &format!(
            "{} {}",
            addresses.join(", "),
            style.dim(e.protocol.as_str())
        ),
    )?;
    if let Some(secs) = e.uptime_secs(now) {
        field(out, "Uptime", &format::uptime(secs))?;
    }
    field(
        out,
        "Usage",
        &format!(
            "{}  {}",
            format::bytes(e.memory_bytes),
            style.dim(&format!("{:.1}% cpu", e.cpu_percent))
        ),
    )?;
    if e.needs_elevation {
        field(out, "Admin", "required to kill this process")?;
    }
    if !tree.is_empty() {
        writeln!(out, "  {}", style.dim("Tree"))?;
        for node in tree {
            let indent = "  ".repeat(node.depth);
            let branch = if node.depth == 0 { "" } else { "└ " };
            let label = format!("{} {}", node.name, style.dim(&node.pid.to_string()));
            let label = if node.is_target {
                style.bold(&label)
            } else {
                label
            };
            writeln!(out, "    {indent}{branch}{label}")?;
        }
    }
    Ok(())
}
