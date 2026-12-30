//! The error of a failed dial says whether the member answered. The clock is paused.

use super::*;
use crate::transport::net_hyper::transport::test_phases::{fails, nats, Attempt, CONSISTENT};

const SECOND: Duration = Duration::from_secs(1);

/// A phase limit whose stage saw the member answer, or not.
fn limit(answered: bool) -> Limit {
    let stage = Stage::default();
    if answered {
        stage.filter()(&nats(CONSISTENT, CONSISTENT));
    }
    Limit::named(SECOND, stage)
}

fn failing() -> Option<Attempt> {
    Some(fails(NetError::NoRoute))
}

#[tokio::test(start_paused = true)]
async fn either_phase_marks_the_error_and_keeps_the_text() {
    for (direct, relay) in [(true, false), (false, true), (true, true), (false, false)] {
        let res = direct_then_relay(failing(), limit(direct), failing(), limit(relay)).await;
        let error = res.expect_err("both fail");
        assert!(matches!(error, NetError::NoPath { .. }), "got {error:?}");
        assert_eq!(error.member_answered(), direct || relay, "{direct} {relay}");
        // The paused clock reads 0 ms.
        let outcome = |answered| match answered {
            true => "the member answered in 0 ms, no path",
            false => "no answer from the member",
        };
        let text = format!(
            "no route to the node ({}); through a relay: no route to the node ({})",
            outcome(direct),
            outcome(relay)
        );
        assert_eq!(error.to_string(), text);
    }
}

#[tokio::test(start_paused = true)]
async fn one_phase_marks_its_error() {
    for answered in [true, false] {
        let res = limited(fails(NetError::NoRoute), limit(answered)).await;
        let error = res.expect_err("fails");
        assert!(matches!(error, NetError::NoPath { .. }), "got {error:?}");
        assert_eq!(error.member_answered(), answered);
    }
}

#[tokio::test(start_paused = true)]
async fn closed_stays_closed() {
    let res = limited(fails(NetError::Closed), limit(true)).await;
    assert!(matches!(res, Err(NetError::Closed)), "got {res:?}");
}
