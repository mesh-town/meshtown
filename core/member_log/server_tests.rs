use std::time::Duration;

use tokio::io::AsyncWriteExt;
use tokio::time::{timeout, Instant};

use super::super::source::ReportSource;
use crate::ports_sharing::types::Audience;
use crate::transport::net::facade::test_support::{pid, within};

#[path = "server_test_support.rs"]
mod support;
use support::{finish, reply, rest, rig, started, Reports};

fn only(n: u8) -> Option<Audience> {
    Some(Audience::Nodes(vec![pid(n)]))
}

const EVERYONE: Option<Audience> = Some(Audience::All);

#[tokio::test]
async fn off_refuses_everyone() {
    let reports = Reports::new();
    let rig = rig(None, &reports.source).await;
    assert_eq!((rig.code(0).await, rig.code(1).await), (1, 1));
}

#[tokio::test]
async fn an_empty_list_refuses_everyone() {
    let reports = Reports::new();
    let rig = rig(Some(Audience::Nodes(vec![])), &reports.source).await;
    assert_eq!((rig.code(0).await, rig.code(1).await), (1, 1));
}

#[tokio::test]
async fn a_listed_member_gets_the_whole_report() {
    let mut reports = Reports::new();
    let rig = rig(only(1), &reports.source).await;
    let (pair, parts) = started(&rig, &mut reports).await;
    finish(pair, parts).await;
}

#[tokio::test]
async fn a_member_outside_the_list_gets_the_same_code_as_off() {
    let reports = Reports::new();
    let rig = rig(only(1), &reports.source).await;
    assert_eq!(rig.code(1).await, 1);
}

#[tokio::test]
async fn all_admits_every_member() {
    let mut reports = Reports::new();
    let rig = rig(EVERYONE, &reports.source).await;
    for who in [0, 1] {
        let (mut pair, answer) = rig.ask(who).await;
        assert_eq!(answer, [1, 0]);
        drop(reports.next().await);
        assert_eq!(rest(&mut pair).await, "");
    }
}

#[tokio::test]
async fn not_a_member_is_refused_with_all() {
    let reports = Reports::new();
    let rig = rig(EVERYONE, &reports.source).await;
    rig.members.remove_verified_conn(pid(3));
    assert_eq!(rig.code(1).await, 1);
}

#[tokio::test]
async fn an_excluded_member_is_refused() {
    let reports = Reports::new();
    let rig = rig(EVERYONE, &reports.source).await;
    rig.block(&[1]);
    assert_eq!(rig.code(0).await, 1);
}

#[tokio::test]
async fn a_refused_member_never_opens_the_source() {
    let reports = Reports::new();
    let rig = rig(only(1), &reports.source).await;
    assert_eq!(rig.code(1).await, 1);
    assert_eq!(reports.calls(), 0);
}

/// The transfer ends without the last line, the report is dropped and the place is free.
async fn assert_cut(change: impl FnOnce(&support::Rig)) {
    let mut reports = Reports::new();
    let rig = rig(EVERYONE, &reports.source).await;
    let (mut pair, parts) = started(&rig, &mut reports).await;
    change(&rig);
    assert_eq!(rest(&mut pair).await, "");
    within("the report is dropped", parts.closed()).await;
    assert!(
        reports.source.take_place().is_some(),
        "the place is not free"
    );
}

#[tokio::test]
async fn switching_off_cuts_the_transfer() {
    assert_cut(|rig| rig.readers.set(None)).await;
}

#[tokio::test]
async fn leaving_the_list_cuts_the_transfer() {
    assert_cut(|rig| rig.readers.set(only(3))).await;
}

#[tokio::test]
async fn excluding_cuts_the_transfer() {
    assert_cut(|rig| rig.block(&[1])).await;
}

#[tokio::test]
async fn a_change_for_another_member_keeps_the_transfer() {
    let mut reports = Reports::new();
    let rig = rig(EVERYONE, &reports.source).await;
    let (pair, parts) = started(&rig, &mut reports).await;
    rig.readers.set(only(1));
    rig.block(&[3]);
    tokio::time::sleep(Duration::from_millis(100)).await;
    finish(pair, parts).await;
}

