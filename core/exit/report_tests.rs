use super::*;
use crate::node::output::log_page;
use crate::transport::net::facade::test_support::{pid, secret, within, Probe, Spy};
use crate::transport::net::mem::MemNet;
use crate::transport::net::service::EXIT;
use crate::transport::net::{
    BoxFuture, LinkInfo, NetResult, NetStack, NetStackBuilder, StreamPair,
};

fn c(sent: u64, received: u64, frames: u64) -> Counts {
    Counts {
        sent,
        received,
        frames,
    }
}

#[test]
fn exit_line_silent_without_traffic() {
    assert_eq!(exit_line("node", c(300, 0, 0), "p", "window 1 byte"), None);
}

#[test]
fn exit_line_lists_bytes_and_congestion() {
    let line = exit_line(
        "node",
        c(1500000, 7000, 1100),
        "mem: path",
        "window 12000 bytes",
    )
    .unwrap();
    assert!(
        line.starts_with("node: sent 1500000 bytes, received 7000 bytes in 5 s; path: mem: path; "),
        "got: {line}"
    );
    assert!(line.ends_with("window 12000 bytes"), "got: {line}");
}

#[test]
fn exit_line_reports_upload_without_sent_frames() {
    let line = exit_line("node", c(0, 2_000_000, 0), "p", "").expect("line for received bytes");
    assert!(
        line.contains("sent 0 bytes, received 2000000 bytes"),
        "got: {line}"
    );
}

#[test]
fn exit_line_hyper_path_without_congestion_has_no_tail() {
    let line = exit_line("node", c(10, 0, 1), "hyper: direct UDX, rtt unknown", "").unwrap();
    assert!(
        line.ends_with("path: hyper: direct UDX, rtt unknown"),
        "got: {line}"
    );
}

/// A connection with fixed counters; nothing else is used by the statistics line.
struct Counters(u64, u64, u64);

impl PeerConn for Counters {
    fn peer(&self) -> PeerId {
        pid(2)
    }
    fn stable_id(&self) -> u64 {
        0
    }
    fn open(&self) -> BoxFuture<'_, NetResult<StreamPair>> {
        unimplemented!()
    }
    fn accept(&self) -> BoxFuture<'_, NetResult<StreamPair>> {
        unimplemented!()
    }
    fn link(&self) -> LinkInfo {
        LinkInfo {
            sent_bytes: self.0,
            recv_bytes: self.1,
            stream_frames: self.2,
            ..LinkInfo::default()
        }
    }
    fn close(&self, _code: u32, _reason: &[u8]) {}
    fn closed(&self) -> BoxFuture<'_, ()> {
        Box::pin(async {})
    }
}

#[test]
fn grown_since_subtracts_previous_snapshot() {
    assert_eq!(grown_since(c(400, 50, 1), c(1000, 80, 4)), c(600, 30, 3));
}

#[test]
fn grown_since_saturates_when_counters_drop() {
    assert_eq!(grown_since(c(500, 90, 5), c(100, 10, 2)), c(0, 0, 0));
}

#[test]
fn link_stats_line_reports_delta_and_moves_prev() {
    let mut prev = c(400, 100, 1);
    let line = link_stats_line(&Counters(1000, 350, 4), "peer", &mut prev).expect("line");
    assert!(
        line.contains("peer: sent 600 bytes, received 250 bytes"),
        "got: {line}"
    );
    assert_eq!(prev, c(1000, 350, 4));
}

#[test]
fn link_stats_line_silent_when_no_new_frames_and_no_received_bytes() {
    let mut prev = c(900, 350, 4);
    assert_eq!(
        link_stats_line(&Counters(1000, 350, 4), "peer", &mut prev),
        None
    );
    assert_eq!(prev, c(1000, 350, 4));
}

#[test]
fn link_stats_line_reports_received_bytes_without_new_frames() {
    let mut prev = c(1000, 350, 4);
    let line = link_stats_line(&Counters(1000, 900_350, 4), "peer", &mut prev).expect("line");
    assert!(line.contains("received 900000 bytes"), "got: {line}");
}

mod watch {
    use super::*;

    /// A tag for this test only: other log lines don't interfere with the "no lines" check.
    const TAG: &str = "exit-watch-closed-test";

    // NOTE: the `tokio` of this project has no `test-util` (no `time::pause`), so `start_paused` is unavailable —
    // the test runs in real time, ~5 s (one `PERIOD`).
    #[tokio::test]
    async fn stops_after_conn_close_without_lines() {
        // given: a mem connection (for `mem`, `exit_tx` gives (0, 0)), closed locally
        let (_stacks, conn) = connected().await;
        conn.close(0, b"done");

        // when: `log_link_stats_while_open` runs through a period
        let done = tokio::time::timeout(
            PERIOD + Duration::from_secs(5),
            log_link_stats_while_open(conn, pid(2), TAG),
        );

        // then: the task finished on its own, there are no lines with its tag in the log
        done.await
            .expect("watch did not stop after the connection closed");
        let lines = log_page(0, 10_000).lines;
        let ours = lines.iter().filter(|line| line.tag == TAG).count();
        assert_eq!(
            ours, 0,
            "there should be no lines on a closed mem connection"
        );
    }
}

/// A client (node 1) connection to an exit (node 2) on the mem network; the stacks are returned so they live to the end of the test.
async fn connected() -> ((NetStack, NetStack), Arc<dyn PeerConn>) {
    let net = MemNet::new();
    let server = NetStackBuilder::new(secret(2))
        .transport(Spy::on(&net, &secret(2)).shared())
        .serve(EXIT, Probe::new())
        .build()
        .expect("exit built");
    let client = NetStackBuilder::new(secret(1))
        .transport(Spy::on(&net, &secret(1)).shared())
        .build()
        .expect("client built");
    client.add_hints(server.invite_addrs()[0].clone());
    let conn = within("connect", client.connect(pid(2), EXIT))
        .await
        .expect("connection to the exit");
    ((client, server), conn)
}
