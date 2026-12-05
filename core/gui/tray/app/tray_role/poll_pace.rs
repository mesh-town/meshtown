//! The poll timers. A node that was just started has no page yet: the poller asks it every `starting_interval`
//! until the first good reply, then every `poll_interval`.

use tokio::time::{interval_at, Instant, Interval, MissedTickBehavior};

use super::poll_types::PollTiming;
use super::poller_phase::Phase;

/// `true` while our own node has not given its first good reply.
pub(super) fn is_starting(phase: &Phase) -> bool {
    matches!(
        phase,
        Phase::OwnNode {
            seen_200: false,
            ..
        }
    )
}

fn make(period: std::time::Duration) -> Interval {
    let mut timer = interval_at(Instant::now() + period, period);
    timer.set_missed_tick_behavior(MissedTickBehavior::Delay);
    timer
}

/// The slow timer for a settled node and the fast timer for a starting one; only one of them runs at a time.
pub(super) struct Tickers {
    slow: Interval,
    fast: Interval,
}

impl Tickers {
    /// The first tick of each timer comes after its own period.
    pub(super) fn new(timing: PollTiming) -> Self {
        Tickers {
            slow: make(timing.poll_interval),
            fast: make(timing.starting_interval.min(timing.poll_interval)),
        }
    }

    pub(super) async fn tick(&mut self, fast: bool) {
        match fast {
            true => self.fast.tick().await,
            false => self.slow.tick().await,
        };
    }

    /// The next tick of the running timer comes right away.
    pub(super) fn reset_immediately(&mut self) {
        self.slow.reset_immediately();
        self.fast.reset_immediately();
    }

    /// The node left the starting phase: the slow timer counts a full period from now.
    pub(super) fn settle(&mut self, was_fast: bool, fast: bool) {
        if was_fast && !fast {
            self.slow.reset();
        }
    }
}
