//! Source of node information (discovery plugin): publishes its own address and returns unknown ones.
//! Merging of sources is in `discovery_mux`, only the trait is here.

use crate::transport::net::addr::PeerAddr;
use crate::transport::net::error::NetResult;
use crate::transport::net::stream::BoxFuture;
use std::sync::Arc;
use tokio::sync::mpsc;

pub trait Discovery: Send + Sync {
    fn name(&self) -> &'static str;
    /// Returns whether the source publishes its own address.
    fn publishes(&self) -> bool {
        false
    }
    /// Readers' sources return `Ok(())`.
    fn publish(&self, own_addr: &PeerAddr) -> BoxFuture<'_, NetResult<()>>;
    /// Works while `out` is open.
    fn run_source(self: Arc<Self>, out: mpsc::Sender<PeerAddr>) -> BoxFuture<'static, ()>;
}
