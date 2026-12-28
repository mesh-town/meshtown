//! One repeat of a failed dial. A node can lose a dial to a link that is silent and that the other side still
//! holds; after `dead_after` that link loses to the new one.

use super::topic::TopicCmd;
use crate::transport::net::id::PeerId;
use crate::transport::net::task_label;
use std::collections::HashSet;
use std::time::Duration;
use tokio::sync::mpsc;
use tokio::task::JoinSet;
use tokio::time::sleep;

pub(super) struct Redial {
    after: Duration,
    tx: mpsc::Sender<TopicCmd>,
    /// Peers that had their repeat since their last link.
    used: HashSet<PeerId>,
    waits: JoinSet<()>,
}

impl Redial {
    pub(super) fn new(after: Duration, tx: mpsc::Sender<TopicCmd>) -> Redial {
        Redial {
            after,
            tx,
            used: HashSet::new(),
            waits: JoinSet::new(),
        }
    }

    /// A dial to `peer` failed and there is no link: asks for one repeat after the wait.
    pub(super) fn failed(&mut self, peer: PeerId) {
        if !self.used.insert(peer) {
            return;
        }
        while self.waits.try_join_next().is_some() {}
        let (after, tx) = (self.after, self.tx.clone());
        task_label::spawn_in(&mut self.waits, async move {
            sleep(after).await;
            let _ = tx.send(TopicCmd::Redial { peer }).await;
        });
    }

    /// There is a link with `peer`: the next failed dial gets a repeat again.
    pub(super) fn linked(&mut self, peer: PeerId) {
        self.used.remove(&peer);
    }
}

#[cfg(test)]
#[path = "redial_tests.rs"]
mod tests;
