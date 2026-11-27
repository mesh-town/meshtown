//! The property list that makes launchd start the tunnel service at boot and keep it running.

use crate::tunnel::service::proto::LABEL;

fn escape(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

/// The text of the LaunchDaemon plist for the service program at `helper`.
pub(crate) fn plist_text(helper: &str) -> String {
    let helper = escape(helper);
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
    <key>Label</key>
    <string>{LABEL}</string>
    <key>ProgramArguments</key>
    <array>
        <string>{helper}</string>
        <string>tunnel-service</string>
        <string>run</string>
    </array>
    <key>RunAtLoad</key>
    <true/>
    <key>KeepAlive</key>
    <true/>
</dict>
</plist>
"#
    )
}

#[cfg(test)]
#[path = "plist_tests.rs"]
mod tests;
