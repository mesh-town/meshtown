//! Shared fixtures of the member-list API tests: the fake node, the router fixture over it, request and
//! reply helpers, and the documented example list with its JSON.

use std::sync::{Arc, Mutex};

use axum::body::{Body, Bytes};
use axum::http::{Request, StatusCode};
use axum::Router;
use http_body_util::BodyExt;
use serde_json::{json, Value};
use tower::ServiceExt;

use crate::web_gui::auth::state::AuthState;
use crate::web_gui::config_api::ConfigState;
use crate::web_gui::control::{
    ActionError, MemberActionReq, MemberError, MemberFuture, MemberLogFuture, NodeControl,
};
use crate::web_gui::http::ConnInfo;
use crate::web_gui::members::dto::{
    AdmissionInfo, Counts, ExcludedInfo, MemberRow, MembersReply, RefusalInfo,
};
use crate::web_gui::single_slot_host;
use crate::web_gui::{App, LogPage, NodeSnapshot, WebShared};

const PORT: u16 = 18766;
pub(super) const TOKEN: &str = "0123456789ABCDEFGHJKMNPQRSTVWXYZ0123456789ABCDEFGHJK";
pub(super) const ACTIONS: [&str; 5] = ["exclude", "unexclude", "block", "unblock", "leave"];

