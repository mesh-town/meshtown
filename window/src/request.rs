//! Messages of the page to the window. The one message asks the tray for a new sign-in: `signin` or
//! `signin #<section>`. The window writes it to its standard output, where the tray reads it. A message of a
//! page of another origin, or of another form, goes nowhere.

use std::io::Write;

use crate::nav::Origin;

const SECTION_MAX: usize = 64;

/// Writes the message of the page at `page_url` to `out`. A closed `out` is not an error: the tray is gone.
pub fn forward(origin: Origin, page_url: &str, message: &str, out: &mut impl Write) {
    if !origin.allows(page_url) || !is_request(message) {
        return;
    }
    // No panic on a closed pipe: the release build aborts on a panic.
    let _ = writeln!(out, "{message}").and_then(|()| out.flush());
}

/// `signin`, or `signin #<section>` with 1 to 64 characters of `[A-Za-z0-9/_-]`.
fn is_request(message: &str) -> bool {
    let Some(rest) = message.strip_prefix("signin") else {
        return false;
    };
    rest.is_empty() || rest.strip_prefix(" #").is_some_and(is_section)
}

fn is_section(name: &str) -> bool {
    let allowed = |b: u8| b.is_ascii_alphanumeric() || b"/_-".contains(&b);
    (1..=SECTION_MAX).contains(&name.len()) && name.bytes().all(allowed)
}

#[cfg(test)]
#[path = "request_tests.rs"]
mod tests;
