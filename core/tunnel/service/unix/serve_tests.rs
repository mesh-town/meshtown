use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::UnixStream;
use tokio::sync::Semaphore;
use tokio_util::sync::CancellationToken;

use super::{accept_loop, admits, read_users, start_up, sys, Places, Steps, USERS_FILE};
use crate::tunnel::service::hold::Hold;
use crate::tunnel::service::proto::{error_line, NOT_ALLOWED, NOT_OWNER};
use crate::tunnel::service::real::SystemRunner;
use crate::tunnel::service::session::{Owner, Run, Runner, Sessions, Up};

fn dir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("mt-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn my_uid() -> u32 {
    // SAFETY: `getuid` has no arguments and cannot fail.
    unsafe { libc::getuid() }
}

/// A uid that is not root, not the test user, and not on any list.
const STRANGER: u32 = 54_321;

/// The peer of a connection with the uid replaced by `STRANGER`.
fn stranger(stream: &UnixStream) -> Option<(u32, u32)> {
    sys::peer(stream).map(|(_, pid)| (STRANGER, pid))
}

/// A service on a socket in `dir`; the token stops it.
fn start(dir: &std::path::Path) -> (PathBuf, CancellationToken) {
    start_with(dir, sys::peer)
}

/// A service that sees every client as `STRANGER`, also when the test runs as root.
fn start_as_stranger(dir: &std::path::Path) -> (PathBuf, CancellationToken) {
    start_with(dir, stranger)
}

fn start_with(dir: &std::path::Path, peer: super::Peer) -> (PathBuf, CancellationToken) {
    let socket = dir.join("s.sock");
    let listener = sys::bind(&socket).unwrap();
    let sessions = Arc::new(Sessions::new(SystemRunner));
    let stop = CancellationToken::new();
    crate::node::output::spawn(accept_loop(
        listener,
        dir.to_path_buf(),
        sessions,
        stop.clone(),
        peer,
        Places::default(),
    ));
    (socket, stop)
}

async fn ask(socket: &std::path::Path, line: &str) -> String {
    let mut stream = UnixStream::connect(socket).await.unwrap();
    let _ = stream.write_all(format!("{line}\n").as_bytes()).await;
    let mut answer = String::new();
    stream.read_to_string(&mut answer).await.unwrap();
    answer.trim_end().to_string()
}

#[test]
fn admits_root_and_listed_uid() {
    assert!(admits(0, &[]));
    assert!(admits(501, &[502, 501]));
    assert!(!admits(501, &[]));
    assert!(!admits(501, &[502]));
    let dir = dir("users");
    std::fs::write(dir.join(USERS_FILE), "501\n\n x\n 502 \n").unwrap();
    assert_eq!(read_users(&dir), vec![501, 502]);
    assert_eq!(read_users(&dir.join("none")), Vec::<u32>::new());
    let _ = std::fs::remove_dir_all(&dir);
}

#[tokio::test]
async fn unlisted_uid_gets_error_line() {
    let dir = dir("unlisted");
    let (socket, stop) = start_as_stranger(&dir);
    let answer = ask(&socket, "status").await;
    assert_eq!(answer, error_line(NOT_ALLOWED));
    assert_eq!(
        answer,
        r#"{"error":"this user may not use the tunnel service"}"#
    );
    stop.cancel();
    let _ = std::fs::remove_dir_all(&dir);
}

