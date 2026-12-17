use super::*;

const SALT: [u8; SALT_LEN] = [5u8; SALT_LEN];

#[test]
fn salt_replay_refused() {
    let mut cache = SaltCache::new();
    assert!(cache.insert(SALT, 100));
    assert!(!cache.insert(SALT, 130));
}

#[test]
fn salt_accepted_after_60s() {
    let mut cache = SaltCache::new();
    assert!(cache.insert(SALT, 100));
    assert!(!cache.insert(SALT, 159));
    assert!(cache.insert(SALT, 160));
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
