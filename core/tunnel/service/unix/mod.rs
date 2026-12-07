//! The part of the tunnel service that macOS and Linux share: the socket loop, the installer's decisions, the hold
//! tunnel and its SOCKS server. What differs by system (the socket calls, the service files, the network) is in
//! the module of that system and is called `sys` here.

mod direct;
pub(in crate::tunnel) mod held;
pub(crate) mod install;
pub(crate) mod serve;
