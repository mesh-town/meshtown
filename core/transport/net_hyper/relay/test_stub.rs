//! A relay stub that closes slowly, and a host over it; shared by the tests of the host close.

use crate::transport::net_hyper::beat::Maintenance;
use crate::transport::net_hyper::relay::host::{spawn_host, RelayHost, StartRelay};
use crate::transport::net_hyper::relay::served::{Offer, RelayLoad, ServedRelay};
use crate::transport::net_hyper::relay::RelayAdvert;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;
use townjump_dht::NodeMode;

const POLL: Duration = Duration::from_millis(50);
const ADVERT: RelayAdvert = RelayAdvert {
    key: [7; 32],
    address: None,
};

/// A relay that offers a record at once and needs `close_time` to close.
pub(crate) struct StubRelay {
    close_time: Duration,
    closed: Arc<AtomicBool>,
}

impl Maintenance for StubRelay {
    fn set_on_beat(&self, _on: bool) {}
    fn beat(&self) {}
}

impl ServedRelay for StubRelay {
    fn key(&self) -> [u8; 32] {
        ADVERT.key
    }

    async fn offer(&self) -> Offer {
        Offer::Serve(ADVERT)
    }

    fn load(&self) -> RelayLoad {
        RelayLoad::default()
    }

    async fn close(self) {
        tokio::time::sleep(self.close_time).await;
        self.closed.store(true, Ordering::SeqCst);
    }
}

/// A host that runs a stub relay, stopped after the relay has been announced.
pub(crate) async fn announced_host(close_time: Duration) -> (RelayHost, Arc<AtomicBool>) {
    let closed = Arc::new(AtomicBool::new(false));
    let flag = closed.clone();
    let start: StartRelay<StubRelay> = Arc::new(move || {
        let relay = StubRelay {
            close_time,
            closed: flag.clone(),
        };
        Box::pin(async move { Ok(relay) })
    });
    let mode: Arc<dyn Fn() -> NodeMode + Send + Sync> = Arc::new(|| NodeMode {
        persistent: true,
        adaptive: false,
        firewalled: false,
        address: None,
    });
    let host = spawn_host(mode, start, POLL);
    let mut keys = host.keys();
    let announced = keys.wait_for(|advert| advert.is_some()).await.is_ok();
    assert!(announced, "the relay was not announced");
    (host, closed)
}
