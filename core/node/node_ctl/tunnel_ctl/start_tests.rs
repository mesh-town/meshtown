//! The start of the control: the plan read from the settings, and the actor started with a wish.

use std::sync::Arc;
use std::time::Duration;

use super::super::actor::actor;
use super::super::fakes::{temp_dir, Rig};
use super::super::links::{Restart, Restarter, SavedWish};
use super::super::TunnelStatus;
use super::{controller, start_plan, start_wish, Plan};
use crate::config::config_file::{self, AppsMode, CliOverrides, ConfigSource, RunConfig};
use crate::tunnel::elevate::FakeElevate;
use crate::tunnel::state::{now_secs, write, DnsBackup, TunnelState};

fn run_config() -> RunConfig {
    config_file::prepare(&ConfigSource::Disabled, &CliOverrides::default(), false, 0).unwrap()
}

#[test]
fn start_plan_reads_the_settings_file() {
    let mut run = run_config();
    run.file_report.path = None;
    assert_eq!(start_plan(&run), None, "no file, no plan");
    let dir = temp_dir("plan");
    run.file_report.path = Some(dir.join("settings.toml"));
    run.effective_settings.process.socks_port = 4321;
    run.effective_settings.process.socks_enabled = true;
    run.effective_settings.process.tunnel_enabled = true;
    let plan = Plan {
        dir: dir.clone(),
        socks_port: 4321,
        proxy_on: true,
        enabled: true,
        apps: vec![],
        hold: false,
    };
    assert_eq!(start_plan(&run), Some(plan));
    run.effective_settings.process.socks_enabled = false;
    run.effective_settings.process.tunnel_enabled = false;
    let plan = start_plan(&run).unwrap();
    assert!(!plan.proxy_on && !plan.enabled && !plan.hold);
    run.effective_settings.process.socks_strict = true;
    assert!(start_plan(&run).unwrap().hold);
}

fn planned(mode: AppsMode, apps: &[&str]) -> Plan {
    let mut run = run_config();
    run.file_report.path = Some(temp_dir("plan-mode").join("settings.toml"));
    let process = &mut run.effective_settings.process;
    process.tunnel_enabled = true;
    process.tunnel_apps_mode = mode;
    process.tunnel_apps = apps.iter().map(|a| a.to_string()).collect();
    start_plan(&run).unwrap()
}

#[test]
fn all_mode_hands_an_empty_list_with_stored_apps() {
    let plan = planned(AppsMode::All, &["chrome.exe"]);
    assert!(
        plan.apps.is_empty(),
        "the stored list is kept, not handed over"
    );
    assert!(start_wish(&plan, true));
}

#[test]
fn selected_mode_hands_the_list() {
    let plan = planned(AppsMode::Selected, &["chrome.exe"]);
    assert_eq!(plan.apps, ["chrome.exe"]);
    assert!(start_wish(&plan, true));
}

#[test]
fn selected_with_empty_list_turns_nothing_on() {
    let plan = planned(AppsMode::Selected, &[]);
    assert!(!plan.enabled && !start_wish(&plan, true));
}

fn rig(name: &str) -> Rig {
    Rig::new(name, FakeElevate::default(), Ok("en0".into()))
}

#[tokio::test(start_paused = true)]
async fn actor_started_with_wish_turns_on() {
    let rig = rig("actor-wish");
    let log = rig.log.clone();
    let ctl = Arc::new(rig.ctl);
    let (_handle, run) = actor(ctl.clone(), true);
    crate::node::output::spawn(run);
    tokio::time::sleep(Duration::from_secs(10)).await;
    assert_eq!(
        ctl.status(),
        TunnelStatus::On {
            iface: "en0".into()
        }
    );
    let events = log.lock().unwrap().clone();
    assert_eq!(&events[..2], ["rebind:en0", "spawn"]);
}

#[tokio::test(start_paused = true)]
async fn actor_start_with_dead_helper_needs_repair_and_ignores_wish() {
    let rig = rig("actor-dead");
    let dead = TunnelState {
        pid: u32::MAX,
        iface: "en0".into(),
        dns: DnsBackup::None,
        started: now_secs(),
    };
    write(&crate::tunnel::launch::state_path(&rig.dir), &dead).unwrap();
    let probe = rig.log.clone();
    let ctl = Arc::new(rig.ctl);
    let (_handle, run) = actor(ctl.clone(), true);
    crate::node::output::spawn(run);
    tokio::time::sleep(Duration::from_secs(10)).await;
    assert_eq!(ctl.status(), TunnelStatus::NeedsRepair);
    assert!(!probe.lock().unwrap().contains(&"spawn".to_string()));
}

#[derive(Clone)]
struct NoSlots;

impl SavedWish for NoSlots {
    fn save_off(&self) -> Result<(), String> {
        Err("through the node".to_string())
    }
}

impl Restart for NoSlots {
    fn restarters(&self) -> Vec<Restarter> {
        Vec::new()
    }
}

#[test]
fn controller_takes_the_plan() {
    let dir = temp_dir("ctl");
    let plan = Plan {
        dir: dir.clone(),
        socks_port: 4321,
        proxy_on: false,
        enabled: true,
        apps: vec![],
        hold: true,
    };
    let ctl = controller(&plan, NoSlots);
    assert!(ctl.strict());
    assert!(!ctl.proxy_on());
    assert_eq!(ctl.socks(), 4321);
    assert_eq!(ctl.dir, dir);
}

#[tokio::test(start_paused = true)]
async fn stale_enabled_does_not_start_helper() {
    let rig = rig("stale-enabled");
    let log = rig.log.clone();
    let ctl = Arc::new(rig.ctl);
    let plan = Plan {
        dir: ctl.dir.clone(),
        socks_port: 4321,
        proxy_on: false,
        enabled: true,
        apps: vec![],
        hold: false,
    };
    assert!(!start_wish(&plan, false));
    assert!(start_wish(&plan, true));
    let (_handle, run) = actor(ctl.clone(), start_wish(&plan, false));
    crate::node::output::spawn(run);
    tokio::time::sleep(Duration::from_secs(10)).await;
    assert_eq!(ctl.status(), TunnelStatus::Off);
    assert!(!log.lock().unwrap().contains(&"spawn".to_string()));
}

#[test]
fn controller_saves_the_wish_through_the_node() {
    let plan = Plan {
        dir: temp_dir("saved"),
        socks_port: 4321,
        proxy_on: false,
        enabled: true,
        apps: Vec::new(),
        hold: false,
    };
    let ctl = controller(&plan, NoSlots);
    let saved = ctl.saved.lock().unwrap().save_off();
    assert_eq!(saved, Err("through the node".to_string()));
}
