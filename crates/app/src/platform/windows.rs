//! Win32 pieces the cross-platform crates do not cover: theme detection, DWM
//! window styling, tray-anchored positioning, shell integration, autostart,
//! elevation and single-instance locking.

use std::ffi::c_void;
use std::mem::size_of;

use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use windows::core::{w, HSTRING, PCWSTR};
use windows::Win32::Foundation::{
    CloseHandle, GetLastError, LocalFree, COLORREF, ERROR_ALREADY_EXISTS, HANDLE, HLOCAL, HWND,
    POINT, RECT, WAIT_OBJECT_0,
};
use windows::Win32::Graphics::Dwm::{
    DwmSetWindowAttribute, DWMSBT_MAINWINDOW, DWMSBT_TRANSIENTWINDOW, DWMWA_BORDER_COLOR,
    DWMWA_SYSTEMBACKDROP_TYPE, DWMWA_USE_IMMERSIVE_DARK_MODE, DWMWA_WINDOW_CORNER_PREFERENCE,
    DWMWCP_DONOTROUND, DWMWCP_ROUND,
};
use windows::Win32::Graphics::Gdi::{
    GetMonitorInfoW, MonitorFromPoint, MonitorFromWindow, MONITORINFO, MONITOR_DEFAULTTONEAREST,
};
use windows::Win32::Security::Authorization::{
    ConvertStringSecurityDescriptorToSecurityDescriptorW, SDDL_REVISION_1,
};
use windows::Win32::Security::{PSECURITY_DESCRIPTOR, SECURITY_ATTRIBUTES};
use windows::Win32::System::Registry::{
    RegDeleteKeyValueW, RegGetValueW, RegSetKeyValueW, HKEY_CURRENT_USER, REG_SZ, RRF_RT_REG_DWORD,
    RRF_RT_REG_SZ,
};
use windows::Win32::System::Threading::{
    CreateEventW, CreateMutexW, OpenEventW, SetEvent, WaitForSingleObject, EVENT_MODIFY_STATE,
    INFINITE,
};
use windows::Win32::UI::Shell::ShellExecuteW;
use windows::Win32::UI::WindowsAndMessaging::{
    AllowSetForegroundWindow, GetCursorPos, GetWindowRect, IsIconic, SetForegroundWindow,
    SetWindowPos, ShowWindow, SystemParametersInfoW, ASFW_ANY, HWND_NOTOPMOST, HWND_TOPMOST,
    SPI_GETCLIENTAREAANIMATION, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SWP_NOZORDER, SW_RESTORE,
    SW_SHOWNORMAL, SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS,
};

use crate::theme::Rgb;

