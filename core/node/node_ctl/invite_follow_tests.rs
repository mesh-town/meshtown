use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use super::following;
use crate::iface_bind::OutIface;

const FAST: Duration = Duration::from_millis(5);

#[tokio::test]
async fn invite_transport_follows_rebind() {
    let iface = OutIface::default();
    let starts = AtomicUsize::new(0);
    let flip = iface.clone();
    let out = tokio::time::timeout(
        Duration::from_secs(5),
        following(&iface, FAST, || {
            let nth = starts.fetch_add(1, Ordering::SeqCst);
            let flip = flip.clone();
            async move {
                if nth == 0 {
                    flip.set(Some("utun9"));
                    std::future::pending::<()>().await;
                }
                nth
            }
        }),
    )
    .await
    .expect("the attempt is restarted after the name changed");
    assert_eq!(out, 1);
}

#[tokio::test]
async fn unchanged_name_keeps_the_attempt() {
    let iface = OutIface::new(Some("en0"));
    let starts = AtomicUsize::new(0);
    let out = following(&iface, FAST, || {
        starts.fetch_add(1, Ordering::SeqCst);
        async {
            tokio::time::sleep(Duration::from_millis(40)).await;
            7
        }
    })
    .await;
    assert_eq!((out, starts.load(Ordering::SeqCst)), (7, 1));
}
