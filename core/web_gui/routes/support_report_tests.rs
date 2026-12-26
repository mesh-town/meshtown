//! Tests of `GET /api/support-report`: the three sections, the state, the masking and the authorisation.

use std::sync::Arc;

use axum::body::Body;
use axum::http::{Method, Request, StatusCode};
use axum::Router;
use http_body_util::BodyExt;
use serde_json::Value;
use tower::ServiceExt;

use crate::member_log::frame::END_LINE;
use crate::web_gui::http::ConnInfo;
use crate::web_gui::test_host::{
    config_with_key, send, slot_handle, test_app, test_app_in, FakeHost, SnapNode, PORT, TOKEN,
};

const INVITE: &str = "mesh-invite2-MFRGGZDFMZTWQ2LK";

struct Fixture {
    router: Router,
    node: Arc<SnapNode>,
}

fn setup() -> Fixture {
    let node = SnapNode::new(Default::default());
    let slot = slot_handle("main", node.clone(), config_with_key(None));
    let router = test_app(FakeHost::new(vec![slot])).0;
    Fixture { router, node }
}

/// One request from the loopback client: status, `content-disposition`, `content-type` and the body text.
async fn get(
    router: &Router,
    path: &str,
    with_token: bool,
) -> (StatusCode, String, String, String) {
    let host = format!("127.0.0.1:{PORT}");
    let mut req = Request::builder()
        .method(Method::GET)
        .uri(path)
        .header("host", host.as_str())
        .header("origin", format!("http://{host}"))
        .extension(ConnInfo::loopback(PORT));
    if with_token {
        req = req.header("x-meshtown-token", TOKEN);
    }
    let resp = router
        .clone()
        .oneshot(req.body(Body::empty()).unwrap())
        .await
        .unwrap();
    let status = resp.status();
    let header = |name: &str| {
        resp.headers()
            .get(name)
            .and_then(|v| v.to_str().ok())
            .unwrap_or_default()
            .to_string()
    };
    let (disposition, kind) = (header("content-disposition"), header("content-type"));
    let bytes = resp.into_body().collect().await.unwrap().to_bytes();
    (
        status,
        disposition,
        kind,
        String::from_utf8_lossy(&bytes).into_owned(),
    )
}

#[tokio::test]
async fn report_has_three_sections() {
    let f = setup();
    let (status, disposition, kind, body) = get(&f.router, "/api/support-report", true).await;
    assert_eq!(status, StatusCode::OK);
    assert!(disposition.starts_with("attachment;"), "{disposition}");
    assert!(
        disposition.contains("meshtown-report-boot1.txt"),
        "{disposition}"
    );
    assert_eq!(kind, "text/plain; charset=utf-8");
    for head in ["== Mesh Town support report ==", "== State ==", "== Log =="] {
        assert!(body.contains(head), "missing {head}");
    }
    assert!(
        body.contains(&format!("version: {}", env!("CARGO_PKG_VERSION"))),
        "{body}"
    );
}

#[tokio::test]
async fn report_state_matches_api_state() {
    let f = setup();
    let (_, api_state) = send(&f.router, Method::GET, "/api/state", "").await;
    let (_, _, _, body) = get(&f.router, "/api/support-report", true).await;
    let part = body.split("== State ==\n").nth(1).unwrap();
    let json = part.split("\n\n== Log ==").next().unwrap();
    let in_report: Value = serde_json::from_str(json).unwrap();
    assert_eq!(in_report, api_state);
}

#[tokio::test]
async fn report_masks_invite_code() {
    let f = setup();
    f.node.say("net", &format!("invite {INVITE} accepted"));
    let (_, _, _, body) = get(&f.router, "/api/support-report", true).await;
    assert!(!body.contains(INVITE), "{body}");
    assert!(body.contains("invite <redacted> accepted"), "{body}");
}

#[tokio::test]
async fn report_masks_page_token() {
    let f = setup();
    f.node.say("web", &format!("open /?token={TOKEN}"));
    let (_, _, _, body) = get(&f.router, "/api/support-report", true).await;
    assert!(!body.contains(TOKEN), "{body}");
}

#[tokio::test]
async fn report_requires_auth() {
    let f = setup();
    let want = get(&f.router, "/api/log/download", false).await;
    let got = get(&f.router, "/api/support-report", false).await;
    assert_ne!(want.0, StatusCode::OK);
    assert_eq!((got.0, got.3), (want.0, want.3));
}

