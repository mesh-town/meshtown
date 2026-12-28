//! The punch book alone. The clock is paused.

use super::*;
use crate::transport::net::contract::pid;
use crate::transport::net::id::NodeSecret;
use crate::transport::net_hyper::book_cap::MAX_BOOK_PEERS;
use tokio::task::yield_now;
use tokio::time::advance;

const SECOND: Duration = Duration::from_secs(1);
const MOMENT: Duration = Duration::from_millis(1);

fn book() -> Arc<PunchBook> {
    Arc::default()
}

fn ask(book: &Arc<PunchBook>, to: PeerId) -> Option<Ticket> {
    book.ask(to, false, false, Instant::now())
}

fn free(book: &Arc<PunchBook>, to: PeerId) -> bool {
    book.is_free_for_tests(to)
}

/// A punch that holds its place for `held`.
async fn punch_for(book: &Arc<PunchBook>, to: PeerId, held: Duration) {
    let ticket = ask(book, to).expect("a free place");
    advance(held).await;
    drop(ticket);
}

/// The place opens exactly `secs` from now.
async fn assert_paused_for(book: &Arc<PunchBook>, to: PeerId, secs: u64) {
    advance(Duration::from_secs(secs) - MOMENT).await;
    assert!(!free(book, to), "open before {secs} s");
    advance(MOMENT).await;
    assert!(free(book, to), "closed after {secs} s");
}

/// A known peer with a proven direct path, one second ago.
async fn proven(book: &Arc<PunchBook>, to: PeerId) {
    assert!(free(book, to));
    book.direct(to, Instant::now());
    advance(SECOND).await;
}

fn two_at_once(book: &Arc<PunchBook>, to: PeerId) -> bool {
    let first = ask(book, to);
    let second = ask(book, to);
    first.is_some() && second.is_some()
}

#[tokio::test(start_paused = true)]
async fn a_second_dial_to_the_same_peer_does_not_punch() {
    let book = book();
    let first = ask(&book, pid(1));
    assert!(first.is_some());
    assert!(ask(&book, pid(1)).is_none());
}

#[tokio::test(start_paused = true)]
async fn another_peer_punches_at_the_same_time() {
    let book = book();
    let _first = ask(&book, pid(1));
    assert!(ask(&book, pid(2)).is_some());
}

#[tokio::test(start_paused = true)]
async fn a_dropped_ticket_gives_the_place_back() {
    let book = book();
    drop(ask(&book, pid(1)));
    assert!(free(&book, pid(1)));
}

#[tokio::test(start_paused = true)]
async fn a_long_punch_without_a_path_starts_a_pause() {
    let book = book();
    for secs in [60, 120, 240, 480, 600, 600] {
        punch_for(&book, pid(1), 20 * SECOND).await;
        assert_paused_for(&book, pid(1), secs).await;
    }
    punch_for(&book, pid(2), 20 * SECOND - MOMENT).await;
    assert!(free(&book, pid(2)), "a short punch started a pause");
}

#[tokio::test(start_paused = true)]
async fn after_a_pause_one_punch_runs_at_a_time() {
    let book = book();
    punch_for(&book, pid(1), 20 * SECOND).await;
    advance(60 * SECOND).await;
    let _one = ask(&book, pid(1)).expect("the pause is over");
    assert!(ask(&book, pid(1)).is_none());
}

#[tokio::test(start_paused = true)]
async fn after_a_direct_path_every_dial_punches() {
    let book = book();
    proven(&book, pid(1)).await;
    assert!(two_at_once(&book, pid(1)));
}

#[tokio::test(start_paused = true)]
async fn a_direct_path_to_an_unknown_peer_changes_nothing() {
    let book = book();
    book.direct(pid(1), Instant::now());
    assert!(!two_at_once(&book, pid(1)));
}

#[tokio::test(start_paused = true)]
async fn a_direct_path_ends_the_pause() {
    let book = book();
    punch_for(&book, pid(1), 20 * SECOND).await;
    advance(60 * SECOND).await;
    punch_for(&book, pid(1), 20 * SECOND).await;
    book.direct(pid(1), Instant::now());
    assert!(free(&book, pid(1)));
    advance(SECOND).await;
    punch_for(&book, pid(1), 20 * SECOND).await;
    assert_paused_for(&book, pid(1), 60).await;
}

#[tokio::test(start_paused = true)]
async fn a_failed_punch_older_than_the_direct_path_changes_nothing() {
    let book = book();
    let old = ask(&book, pid(1)).expect("a free place");
    advance(5 * SECOND).await;
    book.direct(pid(1), Instant::now());
    advance(30 * SECOND).await;
    drop(old);
    assert!(two_at_once(&book, pid(1)));
}

#[tokio::test(start_paused = true)]
async fn a_path_proven_at_the_start_of_a_punch_keeps_it_free() {
    let book = book();
    assert!(free(&book, pid(1)));
    book.direct(pid(1), Instant::now());
    punch_for(&book, pid(1), 20 * SECOND).await;
    assert!(free(&book, pid(1)));
}

#[tokio::test(start_paused = true)]
async fn a_failed_punch_after_the_direct_path_starts_a_pause() {
    let book = book();
    proven(&book, pid(1)).await;
    punch_for(&book, pid(1), 20 * SECOND).await;
    assert_paused_for(&book, pid(1), 60).await;
}

