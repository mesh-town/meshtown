//! Memory guard summary: the `SummaryJob` run in the `mem-guard-report` thread and the `[guard]` lines it prints.

use portable_atomic::AtomicU64;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc, Arc};

use tokio::runtime::Handle;

use super::{dump_due, dump_path, header_text};
use crate::node::alloc::heap_prof_dump;
use crate::node::guard_sources::{GuardSources, NodeHandles};
use crate::node::output::{say, short_peer_id};
use crate::transport::net::PeerConn;

/// Everything the summary needs; the `mem-guard` thread doesn't get it — it holds only the measurement.
#[derive(Clone)]
pub(super) struct SummaryJob {
    pub(super) sources: GuardSources,
    pub(super) runtime: Handle,
    pub(super) is_summary_running: Arc<AtomicBool>,
    /// Directory of heap profile dumps.
    pub(super) dump_dir: PathBuf,
    /// `0` — no dumps yet.
    pub(super) last_dump_rss_kib: Arc<AtomicU64>,
}

impl SummaryJob {
    /// Starts the summary in the `mem-guard-report` thread; `None` — the previous one is still running (or the thread
    /// didn't start). The receiver comes alive when the summary is printed.
    pub(super) fn start_summary_thread(
        &self,
        rss_kib: u64,
        prev_rss_kib: u64,
        dump: bool,
    ) -> Option<mpsc::Receiver<()>> {
        if self.is_summary_running.swap(true, Ordering::SeqCst) {
            return None;
        }
        let (tx, rx) = mpsc::channel();
        let me = self.clone();
        let run = move || {
            // The dump goes before the summary: the summary takes connection locks and may hang, the dump can't.
            if dump {
                me.heap_dump(rss_kib);
            }
            print_summary(rss_kib, prev_rss_kib, &me.sources, &me.runtime);
            me.is_summary_running.store(false, Ordering::SeqCst);
            let _ = tx.send(());
        };
        match std::thread::Builder::new()
            .name("mem-guard-report".into())
            .spawn(run)
        {
            Ok(_) => Some(rx),
            Err(e) => {
                self.is_summary_running.store(false, Ordering::SeqCst);
                say("guard", format!("summary thread not started: {e}"));
                None
            }
        }
    }
}

impl SummaryJob {
    /// Heap profile dump before the summary, if it's time (`dump_due`); in the summary thread, not the measurement one.
    fn heap_dump(&self, rss_kib: u64) {
        if !dump_due(rss_kib, self.last_dump_rss_kib.load(Ordering::SeqCst)) {
            return;
        }
        self.last_dump_rss_kib.store(rss_kib, Ordering::SeqCst);
        let secs = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_secs());
        let path = dump_path(&self.dump_dir, secs, rss_kib);
        let shown = path.display();
        match heap_prof_dump(&path.to_string_lossy()) {
            Ok(()) => say("guard", format!("heap profile written: {shown}")),
            Err(e) => say("guard", format!("heap profile unavailable: {e}")),
        }
    }
}

/// Summary: the header and a line for every path of every member connection. Without a node
/// the header counts no checks and no connections.
pub(super) fn print_summary(
    rss_kib: u64,
    prev_rss_kib: u64,
    sources: &GuardSources,
    handle: &Handle,
) {
    let nodes = sources.snapshot();
    let metrics = handle.metrics();
    let checks: usize = nodes
        .iter()
        .map(|(_, c)| c.domains_in_progress().len())
        .sum();
    let head = header_text(
        rss_kib,
        prev_rss_kib,
        metrics.num_alive_tasks(),
        metrics.num_workers(),
        checks,
        &conns_text_of(&nodes),
    );
    say("guard", head);
    for conn in nodes
        .iter()
        .flat_map(|(members, _)| members.conns_snapshot())
    {
        peer_lines(&*conn);
    }
}

/// The connections part of the header: `no node` without nodes, otherwise one text per node.
fn conns_text_of(nodes: &[NodeHandles]) -> String {
    if nodes.is_empty() {
        return "no node".to_string();
    }
    let texts: Vec<String> = nodes.iter().map(|(m, _)| m.conns_text()).collect();
    texts.join("; ")
}

/// `[guard]` lines for every connection path; a transport without paths — no lines.
pub(super) fn peer_lines(conn: &dyn PeerConn) {
    let peer = short_peer_id(&conn.peer());
    for line in conn.path_lines() {
        say("guard", format!("peer {peer}: {line}"));
    }
}