#[tokio::test]
async fn report_accepts_query_token() {
    let f = setup();
    let path = format!("/api/support-report?token={TOKEN}");
    let (status, disposition, _, _) = get(&f.router, &path, false).await;
    assert_eq!(status, StatusCode::OK);
    assert!(disposition.starts_with("attachment;"), "{disposition}");
}

#[tokio::test]
async fn report_masks_sign_in_link() {
    const TEMP: &str = "TEMPTEMPTEMP9876543210ZYXWVTSRQPNMKHGFEDCBA2345";
    let f = setup();
    let line = format!(
        "Mesh Town page: http://127.0.0.1:{PORT}/?token={TEMP} — sign-in link, valid for 5 minutes, single use"
    );
    f.node.say("web", &line);
    let (_, _, _, body) = get(&f.router, "/api/support-report", true).await;
    assert!(!body.contains(TEMP), "{body}");
    assert!(body.contains("sign-in link"), "{body}");
}

const FROM_FILE: &str = "a line from the file";
const FROM_MEMORY: &str = "a line from memory";

/// A page over a settings folder with `log` as its `node.log`; the folder is removed on drop.
struct WithDir {
    router: Router,
    node: Arc<SnapNode>,
    dir: std::path::PathBuf,
}

impl Drop for WithDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

fn setup_in(name: &str, log: Option<&str>) -> WithDir {
    let dir = std::env::temp_dir().join(format!("support-report-{}-{name}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    if let Some(text) = log {
        std::fs::write(dir.join("node.log"), text).unwrap();
    }
    let node = SnapNode::new(Default::default());
    node.say("net", FROM_MEMORY);
    let slot = slot_handle("main", node.clone(), config_with_key(None));
    let router = test_app_in(FakeHost::new(vec![slot]), dir.clone()).0;
    WithDir { router, node, dir }
}

#[tokio::test]
async fn report_takes_the_log_from_the_file() {
    let f = setup_in("file", Some(&format!("{FROM_FILE}\ninvite {INVITE}\n")));
    f.node.snapshot.lock().unwrap().node.start_error = Some(format!("bad {INVITE}"));
    let (status, disposition, kind, body) = get(&f.router, "/api/support-report", true).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(
        disposition,
        "attachment; filename=\"meshtown-report-boot1.txt\""
    );
    assert_eq!(kind, "text/plain; charset=utf-8");
    for head in ["== Mesh Town support report ==", "== State ==", "== Log =="] {
        assert!(body.contains(head), "missing {head}");
    }
    let tail = format!("== Log ==\n-- node.log --\n{FROM_FILE}\ninvite <redacted>\n{END_LINE}\n");
    assert!(body.ends_with(&tail), "{body}");
    assert!(body.contains("bad <redacted>"), "{body}");
    assert!(!body.contains(INVITE), "{body}");
    assert!(!body.contains(FROM_MEMORY), "{body}");
}

#[tokio::test]
async fn report_from_the_file_masks_the_live_token() {
    // A letter before the key hides its shape: only the live key can mask it.
    let f = setup_in("live", Some(&format!("key is x{TOKEN}\n")));
    f.node.snapshot.lock().unwrap().node.start_error = Some(format!("bad x{TOKEN}"));
    let (_, _, _, body) = get(&f.router, "/api/support-report", true).await;
    assert!(body.contains("key is x<redacted>"), "{body}");
    assert!(body.contains("bad x<redacted>"), "{body}");
    assert!(!body.contains(TOKEN), "{body}");
}

#[tokio::test]
async fn report_without_the_file_takes_the_ring() {
    let f = setup_in("ring", None);
    f.node.say("web", &format!("key is x{TOKEN}"));
    let (_, _, _, body) = get(&f.router, "/api/support-report", true).await;
    assert!(body.contains(FROM_MEMORY), "{body}");
    assert!(body.contains("key is x<redacted>"), "{body}");
}

#[tokio::test]
async fn file_report_requires_auth() {
    let f = setup_in("auth", Some(FROM_FILE));
    let (status, _, _, body) = get(&f.router, "/api/support-report", false).await;
    assert_ne!(status, StatusCode::OK);
    assert!(!body.contains(FROM_FILE), "{body}");
}

#[tokio::test]
async fn report_ends_with_the_end_line() {
    let end = format!("\n{END_LINE}\n");
    for (name, log) in [("end-file", Some(FROM_FILE)), ("end-memory", None)] {
        let f = setup_in(name, log);
        let (_, _, _, body) = get(&f.router, "/api/support-report", true).await;
        assert!(body.ends_with(&end), "{name}: {body}");
        assert_eq!(body.matches(END_LINE).count(), 1, "{name}: {body}");
    }
}
