//! A connection to a used name: the host of the name, in the network where the name is used.
//!
//! What it does: one attempt with the site frame to the chosen host, through the pool and the members of the
//! network of the name (not of the network the proxy serves). Any failure is a refusal.
//! What it does not do: it does not retry, does not choose a route, does not resolve the name. Nothing here
//! calls the route, the exit or the resolver: a used name never leaves through them.

use crate::node::output::{say, short_peer_id};
use crate::ports_sharing::dial::DIAL_TIMEOUT;
use crate::ports_sharing::{dial_site, PortDialError, PortReach};
use crate::proxy::front::NetDirectory;
use crate::proxy::outcome::ProxyOutcome;
use crate::proxy::path::{OpenRefused, OpenedUpstream};
use crate::transport::net::PeerId;

use super::registry::UsedHit;

/// Opens `port` of the used name `hit` or refuses. It writes its own lines to the log under `tag`.
pub(crate) async fn open_used_site(
    nets: &NetDirectory,
    hit: UsedHit,
    port: u16,
    tag: &'static str,
) -> Result<OpenedUpstream, OpenRefused> {
    let (net, name, host) = match hit {
        UsedHit::Host { net, name, host } => (net, name, host),
        UsedHit::Conflict { name } => return Err(conflict(&name, tag)),
    };
    let label = format!("site {}", short_peer_id(&host));
    match dial_in_network(nets, &net, (&name, port), host).await {
        Ok(stream) => {
            nets.note_used(&net, &name, host, None);
            Ok(OpenedUpstream::stream(label, stream.send, stream.recv))
        }
        Err(error) => {
            nets.note_used(&net, &name, host, Some(error.reach));
            say(
                tag,
                format!("site {name} port {port} → {label}: {}", error.text),
            );
            Err(refusal(&label, error))
        }
    }
}

/// The frame to the host, over the pool and the members of the network where the name is used.
async fn dial_in_network(
    nets: &NetDirectory,
    net: &crate::config::config_file::NetSlotId,
    (name, port): (&str, u16),
    host: PeerId,
) -> Result<crate::ports_sharing::PortStream, PortDialError> {
    let Some(entry) = nets.entry(net) else {
        let text = "the network of this site is not running".to_string();
        return Err(PortDialError {
            reach: PortReach::Offline,
            text,
        });
    };
    let cfg = &entry.cfg;
    let members = cfg.route.members();
    dial_site(
        &cfg.stack,
        &entry.ports,
        members,
        host,
        (name, port),
        DIAL_TIMEOUT,
    )
    .await
}

/// The refusal for the client: the label of the host (its short id only) and the text of the reason.
fn refusal(label: &str, error: PortDialError) -> OpenRefused {
    let mut refused = OpenRefused::new(ProxyOutcome::refused(label, &error.text));
    refused.timed_out = error.reach == PortReach::TimedOut;
    refused
}

/// A name used in two networks: no host is asked and the client gets a refusal.
fn conflict(name: &str, tag: &'static str) -> OpenRefused {
    let text = "the name is used in more than one network";
    say(tag, format!("site {name}: {text}"));
    OpenRefused::new(ProxyOutcome::refused("site", text))
}
