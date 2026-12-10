//! Tests for `dial.rs`: the internal network list (`open_target_with`): literals, names from the list through the
//! system DNS, and names outside it through DoH. The system DNS is scripted; the resolver is "dead".

use std::net::IpAddr;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;

use super::*;
use crate::exit::internal_net::scripted::Answer;
use crate::exit::InternalNet;

const PUBLIC: [u8; 4] = [93, 184, 216, 34];

fn ip(text: &str) -> IpAddr {
    text.parse().expect(text)
}

/// A config with the list `entries` and a system DNS that gives `answer`; the counter is the number of lookups.
fn listed(entries: &[&str], answer: Answer) -> (ExitConfig, Arc<AtomicUsize>) {
    let mut cfg = exit_config_with_dead_resolver();
    let (net, calls) = InternalNet::scripted(entries, answer);
    cfg.internal = net;
    (cfg, calls)
}

fn answers(texts: &[&str]) -> Answer {
    Answer::Ips(texts.iter().map(|t| ip(t)).collect())
}

fn lookups(calls: &AtomicUsize) -> usize {
    calls.load(Ordering::SeqCst)
}

fn then_forbidden(refusal: &Refusal, hidden: &str) {
    assert_eq!(
        refusal.code, EXIT_CODE_ADDRESS_FORBIDDEN,
        "{}",
        refusal.line
    );
    assert!(!refusal.line.contains(hidden), "{}", refusal.line);
}

#[tokio::test]
async fn empty_list_keeps_private_literal_forbidden() {
    let cfg = exit_config_with_dead_resolver();
    let script = Script::all(Act::Open);

    let result = open_target_with(&cfg, "10.20.1.5", 80, BUDGET, |a| script.connect(a)).await;

    then_forbidden(&refusal_of(result, "10.20.1.5"), "none");
    assert!(script.calls().is_empty(), "no connection attempt");
}

#[tokio::test]
async fn listed_range_literal_connects() {
    let (cfg, calls) = listed(&["10.20.0.0/16"], Answer::Fail);

    let addr = dial(&cfg, "10.20.1.5", 8080)
        .await
        .expect("a listed literal");

    assert_eq!(addr, SocketAddr::from(([10, 20, 1, 5], 8080)));
    assert_eq!(lookups(&calls), 0, "a literal is not looked up");
}

#[tokio::test]
async fn private_literal_outside_list_is_forbidden() {
    let (cfg, _) = listed(&["10.20.0.0/16"], Answer::Fail);

    for literal in ["10.21.0.1", "192.168.1.1"] {
        let refusal = refusal_of(dial(&cfg, literal, 80).await, literal);
        assert_eq!(refusal.code, EXIT_CODE_ADDRESS_FORBIDDEN, "{literal}");
    }
}

#[tokio::test]
async fn unlisted_name_with_listed_range_answer_is_forbidden() {
    // given: a listed range, and a name outside the list that DoH answers with an address of that range
    let (cfg, calls) = listed(&["10.20.0.0/16", "*.corp.example"], Answer::Fail);
    cfg.resolver
        .seed_cache_for_tests("site.test", vec![Ipv4Addr::new(10, 20, 1, 5)]);

    // when: the name is opened
    let refusal = refusal_of(dial(&cfg, "site.test", 80).await, "site.test");

    // then: the range does not open a DoH answer
    then_forbidden(&refusal, "10.20.1.5");
    assert_eq!(lookups(&calls), 0);
}

#[tokio::test]
async fn listed_name_uses_system_dns_not_doh() {
    let (cfg, calls) = listed(&["*.corp.example"], answers(&["93.184.216.34"]));
    cfg.resolver
        .seed_cache_for_tests("wiki.corp.example", vec![Ipv4Addr::new(93, 184, 216, 99)]);

    let addr = dial(&cfg, "wiki.corp.example", 443).await.expect("opens");

    assert_eq!(
        addr,
        SocketAddr::from((PUBLIC, 443)),
        "the lookup's address"
    );
    assert_eq!(lookups(&calls), 1);
}

#[tokio::test]
async fn unlisted_name_uses_doh() {
    let (cfg, calls) = listed(&["*.corp.example"], answers(&["93.184.216.34"]));
    cfg.resolver
        .seed_cache_for_tests("site.test", vec![Ipv4Addr::new(93, 184, 216, 99)]);

    let addr = dial(&cfg, "site.test", 443).await.expect("opens");

    assert_eq!(
        addr,
        SocketAddr::from(([93, 184, 216, 99], 443)),
        "DoH's address"
    );
    assert_eq!(lookups(&calls), 0);
}

#[tokio::test]
async fn listed_name_private_answer_outside_ranges_is_forbidden() {
    let (cfg, _) = listed(&["*.corp.example"], answers(&["192.168.1.10"]));

    let refusal = refusal_of(dial(&cfg, "wiki.corp.example", 80).await, "name");

    then_forbidden(&refusal, "192.168.1.10");
    assert!(
        refusal.line.contains("wiki.corp.example"),
        "{}",
        refusal.line
    );
}

#[tokio::test]
async fn listed_name_rebinding_is_forbidden() {
    for hidden in [
        "127.0.0.1",
        "169.254.169.254",
        "fd12::1",
        "::1",
        "::ffff:127.0.0.1",
        "::ffff:169.254.169.254",
    ] {
        let (cfg, _) = listed(&["*.corp.example", "10.20.0.0/16"], answers(&[hidden]));

        let refusal = refusal_of(dial(&cfg, "wiki.corp.example", 80).await, hidden);

        then_forbidden(&refusal, hidden);
    }
}

