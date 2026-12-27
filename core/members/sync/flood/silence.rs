//! The silence limit of one link reader, and the signs of life the reader gives to an idle node.
//! The limit follows the idle mode of the link while a read waits. When the other node enters or leaves the
//! idle mode, the reader queues one `Ping`; while that node is idle, each `Ping` from it gets one `Ping` back.
//! There is no frame parsing and no link state here.

use super::wire::Frame;
use crate::transport::net::idle::{changed, LinkMode};
use std::future::Future;
use std::pin::pin;
use std::time::Duration;
use tokio::sync::{mpsc, watch};
use tokio::time::{sleep_until, Instant};

pub struct Silence {
    mode: watch::Receiver<LinkMode>,
    /// The mode that the reader saw last.
    seen: LinkMode,
    normal: Duration,
    limit: Duration,
    /// The write queue of the link.
    out: mpsc::Sender<Frame>,
}

impl Silence {
    pub fn new(
        mut mode: watch::Receiver<LinkMode>,
        normal: Duration,
        out: mpsc::Sender<Frame>,
    ) -> Silence {
        let seen = *mode.borrow_and_update();
        Silence {
            mode,
            seen,
            normal,
            limit: seen.dead_after(normal),
            out,
        }
    }

    /// `None` — silence for longer than the limit. The read is pinned: a mode change does not cancel it.
    pub async fn guard<F: Future>(&mut self, read: F) -> Option<F::Output> {
        let mut read = pin!(read);
        let mut end = Instant::now() + self.limit;
        loop {
            tokio::select! {
                biased;
                _ = changed(&mut self.mode) => {
                    if self.follow_mode() {
                        end = Instant::now() + self.limit;
                    }
                }
                out = &mut read => return Some(out),
                _ = sleep_until(end) => return None,
            }
        }
    }

    /// `true` — the limit changed. The new limit starts now in full: the other node was possibly silent
    /// for a long time under the old one.
    fn follow_mode(&mut self) -> bool {
        let now = *self.mode.borrow_and_update();
        let before = std::mem::replace(&mut self.seen, now);
        // The timer of the writer stops or starts again now. Older versions keep a 30 s limit in all modes, and the
        // next `Ping` of the timer or the answer to their next beat can be too late: give a sign of life at once.
        if (now == LinkMode::IdleThere) != (before == LinkMode::IdleThere) {
            self.ping();
        }
        let limit = now.dead_after(self.normal);
        std::mem::replace(&mut self.limit, limit) != limit
    }

    /// Call it for each frame that arrives. Only an idle node gets an answer, else two nodes answer each
    /// other without end.
    pub fn heard(&self, frame: &Frame) {
        if self.seen == LinkMode::IdleThere && *frame == Frame::Ping {
            self.ping();
        }
    }

    /// A full queue is not an error: its frames show life too.
    fn ping(&self) {
        let _ = self.out.try_send(Frame::Ping);
    }
}
