//! The text of the periodic `hello` in the gossip topic: how to write it and how to read its author.
//!
//! What it does: builds `hello from <short id> #<n>` and takes the short id back out of such a text.
//! What it doesn't do: it neither sends nor receives — `node::event_loop` sends, `membership` receives.
//! Links: the short id is the one of `node::output::short_peer_id`.

use crate::node::output::short_peer_id;
use crate::transport::net::PeerId;

const PREFIX: &str = "hello from ";
/// Length of the short id in hex digits.
const SHORT_LEN: usize = 10;

/// The text of the `hello` number `n` of the node `id`.
pub fn hello_text(id: PeerId, n: u64) -> String {
    format!("{PREFIX}{} #{n}", short_peer_id(&id))
}

/// The short id of the author of a `hello`; `None` for any other message.
pub fn hello_author(msg: &[u8]) -> Option<String> {
    let text = std::str::from_utf8(msg).ok()?;
    let (short, number) = text.strip_prefix(PREFIX)?.split_once(" #")?;
    (is_short_id(short) && is_number(number)).then(|| short.to_string())
}

fn is_short_id(text: &str) -> bool {
    text.len() == SHORT_LEN && text.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}

fn is_number(text: &str) -> bool {
    !text.is_empty() && text.bytes().all(|b| b.is_ascii_digit())
}

#[cfg(test)]
#[path = "hello_tests.rs"]
mod tests;
