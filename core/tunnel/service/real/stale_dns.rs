//! macOS: the put-back of a DNS file left by a service that died, retried in the background.

use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::PoisonError;
use std::time::Duration;

use super::dns_copy::without_tunnel;
use super::state_dns;
use super::unix_files::{erase_mark, DNS_FILE, START_GATE, TUNNEL_STARTED};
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
    start_in(Path::new(DATA), spawn_stale);
}

/// `restore_stale_dns` on the data directory `dir`: the record of the hold tunnel goes at once, then
/// `background` runs the put-back.
fn start_in(dir: &Path, background: impl FnOnce()) {
    erase_mark(&dir.join(HOLD_TUN_FILE));
    background();
}

fn spawn_stale() {
    let spawned = std::thread::Builder::new()
        .name("stale-dns".into())
        .spawn(|| {
            let dir = Path::new(DATA);
            let stale = || restore_stale_in(dir, dns::restore, STALE_RETRY, &TUNNEL_STARTED);
            state_dns::stale_start(
                dir.join(DNS_FILE).exists(),
                &TUNNEL_STARTED,
                state_dns::heal_at_start,
                stale,
            )
        });
    if let Err(e) = spawned {
        tracing::warn!("cannot start the DNS restore: {e}");
    }
}

/// The file `dns` of `dir`, if there: `put` it back (without the tunnel's address) until it works or `retry`
/// runs out, then remove it. A file that changed meanwhile, or a tunnel that started (`started`), takes it
/// over: it is left alone.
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
    let saved = without_tunnel(saved);
    for n in 1..=retry.tries {
        match round(&path, &text, &saved, &mut put, started, (n, retry.tries)) {
            Round::Done => return,
            Round::Again => std::thread::sleep(retry.pause),
        }
    }
}

enum Round {
    Done,
    Again,
}

/// One try under `START_GATE`: the check, the put and the removal of the file happen with no tunnel able to
/// start in between. The gate is let go before the caller pauses.
fn round(
    path: &Path,
    text: &str,
    saved: &DnsBackup,
    put: &mut impl FnMut(&DnsBackup) -> std::io::Result<()>,
    started: &AtomicBool,
    (n, tries): (u32, u32),
) -> Round {
    let _gate = START_GATE.lock().unwrap_or_else(PoisonError::into_inner);
    let same = || {
        !started.load(Ordering::SeqCst)
            && std::fs::read_to_string(path).is_ok_and(|now| now == text)
    };
    if !same() {
        return Round::Done;
    }
    let put_back = put(saved);
    if let Err(e) = &put_back {
        crate::node::output::say(
            "dns",
            format!("cannot put the DNS settings back (try {n}): {e}"),
        );
    }
    if (put_back.is_ok() || n == tries) && same() {
        let _ = std::fs::remove_file(path);
    }
    match put_back {
        Ok(()) => Round::Done,
        Err(_) => Round::Again,
    }
}

#[cfg(test)]
#[path = "stale_dns_tests.rs"]
mod tests;
