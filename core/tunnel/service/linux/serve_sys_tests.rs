use super::peer;

/// Linux only: a pair of connected sockets shows this process at the other end.
#[tokio::test]
async fn peer_gives_own_uid_and_pid() {
    let (a, _b) = tokio::net::UnixStream::pair().unwrap();
    // SAFETY: `getuid` has no arguments and cannot fail.
    let uid = unsafe { libc::getuid() };
    assert_eq!(peer(&a), Some((uid, std::process::id())));
}
