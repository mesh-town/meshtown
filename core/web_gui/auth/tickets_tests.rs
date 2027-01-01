//! Tests for `tickets.rs`: temporary tokens and sessions, expiry and table limits.

use super::*;

fn secs(n: u64) -> Duration {
    Duration::from_secs(n)
}

/// A client address of the local network.
fn ip(last: u8) -> std::net::IpAddr {
    std::net::Ipv4Addr::new(192, 168, 1, last).into()
}

mod temp {
    use super::*;

    #[test]
    fn issued_is_well_formed() {
        let mut t = Tickets::new();
        let tok = t.issue_temp(Via::TempToken, Instant::now()).unwrap();
        assert!(crate::web_gui::token::is_well_formed(&tok));
    }

    #[test]
    fn taken_once_then_refused() {
        let t0 = Instant::now();
        let mut t = Tickets::new();
        let tok = t.issue_temp(Via::TempToken, t0).unwrap();
        assert!(t.take_temp(&tok, t0 + secs(1)).is_some());
        assert_eq!(t.take_temp(&tok, t0 + secs(2)), None);
    }

    #[test]
    fn alive_at_599s_dead_at_600s() {
        let t0 = Instant::now();
        let mut t = Tickets::new();
        let a = t.issue_temp(Via::TempToken, t0).unwrap();
        let b = t.issue_temp(Via::TempToken, t0).unwrap();
        assert!(t.take_temp(&a, t0 + secs(599)).is_some());
        assert_eq!(t.take_temp(&b, t0 + secs(600)), None);
    }

    #[test]
    fn unknown_is_refused() {
        let t0 = Instant::now();
        let mut t = Tickets::new();
        t.issue_temp(Via::TempToken, t0).unwrap();
        assert_eq!(
            t.take_temp("0000000000000000000000000000000000000000000000000000", t0),
            None
        );
        assert_eq!(t.take_temp("", t0), None);
    }

    #[test]
    fn ninth_evicts_first_issued() {
        let t0 = Instant::now();
        let mut t = Tickets::new();
        let first = t.issue_temp(Via::TempToken, t0).unwrap();
        let mut rest = Vec::new();
        for i in 1..9u64 {
            rest.push(t.issue_temp(Via::TempToken, t0 + secs(i)).unwrap());
        }
        assert_eq!(t.take_temp(&first, t0 + secs(10)), None);
        assert!(t.take_temp(&rest[0], t0 + secs(10)).is_some());
        assert!(t.take_temp(&rest[7], t0 + secs(10)).is_some());
    }

    #[test]
    fn now_before_issue_does_not_panic() {
        let t0 = Instant::now() + secs(100);
        let mut t = Tickets::new();
        let tok = t.issue_temp(Via::TempToken, t0).unwrap();
        assert!(t.take_temp(&tok, t0 - secs(50)).is_some());
    }
}

mod session {
    use super::*;

    #[test]
    fn opened_returns_its_via() {
        let t0 = Instant::now();
        let mut t = Tickets::new();
        let id = t.open_session(Via::TempToken, ip(5), t0).unwrap();
        assert_eq!(t.session(&id, ip(5), t0), Some(Via::TempToken));
        assert_eq!(Via::Password.as_str(), "password");
        assert_eq!(Via::PermanentToken.as_str(), "token");
        assert_eq!(Via::TempToken.as_str(), "temp");
    }

    #[test]
    fn session_answers_the_address_that_opened_it() {
        let t0 = Instant::now();
        let mut t = Tickets::new();
        let id = t.open_session(Via::Password, ip(5), t0).unwrap();
        assert_eq!(t.session(&id, ip(6), t0), None);
        assert_eq!(t.session(&id, ip(5), t0), Some(Via::Password));
    }

    #[test]
    fn ids_differ() {
        let t0 = Instant::now();
        let mut t = Tickets::new();
        let a = t.open_session(Via::PermanentToken, ip(5), t0).unwrap();
        let b = t.open_session(Via::PermanentToken, ip(5), t0).unwrap();
        assert_ne!(a, b);
    }

    #[test]
    fn alive_until_7_days_minus_1s() {
        let t0 = Instant::now();
        let mut t = Tickets::new();
        let id = t.open_session(Via::PermanentToken, ip(5), t0).unwrap();
        assert_eq!(
            t.session(&id, ip(5), t0 + secs(604_799)),
            Some(Via::PermanentToken)
        );
    }

