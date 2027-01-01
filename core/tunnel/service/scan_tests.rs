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

#[test]
fn an_image_on_the_network_is_not_found() {
    let images = strings(&[r"\\srv\s\game.exe", r"C:\Games\game.exe"]);
    let found = fresh(&list("game.exe"), OWN, &images, &[]);
    assert_eq!(found, strings(&[r"C:\Games\game.exe"]));
}

fn hold(apps: &[&str], paths: &[&str]) -> Hold {
    Hold {
        apps: strings(apps),
        paths: strings(paths),
    }
}

#[test]
fn for_hold_takes_a_chosen_path_not_known() {
    let images = strings(&[r"C:\Windows\System32\curl.exe"]);
    let found = for_hold(&hold(&["curl.exe"], &[]), OWN, &images);
    assert_eq!(found, images);
}

#[test]
fn for_hold_skips_known_and_unchosen_paths() {
    let images = strings(&[r"C:\Windows\System32\curl.exe", r"C:\x\other.exe"]);
    let known = hold(&["curl.exe"], &[r"c:\WINDOWS\system32\CURL.exe"]);
    assert!(for_hold(&known, OWN, &images).is_empty());
}

#[test]
fn for_hold_skips_all_programs() {
    let images = strings(&[r"C:\Windows\System32\curl.exe", OWN]);
    assert!(for_hold(&hold(&[], &[]), OWN, &images).is_empty());
}

#[test]
fn for_hold_skips_own_exe() {
    let images = strings(&[OWN]);
    assert!(for_hold(&hold(&["meshtown.exe"], &[]), OWN, &images).is_empty());
}
