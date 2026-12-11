//! The hold of a "Virtual network" click: the item shows what the user asked for until the node confirms it.
//!
//! What it does: keeps the asked value and the click time; `shown` gives the block the item must show.
//! What it does not do: it talks to no node and reads no clock — the caller passes `now`.
//! Links: `Core::click_tunnel` asks, `Core::apply_exits` reads.

use std::time::{Duration, Instant};

use super::node_cmd::NodeCmd;
use super::tunnel_item::click_cmd;
use crate::gui::tray::app::snapshot::TrayTunnel;

/// How long a click is shown before the snapshot rules again.
pub(crate) const TUNNEL_HOLD: Duration = Duration::from_secs(10);

/// The asked value and the time of the click; empty when there is no click to show.
#[derive(Default)]
pub(super) struct TunnelHold {
    asked: Option<(bool, Instant)>,
}

/// The block the item shows for the asked value `on`.
fn asked_block(on: bool) -> TrayTunnel {
    TrayTunnel {
        enabled: on,
        status: if on { "starting" } else { "off" }.to_string(),
        error: None,
    }
}

impl TunnelHold {
    /// The block to show: the held click, or the snapshot when the node agreed or the hold ran out.
    pub(super) fn shown(&mut self, snap: Option<&TrayTunnel>, now: Instant) -> Option<TrayTunnel> {
        let Some(snap) = snap else {
            self.asked = None;
            return None;
        };
        match self.asked {
            Some((on, at)) if snap.enabled != on && now.duration_since(at) < TUNNEL_HOLD => {
                Some(asked_block(on))
            }
            _ => {
                self.asked = None;
                Some(snap.clone())
            }
        }
    }

    /// A click: the command (the opposite of the shown mark) and the block to show at once.
    pub(super) fn click(
        &mut self,
        snap: Option<&TrayTunnel>,
        now: Instant,
    ) -> Option<(NodeCmd, TrayTunnel)> {
        let shown = self.shown(snap, now);
        let cmd = click_cmd(shown.as_ref())?;
        let on = cmd == NodeCmd::SetTunnel(true);
        self.asked = Some((on, now));
        Some((cmd, asked_block(on)))
    }
}

#[cfg(test)]
#[path = "tunnel_hold_tests.rs"]
mod tests;