const PERSONALIZE_KEY: PCWSTR = w!(r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize");
const RUN_KEY: PCWSTR = w!(r"Software\Microsoft\Windows\CurrentVersion\Run");
const RUN_VALUE: PCWSTR = w!("Sikandar");
/// Sikandar's own settings.
const SETTINGS_KEY: PCWSTR = w!(r"Software\Sikandar");
/// Gap between the panel and the taskbar / screen edge, in logical pixels.
const EDGE_GAP: f32 = 12.0;

/// The native handle of the panel window.
#[derive(Debug, Clone, Copy)]
pub struct Window(HWND);

// SAFETY: an HWND is a plain identifier; every call made with it here is a
// thread-safe Win32 call.
unsafe impl Send for Window {}

impl Window {
    /// Extracts the HWND from an eframe creation context.
    pub fn from_handle(handle: &impl HasWindowHandle) -> Option<Self> {
        match handle.window_handle().ok()?.as_raw() {
            RawWindowHandle::Win32(h) => Some(Self(HWND(h.hwnd.get() as *mut c_void))),
            _ => None,
        }
    }

    /// Asks DWM for Windows 11 rounded corners and a 1px border in `border`.
    /// Returns false when DWM cannot draw the border (Windows 10), in which case
    /// the UI draws its own.
    pub fn apply_chrome(self, border: Rgb) -> bool {
        self.set_rounded(true);
        self.set_border_color(border)
    }

    /// Puts a Windows 11 system material behind the window: Acrylic for the
    /// floating panel, Mica when it fills the screen. `dark` picks the dark
    /// variant. Returns false where unsupported (Windows 10), in which case the
    /// UI paints an opaque background.
    pub fn set_backdrop(self, backdrop: Backdrop, dark: bool) -> bool {
        let dark = i32::from(dark);
        let kind = match backdrop {
            Backdrop::Acrylic => DWMSBT_TRANSIENTWINDOW,
            Backdrop::Mica => DWMSBT_MAINWINDOW,
        };
        // SAFETY: valid HWND and pointers to correctly sized attribute values.
        unsafe {
            let _ = DwmSetWindowAttribute(
                self.0,
                DWMWA_USE_IMMERSIVE_DARK_MODE,
                std::ptr::from_ref(&dark).cast(),
                size_of_u32(&dark),
            );
            DwmSetWindowAttribute(
                self.0,
                DWMWA_SYSTEMBACKDROP_TYPE,
                std::ptr::from_ref(&kind).cast(),
                size_of_u32(&kind),
            )
        }
        .is_ok()
    }

    /// Rounded corners for the floating panel, square ones when it fills the screen.
    pub fn set_rounded(self, rounded: bool) {
        let corner = if rounded {
            DWMWCP_ROUND
        } else {
            DWMWCP_DONOTROUND
        };
        // SAFETY: valid HWND and a pointer to a correctly sized attribute value.
        unsafe {
            let _ = DwmSetWindowAttribute(
                self.0,
                DWMWA_WINDOW_CORNER_PREFERENCE,
                std::ptr::from_ref(&corner).cast(),
                size_of_u32(&corner),
            );
        }
    }

    /// Updates the DWM border colour. Returns false if unsupported.
    pub fn set_border_color(self, border: Rgb) -> bool {
        let color =
            COLORREF(u32::from(border.r) | u32::from(border.g) << 8 | u32::from(border.b) << 16);
        // SAFETY: valid HWND and a pointer to a COLORREF.
        unsafe {
            DwmSetWindowAttribute(
                self.0,
                DWMWA_BORDER_COLOR,
                std::ptr::from_ref(&color).cast(),
                size_of_u32(&color),
            )
        }
        .is_ok()
    }

    /// Moves the (hidden) panel next to the tray: above a bottom taskbar, below a
    /// top one, beside a vertical one. `anchor` is the tray icon rectangle in
    /// physical pixels; without one, the cursor position is used.
    pub fn place_near_tray(self, anchor: Option<PhysicalRect>) {
        let mut rect = RECT::default();
        // SAFETY: valid HWND and out pointer.
        if unsafe { GetWindowRect(self.0, &mut rect) }.is_err() {
            return;
        }
        let size = (rect.right - rect.left, rect.bottom - rect.top);
        let point = anchor.map_or_else(cursor_pos, |a| POINT {
            x: a.x + a.width / 2,
            y: a.y + a.height / 2,
        });
        let Some((monitor, work)) = monitor_at(point) else {
            return;
        };
        let gap = (EDGE_GAP * self.scale()).round() as i32;
        let (x, y) = anchor_position(monitor, work, point, size, gap);
        // SAFETY: valid HWND; only the position changes.
        unsafe {
            let _ = SetWindowPos(
                self.0,
                None,
                x,
                y,
                0,
                0,
                SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE,
            );
        }
    }

    /// Moves the window to the middle of the work area of the monitor the
    /// pointer is on.
    pub fn place_center(self) {
        let (Some(rect), Some((_, work))) = (self.rect(), monitor_at(cursor_pos())) else {
            return;
        };
        let (x, y) = center_position(work, (rect.width, rect.height));
        self.set_rect(PhysicalRect { x, y, ..rect });
    }

    /// Moves the window so the pointer holds it in the middle, `grip_y` logical
    /// pixels below its top edge.
    pub fn place_under_cursor(self, grip_y: f32) {
        let Some(rect) = self.rect() else {
            return;
        };
        let cursor = cursor_pos();
        self.set_rect(PhysicalRect {
            x: cursor.x - rect.width / 2,
            y: cursor.y - (grip_y * self.scale()).round() as i32,
            ..rect
        });
    }

    /// Brings the panel to the foreground so it receives keyboard input.
    pub fn bring_to_front(self) {
        // SAFETY: valid HWND.
        unsafe {
            let _ = SetForegroundWindow(self.0);
        }
    }

    /// Whether the window is minimised.
    pub fn is_minimized(self) -> bool {
        // SAFETY: valid HWND.
        unsafe { IsIconic(self.0) }.as_bool()
    }

    /// Undoes a minimise; nothing happens if the window is not minimised.
    pub fn restore(self) {
        if self.is_minimized() {
            // SAFETY: valid HWND.
            unsafe {
                let _ = ShowWindow(self.0, SW_RESTORE);
            }
        }
    }

    /// Lifts the window above the others without keeping it there. Works even
    /// when Windows refuses to give it the foreground.
    pub fn raise(self) {
        for order in [HWND_TOPMOST, HWND_NOTOPMOST] {
            // SAFETY: valid HWND; only the z-order changes.
            unsafe {
                let _ = SetWindowPos(
                    self.0,
                    Some(order),
                    0,
                    0,
                    0,
                    0,
                    SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
                );
            }
        }
    }

    /// The window rectangle.
    pub fn rect(self) -> Option<PhysicalRect> {
        let mut rect = RECT::default();
        // SAFETY: valid HWND and out pointer.
        unsafe { GetWindowRect(self.0, &mut rect) }.ok()?;
        Some(PhysicalRect::from(rect))
    }

    /// Moves and resizes the window.
    pub fn set_rect(self, r: PhysicalRect) {
        // SAFETY: valid HWND; position and size only.
        unsafe {
            let _ = SetWindowPos(
                self.0,
                None,
                r.x,
                r.y,
                r.width,
                r.height,
                SWP_NOZORDER | SWP_NOACTIVATE,
            );
        }
    }

    /// The work area (the screen minus the taskbar) of the window's monitor.
    pub fn work_area(self) -> Option<PhysicalRect> {
        let mut info = MONITORINFO {
            cbSize: size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        // SAFETY: valid HWND, then a valid monitor handle and out pointer.
        let ok = unsafe {
            let monitor = MonitorFromWindow(self.0, MONITOR_DEFAULTTONEAREST);
            GetMonitorInfoW(monitor, &mut info).as_bool()
        };
        ok.then(|| PhysicalRect::from(info.rcWork))
    }

    /// DPI scale of the monitor the window is on (1.0 = 96 DPI).
    fn scale(self) -> f32 {
        // SAFETY: valid HWND.
        let monitor = unsafe { MonitorFromWindow(self.0, MONITOR_DEFAULTTONEAREST) };
        let (mut dpi_x, mut dpi_y) = (96u32, 96u32);
        // SAFETY: valid monitor handle and out pointers.
        let _ = unsafe {
            windows::Win32::UI::HiDpi::GetDpiForMonitor(
                monitor,
                windows::Win32::UI::HiDpi::MDT_EFFECTIVE_DPI,
                &mut dpi_x,
                &mut dpi_y,
            )
        };
        dpi_x as f32 / 96.0
    }
}

/// A Windows 11 system material.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Backdrop {
    /// Blurred desktop, for transient surfaces such as the tray panel.
    Acrylic,
    /// Wallpaper-tinted, for long-lived windows such as full screen.
    Mica,
}

/// Whether Windows animations are on (Settings, Accessibility, Visual effects).
/// When off, the panel jumps instead of animating.
pub fn animations_enabled() -> bool {
    let mut enabled: i32 = 1;
    // SAFETY: SPI_GETCLIENTAREAANIMATION writes one BOOL to the pointer.
    let ok = unsafe {
        SystemParametersInfoW(
            SPI_GETCLIENTAREAANIMATION,
            0,
            Some(std::ptr::from_mut(&mut enabled).cast()),
            SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0),
        )
    };
    ok.is_err() || enabled != 0
}

