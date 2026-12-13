//! Announcer: keeps our own publications written in the shared document.
//!
//! What it does: at startup removes our own entries that are not in the table; on each change of the
//! table writes only the difference from the last successfully announced state and checks the ports
//! (`ShareTarget::connect_tcp`); on a document error it retries after 30 s.
//! What it does not do: it does not accept connections (that is `server`).
//! Links: `PublishedPortsTable` (the list, the signal), `PortsDoc` (the document).

use std::collections::HashMap;
use std::future::{poll_fn, Future};
use std::pin::Pin;
use std::task::Poll;
use std::time::Duration;

use anyhow::Result;
use tokio::time::timeout;

use super::record::PortRecord;
use super::store::PortsDoc;
use super::table::{LocalState, PublishedPortsTable};
use super::target::ShareTarget;
use super::types::{Proto, Published};
use crate::node::output::say;

/// Retry after a document error and the ceiling of waiting for the signal.
const RETRY_AFTER: Duration = Duration::from_secs(30);

/// What to write and what to remove: the difference between the list and the last announced one.
pub(crate) fn diff_published(
    published: &[Published],
    announced: &HashMap<(Proto, u16), PortRecord>,
) -> (Vec<Published>, Vec<(Proto, u16)>) {
    let write = published
        .iter()
        .filter(|p| announced.get(&(p.proto, p.port)) != Some(&PortRecord::from(*p)))
        .cloned()
        .collect();
    let mut remove: Vec<(Proto, u16)> = announced
        .keys()
        .copied()
        .filter(|key| published.iter().all(|p| (p.proto, p.port) != *key))
        .collect();
    remove.sort_unstable();
    (write, remove)
}

/// The announcer's endless loop.
pub async fn run_announce(store: PortsDoc, table: PublishedPortsTable) {
    let changed = table.changed_signal();
    let mut announced: HashMap<(Proto, u16), PortRecord> = HashMap::new();
    let mut has_cleaned_stale = false;
    loop {
        if let Err(e) = cycle(&store, &table, &mut announced, &mut has_cleaned_stale).await {
            say("port", format!("publications not written: {e:#}"));
        }
        let _ = timeout(RETRY_AFTER, changed.notified()).await;
    }
}

async fn cycle(
    store: &PortsDoc,
    table: &PublishedPortsTable,
    announced: &mut HashMap<(Proto, u16), PortRecord>,
    has_cleaned_stale: &mut bool,
) -> Result<()> {
    cycle_with(store, table, announced, has_cleaned_stale, probe_tcp).await
}

/// One cycle: first the document (write, remove), then the checks. A failed write does not cancel the checks.
async fn cycle_with<F, Fut>(
    store: &PortsDoc,
    table: &PublishedPortsTable,
    announced: &mut HashMap<(Proto, u16), PortRecord>,
    has_cleaned_stale: &mut bool,
    probe: F,
) -> Result<()>
where
    F: Fn(ShareTarget) -> Fut,
    Fut: Future<Output = LocalState>,
{
    let written = update_document(store, table, announced, has_cleaned_stale).await;
    check_unknown(table, probe).await;
    written
}

async fn update_document(
    store: &PortsDoc,
    table: &PublishedPortsTable,
    announced: &mut HashMap<(Proto, u16), PortRecord>,
    has_cleaned_stale: &mut bool,
) -> Result<()> {
    let published = published_ports(table);
    remove_unlisted_once(store, &published, has_cleaned_stale).await?;
    let (write, remove) = diff_published(&published, announced);
    publish_changed(store, write, announced).await?;
    unpublish_dropped(store, remove, announced).await
}

/// The list of publications from the table, without their states.
fn published_ports(table: &PublishedPortsTable) -> Vec<Published> {
    table
        .published_with_state()
        .into_iter()
        .map(|(p, _)| p)
        .collect()
}

/// Removes our unlisted records on the first successful call only; after an error it stays pending.
async fn remove_unlisted_once(
    store: &PortsDoc,
    published: &[Published],
    has_cleaned_stale: &mut bool,
) -> Result<()> {
    if *has_cleaned_stale {
        return Ok(());
    }
    remove_unlisted_records(store, published).await?;
    *has_cleaned_stale = true;
    Ok(())
}

/// Writes the changed publications.
async fn publish_changed(
    store: &PortsDoc,
    write: Vec<Published>,
    announced: &mut HashMap<(Proto, u16), PortRecord>,
) -> Result<()> {
    for p in write {
        store.publish(&p).await?;
        announced.insert((p.proto, p.port), PortRecord::from(&p));
    }
    Ok(())
}

/// Removes the publications that left the table.
async fn unpublish_dropped(
    store: &PortsDoc,
    remove: Vec<(Proto, u16)>,
    announced: &mut HashMap<(Proto, u16), PortRecord>,
) -> Result<()> {
    for (proto, port) in remove {
        store.unpublish(proto, port).await?;
        announced.remove(&(proto, port));
    }
    Ok(())
}

/// Checks all unchecked TCP rows at the same time and records the results. A UDP port cannot be checked.
async fn check_unknown<F, Fut>(table: &PublishedPortsTable, probe: F)
where
    F: Fn(ShareTarget) -> Fut,
    Fut: Future<Output = LocalState>,
{
    let checks = table.unchecked_tcp().into_iter().map(|(port, target)| {
        let check = probe(target);
        async move {
            let state = check.await;
            table.set_local_state(Proto::Tcp, port, target, state);
        }
    });
    poll_together(checks.collect()).await;
}

/// Polls all futures together until each one is done.
async fn poll_together<Fut: Future<Output = ()>>(futures: Vec<Fut>) {
    let mut pending: Vec<Option<Pin<Box<Fut>>>> =
        futures.into_iter().map(|f| Some(Box::pin(f))).collect();
    poll_fn(|cx| {
        for slot in pending.iter_mut() {
            if slot
                .as_mut()
                .is_some_and(|f| f.as_mut().poll(cx).is_ready())
            {
                *slot = None;
            }
        }
        match pending.iter().all(Option::is_none) {
            true => Poll::Ready(()),
            false => Poll::Pending,
        }
    })
    .await;
}

/// Connects to the target of a row; the guard of the target applies.
async fn probe_tcp(target: ShareTarget) -> LocalState {
    match target.connect_tcp().await {
        Some(_) => LocalState::Ok,
        None => LocalState::Refused,
    }
}

/// Removes our own live entries that are not in the table.
async fn remove_unlisted_records(store: &PortsDoc, published: &[Published]) -> Result<()> {
    for (proto, port) in store.own_ports().await? {
        if published.iter().all(|p| (p.proto, p.port) != (proto, port)) {
            store.unpublish(proto, port).await?;
        }
    }
    Ok(())
}

#[cfg(test)]
#[path = "announce_tests.rs"]
mod tests;
