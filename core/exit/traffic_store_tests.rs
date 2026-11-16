//! Tests of the exit traffic file: round trip, window, bad files.

use super::*;
use crate::transport::net::facade::test_support::pid;

fn dir(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("exit-traffic-{name}-{}", std::process::id()));
    std::fs::create_dir_all(&d).unwrap();
    d
}

fn sample(day: u64) -> Days {
    let mut days = Days::new();
    let bucket = days.entry(day).or_default();
    bucket.insert((pid(2), Direction::ThroughPeer), 100);
    bucket.insert((pid(2), Direction::ThroughUs), 7);
    bucket.insert((pid(3), Direction::ThroughUs), 5);
    days
}

#[test]
fn save_then_load_round_trips() {
    let d = dir("round");
    let path = d.join(TRAFFIC_FILE_NAME);
    let days = sample(20_000);

    save(&path, &days).unwrap();

    assert_eq!(load(&path, 20_000), days);
    std::fs::remove_dir_all(&d).ok();
}

#[test]
fn load_drops_days_outside_the_window() {
    let d = dir("window");
    let path = d.join(TRAFFIC_FILE_NAME);
    let mut days = sample(20_000);
    days.extend(sample(20_006 - 7));

    save(&path, &days).unwrap();
    let loaded = load(&path, 20_006);

    assert!(loaded.contains_key(&20_000));
    assert!(!loaded.contains_key(&(20_006 - 7)));
    std::fs::remove_dir_all(&d).ok();
}

#[test]
fn bad_file_gives_empty() {
    let d = dir("bad");
    let path = d.join(TRAFFIC_FILE_NAME);
    for text in ["not json", r#"{"version":9,"days":[]}"#, ""] {
        std::fs::write(&path, text).unwrap();
        assert!(load(&path, 20_000).is_empty(), "{text}");
    }
    assert!(load(&d.join("missing.json"), 20_000).is_empty());
    std::fs::remove_dir_all(&d).ok();
}
