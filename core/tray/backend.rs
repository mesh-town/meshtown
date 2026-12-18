//! The seam between the tray logic and a platform: the platform crate implements `TrayBackend` and hands
//! a `&'static` reference to the entry point.

use super::core::Core;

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

    /// Opens a page of the node: in the desktop window when there is one, else in the browser.
    /// Called from the event loop thread on a menu click.
    fn open_page(&self, url: &str) -> Result<(), String> {
        if super::window_child::open_in_window(url) {
            return Ok(());
        }
        self.open_url(&self.browser_url(url))
    }

    /// The address for the browser: the permanent token of `url` is swapped for a one-time token, or removed.
    fn browser_url(&self, url: &str) -> String {
        super::browser_link::for_browser(url)
    }

    /// The tray quits: closes the desktop window.
    fn close_window(&self) {
        super::window_child::close_window();
    }
}
