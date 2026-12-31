//! Where and how the exit connects outward: the address guard, address choice, refusals and dialing.
//!
//! Files: `address_guard` — filtering of one destination address; `refusal` — a refusal: reply code plus the log
//! line; `target` — choosing the addresses from an IP literal or from the resolver's A and AAAA answers; `dial` —
//! name or literal to an open TCP stream (IPv4 first, then IPv6, several addresses one after another).

mod address_guard;
mod dial;
mod refusal;
mod target;

pub(in crate::exit) use address_guard::in_v4;
#[cfg(test)]
pub(crate) use address_guard::site_address_unless_own;
pub(crate) use address_guard::{
    is_forbidden, is_own_address, is_private_v4, is_shareable, is_site_address, on_this_computer,
};
pub(crate) use dial::connect_in_order;
pub(in crate::exit) use dial::open_target;
pub(in crate::exit) use refusal::Refusal;
pub(in crate::exit) use target::udp_address;
