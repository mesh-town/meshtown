//! The silence deadline of each control stream read. It follows the mode of the session while a read waits.
//! A new handshake of a node that can fall asleep says that the node is awake now: a session of that node
//! must get a frame soon, or it is a leftover of an old connection.

use super::idle::{LimitInputs, SessionIdle};
use super::DEAD_AFTER;
use crate::transport::net::idle::{changed, LinkMode};
use std::future::Future;
use std::pin::pin;
use tokio::time::{sleep_until, Instant};

pub(super) struct ReadLimit {
    inputs: LimitInputs,
    /// The mode that the reader saw last.
    seen: LinkMode,
    start: Instant,
    end: Instant,
}

impl ReadLimit {
    pub(super) fn new(idle: &SessionIdle) -> ReadLimit {
        let inputs = idle.limit_inputs();
        let seen = *inputs.mode.borrow();
        let now = Instant::now();
        ReadLimit {
            inputs,
            seen,
            start: now,
            end: now,
        }
    }

    /// `None` — silence for too long. The read is pinned: a change does not cancel it. `ping` asks the other node
    /// for a frame when a handshake makes the limit shorter: the node can fall asleep before the next timer `Ping`.
    pub(super) async fn guard<F: Future>(
        &mut self,
        idle: &SessionIdle,
        ping: impl Fn(),
        read: F,
    ) -> Option<F::Output> {
        let mut read = pin!(read);
        self.seen = *self.inputs.mode.borrow_and_update();
        self.start = Instant::now();
        self.end = self.start + self.seen.dead_after(DEAD_AFTER);
        loop {
            tokio::select! {
                biased;
                _ = changed(&mut self.inputs.sleepers) => {
                    // The write loop can be late with the new mode.
                    idle.recompute();
                    self.follow_mode();
                    if self.follow_handshake() {
                        ping();
                    }
                }
                _ = changed(&mut self.inputs.mode) => self.follow_mode(),
                out = &mut read => return Some(out),
                _ = sleep_until(self.end) => return None,
            }
        }
    }

    /// The new limit counts from the start of the read. A shorter limit gives at least `DEAD_AFTER` from now:
    /// the other node was possibly silent for a long time under the old one.
    fn follow_mode(&mut self) {
        let now = *self.inputs.mode.borrow_and_update();
        let before = std::mem::replace(&mut self.seen, now);
        let (old, new) = (before.dead_after(DEAD_AFTER), now.dead_after(DEAD_AFTER));
        // With the same limit, only the end of the sleeper mode cancels the effect of a handshake.
        let kept = old == new && (before != LinkMode::SleeperThere || before == now);
        if kept {
            return;
        }
        let end = self.start + new;
        self.end = match new < old {
            true => end.max(Instant::now() + DEAD_AFTER),
            false => end,
        };
    }

    /// `true` — the node must show life now. Only a second handshake counts, not the first mark. In the idle mode
    /// the node can be silent.
    fn follow_handshake(&mut self) -> bool {
        let sleepers = self.inputs.sleepers.borrow_and_update();
        let now = sleepers.get(&self.inputs.peer).copied();
        drop(sleepers);
        let before = std::mem::replace(&mut self.inputs.handshake, now);
        let again = before.is_some() && now.is_some() && now != before;
        let shorter = again && self.seen == LinkMode::SleeperThere;
        if shorter {
            self.end = self.end.min(Instant::now() + DEAD_AFTER);
        }
        shorter
    }
}
