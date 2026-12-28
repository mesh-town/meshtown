//! Route choice for SOCKS5 connections: direct or through one of the chosen exits.
//!
//! What it does: from the list of chosen exits (`route.exits`, order = priority), the list of
//! online members and the "I am an exit" flags (`node_state::read_exit_flags`) it decides whether to go
//! directly or to ask a member from the list.
//! What it does not do: it does not open connections, does not consider the request's domain (one decision for all
//! connections at once), and does not move to the next candidate if the chosen one answered with a refusal code.
//! Links: the node's exit list comes from `crate::node::node_state::read_exit_flags` through the document
//! `crate::proxy::domains::DomainList`; members from `crate::members::membership::Members`; the decision is carried out by
//! `crate::proxy` and the console; the same `choose_route` is called by the state snapshot.

use std::collections::{HashMap, HashSet};

use crate::transport::net::{PeerId, Replica};
use anyhow::Result;

use crate::members::membership::Members;
use crate::node::node_state;
use crate::proxy::domains::DomainList;
use crate::proxy::route_country::{self, ExitChoice, ExitCountry, Town};

/// Route decision.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Route {
    /// The exit list is empty — connect ourselves.
    Direct,
    /// Online candidates, in `route.exits` order; the list is never empty.
    Exits(Vec<PeerId>),
    /// The exit list is not empty, but no candidate is online; the text is the reason.
    Refuse(&'static str),
}

impl Route {
    /// The exits to try: `None` — connect directly, `Some` — the candidates in priority order, `Err` — the reason
    /// the connection is refused.
    pub(crate) fn candidates(self) -> Result<Option<Vec<PeerId>>, &'static str> {
        match self {
            Route::Direct => Ok(None),
            Route::Exits(list) => Ok(Some(list)),
            Route::Refuse(reason) => Err(reason),
        }
    }
}

/// Chooses a route. A pure function, it does not touch the network.
///
/// An empty `chosen_exits` gives `Direct`. Otherwise a candidate is a node from `chosen_exits` that is not `own_id`,
/// is online (`online_peers`) and has the exit flag on (`exit_enabled_by_peer`,
/// no entry = not an exit); repeats of one id in `chosen_exits` count once.
/// No candidates gives `Refuse`.
pub fn choose_route(
    chosen_exits: &[PeerId],
    own_id: PeerId,
    online_peers: &HashSet<PeerId>,
    exit_enabled_by_peer: &HashMap<PeerId, bool>,
) -> Route {
    if chosen_exits.is_empty() {
        return Route::Direct;
    }
    let mut candidates = Vec::new();
    for &id in chosen_exits {
        if id == own_id || candidates.contains(&id) {
            continue;
        }
        if !online_peers.contains(&id) {
            continue;
        }
        if !exit_enabled_by_peer.get(&id).copied().unwrap_or(false) {
            continue;
        }
        candidates.push(id);
    }
    if candidates.is_empty() {
        Route::Refuse("chosen exits are offline")
    } else {
        Route::Exits(candidates)
    }
}

/// First candidate of the `Route::Exits` list — by the `choose_route` contract the list is never empty; the call
/// is needed where the log/console takes exactly the first candidate.
pub fn first_exit(candidates: &[PeerId]) -> PeerId {
    candidates
        .first()
        .copied()
        .expect("Route::Exits is non-empty (choose invariant)")
}

/// Everything needed to choose a route in a running node.
#[derive(Clone)]
pub struct RouteCtx {
    members: Members,
    doc_source: DomainList,
    me: PeerId,
    chosen_exits: std::sync::Arc<tokio::sync::watch::Sender<ExitChoice>>,
    /// Live strictness: read on every choice, so a change applies to the next connection.
    strict: StrictSource,
    /// The exit that opened the last stream; shared by the clones.
    last_good: std::sync::Arc<std::sync::Mutex<Option<PeerId>>>,
    /// The delay to a member, for the order of the exits of a country.
    delay: DelaySource,
}

/// Source of the live "strict" flag (`socks.strict`).
pub type StrictSource = std::sync::Arc<dyn Fn() -> bool + Send + Sync>;

/// Source of the delay to a member in milliseconds, `None` — unknown.
pub type DelaySource = std::sync::Arc<dyn Fn(&PeerId) -> Option<u64> + Send + Sync>;

impl RouteCtx {
    pub fn new(
        members: Members,
        doc_source: DomainList,
        me: PeerId,
        chosen_exits: Vec<PeerId>,
    ) -> RouteCtx {
        let choice = ExitChoice {
            exits: chosen_exits,
            country: None,
        };
        let chosen_exits = std::sync::Arc::new(tokio::sync::watch::Sender::new(choice));
        RouteCtx::with_shared_exits(members, doc_source, me, chosen_exits)
    }

