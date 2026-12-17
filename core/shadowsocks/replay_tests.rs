use super::*;

const SALT: [u8; SALT_LEN] = [5u8; SALT_LEN];

#[test]
fn salt_replay_refused() {
    let mut cache = SaltCache::new();
    assert!(cache.insert(SALT, 100));
    assert!(!cache.insert(SALT, 130));
}

#[test]
fn salt_kept_for_whole_time_window() {
    let mut cache = SaltCache::new();
    assert!(cache.insert(SALT, 100));
    assert!(!cache.insert(SALT, 160));
    assert!(cache.insert(SALT, 161));
}

#[test]
fn replay_at_time_window_edge_refused() {
    let mut cache = SaltCache::new();
    assert!(time_ok(130, 100));
    assert!(cache.insert(SALT, 100));
    assert!(time_ok(130, 160));
    assert!(!cache.insert(SALT, 160));
}

#[test]
fn time_31s_off_refused() {
    assert!(!time_ok(100, 131));
    assert!(!time_ok(131, 100));
}

#[test]
fn time_29s_off_accepted() {
    assert!(time_ok(100, 129));
    assert!(time_ok(129, 100));
    assert!(time_ok(100, 130));
}
