//! A log list that the page finds in the file reaches the node, also when the file closes the log. The harness is
//! from `rewrite_tests.rs` via `use super::*;`.

use super::*;
use crate::ports_sharing::types::Audience;

impl Fixture {
    /// The state and the node know an open log; another writer closes it in the file.
    fn file_closes_the_log(&mut self) {
        let (rev, mut settings) = self.loaded();
        self.state.file_settings.net.log_readers = Some(Audience::All);
        settings.net.log_readers = None;
        let other = MainFile(self.path()).save(Some(rev), 0, &self.state.secret, &settings);
        other.expect("the foreign write");
    }

    fn put(&mut self, rev: u64, config: &str) {
        let body = format!("{{\"rev\":{rev},\"config\":{config}}}");
        self.state.put(body.as_bytes(), &self.node);
    }
}

#[test]
fn a_conflict_closes_the_log_of_the_node() {
    let mut fx = setup(Opts::with_exits(&[exit(1)]));
    let stale = fx.state.file_report.rev;
    fx.file_closes_the_log();
    fx.put(stale, "{}");
    assert_eq!(fx.node.applied(), [["log.readers"]]);
    assert_eq!(fx.state.file_settings.net.log_readers, None);
}

#[test]
fn a_conflict_leaves_a_list_that_a_flag_pins() {
    let mut fx = setup(Opts::with_exits(&[exit(1)]));
    let stale = fx.state.file_report.rev;
    fx.file_closes_the_log();
    fx.state.cli_override_paths = vec!["log.readers"];
    fx.put(stale, "{}");
    assert!(fx.node.applied().is_empty(), "{:?}", fx.node.applied());
}

#[test]
fn a_named_list_goes_to_the_node_also_when_unchanged() {
    let mut fx = setup(Opts::with_exits(&[]));
    let rev = fx.state.file_report.rev;
    fx.put(rev, r#"{"log":{"readers":null}}"#);
    assert_eq!(fx.node.applied(), [["log.readers"]]);
}

#[test]
fn an_own_write_of_the_page_passes_the_log_list_of_the_file() {
    let mut fx = setup(Opts::with_exits(&[exit(1)]));
    fx.file_closes_the_log();
    assert_eq!(fx.when_exits_set(&[]), Ok(true));
    assert_eq!(fx.node.applied(), [["route.exits", "log.readers"]]);
}
