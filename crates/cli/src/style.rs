//! Terminal styling: dim secondary text, one colour for kind tags, red for
//! errors. Disabled when the stream is not a terminal or `NO_COLOR` is set.

use std::io::IsTerminal;

use comfy_table::{Attribute, Cell, Color};

/// Which standard stream a [`Style`] writes to.
#[derive(Debug, Clone, Copy)]
pub enum Stream {
    /// Standard output.
    Stdout,
    /// Standard error.
    Stderr,
}

/// Styling decisions for one output stream.
#[derive(Debug, Clone, Copy)]
pub struct Style {
    color: bool,
}

impl Style {
    /// Detects whether `stream` should be styled.
    pub fn detect(stream: Stream) -> Self {
        let is_tty = match stream {
            Stream::Stdout => std::io::stdout().is_terminal(),
            Stream::Stderr => std::io::stderr().is_terminal(),
        };
        let no_color = std::env::var_os("NO_COLOR").is_some_and(|v| !v.is_empty());
        let color = is_tty && !no_color && enable_ansi(stream);
        Self { color }
    }

    /// Secondary text.
    pub fn dim(self, text: &str) -> String {
        self.wrap(text, "2")
    }

    /// Emphasis.
    pub fn bold(self, text: &str) -> String {
        self.wrap(text, "1")
    }

    /// A kind tag such as `VITE`.
    pub fn tag(self, text: &str) -> String {
        self.wrap(text, "33")
    }

    /// Error text.
    pub fn error(self, text: &str) -> String {
        self.wrap(text, "1;31")
    }

    /// A table cell for secondary information.
    pub fn dim_cell(self, text: impl ToString) -> Cell {
        let cell = Cell::new(text);
        if self.color {
            cell.add_attribute(Attribute::Dim)
        } else {
            cell
        }
    }

    /// A table cell for a kind tag.
    pub fn tag_cell(self, text: impl ToString) -> Cell {
        let cell = Cell::new(text);
        if self.color {
            cell.fg(Color::DarkYellow)
        } else {
            cell
        }
    }

    fn wrap(self, text: &str, code: &str) -> String {
        if self.color {
            format!("\x1b[{code}m{text}\x1b[0m")
        } else {
            text.to_owned()
        }
    }
}

/// Turns on virtual-terminal processing so ANSI sequences render in classic
/// consoles. Returns false if the console refuses.
#[cfg(windows)]
fn enable_ansi(stream: Stream) -> bool {
    use windows::Win32::System::Console::{
        GetConsoleMode, GetStdHandle, SetConsoleMode, CONSOLE_MODE,
        ENABLE_VIRTUAL_TERMINAL_PROCESSING, STD_ERROR_HANDLE, STD_OUTPUT_HANDLE,
    };
    let which = match stream {
        Stream::Stdout => STD_OUTPUT_HANDLE,
        Stream::Stderr => STD_ERROR_HANDLE,
    };
    // SAFETY: plain Win32 calls on the process's own standard handle with a
    // valid out pointer.
    unsafe {
        let Ok(handle) = GetStdHandle(which) else {
            return false;
        };
        let mut mode = CONSOLE_MODE::default();
        if GetConsoleMode(handle, &mut mode).is_err() {
            return false;
        }
        mode.contains(ENABLE_VIRTUAL_TERMINAL_PROCESSING)
            || SetConsoleMode(handle, mode | ENABLE_VIRTUAL_TERMINAL_PROCESSING).is_ok()
    }
}

#[cfg(not(windows))]
fn enable_ansi(_stream: Stream) -> bool {
    true
}
