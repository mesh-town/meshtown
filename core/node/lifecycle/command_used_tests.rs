//! The used site names at a switch of the key and at leaving the network: another network keeps none of them.

use std::sync::Arc;

use super::*;
use crate::config::config_file::{
    LoadedSettings, MainFile, NetFile, NetSlotId, ProcessSettings, SaveError, SettingsFile,
};
use crate::members::network_key::NetworkKey;
use crate::ports_sharing::sites::UsedSite;
use crate::proxy::socks5::Target;
use crate::proxy::{ProxyFront, ProxySeat};
use crate::web_gui::NodeControl;

const NAME: &str = "wiki.corp.example";

fn relaunch() -> Relaunch {
    Relaunch {
        file: None,
        cli: crate::config::config_file::CliOverrides::default(),
        secret: NodeSecret::from_bytes(&[11u8; 32]),
        initial_domains: Vec::new(),
        blocked_domains: Vec::new(),
        test_net: None,
    }
}

/// Settings of the network with key number 1 that use one name.
fn settings_using_a_name() -> Settings {
    let mut settings = Settings::default();
    settings.net.network_key = Some(crate::node::host::test_keys::managed_text(1));
    settings.net.ports_used_sites = vec![UsedSite {
        name: NAME.into(),
        node: NodeSecret::from_bytes(&[7u8; 32]).peer_id(),
    }];
    settings
}

/// Switches the key of a node without a settings file to the key number `seed`.
fn switch_to(seed: u8) -> (Settings, Arc<NodeCtl>) {
    let mut settings = settings_using_a_name();
    let ctl = NodeCtl::new(&settings);
    ctl.detach(crate::web_gui::NodeStatus::Starting);
    let mut cfg = NodeConfig::for_loopback_test(NetworkKey::from_bytes([1; 32]));
    let key = crate::node::host::test_keys::managed_text(seed);
    let cmd = Cmd::Switch {
        key,
        peers: Vec::new(),
        secret: None,
    };
    let flow = after_command(cmd, &mut cfg, &mut settings, &ctl, &mut relaunch());
    assert!(flow.is_continue());
    (settings, ctl)
}

#[tokio::test]
async fn key_change_without_a_file_clears_used_sites() {
    // when: a node without a settings file takes the key of another network
    let (settings, ctl) = switch_to(2);
    // then: the settings and the controller keep no names
    assert!(settings.net.ports_used_sites.is_empty());
    assert!(ctl.effective_settings().net.ports_used_sites.is_empty());
}

#[tokio::test]
async fn same_key_switch_keeps_used_sites() {
    // when: a node without a settings file takes the key it already has
    let (settings, ctl) = switch_to(1);
    // then: the names stay
    assert_eq!(settings.net.ports_used_sites.len(), 1);
    assert_eq!(ctl.effective_settings().net.ports_used_sites.len(), 1);
}

#[tokio::test]
async fn leaving_network_frees_the_name() {
    // given: a main network that uses a name; the process proxy knows it
    let mut settings = settings_using_a_name();
    let front = ProxyFront::bind(&ProcessSettings {
        socks_port: 0,
        ..ProcessSettings::default()
    })
    .await
    .expect("a free loopback port");
    let seat = Arc::new(ProxySeat::new(Some(front.clone()), NetSlotId::main()));
    let ctl = NodeCtl::new(&settings);
    ctl.set_proxy_seat(NetSlotId::main(), seat);
    let target = Target::Domain(NAME.into());
    assert!(front.nets().used_site(&target).is_some());
    // when: the node leaves its network
    let secret = NodeSecret::from_bytes(&[12u8; 32]);
    forget_network(&mut settings, &ctl, &relaunch(), secret);
    // then: the settings and the proxy keep no name
    assert!(settings.net.ports_used_sites.is_empty());
    assert!(front.nets().used_site(&target).is_none());
    front.close().await;
}

