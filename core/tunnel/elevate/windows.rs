//! Windows: `ShellExecuteExW` with the `runas` verb, which shows the UAC prompt.

#![cfg(target_os = "windows")]

use std::os::windows::ffi::OsStrExt;
use std::path::Path;

use windows_sys::Win32::Foundation::GetLastError;
use windows_sys::Win32::System::Com::{
    CoInitializeEx, CoUninitialize, COINIT_APARTMENTTHREADED, COINIT_DISABLE_OLE1DDE,
};
use windows_sys::Win32::UI::Shell::{
    ShellExecuteExW, SEE_MASK_FLAG_NO_UI, SEE_MASK_NOASYNC, SHELLEXECUTEINFOW,
};
use windows_sys::Win32::UI::WindowsAndMessaging::SW_HIDE;

use super::command::{windows_failure, windows_params, ElevateError};

fn wide(s: &std::ffi::OsStr) -> Vec<u16> {
    s.encode_wide().chain(std::iter::once(0)).collect()
}

/// The `fMask` of the call: no error windows of the shell (a failure comes back as an error code; the UAC
/// prompt itself is not affected), and the call finishes before it returns, as it must on a thread that may exit.
pub(super) fn shell_execute_mask() -> u32 {
    SEE_MASK_FLAG_NO_UI | SEE_MASK_NOASYNC
}

/// COM is initialised for the call, as the shell documentation asks; the guard undoes it only when it succeeded.
struct ComScope(bool);

impl ComScope {
    fn enter() -> Self {
        // SAFETY: a null reserved pointer and valid flags; the result is checked.
        let hr = unsafe {
            CoInitializeEx(
                std::ptr::null(),
                (COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE) as u32,
            )
        };
        Self(hr >= 0)
    }
}

impl Drop for ComScope {
    fn drop(&mut self) {
        if self.0 {
            // SAFETY: paired with the successful `CoInitializeEx` of `enter` on this thread.
            unsafe { CoUninitialize() };
        }
    }
}

/// `argv` starts with the subcommand name, which is part of the parameters, not the program.
pub(super) fn spawn(exe: &Path, argv: &[String]) -> Result<(), ElevateError> {
    let verb = wide("runas".as_ref());
    let file = wide(exe.as_os_str());
    let params = wide(windows_params(argv).as_ref());
    // SAFETY: an all-zero SHELLEXECUTEINFOW is valid (null pointers, zero flags); the strings outlive the call.
    let mut info: SHELLEXECUTEINFOW = unsafe { std::mem::zeroed() };
    info.cbSize = std::mem::size_of::<SHELLEXECUTEINFOW>() as u32;
    info.fMask |= shell_execute_mask();
    info.lpVerb = verb.as_ptr();
    info.lpFile = file.as_ptr();
    info.lpParameters = params.as_ptr();
    info.nShow = SW_HIDE;
    let _com = ComScope::enter();
    // SAFETY: `info` is fully initialised and its pointers are valid NUL-terminated wide strings.
    match unsafe { ShellExecuteExW(&mut info) } {
        0 => Err(windows_failure(unsafe { GetLastError() })),
        _ => Ok(()),
    }
}
