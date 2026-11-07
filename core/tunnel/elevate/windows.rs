//! Windows: `ShellExecuteExW` with the `runas` verb, which shows the UAC prompt.

#![cfg(target_os = "windows")]

use std::os::windows::ffi::OsStrExt;
use std::path::Path;

use windows_sys::Win32::Foundation::GetLastError;
use windows_sys::Win32::UI::Shell::{ShellExecuteExW, SHELLEXECUTEINFOW};
use windows_sys::Win32::UI::WindowsAndMessaging::SW_HIDE;

use super::command::{windows_failure, windows_params, ElevateError};

fn wide(s: &std::ffi::OsStr) -> Vec<u16> {
    s.encode_wide().chain(std::iter::once(0)).collect()
}

/// `argv` starts with the subcommand name, which is part of the parameters, not the program.
pub(super) fn spawn(exe: &Path, argv: &[String]) -> Result<(), ElevateError> {
    let verb = wide("runas".as_ref());
    let file = wide(exe.as_os_str());
    let params = wide(windows_params(argv).as_ref());
    // SAFETY: an all-zero SHELLEXECUTEINFOW is valid (null pointers, zero flags); the strings outlive the call.
    let mut info: SHELLEXECUTEINFOW = unsafe { std::mem::zeroed() };
    info.cbSize = std::mem::size_of::<SHELLEXECUTEINFOW>() as u32;
    info.lpVerb = verb.as_ptr();
    info.lpFile = file.as_ptr();
    info.lpParameters = params.as_ptr();
    info.nShow = SW_HIDE;
    // SAFETY: `info` is fully initialised and its pointers are valid NUL-terminated wide strings.
    match unsafe { ShellExecuteExW(&mut info) } {
        0 => Err(windows_failure(unsafe { GetLastError() })),
        _ => Ok(()),
    }
}
