use std::sync::Mutex;

use super::*;

/// The calls that the fake portal records: the autostart flag and the command line.
type Calls = Mutex<Vec<(bool, Vec<String>)>>;

/// Answers with a fixed code and records the calls.
struct Fake {
    code: u32,
    calls: &'static Calls,
}

impl Portal for Fake {
    fn request_background(&self, autostart: bool, commandline: &[&str]) -> Result<u32, String> {
        let words = commandline.iter().map(|s| s.to_string()).collect();
        self.calls.lock().unwrap().push((autostart, words));
        Ok(self.code)
    }
}

fn entry(name: &str, code: u32) -> (PortalEntry, &'static Calls) {
    let dir = std::env::temp_dir().join(format!("meshtown-portal-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let calls: &'static Calls = Box::leak(Box::default());
    let portal = Box::new(Fake { code, calls });
    (PortalEntry::new(dir.join("meshtown/mark"), portal), calls)
}

#[test]
fn enable_ok_sets_mark() {
    let (entry, calls) = entry("enable", 0);

    entry.enable().unwrap();

    assert!(entry.mark.is_file());
    assert_eq!(entry.state(), Ok(EntryState::Current));
    let expected = (true, vec!["meshtown".to_string(), "tray".to_string()]);
    assert_eq!(calls.lock().unwrap().as_slice(), [expected]);
}

#[test]
fn disable_ok_clears_mark() {
    let (entry, calls) = entry("disable", 0);
    entry.enable().unwrap();

    entry.disable().unwrap();

    assert!(!entry.mark.exists());
    assert_eq!(entry.state(), Ok(EntryState::Absent));
    assert!(!calls.lock().unwrap()[1].0, "autostart is false");
}

#[test]
fn refused_keeps_state() {
    let (entry, _) = entry("refused", 1);

    assert!(entry.enable().is_err());
    assert_eq!(entry.state(), Ok(EntryState::Absent));
    std::fs::create_dir_all(entry.mark.parent().unwrap()).unwrap();
    std::fs::write(&entry.mark, "on\n").unwrap();
    assert!(entry.disable().is_err());
    assert_eq!(entry.state(), Ok(EntryState::Current));
}

#[test]
fn request_path_follows_the_portal_rule() {
    let path = request_path(Some(":1.42"), "tok").unwrap();

    assert_eq!(path, "/org/freedesktop/portal/desktop/request/1_42/tok");
}
