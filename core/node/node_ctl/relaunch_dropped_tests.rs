//! `Relaunch::reload` and a damaged field of the settings file: the field takes its default, and the journal
//! says so, as it does when the process starts.

use super::*;
use crate::config::config_file::{MainFile, NetFile};
use crate::node::output::{log_page, log_summary};

/// A file whose list of used names is not a list.
const DAMAGED: &str = r#"{"config": {"version": 1, "ports": {"used_sites": "stand"}}}"#;

fn relaunch_over(file: Arc<dyn crate::config::config_file::SettingsFile>) -> Relaunch {
    Relaunch {
        file: Some(file),
        cli: CliOverrides::default(),
        secret: NodeSecret::from_bytes(&[5u8; 32]),
        initial_domains: Vec::new(),
        blocked_domains: Vec::new(),
        test_net: None,
    }
}

/// Writes `DAMAGED` to a new file and reloads it; returns the lines of category `config` that the reload said.
fn config_lines_of_reload(tag: &str, file_of: fn(std::path::PathBuf) -> Relaunch) -> Vec<String> {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_nanos());
    let dir = std::env::temp_dir().join(format!("reload-{tag}-{}-{nanos}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("a scratch folder");
    let path = dir.join("config.json");
    std::fs::write(&path, DAMAGED).expect("the file is written");
    let seq_before = log_summary(0).last_seq;
    let key = crate::node::host::test_keys::managed_text(1);
    let (s, _) = file_of(path)
        .reload(&key, &Settings::default())
        .expect("the file reads, with a field dropped");
    assert!(s.net.ports_used_sites.is_empty());
    std::fs::remove_dir_all(&dir).ok();
    log_page(seq_before, 4000)
        .lines
        .into_iter()
        .filter(|l| l.tag == "config")
        .map(|l| l.text)
        .collect()
}

#[test]
fn reload_reports_a_dropped_list() {
    // given: the main settings file holds a damaged list of used names
    let main = |path| relaunch_over(Arc::new(MainFile(path)));
    // when: the node restarts and reads the file again
    let lines = config_lines_of_reload("main", main);
    // then: the journal names the field, as the start of the process does
    let said = lines
        .iter()
        .any(|l| l.starts_with("field ports.used_sites: "));
    assert!(said, "{lines:?}");
}

#[test]
fn reload_of_a_slot_file_reports_a_dropped_list() {
    // given: the file of an added network holds the same damage
    let slot = |path| {
        let file = NetFile {
            path,
            created_unix: 5,
        };
        relaunch_over(Arc::new(file))
    };
    // when: the node restarts and reads the file again
    let lines = config_lines_of_reload("slot", slot);
    // then: the journal names the field and the file
    let said = lines
        .iter()
        .any(|l| l.contains("config.json: field ports.used_sites: "));
    assert!(said, "{lines:?}");
}
