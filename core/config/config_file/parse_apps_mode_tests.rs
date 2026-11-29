//! `tunnel.apps_mode` in the file: the rule for a file without the key, a wrong value, the round trip.

use super::*;
use crate::config::config_file::render::render_config_file;
use crate::config::config_file::test_support::test_secret;
use crate::config::config_file::AppsMode;

fn file(tunnel: &str) -> String {
    format!(r#"{{"config": {{"version":1, "tunnel": {tunnel}}}}}"#)
}

#[test]
fn apps_mode_missing_with_list_reads_selected() {
    let p = parse_text(&file(r#"{"apps": ["chrome.exe"]}"#)).expect("parse");
    assert!(p.field_errors.is_empty(), "{:?}", p.field_errors);
    assert_eq!(p.settings.process.tunnel_apps_mode, AppsMode::Selected);
}

#[test]
fn apps_mode_missing_empty_list_reads_all() {
    for text in [file(r#"{"apps": []}"#), file("{}")] {
        let p = parse_text(&text).expect("parse");
        assert_eq!(p.settings.process.tunnel_apps_mode, AppsMode::All);
    }
}

#[test]
fn apps_mode_selected_with_empty_list_is_accepted() {
    let p = parse_text(&file(r#"{"apps": [], "apps_mode": "selected"}"#)).expect("parse");
    assert!(p.field_errors.is_empty(), "{:?}", p.field_errors);
    assert_eq!(p.settings.process.tunnel_apps_mode, AppsMode::Selected);
    assert!(p.settings.process.tunnel_apps.is_empty());
}

#[test]
fn apps_mode_all_keeps_the_stored_list() {
    let p = parse_text(&file(r#"{"apps": ["chrome.exe"], "apps_mode": "all"}"#)).expect("parse");
    assert!(p.field_errors.is_empty(), "{:?}", p.field_errors);
    assert_eq!(p.settings.process.tunnel_apps_mode, AppsMode::All);
    assert_eq!(p.settings.process.tunnel_apps, vec!["chrome.exe"]);
}

#[test]
fn apps_mode_invalid_uses_default_and_reports() {
    let p = parse_text(&file(r#"{"apps": ["chrome.exe"], "apps_mode": "some"}"#)).expect("parse");
    assert_eq!(p.settings.process.tunnel_apps_mode, AppsMode::All);
    let e = p
        .field_errors
        .iter()
        .find(|e| e.field_path == "tunnel.apps_mode");
    let message = &e.expect("an error for the field").message;
    assert!(
        message.contains("expected all or selected; using default all"),
        "{message}"
    );
}

#[test]
fn apps_mode_round_trip() {
    for mode in ["all", "selected"] {
        let text = file(&format!(
            r#"{{"apps": ["chrome.exe"], "apps_mode": "{mode}"}}"#
        ));
        let p = parse_text(&text).expect("parse");
        let rendered = render_config_file(1, 1_800_000_000, &test_secret(), &p.settings);
        assert!(
            rendered.contains(&format!(r#""apps_mode": "{mode}""#)),
            "{rendered}"
        );
        let again = parse_text(&rendered).expect("parse the rendered file");
        assert_eq!(
            again.settings.process.tunnel_apps_mode,
            p.settings.process.tunnel_apps_mode
        );
        assert_eq!(again.settings.process.tunnel_apps, vec!["chrome.exe"]);
    }
}
