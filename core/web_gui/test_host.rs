//! Test doubles for the multi-slot page: a host that records the calls it gets and a router fixture over
//! it. The node stub is in `test_node`.

use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use axum::body::Body;
use axum::http::{Method, Request, StatusCode};
use axum::Router;
use http_body_util::BodyExt;
use serde_json::Value;
use tower::ServiceExt;

use super::auth::state::AuthState;
use super::control::NodeControl;
use super::http::ConnInfo;
use super::{AddedSlot, App, ConfigState, HostControl, HostError, SlotHandle, WebShared};
use crate::config::config_file::NetSlotId;
use crate::proxy::ProxyFront;

pub(crate) use super::test_node::SnapNode;

pub(crate) const PORT: u16 = 18767;
pub(crate) const TOKEN: &str = "0123456789ABCDEFGHJKMNPQRSTVWXYZ0123456789ABCDEFGHJK";

/// A call the page made on the host.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum HostCall {
    Add,
    Retire(NetSlotId, bool),
    StopAll,
    ClaimProxy(NetSlotId),
    SetIdle(bool),
}

struct FakeHostState {
    calls: Vec<HostCall>,
    add: Result<AddedSlot, HostError>,
    retire: Result<(), HostError>,
    broken: Vec<NetSlotId>,
    claim: Result<(), HostError>,
    front: Option<ProxyFront>,
    probes_seen: Vec<String>,
    proxy_net: NetSlotId,
    check_lock_free_of: Option<NetSlotId>,
    lock_was_free: Option<bool>,
}

/// A host over fixed slots with settable answers.
pub(crate) struct FakeHost {
    slots: Vec<SlotHandle>,
    state: Mutex<FakeHostState>,
}

impl FakeHost {
    pub(crate) fn new(slots: Vec<SlotHandle>) -> Arc<FakeHost> {
        Arc::new(FakeHost {
            slots,
            state: Mutex::new(FakeHostState {
                calls: Vec::new(),
                add: Err(HostError::TooManyNets),
                retire: Ok(()),
                broken: Vec::new(),
                claim: Ok(()),
                front: None,
                probes_seen: Vec::new(),
                proxy_net: NetSlotId::main(),
                check_lock_free_of: None,
                lock_was_free: None,
            }),
        })
    }

    fn state(&self) -> std::sync::MutexGuard<'_, FakeHostState> {
        self.state.lock().unwrap_or_else(|e| e.into_inner())
    }

    pub(crate) fn calls(&self) -> Vec<HostCall> {
        self.state().calls.clone()
    }

    pub(crate) fn set_add(&self, answer: Result<AddedSlot, HostError>) {
        self.state().add = answer;
    }

    pub(crate) fn set_retire(&self, answer: Result<(), HostError>) {
        self.state().retire = answer;
    }

    pub(crate) fn set_broken(&self, ids: Vec<NetSlotId>) {
        self.state().broken = ids;
    }

    pub(crate) fn set_claim_result(&self, answer: Result<(), HostError>) {
        self.state().claim = answer;
    }

    pub(crate) fn set_front(&self, front: Option<ProxyFront>) {
        self.state().front = front;
    }

    /// The probe ids the host answers `true` for.
    pub(crate) fn set_probes_seen(&self, ids: &[&str]) {
        self.state().probes_seen = ids.iter().map(|s| s.to_string()).collect();
    }

    pub(crate) fn set_proxy_net(&self, id: NetSlotId) {
        self.state().proxy_net = id;
    }

    /// On `claim_proxy`, try this slot's config lock and remember whether it was free.
    pub(crate) fn check_lock_free_of(&self, id: NetSlotId) {
        self.state().check_lock_free_of = Some(id);
    }

    /// `Some(true)` if the watched slot's config lock was free during the last `claim_proxy`.
    pub(crate) fn lock_was_free(&self) -> Option<bool> {
        self.state().lock_was_free
    }
}

impl HostControl for FakeHost {
    fn slot(&self, id: &NetSlotId) -> Option<SlotHandle> {
        self.slots.iter().find(|s| s.id == *id).cloned()
    }

    fn main_slot(&self) -> SlotHandle {
        self.slot(&NetSlotId::main()).expect("a main slot")
    }