/// A rectangle in physical screen pixels.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PhysicalRect {
    /// Left edge.
    pub x: i32,
    /// Top edge.
    pub y: i32,
    /// Width.
    pub width: i32,
    /// Height.
    pub height: i32,
}

impl From<RECT> for PhysicalRect {
    fn from(r: RECT) -> Self {
        Self {
            x: r.left,
            y: r.top,
            width: r.right - r.left,
            height: r.bottom - r.top,
        }
    }
}

/// Where the taskbar sits, inferred from the monitor and work-area rectangles.
fn anchor_position(
    monitor: RECT,
    work: RECT,
    point: POINT,
    size: (i32, i32),
    gap: i32,
) -> (i32, i32) {
    let (w, h) = size;
    let clamp_x = |x: i32| x.clamp(work.left + gap, (work.right - w - gap).max(work.left + gap));
    let clamp_y = |y: i32| y.clamp(work.top + gap, (work.bottom - h - gap).max(work.top + gap));
    if work.top > monitor.top {
        (clamp_x(point.x - w / 2), work.top + gap)
    } else if work.left > monitor.left {
        (work.left + gap, clamp_y(point.y - h / 2))
    } else if work.right < monitor.right {
        (work.right - w - gap, clamp_y(point.y - h / 2))
    } else {
        // Bottom taskbar, or an auto-hidden one: bottom-right above the icon.
        (clamp_x(point.x - w / 2), work.bottom - h - gap)
    }
}

