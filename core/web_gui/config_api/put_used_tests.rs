//! `PUT /api/config` and `ports.used_sites`: a name that is new in the list and already used in another network of
//! the node is refused. The harness is from `mod_tests.rs` via `use super::*;`.

use super::*;
use crate::transport::net::NodeSecret;
use crate::web_gui::UsedElsewhere;

mod a_name_new_in_the_list {
    use super::*;

    mod used_in_another_network {
        use super::*;

        #[test]
        fn use_of_name_taken_in_other_network_is_422() {
            // given
            let mut f = setup();
            // when
            let (status, v) = f.when_put(uses(&["stand"]), &used_in_work(&["stand"]));
            // then
            assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "body: {v}");
            assert_eq!(v["error"], "invalid");
            assert_eq!(v["fields"][0]["path"], "ports.used_sites");
            assert_eq!(
                v["fields"][0]["message"],
                "site \"stand\" is already used in network \"work\""
            );
        }

        #[test]
        fn leaves_the_file_and_the_list_unchanged() {
            // given
            let mut f = setup();
            let before = f.file();
            // when
            let (status, _) = f.when_put(uses(&["stand"]), &used_in_work(&["stand"]));
            // then
            assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
            assert_eq!(f.file(), before, "the settings file");
            assert!(f.state.file_settings.net.ports_used_sites.is_empty());
        }

        #[test]
        fn gives_one_error_for_the_first_such_name() {
            // given: both names are taken
            let mut f = setup();
            // when
            let (_, v) = f.when_put(uses(&["nas", "stand"]), &used_in_work(&["stand", "nas"]));
            // then
            assert_eq!(v["fields"].as_array().unwrap().len(), 1, "body: {v}");
            assert_eq!(
                v["fields"][0]["message"],
                "site \"nas\" is already used in network \"work\""
            );
        }
    }

    mod used_nowhere_else {
        use super::*;

        #[test]
        fn is_accepted_when_another_name_is_taken() {
            // given
            let mut f = setup();
            // when
            let (status, v) = f.when_put(uses(&["nas"]), &used_in_work(&["stand"]));
            // then
            assert_eq!(status, StatusCode::OK, "body: {v}");
            assert_eq!(f.state.file_settings.net.ports_used_sites.len(), 1);
        }

        #[test]
        fn is_accepted_when_nothing_is_taken() {
            // given
            let mut f = setup();
            // when
            let (status, v) = f.when_put(uses(&["stand"]), &[]);
            // then
            assert_eq!(status, StatusCode::OK, "body: {v}");
        }
    }
}

mod a_name_the_list_already_holds {
    use super::*;

    #[test]
    fn does_not_block_saving_the_list_again() {
        // given: the slot holds `stand`; later another network takes it too
        let mut f = setup();
        let (first, _) = f.when_put(uses(&["stand"]), &[]);
        assert_eq!(first, StatusCode::OK);
        // when
        let (status, v) = f.when_put(uses(&["stand"]), &used_in_work(&["stand"]));
        // then
        assert_eq!(status, StatusCode::OK, "body: {v}");
    }

    #[test]
    fn does_not_block_a_new_name_next_to_it_that_is_free() {
        // given
        let mut f = setup();
        f.when_put(uses(&["stand"]), &[]);
        // when
        let (status, v) = f.when_put(uses(&["stand", "nas"]), &used_in_work(&["stand"]));
        // then
        assert_eq!(status, StatusCode::OK, "body: {v}");
        assert_eq!(f.state.file_settings.net.ports_used_sites.len(), 2);
    }

    #[test]
    fn does_not_block_another_field() {
        // given
        let mut f = setup();
        f.when_put(uses(&["stand"]), &[]);
        // when: only the name of the node changes
        let (status, v) = f.when_put(
            serde_json::json!({"node": {"name": "box"}}),
            &used_in_work(&["stand"]),
        );
        // then
        assert_eq!(status, StatusCode::OK, "body: {v}");
    }
}

/// One slot's settings over a file in a fresh directory.
struct Fixture {
    dir: PathBuf,
    state: ConfigState,
    node: StubNode,
}

impl Fixture {
    /// A `PUT` of `config` at the current revision, with the names the other networks of the node use.
    fn when_put(&mut self, config: Value, used: &[UsedElsewhere]) -> (StatusCode, Value) {
        let body = put_body(self.state.file_report.rev, config);
        let (resp, _) = self.state.put_keeping(&body, &self.node, None, (&[], used));
        body_json(resp)
    }

    fn file(&self) -> Vec<u8> {
        std::fs::read(self.dir.join("config.json")).unwrap_or_default()
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        cleanup(&self.dir);
    }
}

fn setup() -> Fixture {
    let dir = temp_dir();
    let state = new_state(&dir);
    Fixture {
        dir,
        state,
        node: StubNode::new(),
    }
}

/// A config part that uses each name at one node.
fn uses(names: &[&str]) -> Value {
    let node = NodeSecret::from_bytes(&[7u8; 32]).peer_id().to_string();
    let list: Vec<Value> = names
        .iter()
        .map(|name| serde_json::json!({"name": name, "node": node}))
        .collect();
    serde_json::json!({"ports": {"used_sites": list}})
}

fn used_in_work(names: &[&str]) -> Vec<UsedElsewhere> {
    let work = |name: &&str| UsedElsewhere {
        name: name.to_string(),
        net: "work".to_string(),
    };
    names.iter().map(work).collect()
}
