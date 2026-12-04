use std::cell::Cell;

use super::*;

#[test]
fn non_web_link_never_spawns() {
    let calls = Cell::new(0);
    let spawn = |_: &str| {
        calls.set(calls.get() + 1);
        Ok(())
    };
    for url in [
        "file:///System/Applications/Calculator.app",
        "smb://evil/share",
        "javascript:alert(1)",
        "data:text/html,x",
        "about:blank",
    ] {
        assert_eq!(
            open_with(url, spawn),
            Err("not a web link".to_string()),
            "{url}"
        );
    }
    assert_eq!(calls.get(), 0);
    let seen = Cell::new(String::new());
    let record = |u: &str| {
        seen.set(u.to_string());
        Ok(())
    };
    assert_eq!(open_with("https://example.org/", record), Ok(()));
    assert_eq!(seen.take(), "https://example.org/");
}
