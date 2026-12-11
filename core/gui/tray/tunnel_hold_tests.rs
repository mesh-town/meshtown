//! Tests for `tunnel_hold`: what the item shows right after a click.

use super::*;
use crate::gui::tray::tunnel_item::{view, TUNNEL_STARTING_TEXT, TUNNEL_TEXT};

fn block(enabled: bool, status: &str) -> TrayTunnel {
    TrayTunnel {
        enabled,
        status: status.to_string(),
        error: None,
    }
}

fn after(secs: u64, t0: Instant) -> Instant {
    t0 + Duration::from_secs(secs)
}

#[test]
fn click_while_starting_turns_off() {
    let mut hold = TunnelHold::default();
    let snap = block(true, "starting");

    let (cmd, _) = hold.click(Some(&snap), Instant::now()).unwrap();

    assert_eq!(cmd, NodeCmd::SetTunnel(false));
}

#[test]
fn click_on_shows_checked_starting_before_any_snapshot() {
    let mut hold = TunnelHold::default();
    let snap = block(false, "off");

    let (cmd, shown) = hold.click(Some(&snap), Instant::now()).unwrap();
    let v = view(Some(&shown)).unwrap();

    assert_eq!(cmd, NodeCmd::SetTunnel(true));
    assert!(v.checked && v.enabled);
    assert_eq!(v.text, TUNNEL_STARTING_TEXT);
}

#[test]
fn click_off_shows_unchecked_before_any_snapshot() {
    let mut hold = TunnelHold::default();
    let snap = block(true, "on");

    let (cmd, shown) = hold.click(Some(&snap), Instant::now()).unwrap();
    let v = view(Some(&shown)).unwrap();

    assert_eq!(cmd, NodeCmd::SetTunnel(false));
    assert!(!v.checked);
    assert_eq!(v.text, TUNNEL_TEXT);
}

#[test]
fn stale_snapshot_does_not_undo_the_click() {
    let t0 = Instant::now();
    let mut hold = TunnelHold::default();
    let stale = block(false, "off");
    hold.click(Some(&stale), t0);

    let shown = hold.shown(Some(&stale), after(2, t0)).unwrap();

    assert!(view(Some(&shown)).unwrap().checked);
}

#[test]
fn snapshot_with_asked_value_ends_the_hold() {
    let t0 = Instant::now();
    let mut hold = TunnelHold::default();
    hold.click(Some(&block(false, "off")), t0);

    let failed = block(true, "error");
    let shown = hold.shown(Some(&failed), after(2, t0)).unwrap();

    assert!(!view(Some(&shown)).unwrap().checked);
    assert_eq!(
        hold.shown(Some(&block(false, "off")), after(3, t0)),
        Some(block(false, "off"))
    );
}

#[test]
fn hold_ends_after_ten_seconds() {
    let t0 = Instant::now();
    let mut hold = TunnelHold::default();
    let stale = block(false, "off");
    hold.click(Some(&stale), t0);

    let shown = hold.shown(Some(&stale), after(11, t0)).unwrap();

    assert!(!view(Some(&shown)).unwrap().checked);
}

#[test]
fn second_click_uses_the_shown_mark() {
    let t0 = Instant::now();
    let mut hold = TunnelHold::default();
    let stale = block(false, "off");
    hold.click(Some(&stale), t0);

    let (cmd, _) = hold.click(Some(&stale), after(1, t0)).unwrap();

    assert_eq!(cmd, NodeCmd::SetTunnel(false));
}
