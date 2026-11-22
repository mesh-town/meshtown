//! Tests of the process services: the guard thread's life, the summary sources, the dump directory.

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use super::{configure_exit_limits, heap_dump_dir, ExitLimits, MemoryDefaults, ProcessServices};
use crate::config::config_file::{NetSlotId, ProcessSettings};
use crate::members::network_key::NetworkKey;
use crate::node::guard::GuardHandle;
use crate::node::machine_memory::{recv_window_in_force, recv_window_test_lock};
use crate::node::start::start_node;
use crate::node::NodeConfig;

const DEADLINE: Duration = Duration::from_secs(3);

fn settings(warn_mib: u64, exit_mib: u64) -> ProcessSettings {
    ProcessSettings {
        node_memory_warn_mib: warn_mib,
        node_memory_exit_mib: exit_mib,
        ..ProcessSettings::default()
    }
}

/// Starts the process services under the receive-window lock, so the window tests never see a foreign write.
fn start_services(settings: &ProcessSettings) -> ProcessServices {
    let _window = recv_window_test_lock();
    ProcessServices::start(settings, PathBuf::from("."))
}

fn wait_finished(h: &GuardHandle) -> bool {
    let end = Instant::now() + DEADLINE;
    while Instant::now() < end && !h.is_finished() {
        std::thread::sleep(Duration::from_millis(20));
    }
    h.is_finished()
}

#[tokio::test]
async fn start_runs_the_guard_and_stop_ends_it() {
    let services = start_services(&settings(400, 900));
    let h = services.guard_handle().expect("the guard must start");
    assert!(!h.is_finished());
    services.stop();
    assert!(
        wait_finished(&h),
        "the mem-guard thread is alive after stop"
    );
}

