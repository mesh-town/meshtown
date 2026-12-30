//! Dials DHT connections of the node and checks the other side's key.

use super::dial_stages::{rehearse, Stage};
use super::held::Held;
use super::hints::HintBook;
use super::own_addr::own_hints;
use super::phases::{direct_then_relay, limited, Limit, Phase};
use super::punch_book::PunchBook;
use super::race::first_ok;
use super::relay::RelayDial;
use super::slots::{DialSlot, DialSlots};
use super::{dht_error_to_net_error, CONNECT_LIMIT, DIRECT_LIMIT, RELAY_LIMIT, SLOW_PUNCH_LIMIT};
use crate::transport::net::error::{NetError, NetResult};
use crate::transport::net::id::PeerId;
use crate::transport::net::stream::BoxFuture;
use crate::transport::net_hyper::conn::StreamDialer;
use crate::transport::net_hyper::keys::peer_of;
use crate::transport::net_hyper::link::{relay_label, PathFacts};
use crate::transport::net_hyper::relay::{RelayCandidate, RelayPick};
use std::net::{SocketAddr, SocketAddrV4};
use std::sync::Arc;
use std::time::Instant;
use townjump_dht::{ConnectOpts, Dht, DhtConnection, Duplex, RelayAddress, RelayThrough};
use townjump_dht_peeroxide::PeeroxideDht;

pub(super) struct NodeDialer {
    pub(super) node: Arc<PeeroxideDht>,
    /// Simultaneous dials: the incoming queue of the townjump server has 16 slots, a larger burst drops connections.
    pub(super) slots: DialSlots,
    /// Addresses for direct dials, and those that worked.
    pub(super) hints: HintBook,
    /// Relay candidates for dials and the memory of which relay worked.
    pub(super) relay: RelayDial,
    /// Which peers may get a punch now, when the dial also has a relay.
    pub(super) punch: Arc<PunchBook>,
}

/// Options of a dial that pairs through the relay of `cand`. With `vetoed` (tests only) the
/// hole punch is refused, so the connection can only come through the relay.
pub(super) fn relay_connect_opts(cand: &RelayCandidate, vetoed: bool) -> ConnectOpts {
    let relay_addresses = cand
        .address
        .map(|addr| RelayAddress {
            public_key: cand.relay,
            addr,
        })
        .into_iter()
        .collect();
    let opts = ConnectOpts {
        reusable_socket: true,
        relay_through: Some(RelayThrough::Key(cand.relay)),
        relay_addresses,
        ..Default::default()
    };
    veto_punch(opts, vetoed)
}

#[cfg(test)]
fn veto_punch(opts: ConnectOpts, vetoed: bool) -> ConnectOpts {
    if !vetoed {
        return opts;
    }
    ConnectOpts {
        holepunch: Some(Arc::new(|_| false)),
        local_connection: false,
        ..opts
    }
}

#[cfg(not(test))]
fn veto_punch(opts: ConnectOpts, _vetoed: bool) -> ConnectOpts {
    opts
}

/// Packs a reached connection with its slot; `through` is the member whose relay carried it.
fn held(reached: Reached, slot: DialSlot, through: Option<PeerId>) -> (Box<dyn Duplex>, PathFacts) {
    let mut facts = PathFacts::dialed(&reached.conn, reached.via);
    facts.relay = relay_label(through, reached.conn.is_relayed());
    (Box::new(Held::new(reached.conn.stream, slot)), facts)
}

/// A connection with the address that was dialed directly (`None` for a dial by key).
struct Reached {
    conn: DhtConnection,
    via: Option<SocketAddrV4>,
}

impl Reached {
    fn checked(self, to: PeerId) -> NetResult<Self> {
        let got = peer_of(&self.conn.remote_public_key)?;
        match got == to {
            true => Ok(self),
            false => Err(NetError::WrongPeer { want: to, got }),
        }
    }
}

impl NodeDialer {
    /// Dials `to` and remembers the IPv4 address of the session, however it was reached. A relayed session
    /// reports no address.
    pub(super) async fn dial_with_path(
        &self,
        to: PeerId,
    ) -> NetResult<(Box<dyn Duplex>, PathFacts)> {
        let (stream, facts) = self.dial_route(to).await?;
        self.remember_worked(to, facts.remote);
        self.punch.note_path(to, facts.relay_path.clone());
        Ok((stream, facts))
    }

    fn remember_worked(&self, to: PeerId, remote: Option<SocketAddr>) {
        if let Some(SocketAddr::V4(at)) = remote {
            self.hints.worked(to, at);
        }
    }

    /// One slot for the whole dial, taken before the first phase: the wait for it takes no time from a phase.
    /// Without a relay candidate the key lookup and the direct attempts race under `CONNECT_LIMIT`; with one,
    /// the direct phase goes first and the relay phase starts beside it after `RELAY_DELAY`, or at once when the
    /// direct phase leaves the punch to it. The last phase may run until `SLOW_PUNCH_LIMIT` for a slow punch, on
    /// a slow slot if one is free.
    async fn dial_route(&self, to: PeerId) -> NetResult<(Box<dyn Duplex>, PathFacts)> {
        let list = self.relay.candidates(to).await;
        match self.relay.book.pick(to, &list, Instant::now()) {
            None => {
                let slot = self.slots.take().await?;
                let stage = Stage::default();
                let limit = Limit::named(CONNECT_LIMIT, stage.clone());
                let limit = limit.or_slow_punch(SLOW_PUNCH_LIMIT, slot.clone());
                let reached = limited(Box::pin(self.first_phase(to, stage)), limit).await?;
                Ok(held(reached, slot, None))
            }
            Some(pick) => self.dial_phased(to, pick).await,
        }
    }

