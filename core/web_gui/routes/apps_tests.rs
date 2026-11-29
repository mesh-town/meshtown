use axum::http::{Method, StatusCode};

use crate::web_gui::test_host::send;
use crate::web_gui::test_host::{config_with_key, slot_handle, test_app, FakeHost, SnapNode};

fn router() -> axum::Router {
    let main = slot_handle(
        "main",
        SnapNode::new(Default::default()),
        config_with_key(None),
    );
    test_app(FakeHost::new(vec![main])).0
}

#[tokio::test]
async fn installed_apps_answer_is_a_list_of_name_and_path() {
    let (status, body) = send(&router(), Method::GET, "/api/apps/installed", "").await;
    assert_eq!(status, StatusCode::OK);
    let apps = body["apps"].as_array().expect("apps is a list");
    assert!(apps
        .iter()
        .all(|a| a["name"].is_string() && a["path"].is_string()));
}

#[tokio::test]
async fn installed_apps_rejects_other_methods() {
    let (status, body) = send(&router(), Method::POST, "/api/apps/installed", "").await;
    assert_eq!(status, StatusCode::METHOD_NOT_ALLOWED);
    assert_eq!(body["error"], "bad_method");
}
