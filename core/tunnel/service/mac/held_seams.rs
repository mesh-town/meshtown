//! The system calls of the hold tunnel loop on macOS: the real network, tunnel and DNS.

use std::path::Path;
use std::time::Duration;

use super::held_net;
use crate::tunnel::service::proto::{DATA, HOLD_TUN_FILE};
use crate::tunnel::service::real::state_dns;
use crate::tunnel::service::real::unix_files::{DNS_FILE, TUNNEL_STARTED};
use crate::tunnel::service::unix::held::{Look, Seams, STOP_WAIT};
use crate::tunnel::{apps, dns, run};

/// How long the loop waits for the network or after a failed run.
const PAUSE: Duration = Duration::from_secs(1);
/// How often a live tunnel looks at the network.
const POLL: Duration = Duration::from_secs(2);

impl Seams {
    pub(in crate::tunnel::service) fn system() -> Self {
        Self {
            net: Box::new(|| {
                Box::pin(async {
                    crate::node::output::spawn_blocking(held_net::look)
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
            now: Box::new(|_| dns::backup()),
            restore: Box::new(state_dns::put_dns),
            pause: PAUSE,
            stop_wait: STOP_WAIT,
            dns_file: Path::new(DATA).join(DNS_FILE),
            tun_file: Path::new(DATA).join(HOLD_TUN_FILE),
            started: &TUNNEL_STARTED,
        }
    }
}
