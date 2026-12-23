//! What the controller needs from the outside.

use std::time::Duration;

use crate::node::start::iface_hook::{set_out_iface, tunnel_iface};
use crate::tunnel::client::{ask, Cmd, Reply};
use crate::tunnel::elevate::service_ask;
#[cfg(any(windows, target_os = "macos", target_os = "linux"))]
use crate::tunnel::elevate::service_installed;
use crate::tunnel::guard::{physical_iface, GuardError};
use crate::web_gui::ActionError;

/// How to reach a started helper.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Session {
    pub(crate) port: u16,
    pub(crate) token: String,
}

/// The helper's control channel.
pub(crate) trait HelperLink {
    async fn status(&self, session: &Session) -> anyhow::Result<Reply>;
    async fn stop(&self, session: &Session) -> anyhow::Result<Reply>;
    async fn reload(&self, session: &Session) -> anyhow::Result<Reply>;
    /// Whether the tunnel service answers right now, with no session. Only the service can come back by itself:
    /// by default nothing answers.
    async fn answers(&self) -> bool {
        false
    }
    /// Lifts the protection of the apps that the tunnel service keeps after a stop. Only the Windows service has
    /// any: by default there is nothing to lift and nothing is asked.
    async fn release(&self, _session: &Session) -> anyhow::Result<Reply> {
        Ok(idle_reply())
    }
    /// Whether the tunnel service is on this machine. Without it there is nothing to lift: by default it is there.
    async fn installed(&self) -> bool {
        true
    }
    /// Tells the tunnel service the new list and strictness while no tunnel runs; only the service keeps a
    /// protection, so by default nothing is asked.
    async fn hold(&self, _apps: &[String], _hold: bool) -> anyhow::Result<Reply> {
        Ok(idle_reply())
    }
}

fn idle_reply() -> Reply {
    Reply {
        state: "idle".into(),
        iface: String::new(),
        reason: String::new(),
        proto: 0,
    }
}

/// The node's own sockets: they leave through the physical interface (`Some`) or are plain again (`None`). The
/// real one sets the interface name and restarts the node's stack.
pub(crate) trait Rebind {
    /// `false`: the sockets could not be made to follow, so the tunnel must not be started over them.
    async fn rebind(&self, iface: Option<&str>) -> bool;
}

/// One restart to ask for: a live slot's. `Busy` means "not now, ask again".
pub(crate) type Restarter = Box<dyn Fn() -> Result<(), ActionError> + Send + Sync>;

/// Where a slot is after a restart was asked for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum SlotState {
    /// Up, or idle without a network (nothing to wait for).
    Up,
    /// The start failed; the slot waits for another restart.
    Failed,
    /// Starting or stopping.
    InFlight,
}

/// One live slot: its restart and a look at its phase.
pub(crate) struct SlotProbe {
    pub(crate) restart: Restarter,
    pub(crate) state: Box<dyn Fn() -> SlotState + Send + Sync>,
}

/// The restarts of every live slot of the node (each slot's transport sockets are created once).
pub(crate) trait Restart {
    fn restarters(&self) -> Vec<Restarter>;

    /// The slots with a look at their phase; by default every restart counts as done as soon as it is taken.
    fn slots(&self) -> Vec<SlotProbe> {
        let up = || SlotState::Up;
        let probe = |restart| SlotProbe {
            restart,
            state: Box::new(up),
        };
        self.restarters().into_iter().map(probe).collect()
    }
}

/// Where the wish `tunnel.enabled` is kept: the main settings file.
pub(crate) trait SavedWish: Send + Sync {
    /// Writes `tunnel.enabled = false` to the file; a file that already says so is a success.
    fn save_off(&self) -> Result<(), String>;
}

/// The saved wish of a controller that has no settings file behind it.
pub(super) struct NoFile;

impl SavedWish for NoFile {
    fn save_off(&self) -> Result<(), String> {
        Err("there is no settings file".to_string())
    }
}

/// The physical interface of the default route.
pub(crate) trait Route {
    async fn physical_iface(&self) -> Result<String, GuardError>;
}

/// The real channel.
#[cfg_attr(
    any(windows, target_os = "macos", target_os = "linux"),
    allow(dead_code)
)]
pub(crate) struct ClientLink;

impl HelperLink for ClientLink {
    async fn status(&self, s: &Session) -> anyhow::Result<Reply> {
        ask(s.port, &s.token, Cmd::Status).await
    }

