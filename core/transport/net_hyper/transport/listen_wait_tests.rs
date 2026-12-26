use super::*;
use crate::transport::net::contract::secret;
use crate::transport::net::transport::Transport;
use crate::transport::net_hyper::transport::HyperOpts;
use std::future::{pending, ready};
use tokio::sync::watch;
use tokio::time::{timeout, Instant};

const LIMIT: Duration = Duration::from_secs(3);

async fn after(secs: u64, res: NetResult<()>) -> NetResult<()> {
    sleep(Duration::from_secs(secs)).await;
    res
}

/// A dial gate that opens after `secs`.
async fn gate(secs: u64) {
    let (tx, mut rx) = watch::channel(false);
    crate::transport::net::task_label::spawn(async move {
        sleep(Duration::from_secs(secs)).await;
        tx.send_replace(true);
        pending::<()>().await;
    });
    let _ = rx.wait_for(|open| *open).await;
}

#[tokio::test(start_paused = true)]
async fn outcome_before_the_limit_wins() {
    let began = Instant::now();
    let res = outcome_or_go_on(after(2, Ok(())), ready(()), LIMIT).await;
    assert!(res.unwrap());
    assert_eq!(began.elapsed(), Duration::from_secs(2));
}

#[tokio::test(start_paused = true)]
async fn outcome_at_the_limit_wins() {
    let res = outcome_or_go_on(after(3, Ok(())), ready(()), LIMIT).await;
    assert!(res.unwrap());
}

#[tokio::test(start_paused = true)]
async fn limit_with_open_dials_goes_on() {
    let began = Instant::now();
    let res = outcome_or_go_on(pending(), ready(()), LIMIT).await;
    assert!(!res.unwrap());
    assert_eq!(began.elapsed(), LIMIT);
}

#[tokio::test(start_paused = true)]
async fn limit_with_held_dials_keeps_waiting() {
    let began = Instant::now();
    let dials = gate(10);
    let res = outcome_or_go_on(pending(), dials, LIMIT).await;
    assert!(!res.unwrap());
    // The gate future starts at the limit; the sender opens it 10 s later.
    assert_eq!(began.elapsed(), LIMIT + Duration::from_secs(10));
}

#[tokio::test(start_paused = true)]
async fn refusal_while_dials_are_held_is_an_error() {
    let began = Instant::now();
    let refused = after(5, Err(NetError::Closed));
    let res = outcome_or_go_on(refused, pending(), LIMIT).await;
    assert!(matches!(res, Err(NetError::Closed)));
    assert_eq!(began.elapsed(), Duration::from_secs(5));
}

/// The transport waits on its own dial gate. The only bootstrap node never answers, so the announce is slow.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn held_dials_of_the_transport_keep_it_waiting() {
    let silent = std::net::UdpSocket::bind("127.0.0.1:0").expect("silent socket");
    let opts = HyperOpts {
        bootstrap: Some(vec![silent.local_addr().unwrap().to_string()]),
        ..Default::default()
    };
    let node = HyperTransport::bind(secret(71), opts).await.expect("node");
    node.ctx.hold_dials(true);
    let limit = Duration::from_millis(20);
    let held = timeout(Duration::from_millis(300), node.announced_within(limit)).await;
    assert!(held.is_err(), "held dials must keep the start waiting");
    node.ctx.hold_dials(false);
    let open = timeout(Duration::from_millis(300), node.announced_within(limit)).await;
    assert!(!open.expect("open dials").expect("no refusal"));
    node.close().await;
}
