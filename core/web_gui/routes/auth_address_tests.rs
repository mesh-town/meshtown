//! Tests for `auth.rs`: a sign-in ties the session to the client address.

use std::path::PathBuf;
use std::sync::Arc;
use std::time::Instant;

use axum::body::Body;
use axum::http::{header, Method, Request, StatusCode};
use axum::Router;
use tower::ServiceExt;

use crate::config::config_file::ListenAccess;
use crate::web_gui::auth::state::AuthState;
use crate::web_gui::http::ConnInfo;
use crate::web_gui::test_host::{config_with_key, slot_handle, FakeHost, SnapNode, PORT, TOKEN};
use crate::web_gui::{App, WebShared};

const LAN: &str = "192.168.1.9";
const CLIENT: &str = "192.168.1.5";
const OTHER_CLIENT: &str = "192.168.1.6";
const LOOPBACK: &str = "127.0.0.1";

/// The page open to the local network, with a folder for the password.
struct Page {
    router: Router,
    app: Arc<App>,
    dir: PathBuf,
}

impl Drop for Page {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

fn page(name: &str) -> Page {
    let dir = std::env::temp_dir().join(format!("auth-address-{}-{name}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let mode = ListenAccess::Localnet;
    let auth = AuthState::new("mesh_test".to_string(), Some(dir.clone()), mode);
    let node = SnapNode::new(Default::default());
    let slot = slot_handle("main", node, config_with_key(None));
    let app = Arc::new(App {
        shared: Arc::new(WebShared::new(PORT, TOKEN.to_string(), auth)),
        host: FakeHost::new(vec![slot]),
        token_dir: None,
        stopping: std::sync::atomic::AtomicBool::new(false),
        pending_invites: Default::default(),
    });
    Page {
        router: crate::web_gui::routes::router(app.clone()),
        app,
        dir,
    }
}

/// A request without a token from `client`; a loopback client asks the loopback address.
fn request(method: Method, path: &str, client: &str) -> axum::http::request::Builder {
    let local = if client == LOOPBACK { LOOPBACK } else { LAN };
    let conn = ConnInfo {
        client_addr: format!("{client}:50000").parse().unwrap(),
        local: format!("{local}:{PORT}").parse().unwrap(),
    };
    let host = format!("{local}:{PORT}");
    Request::builder()
        .method(method)
        .uri(path)
        .header("origin", format!("http://{host}"))
        .header("host", host)
        .extension(conn)
}

/// Signs in from `CLIENT` and returns the `name=id` pair of the cookie.
async fn sign_in(page: &Page, path: &str, body: String) -> String {
    let req = request(Method::POST, path, CLIENT)
        .body(Body::from(body))
        .unwrap();
    let resp = page.router.clone().oneshot(req).await.unwrap();
    assert_eq!(resp.status(), StatusCode::OK, "{path}");
    let line = resp.headers()[header::SET_COOKIE].to_str().unwrap();
    line.split(';').next().unwrap().to_string()
}

async fn nets_status(page: &Page, client: &str, cookie: &str) -> StatusCode {
    let req = request(Method::GET, "/api/nets", client)
        .header("cookie", cookie)
        .body(Body::empty())
        .unwrap();
    page.router.clone().oneshot(req).await.unwrap().status()
}

async fn assert_only_client_is_signed_in(page: &Page, cookie: &str) {
    assert_eq!(nets_status(page, CLIENT, cookie).await, StatusCode::OK);
    for other in [OTHER_CLIENT, LOOPBACK] {
        let status = nets_status(page, other, cookie).await;
        assert_eq!(status, StatusCode::UNAUTHORIZED, "{other}");
    }
}

#[tokio::test]
async fn token_sign_in_keeps_the_client_address() {
    let page = page("token");
    let temp = page
        .app
        .shared
        .auth
        .tickets
        .lock()
        .unwrap()
        .issue_temp(
            crate::web_gui::auth::tickets::Via::TempToken,
            Instant::now(),
        )
        .unwrap();
    let body = format!(r#"{{"token":"{temp}"}}"#);
    let cookie = sign_in(&page, "/api/auth/token", body).await;
    assert_only_client_is_signed_in(&page, &cookie).await;
}

#[tokio::test]
async fn password_sign_in_keeps_the_client_address() {
    let page = page("password");
    let body = r#"{"password":"correct horse"}"#;
    let set = request(Method::PUT, "/api/auth/password", LOOPBACK)
        .header("x-meshtown-token", TOKEN)
        .body(Body::from(body))
        .unwrap();
    let resp = page.router.clone().oneshot(set).await.unwrap();
    assert_eq!(resp.status(), StatusCode::OK);
    let cookie = sign_in(&page, "/api/auth/login", body.to_string()).await;
    assert_only_client_is_signed_in(&page, &cookie).await;
}
