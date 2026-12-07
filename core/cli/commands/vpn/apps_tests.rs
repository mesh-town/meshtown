use super::*;
use crate::config::config_file::{self, LoadedConfigFile};

#[test]
fn apps_add_writes_file_when_no_node() {
    let dir = std::env::temp_dir().join(format!("vpn_apps_tests-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("config.json");
    let apps = vec!["firefox.exe".to_string()];
    change(
        Route::File(path.clone()),
        &[],
        Action::Add(&apps),
        &Globals::default(),
    )
    .unwrap();
    let LoadedConfigFile::Parsed(p) = config_file::load_config_file(&path) else {
        panic!("the file did not parse")
    };
    assert_eq!(p.settings.process.tunnel_apps, apps);
    let _ = std::fs::remove_dir_all(&dir);
}
