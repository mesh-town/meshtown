//! Start at login inside a Flatpak sandbox: the Background portal. The portal reports no state,
//! so a mark file in the config directory records the last answer that said yes.

use std::collections::HashMap;
use std::ffi::OsString;
use std::path::PathBuf;
use std::sync::mpsc;
use std::time::Duration;

use meshtown_core::autostart::EntryState;
use zbus::zvariant::{OwnedValue, Value};

const REASON: &str = "Start Mesh Town in the tray when you log in.";
const COMMANDLINE: [&str; 2] = ["meshtown", "tray"];
const ANSWER_TIMEOUT: Duration = Duration::from_secs(120);

/// Asks the portal to set the autostart flag; returns the response code of the portal.
pub trait Portal: Send + Sync {
    fn request_background(&self, autostart: bool, commandline: &[&str]) -> Result<u32, String>;
}

/// The portal on the session bus.
pub struct BusPortal;

impl Portal for BusPortal {
    fn request_background(&self, autostart: bool, commandline: &[&str]) -> Result<u32, String> {
        let commandline: Vec<String> = commandline.iter().map(|s| s.to_string()).collect();
        let (tx, rx) = mpsc::channel();
        std::thread::spawn(move || {
            let _ = tx.send(ask_bus(autostart, &commandline));
        });
        rx.recv_timeout(ANSWER_TIMEOUT)
            .map_err(|_| "the portal did not answer in time".to_string())?
    }
}

fn ask_bus(autostart: bool, commandline: &[String]) -> Result<u32, String> {
    let bus = |e: zbus::Error| format!("cannot reach the portal: {e}");
    let conn = zbus::blocking::Connection::session().map_err(bus)?;
    let token = format!("meshtown_{}", std::process::id());
    let path = request_path(conn.unique_name().map(|n| n.as_str()), &token)?;
    let request = zbus::blocking::Proxy::new(
        &conn,
        "org.freedesktop.portal.Desktop",
        path,
        "org.freedesktop.portal.Request",
    )
    .map_err(bus)?;
    let mut responses = request.receive_signal("Response").map_err(bus)?;
    let options = background_options(&token, autostart, commandline);
    conn.call_method(
        Some("org.freedesktop.portal.Desktop"),
        "/org/freedesktop/portal/desktop",
        Some("org.freedesktop.portal.Background"),
        "RequestBackground",
        &("", options),
    )
    .map_err(bus)?;
    let message = responses
        .next()
        .ok_or("the portal closed the request without an answer")?;
    let (code, _): (u32, HashMap<String, OwnedValue>) = message
        .body()
        .deserialize()
        .map_err(|e| format!("cannot read the portal answer: {e}"))?;
    Ok(code)
}

/// The object path the portal gives to the request with this token.
fn request_path(sender: Option<&str>, token: &str) -> Result<String, String> {
    let sender = sender.ok_or("the bus gave no name to this program")?;
    let sender = sender.trim_start_matches(':').replace('.', "_");
    Ok(format!(
        "/org/freedesktop/portal/desktop/request/{sender}/{token}"
    ))
}

fn background_options<'a>(
    token: &'a str,
    autostart: bool,
    commandline: &'a [String],
) -> HashMap<&'static str, Value<'a>> {
    let words: Vec<&str> = commandline.iter().map(String::as_str).collect();
    HashMap::from([
        ("handle_token", Value::from(token)),
        ("reason", Value::from(REASON)),
        ("autostart", Value::from(autostart)),
        ("commandline", Value::from(words)),
        ("dnd-activatable", Value::from(false)),
    ])
}

/// The login entry kept through a portal.
pub struct PortalEntry {
    mark: PathBuf,
    portal: Box<dyn Portal>,
}

impl PortalEntry {
    pub fn new(mark: PathBuf, portal: Box<dyn Portal>) -> Self {
        PortalEntry { mark, portal }
    }

    pub fn state(&self) -> Result<EntryState, String> {
        match self.mark.is_file() {
            true => Ok(EntryState::Current),
            false => Ok(EntryState::Absent),
        }
    }

    pub fn enable(&self) -> Result<(), String> {
        self.ask(true)?;
        if let Some(dir) = self.mark.parent() {
            std::fs::create_dir_all(dir).map_err(|e| format!("cannot write the mark: {e}"))?;
        }
        std::fs::write(&self.mark, "on\n").map_err(|e| format!("cannot write the mark: {e}"))
    }

    pub fn disable(&self) -> Result<(), String> {
        self.ask(false)?;
        match std::fs::remove_file(&self.mark) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => {
                Err(format!("cannot remove the mark: {e}"))
            }
            _ => Ok(()),
        }
    }

    fn ask(&self, autostart: bool) -> Result<(), String> {
        match self.portal.request_background(autostart, &COMMANDLINE)? {
            0 => Ok(()),
            code => Err(format!("the portal refused the request (code {code})")),
        }
    }
}

/// The mark file: `$XDG_CONFIG_HOME/meshtown/`, or `$HOME/.config/meshtown/`.
pub fn mark_path(var: &dyn Fn(&str) -> Option<OsString>) -> Result<PathBuf, String> {
    let base = match var("XDG_CONFIG_HOME") {
        Some(dir) => PathBuf::from(dir),
        None => PathBuf::from(var("HOME").ok_or("HOME is not set")?).join(".config"),
    };
    Ok(base.join("meshtown").join("autostart-portal-on"))
}

#[cfg(test)]
#[path = "autostart_portal_tests.rs"]
mod tests;
