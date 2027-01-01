//! Who sends a request to the service: the process and its user.

/// The program behind a connection. `user` is its uid or SID as text; `None` when the system does not tell it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Caller {
    pub(crate) pid: u32,
    pub(crate) user: Option<String>,
}

/// The users that may change the list of any tunnel: root on Unix, SYSTEM on Windows.
const SYSTEM_USERS: [&str; 2] = ["0", "S-1-5-18"];

impl Caller {
    /// Whether this caller may change the list of the tunnel that `owner` started: the same process, the same
    /// known user, or a system user.
    pub(crate) fn may_change(&self, owner: &Caller) -> bool {
        self.pid == owner.pid || self.is_system() || self.is_user_of(owner)
    }

    fn is_system(&self) -> bool {
        self.user
            .as_deref()
            .is_some_and(|user| SYSTEM_USERS.contains(&user))
    }

    fn is_user_of(&self, owner: &Caller) -> bool {
        self.user.is_some() && self.user == owner.user
    }
}

/// Tests give a bare pid: all such callers are one user.
#[cfg(test)]
impl From<u32> for Caller {
    fn from(pid: u32) -> Self {
        Self {
            pid,
            user: Some("501".to_string()),
        }
    }
}
