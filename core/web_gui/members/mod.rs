//! Member-list API: DTOs of the reply and the handlers of `/api/members*`.
//!
//! - `dto` — the JSON shapes of `GET /api/members` and of member actions
//! - `invites_dto` — the JSON shape of the open-invite list
//! - `leave` — the "Leave network" route
//! - `log_route` — the log of a member, `/api/members/log`
//! - `routes` — the handlers of `/api/members*`

pub(crate) mod dto;
pub(crate) mod invites_dto;
mod leave;
mod log_route;
mod routes;

pub(crate) use routes::{members_value, register_members, MAX_REASON_CHARS};
