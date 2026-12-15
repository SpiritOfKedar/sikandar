<p align="center">
  <img src="assets/banner.jpg" alt="Detail of the Alexander Mosaic" width="100%">
</p>

<h1 align="center">Sikandar</h1>

<p align="center">
  A development port manager for Windows.<br>
  See what is listening, which project it belongs to, and stop it, from the system tray or the terminal.
</p>

<p align="center">
  <a href="#installation">Installation</a> ·
  <a href="#desktop-app">Desktop app</a> ·
  <a href="#command-line">Command line</a> ·
  <a href="#how-it-works">How it works</a> ·
  <a href="#development">Development</a>
</p>

```
PORT   KIND  PROJECT          PID    PROCESS    UPTIME
3000   NEXT  notes-api        18272  node.exe   2m
4200   NG    roomies-admin    13656  node.exe   1m
5173   VITE  roomies-web      10872  node.exe   2m
8080   SPR   billing-service  11288  java.exe   2m
```

## Installation

Sikandar is built from source. It requires Windows 10 or later and a stable
Rust toolchain (1.85 or newer).

```powershell
git clone https://github.com/SpiritOfKedar/sikandar.git
cd sikandar
cargo build --release
```

The programs are written to `target\release`:

| Program            | Purpose                        |
| ------------------ | ------------------------------ |
| `sikandar-app.exe` | Desktop app                    |
| `sikandar.exe`     | Command line                   |
| `skd.exe`          | Short alias for `sikandar.exe` |

## Desktop app

Run `sikandar-app`. Click the tray icon or press **Ctrl+Alt+P** to show or hide
the panel next to the tray. Starting the app again opens it as a window in the
middle of the screen, and `sikandar-app --show` does so on the first start.

**Compact panel.** Opened from the tray, it hides when it loses focus. Opened as
a window, or moved by dragging the empty part of the search bar, it stays open
until you close it. Resize it from its top and left edges.

**Full screen.** Press F11, double-click the search bar or use the middle window
button. It shows a table of every port with its process, address, memory, CPU
and uptime, and a detail pane for the selected port.

Closing the window keeps Sikandar running in the tray. To exit, choose *Quit* in
the tray menu, which also has settings for system processes, appearance (System,
Light or Dark) and starting with Windows.

### Keyboard shortcuts

| Key            | Action                                              |
| -------------- | --------------------------------------------------- |
| type           | search; an exact port number selects it             |
| ↑ / ↓          | move selection                                      |
| Enter          | open `http://localhost:<port>`                      |
| Ctrl+O         | open the project folder                             |
| Ctrl+C         | copy the URL                                        |
| Del / Ctrl+K   | stop (press twice within 3s to confirm)             |
| F11            | full screen on / off                                |
| Alt+F4         | close to the tray                                   |
| Esc            | clear the search, then leave full screen, then hide |

### Search

Terms are separated by spaces, and a row must match all of them. Case does not
matter.

| Term                              | Matches                                                  |
| --------------------------------- | -------------------------------------------------------- |
| `web`                             | port, project, kind, process, command line or path       |
| `517`, `:5173`                    | ports containing the digits, or that exact PID           |
| `3000-3999`, `>8000`, `<=1024`    | port ranges                                              |
| `kind:` `project:` `proc:` `pid:` `port:` `cmd:` `path:` | that field only (`k:` `p:` `pr:` for short) |
| `is:dev`, `is:admin`, `is:system` | recognised dev servers, needs elevation, system          |
| `-term`                           | excludes what `term` matches                             |

### Administrator rights

Rows with a shield belong to processes that need elevation. Confirming Stop on
one offers to relaunch Sikandar as administrator.

## Command line

```
sikandar ls [--all] [--json] [--udp]   list listening ports (default command)
sikandar info <port> [--json]          details and process tree
sikandar kill <port>... [--yes] [--no-tree]
sikandar watch [--all] [--udp]         ls, refreshed every 2s
```

`--all` includes system and service processes. Rows marked `*` belong to
processes that only an elevated terminal can kill.

Exit codes: `0` ok · `1` error · `2` nothing listening / process gone ·
`3` access denied. Colour is used only for kind tags and errors, and is off
when output is not a terminal or `NO_COLOR` is set.

## Docker

Ports published by Docker Desktop containers (`-p 5432:5432`) are held on
Windows by Docker's backend, so Sikandar asks `docker ps` which container
published each one and shows the container name and image instead of
`com.docker.backend`. Stop runs `docker stop <container>`; it never kills
Docker's engine, which would take every container down. Search matches
container names and images (`p:postgres`). When Docker is not running, these
ports simply show without container names.

## How it works

- **Sockets** — `netstat2` (IP Helper API). IPv4 and IPv6 sockets of the same
  port and process are merged into one row.
- **Processes** — `sysinfo`, with static details cached per
  `(pid, start time)`. Processes in session 0 count as system.
- **Kind** — a rule table matching executable names and command lines
  (`crates/core/src/fingerprint.rs`); the first match wins. Go, Rust and .NET
  programs can have any name, so they are recognised by their build directory
  (such as `target\debug`) or, for Go and Rust, by sitting inside a project
  with a `go.mod` or `Cargo.toml`.
- **Project** — walks up from the working directory (or a script path in the
  command line) to the nearest `package.json`, `pom.xml`, `build.gradle`,
  `Cargo.toml`, `go.mod`, `pyproject.toml` or `manage.py`.
- **Kill** — re-checks the process start time to guard against PID reuse,
  terminates descendants leaves-first and then the root, and re-scans until
  the port is released. Access denied is reported separately from other
  failures.
- **Polling** — every 2 seconds while the panel is visible and every 10 seconds
  while it is hidden, on a background thread.

## Development

| Crate         | What                                                                   |
| ------------- | ---------------------------------------------------------------------- |
| `crates/core` | `sikandar-core`: scanning, process info, fingerprinting, project detection, tree kill |
| `crates/cli`  | `sikandar` and its alias `skd`                                         |
| `crates/app`  | `sikandar-app`: the tray panel (eframe/egui)                           |

Run these before committing:

```powershell
cargo fmt --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
```

UI changes follow the design system in [DESIGN.md](DESIGN.md).

### Icons

`sikandar.ico` and `sikandar-window.png` in `assets/icons` are generated from
`sikandar.png`. Sizes up to 40 px show only the face. Regenerate them after
changing the logo:

```powershell
cargo test -p sikandar-app -- --ignored write_icon_assets
```

### Fonts

The app uses Segoe UI Variable and Cascadia Mono from Windows. When they are
missing it falls back to the bundled [Inter](https://github.com/rsms/inter) and
[JetBrains Mono](https://github.com/JetBrains/JetBrainsMono), both under the SIL
Open Font License 1.1 (`assets/fonts/*-OFL.txt`).

## Limitations

Sikandar runs on Windows only. There is no installer, code signing or automatic
update yet.

## License

MIT