#[tokio::test]
async fn users_file_read_per_connection() {
    let dir = dir("perconn");
    let (socket, stop) = start_as_stranger(&dir);
    assert_eq!(ask(&socket, "status").await, error_line(NOT_ALLOWED));
    std::fs::write(dir.join(USERS_FILE), format!("{STRANGER}\n")).unwrap();
    assert!(ask(&socket, "status").await.contains(r#""state":"off""#));
    std::fs::write(dir.join(USERS_FILE), "").unwrap();
    assert_eq!(ask(&socket, "status").await, error_line(NOT_ALLOWED));
    stop.cancel();
    let _ = std::fs::remove_dir_all(&dir);
}

#[tokio::test]
async fn serves_status_over_socket() {
    let dir = dir("status");
    std::fs::write(dir.join(USERS_FILE), format!("{}\n", my_uid())).unwrap();
    let (socket, stop) = start(&dir);
    let answer = ask(&socket, "status").await;
    assert!(answer.contains(r#""state":"off""#), "{answer}");
    assert!(answer.contains(r#""proto":5"#), "{answer}");
    stop.cancel();
    let _ = std::fs::remove_dir_all(&dir);
}

#[tokio::test]
async fn accept_loop_returns_on_stop() {
    let dir = dir("stop");
    let listener = sys::bind(&dir.join("s.sock")).unwrap();
    let sessions = Arc::new(Sessions::new(SystemRunner));
    let stop = CancellationToken::new();
    let looped = crate::node::output::spawn(accept_loop(
        listener,
        dir.clone(),
        sessions,
        stop.clone(),
        sys::peer,
        Places::default(),
    ));
    stop.cancel();
    let done = tokio::time::timeout(Duration::from_secs(5), looped).await;
    assert!(done.is_ok(), "the loop kept running after the stop");
    let _ = std::fs::remove_dir_all(&dir);
}

/// Steps that write their name into a log; `bind` fails when `bind_fails` is set.
struct Recorded {
    log: Mutex<Vec<&'static str>>,
    bind_fails: bool,
    dir: PathBuf,
}

impl Recorded {
    fn new(name: &str, bind_fails: bool) -> Arc<Self> {
        Arc::new(Self {
            log: Mutex::new(Vec::new()),
            bind_fails,
            dir: dir(name),
        })
    }

    fn note(&self, step: &'static str) {
        self.log.lock().unwrap().push(step);
    }

    fn seen(&self) -> Vec<&'static str> {
        self.log.lock().unwrap().clone()
    }
}

impl Steps for Recorded {
    fn restore_dns(&self) {
        self.note("dns");
    }

    fn arm_hold(&self) {
        self.note("hold");
    }

    fn restore_route(&self) {
        self.note("route");
    }

    fn bind(&self) -> anyhow::Result<tokio::net::UnixListener> {
        self.note("bind");
        anyhow::ensure!(!self.bind_fails, "no socket");
        Ok(sys::bind(&self.dir.join("s"))?)
    }
}

#[tokio::test]
async fn run_arms_the_hold_before_the_route_and_the_socket() {
    let steps = Recorded::new("order", false);
    let listener = start_up(steps.clone()).await;
    assert!(listener.is_ok());
    assert_eq!(steps.seen(), ["dns", "hold", "route", "bind"]);
}

#[tokio::test]
async fn a_socket_that_fails_after_the_wall_is_an_error_and_the_wall_stays() {
    let steps = Recorded::new("nobind", true);
    let err = start_up(steps.clone()).await.unwrap_err();
    assert!(format!("{err:#}").contains("no socket"));
    // The log ends at `bind`: no step takes the wall down.
    assert_eq!(steps.seen(), ["dns", "hold", "route", "bind"]);
}

/// A runner that touches nothing: its owner lives, and its tunnel is up until it is stopped.
struct Quiet;

struct Alive;

impl Owner for Alive {
    fn alive(&self) -> bool {
        true
    }
}

impl Runner for Quiet {
    type Owner = Alive;

    fn owner(&self, _pid: u32) -> Option<Alive> {
        Some(Alive)
    }

    async fn run(&self, _run: Run, stop: CancellationToken, up: Up) -> anyhow::Result<()> {
        up.ready("tun0".to_string());
        stop.cancelled().await;
        Ok(())
    }

    async fn refresh(&self, previous: String) -> String {
        previous
    }

    fn hold(&self, _hold: Option<&Hold>) -> anyhow::Result<()> {
        Ok(())
    }

    fn save_hold(&self, _hold: &Hold) -> anyhow::Result<()> {
        Ok(())
    }

    fn saved_hold(&self) -> Option<Hold> {
        None
    }
}

const OWNER_UID: u32 = 11_111;
const OTHER_UID: u32 = 22_222;

fn owner_client(_: &UnixStream) -> Option<(u32, u32)> {
    Some((OWNER_UID, 10))
}

fn same_user_client(_: &UnixStream) -> Option<(u32, u32)> {
    Some((OWNER_UID, 20))
}

fn other_user_client(_: &UnixStream) -> Option<(u32, u32)> {
    Some((OTHER_UID, 30))
}

#[tokio::test]
async fn the_socket_gives_the_user_of_the_client() {
    let dir = dir("caller");
    std::fs::write(dir.join(USERS_FILE), format!("{OWNER_UID}\n{OTHER_UID}\n")).unwrap();
    let sessions = Arc::new(Sessions::new(Quiet));
    let stop = CancellationToken::new();
    let peers: [(&str, super::Peer); 3] = [
        ("a", owner_client),
        ("b", same_user_client),
        ("c", other_user_client),
    ];
    let sockets = peers.map(|(name, peer)| {
        let socket = dir.join(name);
        let listener = sys::bind(&socket).unwrap();
        crate::node::output::spawn(accept_loop(
            listener,
            dir.clone(),
            sessions.clone(),
            stop.clone(),
            peer,
            Places::default(),
        ));
        socket
    });
    let [owner, same, other] = sockets;
    let started = ask(&owner, r#"start {"socks":1080,"apps":[]}"#).await;
    assert!(!started.contains("error"), "{started}");
    let hold = r#"hold {"apps":["new.exe"],"hold":true}"#;
    assert_eq!(ask(&other, hold).await, error_line(NOT_OWNER));
    let taken = ask(&same, hold).await;
    assert!(!taken.contains("error"), "{taken}");
    stop.cancel();
    sessions.shutdown().await;
    let _ = std::fs::remove_dir_all(&dir);
}

/// A limit for a wait that only a fault can reach.
const LONG: Duration = Duration::from_secs(60);

/// A service on the socket `name` of `dir` with the given places.
fn start_placed(
    dir: &std::path::Path,
    name: &str,
    peer: super::Peer,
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

async fn closed_without_answer(socket: &std::path::Path) -> bool {
    let stream = UnixStream::connect(socket).await.unwrap();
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
