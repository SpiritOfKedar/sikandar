# Sikandar

A Windows dev-port manager. See what is listening, which project it belongs to,
and kill it — from a tray panel or the terminal.

```
PORT   KIND  PROJECT          PID    PROCESS    UPTIME
3000   NEXT  notes-api        18272  node.exe   2m
4200   NG    roomies-admin    13656  node.exe   1m
5173   VITE  roomies-web      10872  node.exe   2m
8080   SPR   billing-service  11288  java.exe   2m
```

## Workspace

| Crate         | What                                                                   |
| ------------- | ---------------------------------------------------------------------- |
| `crates/core` | `sikandar-core`: scanning, process info, fingerprinting, project detection, tree kill |
| `crates/cli`  | `sikandar` and its alias `skd`                                         |
| `crates/app`  | `sikandar-app`: the tray panel (eframe/egui)                           |

Requires Windows 10 or later and a stable Rust toolchain (MSRV 1.85).

```powershell
cargo build --release
```

## CLI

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

## Tray panel

Run `sikandar-app`. Click the tray icon or press **Ctrl+Alt+P** to toggle the
panel; starting `sikandar-app` again also opens it. `sikandar-app --show` opens
the panel on a first start too. The compact panel sits above the tray, can be
resized from its top and left edges, and hides when it loses focus.

**Full screen** (F11 or the corner button) fills the monitor's work area with
a table — port, name, kind, process, PID, address, memory, CPU, uptime — and a
detail pane for the selected port with its command line, paths and actions.
It stays open when another window takes focus; the hotkey brings it back.

| Key            | Action                                              |
| -------------- | --------------------------------------------------- |
| type           | search; an exact port number selects it             |
| ↑ / ↓          | move selection                                      |
| Enter          | open `http://localhost:<port>`                      |
| Ctrl+O         | open the project folder                             |
| Ctrl+C         | copy the URL                                        |
| Del / Ctrl+K   | stop (press twice within 3s to confirm)             |
| F11            | full screen on / off                                |
| Esc            | clear the search, then leave full screen, then hide |

### Search

Space-separated terms; a row must match all of them. Case does not matter.

| Term                              | Matches                                                  |
| --------------------------------- | -------------------------------------------------------- |
| `web`                             | port, project, kind, process, command line or path       |
| `517`, `:5173`                    | ports containing the digits, or that exact PID           |
| `3000-3999`, `>8000`, `<=1024`    | port ranges                                              |
| `kind:` `project:` `proc:` `pid:` `port:` `cmd:` `path:` | that field only (`k:` `p:` `pr:` for short) |
| `is:dev`, `is:admin`, `is:system` | recognised dev servers, needs elevation, system          |
| `-term`                           | excludes what `term` matches                             |

Rows with a shield need elevation; confirming Kill on them offers to relaunch
Sikandar as administrator. The tray menu toggles system processes and
starting with Windows (`HKCU\…\Run`).

The panel polls every 2s while visible and every 10s while hidden, on a
background thread.

**Appearance** — System (follow the Windows app theme), Light or Dark. Switch
it with the sun/moon button in the footer (it cycles through the three) or from
the tray menu's *Appearance* submenu. The choice is saved in
`HKCU\Software\Sikandar` (`Appearance`) and applies right away.

On Windows 11 the panel sits on the system Acrylic material (Mica in full
screen) and falls back to an opaque background elsewhere. Selection, hover,
the switch and the panel's entrance move on critically damped springs, which
start from wherever the motion currently is, so a new target mid-flight
redirects it smoothly (`crates/app/src/motion.rs`). With *Animation effects*
turned off in Windows settings, everything jumps instead.

## How it works

- **Sockets** — `netstat2` (IP Helper API). IPv4 and IPv6 sockets of the same
  port and process are merged into one row.
- **Processes** — `sysinfo`, with static details cached per
  `(pid, start time)`. Processes in session 0 count as system.
- **Kind** — a rule table matching executable names and command lines
  (`crates/core/src/fingerprint.rs`); the first match wins.
- **Project** — walks up from the working directory (or a script path in the
  command line) to the nearest `package.json`, `pom.xml`, `build.gradle`,
  `Cargo.toml`, `pyproject.toml` or `manage.py`.
- **Kill** — re-checks the process start time to guard against PID reuse,
  terminates descendants leaves-first and then the root, and re-scans until
  the port is released. Access denied is reported separately from other
  failures.

## Assets

`assets/icons/sikandar.png` is the logo. `sikandar.ico` (embedded in
`sikandar-app.exe` and shown in the tray) and `sikandar-window.png` are made
from it; sizes up to 40 px show only the face. After changing the logo,
regenerate them with:

```powershell
cargo test -p sikandar-app -- --ignored write_icon_assets
```

UI text and numbers use Segoe UI Variable and command lines use Cascadia Mono,
both loaded from
`C:\Windows\Fonts`. When they are missing, the bundled
[Inter](https://github.com/rsms/inter) 4.1 and
[JetBrains Mono](https://github.com/JetBrains/JetBrainsMono) 2.304 variable
fonts in `assets/fonts` are used instead. Both are under the SIL Open Font
License 1.1 (`assets/fonts/*-OFL.txt`).

## Development

UI changes follow the design system in [DESIGN.md](DESIGN.md): its principles,
spring motion, materials and the tokens in `crates/app/src/theme.rs`, plus a
review checklist.

```powershell
cargo fmt --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
```

## Docker

Ports published by Docker Desktop containers (`-p 5432:5432`) are held on
Windows by Docker's backend, so Sikandar asks `docker ps` which container
published each one and shows the container name and image instead of
`com.docker.backend`. Stop runs `docker stop <container>`; it never kills
Docker's engine, which would take every container down. Search matches
container names and images (`p:postgres`). When Docker is not running, these
ports simply show without container names.

## Not yet

macOS/Linux, toasts, a settings window, an installer,
code signing and auto-update are not implemented (`TODO(v2)` in the source).
