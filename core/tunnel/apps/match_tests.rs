use super::matching::AppList;

fn list(lines: &str) -> AppList {
    AppList::parse(lines)
}

#[test]
fn bare_name_matches_any_folder() {
    let apps = list("chrome.exe\n");
    assert!(apps.sends(r"C:\Program Files\Google\Chrome\chrome.exe"));
    assert!(apps.sends(r"D:\portable\chrome.exe"));
    assert!(!apps.sends(r"C:\tools\notchrome.exe"));
}

#[test]
fn full_path_matches_only_itself() {
    let apps = list("C:\\Tools\\curl.exe\n");
    assert!(apps.sends(r"C:\Tools\curl.exe"));
    assert!(!apps.sends(r"D:\Tools\curl.exe"));
    assert!(!apps.sends(r"C:\Tools\sub\curl.exe"));
}

#[test]
fn case_is_ignored() {
    let apps = list("Chrome.EXE\nC:/Tools/Curl.exe\n");
    assert!(apps.sends(r"c:\x\CHROME.exe"));
    assert!(apps.sends(r"c:\tools\curl.EXE"));
}

#[test]
fn empty_list_sends_everything() {
    for text in ["", "\n  \n# only a comment\n"] {
        let apps = list(text);
        assert!(apps.is_empty());
        assert!(apps.sends(r"C:\anything\at_all.exe"));
    }
}