/// A folder for a settings file; the process id and the clock keep the tests apart.
fn scratch(tag: &str) -> std::path::PathBuf {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_nanos());
    let dir = std::env::temp_dir().join(format!("used-sites-{tag}-{}-{nanos}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("a scratch folder");
    dir
}

/// A settings file that cannot be read: it holds a lone `{`.
fn unreadable_file(tag: &str) -> std::path::PathBuf {
    let path = scratch(tag).join("config.json");
    std::fs::write(&path, "{").expect("the file is written");
    path
}

/// A node of the key number 1 that started without a name; the name is enabled after the start, as the page does.
/// The copy of the settings in the cycle loop is the one from the start and never holds the name.
struct Running {
    settings: Settings,
    ctl: Arc<NodeCtl>,
    front: ProxyFront,
}

async fn started_without_names() -> Running {
    let mut settings = settings_using_a_name();
    settings.net.ports_used_sites.clear();
    let process = ProcessSettings {
        socks_port: 0,
        ..ProcessSettings::default()
    };
    let front = ProxyFront::bind(&process)
        .await
        .expect("a free loopback port");
    let seat = Arc::new(ProxySeat::new(Some(front.clone()), NetSlotId::main()));
    let ctl = NodeCtl::new(&settings);
    ctl.set_proxy_seat(NetSlotId::main(), seat);
    ctl.detach(crate::web_gui::NodeStatus::Starting);
    ctl.apply_config(&settings_using_a_name(), &["ports.used_sites"]);
    Running {
        settings,
        ctl,
        front,
    }
}

impl Running {
    /// The restart command with the key number `seed` over `file`.
    fn restart(&mut self, seed: u8, file: Arc<dyn SettingsFile>) {
        let mut relaunch = Relaunch {
            file: Some(file),
            ..relaunch()
        };
        let mut cfg = NodeConfig::for_loopback_test(NetworkKey::from_bytes([1; 32]));
        let key = crate::node::host::test_keys::managed_text(seed);
        let cmd = Cmd::Switch {
            key,
            peers: Vec::new(),
            secret: None,
        };
        let flow = after_command(cmd, &mut cfg, &mut self.settings, &self.ctl, &mut relaunch);
        assert!(flow.is_continue());
    }

    /// Where the name is held: the directory of the proxy, the controller, the copy of the cycle loop.
    fn holders(&self) -> (bool, usize, usize) {
        let target = Target::Domain(NAME.into());
        (
            self.front.nets().used_site(&target).is_some(),
            self.ctl.effective_settings().net.ports_used_sites.len(),
            self.settings.net.ports_used_sites.len(),
        )
    }
}

#[tokio::test]
async fn restart_with_an_unreadable_file_keeps_the_names_used_since_the_start() {
    // given: the name was enabled after the start; the settings file cannot be read
    let mut run = started_without_names().await;
    // when: the node restarts with the same key
    run.restart(1, Arc::new(MainFile(unreadable_file("main"))));
    // then: the name stays in the directory, the controller and the loop copy
    assert_eq!(run.holders(), (true, 1, 1));
    run.front.close().await;
}

#[tokio::test]
async fn restart_with_no_file_keeps_the_names_used_since_the_start() {
    // given: the name was enabled after the start; the settings file is gone
    let mut run = started_without_names().await;
    let gone = scratch("gone").join("config.json");
    // when: the node restarts with the same key
    run.restart(1, Arc::new(MainFile(gone)));
    // then: the name stays
    assert_eq!(run.holders(), (true, 1, 1));
    run.front.close().await;
}

#[tokio::test]
async fn restart_of_an_added_network_with_an_unreadable_file_keeps_the_names_used_since_the_start()
{
    // given: the same, in a network that has a file of its own
    let mut run = started_without_names().await;
    let file = NetFile {
        path: unreadable_file("added"),
        created_unix: 5,
    };
    // when: the node restarts with the same key
    run.restart(1, Arc::new(file));
    // then: the name stays
    assert_eq!(run.holders(), (true, 1, 1));
    run.front.close().await;
}

#[tokio::test]
async fn key_change_with_an_unreadable_file_drops_the_names_used_since_the_start() {
    // given: the name was enabled after the start; the settings file cannot be read
    let mut run = started_without_names().await;
    // when: the node takes the key of another network
    run.restart(2, Arc::new(MainFile(unreadable_file("other"))));
    // then: no name is left anywhere
    assert_eq!(run.holders(), (false, 0, 0));
    run.front.close().await;
}

/// A settings file in memory. Right after its first read, and before the caller gets the text, the page saves
/// the used name: the file changes and the controller applies it.
struct SavedDuringTheRead {
    ctl: Arc<NodeCtl>,
    disk: std::sync::Mutex<Settings>,
    reads: std::sync::atomic::AtomicUsize,
}

impl SettingsFile for SavedDuringTheRead {
    fn path(&self) -> &std::path::Path {
        std::path::Path::new("config.json")
    }

    fn reload(&self, _prev: &Settings) -> Result<Settings, String> {
        let read = self.disk.lock().unwrap().clone();
        if self.reads.fetch_add(1, std::sync::atomic::Ordering::SeqCst) == 0 {
            let saved = settings_using_a_name();
            *self.disk.lock().unwrap() = saved.clone();
            self.ctl.apply_config(&saved, &["ports.used_sites"]);
        }
        Ok(read)
    }

    fn load(&self, _base: &Settings) -> LoadedSettings {
        unreachable!("a restart only reads the file again")
    }

    fn save(
        &self,
        _expected_rev: Option<u64>,
        _now_unix: u64,
        _secret: &NodeSecret,
        _s: &Settings,
    ) -> Result<u64, SaveError> {
        unreachable!("a restart does not write the file")
    }

    fn save_with_floor(
        &self,
        _expected_rev: Option<u64>,
        _rev_floor: u64,
        _now_unix: u64,
        _secret: &NodeSecret,
        _s: &Settings,
    ) -> Result<u64, SaveError> {
        unreachable!("a restart does not write the file")
    }
}

#[tokio::test]
async fn name_saved_while_a_restart_reads_the_file_stays() {
    // given: no name is used; the page enables one in the middle of the restart
    let mut run = started_without_names().await;
    let mut none = settings_using_a_name();
    none.net.ports_used_sites.clear();
    run.ctl.apply_config(&none, &["ports.used_sites"]);
    assert_eq!(run.holders(), (false, 0, 0));
    let file = Arc::new(SavedDuringTheRead {
        ctl: run.ctl.clone(),
        disk: std::sync::Mutex::new(none),
        reads: Default::default(),
    });
    // when: the node restarts with the same key
    run.restart(1, file.clone());
    // then: the old text does not replace the saved name; the file was read once more
    assert_eq!(run.holders(), (true, 1, 1));
    assert_eq!(file.reads.load(std::sync::atomic::Ordering::SeqCst), 2);
    run.front.close().await;
}

#[tokio::test]
async fn leaving_network_forgets_the_exit_country() {
    let mut settings = settings_using_a_name();
    settings.net.route_country = crate::site_checks::geoip::Country::parse("RU");
    let ctl = NodeCtl::new(&settings);
    let secret = NodeSecret::from_bytes(&[9u8; 32]);

    forget_network(&mut settings, &ctl, &relaunch(), secret);

    assert_eq!(settings.net.route_country, None);
}
