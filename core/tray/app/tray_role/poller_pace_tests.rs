//! Poller tests: the poll period of a starting node and of a ready node (`poll_pace.rs`).

use super::test_support::*;
use super::*;

use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant as StdInstant};

use crate::tray::app::local_api::tests::{start_fake, temp_dir, FAKE_TOKEN};
use crate::web_gui::page_proof::test_support::read_past_proof;

/// A slow production-like period and a short one for the start.
const PACE: PollTiming = PollTiming {
    poll_interval: Duration::from_secs(10),
    starting_interval: Duration::from_millis(100),
    own_unavailable_after: Duration::from_secs(30),
    stop_wait: Duration::from_secs(1),
    foreign_gone_after_failures: 3,
    note_visible_for: Duration::from_millis(400),
};

fn rig_with(port: u16, dir: &std::path::Path, kids: &Kids, timing: PollTiming) -> Rig {
    let spawn = spawn_cmd(kids, "sleep", &["30"]);
    let (token, stub) = (dir.join("web-token"), StartStub::default());
    Rig::start_timed(port, token, true, spawn, test_proxy(), stub, timing)
}

/// Forwards every connection to `target` and notes when it came. The request names the node's own port in
/// its `Host` header, so the forwarder swaps the port in the first read.
async fn counting_forwarder(target: u16, hits: Arc<Mutex<Vec<StdInstant>>>) -> u16 {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    crate::node::output::spawn(async move {
        while let Ok((mut inbound, _)) = listener.accept().await {
            let hits = hits.clone();
            crate::node::output::spawn(async move {
                let _ = forward(&mut inbound, port, target, &hits).await;
            });
        }
    });
    port
}

/// Passes one connection on. The release request is not a poll of the state: it is not counted.
async fn forward(
    inbound: &mut tokio::net::TcpStream,
    from: u16,
    to: u16,
    hits: &Mutex<Vec<StdInstant>>,
) -> std::io::Result<()> {
    use tokio::io::AsyncWriteExt;
    let mut out = tokio::net::TcpStream::connect(("127.0.0.1", to)).await?;
    // The node signs its own port, so the forwarder answers the proof for the port that it listens on.
    let first = read_past_proof(inbound, FAKE_TOKEN).await;
    let head = String::from_utf8_lossy(&first).replace(&from.to_string(), &to.to_string());
    if !head.contains("/api/latest-release") {
        hits.lock().unwrap().push(StdInstant::now());
    }
    out.write_all(head.as_bytes()).await?;
    tokio::io::copy_bidirectional(inbound, &mut out).await?;
    Ok(())
}

#[tokio::test(flavor = "multi_thread")]
async fn starting_node_ready_view_within_a_second() {
    let kids = Kids::default();
    let _reaper = Reaper(kids.clone());
    let dir = temp_dir("pace-start");
    let port = refused_port().await;
    let mut rig = rig_with(port, &dir, &kids, PACE);
    rig.probe.log("node started, pid");
    let begin = StdInstant::now();
    tokio::time::sleep(Duration::from_millis(300)).await;
    let (handle, _node) = start_fake(port, &dir).await;
    rig.probe.view("Ready", is_ready);
    assert!(
        begin.elapsed() < Duration::from_millis(1500),
        "Ready came late"
    );
    rig.quit();
    // The stub child outlives the fake node's stop request, so the exit code is not 0 here.
    let _ = rig.code().await;
    handle.shutdown(Duration::from_secs(2)).await;
    let _ = std::fs::remove_dir_all(&dir);
}

#[tokio::test(flavor = "multi_thread")]
async fn ready_node_polls_at_poll_interval() {
    let kids = Kids::default();
    let _reaper = Reaper(kids.clone());
    let dir = temp_dir("pace-ready");
    let (handle, _node) = start_fake(0, &dir).await;
    let hits = Arc::new(Mutex::new(Vec::new()));
    let port = counting_forwarder(handle.shared.port(), hits.clone()).await;
    let timing = PollTiming {
        poll_interval: Duration::from_millis(600),
        ..PACE
    };
    let mut rig = rig_with(port, &dir, &kids, timing);
    rig.probe.view("Ready", is_ready);
    let ready_at = StdInstant::now();
    tokio::time::sleep(Duration::from_millis(1700)).await;
    let times: Vec<_> = hits
        .lock()
        .unwrap()
        .iter()
        .copied()
        .filter(|t| *t >= ready_at)
        .collect();
    assert!(
        times.len() >= 2,
        "the node was asked again: {}",
        times.len()
    );
    for pair in times.windows(2) {
        let gap = pair[1] - pair[0];
        assert!(
            gap >= Duration::from_millis(500),
            "two requests {gap:?} apart"
        );
    }
    rig.quit();
    let _ = rig.code().await;
    handle.shutdown(Duration::from_secs(2)).await;
    let _ = std::fs::remove_dir_all(&dir);
}
