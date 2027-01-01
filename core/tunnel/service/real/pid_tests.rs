use super::{same_start, Process};
use crate::tunnel::proc_start::start_mark;
use crate::tunnel::service::session::Owner;

#[test]
fn owner_with_another_start_time_is_dead() {
    let pid = std::process::id();
    let mark = start_mark(pid).expect("the start of this process is readable");
    let owner = Process {
        pid,
        began: Some(mark + 1),
    };
    assert!(!owner.alive());
}

#[test]
fn an_unread_start_does_not_end_the_owner() {
    assert!(same_start(None, Some(1)));
    assert!(same_start(Some(1), None));
    assert!(same_start(None, None));
    assert!(same_start(Some(1), Some(1)));
    assert!(!same_start(Some(1), Some(2)));
}

#[test]
fn a_live_owner_stays_alive() {
    let owner = Process::open(std::process::id()).expect("this process runs");
    assert!(owner.alive());
    assert!(owner.alive());
}

#[test]
fn open_keeps_the_start_of_the_owner() {
    let pid = std::process::id();
    let owner = Process::open(pid).expect("this process runs");
    assert!(owner.began.is_some());
    assert_eq!(owner.began, start_mark(pid));
}

#[test]
fn an_ended_owner_is_dead() {
    let mut child = std::process::Command::new("/bin/sleep")
        .arg("30")
        .spawn()
        .expect("spawn sleep");
    let owner = Process::open(child.id()).expect("the child runs");
    let before = owner.alive();
    child.kill().expect("kill the child");
    child.wait().expect("collect the child");
    assert!(before);
    assert!(!owner.alive());
}
