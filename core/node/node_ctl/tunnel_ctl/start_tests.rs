//! The start of the control: the plan read from the settings, and the actor started with a wish.

use std::sync::Arc;
use std::time::Duration;

use super::super::actor::actor;
use super::super::fakes::{temp_dir, Rig};
use super::super::links::{Restart, Restarter};
use super::super::TunnelStatus;
use super::{controller, start_plan, start_wish, Plan};
use crate::config::config_file::{self, CliOverrides, ConfigSource, RunConfig};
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
    };
    assert_eq!(start_plan(&run), Some(plan));
    run.effective_settings.process.socks_enabled = false;
    run.effective_settings.process.tunnel_enabled = false;
    let plan = start_plan(&run).unwrap();
    assert!(!plan.proxy_on && !plan.enabled);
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

struct NoSlots;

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
    };
    let ctl = controller(&plan, NoSlots);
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
    };
    assert!(!start_wish(&plan, false));
    assert!(start_wish(&plan, true));
    let (_handle, run) = actor(ctl.clone(), start_wish(&plan, false));
    crate::node::output::spawn(run);
    tokio::time::sleep(Duration::from_secs(10)).await;
    assert_eq!(ctl.status(), TunnelStatus::Off);
    assert!(!log.lock().unwrap().contains(&"spawn".to_string()));
}
