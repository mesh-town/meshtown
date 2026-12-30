//! A timer of this node that waits for the common beat while the node is idle, so that its packets go out together
//! with the keepalives of the links. It does not change the period: the caller owns the timer.

use std::future::Future;

use tokio::sync::watch;

use crate::transport::net::idle::{self, changed, IdleSwitch};

pub(crate) struct BeatWait {
    on: watch::Receiver<bool>,
    beat: watch::Receiver<u64>,
    /// The timer ended and `due` did not return yet.
    expired: bool,
}

impl BeatWait {
    pub(crate) fn new(idle: &IdleSwitch) -> BeatWait {
        BeatWait {
            on: idle.watch(),
            beat: idle.beat(),
            expired: false,
        }
    }

    /// The wait on the switch of this process.
    pub(crate) fn process() -> BeatWait {
        BeatWait::new(idle::process())
    }

    /// Ends when `timer` ends; while the node is idle, on the first beat after that. The end of the idle mode
    /// ends the wait at once. Cancel safe: after the timer ended, the next call ignores its own `timer`.
    pub(crate) async fn due(&mut self, timer: impl Future<Output = ()>) {
        if !self.expired {
            timer.await;
            self.expired = true;
            self.beat.mark_unchanged();
        }
        while *self.on.borrow_and_update() {
            tokio::select! {
                biased;
                _ = changed(&mut self.on) => {}
                _ = changed(&mut self.beat) => break,
            }
        }
        self.expired = false;
    }
}

#[cfg(test)]
#[path = "beat_wait_tests.rs"]
mod tests;
