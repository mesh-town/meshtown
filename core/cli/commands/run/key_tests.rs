use super::*;
use crate::config::config_file::{self, ConfigSource, PathRule};
use crate::members::network_key::test_net;
use crate::members::network_key::LEGACY_KEY_TEXT;
use std::path::PathBuf;

const FALLBACK_TAIL: &str = ". Mesh Town starts without a town.";

fn old_key() -> String {
    format!("mesh1-{}", "a".repeat(52))
}

/// A directory for the settings file; removed in `Drop`.
struct Dir(PathBuf);

impl Dir {
    fn new(name: &str) -> Dir {
        let dir = std::env::temp_dir().join(format!("run_key_tests-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        Dir(dir)
    }
}

impl Drop for Dir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn run_from(source: &ConfigSource) -> RunConfig {
    config_file::prepare(source, &CliOverrides::default(), true, 0).expect("prepare")
}

fn run_with_file(dir: &Dir) -> RunConfig {
    run_from(&ConfigSource::File {
        path: dir.0.join("config.json"),
        may_create: true,
        rule: PathRule::Explicit,
    })
}

/// The journal is shared by all tests. The two old-key tests take turns, so a count does not change during the other test.
static OLD_KEY_TURN: std::sync::Mutex<()> = std::sync::Mutex::new(());

fn journal_count(needle: &str) -> usize {
    let page = crate::node::output::log_page(0, 10_000);
    page.lines
        .iter()
        .filter(|l| l.text.contains(needle))
        .count()
}

fn journal_has(needle: &str) -> bool {
    journal_count(needle) > 0
}

mod main_key {
    use super::*;

    #[test]
    fn an_old_key_with_a_file_falls_back() {
        // given: a run with a settings file
        let _turn = OLD_KEY_TURN.lock().unwrap_or_else(|e| e.into_inner());
        let dir = Dir::new("old-file");
        let run = run_with_file(&dir);
        // when: the key is an old one
        let out = main_key(&old_key(), &run).expect("no error with a file");
        // then: no key, and the journal says why
        assert!(out.is_none());
        let line = format!("The town key is not valid: {LEGACY_KEY_TEXT}{FALLBACK_TAIL}");
        assert!(journal_has(&line), "missing: {line}");
    }

    #[test]
    fn an_old_key_without_a_file_is_an_error() {
        // given: a run without a settings file
        let _turn = OLD_KEY_TURN.lock().unwrap_or_else(|e| e.into_inner());
        let run = run_from(&ConfigSource::Disabled);
        let fallback = format!("{LEGACY_KEY_TEXT}{FALLBACK_TAIL}");
        let before = journal_count(&fallback);
        // when
        let err = main_key(&old_key(), &run).expect_err("an error");
        // then: the reason is the outdated-key text, and this call adds no fallback line
        assert_eq!(format!("{err:#}"), LEGACY_KEY_TEXT);
        assert_eq!(journal_count(&fallback), before);
    }

    #[test]
    fn main_key_log_line_does_not_hold_the_key() {
        // given: a settings file and a key that lost the end of its last part
        let dir = Dir::new("damaged");
        let run = run_with_file(&dir);
        let chunk = "m5n8b2v4c6x9z1a3s7d0g";
        let key = format!("pebble-harbor-{chunk}-{}", "k".repeat(51));
        // when
        let out = main_key(&key, &run).expect("no error with a file");
        // then
        assert!(out.is_none());
        assert!(journal_has("The town key is not valid"));
        assert!(!journal_has(chunk), "the journal holds the key");
    }

    #[test]
    fn a_good_key_passes_root_and_label() {
        // given
        let net = test_net("Office");
        let run = run_from(&ConfigSource::Disabled);
        // when
        let out = main_key(&net.text, &run).expect("parses");
        // then
        let input = out.expect("a key");
        assert_eq!(input.root, net.root);
        assert_eq!(input.label.as_deref(), Some("office"));
    }
}
