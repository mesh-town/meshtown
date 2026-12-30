//! What a link keeps until the next frame of its node. A node in idle mode sleeps its radio between the beats:
//! a `hello` for it waits, and so does a caller that wants to send to it. The drop of a link ends each wait.

use super::wire::Frame;
use crate::members::hello::hello_author;
use tokio::sync::{mpsc, oneshot};

/// How many frames one link holds. A new frame above the limit is dropped: a `hello` comes again.
pub(super) const HELD_FRAMES: usize = 128;

#[derive(Default)]
pub struct Held {
    frames: Vec<Frame>,
    /// The drop of a sender ends its wait.
    waiters: Vec<oneshot::Sender<()>>,
}

impl Held {
    /// `true`: the frame can wait for the node. Records of documents cannot.
    pub(super) fn can_wait(frame: &Frame) -> bool {
        matches!(frame, Frame::Msg { body, .. } if hello_author(body).is_some())
    }

    pub(super) fn hold(&mut self, frame: Frame) {
        if self.frames.len() < HELD_FRAMES {
            self.frames.push(frame);
        }
    }

    pub(super) fn wait(&mut self, done: oneshot::Sender<()>) {
        self.waiters.push(done);
    }

    /// A frame came: queues the held frames and ends the waits. `false`: the queue is full.
    pub(super) fn release(&mut self, out: &mpsc::Sender<Frame>) -> bool {
        let fits = self.frames.drain(..).all(|f| out.try_send(f).is_ok());
        self.waiters.clear();
        fits
    }
}