    async fn stop(&self, s: &Session) -> anyhow::Result<Reply> {
        ask(s.port, &s.token, Cmd::Stop).await
    }

    async fn reload(&self, s: &Session) -> anyhow::Result<Reply> {
        ask(s.port, &s.token, Cmd::Reload).await
    }
}

/// The channel to the tunnel service (Windows, macOS): the pipe takes no session, the service is one for the machine.
#[cfg_attr(
    not(any(windows, target_os = "macos", target_os = "linux")),
    allow(dead_code)
)]
pub(crate) struct ServiceLink;

impl HelperLink for ServiceLink {
    async fn status(&self, _: &Session) -> anyhow::Result<Reply> {
        service_ask(Cmd::Status).await
    }

    async fn stop(&self, _: &Session) -> anyhow::Result<Reply> {
        service_ask(Cmd::Stop).await
    }

    async fn reload(&self, _: &Session) -> anyhow::Result<Reply> {
        service_ask(Cmd::Reload).await
    }

    async fn release(&self, _: &Session) -> anyhow::Result<Reply> {
        service_ask(Cmd::Release).await
    }

    async fn answers(&self) -> bool {
        service_ask(Cmd::Status).await.is_ok()
    }

    #[cfg(any(windows, target_os = "macos", target_os = "linux"))]
    async fn installed(&self) -> bool {
        crate::node::output::spawn_blocking(service_installed)
            .await
            .unwrap_or(true)
    }

    async fn hold(&self, apps: &[String], hold: bool) -> anyhow::Result<Reply> {
        service_ask(Cmd::hold(apps, hold)).await
    }
}

/// The real route lookup.
pub(crate) struct SystemRoute;

impl Route for SystemRoute {
    async fn physical_iface(&self) -> Result<String, GuardError> {
        physical_iface().await
    }
}

/// How often a restart that the node is not ready for is asked again, and for how long: a node that is still
/// starting takes it as soon as it is up.
pub(super) const RESTART_RETRY: Duration = Duration::from_millis(500);
pub(super) const RESTART_TRIES: u32 = 120;
/// How often a slot whose start failed is restarted again before the rebinding fails.
const SLOT_RETRIES: u32 = 3;

/// The real rebinding: sets the interface the node's own sockets are bound to and restarts every slot, whose
/// transport sockets are created once and so only follow a restart; it returns when every slot is up again. The
/// same name again changes nothing. A slot that stays busy, or whose start keeps failing, for the whole wait is
/// a failure.
pub(crate) struct NodeRebind<T>(pub(crate) T);

/// A slot on its way back: whether its restart was taken and how many times a failed start was repeated.
struct Pending {
    slot: SlotProbe,
    taken: bool,
    retries: u32,
}

enum Step {
    Done,
    Keep,
    Fail,
}

impl Pending {
    /// Asks for the restart (`Busy`: again next time), then looks at the slot.
    fn step(&mut self) -> Step {
        if !self.taken {
            self.taken = !matches!((self.slot.restart)(), Err(ActionError::Busy(_)));
        }
        match (self.taken, (self.slot.state)()) {
            (false, _) | (true, SlotState::InFlight) => Step::Keep,
            (true, SlotState::Up) => Step::Done,
            (true, SlotState::Failed) => self.again(),
        }
    }

    fn again(&mut self) -> Step {
        self.retries += 1;
        self.taken = false;
        match self.retries > SLOT_RETRIES {
            true => Step::Fail,
            false => Step::Keep,
        }
    }
}

impl<T: Restart> Rebind for NodeRebind<T> {
    async fn rebind(&self, iface: Option<&str>) -> bool {
        let now = tunnel_iface().current();
        if now.as_deref() == iface {
            return true;
        }
        set_out_iface(iface);
        let wrap = |slot| Pending {
            slot,
            taken: false,
            retries: 0,
        };
        let mut waiting: Vec<Pending> = self.0.slots().into_iter().map(wrap).collect();
        for _ in 0..RESTART_TRIES {
            let mut failed = false;
            waiting.retain_mut(|p| match p.step() {
                Step::Done => false,
                Step::Keep => true,
                Step::Fail => {
                    failed = true;
                    false
                }
            });
            if failed {
                return false;
            }
            if waiting.is_empty() {
                return true;
            }
            tokio::time::sleep(RESTART_RETRY).await;
        }
        false
    }
}
