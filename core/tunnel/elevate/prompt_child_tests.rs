use std::process::Command;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use super::prompt_child::{kill_child, wait_child, PromptSlot};

fn sleeper() -> Arc<Mutex<std::process::Child>> {
    let child = Command::new("sleep").arg("30").spawn().unwrap();
    Arc::new(Mutex::new(child))
}

#[test]
fn cancel_kills_a_waiting_child() {
    let child = sleeper();
    let watched = child.clone();
    let waiter = std::thread::spawn(move || wait_child(&watched));
    std::thread::sleep(Duration::from_millis(200));
    kill_child(&child).unwrap();
    let code = waiter.join().unwrap().unwrap();
    assert_eq!(code, None, "ended by a signal");
}

#[test]
fn slot_cancel_without_child_is_false() {
    assert!(!PromptSlot::new().cancel());
}

#[test]
fn slot_clear_leaves_a_newer_child() {
    let slot = PromptSlot::new();
    let old = sleeper();
    let newer = sleeper();
    slot.set(&old);
    slot.set(&newer);
    slot.clear(&old);
    assert!(slot.cancel(), "the newer child stays in the slot");
    slot.clear(&newer);
    assert!(!slot.cancel(), "cleared with its own handle");
    let _ = kill_child(&old);
    let _ = wait_child(&old);
    let _ = wait_child(&newer);
}
