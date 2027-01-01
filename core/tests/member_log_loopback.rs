//! The log of a device for other members, over two live nodes: the settings open and close it.

#[path = "common/node_web.rs"]
mod common;

use std::time::Duration;

use meshtown_core::config::config_file::Settings;
use meshtown_core::members::network_key::{parse_user_input, NetworkKey};
use meshtown_core::node::{self, NodeConfig, RunningNode};
use meshtown_core::ports_sharing::types::Audience;
use meshtown_core::transport::net::{NodeSecret, PeerConn, PeerId, LOG};
use meshtown_core::web_gui::{MemberError, NodeControl};
use serde_json::json;
use tokio::io::{AsyncReadExt, AsyncWriteExt};

use common::{api, boot, boot_consulting_list, teardown, wait_ready, wait_until, Booted};

const INVITE: &str = "mesh-invite2-MFRGGZDFMZTWQ2LK";

/// Sends the request on a new stream; returns the reply code and the text after it.
async fn ask(conn: &dyn PeerConn) -> (u8, String) {
    let exchange = async {
        let mut pair = conn.open().await.expect("a stream");
        pair.send.write_all(&[1]).await.expect("request");
        let mut reply = [0u8; 2];
        pair.recv.read_exact(&mut reply).await.expect("a reply");
        assert_eq!(reply[0], 1, "the reply version");
        let mut text = String::new();
        pair.recv.read_to_string(&mut text).await.expect("the text");
        (reply[1], text)
    };
    tokio::time::timeout(Duration::from_secs(10), exchange)
        .await
        .expect("no answer within 10 s")
}

async fn start(cfg: NodeConfig) -> RunningNode {
    node::start_node(cfg).await.expect("a node must come up")
}

/// Waits until the node behind the page sees `id` online: `member_log` answers `member_offline` before that.
/// It asks for the state: a request for the member list would publish the list and change what the node accepts.
async fn wait_online(booted: &Booted, id: PeerId) {
    let full = id.to_string();
    let online = || {
        let (_, state) = api(booted.port, &booted.token, "GET", "/api/state", None);
        let peers = state["peers"].as_array().cloned().unwrap_or_default();
        peers
            .iter()
            .any(|p| p["id_full"] == full.as_str() && p["online"] == true)
    };
    let seen = wait_until(Duration::from_secs(10), online).await;
    assert!(seen, "the reading node does not see the other one");
}

async fn wait_members(a: &RunningNode, b: PeerId) {
    let seen = wait_until(Duration::from_secs(10), || a.members.is_member(b)).await;
    assert!(seen, "the other node did not become a member");
}

/// A node that starts with the list in its settings answers by it, with no change after the start.
async fn readers_from_the_start_are_in_force() {
    let key = NetworkKey::generate().expect("a key");
    for (readers, code) in [(Some(Audience::All), 3), (None, 1)] {
        let mut cfg = NodeConfig::for_loopback_test(key.clone());
        cfg.settings.log_readers = readers;
        let serving = start(cfg).await;
        let asking = start(NodeConfig::for_loopback_test(key.clone())).await;
        asking
            .introduce(serving.stack.invite_addrs()[0].clone())
            .await;
        wait_members(&asking, serving.id).await;
        wait_members(&serving, asking.id).await;
        let conn = asking
            .stack
            .connect(serving.id, LOG)
            .await
            .expect("connect");
        // this process has no page yet: an admitted member learns that there is no log
        assert_eq!(ask(conn.as_ref()).await.0, code);
        asking.shutdown().await;
        serving.shutdown().await;
    }
}

/// What the page does after a save: the running node gets the new value.
fn apply_readers(booted: &Booted, readers: Option<Audience>) {
    let mut settings = Settings::default();
    settings.net.log_readers = readers;
    booted.ctl.apply_config(&settings, &["log.readers"]);
}

/// A second node of the network of `booted` that both sides see as a member.
async fn second_node(booted: &Booted, key: &NetworkKey, readers: Option<Audience>) -> RunningNode {
    let derived = parse_user_input(&common::key_text(key))
        .expect("a managed key")
        .key;
    let mut cfg = NodeConfig::for_loopback_test(derived);
    cfg.settings.log_readers = readers;
    let b = start(cfg).await;
    let line = json!({"text": format!("{}@127.0.0.1:9", b.id)});
    let (status, body) = api(
        booted.port,
        &booted.token,
        "POST",
        "/api/peer-addresses",
        Some(line),
    );
    assert_eq!(status, 200, "{body}");
    let seen = wait_until(Duration::from_secs(10), || !b.members.ids().is_empty()).await;
    assert!(seen, "the first node did not reach the second one");
    b
}

