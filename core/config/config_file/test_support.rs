//! Shared helpers for the `config_file/*` tests: a temporary directory, sample settings and secret,
//! reading the resulting file. Visibility `pub(super)`: the helpers are visible
//! within `config_file/`, no wider.

use crate::transport::net::{NodeSecret, PeerId};
use std::path::{Path, PathBuf};

use super::settings::Settings;
use super::AppsMode;
use super::{LoadedConfigFile, ParsedConfigFile, SecretRead};
use super::{NetSettings, ProcessSettings};
use crate::ports_sharing::types::Proto;

/// A temporary test directory; removed with `remove_dir_all` at the end of the test.
pub(super) fn scratch(name: &str) -> PathBuf {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    static NEXT: portable_atomic::AtomicU64 = portable_atomic::AtomicU64::new(0);
    let seq = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!(
        "mesh-cfg-{name}-{}-{nanos}-{seq}",
        std::process::id()
    ));
    std::fs::create_dir_all(&dir).expect("couldn't create the test's temporary directory");
    dir
}

pub(super) fn zero_secret_b64() -> String {
    data_encoding::BASE64.encode(&[0u8; 32])
}

pub(crate) fn test_secret() -> NodeSecret {
    NodeSecret::from_bytes(&[7u8; 32])
}

/// Returns settings where no field has its default value.
pub(super) fn sample_settings() -> Settings {
    Settings {
        process: ProcessSettings {
            node_memory_warn_mib: 300,
            node_memory_exit_mib: 700,
            exit_max_streams: 40,
            exit_stream_window_kib: 256,
            node_recv_window_fixed_kib: 1024,
            node_recv_budget_mib: 32,
            socks_enabled: false,
            socks_port: 1090,
            socks_access: super::ListenAccess::Localnet,
            socks_ifaces: super::IfaceFilter::Only(vec!["br-lan".to_string()]),
            socks_strict: true,
            proxy_net: super::NetSlotId::parse("ab2c3d").expect("valid id"),
            web_ifaces: super::IfaceFilter::Any,
            web_enabled: false,
            web_port: 8080,
            web_access: super::ListenAccess::Localnet,
            log_ring_lines: 500,
            autostart_enabled: false,
            tunnel_enabled: false,
            tunnel_apps: vec![],
            tunnel_apps_mode: AppsMode::All,
            ..ProcessSettings::default()
        },
        net: NetSettings {
            node_name: Some("ginger-pool".to_string()),
            network_key: Some("鍵🔑--test-key-not-real".to_string()),
            exit_enabled: false,
            exit_interface: None,
            exit_internal_net: vec![],
            checks_enabled: false,
            check_interval_sec: 900,
            doh_server: "9.9.9.9:443".parse().expect("address"),
            provider_dns: Some("8.8.8.8:53".parse().expect("address")),
            geo_markers: vec![],
            probe_interval_sec: 120,
            probe_full_cycle: false,
            route_exits: vec![NodeSecret::from_bytes(&[9u8; 32]).peer_id()],
            ports_published: vec![crate::ports_sharing::types::Published {
                proto: Proto::Tcp,
                port: 8080,
                name: "網".to_string(),
                audience: crate::ports_sharing::types::Audience::All,
            }],
            net_choice: crate::transport::net::NetChoice::default(),
            relay: super::RelayMode::Network,
            // The lists of devices, sites and opened ports keep their empty default.
            ..NetSettings::default()
        },
    }
}

fn peer_of(b: u8) -> PeerId {
    NodeSecret::from_bytes(&[b; 32]).peer_id()
}

fn changed_devices() -> Vec<crate::ports_sharing::types::SharedDevice> {
    vec![crate::ports_sharing::types::SharedDevice {
        proto: Proto::Udp,
        port: 5353,
        name: "camera".to_string(),
        audience: crate::ports_sharing::types::Audience::All,
        address: "192.168.1.50:80".parse().expect("address"),
    }]
}

fn changed_sites() -> Vec<crate::ports_sharing::sites::Site> {
    vec![crate::ports_sharing::sites::Site {
        name: "stand.corp.example".to_string(),
        ports: vec![443, 8443],
        audience: crate::ports_sharing::types::Audience::All,
    }]
}

fn changed_used_sites() -> Vec<crate::ports_sharing::sites::UsedSite> {
    vec![crate::ports_sharing::sites::UsedSite {
        name: "wiki.corp.example".to_string(),
        node: peer_of(13),
    }]
}

fn changed_choice() -> crate::transport::net::NetChoice {
    crate::transport::net::NetChoice {
        transports: vec!["hyper".to_string()],
        discovery: vec!["cache".to_string(), "invite".to_string()],
        sync: "mesh".to_string(),
    }
}

