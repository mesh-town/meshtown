//! Tests of the machine-memory tiers, the warning-level defaults and the start-up line.

use super::*;

const MIB: u64 = 1024;

mod defaults {
    use super::*;

    #[test]
    fn tiers_hold_the_agreed_numbers() {
        assert_eq!(
            (
                MemoryDefaults::SMALL.max_streams,
                MemoryDefaults::SMALL.warn_mib,
                MemoryDefaults::SMALL.rss_guard,
                MemoryDefaults::SMALL.stream_window_kib
            ),
            (20, 24, true, 128)
        );
        assert_eq!(
            (
                MemoryDefaults::MIDDLE.max_streams,
                MemoryDefaults::MIDDLE.warn_mib,
                MemoryDefaults::MIDDLE.rss_guard,
                MemoryDefaults::MIDDLE.stream_window_kib
            ),
            (150, 64, true, 0)
        );
        assert_eq!(
            (
                MemoryDefaults::LARGE.max_streams,
                MemoryDefaults::LARGE.warn_mib,
                MemoryDefaults::LARGE.rss_guard,
                MemoryDefaults::LARGE.stream_window_kib
            ),
            (200, 400, false, 0)
        );
    }

    #[test]
    fn small_machine_gets_small_defaults() {
        for kib in [64 * MIB, 131_072] {
            assert_eq!(for_ram(Some(kib)), MemoryDefaults::SMALL, "{kib} KiB");
        }
    }

    #[test]
    fn middle_machine_gets_middle_defaults() {
        for kib in [131_073, 132_096, 497 * MIB, 524_288] {
            assert_eq!(for_ram(Some(kib)), MemoryDefaults::MIDDLE, "{kib} KiB");
        }
    }

    #[test]
    fn larger_machine_gets_pc_defaults() {
        for kib in [525_312, 16 * 1024 * MIB] {
            assert_eq!(for_ram(Some(kib)), MemoryDefaults::LARGE, "{kib} KiB");
        }
    }

    #[test]
    fn unknown_ram_gets_pc_defaults() {
        assert_eq!(for_ram(None), MemoryDefaults::LARGE);
    }
}

mod warn {
    use super::*;

    #[test]
    fn default_400_follows_the_machine() {
        let cases = [
            (MemoryDefaults::SMALL, 24),
            (MemoryDefaults::MIDDLE, 64),
            (MemoryDefaults::LARGE, 400),
            (for_ram(None), 400),
        ];
        for (tier, expected) in cases {
            assert_eq!(effective_warn_mib(400, tier), expected, "{tier:?}");
        }
    }

    #[test]
    fn explicit_value_wins() {
        for tier in [
            MemoryDefaults::SMALL,
            MemoryDefaults::MIDDLE,
            MemoryDefaults::LARGE,
        ] {
            assert_eq!(effective_warn_mib(100, tier), 100, "{tier:?}");
            assert_eq!(effective_warn_mib(0, tier), 0, "{tier:?}");
        }
    }
}

mod guard {
    use super::*;

    #[test]
    fn pc_default_turns_the_rss_guard_off() {
        assert_eq!(rss_guard_warn_mib(400, MemoryDefaults::LARGE), 0);
    }

    #[test]
    fn small_and_middle_machines_keep_the_guard() {
        assert_eq!(rss_guard_warn_mib(400, MemoryDefaults::SMALL), 24);
        assert_eq!(rss_guard_warn_mib(400, MemoryDefaults::MIDDLE), 64);
    }

    #[test]
    fn explicit_warn_keeps_the_rss_guard_on_a_pc() {
        assert_eq!(rss_guard_warn_mib(300, MemoryDefaults::LARGE), 300);
        for tier in [
            MemoryDefaults::SMALL,
            MemoryDefaults::MIDDLE,
            MemoryDefaults::LARGE,
        ] {
            assert_eq!(
                rss_guard_warn_mib(0, tier),
                0,
                "explicit 0 turns the guard off: {tier:?}"
            );
        }
    }
}

mod meminfo {
    use super::*;

    #[test]
    fn reads_the_total_in_kib() {
        let text = "MemFree:         1000 kB\nMemTotal:        4036544 kB\nBuffers: 5 kB\n";
        assert_eq!(mem_total_kib(text), Some(4_036_544));
    }

    #[test]
    fn missing_total_gives_none() {
        assert_eq!(mem_total_kib("MemFree: 1000 kB\nBuffers: 5 kB\n"), None);
    }

    #[test]
    fn garbage_number_gives_none() {
        assert_eq!(mem_total_kib("MemTotal:   lots kB\n"), None);
    }
}

mod line {
    use super::*;

    #[test]
    fn names_ram_streams_and_warn() {
        let fixed = RecvWindow {
            max_bytes: 262_144,
            budget_bytes: None,
        };
        let known = memory_line(Some(497 * MIB), 50, 64, fixed);
        assert_eq!(
            known,
            "memory: machine 497 MiB, exit streams 50, warn 64 MiB, recv window 256 KiB fixed"
        );

        let auto = recv_window(0, 0, None);
        let unknown = memory_line(None, 200, 400, auto);
        assert_eq!(
            unknown,
            "memory: machine unknown, exit streams 200, warn 400 MiB, recv window auto to 4096 KiB, recv budget 128 MiB"
        );
    }
}

const MAX: u32 = 4_194_304;
const BYTES_PER_MIB: u64 = 1024 * 1024;

#[test]
fn fixed_key_gives_the_fixed_window() {
    for ram in [None, Some(16 * MIB), Some(16 * 1024 * MIB)] {
        let w = recv_window(256, 0, ram);
        assert_eq!((w.max_bytes, w.budget_bytes), (262_144, None));
        let w = recv_window(768, 64, ram);
        assert_eq!((w.max_bytes, w.budget_bytes), (786_432, None));
    }
}

#[test]
fn zero_keys_give_the_budget_by_ram() {
    let cases = [(16, 2), (64, 4), (128, 8), (2048, 128), (16_384, 128)];
    for (ram_mib, budget_mib) in cases {
        let w = recv_window(0, 0, Some(ram_mib * MIB));
        assert_eq!(w.max_bytes, MAX, "ram {ram_mib}");
        assert_eq!(
            w.budget_bytes,
            Some(budget_mib * BYTES_PER_MIB),
            "ram {ram_mib}"
        );
    }
}

#[test]
fn unknown_ram_gets_the_largest_budget() {
    let w = recv_window(0, 0, None);
    assert_eq!(
        (w.max_bytes, w.budget_bytes),
        (MAX, Some(128 * BYTES_PER_MIB))
    );
}

#[test]
fn budget_key_overrides_ram() {
    let w = recv_window(0, 16, Some(64 * MIB));
    assert_eq!(
        (w.max_bytes, w.budget_bytes),
        (MAX, Some(16 * BYTES_PER_MIB))
    );
}

#[test]
fn unrecorded_window_is_the_automatic_rule() {
    let _lock = recv_window_test_lock();
    set_recv_window_in_force(None);
    let w = recv_window_in_force();
    assert_eq!(w.max_bytes, MAX);
    assert!(w.budget_bytes.is_some());
}

#[test]
fn recorded_window_is_returned() {
    let _lock = recv_window_test_lock();
    let fixed = recv_window(256, 0, None);
    set_recv_window_in_force(Some(fixed));
    assert_eq!(recv_window_in_force(), fixed);
    set_recv_window_in_force(None);
}
