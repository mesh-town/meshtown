//! The `attach`/`detach` cycle of `NodeCtl` and the command queue read (`next_command`).

use std::sync::Arc;

use crate::node::RunningNode;
use crate::web_gui::NodeStatus;

use super::super::closed_feed::abort_task;
use super::super::live_paths::apply_pending_handles;
use super::super::task::snapshot_task;
use super::{Cmd, NodeCtl, Phase};

impl NodeCtl {
    /// The node is up: the snapshot task generation grows, deferred live paths are applied,
    /// and the background collection starts.
    pub(crate) fn attach(&self, node: &RunningNode) {
        let node = Arc::new(node.clone());
        let (task_gen, pending, effective_settings) = {
            let mut st = self
                .ctl_shared
                .ctl_state
                .lock()
                .unwrap_or_else(|e| e.into_inner());
            st.snapshot_gen += 1;
            abort_task(&mut st.closed_task);
            st.node = Some(node.clone());
            super::super::last_id::remember_id(&mut st, &node);
            st.cache = None;
            if !matches!(st.phase, Phase::Stopping) {
                st.phase = Phase::Up;
            }
            let pending = std::mem::take(&mut st.pending);
            (st.snapshot_gen, pending, st.effective_settings.clone())
        };
        apply_pending_handles(&node, &pending, &effective_settings);
        self.publish_guard_sources(node.members.clone(), node.checks.clone());
        let task = crate::node::output::spawn_on(
            &self.rt,
            snapshot_task(self.ctl_shared.clone(), task_gen, node.clone()),
        );
        let closed_task = self.start_closed_feed(node.access.clone());
        let mut st = self
            .ctl_shared
            .ctl_state
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        st.task = Some(task);
        st.closed_task = Some(closed_task);
    }

    /// The node goes away: the snapshot task is aborted, the state is cleared, the phase follows `next`
    /// (`Starting` — a new restart cycle, otherwise `Stopping`).
    pub(crate) fn detach(&self, next: NodeStatus) {
        let mut st = self
            .ctl_shared
            .ctl_state
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        st.snapshot_gen += 1;
        if let Some(task) = st.task.take() {
            task.abort();
        }
        st.node = None;
        st.cache = None;
        st.pending.clear();
        abort_task(&mut st.closed_task);
        self.ctl_shared.closed.send_replace(None);
        st.phase = if matches!(next, NodeStatus::Starting) {
            Phase::Starting
        } else {
            Phase::Stopping
        };
    }

    /// Waits for the next command for `run_node_with_ctl`: `recv().await` first, then everything in the queue
    /// is folded — `Stop` wins, then `LeaveNet`, otherwise the last `Switch` stays.
    pub(crate) async fn next_command(&self) -> Cmd {
        let mut rx = self.cmd_rx.lock().await;
        let mut cmd = rx.recv().await.expect("cmd_tx lives as long as NodeCtl");
        while let Ok(next) = rx.try_recv() {
            cmd = match (cmd, next) {
                (_, Cmd::Stop) => Cmd::Stop,
                (Cmd::Stop, _) => Cmd::Stop,
                (leave @ Cmd::LeaveNet { .. }, Cmd::Switch { .. }) => leave,
                (Cmd::Switch { secret: early, .. }, Cmd::Switch { key, peers, secret }) => {
                    Cmd::Switch {
                        key,
                        peers,
                        secret: secret.or(early),
                    }
                }
                (_, other) => other,
            };
        }
        cmd
    }
}
