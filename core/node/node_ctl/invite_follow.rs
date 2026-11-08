//! A redeem attempt that follows the tunnel interface: the one-off transport binds its sockets to the interface
//! named at that moment, so when the name changes (the tunnel came up or went down) the attempt is dropped, with
//! its transport, and started again on a new one.

use std::future::Future;
use std::time::Duration;

use crate::iface_bind::OutIface;

/// How often the name is compared with the one the running attempt started with.
pub(super) const POLL: Duration = Duration::from_millis(500);

/// Runs `attempt` until it finishes; whenever the name in `iface` differs from the one seen at the attempt's
/// start, the attempt is dropped and `attempt` is called again.
pub(super) async fn following<T, F, Fut>(iface: &OutIface, poll: Duration, mut attempt: F) -> T
where
    F: FnMut() -> Fut,
    Fut: Future<Output = T>,
{
    loop {
        let seen = iface.current();
        tokio::select! {
            out = attempt() => return out,
            () = changed(iface, &seen, poll) => {}
        }
    }
}

async fn changed(iface: &OutIface, seen: &Option<std::sync::Arc<str>>, poll: Duration) {
    let mut tick = tokio::time::interval(poll);
    loop {
        tick.tick().await;
        if iface.current() != *seen {
            return;
        }
    }
}

#[cfg(test)]
#[path = "invite_follow_tests.rs"]
mod tests;
