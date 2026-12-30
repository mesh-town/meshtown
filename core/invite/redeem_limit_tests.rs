//! The connection time limit of the invite join client (`redeem.rs`) on a paused clock. The client transport is a
//! wrapper over `mem` whose `connect` to one member is slow, fails late or never ends.

use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use tokio::time::{sleep, timeout, Instant};

use super::{redeem_with, Progress, RedeemOpts, CONNECT_LIMIT};
use crate::invite::test_responder::{head, ignore, key_frame, opts, own_key, owner, Responder};
use crate::members::network_key::NetworkKey;
use crate::transport::net::facade::test_support::{addr, pid, secret, Spy};
use crate::transport::net::{
    BoxFuture, MemNet, NetError, NetInfo, NetResult, PeerAddr, PeerConn, PeerId, RelayRef,
    ServiceId, Transport,
};
use crate::transport::net_mainline::unix_now;

/// A dial that punches a NAT slowly: longer than a silent member takes, shorter than the limit.
const SLOW_DIAL: Duration = Duration::from_secs(17);
/// When the dial that fails by itself returns its error.
const FAILS_AFTER: Duration = Duration::from_secs(10);
/// The allowed lag of a timer.
const SLACK: Duration = Duration::from_millis(100);

#[tokio::test(start_paused = true)]
async fn slow_connect_gives_the_key() {
    // given: the only member answers after a slow dial
    let net = MemNet::new();
    let member = member(&net);
    let client = client(&net, pid(3), Dial::Slow);
    let started = Instant::now();
    // when: a join that keeps failing would go round for ever on the paused clock, so it has its own end
    let peers = [member.addr()];
    let (head, opts, owner) = (head(), far(), owner());
    let join = redeem_with(client, &head, &peers, &opts, &ignore, &owner);
    let got = timeout(Duration::from_secs(60), join)
        .await
        .expect("the join ends");
    // then: the key, from one attempt without a pause between rounds
    assert_own_key(got.expect("the key"));
    let took = started.elapsed();
    assert!(took >= SLOW_DIAL, "{took:?}");
    assert!(took < SLOW_DIAL + Duration::from_secs(1), "{took:?}");
}

#[tokio::test(start_paused = true)]
async fn hanging_connect_ends_at_the_limit() {
    // given: the dial to member 2 never ends, member 3 has the key
    let asked_after = ask_past_member_2(Dial::Hang, far()).await;
    // then
    assert!(asked_after >= CONNECT_LIMIT, "{asked_after:?}");
    assert!(asked_after < CONNECT_LIMIT + SLACK, "{asked_after:?}");
}

#[tokio::test(start_paused = true)]
async fn invite_deadline_cuts_a_hanging_connect() {
    // given: the invite ends in 20 s, before the connection limit
    let ends = RedeemOpts {
        deadline_unix: unix_now() + 20,
        ..opts()
    };
    let asked_after = ask_past_member_2(Dial::Hang, ends).await;
    // then: the deadline ends the dial; the real clock may take a second or two of it
    assert!(asked_after > Duration::from_secs(15), "{asked_after:?}");
    assert!(
        asked_after < Duration::from_secs(20) + SLACK,
        "{asked_after:?}"
    );
}

#[tokio::test(start_paused = true)]
async fn failed_connect_moves_on_at_once() {
    // given: the dial to member 2 fails by itself
    let asked_after = ask_past_member_2(Dial::Fail, far()).await;
    // then: member 3 is asked when the error comes, not at the limit
    assert!(asked_after >= FAILS_AFTER, "{asked_after:?}");
    assert!(asked_after < FAILS_AFTER + SLACK, "{asked_after:?}");
}

/// Joins through members 2 and 3, where the dial to member 2 goes as `dial` says; returns when member 3 was asked.
async fn ask_past_member_2(dial: Dial, opts: RedeemOpts) -> Duration {
    let net = MemNet::new();
    let member = member(&net);
    let client = client(&net, pid(2), dial);
    let peers = [addr(2, &[]), member.addr()];
    let asked: Mutex<Option<Duration>> = Mutex::default();
    let started = Instant::now();
    let progress = |p: Progress| {
        if p == Progress::Asking(pid(3)) {
            *asked.lock().unwrap_or_else(PoisonError::into_inner) = Some(started.elapsed());
        }
    };
    let got = redeem_with(client, &head(), &peers, &opts, &progress, &owner()).await;
    assert_own_key(got.expect("the key from member 3"));
    let asked = asked.lock().unwrap_or_else(PoisonError::into_inner);
    asked.expect("member 3 was asked")
}

fn member(net: &Arc<MemNet>) -> Responder {
    Responder::start(Spy::on(net, &secret(3)).shared(), 3, key_frame())
}

fn client(net: &Arc<MemNet>, odd: PeerId, dial: Dial) -> Arc<dyn Transport> {
    Arc::new(Delayed {
        inner: Spy::on(net, &secret(1)).shared(),
        odd,
        dial,
    })
}

/// An invite deadline far enough that only the connection limit can cut a dial.
fn far() -> RedeemOpts {
    RedeemOpts {
        deadline_unix: unix_now() + 3600,
        ..opts()
    }
}

fn assert_own_key(got: NetworkKey) {
    assert_eq!(got.to_bytes(), own_key().to_bytes());
}

/// How `connect` to the odd member goes.
#[derive(Clone, Copy)]
enum Dial {
    Slow,
    Fail,
    Hang,
}

/// A wrapper transport: `connect` to `odd` goes as `dial` says; the rest is delegated.
struct Delayed {
    inner: Arc<dyn Transport>,
    odd: PeerId,
    dial: Dial,
}

impl Transport for Delayed {
    fn kind(&self) -> &'static str {
        self.inner.kind()
    }
    fn me(&self) -> PeerId {
        self.inner.me()
    }
    fn local_addr(&self) -> PeerAddr {
        self.inner.local_addr()
    }
    fn can_reach(&self, to: &PeerAddr) -> bool {
        self.inner.can_reach(to)
    }
    fn add_hints(&self, addr: &PeerAddr) {
        self.inner.add_hints(addr)
    }
    fn set_relays(&self, relays: &[RelayRef]) {
        self.inner.set_relays(relays)
    }
    fn serve(&self, svcs: &[ServiceId]) {
        self.inner.serve(svcs)
    }
    fn connect(
        &self,
        to: &PeerAddr,
        svc: ServiceId,
    ) -> BoxFuture<'_, NetResult<Arc<dyn PeerConn>>> {
        let open = self.inner.connect(to, svc);
        if to.id != self.odd {
            return open;
        }
        let dial = self.dial;
        Box::pin(async move {
            match dial {
                Dial::Slow => {
                    sleep(SLOW_DIAL).await;
                    open.await
                }
                Dial::Fail => {
                    sleep(FAILS_AFTER).await;
                    Err(NetError::Timeout)
                }
                Dial::Hang => std::future::pending().await,
            }
        })
    }
    fn accept(&self) -> BoxFuture<'_, Option<(ServiceId, Arc<dyn PeerConn>)>> {
        self.inner.accept()
    }
    fn net_info(&self) -> NetInfo {
        self.inner.net_info()
    }
    fn close(&self) -> BoxFuture<'_, ()> {
        self.inner.close()
    }
}
