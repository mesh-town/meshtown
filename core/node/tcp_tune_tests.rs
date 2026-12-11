//! Tests for `tcp_tune.rs`: the limit on unsent bytes of a socket.

#[cfg(any(target_os = "linux", target_os = "android"))]
#[tokio::test]
async fn limit_unsent_sets_notsent_lowat() {
    // given: a connected loopback pair
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
        .await
        .expect("listener");
    let addr = listener.local_addr().expect("listener address");
    let (tcp, accepted) = tokio::join!(tokio::net::TcpStream::connect(addr), listener.accept());
    let tcp = tcp.expect("connection to the listener");
    let _site = accepted.expect("accepted connection");
    let before = socket2::SockRef::from(&tcp)
        .tcp_notsent_lowat()
        .expect("read the limit");
    assert_ne!(before, super::TCP_UNSENT_LIMIT, "the limit is not set yet");

    // when: we limit the unsent bytes
    super::limit_unsent(&tcp);

    // then: the socket holds the limit
    let after = socket2::SockRef::from(&tcp)
        .tcp_notsent_lowat()
        .expect("read the limit");
    assert_eq!(after, super::TCP_UNSENT_LIMIT);
}
