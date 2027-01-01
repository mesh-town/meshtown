//! Tests of the revocation route, with the fake node of the parent tests.

use super::*;
use crate::web_gui::test_host::{config_with_key, slot_handle, FakeHost};

async fn revoke_at(fx: &Fixture, path: &str, body: &str) -> (StatusCode, Value) {
    send(fx, "POST", path, body).await
}

async fn revoke(fx: &Fixture, body: Value) -> (StatusCode, Value) {
    revoke_at(fx, "/api/network/invites/revoke", &body.to_string()).await
}

#[tokio::test]
async fn hash_reaches_the_node_lowercase_and_the_list_returns() {
    // given
    let fx = setup(Answer::List(sample()));
    // when
    let (status, body) = revoke(&fx, json!({"hash": HASH.to_uppercase()})).await;
    // then
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["invites"][0]["hash"], HASH);
    let seen = fx.seen.lock().unwrap().clone();
    assert_eq!(seen, [(HASH.to_string(), Some(REVOKED.to_string()))]);
}

#[tokio::test]
async fn bad_hash_and_non_object_are_400() {
    // given
    let fx = setup(Answer::List(sample()));
    // when
    let short = revoke(&fx, json!({"hash": "ab"})).await;
    let list = revoke_at(&fx, "/api/network/invites/revoke", "[1]").await;
    // then
    assert_eq!(line(short), "400 bad_request");
    assert_eq!(line(list), "400 bad_request");
    assert!(fx.seen.lock().unwrap().is_empty());
}

#[tokio::test]
async fn node_refusals_keep_their_codes() {
    for (answer, want) in [
        (Answer::Refused("not_admin"), "409 not_admin"),
        (
            Answer::Action(ActionError::NotFound("gone".to_string())),
            "404 not_found",
        ),
    ] {
        let fx = setup(answer);
        assert_eq!(line(revoke(&fx, json!({"hash": HASH})).await), want);
    }
}

#[tokio::test]
async fn get_is_405() {
    // given
    let fx = setup(Answer::List(sample()));
    // when
    let (status, _) = send(&fx, "GET", "/api/network/invites/revoke", "").await;
    // then
    assert_eq!(status, StatusCode::METHOD_NOT_ALLOWED);
    assert!(fx.seen.lock().unwrap().is_empty());
}

#[tokio::test]
async fn route_of_the_second_town_calls_its_node() {
    // given: two towns with a node each
    let seen = [Seen::default(), Seen::default()];
    let town = |id: &str, seen: &Seen| {
        let node = Arc::new(FakeNode {
            answer: Answer::List(sample()),
            seen: seen.clone(),
        });
        slot_handle(id, node, config_with_key(None))
    };
    let host = FakeHost::new(vec![town("main", &seen[0]), town("ab2c3d", &seen[1])]);
    let fx = Fixture {
        router: router_of(host),
        seen: seen[1].clone(),
    };
    // when
    let path = "/api/net/ab2c3d/network/invites/revoke";
    let (status, _) = revoke_at(&fx, path, &json!({"hash": HASH}).to_string()).await;
    // then
    assert_eq!(status, StatusCode::OK);
    assert_eq!(fx.seen.lock().unwrap().len(), 1);
    assert!(seen[0].lock().unwrap().is_empty());
}
