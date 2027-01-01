//! The poller phase and transitions on a node reply: the decision from `api::start_policy`,
//! starting our own node, a tick per phase. The "Stop" and "Quit" procedures are in `poller_stop.rs`.

use std::process::Child;

use tokio::time::Instant;

use crate::tray::app::local_api::{ApiError, Reply};
use crate::tray::app::start_note::StartNote;
use crate::tray::app::view::{NodeState, PageState};

use super::api::{
    child_status_text, reply_summary, start_policy, StartDecision, KILLED_BY_SIGNAL_TEXT,
};
use super::overview_poll::fetch_node_reply;
use super::poller::{Poller, QuitCause, QuitTriggers};
use super::views::{grey_view, views_from_state_json, ABSENT_VIEW, RUNNING_UNAVAILABLE_VIEW};

/// The poller phase.
pub(super) enum Phase {
    /// Before the first reply at startup.
    Deciding,
    /// Our own node: started by this icon.
    OwnNode {
        child: Child,
        started_at: Instant,
        seen_200: bool,
    },
    /// Another node: not started by the icon (or a new icon next to an old node of ours).
    ForeignNode {
        failed_poll_count: u32,
    },
    Absent,
    /// The port is in use by a program that the icon cannot use: not a node, or a node with another token.
    PortBusy,
    Disabled,
}

impl Poller {
    pub(super) fn say(&self, line: String) {
        (self.log)(line);
    }

    /// A transition on the outcome of `start_policy`. `allow_spawn` is the decision at startup and
    /// "Start Mesh Town"; when polling without a running Mesh Town, `Spawn` means "no node".
    pub(super) fn enter(&mut self, reply: Result<Reply, ApiError>, allow_spawn: bool) -> Phase {
        match start_policy(&reply) {
            StartDecision::Spawn if allow_spawn => self.start_own(),
            StartDecision::Spawn => self.enter_spawn_absent(),
            StartDecision::Attach => self.enter_attach(&reply),
            StartDecision::OtherNode => self.enter_other_node(&reply),
            StartDecision::PortBusy => self.enter_port_busy(&reply),
        }
    }

    /// Polling without a node: the "Absent" phase.
    fn enter_spawn_absent(&mut self) -> Phase {
        self.show(ABSENT_VIEW);
        Phase::Absent
    }

    /// A node already answers on the port: attach to it as another one.
    pub(super) fn enter_attach(&mut self, reply: &Result<Reply, ApiError>) -> Phase {
        self.say(format!("node is already running on the port {}", self.port));
        if let Ok(Reply::Ok(state)) = reply {
            match views_from_state_json(state, &self.proxy) {
                Some((menu, view)) => {
                    self.show_exits(menu);
                    self.show(view);
                }
                None => self.show(RUNNING_UNAVAILABLE_VIEW),
            }
        }
        Phase::ForeignNode {
            failed_poll_count: 0,
        }
    }

    /// The port is held by something other than a node.
    fn enter_port_busy(&mut self, reply: &Result<Reply, ApiError>) -> Phase {
        let holder = "held by something other than a node";
        self.show_port_in_use(PageState::PortBusy(self.port), holder, reply)
    }

    /// The port is held by a node of an older version, or by a node with other settings. The icon sends it
    /// no token and starts no second node.
    fn enter_other_node(&mut self, reply: &Result<Reply, ApiError>) -> Phase {
        let holder = "held by a node of an older version or with other settings";
        self.show_port_in_use(PageState::OtherNode(self.port), holder, reply)
    }

    /// The grey view of a port in use; the log line comes only when the holder changes.
    fn show_port_in_use(
        &mut self,
        page: PageState,
        holder: &str,
        reply: &Result<Reply, ApiError>,
    ) -> Phase {
        if self.last_view.map(|v| v.page) != Some(page) {
            let (port, why) = (self.port, reply_summary(reply));
            self.say(format!("port {port} is {holder}: {why}"));
        }
        self.show(grey_view(page, NodeState::Unknown));
        Phase::PortBusy
    }

    pub(super) fn start_own(&mut self) -> Phase {
        if let Some(port) = (self.start_fail.busy_proxy)() {
            return self.refuse_start(port);
        }
        match (self.spawn)() {
            Ok(child) => {
                self.say(format!("node started, pid {}", child.id()));
                self.show(grey_view(PageState::Starting, NodeState::Starting));
                Phase::OwnNode {
                    child,
                    started_at: Instant::now(),
                    seen_200: false,
                }
            }
            Err(e) => {
                self.say(format!("node failed to start: {e}"));
                self.note_start(StartNote::Idle);
                self.show(ABSENT_VIEW);
                Phase::Absent
            }
        }
    }