#[tokio::test(start_paused = true)]
async fn a_ticket_gives_back_only_its_own_place() {
    let book = book();
    proven(&book, pid(1)).await;
    let first = ask(&book, pid(1));
    let _second = ask(&book, pid(1));
    advance(20 * SECOND).await;
    drop(first);
    advance(60 * SECOND).await;
    assert!(!free(&book, pid(1)), "the second punch lost its place");
}

#[tokio::test(start_paused = true)]
async fn punches_that_fail_together_start_one_pause() {
    let book = book();
    proven(&book, pid(1)).await;
    let tickets = [(); 3].map(|()| ask(&book, pid(1)).expect("a proven path"));
    advance(20 * SECOND).await;
    drop(tickets);
    assert_paused_for(&book, pid(1), 60).await;
    punch_for(&book, pid(1), 20 * SECOND).await;
    assert_paused_for(&book, pid(1), 120).await;
}

#[tokio::test(start_paused = true)]
async fn a_failed_relay_ends_the_pause() {
    let book = book();
    punch_for(&book, pid(1), 20 * SECOND).await;
    book.relay_failed(pid(1));
    assert!(free(&book, pid(1)));
    proven(&book, pid(2)).await;
    book.relay_failed(pid(2));
    assert!(two_at_once(&book, pid(2)), "the direct path was forgotten");
}

#[tokio::test(start_paused = true)]
async fn a_network_change_forgets_everything() {
    let book = book();
    punch_for(&book, pid(2), 20 * SECOND).await;
    let old = ask(&book, pid(1)).expect("a free place");
    book.forget_all();
    assert!(free(&book, pid(2)), "the pause stayed");
    let _new = ask(&book, pid(1)).expect("an empty book");
    advance(30 * SECOND).await;
    drop(old);
    assert!(!free(&book, pid(1)), "the old ticket took the place away");
}

#[tokio::test(start_paused = true)]
async fn a_ticket_from_before_a_network_change_starts_no_pause() {
    let book = book();
    let old = ask(&book, pid(3)).expect("a free place");
    book.forget_all();
    assert!(free(&book, pid(3)));
    advance(30 * SECOND).await;
    drop(old);
    assert!(free(&book, pid(3)));
}

#[tokio::test(start_paused = true)]
async fn an_idle_node_does_not_punch_a_random_nat() {
    let book = book();
    assert!(book.ask(pid(1), true, true, Instant::now()).is_none());
    assert!(book.ask(pid(1), true, false, Instant::now()).is_some());
}

#[tokio::test(start_paused = true)]
async fn an_idle_node_punches_an_unknown_nat() {
    let book = book();
    assert!(book.ask(pid(1), false, true, Instant::now()).is_some());
}

/// Asks for one place of each of the other peers with these numbers.
fn ask_others(book: &Arc<PunchBook>, numbers: std::ops::RangeInclusive<usize>) {
    for n in numbers {
        let mut seed = [1u8; 32];
        seed[..8].copy_from_slice(&(n as u64).to_le_bytes());
        assert!(free(book, NodeSecret::from_bytes(&seed).peer_id()));
    }
}

/// A paused peer, then as many other peers as `others`. Whether the first one is free then.
fn paused_then_others(others: usize) -> bool {
    let book = book();
    book.pause_for_tests(pid(0));
    ask_others(&book, 1..=others);
    free(&book, pid(0))
}

#[tokio::test(start_paused = true)]
async fn a_full_book_drops_the_oldest_peer() {
    assert!(!paused_then_others(MAX_BOOK_PEERS - 1));
    assert!(paused_then_others(MAX_BOOK_PEERS));
}

#[tokio::test(start_paused = true)]
async fn a_peer_that_was_asked_again_stays_in_a_full_book() {
    let book = book();
    book.pause_for_tests(pid(0));
    ask_others(&book, 1..=MAX_BOOK_PEERS - 1);
    assert!(!free(&book, pid(0)));
    ask_others(&book, MAX_BOOK_PEERS..=MAX_BOOK_PEERS);
    assert!(!free(&book, pid(0)), "the peer asked last was dropped");
}

#[tokio::test(start_paused = true)]
async fn a_move_to_the_direct_path_is_noted() {
    let book = book();
    book.pause_for_tests(pid(1));
    let (path, seen) = watch::channel(RelayPath::Relayed);
    book.note_path(pid(1), Some(seen));
    yield_now().await;
    assert!(!free(&book, pid(1)), "a relayed path counted as direct");
    path.send_replace(RelayPath::Direct);
    yield_now().await;
    assert!(free(&book, pid(1)));
}

#[tokio::test(start_paused = true)]
async fn a_stream_that_closes_on_the_relay_proves_no_path() {
    let book = book();
    book.pause_for_tests(pid(1));
    let (path, seen) = watch::channel(RelayPath::Relayed);
    book.note_path(pid(1), Some(seen));
    drop(path);
    yield_now().await;
    assert!(!free(&book, pid(1)));
}

#[tokio::test(start_paused = true)]
async fn a_session_without_a_relay_path_is_direct() {
    let book = book();
    book.pause_for_tests(pid(1));
    book.note_path(pid(1), None);
    assert!(free(&book, pid(1)));
}