/// Where a window of `size` is centred in `work`. One that does not fit keeps
/// its top left corner, and so its search bar, on screen.
fn center_position(work: RECT, (w, h): (i32, i32)) -> (i32, i32) {
    let x = work.left + (work.right - work.left - w) / 2;
    let y = work.top + (work.bottom - work.top - h) / 2;
    (x.max(work.left), y.max(work.top))
}

/// The monitor and work-area rectangles of the monitor nearest to `point`.
fn monitor_at(point: POINT) -> Option<(RECT, RECT)> {
    let mut info = MONITORINFO {
        cbSize: size_of::<MONITORINFO>() as u32,
        ..Default::default()
    };
    // SAFETY: plain monitor queries with a valid out pointer.
    let ok = unsafe {
        let monitor = MonitorFromPoint(point, MONITOR_DEFAULTTONEAREST);
        GetMonitorInfoW(monitor, &mut info).as_bool()
    };
    ok.then_some((info.rcMonitor, info.rcWork))
}

fn cursor_pos() -> POINT {
    let mut p = POINT::default();
    // SAFETY: valid out pointer.
    let _ = unsafe { GetCursorPos(&mut p) };
    p
}

fn size_of_u32<T>(_: &T) -> u32 {
    size_of::<T>() as u32
}

fn read_personalize_flag(value: PCWSTR) -> Option<bool> {
    let mut data = 0u32;
    let mut len = size_of::<u32>() as u32;
    // SAFETY: the buffer is a u32 and `len` holds its size.
    let status = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            PERSONALIZE_KEY,
            value,
            RRF_RT_REG_DWORD,
            None,
            Some(std::ptr::from_mut(&mut data).cast()),
            Some(&mut len),
        )
    };
    status.is_ok().then_some(data != 0)
}

/// Whether apps should use the light theme (`AppsUseLightTheme`). Defaults to dark.
pub fn apps_use_light_theme() -> bool {
    read_personalize_flag(w!("AppsUseLightTheme")).unwrap_or(false)
}

/// Opens a URL or folder with its default handler.
pub fn shell_open(target: &str) -> bool {
    shell_execute(w!("open"), target, None)
}

fn shell_execute(verb: PCWSTR, file: &str, params: Option<&str>) -> bool {
    let file = HSTRING::from(file);
    let params = params.map(HSTRING::from);
    let params_ptr = params
        .as_ref()
        .map_or(PCWSTR::null(), |p| PCWSTR(p.as_ptr()));
    // SAFETY: all strings are NUL-terminated and outlive the call.
    let result =
        unsafe { ShellExecuteW(None, verb, &file, params_ptr, PCWSTR::null(), SW_SHOWNORMAL) };
    // ShellExecute returns a value greater than 32 on success.
    result.0 as usize > 32
}

/// Starts this executable again with the `runas` verb (UAC prompt). Returns
/// false if the user declined or the launch failed.
pub fn relaunch_as_admin() -> bool {
    let Ok(exe) = std::env::current_exe() else {
        return false;
    };
    shell_execute(w!("runas"), &exe.to_string_lossy(), Some(RELAUNCH_ARG))
}

/// Command-line flag telling a fresh instance to open the panel immediately.
pub const SHOW_ON_START_ARG: &str = "--show";

/// Command-line flag for the elevated copy started by [`relaunch_as_admin`]: it
/// waits for the previous instance to exit, then opens the panel.
pub const RELAUNCH_ARG: &str = "--relaunch";

/// Whether Sikandar is registered to start with Windows.
pub fn autostart_enabled() -> bool {
    let mut len = 0u32;
    // SAFETY: a size query with no buffer.
    let status = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            RUN_KEY,
            RUN_VALUE,
            RRF_RT_REG_SZ,
            None,
            None,
            Some(&mut len),
        )
    };
    status.is_ok()
}

