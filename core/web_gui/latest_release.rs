//! The latest GitHub release, asked by the node for the tray: one HTTPS request, kept for 24 hours.
//!
//! What it does: `fetch` asks GitHub for the latest release and returns its tag; `ReleaseCache` keeps the
//! tag and starts one background request when the tag is old. What it does not do: it never asks on its
//! own. Only the `GET /api/latest-release` handler calls `ReleaseCache::answer`. It has no ETag, no redirects
//! and no proxy.

use std::future::Future;
use std::net::SocketAddr;
use std::pin::Pin;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use tokio::io::{AsyncRead, AsyncWrite};
use tokio::net::TcpStream;
use tokio::time::timeout;
use tokio_rustls::rustls::pki_types::ServerName;
use tokio_rustls::TlsConnector;

use crate::site_checks::http_min::{self, HttpGetRequest, HttpLimits};

pub(crate) const HOST: &str = "api.github.com";
pub(crate) const PATH: &str = "/repos/mesh-town/meshtown-dist/releases/latest";
/// A tag that came from GitHub stays valid for this long.
pub(crate) const FRESH: Duration = Duration::from_secs(24 * 60 * 60);
/// After a failed request, the cache waits this long before it asks again.
pub(crate) const RETRY: Duration = Duration::from_secs(10 * 60);
const TOTAL: Duration = Duration::from_secs(15);
const CONNECT: Duration = Duration::from_secs(5);
const MAX_TAG: usize = 32;
// The GitHub answer is longer than the default limit of 64 KiB.
const MAX_BYTES: usize = 1024 * 1024;

/// Reads `tag_name` from the body. The tag must look like a version: `[v]<digit>…`, up to 32 safe characters.
pub(crate) fn parse_tag(body: &[u8]) -> Option<String> {
    let value: serde_json::Value = serde_json::from_slice(body).ok()?;
    let tag = value.get("tag_name")?.as_str()?;
    let digits = tag.strip_prefix('v').unwrap_or(tag);
    let safe = |c: char| c.is_ascii_alphanumeric() || matches!(c, '.' | '+' | '-');
    let ok = !tag.is_empty()
        && tag.len() <= MAX_TAG
        && tag.chars().all(safe)
        && digits.starts_with(|c: char| c.is_ascii_digit());
    ok.then(|| tag.to_string())
}

/// Sends the request over an open stream and returns the tag of a 200 answer.
pub(crate) async fn fetch_over<S>(stream: &mut S) -> Option<String>
where
    S: AsyncRead + AsyncWrite + Unpin,
{
    let agent = format!(
        "meshtown/{}",
        crate::node::program_version::current_program_version()
    );
    let request = HttpGetRequest {
        host: HOST,
        path: PATH,
        accept: "application/vnd.github+json",
        user_agent: &agent,
    };
    let limits = HttpLimits {
        max_bytes: MAX_BYTES,
        ..HttpLimits::default()
    };
    let answer = http_min::http_get(stream, request, limits).await.ok()?;
    (answer.status == 200).then(|| parse_tag(&answer.body))?
}

async fn connect_any(addrs: Vec<SocketAddr>) -> Option<TcpStream> {
    for addr in addrs {
        if let Ok(Ok(tcp)) = timeout(CONNECT, TcpStream::connect(addr)).await {
            return Some(tcp);
        }
    }
    None
}

async fn fetch_inner() -> Option<String> {
    let addrs = tokio::net::lookup_host((HOST, 443)).await.ok()?;
    let tcp = connect_any(addrs.collect()).await?;
    let config = Arc::new(http_min::tls_client_config().ok()?);
    let name = ServerName::try_from(HOST.to_string()).ok()?;
    let mut tls = TlsConnector::from(config).connect(name, tcp).await.ok()?;
    fetch_over(&mut tls).await
}

/// Asks GitHub for the latest release. `None` on any failure.
pub(crate) async fn fetch() -> Option<String> {
    timeout(TOTAL, fetch_inner()).await.ok().flatten()
}

pub(crate) type FetchFuture = Pin<Box<dyn Future<Output = Option<String>> + Send>>;
type Fetcher = Arc<dyn Fn() -> FetchFuture + Send + Sync>;

#[derive(Default)]
struct ReleaseCacheState {
    tag: Option<String>,
    /// Start of the last attempt and whether it worked.
    last: Option<(Instant, bool)>,
    in_flight: bool,
}

impl ReleaseCacheState {
    fn due(&self, now: Instant) -> bool {
        match self.last {
            _ if self.in_flight => false,
            None => true,
            Some((at, ok)) => {
                let wait = if ok { FRESH } else { RETRY };
                now.saturating_duration_since(at) >= wait
            }
        }
    }
}

/// The cached tag of the latest release.
pub(crate) struct ReleaseCache {
    fetcher: Fetcher,
    state: Arc<Mutex<ReleaseCacheState>>,
}

impl Default for ReleaseCache {
    fn default() -> Self {
        ReleaseCache::with_fetcher(Arc::new(|| Box::pin(fetch())))
    }
}

/// In unit tests, a node that is not given a request never reaches the network.
#[cfg(test)]
pub(crate) fn offline_cache() -> ReleaseCache {
    ReleaseCache::with_fetcher(Arc::new(|| Box::pin(async { None })))
}

impl ReleaseCache {
    /// A cache with another request. For tests.
    pub(crate) fn with_fetcher(fetcher: Fetcher) -> ReleaseCache {
        ReleaseCache {
            fetcher,
            state: Arc::default(),
        }
    }

    /// Returns the cached tag at once. If the tag is old and no request runs, starts one in the background.
    pub(crate) fn answer(&self, now: Instant) -> Option<String> {
        let mut state = self.state.lock().unwrap_or_else(|e| e.into_inner());
        if state.due(now) {
            state.in_flight = true;
            state.last = Some((now, false));
            self.spawn_fetch();
        }
        state.tag.clone()
    }

    fn spawn_fetch(&self) {
        let request = (self.fetcher)();
        let shared = self.state.clone();
        crate::node::output::spawn(async move {
            let tag = request.await;
            let mut state = shared.lock().unwrap_or_else(|e| e.into_inner());
            state.in_flight = false;
            state.last = state.last.map(|(at, _)| (at, tag.is_some()));
            state.tag = tag.or(state.tag.take());
        });
    }
}

#[cfg(test)]
#[path = "latest_release_tests.rs"]
mod tests;
