//! Tests of `DialRefusal::of`: who refused a handshake, read from the error chain. Our own refusal wins over
//! the peer's; a plain error is no refusal.

use anyhow::anyhow;

use crate::members::access::view::Deny;
use crate::members::handshake::{RefusedByPeer, RefusedByUs};

use super::*;

mod of {
    use super::*;

    #[test]
    fn keeps_every_local_reason() {
        for deny in [Deny::Left, Deny::Excluded, Deny::Blocked, Deny::Unlisted] {
            // given: our own list refused the peer with this reason
            let e = anyhow::Error::from(RefusedByUs(deny));

            // when: the refusal is read from the error
            let refusal = DialRefusal::of(&e);

            // then: it is our refusal with the same reason
            assert_eq!(refusal, DialRefusal::ByUs(deny), "reason {deny:?}");
        }
    }

    #[test]
    fn keeps_the_peers_reason() {
        for deny in [Deny::Unlisted, Deny::Excluded] {
            // given: the other side closed the connection with a refusal
            let e = anyhow!("closed").context(RefusedByPeer(deny));

            // when: the refusal is read from the error
            let refusal = DialRefusal::of(&e);

            // then: it is the peer's refusal with the same reason
            assert_eq!(refusal, DialRefusal::ByPeer(deny), "reason {deny:?}");
        }
    }

    #[test]
    fn prefers_our_refusal_over_the_peers() {
        // given: an error that carries both our refusal and the peer's
        let e =
            anyhow::Error::from(RefusedByUs(Deny::Blocked)).context(RefusedByPeer(Deny::Excluded));

        // when: the refusal is read from the error
        let refusal = DialRefusal::of(&e);

        // then: our own refusal wins
        assert_eq!(refusal, DialRefusal::ByUs(Deny::Blocked));
    }

    #[test]
    fn plain_error_is_not_a_refusal() {
        // given: a timeout, no refusal anywhere in the chain
        let e = anyhow!("timeout");

        // when: the refusal is read from the error
        let refusal = DialRefusal::of(&e);

        // then: nobody refused
        assert_eq!(refusal, DialRefusal::NotRefused);
    }
}

mod lines {
    use super::*;
    use crate::transport::net::NodeSecret;
    use std::time::Duration;

    fn peer() -> PeerId {
        NodeSecret::from_bytes(&[1; 32]).peer_id()
    }

    #[test]
    fn dialing_line_names_peer_and_attempt() {
        let p = peer();
        assert_eq!(
            dialing_line(&p, 6),
            format!("dialing {}, attempt 6", short_peer_id(&p))
        );
    }

    #[test]
    fn counter_failure_is_always_loud() {
        let line =
            failure_line(&peer(), "no route", 6, Duration::from_secs(40), true, false).unwrap();
        assert!(line.contains("counter-dial failed"), "{line}");
        assert!(line.contains("no route"), "{line}");
        assert!(line.contains("retry in 40 s"), "{line}");
    }

    #[test]
    fn plain_quiet_failure_stays_silent() {
        assert_eq!(
            failure_line(&peer(), "x", 6, Duration::from_secs(40), false, false),
            None
        );
    }

    #[test]
    fn plain_loud_failure_keeps_the_old_line() {
        let line = failure_line(&peer(), "no route", 3, Duration::from_secs(8), false, false);
        assert_eq!(line.as_deref(), Some("no route; attempt 3, retry in 8 s"));
    }
}