/// Reads a string setting from `HKCU\Software\Sikandar`.
pub fn read_setting(name: &str) -> Option<String> {
    let name = HSTRING::from(name);
    let mut buffer = [0u16; 128];
    let mut len = (buffer.len() * size_of::<u16>()) as u32;
    // SAFETY: `buffer` is writable for `len` bytes; names are NUL-terminated.
    let status = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            SETTINGS_KEY,
            &name,
            RRF_RT_REG_SZ,
            None,
            Some(buffer.as_mut_ptr().cast()),
            Some(&mut len),
        )
    };
    if status.is_err() {
        return None;
    }
    let chars = (len as usize / size_of::<u16>()).min(buffer.len());
    let text = String::from_utf16_lossy(&buffer[..chars]);
    Some(text.trim_end_matches('\0').to_owned())
}

/// Writes a string setting to `HKCU\Software\Sikandar`, creating the key.
pub fn write_setting(name: &str, value: &str) -> bool {
    let name = HSTRING::from(name);
    let data: Vec<u16> = value.encode_utf16().chain(std::iter::once(0)).collect();
    // SAFETY: `data` is a NUL-terminated UTF-16 buffer of the given byte length.
    let status = unsafe {
        RegSetKeyValueW(
            HKEY_CURRENT_USER,
            SETTINGS_KEY,
            &name,
            REG_SZ.0,
            Some(data.as_ptr().cast()),
            (data.len() * size_of::<u16>()) as u32,
        )
    };
    status.is_ok()
}

/// Registers or unregisters Sikandar in the current user's `Run` key.
pub fn set_autostart(enabled: bool) -> bool {
    if !enabled {
        // SAFETY: constant, NUL-terminated key and value names.
        let status = unsafe { RegDeleteKeyValueW(HKEY_CURRENT_USER, RUN_KEY, RUN_VALUE) };
        return status.is_ok();
    }
    let Ok(exe) = std::env::current_exe() else {
        return false;
    };
    let command: Vec<u16> = format!("\"{}\"", exe.display())
        .encode_utf16()
        .chain(std::iter::once(0))
        .collect();
    // SAFETY: `command` is a NUL-terminated UTF-16 buffer of the given byte length.
    let status = unsafe {
        RegSetKeyValueW(
            HKEY_CURRENT_USER,
            RUN_KEY,
            RUN_VALUE,
            REG_SZ.0,
            Some(command.as_ptr().cast()),
            (command.len() * size_of::<u16>()) as u32,
        )
    };
    status.is_ok()
}

/// Held for the lifetime of the process to keep other instances out.
pub struct InstanceLock(HANDLE);

impl Drop for InstanceLock {
    fn drop(&mut self) {
        // SAFETY: the handle came from CreateMutexW and is closed once.
        unsafe {
            let _ = CloseHandle(self.0);
        }
    }
}

/// Takes the per-user single-instance lock. `None` if another instance holds it.
pub fn single_instance() -> Option<InstanceLock> {
    // SAFETY: constant, NUL-terminated mutex name.
    let handle = unsafe { CreateMutexW(None, false, w!("Local\\Sikandar.Panel")) }.ok()?;
    // SAFETY: reads the calling thread's last-error value.
    if unsafe { GetLastError() } == ERROR_ALREADY_EXISTS {
        // SAFETY: the handle is valid and owned here.
        unsafe {
            let _ = CloseHandle(handle);
        }
        return None;
    }
    Some(InstanceLock(handle))
}

const SHOW_EVENT: PCWSTR = w!("Local\\Sikandar.Show");

/// Lets a second launch ask this instance to open its panel.
pub struct ShowSignal(HANDLE);

// SAFETY: event handles may be used from any thread.
unsafe impl Send for ShowSignal {}

impl Drop for ShowSignal {
    fn drop(&mut self) {
        // SAFETY: the handle came from CreateEventW and is closed once.
        unsafe {
            let _ = CloseHandle(self.0);
        }
    }
}

impl ShowSignal {
    /// Creates the signal. A request sent before [`Self::wait`] is kept.
    pub fn create() -> Option<Self> {
        Self::create_named(SHOW_EVENT)
    }

