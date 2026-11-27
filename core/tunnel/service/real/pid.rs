//! A process known by its pid, for the platforms where the pid is all there is to hold.

use crate::tunnel::service::session::Owner;

pub(crate) struct Process(u32);

impl Process {
    pub(crate) fn open(pid: u32) -> Option<Self> {
        crate::tunnel::parent::pid_alive(pid).then_some(Self(pid))
    }
}

impl Owner for Process {
    fn alive(&self) -> bool {
        crate::tunnel::parent::pid_alive(self.0)
    }
}
