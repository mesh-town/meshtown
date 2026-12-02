//! Poller tests: a foreign node already running on the port — "Quit", the signal, "Stop Mesh Town", a node change (`poller.rs`).

use super::test_support::*;
use super::*;

use std::time::Duration;

use crate::gui::tray::app::local_api::tests::{start_fake, temp_dir, FAKE_TOKEN};
use crate::gui::tray::app::local_api::{self, Reply};

use super::super::run::read_token;
use super::super::views::STOPPING_VIEW;

async fn foreign_exit(signal: bool) {
    let dir = temp_dir("foreign-exit");
    let (handle, node) = start_fake(0, &dir).await;
    let port = handle.shared.port();
    let mut rig = Rig::start(port, dir.join("web-token"), true, spawn_panics());
    rig.probe.log("node is already running on the port");
    rig.probe.view("Ready+Running", is_ready);
    if signal {
        rig.signal();
        rig.probe.log("signal: quit");
    } else {
        rig.quit();
    }
    rig.probe.log("keeps running");
    assert_eq!(rig.code().await, 0);
    assert!(!node.stop_called(), "stop did not arrive");
    let token = read_token(&dir.join("web-token"));
    assert!(token == FAKE_TOKEN, "the fake's token is in place");
    assert!(matches!(
        local_api::get_state(port, &token).await,
        Ok(Reply::Ok(_))
    ));
    handle.shutdown(Duration::from_secs(2)).await;
    let _ = std::fs::remove_dir_all(&dir);
}

