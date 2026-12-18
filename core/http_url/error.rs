//! The error of the URL front end: why an address was refused.

/// Why an address was refused. The text is for logs; callers show their own messages.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct UrlError(pub(super) &'static str);

impl std::fmt::Display for UrlError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.0)
    }
}

impl std::error::Error for UrlError {}
