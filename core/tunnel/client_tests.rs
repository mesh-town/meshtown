use tokio::net::TcpListener;
use tokio_util::sync::CancellationToken;

use super::client::{ask, Cmd};
use super::control::{serve, Control};

async fn live(token: &str) -> (u16, CancellationToken) {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    let stop = CancellationToken::new();
    crate::node::output::spawn(serve(listener, Control::new(token, stop.clone(), "en0")));
    (port, stop)
}

#[tokio::test]
async fn client_status_roundtrip() {
    let (port, stop) = live("tok").await;
    let reply = ask(port, "tok", Cmd::Status).await.unwrap();
    assert_eq!(reply.state, "running");
    assert_eq!(reply.iface, "en0");
    let reply = ask(port, "tok", Cmd::Stop).await.unwrap();
    assert_eq!(reply.state, "stopping");
    assert!(stop.is_cancelled());
}

#[tokio::test]
async fn client_bad_token_is_error() {
    let (port, stop) = live("tok").await;
    let err = ask(port, "wrong", Cmd::Stop).await.unwrap_err();
    assert!(err.to_string().contains("refused"), "{err}");
    assert!(!stop.is_cancelled());
}

#[tokio::test(start_paused = true)]
async fn client_silent_helper_times_out() {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    crate::node::output::spawn(async move {
        let _held = listener.accept().await;
        std::future::pending::<()>().await;
    });
    let err = ask(port, "tok", Cmd::Status).await.unwrap_err();
    assert!(err.to_string().contains("in time"), "{err}");
}
