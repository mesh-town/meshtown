//! `/api/config` and `ports.used_sites`: a name used in one network of the node is refused in the others.

use super::*;
use crate::ports_sharing::sites::UsedSite;

mod a_name_used_in_another_network {
    use super::*;

    #[tokio::test]
    async fn refuses_the_put_to_an_added_slot_and_keeps_its_file() {
        // given: the primary slot uses `stand`
        let f = setup();
        f.given_used("main", "stand");
        let before = f.file_text(ADDED);
        // when
        let (status, body) = f.when_put(ADDED, uses("stand")).await;
        // then
        assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "body: {body}");
        assert_eq!(body["fields"][0]["path"], "ports.used_sites");
        assert_eq!(
            body["fields"][0]["message"],
            "site \"stand\" is already used in network \"home\""
        );
        assert_eq!(f.file_text(ADDED), before, "file of the added slot");
    }

    #[tokio::test]
    async fn refuses_the_put_to_the_primary_slot_and_keeps_its_file() {
        // given: the added slot uses `stand`
        let f = setup();
        f.given_used(ADDED, "stand");
        let before = f.file_text("main");
        // when
        let (status, body) = f.when_put("main", uses("stand")).await;
        // then
        assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "body: {body}");
        assert_eq!(body["fields"][0]["path"], "ports.used_sites");
        assert_eq!(
            body["fields"][0]["message"],
            "site \"stand\" is already used in network \"work\""
        );
        assert_eq!(f.file_text("main"), before, "file of the primary slot");
    }

    #[tokio::test]
    async fn lets_another_name_through() {
        // given
        let f = setup();
        f.given_used("main", "stand");
        // when
        let (status, body) = f.when_put(ADDED, uses("nas")).await;
        // then
        assert_eq!(status, StatusCode::OK, "body: {body}");
    }
}

impl Fixture {
    /// The settings of the slot use one site name.
    fn given_used(&self, slot: &str, name: &str) {
        let handle = self
            .host
            .slot(&config_file::NetSlotId::parse(slot).unwrap())
            .unwrap();
        let node = NodeSecret::from_bytes(&[7u8; 32]).peer_id();
        let site = UsedSite {
            name: name.to_string(),
            node,
        };
        let mut config = handle.config.lock().unwrap();
        config.file_settings.net.ports_used_sites = vec![site];
    }
}

/// A config part that uses a site name at a peer.
fn uses(name: &str) -> Value {
    let node = NodeSecret::from_bytes(&[7u8; 32]).peer_id().to_string();
    json!({"ports": {"used_sites": [{"name": name, "node": node}]}})
}