    #[test]
    fn dead_at_7_days() {
        let t0 = Instant::now();
        let mut t = Tickets::new();
        let id = t.open_session(Via::PermanentToken, ip(5), t0).unwrap();
        assert_eq!(t.session(&id, ip(5), t0 + secs(604_800)), None);
    }

    #[test]
    fn closed_is_gone() {
        let t0 = Instant::now();
        let mut t = Tickets::new();
        let id = t.open_session(Via::PermanentToken, ip(5), t0).unwrap();
        t.close_session(&id);
        assert_eq!(t.session(&id, ip(5), t0), None);
    }

    #[test]
    fn close_unknown_is_noop() {
        let t0 = Instant::now();
        let mut t = Tickets::new();
        let id = t.open_session(Via::PermanentToken, ip(5), t0).unwrap();
        t.close_session("no such session");
        assert_eq!(t.session(&id, ip(5), t0), Some(Via::PermanentToken));
    }

    #[test]
    fn close_all_except_keeps_only_given() {
        let t0 = Instant::now();
        let mut t = Tickets::new();
        let keep = t.open_session(Via::Password, ip(5), t0).unwrap();
        let other = t.open_session(Via::PermanentToken, ip(5), t0).unwrap();
        t.close_sessions_except(Some(&keep));
        assert_eq!(t.session(&keep, ip(5), t0), Some(Via::Password));
        assert_eq!(t.session(&other, ip(5), t0), None);
    }

    #[test]
    fn close_all_except_none_closes_all() {
        let t0 = Instant::now();
        let mut t = Tickets::new();
        let a = t.open_session(Via::Password, ip(5), t0).unwrap();
        t.close_sessions_except(None);
        assert_eq!(t.session(&a, ip(5), t0), None);
    }

    #[test]
    fn sixty_fifth_evicts_earliest() {
        let t0 = Instant::now();
        let mut t = Tickets::new();
        let ids: Vec<String> = (0..65u64)
            .map(|i| {
                t.open_session(Via::PermanentToken, ip(5), t0 + secs(i))
                    .unwrap()
            })
            .collect();
        let now = t0 + secs(100);
        assert_eq!(t.session(&ids[0], ip(5), now), None);
        assert_eq!(t.session(&ids[1], ip(5), now), Some(Via::PermanentToken));
        assert_eq!(t.session(&ids[64], ip(5), now), Some(Via::PermanentToken));
    }

    #[test]
    fn temps_survive_close_all() {
        let t0 = Instant::now();
        let mut t = Tickets::new();
        let tok = t.issue_temp(Via::TempToken, t0).unwrap();
        t.close_sessions_except(None);
        assert!(t.take_temp(&tok, t0).is_some());
    }

    #[test]
    fn drop_temps_refuses_all_issued() {
        let t0 = Instant::now();
        let mut t = Tickets::new();
        let a = t.issue_temp(Via::TempToken, t0).unwrap();
        let b = t.issue_temp(Via::TempToken, t0).unwrap();
        t.drop_temp_tokens();
        assert_eq!(t.take_temp(&a, t0), None);
        assert_eq!(t.take_temp(&b, t0), None);
    }
}

#[test]
fn temp_token_keeps_its_via() {
    let t0 = Instant::now();
    let mut t = Tickets::new();
    let window = t.issue_temp(Via::PermanentToken, t0).unwrap();
    let browser = t.issue_temp(Via::TempToken, t0).unwrap();
    assert_eq!(t.take_temp(&window, t0), Some(Via::PermanentToken));
    assert_eq!(t.take_temp(&browser, t0), Some(Via::TempToken));
}

#[test]
fn window_and_browser_tokens_share_the_limit() {
    let t0 = Instant::now();
    let mut t = Tickets::new();
    let first = t.issue_temp(Via::PermanentToken, t0).unwrap();
    let rest: Vec<String> = (1..9u64)
        .map(|i| t.issue_temp(Via::TempToken, t0 + secs(i)).unwrap())
        .collect();
    assert_eq!(t.take_temp(&first, t0 + secs(10)), None);
    assert_eq!(t.take_temp(&rest[0], t0 + secs(10)), Some(Via::TempToken));
}

#[test]
fn ttl_text_and_seconds_come_from_one_constant() {
    assert_eq!(TEMP_TTL, Duration::from_secs(TEMP_TTL_SECS));
    assert_eq!(
        temp_ttl_text(),
        format!("{} minutes", TEMP_TTL.as_secs() / 60)
    );
}
