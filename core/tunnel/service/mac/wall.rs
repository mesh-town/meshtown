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
    /// Replaces the rules of the anchor with `rules`.
    fn load(&self, rules: &str) -> anyhow::Result<()>;
    /// Turns the filter on; returns the token that gives the reference back.
    fn enable(&self) -> anyhow::Result<String>;
    /// Empties the anchor.
    fn flush(&self) -> anyhow::Result<()>;
    /// Gives the reference taken by `enable` back.
    fn release(&self, token: &str) -> anyhow::Result<()>;
}

/// The text of the anchor. Every permit is `quick`, or the last block would outweigh it.
/// Programs chosen or not (answer (a) of the open question), the whole way out is closed.
pub(super) fn rules(_hold: &Hold) -> String {
    let mut lines = vec!["pass out quick on lo0 all".to_string()];
    for (addr, len) in local_networks() {
        let family = if addr.is_ipv4() { "inet" } else { "inet6" };
        lines.push(format!("pass out quick {family} to {addr}/{len}"));
    }
    lines.push("pass out quick proto { udp tcp } to any port 53".to_string());
    lines.push("pass out quick proto udp from any port 67:68 to any port 67:68".to_string());
    lines.push("block drop out quick all".to_string());
    lines.join("\n") + "\n"
}

/// The protection over a filter; `token` is the reference `enable` gave, kept while the protection stands.
pub(super) struct Wall<P: Pf> {
    pf: P,
    token: Mutex<Option<String>>,
}

impl<P: Pf> Wall<P> {
    pub(super) const fn new(pf: P) -> Self {
        Self {
            pf,
            token: Mutex::new(None),
        }
    }

    pub(super) fn close(&self, hold: &Hold) -> anyhow::Result<()> {
        let mut token = self.token.lock().unwrap_or_else(|e| e.into_inner());
        self.pf.load(&rules(hold))?;
        if token.is_none() {
            *token = Some(self.pf.enable()?);
        }
        Ok(())
    }

    pub(super) fn open(&self) -> anyhow::Result<()> {
        let mut token = self.token.lock().unwrap_or_else(|e| e.into_inner());
        let flushed = self.pf.flush();
        let released = token.take().map_or(Ok(()), |t| self.pf.release(&t));
        flushed.and(released)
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
