//! What the owner chose as the exit: a list of named exits and a country.
//! Links: `route::RouteCtx` chooses by it, the volume probe reads the named list.

use crate::site_checks::geoip::Country;
use crate::transport::net::PeerId;

/// The exit choice of one node: the live value of `route.exits` and `route.country`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ExitChoice {
    /// Named exits, in priority order.
    pub exits: Vec<PeerId>,
    /// Any online exit of this country serves after the named ones.
    pub country: Option<Country>,
}
