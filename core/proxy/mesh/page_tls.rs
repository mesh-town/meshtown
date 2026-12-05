//! Self-signed TLS for the answer page: a browser that starts TLS gets the page too.

use std::collections::HashMap;
use std::io;
use std::pin::Pin;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::task::{Context, Poll};

use rcgen::{CertificateParams, DistinguishedName, DnType, KeyPair, PKCS_ECDSA_P256_SHA256};
use rustls::pki_types::{CertificateDer, PrivateKeyDer, PrivatePkcs8KeyDer};
use rustls::ServerConfig;
use tokio::io::{AsyncRead, AsyncWrite, ReadBuf};

/// Most host names kept; one more clears the cache.
pub(crate) const MAX_CACHED_NAMES: usize = 256;

const MESH_SUFFIX: &str = ".meshtown";

/// A certificate for one host name and the server config that presents it.
pub(crate) struct PageCert {
    #[cfg_attr(not(test), allow(dead_code))]
    pub der: CertificateDer<'static>,
    pub config: Arc<ServerConfig>,
}

/// The name to certify: the SNI name when it ends in `.meshtown`, else `page_host`.
pub(crate) fn name_for(sni: Option<&str>, page_host: &str) -> String {
    let sni = sni.map(str::to_ascii_lowercase);
    match sni {
        Some(name) if name.len() > MESH_SUFFIX.len() && name.ends_with(MESH_SUFFIX) => name,
        _ => page_host.to_string(),
    }
}

/// Certificates by name, kept for the life of the process.
#[derive(Default)]
pub(crate) struct CertCache {
    certs: Mutex<HashMap<String, Arc<PageCert>>>,
}

impl CertCache {
    /// The certificate for `name`; the same one on every call.
    pub(crate) fn get(&self, name: &str) -> Option<Arc<PageCert>> {
        let mut certs = self.certs.lock().ok()?;
        if let Some(found) = certs.get(name) {
            return Some(found.clone());
        }
        let made = Arc::new(make_cert(name)?);
        if certs.len() >= MAX_CACHED_NAMES {
            certs.clear();
        }
        certs.insert(name.to_string(), made.clone());
        Some(made)
    }

    #[cfg(test)]
    pub(crate) fn len(&self) -> usize {
        self.certs.lock().map(|c| c.len()).unwrap_or(0)
    }
}

/// The process-wide cache.
pub(crate) fn global() -> &'static CertCache {
    static CACHE: OnceLock<CertCache> = OnceLock::new();
    CACHE.get_or_init(CertCache::default)
}

fn make_cert(name: &str) -> Option<PageCert> {
    let key = KeyPair::generate_for(&PKCS_ECDSA_P256_SHA256).ok()?;
    let mut params = CertificateParams::new(vec![name.to_string()]).ok()?;
    // The browser shows the subject name: the host name, not the rcgen default.
    params.distinguished_name = DistinguishedName::new();
    params.distinguished_name.push(DnType::CommonName, name);
    let cert = params.self_signed(&key).ok()?;
    let der = cert.der().clone();
    let key_der = PrivateKeyDer::from(PrivatePkcs8KeyDer::from(key.serialize_der()));
    let provider = Arc::new(rustls::crypto::ring::default_provider());
    let mut config = ServerConfig::builder_with_provider(provider)
        .with_safe_default_protocol_versions()
        .ok()?
        .with_no_client_auth()
        .with_single_cert(vec![der.clone()], key_der)
        .ok()?;
    config.alpn_protocols = vec![b"http/1.1".to_vec()];
    Some(PageCert {
        der,
        config: Arc::new(config),
    })
}

/// A stream that hands out one already-read byte before the rest.
/// While muted, it drops all writes: a failed handshake then sends no TLS alert.
pub(crate) struct Prefixed<S> {
    first: Option<u8>,
    muted: Arc<AtomicBool>,
    inner: S,
}

impl<S> Prefixed<S> {
    pub(crate) fn new(first: u8, inner: S) -> Self {
        Self {
            first: Some(first),
            muted: Arc::new(AtomicBool::new(false)),
            inner,
        }
    }

    /// Drops writes until the returned switch is set to `false`.
    pub(crate) fn mute(&self) -> Arc<AtomicBool> {
        self.muted.store(true, Ordering::Relaxed);
        self.muted.clone()
    }
}

impl<S: AsyncRead + Unpin> AsyncRead for Prefixed<S> {
    fn poll_read(
        mut self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        buf: &mut ReadBuf<'_>,
    ) -> Poll<io::Result<()>> {
        if let Some(byte) = self.first.take() {
            buf.put_slice(&[byte]);
            return Poll::Ready(Ok(()));
        }
        Pin::new(&mut self.inner).poll_read(cx, buf)
    }
}

impl<S: AsyncWrite + Unpin> AsyncWrite for Prefixed<S> {
    fn poll_write(
        mut self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        data: &[u8],
    ) -> Poll<io::Result<usize>> {
        if self.muted.load(Ordering::Relaxed) {
            return Poll::Ready(Ok(data.len()));
        }
        Pin::new(&mut self.inner).poll_write(cx, data)
    }

    fn poll_flush(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        Pin::new(&mut self.inner).poll_flush(cx)
    }

    fn poll_shutdown(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        Pin::new(&mut self.inner).poll_shutdown(cx)
    }
}

#[cfg(test)]
#[path = "page_tls_tests.rs"]
mod tests;
