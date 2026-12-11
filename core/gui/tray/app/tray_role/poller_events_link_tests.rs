//! The poller feeds good replies to the event detector: two polls with a lost exit give one notice.

use super::click_support::*;

use serde_json::{json, Value};

use crate::gui::tray::app::tray_texts::EXIT_LOST_TITLE;

use crate::gui::tray::app::tray_role::poll_types::Once;
use crate::gui::tray::app::tray_role::poller::QuitTriggers;
use crate::gui::tray::app::tray_role::poller_phase::Phase;

fn state(exit_online: bool) -> Value {
    json!({
        "node": {"status": "online"},
        "route": {"state": "exit", "exits": [{"name": "Berlin", "online": exit_online}]},
    })
}

#[tokio::test(flavor = "multi_thread")]
async fn lost_exit_notice_reaches_notify_fn_once() {
    let taps = Taps::default();
    let mut p = poller_on(1, &taps, Clipboard::Takes);

    p.watch_events(&state(true));
    p.watch_events(&state(false));
    p.watch_events(&state(false));
    p.watch_events(&state(false));

    let notices = taps.notices();
    assert_eq!(notices.len(), 1, "{notices:?}");
    assert_eq!(notices[0].title, EXIT_LOST_TITLE);
    assert_eq!(
        notices[0].body,
        "Berlin can't be reached. Sites open directly and see where you really are."
    );
}

fn own_state() -> Value {
    json!({"node": {"status": "online", "version": "0.3.611"}})
}

/// One poll step with a node that answers the release request with `status` and `body`.
async fn notices_after_release_answer(status: u16, body: Value) -> usize {
    use crate::gui::tray::app::local_api::stub_node::StubNode;
    let node = StubNode::start().await;
    node.reply("GET", "/api/latest-release", status, &body);
    let taps = Taps::default();
    let mut p = poller_on(node.port(), &taps, Clipboard::Takes);

    p.ask_release().await;
    p.watch_events(&own_state());

    taps.notices().len()
}

#[tokio::test(flavor = "multi_thread")]
async fn poller_sets_the_release_from_the_node_answer() {
    use crate::gui::tray::app::local_api::stub_node::StubNode;
    let node = StubNode::start().await;
    node.reply("GET", "/api/latest-release", 200, &json!({"tag": "v9.9.9"}));
    let taps = Taps::default();
    let mut p = poller_on(node.port(), &taps, Clipboard::Takes);

    p.ask_release().await;
    p.ask_release().await;
    p.watch_events(&own_state());

    let notices = taps.notices();
    assert_eq!(notices.len(), 1, "{notices:?}");
    assert_eq!(notices[0].body, "Mesh Town 9.9.9 is available.");
    assert_eq!(node.count("GET", "/api/latest-release"), 1, "asked once");
    assert_eq!(
        notices_after_release_answer(200, json!({"tag": null})).await,
        0
    );
    assert_eq!(
        notices_after_release_answer(500, json!({"error": "x"})).await,
        0
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn poller_stays_silent_when_the_node_refuses() {
    let taps = Taps::default();
    let port = {
        let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        l.local_addr().unwrap().port()
    };
    let mut p = poller_on(port, &taps, Clipboard::Takes);

    p.ask_release().await;
    p.watch_events(&own_state());

    assert!(taps.notices().is_empty());
}

/// Runs poll steps against a stub node in `phase` and gives the notice bodies and the release request count.
async fn steps_in(phase: Phase, steps: usize) -> (Vec<String>, usize) {
    use crate::gui::tray::app::local_api::stub_node::StubNode;
    let node = StubNode::start().await;
    let overview = json!({
        "nets": [{"id": "main", "id_hex": "ab", "status": "online"}],
        "slots": [{"slot": "main", "state": own_state()}],
    });
    node.reply("GET", "/api/overview", 200, &overview);
    node.reply("GET", "/api/latest-release", 200, &json!({"tag": "v9.9.9"}));
    let taps = Taps::default();
    let mut p = poller_on(node.port(), &taps, Clipboard::Takes);
    let never: Once = Box::pin(std::future::pending());
    let mut quit = QuitTriggers::new(never, Box::pin(std::future::pending()));
    let mut phase = phase;

    for _ in 0..steps {
        p.tick(&mut phase, &mut quit).await.unwrap();
    }
    if let Phase::OwnNode { child, .. } = &mut phase {
        let _ = child.kill();
        let _ = child.wait();
    }

    let bodies = taps
        .notices()
        .into_iter()
        .map(|n| n.body.to_string())
        .collect();
    (bodies, node.count("GET", "/api/latest-release"))
}

#[tokio::test(flavor = "multi_thread")]
async fn poll_step_asks_the_release_and_notifies() {
    let child = std::process::Command::new("sleep")
        .arg("30")
        .spawn()
        .unwrap();
    let own = Phase::OwnNode {
        child,
        started_at: tokio::time::Instant::now(),
        seen_200: false,
    };
    let foreign = Phase::ForeignNode {
        failed_poll_count: 0,
    };

    for (name, phase) in [("own node", own), ("foreign node", foreign)] {
        let (bodies, asked) = steps_in(phase, 3).await;
        assert_eq!(bodies, ["Mesh Town 9.9.9 is available."], "{name}");
        assert_eq!(asked, 1, "{name}: asked once");
    }
}
