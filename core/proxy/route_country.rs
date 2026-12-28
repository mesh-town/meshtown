//! What the owner chose as the exit: a list of named exits and a country.
//!
//! What it does: turns a country into a list of exits and adds it to the named list, before
//! `route::choose_route` decides. The proxy and the state snapshot call the same functions.
//! Links: `route::RouteCtx` chooses by it, the volume probe reads the named list.

use std::collections::{HashMap, HashSet};

use crate::site_checks::geoip::{self, Country};
use crate::transport::net::PeerId;

use super::route::{choose_route, Route, RouteCtx};

/// The refusal when a country is chosen and no exit can serve it.
pub(crate) const NO_EXIT_IN_COUNTRY: &str = "no exit in the chosen country is online";

/// The exit choice of one node: the live value of `route.exits` and `route.country`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ExitChoice {
    /// Named exits, in priority order.
    pub exits: Vec<PeerId>,
    /// Any online exit of this country serves after the named ones.
    pub country: Option<Country>,
}

impl ExitChoice {
    /// The exits that may carry the traffic: the named ones, and with a country chosen any exit
    /// of the network.
    pub(crate) fn asked(&self, serving: &HashMap<PeerId, bool>) -> Vec<PeerId> {
        let mut asked = self.exits.clone();
        if self.country.is_some() {
            asked.extend(serving.keys().copied());
        }
        asked
    }
}

/// The chosen country and the exit that opened the last stream: what the snapshot needs from the route.
#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct ExitCountry {
    pub(crate) country: Option<Country>,
    pub(crate) last_good: Option<PeerId>,
}

/// The members a country is chosen from.
pub(crate) struct Town<'a> {
    pub(crate) me: PeerId,
    pub(crate) online: &'a HashSet<PeerId>,
    pub(crate) serving: &'a HashMap<PeerId, bool>,
}

/// The exits of a country, the best one first: the exit that opened the last stream, then the lowest
/// delay, then unknown delay. Equal ones go by id. An exit is a member that is online, has the exit
/// flag, is not this node and passes `in_country`.
pub(crate) fn country_exits(
    town: &Town<'_>,
    in_country: impl Fn(&PeerId) -> bool,
    last_good: Option<PeerId>,
    delay: impl Fn(&PeerId) -> Option<u64>,
) -> Vec<PeerId> {
    let mut exits: Vec<PeerId> = town
        .serving
        .iter()
        .filter(|(id, exit)| **exit && **id != town.me && town.online.contains(id))
        .map(|(id, _)| *id)
        .filter(|id| in_country(id))
        .collect();
    exits.sort_by_cached_key(|id| (Some(*id) != last_good, delay(id).unwrap_or(u64::MAX), *id));
    exits
}

/// The route for a choice: the named exits, then the exits of the country (`of_country`).
pub(crate) fn decide(choice: &ExitChoice, of_country: &[PeerId], town: &Town<'_>) -> Route {
    let all: Vec<PeerId> = choice.exits.iter().chain(of_country).copied().collect();
    let route = choose_route(&all, town.me, town.online, town.serving);
    match route {
        Route::Direct | Route::Refuse(_) if choice.country.is_some() => {
            Route::Refuse(NO_EXIT_IN_COUNTRY)
        }
        other => other,
    }
}

impl RouteCtx {
    /// The exits of `country` now, the best one first.
    pub(super) async fn exits_of_country(
        &self,
        country: Country,
        town: &Town<'_>,
    ) -> anyhow::Result<Vec<PeerId>> {
        let countries = geoip::read_countries(self.shared_replica().as_ref()).await?;
        Ok(country_exits(
            town,
            |id| countries.get(id) == Some(&country),
            self.last_good(),
            |id| self.delay_of(id),
        ))
    }

    /// The country the document gives for `peer`.
    async fn country_of(&self, peer: PeerId) -> anyhow::Result<Option<Country>> {
        let countries = geoip::read_countries(self.shared_replica().as_ref()).await?;
        Ok(countries.get(&peer).copied())
    }

    /// Completes when the choice no longer includes `peer` — immediately if it already does not.
    /// A connection through an exit keeps this wait next to `splice` and closes when it ends.
    /// A country includes the exit that it had when the choice was read: leaving the network or a
    /// new country in the document does not close the connection. If the first read of the
    /// document fails, the exit counts as included: the route has just chosen it. A failed read
    /// after a change of the country closes the connection.
    pub async fn wait_until_exit_dropped(&self, peer: PeerId) {
        let mut rx = self.subscribe_choice();
        let mut held = None;
        let mut first = true;
        loop {
            let choice = rx.borrow_and_update().clone();
            if choice.country.is_some() && choice.country != held {
                let included = match self.country_of(peer).await {
                    Ok(country) => country == choice.country,
                    Err(_) => first,
                };
                if included {
                    held = choice.country;
                }
            }
            first = false;
            let by_country = choice.country.is_some() && choice.country == held;
            if !by_country && !choice.exits.contains(&peer) {
                return;
            }
            // An error: the sender was dropped together with the node.
            if rx.changed().await.is_err() {
                return;
            }
        }
    }
}