    /// A poll tick; the request races against quit. Dispatch by phase is in `tick_own`/`tick_foreign`.
    pub(super) async fn tick(
        &mut self,
        phase: &mut Phase,
        quit_triggers: &mut QuitTriggers,
    ) -> Result<(), QuitCause> {
        match phase {
            Phase::OwnNode { .. } => self.tick_own(phase, quit_triggers).await,
            Phase::ForeignNode { .. } => self.tick_foreign(phase, quit_triggers).await,
            Phase::Absent | Phase::PortBusy => {
                let reply = quit_triggers
                    .race_with_quit(fetch_node_reply(self.port, &self.token_path))
                    .await?;
                *phase = self.enter(reply, false);
                Ok(())
            }
            Phase::Deciding | Phase::Disabled => Ok(()),
        }
    }

    /// `Phase::OwnNode` on a tick: the child exited — "Absent"; otherwise a request and a view by patience/200.
    async fn tick_own(
        &mut self,
        phase: &mut Phase,
        quit_triggers: &mut QuitTriggers,
    ) -> Result<(), QuitCause> {
        let Phase::OwnNode {
            child,
            started_at,
            seen_200,
        } = phase
        else {
            unreachable!("tick_own is only for Phase::Own")
        };
        if self.check_own_child(child) {
            *phase = Phase::Absent;
            self.show(ABSENT_VIEW);
            return Ok(());
        }
        self.poll_own_node(*started_at, seen_200, quit_triggers)
            .await
    }

    /// Checks whether our own child has exited; if so, logs it and notes the exit. Returns `true` on exit.
    fn check_own_child(&mut self, child: &mut Child) -> bool {
        let (code, status) = match child.try_wait() {
            Ok(Some(status)) => (child_status_text(&status), Some(status)),
            Err(_) => (KILLED_BY_SIGNAL_TEXT.to_string(), None),
            Ok(None) => return false,
        };
        self.say(format!("node stopped, code {code}"));
        self.note_child_exit(status);
        true
    }

    /// A request to our own node and a view by patience/200.
    async fn poll_own_node(
        &mut self,
        started_at: Instant,
        seen_200: &mut bool,
        quit_triggers: &mut QuitTriggers,
    ) -> Result<(), QuitCause> {
        let reply = quit_triggers
            .race_with_quit(fetch_node_reply(self.port, &self.token_path))
            .await?;
        let shown = match &reply {
            Ok(Reply::Ok(state)) => views_from_state_json(state, &self.proxy),
            _ => None,
        };
        let v = match shown {
            Some((menu, view)) => {
                *seen_200 = true;
                self.ask_release().await;
                self.watch_reply_events(&reply);
                self.show_exits(menu);
                view
            }
            _ if *seen_200 => RUNNING_UNAVAILABLE_VIEW,
            _ if started_at.elapsed() > self.timing.own_unavailable_after => {
                grey_view(PageState::Unavailable, NodeState::Starting)
            }
            _ => grey_view(PageState::Starting, NodeState::Starting),
        };
        self.show(v);
        Ok(())
    }

    /// `Phase::ForeignNode` on a tick: a request and a counter of consecutive failures.
    async fn tick_foreign(
        &mut self,
        phase: &mut Phase,
        quit_triggers: &mut QuitTriggers,
    ) -> Result<(), QuitCause> {
        let Phase::ForeignNode { failed_poll_count } = phase else {
            unreachable!("tick_foreign is only for Phase::Foreign")
        };
        let reply = quit_triggers
            .race_with_quit(fetch_node_reply(self.port, &self.token_path))
            .await?;
        let shown = match &reply {
            Ok(Reply::Ok(state)) => views_from_state_json(state, &self.proxy),
            _ => None,
        };
        match (&reply, shown) {
            (_, Some((menu, view))) => {
                *failed_poll_count = 0;
                self.ask_release().await;
                self.watch_reply_events(&reply);
                self.show_exits(menu);
                self.show(view);
            }
            (Err(_), None) => {
                *failed_poll_count += 1;
                if *failed_poll_count >= self.timing.foreign_gone_after_failures {
                    self.say("node stopped".to_string());
                    *phase = Phase::Absent;
                    self.show(ABSENT_VIEW);
                } else {
                    self.show(RUNNING_UNAVAILABLE_VIEW);
                }
            }
            // 401 and other replies mean the node is in place, the counter does not grow.
            (Ok(_), None) => self.show(RUNNING_UNAVAILABLE_VIEW),
        }
        Ok(())
    }
}
