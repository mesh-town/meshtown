use super::plist_text;
use crate::tunnel::service::proto::{HELPER, LABEL};

#[test]
fn plist_has_label_program_keepalive() {
    let text = plist_text(HELPER);
    assert!(text.contains(&format!("<key>Label</key>\n    <string>{LABEL}</string>")));
    let args = format!("<string>{HELPER}</string>\n        <string>tunnel-service</string>\n        <string>run</string>");
    assert!(text.contains(&args));
    assert!(text.contains("<key>RunAtLoad</key>\n    <true/>"));
    assert!(text.contains("<key>KeepAlive</key>\n    <true/>"));
}
