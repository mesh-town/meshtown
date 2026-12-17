//! Replay protection: time window and salt memory.

use std::collections::{HashSet, VecDeque};

use super::cipher::SALT_LEN;

/// Largest allowed difference between message time and local time, in seconds.
pub const MAX_TIME_DIFF: u64 = 30;
/// How long a salt stays in memory, in seconds: the whole time window of `time_ok`,
/// that is 2 x MAX_TIME_DIFF, edge included.
pub const SALT_KEEP: u64 = 60;

/// True when the message time is within 30 seconds of `now`.
pub fn time_ok(timestamp: u64, now: u64) -> bool {
    timestamp.abs_diff(now) <= MAX_TIME_DIFF
}

/// Salts seen in the last 60 seconds (edge included). No false positives.
#[derive(Debug, Default)]
pub struct SaltCache {
    order: VecDeque<(u64, [u8; SALT_LEN])>,
    seen: HashSet<[u8; SALT_LEN]>,
}

impl SaltCache {
    pub fn new() -> SaltCache {
        SaltCache::default()
    }

    /// Store the salt. Returns `false` when the salt is already known.
    pub fn insert(&mut self, salt: [u8; SALT_LEN], now: u64) -> bool {
        self.purge(now);
        if !self.seen.insert(salt) {
            return false;
        }
        self.order.push_back((now, salt));
        true
    }

    fn purge(&mut self, now: u64) {
        while let Some(&(time, salt)) = self.order.front() {
            if now.saturating_sub(time) <= SALT_KEEP {
                return;
            }
            self.order.pop_front();
            self.seen.remove(&salt);
        }
    }
}

#[cfg(test)]
#[path = "replay_tests.rs"]
mod tests;
