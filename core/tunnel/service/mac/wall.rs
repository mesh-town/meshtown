//! The protection of the VPN apps' traffic on macOS: while the tunnel is down and the record stands, nothing
//! leaves the machine except to the local networks and for name and address lookup. The rules live in an anchor
//! of the packet filter (`pf`). The `Pf` trait wraps the system calls, so tests can replace them.

use std::net::IpAddr;
use std::sync::Mutex;

use crate::tunnel::service::fence::local_networks;
use crate::tunnel::service::hold::Hold;

#[path = "wall_dns.rs"]
mod dns;
#[path = "wall_sys.rs"]
mod sys;
#[path = "wall_warn.rs"]
mod warn;
#[path = "wall_watch.rs"]
mod watch;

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
    /// Whether the filter still holds the reference `token` (`pfctl -s References`); an error when it cannot be asked.
    fn holds(&self, token: &str) -> anyhow::Result<bool>;
    /// The token kept from a run of the service that died before it gave it back.
    fn saved_token(&self) -> Option<String>;
    /// The names of the network interfaces that exist now; an error when the system cannot list them.
    fn interfaces(&self) -> anyhow::Result<Vec<String>>;
    /// The DNS servers the system uses now; an error when they cannot be read.
    fn resolvers(&self) -> anyhow::Result<Vec<IpAddr>>;
    /// Keeps the token (or, with none, forgets it) so that the next run of the service can give it back.
    fn save_token(&self, token: Option<&str>) -> anyhow::Result<()>;
}

/// What runs the hold tunnel: it lets the programs that are not on the list out while the wall stands.
pub(super) trait Held {
    /// Starts the hold tunnel on the device `tun` for the list of `hold` (the same list while it runs: nothing).
    fn start(&self, hold: &Hold, tun: &str);
    /// Stops the hold tunnel and waits for it to leave; an error means it still runs.
    fn stop(&self) -> anyhow::Result<()>;
}

/// The text of the anchor. Every permit is `quick`, or the last block would outweigh it. Every permit that can
/// carry TCP flags says `flags any`: the default (`flags S/SA`) lets only the opening SYN through, so the
/// SYN-ACK answering an incoming connection and the packets of connections opened before would hit the block.
/// UDP permits take no flags (`pf` accepts them for TCP only).
/// With a list of chosen programs the hold tunnel's device and the service's own sockets (root) pass too:
/// the programs off the list leave through the tunnel, the listed ones are caught by the last block.
/// The packet filter of macOS has no interface groups: `on utun` matches only a device named so, hence `tun`.
/// Name lookups (port 53) leave only to the servers `dns`; with none (`None`: they are unknown) to any address.
pub(super) fn rules(hold: &Hold, tun: &str, dns: Option<&[IpAddr]>) -> String {
    let mut lines = vec!["pass out quick on lo0 all flags any".to_string()];
    for (addr, len) in local_networks() {
        let family = if addr.is_ipv4() { "inet" } else { "inet6" };
        lines.push(format!("pass out quick {family} to {addr}/{len} flags any"));
    }
    lines.extend(dns_lines(dns));
    lines.push("pass out quick proto udp from any port 67:68 to any port 67:68".to_string());
    if !hold.apps.is_empty() {
        lines.push(format!("pass out quick on {tun} all flags any"));
        lines.push("pass out quick proto tcp all user root flags any".to_string());
        lines.push("pass out quick proto udp all user root".to_string());
    }
    lines.push("block drop out quick all".to_string());
    lines.join("\n") + "\n"
}

/// The permits for name lookups: two lines (TCP and UDP) per server, or for any address when they are unknown.
fn dns_lines(dns: Option<&[IpAddr]>) -> Vec<String> {
    let to = |target: String| {
        [
            format!("pass out quick proto tcp to {target} port 53 flags any"),
            format!("pass out quick proto udp to {target} port 53"),
        ]
    };
    match dns {
        None => to("any".to_string()).to_vec(),
        Some(servers) => servers.iter().flat_map(|ip| to(ip.to_string())).collect(),
    }
}

/// The first device name `utunN` (N from 10 up, clear of the ones the system and the VPN apps take first)
/// that is not among the interfaces `taken`.
pub(super) fn free_utun(taken: &[String]) -> String {
    (10..)
        .map(|n| format!("utun{n}"))
        .find(|name| !taken.contains(name))
        .unwrap_or_default()
}

const ANCHOR_LINE: &str = "anchor \"com.apple/*\"";

/// Whether a line of the main set starts with our anchor (`scrub-anchor` with the same path does not count).
fn evaluates_anchor(main: &str) -> bool {
    main.lines()
        .any(|l| l.trim_start().starts_with(ANCHOR_LINE))
}

/// Makes sure the main rule set evaluates our anchor. An empty main set (nothing loaded since boot) is
/// replaced by the system file; an unknown set without the anchor is left alone and the protection is
/// refused, as it is when the anchor is still missing (the rules would not apply).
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
    /// The device of the hold tunnel while it runs: the rules and the tunnel must agree on it.
    tun: Mutex<Option<String>>,
    /// What the anchor was last loaded for while the wall stands: the list, the device and the loaded text.
    last: Mutex<Option<Loaded>>,
    /// Paces the warning about a failed look.
    warned: Mutex<warn::Warn>,
}

