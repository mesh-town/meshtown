//! The window asks the tray for a new sign-in: after a restart of the node, its session is gone. The request is
//! one line of the window output, `signin` or `signin #<section>`. The tray asks the node for a one-time link
//! (the node must prove that it knows the token) and tells the window to load it. The permanent token never
//! goes to the window.
//!
//! Before the window loads a page by itself, it writes `check`. The tray answers `proven` when the program on
//! the page port proves that it is the node. `check` has no limit and does not use the limit of `signin`.

use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

use super::core::LinkFn;
use super::window_child::WindowHost;

/// The shortest time between two requests to the node. A refused request counts too.
const MIN_GAP: Duration = Duration::from_secs(10);

const SECTION_MAX: usize = 64;

static PAGE_URL: OnceLock<LinkFn> = OnceLock::new();
static GATE: Gate = Gate::new();

/// The time of the last request to the node.
struct Gate(Mutex<Option<Instant>>);

impl Gate {
    const fn new() -> Self {
        Gate(Mutex::new(None))
    }

    /// True when the last request is old enough; then `now` is the last request.
    fn pass(&self, now: Instant) -> bool {
        let mut last = self.0.lock().unwrap_or_else(|e| e.into_inner());
        if last.is_some_and(|t| now.saturating_duration_since(t) < MIN_GAP) {
            return false;
        }
        *last = Some(now);
        true
    }
}

/// Keeps the source of the page address. It is read at each request: the token in the file can change.
pub(super) fn set_page_url(page_url: LinkFn) {
    let _ = PAGE_URL.set(page_url);
}

/// One line of the window output. The call blocks for the request to the node.
pub(super) fn on_line(line: &str) {
    let Some(page_url) = PAGE_URL.get() else {
        return;
    };
    let window = super::window_child::host();
    serve(line, Instant::now(), &GATE, *page_url, window);
}

/// Answers a request: a link with a one-time token goes to the window, and `check` gets `proven`. Anything
/// else goes nowhere.
fn serve(
    line: &str,
    now: Instant,
    gate: &Gate,
    page_url: impl FnOnce() -> Option<String>,
    window: &WindowHost,
) {
    if line == "check" {
        return confirm(page_url, window);
    }
    let Some(fragment) = parse(line) else {
        return;
    };
    if !gate.pass(now) {
        return;
    }
    let Some(url) = page_url() else {
        return;
    };
    let link = super::browser_link::for_window(&format!("{url}{fragment}"));
    load_signed(link, window);
}

/// Only a link with a token goes to the window: a page without one asks for a password.
fn load_signed(link: Option<String>, window: &WindowHost) {
    if let Some(link) = link.filter(|l| super::browser_link::has_token(l)) {
        window.load(&link);
    }
}

/// `proven` goes to the window when the node of the page address proves that it knows the token.
fn confirm(page_url: impl FnOnce() -> Option<String>, window: &WindowHost) {
    if page_url().is_some_and(|url| super::browser_link::is_own_node(&url)) {
        window.proven();
    }
}

/// The fragment of a request line: empty for `signin`, `#<section>` for `signin #<section>`.
fn parse(line: &str) -> Option<&str> {
    let rest = line.strip_prefix("signin")?;
    if rest.is_empty() {
        return Some("");
    }
    let fragment = rest.strip_prefix(' ')?;
    is_section(fragment.strip_prefix('#')?).then_some(fragment)
}

/// 1 to 64 characters of `[A-Za-z0-9/_-]`.
fn is_section(name: &str) -> bool {
    let allowed = |b: u8| b.is_ascii_alphanumeric() || b"/_-".contains(&b);
    (1..=SECTION_MAX).contains(&name.len()) && name.bytes().all(allowed)
}

#[cfg(test)]
#[path = "window_sign_in_tests.rs"]
mod tests;
