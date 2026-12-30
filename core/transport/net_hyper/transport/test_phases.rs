//! Helpers for the tests of the dial phases: what the filter of a dial gets for two NAT kinds, and attempts with a
//! known end.

use crate::transport::net::error::{NetError, NetResult};
use crate::transport::net::stream::BoxFuture;
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tokio::time::{sleep, Instant};
use townjump_dht::HolepunchInfo;

// NAT kinds of `HolepunchInfo`.
pub(super) const UNKNOWN: u64 = 0;
pub(super) const CONSISTENT: u64 = 2;
pub(super) const RANDOM: u64 = 3;

/// The answer of a member with these two NAT kinds.
pub(super) fn nats(remote_firewall: u64, local_firewall: u64) -> HolepunchInfo {
    HolepunchInfo {
        remote_firewall,
        local_firewall,
        remote_addresses: Vec::new(),
        local_addresses: Vec::new(),
    }
}

/// The result is `NoPath` and its text contains every fragment.
pub(super) fn is_no_path_with<T>(res: &NetResult<T>, parts: &[&str]) -> bool {
    match res {
        Err(NetError::NoPath { text, .. }) => parts.iter().all(|p| text.contains(p)),
        _ => false,
    }
}

pub(super) type Attempt = BoxFuture<'static, NetResult<u32>>;

/// An attempt that succeeds with `value` after `secs` seconds.
pub(super) fn ok_after(value: u32, secs: u64) -> Attempt {
    Box::pin(async move {
        sleep(Duration::from_secs(secs)).await;
        Ok(value)
    })
}

/// An attempt that fails with `err` at once.
pub(super) fn fails(err: NetError) -> Attempt {
    Box::pin(async move { Err(err) })
}

/// An attempt that never finishes.
pub(super) fn hangs() -> Attempt {
    Box::pin(std::future::pending())
}

/// An attempt that must never be polled.
pub(super) fn panics() -> Attempt {
    async fn never_polled() -> NetResult<u32> {
        panic!("this phase must not run")
    }
    Box::pin(never_polled())
}

/// An attempt that notes when it was first polled and succeeds with `value`.
pub(super) fn ok_noting_start(value: u32, at: Arc<Mutex<Option<Instant>>>) -> Attempt {
    Box::pin(async move {
        *at.lock().unwrap() = Some(Instant::now());
        Ok(value)
    })
}