#[tokio::test]
async fn listed_name_public_answer_connects() {
    let (cfg, _) = listed(&["*.corp.example"], answers(&["93.184.216.34"]));

    let addr = dial(&cfg, "wiki.corp.example", 80).await.expect("opens");

    assert_eq!(addr, SocketAddr::from((PUBLIC, 80)));
}

#[tokio::test]
async fn listed_name_answer_in_listed_range_connects() {
    let (cfg, _) = listed(&["*.corp.example", "10.20.0.0/16"], answers(&["10.20.1.5"]));

    let addr = dial(&cfg, "wiki.corp.example", 80).await.expect("opens");

    assert_eq!(addr, SocketAddr::from(([10, 20, 1, 5], 80)));
}

/// The address this host goes out from, when it is IPv4 (UDP `connect` sends no packets).
fn own_v4() -> Option<IpAddr> {
    let sock = std::net::UdpSocket::bind("0.0.0.0:0").ok()?;
    sock.connect("192.0.2.1:9").ok()?;
    Some(sock.local_addr().ok()?.ip()).filter(IpAddr::is_ipv4)
}

#[tokio::test]
async fn listed_range_own_address_is_forbidden() {
    let Some(own) = own_v4() else {
        eprintln!("no IPv4 route out — own-address probe skipped");
        return;
    };
    let all = [
        "10.0.0.0/8",
        "172.16.0.0/12",
        "192.168.0.0/16",
        "*.corp.example",
    ];
    let (cfg, _) = listed(&all, Answer::Ips(vec![own]));

    let literal = refusal_of(dial(&cfg, &own.to_string(), 80).await, "own");
    let named = refusal_of(dial(&cfg, "wiki.corp.example", 80).await, "own");

    assert_eq!(literal.code, EXIT_CODE_ADDRESS_FORBIDDEN, "literal {own}");
    assert_eq!(named.code, EXIT_CODE_ADDRESS_FORBIDDEN, "answer {own}");
}

#[tokio::test(start_paused = true)]
async fn listed_name_dns_failure_does_not_ask_doh() {
    for answer in [Answer::Fail, Answer::Hang, Answer::Ips(vec![])] {
        let (cfg, calls) = listed(&["*.corp.example"], answer);

        let refusal = refusal_of(dial(&cfg, "wiki.corp.example", 80).await, "name");

        assert_eq!(refusal.code, EXIT_CODE_NO_ADDRESS, "{}", refusal.line);
        assert!(refusal.line.contains("system DNS"), "{}", refusal.line);
        assert!(!refusal.line.contains("— DNS:"), "{}", refusal.line);
        assert_eq!(lookups(&calls), 1);
    }
}

#[tokio::test]
async fn mesh_name_in_list_is_still_refused() {
    let (cfg, calls) = listed(&["*.x.meshtown"], answers(&["93.184.216.34"]));

    let refusal = refusal_of(dial(&cfg, "a.x.meshtown", 80).await, "a.x.meshtown");

    assert_eq!(refusal.code, EXIT_CODE_ADDRESS_FORBIDDEN);
    assert!(refusal.line.contains("mesh name"), "{}", refusal.line);
    assert_eq!(lookups(&calls), 0);
}

#[tokio::test]
async fn list_change_applies_to_next_request() {
    // given: an empty list, so the name goes to the dead DoH resolver
    let (cfg, calls) = listed(&[], answers(&["93.184.216.34"]));
    let first = refusal_of(dial(&cfg, "wiki.corp.example", 80).await, "name");
    assert_eq!(first.code, EXIT_CODE_NO_ADDRESS);
    assert_eq!(lookups(&calls), 0);

    // when: the list is set through a clone of the shared handle
    cfg.internal.clone().set(&["*.corp.example".to_string()]);

    // then: the next request uses the system DNS
    let addr = dial(&cfg, "wiki.corp.example", 80).await.expect("opens");
    assert_eq!(addr, SocketAddr::from((PUBLIC, 80)));
    assert_eq!(lookups(&calls), 1);
}

#[tokio::test]
async fn listed_mapped_address_connects_as_ipv4() {
    let (cfg, _) = listed(
        &["*.corp.example", "10.20.0.0/16"],
        answers(&["::ffff:10.20.1.5"]),
    );
    let want = SocketAddr::from(([10, 20, 1, 5], 80));

    let named = dial(&cfg, "wiki.corp.example", 80).await.expect("a name");
    let literal = dial(&cfg, "::ffff:10.20.1.5", 80).await.expect("a literal");

    assert_eq!(named, want);
    assert_eq!(literal, want);
}

#[tokio::test]
async fn system_lookup_puts_ipv4_first() {
    let Ok(found) = InternalNet::default().lookup("localhost").await else {
        eprintln!("localhost does not resolve — system lookup probe skipped");
        return;
    };

    let first_v6 = found.iter().position(IpAddr::is_ipv6);
    let last_v4 = found.iter().rposition(IpAddr::is_ipv4);
    assert!(
        first_v6.zip(last_v4).is_none_or(|(v6, v4)| v4 < v6),
        "{found:?}"
    );
}
