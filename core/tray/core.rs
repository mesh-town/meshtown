//! Command channel and dispatcher: `Core`, `channel()`/`run()`, `dispatch_tray_cmd()` — the only
//! place of logic on top of a command; `TrayCmd`/`CmdTx` are in `core_cmd.rs`. It knows nothing about the node, the page or `meshtown`.

use super::actions_ui::ActionsUi;
use super::backend::TrayBackend;
use super::frame_cache::FrameCache;
use super::menu_build::{
    build_icons, build_menu, install_menu_handler, install_tray_handler, TrayUi,
};
use super::nets_click::{menu_facts, MenuFacts};
use super::spin::Spin;
use crate::tray::app::proxy_state::{ProxyOff, ProxyState};
use crate::tray::app::start_note::StartNote;
use crate::tray::app::tray_actions::{InviteNote, ServeNote};
use crate::tray::app::view::{start_enabled, stop_enabled};

#[path = "core_apply.rs"]
mod apply;
#[path = "core_cmd.rs"]
mod cmd;
#[path = "core_menu_ids.rs"]
mod menu_ids;

pub(crate) use cmd::{CmdTx, TrayCmd};
pub(crate) use menu_ids::*;

pub(crate) use super::node_cmd::{NodeCmd, NodeCmdTx};

/// Gets the node page link at the moment of the "Open" click (`None` — there is no page right now).
pub type LinkFn = fn() -> Option<String>;

/// State of the platform loop: the command channel, its own sender (for `attach_ui`), the quit
/// signal, the page link, the sender of commands to the node poller, the raised icon (if any),
/// the last view/chosen exit/proxy — kept even without a raised icon, `apply_*`
/// remembers them in any case.
pub struct Core {
    rx: std::sync::mpsc::Receiver<TrayCmd>,
    tx: CmdTx,
    quit: crate::tray::app::quit::QuitSignal,
    page_url_fn: LinkFn,
    node_cmd_tx: NodeCmdTx,
    tray: &'static dyn TrayBackend,
    ui: Option<TrayUi>,
    view: crate::tray::app::view::View,
    route: crate::tray::app::view::RouteLine,
    proxy: ProxyState,
    invite_note: InviteNote,
    serve_note: ServeNote,
    start_note: StartNote,
    serves_exit: bool,
    members: crate::tray::app::snapshot::TrayMembers,
    /// This node relays between other members: the line under the status line.
    relaying: bool,
    /// This computer's own exit turns members away in a shown network.
    own_overloaded: bool,
    spin: Spin,
    /// The network the flat menu works with; `None` is the main one.
    flat_slot: Option<String>,
    facts: MenuFacts,
    /// The network the last "Invite a member" click was for.
    invite_slot: Option<String>,
    /// Names of the shown networks that have no connection.
    offline_nets: Vec<(String, u32)>,
    /// The last applied "Exit via…" model, for the optimistic re-application on a click.
    last_exit: Option<crate::tray::app::exit_menu::ExitMenu>,
    /// The `tunnel` block of the last snapshot.
    tunnel: Option<crate::tray::app::snapshot::TrayTunnel>,
    tunnel_hold: super::tunnel_hold::TunnelHold,
}

impl Core {
    /// Raises the icon and the menu once: an icon cache by color, the menu, `MenuEvent::set_event_handler`.
    /// A repeat after `Err` is allowed: on `Err` nothing is stored; after `Ok` do not call it again.
    pub fn attach_ui(&mut self) -> Result<(), String> {
        let icons = build_icons()?;
        let exit = super::exit_menu::ExitUi::build()?;
        let mut actions = ActionsUi::build(self.invite_note);
        let (menu, status_item, open_item, node_item, proxy_item, about_item) = build_menu(
            self.view,
            &self.route,
            &self.proxy,
            exit.submenu(),
            &mut actions,
        )?;

        let relaying = super::relaying_item::RelayingUi::new(menu.clone());
        let admit = super::admit_item::AdmitUi::new(menu.clone());
        let overload = super::overload_item::OverloadUi::new(menu.clone());
        let nets = super::nets_ui::NetsUi::new(menu.clone());
        let extras = super::extras_ui::ExtrasUi::new(menu.clone());
        let tunnel = super::tunnel_item::TunnelUi::new(menu.clone());
        let icon = super::menu_build::view_icon(&icons, self.icon_key())?;
        let tray = tray_icon::TrayIconBuilder::new()
            .with_icon(icon)
            .with_menu(Box::new(menu))
            .with_tooltip(self.menu_first_line())
            .build()
            .map_err(|e| e.to_string())?;

        install_menu_handler(self.tx.clone());
        install_tray_handler(self.tx.clone());

        self.ui = Some(TrayUi {
            tray_icon_handle: tray,
            status_item,
            open_item,
            about_item,
            node_item,
            proxy_item,
            icons,
            shown_icon_key: self.icon_key(),
            frames: FrameCache::new(),
            exit_submenu: exit,
            actions,
            relaying,
            admit,
            overload,
            nets,
            extras,
            tunnel,
        });
        self.refresh_ui();
        if let Some(menu) = self.last_exit.take() {
            self.apply_exits(menu);
        }
        Ok(())
    }

