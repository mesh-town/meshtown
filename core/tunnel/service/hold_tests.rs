use super::Hold;
use crate::tunnel::apps::AppList;

#[test]
fn round_trip_and_garbage() {
    let hold = Hold {
        apps: vec!["chrome.exe".to_string()],
        paths: vec![r"c:\tools\tg.exe".to_string()],
    };
    assert_eq!(Hold::decode(&hold.encode()), Some(hold));
    assert_eq!(Hold::decode("{"), None);
    assert_eq!(Hold::decode(""), None);
    assert_eq!(Hold::decode(r#"{"x":1}"#), None);
}

#[test]
fn for_start_keeps_the_paths_the_list_picks() {
    let saved = Hold {
        apps: Vec::new(),
        paths: vec![r"c:\a\chrome.exe".to_string(), r"c:\a\tg.exe".to_string()],
    };
    let got = Hold::for_start(&AppList::parse("chrome.exe"), Some(saved));
    assert_eq!(got.apps, vec!["chrome.exe".to_string()]);
    assert_eq!(got.paths, vec![r"c:\a\chrome.exe".to_string()]);
    assert_eq!(Hold::for_start(&AppList::default(), None), Hold::default());
}
