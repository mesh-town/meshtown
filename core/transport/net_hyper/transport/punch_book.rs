//! Which peers may get a hole punch of this node now. A punch that finds no path sends many packets, so only one
//! runs for a peer at a time, and a long failure pauses the next one. A peer whose direct path worked is not
//! limited. The book is small and has one lock that is never held across an await.

use crate::transport::net::id::PeerId;
use crate::transport::net_hyper::book_cap::make_room;
use std::collections::HashMap;
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;
use tokio::sync::watch;
use tokio::time::Instant;
use townjump_dht::RelayPath;

/// A punch that held its place this long found no path.
const LONG_PUNCH: Duration = Duration::from_secs(20);
/// The first pause after a long punch. Each next pause is twice as long.
const FIRST_PAUSE: Duration = Duration::from_secs(60);
const MAX_PAUSE: Duration = Duration::from_secs(600);

#[derive(Clone, Copy)]
enum State {
    /// No direct path is proven.
    Unknown,
    /// A direct path worked at this moment.
    Works(Instant),
    /// No punch until this moment.
    Paused(Instant),
}

struct Entry {
    state: State,
    /// How long the next pause lasts.
    pause: Duration,
    /// The number of the ticket that has the place.
    holder: Option<u64>,
    /// The number of the first ticket. Older tickets belong to an entry that is gone.
    born: u64,
    touched: u64,
}

impl Entry {
    fn new(born: u64) -> Self {
        Entry {
            state: State::Unknown,
            pause: FIRST_PAUSE,
            holder: None,
            born,
            touched: born,
        }
    }

    fn may_punch(&self, now: Instant) -> bool {
        match self.state {
            State::Works(_) => true,
            State::Paused(until) if now < until => false,
            State::Unknown | State::Paused(_) => self.holder.is_none(),
        }
    }

    /// Judges a punch that started at `since` and ended at `now`. A punch that ends during a pause started
    /// before it: it is a part of the same failure.
    fn judge(&mut self, since: Instant, now: Instant) {
        let proven = matches!(self.state, State::Works(at) if at >= since);
        let paused = matches!(self.state, State::Paused(until) if now < until);
        if proven || paused || now.saturating_duration_since(since) < LONG_PUNCH {
            return;
        }
        self.state = State::Paused(now + self.pause);
        self.pause = (self.pause * 2).min(MAX_PAUSE);
    }
}

#[derive(Default)]
struct Peers {
    entries: HashMap<PeerId, Entry>,
    /// The last number given to a ticket. It never goes back.
    clock: u64,
}

impl Peers {
    /// Gives the place of `to` to a new ticket and returns its number.
    fn take(&mut self, to: PeerId, now: Instant) -> Option<u64> {
        make_room(&mut self.entries, to, |e| e.touched);
        self.clock += 1;
        let number = self.clock;
        let entry = self.entries.entry(to).or_insert_with(|| Entry::new(number));
        entry.touched = number;
        if !entry.may_punch(now) {
            return None;
        }
        entry.holder = Some(number);
        Some(number)
    }
}

/// The memory of hole punches, one record for each peer.
#[derive(Default)]
pub(crate) struct PunchBook {
    peers: Mutex<Peers>,
}

/// The right to run one punch. The drop of the ticket ends the punch.
pub(crate) struct Ticket {
    book: Arc<PunchBook>,
    to: PeerId,
    number: u64,
    since: Instant,
}

impl Drop for Ticket {
    fn drop(&mut self) {
        self.book.ended(self, Instant::now());
    }
}

impl PunchBook {
    fn lock(&self) -> MutexGuard<'_, Peers> {
        self.peers.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// A ticket for a punch to `to`, or `None` if the punch must not run. `random`: a NAT of one side is known
    /// to be random. An idle node does not punch such a NAT.
    pub(crate) fn ask(
        self: &Arc<Self>,
        to: PeerId,
        random: bool,
        idle: bool,
        now: Instant,
    ) -> Option<Ticket> {
        if idle && random {
            return None;
        }
        let number = self.lock().take(to, now)?;
        Some(Ticket {
            book: self.clone(),
            to,
            number,
            since: now,
        })
    }

    fn ended(&self, ticket: &Ticket, now: Instant) {
        let mut peers = self.lock();
        let entry = peers.entries.get_mut(&ticket.to);
        let Some(entry) = entry.filter(|e| e.born <= ticket.number) else {
            return;
        };
        entry.holder = entry.holder.filter(|n| *n != ticket.number);
        entry.judge(ticket.since, now);
    }

    /// A direct path to `to` worked. It matters only for a peer that the book knows.
    pub(crate) fn direct(&self, to: PeerId, now: Instant) {
        if let Some(entry) = self.lock().entries.get_mut(&to) {
            entry.state = State::Works(now);
            entry.pause = FIRST_PAUSE;
        }
    }

    /// Notes the path of a new session: a direct one now, a relayed one when it moves off the relay.
    pub(crate) fn note_path(
        self: &Arc<Self>,
        to: PeerId,
        path: Option<watch::Receiver<RelayPath>>,
    ) {
        let Some(mut path) = path else {
            return self.direct(to, Instant::now());
        };
        let book = self.clone();
        crate::node::output::spawn(async move {
            // An error means that the stream closed on the relay.
            if path.wait_for(|p| *p == RelayPath::Direct).await.is_err() {
                return;
            }
            book.direct(to, Instant::now());
        });
    }

    /// The relay did not carry a dial to `to`: the punch is then the only path, so the pause ends.
    pub(crate) fn relay_failed(&self, to: PeerId) {
        if let Some(entry) = self.lock().entries.get_mut(&to) {
            entry.state = match entry.state {
                State::Paused(_) => State::Unknown,
                state => state,
            };
        }
    }

    /// The network changed: all that the book knows is old.
    pub(crate) fn forget_all(&self) {
        self.lock().entries.clear();
    }
}

#[cfg(test)]
impl PunchBook {
    /// Leaves `to` in the pause that a long punch starts.
    pub(crate) fn pause_for_tests(self: &Arc<Self>, to: PeerId) {
        let ticket = self.ask(to, false, false, Instant::now() - LONG_PUNCH);
        assert!(ticket.is_some(), "the place was not free");
    }

    /// Whether a punch to `to` can start now. A free place stays free.
    pub(crate) fn is_free_for_tests(self: &Arc<Self>, to: PeerId) -> bool {
        self.ask(to, false, false, Instant::now()).is_some()
    }
}

#[cfg(test)]
#[path = "punch_book_tests.rs"]
mod tests;
