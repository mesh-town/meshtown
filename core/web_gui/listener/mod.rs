//! The page listener. `start.rs` — `start_web_page` and its helpers; `accept.rs` — the accept loop and
//! `WebHandle::shutdown`; `binds.rs` — the set of listening sockets with a shared accept channel;
//! `limits.rs` — how many connections the page serves at once.

mod accept;
mod binds;
mod limits;
mod start;

pub use start::start_web_page;
