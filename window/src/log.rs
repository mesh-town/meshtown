//! Journal lines on the standard error stream. An address enters the journal only without its query and
//! fragment: the query carries the session token.

/// The address without query and fragment.
pub fn redact(url: &str) -> String {
    let end = url.find(['?', '#']).unwrap_or(url.len());
    url[..end].to_string()
}

/// Writes one journal line.
pub fn line(text: &str) {
    use std::io::Write as _;
    // A closed stderr must not panic: the release build aborts on a panic.
    let _ = writeln!(std::io::stderr().lock(), "meshtown-window: {text}");
}

/// Writes one journal line about an address, without the query.
pub fn about_url(text: &str, url: &str) {
    line(&url_line(text, url));
}

/// The journal text about an address, without the query and fragment.
pub fn url_line(text: &str, url: &str) -> String {
    format!("{text}: {}", redact(url))
}

#[cfg(test)]
#[path = "log_tests.rs"]
mod tests;
