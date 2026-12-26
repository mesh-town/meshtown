//! Choosing the node's transports by the config's `net.transports`.
//!
//! What it does: checks names against `net_names::transports()` (and `mem` with `NodeConfig.test_net`) and returns
//! an `Arc<dyn Transport>` list in config order; `bind_ephemeral` is a one-off transport for redeeming an invite.
//! What it doesn't do: build the stack.

use std::sync::Arc;
use std::time::Duration;

use anyhow::{bail, Result};

use crate::node::config::NodeConfig;
use crate::node::net_names;
use crate::node::output::say;
use crate::transport::net::mem::MemNet;
#[cfg(feature = "net-hyper")]
use crate::transport::net::NetResult;
use crate::transport::net::{NodeSecret, Transport};

use super::transports_mem::KeyedMem;

/// Parameters for bringing up transports; in production the default, tests pass the loopback cluster's bootstrap.
#[derive(Clone, Debug, Default)]
pub(super) struct BindOpts {
    #[cfg(feature = "net-hyper")]
    pub(super) hyper: crate::transport::net_hyper::HyperOpts,
    /// The address cache of this network holds peers: the start waits for the announce only a short time.
    #[cfg_attr(not(feature = "net-hyper"), allow(dead_code))]
    pub(super) cached: bool,
    /// How long a node with `cached` waits; `None` — `CACHED_ANNOUNCE_WAIT`. Tests set their own.
    #[cfg_attr(not(feature = "net-hyper"), allow(dead_code))]
    pub(super) announce_limit: Option<Duration>,
}

/// How long the start of a node with cached peers waits for the announce.
#[cfg(feature = "net-hyper")]
const CACHED_ANNOUNCE_WAIT: Duration = Duration::from_secs(3);

/// The transports brought up: a list for the stack and a typed `hyper` handle (for admission and DHT records).
pub(super) struct Bound {
    pub list: Vec<Arc<dyn Transport>>,
    #[cfg(feature = "net-hyper")]
    pub hyper: Option<Arc<crate::transport::net_hyper::HyperTransport>>,
}

/// The node's transports in `net.transports` order; the default is `["hyper"]`. The list of transports
/// brought up goes to the log.
pub(super) async fn bind_with(
    cfg: &NodeConfig,
    secret: &NodeSecret,
    opts: &BindOpts,
) -> Result<Bound> {
    let names = &cfg.settings.net_choice.transports;
    check_transport_names(names, cfg.test_net.is_some())?;
    let mut bound = Bound {
        list: Vec::with_capacity(names.len()),
        #[cfg(feature = "net-hyper")]
        hyper: None,
    };
    for name in names {
        add_by_name(&mut bound, name, (cfg, secret), opts).await?;
    }
    say("node", format!("transports: {}", names.join(", ")));
    Ok(bound)
}

/// The list is non-empty; the names are built into this build, `mem` only with `allow_mem`.
fn check_transport_names(names: &[String], allow_mem: bool) -> Result<()> {
    if names.is_empty() {
        bail!("the transport list is empty");
    }
    let have = net_names::transports();
    let known = |n: &String| have.contains(&n.as_str()) || (n == "mem" && allow_mem);
    if names.iter().any(|n| n == "mem") && !allow_mem {
        bail!("transport \"mem\" is for tests only");
    }
    if let Some(bad) = names.iter().find(|n| !known(n)) {
        bail!(
            "transport \"{bad}\" is not built; available: {}",
            have.join(", ")
        );
    }
    Ok(())
}

/// A transport by a checked name is appended to `bound`.
async fn add_by_name(
    bound: &mut Bound,
    name: &str,
    (cfg, secret): (&NodeConfig, &NodeSecret),
    opts: &BindOpts,
) -> Result<()> {
    match (name, &cfg.test_net) {
        ("mem", Some(net)) => bound.list.push(KeyedMem::new(net, secret)),
        #[cfg(feature = "net-hyper")]
        ("hyper", _) => {
            let hyper = open_hyper(secret, opts, cfg.dht_table_path.clone()).await?;
            bound.list.push(hyper.clone());
            bound.hyper = Some(hyper);
        }
        (other, _) => {
            let _ = (secret, opts, &bound);
            bail!("transport \"{other}\" can't build this node")
        }
    }
    Ok(())
}

/// A one-off transport for redeeming an invite before the node: a fresh key, `hyper` (with `test_net` — `KeyedMem`),
/// waits until it is ready. Serves no services, sets no admission.
pub async fn bind_ephemeral(test_net: Option<&Arc<MemNet>>) -> Result<Arc<dyn Transport>> {
    open_ephemeral(test_net)
        .await
        .map_err(|e| anyhow::anyhow!("temporary transport did not come up: {e}"))
}

async fn open_ephemeral(test_net: Option<&Arc<MemNet>>) -> Result<Arc<dyn Transport>> {
    let secret = crate::config::config_file::new_secret()?;
    if let Some(net) = test_net {
        return Ok(KeyedMem::new(net, &secret));
    }
    ephemeral_hyper(secret).await
}

