//! The executable's path of a process, with a short-lived cache by process id (an id can be reused).

use std::collections::HashMap;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use windows_sys::Win32::Foundation::CloseHandle;
use windows_sys::Win32::System::Threading::{
    OpenProcess, QueryFullProcessImageNameW, PROCESS_QUERY_LIMITED_INFORMATION,
};

/// How long a path stays trusted for its process id.
const KEEP: Duration = Duration::from_secs(60);

#[derive(Default)]
pub(super) struct ImageCache {
    seen: Mutex<HashMap<u32, (Instant, Option<String>)>>,
}

impl ImageCache {
    pub(super) fn image_of(&self, pid: u32) -> Option<String> {
        let mut seen = self.seen.lock().unwrap_or_else(|e| e.into_inner());
        if let Some((at, image)) = seen.get(&pid) {
            if at.elapsed() < KEEP {
                return image.clone();
            }
        }
        let image = query(pid);
        seen.retain(|_, (at, _)| at.elapsed() < KEEP);
        seen.insert(pid, (Instant::now(), image.clone()));
        image
    }
}

/// The full path of the process's executable; `None` if the process cannot be opened or is gone.
pub(crate) fn query(pid: u32) -> Option<String> {
    // SAFETY: the handle is checked and closed; the buffer is as long as the size we pass.
    unsafe {
        let process = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if process.is_null() {
            return None;
        }
        let mut buf = vec![0u16; 1024];
        let mut len = buf.len() as u32;
        let ok = QueryFullProcessImageNameW(process, 0, buf.as_mut_ptr(), &mut len);
        CloseHandle(process);
        (ok != 0).then(|| String::from_utf16_lossy(&buf[..len as usize]))
    }
}
