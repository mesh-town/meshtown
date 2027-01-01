//! Poller tests: a node that the icon cannot use holds the page port — a node of an older version answers the
//! proof with 401. The words of the menu, no token in the requests, and the connection after a restart.

use super::test_support::*;
use super::*;

use std::sync::{Arc, Mutex};
use std::time::Duration;

use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;

use crate::tray::app::local_api::tests::{start_fake, temp_dir, FAKE_TOKEN};
use crate::web_gui::page_proof::stranger::{Stranger, STRANGER_ANSWERS};

const STATUS_BODY: &str =
    r#"{"password_set":false,"access":"localhost","listening":"localhost","via":null}"#;

/// A node from before the proof: 401 to every path except the open `auth/status`. It records the requests.
struct OldNode {
    port: u16,
    seen: Arc<Mutex<String>>,
    task: tokio::task::JoinHandle<()>,
}

impl OldNode {
    async fn start() -> OldNode {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = listener.local_addr().unwrap().port();
        let seen = Arc::new(Mutex::new(String::new()));
        let record = seen.clone();
        let task = crate::node::output::spawn(async move {
            while let Ok((mut stream, _)) = listener.accept().await {
                let mut buf = [0u8; 4096];
                let n = stream.read(&mut buf).await.unwrap_or(0);
                let request = String::from_utf8_lossy(&buf[..n]).into_owned();
                let _ = stream.write_all(old_reply(&request).as_bytes()).await;
                record.lock().unwrap().push_str(&request);
            }
        });
        OldNode { port, seen, task }
    }

    fn requests(&self) -> String {
        self.seen.lock().unwrap().clone()
    }

    async fn stop(self) {
        self.task.abort();
        let _ = self.task.await;
    }
}

fn old_reply(request: &str) -> String {
    let (code, body) = match request.starts_with("GET /api/auth/status ") {
        true => ("200 OK", STATUS_BODY),
        false => ("401 Unauthorized", r#"{"error":"unauthorized"}"#),
    };
    let length = body.len();
    format!("HTTP/1.0 {code}\r\nContent-Length: {length}\r\n\r\n{body}")
}

#[tokio::test(flavor = "multi_thread")]
async fn an_older_node_is_named_and_gets_no_token() {
    let dir = temp_dir("old-node");
    std::fs::write(dir.join("web-token"), FAKE_TOKEN).unwrap();
    let old = OldNode::start().await;
    let port = old.port;
    let mut rig = Rig::start(port, dir.join("web-token"), true, spawn_panics());
    rig.probe.log("held by a node of an older version");
    rig.probe.view("OtherNode+Unknown", |v| {
        v.page == PageState::OtherNode(port) && v.node == NodeState::Unknown
    });
    let requests = old.requests();
    assert!(requests.contains("GET /api/auth/status "), "{requests}");
    assert!(!requests.contains(FAKE_TOKEN), "{requests}");
    assert!(!requests.contains("X-Meshtown-Token"), "{requests}");

    old.stop().await;
    let (handle, _node) = start_fake(port, &dir).await;
    rig.probe.view("Ready after the restart", is_ready);
    rig.quit();
    assert_eq!(rig.code().await, 0);
    handle.shutdown(Duration::from_secs(2)).await;
    let _ = std::fs::remove_dir_all(&dir);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_stranger_keeps_the_words_about_another_program() {
    let dir = temp_dir("stranger-port");
    std::fs::write(dir.join("web-token"), FAKE_TOKEN).unwrap();
    for answer in STRANGER_ANSWERS {
        let stranger = Stranger::start(answer);
        let port = stranger.port;
        let mut rig = Rig::start(port, dir.join("web-token"), true, spawn_panics());
        rig.probe.log("held by something other than a node");
        rig.probe
            .view("PortBusy", |v| v.page == PageState::PortBusy(port));
        rig.quit();
        assert_eq!(rig.code().await, 0);
        assert!(!stranger.saw(FAKE_TOKEN), "{answer}");
    }
    let _ = std::fs::remove_dir_all(&dir);
}

/// The log names the holder of the port once, not at each poll.
#[tokio::test(flavor = "multi_thread")]
async fn the_log_names_the_holder_once() {
    let dir = temp_dir("old-node-log");
    std::fs::write(dir.join("web-token"), FAKE_TOKEN).unwrap();
    let old = OldNode::start().await;
    let mut rig = Rig::start(old.port, dir.join("web-token"), true, spawn_panics());
    rig.probe.log("held by a node of an older version");
    let deadline = std::time::Instant::now() + WAIT;
    while old.requests().matches("GET /api/auth/status ").count() < 4 {
        assert!(std::time::Instant::now() < deadline, "the poller stopped");
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    rig.probe.drain();
    let is_line = |s: &&Seen| matches!(s, Seen::Log(l) if l.contains("held by"));
    assert_eq!(rig.probe.history.iter().filter(is_line).count(), 1);
    rig.quit();
    assert_eq!(rig.code().await, 0);
    old.stop().await;
    let _ = std::fs::remove_dir_all(&dir);
}