#[cfg(feature = "net-hyper")]
async fn ephemeral_hyper(secret: NodeSecret) -> Result<Arc<dyn Transport>> {
    let hyper = crate::transport::net_hyper::HyperTransport::bind(secret, ephemeral_opts()).await?;
    if let Err(e) = hyper.wait_listen_outcome().await {
        close_abandoned(&*hyper).await;
        return Err(e.into());
    }
    Ok(hyper)
}

/// Options of the one-off DHT: no network watcher and no table file.
#[cfg(feature = "net-hyper")]
pub(super) fn ephemeral_opts() -> crate::transport::net_hyper::HyperOpts {
    crate::transport::net_hyper::HyperOpts {
        watch_net: false,
        recv_window: crate::node::machine_memory::recv_window_in_force(),
        ..Default::default()
    }
}

#[cfg(not(feature = "net-hyper"))]
async fn ephemeral_hyper(_secret: NodeSecret) -> Result<Arc<dyn Transport>> {
    bail!("transport hyper is not built")
}

#[cfg(feature = "net-hyper")]
/// The transport options for a bring-up: the caller's, plus the table file and the window in force for the process.
fn hyper_opts(
    opts: &BindOpts,
    table_file: Option<std::path::PathBuf>,
) -> crate::transport::net_hyper::HyperOpts {
    crate::transport::net_hyper::HyperOpts {
        watch_net: !cfg!(test),
        table_file,
        recv_window: crate::node::machine_memory::recv_window_in_force(),
        ..opts.hyper.clone()
    }
}

/// `hyper` is listed in the config explicitly, so a bind or announce refusal is a startup error.
#[cfg(feature = "net-hyper")]
async fn open_hyper(
    secret: &NodeSecret,
    opts: &BindOpts,
    table_file: Option<std::path::PathBuf>,
) -> Result<Arc<crate::transport::net_hyper::HyperTransport>> {
    let hyper = crate::transport::net_hyper::HyperTransport::bind(
        secret.clone(),
        hyper_opts(opts, table_file),
    )
    .await
    .map_err(|e| anyhow::anyhow!("transport hyper did not come up: {e}"))?;
    hyper.set_admit(Some(super::transports_hyper::auth_invite_only()));
    let announced = announced_for_start(&hyper, opts).await;
    settle_announce(&*hyper, announced).await?;
    Ok(hyper)
}

/// Waits for the announce. With cached peers only for a while: `false` — it still goes on.
#[cfg(feature = "net-hyper")]
async fn announced_for_start(
    hyper: &crate::transport::net_hyper::HyperTransport,
    opts: &BindOpts,
) -> NetResult<bool> {
    match opts.cached {
        true => hyper.announced_within(announce_limit(opts)).await,
        false => hyper.wait_listen_outcome().await.map(|()| true),
    }
}

/// How long a node with cached peers waits for the announce.
#[cfg(feature = "net-hyper")]
fn announce_limit(opts: &BindOpts) -> Duration {
    opts.announce_limit.unwrap_or(CACHED_ANNOUNCE_WAIT)
}

/// A refused announce closes the transport and fails the start; a pending one lets the start go on.
#[cfg(feature = "net-hyper")]
async fn settle_announce<T: Transport + ?Sized>(
    hyper: &T,
    announced: NetResult<bool>,
) -> Result<()> {
    match announced {
        Ok(true) => {}
        Ok(false) => say("hyper", "announce goes on in the background"),
        Err(e) => {
            close_abandoned(hyper).await;
            return Err(AnnounceFailed(e.to_string()).into());
        }
    }
    Ok(())
}

/// Closes a transport that failed to announce (or to come up); gives up after `ABANDONED_CLOSE_WAIT`.
#[cfg(feature = "net-hyper")]
async fn close_abandoned<T: Transport + ?Sized>(hyper: &T) {
    if tokio::time::timeout(ABANDONED_CLOSE_WAIT, hyper.close())
        .await
        .is_err()
    {
        tracing::debug!("closing the transport that did not announce took too long");
    }
}

/// How long a transport that failed to announce may take to close.
#[cfg(feature = "net-hyper")]
const ABANDONED_CLOSE_WAIT: Duration = Duration::from_secs(6);

/// The DHT announce of the `hyper` transport did not finish or was refused. A first start may try again
/// on a new transport when this is in the error chain.
#[derive(Debug)]
#[cfg_attr(not(feature = "net-hyper"), allow(dead_code))]
pub(crate) struct AnnounceFailed(pub(crate) String);

impl std::fmt::Display for AnnounceFailed {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "transport hyper did not announce itself in the DHT: {}",
            self.0
        )
    }
}

impl std::error::Error for AnnounceFailed {}

#[cfg(test)]
#[path = "transports_tests.rs"]
mod tests;
