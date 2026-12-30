//! The relay methods of `HyperTransport`: the `connect` limit with and without a candidate source, the source
//! switch, and the relay host that ends with the transport.

use super::*;
use crate::exit::CONNECT_WAIT;
use crate::node::dial_task::DIAL_LIMIT;
use crate::transport::net::contract::secret;
use crate::transport::net_hyper::keys::relay_key_pair;
use crate::transport::net_hyper::test_cluster::cluster;
use crate::transport::net_hyper::test_direct::serving;
use crate::transport::net_hyper::test_relay::{admit_all, fixed_source};
use crate::transport::net_hyper::transport::slots::SLOT_WAIT;
use tokio::time::timeout;

const CLOSE_WITHIN: Duration = Duration::from_secs(3);

mod connect_limit {
    use super::*;

    #[test]
    fn with_a_source_covers_both_phases() {
        assert_eq!(connect_limit(true), RELAYED_CONNECT_LIMIT);
        assert_eq!(connect_limit(true), Duration::from_secs(42));
    }

    #[test]
    fn without_a_source_covers_a_slow_punch() {
        assert_eq!(connect_limit(false), SOLO_CONNECT_LIMIT);
        assert_eq!(connect_limit(false), Duration::from_secs(37));
    }

    #[test]
    fn covers_the_phases_that_it_bounds() {
        assert!(connect_limit(false) > SLOT_WAIT + SLOW_PUNCH_LIMIT);
        assert!(connect_limit(true) > SLOT_WAIT + DIRECT_LIMIT + SLOW_PUNCH_LIMIT);
    }

    #[test]
    fn the_slot_wait_covers_the_phases_that_keep_a_normal_slot() {
        assert!(SLOT_WAIT > DIRECT_LIMIT + RELAY_LIMIT);
        assert!(SLOT_WAIT > CONNECT_LIMIT);
    }

    #[test]
    fn with_a_source_stays_below_the_dial_timeout_of_the_node() {
        assert!(
            connect_limit(true) < DIAL_LIMIT,
            "the connect limit must end before the outer dial timeout"
        );
    }

    #[test]
    fn stays_below_the_connect_wait_of_the_exit_pool() {
        for has_source in [true, false] {
            assert!(connect_limit(has_source) < CONNECT_WAIT);
        }
    }

    #[test]
    fn without_a_source_stays_below_the_limit_of_a_join() {
        assert!(
            connect_limit(false) < crate::invite::redeem::CONNECT_LIMIT,
            "the transport must end the dial of a join itself"
        );
    }

    /// A gate that stays closed is not a slow punch: the dial keeps the normal limit.
    #[tokio::test]
    async fn closed_gate_ends_the_dial_at_the_normal_limit() {
        // given
        let cl = cluster(3).await;
        let t = serving(&cl, 2).await;
        t.ctx.hold_dials(true);
        tokio::time::pause();
        let to = PeerAddr::new(secret(7).peer_id());
        let started = tokio::time::Instant::now();
        // when
        let res = t.connect(&to, ServiceId::new(b"t")).await;
        // then
        assert!(matches!(res, Err(NetError::Timeout)));
        let took = started.elapsed();
        assert!(took >= CONNECT_LIMIT && took < CONNECT_LIMIT + Duration::from_millis(100));
    }
}

mod slow_punch {
    use super::*;
    use crate::transport::net_hyper::test_relay::{candidate, relay_on};
    use crate::transport::net_hyper::transport::dial_stages::{Rehearsal, MEMBER_ANSWERS};

    /// `connect` to a member whose punch is slow and finds no path: the error text and the time it took.
    /// The setup runs in real time, the dial on a paused clock.
    async fn silent_connect(relayed: bool) -> (String, Duration) {
        let cl = cluster(3).await;
        let t = serving(&cl, 2).await;
        if relayed {
            let relay = relay_on(&cl).await;
            let member = secret(9).peer_id();
            t.set_relay_source(Some(fixed_source(vec![candidate(member, &relay)])));
        }
        tokio::time::pause();
        let rehearsal = Rehearsal {
            firewall: 3,
            then_silent: true,
        };
        let to = PeerAddr::new(secret(7).peer_id());
        let started = tokio::time::Instant::now();
        let dialed = MEMBER_ANSWERS.scope(rehearsal, t.connect(&to, ServiceId::new(b"t")));
        let text = dialed.await.err().expect("no path").to_string();
        let took = started.elapsed();
        tokio::time::resume(); // the next setup runs in real time
        (text, took)
    }

