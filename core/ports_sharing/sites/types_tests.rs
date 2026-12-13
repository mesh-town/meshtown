//! Tests of the site name rules and the state texts.

use super::*;

#[test]
fn site_name_table() {
    let cases: [(&str, Option<&str>); 22] = [
        ("stand", Some("stand")),
        ("wiki.corp.example", Some("wiki.corp.example")),
        ("Stand.Corp", Some("stand.corp")),
        ("stand.corp.", Some("stand.corp")),
        ("a-b.c1", Some("a-b.c1")),
        ("", None),
        ("stand..corp", None),
        (".stand", None),
        ("stand.corp..", None),
        ("*.corp.example", None),
        ("10.20.1.5", None),
        ("10.0.0.0/8", None),
        ("::1", None),
        ("localhost", None),
        ("api.localhost", None),
        ("meshtown", None),
        ("a.meshtown", None),
        ("st and", None),
        ("stand/x", None),
        ("caf\u{e9}.corp", None),
        ("xn--caf-dma.corp", Some("xn--caf-dma.corp")),
        ("notlocalhost", Some("notlocalhost")),
    ];
    for (raw, want) in cases {
        assert_eq!(site_name(raw).as_deref(), want, "{raw:?}");
    }
}

#[test]
fn long_names_and_labels_are_refused() {
    assert!(site_name(&"a".repeat(63)).is_some());
    assert!(site_name(&"a".repeat(64)).is_none());
    let long = vec!["a".repeat(60); 5].join(".");
    assert!(site_name(&long).is_none());
}

#[test]
fn state_texts_are_the_snapshot_texts() {
    let all = [
        SiteState::Unknown,
        SiteState::Ok,
        SiteState::ClosedAddress,
        SiteState::NoAnswer,
    ];
    let texts: Vec<_> = all.iter().map(|s| s.as_str()).collect();
    assert_eq!(texts, ["unknown", "ok", "closed_address", "no_answer"]);
    assert_eq!(SiteState::default(), SiteState::Unknown);
}
