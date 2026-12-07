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

#[test]
fn bundle_matches_helper_inside() {
    let apps = list("Google Chrome.app\n");
    let helper = "/Applications/Google Chrome.app/Contents/Frameworks/Google Chrome Framework.framework/Helpers/Google Chrome Helper.app/Contents/MacOS/Google Chrome Helper";
    assert!(apps.sends(helper));
    assert!(apps.sends("/Applications/Google Chrome.app/Contents/MacOS/Google Chrome"));
    assert!(!apps.sends("/Applications/Firefox.app/Contents/MacOS/firefox"));
}

#[test]
fn bundle_needs_whole_component() {
    let apps = list("Chrome.app\n");
    assert!(!apps.sends("/Applications/Google Chrome.app/Contents/MacOS/Google Chrome"));
    assert!(apps.sends("/Applications/Tools/Chrome.app/Contents/MacOS/x"));
}

#[test]
fn plain_name_and_path_unchanged() {
    let apps = list("curl\n/usr/bin/curl\ncurl.exe\nC:\\Tools\\curl.exe\n");
    assert!(apps.sends("/opt/bin/curl"));
    assert!(apps.sends("/usr/bin/curl"));
    assert!(apps.sends(r"D:\x\curl.exe"));
    assert!(apps.sends(r"C:\Tools\curl.exe"));
    assert!(!apps.sends(r"C:\Tools\wget.exe"));
    assert_eq!(apps.lines().len(), 4);
}

#[test]
fn bundle_full_path_matches_inside() {
    let apps = list("/Applications/Google Chrome.app\n");
    assert!(apps.sends("/Applications/Google Chrome.app/Contents/MacOS/Google Chrome"));
    assert!(apps.sends(
        "/Applications/Google Chrome.app/Contents/Frameworks/Helper.app/Contents/MacOS/Helper"
    ));
    assert!(!apps.sends("/Applications/Google Chrome.app.bak/Contents/MacOS/x"));
    assert!(!apps.sends("/Other/Google Chrome.app/Contents/MacOS/x"));
}

#[test]
fn folder_entry_matches_program_below() {
    let apps = list("/opt/google/chrome/\n");
    assert!(apps.sends("/opt/google/chrome/chrome"));
    assert!(apps.sends("/opt/google/chrome/nested/helper"));
    assert!(!apps.sends("/opt/google/chromium/x"));
    assert!(!apps.sends("/opt/google/chrome"));
    assert_eq!(apps.lines().len(), 1);
}
