//! Unified node output to stdout.
//!
//! What it does: prints lines like `+<seconds>s [tag] text` with a single timer from the start;
//! keeps the log ring (`LogRing`) for the node page; `boot_id` belongs to the slot (`node_ctl::BootStamp`).
//! What it doesn't do: it doesn't write to stderr and doesn't format errors — tracing does that.
//! Links: used by all node modules for output; `web_gui::NodeControl` reads the log through
//! `log_page_for`/`log_summary`.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{LazyLock, Mutex};
use std::time::Instant;

use crate::members::access::reason_text::safe_char;
use crate::transport::net::PeerId;

use crate::web_gui::{LogPage, LogRing, LogSummary};

/// The product name in texts for people (tray, page, CLI, API error texts).
/// The name must not contain the word VPN. Change it only here.
/// The library crate uses it in most places, so it is here and not in `app::view`.
/// The binary crate reads it as `crate::node::output::NET_NAME`.
pub const NET_NAME: &str = "Mesh Town";

/// The app name in texts for people (tray). It is separate from `NET_NAME`:
/// this is the program name, not the name of the node network. The binary crate sees the constant as
/// `crate::node::output::APP_NAME` (like `NET_NAME` in `app/view.rs`).
pub const APP_NAME: &str = "Mesh Town";

/// The capacity of the log ring before settings are applied (`config/config_file/mod.rs`, `log.ring_lines`).
const DEFAULT_RING_CAPACITY: usize = 2000;

/// Writes one line and drops the write error. `println!` panics on a closed pipe, and the release
/// build aborts on a panic; a node must outlive its console.
pub fn write_line(out: &mut impl std::io::Write, line: &str) {
    let _ = writeln!(out, "{line}");
}

/// Writes one line to stdout; a closed stdout is not an error.
pub fn print_out(line: &str) {
    write_line(&mut std::io::stdout().lock(), line);
}

/// Writes one line to stderr; a closed stderr is not an error.
pub fn print_err(line: &str) {
    write_line(&mut std::io::stderr().lock(), line);
}

/// `text` as one safe line: line breaks and tabs become spaces, other control and text-direction characters `?`.
/// Part of the text can come from other nodes.
fn one_line(text: &str) -> String {
    let safe = |c| match c {
        '\n' | '\r' | '\t' => ' ',
        _ => safe_char(c),
    };
    text.chars().map(safe).collect()
}

/// The process log: a single line timer and a ring for the page. One value per process
/// (`JOURNAL`); the module's free functions are wrappers over it.
pub struct Journal {
    start: Instant,
    ring: Mutex<LogRing>,
    multi: AtomicBool,
    to_stderr: AtomicBool,
}

impl Journal {
    /// A new log; the clock starts here.
    pub fn new(capacity: usize) -> Self {
        Self {
            start: Instant::now(),
            ring: Mutex::new(LogRing::new(capacity)),
            multi: AtomicBool::new(false),
            to_stderr: AtomicBool::new(false),
        }
    }

    /// Turns the network label on console lines and in downloads on or off. Lines are always stored
    /// with their label; this only decides whether it is shown.
    pub fn set_multi_net(&self, on: bool) {
        self.multi.store(on, Ordering::Relaxed);
    }

    /// Prints a line with a tag and text and puts the same line into the ring; the text is made one safe line.
    pub fn say(&self, tag: &str, text: impl std::fmt::Display) {
        let text = one_line(&text.to_string());
        let t = self.uptime_secs();
        let net = current_net();
        let shown = self.multi.load(Ordering::Relaxed) && net.is_some();
        let line = match (shown, &net) {
            (true, Some(id)) => format!("+{t:>7.1}s [{tag}] [{id}] {text}"),
            _ => format!("+{t:>7.1}s [{tag}] {text}"),
        };
        self.print(&line);
        self.ring().push_labeled(t, tag, text, net, shown);
    }

    /// Sends console lines to stderr instead of stdout, for commands whose stdout is data.
    pub fn log_to_stderr(&self) {
        self.to_stderr.store(true, Ordering::Relaxed);
    }

    fn print(&self, line: &str) {
        match self.to_stderr.load(Ordering::Relaxed) {
            true => print_err(line),
            false => print_out(line),
        }
    }

    /// Seconds since the log was created — the same scale `say` prints.
    pub fn uptime_secs(&self) -> f64 {
        self.start.elapsed().as_secs_f64()
    }

    /// A page of lines with `seq > after`, at most `limit`; the caller sets `boot_id`.
    pub fn page(&self, boot_id: &str, after: u64, limit: usize, net: Option<&str>) -> LogPage {
        self.ring().page(boot_id, after, limit, net)
    }

    /// A summary: tags, bounds, the tail of the last `tail` lines.
    pub fn summary(&self, tail: usize) -> LogSummary {
        self.ring().summary(tail)
    }

    /// Changes the ring capacity; extra old lines are dropped.
    pub fn set_capacity(&self, lines: usize) {
        self.ring().set_capacity(lines);
    }

    fn ring(&self) -> std::sync::MutexGuard<'_, LogRing> {
        self.ring.lock().unwrap_or_else(|e| e.into_inner())
    }
}

static JOURNAL: LazyLock<Journal> = LazyLock::new(|| Journal::new(DEFAULT_RING_CAPACITY));

/// Prints an output line with a tag and text and puts the same line into the log ring.
pub fn say(tag: &str, text: impl std::fmt::Display) {
    JOURNAL.say(tag, text);
}

/// Sends the console lines of the process to stderr (`network create --key-only` keeps stdout for the key).
pub fn log_to_stderr() {
    JOURNAL.log_to_stderr();
}

/// A short representation of the node identifier.
pub fn short_peer_id(id: &PeerId) -> String {
    id.fmt_short().to_string()
}

/// Seconds since the log started — the same time scale `say` prints.
pub fn uptime_secs() -> f64 {
    JOURNAL.uptime_secs()
}

/// A log page for a slot: the caller supplies `boot_id` (`NodeCtl::log_after`).
pub fn log_page_for(boot_id: &str, after: u64, limit: usize, net: Option<&str>) -> LogPage {
    JOURNAL.page(boot_id, after, limit, net)
}

/// A log page without a slot: `boot_id` is empty. For tests and code outside the node.
pub fn log_page(after: u64, limit: usize) -> LogPage {
    log_page_for("", after, limit, None)
}

/// A log summary: tags, bounds, the tail of the last `tail` lines.
pub fn log_summary(tail: usize) -> LogSummary {
    JOURNAL.summary(tail)
}

/// Changes the log ring capacity (`log.ring_lines` from the settings).
pub fn set_log_capacity(lines: usize) {
    JOURNAL.set_capacity(lines);
}

/// Turns the network label in console lines and downloads on or off (on with more than one network).
pub fn set_multi_net(on: bool) {
    JOURNAL.set_multi_net(on);
}

pub use crate::transport::net::task_label::{
    current_net, spawn, spawn_blocking, spawn_in, spawn_on, with_net,
};

#[cfg(test)]
#[path = "output_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "output_net_tests.rs"]
mod net_tests;
