use super::*;

const OWN: &str = r"C:\Program Files\Mesh Town\meshtown.exe";

fn list(text: &str) -> AppList {
    AppList::parse(text)
}

fn strings(items: &[&str]) -> Vec<String> {
    items.iter().map(|s| s.to_string()).collect()
}

#[test]
fn fresh_adds_once() {
    let images = strings(&[
        r"C:\Games\Game.exe",
        r"c:\games\game.EXE",
        r"C:\Tools\known.exe",
        r"C:\Tools\other.exe",
    ]);
    let known = strings(&[r"C:\TOOLS\Known.exe"]);
    let found = fresh(&list("game.exe\nknown.exe"), OWN, &images, &known);
    assert_eq!(found, strings(&[r"C:\Games\Game.exe"]));
}

#[test]
fn fresh_skips_own_exe_and_all_mode() {
    let images = strings(&[OWN, r"C:\Games\Game.exe"]);
    assert!(fresh(&list("meshtown.exe"), OWN, &images, &[]).is_empty());
    assert!(fresh(&AppList::default(), OWN, &images, &[]).is_empty());
}
