//! Tests of `pipe_sys`: who the service takes the client of a connection for.

use windows_sys::Win32::System::Threading::GetCurrentProcess;

use super::caller_of;
use crate::tunnel::elevate::user_of;
use crate::tunnel::service::real::Process;

#[test]
fn the_pipe_gives_the_user_of_the_client() {
    let pid = std::process::id();
    let caller = caller_of(pid, &Process::open(pid).unwrap());
    // SAFETY: the pseudo handle of this process is always valid.
    let own = user_of(unsafe { GetCurrentProcess() }).unwrap();
    assert_eq!(caller.pid, pid);
    assert_eq!(caller.user, Some(own));
}
