//! How `join` reads a refusal or a broken link: `live_answer`, `is_not_running`, `is_dropped_link`, `page_port_busy`.
//! A child module of `join`.

use super::{busy_text, ApiError, Globals, NotRunning, Target};

pub(in super::super) fn is_not_running(e: &anyhow::Error) -> bool {
    e.chain().any(|c| c.downcast_ref::<NotRunning>().is_some())
}

/// Whether the connection to the page port was reset, closed or answered by something that is not a node:
/// another `join` holds the port and has just let go of it.
pub(in super::super) fn is_dropped_link(e: &anyhow::Error) -> bool {
    use std::io::ErrorKind::{BrokenPipe, ConnectionAborted, ConnectionReset, UnexpectedEof};
    e.chain().any(|cause| {
        let io_kind = cause.downcast_ref::<std::io::Error>().map(|io| io.kind());
        let dropped = matches!(
            io_kind,
            Some(ConnectionReset | BrokenPipe | ConnectionAborted | UnexpectedEof)
        );
        dropped || cause.is::<crate::web_gui::probe::NotNodeReply>()
    })
}

/// The error of a busy page port: the same words as when `join` cannot hold the port itself.
pub(in super::super) fn page_port_busy(g: &Globals, cause: anyhow::Error) -> anyhow::Error {
    match Target::resolve(g.config.clone(), g.web_port) {
        Ok(target) => anyhow::anyhow!(busy_text(target.port)),
        Err(_) => cause,
    }
}

/// What a refusal of the join request means for the command.
#[derive(Debug, PartialEq, Eq)]
pub(in super::super) enum LiveAnswer {
    /// The main tab already has another network: join in a new network slot.
    AddSlot,
    /// The network is already on the node: nothing to do.
    Already,
    /// Any other refusal.
    Fail,
}

pub(in super::super) fn live_answer(e: &anyhow::Error) -> LiveAnswer {
    let code = e
        .chain()
        .find_map(|c| c.downcast_ref::<ApiError>())
        .map(|a| a.code.as_str());
    match code {
        Some("network_present") => LiveAnswer::AddSlot,
        Some("net_already_added") => LiveAnswer::Already,
        _ => LiveAnswer::Fail,
    }
}
