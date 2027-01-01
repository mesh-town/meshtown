//! The node stub of the page tests: a node with a set snapshot that records the calls it gets.

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use super::control::{
    ActionError, InviteJoinView, MemberActionReq, MemberError, MemberFuture, NodeControl, OwnName,
};
use super::{LogPage, MembersReply, NodeSnapshot};

/// A node answering with a set snapshot; counts the calls the tests care about.
pub(crate) struct SnapNode {
    pub(crate) snapshot: Mutex<NodeSnapshot>,
    own_name: Mutex<Option<OwnName>>,
    pub(crate) invite_join: Mutex<Option<InviteJoinView>>,
    pub(crate) members: Mutex<Result<MembersReply, MemberError>>,
    pub(crate) member_calls: AtomicUsize,
    pub(crate) join_result: Mutex<Result<(), ActionError>>,
    pub(crate) joins: AtomicUsize,
    pub(crate) restarts: AtomicUsize,
    pub(crate) stops: AtomicUsize,
    pub(crate) proxy: Mutex<Option<crate::proxy::ProxyFace>>,
    pub(crate) log: Mutex<Vec<super::LogLine>>,
}

impl SnapNode {
    pub(crate) fn new(snapshot: NodeSnapshot) -> Arc<SnapNode> {
        Arc::new(SnapNode {
            snapshot: Mutex::new(snapshot),
            own_name: Mutex::new(None),
            invite_join: Mutex::new(None),
            members: Mutex::new(Err(MemberError::Action(ActionError::NotFound(
                "no members set".to_string(),
            )))),
            member_calls: AtomicUsize::new(0),
            join_result: Mutex::new(Ok(())),
            joins: AtomicUsize::new(0),
            restarts: AtomicUsize::new(0),
            stops: AtomicUsize::new(0),
            proxy: Mutex::new(None),
            log: Mutex::new(Vec::new()),
        })
    }

    /// What `own_name` reports from now on (`None` by default: the node does not run).
    pub(crate) fn set_own_name(&self, name: &str, id: &str) {
        *self.own_name.lock().unwrap() = Some(OwnName {
            name: name.to_string(),
            id: id.to_string(),
        });
    }

    /// Appends a line to the log this node serves, as the journal's `say` does.
    pub(crate) fn say(&self, tag: &str, text: &str) {
        let mut log = self.log.lock().unwrap();
        let seq = log.len() as u64 + 1;
        log.push(super::LogLine {
            seq,
            t: seq as f64,
            tag: tag.to_string(),
            text: text.to_string(),
            ..Default::default()
        });
    }

    /// What `applied_proxy` reports from now on (`None` by default).
    pub(crate) fn set_applied_proxy(&self, face: Option<crate::proxy::ProxyFace>) {
        *self.proxy.lock().unwrap() = face;
    }

    pub(crate) fn restarts(&self) -> usize {
        self.restarts.load(Ordering::SeqCst)
    }

    /// The answer `join_by_invite` gives from now on (`Ok` by default).
    pub(crate) fn set_join_result(&self, r: Result<(), ActionError>) {
        *self.join_result.lock().unwrap() = r;
    }

    /// How many times `join_by_invite` was called.
    pub(crate) fn join_calls(&self) -> usize {
        self.joins.load(Ordering::SeqCst)
    }

    /// The reply `members` and member actions give from now on.
    pub(crate) fn set_members(&self, r: Result<MembersReply, MemberError>) {
        *self.members.lock().unwrap() = r;
    }

    fn members_reply(&self) -> MemberFuture {
        self.member_calls.fetch_add(1, Ordering::SeqCst);
        let reply = match &*self.members.lock().unwrap() {
            Ok(r) => Ok(r.clone()),
            Err(MemberError::Action(e)) => Err(MemberError::Action(e.clone())),
            Err(MemberError::Refused { code, message }) => Err(MemberError::Refused {
                code,
                message: message.clone(),
            }),
        };
        Box::pin(async move { reply })
    }
}

impl NodeControl for SnapNode {
    fn own_name(&self) -> Option<OwnName> {
        self.own_name.lock().unwrap().clone()
    }
    fn snapshot(&self) -> NodeSnapshot {
        self.snapshot.lock().unwrap().clone()
    }
    fn log_after(&self, _after: u64, _limit: usize, _net: Option<&str>) -> LogPage {
        let lines = self.log.lock().unwrap().clone();
        LogPage {
            boot_id: "boot1".to_string(),
            last_seq: lines.len() as u64,
            lines,
            ..LogPage::default()
        }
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
    fn join_by_invite(
        &self,
        _head: crate::invite::InviteHead,
        _peers: Vec<crate::transport::net::PeerAddr>,
        _save: super::SaveKey,
    ) -> Result<(), ActionError> {
        self.joins.fetch_add(1, Ordering::SeqCst);
        self.join_result.lock().unwrap().clone()
    }
    fn stop(&self) {
        self.stops.fetch_add(1, Ordering::SeqCst);
    }
    fn restart(&self) -> Result<(), ActionError> {
        self.restarts.fetch_add(1, Ordering::SeqCst);
        Ok(())
    }
    fn invite_join(&self) -> Option<InviteJoinView> {
        self.invite_join.lock().unwrap().clone()
    }
    fn applied_proxy(&self) -> Option<crate::proxy::ProxyFace> {
        self.proxy.lock().unwrap().clone()
    }
    fn members(&self) -> MemberFuture {
        self.members_reply()
    }
    fn member_action(&self, _act: MemberActionReq) -> MemberFuture {
        self.members_reply()
    }
}