    /// Like `new`, but the exit list is already created outside (the volume probe reads the same one): one
    /// source of the list per node.
    pub fn with_shared_exits(
        members: Members,
        doc_source: DomainList,
        me: PeerId,
        chosen_exits: std::sync::Arc<tokio::sync::watch::Sender<ExitChoice>>,
    ) -> RouteCtx {
        RouteCtx {
            members,
            doc_source,
            me,
            chosen_exits,
            strict: std::sync::Arc::new(|| true),
            last_good: Default::default(),
            delay: std::sync::Arc::new(|_| None),
        }
    }

    /// Sets where the strict flag comes from (the default is always strict: offline exits refuse).
    pub fn with_strict(mut self, strict: StrictSource) -> RouteCtx {
        self.strict = strict;
        self
    }

    /// Sets where the delay comes from (the default is unknown for every member).
    pub fn with_delay(mut self, delay: DelaySource) -> RouteCtx {
        self.delay = delay;
        self
    }

    pub(crate) fn delay_of(&self, peer: &PeerId) -> Option<u64> {
        (self.delay)(peer)
    }

    /// The exit that opened the last stream.
    pub(crate) fn last_good(&self) -> Option<PeerId> {
        *self.last_good.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// `peer` opened a stream: it goes first among the exits of a country.
    pub(crate) fn note_opened(&self, peer: PeerId) {
        *self.last_good.lock().unwrap_or_else(|e| e.into_inner()) = Some(peer);
    }

    /// The chosen country and the last good exit, for the snapshot.
    pub(crate) fn exit_country(&self) -> ExitCountry {
        ExitCountry {
            country: self.choice().country,
            last_good: self.last_good(),
        }
    }

    /// The member list of this node.
    pub(crate) fn members(&self) -> &Members {
        &self.members
    }

    /// This node's id.
    pub(crate) fn me(&self) -> PeerId {
        self.me
    }

    /// The replica shared with the network.
    pub(crate) fn shared_replica(&self) -> std::sync::Arc<dyn Replica> {
        self.doc_source.shared_replica()
    }

    /// Live handle: replaces the list of chosen exits without restarting the node.
    pub fn set_chosen_exits(&self, chosen_exits: Vec<PeerId>) {
        // `send` without subscribers would return an error and not change the value.
        // `send_modify` does not need subscribers.
        self.chosen_exits
            .send_modify(|choice| choice.exits = chosen_exits);
    }

    /// Current list of chosen exits, in priority order.
    pub fn chosen_exits(&self) -> Vec<PeerId> {
        self.chosen_exits.borrow().exits.clone()
    }

    /// Live handle: replaces the whole choice at once, so no reader sees half of an edit.
    pub fn set_choice(&self, choice: ExitChoice) {
        self.chosen_exits.send_replace(choice);
    }

    /// Current choice.
    pub fn choice(&self) -> ExitChoice {
        self.chosen_exits.borrow().clone()
    }

    pub(super) fn subscribe_choice(&self) -> tokio::sync::watch::Receiver<ExitChoice> {
        self.chosen_exits.subscribe()
    }

    /// Chooses a route now. The domain is not involved — one decision for all connections; the same decision
    /// closes an already open connection through an exit if it is removed from the list (`wait_until_exit_dropped`).
    /// When no chosen exit is online and the mode is not strict, the answer is `Direct`.
    pub async fn choose_now(&self) -> Result<Route> {
        Ok(self.choose_noted().await?.0)
    }

    /// Like `choose_now`, plus a flag: `true` when `Direct` is the fallback for offline exits (not strict).
    pub async fn choose_noted(&self) -> Result<(Route, bool)> {
        let choice = self.choice();
        if choice == ExitChoice::default() {
            return Ok((Route::Direct, false));
        }
        let online = self.members.ids();
        let serving =
            node_state::read_exit_flags(self.doc_source.shared_replica().as_ref()).await?;
        let town = Town {
            me: self.me,
            online: &online,
            serving: &serving,
        };
        let of_country = match choice.country {
            Some(country) => self.exits_of_country(country, &town).await?,
            None => Vec::new(),
        };
        let route = route_country::decide(&choice, &of_country, &town);
        if matches!(route, Route::Refuse(_)) && !(self.strict)() {
            return Ok((Route::Direct, true));
        }
        Ok((route, false))
    }
}
