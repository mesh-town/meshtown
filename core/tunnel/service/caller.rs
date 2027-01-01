//! Who sends a request to the service: the process and its user.

/// The program behind a connection. `user` is its uid or SID as text; `None` when the system does not tell it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Caller {
    pub(crate) pid: u32,
    pub(crate) user: Option<String>,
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
