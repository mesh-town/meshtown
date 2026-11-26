use super::AppsMode;

#[test]
fn names_round_trip() {
    for m in [AppsMode::All, AppsMode::Selected] {
        assert_eq!(AppsMode::parse(m.as_str()), Some(m));
    }
}

#[test]
fn unknown_name_is_none() {
    assert_eq!(AppsMode::parse("some"), None);
    assert_eq!(AppsMode::parse("All"), None);
    assert_eq!(AppsMode::default(), AppsMode::All);
}