/// What the fake node answers to `members` and `member_action`.
pub(super) enum Answer {
    List(MembersReply),
    Refused {
        code: &'static str,
        message: &'static str,
    },
    Action(ActionError),
    /// What `member_log` sends; `members` and `member_action` have nothing to say.
    Log(&'static str),
}

/// Actions the node was asked for, as `exclude:<id>`, …, `leave`.
type Seen = Arc<Mutex<Vec<String>>>;

/// Answers by `answer` and remembers every action it was asked for.
struct FakeNode {
    answer: Answer,
    seen: Seen,
}

impl FakeNode {
    fn reply(&self) -> Result<MembersReply, MemberError> {
        match &self.answer {
            Answer::List(reply) => Ok(reply.clone()),
            Answer::Refused { code, message } => Err(MemberError::Refused {
                code,
                message: message.to_string(),
            }),
            Answer::Action(err) => Err(MemberError::Action(err.clone())),
            Answer::Log(text) => Err(MemberError::Action(ActionError::Internal(text.to_string()))),
        }
    }
}

/// A node with no member overrides: the trait defaults answer.
struct BareNode;

macro_rules! required_methods {
    () => {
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
        fn apply_config(
            &self,
            _settings: &crate::config::config_file::Settings,
            _paths: &[&'static str],
        ) {
        }
        fn switch_network(&self, _key: &str) {}
        fn stop(&self) {}
    };
}

impl NodeControl for FakeNode {
    required_methods!();

    fn member_log(&self, id: String) -> MemberLogFuture {
        self.seen.lock().unwrap().push(format!("log:{id}"));
        let reply = match &self.answer {
            Answer::Log(text) => {
                let (tx, rx) = tokio::sync::mpsc::channel(2);
                tx.try_send(Bytes::from_static(text.as_bytes())).unwrap();
                Ok(rx)
            }
            _ => Err(self.reply().expect_err("a refusal")),
        };
        Box::pin(async move { reply })
    }

    fn members(&self) -> MemberFuture {
        let reply = self.reply();
        Box::pin(async move { reply })
    }

    fn member_action(&self, act: MemberActionReq) -> MemberFuture {
        let seen = match act {
            MemberActionReq::Exclude { id, reason: None } => format!("exclude:{id}"),
            MemberActionReq::Exclude {
                id,
                reason: Some(r),
            } => format!("exclude:{id}:{r}"),
            MemberActionReq::Unexclude(id) => format!("unexclude:{id}"),
            MemberActionReq::Admit(id) => format!("admit:{id}"),
            MemberActionReq::Block(id) => format!("block:{id}"),
            MemberActionReq::Unblock(id) => format!("unblock:{id}"),
            MemberActionReq::Grant(id) => format!("grant:{id}"),
            MemberActionReq::Revoke(id) => format!("revoke:{id}"),
            MemberActionReq::Close => "close".to_string(),
            MemberActionReq::Leave => "leave".to_string(),
        };
        self.seen.lock().unwrap().push(seen);
        let reply = self.reply();
        Box::pin(async move { reply })
    }
}

impl NodeControl for BareNode {
    required_methods!();
}

pub(super) struct Fixture {
    pub(super) router: Router,
    pub(super) app: Arc<App>,
    seen: Seen,
}

impl Fixture {
    pub(super) async fn get(&self, path: &str) -> (StatusCode, Value) {
        send(&self.router, "GET", path, "", Some(TOKEN)).await
    }

    pub(super) async fn post(&self, path: &str, body: &str) -> (StatusCode, Value) {
        send(&self.router, "POST", path, body, Some(TOKEN)).await
    }

    /// The request for `action` with the body it needs: a node id, or the confirmation for `leave`.
    pub(super) async fn post_action(&self, action: &str) -> (StatusCode, Value) {
        let body = if action == "leave" {
            r#"{"confirm":true}"#.to_string()
        } else {
            id_body()
        };
        self.post(&format!("/api/members/{action}"), &body).await
    }

    pub(super) fn seen(&self) -> Vec<String> {
        self.seen.lock().unwrap().clone()
    }
}

pub(super) fn setup(answer: Answer) -> Fixture {
    let seen = Seen::default();
    fixture(
        Arc::new(FakeNode {
            answer,
            seen: seen.clone(),
        }),
        seen,
    )
}

/// A node whose log is `text`.
pub(super) fn log_node(text: &'static str) -> Arc<dyn NodeControl> {
    Arc::new(FakeNode {
        answer: Answer::Log(text),
        seen: Seen::default(),
    })
}

/// A node that leaves the member methods to the trait defaults.
pub(super) fn setup_bare() -> Fixture {
    fixture(Arc::new(BareNode), Seen::default())
}

/// The real router and `App` over `node`; loopback access mode, no files, no sockets.
fn fixture(node: Arc<dyn NodeControl>, seen: Seen) -> Fixture {
    use crate::config::config_file::{prepare, CliOverrides, ConfigSource, ListenAccess};
    let auth = AuthState::new("mesh_test".to_string(), None, ListenAccess::Localhost);
    let run = prepare(&ConfigSource::Disabled, &CliOverrides::default(), false, 0)
        .expect("prepare without a file");
    let mut config = ConfigState::from_run(&run);
    config.current_network_key = Some("test-network-key".to_string());
    let app = Arc::new(App {
        shared: Arc::new(WebShared::new(PORT, TOKEN.to_string(), auth)),
        host: single_slot_host(node, config),
        token_dir: None,
        stopping: std::sync::atomic::AtomicBool::new(false),
        pending_invites: Default::default(),
    });
    Fixture {
        router: crate::web_gui::routes::router(app.clone()),
        app,
        seen,
    }
}

/// One request from the loopback client; `token: None` sends no credentials.
pub(super) async fn send(
    router: &Router,
    method: &str,
    path: &str,
    body: &str,
    token: Option<&str>,
) -> (StatusCode, Value) {
    let host = format!("127.0.0.1:{PORT}");
    let mut req = Request::builder()
        .method(method)
        .uri(path)
        .header("host", host.as_str());
    req = req
        .header("origin", format!("http://{host}"))
        .extension(ConnInfo::loopback(PORT));
    if let Some(token) = token {
        req = req.header("x-meshtown-token", token);
    }
    let resp = router
        .clone()
        .oneshot(req.body(Body::from(body.to_string())).unwrap())
        .await
        .unwrap();
    let status = resp.status();
    let bytes = resp.into_body().collect().await.unwrap().to_bytes();
    (
        status,
        serde_json::from_slice(&bytes).unwrap_or(Value::Null),
    )
}

/// A reply as `"<status> <error code>"` (`-` when the body has no `error`).
pub(super) fn line((status, body): (StatusCode, Value)) -> String {
    format!(
        "{} {}",
        status.as_u16(),
        body["error"].as_str().unwrap_or("-")
    )
}

/// A 64-hex node id padded from a short prefix.
fn full(prefix: &str) -> String {
    format!("{prefix}{}", "0".repeat(64 - prefix.len()))
}

pub(super) fn target() -> String {
    "ab".repeat(32)
}

pub(super) fn id_body() -> String {
    json!({"id": target()}).to_string()
}

fn row(prefix: &str, name: Option<&str>, status: &'static str) -> MemberRow {
    MemberRow {
        id: prefix.to_string(),
        id_full: full(prefix),
        name: name.map(str::to_string),
        is_self: false,
        online: true,
        admin: false,
        status,
        excluded: None,
        blocked_by_me: false,
        denied_by_me: None,
        last_seen_sec: None,
        last_refusal: None,
        admission: None,
        invited_as: None,
    }
}

fn sample_counts() -> Counts {
    Counts {
        members: 2,
        excluded: 1,
        unlisted: 0,
        pending: 1,
    }
}

/// The documented example: me, a request that waits for confirmation, an excluded node.
pub(super) fn sample_reply() -> MembersReply {
    let (me, router) = (full("a1b2c3d4"), full("e5f6a7b8"));
    let gone = ExcludedInfo {
        how: "removed",
        at_unix: 1_792_400_000,
        by: router.clone(),
        reason: Some(Some("spam".to_string())),
    };
    MembersReply {
        me,
        me_excluded: false,
        me_pending: false,
        me_admission: None,
        admins: Vec::new(),
        me_admin: false,
        root: None,
        // plain input here: the DTO does not derive the counts from the rows
        counts: sample_counts(),
        members: vec![
            MemberRow {
                is_self: true,
                ..row("a1b2c3d4", Some("laptop"), "member")
            },
            MemberRow {
                admission: Some(AdmissionInfo {
                    label: Some("router".to_string()),
                }),
                ..row("e5f6a7b8", Some("router"), "pending")
            },
            MemberRow {
                online: false,
                excluded: Some(gone),
                denied_by_me: Some("excluded"),
                last_refusal: Some(RefusalInfo {
                    side: "me",
                    reason: "excluded",
                    at_unix: 1_792_400_100,
                }),
                ..row("c9d0e1f2", None, "excluded")
            },
        ],
        changed: None,
    }
}

/// `sample_reply` as the API documents it, written out key by key.
pub(super) fn golden() -> Value {
    let (me, router) = (full("a1b2c3d4"), full("e5f6a7b8"));
    json!({
        "me": me, "me_excluded": false, "me_pending": false, "admins": [], "me_admin": false, "root": null, "me_admission": null,
        "counts": {"members": 2, "excluded": 1, "unlisted": 0, "pending": 1},
        "members": [
            {"id": "a1b2c3d4", "id_full": me, "name": "laptop", "self": true, "online": true, "admin": false,
             "status": "member", "excluded": null,
             "blocked_by_me": false, "denied_by_me": null, "last_seen_sec": null, "last_refusal": null, "admission": null, "invited_as": null},
            {"id": "e5f6a7b8", "id_full": router, "name": "router", "self": false, "online": true, "admin": false,
             "status": "pending", "excluded": null, "blocked_by_me": false, "denied_by_me": null,
             "last_seen_sec": null, "last_refusal": null, "admission": {"label": "router"}, "invited_as": null},
            {"id": "c9d0e1f2", "id_full": full("c9d0e1f2"), "name": null, "self": false, "online": false, "admin": false,
             "status": "excluded",
             "excluded": {"how": "removed", "at_unix": 1_792_400_000u64, "by": router, "reason": "spam"},
             "blocked_by_me": false, "denied_by_me": "excluded", "last_seen_sec": null,
             "last_refusal": {"side": "me", "reason": "excluded", "at_unix": 1_792_400_100u64}, "admission": null, "invited_as": null}
        ]
    })
}

#[test]
fn an_unshown_reason_has_no_key_and_an_empty_one_is_null() {
    // given: the exclusion of the example with the three states of `reason`
    let info = |reason| ExcludedInfo {
        how: "removed",
        at_unix: 1,
        by: full("e5f6a7b8"),
        reason,
    };
    // when
    let hidden = serde_json::to_value(info(None)).unwrap();
    let empty = serde_json::to_value(info(Some(None))).unwrap();
    // then: not shown is no key; shown but not given is `null`
    assert!(hidden.get("reason").is_none(), "{hidden}");
    assert_eq!(empty["reason"], Value::Null);
    assert!(empty.as_object().unwrap().contains_key("reason"), "{empty}");
}
