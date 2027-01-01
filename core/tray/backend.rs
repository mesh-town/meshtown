//! The seam between the tray logic and a platform: the platform crate implements `TrayBackend` and hands
//! a `&'static` reference to the entry point.

use super::core::Core;
use super::window_child::WindowHost;

/// What the tray needs from a platform.
pub trait TrayBackend: Sync {
    /// Runs the platform event loop on the main thread: raises the icon through `Core::attach_ui`, handles
    /// the queued commands and never returns (the process ends through `exit_now`).
    fn run(&self, core: Core) -> !;

    /// Wakes the event loop so it picks up a queued command. Called from any thread.
    fn wake(&self);

    /// Opens a link with the default browser. Called from the event loop thread on a menu click.
    fn open_url(&self, url: &str) -> Result<(), String>;

    /// Writes `text` to the OS clipboard, blocking until done. Called from a worker thread. The error is a
    /// ready-made reason that does not contain the text.
    fn copy_to_clipboard(&self, text: &str) -> Result<(), &'static str>;

    /// Shows a system notification. Called from a short-lived worker thread, never from the event loop;
    /// may block. The error is a ready-made reason for the log.
    fn notify(&self, title: &str, body: &str) -> Result<(), &'static str>;

    /// Opens a page of the node: in the desktop window when there is one, else in the browser. Nothing opens
    /// when the program on the page port does not prove that it is the node.
    /// Called from the event loop thread on a menu click.
    fn open_page(&self, url: &str) -> Result<(), PageError> {
        open_page_in(self, url, super::window_child::host())
    }

    /// The address for the browser: the permanent token of `url` is swapped for a one-time token, or removed.
    /// `None`: the node is not proven.
    fn browser_url(&self, url: &str) -> Option<String> {
        super::browser_link::for_browser(url)
    }

    /// The tray quits: closes the desktop window.
    fn close_window(&self) {
        super::window_child::close_window();
    }
}

/// Why a page did not open.
#[derive(Debug, PartialEq, Eq)]
pub enum PageError {
    /// The program on the page port did not prove that it is the node.
    NotProven,
    /// The browser did not open; the reason.
    Browser(String),
}

/// Opens `url` in `window`; without a window, opens it in the browser. Both need a node that proves that it
/// knows the permanent token. A window that is off asks for no link.
fn open_page_in<T: TrayBackend + ?Sized>(
    tray: &T,
    url: &str,
    window: &WindowHost,
) -> Result<(), PageError> {
    match window.open_with(|| super::browser_link::for_window(url)) {
        None => Err(PageError::NotProven),
        Some(true) => Ok(()),
        Some(false) => open_in_browser(tray, url),
    }
}

fn open_in_browser<T: TrayBackend + ?Sized>(tray: &T, url: &str) -> Result<(), PageError> {
    let url = tray.browser_url(url).ok_or(PageError::NotProven)?;
    tray.open_url(&url).map_err(PageError::Browser)
}

#[cfg(test)]
#[path = "backend_tests.rs"]
mod tests;
