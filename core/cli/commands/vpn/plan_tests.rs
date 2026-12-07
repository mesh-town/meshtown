use super::*;

fn list(items: &[&str]) -> Vec<String> {
    items.iter().map(|s| s.to_string()).collect()
}

#[test]
fn add_appends_new_app() {
    let got = plan(&list(&["a.exe"]), Action::Add(&list(&["b.exe"]))).unwrap();
    assert_eq!(got.list, list(&["a.exe", "b.exe"]));
    assert!(got.notes.is_empty());
}

#[test]
fn add_skips_present_app_any_case() {
    let got = plan(&list(&["Firefox"]), Action::Add(&list(&["firefox"]))).unwrap();
    assert_eq!(got.list, list(&["Firefox"]));
    assert_eq!(got.notes, list(&["firefox is already in the list"]));
}

#[test]
fn add_rejects_empty_name() {
    assert!(plan(&list(&["a.exe"]), Action::Add(&list(&[""]))).is_err());
    assert!(plan(&[], Action::Add(&list(&["  "]))).is_err());
}

#[test]
fn remove_drops_app_any_case() {
    let got = plan(
        &list(&["a.exe", "B.exe"]),
        Action::Remove(&list(&["b.exe"])),
    )
    .unwrap();
    assert_eq!(got.list, list(&["a.exe"]));
}

#[test]
fn remove_missing_app_fails() {
    let why = plan(&list(&["a.exe"]), Action::Remove(&list(&["c.exe"]))).unwrap_err();
    assert_eq!(why, "c.exe is not in the list");
}
