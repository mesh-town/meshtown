use super::*;
use crate::cli::exit::exit_code;
use crate::config::config_file::{new_secret, save_config_file, AppsMode};

fn refused(text: &str) -> String {
    let e = set_fields(&[text.to_string()]).unwrap_err();
    assert_eq!(exit_code(&e), std::process::ExitCode::from(2), "{text}");
    e.to_string()
}

#[test]
fn bad_set_is_usage_error() {
    let text = refused("probe.interval_sec=3");
    assert!(text.starts_with("--set probe.interval_sec=3: "), "{text}");
    assert!(text.contains("5") && text.contains("86400"), "{text}");
    assert!(text.ends_with(" run --help"), "{text}");
}

#[test]
fn unknown_and_missing_equals_are_refused() {
    assert!(refused("probe.interval=3").contains("there is no setting `probe.interval`"));
    assert!(refused("probe.interval_sec").contains("write the setting as PATH=VALUE"));
}

#[test]
fn set_web_port_hints_flag() {
    assert!(refused("web.port=8000").contains("--web-port"));
}

#[test]
fn set_key_hints_join() {
    let text = refused("network.key=x");
    assert!(text.contains("--key") && text.contains("join"), "{text}");
}

#[test]
fn order_is_kept() {
    let got = set_fields(&["socks.port=2000".into(), "checks.enabled=false".into()]).unwrap();
    let paths: Vec<_> = got.iter().map(FieldSet::path).collect();
    assert_eq!(paths, ["socks.port", "checks.enabled"]);
}

fn cli(sets: &[&str]) -> CliOverrides {
    let texts: Vec<String> = sets.iter().map(|s| s.to_string()).collect();
    CliOverrides {
        set_fields: set_fields(&texts).unwrap(),
        ..CliOverrides::default()
    }
}

fn source_of(file: std::path::PathBuf) -> ConfigSource {
    ConfigSource::File {
        path: file,
        may_create: true,
        rule: crate::config::config_file::PathRule::Explicit,
    }
}

fn dir_of(name: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("run_set_tests-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
fn run_set_tunnel_on_checks_session() {
    let dir = dir_of("on");
    let source = source_of(dir.join("config.json"));
    let refused = check_wish(&source, &cli(&["tunnel.enabled=true"]), || {
        anyhow::bail!("ssh")
    });
    assert_eq!(refused.unwrap_err().to_string(), "ssh");
    let selected = ["tunnel.enabled=true", "tunnel.apps_mode=selected"];
    assert!(check_wish(&source, &cli(&selected), || anyhow::bail!("ssh")).is_ok());
    let listed = [
        "tunnel.enabled=true",
        "tunnel.apps_mode=selected",
        "tunnel.apps=[\"x\"]",
    ];
    assert!(check_wish(&source, &cli(&listed), || anyhow::bail!("ssh")).is_err());
    assert!(!dir.join("config.json").exists());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn run_set_other_field_skips_the_check() {
    let dir = dir_of("other");
    let source = source_of(dir.join("config.json"));
    let skip = || -> anyhow::Result<()> { panic!("checked") };
    assert!(check_wish(&source, &cli(&["probe.interval_sec=20"]), skip).is_ok());
    assert!(check_wish(&source, &cli(&["tunnel.enabled=false"]), skip).is_ok());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn run_with_vpn_on_in_the_file_skips_the_check() {
    let dir = dir_of("file-on");
    let file = dir.join("config.json");
    let mut stored = Settings::default();
    stored.process.tunnel_enabled = true;
    save_config_file(&file, None, 1, &new_secret().unwrap(), &stored).unwrap();
    let source = source_of(file);
    let skip = || -> anyhow::Result<()> { panic!("checked") };
    assert!(check_wish(&source, &cli(&["probe.interval_sec=20"]), skip).is_ok());
    assert!(check_wish(&source, &CliOverrides::default(), skip).is_ok());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn run_set_app_list_over_the_file_checks_session() {
    let dir = dir_of("file-empty-list");
    let file = dir.join("config.json");
    let mut stored = Settings::default();
    stored.process.tunnel_enabled = true;
    stored.process.tunnel_apps_mode = AppsMode::Selected;
    save_config_file(&file, None, 1, &new_secret().unwrap(), &stored).unwrap();
    let source = source_of(file);
    for set in [r#"tunnel.apps=["x"]"#, "tunnel.apps_mode=all"] {
        let refused = check_wish(&source, &cli(&[set]), || anyhow::bail!("ssh"));
        assert_eq!(refused.unwrap_err().to_string(), "ssh", "{set}");
    }
    let skip = || -> anyhow::Result<()> { panic!("checked") };
    assert!(check_wish(&source, &cli(&["tunnel.apps=[]"]), skip).is_ok());
    let _ = std::fs::remove_dir_all(&dir);
}
