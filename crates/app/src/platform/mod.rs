//! OS integration. Only Windows is supported.
// TODO(v2): macOS/Linux implementations of this module.

#[cfg(windows)]
mod windows;

#[cfg(windows)]
pub use self::windows::*;