fn changed_published() -> Vec<crate::ports_sharing::types::Published> {
    let peer = peer_of;
    vec![
        crate::ports_sharing::types::Published {
            proto: Proto::Tcp,
            port: 8080,
            name: "網".to_string(),
            audience: crate::ports_sharing::types::Audience::All,
        },
        crate::ports_sharing::types::Published {
            proto: Proto::Tcp,
            port: 9090,
            name: "二番".to_string(),
            audience: crate::ports_sharing::types::Audience::Nodes(vec![peer(11)]),
        },
    ]
}

fn changed_opened() -> Vec<crate::ports_sharing::types::Opened> {
    let (proto, node, port, local) = (Proto::Tcp, peer_of(12), 80, 8081);
    vec![crate::ports_sharing::types::Opened {
        proto,
        node,
        port,
        local,
    }]
}

/// Returns settings where EVERY field differs from `Settings::default()`, except `net.transports`
/// (only `hyper` is built, and it is also the default). The literal is complete, without `..`:
/// a new field in the `Settings` struct breaks compilation until it is added here.
pub(crate) fn all_changed() -> Settings {
    Settings {
        process: ProcessSettings {
            node_memory_warn_mib: 500,
            node_memory_exit_mib: 800,
            exit_max_streams: 40,
            exit_stream_window_kib: 256,
            node_recv_window_fixed_kib: 1024,
            node_recv_budget_mib: 32,
            shadowsocks_enabled: true,
            shadowsocks_port: 9443,
            shadowsocks_endpoint: "ss.example.net:9443".to_string(),
            socks_enabled: false,
            socks_port: 1090,
            socks_access: super::ListenAccess::Localnet,
            socks_ifaces: super::IfaceFilter::Only(vec!["br-lan".to_string()]),
            socks_strict: true,
            proxy_net: super::NetSlotId::parse("ab2c3d").expect("valid id"),
            web_ifaces: super::IfaceFilter::Any,
            web_enabled: false,
            web_port: 8080,
            web_access: super::ListenAccess::Localhost,
            log_ring_lines: 500,
            autostart_enabled: true,
            tunnel_enabled: true,
            tunnel_apps: vec!["chrome.exe".to_string()],
            tunnel_apps_mode: AppsMode::Selected,
        },
        net: changed_net(),
    }
}

fn changed_net() -> NetSettings {
    NetSettings {
        node_name: Some("台所 \"1\"".to_string()),
        network_key: Some("鍵🔑--test-key-not-real".to_string()),
        exit_enabled: false,
        exit_interface: Some("wg0".into()),
        exit_internal_net: vec!["*.corp.example".into(), "10.20.0.0/16".into()],
        checks_enabled: false,
        check_interval_sec: 600,
        doh_server: "9.9.9.9:443".parse().expect("address"),
        provider_dns: Some("[::1]:53".parse().expect("address")),
        geo_markers: vec!["ünavailable hère".to_string()],
        probe_interval_sec: 120,
        probe_full_cycle: true,
        route_exits: vec![peer_of(9), peer_of(10)],
        route_country: crate::site_checks::geoip::Country::parse("RU"),
        ports_published: changed_published(),
        ports_devices: changed_devices(),
        ports_sites: changed_sites(),
        ports_used_sites: changed_used_sites(),
        ports_opened: changed_opened(),
        log_readers: Some(crate::ports_sharing::types::Audience::All),
        net_choice: changed_choice(),
        relay: super::RelayMode::Off,
    }
}

pub(super) fn parsed(path: &Path) -> ParsedConfigFile {
    match super::load_config_file(path) {
        LoadedConfigFile::Parsed(p) => p,
        other => panic!("expected Parsed, got {other:?}"),
    }
}

pub(super) fn secret_of(p: &ParsedConfigFile) -> [u8; 32] {
    match &p.secret {
        SecretRead::Valid(k) => k.to_bytes(),
        other => panic!("expected Valid, got {other:?}"),
    }
}

pub(super) fn names_in(dir: &Path) -> Vec<String> {
    let mut v: Vec<String> = std::fs::read_dir(dir)
        .map(|rd| {
            rd.filter_map(|e| e.ok())
                .map(|e| e.file_name().to_string_lossy().into_owned())
                .filter(|n| n != "config.json.lock")
                .collect()
        })
        .unwrap_or_default();
    v.sort();
    v
}

/// Clears the "read-only" bit set by a test so that `remove_dir_all` at the end
/// of the test does not trip over it. A test throwaway, so widening permissions is not a problem.
#[allow(clippy::permissions_set_readonly_false)]
pub(super) fn clear_readonly(file: &Path) {
    if let Ok(md) = std::fs::metadata(file) {
        let mut perms = md.permissions();
        perms.set_readonly(false);
        let _ = std::fs::set_permissions(file, perms);
    }
}
