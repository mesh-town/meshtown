//! The page listener. `start.rs` — `start_web_page` and its helpers; `accept.rs` — the accept loop and
//! `WebHandle::shutdown`; `binds.rs` — the set of listening sockets with a shared accept channel.

mod accept;
mod binds;
mod start;

pub use start::start_web_page;