#[tokio::test(flavor = "multi_thread")]
async fn poller_foreign_quit_keeps_node() {
    foreign_exit(false).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn poller_foreign_signal_keeps_node() {
    foreign_exit(true).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn poller_foreign_stop_cmd() {
    let dir = temp_dir("foreign-stop");
    let (handle, node) = start_fake(0, &dir).await;
    let port = handle.shared.port();
    let mut rig = Rig::start(port, dir.join("web-token"), true, spawn_panics());
    rig.probe.view("Ready+Running", is_ready);
    rig.cmd(NodeCmd::Stop);
    rig.probe.view("Stopping", |v| *v == STOPPING_VIEW);
    let deadline = std::time::Instant::now() + WAIT;
    while !node.stop_called() {
        assert!(std::time::Instant::now() < deadline, "stop did not arrive");
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    handle.shutdown(Duration::from_millis(200)).await;
    rig.probe.log("node stopped via \"Stop Mesh Town\"");
    rig.probe.view("Absent", is_absent);
    rig.quit();
    assert_eq!(rig.code().await, 0);
    let _ = std::fs::remove_dir_all(&dir);
}

#[tokio::test(flavor = "multi_thread")]
async fn poller_foreign_gone_then_new() {
    let dir = temp_dir("foreign-gone");
    let (handle, _node) = start_fake(0, &dir).await;
    let port = handle.shared.port();
    let mut rig = Rig::start(port, dir.join("web-token"), true, spawn_panics());
    rig.probe.view("Ready+Running", is_ready);
    handle.shutdown(Duration::from_millis(200)).await;
    rig.probe.log("node stopped");
    rig.probe.view("Absent", is_absent);
    assert!(!rig.task.is_finished(), "the task is alive");
    let (handle, _node) = start_fake(port, &dir).await;
    rig.probe.log("node is already running on the port");
    rig.probe.view("Ready+Running", is_ready);
    rig.quit();
    assert_eq!(rig.code().await, 0);
    handle.shutdown(Duration::from_secs(2)).await;
    let _ = std::fs::remove_dir_all(&dir);
}

#[tokio::test(flavor = "multi_thread")]
async fn reply_without_nets_shows_the_node_as_not_responding() {
    use crate::gui::tray::app::local_api::stub_node::{
        friends, overview_json, state_json, StateSpec, StubNode,
    };
    // given: a node that answers the summary request with a single-network state
    let node = StubNode::start().await;
    let dir = temp_dir("foreign-no-nets");
    std::fs::write(dir.join("web-token"), FAKE_TOKEN).expect("write the token file");
    node.reply(
        "GET",
        "/api/overview",
        200,
        &state_json(&StateSpec::default()),
    );
    let mut rig = Rig::start(node.port(), dir.join("web-token"), true, spawn_panics());

    // when
    rig.probe.view("not responding", |v| {
        *v == super::super::views::RUNNING_UNAVAILABLE_VIEW
    });

    // then: a proper summary brings the normal view back
    node.reply("GET", "/api/overview", 200, &overview_json(&[friends()]));
    rig.probe.view("Ready+Running", is_ready);
    rig.quit();
    assert_eq!(rig.code().await, 0);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn attach_without_nets_shows_not_responding_at_once() {
    use super::super::start_fail::StartFail;
    use crate::gui::tray::app::local_api::stub_node::{state_json, StateSpec};
    use crate::gui::tray::app::proxy_state::{ProxyOff, ProxyState};
    use std::sync::{Arc, Mutex};
    // given: a poller whose drawn views are recorded, and no tick has run
    let shown = Arc::new(Mutex::new(Vec::new()));
    let sink = shown.clone();
    let mut p = Poller {
        port: 0,
        token_path: std::path::PathBuf::from("/nonexistent/token"),
        proxy: ProxyState::Off(ProxyOff::DisabledInSettings),
        socks_strict: false,
        spawn: Box::new(|| panic!("spawn must not be called")),
        send_view: Box::new(move |v| sink.lock().unwrap().push(v)),
        send_exit_menu: Box::new(|_m| {}),
        log: Box::new(|_line| {}),
        last_view: None,
        last_exit_menu: None,
        copy_to_clipboard_fn: Arc::new(|_text: &str| Ok(())),
        notify_fn: Arc::new(|_notice| {}),
        send_invite_note: Box::new(|_note| {}),
        send_serve_note: Box::new(|_n| {}),
        notes_visible_until: None,
        start_fail: StartFail::new(Box::new(|| None), Box::new(|| None), Box::new(|_n| {})),
        timing: PollTiming::PROD,
        events: Default::default(),
    };

    // when: the first answer of the node on the port holds a single-network state, without `nets`
    let phase = p.enter_attach(&Ok(Reply::Ok(state_json(&StateSpec::default()))));

    // then: the phase is a foreign node with no failed polls, and the view is already "not responding"
    assert!(matches!(
        phase,
        Phase::ForeignNode {
            failed_poll_count: 0,
            ..
        }
    ));
    assert_eq!(
        shown.lock().unwrap().as_slice(),
        &[super::super::views::RUNNING_UNAVAILABLE_VIEW]
    );
}

#[test]
fn stopped_node_view_carries_the_strict_choice_of_the_settings() {
    use super::super::start_fail::StartFail;
    use crate::gui::tray::app::proxy_state::{ProxyOff, ProxyState};
    use std::sync::{Arc, Mutex};
    // given: a poller whose settings say strict, and a view of a stopped node
    let shown = Arc::new(Mutex::new(Vec::new()));
    let sink = shown.clone();
    let mut p = Poller {
        port: 0,
        token_path: std::path::PathBuf::from("/nonexistent/token"),
        proxy: ProxyState::Off(ProxyOff::DisabledInSettings),
        socks_strict: true,
        spawn: Box::new(|| panic!("spawn must not be called")),
        send_view: Box::new(move |v| sink.lock().unwrap().push(v)),
        send_exit_menu: Box::new(|_m| {}),
        log: Box::new(|_line| {}),
        last_view: None,
        last_exit_menu: None,
        copy_to_clipboard_fn: Arc::new(|_text: &str| Ok(())),
        notify_fn: Arc::new(|_notice| {}),
        send_invite_note: Box::new(|_note| {}),
        send_serve_note: Box::new(|_n| {}),
        notes_visible_until: None,
        start_fail: StartFail::new(Box::new(|| None), Box::new(|| None), Box::new(|_n| {})),
        timing: PollTiming::PROD,
        events: Default::default(),
    };

    // when
    p.show(super::super::views::ABSENT_VIEW);

    // then: the tray gets the strict flag
    let views = shown.lock().unwrap();
    assert_eq!(views.len(), 1);
    assert!(views[0].strict);
}