#[tokio::test]
async fn a_short_loss_of_the_link_keeps_the_transfer() {
    let mut reports = Reports::new();
    let rig = rig(EVERYONE, &reports.source).await;
    let (pair, parts) = started(&rig, &mut reports).await;
    rig.members.remove_verified_conn(pid(1));
    // a harmless change makes the service check the access again
    rig.readers.set(only(1));
    tokio::time::sleep(Duration::from_millis(100)).await;
    finish(pair, parts).await;
}

#[tokio::test]
async fn a_second_request_is_busy() {
    let mut reports = Reports::new();
    let here = rig(EVERYONE, &reports.source).await;
    let there = rig(EVERYONE, &reports.source).await;
    let (pair, parts) = started(&here, &mut reports).await;
    assert_eq!((here.code(1).await, there.code(1).await), (7, 7));
    finish(pair, parts).await;
    let (_pair, answer) = there.ask(1).await;
    assert_eq!(answer, [1, 0]);
}

#[tokio::test]
async fn a_reader_that_stops_frees_the_place() {
    let mut reports = Reports::new();
    let rig = rig(EVERYONE, &reports.source).await;
    let (_pair, parts) = started(&rig, &mut reports).await;
    tokio::time::pause();
    let begun = Instant::now();
    parts.send("x".repeat(8 << 20)).await.expect("a large part");
    timeout(Duration::from_secs(120), parts.closed())
        .await
        .expect("the service gives up");
    assert!(begun.elapsed() >= Duration::from_secs(30));
    assert!(
        reports.source.take_place().is_some(),
        "the place is not free"
    );
}

#[tokio::test]
async fn no_source_gives_no_log() {
    let none = ReportSource::new();
    let rig_without = rig(EVERYONE, &none).await;
    assert_eq!(rig_without.code(0).await, 3);
    let stopped = ReportSource::new();
    stopped.set(std::sync::Arc::new(|| Box::pin(async { None })));
    let rig_stopped = rig(EVERYONE, &stopped).await;
    assert_eq!(rig_stopped.code(0).await, 3);
    assert!(stopped.take_place().is_some(), "the place is not free");
}

#[tokio::test]
async fn a_bad_or_late_request_is_refused() {
    let reports = Reports::new();
    let rig = rig(EVERYONE, &reports.source).await;
    let mut wrong = rig.open(0).await;
    wrong.send.write_all(&[2]).await.expect("request");
    assert_eq!(reply(&mut wrong).await, [1, 6]);
    let mut silent = rig.open(0).await;
    // the stream reaches the service with its first byte on some transports
    silent.send.flush().await.expect("flush");
    tokio::time::pause();
    let begun = Instant::now();
    let mut answer = [0u8; 2];
    let read = tokio::io::AsyncReadExt::read_exact(&mut silent.recv, &mut answer);
    timeout(Duration::from_secs(60), read)
        .await
        .expect("the service gives up")
        .expect("a reply");
    assert_eq!(answer, [1, 6]);
    assert!(begun.elapsed() >= Duration::from_secs(5));
    assert_eq!(reports.calls(), 0);
}

#[tokio::test]
async fn a_reader_that_left_frees_the_place() {
    let mut reports = Reports::new();
    let rig = rig(EVERYONE, &reports.source).await;
    let (pair, parts) = started(&rig, &mut reports).await;
    rig.leave();
    drop(pair);
    let feed = async { while parts.send("more\n".to_string()).await.is_ok() {} };
    within("the service gives up", feed).await;
    within("the place is free", async {
        while reports.source.take_place().is_none() {
            tokio::task::yield_now().await;
        }
    })
    .await;
}

#[tokio::test]
async fn a_member_outside_the_list_gets_code_1_while_the_place_is_taken() {
    let mut reports = Reports::new();
    let rig = rig(only(1), &reports.source).await;
    let (pair, parts) = started(&rig, &mut reports).await;
    assert_eq!(rig.code(1).await, 1);
    finish(pair, parts).await;
}

#[tokio::test]
async fn a_change_right_after_the_checks_cuts_the_transfer() {
    let source = ReportSource::new();
    let rig = rig(EVERYONE, &source).await;
    let readers = rig.readers.clone();
    // The source itself closes the log: the earliest moment after the checks.
    source.set(std::sync::Arc::new(move || {
        readers.set(None);
        Box::pin(std::future::pending())
    }));
    let mut pair = rig.open(0).await;
    pair.send.write_all(&[1]).await.expect("request");
    assert_eq!(rest(&mut pair).await, "");
}
