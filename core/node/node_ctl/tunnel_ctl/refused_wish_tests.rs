//! A refusal of the password window writes the wish "off" to the settings file.

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;

use super::fakes::Rig;
use super::links::SavedWish;
use super::notes::OFFLINE_NOTE;
use super::TunnelStatus;
use crate::tunnel::elevate::{ElevateError, FakeElevate};

/// Counts the saves; answers as told.
struct Saves {
    calls: AtomicUsize,
    fails: bool,
}

impl SavedWish for Saves {
    fn save_off(&self) -> Result<(), String> {
        self.calls.fetch_add(1, Ordering::SeqCst);
        match self.fails {
            true => Err("no write".to_string()),
            false => Ok(()),
        }
    }
}

fn saves(fails: bool) -> Arc<Saves> {
    Arc::new(Saves {
        calls: AtomicUsize::new(0),
        fails,
    })
}

fn calls(saves: &Saves) -> usize {
    saves.calls.load(Ordering::SeqCst)
}

fn rig(name: &str, elevate: FakeElevate) -> (Rig, Arc<Saves>) {
    let rig = Rig::new(name, elevate, Ok("en0".into()));
    let saves = saves(false);
    rig.ctl.set_saved_wish(saves.clone());
    rig.ctl.shared().set_desired(true);
    (rig, saves)
}

fn refusal_text(status: TunnelStatus) -> String {
    match status {
        TunnelStatus::Error(why) => why,
        other => panic!("not an error: {other:?}"),
    }
}

#[tokio::test(start_paused = true)]
async fn refusal_saves_the_wish_off() {
    let elevate = FakeElevate::answering(vec![Err(ElevateError::Refused)]);
    let (rig, saves) = rig("wish-refused", elevate);
    rig.ctl.enable().await;
    assert_eq!(calls(&saves), 1);
    assert!(!rig.ctl.shared().desired());
    assert!(
        rig.ctl.shared().wished(),
        "the observer's wish is not touched"
    );
    assert!(refusal_text(rig.ctl.status()).contains("refused"));
}

#[tokio::test(start_paused = true)]
async fn late_refusal_saves_the_wish_off() {
    let elevate = FakeElevate::default().then_refusing_late(ElevateError::Refused);
    let (rig, saves) = rig("wish-late", elevate);
    *rig.link.current.lock().unwrap() = None;
    rig.ctl.enable().await;
    assert_eq!(calls(&saves), 1);
    assert!(!rig.ctl.shared().desired());
    assert!(refusal_text(rig.ctl.status()).contains("refused"));
}

#[tokio::test(start_paused = true)]
async fn other_failure_keeps_the_wish() {
    let elevate = FakeElevate::answering(vec![Err(ElevateError::NotAccepted)]);
    let (rig, saves) = rig("wish-other", elevate);
    rig.ctl.enable().await;
    assert_eq!(calls(&saves), 0);
    assert!(rig.ctl.shared().desired());
    assert!(matches!(rig.ctl.status(), TunnelStatus::Error(_)));
}

#[tokio::test(start_paused = true)]
async fn failed_save_keeps_desired() {
    let elevate = FakeElevate::answering(vec![Err(ElevateError::Refused)]);
    let (rig, _) = rig("wish-failed-save", elevate);
    let failing = saves(true);
    rig.ctl.set_saved_wish(failing.clone());
    rig.ctl.enable().await;
    assert_eq!(calls(&failing), 1);
    assert!(rig.ctl.shared().desired());
    assert!(refusal_text(rig.ctl.status()).contains("refused"));
}

#[tokio::test(start_paused = true)]
async fn new_wish_on_skips_the_save() {
    let elevate = FakeElevate::answering(vec![Err(ElevateError::Refused)]);
    let (rig, saves) = rig("wish-new", elevate);
    // A new wish "on" waits in the queue while the refused start ends.
    rig.ctl.shared().set_wish(true);
    rig.ctl.enable().await;
    assert_eq!(calls(&saves), 0);
    assert!(rig.ctl.shared().desired());
}

#[tokio::test(start_paused = true)]
async fn strict_note_is_still_a_refusal() {
    let elevate = FakeElevate::default().then_refusing_late(ElevateError::Refused);
    let (rig, saves) = rig("wish-strict", elevate);
    rig.ctl.set_hold(true);
    *rig.link.current.lock().unwrap() = None;
    rig.ctl.enable().await;
    let text = refusal_text(rig.ctl.status());
    assert!(text.ends_with(OFFLINE_NOTE), "{text}");
    assert_eq!(calls(&saves), 1);
}
