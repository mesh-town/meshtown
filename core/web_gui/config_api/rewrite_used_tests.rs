//! `rewrite_settings` takes the whole file into the state, so used names that a person added there must reach the
//! node too. The harness is from `rewrite_tests.rs` via `use super::*;`.

use super::*;
use crate::ports_sharing::sites::UsedSite;

impl Fixture {
    /// Another writer saves the file; the state does not know it yet.
    fn file_uses(&self, names: &[&str]) {
        let (rev, mut settings) = self.loaded();
        settings.net.ports_used_sites = names.iter().map(|name| used(name)).collect();
        MainFile(self.path())
            .save(Some(rev), 0, &self.state.secret, &settings)
            .expect("the foreign write");
    }
}

fn used(name: &str) -> UsedSite {
    UsedSite {
        name: name.to_string(),
        node: exit(9),
    }
}

#[test]
fn names_added_to_the_file_by_hand_reach_the_node() {
    // given
    let mut fx = setup(Opts::with_exits(&[exit(1)]));
    fx.file_uses(&["stand"]);
    // when
    let result = fx.when_exits_set(&[]);
    // then
    assert_eq!(result, Ok(true));
    assert_eq!(
        fx.state.file_settings.net.ports_used_sites,
        [used("stand")],
        "the page shows the name"
    );
    assert_eq!(fx.node.applied(), [["route.exits", "ports.used_sites"]]);
}

#[test]
fn an_empty_list_in_the_file_does_not_take_the_names_away() {
    // given
    let mut fx = setup(Opts::with_exits(&[exit(1)]));
    fx.state.file_settings.net.ports_used_sites = vec![used("stand")];
    fx.file_uses(&[]);
    // when
    let result = fx.when_exits_set(&[]);
    // then
    assert_eq!(result, Ok(true));
    assert_eq!(fx.node.applied(), [["route.exits"]]);
}
