//! `sikandar ls` and `sikandar watch`.

use std::io::{IsTerminal, Write};
use std::thread;
use std::time::Duration;

use anyhow::Result;
use comfy_table::{presets, CellAlignment, ContentArrangement, Table};
use sikandar_core::{format, PortEntry, ScanOptions, Scanner};

use crate::args::ListArgs;
use crate::style::{Stream, Style};
use crate::Outcome;

const WATCH_INTERVAL: Duration = Duration::from_secs(2);

fn scan_options(args: ListArgs) -> ScanOptions {
    ScanOptions {
        include_system: args.all,
        include_udp: args.udp,
    }
}

/// Prints the listening ports once.
pub fn run(args: ListArgs) -> Result<Outcome> {
    let entries = Scanner::new()?.scan(&scan_options(args))?;
    let mut out = std::io::stdout().lock();
    if args.json {
        serde_json::to_writer_pretty(&mut out, &entries)?;
        writeln!(out)?;
    } else {
        writeln!(
            out,
            "{}",
            render(&entries, args, Style::detect(Stream::Stdout))
        )?;
    }
    Ok(Outcome::Ok)
}

/// Re-prints the listening ports every two seconds until interrupted.
pub fn watch(args: ListArgs) -> Result<Outcome> {
    let mut scanner = Scanner::new()?;
    let style = Style::detect(Stream::Stdout);
    let clear = std::io::stdout().is_terminal();
    loop {
        let entries = scanner.scan(&scan_options(args))?;
        let mut out = std::io::stdout().lock();
        if args.json {
            serde_json::to_writer(&mut out, &entries)?;
            writeln!(out)?;
        } else {
            if clear {
                write!(out, "\x1b[2J\x1b[H")?;
            }
            writeln!(
                out,
                "{}",
                style.dim("Watching ports every 2s. Ctrl+C to stop.")
            )?;
            writeln!(out)?;
            writeln!(out, "{}", render(&entries, args, style))?;
        }
        out.flush()?;
        drop(out);
        thread::sleep(WATCH_INTERVAL);
    }
}

/// Renders entries as an aligned, borderless table.
fn render(entries: &[PortEntry], args: ListArgs, style: Style) -> String {
    if entries.is_empty() {
        let hint = if args.all {
            ""
        } else {
            " Use --all to include system processes."
        };
        return style.dim(&format!("Nothing is listening.{hint}"));
    }
    let now = format::unix_now();
    let mut table = Table::new();
    table
        .load_style(presets::NOTHING)
        .set_content_arrangement(ContentArrangement::Disabled);
    let mut header = vec!["PORT", "KIND", "PROJECT", "PID", "PROCESS", "UPTIME"];
    if args.udp {
        header.insert(1, "PROTO");
    }
    table.set_header(header.into_iter().map(|h| style.dim_cell(h)));

    for e in entries {
        let mut row = vec![
            comfy_table::Cell::new(e.port),
            style.tag_cell(e.kind.tag().unwrap_or("-")),
            match (&e.container, &e.project) {
                (Some(c), _) => comfy_table::Cell::new(format!("{} (container)", c.name)),
                (None, Some(p)) => comfy_table::Cell::new(&p.name),
                (None, None) => style.dim_cell("-"),
            },
            style.dim_cell(e.pid),
            comfy_table::Cell::new(process_label(e)),
            style.dim_cell(
                e.uptime_secs(now)
                    .map_or_else(|| "-".to_owned(), format::uptime),
            ),
        ];
        if args.udp {
            row.insert(1, style.dim_cell(e.protocol.as_str()));
        }
        table.add_row(row);
    }

    let pid_col = if args.udp { 4 } else { 3 };
    let last = table.column_count() - 1;
    for (i, column) in table.column_iter_mut().enumerate() {
        column.set_padding((0, if i == last { 0 } else { 2 }));
        if i == 0 || i == pid_col || i == last {
            column.set_cell_alignment(CellAlignment::Right);
        }
    }

    let mut text = table.trim_fmt();
    if entries.iter().any(|e| e.needs_elevation) && !sikandar_core::is_elevated() {
        text.push_str(&format!(
            "\n\n{}",
            style.dim("* killing requires an elevated terminal")
        ));
    }
    text
}

fn process_label(e: &PortEntry) -> String {
    if e.needs_elevation {
        format!("{}*", e.process_name)
    } else {
        e.process_name.clone()
    }
}
