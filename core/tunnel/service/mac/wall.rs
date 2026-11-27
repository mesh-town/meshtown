//! The protection of the VPN apps' traffic on macOS: while the tunnel is down and the record stands, nothing
//! leaves the machine except to the local networks and for name and address lookup. The rules live in an anchor
//! of the packet filter (`pf`); the system calls sit behind the `Pf` seam.

use std::sync::Mutex;

use crate::tunnel::service::fence::local_networks;
use crate::tunnel::service::hold::Hold;

#[path = "wall_sys.rs"]
mod sys;

/// What the packet filter is asked to do.
pub(super) trait Pf {
    /// The main rule set as the filter evaluates it (`pfctl -s rules`).
    fn main_rules(&self) -> anyhow::Result<String>;
    /// Loads the main rule set from the system file again.
    fn load_main(&self) -> anyhow::Result<()>;
    /// Replaces the rules of the anchor with `rules`.
    fn load(&self, rules: &str) -> anyhow::Result<()>;
    /// Turns the filter on; returns the token that gives the reference back.
    fn enable(&self) -> anyhow::Result<String>;
    /// Empties the anchor.
    fn flush(&self) -> anyhow::Result<()>;
    /// Gives the reference taken by `enable` back.
    fn release(&self, token: &str) -> anyhow::Result<()>;
}

/// What runs the hold tunnel: it lets the programs that are not on the list out while the wall stands.
pub(super) trait Held {
    /// Starts the hold tunnel for the list of `hold` (the same list while it runs: nothing).
    fn start(&self, hold: &Hold);
    /// Stops the hold tunnel and waits for it to leave; an error means it still runs.
    fn stop(&self) -> anyhow::Result<()>;
}

/// The text of the anchor. Every permit is `quick`, or the last block would outweigh it.
/// With a list of chosen programs the hold tunnel's device and the service's own sockets (root) pass too:
/// the programs off the list leave through the tunnel, the listed ones are caught by the last block.
pub(super) fn rules(hold: &Hold) -> String {
    let mut lines = vec!["pass out quick on lo0 all".to_string()];
    for (addr, len) in local_networks() {
        let family = if addr.is_ipv4() { "inet" } else { "inet6" };
        lines.push(format!("pass out quick {family} to {addr}/{len}"));
    }
    lines.push("pass out quick proto { udp tcp } to any port 53".to_string());
    lines.push("pass out quick proto udp from any port 67:68 to any port 67:68".to_string());
    if !hold.apps.is_empty() {
        lines.push("pass out quick on utun all".to_string());
        lines.push("pass out quick proto { tcp udp } all user root".to_string());
    }
    lines.push("block drop out quick all".to_string());
    lines.join("\n") + "\n"
}

const ANCHOR_LINE: &str = "anchor \"com.apple/*\"";

/// Whether a line of the main set starts with our anchor (`scrub-anchor` with the same path does not count).
fn evaluates_anchor(main: &str) -> bool {
    main.lines()
        .any(|l| l.trim_start().starts_with(ANCHOR_LINE))
}

/// Makes sure the main rule set evaluates our anchor. An empty main set (nothing loaded since boot) is
/// replaced by the system file; a foreign set without the anchor is left alone and the protection is
/// refused, as it is when the anchor is still missing (it would stand on paper only).
fn ensure_anchor_evaluated<P: Pf>(pf: &P) -> anyhow::Result<()> {
    let main = pf.main_rules()?;
    if evaluates_anchor(&main) {
        return Ok(());
    }
    anyhow::ensure!(
        main.trim().is_empty(),
        "the packet filter runs another rule set that does not evaluate the anchor com.apple/*, so the protection cannot work"
    );
    pf.load_main()?;
    anyhow::ensure!(
        evaluates_anchor(&pf.main_rules()?),
        "the packet filter's main rules do not evaluate the anchor com.apple/*, so the protection cannot work"
    );
    Ok(())
}

/// The protection over a filter; `token` is the reference `enable` gave, kept while the protection stands.
pub(super) struct Wall<P: Pf + Held> {
    pf: P,
    token: Mutex<Option<String>>,
}

impl<P: Pf + Held> Wall<P> {
    pub(super) const fn new(pf: P) -> Self {
        Self {
            pf,
            token: Mutex::new(None),
        }
    }

    pub(super) fn close(&self, hold: &Hold) -> anyhow::Result<()> {
        let mut token = self.token.lock().unwrap_or_else(|e| e.into_inner());
        ensure_anchor_evaluated(&self.pf)?;
        self.pf.load(&rules(hold))?;
        if token.is_none() {
            *token = Some(self.pf.enable()?);
        }
        if !hold.apps.is_empty() {
            Held::start(&self.pf, hold);
            return Ok(());
        }
        // The wall for all programs blocks the hold tunnel's way out; a failed stop is the next start's to report.
        if let Err(e) = Held::stop(&self.pf) {
            tracing::warn!("cannot stop the hold tunnel: {e:#}");
        }
        Ok(())
    }

    pub(super) fn open(&self) -> anyhow::Result<()> {
        let mut token = self.token.lock().unwrap_or_else(|e| e.into_inner());
        Held::stop(&self.pf)?;
        let flushed = self.pf.flush();
        let released = token.take().map_or(Ok(()), |t| self.pf.release(&t));
        flushed.and(released)
    }
}

impl Held for sys::SysPf {
    fn start(&self, hold: &Hold) {
        blocking(|| super::held::start(hold));
    }

    fn stop(&self) -> anyhow::Result<()> {
        blocking(super::held::stop)
    }
}

/// Runs `f`, which may wait for a thread, without holding up the other tasks of a multi-thread runtime.
fn blocking<T>(f: impl FnOnce() -> T) -> T {
    use tokio::runtime::{Handle, RuntimeFlavor};
    match Handle::try_current().map(|h| h.runtime_flavor()) {
        Ok(RuntimeFlavor::MultiThread) => tokio::task::block_in_place(f),
        _ => f(),
    }
}

static WALL: Wall<sys::SysPf> = Wall::new(sys::SysPf);

pub(crate) fn close(hold: &Hold) -> anyhow::Result<()> {
    WALL.close(hold)
}

pub(crate) fn open() -> anyhow::Result<()> {
    WALL.open()
}

#[cfg(test)]
#[path = "wall_tests.rs"]
mod tests;
