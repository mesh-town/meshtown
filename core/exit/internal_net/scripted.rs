//! A test seam: an `InternalNet` whose lookup is a script.

use std::io;
use std::net::IpAddr;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;

use super::shared::InternalNet;

/// What the scripted lookup does.
#[derive(Clone)]
pub(crate) enum Answer {
    Ips(Vec<IpAddr>),
    Fail,
    /// Never answers: the timeout ends it.
    Hang,
}

impl InternalNet {
    /// A list of `entries` and a lookup that gives `answer`; the counter is the number of lookups made.
    pub(crate) fn scripted(entries: &[&str], answer: Answer) -> (InternalNet, Arc<AtomicUsize>) {
        let calls = Arc::new(AtomicUsize::new(0));
        let seen = calls.clone();
        let net = InternalNet::with_lookup(Arc::new(move |_| {
            seen.fetch_add(1, Ordering::SeqCst);
            let answer = answer.clone();
            Box::pin(async move {
                match answer {
                    Answer::Ips(ips) => Ok(ips),
                    Answer::Fail => Err(io::Error::other("lookup failed")),
                    Answer::Hang => std::future::pending().await,
                }
            })
        }));
        let owned: Vec<String> = entries.iter().map(|e| e.to_string()).collect();
        net.set(&owned);
        (net, calls)
    }
}
