//! Browser probe marks: a request to `http://meshtown/_probe/<id>` proves that a browser reached the node through its proxy.

use std::collections::VecDeque;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// The most marks kept; a new mark over the limit drops the oldest.
pub(crate) const MAX_MARKS: usize = 64;
/// How long a mark stays.
pub(crate) const MARK_TTL: Duration = Duration::from_secs(120);

const PATH_PREFIX: &str = "/_probe/";
const ID_LEN: usize = 32;

/// The marks the proxy has seen; clones share the same list.
#[derive(Clone, Default)]
pub struct ProbeBoard(Arc<Mutex<VecDeque<(String, Instant)>>>);

impl ProbeBoard {
    pub(crate) fn note(&self, id: &str) {
        self.note_at(id, Instant::now());
    }

    /// True if the mark was noted and is not older than the time to live.
    pub fn seen(&self, id: &str) -> bool {
        self.seen_at(id, Instant::now())
    }

    pub(crate) fn note_at(&self, id: &str, now: Instant) {
        let mut marks = self.0.lock().unwrap_or_else(|e| e.into_inner());
        marks.retain(|(known, at)| known != id && fresh(*at, now));
        marks.push_back((id.to_string(), now));
        while marks.len() > MAX_MARKS {
            marks.pop_front();
        }
    }

    pub(crate) fn seen_at(&self, id: &str, now: Instant) -> bool {
        let marks = self.0.lock().unwrap_or_else(|e| e.into_inner());
        marks
            .iter()
            .any(|(known, at)| known == id && fresh(*at, now))
    }
}

fn fresh(at: Instant, now: Instant) -> bool {
    now.saturating_duration_since(at) < MARK_TTL
}

/// True for a mark id: exactly 32 lower-case hex characters.
pub(crate) fn is_probe_id(id: &str) -> bool {
    id.len() == ID_LEN && id.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}

/// The id in the first line of a request head: only `GET /_probe/<id> HTTP/1.x`.
pub(crate) fn probe_id_of(head: &[u8]) -> Option<&str> {
    let end = head.windows(2).position(|w| w == b"\r\n")?;
    let line = std::str::from_utf8(&head[..end]).ok()?;
    let mut parts = line.split(' ');
    let (method, target, version) = (parts.next()?, parts.next()?, parts.next()?);
    if parts.next().is_some() || method != "GET" || !version.starts_with("HTTP/1.") {
        return None;
    }
    let id = target.strip_prefix(PATH_PREFIX)?;
    is_probe_id(id).then_some(id)
}

#[cfg(test)]
#[path = "probe_tests.rs"]
mod tests;