    fn create_named(name: PCWSTR) -> Option<Self> {
        let mut descriptor = PSECURITY_DESCRIPTOR::default();
        // Interactive users may set the event and nothing else. The medium
        // label keeps that working when this instance is elevated and the
        // second launch is not.
        // SAFETY: constant SDDL and a valid out pointer.
        unsafe {
            ConvertStringSecurityDescriptorToSecurityDescriptorW(
                w!("D:(A;;0x0002;;;IU)S:(ML;;NW;;;ME)"),
                SDDL_REVISION_1,
                &mut descriptor,
                None,
            )
        }
        .ok()?;
        let attributes = SECURITY_ATTRIBUTES {
            nLength: size_of::<SECURITY_ATTRIBUTES>() as u32,
            lpSecurityDescriptor: descriptor.0,
            bInheritHandle: false.into(),
        };
        // SAFETY: `attributes` and `name` are valid for the call; the descriptor
        // was allocated by the conversion above and is freed once, after use.
        let handle = unsafe {
            let handle = CreateEventW(Some(&attributes), false, false, name);
            let _ = LocalFree(Some(HLOCAL(descriptor.0)));
            handle
        };
        handle.ok().map(Self)
    }

    /// Blocks until another launch asks for the panel. False if waiting failed.
    pub fn wait(&self) -> bool {
        self.wait_for(INFINITE)
    }

    fn wait_for(&self, millis: u32) -> bool {
        // SAFETY: the handle is valid while `self` lives.
        unsafe { WaitForSingleObject(self.0, millis) == WAIT_OBJECT_0 }
    }
}

/// Asks the running instance to open its panel. False if it cannot be reached.
pub fn show_running_instance() -> bool {
    // This process was just started by the user, so it may take the foreground;
    // pass that right on, or Windows would keep the panel behind.
    // SAFETY: no preconditions.
    unsafe {
        let _ = AllowSetForegroundWindow(ASFW_ANY);
    }
    signal_named(SHOW_EVENT)
}

fn signal_named(name: PCWSTR) -> bool {
    // SAFETY: NUL-terminated name; the handle is closed once, after use.
    unsafe {
        let Ok(handle) = OpenEventW(EVENT_MODIFY_STATE, false, name) else {
            return false;
        };
        let signalled = SetEvent(handle).is_ok();
        let _ = CloseHandle(handle);
        signalled
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const MONITOR: RECT = RECT {
        left: 0,
        top: 0,
        right: 1920,
        bottom: 1080,
    };
    const SIZE: (i32, i32) = (440, 580);

    #[test]
    fn show_signal_is_delivered_once_and_kept_until_waited_for() {
        let name = w!("Local\\Sikandar.Show.Test");
        assert!(!signal_named(name));
        let Some(signal) = ShowSignal::create_named(name) else {
            panic!("creating the event failed");
        };
        assert!(!signal.wait_for(0));
        assert!(signal_named(name));
        assert!(signal.wait_for(0));
        assert!(!signal.wait_for(0));
    }

    #[test]
    fn bottom_taskbar_places_panel_above_icon_clamped_to_right_edge() {
        let work = RECT {
            bottom: 1032,
            ..MONITOR
        };
        let (x, y) = anchor_position(MONITOR, work, POINT { x: 1880, y: 1050 }, SIZE, 12);
        assert_eq!((x, y), (1920 - 440 - 12, 1032 - 580 - 12));
    }

    #[test]
    fn launched_window_is_centred_and_keeps_its_top_left_on_screen() {
        let work = RECT {
            bottom: 1032,
            ..MONITOR
        };
        assert_eq!(center_position(work, (440, 580)), (740, 226));
        assert_eq!(center_position(work, (2000, 1200)), (0, 0));
    }

    #[test]
    fn top_taskbar_places_panel_below() {
        let work = RECT { top: 48, ..MONITOR };
        let (_, y) = anchor_position(MONITOR, work, POINT { x: 1000, y: 20 }, SIZE, 12);
        assert_eq!(y, 60);
    }

    #[test]
    fn left_taskbar_places_panel_beside() {
        let work = RECT {
            left: 48,
            ..MONITOR
        };
        let (x, _) = anchor_position(MONITOR, work, POINT { x: 20, y: 900 }, SIZE, 12);
        assert_eq!(x, 60);
    }
}
