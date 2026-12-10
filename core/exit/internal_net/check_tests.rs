//! Tests for `check.rs`: which listed sites have a private address that the list does not cover.

use std::sync::{Arc, Mutex};

use super::*;

fn entries(items: &[&str]) -> Vec<String> {
    items.iter().map(|e| e.to_string()).collect()
}

fn ip(text: &str) -> IpAddr {
    text.parse().expect(text)
}

/// Runs the check with a lookup that answers `answer` for every name and records the names.
async fn run(items: &[&str], answer: &str) -> (Vec<Uncovered>, Vec<String>) {
    let asked = Arc::new(Mutex::new(Vec::new()));
    let seen = asked.clone();
    let address = ip(answer);
    let found = uncovered_with(&entries(items), move |name| {
        seen.lock().unwrap().push(name);
        async move { Ok(vec![address]) }
    })
    .await;
    let names = asked.lock().unwrap().clone();
    (found, names)
}

#[tokio::test]
async fn uncovered_private_address_is_reported() {
    let (found, _) = run(&["wiki.corp.example"], "10.20.1.5").await;

    let want = Uncovered {
        name: "wiki.corp.example".into(),
        address: "10.20.1.5".into(),
        range: "10.20.1.0/24".into(),
    };
    assert_eq!(found, vec![want]);
}

#[tokio::test]
async fn covered_address_is_not_reported() {
    let (found, _) = run(&["wiki.corp.example", "10.20.0.0/16"], "10.20.1.5").await;

    assert!(found.is_empty());
}

#[tokio::test]
async fn public_address_is_not_reported() {
    let (found, _) = run(&["wiki.corp.example"], "203.0.113.7").await;

    assert!(found.is_empty());
}

#[tokio::test]
async fn wildcard_looks_up_base_name() {
    let (_, names) = run(&["*.corp.example", "10.0.0.0/8"], "10.1.1.1").await;

    assert_eq!(names, vec!["corp.example".to_string()]);
}

#[tokio::test]
async fn lookup_error_is_skipped() {
    let found = uncovered_with(
        &entries(&["bad.example", "good.example"]),
        |name| async move {
            match name.as_str() {
                "bad.example" => Err(io::Error::other("failed")),
                _ => Ok(vec![ip("192.168.7.9")]),
            }
        },
    )
    .await;

    assert_eq!(found.len(), 1);
    assert_eq!(found[0].name, "good.example");
    assert_eq!(found[0].range, "192.168.7.0/24");
}

#[tokio::test]
async fn ipv6_range_is_64() {
    let (found, _) = run(&["wiki.corp.example"], "fd00:1:2:3::5").await;

    assert_eq!(found[0].range, "fd00:1:2:3::/64");
}
