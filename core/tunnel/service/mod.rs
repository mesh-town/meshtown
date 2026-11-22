//! The tunnel service: one tunnel for the machine, held by a process that runs with system rights, asked through
//! a named pipe that only the system and the users let in at install time can open. This part is the logic and
//! the protocol, without the system calls of the service manager and of the pipe.

// The entry points that use it come with the service itself.
#![allow(dead_code)]

pub(crate) mod args;
pub(crate) mod policy;
pub(crate) mod proto;
pub(crate) mod real;
pub(crate) mod session;