    fn slots(&self) -> Vec<SlotHandle> {
        self.slots.clone()
    }

    fn stop_all(&self) {
        self.state().calls.push(HostCall::StopAll);
    }

    fn add_slot(&self) -> Result<AddedSlot, HostError> {
        let mut st = self.state();
        st.calls.push(HostCall::Add);
        st.add.clone()
    }

    fn retire_slot(&self, id: &NetSlotId, announced: bool) -> Result<(), HostError> {
        let mut st = self.state();
        st.calls.push(HostCall::Retire(id.clone(), announced));
        st.retire.clone()
    }

    fn broken(&self) -> Vec<NetSlotId> {
        self.state().broken.clone()
    }

    fn claim_proxy(&self, id: &NetSlotId) -> Result<(), HostError> {
        let watched = self.state().check_lock_free_of.clone();
        let free = watched
            .and_then(|w| self.slot(&w))
            .map(|s| s.config.try_lock().is_ok());
        let mut st = self.state();
        st.calls.push(HostCall::ClaimProxy(id.clone()));
        st.lock_was_free = free.or(st.lock_was_free);
        st.claim.clone()
    }

    fn set_idle(&self, on: bool) {
        self.state().calls.push(HostCall::SetIdle(on));
    }

    fn proxy_net(&self) -> NetSlotId {
        self.state().proxy_net.clone()
    }

    fn proxy_front(&self) -> Option<ProxyFront> {
        self.state().front.clone()
    }

    fn browser_probe_seen(&self, id: &str) -> bool {
        self.state().probes_seen.iter().any(|s| s == id)
    }
}

/// A slot handle over `node` and `config`.
pub(crate) fn slot_handle(id: &str, node: Arc<dyn NodeControl>, config: ConfigState) -> SlotHandle {
    SlotHandle {
        id: NetSlotId::parse(id).expect("a valid slot id"),
        node,
        config: Arc::new(Mutex::new(config)),
    }
}

/// A config state with no file and, if given, the network key the slot works with.
pub(crate) fn config_with_key(key: Option<&str>) -> ConfigState {
    use crate::config::config_file::{prepare, CliOverrides, ConfigSource};
    let run = prepare(&ConfigSource::Disabled, &CliOverrides::default(), false, 0)
        .expect("prepare without a file");
    let mut state = ConfigState::from_run(&run);
    state.current_network_key = key.map(str::to_string);
    state
}

/// The real router and `App` over `host`; loopback access mode, no files, no sockets.
pub(crate) fn test_app(host: Arc<dyn HostControl>) -> (Router, Arc<App>) {
    app_over(host, None)
}

/// `test_app` with `dir` as the folder of the settings file.
pub(crate) fn test_app_in(host: Arc<dyn HostControl>, dir: PathBuf) -> (Router, Arc<App>) {
    app_over(host, Some(dir))
}

fn app_over(host: Arc<dyn HostControl>, token_dir: Option<PathBuf>) -> (Router, Arc<App>) {
    use crate::config::config_file::ListenAccess;
    let auth = AuthState::new("mesh_test".to_string(), None, ListenAccess::Localhost);
    let app = Arc::new(App {
        shared: Arc::new(WebShared::new(PORT, TOKEN.to_string(), auth)),
        host,
        token_dir,
        stopping: std::sync::atomic::AtomicBool::new(false),
        pending_invites: Default::default(),
    });
    (super::routes::router(app.clone()), app)
}

/// One authorised request from the loopback client; the body is parsed as JSON (`Null` when it is not).
pub(crate) async fn send(
    router: &Router,
    method: Method,
    path: &str,
    body: &str,
) -> (StatusCode, Value) {
    let host = format!("127.0.0.1:{PORT}");
    let req = Request::builder()
        .method(method)
        .uri(path)
        .header("host", host.as_str())
        .header("origin", format!("http://{host}"))
        .header("x-meshtown-token", TOKEN)
        .extension(ConnInfo::loopback(PORT))
        .body(Body::from(body.to_string()))
        .unwrap();
    let resp = router.clone().oneshot(req).await.unwrap();
    let status = resp.status();
    let bytes = resp.into_body().collect().await.unwrap().to_bytes();
    (
        status,
        serde_json::from_slice(&bytes).unwrap_or(Value::Null),
    )
}
