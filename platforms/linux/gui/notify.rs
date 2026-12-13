//! System notifications on Linux.
//!
//! Inside a Flatpak sandbox the notification goes through the Notification portal.
//! If the portal fails, and outside a sandbox, the program `notify-send` shows it.
//! The texts are plain arguments after `--`, so a leading dash is not read as an option.

use std::collections::HashMap;
use std::path::Path;

use meshtown_core::gui::tray::{run_notifier, APP_NAME};
use zbus::zvariant::Value;

const PROGRAM: &str = "notify-send";
const SANDBOX_MARK: &str = "/.flatpak-info";
const NOTIFICATION_ID: &str = "meshtown";

/// The way to show a notification.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Route {
    Portal,
    NotifySend,
}

/// Picks the way: the portal inside a sandbox, `notify-send` outside.
pub(crate) fn route(in_sandbox: bool) -> Route {
    match in_sandbox {
        true => Route::Portal,
        false => Route::NotifySend,
    }
}

/// Shows a notification; blocks until it is sent.
pub(crate) fn show(title: &str, body: &str) -> Result<(), &'static str> {
    match route(Path::new(SANDBOX_MARK).exists()) {
        Route::Portal => show_with_portal(title, body),
        Route::NotifySend => show_with_program(title, body),
    }
}

fn show_with_portal(title: &str, body: &str) -> Result<(), &'static str> {
    let Err(error) = add_notification(title, body) else {
        return Ok(());
    };
    meshtown_core::node::output::print_err(&format!(
        "notification portal failed, using {PROGRAM}: {error}"
    ));
    show_with_program(title, body)
}

fn show_with_program(title: &str, body: &str) -> Result<(), &'static str> {
    run_notifier(PROGRAM, &args(title, body), &[])
}

fn add_notification(title: &str, body: &str) -> zbus::Result<()> {
    let conn = zbus::blocking::Connection::session()?;
    let options: HashMap<&str, Value<'_>> =
        HashMap::from([("title", Value::from(title)), ("body", Value::from(body))]);
    conn.call_method(
        Some("org.freedesktop.portal.Desktop"),
        "/org/freedesktop/portal/desktop",
        Some("org.freedesktop.portal.Notification"),
        "AddNotification",
        &(NOTIFICATION_ID, options),
    )?;
    Ok(())
}

/// The `notify-send` arguments: the application name, `--`, the title and the body.
pub(crate) fn args<'a>(title: &'a str, body: &'a str) -> Vec<&'a str> {
    vec!["--app-name", APP_NAME, "--", title, body]
}

#[cfg(test)]
#[path = "notify_tests.rs"]
mod tests;
