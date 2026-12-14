//! Thin OS layer for what `sysinfo` does not expose: terminating a process with
//! a precise error, probing terminate rights, and checking elevation.

/// Why a process could not be terminated.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum TerminateError {
    /// The process does not exist any more.
    Gone,
    /// The caller lacks rights; elevation is required.
    AccessDenied,
    /// Any other OS failure.
    Other(String),
}

#[cfg(windows)]
mod imp {
    use std::ffi::c_void;
    use std::mem::size_of;

    use windows::Win32::Foundation::{
        CloseHandle, ERROR_ACCESS_DENIED, ERROR_INVALID_PARAMETER, HANDLE, WAIT_OBJECT_0,
    };
    use windows::Win32::Security::{
        GetTokenInformation, TokenElevation, TOKEN_ELEVATION, TOKEN_QUERY,
    };
    use windows::Win32::System::Threading::{
        GetCurrentProcess, OpenProcess, OpenProcessToken, TerminateProcess, WaitForSingleObject,
        PROCESS_ACCESS_RIGHTS, PROCESS_SYNCHRONIZE, PROCESS_TERMINATE,
    };

    use windows::Win32::System::RemoteDesktop::ProcessIdToSessionId;

    use super::TerminateError;

    /// How long to wait for a terminated process to actually exit.
    const EXIT_WAIT_MS: u32 = 3_000;

    struct OwnedHandle(HANDLE);

    impl Drop for OwnedHandle {
        fn drop(&mut self) {
            // SAFETY: the handle was returned by a successful Open* call and is closed once.
            unsafe {
                let _ = CloseHandle(self.0);
            }
        }
    }

    fn classify(err: &windows::core::Error) -> TerminateError {
        let code = err.code();
        if code == ERROR_ACCESS_DENIED.to_hresult() {
            TerminateError::AccessDenied
        } else if code == ERROR_INVALID_PARAMETER.to_hresult() {
            TerminateError::Gone
        } else {
            TerminateError::Other(err.message())
        }
    }

    fn open(pid: u32, access: PROCESS_ACCESS_RIGHTS) -> Result<OwnedHandle, TerminateError> {
        // SAFETY: OpenProcess has no memory-safety preconditions.
        unsafe { OpenProcess(access, false, pid) }
            .map(OwnedHandle)
            .map_err(|e| classify(&e))
    }

    fn has_exited(handle: &OwnedHandle, timeout_ms: u32) -> bool {
        // SAFETY: the handle is valid and was opened with SYNCHRONIZE.
        unsafe { WaitForSingleObject(handle.0, timeout_ms) == WAIT_OBJECT_0 }
    }

    pub(crate) fn terminate(pid: u32) -> Result<(), TerminateError> {
        let handle = open(pid, PROCESS_TERMINATE | PROCESS_SYNCHRONIZE)?;
        // SAFETY: the handle is valid and was opened with PROCESS_TERMINATE.
        if let Err(err) = unsafe { TerminateProcess(handle.0, 1) } {
            // A process that is already exiting reports access denied.
            if has_exited(&handle, 0) {
                return Ok(());
            }
            return Err(classify(&err));
        }
        if has_exited(&handle, EXIT_WAIT_MS) {
            Ok(())
        } else {
            Err(TerminateError::Other(
                "process did not exit in time".to_owned(),
            ))
        }
    }

    pub(crate) fn can_terminate(pid: u32) -> bool {
        open(pid, PROCESS_TERMINATE).is_ok()
    }

    pub(crate) fn session_id(pid: u32) -> Option<u32> {
        let mut session = 0u32;
        // SAFETY: `session` is a valid out pointer.
        unsafe { ProcessIdToSessionId(pid, &mut session) }
            .ok()
            .map(|()| session)
    }

    pub(crate) fn is_elevated() -> bool {
        let mut token = HANDLE::default();
        // SAFETY: GetCurrentProcess returns a pseudo-handle; `token` is a valid out pointer.
        if unsafe { OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token) }.is_err() {
            return false;
        }
        let token = OwnedHandle(token);
        let mut elevation = TOKEN_ELEVATION::default();
        let mut returned = 0u32;
        // SAFETY: the buffer is a properly sized and aligned TOKEN_ELEVATION.
        let ok = unsafe {
            GetTokenInformation(
                token.0,
                TokenElevation,
                Some(std::ptr::from_mut(&mut elevation).cast::<c_void>()),
                size_of::<TOKEN_ELEVATION>() as u32,
                &mut returned,
            )
        };
        ok.is_ok() && elevation.TokenIsElevated != 0
    }
}

#[cfg(not(windows))]
mod imp {
    // TODO(v2): macOS/Linux support (signals via sysinfo, `geteuid` for elevation).
    use super::TerminateError;

    pub(crate) fn terminate(_pid: u32) -> Result<(), TerminateError> {
        Err(TerminateError::Other("unsupported platform".to_owned()))
    }

    pub(crate) fn can_terminate(_pid: u32) -> bool {
        false
    }

    pub(crate) fn session_id(_pid: u32) -> Option<u32> {
        None
    }

    pub(crate) fn is_elevated() -> bool {
        false
    }
}

/// Session 0 hosts Windows services; interactive logons use session 1 and up.
pub(crate) const SERVICE_SESSION: u32 = 0;

pub(crate) use imp::{can_terminate, session_id, terminate};

/// True when the current process runs with an elevated (administrator) token.
pub fn is_elevated() -> bool {
    imp::is_elevated()
}