    /// The key lookup and the direct attempts at the known addresses; the first success wins.
    async fn first_phase(&self, to: PeerId, stage: Stage) -> NetResult<Reached> {
        if self.relay.direct_fails() {
            return Err(NetError::NoRoute);
        }
        if self.relay.direct_hangs() {
            return std::future::pending().await;
        }
        let direct = self
            .hints
            .targets(to)
            .into_iter()
            .map(|at| -> BoxFuture<'_, NetResult<Reached>> { Box::pin(self.direct(to, at)) })
            .collect();
        let key: BoxFuture<'_, NetResult<Reached>> = Box::pin(self.by_key(to, stage));
        first_ok(key, direct).await
    }

    /// Whether other nodes can reach this one from outside: it then has an address to give out.
    fn reachable(&self) -> bool {
        let mode = self.relay.seen_mode(self.node.node_mode());
        !own_hints(&mode).is_empty()
    }

    async fn dial_phased(
        &self,
        to: PeerId,
        pick: RelayPick,
    ) -> NetResult<(Box<dyn Duplex>, PathFacts)> {
        let slot = self.slots.take().await?;
        let stage = Stage::relayed_direct(self.punch.clone(), to, self.reachable());
        let (first, second) = (stage, Stage::relayed(self.punch.clone(), to));
        let direct = pick.direct_first.then(|| {
            self.relay.count_direct_run();
            Box::pin(self.first_phase(to, first.clone())) as BoxFuture<'_, NetResult<Reached>>
        });
        let relay: BoxFuture<'_, NetResult<Reached>> =
            Box::pin(self.relay_phase(to, pick.cand, second.clone()));
        let direct_limit = Limit::named(DIRECT_LIMIT, first);
        let relay_limit = Limit::named(RELAY_LIMIT, second);
        let relay_limit = relay_limit.or_slow_punch(SLOW_PUNCH_LIMIT, slot.clone());
        let outcome = direct_then_relay(direct, direct_limit, Some(relay), relay_limit).await;
        self.settle(to, pick.cand, &outcome);
        let (reached, phase) = outcome?;
        let through = (phase == Phase::Relay).then_some(pick.cand.member);
        Ok(held(reached, slot, through))
    }

    /// Notes the outcome in the book and the log.
    fn settle(&self, to: PeerId, cand: RelayCandidate, outcome: &NetResult<(Reached, Phase)>) {
        match outcome {
            Ok((_, Phase::Relay)) => {
                self.relay.book.succeeded(to, cand, Instant::now());
                tracing::debug!("connected to {to} via relay of {}", cand.member);
            }
            Err(NetError::Closed) | Ok((_, Phase::Direct)) => {}
            Err(e) => {
                self.relay.book.failed(to, cand);
                self.punch.relay_failed(to);
                tracing::debug!("relay of {} did not reach {to}: {e}", cand.member);
            }
        }
    }

    async fn relay_phase(
        &self,
        to: PeerId,
        cand: RelayCandidate,
        stage: Stage,
    ) -> NetResult<Reached> {
        if self.relay.relay_fails(&cand.relay) {
            return Err(NetError::NoRoute);
        }
        self.by_key_via(to, cand, stage).await
    }

    async fn by_key_via(
        &self,
        to: PeerId,
        cand: RelayCandidate,
        stage: Stage,
    ) -> NetResult<Reached> {
        let mut opts = relay_connect_opts(&cand, self.relay.direct_fails());
        // The veto of the tests stays.
        opts.holepunch.get_or_insert_with(|| stage.filter());
        opts.punch_delay = self.relay.punch_delay();
        rehearse(&opts).await;
        let conn = self
            .node
            .connect(*to.as_bytes(), opts)
            .await
            .map_err(dht_error_to_net_error)?;
        Reached { conn, via: None }.checked(to)
    }

    async fn by_key(&self, to: PeerId, stage: Stage) -> NetResult<Reached> {
        // reusable_socket: after the first hole punch the fork remembers the route, the next connect goes without it.
        let opts = ConnectOpts {
            reusable_socket: true,
            holepunch: Some(stage.filter()),
            ..Default::default()
        };
        rehearse(&opts).await;
        let conn = self
            .node
            .connect(*to.as_bytes(), opts)
            .await
            .map_err(dht_error_to_net_error)?;
        Reached { conn, via: None }.checked(to)
    }

    async fn direct(&self, to: PeerId, at: SocketAddrV4) -> NetResult<Reached> {
        let dialed = self.node.connect_direct(*to.as_bytes(), at).await;
        let reached = dialed.map_err(dht_error_to_net_error).and_then(|conn| {
            Reached {
                conn,
                via: Some(at),
            }
            .checked(to)
        });
        match &reached {
            Ok(_) => self.hints.prove(to, at),
            Err(_) => self.hints.disprove(to, at),
        }
        reached
    }
}

impl StreamDialer for NodeDialer {
    fn dial(&self, to: PeerId) -> BoxFuture<'_, NetResult<Box<dyn Duplex>>> {
        Box::pin(async move { Ok(self.dial_with_path(to).await?.0) })
    }
}
