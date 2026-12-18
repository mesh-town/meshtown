//! `TrayCmd`, the command to the tray, and `CmdTx`, its cloneable sender. A child module of `core`.

use std::sync::{Arc, Mutex};

use crate::tray::app::tray_actions::{InviteNote, ServeNote};
use crate::tray::backend::TrayBackend;

/// A command to the tray: update the icon/menu from the node snapshot, update the "Exit via…" submenu, a click on a
/// menu item, a spinner tick, end the process with a code.
pub(crate) enum TrayCmd {
    Update(crate::tray::app::view::View),
    ExitMenu(crate::tray::app::exit_menu::ExitMenu),
    Menu(String),
    /// The icon was pressed and the menu is about to open.
    MenuOpened,
    /// What the invite item shows (the "copied" label, a refusal reason, or idle).
    Invite(InviteNote),
    /// Note on the "Allow sites to open via this computer" checkbox (edit failure or idle).
    Serve(ServeNote),
    /// Why the node did not start (or `Idle`).
    StartFail(crate::tray::app::start_note::StartNote),
    /// A spinner tick of the ticker of the given generation; stale ones are ignored.
    SpinTick(u64),
    QuitWithCode(i32),
}

/// A cloneable command sender. The `Sender` is under a `Mutex`, not bare: the closure of
/// `MenuEvent::set_event_handler` requires `Send + Sync`, while `mpsc::Sender` is only `Send`
/// (the `menu_event` module of the `muda` crate); the `Mutex` gives `Sync`, the `Arc` gives cheap shared ownership of
/// one channel when cloning.
#[derive(Clone)]
pub struct CmdTx {
    tx: Arc<Mutex<std::sync::mpsc::Sender<TrayCmd>>>,
    tray: &'static dyn TrayBackend,
}

impl CmdTx {
    /// Wraps the sender of the channel and the backend to wake.
    pub(super) fn new(
        sender: std::sync::mpsc::Sender<TrayCmd>,
        tray: &'static dyn TrayBackend,
    ) -> Self {
        Self {
            tx: Arc::new(Mutex::new(sender)),
            tray,
        }
    }

    /// Puts a command into the channel and wakes the platform loop: lock, send, release the lock,
    /// wake. A broken channel (the loop has already exited) is not the caller's error: the command is lost.
    pub fn send(&self, cmd: TrayCmd) {
        {
            let sender = self.tx.lock().expect("CmdTx: sender mutex poisoned");
            let _ = sender.send(cmd);
        }
        self.tray.wake();
    }
}