#[tokio::test]
async fn zero_thresholds_start_no_guard() {
    let services = start_services(&settings(0, 0));
    assert!(services.guard_handle().is_none());
    services.stop();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn set_and_clear_move_the_sources() {
    let node = start_node(NodeConfig::for_loopback_test(
        NetworkKey::generate().unwrap(),
    ))
    .await
    .unwrap();
    let services = start_services(&settings(0, 0));
    let sources = services.sources();
    let other = NetSlotId::parse("ab2c3d").unwrap();
    assert!(services.sources().snapshot().is_empty());
    sources.set(NetSlotId::main(), node.members.clone(), node.checks.clone());
    sources.set(other.clone(), node.members.clone(), node.checks.clone());
    assert_eq!(
        services.sources().snapshot().len(),
        2,
        "both slots are seen"
    );
    sources.clear(&other);
    assert_eq!(services.sources().snapshot().len(), 1, "one slot is gone");
    sources.clear(&NetSlotId::main());
    assert!(services.sources().snapshot().is_empty());
    services.stop();
    node.shutdown().await;
}

#[test]
fn heap_dump_dir_beside_the_settings_file() {
    let dir = heap_dump_dir(Some(Path::new("/data/a/config.json")));
    assert_eq!(dir, PathBuf::from("/data/a"));
}

#[test]
fn heap_dump_dir_for_a_bare_file_name_is_its_empty_parent() {
    let dir = heap_dump_dir(Some(Path::new("config.json")));
    assert_eq!(dir, PathBuf::from(""));
}

#[test]
fn heap_dump_dir_defaults_to_current() {
    assert_eq!(heap_dump_dir(None), PathBuf::from("."));
}

mod exit_window {
    use super::*;

    #[test]
    fn small_machine_gets_the_small_window() {
        // given: a small router, the setting left at 0
        let limits = ExitLimits::fixed(0);

        // when: the node starts the exit limits
        start_limits(
            &limits,
            ProcessSettings::default(),
            MemoryDefaults::SMALL,
            Some(64 * 1024),
        );

        // then: streams get the 128 KiB window of the small tier
        assert_eq!(limits.stream_window_bytes(), 131_072);
    }

    #[test]
    fn middle_machine_has_no_window() {
        // given: a mid-size router, the setting left at 0
        let limits = ExitLimits::fixed(0);

        // when: the node starts the exit limits
        start_limits(
            &limits,
            ProcessSettings::default(),
            MemoryDefaults::MIDDLE,
            Some(256 * 1024),
        );

        // then: there is no window
        assert_eq!(limits.stream_window_bytes(), 0);
    }

    #[test]
    fn pc_gets_no_window() {
        // given: a large machine, and a machine whose memory is unknown, the setting left at 0
        for ram in [Some(16 * 1024 * 1024), None] {
            let limits = ExitLimits::fixed(0);

            // when: the node starts the exit limits
            start_limits(
                &limits,
                ProcessSettings::default(),
                MemoryDefaults::LARGE,
                ram,
            );

            // then: there is no window
            assert_eq!(limits.stream_window_bytes(), 0, "ram {ram:?}");
        }
    }

    #[test]
    fn explicit_window_wins_on_a_pc() {
        // given: a large machine and a setting of 256 KiB
        let limits = ExitLimits::fixed(0);
        let process = ProcessSettings {
            exit_stream_window_kib: 256,
            node_recv_window_kib: 0,
            ..ProcessSettings::default()
        };

        // when: the node starts the exit limits
        start_limits(
            &limits,
            process,
            MemoryDefaults::LARGE,
            Some(16 * 1024 * 1024),
        );

        // then: the window is the setting
        assert_eq!(limits.stream_window_bytes(), 262_144);
    }

    fn start_limits(
        limits: &ExitLimits,
        process: ProcessSettings,
        defaults: MemoryDefaults,
        ram_kib: Option<u64>,
    ) {
        let _window = recv_window_test_lock();
        configure_exit_limits(limits, &process, defaults, ram_kib, defaults.warn_mib);
    }
}

#[test]
fn configured_window_is_the_one_in_force() {
    // given: a large machine and the key set to 256 KiB
    let _window = recv_window_test_lock();
    let limits = ExitLimits::fixed(0);
    let ram = Some(16 * 1024 * 1024);
    let process = ProcessSettings {
        node_recv_window_kib: 256,
        ..ProcessSettings::default()
    };

    // when: the exit limits are configured
    configure_exit_limits(&limits, &process, MemoryDefaults::LARGE, ram, 400);

    // then: transports brought up later get the 256 KiB window
    assert_eq!(recv_window_in_force(), 262_144);

    // when: the key is explicitly 0
    let process = ProcessSettings {
        node_recv_window_kib: 0,
        ..ProcessSettings::default()
    };
    configure_exit_limits(&limits, &process, MemoryDefaults::LARGE, ram, 400);

    // then: they get the tier window of the large machine
    assert_eq!(recv_window_in_force(), 4_194_304);
}

#[test]
fn zero_key_window_follows_memory_and_the_stream_cap_in_force() {
    // given: a large machine with 1 GiB, the window key explicitly 0
    let _window = recv_window_test_lock();
    let limits = ExitLimits::fixed(0);
    let ram = Some(1_048_576);

    // when: the exit limits are configured
    configure_exit_limits(
        &limits,
        &ProcessSettings {
            node_recv_window_kib: 0,
            ..ProcessSettings::default()
        },
        MemoryDefaults::LARGE,
        ram,
        400,
    );

    // then: the window follows the memory and the 200 streams of the tier
    assert_eq!(recv_window_in_force(), 786_432);

    // when: the stream cap key is 100
    let process = ProcessSettings {
        exit_max_streams: 100,
        node_recv_window_kib: 0,
        ..ProcessSettings::default()
    };
    configure_exit_limits(&limits, &process, MemoryDefaults::LARGE, ram, 400);

    // then: the window follows the stream cap in force
    assert_eq!(recv_window_in_force(), 1_835_008);
}

#[test]
fn default_settings_put_256_in_force() {
    // given: a large machine with plenty of memory and the key left at its default
    let _window = recv_window_test_lock();
    let limits = ExitLimits::fixed(0);

    // when: the exit limits are configured from the default settings
    configure_exit_limits(
        &limits,
        &ProcessSettings::default(),
        MemoryDefaults::LARGE,
        Some(16 * 1024 * 1024),
        400,
    );

    // then: transports brought up later get the 256 KiB window, not the window by memory
    assert_eq!(recv_window_in_force(), 262_144);
}
