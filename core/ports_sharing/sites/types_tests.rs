//! Tests of the site name rules and the state texts.

use super::*;

#[test]
fn site_name_table() {
    let cases: [(&str, Option<&str>); 35] = [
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
        ("127.1", None),
        ("10.1", None),
        ("2130706433", None),
        ("0x7f000001", None),
        ("0x7f.1", None),
        ("0177.0.0.1", None),
        ("stand.5", None),
        ("1.0x", None),
        ("10.20.1.5.", None),
        ("5stand", Some("5stand")),
        ("10.corp", Some("10.corp")),
        ("0xstand", Some("0xstand")),
        ("stand.x5", Some("stand.x5")),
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
fn name_length_limit_is_253() {
    let labels = |last: usize| {
        [
            "a".repeat(63),
            "b".repeat(63),
            "c".repeat(63),
            "d".repeat(last),
        ]
    };
    let name = labels(61).join(".");
    assert_eq!(name.len(), 253);
    assert_eq!(site_name(&name).as_deref(), Some(name.as_str()));
    assert_eq!(
        site_name(&format!("{name}.")).as_deref(),
        Some(name.as_str())
    );
    let long = labels(62).join(".");
    assert_eq!(long.len(), 254);
    assert!(site_name(&long).is_none());
}

#[test]
fn local_host_aliases_pass_the_name_rules() {
    // The address filter closes them: their answers are loopback.
    assert!(site_name("localhost.localdomain").is_some());
    assert!(site_name("ip6-localhost").is_some());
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
