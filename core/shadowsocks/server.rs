//! The Shadowsocks-2022 server: accepts phones on one TCP port and leads their streams
//! into the local SOCKS5 proxy of the node.

use std::net::TcpListener as StdListener;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use anyhow::{Context, Result};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::{watch, OwnedSemaphorePermit, Semaphore};
use tokio::task::{JoinHandle, JoinSet};

use super::cipher::KEY_LEN;
use super::handshake::{accept, Accepted};
use super::keyring::KeyRing;
use super::replay::SaltCache;
use super::revoke::{watch as watch_keys, Registry};
use super::throttle::Throttle;
use super::{hop, relay};
use crate::node::output::{say, spawn, spawn_in};
use crate::proxy::ProxyFace;

/// Seconds since the UNIX epoch. One clock for the time window and for the salt memory.
pub(super) type Clock = Arc<dyn Fn() -> u64 + Send + Sync>;

/// Most handshakes that run at the same time. A probe flood cannot take more descriptors.
const MAX_HANDSHAKES: usize = 64;

/// State shared by all connections of one server.
pub(super) struct ServerShared {
    pub keys: KeyRing,
    pub salts: Mutex<SaltCache>,
    pub throttle: Throttle,
    pub registry: Arc<Registry>,
    pub face: watch::Receiver<ProxyFace>,
    pub clock: Clock,
    pub slots: Arc<Semaphore>,
}

impl ServerShared {
    /// Read the key file and close the connections of removed keys.
    pub fn sweep(&self) {
        let keys = self.keys.current(&self.throttle);
        self.registry.drop_revoked(&keys);
    }
}

pub fn unix_clock() -> Clock {
    Arc::new(|| {
        let now = SystemTime::now().duration_since(UNIX_EPOCH);
        now.map(|d| d.as_secs()).unwrap_or(0)
    })
}

/// Open the port on all IPv4 addresses and serve phones until the task ends.
pub fn spawn_server(
    port: u16,
    keys_dir: PathBuf,
    face: watch::Receiver<ProxyFace>,
) -> Result<JoinHandle<()>> {
    let listener = StdListener::bind(("0.0.0.0", port))
        .with_context(|| format!("cannot take TCP port {port} for Shadowsocks"))?;
    Ok(start(listener, keys_dir, face, unix_clock(), MAX_HANDSHAKES)?.0)
}

pub(super) fn start(
    listener: StdListener,
    keys_dir: PathBuf,
    face: watch::Receiver<ProxyFace>,
    clock: Clock,
    max_handshakes: usize,
) -> Result<(JoinHandle<()>, Arc<ServerShared>)> {
    listener.set_nonblocking(true)?;
    let listener = TcpListener::from_std(listener)?;
    let shared = Arc::new(ServerShared {
        keys: KeyRing::new(keys_dir),
        salts: Mutex::new(SaltCache::new()),
        throttle: Throttle::default(),
        registry: Arc::new(Registry::default()),
        face,
        clock,
        slots: Arc::new(Semaphore::new(max_handshakes)),
    });
    let addr = listener.local_addr()?;
    say(
        "shadowsocks",
        format!("accepting connections on 0.0.0.0:{}", addr.port()),
    );
    let task = spawn(run(listener, shared.clone()));
    Ok((task, shared))
}

async fn run(listener: TcpListener, shared: Arc<ServerShared>) {
    tokio::select! {
        _ = accept_loop(listener, shared.clone()) => {}
        _ = watch_keys(shared) => {}
    }
}

async fn accept_loop(listener: TcpListener, shared: Arc<ServerShared>) {
    let mut set = JoinSet::new();
    loop {
        match listener.accept().await {
            Ok((tcp, _)) => match shared.slots.clone().try_acquire_owned() {
                Ok(slot) => {
                    tune_phone_socket(&shared, &tcp);
                    spawn_in(&mut set, serve(shared.clone(), tcp, slot));
                }
                Err(_) => refuse(&shared, tcp, "too many handshakes"),
            },
            Err(e) => {
                say("shadowsocks", format!("accepting a connection failed: {e}"));
                tokio::time::sleep(Duration::from_secs(1)).await;
            }
        }
        while set.try_join_next().is_some() {}
    }
}

/// Let the system find a phone that left the network without a FIN.
pub(super) fn tune_phone_socket(shared: &ServerShared, stream: &TcpStream) {
    let alive = socket2::TcpKeepalive::new()
        .with_time(Duration::from_secs(60))
        .with_interval(Duration::from_secs(15));
    #[cfg(any(target_os = "linux", target_os = "android", target_os = "macos"))]
    let alive = alive.with_retries(4);
    if let Err(e) = socket2::SockRef::from(stream).set_tcp_keepalive(&alive) {
        shared
            .throttle
            .say("keepalive", format!("cannot set TCP keepalive: {e}"));
    }
}

async fn serve(shared: Arc<ServerShared>, mut stream: TcpStream, slot: OwnedSemaphorePermit) {
    let keys = shared.keys.current(&shared.throttle);
    let now = (shared.clock)();
    let result = accept(&mut stream, &keys, &shared.salts, now).await;
    drop(slot);
    match result {
        Ok(accepted) => {
            let name = keys.names[accepted.index].clone();
            let key = (keys.psks[accepted.index], keys.members[accepted.index]);
            if let Err(why) = bridge(&shared, stream, accepted, (&name, key), now).await {
                shared.throttle.say(why, format!("connection ended: {why}"));
            }
        }
        Err(why) => refuse(&shared, stream, why),
    }
}

/// Close with RST and no answer, so a probe learns nothing.
fn refuse(shared: &ServerShared, stream: TcpStream, why: &'static str) {
    shared
        .throttle
        .say(why, format!("connection refused: {why}"));
    let _ = socket2::SockRef::from(&stream).set_linger(Some(Duration::ZERO));
}

async fn bridge(
    shared: &ServerShared,
    stream: TcpStream,
    accepted: Accepted,
    who: (&str, ([u8; KEY_LEN], bool)),
    now: u64,
) -> Result<(), &'static str> {
    let target = &accepted.request.target;
    let hop = match hop::connect(&shared.face, target, accepted.request.port, who.1 .1).await {
        Ok(hop) => hop,
        Err(why) => {
            refuse(shared, stream, why);
            return Ok(());
        }
    };
    let task = spawn(relay::run(stream, hop, accepted, now));
    let _entry = shared.registry.add(who.0, who.1, task.abort_handle());
    match task.await {
        Ok(Err(_)) => Err("relay failed"),
        _ => Ok(()),
    }
}

#[cfg(test)]
#[path = "server_clock_tests.rs"]
mod clock_tests;
#[cfg(test)]
#[path = "server_tests.rs"]
mod tests;
