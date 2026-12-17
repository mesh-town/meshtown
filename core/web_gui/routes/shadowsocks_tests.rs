//! Tests of the phone-key routes (`shadowsocks.rs`), driven through the real router.

use std::path::PathBuf;
use std::sync::Arc;

use axum::body::Body;
use axum::http::{Request, StatusCode};
use axum::Router;
use http_body_util::BodyExt;
use serde_json::{json, Value};
use tower::ServiceExt;

use crate::shadowsocks::{read_keys, KEYS_FILE_NAME};
use crate::web_gui::auth::state::AuthState;
use crate::web_gui::config_api::ConfigState;
use crate::web_gui::http::ConnInfo;
use crate::web_gui::{
    single_slot_host, ActionError, App, LogPage, NodeControl, NodeSnapshot, WebShared,
};

const PORT: u16 = 18768;
const TOKEN: &str = "0123456789ABCDEFGHJKMNPQRSTVWXYZ0123456789ABCDEFGHJK";

struct FakeNode;

impl NodeControl for FakeNode {
    fn snapshot(&self) -> NodeSnapshot {
        NodeSnapshot::default()
    }
    fn log_after(&self, _after: u64, _limit: usize, _net: Option<&str>) -> LogPage {
        LogPage::default()
    }
    fn find_exit(&self, _domain: &str) -> Result<(), ActionError> {
        Ok(())
    }
    fn check_domain(&self, _domain: &str) -> Result<(), ActionError> {
        Ok(())
    }
    fn check_all(&self) -> Result<u64, ActionError> {
        Ok(0)
    }
    fn add_domain(&self, _domain: &str) -> Result<String, ActionError> {
        Ok(String::new())
    }
    fn remove_domain(&self, _domain: &str) -> Result<String, ActionError> {
        Ok(String::new())
    }
    fn add_peer_address(&self, _line: &str) -> Result<(), String> {
        Ok(())
    }
    fn apply_config(&self, _s: &crate::config::config_file::Settings, _p: &[&'static str]) {}
    fn switch_network(&self, _key: &str) {}
    fn stop(&self) {}
}

struct Fixture {
    router: Router,
    dir: PathBuf,
}

fn temp_dir() -> PathBuf {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let dir = std::env::temp_dir().join(format!("ss-routes-{}-{nanos}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn setup(endpoint: &str, with_dir: bool) -> Fixture {
    use crate::config::config_file::{prepare, CliOverrides, ConfigSource, ListenAccess};
    let dir = temp_dir();
    let auth = AuthState::new("mesh_test".to_string(), None, ListenAccess::Localhost);
    let run = prepare(&ConfigSource::Disabled, &CliOverrides::default(), false, 0).unwrap();
    let mut cfg = ConfigState::from_run(&run);
    cfg.file_settings.process.shadowsocks_endpoint = endpoint.to_string();
    let app = Arc::new(App {
        shared: Arc::new(WebShared::new(PORT, TOKEN.to_string(), auth)),
        host: single_slot_host(Arc::new(FakeNode), cfg),
        token_dir: with_dir.then(|| dir.clone()),
        stopping: std::sync::atomic::AtomicBool::new(false),
        pending_invites: Default::default(),
    });
    Fixture {
        router: crate::web_gui::routes::router(app),
        dir,
    }
}

async fn call(
    fx: &Fixture,
    method: &str,
    path: &str,
    body: Value,
    token: bool,
) -> (StatusCode, String) {
    let host = format!("127.0.0.1:{PORT}");
    let mut req = Request::builder()
        .method(method)
        .uri(path)
        .header("host", host.as_str())
        .header("origin", format!("http://{host}"));
    if token {
        req = req.header("x-meshtown-token", TOKEN);
    }
    let req = req
        .extension(ConnInfo::loopback(PORT))
        .body(Body::from(body.to_string()))
        .unwrap();
    let resp = fx.router.clone().oneshot(req).await.unwrap();
    let status = resp.status();
    let bytes = resp.into_body().collect().await.unwrap().to_bytes();
    (status, String::from_utf8_lossy(&bytes).into_owned())
}

async fn send(fx: &Fixture, method: &str, path: &str, body: Value) -> (StatusCode, Value) {
    let (status, text) = call(fx, method, path, body, true).await;
    (status, serde_json::from_str(&text).unwrap_or(Value::Null))
}

async fn add(fx: &Fixture, name: &str) -> (StatusCode, Value) {
    send(fx, "POST", "/api/shadowsocks/keys", json!({"name": name})).await
}

#[tokio::test]
async fn get_has_no_secret() {
    let fx = setup("h.test:8388", true);
    add(&fx, "phone").await;
    let psk = data_encoding::BASE64.encode(&read_keys(&fx.dir).unwrap()[0].psk);
    let (status, text) = call(&fx, "GET", "/api/shadowsocks", json!({}), true).await;
    assert_eq!(status, StatusCode::OK);
    assert!(!text.contains(&psk), "{text}");
    let body: Value = serde_json::from_str(&text).unwrap();
    assert_eq!(body["keys"][0]["name"], "phone");
    assert_eq!(body["endpoint"], "h.test:8388");
    assert_eq!(body["enabled"], false);
    assert_eq!(body["socks_enabled"], true);
}

#[tokio::test]
async fn post_returns_link_and_qr() {
    let fx = setup("h.test:8388", true);
    let (status, body) = add(&fx, "phone").await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["name"], "phone");
    let link = body["link"].as_str().unwrap();
    assert!(link.starts_with("ss://2022-blake3-aes-128-gcm:"), "{link}");
    assert!(link.ends_with("@h.test:8388#phone"), "{link}");
    assert!(body["qr"].as_str().unwrap().contains("<svg"));
    let (_, again) = send(
        &fx,
        "POST",
        "/api/shadowsocks/keys/link",
        json!({"name": "phone"}),
    )
    .await;
    assert_eq!(again["link"], body["link"]);
}

#[tokio::test]
async fn post_without_endpoint_gives_null_link() {
    let fx = setup("", true);
    let (status, body) = add(&fx, "phone").await;
    assert_eq!(status, StatusCode::OK);
    assert!(body["link"].is_null());
    assert!(body["qr"].is_null());
}

#[tokio::test]
async fn duplicate_name_is_409() {
    let fx = setup("", true);
    add(&fx, "phone").await;
    let (status, body) = add(&fx, "phone").await;
    assert_eq!(status, StatusCode::CONFLICT);
    assert_eq!(body["error"], "name_used");
}

#[tokio::test]
async fn delete_missing_is_404() {
    let fx = setup("", true);
    let (status, body) = send(&fx, "DELETE", "/api/shadowsocks/keys", json!({"name": "x"})).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    assert_eq!(body["error"], "no_key");
}

#[tokio::test]
async fn delete_then_link_is_404() {
    let fx = setup("h:1", true);
    add(&fx, "phone").await;
    let (status, body) = send(
        &fx,
        "DELETE",
        "/api/shadowsocks/keys",
        json!({"name": "phone"}),
    )
    .await;
    assert_eq!((status, &body["removed"]), (StatusCode::OK, &json!(true)));
    let (status, body) = send(
        &fx,
        "POST",
        "/api/shadowsocks/keys/link",
        json!({"name": "phone"}),
    )
    .await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    assert_eq!(body["error"], "no_key");
}

#[tokio::test]
async fn no_token_dir_is_409() {
    let fx = setup("", false);
    let (status, body) = add(&fx, "phone").await;
    assert_eq!(status, StatusCode::CONFLICT);
    assert_eq!(body["error"], "no_storage");
}

#[tokio::test]
async fn broken_key_file_is_500_without_file_text() {
    let fx = setup("", true);
    std::fs::write(
        fx.dir.join(KEYS_FILE_NAME),
        r#"{"version":1,"keys":"secret-XYZ"}"#,
    )
    .unwrap();
    let (status, text) = call(
        &fx,
        "POST",
        "/api/shadowsocks/keys",
        json!({"name": "p"}),
        true,
    )
    .await;
    assert_eq!(status, StatusCode::INTERNAL_SERVER_ERROR);
    assert!(
        text.contains("key_file") && text.contains("key file kept as it was"),
        "{text}"
    );
    assert!(!text.contains("secret-XYZ"), "{text}");
}

#[tokio::test]
async fn keys_need_credential() {
    let fx = setup("", true);
    let (status, _) = call(&fx, "GET", "/api/shadowsocks", json!({}), false).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
    let (status, _) = call(
        &fx,
        "POST",
        "/api/shadowsocks/keys",
        json!({"name": "p"}),
        false,
    )
    .await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn store_refusals_keep_their_codes() {
    let fx = setup("", true);
    for i in 0..crate::shadowsocks::MAX_KEYS {
        crate::shadowsocks::add_key(&fx.dir, &format!("p{i}")).unwrap();
    }
    let (status, body) = add(&fx, "extra").await;
    assert_eq!(
        (status, &body["error"]),
        (StatusCode::CONFLICT, &json!("key_limit"))
    );
    let (status, body) = add(&fx, &"x".repeat(33)).await;
    assert_eq!(
        (status, &body["error"]),
        (StatusCode::BAD_REQUEST, &json!("bad_request"))
    );
    let broken = r#"{"version":1,"keys":"secret-XYZ"}"#;
    std::fs::write(fx.dir.join(KEYS_FILE_NAME), broken).unwrap();
    let (status, text) = call(&fx, "GET", "/api/shadowsocks", json!({}), true).await;
    assert_eq!(status, StatusCode::INTERNAL_SERVER_ERROR);
    assert!(
        text.contains("key_file") && !text.contains("secret-XYZ"),
        "{text}"
    );
}

const MEMBER_PATH: &str = "/api/shadowsocks/keys/member";

#[tokio::test]
async fn get_lists_member_flag() {
    let fx = setup("", true);
    add(&fx, "a").await;
    add(&fx, "b").await;
    send(
        &fx,
        "POST",
        MEMBER_PATH,
        json!({"name": "b", "member": true}),
    )
    .await;
    let (_, body) = send(&fx, "GET", "/api/shadowsocks", json!({})).await;
    assert_eq!(body["keys"][0]["member"], json!(false));
    assert_eq!(body["keys"][1]["member"], json!(true));
}

#[tokio::test]
async fn member_post_sets_flag() {
    let fx = setup("", true);
    add(&fx, "phone").await;
    let (status, body) = send(
        &fx,
        "POST",
        MEMBER_PATH,
        json!({"name": "phone", "member": true}),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body, json!({"name": "phone", "member": true}));
    assert!(read_keys(&fx.dir).unwrap()[0].member);
    let (_, body) = send(
        &fx,
        "POST",
        MEMBER_PATH,
        json!({"name": "phone", "member": false}),
    )
    .await;
    assert_eq!(body, json!({"name": "phone", "member": false}));
    assert!(!read_keys(&fx.dir).unwrap()[0].member);
}

#[tokio::test]
async fn member_missing_is_404() {
    let fx = setup("", true);
    let (status, body) = send(
        &fx,
        "POST",
        MEMBER_PATH,
        json!({"name": "x", "member": true}),
    )
    .await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    assert_eq!(body["error"], "no_key");
}

#[tokio::test]
async fn member_without_bool_is_400() {
    let fx = setup("", true);
    add(&fx, "phone").await;
    for body in [
        json!({"name": "phone"}),
        json!({"name": "phone", "member": "yes"}),
        json!({"name": "phone", "member": 1}),
    ] {
        let (status, reply) = send(&fx, "POST", MEMBER_PATH, body.clone()).await;
        assert_eq!(status, StatusCode::BAD_REQUEST, "{body}");
        assert_eq!(reply["error"], "bad_request");
    }
    assert!(!read_keys(&fx.dir).unwrap()[0].member);
}

#[tokio::test]
async fn member_needs_credential() {
    let fx = setup("", true);
    add(&fx, "phone").await;
    let body = json!({"name": "phone", "member": true});
    let (status, _) = call(&fx, "POST", MEMBER_PATH, body, false).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
    assert!(!read_keys(&fx.dir).unwrap()[0].member);
}
