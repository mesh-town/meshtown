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
        if let Some(loaded) = self.standing() {
            self.report(self.refresh_from(loaded));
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
        let held = match token.as_deref() {
            Some(t) => self.pf.holds(t)?,
            None => false,
        };
        if !held {
            *token = Some(self.rearm(&text, dns.is_some())?);
        } else if text != *old {
            self.load_text(&text, dns.is_some())?;
        }
        *last = Some((hold.clone(), tun.clone(), text));
        Ok(())
    }

    /// The filter lost our token: the anchor is checked and loaded, the filter turned on, the new token kept.
    fn rearm(&self, text: &str, known: bool) -> anyhow::Result<String> {
        ensure_anchor_evaluated(&self.pf)?;
        self.load_text(text, known)?;
        let mut fresh = None;
        self.take_filter(&mut fresh)?;
        tracing::warn!("the packet filter was turned off; turning it on again");
        fresh.ok_or_else(|| anyhow::anyhow!("no token for the packet filter"))
    }
}