    #[tokio::test]
    async fn connect_lets_a_slow_punch_run_to_its_limit() {
        for (relayed, secs) in [(false, 20), (true, 20)] {
            let (text, took) = silent_connect(relayed).await;
            // the phase ends the dial, not the outer limit of `connect`
            assert!(text.contains("the member answered in"), "got: {text}");
            let want = Duration::from_secs(secs);
            assert!(
                took >= want && took < want + Duration::from_millis(100),
                "relayed {relayed}: took {took:?}"
            );
        }
    }
}

mod relay_source {
    use super::*;

    #[tokio::test]
    async fn is_unset_on_a_fresh_transport() {
        // given
        let cl = cluster(3).await;
        // when
        let t = serving(&cl, 1).await;
        // then
        assert!(!t.relay_source_is_set());
    }

    #[tokio::test]
    async fn is_set_and_cleared_by_the_switch() {
        // given
        let cl = cluster(3).await;
        let t = serving(&cl, 1).await;
        // when
        t.set_relay_source(Some(fixed_source(vec![])));
        let set = t.relay_source_is_set();
        t.set_relay_source(None);
        // then
        assert!(set, "the source was not set");
        assert!(!t.relay_source_is_set(), "the source was not cleared");
    }
}

mod relay_host {
    use super::*;

    #[tokio::test]
    async fn close_ends_the_relay_host() {
        // given: a running host; this node is not public, so it starts no relay and only the stop is checked
        let cl = cluster(3).await;
        let t = serving(&cl, 1).await;
        let mut adverts = t.serve_relay(admit_all());
        // when
        let closed = timeout(CLOSE_WITHIN, t.close()).await;
        // then
        assert!(closed.is_ok(), "close did not finish in time");
        let ended = timeout(CLOSE_WITHIN, adverts.changed()).await;
        assert!(
            matches!(ended, Ok(Err(_))),
            "the advert channel stayed open: {ended:?}"
        );
        assert_eq!(*adverts.borrow(), None);
    }

    #[tokio::test]
    async fn serve_relay_after_close_starts_nothing() {
        // given
        let cl = cluster(3).await;
        let t = serving(&cl, 1).await;
        t.close().await;
        // when
        let mut adverts = t.serve_relay(admit_all());
        // then
        assert_eq!(*adverts.borrow(), None);
        let ended = timeout(CLOSE_WITHIN, adverts.changed()).await;
        assert!(
            matches!(ended, Ok(Err(_))),
            "a relay host started after close: {ended:?}"
        );
    }

    #[tokio::test]
    async fn serve_relay_twice_gives_one_host() {
        // given
        let cl = cluster(3).await;
        let t = serving(&cl, 1).await;
        let _first = t.serve_relay(admit_all());
        // when
        let mut second = t.serve_relay(admit_all());
        t.close().await;
        // then: the second receiver follows the same host, so it ends with it
        let ended = timeout(CLOSE_WITHIN, second.changed()).await;
        assert!(
            matches!(ended, Ok(Err(_))),
            "the second receiver is not tied to the host: {ended:?}"
        );
    }
}

mod relay_opts_for {
    use super::*;

    #[tokio::test]
    async fn relay_opts_carry_the_seed_key() {
        // given
        let cl = cluster(3).await;
        let t = serving(&cl, 1).await;
        // when
        let opts = t.relay_opts_for(admit_all());
        // then
        assert_eq!(opts.identity, Some(relay_key_pair(&secret(1))));
        t.close().await;
    }

    #[tokio::test]
    async fn relay_opts_check_reachability() {
        // given
        let cl = cluster(3).await;
        let t = serving(&cl, 1).await;
        // when
        let opts = t.relay_opts_for(admit_all());
        // then
        assert!(
            !opts.assume_open,
            "the relay would announce an address it never checked"
        );
        t.close().await;
    }

    #[tokio::test]
    async fn relay_key_is_not_the_node_key() {
        // given
        let cl = cluster(3).await;
        let t = serving(&cl, 1).await;
        // when
        let opts = t.relay_opts_for(admit_all());
        // then
        let key = opts.identity.expect("the relay has a key").public_key;
        assert_ne!(&key, t.me().as_bytes(), "the relay runs under the node key");
        t.close().await;
    }

    #[tokio::test]
    async fn relay_opts_refuse_whom_admit_refuses() {
        // given: an admission that lets nobody in
        let cl = cluster(3).await;
        let t = serving(&cl, 1).await;
        let opts = t.relay_opts_for(Arc::new(|_| false));
        let firewall = opts.firewall.expect("the relay has a firewall");
        // when
        let refused = firewall(secret(1).peer_id().as_bytes());
        // then
        assert!(refused, "a peer passed an admission that refuses everyone");
        t.close().await;
    }
}
