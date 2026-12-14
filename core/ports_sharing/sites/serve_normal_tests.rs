//! The normal address check of a handler: it closes loopback, so a test substitute cannot hide the guard.

use std::sync::Arc;

use super::reach::SiteIo;
use super::serve_support::{ip, rig_with, site, Calls};
use super::types::SiteState;
use crate::ports_sharing::frame::PORT_CODE_CONNECT_FAILED;
use crate::ports_sharing::server::PortServer;
use crate::ports_sharing::{Audience, PublishedPortsTable};

#[test]
fn the_normal_dialer_closes_loopback() {
    let normal = PortServer::base(
        Default::default(),
        PublishedPortsTable::new(vec![]),
        Default::default(),
    )
    .site_io;
    for text in [
        "127.0.0.1",
        "::1",
        "::ffff:127.0.0.1",
        "0.0.0.0",
        "198.18.0.5",
    ] {
        assert!(!(normal.allowed)(ip(text)), "{text}");
    }
    assert!((normal.allowed)(ip("10.20.30.40")));
    assert!((normal.allowed)(ip("8.8.8.8")));
}

#[tokio::test]
async fn a_handler_with_the_normal_check_refuses_a_loopback_answer() {
    // given: only the lookup is replaced; the address check and the connection are the normal ones
    let lookup = Arc::new(
        |_name: String| -> crate::transport::net::BoxFuture<'static, _> {
            Box::pin(async { Ok(vec![ip("127.0.0.1")]) })
        },
    );
    let io = SiteIo {
        lookup,
        ..SiteIo::normal()
    };
    let rig = rig_with(
        vec![site("stand.corp", &[80], Audience::All)],
        Calls::default(),
        io,
    )
    .await;
    // when: a member asks and the name leads to loopback
    let (_pair, code) = rig.ask(1, "stand.corp", 80).await;
    // then: the guard closes it
    assert_eq!(code, PORT_CODE_CONNECT_FAILED);
    assert_eq!(rig.sites.sites_with_state()[0].1, SiteState::ClosedAddress);
}