async fn settings_of_the_page_open_and_close_the_log() {
    let key = NetworkKey::generate().expect("a key");
    let booted = boot("log", &key).await;
    wait_ready(&booted).await;
    let secret_key = common::key_text(&key);
    let lines = format!("marker line\ninvite {INVITE}\nkey {secret_key}\n");
    std::fs::write(booted.dir.join("node.log"), lines).expect("node.log");
    let b = second_node(&booted, &key, None).await;
    let a_id = *b.members.ids().iter().next().expect("the first node");
    wait_members(&b, a_id).await;
    let conn = b.stack.connect(a_id, LOG).await.expect("connect");

    assert_eq!(ask(conn.as_ref()).await, (1, String::new()));
    apply_readers(&booted, Some(Audience::All));
    let (code, report) = ask(conn.as_ref()).await;
    assert_eq!(code, 0);
    assert!(report.contains("marker line"), "the log is not there");
    assert!(report.contains("invite <redacted>"), "the invite line");
    assert!(!report.contains(INVITE), "the invite is in the report");
    assert!(!report.contains(&secret_key), "the key is in the report");
    assert!(report.ends_with("\n== End of report ==\n"));
    apply_readers(&booted, None);
    assert_eq!(ask(conn.as_ref()).await, (1, String::new()));

    b.shutdown().await;
    teardown(booted, Duration::from_secs(5)).await;
}

/// Enough lines that the report cannot wait whole in the buffers between two nodes.
fn big_log(booted: &Booted) {
    let line = format!("{}\n", "x".repeat(127));
    std::fs::write(booted.dir.join("node.log"), line.repeat(64 * 1024)).expect("node.log");
}

async fn refusal_of(booted: &Booted, id: PeerId) -> &'static str {
    match booted.ctl.member_log(id.to_string()).await {
        Err(MemberError::Refused { code, .. }) => code,
        other => panic!("not refused: {:?}", other.map(|_| "a log")),
    }
}

async fn whole(mut parts: tokio::sync::mpsc::Receiver<bytes::Bytes>) -> Vec<u8> {
    let mut text = Vec::new();
    let read = async {
        while let Some(part) = parts.recv().await {
            text.extend_from_slice(&part);
        }
    };
    tokio::time::timeout(Duration::from_secs(30), read)
        .await
        .expect("the log does not end");
    text
}

fn stranger() -> PeerId {
    NodeSecret::from_bytes(&[7; 32]).peer_id()
}

/// A node that follows the list of the town names the missing access, not a missing link.
async fn a_node_outside_the_list_is_denied() {
    let key = NetworkKey::generate().expect("a key");
    let reading = boot_consulting_list("log-list", &key).await;
    wait_ready(&reading).await;
    reading.ctl.members().await.expect("the list is ready");
    assert_eq!(refusal_of(&reading, stranger()).await, "denied_by_me");
    teardown(reading, Duration::from_secs(5)).await;
}

/// The reading side is a node with a page, the serving side is another one.
async fn the_command_side_reads_the_log() {
    let key = NetworkKey::generate().expect("a key");
    let reading = boot("log-read", &key).await;
    wait_ready(&reading).await;
    big_log(&reading);
    assert_eq!(refusal_of(&reading, stranger()).await, "member_offline");
    let serving = second_node(&reading, &key, Some(Audience::All)).await;
    let id = serving.id;
    let a_id = *serving
        .members
        .ids()
        .iter()
        .next()
        .expect("the reading node");
    assert_eq!(refusal_of(&reading, a_id).await, "self_target");
    wait_members(&serving, a_id).await;
    wait_online(&reading, id).await;

    let parts = reading.ctl.member_log(id.to_string()).await.expect("a log");
    let report = whole(parts).await;
    let end = b"\n== End of report ==\n";
    assert!(report.ends_with(end), "the report is not whole");
    assert!(report.len() > 8 * 1024 * 1024, "{}", report.len());

    let mut parts = reading.ctl.member_log(id.to_string()).await.expect("a log");
    let first = parts.recv().await.expect("a first part");
    serving.shutdown().await;
    let cut = [first.to_vec(), whole(parts).await].concat();
    assert!(!cut.ends_with(end), "a cut report looks whole");
    teardown(reading, Duration::from_secs(5)).await;
}

/// One test: the report source is per process, and the first part needs a process without a page.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn settings_open_and_close_the_log() {
    readers_from_the_start_are_in_force().await;
    settings_of_the_page_open_and_close_the_log().await;
    the_command_side_reads_the_log().await;
    a_node_outside_the_list_is_denied().await;
}
