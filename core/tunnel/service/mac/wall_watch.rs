//! The upkeep of the protection while it stands: the DNS servers of the system change with the network, and
//! another program may turn the packet filter off. A timer looks at both and puts the anchor and the filter right.

use std::sync::Once;
use std::time::{Duration, Instant};

use super::{ensure_anchor_evaluated, rules, Held, Loaded, Pf, Wall, WALL};

/// How often the protection looks at the system.
const REFRESH: Duration = Duration::from_secs(2);

static TICKER: Once = Once::new();

/// Starts the one thread of the process that calls `refresh` for good; later calls do nothing.
pub(super) fn start_ticker() {
    TICKER.call_once(|| {
        std::thread::spawn(|| loop {
            std::thread::sleep(REFRESH);
            WALL.refresh();
        });
    });
}

impl<P: Pf + Held> Wall<P> {
    /// One look: while the wall stands, a filter that lost our token is turned on again, and an anchor whose
    /// text no longer fits the DNS servers of the system is loaded anew. A failure is reported; the next look retries.
    pub(super) fn refresh(&self) {
        match self.standing() {
            Some(loaded) => self.report(self.refresh_from(loaded)),
            // The wall is open: the next term of the wall starts with a fresh warning.
            None => self
                .warned
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .reset(),
        }
    }

    /// Warns of a failed look: at once for a new text, then at most once a minute for the same text.
    fn report(&self, result: anyhow::Result<()>) {
        let mut warned = self.warned.lock().unwrap_or_else(|e| e.into_inner());
        match result {
            Ok(()) => warned.reset(),
            Err(e) => {
                let text = format!("cannot refresh the protection: {e:#}");
                if warned.pass(&text, Instant::now()) {
                    tracing::warn!("{text}");
                }
            }
        }
    }

    /// What the anchor was loaded for; none while the wall is open.
    pub(super) fn standing(&self) -> Option<Loaded> {
        let token = self.token.lock().unwrap_or_else(|e| e.into_inner());
        if token.is_none() {
            return None;
        }
        self.last.lock().unwrap_or_else(|e| e.into_inner()).clone()
    }

    pub(super) fn refresh_from(&self, seen: Loaded) -> anyhow::Result<()> {
        // Asked without a lock: a `scutil` that hangs must not hold up `close` or `open`.
        let dns = self.pf.resolvers().ok();
        let (hold, tun, old) = &seen;
        let text = rules(hold, tun, dns.as_deref());
        let mut token = self.token.lock().unwrap_or_else(|e| e.into_inner());
        let mut last = self.last.lock().unwrap_or_else(|e| e.into_inner());
        // A `close` or `open` in the meantime makes this look stale: the next one starts afresh.
        if token.is_none() || last.as_ref() != Some(&seen) {
            return Ok(());
        }
        let Some(t) = token.clone() else {
            return Ok(());
        };
        let held = self.pf.holds(&t);
        if matches!(held, Ok(true)) && text != *old {
            self.load_text(&text, dns.is_some())?;
        }
        let mut answer = Ok(());
        if !matches!(held, Ok(true)) {
            let unanswered = held.is_err();
            *token = Some(self.rearm(&text, dns.is_some(), unanswered.then_some(t.as_str()))?);
            answer = no_answer(held);
        }
        *last = Some((hold.clone(), tun.clone(), text));
        answer
    }

    /// The filter lost our token: the anchor is checked and loaded, the filter turned on, the new token kept.
    /// A filter that gave no answer counts as one that lost it; `take_filter` gives the old token back.
    /// `unasked` is the token of memory when the filter could not be asked about it: it may still be held,
    /// so it is given back once, unless `take_filter` gives it back as the token of the file.
    fn rearm(&self, text: &str, known: bool, unasked: Option<&str>) -> anyhow::Result<String> {
        ensure_anchor_evaluated(&self.pf)?;
        self.load_text(text, known)?;
        let in_file = self.pf.saved_token();
        let mut fresh = None;
        self.take_filter(&mut fresh)?;
        let fresh = fresh.ok_or_else(|| anyhow::anyhow!("no token for the packet filter"))?;
        if let Some(old) = unasked.filter(|o| *o != fresh && in_file.as_deref() != Some(*o)) {
            let _ = self.pf.release(old);
        }
        Ok(fresh)
    }
}

/// What the look reports after it turned the filter on again: nothing for a lost token (a note is written),
/// an error for a filter that gave no answer, so that the caller's pacing decides when to warn.
fn no_answer(held: anyhow::Result<bool>) -> anyhow::Result<()> {
    match held {
        Ok(_) => {
            tracing::warn!("the packet filter was turned off; turning it on again");
            Ok(())
        }
        Err(e) => Err(
            e.context("the packet filter gave no answer about the token; it was turned on again")
        ),
    }
}