/// The list, the device of the hold tunnel and the text of the anchor as loaded.
type Loaded = (Hold, String, String);

impl<P: Pf + Held> Wall<P> {
    pub(super) const fn new(pf: P) -> Self {
        Self {
            pf,
            token: Mutex::new(None),
            tun: Mutex::new(None),
            last: Mutex::new(None),
            warned: Mutex::new(warn::Warn::new()),
        }
    }

    /// The token of this run, or else the one a dead run left in the file.
    fn token_or_saved(&self, token: &mut Option<String>) {
        if token.is_none() {
            *token = self.pf.saved_token();
        }
    }

    /// The device name of the hold tunnel: the one it already runs on, else the first free one.
    /// A failed listing is an error and is not remembered: a name picked blind could be a taken one.
    fn tun_name(&self) -> anyhow::Result<String> {
        let mut tun = self.tun.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(name) = tun.as_ref() {
            return Ok(name.clone());
        }
        let name = free_utun(&self.pf.interfaces()?);
        *tun = Some(name.clone());
        Ok(name)
    }

    fn forget_tun(&self) {
        *self.tun.lock().unwrap_or_else(|e| e.into_inner()) = None;
    }

    pub(super) fn close(&self, hold: &Hold) -> anyhow::Result<()> {
        // Asked without a lock, as the look does.
        let dns = self.pf.resolvers().ok();
        let mut token = self.token.lock().unwrap_or_else(|e| e.into_inner());
        ensure_anchor_evaluated(&self.pf)?;
        let tun = self.tun_name()?;
        let text = rules(hold, &tun, dns.as_deref());
        self.load_text(&text, dns.is_some())?;
        self.take_filter(&mut token)?;
        *self.last.lock().unwrap_or_else(|e| e.into_inner()) =
            Some((hold.clone(), tun.clone(), text));
        if !hold.apps.is_empty() {
            Held::start(&self.pf, hold, &tun);
            return Ok(());
        }
        // The wall for all programs blocks the hold tunnel's way out; a failed stop is the next start's to report.
        match Held::stop(&self.pf) {
            Ok(()) => self.forget_tun(),
            Err(e) => tracing::warn!("cannot stop the hold tunnel: {e:#}"),
        }
        Ok(())
    }

    /// Loads the anchor text; `known` says whether it names the DNS servers (else it lets port 53 out anywhere).
    fn load_text(&self, text: &str, known: bool) -> anyhow::Result<()> {
        if !known {
            tracing::warn!(
                "cannot read the DNS servers of the system; name lookups may go to any address"
            );
        }
        self.pf.load(text)
    }

    /// Makes `token` one the filter holds: a token from the file is adopted only while the filter still holds it
    /// (after a reboot it is void), else the filter is turned on and the new token kept.
    fn take_filter(&self, token: &mut Option<String>) -> anyhow::Result<()> {
        if let (None, Some(saved)) = (token.as_ref(), self.pf.saved_token()) {
            if self.pf.holds(&saved)? {
                *token = Some(saved);
            }
        }
        if token.is_none() {
            let taken = self.pf.enable()?;
            if let Err(e) = self.pf.save_token(Some(&taken)) {
                tracing::warn!("cannot keep the pf token: {e:#}");
            }
            *token = Some(taken);
        }
        Ok(())
    }

    pub(super) fn open(&self) -> anyhow::Result<()> {
        let mut token = self.token.lock().unwrap_or_else(|e| e.into_inner());
        Held::stop(&self.pf)?;
        self.forget_tun();
        *self.last.lock().unwrap_or_else(|e| e.into_inner()) = None;
        let from_memory = token.is_some();
        self.token_or_saved(&mut token);
        let flushed = self.pf.flush();
        let released = token
            .take()
            .map_or(Ok(()), |t| self.give_back(&t, from_memory));
        flushed.and(released)
    }

    /// A saved token the filter does not know is nothing to give back; only the file goes.
    fn give_back(&self, token: &str, from_memory: bool) -> anyhow::Result<()> {
        if from_memory {
            return self.release_and_forget(token);
        }
        match self.pf.holds(token) {
            Ok(false) => self.pf.save_token(None),
            Ok(true) => self.release_and_forget(token),
            Err(e) => {
                tracing::warn!("cannot ask the packet filter about the token: {e:#}");
                self.release_and_forget(token)
            }
        }
    }

    /// The file goes whether or not the release worked: a token the filter does not know must not block every later try.
    fn release_and_forget(&self, token: &str) -> anyhow::Result<()> {
        let released = self.pf.release(token);
        let forgotten = self.pf.save_token(None);
        released.and(forgotten)
    }
}

impl Held for sys::SysPf {
    fn start(&self, hold: &Hold, tun: &str) {
        blocking(|| super::held::start(hold, tun));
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
    WALL.close(hold)?;
    watch::start_ticker();
    Ok(())
}

pub(crate) fn open() -> anyhow::Result<()> {
    WALL.open()
}

#[cfg(test)]
#[path = "wall_tests.rs"]
mod tests;
