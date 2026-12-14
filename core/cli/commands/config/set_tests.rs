use serde_json::json;

use super::*;
use crate::config::config_file::{self, LoadedConfigFile, Settings};

fn scratch(name: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("config_set_tests-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn field(path: &str, value: &str) -> FieldSet {
    FieldSet::check(path, value_of(value)).unwrap()
}

fn parsed(path: &std::path::Path) -> config_file::ParsedConfigFile {
    match config_file::load_config_file(path) {
        LoadedConfigFile::Parsed(p) => p,
        _ => panic!("the file did not parse"),
    }
}

#[test]
fn offline_writes_field_and_bumps_rev() {
    let dir = scratch("write");
    let path = dir.join("config.json");
    let secret = config_file::new_secret().unwrap();
    let mut before = Settings::default();
    before.net.node_name = Some("keep".to_string());
    config_file::save_config_file(&path, None, 1, &secret, &before).unwrap();
    save(&path, &field("probe.interval_sec", "20")).unwrap();
    let p = parsed(&path);
    assert_eq!(p.rev, 2);
    assert_eq!(p.settings.net.node_name.as_deref(), Some("keep"));
    let mut expected = before;
    field("probe.interval_sec", "20").apply_to(&mut expected);
    assert_eq!(p.settings, expected);
    let config_file::SecretRead::Valid(kept) = &p.secret else {
        panic!("the key was lost")
    };
    assert_eq!(kept.to_bytes(), secret.to_bytes());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn offline_absent_creates_file() {
    let dir = scratch("absent");
    let path = dir.join("config.json");
    save(&path, &field("probe.interval_sec", "20")).unwrap();
    let p = parsed(&path);
    assert_eq!(p.rev, 1);
    let mut expected = p.settings.clone();
    field("probe.interval_sec", "20").apply_to(&mut expected);
    assert_eq!(p.settings, expected);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn offline_invalid_file_untouched() {
    let dir = scratch("invalid");
    let path = dir.join("config.json");
    std::fs::write(&path, "{ broken").unwrap();
    assert!(save(&path, &field("probe.interval_sec", "20")).is_err());
    assert_eq!(std::fs::read(&path).unwrap(), b"{ broken");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn offline_file_only_allowed() {
    let dir = scratch("file-only");
    let path = dir.join("config.json");
    let set = field("probe.full_cycle", "true");
    assert!(set.is_file_only());
    save(&path, &set).unwrap();
    assert!(parsed(&path).settings.net.probe_full_cycle);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn put_body_is_one_section() {
    assert_eq!(
        patch(&field("probe.interval_sec", "20")),
        json!({"probe": {"interval_sec": 20}})
    );
}

#[test]
fn file_only_refused_on_live_node() {
    let why = live_refusal(
        &field("probe.full_cycle", "true"),
        &json!({"read_only": []}),
    );
    assert!(why
        .unwrap()
        .contains("Stop Mesh Town, then run this command again."));
}

#[test]
fn read_only_from_get_refused() {
    let current = json!({"read_only": ["probe.interval_sec"]});
    let why = live_refusal(&field("probe.interval_sec", "20"), &current);
    assert!(why
        .unwrap()
        .contains("applies to all towns. Run the command without --town."));
    assert!(live_refusal(
        &field("probe.interval_sec", "20"),
        &json!({"read_only": []})
    )
    .is_none());
}

#[test]
fn restart_note_for_pending_field() {
    let reply = json!({"restart_pending": ["web.port"]});
    let notes = restart_notes(&reply, "web.port");
    assert_eq!(
        notes,
        vec![format!("The setting applies after {NET_NAME} restarts.")]
    );
}

#[test]
fn restart_note_for_startup_override() {
    let reply = json!({"cli_overrides": ["web.port"], "restart_pending": ["web.port"]});
    let notes = restart_notes(&reply, "web.port");
    assert_eq!(notes.len(), 2, "{notes:?}");
    assert_eq!(
        notes[1],
        "Mesh Town keeps using the value that you gave when you started it."
    );
}

#[test]
fn restart_note_is_empty_for_other_fields() {
    let reply = json!({"restart_pending": ["web.port"], "cli_overrides": ["web.port"]});
    assert!(restart_notes(&reply, "probe.interval_sec").is_empty());
    assert!(restart_notes(&json!({}), "web.port").is_empty());
}

fn file_with(name: &str, path: &str, value: &str) -> (std::path::PathBuf, std::path::PathBuf) {
    let dir = scratch(name);
    let file = dir.join("config.json");
    save(&file, &field(path, value)).unwrap();
    (dir, file)
}

#[test]
fn config_set_offline_tells_service() {
    let (dir, file) = file_with("hold-tell", "tunnel.apps", r#"["a.exe"]"#);
    let set = field("tunnel.apps_mode", "selected");
    save(&file, &set).unwrap();
    save(&file, &field("socks.strict", "true")).unwrap();
    let mut sent = None;
    let note = hold_note(&set, &file, |apps, hold| {
        sent = Some((apps.to_vec(), hold));
        true
    });
    assert_eq!(note, None);
    assert_eq!(sent, Some((vec!["a.exe".to_string()], true)));
    // a setting the service does not care about is not sent
    let other = field("probe.interval_sec", "20");
    assert_eq!(hold_note(&other, &file, |_, _| panic!("sent")), None);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn config_set_offline_notes_absent_service() {
    let (dir, file) = file_with("hold-absent", "socks.strict", "true");
    let note = hold_note(&field("socks.strict", "true"), &file, |_, _| false);
    assert_eq!(
        note,
        Some("The VPN service did not receive the change. The change applies when Mesh Town starts again.")
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn tunnel_on_checks_session() {
    let refused = gate(&field("tunnel.enabled", "true"), || anyhow::bail!("ssh"));
    assert_eq!(refused.unwrap_err().to_string(), "ssh");
}

#[test]
fn tunnel_off_and_other_paths_skip_check() {
    let skip = || -> anyhow::Result<()> { panic!("checked") };
    assert!(gate(&field("tunnel.enabled", "false"), skip).is_ok());
    assert!(gate(&field("probe.interval_sec", "20"), skip).is_ok());
}

#[test]
fn refused_check_writes_nothing() {
    let dir = scratch("refused-check");
    let file = dir.join("config.json");
    let route = || Ok(Route::File(file.clone()));
    let set = field("tunnel.enabled", "true");
    let refused = write_checked(&set, || anyhow::bail!("ssh"), route, false);
    assert_eq!(refused.unwrap_err().to_string(), "ssh");
    assert!(!file.exists());
    let allowed = write_checked(&set, || Ok(()), route, false);
    assert!(allowed.is_ok());
    assert!(file.exists());
    let _ = std::fs::remove_dir_all(&dir);
}

fn doc(enabled: bool, mode: &str, apps: &[&str]) -> Value {
    json!({"config": {"tunnel": {"enabled": enabled, "apps_mode": mode, "apps": apps}}})
}

#[test]
fn list_edit_that_starts_vpn() {
    let on_empty = doc(true, "selected", &[]);
    let edit = |current: &Value, path: &str, value: &str| starts_vpn(current, &field(path, value));
    assert!(edit(&on_empty, "tunnel.apps", r#"["x"]"#));
    assert!(edit(&on_empty, "tunnel.apps_mode", "all"));
    assert!(!edit(
        &doc(false, "selected", &[]),
        "tunnel.apps",
        r#"["x"]"#
    ));
    assert!(!edit(
        &doc(false, "selected", &[]),
        "tunnel.apps_mode",
        "all"
    ));
    assert!(!edit(
        &doc(true, "selected", &["a"]),
        "tunnel.apps",
        r#"["a","b"]"#
    ));
    assert!(!edit(&doc(true, "all", &[]), "tunnel.apps", r#"["x"]"#));
    assert!(!edit(&on_empty, "tunnel.apps", "[]"));
    assert!(!edit(&on_empty, "probe.interval_sec", "20"));
    assert!(!edit(&on_empty, "tunnel.enabled", "true"));
}

/// The document has the file values only, so a VPN setting given to `run --set` makes every list edit a checked one.
#[test]
fn list_edit_is_checked_when_run_set_gave_a_vpn_setting() {
    let set = field("tunnel.apps", r#"["x"]"#);
    let mut current = doc(false, "all", &[]);
    current["cli_overrides"] = json!(["socks.port"]);
    assert!(!starts_vpn(&current, &set));
    current["cli_overrides"] = json!(["socks.port", "tunnel.enabled"]);
    assert!(starts_vpn(&current, &set));
    assert!(!starts_vpn(&current, &field("probe.interval_sec", "20")));
}

#[test]
fn apps_add_that_starts_vpn_checks_session() {
    let current = doc(true, "selected", &[]);
    let set = field("tunnel.apps", r#"["x"]"#);
    let put = |_: &Value| -> anyhow::Result<Value> { panic!("the write reached the node") };
    let refused = live_put(&set, &current, || anyhow::bail!("ssh"), put);
    assert_eq!(refused.unwrap_err().to_string(), "ssh");
}

#[test]
fn list_edit_that_starts_nothing_skips_the_check() {
    let current = doc(true, "selected", &["a"]);
    let set = field("tunnel.apps", r#"["a","b"]"#);
    let check = || -> anyhow::Result<()> { panic!("checked") };
    let mut sent = None;
    let reply = live_put(&set, &current, check, |patch| {
        sent = Some(patch.clone());
        Ok(json!({"saved": true}))
    });
    assert_eq!(reply.unwrap(), json!({"saved": true}));
    assert_eq!(sent, Some(json!({"tunnel": {"apps": ["a", "b"]}})));
}
