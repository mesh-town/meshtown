use super::*;
use crate::config::config_file::{self, LoadedConfigFile};

#[test]
fn patch_touches_only_its_field() {
    assert_eq!(
        patch(&PAGE, ListenAccess::Localnet),
        json!({"web": {"access": "localnet"}})
    );
    assert_eq!(
        patch(&PROXY, ListenAccess::Localhost),
        json!({"socks": {"access": "localhost"}})
    );
}

fn scratch_file(name: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("mode_tests-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("config.json");
    let secret = config_file::new_secret().unwrap();
    config_file::save_config_file(&path, None, 1, &secret, &Settings::default()).unwrap();
    path
}

fn read(path: &std::path::Path) -> Settings {
    let LoadedConfigFile::Parsed(p) = config_file::load_config_file(path) else {
        panic!("the file did not parse")
    };
    p.settings
}

#[test]
fn offline_page_and_proxy_write_distinct_fields() {
    let path = scratch_file("distinct");
    offline(&path, &PAGE, ListenAccess::Localhost).unwrap();
    let s = read(&path);
    assert_eq!(s.process.web_access, ListenAccess::Localhost);
    assert_eq!(
        s.process.socks_access,
        Settings::default().process.socks_access
    );
    offline(&path, &PROXY, ListenAccess::Localnet).unwrap();
    let s = read(&path);
    assert_eq!(s.process.web_access, ListenAccess::Localhost);
    assert_eq!(s.process.socks_access, ListenAccess::Localnet);
    let _ = std::fs::remove_dir_all(path.parent().unwrap());
}

#[test]
fn same_mode_twice_is_ok() {
    let path = scratch_file("twice");
    offline(&path, &PROXY, ListenAccess::Localnet).unwrap();
    offline(&path, &PROXY, ListenAccess::Localnet).unwrap();
    assert_eq!(read(&path).process.socks_access, ListenAccess::Localnet);
    let _ = std::fs::remove_dir_all(path.parent().unwrap());
}

#[test]
fn proxy_access_says_restarting() {
    let text = proxy_restart_text("localnet");
    assert_eq!(text, "proxy access: localnet (proxy restarting).");
}

fn refused_with(message: &str) -> anyhow::Error {
    let body = json!({"error": "busy", "message": message}).to_string();
    anyhow::Error::new(ApiError::from_reply(409, &body))
}

#[test]
fn proxy_busy_restarting_says_try_again() {
    let e = restart_refused(&refused_with("Mesh Town is starting"));
    let text = e.to_string();
    assert_eq!(
        text,
        "Mesh Town is restarting. Run the command again in a few seconds."
    );
    assert!(!text.contains("Restart Mesh Town"), "{text}");
}

#[test]
fn proxy_other_refusal_still_advises_a_restart() {
    let text = restart_refused(&refused_with("Mesh Town is stopping.")).to_string();
    assert!(
        text.starts_with(
            "Mesh Town saved the setting but could not restart the proxy: Mesh Town is stopping."
        ),
        "{text}"
    );
    assert!(
        text.ends_with("To use the setting, restart Mesh Town."),
        "{text}"
    );
}

#[test]
fn restart_pending_enabled_means_restart() {
    assert!(proxy_restart_needed(
        &json!({"restart_pending": ["socks.enabled"]})
    ));
}

#[test]
fn restart_pending_access_still_means_restart() {
    assert!(proxy_restart_needed(
        &json!({"restart_pending": ["socks.access"]})
    ));
}

#[test]
fn restart_pending_port_only_is_unchanged() {
    assert!(!proxy_restart_needed(
        &json!({"restart_pending": ["socks.port"]})
    ));
}

#[test]
fn empty_pending_is_unchanged() {
    assert!(!proxy_restart_needed(&json!({"restart_pending": []})));
}

#[test]
fn narrowing_takes_effect_now() {
    let status = |l: &str| json!({ "listening": l });
    assert!(takes_effect_now(
        ListenAccess::Localhost,
        &status("localnet")
    ));
    assert!(!takes_effect_now(
        ListenAccess::Localnet,
        &status("localhost")
    ));
    assert!(takes_effect_now(
        ListenAccess::Localnet,
        &status("localnet")
    ));
}

#[test]
fn localnet_warns_and_localhost_does_not() {
    let page = localnet_warning(&PAGE, ListenAccess::Localnet).unwrap();
    assert_eq!(page, "The page does not encrypt the connection. On a network that you do not trust, other people can read your password. To allow only this computer, run: meshtown access page localhost.");
    let proxy = localnet_warning(&PROXY, ListenAccess::Localnet).unwrap();
    assert_eq!(proxy, "The proxy has no password. Any device in the local network can use it. To allow only this computer, run: meshtown access proxy localhost.");
    assert_eq!(localnet_warning(&PAGE, ListenAccess::Localhost), None);
    assert_eq!(localnet_warning(&PROXY, ListenAccess::Localhost), None);
}