    /// Handles all commands accumulated in the channel until it is empty. `QuitWithCode` stops handling and
    /// returns its code.
    pub fn drain_commands(&mut self) -> Option<i32> {
        while let Ok(cmd) = self.rx.try_recv() {
            if let Some(code) = self.dispatch_tray_cmd(cmd) {
                return Some(code);
            }
        }
        None
    }

    /// Handles commands in a blocking way until `QuitWithCode`, returns its code. The channel does not break while
    /// `self` is alive — `Core` holds its own sender (the `tx` field).
    pub fn recv_blocking(&mut self) -> i32 {
        loop {
            let cmd = self
                .rx
                .recv()
                .expect("the channel is alive: Core holds its own CmdTx");
            if let Some(code) = self.dispatch_tray_cmd(cmd) {
                return code;
            }
        }
    }

    /// Removes the icon (Windows calls it before `exit_now` — otherwise a ghost stays in the tray).
    pub fn drop_ui(&mut self) {
        self.ui = None;
    }

    /// The only place of logic on top of a command.
    fn dispatch_tray_cmd(&mut self, cmd: TrayCmd) -> Option<i32> {
        match cmd {
            TrayCmd::Update(view) => {
                self.apply_update(view);
                None
            }
            TrayCmd::ExitMenu(menu) => {
                self.apply_exits(menu);
                None
            }
            TrayCmd::Menu(id) => {
                self.handle_menu(&id);
                None
            }
            TrayCmd::MenuOpened => {
                self.refresh_node();
                None
            }
            TrayCmd::Invite(note) => {
                self.apply_invite(note);
                None
            }
            TrayCmd::Serve(note) => {
                self.apply_serve(note);
                None
            }
            TrayCmd::StartFail(note) => {
                self.apply_start_note(note);
                None
            }
            TrayCmd::SpinTick(generation) => {
                self.apply_spin_tick(generation);
                None
            }
            TrayCmd::QuitWithCode(code) => Some(code),
        }
    }

    /// The raised tray icon, for platform code that needs the native handle; `None` until `attach_ui`.
    pub fn tray_icon(&self) -> Option<&tray_icon::TrayIcon> {
        self.ui.as_ref().map(|ui| &ui.tray_icon_handle)
    }
}

/// Builds the command channel and the platform loop state; the platform is reached only through `tray`.
pub(crate) fn channel(
    quit: crate::tray::app::quit::QuitSignal,
    page_url_fn: LinkFn,
    node_cmd_tx: NodeCmdTx,
    tray: &'static dyn TrayBackend,
) -> (CmdTx, Core) {
    let (sender, rx) = std::sync::mpsc::channel();

    let tx = CmdTx::new(sender, tray);
    let core = Core {
        rx,
        tx: tx.clone(),
        quit,
        page_url_fn,
        node_cmd_tx,
        tray,
        ui: None,
        view: crate::tray::app::view::View::initial(),
        route: crate::tray::app::view::RouteLine::Direct,
        proxy: ProxyState::Off(ProxyOff::DisabledInSettings),
        invite_note: InviteNote::Idle,
        serve_note: ServeNote::Idle,
        start_note: StartNote::Idle,
        serves_exit: false,
        members: Default::default(),
        relaying: false,
        own_overloaded: false,
        spin: Spin::new(),
        flat_slot: None,
        facts: MenuFacts::default(),
        invite_slot: None,
        offline_nets: Vec::new(),
        last_exit: None,
        tunnel: None,
        tunnel_hold: Default::default(),
    };
    (tx, core)
}

/// The platform tray loop: handles commands and never returns (exits through
/// `app::quit::exit_now`). The loop belongs to the backend the channel was built with.
pub(crate) fn run(core: Core) -> ! {
    let tray = core.tray;
    tray.run(core)
}

/// The only output of the `tray` module: `[tray] …`, without the `say()` timestamp — `tray/*` does not
/// see the `meshtown` crate; the platform `run` prints it.
pub fn log_tray(text: &str) {
    use std::io::Write as _;
    // A closed stdout must not panic: the release build aborts on a panic.
    let _ = writeln!(std::io::stdout().lock(), "[tray] {text}");
}

#[path = "core_menu.rs"]
mod menu;

#[path = "core_line.rs"]
mod line;

#[path = "core_wait.rs"]
mod wait;

#[cfg(test)]
#[path = "core_tests.rs"]
mod tests;
