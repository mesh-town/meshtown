//! macOS: the system password window of Authorization Services, shown by the app itself, so its title is the app
//! name. `AuthorizationExecuteWithPrivileges` is deprecated: the code looks it up at run time, and the caller
//! falls back to `osascript` when the system does not have it.

#![cfg(target_os = "macos")]

use std::ffi::{c_char, c_void, CString};
use std::io;
use std::ptr;

use libc::FILE;

use super::auth_plan::{auth_cstrings, auth_status};
use super::command::{ElevateError, Plan};

type AuthRef = *mut c_void;
type Status = i32;

const FLAG_INTERACTION_ALLOWED: u32 = 1;
const FLAG_EXTEND_RIGHTS: u32 = 1 << 1;
const FLAG_DESTROY_RIGHTS: u32 = 1 << 3;
const FLAG_PRE_AUTHORIZE: u32 = 1 << 4;
/// The right to run a program as administrator.
const RIGHT_NAME: &[u8] = b"system.privilege.admin\0";
/// The environment item with the line of the window.
const PROMPT_NAME: &[u8] = b"prompt\0";
/// The most output kept from the program: the last bytes, as the exit line is at the end.
const OUTPUT_LIMIT: usize = 64 * 1024;

#[repr(C)]
struct Item {
    name: *const c_char,
    value_length: usize,
    value: *mut c_void,
    flags: u32,
}

#[repr(C)]
struct Set {
    count: u32,
    items: *mut Item,
}

#[link(name = "Security", kind = "framework")]
extern "C" {
    fn AuthorizationCreate(
        rights: *const Set,
        environment: *const Set,
        flags: u32,
        auth: *mut AuthRef,
    ) -> Status;
    fn AuthorizationCopyRights(
        auth: AuthRef,
        rights: *const Set,
        environment: *const Set,
        flags: u32,
        authorized: *mut *mut Set,
    ) -> Status;
    fn AuthorizationFree(auth: AuthRef, flags: u32) -> Status;
}

type ExecuteFn = unsafe extern "C" fn(
    AuthRef,
    *const c_char,
    u32,
    *const *const c_char,
    *mut *mut FILE,
) -> Status;

/// The reference to the authorization; dropping it destroys the rights.
struct Guard(AuthRef);

impl Drop for Guard {
    fn drop(&mut self) {
        // SAFETY: the reference came from `AuthorizationCreate` and nothing frees it twice.
        unsafe { AuthorizationFree(self.0, FLAG_DESTROY_RIGHTS) };
    }
}

fn check(status: Status) -> Result<(), ElevateError> {
    match status {
        0 => Ok(()),
        other => Err(auth_status(other)),
    }
}

fn item(name: &'static [u8], value: &CString) -> Item {
    Item {
        name: name.as_ptr().cast(),
        value_length: value.as_bytes().len(),
        value: value.as_ptr() as *mut c_void,
        flags: 0,
    }
}

fn create() -> Result<Guard, ElevateError> {
    let mut auth: AuthRef = ptr::null_mut();
    // SAFETY: empty rights and environment are null; `auth` is a valid out pointer.
    check(unsafe { AuthorizationCreate(ptr::null(), ptr::null(), 0, &mut auth) })?;
    Ok(Guard(auth))
}

/// Shows the window. The right names the same tool that runs later, or the system asks twice.
fn copy_rights(guard: &Guard, tool: &CString, prompt: &CString) -> Result<(), ElevateError> {
    let mut right = item(RIGHT_NAME, tool);
    let mut line = item(PROMPT_NAME, prompt);
    let rights = Set {
        count: 1,
        items: &mut right,
    };
    let environment = Set {
        count: 1,
        items: &mut line,
    };
    let flags = FLAG_INTERACTION_ALLOWED | FLAG_EXTEND_RIGHTS | FLAG_PRE_AUTHORIZE;
    // SAFETY: the sets and the strings behind them live until the call returns.
    let status =
        unsafe { AuthorizationCopyRights(guard.0, &rights, &environment, flags, ptr::null_mut()) };
    check(status)
}

fn execute(
    run: ExecuteFn,
    guard: &Guard,
    tool: &CString,
    args: &[CString],
) -> Result<*mut FILE, ElevateError> {
    let mut words: Vec<*const c_char> = args.iter().map(|a| a.as_ptr()).collect();
    words.push(ptr::null());
    let mut pipe: *mut FILE = ptr::null_mut();
    // SAFETY: `words` ends with null and all strings live until the call returns.
    check(unsafe { run(guard.0, tool.as_ptr(), 0, words.as_ptr(), &mut pipe) })?;
    Ok(pipe)
}

/// Reads the pipe to its end and closes it; keeps the last `OUTPUT_LIMIT` bytes.
fn read_all(pipe: *mut FILE) -> String {
    let mut out: Vec<u8> = Vec::new();
    let mut buf = [0u8; 4096];
    loop {
        // SAFETY: `pipe` is open and `buf` has the given size.
        let n = unsafe { libc::fread(buf.as_mut_ptr().cast(), 1, buf.len(), pipe) };
        if n == 0 {
            break;
        }
        out.extend_from_slice(&buf[..n]);
        let extra = out.len().saturating_sub(OUTPUT_LIMIT);
        out.drain(..extra);
    }
    // SAFETY: `pipe` is open and nothing uses it after this.
    unsafe { libc::fclose(pipe) };
    String::from_utf8_lossy(&out).into_owned()
}

fn execute_symbol() -> Option<ExecuteFn> {
    // SAFETY: the name is a valid C string; the symbol, when present, has this signature.
    let sym = unsafe {
        libc::dlsym(
            libc::RTLD_DEFAULT,
            c"AuthorizationExecuteWithPrivileges".as_ptr(),
        )
    };
    // SAFETY: a non-null symbol of this name is a function of type `ExecuteFn`.
    (!sym.is_null()).then(|| unsafe { std::mem::transmute::<*mut c_void, ExecuteFn>(sym) })
}

fn cstring(text: &str) -> Result<CString, ElevateError> {
    CString::new(text).map_err(|e| ElevateError::Os(io::Error::new(io::ErrorKind::InvalidInput, e)))
}

fn exec_with(
    run: ExecuteFn,
    plan: &Plan,
    prompt: &str,
    wait: bool,
) -> Result<String, ElevateError> {
    let tool = cstring(&plan.program.to_string_lossy())?;
    let args = auth_cstrings(plan)?;
    let prompt = cstring(prompt)?;
    let guard = create()?;
    copy_rights(&guard, &tool, &prompt)?;
    let pipe = execute(run, &guard, &tool, &args)?;
    if pipe.is_null() {
        return Ok(String::new());
    }
    match wait {
        true => Ok(read_all(pipe)),
        false => {
            // SAFETY: `pipe` is open and nothing uses it after this.
            unsafe { libc::fclose(pipe) };
            Ok(String::new())
        }
    }
}

/// Runs the plan as root after the system window. `None`: the system has no such call. With `wait` the output of
/// the program comes back; without it the pipe closes at once.
pub(super) fn exec(plan: &Plan, prompt: &str, wait: bool) -> Option<Result<String, ElevateError>> {
    let run = execute_symbol()?;
    Some(exec_with(run, plan, prompt, wait))
}

#[cfg(test)]
#[path = "macos_auth_tests.rs"]
mod tests;
