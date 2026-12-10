//! The `IfaceNames` kind: three field states, rejections, a parse-render round trip.

use serde_json::{json, Value};

use super::{IfaceNames, InternalNetList};
use crate::config::config_file::fields::value::Kind;
use crate::config::config_file::IfaceFilter;

#[test]
fn parse_three_states() {
    assert_eq!(IfaceNames.parse(&json!([])), Some(IfaceFilter::Auto));
    assert_eq!(IfaceNames.parse(&Value::Null), Some(IfaceFilter::Auto));
    assert_eq!(IfaceNames.parse(&json!(["*"])), Some(IfaceFilter::Any));
    assert_eq!(
        IfaceNames.parse(&json!(["br-lan"])),
        Some(IfaceFilter::Only(vec!["br-lan".to_string()]))
    );
}

#[test]
fn parse_rejects_wrong_shapes() {
    assert_eq!(IfaceNames.parse(&json!("br-lan")), None);
    assert_eq!(IfaceNames.parse(&json!([1])), None);
    assert_eq!(IfaceNames.parse(&json!(["*", "br-lan"])), None);
}

#[test]
fn to_json_round_trips() {
    for f in [
        IfaceFilter::Auto,
        IfaceFilter::Any,
        IfaceFilter::Only(vec!["a".into(), "b c".into()]),
    ] {
        let j = IfaceNames.to_json(&f).expect("the key is written");
        assert_eq!(IfaceNames.parse(&j), Some(f));
    }
}

#[test]
fn texts() {
    assert_eq!(IfaceNames.default_text(&IfaceFilter::Auto), "[]");
    let e = IfaceNames.expected();
    assert!(e.contains("[]") && e.contains("[\"*\"]"), "{e}");
}

mod exit_iface {
    use super::super::ExitIface;
    use super::*;

    #[test]
    fn null_means_any_network() {
        // given / when
        let parsed = ExitIface.parse(&Value::Null);
        // then: a valid value, and the value is "no interface"
        assert_eq!(parsed, Some(None));
    }

    mod accepts_names_up_to_64_bytes {
        use super::*;

        #[test]
        fn plain_name() {
            assert_eq!(
                ExitIface.parse(&json!("wg0")),
                Some(Some("wg0".to_string()))
            );
        }

        #[test]
        fn name_with_an_inner_space() {
            assert_eq!(
                ExitIface.parse(&json!("Wi-Fi 2")),
                Some(Some("Wi-Fi 2".to_string()))
            );
        }

        #[test]
        fn sixty_four_bytes() {
            let name = "a".repeat(64);
            assert_eq!(ExitIface.parse(&json!(name)), Some(Some(name)));
        }
    }

    mod rejects_bad_names {
        use super::*;

        fn rejected(v: Value) {
            assert_eq!(ExitIface.parse(&v), None, "{v} must be rejected");
        }

        #[test]
        fn empty() {
            rejected(json!(""));
        }

        #[test]
        fn blank() {
            rejected(json!("  "));
        }

        #[test]
        fn sixty_five_bytes() {
            rejected(json!("a".repeat(65)));
        }

        #[test]
        fn control_character_inside() {
            rejected(json!("a\nb"));
        }

        #[test]
        fn star() {
            rejected(json!("*"));
        }

        #[test]
        fn leading_space() {
            rejected(json!(" wg0"));
        }

        #[test]
        fn trailing_space() {
            rejected(json!("wg0 "));
        }

        #[test]
        fn number() {
            rejected(json!(5));
        }

        #[test]
        fn list_of_names() {
            rejected(json!(["wg0"]));
        }
    }

    mod renders {
        use super::*;

        #[test]
        fn no_key_for_any_network() {
            assert_eq!(ExitIface.to_json(&None), None);
        }

        #[test]
        fn the_name_when_set() {
            assert_eq!(
                ExitIface.to_json(&Some("wg0".to_string())),
                Some(json!("wg0"))
            );
        }
    }

    mod texts {
        use super::*;

        #[test]
        fn expected_names_the_limits_and_null() {
            let e = ExitIface.expected();
            assert!(e.contains("1–64 bytes") && e.contains("null"), "{e}");
        }

        #[test]
        fn default_reads_any_network() {
            assert_eq!(ExitIface.default_text(&None), "any network");
        }
    }
}

fn internal_kind() -> InternalNetList {
    InternalNetList
}

#[test]
fn internal_net_default_is_empty() {
    // given: a settings file without the key
    let text = json!({"rev": 1, "config": {"version": 1, "exit": {"enabled": true}}}).to_string();

    // when: it is read
    let parsed = crate::config::config_file::parse_text(&text).expect("the file parses");

    // then: the list is empty and nothing is wrong
    assert!(parsed.settings.net.exit_internal_net.is_empty());
    assert!(parsed.field_errors.is_empty(), "{:?}", parsed.field_errors);
}

#[test]
fn internal_net_bad_entry_fails_the_field() {
    let many: Vec<String> = (0..65).map(|i| format!("h{i}.corp.example")).collect();
    let label = |n: usize| "a".repeat(n);
    let name = [label(63), label(63), label(63), label(61)].join(".");
    let with_dot = format!("{name}.");

    assert_eq!(internal_kind().parse(&json!(["*.com"])), None);
    assert_eq!(internal_kind().parse(&json!(many)), None);
    assert_eq!(with_dot.chars().count(), 254);
    assert!(
        crate::exit::internal_net::normalize_entry(&with_dot).is_some(),
        "only the kind's length limit refuses it"
    );
    assert_eq!(internal_kind().parse(&json!([with_dot])), None);
    assert_eq!(internal_kind().parse(&json!([1])), None);
}

#[test]
fn internal_net_round_trip() {
    let value = json!(["*.Corp.example.", "10.20.1.5/16", "*.corp.example"]);

    let parsed = internal_kind().parse(&value).expect("valid entries");

    assert_eq!(parsed, vec!["*.corp.example", "10.20.0.0/16"]);
    assert_eq!(internal_kind().to_json(&parsed), Some(json!(parsed)));
}
