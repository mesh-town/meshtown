//! The node's allocator and the heap profile for the memory guard (`guard`).
//!
//! Why: when an exit node grows without a named owner, the heap profile at the moment of
//! `[guard]` names the allocation site. Only a build with the `heap-prof` feature on Linux installs jemalloc
//! (with `profiling`); profiling is switched on by an environment variable
//! `_RJEM_MALLOC_CONF=prof:true,prof_active:true,lg_prof_sample:19` (the `_rjem_` prefix is set by
//! `tikv-jemalloc-sys`), without it there is no overhead. Linux musl builds on aarch64 and x86_64 (router) install jemalloc without profiling and with a background
//! purge thread (the `mod on` below). Other builds (macOS, Windows, glibc, other router targets) don't change the allocator.
//! Links: `guard` calls `heap_prof_state` at startup and `heap_prof_dump` from the summary thread.

#[cfg(all(feature = "heap-prof", target_os = "linux"))]
mod on {
    use std::ffi::CString;
    use std::os::raw::c_char;

    use tikv_jemalloc_ctl::raw;

    #[global_allocator]
    static ALLOC: tikv_jemallocator::Jemalloc = tikv_jemallocator::Jemalloc;

    /// Whether the heap profile is on (`opt.prof`).
    fn enabled() -> bool {
        // SAFETY: `opt.prof` is a bool according to the jemalloc documentation.
        unsafe { raw::read::<bool>(b"opt.prof\0") }.unwrap_or(false)
    }

    pub(super) fn state() -> &'static str {
        match enabled() {
            true => "on",
            false => "off (no _RJEM_MALLOC_CONF)",
        }
    }

    pub(super) fn dump(path: &str) -> Result<(), String> {
        if !enabled() {
            return Err("profile is off (no _RJEM_MALLOC_CONF)".into());
        }
        let c = CString::new(path).map_err(|e| e.to_string())?;
        let ptr: *const c_char = c.as_ptr();
        // SAFETY: `prof.dump` takes a `const char *` — the path; the string lives until the call ends.
        unsafe { raw::write(b"prof.dump\0", ptr) }.map_err(|e| e.to_string())
    }
}

#[cfg(all(
    not(feature = "heap-prof"),
    target_os = "linux",
    target_env = "musl",
    any(target_arch = "aarch64", target_arch = "x86_64")
))]
mod on {
    use std::os::raw::c_char;

    use tikv_jemalloc_ctl::raw;

    #[global_allocator]
    static ALLOC: tikv_jemallocator::Jemalloc = tikv_jemallocator::Jemalloc;

    /// Pointer to a C string, wrapped so that it can live in a `static`.
    #[repr(transparent)]
    pub struct ConfPtr(*const c_char);

    // SAFETY: the pointer refers to an immutable static string.
    unsafe impl Sync for ConfPtr {}

    /// jemalloc reads this symbol at startup (the `_rjem_` prefix is set by `tikv-jemalloc-sys`).
    #[unsafe(no_mangle)]
    pub static _rjem_malloc_conf: ConfPtr =
        ConfPtr(c"background_thread:true,narenas:1,thp:never,metadata_thp:disabled,dirty_decay_ms:1000,muzzy_decay_ms:0".as_ptr());

    /// Runs before `main` (and before most allocations): switches transparent huge pages off for the whole process.
    extern "C" fn disable_thp() {
        // SAFETY: `PR_SET_THP_DISABLE` takes one integer argument; the other arguments must be zero.
        unsafe { libc::prctl(libc::PR_SET_THP_DISABLE, 1, 0, 0, 0) };
    }

    #[used]
    #[unsafe(link_section = ".init_array")]
    static DISABLE_THP_INIT: extern "C" fn() = disable_thp;

    /// Current `PR_GET_THP_DISABLE` value of the process, or -1 when the call fails.
    fn thp_disable() -> i32 {
        // SAFETY: `PR_GET_THP_DISABLE` takes no arguments besides zeros and returns the flag.
        unsafe { libc::prctl(libc::PR_GET_THP_DISABLE, 0, 0, 0, 0) }
    }

    pub(super) fn state() -> &'static str {
        static LINE: std::sync::OnceLock<String> = std::sync::OnceLock::new();
        LINE.get_or_init(|| {
            // SAFETY: `opt.background_thread` is a bool and `opt.dirty_decay_ms` is a ssize_t.
            let bg = unsafe { raw::read::<bool>(b"opt.background_thread\0") };
            let decay = unsafe { raw::read::<isize>(b"opt.dirty_decay_ms\0") };
            // SAFETY: `opt.thp` is a `const char *` that points to a static string.
            let thp = unsafe { raw::read::<*const c_char>(b"opt.thp\0") }
                .ok()
                .filter(|p| !p.is_null())
                // SAFETY: the pointer is not null and refers to a NUL-terminated static string.
                .map(|p| {
                    unsafe { std::ffi::CStr::from_ptr(p) }
                        .to_string_lossy()
                        .into_owned()
                });
            format!(
                "build without heap-prof; jemalloc background_thread={} dirty_decay_ms={} thp={} thp_disable={}",
                bg.map_or("?".to_string(), |v| v.to_string()),
                decay.map_or("?".to_string(), |v| v.to_string()),
                thp.unwrap_or_else(|| "?".to_string()),
                thp_disable()
            )
        })
    }

    pub(super) fn dump(_path: &str) -> Result<(), String> {
        Err("build without heap-prof".into())
    }
}

#[cfg(not(any(
    all(feature = "heap-prof", target_os = "linux"),
    all(
        target_os = "linux",
        target_env = "musl",
        any(target_arch = "aarch64", target_arch = "x86_64")
    )
)))]
mod on {
    pub(super) fn state() -> &'static str {
        "build without heap-prof"
    }

    pub(super) fn dump(_path: &str) -> Result<(), String> {
        Err("build without heap-prof".into())
    }
}

/// Profile state for the guard's start line: "on", "off (…)", "build without heap-prof".
pub(crate) fn heap_prof_state() -> &'static str {
    on::state()
}

/// Writes the heap profile dump to the file `path`.
pub(crate) fn heap_prof_dump(path: &str) -> Result<(), String> {
    on::dump(path)
}
