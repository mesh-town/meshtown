//! Tests for `entry.rs`: parsing, normal form and matching of internal network list entries.

use super::*;

fn list(entries: &[&str]) -> InternalList {
    let owned: Vec<String> = entries.iter().map(|e| e.to_string()).collect();
    InternalList::from_entries(&owned)
}

fn ip(text: &str) -> IpAddr {
    text.parse().expect(text)
}

#[test]
fn wildcard_matches_subdomains_only() {
    let l = list(&["*.corp.example"]);

    assert!(l.matches_name("wiki.corp.example"));
    assert!(l.matches_name("a.b.corp.example"));
    assert!(!l.matches_name("corp.example"));
}

#[test]
fn wildcard_rejects_foreign_suffix() {
    let l = list(&["*.corp.example"]);

    assert!(!l.matches_name("evilcorp.example"));
    assert!(!l.matches_name("corp.example.evil.test"));
}

#[test]
fn names_ignore_case_and_trailing_dot() {
    assert_eq!(
        normalize_entry("*.CORP.example.").as_deref(),
        Some("*.corp.example")
    );
    let l = list(&["*.CORP.example."]);

    assert!(l.matches_name("WIKI.Corp.Example."));
    assert!(!l.matches_name("\u{212A}.corp.example"));
    assert!(!l.matches_name("a b.corp.example"));
}

#[test]
fn exact_name_matches_only_itself() {
    let l = list(&["wiki.corp.example"]);

    assert!(l.matches_name("wiki.corp.example"));
    assert!(!l.matches_name("x.wiki.corp.example"));
}

#[test]
fn too_wide_or_bad_patterns_are_rejected() {
    for bad in ["*", "*.com", "a.*.b.c", "corp*.example", "wiki_1.corp", ""] {
        assert_eq!(normalize_entry(bad), None, "{bad:?}");
    }
}

#[test]
fn range_outside_private_nets_is_rejected() {
    let bad = [
        "0.0.0.0/0",
        "8.8.8.0/24",
        "10.0.0.0/7",
        "127.0.0.0/8",
        "169.254.0.0/16",
        "100.64.0.0/10",
        "fd00::/8",
        "10.0.0.0/33",
        "10.20.0.0/+16",
        "10.20.0.0/",
    ];
    for entry in bad {
        assert_eq!(normalize_entry(entry), None, "{entry}");
    }
}

#[test]
fn range_prefix_rules() {
    let single = list(&["10.20.1.5"]);

    assert!(single.lifts(ip("10.20.1.5")));
    assert!(!single.lifts(ip("10.20.1.6")));
    assert_eq!(
        normalize_entry("10.20.1.5/16").as_deref(),
        Some("10.20.0.0/16")
    );
}

#[test]
fn lift_covers_only_listed_range() {
    let l = list(&["10.20.0.0/16"]);

    assert!(l.lifts(ip("10.20.255.255")));
    for outside in ["10.21.0.0", "192.168.1.1", "::ffff:10.21.0.1"] {
        assert!(!l.lifts(ip(outside)), "{outside}");
    }
}

#[test]
fn wildcard_needs_full_labels_before_suffix() {
    let l = list(&["*.corp.example"]);

    assert!(!l.matches_name(".corp.example"));
    assert!(!l.matches_name("a..corp.example"));
    assert!(!l.matches_name("..corp.example"));
}

#[test]
fn name_longer_than_253_is_rejected() {
    let label = |n: usize| "a".repeat(n);
    let long = [label(63), label(63), label(63), label(61)].join(".");
    let longer = [label(63), label(63), label(63), label(62)].join(".");

    assert_eq!(long.len(), 253);
    assert_eq!(normalize_entry(&long).as_deref(), Some(long.as_str()));
    assert_eq!(longer.len(), 254);
    assert_eq!(normalize_entry(&longer), None);
}
