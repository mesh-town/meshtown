//! The system calls of the hold tunnel loop on Linux: the real network, tunnel and DNS.

use std::net::IpAddr;
use std::path::Path;
use std::time::Duration;

use super::wall::HOLD_TUN;
use crate::tunnel::service::proto::{DATA, HOLD_TUN_FILE};
use crate::tunnel::service::real::settled;
use crate::tunnel::service::real::unix_files::{DNS_FILE, TUNNEL_STARTED};
use crate::tunnel::service::unix::held::{Look, Net, Seams, STOP_WAIT};
use crate::tunnel::service::unix::timed::{run_timed, Ran};
use crate::tunnel::{apps, dns, run};

/// How long the loop waits for the network or after a failed run.
const PAUSE: Duration = Duration::from_secs(1);
/// How often a live tunnel looks at the network.
const POLL: Duration = Duration::from_secs(2);
/// How long `ip` may take to list the default route.
const IP_WAIT: Duration = Duration::from_secs(2);

impl Net {
    /// The interface is a tunnel device (the hold tunnel's own, or another VPN's).
    pub(crate) fn is_tunnel(&self) -> bool {
        self.iface.starts_with("tun") || self.iface == HOLD_TUN
    }
}

/// The network now, as `ip` tells it. Blocks: callers run it off the tunnel's runtime.
fn look() -> Look {
    look_of(run_timed(
        "ip",
        &["-4", "route", "show", "default"],
        None,
        IP_WAIT,
    ))
}

/// A run of `ip` as a look. A failed or late run says nothing about the network, so it must not take a live
/// tunnel down.
fn look_of(ran: anyhow::Result<Ran>) -> Look {
    match ran {
        Ok(ran) if ran.done => parse_default(&ran.stdout).map_or(Look::Down, Look::Net),
        Ok(ran) => {
            tracing::warn!("ip failed ({:?}): {}", ran.code, ran.stderr.trim());
            Look::Silent
        }
        Err(e) => {
            tracing::warn!("cannot run ip: {e:#}");
            Look::Silent
        }
    }
}

/// The router and the interface out of the lines of `ip -4 route show default`; the first complete line wins.
pub(super) fn parse_default(text: &str) -> Option<Net> {
    text.lines().find_map(parse_line)
}

/// The word after `key` in a line of words.
fn after<'a>(words: &[&'a str], key: &str) -> Option<&'a str> {
    let at = words.iter().position(|w| *w == key)?;
    words.get(at + 1).copied()
}

fn parse_line(line: &str) -> Option<Net> {
    let words: Vec<&str> = line.split_whitespace().collect();
    if words.first() != Some(&"default") {
        return None;
    }
    let router: IpAddr = after(&words, "via")?.parse().ok()?;
    let iface = after(&words, "dev")?.to_string();
    Some(Net { iface, router })
}

impl Seams {
    pub(in crate::tunnel::service) fn system() -> Self {
        Self {
            net: Box::new(|| {
                Box::pin(async {
                    crate::node::output::spawn_blocking(look)
                        .await
                        .unwrap_or(Look::Silent)
                })
            }),
            tunnel: Box::new(|addr, apps, stop, _, tun| {
                Box::pin(run::tunnel_named(
                    addr.port(),
                    apps::live(apps),
                    stop,
                    Some(tun),
                ))
            }),
            poll: POLL,
            backup: Box::new(dns::backup),
            now: Box::new(|saved| settled(saved, dns::backup())),
            restore: Box::new(dns::restore),
            pause: PAUSE,
            stop_wait: STOP_WAIT,
            dns_file: Path::new(DATA).join(DNS_FILE),
            tun_file: Path::new(DATA).join(HOLD_TUN_FILE),
            started: &TUNNEL_STARTED,
        }
    }
}

#[cfg(test)]
#[path = "held_seams_tests.rs"]
mod tests;
