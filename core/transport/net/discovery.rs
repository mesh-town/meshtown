//! Source of node information (discovery plugin): returns unknown addresses; a source with its own key also publishes it in its rounds.
//! Merging of sources is in `discovery_mux`, only the trait is here.

use crate::transport::net::addr::PeerAddr;
use crate::transport::net::stream::BoxFuture;
use std::sync::Arc;
use tokio::sync::mpsc;

pub trait Discovery: Send + Sync {
    fn name(&self) -> &'static str;
    /// Works while `out` is open; a publishing source also announces its own address in its rounds.
    fn run_source(self: Arc<Self>, out: mpsc::Sender<PeerAddr>) -> BoxFuture<'static, ()>;
}
