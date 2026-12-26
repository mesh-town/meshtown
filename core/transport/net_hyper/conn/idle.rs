//! Idle state of one session: reads the idle switch and tells the write loops of the session their mode.
//! The control loop calls `recompute` when the switch changes.

use crate::transport::net::idle::{link_mode, IdleSwitch, IdleWatch, LinkMode};
use tokio::sync::watch;

pub(super) struct SessionIdle {
    switch: watch::Receiver<bool>,
    beat: watch::Receiver<u64>,
    mode: watch::Sender<LinkMode>,
}

impl SessionIdle {
    pub(super) fn new(source: &IdleSwitch) -> SessionIdle {
        let switch = source.watch();
        let beat = source.beat();
        let mode = watch::Sender::new(link_mode(*switch.borrow()));
        SessionIdle { switch, beat, mode }
    }

    /// The switch as it was at the start of the session: a later change is still new to the reader.
    pub(super) fn switch(&self) -> watch::Receiver<bool> {
        self.switch.clone()
    }

    pub(super) fn watch(&self) -> IdleWatch {
        IdleWatch {
            mode: self.mode.subscribe(),
            beat: self.beat.clone(),
        }
    }

    pub(super) fn recompute(&self) {
        let now = link_mode(*self.switch.borrow());
        self.mode
            .send_if_modified(|mode| std::mem::replace(mode, now) != now);
    }
}
