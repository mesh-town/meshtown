//! Opens a link in the system browser. Each OS uses its own call; no shared HTTP client.

/// Opens `url` in the default browser. The error text never contains the link.
pub fn open(url: &str) -> Result<(), String> {
    open_with(url, open_os)
}

/// The same with a replaceable system call: `spawn` runs only for a plain web link.
fn open_with(url: &str, spawn: impl FnOnce(&str) -> Result<(), String>) -> Result<(), String> {
    if !crate::nav::is_web_link(url) {
        return Err("not a web link".to_string());
    }
    spawn(url)
}

#[cfg(not(windows))]
fn open_os(url: &str) -> Result<(), String> {
    use std::process::{Command, Stdio};

    let program = if cfg!(target_os = "macos") {
        "open"
    } else {
        "xdg-open"
    };
    let mut child = Command::new(program)
        .arg(url)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| e.to_string())?;
    // A reaper thread: no zombie process stays behind.
    std::thread::spawn(move || {
        let _ = child.wait();
    });
    Ok(())
}

#[cfg(windows)]
fn open_os(url: &str) -> Result<(), String> {
    use std::os::windows::ffi::OsStrExt;

    use windows_sys::Win32::UI::Shell::ShellExecuteW;
    use windows_sys::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;

    fn wide(s: &str) -> Vec<u16> {
        std::ffi::OsStr::new(s)
            .encode_wide()
            .chain(std::iter::once(0))
            .collect()
    }

    let operation = wide("open");
    let file = wide(url);
    // SAFETY: both strings are valid NUL-terminated UTF-16 buffers that live until the end of the call;
    // the other parameters are null per the ShellExecuteW documentation.
    let result = unsafe {
        ShellExecuteW(
            std::ptr::null_mut(),
            operation.as_ptr(),
            file.as_ptr(),
            std::ptr::null(),
            std::ptr::null(),
            SW_SHOWNORMAL,
        )
    };
    if (result as isize) > 32 {
        Ok(())
    } else {
        Err(format!("ShellExecuteW returned {}", result as isize))
    }
}

#[cfg(test)]
#[path = "browser_tests.rs"]
mod tests;
