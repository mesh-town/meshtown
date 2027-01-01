//! Tests of the places for open connections of the service socket.

use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::UnixStream;
use tokio::sync::Semaphore;
use tokio_util::sync::CancellationToken;

use super::super::{accept_loop, sys, Peer, Places, USERS_FILE};
use super::{ask, dir, my_uid, owner_client, stranger, Quiet, OWNER_UID};
use crate::tunnel::service::proto::{error_line, NOT_ALLOWED};
use crate::tunnel::service::session::Sessions;

/// A limit for a wait that only a fault can reach.
const LONG: Duration = Duration::from_secs(60);

/// A service on the socket `name` of `dir` with the given places.
fn start_placed(
    dir: &std::path::Path,
    name: &str,
    peer: Peer,
    places: &Places,
) -> (PathBuf, CancellationToken) {
    let socket = dir.join(name);
    let listener = sys::bind(&socket).unwrap();
    let sessions = Arc::new(Sessions::new(Quiet));
    let stop = CancellationToken::new();
    crate::node::output::spawn(accept_loop(
        listener,
        dir.to_path_buf(),
        sessions,
        stop.clone(),
        peer,
        places.clone(),
    ));
    (socket, stop)
}

/// What a client that only reads gets before the end; a reset is an end too.
async fn heard(mut stream: UnixStream) -> Vec<u8> {
    let mut got = Vec::new();
    let read = tokio::time::timeout(LONG, stream.read_to_end(&mut got)).await;
    let _ = read.expect("the connection stayed open");
    got
}

/// Sends a request and reads to the end; a refused write is not an error, the other end may be closed already.
async fn closed_without_answer(socket: &std::path::Path) -> bool {
    let mut stream = UnixStream::connect(socket).await.unwrap();
    let _ = stream.write_all(b"status\n").await;
    heard(stream).await.is_empty()
}

async fn until_free(set: &Semaphore, places: usize) {
    let wait = async {
        while set.available_permits() != places {
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
    };
    tokio::time::timeout(LONG, wait)
        .await
        .expect("the places did not get to the count");
}

#[test]
fn the_places_are_64_for_users_and_8_for_others() {
    let places = Places::default();
    assert_eq!(places.users.available_permits(), 64);
    assert_eq!(places.others.available_permits(), 8);
}

#[tokio::test]
async fn a_stranger_without_a_place_gets_no_answer() {
    let dir = dir("noplace");
    let places = Places::new(1, 0);
    let (socket, stop) = start_placed(&dir, "s", stranger, &places);
    assert!(closed_without_answer(&socket).await);
    stop.cancel();
    let _ = std::fs::remove_dir_all(&dir);
}

#[tokio::test]
async fn strangers_do_not_take_the_places_of_users() {
    let dir = dir("apart");
    std::fs::write(dir.join(USERS_FILE), format!("{}\n", my_uid())).unwrap();
    let places = Places::new(1, 0);
    let (closed, stop_closed) = start_placed(&dir, "a", stranger, &places);
    let (open, stop_open) = start_placed(&dir, "b", sys::peer, &places);
    assert!(closed_without_answer(&closed).await);
    let answer = ask(&open, "status").await;
    assert!(answer.contains(r#""state":"off""#), "{answer}");
    stop_closed.cancel();
    stop_open.cancel();
    let _ = std::fs::remove_dir_all(&dir);
}

#[tokio::test]
async fn a_place_returns_after_the_connection() {
    let dir = dir("returns");
    let places = Places::new(0, 1);
    let (socket, stop) = start_placed(&dir, "s", stranger, &places);
    assert_eq!(ask(&socket, "status").await, error_line(NOT_ALLOWED));
    until_free(&places.others, 1).await;
    assert_eq!(ask(&socket, "status").await, error_line(NOT_ALLOWED));
    stop.cancel();
    let _ = std::fs::remove_dir_all(&dir);
}

#[tokio::test]
async fn a_user_over_the_limit_is_closed_until_a_place_is_free() {
    let dir = dir("full");
    std::fs::write(dir.join(USERS_FILE), format!("{OWNER_UID}\n")).unwrap();
    let places = Places::new(1, 1);
    let (socket, stop) = start_placed(&dir, "s", owner_client, &places);
    // A client that says nothing keeps its place.
    let silent = UnixStream::connect(&socket).await.unwrap();
    until_free(&places.users, 0).await;
    assert!(closed_without_answer(&socket).await);
    drop(silent);
    until_free(&places.users, 1).await;
    let answer = ask(&socket, "status").await;
    assert!(answer.contains(r#""state":"off""#), "{answer}");
    stop.cancel();
    let _ = std::fs::remove_dir_all(&dir);
}

#[tokio::test]
async fn a_user_without_a_place_gets_no_answer() {
    let dir = dir("nouserplace");
    std::fs::write(dir.join(USERS_FILE), format!("{OWNER_UID}\n")).unwrap();
    let places = Places::new(0, 1);
    let (socket, stop) = start_placed(&dir, "s", owner_client, &places);
    assert!(closed_without_answer(&socket).await);
    stop.cancel();
    let _ = std::fs::remove_dir_all(&dir);
}

fn unknown_client(_: &UnixStream) -> Option<(u32, u32)> {
    None
}

#[tokio::test]
async fn a_client_without_a_known_user_is_closed() {
    let dir = dir("nopeer");
    let places = Places::default();
    let (socket, stop) = start_placed(&dir, "s", unknown_client, &places);
    assert!(closed_without_answer(&socket).await);
    stop.cancel();
    let _ = std::fs::remove_dir_all(&dir);
}
