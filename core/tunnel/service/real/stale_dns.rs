//! macOS: the put-back of a DNS file left by a service that died, retried in the background.

use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use super::macos::{erase_mark, DNS_FILE, TUNNEL_STARTED};
use super::state_dns;
use crate::tunnel::dns;
use crate::tunnel::service::proto::{DATA, HOLD_TUN_FILE};
use crate::tunnel::state::DnsBackup;

/// How often and for how long a stale DNS file is put back.
struct Retry {
    tries: u32,
    pause: Duration,
}

const STALE_RETRY: Retry = Retry {
    tries: 30,
    pause: Duration::from_secs(2),
};

/// At the start of the service: a DNS file left by a service that died is put back in the background, every
/// two seconds for a minute (the network may not be up yet after a reboot), and removed.
pub(crate) fn restore_stale_dns() {
    erase_mark(&Path::new(DATA).join(HOLD_TUN_FILE));
    let spawned = std::thread::Builder::new()
        .name("stale-dns".into())
        .spawn(|| {
            let dir = Path::new(DATA);
            let stale = || restore_stale_in(dir, dns::restore, STALE_RETRY, &TUNNEL_STARTED);
            state_dns::stale_start(
                dir.join(DNS_FILE).exists(),
                &TUNNEL_STARTED,
                state_dns::heal,
                stale,
            )
        });
    if let Err(e) = spawned {
        tracing::warn!("cannot start the DNS restore: {e}");
    }
}

/// The file `dns` of `dir`, if there: `put` it back until it works or `retry` runs out, then remove it. A file
/// that changed meanwhile, or a tunnel that started (`started`), takes it over: it is left alone.
fn restore_stale_in(
    dir: &Path,
    mut put: impl FnMut(&DnsBackup) -> std::io::Result<()>,
    retry: Retry,
    started: &AtomicBool,
) {
    let path = dir.join(DNS_FILE);
    let Ok(text) = std::fs::read_to_string(&path) else {
        return;
    };
    let Ok(saved) = serde_json::from_str::<DnsBackup>(&text) else {
        let _ = std::fs::remove_file(&path);
        return;
    };
    let same = || {
        !started.load(Ordering::SeqCst)
            && std::fs::read_to_string(&path).is_ok_and(|now| now == text)
    };
    for n in 1..=retry.tries {
        if !same() {
            return;
        }
        let put_back = put(&saved);
        if let Err(e) = &put_back {
            crate::node::output::say(
                "dns",
                format!("cannot put the DNS settings back (try {n}): {e}"),
            );
        }
        if (put_back.is_ok() || n == retry.tries) && same() {
            let _ = std::fs::remove_file(&path);
        }
        if put_back.is_ok() {
            return;
        }
        std::thread::sleep(retry.pause);
    }
}

#[cfg(test)]
#[path = "stale_dns_tests.rs"]
mod tests;
